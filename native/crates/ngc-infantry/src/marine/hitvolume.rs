//! Exact groundwar/marine.js hit queries over an owned body snapshot; no model or renderer required.
use super::{constants, seg_capsule, seg_cyl};
use ngc_core::jsmath as m;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyStance {
    Stand,
    Crouch,
    Prone,
}
impl BodyStance {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stand => "stand",
            Self::Crouch => "crouch",
            Self::Prone => "prone",
        }
    }
    fn from_source(s: &str) -> Self {
        match s {
            "stand" => Self::Stand,
            "crouch" => Self::Crouch,
            "prone" => Self::Prone,
            _ => panic!("unknown source Marine stance {s}"),
        }
    }
}
/// Only fields read by M.height/M.segHit/partAt. `stance_t` retains real NaN through a thread copy.
/// Source alive/evac/side/held-patient filtering and nearest-world-hit ordering remain the caller's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitVolume {
    pub position: [f64; 3],
    pub yaw: f64,
    pub stance_from: BodyStance,
    pub stance_to: BodyStance,
    pub stance_t: f64,
    pub able: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentHit {
    pub t: f64,
    pub point: [f64; 3],
    pub part: &'static str,
}
impl HitVolume {
    /// Stance names are the same three required by Marine's existing height query.
    pub fn new(position: [f64; 3], yaw: f64, stance_from: &str, stance_to: &str, stance_t: f64, able: bool) -> Self {
        Self {
            position,
            yaw,
            stance_from: BodyStance::from_source(stance_from),
            stance_to: BodyStance::from_source(stance_to),
            stance_t,
            able,
        }
    }
    pub fn height(&self) -> f64 {
        let k = if self.stance_t < 1.0 { self.stance_t } else { 1.0 };
        let h = &constants()["H"];
        let from = h[self.stance_from.as_str()].as_f64().unwrap();
        let to = h[self.stance_to.as_str()].as_f64().unwrap();
        from + (to - from) * k
    }
    /// Source segment entry parameter, or -1 on a miss. Use the free seg_hit for an infinity sentinel.
    pub fn seg_hit(&self, a: [f64; 3], b: [f64; 3], pad: f64) -> f64 {
        let x = self.position[0];
        let y = self.position[1];
        let z = self.position[2];
        if (self.stance_to == BodyStance::Prone && self.stance_t > 0.6)
            || (!self.able && self.stance_to != BodyStance::Stand)
        {
            let fx = -m::sin(self.yaw);
            let fz = -m::cos(self.yaw);
            seg_capsule(
                a,
                b,
                [x - fx * 0.9, y + 0.22, z - fz * 0.9],
                [x + fx * 0.9, y + 0.22, z + fz * 0.9],
                0.26 + pad,
            )
        } else {
            seg_cyl(
                a,
                b,
                x,
                z,
                constants()["R"][self.stance_to.as_str()].as_f64().unwrap() + pad,
                y,
                y + self.height() + pad * 0.5,
            )
        }
    }
    pub fn part_at(&self, p: [f64; 3]) -> &'static str {
        let fx = -m::sin(self.yaw);
        let fz = -m::cos(self.yaw);
        let lx = -m::cos(self.yaw);
        let lz = m::sin(self.yaw);
        let dx = p[0] - self.position[0];
        let dz = p[2] - self.position[2];
        let lat = dx * lx + dz * lz;
        let arm = if lat > 0.0 { "armL" } else { "armR" };
        let leg = if lat > 0.0 { "legL" } else { "legR" };
        if self.stance_to == BodyStance::Prone || (!self.able && self.stance_to != BodyStance::Stand) {
            let along = (dx * fx + dz * fz) / 0.9;
            if along > 0.72 {
                "head"
            } else if along > 0.25 {
                if lat.abs() > 0.2 { arm } else { "thorax" }
            } else if along > -0.1 {
                "stomach"
            } else {
                leg
            }
        } else {
            let u = (p[1] - self.position[1]) / self.height();
            if u > 0.87 {
                "head"
            } else if u > 0.62 {
                if lat.abs() > 0.2 { arm } else { "thorax" }
            } else if u > 0.48 {
                "stomach"
            } else {
                leg
            }
        }
    }
    /// Source entry t and the body part at that point. No hit returns None; this changes no simulation.
    pub fn hit(&self, a: [f64; 3], b: [f64; 3], pad: f64) -> Option<SegmentHit> {
        let t = self.seg_hit(a, b, pad);
        if t >= 0.0 {
            let point = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
            Some(SegmentHit { t, point, part: self.part_at(point) })
        } else {
            None
        }
    }
}
/// Same source arithmetic, with the program's requested infinity sentinel for a miss.
pub fn seg_hit(volume: &HitVolume, a: [f64; 3], b: [f64; 3], pad: f64) -> f64 {
    let t = volume.seg_hit(a, b, pad);
    if t >= 0.0 { t } else { f64::INFINITY }
}
