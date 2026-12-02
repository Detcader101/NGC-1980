//! The coasts of the control zone: the rest of `game/js/world/terrain.js`'s queries (`GEOLOGY`, `geologyOf`,
//! `islandInfo`, `shoreAt`, `beaches`, `beachesOf`, `zoneSurf`), on the baked zone of terrain.rs.

use std::sync::OnceLock;

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sin};

use crate::sites::{ISLANDS, Site};
use crate::terrain::{SURF_NAMES, zone};

/// One region's look: rock / sand colours (linear-ish RGB), ruggedness, tors, cliffs (`GEOLOGY`).
#[derive(Clone, Copy, Debug)]
pub struct Geology {
    pub name: &'static str,
    pub rock: [f64; 3],
    pub sand: [f64; 3],
    pub rugged: f64,
    pub tors: f64,
    pub cliffs: f64,
}

pub const GEOLOGY: [Geology; 4] = [
    Geology {
        name: "granite",
        rock: [0.56, 0.55, 0.52],
        sand: [0.86, 0.79, 0.60],
        rugged: 1.0,
        tors: 1.0,
        cliffs: 1.0,
    },
    Geology {
        name: "volcanic",
        rock: [0.30, 0.28, 0.27],
        sand: [0.48, 0.45, 0.42],
        rugged: 1.2,
        tors: 0.6,
        cliffs: 1.2,
    },
    Geology {
        name: "limestone",
        rock: [0.74, 0.72, 0.64],
        sand: [0.94, 0.91, 0.80],
        rugged: 0.6,
        tors: 0.2,
        cliffs: 0.7,
    },
    Geology {
        name: "sandstone",
        rock: [0.62, 0.45, 0.33],
        sand: [0.88, 0.74, 0.52],
        rugged: 0.8,
        tors: 0.5,
        cliffs: 1.0,
    },
];

/// `geologyOf(I)`: granite in the west, the spine and HOME ISLAND; limestone on the plateau and the south-east;
/// sandstone in the farmland and the river country; volcanic round IRON BAY.
pub fn geology_of(i: &Site) -> &'static str {
    match i.name {
        "IRONHOLD" | "ANVIL" => "volcanic",
        "CINDER" | "BEACON" | "KILN" | "SOUTH REEF" | "ECHO" | "SANDBAR" => "limestone",
        "CITADEL" | "WELLSPRING" | "FORGE" => "sandstone",
        _ => "granite",
    }
}

/// `zoneSurf(x, z)`: the surface name.
pub fn zone_surf(x: f64, z: f64) -> &'static str {
    SURF_NAMES[zone().surf_id(x, z) as usize]
}

/// `shoreAt(x, z, range)`: the nearest coast: the site nearest the point, the signed distance to the coast, the
/// beach weight and the coast kind; None if the coast is farther than `range`.
#[derive(Clone, Copy, Debug)]
pub struct Shore {
    pub island: &'static Site,
    pub s: f64,
    pub beach: f64,
    pub kind: &'static str,
}

fn nearest_site(x: f64, z: f64) -> &'static Site {
    let mut best = &ISLANDS[0];
    let mut bd = f64::INFINITY;
    for i in ISLANDS.iter() {
        let d = hypot2(x - i.x, z - i.z) - i.r;
        if d < bd {
            bd = d;
            best = i;
        }
    }
    best
}

pub fn shore_at(x: f64, z: f64, range: f64) -> Option<Shore> {
    let p = zone().plan_at(x, z);
    let i = nearest_site(x, z);
    if p.s.abs() > range {
        return None;
    }
    let kind = if p.wb > 0.5 {
        "beach"
    } else if p.wc > 0.5 {
        "cliff"
    } else {
        "rocky"
    };
    Some(Shore { island: i, s: p.s, beach: p.wb, kind })
}

/// `islandInfo(I)`: geology, the basin height, the coast within 600 m (kind and signed distance).
#[derive(Clone, Copy, Debug)]
pub struct IslandInfo {
    pub name: &'static str,
    pub geology: &'static str,
    pub plateau: f64,
    pub coast: Option<(&'static str, f64)>,
}

pub fn island_info(i: &Site) -> IslandInfo {
    let near = shore_at(i.x, i.z, 600.0);
    IslandInfo { name: i.name, geology: geology_of(i), plateau: i.basin_h, coast: near.map(|n| (n.kind, n.s)) }
}

/// A sand beach (the shape of the landing hards, so the LCM-8 run-in code works on it).
#[derive(Clone, Debug)]
pub struct Beach {
    pub i: usize,
    pub name: String,
    pub main: bool,
    pub x: f64,
    pub z: f64,
    /// Inland direction.
    pub fx: f64,
    pub fz: f64,
    pub grade: f64,
    pub u0: f64,
    pub w: f64,
    /// How far the sand runs up (m).
    pub u1: f64,
    /// The clear water off it (m).
    pub run_in: f64,
    pub yaw: f64,
    pub bx0: f64,
    pub bx1: f64,
    pub bz0: f64,
    pub bz1: f64,
}

impl Beach {
    /// `B.at(u, lat)`.
    pub fn at(&self, u: f64, lat: f64) -> (f64, f64) {
        (self.x + self.fx * u - self.fz * lat, self.z + self.fz * u + self.fx * lat)
    }
    /// `B.y(u)`.
    pub fn y(&self, u: f64) -> f64 {
        let (px, pz) = self.at(u, 0.0);
        zone().height(px, pz)
    }
}

/// `beaches()`: up to two sand beaches within 700 m of each site (computed once).
pub fn beaches() -> &'static [Beach] {
    static B: OnceLock<Vec<Beach>> = OnceLock::new();
    B.get_or_init(|| {
        let zn = zone();
        let mut all = Vec::new();
        for site in ISLANDS.iter() {
            let mut found: Vec<Beach> = Vec::new();
            for k in 0..48 {
                let a = k as f64 / 48.0 * std::f64::consts::PI * 2.0;
                let cx = cos(a);
                let sz = sin(a);
                let mut w0 = -1.0;
                let mut d = 20.0;
                while d < site.r + 700.0 {
                    if zn.height(site.x + cx * d, site.z + sz * d) < 0.0 {
                        w0 = d;
                        break;
                    }
                    d += 4.0;
                }
                if w0 < 0.0 {
                    continue;
                }
                let x = site.x + cx * w0;
                let z = site.z + sz * w0;
                let p = zn.plan_at(x, z);
                if p.wb < 0.6 || found.iter().any(|b| hypot2(b.x - x, b.z - z) < 150.0) {
                    continue;
                }
                let name = format!(
                    "{} BEACH{}",
                    site.name,
                    if found.is_empty() { String::new() } else { format!(" {}", found.len() + 1) }
                );
                let mut b = Beach {
                    i: site.id,
                    name,
                    main: found.is_empty(),
                    x,
                    z,
                    fx: -cx,
                    fz: -sz,
                    grade: 0.066,
                    u0: -36.0,
                    w: 30.0,
                    u1: 0.0,
                    run_in: 0.0,
                    yaw: 0.0,
                    bx0: 0.0,
                    bx1: 0.0,
                    bz0: 0.0,
                    bz1: 0.0,
                };
                let mut u1 = 6.0;
                for u in 2..70 {
                    let u = u as f64;
                    let (px, pz) = b.at(u, 0.0);
                    let sid = zn.surf_id(px, pz);
                    if sid != 1 && sid != 2 {
                        break;
                    }
                    if b.y(u + 2.0) - b.y(u) > 1.2 {
                        break;
                    }
                    u1 = u;
                }
                b.u1 = u1;
                let mut run = 0.0;
                let mut d = 6.0;
                while d < 300.0 {
                    let (px, pz) = b.at(-d, 0.0);
                    if zn.height(px, pz) > -1.8 && d > 40.0 {
                        break;
                    }
                    run = d;
                    d += 6.0;
                }
                b.run_in = run;
                b.yaw = atan2(cx, sz);
                let (ax, az) = b.at(u1, 0.0);
                b.bx0 = min(x, ax) - b.w;
                b.bx1 = max(x, ax) + b.w;
                b.bz0 = min(z, az) - b.w;
                b.bz1 = max(z, az) + b.w;
                found.push(b);
                if found.len() >= 2 {
                    break;
                }
            }
            all.extend(found);
        }
        all
    })
}

/// `beachesOf(I)`.
pub fn beaches_of(i: &Site) -> Vec<&'static Beach> {
    beaches().iter().filter(|b| b.i == i.id).collect()
}
