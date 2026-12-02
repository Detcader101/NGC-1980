//! `game/js/units/infantry/infantryaudio.js` (`class InfantryAudio`): the man on foot, on the game's bus. His weapon's
//! report by weapon and distance (the blast, the body, the thump, the action at the shoulder, the reverb tail and the
//! echo off the treeline; far away late by distance / 340 m/s, dulled and quieter), the supersonic crack of a round
//! passing, impacts by material, explosions, the weapons' mechanics, footsteps by surface, gait, load and stance with
//! the gear's rattle, first aid, swimming, a ladder's rungs; per frame the breath (a looped noise through a band,
//! driven by the breathing's phase and depth) and the heartbeat when blown. A compressor on its own master bus and a
//! convolver (a 1.6 s decaying noise response: the open field and the treeline) for the reverb. Golden:
//! tools/golden/audio/infantryaudio.mjs (tests/infantry.rs).
//!
//! **What the program builds once and keeps**, as marine.js `A()` does (and motorpool.js `infAudio()` for the
//! vehicle guns): `InfantryAudio::new(sfx.master)` then [`InfantryAudio::init`] on `sfx.ctx` once both exist; keep it
//! across frames and lives (its breath voice runs for ever; `last_heart` and the scheduled one-shots carry over). The
//! calls, which event makes them and with what (the infantry crate's names, CDX-20261114-034), are written down in
//! docs/ngc1980/findings/native-audio.md, "Third pass", section 4.
//!
//! The JS's defaults are the caller's here (Rust has none): `crack(miss = 3, delay = 0)`, `impact(material, dist = 50,
//! pan = 0, result = 'stop')`, `explosion(dist = 50, pan = 0, size = 1)`, `mech(name, weapon = 'M16A1')`,
//! `footstep(surface = 'grass', gait = 'walk', load = 20, stance = 'stand')`, `gear(gait = 'walk', load = 20, stance =
//! 'stand')`, `aid(kind = 'dress')`, `swim(strong = 1)`; the constants [`CRACK_MISS`] and friends carry them.

use crate::script::{num, truthy};
use crate::sfx::Sfx;
use crate::{AudioCtx, Buffer, Node};
use ngc_core::jsmath as m;
use serde_json::Value;

/// `crack(miss = 3)`: the default miss distance (m).
pub const CRACK_MISS: f64 = 3.0;
/// `impact(material, dist = 50)` and `explosion(dist = 50)`
pub const DEFAULT_DIST: f64 = 50.0;
/// `footstep(..., load = 20)` and `gear(..., load = 20)` (kg)
pub const DEFAULT_LOAD: f64 = 20.0;

/// `shot(o)`'s object: `{ weapon, dist, pan, crack: { miss, delay }, echo }`.
#[derive(Clone, Copy, Debug)]
pub struct ShotIn<'a> {
    /// `'M16A1' | 'M60' | 'M1911A1' | 'M203' | 'M72A2' | 'M2'` (`o.weapon || 'M16A1'`: empty is the M16A1)
    pub weapon: &'a str,
    /// metres from the listener; under 2 is your own shot (`o.dist || 0`: NaN is 0)
    pub dist: f64,
    /// -1..1 (`o.pan || 0`)
    pub pan: f64,
    /// a supersonic round passing you (`o.crack`)
    pub crack: Option<CrackIn>,
    /// the echo off the hills (`o.echo !== false`: true unless the caller says false)
    pub echo: bool,
}

/// `o.crack`: `{ miss (m), delay (s) }`
#[derive(Clone, Copy, Debug)]
pub struct CrackIn {
    /// `o.crack.miss` ([`CRACK_MISS`] when the JS leaves it undefined)
    pub miss: f64,
    /// `o.crack.delay || 0`
    pub delay: f64,
}

/// `body(b)`'s object, once per rendered frame: the breath and the heart.
#[derive(Clone, Copy, Debug)]
pub struct BodyIn {
    /// the breathing's phase (rad): `sin > 0` inhales
    pub phase: f64,
    /// its depth 0..1 (silent under 0.35)
    pub depth: f64,
    /// breaths a minute (over 30: louder)
    pub rate: f64,
    /// the breath held: silence
    pub held: bool,
    /// heart rate (beats a minute; heard over 150)
    pub hr: f64,
}

/// `_noise`'s options object, with the JS's defaults in [`NZ`].
#[derive(Clone, Copy)]
struct Nz {
    ty: &'static str,
    f0: f64,
    /// `f1` (`null` by default; any falsy value: no sweep)
    f1: Option<f64>,
    q: f64,
    vol: f64,
    attack: f64,
    /// `out` (`None`: `this.master`)
    out: Option<Node>,
    /// `curve === 'exp'` (else `'lin'`)
    exp: bool,
}
const NZ: Nz = Nz { ty: "bandpass", f0: 1000.0, f1: None, q: 1.0, vol: 0.3, attack: 0.001, out: None, exp: true };

/// A weapon's report (`shot`'s table `P`).
#[derive(Clone, Copy)]
struct Wp {
    blast: f64,
    f: f64,
    body: f64,
    thump: f64,
    dur: f64,
}
fn weapon(w: &str) -> Option<Wp> {
    let p = |blast, f, body, thump, dur| Some(Wp { blast, f, body, thump, dur });
    match w {
        "M16A1" => p(1.0, 2600.0, 0.5, 95.0, 0.12),
        "M60" => p(1.25, 1800.0, 0.75, 75.0, 0.18),
        "M1911A1" => p(0.85, 1400.0, 0.7, 110.0, 0.11),
        "M203" => p(0.45, 500.0, 0.6, 140.0, 0.15),
        "M72A2" => p(1.6, 900.0, 1.0, 55.0, 0.5),
        "M2" => p(1.55, 1100.0, 1.0, 52.0, 0.24),
        _ => None,
    }
}

/// JS truthiness of a number (`if (x)`): not 0 and not NaN.
fn truth(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}
/// `x || 0`
fn or0(x: f64) -> f64 {
    if truth(x) { x } else { 0.0 }
}

#[derive(Clone, Copy)]
struct Nodes {
    /// `this.noise`: two seconds of white noise
    noise: Buffer,
    comp: Node,
    master: Node,
    /// the outdoor reverb and its return
    verb: Node,
    verb_g: Node,
    /// the breath: a looped noise source, a band, a shelf, a gain
    bs: Node,
    br_f: Node,
    br_f2: Node,
    br_g: Node,
}

/// `class InfantryAudio`
pub struct InfantryAudio {
    dest: Option<Node>,
    n: Option<Box<Nodes>>,
    /// `this.c`: the speed of sound (m/s)
    pub c: f64,
    /// `this.lastHeart`: the context time of the last heartbeat
    pub last_heart: f64,
}

impl InfantryAudio {
    /// `new InfantryAudio(ctx, dest)`: nothing is built until [`InfantryAudio::init`]. `dest` `None`: the
    /// destination (the game passes `sfx.master`).
    pub fn new(dest: Option<Node>) -> InfantryAudio {
        InfantryAudio { dest, n: None, c: 340.0, last_heart: 0.0 }
    }

    /// `this.master` exists (`init` has run)
    pub fn built(&self) -> bool {
        self.n.is_some()
    }

    /// `this.master` (once built)
    pub fn master(&self) -> Option<Node> {
        self.n.as_ref().map(|n| n.master)
    }

    /// `this.comp` (once built): the bus's compressor (its `reduction` is metered: `AudioCtx` publishes it)
    pub fn comp(&self) -> Option<Node> {
        self.n.as_ref().map(|n| n.comp)
    }

    /// `init()`: builds the noise, the master bus, the reverb and the breath on the first call; later calls do
    /// nothing (the JS resumes a suspended context first: this one is never suspended; the JS's own-context branch
    /// for a page without the game's context is not ported). Draws `2 * rate + 2 * floor(1.6 * rate)` values of
    /// `c.random`, in the JS's order.
    pub fn init(&mut self, c: &mut AudioCtx) {
        if self.n.is_some() {
            return;
        }
        let sr = c.sample_rate();
        let len = sr * 2.0;
        let b = c.create_buffer(1, len as u32, sr);
        for i in 0..len as usize {
            let r = (c.random)();
            c.channel_data_mut(b, 0)[i] = (r * 2.0 - 1.0) as f32;
        }
        // master: a compressor keeps the gun at your shoulder from clipping
        let comp = c.create_dynamics_compressor();
        c.set_value(comp.threshold(), -14.0);
        c.set_value(comp.ratio(), 6.0);
        c.set_value(comp.attack(), 0.002);
        c.set_value(comp.release(), 0.15);
        let master = c.create_gain();
        c.set_value(master.gain(), 0.8);
        c.connect(master, comp);
        let dest = self.dest.unwrap_or(c.destination());
        c.connect(comp, dest);
        // outdoor reverb: a short decaying noise impulse (open field + treeline)
        let rl = (sr * 1.6).floor();
        let ir = c.create_buffer(2, rl as u32, sr);
        for ch in 0..2 {
            for i in 0..rl as usize {
                let t = i as f64 / sr;
                let r = (c.random)();
                let x = (r * 2.0 - 1.0) * m::exp(-t * 3.2) * (if t < 0.04 { t / 0.04 } else { 1.0 }) * 0.6;
                c.channel_data_mut(ir, ch)[i] = x as f32;
            }
        }
        let verb = c.create_convolver();
        c.set_buffer(verb, Some(ir));
        let verb_g = c.create_gain();
        c.set_value(verb_g.gain(), 0.35);
        c.connect(verb, verb_g);
        c.connect(verb_g, master);
        // breathing: a looped noise through a formant-ish band, gain driven per frame
        let bs = c.create_buffer_source();
        c.set_buffer(bs, Some(b));
        c.set_loop(bs, true);
        let br_f = c.create_biquad_filter();
        c.set_type(br_f, "bandpass");
        c.set_value(br_f.frequency(), 900.0);
        c.set_value(br_f.Q(), 0.8);
        let br_f2 = c.create_biquad_filter();
        c.set_type(br_f2, "highshelf");
        c.set_value(br_f2.frequency(), 3000.0);
        c.set_value(br_f2.gain(), -12.0);
        let br_g = c.create_gain();
        c.set_value(br_g.gain(), 0.0);
        c.connect(bs, br_f);
        c.connect(br_f, br_f2);
        c.connect(br_f2, br_g);
        c.connect(br_g, master);
        c.start(bs);
        self.last_heart = 0.0;
        self.n = Some(Box::new(Nodes { noise: b, comp, master, verb, verb_g, bs, br_f, br_f2, br_g }));
    }

    // ------------------------------------------------------------------------------------------- building blocks

    /// `_noise(at, dur, o)`: a slice of the noise (from a random offset) through a filter, under an envelope.
    fn noise(&self, c: &mut AudioCtx, n: &Nodes, at: f64, dur: f64, o: Nz) {
        let s = c.create_buffer_source();
        c.set_buffer(s, Some(n.noise));
        let f = c.create_biquad_filter();
        c.set_type(f, o.ty);
        c.set_value_at_time(f.frequency(), o.f0, at);
        if let Some(f1) = o.f1.filter(|&x| truth(x)) {
            c.exponential_ramp_to_value_at_time(f.frequency(), m::max(20.0, f1), at + dur);
        }
        c.set_value(f.Q(), o.q);
        let g = c.create_gain();
        c.set_value_at_time(g.gain(), 0.0001, at);
        c.linear_ramp_to_value_at_time(g.gain(), o.vol, at + o.attack);
        if o.exp {
            c.exponential_ramp_to_value_at_time(g.gain(), 0.0001, at + dur);
        } else {
            c.linear_ramp_to_value_at_time(g.gain(), 0.0, at + dur);
        }
        c.connect(s, f);
        c.connect(f, g);
        c.connect(g, o.out.unwrap_or(n.master));
        let r = (c.random)();
        c.start_offset(s, at, r * 1.5);
        c.stop_at(s, at + dur + 0.05);
        for x in [s, f, g] {
            c.release(x);
        }
    }

    /// `_tone(at, dur, f0, f1, vol, type = 'sine', out = this.master)`
    #[allow(clippy::too_many_arguments)]
    fn tone(
        &self,
        c: &mut AudioCtx,
        n: &Nodes,
        at: f64,
        dur: f64,
        f0: f64,
        f1: f64,
        vol: f64,
        ty: &str,
        out: Option<Node>,
    ) {
        let o = c.create_oscillator();
        let g = c.create_gain();
        c.set_type(o, ty);
        c.set_value_at_time(o.frequency(), f0, at);
        if truth(f1) && f1 != f0 {
            c.exponential_ramp_to_value_at_time(o.frequency(), m::max(20.0, f1), at + dur);
        }
        c.set_value_at_time(g.gain(), 0.0001, at);
        c.linear_ramp_to_value_at_time(g.gain(), vol, at + 0.002);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.0001, at + dur);
        c.connect(o, g);
        c.connect(g, out.unwrap_or(n.master));
        c.start_at(o, at);
        c.stop_at(o, at + dur + 0.02);
        c.release(o);
        c.release(g);
    }

    /// `_dist(dist, pan = 0)`: low-pass by distance, gain by 1/r, a stereo pan, into the master and the reverb.
    /// Returns the chain's input and its three nodes (released by the caller once its sounds are connected).
    fn dist(&self, c: &mut AudioCtx, n: &Nodes, dist: f64, pan: f64) -> (Node, [Node; 3]) {
        let lp = c.create_biquad_filter();
        c.set_type(lp, "lowpass");
        c.set_value(lp.frequency(), m::max(350.0, 16000.0 / (1.0 + dist / 60.0)));
        c.set_value(lp.Q(), 0.5);
        let g = c.create_gain();
        c.set_value(g.gain(), m::pow(m::min(1.0, 6.0 / m::max(6.0, dist)), 0.9));
        let p = c.create_stereo_panner();
        c.connect(lp, g);
        c.set_value(p.pan(), m::max(-1.0, m::min(1.0, pan)));
        c.connect(g, p);
        c.connect(p, n.master);
        c.connect(p, n.verb);
        (lp, [lp, g, p])
    }

    // ------------------------------------------------------------------------------------------- gunshots

    /// `shot(o)`. An unknown weapon (the JS's `P = {}`): Chrome throws at the first `setValueAtTime(NaN)` (the
    /// blast's filter); the calls up to there are made and the rest is not (the Node recorder does not throw: not in
    /// the golden).
    pub fn shot(&self, c: &mut AudioCtx, o: &ShotIn) {
        let Some(n) = self.n.as_deref() else { return };
        let w = if o.weapon.is_empty() { "M16A1" } else { o.weapon };
        let dist = or0(o.dist);
        let now = c.current_time();
        let at = now + dist / self.c;
        let own = dist < 2.0;
        let pan = or0(o.pan);
        let mut chains = Vec::new();
        let out = if own {
            n.master
        } else {
            let (lp, ch) = self.dist(c, n, dist, pan);
            chains.extend(ch);
            lp
        };
        let Some(p) = weapon(w) else {
            // `this._noise(at, NaN, { f0: NaN ... })`: the source, its buffer, the filter, its type, then the throw
            let s = c.create_buffer_source();
            c.set_buffer(s, Some(n.noise));
            let f = c.create_biquad_filter();
            c.set_type(f, "bandpass");
            for x in [s, f].into_iter().chain(chains) {
                c.release(x);
            }
            return;
        };
        let v = if own { 0.9 } else { 1.6 };
        let out_ = Some(out);
        // the blast: a broadband crack with a fast decay, plus the low body
        self.noise(
            c,
            n,
            at,
            p.dur,
            Nz { ty: "bandpass", f0: p.f * 1.6, f1: Some(p.f * 0.5), q: 0.5, vol: p.blast * 0.9 * v, out: out_, ..NZ },
        );
        self.noise(
            c,
            n,
            at,
            p.dur * 2.2,
            Nz { ty: "lowpass", f0: 1800.0, f1: Some(200.0), q: 0.7, vol: p.body * 0.9 * v, out: out_, ..NZ },
        );
        self.tone(c, n, at, p.dur * 1.6, p.thump * 1.6, p.thump * 0.6, p.body * 0.6 * v, "sine", out_);
        if w == "M203" {
            self.tone(c, n, at, 0.12, 380.0, 160.0, 0.4 * v, "sine", out_); // "bloop"
        }
        if w == "M72A2" {
            // backblast roar
            self.noise(
                c,
                n,
                at + 0.02,
                0.9,
                Nz { ty: "lowpass", f0: 2500.0, f1: Some(300.0), q: 0.4, vol: 0.7 * v, out: out_, ..NZ },
            );
        }
        if own {
            // the action: the M16 buffer spring twang, the M60's heavy bolt, the .45 slide
            if w == "M16A1" {
                self.tone(c, n, now + 0.012, 0.07, 1180.0, 1060.0, 0.05, "triangle", None);
                self.noise(c, n, now + 0.01, 0.03, Nz { f0: 3500.0, q: 3.0, vol: 0.12, ..NZ });
            }
            if w == "M60" {
                self.noise(c, n, now + 0.03, 0.05, Nz { f0: 1200.0, q: 2.0, vol: 0.18, ..NZ });
                self.tone(c, n, now + 0.03, 0.05, 420.0, 300.0, 0.06, "square", None);
            }
            if w == "M1911A1" {
                self.noise(c, n, now + 0.025, 0.04, Nz { f0: 2200.0, q: 2.5, vol: 0.15, ..NZ });
            }
            // your own shot: the reverb tail and a late echo off the treeline (~150 m away)
            let e = c.create_gain();
            c.set_value(e.gain(), 0.5);
            c.connect(e, n.verb);
            self.noise(
                c,
                n,
                now,
                p.dur * 1.4,
                Nz { ty: "lowpass", f0: 3000.0, f1: Some(400.0), vol: p.blast * 0.6, out: Some(e), ..NZ },
            );
            c.release(e);
        }
        if o.echo {
            // echo off the hills / treeline: delayed, dull, quieter
            let ed = (dist + 2.0 * 140.0) / self.c - dist / self.c;
            let (eo, ch) = self.dist(c, n, dist + 280.0, -pan * 0.5);
            chains.extend(ch);
            let eo = Some(eo);
            self.noise(
                c,
                n,
                at + ed,
                p.dur * 3.0,
                Nz { ty: "lowpass", f0: 900.0, f1: Some(150.0), vol: p.blast * 0.35, out: eo, attack: 0.02, ..NZ },
            );
            self.noise(
                c,
                n,
                at + ed * 1.6,
                p.dur * 3.0,
                Nz { ty: "lowpass", f0: 600.0, f1: Some(120.0), vol: p.blast * 0.15, out: eo, attack: 0.03, ..NZ },
            );
        }
        for x in chains {
            c.release(x);
        }
        // the bullet's crack arrives BEFORE the report when it passes close by
        if let Some(k) = o.crack {
            self.crack(c, k.miss, or0(k.delay));
        }
    }

    /// `crack(miss = 3, delay = 0)`: the supersonic crack of a passing round, a short sharp N-wave, louder the
    /// closer; under 1.5 m the whine of a very close one.
    pub fn crack(&self, c: &mut AudioCtx, miss: f64, delay: f64) {
        let Some(n) = self.n.as_deref() else { return };
        let at = c.current_time() + delay;
        let v = m::min(1.0, 2.5 / m::max(0.5, miss));
        self.noise(c, n, at, 0.012, Nz { ty: "highpass", f0: 2200.0, q: 0.7, vol: 0.9 * v, attack: 0.0004, ..NZ });
        self.tone(c, n, at, 0.01, 1800.0, 700.0, 0.3 * v, "square", None);
        if miss < 1.5 {
            self.noise(
                c,
                n,
                at + 0.004,
                0.08,
                Nz { ty: "bandpass", f0: 5000.0, f1: Some(2500.0), q: 2.0, vol: 0.2 * v, ..NZ },
            );
        }
    }

    // ------------------------------------------------------------------------------------------- impacts

    /// `impact(material, dist = 50, pan = 0, result = 'stop')`: `'steel' | 'armour'` ring, `'water'` plops, `'wood'`,
    /// `'brick' | 'concrete'`, anything else (soil, flesh) a dull thud; `result` `'ricochet'` adds the whine.
    pub fn impact(&self, c: &mut AudioCtx, material: &str, dist: f64, pan: f64, result: &str) {
        let Some(n) = self.n.as_deref() else { return };
        let at = c.current_time() + dist / self.c;
        let (out, ch) = self.dist(c, n, dist, pan);
        let out = Some(out);
        match material {
            "steel" | "armour" => {
                self.tone(c, n, at, 1.1, 820.0, 800.0, 0.5, "sine", out);
                self.tone(c, n, at, 0.8, 1310.0, 1290.0, 0.25, "sine", out);
                self.tone(c, n, at, 0.6, 2140.0, 2100.0, 0.12, "sine", out);
                self.noise(c, n, at, 0.02, Nz { f0: 4000.0, q: 1.0, vol: 0.5, out, ..NZ });
            }
            "water" => {
                self.noise(
                    c,
                    n,
                    at,
                    0.15,
                    Nz { ty: "bandpass", f0: 1200.0, f1: Some(400.0), q: 2.0, vol: 0.4, out, ..NZ },
                );
                self.tone(c, n, at + 0.02, 0.08, 600.0, 1400.0, 0.15, "sine", out);
            }
            "wood" => self.noise(c, n, at, 0.06, Nz { ty: "bandpass", f0: 700.0, q: 2.0, vol: 0.5, out, ..NZ }),
            "brick" | "concrete" => {
                self.noise(c, n, at, 0.05, Nz { ty: "bandpass", f0: 2600.0, q: 1.2, vol: 0.5, out, ..NZ });
                self.noise(
                    c,
                    n,
                    at + 0.01,
                    0.2,
                    Nz { ty: "lowpass", f0: 1500.0, f1: Some(300.0), vol: 0.2, out, ..NZ },
                );
            }
            _ => self.noise(c, n, at, 0.09, Nz { ty: "lowpass", f0: 900.0, f1: Some(200.0), vol: 0.55, out, ..NZ }),
        }
        if result == "ricochet" {
            // the whine of a ricochet
            let r = (c.random)();
            self.tone(c, n, at + 0.005, 0.35, 2600.0 + r * 1500.0, 900.0, 0.18, "sine", out);
        }
        for x in ch {
            c.release(x);
        }
    }

    /// `explosion(dist = 50, pan = 0, size = 1)` (a dud: size 0.2, marine.js)
    pub fn explosion(&self, c: &mut AudioCtx, dist: f64, pan: f64, size: f64) {
        let Some(n) = self.n.as_deref() else { return };
        let at = c.current_time() + dist / self.c;
        let (out, ch) = self.dist(c, n, dist * 0.6, pan);
        let out = Some(out);
        self.noise(
            c,
            n,
            at,
            1.2 * size,
            Nz { ty: "lowpass", f0: 2400.0, f1: Some(60.0), q: 0.5, vol: 1.2 * size, out, ..NZ },
        );
        self.tone(c, n, at, 0.8, 70.0, 30.0, 0.9 * size, "sine", out);
        // debris and rumble
        self.noise(
            c,
            n,
            at + 0.05,
            1.8,
            Nz { ty: "lowpass", f0: 600.0, f1: Some(80.0), vol: 0.4 * size, out, attack: 0.05, ..NZ },
        );
        for x in ch {
            c.release(x);
        }
    }

    // ------------------------------------------------------------------------------------------- mechanics

    /// `mech(name, weapon = 'M16A1')`: the weapon's mechanics (the names of CDX-20261114-034's list, plus `brass`,
    /// `drop`, `stance`, `bipod`; anything else a generic click).
    pub fn mech(&self, c: &mut AudioCtx, name: &str, weapon: &str) {
        let Some(nd) = self.n.as_deref() else { return };
        let t = c.current_time();
        let n = |c: &mut AudioCtx, dl: f64, d: f64, o: Nz| self.noise(c, nd, t + dl, d, o);
        let tn = |c: &mut AudioCtx, dl: f64, d: f64, a: f64, b: f64, v: f64, ty: &str| {
            self.tone(c, nd, t + dl, d, a, b, v, ty, None)
        };
        let heavy = weapon == "M60";
        match name {
            "magOut" => {
                n(c, 0.0, 0.015, Nz { f0: 3000.0, q: 4.0, vol: 0.25, ..NZ });
                n(c, 0.02, 0.08, Nz { f0: 1600.0, f1: Some(900.0), q: 2.0, vol: 0.12, ..NZ });
            }
            "magIn" => {
                n(c, 0.0, 0.04, Nz { f0: 1400.0, q: 2.0, vol: 0.2, ..NZ });
                n(c, 0.05, 0.02, Nz { f0: 2800.0, q: 5.0, vol: 0.35, ..NZ });
                tn(c, 0.05, 0.03, 900.0, 700.0, 0.06, "square");
            }
            "slap" => {
                n(c, 0.0, 0.03, Nz { f0: 900.0, q: 1.0, vol: 0.35, ..NZ });
                n(c, 0.005, 0.015, Nz { f0: 2600.0, q: 4.0, vol: 0.25, ..NZ });
            }
            "chargeBack" => {
                let (d, f0, f1) = if heavy { (0.12, 1100.0, 700.0) } else { (0.09, 1800.0, 1100.0) };
                n(c, 0.0, d, Nz { f0, f1: Some(f1), q: 3.0, vol: 0.18, ..NZ });
                n(c, if heavy { 0.12 } else { 0.09 }, 0.02, Nz { f0: 2400.0, q: 4.0, vol: 0.3, ..NZ });
            }
            "chargeFwd" | "boltRelease" | "close" => {
                n(c, 0.0, 0.03, Nz { f0: if heavy { 1300.0 } else { 2200.0 }, q: 3.0, vol: 0.4, ..NZ });
                let (a, b) = if heavy { (500.0, 350.0) } else { (900.0, 700.0) };
                tn(c, 0.0, 0.04, a, b, 0.08, "square");
                if weapon == "M16A1" {
                    tn(c, 0.004, 0.06, 1180.0, 1060.0, 0.03, "triangle");
                }
            }
            "fa" => {
                n(c, 0.0, 0.02, Nz { f0: 1800.0, q: 4.0, vol: 0.3, ..NZ });
                n(c, 0.06, 0.02, Nz { f0: 1700.0, q: 4.0, vol: 0.2, ..NZ });
            }
            "selector" => n(c, 0.0, 0.012, Nz { f0: 4200.0, q: 6.0, vol: 0.25, ..NZ }),
            "click" => {
                n(c, 0.0, 0.012, Nz { f0: 3200.0, q: 5.0, vol: 0.35, ..NZ });
                tn(c, 0.0, 0.02, 1400.0, 1200.0, 0.05, "square");
            }
            "coverOpen" => {
                n(c, 0.0, 0.05, Nz { f0: 900.0, q: 2.0, vol: 0.3, ..NZ });
                tn(c, 0.0, 0.06, 300.0, 250.0, 0.08, "square");
            }
            "coverClose" => {
                n(c, 0.0, 0.04, Nz { f0: 1100.0, q: 2.0, vol: 0.45, ..NZ });
                tn(c, 0.0, 0.05, 260.0, 200.0, 0.12, "square");
            }
            "beltOn" => {
                for i in 0..5 {
                    let r = (c.random)();
                    n(c, i as f64 * 0.025, 0.02, Nz { f0: 3000.0 + r * 1500.0, q: 6.0, vol: 0.12, ..NZ });
                }
            }
            "barrelLatch" | "barrelOut" | "barrelIn" => {
                n(c, 0.0, 0.05, Nz { f0: 1500.0, q: 2.0, vol: 0.3, ..NZ });
                tn(c, 0.0, 0.15, 620.0, 600.0, 0.05, "sine");
            }
            "open" => n(c, 0.0, 0.06, Nz { f0: 1000.0, f1: Some(700.0), q: 2.0, vol: 0.3, ..NZ }),
            "insert" => n(c, 0.0, 0.05, Nz { f0: 700.0, q: 1.5, vol: 0.25, ..NZ }),
            "extend" => {
                n(c, 0.0, 0.2, Nz { f0: 600.0, f1: Some(1200.0), q: 1.0, vol: 0.2, ..NZ });
                n(c, 0.2, 0.03, Nz { f0: 1500.0, q: 3.0, vol: 0.4, ..NZ });
            }
            "arm" => n(c, 0.0, 0.02, Nz { f0: 2400.0, q: 4.0, vol: 0.35, ..NZ }),
            "pin" => n(c, 0.0, 0.03, Nz { f0: 3000.0, q: 5.0, vol: 0.2, ..NZ }),
            "brass" => {
                for i in 0..2 {
                    let r1 = (c.random)();
                    let dl = 0.15 + i as f64 * 0.07 + r1 * 0.05;
                    let r2 = (c.random)();
                    tn(c, dl, 0.05, 4200.0 + r2 * 2500.0, 4000.0, 0.02, "sine");
                }
            }
            "drop" => {
                n(c, 0.0, 0.06, Nz { f0: 1500.0, q: 2.0, vol: 0.2, ..NZ });
                n(c, 0.08, 0.03, Nz { f0: 1800.0, q: 3.0, vol: 0.12, ..NZ });
            }
            "stance" => {
                n(c, 0.0, 0.25, Nz { ty: "lowpass", f0: 900.0, f1: Some(200.0), vol: 0.2, ..NZ });
                for i in 0..3 {
                    let i = i as f64;
                    n(c, 0.05 + i * 0.06, 0.02, Nz { f0: 2500.0 + i * 300.0, q: 6.0, vol: 0.05, ..NZ });
                }
            }
            "bipod" => {
                n(c, 0.0, 0.03, Nz { f0: 2000.0, q: 4.0, vol: 0.3, ..NZ });
                n(c, 0.05, 0.03, Nz { f0: 1800.0, q: 4.0, vol: 0.25, ..NZ });
            }
            "deadTrigger" => n(c, 0.0, 0.008, Nz { f0: 2600.0, q: 6.0, vol: 0.1, ..NZ }),
            _ => n(c, 0.0, 0.03, Nz { f0: 2000.0, q: 3.0, vol: 0.15, ..NZ }),
        }
    }

    // ------------------------------------------------------------------------------------------- body

    /// `footstep(surface = 'grass', gait = 'walk', load = 20, stance = 'stand')`: surfaces `grass dirt sand mud rock
    /// concrete wood metal water` (anything else a dull step); gaits `walk run sprint crawl`; running, the gear
    /// jingles (more over 25 kg); then [`InfantryAudio::gear`] (the program does not call it again).
    pub fn footstep(&self, c: &mut AudioCtx, surface: &str, gait: &str, load: f64, stance: &str) {
        let Some(nd) = self.n.as_deref() else { return };
        let t = c.current_time();
        let k = match gait {
            "sprint" => 1.4,
            "run" => 1.1,
            "crawl" => 0.6,
            _ => 0.7,
        };
        let v = 0.18 * k;
        let n = |c: &mut AudioCtx, dl: f64, d: f64, o: Nz| self.noise(c, nd, t + dl, d, o);
        match surface {
            "grass" => {
                n(c, 0.0, 0.09, Nz { ty: "highpass", f0: 2500.0, vol: v * 0.6, ..NZ });
                n(c, 0.0, 0.05, Nz { ty: "lowpass", f0: 300.0, vol: v * 0.5, ..NZ });
            }
            "dirt" => {
                n(c, 0.0, 0.06, Nz { ty: "lowpass", f0: 500.0, vol: v * 0.9, ..NZ });
                n(c, 0.01, 0.07, Nz { ty: "bandpass", f0: 2500.0, q: 1.0, vol: v * 0.35, ..NZ });
            }
            "sand" => n(c, 0.0, 0.14, Nz { ty: "bandpass", f0: 1800.0, q: 0.6, vol: v * 0.5, ..NZ }),
            "mud" => {
                n(c, 0.0, 0.12, Nz { ty: "lowpass", f0: 400.0, vol: v * 0.9, ..NZ });
                self.tone(c, nd, t + 0.04, 0.05, 220.0, 500.0, v * 0.2, "sine", None);
            }
            "rock" => {
                n(c, 0.0, 0.04, Nz { ty: "bandpass", f0: 3200.0, q: 1.5, vol: v * 0.7, ..NZ });
                n(c, 0.02, 0.05, Nz { ty: "bandpass", f0: 1600.0, q: 1.5, vol: v * 0.4, ..NZ });
            }
            "concrete" => n(c, 0.0, 0.035, Nz { ty: "bandpass", f0: 1800.0, q: 1.2, vol: v * 0.8, ..NZ }),
            "wood" => {
                n(c, 0.0, 0.05, Nz { ty: "lowpass", f0: 600.0, vol: v, ..NZ });
                self.tone(c, nd, t, 0.08, 180.0, 140.0, v * 0.4, "sine", None);
            }
            "metal" => {
                n(c, 0.0, 0.04, Nz { f0: 1200.0, q: 2.0, vol: v * 0.6, ..NZ });
                self.tone(c, nd, t, 0.25, 640.0, 620.0, v * 0.2, "sine", None);
            }
            "water" => {
                n(c, 0.0, 0.25, Nz { ty: "bandpass", f0: 900.0, f1: Some(400.0), q: 1.2, vol: v * 1.1, ..NZ });
                n(c, 0.05, 0.2, Nz { ty: "highpass", f0: 3000.0, vol: v * 0.4, ..NZ });
            }
            _ => n(c, 0.0, 0.06, Nz { ty: "lowpass", f0: 600.0, vol: v, ..NZ }),
        }
        // gear: canteens, magazines in pouches, sling swivels jingle more running and with more on you
        if gait == "run" || gait == "sprint" {
            let count = 2 + if load > 25.0 { 2 } else { 0 };
            for _ in 0..count {
                let r1 = (c.random)();
                let dl = 0.02 + r1 * 0.08;
                let r2 = (c.random)();
                n(c, dl, 0.02, Nz { f0: 2500.0 + r2 * 3000.0, q: 8.0, vol: 0.03 * k, ..NZ });
            }
        }
        self.gear(c, gait, load, stance); // ngc/marine-polish
    }

    /// `gear(gait = 'walk', load = 20, stance = 'stand')`: the rest of the kit on each step: the belt's metal ticks,
    /// the canteens slosh, the pack and the e-tool knock on the run, nylon and the flak vest rustle crouched or
    /// crawling. Random choices drawn from `c.random` in the JS's order.
    pub fn gear(&self, c: &mut AudioCtx, gait: &str, load: f64, stance: &str) {
        let Some(nd) = self.n.as_deref() else { return };
        let t = c.current_time();
        let n = |c: &mut AudioCtx, dl: f64, d: f64, o: Nz| self.noise(c, nd, t + dl, d, o);
        let run = gait == "run" || gait == "sprint";
        let l = m::min(1.5, load / 25.0);
        if gait == "crawl" || stance == "prone" {
            n(
                c,
                0.0,
                0.35,
                Nz {
                    ty: "bandpass",
                    f0: 1400.0,
                    f1: Some(900.0),
                    q: 0.7,
                    vol: 0.05 * l,
                    attack: 0.08,
                    exp: false,
                    ..NZ
                },
            );
            return;
        }
        if stance == "crouch" {
            // nylon / vest rustle
            n(c, 0.0, 0.18, Nz { ty: "bandpass", f0: 1900.0, q: 0.9, vol: 0.03 * l, attack: 0.03, exp: false, ..NZ });
        }
        if (c.random)() < if run { 0.9 } else { 0.45 } {
            // metal tick
            let r1 = (c.random)();
            let dl = 0.01 + r1 * 0.04;
            let r2 = (c.random)();
            n(c, dl, 0.012, Nz { f0: 3800.0 + r2 * 2400.0, q: 10.0, vol: (if run { 0.035 } else { 0.016 }) * l, ..NZ });
        }
        if (c.random)() < if run { 0.7 } else { 0.3 } {
            // canteen slosh
            let r1 = (c.random)();
            let d = 0.05 + r1 * 0.05;
            let r2 = (c.random)();
            self.tone(c, nd, t + d, 0.09, 140.0 + r2 * 40.0, 90.0, (if run { 0.05 } else { 0.025 }) * l, "sine", None);
            n(c, d, 0.08, Nz { ty: "bandpass", f0: 600.0, q: 1.5, vol: (if run { 0.03 } else { 0.015 }) * l, ..NZ });
        }
        if run && load > 22.0 {
            // pack / e-tool knock
            let r = (c.random)();
            n(c, 0.03 + r * 0.05, 0.03, Nz { ty: "lowpass", f0: 380.0, vol: 0.06 * l, ..NZ });
        }
    }

    /// `aid(kind = 'dress')`: first aid you can hear (`dress | pack`, `seal`, `tq | tightenTQ | sling`, `opioid`,
    /// `splint`, `smelling | ammonia`; anything else cloth).
    pub fn aid(&self, c: &mut AudioCtx, kind: &str) {
        let Some(nd) = self.n.as_deref() else { return };
        let t = c.current_time();
        let n = |c: &mut AudioCtx, dl: f64, d: f64, o: Nz| self.noise(c, nd, t + dl, d, o);
        match kind {
            "dress" | "pack" => {
                for i in 0..6 {
                    // wrapper tear
                    let r1 = (c.random)();
                    let dl = i as f64 * 0.035 + r1 * 0.02;
                    let r2 = (c.random)();
                    n(c, dl, 0.03, Nz { ty: "highpass", f0: 2600.0 + r2 * 1500.0, vol: 0.07, ..NZ });
                }
                // cloth, the tails wrapped
                n(
                    c,
                    0.3,
                    0.6,
                    Nz {
                        ty: "bandpass",
                        f0: 1200.0,
                        f1: Some(800.0),
                        q: 0.6,
                        vol: 0.05,
                        attack: 0.1,
                        exp: false,
                        ..NZ
                    },
                );
                // the knot pulled
                n(c, 1.0, 0.15, Nz { ty: "bandpass", f0: 1500.0, q: 1.0, vol: 0.06, ..NZ });
            }
            "seal" => {
                for i in 0..8 {
                    let r = (c.random)();
                    n(c, i as f64 * 0.04, 0.04, Nz { ty: "highpass", f0: 4000.0 + r * 2000.0, vol: 0.05, ..NZ });
                }
            }
            "tq" | "tightenTQ" | "sling" => {
                // the strap drawn tight
                n(
                    c,
                    0.0,
                    0.35,
                    Nz { ty: "bandpass", f0: 900.0, f1: Some(1800.0), q: 1.2, vol: 0.08, attack: 0.05, ..NZ },
                );
                // windlass turns
                for i in 0..(if kind == "sling" { 0 } else { 5 }) {
                    let i = i as f64;
                    n(c, 0.45 + i * 0.16, 0.015, Nz { f0: 2400.0, q: 6.0, vol: 0.12, ..NZ });
                    // `t + 0.45 + i * 0.16`: (t + 0.45) + i * 0.16, not the noise's t + (0.45 + i * 0.16)
                    self.tone(c, nd, t + 0.45 + i * 0.16, 0.03, 420.0, 380.0, 0.03, "square", None);
                }
            }
            "opioid" => {
                // cap off, seal pierced
                n(c, 0.0, 0.02, Nz { f0: 3200.0, q: 5.0, vol: 0.12, ..NZ });
                n(c, 0.25, 0.015, Nz { f0: 2600.0, q: 6.0, vol: 0.15, ..NZ });
                // the tube squeezed
                n(c, 0.6, 0.3, Nz { ty: "bandpass", f0: 700.0, q: 2.0, vol: 0.05, attack: 0.05, exp: false, ..NZ });
            }
            "splint" => {
                for i in 0..4 {
                    // the wire bent
                    let i = i as f64;
                    self.tone(c, nd, t + i * 0.09, 0.05, 900.0 + i * 120.0, 700.0, 0.025, "triangle", None);
                    n(c, i * 0.09, 0.05, Nz { f0: 2200.0, q: 3.0, vol: 0.05, ..NZ });
                }
                n(c, 0.6, 0.5, Nz { ty: "bandpass", f0: 1100.0, q: 0.7, vol: 0.05, attack: 0.1, exp: false, ..NZ });
            }
            // the ampule crushed
            "smelling" | "ammonia" => n(c, 0.0, 0.02, Nz { f0: 3500.0, q: 4.0, vol: 0.18, ..NZ }),
            _ => n(c, 0.0, 0.4, Nz { ty: "bandpass", f0: 1300.0, q: 0.7, vol: 0.05, attack: 0.08, exp: false, ..NZ }),
        }
    }

    /// `swim(strong = 1)`: a breaststroke's pull and the hands' splash.
    pub fn swim(&self, c: &mut AudioCtx, strong: f64) {
        let Some(nd) = self.n.as_deref() else { return };
        let t = c.current_time();
        self.noise(
            c,
            nd,
            t,
            0.45,
            Nz {
                ty: "bandpass",
                f0: 650.0,
                f1: Some(380.0),
                q: 0.9,
                vol: 0.09 * strong,
                attack: 0.08,
                exp: false,
                ..NZ
            },
        );
        self.noise(c, nd, t + 0.25, 0.2, Nz { ty: "highpass", f0: 2600.0, vol: 0.04 * strong, ..NZ });
    }

    /// `rung()`: a hand on a ladder rung.
    pub fn rung(&self, c: &mut AudioCtx) {
        let Some(nd) = self.n.as_deref() else { return };
        let t = c.current_time();
        self.noise(c, nd, t, 0.03, Nz { f0: 1600.0, q: 3.0, vol: 0.12, ..NZ });
        let r = (c.random)();
        self.tone(c, nd, t, 0.18, 760.0 + r * 60.0, 740.0, 0.025, "sine", None);
    }

    /// `body(b)`, per rendered frame: the breath's level and band follow the phase (held: silent), and a heartbeat
    /// (two thumps) every `60 / hr` s while `hr > 150`.
    pub fn body(&mut self, c: &mut AudioCtx, b: &BodyIn) {
        let Some(nd) = self.n.as_deref().copied() else { return };
        let nd = &nd;
        let t = c.current_time();
        let inh = m::sin(b.phase);
        let loud = m::max(0.0, b.depth - 0.35) * if b.held { 0.0 } else { 1.0 };
        // inhale through the teeth is higher and softer, exhale lower and louder
        let g = loud * (if inh > 0.0 { 0.05 * inh } else { 0.08 * -inh }) * (if b.rate > 30.0 { 1.4 } else { 1.0 });
        c.set_target_at_time(nd.br_g.gain(), g, t, 0.05);
        c.set_target_at_time(nd.br_f.frequency(), if inh > 0.0 { 1400.0 } else { 700.0 }, t, 0.1);
        if b.hr > 150.0 && t - self.last_heart > 60.0 / b.hr {
            self.last_heart = t;
            let v1 = 0.15 * m::min(1.0, (b.hr - 150.0) / 40.0);
            self.tone(c, nd, t, 0.09, 55.0, 40.0, v1, "sine", None);
            let v2 = 0.1 * m::min(1.0, (b.hr - 150.0) / 40.0);
            self.tone(c, nd, t + 0.12, 0.08, 50.0, 38.0, v2, "sine", None);
        }
    }

    /// `gasp()`: the breath let go.
    pub fn gasp(&self, c: &mut AudioCtx) {
        let Some(nd) = self.n.as_deref() else { return };
        let t = c.current_time();
        self.noise(
            c,
            nd,
            t,
            0.5,
            Nz { ty: "bandpass", f0: 1100.0, f1: Some(600.0), q: 0.8, vol: 0.12, attack: 0.05, exp: false, ..NZ },
        );
    }

    /// The nodes the breath runs on (for a program that wants to mute it: not in the JS): the looped source, the
    /// band, the shelf, the gain.
    pub fn breath_nodes(&self) -> Option<[Node; 4]> {
        self.n.as_ref().map(|n| [n.bs, n.br_f, n.br_f2, n.br_g])
    }

    /// The reverb (the convolver) and its return gain.
    pub fn verb_nodes(&self) -> Option<[Node; 2]> {
        self.n.as_ref().map(|n| [n.verb, n.verb_g])
    }
}

/// The golden script's driver (tools/golden/audio/infantryaudio.mjs): one instance, `make` then the methods with the
/// JS's arguments (absent ones take the JS's defaults).
#[derive(Default)]
pub struct InfantryScript {
    a: Option<InfantryAudio>,
}
impl InfantryScript {
    pub fn new() -> InfantryScript {
        InfantryScript::default()
    }
    /// The instance once made.
    pub fn audio(&mut self) -> Option<&mut InfantryAudio> {
        self.a.as_mut()
    }
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        let master = sfx.master;
        let c = sfx.ctx.as_mut().unwrap();
        if f == "make" {
            self.a = Some(InfantryAudio::new(master));
            return;
        }
        let x = self.a.as_mut().unwrap();
        let s = |i: usize, d: &'static str| -> String { a.get(i).and_then(Value::as_str).unwrap_or(d).to_string() };
        let n = |i: usize, d: f64| a.get(i).filter(|v| !v.is_null()).map_or(d, num);
        match f {
            "init" => x.init(c),
            "shot" => {
                let o = &a[0];
                let crack = o.get("crack").filter(|v| v.is_object()).map(|k| CrackIn {
                    miss: k.get("miss").filter(|v| !v.is_null()).map_or(CRACK_MISS, num),
                    delay: k.get("delay").filter(|v| !v.is_null()).map_or(f64::NAN, num),
                });
                let w = o.get("weapon").and_then(Value::as_str).unwrap_or("");
                let field = |k: &str| o.get(k).filter(|v| !v.is_null()).map_or(f64::NAN, num);
                let echo = o.get("echo") != Some(&Value::Bool(false));
                x.shot(c, &ShotIn { weapon: w, dist: field("dist"), pan: field("pan"), crack, echo });
            }
            "crack" => x.crack(c, n(0, CRACK_MISS), n(1, 0.0)),
            "impact" => {
                // `impact()` with no material: `material` undefined, the default branch
                x.impact(c, &s(0, "undefined"), n(1, DEFAULT_DIST), n(2, 0.0), &s(3, "stop"))
            }
            "explosion" => x.explosion(c, n(0, DEFAULT_DIST), n(1, 0.0), n(2, 1.0)),
            "mech" => x.mech(c, &s(0, ""), &s(1, "M16A1")),
            "footstep" => x.footstep(c, &s(0, "grass"), &s(1, "walk"), n(2, DEFAULT_LOAD), &s(3, "stand")),
            "gear" => x.gear(c, &s(0, "walk"), n(1, DEFAULT_LOAD), &s(2, "stand")),
            "aid" => x.aid(c, &s(0, "dress")),
            "swim" => x.swim(c, n(0, 1.0)),
            "rung" => x.rung(c),
            "body" => {
                let b = &a[0];
                let field = |k: &str| b.get(k).filter(|v| !v.is_null()).map_or(f64::NAN, num);
                x.body(
                    c,
                    &BodyIn {
                        phase: field("phase"),
                        depth: field("depth"),
                        rate: field("rate"),
                        held: truthy(b, "held"),
                        hr: field("hr"),
                    },
                );
            }
            "gasp" => x.gasp(c),
            _ => panic!("infantryaudio step {f}"),
        }
    }
}
