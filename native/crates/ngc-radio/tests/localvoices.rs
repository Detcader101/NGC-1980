use ngc_golden::{Acc, Golden, Tol};
use ngc_radio::localvoices::{
    self as l, Decoded, Effect, Entry, LocalState, LocalVoices, Probe, ProbeEffect, ProbeStage, Request, Stage, State,
    Ticket, TicketState,
};
use serde_json::{Value, json};
fn id(v: &Value) -> u64 {
    v.as_u64().unwrap()
}
fn buffer(v: &Value) -> Decoded<u64> {
    Decoded {
        data: id(&v["id"]),
        length: id(&v["length"]) as usize,
        channels: id(&v["channels"]) as usize,
        duration: v["duration"].as_f64().unwrap(),
    }
}
fn read_buffer(b: &Decoded<u64>) -> Value {
    json!({"id":b.data,"length":b.length,"channels":b.channels,"duration":b.duration})
}
fn request(v: &Value) -> Request {
    Request {
        text: v["text"].as_str().unwrap().into(),
        who: v["whoUnits"].as_array().unwrap().iter().map(|v| id(v) as u16).collect(),
        role: v.get("role").cloned(),
        urgent: v["urgent"].clone(),
    }
}
fn read_request(r: &Request) -> Value {
    let mut v = json!({"text":r.text,"whoUnits":r.who,"urgent":r.urgent});
    if let Some(role) = &r.role {
        v["role"] = role.clone();
    }
    v
}
struct Model {
    local: LocalVoices<u64>,
    tickets: Vec<Ticket<u64>>,
    next_buffer: u64,
    calls: Vec<Value>,
    last: Value,
    decoding: Vec<(u64, Value)>,
}
impl Model {
    fn restore(v: &Value, init: &Value) -> Self {
        let s = &v["local"];
        let jobs = s["jobs"].as_array().unwrap().iter().map(id).collect::<Vec<_>>();
        let queue = s["queue"].as_array().unwrap().iter().map(id).collect::<Vec<_>>();
        let decoding = v["decoding"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|pair| (id(&pair[0]), pair[1].clone()))
            .collect::<Vec<_>>();
        let tickets = v["tickets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                let tid = id(&t["id"]);
                let cached = t["cached"] == true;
                Ticket::from_state(TicketState {
                    id: tid,
                    cached,
                    request: if cached { None } else { Some(request(&t["request"])) },
                    key: t["key"].as_str().unwrap_or("").into(),
                    context: t["context"].as_u64().unwrap_or(0),
                    priority: t["pri"].as_f64().unwrap_or(0.0),
                    state: match t["state"].as_str().unwrap() {
                        "pending" => State::Pending,
                        "ready" => State::Ready,
                        "cancelled" => State::Cancelled,
                        "failed" => State::Failed,
                        _ => panic!("state"),
                    },
                    stage: if queue.contains(&tid) {
                        Stage::Queued
                    } else if decoding.iter().any(|(id, _)| *id == tid) {
                        Stage::Decode
                    } else if jobs.contains(&tid) {
                        Stage::Headers
                    } else {
                        Stage::Done
                    },
                    buffer: t.get("buffer").filter(|b| !b.is_null()).map(buffer),
                    voice: t["voice"].as_str().map(str::to_owned),
                    aborted: t["aborted"] == true,
                    header_voice: decoding
                        .iter()
                        .find(|(id, _)| *id == tid)
                        .and_then(|(_, v)| v["command"]["voice"].as_str().map(str::to_owned)),
                })
            })
            .collect::<Vec<_>>();
        let find = |i: &Value| tickets.iter().find(|t| t.id() == id(i)).unwrap().clone();
        let mut local = LocalVoices::new(init["timeout"].as_f64().unwrap_or(5000.0));
        local.load_state(LocalState {
            available: s["available"] == true,
            voices: s["voices"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().into()).collect(),
            bytes: id(&s["bytes"]) as usize,
            active: id(&s["active"]) as usize,
            cache: s["cache"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pair| {
                    (
                        pair[0].as_str().unwrap().into(),
                        Entry { buffer: buffer(&pair[1]["buffer"]), voice: pair[1]["voice"].as_str().unwrap().into() },
                    )
                })
                .collect(),
            jobs: s["jobs"].as_array().unwrap().iter().map(find).collect(),
            queue: s["queue"].as_array().unwrap().iter().map(find).collect(),
            next: id(&v["next"]),
        });
        Self {
            local,
            tickets,
            next_buffer: id(&v["nextBuffer"]),
            calls: v["calls"].as_array().unwrap().clone(),
            last: v["last"].clone(),
            decoding,
        }
    }
    fn read(&self) -> Value {
        let s = self.local.snapshot();
        let tickets=self.tickets.iter().map(|t|{let t=t.snapshot();let mut v=json!({"id":t.id,"cached":t.cached,"state":t.state.as_str(),"buffer":t.buffer.as_ref().map(read_buffer),"voice":t.voice});if !t.cached{for(k,x)in json!({"key":t.key,"request":read_request(t.request.as_ref().unwrap()),"context":t.context,"pri":t.priority,"aborted":t.aborted}).as_object().unwrap(){v[k]=x.clone();}}v}).collect::<Vec<_>>();
        let mut v = json!({"local":{"available":s.available,"voices":s.voices,"bytes":s.bytes,"active":s.active,"cache":s.cache.iter().map(|(k,v)|json!([k,{"buffer":read_buffer(&v.buffer),"voice":v.voice}])).collect::<Vec<_>>(),"jobs":s.jobs.iter().map(Ticket::id).collect::<Vec<_>>(),"queue":s.queue.iter().map(Ticket::id).collect::<Vec<_>>()},"next":s.next,"nextBuffer":self.next_buffer,"tickets":tickets,"calls":self.calls,"last":self.last});
        if !self.decoding.is_empty() {
            v["decoding"] = json!(self.decoding);
        }
        v
    }
    fn effects(&mut self, c: &Value) {
        while !self.local.effects.is_empty() {
            for e in std::mem::take(&mut self.local.effects) {
                match e{
            Effect::Fetch{ticket,context,request,timeout}=>self.calls.push(json!({"fn":"POST","id":ticket.id(),"key":request.json(),"context":context,"timeout":timeout,"headers":{"X-NGC-Voice":"1","Content-Type":"application/json"}})),
            Effect::Abort(id)=>self.calls.push(json!({"fn":"abort","id":id})),
            Effect::ReadBody(t)=>{self.calls.push(json!({"fn":"body","id":t.id()}));self.local.body(&t,c["bytes"].as_u64().unwrap_or(100)as usize);},
            Effect::Decode{ticket,context}=>{self.calls.push(json!({"fn":"decode","id":ticket.id(),"bytes":c["bytes"].as_u64().unwrap_or(100),"context":context}));if c["decodeError"]==true{self.local.failed(&ticket);}else if c["holdDecode"]==true{self.decoding.push((ticket.id(),json!({"id":ticket.id(),"byteLength":c["bytes"].as_u64().unwrap_or(100),"command":c})));}else{self.decoded(&ticket,c);}}
        }
            }
        }
    }
    fn decoded(&mut self, ticket: &Ticket<u64>, c: &Value) {
        let b = Decoded {
            data: self.next_buffer,
            length: c["length"].as_u64().unwrap_or(16000) as usize,
            channels: c["channels"].as_u64().unwrap_or(1) as usize,
            duration: c["duration"].as_f64().unwrap_or(1.0),
        };
        self.next_buffer += 1;
        self.local.decoded(ticket, b);
    }
    fn step(&mut self, c: &Value) {
        self.calls.clear();
        self.last = Value::Null;
        match c["op"].as_str().unwrap() {
            "prepare" => {
                let context = if c["context"] == false { None } else { Some((1, c["canDecode"] != false)) };
                if let Some(t) = self.local.prepare(context, &c["request"]) {
                    self.last = json!(t.id());
                    self.tickets.push(t);
                }
            }
            "cancel" => {
                let t = self.tickets.iter().find(|t| t.id() == id(&c["id"])).unwrap();
                self.local.cancel(t);
            }
            "stop" => self.local.stop(),
            "decoded" => {
                let i = self.decoding.iter().position(|(i, _)| *i == id(&c["id"])).unwrap();
                let (_, data) = self.decoding.remove(i);
                let t = self.tickets.iter().find(|t| t.id() == id(&c["id"])).unwrap().clone();
                if c["error"] == true {
                    self.local.failed(&t);
                } else {
                    self.decoded(&t, &data["command"]);
                }
            }
            "complete" => {
                let t = self.tickets.iter().find(|t| t.id() == id(&c["id"])).unwrap();
                if c["error"] == true {
                    self.local.failed(t);
                } else {
                    self.local.headers(
                        t,
                        c["ok"] != false,
                        c["count"].as_f64().unwrap_or(100.0),
                        c["voice"].as_str().map(str::to_owned),
                    );
                }
            }
            _ => panic!("operation"),
        }
        self.effects(c);
    }
}
#[test]
fn complete_local_synthesis_jobs_and_owned_cache_match_source() {
    let mut restore = Acc::new("local voice complete restore", Tol::EXACT);
    let mut next = Acc::new("local voice jobs/cache/real pending requests", Tol::EXACT);
    let mut count = 0;
    for fixture in ["radio/localvoices.reference.json", "radio/local-decoding.reference.json"] {
        for c in Golden::load(fixture).cases() {
            for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
                let at = format!("{}/{i}", c["name"]);
                let mut m = Model::restore(&s["state"], &c["input"]);
                restore.json(&m.read(), &s["state"], &at);
                m.step(&s["input"]);
                next.json(&m.read(), &s["next"], &at);
                count += 1;
            }
        }
    }
    println!("{count} independent whole localvoice operations");
    assert!(restore.report());
    assert!(next.report());
}
fn probe(init: &Value) -> Value {
    let mut p = Probe::new(init["noFetcher"] != true);
    let mut calls = vec![];
    while !p.effects.is_empty() {
        for effect in std::mem::take(&mut p.effects) {
            let cfg = &init["attempts"][p.attempt as usize];
            match effect {
                ProbeEffect::Version | ProbeEffect::Capabilities => {
                    let cap = effect == ProbeEffect::Capabilities;
                    let url = if cap { "/__voice" } else { "/version.json" };
                    calls.push(json!({"fn":"timeout","ms":4000}));
                    let mut fetch = json!({"fn":"fetch","url":url});
                    if cap {
                        fetch["headers"] = json!({"X-NGC-Voice":"1"});
                    }
                    calls.push(fetch);
                    if cfg[if cap { "capError" } else { "versionError" }] == true {
                        p.error();
                        continue;
                    }
                    let ok = cfg[if cap { "capOk" } else { "versionOk" }] != false;
                    if ok {
                        calls.push(json!({"fn":"json","url":url}));
                        if cfg[if cap { "capJsonError" } else { "versionJsonError" }] == true {
                            p.error();
                            continue;
                        }
                    }
                    if cap {
                        p.capabilities(
                            ok,
                            &cfg.get("cap").cloned().unwrap_or(json!({"available":true,"voices":["Local David"]})),
                        );
                    } else {
                        p.version(ok, Some(cfg["speech"].as_str().unwrap_or("windows")));
                    }
                }
                ProbeEffect::RetryAfter300Ms => {
                    calls.push(json!({"fn":"wait","ms":300}));
                    p.retry();
                }
            }
        }
    }
    assert_eq!(p.stage, ProbeStage::Done);
    json!({"ready":p.available,"available":p.available,"voices":p.voices,"queued":0,"active":0,"calls":calls})
}
#[test]
fn actual_capability_probe_retries_and_filtered_voices_match_source() {
    let mut a = Acc::new("local speech actual capability probe", Tol::EXACT);
    for c in Golden::load("radio/local-probe.reference.json").cases() {
        a.json(&probe(&c["input"]["args"][0]), &c["output"], c["name"].as_str().unwrap());
    }
    assert!(a.report());
}
#[test]
fn native_oversize_failure_is_opt_in_and_does_not_hold_an_active_slot() {
    for (policy, expected) in
        [(l::OversizePolicy::SourcePending, State::Pending), (l::OversizePolicy::NativeFailOversize, State::Failed)]
    {
        let mut local = LocalVoices::<u64>::new(5000.0);
        let mut p = Probe::new(true);
        p.version(true, Some("windows"));
        p.capabilities(true, &json!({"available":true,"voices":["Local"]}));
        local.set_probe(&p);
        local.oversize = policy;
        let t = local.prepare(Some((1, true)), &json!({"text":"test","who":"marine"})).unwrap();
        local.headers(&t, true, 0.0, None);
        local.body(&t, 2500001);
        assert_eq!(t.state(), expected);
        assert_eq!(local.active(), 0);
        assert!(local.snapshot().jobs.is_empty());
        assert!(t.snapshot().buffer.is_none());
    }
}

#[test]
fn evicted_real_pcm_remains_owned_by_playback_and_is_released_after_cancellation() {
    use std::sync::Arc;
    let mut local = LocalVoices::<Arc<Vec<f32>>>::new(5000.0);
    let mut probe = Probe::new(true);
    probe.version(true, Some("windows"));
    probe.capabilities(true, &json!({"available":true,"voices":["Local"]}));
    local.set_probe(&probe);
    let pcm = Arc::new(vec![0.0; 16]);
    let weak = Arc::downgrade(&pcm);
    let playing = local.prepare(Some((1, true)), &json!({"text":"first","who":"marine"})).unwrap();
    local.headers(&playing, true, 16.0, None);
    local.body(&playing, 16);
    local.decoded(&playing, Decoded { data: pcm, length: 16, channels: 1, duration: 0.001 });
    local.effects.clear();
    for i in 0..40 {
        let t = local.prepare(Some((1, true)), &json!({"text":format!("line{i}"),"who":"marine"})).unwrap();
        local.headers(&t, true, 16.0, None);
        local.body(&t, 16);
        local.decoded(&t, Decoded { data: Arc::new(vec![0.0; 16]), length: 16, channels: 1, duration: 0.001 });
        local.effects.clear();
    }
    assert!(weak.upgrade().is_some());
    local.cancel(&playing);
    assert!(weak.upgrade().is_none());
}
