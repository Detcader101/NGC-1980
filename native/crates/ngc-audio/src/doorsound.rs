//! The sound in `game/js/interiors/interiors.js` (`doorSound(e)`, a closure of `createInteriors`): latches, hinges,
//! the watertight doors' dogs, garage and barn doors; each sound with a fresh noise buffer of its own length; the
//! loudness from the camera's distance to the door. Golden: tools/golden/audio/doorsound.mjs (the function's source is
//! taken from interiors.js and run on its own: `createInteriors` needs the scene).
//!
//! **What the program calls**: once per door event per frame (interiors.js line 310: `for (const e of DOORS.events)
//! doorSound(e)`, then the events cleared), with the event from doors.js (`{ D, open, shut?, locked? }`: `W.open`,
//! `W.close`, and the `shut` event when a dogged door's leaf reaches 0) as [`DoorEvent`], the door's `D.cx` / `D.cz` and
//! `D.d.kind`, and the camera's x / z (`IN.cam`, `None` before the first update: the distance is then 5 m). The
//! interiors (doors.js) are not ported to Rust yet: the program builds the event where it moves a door.

use crate::script::{num_or, truthy};
use crate::sfx::Sfx;
use crate::{AudioCtx, Node};
use ngc_core::jsmath as m;
use serde_json::Value;

/// A door event (doors.js `W.events`) with what `doorSound` reads of its door.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoorEvent {
    /// `D.d.kind`: 'house', 'inner', 'shop', 'church', 'mil', 'barn', 'garage', 'wt', 'hatch', 'gate'
    pub kind: String,
    /// `D.cx`, `D.cz`
    pub cx: f64,
    pub cz: f64,
    pub open: bool,
    pub shut: bool,
    pub locked: bool,
}

/// `doorSound(e)`; `cam`: the camera's x / z (`IN.cam.position`).
pub fn door_sound(sfx: &mut Sfx, e: &DoorEvent, cam: Option<(f64, f64)>) {
    let Some(master) = sfx.master else { return };
    let Some(c) = sfx.ctx.as_mut() else { return };
    let t = c.current_time();
    let out = master;
    let dist = match cam {
        Some((x, z)) => m::hypot2(x - e.cx, z - e.cz),
        None => 5.0,
    };
    let vol = m::min(1.0, 6.0 / m::max(2.0, dist)) * 0.5;
    if vol < 0.03 {
        return;
    }
    let noise = |c: &mut AudioCtx, dur: f64, f0: f64, f1: f64, q: f64, gain: f64, at: f64, ty: &str| {
        let n = c.create_buffer_source();
        let sr = c.sample_rate();
        let len = (sr * dur).ceil();
        let b = c.create_buffer(1, len as u32, sr);
        for i in 0..len as usize {
            let r = (c.random)();
            c.channel_data_mut(b, 0)[i] = (r * 2.0 - 1.0) as f32;
        }
        c.set_buffer(n, Some(b));
        let f = c.create_biquad_filter();
        c.set_type(f, ty);
        c.set_value_at_time(f.frequency(), f0, t + at);
        c.exponential_ramp_to_value_at_time(f.frequency(), f1, t + at + dur);
        c.set_value(f.Q(), q);
        let g = c.create_gain();
        c.set_value_at_time(g.gain(), 0.0, t + at);
        c.linear_ramp_to_value_at_time(g.gain(), gain * vol, t + at + 0.005);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.001, t + at + dur);
        c.connect(n, f);
        c.connect(f, g);
        c.connect(g, out);
        c.start_at(n, t + at);
        c.stop_at(n, t + at + dur + 0.02);
        for x in [n, f, g] {
            c.release(x);
        }
    };
    let tone = |c: &mut AudioCtx, f0: f64, f1: f64, dur: f64, gain: f64, at: f64, ty: &str| {
        let o = c.create_oscillator();
        c.set_type(o, ty);
        c.set_value_at_time(o.frequency(), f0, t + at);
        c.exponential_ramp_to_value_at_time(o.frequency(), f1, t + at + dur);
        let g: Node = c.create_gain();
        c.set_value_at_time(g.gain(), gain * vol, t + at);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.001, t + at + dur);
        c.connect(o, g);
        c.connect(g, out);
        c.start_at(o, t + at);
        c.stop_at(o, t + at + dur + 0.02);
        c.release(o);
        c.release(g);
    };
    let k = e.kind.as_str();
    if e.locked {
        tone(c, 220.0, 200.0, 0.08, 0.4, 0.0, "square");
        return;
    }
    if k == "wt" || k == "hatch" {
        // the dogs knocked off one by one (steel on steel), then the heavy leaf; shut: the slam and the dogs
        if e.open {
            for i in 0..4 {
                let i = i as f64;
                tone(c, 900.0 + i * 37.0, 600.0, 0.09, 0.35, i * 0.2, "square");
                noise(c, 0.06, 3000.0, 1500.0, 3.0, 0.6, i * 0.2, "bandpass");
            }
            noise(c, 0.9, 300.0, 120.0, 2.0, 0.5, 0.85, "bandpass");
        } else if e.shut {
            noise(c, 0.25, 180.0, 60.0, 1.5, 1.2, 0.0, "bandpass");
            tone(c, 110.0, 70.0, 0.4, 0.6, 0.0, "sine");
            for i in 0..4 {
                let i = i as f64;
                tone(c, 860.0 + i * 41.0, 580.0, 0.09, 0.3, 0.35 + i * 0.18, "square");
            }
        }
        return;
    }
    if k == "garage" {
        noise(c, 1.4, 900.0, 400.0, 1.5, 0.35, 0.0, "bandpass");
        tone(c, 140.0, 90.0, 0.3, 0.3, if e.open { 1.35 } else { 0.0 }, "triangle");
        return;
    }
    if k == "barn" || k == "gate" {
        noise(c, 1.0, 500.0, 260.0, 4.0, 0.45, 0.0, "bandpass");
        tone(c, 320.0, 240.0, 0.8, 0.12, 0.1, "sawtooth");
        return;
    }
    // a house door: the latch, the hinge creak; shut: the thump and the latch
    if e.open {
        tone(c, 1800.0, 1200.0, 0.04, 0.4, 0.0, "square");
        tone(c, 520.0, 700.0, 0.5, 0.06, 0.05, "sawtooth");
        noise(c, 0.4, 1400.0, 900.0, 6.0, 0.15, 0.05, "bandpass");
    } else {
        tone(c, 1700.0, 1100.0, 0.04, 0.4, 0.6, "square");
        noise(c, 0.12, 260.0, 100.0, 1.5, 0.8, 0.55, "bandpass");
    }
}

/// Run one step of the golden script (tools/golden/audio/doorsound.mjs): `door` with `[e, cam]`.
pub fn script_step(sfx: &mut Sfx, f: &str, a: &[Value]) {
    match f {
        "door" => {
            let e = &a[0];
            let ev = DoorEvent {
                kind: e["kind"].as_str().unwrap().to_string(),
                cx: num_or(e, "cx", f64::NAN),
                cz: num_or(e, "cz", f64::NAN),
                open: truthy(e, "open"),
                shut: truthy(e, "shut"),
                locked: truthy(e, "locked"),
            };
            let cam = a.get(1).filter(|v| !v.is_null()).map(|v| (num_or(v, "x", f64::NAN), num_or(v, "z", f64::NAN)));
            door_sound(sfx, &ev, cam);
        }
        _ => panic!("doorsound step {f}"),
    }
}
