//! Where the trees, scrub, clutter and outcrops stand: a port of `game/js/main.js`'s host code for RENDERKIT nature
//! (about lines 926-1062): the zone's trees (`TREES`), the nature block's species for them, the rule for open ground
//! (`open`, `openGround`), the zone's scrub (`buildShrubs`), the clutter's `sample` (`renderH` on the near grid, the
//! 4 m lattice cache, the zone's and the wild lands' surfaces, the rock colours per island) and the outcrops'
//! `sample`.
//!
//! main.js reads its own globals (`terrainH`, the landing hards, `PADS`, `BASES`, the war's structures, the world
//! solid); the port takes them as arguments: a [`NatureGround`] (the ground and what is built on it) and a
//! [`ZoneKeep`] (the pads and the cave bases, what main.js builds at load), and the war's structures per island
//! ([`Structs`]) where the JS reads `I.structs`. `ngc-world` knows nothing of the war: the program's host implements
//! [`NatureGround`] on `ngc_war::zone::SimZone` (terrainH, the hards) and [`crate::solid::Solid`].
//!
//! The results feed `ngc_models_world::natureplace` / `outcrops` (`Forest::add`, the clutter's and the outcrops'
//! `sample` callbacks): this crate cannot name their types, so it returns its own ([`ClutterSample`],
//! [`OutcropSample`]) with the same fields.

use ngc_core::jsmath::{cos, hypot2, hypot3, max, min, pow, round, sin};

use crate::coast::geology_of;
use crate::forest::{nature_hash, tree_kind};
use crate::noise::{fbm, noise};
use crate::sites::{BOUND, ISLANDS};

/// main.js `PAD_R`, `BASE_R`, `HOLE_R`, `STRIP_X`, `STRIP_Z`.
pub const PAD_R: f64 = 8.5;
pub const BASE_R: f64 = 18.0;
pub const HOLE_R: f64 = 9.0;
pub const STRIP_X: f64 = 76.0;
pub const STRIP_Z: f64 = 9.0;

/// What main.js's host code asks of the ground and of what stands on it.
pub trait NatureGround {
    /// main.js `terrainH(x, z)`: islandH with the cave bases' aprons, the pads, the ground over the caves and the
    /// landing hards (`ngc_war::zone::SimZone::terrain_h` on the exact ground).
    fn terrain_h(&mut self, x: f64, z: f64) -> f64;
    /// world/net.js `clearedAt(x, z)` (`Net::cleared_at`).
    fn cleared_at(&mut self, x: f64, z: f64) -> bool;
    /// world/net.js `clearingAt(x, z)` is not null (`Net::clearing_at(..).is_some()`).
    fn clearing_at(&mut self, x: f64, z: f64) -> bool;
    /// landinghard.js `onHard(HARDS, x, z, m)` is not undefined (`ngc_war::landinghard::on_hard(..).is_some()`).
    fn on_hard(&mut self, x: f64, z: f64, m: f64) -> bool;
    /// main.js `worldSolid.near(x, z, r)` (`Solid::near` with islandH, the world solid main.js builds).
    fn solid_near(&mut self, x: f64, z: f64, r: f64) -> Vec<crate::solid::SPart>;
}

/// An island's pad as main.js's host reads it (`PADS[i]`: x, z, r and whether its island has a cave).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeepPad {
    pub x: f64,
    pub z: f64,
    /// `p.r` (PAD_R).
    pub r: f64,
    /// `p.isl.cave`.
    pub cave: bool,
}

/// A cave base as main.js's host reads it (`BASES[i]`: x, z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeepBase {
    pub x: f64,
    pub z: f64,
}

/// The pads (one per island, in `ISLANDS` order) and the cave bases (in `BASES` order: by tier), what main.js builds
/// at load. The program fills it from `SimZone::pads` / `bases` (the same values).
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneKeep {
    pub pads: Vec<KeepPad>,
    pub bases: Vec<KeepBase>,
}

/// main.js `smooth(a, b, x)` (the clamp spelt with `Math.min` / `Math.max`).
#[inline]
fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = min(max((x - a) / (b - a), 0.0), 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl ZoneKeep {
    /// main.js `stripW(x, z, b)`: 0 on the ground over base b's cave, rising to 1 by 14 m off it.
    #[inline]
    pub fn strip_w(x: f64, z: f64, b: &KeepBase) -> f64 {
        smooth(0.0, 14.0, hypot2(max((x - b.x).abs() - STRIP_X, 0.0), max((z - b.z).abs() - STRIP_Z, 0.0)))
    }

    /// main.js `inHole(x, z)` (`holeOf`): within HOLE_R of a cave base's shaft.
    #[inline]
    pub fn in_hole(&self, x: f64, z: f64) -> bool {
        self.bases.iter().any(|b| hypot2(x - b.x, z - b.z) < HOLE_R)
    }
}

/// main.js `siteIdx(x, z)`: the site whose region (x, z) is in (the nearest by distance past its radius; the first
/// on a tie).
pub fn site_idx(x: f64, z: f64) -> usize {
    let mut b = 0;
    let mut bd = f64::INFINITY;
    for (i, s) in ISLANDS.iter().enumerate() {
        let d = hypot2(x - s.x, z - s.z) - s.r;
        if d < bd {
            bd = d;
            b = i;
        }
    }
    b
}

/// main.js's linear congruential generator (`s = (s * 1664525 + 1013904223) >>> 0`, `/ 2^32`): the zone trees'
/// (seed 12345) and the scrub's (seed 777). `s * 1664525` stays below 2^53, so the JS's doubles are exact and the
/// integer arithmetic here is the same.
#[derive(Clone, Copy, Debug)]
pub struct Lcg(u32);

impl Lcg {
    pub fn new(seed: u32) -> Lcg {
        Lcg(seed)
    }
    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.0 = (self.0 as u64 * 1664525 + 1013904223) as u32;
        self.0 as f64 / 4294967296.0
    }
}

/// One zone tree (`TREES[i]`: `{ x, z, y, r, k }`; r is the collider radius 0.9 k, k the scale).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneTree {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub r: f64,
    pub k: f64,
}

/// main.js `ZONE_TREES = Math.round(3200 * 3 * (BOUND / 1280) ** 2 / 4)`: 9,600.
pub fn zone_tree_cap() -> f64 {
    round(3200.0 * 3.0 * pow(BOUND / 1280.0, 2.0) / 4.0)
}

/// main.js's tree block: the zone's trees, in order. Woods where the woodland field says so, copses and hedgerow
/// trees in the farmland, none on steep rock, above ~300 m, in the sea, in the villages and on the roads
/// (`clearedAt`), on the landing hards, the pads and the bases. Up to 600,000 tries; [`zone_tree_cap`] trees.
///
/// The ground is asked in the JS order (terrainH at the point, then x + 2, x - 2, z + 2, z - 2; then clearedAt and
/// the hards): the lived-in world is generated as it is asked.
pub fn zone_trees(g: &mut dyn NatureGround, keep: &ZoneKeep) -> Vec<ZoneTree> {
    let cap = zone_tree_cap();
    let mut r = Lcg::new(12345);
    let mut trees = Vec::new();
    let mut n = 0.0;
    let mut i = 0;
    while i < 600000 && n < cap {
        i += 1;
        let x = (r.next() * 2.0 - 1.0) * BOUND;
        let z = (r.next() * 2.0 - 1.0) * BOUND;
        let u = r.next();
        let wd = fbm(x / 900.0 + 5.5, z / 900.0 + 9.2, 3) + 0.3 * noise(x / 240.0 + 1.3, z / 240.0 - 4.1);
        if u > (if wd > 0.12 {
            0.85
        } else if wd > -0.02 {
            0.25
        } else {
            0.025
        }) {
            continue;
        }
        let h = g.terrain_h(x, z);
        if h < 2.5 || h > 300.0 - 40.0 * noise(x / 300.0, z / 300.0) {
            continue;
        }
        {
            let e = 2.0;
            let a = g.terrain_h(x + e, z) - g.terrain_h(x - e, z);
            let b = g.terrain_h(x, z + e) - g.terrain_h(x, z - e);
            let sy = 2.0 * e / hypot3(a, 2.0 * e, b);
            if sy < 0.8 {
                continue;
            }
        }
        if g.cleared_at(x, z)
            || g.on_hard(x, z, 6.0)
            || keep.pads.iter().any(|p| hypot2(x - p.x, z - p.z) < if p.cave { 16.0 } else { 34.0 })
            || keep.bases.iter().any(|b| hypot2(x - b.x, z - b.z) < 30.0 || ZoneKeep::strip_w(x, z, b) < 1.0)
        {
            continue;
        }
        let k = 0.7 + r.next() * 1.1;
        let _sy = k * (0.8 + r.next() * 0.6); // sc.set(k, k * (0.8 + r() * 0.6), k): the classic cone's height, drawn always
        n += 1.0;
        trees.push(ZoneTree { x, y: h, z, r: 0.9 * k, k });
    }
    trees
}

/// The nature block's species for the zone trees: `treeKind(x, z, y, natureHash(round(x * 10), round(z * 10)),
/// geologyOf(ISLANDS[siteIdx(x, z)]))`.
pub fn zone_tree_kinds(trees: &[ZoneTree]) -> Vec<u8> {
    trees
        .iter()
        .map(|t| {
            tree_kind(
                t.x,
                t.z,
                t.y,
                nature_hash(round(t.x * 10.0), round(t.z * 10.0)),
                Some(geology_of(&ISLANDS[site_idx(t.x, t.z)])),
            )
        })
        .collect()
}

/// What main.js hands `forest.add('zone', d, kinds, { far: true })`: `d` = x, y, z, k per tree as a Float32Array.
pub fn zone_tree_source(trees: &[ZoneTree]) -> (Vec<f32>, Vec<u8>) {
    let mut d = Vec::with_capacity(trees.len() * 4);
    for t in trees {
        d.extend([t.x as f32, t.y as f32, t.z as f32, t.k as f32]);
    }
    (d, zone_tree_kinds(trees))
}

// ------------------------------------------------------------------------------------------------ open ground

/// One war structure as main.js's host reads it (`I.structs[k]`: x, z, and `s.r`, None when undefined).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StructDisc {
    pub x: f64,
    pub z: f64,
    pub r: Option<f64>,
}

impl StructDisc {
    /// `(s.r || 4)`.
    #[inline]
    pub fn rad(&self) -> f64 {
        match self.r {
            Some(r) if r != 0.0 && !r.is_nan() => r,
            _ => 4.0,
        }
    }
}

/// The war's structures per island, in `ISLANDS` order (`I.structs`), as main.js reads them when it asks; None when
/// there is no war (`war` null: no structure keeps anything out).
pub type Structs<'a> = Option<&'a [Vec<StructDisc>]>;

/// `war && ISLANDS.some(I => I.structs && |x - I.x| < I.r + 80 && |z - I.z| < I.r + 80 && I.structs.some(s =>
/// Math.hypot(x - s.x, z - s.z) < (s.r || 4) + add + pad))`.
fn struct_hit(x: f64, z: f64, structs: Structs, add: f64, pad: f64) -> bool {
    let Some(st) = structs else { return false };
    ISLANDS.iter().zip(st).any(|(i, ss)| {
        (x - i.x).abs() < i.r + 80.0
            && (z - i.z).abs() < i.r + 80.0
            && ss.iter().any(|s| hypot2(x - s.x, z - s.z) < s.rad() + add + pad)
    })
}

/// main.js `inPart(x, z, p, m)`: (x, z) within m of a solid part (a circle, or a box turned by its yaw).
/// A part the JS holds as a circle (`r` set, no `hw` / `hl`) whose r is 0 would take the box branch on undefined
/// sizes there (NaN: false); the port answers false for it the same way.
pub fn in_part(x: f64, z: f64, p: &crate::solid::SPart, m: f64) -> bool {
    if let Some(r) = p.r {
        if r != 0.0 && !r.is_nan() {
            return hypot2(x - p.x, z - p.z) < r + m;
        }
        return false;
    }
    let yaw = if p.yaw.is_nan() { 0.0 } else { p.yaw };
    let c = cos(yaw);
    let s = sin(yaw);
    let dx = x - p.x;
    let dz = z - p.z;
    (c * dx - s * dz).abs() < p.hw + m && (s * dx + c * dz).abs() < p.hl + m
}

/// The clutter's surfaces (`CL` of renderkit/nature.js; `ngc_models_world::nature::cl`).
pub mod cl {
    pub const GRASS: i32 = 0;
    pub const SAND: i32 = 1;
    pub const ROCK: i32 = 2;
    pub const SHINGLE: i32 = 3;
    pub const MUD: i32 = 4;
    pub const DIRT: i32 = 5;
    pub const DUNE: i32 = 6;
}

/// main.js `SURF_CL[name]`: the zone surface's clutter class (-1: none; None: not in the table).
pub fn surf_cl(name: &str) -> Option<i32> {
    Some(match name {
        "grass" => cl::GRASS,
        "sand" => cl::SAND,
        "wetsand" => -1,
        "rock" => cl::ROCK,
        "mud" => cl::MUD,
        "dirt" => cl::DIRT,
        "shingle" => cl::SHINGLE,
        "marsh" => cl::MUD,
        _ => return None,
    })
}

/// The clutter host's answer (`sample(x, z)`: `{ y, s, rock }`), what `ngc_models_world::natureplace::Sample` holds:
/// the rendered ground height, the surface ([`cl`]) and the rock colour of the zone island's geology (linear).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClutterSample {
    pub y: f64,
    pub s: i32,
    pub rock: Option<[f64; 3]>,
}

/// The outcrops host's answer (`{ y, sl, nx, nz, rock, layer, tint }`), what `ngc_models_world::outcrops::OcSample`
/// holds: the ground height, slope (1 - n.y), the normal's x / z, the rock share, the terrain layer (6 cliff, 7
/// granite) and the tint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutcropSample {
    pub y: f64,
    pub sl: f64,
    pub nx: f64,
    pub nz: f64,
    pub rock: f64,
    pub layer: f64,
    pub tint: [f64; 3],
}

/// main.js `TG`: the near terrain grid's lattice (2.5 m).
pub const TG: f64 = 2.5;

/// renderkit/terrainmat.js `TER_LAYERS[TL.GRANITE].base` (the outcrops' tint is the geology's rock over it).
pub const GRANITE_BASE: [f64; 3] = [0.53, 0.52, 0.49];

fn geology_rock(i: &crate::sites::Site) -> [f64; 3] {
    let name = geology_of(i);
    crate::coast::GEOLOGY.iter().find(|g| g.name == name).expect("a geology").rock
}

/// main.js's nature host: the NAT block's rules (`open`, `openGround`, `buildShrubs`, the clutter's `sample` with its
/// 4 m lattice cache) and the OUTCROPS block's `sample`, over a [`NatureGround`].
///
/// State kept as the JS keeps it: `padKit` (built on first use in the JS; a pure function of the islands, built here at
/// construction), the 4 m lattice cache `lat4` of the clutter's wild heights (cleared when it passes 60,000 entries:
/// the values are terrainH's either way, so the clearing changes no answer, but it changes which heights are asked
/// again, and so the lived-in world's generation order), and `shrubs` (buildShrubs has run).
pub struct NatureHost {
    pub keep: ZoneKeep,
    /// `padKit()`: the ops shack and the windsock mast beside each pad, `[x, z, r]`.
    pub pad_kit: Vec<[f64; 3]>,
    /// The clutter's `rockC` (the geology's rock squared, x 1.15: linear), per island.
    pub clutter_rock: Vec<[f64; 3]>,
    /// The outcrops' `rockC` (the geology's rock over the granite layer's base) and `strata`, per island.
    pub oc_rock: Vec<[f64; 3]>,
    pub oc_strata: Vec<bool>,
    /// `NAT` exists (RENDERKIT nature on): the outcrops keep to `NAT.open(x, z, 2)` in the zone; else their own rule.
    pub nat: bool,
    lat4: std::collections::HashMap<i64, f64>,
    /// buildShrubs has run (`shrubs`).
    pub shrubs: bool,
}

impl NatureHost {
    /// The host for the zone's pads and bases (RENDERKIT nature on).
    pub fn new(keep: ZoneKeep) -> NatureHost {
        let pad_kit = ISLANDS
            .iter()
            .zip(&keep.pads)
            .flat_map(|(i, p)| {
                let r0 = if p.r != 0.0 && !p.r.is_nan() { p.r } else { 8.5 };
                let a = crate::net::struct_angle(i) + std::f64::consts::PI / 2.0;
                let c = cos(a);
                let s = sin(a);
                let w = |u: f64, v: f64| [p.x + u * c + v * s, p.z - u * s + v * c];
                let k0 = w(r0 + 9.0, 4.0);
                let k1 = w(r0 + 6.0, 0.0);
                [[k0[0], k0[1], 3.2], [k1[0], k1[1], 1.2]]
            })
            .collect();
        let clutter_rock = ISLANDS.iter().map(|i| geology_rock(i).map(|v| v * v * 1.15)).collect();
        let oc_rock = ISLANDS
            .iter()
            .map(|i| {
                let r = geology_rock(i);
                [r[0] / GRANITE_BASE[0], r[1] / GRANITE_BASE[1], r[2] / GRANITE_BASE[2]]
            })
            .collect();
        let oc_strata = ISLANDS.iter().map(|i| matches!(geology_of(i), "limestone" | "sandstone")).collect();
        NatureHost {
            keep,
            pad_kit,
            clutter_rock,
            oc_rock,
            oc_strata,
            nat: true,
            lat4: std::collections::HashMap::new(),
            shrubs: false,
        }
    }

    /// `open(x, z, pad)`: is (x, z) open ground where things may grow (trees, scrub, outcrops)? Not a road, village,
    /// field (`clearedAt`), hard (+4 m), pad, base or the ground over its cave, or a war structure (+3 m), each
    /// widened by `pad`.
    pub fn open(&self, g: &mut dyn NatureGround, x: f64, z: f64, pad: f64, structs: Structs) -> bool {
        !(g.cleared_at(x, z)
            || g.on_hard(x, z, 4.0 + pad)
            || self.keep.pads.iter().any(|p| hypot2(x - p.x, z - p.z) < (if p.cave { 22.0 } else { 40.0 }) + pad)
            || self
                .keep
                .bases
                .iter()
                .any(|b| hypot2(x - b.x, z - b.z) < BASE_R + 8.0 + pad || ZoneKeep::strip_w(x, z, b) < 1.0)
            || struct_hit(x, z, structs, 3.0, pad))
    }

    /// `openGround(x, z)`: where clutter may grow (finer than `open`: in towns and on pasture, off the roads' beds
    /// (`clearingAt`), the hards (+3 m), the pads, the pad dressing, the bases, the war's structures (+2 m) and every
    /// world/solid.js footprint (+0.5 m)).
    pub fn open_ground(&self, g: &mut dyn NatureGround, x: f64, z: f64, structs: Structs) -> bool {
        !(g.clearing_at(x, z)
            || g.on_hard(x, z, 3.0)
            || self.keep.pads.iter().any(|p| hypot2(x - p.x, z - p.z) < if p.cave { PAD_R + 4.5 } else { 27.0 })
            || self.pad_kit.iter().any(|k| hypot2(x - k[0], z - k[1]) < k[2])
            || self.keep.bases.iter().any(|b| hypot2(x - b.x, z - b.z) < BASE_R + 1.5)
            || struct_hit(x, z, structs, 2.0, 0.0)
            || g.solid_near(x, z, 1.0).iter().any(|p| in_part(x, z, p, 0.5)))
    }

    /// `buildShrubs()`: the zone's maquis, in clumps on the hills and between the trees (its own generator, seed
    /// 777; up to 360,000 tries, 6,000 bushes): what main.js hands `forest.add('zone-scrub', d, kinds)` (x, y, z,
    /// scale per bush as a Float32Array, every kind SCRUB). main.js builds it on the first frame the war exists, with
    /// the structures the war has placed by then.
    pub fn build_shrubs(&mut self, g: &mut dyn NatureGround, structs: Structs) -> (Vec<f32>, Vec<u8>) {
        self.shrubs = true;
        let mut r = Lcg::new(777);
        let mut d: Vec<f64> = Vec::new();
        let mut i = 0;
        while i < 360000 && d.len() < 6000 * 4 {
            i += 1;
            let x = (r.next() * 2.0 - 1.0) * BOUND;
            let z = (r.next() * 2.0 - 1.0) * BOUND;
            let u = r.next();
            let w = r.next();
            let stand = sin(x * 0.021 + sin(z * 0.017) * 2.3) * sin(z * 0.019 - x * 0.006 + 1.3);
            if u > 0.08 + 0.7 * max(0.0, stand - 0.15) {
                continue;
            }
            let h = g.terrain_h(x, z);
            if h < 3.0 || h > 280.0 {
                continue;
            }
            let a = g.terrain_h(x + 2.0, z) - h;
            let b = g.terrain_h(x, z + 2.0) - h;
            let sy = 2.0 / hypot3(2.0, a, b);
            if sy < 0.72 || !self.open(g, x, z, 2.0, structs) {
                continue;
            }
            d.extend([x, h, z, 0.8 + w * 1.3]);
        }
        let n = d.len() / 4;
        (d.into_iter().map(|v| v as f32).collect(), vec![crate::forest::SCRUB; n])
    }

    /// `h4(i, j)`: terrainH on the 4 m lattice, cached (cleared past 60,000 entries, as the JS).
    fn h4(&mut self, g: &mut dyn NatureGround, i: f64, j: f64) -> f64 {
        let k = (i * 131072.0 + j) as i64;
        if let Some(&v) = self.lat4.get(&k) {
            return v;
        }
        if self.lat4.len() > 60000 {
            self.lat4.clear();
        }
        let v = g.terrain_h(i * 4.0, j * 4.0);
        self.lat4.insert(k, v);
        v
    }

    /// The 4 m lattice cache's size (`lat4.size`).
    pub fn lat4_len(&self) -> usize {
        self.lat4.len()
    }

    /// `latH(x, z)`: the near grid's lattice height: terrainH inside the zone; outside it the world worker's 4 m map
    /// (bilinear terrainH on the 4 m lattice, cached).
    pub fn lat_h(&mut self, g: &mut dyn NatureGround, x: f64, z: f64) -> f64 {
        if max(x.abs(), z.abs()) < BOUND {
            return g.terrain_h(x, z);
        }
        let gx = x / 4.0;
        let gz = z / 4.0;
        let i = gx.floor();
        let j = gz.floor();
        let fx = gx - i;
        let fz = gz - j;
        let a = self.h4(g, i, j);
        let b = self.h4(g, i + 1.0, j);
        let c = self.h4(g, i, j + 1.0);
        let d = self.h4(g, i + 1.0, j + 1.0);
        (a * (1.0 - fx) + b * fx) * (1.0 - fz) + (c * (1.0 - fx) + d * fx) * fz
    }

    /// `renderH(x, z)`: the RENDERED ground height: the near grid's triangles over its 2.5 m lattice.
    pub fn render_h(&mut self, g: &mut dyn NatureGround, x: f64, z: f64) -> f64 {
        let gx = x / TG;
        let gz = z / TG;
        let i = gx.floor();
        let j = gz.floor();
        let fx = gx - i;
        let fz = gz - j;
        let xx = i * TG;
        let zz = j * TG;
        let h00 = self.lat_h(g, xx, zz);
        let h10 = self.lat_h(g, xx + TG, zz);
        let h01 = self.lat_h(g, xx, zz + TG);
        let h11 = self.lat_h(g, xx + TG, zz + TG);
        if fx + fz <= 1.0 {
            h00 + (h10 - h00) * fx + (h01 - h00) * fz
        } else {
            h11 + (h01 - h11) * (1.0 - fx) + (h10 - h11) * (1.0 - fz)
        }
    }

    /// The clutter's `sample(x, z)`: what the ground is at (x, z) and its rendered height, or None where nothing
    /// grows (the sea's edge, a shaft, the air base's pavement, wet sand, high bare rock, not [`Self::open_ground`]).
    pub fn clutter_sample(
        &mut self,
        g: &mut dyn NatureGround,
        x: f64,
        z: f64,
        structs: Structs,
    ) -> Option<ClutterSample> {
        let y = self.render_h(g, x, z);
        if y < 0.35 || self.keep.in_hole(x, z) {
            return None;
        }
        if crate::airbase::airbase().on_pavement(x, z, 2.0).is_some() {
            return None; // (ngc/look-airbases) no grass tufts on the runway
        }
        let zone = max(x.abs(), z.abs()) < BOUND;
        let mut s;
        if zone {
            s = surf_cl(crate::coast::zone_surf(x, z))?;
            if s < 0 {
                return None;
            }
            if s == cl::SAND && y > 1.6 {
                s = cl::DUNE;
            }
        } else {
            let a = self.lat_h(g, x + 2.0, z) - y;
            let b = self.lat_h(g, x, z + 2.0) - y;
            let sy = 2.0 / hypot3(2.0, a, b);
            s = if y < 2.5 {
                if y > 1.4 { cl::DUNE } else { cl::SAND }
            } else if sy < 0.78 || y > 300.0 {
                if y > 470.0 { -1 } else { cl::ROCK }
            } else {
                cl::GRASS
            };
            if s < 0 {
                return None;
            }
        }
        if !self.open_ground(g, x, z, structs) {
            return None;
        }
        let rock = if zone { Some(self.clutter_rock[site_idx(x, z)]) } else { None };
        Some(ClutterSample { y, s, rock })
    }

    /// The outcrops' `sample(x, z)` (main.js OUTCROPS): the ground, its slope and normal, the rock share, the
    /// terrain layer and the tint; None off the land, in a shaft, off open ground, on sand / wet sand / marsh / mud in
    /// the zone, below 3 m in the wild lands.
    pub fn outcrop_sample(
        &mut self,
        g: &mut dyn NatureGround,
        x: f64,
        z: f64,
        structs: Structs,
    ) -> Option<OutcropSample> {
        let y = g.terrain_h(x, z);
        if y < 0.4 || self.keep.in_hole(x, z) {
            return None;
        }
        let e = 2.0;
        let hx = g.terrain_h(x + e, z) - g.terrain_h(x - e, z);
        let hz = g.terrain_h(x, z + e) - g.terrain_h(x, z - e);
        let mut l = hypot3(hx, 2.0 * e, hz);
        if l == 0.0 || l.is_nan() {
            l = 1.0;
        }
        let nx = -hx / l;
        let nz = -hz / l;
        let sl = 1.0 - 2.0 * e / l;
        let zone = max(x.abs(), z.abs()) < BOUND;
        if zone {
            let out = if self.nat {
                !self.open(g, x, z, 2.0, structs)
            } else {
                g.cleared_at(x, z)
                    || self.keep.pads.iter().any(|p| hypot2(x - p.x, z - p.z) < 40.0)
                    || self.keep.bases.iter().any(|b| hypot2(x - b.x, z - b.z) < BASE_R + 10.0)
            };
            if out {
                return None;
            }
        } else if g.clearing_at(x, z) || g.cleared_at(x, z) {
            return None;
        }
        let m2 = rk_n2js(x * 0.047 + 3.1, z * 0.047 + 3.1);
        if zone {
            let s = crate::coast::zone_surf(x, z);
            let i = site_idx(x, z);
            if matches!(s, "sand" | "wetsand" | "marsh" | "mud") {
                return None;
            }
            let rock = if s == "rock" {
                1.0
            } else if s == "shingle" {
                0.5
            } else {
                sstep(0.3, 0.5, sl) * 0.8
            };
            let t = self.oc_rock[i];
            let f = 0.92 + 0.16 * m2;
            return Some(OutcropSample {
                y,
                sl,
                nx,
                nz,
                rock,
                layer: if self.oc_strata[i] { 6.0 } else { 7.0 },
                tint: [t[0] * f, t[1] * f, t[2] * f],
            });
        }
        if y < 3.0 {
            return None;
        }
        let rock = max(sstep(170.0, 300.0, y), sstep(0.2, 0.4, sl)) * (1.0 - sstep(470.0, 540.0, y) * 0.6);
        const A: [f64; 3] = [0.84, 0.78, 0.7];
        const B: [f64; 3] = [1.1, 1.08, 1.07];
        let wt = [0usize, 1, 2].map(|c| A[c] + (B[c] - A[c]) * m2);
        Some(OutcropSample {
            y,
            sl,
            nx,
            nz,
            rock,
            layer: if rk_n2js(x * 0.0011 + 2.0, z * 0.0011 + 2.0) > 0.5 { 6.0 } else { 7.0 },
            tint: wt,
        })
    }
}

// ------------------------------------------------------------------------------- renderkit/terrainmat.js (two)

/// renderkit/terrainmat.js `rkN2js(x, y)` (= the shader's `rkN2`): smooth value noise on the unit lattice, 0..1, for
/// CPU-side placement that must agree with the terrain shader. (`%` is the JS remainder: Rust's f64 `%`, fmod.)
pub fn rk_n2js(x: f64, y: f64) -> f64 {
    fn h(a: f64, b: f64) -> f64 {
        let mut q0 = (a * 0.1031) % 1.0;
        let mut q1 = (b * 0.1031) % 1.0;
        let mut q2 = (a * 0.1031) % 1.0;
        if q0 < 0.0 {
            q0 += 1.0;
        }
        if q1 < 0.0 {
            q1 += 1.0;
        }
        if q2 < 0.0 {
            q2 += 1.0;
        }
        let d = q0 * (q1 + 33.33) + q1 * (q2 + 33.33) + q2 * (q0 + 33.33);
        q0 += d;
        q1 += d;
        q2 += d;
        let v = ((q0 + q1) * q2) % 1.0;
        if v < 0.0 { v + 1.0 } else { v }
    }
    let i = x.floor();
    let j = y.floor();
    let mut fx = x - i;
    let mut fy = y - j;
    fx = fx * fx * (3.0 - 2.0 * fx);
    fy = fy * fy * (3.0 - 2.0 * fy);
    let a = h(i, j);
    let b = h(i + 1.0, j);
    let c = h(i, j + 1.0);
    let d = h(i + 1.0, j + 1.0);
    (a + (b - a) * fx) * (1.0 - fy) + (c + (d - c) * fx) * fy
}

/// renderkit/terrainmat.js `sstep(a, b, x)`: smoothstep with the clamp spelt `Math.max(0, Math.min(1, t))`.
#[inline]
pub fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = max(0.0, min(1.0, (x - a) / (b - a)));
    t * t * (3.0 - 2.0 * t)
}

// ------------------------------------------------------------------------------------- the wild chunks' sources

/// What a streamed chunk hands the forest (world/life.js's worker message, built by chunkgen.js `buildGeo` with
/// `{ nature: true }`), the parts that need no geometry: `forest` (the chunk's forestTile, `[x, y, z, s]` as a
/// Float32Array: `forest.add(key, forest, kinds)`), `kinds` (each tree's species: `treeKind(x, z, y,
/// natureHash(round(x * 10), round(z * 10)))`, no geology: the wild lands') and `scrub` (scrubTile:
/// `forest.add(key + 's', scrub, SCRUB...)`). The village and hedgerow trees (`vtrees` / `vkinds`: `forest.add(key +
/// 'v', ...)`) are drawn by the item recipes while the geometry is built: `ngc_models_world::chunkgen::build_geo`
/// (`ChunkGeo::vtrees` / `vkinds`), not here.
#[derive(Clone, Debug, PartialEq)]
pub struct ChunkNature {
    pub forest: Vec<f32>,
    pub kinds: Vec<u8>,
    pub scrub: Vec<f32>,
}

/// The species of a chunk's forest tile (`[x, y, z, s]` per tree, the tile's doubles), as buildGeo gives them.
pub fn chunk_kinds(forest: &[f64]) -> Vec<u8> {
    forest
        .as_chunks::<4>()
        .0
        .iter()
        .map(|t| tree_kind(t[0], t[2], t[1], nature_hash(round(t[0] * 10.0), round(t[2] * 10.0)), None))
        .collect()
}

/// [`ChunkNature`] of chunk (ci, cj) on the height function the world worker uses (islandH: `Net::island_h`):
/// `chunk_content` (it generates the cells, towns and farms that reach the chunk, as the JS does first), its forest
/// tile, the species, then the scrub tile.
pub fn chunk_nature(net: &mut crate::net::Net, ci: i64, cj: i64, hf: crate::forest::Height) -> ChunkNature {
    let content = crate::chunkgen::chunk_content(net, ci, cj, &mut *hf);
    let kinds = chunk_kinds(&content.forest);
    let scrub = crate::forest::scrub_tile(net, content.x0, content.z0, crate::chunkgen::CHUNK, hf);
    ChunkNature {
        forest: content.forest.iter().map(|&v| v as f32).collect(),
        kinds,
        scrub: scrub.iter().map(|&v| v as f32).collect(),
    }
}
