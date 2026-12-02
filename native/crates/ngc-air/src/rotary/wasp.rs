//! RW-3 WASP, a RUNAWAY ducted-fan attack drone: port of `game/js/units/air/rotary/waspfm.js` (`WASP`,
//! `createWaspSim`). Momentum theory for a shrouded fan with the wake held to the exit area, momentum drag and the lip
//! moment edgewise, exit vanes below the CG, a fan-torque split for yaw, the onboard stabiliser. Numbers in the JS.

use super::rb::{Att, Body, Gear, Ground, V3, attitude, clamp, cross};
use crate::{max, truthy};
use ngc_core::jsmath as m;
use std::f64::consts::PI;

/// `WASP`.
pub mod spec {
    pub const MASS: f64 = 520.0;
    pub const I: [f64; 3] = [210.0, 260.0, 300.0];
    pub const R_FAN: f64 = 0.72;
    pub const SIGMA: f64 = 1.12;
    pub const FM: f64 = 0.78;
    pub const P_MAX: f64 = 260e3;
    pub const SPOOL: f64 = 0.15;
    pub const VANE_Z: f64 = 1.05;
    pub const VANE_MAX: f64 = 0.5;
    pub const VANE_K: f64 = 1.0;
    pub const LIP_K: f64 = 0.14;
    pub const CD_A: [f64; 3] = [0.55, 0.6, 1.4];
    pub const YAW_K: f64 = 900.0;
    pub const PAD_Z: f64 = 0.95;
}
use spec as C;
const A_FAN: f64 = PI * C::R_FAN * C::R_FAN;

/// `WASP_PILOT` (rotary/waspai.js): the AI pilot's gains on this machine.
pub const WASP_PILOT: super::pilot::Gains = super::pilot::Gains {
    kv: 0.9,
    a_max: 9.0,
    tilt: 0.9,
    th: [1.6, 0.7, 0.25],
    ph: [1.6, 0.7, 0.25],
    vz: [0.07, 0.06],
    coll0: 0.55,
    psi: [2.0, 1.6],
    r: [0.9, 0.6],
    trim_i: 0.012,
    lon0: None,
    ped0: None,
    th0: None,
    rate: Some(1.4),
};

/// `ctl`: fan power 0..1, vane pitch / roll (+ nose up / right), yaw (+ right); `None` = not given.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ctl {
    pub thr: Option<f64>,
    pub pitch: Option<f64>,
    pub roll: Option<f64>,
    pub yaw: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mods {
    pub power: Option<f64>,
    pub sas_ok: Option<bool>,
}
pub struct Env<'a> {
    pub ground: Ground<'a>,
    pub mods: Option<Mods>,
    pub rho: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wasp {
    pub grav: f64,
    pub thrust: f64,
    pub power: f64,
    pub vf: f64,
    pub lip_m: f64,
    pub mom_drag: f64,
    pub agl: f64,
    pub landed: bool,
    pub events: Vec<&'static str>,
    pub dead: Option<&'static str>,
    pub rho: f64,
    pub duct_share: f64,
    pub thr_cmd: f64,
    pub sas: bool,
    pub mods: Option<Mods>,
    /// `S.extra || 0`
    pub extra: Option<f64>,
    pub body: Body,
}

impl Wasp {
    pub fn new(grav: f64) -> Wasp {
        let gear = [[0.6, 0.0, C::PAD_Z], [-0.45, -0.55, C::PAD_Z], [-0.45, 0.55, C::PAD_Z]]
            .iter()
            .map(|&at| Gear { at, k: 30000.0, c: 3500.0, mu: 0.8, mu_s: None })
            .collect();
        Wasp {
            grav,
            thrust: 0.0,
            power: 0.0,
            vf: 0.0,
            lip_m: 0.0,
            mom_drag: 0.0,
            agl: 0.0,
            landed: true,
            events: vec![],
            dead: None,
            rho: 1.225,
            duct_share: 0.0,
            thr_cmd: 0.0,
            sas: true,
            mods: None,
            extra: None,
            body: Body::new(C::I, gear),
        }
    }
    pub fn mass(&self) -> f64 {
        C::MASS + crate::or0(self.extra)
    }
    pub fn attitude(&self) -> Att {
        attitude(self.body.q)
    }
    /// `reset(pos, yaw, landed, env)` (JS defaults: 0, false, null).
    pub fn reset(&mut self, pos: V3, yaw: f64, landed: bool, env: Option<&Ground>) {
        self.body.reset(pos, yaw, landed, env);
        self.thrust = if landed { 0.0 } else { C::MASS * self.grav };
        self.dead = None;
        self.events.clear();
    }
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
    /// `flowFor(P, rho, vax)`: momentum theory with the wake held at the exit, solved for the through-flow from the
    /// power (Newton). Returns (T, u).
    pub fn flow_for(p: f64, rho: f64, vax: f64) -> (f64, f64) {
        let pf = p * C::FM;
        let s2 = C::SIGMA * C::SIGMA;
        let k = 0.5 * rho * A_FAN;
        let mut u = max(C::SIGMA * vax * 1.01 + 1.0, m::cbrt(pf / k * s2));
        for _ in 0..8 {
            let f = k * u * (u * u / s2 - vax * vax) - pf;
            let df = k * (3.0 * u * u / s2 - vax * vax);
            u = max(C::SIGMA * vax + 0.1, u - f / df);
        }
        (rho * A_FAN * u * (u / C::SIGMA - vax), u)
    }
    fn sub(&mut self, h: f64, ctl: &Ctl, env: &Env) {
        let mm = env.mods.or(self.mods).unwrap_or_default();
        self.rho = env.rho.unwrap_or(1.225);
        let vb = self.body.body_vel();
        let w = self.body.w;
        let (u, v, wz) = (vb[0], vb[1], vb[2]);
        self.thr_cmd = clamp(ctl.thr.unwrap_or(0.0), 0.0, 1.0) * mm.power.unwrap_or(1.0);
        self.power += (self.thr_cmd * C::P_MAX - self.power) * (1.0 - m::exp(-h / C::SPOOL));
        let vax = max(-8.0, -wz);
        let (ft, fu) = Self::flow_for(max(1.0, self.power), self.rho, max(0.0, vax));
        let tt = ft * (1.0 + 0.03 * max(0.0, -vax));
        let vf = fu;
        let mdot = self.rho * A_FAN * vf;
        self.thrust = tt;
        self.vf = vf;
        self.duct_share = 1.0 - 1.0 / (2.0 * C::SIGMA);
        let ue = m::hypot2(u, v);
        let md = mdot * ue;
        self.mom_drag = md;
        self.lip_m = C::LIP_K * C::R_FAN * 1.6 * md;
        let lip = self.lip_m;
        let b = &mut self.body;
        b.f[2] -= tt;
        if ue > 0.05 {
            b.f[0] -= md * u / ue;
            b.f[1] -= md * v / ue;
            b.m[1] += lip * u / ue;
            b.m[0] -= lip * v / ue;
        }
        let sas = self.sas && mm.sas_ok != Some(false);
        let pc = clamp(ctl.pitch.unwrap_or(0.0) - (if sas { 1.6 * w[1] } else { 0.0 }), -1.0, 1.0);
        let rc = clamp(ctl.roll.unwrap_or(0.0) - (if sas { 1.4 * w[0] } else { 0.0 }), -1.0, 1.0);
        let fv = C::VANE_K * mdot * (vf / C::SIGMA) * m::sin(C::VANE_MAX);
        let fx = pc * fv;
        let fy = -rc * fv;
        let f = [fx, fy, 0.0];
        let r = [0.0, 0.0, C::VANE_Z];
        let b = &mut self.body;
        b.f[0] += fx;
        b.f[1] += fy;
        let mmm = cross(r, f);
        b.m[0] += mmm[0];
        b.m[1] += mmm[1];
        b.m[2] += mmm[2];
        b.m[2] += clamp(ctl.yaw.unwrap_or(0.0) - (if sas { 1.5 * w[2] } else { 0.0 }), -1.0, 1.0)
            * C::YAW_K
            * (tt / (C::MASS * self.grav));
        let q0 = 0.5 * self.rho;
        let [cx, cy, cz] = C::CD_A;
        b.f[0] -= q0 * cx * u * u.abs();
        b.f[1] -= q0 * cy * v * v.abs();
        b.f[2] -= q0 * cz * wz * wz.abs();
        b.m[0] -= 60.0 * w[0];
        b.m[1] -= 60.0 * w[1];
        b.m[2] -= 120.0 * w[2];
        let mass = self.mass();
        self.body.integrate(h, &env.ground, mass, self.grav);
        self.agl = self.body.agl;
        self.landed = self.body.landed;
        if self.body.obstructed {
            self.events.push("crash");
            self.dead = Some("collision");
        }
        if let Some(t) = self.body.touch.take() {
            self.events.push(if t.vy < -5.0 { "crash" } else { "land" });
            if t.vy < -5.0 {
                self.dead = Some("crash");
            }
        }
        if self.body.wet {
            self.events.push("water");
            self.dead = Some("water");
        }
        let a = self.attitude();
        if truthy(self.body.contacts) && a.roll.abs() > 0.9 {
            self.events.push("crash");
            self.dead = Some("rollover");
        }
    }
}
