//! units/runaway/hit.js: the HIT-INFO contract (anything that strikes a unit: calibre, mass, velocity, energy,
//! direction, part, point, type, penetration, impulse) and the machines' armour rule. Game-tuned values throughout.

use ngc_core::jsmath::{hypot3, max, min};

fn abs(x: f64) -> f64 {
    x.abs()
}

/// The body parts (`PARTS`).
pub const PARTS: [&str; 8] = ["head", "thorax", "stomach", "armL", "armR", "legL", "legR", "weapon"];

/// A round's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitType {
    Ball,
    Ap,
    Heat,
    Frag,
    Blast,
    Coil,
}
impl HitType {
    pub fn parse(s: &str) -> HitType {
        match s {
            "ap" => HitType::Ap,
            "heat" => HitType::Heat,
            "frag" => HitType::Frag,
            "blast" => HitType::Blast,
            "coil" => HitType::Coil,
            _ => HitType::Ball,
        }
    }
}

/// `normalizeHit(o)`'s result.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub calibre: f64,
    pub mass: f64,
    pub velocity: f64,
    pub energy: f64,
    pub direction: [f64; 3],
    pub part: Option<String>,
    pub point: Option<[f64; 3]>,
    pub ty: HitType,
    pub pen: f64,
    pub impulse: f64,
    pub side: u8,
    pub weapon: String,
    pub src: Option<u64>,
}

/// What a shooter hands in (`normalizeHit`'s accepted fields; `None` = absent).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HitIn {
    pub calibre: Option<f64>,
    pub mass: Option<f64>,
    pub velocity: Option<f64>,
    pub energy: Option<f64>,
    pub direction: Option<[f64; 3]>,
    pub vel: Option<[f64; 3]>,
    pub part: Option<String>,
    pub point: Option<[f64; 3]>,
    pub ty: Option<HitType>,
    pub pen: Option<f64>,
    pub impulse: Option<f64>,
    pub side: Option<u8>,
    pub weapon: Option<String>,
    pub src: Option<u64>,
}

#[inline]
fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}
/// `len(v)`: `Math.hypot(...) || 1`.
fn len(v: [f64; 3]) -> f64 {
    let l = hypot3(v[0], v[1], v[2]);
    if truthy(l) { l } else { 1.0 }
}

/// `normalizeHit(o)` (= `makeHit`): everything not given is derived.
pub fn normalize_hit(o: &HitIn) -> Hit {
    let mut h = Hit {
        calibre: o.calibre.unwrap_or(0.0),
        mass: o.mass.unwrap_or(0.0),
        velocity: o.velocity.unwrap_or(0.0),
        energy: o.energy.unwrap_or(0.0),
        direction: [0.0; 3],
        part: o.part.clone(),
        point: o.point,
        ty: o.ty.unwrap_or(HitType::Ball),
        pen: f64::NAN,
        impulse: f64::NAN,
        side: o.side.unwrap_or(0),
        weapon: o.weapon.clone().unwrap_or_default(),
        src: o.src,
    };
    let mut d = o.direction;
    if let Some(v) = o.vel {
        let s = len(v);
        if !truthy(h.velocity) {
            h.velocity = s;
        }
        if d.is_none() {
            d = Some([v[0] / s, v[1] / s, v[2] / s]);
        }
    }
    let d = d.unwrap_or([0.0, 0.0, -1.0]);
    let l = len(d);
    h.direction = [d[0] / l, d[1] / l, d[2] / l];
    if !truthy(h.energy) {
        h.energy = 0.5 * h.mass * h.velocity * h.velocity;
    }
    h.impulse = o.impulse.unwrap_or(h.mass * h.velocity);
    h.pen = match o.pen {
        Some(p) => p,
        None => estimate_pen(&h, None),
    };
    h
}

/// `estimatePen(h)`: a GAME-TUNED penetration when the shooter gave none. `given`: `h.pen` as the JS reads it for HEAT.
pub fn estimate_pen(h: &Hit, given: Option<f64>) -> f64 {
    match h.ty {
        HitType::Heat => given.unwrap_or(300.0),
        HitType::Blast => 0.0,
        _ => {
            let d = max(1.0, h.calibre);
            let ed = h.energy / (d * d);
            let k = match h.ty {
                HitType::Ap => 0.24,
                HitType::Frag => 0.08,
                HitType::Coil => 0.3,
                _ => 0.14,
            };
            k * ed
        }
    }
}

/// `armourTest(h, mmRHA, normal)`: (residual energy fraction, defeated, the effective thickness).
pub fn armour_test(h: &Hit, mm: f64, normal: Option<[f64; 3]>) -> (f64, bool, f64) {
    let mut t = mm;
    if let Some(n) = normal {
        let c = abs(h.direction[0] * n[0] + h.direction[1] * n[1] + h.direction[2] * n[2]);
        t = mm / max(0.25, c);
    }
    if t <= 0.0 {
        return (1.0, true, t);
    }
    let r = h.pen / t;
    if r >= 1.0 {
        return (min(1.0, 0.35 + 0.65 * (r - 1.0) / r), true, t);
    }
    (max(0.0, (r - 0.6) / 0.4) * 0.15, false, t)
}

/// `machineDamage(h, armourMM, normal, hpPerJ = 1 / 120)`: (dmg, pen, residual, t).
pub fn machine_damage(h: &Hit, armour: f64, normal: Option<[f64; 3]>, hp_per_j: f64) -> (f64, bool, f64, f64) {
    let (residual, defeated, t) = armour_test(h, armour, normal);
    let mut e = h.energy * residual;
    if h.ty == HitType::Heat && defeated {
        e = max(e, 60000.0);
    }
    if h.ty == HitType::Blast {
        e = h.energy * 0.6;
    }
    (e * hp_per_j, defeated, residual, t)
}

/// `resolvePart(hgt, lat, H = 2)`: which part a point hits on an upright biped.
pub fn resolve_part(hgt: f64, lat: f64, hh: f64) -> &'static str {
    let u = hgt / hh;
    if u > 0.88 {
        return "head";
    }
    if u > 0.62 {
        return if abs(lat) > 0.24 { if lat > 0.0 { "armL" } else { "armR" } } else { "thorax" };
    }
    if u > 0.5 {
        return if abs(lat) > 0.26 { if lat > 0.0 { "armL" } else { "armR" } } else { "stomach" };
    }
    if lat > 0.0 { "legL" } else { "legR" }
}

/// `AMMO[id]`: (calibre, mass, velocity, type, pen).
pub fn ammo(id: &str) -> Option<(f64, f64, f64, HitType, Option<f64>)> {
    use HitType::*;
    Some(match id {
        "rifle" => (5.6, 0.004, 900.0, Ball, Some(6.0)),
        "mg" => (7.6, 0.009, 820.0, Ball, Some(9.0)),
        "hmg" => (12.7, 0.045, 850.0, Ap, Some(20.0)),
        "law" => (66.0, 1.0, 150.0, Heat, Some(300.0)),
        "tankgun" => (105.0, 10.0, 1100.0, Heat, Some(400.0)),
        "xm7" => (6.8, 0.009, 900.0, Ap, Some(9.0)),
        "needle" => (4.0, 0.004, 1600.0, Coil, Some(12.0)),
        "coil120" => (30.0, 3.0, 2400.0, Coil, Some(650.0)),
        "mbt120" => (120.0, 5.0, 1500.0, Ap, Some(650.0)),
        "mbt125" => (125.0, 5.0, 1500.0, Ap, Some(600.0)),
        "pd" => (8.0, 0.02, 1100.0, Frag, None),
        _ => return None,
    })
}

/// `hitFromAmmo(id, o)`: `normalizeHit({ ...AMMO[id], weapon: id, ...o })`.
pub fn hit_from_ammo(id: &str, o: &HitIn) -> Hit {
    let (calibre, mass, velocity, ty, pen) = ammo(id).unwrap_or_else(|| panic!("no ammunition {id}"));
    let mut i = o.clone();
    i.calibre = i.calibre.or(Some(calibre));
    i.mass = i.mass.or(Some(mass));
    i.velocity = i.velocity.or(Some(velocity));
    i.ty = i.ty.or(Some(ty));
    i.pen = i.pen.or(pen);
    i.weapon = i.weapon.or(Some(id.into()));
    normalize_hit(&i)
}

impl Hit {
    /// The hit as a shooter's input again: `normalizeHit(h)` on a hit that is already normalised (the sims normalise
    /// what they are handed; the direction is divided by its length once more, as in the JS).
    pub fn as_input(&self) -> HitIn {
        HitIn {
            calibre: Some(self.calibre),
            mass: Some(self.mass),
            velocity: Some(self.velocity),
            energy: Some(self.energy),
            direction: Some(self.direction),
            vel: None,
            part: self.part.clone(),
            point: self.point,
            ty: Some(self.ty),
            pen: if self.pen.is_nan() { None } else { Some(self.pen) },
            impulse: if self.impulse.is_nan() { None } else { Some(self.impulse) },
            side: Some(self.side),
            weapon: Some(self.weapon.clone()),
            src: self.src,
        }
    }
}
