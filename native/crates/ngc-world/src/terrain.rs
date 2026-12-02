//! The control zone's land: a port of `game/js/world/terrain.js`.
//!
//! How it is built (the JS file's own description):
//! 1. PLAN fields on a 10 m grid: the land as signed distance to the coast (a union of hand-laid ellipses and
//!    capsules, bays cut out, domain-warped), the inland relief R (regional landforms blended with a soft max, river
//!    valleys carved, a flat basin at each site), and the coast kind (beach, cliff, rocky shore between).
//! 2. The FINE pass on a 2.5 m grid: each coast kind's profile across the shore applied to the interpolated plan
//!    fields, the sea bed's shoreface and shelf, hummocks and broken rock.
//! 3. SURFACES from the fine ground's slope and what the plan knew.
//! 4. The outer ring of the grid blends into `wild_h` (open sea on both sides), so there is no seam at `BOUND`.
//!
//! Every expression keeps the JS order of operations. One JS quirk is carried on purpose: `riverAt` leaves its
//! `d` / `w` outputs from the previous grid cell when no river reaches the current one (and they start as 0 / 0), so
//! the plan's river field holds NaN and stale values far from any river. Nothing reads them except through `>`
//! comparisons, which NaN fails, so the ground is unaffected; the port keeps the same state to keep the same bits.

use std::sync::OnceLock;

use ngc_core::jsmath::{cos, exp, hypot2, max, min, pow, round, sin, to_int32};

use crate::noise::{fbm, noise, ridged, wild_h};
use crate::sites::{BOUND, ISLANDS, SEA_FLOOR};
use crate::{mix, sm};

/// The grid covers `-ZONE_E..=ZONE_E`: the zone plus its blend ring.
pub const ZONE_E: f64 = BOUND + 160.0;
/// Fine grid spacing in metres: the render lattice uses the same vertices.
pub const ZONE_C: f64 = 2.5;
/// Fine grid points per side: `Math.round(2 * ZONE_E / ZONE_C) + 1`.
pub const ZONE_N: usize = 2177;
const N: usize = ZONE_N;
/// The plan grid: 10 m.
const CC: f64 = 10.0;
const NC: usize = 545;
/// The ring where the zone's sea becomes `wild_h`'s sea.
const BLEND0: f64 = BOUND - 220.0;
const BLEND1: f64 = BOUND + 120.0;

// ------------------------------------------------------------------------------------------------- surfaces

/// The canonical surface names, by id.
pub const SURF_NAMES: [&str; 8] = ["grass", "sand", "wetsand", "rock", "mud", "dirt", "shingle", "marsh"];

const S_GRASS: u8 = 0;
const S_SAND: u8 = 1;
const S_WET: u8 = 2;
const S_ROCK: u8 = 3;
const S_MUD: u8 = 4;
const S_DIRT: u8 = 5;
const S_SHINGLE: u8 = 6;
const S_MARSH: u8 = 7;

/// One row of the surface table (`SURFACE`): `mu` peak friction for a tyre or boot, `crr` rolling resistance of a
/// pneumatic tyre, `sink` how far a wheel or foot settles (m), `speed` walking-pace factor, `skid` helicopter skid
/// friction relative to concrete; then the names this surface has in the tyre model, the track model's soils, the
/// footstep audio and the ground host.
#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub name: &'static str,
    pub mu: f64,
    pub crr: f64,
    pub sink: f64,
    pub speed: f64,
    pub skid: f64,
    pub tyre: &'static str,
    pub soil: &'static str,
    pub foot: &'static str,
    pub ground: &'static str,
}

/// `SURFACE`, indexed by surface id.
pub const SURFACE: [Surface; 8] = [
    Surface {
        name: "grass",
        mu: 0.50,
        crr: 0.06,
        sink: 0.02,
        speed: 0.95,
        skid: 0.85,
        tyre: "grass",
        soil: "grass",
        foot: "grass",
        ground: "grass",
    },
    Surface {
        name: "sand",
        mu: 0.50,
        crr: 0.18,
        sink: 0.06,
        speed: 0.80,
        skid: 1.20,
        tyre: "sand",
        soil: "sand",
        foot: "sand",
        ground: "sand",
    },
    Surface {
        name: "wetsand",
        mu: 0.62,
        crr: 0.06,
        sink: 0.02,
        speed: 0.95,
        skid: 1.00,
        tyre: "dirt",
        soil: "dirt",
        foot: "sand",
        ground: "dirt",
    },
    Surface {
        name: "rock",
        mu: 0.70,
        crr: 0.02,
        sink: 0.0,
        speed: 0.85,
        skid: 1.05,
        tyre: "rock",
        soil: "rock",
        foot: "rock",
        ground: "rock",
    },
    Surface {
        name: "mud",
        mu: 0.35,
        crr: 0.13,
        sink: 0.08,
        speed: 0.70,
        skid: 0.70,
        tyre: "mud",
        soil: "mud",
        foot: "mud",
        ground: "mud",
    },
    Surface {
        name: "dirt",
        mu: 0.65,
        crr: 0.04,
        sink: 0.02,
        speed: 1.00,
        skid: 1.00,
        tyre: "dirt",
        soil: "dirt",
        foot: "dirt",
        ground: "dirt",
    },
    Surface {
        name: "shingle",
        mu: 0.55,
        crr: 0.09,
        sink: 0.04,
        speed: 0.80,
        skid: 1.10,
        tyre: "sand",
        soil: "sand",
        foot: "rock",
        ground: "sand",
    },
    Surface {
        name: "marsh",
        mu: 0.30,
        crr: 0.20,
        sink: 0.15,
        speed: 0.55,
        skid: 0.80,
        tyre: "mud",
        soil: "bog",
        foot: "mud",
        ground: "mud",
    },
];

// ------------------------------------------------------------------------------------------------- small maths

/// Soft max (no crease).
#[inline]
fn smax(a: f64, b: f64, k: f64) -> f64 {
    let h = max(0.0, min(1.0, 0.5 + 0.5 * (a - b) / k));
    mix(b, a, h) + k * h * (1.0 - h)
}

/// Distance from (x, z) to the segment a-b.
#[inline]
fn seg_d(x: f64, z: f64, ax: f64, az: f64, bx: f64, bz: f64) -> f64 {
    let dx = bx - ax;
    let dz = bz - az;
    let t = max(0.0, min(1.0, ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)));
    hypot2(x - ax - dx * t, z - az - dz * t)
}

/// A signed-distance shape in metres, positive inside: a capsule, or (approximately) a rotated ellipse.
#[derive(Clone, Copy, Debug)]
enum Shape {
    Cap { ax: f64, az: f64, bx: f64, bz: f64, r: f64 },
    Ell { cx: f64, cz: f64, rx: f64, rz: f64, c: f64, s: f64, m: f64 },
}

fn cap(ax: f64, az: f64, bx: f64, bz: f64, r: f64) -> Shape {
    Shape::Cap { ax, az, bx, bz, r }
}

fn ell(cx: f64, cz: f64, rx: f64, rz: f64, rot: f64) -> Shape {
    Shape::Ell { cx, cz, rx, rz, c: cos(rot), s: sin(rot), m: min(rx, rz) }
}

impl Shape {
    #[inline]
    fn at(&self, x: f64, z: f64) -> f64 {
        match *self {
            Shape::Cap { ax, az, bx, bz, r } => r - seg_d(x, z, ax, az, bx, bz),
            Shape::Ell { cx, cz, rx, rz, c, s, m } => {
                let dx = x - cx;
                let dz = z - cz;
                let u = (c * dx + s * dz) / rx;
                let v = (-s * dx + c * dz) / rz;
                (1.0 - hypot2(u, v)) * m
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------- the plan

struct River {
    pts: &'static [[f64; 2]],
    h0: f64,
    w0: f64,
    w1: f64,
    tide: f64,
}

/// Rivers: polylines from source to mouth (the last point is in the sea); floor heights at the source.
const RIVERS: [River; 3] = [
    // the Kessel: spine -> WELLSPRING -> the farmland -> THE SOUND
    River {
        pts: &[
            [-320.0, -1220.0],
            [-470.0, -980.0],
            [-540.0, -720.0],
            [-430.0, -420.0],
            [-300.0, -170.0],
            [-190.0, 120.0],
            [-110.0, 330.0],
            [-60.0, 520.0],
        ],
        h0: 70.0,
        w0: 14.0,
        w1: 55.0,
        tide: 0.45,
    },
    // the west river, past DRIFTWOOD
    River {
        pts: &[
            [-1000.0, -1120.0],
            [-1200.0, -900.0],
            [-1420.0, -720.0],
            [-1700.0, -640.0],
            [-1950.0, -620.0],
            [-2200.0, -640.0],
        ],
        h0: 60.0,
        w0: 12.0,
        w1: 45.0,
        tide: 0.5,
    },
    // the north valley down to ANVIL's harbour
    River {
        pts: &[[480.0, -1250.0], [560.0, -1480.0], [600.0, -1700.0], [620.0, -1900.0], [640.0, -2050.0]],
        h0: 80.0,
        w0: 10.0,
        w1: 35.0,
        tide: 0.7,
    },
];

/// The mountain spine across the north.
const SPINE_AX: f64 = -1050.0;
const SPINE_AZ: f64 = -1330.0;
const SPINE_BX: f64 = 1050.0;
const SPINE_BZ: f64 = -1300.0;
const SPINE_W: f64 = 520.0;
const SPINE_FALL: f64 = 380.0;

/// The hand-laid plan: every shape list of the JS file, built once (the ellipses take a cos and a sin each).
struct Layout {
    land: Vec<Shape>,
    sea: Vec<Shape>,
    plateau: Shape,
    whills: Shape,
    hhills: Shape,
    low: Vec<Shape>,
    beachy: Vec<Shape>,
    cliffy: Vec<Shape>,
}

fn layout() -> Layout {
    Layout {
        // North is -z (the map's top).
        land: vec![
            ell(100.0, -450.0, 1950.0, 1400.0, 0.08),      // the main island
            ell(1520.0, -1430.0, 620.0, 470.0, 0.2),       // its north-east lobe (IRONHOLD)
            ell(-1000.0, 430.0, 900.0, 520.0, -0.2), // the south-west lobe (FORGE), across the strait from HOME ISLAND
            cap(-1050.0, -950.0, -1650.0, -1460.0, 330.0), // the north-west peninsula (NORTH ROCK)
            cap(-1300.0, 330.0, -2060.0, 370.0, 270.0), // the west headland (LOOKOUT)
            cap(-1450.0, -420.0, -2080.0, -470.0, 280.0), // DRIFTWOOD's coast
            cap(1300.0, -420.0, 2090.0, -380.0, 320.0), // the east headland under the plateau (BEACON)
            cap(900.0, -50.0, 2040.0, 440.0, 360.0), // the south-east (KILN)
            cap(560.0, 890.0, 260.0, 1090.0, 95.0),  // the sand spit across THE SOUND's mouth (SANDBAR)
            ell(-1150.0, 1580.0, 1000.0, 390.0, -0.12), // HOME ISLAND
            ell(1450.0, 1380.0, 540.0, 380.0, 0.25), // SOUTH REEF
            ell(260.0, 1980.0, 210.0, 160.0, 0.4),   // ECHO's islet
            ell(-2150.0, 1150.0, 130.0, 90.0, 0.6),  // islets
            ell(2200.0, 1050.0, 110.0, 80.0, -0.3),
            ell(-600.0, -2150.0, 90.0, 70.0, 0.2),
        ],
        sea: vec![
            cap(-50.0, 1150.0, -20.0, 650.0, 285.0), // THE SOUND: a deep bay from the south to CITADEL's door
            cap(1130.0, -2350.0, 1215.0, -1300.0, 285.0), // IRON BAY: from the north to IRONHOLD's shipyard
            cap(-2300.0, 900.0, -1750.0, 820.0, 120.0), // the west bay between LOOKOUT's headland and the strait
        ],
        plateau: ell(1180.0, -480.0, 760.0, 520.0, 0.1), // the limestone plateau: 105 m, escarpment W and S
        whills: ell(-1600.0, -80.0, 600.0, 850.0, 0.15), // the granite hills in the west
        hhills: ell(-1520.0, 1560.0, 560.0, 300.0, -0.12), // HOME ISLAND's hills
        // low islands and the spit: relief held down
        low: vec![
            ell(1450.0, 1380.0, 600.0, 440.0, 0.25),
            ell(260.0, 1980.0, 260.0, 200.0, 0.4),
            cap(560.0, 890.0, 260.0, 1090.0, 160.0),
        ],
        // beaches: lowland coasts, plus these preferred stretches (landing beaches, holiday sand)
        beachy: vec![
            ell(-1250.0, 1900.0, 700.0, 260.0, -0.1),
            ell(-500.0, 1450.0, 260.0, 260.0, 0.0),
            ell(0.0, 950.0, 420.0, 300.0, 0.0),
            ell(1450.0, 1600.0, 600.0, 260.0, 0.25),
            ell(-900.0, 980.0, 500.0, 160.0, -0.2),
            ell(1950.0, 650.0, 300.0, 260.0, 0.0),
            ell(600.0, 1000.0, 360.0, 200.0, 0.0),
        ],
        cliffy: vec![
            ell(-300.0, -1850.0, 900.0, 220.0, 0.03),
            ell(-2150.0, 100.0, 250.0, 700.0, 0.1),
            ell(2100.0, -420.0, 200.0, 380.0, 0.0),
            ell(-1900.0, 1500.0, 260.0, 300.0, 0.0),
        ],
    }
}

/// Signed distance to the coast (m, + on land) before the sites claim their own ground.
fn land_sd(l: &Layout, x: f64, z: f64) -> f64 {
    // the coastline: domain-warped (bays and headlands at ~1 km and ~250 m), then a small-scale ragged edge
    let wx = x + 230.0 * fbm(x / 1300.0 + 3.1, z / 1300.0 - 8.4, 3) + 60.0 * noise(x / 260.0 + 1.7, z / 260.0 + 4.4);
    let wz = z + 230.0 * fbm(x / 1300.0 - 5.3, z / 1300.0 + 1.9, 3) + 60.0 * noise(x / 260.0 - 2.9, z / 260.0 - 6.1);
    let mut m = -1e9;
    for f in &l.land {
        let v = f.at(wx, wz);
        if v > m {
            m = v;
        }
    }
    for f in &l.sea {
        let v = f.at(wx, wz);
        if -v < m {
            m = -v;
        }
    }
    m += 45.0 * fbm(x / 520.0 + 9.1, z / 520.0 + 2.2, 2);
    m
}

/// Per site: its centre, keep-land radius, basin radii and height.
struct SiteMask {
    x: f64,
    z: f64,
    keep: f64,
    rin: f64,
    rout: f64,
    h: f64,
}

fn site_mask() -> Vec<SiteMask> {
    ISLANDS
        .iter()
        .map(|i| {
            let k = if i.cave() { 0.85 } else { 0.75 };
            SiteMask { x: i.x, z: i.z, keep: i.r * 0.8, rin: i.r * k, rout: i.r * k + 260.0 + i.r * 0.5, h: i.basin_h }
        })
        .collect()
}

/// The inland relief where there is land.
fn relief(l: &Layout, x: f64, z: f64) -> f64 {
    // farmland / lowland everywhere: long gentle swells 5-40 m
    let mut r = 7.0
        + 26.0 * (0.5 + 0.5 * fbm(x / 1500.0 + 2.7, z / 1500.0 - 1.1, 3))
        + 7.0 * noise(x / 420.0 + 5.5, z / 420.0 + 3.3);
    // scattered farm hills and downs (20-70 m)
    {
        let hv = fbm(x / 650.0 + 7.7, z / 650.0 - 3.9, 3);
        if hv > 0.0 {
            r += 130.0 * hv * hv * (0.6 + 0.4 * noise(x / 210.0, z / 210.0 + 2.0));
        }
    }
    // the mountain spine: ridged crests, peaks 300-380 m, spurs falling to the lowland
    let ds = seg_d(x, z, SPINE_AX, SPINE_AZ, SPINE_BX, SPINE_BZ);
    let spine = sm(SPINE_W + SPINE_FALL, SPINE_W - 120.0, ds);
    if spine > 0.0 {
        let rd = ridged(x / 1150.0 + 4.2, z / 1150.0 - 2.6, 5);
        r = smax(
            r,
            spine * (60.0 + 330.0 * rd * rd * (0.55 + 0.45 * (1.0 - ds / (SPINE_W + SPINE_FALL))) + 40.0 * spine),
            25.0,
        );
    }
    // the plateau: a flat top at ~105 m with a steep escarpment (the edge is a narrow band of the ellipse field)
    let pv = l.plateau.at(x + 70.0 * noise(x / 300.0, z / 300.0 + 7.0), z + 70.0 * noise(x / 300.0 + 3.0, z / 300.0));
    let pt = sm(-35.0, 45.0, pv);
    if pt > 0.0 {
        r = smax(
            r,
            pt * (98.0 + 10.0 * fbm(x / 600.0 + 1.3, z / 600.0 + 8.8, 2)) + 3.0 * noise(x / 90.0, z / 90.0),
            10.0,
        );
    }
    // the granite hills of the west and HOME ISLAND: rounded hills and tors
    let wh = sm(-60.0, 260.0, l.whills.at(x, z));
    if wh > 0.0 {
        r = smax(r, wh * (45.0 + 115.0 * (0.5 + 0.5 * fbm(x / 520.0 - 3.3, z / 520.0 + 6.6, 4))), 20.0);
    }
    let hh = sm(-40.0, 160.0, l.hhills.at(x, z));
    if hh > 0.0 {
        r = smax(r, hh * (30.0 + 75.0 * (0.5 + 0.5 * fbm(x / 380.0 + 8.8, z / 380.0 - 4.4, 3))), 15.0);
    }
    // the low islands and the spit
    let mut low = 0.0;
    for f in &l.low {
        low = max(low, sm(-80.0, 60.0, f.at(x, z)));
    }
    if low > 0.0 {
        r = mix(r, 3.0 + 9.0 * (0.5 + 0.5 * fbm(x / 300.0 + 1.1, z / 300.0 + 2.2, 2)), low);
    }
    r
}

/// `riverAt`'s output object. `d` and `w` are only written when a river reaches the point, so they carry over from
/// the previous call otherwise: the JS behaviour, kept (see the module comment).
#[derive(Clone, Copy, Debug, Default)]
struct RiverOut {
    v: f64,
    floor: f64,
    t: f64,
    d: f64,
    w: f64,
}

/// Rivers: distance to the (meandering) course and where along it (0 source .. 1 mouth).
fn river_at(x: f64, z: f64, out: &mut RiverOut) {
    out.v = 0.0;
    out.floor = 0.0;
    out.t = 0.0;
    let mx = x + 35.0 * noise(x / 170.0 + 3.3, z / 170.0 - 1.2);
    let mz = z + 35.0 * noise(x / 170.0 - 6.1, z / 170.0 + 2.8);
    for rv in &RIVERS {
        let p = rv.pts;
        let mut len = 0.0;
        for i in 1..p.len() {
            len += hypot2(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]);
        }
        let mut acc = 0.0;
        let mut bd = 1e9;
        let mut bt = 0.0;
        for i in 1..p.len() {
            let [ax, az] = p[i - 1];
            let [bx, bz] = p[i];
            let sl = hypot2(bx - ax, bz - az);
            let dx = bx - ax;
            let dz = bz - az;
            let t = max(0.0, min(1.0, ((mx - ax) * dx + (mz - az) * dz) / (sl * sl)));
            let d = hypot2(mx - ax - dx * t, mz - az - dz * t);
            if d < bd {
                bd = d;
                bt = (acc + t * sl) / len;
            }
            acc += sl;
        }
        // the upper river a stream in its valley; from rv.tide on a tidal river (the floor is below the sea), widening to the mouth
        let est = sm(rv.tide, 1.0, bt);
        let w = mix(rv.w0, rv.w1, bt) * (1.0 + 0.8 * est);
        let side = 140.0 + 220.0 * (1.0 - bt);
        let floor = if bt < rv.tide - 0.08 {
            mix(rv.h0, 1.2, pow(bt / (rv.tide - 0.08), 0.8))
        } else {
            mix(1.2, -3.2, sm(rv.tide - 0.08, rv.tide + 0.06, bt)) - 0.8 * est
        };
        let v = 1.0 - sm(w, w + side, bd);
        if v > out.v {
            out.v = v;
            out.floor = floor;
            out.t = bt;
            out.d = bd;
            out.w = w;
        }
    }
}

/// The plan fields on the 10 m grid (each a JS `Float32Array`).
struct Plan {
    s: Vec<f32>,
    r: Vec<f32>,
    wb: Vec<f32>,
    wc: Vec<f32>,
    rv: Vec<f32>,
}

/// The plan fields at a point (`planAt`): `s` signed distance to the coast (m, + inland), `r` the relief (m),
/// `wb` / `wc` how much the nearby coast is beach / cliff, `riv` the stream and its flood plain.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlanSample {
    pub s: f64,
    pub r: f64,
    pub wb: f64,
    pub wc: f64,
    pub riv: f64,
}

fn bake_plan(l: &Layout) -> Plan {
    let mut ps = vec![0f32; NC * NC];
    let mut pr = vec![0f32; NC * NC];
    let mut pwb = vec![0f32; NC * NC];
    let mut pwc = vec![0f32; NC * NC];
    let mut prv = vec![0f32; NC * NC];
    let sites = site_mask();
    let mut rvo = RiverOut::default(); // one object for the whole scan, as in JS
    for j in 0..NC {
        let z = -ZONE_E + j as f64 * CC;
        for i in 0..NC {
            let x = -ZONE_E + i as f64 * CC;
            let k = j * NC + i;
            let mut s = land_sd(l, x, z);
            for q in &sites {
                // every site stands on its own land
                let d = hypot2(x - q.x, z - q.z);
                if q.keep - d > s {
                    s = q.keep - d;
                }
            }
            if s < -380.0 {
                // open sea: the shelf decides, no relief to work out
                ps[k] = s as f32;
                continue;
            }
            let mut r = relief(l, x, z);
            // the sites' basins: town ground graded to the site's height
            let mut keep = 1.0;
            for q in &sites {
                let d = hypot2(x - q.x, z - q.z);
                if d < q.rout {
                    let t = sm(q.rin, q.rout, d);
                    r = mix(q.h + min(4.0, max(0.0, r - q.h) * 0.1) * sm(0.3 * q.rin, q.rin, d), r, t);
                    keep *= sm(q.rin * 0.8 + 10.0, q.rin * 0.8 + 110.0, d);
                }
            }
            // river valleys: the ground falls to the stream's graded floor (only ever lowered), the stream's own bed,
            // an estuary below sea level in the last third; they pass the towns but never cut a pad or a base
            river_at(x, z, &mut rvo);
            let vk = rvo.v * keep;
            if vk > 0.0 {
                let cut = max(0.0, r - max(rvo.floor, 1.3));
                r -= cut * vk * (0.85 + 0.15 * vk);
            }
            if rvo.d < rvo.w * 0.6 && keep > 0.0 {
                r = mix(r, min(r, rvo.floor - 2.2 * (1.0 - rvo.d / (rvo.w * 0.6))), keep);
            }
            let rv = keep * (1.0 - sm(rvo.w * 0.7, rvo.w * 1.9, rvo.d)); // the stream and its flood plain, for the surfaces
            // coast kind: beach where the lowland meets the sea (and the stretches in BEACHY), cliffs where high ground does
            let mut pb = 0.0;
            let mut pc = 0.0;
            for f in &l.beachy {
                pb = max(pb, sm(-60.0, 80.0, f.at(x, z)));
            }
            for f in &l.cliffy {
                pc = max(pc, sm(-60.0, 80.0, f.at(x, z)));
            }
            let n = noise(x / 380.0 + 2.2, z / 380.0 - 7.7);
            let wb =
                max(pb, sm(0.05, 0.3, n) * (1.0 - sm(12.0, 26.0, r))) * (1.0 - sm(28.0, 50.0, r)) * sm(0.5, 2.5, r);
            let wc = max(pc * sm(14.0, 30.0, r), sm(26.0, 60.0, r) * sm(-0.3, 0.1, n + 0.25)) * (1.0 - wb);
            ps[k] = s as f32;
            pr[k] = r as f32;
            pwb[k] = wb as f32;
            pwc[k] = wc as f32;
            prv[k] = rv as f32;
        }
    }
    Plan { s: ps, r: pr, wb: pwb, wc: pwc, rv: prv }
}

impl Plan {
    /// Bilinear read of the plan fields (`planLerp`).
    fn lerp(&self, x: f64, z: f64) -> PlanSample {
        let mut gx = (x + ZONE_E) / CC;
        let mut gz = (z + ZONE_E) / CC;
        gx = max(0.0, min(NC as f64 - 1.001, gx));
        gz = max(0.0, min(NC as f64 - 1.001, gz));
        let i = to_int32(gx);
        let j = to_int32(gz);
        let fx = gx - i as f64;
        let fz = gz - j as f64;
        let k = j as usize * NC + i as usize;
        let l = |a: &[f32]| {
            let (a0, b, c, d) = (a[k] as f64, a[k + 1] as f64, a[k + NC] as f64, a[k + NC + 1] as f64);
            a0 + (b - a0) * fx + (c - a0) * fz + (a0 - b - c + d) * fx * fz
        };
        PlanSample { s: l(&self.s), r: l(&self.r), wb: l(&self.wb), wc: l(&self.wc), riv: l(&self.rv) }
    }
}

// ------------------------------------------------------------------------------------------------- the fine ground

fn ground_at(x: f64, z: f64, p: &PlanSample) -> f64 {
    let s = p.s;
    let r = p.r;
    let wb = p.wb * sm(0.5, 3.0, r);
    let wc = p.wc;
    let wr = max(0.0, 1.0 - wb - wc);
    let mut h;
    if s >= 0.0 {
        // beach: foreshore 1 in 15 to the berm (~1.7 m), a backshore with low dunes, then up to the land over a long run
        let mut hb = 0.0;
        if wb > 0.0 {
            let g = 0.066;
            let berm = 1.7 + 0.2 * noise(x / 60.0, z / 60.0);
            let sb = berm / g;
            hb = if s < sb { g * s } else { berm + 0.15 * sm(sb, sb + 8.0, s) };
            let ds = s - sb - 8.0;
            if ds > 0.0 && r < 25.0 {
                // the dune ridge. JS: Math.exp(-(((ds - 14) / 9) ** 2)); an optimised `** 2` is a multiply
                let q = (ds - 14.0) / 9.0;
                hb += max(0.0, (1.2 + 1.8 * (0.5 + 0.5 * noise(x / 26.0 + 9.0, z / 26.0))) * exp(-(q * q)));
            }
            hb = mix(hb, r, sm(sb + 12.0, sb + 40.0 + r.abs() * 3.5, s));
        }
        // rocky shore: a bank rising to the land; cliff: the land right to the edge, a short broken face
        let hr = r * sm(0.0, 22.0 + r.abs() * 0.7, s) + 0.9 * sm(0.0, 5.0, s) * (if r > 0.0 { 1.0 } else { 0.0 });
        let hc = r * sm(0.0, 4.0 + max(0.0, r) * 0.09, s) + 0.5 * sm(0.0, 2.0, s);
        h = wb * hb + wc * hc + wr * hr;
        if r < 0.0 {
            h = min(h, r * sm(0.0, 30.0, s)); // estuary water reaches the coast
        }
    } else {
        // the sea bed: shoreface, then the shelf (-14), deeper (-26) offshore; cliffs drop straight to deep water
        let d = -s;
        let hb = if d < 45.0 { -0.066 * d } else { -2.97 - (d - 45.0) * 0.03 };
        let hc = -3.0 - d * 0.35;
        let hr = -0.6 - d * 0.16;
        // (back to the -14 shelf where wild_h takes over)
        h = max(
            wb * hb + wc * hc + wr * hr,
            -14.0 - 12.0 * sm(300.0, 1000.0, d) * (1.0 - sm(BOUND - 1200.0, BOUND - 200.0, max(x.abs(), z.abs()))),
        );
        if wc > 0.3 && d < 70.0 {
            // sea stacks: the headland the sea has not taken yet
            let st = noise(x / 23.0 + 4.1, z / 23.0 - 2.9);
            if st > 0.56 && d > 12.0 {
                h = max(h, mix(h, (8.0 + 18.0 * noise(x / 61.0, z / 61.0 + 3.0)) * wc, sm(0.56, 0.62, st)));
            }
        }
    }
    // near-camera relief: grass hummocks, broken rock on cliffs and the high spine
    if h > 0.0 {
        let f1 = noise(x / 9.3 + 1.1, z / 9.3 - 2.3);
        let sandy = wb * (1.0 - sm(40.0, 80.0, s));
        h += (1.0 - sandy) * 0.35 * f1 * sm(0.0, 6.0, s);
        let rocky = max(wc * (1.0 - sm(0.0, 30.0, s)), sm(150.0, 260.0, r));
        if rocky > 0.0 {
            h += rocky * 1.6 * max(0.0, noise(x / 6.1 - 4.2, z / 6.1 + 3.8) + 0.1);
        }
    }
    h
}

// ------------------------------------------------------------------------------------------------- the bake

/// The baked control zone: heights and surface ids on the 2.5 m grid, and the 10 m plan they came from.
pub struct Zone {
    /// `ZONE_N * ZONE_N` heights, row-major (z, then x): the JS `Float32Array`.
    h: Vec<f32>,
    /// A surface id per grid point (index into [`SURF_NAMES`]).
    sid: Vec<u8>,
    plan: Plan,
}

/// The zone, baked on first use (about as the JS bakes on its first height query).
pub fn zone() -> &'static Zone {
    static ZONE: OnceLock<Zone> = OnceLock::new();
    ZONE.get_or_init(Zone::bake)
}

impl Zone {
    /// Build the plan, the fine ground and the surfaces.
    pub fn bake() -> Zone {
        let l = layout();
        let plan = bake_plan(&l);
        let mut h = vec![0f32; N * N];
        let mut sid = vec![0u8; N * N];
        for j in 0..N {
            let z = -ZONE_E + j as f64 * ZONE_C;
            for i in 0..N {
                let x = -ZONE_E + i as f64 * ZONE_C;
                let k = j * N + i;
                let cheb = max(x.abs(), z.abs());
                let p = plan.lerp(x, z);
                let mut v = ground_at(x, z, &p);
                if cheb > BLEND0 {
                    v = mix(v, wild_h(x, z), sm(BLEND0, BLEND1, cheb)); // the seam ring: the zone's sea becomes the wild sea
                }
                h[k] = v as f32;
            }
        }
        // ---- surfaces, from the fine ground (its slope) and what the plan knew
        for j in 1..N - 1 {
            let z = -ZONE_E + j as f64 * ZONE_C;
            for i in 1..N - 1 {
                let k = j * N + i;
                let hk = h[k] as f64;
                let x = -ZONE_E + i as f64 * ZONE_C;
                let gx = (h[k + 1] as f64 - h[k - 1] as f64) / (2.0 * ZONE_C);
                let gz = (h[k + N] as f64 - h[k - N] as f64) / (2.0 * ZONE_C);
                let sl = hypot2(gx, gz); // rise per metre
                let p = plan.lerp(x, z);
                let wb = p.wb;
                let s = p.s;
                if hk <= 0.0 {
                    // the sea bed
                    sid[k] = if (wb > 0.4 || hk < -4.0) && sl < 0.45 {
                        S_SAND
                    } else if sl > 0.25 || p.wc > 0.5 {
                        S_ROCK
                    } else {
                        S_SHINGLE
                    };
                    continue;
                }
                let n1 = noise(x / 13.0 + 7.7, z / 13.0 - 1.3);
                sid[k] = if sl > 0.85 || (p.wc > 0.5 && s < 25.0 && sl > 0.45) {
                    S_ROCK // cliffs, crags, the escarpment
                } else if wb > 0.35 && hk < 0.6 && sl < 0.2 {
                    S_WET // the swash zone
                } else if wb > 0.3 + 0.25 * n1 && s < 52.0 + 18.0 * n1 && p.r < 30.0 {
                    if s > 40.0 && n1 > 0.25 { S_GRASS } else { S_SAND } // beach, dunes (marram tufts)
                } else if wb < 0.35 && hk < 1.5 && s < 14.0 {
                    if sl > 0.5 { S_ROCK } else { S_SHINGLE } // the strand under a rocky bank
                } else if p.riv > 0.55 && sl < 0.12 && hk < 4.0 {
                    S_MARSH // estuary salt marsh
                } else if p.riv > 0.75 && sl < 0.1 {
                    S_MUD // the stream's flood plain
                } else if (sl > 0.6 && n1 > -0.1) || (sl > 0.42 && n1 > 0.3) || (hk > 230.0 && sl > 0.3) {
                    S_ROCK // outcrops, scree, the high spine
                } else if (noise(x / 19.0 - 3.3, z / 19.0 + 6.1) < -0.56 && sl > 0.12 && sl < 0.3)
                    || (sl > 0.4 && n1 < -0.4)
                {
                    S_DIRT // worn earth on the slopes, sheep scrapes
                } else {
                    S_GRASS
                };
            }
        }
        Zone { h, sid, plan }
    }

    /// `zoneH(x, z)`: the natural ground / sea-bed height inside the zone grid, else `SEA_FLOOR`.
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let gx = (x + ZONE_E) / ZONE_C;
        let gz = (z + ZONE_E) / ZONE_C;
        if !(gx >= 0.0 && gz >= 0.0 && gx < (N - 1) as f64 && gz < (N - 1) as f64) {
            return SEA_FLOOR;
        }
        let i = gx as usize;
        let j = gz as usize;
        let fx = gx - i as f64;
        let fz = gz - j as f64;
        let k = j * N + i;
        let (a, b, c, d) = (self.h[k] as f64, self.h[k + 1] as f64, self.h[k + N] as f64, self.h[k + N + 1] as f64);
        a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
    }

    /// `zoneSurfId(x, z)`: the surface id of the nearest grid point (sand outside the grid).
    pub fn surf_id(&self, x: f64, z: f64) -> u8 {
        let i = round((x + ZONE_E) / ZONE_C);
        let j = round((z + ZONE_E) / ZONE_C);
        if !(i >= 0.0 && j >= 0.0 && i < N as f64 && j < N as f64) {
            return S_SAND;
        }
        self.sid[j as usize * N + i as usize]
    }

    /// `zoneSurf(x, z)`: the surface table row at a point.
    pub fn surface(&self, x: f64, z: f64) -> &'static Surface {
        &SURFACE[self.surf_id(x, z) as usize]
    }

    /// `planAt(x, z)`: the plan fields at a point (tools, the overview map).
    pub fn plan_at(&self, x: f64, z: f64) -> PlanSample {
        self.plan.lerp(x, z)
    }

    /// `zoneGrid()`: the heights and surface ids, `ZONE_N` per side, row-major (z, then x).
    pub fn grid(&self) -> (&[f32], &[u8]) {
        (&self.h, &self.sid)
    }
}

/// `inGrid(x, z)`.
pub fn in_grid(x: f64, z: f64) -> bool {
    x.abs() < ZONE_E - 2.0 && z.abs() < ZONE_E - 2.0
}
