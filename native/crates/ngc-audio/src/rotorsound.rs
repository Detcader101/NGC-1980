//! `game/js/units/air/rotary/rotorsound.js`: the AI rotorcraft's voices (CH-46, MV-22, WASP), a small pool per type;
//! every frame the nearest aircraft of each type get the voices, with distance falloff and Doppler on the tonal parts.
//! Golden: tools/golden/audio/rotorsound.mjs.

use crate::script::{num_or, opt};
use crate::sfx::{Sfx, Timer};
use crate::{AudioCtx, Node, Param};
use ngc_core::jsmath as m;
use serde_json::Value;

/// `VOICES`, in the JS object's key order.
const VOICES: [(&str, usize); 3] = [("ch46", 2), ("mv22", 2), ("wasp", 3)];
const C_SOUND: f64 = 340.0;

/// One aircraft in `update(list, ...)`: `{ kind, x, y, z, vx, vy, vz, nr, load, nac, chirp }` (`None` = undefined).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rotorcraft {
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: Option<f64>,
    pub vy: Option<f64>,
    pub vz: Option<f64>,
    pub nr: Option<f64>,
    pub load: Option<f64>,
    pub nac: Option<f64>,
    pub chirp: bool,
}

/// The listener (`ear`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ear {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

fn or0(v: Option<f64>) -> f64 {
    match v {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => 0.0,
    }
}

struct Slap {
    o: Node,
    d: Node,
    sg: Node,
    n_fl: Node,
    td: Node,
}

enum Gen {
    Rotor {
        slaps: Vec<Slap>,
        wh: Node,
        wh_f: Node,
        wh_g: Node,
        hi: Node,
        hi_g: Node,
        hs_g: Node,
        prop: Node,
        pr_g: Node,
    },
    Wasp {
        f1: Node,
        f2: Node,
        f_f: Node,
        f_g: Node,
        form_fl: Node,
        fo_g: Node,
        sub: Node,
        su_g: Node,
        br_g: Node,
        br_d: Node,
    },
}

struct Voice {
    g: Node,
    kind: &'static str,
    voice_gen: Gen,
    chirp_t: Option<f64>,
}

/// `createRotorSound(sfx)`.
#[derive(Default)]
pub struct RotorSound {
    voices: Option<Vec<Vec<Voice>>>,
}

fn noise(sfx: &Sfx, c: &mut AudioCtx, ty: &str, f: f64, q: f64) -> Node {
    let s = c.create_buffer_source();
    c.set_buffer(s, sfx.noise);
    c.set_loop(s, true);
    let fl = c.create_biquad_filter();
    c.set_type(fl, ty);
    c.set_value(fl.frequency(), f);
    if q != 0.0 {
        c.set_value(fl.Q(), q);
    }
    c.connect(s, fl);
    let r = (c.random)();
    c.start_offset(s, 0.0, r * 1.5);
    c.release(s);
    fl
}

fn pulse_wave(c: &mut AudioCtx, sharp: f64) -> crate::Wave {
    let n = 24;
    let mut re = vec![0.0f32; n];
    let im = vec![0.0f32; n];
    for (k, r) in re.iter_mut().enumerate().skip(1) {
        *r = (m::exp(-(k as f64) * sharp) * if k % 2 != 0 { 1.0 } else { 0.85 }) as f32;
    }
    c.create_periodic_wave(&re, &im, None)
}

fn voice(sfx: &Sfx, c: &mut AudioCtx, kind: &'static str, out: Node) -> Voice {
    let g = c.create_gain();
    c.set_value(g.gain(), 0.0);
    c.connect(g, out);
    let mv22 = kind == "mv22";
    let voice_gen = if kind == "ch46" || mv22 {
        let pw = pulse_wave(c, if mv22 { 0.2 } else { 0.13 });
        let mut slaps = Vec::new();
        let thump = noise(sfx, c, "lowpass", if mv22 { 70.0 } else { 95.0 }, 0.0);
        let th_g = c.create_gain();
        c.set_value(th_g.gain(), 0.0);
        c.connect(thump, th_g);
        c.connect(th_g, g);
        for _ in 0..2 {
            // two rotors: a noise band gated by the blade-passage pulse
            let n_fl = noise(sfx, c, "bandpass", if mv22 { 140.0 } else { 240.0 }, if mv22 { 0.9 } else { 1.1 });
            let sg = c.create_gain();
            c.set_value(sg.gain(), 0.0);
            let o = c.create_oscillator();
            c.set_periodic_wave(o, pw);
            let d = c.create_gain();
            c.set_value(d.gain(), 0.0);
            c.connect(o, d);
            c.connect_param(d, sg.gain());
            c.connect(n_fl, sg);
            c.connect(sg, g);
            c.start(o);
            let td = c.create_gain();
            c.set_value(td.gain(), 0.0);
            c.connect(o, td);
            c.connect_param(td, th_g.gain());
            slaps.push(Slap { o, d, sg, n_fl, td });
        }
        let wh = c.create_oscillator();
        c.set_type(wh, "sawtooth");
        let wh_f = c.create_biquad_filter();
        c.set_type(wh_f, "bandpass");
        c.set_value(wh_f.Q(), 8.0);
        let wh_g = c.create_gain();
        c.set_value(wh_g.gain(), 0.0);
        c.connect(wh, wh_f);
        c.connect(wh_f, wh_g);
        c.connect(wh_g, g);
        c.start(wh);
        // the high whine: CH-46 transmissions (a singing ~3 kHz), MV-22 AE1107 turbines (+ a hiss of hot exhaust)
        let hi = c.create_oscillator();
        c.set_type(hi, "sine");
        let hi_g = c.create_gain();
        c.set_value(hi_g.gain(), 0.0);
        c.connect(hi, hi_g);
        c.connect(hi_g, g);
        c.start(hi);
        let hiss = noise(sfx, c, "highpass", if mv22 { 2200.0 } else { 3500.0 }, 0.0);
        let hs_g = c.create_gain();
        c.set_value(hs_g.gain(), 0.0);
        c.connect(hiss, hs_g);
        c.connect(hs_g, g);
        let prop = c.create_oscillator();
        c.set_type(prop, "sawtooth");
        let pr_f = c.create_biquad_filter();
        c.set_type(pr_f, "lowpass");
        c.set_value(pr_f.frequency(), 260.0);
        let pr_g = c.create_gain();
        c.set_value(pr_g.gain(), 0.0);
        c.connect(prop, pr_f);
        c.connect(pr_f, pr_g);
        c.connect(pr_g, g);
        c.start(prop);
        Gen::Rotor { slaps, wh, wh_f, wh_g, hi, hi_g, hs_g, prop, pr_g }
    } else {
        // WASP
        let f1 = c.create_oscillator();
        let f2 = c.create_oscillator();
        c.set_type(f1, "triangle");
        c.set_type(f2, "sawtooth");
        let f_f = c.create_biquad_filter();
        c.set_type(f_f, "bandpass");
        c.set_value(f_f.Q(), 6.0);
        let f_g = c.create_gain();
        c.set_value(f_g.gain(), 0.0);
        c.connect(f1, f_f);
        c.connect(f2, f_f);
        c.connect(f_f, f_g);
        c.connect(f_g, g);
        c.start(f1);
        c.start(f2);
        let form_fl = noise(sfx, c, "bandpass", 900.0, 12.0);
        let fo_g = c.create_gain();
        c.set_value(fo_g.gain(), 0.0);
        c.connect(form_fl, fo_g);
        c.connect(fo_g, g); // the wavering formant
        let sub = c.create_oscillator();
        c.set_type(sub, "sine");
        let su_g = c.create_gain();
        c.set_value(su_g.gain(), 0.0);
        c.connect(sub, su_g);
        c.connect(su_g, g);
        c.start(sub);
        let br = noise(sfx, c, "highpass", 4200.0, 0.0);
        let br_g = c.create_gain();
        c.set_value(br_g.gain(), 0.0);
        c.connect(br, br_g);
        c.connect(br_g, g);
        let br_l = c.create_oscillator();
        let r = (c.random)();
        c.set_value(br_l.frequency(), 0.11 + r * 0.05);
        let br_d = c.create_gain();
        c.set_value(br_d.gain(), 0.0);
        c.connect(br_l, br_d);
        c.connect_param(br_d, br_g.gain());
        c.start(br_l); // breathing
        let wan = c.create_oscillator();
        let r = (c.random)();
        c.set_value(wan.frequency(), 0.07 + r * 0.04);
        let wan_g = c.create_gain();
        c.set_value(wan_g.gain(), 9.0);
        c.connect(wan, wan_g);
        c.connect_param(wan_g, f1.frequency());
        c.connect_param(wan_g, f2.frequency());
        c.start(wan); // pitch wander
        let lfo = c.create_oscillator();
        let r = (c.random)();
        c.set_value(lfo.frequency(), 0.23 + r * 0.1);
        let lfo_g = c.create_gain();
        c.set_value(lfo_g.gain(), 260.0);
        c.connect(lfo, lfo_g);
        c.connect_param(lfo_g, form_fl.frequency());
        c.start(lfo);
        Gen::Wasp { f1, f2, f_f, f_g, form_fl, fo_g, sub, su_g, br_g, br_d }
    };
    Voice { g, kind, voice_gen, chirp_t: None }
}

impl RotorSound {
    pub fn new() -> RotorSound {
        RotorSound { voices: None }
    }

    fn build(&mut self, sfx: &mut Sfx) {
        let master = sfx.master.unwrap();
        let mut c = sfx.ctx.take().unwrap();
        let out = c.create_gain();
        c.set_value(out.gain(), 0.9);
        c.connect(out, master);
        let voices = VOICES.iter().map(|&(kind, n)| (0..n).map(|_| voice(sfx, &mut c, kind, out)).collect()).collect();
        sfx.ctx = Some(c);
        self.voices = Some(voices);
    }

    /// `V.set(p, k, dop, t)`
    fn set(v: &mut Voice, sfx: &mut Sfx, p: &Rotorcraft, k: f64, dop: f64, t: f64) {
        let mut timer = None;
        {
            let c = sfx.ctx.as_mut().unwrap();
            match &v.voice_gen {
                Gen::Rotor { slaps, wh, wh_f, wh_g, hi, hi_g, hs_g, prop, pr_g } => {
                    let sp = |c: &mut AudioCtx, a: Param, x: f64| c.set_target_at_time(a, x, t, 0.08);
                    let mv22 = v.kind == "mv22";
                    let nr = m::max(0.0, p.nr.unwrap_or(1.0));
                    let ld = m::min(2.0, m::max(0.0, p.load.unwrap_or(1.0)));
                    let gs = m::hypot2(or0(p.vx), or0(p.vz));
                    // blade-vortex interaction
                    let bvi =
                        m::min(1.0, m::max(0.0, -or0(p.vy) / 2.5)) * m::max(0.0, 1.0 - (gs - 18.0).abs() / 16.0) * nr;
                    // the Osprey hover's chesty throb
                    let throb =
                        if mv22 { 0.8 * m::max(0.0, m::min(1.0, (p.nac.unwrap_or(1.57) - 1.0) / 0.5)) } else { 0.0 };
                    let bpf = (if mv22 { 3.0 * 412.0 } else { 3.0 * 264.0 }) / 60.0 * nr * dop;
                    for (i, s) in slaps.iter().enumerate() {
                        sp(c, s.o.frequency(), m::max(0.5, bpf * (1.0 + i as f64 * 0.012)));
                        let a = nr * nr * (0.09 + 0.12 * ld);
                        sp(c, s.d.gain(), a * (1.0 + 0.8 * bvi));
                        sp(c, s.td.gain(), nr * 0.16 * (0.6 + 0.5 * ld) * (1.0 + throb));
                        sp(c, s.sg.gain(), a * (0.25 + 0.5 * bvi));
                        sp(
                            c,
                            s.n_fl.frequency(),
                            (if mv22 { 120.0 } else { 200.0 }) + 120.0 * m::min(1.0, ld) + 500.0 * bvi,
                        );
                    }
                    sp(c, wh.frequency(), (if mv22 { 260.0 } else { 210.0 }) * (0.4 + 0.6 * nr) * dop);
                    sp(c, wh_f.frequency(), 2600.0 * (0.5 + 0.5 * nr) * dop);
                    sp(c, wh_g.gain(), 0.03 * nr);
                    sp(c, hi.frequency(), (if mv22 { 2250.0 } else { 3050.0 }) * nr * dop);
                    sp(c, hi_g.gain(), (if mv22 { 0.008 } else { 0.014 }) * nr);
                    sp(c, hs_g.gain(), (if mv22 { 0.035 } else { 0.012 }) * nr * (0.6 + 0.4 * m::min(1.0, ld)));
                    // the Osprey's propeller drone as the nacelles come down
                    let am = if mv22 { 1.0 - m::min(1.0, p.nac.unwrap_or(1.57) / 1.2) } else { 0.0 };
                    sp(c, prop.frequency(), bpf * 2.0);
                    sp(c, pr_g.gain(), 0.12 * am * nr);
                    sp(c, v.g.gain(), k);
                }
                Gen::Wasp { f1, f2, f_f, f_g, form_fl, fo_g, sub, su_g, br_g, br_d } => {
                    let sp = |c: &mut AudioCtx, a: Param, x: f64| c.set_target_at_time(a, x, t, 0.06);
                    let nr = m::max(0.0, p.nr.unwrap_or(0.6));
                    let f = (380.0 + 300.0 * nr) * dop;
                    sp(c, f1.frequency(), f);
                    sp(c, f2.frequency(), f * 1.061);
                    sp(c, f_f.frequency(), f * 1.5);
                    sp(c, f_g.gain(), 0.05 * nr);
                    sp(c, form_fl.frequency(), 700.0 + 500.0 * nr);
                    sp(c, fo_g.gain(), 0.05 * nr);
                    sp(c, sub.frequency(), 48.0 + 20.0 * nr);
                    sp(c, su_g.gain(), 0.08 * nr);
                    sp(c, br_g.gain(), 0.012 * nr);
                    sp(c, br_d.gain(), 0.012 * nr);
                    sp(c, v.g.gain(), k);
                    if p.chirp && t - v.chirp_t.unwrap_or(0.0) > 2.0 {
                        timer = Some(k);
                    }
                }
            }
        }
        if let Some(k) = timer {
            v.chirp_t = Some(t);
            sfx.blip(2400.0 * dop, 3800.0 * dop, 0.12, "sine", 0.05 * k);
            sfx.set_timeout(Timer::Blip(3800.0 * dop, 2900.0 * dop, 0.1, "sine", 0.04 * k), 130.0);
        }
    }

    /// `R.update(list, ear, dt, range = 650)`
    pub fn update(&mut self, sfx: &mut Sfx, list: &[Rotorcraft], ear: Ear, _dt: f64, range: f64) {
        match &sfx.ctx {
            Some(c) if sfx.noise.is_some() && c.state() == "running" => {}
            _ => return,
        }
        if self.voices.is_none() {
            self.build(sfx);
        }
        let t = sfx.ctx.as_ref().unwrap().current_time();
        let voices = self.voices.as_mut().unwrap();
        for (ki, &(kind, _)) in VOICES.iter().enumerate() {
            let pool = &mut voices[ki];
            let mut near: Vec<(&Rotorcraft, f64)> = Vec::new();
            for p in list {
                if p.kind == kind {
                    let d = m::hypot3(p.x - ear.x, p.y - ear.y, p.z - ear.z);
                    if d < range {
                        near.push((p, d));
                    }
                }
            }
            near.sort_by(|a, b| (a.1 - b.1).partial_cmp(&0.0).unwrap());
            for (i, v) in pool.iter_mut().enumerate() {
                let Some(&(p, d)) = near.get(i) else {
                    let c = sfx.ctx.as_mut().unwrap();
                    c.set_target_at_time(v.g.gain(), 0.0, t, 0.15);
                    continue;
                };
                let k = m::pow(1.0 - d / range, 2.0) * if kind == "wasp" { 0.8 } else { 1.0 };
                // Doppler: the closing speed along the line of sight
                let dd = if d != 0.0 && !d.is_nan() { d } else { 1.0 };
                let (ux, uy, uz) = ((ear.x - p.x) / dd, (ear.y - p.y) / dd, (ear.z - p.z) / dd);
                let vr = or0(p.vx) * ux + or0(p.vy) * uy + or0(p.vz) * uz;
                RotorSound::set(v, sfx, p, k, C_SOUND / m::max(150.0, C_SOUND - vr), t);
            }
        }
    }

    /// Run one step of a golden script (tools/golden/audio/rotorsound.mjs): `update(list, ear, dt[, range])`.
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        assert_eq!(f, "update", "rotorsound step {f}");
        let list: Vec<Rotorcraft> = a[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Rotorcraft {
                kind: p["kind"].as_str().unwrap().to_string(),
                x: num_or(p, "x", 0.0),
                y: num_or(p, "y", 0.0),
                z: num_or(p, "z", 0.0),
                vx: opt(p, "vx"),
                vy: opt(p, "vy"),
                vz: opt(p, "vz"),
                nr: opt(p, "nr"),
                load: opt(p, "load"),
                nac: opt(p, "nac"),
                chirp: p.get("chirp").and_then(Value::as_bool).unwrap_or(false),
            })
            .collect();
        let ear = Ear { x: num_or(&a[1], "x", 0.0), y: num_or(&a[1], "y", 0.0), z: num_or(&a[1], "z", 0.0) };
        let range = a.get(3).and_then(Value::as_f64).unwrap_or(650.0);
        self.update(sfx, &list, ear, a[2].as_f64().unwrap(), range);
    }
}
