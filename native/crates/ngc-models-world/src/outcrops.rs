//! `game/js/renderkit/outcrops.js`: rock outcrops and boulders as real geometry, in a camera-centred ring of 16 m cells.
//!
//! - **Geometry** ([`rock_geometry`]): 4 shapes (seeds 0.17, 0.46, 0.75, 1.04), each an icosphere pushed out by 3D value
//!   noise, flattened underneath and cut on the top, at two levels (`IcosahedronGeometry(1, 3)`: 320 triangles near,
//!   `(1, 1)`: 80 far), welded ([`merge_verts`]) and given smooth normals: an index, `position` and `normal`, hash-equal to
//!   the JS (tests/outcrops.rs).
//! - **Placement** ([`Outcrops`]): up to 3 candidates a cell, each asking the host's `sample(x, z)` (the ground height,
//!   the slope and its normal, how rocky the ground is, the rock layer and a tint); a rock needs rocky or steep ground
//!   (boulders on grass are rare). Instances: `aP` (x, y, z, size), `aR` (yaw, tilt x, tilt z, seed), `aC` (tint r g b,
//!   the terrain layer 6 stratified / 7 granite), in 8 sets (shape x near / far): near within lod + 15 m + 2 sizes, far
//!   past lod - 15 m - 2 sizes (the screen door cross-fades them; the ring's edge fades out by the same door).
//! - **The material** ([`rock_material`]): a Lambert with the terrain's rock layers triplanar in world space; its
//!   formulas are in [`crate::natureshader`].

use crate::natureplace::InstSet;
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_geo::primitives::icosahedron_geometry;
use ngc_geo::{BufferAttribute, BufferGeometry, Material, MaterialKind, Side};
use std::collections::HashMap;

#[inline]
fn fract(x: f64) -> f64 {
    x - x.floor()
}

/// The ring's cell size (m).
pub const CELL: f64 = 16.0;
/// The number of rock shapes.
pub const V: usize = 4;

/// One row of `OUTCROP_TIERS`: ring radius (m), LOD switch distance (m), density factor (a rock is kept when its `keep`
/// draw is at most `k`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutcropTier {
    pub name: &'static str,
    pub r: f64,
    pub lod: f64,
    pub k: f64,
}

/// `OUTCROP_TIERS` (XR uses low).
pub const OUTCROP_TIERS: [OutcropTier; 3] = [
    OutcropTier { name: "low", r: 170.0, lod: 50.0, k: 0.5 },
    OutcropTier { name: "med", r: 320.0, lod: 90.0, k: 0.8 },
    OutcropTier { name: "high", r: 460.0, lod: 130.0, k: 1.0 },
];

pub fn outcrop_tier(name: &str) -> Option<OutcropTier> {
    OUTCROP_TIERS.iter().find(|t| t.name == name).copied()
}

// ------------------------------------------------------------------------------------------------- geometry

/// `hash3(x, y, z)`.
#[inline]
pub fn hash3(x: f64, y: f64, z: f64) -> f64 {
    let s = m::sin(x * 127.1 + y * 311.7 + z * 74.7) * 43758.5453;
    s - s.floor()
}

/// `vnoise(x, y, z)`: trilinear value noise with a smoothstep fade.
pub fn vnoise(x: f64, y: f64, z: f64) -> f64 {
    let i = x.floor();
    let j = y.floor();
    let k = z.floor();
    let mut fx = x - i;
    let mut fy = y - j;
    let mut fz = z - k;
    fx = fx * fx * (3.0 - 2.0 * fx);
    fy = fy * fy * (3.0 - 2.0 * fy);
    fz = fz * fz * (3.0 - 2.0 * fz);
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let h = |a: f64, b: f64, c: f64| hash3(i + a, j + b, k + c);
    l(
        l(l(h(0.0, 0.0, 0.0), h(1.0, 0.0, 0.0), fx), l(h(0.0, 1.0, 0.0), h(1.0, 1.0, 0.0), fx), fy),
        l(l(h(0.0, 0.0, 1.0), h(1.0, 0.0, 1.0), fx), l(h(0.0, 1.0, 1.0), h(1.0, 1.0, 1.0), fx), fy),
        fz,
    )
}

/// `rockGeometry(seed, detail)`: an icosphere pushed out by noise (broad lumps + a sharper octave), flattened on top
/// (bedding) and underneath, welded, smooth normals.
pub fn rock_geometry(seed: f64, detail: u32) -> BufferGeometry {
    let mut g = icosahedron_geometry(1.0, detail);
    let o = seed * 13.7;
    let sx = 1.05 + fract(seed * 3.3) * 0.45;
    let sy = 0.62 + fract(seed * 5.1) * 0.3;
    let sz = 0.9 + fract(seed * 7.9) * 0.35;
    {
        let p = g.attribute_mut("position").expect("position");
        for i in 0..p.count() {
            let mut x = p.get_x(i);
            let mut y = p.get_y(i);
            let mut z = p.get_z(i);
            let n = vnoise(x * 1.3 + o, y * 1.3, z * 1.3) * 0.55
                + vnoise(x * 2.9, y * 2.9 + o, z * 2.9) * 0.3
                + (vnoise(x * 6.1 + o, y * 6.1, z * 6.1) - 0.5).abs() * 0.12;
            let r = 0.8 + n * 0.42;
            x *= r * sx;
            y *= r * sy;
            z *= r * sz;
            if y > 0.4 * sy {
                y = 0.4 * sy + (y - 0.4 * sy) * 0.7;
            }
            if y < -0.1 {
                y *= 0.6;
            }
            p.set_xyz(i, x, y, z);
        }
    }
    g.delete_attribute("uv");
    g.delete_attribute("normal");
    let mut mm = merge_verts(&g);
    mm.compute_vertex_normals();
    mm
}

/// `mergeVerts(g)`: weld the non-indexed icosphere by its positions rounded to 1e-4 (`Math.round(v * 1e4)` keys), so
/// the normals come out smooth.
pub fn merge_verts(g: &BufferGeometry) -> BufferGeometry {
    let p = g.position();
    let mut map: HashMap<String, u32> = HashMap::new();
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::with_capacity(p.count());
    for i in 0..p.count() {
        let (x, y, z) = (p.get_x(i), p.get_y(i), p.get_z(i));
        let k = format!(
            "{},{},{}",
            js_num_str(m::round(x * 1e4)),
            js_num_str(m::round(y * 1e4)),
            js_num_str(m::round(z * 1e4))
        );
        let v = match map.get(&k) {
            Some(v) => *v,
            None => {
                let v = (pos.len() / 3) as u32;
                map.insert(k, v);
                pos.extend_from_slice(&[x, y, z]);
                v
            }
        };
        idx.push(v);
    }
    let mut out = BufferGeometry::new();
    out.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    out.set_index(idx);
    out
}

/// The 4 shapes x 2 levels in the JS's order (`geos[v].near`, `geos[v].far`): seed 0.17 + v * 0.29, detail 3 / 1.
pub fn outcrop_geos() -> Vec<[BufferGeometry; 2]> {
    (0..V)
        .map(|i| {
            let s = 0.17 + i as f64 * 0.29;
            [rock_geometry(s, 3), rock_geometry(s, 1)]
        })
        .collect()
}

/// `rockMaterial({ ter, fog, uTime, lodU, near })`: a MeshLambertMaterial (white), the program cache key
/// `rkoutcrop-<n|f>[F]` first in `patches`, then the patches by name: `outcropVertex` (the instance transform),
/// `outcropDoor:<near|far>` (the LOD and ring-edge screen door), `outcropTriplanar` (the terrain's rock layer, tint, moss
/// on the tops, darker underneath), `outcropNormal` (the layers' normal maps), `fogOfWar` with the fog. Uniforms: the
/// terrain's `uTA` / `uTN` (layer arrays: albedo + ao, normal) and `uTerK` (per-layer colour factors) from
/// renderkit/terrainmat.js, `uOcLod` = (lod, 15, R, 0).
pub fn rock_material(near: bool, fog: bool) -> Material {
    let key = format!("rkoutcrop-{}{}", if near { "n" } else { "f" }, if fog { "F" } else { "" });
    let mut patches = vec![key, "outcropVertex".into(), format!("outcropDoor:{}", if near { "near" } else { "far" })];
    patches.push("outcropTriplanar".into());
    patches.push("outcropNormal".into());
    if fog {
        patches.push("fogOfWar".into());
    }
    Material { kind: MaterialKind::Lambert, side: Side::Front, patches, ..Material::default() }
}

/// The depth material's program key (a MeshDepthMaterial, RGBA packing, front side, the instance transform).
pub const DEPTH_KEY: &str = "rkoutcrop-depth";

// ------------------------------------------------------------------------------------------------- placement

/// The host's answer at (x, z) (`sample(x, z)`; None: no rock here): ground height, slope (1 - n.y), the ground normal's
/// x and z, rockiness 0..1, the terrain layer (6 stratified, 7 granite), a tint (display multiplier).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OcSample {
    pub y: f64,
    pub sl: f64,
    pub nx: f64,
    pub nz: f64,
    pub rock: f64,
    pub layer: f64,
    pub tint: [f64; 3],
}

/// One rock a cell holds (the JS keeps these as doubles; the sets round them to Float32).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub s: f64,
    pub yaw: f64,
    pub tx: f64,
    pub tz: f64,
    pub seed: f64,
    pub v: usize,
    pub c: [f64; 3],
    pub l: f64,
    pub keep: f64,
}

/// `gen(ci, cj)`: up to 3 rocks in a cell.
pub fn gen_cell(ci: f64, cj: f64, sample: &mut dyn FnMut(f64, f64) -> Option<OcSample>) -> Vec<Rock> {
    let h = |a: f64, b: f64| fract(m::sin((ci * 127.1 + cj * 311.7) + a * 74.7 + b * 13.13) * 43758.5453);
    let mut out = Vec::new();
    for k in 0..3 {
        let kf = k as f64;
        let x = (ci + h(kf, 1.0)) * CELL;
        let z = (cj + h(kf, 2.0)) * CELL;
        let u = h(kf, 3.0);
        let w = h(kf, 4.0);
        let Some(q) = sample(x, z) else { continue };
        let p = q.rock * 0.55 + (if q.sl > 0.3 { 0.25 } else { 0.0 }) + 0.03;
        if u > p {
            continue;
        }
        let big = q.rock > 0.4 || q.sl > 0.35;
        let s = if big { 1.4 + w * w * 4.2 } else { 0.5 + w * w * 1.4 };
        let sink = s * (if big { 0.35 + 0.2 * h(kf, 5.0) } else { 0.25 }) + q.sl * s * 0.6;
        out.push(Rock {
            x,
            y: q.y - sink,
            z,
            s,
            yaw: h(kf, 6.0) * 6.283,
            tx: (h(kf, 7.0) - 0.5) * 0.3 + q.nx * 0.6,
            tz: (h(kf, 8.0) - 0.5) * 0.3 + q.nz * 0.6,
            seed: h(kf, 9.0),
            v: ((h(kf, 10.0) * V as f64).floor() as usize) % V,
            c: q.tint,
            l: q.layer,
            keep: h(kf, 11.0),
        });
    }
    out
}

/// `stats` (the clock fields left out).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutcropStats {
    pub cells: usize,
    pub rocks: usize,
    pub near: usize,
    pub tris: usize,
}

struct CellRocks {
    rocks: Vec<Rock>,
    used: bool,
}

/// `createOutcrops(...)`'s state: the tier, `uOcLod`, the 8 sets (shape v near at 2v, far at 2v + 1; aC is 4 wide:
/// tint and layer), the cells and the ring bookkeeping.
pub struct Outcrops {
    pub tier: OutcropTier,
    /// `uOcLod` = (lod, 15, R, 0).
    pub u_oc_lod: [f64; 4],
    pub sets: [InstSet; 8],
    /// Triangles per instance of each set (320 near, 80 far).
    pub tris: [usize; 8],
    cells: HashMap<i64, CellRocks>,
    ring: HashMap<i64, Vec<(i64, i64)>>,
    last_i: f64,
    last_j: f64,
    last_y: f64,
    dirty: bool,
    pub stats: OutcropStats,
}

impl Outcrops {
    /// `createOutcrops({ tierName })` (an unknown name: high).
    pub fn new(tier_name: &str) -> Outcrops {
        let t = outcrop_tier(tier_name).unwrap_or(OUTCROP_TIERS[2]);
        let geos = outcrop_geos();
        let mut tris = [0; 8];
        for v in 0..V {
            for l in 0..2 {
                tris[v * 2 + l] = geos[v][l].index.as_ref().unwrap().count() / 3;
            }
        }
        Outcrops {
            tier: t,
            u_oc_lod: [t.lod, 15.0, t.r, 0.0],
            sets: Default::default(),
            tris,
            cells: HashMap::new(),
            ring: HashMap::new(),
            last_i: 1e9,
            last_j: 1e9,
            last_y: 1e9,
            dirty: true,
            stats: OutcropStats::default(),
        }
    }

    /// `setTier(name)` (an unknown name changes nothing).
    pub fn set_tier(&mut self, name: &str) {
        if let Some(t) = outcrop_tier(name) {
            self.tier = t;
            self.u_oc_lod = [t.lod, 15.0, t.r, 0.0];
            self.dirty = true;
        }
    }

    /// `reset()`.
    pub fn reset(&mut self) {
        self.cells.clear();
        self.dirty = true;
    }

    /// `update(camPos, groundY)`: every cell in reach generated in this call.
    pub fn update(&mut self, cam: [f64; 3], ground_y: f64, sample: &mut dyn FnMut(f64, f64) -> Option<OcSample>) {
        self.update_limited(cam, ground_y, sample, None);
    }

    /// `update(camPos, groundY)` generating at most `max_gen` new cells (the JS: until 5 ms of generation); true when
    /// the sets were refilled.
    pub fn update_limited(
        &mut self,
        cam: [f64; 3],
        ground_y: f64,
        sample: &mut dyn FnMut(f64, f64) -> Option<OcSample>,
        max_gen: Option<usize>,
    ) -> bool {
        let ci = (cam[0] / CELL).floor();
        let cj = (cam[2] / CELL).floor();
        let yq = m::round(cam[1] / 8.0);
        if !self.dirty && ci == self.last_i && cj == self.last_j && yq == self.last_y {
            return false;
        }
        let t = self.tier;
        let above = m::max(0.0, cam[1] - ground_y);
        let rr = t.r;
        let reach = if above < rr { (rr * rr - above * above).sqrt() } else { 0.0 };
        let n = (reach / CELL).ceil() + 1.0;
        let ni = n as i64;
        for s in &mut self.sets {
            s.begin();
        }
        let mut complete = true;
        let mut gens = 0usize;
        let order = self.ring.entry(ni).or_insert_with(|| {
            let w = 2 * ni + 1;
            let mut o: Vec<(i64, i64)> = (0..w * w).map(|k| (k % w - ni, k.div_euclid(w) - ni)).collect();
            o.sort_by_key(|a| a.0 * a.0 + a.1 * a.1);
            o
        });
        if reach > 0.0 {
            for &(di, dj) in order.iter() {
                let i = ci as i64 + di;
                let j = cj as i64 + dj;
                let cx = (i as f64 + 0.5) * CELL - cam[0];
                let cz = (j as f64 + 0.5) * CELL - cam[2];
                // (`(reach + CELL) ** 2`: V8's pow returns x * x for an exponent of 2)
                if cx * cx + cz * cz > (reach + CELL) * (reach + CELL) {
                    continue;
                }
                let key = i * 65536 + j;
                let c = match self.cells.entry(key) {
                    std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::hash_map::Entry::Vacant(e) => {
                        if max_gen.is_some_and(|b| gens >= b) {
                            complete = false;
                            continue;
                        }
                        gens += 1;
                        e.insert(CellRocks { rocks: gen_cell(i as f64, j as f64, sample), used: false })
                    }
                };
                c.used = true;
                for r in &c.rocks {
                    if r.keep > t.k {
                        continue;
                    }
                    let d = m::hypot3(r.x - cam[0], r.y - cam[1], r.z - cam[2]);
                    if d < t.lod + 15.0 + r.s * 2.0 {
                        push(&mut self.sets[r.v * 2], r);
                    }
                    if d > t.lod - 15.0 - r.s * 2.0 {
                        push(&mut self.sets[r.v * 2 + 1], r);
                    }
                }
            }
        }
        for s in &mut self.sets {
            s.end();
        }
        let w = (2 * ni + 2) as usize;
        if self.cells.len() > 4 * w * w + 64 {
            self.cells.retain(|_, c| c.used);
        }
        for c in self.cells.values_mut() {
            c.used = false;
        }
        self.last_i = ci;
        self.last_j = cj;
        self.last_y = yq;
        self.dirty = !complete;
        self.stats.cells = self.cells.len();
        self.stats.rocks = (0..V).map(|v| self.sets[v * 2 + 1].n).sum();
        self.stats.near = (0..V).map(|v| self.sets[v * 2].n).sum();
        self.stats.tris = (0..8).map(|k| self.sets[k].n * self.tris[k]).sum();
        true
    }
}

/// `push(s, r)`: aP (x y z s), aR (yaw tx tz seed), aC (tint, layer), each rounded to Float32.
fn push(s: &mut InstSet, r: &Rock) {
    s.p.extend_from_slice(&[r.x as f32, r.y as f32, r.z as f32, r.s as f32]);
    s.r.extend_from_slice(&[r.yaw as f32, r.tx as f32, r.tz as f32, r.seed as f32]);
    s.c.extend_from_slice(&[r.c[0] as f32, r.c[1] as f32, r.c[2] as f32, r.l as f32]);
    s.n += 1;
}

/// The outcrops' scene objects (`createOutcrops`): the group `rk-terrain-outcrops` with 8 instanced meshes (shape 0
/// near, shape 0 far, shape 1 near...), one material per level (`rkShadow` 'both' near, 'receive' far; every mesh casts
/// through the depth material [`DEPTH_KEY`]). The instances are [`Outcrops::sets`], in the same order.
pub fn outcrops_model(fog: bool) -> (ngc_geo::Model, [ngc_core::three::ObjId; 8]) {
    let mut md = ngc_geo::Model::new();
    md.graph[md.root].name = "rk-terrain-outcrops".into();
    let mut keys = Vec::new();
    for near in [true, false] {
        let mut mt = rock_material(near, fog);
        mt.key = format!("outcrop-{}", if near { "near" } else { "far" });
        mt.extra.push(("depth".into(), DEPTH_KEY.into()));
        mt.extra.push(("rkShadow".into(), if near { "both" } else { "receive" }.into()));
        keys.push(md.add_material(mt));
    }
    let mut ids = [md.root; 8];
    for (v, pair) in outcrop_geos().into_iter().enumerate() {
        for (l, g) in pair.into_iter().enumerate() {
            ids[v * 2 + l] = md.add_mesh(md.root, "", g, &keys[l]);
        }
    }
    (md, ids)
}
