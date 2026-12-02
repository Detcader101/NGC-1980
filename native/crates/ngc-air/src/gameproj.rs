//! The game-level air-to-air missile: port of `game/js/units/air/gameproj.js` (`AAM`, `DECOY`, `decoyCheck`,
//! `homeAAM`). A projectile that steers toward its target with a capped turn rate, a short motor burn then a slow
//! coast, a proximity fuse; decoys (flares) as a game rule. Shared by the war and tools/airbench.mjs.
//!
//! The JS missile holds its target object (`b.tgt`); here the host's id, and the target's state is passed in.

use crate::{max, min};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;

/// `AAM`: boost time, acceleration, top speed, coast decay, turn (m/s^2-ish), the lose-lock angle, the fuse radius.
pub mod aam {
    pub const BOOST: f64 = 2.2;
    pub const ACC: f64 = 150.0;
    pub const VMAX: f64 = 340.0;
    pub const COAST: f64 = 0.06;
    pub const TURN: f64 = 270.0;
    pub const LOSE: f64 = 1.4;
    pub const FUSE: f64 = 7.0;
}
/// `DECOY`: a decoy is dropped as a missile closes inside R1 and again inside R2; each draws it off with chance P.
pub mod decoy {
    pub const R1: f64 = 350.0;
    pub const R2: f64 = 150.0;
    pub const P: f64 = 0.45;
}

/// A missile in flight (`b`): position, velocity, target id, age, speed, the decoy stage passed (`b.dc`).
#[derive(Clone, Debug, PartialEq)]
pub struct Aam {
    pub p: Vector3,
    pub v: Vector3,
    pub tgt: Option<usize>,
    pub age: f64,
    pub spd: f64,
    /// `b.dc || 0`
    pub dc: Option<f64>,
}

/// The target as the missile reads it (`b.tgt`: `p`, `v`, `dead`, `dying`, `gone`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AamTarget {
    pub p: Vector3,
    pub v: Vector3,
    pub dead: bool,
    pub dying: bool,
    pub gone: bool,
}

/// The unit's decoy store (`u.decoys`, `u.flares`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decoys {
    pub decoys: f64,
    /// `u.flares || 0`
    pub flares: Option<f64>,
}

/// `decoyCheck(b, u, rnd)`: `tgt_p` is `b.tgt.p` (read only when `b.tgt` is set). Returns true when a decoy was
/// dropped.
// `!(u.decoys > 0)`: NaN decoys count as none, as in the JS
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn decoy_check(b: &mut Aam, tgt_p: Option<Vector3>, u: Option<&mut Decoys>, rnd: &mut dyn FnMut() -> f64) -> bool {
    let Some(u) = u else { return false };
    if b.tgt.is_none() || !(u.decoys > 0.0) {
        return false;
    }
    let d = tgt_p.expect("decoyCheck: the target's position").distance_to(b.p);
    let stage = if d < decoy::R2 {
        2.0
    } else if d < decoy::R1 {
        1.0
    } else {
        0.0
    };
    let dc = match b.dc {
        Some(x) if crate::truthy(x) => x,
        _ => 0.0,
    };
    if stage <= dc {
        return false;
    }
    b.dc = Some(stage);
    u.decoys -= 1.0;
    u.flares = Some(
        match u.flares {
            Some(x) if crate::truthy(x) => x,
            _ => 0.0,
        } + 1.0,
    );
    if rnd() < decoy::P {
        b.tgt = None;
    }
    true
}

/// `homeAAM(b, dt)`: `t` is the target's state when `b.tgt` is set.
pub fn home_aam(b: &mut Aam, t: Option<AamTarget>, dt: f64) {
    b.age += dt;
    b.spd = if b.age < aam::BOOST { min(aam::VMAX, b.spd + aam::ACC * dt) } else { b.spd * (1.0 - aam::COAST * dt) };
    match t {
        Some(t) if b.tgt.is_some() && !t.dead && !t.dying && !t.gone => {
            let d = t.p.distance_to(b.p);
            let tgo = d / max(60.0, b.spd - t.v.dot(t.p.sub(b.p).normalize()));
            let gd = t.p.add_scaled_vector(t.v, min(3.0, tgo)).sub(b.p).normalize();
            let mut cur = b.v.normalize();
            let ang = m::acos(min(1.0, cur.dot(gd)));
            let max_t = aam::TURN / max(50.0, b.spd) * dt;
            if ang > 1e-4 {
                cur = cur.lerp(gd, min(1.0, max_t / ang)).normalize();
            }
            b.v = cur.multiply_scalar(b.spd);
            if ang > aam::LOSE && d < 120.0 {
                b.tgt = None;
            }
        }
        _ => b.v = b.v.set_length(b.spd),
    }
}
