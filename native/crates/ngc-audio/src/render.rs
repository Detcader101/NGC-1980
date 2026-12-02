//! The graph rendered to samples, a render quantum (128 frames) at a time, as the Web Audio specification describes
//! (§ 2.4 Rendering an Audio Graph, § 4 Channel Up-Mixing and Down-Mixing, and each node's section). What a browser
//! may choose for itself and this chooses as Chrome does (measured with tools/audio-ab.mjs) is said where it is done.
//!
//! **Threads.** A [`Renderer`] lives on the audio thread. The game thread's [`crate::AudioCtx`] sends it commands
//! through a lock-free queue ([`crate::ring`]); everything that allocates (a node's state, a buffer's samples, a
//! wave's tables, a convolver's partitions) is built on the game thread and moved through the queue. The renderer
//! applies the commands whose time has come at the start of each quantum, renders, and sends back the nodes it has
//! finished with (to be dropped on the game thread). [`Renderer::render`] never allocates, frees or locks.
//!
//! **Node lifetime.** The JS drops its reference to a one-shot node (a `blip`'s oscillator) and the browser collects
//! it when it can no longer sound. The port says the same with [`crate::AudioCtx::release`] (not a WebAudio call, not
//! on the tape): a released source is finished when it has ended (or was never started); a released processing node
//! when nothing is connected into it any more. A finished node's connections are removed and its slot reused.

use crate::automation::{Automation, Ev, Ty};
pub use crate::biquad::Biquad;
pub use crate::bufsrc::BufSrc;
use crate::ring::{Consumer, Producer};
use crate::tape::{Kind, ParamName};
use crate::timeline::{Event, EventKind};
use crate::wave::WaveTables;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Frames in a render quantum.
pub const QUANTUM: usize = 128;
pub use crate::automation::MAX_EVENTS;
const NO_EDGE: u32 = u32::MAX;
const AUDIO_IN: u8 = u8::MAX;

type Block = [f32; QUANTUM];

/// A buffer's samples, shared read-only with the audio thread.
#[derive(Debug)]
pub struct AudioBufferData {
    pub sample_rate: f64,
    pub length: usize,
    pub channels: Vec<Vec<f32>>,
}

/// A node as the queue names it: its slot and the slot's generation (a command for a node that has been freed, its
/// slot since reused, is ignored).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ref {
    pub slot: u32,
    pub generation: u32,
}

/// One `AudioParam` on the audio thread.
#[derive(Debug)]
pub struct ParamState {
    pub name: ParamName,
    /// The automation, as Chrome keeps and computes it ([`crate::automation`]). At most [`MAX_EVENTS`] events are
    /// kept: past ones are pruned as Chrome prunes them; if the game scheduled more future events than that, the
    /// oldest would be dropped (it never does).
    pub auto: Automation,
    pub min: f32,
    pub max: f32,
    pub k_rate: bool,
    /// the computed values of the current quantum
    pub vals: Block,
    /// the intrinsic value: the last value computed, or what the value setter assigned since (Chrome's
    /// `intrinsic_value_`, carried from quantum to quantum)
    pub cur: f32,
    /// the spec's `defaultValue` (what a NaN becomes)
    pub default_value: f32,
    /// Chrome's `HasSampleAccurateValues` for this quantum (an oscillator chooses its a-rate or k-rate path by it)
    pub sa: bool,
}

/// What a node computes with.
pub enum Dsp {
    Destination,
    Gain,
    Biquad(Box<Biquad>),
    Oscillator(Box<Osc>),
    BufferSource(Box<BufSrc>),
    StereoPanner,
    ConstantSource(Box<Sched>),
    Compressor(Box<Compressor>),
    Convolver(Box<Convolver>),
    WaveShaper(Box<Shaper>),
    Analyser(Box<Analyser>),
}

/// Start and stop of a scheduled source (`AudioScheduledSourceNode`), in frames: the first frame that plays and the
/// first that does not, as Chromium turns times into frames ([`time_to_frame`], read in its audio_utilities.cc and
/// confirmed by probes: a start at 13056 / 48000 s, whose product with 48000 is 13056.000000000002, is frame 13056; an
/// oscillator then skips that frame, see [`Osc::process`]). The specification leaves the rounding open.
#[derive(Debug, Clone, Copy)]
pub struct Sched {
    pub started: bool,
    /// the first frame that plays
    pub start: f64,
    /// the first frame that does not
    pub stop: f64,
    pub ended: bool,
}

impl Default for Sched {
    fn default() -> Sched {
        Sched { started: false, start: f64::INFINITY, stop: f64::INFINITY, ended: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterType {
    Lowpass,
    Highpass,
    Bandpass,
    Lowshelf,
    Highshelf,
    Peaking,
    Notch,
    Allpass,
}

impl FilterType {
    pub fn parse(s: &str) -> Option<FilterType> {
        Some(match s {
            "lowpass" => FilterType::Lowpass,
            "highpass" => FilterType::Highpass,
            "bandpass" => FilterType::Bandpass,
            "lowshelf" => FilterType::Lowshelf,
            "highshelf" => FilterType::Highshelf,
            "peaking" => FilterType::Peaking,
            "notch" => FilterType::Notch,
            "allpass" => FilterType::Allpass,
            _ => return None,
        })
    }
}

/// `OscillatorNode`'s state.
pub struct Osc {
    pub sched: Sched,
    pub wave: Arc<WaveTables>,
    /// read position in the table, in table points (Chrome's `virtual_read_index`)
    pub phase: f64,
    /// the start time (clamped to `currentTime`), for the sub-frame start
    pub start_time: f64,
    pub playing: bool,
}

/// `WaveShaperNode`'s curve.
pub struct Shaper {
    pub curve: Option<Arc<[f32]>>,
}

/// `AnalyserNode`: passes its input through and keeps the last `fft_size` frames (down-mixed to mono); publishes
/// their peak magnitude (what `audio.js`'s `peak()` computes from `getFloatTimeDomainData`).
pub struct Analyser {
    pub ring: Vec<f32>,
    pub pos: usize,
    pub peak: Arc<AtomicU32>,
}

/// `DynamicsCompressorNode`: Chromium's `DynamicsCompressor` ([`crate::compressor`]).
pub struct Compressor {
    pub dc: crate::compressor::DynamicsCompressor,
    /// `reduction`, published for reads (dB, once per quantum)
    pub reduction: Arc<AtomicU32>,
}

/// `ConvolverNode`: Chromium's convolution reverb ([`crate::reverb`]).
pub struct Convolver {
    pub ir: Option<Box<ConvIr>>,
}

/// An impulse response made into Chromium's `Reverb` ([`crate::reverb`]); built on the game thread.
pub struct ConvIr {
    /// the response's length in frames (Chrome's tail time is this over the rate)
    pub length: usize,
    pub reverb: crate::reverb::Reverb,
}

/// One node on the audio thread.
pub struct NodeState {
    pub generation: u32,
    pub kind: Kind,
    pub released: bool,
    pub first_in: u32,
    pub params: Vec<ParamState>,
    pub dsp: Dsp,
    pub out: [Block; 2],
    pub out_ch: usize,
    /// Chrome's silence hint on the output bus (`AudioBus::IsSilent`)
    pub silent: bool,
    /// Chrome's `last_non_silent_time_`: the end of the last quantum whose input was not silent
    pub last_non_silent: f64,
}

/// The default value, nominal range and rate of each parameter (spec: each node's section).
pub fn param_spec(kind: Kind, p: ParamName, sample_rate: f64) -> (f64, f32, f32, bool) {
    let big = f32::MAX;
    let nyq = (sample_rate / 2.0) as f32;
    match (kind, p) {
        (Kind::Gain, ParamName::Gain) => (1.0, -big, big, false),
        (Kind::Biquad, ParamName::Frequency) => (350.0, 0.0, nyq, false),
        (Kind::Biquad, ParamName::Detune) => (0.0, -153600.0, 153600.0, false),
        (Kind::Biquad, ParamName::Q) => (1.0, -big, big, false),
        (Kind::Biquad, ParamName::Gain) => (0.0, -big, 1541.0, false),
        (Kind::Oscillator, ParamName::Frequency) => (440.0, -nyq, nyq, false),
        (Kind::Oscillator, ParamName::Detune) => (0.0, -153600.0, 153600.0, false),
        (Kind::BufferSource, ParamName::PlaybackRate) => (1.0, -big, big, true),
        (Kind::BufferSource, ParamName::Detune) => (0.0, -big, big, true),
        (Kind::StereoPanner, ParamName::Pan) => (0.0, -1.0, 1.0, false),
        (Kind::ConstantSource, ParamName::Offset) => (1.0, -big, big, false),
        (Kind::Compressor, ParamName::Threshold) => (-24.0, -100.0, 0.0, true),
        (Kind::Compressor, ParamName::Knee) => (30.0, 0.0, 40.0, true),
        (Kind::Compressor, ParamName::Ratio) => (12.0, 1.0, 20.0, true),
        (Kind::Compressor, ParamName::Attack) => (0.003, 0.0, 1.0, true),
        (Kind::Compressor, ParamName::Release) => (0.25, 0.0, 1.0, true),
        _ => panic!("{kind:?} has no {p:?}"),
    }
}

impl NodeState {
    /// A new node's state (built on the game thread). `basic_sine`: the oscillator's default wave.
    pub fn new(kind: Kind, sample_rate: f64, generation: u32, basic_sine: Option<Arc<WaveTables>>) -> Box<NodeState> {
        let params = kind
            .params()
            .iter()
            .map(|&p| {
                let (def, min, max, k_rate) = param_spec(kind, p, sample_rate);
                ParamState {
                    name: p,
                    auto: Automation::new(),
                    min,
                    max,
                    k_rate,
                    vals: [0.0; QUANTUM],
                    cur: def as f32,
                    default_value: def as f32,
                    sa: false,
                }
            })
            .collect();
        let dsp = match kind {
            Kind::Destination => Dsp::Destination,
            Kind::Gain => Dsp::Gain,
            Kind::Biquad => Dsp::Biquad(Box::default()),
            Kind::Oscillator => Dsp::Oscillator(Box::new(Osc {
                sched: Sched::default(),
                wave: basic_sine.expect("an oscillator needs the sine tables"),
                phase: 0.0,
                start_time: 0.0,
                playing: false,
            })),
            Kind::BufferSource => Dsp::BufferSource(Box::default()),
            Kind::StereoPanner => Dsp::StereoPanner,
            Kind::ConstantSource => Dsp::ConstantSource(Box::default()),
            Kind::Compressor => Dsp::Compressor(Box::new(Compressor {
                dc: crate::compressor::DynamicsCompressor::new(sample_rate),
                reduction: Arc::new(AtomicU32::new(0)),
            })),
            Kind::Convolver => Dsp::Convolver(Box::new(Convolver { ir: None })),
            Kind::WaveShaper => Dsp::WaveShaper(Box::new(Shaper { curve: None })),
            Kind::Analyser => {
                Dsp::Analyser(Box::new(Analyser { ring: vec![0.0; 2048], pos: 0, peak: Arc::new(AtomicU32::new(0)) }))
            }
        };
        Box::new(NodeState {
            generation,
            kind,
            released: false,
            first_in: NO_EDGE,
            params,
            dsp,
            out: [[0.0; QUANTUM]; 2],
            out_ch: 1,
            silent: true,
            last_non_silent: 0.0,
        })
    }

    fn param_index(&self, p: ParamName) -> Option<usize> {
        self.params.iter().position(|q| q.name == p)
    }

    /// Has this node stopped making sound for good (a source that has ended)?
    /// Chrome's `LatencyTime() + TailTime()` (s): how long the node goes on after its input falls silent. Gain,
    /// panner and wave shaper (no oversampling): 0; biquad: from its poles ([`crate::tail`]); convolver: the
    /// response's length; analyser: `kMaxFFTSize` (32768) frames; compressor: its look-ahead plus
    /// `5 kMeteringReleaseTimeConstant`.
    fn tail_latency(&self, sr: f64) -> f64 {
        match &self.dsp {
            Dsp::Biquad(b) => b.tail,
            Dsp::Convolver(c) => c.ir.as_ref().map_or(0.0, |ir| ir.length as f64 / sr),
            Dsp::Analyser(_) => 32768.0 / sr,
            Dsp::Compressor(c) => c.dc.tail_latency(),
            // `WaveShaperHandler::SetCurve`: no tail when the curve maps 0 to 0 (`WaveShaperCurveValue(0.0)`, in
            // double), else an infinite one (the node never falls silent)
            Dsp::WaveShaper(w) => match w.curve.as_deref() {
                Some(c) if !c.is_empty() => {
                    let n = c.len();
                    let vi = 0.5 * (0.0f32 + 1.0) as f64 * (n - 1) as f64;
                    let out = if vi >= (n - 1) as f64 {
                        c[n - 1] as f64
                    } else {
                        let i1 = vi as usize;
                        let f = vi - i1 as f64;
                        (1.0 - f) * c[i1] as f64 + f * c[i1 + 1] as f64
                    };
                    if out == 0.0 { 0.0 } else { f64::INFINITY }
                }
                _ => 0.0,
            },
            _ => 0.0,
        }
    }

    fn ended(&self) -> bool {
        match &self.dsp {
            Dsp::Oscillator(o) => o.sched.ended || !o.sched.started,
            Dsp::BufferSource(b) => b.sched.ended || !b.sched.started,
            Dsp::ConstantSource(s) => s.ended || !s.started,
            _ => false,
        }
    }
}

/// A command from the game thread, applied when the renderer's time reaches `at`.
pub struct Timed {
    pub at: f64,
    pub cmd: Cmd,
}

/// What the game thread asks of the audio thread.
pub enum Cmd {
    Create {
        slot: u32,
        state: Box<NodeState>,
    },
    FilterType {
        node: Ref,
        ty: FilterType,
    },
    Wave {
        node: Ref,
        wave: Arc<WaveTables>,
    },
    Buffer {
        node: Ref,
        buffer: Option<Arc<AudioBufferData>>,
    },
    Loop {
        node: Ref,
        on: bool,
    },
    LoopStart {
        node: Ref,
        t: f64,
    },
    LoopEnd {
        node: Ref,
        t: f64,
    },
    Curve {
        node: Ref,
        curve: Option<Arc<[f32]>>,
    },
    ConvolverIr {
        node: Ref,
        ir: Option<Box<ConvIr>>,
    },
    /// `setValueAtTime` (and the `value` setter, `setter`: which also assigns the param's intrinsic value),
    /// `setTargetAtTime`
    Event {
        node: Ref,
        param: ParamName,
        ev: Event,
        setter: bool,
    },
    /// a ramp (`at` of the command is when it was scheduled)
    Ramp {
        node: Ref,
        param: ParamName,
        kind: EventKind,
        v: f64,
        t: f64,
    },
    Cancel {
        node: Ref,
        param: ParamName,
        t: f64,
    },
    Connect {
        from: Ref,
        to: Ref,
        param: Option<ParamName>,
    },
    Disconnect {
        from: Ref,
        to: Option<(Ref, Option<ParamName>)>,
    },
    Start {
        node: Ref,
        when: f64,
        offset: Option<f64>,
        duration: Option<f64>,
    },
    Stop {
        node: Ref,
        when: f64,
    },
    Release {
        node: Ref,
    },
}

/// What the audio thread sends back.
pub enum Back {
    /// a finished node: its slot is free again; its state is dropped on the game thread
    Freed { slot: u32, state: Box<NodeState> },
    /// a replaced heavy state (an impulse response), to be dropped on the game thread
    Drop(Box<ConvIr>),
}

#[derive(Clone, Copy)]
struct Edge {
    from: u32,
    to: u32,
    /// AUDIO_IN, or the index of the param on `to`
    param: u8,
    next_in: u32,
    live: bool,
}

/// The audio thread's side. See the module's notes.
pub struct Renderer {
    sr: f64,
    frame: u64,
    clock: Arc<AtomicU64>,
    nodes: Vec<Option<Box<NodeState>>>,
    edges: Vec<Edge>,
    free_edges: Vec<u32>,
    order: Vec<u32>,
    order_dirty: bool,
    indeg: Vec<u32>,
    queue: Vec<u32>,
    rx: Consumer<Timed>,
    back: Producer<Back>,
    mix: [Block; 2],
    pmix: Block,
    stash: [Block; 2],
    stash_pos: usize,
    /// a command that arrived for a node already freed (counted, for the tests)
    pub stale: u64,
    /// events dropped because a parameter's list was full
    pub dropped_events: u64,
    volume: Volume,
    /// the volume applied to the last frame handed out, and the smoothing per frame (10 ms)
    vol_cur: f32,
    vol_k: f32,
}

/// The program's master volume (not WebAudio): a linear gain on everything [`Renderer::render`] hands the device,
/// shared lock-free between the game thread (which sets it, through [`crate::AudioCtx::volume`]) and the audio
/// thread (which reads it once per `render` call and glides to it per frame with a 10 ms time constant, so a change
/// makes no click). 1 (the default) leaves the samples untouched; [`Renderer::quantum`] (the tests and the A/B)
/// never applies it.
#[derive(Clone, Debug)]
pub struct Volume(Arc<AtomicU32>);
impl Volume {
    fn new(v: f32) -> Volume {
        Volume(Arc::new(AtomicU32::new(v.to_bits())))
    }
    /// Set the master volume (linear, 0 = silent, 1 = as the game mixes it); a negative value is 0, a non-finite
    /// one is ignored.
    pub fn set(&self, v: f32) {
        if v.is_finite() {
            self.0.store(v.max(0.0).to_bits(), Ordering::Relaxed);
        }
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

impl Renderer {
    pub(crate) fn new(
        sample_rate: f64,
        max_nodes: usize,
        max_edges: usize,
        rx: Consumer<Timed>,
        back: Producer<Back>,
        clock: Arc<AtomicU64>,
    ) -> Renderer {
        let mut nodes: Vec<Option<Box<NodeState>>> = (0..max_nodes).map(|_| None).collect();
        nodes[0] = Some(NodeState::new(Kind::Destination, sample_rate, 0, None));
        let edges = vec![Edge { from: 0, to: 0, param: 0, next_in: NO_EDGE, live: false }; max_edges];
        Renderer {
            sr: sample_rate,
            frame: 0,
            clock,
            nodes,
            free_edges: (0..max_edges as u32).rev().collect(),
            edges,
            order: Vec::with_capacity(max_nodes),
            order_dirty: true,
            indeg: vec![0; max_nodes],
            queue: Vec::with_capacity(max_nodes),
            rx,
            back,
            mix: [[0.0; QUANTUM]; 2],
            pmix: [0.0; QUANTUM],
            stash: [[0.0; QUANTUM]; 2],
            stash_pos: QUANTUM,
            stale: 0,
            dropped_events: 0,
            volume: Volume::new(1.0),
            vol_cur: 1.0,
            vol_k: (1.0 - (-1.0 / (sample_rate * 0.01)).exp()) as f32,
        }
    }

    /// The master volume's handle (see [`Volume`]).
    pub fn volume(&self) -> Volume {
        self.volume.clone()
    }

    pub fn sample_rate(&self) -> f64 {
        self.sr
    }
    /// Frames rendered so far.
    pub fn frame(&self) -> u64 {
        self.frame
    }
    /// Live nodes (the destination included).
    pub fn live_nodes(&self) -> usize {
        self.nodes.iter().filter(|n| n.is_some()).count()
    }

    /// Fill `out` (interleaved stereo, L R L R ...) with the next frames, times the master volume ([`Volume`]).
    /// Never allocates, frees or locks.
    pub fn render(&mut self, out: &mut [f32]) {
        let target = self.volume.get();
        let mut i = 0;
        while i + 1 < out.len() {
            if self.stash_pos == QUANTUM {
                self.quantum();
                self.stash_pos = 0;
            }
            if self.vol_cur != target {
                self.vol_cur += (target - self.vol_cur) * self.vol_k;
                // (in f32 the glide stalls about 7e-6 short of 0.25: snap once inaudibly close)
                if (target - self.vol_cur).abs() < 1e-4 {
                    self.vol_cur = target;
                }
            }
            out[i] = self.stash[0][self.stash_pos] * self.vol_cur;
            out[i + 1] = self.stash[1][self.stash_pos] * self.vol_cur;
            self.stash_pos += 1;
            i += 2;
        }
    }

    /// Render one quantum; the result is the stereo block returned.
    pub fn quantum(&mut self) -> &[Block; 2] {
        let t0 = self.frame as f64 / self.sr;
        self.apply(t0);
        if self.order_dirty {
            self.sort();
        }
        for k in 0..self.order.len() {
            let slot = self.order[k] as usize;
            self.process(slot, t0);
        }
        let dest = self.nodes[0].as_ref().unwrap();
        self.stash = dest.out;
        self.collect();
        self.frame += QUANTUM as u64;
        self.clock.store(self.frame, Ordering::Release);
        &self.stash
    }

    // ---------------------------------------------------------------- commands
    fn node_mut(&mut self, r: Ref) -> Option<&mut NodeState> {
        match self.nodes.get_mut(r.slot as usize) {
            Some(Some(n)) if n.generation == r.generation => Some(n),
            _ => None,
        }
    }

    fn apply(&mut self, t0: f64) {
        while let Some(c) = self.rx.peek() {
            if c.at > t0 {
                break;
            }
            let Timed { at, cmd } = self.rx.pop().unwrap();
            self.apply_one(at, cmd, t0);
        }
    }

    fn apply_one(&mut self, at: f64, cmd: Cmd, now: f64) {
        let mut stale = false;
        let sr = self.sr;
        match cmd {
            Cmd::Create { slot, state } => {
                debug_assert!(self.nodes[slot as usize].is_none());
                self.nodes[slot as usize] = Some(state);
                self.order_dirty = true;
            }
            Cmd::FilterType { node, ty } => match self.node_mut(node).map(|n| &mut n.dsp) {
                Some(Dsp::Biquad(b)) => {
                    b.set_type(ty);
                }
                _ => stale = true,
            },
            Cmd::Wave { node, wave } => match self.node_mut(node).map(|n| &mut n.dsp) {
                // the phase is kept (spec: "When this attribute is set, the phase of the oscillator MUST be conserved")
                Some(Dsp::Oscillator(o)) => o.wave = wave,
                _ => stale = true,
            },
            Cmd::Buffer { node, buffer } => match self.node_mut(node) {
                Some(NodeState { dsp: Dsp::BufferSource(b), params, .. }) => {
                    // `playbackRate.value == 1 && detune.value == 0` (the intrinsic values, as the main thread reads
                    // them)
                    let rate_one = params[0].cur == 1.0 && params[1].cur == 0.0;
                    b.set_buffer(buffer, rate_one);
                }
                _ => stale = true,
            },
            Cmd::Loop { node, on } => match self.node_mut(node).map(|n| &mut n.dsp) {
                Some(Dsp::BufferSource(b)) => b.set_loop(on),
                _ => stale = true,
            },
            Cmd::LoopStart { node, t } => match self.node_mut(node).map(|n| &mut n.dsp) {
                Some(Dsp::BufferSource(b)) => b.set_loop_start(t),
                _ => stale = true,
            },
            Cmd::LoopEnd { node, t } => match self.node_mut(node).map(|n| &mut n.dsp) {
                Some(Dsp::BufferSource(b)) => b.set_loop_end(t),
                _ => stale = true,
            },
            Cmd::Curve { node, curve } => match self.node_mut(node).map(|n| &mut n.dsp) {
                Some(Dsp::WaveShaper(s)) => s.curve = curve,
                _ => stale = true,
            },
            Cmd::ConvolverIr { node, ir } => {
                let mut old = None;
                match self.node_mut(node).map(|n| &mut n.dsp) {
                    Some(Dsp::Convolver(c)) => old = std::mem::replace(&mut c.ir, ir),
                    _ => stale = true,
                }
                if let Some(o) = old {
                    let _ = self.back.push(Back::Drop(o));
                }
            }
            Cmd::Event { node, param, ev, setter } => {
                let frame = (now * sr).round() as u64;
                match self.node_mut(node).and_then(|n| n.param_index(param).map(|i| &mut n.params[i])) {
                    Some(p) => {
                        let before = p.auto.dropped;
                        let v = ev.v as f32;
                        let e = match ev.kind {
                            // `AudioParam::setValue`: `SetValue(v)` (the intrinsic value, clamped to the nominal
                            // range), then `setValueAtTime(intrinsic value, currentTime)`
                            EventKind::Set if setter => {
                                p.cur = vclip(v, p.min, p.max);
                                Ev::set_value(p.cur, ev.t)
                            }
                            EventKind::Set => Ev::set_value(v, ev.t),
                            // `SetTargetAtTime` with a time constant of 0 inserts a SetValue
                            EventKind::Target if ev.tc == 0.0 => Ev::set_value(v, ev.t),
                            EventKind::Target => Ev::set_target(v, ev.t, ev.tc),
                            EventKind::Linear | EventKind::Exp => unreachable!("ramps come as Cmd::Ramp"),
                        };
                        p.auto.insert(e, frame, sr);
                        self.dropped_events += p.auto.dropped - before;
                    }
                    None => stale = true,
                }
            }
            Cmd::Ramp { node, param, kind, v, t } => {
                let frame = (now * sr).round() as u64;
                match self.node_mut(node).and_then(|n| n.param_index(param).map(|i| &mut n.params[i])) {
                    Some(p) => {
                        let before = p.auto.dropped;
                        // `initial_value`: the intrinsic value when the ramp is scheduled; `call_time`: the time
                        let ty =
                            if kind == EventKind::Linear { Ty::LinearRampToValue } else { Ty::ExponentialRampToValue };
                        p.auto.insert(Ev::ramp(ty, v as f32, t, p.cur, at), frame, sr);
                        self.dropped_events += p.auto.dropped - before;
                    }
                    None => stale = true,
                }
            }
            Cmd::Cancel { node, param, t } => {
                match self.node_mut(node).and_then(|n| n.param_index(param).map(|i| &mut n.params[i])) {
                    Some(p) => p.auto.cancel_scheduled_values(t),
                    None => stale = true,
                }
            }
            Cmd::Connect { from, to, param } => {
                let ok = self.node_mut(from).is_some();
                let pi = match self.node_mut(to) {
                    Some(n) => match param {
                        None => Some(AUDIO_IN),
                        Some(p) => n.param_index(p).map(|i| i as u8),
                    },
                    None => None,
                };
                match (ok, pi) {
                    (true, Some(pi)) => self.connect(from.slot, to.slot, pi),
                    _ => stale = true,
                }
            }
            Cmd::Disconnect { from, to } => {
                if self.node_mut(from).is_none() {
                    stale = true;
                } else {
                    let target = match to {
                        None => None,
                        Some((to, param)) => {
                            let pi = match self.node_mut(to) {
                                Some(n) => match param {
                                    None => Some(AUDIO_IN),
                                    Some(p) => n.param_index(p).map(|i| i as u8),
                                },
                                None => None,
                            };
                            match pi {
                                Some(pi) => Some((to.slot, pi)),
                                None => {
                                    stale = true;
                                    Some((u32::MAX, 0))
                                }
                            }
                        }
                    };
                    self.disconnect(from.slot, target);
                }
            }
            Cmd::Start { node, when, offset, duration } => match self.node_mut(node) {
                Some(NodeState { dsp: Dsp::Oscillator(o), .. }) => {
                    o.start_time = start_sched(&mut o.sched, when, at, sr)
                }
                Some(NodeState { dsp: Dsp::ConstantSource(s), .. }) => {
                    start_sched(&mut *s, when, at, sr);
                }
                Some(NodeState { dsp: Dsp::BufferSource(b), params, .. }) => {
                    let rate_one = params[0].cur == 1.0 && params[1].cur == 0.0;
                    let t = start_sched(&mut b.sched, when, at, sr);
                    b.start(t, offset, duration, rate_one);
                }
                _ => stale = true,
            },
            Cmd::Stop { node, when } => match self.node_mut(node).map(|n| &mut n.dsp) {
                Some(Dsp::Oscillator(o)) => o.sched.stop = time_to_frame(when, sr),
                Some(Dsp::ConstantSource(s)) => s.stop = time_to_frame(when, sr),
                Some(Dsp::BufferSource(b)) => b.sched.stop = time_to_frame(when, sr),
                _ => stale = true,
            },
            Cmd::Release { node } => match self.node_mut(node) {
                Some(n) => n.released = true,
                None => stale = true,
            },
        }
        self.stale += stale as u64;
    }

    fn connect(&mut self, from: u32, to: u32, param: u8) {
        // the same connection twice is one connection
        let mut e = self.nodes[to as usize].as_ref().unwrap().first_in;
        while e != NO_EDGE {
            let ed = self.edges[e as usize];
            if ed.from == from && ed.param == param {
                return;
            }
            e = ed.next_in;
        }
        let Some(i) = self.free_edges.pop() else {
            self.stale += 1;
            return;
        };
        let n = self.nodes[to as usize].as_mut().unwrap();
        self.edges[i as usize] = Edge { from, to, param, next_in: n.first_in, live: true };
        n.first_in = i;
        self.order_dirty = true;
    }

    /// Remove the edges from `from` (to `target` = (slot, param) only, when given).
    fn disconnect(&mut self, from: u32, target: Option<(u32, u8)>) {
        for i in 0..self.edges.len() {
            let ed = self.edges[i];
            if ed.live && ed.from == from && target.is_none_or(|(s, p)| ed.to == s && ed.param == p) {
                self.unlink(i as u32);
            }
        }
    }

    fn unlink(&mut self, i: u32) {
        let ed = self.edges[i as usize];
        if let Some(n) = self.nodes[ed.to as usize].as_mut() {
            if n.first_in == i {
                n.first_in = ed.next_in;
            } else {
                let mut e = n.first_in;
                while e != NO_EDGE {
                    let nx = self.edges[e as usize].next_in;
                    if nx == i {
                        self.edges[e as usize].next_in = ed.next_in;
                        break;
                    }
                    e = nx;
                }
            }
        }
        self.edges[i as usize].live = false;
        self.free_edges.push(i);
        self.order_dirty = true;
    }

    /// Kahn's order over the live nodes (a cycle's nodes are left out: they output silence, as the specification
    /// says of a cycle without a DelayNode).
    fn sort(&mut self) {
        self.order.clear();
        self.queue.clear();
        for v in self.indeg.iter_mut() {
            *v = 0;
        }
        for ed in self.edges.iter().filter(|e| e.live) {
            self.indeg[ed.to as usize] += 1;
        }
        for (s, n) in self.nodes.iter_mut().enumerate() {
            if let Some(n) = n {
                if self.indeg[s] == 0 {
                    self.queue.push(s as u32);
                } else {
                    n.out = [[0.0; QUANTUM]; 2];
                    n.out_ch = 1;
                }
            }
        }
        let mut qi = 0;
        while qi < self.queue.len() {
            let s = self.queue[qi];
            qi += 1;
            self.order.push(s);
            for ed in self.edges.iter().filter(|e| e.live && e.from == s) {
                let d = &mut self.indeg[ed.to as usize];
                *d -= 1;
                if *d == 0 {
                    self.queue.push(ed.to);
                }
            }
        }
        self.order_dirty = false;
    }

    /// Free the released nodes that can no longer sound.
    fn collect(&mut self) {
        // the next quantum's time: a released processing node with nothing connected into it is let go once it
        // would propagate silence then (its tail has rung out, as Chrome lets a node with a tail go), so freeing it
        // changes no sample
        let t_next = (self.frame + QUANTUM as u64) as f64 / self.sr;
        for s in 1..self.nodes.len() {
            let done = match &self.nodes[s] {
                Some(n) => {
                    n.released
                        && if n.kind.is_source() {
                            n.ended()
                        } else {
                            n.first_in == NO_EDGE && n.last_non_silent + n.tail_latency(self.sr) < t_next
                        }
                }
                None => false,
            };
            if !done {
                continue;
            }
            for i in 0..self.edges.len() {
                let ed = self.edges[i];
                if ed.live && (ed.from == s as u32 || ed.to == s as u32) {
                    self.unlink(i as u32);
                }
            }
            let state = self.nodes[s].take().unwrap();
            if let Err(Back::Freed { slot, .. }) = self.back.push(Back::Freed { slot: s as u32, state }) {
                // cannot happen: the queue holds as many entries as there are slots; the slot stays empty
                self.stale += slot as u64 * 0 + 1;
            }
            self.order_dirty = true;
        }
    }

    // ---------------------------------------------------------------- processing
    fn process(&mut self, slot: usize, t0: f64) {
        let sr = self.sr;
        // the inputs: audio summed (with up-mixing), params computed
        let mut node = self.nodes[slot].take().unwrap();
        let mut in_ch = 0usize;
        self.mix = [[0.0; QUANTUM]; 2];
        // Chrome's silence hints: the input is silent when every output connected into it is (none connected:
        // silent)
        let mut silent_inputs = true;
        let mut connected = false;
        let mut e = node.first_in;
        while e != NO_EDGE {
            let ed = self.edges[e as usize];
            if ed.param == AUDIO_IN {
                let src = self.nodes[ed.from as usize].as_ref().unwrap();
                mix_into(&mut self.mix, &mut in_ch, &src.out, src.out_ch);
                connected = true;
                silent_inputs &= src.silent;
            }
            e = ed.next_in;
        }
        if in_ch == 0 {
            in_ch = 1;
        }
        // Chrome computes a source's params only in a quantum where it plays (`UpdateSchedulingInfo` first, and
        // nothing more when it gives no frames): before its start and after its end its timeline stands still, and
        // the events scheduled meanwhile are clamped to the time of its first played quantum
        let f0 = (t0 * sr).round();
        let plays = match &node.dsp {
            Dsp::Oscillator(o) => o.sched.in_quantum(f0),
            Dsp::BufferSource(b) => b.sched.in_quantum(f0),
            Dsp::ConstantSource(s) => s.in_quantum(f0),
            _ => true,
        };
        for pi in 0..node.params.len() {
            if !plays {
                break;
            }
            self.pmix = [0.0; QUANTUM];
            let mut has_in = false;
            let mut e = node.first_in;
            while e != NO_EDGE {
                let ed = self.edges[e as usize];
                if ed.param as usize == pi {
                    has_in = true;
                    let src = self.nodes[ed.from as usize].as_ref().unwrap();
                    for i in 0..QUANTUM {
                        // down-mix to mono (speakers: 0.5 (L + R))
                        self.pmix[i] +=
                            if src.out_ch == 2 { 0.5 * (src.out[0][i] + src.out[1][i]) } else { src.out[0][i] };
                    }
                }
                e = ed.next_in;
            }
            compute_param(&mut node.params[pi], t0, sr, if has_in { Some(&self.pmix) } else { None });
        }
        // Chrome's `AudioHandler::ProcessIfNecessary`: when the inputs are silent and the node "propagates silence"
        // (a source not started or finished; any other node once its last non-silent input is older than its latency
        // and tail), the outputs are silenced and only the params computed (above); the node's state stands still
        let propagates = match &node.dsp {
            Dsp::Oscillator(o) => !o.sched.started || o.sched.ended,
            Dsp::BufferSource(b) => !b.sched.started || b.sched.ended,
            Dsp::ConstantSource(s) => !s.started || s.ended,
            Dsp::Destination => false,
            _ => node.last_non_silent + node.tail_latency(sr) < t0,
        };
        let silenced = silent_inputs && propagates;
        if !silent_inputs {
            node.last_non_silent = (f0 + QUANTUM as f64) / sr;
        }
        if silenced {
            node.out = [[0.0; QUANTUM]; 2];
            node.silent = true;
            self.nodes[slot] = Some(node);
            return;
        }
        // what the node's own processing says of its output
        node.silent = match &node.dsp {
            Dsp::Oscillator(_) | Dsp::BufferSource(_) => !plays,
            // a k-rate offset of 0 zeroes the bus
            Dsp::ConstantSource(_) => !plays || (!node.params[0].sa && node.params[0].vals[0] == 0.0),
            // not connected, a silent input (`CopyWith...GainFrom`), or a k-rate gain of 0
            Dsp::Gain => !connected || silent_inputs || (!node.params[0].sa && node.params[0].vals[0] == 0.0),
            Dsp::StereoPanner => !connected,
            _ => false,
        };
        let mix = &self.mix;
        let NodeState { dsp, params, out, out_ch, .. } = &mut *node;
        match dsp {
            Dsp::Destination => {
                // channelCount 2, "explicit": a mono input is up-mixed
                *out = *mix;
                if in_ch == 1 {
                    out[1] = out[0];
                }
                *out_ch = 2;
            }
            Dsp::Gain => {
                let g = &params[0].vals;
                for c in 0..in_ch {
                    for i in 0..QUANTUM {
                        out[c][i] = mix[c][i] * g[i];
                    }
                }
                *out_ch = in_ch;
            }
            Dsp::Biquad(b) => {
                b.process(mix, in_ch, params, sr, out);
                *out_ch = in_ch;
            }
            Dsp::Oscillator(o) => {
                o.process(&params[0], &params[1], t0, sr, &mut out[0]);
                *out_ch = 1;
            }
            Dsp::BufferSource(b) => {
                *out_ch = b.process(params, (t0 * sr).round(), sr, out);
            }
            Dsp::ConstantSource(s) => {
                let v = &params[0].vals;
                let f0 = (t0 * sr).round();
                for i in 0..QUANTUM {
                    out[0][i] = if s.plays(f0 + i as f64) { v[i] } else { 0.0 };
                }
                if f0 + QUANTUM as f64 >= s.stop {
                    s.ended = true;
                }
                *out_ch = 1;
            }
            Dsp::StereoPanner => {
                // Chromium's `StereoPannerHandler::Process` and `StereoPanner` (platform/audio/stereo_panner.cc, tag
                // 156.0.8078.47; BSD-3-Clause, Copyright 2014 The Chromium Authors): with sample-accurate pan values,
                // per frame in double (`fdlibm::cos` / `sin` of the pan's angle, the product rounded once); with a
                // fixed pan, the gains rounded to float and applied in float (`Vsmul`, `Vsma`)
                use ngc_core::jsmath as m;
                const PI_OVER_TWO: f64 = std::f64::consts::FRAC_PI_2;
                let (l_in, r_in) = (mix[0], if in_ch > 1 { mix[1] } else { mix[0] });
                if params[0].sa {
                    let pan = &params[0].vals;
                    for i in 0..QUANTUM {
                        let p = (pan[i] as f64).clamp(-1.0, 1.0);
                        if in_ch == 1 {
                            let r = (p * 0.5 + 0.5) * PI_OVER_TWO;
                            let (gl, gr) = (m::cos(r), m::sin(r));
                            out[0][i] = (l_in[i] as f64 * gl) as f32;
                            out[1][i] = (l_in[i] as f64 * gr) as f32;
                        } else {
                            let r = (if p <= 0.0 { p + 1.0 } else { p }) * PI_OVER_TWO;
                            let (gl, gr) = (m::cos(r), m::sin(r));
                            let (l, rr) = (l_in[i] as f64, r_in[i] as f64);
                            if p <= 0.0 {
                                out[0][i] = (l + rr * gl) as f32;
                                out[1][i] = (rr * gr) as f32;
                            } else {
                                out[0][i] = (l * gl) as f32;
                                out[1][i] = (rr + l * gr) as f32;
                            }
                        }
                    }
                } else {
                    let target = params[0].vals[0].clamp(-1.0, 1.0);
                    if in_ch == 1 {
                        let r = (target as f64 * 0.5 + 0.5) * PI_OVER_TWO;
                        let (gl, gr) = (m::cos(r) as f32, m::sin(r) as f32);
                        for i in 0..QUANTUM {
                            out[1][i] = l_in[i] * gr;
                            out[0][i] = l_in[i] * gl;
                        }
                    } else {
                        let r = (if target <= 0.0 { target as f64 + 1.0 } else { target as f64 }) * PI_OVER_TWO;
                        let (gl, gr) = (m::cos(r) as f32, m::sin(r) as f32);
                        for i in 0..QUANTUM {
                            if target <= 0.0 {
                                out[0][i] = l_in[i] + r_in[i] * gl;
                                out[1][i] = r_in[i] * gr;
                            } else {
                                out[1][i] = r_in[i] + l_in[i] * gr;
                                out[0][i] = l_in[i] * gl;
                            }
                        }
                    }
                }
                *out_ch = 2;
            }
            Dsp::WaveShaper(s) => {
                for c in 0..in_ch {
                    for i in 0..QUANTUM {
                        out[c][i] = shape(s.curve.as_deref(), mix[c][i]);
                    }
                }
                *out_ch = in_ch;
            }
            Dsp::Analyser(a) => {
                let n = a.ring.len();
                for i in 0..QUANTUM {
                    let v = if in_ch == 2 { 0.5 * (mix[0][i] + mix[1][i]) } else { mix[0][i] };
                    a.ring[a.pos] = v;
                    a.pos = (a.pos + 1) % n;
                }
                let peak = a.ring.iter().fold(0.0f32, |p, v| p.max(v.abs()));
                a.peak.store(peak.to_bits(), Ordering::Relaxed);
                *out = *mix;
                *out_ch = in_ch;
            }
            Dsp::Compressor(c) => {
                // `DynamicsCompressorHandler::Process`: the five final values, the input bus, a stereo output
                let p = [params[0].vals[0], params[1].vals[0], params[2].vals[0], params[3].vals[0], params[4].vals[0]];
                c.dc.process(p, mix, in_ch, out);
                c.reduction.store(c.dc.reduction.to_bits(), Ordering::Relaxed);
                *out_ch = 2;
            }
            Dsp::Convolver(c) => {
                *out_ch = c.process(mix, in_ch, out);
            }
        }
        self.nodes[slot] = Some(node);
    }
}

impl Sched {
    #[inline]
    fn plays(&self, frame: f64) -> bool {
        self.started && frame >= self.start && frame < self.stop
    }
    /// `UpdateSchedulingInfo` gives frames in the quantum starting at frame `q`: started, not finished, its start
    /// before the quantum's end and its end after the quantum's start.
    fn in_quantum(&self, q: f64) -> bool {
        self.started && !self.ended && self.start < q + QUANTUM as f64 && self.stop > q
    }
}

/// Chromium's `TimeToSampleFrame(time, rate, kRoundUp)`: `time * rate` rounded to 1/1024 of a frame, then up. A time
/// of `frame / 48000` whose product with 48000 is a hair off `frame` is `frame`.
fn time_to_frame(t: f64, sr: f64) -> f64 {
    ((t * sr * 1024.0).round() / 1024.0).ceil()
}

/// `start(when)`: starts on `time_to_frame` of the start time clamped to `currentTime`; returns that time (an
/// oscillator's sub-frame start uses it).
fn start_sched(s: &mut Sched, when: f64, now: f64, sr: f64) -> f64 {
    s.started = true;
    // "If 0 is passed in for this value or if the value is less than currentTime, then the sound will start
    // playing immediately"
    let t = if when < now { now } else { when };
    s.start = time_to_frame(t, sr);
    t
}

/// Sum a node's output into a mix (spec § 4: mono up-mixed to stereo as L = R = M; the mix has the larger count).
fn mix_into(mix: &mut [Block; 2], mix_ch: &mut usize, src: &[Block; 2], src_ch: usize) {
    if src_ch == 2 && *mix_ch < 2 {
        if *mix_ch == 1 {
            mix[1] = mix[0];
        }
        *mix_ch = 2;
    }
    if *mix_ch == 0 {
        *mix_ch = src_ch;
    }
    for i in 0..QUANTUM {
        mix[0][i] += src[0][i];
    }
    if *mix_ch == 2 {
        let r = if src_ch == 2 { &src[1] } else { &src[0] };
        for i in 0..QUANTUM {
            mix[1][i] += r[i];
        }
    }
}

/// A parameter's values for this quantum, as Chrome's `AudioParamHandler::CalculateFinalValues` computes them:
/// - sample-accurate (an a-rate param whose timeline runs this quantum, `HasSampleAccurateValues`, or with an input
///   connected): `CalculateTimelineValues`, the timeline per frame (control rate = sample rate), clamped; the
///   intrinsic value becomes the last;
/// - otherwise (k-rate params, and a-rate ones with nothing running: Chrome's `Value()` / `FinalValue()`):
///   `ValueForContextTime`, one value (control rate = sample rate / 128), the intrinsic value when the timeline has
///   nothing to say;
///
/// Then the inputs summed (the first frame's only for k-rate), NaN to the default value, clamped to the nominal range.
fn compute_param(p: &mut ParamState, t0: f64, sr: f64, input: Option<&Block>) {
    let frame = (t0 * sr).round() as u64;
    p.sa = input.is_some() || p.auto.has_sample_accurate_values(frame, sr);
    if p.sa && !p.k_rate {
        let last =
            p.auto.values_for_frame_range(frame, frame + QUANTUM as u64, p.cur, &mut p.vals, sr, sr, p.min, p.max);
        p.cur = vclip(last, p.min, p.max);
        if let Some(inp) = input {
            let def = p.default_value;
            for i in 0..QUANTUM {
                let v = p.vals[i] + inp[i];
                p.vals[i] = vclip(if v.is_nan() { def } else { v }, p.min, p.max);
            }
        }
    } else {
        let mut v = p.cur;
        if let Some(tv) = p.auto.value_for_context_time(frame, sr, v, p.min, p.max) {
            v = tv;
        }
        p.cur = vclip(v, p.min, p.max);
        if let Some(inp) = input {
            let s = v + inp[0];
            v = vclip(if s.is_nan() { p.default_value } else { s }, p.min, p.max);
        }
        p.vals = [v; QUANTUM];
    }
}

/// `vector_math::Vclip` / `ClampTo` (SSE `max(min(x, hi), lo)`)
#[inline]
fn vclip(x: f32, lo: f32, hi: f32) -> f32 {
    let a = if x < hi { x } else { hi };
    if a > lo { a } else { lo }
}

// ---------------------------------------------------------------- the nodes' processing

impl Osc {
    /// Chromium's `OscillatorHandler::Process` (oscillator_handler.cc and cpu/x86/oscillator_kernel_sse2.cc,
    /// BSD-3-Clause, read for this port; the specification only asks for a band-limited waveform):
    /// - the first played quantum: a start a hair past its frame (`start * rate - startFrame > 0`) skips that frame and
    ///   begins one increment on; one a hair before begins that fraction of an increment on (frequency 0, i.e. no
    ///   offset, when the frequency is sample-accurate);
    /// - **k-rate** (neither `frequency` nor `detune` has automation running this quantum, Chrome's
    ///   `HasSampleAccurateValues`): one table pair for the quantum; four frames at a time with the read position in
    ///   float lanes (`v + k incr`, wrapped in float), `a + f (b - a)` within a table and between the two; the phase
    ///   then advances by `n * incr` (a float product) in double;
    /// - **a-rate**: per-frame increments `frequency * 2^(detune / 1200) * rate scale` (float), clamped to Nyquist;
    ///   four frames at a time with their own tables, the read positions summed in double, the fraction taken as
    ///   `float(position) - float(index)`; an increment below 0.3 table points per frame uses Chrome's Lagrange
    ///   interpolation (3 points from 0.16, 5 below) in double. The increments are indexed from the quantum's first
    ///   frame even when the oscillator starts later in it (as Chrome does).
    fn process(&mut self, freq: &ParamState, det: &ParamState, t0: f64, sr: f64, out: &mut Block) {
        let qs = (t0 * sr).round();
        out.fill(0.0);
        let s = self.sched;
        if !s.started || s.ended || s.start >= qs + QUANTUM as f64 {
            return;
        }
        if s.stop <= qs {
            self.sched.ended = true;
            return;
        }
        let offset = if s.start > qs { (s.start - qs) as usize } else { 0 };
        let end = if s.stop < qs + QUANTUM as f64 { (s.stop - qs) as usize } else { QUANTUM };
        if end <= offset {
            return;
        }
        if end < QUANTUM {
            self.sched.ended = true;
        }
        let w = self.wave.clone();
        let size = w.size as f64;
        let rate_scale = w.rate_scale as f32;
        let nyq = (sr / 2.0) as f32;
        let sa = freq.sa || det.sa;
        let mut frequency = 0.0f32;
        if !sa {
            frequency = freq.vals[0] * (det.vals[0] / 1200.0).exp2();
            frequency = clamp_frequency(frequency, nyq);
        }
        let mut vri = self.phase;
        let (mut dest, mut n) = (offset, end - offset);
        if !self.playing {
            self.playing = true;
            let sfo = self.start_time * sr - s.start;
            if sfo > 0.0 {
                dest += 1;
                n -= 1;
                vri += (1.0 - sfo) * frequency as f64 * rate_scale as f64;
            } else if sfo < 0.0 {
                vri = -sfo * frequency as f64 * rate_scale as f64;
            }
        }
        let o = &mut out[dest..dest + n];
        if sa {
            // CalculateSampleAccuratePhaseIncrements
            let mut pi = [0.0f32; QUANTUM];
            let mut final_scale = rate_scale;
            if freq.sa {
                pi = freq.vals;
            } else {
                final_scale *= freq.vals[0];
            }
            if det.sa {
                let k = 1.0f32 / 1200.0;
                for i in 0..QUANTUM {
                    let d = (det.vals[i] * k).exp2();
                    pi[i] = if freq.sa { d * pi[i] } else { d };
                }
            } else {
                final_scale *= (det.vals[0] / 1200.0).exp2();
            }
            for v in pi.iter_mut() {
                *v = clamp_frequency(*v, nyq) * final_scale;
            }
            vri = osc_arate(&w, o, vri, &pi);
        } else {
            vri = osc_krate(&w, o, vri, frequency, rate_scale);
        }
        let _ = size;
        self.phase = vri;
    }
}

/// `ClampFrequency`: within +-Nyquist, NaN to +Nyquist.
fn clamp_frequency(f: f32, nyq: f32) -> f32 {
    if f.is_nan() { nyq } else { f.clamp(-nyq, nyq) }
}

const INTERPOLATE_2_POINT: f32 = 0.3;
const INTERPOLATE_3_POINT: f32 = 0.16;

#[inline]
fn wrap_d(x: f64, size: f64) -> f64 {
    x - (x * (1.0 / size)).floor() * size
}

/// `DoInterpolation`
fn do_interpolation(vri: f64, incr: f32, mask: usize, tf: f32, lower: &[f32], higher: &[f32]) -> f32 {
    let mut sl = 0.0f64;
    let mut sh = 0.0f64;
    let i0 = vri as u32 as usize;
    if incr >= INTERPOLATE_2_POINT {
        let f = ((vri as f32) - i0 as f32) as f64;
        let (a, b) = (i0 & mask, (i0 + 1) & mask);
        sh = (1.0 - f) * higher[a] as f64 + f * higher[b] as f64;
        sl = (1.0 - f) * lower[a] as f64 + f * lower[b] as f64;
    } else if incr >= INTERPOLATE_3_POINT {
        let t = vri - i0 as f64;
        let a = [0.5 * t * (t - 1.0), 1.0 - t * t, 0.5 * t * (t + 1.0)];
        for (k, ak) in a.iter().enumerate() {
            let idx = (i0.wrapping_add(k).wrapping_sub(1)) & mask;
            sl += ak * lower[idx] as f64;
            sh += ak * higher[idx] as f64;
        }
    } else {
        let t = vri - i0 as f64;
        let t2 = t * t;
        let a = [
            t * (t2 - 1.0) * (t - 2.0) / 24.0,
            -t * (t - 1.0) * (t2 - 4.0) / 6.0,
            (t2 - 1.0) * (t2 - 4.0) / 4.0,
            -t * (t + 1.0) * (t2 - 4.0) / 6.0,
            t * (t2 - 1.0) * (t + 2.0) / 24.0,
        ];
        for (k, ak) in a.iter().enumerate() {
            let idx = (i0.wrapping_add(k).wrapping_sub(2)) & mask;
            sl += ak * lower[idx] as f64;
            sh += ak * higher[idx] as f64;
        }
    }
    ((1.0 - tf) as f64 * sh + tf as f64 * sl) as f32
}

/// `ProcessKRate` (with the SSE2 `ProcessKRateVector` and `ProcessKRateScalar`); returns the new read position.
fn osc_krate(w: &WaveTables, out: &mut [f32], vri: f64, frequency: f32, rate_scale: f32) -> f64 {
    let size = w.size;
    let mask = size - 1;
    let n = out.len();
    let (lo, hi, tf) = w.pick(frequency as f64);
    let (lower, higher) = (&w.tables[lo][..], &w.tables[hi][..]);
    let incr = frequency * rate_scale;
    let mut vri = vri;
    if incr >= INTERPOLATE_2_POINT {
        let sizef = size as f32;
        let inv = 1.0f32 / sizef;
        let wrap_ps = |x: f32| {
            let r = x * inv;
            let mut f = r as i32;
            if r < f as f32 {
                f -= 1;
            }
            x - f as f32 * sizef
        };
        let mut lanes = [0.0f32; 4];
        for (m, l) in lanes.iter_mut().enumerate() {
            *l = wrap_ps((vri + (m as f32 * incr) as f64) as f32);
        }
        let v_incr = 4.0 * incr;
        let k = n / 4 * 4;
        let mut i = 0;
        while i < k {
            for m in 0..4 {
                let r0 = (lanes[m] as i32 as usize) & mask;
                let r1 = (r0 + 1) & mask;
                let f = lanes[m] - r0 as f32;
                let sh = higher[r0] + f * (higher[r1] - higher[r0]);
                let sl = lower[r0] + f * (lower[r1] - lower[r0]);
                out[i + m] = sh + tf * (sl - sh);
                lanes[m] = wrap_ps(lanes[m] + v_incr);
            }
            i += 4;
        }
        // the scalar rest (none for a whole quantum)
        let mut v = wrap_d(vri + (k as f32 * incr) as f64, size as f64);
        while i < n {
            let i0 = v as u32 as usize;
            let f = (v as f32) - i0 as f32;
            let (r0, r1) = (i0 & mask, (i0 + 1) & mask);
            let sh = higher[r0] + f * (higher[r1] - higher[r0]);
            let sl = lower[r0] + f * (lower[r1] - lower[r0]);
            out[i] = sh + tf * (sl - sh);
            v = wrap_d(v + incr as f64, size as f64);
            i += 1;
        }
        vri += (n as f32 * incr) as f64;
        vri = wrap_d(vri, size as f64);
    } else {
        for o in out.iter_mut() {
            *o = do_interpolation(vri, incr.abs(), mask, tf, lower, higher);
            vri = wrap_d(vri + incr as f64, size as f64);
        }
    }
    vri
}

/// `ProcessARate` (the SSE2 `ProcessARateVectorKernel` four frames at a time, `DoInterpolation` for small
/// increments and the rest); `pi` the per-frame increments from the quantum's first frame.
fn osc_arate(w: &WaveTables, out: &mut [f32], vri: f64, pi: &[f32; QUANTUM]) -> f64 {
    let size = w.size;
    let sized = size as f64;
    let mask = size - 1;
    let rate_scale = w.rate_scale as f32;
    let inv_rate_scale = 1.0 / rate_scale;
    let n = out.len();
    let mut vri = vri;
    let mut k = 0;
    while k + 4 <= n {
        let big = (0..4).all(|m| pi[k + m].abs() >= INTERPOLATE_2_POINT);
        let mut tabs = [(0usize, 0usize, 0.0f32); 4];
        for (m, t) in tabs.iter_mut().enumerate() {
            *t = w.pick((inv_rate_scale * pi[k + m]) as f64);
        }
        if big {
            let s0 = pi[k] as f64;
            let s1 = s0 + pi[k + 1] as f64;
            let s2 = s1 + pi[k + 2] as f64;
            let s3 = s2 + pi[k + 3] as f64;
            let pos = [vri, vri + s0, vri + s1, vri + s2];
            for m in 0..4 {
                let p = {
                    let r = pos[m] * (1.0 / sized);
                    let mut f = r as i32;
                    if r < f as f64 {
                        f -= 1;
                    }
                    pos[m] - f as f64 * sized
                };
                let read0 = p as i32;
                let factor = (p as f32) - read0 as f32;
                let r0 = (read0 as usize) & mask;
                let r1 = (read0 as usize + 1) & mask;
                let (lo, hi, tf) = tabs[m];
                let (lower, higher) = (&w.tables[lo], &w.tables[hi]);
                let sh = higher[r0] + factor * (higher[r1] - higher[r0]);
                let sl = lower[r0] + factor * (lower[r1] - lower[r0]);
                out[k + m] = sh + tf * (sl - sh);
            }
            vri += s3;
            vri = wrap_d(vri, sized);
        } else {
            for m in 0..4 {
                let (lo, hi, tf) = tabs[m];
                out[k + m] = do_interpolation(vri, pi[k + m].abs(), mask, tf, &w.tables[lo], &w.tables[hi]);
                vri += pi[k + m] as f64;
                vri = wrap_d(vri, sized);
            }
        }
        k += 4;
    }
    while k < n {
        let incr = pi[k];
        let (lo, hi, tf) = w.pick((inv_rate_scale * incr) as f64);
        out[k] = do_interpolation(vri, incr.abs(), mask, tf, &w.tables[lo], &w.tables[hi]);
        vri += incr as f64;
        vri = wrap_d(vri, sized);
        k += 1;
    }
    vri
}

/// The wave shaper's curve as Chromium computes it (`WaveShaperHandler::WaveShaperCurveValues`,
/// modules/webaudio/wave_shaper_handler.cc, tag 156.0.8078.47; BSD-3-Clause, Copyright The Chromium Authors), in
/// float: `v = (x + 1) * float(0.5 * (N - 1))` clipped to `[0, N - 1]`, `i = trunc(v)`, the next point clamped to the
/// last, `f = v - i`, the output `f * (c[i + 1] - c[i]) + c[i]`. (The specification's formula, in double, until the
/// third pass: -143 dB from Chrome.)
fn shape(curve: Option<&[f32]>, x: f32) -> f32 {
    let Some(c) = curve else { return x };
    let n = c.len();
    let max_index = n - 1;
    let scale = (0.5 * (n - 1) as f64) as f32;
    let v = ((x + 1.0) * scale).max(0.0).min(max_index as f32);
    let i1 = (v as i32).clamp(0, max_index as i32) as usize;
    let i2 = (i1 + 1).min(max_index);
    let f = v - i1 as f32;
    f * (c[i2] - c[i1]) + c[i1]
}

impl ConvIr {
    /// `ConvolverHandler::SetBuffer`: `Reverb::TryCreate(response, 128, kMaxFftSize, normalize)` (on the game
    /// thread).
    pub fn new(ir: &AudioBufferData, normalize: bool) -> ConvIr {
        let chans: Vec<&[f32]> = ir.channels.iter().map(|c| &c[..]).collect();
        ConvIr {
            length: ir.length,
            reverb: crate::reverb::Reverb::new(&chans, ir.length, ir.sample_rate as f32, normalize),
        }
    }
}

impl Convolver {
    /// `ConvolverHandler::Process`: without a response, silence (one channel); else `Reverb::Process`.
    fn process(&mut self, x: &[Block; 2], ch: usize, out: &mut [Block; 2]) -> usize {
        let Some(ir) = self.ir.as_mut() else {
            out[0] = [0.0; QUANTUM];
            return 1;
        };
        ir.reverb.process(x, ch, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_target_follows_the_formula() {
        let sr = 48000.0;
        let mut p = ParamState {
            name: ParamName::Gain,
            auto: Automation::new(),
            min: -1e9,
            max: 1e9,
            k_rate: false,
            vals: [0.0; QUANTUM],
            cur: 0.0,
            default_value: 0.0,
            sa: false,
        };
        p.auto.insert(Ev::set_value(0.0, 0.0), 0, sr);
        p.auto.insert(Ev::set_target(1.0, 0.0, 0.05), 0, sr);
        let mut worst = 0.0f64;
        for q in 0..40 {
            let t0 = (q * QUANTUM) as f64 / sr;
            compute_param(&mut p, t0, sr, None);
            for i in 0..QUANTUM {
                let t = t0 + i as f64 / sr;
                let want = 1.0 - (-t / 0.05).exp();
                worst = worst.max((p.vals[i] as f64 - want).abs());
            }
        }
        assert!(worst < 1e-5, "worst {worst}");
    }
}
