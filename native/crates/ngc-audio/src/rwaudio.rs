//! `game/js/units/runaway/rwaudio.js` (`class RwAudio`): the RUNAWAY ground forces, heard, on the game's bus. Shared
//! continuous voices whose levels sum the nearby units ([`RwAudio::loops`]): the striders' servo whine, the hover tanks'
//! fan roar, blade-pass tone and whistle, the coilgun's charge whine, the MBTs' turbine (M1A2) or diesel (T-90M) and
//! their track clatter; one-shots ([`RwAudio::event`]): footfalls, every weapon's report, blasts, impacts, hits,
//! falls, the machine speech's chirps. Golden: tools/golden/audio/rwaudio.mjs.
//!
//! **What the program fills each frame**, as groundwar.js `sound(dt, evs)` (lines 201-223) does, from
//! `ngc_war::runaway::sandbox::Sandbox` (`SbUnit`) and its events (`SbEvent`):
//! - once, when `Sfx` has its context: `RwAudio::new(ctx, sfx.master)`, then `ctx.set_value(rwa.out.gain(), 0.7)`;
//! - every frame: [`RwAudio::listener`]`(ear)` (the camera's position);
//! - every frame, each event of the war's update with an `x`, a `step` only within 45 m (horizontal) of the ear:
//!   [`RwAudio::event`] with an [`RwEvent`] from the `SbEvent` (`e`, `x` `y` `z`, `v`, `stumble`, `ammo`, `big`,
//!   `unit`, `pen`, `kind`: [`RwEvent::from_fields`]);
//! - every 0.1 s: [`RwAudio::loops`] with an [`RwUnit`] per living unit that is not a marine and within 320 m
//!   (horizontal) of the ear: `kind`, `x` `y` `z`, `m1a2 = mbt_type == Some("m1a2")`, `servo` (a strider's
//!   `Strider::servo`, 0.3 for a `lite` one, else 0), `fan` (a hover tank's `HoverTank::fan` averaged over its four, else
//!   0), `speed` (an MBT's `drive.speed`, else `hypot(vx, vz)`), `engine` (an MBT's `drive.engine`, else 0), `charge` (a
//!   hover tank's `HoverTank::charge`, else 1);
//! - `loops(&[])` when the war stops calling (pause, title: groundwar's 300 ms timer) and on `GW.silence`.

use crate::script::num;
use crate::sfx::Sfx;
use crate::{AudioCtx, Buffer, Node, Param};
use ngc_core::jsmath as m;
use serde_json::Value;

/// A unit as `loops(units)` reads it (`{ kind, x, y, z, servo, fan, speed, engine, charge, type }`; a field the JS
/// leaves undefined is NaN here: the module reads both the same way).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RwUnit {
    pub kind: RwKind,
    /// `type === 'm1a2'` (an MBT's turbine; any other a diesel)
    pub m1a2: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub servo: f64,
    pub fan: f64,
    pub speed: f64,
    pub engine: f64,
    pub charge: f64,
}

/// `u.kind`: `'strider'`, `'hovertank'`, anything else (an MBT).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RwKind {
    Strider,
    Hovertank,
    Other,
}

/// An event as `event(e)` reads it. Numbers the JS may leave undefined are NaN (`v`, `stumble`, `big`, `z`; the
/// module reads NaN and undefined the same way there); `x` and `y` are `None` when undefined (`e.x !== undefined`,
/// `e.y ?? ear`); `pen` is `Some(false)` only for `pen: false`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RwEvent<'a> {
    pub e: &'a str,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub z: f64,
    pub v: f64,
    pub stumble: f64,
    pub ammo: &'a str,
    pub big: f64,
    pub unit: bool,
    pub pen: Option<bool>,
    pub kind: Option<&'a str>,
}

impl<'a> RwEvent<'a> {
    /// An event with only its kind and place.
    pub fn at(e: &'a str, x: f64, y: f64, z: f64) -> RwEvent<'a> {
        RwEvent {
            e,
            x: Some(x),
            y: Some(y),
            z,
            v: f64::NAN,
            stumble: f64::NAN,
            ammo: "",
            big: f64::NAN,
            unit: false,
            pen: None,
            kind: None,
        }
    }
    /// From a JS-shaped object (`{ e, x, y, z, ... }`): the golden's steps; strings `'NaN'` / `'Infinity'` are
    /// those numbers.
    pub fn from_fields(o: &'a Value) -> RwEvent<'a> {
        let n = |k: &str| o.get(k).map_or(f64::NAN, jsnum);
        let s = |k: &str| o.get(k).and_then(Value::as_str);
        RwEvent {
            e: s("e").unwrap_or(""),
            x: o.get("x").map(jsnum),
            y: o.get("y").map(jsnum),
            z: n("z"),
            v: n("v"),
            stumble: n("stumble"),
            ammo: s("ammo").unwrap_or(""),
            big: n("big"),
            unit: o.get("unit").and_then(Value::as_bool).unwrap_or(false),
            pen: o.get("pen").and_then(Value::as_bool),
            kind: s("kind"),
        }
    }
}

/// A golden step's number: `'NaN'` / `'Infinity'` (JSON cannot carry them) or a number.
fn jsnum(v: &Value) -> f64 {
    match v.as_str() {
        Some("NaN") => f64::NAN,
        Some("Infinity") => f64::INFINITY,
        _ => num(v),
    }
}

impl RwUnit {
    /// From a JS-shaped object (the golden's steps).
    pub fn from_fields(o: &Value) -> RwUnit {
        let n = |k: &str| o.get(k).map_or(f64::NAN, jsnum);
        RwUnit {
            kind: match o.get("kind").and_then(Value::as_str) {
                Some("strider") => RwKind::Strider,
                Some("hovertank") => RwKind::Hovertank,
                _ => RwKind::Other,
            },
            m1a2: o.get("type").and_then(Value::as_str) == Some("m1a2"),
            x: n("x"),
            y: n("y"),
            z: n("z"),
            servo: n("servo"),
            fan: n("fan"),
            speed: n("speed"),
            engine: n("engine"),
            charge: n("charge"),
        }
    }
}

struct Servo {
    o: Node,
    f: Node,
    g: Node,
}

/// `class RwAudio`
pub struct RwAudio {
    /// `this.out` (groundwar.js sets its gain to 0.7)
    pub out: Node,
    /// `this.L`: the ear
    pub l: [f64; 3],
    /// `this.noise`: its own 2 s of white noise
    pub noise: Buffer,
    sv: [Servo; 2],
    fan_roar_f: Node,
    fan_roar: Node,
    fan_tone: Node,
    fan_tone_g: Node,
    fan_wh_f: Node,
    fan_wh: Node,
    chg: Node,
    chg_g: Node,
    turb: Node,
    turb_f: Node,
    turb_g: Node,
    dsl: Node,
    clat: Node,
    clat_lfo: Node,
    clat_d: Node,
}

/// `fin(v)`
fn fin(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// `_noise(type, f, q)`: a looped noise source (started at a random offset) into a biquad; returns the filter.
fn noise_loop(c: &mut AudioCtx, noise: Buffer, ty: &str, f: f64, q: f64) -> Node {
    let s = c.create_buffer_source();
    c.set_buffer(s, Some(noise));
    c.set_loop(s, true);
    let fl = c.create_biquad_filter();
    c.set_type(fl, ty);
    c.set_value(fl.frequency(), f);
    // `if (q)`: 0, undefined and NaN are false
    if q != 0.0 && !q.is_nan() {
        c.set_value(fl.Q(), q);
    }
    c.connect(s, fl);
    let r = (c.random)();
    c.start_offset(s, 0.0, r * 1.5);
    c.release(s);
    fl
}

/// `_gain(v = 0)`: a gain into `out`.
fn gain_out(c: &mut AudioCtx, out: Node, v: f64) -> Node {
    let g = c.create_gain();
    c.set_value(g.gain(), v);
    c.connect(g, out);
    g
}

impl RwAudio {
    /// `new RwAudio(ctx, dest)`: `dest` `None` is the context's destination. Builds the noise buffer and the
    /// continuous voices (`loopsInit`).
    pub fn new(c: &mut AudioCtx, dest: Option<Node>) -> RwAudio {
        let out = c.create_gain();
        c.set_value(out.gain(), 0.9);
        let d = dest.unwrap_or(c.destination());
        c.connect(out, d);
        let n = c.sample_rate() * 2.0;
        let b = c.create_buffer(1, n as u32, c.sample_rate());
        for i in 0..n as usize {
            let r = (c.random)();
            c.channel_data_mut(b, 0)[i] = (r * 2.0 - 1.0) as f32;
        }
        // loopsInit(): the servo bank
        let sv = [0, 1].map(|i| {
            let o = c.create_oscillator();
            c.set_type(o, "sawtooth");
            c.set_value(o.frequency(), 900.0 + i as f64 * 7.0);
            let f = c.create_biquad_filter();
            c.set_type(f, "bandpass");
            c.set_value(f.Q(), 14.0);
            c.set_value(f.frequency(), 1800.0);
            let g = gain_out(c, out, 0.0);
            c.connect(o, f);
            c.connect(f, g);
            c.start(o);
            Servo { o, f, g }
        });
        // hover fans (one shared voice set, level = sum of nearby fans)
        let fan_roar_f = noise_loop(c, b, "bandpass", 220.0, 0.8);
        let fan_roar = gain_out(c, out, 0.0);
        c.connect(fan_roar_f, fan_roar);
        let fan_tone = c.create_oscillator();
        c.set_type(fan_tone, "triangle");
        let fan_tone_g = gain_out(c, out, 0.0);
        c.connect(fan_tone, fan_tone_g);
        c.start(fan_tone);
        let fan_wh_f = noise_loop(c, b, "bandpass", 3200.0, 6.0);
        let fan_wh = gain_out(c, out, 0.0);
        c.connect(fan_wh_f, fan_wh);
        // coilgun charge whine
        let chg = c.create_oscillator();
        c.set_type(chg, "sine");
        let chg_g = gain_out(c, out, 0.0);
        c.connect(chg, chg_g);
        c.start(chg);
        // MBT engines
        let turb = c.create_oscillator();
        c.set_type(turb, "sawtooth");
        let turb_f = c.create_biquad_filter();
        c.set_type(turb_f, "bandpass");
        c.set_value(turb_f.Q(), 6.0);
        let turb_g = gain_out(c, out, 0.0);
        c.connect(turb, turb_f);
        c.connect(turb_f, turb_g);
        c.start(turb);
        let dsl_f = noise_loop(c, b, "lowpass", 120.0, f64::NAN);
        let dsl = gain_out(c, out, 0.0);
        c.connect(dsl_f, dsl);
        let clat_f = noise_loop(c, b, "bandpass", 900.0, 2.0);
        let clat = gain_out(c, out, 0.0);
        c.connect(clat_f, clat);
        let clat_lfo = c.create_oscillator();
        c.set_value(clat_lfo.frequency(), 8.0);
        let clat_d = c.create_gain();
        c.set_value(clat_d.gain(), 0.0);
        c.connect(clat_lfo, clat_d);
        c.connect_param(clat_d, clat.gain());
        c.start(clat_lfo);
        RwAudio {
            out,
            l: [0.0; 3],
            noise: b,
            sv,
            fan_roar_f,
            fan_roar,
            fan_tone,
            fan_tone_g,
            fan_wh_f,
            fan_wh,
            chg,
            chg_g,
            turb,
            turb_f,
            turb_g,
            dsl,
            clat,
            clat_lfo,
            clat_d,
        }
    }

    /// `listener(x, y, z)`: the ear; a non-finite one keeps the last good one.
    pub fn listener(&mut self, x: f64, y: f64, z: f64) {
        if x.is_finite() && y.is_finite() && z.is_finite() {
            self.l = [x, y, z];
        }
    }

    /// `near(x, y, z, range)`: 1 at the ear, 0 at `range` and beyond (and for a non-finite place).
    pub fn near(&self, x: f64, y: f64, z: f64, range: f64) -> f64 {
        let d = m::hypot3(x - self.l[0], y - self.l[1], z - self.l[2]);
        if d.is_finite() { m::max(0.0, 1.0 - d / range) } else { 0.0 }
    }

    /// `loops(units)`: the continuous voices from the living units (every 0.1 s; `&[]` silences them).
    pub fn loops(&mut self, c: &mut AudioCtx, units: &[RwUnit]) {
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, p: Param, v: f64| {
            if v.is_finite() {
                c.set_target_at_time(p, v, t, 0.08);
            }
        };
        let (mut servo, mut fan, mut fan_rpm, mut charge) = (0.0, 0.0, 0.0, 0.0);
        let (mut turb, mut dsl, mut clat, mut clat_rate) = (0.0, 0.0, 0.0, 0.0);
        for u in units {
            match u.kind {
                RwKind::Strider => {
                    let k = self.near(u.x, u.y, u.z, 60.0);
                    servo += k * k * fin(u.servo);
                }
                RwKind::Hovertank => {
                    let (k, fnn, ch) = (self.near(u.x, u.y, u.z, 260.0), fin(u.fan), fin(u.charge));
                    fan += k * k * fnn;
                    fan_rpm = m::max(fan_rpm, fnn);
                    charge = m::max(charge, k * k * (if ch < 1.0 { ch } else { 0.0 }));
                }
                RwKind::Other => {
                    let (k, en, spd) = (self.near(u.x, u.y, u.z, 300.0), fin(u.engine), fin(u.speed).abs());
                    if u.m1a2 {
                        turb += k * k * (0.3 + 0.7 * en);
                    } else {
                        dsl += k * k * (0.3 + 0.7 * en);
                    }
                    clat += k * k * m::min(1.0, spd / 6.0);
                    clat_rate = m::max(clat_rate, spd);
                }
            }
        }
        servo = m::min(1.5, servo);
        for (i, s) in self.sv.iter().enumerate() {
            let i = i as f64;
            sp(c, s.o.frequency(), 700.0 + servo * 900.0 + i * 9.0);
            sp(c, s.f.frequency(), 1500.0 + servo * 1600.0);
            sp(c, s.g.gain(), m::min(0.05, servo * 0.03));
        }
        fan = m::min(2.0, fan);
        sp(c, self.fan_roar.gain(), 0.12 * fan);
        sp(c, self.fan_roar_f.frequency(), 150.0 + 140.0 * fan_rpm);
        sp(c, self.fan_tone.frequency(), 9.0 * (40.0 + 25.0 * fan_rpm));
        sp(c, self.fan_tone_g.gain(), 0.03 * fan);
        sp(c, self.fan_wh.gain(), 0.02 * fan);
        sp(c, self.fan_wh_f.frequency(), 2600.0 + 1400.0 * fan_rpm);
        sp(c, self.chg.frequency(), 300.0 + 2600.0 * charge);
        sp(c, self.chg_g.gain(), if charge > 0.05 { 0.012 * m::min(1.0, charge * 2.0) } else { 0.0 });
        sp(c, self.turb_g.gain(), 0.04 * m::min(1.5, turb));
        sp(c, self.turb.frequency(), 500.0 + 700.0 * m::min(1.0, turb));
        sp(c, self.turb_f.frequency(), 1800.0 + 1500.0 * m::min(1.0, turb));
        sp(c, self.dsl.gain(), 0.2 * m::min(1.5, dsl));
        sp(c, self.clat.gain(), 0.0);
        sp(c, self.clat_d.gain(), 0.08 * m::min(1.5, clat));
        sp(c, self.clat_lfo.frequency(), 4.0 + clat_rate * 2.2);
    }

    /// `burst(f0, f1, dur, vol, type = 'bandpass', q = 1, delay = 0)`: a noise one-shot through a swept filter.
    #[allow(clippy::too_many_arguments)]
    pub fn burst(&self, c: &mut AudioCtx, f0: f64, f1: f64, dur: f64, vol: f64, ty: &str, q: f64, delay: f64) {
        if !(f0 + f1 + dur + vol + q + delay).is_finite() {
            return;
        }
        let t = c.current_time() + delay;
        let s = c.create_buffer_source();
        c.set_buffer(s, Some(self.noise));
        let f = c.create_biquad_filter();
        c.set_type(f, ty);
        c.set_value(f.Q(), q);
        c.set_value_at_time(f.frequency(), f0, t);
        c.exponential_ramp_to_value_at_time(f.frequency(), m::max(30.0, f1), t + dur);
        let g = c.create_gain();
        c.set_value_at_time(g.gain(), vol, t);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.0008, t + dur);
        c.connect(s, f);
        c.connect(f, g);
        c.connect(g, self.out);
        let r = (c.random)();
        c.start_offset(s, t, r);
        c.stop_at(s, t + dur + 0.05);
        for n in [s, f, g] {
            c.release(n);
        }
    }

    /// `tone(f0, f1, dur, vol, type = 'sine', delay = 0)`: an oscillator one-shot, swept, with a 4 ms attack.
    #[allow(clippy::too_many_arguments)]
    pub fn tone(&self, c: &mut AudioCtx, f0: f64, f1: f64, dur: f64, vol: f64, ty: &str, delay: f64) {
        if !(f0 + f1 + dur + vol + delay).is_finite() {
            return;
        }
        let t = c.current_time() + delay;
        let (o, g) = (c.create_oscillator(), c.create_gain());
        c.set_type(o, ty);
        c.set_value_at_time(o.frequency(), f0, t);
        c.exponential_ramp_to_value_at_time(o.frequency(), m::max(20.0, f1), t + dur);
        c.set_value_at_time(g.gain(), 0.0001, t);
        c.linear_ramp_to_value_at_time(g.gain(), vol, t + 0.004);
        c.exponential_ramp_to_value_at_time(g.gain(), 0.0008, t + dur);
        c.connect(o, g);
        c.connect(g, self.out);
        c.start_at(o, t);
        c.stop_at(o, t + dur + 0.02);
        c.release(o);
        c.release(g);
    }

    /// `chirp(kind = 'ack', k = 1, delay = 0)`: machine speech, a phrase of FM chirps; `'lost'` breaks it up.
    pub fn chirp(&self, c: &mut AudioCtx, kind: Option<&str>, k: f64, delay: f64) {
        let kind = kind.unwrap_or("ack");
        let p: &[f64] = match kind {
            "ack" => &[1800.0, 2400.0, 1600.0],
            "contact" => &[2200.0, 2900.0, 2200.0, 3300.0],
            "bound" => &[1500.0, 1900.0],
            "lost" => &[2600.0, 1900.0, 1200.0, 700.0],
            "up" => &[900.0, 1400.0, 2100.0],
            "down" => &[1600.0, 900.0],
            _ => &[2000.0],
        };
        let lost = kind == "lost";
        for (i, &f) in p.iter().enumerate() {
            let d = delay + i as f64 * 0.055 + if lost { (c.random)() * 0.04 } else { 0.0 };
            self.tone(c, f, f * (if lost { 0.6 } else { 1.12 }), 0.045, 0.035 * k, "square", d);
            self.tone(c, f * 1.5, f * 1.4, 0.03, 0.012 * k, "sine", d + 0.01);
        }
    }

    /// `event(e)`: the one-shots (sandbox.js's events and `'chirp'`), scaled by the distance to the ear.
    pub fn event(&self, c: &mut AudioCtx, e: &RwEvent) {
        let k = match e.x {
            Some(x) => {
                let range = match e.e {
                    "step" => 45.0,
                    "shot" => 500.0,
                    "mainGun" => 900.0,
                    "blast" => 900.0,
                    "impact" => 120.0,
                    "hit" => 140.0,
                    "fall" => 80.0,
                    "thud" => 80.0,
                    "getup" => 60.0,
                    "chirp" => 70.0,
                    "pd" => 300.0,
                    "stumble" => 60.0,
                    _ => 300.0,
                };
                self.near(x, e.y.unwrap_or(self.l[1]), e.z, range)
            }
            None => 1.0,
        };
        // `if (!(k > 0.01)) return`: NaN returns too
        if k.is_nan() || k <= 0.01 {
            return;
        }
        let v = k * k;
        // `a || 1`: 0 and NaN (and undefined) are false
        let or1 = |a: f64| if a == 0.0 || a.is_nan() { 1.0 } else { a };
        match e.e {
            "step" => {
                let hv = m::min(2.0, or1(e.v));
                let p = 0.85 + (c.random)() * 0.3;
                self.burst(c, 260.0 * p, 70.0, 0.09 + 0.03 * hv, 0.16 * v * hv, "lowpass", 0.7, 0.0);
                self.burst(c, 4200.0 * p, 2600.0, 0.025, 0.05 * v * (0.6 + hv * 0.3), "bandpass", 4.0, 0.0);
                if e.stumble > 0.5 {
                    self.burst(c, 1200.0, 300.0, 0.12, 0.08 * v, "bandpass", 2.0, 0.0);
                }
            }
            "shot" => match e.ammo {
                "xm7" => {
                    self.burst(c, 2400.0, 400.0, 0.12, 0.35 * v, "bandpass", 0.8, 0.0);
                    self.burst(c, 180.0, 60.0, 0.15, 0.25 * v, "lowpass", 1.0, 0.0);
                }
                "needle" => {
                    self.burst(c, 6000.0, 3000.0, 0.04, 0.2 * v, "highpass", 1.0, 0.0);
                    self.tone(c, 5200.0, 1800.0, 0.05, 0.05 * v, "sine", 0.0);
                }
                "rifle" => self.burst(c, 2000.0, 500.0, 0.1, 0.3 * v, "bandpass", 0.8, 0.0),
                "mg" => {
                    self.burst(c, 1600.0, 300.0, 0.1, 0.32 * v, "bandpass", 0.7, 0.0);
                    self.burst(c, 140.0, 50.0, 0.12, 0.2 * v, "lowpass", 1.0, 0.0);
                }
                "law" => {
                    self.burst(c, 900.0, 120.0, 0.7, 0.4 * v, "bandpass", 0.6, 0.0);
                    self.burst(c, 3000.0, 600.0, 0.4, 0.15 * v, "highpass", 0.5, 0.0);
                }
                "tankgun" | "mbt120" | "mbt125" => {
                    self.burst(c, 600.0, 40.0, 1.2, 0.8 * v, "lowpass", 0.5, 0.0);
                    self.burst(c, 2500.0, 300.0, 0.3, 0.3 * v, "bandpass", 0.5, 0.0);
                }
                "coil120" => {
                    self.burst(c, 9000.0, 1200.0, 0.08, 0.6 * v, "highpass", 0.6, 0.0);
                    self.tone(c, 3600.0, 140.0, 0.35, 0.18 * v, "sawtooth", 0.0);
                    self.burst(c, 120.0, 30.0, 0.6, 0.6 * v, "lowpass", 0.8, 0.0);
                    self.tone(c, 55.0, 30.0, 0.4, 0.25 * v, "sine", 0.0);
                }
                _ => {}
            },
            "blast" => {
                self.burst(c, 1400.0 * or1(e.big), 50.0, 1.4, 0.75 * v, "lowpass", 0.6, 0.0);
                self.burst(c, 3000.0, 400.0, 0.25, 0.2 * v, "bandpass", 0.6, 0.0);
            }
            "impact" => {
                self.burst(c, if e.unit { 3500.0 } else { 1800.0 }, 600.0, 0.06, 0.08 * v, "bandpass", 2.0, 0.0)
            }
            "hit" => {
                // a ricochet ping off ceramic / a crunch
                if e.pen == Some(false) {
                    let f0 = 2600.0 + (c.random)() * 900.0;
                    self.tone(c, f0, 1800.0, 0.08, 0.06 * v, "triangle", 0.0);
                } else {
                    self.burst(c, 2800.0, 700.0, 0.09, 0.14 * v, "bandpass", 3.0, 0.0);
                }
            }
            "fall" => {
                self.chirp(c, Some("down"), k, 0.0);
                self.burst(c, 700.0, 150.0, 0.3, 0.1 * v, "bandpass", 1.5, 0.0);
            }
            "thud" => {
                self.burst(c, 200.0, 40.0, 0.35, 0.4 * v, "lowpass", 0.7, 0.0);
                self.burst(c, 2200.0, 900.0, 0.15, 0.08 * v, "bandpass", 3.0, 0.02);
            }
            "getup" => {
                self.chirp(c, Some("up"), k, 0.0);
                self.tone(c, 400.0, 1600.0, 0.7, 0.03 * v, "sawtooth", 0.0);
            }
            "stumble" => self.burst(c, 1800.0, 600.0, 0.12, 0.06 * v, "bandpass", 3.0, 0.0),
            "chirp" => self.chirp(c, e.kind, k, 0.0),
            "pd" => {
                self.burst(c, 5000.0, 2000.0, 0.18, 0.25 * v, "bandpass", 1.5, 0.0);
                self.tone(c, 4000.0, 3500.0, 0.15, 0.04 * v, "square", 0.0);
            }
            _ => {}
        }
    }
}

/// The golden script's driver (tools/golden/audio/rwaudio.mjs): `make` is groundwar.js's `new RwAudio(sfx.ctx,
/// sfx.master); rwa.out.gain.value = 0.7`.
#[derive(Default)]
pub struct RwScript {
    r: Option<RwAudio>,
}
impl RwScript {
    pub fn new() -> RwScript {
        RwScript::default()
    }
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        let master = sfx.master;
        let c = sfx.ctx.as_mut().unwrap();
        match f {
            "make" => {
                let r = RwAudio::new(c, master);
                c.set_value(r.out.gain(), 0.7);
                self.r = Some(r);
            }
            "listener" => self.r.as_mut().unwrap().listener(jsnum(&a[0]), jsnum(&a[1]), jsnum(&a[2])),
            "loops" => {
                let us: Vec<RwUnit> = a[0].as_array().unwrap().iter().map(RwUnit::from_fields).collect();
                self.r.as_mut().unwrap().loops(c, &us)
            }
            "event" => self.r.as_ref().unwrap().event(c, &RwEvent::from_fields(&a[0])),
            _ => panic!("rwaudio step {f}"),
        }
    }
}
