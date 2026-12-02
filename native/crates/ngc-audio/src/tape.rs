//! What was asked of an [`crate::AudioCtx`]: the list of calls, with the context's time at each. The form is the one
//! the Node recorder (tools/golden/audio/_support/ctx.mjs) writes; that file's header and this one say the same:
//!
//! ```text
//! { sampleRate, calls: [ [time, name, ...arguments], ... ], buffers: [ { channels, length, sampleRate, sha256: [...] } ] }
//! ```
//! - nodes are numbered in creation order from 1; 0 is `ctx.destination`. Buffers and periodic waves have their own
//!   numbering, each from 0, in creation order.
//! - a node made: `[t, 'createGain', id]` (the factory's name: `createOscillator`, `createBiquadFilter`, ...)
//! - a buffer made: `[t, 'createBuffer', buffer, channels, length, sampleRate]`
//! - a periodic wave made: `[t, 'createPeriodicWave', wave, [real...], [imag...], disableNormalization | null]`
//!   (`null`: no constraints object was passed; the numbers as the `Float32Array`s hold them)
//! - a node attribute set: `[t, 'set', id, name, value]`: `type`, `loop`, `loopStart`, `loopEnd`, `buffer` (its
//!   number), `fftSize`, `normalize`, `curve` (numbers), `oversample`, `onended` (`'function'` or `null`)
//! - an `AudioParam`'s value set: `[t, 'value', id, param, v]`
//! - automation: `[t, 'setValueAtTime', id, param, v, time]`, `[t, 'linearRampToValueAtTime', id, param, v, time]`,
//!   `[t, 'exponentialRampToValueAtTime', id, param, v, time]`, `[t, 'setTargetAtTime', id, param, target, time,
//!   timeConstant]`, `[t, 'cancelScheduledValues', id, param, time]`
//! - `[t, 'connect', from, to]` or `[t, 'connect', from, to, param]`; `[t, 'disconnect', from]` or with the
//!   destination as `connect` writes it
//! - `[t, 'start', id, ...the arguments given]`, `[t, 'stop', id, ...the arguments given]`
//! - `[t, 'setPeriodicWave', id, wave]`
//! - a number JSON cannot carry (NaN, an infinity) is `null`
//!
//! A buffer's samples are not calls: the tape carries each channel's SHA-256 (its `f32` samples, little-endian) as
//! it is when the tape is taken. [`Tape::to_replay_json`] carries the samples themselves (for tools/audio-ab.mjs).

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The node kinds the game makes, by their factory on the context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Destination,
    Gain,
    Biquad,
    Oscillator,
    BufferSource,
    StereoPanner,
    ConstantSource,
    Compressor,
    Convolver,
    WaveShaper,
    Analyser,
}

impl Kind {
    /// `createGain`, ...
    pub fn factory(self) -> &'static str {
        match self {
            Kind::Destination => "destination",
            Kind::Gain => "createGain",
            Kind::Biquad => "createBiquadFilter",
            Kind::Oscillator => "createOscillator",
            Kind::BufferSource => "createBufferSource",
            Kind::StereoPanner => "createStereoPanner",
            Kind::ConstantSource => "createConstantSource",
            Kind::Compressor => "createDynamicsCompressor",
            Kind::Convolver => "createConvolver",
            Kind::WaveShaper => "createWaveShaper",
            Kind::Analyser => "createAnalyser",
        }
    }
    pub fn from_factory(s: &str) -> Option<Kind> {
        [
            Kind::Gain,
            Kind::Biquad,
            Kind::Oscillator,
            Kind::BufferSource,
            Kind::StereoPanner,
            Kind::ConstantSource,
            Kind::Compressor,
            Kind::Convolver,
            Kind::WaveShaper,
            Kind::Analyser,
        ]
        .into_iter()
        .find(|k| k.factory() == s)
    }
    /// The node's `AudioParam`s, in the order the renderer keeps them.
    pub fn params(self) -> &'static [ParamName] {
        use ParamName::*;
        match self {
            Kind::Gain => &[Gain],
            Kind::Biquad => &[Frequency, Detune, Q, Gain],
            Kind::Oscillator => &[Frequency, Detune],
            Kind::BufferSource => &[PlaybackRate, Detune],
            Kind::StereoPanner => &[Pan],
            Kind::ConstantSource => &[Offset],
            Kind::Compressor => &[Threshold, Knee, Ratio, Attack, Release],
            _ => &[],
        }
    }
    pub fn is_source(self) -> bool {
        matches!(self, Kind::Oscillator | Kind::BufferSource | Kind::ConstantSource)
    }
}

/// An `AudioParam` by its attribute name on the node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamName {
    Gain,
    Frequency,
    Detune,
    Q,
    PlaybackRate,
    Pan,
    Offset,
    Threshold,
    Knee,
    Ratio,
    Attack,
    Release,
}

impl ParamName {
    pub fn as_str(self) -> &'static str {
        match self {
            ParamName::Gain => "gain",
            ParamName::Frequency => "frequency",
            ParamName::Detune => "detune",
            ParamName::Q => "Q",
            ParamName::PlaybackRate => "playbackRate",
            ParamName::Pan => "pan",
            ParamName::Offset => "offset",
            ParamName::Threshold => "threshold",
            ParamName::Knee => "knee",
            ParamName::Ratio => "ratio",
            ParamName::Attack => "attack",
            ParamName::Release => "release",
        }
    }
}

/// A node attribute set (not an `AudioParam`).
#[derive(Clone, Debug, PartialEq)]
pub enum Attr {
    /// `type` (an oscillator's or a filter's)
    Type(String),
    Loop(bool),
    LoopStart(f64),
    LoopEnd(f64),
    /// `buffer` (its number), or `null`
    Buffer(Option<u32>),
    FftSize(f64),
    Normalize(bool),
    /// `curve` (as the `Float32Array` holds it), or `null`
    Curve(Option<Vec<f32>>),
    Oversample(String),
    /// `onended = function` (true) or `null` (false)
    OnEnded(bool),
}

/// One call, or one attribute set.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Create {
        id: u32,
        kind: Kind,
    },
    CreateBuffer {
        id: u32,
        channels: u32,
        length: u32,
        sample_rate: f64,
    },
    CreatePeriodicWave {
        id: u32,
        real: Vec<f32>,
        imag: Vec<f32>,
        disable_normalization: Option<bool>,
    },
    Set {
        id: u32,
        attr: Attr,
    },
    Value {
        id: u32,
        param: ParamName,
        v: f64,
    },
    SetValueAtTime {
        id: u32,
        param: ParamName,
        v: f64,
        time: f64,
    },
    LinearRampToValueAtTime {
        id: u32,
        param: ParamName,
        v: f64,
        time: f64,
    },
    ExponentialRampToValueAtTime {
        id: u32,
        param: ParamName,
        v: f64,
        time: f64,
    },
    SetTargetAtTime {
        id: u32,
        param: ParamName,
        v: f64,
        time: f64,
        tc: f64,
    },
    CancelScheduledValues {
        id: u32,
        param: ParamName,
        time: f64,
    },
    Connect {
        from: u32,
        to: u32,
        param: Option<ParamName>,
    },
    /// `disconnect()` (`to` = `None`) or `disconnect(destination)`
    Disconnect {
        from: u32,
        to: Option<(u32, Option<ParamName>)>,
    },
    Start {
        id: u32,
        args: Vec<f64>,
    },
    Stop {
        id: u32,
        args: Vec<f64>,
    },
    SetPeriodicWave {
        id: u32,
        wave: u32,
    },
}

/// A call and the context's `currentTime` when it was made.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub time: f64,
    pub call: Call,
}

/// A buffer made on the context: its shape and its samples as they are now.
#[derive(Clone, Debug, PartialEq)]
pub struct BufferRec {
    pub channels: u32,
    pub length: u32,
    pub sample_rate: f64,
    pub data: Vec<Vec<f32>>,
}

/// What was asked of a context: the calls in order and the buffers it made.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tape {
    pub sample_rate: f64,
    pub calls: Vec<Entry>,
    pub buffers: Vec<BufferRec>,
}

fn sha256_f32(d: &[f32]) -> String {
    let mut h = Sha256::new();
    for v in d {
        h.update(v.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn f32s(v: &[f32]) -> Value {
    Value::Array(v.iter().map(|x| json!(*x as f64)).collect())
}

impl Call {
    /// The row the Node recorder writes for the same call, without the time: `[name, ...arguments]`.
    pub fn to_json(&self) -> Vec<Value> {
        let p = |p: &ParamName| json!(p.as_str());
        match self {
            Call::Create { id, kind } => vec![json!(kind.factory()), json!(id)],
            Call::CreateBuffer { id, channels, length, sample_rate } => {
                vec![json!("createBuffer"), json!(id), json!(channels), json!(length), json!(sample_rate)]
            }
            Call::CreatePeriodicWave { id, real, imag, disable_normalization } => vec![
                json!("createPeriodicWave"),
                json!(id),
                f32s(real),
                f32s(imag),
                match disable_normalization {
                    Some(b) => json!(b),
                    None => Value::Null,
                },
            ],
            Call::Set { id, attr } => {
                let (name, v) = match attr {
                    Attr::Type(s) => ("type", json!(s)),
                    Attr::Loop(b) => ("loop", json!(b)),
                    Attr::LoopStart(x) => ("loopStart", json!(x)),
                    Attr::LoopEnd(x) => ("loopEnd", json!(x)),
                    Attr::Buffer(b) => ("buffer", b.map_or(Value::Null, |b| json!(b))),
                    Attr::FftSize(x) => ("fftSize", json!(x)),
                    Attr::Normalize(b) => ("normalize", json!(b)),
                    Attr::Curve(c) => ("curve", c.as_ref().map_or(Value::Null, |c| f32s(c))),
                    Attr::Oversample(s) => ("oversample", json!(s)),
                    Attr::OnEnded(f) => ("onended", if *f { json!("function") } else { Value::Null }),
                };
                vec![json!("set"), json!(id), json!(name), v]
            }
            Call::Value { id, param, v } => vec![json!("value"), json!(id), p(param), json!(v)],
            Call::SetValueAtTime { id, param, v, time } => {
                vec![json!("setValueAtTime"), json!(id), p(param), json!(v), json!(time)]
            }
            Call::LinearRampToValueAtTime { id, param, v, time } => {
                vec![json!("linearRampToValueAtTime"), json!(id), p(param), json!(v), json!(time)]
            }
            Call::ExponentialRampToValueAtTime { id, param, v, time } => {
                vec![json!("exponentialRampToValueAtTime"), json!(id), p(param), json!(v), json!(time)]
            }
            Call::SetTargetAtTime { id, param, v, time, tc } => {
                vec![json!("setTargetAtTime"), json!(id), p(param), json!(v), json!(time), json!(tc)]
            }
            Call::CancelScheduledValues { id, param, time } => {
                vec![json!("cancelScheduledValues"), json!(id), p(param), json!(time)]
            }
            Call::Connect { from, to, param } => {
                let mut r = vec![json!("connect"), json!(from), json!(to)];
                if let Some(q) = param {
                    r.push(p(q));
                }
                r
            }
            Call::Disconnect { from, to } => {
                let mut r = vec![json!("disconnect"), json!(from)];
                if let Some((to, param)) = to {
                    r.push(json!(to));
                    if let Some(q) = param {
                        r.push(p(q));
                    }
                }
                r
            }
            Call::Start { id, args } | Call::Stop { id, args } => {
                let mut r = vec![json!(if matches!(self, Call::Start { .. }) { "start" } else { "stop" }), json!(id)];
                r.extend(args.iter().map(|a| json!(a)));
                r
            }
            Call::SetPeriodicWave { id, wave } => vec![json!("setPeriodicWave"), json!(id), json!(wave)],
        }
    }
}

impl Tape {
    fn calls_json(&self) -> Value {
        Value::Array(
            self.calls
                .iter()
                .map(|e| {
                    let mut row = vec![json!(e.time)];
                    row.extend(e.call.to_json());
                    Value::Array(row)
                })
                .collect(),
        )
    }

    /// `{ sampleRate, calls, buffers }`, the form the Node recorder writes (buffers by their samples' SHA-256).
    pub fn to_json(&self) -> Value {
        let buffers: Vec<Value> = self
            .buffers
            .iter()
            .map(|b| {
                json!({ "channels": b.channels, "length": b.length, "sampleRate": b.sample_rate,
                    "sha256": b.data.iter().map(|d| sha256_f32(d)).collect::<Vec<_>>() })
            })
            .collect();
        json!({ "sampleRate": self.sample_rate, "calls": self.calls_json(), "buffers": buffers })
    }

    /// As [`Tape::to_json`], with each buffer's samples (`data: [[...], ...]`) instead of their hashes: what
    /// tools/audio-ab.mjs replays in a browser. Not a golden form.
    pub fn to_replay_json(&self) -> Value {
        let buffers: Vec<Value> = self
            .buffers
            .iter()
            .map(|b| {
                json!({ "channels": b.channels, "length": b.length, "sampleRate": b.sample_rate,
                    "data": b.data.iter().map(|d| f32s(d)).collect::<Vec<_>>() })
            })
            .collect();
        json!({ "sampleRate": self.sample_rate, "calls": self.calls_json(), "buffers": buffers })
    }
}
