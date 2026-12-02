//! `game/js/units/air/airlift/airliftaudio.js` (`createAirliftAudio(sfx)`): the airlift's own sounds on the game's
//! bus. One-shots: the cargo hook's keeper snapping shut ([`AirliftAudio::hook`]), the hook opening under load
//! ([`AirliftAudio::release`]), a G-11A or extraction chute cracking open ([`AirliftAudio::crack`]), a platform landing
//! on its honeycomb ([`AirliftAudio::thud`]); two continuous voices: the pendant's creak under load
//! ([`AirliftAudio::strain`]) and the platform running aft on the rollers ([`AirliftAudio::rollers`]). Golden:
//! tools/golden/audio/airliftaudio.mjs.
//!
//! **What the program calls**, from `ngc_air::airlift` (the JS callers: airlift.js and airdrop.js):
//! - each frame while a load is slung (airlift.js line 260): `strain(if sling.taut { sling.tg } else { 0 }, piloted)`
//!   from `ngc_air::airlift::sling` (`taut`, `tg`: tension over the load's weight); `strain(0, true)` when the load is
//!   set down or gone;
//! - each frame of an extraction (airdrop.js line 173): `rollers(min(1, v_rel / 6), distance from the camera)` from
//!   `ngc_air::airlift::heavydrop`'s platform speed relative to the floor; `rollers(0, 0)` after;
//! - events: `hook()` when the keeper closes on the apex; `release()` when the hook opens or the sling parts
//!   (`sling.parted`); `crack(distance)` at green light and when each canopy opens; `thud(distance, vz_land / 8)` at
//!   touchdown (`heavydrop`'s `vz_land`); `silence()` on reset.

use crate::script::num;
use crate::sfx::Sfx;
use crate::{AudioCtx, Buffer, Node};
use ngc_core::jsmath as m;
use serde_json::Value;

/// `createAirliftAudio(sfx)`
#[derive(Default)]
pub struct AirliftAudio {
    strain: Option<(Node, Node)>,
    roll: Option<(Node, Node)>,
}

fn ok(sfx: &Sfx) -> bool {
    sfx.ctx.is_some() && sfx.master.is_some() && sfx.noise.is_some()
}

/// `burst(c, t, f0, f1, dur, vol, type = 'bandpass', q = 1.2)`
#[allow(clippy::too_many_arguments)]
fn burst(
    c: &mut AudioCtx,
    noise: Buffer,
    master: Node,
    t: f64,
    f0: f64,
    f1: f64,
    dur: f64,
    vol: f64,
    ty: &str,
    q: f64,
) {
    let s = c.create_buffer_source();
    c.set_buffer(s, Some(noise));
    let f = c.create_biquad_filter();
    c.set_type(f, ty);
    c.set_value(f.Q(), q);
    c.set_value_at_time(f.frequency(), f0, t);
    c.exponential_ramp_to_value_at_time(f.frequency(), m::max(20.0, f1), t + dur);
    let g = c.create_gain();
    c.set_value_at_time(g.gain(), vol, t);
    c.exponential_ramp_to_value_at_time(g.gain(), 0.0005, t + dur);
    c.connect(s, f);
    c.connect(f, g);
    c.connect(g, master);
    let r = (c.random)();
    c.start_offset(s, t, r);
    c.stop_at(s, t + dur + 0.05);
    for n in [s, f, g] {
        c.release(n);
    }
}

/// `tone(c, t, f0, f1, dur, vol, type = 'triangle')`
#[allow(clippy::too_many_arguments)]
fn tone(c: &mut AudioCtx, master: Node, t: f64, f0: f64, f1: f64, dur: f64, vol: f64, ty: &str) {
    let o = c.create_oscillator();
    c.set_type(o, ty);
    c.set_value_at_time(o.frequency(), f0, t);
    c.exponential_ramp_to_value_at_time(o.frequency(), m::max(20.0, f1), t + dur);
    let g = c.create_gain();
    c.set_value_at_time(g.gain(), vol, t);
    c.exponential_ramp_to_value_at_time(g.gain(), 0.0005, t + dur);
    c.connect(o, g);
    c.connect(g, master);
    c.start_at(o, t);
    c.stop_at(o, t + dur + 0.02);
    c.release(o);
    c.release(g);
}

/// A looped noise through a band-pass into a gain at 0 (the two continuous voices).
fn looped(c: &mut AudioCtx, noise: Buffer, master: Node, q: f64, f: f64) -> (Node, Node) {
    let s = c.create_buffer_source();
    c.set_buffer(s, Some(noise));
    c.set_loop(s, true);
    let fl = c.create_biquad_filter();
    c.set_type(fl, "bandpass");
    c.set_value(fl.Q(), q);
    c.set_value(fl.frequency(), f);
    let g = c.create_gain();
    c.set_value(g.gain(), 0.0);
    c.connect(s, fl);
    c.connect(fl, g);
    c.connect(g, master);
    let r = (c.random)();
    c.start_offset(s, 0.0, r);
    (g, fl)
}

impl AirliftAudio {
    pub fn new() -> AirliftAudio {
        AirliftAudio::default()
    }

    fn parts(sfx: &mut Sfx) -> (&mut AudioCtx, Buffer, Node) {
        let (noise, master) = (sfx.noise.unwrap(), sfx.master.unwrap());
        (sfx.ctx.as_mut().unwrap(), noise, master)
    }

    /// `A.hook()`: the keeper's click-click and the clunk.
    pub fn hook(&mut self, sfx: &mut Sfx) {
        if !ok(sfx) {
            return;
        }
        let (c, n, mst) = AirliftAudio::parts(sfx);
        let t = c.current_time();
        burst(c, n, mst, t, 3200.0, 2400.0, 0.04, 0.35, "bandpass", 6.0);
        burst(c, n, mst, t + 0.07, 2800.0, 1800.0, 0.05, 0.3, "bandpass", 6.0);
        tone(c, mst, t + 0.06, 340.0, 180.0, 0.12, 0.25, "square");
        burst(c, n, mst, t + 0.06, 600.0, 150.0, 0.14, 0.25, "lowpass", 1.2);
    }

    /// `A.release()`: the solenoid thunk, the ring and links clattering clear.
    pub fn release(&mut self, sfx: &mut Sfx) {
        if !ok(sfx) {
            return;
        }
        let (c, n, mst) = AirliftAudio::parts(sfx);
        let t = c.current_time();
        tone(c, mst, t, 160.0, 90.0, 0.08, 0.3, "square");
        burst(c, n, mst, t, 900.0, 200.0, 0.1, 0.3, "lowpass", 1.2);
        for i in 0..4 {
            let r = (c.random)();
            burst(c, n, mst, t + 0.18 + i as f64 * 0.07 + r * 0.03, 4200.0, 2600.0, 0.035, 0.12, "bandpass", 8.0);
        }
    }

    /// `A.strain(k, aboard = true)`: the pendant's creak, its level following the tension `k` (0..1+), heard aboard.
    pub fn strain(&mut self, sfx: &mut Sfx, k: f64, aboard: bool) {
        if !ok(sfx) {
            return;
        }
        let (c, n, mst) = AirliftAudio::parts(sfx);
        let (g, f) = *self.strain.get_or_insert_with(|| looped(c, n, mst, 9.0, 180.0));
        let t = c.current_time();
        let v = if aboard { m::min(0.12, m::max(0.0, k - 0.15) * 0.08) } else { 0.0 };
        c.set_target_at_time(g.gain(), v, t, 0.15);
        c.set_target_at_time(f.frequency(), 140.0 + 120.0 * m::min(2.0, k), t, 0.2);
    }

    /// `A.crack(d = 0)`: a canopy cracking open and the whump, `d` metres away (late by the sound's travel).
    pub fn crack(&mut self, sfx: &mut Sfx, d: f64) {
        if !ok(sfx) {
            return;
        }
        let (c, n, mst) = AirliftAudio::parts(sfx);
        let t = c.current_time() + d / 340.0;
        let k = m::max(0.0, 1.0 - d / 900.0);
        if k <= 0.0 {
            return;
        }
        burst(c, n, mst, t, 2600.0, 900.0, 0.12, 0.55 * k, "highpass", 0.7);
        burst(c, n, mst, t + 0.03, 400.0, 60.0, 0.6, 0.6 * k, "lowpass", 1.2);
    }

    /// `A.thud(d = 0, power = 1)`: the honeycomb crushing.
    pub fn thud(&mut self, sfx: &mut Sfx, d: f64, power: f64) {
        if !ok(sfx) {
            return;
        }
        let (c, n, mst) = AirliftAudio::parts(sfx);
        let t = c.current_time() + d / 340.0;
        let k = m::max(0.0, 1.0 - d / 700.0) * m::min(1.5, power);
        if k <= 0.0 {
            return;
        }
        burst(c, n, mst, t, 300.0, 40.0, 0.5, 0.7 * k, "lowpass", 1.2);
        burst(c, n, mst, t, 1500.0, 400.0, 0.25, 0.25 * k, "bandpass", 0.8);
    }

    /// `A.rollers(k, d = 0)`: the platform running aft on the conveyor.
    pub fn rollers(&mut self, sfx: &mut Sfx, k: f64, d: f64) {
        if !ok(sfx) {
            return;
        }
        let (c, n, mst) = AirliftAudio::parts(sfx);
        let (g, f) = *self.roll.get_or_insert_with(|| looped(c, n, mst, 2.0, 120.0));
        let t = c.current_time();
        let v = m::max(0.0, 1.0 - d / 400.0) * m::min(1.0, k) * 0.35;
        c.set_target_at_time(g.gain(), v, t, 0.05);
        c.set_target_at_time(f.frequency(), 90.0 + 220.0 * m::min(1.0, k), t, 0.1);
    }

    /// `A.silence()`
    pub fn silence(&mut self, sfx: &mut Sfx) {
        if !ok(sfx) {
            return;
        }
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        if let Some((g, _)) = self.strain {
            c.set_target_at_time(g.gain(), 0.0, t, 0.05);
        }
        if let Some((g, _)) = self.roll {
            c.set_target_at_time(g.gain(), 0.0, t, 0.05);
        }
    }

    /// Run one step of a golden script (tools/golden/audio/airliftaudio.mjs).
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        let arg = |i: usize, d: f64| a.get(i).filter(|v| !v.is_null()).map_or(d, num);
        match f {
            "hook" => self.hook(sfx),
            "release" => self.release(sfx),
            "strain" => self.strain(sfx, num(&a[0]), a.get(1).and_then(Value::as_bool).unwrap_or(true)),
            "crack" => self.crack(sfx, arg(0, 0.0)),
            "thud" => self.thud(sfx, arg(0, 0.0), arg(1, 1.0)),
            "rollers" => self.rollers(sfx, num(&a[0]), arg(1, 0.0)),
            "silence" => self.silence(sfx),
            _ => panic!("airliftaudio step {f}"),
        }
    }
}
