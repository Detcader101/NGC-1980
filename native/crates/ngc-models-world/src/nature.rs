//! `game/js/renderkit/nature.js`, what is built once: the trees, the scrub and the ground clutter as geometry, the leaf
//! atlas as a canvas drawing, the tiers and the other constants, and the materials as descriptions.
//!
//! - **Geometry.** Every tree species (fir, maritime pine, oak, maquis scrub: `ngc_world::forest::FIR`...) at three
//!   levels ([`Level::Detail`], [`Level::Mid`], [`Level::Lite`]: the zone's far set and the low tier's mid set use the
//!   lite crowns), and the four clutter meshes (grass tuft, bush = the scrub's detail mesh, rock, stone), built by the
//!   JS `Builder` ([`Builder`]) expression by expression with the same tiny generator (`prng`), into non-indexed
//!   triangles with seven attributes: `position`, `normal` (bent toward the crown's centre), `color` (linear, the
//!   occlusion baked), `aSway` (metres above the root: how far the wind moves it), `aLeaf` (1: foliage), `aLUv` (the leaf
//!   atlas uv) and `aCard` (1: a leaf card, alpha-tested against the atlas). Every buffer is hash-equal to the JS
//!   (tests/nature.rs).
//! - **Instances** carry `aP` = (x, y, z, scale), `aR` = (yaw, tilt x, tilt z, seed) and `aC` = colour (linear):
//!   [`crate::natureplace`] fills them; the vertex transform is [`crate::natureshader`].
//! - **The leaf atlas** ([`draw_leaf_atlas`]): three 256 px tiles drawn on a 768 x 256 canvas, ported as its calls
//!   (`ngc_canvas`); after rasterising, [`leaf_atlas_finish`] is the JS's pass over the pixels (transparent texels made
//!   mid grey). The texture's sampler settings: [`LEAF_ATLAS`].
//! - **Materials** ([`nature_material`], [`depth_material`]): one Lambert with vertex colours and a custom vertex
//!   transform for everything; their shader patches are named in `Material::patches` and written out in
//!   [`crate::natureshader`].

use ngc_canvas::Ctx2d;
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, to_fixed};
use ngc_core::rng::Mulberry32;
use ngc_core::three::Color;
use ngc_geo::primitives::{icosahedron_geometry, octahedron_geometry};
use ngc_geo::{BufferAttribute, BufferGeometry, Material, MaterialKind, Side};
use ngc_world::forest::{BROAD, FIR, PINE, SCRUB};
use std::collections::HashMap;
use std::f64::consts::PI;

// ------------------------------------------------------------------------------------------------- tiers, constants

/// One row of `NATURE_TIERS`. `detail_r`: full trees within (cross-fade band +- `band`); `clutter_r`: the clutter ring;
/// `grass` / `rocks` / `bush`: density factors; `micro`: the terrain near detail (0 = off), `micro_r` its radius;
/// `lite_mid`: the mid set uses the lite crowns (false in every tier: the low tier says false, med / high leave it out).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NatureTier {
    pub name: &'static str,
    pub detail_r: f64,
    pub band: f64,
    pub clutter_r: f64,
    pub grass: f64,
    pub rocks: f64,
    pub bush: f64,
    pub micro: f64,
    pub micro_r: f64,
    pub lite_mid: bool,
}

/// `NATURE_TIERS` (`?rknature=low|med|high`, saved choice `tz_rknature`, XR forces low): low, med, high.
pub const NATURE_TIERS: [NatureTier; 3] = [
    NatureTier {
        name: "low",
        detail_r: 90.0,
        band: 30.0,
        clutter_r: 38.0,
        grass: 0.35,
        rocks: 0.6,
        bush: 0.5,
        micro: 0.0,
        micro_r: 0.0,
        lite_mid: false,
    },
    NatureTier {
        name: "med",
        detail_r: 170.0,
        band: 45.0,
        clutter_r: 70.0,
        grass: 0.7,
        rocks: 0.85,
        bush: 0.8,
        micro: 1.0,
        micro_r: 110.0,
        lite_mid: false,
    },
    NatureTier {
        name: "high",
        detail_r: 260.0,
        band: 60.0,
        clutter_r: 105.0,
        grass: 1.0,
        rocks: 1.0,
        bush: 1.0,
        micro: 1.0,
        micro_r: 170.0,
        lite_mid: false,
    },
];

/// A tier by name (`NATURE_TIERS[name]`).
pub fn nature_tier(name: &str) -> Option<NatureTier> {
    NATURE_TIERS.iter().find(|t| t.name == name).copied()
}

/// `natureTierName()` without a browser: the query or the saved choice, trimmed and lower-cased, 'high' by default and
/// for anything unknown.
pub fn nature_tier_name(query: Option<&str>, saved: Option<&str>) -> &'static str {
    let v = query.or(saved).unwrap_or("high").trim().to_lowercase();
    nature_tier(&v).map(|t| t.name).unwrap_or("high")
}

/// `CL`: the clutter's surface codes (the host's `sample` answers one of these).
pub mod cl {
    pub const GRASS: i32 = 0;
    pub const SAND: i32 = 1;
    pub const ROCK: i32 = 2;
    pub const SHINGLE: i32 = 3;
    pub const MUD: i32 = 4;
    pub const DIRT: i32 = 5;
    pub const DUNE: i32 = 6;
}

/// `LEAF_TILES`: the atlas's tiles across (0 broadleaf, 1 pine needles, 2 fir spray).
pub const LEAF_TILES: f64 = 3.0;
/// `CONE_MARGIN` (rad): added to the half-diagonal field of view for the refill cone.
pub const CONE_MARGIN: f64 = 0.4;
/// `CONE_TURN` (rad): a turn of more than this refills.
pub const CONE_TURN: f64 = 0.16;

/// `createNatureShared(tier)`: the one uniform block every nature material shares. `u_wind` is the wind clock (the host
/// advances it by the game's dt while playing), `u_nat_sun` / `u_nat_sun_col` the sun's direction and colour (copied
/// from the scene's sun every frame), `u_nat_lod` the LOD distances and `u_clut_r` the clutter radius (from the tier,
/// [`NatureShared::apply`]). `uLeafTex` is the leaf atlas ([`draw_leaf_atlas`]).
#[derive(Clone, Debug)]
pub struct NatureShared {
    pub tier_name: &'static str,
    pub tier: NatureTier,
    pub u_wind: f64,
    pub u_clut_r: f64,
    /// (detailR - band, detailR + band, LOD.near - LOD.blend, LOD.near + LOD.blend)
    pub u_nat_lod: [f64; 4],
    pub u_nat_sun: [f64; 3],
    pub u_nat_sun_col: [f64; 3],
}

impl NatureShared {
    pub fn new(tier_name: &str) -> NatureShared {
        let t = nature_tier(tier_name).expect("a NATURE_TIERS name");
        let sun = ngc_core::three::Vector3::new(0.5, 1.0, 0.3).normalize();
        let mut s = NatureShared {
            tier_name: t.name,
            tier: t,
            u_wind: 0.0,
            u_clut_r: 60.0,
            u_nat_lod: [0.0; 4],
            u_nat_sun: [sun.x, sun.y, sun.z],
            u_nat_sun_col: [1.0, 0.94, 0.82],
        };
        s.apply();
        s
    }
    /// `S.setTier(name)`: false for an unknown name.
    pub fn set_tier(&mut self, name: &str) -> bool {
        match nature_tier(name) {
            None => false,
            Some(t) => {
                self.tier_name = t.name;
                self.tier = t;
                self.apply();
                true
            }
        }
    }
    /// `S.apply()`.
    pub fn apply(&mut self) {
        use ngc_world::visibility::lod as LOD;
        let t = self.tier;
        self.u_nat_lod = [t.detail_r - t.band, t.detail_r + t.band, LOD::NEAR - LOD::BLEND, LOD::NEAR + LOD::BLEND];
        self.u_clut_r = t.clutter_r;
    }
}

// ------------------------------------------------------------------------------------------------- the small helpers

pub type V3 = [f64; 3];

/// `lin(hex)`: an sRGB hex as linear r, g, b (THREE.Color).
pub fn lin(hex: u32) -> V3 {
    let c = Color::from_hex(hex as f64);
    [c.r, c.g, c.b]
}
#[inline]
pub fn mulc(c: V3, k: f64) -> V3 {
    [c[0] * k, c[1] * k, c[2] * k]
}
#[inline]
pub fn mixc(a: V3, b: V3, t: f64) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// `norm3(v)`: `|| 1` when the length is 0 (or NaN).
#[inline]
pub fn norm3(v: V3) -> V3 {
    let l = m::hypot3(v[0], v[1], v[2]);
    let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
    [v[0] / l, v[1] / l, v[2] / l]
}
#[inline]
fn sub3(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
fn add3(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
fn cross3(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
fn clamp01(v: f64) -> f64 {
    m::max(0.0, m::min(1.0, v))
}

/// `prng(s)`: nature.js's tiny generator (mulberry32 from `s`).
#[derive(Clone, Debug)]
pub struct Prng(Mulberry32);

impl Prng {
    pub fn new(seed: i32) -> Prng {
        Prng(Mulberry32::new(seed as u32))
    }
    #[inline]
    pub fn f(&mut self) -> f64 {
        self.0.next_f64()
    }
}

// ------------------------------------------------------------------------------------------------- the builder

/// A per-vertex colour function (`shade` / `shadeOf` in the JS), which may draw from the generator.
type Shade<'a> = &'a dyn Fn(V3, &mut Prng) -> V3;

/// The JS `Builder`: non-indexed triangles with position, normal, color, aSway, aLeaf, aLUv, aCard (doubles until
/// [`Builder::geometry`] rounds them to `Float32Array`s, as `Float32BufferAttribute` does).
#[derive(Clone, Debug, Default)]
pub struct Builder {
    pub p: Vec<f64>,
    pub n: Vec<f64>,
    pub c: Vec<f64>,
    pub s: Vec<f64>,
    pub l: Vec<f64>,
    pub uv: Vec<f64>,
    pub k: Vec<f64>,
}

/// `cardCrown`'s options.
#[derive(Clone, Copy, Debug)]
pub struct CrownOpts {
    pub top: f64,
    pub hull_oct: bool,
    pub per: usize,
    pub hull: f64,
    pub inner: usize,
}

impl Default for CrownOpts {
    fn default() -> Self {
        CrownOpts { top: 0.0, hull_oct: false, per: 3, hull: 0.46, inner: 0 }
    }
}

impl Builder {
    pub fn new() -> Builder {
        Builder::default()
    }
    /// `tri(a, b, c, col, nrm, bend, leaf, cols, uvs)`: `nrm` per-vertex normals (None: the face normal), `bend` how far
    /// the face normal is pulled to them; `cols` per-vertex colours (else `col`); `uvs` atlas uvs (a card).
    pub fn tri(
        &mut self,
        a: V3,
        b: V3,
        c: V3,
        col: Option<V3>,
        nrm: Option<[V3; 3]>,
        bend: f64,
        leaf: f64,
        cols: Option<[V3; 3]>,
        uvs: Option<[[f64; 2]; 3]>,
    ) {
        let f = norm3(cross3(sub3(b, a), sub3(c, a)));
        for (i, v) in [a, b, c].into_iter().enumerate() {
            let mm = match nrm {
                Some(nr) => norm3(mixc(f, nr[i], bend)),
                None => f,
            };
            self.p.extend_from_slice(&v);
            self.n.extend_from_slice(&mm);
            let cc = match cols {
                Some(cs) => cs[i],
                None => col.expect("tri: a colour"),
            };
            self.c.extend_from_slice(&cc);
            self.s.push(m::max(0.0, v[1]));
            self.l.push(leaf);
            match uvs {
                Some(u) => self.uv.extend_from_slice(&u[i]),
                None => self.uv.extend_from_slice(&[0.0, 0.0]),
            }
            self.k.push(if uvs.is_some() { 1.0 } else { 0.0 });
        }
    }

    /// `card(o, U, V, tile, shade, centre, r, bend = 0.8)`: a leaf card, the quad o +- U +- V showing atlas tile `tile`.
    pub fn card(&mut self, o: V3, u: V3, v: V3, tile: f64, shade: Shade, centre: V3, r: &mut Prng, bend: f64) {
        let q = [sub3(sub3(o, u), v), sub3(add3(o, u), v), add3(add3(o, u), v), add3(sub3(o, u), v)];
        let u0 = tile / LEAF_TILES;
        let u1 = (tile + 1.0) / LEAF_TILES;
        let flip = r.f() < 0.5;
        let mut uv = [[u0, 0.0], [u1, 0.0], [u1, 1.0], [u0, 1.0]];
        if flip {
            uv = [uv[1], uv[0], uv[3], uv[2]];
        }
        let nr = q.map(|p| norm3(sub3(p, centre)));
        let cl = [shade(q[0], r), shade(q[1], r), shade(q[2], r), shade(q[3], r)];
        self.tri(
            q[0],
            q[1],
            q[2],
            None,
            Some([nr[0], nr[1], nr[2]]),
            bend,
            1.0,
            Some([cl[0], cl[1], cl[2]]),
            Some([uv[0], uv[1], uv[2]]),
        );
        self.tri(
            q[0],
            q[2],
            q[3],
            None,
            Some([nr[0], nr[2], nr[3]]),
            bend,
            1.0,
            Some([cl[0], cl[2], cl[3]]),
            Some([uv[0], uv[2], uv[3]]),
        );
    }

    /// `cluster(o, out, sz, tile, shade, centre, r, n = 3)`: crossed cards round o.
    pub fn cluster(&mut self, o: V3, out: V3, sz: f64, tile: f64, shade: Shade, centre: V3, r: &mut Prng, n: usize) {
        let up = if out[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let t0 = norm3(cross3(out, up));
        let b0 = cross3(out, t0);
        let a = r.f() * PI;
        let t = add3(mulc(t0, m::cos(a)), mulc(b0, m::sin(a)));
        let b = cross3(out, t);
        let k = sz * (0.85 + r.f() * 0.3);
        self.card(o, mulc(t, k), mulc(b, k), tile, shade, centre, r, 0.8);
        if n > 1 {
            self.card(add3(o, mulc(out, -0.15 * k)), mulc(t, k), mulc(out, k * 0.8), tile, shade, centre, r, 0.8);
        }
        if n > 2 {
            self.card(add3(o, mulc(out, -0.15 * k)), mulc(b, k), mulc(out, k * 0.8), tile, shade, centre, r, 0.8);
        }
    }

    /// `geometry()`: the seven attributes as `Float32BufferAttribute`s, the bounding sphere computed.
    pub fn geometry(&self) -> BufferGeometry {
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&self.p, 3));
        g.set_attribute("normal", BufferAttribute::from_f64(&self.n, 3));
        g.set_attribute("color", BufferAttribute::from_f64(&self.c, 3));
        g.set_attribute("aSway", BufferAttribute::from_f64(&self.s, 1));
        g.set_attribute("aLeaf", BufferAttribute::from_f64(&self.l, 1));
        g.set_attribute("aLUv", BufferAttribute::from_f64(&self.uv, 2));
        g.set_attribute("aCard", BufferAttribute::from_f64(&self.k, 1));
        g.compute_bounding_sphere();
        g
    }

    /// `tris`.
    pub fn tris(&self) -> usize {
        self.p.len() / 9
    }

    /// `trunk(a, b, r0, r1, seg, col)`: a tapered trunk (or branch) from a to b, `seg` sides.
    pub fn trunk(&mut self, a: V3, b: V3, r0: f64, r1: f64, seg: usize, col: V3) {
        let d = norm3(sub3(b, a));
        let up = if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = norm3(cross3(d, up));
        let w = cross3(d, u);
        let segf = seg as f64;
        let ring = |o: V3, r: f64, i: usize| -> V3 {
            let t = i as f64 / segf * PI * 2.0;
            let cs = m::cos(t);
            let sn = m::sin(t);
            [o[0] + (u[0] * cs + w[0] * sn) * r, o[1] + (u[1] * cs + w[1] * sn) * r, o[2] + (u[2] * cs + w[2] * sn) * r]
        };
        for i in 0..seg {
            let p0 = ring(a, r0, i);
            let p1 = ring(a, r0, i + 1);
            let q0 = ring(b, r1, i);
            let q1 = ring(b, r1, i + 1);
            let n0 = norm3(sub3(p0, a));
            let n1 = norm3(sub3(p1, a));
            let dark = mulc(col, 0.8);
            self.tri(p0, q0, p1, Some(col), Some([n0, n0, n1]), 0.8, 0.0, Some([dark, col, dark]), None);
            self.tri(p1, q0, q1, Some(col), Some([n1, n0, n1]), 0.8, 0.0, Some([dark, col, col]), None);
        }
    }

    /// `clump(o, rx, ry, rz, col, r, centre, axisR, oct = false)`: a jittered icosahedron (or octahedron) of foliage.
    pub fn clump(
        &mut self,
        o: V3,
        rx: f64,
        ry: f64,
        rz: f64,
        col: V3,
        r: &mut Prng,
        centre: V3,
        axis_r: f64,
        oct: bool,
    ) {
        let v = jittered(r, oct, |x, y, z, r| {
            let j = 0.78 + r.f() * 0.4;
            [o[0] + x * rx * j, o[1] + y * ry * (if y < 0.0 { 0.85 } else { 1.0 }) * j, o[2] + z * rz * j]
        });
        let shade_of = |v: V3, r: &mut Prng| -> V3 {
            let rad = m::min(1.0, m::hypot2(v[0], v[2]) / axis_r);
            let below = m::max(0.0, m::min(1.0, (o[1] - v[1]) / ry));
            let core = m::min(1.0, m::hypot3(v[0] - centre[0], (v[1] - centre[1]) * 1.2, v[2] - centre[2]) / axis_r);
            mulc(col, (0.55 + 0.45 * rad) * (0.45 + 0.55 * core) * (1.0 - 0.3 * below) * (0.9 + r.f() * 0.2))
        };
        for i in (0..v.len()).step_by(3) {
            let t = [v[i], v[i + 1], v[i + 2]];
            let nr = t.map(|p| norm3(mixc(norm3(sub3(p, o)), norm3(sub3(p, centre)), 0.55)));
            let cols = [shade_of(t[0], r), shade_of(t[1], r), shade_of(t[2], r)];
            self.tri(t[0], t[1], t[2], Some(col), Some(nr), 0.85, 1.0, Some(cols), None);
        }
    }

    /// `crown(C, A, n, k, P, r, oct = false)`: n clumps on an ellipsoid shell plus a core clump (the lite crowns).
    pub fn crown(&mut self, c: V3, a: V3, n: usize, k: f64, p: &Pal, r: &mut Prng, oct: bool) {
        let ga = PI * (3.0 - 5f64.sqrt());
        let ax = m::max(a[0], a[2]);
        self.clump(c, a[0] * 0.62, a[1] * 0.6, a[2] * 0.62, mulc(p.leaf, 0.8), r, c, ax, oct);
        for i in 0..n {
            let y = 1.0 - (i as f64 + 0.5) / n as f64 * 1.55;
            let rad = m::max(0.0, 1.0 - y * y).sqrt();
            let th = i as f64 * ga + r.f() * 0.6;
            let d = 0.55 + r.f() * 0.2;
            let o = [c[0] + m::cos(th) * rad * a[0] * d, c[1] + y * a[1] * d, c[2] + m::sin(th) * rad * a[2] * d];
            let rr = a[0] * k * (0.8 + r.f() * 0.4);
            let ry = rr * (0.75 + r.f() * 0.25);
            let rz = rr * (0.85 + r.f() * 0.3);
            let col = mixc(p.leaf, p.leaf2, m::max(0.0, m::min(1.0, 0.5 + y * 0.5 + (r.f() - 0.5) * 0.4)));
            self.clump(o, rr, ry, rz, col, r, c, ax, oct);
        }
    }

    /// `cardCrown(C, A, n, szK, P, r, tile, opts)`: a crown of leaf clusters on an ellipsoid shell round C.
    pub fn card_crown(&mut self, c: V3, a: V3, n: usize, sz_k: f64, p: &Pal, r: &mut Prng, tile: f64, o: CrownOpts) {
        let ga = PI * (3.0 - 5f64.sqrt());
        let ax = m::max(a[0], a[2]);
        if o.hull > 0.0 {
            self.clump(c, a[0] * o.hull, a[1] * o.hull * 0.92, a[2] * o.hull, mulc(p.leaf, 1.45), r, c, ax, o.hull_oct);
        }
        for j in 0..o.inner {
            let th = j as f64 / o.inner as f64 * PI * 2.0 + r.f();
            let y = (r.f() - 0.5) * 0.6;
            let d = 0.28 + r.f() * 0.15;
            let dir = norm3([m::cos(th), y, m::sin(th)]);
            let oo = [c[0] + dir[0] * a[0] * d, c[1] + dir[1] * a[1] * d, c[2] + dir[2] * a[2] * d];
            let col = mulc(p.leaf, 0.7);
            let shade = move |_: V3, r: &mut Prng| mulc(col, 0.85 + r.f() * 0.3);
            self.cluster(oo, dir, ax * sz_k * 0.95, tile, &shade, c, r, 3);
        }
        for i in 0..n {
            let y = 1.0 - (i as f64 + 0.5) / n as f64 * (1.6 - o.top * 0.75);
            let rad = m::max(0.0, 1.0 - y * y).sqrt();
            let th = i as f64 * ga + r.f() * 0.7;
            let d = 0.72 + r.f() * 0.2;
            let dir = [m::cos(th) * rad, y, m::sin(th) * rad];
            let oo = [c[0] + dir[0] * a[0] * d, c[1] + dir[1] * a[1] * d, c[2] + dir[2] * a[2] * d];
            let out = norm3([dir[0] / a[0], dir[1] / a[1], dir[2] / a[2]]);
            let col = mixc(p.leaf, p.leaf2, m::max(0.0, m::min(1.0, 0.45 + y * 0.45 + (r.f() - 0.5) * 0.5)));
            let shade = move |v: V3, r: &mut Prng| {
                let q = [(v[0] - c[0]) / a[0], (v[1] - c[1]) / a[1], (v[2] - c[2]) / a[2]];
                let rr = m::min(1.2, m::hypot3(q[0], q[1], q[2]));
                mulc(
                    col,
                    (0.42 + 0.58 * m::min(1.0, rr))
                        * (0.78 + 0.22 * m::max(-1.0, m::min(1.0, q[1])))
                        * (0.92 + r.f() * 0.16),
                )
            };
            self.cluster(oo, out, ax * sz_k, tile, &shade, c, r, o.per);
        }
    }

    /// `fringe(y0, h, R, seg, col, r, droop)`: the fir's drooping branch sprays round one tier.
    pub fn fringe(&mut self, y0: f64, h: f64, rr: f64, seg: usize, col: V3, r: &mut Prng, droop: f64) {
        let ph = r.f() * PI * 2.0;
        let centre = [0.0, y0 + h * 0.25, 0.0];
        for i in 0..seg {
            let t = ph + (i as f64 + 0.5 + (r.f() - 0.5) * 0.4) / seg as f64 * PI * 2.0;
            let c = m::cos(t);
            let sn = m::sin(t);
            let l = rr * (1.0 + r.f() * 0.25);
            let lift = (i % 2) as f64 * h * 0.22;
            let a = [c * rr * 0.15, y0 + h * 0.18 + lift, sn * rr * 0.15];
            let b = [c * l, y0 + lift * 0.6 - droop * h * (0.7 + r.f() * 0.5), sn * l];
            let o = mulc(add3(a, b), 0.5);
            let v = mulc(sub3(b, a), 0.5);
            let roll = (r.f() - 0.5) * 1.3;
            let w = rr * (0.4 + r.f() * 0.12);
            let side = [-sn, 0.0, c];
            let u = mulc(norm3(add3(mulc(side, m::cos(roll)), [0.0, m::sin(roll), 0.0])), w);
            let shade = move |v: V3, r: &mut Prng| {
                mulc(col, (0.5 + 0.5 * m::min(1.0, m::hypot2(v[0], v[2]) / rr)) * (0.9 + r.f() * 0.2))
            };
            self.card(o, u, v, 2.0, &shade, centre, r, 0.7);
        }
    }

    /// `tier(y0, h, R, seg, col, r, under = true, droop = 0.35)`: one conifer tier, a star-shaped skirt.
    pub fn tier(&mut self, y0: f64, h: f64, rr: f64, seg: usize, col: V3, r: &mut Prng, under: bool, droop: f64) {
        let ax = (r.f() - 0.5) * rr * 0.25;
        let az = (r.f() - 0.5) * rr * 0.25;
        let apex = [ax, y0 + h, az];
        let mut ring: Vec<V3> = Vec::with_capacity(seg * 2);
        let ph = r.f() * PI * 2.0;
        for i in 0..seg * 2 {
            let t = ph + i as f64 / (seg * 2) as f64 * PI * 2.0;
            let tip = i % 2 == 0;
            let k = rr * (if tip { 0.88 + r.f() * 0.3 } else { 0.55 + r.f() * 0.1 });
            let y = y0 + (if tip { -droop * h * (0.6 + r.f() * 0.6) } else { h * 0.12 });
            ring.push([m::cos(t) * k, y, m::sin(t) * k]);
        }
        let top = mulc(col, 1.08);
        let skirt = mulc(col, 0.72);
        let inner = mulc(col, 0.42);
        let n_of = |v: V3| norm3([v[0], (v[1] - y0) * 0.6 + rr * 0.6, v[2]]);
        for i in 0..ring.len() {
            let a = ring[i];
            let b = ring[(i + 1) % ring.len()];
            let odd = i % 2 == 1;
            self.tri(
                apex,
                b,
                a,
                Some(col),
                Some([norm3([0.0, 1.0, 0.0]), n_of(b), n_of(a)]),
                0.75,
                1.0,
                Some([top, if odd { skirt } else { col }, if odd { col } else { skirt }]),
                None,
            );
            if under {
                let c = [0.0, y0 + h * 0.05, 0.0];
                self.tri(
                    c,
                    a,
                    b,
                    Some(inner),
                    Some([[0.0, -1.0, 0.0], norm3([a[0], -0.3, a[2]]), norm3([b[0], -0.3, b[2]])]),
                    0.6,
                    1.0,
                    Some([inner, mulc(skirt, 0.8), mulc(skirt, 0.8)]),
                    None,
                );
            }
        }
    }
}

/// The corners of a unit icosahedron (detail 0, 20 triangles) or octahedron (8), non-indexed, each corner moved by
/// `place(x, y, z, r)` once: shared corners (the same `toFixed(3)` key) move the same way, so there are no cracks.
fn jittered(r: &mut Prng, oct: bool, mut place: impl FnMut(f64, f64, f64, &mut Prng) -> V3) -> Vec<V3> {
    let base = if oct { octahedron_geometry(1.0, 0) } else { icosahedron_geometry(1.0, 0) };
    let p = base.position();
    let mut seen: HashMap<String, V3> = HashMap::new();
    let mut v = Vec::with_capacity(p.count());
    for i in 0..p.count() {
        let (x, y, z) = (p.get_x(i), p.get_y(i), p.get_z(i));
        let k = format!("{},{},{}", to_fixed(x, 3), to_fixed(y, 3), to_fixed(z, 3));
        let pt = match seen.get(&k) {
            Some(q) => *q,
            None => {
                let q = place(x, y, z, r);
                seen.insert(k, q);
                q
            }
        };
        v.push(pt);
    }
    v
}

// ------------------------------------------------------------------------------------------------- species

/// A species palette (linear): leaf, leaf variation, trunk.
#[derive(Clone, Copy, Debug)]
pub struct Pal {
    pub leaf: V3,
    pub leaf2: V3,
    pub trunk: V3,
}

/// `PAL[kind]` (sRGB hex -> linear).
pub fn pal(kind: u8) -> Pal {
    let (a, b, c) = match kind {
        FIR => (0x2b4a2c, 0x3a5f37, 0x5c4a3b),
        PINE => (0x45652f, 0x587540, 0x80604a),
        BROAD => (0x4b7330, 0x668a39, 0x736a5e),
        _ => (0x5a7438, 0x74804a, 0x5a4a3a),
    };
    Pal { leaf: lin(a), leaf2: lin(b), trunk: lin(c) }
}

/// A tree mesh's level: detail (leaf cards, near), mid (a few cards over a hull, to the world's near radius), lite
/// (the clump crowns: the zone's far set; the mid set of a tier with `liteMid`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Detail,
    Mid,
    Lite,
}

/// `treeGeo(kind, level)`: one species at one level, built to the old cone's unit size (5 m tall, 1.3 m radius at
/// scale 1; the scrub ~1.2 m tall).
pub fn tree_geo(kind: u8, level: Level) -> Builder {
    let mut b = Builder::new();
    let detail = level == Level::Detail;
    let mut r = Prng::new(kind as i32 * 101 + if detail { 7 } else { 3 });
    let p = pal(kind);
    if level == Level::Lite {
        tree_geo_lite(kind, &mut b, &mut r, &p);
        return b;
    }
    if kind == FIR {
        b.trunk([0.0, -0.4, 0.0], [0.0, 4.6, 0.0], 0.17, 0.05, if detail { 6 } else { 4 }, p.trunk);
        let n = if detail { 5 } else { 3 };
        let seg = 5;
        for k in 0..n {
            let f = k as f64 / n as f64;
            let y0 = 0.9 + f * 3.2;
            let rr = 1.75 * (1.0 - f * 0.78);
            let h = 1.25 + (1.0 - f) * 0.5;
            let col = mixc(p.leaf, p.leaf2, f * 0.7);
            let hh = h + if k == n - 1 { 0.6 } else { 0.0 };
            b.tier(y0, hh, rr * 0.7, seg, mulc(col, 0.62), &mut r, false, if detail { 0.3 } else { 0.22 });
            b.fringe(y0, h, rr, if detail { 10 } else { 6 }, col, &mut r, if detail { 0.42 } else { 0.3 });
            if detail && k == n - 1 {
                b.fringe(y0 + h * 0.55, h * 0.6, rr * 0.55, 4, col, &mut r, 0.2);
            }
        }
    } else if kind == PINE {
        let top = [0.22, 4.4, 0.08];
        b.trunk([0.0, -0.4, 0.0], [0.12, 2.2, 0.0], 0.17, 0.12, if detail { 6 } else { 4 }, p.trunk);
        b.trunk([0.12, 2.2, 0.0], top, 0.12, 0.06, if detail { 6 } else { 4 }, p.trunk);
        if detail {
            b.trunk([0.15, 3.0, 0.0], [-0.75, 3.95, 0.5], 0.07, 0.03, 4, p.trunk);
            b.trunk([0.18, 3.2, 0.0], [0.95, 4.05, -0.5], 0.07, 0.03, 4, p.trunk);
            b.trunk([0.2, 3.6, 0.05], [0.1, 4.3, 0.95], 0.05, 0.03, 3, p.trunk);
        }
        b.card_crown(
            [0.18, 4.6, 0.04],
            [1.55, 1.0, 1.45],
            if detail { 10 } else { 5 },
            if detail { 0.56 } else { 0.76 },
            &p,
            &mut r,
            1.0,
            CrownOpts {
                top: 0.55,
                hull_oct: !detail,
                hull: if detail { 0.0 } else { 0.3 },
                inner: if detail { 2 } else { 0 },
                per: if detail { 3 } else { 2 },
            },
        );
    } else if kind == BROAD {
        b.trunk([0.0, -0.4, 0.0], [0.0, 1.9, 0.0], 0.22, 0.16, if detail { 6 } else { 4 }, p.trunk);
        if detail {
            b.trunk([0.0, 1.7, 0.0], [-0.7, 3.0, 0.35], 0.1, 0.05, 4, p.trunk);
            b.trunk([0.0, 1.7, 0.0], [0.7, 3.1, -0.3], 0.1, 0.05, 4, p.trunk);
        }
        b.card_crown(
            [0.0, 3.4, 0.0],
            [2.05, 1.7, 1.95],
            if detail { 12 } else { 6 },
            if detail { 0.55 } else { 0.76 },
            &p,
            &mut r,
            0.0,
            CrownOpts {
                hull_oct: !detail,
                hull: if detail { 0.0 } else { 0.46 },
                inner: if detail { 3 } else { 0 },
                per: if detail { 3 } else { 2 },
                ..CrownOpts::default()
            },
        );
    } else {
        b.card_crown(
            [0.0, 0.42, 0.0],
            [0.95, 0.55, 0.9],
            if detail { 7 } else { 3 },
            if detail { 0.55 } else { 0.8 },
            &p,
            &mut r,
            0.0,
            CrownOpts { top: 0.35, hull_oct: true, per: if detail { 3 } else { 2 }, ..CrownOpts::default() },
        );
    }
    b
}

/// `treeGeoLite(kind, B, r, P)`: the depth-nature clump crowns (octahedra).
fn tree_geo_lite(kind: u8, b: &mut Builder, r: &mut Prng, p: &Pal) {
    if kind == FIR {
        b.trunk([0.0, -0.4, 0.0], [0.0, 4.6, 0.0], 0.17, 0.05, 4, p.trunk);
        for k in 0..3 {
            let f = k as f64 / 3.0;
            let y0 = 0.9 + f * 3.2;
            let rr = 1.75 * (1.0 - f * 0.78);
            let h = 1.25 + (1.0 - f) * 0.5;
            b.tier(y0, h + if k == 2 { 0.6 } else { 0.0 }, rr, 5, mixc(p.leaf, p.leaf2, f * 0.7), r, false, 0.25);
        }
    } else if kind == PINE {
        b.trunk([0.0, -0.4, 0.0], [0.12, 2.2, 0.0], 0.17, 0.12, 4, p.trunk);
        b.trunk([0.12, 2.2, 0.0], [0.22, 4.4, 0.08], 0.12, 0.06, 4, p.trunk);
        b.crown([0.18, 4.6, 0.04], [1.55, 1.0, 1.45], 3, 0.66, p, r, true);
    } else if kind == BROAD {
        b.trunk([0.0, -0.4, 0.0], [0.0, 1.9, 0.0], 0.22, 0.16, 4, p.trunk);
        b.crown([0.0, 3.4, 0.0], [2.05, 1.7, 1.95], 3, 0.62, p, r, true);
    } else {
        for (i, [x, y, z, rr, ry]) in [[0.0, 0.5, 0.0, 0.9, 0.6], [0.4, 0.3, 0.4, 0.55, 0.4]].into_iter().enumerate() {
            b.clump([x, y, z], rr, ry, rr, mixc(p.leaf, p.leaf2, i as f64 / 3.0), r, [0.0, 0.3, 0.0], 0.9, true);
        }
    }
}

/// `tuftGeo(r)`: a grass tuft of 10 blades (normals up: they light like the ground). Draws the 15 values of the 3
/// dropped blades after, so the rocks built next from the same stream keep their shapes.
pub fn tuft_geo(r: &mut Prng) -> Builder {
    let mut b = Builder::new();
    let n = 10;
    let g0 = [1.0, 1.0, 1.0];
    for i in 0..n {
        let a = i as f64 / n as f64 * PI * 2.0 + r.f() * 0.6;
        let rr = 0.06 + r.f() * 0.12;
        let x = m::cos(a) * rr;
        let z = m::sin(a) * rr;
        let h = 0.28 + r.f() * 0.4;
        let w = 0.026 + r.f() * 0.018;
        let lean = 0.12 + r.f() * 0.22;
        let tx = x + m::cos(a) * lean;
        let tz = z + m::sin(a) * lean;
        let px = -m::sin(a) * w;
        let pz = m::cos(a) * w;
        let up = [m::cos(a) * 0.35, 1.0, m::sin(a) * 0.35];
        let root = [0.42, 0.46, 0.4];
        let tip = [1.5, 1.42, 0.95];
        let a0 = [x - px, 0.0, z - pz];
        let a1 = [x + px, 0.0, z + pz];
        let m0 = [x + (tx - x) * 0.45 - px * 0.7, h * 0.5, z + (tz - z) * 0.45 - pz * 0.7];
        let m1 = [x + (tx - x) * 0.45 + px * 0.7, h * 0.5, z + (tz - z) * 0.45 + pz * 0.7];
        let t = [tx, h, tz];
        let mid = [0.95, 0.98, 0.85];
        b.tri(a0, a1, m1, Some(g0), Some([up, up, up]), 1.0, 1.0, Some([root, root, mid]), None);
        b.tri(a0, m1, m0, Some(g0), Some([up, up, up]), 1.0, 1.0, Some([root, mid, mid]), None);
        b.tri(m0, m1, t, Some(g0), Some([up, up, up]), 1.0, 1.0, Some([mid, mid, tip]), None);
    }
    for _ in 0..15 {
        r.f();
    }
    b
}

/// `rockGeo(r, oct = false)`: a flattened faceted boulder (icosahedron) or a pebble (octahedron); grey vertex colours
/// lighter on top; no sway.
pub fn rock_geo(r: &mut Prng, oct: bool) -> Builder {
    let mut b = Builder::new();
    let v = jittered(r, oct, |x, y, z, r| {
        let j = 0.75 + r.f() * 0.5;
        [x * j * 1.1, y * j * 0.8, z * j * 0.95]
    });
    for i in (0..v.len()).step_by(3) {
        let t = [v[i], v[i + 1], v[i + 2]];
        let mut cols = [[0.0; 3]; 3];
        for (k, p) in t.iter().enumerate() {
            for c in 0..3 {
                cols[k][c] = 0.72 + 0.28 * clamp01(p[1] + 0.45) + (r.f() - 0.5) * 0.08;
            }
        }
        b.tri(t[0], t[1], t[2], Some([1.0, 1.0, 1.0]), None, 0.0, 0.0, Some(cols), None);
    }
    b.s = vec![0.0; b.s.len()];
    b
}

/// The four clutter meshes in the JS's build order: tuft, bush (the scrub's detail mesh), rock, stone, the tuft and
/// the rocks drawing from one generator (`prng(1980)`).
pub fn clutter_geos() -> [Builder; 4] {
    let mut r = Prng::new(1980);
    let tuft = tuft_geo(&mut r);
    let bush = tree_geo(SCRUB, Level::Detail);
    let rock = rock_geo(&mut r, false);
    let stone = rock_geo(&mut r, true);
    [tuft, bush, rock, stone]
}

// ------------------------------------------------------------------------------------------------- the leaf atlas

/// The leaf atlas texture's settings: 768 x 256 RGBA8, mipmapped (trilinear), linear magnification, anisotropy 4, no
/// colour space (RGB is a grey shade that multiplies the vertex colour, A the leaf mask), named
/// `RenderKit/nature-leaves`. Under Node the JS makes a 1 x 1 grey (200, 200, 200, 255) instead.
pub struct LeafAtlas {
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
    pub anisotropy: u32,
}
pub const LEAF_ATLAS: LeafAtlas = LeafAtlas { name: "RenderKit/nature-leaves", width: 768, height: 256, anisotropy: 4 };

/// `leafAtlas()`'s drawing on its 768 x 256 canvas (`ctx` of that size): 0 a broadleaf spray, 1 pine needle tufts, 2 a
/// fir branch spray (base at the top row, tip at the bottom), each from `prng(4242)` in the JS's order of calls.
pub fn draw_leaf_atlas(g: &mut Ctx2d) {
    let t = 256.0;
    let mut r = Prng::new(4242);
    let grey = |a: f64, b: f64, r: &mut Prng| -> String {
        let v = m::round(a + r.f() * (b - a));
        let s = js_num_str(v);
        format!("rgb({s},{s},{s})")
    };
    // 0: broadleaf
    g.save();
    g.translate(t / 2.0, t / 2.0);
    g.set_line_cap("round");
    for i in 0..9 {
        let a = i as f64 / 9.0 * PI * 2.0 + r.f() * 0.5;
        let l = 70.0 + r.f() * 35.0;
        let s = grey(70.0, 95.0, &mut r);
        g.set_stroke_style(&s);
        g.set_line_width(2.2);
        g.begin_path();
        g.move_to(0.0, 0.0);
        g.quadratic_curve_to(m::cos(a + 0.3) * l * 0.5, m::sin(a + 0.3) * l * 0.5, m::cos(a) * l, m::sin(a) * l);
        g.stroke();
    }
    for _ in 0..300 {
        let a = r.f() * PI * 2.0;
        let rad = 116.0 * r.f().sqrt();
        let edge = 0.74 + 0.16 * m::sin(a * 5.0 + 1.3) + 0.1 * m::sin(a * 11.0 + 0.4);
        if rad > 116.0 * edge {
            continue;
        }
        let x = m::cos(a) * rad;
        let y = m::sin(a) * rad;
        let l = 12.0 + r.f() * 9.0;
        let w = l * (0.4 + r.f() * 0.12);
        let rot = a + (r.f() - 0.5) * 1.6;
        let v = js_num_str(m::round(130.0 + r.f() * 110.0 - y * 0.15));
        g.set_fill_style(&format!("rgb({v},{v},{v})"));
        g.begin_path();
        g.ellipse(x, y, l / 2.0, w / 2.0, rot, 0.0, PI * 2.0);
        g.fill();
        g.set_stroke_style("rgba(255,255,255,0.18)");
        g.set_line_width(0.8);
        g.begin_path();
        g.move_to(x - m::cos(rot) * l * 0.4, y - m::sin(rot) * l * 0.4);
        g.line_to(x + m::cos(rot) * l * 0.4, y + m::sin(rot) * l * 0.4);
        g.stroke();
    }
    g.restore();
    // 1: pine needle tufts
    g.save();
    g.translate(t * 1.5, t / 2.0);
    g.set_line_cap("round");
    let mut tufts = Vec::with_capacity(9);
    for i in 0..9 {
        let a = i as f64 / 9.0 * PI * 2.0 + r.f();
        let d = if i != 0 { 38.0 + r.f() * 40.0 } else { 0.0 };
        tufts.push([m::cos(a) * d, m::sin(a) * d]);
    }
    for [x, y] in &tufts {
        let s = grey(70.0, 90.0, &mut r);
        g.set_stroke_style(&s);
        g.set_line_width(2.5);
        g.begin_path();
        g.move_to(0.0, 0.0);
        g.line_to(*x, *y);
        g.stroke();
    }
    for [x, y] in &tufts {
        for _ in 0..70 {
            let a = r.f() * PI * 2.0;
            let l = 22.0 + r.f() * 28.0;
            let s = grey(125.0, 235.0, &mut r);
            g.set_stroke_style(&s);
            g.set_line_width(1.3 + r.f() * 0.8);
            g.begin_path();
            g.move_to(*x, *y);
            g.line_to(x + m::cos(a) * l, y + m::sin(a) * l * 0.85);
            g.stroke();
        }
    }
    g.restore();
    // 2: fir branch spray (canvas y = v * T: base at the top row, tip at the bottom)
    g.save();
    g.translate(t * 2.5, 0.0);
    g.set_line_cap("round");
    let w_of = |tt: f64| 116.0 * m::pow(m::sin(PI * (0.12 + 0.88 * tt)), 0.7) * (1.0 - 0.5 * tt);
    let s = grey(70.0, 85.0, &mut r);
    g.set_stroke_style(&s);
    g.set_line_width(3.0);
    g.begin_path();
    g.move_to(0.0, 2.0);
    g.line_to(0.0, t - 6.0);
    g.stroke();
    let mut y = 8.0;
    while y < t - 10.0 {
        for sd in [-1.0, 1.0] {
            let tt = y / t;
            let w = w_of(tt) * (0.8 + r.f() * 0.25);
            let ex = sd * w;
            let ey = y + w * 0.55;
            let s = grey(75.0, 95.0, &mut r);
            g.set_stroke_style(&s);
            g.set_line_width(1.6);
            g.begin_path();
            g.move_to(0.0, y);
            g.line_to(ex, m::min(t - 2.0, ey));
            g.stroke();
            let mut k = 0.05;
            while k < 1.0 {
                let px = ex * k;
                let py = y + (ey - y) * k;
                for q in [-1.0, 1.0] {
                    let a = m::atan2(ey - y, ex) + q * (0.8 + r.f() * 0.5);
                    let l = 9.0 + r.f() * 7.0;
                    let s = grey(120.0, 230.0, &mut r);
                    g.set_stroke_style(&s);
                    g.set_line_width(1.9);
                    g.begin_path();
                    g.move_to(px, py);
                    g.line_to(px + m::cos(a) * l, m::min(t - 1.0, py + m::sin(a) * l));
                    g.stroke();
                }
                k += 0.06;
            }
        }
        y += 9.0 + r.f() * 5.0;
    }
    g.restore();
}

/// The pass `leafAtlas()` makes over the rasterised pixels (RGBA8): a texel with alpha under 8 becomes (170, 170, 170, 0),
/// so the mip chain does not darken the leaves' edges.
pub fn leaf_atlas_finish(d: &mut [u8]) {
    for px in d.as_chunks_mut::<4>().0.iter_mut() {
        if px[3] < 8 {
            px[0] = 170;
            px[1] = 170;
            px[2] = 170;
            px[3] = 0;
        }
    }
}

// ------------------------------------------------------------------------------------------------- materials

/// `natureMaterial`'s and the depth material's `kind`: the screen-door LOD band it draws, or the clutter (which
/// shrinks into the ground with distance instead).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatKind {
    Detail,
    Mid,
    Far,
    Clutter,
}

impl MatKind {
    pub fn name(self) -> &'static str {
        match self {
            MatKind::Detail => "detail",
            MatKind::Mid => "mid",
            MatKind::Far => "far",
            MatKind::Clutter => "clutter",
        }
    }
}

fn side_num(s: Side) -> u8 {
    match s {
        Side::Front => 0,
        Side::Back => 1,
        Side::Double => 2,
    }
}

/// `natureMaterial({ kind, fog, uTime, shared, side, gain })`: a MeshLambertMaterial with vertex colours, alpha to
/// coverage on (the leaf cards' edges), the program cache key `rknature-<kind>[F]<side>` first in `patches`, then the
/// patches by name: `natureVertex:<kind>` (the instance transform, the wind, the clutter's shrink:
/// natureshader.rs), `natureColor` (vColor *= aC * uNatGain), `natureDoor:<kind>` (the LOD masks), `natureCards`
/// (the leaf atlas mask and shade), `natureLeaf` (mottling and translucency), `fogOfWar` with the fog, and
/// `bothFacesLit` when double-sided (the face direction is not applied to the normal; the solid parts skip back faces).
/// `extra`: `gain` (the uNatGain uniform), `alphaToCoverage`.
pub fn nature_material(kind: MatKind, fog: bool, side: Side, gain: f64) -> Material {
    let key = format!("rknature-{}{}{}", kind.name(), if fog { "F" } else { "" }, side_num(side));
    nature_material_keyed(key, kind, fog, side, gain)
}

fn nature_material_keyed(key: String, kind: MatKind, fog: bool, side: Side, gain: f64) -> Material {
    let mut patches = vec![key, format!("natureVertex:{}", kind.name()), "natureColor".into()];
    if kind != MatKind::Clutter {
        patches.push(format!("natureDoor:{}", kind.name()));
    }
    patches.push("natureCards".into());
    patches.push("natureLeaf".into());
    if fog {
        patches.push("fogOfWar".into());
    }
    if side == Side::Double {
        patches.push("bothFacesLit".into());
    }
    Material {
        kind: MaterialKind::Lambert,
        vertex_colors: true,
        side,
        patches,
        extra: vec![("gain".into(), js_num_str(gain)), ("alphaToCoverage".into(), "true".into())],
        ..Material::default()
    }
}

/// The clutter's grass material (`createClutter` `grassMat`): `natureMaterial({ kind: 'clutter', side: DoubleSide, gain:
/// 1.9 })` with its key replaced by `rknature-grass[F]` and two more patches: `bothFacesLit` (a blade's both faces
/// light as the ground does) and `grassColor` (the tuft takes the terrain's own grass colour at its root: with the
/// RenderKit terrain on, the game's default, `pow(rtGrassMean(aP.xz, aP.y), 2.2) * aC * uNatGain * (.78 + .44 *
/// fract(aR.w * 13.7))`; natureshader.rs).
pub fn grass_material(fog: bool) -> Material {
    let mut mm = nature_material_keyed(
        format!("rknature-grass{}", if fog { "F" } else { "" }),
        MatKind::Clutter,
        fog,
        Side::Double,
        1.9,
    );
    mm.patches.push("grassColor".into());
    mm
}

/// `depthMaterial(shared, kind)`: the shadow-map pass of a set (a MeshDepthMaterial, RGBA depth packing, double
/// sided) with the same instance transform; the cards are cut by the atlas mask except at `mid` (whole quads).
#[derive(Clone, Debug, PartialEq)]
pub struct DepthMaterial {
    pub key: String,
    pub kind: MatKind,
    pub side: Side,
    /// `THREE.RGBADepthPacking`.
    pub rgba_packing: bool,
    /// The cards alpha-tested against the atlas (`texture2D(uLeafTex, vLUv).a < .5` discards).
    pub card_test: bool,
}

pub fn depth_material(kind: MatKind) -> DepthMaterial {
    DepthMaterial {
        key: format!("rknature-depth-{}", kind.name()),
        kind,
        side: Side::Double,
        rgba_packing: true,
        card_test: kind != MatKind::Mid,
    }
}

// ------------------------------------------------------------------------------------------------- as models

/// The forest's scene objects (`createForest`): the group `rk-nature-forest` with its 16 instanced meshes in the JS's
/// order (levels detail, mid, lite, far; kinds fir, pine, broad, scrub), one material per level shared by its 4
/// meshes (the far level draws the lite meshes). The instances are not part of the model: they change as the camera
/// moves ([`crate::natureplace::Forest`]). `extra` on each material names its depth material (`depth`) and the shadow
/// role (`rkShadow`: 'receive' for the far level, 'both' otherwise; the meshes cast through the depth material).
pub fn forest_model(fog: bool) -> (ngc_geo::Model, [[ngc_core::three::ObjId; 4]; 4]) {
    let mut md = ngc_geo::Model::new();
    md.graph[md.root].name = "rk-nature-forest".into();
    let mut ids = [[md.root; 4]; 4];
    for (li, (lvl, kind, level)) in [
        ("detail", MatKind::Detail, Level::Detail),
        ("mid", MatKind::Mid, Level::Mid),
        ("lite", MatKind::Mid, Level::Lite),
        ("far", MatKind::Far, Level::Lite),
    ]
    .into_iter()
    .enumerate()
    {
        let side = if li < 2 { Side::Double } else { Side::Front };
        let mut mat = nature_material(kind, fog, side, 1.4);
        mat.key = format!("nature-{lvl}");
        mat.extra.push(("depth".into(), depth_material(kind).key));
        mat.extra.push(("rkShadow".into(), if lvl == "far" { "receive" } else { "both" }.into()));
        let key = md.add_material(mat);
        for k in [FIR, PINE, BROAD, SCRUB] {
            ids[li][k as usize] = md.add_mesh(md.root, "", tree_geo(k, level).geometry(), &key);
        }
    }
    (md, ids)
}

/// The clutter's scene objects (`createClutter`): the group `rk-nature-clutter` with the tuft, bush, rock and stone
/// meshes; the rock and the stone share one material (as in the JS). Shadow roles: rock and bush 'both', grass and
/// stones 'receive'.
pub fn clutter_model(fog: bool) -> (ngc_geo::Model, [ngc_core::three::ObjId; 4]) {
    let mut md = ngc_geo::Model::new();
    md.graph[md.root].name = "rk-nature-clutter".into();
    let geos = clutter_geos();
    let depth = depth_material(MatKind::Clutter).key;
    let keyed = |mut m: Material, key: &str, shadow: &str| {
        m.key = key.into();
        m.extra.push(("depth".into(), depth.clone()));
        m.extra.push(("rkShadow".into(), shadow.into()));
        m
    };
    let grass = md.add_material(keyed(grass_material(fog), "nature-grass", "receive"));
    let bush = md.add_material(keyed(nature_material(MatKind::Clutter, fog, Side::Double, 1.4), "nature-bush", "both"));
    let rock = md.add_material(keyed(nature_material(MatKind::Clutter, fog, Side::Front, 1.5), "nature-rock", "both"));
    let keys = [grass, bush, rock.clone(), rock];
    let mut ids = [md.root; 4];
    for (i, g) in geos.iter().enumerate() {
        ids[i] = md.add_mesh(md.root, "", g.geometry(), &keys[i]);
    }
    (md, ids)
}
