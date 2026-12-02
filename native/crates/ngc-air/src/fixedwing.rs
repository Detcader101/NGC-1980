//! The dropship's fixed-wing flight model: port of `game/js/fixedwing.js` (`PLANE`, `createPlaneSim`): a rigid body
//! with thrust, lift with a stall past the critical angle of attack, drag (parasite + induced + sideslip), a side
//! force, pitch / roll / yaw from the controls with static stability and damping scaled by dynamic pressure; and the
//! autopilot that flies it with the same stick.

use crate::{max, min};
use ngc_core::jsmath as m;
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use std::f64::consts::PI;

/// `PLANE`.
pub mod plane {
    pub const KL: f64 = 0.0098;
    pub const CL0: f64 = 0.25;
    pub const CLA: f64 = 4.5;
    pub const A_STALL: f64 = 0.22;
    pub const CD0: f64 = 0.032;
    pub const KI: f64 = 0.055;
    pub const THRUST: f64 = 2.6;
    pub const G: f64 = 9.8;
    pub const PITCH: f64 = 1.7;
    pub const ROLL: f64 = 2.2;
    pub const YAW: f64 = 0.9;
    pub const M_ALPHA: f64 = 6.0;
    pub const A_TRIM: f64 = 0.03;
    pub const N_BETA: f64 = 3.2;
    pub const DIHEDRAL: f64 = 1.0;
}
use plane as P;

/// fixedwing.js `clamp`: `Math.max(a, Math.min(b, v))` (not airframe.js's order).
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    max(a, min(b, v))
}
/// `angDiff(a, b)`.
fn ang_diff(a: f64, b: f64) -> f64 {
    let mut d = (b - a) % (2.0 * PI);
    if d > PI {
        d -= 2.0 * PI;
    }
    if d < -PI {
        d += 2.0 * PI;
    }
    d
}

/// The controls (`c`): stick right / back / right pedal positive, throttle 0..1, a disturbance on the roll axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlaneCtl {
    pub roll: f64,
    pub pitch: f64,
    pub yaw: f64,
    pub thr: f64,
    /// `c.wobble || 0`
    pub wobble: Option<f64>,
}
/// The autopilot's integrators (`s.ap`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ap {
    pub i: f64,
    pub it: f64,
}
/// `createPlaneSim()`.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaneSim {
    pub p: Vector3,
    pub v: Vector3,
    pub q: Quaternion,
    pub w: Vector3,
    pub thr: f64,
    pub engines: f64,
    pub vv: f64,
    pub alpha: f64,
    pub beta: f64,
    pub stall: bool,
    pub ap: Ap,
}
impl Default for PlaneSim {
    fn default() -> Self {
        Self::new()
    }
}
impl PlaneSim {
    pub fn new() -> Self {
        PlaneSim {
            p: Vector3::ZERO,
            v: Vector3::ZERO,
            q: Quaternion::IDENTITY,
            w: Vector3::ZERO,
            thr: 0.5,
            engines: 1.0,
            vv: 0.0,
            alpha: 0.0,
            beta: 0.0,
            stall: false,
            ap: Ap::default(),
        }
    }
    /// `reset(p, yaw, speed)`.
    pub fn reset(&mut self, p: Vector3, yaw: f64, speed: f64) {
        self.p = p;
        self.q = Quaternion::from_euler(Euler::new(0.0, yaw, 0.0, Order::YXZ));
        self.w = Vector3::ZERO;
        self.v = Vector3::new(-m::sin(yaw) * speed, 0.0, -m::cos(yaw) * speed);
        self.thr = 0.45;
        self.ap.i = 0.05;
        self.ap.it = 0.0;
    }
    pub fn forward(&self) -> Vector3 {
        Vector3::new(0.0, 0.0, -1.0).apply_quaternion(self.q)
    }
    pub fn up(&self) -> Vector3 {
        Vector3::new(0.0, 1.0, 0.0).apply_quaternion(self.q)
    }
    pub fn right(&self) -> Vector3 {
        Vector3::new(1.0, 0.0, 0.0).apply_quaternion(self.q)
    }
    /// yaw: 0 = -z, turning right decreases it
    pub fn heading(&self) -> f64 {
        let f = self.forward();
        m::atan2(-f.x, -f.z)
    }
    /// + = right wing down
    pub fn bank(&self) -> f64 {
        m::asin(clamp(-self.right().y, -1.0, 1.0))
    }
    pub fn pitch(&self) -> f64 {
        m::asin(clamp(self.forward().y, -1.0, 1.0))
    }
    /// `step(dt, c)`: the engines spool, then substeps of at most 1/120 s.
    pub fn step(&mut self, dt: f64, c: &PlaneCtl) {
        self.thr += (clamp(c.thr, 0.0, 1.0) - self.thr) * (1.0 - m::exp(-1.5 * dt));
        let n = max(1.0, (dt / (1.0 / 120.0)).ceil());
        let h = dt / n;
        let mut i = 0.0;
        while i < n {
            self.sub(h, c);
            i += 1.0;
        }
    }
    fn sub(&mut self, dt: f64, c: &PlaneCtl) {
        let vv = max(0.1, self.v.length());
        self.vv = vv;
        let qi = self.q.invert();
        let vb = self.v.apply_quaternion(qi);
        self.alpha = m::atan2(-vb.y, -vb.z);
        self.beta = m::asin(clamp(vb.x / vv, -1.0, 1.0));
        let a = self.alpha;
        let aa = a.abs();
        self.stall = aa > P::A_STALL;
        let cl = if !self.stall {
            P::CL0 + P::CLA * a
        } else {
            m::sign(a) * max(0.45, P::CL0 + P::CLA * P::A_STALL - (aa - P::A_STALL) * 3.0)
        };
        let qd = vv * vv;
        let f = self.forward();
        let u = self.up();
        let r = self.right();
        let l = self.v.multiply_scalar(1.0 / vv); // velocity direction
        // lift: square to the airflow, in the wings' up plane
        let mut acc = u.add_scaled_vector(l, -u.dot(l)).normalize();
        let lift = P::KL * qd * cl;
        let drag = P::KL
            * qd
            * (P::CD0 + P::KI * cl * cl + 0.4 * self.beta * self.beta + (if self.stall { 0.08 } else { 0.0 }));
        acc = acc
            .multiply_scalar(lift)
            .add_scaled_vector(l, -drag)
            .add_scaled_vector(r, -0.004 * qd * self.beta)
            .add_scaled_vector(f, P::THRUST * self.thr * self.engines);
        acc.y -= P::G;
        self.v = self.v.add_scaled_vector(acc, dt);
        self.p = self.p.add_scaled_vector(self.v, dt);
        // rotation: control power and stability go with dynamic pressure, damping with airspeed
        let k = clamp(qd / 2500.0, 0.0, 2.5);
        let kd = k.sqrt();
        let w = &mut self.w;
        w.x += (P::PITCH * c.pitch * k
            - 2.4 * w.x * kd
            - P::M_ALPHA * (a - P::A_TRIM) * k
            - (if self.stall { 0.8 * k } else { 0.0 }))
            * dt;
        w.z += (-P::ROLL * c.roll * k - 2.6 * w.z * kd + P::DIHEDRAL * self.beta * k + crate::or0(c.wobble)) * dt;
        w.y += (-P::YAW * c.yaw * k - 1.6 * w.y * kd - P::N_BETA * self.beta * k) * dt;
        let wl = self.w.length();
        if wl > 1e-6 {
            let dq = Quaternion::from_axis_angle(self.w.multiply_scalar(1.0 / wl), wl * dt);
            self.q = self.q.multiply(dq).normalize();
        }
    }
    /// `s.autopilot(dt, tx, tz, alt, spd)`: fly to (tx, tz) at height alt and airspeed spd, through the stick.
    pub fn autopilot(&mut self, dt: f64, tx: f64, tz: f64, alt: f64, spd: f64) -> PlaneCtl {
        let e = ang_diff(self.heading(), m::atan2(-(tx - self.p.x), -(tz - self.p.z)));
        let bank_want = clamp(-e * 1.5, -0.5, 0.5);
        let bank = self.bank();
        let roll = clamp((bank_want - bank) * 2.2 + self.w.z * 0.9, -1.0, 1.0);
        let vy_want = clamp((alt - self.p.y) * 0.3, -7.0, 7.0);
        let ev = vy_want - self.v.y;
        self.ap.i = clamp(self.ap.i + ev * 0.04 * dt, -0.5, 0.8);
        let pitch =
            clamp(self.ap.i + ev * 0.15 - self.w.x * 0.5 + 0.25 * (1.0 / max(0.5, m::cos(bank)) - 1.0), -1.0, 1.0);
        self.ap.it = clamp(self.ap.it + (spd - self.vv) * 0.01 * dt, -0.3, 0.4);
        let thr = clamp(0.42 + (spd - self.vv) * 0.08 + self.ap.it, 0.0, 1.0);
        PlaneCtl { roll, pitch, yaw: clamp(self.beta * 3.0, -1.0, 1.0), thr, wobble: None }
    }
}
