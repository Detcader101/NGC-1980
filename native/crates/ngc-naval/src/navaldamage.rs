//! `game/js/units/naval/navaldamage.js`: the game-level component damage of boats and ships (the LCM-8, the carriers,
//! the enemy ships): propulsion (a plant per engine room), steering (the rudder can jam), flooding (three
//! compartments, pumps on the ship's power, list / trim / settle, sinking past the reserve buoyancy) and fires (they
//! grow, burn the plants near them, damage control puts them out).
//!
//! Frame: x starboard, y up from the waterline, z aft (bow at -z). The dice are the caller's (`rng = Math.random` in
//! the JS: the war's generator, a bench's seeded one); every draw is taken in the JS order.

use ngc_core::jsmath;
use ngc_war::dice::Dice;

/// `SHIP_SPECS[...]`: length, beam, the plants' (x, z), the water fraction that sinks her, the pumps (fraction / s),
/// the fire factor, where the steering gear is (z), the draft.
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipSpec {
    pub L: f64,
    pub B: f64,
    pub plants: &'static [[f64; 2]],
    pub reserve: f64,
    pub pump: f64,
    pub fire_k: f64,
    pub steer_z: f64,
    pub draft: f64,
}

pub const LCM8: ShipSpec = ShipSpec {
    L: 22.4,
    B: 6.4,
    plants: &[[-1.2, 8.5], [1.2, 8.5]],
    reserve: 0.55,
    pump: 0.004,
    fire_k: 0.5,
    steer_z: 10.8,
    draft: 1.5,
};
pub const CARRIER: ShipSpec = ShipSpec {
    L: 260.0,
    B: 38.0,
    plants: &[[-6.0, 30.0], [6.0, 30.0], [-6.0, 60.0], [6.0, 60.0]],
    reserve: 0.6,
    pump: 0.003,
    fire_k: 0.35,
    steer_z: 125.0,
    draft: 11.0,
};
pub const SHIP: ShipSpec = ShipSpec {
    L: 180.0,
    B: 25.0,
    plants: &[[-4.0, 25.0], [4.0, 25.0]],
    reserve: 0.5,
    pump: 0.003,
    fire_k: 0.3,
    steer_z: 85.0,
    draft: 8.0,
};
/// `SHIP_SPECS`, in the JS's key order.
pub const SHIP_SPECS: [(&str, ShipSpec); 3] = [("lcm8", LCM8), ("carrier", CARRIER), ("ship", SHIP)];
pub fn ship_spec(name: &str) -> Option<ShipSpec> {
    SHIP_SPECS.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// navaldamage.js's own `clamp` (`v < a ? a : v > b ? b : v`: a NaN passes through).
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

/// A hull compartment: forward, amidships, aft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Compartment {
    pub id: &'static str,
    pub z0: f64,
    pub z1: f64,
    pub water: f64,
    pub hole: f64,
    pub side: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire {
    pub x: f64,
    pub z: f64,
    pub k: f64,
    pub t: f64,
}

/// What happened (`{ e: ... }`), for the feed.
#[derive(Clone, Debug, PartialEq)]
pub enum DmgEvent {
    PlantOut(usize),
    RudderJam(f64),
    Holed(&'static str),
    Fire([f64; 2]),
    Sinking,
    FireOut,
}

/// `createShipDamage(spec, rng)`: the model with its state (`N.state`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShipDamage {
    pub spec: ShipSpec,
    pub plants: Vec<f64>,
    pub steering: f64,
    pub jam_dir: f64,
    pub comp: [Compartment; 3],
    pub fires: Vec<Fire>,
    pub sunk: bool,
    pub speed_k: f64,
    pub steer_k: f64,
    pub jam: f64,
    pub list: f64,
    pub trim: f64,
    pub settle: f64,
    pub events: Vec<DmgEvent>,
}

impl ShipDamage {
    pub fn new(spec: ShipSpec) -> ShipDamage {
        let s = spec;
        let c = |id, z0, z1| Compartment { id, z0, z1, water: 0.0, hole: 0.0, side: 0.0 };
        ShipDamage {
            spec,
            plants: s.plants.iter().map(|_| 1.0).collect(),
            steering: 1.0,
            jam_dir: 0.0,
            comp: [c("fwd", -s.L / 2.0, -s.L / 6.0), c("mid", -s.L / 6.0, s.L / 6.0), c("aft", s.L / 6.0, s.L / 2.0)],
            fires: Vec::new(),
            sunk: false,
            speed_k: 1.0,
            steer_k: 1.0,
            jam: 0.0,
            list: 0.0,
            trim: 0.0,
            settle: 0.0,
            events: Vec::new(),
        }
    }

    /// `N.hit(amount, at)`: `at` the local [x, y, z] (`None`: a random place on the hull). Returns the part.
    pub fn hit(&mut self, amount: f64, at: Option<[f64; 3]>, rng: &mut dyn Dice) -> String {
        let s = self.spec;
        let p = match at {
            Some(p) => p,
            None => {
                let x = (rng.random() - 0.5) * s.B;
                let y = rng.random() * 2.0 - 0.5;
                let z = (rng.random() - 0.5) * s.L;
                [x, y, z]
            }
        };
        // propulsion: the nearest plant within reach
        let (mut bi, mut bd) = (-1isize, 1e9);
        for (i, [x, z]) in s.plants.iter().enumerate() {
            let d = jsmath::hypot2(p[0] - x, p[2] - z);
            if d < bd {
                bd = d;
                bi = i as isize;
            }
        }
        let reach = jsmath::max(2.5, s.L * 0.06);
        let mut part = String::from("hull");
        if bi >= 0 && bd < reach {
            let bi = bi as usize;
            self.plants[bi] = jsmath::max(0.0, self.plants[bi] - amount * (1.2 + rng.random()));
            part = format!("plant{bi}");
            if self.plants[bi] <= 0.0 {
                self.events.push(DmgEvent::PlantOut(bi));
            }
        } else if (p[2] - s.steer_z).abs() < reach {
            self.steering = jsmath::max(0.0, self.steering - amount * (1.2 + rng.random()));
            part = "steering".into();
            if self.steering <= 0.0 && self.jam_dir == 0.0 {
                self.jam_dir = if rng.random() < 0.5 { -1.0 } else { 1.0 };
                self.events.push(DmgEvent::RudderJam(self.jam_dir));
            }
        }
        // below the waterline (a heavy hit), or a heavy hit near it: a hole in that compartment
        if (p[1] < 0.6 && amount >= 0.06) || rng.random() < amount * 0.5 {
            let ci = self.comp.iter().position(|c| p[2] >= c.z0 && p[2] <= c.z1).unwrap_or(1);
            let c = &mut self.comp[ci];
            c.hole = jsmath::min(1.0, c.hole + amount * (0.6 + rng.random()));
            // Math.sign(p[0] || 1): a zero or NaN x counts as starboard
            let sx = if p[0] == 0.0 || p[0].is_nan() { 1.0 } else { p[0] };
            c.side += jsmath::sign(sx) * amount;
            if part == "hull" {
                part = format!("hull-{}", c.id);
            }
            self.events.push(DmgEvent::Holed(c.id));
        }
        // fire
        if rng.random() < amount * 2.5 * s.fire_k && self.fires.len() < 6 {
            self.fires.push(Fire { x: p[0], z: p[2], k: 0.3, t: 0.0 });
            self.events.push(DmgEvent::Fire([p[0], p[2]]));
        }
        part
    }

    /// `N.update(dt)`: the events since the last update, plus what this one found.
    pub fn update(&mut self, dt: f64, rng: &mut dyn Dice) -> Vec<DmgEvent> {
        let s = self.spec;
        let n = s.plants.len() as f64;
        let mut out = std::mem::take(&mut self.events);
        if self.sunk {
            return out;
        }
        // flooding: water in through the holes, the pumps out; the total against the reserve buoyancy
        let (mut water, mut w_side, mut w_trim) = (0.0, 0.0, 0.0);
        let pumps = s.pump * jsmath::max(0.3, self.plants.iter().fold(0.0, |a, b| a + b) / n); // the pumps on the ship's power
        for c in self.comp.iter_mut() {
            c.water = clamp(c.water + (c.hole * 0.02 - pumps) * dt, 0.0, 1.0);
            water += c.water / 3.0;
            let side = if c.side == 0.0 || c.side.is_nan() { 0.0 } else { c.side };
            w_side += c.water * jsmath::sign(side) / 3.0;
            w_trim += c.water
                * (if c.id == "fwd" {
                    -1.0
                } else if c.id == "aft" {
                    1.0
                } else {
                    0.0
                })
                / 3.0;
        }
        self.settle = water / s.reserve * s.draft * 0.6; // m deeper
        self.list = clamp(w_side / s.reserve * 0.25, -0.35, 0.35); // rad, toward the holed side
        self.trim = clamp(w_trim / s.reserve * 0.12, -0.15, 0.15); // rad, by the bow (-) or stern (+)
        if water >= s.reserve && !self.sunk {
            self.sunk = true;
            out.push(DmgEvent::Sinking);
        }
        // fires: grow, burn the plants near them, and damage control (better odds with fewer burning)
        let mut i = self.fires.len();
        while i > 0 {
            i -= 1;
            let f = &mut self.fires[i];
            f.t += dt;
            f.k = jsmath::min(1.0, f.k + 0.01 * dt);
            let f = *f;
            for (j, [x, z]) in s.plants.iter().enumerate() {
                if jsmath::hypot2(f.x - x, f.z - z) < s.L * 0.08 {
                    self.plants[j] = jsmath::max(0.0, self.plants[j] - 0.004 * f.k * dt);
                }
            }
            if rng.random() < dt * 0.05 / self.fires.len() as f64 {
                self.fires.remove(i);
                out.push(DmgEvent::FireOut);
            }
        }
        let live =
            self.plants.iter().fold(0.0, |a, &b| a + if b > 0.05 { if b > 0.5 { 1.0 } else { 0.6 } } else { 0.0 }) / n;
        self.speed_k = if n == 1.0 {
            live
        } else if live >= 1.0 {
            1.0
        } else if live > 0.0 {
            0.35 + 0.5 * live
        } else {
            0.0
        }; // twin screws: one gone ~60 %
        self.speed_k *= 1.0 - clamp(water / s.reserve, 0.0, 1.0) * 0.5; // a heavy, flooded hull is slow
        self.steer_k = if self.steering > 0.5 {
            1.0
        } else if self.steering > 0.0 {
            0.4
        } else if n > 1.0 && live > 0.5 {
            0.25
        } else {
            0.0
        }; // twin screws steer on the engines
        self.jam = if self.steering <= 0.0 { self.jam_dir } else { 0.0 };
        out
    }

    /// `N.damaged()`.
    pub fn damaged(&self) -> bool {
        self.plants.iter().any(|&p| p < 1.0)
            || self.steering < 1.0
            || self.comp.iter().any(|c| c.hole > 0.0 || c.water > 0.0)
            || !self.fires.is_empty()
    }

    /// `N.repair()`.
    pub fn repair(&mut self) {
        for p in self.plants.iter_mut() {
            *p = 1.0;
        }
        self.steering = 1.0;
        self.jam_dir = 0.0;
        for c in self.comp.iter_mut() {
            c.hole = 0.0;
            c.water = 0.0;
            c.side = 0.0;
        }
        self.fires.clear();
        self.sunk = false;
    }
}
