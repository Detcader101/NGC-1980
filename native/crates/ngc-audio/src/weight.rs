//! Weight and space: native layers on top of the ported modules (never inside them), for what makes the real thing
//! sound big. Each is a departure from the JS, listed in docs/ngc1980/findings/native-app-sound.md.
//!
//! - [`Weight::report`]: a gun's report. The body (the muzzle blast's low end, 60-150 Hz for small arms, 30-50 Hz for a
//!   tank gun: a falling sine and low-passed noise), the chest thump of your own weapon, the crack's top dulled by the
//!   air with distance, the sound late by distance / 340, and the place answering: open ground (a slap-back off the
//!   treeline and the long thin tail of the shared space), between buildings (early reflections 10-60 ms), a steel
//!   deck (the plating's ring).
//! - [`Weight::blast`]: an explosion. Close: the pressure (a 30-50 Hz push), the body, the crack, then debris falling.
//!   Far: the ground wave first (a faint rumble through the ground, ahead of the air), then a rolling boom (the
//!   blast's body many times over, off the terrain, ever duller), the highs gone.
//! - [`Engine`]: a diesel's firing pulses with their sub-harmonics (one pulse per cylinder per camshaft turn, each
//!   cylinder a little different, so the half-orders are there), the exhaust chopped by them, the knock, and for a
//!   tracked vehicle the track's clatter at the link rate and the road wheels' rumble.
//! - [`Jet`]: a turbofan's roar behind it (with the afterburner's crackle, an irregular train of pops), the whine in
//!   front, Doppler, distance; and the catapult's stroke.
//!
//! Every one-shot is made of the crate's nodes, started and stopped on the context's clock and released at once (the
//! renderer frees them when they end).

use crate::sfx::Sfx;
use crate::{AudioCtx, Buffer, Node, Wave};

const C_SOUND: f64 = 340.0;

/// Where the shooter stands, for what answers him.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// open ground: a slap-back off a treeline and the long thin tail
    Open,
    /// between buildings: early reflections
    Town,
    /// on a steel deck: the plating rings
    Deck,
}

/// The air between: (delay s, the low-pass where the air has taken 3 dB, in Hz). ISO 9613-1 at 20 C / 70 %, roughly
/// alpha(f) = 2e-9 f^2 dB/m.
pub fn air(dist: f64) -> (f64, f64) {
    let d = dist.max(0.0);
    (d / C_SOUND, (3.0 / (2e-9 * d.max(1.0))).sqrt().clamp(250.0, 20000.0))
}

fn smooth(x: f64, a: f64, b: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What one weapon's report is made of.
struct Gun {
    /// the body's frequency (Hz) and level, its length (s)
    body: f64,
    body_v: f64,
    body_t: f64,
    /// the crack / muzzle blast's high band level
    crack: f64,
    /// the space's send
    send: f64,
    /// your own weapon's chest thump
    chest: f64,
}

fn gun(weapon: &str) -> Gun {
    match weapon {
        "M60" | "mg" => Gun { body: 78.0, body_v: 0.34, body_t: 0.11, crack: 0.28, send: 0.55, chest: 0.35 },
        "M2" => Gun { body: 62.0, body_v: 0.45, body_t: 0.14, crack: 0.3, send: 0.65, chest: 0.45 },
        "M1911A1" => Gun { body: 115.0, body_v: 0.2, body_t: 0.07, crack: 0.1, send: 0.35, chest: 0.15 },
        "M203" => Gun { body: 125.0, body_v: 0.22, body_t: 0.08, crack: 0.03, send: 0.25, chest: 0.12 },
        "M72A2" | "law" => Gun { body: 70.0, body_v: 0.6, body_t: 0.3, crack: 0.25, send: 0.7, chest: 0.3 },
        "M68" | "tankgun" | "mbt120" | "mbt125" => {
            Gun { body: 38.0, body_v: 1.0, body_t: 0.55, crack: 0.45, send: 1.0, chest: 0.6 }
        }
        "M68-inside" => Gun { body: 34.0, body_v: 1.0, body_t: 0.35, crack: 0.0, send: 0.0, chest: 0.9 },
        // the M16A1 and anything else small
        _ => Gun { body: 95.0, body_v: 0.26, body_t: 0.09, crack: 0.22, send: 0.45, chest: 0.25 },
    }
}

/// The layers' shared parts: the noise, the bus they play on, the space's send.
pub struct Weight {
    noise: Buffer,
    out: Node,
    space: Node,
    /// irregular noise starts (a small generator of its own: the context's `random` is the JS's)
    seed: u32,
    /// when the last one-shots were made (the context's time): above [`BUDGET`] in the last second the optional
    /// parts (a far report's copies, a blast's debris and most of its rolling) are left out
    recent: std::collections::VecDeque<f64>,
}

/// One-shots a second the layers may start before they leave out their optional parts (each is 3-4 nodes for up to
/// ~3 s: this keeps the layers to a few hundred nodes and the audio thread's block well inside its time).
pub const BUDGET: usize = 120;

impl Weight {
    /// Layers on `sfx`'s master bus, answering into `space` (`mix::Master::space_in`).
    pub fn new(sfx: &mut Sfx, space: Node) -> Weight {
        Weight {
            noise: sfx.noise.expect("Sfx::init first"),
            out: sfx.master.expect("Sfx::init first"),
            space,
            seed: 0x00C0_FFEE,
            recent: std::collections::VecDeque::new(),
        }
    }

    /// Too many one-shots in the last second (see [`BUDGET`]).
    pub fn busy(&mut self, now: f64) -> bool {
        while self.recent.front().is_some_and(|&t| t < now - 1.0) {
            self.recent.pop_front();
        }
        self.recent.len() > BUDGET
    }

    fn rnd(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f64 / 4_294_967_296.0
    }

    /// A burst of filtered noise: from `at`, rising in `att` to `vol`, falling with time constant `dur / 4`, the
    /// filter swept from `f0` to `f1`; to `dest` and, `send` times as loud, to the space.
    #[allow(clippy::too_many_arguments)]
    fn noise(
        &mut self,
        c: &mut AudioCtx,
        at: f64,
        att: f64,
        dur: f64,
        f: (f64, f64),
        ty: &str,
        q: f64,
        vol: f64,
        pan: f64,
        send: f64,
    ) {
        // on a whole frame, from a whole frame of the noise: the buffer source's fast path (a copy, no interpolation)
        let rate = c.sample_rate();
        let at = (at * rate).round() / rate;
        self.recent.push_back(c.current_time());
        let s = c.create_buffer_source();
        c.set_buffer(s, Some(self.noise));
        c.set_loop(s, true);
        let fl = c.create_biquad_filter();
        c.set_type(fl, ty);
        c.set_value(fl.Q(), q);
        // a filter under automation recomputes its coefficients every frame (Chromium's biquad): only a sweep wider than
        // a factor of 3 is automated, a narrower one sits at its geometric middle
        if (f.0 / f.1.max(10.0)).ln().abs() > 3f64.ln() {
            c.set_value_at_time(fl.frequency(), f.0, at);
            c.exponential_ramp_to_value_at_time(fl.frequency(), f.1.max(10.0), at + dur);
        } else {
            c.set_value(fl.frequency(), (f.0 * f.1.max(10.0)).sqrt());
        }
        let g = c.create_gain();
        c.set_value(g.gain(), 0.0);
        c.set_value_at_time(g.gain(), 0.0, at);
        c.linear_ramp_to_value_at_time(g.gain(), vol, at + att.max(0.0005));
        c.set_target_at_time(g.gain(), 0.0, at + att.max(0.0005), dur / 4.0);
        c.connect(s, fl);
        c.connect(fl, g);
        let p = self.pan_out(c, g, pan, send);
        let off = (self.rnd() * 1.5 * rate).floor() / rate;
        c.start_offset(s, at, off);
        c.stop_at(s, at + att + dur * 1.25 + 0.05);
        for n in [s, fl, g].into_iter().chain(p.into_iter().flatten()) {
            c.release(n);
        }
    }

    /// A falling sine (a body, a pressure push): `f0` to `f1` over `dur / 2`, rising in `att`, falling with `dur / 4`.
    #[allow(clippy::too_many_arguments)]
    fn tone(&mut self, c: &mut AudioCtx, at: f64, att: f64, dur: f64, f: (f64, f64), vol: f64, pan: f64, send: f64) {
        self.recent.push_back(c.current_time());
        let o = c.create_oscillator();
        c.set_value_at_time(o.frequency(), f.0, at);
        c.exponential_ramp_to_value_at_time(o.frequency(), f.1.max(5.0), at + dur * 0.5);
        let g = c.create_gain();
        c.set_value(g.gain(), 0.0);
        c.set_value_at_time(g.gain(), 0.0, at);
        c.linear_ramp_to_value_at_time(g.gain(), vol, at + att.max(0.001));
        c.set_target_at_time(g.gain(), 0.0, at + att.max(0.001), dur / 4.0);
        c.connect(o, g);
        let p = self.pan_out(c, g, pan, send);
        c.start_at(o, at);
        c.stop_at(o, at + att + dur * 1.25 + 0.05);
        for n in [o, g].into_iter().chain(p.into_iter().flatten()) {
            c.release(n);
        }
    }

    /// `g` to the bus (through a panner only when it is not centred) and, `send` times as loud, to the space.
    /// Returns the nodes made (to be released).
    fn pan_out(&mut self, c: &mut AudioCtx, g: Node, pan: f64, send: f64) -> [Option<Node>; 2] {
        let src = if pan.abs() > 0.02 {
            let p = c.create_stereo_panner();
            c.set_value(p.pan(), pan.clamp(-1.0, 1.0));
            c.connect(g, p);
            p
        } else {
            g
        };
        c.connect(src, self.out);
        let mut x = None;
        if send > 0.0 {
            let s = c.create_gain();
            c.set_value(s.gain(), send);
            c.connect(src, s);
            c.connect(s, self.space);
            x = Some(s);
        }
        [(src != g).then_some(src), x]
    }

    /// A gun's report heard `dist` m away (under 2: your own), `pan` -1..1, the shooter standing in `place`.
    pub fn report(&mut self, c: &mut AudioCtx, weapon: &str, dist: f64, pan: f64, place: Place) {
        let g = gun(weapon);
        let own = dist < 2.0;
        let now = c.current_time();
        let (delay, air_f) = air(dist);
        let at = now + delay;
        // the direct sound falls as 1 / r (from 10 m); the space does not (a far gun is more tail than shot)
        let k = if own { 1.0 } else { (10.0 / dist.max(10.0)).min(1.0) };
        let lift = if own { 1.0 } else { 0.8 };
        // the body: a falling sine and low-passed noise
        self.tone(c, at, 0.002, g.body_t, (g.body * 2.0, g.body), g.body_v * k * lift, pan, g.send * 0.6);
        self.noise(
            c,
            at,
            0.001,
            g.body_t * 1.3,
            (g.body * 4.0, g.body * 1.5),
            "lowpass",
            0.9,
            g.body_v * 0.8 * k,
            pan,
            g.send * 0.5,
        );
        if own && g.chest > 0.0 {
            self.tone(c, at, 0.003, g.body_t * 1.4, (g.body * 0.9, g.body * 0.55), g.chest, 0.0, 0.0);
        }
        // the crack and the blast's top, dulled by the air
        if g.crack > 0.0 {
            let top = air_f.min(9000.0);
            self.noise(c, at, 0.0005, 0.035, (top, top * 0.6), "lowpass", 0.7, g.crack * k, pan, g.send);
        }
        if weapon.starts_with("M68") && !own {
            // a tank gun's pressure: felt more than heard
            self.tone(c, at, 0.004, 0.9, (32.0, 22.0), 0.6 * k.sqrt(), pan, 0.4);
        }
        // a far shooter's place is heard in the space's tail (and the copies would cost nodes for nothing)
        if g.send <= 0.0 || dist > 60.0 || self.busy(now) {
            return;
        }
        // the place answering (where the shooter is; a far gun's place is heard in the space's tail)
        let dk = if own { 1.0 } else { (30.0 / dist.max(30.0)).sqrt() };
        match place {
            Place::Open => {
                for (d, v, f) in [(0.38, 0.22, 1400.0f64), (0.86, 0.12, 900.0)] {
                    let f = f.min(air_f);
                    self.noise(
                        c,
                        at + d,
                        0.004,
                        0.09 + g.body_t,
                        (f, f * 0.5),
                        "lowpass",
                        0.7,
                        v * g.body_v * dk,
                        -pan * 0.5,
                        0.0,
                    );
                }
            }
            Place::Town => {
                for (d, v, p) in
                    [(0.012, 0.35, 0.6), (0.023, 0.3, -0.7), (0.037, 0.24, 0.3), (0.055, 0.18, -0.4), (0.08, 0.12, 0.8)]
                {
                    let f = 3200.0f64.min(air_f);
                    self.noise(
                        c,
                        at + d,
                        0.001,
                        0.05 + g.body_t * 0.6,
                        (f, f * 0.6),
                        "lowpass",
                        0.7,
                        v * (g.body_v + g.crack) * dk,
                        p,
                        0.0,
                    );
                }
            }
            Place::Deck => {
                for (f, q, v) in [(1150.0, 14.0, 0.25), (2650.0, 18.0, 0.18), (420.0, 9.0, 0.2)] {
                    self.noise(
                        c,
                        at,
                        0.001,
                        0.45,
                        (f, f * 0.99),
                        "bandpass",
                        q,
                        v * (g.body_v + g.crack) * dk,
                        pan,
                        0.0,
                    );
                }
            }
        }
    }

    /// An explosion `dist` m away, `size` 1 for a grenade / shell (the JS's sizes), `pan` -1..1.
    pub fn blast(&mut self, c: &mut AudioCtx, dist: f64, size: f64, pan: f64) {
        let now = c.current_time();
        let (delay, air_f) = air(dist);
        let at = now + delay;
        let s = size.clamp(0.1, 4.0);
        let k = (30.0 / dist.max(15.0)).min(2.0) * s.sqrt();
        // the ground wave: through the ground at ~1.5 km/s, ahead of the air, felt
        if dist > 150.0 {
            self.tone(c, now + dist / 1500.0, 0.05, 0.5, (28.0, 20.0), 0.25 * k.sqrt(), pan, 0.0);
        }
        // the pressure, the body
        self.tone(c, at, 0.004, 1.2 * s.sqrt(), (52.0, 26.0), 0.45 * k, pan, 0.3);
        let body_f = air_f.min(1800.0);
        self.noise(c, at, 0.002, 1.6 * s.sqrt(), (body_f, 70.0), "lowpass", 0.8, 0.75 * k, pan, 0.6);
        if dist < 250.0 {
            let top = air_f.min(7000.0);
            self.noise(c, at, 0.0005, 0.05, (top, top * 0.5), "lowpass", 0.6, 0.45 * k, pan, 0.5);
        }
        // the rolling boom: the body again and again off the terrain, ever duller and later
        let busy = self.busy(now);
        if dist > 120.0 {
            let n = if busy { 2 } else { 5 };
            for i in 0..n {
                let d = 0.12 + 0.28 * i as f64 + 0.1 * self.rnd();
                let f = (air_f * 0.6).min(500.0) * (1.0 - 0.1 * i as f64);
                let v = 0.5 * k * (0.75f64).powi(i);
                let p = pan + (self.rnd() - 0.5) * 0.8;
                self.noise(c, at + d, 0.06, 0.9 + 0.2 * i as f64, (f, f * 0.5), "lowpass", 0.7, v, p, 0.3);
            }
        }
        // debris falling, close by
        if dist < 120.0 && !busy {
            for _ in 0..6 {
                let d = 0.25 + 1.9 * self.rnd();
                let f = 1800.0 + 3000.0 * self.rnd();
                let v = 0.06 * k * (1.0 - d / 2.4);
                let p = pan + (self.rnd() - 0.5);
                let len = 0.03 + 0.05 * self.rnd();
                self.noise(c, at + d, 0.002, len, (f, f * 0.8), "bandpass", 1.5, v, p, 0.0);
            }
        }
    }
}

// ---------------------------------------------------------------- engines

/// A diesel's make-up.
#[derive(Clone, Copy, Debug)]
pub struct EngineSpec {
    pub name: &'static str,
    pub cylinders: usize,
    /// each cylinder's strength, in firing order (the unevenness that makes the half-orders)
    pub uneven: &'static [f64],
    /// the exhaust's low-pass at idle and at full load (Hz)
    pub exhaust: (f64, f64),
    /// a tracked vehicle: the track's link pitch (m)
    pub track_pitch: Option<f64>,
    pub level: f64,
}

/// The M35A2's LDT-465 (six in line, four-stroke multifuel).
pub const DIESEL_I6: EngineSpec = EngineSpec {
    name: "LDT-465",
    cylinders: 6,
    uneven: &[1.0, 0.86, 0.95, 0.8, 1.0, 0.9],
    exhaust: (260.0, 700.0),
    track_pitch: None,
    level: 0.22,
};

/// The M60A3's AVDS-1790 (V12, four-stroke, air-cooled), on tracks of 0.16 m links.
pub const DIESEL_V12: EngineSpec = EngineSpec {
    name: "AVDS-1790",
    cylinders: 12,
    uneven: &[1.0, 0.82, 0.95, 0.85, 0.9, 0.8, 1.0, 0.84, 0.93, 0.83, 0.97, 0.8],
    exhaust: (200.0, 600.0),
    track_pitch: Some(0.16),
    level: 0.3,
};

/// The M113's 6V53 (V6 two-stroke) on its tracks.
pub const DIESEL_V6_2S: EngineSpec = EngineSpec {
    name: "6V53",
    cylinders: 6,
    uneven: &[1.0, 0.9, 0.95, 0.85, 1.0, 0.88],
    exhaust: (300.0, 900.0),
    track_pitch: Some(0.15),
    level: 0.22,
};

fn wave_of(c: &mut AudioCtx, n: usize, shape: &dyn Fn(f64) -> f64) -> Wave {
    const N: usize = 2048;
    let s: Vec<f64> = (0..N).map(|i| shape(i as f64 / N as f64)).collect();
    let mut re = vec![0.0f32; n + 1];
    let mut im = vec![0.0f32; n + 1];
    for k in 1..=n {
        let (mut a, mut b) = (0.0, 0.0);
        for (i, v) in s.iter().enumerate() {
            let w = std::f64::consts::TAU * (k * i % N) as f64 / N as f64;
            a += v * w.cos();
            b += v * w.sin();
        }
        re[k] = (2.0 * a / N as f64) as f32;
        im[k] = (2.0 * b / N as f64) as f32;
    }
    c.create_periodic_wave(&re, &im, Some(false))
}

fn pulses(phi: f64, amps: &[f64], width: f64) -> f64 {
    let n = amps.len() as f64;
    amps.iter()
        .enumerate()
        .map(|(i, a)| {
            let d = phi - i as f64 / n;
            let d = d - d.round();
            a * (-0.5 * (d / width) * (d / width)).exp()
        })
        .sum()
}

/// A diesel (and its tracks) as a native layer. See the module's notes.
pub struct Engine {
    spec: EngineSpec,
    cam: Node,
    gate: Node,
    pulse_g: Node,
    pulse_lp: Node,
    ex_src: Node,
    ex_g: Node,
    ex_d: Node,
    ex_lp: Node,
    knock_g: Node,
    knock_d: Node,
    track: Option<(Node, Node, Node, Node)>,
    air: Node,
    out: Node,
}

impl Engine {
    pub fn new(c: &mut AudioCtx, noise: Buffer, dest: Node, spec: EngineSpec) -> Engine {
        let cyl = spec.cylinders;
        let amps: Vec<f64> = (0..cyl).map(|i| spec.uneven.get(i).copied().unwrap_or(1.0)).collect();
        // one turn of the camshaft: a pressure pulse per cylinder (an exhaust blow-down: sharp rise, slower fall)
        let w = 0.1 / cyl as f64;
        let firing = wave_of(c, 12 * cyl, &|p| pulses(p, &amps, w) - 0.4 * pulses(p - 1.4 * w, &amps, w * 1.5));
        let gate_w = wave_of(c, 6 * cyl, &|p| pulses(p, &amps, 0.3 / cyl as f64));
        let out = c.create_gain();
        c.set_value(out.gain(), 0.0);
        let air = c.create_biquad_filter();
        c.set_type(air, "lowpass");
        c.set_value(air.frequency(), 12000.0);
        c.connect(air, out);
        c.connect(out, dest);
        let cam = c.create_oscillator();
        c.set_periodic_wave(cam, firing);
        let gate = c.create_oscillator();
        c.set_periodic_wave(gate, gate_w);
        let pulse_lp = c.create_biquad_filter();
        c.set_type(pulse_lp, "lowpass");
        c.set_value(pulse_lp.Q(), 0.9);
        let pulse_g = c.create_gain();
        c.connect(cam, pulse_lp);
        c.connect(pulse_lp, pulse_g);
        c.connect(pulse_g, air);
        // the exhaust noise, chopped by the firing
        let ex_src = c.create_buffer_source();
        c.set_buffer(ex_src, Some(noise));
        c.set_loop(ex_src, true);
        let ex_lp = c.create_biquad_filter();
        c.set_type(ex_lp, "lowpass");
        let ex_g = c.create_gain();
        let ex_d = c.create_gain();
        c.connect(ex_src, ex_lp);
        c.connect(ex_lp, ex_g);
        c.connect(gate, ex_d);
        c.connect_param(ex_d, ex_g.gain());
        c.connect(ex_g, air);
        // the knock (combustion's clatter, a diesel's): a high band on the same pulses
        let kn_bp = c.create_biquad_filter();
        c.set_type(kn_bp, "bandpass");
        c.set_value(kn_bp.frequency(), 2400.0);
        c.set_value(kn_bp.Q(), 1.2);
        let knock_g = c.create_gain();
        let knock_d = c.create_gain();
        c.connect(ex_src, kn_bp);
        c.connect(kn_bp, knock_g);
        c.connect(gate, knock_d);
        c.connect_param(knock_d, knock_g.gain());
        c.connect(knock_g, air);
        for n in [pulse_g, ex_g, ex_d, knock_g, knock_d] {
            c.set_value(n.gain(), 0.0);
        }
        c.start(cam);
        c.start(gate);
        c.start(ex_src);
        let track = spec.track_pitch.map(|_| {
            // the links: an irregular train of clanks (eight links to a period, each different)
            let amps = [1.0, 0.6, 0.85, 0.5, 0.95, 0.7, 0.55, 0.8];
            let lw = wave_of(c, 160, &|p| pulses(p, &amps, 0.012));
            let link = c.create_oscillator();
            c.set_periodic_wave(link, lw);
            let bp = c.create_biquad_filter();
            c.set_type(bp, "bandpass");
            c.set_value(bp.frequency(), 1700.0);
            c.set_value(bp.Q(), 0.9);
            let clank = c.create_gain();
            c.set_value(clank.gain(), 0.0);
            let clank_d = c.create_gain();
            c.set_value(clank_d.gain(), 0.0);
            c.connect(ex_src, bp);
            c.connect(bp, clank);
            c.connect(link, clank_d);
            c.connect_param(clank_d, clank.gain());
            c.connect(clank, air);
            c.start(link);
            (link, clank, clank_d, bp)
        });
        Engine { spec, cam, gate, pulse_g, pulse_lp, ex_src, ex_g, ex_d, ex_lp, knock_g, knock_d, track, air, out }
    }

    /// `rpm`, `load` 0..1, `speed` m/s (the tracks), the listener `dist` m away (`inside`: in the vehicle).
    pub fn update(&mut self, c: &mut AudioCtx, rpm: f64, load: f64, speed: f64, dist: f64, inside: bool) {
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: crate::Param, v: f64| {
            c.set_target_at_time(p, if v.is_finite() { v } else { 0.0 }, t, 0.04)
        };
        let s = self.spec;
        let run = smooth(rpm, 150.0, 500.0);
        let ld = load.clamp(0.0, 1.0);
        let cam_hz = (rpm / 120.0).max(0.1);
        sp(c, self.cam.frequency(), cam_hz);
        sp(c, self.gate.frequency(), cam_hz);
        let lp = s.exhaust.0 + (s.exhaust.1 - s.exhaust.0) * ld;
        sp(c, self.pulse_lp.frequency(), lp * 1.3);
        sp(c, self.ex_lp.frequency(), lp * 1.6);
        let lv = s.level * run * (0.55 + 0.45 * ld) * (0.7 + 0.3 * smooth(rpm, 600.0, 2400.0));
        sp(c, self.pulse_g.gain(), lv);
        sp(c, self.ex_g.gain(), lv * 0.4);
        sp(c, self.ex_d.gain(), lv * 0.4);
        sp(c, self.knock_g.gain(), lv * 0.02);
        sp(c, self.knock_d.gain(), lv * 0.05);
        if let (Some((link, clank, clank_d, _)), Some(pitch)) = (self.track, s.track_pitch) {
            let rate = (speed.abs() / pitch / 8.0).max(0.05);
            sp(c, link.frequency(), rate);
            let mv = smooth(speed.abs(), 0.2, 2.0) * (0.5 + 0.5 * smooth(speed.abs(), 2.0, 12.0));
            sp(c, clank.gain(), 0.03 * mv);
            sp(c, clank_d.gain(), 0.09 * mv);
        }
        let (_, air_f) = air(dist);
        sp(c, self.air.frequency(), if inside { 2500.0 } else { air_f });
        sp(c, self.out.gain(), if inside { 0.8 } else { (8.0 / dist.max(4.0)).min(2.0) });
    }

    pub fn silence(&mut self, c: &mut AudioCtx) {
        let t = c.current_time();
        c.set_target_at_time(self.out.gain(), 0.0, t, 0.1);
    }

    /// Stop it and give its nodes back.
    pub fn release(self, c: &mut AudioCtx) {
        let t = c.current_time() + 0.2;
        c.set_target_at_time(self.out.gain(), 0.0, t - 0.2, 0.05);
        for o in [self.cam, self.gate, self.ex_src].into_iter().chain(self.track.map(|x| x.0)) {
            c.stop_at(o, t);
        }
        let mut all =
            vec![self.cam, self.gate, self.pulse_g, self.pulse_lp, self.ex_src, self.ex_g, self.ex_d, self.ex_lp];
        all.extend([self.knock_g, self.knock_d, self.air, self.out]);
        if let Some((a, b, d, e)) = self.track {
            all.extend([a, b, d, e]);
        }
        for n in all {
            c.release(n);
        }
    }
}

// ---------------------------------------------------------------- jets

/// A jet's engines as a native layer (the roar, the crackle, the whine) and its catapult stroke.
pub struct Jet {
    noise: Buffer,
    dest: Node,
    roar_src: Node,
    roar_lp: Node,
    roar_g: Node,
    crackle: Vec<(Node, Node, Node)>,
    whine: Vec<Node>,
    whine_g: Node,
    air: Node,
    out: Node,
    seed: u32,
}

impl Jet {
    pub fn new(c: &mut AudioCtx, noise: Buffer, dest: Node, engines: usize) -> Jet {
        let out = c.create_gain();
        c.set_value(out.gain(), 0.0);
        let air = c.create_biquad_filter();
        c.set_type(air, "lowpass");
        c.set_value(air.frequency(), 15000.0);
        c.connect(air, out);
        c.connect(out, dest);
        let roar_src = c.create_buffer_source();
        c.set_buffer(roar_src, Some(noise));
        c.set_loop(roar_src, true);
        let roar_lp = c.create_biquad_filter();
        c.set_type(roar_lp, "lowpass");
        c.set_value(roar_lp.Q(), 0.6);
        let roar_g = c.create_gain();
        c.set_value(roar_g.gain(), 0.0);
        c.connect(roar_src, roar_lp);
        c.connect(roar_lp, roar_g);
        c.connect(roar_g, air);
        c.start(roar_src);
        // the crackle: per engine an irregular train of pops (a period of 0.45 s holding 13 pops of every size,
        // played at slightly different rates so that the two never line up) gating a broadband noise
        let mut crackle = Vec::new();
        let pops: [(f64, f64); 13] = [
            (0.03, 1.0),
            (0.09, 0.4),
            (0.16, 0.7),
            (0.21, 0.3),
            (0.27, 0.9),
            (0.33, 0.5),
            (0.41, 0.6),
            (0.48, 0.35),
            (0.55, 1.0),
            (0.63, 0.45),
            (0.72, 0.8),
            (0.81, 0.3),
            (0.9, 0.65),
        ];
        let cw = wave_of(c, 700, &|p| {
            pops.iter()
                .map(|&(at, a)| {
                    let d = p - at;
                    let d = d - d.round();
                    a * (-0.5 * (d / 0.0025) * (d / 0.0025)).exp()
                })
                .sum()
        });
        let mut whine = Vec::new();
        let whine_g = c.create_gain();
        c.set_value(whine_g.gain(), 0.0);
        c.connect(whine_g, air);
        for k in 0..engines {
            let o = c.create_oscillator();
            c.set_periodic_wave(o, cw);
            c.set_value(o.frequency(), 2.2 + 0.37 * k as f64);
            let hp = c.create_biquad_filter();
            c.set_type(hp, "highpass");
            c.set_value(hp.frequency(), 500.0);
            let g = c.create_gain();
            c.set_value(g.gain(), 0.0);
            let d = c.create_gain();
            c.set_value(d.gain(), 0.0);
            c.connect(roar_src, hp);
            c.connect(hp, g);
            c.connect(o, d);
            c.connect_param(d, g.gain());
            c.connect(g, air);
            c.start(o);
            crackle.push((o, g, d));
            let w = c.create_oscillator();
            c.set_type(w, "sine");
            c.connect(w, whine_g);
            c.start(w);
            whine.push(w);
        }
        Jet { noise, dest, roar_src, roar_lp, roar_g, crackle, whine, whine_g, air, out, seed: 0x0F14_0F18 }
    }

    /// Each engine's `n` (0..1) and afterburner (0..1); the listener `dist` m away, `fw` the cosine of his angle off
    /// the nose (1 ahead, -1 behind), `closing` m/s, `inside` the cockpit; `level` the layer's level.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        c: &mut AudioCtx,
        n: &[f64],
        ab: &[f64],
        dist: f64,
        fw: f64,
        closing: f64,
        inside: bool,
        level: f64,
    ) {
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: crate::Param, v: f64| {
            c.set_target_at_time(p, if v.is_finite() { v } else { 0.0 }, t, 0.06)
        };
        let dop = if inside { 1.0 } else { (C_SOUND / (C_SOUND - closing.clamp(-200.0, 200.0))).clamp(0.5, 2.5) };
        let nn = n.iter().sum::<f64>() / n.len().max(1) as f64;
        let aa = ab.iter().sum::<f64>() / ab.len().max(1) as f64;
        // jet noise peaks some 140 degrees off the inlet; the fan's whine forward
        let roar_dir = if inside { 0.5 } else { 0.25 + 0.75 * (-((fw + 0.77) / 0.5).powi(2)).exp() };
        let whine_dir = if inside { 0.3 } else { 0.15 + 0.85 * fw.max(0.0) };
        let run = smooth(nn, 0.15, 0.6);
        sp(c, self.roar_lp.frequency(), (350.0 + 900.0 * nn + 600.0 * aa) * dop);
        sp(c, self.roar_g.gain(), 0.16 * run * (0.4 + 0.6 * nn * nn + 0.9 * aa) * roar_dir);
        sp(c, self.roar_src.playback_rate(), dop);
        for (i, (o, g, d)) in self.crackle.iter().enumerate() {
            let a = ab.get(i).copied().unwrap_or(aa);
            sp(c, o.frequency(), (2.2 + 0.37 * i as f64) * (0.8 + 0.4 * nn));
            let v = 0.05 * a * roar_dir;
            sp(c, g.gain(), v * 0.05);
            sp(c, d.gain(), v);
        }
        for (i, w) in self.whine.iter().enumerate() {
            let ni = n.get(i).copied().unwrap_or(nn);
            sp(c, w.frequency(), (1800.0 + 4200.0 * ni) * (1.0 + 0.003 * i as f64) * dop);
        }
        sp(c, self.whine_g.gain(), 0.006 * run * whine_dir);
        let (_, air_f) = air(dist);
        sp(c, self.air.frequency(), if inside { 2000.0 } else { air_f });
        sp(c, self.out.gain(), level * if inside { 0.35 } else { (30.0 / dist.max(8.0)).min(3.0) });
    }

    fn rnd(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f64 / 4_294_967_296.0
    }

    /// The catapult's stroke, heard `dist` m away: the shuttle's thud, the run (a rising rumble), the water brake's
    /// bang and the steam.
    pub fn cat(&mut self, c: &mut AudioCtx, dist: f64) {
        let now = c.current_time();
        let k = (25.0 / dist.max(5.0)).min(2.0);
        let mut w = Weight {
            noise: self.noise,
            out: self.dest,
            space: self.dest,
            seed: self.seed,
            recent: std::collections::VecDeque::new(),
        };
        w.tone(c, now, 0.004, 0.5, (55.0, 30.0), 0.7 * k, 0.0, 0.0);
        w.noise(c, now, 1.6, 2.6, (180.0, 900.0), "lowpass", 0.8, 0.35 * k, 0.0, 0.0);
        w.tone(c, now + 2.4, 0.003, 0.35, (70.0, 40.0), 0.6 * k, 0.0, 0.0);
        w.noise(c, now + 2.4, 0.002, 0.12, (4000.0, 1500.0), "lowpass", 0.7, 0.3 * k, 0.0, 0.0);
        w.noise(c, now + 2.45, 0.05, 2.2, (6000.0, 3000.0), "highpass", 0.6, 0.08 * k, 0.0, 0.0);
        self.seed = w.seed ^ (self.rnd() * 1e9) as u32;
    }

    pub fn silence(&mut self, c: &mut AudioCtx) {
        let t = c.current_time();
        c.set_target_at_time(self.out.gain(), 0.0, t, 0.1);
    }
}
