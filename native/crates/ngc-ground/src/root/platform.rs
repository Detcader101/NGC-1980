//! game/js/platform.js: platform-relative motion. Whatever stands or is parked on a ship's deck (a soldier, a jeep, a
//! tank) is carried along kinematically while the ship sails, turns, heaves, pitches and rolls; the frames
//! (`toLocal` / `toWorld` plan view, `toShip` / `fromShip` the full ship frame). Expression by expression.
//!
//! The JS hands `createPlatforms` three functions (`deckY`, `shipAt`, `alive`, optional `subY`) and reads `u.p`,
//! `u.yaw`, `u.att` off the ship objects; here a ship is an id and the host is a [`PlatHost`]. The rider `o`
//! (`{ x, y, z, yaw, plat, loc, carried, ladder }`) is a [`Rider`].

use ngc_core::jsmath;
use ngc_core::three::Vector3;

/// A ship's pose as platform.js reads it: `u.p`, `u.yaw` and (NAVAL's moving ships) `u.att` = (heave, pitch, roll).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShipFrame {
    pub p: Vector3,
    pub yaw: f64,
    pub att: Option<[f64; 3]>,
}

/// `toLocal(u, x, z)` -> [lx, lz] (plan view, yaw only; x starboard, z aft).
pub fn to_local(u: &ShipFrame, x: f64, z: f64) -> [f64; 2] {
    let dx = x - u.p.x;
    let dz = z - u.p.z;
    let c = jsmath::cos(u.yaw);
    let s = jsmath::sin(u.yaw);
    [dx * c - dz * s, dx * s + dz * c]
}
/// `toWorld(u, lx, lz)` -> {x, z}.
pub fn to_world(u: &ShipFrame, lx: f64, lz: f64) -> [f64; 2] {
    let c = jsmath::cos(u.yaw);
    let s = jsmath::sin(u.yaw);
    [u.p.x + lx * c + lz * s, u.p.z - lx * s + lz * c]
}
/// `fromShip(u, lx, ly, lz)`: ship frame -> world; R = Ry(yaw) Rx(pitch) Rz(roll) about the waterline centre lifted by
/// the heave.
pub fn from_ship(u: &ShipFrame, lx: f64, ly: f64, lz: f64) -> Vector3 {
    let (hv, p, r) = match u.att {
        Some(a) => (a[0], a[1], a[2]),
        None => (0.0, 0.0, 0.0),
    };
    let cr = jsmath::cos(r);
    let sr = jsmath::sin(r);
    let cp = jsmath::cos(p);
    let sp = jsmath::sin(p);
    let cy = jsmath::cos(u.yaw);
    let sy = jsmath::sin(u.yaw);
    let x1 = lx * cr - ly * sr;
    let y1 = lx * sr + ly * cr;
    let y2 = y1 * cp - lz * sp;
    let z2 = y1 * sp + lz * cp;
    Vector3::new(u.p.x + x1 * cy + z2 * sy, u.p.y + hv + y2, u.p.z - x1 * sy + z2 * cy)
}
/// `toShip(u, x, y, z)`: world -> ship frame.
pub fn to_ship(u: &ShipFrame, x: f64, y: f64, z: f64) -> Vector3 {
    let (hv, p, r) = match u.att {
        Some(a) => (a[0], a[1], a[2]),
        None => (0.0, 0.0, 0.0),
    };
    let cr = jsmath::cos(r);
    let sr = jsmath::sin(r);
    let cp = jsmath::cos(p);
    let sp = jsmath::sin(p);
    let cy = jsmath::cos(u.yaw);
    let sy = jsmath::sin(u.yaw);
    let dx = x - u.p.x;
    let dy = y - u.p.y - hv;
    let dz = z - u.p.z;
    let x2 = dx * cy - dz * sy;
    let z2 = dx * sy + dz * cy;
    let y1 = dy * cp + z2 * sp;
    let z1 = -dy * sp + z2 * cp;
    Vector3::new(x2 * cr + y1 * sr, -x2 * sr + y1 * cr, z1)
}

/// What `createPlatforms({ deckY, shipAt, alive, subY })` is given. Ships are ids.
pub trait PlatHost {
    /// `deckY(x, z, y)`: the deck under (x, z) (y = the highest you could stand at), or -1e9.
    fn plat_deck_y(&mut self, x: f64, z: f64, y: f64) -> f64;
    /// `shipAt(x, z)`.
    fn plat_ship_at(&mut self, x: f64, z: f64) -> Option<u64>;
    /// `alive(u)` (default `() => true`).
    fn plat_alive(&mut self, id: u64) -> bool;
    /// The ship's pose (`u.p`, `u.yaw`, `u.att`).
    fn plat_frame(&self, id: u64) -> ShipFrame;
    /// `subY(u, lx, lz)`: the height of a moving part of the deck (a lift) or null; also null when there is no subY.
    fn plat_sub_y(&mut self, _id: u64, _lx: f64, _lz: f64) -> Option<f64> {
        None
    }
}

/// `o.loc`: where the rider was in its ship's frame at the last settle, and in the world.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loc {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub wx: f64,
    pub wy: f64,
    pub wz: f64,
    pub syaw: f64,
    /// `ly`: the lift height under it at the settle (null = not on a lift)
    pub ly: Option<f64>,
}

/// `o.carried`: how far the last carry moved the rider.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Carried {
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub dyaw: f64,
}

/// The rider `o = { x, y, z, yaw, plat, loc, carried, ladder }` (`ladder_ship` = `o.ladder && o.ladder.ship`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rider {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub plat: Option<u64>,
    pub loc: Option<Loc>,
    pub carried: Option<Carried>,
    pub ladder_ship: Option<u64>,
}

/// `PF.carry(o)`: before a step, move o with its ship since the last settle.
pub fn carry(h: &mut dyn PlatHost, o: &mut Rider) {
    o.carried = None;
    let (u, l) = match (o.plat, o.loc) {
        (Some(u), Some(l)) if h.plat_alive(u) => (u, l),
        _ => {
            o.plat = None;
            o.loc = None;
            return;
        }
    };
    let mut lift = 0.0;
    if let Some(ly) = l.ly {
        // SEAWORLD: on a lift
        if let Some(y) = h.plat_sub_y(u, l.x, l.z) {
            lift = y - ly;
        }
    }
    let f = h.plat_frame(u);
    let w = from_ship(&f, l.x, l.y + lift, l.z);
    let dx = w.x - l.wx;
    let dz = w.z - l.wz;
    let dy = w.y - l.wy;
    let dyaw = f.yaw - l.syaw;
    o.x += dx;
    o.z += dz;
    o.y += dy;
    o.yaw += dyaw;
    o.carried = Some(Carried { dx, dy, dz, dyaw });
}

/// `PF.settle(o, onGround = true)`: after a step, attach o to the ship whose deck it stands on (or keep the one it
/// jumped from, or the one whose ladder it is on).
pub fn settle(h: &mut dyn PlatHost, o: &mut Rider, on_ground: bool) {
    let deck = h.plat_deck_y(o.x, o.z, o.y + 0.45);
    let mut ship = if deck > -1e8 && on_ground && (o.y - deck).abs() < 0.6 { h.plat_ship_at(o.x, o.z) } else { None };
    if ship.is_none() && !on_ground {
        if let Some(p) = o.plat {
            if h.plat_alive(p) && deck > -1e8 && o.y > deck - 0.5 && o.y < deck + 8.0 {
                ship = Some(p);
            }
        }
    }
    if ship.is_none() {
        if let Some(ls) = o.ladder_ship {
            if h.plat_alive(ls) {
                ship = Some(ls);
            }
        }
    }
    if ship.is_none() && on_ground {
        if let Some(p) = o.plat {
            if h.plat_alive(p) && deck > o.y + 0.6 && h.plat_ship_at(o.x, o.z) == Some(p) {
                ship = Some(p);
            }
        }
    }
    o.plat = ship;
    let Some(ship) = ship else {
        o.loc = None;
        return;
    };
    let f = h.plat_frame(ship);
    let w = to_ship(&f, o.x, o.y, o.z);
    let ly = h.plat_sub_y(ship, w.x, w.z);
    o.loc = Some(Loc { x: w.x, y: w.y, z: w.z, wx: o.x, wy: o.y, wz: o.z, syaw: f.yaw, ly });
}
