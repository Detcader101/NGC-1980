//! `game/js/units/defence/sound.js` (`createDefenceSound(sfx)`): the air defence units, heard, on the game's `Sfx`.
//! One-shots scaled by the caller's distance factor (bursts of automatic fire, heavy rounds, barrel and turret
//! whine, missile launches, the LANCE's steam vent); two shared continuous voices: the cockpit's lock / launch warning
//! and the nearest LANCE's hum. Everything is a no-op until the game's context exists. Golden:
//! tools/golden/audio/defencesound.mjs.
//!
//! **What the program fills each frame**, from `ngc_war::defence::brain::Brain` (the JS `brain.js` calls these at
//! the end of its update, line 602, before it clears them): [`DefenceSound::warn`]`(mode, p)` from the published
//! radar-warning picture `brain.cm.rwr.mode` / `brain.cm.rwr.p` (the brain's `warn_mode` / `warn_p` as they stood
//! before the reset), and [`DefenceSound::laser`]`(st, p, k)` from the brain's `laser_st` / `laser_p` / `laser_k`
//! (cleared by the brain at the end of `update`: they must be read before, or kept: see the findings' requests). The
//! one-shots are events of the brain (`snd.burst` per gun type, `thud`, `launch`, `whine`, `vent` at brain.js lines
//! 281-615) that the Rust brain does not emit yet; `silence()` on the war's reset.

use crate::script::{num, num_or};
use crate::sfx::Sfx;
use crate::{AudioCtx, Node, Param};
use ngc_core::jsmath as m;
use serde_json::Value;

/// `S.burst`'s options (`{ band = 1400, tone = 70, q = 0.9 }`)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BurstOpts {
    pub band: f64,
    pub tone: f64,
    pub q: f64,
}
impl Default for BurstOpts {
    fn default() -> BurstOpts {
        BurstOpts { band: 1400.0, tone: 70.0, q: 0.9 }
    }
}

struct LockV {
    o: Node,
    g: Node,
    ph: f64,
    last: f64,
}
struct LaserV {
    o: Node,
    o2: Node,
    lp: Node,
    ng: Node,
    g: Node,
}

/// `createDefenceSound(sfx)`
#[derive(Default)]
pub struct DefenceSound {
    lock_v: Option<LockV>,
    laser_v: Option<LaserV>,
}

fn ok(sfx: &Sfx) -> bool {
    sfx.ctx.is_some() && sfx.master.is_some()
}
fn noise_src(c: &mut AudioCtx, noise: Option<crate::Buffer>) -> Node {
    let s = c.create_buffer_source();
    c.set_buffer(s, noise);
    c.set_loop(s, true);
    s
}

impl DefenceSound {
    pub fn new() -> DefenceSound {
        DefenceSound::default()
    }

    /// `S.burst(rate, dur, k, { band, tone, q })`: band-passed noise chopped by a square wave at the firing rate,
    /// with a low body tone.
    pub fn burst(&mut self, sfx: &mut Sfx, rate: f64, dur: f64, k: f64, o: BurstOpts) {
        if !ok(sfx) || k < 0.02 {
            return;
        }
        let (noise, master) = (sfx.noise, sfx.master.unwrap());
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        let n = noise_src(c, noise);
        let f = c.create_biquad_filter();
        c.set_type(f, "bandpass");
        c.set_value(f.frequency(), o.band);
        c.set_value(f.Q(), o.q);
        let chop = c.create_gain();
        c.set_value(chop.gain(), 0.0);
        let lfo = c.create_oscillator();
        c.set_type(lfo, "square");
        c.set_value(lfo.frequency(), rate);
        let depth = c.create_gain();
        c.set_value(depth.gain(), 0.5);
        c.connect(lfo, depth);
        c.connect_param(depth, chop.gain());
        let bias = c.create_constant_source();
        c.set_value(bias.offset(), 0.5);
        c.connect_param(bias, chop.gain());
        c.start_at(bias, t);
        c.stop_at(bias, t + dur + 0.1);
        let body = c.create_oscillator();
        c.set_type(body, "sawtooth");
        c.set_value(body.frequency(), o.tone);
        let bg = c.create_gain();
        c.set_value(bg.gain(), 0.35);
        c.connect(body, bg);
        c.connect(bg, chop);
        let g = c.create_gain();
        c.set_value_at_time(g.gain(), 0.0001, t);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.32 * k, t + 0.02);
        c.set_value_at_time(g.gain(), 0.32 * k, t + dur);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.0001, t + dur + 0.18);
        c.connect(n, f);
        c.connect(f, chop);
        c.connect(chop, g);
        c.connect(g, master);
        let r = (c.random)();
        c.start_offset(n, t, r);
        c.start_at(lfo, t);
        c.start_at(body, t);
        for s in [n, lfo, body] {
            c.stop_at(s, t + dur + 0.25);
        }
        for x in [n, f, chop, lfo, depth, bias, body, bg, g] {
            c.release(x);
        }
    }

    /// `S.thud(k)`: a single heavy round.
    pub fn thud(&mut self, sfx: &mut Sfx, k: f64) {
        if !ok(sfx) || k < 0.02 {
            return;
        }
        sfx.noise_burst(500.0, 70.0, 0.22, 0.42 * k);
        sfx.blip(140.0, 45.0, 0.15, "sine", 0.25 * k);
    }

    /// `S.whine(k, f0 = 220, f1 = 900, dur = 0.5)`: barrels spinning up, a turret slewing hard.
    pub fn whine(&mut self, sfx: &mut Sfx, k: f64, f0: f64, f1: f64, dur: f64) {
        if !ok(sfx) || k < 0.02 {
            return;
        }
        sfx.blip(f0, f1, dur, "sawtooth", 0.035 * k);
    }

    /// `S.launch(k)`: a missile leaving its tube.
    pub fn launch(&mut self, sfx: &mut Sfx, k: f64) {
        if !ok(sfx) || k < 0.02 {
            return;
        }
        sfx.noise_burst(250.0, 60.0, 0.35, 0.5 * k);
        sfx.noise_burst(3200.0, 400.0, 1.4, 0.32 * k);
    }

    /// `S.warn(mode, p = 0)`: the cockpit warning; mode 0 off, 1 being locked (beeps, faster with p), 2 locked
    /// (a steady warble), 3 launch (a fast high warble).
    pub fn warn(&mut self, sfx: &mut Sfx, mode: f64, p: f64) {
        if !ok(sfx) {
            return;
        }
        let master = sfx.master.unwrap();
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        if self.lock_v.is_none() {
            let o = c.create_oscillator();
            c.set_type(o, "square");
            c.set_value(o.frequency(), 1000.0);
            let f = c.create_biquad_filter();
            c.set_type(f, "lowpass");
            c.set_value(f.frequency(), 2600.0);
            let g = c.create_gain();
            c.set_value(g.gain(), 0.0);
            c.connect(o, f);
            c.connect(f, g);
            c.connect(g, master);
            c.start(o);
            self.lock_v = Some(LockV { o, g, ph: 0.0, last: t });
        }
        let v = self.lock_v.as_mut().unwrap();
        let dt = m::min(0.1, t - v.last);
        v.last = t;
        let (mut on, mut fr) = (0.0, 1000.0);
        if mode == 1.0 {
            v.ph += dt * (2.0 + 8.0 * p);
            on = if v.ph % 1.0 < 0.35 { 1.0 } else { 0.0 };
            fr = 900.0;
        } else if mode == 2.0 {
            v.ph += dt * 6.0;
            on = 1.0;
            fr = if v.ph % 1.0 < 0.5 { 1050.0 } else { 950.0 };
        } else if mode == 3.0 {
            v.ph += dt * 14.0;
            on = 1.0;
            fr = if v.ph % 1.0 < 0.5 { 1500.0 } else { 1250.0 };
        }
        c.set_target_at_time(v.g.gain(), on * 0.045, t, 0.006);
        c.set_target_at_time(v.o.frequency(), fr, t, 0.004);
    }

    /// `S.laser(st, p, k)`: the LANCE; st 0 idle, 1 charging (p 0..1), 2 firing; k the distance loudness.
    pub fn laser(&mut self, sfx: &mut Sfx, st: f64, p: f64, k: f64) {
        if !ok(sfx) {
            return;
        }
        let (noise, master) = (sfx.noise, sfx.master.unwrap());
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        if self.laser_v.is_none() {
            let o = c.create_oscillator();
            c.set_type(o, "sawtooth");
            c.set_value(o.frequency(), 60.0);
            let o2 = c.create_oscillator();
            c.set_type(o2, "square");
            c.set_value(o2.frequency(), 120.0);
            let lp = c.create_biquad_filter();
            c.set_type(lp, "lowpass");
            c.set_value(lp.frequency(), 600.0);
            c.set_value(lp.Q(), 6.0);
            let n = noise_src(c, noise);
            let bp = c.create_biquad_filter();
            c.set_type(bp, "bandpass");
            c.set_value(bp.frequency(), 3200.0);
            c.set_value(bp.Q(), 1.2);
            let ng = c.create_gain();
            c.set_value(ng.gain(), 0.0);
            let g = c.create_gain();
            c.set_value(g.gain(), 0.0);
            c.connect(o, lp);
            c.connect(o2, lp);
            c.connect(lp, g);
            c.connect(n, bp);
            c.connect(bp, ng);
            c.connect(ng, g);
            c.connect(g, master);
            c.start(o);
            c.start(o2);
            c.start(n);
            self.laser_v = Some(LaserV { o, o2, lp, ng, g });
        }
        let l = self.laser_v.as_ref().unwrap();
        let sp = |c: &mut AudioCtx, prm: Param, v: f64, tc: f64| c.set_target_at_time(prm, v, t, tc);
        if st == 0.0 || k < 0.02 {
            sp(c, l.g.gain(), 0.0, 0.15);
            return;
        }
        if st == 1.0 {
            sp(c, l.o.frequency(), 55.0 + 260.0 * p * p, 0.04);
            sp(c, l.o2.frequency(), 110.0 + 520.0 * p * p, 0.04);
            sp(c, l.lp.frequency(), 400.0 + 2200.0 * p, 0.04);
            sp(c, l.ng.gain(), 0.02 * p, 0.04);
            sp(c, l.g.gain(), (0.03 + 0.07 * p) * k, 0.04);
        } else {
            let r = (c.random)();
            sp(c, l.o.frequency(), 330.0 + r * 25.0, 0.01);
            sp(c, l.o2.frequency(), 660.0, 0.02);
            sp(c, l.lp.frequency(), 2800.0, 0.04);
            let r = (c.random)();
            sp(c, l.ng.gain(), 0.5 + r * 0.3, 0.01);
            sp(c, l.g.gain(), 0.12 * k, 0.04);
        }
    }

    /// `S.vent(k)`: steam venting from the LANCE radiators.
    pub fn vent(&mut self, sfx: &mut Sfx, k: f64) {
        if !ok(sfx) || k < 0.02 {
            return;
        }
        sfx.noise_burst(5000.0, 1500.0, 1.2, 0.12 * k);
    }

    /// `S.silence()`
    pub fn silence(&mut self, sfx: &mut Sfx) {
        self.warn(sfx, 0.0, 0.0);
        self.laser(sfx, 0.0, 0.0, 0.0);
    }

    /// Run one step of a golden script (tools/golden/audio/defencesound.mjs).
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        let arg = |i: usize, d: f64| a.get(i).filter(|v| !v.is_null()).map_or(d, num);
        match f {
            "burst" => {
                let o = a.get(3).map_or(BurstOpts::default(), |o| BurstOpts {
                    band: num_or(o, "band", 1400.0),
                    tone: num_or(o, "tone", 70.0),
                    q: num_or(o, "q", 0.9),
                });
                self.burst(sfx, num(&a[0]), num(&a[1]), num(&a[2]), o)
            }
            "thud" => self.thud(sfx, num(&a[0])),
            "whine" => self.whine(sfx, num(&a[0]), arg(1, 220.0), arg(2, 900.0), arg(3, 0.5)),
            "launch" => self.launch(sfx, num(&a[0])),
            "warn" => self.warn(sfx, num(&a[0]), arg(1, 0.0)),
            "laser" => self.laser(sfx, num(&a[0]), num(&a[1]), num(&a[2])),
            "vent" => self.vent(sfx, num(&a[0])),
            "silence" => self.silence(sfx),
            _ => panic!("defencesound step {f}"),
        }
    }
}
