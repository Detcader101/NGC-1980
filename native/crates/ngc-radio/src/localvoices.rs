//! voice/localvoices.js: bounded asynchronous preparation, never playback.
//! Host fetch/decode completions enter explicitly; decoded payloads retain their real host ownership.
use crate::commands::js_string;
use serde_json::Value;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub enum ProbeEffect {
    Version,
    Capabilities,
    RetryAfter300Ms,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProbeStage {
    Version,
    Capabilities,
    Retry,
    Done,
}
#[derive(Clone, Debug)]
pub struct Probe {
    pub available: bool,
    pub voices: Vec<String>,
    pub stage: ProbeStage,
    pub attempt: u8,
    pub effects: Vec<ProbeEffect>,
}
impl Probe {
    pub fn new(fetcher: bool) -> Self {
        Self {
            available: false,
            voices: vec![],
            stage: if fetcher { ProbeStage::Version } else { ProbeStage::Done },
            attempt: 0,
            effects: if fetcher { vec![ProbeEffect::Version] } else { vec![] },
        }
    }
    pub fn version(&mut self, ok: bool, speech: Option<&str>) {
        if self.stage != ProbeStage::Version {
            return;
        }
        if !ok || speech != Some("windows") {
            self.stage = ProbeStage::Done;
        } else {
            self.stage = ProbeStage::Capabilities;
            self.effects.push(ProbeEffect::Capabilities);
        }
    }
    pub fn capabilities(&mut self, ok: bool, cap: &Value) {
        if self.stage != ProbeStage::Capabilities {
            return;
        }
        if ok {
            self.available = cap["available"] == true && cap["voices"].as_array().is_some_and(|v| !v.is_empty());
            self.voices = if self.available {
                cap["voices"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()
            } else {
                vec![]
            };
        }
        self.stage = ProbeStage::Done;
    }
    pub fn error(&mut self) {
        if !matches!(self.stage, ProbeStage::Version | ProbeStage::Capabilities) {
            return;
        }
        if self.attempt == 0 {
            self.stage = ProbeStage::Retry;
            self.effects.push(ProbeEffect::RetryAfter300Ms);
        } else {
            self.stage = ProbeStage::Done;
        }
    }
    pub fn retry(&mut self) {
        if self.stage == ProbeStage::Retry {
            self.attempt = 1;
            self.stage = ProbeStage::Version;
            self.effects.push(ProbeEffect::Version);
        }
    }
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn quote_utf16(s: &[u16]) -> String {
    let mut out = String::from("\"");
    for c in char::decode_utf16(s.iter().copied()) {
        match c {
            Err(e) => out.push_str(&format!("\\u{:04x}", e.unpaired_surrogate())),
            Ok('"') => out.push_str("\\\""),
            Ok('\\') => out.push_str("\\\\"),
            Ok('\n') => out.push_str("\\n"),
            Ok('\r') => out.push_str("\\r"),
            Ok('\t') => out.push_str("\\t"),
            Ok('\u{8}') => out.push_str("\\b"),
            Ok('\u{c}') => out.push_str("\\f"),
            Ok(c) if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            Ok(c) => out.push(c),
        }
    }
    out.push('"');
    out
}
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub text: String,
    pub who: Vec<u16>,
    pub role: Option<Value>,
    pub urgent: Value,
}
impl Request {
    pub fn json(&self) -> String {
        format!(
            "{{\"text\":{},\"who\":{}{},\"urgent\":{}}}",
            serde_json::to_string(&self.text).unwrap(),
            quote_utf16(&self.who),
            self.role.as_ref().map(|v| format!(",\"role\":{}", serde_json::to_string(v).unwrap())).unwrap_or_default(),
            serde_json::to_string(&self.urgent).unwrap()
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Pending,
    Ready,
    Failed,
    Cancelled,
}
impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Ready => "ready",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Queued,
    Headers,
    Body,
    Decode,
    Done,
}
#[derive(Clone, Debug)]
pub struct Decoded<B> {
    pub data: B,
    pub length: usize,
    pub channels: usize,
    pub duration: f64,
}
#[derive(Clone, Debug)]
pub struct Entry<B> {
    pub buffer: Decoded<B>,
    pub voice: String,
}
#[derive(Clone, Debug)]
pub struct TicketState<B> {
    pub id: u64,
    pub cached: bool,
    pub request: Option<Request>,
    pub key: String,
    pub context: u64,
    pub priority: f64,
    pub state: State,
    pub stage: Stage,
    pub buffer: Option<Decoded<B>>,
    pub voice: Option<String>,
    pub aborted: bool,
    pub header_voice: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Ticket<B>(Rc<RefCell<TicketState<B>>>);
impl<B: Clone> Ticket<B> {
    pub fn from_state(s: TicketState<B>) -> Self {
        Self(Rc::new(RefCell::new(s)))
    }
    pub fn snapshot(&self) -> TicketState<B> {
        self.0.borrow().clone()
    }
    pub fn state(&self) -> State {
        self.0.borrow().state
    }
    pub fn id(&self) -> u64 {
        self.0.borrow().id
    }
    pub fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
#[derive(Clone, Debug)]
pub enum Effect<B> {
    Fetch { ticket: Ticket<B>, context: u64, request: Request, timeout: f64 },
    Abort(u64),
    ReadBody(Ticket<B>),
    Decode { ticket: Ticket<B>, context: u64 },
}
#[derive(Clone, Debug)]
pub struct LocalState<B> {
    pub available: bool,
    pub voices: Vec<String>,
    pub bytes: usize,
    pub active: usize,
    pub cache: Vec<(String, Entry<B>)>,
    pub jobs: Vec<Ticket<B>>,
    pub queue: Vec<Ticket<B>>,
    pub next: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OversizePolicy {
    #[default]
    SourcePending,
    NativeFailOversize,
}
pub struct LocalVoices<B> {
    state: LocalState<B>,
    pub timeout: f64,
    pub oversize: OversizePolicy,
    pub effects: Vec<Effect<B>>,
}
impl<B: Clone> LocalVoices<B> {
    pub fn new(timeout: f64) -> Self {
        Self {
            state: LocalState {
                available: false,
                voices: vec![],
                bytes: 0,
                active: 0,
                cache: vec![],
                jobs: vec![],
                queue: vec![],
                next: 1,
            },
            timeout,
            oversize: OversizePolicy::SourcePending,
            effects: vec![],
        }
    }
    pub fn set_probe(&mut self, p: &Probe) {
        self.state.available = p.available;
        self.state.voices = p.voices.clone();
    }
    pub fn snapshot(&self) -> LocalState<B> {
        self.state.clone()
    }
    pub fn load_state(&mut self, s: LocalState<B>) {
        self.state = s;
        self.effects.clear();
    }
    pub fn available(&self) -> bool {
        self.state.available
    }
    pub fn voices(&self) -> Vec<String> {
        self.state.voices.clone()
    }
    pub fn queued(&self) -> usize {
        self.state.queue.len()
    }
    pub fn active(&self) -> usize {
        self.state.active
    }
    /// context = (actual decoder context identity, has a decodeAudioData implementation).
    pub fn prepare(&mut self, context: Option<(u64, bool)>, o: &Value) -> Option<Ticket<B>> {
        let text = o["text"].as_str()?;
        let (ctx, can_decode) = context?;
        if !self.state.available || !can_decode || text.encode_utf16().count() > 480 {
            return None;
        }
        let req = Request {
            text: text.into(),
            who: o.get("who").map(js_string).unwrap_or_else(|| "undefined".into()).encode_utf16().take(96).collect(),
            role: o.get("role").cloned(),
            urgent: o.get("urgent").cloned().unwrap_or(Value::Bool(false)),
        };
        let key = req.json();
        let saved = self.state.cache.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
        if saved.is_none() && (truth(&o["cacheOnly"]) || self.state.jobs.len() >= 8) {
            return None;
        }
        let cached = saved.is_some();
        let id = self.state.next;
        self.state.next += 1;
        let ticket = Ticket::from_state(TicketState {
            id,
            cached,
            request: if cached { None } else { Some(req) },
            key: if cached { String::new() } else { key },
            context: if cached { 0 } else { ctx },
            priority: if cached { 0.0 } else { o.get("pri").map(|v| v.as_f64().unwrap_or(f64::NAN)).unwrap_or(1.0) },
            state: if cached { State::Ready } else { State::Pending },
            stage: if cached { Stage::Done } else { Stage::Queued },
            buffer: saved.as_ref().map(|s| s.buffer.clone()),
            voice: saved.map(|s| s.voice),
            aborted: false,
            header_voice: None,
        });
        if !cached {
            self.state.jobs.push(ticket.clone());
            self.state.queue.push(ticket.clone());
            self.state.queue.sort_by(|a, b| {
                (b.0.borrow().priority - a.0.borrow().priority).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
            });
            self.pump();
        }
        Some(ticket)
    }
    fn pump(&mut self) {
        while self.state.active < 2 && !self.state.queue.is_empty() {
            let ticket = self.state.queue.remove(0);
            let mut t = ticket.0.borrow_mut();
            if t.state != State::Pending {
                continue;
            }
            self.state.active += 1;
            t.stage = Stage::Headers;
            self.effects.push(Effect::Fetch {
                ticket: ticket.clone(),
                context: t.context,
                request: t.request.as_ref().unwrap().clone(),
                timeout: self.timeout,
            });
        }
    }
    pub fn cancel(&mut self, ticket: &Ticket<B>) {
        let mut t = ticket.0.borrow_mut();
        if t.cached {
            return;
        }
        if t.state == State::Pending {
            t.state = State::Cancelled;
            t.aborted = true;
            self.effects.push(Effect::Abort(t.id));
            if let Some(i) = self.state.queue.iter().position(|q| q.same(ticket)) {
                self.state.queue.remove(i);
                self.state.jobs.retain(|j| !j.same(ticket));
            }
        }
        t.buffer = None;
    }
    pub fn stop(&mut self) {
        for job in self.state.jobs.clone() {
            self.cancel(&job);
        }
    }
    fn finish(&mut self, ticket: &Ticket<B>) {
        ticket.0.borrow_mut().stage = Stage::Done;
        self.state.jobs.retain(|j| !j.same(ticket));
        self.state.active -= 1;
        self.pump();
    }
    pub fn failed(&mut self, ticket: &Ticket<B>) {
        if matches!(ticket.0.borrow().stage, Stage::Queued | Stage::Done) {
            return;
        }
        if ticket.state() == State::Pending {
            ticket.0.borrow_mut().state = State::Failed;
        }
        self.finish(ticket);
    }
    /// count is JS Number(Content-Length), supplied by the HTTP adapter. Missing/null header is zero.
    pub fn headers(&mut self, ticket: &Ticket<B>, ok: bool, count: f64, voice: Option<String>) {
        if ticket.0.borrow().stage != Stage::Headers {
            return;
        }
        if !ok || count > 2500000.0 {
            self.failed(ticket);
            return;
        }
        {
            let mut t = ticket.0.borrow_mut();
            t.header_voice = voice;
            t.stage = Stage::Body;
        }
        self.effects.push(Effect::ReadBody(ticket.clone()));
    }
    pub fn body(&mut self, ticket: &Ticket<B>, bytes: usize) {
        if ticket.0.borrow().stage != Stage::Body {
            return;
        }
        if bytes > 2500000 || ticket.state() != State::Pending {
            if bytes > 2500000
                && ticket.state() == State::Pending
                && self.oversize == OversizePolicy::NativeFailOversize
            {
                ticket.0.borrow_mut().state = State::Failed;
            }
            self.finish(ticket);
            return;
        }
        let context = ticket.0.borrow().context;
        ticket.0.borrow_mut().stage = Stage::Decode;
        self.effects.push(Effect::Decode { ticket: ticket.clone(), context });
    }
    pub fn decoded(&mut self, ticket: &Ticket<B>, buffer: Decoded<B>) {
        if ticket.0.borrow().stage != Stage::Decode {
            return;
        }
        if ticket.state() != State::Pending {
            self.finish(ticket);
            return;
        }
        if buffer.duration > 25.0 || buffer.length == 0 {
            self.failed(ticket);
            return;
        }
        {
            let mut t = ticket.0.borrow_mut();
            let voice = t.header_voice.as_deref().filter(|s| !s.is_empty()).unwrap_or("Windows local voice").to_owned();
            let entry = Entry { buffer: buffer.clone(), voice: voice.clone() };
            if let Some((_, old)) = self.state.cache.iter_mut().find(|(k, _)| *k == t.key) {
                self.state.bytes -= old.buffer.length * old.buffer.channels * 4;
                *old = entry;
            } else {
                self.state.cache.push((t.key.clone(), entry));
            }
            self.state.bytes += buffer.length * buffer.channels * 4;
            while self.state.cache.len() > 40 || self.state.bytes > 16 * 1024 * 1024 {
                let (_, old) = self.state.cache.remove(0);
                self.state.bytes -= old.buffer.length * old.buffer.channels * 4;
            }
            t.buffer = Some(buffer);
            t.voice = Some(voice);
            t.state = State::Ready;
        }
        self.finish(ticket);
    }
}
