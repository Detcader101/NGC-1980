//! [`AudioCtx`]: a WebAudio `AudioContext` for the game thread. A ported sound module makes the JS's calls on it,
//! with the JS's arguments, in the JS's order; it records them (a [`Tape`], what goldens compare) and, when it is
//! linked to a [`Renderer`], sends them to the audio thread.
//!
//! The names follow the JS in snake case: `c.createGain()` is [`AudioCtx::create_gain`], `g.gain.value = v` is
//! `ctx.set_value(g.gain(), v)`, `o.frequency.setTargetAtTime(v, t, k)` is
//! `ctx.set_target_at_time(o.frequency(), v, t, k)`, `a.connect(b)` is `ctx.connect(a, b)`, `a.connect(b.gain)` is
//! `ctx.connect_param(a, b.gain())`, `o.start()` / `o.start(t)` / `s.start(t, offset)` are `start` / `start_at` /
//! `start_offset` (each writes the arguments the JS gave). Nodes, buffers and waves are small `Copy` handles.
//!
//! **Reads.** `currentTime` is [`AudioCtx::current_time`]: `frame / sampleRate`, the frame being set by the caller
//! ([`AudioCtx::set_frame`], the exporter's clock) or, for a real-time context, the frames the renderer has made.
//! `param.value` is the automation timeline evaluated at `currentTime`, rounded to `f32` ([`AudioCtx::value`]); the
//! Node recorder answers the same (a browser answers with the value at its last rendered quantum, which this
//! approximates). `state` is `"running"`.
//!
//! **Not WebAudio:** [`AudioCtx::release`] says the JS dropped its last reference to a node (the browser would
//! collect it once silent); it is not on the tape. `random` is the JS's `Math.random` as the sound code sees it
//! (seeded in tests as the exporters seed it).

use crate::render::{AudioBufferData, Back, Cmd, ConvIr, FilterType, NodeState, Ref, Renderer, Timed, param_spec};
use crate::ring::{self, Consumer, Producer};
use crate::tape::{Attr, BufferRec, Call, Entry, Kind, ParamName, Tape};
use crate::timeline::{Event, EventKind, Timeline};
use crate::wave::{Basic, BasicTables, WaveTables};
use ngc_core::jsmath as m;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// A node made on a context (0 is the destination).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Node(pub u32);

/// An `AudioParam`: a node's parameter by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Param {
    pub node: Node,
    pub name: ParamName,
}

impl Node {
    pub fn param(self, name: ParamName) -> Param {
        Param { node: self, name }
    }
    pub fn gain(self) -> Param {
        self.param(ParamName::Gain)
    }
    pub fn frequency(self) -> Param {
        self.param(ParamName::Frequency)
    }
    pub fn detune(self) -> Param {
        self.param(ParamName::Detune)
    }
    #[allow(non_snake_case)]
    pub fn Q(self) -> Param {
        self.param(ParamName::Q)
    }
    pub fn playback_rate(self) -> Param {
        self.param(ParamName::PlaybackRate)
    }
    pub fn pan(self) -> Param {
        self.param(ParamName::Pan)
    }
    pub fn offset(self) -> Param {
        self.param(ParamName::Offset)
    }
    pub fn threshold(self) -> Param {
        self.param(ParamName::Threshold)
    }
    pub fn knee(self) -> Param {
        self.param(ParamName::Knee)
    }
    pub fn ratio(self) -> Param {
        self.param(ParamName::Ratio)
    }
    pub fn attack(self) -> Param {
        self.param(ParamName::Attack)
    }
    pub fn release(self) -> Param {
        self.param(ParamName::Release)
    }
}

/// An `AudioBuffer` made on a context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buffer(pub u32);

/// A `PeriodicWave` made on a context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wave(pub u32);

struct NodeInfo {
    kind: Kind,
    params: Vec<(ParamName, Timeline)>,
    /// on the renderer (when linked and not yet freed)
    r: Option<Ref>,
    /// a convolver's `normalize`
    normalize: bool,
    /// an analyser's or compressor's published value
    meter: Option<Arc<AtomicU32>>,
}

struct BufInfo {
    rec: BufferRec,
    shared: Option<Arc<AudioBufferData>>,
}

struct Link {
    tx: Producer<Timed>,
    rx: Consumer<Back>,
    overflow: VecDeque<Timed>,
    free: Vec<u32>,
    next: u32,
    gens: Vec<u32>,
    owner: Vec<u32>,
    basics: BasicTables,
    clock: Option<Arc<AtomicU64>>,
}

/// Sizes of a renderer.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// nodes alive at once (the destination included)
    pub max_nodes: usize,
    /// connections alive at once
    pub max_edges: usize,
    /// commands waiting for the audio thread before the game thread keeps them back
    pub queue: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { max_nodes: 1024, max_edges: 4096, queue: 16384 }
    }
}

/// See the module's notes.
pub struct AudioCtx {
    sample_rate: f64,
    frame: u64,
    /// keep the tape (goldens, the A/B tool); the program turns it off
    pub record: bool,
    tape: Tape,
    nodes: Vec<NodeInfo>,
    buffers: Vec<BufInfo>,
    waves: Vec<Arc<WaveTables>>,
    link: Option<Link>,
    /// the renderer's master volume (when linked)
    volume: Option<crate::render::Volume>,
    /// `Math.random` as the sound code sees it
    pub random: Box<dyn FnMut() -> f64 + Send>,
}

impl AudioCtx {
    /// A context that records only (no renderer). Its clock is [`AudioCtx::set_frame`]'s.
    pub fn new(sample_rate: f64) -> AudioCtx {
        AudioCtx {
            sample_rate,
            frame: 0,
            record: true,
            tape: Tape { sample_rate, calls: Vec::new(), buffers: Vec::new() },
            nodes: vec![NodeInfo {
                kind: Kind::Destination,
                params: Vec::new(),
                r: None,
                normalize: true,
                meter: None,
            }],
            buffers: Vec::new(),
            waves: Vec::new(),
            link: None,
            volume: None,
            random: {
                // a seeded generator (the JS uses Math.random; tests replace this with the exporters' seeded one)
                let mut r = ngc_core::rng::Mulberry32::new(0x1980);
                Box::new(move || r.next_f64())
            },
        }
    }

    /// A context and its renderer. `realtime`: the context's clock is the renderer's (frames rendered), as in the
    /// program; otherwise the caller moves the clock ([`AudioCtx::set_frame`]) and renders up to it (tests, the
    /// A/B tool): commands then wait in the queue until the renderer's time reaches theirs.
    pub fn with_renderer(sample_rate: f64, limits: Limits, realtime: bool) -> (AudioCtx, Renderer) {
        let (tx, rx_r) = ring::channel::<Timed>(limits.queue);
        let (back_tx, back_rx) = ring::channel::<Back>(limits.max_nodes + 64);
        let clock = Arc::new(AtomicU64::new(0));
        let r = Renderer::new(sample_rate, limits.max_nodes, limits.max_edges, rx_r, back_tx, clock.clone());
        let mut c = AudioCtx::new(sample_rate);
        c.nodes[0].r = Some(Ref { slot: 0, generation: 0 });
        c.link = Some(Link {
            tx,
            rx: back_rx,
            overflow: VecDeque::new(),
            free: Vec::new(),
            next: 1,
            gens: vec![0; limits.max_nodes],
            owner: vec![0; limits.max_nodes],
            basics: BasicTables::new(sample_rate),
            clock: if realtime { Some(clock) } else { None },
        });
        c.volume = Some(r.volume());
        (c, r)
    }

    /// The program's master volume (not WebAudio): a handle shared with the renderer, applied to what
    /// [`Renderer::render`] hands the device (smoothed over ~10 ms, never on the tape). `None` for a context
    /// without a renderer.
    pub fn volume(&self) -> Option<&crate::render::Volume> {
        self.volume.as_ref()
    }

    // ---------------------------------------------------------------- clock and reads
    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }
    /// `currentTime`
    pub fn current_time(&self) -> f64 {
        self.current_frame() as f64 / self.sample_rate
    }
    pub fn current_frame(&self) -> u64 {
        match self.link.as_ref().and_then(|l| l.clock.as_ref()) {
            Some(c) => c.load(Ordering::Acquire),
            None => self.frame,
        }
    }
    /// The exporter's clock: `currentTime = frame / sampleRate`. (Ignored by a real-time context.)
    pub fn set_frame(&mut self, frame: u64) {
        self.frame = frame;
    }
    /// `state`
    pub fn state(&self) -> &'static str {
        "running"
    }
    /// `ctx.destination`
    pub fn destination(&self) -> Node {
        Node(0)
    }
    /// What was asked so far.
    pub fn tape(&self) -> Tape {
        let mut t = self.tape.clone();
        t.buffers = self.buffers.iter().map(|b| b.rec.clone()).collect();
        t
    }
    /// `param.value`: the timeline at `currentTime`, as a float.
    pub fn value(&self, p: Param) -> f64 {
        let now = self.current_time();
        m::fround(self.timeline(p).value_at(now))
    }
    /// What an analyser has seen: the peak magnitude of its last `fftSize` frames (0 without a renderer).
    pub fn analyser_peak(&self, n: Node) -> f64 {
        self.nodes[n.0 as usize].meter.as_ref().map_or(0.0, |a| f32::from_bits(a.load(Ordering::Relaxed)) as f64)
    }
    /// The kind of a node.
    pub fn kind(&self, n: Node) -> Kind {
        self.nodes[n.0 as usize].kind
    }

    fn timeline(&self, p: Param) -> &Timeline {
        let info = &self.nodes[p.node.0 as usize];
        &info
            .params
            .iter()
            .find(|(n, _)| *n == p.name)
            .unwrap_or_else(|| panic!("node {} ({:?}) has no {:?}", p.node.0, info.kind, p.name))
            .1
    }
    fn timeline_mut(&mut self, p: Param) -> &mut Timeline {
        let info = &mut self.nodes[p.node.0 as usize];
        let kind = info.kind;
        &mut info
            .params
            .iter_mut()
            .find(|(n, _)| *n == p.name)
            .unwrap_or_else(|| panic!("node {} ({kind:?}) has no {:?}", p.node.0, p.name))
            .1
    }

    // ---------------------------------------------------------------- plumbing
    fn rec(&mut self, call: Call) {
        if self.record {
            let time = self.current_time();
            self.tape.calls.push(Entry { time, call });
        }
    }

    /// Take back what the audio thread has finished with (called on every call; the program may call it once a
    /// frame as well).
    pub fn poll(&mut self) {
        let Some(l) = self.link.as_mut() else { return };
        while let Some(b) = l.rx.pop() {
            if let Back::Freed { slot, state } = b {
                let id = l.owner[slot as usize] as usize;
                if let Some(info) = self.nodes.get_mut(id) {
                    if info.r.is_some_and(|r| r.slot == slot) {
                        info.r = None;
                        info.params = Vec::new();
                    }
                }
                l.gens[slot as usize] = l.gens[slot as usize].wrapping_add(1);
                l.free.push(slot);
                drop(state);
            }
        }
        while let Some(t) = l.overflow.pop_front() {
            if let Err(t) = l.tx.push(t) {
                l.overflow.push_front(t);
                break;
            }
        }
    }

    fn send(&mut self, cmd: Cmd) {
        let at = self.current_time();
        let Some(l) = self.link.as_mut() else { return };
        let t = Timed { at, cmd };
        if !l.overflow.is_empty() {
            l.overflow.push_back(t);
            return;
        }
        if let Err(t) = l.tx.push(t) {
            l.overflow.push_back(t);
        }
    }

    fn r(&self, n: Node) -> Option<Ref> {
        self.nodes[n.0 as usize].r
    }

    fn make(&mut self, kind: Kind) -> Node {
        self.poll();
        let id = self.nodes.len() as u32;
        let sr = self.sample_rate;
        let mut info = NodeInfo {
            kind,
            params: kind.params().iter().map(|&p| (p, Timeline::new(param_spec(kind, p, sr).0))).collect(),
            r: None,
            normalize: true,
            meter: None,
        };
        let made = self.link.as_mut().and_then(|l| {
            let slot = l.free.pop().or_else(|| {
                let s = l.next;
                ((s as usize) < l.gens.len()).then(|| {
                    l.next += 1;
                    s
                })
            })?;
            let generation = l.gens[slot as usize];
            l.owner[slot as usize] = id;
            Some((slot, generation, NodeState::new(kind, sr, generation, Some(l.basics.sine.clone()))))
        });
        // (out of slots, the node is recorded but makes no sound)
        if let Some((slot, generation, state)) = made {
            info.meter = match &state.dsp {
                crate::render::Dsp::Analyser(a) => Some(a.peak.clone()),
                crate::render::Dsp::Compressor(c) => Some(c.reduction.clone()),
                _ => None,
            };
            info.r = Some(Ref { slot, generation });
            self.nodes.push(info);
            self.send(Cmd::Create { slot, state });
        } else {
            self.nodes.push(info);
        }
        self.rec(Call::Create { id, kind });
        Node(id)
    }

    // ---------------------------------------------------------------- factories
    pub fn create_gain(&mut self) -> Node {
        self.make(Kind::Gain)
    }
    pub fn create_biquad_filter(&mut self) -> Node {
        self.make(Kind::Biquad)
    }
    pub fn create_oscillator(&mut self) -> Node {
        self.make(Kind::Oscillator)
    }
    pub fn create_buffer_source(&mut self) -> Node {
        self.make(Kind::BufferSource)
    }
    pub fn create_stereo_panner(&mut self) -> Node {
        self.make(Kind::StereoPanner)
    }
    pub fn create_constant_source(&mut self) -> Node {
        self.make(Kind::ConstantSource)
    }
    pub fn create_dynamics_compressor(&mut self) -> Node {
        self.make(Kind::Compressor)
    }
    pub fn create_convolver(&mut self) -> Node {
        self.make(Kind::Convolver)
    }
    pub fn create_wave_shaper(&mut self) -> Node {
        self.make(Kind::WaveShaper)
    }
    pub fn create_analyser(&mut self) -> Node {
        self.make(Kind::Analyser)
    }

    /// `createBuffer(channels, length, sampleRate)`: silence until written with [`AudioCtx::channel_data_mut`].
    pub fn create_buffer(&mut self, channels: u32, length: u32, sample_rate: f64) -> Buffer {
        let id = self.buffers.len() as u32;
        self.buffers.push(BufInfo {
            rec: BufferRec { channels, length, sample_rate, data: vec![vec![0.0; length as usize]; channels as usize] },
            shared: None,
        });
        self.rec(Call::CreateBuffer { id, channels, length, sample_rate });
        Buffer(id)
    }
    /// `buffer.getChannelData(ch)`, to write into. A buffer's samples are fixed once a node has taken it.
    pub fn channel_data_mut(&mut self, b: Buffer, ch: usize) -> &mut [f32] {
        let info = &mut self.buffers[b.0 as usize];
        assert!(info.shared.is_none(), "buffer {} is already in use: its samples are fixed", b.0);
        &mut info.rec.data[ch]
    }
    pub fn channel_data(&self, b: Buffer, ch: usize) -> &[f32] {
        &self.buffers[b.0 as usize].rec.data[ch]
    }
    /// `buffer.length`
    pub fn buffer_length(&self, b: Buffer) -> u32 {
        self.buffers[b.0 as usize].rec.length
    }
    fn shared(&mut self, b: Buffer) -> Arc<AudioBufferData> {
        let info = &mut self.buffers[b.0 as usize];
        info.shared
            .get_or_insert_with(|| {
                Arc::new(AudioBufferData {
                    sample_rate: info.rec.sample_rate,
                    length: info.rec.length as usize,
                    channels: info.rec.data.clone(),
                })
            })
            .clone()
    }

    /// `createPeriodicWave(real, imag)` (`disable_normalization: None`) or with `{ disableNormalization }`.
    pub fn create_periodic_wave(&mut self, real: &[f32], imag: &[f32], disable_normalization: Option<bool>) -> Wave {
        let id = self.waves.len() as u32;
        self.waves.push(Arc::new(WaveTables::new(real, imag, disable_normalization == Some(true), self.sample_rate)));
        self.rec(Call::CreatePeriodicWave { id, real: real.to_vec(), imag: imag.to_vec(), disable_normalization });
        Wave(id)
    }

    // ---------------------------------------------------------------- attributes
    /// `node.type = ty` (an oscillator's or a filter's).
    pub fn set_type(&mut self, n: Node, ty: &str) {
        self.rec(Call::Set { id: n.0, attr: Attr::Type(ty.to_string()) });
        let Some(r) = self.r(n) else { return };
        match self.kind(n) {
            Kind::Oscillator => {
                let basic = Basic::parse(ty).unwrap_or_else(|| panic!("oscillator type {ty:?}"));
                let wave = self.link.as_ref().unwrap().basics.get(basic).clone();
                self.send(Cmd::Wave { node: r, wave });
            }
            Kind::Biquad => {
                let ty = FilterType::parse(ty).unwrap_or_else(|| panic!("filter type {ty:?}"));
                self.send(Cmd::FilterType { node: r, ty });
            }
            k => panic!("{k:?} has no type"),
        }
    }
    /// `osc.setPeriodicWave(wave)`
    pub fn set_periodic_wave(&mut self, n: Node, w: Wave) {
        self.rec(Call::SetPeriodicWave { id: n.0, wave: w.0 });
        if let Some(r) = self.r(n) {
            let wave = self.waves[w.0 as usize].clone();
            self.send(Cmd::Wave { node: r, wave });
        }
    }
    /// `source.buffer = b` (or a convolver's)
    pub fn set_buffer(&mut self, n: Node, b: Option<Buffer>) {
        self.rec(Call::Set { id: n.0, attr: Attr::Buffer(b.map(|b| b.0)) });
        let Some(r) = self.r(n) else { return };
        let data = b.map(|b| self.shared(b));
        match self.kind(n) {
            Kind::BufferSource => self.send(Cmd::Buffer { node: r, buffer: data }),
            Kind::Convolver => {
                let normalize = self.nodes[n.0 as usize].normalize;
                let ir = data.map(|d| Box::new(ConvIr::new(&d, normalize)));
                self.send(Cmd::ConvolverIr { node: r, ir });
            }
            k => panic!("{k:?} has no buffer"),
        }
    }
    /// `source.loop = on`
    pub fn set_loop(&mut self, n: Node, on: bool) {
        self.rec(Call::Set { id: n.0, attr: Attr::Loop(on) });
        if let Some(r) = self.r(n) {
            self.send(Cmd::Loop { node: r, on });
        }
    }
    pub fn set_loop_start(&mut self, n: Node, t: f64) {
        self.rec(Call::Set { id: n.0, attr: Attr::LoopStart(t) });
        if let Some(r) = self.r(n) {
            self.send(Cmd::LoopStart { node: r, t });
        }
    }
    pub fn set_loop_end(&mut self, n: Node, t: f64) {
        self.rec(Call::Set { id: n.0, attr: Attr::LoopEnd(t) });
        if let Some(r) = self.r(n) {
            self.send(Cmd::LoopEnd { node: r, t });
        }
    }
    /// `analyser.fftSize = n` (the renderer keeps 2048 frames whatever the size: the game asks for 2048)
    pub fn set_fft_size(&mut self, n: Node, size: f64) {
        self.rec(Call::Set { id: n.0, attr: Attr::FftSize(size) });
    }
    /// `convolver.normalize = on` (takes effect at the next `buffer` set, as in a browser)
    pub fn set_normalize(&mut self, n: Node, on: bool) {
        self.rec(Call::Set { id: n.0, attr: Attr::Normalize(on) });
        self.nodes[n.0 as usize].normalize = on;
    }
    /// `shaper.curve = c`
    pub fn set_curve(&mut self, n: Node, curve: Option<&[f32]>) {
        self.rec(Call::Set { id: n.0, attr: Attr::Curve(curve.map(|c| c.to_vec())) });
        if let Some(r) = self.r(n) {
            self.send(Cmd::Curve { node: r, curve: curve.map(Arc::from) });
        }
    }
    /// `shaper.oversample = s` (recorded; the renderer applies the curve without oversampling)
    pub fn set_oversample(&mut self, n: Node, s: &str) {
        self.rec(Call::Set { id: n.0, attr: Attr::Oversample(s.to_string()) });
    }
    /// `source.onended = function` (`true`) or `= null`. The renderer runs no callbacks: a port does what the
    /// callback does by other means (audio.js's cue disconnects itself when it ends: [`AudioCtx::release`]).
    pub fn set_onended(&mut self, n: Node, f: bool) {
        self.rec(Call::Set { id: n.0, attr: Attr::OnEnded(f) });
    }

    // ---------------------------------------------------------------- AudioParam
    fn now_clamped(&self, t: f64) -> f64 {
        let now = self.current_time();
        if t < now { now } else { t }
    }
    fn event(&mut self, p: Param, ev: Event, setter: bool) {
        let now = self.current_time();
        let tl = self.timeline_mut(p);
        if setter {
            // the setter assigns [[current value]]: what the param holds when its events are gone
            tl.default = ev.v;
        }
        tl.insert(ev);
        tl.prune(now);
        if let Some(r) = self.r(p.node) {
            self.send(Cmd::Event { node: r, param: p.name, ev, setter });
        }
    }
    /// `param.value = v` (spec: sets the value and calls `setValueAtTime(v, currentTime)`)
    pub fn set_value(&mut self, p: Param, v: f64) {
        self.rec(Call::Value { id: p.node.0, param: p.name, v });
        let now = self.current_time();
        self.event(p, Event::set(m::fround(v), now), true);
    }
    pub fn set_value_at_time(&mut self, p: Param, v: f64, t: f64) {
        self.rec(Call::SetValueAtTime { id: p.node.0, param: p.name, v, time: t });
        let t = self.now_clamped(t);
        self.event(p, Event::set(m::fround(v), t), false);
    }
    pub fn set_target_at_time(&mut self, p: Param, v: f64, t: f64, tc: f64) {
        self.rec(Call::SetTargetAtTime { id: p.node.0, param: p.name, v, time: t, tc });
        let t = self.now_clamped(t);
        self.event(p, Event::target(m::fround(v), t, m::fround(tc)), false);
    }
    fn ramp(&mut self, p: Param, kind: EventKind, v: f64, t: f64) {
        let now = self.current_time();
        let t = self.now_clamped(t);
        let v = m::fround(v);
        let tl = self.timeline_mut(p);
        tl.insert_ramp(kind, v, t, now);
        tl.prune(now);
        if let Some(r) = self.r(p.node) {
            self.send(Cmd::Ramp { node: r, param: p.name, kind, v, t });
        }
    }
    pub fn linear_ramp_to_value_at_time(&mut self, p: Param, v: f64, t: f64) {
        self.rec(Call::LinearRampToValueAtTime { id: p.node.0, param: p.name, v, time: t });
        self.ramp(p, EventKind::Linear, v, t);
    }
    pub fn exponential_ramp_to_value_at_time(&mut self, p: Param, v: f64, t: f64) {
        self.rec(Call::ExponentialRampToValueAtTime { id: p.node.0, param: p.name, v, time: t });
        self.ramp(p, EventKind::Exp, v, t);
    }
    pub fn cancel_scheduled_values(&mut self, p: Param, t: f64) {
        self.rec(Call::CancelScheduledValues { id: p.node.0, param: p.name, time: t });
        let t = self.now_clamped(t);
        self.timeline_mut(p).cancel(t);
        if let Some(r) = self.r(p.node) {
            self.send(Cmd::Cancel { node: r, param: p.name, t });
        }
    }

    // ---------------------------------------------------------------- graph
    /// `from.connect(to)`
    pub fn connect(&mut self, from: Node, to: Node) {
        self.rec(Call::Connect { from: from.0, to: to.0, param: None });
        if let (Some(f), Some(t)) = (self.r(from), self.r(to)) {
            self.send(Cmd::Connect { from: f, to: t, param: None });
        }
    }
    /// `from.connect(to.param)`
    pub fn connect_param(&mut self, from: Node, to: Param) {
        self.rec(Call::Connect { from: from.0, to: to.node.0, param: Some(to.name) });
        if let (Some(f), Some(t)) = (self.r(from), self.r(to.node)) {
            self.send(Cmd::Connect { from: f, to: t, param: Some(to.name) });
        }
    }
    /// `node.disconnect()`
    pub fn disconnect(&mut self, from: Node) {
        self.rec(Call::Disconnect { from: from.0, to: None });
        if let Some(f) = self.r(from) {
            self.send(Cmd::Disconnect { from: f, to: None });
        }
    }
    /// `node.disconnect(to)`
    pub fn disconnect_from(&mut self, from: Node, to: Node) {
        self.rec(Call::Disconnect { from: from.0, to: Some((to.0, None)) });
        if let (Some(f), Some(t)) = (self.r(from), self.r(to)) {
            self.send(Cmd::Disconnect { from: f, to: Some((t, None)) });
        }
    }

    /// `node.disconnect(to.param)`
    pub fn disconnect_param(&mut self, from: Node, to: Param) {
        self.rec(Call::Disconnect { from: from.0, to: Some((to.node.0, Some(to.name))) });
        if let (Some(f), Some(t)) = (self.r(from), self.r(to.node)) {
            self.send(Cmd::Disconnect { from: f, to: Some((t, Some(to.name))) });
        }
    }

    /// `source.start()`
    pub fn start(&mut self, n: Node) {
        self.start_args(n, &[]);
    }
    /// `source.start(when)`
    pub fn start_at(&mut self, n: Node, when: f64) {
        self.start_args(n, &[when]);
    }
    /// `source.start(when, offset)`
    pub fn start_offset(&mut self, n: Node, when: f64, offset: f64) {
        self.start_args(n, &[when, offset]);
    }
    /// `source.start(when, offset, duration)`
    pub fn start_duration(&mut self, n: Node, when: f64, offset: f64, duration: f64) {
        self.start_args(n, &[when, offset, duration]);
    }
    /// `source.start(...args)` with the arguments as the JS gave them.
    pub fn start_args(&mut self, n: Node, args: &[f64]) {
        assert!(self.kind(n).is_source(), "start on a {:?}", self.kind(n));
        self.rec(Call::Start { id: n.0, args: args.to_vec() });
        if let Some(r) = self.r(n) {
            let when = args.first().copied().unwrap_or(0.0);
            self.send(Cmd::Start { node: r, when, offset: args.get(1).copied(), duration: args.get(2).copied() });
        }
    }
    /// `source.stop()` (now)
    pub fn stop(&mut self, n: Node) {
        self.stop_args(n, &[]);
    }
    /// `source.stop(when)`
    pub fn stop_at(&mut self, n: Node, when: f64) {
        self.stop_args(n, &[when]);
    }
    /// `source.stop(...args)` with the arguments as the JS gave them (only the first counts).
    pub fn stop_args(&mut self, n: Node, args: &[f64]) {
        self.rec(Call::Stop { id: n.0, args: args.to_vec() });
        let when = self.now_clamped(args.first().copied().unwrap_or(0.0));
        if let Some(r) = self.r(n) {
            self.send(Cmd::Stop { node: r, when });
        }
    }

    /// Not WebAudio: the JS dropped its last reference to `n` (see the module's notes). Not on the tape.
    pub fn release(&mut self, n: Node) {
        if let Some(r) = self.r(n) {
            self.send(Cmd::Release { node: r });
        }
    }
}
