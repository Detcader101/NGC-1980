//! What the soldier asks of the world: one small trait, implemented by the program (on its ground and collision), by
//! the arena's session and by the test worlds ([`BoxWorld`]).
//!
//! The frame is the program's: metres, Y up; a heading (yaw) of 0 faces -Z, + turns to the left.

use crate::data;

/// A capsule: the segment `a`-`b` swept by a sphere of radius `r`. Standing and crouched the segment is vertical;
/// prone it is horizontal along the body; the lean's head check is a sphere (`a == b`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub r: f64,
}

/// A penetration: push the body by `depth` along `normal` (horizontal, unit length, pointing out of the solid).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub normal: [f64; 2],
    pub depth: f64,
}

/// A surface under him that moves (a ship's deck, a landing craft): its velocity at his feet and its turn rate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Carrier {
    /// The deck's velocity at the point he stands on (m/s), rotation included.
    pub v: [f64; 3],
    /// Its heading's rate (rad/s, + to the left): he turns with it.
    pub yaw_rate: f64,
}

/// An edge he can vault: where his feet go and how high it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VaultEdge {
    /// The top's height above his feet (m).
    pub height: f64,
    /// The top's world height (m).
    pub top: f64,
    /// Where his feet land (x, y, z).
    pub land: [f64; 3],
    /// Over (the far side drops) or onto (the top goes on).
    pub over: bool,
}

/// The ground's kind under his feet (the source's η of the Pandolf equation, and the step's sound).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Grass,
    Dirt,
    Sand,
    Mud,
    Rock,
    Concrete,
    Metal,
    Wood,
    Water,
}

impl Surface {
    /// The source's terrain factor η (soldier.data.json `ETA`).
    pub fn eta(self) -> f64 {
        match self {
            Surface::Concrete | Surface::Metal | Surface::Wood => 1.0,
            Surface::Dirt => 1.1,
            Surface::Grass => data::ETA_GRASS,
            Surface::Rock => 1.25,
            Surface::Mud => 1.8,
            Surface::Sand => 2.1,
            Surface::Water => 1.8,
        }
    }
}

/// The world as the soldier sees it. Only `floor` and `push_out` are required; the rest have answers that make an
/// open, dry, still world.
pub trait SoldierWorld {
    /// The height his feet would stand on at (x, z), coming from feet at height `y`, if he can step up to `y + step`:
    /// the highest walkable top at or below `y + step`. `f64::INFINITY`: the ground there rises higher than the step
    /// (a bank, a ditch's wall: it blocks like a wall). `f64::NEG_INFINITY`: nothing under him (the void, the sea's
    /// bottom out of reach). The old walker's `floor` protocol, without its `tall`.
    fn floor(&mut self, x: f64, z: f64, y: f64, step: f64) -> f64;
    /// The deepest penetration of the capsule into anything solid other than the floor (walls, crates, vehicles,
    /// trees, ceilings), or `None`. Called a few times a tick: keep it cheap.
    fn push_out(&mut self, c: &Capsule) -> Option<Contact>;
    /// How much clear height there is above (x, y, z), up to `max` (a ceiling, an overhang, a vehicle's belly).
    fn headroom(&mut self, _x: f64, _y: f64, _z: f64, max: f64) -> f64 {
        max
    }
    /// Water's depth at (x, z) (m above the bottom; 0 dry).
    fn water_depth(&mut self, _x: f64, _z: f64) -> f64 {
        0.0
    }
    /// The surface's kind at (x, z).
    fn surface(&mut self, _x: f64, _z: f64) -> Surface {
        Surface::Grass
    }
    /// Is there something to rest the weapon on in front of the eye along `yaw` (a sill, a wall's top)?
    fn rest_at(&mut self, _eye: [f64; 3], _yaw: f64) -> bool {
        false
    }
    /// The moving surface under his feet at (x, y, z), if any (job 6 tests the ALBATROSS's deck through it).
    fn carrier(&mut self, _x: f64, _y: f64, _z: f64) -> Option<Carrier> {
        None
    }
    /// The edge in front of him that he could vault, from feet at `at` facing `yaw` (forward = (-sin, -cos)). The
    /// default probes with [`floor`](Self::floor) and [`push_out`](Self::push_out) ([`probe_vault`]); a world with
    /// better knowledge may answer itself.
    fn vault_edge(&mut self, at: [f64; 3], yaw: f64) -> Option<VaultEdge> {
        probe_vault(self, at, yaw)
    }
}

/// The standing capsule at feet `p` for a body of height `h`: its bottom sphere starts above the step-up height (the
/// floor query owns everything lower: kerbs, stairs and slopes are walked, not pushed against).
pub fn upright(p: [f64; 3], h: f64) -> Capsule {
    let r = data::RADIUS;
    let lo = p[1] + data::STEP_UP + r;
    let hi = (p[1] + h - r).max(lo);
    Capsule { a: [p[0], lo, p[2]], b: [p[0], hi, p[2]], r }
}

/// The prone capsule at root `p` heading `yaw`.
pub fn prone_capsule(p: [f64; 3], yaw: f64) -> Capsule {
    let (fx, fz) = (-ngc_core::jsmath::sin(yaw), -ngc_core::jsmath::cos(yaw));
    let y = p[1] + data::PRONE_R + 0.02;
    Capsule {
        a: [p[0] + fx * data::PRONE_HEAD, y, p[2] + fz * data::PRONE_HEAD],
        b: [p[0] - fx * data::PRONE_FEET, y, p[2] - fz * data::PRONE_FEET],
        r: data::PRONE_R,
    }
}

/// The default vault probe: samples ahead of the body every 5 cm.
///
/// The near face is the first sample within [`data::VAULT_REACH`] of the capsule's front whose floor (reached from the
/// feet with a step of [`data::VAULT_MAX_H`] + 5 cm) is higher than a step; a floor higher than the vault (INFINITY) or
/// a top over 1.1 m is no vault. From the face on, the top is followed for at most [`data::VAULT_MAX_DEPTH`]: where it
/// drops by more than [`data::VAULT_DROP`] he goes over and lands beyond; if it does not drop he climbs onto it. The
/// landing must hold his standing capsule (or a crouched one onto a ledge under a roof) and lie no more than
/// [`data::VAULT_FALL_MAX`] below the top.
pub fn probe_vault<W: SoldierWorld + ?Sized>(w: &mut W, at: [f64; 3], yaw: f64) -> Option<VaultEdge> {
    let (fx, fz) = (-ngc_core::jsmath::sin(yaw), -ngc_core::jsmath::cos(yaw));
    let pt = |d: f64| (at[0] + fx * d, at[2] + fz * d);
    let r = data::RADIUS;
    let mut face = None;
    let mut d = 0.05;
    while d <= r + data::VAULT_REACH + 1e-9 {
        let (x, z) = pt(d);
        let f = w.floor(x, z, at[1], data::VAULT_MAX_H + 0.05);
        if f == f64::INFINITY {
            return None;
        }
        if f > at[1] + data::STEP_UP {
            face = Some((d, f));
            break;
        }
        d += 0.05;
    }
    let (d0, top) = face?;
    let height = top - at[1];
    if height > data::VAULT_MAX_H + 1e-9 {
        return None;
    }
    // room for a man going over: a crouched body's clearance above the top at the face
    let (x0, z0) = pt(d0);
    if w.headroom(x0, top, z0, 1.0) < 0.9 {
        return None;
    }
    let mut over_at = None;
    let mut d = d0 + 0.05;
    while d <= d0 + data::VAULT_MAX_DEPTH + 0.05 + 1e-9 {
        let (x, z) = pt(d);
        let f = w.floor(x, z, top, 0.05);
        if f == f64::INFINITY {
            return None; // a higher wall behind the edge
        }
        if f < top - data::VAULT_DROP {
            over_at = Some(d);
            break;
        }
        d += 0.05;
    }
    let (land_d, over) = match over_at {
        Some(d) => (d + r + 0.05, true),
        None => (d0 + r + 0.05, false),
    };
    let (lx, lz) = pt(land_d);
    let ly = w.floor(lx, lz, top, 0.05);
    if !ly.is_finite() || ly < top - data::VAULT_FALL_MAX {
        return None;
    }
    let land = [lx, ly, lz];
    let room = w.headroom(lx, ly, lz, data::HEIGHT[0]);
    let h = if room >= data::HEIGHT[0] { data::HEIGHT[0] } else { data::HEIGHT[1] };
    if room < data::HEIGHT[1] || w.push_out(&upright(land, h)).is_some() {
        return None;
    }
    Some(VaultEdge { height, top, land, over })
}

// ---- a world of boxes on a height field, for the tests, the trace and the arena's test rooms ----------------------

/// An axis-aligned box (min, max corners).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// The ground as a function and a list of boxes. Boxes whose top he can step onto are floors; the rest are walls
/// (and ceilings, when their bottom is above his feet).
pub struct BoxWorld {
    pub ground: fn(f64, f64) -> f64,
    pub blocks: Vec<Block>,
    pub water: fn(f64, f64) -> f64,
    /// A deck moving at this velocity covers x in `deck.0` (job 6 tests; the frame rule is here).
    pub deck: Option<([f64; 2], Carrier)>,
}

fn flat(_: f64, _: f64) -> f64 {
    0.0
}

impl Default for BoxWorld {
    fn default() -> Self {
        Self { ground: flat, blocks: Vec::new(), water: flat, deck: None }
    }
}

impl BoxWorld {
    pub fn flat() -> Self {
        Self::default()
    }
    pub fn with(mut self, min: [f64; 3], max: [f64; 3]) -> Self {
        self.blocks.push(Block { min, max });
        self
    }
}

/// The squared horizontal distance from (x, z) to the box's footprint and the nearest point on it.
fn foot_dist(b: &Block, x: f64, z: f64) -> (f64, f64, f64) {
    let cx = x.clamp(b.min[0], b.max[0]);
    let cz = z.clamp(b.min[2], b.max[2]);
    let (dx, dz) = (x - cx, z - cz);
    (dx * dx + dz * dz, cx, cz)
}

impl SoldierWorld for BoxWorld {
    fn floor(&mut self, x: f64, z: f64, y: f64, step: f64) -> f64 {
        let g = (self.ground)(x, z);
        if g > y + step {
            return f64::INFINITY;
        }
        let mut best = g;
        for b in &self.blocks {
            if x >= b.min[0] && x <= b.max[0] && z >= b.min[2] && z <= b.max[2] {
                if b.max[1] <= y + step {
                    best = best.max(b.max[1]);
                } else if b.min[1] <= y + step {
                    return f64::INFINITY;
                }
            }
        }
        best
    }
    fn push_out(&mut self, c: &Capsule) -> Option<Contact> {
        let mut worst: Option<Contact> = None;
        // the capsule as spheres along its segment (5 cm apart at most): exact enough for boxes
        let len = ((c.b[0] - c.a[0]).powi(2) + (c.b[1] - c.a[1]).powi(2) + (c.b[2] - c.a[2]).powi(2)).sqrt();
        let n = ((len / 0.05).ceil() as usize).max(1);
        for b in &self.blocks {
            for i in 0..=n {
                let t = i as f64 / n as f64;
                let p =
                    [c.a[0] + (c.b[0] - c.a[0]) * t, c.a[1] + (c.b[1] - c.a[1]) * t, c.a[2] + (c.b[2] - c.a[2]) * t];
                // vertical overlap of the sphere with the box
                let cy = p[1].clamp(b.min[1], b.max[1]);
                let dy = p[1] - cy;
                if dy.abs() >= c.r {
                    continue;
                }
                let (d2, cx, cz) = foot_dist(b, p[0], p[2]);
                let rr = c.r * c.r - dy * dy;
                if d2 >= rr {
                    continue;
                }
                let reach = rr.sqrt();
                let contact = if d2 > 1e-12 {
                    let d = d2.sqrt();
                    Contact { normal: [(p[0] - cx) / d, (p[2] - cz) / d], depth: reach - d }
                } else {
                    // the centre inside the footprint: out through the nearest side
                    let sides = [
                        (p[0] - b.min[0], [-1.0, 0.0]),
                        (b.max[0] - p[0], [1.0, 0.0]),
                        (p[2] - b.min[2], [0.0, -1.0]),
                        (b.max[2] - p[2], [0.0, 1.0]),
                    ];
                    let (d, nrm) =
                        sides.into_iter().fold((f64::INFINITY, [0.0, 0.0]), |a, s| if s.0 < a.0 { s } else { a });
                    Contact { normal: nrm, depth: d + reach }
                };
                if worst.is_none_or(|w| contact.depth > w.depth) {
                    worst = Some(contact);
                }
            }
        }
        worst
    }
    fn headroom(&mut self, x: f64, y: f64, z: f64, max: f64) -> f64 {
        let mut room = max;
        for b in &self.blocks {
            if x >= b.min[0] - data::RADIUS * 0.5
                && x <= b.max[0] + data::RADIUS * 0.5
                && z >= b.min[2] - data::RADIUS * 0.5
                && z <= b.max[2] + data::RADIUS * 0.5
                && b.min[1] > y + 0.05
            {
                room = room.min(b.min[1] - y);
            }
        }
        room
    }
    fn water_depth(&mut self, x: f64, z: f64) -> f64 {
        (self.water)(x, z)
    }
    fn carrier(&mut self, x: f64, _y: f64, _z: f64) -> Option<Carrier> {
        self.deck.filter(|(r, _)| x >= r[0] && x <= r[1]).map(|(_, c)| c)
    }
}
