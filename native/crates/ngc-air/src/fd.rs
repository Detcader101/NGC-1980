//! Flight director: the AI pilot's hands. Port of `game/js/units/air/fd.js` (`createFD`). It flies an airframe sim
//! only through the stick, pedals and throttles: inner loops for g, bank and speed, and lift-vector guidance that turns
//! a wanted direction of flight into a bank angle and a g.
//!
//! The JS FD keeps a reference to its airframe; here the airframe is passed to every call. `pitch_for` takes it
//! mutably because the SAS branch reads the Tomcat's coefficient set through `aeroAt`, which fills its cache.

use crate::airframe::{Airframe, Ctl, Fcs, Kind, sas_gearing};
use crate::{max, min, or0};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::f64::consts::PI;

/// fd.js `clamp`: `Math.min(b, Math.max(a, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
/// fd.js `wrap(a)`: into [-pi, pi).
#[inline]
pub fn wrap(a: f64) -> f64 {
    let mut a = (a + PI) % (2.0 * PI);
    if a < 0.0 {
        a += 2.0 * PI;
    }
    a - PI
}

/// `createFD(A, o)` options (`None` = the JS default).
#[derive(Clone, Copy, Debug, Default)]
pub struct FdOpts {
    pub grav: Option<f64>,
    pub gmax: Option<f64>,
    pub gmin: Option<f64>,
    pub amax: Option<f64>,
    pub thr_rate: Option<f64>,
}

/// `steer(d, dt, o)` options.
#[derive(Clone, Copy, Debug)]
pub struct SteerOpts {
    /// `gmax = FD.gmax`
    pub gmax: Option<f64>,
    pub k: f64,
    pub eas: Option<f64>,
    pub ab: bool,
    pub push: bool,
}
impl Default for SteerOpts {
    fn default() -> Self {
        SteerOpts { gmax: None, k: 1.6, eas: None, ab: true, push: true }
    }
}

/// The flight director's state.
#[derive(Clone, Debug, PartialEq)]
pub struct Fd {
    /// 'ndi' (true) or 'sas'
    pub ndi: bool,
    pub grav: f64,
    pub ctl: Ctl,
    pub gmax: f64,
    pub gmin: f64,
    pub amax: f64,
    pub thr_rate: f64,
    pub gi: f64,
    pub ti: f64,
    pub thr: f64,
    pub bank_cmd: f64,
    pub nz_cmd: f64,
    pub ab_ok: bool,
}

impl Fd {
    /// `createFD(A, o)`.
    pub fn new(a: &Airframe, o: FdOpts) -> Fd {
        let ndi = matches!(a.p.fcs, Fcs::Ndi { .. });
        let nmax = match a.p.fcs {
            Fcs::Ndi { nmax, .. } => nmax,
            _ => 6.5,
        };
        let ne = a.eng.len();
        Fd {
            ndi,
            grav: match o.grav {
                Some(g) if crate::truthy(g) => g,
                _ => 9.0,
            },
            ctl: Ctl { pitch: 0.0, roll: 0.0, yaw: 0.0, throttle: vec![0.0; ne], brake_l: 0.0, brake_r: 0.0 },
            gmax: o.gmax.unwrap_or(nmax),
            gmin: o.gmin.unwrap_or(-1.5),
            amax: o.amax.unwrap_or(if ndi { 0.6 } else { 0.36 }),
            thr_rate: o.thr_rate.unwrap_or(if ndi { 2.0 } else { 0.6 }),
            gi: 0.0,
            ti: 0.6,
            thr: 0.6,
            bank_cmd: 0.0,
            nz_cmd: 1.0,
            ab_ok: true,
        }
    }

    /// `pitchFor(n, dt)`: pitch stick for a normal load factor n (g).
    pub fn pitch_for(&mut self, a: &mut Airframe, n: f64, dt: f64) -> f64 {
        let att = a.attitude();
        let cth = m::cos(att.0);
        if a.on_ground {
            return 0.0;
        }
        match a.p.fcs {
            Fcs::Ndi { nmax, nmax_pa, nmin, nmin_pa, .. } => {
                let pa = a.pa;
                let nmax = if pa { nmax_pa } else { nmax };
                let nmin = if pa { nmin_pa } else { nmin };
                self.gi = clamp(self.gi + (n - a.nz) * 0.15 * dt, -0.3, 0.3);
                let nn = n + self.gi;
                clamp(if nn >= cth { (nn - cth) / (nmax - cth) } else { (nn - cth) / (cth - nmin) }, -1.0, 1.0)
            }
            Fcs::Sas { q0, gexp, gmin, kq, .. } => {
                let k = match a.p.kind {
                    Kind::Tomcat => crate::tomcat::aero_at(a),
                    _ => a.p.aero,
                };
                let (v, qb) = if a.tune.real_air {
                    (max(a.tas, 30.0), max(a.qbar, 0.5 * a.rho * 900.0))
                } else {
                    (max(a.tas, 15.0), max(a.qbar, 0.5 * a.rho * 225.0))
                };
                let c = a.p.c;
                let grav = self.grav;
                self.gi = clamp(self.gi + (n - a.nz) * 0.03 * dt, -0.06, 0.06);
                let dcl = k.DCL_FLAP * a.surf.flap + k.DCL_LEF * a.surf.lef;
                let cl_req = (n * a.mass() * grav - a.total_thrust() * m::sin(a.alpha)) / (qb * a.p.s);
                let a_req = clamp((cl_req - k.CL0 - dcl) / k.CLA + self.gi, -0.2, self.amax);
                let qss = clamp((n - cth * m::cos(att.1)) * grav / v, -1.2, 1.2);
                let de_ss = -(k.CM0 + k.CMA * m::sin(a_req) + k.CMQ * qss * c / (2.0 * v) - 0.05 * a.surf.flap
                    + 0.004 * a.gear
                    + 0.01 * a.surf.brake)
                    / k.CMDE;
                let kqq = clamp(12000.0 / qb, 0.6, 4.0);
                let de = de_ss + 0.9 * kqq * (a_req - a.alpha) - 0.3 * kqq * (a.w.y - qss);
                let g = sas_gearing(q0, gexp, gmin, a.qbar);
                clamp((de - or0(a.trim) - kq * a.w.y * g) / (k.LIM.stab * g), -1.0, 1.0)
            }
        }
    }
    /// `rollFor(phi)`: roll stick for a bank angle phi (rad, + right).
    pub fn roll_for(&self, a: &Airframe, phi: f64) -> f64 {
        let att = a.attitude();
        let err = wrap(phi - att.1);
        let kp = if self.ndi { 1.6 } else { 2.4 };
        let kd = if self.ndi { 0.25 } else { 0.45 };
        clamp(err * kp - a.w.x * kd, -1.0, 1.0)
    }
    /// `throttleFor(eas, dt, ab)`: throttle for an equivalent airspeed (m/s).
    pub fn throttle_for(&mut self, a: &Airframe, eas: f64, dt: f64, ab: bool) -> f64 {
        let e = eas - a.eas;
        let top = if ab && self.ab_ok { 1.0 } else { 0.8 };
        self.ti = clamp(self.ti + e * 0.012 * dt, 0.0, top);
        let want = clamp(self.ti + e * 0.03, 0.0, top);
        self.thr += clamp(want - self.thr, -self.thr_rate * dt, self.thr_rate * dt);
        self.thr
    }
    /// `setThrottle(t)`: a stalled TF30 is idled.
    pub fn set_throttle(&mut self, a: &Airframe, t: f64) {
        for k in 0..self.ctl.throttle.len() {
            self.ctl.throttle[k] = if a.eng[k].stalled == Some(true) { 0.0 } else { t };
        }
    }
    /// `steer(d, dt, o)`: fly so the velocity turns toward direction d (unit, world). Returns the angle to go.
    pub fn steer(&mut self, a: &mut Airframe, d: Vector3, dt: f64, o: SteerOpts) -> f64 {
        let gmax = o.gmax.unwrap_or(self.gmax);
        let grav = self.grav;
        let vv = max(a.tas, 1.0);
        let v = a.vel.divide_scalar(vv);
        let c = clamp(v.dot(d), -1.0, 1.0);
        let ang = m::acos(c);
        let mut e = d.add_scaled_vector(v, -c);
        if e.length_sq() < 1e-8 {
            let u = a.up();
            e = u.add_scaled_vector(v, -v.dot(u));
        }
        let e = e.normalize();
        let n_avail = max(1.0, min(gmax, a.qbar * a.p.s * 1.1 / (a.mass() * grav)));
        let w = min(ang * o.k, grav * max(0.3, n_avail * n_avail - 1.0).sqrt() / vv);
        let mut f = e.multiply_scalar(w * vv);
        f.y += grav;
        let f = f.add_scaled_vector(v, -v.dot(f));
        let mut n = f.length() / grav;
        let mut u = Vector3::new(0.0, 1.0, 0.0).add_scaled_vector(v, -v.y);
        if u.length_sq() < 1e-6 {
            u = a.up();
        }
        let u = u.normalize();
        let r = Vector3::cross_vectors(v, u).normalize();
        let mut phi = m::atan2(f.dot(r), f.dot(u));
        if o.push && phi.abs() > 2.1 && n < 2.2 {
            phi = wrap(phi + PI);
            n = -min(n, -self.gmin);
        }
        let bank_err = wrap(phi - a.attitude().1).abs();
        if bank_err > 0.6 && n > 1.5 {
            n = max(m::cos(a.attitude().0), n * clamp(1.4 - bank_err, 0.25, 1.0));
        }
        self.bank_cmd = phi;
        self.nz_cmd = clamp(n, self.gmin, gmax);
        self.ctl.roll = self.roll_for(a, phi);
        let nz = self.nz_cmd;
        self.ctl.pitch = self.pitch_for(a, nz, dt);
        self.ctl.yaw = if self.ndi { 0.0 } else { clamp(a.beta * 3.0, -0.6, 0.6) };
        if let Some(eas) = o.eas {
            let t = self.throttle_for(a, eas, dt, o.ab);
            self.set_throttle(a, t);
        }
        ang
    }
    /// `dirTo(x, y, z, out, maxGam)`: direction toward a world point, with a climb / dive angle limit.
    pub fn dir_to(&self, a: &Airframe, x: f64, y: f64, z: f64, max_gam: f64) -> Vector3 {
        let o = Vector3::new(x - a.pos.x, y - a.pos.y, z - a.pos.z);
        let hz = m::hypot2(o.x, o.z);
        let hz = if crate::truthy(hz) { hz } else { 1.0 };
        let gam = clamp(m::atan2(o.y, hz), -max_gam, max_gam);
        Vector3::new(o.x / hz * m::cos(gam), m::sin(gam), o.z / hz * m::cos(gam))
    }
    /// `dirHdg(hdg, gam)`: direction for a heading (0 = -z, + toward +x) and climb angle.
    pub fn dir_hdg(hdg: f64, gam: f64) -> Vector3 {
        Vector3::new(m::sin(hdg) * m::cos(gam), m::sin(gam), -m::cos(hdg) * m::cos(gam))
    }
    /// `wingsLevel(n, dt)`.
    pub fn wings_level(&mut self, a: &mut Airframe, n: f64, dt: f64) {
        self.ctl.roll = self.roll_for(a, 0.0);
        self.ctl.pitch = self.pitch_for(a, n, dt);
        self.ctl.yaw = if self.ndi { 0.0 } else { clamp(a.beta * 3.0, -0.6, 0.6) };
    }
    /// `reset()`.
    pub fn reset(&mut self) {
        self.gi = 0.0;
        self.ti = 0.6;
        self.thr = 0.6;
    }
}
