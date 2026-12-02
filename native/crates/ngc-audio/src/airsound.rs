//! `game/js/units/air/airsound.js`: the AI aircraft, heard: the TF30 roar of the Tomcats (and the thinner SHRIKE), three
//! voices for the nearest jets; the REAPER's turboprop; the SHAHED swarm's moped drone (one voice for all of them).
//! Distance falls off like the war's other sounds; world speeds (sound at 170 m/s). Golden:
//! tools/golden/audio/airsound.mjs.

use crate::rotorsound::Ear;
use crate::script::{num_or, opt, truthy};
use crate::sfx::Sfx;
use crate::{AudioCtx, Node, Param};
use ngc_core::jsmath as m;
use serde_json::Value;

const C_SND: f64 = 170.0;

/// A position or a velocity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// An engine of a unit's sim (`{ n, ab }`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eng {
    pub n: f64,
    pub ab: Option<f64>,
}

/// One of the war's air units as `update(units, ...)` reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AirUnit {
    pub kind: String,
    pub dead: bool,
    pub dying: bool,
    /// `u.p` (None: no position yet)
    pub p: Option<V3>,
    pub v: V3,
    /// `u.sim.eng` (None: no sim)
    pub eng: Option<Vec<Eng>>,
}

struct Jet {
    roar_f: Node,
    roar: Node,
    ab_f: Node,
    ab: Node,
    wh: Node,
    wh_f: Node,
    wh_g: Node,
}

struct Nodes {
    jets: Vec<Jet>,
    prop_o: Node,
    prop_o2: Node,
    prop_g: Node,
    prop_wh: Node,
    moped_o: Node,
    moped_o2: Node,
    moped_f: Node,
    moped_g: Node,
}

/// `createAirSound(sfx)`
#[derive(Default)]
pub struct AirSound {
    n: Option<Nodes>,
}

fn lv(ear: Ear, p: V3, range: f64) -> (f64, f64) {
    let d = m::hypot3(p.x - ear.x, p.y - ear.y, p.z - ear.z);
    (d, m::pow(m::max(0.0, 1.0 - d / range), 2.0))
}
fn doppler(ear: Ear, p: V3, v: V3, d: f64) -> f64 {
    if d < 1.0 {
        return 1.0;
    }
    let vr = ((p.x - ear.x) * v.x + (p.y - ear.y) * v.y + (p.z - ear.z) * v.z) / d;
    m::min(1.8, m::max(0.55, C_SND / (C_SND + vr)))
}

impl AirSound {
    pub fn new() -> AirSound {
        AirSound { n: None }
    }

    /// `init()`: builds the voices once; false while there is no context.
    fn init(&mut self, sfx: &mut Sfx) -> bool {
        if self.n.is_some() {
            return true;
        }
        if sfx.ctx.is_none() || sfx.noise.is_none() {
            return false;
        }
        let (noise_buf, master) = (sfx.noise, sfx.master.unwrap());
        let c = sfx.ctx.as_mut().unwrap();
        let out = c.create_gain();
        c.set_value(out.gain(), 0.9);
        c.connect(out, master);
        let noise = |c: &mut AudioCtx| {
            let s = c.create_buffer_source();
            c.set_buffer(s, noise_buf);
            c.set_loop(s, true);
            let r = (c.random)();
            c.start_offset(s, 0.0, r * 1.5);
            c.release(s);
            s
        };
        let mut jets = Vec::new();
        for _ in 0..3 {
            let n1 = noise(c);
            let n2 = noise(c);
            let roar_f = c.create_biquad_filter();
            c.set_type(roar_f, "bandpass");
            c.set_value(roar_f.Q(), 0.8);
            let roar = c.create_gain();
            c.set_value(roar.gain(), 0.0);
            c.connect(n1, roar_f);
            c.connect(roar_f, roar);
            c.connect(roar, out);
            let ab_f = c.create_biquad_filter();
            c.set_type(ab_f, "lowpass");
            c.set_value(ab_f.frequency(), 140.0);
            let ab = c.create_gain();
            c.set_value(ab.gain(), 0.0);
            // afterburner crackle: the low rumble amplitude-modulated by a slow random-ish LFO pair
            let crk = c.create_gain();
            c.set_value(crk.gain(), 0.6);
            let l1 = c.create_oscillator();
            let l1g = c.create_gain();
            c.set_value(l1.frequency(), 13.0);
            c.set_value(l1g.gain(), 0.4);
            c.connect(l1, l1g);
            c.connect_param(l1g, crk.gain());
            c.start(l1);
            c.connect(n2, ab_f);
            c.connect(ab_f, crk);
            c.connect(crk, ab);
            c.connect(ab, out);
            let wh = c.create_oscillator();
            c.set_type(wh, "sawtooth");
            let wh_f = c.create_biquad_filter();
            c.set_type(wh_f, "bandpass");
            c.set_value(wh_f.Q(), 6.0);
            let wh_g = c.create_gain();
            c.set_value(wh_g.gain(), 0.0);
            c.connect(wh, wh_f);
            c.connect(wh_f, wh_g);
            c.connect(wh_g, out);
            c.start(wh);
            jets.push(Jet { roar_f, roar, ab_f, ab, wh, wh_f, wh_g });
        }
        // turboprop
        let prop_o = c.create_oscillator();
        c.set_type(prop_o, "sawtooth");
        let prop_o2 = c.create_oscillator();
        c.set_type(prop_o2, "square");
        let prop_f = c.create_biquad_filter();
        c.set_type(prop_f, "lowpass");
        c.set_value(prop_f.frequency(), 900.0);
        let prop_g = c.create_gain();
        c.set_value(prop_g.gain(), 0.0);
        let o2g = c.create_gain();
        c.set_value(o2g.gain(), 0.35);
        c.connect(prop_o, prop_f);
        c.connect(prop_o2, o2g);
        c.connect(o2g, prop_f);
        let prop_wh = c.create_oscillator();
        c.set_type(prop_wh, "triangle");
        let whg = c.create_gain();
        c.set_value(whg.gain(), 0.08);
        c.connect(prop_wh, whg);
        c.connect(whg, prop_f);
        let pn = noise(c);
        let pnf = c.create_biquad_filter();
        c.set_type(pnf, "bandpass");
        c.set_value(pnf.frequency(), 500.0);
        c.set_value(pnf.Q(), 0.6);
        let png = c.create_gain();
        c.set_value(png.gain(), 0.25);
        c.connect(pn, pnf);
        c.connect(pnf, png);
        c.connect(png, prop_f);
        c.connect(prop_f, prop_g);
        c.connect(prop_g, out);
        c.start(prop_o);
        c.start(prop_o2);
        c.start(prop_wh);
        // moped drone
        let moped_o = c.create_oscillator();
        c.set_type(moped_o, "sawtooth");
        let moped_o2 = c.create_oscillator();
        c.set_type(moped_o2, "sawtooth");
        let am = c.create_gain();
        c.set_value(am.gain(), 0.7);
        let lfo = c.create_oscillator();
        let lg = c.create_gain();
        c.set_type(lfo, "square");
        c.set_value(lfo.frequency(), 23.0);
        c.set_value(lg.gain(), 0.3);
        c.connect(lfo, lg);
        c.connect_param(lg, am.gain());
        c.start(lfo);
        let moped_f = c.create_biquad_filter();
        c.set_type(moped_f, "bandpass");
        c.set_value(moped_f.frequency(), 900.0);
        c.set_value(moped_f.Q(), 1.4);
        let moped_g = c.create_gain();
        c.set_value(moped_g.gain(), 0.0);
        c.connect(moped_o, am);
        c.connect(moped_o2, am);
        c.connect(am, moped_f);
        c.connect(moped_f, moped_g);
        c.connect(moped_g, out);
        c.start(moped_o);
        c.start(moped_o2);
        self.n = Some(Nodes { jets, prop_o, prop_o2, prop_g, prop_wh, moped_o, moped_o2, moped_f, moped_g });
        true
    }

    /// `update(units, ear, on = true)`: units are the war's air units with a sim; ear the camera position.
    pub fn update(&mut self, sfx: &mut Sfx, units: &[AirUnit], ear: Ear, on: bool) {
        if !self.init(sfx) {
            return;
        }
        let nodes = self.n.as_ref().unwrap();
        let c = sfx.ctx.as_mut().unwrap();
        let t = c.current_time();
        let sp = |c: &mut AudioCtx, a: Param, x: f64| c.set_target_at_time(a, x, t, 0.12);
        let mut jl: Vec<(&AirUnit, f64, f64)> = Vec::new();
        let mut props: Vec<(&AirUnit, f64, f64)> = Vec::new();
        let mut drones: Vec<(&AirUnit, f64, f64)> = Vec::new();
        for u in units {
            let Some(p) = u.p else { continue };
            if u.dead || u.dying {
                continue;
            }
            if u.eng.is_some() && (u.kind == "escort" || u.kind == "shrike") {
                let (d, k) = lv(ear, p, 900.0);
                if k > 0.0 {
                    jl.push((u, d, k));
                }
            } else if u.kind == "reaper" {
                let (d, k) = lv(ear, p, 600.0);
                if k > 0.0 {
                    props.push((u, d, k));
                }
            } else if u.kind == "shahed" {
                let (d, k) = lv(ear, p, 500.0);
                if k > 0.0 {
                    drones.push((u, d, k));
                }
            }
        }
        let by_d = |a: &(&AirUnit, f64, f64), b: &(&AirUnit, f64, f64)| (a.1 - b.1).partial_cmp(&0.0).unwrap();
        jl.sort_by(by_d);
        for (i, j) in nodes.jets.iter().enumerate() {
            let Some(&(u, d, k)) = jl.get(i).filter(|_| on) else {
                sp(c, j.roar.gain(), 0.0);
                sp(c, j.ab.gain(), 0.0);
                sp(c, j.wh_g.gain(), 0.0);
                continue;
            };
            let eng = u.eng.as_ref().unwrap();
            let n = eng.iter().fold(0.0, |s, q| s + q.n) / eng.len() as f64;
            let ab = eng.iter().fold(0.0, |s, q| s + or0(q.ab)) / eng.len() as f64;
            let dop = doppler(ear, u.p.unwrap(), u.v, d);
            let run = m::max(0.0, (n - 0.5) / 0.55);
            let tf = if u.kind == "shrike" { 1.5 } else { 1.0 }; // the SHRIKE: thinner, higher
            sp(c, j.roar.gain(), k * (0.12 + 0.5 * run * run) * if u.kind == "shrike" { 0.7 } else { 1.0 });
            sp(c, j.roar_f.frequency(), (180.0 + 650.0 * run) * dop * tf);
            sp(c, j.ab.gain(), k * 0.9 * ab);
            sp(c, j.ab_f.frequency(), 120.0 * dop + 60.0 * ab);
            sp(c, j.wh_g.gain(), k * 0.035 * m::min(1.0, n * 1.4));
            sp(c, j.wh.frequency(), (160.0 + 520.0 * n) * dop * tf);
            sp(c, j.wh_f.frequency(), (900.0 + 1900.0 * n) * dop * tf);
        }
        props.sort_by(by_d);
        match props.first() {
            Some(&(u, d, k)) if on => {
                let n = u.eng.as_ref().map_or(f64::NAN, |e| e[0].n);
                let dop = doppler(ear, u.p.unwrap(), u.v, d);
                let bpf = (40.0 + 70.0 * n) * 3.0;
                sp(c, nodes.prop_g.gain(), k * 0.16);
                sp(c, nodes.prop_o.frequency(), bpf * dop);
                sp(c, nodes.prop_o2.frequency(), bpf * 0.5 * dop);
                sp(c, nodes.prop_wh.frequency(), 2400.0 * dop);
            }
            _ => sp(c, nodes.prop_g.gain(), 0.0),
        }
        if !drones.is_empty() && on {
            drones.sort_by(by_d);
            let s = m::min(1.0, drones.iter().fold(0.0, |q, e| q + e.2));
            let (u, d, _) = drones[0];
            let dop = doppler(ear, u.p.unwrap(), u.v, d);
            sp(c, nodes.moped_g.gain(), 0.22 * s);
            sp(c, nodes.moped_o.frequency(), 118.0 * dop);
            sp(c, nodes.moped_o2.frequency(), (118.0 + 3.0 + drones.len() as f64 * 1.7) * dop);
            sp(c, nodes.moped_f.frequency(), 800.0 + 300.0 * dop);
        } else {
            sp(c, nodes.moped_g.gain(), 0.0);
        }
    }

    /// `silence()`
    pub fn silence(&mut self, sfx: &mut Sfx) {
        if self.n.is_some() {
            self.update(sfx, &[], Ear::default(), false);
        }
    }

    /// Run one step of a golden script (tools/golden/audio/airsound.mjs).
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        match f {
            "silence" => self.silence(sfx),
            "update" => {
                let v3 = |v: &Value| V3 { x: num_or(v, "x", 0.0), y: num_or(v, "y", 0.0), z: num_or(v, "z", 0.0) };
                let units: Vec<AirUnit> = a[0]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|u| AirUnit {
                        kind: u["type"].as_str().unwrap().to_string(),
                        dead: truthy(u, "dead"),
                        dying: truthy(u, "dying"),
                        p: u.get("p").map(v3),
                        v: u.get("v").map(v3).unwrap_or_default(),
                        eng: u.get("sim").map(|s| {
                            s["eng"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|e| Eng { n: num_or(e, "n", f64::NAN), ab: opt(e, "ab") })
                                .collect()
                        }),
                    })
                    .collect();
                let ear = Ear { x: num_or(&a[1], "x", 0.0), y: num_or(&a[1], "y", 0.0), z: num_or(&a[1], "z", 0.0) };
                let on = a.get(2).and_then(Value::as_bool).unwrap_or(true);
                self.update(sfx, &units, ear, on);
            }
            _ => panic!("airsound step {f}"),
        }
    }
}

/// `x || 0`
fn or0(v: Option<f64>) -> f64 {
    match v {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => 0.0,
    }
}
