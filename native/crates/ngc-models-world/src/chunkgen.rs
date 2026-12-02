//! `game/js/world/chunkgen.js` `buildGeo` / `buildChunk`: everything people built in one 400 m chunk (or one piece of
//! the control zone) as merged flat-shaded geometry, one buffer per level of detail, plus the spots the ambient life
//! needs. What a chunk holds (`chunkContent`) is `ngc_world::chunkgen::chunk_content`; the zone's pieces are
//! `ngc_world::layout` `zone_items`, turned into a content by [`zone_content`] as life.js does.
//!
//! - `near` (sN): full detail (windows, doors, chimneys, garden clutter, walls), drawn within ~520 m;
//! - `far` (sF): boxes and roofs, the far road ribbons' bridges, field-less; drawn to the view distance;
//! - `gnear` / `gfar` (gN / gF): the ground overlays (road ribbons, markings, verges, fields, discs);
//! - `detail` (sD): street furniture, parked cars, garden and yard clutter, harbour gear, and with the architecture
//!   on the buildings' fine trim; drawn within ~240 m;
//! - `wires`: the power lines as line segment pairs; `dyn`: doors, chimneys, moorings, pastures, lights, masts and
//!   every building's vertex ranges (for the damage model);
//! - trees: with RenderKit nature (the game's default) the forest and scrub as instances `[x, y, z, scale]` with a
//!   species, the village / hedgerow trees too (`vtrees`), and far impostors in `far`; without it, cones.
//!
//! Module state kept: `NAT_TREES` (set per build: the village trees go to instances) is a field of the build here;
//! `ARCH.on` is arch.rs's per-thread flag, set by the build as `setArch` does. The ground function generates the
//! lived-in world lazily (`Net`), so every call to it is made in the JS order (visHeight's lattice cache included).

use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

use ngc_core::jsmath as m;
use ngc_core::three::Color;
use ngc_geo::worldkit::{Col, Geo, GeoBuild, col, mixc, shade};
use ngc_geo::{Array, BufferAttribute, BufferGeometry, Material, MaterialKind, Model};
use ngc_world::airbase::raw_h;
use ngc_world::chunkgen::{CHUNK, Content, bld_dims, bld_key, is_building, is_drivable_car};
use ngc_world::forest::{BROAD, FIR, PINE, nature_hash, scrub_tile, tree_kind};
use ngc_world::layout::{Item, P, ZonePiece, poles_of};
use ngc_world::net::{Net, Road, RoadType};

use crate::arch::{arch_on, set_arch};
use crate::gfx::{Lod, WorldMat, geo_from, ground_material, world_material};
use crate::{Rng, hex, models as md, num_or, or, str_of, townkit as tk, truthy};

type P3 = [f64; 3];

/// The ground function: islandH (or main.js's terrainH in the zone).
pub type Hf<'a> = &'a mut dyn FnMut(&mut Net, f64, f64) -> f64;

// ------------------------------------------------------------------------------------------- palette

fn lift_of(t: RoadType) -> f64 {
    match t {
        RoadType::Tarmac => 0.14,
        RoadType::Lane => 0.13,
        RoadType::Street => 0.12,
        RoadType::Dirt => 0.10,
    }
}

struct Pal {
    tarmac: Col,
    lane: Col,
    street: Col,
    dirt: Col,
    verge: Col,
    line: Col,
    grass: Col,
    crop: [(&'static str, Col, Col); 6],
    wallc: Col,
    hedge: Col,
    hedge2: Col,
    trunk: Col,
    leaf: [Col; 4],
    farl: Col,
}

static PAL: LazyLock<Pal> = LazyLock::new(|| {
    let c = |h: u32| col(h, 1.0);
    Pal {
        tarmac: c(0x4c4d50),
        lane: c(0x56575a),
        street: c(0x5e5c5a),
        dirt: c(0x8a7356),
        verge: c(0x6e6a52),
        line: c(0xe8e6dc),
        grass: c(0x4a7a34),
        crop: [
            ("wheat", c(0xc9ad5c), c(0xb89c4c)),
            ("barley", c(0xc2b878), c(0xb0a868)),
            ("pasture", c(0x5f9a44), c(0x548c3c)),
            ("plough", c(0x6e5038), c(0x5e4330)),
            ("hay", c(0xa9ab5c), c(0xc4b86c)),
            ("potato", c(0x3f6e34), c(0x5a4632)),
        ],
        wallc: c(0x8d887c),
        hedge: c(0x2e5626),
        hedge2: c(0x3a6a2e),
        trunk: c(0x5a4632),
        leaf: [c(0x4f8a36), c(0x5e9a40), c(0x467e30), c(0x6aa048)],
        farl: c(0x8c8a84),
    }
});

fn road_c(t: RoadType) -> Col {
    match t {
        RoadType::Tarmac => PAL.tarmac,
        RoadType::Lane => PAL.lane,
        RoadType::Street => PAL.street,
        RoadType::Dirt => PAL.dirt,
    }
}

#[inline]
fn c(h: u32) -> Col {
    col(h, 1.0)
}

// ------------------------------------------------------------------------------------------- the build state

/// `G`: the five Geos. With the architecture on, the detail Geo lives in `s_n.trim` (chunkgen's `G.sN.trim = G.sD`).
struct Gs {
    s_n: Geo,
    s_f: Geo,
    g_n: Geo,
    g_f: Geo,
    s_d: Option<Geo>,
}

impl Gs {
    fn sd(&mut self) -> &mut Geo {
        match self.s_d {
            Some(ref mut g) => g,
            None => self.s_n.trim.as_deref_mut().expect("the detail Geo"),
        }
    }
}

/// Which Geo an item draws its near part into (`gD`: the detail Geo for small things, else the near Geo).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    Near,
    Far,
    Detail,
}

impl Gs {
    fn get(&mut self, w: Which) -> &mut Geo {
        match w {
            Which::Near => &mut self.s_n,
            Which::Far => &mut self.s_f,
            Which::Detail => self.sd(),
        }
    }
}

/// `visHeight(hf, L)`: the terrain as the game draws it (hf on its heightmap lattice, bilinear), with the lattice
/// cache (keyed `i * 100003 + j`): the ground is sampled once per lattice point, in first-use order.
struct VisHeight {
    l: f64,
    cache: HashMap<i64, f64>,
}

impl VisHeight {
    fn at(&mut self, net: &mut Net, hf: &mut Hf, i: f64, j: f64) -> f64 {
        let k = (i * 100003.0 + j) as i64;
        if let Some(&h) = self.cache.get(&k) {
            return h;
        }
        let h = hf(net, i * self.l, j * self.l);
        self.cache.insert(k, h);
        h
    }
    fn get(&mut self, net: &mut Net, hf: &mut Hf, x: f64, z: f64) -> f64 {
        let (gx, gz) = (x / self.l, z / self.l);
        let (i, j) = (gx.floor(), gz.floor());
        let (fx, fz) = (gx - i, gz - j);
        let a = self.at(net, hf, i, j);
        let b = self.at(net, hf, i + 1.0, j);
        let cc = self.at(net, hf, i, j + 1.0);
        let d = self.at(net, hf, i + 1.0, j + 1.0);
        a + (b - a) * fx + (cc - a) * fz + (a - b - cc + d) * fx * fz
    }
}

/// A building's record in `dyn.bld`: its key, place, box and the vertex ranges of its near, far and detail geometry.
#[derive(Clone, Debug)]
pub struct BldRec {
    pub k: String,
    pub t: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub w: f64,
    pub d: f64,
    /// eaves + roof rise (`D.H + D.rh`)
    pub h: f64,
    pub dz: f64,
    /// vertex ranges [from, to) in near, far, detail
    pub n: [usize; 2],
    pub f: [usize; 2],
    pub dd: [usize; 2],
    /// the item it was built from (`it`: t, w, d, floors, wall, drop, h, seed: what the ruins need)
    pub item: Item,
}

/// `dyn`: the spots the ambient life and the damage model need.
#[derive(Clone, Debug, Default)]
pub struct Dyn {
    /// front doors: x, y, z, yaw (a church's is NaN: the JS reads its missing depth)
    pub doors: Vec<[f64; 4]>,
    /// chimney tops (smoke)
    pub chimneys: Vec<P3>,
    /// boat moorings: x, z, yaw
    pub moorings: Vec<P3>,
    /// pastures: x, z, yaw, w, d, seed
    pub pastures: Vec<[f64; 6]>,
    /// lighthouse lamps
    pub lights: Vec<P3>,
    /// radio masts: x, y, z, height
    pub masts: Vec<[f64; 4]>,
    pub bld: Vec<BldRec>,
}

/// buildGeo's options.
#[derive(Clone, Copy, Debug, Default)]
pub struct Opts {
    /// RenderKit nature: forest, scrub and village trees as instances, far impostors by species
    pub nature: bool,
    /// the village / hedgerow trees as instances only (the zone's build)
    pub nat_trees: bool,
    /// the near-range architecture (RenderKit surface on: the game's default)
    pub arch: bool,
    /// the terrain lattice the ground overlays follow (`opts.lat || 4`: 2.5 in the zone)
    pub lat: f64,
}

/// What buildGeo returns.
#[derive(Clone, Debug)]
pub struct ChunkGeo {
    pub near: GeoBuild,
    pub far: GeoBuild,
    pub gnear: GeoBuild,
    pub gfar: GeoBuild,
    pub detail: GeoBuild,
    /// the power wires: line segments, two points each (`Float32Array`)
    pub wires: Vec<f32>,
    pub dyn_: Dyn,
    /// the forest tile's tree count
    pub forest_trees: usize,
    /// with nature: the forest instances `[x, y, z, s]`, their species (FIR, PINE, BROAD), the scrub `[x, y, z, s]`
    pub forest: Option<Vec<f32>>,
    pub kinds: Option<Vec<u8>>,
    pub scrub: Option<Vec<f32>>,
    /// with nature / natTrees: the village and hedgerow trees `[x, y, z, s]` and their species
    pub vtrees: Option<Vec<f32>>,
    pub vkinds: Option<Vec<u8>>,
}

struct Build<'a> {
    net: &'a mut Net,
    hf: Hf<'a>,
    g: Gs,
    vh: VisHeight,
    dyn_: Dyn,
    /// `NAT_TREES`: x, y, z, s, kind per tree
    nat: Option<Vec<f64>>,
}

// ------------------------------------------------------------------------------------------- roads

fn road_ribbons(b: &mut Build, r: &Road, i0: usize, i1: usize) {
    let lift = lift_of(r.typ);
    let cc = road_c(r.typ);
    let hw = r.hw;
    let n = r.xs.len();
    let (xs, zs, ys) = (&r.xs, &r.zs, &r.ys);
    let nrm = |i: usize| -> [f64; 2] {
        let a = i.saturating_sub(1);
        let bb = (n - 1).min(i + 1);
        let dx = xs[bb] as f64 - xs[a] as f64;
        let dz = zs[bb] as f64 - zs[a] as f64;
        let l = or(m::hypot2(dx, dz), 1.0);
        [-dz / l, dx / l]
    };
    let edge = |i: usize, off: f64, dy: f64| -> P3 {
        let [nx, nz] = nrm(i);
        [xs[i] as f64 + nx * off, ys[i] as f64 + lift + dy, zs[i] as f64 + nz * off]
    };
    let top = i1.min(n - 1);
    let mut i = i0;
    while i < top {
        let br = r.br[i] != 0;
        let (l0, r0, l1, r1) = (edge(i, hw, 0.0), edge(i, -hw, 0.0), edge(i + 1, hw, 0.0), edge(i + 1, -hw, 0.0));
        b.g.g_n.up_w(r0, r1, l1, l0, cc);
        if i.is_multiple_of(3) || br {
            let j = (n - 1).min(i + 3);
            let k = if br { i + 1 } else { j };
            let (a, bb, ccc, d) = (edge(i, hw, 0.0), edge(i, -hw, 0.0), edge(k, -hw, 0.0), edge(k, hw, 0.0));
            b.g.g_f.up_w(bb, ccc, d, a, cc);
        }
        if r.typ == RoadType::Tarmac || r.typ == RoadType::Street {
            if r.typ == RoadType::Tarmac {
                for s in [1.0, -1.0] {
                    let a = edge(i, s * (hw - 0.25), 0.015);
                    let bb = edge(i + 1, s * (hw - 0.25), 0.015);
                    let a2 = edge(i, s * (hw - 0.37), 0.015);
                    let b2 = edge(i + 1, s * (hw - 0.37), 0.015);
                    b.g.g_n.up_w(a2, b2, bb, a, PAL.line);
                }
            }
            let s_mid = r.s[i] as f64;
            if r.typ == RoadType::Tarmac && ((s_mid / 4.0).floor() % 3.0 == 0.0) {
                let a = edge(i, 0.07, 0.015);
                let bb = edge(i + 1, 0.07, 0.015);
                let a2 = edge(i, -0.07, 0.015);
                let b2 = edge(i + 1, -0.07, 0.015);
                b.g.g_n.up_w(a2, b2, bb, a, PAL.line);
            }
        }
        if r.typ == RoadType::Dirt && !br {
            let a = edge(i, 0.35, 0.02);
            let bb = edge(i + 1, 0.35, 0.02);
            let a2 = edge(i, -0.35, 0.02);
            let b2 = edge(i + 1, -0.35, 0.02);
            b.g.g_n.up_w(a2, b2, bb, a, PAL.grass);
        }
        if !br {
            for s in [1.0, -1.0] {
                let a = edge(i, s * hw, 0.0);
                let bb = edge(i + 1, s * hw, 0.0);
                let a2 = edge(i, s * (hw + 0.9), -0.1);
                let b2 = edge(i + 1, s * (hw + 0.9), -0.1);
                b.g.g_n.up_w(a, bb, b2, a2, PAL.verge);
            }
        } else {
            let deck = c(0x8a8780);
            let dark = c(0x5a5852);
            for s in [1.0, -1.0] {
                let a = edge(i, s * (hw + 0.4), 0.0);
                let bb = edge(i + 1, s * (hw + 0.4), 0.0);
                let a1 = [a[0], a[1] + 1.0, a[2]];
                let b1 = [bb[0], bb[1] + 1.0, bb[2]];
                let a0 = [a[0], a[1] - 1.1, a[2]];
                let b0 = [bb[0], bb[1] - 1.1, bb[2]];
                let ai = edge(i, s * (hw + 0.05), 0.0);
                let bi = edge(i + 1, s * (hw + 0.05), 0.0);
                let ai1 = [ai[0], ai[1] + 1.0, ai[2]];
                let bi1 = [bi[0], bi[1] + 1.0, bi[2]];
                let [nx, nz] = nrm(i);
                let (ox, oz) = (nx * s, nz * s);
                b.g.s_n.face_w(a0, b0, b1, a1, deck, ox, 0.0, oz);
                b.g.s_n.face_w(bi, ai, ai1, bi1, deck, -ox, 0.0, -oz);
                b.g.s_n.up_w(ai1, a1, b1, bi1, shade(deck, 1.1));
                b.g.s_f.face_w(a0, b0, b1, a1, deck, ox, 0.0, oz);
            }
            let u0 = edge(i, hw + 0.4, -1.1);
            let u1 = edge(i + 1, hw + 0.4, -1.1);
            let v0 = edge(i, -hw - 0.4, -1.1);
            let v1 = edge(i + 1, -hw - 0.4, -1.1);
            b.g.s_n.face_w(u0, u1, v1, v0, dark, 0.0, -1.0, 0.0);
            if i % 3 == 1 {
                let [nx, nz] = nrm(i);
                let (x, z) = (xs[i] as f64, zs[i] as f64);
                let gy = m::min((b.hf)(b.net, x, z), raw_h(x, z));
                let top = ys[i] as f64 + lift - 1.1;
                if top - gy > 0.5 {
                    for g in [&mut b.g.s_n, &mut b.g.s_f] {
                        g.push(x, gy - 1.0, z, m::atan2(nx, nz), 0.0, 0.0, 1.0);
                        g.box_(0.0, 0.0, 0.0, hw * 1.6, top - gy + 1.0, 1.6, dark, 3, None);
                        g.pop();
                    }
                }
            }
        }
        i += 1;
    }
}

/// `disc(g, x, y, z, r, c, seg = 14)`: a flat paved disc (a fan).
fn disc(g: &mut Geo, x: f64, y: f64, z: f64, r: f64, cc: Col, seg: usize) {
    for k in 0..seg {
        let a0 = k as f64 / seg as f64 * 6.2832;
        let a1 = (k + 1) as f64 / seg as f64 * 6.2832;
        g.tri_w(
            [x, y, z],
            [x + m::cos(a1) * r, y, z + m::sin(a1) * r],
            [x + m::cos(a0) * r, y, z + m::sin(a0) * r],
            cc,
        );
    }
}

// ------------------------------------------------------------------------------------------- fields and trees

fn field(b: &mut Build, it: &Item) {
    let crop = str_of(it, "crop").unwrap_or("");
    let (_, ca, cb) = *PAL.crop.iter().find(|e| e.0 == crop).unwrap_or(&PAL.crop[2]);
    let mut r = Rng::new(it.num("seed"));
    let (yaw, ix, iz, iw, id) = (it.num("yaw"), it.x, it.z, it.num("w"), it.num("d"));
    let (cy, sy) = (m::cos(yaw), m::sin(yaw));
    let wf = |u: f64, v: f64| -> [f64; 2] { [ix + cy * u + sy * v, iz - sy * u + cy * v] };
    let pf = |b: &mut Build, u: f64, v: f64, lift: f64| -> P3 {
        let [x, z] = wf(u, v);
        [x, b.vh.get(b.net, &mut b.hf, x, z) + lift, z]
    };
    let nu = m::max(2.0, m::round(iw / 4.0));
    let nv = m::max(2.0, m::round(id / 4.0));
    let (du, dv) = (iw / nu, id / nv);
    let tint = mixc(ca, cb, r.f() * 0.5);
    let row = if crop == "plough" || crop == "potato" {
        2
    } else if crop == "hay" {
        3
    } else {
        0
    };
    let (nu_i, nv_i) = (nu as usize, nv as usize);
    let mut pts: Vec<P3> = Vec::with_capacity((nu_i + 1) * (nv_i + 1));
    for j in 0..=nv_i {
        for i in 0..=nu_i {
            let p = pf(b, -iw / 2.0 + i as f64 * du, -id / 2.0 + j as f64 * dv, 0.12);
            pts.push(p);
        }
    }
    for j in 0..nv_i {
        for i in 0..nu_i {
            let mut cc = tint;
            if row == 2 {
                cc = if j % 2 == 1 { ca } else { cb };
            } else if row == 3 {
                cc = if (i >> 1) % 2 == 1 { ca } else { cb };
            } else if crop == "pasture" {
                cc = mixc(ca, cb, ((i * 7 + j * 13) % 5) as f64 / 5.0 * 0.6);
            } else if crop == "wheat" || crop == "barley" {
                cc = if i % 6 == 3 { shade(ca, 0.86) } else { tint };
            }
            let k = j * (nu_i + 1) + i;
            b.g.g_n.up_w(pts[k], pts[k + nu_i + 1], pts[k + nu_i + 2], pts[k + 1], cc);
        }
    }
    let fu = m::max(1.0, m::round(iw / 24.0));
    let fv = m::max(1.0, m::round(id / 24.0));
    let mut j = 0.0;
    while j < fv {
        let mut i = 0.0;
        while i < fu {
            let u0 = -iw / 2.0 + i * iw / fu;
            let v0 = -id / 2.0 + j * id / fv;
            let p0 = pf(b, u0, v0, 0.3);
            let p1 = pf(b, u0, v0 + id / fv, 0.3);
            let p2 = pf(b, u0 + iw / fu, v0 + id / fv, 0.3);
            let p3 = pf(b, u0 + iw / fu, v0, 0.3);
            b.g.g_f.up_w(p0, p1, p2, p3, tint);
            i += 1.0;
        }
        j += 1.0;
    }
    // walls and hedges are solid (gN = sN)
    let gap = r.int(0.0, 3.0) as i64;
    let hedge = str_of(it, "wall") == Some("hedge");
    let sides: [[[f64; 2]; 2]; 4] = [
        [[-1.0, -1.0], [1.0, -1.0]],
        [[1.0, -1.0], [1.0, 1.0]],
        [[1.0, 1.0], [-1.0, 1.0]],
        [[-1.0, 1.0], [-1.0, -1.0]],
    ];
    for (k, [[ua, va], [ub, vb]]) in sides.into_iter().enumerate() {
        let len = m::hypot2((ub - ua) * iw / 2.0, (vb - va) * id / 2.0);
        let n = m::max(1.0, m::round(len / 6.0));
        let mut s = 0.0;
        while s < n {
            if k as i64 == gap && s == (n / 2.0).floor() {
                s += 1.0;
                continue;
            }
            let (t0, t1) = (s / n, (s + 1.0) / n);
            let ua0 = (ua + (ub - ua) * t0) * (iw / 2.0 + 1.0);
            let va0 = (va + (vb - va) * t0) * (id / 2.0 + 1.0);
            let ub1 = (ua + (ub - ua) * t1) * (iw / 2.0 + 1.0);
            let vb1 = (va + (vb - va) * t1) * (id / 2.0 + 1.0);
            let [x0, z0] = wf(ua0, va0);
            let [x1, z1] = wf(ub1, vb1);
            let h0 = (b.hf)(b.net, x0, z0);
            let h1 = (b.hf)(b.net, x1, z1);
            let (dx, dz) = (x1 - x0, z1 - z0);
            let l = or(m::hypot2(dx, dz), 1.0);
            let (nx, nz) = (-dz / l, dx / l);
            let hw = if hedge { 0.6 } else { 0.3 };
            let ht = if hedge { 1.7 } else { 0.95 };
            let cc = if hedge { if s % 2.0 == 1.0 { PAL.hedge } else { PAL.hedge2 } } else { PAL.wallc };
            let a = [x0 + nx * hw, h0 - 0.3, z0 + nz * hw];
            let bb = [x1 + nx * hw, h1 - 0.3, z1 + nz * hw];
            let a2 = [x0 - nx * hw, h0 - 0.3, z0 - nz * hw];
            let b2 = [x1 - nx * hw, h1 - 0.3, z1 - nz * hw];
            let at = [a[0], h0 + ht, a[2]];
            let bt = [bb[0], h1 + ht, bb[2]];
            let a2t = [a2[0], h0 + ht, a2[2]];
            let b2t = [b2[0], h1 + ht, b2[2]];
            let g = &mut b.g.s_n;
            g.face_w(a, bb, bt, at, cc, nx, 0.0, nz);
            g.face_w(b2, a2, a2t, b2t, cc, -nx, 0.0, -nz);
            g.up_w(at, bt, b2t, a2t, shade(cc, 1.08));
            if hedge && r.f() < 0.12 {
                let ts = 0.9 + r.f() * 0.6;
                tree(&mut b.g.s_n, &mut b.nat, x0, h0, z0, ts, &mut r);
            }
            s += 1.0;
        }
    }
    if crop == "pasture" {
        b.dyn_.pastures.push([it.x, it.z, yaw, iw, id, it.num("seed")]);
    }
}

/// `tree(g, x, y, z, s, r)`: a round broadleaf; with nature on, an instance instead (the same dice drawn).
fn tree(g: &mut Geo, nat: &mut Option<Vec<f64>>, x: f64, y: f64, z: f64, s: f64, r: &mut Rng) {
    if let Some(t) = nat {
        let h = nature_hash(m::round(x * 10.0), m::round(z * 10.0));
        t.extend_from_slice(&[x, y, z, s * 1.2, if h < 0.2 { PINE as f64 } else { BROAD as f64 }]);
        r.f();
        r.pick(&PAL.leaf);
        r.pick(&PAL.leaf);
        return;
    }
    let yaw = r.f() * 6.0;
    g.push(x, y, z, yaw, 0.0, 0.0, 1.0);
    g.cyl(0.0, -0.3, 0.0, 0.22 * s, 2.6 * s, 5, PAL.trunk, 0, 0.22 * s, None);
    let (l0, l1) = (r.pick(&PAL.leaf), r.pick(&PAL.leaf));
    g.blob(0.0, 4.2 * s, 0.0, 2.4 * s, 2.3 * s, 2.4 * s, l0, Some(l1));
    g.pop();
}

// ------------------------------------------------------------------------------------------- items -> geometry

/// `DETAIL`: the item types drawn into the detail layer.
pub const DETAIL: [&str; 29] = [
    "pots",
    "memorial",
    "bench",
    "phone",
    "post",
    "shelter",
    "lamp",
    "sign",
    "laundry",
    "shed",
    "woodpile",
    "car",
    "tractor",
    "pcar",
    "picnic",
    "bin",
    "psign",
    "crane",
    "fishbox",
    "nets",
    "fueltank",
    "hboat",
    "buoy",
    "balestack",
    "muck",
    "trough",
    "trailer",
    "landrover",
    "churns",
];

fn item_geo(b: &mut Build, it: &mut Item) {
    let gd = if DETAIL.contains(&it.t) { Which::Detail } else { Which::Near };
    let mut r = Rng::new(it.num("seed"));
    if truthy(it, "ground") {
        let y = (b.hf)(b.net, it.x, it.z);
        it.set("y", P::N(y));
    }
    let it = &*it;
    let bld = is_building(it.t);
    let n0 = b.g.s_n.count();
    let f0 = b.g.s_f.count();
    let d0 = b.g.sd().count();
    let iy = it.num("y");
    if it.t != "field" {
        b.g.s_n.weather(iy, 1.0, if bld { 0.34 } else { 0.22 }, 0.07);
        // JS defect carried: gD is the near Geo itself for every non-detail item, so this second call replaces the
        // building weathering just set (1.0 m / 0.34) with the detail layer's (0.6 m / 0.18 / 0.05)
        b.g.get(gd).weather(iy, 0.6, 0.18, 0.05);
    }
    let (ix, iz, yaw) = (it.x, it.z, num_or(it, "yaw", 0.0));
    let drop = it.num("drop");
    // P(g, f): the item's frame on g
    macro_rules! p {
        ($w:expr, |$g:ident| $body:expr) => {{
            let $g = b.g.get($w);
            $g.push(ix, iy, iz, yaw, 0.0, 0.0, 1.0);
            let res = $body;
            $g.pop();
            res
        }};
    }
    let chim = |b: &mut Build, tops: Vec<P3>| {
        let (cc, s) = (m::cos(it.num("yaw")), m::sin(it.num("yaw")));
        for [u, v, w] in tops {
            b.dyn_.chimneys.push([ix + cc * u + s * w, iy + v, iz - s * u + cc * w]);
        }
    };
    let far = |b: &mut Build, w: f64, d: f64, h: f64, roof_h: f64, wall: u32, roof: u32| {
        let g = &mut b.g.s_f;
        g.push(ix, iy, iz, yaw, 0.0, 0.0, 1.0);
        g.box_(0.0, -drop, 0.0, w, h + drop, d, c(wall), 1, None);
        g.gable(0.0, h, 0.0, w, d, roof_h, c(roof), Some(c(wall)), 0.2);
        g.pop();
    };
    let door = |b: &mut Build| {
        let (cc, s) = (m::cos(it.num("yaw")), m::sin(it.num("yaw")));
        let v = it.num("d") / 2.0 + 1.6;
        b.dyn_.doors.push([ix + s * v, iy, iz + cc * v, it.num("yaw")]);
    };
    let (w, d) = (it.num("w"), it.num("d"));
    match it.t {
        "house" => {
            let tops = p!(Which::Near, |g| md::house(g, &mut r, it));
            chim(b, tops);
            far(b, w, d, it.num("floors") * 2.8, d * 0.45, hex(it.num("wall")), md::roof_hex(it));
            door(b);
        }
        "cottage" => {
            let tops = p!(Which::Near, |g| md::cottage(g, &mut r, it));
            chim(b, tops);
            far(b, w, d, 2.6, d * 0.7, hex(it.num("wall")), md::roof_hex(it));
            door(b);
        }
        "terrace" => {
            let tops = p!(Which::Near, |g| md::terrace(g, &mut r, it));
            chim(b, tops);
            let k = it.num("seed") % 9.0;
            far(b, w, d, it.num("floors") * 3.0, d * 0.42, md::pal::WALLS[k as usize], hex(it.num("roof")));
            door(b);
            door(b);
        }
        "church" => {
            p!(Which::Near, |g| md::church(g, &mut r, it));
            p!(Which::Far, |g| {
                g.box_(0.0, -drop, 0.0, 20.0, 7.0 + drop, 9.0, PAL.farl, 1, None);
                g.gable(0.0, 7.0, 0.0, 20.0, 9.0, 5.0, c(0x4b515b), Some(PAL.farl), 0.35);
                g.box_(12.5, 0.0, 0.0, 5.5, 17.0, 5.5, PAL.farl, 1, None);
                g.pyramid(12.5, 17.0, 0.0, 5.7, 5.7, 9.0, c(0x4b515b));
            });
            door(b);
        }
        "petrol" => {
            p!(Which::Near, |g| md::petrol(g, &mut r, it));
            p!(Which::Far, |g| {
                g.box_(0.0, 0.0, -3.5, 7.0, 3.0, 5.0, c(0xe8e6e0), 1, None);
                g.box_(0.0, 4.4, 3.5, 10.5, 0.7, 5.5, c(0xc8281e), 0, None);
            });
        }
        "barn" => {
            p!(Which::Near, |g| md::barn(g, &mut r, it));
            p!(Which::Far, |g| {
                g.box_(0.0, -drop, 0.0, w, 5.5 + drop, d, c(0x7a4a3a), 1, None);
                g.gable(0.0, 5.5, 0.0, w, d, d * 0.32, c(0x6a6a6a), Some(c(0x7a4a3a)), 0.2);
            });
        }
        "openshed" => {
            p!(Which::Near, |g| md::open_shed(g, &mut r, it));
            p!(Which::Far, |g| {
                g.gable(0.0, 4.5, 0.0, w, d, 1.2, c(0x7a3a2a), None, 0.2);
            });
        }
        "silo" => {
            p!(Which::Near, |g| md::silo(g, &mut r, it));
            p!(Which::Far, |g| {
                g.cyl(0.0, -drop, 0.0, 2.2, 12.6 + drop, 6, c(0x9aa0a6), 2, 2.2, None);
            });
        }
        "tractor" => p!(gd, |g| md::tractor(g, &mut r)),
        "boatshed" => {
            p!(Which::Near, |g| md::boat_shed(g, &mut r, it));
            far(b, 6.0, 10.0, 3.6, 1.6, 0x5a3a2a, 0x3d424a);
        }
        "lighthouse" => {
            let lamp = p!(Which::Near, |g| md::lighthouse(g, &mut r, it));
            let hh = or(it.num("h"), 18.0);
            p!(Which::Far, |g| {
                g.cyl(0.0, 0.0, 0.0, 2.2, hh + 2.0, 6, c(0xf0eee8), 2, 1.6, None);
            });
            b.dyn_.lights.push([ix, iy + lamp[1], iz]);
        }
        "mast" => {
            p!(Which::Near, |g| md::mast(g, &mut r, it));
            let h = it.num("h");
            p!(Which::Far, |g| {
                g.strut([0.0, 0.0, 0.0], [0.0, h, 0.0], 1.2, c(0xc0281e));
            });
            b.dyn_.masts.push([ix, iy, iz, h]);
        }
        "quay" | "jetty" => {
            let quay = it.t == "quay";
            let sea = -m::max(1.0, drop - iy);
            let len = it.num("len");
            p!(Which::Near, |g| {
                if quay {
                    md::quay_wall(g, &mut r, 8.4, drop, PI / 2.0);
                }
                g.push(0.0, 0.15, if quay { 7.5 } else { 0.0 }, 0.0, 0.0, 0.0, 1.0);
                md::pier(g, &mut r, len, sea - 0.5);
                g.pop();
            });
            p!(Which::Far, |g| {
                g.box_(0.0, -0.4, (if quay { 7.5 } else { 0.0 }) + len / 2.0, 3.0, 0.4, len, c(0x7a6248), 1, None);
            });
            let (cc, s) = (m::cos(it.num("yaw")), m::sin(it.num("yaw")));
            let z0 = if quay { 7.5 } else { 0.0 };
            let nk = (len / 9.0).floor() + 1.0;
            let mut k = 0.0;
            while k < nk {
                for side in [-1.0, 1.0] {
                    let u = side * 3.4;
                    let v = z0 + 5.0 + k * 9.0;
                    if v > z0 + len {
                        continue;
                    }
                    b.dyn_.moorings.push([
                        ix + cc * u + s * v,
                        iz - s * u + cc * v,
                        it.num("yaw") + if side > 0.0 { 0.0 } else { PI },
                    ]);
                }
                k += 1.0;
            }
        }
        "pots" => p!(gd, |g| md::lobster_pots(g, &mut r, 10)),
        "memorial" => p!(gd, |g| md::memorial(g, &mut r)),
        "bench" => p!(gd, |g| md::bench(g)),
        "phone" => p!(gd, |g| tk::phone_k6(g)),
        "post" => p!(gd, |g| tk::pillar_box(g)),
        "shelter" => p!(gd, |g| md::bus_shelter(g)),
        "lamp" => p!(gd, |g| tk::lamp_column(g)),
        "sign" => p!(gd, |g| md::road_sign(g, &mut r)),
        "laundry" => p!(gd, |g| md::laundry(g, &mut r, 6.0)),
        "shed" => p!(gd, |g| md::shed(g, &mut r, it)),
        "woodpile" => p!(gd, |g| md::woodpile(g, &mut r)),
        "garage" => p!(Which::Near, |g| md::garage_box(g, &mut r, it)),
        "car" => {
            if !is_drivable_car(it) {
                let k =
                    ["saloon", "hatch", "estate", "saloon", "mini"][((m::to_uint32(it.num("seed")) >> 3) % 5) as usize];
                let paint = hex(it.num("paint"));
                p!(gd, |g| tk::car2(g, &mut r, paint, k));
            }
        }
        "pcar" => {
            let paint = hex(it.num("paint"));
            let k = str_of(it, "kind").unwrap_or("saloon");
            p!(gd, |g| tk::car2(g, &mut r, paint, k));
        }
        "picnic" => p!(gd, |g| tk::picnic(g, &mut r)),
        "bin" => p!(gd, |g| tk::litter_bin(g)),
        "psign" => {
            let k = str_of(it, "kind").unwrap_or("");
            p!(gd, |g| tk::post_sign(g, &mut r, k));
        }
        "school" => {
            p!(Which::Near, |g| tk::school(g, &mut r, it));
            p!(Which::Far, |g| {
                g.box_(0.0, -drop, -d / 2.0 + 4.0, w, 4.2 + drop, 8.0, c(0x8f897c), 1, None);
                g.gable(0.0, 4.2, -d / 2.0 + 4.0, w, 8.0, 5.0, c(0x3d424a), Some(c(0x8f897c)), 0.3);
            });
            door(b);
        }
        "chapel" => {
            p!(Which::Near, |g| tk::chapel(g, &mut r, it));
            p!(Which::Far, |g| {
                g.box_(0.0, -drop, -1.0, w, 6.2 + drop, d - 2.0, c(0xc9c0a8), 1, None);
                g.push(0.0, 0.0, -1.0, PI / 2.0, 0.0, 0.0, 1.0);
                g.gable(0.0, 6.2, 0.0, d - 2.0, w, w * 0.42, c(0x3d424a), Some(c(0xc9c0a8)), 0.2);
                g.pop();
            });
            door(b);
        }
        "vhall" => {
            p!(Which::Near, |g| md::hall(g, &mut r, it));
            far(b, w, d, 3.6, d * 0.4, hex(it.num("wall")), md::roof_hex(it));
            door(b);
        }
        "parlour" => {
            p!(Which::Near, |g| tk::parlour(g, &mut r, it));
            far(b, w, d, 3.0, 1.1, 0xb8b4a8, 0x9a9a92);
        }
        "office" => {
            p!(Which::Near, |g| tk::harbour_office(g, &mut r, it));
            far(b, 3.6, 3.0, 2.6, 0.9, 0x2a4a6a, 0x3d424a);
        }
        "slip" => {
            let (len, depth) = (it.num("len"), it.num("depth"));
            p!(Which::Near, |g| tk::slipway(g, &mut r, len, depth));
        }
        "crane" => p!(gd, |g| tk::hand_crane(g)),
        "fishbox" => p!(gd, |g| tk::fish_boxes(g, &mut r, 9)),
        "nets" => p!(gd, |g| tk::net_heap(g, &mut r)),
        "fueltank" => p!(gd, |g| tk::fuel_tank(g)),
        "hboat" => {
            let l = or(it.num("L"), 4.2);
            p!(gd, |g| {
                let roll = (r.f() - 0.5) * 0.3;
                g.push(0.0, 0.15, 0.0, 0.0, 0.0, roll, 1.0);
                tk::boat(g, &mut r, l, l * 0.36, 0.66, None);
                g.pop();
            });
        }
        "buoy" => p!(gd, |g| tk::buoy(g, &mut r)),
        "balestack" => p!(gd, |g| tk::bale_stack(g, &mut r)),
        "muck" => p!(gd, |g| tk::muck_heap(g)),
        "trough" => p!(gd, |g| tk::trough(g)),
        "trailer" => p!(gd, |g| tk::trailer(g, &mut r)),
        "landrover" => p!(gd, |g| tk::land_rover(g, &mut r, None)),
        "churns" => p!(gd, |g| tk::churn_stand(g, &mut r)),
        "tree" => {
            let s = or(it.num("s"), 1.0);
            tree(&mut b.g.s_n, &mut b.nat, ix, iy, iz, s, &mut r);
            let g = &mut b.g.s_f;
            g.push(ix, iy, iz, 0.0, 0.0, 0.0, 1.0);
            g.blob(0.0, 4.2 * s, 0.0, 2.4 * s, 2.3 * s, 2.4 * s, PAL.leaf[0], None);
            g.pop();
        }
        "field" => field(b, it),
        _ => {}
    }
    b.g.s_n.unweather();
    b.g.get(gd).unweather();
    if bld {
        let dm = bld_dims(it);
        let mut keep = Item::new(it.t, it.x, it.z);
        for k in ["w", "d", "floors", "wall", "drop", "h", "seed"] {
            if let Some(v) = it.get(k) {
                keep.set(k, v.clone());
            }
        }
        let rec = BldRec {
            k: bld_key(it),
            t: it.t,
            x: it.x,
            y: iy,
            z: it.z,
            yaw: crate::or(it.num("yaw"), 0.0),
            w: dm.w,
            d: dm.d,
            h: dm.h + dm.rh,
            dz: dm.dz,
            n: [n0, b.g.s_n.count()],
            f: [f0, b.g.s_f.count()],
            dd: [d0, b.g.sd().count()],
            item: keep,
        };
        b.dyn_.bld.push(rec);
    }
}

/// `pole(g, x, y, z, yaw)`: a 9 m utility pole with its cross-arm and three insulators.
fn pole(g: &mut Geo, x: f64, y: f64, z: f64, yaw: f64) {
    g.push(x, y, z, yaw, 0.0, 0.0, 1.0);
    g.cyl(0.0, -0.4, 0.0, 0.13, 9.4, 5, c(0x5a4632), 0, 0.1, None);
    g.box_(0.0, 8.3, 0.0, 2.2, 0.14, 0.14, c(0x5a4632), 0, None);
    for u in [-0.9, 0.0, 0.9] {
        g.box_(u, 8.44, 0.0, 0.1, 0.2, 0.1, c(0xd8d4c8), 0, None);
    }
    g.pop();
}

// ------------------------------------------------------------------------------------------- a chunk

/// The zone piece's content as life.js builds it at start: every segment of its roads, the discs within its radius
/// + 30 m (scanning the bucket map in its insertion order), an unbounded box, no trees.
pub fn zone_content(net: &Net, piece: &ZonePiece) -> Content {
    let roads: Vec<(usize, Vec<usize>)> =
        piece.roads.iter().map(|&id| (id, (0..net.roads[id].xs.len() - 1).collect())).collect();
    let mut discs: Vec<usize> = Vec::new();
    if piece.id >= 0 {
        for k in &net.buckets.order {
            for &sid in &net.buckets.map[k] {
                let s = &net.segs[sid];
                if s.disc.is_some()
                    && m::hypot2(s.ax - piece.x, s.az - piece.z) < piece.r + 30.0
                    && !discs.contains(&sid)
                {
                    discs.push(sid);
                }
            }
        }
    }
    Content { items: piece.items.clone(), roads, discs, x0: -1e9, z0: -1e9, x1: 1e9, z1: 1e9, forest: Vec::new() }
}

/// `buildGeo(content, hf, opts)`. `content.items` are taken by value: the build sets `y` on the items that stand on
/// the ground (`it.ground`), as the JS mutates them.
pub fn build_geo(net: &mut Net, content: &mut Content, hf: Hf, opts: &Opts) -> ChunkGeo {
    let nat = if opts.nature || opts.nat_trees { Some(Vec::new()) } else { None };
    set_arch(opts.arch);
    let mut g = Gs { s_n: Geo::new(), s_f: Geo::new(), g_n: Geo::new(), g_f: Geo::new(), s_d: Some(Geo::new()) };
    if arch_on() {
        g.s_n.trim = g.s_d.take().map(Box::new);
    }
    let mut b =
        Build { net, hf, g, vh: VisHeight { l: or(opts.lat, 4.0), cache: HashMap::new() }, dyn_: Dyn::default(), nat };
    let mut wires: Vec<f64> = Vec::new();
    for (ri, idx) in &content.roads {
        let road = b.net.roads[*ri].clone();
        let mut sorted = idx.clone();
        sorted.sort_unstable();
        let mut a = sorted[0];
        let mut prev = a;
        for k in 1..=sorted.len() {
            let i = sorted.get(k).copied();
            if i != Some(prev + 1) {
                road_ribbons(&mut b, &road, a, prev + 1);
                if let Some(i) = i {
                    a = i;
                }
            }
            if let Some(i) = i {
                prev = i;
            }
        }
        let ps = poles_of(&road);
        for k in 0..ps.len() {
            let p = ps[k];
            if !(p.x >= content.x0 && p.x < content.x1 && p.z >= content.z0 && p.z < content.z1) {
                continue;
            }
            let y = (b.hf)(b.net, p.x, p.z);
            pole(&mut b.g.s_n, p.x, y, p.z, p.yaw);
            b.g.s_f.push(p.x, y, p.z, 0.0, 0.0, 0.0, 1.0);
            b.g.s_f.box_(0.0, 0.0, 0.0, 0.3, 9.0, 0.3, c(0x5a4632), 3, None);
            b.g.s_f.pop();
            if let Some(&q) = ps.get(k + 1)
                && m::hypot2(q.x - p.x, q.z - p.z) < 70.0
            {
                let yq = (b.hf)(b.net, q.x, q.z);
                for u in [-0.9, 0.0, 0.9] {
                    let (cc, s, cq, sq) = (m::cos(p.yaw), m::sin(p.yaw), m::cos(q.yaw), m::sin(q.yaw));
                    let (ax, ay, az) = (p.x + cc * u, y + 8.6, p.z - s * u);
                    let (bx, by, bz) = (q.x + cq * u, yq + 8.6, q.z - sq * u);
                    let (mx, my, mz) = ((ax + bx) / 2.0, (ay + by) / 2.0 - 0.9, (az + bz) / 2.0);
                    wires.extend_from_slice(&[ax, ay, az, mx, my, mz, mx, my, mz, bx, by, bz]);
                }
            }
        }
    }
    for &sid in &content.discs {
        let s = b.net.segs[sid];
        let cc = match s.disc {
            Some("yard") => c(0x7a6a52),
            Some("quay") => c(0x8a857a),
            _ => c(0x76736c),
        };
        disc(&mut b.g.g_n, s.ax, s.ay + 0.135, s.az, s.hw + 0.4, cc, 14);
        disc(&mut b.g.g_f, s.ax, s.ay + 0.135, s.az, s.hw + 0.4, cc, 8);
    }
    for it in content.items.iter_mut() {
        item_geo(&mut b, it);
    }
    let forest = &content.forest;
    let mut out_forest = None;
    let mut out_kinds = None;
    let mut out_scrub = None;
    if opts.nature {
        let mut kinds = vec![0u8; forest.len() / 4];
        let mut i = 0;
        while i < forest.len() {
            let (x, y, z, s) = (forest[i], forest[i + 1], forest[i + 2], forest[i + 3]);
            let k = tree_kind(x, z, y, nature_hash(m::round(x * 10.0), m::round(z * 10.0)), None);
            kinds[i / 4] = k;
            let v = nature_hash(m::round(x * 7.0), m::round(z * 3.0));
            let cc = if k == FIR { mixc(c(0x24452a), c(0x31553a), v) } else { mixc(c(0x3f6a2c), c(0x5a7c3a), v) };
            let g = &mut b.g.s_f;
            if k == FIR {
                g.pyramid(x, y - 0.3, z, 3.1 * s, 3.1 * s, 2.9 * s, shade(cc, 0.85));
                g.pyramid(x, y + 1.9 * s, z, 2.1 * s, 2.1 * s, 2.8 * s, cc);
            } else {
                g.pyramid(x, y + 1.2 * s, z, 3.2 * s, 3.2 * s, 3.6 * s, cc);
                g.push(x, y + 1.2 * s, z, 0.0, PI, 0.0, 1.0);
                g.pyramid(0.0, 0.0, 0.0, 3.2 * s, 3.2 * s, 0.9 * s, shade(cc, 0.6));
                g.pop();
            }
            i += 4;
        }
        let scrub = scrub_tile(b.net, content.x0, content.z0, CHUNK, &mut b.hf);
        out_forest = Some(forest.iter().map(|&v| v as f32).collect());
        out_kinds = Some(kinds);
        out_scrub = Some(scrub.iter().map(|&v| v as f32).collect());
    } else {
        let color = c(0x1b6a26);
        let mut i = 0;
        while i < forest.len() {
            let (x, y, z, s) = (forest[i], forest[i + 1], forest[i + 2], forest[i + 3]);
            b.g.s_n.cyl(x, y - 0.3, z, 1.3 * s, 5.0 * s, 6, color, 0, 0.0, None);
            b.g.s_f.pyramid(x, y - 0.3, z, 2.6 * s, 2.6 * s, 5.0 * s, color);
            i += 4;
        }
    }
    // natTreesOut
    let (vtrees, vkinds) = match b.nat.take() {
        Some(t) => {
            let n = t.len() / 5;
            let mut d = Vec::with_capacity(n * 4);
            let mut k = Vec::with_capacity(n);
            for i in 0..n {
                d.extend(t[i * 5..i * 5 + 4].iter().map(|&v| v as f32));
                k.push(t[i * 5 + 4] as u8);
            }
            (Some(d), Some(k))
        }
        None => (None, None),
    };
    let detail = match b.g.s_d.take() {
        Some(gd) => gd.build(),
        None => b.g.s_n.trim.take().expect("the detail Geo").build(),
    };
    ChunkGeo {
        near: b.g.s_n.build(),
        far: b.g.s_f.build(),
        gnear: b.g.g_n.build(),
        gfar: b.g.g_f.build(),
        detail,
        wires: wires.iter().map(|&v| v as f32).collect(),
        dyn_: b.dyn_,
        forest_trees: forest.len() / 4,
        forest: out_forest,
        kinds: out_kinds,
        scrub: out_scrub,
        vtrees,
        vkinds,
    }
}

/// `buildChunk(ci, cj, hf, opts)`: the content of a chunk of the wild lands and its geometry, as the world worker
/// makes it (`chunk_content` first: it generates the cells, towns and farms that reach the chunk).
pub fn build_chunk(net: &mut Net, ci: i64, cj: i64, hf: Hf, opts: &Opts) -> (Content, ChunkGeo) {
    let mut content = ngc_world::chunkgen::chunk_content(net, ci, cj, hf);
    let geo = build_geo(net, &mut content, hf, opts);
    (content, geo)
}

// ------------------------------------------------------------------------------------------- as a Model

impl ChunkGeo {
    /// The chunk as life.js puts it in the scene: one mesh per non-empty band (`sN`, `sF`, `gN`, `gF`, `sD`: world
    /// coordinates, identity transform, `matrixAutoUpdate` false) with the world / ground materials of that band, and
    /// the power wires as `LineSegments` (`wires`). `zone`: the control zone's materials (fog of war on).
    pub fn to_model(&self, zone: bool) -> Model {
        let mut m = Model::new();
        m.graph[m.root].name = if zone { "zone".into() } else { "chunk".into() };
        let mats = band_materials(zone);
        for (key, d) in
            [("sN", &self.near), ("sF", &self.far), ("gN", &self.gnear), ("gF", &self.gfar), ("sD", &self.detail)]
        {
            if d.tris == 0 {
                continue;
            }
            if m.material(key).is_none() {
                let mut mat = mats.iter().find(|(k, _)| *k == key).unwrap().1.clone();
                mat.key = key.to_string();
                m.add_material(mat);
            }
            let id = m.add_mesh(m.root, key, geo_from(d), key);
            m.graph[id].matrix_auto_update = false;
        }
        if !self.wires.is_empty() {
            let mut g = BufferGeometry::new();
            g.set_attribute("position", BufferAttribute::new(Array::F32(self.wires.clone()), 3, false));
            g.compute_bounding_sphere();
            let wk = m.add_material(wire_material());
            let id = m.add_mesh(m.root, "wires", g, &wk);
            m.graph[id].matrix_auto_update = false;
            m.scene.meshes.get_mut(&id).unwrap().eligible = false;
        }
        m
    }
}

/// life.js `materials(zone)`: sN, sF, gN, gF, sD and ruins.
pub fn band_materials(zone: bool) -> [(&'static str, Material); 6] {
    let w = |lod| world_material(&WorldMat { fog: zone, lod: Some(lod), ..WorldMat::default() });
    [
        ("sN", w(Lod::Near)),
        ("sF", w(Lod::Far)),
        ("gN", ground_material(zone, false, Some(Lod::Near))),
        ("gF", ground_material(zone, true, Some(Lod::Far))),
        ("sD", w(Lod::Detail)),
        ("ruins", w(Lod::All)),
    ]
}

/// life.js `wireMat`: LineBasicMaterial 0x202020, transparent, opacity 0.75.
pub fn wire_material() -> Material {
    Material {
        key: "wires".into(),
        kind: MaterialKind::Line,
        color: Color::from_hex(0x202020 as f64),
        transparent: true,
        opacity: 0.75,
        ..Material::default()
    }
}

// ------------------------------------------------------------------------------------------- streaming (life.js)

/// life.js `wantR()`: how far round the camera chunks are wanted (`view_draw`: the view's draw distance, 720 without).
pub fn want_r(view_draw: f64) -> f64 {
    m::min(LOD_MAX_DRAW + LOD_PREFETCH, m::max(LOD_NEAR + 200.0, view_draw + LOD_PREFETCH))
}
const LOD_NEAR: f64 = ngc_world::visibility::lod::NEAR;
const LOD_BLEND: f64 = ngc_world::visibility::lod::BLEND;
const LOD_DETAIL: f64 = ngc_world::visibility::lod::DETAIL;
const LOD_DETAIL_BLEND: f64 = ngc_world::visibility::lod::DETAIL_BLEND;
const LOD_PREFETCH: f64 = ngc_world::visibility::lod::PREFETCH;
const LOD_MAX_DRAW: f64 = ngc_world::visibility::lod::MAX_DRAW;

/// life.js `stream(cx, cz)`'s want list: the chunks within `want_r + CHUNK * 0.71` of the camera that `have` does not
/// hold yet, nearest first (distance from the chunk's centre; ties keep the scan order: rows of j, then i). The game
/// requests at most two at a time from its worker, in this order, and the zone's chunks too (their woods).
pub fn wanted(cx: f64, cz: f64, view_draw: f64, have: impl Fn(i64, i64) -> bool) -> Vec<(f64, i64, i64)> {
    let r = want_r(view_draw);
    let (i0, i1) = (((cx - r) / CHUNK).floor() as i64, ((cx + r) / CHUNK).floor() as i64);
    let (j0, j1) = (((cz - r) / CHUNK).floor() as i64, ((cz + r) / CHUNK).floor() as i64);
    let mut want = Vec::new();
    for j in j0..=j1 {
        for i in i0..=i1 {
            let (x, z) = ((i as f64 + 0.5) * CHUNK, (j as f64 + 0.5) * CHUNK);
            let d = m::hypot2(x - cx, z - cz);
            if d > r + CHUNK * 0.71 {
                continue;
            }
            if !have(i, j) {
                want.push((d, i, j));
            }
        }
    }
    want.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    want
}

/// life.js `key(i, j)`: the chunk map's key.
pub fn chunk_key(i: i64, j: i64) -> i64 {
    i * 100000 + j
}

/// life.js: a held chunk is dropped once its centre is further than `want_r + CHUNK * 1.6` from the camera.
pub fn evict(cx: f64, cz: f64, ci: i64, cj: i64, view_draw: f64) -> bool {
    let (x, z) = ((ci as f64 + 0.5) * CHUNK, (cj as f64 + 0.5) * CHUNK);
    m::hypot2(x - cx, z - cz) > want_r(view_draw) + CHUNK * 1.6
}

/// Which of a chunk's meshes life.js `lod()` shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Bands {
    /// sN and gN
    pub near: bool,
    /// sF and gF
    pub far: bool,
    /// sD
    pub detail: bool,
    pub wires: bool,
    pub ruins: bool,
}

/// life.js `show(c)`: `d` the camera's distance to the chunk's centre (a zone piece's: its site), `radius`
/// ([`chunk_radius`]), `view_draw` the view's draw distance (720 without).
pub fn bands(d: f64, radius: f64, view_draw: f64) -> Bands {
    let near = d - radius < LOD_NEAR + LOD_BLEND;
    let far = d + radius > LOD_NEAR - LOD_BLEND && d - radius < view_draw;
    let detail = d - radius < LOD_DETAIL + LOD_DETAIL_BLEND;
    Bands { near, far, detail, wires: d - radius < LOD_DETAIL, ruins: near || far }
}

/// The radius life.js gives a chunk (`CHUNK * 0.71 + 80`) or a zone piece (its site radius + 70).
pub fn chunk_radius(zone_r: Option<f64>) -> f64 {
    match zone_r {
        Some(r) => r + 70.0,
        None => CHUNK * 0.71 + 80.0,
    }
}

/// A building's condition in the damage model (world/damage.js `DAMAGE.cond`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    Intact,
    Damaged,
    Destroyed,
}

/// life.js `applyRuins(e)`: the ruins mesh of a chunk (every damaged building's overlay, every destroyed one's ruin,
/// each from `rng((seed | 0) ^ 0x5eed)`, weathered), and the vertex ranges the destroyed buildings collapse in
/// near / far / detail ([`collapse`]). `cond` gives each building's condition by key; `gone` marks the buildings
/// already collapsed (life.js `b.gone`), updated here.
pub fn apply_ruins(
    bld: &[BldRec],
    cond: impl Fn(&str) -> Cond,
    gone: &mut [bool],
) -> (Option<GeoBuild>, Vec<(Which3, usize, usize)>) {
    let mut g = Geo::new();
    let mut any = false;
    let mut cuts = Vec::new();
    for (k, b) in bld.iter().enumerate() {
        let cd = cond(&b.k);
        if cd == Cond::Intact {
            continue;
        }
        any = true;
        let mut r = Rng::new((crate::seed_of(&b.item) ^ 0x5eed) as f64);
        g.weather(b.y, 1.0, 0.3, 0.08);
        g.push(b.x, b.y, b.z, b.yaw, 0.0, 0.0, 1.0);
        if cd == Cond::Destroyed {
            if !gone[k] {
                cuts.push((Which3::Near, b.n[0], b.n[1]));
                cuts.push((Which3::Far, b.f[0], b.f[1]));
                cuts.push((Which3::Detail, b.dd[0], b.dd[1]));
                gone[k] = true;
            }
            tk::ruin(&mut g, &mut r, &b.item);
        } else {
            tk::damage_overlay(&mut g, &mut r, &b.item);
        }
        g.pop();
        g.unweather();
    }
    let built = g.build();
    (if any && built.tris > 0 { Some(built) } else { None }, cuts)
}

/// The band a collapse range belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which3 {
    Near,
    Far,
    Detail,
}

/// life.js `collapse(mesh, a, b)`: every vertex in [a, b) moved onto vertex a (the triangles vanish).
pub fn collapse(pos: &mut [f32], a: usize, b: usize) {
    if b <= a {
        return;
    }
    let (x, y, z) = (pos[a * 3], pos[a * 3 + 1], pos[a * 3 + 2]);
    for i in a..b {
        pos[i * 3] = x;
        pos[i * 3 + 1] = y;
        pos[i * 3 + 2] = z;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_rules_as_life_js() {
        // wantR: min(LOD.maxDraw + prefetch, max(near + 200, draw + prefetch))
        assert_eq!(want_r(720.0), 1320.0);
        assert_eq!(want_r(5000.0), 3200.0);
        assert_eq!(want_r(0.0), 720.0);
        let w = wanted(130.0, -50.0, 720.0, |_, _| false);
        assert_eq!((w[0].1, w[0].2), (0, -1));
        assert!(w.windows(2).all(|p| p[0].0 <= p[1].0));
        assert!(w.iter().all(|e| e.0 <= want_r(720.0) + CHUNK * 0.71));
        assert!(wanted(130.0, -50.0, 720.0, |i, j| i == 0 && j == -1).iter().all(|e| (e.1, e.2) != (0, -1)));
        assert!(!evict(0.0, 0.0, 2, 2, 720.0));
        assert!(evict(0.0, 0.0, 3, 3, 720.0));
        assert!(evict(0.0, 0.0, 6, 0, 720.0));
        assert_eq!(chunk_key(-3, 7), -299993);
        // a chunk under the camera: near, detail and wires on, far off (inside the near band)
        let r = chunk_radius(None);
        assert_eq!(bands(0.0, r, 720.0), Bands { near: true, far: false, detail: true, wires: true, ruins: true });
        assert_eq!(
            bands(1500.0, r, 720.0),
            Bands { near: false, far: false, detail: false, wires: false, ruins: false }
        );
        assert_eq!(bands(900.0, r, 2600.0), Bands { near: true, far: true, detail: false, wires: false, ruins: true });
        assert_eq!(chunk_radius(Some(100.0)), 170.0);
        let mut p = vec![1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
        collapse(&mut p, 1, 3);
        assert_eq!(p, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 4.0, 5.0, 6.0]);
    }
}
