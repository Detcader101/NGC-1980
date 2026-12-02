//! `game/js/units/naval/albatross.js`: ALBATROSS, the task force's 1980 carrier (a Midway / Forrestal-style big deck
//! in haze grey at the game's 0.44 scale: 120 m deck, 28 m wide, flight deck 8 m above the waterline, the angled deck
//! traced from the 1970 plan of USS Midway: [`crate::cv41plan`]).
//!
//! Deck geometry contract (war.js deckY, jetfm.js DECKOPS, main.js spawnSpot): x starboard, z aft, bow at -z. Deck
//! y = 8; straight deck 28 m wide (|x| < 14) from the stern edge z = +60 forward to z = -40, the bow narrowing to 8 m
//! at z = -66; the angled deck's sponson to port from z -25 to 22 (its edge the traced plan's). Island: |x - 10.5| <
//! 2.9, |z - 6| < 9, 17 m over the deck. Catapult x = -2.5 from z = -6 to -50; landing frame through (x -2.5, wire 3)
//! at 13.5 degrees; wires (landing frame) 44, 39.5, 35, 30.5.
//!
//! [`build_albatross`] returns the model (the hull and everything static as one vertex-coloured mesh, the flight deck
//! on its canvas texture, the decals, the lights, the island tower group with its window band and the turning radars,
//! the four mounts, the jet blast deflector, the tug, the three deck-edge lifts with what is parked on them) with the
//! handles the game moves ([`AlbParts`]) and the named places ([`ISLAND_BOXES`], [`island_ladders`], [`ELEVATORS`],
//! [`Albatross::mounts`], [`Albatross::crew`], [`Albatross::parked`]...). [`Albatross::tick`], [`Albatross::set_jbd`]
//! and [`Albatross::lift`] are the JS's `parts.tick` / `setJBD` / `lift`.
//!
//! Left to others: the deck crew are figures (deckcrew.js: their group is here, empty, and their placements are
//! [`Albatross::crew`]); the parked Hornet is jetmodel.js baked (pass its geometry in [`AlbOpts::hornet`]); the deck
//! queries the simulation asks (`localDeck` with the lifts and the parked aircraft, `liftAt`, `boxes`) are the naval
//! simulation's (the plain deck functions are here because the geometry is built from them).

use crate::cv41plan::cv41_edge;
use crate::escort::build_tomcat;
use crate::mounts::{Gun, MountModel, build_phalanx, build_sea_sparrow};
use crate::navkit::{
    DEG, DecalSheet, Grime, Kit, Lcg, StreakOpts, TextOpts, bake, canvas_tex, draw_streak, draw_text, glow_mat,
    hull_mat, merge_geos, rng, shared, t, t_full, tp,
};
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Vector2, Vector3};
use ngc_geo::extrude::shape_geometry;
use ngc_geo::gamemats::{self, Detail, DetailSpec, Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{BoxParams, SphereParams, box_geometry_with, plane_geometry, sphere_geometry_with};
use ngc_geo::{BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// `ALB`
pub struct Dims {
    pub l: f64,
    pub w: f64,
    pub deck: f64,
    pub tower_x: f64,
    pub tower_z: f64,
    pub tower_h: f64,
}
pub const ALB: Dims = Dims { l: 120.0, w: 28.0, deck: 8.0, tower_x: 10.5, tower_z: 6.0, tower_h: 17.0 };
const W: f64 = 28.0;
const DECK: f64 = 8.0;

const HAZE: u32 = 0x7e878f;
const HAZE_D: u32 = 0x6c757d;
const DARK: u32 = 0x2b2e32;
const BLACK: u32 = 0x161718;
const DECKC: u32 = 0x3c3f43;
const YELLOW: u32 = 0xd8b21e;
const WHITE: u32 = 0xe2e2dc;
const GLASS: u32 = 0x1c2a33;

// ------------------------------------------------------------------------------------------- the deck contract

/// airframe.js `DECKOPS` (what the model reads of it).
pub mod deckops {
    pub const CAT_X: f64 = -2.5;
    pub const CAT_Z0: f64 = -6.0;
    pub const CAT_Z1: f64 = -50.0;
    pub const LAND_X: f64 = -2.5;
    pub const WIRES: [f64; 4] = [44.0, 39.5, 35.0, 30.5];
    pub const LAND_ANG: f64 = 13.5 * std::f64::consts::PI / 180.0;
    pub const LAND_PIVOT: [f64; 2] = [-2.5, 35.0];
}

/// airframe.js `landToShip(u, v)`: a point of the landing frame (u across, v along: aft +) in the ship frame. (The same
/// function is `ngc_air::airframe::land_to_ship`; copied here to keep this crate on ngc-core and ngc-geo.)
pub fn land_to_ship(u: f64, v: f64) -> [f64; 2] {
    use deckops::*;
    let a = LAND_ANG;
    let ca = m::cos(a);
    let sa = m::sin(a);
    let u0 = LAND_X;
    let v0 = WIRES[2];
    let ox = LAND_PIVOT[0] - (u0 * ca + v0 * sa);
    let oz = LAND_PIVOT[1] - (-u0 * sa + v0 * ca);
    [ox + u * ca + v * sa, oz - u * sa + v * ca]
}

/// `ANGLED`
pub struct Angled {
    pub ang: f64,
    pub half_w: f64,
    pub corner: [f64; 2],
    pub z0: f64,
    pub z1: f64,
}
pub const ANGLED: Angled = Angled { ang: deckops::LAND_ANG, half_w: 6.0, corner: [-22.8, -19.0], z0: -25.0, z1: 22.0 };

/// `deckHalf(lz)`: the flight deck's half-width at z (the bow narrows from z = -40 to 4 m at z = -66).
pub fn deck_half(lz: f64) -> f64 {
    if lz > 60.0 || lz < -66.0 {
        return 0.0;
    }
    if lz >= -40.0 {
        return W / 2.0;
    }
    4.0 + 10.0 * m::max(0.0, (lz + 66.0) / 26.0).sqrt()
}

fn l0() -> [f64; 2] {
    land_to_ship(deckops::LAND_X, 0.0)
}
fn lk() -> f64 {
    let a = l0();
    let b = land_to_ship(deckops::LAND_X, 100.0);
    (b[0] - a[0]) / (b[1] - a[1])
}

/// `landCentreX(lz)`: the angled centreline's x at z.
pub fn land_centre_x(lz: f64) -> f64 {
    let a = l0();
    a[0] + (lz - a[1]) * lk()
}

/// `landAt(u, v)`: a point of the landing frame (u across, + starboard; v along, aft +) in the ship frame.
pub fn land_at(u: f64, v: f64) -> [f64; 2] {
    land_to_ship(deckops::LAND_X + u, v)
}

/// `deckEdge(lz)`: the port and starboard edges of the flight deck at z, or `None` off the deck.
pub fn deck_edge(lz: f64) -> Option<[f64; 2]> {
    let h = deck_half(lz);
    if h == 0.0 || h.is_nan() {
        return None;
    }
    let mut xp = -h;
    if lz >= ANGLED.z0 && lz <= ANGLED.z1 {
        xp = m::min(xp, cv41_edge(lz)[0]);
    }
    Some([xp, h])
}

/// `ISLAND_BOXES`: the island as solid boxes and walkable roofs, tower frame `[x0, x1, z0, z1, y0, y1]` (y above the
/// flight deck).
pub const ISLAND_BOXES: [[f64; 6]; 15] = [
    [-2.3, 2.6, -8.5, 8.8, 0.0, 3.2],
    [-2.2, 2.5, -8.0, 8.5, 3.2, 6.4],
    [-2.4, 2.5, -7.2, 6.0, 6.4, 9.0],
    [-2.65, 2.65, -6.15, 4.15, 9.0, 13.05],
    [-3.4, 1.0, 0.3, 4.9, 13.15, 15.8],
    [-2.0, 2.2, 5.0, 10.4, 6.4, 17.8],
    [-0.2, 0.4, -1.3, -0.7, 13.3, 28.0],
    [-0.85, 0.85, -4.45, -2.75, 13.3, 17.6],
    [-2.5, 2.6, -6.25, -6.05, 13.3, 14.3],
    [2.45, 2.65, -6.1, 0.4, 13.3, 14.3],
    [-2.6, -2.4, -4.95, 0.4, 13.3, 14.3],
    [-3.68, -3.5, -6.9, 5.2, 6.4, 7.4],
    [-3.6, -2.2, 5.08, 5.22, 6.4, 7.4],
    [-3.65, -3.25, -7.22, -7.08, 6.4, 7.4],
    [-3.9, -2.5, -4.4, -2.0, 9.0, 9.2],
];

/// `islandFloor(tx, tz)`: the height above the flight deck of what you stand on at tower-frame (tx, tz), or `None`
/// off the island.
pub fn island_floor(tx: f64, tz: f64) -> Option<f64> {
    if tx < -3.7 || tx > 2.9 || tz < -9.0 || tz > 9.2 {
        return None;
    }
    let mut h = None;
    if tx >= -3.62 && tx < -2.3 && tz >= -7.2 && tz <= 5.2 {
        h = Some(6.4);
    }
    if tx >= -2.3 && tx <= 2.6 && tz >= -8.5 && tz <= 8.8 {
        h = Some(9.0);
    }
    if tx >= -2.0 && tx <= 2.2 && tz >= 5.9 && tz <= 10.4 {
        h = Some(17.8);
    }
    if tx >= -2.65 && tx <= 2.65 && tz >= -6.15 && tz <= 4.15 {
        h = Some(13.3);
    }
    if tx >= -2.5 && tx <= 2.65 && tz >= -6.15 && tz <= 0.5 {
        h = Some(13.33);
    }
    if tx >= -3.4 && tx <= 1.0 && tz >= 0.3 && tz <= 4.9 {
        h = Some(15.8);
    }
    h
}

/// `waterHalf(z)`: the hull's half-beam at the waterline.
pub fn water_half(z: f64) -> f64 {
    if z < -60.0 || z > 57.0 {
        return 0.0;
    }
    if z < -18.0 {
        let t = m::min(1.0, (-18.0 - z) / 42.0);
        return 10.6 * m::max(0.0, 1.0 - t * t).sqrt() * (1.0 - 0.15 * t);
    }
    if z > 30.0 { 10.6 - (z - 30.0) / 27.0 * 2.6 } else { 10.6 }
}

/// `localDeck(lx, lz)`: the height above the waterline of what you stand on (the deck and the island block), or
/// -1e9 off the ship.
pub fn local_deck(lx: f64, lz: f64) -> f64 {
    let mut h = -1e9;
    if let Some(e) = deck_edge(lz)
        && lx > e[0] * 0.985
        && lx < e[1] * 0.985
    {
        h = DECK;
    }
    if (lx - ALB.tower_x).abs() < 2.9 && (lz - ALB.tower_z).abs() < 9.0 {
        h = DECK + ALB.tower_h;
    }
    h
}

// ------------------------------------------------------------------------------------------- hull

/// One ring of `hullRings`: z and the half-section's points (x, y), keel to deck edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub z: f64,
    pub pts: Vec<[f64; 2]>,
}

/// `hullRings(dhf = deckHalf)`
pub fn hull_rings(dhf: &dyn Fn(f64) -> f64) -> Vec<Ring> {
    let mut rings = Vec::new();
    let zs = [
        57.0, 54.0, 48.0, 40.0, 28.0, 12.0, -4.0, -18.0, -28.0, -36.0, -42.0, -48.0, -53.0, -57.0, -60.0, -62.5, -64.5,
        -66.0,
    ];
    for z in zs {
        let mut hb = 10.6;
        if z < -18.0 {
            let t = m::min(1.0, (-18.0 - z) / 42.0);
            hb = 10.6 * m::max(0.0, 1.0 - t * t).sqrt() * (1.0 - 0.15 * t);
        }
        if z > 30.0 {
            hb = 10.6 - (z - 30.0) / 27.0 * 2.6;
        }
        let dh = dhf(z);
        let ystem = if z < -60.0 { (-60.0 - z) / 6.0 * 6.8 } else { -4.2 };
        let hh = if z < -36.0 { m::max(hb + 0.6, dh - 1.2) } else { m::min(12.2, dh - 1.8) };
        let yb = if z < -60.0 { ystem } else { -4.2 };
        let st = z < -60.0;
        let k = if st { 0.0 } else { 1.0 };
        let mut pts = vec![
            [0.0, yb],
            [m::max(0.0, hb - 2.2) * k, yb],
            [hb * 0.98 * k, if st { yb } else { -2.4 }],
            [hb * k, if st { m::max(yb, -0.7) } else { -0.7 }],
            [hb * k, m::max(yb, 0.7)],
            [hb + (hh - hb) * 0.55, m::max(yb + 0.3, 2.6)],
            [hh, m::max(yb + 0.6, 4.2)],
            [hh, 6.9],
            [dh, 7.45],
            [dh, DECK],
        ];
        if st {
            pts[5][0] = dh * 0.35;
            pts[6][0] = dh * 0.75;
        }
        rings.push(Ring { z, pts });
    }
    rings
}

/// `buildHull(kit, dhf, C = { hull, dark }, fantail = true)`
pub fn build_hull(kit: &mut Kit, dhf: &dyn Fn(f64) -> f64, c_hull: u32, c_dark: u32, fantail: bool) -> Vec<Ring> {
    let rings = hull_rings(dhf);
    for sd in [1.0f64, -1.0] {
        let mut r: Vec<Vec<[f64; 3]>> =
            rings.iter().map(|r| r.pts.iter().map(|&[x, y]| [x * sd, y, r.z]).collect()).collect();
        if sd < 0.0 {
            r.reverse();
        }
        kit.loft(&r, c_hull);
    }
    // transom (stern plate) at z = 57: the ring outline closed
    let st = &rings[0].pts;
    let mut outline: Vec<Vector2> = st.iter().map(|&[x, y]| Vector2::new(x, y)).collect();
    outline.extend(st.iter().rev().map(|&[x, y]| Vector2::new(-x, y)));
    let g = shape_geometry(&Shape::from_points(&outline), 12);
    kit.add_hex(&g, c_dark, Some(&tp(0.0, 0.0, 57.0)));
    if !fantail {
        return rings;
    }
    // fantail: the flight deck overhang aft of the transom, with the stern gallery under it
    kit.bx(W, 0.55, 3.2, c_hull, 0.0, DECK - 0.27, 58.4);
    kit.bx(W - 4.0, 1.6, 0.3, c_dark, 0.0, 6.3, 57.2);
    let mut x = -12.0;
    while x <= 12.0 {
        kit.bx(0.25, 1.6, 2.8, c_dark, x, 6.6, 58.4);
        x += 4.0;
    }
    rings
}

// ------------------------------------------------------------------------------------------- island

/// A box with some faces collapsed (degenerate triangles: each triangle onto its first corner). Faces: +x -x +y -y
/// +z -z.
fn open_box(w: f64, h: f64, d: f64, faces: &[usize]) -> BufferGeometry {
    let mut g = box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() }).to_non_indexed();
    let p = g.attribute_mut("position").unwrap();
    for &f in faces {
        for i in f * 6..f * 6 + 6 {
            let j = i - (i % 3);
            let (x, y, z) = (p.get_x(j), p.get_y(j), p.get_z(j));
            p.set_xyz(i, x, y, z);
        }
    }
    g
}

/// `islandRoofs(kit)`: the outside of the faces buildIsland() collapses.
fn island_roofs(kit: &mut Kit) {
    kit.push(&tp(ALB.tower_x, DECK, ALB.tower_z));
    let (h, hd) = (HAZE, HAZE_D);
    let plane = |kit: &mut Kit, x0: f64, x1: f64, z0: f64, z1: f64, y: f64, up: bool| {
        let g = plane_geometry(x1 - x0, z1 - z0, 1.0, 1.0);
        kit.add_hex(
            &g,
            h,
            Some(&t((x0 + x1) / 2.0, y, (z0 + z1) / 2.0, if up { -PI / 2.0 } else { PI / 2.0 }, 0.0, 0.0)),
        );
    };
    plane(kit, -2.3, 2.6, -8.5, -8.0, 3.2, true);
    plane(kit, -2.3, 2.6, 8.5, 8.8, 3.2, true);
    plane(kit, -2.3, -2.2, -8.0, 8.5, 3.2, true);
    plane(kit, 2.5, 2.6, -8.0, 8.5, 3.2, true);
    plane(kit, -2.2, 2.5, -8.0, -7.2, 6.4, true);
    plane(kit, -2.2, 2.5, 6.0, 8.5, 6.4, true);
    plane(kit, -2.4, -2.2, -7.2, 6.0, 6.4, false);
    plane(kit, -2.4, 2.5, -7.2, -6.15, 9.0, true);
    plane(kit, -2.4, 2.5, 4.15, 6.0, 9.0, true);
    plane(kit, -2.5, -2.4, -6.0, 4.0, 9.0, false);
    for sd in [-1.0f64, 1.0] {
        kit.bx(0.15, 0.2, 10.3, hd, sd * 2.575, 9.0, -1.0);
    }
    for z in [-6.075, 4.075] {
        kit.bx(5.0, 0.1, 0.15, hd, 0.0, 9.05, z);
    }
    kit.pop();
}

fn tri_geo(pos: &[f64]) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    g
}

/// `buildIsland(kit, glow, sheet)`: in the tower's frame (origin (TOWER_X, DECK, TOWER_Z)).
fn build_island(kit: &mut Kit, glow: &mut Kit, sheet: &mut DecalSheet) {
    let tw = tp(ALB.tower_x, DECK, ALB.tower_z);
    kit.push(&tw);
    glow.push(&tw);
    let (h, hd) = (HAZE, HAZE_D);
    let open = |kit: &mut Kit, w: f64, hh: f64, d: f64, c: u32, x: f64, y: f64, z: f64, faces: &[usize]| {
        let g = open_box(w, hh, d, faces);
        kit.add_hex(&g, c, Some(&tp(x, y, z)));
    };
    open(kit, 4.9, 3.2, 17.3, h, 0.15, 1.6, 0.15, &[2]); // O-3 / O-4 levels
    open(kit, 4.7, 3.2, 16.5, h, 0.15, 4.8, 0.25, &[2, 3]); // O-5 / O-6
    open(kit, 4.9, 2.6, 13.2, h, 0.05, 7.7, -0.6, &[2, 3]); // O-7: flag bridge
    open(kit, 5.0, 4.0, 10.0, h, 0.0, 11.0, -1.0, &[3]); // O-8 / O-9: navigation bridge
    open(kit, 5.3, 0.2, 10.3, hd, 0.0, 9.0, -1.0, &[0, 1, 2, 3, 4, 5]); // bridge deck lip
    kit.bx(5.3, 0.25, 10.3, hd, 0.0, 13.05, -1.0); // bridge roof
    open(kit, 4.95, 0.75, 13.25, GLASS, 0.05, 7.95, -0.6, &[2, 3]);
    kit.bx(4.4, 2.5, 4.6, h, -1.2, 14.4, 2.6);
    open(kit, 4.5, 1.4, 4.7, GLASS, -1.2, 14.8, 2.6, &[2, 3]);
    kit.bx(4.6, 0.2, 4.8, hd, -1.2, 15.7, 2.6);
    // bridge wings and the port catwalk at the O-7 level
    for sd in [-1.0f64, 1.0] {
        let z = if sd < 0.0 { -3.2 } else { -4.6 };
        kit.bx(1.4, 0.15, 2.4, hd, sd * 3.2, 9.05, z);
        kit.rail(&[[sd * 2.5, 9.1, z - 1.2], [sd * 3.9, 9.1, z - 1.2], [sd * 3.9, 9.1, z + 1.2]], 1.0, hd, 0.8, 0.03);
    }
    kit.bx(1.25, 0.15, 12.4, hd, -3.0, 6.325, -1.0);
    let mut z = -6.6;
    while z <= 4.8 {
        let g =
            tri_geo(&[0.0, 0.0, 0.0, 0.0, -1.1, 0.0, -1.2, 0.0, 0.0, 0.0, 0.0, 0.0, -1.2, 0.0, 0.0, 0.0, -1.1, 0.0]);
        kit.add_hex(&g, hd, Some(&tp(-2.38, 6.25, z))); // brackets
        z += 2.85;
    }
    kit.rail(&[[-3.58, 6.4, -6.9], [-3.58, 6.4, 5.15], [-2.25, 6.4, 5.15]], 1.0, hd, 1.0, 0.03);
    kit.rail(&[[-3.58, 6.4, -7.15], [-3.3, 6.4, -7.15]], 1.0, hd, 1.0, 0.03);
    // funnel: aft, raked aft, with the black-topped uptakes
    kit.push(&t(0.1, 0.0, 6.4, 6.0 * DEG, 0.0, 0.0));
    kit.bx(4.2, 8.2, 4.6, h, 0.0, 13.2, 0.0);
    kit.bx(4.3, 0.55, 4.7, BLACK, 0.0, 17.55, 0.05);
    for [x, z] in [[-0.9, -0.8], [0.9, -0.8], [0.0, 0.9]] {
        kit.cyl(0.45, 0.5, 1.0, 0x1a1a1a, x, 18.2, z, 0.0, 0.0, 0.0, 8.0);
    }
    kit.bx(4.3, 0.3, 4.7, hd, 0.0, 16.6, 0.0);
    kit.pop();
    // the SPS-48's tower at the forward end of the island top, a railed platform on it
    kit.bx(1.7, 4.3, 1.7, h, 0.0, 15.45, -3.6);
    kit.bx(2.3, 0.15, 2.3, hd, 0.0, 17.6, -3.6);
    kit.rail(
        &[
            [-1.15, 17.65, -4.75],
            [1.15, 17.65, -4.75],
            [1.15, 17.65, -2.45],
            [-1.15, 17.65, -2.45],
            [-1.15, 17.65, -4.75],
        ],
        0.8,
        hd,
        0.8,
        0.025,
    );
    for y in [14.4, 15.6, 16.8] {
        kit.bx(0.04, 0.5, 0.9, 0x23272b, 0.86, y, -3.6); // the tower's louvres
    }
    // island top deck and the mast
    kit.bx(5.0, 0.25, 6.6, hd, 0.0, 13.2, -2.8);
    kit.rail(&[[-2.5, 13.3, -6.1], [2.5, 13.3, -6.1], [2.5, 13.3, 0.4]], 0.9, hd, 0.9, 0.03);
    kit.rail(&[[-2.5, 13.3, -4.95], [-2.5, 13.3, 0.4]], 0.9, hd, 0.9, 0.03);
    {
        let (y0, y1, bx, tx, cz) = (13.3, 21.3, 1.25, 0.55, -1.0);
        let corner = |y: f64, k: f64, sx: f64, sz: f64| -> [f64; 3] {
            let t = (y - y0) / (y1 - y0);
            let h = bx + (tx - bx) * t * k;
            [0.1 + sx * h, y, cz + sz * h]
        };
        let c = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        for [sx, sz] in c {
            kit.rod(corner(y0, 1.0, sx, sz), corner(y1, 1.0, sx, sz), 0.09, hd, 5.0);
        }
        let mut y = y0 + 2.0;
        while y < y1 - 0.5 {
            for i in 0..4 {
                let [ax, az] = c[i];
                let [bxx, bz] = c[(i + 1) % 4];
                kit.rod(corner(y, 1.0, ax, az), corner(y, 1.0, bxx, bz), 0.04, hd, 4.0);
                kit.rod(corner(y - 2.0, 1.0, ax, az), corner(y, 1.0, bxx, bz), 0.035, hd, 4.0);
            }
            y += 2.0;
        }
    }
    let mast = [0.1, 21.3, -1.0];
    let top = [0.1, 28.6, -1.0];
    kit.rod(mast, top, 0.17, hd, 6.0);
    // SPS-10 on its platform on the pole
    kit.bx(1.5, 0.12, 1.2, hd, 0.1, 26.0, -1.0);
    kit.box_r(1.5, 0.5, 0.06, 0x50565c, 0.1, 26.45, -1.75, 0.25, 0.0, 0.0);
    kit.rod([0.1, 26.1, -1.0], [0.1, 26.4, -1.55], 0.04, hd, 4.0);
    kit.bx(2.8, 0.18, 2.4, hd, 0.1, 21.4, -1.0); // the SPS-43A platform
    kit.rail(
        &[[-1.3, 21.5, -2.2], [1.5, 21.5, -2.2], [1.5, 21.5, 0.2], [-1.3, 21.5, 0.2], [-1.3, 21.5, -2.2]],
        0.6,
        hd,
        0.7,
        0.025,
    );
    kit.rod([-3.2, 25.2, -1.0], [3.4, 25.2, -1.0], 0.07, hd, 4.0);
    kit.rod([-2.2, 27.0, -1.0], [2.4, 27.0, -1.0], 0.06, hd, 4.0); // yardarms
    kit.cyl(0.42, 0.42, 1.0, 0xc8c8c0, 0.1, 29.2, -1.0, 0.0, 0.0, 0.0, 10.0);
    kit.cyl(0.2, 0.02, 1.4, 0xc8c8c0, 0.1, 30.4, -1.0, 0.0, 0.0, 0.0, 6.0); // TACAN + whip
    for [x, y] in [[-1.6, 19.4], [1.7, 19.4]] {
        kit.sphere(0.32, 0xd0d0c8, x, y, -0.5, 1.0, 1.0, 1.0, 8.0, 5.0); // ESM domes
    }
    kit.bx(0.9, 0.15, 0.9, hd, -1.55, 19.0, -0.5);
    kit.bx(0.9, 0.15, 0.9, hd, 1.65, 19.0, -0.5);
    // SPN-35 radome on the aft island, SPN-42 dishes, searchlights
    kit.cyl(0.25, 0.3, 2.2, hd, 0.3, 17.8, 9.6, 0.0, 0.0, 0.0, 10.0);
    kit.sphere(0.9, 0xd8d8d0, 0.3, 19.4, 9.6, 1.0, 0.95, 1.0, 12.0, 6.0);
    kit.bx(1.6, 0.15, 1.6, hd, -1.6, 16.1, -3.2);
    kit.sphere(0.6, 0xc8c8c2, -1.6, 16.8, -3.2, 1.0, 1.0, 0.45, 10.0, 6.0);
    for [x, z] in [[-2.6, -5.2], [2.6, -5.2]] {
        kit.cyl(0.25, 0.25, 0.4, hd, x, 13.6, z, PI / 2.0, 0.0, 0.0, 8.0);
    }
    // life-raft canisters, doors and ladders on the deck side
    for i in 0..6 {
        for k in 0..2 {
            kit.cyl(
                0.25,
                0.25,
                0.9,
                0xe9e7df,
                2.75,
                3.6 + k as f64 * 0.55,
                1.6 + i as f64 * 1.0,
                PI / 2.0,
                0.0,
                0.0,
                8.0,
            );
        }
    }
    kit.bx(0.2, 1.3, 6.2, hd, 2.62, 3.85, 4.1);
    // watertight doors (the middle one shrunk to nothing, not dropped: the kit's rng)
    for z in [-6.8, -1.0, 4.8] {
        let mid = z == -1.0;
        kit.bx(
            if mid { 1e-4 } else { 0.08 },
            if mid { 1e-4 } else { 1.9 },
            if mid { 1e-4 } else { 0.85 },
            DARK,
            -2.27,
            0.95,
            z,
        );
    }
    for z in [-7.6, 6.5] {
        kit.rod([-2.4, 0.0, z], [-2.4, 3.2, z - 1.6], 0.04, hd, 4.0);
        kit.rod([-2.4, 0.0, z + 0.6], [-2.4, 3.2, z - 1.0], 0.04, hd, 4.0);
    }
    // hull number on both island faces (white, black shadow): decals
    let num = sheet.draw(0, 2.0, 1.0, "drawText '44' { size: 0.95, shadow: '#151515', stretch: 0.9 }", |x, w, h| {
        draw_text(x, w, h, "44", &TextOpts { size: 0.95, shadow: Some("#151515"), stretch: 0.9, ..TextOpts::default() })
    });
    let mk = kit.top();
    sheet.place(num, &Matrix4::multiply_matrices(&mk, &t(2.57, 4.6, -3.6, 0.0, PI / 2.0, 0.0)), 6.4, 4.4, false);
    sheet.place(num, &Matrix4::multiply_matrices(&mk, &t(-2.27, 4.6, -3.6, 0.0, -PI / 2.0, 0.0)), 6.4, 4.4, false);
    // rust weeping from the bridge-deck scuppers and soot on the funnel
    let rs = sheet.draw(3, 1.0, 2.0, "drawStreak rng(11) { a: 0.6, n: 4 }", |x, w, h| {
        draw_streak(x, w, h, &mut rng(11.0), &StreakOpts { a: 0.6, n: 4, ..StreakOpts::default() })
    });
    for [zz, y] in [[-4.0, 8.9], [2.5, 8.9], [-1.0, 12.9]] {
        sheet.place(rs, &Matrix4::multiply_matrices(&mk, &t(2.58, y - 1.6, zz, 0.0, PI / 2.0, 0.0)), 1.6, 3.2, false);
        sheet.place(
            rs,
            &Matrix4::multiply_matrices(&mk, &t(-2.53, y - 1.6, zz + 1.0, 0.0, -PI / 2.0, 0.0)),
            1.6,
            3.2,
            false,
        );
    }
    // red obstruction lights on the mast, the masthead light
    for [x, y, z] in [[0.1, 30.9, -1.0], [-3.2, 25.3, -1.0], [3.4, 25.3, -1.0]] {
        glow.bx(0.18, 0.18, 0.18, 0xff2a1a, x, y, z);
    }
    kit.pop();
    glow.pop();
}

// ------------------------------------------------------------------------------------------- ladders

/// A ladder (`ISLAND_LADDERS`, `STERN_LADDER`): ship frame; the climber faces (-sin yaw, -cos yaw), into the rungs;
/// y0, y1 above the waterline; `top`: where the climber steps off, from (lx, lz).
#[derive(Clone, Debug, PartialEq)]
pub struct Ladder {
    pub ship: &'static str,
    pub side: Option<u8>,
    pub name: &'static str,
    pub lx: f64,
    pub lz: f64,
    pub yaw: f64,
    pub y0: f64,
    pub y1: f64,
    pub w: f64,
    pub top: [f64; 2],
    pub cage: bool,
    pub rope: bool,
    pub drawn: bool,
}

#[allow(clippy::too_many_arguments)]
fn il(tx: f64, tz: f64, y0: f64, y1: f64, top: [f64; 2], name: &'static str, cage: bool) -> Ladder {
    Ladder {
        ship: "carrier",
        side: Some(1),
        name,
        lx: ALB.tower_x + tx,
        lz: ALB.tower_z + tz,
        yaw: -PI / 2.0,
        y0: DECK + y0,
        y1: DECK + y1,
        w: 0.6,
        top,
        cage,
        rope: false,
        drawn: true,
    }
}

/// `ISLAND_LADDERS`: up the island's port face (deck -> the O-7 catwalk -> the island top deck, the upper flight caged).
pub fn island_ladders() -> [Ladder; 2] {
    [
        il(-2.42, -7.65, 0.0, 6.4, [-0.6, 0.95], "ISLAND LADDER", false),
        il(-2.76, -5.45, 6.4, 13.33, [0.9, 0.0], "ISLAND LADDER (UPPER)", true),
    ]
}

/// `STERN_LADDER`: the Jacob's ladder off the fantail.
pub fn stern_ladder() -> Ladder {
    Ladder {
        ship: "carrier",
        side: None,
        name: "STERN LADDER (JACOB'S)",
        lx: -7.0,
        lz: 60.25,
        yaw: 0.0,
        y0: -1.6,
        y1: DECK,
        w: 0.6,
        top: [0.0, -1.25],
        cage: false,
        rope: true,
        drawn: true,
    }
}

/// `buildLadderGeo(kit, L)`: rails, rungs, the grab handles over the top and (cage) hoops.
pub fn build_ladder_geo(kit: &mut Kit, l: &Ladder) {
    let fx = -m::sin(l.yaw);
    let fz = -m::cos(l.yaw);
    let rx = -fz;
    let rz = fx;
    let h = l.y1 - l.y0;
    let ox = l.lx + fx * 0.06;
    let oz = l.lz + fz * 0.06;
    let p = |a: f64, y: f64, b: f64| [ox + rx * a - fx * b, l.y0 + y, oz + rz * a - fz * b];
    let rail = if l.rope { 0x8a7a5a } else { 0x4a5056 };
    let rung = if l.rope { 0x6a4e30 } else { 0x50565c };
    let top = if l.rope { 0.0 } else { 0.9 };
    for sd in [-1.0f64, 1.0] {
        let a = sd * l.w / 2.0;
        kit.rod(p(a, 0.0, 0.0), p(a, h + top, 0.0), if l.rope { 0.02 } else { 0.03 }, rail, 5.0);
        if !l.rope && l.top[0] * fx + l.top[1] * fz > 0.0 {
            kit.rod(p(a, h + top, 0.0), p(a, h + top, -0.35), 0.03, rail, 5.0);
        }
        if !l.rope {
            let mut y = 1.2;
            while y < h - 0.2 {
                kit.rod(p(a, y, 0.0), p(a, y, -0.14), 0.025, rail, 4.0);
                y += 2.4;
            }
        }
    }
    let mut y = 0.15;
    while y < h {
        kit.rod(p(-l.w / 2.0, y, 0.0), p(l.w / 2.0, y, 0.0), if l.rope { 0.03 } else { 0.018 }, rung, 4.0);
        y += 0.3;
    }
    if l.cage {
        let hoop = |y: f64| -> Vec<[f64; 3]> {
            (0..=10)
                .map(|i| {
                    let a = PI * i as f64 / 10.0;
                    p(m::cos(a) * (l.w / 2.0 + 0.12), y, m::sin(a) * 0.82)
                })
                .collect()
        };
        let mut ys = Vec::new();
        let mut y = 2.3;
        while y < h + 0.9 {
            ys.push(y);
            y += 0.9;
        }
        for &y in &ys {
            let pp = hoop(y);
            for i in 0..pp.len() - 1 {
                kit.rod(pp[i], pp[i + 1], 0.016, rail, 3.0);
            }
        }
        for i in [1, 3, 5, 7, 9] {
            let a = hoop(ys[0])[i];
            let b = hoop(ys[ys.len() - 1])[i];
            kit.rod(a, b, 0.014, rail, 3.0);
        }
    }
}

// ------------------------------------------------------------------------------------------- the flight deck

/// The deck texture's frame: canvas px x -> (x - DT_X0) * PXM, z -> (z + 66) * PXM.
pub const DT_X0: f64 = -25.0;
pub const DT_X1: f64 = 14.4;
pub const DT_H: f64 = 2304.0;
pub const PXM: f64 = DT_H / 126.0;
/// `DT_W = Math.round((DT_X1 - DT_X0) * PXM)`
pub fn dt_w() -> f64 {
    m::round((DT_X1 - DT_X0) * PXM)
}

/// An elevator's platform in the ship frame (`ELEVATORS`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elevator {
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
}

/// `ELEVATORS`: the three deck-edge lifts, outboard of the deck edge.
pub const ELEVATORS: [Elevator; 3] = [
    Elevator { x0: 14.0, x1: 23.0, z0: -24.0, z1: -10.0 },
    Elevator { x0: 14.0, x1: 23.0, z0: 17.0, z1: 30.0 },
    Elevator { x0: -23.0, x1: -14.0, z0: -38.0, z1: -25.0 },
];
pub const LIFT_UP: f64 = DECK;
pub const LIFT_DOWN: f64 = 4.25;

/// The name of the deck's canvas texture (deckTexture(): `DT_W` x `DT_H`, sRGB, anisotropy 4: the non-skid, padeyes,
/// tyre marks, the angled deck's lines, the wires' bands and numbers, both catapults' slots, the JBD outline, the lift
/// hazard strips, taxi lines, the bow's "44" and the deck-edge line): drawn by the renderer.
pub const DECK_TEXTURE: &str = "albatross.deck";
/// The decal atlas (DecalSheet 1024 x 1024, 8 x 8 cells): [`Albatross::sheet`] keeps what each cell shows.
pub const DECAL_TEXTURE: &str = "albatross.decals";

/// `deckMat(map)`: the flight deck as rough non-skid (RenderKit concrete with its own detail).
pub fn deck_mat(map: &str) -> Material {
    let d = Detail {
        dust: Some(0.05),
        wear: Some(0.0),
        scale: Some(0.7),
        panel: Some(3.2),
        streak: Some(0.0),
        dust_color: Some(0x4c4c4a),
        ..Detail::default()
    };
    gamemats::pbr(
        || unreachable!("RenderKit surface is on"),
        Some(0xffffff),
        &Opts {
            map: Some(map.to_string()),
            rk: Rk::Spec { role: Some("concrete"), detail: DetailSpec::Preset(d) },
            ..Opts::default()
        },
        "paint",
        None,
    )
}

/// `deckOutline(inset = 0)`: the flight deck's outline (x, z), starboard edge stern to bow then port edge bow to stern;
/// `inset` pulls it in by that many metres.
pub fn deck_outline(inset: f64) -> Vec<[f64; 2]> {
    let mut zs = Vec::new();
    let mut z = 60.0;
    while z >= -66.0 {
        zs.push(z);
        if z == -25.0 {
            zs.push(z - 0.001);
        }
        z -= 0.5;
    }
    let mut st = Vec::new();
    let mut pt = Vec::new();
    for z in zs {
        if let Some(e) = deck_edge(m::max(-65.99, m::min(59.99, z))) {
            st.push([e[1] - inset, z]);
            pt.push([e[0] + inset, z]);
        }
    }
    pt.reverse();
    st.extend(pt);
    st
}

/// `px(x)`: the deck texture's canvas x of ship x.
fn px(x: f64) -> f64 {
    (x - DT_X0) * PXM
}
/// `pz(z)`: the deck texture's canvas y of ship z.
fn pz(z: f64) -> f64 {
    (z + 66.0) * PXM
}

/// `deckTexture()`: the flight deck's paint, [`DECK_TEXTURE`], on a `DT_W` x `DT_H` canvas (720 x 2304).
pub fn deck_texture(measure: &Measure) -> Tape {
    canvas_tex(dt_w(), DT_H, measure, |x, w, h| draw_deck(x, w, h, &mut rng(42.0)))
}

/// `deckTexture()`'s drawing, `canvasTex(DT_W, DT_H, (x, w, h) => ...)`, with its generator (`rng(42)` in the JS):
/// call for call. It draws 132,130 numbers from `r`, in this order: the non-skid patches (70 x 5), the grit (26,000 x
/// 5), the tyre marks (90 x 6), the oil stains (40 x 7), the deck-edge scuffs (160 x 6).
pub fn draw_deck(x: &mut Ctx2d, w: f64, h: f64, r: &mut Lcg) {
    x.set_fill_style("#3d4044");
    x.fill_rect(0.0, 0.0, w, h);
    // non-skid recoat patches (slightly different greys), then grit (`54 + r() * 14 | 0`: an int32, printed as one)
    for _ in 0..70 {
        let g = m::to_int32(54.0 + r.f() * 14.0);
        x.set_fill_style(&format!("rgba({},{},{},0.45)", g, g + 2, g + 5));
        let (a, b, c, d) = (r.f() * w, r.f() * h, 30.0 + r.f() * 140.0, 30.0 + r.f() * 160.0);
        x.fill_rect(a, b, c, d);
    }
    for _ in 0..26000 {
        let g = m::to_int32(46.0 + r.f() * 26.0);
        x.set_fill_style(&format!("rgb({},{},{})", g, g + 2, g + 4));
        let (a, b, c, d) = (r.f() * w, r.f() * h, 1.0 + r.f() * 2.0, 1.0 + r.f() * 2.0);
        x.fill_rect(a, b, c, d);
    }
    // tie-down padeyes: a grid every 1.6 m
    x.set_fill_style("rgba(20,20,22,0.55)");
    let mut zz = -64.0;
    while zz < 60.0 {
        let mut xx = -13.0;
        while xx < 14.0 {
            x.fill_rect(px(xx) - 1.5, pz(zz) - 1.5, 3.0, 3.0);
            xx += 1.6;
        }
        zz += 1.6;
    }
    // tyre marks and rubber in the landing area, exhaust soot behind the catapult
    for _ in 0..90 {
        let xx = -2.5 + (r.f() - 0.5) * 7.0;
        let z0 = 22.0 + r.f() * 30.0;
        let len = 6.0 + r.f() * 22.0;
        x.set_stroke_style(&format!("rgba(14,14,14,{})", js_num_str(0.12 + r.f() * 0.25)));
        x.set_line_width(2.0 + r.f() * 4.0);
        x.begin_path();
        x.move_to(px(xx), pz(z0));
        let x1 = px(xx + (r.f() - 0.5) * 0.8);
        x.line_to(x1, pz(z0 - len));
        x.stroke();
    }
    {
        let g = x.create_radial_gradient(px(-2.5), pz(6.0), 4.0, px(-2.5), pz(6.0), 110.0);
        x.add_color_stop(g, 0.0, "rgba(10,10,10,0.5)");
        x.add_color_stop(g, 1.0, "rgba(10,10,10,0)");
        x.set_fill_gradient(g);
        x.fill_rect(px(-10.0), pz(0.0), px(5.0) - px(-10.0), pz(14.0) - pz(0.0));
    }
    // oil and hydraulic stains where aircraft park
    for _ in 0..40 {
        let xx = 4.0 + r.f() * 9.5;
        let zz = -50.0 + r.f() * 108.0;
        let rgb = if r.f() < 0.5 { "18,16,14" } else { "40,32,22" };
        x.set_fill_style(&format!("rgba({rgb},{})", js_num_str(0.25 + r.f() * 0.3)));
        x.begin_path();
        let (rx, ry, rot) = (4.0 + r.f() * 12.0, 3.0 + r.f() * 9.0, r.f() * 3.0);
        x.ellipse(px(xx), pz(zz), rx, ry, rot, 0.0, 6.283);
        x.fill();
    }
    let line = |x: &mut Ctx2d, x0: f64, z0: f64, x1: f64, z1: f64, col: &str, wpx: f64, dash: &[f64]| {
        x.set_stroke_style(col);
        x.set_line_width(wpx);
        x.set_line_dash(dash);
        x.begin_path();
        x.move_to(px(x0), pz(z0));
        x.line_to(px(x1), pz(z1));
        x.stroke();
        x.set_line_dash(&[]);
    };
    // the ANGLED DECK's landing area as on Midway in 1979-81: solid white edge lines, the dashed white centreline, a
    // yellow foul line outboard of the starboard edge; the stern ramp's red and white
    let ln_l = |x: &mut Ctx2d, u0: f64, v0: f64, u1: f64, v1: f64, col: &str, wpx: f64, dash: &[f64]| {
        let [a, b] = land_at(u0, v0);
        let [c, d] = land_at(u1, v1);
        line(x, a, b, c, d, col, wpx, dash);
    };
    let v_s = (60.0 - l0()[1]) / m::cos(ANGLED.ang) + 1.5;
    let v_f = -40.0;
    x.save();
    x.begin_path();
    for (i, &[xx, zz]) in deck_outline(0.0).iter().enumerate() {
        if i > 0 {
            x.line_to(px(xx), pz(zz));
        } else {
            x.move_to(px(xx), pz(zz));
        }
    }
    x.close_path();
    x.clip();
    x.begin_path();
    x.rect(0.0, pz(-24.6), w, h);
    x.clip(); // the landing area ends at the angled deck's forward edge
    let hw = ANGLED.half_w;
    ln_l(x, -hw, v_s, -hw, v_f, "#dcdcd4", 5.0, &[]);
    ln_l(x, hw, v_s, hw, v_f, "#dcdcd4", 5.0, &[]);
    ln_l(x, 0.0, v_s, 0.0, v_f, "#e4e4dc", 5.0, &[3.0 * PXM, 3.0 * PXM]);
    ln_l(x, hw + 1.4, v_s, hw + 1.4, v_f, "#c9a51c", 4.0, &[]);
    x.restore();
    let mut xx = -13.5;
    while xx < 14.0 {
        x.set_fill_style(if m::round(xx) % 4.0 == 0.0 { "#d8d8d0" } else { "#b02a20" });
        x.fill_rect(px(xx), pz(58.6), 2.0 * PXM, pz(60.0) - pz(58.6));
        xx += 2.0;
    }
    // arresting-gear wire positions (across the angled deck): a worn band under each, small numbers on the port side
    for (i, &wv) in deckops::WIRES.iter().enumerate() {
        x.save();
        x.set_stroke_style("rgba(25,25,25,0.6)");
        x.set_line_width(8.0);
        ln_l(x, -hw - 0.6, wv, hw + 0.6, wv, "rgba(25,25,25,0.6)", 8.0, &[]);
        x.restore();
        let [nx, nz] = land_at(-hw - 1.6, wv);
        x.set_fill_style("#d8d8d0");
        x.set_font("bold 22px sans-serif");
        x.set_text_align("center");
        x.fill_text(&(i + 1).to_string(), px(nx), pz(nz) + 8.0);
    }
    // cat 2 (starboard bow, shut for the game) drawn as on the real deck: its shuttle slot
    x.set_fill_style("#121314");
    x.fill_rect(px(4.5) - 2.0, pz(-52.0), 4.0, pz(-8.0) - pz(-52.0));
    x.set_fill_style("#7a7c7e");
    x.fill_rect(px(4.5) - 6.0, pz(-52.0), 2.0, pz(-8.0) - pz(-52.0));
    x.fill_rect(px(4.5) + 4.0, pz(-52.0), 2.0, pz(-8.0) - pz(-52.0));
    // catapult: the shuttle slot, its edges and the yellow centreline
    x.set_fill_style("#121314");
    x.fill_rect(px(-2.5) - 2.0, pz(-52.0), 4.0, pz(-5.0) - pz(-52.0));
    x.set_fill_style("#7a7c7e");
    x.fill_rect(px(-2.5) - 6.0, pz(-52.0), 2.0, pz(-5.0) - pz(-52.0));
    x.fill_rect(px(-2.5) + 4.0, pz(-52.0), 2.0, pz(-5.0) - pz(-52.0));
    line(x, -2.5, -5.0, -2.5, 2.0, "#d8b21e", 3.0, &[10.0, 8.0]);
    {
        // for (const [xx, zz] of [[-5.5, -48]]): one
        let [xx, zz] = [-5.5, -48.0];
        x.save();
        x.translate(px(xx), pz(zz));
        x.set_fill_style("#d8d8d0");
        x.set_font("bold 40px sans-serif");
        x.set_text_align("center");
        x.fill_text("1", 0.0, 0.0);
        x.restore();
    }
    // JBD (jet blast deflector) outline behind the catapult start
    x.set_stroke_style("#d8b21e");
    x.set_line_width(3.0);
    x.stroke_rect(px(-7.0), pz(3.2), px(2.0) - px(-7.0), pz(5.6) - pz(3.2));
    let mut xx = -7.0;
    while xx < 2.0 {
        line(x, xx, 3.2, xx + 0.6, 5.6, "rgba(216,178,30,0.5)", 2.0, &[]);
        xx += 0.9;
    }
    // deck-edge elevators (outboard platforms): a yellow-black hazard strip on the deck edge where each lift meets the
    // deck, and a dashed line 2 m in (stand clear while it moves)
    for e in ELEVATORS {
        let sd = m::sign(e.x0 + e.x1);
        let xa = if sd > 0.0 { 13.1 } else { -14.0 };
        let xb = if sd > 0.0 { 14.0 } else { -13.1 };
        let mut z = e.z0;
        let mut k = 0;
        while z < e.z1 {
            x.set_fill_style(if k % 2 != 0 { "#151515" } else { "#d8b21e" });
            x.fill_rect(px(xa), pz(z), px(xb) - px(xa), pz(m::min(e.z1, z + 0.9)) - pz(z));
            z += 0.9;
            k += 1;
        }
        line(x, sd * 12.0, e.z0, sd * 12.0, e.z1, "#d8b21e", 3.0, &[10.0, 10.0]);
        line(x, sd * 12.0, e.z0, sd * 14.0, e.z0, "#d8b21e", 3.0, &[]);
        line(x, sd * 12.0, e.z1, sd * 14.0, e.z1, "#d8b21e", 3.0, &[]);
    }
    // taxi lines: yellow, round the island and out to the parking spots
    x.set_stroke_style("#c9a51c");
    x.set_line_width(3.0);
    x.begin_path();
    x.move_to(px(3.5), pz(-46.0));
    x.line_to(px(3.5), pz(-8.0));
    x.quadratic_curve_to(px(4.0), pz(-4.0), px(6.0), pz(-4.0));
    x.stroke();
    x.begin_path();
    x.move_to(px(6.8), pz(16.0));
    x.line_to(px(6.8), pz(56.0));
    x.stroke();
    x.begin_path();
    x.arc(px(-5.5), pz(32.0), 7.0 * PXM * 0.5, 0.0, 6.283);
    x.set_line_dash(&[12.0, 10.0]);
    x.set_stroke_style("#d8d8d0");
    x.stroke();
    x.set_line_dash(&[]);
    // bow: the hull number, readable from astern, and the deck-edge line
    x.save();
    x.set_fill_style("#e0e0d8");
    x.set_font("bold 190px Liberation Sans, Arial, sans-serif");
    x.set_text_align("center");
    x.set_text_baseline("middle");
    x.translate(px(0.0), pz(-58.5));
    x.scale(1.0, 1.25);
    x.fill_text("44", 0.0, 0.0);
    x.restore();
    {
        x.set_stroke_style("rgba(220,220,210,0.7)");
        x.set_line_width(3.0);
        x.begin_path();
        for (i, &[xx, zz]) in deck_outline(0.35).iter().enumerate() {
            if i > 0 {
                x.line_to(px(xx), pz(zz));
            } else {
                x.move_to(px(xx), pz(zz));
            }
        }
        x.close_path();
        x.stroke();
    } // the deck-edge line, inset
    // deck-edge scuffs
    for _ in 0..160 {
        let zz = -60.0 + r.f() * 118.0;
        let Some(e) = deck_edge(zz) else { continue };
        x.set_fill_style(&format!("rgba(90,70,50,{})", js_num_str(r.f() * 0.25)));
        let a = if r.f() < 0.5 { px(e[0]) + r.f() * 10.0 } else { px(e[1]) - r.f() * 10.0 };
        let (c, d) = (3.0 + r.f() * 6.0, 4.0 + r.f() * 20.0);
        x.fill_rect(a, pz(zz), c, d);
    }
}

/// `buildDeck()`'s geometry: the outline as a ShapeGeometry laid flat, UVs onto the deck texture.
pub fn deck_geometry() -> BufferGeometry {
    let pts = deck_outline(0.0);
    let v: Vec<Vector2> = pts.iter().map(|&[x, z]| Vector2::new(x, -z)).collect();
    let mut g = shape_geometry(&Shape::from_points(&v), 12);
    g.rotate_x(-PI / 2.0);
    let p = g.position().clone();
    let uv = g.attribute_mut("uv").unwrap();
    for i in 0..p.count() {
        uv.set_xy(i, (p.get_x(i) - DT_X0) / (DT_X1 - DT_X0), 1.0 - (p.get_z(i) + 66.0) / 126.0);
    }
    g
}

// ------------------------------------------------------------------------------------------- deck gear

fn build_deck_gear(kit: &mut Kit, glow: &mut Kit) {
    use deckops::WIRES;
    let ry = -ANGLED.ang;
    // arresting wires across the angled deck, their supports, the sheaves
    for wv in WIRES {
        let a = land_at(-ANGLED.half_w - 0.4, wv);
        let b = land_at(ANGLED.half_w + 0.4, wv);
        kit.rod([a[0], DECK + 0.13, a[1]], [b[0], DECK + 0.13, b[1]], 0.045, 0x3a3a38, 4.0);
        for u in [-4.5, 0.0, 4.5] {
            let [x, z] = land_at(u, wv);
            kit.box_r(0.5, 0.1, 0.18, YELLOW, x, DECK + 0.05, z, 0.0, ry, 0.0);
        }
        for u in [-ANGLED.half_w - 0.7, ANGLED.half_w + 0.7] {
            let [x, z] = land_at(u, wv);
            kit.box_r(0.5, 0.25, 0.6, DARK, x, DECK + 0.12, z, 0.0, ry, 0.0);
        }
    }
    // catapult shuttle and the JBD hinge line
    kit.bx(0.45, 0.22, 1.0, 0x50555a, -2.5, DECK + 0.1, -10.7);
    kit.bx(9.0, 0.12, 0.3, DARK, -2.5, DECK + 0.06, 5.6);
    // LSO platform, wind screen, the Fresnel lens
    kit.bx(3.2, 0.25, 6.2, HAZE_D, -15.4, DECK - 0.35, 43.0);
    kit.bx(0.15, 1.2, 6.2, HAZE_D, -16.9, DECK + 0.3, 43.0);
    kit.bx(2.6, 1.1, 0.12, GLASS, -15.5, DECK + 0.4, 40.0);
    kit.bx(1.0, 0.9, 0.6, DARK, -15.0, DECK + 0.25, 44.5);
    kit.bx(2.4, 1.4, 4.0, HAZE_D, -15.3, DECK - 1.0, 30.0);
    kit.bx(0.6, 2.2, 1.0, 0x222426, -14.6, DECK + 0.95, 30.0);
    glow.bx(0.08, 0.55, 0.5, 0xffb020, -14.25, DECK + 1.15, 30.0); // the meatball
    glow.bx(0.08, 0.12, 2.4, 0x30ff50, -14.25, DECK + 0.65, 27.9);
    glow.bx(0.08, 0.12, 2.4, 0x30ff50, -14.25, DECK + 0.65, 32.1); // datum lights
    // catwalks and safety nets along the deck edges
    let nets: [[f64; 3]; 7] = [
        [-1.0, -40.0, -38.6],
        [-1.0, -24.6, 38.0],
        [-1.0, 47.0, 57.0],
        [1.0, -40.0, -24.6],
        [1.0, -9.5, 16.6],
        [1.0, 30.5, 45.0],
        [1.0, 52.0, 57.0],
    ];
    let edge_x = |sd: f64, z: f64| match deck_edge(z) {
        Some(e) => {
            if sd > 0.0 {
                e[1]
            } else {
                e[0]
            }
        }
        None => sd * W / 2.0,
    };
    for [sd, z0, z1] in nets {
        let mut zz = Vec::new();
        let mut z = z0;
        while z < z1 {
            zz.push(z);
            z += 2.0;
        }
        zz.push(z1);
        for i in 0..zz.len() - 1 {
            let (za, zb) = (zz[i], zz[i + 1]);
            let (xa, xb) = (edge_x(sd, za), edge_x(sd, zb));
            let len = m::hypot2(xb - xa, zb - za);
            let yaw = m::atan2(xb - xa, zb - za);
            let xm = (xa + xb) / 2.0 + sd * 0.55;
            let zm = (za + zb) / 2.0;
            kit.box_r(1.1, 0.12, len, HAZE_D, xm, DECK - 0.7, zm, 0.0, yaw, 0.0);
            kit.box_r(0.06, 0.9, len, 0x2f3236, xm + sd * 0.55, DECK - 0.25, zm, 0.0, yaw, 0.0);
            kit.rod([xa, DECK - 0.7, za], [xa + sd * 1.1, DECK + 0.15, za], 0.035, HAZE_D, 4.0);
        }
    }
    // deck-edge lights, drop lights down the stern, the angled centreline's lights
    let mut z = -38.0;
    while z <= 58.0 {
        let e = deck_edge(z).expect("deck");
        glow.bx(0.25, 0.06, 0.25, 0xfff2c0, e[0] + 0.5, DECK + 0.03, z);
        glow.bx(0.25, 0.06, 0.25, 0xfff2c0, e[1] - 0.5, DECK + 0.03, z);
        z += 6.0;
    }
    let mut v = 56.0;
    while v >= -6.0 {
        let [x, z] = land_at(0.0, v);
        if deck_edge(z).is_some() && z < 59.0 {
            glow.box_r(0.18, 0.05, 0.4, 0xffffff, x, DECK + 0.03, z, 0.0, ry, 0.0);
        }
        v -= 4.0;
    }
    {
        let xs = land_centre_x(57.15);
        let mut y = 7.4;
        while y > 2.0 {
            glow.bx(0.25, 0.25, 0.08, 0xffd27a, xs, y, 57.15);
            y -= 0.7;
        }
    }
    // deck fuel / service stations
    for [x, z] in [[13.2, -30.0], [13.2, 36.0], [-13.2, 10.0]] {
        kit.cyl(0.45, 0.45, 0.5, 0x5a2a74, x, DECK + 0.25, z, 0.0, 0.0, PI / 2.0, 10.0);
        kit.bx(0.8, 0.5, 0.9, HAZE_D, x, DECK + 0.25, z + 0.9);
    }
    // the angled deck's sponson: the underside plate, knee braces, the web
    {
        let mut pts: Vec<[f64; 2]> = Vec::new();
        let mut z = -25.0;
        while z <= 14.0 {
            pts.push([deck_edge(z).expect("deck")[0], z]);
            z += 0.5;
        }
        pts.push([-12.15, 14.0]);
        pts.push([-12.15, -25.0]);
        kit.slab(&pts, DECK - 0.75, DECK - 0.04, HAZE, HAZE_D);
        let mut z = -24.0;
        while z <= 13.0 {
            let xo = deck_edge(z).expect("deck")[0];
            if xo > -14.5 {
                z += 3.0;
                continue;
            }
            kit.rod([xo + 0.6, DECK - 0.75, z], [-12.2, 4.4, z], 0.16, HAZE_D, 5.0);
            kit.bx((xo + 12.2).abs(), 0.5, 0.18, HAZE_D, (xo - 12.2) / 2.0, DECK - 0.95, z);
            z += 3.0;
        }
        kit.bx(0.4, 2.6, 39.0, HAZE_D, -12.25, 5.6, -5.5);
    }
    // folding whip antennas, the hawse pipes
    for [x, z] in [[14.3, 50.0], [14.3, 12.0], [-14.3, 20.0], [-14.3, -10.0]] {
        kit.rod([x, DECK - 0.3, z], [x + m::sign(x) * 4.5, DECK - 0.1, z + 0.7], 0.04, 0x8d9294, 4.0);
    }
    for sd in [-1.0f64, 1.0] {
        kit.cyl(0.55, 0.55, 0.6, BLACK, sd * 6.3, 4.6, -56.5, 0.0, 0.0, PI / 2.0 - sd * 0.3, 10.0);
        kit.box_r(0.4, 1.6, 1.1, 0x1a1a1a, sd * 6.5, 3.4, -56.2, 0.0, 0.0, sd * -0.3);
    }
    // the bridle arrester horns at the end of both bow catapults
    for cx in [-2.5, 4.5] {
        let mut g = box_geometry_with(BoxParams { width: 1.2, height: 0.7, depth: 15.0, ..Default::default() });
        g.translate(0.0, 0.0, -7.5);
        kit.add_hex(&g, HAZE, Some(&t(cx, DECK - 0.15, -52.0, 0.035, 0.0, 0.0)));
        kit.bx(1.5, 0.9, 3.2, HAZE_D, cx, DECK - 0.55, -53.6);
        kit.box_r(0.5, 0.25, 15.0, 0x55595e, cx, DECK + 0.22, -59.2, 0.035, 0.0, 0.0);
        for z in [-60.0, -64.0] {
            kit.rod([cx, DECK - 0.5, z], [cx, 4.2, z + 4.5], 0.12, HAZE_D, 5.0);
        }
    }
    // the bullnose fairlead, the jackstaff
    kit.cyl(0.55, 0.55, 0.5, HAZE_D, 0.0, DECK - 0.6, -65.6, PI / 2.0, 0.0, 0.0, 10.0);
    kit.rod([0.0, DECK, -65.2], [0.0, DECK + 3.2, -65.2], 0.04, 0x2a2a2a, 4.0);
    // starboard UNREP receiving station
    kit.bx(2.4, 0.3, 6.0, HAZE, 13.4, 5.2, -15.5);
    for z in [-17.5, -13.5] {
        kit.rod([14.2, 5.3, z], [14.4, DECK - 0.6, z], 0.1, HAZE_D, 6.0);
    }
    kit.rail(
        &[[12.4, 5.35, -18.5], [14.6, 5.35, -18.5], [14.6, 5.35, -12.5], [12.4, 5.35, -12.5]],
        0.9,
        HAZE_D,
        1.0,
        0.03,
    );
    // the starboard boat pocket
    kit.bx(0.14, 2.2, 9.0, 0x24282c, 12.26, 4.9, 44.0);
    for (z, c) in [(41.8, 0xd8d8d0u32), (46.4, 0x8b9095)] {
        let g = sphere_geometry_with(SphereParams {
            radius: 1.0,
            width_segments: 8.0,
            height_segments: 5.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: PI / 2.0,
            theta_length: PI / 2.0,
        });
        kit.add_hex(&g, c, Some(&t_full(12.2, 5.0, z, 0.0, 0.0, 0.0, 0.9, 0.7, 2.0, Order::XYZ)));
        kit.bx(1.4, 0.35, 3.4, 0x5a5f63, 12.2, 5.1, z);
    }
    // hangar-deck openings under the elevators, roller doors, lights, the lift guide posts and sills
    for e in ELEVATORS {
        let sd = m::sign(e.x0 + e.x1);
        let zc = (e.z0 + e.z1) / 2.0;
        let len = e.z1 - e.z0 - 1.0;
        kit.bx(0.12, 2.6, len, 0x23272b, sd * 12.25, 5.4, zc);
        kit.bx(0.16, 1.1, len, 0x5f676e, sd * 12.28, 6.15, zc);
        for y in [5.75, 6.05, 6.35] {
            kit.bx(0.18, 0.04, len, 0x454c52, sd * 12.29, y, zc);
        }
        let mut z = e.z0 + 2.0;
        while z < e.z1 - 1.0 {
            glow.bx(0.05, 0.12, 0.9, 0xfff0c8, sd * 12.2, 5.5, z);
            z += 3.0;
        }
        for z in [e.z0 + 0.5, e.z1 - 0.5] {
            kit.bx(1.4, 3.9, 0.35, HAZE_D, sd * 13.25, (LIFT_DOWN + DECK) / 2.0 - 0.2, z);
        }
        kit.bx(1.8, 0.25, e.z1 - e.z0, HAZE_D, sd * 13.1, LIFT_DOWN - 0.4, (e.z0 + e.z1) / 2.0);
    }
}

/// A gun sponson: the mount's place (`MOUNTS`), its kind and outward direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MountSpot {
    pub kind: &'static str,
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub out: [f64; 3],
}

/// `MOUNTS`
pub const MOUNTS: [MountSpot; 4] = [
    MountSpot { kind: "ciws", x: 16.3, z: -29.0, y: DECK - 1.0, out: [1.0, 0.0, -0.3] },
    MountSpot { kind: "sam", x: -25.3, z: -20.5, y: DECK - 1.4, out: [-1.0, 0.0, -0.4] },
    MountSpot { kind: "ciws", x: -16.3, z: 50.0, y: DECK - 1.0, out: [-1.0, 0.0, 0.4] },
    MountSpot { kind: "sam", x: 16.5, z: 51.0, y: DECK - 1.4, out: [1.0, 0.0, 0.5] },
];

fn build_sponsons(kit: &mut Kit) {
    for mm in MOUNTS {
        let sd = m::sign(mm.x);
        let e = deck_edge(mm.z);
        let in0 = m::max(
            12.0,
            match e {
                Some(e) if sd < 0.0 => -e[0] - 1.2,
                _ => 12.0,
            },
        );
        let w = mm.x.abs() - in0 + 2.2;
        kit.bx(w, 0.35, 5.2, HAZE, sd * (in0 + w / 2.0 - 0.3), mm.y - 0.15, mm.z);
        let ax = mm.x.abs();
        kit.rail(
            &[
                [sd * (in0 + 2.0), mm.y, mm.z - 2.6],
                [sd * (ax + 2.1), mm.y, mm.z - 2.6],
                [sd * (ax + 2.1), mm.y, mm.z + 2.6],
                [sd * (in0 + 2.0), mm.y, mm.z + 2.6],
            ],
            0.9,
            HAZE_D,
            0.9,
            0.03,
        );
        for dz in [-2.0, 2.0] {
            let g =
                tri_geo(&[0.0, 0.0, 0.0, 0.0, -3.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -3.0, 0.0]);
            kit.add_hex(
                &g,
                HAZE_D,
                Some(&t_full(sd * in0, mm.y - 0.3, mm.z + dz, 0.0, 0.0, 0.0, sd * (w - 0.5), 1.0, 1.0, Order::XYZ)),
            );
        }
    }
}

// ------------------------------------------------------------------------------------------- vehicles

/// `tractor(kit, x, z, yaw, col = YELLOW)`: the MD-3A tow tractor.
pub fn tractor(kit: &mut Kit, x: f64, z: f64, yaw: f64, col: u32) {
    kit.push(&t(x, DECK, z, 0.0, yaw, 0.0));
    kit.bx(1.65, 0.75, 3.0, col, 0.0, 0.62, 0.0);
    kit.bx(1.5, 0.5, 1.0, col, 0.0, 1.15, 0.65);
    kit.bx(0.55, 0.12, 0.55, 0x1c1c1c, 0.0, 1.45, 0.2);
    kit.bx(0.4, 0.5, 0.06, 0x1c1c1c, 0.0, 1.62, 0.5);
    kit.bx(1.7, 0.18, 0.2, 0x1c1c1c, 0.0, 0.45, -1.55);
    for [wx, wz] in [[-0.85, -0.95], [0.85, -0.95], [-0.85, 0.95], [0.85, 0.95]] {
        kit.cyl(0.36, 0.36, 0.3, 0x141414, wx, 0.36, wz, 0.0, 0.0, PI / 2.0, 10.0);
    }
    kit.pop();
}

/// `tilly(kit, x, z, yaw)`: the crash crane.
fn tilly(kit: &mut Kit, x: f64, z: f64, yaw: f64) {
    kit.push(&t(x, DECK, z, 0.0, yaw, 0.0));
    kit.bx(2.6, 1.6, 6.4, YELLOW, 0.0, 1.3, 0.0);
    kit.bx(1.4, 1.5, 1.6, YELLOW, -0.5, 2.6, 2.0);
    kit.bx(1.3, 0.8, 1.5, GLASS, -0.5, 2.8, 1.98);
    for [wx, wz] in [[-1.2, -2.2], [1.2, -2.2], [-1.2, 2.2], [1.2, 2.2]] {
        kit.cyl(0.6, 0.6, 0.5, 0x141414, wx, 0.6, wz, 0.0, 0.0, PI / 2.0, 12.0);
    }
    kit.box_r(0.7, 0.7, 7.5, YELLOW, 0.4, 3.6, -1.6, 0.42, 0.0, 0.0);
    kit.box_r(0.5, 0.5, 4.5, 0xc29f1a, 0.4, 5.6, -6.5, 0.42, 0.0, 0.0); // boom
    kit.rod([0.4, 7.2, -8.6], [0.4, 3.2, -8.9], 0.03, 0x111111, 4.0);
    kit.bx(0.3, 0.5, 0.3, 0x222222, 0.4, 3.0, -8.9);
    kit.pop();
}

/// `bowser(kit, x, z, yaw)`: the fuel truck.
fn bowser(kit: &mut Kit, x: f64, z: f64, yaw: f64) {
    kit.push(&t(x, DECK, z, 0.0, yaw, 0.0));
    kit.bx(1.9, 1.3, 1.6, WHITE, 0.0, 1.15, -2.0);
    kit.bx(1.8, 0.6, 1.4, GLASS, 0.0, 1.5, -2.6);
    kit.cyl(0.85, 0.85, 3.6, 0xb8bcbe, 0.0, 1.25, 0.6, PI / 2.0, 0.0, 0.0, 12.0);
    kit.bx(1.92, 0.25, 4.4, 0x6a2c8c, 0.0, 0.5, 0.2);
    for [wx, wz] in [[-0.85, -2.0], [0.85, -2.0], [-0.85, 1.6], [0.85, 1.6]] {
        kit.cyl(0.45, 0.45, 0.3, 0x141414, wx, 0.45, wz, 0.0, 0.0, PI / 2.0, 10.0);
    }
    kit.cyl(0.35, 0.35, 0.5, 0x222222, 0.0, 1.1, 2.6, 0.0, 0.0, PI / 2.0, 10.0);
    kit.pop();
}

/// `huffer(kit, x, z, yaw)`: the starting unit.
fn huffer(kit: &mut Kit, x: f64, z: f64, yaw: f64) {
    kit.push(&t(x, DECK, z, 0.0, yaw, 0.0));
    kit.bx(1.2, 0.9, 1.8, YELLOW, 0.0, 0.65, 0.0);
    kit.bx(1.0, 0.3, 1.0, 0x222222, 0.0, 1.2, 0.3);
    kit.cyl(0.13, 0.13, 3.0, 0x2a2a2a, 0.3, 0.3, -2.2, PI / 2.0, 0.0, 0.0, 6.0);
    for sx in [-0.55, 0.55] {
        for sz in [-0.6, 0.6] {
            kit.cyl(0.2, 0.2, 0.15, 0x141414, sx, 0.2, sz, 0.0, 0.0, PI / 2.0, 8.0);
        }
    }
    kit.pop();
}

/// `fireBottle(kit, x, z)`
fn fire_bottle(kit: &mut Kit, x: f64, z: f64) {
    kit.cyl(0.25, 0.25, 1.1, 0xb8261c, x, DECK + 0.6, z, 0.0, 0.0, 0.0, 8.0);
    kit.bx(0.7, 0.1, 0.4, 0x222222, x, DECK + 0.1, z);
}

/// `chocks(kit, x, z, yaw, mx, mz, nz)`: chocks at the main wheels and tie-down chains of a parked aircraft.
fn chocks(kit: &mut Kit, x: f64, z: f64, yaw: f64, mx: f64, mz: f64, nz: f64) {
    kit.push(&t(x, DECK, z, 0.0, yaw, 0.0));
    for sd in [-1.0f64, 1.0] {
        for dz in [-0.5, 0.5] {
            kit.bx(0.35, 0.22, 0.25, YELLOW, sd * mx, 0.11, mz + dz);
        }
        kit.rod([sd * mx, 0.9, mz], [sd * (mx + 1.3), 0.02, mz - 1.2], 0.03, 0x2a2a2a, 3.0);
        kit.rod([sd * mx, 0.9, mz], [sd * (mx + 1.2), 0.02, mz + 1.3], 0.03, 0x2a2a2a, 3.0);
    }
    kit.bx(0.3, 0.2, 0.25, YELLOW, 0.0, 0.1, nz - 0.45);
    kit.rod([0.0, 0.6, nz], [0.0, 0.02, nz - 1.6], 0.03, 0x2a2a2a, 3.0);
    kit.pop();
}

/// `tomcatGeo(buildTomcat)`: ships.js's fighter, wings in oversweep, scaled 1.68 and raised 2.25 m, baked, with its
/// landing gear.
pub fn tomcat_geo() -> BufferGeometry {
    let mut tc = build_tomcat(1);
    let md = &mut tc.model;
    let mut e = md.graph[tc.wings[0]].rotation();
    e.y = -1.2;
    md.graph[tc.wings[0]].set_rotation(e);
    let mut e = md.graph[tc.wings[1]].rotation();
    e.y = 1.2;
    md.graph[tc.wings[1]].set_rotation(e);
    let g = md.graph.create();
    let root = md.root;
    md.graph[root].scale = Vector3::new(1.68, 1.68, 1.68);
    md.graph[root].position.y = 2.25;
    md.graph.add(g, root);
    let baked = bake(md, g, &Default::default());
    let mut k = Kit::with_wear(0.0);
    k.rod([0.0, 1.1, -6.3], [0.0, 0.35, -6.4], 0.09, 0xd9dcde, 5.0);
    k.cyl(0.33, 0.33, 0.3, 0x1b1b1b, -0.18, 0.33, -6.4, 0.0, 0.0, PI / 2.0, 10.0);
    k.cyl(0.33, 0.33, 0.3, 0x1b1b1b, 0.18, 0.33, -6.4, 0.0, 0.0, PI / 2.0, 10.0);
    for sd in [-1.0f64, 1.0] {
        k.rod([sd * 2.5, 1.6, 0.6], [sd * 2.6, 0.5, 0.9], 0.12, 0xd9dcde, 5.0);
        k.cyl(0.5, 0.5, 0.4, 0x1b1b1b, sd * 2.65, 0.5, 0.9, 0.0, 0.0, PI / 2.0, 12.0);
    }
    merge_geos(&[&baked, &k.geometry()])
}

// ------------------------------------------------------------------------------------------- footprints

/// A parked aircraft's footprint (`heightField`): the highest point over each `cell` of its plan, in its own frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Footprint {
    pub x0: f64,
    pub z0: f64,
    pub nx: usize,
    pub nz: usize,
    pub cell: f64,
    /// a `Float32Array`, -1e9 where nothing is
    pub h: Vec<f32>,
    pub r: f64,
}

/// `heightField(geo, cell = 0.5)` (the JS caches it per geometry object; callers here keep the result).
pub fn height_field(geo: &BufferGeometry, cell: f64) -> Footprint {
    if !geo.has_attribute("position") {
        // no geometry (the Hornet before the jets port hands it in): an empty footprint
        return Footprint { x0: 0.0, z0: 0.0, nx: 0, nz: 0, cell, h: Vec::new(), r: 0.0 };
    }
    let mut g = geo.clone();
    g.compute_bounding_box();
    let bb = g.bounding_box.expect("bounds");
    let x0 = bb.min.x - cell;
    let z0 = bb.min.z - cell;
    let nx = ((bb.max.x - x0) / cell).ceil() + 2.0;
    let nz = ((bb.max.z - z0) / cell).ceil() + 2.0;
    let (nxu, nzu) = (nx as usize, nz as usize);
    let mut h = vec![-1e9f32; nxu * nzu];
    let pp = geo.position().array.to_f64();
    let ix = geo.index_u32();
    let nt = match &ix {
        Some(i) => i.len() / 3,
        None => pp.len() / 3 / 3,
    };
    let mut put = |x: f64, z: f64, y: f64| {
        let i = ((x - x0) / cell).floor();
        let j = ((z - z0) / cell).floor();
        if i >= 0.0 && j >= 0.0 && i < nx && j < nz {
            let k = j as usize * nxu + i as usize;
            // the store rounds to f32; the comparison reads the stored f32 back
            if y > h[k] as f64 {
                h[k] = y as f32;
            }
        }
    };
    for t in 0..nt {
        let (a, b, c) = match &ix {
            Some(i) => (i[3 * t] as usize * 3, i[3 * t + 1] as usize * 3, i[3 * t + 2] as usize * 3),
            None => ((3 * t) * 3, (3 * t + 1) * 3, (3 * t + 2) * 3),
        };
        let (ax, ay, az) = (pp[a], pp[a + 1], pp[a + 2]);
        let (bx, by, bz) = (pp[b], pp[b + 1], pp[b + 2]);
        let (cx, cy, cz) = (pp[c], pp[c + 1], pp[c + 2]);
        for [px, py, pz, qx, qy, qz] in [[ax, ay, az, bx, by, bz], [bx, by, bz, cx, cy, cz], [cx, cy, cz, ax, ay, az]] {
            let n = (m::hypot2(qx - px, qz - pz) / (cell * 0.5)).ceil() + 1.0;
            let mut k = 0.0;
            while k <= n {
                let f = k / n;
                put(px + (qx - px) * f, pz + (qz - pz) * f, py + (qy - py) * f);
                k += 1.0;
            }
        }
        let d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz);
        if d.abs() < 1e-6 {
            continue;
        }
        let i0 = ((m::min(m::min(ax, bx), cx) - x0) / cell).floor();
        let i1 = ((m::max(m::max(ax, bx), cx) - x0) / cell).floor();
        let j0 = ((m::min(m::min(az, bz), cz) - z0) / cell).floor();
        let j1 = ((m::max(m::max(az, bz), cz) - z0) / cell).floor();
        let mut j = j0;
        while j <= j1 {
            let mut i = i0;
            while i <= i1 {
                let x = x0 + (i + 0.5) * cell;
                let z = z0 + (j + 0.5) * cell;
                let l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d;
                let l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d;
                let l3 = 1.0 - l1 - l2;
                if l1 >= -0.02 && l2 >= -0.02 && l3 >= -0.02 {
                    put(x, z, l1 * ay + l2 * by + l3 * cy);
                }
                i += 1.0;
            }
            j += 1.0;
        }
    }
    let r = m::hypot2(m::max(-bb.min.x, bb.max.x), m::max(-bb.min.z, bb.max.z)) + cell;
    Footprint { x0, z0, nx: nxu, nz: nzu, cell, h, r }
}

/// `fpTop(fp, x, z)`: the top of a footprint at a point in its own frame (or -1e9).
pub fn fp_top(fp: &Footprint, x: f64, z: f64) -> f64 {
    let i = ((x - fp.x0) / fp.cell).floor();
    let j = ((z - fp.z0) / fp.cell).floor();
    if i < 0.0 || j < 0.0 || i >= fp.nx as f64 || j >= fp.nz as f64 {
        return -1e9;
    }
    fp.h[j as usize * fp.nx + i as usize] as f64
}

// ------------------------------------------------------------------------------------------- the ship

/// `buildAlbatross`'s options: `opts.buildTomcat` (ships.js passes it: the Tomcat on the aft lift), `opts.crew`
/// (false: no deck crew group), and the parked Hornet's baked geometry (jetmodel.js `buildJetMesh(1)` baked by
/// [`bake`]: the jets port's; empty when not given).
pub struct AlbOpts {
    pub tomcat: bool,
    pub crew: bool,
    pub hornet: Option<BufferGeometry>,
}

impl Default for AlbOpts {
    fn default() -> Self {
        AlbOpts { tomcat: true, crew: true, hornet: None }
    }
}

/// A weapon mount on its sponson (`parts.mounts`: the DEFENCE agent's attach points): kind, position and outward
/// direction (ship frame), the gun's index, the training arc.
#[derive(Clone, Debug, PartialEq)]
pub struct MountPlace {
    pub kind: &'static str,
    pub pos: Vector3,
    pub dir: Vector3,
    pub node: ObjId,
    pub gun: usize,
    pub arc: [f64; 2],
}

/// One deck-crew placement handed to createCrew (deckcrew.js: the figure is another agent's).
#[derive(Clone, Debug, PartialEq)]
pub struct CrewPlace {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: Option<f64>,
    pub jersey: &'static str,
    /// idle (None), 'walk', 'signal', 'kneel', 'lso', 'talk', 'seated'
    pub mode: Option<&'static str>,
    pub hands: bool,
    pub path: Option<Vec<[f64; 2]>>,
    pub speed: Option<f64>,
    /// the deck-ops directors (0 the taxi director, 1 the cat director): deckops.js moves them
    pub director: Option<u8>,
    /// seated in the tug: its seat at build time `[x, y, z, yaw]` (the seat moves with the tug: [`Tug::seat`])
    pub seated: bool,
}

/// The tractor lapping the fantail (`tug`).
#[derive(Clone, Debug, PartialEq)]
pub struct Tug {
    pub s: f64,
    pub seat: [f64; 4],
    pub path: [[f64; 2]; 4],
    pub v: f64,
    pub yaw: f64,
    pub mesh: ObjId,
}

impl Tug {
    /// `tug.step(dt)`
    pub fn step(&mut self, g: &mut ngc_core::three::Graph, dt: f64) {
        let p = &self.path;
        let n = p.len();
        let mut seg = 0;
        self.s += self.v * dt;
        let mut s = self.s;
        let lens: Vec<f64> =
            (0..n).map(|i| m::hypot2(p[(i + 1) % n][0] - p[i][0], p[(i + 1) % n][1] - p[i][1])).collect();
        let tot = lens.iter().fold(0.0, |a, b| a + b);
        s %= tot;
        while s > lens[seg] {
            s -= lens[seg];
            seg += 1;
        }
        let a = p[seg];
        let b = p[(seg + 1) % n];
        let k = s / lens[seg];
        let x = a[0] + (b[0] - a[0]) * k;
        let z = a[1] + (b[1] - a[1]) * k;
        let want = m::atan2(-(b[0] - a[0]), -(b[1] - a[1]));
        let mut d = want - self.yaw;
        d = m::atan2(m::sin(d), m::cos(d));
        self.yaw += d * m::min(1.0, dt * 2.5);
        g[self.mesh].position = Vector3::new(x, 0.0, z);
        let mut e = g[self.mesh].rotation();
        e.y = self.yaw;
        g[self.mesh].set_rotation(e);
        let c = m::cos(self.yaw);
        let sn = m::sin(self.yaw);
        self.seat = [x + 0.3 * sn, DECK + 1.05, z + 0.3 * c, self.yaw];
    }
}

/// A deck-edge lift: its platform group (moves in y), the console lamp (amber while moving), the console's place.
#[derive(Clone, Debug, PartialEq)]
pub struct Lift {
    pub i: usize,
    pub e: Elevator,
    pub sd: f64,
    pub cx: f64,
    pub cz: f64,
    pub y: f64,
    pub target: f64,
    pub v: f64,
    pub grp: ObjId,
    pub lamp: ObjId,
    /// the lamp's material key
    pub lamp_mat: String,
    /// the console on the deck edge (lx, lz)
    pub con: [f64; 2],
    pub moving: bool,
}

/// A parked aircraft as a footprint in the ship frame (`parts.parked`): where, heading cos / sin, the footprint, and
/// the y of the geometry's origin (`base()`): the lift it stands on and its offset.
#[derive(Clone, Debug, PartialEq)]
pub struct Parked {
    pub x: f64,
    pub z: f64,
    pub c: f64,
    pub s: f64,
    pub fp: Footprint,
    /// `base()` = `lifts[lift].y + offset`
    pub lift: usize,
    pub offset: f64,
}

/// The handles `buildAlbatross` returns (the JS's `parts`, the model side).
#[derive(Clone, Debug)]
pub struct AlbParts {
    pub hull: ObjId,
    pub deck: ObjId,
    pub decals: ObjId,
    pub lights: ObjId,
    pub parked_hornets: ObjId,
    /// the island tower group (helm.js mounts the bridge interior here)
    pub tower: ObjId,
    /// the bridge's window band (helm.js hides it in its bridge view) and its mullions
    pub band: ObjId,
    /// the SPS-43A "bedspring" (war.js spins it) and the SPS-48 (turns in `tick`)
    pub dish: ObjId,
    pub sps48: ObjId,
    pub lamp: ObjId,
    pub guns: Vec<Gun>,
    pub jbd: ObjId,
    pub crew: Option<ObjId>,
    pub lift_hornet: ObjId,
    pub lift_tomcat: Option<ObjId>,
    /// the team colour material's key (war.js recolours it)
    pub team: String,
}

/// The carrier.
pub struct Albatross {
    pub model: Model,
    pub parts: AlbParts,
    pub mounts: Vec<MountPlace>,
    pub crew: Vec<CrewPlace>,
    pub crew_seed: u32,
    pub tug: Tug,
    pub lifts: Vec<Lift>,
    pub parked: Vec<Parked>,
    pub jbd_k: f64,
    /// where the funnel smokes, the bow wave, the stern (war.js)
    pub funnel: Vector3,
    pub bow: Vector3,
    pub stern: Vector3,
    /// the hull at the waterline (sea.js hull foam): half length, half beam
    pub waterline: (f64, f64),
    /// how far out the ship reaches (the lifts, the angled deck's sponson, the port Sea Sparrow)
    pub half_w: f64,
    /// what the decal atlas's cells show (the renderer draws them)
    pub sheet: DecalSheet,
}

fn grime() -> Grime {
    Box::new(|_x: f64, y: f64, _z: f64, c: &mut Color, r: &mut Lcg| {
        let x = _x;
        if y < -0.7 {
            *c = Color::from_hex(0x5a2420 as f64); // anti-fouling red below the boot-top
        } else if y < 0.7 {
            *c = Color::from_hex(0x1b1c1e as f64); // black boot-top
        } else if y < 2.2 && x.abs() > 6.0 {
            *c = c.multiply_scalar(0.86); // waterline grime
        }
        if y > 0.7 && r.f() < 0.18 {
            *c = c.multiply_scalar(0.94 + r.f() * 0.04); // plate-to-plate variation
        }
    })
}

fn basic_mat(hex: u32) -> Material {
    Material { kind: MaterialKind::Basic, color: Color::from_hex(hex as f64), ..Material::default() }
}

/// `buildAlbatross(side = 1, opts)`.
pub fn build_albatross(_side: u8, opts: AlbOpts) -> Albatross {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "ALBATROSS".into();
    let hull_key = shared(&mut md, "hull", hull_mat);
    let mut kit = Kit::new(0.035, 3.0, Some(grime()));
    let mut glow = Kit::with_wear(0.0);
    let mut sheet = DecalSheet::new(1024.0, 8.0, 8.0);
    build_hull(&mut kit, &deck_half, HAZE, HAZE_D, true);
    build_island(&mut kit, &mut glow, &mut sheet);
    build_deck_gear(&mut kit, &mut glow);
    build_sponsons(&mut kit);
    for l in island_ladders().iter().chain([stern_ladder()].iter()) {
        build_ladder_geo(&mut kit, l);
    }
    // vehicles and deck clutter
    tractor(&mut kit, 5.6, -1.5, 0.4, YELLOW);
    tractor(&mut kit, 5.5, 58.6, PI / 2.0, YELLOW);
    tractor(&mut kit, -10.6, -49.2, -0.25, 0xe8e8e2);
    tilly(&mut kit, 10.6, -7.2, 0.05);
    bowser(&mut kit, 11.4, -14.5, PI);
    huffer(&mut kit, 4.6, -16.0, 1.2);
    huffer(&mut kit, 4.3, 46.0, -0.6);
    for [x, z] in [[4.2, -25.0], [6.4, 24.0], [12.4, 15.8], [-12.6, 2.0], [-12.8, -36.4]] {
        fire_bottle(&mut kit, x, z);
    }
    for i in 0..4 {
        let fi = i as f64;
        kit.box_r(0.6, 0.15, 3.2, 0x2a2a2a, -13.0 + fi * 0.7, DECK + 0.08, 6.0 + fi * 0.4, 0.0, 0.1, 0.0); // tow bars
    }
    // parked aircraft: none on the deck (the lists are empty: ngc/bugsweep, ngc/look-carrier); the instanced mesh stays
    let hornet = opts.hornet.clone().unwrap_or_default();
    let parked_hornets = md.add_mesh(g, "parked-hornets", hornet.clone(), &hull_key);
    md.instances.push((parked_hornets, Vec::new()));
    md.scene.meshes.get_mut(&parked_hornets).unwrap().eligible = false;
    // hull decals: the name across the stern, draft marks, rust from the hawse pipes and the scuppers
    let name = sheet.draw(
        16,
        8.0,
        1.0,
        "drawText 'ALBATROSS' { size: 0.62, color: '#e4e4dc', shadow: '#1a1a1a' }",
        |x, w, h| {
            let o = TextOpts { size: 0.62, color: "#e4e4dc", shadow: Some("#1a1a1a"), ..TextOpts::default() };
            draw_text(x, w, h, "ALBATROSS", &o)
        },
    );
    sheet.place(name, &tp(0.0, 4.3, 57.06), 13.0, 1.6, false);
    let rust = sheet.draw(24, 1.0, 3.0, "drawStreak rng(5) { a: 0.75, n: 6 }", |x, w, h| {
        draw_streak(x, w, h, &mut rng(5.0), &StreakOpts { a: 0.75, n: 6, ..StreakOpts::default() })
    });
    let rust2 = sheet.draw(25, 1.0, 3.0, "drawStreak rng(9) { col: [92, 70, 52], a: 0.55, n: 4 }", |x, w, h| {
        draw_streak(x, w, h, &mut rng(9.0), &StreakOpts { col: [92.0, 70.0, 52.0], a: 0.55, n: 4 })
    });
    let mut rr = rng(77.0);
    for sd in [-1.0f64, 1.0] {
        sheet.place(rust, &t(sd * 7.0, 2.4, -55.6, 0.0, sd * (PI / 2.0 - 0.55), 0.0), 1.8, 4.2, sd < 0.0);
        let mut z = -40.0;
        while z < 54.0 {
            let hh = 12.27;
            let which = if rr.f() < 0.6 { rust } else { rust2 };
            let y = 4.3 - rr.f() * 0.6;
            let mm = t(sd * hh, y, z, 0.0, sd * PI / 2.0, 0.0);
            let w = 0.9 + rr.f() * 0.8;
            let h = 2.4 + rr.f() * 2.0;
            sheet.place(which, &mm, w, h, sd < 0.0);
            z += 5.0 + rr.f() * 6.0;
        }
    }
    let draft =
        sheet.draw(26, 1.0, 3.0, "draft marks: drawText '36' '34' '32' '30' in four rows { size: 0.7 }", |x, w, h| {
            // for (let i = 0; i < 4; i++) drawText(x, w, h / 4, String(36 - i * 2), { size: 0.7 }), x.translate(0, h / 4);
            for i in 0..4 {
                let n = js_num_str(36.0 - i as f64 * 2.0);
                draw_text(x, w, h / 4.0, &n, &TextOpts { size: 0.7, ..TextOpts::default() });
                x.translate(0.0, h / 4.0);
            }
        });
    for sd in [-1.0f64, 1.0] {
        sheet.place(draft, &t(sd * 3.1, 1.7, -58.4, 0.0, sd * (PI / 2.0 - 0.62), 0.0), 0.8, 2.6, sd < 0.0);
        sheet.place(draft, &tp(sd * 8.4, 1.7, 56.9), 0.8, 2.6, false);
    }
    island_roofs(&mut kit); // last, so every part before it keeps its random numbers
    let hull = md.add_mesh(g, "albatross-hull", kit.geometry(), &hull_key);
    // the flight deck on its canvas texture
    let mut deck_m = deck_mat(DECK_TEXTURE);
    deck_m.key = "deck".into();
    md.add_material(deck_m);
    let deck = md.add_mesh(g, "flightdeck", deck_geometry(), "deck");
    md.graph[deck].position.y = DECK + 0.01;
    let decals = sheet.mesh(&mut md, g, "albatross-decals", DECAL_TEXTURE, "decal");
    let glow_key = shared(&mut md, "glow", glow_mat);
    let lights = md.add_mesh(g, "albatross-lights", glow.geometry(), &glow_key);

    // the tower group, its window band, rotating radars, the beacon
    let tw = md.add_group(g, "");
    md.graph[tw].position = Vector3::new(ALB.tower_x, DECK, ALB.tower_z);
    let band_geo = open_box(5.12, 1.25, 10.12, &[2, 3]);
    let mut band_m = gamemats::pbr(
        || unreachable!(),
        Some(GLASS),
        &Opts { flat_shading: Some(true), rk: Rk::Role("lamp"), ..Opts::default() },
        "paint",
        None,
    );
    band_m.key = "band".into();
    md.add_material(band_m);
    let band = md.add_mesh(tw, "", band_geo, "band");
    md.graph[band].position = Vector3::new(0.0, 10.775, -1.0);
    {
        let mut mk = Kit::with_wear(0.0);
        for i in 0..=5 {
            mk.bx(0.12, 1.27, 0.12, 0x24282c, -2.5 + i as f64 * 1.0, 0.0, -5.06);
        }
        for i in 0..=10 {
            mk.bx(0.12, 1.27, 0.12, 0x24282c, -2.56, 0.0, -6.0 + i as f64 * 1.0);
            mk.bx(0.12, 1.27, 0.12, 0x24282c, 2.56, 0.0, -6.0 + i as f64 * 1.0);
        }
        for sd in [-1.0f64, 1.0] {
            mk.bx(0.2, 0.08, 10.4, HAZE_D, sd * 2.6, 0.72, 0.0);
            mk.bx(5.0, 0.08, 0.2, HAZE_D, 0.0, 0.72, sd * 5.1);
        }
        md.add_mesh(band, "", mk.geometry(), &hull_key);
    }
    // SPS-43A long-range air search on the mast platform
    let dish = md.add_group(tw, "");
    md.graph[dish].position = Vector3::new(0.1, 21.6, -1.0);
    {
        let mut k = Kit::with_wear(0.0);
        let (w43, h43, yc) = (5.4, 1.9, 1.55);
        k.bx(w43, 0.08, 0.08, 0x50565c, 0.0, yc + h43 / 2.0, 0.35);
        k.bx(w43, 0.08, 0.08, 0x50565c, 0.0, yc - h43 / 2.0, 0.35);
        for i in 0..=12 {
            k.bx(0.035, h43, 0.035, 0x6a7076, -w43 / 2.0 + i as f64 * w43 / 12.0, yc, 0.35);
        }
        for j in 1..5 {
            k.bx(w43, 0.025, 0.025, 0x6a7076, 0.0, yc - h43 / 2.0 + j as f64 * h43 / 5.0, 0.42);
        }
        k.bx(w43, h43, 0.02, 0x3a3e42, 0.0, yc, 0.15);
        for x in [-1.6f64, 1.6] {
            k.rod([x, yc - h43 / 2.0, 0.15], [x * 0.3, 0.55, -0.3], 0.05, 0x50565c, 4.0);
        }
        k.cyl(0.2, 0.25, 0.9, 0x50565c, 0.0, 0.45, 0.0, 0.0, 0.0, 0.0, 8.0);
        let mut dm = gamemats::pbr(
            || unreachable!(),
            None,
            &Opts {
                vertex_colors: Some(true),
                flat_shading: Some(true),
                side: Some(Side::Double),
                rk: Rk::Role("paint"),
                ..Opts::default()
            },
            "paint",
            None,
        );
        dm.key = "dish".into();
        md.add_material(dm);
        md.add_mesh(dish, "", k.geometry(), "dish");
    }
    // SPS-48 3D radar on its tower
    let sps48 = md.add_group(tw, "");
    md.graph[sps48].position = Vector3::new(0.0, 17.68, -3.6);
    {
        let mut k = Kit::with_wear(0.0);
        k.cyl(0.3, 0.4, 0.7, HAZE_D, 0.0, 0.35, 0.0, 0.0, 0.0, 0.0, 8.0);
        k.box_r(2.5, 2.5, 0.3, 0x50565c, 0.0, 1.85, 0.0, -0.26, 0.0, 0.0);
        k.box_r(2.3, 2.3, 0.05, 0x24282c, 0.0, 1.85, -0.18, -0.26, 0.0, 0.0);
        k.bx(2.6, 0.2, 0.5, HAZE_D, 0.0, 0.6, 0.1);
        md.add_mesh(sps48, "", k.geometry(), &hull_key);
    }
    let mut lamp_m = basic_mat(0xff3a22);
    lamp_m.key = "lamp".into();
    md.add_material(lamp_m);
    let lamp = md.add_mesh(
        tw,
        "",
        sphere_geometry_with(SphereParams {
            radius: 0.28,
            width_segments: 6.0,
            height_segments: 4.0,
            ..Default::default()
        }),
        "lamp",
    );
    md.graph[lamp].position = Vector3::new(0.1, 31.2, -1.0);

    // weapon mounts on the sponsons
    let mut team_m = gamemats::pbr(
        || unreachable!(),
        Some(0x33bbff),
        &Opts { rk: Rk::Role("paint"), ..Opts::default() },
        "paint",
        None,
    );
    team_m.key = "team".into();
    let mut guns = Vec::new();
    let mut mounts = Vec::new();
    for (gi, mm) in MOUNTS.iter().enumerate() {
        let gun: MountModel = if mm.kind == "ciws" {
            build_phalanx(Some(team_m.clone()))
        } else {
            build_sea_sparrow(Some(team_m.clone()))
        };
        let a = m::atan2(-mm.out[0], -mm.out[2]);
        let gun = gun.attach(&mut md, g, &format!("gun{gi}/"), "team", Vector3::new(mm.x, mm.y, mm.z), Some(a));
        let node = gun.node;
        guns.push(gun);
        mounts.push(MountPlace {
            kind: mm.kind,
            pos: Vector3::new(mm.x, mm.y, mm.z),
            dir: Vector3::new(mm.out[0], mm.out[1], mm.out[2]).normalize(),
            node,
            gun: gi,
            arc: [a - 2.2, a + 2.2],
        });
    }
    // the JBD panel behind the catapult (lowered; set_jbd raises it)
    let jbd = md.add_group(g, "");
    md.graph[jbd].position = Vector3::new(-2.5, DECK + 0.04, 3.2);
    {
        let mut k = Kit::with_wear(0.02);
        k.bx(9.0, 0.12, 2.4, 0x55595e, 0.0, 0.06, 1.2);
        let mut i = -4.0;
        while i <= 4.0 {
            k.bx(0.1, 0.16, 2.4, 0x3a3d40, i, 0.08, 1.2);
            i += 1.0;
        }
        k.bx(9.0, 0.05, 2.3, 0x2c2e30, 0.0, -0.01, 1.2);
        md.add_mesh(jbd, "", k.geometry(), &hull_key);
    }
    // a tractor doing laps round the fantail
    let tug_mesh = {
        let mut k = Kit::with_wear(0.02);
        tractor(&mut k, 0.0, 0.0, 0.0, YELLOW);
        let o = md.add_mesh(g, "", k.geometry(), &hull_key);
        md.graph[o].position.y = 0.0;
        o
    };
    let mut tug = Tug {
        s: 0.0,
        seat: [0.0, DECK, 0.0, 0.0],
        path: [[2.6, 56.5], [-10.5, 56.5], [-10.5, 49.5], [2.6, 49.5]],
        v: 1.6,
        yaw: 0.0,
        mesh: tug_mesh,
    };
    tug.step(&mut md.graph, 0.0);
    // deck crew: placements (the figures are deckcrew.js's)
    let mut crew = Vec::new();
    let mut crew_group = None;
    if opts.crew {
        crew = crew_places(&tug);
        let cg = md.add_group(g, "deckcrew");
        crew_group = Some(cg);
    }
    // the deck-edge elevators
    let mut lifts = Vec::new();
    for (i, e) in ELEVATORS.iter().enumerate() {
        let sd = m::sign(e.x0 + e.x1);
        let cx = (e.x0 + e.x1) / 2.0;
        let cz = (e.z0 + e.z1) / 2.0;
        let w = e.x1 - e.x0;
        let len = e.z1 - e.z0;
        let grp = md.add_group(g, &format!("lift-{}", i + 1));
        md.graph[grp].position.y = LIFT_UP;
        let mut k = Kit::new(0.03, 50.0 + i as f64, None);
        k.bx(w, 0.42, len, DECKC, cx, -0.2, cz); // the platform
        let mut z = e.z0 + 1.2;
        while z < e.z1 {
            k.bx(w - 0.4, 0.5, 0.25, HAZE_D, cx, -0.66, z); // girders under it
            z += 2.4;
        }
        let mut z = e.z0;
        let mut n = 0;
        while z < e.z1 - 0.01 {
            let dz = m::min(0.9, e.z1 - z);
            k.bx(
                0.5,
                0.03,
                dz,
                if n % 2 != 0 { BLACK } else { YELLOW },
                if sd > 0.0 { e.x1 - 0.25 } else { e.x0 + 0.25 },
                0.015,
                z + dz / 2.0,
            );
            z += 0.9;
            n += 1;
        }
        for z in [e.z0 + 0.25, e.z1 - 0.25] {
            let mut x = e.x0;
            let mut n = 0;
            while x < e.x1 - 0.01 {
                let dx = m::min(0.9, e.x1 - x);
                k.bx(dx, 0.03, 0.5, if n % 2 != 0 { BLACK } else { YELLOW }, x + dx / 2.0, 0.015, z);
                x += 0.9;
                n += 1;
            }
        }
        let mut x = e.x0 + 1.6;
        while x < e.x1 - 1.0 {
            let mut z = e.z0 + 1.6;
            while z < e.z1 - 1.0 {
                k.bx(0.12, 0.02, 0.12, 0x202224, x, 0.01, z); // padeyes
                z += 1.6;
            }
            x += 1.6;
        }
        let xo = if sd > 0.0 { e.x1 - 0.1 } else { e.x0 + 0.1 };
        let xi = if sd > 0.0 { e.x0 + 0.6 } else { e.x1 - 0.6 };
        k.rail(
            &[[xi, 0.0, e.z0 + 0.1], [xo, 0.0, e.z0 + 0.1], [xo, 0.0, e.z1 - 0.1], [xi, 0.0, e.z1 - 0.1]],
            1.0,
            0xb8a020,
            1.5,
            0.035,
        );
        md.add_mesh(grp, &format!("lift-{}-platform", i + 1), k.geometry(), &hull_key);
        // the console on the deck edge: JS DEFECT CARRIED: its two boxes go into the hull kit after the hull mesh was
        // built, so they are never drawn (and draw nothing from the generator that matters)
        let con = [sd * 13.2, e.z0 - 1.4];
        let key = format!("liftLamp{i}");
        let mut lm = basic_mat(0x5a3a08);
        lm.key = key.clone();
        md.add_material(lm);
        let lamp = md.add_mesh(
            g,
            "",
            sphere_geometry_with(SphereParams {
                radius: 0.12,
                width_segments: 6.0,
                height_segments: 4.0,
                ..Default::default()
            }),
            &key,
        );
        md.graph[lamp].position = Vector3::new(con[0], DECK + 1.15, con[1]);
        lifts.push(Lift {
            i,
            e: *e,
            sd,
            cx,
            cz,
            y: LIFT_UP,
            target: LIFT_UP,
            v: 0.42,
            grp,
            lamp,
            lamp_mat: key,
            con,
            moving: false,
        });
    }
    // a Hornet spotted on the forward starboard lift
    let (l1cx, l1cz, l1grp) = (lifts[0].cx, lifts[0].cz, lifts[0].grp);
    let lift_hornet = md.add_mesh(l1grp, "lift-hornet", hornet.clone(), &hull_key);
    md.graph[lift_hornet].position = Vector3::new(l1cx + 0.2, 2.05, l1cz);
    {
        let mut k = Kit::with_wear(0.0);
        chocks(&mut k, l1cx + 0.2, l1cz, 0.0, 1.6, 0.6, -4.6);
        let o = md.add_mesh(l1grp, "", k.geometry(), &hull_key);
        md.graph[o].position.y = -DECK;
    }
    // and a Tomcat in oversweep on the aft starboard lift
    let (l2cx, l2cz, l2grp) = (lifts[1].cx, lifts[1].cz, lifts[1].grp);
    let mut lift_tomcat = None;
    let tgeo = if opts.tomcat { Some(tomcat_geo()) } else { None };
    if let Some(tg) = &tgeo {
        let o = md.add_mesh(l2grp, "lift-tomcat", tg.clone(), &hull_key);
        md.graph[o].position = Vector3::new(l2cx, 0.0, l2cz);
        lift_tomcat = Some(o);
        let mut k = Kit::with_wear(0.0);
        chocks(&mut k, l2cx, l2cz, 0.0, 2.6, 0.9, -6.4);
        let o = md.add_mesh(l2grp, "", k.geometry(), &hull_key);
        md.graph[o].position.y = -DECK;
    }
    // everything parked, as footprints in the ship frame
    let mut parked = Vec::new();
    let fp_h = height_field(&hornet, 0.5);
    parked.push(Parked { x: l1cx + 0.2, z: l1cz, c: 1.0, s: 0.0, fp: fp_h, lift: 0, offset: 2.05 });
    if let Some(tg) = &tgeo {
        parked.push(Parked { x: l2cx, z: l2cz, c: 1.0, s: 0.0, fp: height_field(tg, 0.5), lift: 1, offset: 0.0 });
    }
    Albatross {
        model: md,
        parts: AlbParts {
            hull,
            deck,
            decals,
            lights,
            parked_hornets,
            tower: tw,
            band,
            dish,
            sps48,
            lamp,
            guns,
            jbd,
            crew: crew_group,
            lift_hornet,
            lift_tomcat,
            team: "team".into(),
        },
        mounts,
        crew,
        crew_seed: 21,
        tug,
        lifts,
        parked,
        jbd_k: 0.0,
        funnel: Vector3::new(ALB.tower_x + 0.1, DECK + 19.0, ALB.tower_z + 8.3),
        bow: Vector3::new(0.0, 1.0, -60.0),
        stern: Vector3::new(0.0, 0.0, 57.0),
        waterline: (61.0, 10.6),
        half_w: 27.4,
        sheet,
    }
}

/// The crew list buildAlbatross hands to createCrew, in its order (each `y ??= DECK`; walkers start at their path's
/// first point), then the tug driver and the two deck-ops directors.
fn crew_places(tug: &Tug) -> Vec<CrewPlace> {
    let p = |x: f64, z: f64, yaw: f64, jersey: &'static str, mode: Option<&'static str>, hands: bool| CrewPlace {
        x,
        y: DECK,
        z,
        yaw: Some(yaw),
        jersey,
        mode,
        hands,
        path: None,
        speed: None,
        director: None,
        seated: false,
    };
    let lso = |x: f64, z: f64, yaw: f64, mode: Option<&'static str>| CrewPlace {
        y: DECK - 0.22,
        ..p(x, z, yaw, "white", mode, false)
    };
    let walk = |jersey: &'static str, path: Vec<[f64; 2]>, speed: f64| CrewPlace {
        x: path[0][0],
        y: DECK,
        z: path[0][1],
        yaw: None,
        jersey,
        mode: Some("walk"),
        hands: false,
        path: Some(path),
        speed: Some(speed),
        director: None,
        seated: false,
    };
    let mut c = vec![
        p(-9.4, -4.2, 0.8, "green", Some("kneel"), false),
        p(4.0, -12.0, -0.5, "green", None, false),
        p(-9.6, -10.0, 0.5, "yellow", Some("signal"), false),
        p(-9.3, 1.5, 0.3, "green", Some("talk"), false),
        p(3.9, 1.2, -0.6, "white", None, true),
        p(-8.6, -48.4, 0.4, "blue", Some("talk"), false),
        p(-9.0, -47.4, -2.6, "blue", None, false),
        p(-9.6, -36.4, 1.4, "white", None, true),
        p(12.6, -44.0, 2.0, "brown", None, true),
        p(12.8, -30.5, 1.4, "red", Some("talk"), false),
        p(11.6, -18.8, 3.0, "purple", Some("talk"), false),
        p(4.8, -21.0, 0.6, "green", None, false),
        p(6.3, -3.8, 2.8, "yellow", None, true),
        p(7.2, 1.2, -1.6, "white", None, false),
        p(6.6, 3.0, -1.5, "blue", Some("talk"), false),
        p(7.1, 9.0, -2.8, "red", None, false),
        p(5.0, 22.0, 1.8, "brown", None, false),
        p(6.2, 34.0, 2.6, "purple", None, false),
        p(6.5, 27.6, -1.4, "blue", Some("kneel"), false),
        p(5.1, 41.5, -1.2, "blue", Some("kneel"), false),
        p(12.6, 54.0, 0.4, "red", Some("talk"), false),
        p(12.2, 37.6, 1.2, "purple", Some("kneel"), false),
        p(4.4, 48.8, -0.4, "yellow", Some("signal"), false),
        p(-12.5, 47.0, 0.2, "green", None, false),
        p(-12.8, 36.5, 1.1, "green", None, true),
        lso(-15.2, 42.0, PI - 0.15, Some("lso")),
        lso(-14.6, 44.2, PI + 0.2, None),
        lso(-16.0, 44.8, PI, Some("talk")),
        walk("blue", vec![[4.4, -48.0], [4.4, -6.0], [6.6, -4.0], [6.6, 16.0], [6.6, -4.0], [4.4, -6.0]], 1.3),
        walk("yellow", vec![[3.8, 18.0], [3.8, 46.0], [3.8, 18.0]], 1.1),
        walk("green", vec![[-9.0, -52.0], [2.0, -52.0], [-9.0, -52.0]], 1.4),
        walk("purple", vec![[12.8, -34.0], [12.8, -12.0], [12.8, -34.0]], 0.9),
        walk("brown", vec![[13.5, 18.0], [13.5, 54.0], [13.5, 18.0]], 1.2),
    ];
    c.push(CrewPlace {
        x: tug.seat[0],
        y: tug.seat[1],
        z: tug.seat[2],
        yaw: Some(tug.seat[3]),
        jersey: "blue",
        mode: Some("seated"),
        hands: false,
        path: None,
        speed: None,
        director: None,
        seated: true,
    });
    c.push(CrewPlace { director: Some(0), ..p(6.3, -3.8, 2.8, "yellow", None, false) });
    c.push(CrewPlace { director: Some(1), ..p(-9.6, -1.0, 0.6, "yellow", None, false) });
    c
}

impl Albatross {
    /// The canvas textures the carrier's materials name, in the JS's creation order: the decal sheet's canvas (made
    /// in `new DecalSheet` at the start of buildAlbatross), then the deck's (`deckTexture()` in buildDeck).
    pub fn canvas_names(&self) -> Vec<String> {
        vec![DECAL_TEXTURE.to_string(), DECK_TEXTURE.to_string()]
    }

    /// The named canvas as the JS has it once the carrier is built: [`DECK_TEXTURE`] (720 x 2304) or
    /// [`DECAL_TEXTURE`] (1024 x 1024). Both are static: nothing the carrier does redraws them. `None` for any other
    /// name.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        match name {
            DECK_TEXTURE => Some(deck_texture(measure)),
            DECAL_TEXTURE => Some(self.sheet.tape(measure)),
            _ => None,
        }
    }

    /// `parts.lift(i, cmd = 'toggle')`: 'up' | 'down' | 'toggle'; returns where it is going, or None for no such lift.
    pub fn lift(&mut self, i: usize, cmd: &str) -> Option<&'static str> {
        let l = self.lifts.get_mut(i)?;
        l.target = if cmd == "up" {
            LIFT_UP
        } else if cmd == "down" {
            LIFT_DOWN
        } else if l.target == LIFT_UP {
            LIFT_DOWN
        } else {
            LIFT_UP
        };
        Some(if l.target == LIFT_UP { "up" } else { "down" })
    }

    /// `parts.liftY(lx, lz)` needs `liftAt` (the simulation's); the platform heights are [`Albatross::lifts`]`[i].y`.
    /// `parts.setJBD(k, dt)`: raise the jet blast deflector towards `k` (0..1) at 0.7 / s (at once without dt).
    pub fn set_jbd(&mut self, k: f64, dt: Option<f64>) {
        let want = m::max(0.0, m::min(1.0, k));
        self.jbd_k = match dt {
            Some(dt) if dt != 0.0 => self.jbd_k + m::max(-dt * 0.7, m::min(dt * 0.7, want - self.jbd_k)),
            _ => want,
        };
        let jbd = self.parts.jbd;
        let mut e = self.model.graph[jbd].rotation();
        e.x = -self.jbd_k * 0.95;
        self.model.graph[jbd].set_rotation(e);
    }

    /// `parts.tick(dt, t, dist)`: the SPS-48 turns, the tug laps (within 450 m), the lifts travel with their console
    /// lamps flashing, the crew group shows within 450 m. (The guns' `tick` is a no-op for the Phalanx and the Sea
    /// Sparrow; the crew's own update is deckcrew.js's.)
    pub fn tick(&mut self, dt: f64, t: f64, dist: f64) {
        let s = self.parts.sps48;
        let mut e = self.model.graph[s].rotation();
        e.y += dt * 1.57;
        self.model.graph[s].set_rotation(e);
        if dist < 450.0 {
            self.tug.step(&mut self.model.graph, dt);
        }
        for l in self.lifts.iter_mut() {
            let d = l.target - l.y;
            l.moving = d.abs() > 1e-4;
            if l.moving {
                l.y += m::sign(d) * m::min(d.abs(), l.v * dt);
            }
            self.model.graph[l.grp].position.y = l.y;
            let hex = if l.moving && (t % 0.8) < 0.4 { 0xffb020 } else { 0x5a3a08 };
            self.model.material_mut(&l.lamp_mat).unwrap().color = Color::from_hex(hex as f64);
        }
        if let Some(cg) = self.parts.crew {
            self.model.graph[cg].visible = dist < 450.0;
        }
    }
}

/// The euler of a mount's yaw group etc. are set by the caller; a helper for tests.
pub fn yaw_of(g: &ngc_core::three::Graph, o: ObjId) -> Euler {
    g[o].rotation()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deck_contract() {
        assert_eq!(deck_half(0.0), 14.0);
        assert_eq!(deck_half(-66.0), 4.0);
        assert!(deck_edge(61.0).is_none());
        assert_eq!(local_deck(0.0, 0.0), 8.0);
    }
}
