//! The component damage core every unit's damage model shares: a port of `game/js/sim/damagecore.js`.
//!
//! A unit's model is a table of components, each with a health 0..1, an exposure weight (how likely a random hit lands
//! on it) and hit zones on the model (capsules in the model frame: x right, y up, -z forward, metres). The unit's own
//! module turns health into effects. `C.hp` is keyed by id in the JS (an object filled in table order): here `hp[i]`
//! is the table's part i. The dice come from the generator the JS captured at creation (`rng`): the port passes it
//! to each call that draws.

use crate::jsmath::{hypot3, max, min};

use crate::dice::Dice;

/// A capsule: `{ a, b?, r? }` (no `b`: a sphere at `a`; no `r`: radius 0).
#[derive(Clone, Debug)]
pub struct HitZone {
    pub a: [f64; 3],
    pub b: Option<[f64; 3]>,
    pub r: Option<f64>,
}

/// One component: `{ id, w, zones }` (the name and the source note are the unit's business).
#[derive(Clone, Debug)]
pub struct Part {
    pub id: String,
    pub w: f64,
    pub zones: Vec<HitZone>,
}

/// What `C.hit(amount, part)` is aimed at.
#[derive(Clone, Copy, Debug)]
pub enum HitAt<'a> {
    /// A part id (an id not in the table falls back to a pick by weight, as `part in C.hp` fails in the JS).
    Id(&'a str),
    /// A model-frame point: the nearest zone's part.
    Point([f64; 3]),
    /// Nothing: by weight.
    Weight,
}

/// distance from p to the capsule's axis minus its radius
fn seg_d(p: &[f64; 3], z: &HitZone) -> f64 {
    let [ax, ay, az] = z.a;
    let [bx, by, bz] = z.b.unwrap_or(z.a);
    let dx = bx - ax;
    let dy = by - ay;
    let dz = bz - az;
    let l = dx * dx + dy * dy + dz * dz;
    let mut t = if l > 0.0 { ((p[0] - ax) * dx + (p[1] - ay) * dy + (p[2] - az) * dz) / l } else { 0.0 };
    t = max(0.0, min(1.0, t));
    // (z.r || 0)
    let r = match z.r {
        Some(r) if r != 0.0 && !r.is_nan() => r,
        _ => 0.0,
    };
    hypot3(p[0] - ax - dx * t, p[1] - ay - dy * t, p[2] - az - dz * t) - r
}

fn centre(z: &HitZone) -> [f64; 3] {
    let b = z.b.unwrap_or(z.a);
    [(z.a[0] + b[0]) / 2.0, (z.a[1] + b[1]) / 2.0, (z.a[2] + b[2]) / 2.0]
}

/// `createComponents(TABLE, rng)`.
#[derive(Clone, Debug)]
pub struct Components {
    pub table: Vec<Part>,
    /// `C.hp`, in table order.
    pub hp: Vec<f64>,
    /// `C.last`: the part the last hit landed on.
    pub last: Option<usize>,
    /// `W`: the sum of the weights.
    pub w: f64,
}

impl Components {
    pub fn new(table: Vec<Part>) -> Components {
        let w = table.iter().fold(0.0, |s, p| s + p.w);
        let n = table.len();
        let mut c = Components { table, hp: vec![0.0; n], last: None, w };
        c.reset();
        c
    }

    /// The index of a part id.
    pub fn index(&self, id: &str) -> Option<usize> {
        self.table.iter().position(|p| p.id == id)
    }

    /// `C.reset()`: every part to full health.
    pub fn reset(&mut self) {
        self.hp.fill(1.0);
    }

    /// `C.pick()`: a part by weight.
    pub fn pick(&self, rng: &mut dyn Dice) -> usize {
        let mut r = rng.random() * self.w;
        for (i, p) in self.table.iter().enumerate() {
            r -= p.w;
            if r <= 0.0 {
                return i;
            }
        }
        self.table.len() - 1
    }

    /// `C.zoneOf(point)`: the part whose zone is nearest (by weight when no part has a zone).
    pub fn zone_of(&self, pt: &[f64; 3], rng: &mut dyn Dice) -> usize {
        let mut best = None;
        let mut bd = f64::INFINITY;
        for (i, p) in self.table.iter().enumerate() {
            for z in &p.zones {
                let d = seg_d(pt, z);
                if d < bd {
                    bd = d;
                    best = Some(i);
                }
            }
        }
        best.unwrap_or_else(|| self.pick(rng))
    }

    /// `C.hit(amount, part)`: damage = amount x (0.7..1.3); the part hit.
    pub fn hit(&mut self, amount: f64, part: HitAt, rng: &mut dyn Dice) -> usize {
        let id = match part {
            HitAt::Point(p) => self.zone_of(&p, rng),
            HitAt::Id(s) => match self.index(s) {
                Some(i) if !s.is_empty() => i,
                _ => self.pick(rng),
            },
            HitAt::Weight => self.pick(rng),
        };
        self.hp[id] = max(0.0, self.hp[id] - amount * (0.7 + rng.random() * 0.6));
        self.last = Some(id);
        id
    }

    /// `C.burst(dir, power, n)`: fragments from an air burst or a near miss; parts facing it are hit more.
    pub fn burst(&mut self, dir: &[f64; 3], power: f64, n: u32, rng: &mut dyn Dice) -> Vec<usize> {
        let mut out = Vec::new();
        let ws: Vec<f64> = self
            .table
            .iter()
            .map(|p| {
                let mut f = 0.35;
                for z in &p.zones {
                    let c = centre(z);
                    let mut l = hypot3(c[0], c[1], c[2]);
                    if l == 0.0 || l.is_nan() {
                        l = 1.0;
                    }
                    f = max(f, 0.35 + max(0.0, (c[0] * dir[0] + c[1] * dir[1] + c[2] * dir[2]) / l));
                }
                p.w * f
            })
            .collect();
        let s = ws.iter().fold(0.0, |a, b| a + b);
        for _ in 0..n {
            let mut r = rng.random() * s;
            let mut id = 0;
            for (j, wj) in ws.iter().enumerate() {
                r -= wj;
                if r <= 0.0 {
                    id = j;
                    break;
                }
            }
            let amount = power * (0.5 + rng.random() * 0.6);
            let pid = self.table[id].id.clone();
            out.push(self.hit(amount, HitAt::Id(&pid), rng));
        }
        out
    }

    /// `C.damaged()`.
    pub fn damaged(&self) -> bool {
        self.hp.iter().any(|&h| h < 0.98)
    }

    /// `C.worst()`: the first part of the lowest health.
    pub fn worst(&self) -> Option<usize> {
        let mut w: Option<usize> = None;
        for i in 0..self.table.len() {
            if w.is_none_or(|w| self.hp[i] < self.hp[w]) {
                w = Some(i);
            }
        }
        w
    }

    /// `C.repair(k, floor)`: add k to every part, and raise every part to at least floor.
    pub fn repair(&mut self, k: f64, floor: f64) {
        for h in &mut self.hp {
            *h = min(1.0, max(floor, *h + k));
        }
    }
}
