//! `game/js/units/naval/albatross.js`, the simulation side: the ALBATROSS (the task force's 1980 carrier, Midway class
//! at the game's 0.44 scale) as the war, the aircraft and the people on foot meet it: the flight deck's plan (the
//! straight deck, the bow, the angled deck's sponson from the 1970 plan), the island's floors and solid boxes, the
//! ladders, the three deck-edge elevators (they travel), the parked aircraft as height fields in the deck, the jet
//! blast deflector, the fantail tug, the weapon mounts' places and arcs, the hull's sections.
//!
//! Deck contract (war.js deckY, jetfm.js DECKOPS, main.js spawnSpot): x starboard, z aft, bow at -z; deck y = 8.
//! Mesh building (the hull kit, the deck texture, decals, lights, the island's geometry, the radars, the crew's
//! meshes) is the renderer's / the model milestone's.

use crate::cv41plan::cv41_edge;
use crate::tables;
use ngc_air::airframe::{DECKOPS, land_to_ship};
use ngc_core::jsmath;
use ngc_core::three::Vector3;
use std::f64::consts::PI;
use std::sync::LazyLock;

/// A ship's dimensions (`dims`): length, width, deck height, and the island block (`TOWER_*`) where there is one.
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dims {
    pub L: f64,
    pub W: f64,
    pub DECK: f64,
    pub tower: Option<[f64; 3]>,
}

/// `ALB`.
pub const ALB: Dims = Dims { L: 120.0, W: 28.0, DECK: 8.0, tower: Some([10.5, 6.0, 17.0]) };
const W: f64 = 28.0;
pub const DECK: f64 = 8.0;
pub const TOWER_X: f64 = 10.5;
pub const TOWER_Z: f64 = 6.0;
pub const TOWER_H: f64 = 17.0;

/// `deckHalf(lz)`: half-width of the flight deck at z (the bow narrows from z -40 to 4 m at z -66).
pub fn deck_half(lz: f64) -> f64 {
    if lz > 60.0 || lz < -66.0 {
        return 0.0;
    }
    if lz >= -40.0 {
        return W / 2.0;
    }
    4.0 + 10.0 * jsmath::max(0.0, (lz + 66.0) / 26.0).sqrt()
}

/// `ANGLED`: the angled deck (13.5 deg to port), its landing area's half width, the sponson's forward port corner and
/// its z extent.
pub struct Angled {
    pub ang: f64,
    pub half_w: f64,
    pub corner: [f64; 2],
    pub z0: f64,
    pub z1: f64,
}
pub const ANGLED: Angled = Angled { ang: DECKOPS.land_ang, half_w: 6.0, corner: [-22.8, -19.0], z0: -25.0, z1: 22.0 };

/// `_l0`, `_l1`, `_lk`: where the angled centreline crosses the stern and its slope (module-level constants).
static LAND_LINE: LazyLock<([f64; 2], f64)> = LazyLock::new(|| {
    let l0 = land_to_ship(DECKOPS.land_x, 0.0, &DECKOPS);
    let l1 = land_to_ship(DECKOPS.land_x, 100.0, &DECKOPS);
    (l0, (l1[0] - l0[0]) / (l1[1] - l0[1]))
});
/// `_l0`: the landing frame's origin on the centreline (v = 0) in the ship frame.
pub fn land_l0() -> [f64; 2] {
    LAND_LINE.0
}
/// `landCentreX(lz)`: the angled centreline's x at z.
pub fn land_centre_x(lz: f64) -> f64 {
    let (l0, lk) = *LAND_LINE;
    l0[0] + (lz - l0[1]) * lk
}
/// `landAt(u, v)`: a point of the landing frame (u across, + starboard; v along, aft +) in the ship frame.
pub fn land_at(u: f64, v: f64) -> [f64; 2] {
    land_to_ship(DECKOPS.land_x + u, v, &DECKOPS)
}

/// `deckEdge(lz)`: [x port (negative), x starboard] of the flight deck at z, or `None` off the deck.
pub fn deck_edge(lz: f64) -> Option<[f64; 2]> {
    let h = deck_half(lz);
    if h == 0.0 || h.is_nan() {
        return None;
    }
    let mut xp = -h;
    if lz >= ANGLED.z0 && lz <= ANGLED.z1 {
        xp = jsmath::min(xp, cv41_edge(lz)[0]); // the 1970 plan's port edge
    }
    Some([xp, h])
}

/// `ISLAND_BOXES`: the island as solid boxes for people on foot, tower frame [x0, x1, z0, z1, y0, y1] (y above the deck).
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

/// `islandFloor(tx, tz)`: height above the flight deck of what you stand on at tower-frame (tx, tz), or `None` off
/// the island.
pub fn island_floor(tx: f64, tz: f64) -> Option<f64> {
    if tx < -3.7 || tx > 2.9 || tz < -9.0 || tz > 9.2 {
        return None;
    }
    let mut h = None;
    if tx >= -3.62 && tx < -2.3 && tz >= -7.2 && tz <= 5.2 {
        h = Some(6.4); // the catwalk
    }
    if tx >= -2.3 && tx <= 2.6 && tz >= -8.5 && tz <= 8.8 {
        h = Some(9.0); // lower levels' roofs
    }
    if tx >= -2.0 && tx <= 2.2 && tz >= 5.9 && tz <= 10.4 {
        h = Some(17.8); // funnel (its raked top)
    }
    if tx >= -2.65 && tx <= 2.65 && tz >= -6.15 && tz <= 4.15 {
        h = Some(13.3); // bridge roof
    }
    if tx >= -2.5 && tx <= 2.65 && tz >= -6.15 && tz <= 0.5 {
        h = Some(13.33); // the top deck
    }
    if tx >= -3.4 && tx <= 1.0 && tz >= 0.3 && tz <= 4.9 {
        h = Some(15.8); // pri-fly roof
    }
    h
}

/// `waterHalf(z)`: half-beam of the hull at the waterline (the bow wave hugs it).
pub fn water_half(z: f64) -> f64 {
    if z < -60.0 || z > 57.0 {
        return 0.0;
    }
    if z < -18.0 {
        let t = jsmath::min(1.0, (-18.0 - z) / 42.0);
        return 10.6 * jsmath::max(0.0, 1.0 - t * t).sqrt() * (1.0 - 0.15 * t);
    }
    if z > 30.0 { 10.6 - (z - 30.0) / 27.0 * 2.6 } else { 10.6 }
}

/// `localDeck(lx, lz)`: height (above the waterline, ship frame) of what you stand on, or -1e9 off the ship (the
/// bare deck and island; [`Albatross::local_deck`] adds the lifts and the parked aircraft).
pub fn local_deck(lx: f64, lz: f64) -> f64 {
    let mut h = -1e9;
    if let Some(e) = deck_edge(lz)
        && lx > e[0] * 0.985
        && lx < e[1] * 0.985
    {
        h = DECK;
    }
    if (lx - TOWER_X).abs() < 2.9 && (lz - TOWER_Z).abs() < 9.0 {
        h = DECK + TOWER_H;
    }
    h
}

/// A hull section (`hullRings`): its z and the starboard outline (x, y) from the keel up to the deck edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub z: f64,
    pub pts: [[f64; 2]; 10],
}
/// `hullRings(dhf = deckHalf)`.
pub fn hull_rings(dhf: impl Fn(f64) -> f64) -> Vec<Ring> {
    let zs = [
        57.0, 54.0, 48.0, 40.0, 28.0, 12.0, -4.0, -18.0, -28.0, -36.0, -42.0, -48.0, -53.0, -57.0, -60.0, -62.5, -64.5,
        -66.0,
    ];
    let mut rings = Vec::with_capacity(zs.len());
    for z in zs {
        // waterline half-beam: full 10.6 amidships, a fine entrance forward, a broad transom aft
        let mut hb = 10.6;
        if z < -18.0 {
            let t = jsmath::min(1.0, (-18.0 - z) / 42.0);
            hb = 10.6 * jsmath::max(0.0, 1.0 - t * t).sqrt() * (1.0 - 0.15 * t);
        }
        if z > 30.0 {
            hb = 10.6 - (z - 30.0) / 27.0 * 2.6;
        }
        let dh = dhf(z);
        let ystem = if z < -60.0 { (-60.0 - z) / 6.0 * 6.8 } else { -4.2 };
        let hh = if z < -36.0 { jsmath::max(hb + 0.6, dh - 1.2) } else { jsmath::min(12.2, dh - 1.8) };
        let yb = if z < -60.0 { ystem } else { -4.2 };
        let k = if z < -60.0 { 0.0 } else { 1.0 };
        let mut pts = [
            [0.0, yb],
            [jsmath::max(0.0, hb - 2.2) * k, yb],
            [hb * 0.98 * k, if z < -60.0 { yb } else { -2.4 }],
            [hb * k, if z < -60.0 { jsmath::max(yb, -0.7) } else { -0.7 }],
            [hb * k, jsmath::max(yb, 0.7)],
            [hb + (hh - hb) * 0.55, jsmath::max(yb + 0.3, 2.6)],
            [hh, jsmath::max(yb + 0.6, 4.2)],
            [hh, 6.9],
            [dh, 7.45],
            [dh, DECK],
        ];
        if z < -60.0 {
            pts[5][0] = dh * 0.35;
            pts[6][0] = dh * 0.75;
        }
        rings.push(Ring { z, pts });
    }
    rings
}

/// A climbable ladder (`ISLAND_LADDERS`, `STERN_LADDER`): ship frame; the climber faces (-sin yaw, -cos yaw) into the
/// rungs; y0 / y1 above the waterline; `top` where the climber steps off, from (lx, lz).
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
        lx: TOWER_X + tx,
        lz: TOWER_Z + tz,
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
/// `ISLAND_LADDERS`: deck -> the O-7 catwalk -> the island top deck (the upper flight caged).
pub fn island_ladders() -> [Ladder; 2] {
    [
        il(-2.42, -7.65, 0.0, 6.4, [-0.6, 0.95], "ISLAND LADDER", false),
        il(-2.76, -5.45, 6.4, 13.33, [0.9, 0.0], "ISLAND LADDER (UPPER)", true),
    ]
}
/// `STERN_LADDER`: the Jacob's ladder off the fantail (both carriers).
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

/// A deck-edge elevator's platform (`ELEVATORS`), outboard of the deck edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elevator {
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
}
pub const ELEVATORS: [Elevator; 3] = [
    Elevator { x0: 14.0, x1: 23.0, z0: -24.0, z1: -10.0 },
    Elevator { x0: 14.0, x1: 23.0, z0: 17.0, z1: 30.0 },
    Elevator { x0: -23.0, x1: -14.0, z0: -38.0, z1: -25.0 },
];
pub const LIFT_UP: f64 = DECK;
pub const LIFT_DOWN: f64 = 4.25;

/// `deckOutline(inset = 0)`: the flight deck's outline (x, z), starboard edge stern to bow then port edge bow to stern.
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
    let (mut st, mut pt) = (Vec::new(), Vec::new());
    for z in zs {
        if let Some(e) = deck_edge(jsmath::max(-65.99, jsmath::min(59.99, z))) {
            st.push([e[1] - inset, z]);
            pt.push([e[0] + inset, z]);
        }
    }
    pt.reverse();
    st.extend(pt);
    st
}

/// A weapon mount of a ship (`parts.mounts`): what it is, where, its outward direction, its gun in `parts.guns`, its
/// training arc (the ALBATROSS's), and the yaw its mount was built turned to (`gun.userData.yaw.rotation.y`).
#[derive(Clone, Debug, PartialEq)]
pub struct Mount {
    pub kind: &'static str,
    pub pos: Vector3,
    pub dir: Vector3,
    pub gun: Option<usize>,
    pub arc: Option<[f64; 2]>,
    pub yaw: f64,
}
/// The ALBATROSS's gun sponsons (`MOUNTS`): kind, x, z, y, out.
pub const MOUNTS: [(&str, f64, f64, f64, [f64; 3]); 4] = [
    ("ciws", 16.3, -29.0, DECK - 1.0, [1.0, 0.0, -0.3]),
    ("sam", -25.3, -20.5, DECK - 1.4, [-1.0, 0.0, -0.4]),
    ("ciws", -16.3, 50.0, DECK - 1.0, [-1.0, 0.0, 0.4]),
    ("sam", 16.5, 51.0, DECK - 1.4, [1.0, 0.0, 0.5]),
];
/// `parts.mounts` of the ALBATROSS.
pub fn mounts() -> Vec<Mount> {
    MOUNTS
        .iter()
        .enumerate()
        .map(|(i, &(kind, x, z, y, out))| {
            let yaw = jsmath::atan2(-out[0], -out[2]);
            Mount {
                kind,
                pos: Vector3::new(x, y, z),
                dir: Vector3::new(out[0], out[1], out[2]).normalize(),
                gun: Some(i),
                arc: Some([jsmath::atan2(-out[0], -out[2]) - 2.2, jsmath::atan2(-out[0], -out[2]) + 2.2]),
                yaw,
            }
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------ height fields
/// A footprint (`heightField`): the highest point over each `cell` of a geometry's plan, in its own frame; `h` is the
/// JS `Float32Array` (-1e9 where there is nothing); `r` how far it reaches from the origin.
#[derive(Clone, Debug, PartialEq)]
pub struct Footprint {
    pub x0: f64,
    pub z0: f64,
    pub nx: usize,
    pub nz: usize,
    pub cell: f64,
    pub h: Vec<f32>,
    pub r: f64,
}

/// `heightField(geo, cell = 0.5)` over a geometry's positions (`Float32Array`, xyz) and optional index. The JS
/// caches it per geometry; callers here keep the result.
pub fn height_field(pos: &[f32], index: Option<&[u32]>, cell: f64) -> Footprint {
    // geo.computeBoundingBox(): the min / max of the f32 positions
    let (mut mn, mut mx) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in pos.as_chunks::<3>().0 {
        for k in 0..3 {
            let v = p[k] as f64;
            if v < mn[k] {
                mn[k] = v;
            }
            if v > mx[k] {
                mx[k] = v;
            }
        }
    }
    let x0 = mn[0] - cell;
    let z0 = mn[2] - cell;
    let nx = ((mx[0] - x0) / cell).ceil() as usize + 2;
    let nz = ((mx[2] - z0) / cell).ceil() as usize + 2;
    let mut h = vec![-1e9f32; nx * nz];
    let mut put = |x: f64, z: f64, y: f64| {
        let i = ((x - x0) / cell).floor();
        let j = ((z - z0) / cell).floor();
        if i >= 0.0 && j >= 0.0 && i < nx as f64 && j < nz as f64 {
            let k = j as usize * nx + i as usize;
            if y > h[k] as f64 {
                h[k] = y as f32;
            }
        }
    };
    let nt = index.map_or(pos.len() / 3, |i| i.len()) / 3;
    let at = |t: usize| -> usize {
        match index {
            Some(i) => i[t] as usize * 3,
            None => t * 3,
        }
    };
    for t in 0..nt {
        let (a, b, c) = (at(3 * t), at(3 * t + 1), at(3 * t + 2));
        let p = |k: usize| pos[k] as f64;
        let (ax, ay, az, bx, by, bz, cx, cy, cz) =
            (p(a), p(a + 1), p(a + 2), p(b), p(b + 1), p(b + 2), p(c), p(c + 1), p(c + 2));
        // the edges (thin and vertical triangles: fins, gear legs), then the cells whose centres the triangle covers
        for [px, py, pz, qx, qy, qz] in [[ax, ay, az, bx, by, bz], [bx, by, bz, cx, cy, cz], [cx, cy, cz, ax, ay, az]] {
            let n = (jsmath::hypot2(qx - px, qz - pz) / (cell * 0.5)).ceil() + 1.0;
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
        let i0 = ((jsmath::min(jsmath::min(ax, bx), cx) - x0) / cell).floor();
        let i1 = ((jsmath::max(jsmath::max(ax, bx), cx) - x0) / cell).floor();
        let j0 = ((jsmath::min(jsmath::min(az, bz), cz) - z0) / cell).floor();
        let j1 = ((jsmath::max(jsmath::max(az, bz), cz) - z0) / cell).floor();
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
    let r = jsmath::hypot2(jsmath::max(-mn[0], mx[0]), jsmath::max(-mn[2], mx[2])) + cell;
    Footprint { x0, z0, nx, nz, cell, h, r }
}

/// `fpTop(fp, x, z)`: the top of a footprint at a point in its own frame (or -1e9).
pub fn fp_top(fp: &Footprint, x: f64, z: f64) -> f64 {
    let i = ((x - fp.x0) / fp.cell).floor();
    let j = ((z - fp.z0) / fp.cell).floor();
    if i < 0.0 || j < 0.0 || i >= fp.nx as f64 || j >= fp.nz as f64 {
        -1e9
    } else {
        fp.h[j as usize * fp.nx + i as usize] as f64
    }
}

/// The baked Hornet's footprint (`heightField(hornetGeo())`), generated from the JS (model data).
pub static HORNET_FP: LazyLock<Footprint> = LazyLock::new(|| Footprint {
    x0: tables::HORNET_FP_X0,
    z0: tables::HORNET_FP_Z0,
    nx: tables::HORNET_FP_NX,
    nz: tables::HORNET_FP_NZ,
    cell: tables::HORNET_FP_CELL,
    h: tables::HORNET_FP_H.to_vec(),
    r: tables::HORNET_FP_R,
});
/// The baked Tomcat's (oversweep, gear down; `heightField(tomcatGeo(buildTomcat))`).
pub static TOMCAT_FP: LazyLock<Footprint> = LazyLock::new(|| Footprint {
    x0: tables::TOMCAT_FP_X0,
    z0: tables::TOMCAT_FP_Z0,
    nx: tables::TOMCAT_FP_NX,
    nz: tables::TOMCAT_FP_NZ,
    cell: tables::TOMCAT_FP_CELL,
    h: tables::TOMCAT_FP_H.to_vec(),
    r: tables::TOMCAT_FP_R,
});

// ------------------------------------------------------------------------------------------------ the ship's state
/// A deck-edge elevator in use: its platform height and where it is going (~0.42 m/s), the console at the deck edge.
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
    pub moving: bool,
    /// The console (`con`): lx, lz.
    pub con: [f64; 2],
}

/// A parked aircraft as solid deck: where, its heading's cos / sin, its footprint, and what its base stands on.
#[derive(Clone, Debug, PartialEq)]
pub struct Parked {
    pub x: f64,
    pub z: f64,
    pub c: f64,
    pub s: f64,
    pub fp: &'static Footprint,
    /// `base()`: the lift it stands on and the height of the geometry's origin over the platform.
    pub lift: usize,
    pub off: f64,
}

/// A railing of a lift as a wall (`boxes()`): ship frame, y in the ship frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RailBox {
    pub lift: usize,
    pub lx: f64,
    pub lz: f64,
    pub hw: f64,
    pub hl: f64,
    pub h: f64,
    pub y0: f64,
    pub y1: f64,
}

/// The tractor doing laps round the fantail (a blue shirt driving it).
#[derive(Clone, Debug, PartialEq)]
pub struct Tug {
    pub s: f64,
    pub seat: [f64; 4],
    pub path: [[f64; 2]; 4],
    pub v: f64,
    pub yaw: f64,
    /// `tug.mesh.position` (x, z).
    pub x: f64,
    pub z: f64,
}
impl Tug {
    fn new() -> Tug {
        let mut t = Tug {
            s: 0.0,
            seat: [0.0, DECK, 0.0, 0.0],
            path: [[2.6, 56.5], [-10.5, 56.5], [-10.5, 49.5], [2.6, 49.5]],
            v: 1.6,
            yaw: 0.0,
            x: 0.0,
            z: 0.0,
        };
        t.step(0.0);
        t
    }
    /// `tug.step(dt)`.
    pub fn step(&mut self, dt: f64) {
        let p = self.path;
        let n = p.len();
        let mut seg = 0;
        self.s += self.v * dt;
        let mut s = self.s;
        let lens: Vec<f64> =
            (0..n).map(|i| jsmath::hypot2(p[(i + 1) % n][0] - p[i][0], p[(i + 1) % n][1] - p[i][1])).collect();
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
        let want = jsmath::atan2(-(b[0] - a[0]), -(b[1] - a[1]));
        let mut d = want - self.yaw;
        d = jsmath::atan2(jsmath::sin(d), jsmath::cos(d));
        self.yaw += d * jsmath::min(1.0, dt * 2.5);
        self.x = x;
        self.z = z;
        let c = jsmath::cos(self.yaw);
        let sn = jsmath::sin(self.yaw);
        self.seat = [x + 0.3 * sn, DECK + 1.05, z + 0.3 * c, self.yaw];
    }
}

/// The ALBATROSS's moving deck (`buildAlbatross`'s parts that the simulation reads and drives): the lifts, the parked
/// aircraft, the JBD, the tug.
#[derive(Clone, Debug, PartialEq)]
pub struct Albatross {
    pub lifts: Vec<Lift>,
    pub parked: Vec<Parked>,
    pub jbd_k: f64,
    pub tug: Tug,
    /// `sps48.rotation.y` (the 3-D radar turns at 1.57 rad/s).
    pub sps48: f64,
    /// The deck crew (`opts.crew !== false`).
    pub crew: Option<crate::deckcrew::DeckCrew>,
}

impl Albatross {
    /// `buildAlbatross(side, opts)`: `build_tomcat` = `opts.buildTomcat` given (ships.js passes it; the benches do not):
    /// the oversweep Tomcat parked on the aft starboard lift.
    pub fn new(build_tomcat: bool) -> Albatross {
        Albatross::with_crew(build_tomcat, true)
    }
    /// `buildAlbatross(1, { buildTomcat?, crew })`.
    pub fn with_crew(build_tomcat: bool, crew: bool) -> Albatross {
        let lifts: Vec<Lift> = ELEVATORS
            .iter()
            .enumerate()
            .map(|(i, &e)| {
                let sd = jsmath::sign(e.x0 + e.x1);
                Lift {
                    i,
                    e,
                    sd,
                    cx: (e.x0 + e.x1) / 2.0,
                    cz: (e.z0 + e.z1) / 2.0,
                    y: LIFT_UP,
                    target: LIFT_UP,
                    v: 0.42,
                    moving: false,
                    con: [sd * 13.2, e.z0 - 1.4],
                }
            })
            .collect();
        let mut parked = Vec::new();
        // the Hornet spotted on the forward starboard lift; the Tomcat on the aft one (yaw 0: c 1, s 0)
        let (c, s) = (jsmath::cos(0.0), jsmath::sin(0.0));
        parked.push(Parked { x: lifts[0].cx + 0.2, z: lifts[0].cz, c, s, fp: &HORNET_FP, lift: 0, off: 2.05 });
        if build_tomcat {
            parked.push(Parked { x: lifts[1].cx, z: lifts[1].cz, c, s, fp: &TOMCAT_FP, lift: 1, off: 0.0 });
        }
        let tug = Tug::new();
        // the deck crew (seed 21; the list's y defaults to the deck), after the tug has taken its first step
        let crew = if crew {
            Some(crate::deckcrew::DeckCrew::new(&crate::deckcrew::ALBATROSS_CREW, 21.0, DECK, tug.seat))
        } else {
            None
        };
        Albatross { lifts, parked, jbd_k: 0.0, tug, sps48: 0.0, crew }
    }

    /// `parts.liftAt(lx, lz)`: the lift there (0.3 m inboard of the platform too), or `None`.
    pub fn lift_at(&self, lx: f64, lz: f64) -> Option<usize> {
        for l in &self.lifts {
            let e = l.e;
            let inx = if l.sd > 0.0 { lx > e.x0 - 0.3 && lx < e.x1 } else { lx > e.x0 && lx < e.x1 + 0.3 };
            if inx && lz > e.z0 && lz < e.z1 {
                return Some(l.i);
            }
        }
        None
    }

    /// `parts.localDeck(lx, lz)` (`deckWith`): the deck with the lifts and the parked aircraft in it (war.js deckY).
    pub fn local_deck(&self, lx: f64, lz: f64) -> f64 {
        let mut h = local_deck(lx, lz);
        if let Some(i) = self.lift_at(lx, lz)
            && self.lifts[i].y > h
        {
            h = self.lifts[i].y;
        }
        for p in &self.parked {
            let dx = lx - p.x;
            let dz = lz - p.z;
            if dx * dx + dz * dz > p.fp.r * p.fp.r {
                continue;
            }
            let t = fp_top(p.fp, dx * p.c - dz * p.s, dx * p.s + dz * p.c);
            if t > -1e8 {
                let y = self.lifts[p.lift].y + p.off + t;
                if y > h {
                    h = y;
                }
            }
        }
        h
    }

    /// `parts.lift(i, cmd = 'toggle')`: send a lift up or down; the way it now goes, or `None` for no such lift.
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

    /// `parts.liftY(lx, lz)`: the platform height of the lift there, or `None`.
    pub fn lift_y(&self, lx: f64, lz: f64) -> Option<f64> {
        self.lift_at(lx, lz).map(|i| self.lifts[i].y)
    }

    /// `parts.boxes()`: the lifts' railings as walls, at the platforms' current heights.
    pub fn boxes(&self) -> Vec<RailBox> {
        let mut out = Vec::with_capacity(9);
        for l in &self.lifts {
            let e = l.e;
            for (lx, lz, hw, hl) in [
                (if l.sd > 0.0 { e.x1 - 0.1 } else { e.x0 + 0.1 }, l.cz, 0.12, (e.z1 - e.z0) / 2.0),
                (l.cx, e.z0 + 0.1, (e.x1 - e.x0) / 2.0, 0.12),
                (l.cx, e.z1 - 0.1, (e.x1 - e.x0) / 2.0, 0.12),
            ] {
                out.push(RailBox { lift: l.i, lx, lz, hw, hl, h: 1.05, y0: l.y, y1: l.y + 1.05 });
            }
        }
        out
    }

    /// `parts.setJBD(k, dt)`: raise / lower the jet blast deflector (instantly without a dt; 0.7 /s with one).
    pub fn set_jbd(&mut self, k: f64, dt: Option<f64>) {
        let want = jsmath::max(0.0, jsmath::min(1.0, k));
        self.jbd_k = match dt {
            Some(dt) if dt != 0.0 && !dt.is_nan() => {
                self.jbd_k + jsmath::max(-dt * 0.7, jsmath::min(dt * 0.7, want - self.jbd_k))
            }
            _ => want,
        };
    }
    /// `jbd.rotation.x`: the panel's aft edge lifts about its forward hinge.
    pub fn jbd_rot_x(&self) -> f64 {
        -self.jbd_k * 0.95
    }

    /// `parts.tick(dt, t, dist, avoid)`, the simulation of it: the radar turns, the tug laps and the deck crew move when
    /// the camera is near (`dist < 450`; SIM MODE passes 1e9), the lifts travel. (The guns' beam timers and the console
    /// lamps are the renderer's.)
    pub fn tick(&mut self, dt: f64, dist: f64, avoid: Option<&crate::deckcrew::Avoid>) {
        self.sps48 += dt * 1.57;
        if dist < 450.0 {
            self.tug.step(dt);
        }
        for l in self.lifts.iter_mut() {
            // the lifts travel; the console lamp flashes amber while one moves
            let d = l.target - l.y;
            l.moving = d.abs() > 1e-4;
            if l.moving {
                l.y += jsmath::sign(d) * jsmath::min(d.abs(), l.v * dt);
            }
        }
        // the people when the camera is near (SIM MODE: never)
        if dist < 450.0
            && let Some(c) = self.crew.as_mut()
        {
            c.update(dt, avoid, self.tug.seat);
        }
    }
    /// The console lamp of lift `i` at time `t`: lit amber while it moves (`(t % 0.8) < 0.4`).
    pub fn lamp_on(&self, i: usize, t: f64) -> bool {
        self.lifts[i].moving && (t % 0.8) < 0.4
    }
}

/// The waterline the hull foam hugs (`parts.waterline`) and how far out the ship reaches (`parts.halfW`).
pub const WATERLINE: (f64, f64) = (61.0, 10.6);
pub const HALF_W: f64 = 27.4;
/// `parts.funnel`, `parts.bow`, `parts.stern` (ship frame).
pub const FUNNEL: [f64; 3] = [TOWER_X + 0.1, DECK + 19.0, TOWER_Z + 8.3];
pub const BOW: [f64; 3] = [0.0, 1.0, -60.0];
pub const STERN: [f64; 3] = [0.0, 0.0, 57.0];
