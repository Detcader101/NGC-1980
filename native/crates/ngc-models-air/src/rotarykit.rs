//! `game/js/units/air/rotary/modelkit.js`: the geometry helpers of the rotary models (CH-46, MV-22, RW-3 WASP), what
//! of them `ngc_geo::airkit` (meshkit.js) does not already have. The same ones are taken from there: `soup`, `slab`,
//! `merge`, `cylZ`, `boxG` (the code is the same, line for line). Here: `geom` (no inside-out fix), the rotary `loft`
//! (its own winding, holes, a cap at either end), `cylX`, `cylY`, `sphG`, `rodG`, `bucket`, the rounded-rectangle
//! rings `rr` / `full` / `QH` / `shift`, `ringGeo`, the materials `M` (meshkit's `M`: the legacy shininess differs,
//! RenderKit strips it) and `B`, and the canvas `decal` / `sideDecal` (the texture by its cache key; the drawing is the
//! renderer's: [`CanvasTex`]).

use crate::meshkit::{self as k, CanvasTex};
use ngc_core::jsmath as m;
use ngc_core::three::{Euler, Matrix4, ObjId, Order, Quaternion, Vector3};
use ngc_geo::gamemats::{self as gm, Opts};
use ngc_geo::primitives::{
    BoxParams, CylinderParams, box_geometry_with, cylinder_geometry_with, plane_geometry, sphere_geometry,
};
use ngc_geo::{Blending, BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

pub use ngc_geo::airkit::{box_g, cyl_z, merge, slab, soup};

/// `clamp(v, a, b)`: `Math.min(b, Math.max(a, v))`
pub fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}

/// `smooth`: `THREE.MathUtils.smoothstep`
pub fn smooth(x: f64, a: f64, b: f64) -> f64 {
    ngc_core::three::math_utils::smoothstep(x, a, b)
}

/// `geom(pos, groups)`: positions (to `f32`), the groups, flat normals.
pub fn geom(pos: &[f64], groups: &[(usize, usize, usize)]) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    for &(s, n, mi) in groups {
        g.add_group(s, n, mi);
    }
    g.compute_vertex_normals();
    g
}

/// `loft(rings, matFn = () => 0, capA = -1, capB = -1)`: a skin through rings (open polylines of equal length);
/// `mat_fn(r, k)` gives the material index of each quad, `-1` a hole; a fan over the first ring (`cap_a`) and over the
/// last (`cap_b`) when >= 0. One group per material index, ascending.
pub fn loft(rings: &[Vec<[f64; 3]>], mat_fn: impl Fn(usize, usize) -> i32, cap_a: i32, cap_b: i32) -> BufferGeometry {
    let mut buckets: Vec<Option<Vec<f64>>> = Vec::new();
    let mut put = |mi: i32, pts: &[[f64; 3]]| {
        let mi = mi as usize;
        if buckets.len() <= mi {
            buckets.resize(mi + 1, None);
        }
        let b = buckets[mi].get_or_insert_with(Vec::new);
        for p in pts {
            b.extend_from_slice(p);
        }
    };
    for r in 0..rings.len().saturating_sub(1) {
        for kk in 0..rings[r].len().saturating_sub(1) {
            let mi = mat_fn(r, kk);
            if mi < 0 {
                continue;
            }
            let (a, b, c, d) = (rings[r][kk], rings[r][kk + 1], rings[r + 1][kk + 1], rings[r + 1][kk]);
            put(mi, &[a, c, b]);
            put(mi, &[a, d, c]);
        }
    }
    let mut fan = |rr: &Vec<[f64; 3]>, mi: i32, front: bool| {
        let len = rr.len() as f64;
        let mut c = [0.0; 3];
        for p in rr {
            c = [c[0] + p[0] / len, c[1] + p[1] / len, c[2] + p[2] / len];
        }
        for kk in 0..rr.len().saturating_sub(1) {
            if front {
                put(mi, &[rr[kk], rr[kk + 1], c]);
            } else {
                put(mi, &[rr[kk], c, rr[kk + 1]]);
            }
        }
    };
    if cap_a >= 0 {
        fan(&rings[0], cap_a, true);
    }
    if cap_b >= 0 {
        fan(&rings[rings.len() - 1], cap_b, false);
    }
    let mut pos: Vec<f64> = Vec::new();
    let mut groups = Vec::new();
    for (mi, b) in buckets.iter().enumerate() {
        if let Some(b) = b {
            groups.push((pos.len() / 3, b.len() / 3, mi));
            pos.extend_from_slice(b);
        }
    }
    geom(&pos, &groups)
}

/// `new THREE.CylinderGeometry(rt, rb, h, seg, 1, open)`
pub fn cyl(rt: f64, rb: f64, h: f64, seg: f64, open: bool) -> BufferGeometry {
    cylinder_geometry_with(CylinderParams {
        radius_top: rt,
        radius_bottom: rb,
        height: h,
        radial_segments: seg,
        height_segments: 1.0,
        open_ended: open,
        ..Default::default()
    })
}

/// `cylX(r, len, seg = 10)`
pub fn cyl_x(r: f64, len: f64, seg: f64) -> BufferGeometry {
    let mut g = cyl(r, r, len, seg, false);
    g.rotate_z(PI / 2.0);
    g
}

/// `cylY(r0, r1, len, seg = 10, open = false)`: r0 bottom, r1 top.
pub fn cyl_y(r0: f64, r1: f64, len: f64, seg: f64, open: bool) -> BufferGeometry {
    cyl(r1, r0, len, seg, open)
}

/// `sphG(r, x, y, z, sx = 1, sy = 1, sz = 1, ws = 8, hs = 5)`
#[allow(clippy::too_many_arguments)]
pub fn sph_g(r: f64, x: f64, y: f64, z: f64, sx: f64, sy: f64, sz: f64, ws: f64, hs: f64) -> BufferGeometry {
    let mut g = sphere_geometry(r, ws, hs);
    g.scale(sx, sy, sz);
    g.translate(x, y, z);
    g
}

/// `sphG(r, x, y, z)` with the defaults.
pub fn sph(r: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    sph_g(r, x, y, z, 1.0, 1.0, 1.0, 8.0, 5.0)
}

/// `rodG(a, b, w, seg = 0)`: a box (seg 0) or a cylinder of width w between two points.
pub fn rod_g(a: [f64; 3], b: [f64; 3], w: f64, seg: f64) -> BufferGeometry {
    let a = Vector3::new(a[0], a[1], a[2]);
    let b = Vector3::new(b[0], b[1], b[2]);
    let d = b.sub(a);
    let l = d.length();
    let mut g = if seg != 0.0 {
        let mut c = cylinder_geometry_with(CylinderParams {
            radius_top: w / 2.0,
            radius_bottom: w / 2.0,
            height: l,
            radial_segments: seg,
            ..Default::default()
        });
        c.rotate_x(PI / 2.0);
        c
    } else {
        box_geometry_with(BoxParams { width: w, height: w, depth: l, ..Default::default() })
    };
    let q = Quaternion::from_unit_vectors(Vector3::new(0.0, 0.0, 1.0), d.normalize());
    g.apply_matrix4(&Matrix4::compose(a.add(b).multiply_scalar(0.5), q, Vector3::ONE));
    g
}

/// `bucket()`: static parts collected per material (in the order the materials first came), flushed into one mesh
/// each (`merge`).
#[derive(Default)]
pub struct Bucket {
    parts: Vec<(String, Vec<BufferGeometry>)>,
}

impl Bucket {
    pub fn new() -> Self {
        Bucket::default()
    }
    /// `add(geo, mat)`
    pub fn add(&mut self, geo: BufferGeometry, mat: &str) {
        match self.parts.iter_mut().find(|(k, _)| k == mat) {
            Some((_, v)) => v.push(geo),
            None => self.parts.push((mat.to_string(), vec![geo])),
        }
    }
    /// `flush(parent, name)`: the meshes, one per material.
    pub fn flush(&mut self, md: &mut Model, parent: ObjId, name: &str) -> Vec<ObjId> {
        let parts = std::mem::take(&mut self.parts);
        parts.into_iter().map(|(mat, mut geos)| k::mesh(md, merge(&mut geos), &mat, parent, name)).collect()
    }
}

/// `rr(z, top, bot, w, rt, rb, lv)`: a rounded-rectangle half profile at station z, top centre to keel (14 points
/// with three window lines).
pub fn rr(z: f64, top: f64, bot: f64, w: f64, rt: f64, rb: f64, lv: &[f64]) -> Vec<[f64; 3]> {
    let rb = m::min(m::min(rb, w), (top - bot) / 2.0);
    let rt = m::min(m::min(rt, w), top - bot - rb);
    let mut p: Vec<[f64; 2]> = vec![[0.0, top], [w - rt, top]];
    let (y_t, y_b) = (top - rt, bot + rb);
    for a in [0.3927, 0.7854, 1.1781] {
        p.push([w - rt + rt * m::sin(a), y_t + rt * m::cos(a)]);
    }
    p.push([w, y_t]);
    for &y in lv {
        p.push([w, clamp(y, y_b, y_t)]);
    }
    p.push([w, y_b]);
    for a in [1.0472, 0.5236] {
        p.push([w - rb + rb * m::sin(a), y_b - rb * m::cos(a)]);
    }
    p.push([w - rb, bot]);
    p.push([0.0, bot]);
    p.into_iter().map(|[x, y]| [x, y, z]).collect()
}

/// `full(h)`: the half profile and its mirror (27 points).
pub fn full(h: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut out = h.to_vec();
    for &[x, y, z] in h[..h.len() - 1].iter().rev() {
        out.push([-x, y, z]);
    }
    out
}

/// `QH(k)`: the quad of the half profile a quad of the full ring is (0 roof .. 12 belly).
pub fn qh(kk: usize) -> usize {
    if kk < 13 { kk } else { 25 - kk }
}

/// `shift(ring, dx, dy, dz)`
pub fn shift(ring: &[[f64; 3]], dx: f64, dy: f64, dz: f64) -> Vec<[f64; 3]> {
    ring.iter().map(|&[x, y, z]| [x + dx, y + dy, z + dz]).collect()
}

/// `ringGeo(r0, r1, n = 48)`: a flat ring as a shallow cone whose vertex height is its radius (`scale.y` is the
/// coning angle): the rotor blur discs.
pub fn ring_geo(r0: f64, r1: f64, n: usize) -> BufferGeometry {
    let mut pos = Vec::new();
    let p = |r: f64, a: f64| [r * m::cos(a), r, r * m::sin(a)];
    for i in 0..n {
        let a0 = i as f64 / n as f64 * PI * 2.0;
        let a1 = (i + 1) as f64 / n as f64 * PI * 2.0;
        for q in [p(r0, a0), p(r1, a1), p(r1, a0), p(r0, a0), p(r0, a1), p(r1, a1)] {
            pos.extend_from_slice(&q);
        }
    }
    geom(&pos, &[])
}

/// `M(c, o)`: RenderKit paint with the `air` detail preset (`wrapFactory(Phong, 'paint', DETAIL.air)`).
pub fn m_mat(md: &mut Model, c: u32, o: &Opts) -> String {
    k::m_mat(md, "", c, o)
}

/// The options of a `B(c, o)` call (MeshBasicMaterial).
#[derive(Clone, Copy, Debug)]
pub struct BOpts {
    pub transparent: bool,
    pub opacity: f64,
    pub depth_write: bool,
    pub side: Side,
    pub fog: bool,
    pub blending: Blending,
}

impl Default for BOpts {
    fn default() -> Self {
        BOpts {
            transparent: false,
            opacity: 1.0,
            depth_write: true,
            side: Side::Front,
            fog: true,
            blending: Blending::Normal,
        }
    }
}

impl BOpts {
    /// `{ transparent: true, opacity, depthWrite: false, side: DoubleSide, fog: false }`: the rotor discs.
    pub fn disc(opacity: f64) -> Self {
        BOpts { transparent: true, opacity, depth_write: false, side: Side::Double, fog: false, ..BOpts::default() }
    }
    /// the same, additive: muzzle flashes
    pub fn flash(opacity: f64) -> Self {
        BOpts { blending: Blending::Additive, ..BOpts::disc(opacity) }
    }
}

/// `B(c, o)`: `new THREE.MeshBasicMaterial({ color: c, ...o })`.
pub fn b_mat(md: &mut Model, c: u32, o: BOpts) -> String {
    md.add_material(Material {
        kind: MaterialKind::Basic,
        color: ngc_core::three::Color::from_hex(c as f64),
        transparent: o.transparent,
        opacity: o.opacity,
        depth_write: o.depth_write,
        side: o.side,
        fog: o.fog,
        blending: o.blending,
        ..Material::default()
    })
}

/// `glass(legacy, { color, opacity })`
pub fn glass(md: &mut Model, color: u32, opacity: f64) -> String {
    k::glass_mat(md, "", color, opacity)
}

/// `decal(key, pw, ph, draw, w, h)`: a `w` x `h` plane (unnamed, not yet in the tree) with RenderKit's decal material
/// over the canvas `key` (drawn once per key: the texture is shared by every decal of that key).
pub fn decal(md: &mut Model, key: &str, w: f64, h: f64) -> ObjId {
    let mat = gm::decal(Some(key), &Opts::default());
    let mk = md.add_material(mat);
    let id = md.graph.create();
    md.scene.meshes.insert(
        id,
        ngc_geo::merge::MeshPart {
            geometry: plane_geometry(w, h, 1.0, 1.0),
            material: mk,
            render_order: 0.0,
            eligible: true,
        },
    );
    id
}

/// `sideDecal(parent, d, s, x, y, z, yaw = 0)`: the decal on a side (s +1 right, facing +x; -1 left).
#[allow(clippy::too_many_arguments)]
pub fn side_decal(md: &mut Model, parent: ObjId, d: ObjId, s: f64, x: f64, y: f64, z: f64, yaw: f64) -> ObjId {
    md.graph[d].position = Vector3::new(x, y, z);
    let mut e = md.graph[d].rotation();
    e.y = s * PI / 2.0 + yaw;
    md.graph[d].set_rotation(e);
    md.graph.add(parent, d);
    d
}

/// A canvas a model's decals name (the drawing for the renderer).
pub fn canvas(key: &str, width: u32, height: u32, recipe: &str) -> CanvasTex {
    CanvasTex { key: key.to_string(), width, height, recipe: recipe.to_string() }
}

/// `drawText(txt, color, font)`'s recipe.
pub fn text_recipe(txt: &str, color: &str, font: &str) -> String {
    format!("modelkit.js drawText: \"{txt}\", {font}, {color}, centred (x w/2, y h/2 + 2)")
}

/// `rotation.set(x, y, z)` keeping the order (`XYZ` unless set otherwise)
pub fn set_rot(md: &mut Model, o: ObjId, x: f64, y: f64, z: f64) {
    let order = md.graph[o].rotation().order;
    md.graph[o].set_rotation(Euler::new(x, y, z, order));
}

/// `o.rotation.<axis> = v` through a closure on the Euler angles.
pub fn rot(md: &mut Model, o: ObjId, f: impl FnOnce(&mut Euler)) {
    let mut e = md.graph[o].rotation();
    f(&mut e);
    md.graph[o].set_rotation(e);
}

/// `group(parent, name, x, y, z)`
pub fn group(md: &mut Model, parent: ObjId, name: &str, x: f64, y: f64, z: f64) -> ObjId {
    let g = md.add_group(parent, name);
    md.graph[g].position = Vector3::new(x, y, z);
    g
}

/// the default Euler order (for `rotation.set(..., 'YXZ')` callers)
pub const XYZ: Order = Order::XYZ;

/// `slab([[a, b, thick]...], map)`
pub fn slab3(p: &[[f64; 3]], map: impl Fn(f64, f64, f64) -> [f64; 3]) -> BufferGeometry {
    let pts: Vec<ngc_geo::airkit::SlabPt> =
        p.iter().map(|q| ngc_geo::airkit::SlabPt { a: q[0], b: q[1], thick: q[2], below: None }).collect();
    slab(&pts, map)
}

/// `slab([[a, b, thick, below]...], map)`
pub fn slab4(p: &[[f64; 4]], map: impl Fn(f64, f64, f64) -> [f64; 3]) -> BufferGeometry {
    let pts: Vec<ngc_geo::airkit::SlabPt> =
        p.iter().map(|q| ngc_geo::airkit::SlabPt { a: q[0], b: q[1], thick: q[2], below: Some(q[3]) }).collect();
    slab(&pts, map)
}

/// A muzzle flash (two crossed planes, `merge`d, additive): `merge([Plane(w, h).rotateX(PI / 2),
/// Plane(w, h).rotateX(PI / 2).rotateZ(PI / 2)]).translate(0, y, z)`.
#[allow(clippy::too_many_arguments)]
pub fn flash_mesh(md: &mut Model, c: u32, w: f64, h: f64, y: f64, z: f64, parent: ObjId, name: &str) -> ObjId {
    let mut a = plane_geometry(w, h, 1.0, 1.0);
    a.rotate_x(PI / 2.0);
    let mut b = plane_geometry(w, h, 1.0, 1.0);
    b.rotate_x(PI / 2.0);
    b.rotate_z(PI / 2.0);
    let mut fg = merge(&mut [a, b]);
    fg.translate(0.0, y, z);
    let fm = b_mat(md, c, BOpts::flash(0.9));
    k::mesh(md, fg, &fm, parent, name)
}
