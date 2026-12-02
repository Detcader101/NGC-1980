//! voice/samples.js: log8 PCM, greedy phrase/letter assembly and FIFO buffer identities.
//! The program fetches/decompresses assets and imports PcmBuffer into its audio graph.
use crate::commands::js_string;
use ngc_core::jsmath as m;
use serde_json::Value;
use std::{
    collections::VecDeque,
    sync::{Arc, OnceLock},
};
const DIGITS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "niner"];
pub fn speech_key(text: &str) -> String {
    let mut words = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_ascii_digit() {
            words.push(' ');
            words.push_str(DIGITS[c as usize - '0' as usize]);
            words.push(' ');
        } else if c == '\u{2019}' || c == '\'' {
            words.push('\'');
        } else if c.is_ascii_lowercase() || c == ' ' {
            words.push(c);
        } else {
            words.push(' ');
        }
    }
    words.split(' ').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}
pub fn decode_table() -> &'static [f32; 256] {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|n| {
            ((if n & 128 != 0 { -1.0 } else { 1.0 }) * m::expm1((n & 127) as f64 / 127.0 * m::log(256.0)) / 255.0)
                as f32
        })
    })
}
#[derive(Clone, Debug)]
pub struct PcmBuffer {
    pub rate: f64,
    pub samples: Vec<f32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferError {
    InvalidLength,
    Allocation,
}
/// Identity of the source's retained load promise. The host performs I/O; repeated calls return the same ticket.
#[derive(Clone, Debug)]
pub struct LoadTicket(Arc<()>);
impl LoadTicket {
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
/// Explicit native departure; the exact source FIFO policy remains the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CachePolicy {
    #[default]
    SourceFifo,
    NativeLru {
        max_decoded_bytes: usize,
    },
}
#[derive(Clone, Debug, Default)]
pub struct Samples {
    pub failed: bool,
    /// The source's pending load promise is retained after success/failure; this latch prevents any retry.
    pub load_started: bool,
    ticket: Option<LoadTicket>,
    policy: CachePolicy,
    index: Option<Value>,
    pcm: Option<Vec<u8>>,
    pending_index: Option<Value>,
    cache: VecDeque<(String, Arc<PcmBuffer>)>,
}
/// Owned loader/cache state. PCM handles retain their source identity on a snapshot restore.
#[derive(Clone, Debug)]
pub struct SamplesState {
    pub failed: bool,
    pub load_started: bool,
    pub ticket: Option<LoadTicket>,
    pub policy: CachePolicy,
    pub index: Option<Value>,
    pub pcm: Option<Vec<u8>>,
    pub pending_index: Option<Value>,
    pub cache: VecDeque<(String, Arc<PcmBuffer>)>,
}
impl Samples {
    pub fn with_cache_policy(policy: CachePolicy) -> Self {
        Self { policy, ..Self::default() }
    }
    pub fn decoded_cache_bytes(&self) -> usize {
        self.cache.iter().fold(0usize, |n, (_, b)| n.saturating_add(b.samples.len().saturating_mul(4)))
    }
    pub fn snapshot(&self) -> SamplesState {
        SamplesState {
            failed: self.failed,
            load_started: self.load_started,
            ticket: self.ticket.clone(),
            policy: self.policy,
            index: self.index.clone(),
            pcm: self.pcm.clone(),
            pending_index: self.pending_index.clone(),
            cache: self.cache.clone(),
        }
    }
    pub fn load_snapshot(&mut self, s: SamplesState) {
        self.failed = s.failed;
        self.load_started = s.load_started;
        self.ticket = s.ticket.or_else(|| s.load_started.then(|| LoadTicket(Arc::new(()))));
        self.policy = s.policy;
        self.index = s.index;
        self.pcm = s.pcm;
        self.pending_index = s.pending_index;
        self.cache = s.cache;
    }
    pub fn ready(&self) -> bool {
        self.pcm.is_some()
    }
    /// True once: host requests index.json. Later calls reuse the same source load, including after failure.
    pub fn start_load(&mut self) -> bool {
        if self.load_started {
            return false;
        }
        self.load_started = true;
        self.ticket = Some(LoadTicket(Arc::new(())));
        true
    }
    /// Same ticket every time; the first call also returns the source's index request filename.
    pub fn load_ticket(&mut self) -> (LoadTicket, Option<String>) {
        let first = self.start_load();
        (self.ticket.as_ref().unwrap().clone(), first.then(|| "index.json".to_owned()))
    }
    /// Host supplies its successful index response; Some(file) requests that asset and gzip decompression.
    pub fn accept_index(&mut self, index: Value) -> Option<String> {
        if !self.load_started || self.failed || self.ready() || self.pending_index.is_some() {
            return None;
        }
        if index["available"] == false {
            self.failed = true;
            return None;
        }
        let file = index.get("file").map(js_string).unwrap_or_else(|| "undefined".into());
        self.pending_index = Some(index);
        Some(file)
    }
    /// The byte count is checked strictly against index.samples, as in the source after decompression.
    pub fn accept_pcm(&mut self, pcm: Vec<u8>) -> bool {
        let Some(index) = self.pending_index.take() else {
            return false;
        };
        if index["samples"].as_f64() != Some(pcm.len() as f64) {
            self.failed = true;
            return false;
        }
        self.pcm = Some(pcm);
        self.index = Some(index);
        true
    }
    pub fn fail_load(&mut self) {
        if !self.ready() {
            self.failed = true;
            self.pending_index = None;
        }
    }
    pub fn cache_keys(&self) -> Vec<&str> {
        self.cache.iter().map(|(k, _)| k.as_str()).collect()
    }
    pub fn buffer(&mut self, text: &str, female: bool) -> Result<Option<Arc<PcmBuffer>>, BufferError> {
        let Some(pcm) = self.pcm.as_ref() else {
            return Ok(None);
        };
        let index = self.index.as_ref().unwrap();
        let key = speech_key(text);
        let voice = if female { "female" } else { "male" };
        let cache_key = format!("{voice}:{key}");
        if let Some(i) = self.cache.iter().position(|(k, _)| *k == cache_key) {
            let b = Arc::clone(&self.cache[i].1);
            if matches!(self.policy, CachePolicy::NativeLru { .. }) {
                let entry = self.cache.remove(i).unwrap();
                self.cache.push_back(entry);
            }
            return Ok(Some(b));
        }
        let truth = |v: &Value| match v {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
            Value::String(s) => !s.is_empty(),
            _ => true,
        };
        let bank = if truth(&index["clips"][voice]) { &index["clips"][voice] } else { &index["clips"]["male"] };
        let words = key.split(' ').collect::<Vec<_>>();
        let mut pieces = Vec::new();
        let mut p = 0;
        while p < words.len() {
            let mut clip = None;
            let mut n = (words.len() - p).min(32);
            while n > 0 {
                let name = words[p..p + n].join(" ");
                if let Some(c) = bank.get(&name).filter(|c| truth(c)) {
                    clip = Some(c);
                    break;
                }
                n -= 1;
            }
            if let Some(c) = clip {
                pieces.push(c);
                p += n;
            } else {
                for c in words[p].chars() {
                    if let Some(letter) = bank.get(c.to_string()).filter(|c| truth(c)) {
                        pieces.push(letter);
                    }
                }
                p += 1;
            }
        }
        if pieces.is_empty() {
            return Ok(None);
        }
        let rate = index["rate"].as_f64().unwrap_or(f64::NAN);
        let gap = m::round(rate * 0.008);
        let length = pieces.iter().fold(0.0, |n, c| n + c[1].as_f64().unwrap_or(f64::NAN) + gap);
        if !length.is_finite() || length < 0.0 || length > usize::MAX as f64 {
            return Err(BufferError::InvalidLength);
        }
        let mut samples = Vec::new();
        samples.try_reserve_exact(length as usize).map_err(|_| BufferError::Allocation)?;
        samples.resize(length as usize, 0.0);
        let mut offset = 0.0;
        for c in pieces {
            let start = c[0].as_f64().unwrap_or(f64::NAN);
            let count = c[1].as_f64().unwrap_or(f64::NAN);
            let mut j = 0.0;
            while j < count {
                let source = start + j;
                let target = offset + j;
                if target >= 0.0 && target.fract() == 0.0 && (target as usize) < samples.len() {
                    samples[target as usize] = if source >= 0.0 && source.fract() == 0.0 {
                        pcm.get(source as usize).map_or(f32::NAN, |b| decode_table()[*b as usize])
                    } else {
                        f32::NAN
                    };
                }
                j += 1.0;
            }
            offset += count + gap;
        }
        let b = Arc::new(PcmBuffer { rate, samples });
        self.cache.push_back((cache_key, Arc::clone(&b)));
        while self.cache.len() > 48
            || matches!(self.policy,CachePolicy::NativeLru{max_decoded_bytes} if self.decoded_cache_bytes()>max_decoded_bytes)
        {
            self.cache.pop_front();
        }
        Ok(Some(b))
    }
}
