//! CH-46E Sea Knight (Boeing Vertol 107 tandem): port of `game/js/units/air/rotary/ch46fm.js` (`CH46`,
//! `createCH46Sim`). Two articulated rotors on one drive train; pitch by differential collective, yaw by differential
//! lateral cyclic, the longitudinal cyclic trim schedule, rotor-on-rotor interference, dual SAS, two T58s behind a
//! combining gearbox with an N2 governor, the player's start (condition levers, starters, rotor brake), wheel brakes.
//! Numbers and tags in the JS file.

use super::rb::{Body, Gear, Ground, V3, attitude, clamp, cross, sstep};
use super::rotor::{Rotor, RotorInput, RotorParams};
use crate::{max, min, or0, truthy};
use ngc_core::jsmath as m;
use std::f64::consts::PI;

pub const KT: f64 = 1.94384;
pub const FT: f64 = 3.28084;
pub const LB: f64 = 2.20462;
pub const HP: f64 = 745.7;

/// `CH46`: the airframe's numbers (named as the JS object).
#[allow(clippy::module_inception)]
pub mod ch46 {
    use super::{HP, PI};
    pub const EMPTY: f64 = 7047.0;
    pub const MTOW: f64 = 11022.0;
    pub const CREW: f64 = 4.0 * 90.0;
    pub const FUEL_KG: f64 = 1050.0;
    pub const MARINE_KG: f64 = 118.0;
    pub const I: [f64; 3] = [16000.0, 95000.0, 88000.0];
    pub const R: f64 = 7.62;
    pub const NB: f64 = 3.0;
    pub const CHORD: f64 = 0.4636;
    pub const OMEGA: f64 = 264.0 * PI / 30.0;
    pub const TWIST: f64 = -0.148;
    pub const LOCK: f64 = 8.0;
    pub const E: f64 = 0.04;
    pub const SB: f64 = 330.0;
    pub const HUB_F: [f64; 3] = [5.08, 0.0, -2.20];
    pub const HUB_A: [f64; 3] = [-5.08, 0.0, -3.05];
    pub const CG_H: f64 = 1.80;
    pub const SHAFT_F: f64 = 4.5 * PI / 180.0;
    pub const SHAFT_A: f64 = 4.5 * PI / 180.0;
    pub const TH_MIN: f64 = 0.6 * PI / 180.0;
    pub const TH_SPAN: f64 = 16.5 * PI / 180.0;
    pub const DCP: f64 = 3.2 * PI / 180.0;
    pub const LAT: f64 = 6.0 * PI / 180.0;
    pub const DLC: f64 = 6.0 * PI / 180.0;
    pub const LCT: [f64; 4] = [-1.0 * PI / 180.0, 4.0 * PI / 180.0, 30.0, 110.0];
    pub const K_OV: f64 = 0.12;
    pub const K_WAKE: f64 = 0.85;
    pub const P_ENG: f64 = 1870.0 * HP;
    pub const XMSN: f64 = 2800.0 * HP;
    pub const I_ROTOR: f64 = 2.0 * 8600.0 + 1500.0;
    /// `FUS`: fx fy fz Mw Nv (Yv 0)
    pub const FUS_FX: f64 = 5.6;
    pub const FUS_FY: f64 = 32.0;
    pub const FUS_FZ: f64 = 36.0;
    pub const FUS_MW: f64 = 60.0;
    pub const FUS_NV: f64 = 55.0;
    pub const GEAR: [[f64; 2]; 4] = [[5.08, -0.35], [5.08, 0.35], [-2.43, -1.89], [-2.43, 1.89]];
    /// `PUB`: VMAX VCRUISE ROC HOGE HIGE
    pub const PUB_VMAX: f64 = 144.0;
    pub const PUB_VCRUISE: f64 = 143.0;
    pub const PUB_ROC: f64 = 1715.0;
    pub const PUB_HOGE: f64 = 5750.0;
    pub const PUB_HIGE: f64 = 9500.0;
}
use ch46 as C;

/// `ROTOR(dir)`.
pub fn rotor_params(dir: f64) -> RotorParams {
    RotorParams {
        r: C::R,
        nb: C::NB,
        chord: C::CHORD,
        root: 0.18,
        twist: C::TWIST,
        a: 5.9,
        cd0: 0.0095,
        d2: 0.35,
        a_stall: 0.24,
        omega0: C::OMEGA,
        dir,
        lock: C::LOCK,
        e: C::E,
        sb: C::SB,
        k_spring: 0.0,
        tip_loss: None,
        n: 8,
        k_ind: None,
    }
}

/// One T58 (`{ on, ok, lit, n1, p, q }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eng {
    pub on: bool,
    pub ok: bool,
    pub lit: bool,
    pub n1: f64,
    pub p: f64,
    pub q: f64,
}
impl Eng {
    fn new() -> Eng {
        Eng { on: true, ok: true, lit: true, n1: 0.9, p: 0.0, q: 0.0 }
    }
}
/// `S.c`: the controls after the servos.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub coll: f64,
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
}
/// The pilot's / AI's input (`ctl`); `None` = not given.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ctl {
    pub coll: Option<f64>,
    pub lon: Option<f64>,
    pub lat: Option<f64>,
    pub ped: Option<f64>,
    pub sas: Option<bool>,
    /// wheel brakes 0..1 (not given = set)
    pub brake: Option<f64>,
    /// N2 beep (`ctl.beep ? 1 + beep : 1`)
    pub beep: f64,
    /// engine condition levers (`ctl.ecl0 ?? 1`)
    pub ecl: [Option<f64>; 2],
    pub start: [bool; 2],
    /// `ctl.eng0 !== false`
    pub eng: [Option<bool>; 2],
    pub rbrake: bool,
}
/// Damage (`env.mods || S.mods || {}`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mods {
    pub sas_ok: Option<bool>,
    pub lift_f: Option<f64>,
    pub lift_a: Option<f64>,
    pub vib: Option<f64>,
    pub fuel: Option<f64>,
    pub eng: [Option<bool>; 2],
    pub eng_k: [Option<f64>; 2],
}
/// The world (`env`).
pub struct Env<'a> {
    pub ground: Ground<'a>,
    pub mods: Option<Mods>,
    /// `env.rho ?? 1.225`
    pub rho: Option<f64>,
    pub floats: bool,
}

/// `createCH46Sim(G)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Ch46 {
    pub grav: f64,
    pub payload: f64,
    pub fuel_kg: f64,
    pub omega: f64,
    pub rf: Rotor,
    pub ra: Rotor,
    pub eng: [Eng; 2],
    pub gov: f64,
    pub c: Controls,
    pub sas: bool,
    pub lct: f64,
    pub ias: f64,
    pub vz: f64,
    pub agl: f64,
    pub landed: bool,
    pub torque: f64,
    pub power: f64,
    pub events: Vec<&'static str>,
    /// 'collision' | 'crash' | 'water' | 'rollover'
    pub dead: Option<&'static str>,
    pub rho: f64,
    pub vib: f64,
    pub mods: Option<Mods>,
    pub xmsn: f64,
    /// governor integrator (`S.govI ?? 0.75`), engines live last substep (`S.live ?? 2`), power available
    pub gov_i: Option<f64>,
    pub live: Option<f64>,
    pub p_avail: Option<f64>,
    pub body: Body,
}

impl Ch46 {
    /// `createCH46Sim(G)` (the JS default G is 9.81).
    pub fn new(grav: f64) -> Ch46 {
        let gears = C::GEAR
            .iter()
            .map(|&[x, y]| Gear { at: [x, y, C::CG_H], k: 260000.0, c: 30000.0, mu: 0.7, mu_s: None })
            .collect();
        Ch46 {
            grav,
            payload: 13.0 * C::MARINE_KG,
            fuel_kg: C::FUEL_KG,
            omega: C::OMEGA,
            rf: Rotor::new(rotor_params(1.0)),
            ra: Rotor::new(rotor_params(-1.0)),
            eng: [Eng::new(), Eng::new()],
            gov: 1.0,
            c: Controls::default(),
            sas: true,
            lct: 0.0,
            ias: 0.0,
            vz: 0.0,
            agl: 0.0,
            landed: true,
            torque: 0.0,
            power: 0.0,
            events: vec![],
            dead: None,
            rho: 1.225,
            vib: 0.0,
            mods: None,
            xmsn: C::XMSN,
            gov_i: None,
            live: None,
            p_avail: None,
            body: Body::new(C::I, gears),
        }
    }
    /// `S.mass`.
    pub fn mass(&self) -> f64 {
        C::EMPTY + C::CREW + self.fuel_kg + self.payload
    }
    pub fn rpm(&self) -> f64 {
        self.omega / C::OMEGA
    }
    /// `reset(pos, yaw, landed, env)` (the JS defaults: yaw 0, landed true, env null).
    pub fn reset(&mut self, pos: V3, yaw: f64, landed: bool, env: Option<&Ground>) {
        self.body.reset(pos, yaw, landed, env);
        self.omega = C::OMEGA;
        self.dead = None;
        self.rf.reset(if landed { 0.01 } else { 0.05 });
        self.ra.reset(if landed { 0.01 } else { 0.05 });
        for e in &mut self.eng {
            e.on = true;
            e.lit = true;
            e.n1 = if landed { 0.8 } else { 0.9 };
            e.ok = true;
        }
        self.c.coll = if landed { 0.0 } else { 0.5 };
        self.c.lon = 0.0;
        self.c.lat = 0.0;
        self.c.ped = 0.0;
        self.landed = landed;
        self.events.clear();
    }
    /// `coldStart()`: engines out, rotor stopped (the player's start sequence).
    pub fn cold_start(&mut self) {
        for e in &mut self.eng {
            e.lit = false;
            e.n1 = 0.0;
            e.p = 0.0;
            e.q = 0.0;
        }
        self.omega = 0.0;
        self.gov_i = Some(0.75);
    }
    /// `step(dt, ctl, env)`: substeps of at most 1/120 s; returns the first event.
    #[allow(clippy::neg_cmp_op_on_partial_ord)] // `!(dt > 0)`: a NaN step returns too, as in the JS
    pub fn step(&mut self, dt: f64, ctl: &Ctl, env: &Env) -> Option<&'static str> {
        self.events.clear();
        if !(dt > 0.0) {
            return None;
        }
        let n = max(1.0, (dt / (1.0 / 120.0)).ceil());
        let h = dt / n;
        let mut i = 0.0;
        while i < n && self.dead.is_none() {
            self.sub(h, ctl, env);
            i += 1.0;
        }
        self.events.first().copied()
    }
    pub fn attitude(&self) -> super::rb::Att {
        attitude(self.body.q)
    }

    fn shaft(t: f64) -> (V3, V3) {
        ([m::cos(t), 0.0, m::sin(t)], [-m::sin(t), 0.0, m::cos(t)])
    }
    fn rotor_input(&self, inp: &mut RotorInput, hub: V3, sh: (V3, V3), vb: V3, wb: V3, zg: f64) {
        let (x, z) = sh;
        let c = cross(wb, hub);
        let hv = [c[0] + vb[0], c[1] + vb[1], c[2] + vb[2]];
        inp.u = hv[0] * x[0] + hv[2] * x[2];
        inp.v = hv[1];
        inp.w = hv[0] * z[0] + hv[2] * z[2];
        inp.p = wb[0] * x[0] + wb[2] * x[2];
        inp.q = wb[1];
        inp.zg = zg;
        inp.om = self.omega;
        inp.rho = self.rho;
    }
    fn add_rotor(body: &mut Body, f: V3, mm: V3, hub: V3, sh: (V3, V3)) {
        let (x, z) = sh;
        let ff = [f[0] * x[0] + f[2] * z[0], f[1], f[0] * x[2] + f[2] * z[2]];
        body.f[0] += ff[0];
        body.f[1] += ff[1];
        body.f[2] += ff[2];
        let c = cross(hub, ff);
        body.m[0] += c[0] + mm[0] * x[0] + mm[2] * z[0];
        body.m[1] += c[1] + mm[1];
        body.m[2] += c[2] + mm[0] * x[2] + mm[2] * z[2];
    }
    fn hub_height(&self, hub: V3, env: &Ground) -> f64 {
        let p = self.body.world_point(hub);
        p[1] - max((env.ground_y)(p[0], p[2]), -50.0)
    }

    fn sub(&mut self, h: f64, ctl: &Ctl, env: &Env) {
        let mm = env.mods.or(self.mods).unwrap_or_default();
        self.rho = env.rho.unwrap_or(1.225);
        let mv = |cur: f64, t: f64, r: f64| cur + clamp(t - cur, -r * h, r * h);
        if let Some(br) = ctl.brake {
            let b = clamp(br, 0.0, 1.0);
            for i in 0..4 {
                let g = &mut self.body.gear[i];
                g.mu = 0.03 + (if i < 2 { 0.0 } else { 0.67 * b });
                g.mu_s = Some(if i < 2 { 0.03 + 0.67 * b } else { 0.7 });
            }
        }
        let c = &mut self.c;
        c.coll = mv(c.coll, clamp(ctl.coll.unwrap_or(0.0), 0.0, 1.0), 1.5);
        c.lon = mv(c.lon, clamp(ctl.lon.unwrap_or(0.0), -1.0, 1.0), 4.0);
        c.lat = mv(c.lat, clamp(ctl.lat.unwrap_or(0.0), -1.0, 1.0), 4.0);
        c.ped = mv(c.ped, clamp(ctl.ped.unwrap_or(0.0), -1.0, 1.0), 4.0);
        let vb = self.body.body_vel();
        let wb = self.body.w;
        let v = m::hypot2(vb[0], vb[1]);
        self.ias = v * KT;
        let sas = if ctl.sas.unwrap_or(self.sas) && mm.sas_ok != Some(false) { 1.0 } else { 0.0 };
        let sq = clamp(-0.9 * wb[1], -0.15, 0.15) * sas;
        let sp = clamp(-0.5 * wb[0], -0.15, 0.15) * sas;
        let sr = clamp(-1.2 * wb[2], -0.2, 0.2) * sas;
        let lon = self.c.lon + sq;
        let lat = self.c.lat - sp;
        let ped = self.c.ped + sr;
        self.lct = C::LCT[0] + (C::LCT[1] - C::LCT[0]) * sstep(C::LCT[2], C::LCT[3], max(0.0, vb[0]) * KT);
        let th = C::TH_MIN + C::TH_SPAN * self.c.coll;
        let mut inp_f = RotorInput::default();
        let mut inp_a = RotorInput::default();
        inp_f.th75 = th + C::DCP * lon;
        inp_a.th75 = th - C::DCP * lon;
        inp_f.lon = self.lct;
        inp_a.lon = self.lct;
        inp_f.lat = C::LAT * lat + C::DLC * ped;
        inp_a.lat = C::LAT * lat - C::DLC * ped;
        inp_f.lift = mm.lift_f.unwrap_or(1.0);
        inp_a.lift = mm.lift_a.unwrap_or(1.0);
        let sf = Self::shaft(C::SHAFT_F);
        let sa = Self::shaft(C::SHAFT_A);
        let zf = self.hub_height(C::HUB_F, &env.ground);
        self.rotor_input(&mut inp_f, C::HUB_F, sf, vb, wb, zf);
        let za = self.hub_height(C::HUB_A, &env.ground);
        self.rotor_input(&mut inp_a, C::HUB_A, sa, vb, wb, za);
        // interference
        let mu = max(self.rf.mu, 1e-3);
        let drop = 10.16 * max(0.0, self.rf.lam) / mu - (C::HUB_F[2] - C::HUB_A[2]);
        let dd = drop / (0.7 * C::R);
        let wake = sstep(0.02, 0.07, mu) * m::exp(-(dd * dd));
        inp_a.lx = self.rf.vi * (C::K_OV * (1.0 - sstep(0.02, 0.07, mu)) + C::K_WAKE * wake);
        inp_f.lx = self.ra.vi * C::K_OV * (1.0 - sstep(0.02, 0.05, mu));
        self.rf.step(h, &inp_f);
        self.ra.step(h, &inp_a);
        Self::add_rotor(&mut self.body, self.rf.f, self.rf.m, C::HUB_F, sf);
        Self::add_rotor(&mut self.body, self.ra.f, self.ra.m, C::HUB_A, sa);
        self.drivetrain(h, ctl, &mm);
        // fuselage
        let rho = self.rho / 1.225;
        let (u, vv) = (vb[0], vb[1]);
        let vi = 0.5 * (self.rf.vi + self.ra.vi);
        let wake2 = 1.0 - sstep(4.0, 16.0, v);
        let w = vb[2] - 1.5 * vi * wake2;
        let q0 = 0.5 * self.rho;
        let b = &mut self.body;
        b.f[0] += -q0 * C::FUS_FX * u * u.abs();
        b.f[1] += -q0 * C::FUS_FY * vv * vv.abs();
        b.f[2] += -q0 * C::FUS_FZ * w * w.abs();
        b.m[1] += q0 * C::FUS_MW * w * u.abs() * rho;
        b.m[2] += q0 * C::FUS_NV * vv * u.abs() * sstep(3.0, 12.0, u.abs());
        b.m[0] += -9000.0 * wb[0];
        b.m[1] += -30000.0 * wb[1];
        b.m[2] += -40000.0 * wb[2] * (0.5 + wake2);
        let mass = self.mass();
        self.body.integrate(h, &env.ground, mass, self.grav);
        // read-outs, events
        self.vz = self.body.vel[1];
        self.agl = self.body.agl;
        self.landed = self.body.landed;
        self.vib =
            min(1.0, 0.6 * max(self.rf.vrs, self.ra.vrs) + 0.5 * max(self.rf.stall, self.ra.stall) + or0(mm.vib));
        if self.body.obstructed {
            self.events.push("crash");
            self.dead = Some("collision");
        }
        if let Some(t) = self.body.touch.take() {
            self.events.push(if t.vy < -4.5 || t.hs > 8.0 { "hardland" } else { "land" });
            if t.vy < -9.0 {
                self.events.push("crash");
                self.dead = Some("crash");
            }
        }
        if self.body.wet && !env.floats {
            self.events.push("water");
            self.dead = Some("water");
        }
        let att = self.attitude();
        if truthy(self.body.contacts) && att.roll.abs() > 0.6 {
            self.events.push("crash");
            self.dead = Some("rollover");
        }
    }

    fn drivetrain(&mut self, h: f64, ctl: &Ctl, mm: &Mods) {
        let lapse = m::pow(self.rho / 1.225, 1.15);
        let nr = self.omega / C::OMEGA;
        let err = (if truthy(ctl.beep) { 1.0 + ctl.beep } else { 1.0 }) - nr;
        let gov_i = clamp(self.gov_i.unwrap_or(0.75) + err * 3.0 * h, 0.3, 1.05);
        self.gov_i = Some(gov_i);
        let (mut qe, mut live) = (0.0, 0.0);
        for i in 0..2 {
            let ecl = ctl.ecl[i].unwrap_or(1.0);
            let fuel = mm.fuel.unwrap_or(1.0) > 0.0 && ecl > 0.05;
            let coll = self.c.coll;
            let live_prev = self.live.unwrap_or(2.0);
            let e = &mut self.eng[i];
            if !fuel {
                e.lit = false;
            }
            if !e.lit && fuel && e.ok && e.n1 > 0.12 && (ctl.start[i] || e.n1 > 0.2) {
                e.lit = true;
            }
            let ok = e.ok && e.on && e.lit && mm.eng[i].unwrap_or(true) && ctl.eng[i] != Some(false) && fuel;
            let share = 1.05 * C::XMSN / max(1.0, live_prev) / max(0.5, 2.0 - nr);
            let top = 0.6 + 0.4 * m::pow(min(1.1, share / (C::P_ENG * lapse)), 2.0 / 3.0);
            let dem = if ok {
                clamp(
                    min(
                        min(gov_i + err * 8.0 + 0.25 * coll - 0.1, top),
                        0.62 + 0.42 * clamp((ecl - 0.5) * 2.0, 0.0, 1.0),
                    ),
                    0.62,
                    1.02,
                )
            } else {
                0.0
            };
            if ok && e.n1 < 0.6 {
                e.n1 += clamp((0.62 - e.n1) * 0.3, 0.004, 0.045) * h;
            } else if !ok && ctl.start[i] {
                e.n1 += clamp((0.26 - e.n1) * 0.25, -0.3, 0.03) * h;
            } else {
                e.n1 += clamp((dem - e.n1) * 1.8, -0.3, 0.12) * h;
            }
            e.p = if ok {
                C::P_ENG * lapse * m::pow(max(0.0, (e.n1 - 0.6) / 0.4), 1.5) * mm.eng_k[i].unwrap_or(1.0)
            } else {
                0.0
            };
            e.q = e.p / C::OMEGA * max(0.0, 2.0 - nr);
            if ok {
                live += 1.0;
            }
            qe += e.q;
        }
        self.live = Some(live);
        let q_load = self.rf.q + self.ra.q + 0.03 * C::P_ENG / C::OMEGA * nr;
        let q_brake = if ctl.rbrake { min(25000.0, self.omega * C::I_ROTOR / h + max(0.0, qe - q_load)) } else { 0.0 };
        self.omega = max(0.0, self.omega + (qe - q_load - q_brake) / C::I_ROTOR * h);
        self.power = qe * self.omega;
        self.torque = qe * C::OMEGA / C::XMSN;
        let mut pa = 0.0;
        for e in &self.eng {
            pa += if e.ok && e.on { C::P_ENG * lapse } else { 0.0 };
        }
        self.p_avail = Some(pa);
    }
}
