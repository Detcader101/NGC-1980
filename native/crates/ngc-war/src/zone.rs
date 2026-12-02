//! SIM MODE's ground: a port of `game/js/sim/zone.js` (main.js's `terrainH` built without the renderer).
//!
//! `islandH` (the world's ground with the lived-in world's beds, `ngc_world::Net::island_h`) with, folded in: the cave
//! bases' aprons and strips, the flat pads, and the armour landing hards (`landinghard.rs`). The war, every unit and
//! the renderer read this ground.
//!
//! State kept as the JS keeps it: the zone owns the lived-in world's [`Net`] (generated lazily as the ground is asked,
//! so the order of queries is part of a replay), the baked table once [`SimZone::use_grid`] is called, the sea lanes
//! (built on first ask, on whichever ground is in use), and `bad` (the first far-off query, reported once).
//!
//! The JS mutates `ISLANDS` (`I.base`, `I.pad`); here the zone holds them: `pads[i]` is island `i`'s pad, `base_of[i]`
//! the index in `bases` of island `i`'s cave base.

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, round, sin};
use ngc_core::jsutil::js_num_str;
use ngc_world::nav::{Nav, create_nav};
use ngc_world::net::Net;
use ngc_world::sites::{BOUND, ISLANDS, Site, fleet_start};

use crate::landinghard::{Hard, HardIsland, HardsGround, KeepOut, hards_h, plan_hards};

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
#[inline]
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
#[inline]
fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// main.js's PAD_R, BASE_R, STRIP_X, STRIP_Z.
pub const PAD_R: f64 = 8.5;
pub const BASE_R: f64 = 18.0;
pub const STRIP_X: f64 = 76.0;
pub const STRIP_Z: f64 = 9.0;

/// `GRID`: the baked table, 1 m over the zone and 260 m beyond it.
pub const GRID_RES: f64 = 1.0;
pub const GRID_EXT: f64 = BOUND + 260.0;
pub const GRID_N: usize = ((BOUND + 260.0) * 2.0 + 1.0) as usize;

/// A cave island's base (`I.base`): `{ kind: 'home' | 'enemy', name, tier, x, z, h }`.
#[derive(Clone, Debug)]
pub struct Base {
    /// `'home'` (owner 1 at the start) or `'enemy'`.
    pub kind: &'static str,
    pub name: &'static str,
    pub tier: u8,
    pub x: f64,
    pub z: f64,
    pub h: f64,
    /// The island's index in `ISLANDS`.
    pub isl: usize,
}

/// An island's pad (`I.pad`): `{ x, z, h, r0, r1, r }`.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub x: f64,
    pub z: f64,
    pub h: f64,
    pub r0: f64,
    pub r1: f64,
    pub r: f64,
    pub isl: usize,
}

/// `terrainH0`: islandH with the bases and pads, before the hards.
fn terrain_h0(net: &mut Net, bases: &[Base], pads: &[Pad], x: f64, z: f64) -> f64 {
    let mut h = net.island_h(x, z);
    for b in bases {
        h = lerp(b.h, h, smooth(BASE_R, 60.0, hypot2(x - b.x, z - b.z)));
    }
    for p in pads {
        let d = hypot2(x - p.x, z - p.z);
        if d < p.r1 {
            h = lerp(p.h, h, smooth(p.r0, p.r1, d));
        }
    }
    for b in bases {
        h = lerp(max(h, b.h), h, strip_w(x, z, b));
    }
    h
}

#[inline]
fn strip_w(x: f64, z: f64, b: &Base) -> f64 {
    smooth(0.0, 14.0, hypot2(max((x - b.x).abs() - STRIP_X, 0.0), max((z - b.z).abs() - STRIP_Z, 0.0)))
}

/// The exact ground on a lived-in world held apart from the zone's bases, pads and hards: `terrainH0` with the hards
/// (what [`SimZone::exact`] gives inside the map). For a caller that hands the zone's `net` to one of the world's
/// generators and must answer its ground questions through that same borrow (main.js passes `terrainH` to
/// `zoneItems`, the chunk geometry and the world solid).
pub fn exact_on(net: &mut Net, bases: &[Base], pads: &[Pad], hards: &[Hard], x: f64, z: f64) -> f64 {
    let h0 = terrain_h0(net, bases, pads, x, z);
    hards_h(hards, x, z, h0)
}

/// The ground `planHards` sees: terrainH0, `clearedAt`, and IRONHOLD's keep-out (the shipyard's shore).
struct PlanGround<'a> {
    net: &'a mut Net,
    bases: &'a [Base],
    pads: &'a [Pad],
}

impl HardsGround for PlanGround<'_> {
    fn h(&mut self, x: f64, z: f64) -> f64 {
        terrain_h0(self.net, self.bases, self.pads, x, z)
    }
    fn cleared(&mut self, x: f64, z: f64) -> Option<bool> {
        Some(self.net.cleared_at(x, z))
    }
    fn keep_out(&mut self, _isl: usize, i: &HardIsland) -> Vec<KeepOut> {
        if i.name != "IRONHOLD" {
            return Vec::new();
        }
        let a = atan2(-i.z, -i.x);
        let mut r = 20.0;
        while r < i.r + 60.0 {
            let x = i.x + cos(a) * r;
            let z = i.z + sin(a) * r;
            if self.h(x, z) < 2.5 {
                return vec![KeepOut { x, z, r: 40.0 }];
            }
            r += 2.0;
        }
        Vec::new()
    }
}

/// `createZone()`: the war's ground.
pub struct SimZone {
    pub bases: Vec<Base>,
    /// `base_of[i]`: island i's index in `bases` (cave islands only).
    pub base_of: Vec<Option<usize>>,
    /// One per island, in `ISLANDS` order.
    pub pads: Vec<Pad>,
    pub hards: Vec<Hard>,
    /// The lived-in world (`world/net.js` module state): generated as it is asked.
    pub net: Net,
    grid: Option<Vec<f32>>,
    /// `Z.bad`: the first query far off the map. (The JS names the callers from a stack trace; the port has no stack
    /// to read and always says "by ?", which is also what the JS says when no game module asked.)
    pub bad: Option<String>,
    nav: Option<Nav>,
    pub carrier_start: Option<[f64; 3]>,
    pub enemy_start: Option<[f64; 3]>,
}

impl SimZone {
    /// `createZone()` on a fresh lived-in world.
    pub fn new() -> SimZone {
        SimZone::with_net(Net::new())
    }

    /// `createZone()` on the given lived-in world (in the state the caller has left it in).
    pub fn with_net(mut net: Net) -> SimZone {
        let isl: &[Site] = &ISLANDS;
        // BASES: the cave islands by tier (a consistent comparator: stable), islandH asked in that order
        let mut caves: Vec<&Site> = isl.iter().filter(|i| i.cave()).collect();
        caves.sort_by_key(|i| i.tier.unwrap_or(0));
        let mut base_of = vec![None; isl.len()];
        let mut bases = Vec::new();
        for i in caves {
            base_of[i.id] = Some(bases.len());
            bases.push(Base {
                kind: if i.owner == 1 { "home" } else { "enemy" },
                name: i.name,
                tier: i.tier.unwrap_or(0),
                x: i.x,
                z: i.z,
                h: clamp(round(net.island_h(i.x, i.z)), 4.0, 16.0),
                isl: i.id,
            });
        }
        let pads: Vec<Pad> = isl
            .iter()
            .map(|i| {
                if i.cave() {
                    let bh = bases[base_of[i.id].unwrap()].h;
                    Pad { x: i.x, z: i.z + 30.0, h: bh, r0: 12.0, r1: 34.0, r: PAD_R, isl: i.id }
                } else {
                    Pad {
                        x: i.x,
                        z: i.z,
                        h: clamp(round(net.island_h(i.x, i.z)), 3.0, 140.0),
                        r0: 30.0,
                        r1: 52.0,
                        r: PAD_R,
                        isl: i.id,
                    }
                }
            })
            .collect();
        let his: Vec<HardIsland> =
            isl.iter().map(|i| HardIsland { name: i.name.to_string(), x: i.x, z: i.z, r: i.r }).collect();
        let pad_xz: Vec<[f64; 2]> = pads.iter().map(|p| [p.x, p.z]).collect();
        let hole_xz: Vec<[f64; 2]> = bases.iter().map(|b| [b.x, b.z]).collect();
        let hards = {
            let mut g = PlanGround { net: &mut net, bases: &bases, pads: &pads };
            plan_hards(&his, &mut g, &pad_xz, &hole_xz)
        };
        SimZone {
            bases,
            base_of,
            pads,
            hards,
            net,
            grid: None,
            bad: None,
            nav: None,
            carrier_start: None,
            enemy_start: None,
        }
    }

    /// `Z.terrainH0(x, z)`.
    pub fn terrain_h0(&mut self, x: f64, z: f64) -> f64 {
        terrain_h0(&mut self.net, &self.bases, &self.pads, x, z)
    }

    /// `Z.exact(x, z)`: the ground with the hards; -14 (and `bad` noted) far off the map or for NaN.
    pub fn exact(&mut self, x: f64, z: f64) -> f64 {
        if !(x.abs() < 3e4 && z.abs() < 3e4) {
            if self.bad.is_none() {
                self.bad = Some(format!(
                    "ground asked far off the map ({}, {}) by ?",
                    js_num_str(round(x)),
                    js_num_str(round(z))
                ));
            }
            return -14.0;
        }
        exact_on(&mut self.net, &self.bases, &self.pads, &self.hards, x, z)
    }

    /// `Z.terrainH(x, z)`: the baked table (bilinear) inside its extent once `use_grid` was called, else the exact ground.
    pub fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        let Some(grid) = &self.grid else { return self.exact(x, z) };
        let gx = (x + GRID_EXT) / GRID_RES;
        let gz = (z + GRID_EXT) / GRID_RES;
        let i = gx.floor();
        let j = gz.floor();
        // (NaN fails every comparison: it falls through to the table read in the JS, which reads undefined -> NaN)
        if i < 0.0 || j < 0.0 || i >= (GRID_N - 1) as f64 || j >= (GRID_N - 1) as f64 {
            return self.exact(x, z);
        }
        if i.is_nan() || j.is_nan() {
            return f64::NAN;
        }
        let fx = gx - i;
        let fz = gz - j;
        let k = j as usize * GRID_N + i as usize;
        let a = grid[k] as f64;
        let b = grid[k + 1] as f64;
        let c = grid[k + GRID_N] as f64;
        let d = grid[k + GRID_N + 1] as f64;
        a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
    }

    /// `Z.isWater(x, z)`.
    pub fn is_water(&mut self, x: f64, z: f64) -> bool {
        self.terrain_h(x, z) <= 0.0
    }

    /// `Z.bake()`: the table for `use_grid` (N x N, row-major in z), the exact ground at every metre.
    pub fn bake(&mut self) -> Vec<f32> {
        let mut t = vec![0f32; GRID_N * GRID_N];
        for j in 0..GRID_N {
            for i in 0..GRID_N {
                t[j * GRID_N + i] = self.exact(i as f64 * GRID_RES - GRID_EXT, j as f64 * GRID_RES - GRID_EXT) as f32;
            }
        }
        t
    }

    /// `Z.useGrid(table)`: the baked ground from now on (and the sea lanes are planned again on it).
    pub fn use_grid(&mut self, t: Vec<f32>) {
        assert_eq!(t.len(), GRID_N * GRID_N, "a zone table is GRID.N x GRID.N");
        self.grid = Some(t);
        self.nav = None;
    }

    /// The baked table in use, if any.
    pub fn grid(&self) -> Option<&[f32]> {
        self.grid.as_deref()
    }

    /// `Z.navReady`: the sea lanes on the ground in use (built on first ask) and the carriers' starting spots.
    pub fn nav_ready(&mut self) -> &Nav {
        if self.nav.is_none() {
            let nav = create_nav(&mut |x, z| self.terrain_h(x, z));
            let sea_spot = |s: [f64; 3]| {
                let (wx, wz) = nav.nearest_water(s[0], s[1]);
                [wx, wz, s[2]]
            };
            self.carrier_start = Some(sea_spot(fleet_start(1)));
            self.enemy_start = Some(sea_spot(fleet_start(2)));
            self.nav = Some(nav);
        }
        self.nav.as_ref().unwrap()
    }

    /// The sea lanes if they have been built.
    pub fn nav(&self) -> Option<&Nav> {
        self.nav.as_ref()
    }
}

impl Default for SimZone {
    fn default() -> Self {
        SimZone::new()
    }
}
