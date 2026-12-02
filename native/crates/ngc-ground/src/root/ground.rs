//! game/js/ground.js: the GROUND HOST, everything a soldier on foot or a wheeled / tracked vehicle needs from the
//! world (surfaces, floors, colliders, ship decks and superstructures, ladders, platform-relative motion, the camera's
//! clear view, spawn points). Expression by expression.
//!
//! Shape: the JS closes over `ctx = { war, terrainH, holeOf, PADS, ISLANDS, CARRIER, trees, crafts, inZone,
//! zoneGround }` and reads the war's unit objects (`u.p`, `u.att`, `u.dims`, `u.interior`, `u.parts`). Here the host
//! state the JS keeps (the tree grid, the streamed woods, the extra colliders, the ladder table) is a [`GroundHost`],
//! and everything it reads of the world is a [`GroundWorld`] the program implements on the war, the zone and the
//! naval models (`ngc-war` and `ngc-naval` depend on this crate, so they cannot be named here). The functions the JS
//! collects with `GR.addSurface` / `addFloor` / `addColliderSource` / `addStairs` are the world's too
//! ([`GroundWorld::surface_provider`] etc.): they read the world's own state (the road net, `ngc_world::solid`).
//!
//! `shipPointY` (units/naval/seamotion.js) is ported in `ngc-naval`, which depends on this crate: a private copy here,
//! `TODO(ngc-naval)`.

use super::platform::{self, PlatHost, Rider, ShipFrame};
use ngc_core::jsmath;
use std::collections::HashMap;

/// A ground surface (`SURF[name]`): tyre / boot friction, rolling resistance, sinkage, walking speed factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surf {
    pub mu: f64,
    pub crr: f64,
    pub sink: f64,
    pub speed: f64,
}
/// `SURF`.
pub const SURF: [(&str, Surf); 9] = [
    ("road", Surf { mu: 0.85, crr: 0.015, sink: 0.0, speed: 1.0 }),
    ("deck", Surf { mu: 0.8, crr: 0.015, sink: 0.0, speed: 1.0 }),
    ("rock", Surf { mu: 0.7, crr: 0.02, sink: 0.0, speed: 0.85 }),
    ("grass", Surf { mu: 0.5, crr: 0.06, sink: 0.02, speed: 0.95 }),
    ("sand", Surf { mu: 0.5, crr: 0.18, sink: 0.06, speed: 0.8 }),
    ("mud", Surf { mu: 0.35, crr: 0.13, sink: 0.08, speed: 0.7 }),
    ("water", Surf { mu: 0.45, crr: 0.15, sink: 0.05, speed: 0.5 }),
    ("dirt", Surf { mu: 0.65, crr: 0.04, sink: 0.02, speed: 1.0 }),
    ("hole", Surf { mu: 0.0, crr: 1.0, sink: 0.0, speed: 0.0 }),
];
/// `SURF[name]`.
pub fn surf(name: &str) -> Option<Surf> {
    SURF.iter().find(|s| s.0 == name).map(|s| s.1)
}
/// `GRAV`.
pub const GRAV: f64 = 9.81;

/// `shipPointY` (units/naval/seamotion.js): world y of a point in the ship's frame. TODO(ngc-naval): the same as
/// `ngc_naval::seamotion::ship_point_y`, which this crate cannot call (ngc-naval depends on it).
pub fn ship_point_y(py: f64, heave: f64, pitch: f64, roll: f64, lx: f64, ly: f64, lz: f64) -> f64 {
    let y1 = lx * jsmath::sin(roll) + ly * jsmath::cos(roll);
    py + heave + y1 * jsmath::cos(pitch) - lz * jsmath::sin(pitch)
}

/// A tree trunk (`ctx.trees` / the streamed woods): `{ x, y, z, r, src }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrTree {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub r: f64,
    /// the streamed chunk it came with (`addTrees(src, d)`), none for the zone's own trees
    pub src: Option<u64>,
}

/// `PADS[i]`: a helipad (`p.isl.cave`: a cave base's smaller pad).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GrPad {
    pub x: f64,
    pub z: f64,
    pub cave: bool,
}
/// `I.pad`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GrIslandPad {
    pub x: f64,
    pub z: f64,
    pub r: f64,
}
/// An island structure (`I.structs[k]`: buildings, AA sites).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrStruct {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub r: f64,
    pub h: f64,
    pub kind: String,
    pub dead: bool,
}
/// `ISLANDS[i]` as ground.js reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrIsland {
    pub name: String,
    pub x: f64,
    pub z: f64,
    /// `I.r` (NaN or 0 = undefined: `I.r || 60`)
    pub r: f64,
    pub owner: i32,
    pub pad: Option<GrIslandPad>,
    /// `I.structs` (none = undefined)
    pub structs: Option<Vec<GrStruct>>,
}
/// `u.dims` (`CARRIER` for the carriers).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GrDims {
    pub l: f64,
    pub deck: f64,
    pub tower_x: f64,
    pub tower_z: f64,
}
/// A war unit as ground.js reads it (`war.units[i]`, `war.carrier`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GrShip {
    pub id: u64,
    /// `u.type`: 'carrier', 'battleship', 'freighter', ...
    pub ty: &'static str,
    pub side: i32,
    pub frame: ShipFrame,
    pub dims: Option<GrDims>,
    /// `u.sinking` (none = undefined)
    pub sinking: Option<f64>,
    /// `!!u.interior` (interiors/shipint.js)
    pub interior: bool,
}
/// `war.surfVel(x, z)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfVel {
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub w: f64,
    pub cx: f64,
    pub cz: f64,
}
/// A box collider in pushBox's convention: centre, yaw, half length (along forward), half width, heights; `id` = the
/// craft (`crafts.bounds`' `def`) where it is one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GBox {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub hl: f64,
    pub hw: f64,
    pub y0: f64,
    pub y1: f64,
    pub id: Option<u64>,
}
/// An extra / source collider (`GR.addCollider`, a collider source's item): a circle `{ x, z, r, y0?, y1? }` or a
/// box `{ x, z, yaw, hl, hw, y0, y1 }`. `hl` none = undefined (a circle); `soft`: a field wall or hedge a tank crushes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Collider {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub yaw: f64,
    pub hl: Option<f64>,
    pub hw: f64,
    pub y0: Option<f64>,
    pub y1: Option<f64>,
    pub soft: bool,
    pub id: Option<String>,
}
impl Collider {
    fn as_box(&self) -> GBox {
        GBox {
            x: self.x,
            z: self.z,
            yaw: self.yaw,
            hl: self.hl.unwrap_or(f64::NAN),
            hw: self.hw,
            y0: self.y0.unwrap_or(f64::NAN),
            y1: self.y1.unwrap_or(f64::NAN),
            id: None,
        }
    }
}
/// The circle `o = { x, z, r, y0, y1, nx, nz, crush }` that collide / pushBox / pushCircle move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Circ {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    /// none = undefined (`collide` sets -1e9 / 1e9 on it)
    pub y0: Option<f64>,
    pub y1: Option<f64>,
    pub nx: f64,
    pub nz: f64,
    pub crush: bool,
}
impl Circ {
    pub fn new(x: f64, z: f64, r: f64, y0: f64, y1: f64) -> Circ {
        Circ { x, z, r, y0: Some(y0), y1: Some(y1), nx: 0.0, nz: 0.0, crush: false }
    }
    fn y0(&self) -> f64 {
        self.y0.unwrap_or(f64::NAN)
    }
    fn y1(&self) -> f64 {
        self.y1.unwrap_or(f64::NAN)
    }
}
/// A ladder (`LADDERS`, a ship model's `parts.ladders`, an interior's open ones), in the ship frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ladder {
    /// `ship`: the unit type it belongs to; `side` none = either side
    pub ship: &'static str,
    pub side: Option<i32>,
    pub name: String,
    pub lx: f64,
    pub lz: f64,
    pub yaw: f64,
    pub y0: f64,
    pub y1: f64,
    pub w: f64,
    pub top: [f64; 2],
}
/// `GR.ladderWorld(L, u)`: the ladder in the world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LadderWorld {
    pub x: f64,
    pub z: f64,
    pub y0: f64,
    pub yaw: f64,
    pub fx: f64,
    pub fz: f64,
    pub y1: f64,
    pub w: f64,
    pub name: String,
    pub ship: u64,
    pub ladder: Ladder,
    pub tx: f64,
    pub tz: f64,
}
/// A rail box of a ship model (`parts.boxes()`: ship frame, moves with a lift).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RailBox {
    pub lx: f64,
    pub lz: f64,
    pub hw: f64,
    pub hl: f64,
    pub y0: f64,
    pub y1: f64,
}
/// What `GR.sample` fills.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub h: f64,
    pub nx: f64,
    pub ny: f64,
    pub nz: f64,
    pub surface: &'static str,
    pub water: f64,
    pub plat: Option<u64>,
    pub mu: f64,
    pub crr: f64,
    pub sink: f64,
}
/// A spawn point (`deckSpot`, `motorPool`, `beach`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot {
    pub name: String,
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub yaw: f64,
    pub plat: Option<u64>,
}

/// Everything ground.js reads of the world. Defaults are what the JS does when the piece is absent.
pub trait GroundWorld {
    /// `terrainH(x, z)` (main.js: islandH with the pads, the cave aprons, the landing hards).
    fn terrain_h(&mut self, x: f64, z: f64) -> f64;
    /// `holeOf(x, z)`: inside a cave shaft.
    fn hole_of(&mut self, x: f64, z: f64) -> bool;
    /// `inZone(x, z)`.
    fn in_zone(&mut self, _x: f64, _z: f64) -> bool {
        false
    }
    /// `!!ctx.zoneGround`.
    fn has_zone_ground(&self) -> bool {
        false
    }
    /// `ctx.zoneGround(x, z)`: the zone's surface name there.
    fn zone_ground(&mut self, _x: f64, _z: f64) -> &'static str {
        "grass"
    }
    /// `PADS`.
    fn pads(&self) -> &[GrPad];
    /// `ISLANDS`.
    fn islands(&self) -> &[GrIsland];
    /// `war.units`, in order (only those with `dims` matter here).
    fn units(&self) -> &[GrShip];
    /// `war.carrier`.
    fn carrier(&self) -> Option<GrShip>;
    /// A unit by id (`war.shipAt` answers ids). Default: searched in `units()`, then the carrier.
    fn ship(&self, id: u64) -> Option<GrShip> {
        self.units().iter().find(|u| u.id == id).copied().or_else(|| self.carrier().filter(|c| c.id == id))
    }
    /// `war.units.includes(u)`.
    fn in_units(&self, id: u64) -> bool {
        self.units().iter().any(|u| u.id == id)
    }
    /// `war.deckY(x, z)`.
    fn deck_y(&mut self, x: f64, z: f64) -> f64;
    /// `war.shipAt(x, z)`.
    fn ship_at(&mut self, x: f64, z: f64) -> Option<u64>;
    /// `war.surfVel(x, z)`.
    fn surf_vel(&mut self, _x: f64, _z: f64) -> Option<SurfVel> {
        None
    }
    /// `!!ctx.crafts`.
    fn has_crafts(&self) -> bool {
        false
    }
    /// `ctx.crafts.bounds(skip)`: every parked / driven craft's footprint except `skip`'s.
    fn craft_bounds(&mut self, _skip: Option<u64>) -> Vec<GBox> {
        Vec::new()
    }
    /// The `GR.addSurface` providers in order: the first non-null answer at (x, z) (t = the terrain height there).
    fn surface_provider(&mut self, _x: f64, _z: f64, _t: f64) -> Option<&'static str> {
        None
    }
    /// The `GR.addFloor` functions: `f` raised to each one's non-null answer that is higher.
    fn floor_providers(&mut self, _x: f64, _z: f64, _y: f64, _step: f64, f: f64) -> f64 {
        f
    }
    /// How many `GR.addColliderSource` functions there are.
    fn collider_source_count(&self) -> usize {
        0
    }
    /// Collider source `k` near (x, z) within r.
    fn collider_source(&mut self, _k: usize, _x: f64, _z: f64, _r: f64) -> Vec<Collider> {
        Vec::new()
    }
    /// The `GR.addStairs` functions: any of them says (x, z, y) is on a stair.
    fn stair_sources(&mut self, _x: f64, _z: f64, _y: f64) -> bool {
        false
    }
    /// `GR.roadAt(x, z)` truthy; none = `GR.roadAt` not set.
    fn road_at(&mut self, _x: f64, _z: f64) -> Option<bool> {
        None
    }
    /// Ship `id`'s interior (interiors/shipint.js) `zoneOf(x, y, z)` truthy, in the ship frame.
    fn interior_zone_of(&mut self, _id: u64, _x: f64, _y: f64, _z: f64) -> bool {
        false
    }
    /// `interior.floorAt(x, y, z)`: none = undefined (not in a zone); -Infinity = nothing to stand on.
    fn interior_floor_at(&mut self, _id: u64, _x: f64, _y: f64, _z: f64) -> Option<f64> {
        None
    }
    /// `interior.stairAt(x, y, z)`.
    fn interior_stair_at(&mut self, _id: u64, _x: f64, _y: f64, _z: f64) -> bool {
        false
    }
    /// `interior.boxes()`: ship-frame [x0, x1, z0, z1, y0, y1].
    fn interior_boxes(&mut self, _id: u64) -> Vec<[f64; 6]> {
        Vec::new()
    }
    /// `interior.laddersOpen()`.
    fn interior_ladders(&mut self, _id: u64) -> Vec<Ladder> {
        Vec::new()
    }
    /// `u.parts.islandFloor(tx, tz)`: outer none = no such part; inner none = null.
    fn parts_island_floor(&mut self, _id: u64, _tx: f64, _tz: f64) -> Option<Option<f64>> {
        None
    }
    /// `u.parts.islandBoxes` (none = undefined).
    fn parts_island_boxes(&mut self, _id: u64) -> Option<Vec<[f64; 6]>> {
        None
    }
    /// `u.parts.liftY(lx, lz)` (none = no liftY, or null).
    fn parts_lift_y(&mut self, _id: u64, _lx: f64, _lz: f64) -> Option<f64> {
        None
    }
    /// `u.parts.localDeck(lx, lz)` (none = no localDeck).
    fn parts_local_deck(&mut self, _id: u64, _lx: f64, _lz: f64) -> Option<f64> {
        None
    }
    /// `u.parts.ladders` (none = undefined).
    fn parts_ladders(&mut self, _id: u64) -> Option<Vec<Ladder>> {
        None
    }
    /// `u.parts.boxes()` (none = no such function).
    fn parts_boxes(&mut self, _id: u64) -> Option<Vec<RailBox>> {
        None
    }
}

const CELL: f64 = 8.0;
#[inline]
fn key(i: f64, j: f64) -> i64 {
    // `i * 100003 + j` on integers below 2^53: exact as i64
    (i * 100003.0 + j) as i64
}
#[inline]
fn cell(v: f64) -> f64 {
    (v / CELL).floor()
}
/// JS `a || b` on a number.
#[inline]
fn or(a: f64, b: f64) -> f64 {
    if a == 0.0 || a.is_nan() { b } else { a }
}
#[inline]
fn sign_or1(v: f64) -> f64 {
    let s = jsmath::sign(v);
    if s == 0.0 || s.is_nan() { 1.0 } else { s }
}

/// ALBATROSS island boxes (ship frame, tower relative; y above the flight deck).
pub const ALB_BOXES: [[f64; 6]; 9] = [
    [-2.3, 2.6, -8.5, 8.8, 0.0, 6.4],
    [-2.4, 2.5, -7.2, 6.0, 6.4, 9.0],
    [-2.65, 2.65, -6.15, 4.15, 9.0, 13.05],
    [-3.4, 1.0, 0.3, 4.9, 13.15, 15.8],
    [-2.0, 2.2, 4.1, 8.7, 6.4, 17.8],
    [-0.2, 0.4, -1.3, -0.7, 13.3, 28.0],
    [-2.5, 2.6, -6.25, -6.05, 13.3, 14.3],
    [2.45, 2.65, -6.1, 0.4, 13.3, 14.3],
    [-2.65, -2.45, -6.1, 0.3, 13.3, 14.3],
];
pub const KRK_BOXES: [[f64; 6]; 1] = [[-2.6, 2.6, -7.4, 8.2, 0.0, 13.65]];
pub const ALB_TOP: f64 = 13.33;
const BS_BOXES: [[f64; 6]; 1] = [[-4.5, 4.5, -10.0, 10.0, 0.0, 14.0]];
const FR_BOXES: [[f64; 6]; 1] = [[-4.3, 4.3, -3.2, 3.2, 0.0, 6.0]];
/// `DECK_SPOTS`: (name, lx, lz, yaw).
pub const DECK_SPOTS: [(&str, f64, f64, f64); 5] = [
    ("ALBATROSS DECK PARK 1", 9.2, -19.0, 0.0),
    ("ALBATROSS DECK PARK 2", 9.0, -40.0, 0.0),
    ("ALBATROSS DECK PARK 3", -10.5, -16.0, 0.0),
    ("ALBATROSS DECK PARK 4", -10.5, -29.0, 0.0),
    ("ALBATROSS DECK PARK 5", -10.5, -42.0, 0.0),
];
const DECK_SPARE: [(f64, f64); 1] = [(-9.5, 6.0)];

fn is_alb(u: &GrShip) -> bool {
    u.ty == "carrier" && u.side == 1
}

/// `albIsland(D, lx, lz, parts)`: the height above the waterline of what you stand on at ship-local (lx, lz) on the
/// ALBATROSS island, or none.
fn alb_island(w: &mut dyn GroundWorld, id: u64, d: &GrDims, lx: f64, lz: f64) -> Option<f64> {
    let tx = lx - d.tower_x;
    let tz = lz - d.tower_z;
    if let Some(h) = w.parts_island_floor(id, tx, tz) {
        return h.map(|h| d.deck + h);
    }
    if tx < -3.4 || tx > 2.9 || tz < -9.0 || tz > 9.2 {
        return None;
    }
    let mut h = None;
    if tx >= -2.3 && tx <= 2.6 && tz >= -8.5 && tz <= 8.8 {
        h = Some(9.0);
    }
    if tx >= -2.0 && tx <= 2.2 && tz >= 4.1 && tz <= 8.7 {
        h = Some(17.8);
    }
    if tx >= -2.65 && tx <= 2.65 && tz >= -6.15 && tz <= 4.15 {
        h = Some(ALB_TOP - 0.03);
    }
    if tx >= -2.5 && tx <= 2.65 && tz >= -6.15 && tz <= 0.4 {
        h = Some(ALB_TOP);
    }
    if tx >= -3.4 && tx <= 1.0 && tz >= 0.3 && tz <= 4.9 {
        h = Some(15.8);
    }
    h.map(|h| d.deck + h)
}

fn att_y(c: &GrShip, lx: f64, h: f64, lz: f64) -> f64 {
    match c.frame.att {
        Some(a) => ship_point_y(c.frame.p.y, a[0], a[1], a[2], lx, h, lz),
        None => c.frame.p.y + h,
    }
}

/// `deckH(x, z, y)`: war.deckY with the ALBATROSS island replaced by its real levels; y (optional) = the highest you
/// could stand at (inside her interior zones the floor at or under y).
pub fn deck_h(w: &mut dyn GroundWorld, x: f64, z: f64, y: Option<f64>) -> f64 {
    if let Some(c) = w.carrier() {
        if let Some(d) = c.dims {
            if c.side == 1
                && (x - c.frame.p.x).abs() < 70.0
                && (z - c.frame.p.z).abs() < 70.0
                && !(c.sinking.is_some_and(|s| s > 4.0))
            {
                if let Some(y) = y {
                    if c.interior {
                        let s = platform::to_ship(&c.frame, x, y, z);
                        if let Some(f) = w.interior_floor_at(c.id, s.x, s.y, s.z) {
                            if f == f64::NEG_INFINITY {
                                return -1e9;
                            }
                            return att_y(&c, s.x, f, s.z);
                        }
                    }
                }
                let [lx, lz] = platform::to_local(&c.frame, x, z);
                if let Some(h) = alb_island(w, c.id, &d, lx, lz) {
                    return att_y(&c, lx, h, lz);
                }
            }
        }
    }
    w.deck_y(x, z)
}

/// `pushCircle(o, cx, cz, r)`.
pub fn push_circle(o: &mut Circ, cx: f64, cz: f64, r: f64) -> bool {
    let dx = o.x - cx;
    let dz = o.z - cz;
    let d = jsmath::hypot2(dx, dz);
    let m = o.r + r;
    if d >= m {
        return false;
    }
    let nx = if d > 1e-6 { dx / d } else { 1.0 };
    let nz = if d > 1e-6 { dz / d } else { 0.0 };
    o.x = cx + nx * m;
    o.z = cz + nz * m;
    o.nx = nx;
    o.nz = nz;
    true
}

/// `pushBox(o, b)`.
pub fn push_box(o: &mut Circ, b: &GBox) -> bool {
    if o.y1() < b.y0 || o.y0() > b.y1 {
        return false;
    }
    {
        let reach = o.r + b.hl + b.hw;
        if !((o.x - b.x).abs() <= reach && (o.z - b.z).abs() <= reach) {
            return false;
        }
    }
    let c = jsmath::cos(b.yaw);
    let s = jsmath::sin(b.yaw);
    let dx = o.x - b.x;
    let dz = o.z - b.z;
    let lx = dx * c - dz * s;
    let lz = dx * s + dz * c;
    let qx = jsmath::max(-b.hw, jsmath::min(b.hw, lx));
    let qz = jsmath::max(-b.hl, jsmath::min(b.hl, lz));
    let ex = lx - qx;
    let ez = lz - qz;
    let d = jsmath::hypot2(ex, ez);
    if d >= o.r {
        return false;
    }
    let (nlx, nlz, pen);
    if d > 1e-6 {
        nlx = ex / d;
        nlz = ez / d;
        pen = o.r - d;
    } else {
        let fx = b.hw - lx.abs();
        let fz = b.hl - lz.abs();
        if fx < fz {
            nlx = sign_or1(lx);
            nlz = 0.0;
            pen = fx + o.r;
        } else {
            nlx = 0.0;
            nlz = sign_or1(lz);
            pen = fz + o.r;
        }
    }
    let nx = nlx * c + nlz * s;
    let nz = -nlx * s + nlz * c;
    o.x += nx * pen;
    o.z += nz * pen;
    o.nx = nx;
    o.nz = nz;
    true
}

/// `shipBoxes(o, u, boxes, ox, oz, oy)`: o against axis-aligned boxes in a ship's own frame.
fn ship_boxes(o: &mut Circ, u: &GrShip, boxes: &[[f64; 6]], ox: f64, oz: f64, oy: f64) -> usize {
    let top = jsmath::min(o.y1(), o.y0() + 4.0);
    let ym = (o.y0() + top) / 2.0;
    let hh = (top - o.y0()) / 2.0;
    let sl = platform::to_ship(&u.frame, o.x, ym, o.z);
    let lx0 = sl.x;
    let lz0 = sl.z;
    let ly = sl.y;
    let mut lx = lx0;
    let mut lz = lz0;
    let mut n = 0;
    let mut nlx = 0.0;
    let mut nlz = 0.0;
    for b in boxes {
        if ly + hh < oy + b[4] || ly - hh > oy + b[5] {
            continue;
        }
        let x0 = ox + b[0];
        let x1 = ox + b[1];
        let z0 = oz + b[2];
        let z1 = oz + b[3];
        let qx = jsmath::max(x0, jsmath::min(x1, lx));
        let qz = jsmath::max(z0, jsmath::min(z1, lz));
        let ex = lx - qx;
        let ez = lz - qz;
        let d = jsmath::hypot2(ex, ez);
        if d >= o.r {
            continue;
        }
        if d > 1e-6 {
            lx = qx + ex / d * o.r;
            lz = qz + ez / d * o.r;
            nlx = ex / d;
            nlz = ez / d;
        } else {
            let f = [lx - x0, x1 - lx, lz - z0, z1 - lz];
            let m = jsmath::min(jsmath::min(jsmath::min(f[0], f[1]), f[2]), f[3]);
            let k = f.iter().position(|v| *v == m);
            match k {
                Some(0) => {
                    lx = x0 - o.r;
                    nlx = -1.0;
                    nlz = 0.0;
                }
                Some(1) => {
                    lx = x1 + o.r;
                    nlx = 1.0;
                    nlz = 0.0;
                }
                Some(2) => {
                    lz = z0 - o.r;
                    nlx = 0.0;
                    nlz = -1.0;
                }
                _ => {
                    lz = z1 + o.r;
                    nlx = 0.0;
                    nlz = 1.0;
                }
            }
        }
        n += 1;
    }
    if n == 0 {
        return 0;
    }
    let w1 = platform::from_ship(&u.frame, lx, ly, lz);
    let w0 = platform::from_ship(&u.frame, lx0, ly, lz0);
    o.x += w1.x - w0.x;
    o.z += w1.z - w0.z;
    let c = jsmath::cos(u.frame.yaw);
    let s = jsmath::sin(u.frame.yaw);
    o.nx = nlx * c + nlz * s;
    o.nz = -nlx * s + nlz * c;
    n
}

/// `createPlatforms` as ground.js builds it: deckY = deckH, shipAt = war.shipAt, alive = not sunk and in war.units,
/// subY = the ship model's lifts.
pub struct GrPlat<'a> {
    pub w: &'a mut dyn GroundWorld,
}
impl PlatHost for GrPlat<'_> {
    fn plat_deck_y(&mut self, x: f64, z: f64, y: f64) -> f64 {
        deck_h(self.w, x, z, Some(y))
    }
    fn plat_ship_at(&mut self, x: f64, z: f64) -> Option<u64> {
        self.w.ship_at(x, z)
    }
    fn plat_alive(&mut self, id: u64) -> bool {
        // `u.sinking === undefined || u.sinking < 4 ? war.units.includes(u) : false`
        match self.w.ship(id) {
            Some(u) if u.sinking.is_none() || u.sinking.is_some_and(|s| s < 4.0) => self.w.in_units(id),
            _ => false,
        }
    }
    fn plat_frame(&self, id: u64) -> ShipFrame {
        self.w.ship(id).map(|u| u.frame).unwrap_or_default()
    }
    fn plat_sub_y(&mut self, id: u64, lx: f64, lz: f64) -> Option<f64> {
        self.w.parts_lift_y(id, lx, lz)
    }
}

/// `createGround(ctx)`: the host's own state. Every method takes the world.
pub struct GroundHost {
    /// `CARRIER` (ships.js: L, DECK, TOWER_X, TOWER_Z).
    pub carrier: GrDims,
    grid: HashMap<i64, Vec<GrTree>>,
    streamed: HashMap<u64, Vec<GrTree>>,
    extra: Vec<(u64, Collider)>,
    next_collider: u64,
    /// `GR.LADDERS`.
    pub ladders: Vec<Ladder>,
    /// `_o` (clearAt's reused circle: its nx / nz carry over between calls).
    clear_o: Circ,
}

impl GroundHost {
    /// `createGround({ ..., CARRIER, trees })`.
    pub fn new(carrier: GrDims, trees: &[GrTree]) -> GroundHost {
        let mut grid: HashMap<i64, Vec<GrTree>> = HashMap::new();
        for t in trees {
            grid.entry(key(cell(t.x), cell(t.z))).or_default().push(*t);
        }
        let ladders = vec![
            Ladder {
                ship: "carrier",
                side: None,
                name: "STERN LADDER".into(),
                lx: -7.0,
                lz: carrier.l / 2.0 + 0.3,
                yaw: 0.0,
                y0: -1.6,
                y1: carrier.deck,
                w: 0.9,
                top: [0.0, -0.9],
            },
            Ladder {
                ship: "carrier",
                side: Some(1),
                name: "ISLAND LADDER".into(),
                lx: carrier.tower_x - 2.75,
                lz: carrier.tower_z - 6.6,
                yaw: -std::f64::consts::PI / 2.0,
                y0: carrier.deck,
                y1: carrier.deck + ALB_TOP,
                w: 0.9,
                top: [1.0, 0.9],
            },
        ];
        GroundHost {
            carrier,
            grid,
            streamed: HashMap::new(),
            extra: Vec::new(),
            next_collider: 1,
            ladders,
            clear_o: Circ { x: 0.0, z: 0.0, r: 2.4, ..Default::default() },
        }
    }

    // ------------------------------------------------------------------ surface sampling
    fn pad_at(w: &mut dyn GroundWorld, x: f64, z: f64) -> bool {
        for p in w.pads() {
            let d = jsmath::hypot2(x - p.x, z - p.z);
            if d < (if p.cave { 20.0 } else { 26.0 }) {
                return true;
            }
        }
        false
    }
    /// `GR.sample(x, z)`.
    pub fn sample(&self, w: &mut dyn GroundWorld, x: f64, z: f64) -> Sample {
        let t = w.terrain_h(x, z);
        let deck = deck_h(w, x, z, None);
        let mut out = Sample { plat: None, water: 0.0, nx: 0.0, ny: 1.0, nz: 0.0, ..Default::default() };
        if w.hole_of(x, z) {
            out.h = -1e4;
            out.surface = "hole";
        } else if deck > -1e8 && deck >= jsmath::max(t, 0.0) - 0.05 {
            out.h = deck;
            out.surface = "deck";
            out.plat = w.ship_at(x, z);
        } else {
            out.h = t;
            if t < 0.0 {
                out.water = -t;
            }
            let e = 1.0;
            let hx = w.terrain_h(x + e, z) - w.terrain_h(x - e, z);
            let hz = w.terrain_h(x, z + e) - w.terrain_h(x, z - e);
            let l = jsmath::hypot3(hx, 2.0 * e, hz);
            out.nx = -hx / l;
            out.ny = 2.0 * e / l;
            out.nz = -hz / l;
            let s = w.surface_provider(x, z, t);
            out.surface = match s {
                Some(s) => s,
                None => {
                    if t <= 0.0 {
                        "water"
                    } else if Self::pad_at(w, x, z) {
                        "road"
                    } else if w.has_zone_ground() && w.in_zone(x, z) {
                        w.zone_ground(x, z)
                    } else if t < 2.5 {
                        "sand"
                    } else if out.ny < 0.78 || (if w.in_zone(x, z) { t > 30.0 } else { t > 200.0 }) {
                        "rock"
                    } else {
                        "grass"
                    }
                }
            };
        }
        let s = surf(out.surface).unwrap_or(SURF[3].1);
        out.mu = s.mu;
        out.crr = s.crr;
        out.sink = s.sink;
        out
    }

    /// `GR.addTrees(src, d)`: a streamed chunk's trunks (x y z scale per tree) join the tree grid.
    pub fn add_trees(&mut self, src: u64, d: &[f64]) {
        if self.streamed.contains_key(&src) {
            self.remove_trees(src);
        }
        let mut list = Vec::new();
        let n = d.len() as f64 / 4.0;
        let mut i = 0usize;
        while (i as f64) < n {
            let t = GrTree {
                x: d[i * 4],
                y: d[i * 4 + 1],
                z: d[i * 4 + 2],
                r: 0.9 * jsmath::max(0.5, jsmath::min(1.8, d[i * 4 + 3] * 0.55)) * 0.5,
                src: Some(src),
            };
            self.grid.entry(key(cell(t.x), cell(t.z))).or_default().push(t);
            list.push(t);
            i += 1;
        }
        self.streamed.insert(src, list);
    }
    /// `GR.removeTrees(src)`.
    pub fn remove_trees(&mut self, src: u64) {
        let Some(list) = self.streamed.remove(&src) else { return };
        let mut ks: Vec<i64> = list.iter().map(|t| key(cell(t.x), cell(t.z))).collect();
        ks.sort_unstable();
        ks.dedup();
        for k in ks {
            let Some(a) = self.grid.get(&k) else { continue };
            let b: Vec<GrTree> = a.iter().filter(|t| t.src != Some(src)).copied().collect();
            if !b.is_empty() {
                self.grid.insert(k, b);
            } else {
                self.grid.remove(&k);
            }
        }
    }

    /// `GR.floor(x, z, y, step = 0.45, tall = 1.8)`: the surface you would stand on at (x, z) from height y; +Infinity
    /// for a wall.
    pub fn floor(&self, w: &mut dyn GroundWorld, x: f64, z: f64, y: f64, step: f64, tall: f64) -> f64 {
        if w.hole_of(x, z) {
            return f64::INFINITY;
        }
        let mut step = step;
        if step > 2.0 && Self::in_interior(w, x, y, z) {
            step = 0.2;
        }
        let t = w.terrain_h(x, z);
        let deck = deck_h(w, x, z, Some(y + step));
        if deck > -1e8 {
            if deck <= y + step {
                return jsmath::max(deck, t);
            }
            let u = w.ship_at(x, z).and_then(|id| w.ship(id));
            let bottom = match u {
                Some(u) => u.frame.p.y - 4.0,
                None => deck - 12.0,
            };
            if y + tall < bottom {
                return t;
            }
            return f64::INFINITY;
        }
        w.floor_providers(x, z, y, step, t)
    }
    /// `GR.floor(x, z, y)` with the default step and height.
    pub fn floor0(&self, w: &mut dyn GroundWorld, x: f64, z: f64, y: f64) -> f64 {
        self.floor(w, x, z, y, 0.45, 1.8)
    }
    /// `inInterior(x, y, z)`: inside the carrier's interior zones.
    fn in_interior(w: &mut dyn GroundWorld, x: f64, y: f64, z: f64) -> bool {
        let Some(c) = w.carrier() else { return false };
        if !c.interior || (x - c.frame.p.x).abs() > 70.0 || (z - c.frame.p.z).abs() > 70.0 {
            return false;
        }
        let s = platform::to_ship(&c.frame, x, y, z);
        w.interior_zone_of(c.id, s.x, s.y, s.z)
    }
    /// `GR.stairAt(x, z, y)`.
    pub fn stair_at(&self, w: &mut dyn GroundWorld, x: f64, z: f64, y: f64) -> bool {
        if let Some(c) = w.carrier() {
            if c.interior && (x - c.frame.p.x).abs() < 70.0 && (z - c.frame.p.z).abs() < 70.0 {
                let s = platform::to_ship(&c.frame, x, y, z);
                if w.interior_stair_at(c.id, s.x, s.y, s.z) {
                    return true;
                }
            }
        }
        w.stair_sources(x, z, y)
    }
    /// `GR.deckH(x, z, y?)`.
    pub fn deck_h(&self, w: &mut dyn GroundWorld, x: f64, z: f64, y: Option<f64>) -> f64 {
        deck_h(w, x, z, y)
    }
    /// `GR.platVel(x, z)`.
    pub fn plat_vel(&self, w: &mut dyn GroundWorld, x: f64, z: f64) -> Option<SurfVel> {
        w.surf_vel(x, z)
    }
    /// `GR.carry(o)`.
    pub fn carry(&self, w: &mut dyn GroundWorld, o: &mut Rider) {
        platform::carry(&mut GrPlat { w }, o)
    }
    /// `GR.settle(o, onGround)`.
    pub fn settle(&self, w: &mut dyn GroundWorld, o: &mut Rider, on_ground: bool) {
        platform::settle(&mut GrPlat { w }, o, on_ground)
    }

    // ------------------------------------------------------------------ ladders
    /// `GR.laddersOf(u)`.
    pub fn ladders_of(&self, w: &mut dyn GroundWorld, u: &GrShip) -> Vec<Ladder> {
        let mut a = match w.parts_ladders(u.id) {
            Some(l) => l,
            None => self
                .ladders
                .iter()
                .filter(|l| l.ship == u.ty && (l.side.is_none() || l.side == Some(u.side)))
                .cloned()
                .collect(),
        };
        if u.interior {
            a.extend(w.interior_ladders(u.id));
        }
        a
    }
    /// `GR.ladderWorld(L, u)`.
    pub fn ladder_world(l: &Ladder, u: &GrShip) -> LadderWorld {
        let lw = platform::from_ship(&u.frame, l.lx, l.y0, l.lz);
        let yaw = u.frame.yaw + l.yaw;
        let y1 = platform::from_ship(&u.frame, l.lx, l.y1, l.lz).y;
        let t = platform::from_ship(&u.frame, l.lx + l.top[0], l.y1, l.lz + l.top[1]);
        LadderWorld {
            x: lw.x,
            z: lw.z,
            y0: lw.y,
            yaw,
            fx: -jsmath::sin(yaw),
            fz: -jsmath::cos(yaw),
            y1,
            w: l.w,
            name: l.name.clone(),
            ship: u.id,
            ladder: l.clone(),
            tx: t.x,
            tz: t.z,
        }
    }
    /// `GR.ladderAt(x, z, y, r = 0.5)`.
    pub fn ladder_at(&self, w: &mut dyn GroundWorld, x: f64, z: f64, y: f64, r: f64) -> Option<LadderWorld> {
        let units: Vec<GrShip> = w.units().to_vec();
        for u in &units {
            if u.dims.is_none()
                || u.sinking.is_some()
                || (x - u.frame.p.x).abs() > 80.0
                || (z - u.frame.p.z).abs() > 80.0
            {
                continue;
            }
            for l in self.ladders_of(w, u) {
                let lw = Self::ladder_world(&l, u);
                let dx = x - lw.x;
                let dz = z - lw.z;
                let along = dx * lw.fz - dz * lw.fx;
                let off = -(dx * lw.fx + dz * lw.fz);
                if along.abs() < lw.w / 2.0 + 0.15 && off > -0.2 && off < r + 0.45 && y > lw.y0 - 0.6 && y < lw.y1 + 0.2
                {
                    return Some(lw);
                }
            }
        }
        None
    }

    // ------------------------------------------------------------------ colliders
    /// `GR.collide(o, skip)`: pushes the circle o out of trees, buildings, ship superstructures, extra colliders, the
    /// world's sources and every craft except `skip`; the number of contacts.
    pub fn collide(&self, w: &mut dyn GroundWorld, o: &mut Circ, skip: Option<u64>) -> usize {
        let mut n = 0;
        if o.y0.is_none() {
            o.y0 = Some(-1e9);
        }
        if o.y1.is_none() {
            o.y1 = Some(1e9);
        }
        // trees (trunks)
        let i0 = cell(o.x - 2.0);
        let i1 = cell(o.x + 2.0);
        let j0 = cell(o.z - 2.0);
        let j1 = cell(o.z + 2.0);
        let mut i = i0;
        while i <= i1 {
            let mut j = j0;
            while j <= j1 {
                if let Some(a) = self.grid.get(&key(i, j)) {
                    for t in a {
                        if o.y0() < t.y + 4.0 && push_circle(o, t.x, t.z, t.r) {
                            n += 1;
                        }
                    }
                }
                j += 1.0;
            }
            i += 1.0;
        }
        // island buildings, AA guns (alive only: rubble is walkable)
        for isl in w.islands() {
            let Some(structs) = &isl.structs else { continue };
            if (o.x - isl.x).abs() > or(isl.r, 60.0) + 70.0 || (o.z - isl.z).abs() > or(isl.r, 60.0) + 70.0 {
                continue;
            }
            for s in structs {
                if !s.dead
                    && o.y0() < s.y + jsmath::max(2.0, s.h * 2.0)
                    && push_circle(o, s.x, s.z, if s.kind == "aa" { 2.2 } else { s.r * 0.8 })
                {
                    n += 1;
                }
            }
        }
        // ship superstructures, in the full ship frame
        let units: Vec<GrShip> = w.units().to_vec();
        for u in &units {
            let Some(d) = u.dims else { continue };
            if (o.x - u.frame.p.x).abs() > 70.0 || (o.z - u.frame.p.z).abs() > 70.0 {
                continue;
            }
            if u.ty == "carrier" && u.interior {
                let b = w.interior_boxes(u.id);
                n += ship_boxes(o, u, &b, 0.0, 0.0, 0.0);
            } else if u.ty == "carrier" {
                let b = match w.parts_island_boxes(u.id) {
                    Some(b) => b,
                    None => {
                        if is_alb(u) {
                            ALB_BOXES.to_vec()
                        } else {
                            KRK_BOXES.to_vec()
                        }
                    }
                };
                n += ship_boxes(o, u, &b, d.tower_x, d.tower_z, d.deck);
            } else if u.ty == "battleship" {
                n += ship_boxes(o, u, &BS_BOXES, 0.0, 4.0, d.deck);
            } else if u.ty == "freighter" {
                n += ship_boxes(o, u, &FR_BOXES, 0.0, d.l / 2.0 - 6.0, d.deck);
            }
            if let Some(bs) = w.parts_boxes(u.id) {
                let rails: Vec<[f64; 6]> =
                    bs.iter().map(|b| [b.lx - b.hw, b.lx + b.hw, b.lz - b.hl, b.lz + b.hl, b.y0, b.y1]).collect();
                n += ship_boxes(o, u, &rails, 0.0, 0.0, 0.0);
            }
        }
        for (_, c) in &self.extra {
            let hit = if c.hl.is_some_and(|h| h != 0.0 && !h.is_nan()) {
                push_box(o, &c.as_box())
            } else {
                o.y1() > c.y0.unwrap_or(-1e9) && o.y0() < c.y1.unwrap_or(1e9) && push_circle(o, c.x, c.z, c.r)
            };
            if hit {
                n += 1;
            }
        }
        // the lived-in world's buildings, walls, hedges (o.crush goes through the soft ones)
        for k in 0..w.collider_source_count() {
            for c in w.collider_source(k, o.x, o.z, o.r + 1.0) {
                if c.soft && o.crush {
                    continue;
                }
                let hit = if c.hl.is_some() {
                    push_box(o, &c.as_box())
                } else {
                    o.y1() > c.y0.unwrap_or(f64::NAN)
                        && o.y0() < c.y1.unwrap_or(f64::NAN)
                        && push_circle(o, c.x, c.z, c.r)
                };
                if hit {
                    n += 1;
                }
            }
        }
        if w.has_crafts() {
            for b in w.craft_bounds(skip) {
                if push_box(o, &b) {
                    n += 1;
                }
            }
        }
        n
    }

    /// `GR.treeHit(x0, y0, z0, x1, y1, z1)`: a round's path against the tree trunks -> the nearest fraction along it
    /// and the trunk.
    pub fn tree_hit(&self, x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Option<(f64, GrTree)> {
        let i0 = cell(jsmath::min(x0, x1) - 1.0);
        let i1 = cell(jsmath::max(x0, x1) + 1.0);
        let j0 = cell(jsmath::min(z0, z1) - 1.0);
        let j1 = cell(jsmath::max(z0, z1) + 1.0);
        if (i1 - i0 + 1.0) * (j1 - j0 + 1.0) > 64.0 {
            return None;
        }
        let dx = x1 - x0;
        let dz = z1 - z0;
        let l2 = or(dx * dx + dz * dz, 1e-9);
        let mut best: Option<(f64, GrTree)> = None;
        let mut i = i0;
        while i <= i1 {
            let mut j = j0;
            while j <= j1 {
                if let Some(a) = self.grid.get(&key(i, j)) {
                    for t in a {
                        let k = jsmath::max(0.0, jsmath::min(1.0, ((t.x - x0) * dx + (t.z - z0) * dz) / l2));
                        let px = x0 + dx * k - t.x;
                        let pz = z0 + dz * k - t.z;
                        if px * px + pz * pz > t.r * t.r {
                            continue;
                        }
                        let y = y0 + (y1 - y0) * k;
                        if y < t.y - 0.5 || y > t.y + 5.0 {
                            continue;
                        }
                        if best.is_none_or(|b| k < b.0) {
                            best = Some((k, *t));
                        }
                    }
                }
                j += 1.0;
            }
            i += 1.0;
        }
        best
    }
    /// `GR.addCollider(c)`: a handle for `remove_collider`.
    pub fn add_collider(&mut self, c: Collider) -> u64 {
        let h = self.next_collider;
        self.next_collider += 1;
        self.extra.push((h, c));
        h
    }
    /// `GR.removeCollider(c)`.
    pub fn remove_collider(&mut self, h: u64) {
        if let Some(i) = self.extra.iter().position(|e| e.0 == h) {
            self.extra.remove(i);
        }
    }

    /// `GR.clearView(ex, ey, ez, p, skip)`: pull the camera p in along the line from the eye to in front of the first
    /// thing in the way; true when it moved.
    pub fn clear_view(
        &self,
        w: &mut dyn GroundWorld,
        ex: f64,
        ey: f64,
        ez: f64,
        p: &mut [f64; 3],
        skip: Option<u64>,
    ) -> bool {
        let dx = p[0] - ex;
        let dy = p[1] - ey;
        let dz = p[2] - ez;
        let boxes = if w.has_crafts() { w.craft_bounds(skip) } else { Vec::new() };
        let mut ship: Option<(GrShip, Vec<[f64; 6]>)> = None;
        let units: Vec<GrShip> = w.units().to_vec();
        for u in &units {
            if u.ty == "carrier" && u.interior && (ex - u.frame.p.x).abs() < 70.0 && (ez - u.frame.p.z).abs() < 70.0 {
                let sb = w.interior_boxes(u.id);
                ship = Some((*u, sb));
                break;
            }
        }
        let mut t_hit = 1.0;
        let mut t = 0.1;
        while t <= 1.0001 && t_hit == 1.0 {
            let x = ex + dx * t;
            let y = ey + dy * t;
            let z = ez + dz * t;
            if self.floor(w, x, z, y, 0.2, 1.8) > y - 0.15 {
                t_hit = t;
                break;
            }
            if let Some((u, sb)) = &ship {
                let s = platform::to_ship(&u.frame, x, y, z);
                let (lx, ly, lz) = (s.x, s.y, s.z);
                for b in sb {
                    if lx > b[0] - 0.15
                        && lx < b[1] + 0.15
                        && lz > b[2] - 0.15
                        && lz < b[3] + 0.15
                        && ly > b[4]
                        && ly < b[5]
                    {
                        t_hit = t;
                        break;
                    }
                }
                if t_hit < 1.0 {
                    break;
                }
            }
            for b in &boxes {
                if y < b.y0 || y > b.y1 {
                    continue;
                }
                let c = jsmath::cos(b.yaw);
                let s = jsmath::sin(b.yaw);
                let qx = x - b.x;
                let qz = z - b.z;
                let lx = qx * c - qz * s;
                let lz = qx * s + qz * c;
                if lx.abs() < b.hw + 0.2 && lz.abs() < b.hl + 0.2 {
                    t_hit = t;
                    break;
                }
            }
            t += 0.05;
        }
        if t_hit < 1.0 {
            let k = jsmath::max(0.12, t_hit - 0.08);
            p[0] = ex + dx * k;
            p[1] = ey + dy * k;
            p[2] = ez + dz * k;
        }
        t_hit < 1.0
    }

    // ------------------------------------------------------------------ spawn points
    fn deck_clear(&self, w: &mut dyn GroundWorld, u: &GrShip, lx: f64, lz: f64) -> bool {
        const OFF: [[f64; 2]; 9] = [
            [0.0, 0.0],
            [1.1, 0.0],
            [-1.1, 0.0],
            [0.0, 2.4],
            [0.0, -2.4],
            [1.1, 2.4],
            [-1.1, 2.4],
            [1.1, -2.4],
            [-1.1, -2.4],
        ];
        for [ox, oz] in OFF {
            let Some(d) = w.parts_local_deck(u.id, lx + ox, lz + oz) else { return true };
            if (d - self.carrier.deck).abs() > 0.05 {
                return false;
            }
        }
        true
    }
    /// `GR.clearAt(x, z, r = 2.4, skip)`: nothing to push a circle of radius r at (x, z) away.
    pub fn clear_at(&mut self, w: &mut dyn GroundWorld, x: f64, z: f64, r: f64, skip: Option<u64>) -> bool {
        let mut o = self.clear_o;
        o.x = x;
        o.z = z;
        o.r = r;
        o.y0 = Some(-1e9);
        o.y1 = Some(1e9);
        let n = self.collide(w, &mut o, skip);
        self.clear_o = o;
        n == 0 && jsmath::hypot2(o.x - x, o.z - z) < 0.01
    }
    /// `GR.deckSpot(k = 0, skip, r = 3.2)`: the k-th free deck park.
    pub fn deck_spot(&mut self, w: &mut dyn GroundWorld, k: usize, skip: Option<u64>, r: f64) -> Option<Spot> {
        let u = w.carrier()?;
        if u.sinking.is_some() {
            return None;
        }
        let mut cands: Vec<(String, f64, f64, f64)> =
            DECK_SPOTS.iter().map(|s| (s.0.to_string(), s.1, s.2, s.3)).collect();
        for (i, s) in DECK_SPARE.iter().enumerate() {
            cands.push((format!("ALBATROSS DECK PARK {}", DECK_SPOTS.len() + i + 1), s.0, s.1, 0.0));
        }
        let cands: Vec<_> = cands.into_iter().filter(|s| self.deck_clear(w, &u, s.1, s.2)).collect();
        let mut n = 0;
        for s in cands {
            let [x, z] = platform::to_world(&u.frame, s.1, s.2);
            if r > 0.0 && !self.clear_at(w, x, z, r, skip) {
                continue;
            }
            let was = n;
            n += 1;
            if was < k {
                continue;
            }
            return Some(Spot { name: s.0, x, z, y: deck_h(w, x, z, None), yaw: u.frame.yaw + s.3, plat: Some(u.id) });
        }
        None
    }
    /// `GR.deckSpots()`: every free park, forward to aft.
    pub fn deck_spots(&mut self, w: &mut dyn GroundWorld) -> Vec<Spot> {
        let mut out = Vec::new();
        let mut k = 0;
        loop {
            match self.deck_spot(w, k, None, 3.2) {
                Some(s) => out.push(s),
                None => return out,
            }
            k += 1;
        }
    }
    fn on_road(w: &mut dyn GroundWorld, x: f64, z: f64, r: f64) -> bool {
        if w.road_at(x, z).is_none() {
            return false;
        }
        let off = [
            [0.0, 0.0],
            [r, 0.0],
            [-r, 0.0],
            [0.0, r],
            [0.0, -r],
            [r * 0.7, r * 0.7],
            [-r * 0.7, r * 0.7],
            [r * 0.7, -r * 0.7],
            [-r * 0.7, -r * 0.7],
        ];
        for [ox, oz] in off {
            if w.road_at(x + ox, z + oz) == Some(true) {
                return true;
            }
        }
        false
    }
    /// `GR.motorPool(I, r = 2.4)`: a clear, flat spot beside island I's pad, off the roads, facing the pad.
    pub fn motor_pool(&mut self, w: &mut dyn GroundWorld, isl: &GrIsland, r: f64) -> Option<Spot> {
        let p = isl.pad?;
        for d in [p.r + 7.0, p.r + 11.0, p.r + 15.0] {
            for k in 0..12 {
                let a = k as f64 * std::f64::consts::PI / 6.0 + 0.3;
                let x = p.x + jsmath::cos(a) * d;
                let z = p.z + jsmath::sin(a) * d;
                if w.hole_of(x, z) || w.terrain_h(x, z) < 1.0 {
                    continue;
                }
                let s = self.sample(w, x, z);
                if s.ny < 0.96 {
                    continue;
                }
                if !self.clear_at(w, x, z, r + 1.0, None) {
                    continue;
                }
                if Self::on_road(w, x, z, r + 2.0) {
                    continue;
                }
                return Some(Spot {
                    name: format!("{} MOTOR POOL", isl.name),
                    x,
                    z,
                    y: s.h,
                    yaw: jsmath::atan2(x - p.x, z - p.z),
                    plat: None,
                });
            }
        }
        None
    }
    /// `GR.beach(I, toward)`: a landing beach on island I facing `toward` (default: the carrier).
    pub fn beach(&mut self, w: &mut dyn GroundWorld, isl: &GrIsland, toward: Option<[f64; 2]>) -> Option<Spot> {
        let t0 = match toward {
            Some(t) => t,
            None => match w.carrier() {
                Some(c) => [c.frame.p.x, c.frame.p.z],
                None => [0.0, 0.0],
            },
        };
        let a0 = jsmath::atan2(t0[1] - isl.z, t0[0] - isl.x);
        for k in 0..24 {
            let a = a0 + (if k % 2 == 1 { 1.0 } else { -1.0 }) * (k as f64 / 2.0).ceil() * 0.13;
            let cx = jsmath::cos(a);
            let sz = jsmath::sin(a);
            let mut r = 10.0;
            while r < or(isl.r, 80.0) + 120.0 {
                let x = isl.x + cx * r;
                let z = isl.z + sz * r;
                let h = w.terrain_h(x, z);
                if h > 2.2 {
                    r += 1.5;
                    continue;
                }
                if h < 0.4 {
                    break;
                }
                if (w.terrain_h(x - sz * 2.0, z + cx * 2.0) - w.terrain_h(x + sz * 2.0, z - cx * 2.0)).abs() > 0.4
                    || w.terrain_h(x - cx * 3.0, z - sz * 3.0) - h > 1.2
                {
                    break;
                }
                if !self.clear_at(w, x, z, 2.5, None) || w.hole_of(x, z) {
                    break;
                }
                return Some(Spot {
                    name: format!("{} BEACH", isl.name),
                    x,
                    z,
                    y: h,
                    yaw: jsmath::atan2(cx, sz),
                    plat: None,
                });
            }
        }
        None
    }
    /// `GR.spawns()`: the deck parks, then each friendly island's motor pool and beach.
    pub fn spawns(&mut self, w: &mut dyn GroundWorld) -> Vec<Spot> {
        let mut out = Vec::new();
        for k in 0..DECK_SPOTS.len() {
            if let Some(s) = self.deck_spot(w, k, None, 3.2) {
                out.push(s);
            }
        }
        let isls: Vec<GrIsland> = w.islands().to_vec();
        for isl in &isls {
            if isl.owner == 1 {
                if let Some(s) = self.motor_pool(w, isl, 2.4) {
                    out.push(s);
                }
                if let Some(b) = self.beach(w, isl, None) {
                    out.push(b);
                }
            }
        }
        out
    }
}
