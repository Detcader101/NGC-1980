//! `game/js/units/air/c130model.js`: the Lockheed KC-130R Hercules (USMC VMGR-352, 1980), traced from the USAF T.O.
//! three-view (crate::c130trace), as data: the fuselage loft on its rounded-rectangle stations, the flight deck glazing
//! patch (panes, frames and reveals cut on a fine grid over the loft), the white top and its pinstripe, the vertex-colour
//! wear (`wearAt`: faded panels, exhaust soot, belly grime, oil), the static parts merged per material ("buckets"), the
//! four 54H60 props, Fowler flaps, ailerons, elevators, rudder, the gear, the ramp and cargo door, the paratroop doors,
//! lights, markings and the far level.
//!
//! [`build_c130_mesh`] returns a [`C130`]; [`C130::animate`] is the JS `animate(S, dt, time, inside)` (it keeps the
//! props' phase and the flaps' rest positions as the JS does). Local frame: +x right, +y up, nose along -z, origin at
//! the wing root's quarter chord; ground at y -2.64.
//!
//! Module state kept: the glazing patches the JS caches (`glazeCache`: built once, cloned) are pure functions of
//! nothing (cannot change a result); the canvas cache is the renderer's.
//!
//! Crew: the two pilots (crewfig.js `crewGeometry('pilot', 'seated', { arms: 'controls', seed: 4 / 3 })`, another
//! agent's) are empty objects named `crewSeen`. Their headsets (`headsetGeometry`, merged into the flight deck's black
//! parts) are fitted to the figures' heads: [`head_fit`] measures a figure's positions, [`CREW_HEADS`] are those
//! measurements of the two figures the JS builds today.

use crate::c130trace;
use crate::lod::{self, LodEntry};
use crate::meshkit::{self as k, CanvasTex, v};
use ngc_core::jsmath as m;
use ngc_core::three::math_utils::smoothstep as smooth;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector2, Vector3};
use ngc_geo::airkit::{self, SlabPt};
use ngc_geo::extrude::shape_geometry;
use ngc_geo::gamemats::{self as gm, DetailSpec, GlassOpts, Opts, Rk};
use ngc_geo::loftkit::{Sampler, pl, sampler};
use ngc_geo::path::{Path, Shape};
use ngc_geo::primitives::{
    SphereParams, box_geometry, circle_geometry, cone_geometry, cylinder_geometry, plane_geometry, sphere_geometry,
    sphere_geometry_with, torus_geometry,
};
use ngc_geo::{Array, BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};
use std::collections::HashMap;
use std::f64::consts::PI;

const D2R: f64 = PI / 180.0;

/// `C130M`
pub struct C130M;
impl C130M {
    pub const GROUND: f64 = -2.64;
    pub const SPAN: f64 = 40.44;
    pub const LENGTH: f64 = 29.79;
    pub const ENG_X: [f64; 4] = [-10.18, -5.08, 5.08, 10.18];
    pub const ENG_Y: f64 = 1.17;
    pub const PROP_Z: f64 = -3.55;
    pub const PROP_R: f64 = 2.057;
    pub const NOSE_Z: f64 = -12.78;
    pub const TAIL_Z: f64 = 16.9;
    pub const EYE_L: [f64; 3] = [-0.42, 1.0, -9.78];
    pub const EYE_R: [f64; 3] = [0.42, 1.0, -9.78];
    pub const DECK_SHIFT: [f64; 3] = [0.0, 0.0, 0.0];
    pub const CARGO_FWD_Z: f64 = -6.62;
    pub const DOOR: [[f64; 3]; 2] = [[-2.14, -0.55, 4.87], [2.14, -0.55, 4.87]];
    pub const DOOR_Z: [f64; 2] = [4.39, 5.35];
    pub const FLOOR_Y: f64 = -1.45;
    pub const RAMP_HINGE: [f64; 3] = [0.0, -1.45, 5.9];
    pub const CARGO_DOOR_HINGE: [f64; 3] = [0.0, 1.67, 11.85];
    pub const MAIN_WHEEL_R: f64 = 0.71;
    pub const NOSE_WHEEL_R: f64 = 0.5;
    pub const GEAR_NOSE: [f64; 3] = [0.0, -2.75, -9.05];
    pub const GEAR_MAIN: [[f64; 3]; 4] =
        [[-2.17, -2.72, -0.16], [2.17, -2.72, -0.16], [-2.17, -2.72, 1.38], [2.17, -2.72, 1.38]];
}

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn v3(a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

// ------------------------------------------------------------------------------------------- geometry helpers

/// `geom(pos, groups)`: a non-indexed geometry with flat normals.
fn geom(pos: &[f64], groups: &[(usize, usize, usize)]) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    for &(s, n, mi) in groups {
        g.add_group(s, n, mi);
    }
    g.compute_vertex_normals();
    g
}

/// `slab(poly, map)` (the same as meshkit.js's: `soup` there is `geom` here with the same flip)
fn slab(poly: &[[f64; 3]], map: impl Fn(f64, f64, f64) -> [f64; 3]) -> BufferGeometry {
    let p: Vec<SlabPt> = poly.iter().map(|q| SlabPt { a: q[0], b: q[1], thick: q[2], below: None }).collect();
    airkit::slab(&p, map)
}

/// `loft(rings, matFn, capA = -1, capB = -1)`: c130model.js's own winding (a c b, a d c), -1 = hole, end fans.
fn loft(rings: &[Vec<[f64; 3]>], mat_fn: &dyn Fn(usize, usize) -> i32, cap_a: i32, cap_b: i32) -> BufferGeometry {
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
    for r in 0..rings.len() - 1 {
        for kk in 0..rings[r].len() - 1 {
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
        let n = rr.len() as f64;
        let mut c = [0.0; 3];
        for p in rr {
            c = [c[0] + p[0] / n, c[1] + p[1] / n, c[2] + p[2] / n];
        }
        for kk in 0..rr.len() - 1 {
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
    let mut pos = Vec::new();
    let mut groups = Vec::new();
    for (mi, b) in buckets.iter().enumerate() {
        if let Some(b) = b {
            groups.push((pos.len() / 3, b.len() / 3, mi));
            pos.extend_from_slice(b);
        }
    }
    geom(&pos, &groups)
}

/// c130model.js `merge(geos)`: positions and normals (indexed ones expanded; normals computed only where missing).
fn merge(geos: &mut [BufferGeometry]) -> BufferGeometry {
    let (mut pos, mut nor): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
    for g0 in geos.iter_mut() {
        let mut ni;
        let g: &mut BufferGeometry = if g0.index.is_some() {
            ni = g0.to_non_indexed();
            &mut ni
        } else {
            g0
        };
        if g.attribute("normal").is_none() {
            g.compute_vertex_normals();
        }
        pos.extend_from_slice(g.position().f32s());
        nor.extend_from_slice(g.attribute("normal").unwrap().f32s());
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(pos, 3));
    g.set_attribute("normal", BufferAttribute::from_f32(nor, 3));
    g
}

/// `cylZ(r0, r1, len, seg, open)`
fn cyl_z(r0: f64, r1: f64, len: f64, seg: f64, open: bool) -> BufferGeometry {
    airkit::cyl_z(r0, r1, len, seg, open)
}
/// `cylX(r, len, seg = 10)`
fn cyl_x(r: f64, len: f64, seg: f64) -> BufferGeometry {
    let mut g = cylinder_geometry(r, r, len, seg);
    g.rotate_z(PI / 2.0);
    g
}
fn box_g(w: f64, h: f64, d: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    airkit::box_g(w, h, d, x, y, z)
}
/// `rodG(a, b, w, seg = 0)`: a box (or a cylinder of `seg` sides) spanning two points, baked into the geometry.
fn rod_g(a: [f64; 3], b: [f64; 3], w: f64, seg: f64) -> BufferGeometry {
    let (a, b) = (v3(a), v3(b));
    let d = b.sub(a);
    let l = d.length();
    let mut g = if seg > 0.0 {
        let mut c = cylinder_geometry(w / 2.0, w / 2.0, l, seg);
        c.rotate_x(PI / 2.0);
        c
    } else {
        box_geometry(w, w, l)
    };
    let mx = Matrix4::compose(
        a.add(b).multiply_scalar(0.5),
        Quaternion::from_unit_vectors(Vector3::new(0.0, 0.0, 1.0), d.normalize()),
        Vector3::new(1.0, 1.0, 1.0),
    );
    g.apply_matrix4(&mx);
    g
}

// ------------------------------------------------------------------------------------------- wear

/// `hash(i, j, k)`: float products, then the integer coercions (not `Math.imul`: the second product is a double that
/// can pass 2^53, rounded as V8 rounds it).
fn hash(i: f64, j: f64, kk: f64) -> f64 {
    let h = m::to_int32(i * 374761393.0 + j * 668265263.0 + kk * 2147483647.0);
    let h = (h ^ ((h as u32) >> 13) as i32) as f64 * 1274126177.0;
    let r = m::to_int32(h) ^ ((m::to_uint32(h) >> 16) as i32);
    (r as u32) as f64 / 4294967295.0
}

fn vnoise(x: f64, y: f64, z: f64) -> f64 {
    let (i, j, kk) = (x.floor(), y.floor(), z.floor());
    let (fx, fy, fz) = (x - i, y - j, z - kk);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, vv, w) = (s(fx), s(fy), s(fz));
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t;
    l(
        l(l(hash(i, j, kk), hash(i + 1.0, j, kk), u), l(hash(i, j + 1.0, kk), hash(i + 1.0, j + 1.0, kk), u), vv),
        l(
            l(hash(i, j, kk + 1.0), hash(i + 1.0, j, kk + 1.0), u),
            l(hash(i, j + 1.0, kk + 1.0), hash(i + 1.0, j + 1.0, kk + 1.0), u),
            vv,
        ),
        w,
    )
}

/// `wearAt(x, y, z, kind)`: the vertex colour (a multiplier on the paint) at a point of the airframe frame.
pub fn wear_at(x: f64, y: f64, z: f64, kind: &str) -> [f64; 3] {
    let (mut r, mut g, mut b) = (1.0, 1.0, 1.0);
    let n = vnoise(x / 1.6, y / 1.6, z / 1.6);
    let n2 = vnoise(x / 0.45 + 7.0, y / 0.45, z / 3.5);
    let fade = 0.94 + 0.09 * n;
    r *= fade;
    g *= fade;
    b *= fade * 1.01;
    if n > 0.82 {
        r *= 0.93;
        g *= 0.95;
        b *= 0.98;
    }
    if kind == "wing" || kind == "nacelle" {
        for ex in C130M::ENG_X {
            let dx = (x - ex).abs();
            let behind = z - 1.0;
            if dx < 1.3 && behind > 0.0 && y > 1.5 {
                let kk = (1.0 - dx / 1.3) * m::min(1.0, behind / 1.5) * m::exp(-behind / 7.0) * 0.62;
                r *= 1.0 - kk;
                g *= 1.0 - kk * 1.02;
                b *= 1.0 - kk * 1.05;
            }
        }
    }
    if kind == "nacelle" && y < 1.0 {
        let kk = 0.22 * smooth(n2, 0.4, 0.9);
        r *= 1.0 - kk * 0.8;
        g *= 1.0 - kk;
        b *= 1.0 - kk * 1.2;
    }
    if kind == "skin" || kind == "ramp" {
        let belly = smooth(-y, 0.6, 1.8);
        let streak = 0.75 + 0.25 * m::sin(x * 5.3 + n2 * 3.0);
        let kk = belly * (0.18 + 0.12 * streak)
            + (if kind == "ramp" { 0.12 } else { 0.0 })
            + (if z > 7.0 && y < 0.0 { 0.06 } else { 0.0 });
        r *= 1.0 - kk * 0.9;
        g *= 1.0 - kk * 0.95;
        b *= 1.0 - kk * 1.1;
        if y > 1.5 && x.abs() < 1.6 {
            let s = smooth(z, -9.0, 2.0) * 0.08 * n2;
            r *= 1.0 - s;
            g *= 1.0 - s;
            b *= 1.0 - s;
        }
    }
    if kind == "gear" {
        let kk = 0.25 * n;
        r *= 1.0 - kk;
        g *= 1.0 - kk;
        b *= 1.0 - kk * 1.1;
    }
    [r, g, b]
}

/// `applyWear(geo, kind, off)`: the vertex colours (Float32) of every vertex.
fn apply_wear(geo: &mut BufferGeometry, kind: &str, off: Option<[f64; 3]>) {
    let p = geo.position();
    let mut c = vec![0f32; p.count() * 3];
    for i in 0..p.count() {
        let w = match off {
            Some(o) => wear_at(p.get_x(i) + o[0], p.get_y(i) + o[1], p.get_z(i) + o[2], kind),
            None => wear_at(p.get_x(i) + 0.0, p.get_y(i) + 0.0, p.get_z(i) + 0.0, kind),
        };
        c[i * 3] = w[0] as f32;
        c[i * 3 + 1] = w[1] as f32;
        c[i * 3 + 2] = w[2] as f32;
    }
    geo.set_attribute("color", BufferAttribute::new(Array::F32(c), 3, false));
}

/// A part in a bucket: its geometry and its wear kind.
type Part = (BufferGeometry, Option<&'static str>);
/// Rings of a loft, shared.
type Rings = std::rc::Rc<Vec<Vec<[f64; 3]>>>;

/// `bucket()`: static parts per material (in first-use order), each flushed as one mesh.
#[derive(Default)]
struct Bucket {
    list: Vec<(String, Vec<Part>)>,
}

impl Bucket {
    fn add(&mut self, geo: BufferGeometry, mat: &str, kind: Option<&'static str>) -> BufferGeometry {
        let ret = geo.clone();
        match self.list.iter_mut().find(|(k2, _)| k2 == mat) {
            Some((_, l)) => l.push((geo, kind)),
            None => self.list.push((mat.to_string(), vec![(geo, kind)])),
        }
        ret
    }
    fn flush(&mut self, md: &mut Model, parent: ObjId, name: &str) -> Vec<ObjId> {
        let mut out = Vec::new();
        for (mat, list) in std::mem::take(&mut self.list) {
            let vc = md.material(&mat).unwrap().vertex_colors;
            let mut geos: Vec<BufferGeometry> = list.iter().map(|(g0, _)| g0.clone()).collect();
            let mut geo = merge(&mut geos);
            if vc {
                let mut cols: Vec<f64> = Vec::new();
                for (g0, kind) in &list {
                    let g0 = if g0.index.is_some() { g0.to_non_indexed() } else { g0.clone() };
                    let p = g0.position();
                    for vv in 0..p.count() {
                        let w =
                            wear_at(p.get_x(vv) + 0.0, p.get_y(vv) + 0.0, p.get_z(vv) + 0.0, kind.unwrap_or("skin"));
                        cols.extend_from_slice(&w);
                    }
                }
                geo.set_attribute("color", BufferAttribute::from_f64(&cols, 3));
            }
            out.push(mesh(md, geo, &[&mat], parent, name));
        }
        out
    }
}

/// c130model.js `mesh(geo, mat, parent, name)`: a vertex-coloured material on a geometry without colours gets the
/// 'gear' wear first (painted parts outside the buckets).
fn mesh(md: &mut Model, mut geo: BufferGeometry, keys: &[&str], parent: ObjId, name: &str) -> ObjId {
    let vc = keys.iter().any(|kk| md.material(kk).unwrap().vertex_colors);
    if vc && geo.attribute("color").is_none() {
        apply_wear(&mut geo, "gear", None);
    }
    k::mesh_any(md, geo, keys, parent, name)
}

fn group(md: &mut Model, parent: ObjId, name: &str, x: f64, y: f64, z: f64) -> ObjId {
    let o = md.add_group(parent, name);
    md.graph[o].position = v(x, y, z);
    o
}

fn rot(md: &mut Model, o: ObjId, f: impl FnOnce(&mut Euler)) {
    let mut e = md.graph[o].rotation();
    f(&mut e);
    md.graph[o].set_rotation(e);
}

// ------------------------------------------------------------------------------------------- fuselage sections

const LV: [f64; 3] = [0.35, -0.5, -1.4];

/// `rr(z, top, bot, w, rt, rb, yc = 0)`: the rounded-rectangle half profile, 14 points top centre -> keel.
fn rr(f: [f64; 6], yc: f64) -> Vec<[f64; 3]> {
    let [z, top, bot, w, rt0, rb0] = f;
    let rb = m::min(m::min(rb0, w), (top - bot) / 2.0);
    let rt = m::min(m::min(rt0, w), top - bot - rb);
    let mut p: Vec<[f64; 2]> = vec![[0.0, top], [w - rt, top]];
    let y_t = top - rt;
    let y_b = bot + rb;
    for a in [0.3927, 0.7854, 1.1781] {
        p.push([w - rt + rt * m::sin(a), y_t + rt * m::cos(a)]);
    }
    p.push([w, y_t]);
    for y in LV {
        p.push([w, clamp(y + yc, y_b, y_t)]);
    }
    p.push([w, y_b]);
    for a in [1.0472, 0.5236] {
        p.push([w - rb + rb * m::sin(a), y_b - rb * m::cos(a)]);
    }
    p.push([w - rb, bot]);
    p.push([0.0, bot]);
    p.into_iter().map(|[x, y]| [x, y, z]).collect()
}

/// `full(h)`: both halves, 27 points
fn full(h: Vec<[f64; 3]>) -> Vec<[f64; 3]> {
    let mut out = h.clone();
    for p in h[..h.len() - 1].iter().rev() {
        out.push([-p[0], p[1], p[2]]);
    }
    out
}

fn qh(kk: usize) -> usize {
    if kk < 13 { kk } else { 25 - kk }
}

const FZS: [f64; 46] = [
    -12.78, -12.72, -12.62, -12.5, -12.38, -12.2, -11.98, -11.7, -11.53, -11.3, -11.08, -10.83, -10.58, -10.28, -9.98,
    -9.65, -9.33, -8.63, -7.83, -6.62, -6.5, -5.0, -3.5, -2.0, 0.0, 2.0, 3.4, 4.39, 5.35, 5.9, 6.6, 7.3, 8.1, 9.02,
    9.7, 10.4, 11.1, 11.85, 12.6, 13.4, 14.2, 15.0, 15.6, 16.1, 16.5, 16.9,
];
const ROOF: f64 = 1.97;
const GZ: [f64; 2] = [-11.53, -9.33];
const PAINT_Z: [f64; 2] = [-9.33, -7.83];
const FRAME_W: f64 = 0.055;
const SILL_Y: f64 = 0.69 - FRAME_W;
const SILL_Z: f64 = -9.55 + FRAME_W;

fn insert_ring(f: [f64; 6], d: f64) -> [f64; 6] {
    if d != 0.0 { [f[0], f[1] - d, f[2] + d, f[3] - d, m::max(0.05, f[4] - d), m::max(0.05, f[5] - d)] } else { f }
}

fn lerp_c(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * clamp(t, 0.0, 1.0)
}
fn corner_top(z: f64) -> f64 {
    lerp_c(1.27, 1.18, (z + 10.75) / 0.2)
}
fn corner_bot(z: f64) -> f64 {
    lerp_c(0.82, 0.70, (z + 11.0) / 0.4)
}

/// One pane of `C130_GLAZING`.
#[derive(Clone, Copy, Debug)]
pub enum Pane {
    /// the windscreen's centre panes either side of the centre post
    Centre,
    /// the corner panes round onto the side
    Corner,
    /// `box4(name, z0, z1, y0, y1, xMin)`
    Box { name: &'static str, z: [f64; 2], y: [f64; 2], x_min: f64 },
}

impl Pane {
    pub fn name(&self) -> &'static str {
        match self {
            Pane::Centre => "windscreen centre",
            Pane::Corner => "windscreen corner",
            Pane::Box { name, .. } => name,
        }
    }
    fn x(&self) -> Option<[f64; 2]> {
        match self {
            Pane::Centre => Some([0.05, 0.36]),
            Pane::Corner => Some([0.41, 9.0]),
            Pane::Box { .. } => None,
        }
    }
    fn y(&self) -> [f64; 2] {
        match self {
            Pane::Centre => [0.88, 1.29],
            Pane::Corner => [0.70, 1.27],
            Pane::Box { y, .. } => *y,
        }
    }
    fn z(&self) -> Option<[f64; 2]> {
        match self {
            Pane::Box { z, .. } => Some(*z),
            _ => None,
        }
    }
    /// `test(x, y, z, e)`: is (|x|, y, z) inside the pane widened by e
    pub fn test(&self, x: f64, y: f64, z: f64, e: f64) -> bool {
        match *self {
            Pane::Centre => z < -10.55 && x >= 0.05 - e && x <= 0.36 + e && y >= 0.88 - e && y <= 1.29 + e,
            Pane::Corner => x >= 0.41 - e && z <= -10.40 + e && y >= corner_bot(z) - e && y <= corner_top(z) + e,
            Pane::Box { z: [z0, z1], y: [y0, y1], x_min, .. } => {
                x > x_min && z >= z0 - e && z <= z1 + e && y >= y0 - e && y <= y1 + e
            }
        }
    }
}

const fn bx(name: &'static str, z0: f64, z1: f64, y0: f64, y1: f64, x_min: f64) -> Pane {
    Pane::Box { name, z: [z0, z1], y: [y0, y1], x_min }
}

/// `C130_GLAZING`: the flight deck's panes, traced from the T.O. three-view.
pub const C130_GLAZING: [Pane; 12] = [
    Pane::Centre,
    Pane::Corner,
    bx("side window", -10.33, -9.93, 0.69, 1.18, 0.6),
    bx("side window", -9.86, -9.55, 0.69, 1.18, 0.6),
    bx("upper window", -10.44, -10.215, 1.235, 1.45, 0.4),
    bx("upper window", -10.175, -9.955, 1.235, 1.45, 0.4),
    bx("upper window", -9.915, -9.735, 1.235, 1.45, 0.4),
    bx("upper window", -9.695, -9.55, 1.235, 1.45, 0.4),
    bx("lower side window", -10.75, -10.44, -0.25, 0.23, 0.6),
    bx("lower side window", -10.37, -10.04, -0.25, 0.23, 0.6),
    bx("chin window", -11.48, -11.12, -0.05, 0.32, 0.3),
    bx("chin window", -11.0, -10.78, 0.40, 0.62, 0.3),
];
const N_PANES: usize = 12;

fn cell_class(p: [f64; 3]) -> i32 {
    let (x, y, z) = (p[0].abs(), p[1], p[2]);
    if C130_GLAZING[..N_PANES].iter().any(|q| q.test(x, y, z, 0.0)) {
        return 2;
    }
    if C130_GLAZING[..N_PANES].iter().any(|q| q.test(x, y, z, FRAME_W)) { 1 } else { 0 }
}

/// A u line of the glazing grid (`glazeLines`'s descriptors).
#[derive(Clone, Debug)]
enum Line {
    U(f64),
    Y { v: f64, f: Option<YFn>, mirror: bool },
    X { v: f64, mirror: bool },
    Mix { a: Box<Line>, b: Box<Line>, t: f64 },
}

#[derive(Clone, Copy, Debug)]
enum YFn {
    CornerTop(f64),
    CornerBot(f64),
    Paint,
}

/// The fuselage stations and the surfaces over them (module-level tables in the JS).
pub struct C130Geo {
    s_top: Sampler,
    s_bot: Sampler,
    s_hw: Sampler,
    pub fus: Vec<[f64; 6]>,
    surfs: std::cell::RefCell<HashMap<u64, Rings>>,
}

impl Default for C130Geo {
    fn default() -> Self {
        C130Geo::new()
    }
}

impl C130Geo {
    pub fn new() -> C130Geo {
        let s_top = sampler(&c130trace::side_cols(true), 0.12, None);
        let s_bot = sampler(&c130trace::side_cols(false), 0.15, None);
        let s_hw = sampler(&c130trace::top_cols(), 0.12, None);
        let well_bot = |z: f64| pl(&[[-9.6, -1.93], [-8.4, -2.07]], z);
        let tail_hw = |z: f64| {
            pl(&[[11.6, 2.04], [13.0, 1.86], [14.5, 1.62], [15.6, 1.42], [16.06, 1.3], [16.35, 0.55], [16.9, 0.1]], z)
        };
        let fus = FZS
            .iter()
            .map(|&z| {
                if z <= -12.78 {
                    return [z, -0.47, -0.68, 0.12, 0.08, 0.08];
                }
                let top = if z < -8.63 { s_top.at(z).unwrap() } else { ROOF };
                let bot = if z > -9.6 && z < -8.4 { well_bot(z) } else { s_bot.at(z).unwrap() };
                let h = top - bot;
                let w = if z >= 11.6 {
                    tail_hw(z)
                } else if z > -7.0 && z <= 3.4 {
                    2.22
                } else if z > 3.4 && z < 4.39 {
                    2.22 + (z - 3.4) / 0.99 * 0.05
                } else {
                    s_hw.at(z).unwrap()
                };
                if z < -8.63 {
                    return [
                        z,
                        top,
                        bot,
                        w,
                        m::min(m::min(1.45, w * 0.92), h * 0.62),
                        m::min(m::min(0.85, w * 0.75), h * 0.42),
                    ];
                }
                if z <= 5.35 {
                    return [z, top, bot, w, 1.45, 0.6];
                }
                [z, top, bot, w, m::min(m::min(1.45, w * 0.75), h * 0.6), m::min(m::min(0.6, w * 0.5), h * 0.3)]
            })
            .collect();
        C130Geo { s_top, s_bot, s_hw, fus, surfs: Default::default() }
    }

    pub fn s_bot(&self, z: f64) -> f64 {
        self.s_bot.at(z).unwrap()
    }
    pub fn s_top(&self, z: f64) -> f64 {
        self.s_top.at(z).unwrap()
    }
    pub fn s_hw(&self, z: f64) -> f64 {
        self.s_hw.at(z).unwrap()
    }

    /// `FI(z)`
    fn fi(z: f64) -> usize {
        FZS.iter().position(|&x| x == z).expect("a station")
    }

    /// the rings of `surfOf(d)` (cached per depth, as the JS's `surf[d]` inside a glazing patch)
    fn rings_of(&self, d: f64) -> std::rc::Rc<Vec<Vec<[f64; 3]>>> {
        let key = d.to_bits();
        if let Some(r) = self.surfs.borrow().get(&key) {
            return r.clone();
        }
        let r: std::rc::Rc<Vec<Vec<[f64; 3]>>> =
            std::rc::Rc::new(self.fus.iter().map(|f| full(rr(insert_ring(*f, d), 0.0))).collect());
        self.surfs.borrow_mut().insert(key, r.clone());
        r
    }

    /// `surfOf(d)(z, u)`: the loft d metres in, at station z and ring index u (0..26)
    pub fn surf(&self, d: f64, z: f64, u: f64) -> [f64; 3] {
        let r = self.rings_of(d);
        let fz = &FZS;
        let mut i = 0;
        while i < fz.len() - 2 && fz[i + 1] < z {
            i += 1;
        }
        let t = clamp((z - fz[i]) / (fz[i + 1] - fz[i]), 0.0, 1.0);
        let kk = m::min(m::max(0.0, u.floor()), 25.0) as usize;
        let q = u - kk as f64;
        let mut out = [0.0; 3];
        for c in 0..3 {
            let a = r[i][kk][c] + (r[i][kk + 1][c] - r[i][kk][c]) * q;
            let b = r[i + 1][kk][c] + (r[i + 1][kk + 1][c] - r[i + 1][kk][c]) * q;
            out[c] = a + (b - a) * t;
        }
        out
    }
    fn s0(&self, z: f64, u: f64) -> [f64; 3] {
        self.surf(0.0, z, u)
    }

    fn bis(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64, target: f64, inc: bool) -> f64 {
        for _ in 0..40 {
            let mm = (a + b) / 2.0;
            if (f(mm) < target) == inc {
                a = mm;
            } else {
                b = mm;
            }
        }
        (a + b) / 2.0
    }
    fn u_at_y(&self, z: f64, y: f64) -> f64 {
        Self::bis(|u| self.s0(z, u)[1], 0.0, 13.0, y, false)
    }
    fn u_at_x(&self, z: f64, x: f64) -> f64 {
        Self::bis(|u| self.s0(z, u)[0], 0.0, 5.0, x, true)
    }
    fn z_at_y(&self, u: f64, y: f64) -> f64 {
        Self::bis(|z| self.s0(z, u)[1], GZ[0], -10.0, y, true)
    }

    fn ring5_y(&self, z: f64) -> f64 {
        self.s0(z, 5.0)[1]
    }
    /// `paintY(z)`: the white top's line
    pub fn paint_y(&self, z: f64) -> f64 {
        if z < -10.40 {
            corner_bot(z) - FRAME_W
        } else if z <= SILL_Z {
            SILL_Y
        } else if z < PAINT_Z[1] {
            SILL_Y
                + (self.ring5_y(PAINT_Z[1]) - SILL_Y) * (1.0 - m::cos(PI * (z - SILL_Z) / (PAINT_Z[1] - SILL_Z))) / 2.0
        } else {
            self.ring5_y(z)
        }
    }
    fn is_white(&self, p: [f64; 3]) -> bool {
        p[1] > (if p[2] < -10.55 && p[0].abs() < 0.36 + FRAME_W { 0.88 - FRAME_W } else { self.paint_y(p[2]) })
    }
    fn exterior_mat(&self, c: i32, z: f64, u: f64) -> i32 {
        if c == 2 {
            1
        } else if self.is_white(self.s0(z, u)) {
            3
        } else {
            0
        }
    }

    /// `skinMat(z0, z1, qh)`: 0 grey, 1 glass, 2 black, 3 white top, 4 radome, -1 hole, -2 glazing, -3 paint patch
    fn skin_mat(z0: f64, z1: f64, q: usize) -> i32 {
        if z0 >= GZ[0] - 1e-6 && z1 <= GZ[1] + 1e-6 {
            return -2;
        }
        if z0 >= PAINT_Z[0] - 1e-6 && z1 <= PAINT_Z[1] + 1e-6 {
            return -3;
        }
        if z1 <= -11.98 {
            return 4;
        }
        if z0 >= -11.53 && z1 <= -10.58 && q <= 4 {
            return 1;
        }
        if z0 >= -10.58 && z1 <= -9.33 && (4..=5).contains(&q) {
            return 1;
        }
        if z0 >= -10.58 && z1 <= -9.98 && q == 2 {
            return 1;
        }
        if z0 >= -11.53 && z1 <= -11.08 && q == 7 {
            return 1;
        }
        if z0 >= 4.39 && z1 <= 5.35 && (q == 6 || q == 7) {
            return -1;
        }
        if z0 >= 5.9 && z1 <= 11.85 && q >= 9 {
            return -1;
        }
        if q <= 4 && z0 >= PAINT_Z[1] - 1e-6 {
            return 3;
        }
        0
    }

    // ---- the glazing grid
    fn glaze_z(&self, zone: [f64; 2], panes: bool, step: f64) -> Vec<f64> {
        let in_z = |vv: f64| vv > zone[0] && vv < zone[1];
        let mut zs: Vec<f64> = Vec::new();
        let mut add = |vv: f64| {
            if !zs.contains(&vv) {
                zs.push(vv);
            }
        };
        add(zone[0]);
        add(zone[1]);
        for &z in FZS.iter().filter(|&&z| z >= zone[0] && z <= zone[1]) {
            add(z);
        }
        if panes {
            for p in &C130_GLAZING[..N_PANES] {
                if let Some(pz) = p.z() {
                    for z in pz {
                        for e in [-FRAME_W, 0.0, FRAME_W] {
                            let vv = z + e;
                            if in_z(vv) {
                                add(vv);
                            }
                        }
                    }
                }
            }
            for z in [-10.40, -10.75, -10.55] {
                for e in [-FRAME_W, 0.0, FRAME_W] {
                    if in_z(z + e) {
                        add(z + e);
                    }
                }
            }
            for y in C130_GLAZING[0].y() {
                for e in [-FRAME_W, 0.0, FRAME_W] {
                    for u in [0.4, 1.2] {
                        let vv = self.z_at_y(u, y + e);
                        if in_z(vv) {
                            add(vv);
                        }
                    }
                }
            }
        }
        // (p, q) => p - q: consistent, stable
        zs.sort_by(|p, q| p.partial_cmp(q).unwrap());
        let a = zs;
        let mut out = vec![a[0]];
        for i in 1..a.len() {
            let n = ((a[i] - a[i - 1]) / step - 1e-6).ceil() as usize;
            for kk in 1..=n {
                out.push(a[i - 1] + (a[i] - a[i - 1]) * kk as f64 / n as f64);
            }
        }
        // (v, i, o) => i === 0 || v - o[i - 1] > 2e-4: o is the unfiltered array
        (0..out.len()).filter(|&i| i == 0 || out[i] - out[i - 1] > 2e-4).map(|i| out[i]).collect()
    }

    fn y_fn(&self, f: YFn, z: f64) -> f64 {
        match f {
            YFn::CornerTop(e) => corner_top(z) + e,
            YFn::CornerBot(e) => corner_bot(z) + e,
            YFn::Paint => self.paint_y(z),
        }
    }

    fn line_u(&self, d: &Line, z: f64) -> f64 {
        match d {
            Line::U(vv) => *vv,
            Line::Mix { a, b, t } => self.line_u(a, z) + (self.line_u(b, z) - self.line_u(a, z)) * t,
            Line::Y { v: vv, f, mirror } => {
                let val = match f {
                    Some(f) => self.y_fn(*f, z),
                    None => *vv,
                };
                let u = if val >= self.s0(z, 0.0)[1] - 0.005 { 0.001 } else { self.u_at_y(z, val) };
                if *mirror { 26.0 - u } else { u }
            }
            Line::X { v: vv, mirror } => {
                let u = self.u_at_x(z, *vv);
                if *mirror { 26.0 - u } else { u }
            }
        }
    }

    fn glaze_lines(&self, z: f64, panes: bool, paint: bool) -> Vec<Line> {
        let top = self.s0(z, 0.0)[1];
        let mut l: Vec<Line> = (0..=26).map(|u| Line::U(u as f64)).collect();
        let (mut ys, mut xs): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
        if panes {
            for p in &C130_GLAZING[..N_PANES] {
                ys.extend_from_slice(&p.y());
                if let Some(x) = p.x() {
                    xs.extend(x.iter().filter(|&&vv| vv < 5.0));
                }
            }
        }
        for &y in &ys {
            for e in [-FRAME_W, 0.0, FRAME_W] {
                if y + e < top - 0.02 {
                    for mi in [false, true] {
                        l.push(Line::Y { v: y + e, f: None, mirror: mi });
                    }
                }
            }
        }
        if panes {
            for fy in [0, 1] {
                for e in [-FRAME_W, 0.0, FRAME_W] {
                    let (f, val) =
                        if fy == 0 { (YFn::CornerTop(e), corner_top(z)) } else { (YFn::CornerBot(e), corner_bot(z)) };
                    if val + e < top - 0.02 {
                        for mi in [false, true] {
                            l.push(Line::Y { v: 0.0, f: Some(f), mirror: mi });
                        }
                    }
                }
            }
        }
        if paint && self.paint_y(z) < top - 0.02 {
            for mi in [false, true] {
                l.push(Line::Y { v: 0.0, f: Some(YFn::Paint), mirror: mi });
            }
        }
        for &x in &xs {
            for e in [-FRAME_W, 0.0, FRAME_W] {
                if x + e > 0.01 {
                    for mi in [false, true] {
                        l.push(Line::X { v: x + e, mirror: mi });
                    }
                }
            }
        }
        // (p, q) => at(p) - at(q): consistent, V8's sort is stable
        let mut keyed: Vec<(f64, Line)> = l.into_iter().map(|d| (self.line_u(&d, z), d)).collect();
        keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let l: Vec<Line> = keyed.into_iter().map(|(_, d)| d).collect();
        let mut out = vec![l[0].clone()];
        for i in 1..l.len() {
            let u0 = self.line_u(&l[i - 1], z);
            let u1 = self.line_u(&l[i], z);
            if u1 - u0 < 1e-3 {
                continue;
            }
            let n = ((u1 - u0) / 0.075 - 1e-6).ceil() as usize;
            for kk in 1..n {
                out.push(Line::Mix {
                    a: Box::new(l[i - 1].clone()),
                    b: Box::new(l[i].clone()),
                    t: kk as f64 / n as f64,
                });
            }
            out.push(l[i].clone());
        }
        out
    }

    /// `glazingPatch(depthOf, matOf, wallMat, edgeD, o)`
    fn glazing_patch(
        &self,
        depth_of: &dyn Fn(i32) -> f64,
        mat_of: &dyn Fn(i32, f64, f64) -> i32,
        wall_mat: &dyn Fn(i32, i32) -> i32,
        edge_d: f64,
        zone: [f64; 2],
        step: f64,
        panes: bool,
        paint: bool,
    ) -> BufferGeometry {
        struct Strip {
            z0: f64,
            z1: f64,
            zm: f64,
            u: Vec<f64>,
            u0: Vec<f64>,
            u1: Vec<f64>,
            cls: Vec<i32>,
            ld: Vec<Line>,
        }
        let zz = self.glaze_z(zone, panes, step);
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
        let mono = |mut a: Vec<f64>| {
            for j in 1..a.len() {
                a[j] = m::max(a[j], a[j - 1]);
            }
            a
        };
        let mut strips = Vec::new();
        for i in 0..zz.len() - 1 {
            let zm = (zz[i] + zz[i + 1]) / 2.0;
            let ld = self.glaze_lines(zm, panes, paint);
            let u: Vec<f64> = ld.iter().map(|d| self.line_u(d, zm)).collect();
            let mut u0 = mono(ld.iter().map(|d| self.line_u(d, zz[i])).collect());
            let mut u1 = mono(ld.iter().map(|d| self.line_u(d, zz[i + 1])).collect());
            let mut lo = 0.0;
            let mut hi_of = vec![0.0; ld.len()];
            let mut h = 26.0;
            for j in (0..ld.len()).rev() {
                if let Line::U(vv) = ld[j] {
                    h = vv;
                }
                hi_of[j] = h;
            }
            for (j, d) in ld.iter().enumerate() {
                if let Line::U(vv) = d {
                    lo = *vv;
                    u0[j] = *vv;
                    u1[j] = *vv;
                } else {
                    u0[j] = clamp(u0[j], lo, hi_of[j]);
                    u1[j] = clamp(u1[j], lo, hi_of[j]);
                }
            }
            for j in 1..u0.len() {
                u0[j] = m::max(u0[j], u0[j - 1]);
                u1[j] = m::max(u1[j], u1[j - 1]);
            }
            let cls: Vec<i32> = (0..u.len() - 1).map(|j| cell_class(self.s0(zm, (u[j] + u[j + 1]) / 2.0))).collect();
            strips.push(Strip { z0: zz[i], z1: zz[i + 1], zm, u, u0, u1, cls, ld });
        }
        let sd = |d: f64, z: f64, u: f64| self.surf(d, z, u);
        for st in &strips {
            let (z0, z1, zm) = (st.z0, st.z1, st.zm);
            let mut j = 0;
            while j < st.cls.len() {
                let c = st.cls[j];
                let mi = mat_of(c, zm, (st.u[j] + st.u[j + 1]) / 2.0);
                let mut j1 = j;
                while j1 + 1 < st.cls.len()
                    && st.cls[j1 + 1] == c
                    && !matches!(st.ld[j1 + 1], Line::U(_))
                    && mat_of(c, zm, (st.u[j1 + 1] + st.u[j1 + 2]) / 2.0) == mi
                {
                    j1 += 1;
                }
                if mi >= 0 && (st.u0[j1 + 1] > st.u0[j] || st.u1[j1 + 1] > st.u1[j]) {
                    let d = depth_of(c);
                    let (a0, a1, b0, b1) = (st.u0[j], st.u0[j1 + 1], st.u1[j], st.u1[j1 + 1]);
                    let a = sd(d, z0, a0);
                    let b = sd(d, z0, a1);
                    let cc = sd(d, z1, b1);
                    let e = sd(d, z1, b0);
                    put(mi, &[a, cc, b]);
                    put(mi, &[a, e, cc]);
                }
                j = j1 + 1;
            }
            for j in 0..st.cls.len().saturating_sub(1) {
                let d1 = depth_of(st.cls[j]);
                let d2 = depth_of(st.cls[j + 1]);
                if d1 != d2 {
                    let mi = wall_mat(st.cls[j], st.cls[j + 1]);
                    if mi >= 0 {
                        let (u0, u1) = (st.u0[j + 1], st.u1[j + 1]);
                        let p = sd(d1, z0, u0);
                        let q = sd(d1, z1, u1);
                        let p2 = sd(d2, z0, u0);
                        let q2 = sd(d2, z1, u1);
                        put(mi, &[p, q, q2]);
                        put(mi, &[p, q2, p2]);
                    }
                }
            }
        }
        let class_at = |l: &[f64], cls: &[i32], u: f64| {
            let mut j = 0;
            while j < cls.len() - 1 && l[j + 1] <= u {
                j += 1;
            }
            cls[j]
        };
        let mut seam = |z: f64, a: Option<&Strip>, b: Option<&Strip>, d_a: f64, d_b: f64| {
            let mut br: Vec<f64> = Vec::new();
            for &x in a.map(|s| s.u1.as_slice()).unwrap_or(&[]).iter().chain(b.map(|s| s.u0.as_slice()).unwrap_or(&[]))
            {
                if !br.contains(&x) {
                    br.push(x);
                }
            }
            br.sort_by(|p, q| p.partial_cmp(q).unwrap());
            for j in 0..br.len().saturating_sub(1) {
                if br[j + 1] - br[j] < 1e-6 {
                    continue;
                }
                let u = (br[j] + br[j + 1]) / 2.0;
                let c_a = a.map_or(-1, |s| class_at(&s.u1, &s.cls, u));
                let c_b = b.map_or(-1, |s| class_at(&s.u0, &s.cls, u));
                let d1 = if a.is_some() { depth_of(c_a) } else { d_a };
                let d2 = if b.is_some() { depth_of(c_b) } else { d_b };
                if (d1 - d2).abs() > 1e-6 {
                    let mi = wall_mat(c_a, c_b);
                    if mi >= 0 {
                        let p = sd(d1, z, br[j]);
                        let q = sd(d1, z, br[j + 1]);
                        let p2 = sd(d2, z, br[j]);
                        let q2 = sd(d2, z, br[j + 1]);
                        put(mi, &[p, q, q2]);
                        put(mi, &[p, q2, p2]);
                    }
                }
            }
        };
        for i in 0..strips.len() - 1 {
            seam(strips[i].z1, Some(&strips[i]), Some(&strips[i + 1]), 0.0, 0.0);
        }
        seam(strips[0].z0, None, Some(&strips[0]), edge_d, 0.0);
        let last = strips.len() - 1;
        seam(strips[last].z1, Some(&strips[last]), None, 0.0, edge_d);
        let mut pos = Vec::new();
        let mut groups = Vec::new();
        for (mi, b) in buckets.iter().enumerate() {
            if let Some(b) = b {
                groups.push((pos.len() / 3, b.len() / 3, mi));
                pos.extend_from_slice(b);
            }
        }
        geom(&pos, &groups)
    }

    /// `glazingExteriorGeo()`: groups 0 grey, 1 glass, 3 the white top; the glass 1.5 cm in.
    pub fn glazing_exterior_geo(&self) -> BufferGeometry {
        self.glazing_patch(
            &|c| if c == 2 { 0.015 } else { 0.0 },
            &|c, z, u| self.exterior_mat(c, z, u),
            &|_, _| 0,
            0.0,
            GZ,
            0.03,
            true,
            true,
        )
    }

    /// `paintPatchGeo()`: the coarse skin behind the glazing split along the white top's line.
    pub fn paint_patch_geo(&self) -> BufferGeometry {
        self.glazing_patch(&|_| 0.0, &|c, z, u| self.exterior_mat(c, z, u), &|_, _| 0, 0.0, PAINT_Z, 0.12, false, true)
    }

    /// `glazingInteriorGeo()`: groups 0 lining, 1 the window frames, 2 the glass (c130cockpit.js's).
    pub fn glazing_interior_geo(&self) -> BufferGeometry {
        self.glazing_patch(
            &|c| {
                if c == 2 {
                    0.02
                } else if c == 1 {
                    0.095
                } else {
                    0.05
                }
            },
            &|c, _, _| c,
            &|_, _| 1,
            0.05,
            GZ,
            0.03,
            true,
            false,
        )
    }

    /// `pinstripeGeo(width = 0.04)`: the dark red ribbon along the white top's line, both sides.
    pub fn pinstripe_geo(&self, width: f64) -> BufferGeometry {
        let h = width / 2.0;
        let mut zs = Vec::new();
        let mut pos: Vec<f64> = Vec::new();
        let mut z = -10.6;
        while z < PAINT_Z[1] {
            zs.push(z);
            z += 0.04;
        }
        let mut i = Self::fi(PAINT_Z[1]);
        while i < FZS.len() - 1 && FZS[i] <= 16.06 {
            let n = m::max(1.0, ((FZS[i + 1] - FZS[i]) / 0.5).ceil()) as usize;
            for kk in 0..n {
                zs.push(FZS[i] + (FZS[i + 1] - FZS[i]) * kk as f64 / n as f64);
            }
            i += 1;
        }
        let rows: Vec<[[f64; 2]; 3]> = zs
            .iter()
            .filter(|&&z| z <= 16.06)
            .map(|&z| {
                let y = self.paint_y(z);
                let uc = if z >= PAINT_Z[1] - 1e-6 { 5.0 } else { self.u_at_y(z, y) };
                [[z, self.u_at_y(z, y + h)], [z, uc], [z, self.u_at_y(z, y - h)]]
            })
            .collect();
        for mi in [0, 1] {
            for i in 0..rows.len() - 1 {
                for j in 0..2 {
                    let q: Vec<[f64; 3]> = [rows[i][j], rows[i][j + 1], rows[i + 1][j + 1], rows[i + 1][j]]
                        .iter()
                        .map(|&[z, u]| self.surf(-0.005, z, if mi == 1 { 26.0 - u } else { u }))
                        .collect();
                    let order: [usize; 6] = if mi == 1 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                    for o in order {
                        pos.extend_from_slice(&q[o]);
                    }
                }
            }
        }
        geom(&pos, &[])
    }

    /// `noseLiningGeo(inset = 0.05)`: the inside of the nose skin, glass left open (c130cockpit.js's).
    pub fn nose_lining_geo(&self, inset: f64) -> BufferGeometry {
        let sh = |f: [f64; 6]| {
            [f[0], f[1] - inset, f[2] + inset, f[3] - inset, m::max(0.05, f[4] - inset), m::max(0.05, f[5] - inset)]
        };
        let (i0, i1) = (Self::fi(-11.98), Self::fi(-6.62));
        let rings: Vec<Vec<[f64; 3]>> = self.fus[i0..=i1].iter().map(|f| full(rr(sh(*f), 0.0))).collect();
        loft(
            &rings,
            &|r, kk| {
                let mi = Self::skin_mat(FZS[i0 + r], FZS[i0 + r + 1], qh(kk));
                if mi == 1 || mi == -2 { -1 } else { 0 }
            },
            -1,
            -1,
        )
    }

    /// `noseGlassGeo()`: the glass panes only (c130cockpit.js's).
    pub fn nose_glass_geo(&self) -> BufferGeometry {
        let i1 = Self::fi(-8.63);
        let rings: Vec<Vec<[f64; 3]>> = self.fus[..=i1].iter().map(|f| full(rr(*f, 0.0))).collect();
        loft(&rings, &|r, kk| if Self::skin_mat(FZS[r], FZS[r + 1], qh(kk)) == 1 { 0 } else { -1 }, -1, -1)
    }
}

// ------------------------------------------------------------------------------------------- the headset

/// What `headsetGeometry(crewGeo)` measures on a seated figure: the highest point, the widest half span at the ears
/// (y between top - 0.15 and top - 0.09), the sum and count of the z of the vertices at that span, and the lips' z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadFit {
    pub top: f64,
    pub hx: f64,
    pub zs: f64,
    pub n: u32,
    pub mz: f64,
}

/// The measurements of crewfig.js `crewGeometry('pilot', 'seated', { arms: 'controls', seed })` for the left pilot
/// (seed 4) and the right (seed 3), as the JS builds them today (tools/golden/models/c130model.mjs records them; the test
/// checks they still hold). Feed [`head_fit`] the figure's positions instead once the program builds the figures.
pub const CREW_HEADS: [HeadFit; 2] = [
    HeadFit {
        top: 0.9521406292915344,
        hx: 0.0874660462141037,
        zs: -5.958260118961334,
        n: 65,
        mz: 0.041944827884435654,
    },
    HeadFit {
        top: 0.9521406292915344,
        hx: 0.08850368112325668,
        zs: -5.1970116049051285,
        n: 56,
        mz: 0.0420122966170311,
    },
];

/// `headsetGeometry`'s measuring half: the fit of a figure from its (Float32) positions.
pub fn head_fit(p: &[f32]) -> HeadFit {
    let n = p.len() / 3;
    let (gx, gy, gz) = (|i: usize| p[i * 3] as f64, |i: usize| p[i * 3 + 1] as f64, |i: usize| p[i * 3 + 2] as f64);
    let mut top: f64 = -9.0;
    for i in 0..n {
        top = m::max(top, gy(i));
    }
    let mut hx: f64 = 0.0;
    for i in 0..n {
        let y = gy(i);
        if y > top - 0.15 && y < top - 0.09 {
            hx = m::max(hx, gx(i).abs());
        }
    }
    let (mut zs, mut cnt) = (0.0, 0);
    for i in 0..n {
        let y = gy(i);
        if y > top - 0.15 && y < top - 0.09 && gx(i).abs() > hx - 0.012 {
            zs += gz(i);
            cnt += 1;
        }
    }
    let mut mz: f64 = -9.0;
    for i in 0..n {
        let y = gy(i);
        if y > top - 0.22 && y < top - 0.18 && gx(i).abs() < 0.03 {
            mz = m::max(mz, gz(i));
        }
    }
    HeadFit { top, hx, zs, n: cnt, mz }
}

/// `headsetGeometry(crewGeo)`: the H-series headset (two ear cups and yokes, the band over the cap, the boom mike).
pub fn headset_geometry(f: &HeadFit) -> BufferGeometry {
    let top = f.top;
    let ey = top - 0.13;
    let ez = if f.n > 0 { f.zs / f.n as f64 } else { 0.0 };
    let ex = f.hx + 0.014;
    let mut parts = Vec::new();
    for s in [-1.0, 1.0] {
        let mut c = cylinder_geometry(0.043, 0.047, 0.032, 12.0);
        c.rotate_z(PI / 2.0);
        c.translate(s * ex, ey, ez);
        parts.push(c);
        let mut b = box_geometry(0.012, 0.05, 0.016);
        b.translate(s * (ex + 0.004), ey + 0.06, ez);
        parts.push(b);
    }
    let mut t = torus_geometry(1.0, 0.009, 5.0, 18.0, PI);
    t.scale(ex, top + 0.012 - (ey + 0.08), 1.0);
    t.translate(0.0, ey + 0.08, ez);
    parts.push(t);
    let a = v(ex - 0.006, ey - 0.012, ez + 0.02);
    let b = v(0.028, top - 0.2, f.mz + 0.018);
    let d = b.sub(a);
    let mut c = cylinder_geometry(0.004, 0.004, d.length(), 5.0);
    c.apply_quaternion(Quaternion::from_unit_vectors(v(0.0, 1.0, 0.0), d.normalize()));
    let mid = a.add(b).multiply_scalar(0.5);
    c.translate(mid.x, mid.y, mid.z);
    parts.push(c);
    let mut sp = sphere_geometry(0.012, 8.0, 6.0);
    sp.scale(1.2, 1.0, 1.0);
    sp.translate(b.x, b.y, b.z);
    parts.push(sp);
    merge(&mut parts)
}

// ------------------------------------------------------------------------------------------- the model

/// What `animate(S, dt, time, inside)` reads.
#[derive(Clone, Debug, PartialEq)]
pub struct C130Look {
    /// `S.eng`: per engine (N, beta deg); None: absent (every engine `{ N: 0, beta: 92.5 }`)
    pub eng: Option<[(f64, Option<f64>); 4]>,
    pub flap: f64,
    pub ail: f64,
    pub ele: f64,
    pub rud: f64,
    /// `S.gear ?? 1`
    pub gear: f64,
    pub wow: Option<[f64; 5]>,
    pub steer: f64,
    pub ramp: f64,
    pub door: Option<[f64; 2]>,
    /// 'off' | 'red' | 'green'
    pub jump_light: &'static str,
}

impl Default for C130Look {
    fn default() -> Self {
        C130Look {
            eng: None,
            flap: 0.0,
            ail: 0.0,
            ele: 0.0,
            rud: 0.0,
            gear: 1.0,
            wow: None,
            steer: 0.0,
            ramp: 0.0,
            door: None,
            jump_light: "off",
        }
    }
}

/// One propeller.
#[derive(Clone, Debug)]
pub struct Prop {
    pub p: ObjId,
    pub spin: ObjId,
    pub blades: Vec<ObjId>,
    pub disc: ObjId,
    /// the blur disc's base material
    pub disc_m: String,
    pub psi: f64,
}

/// A control surface on its own axis (flaps, ailerons).
#[derive(Clone, Debug)]
pub struct Surface {
    pub g: ObjId,
    pub axis: Vector3,
    pub mesh: ObjId,
    pub s: f64,
    /// `userData.p0`: the rest position, kept at the first animate
    pub p0: Option<Vector3>,
}

/// A paratroop door with its platform and air deflector.
#[derive(Clone, Debug)]
pub struct ParaDoor {
    pub d: ObjId,
    pub s: f64,
    pub plat: ObjId,
    pub defl: ObjId,
}

/// What `buildC130Mesh` returns, with the animation state.
pub struct C130 {
    pub model: Model,
    pub shell: Vec<ObjId>,
    pub props: Vec<Prop>,
    pub flaps: Vec<Surface>,
    pub ails: Vec<Surface>,
    pub elevs: Vec<ObjId>,
    pub rudder: ObjId,
    /// main gear legs: group, strut, wheel, rest height
    pub main_g: Vec<(ObjId, ObjId, ObjId, f64)>,
    pub nose_gear: ObjId,
    pub nose_strut: ObjId,
    pub nose_steer: ObjId,
    pub nose_doors: [ObjId; 2],
    pub ramp: ObjId,
    pub cargo_door: ObjId,
    pub para_doors: Vec<ParaDoor>,
    pub beacons: Vec<ObjId>,
    /// the nav lights and the base material each shows when on
    pub navs: Vec<(ObjId, String)>,
    /// jump lights (red, green) per door and their base materials
    pub jump_lights: Vec<[(ObjId, String); 2]>,
    pub seats_down: ObjId,
    pub seats_up: ObjId,
    pub crew: Vec<ObjId>,
    pub lods: Vec<LodEntry>,
    pub canvases: Vec<CanvasTex>,
    mats: C130Mats,
}

struct C130Mats {
    beacon: String,
    beacon_off: String,
    nav_off: String,
}

fn canvas_list() -> Vec<CanvasTex> {
    let c = |key: &str, w: u32, h: u32, recipe: &str| CanvasTex {
        key: key.into(),
        width: w,
        height: h,
        recipe: recipe.into(),
    };
    let t = |s: &str, px: u32| {
        format!(
            "\"{s}\", bold {px}px \"Arial Narrow\", Arial, sans-serif, #141414, with chipped-paint flecks (Math.random)"
        )
    };
    vec![
        c("blur", 128, 128, "the prop blur disc: a radial gradient, dark grey with a yellow tip ring"),
        c("marines", 512, 96, &t("MARINES", 82)),
        c("qb", 256, 192, &t("QB", 170)),
        c("buno", 256, 96, "\"160021\" bold 40px over \"VMGR-352\" bold 30px, #141414"),
        c("navy", 512, 64, &t("U.S. MARINE CORPS", 44)),
        c("star", 256, 128, "the 1947 star-and-bar with red stripe, true proportions, scuffs (Math.random)"),
        c("nostep", 256, 48, "\"NO STEP\" bold 34px #2a2a2a"),
        c("rescue", 256, 96, "four nested #d84a18 strokes and \"RESCUE\" bold 26px"),
        c(
            "propwarn",
            64,
            512,
            "the red prop warning band with white border, \"DANGER  PROPELLER\" bold 26px Arial rotated",
        ),
        c("walk", 256, 32, "two black walkway edge lines"),
    ]
}

/// `buildC130Mesh()`; `heads`: the two pilots' head fits ([`CREW_HEADS`] for the figures the JS builds).
pub fn build_c130_mesh(heads: &[HeadFit; 2]) -> C130 {
    let cg = C130Geo::new();
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "c130".to_string();
    let mv = |md: &mut Model, key: &str, c: u32, extra: Opts<'static>| {
        let o = Opts { vertex_colors: Some(true), rk: Rk::Spec { role: None, detail: DetailSpec::Base }, ..extra };
        k::m_mat(md, key, c, &o)
    };
    let role = |r: &'static str| Opts { rk: Rk::Role(r), ..Opts::default() };
    let grey = mv(&mut md, "grey", 0xa9adb0, Opts::default());
    let white = mv(&mut md, "white", 0xe6e6e1, Opts::default());
    let radome = mv(&mut md, "radome", 0x555a5e, Opts::default());
    let black = k::m_mat(&mut md, "black", 0x16181a, &Opts { shininess: Some(6.0), ..role("dark") });
    let dark = k::m_mat(&mut md, "dark", 0x2a2d30, &Opts::default());
    let metal = k::m_mat(&mut md, "metal", 0x6d7175, &Opts { shininess: Some(50.0), ..Opts::default() });
    let tyre = k::m_mat(&mut md, "tyre", 0x1b1b1b, &Opts { shininess: Some(4.0), ..role("rubber") });
    let hub = k::m_mat(&mut md, "hub", 0x8a8e90, &Opts::default());
    let gear = mv(&mut md, "gear", 0x9a9fa3, Opts::default());
    let prop_m = k::m_mat(&mut md, "prop", 0x1e1f20, &Opts { shininess: Some(22.0), ..Opts::default() });
    let tip_m = k::m_mat(&mut md, "tip", 0xe2c21a, &Opts::default());
    let spinner = mv(&mut md, "spinner", 0xa3a7aa, Opts::default());
    let nac_m = mv(&mut md, "nac", 0xa5a9ac, Opts::default());
    let wing_m = mv(&mut md, "wing", 0xa7abae, Opts::default());
    let tail_m = mv(&mut md, "tail", 0xa9adb0, Opts::default());
    let inner = k::m_mat(&mut md, "inner", 0x5d645a, &Opts { side: Some(Side::Back), ..Opts::default() });
    let floor = k::m_mat(&mut md, "floor", 0x2e3236, &role("rubber"));
    let seat = k::m_mat(&mut md, "seat", 0x8a2b22, &role("fabric"));
    let ramp_m = mv(&mut md, "ramp", 0x9fa3a6, Opts { side: Some(Side::Double), ..Opts::default() });
    let glass = {
        let mut gl = gm::glass(&GlassOpts { color: 0x8aa4b0, opacity: 0.3, ..GlassOpts::default() });
        gl.key = "glass".into();
        md.add_material(gl)
    };
    let port = k::m_mat(&mut md, "port", 0x1d2a33, &Opts { shininess: Some(90.0), ..role("lamp") });
    let deck = k::m_mat(&mut md, "deck", 0x26292b, &Opts { side: Some(Side::Double), ..Opts::default() });
    let mut body = Bucket::default();
    let mut front = Bucket::default();
    let shell_g = group(&mut md, g, "shell", 0.0, 0.0, 0.0);
    let mut far_parts: Vec<BufferGeometry> = Vec::new();

    // ---- fuselage
    let rings: Vec<Vec<[f64; 3]>> = cg.fus.iter().map(|f| full(rr(*f, 0.0))).collect();
    let skin = |a: usize| move |r: usize, kk: usize| C130Geo::skin_mat(FZS[a + r], FZS[a + r + 1], qh(kk));
    let f_mats = [grey.as_str(), glass.as_str(), black.as_str(), white.as_str(), radome.as_str()];
    let i_n = C130Geo::fi(-9.33);
    {
        let mut geo = loft(&rings[..=i_n], &skin(0), 4, -1);
        apply_wear(&mut geo, "skin", None);
        mesh(&mut md, geo, &f_mats, shell_g, "noseSkin");
    }
    {
        let mut geo = cg.glazing_exterior_geo();
        apply_wear(&mut geo, "skin", None);
        mesh(&mut md, geo, &f_mats, shell_g, "noseGlazing");
    }
    {
        let mut geo = loft(&rings[i_n..], &skin(i_n), -1, 0);
        apply_wear(&mut geo, "skin", None);
        mesh(&mut md, geo, &f_mats, g, "fuselage");
    }
    {
        let mut geo = cg.paint_patch_geo();
        apply_wear(&mut geo, "skin", None);
        mesh(&mut md, geo, &f_mats, g, "paintPatch");
    }
    let pin_m = k::m_mat(
        &mut md,
        "",
        0x6a1c1e,
        &Opts {
            shininess: Some(12.0),
            polygon_offset: Some(true),
            polygon_offset_factor: Some(-2.0),
            polygon_offset_units: Some(-2.0),
            ..Opts::default()
        },
    );
    let pinstripe = mesh(&mut md, cg.pinstripe_geo(0.04), &[&pin_m], g, "pinstripe");
    let lining = |a: usize| {
        move |r: usize, kk: usize| {
            let mi = C130Geo::skin_mat(FZS[a + r], FZS[a + r + 1], qh(kk));
            if mi == -1 || mi == 1 { -1 } else { 0 }
        }
    };
    let (i_h0, i_h1) = (C130Geo::fi(-6.62), C130Geo::fi(16.1));
    mesh(&mut md, loft(&rings[i_h0..=i_h1], &lining(i_h0), -1, -1), &[&inner], g, "holdLining");
    body.add(box_g(3.02, 0.08, 14.55, 0.0, -1.49, -1.37), &floor, None);
    let (e0, e1) = (C130Geo::fi(-8.63), C130Geo::fi(-6.62));
    mesh(&mut md, loft(&rings[e0..=e1], &lining(e0), -1, -1), &[&inner], g, "entryLining");
    {
        let sect = |z: f64, inset: f64| {
            let f = cg.fus[C130Geo::fi(z)];
            let ff = [f[0], f[1] - inset, f[2] + inset, f[3] - inset, f[4], f[5]];
            full(rr(ff, 0.0))
        };
        let below = |pts: &[[f64; 3]], yc: f64| {
            let mut out: Vec<[f64; 2]> = Vec::new();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if a[1] <= yc {
                    out.push([a[0], a[1]]);
                }
                if (a[1] - yc) * (b[1] - yc) < 0.0 {
                    out.push([a[0] + (b[0] - a[0]) * (yc - a[1]) / (b[1] - a[1]), yc]);
                }
            }
            out
        };
        let fwd = below(&sect(-8.63, 0.05), -0.3);
        let mut sg =
            shape_geometry(&Shape::from_points(&fwd.iter().map(|p| Vector2::new(p[0], p[1])).collect::<Vec<_>>()), 12);
        sg.translate(0.0, 0.0, -8.58);
        body.add(sg, &deck, None);
        let mut blk =
            Shape::from_points(&sect(-6.62, 0.05).iter().map(|p| Vector2::new(p[0], p[1])).collect::<Vec<_>>());
        let mut door = Path::new();
        door.move_to(-1.4, -1.44);
        door.line_to(-0.5, -1.44);
        door.line_to(-0.5, -0.42);
        door.line_to(-1.4, -0.42);
        door.close_path();
        blk.holes.push(door);
        let mut bg = shape_geometry(&blk, 12);
        bg.translate(0.0, 0.0, -6.64);
        let blk_m = k::m_mat(&mut md, "", 0x6f776a, &Opts { side: Some(Side::Double), ..Opts::default() });
        body.add(bg, &blk_m, None);
        let lad_m = k::m_mat(&mut md, "", 0x8a8f93, &Opts::default());
        for x in [-1.25, -0.6] {
            let mut c = cylinder_geometry(0.02, 0.02, 1.52, 6.0);
            c.rotate_x(-0.66);
            c.translate(x, -0.87, -7.2);
            body.add(c, &lad_m, None);
        }
        for i in 1..5 {
            let t = i as f64 / 5.0;
            body.add(box_g(0.6, 0.025, 0.09, -0.925, -1.45 + t * 1.17, -6.75 - t * 0.93), &lad_m, None);
        }
    }
    {
        let x_at = |f: [f64; 6], y: f64| {
            let p = rr(f, 0.0);
            for i in 1..p.len() {
                let ([x0, y0, _], [x1, y1, _]) = (p[i - 1], p[i]);
                if (y0 - y) * (y1 - y) <= 0.0 && y0 != y1 {
                    return x0 + (x1 - x0) * (y - y0) / (y1 - y0);
                }
            }
            0.0
        };
        let fy = -0.28;
        let l: Vec<[f64; 2]> = FZS
            .iter()
            .filter(|&&z| (-11.53..=-6.62).contains(&z))
            .map(|&z| [x_at(cg.fus[C130Geo::fi(z)], fy) - 0.04, z])
            .collect();
        let mut pts: Vec<Vector2> = l.iter().map(|&[x, z]| Vector2::new(x, z)).collect();
        pts.extend(l.iter().rev().map(|&[x, z]| Vector2::new(-x, z)));
        let mut sg = shape_geometry(&Shape::from_points(&pts), 12);
        sg.rotate_x(PI / 2.0);
        sg.translate(0.0, fy, 0.0);
        front.add(sg, &deck, None);
    }
    // troop seats
    let mut seat_b = Bucket::default();
    let mut seat_sb = Bucket::default();
    for x in [-1.72, -0.25, 0.25, 1.72] {
        seat_b.add(box_g(0.42, 0.05, 11.0, x, -1.0, -1.115), &seat, None);
        let sx: f64 = if x.abs() > 1.0 { m::sign(x) * 0.2 } else { -m::sign(x) * 0.2 };
        seat_b.add(box_g(0.05, 0.5, 11.0, x + sx, -0.7, -1.115), &seat, None);
    }
    let wall_m = k::m_mat(&mut md, "", 0x5d645a, &Opts::default());
    for s in [-1.0, 1.0] {
        seat_sb.add(box_g(0.05, 0.5, 11.0, s * 1.92, -0.05, -1.115), &seat, None);
        seat_sb.add(box_g(0.06, 0.42, 11.0, s * 1.87, -0.07, -1.115), &seat, None);
        seat_sb.add(box_g(0.03, 1.0, 11.0, s * 1.57, -0.99, -1.115), &wall_m, None);
        seat_sb.add(box_g(0.36, 0.03, 11.0, s * 1.74, -0.49, -1.115), &wall_m, None);
    }
    let seats_down = group(&mut md, g, "troopSeats", 0.0, 0.0, 0.0);
    let seats_up = group(&mut md, g, "troopSeatsStowed", 0.0, 0.0, 0.0);
    seat_b.flush(&mut md, seats_down, "seats");
    seat_sb.flush(&mut md, seats_up, "seatsStowed");
    md.graph[seats_up].visible = false;
    // portholes, crew door, hatches
    let port_g = circle_geometry(0.17, 10.0, 0.0, 2.0 * PI);
    for s in [-1.0, 1.0] {
        for z in [-6.5, -5.38, 2.52, 3.55] {
            let mut p = port_g.clone();
            p.rotate_y(s * PI / 2.0);
            p.translate(s * 2.232, 0.15, z);
            body.add(p, &port, None);
        }
    }
    let cd_m = k::m_mat(&mut md, "", 0x7d8184, &Opts::default());
    body.add(box_g(0.03, 1.5, 0.75, -2.205, -1.05, -7.72), &cd_m, None);
    body.add(box_g(0.035, 0.06, 0.3, -2.215, -0.9, -7.5), &dark, None);
    for z in [-5.5, 4.6] {
        let hm = k::m_mat(&mut md, "", 0x8e9295, &Opts::default());
        body.add(box_g(0.95, 0.03, 0.75, 0.0, 1.98, z), &hm, None);
    }
    // sponsons
    let sp_z: [[f64; 2]; 8] =
        [[-3.42, 0.05], [-2.95, 0.55], [-2.3, 0.92], [-1.5, 1.0], [2.3, 1.0], [3.05, 0.9], [3.5, 0.55], [3.8, 0.08]];
    let sp_x: [[f64; 2]; 8] = [
        [2.2, -0.05],
        [2.45, -0.25],
        [2.62, -0.6],
        [2.68, -1.1],
        [2.62, -1.5],
        [2.42, -1.75],
        [2.05, -1.87],
        [1.7, -1.97],
    ];
    for s in [-1.0, 1.0] {
        let mut rs: Vec<Vec<[f64; 3]>> = sp_z
            .iter()
            .map(|&[z, kk]| sp_x.iter().map(|&[x, y]| [s * (2.2 + (x - 2.2) * kk), y, z]).collect())
            .collect();
        if s < 0.0 {
            for r in rs.iter_mut() {
                r.reverse();
            }
        }
        far_parts.push(body.add(loft(&rs, &|_, _| 0, 0, 0), &grey, Some("skin")));
    }
    {
        let fa: [[f64; 3]; 7] = [
            [-1.75, 0.0, 1.0],
            [-1.25, 0.2, 1.55],
            [-0.4, 0.37, 1.8],
            [1.5, 0.41, 1.85],
            [3.2, 0.32, 1.8],
            [4.2, 0.12, 1.45],
            [4.9, 0.0, 0.9],
        ];
        let rs: Vec<Vec<[f64; 3]>> =
            fa.iter().map(|&[z, h, w]| full(rr([z, ROOF + h, ROOF - 0.55, w, m::min(w, 1.4), 0.05], 0.0))).collect();
        far_parts.push(body.add(loft(&rs, &|_, _| 0, 0, 0), &grey, Some("skin")));
    }
    body.add(rod_g([0.0, 2.32, -5.5], [0.0, 2.87, -4.8], 0.05, 0.0), &black, None);
    body.add(box_g(0.06, 0.45, 0.6, 0.0, 2.22, -3.1), &black, None);
    body.add(box_g(0.04, 0.35, 0.5, 0.0, -2.2, -4.0), &black, None);
    body.add(box_g(0.04, 0.35, 0.5, 0.0, -2.2, 4.0), &black, None);
    front.add(rod_g([0.0, 1.97, -9.43], [0.0, 2.27, -8.93], 0.04, 0.0), &black, None);
    front.add(rod_g([-1.06, -0.15, -11.2], [-1.2, -0.15, -11.65], 0.03, 5.0), &metal, None);
    front.add(rod_g([1.06, -0.15, -11.2], [1.2, -0.15, -11.65], 0.03, 5.0), &metal, None);

    // ---- wing
    let ws: [[f64; 5]; 3] =
        [[0.0, -1.23, 4.93, 1.66, 0.86], [5.75, -1.23, 4.93, 1.66, 0.84], [20.22, -0.89, 2.13, 2.30, 0.26]];
    let wing_at = |x: f64| -> [f64; 5] {
        let mut i = 0;
        while i < ws.len() - 2 && x > ws[i + 1][0] {
            i += 1;
        }
        let (a, b) = (ws[i], ws[i + 1]);
        let t = (x - a[0]) / (b[0] - a[0]);
        let mut o = [0.0; 5];
        for kk in 0..5 {
            o[kk] = a[kk] + (b[kk] - a[kk]) * t;
        }
        o
    };
    let af: [[f64; 2]; 7] =
        [[0.0, 0.0], [0.02, 0.32], [0.08, 0.62], [0.2, 0.9], [0.35, 1.0], [0.55, 0.88], [0.72, 0.62]];
    let section = |x: f64| -> Vec<[f64; 3]> {
        let [_, le, c, ym, t] = wing_at(x.abs());
        let (mut top, mut bot) = (Vec::new(), Vec::new());
        for [u, f] in af {
            if u > 0.72 + 1e-6 {
                break;
            }
            top.push([x, ym + t * 0.55 * f, le + u * c]);
            bot.push([x, ym - t * 0.45 * f - 0.05 * t * u, le + u * c]);
        }
        top.reverse();
        top.extend_from_slice(&bot[1..]);
        top
    };
    for s in [-1.0, 1.0] {
        let xs = [0.0, 2.2, 5.08 - 0.85, 5.75, 7.6, 10.18 - 0.85, 10.18 + 0.85, 14.0, 17.0, 20.22].map(|x| s * x);
        let mut rs: Vec<Vec<[f64; 3]>> = xs.iter().map(|&x| section(x)).collect();
        if s < 0.0 {
            rs.reverse();
        }
        let geo = loft(&rs, &|_, _| 0, if s > 0.0 { -1 } else { 0 }, if s > 0.0 { 0 } else { -1 });
        far_parts.push(body.add(geo, &wing_m, Some("wing")));
        let [_, le, c, ym, t] = wing_at(20.22);
        let mut sp = sphere_geometry(1.0, 10.0, 6.0);
        sp.scale(0.18, t * 0.45, c * 0.5);
        sp.translate(s * 20.27, ym + 0.02, le + c * 0.5);
        body.add(sp, &wing_m, Some("wing"));
    }
    let mut flaps = Vec::new();
    let mut ails = Vec::new();
    let surf_slab =
        |md: &mut Model, x0: f64, x1: f64, u0: f64, u1: f64, name: &str, mat: &str| -> (ObjId, Vector3, ObjId) {
            let seg = |x: f64, u: f64| {
                let [_, le, c, ym, t] = wing_at(x.abs());
                [le + u * c, ym - 0.06 * t, t]
            };
            let (a0, a1, b1, b0) = (seg(x0, u0), seg(x1, u0), seg(x1, u1), seg(x0, u1));
            let hinge = v(x0, a0[1], a0[0]);
            let poly = [[x0, a0[0], a0[2] * 0.5], [x1, a1[0], a1[2] * 0.5], [x1, b1[0], 0.03], [x0, b0[0], 0.03]];
            let mut geo = slab(&poly, |x, z, w| {
                let [_, le, c, ym, t] = wing_at(x.abs());
                let yy = ym - 0.06 * t + w;
                [x - hinge.x, yy - hinge.y + (z - le - u0 * c) * -0.04, z - hinge.z]
            });
            let gg = group(md, g, name, hinge.x, hinge.y, hinge.z);
            let dir = v(x1 - x0, a1[1] - a0[1], a1[0] - a0[0]).normalize();
            apply_wear(&mut geo, "wing", Some([hinge.x, hinge.y, hinge.z]));
            let mm = mesh(md, geo, &[mat], gg, &format!("{name}Skin"));
            (gg, dir, mm)
        };
    for s in [-1.0, 1.0] {
        for [x0, x1] in [[2.3, 9.0], [9.0, 14.0]] {
            let (gg, axis, mm) = surf_slab(&mut md, s * x0, s * x1, 0.72, 1.0, "flap", &wing_m);
            flaps.push(Surface { g: gg, axis, mesh: mm, s, p0: None });
        }
        let (gg, axis, mm) =
            surf_slab(&mut md, s * 14.05, s * 19.9, 0.72, 1.0, if s < 0.0 { "aileronL" } else { "aileronR" }, &wing_m);
        ails.push(Surface { g: gg, axis, mesh: mm, s, p0: None });
    }
    // ---- nacelles
    let nac: [[f64; 4]; 8] = [
        [-2.65, 0.42, 0.45, 0.0],
        [-2.25, 0.48, 0.58, -0.03],
        [-1.4, 0.52, 0.72, -0.07],
        [0.1, 0.52, 0.78, -0.08],
        [2.0, 0.5, 0.75, -0.05],
        [3.4, 0.42, 0.58, 0.08],
        [4.15, 0.26, 0.36, 0.22],
        [4.6, 0.1, 0.14, 0.3],
    ];
    let nac_ring = |x0: f64, [z, w, h, dy]: [f64; 4]| -> Vec<[f64; 3]> {
        (0..=14)
            .map(|i| {
                let a = i as f64 / 14.0 * PI * 2.0;
                let ca = m::cos(a);
                [x0 + m::sin(a) * w, C130M::ENG_Y + dy + ca * h * (if ca < 0.0 { 1.05 } else { 0.95 }), z]
            })
            .collect()
    };
    for ex in C130M::ENG_X {
        let rs: Vec<Vec<[f64; 3]>> = nac.iter().map(|n| nac_ring(ex, *n)).collect();
        far_parts.push(body.add(loft(&rs, &|_, _| 0, 0, 0), &nac_m, Some("nacelle")));
        let mut ci = sphere_geometry_with(SphereParams {
            radius: 1.0,
            width_segments: 10.0,
            height_segments: 6.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: 0.0,
            theta_length: PI / 2.0,
        });
        ci.scale(0.36, 0.26, 0.5);
        ci.rotate_x(PI / 2.0);
        ci.translate(ex, C130M::ENG_Y - 0.48, -2.95);
        body.add(ci, &dark, None);
        body.add(box_g(0.44, 0.22, 0.6, ex, C130M::ENG_Y - 0.55, -2.85), &black, None);
        let [_, wle, wc, wym, wt] = wing_at(ex.abs());
        let te = wle + wc;
        let ey = wym + wt * 0.3;
        let mut tp = cyl_z(0.22, 0.25, 0.7, 10.0, true);
        tp.rotate_x(-0.25);
        tp.translate(ex + 0.22, ey, te - 0.45);
        let tpm = k::m_mat(&mut md, "", 0x2f2c29, &Opts { side: Some(Side::Double), ..Opts::default() });
        body.add(tp, &tpm, None);
        let mut cc = circle_geometry(0.2, 10.0, 0.0, 2.0 * PI);
        cc.rotate_x(-0.25);
        cc.translate(ex + 0.22, ey + 0.09, te - 0.1);
        body.add(cc, &black, None);
        let sm = k::m_mat(&mut md, "", 0x8b8f92, &Opts::default());
        body.add(box_g(0.03, 0.55, 1.6, ex - 0.53, C130M::ENG_Y, -0.55), &sm, None);
    }
    for s in [-1.0, 1.0] {
        let mut a = cyl_z(0.38, 0.32, 4.2, 12.0, false);
        a.translate(s * 13.4, 0.76, 0.35);
        body.add(a, &grey, Some("nacelle"));
        let mut b = cone_geometry(0.38, 0.9, 12.0);
        b.rotate_x(-PI / 2.0);
        b.translate(s * 13.4, 0.76, -2.2);
        body.add(b, &grey, Some("nacelle"));
        let mut c = cyl_z(0.18, 0.05, 0.6, 8.0, true);
        c.translate(s * 13.4, 0.76, 2.7);
        body.add(c, &dark, None);
        body.add(box_g(0.12, 0.7, 2.0, s * 13.4, 1.45, 0.15), &grey, Some("nacelle"));
        let mut d = circle_geometry(0.3, 10.0, 0.0, 2.0 * PI);
        d.translate(s * 13.4, 0.76, 3.0);
        let dm = k::m_mat(&mut md, "", 0xd8d8d0, &Opts::default());
        body.add(d, &dm, None);
        let mut e = cyl_z(0.62, 0.62, 5.6, 12.0, false);
        e.translate(s * 7.63, 0.35, 0.7);
        far_parts.push(body.add(e, &grey, Some("nacelle")));
        let mut f = sphere_geometry(0.62, 12.0, 6.0);
        f.scale(1.0, 1.0, 2.0);
        f.translate(s * 7.63, 0.35, -2.1);
        body.add(f, &grey, Some("nacelle"));
        let mut h = sphere_geometry(0.62, 12.0, 6.0);
        h.scale(1.0, 1.0, 2.4);
        h.translate(s * 7.63, 0.35, 3.5);
        body.add(h, &grey, Some("nacelle"));
        body.add(box_g(0.14, 0.6, 2.6, s * 7.63, 1.15, 0.7), &grey, Some("nacelle"));
    }

    // ---- empennage
    let fin: [[f64; 3]; 10] = [
        [5.43, 1.9, 0.3],
        [8.0, 2.3, 0.4],
        [9.47, 2.58, 0.48],
        [10.73, 2.88, 0.5],
        [11.24, 3.59, 0.46],
        [11.99, 4.98, 0.4],
        [12.96, 7.51, 0.3],
        [13.5, 8.52, 0.22],
        [14.9, 8.52, 0.18],
        [14.9, 1.9, 0.36],
    ];
    far_parts.push(body.add(slab(&fin, |z, y, w| [w, y, z]), &white, Some("skin")));
    {
        let mut c = sphere_geometry(1.0, 10.0, 6.0);
        c.scale(0.11, 0.5, 0.99);
        c.translate(0.0, 8.52, 14.48);
        body.add(c, &white, Some("skin"));
    }
    let rud_g = group(&mut md, g, "rudder", 0.0, 1.95, 14.9);
    {
        let mut rg =
            slab(&[[0.0, 0.0, 0.32], [6.57, 0.0, 0.18], [6.52, 0.51, 0.05], [0.0, 1.78, 0.07]], |a, b, w| [w, a, b]);
        apply_wear(&mut rg, "skin", Some([0.0, 1.95, 14.9]));
        mesh(&mut md, rg, &[&white], rud_g, "rudderSkin");
    }
    let tpy = 1.57;
    let mut elevs = Vec::new();
    for s in [-1.0, 1.0] {
        let tp = [[s * 0.6, 11.81, 0.42], [s * 8.03, 13.54, 0.2], [s * 8.03, 14.75, 0.12], [s * 0.6, 14.75, 0.3]];
        far_parts.push(body.add(slab(&tp, |x, z, w| [x, tpy + w, z]), &tail_m, Some("skin")));
        let mut c = sphere_geometry(1.0, 8.0, 4.0);
        c.scale(0.12, 0.1, 0.95);
        c.translate(s * 8.05, tpy, 14.48);
        body.add(c, &tail_m, Some("skin"));
        let e_g = group(&mut md, g, "elevator", s * 1.59, tpy, 14.75);
        let e_len = 6.26;
        let mut eg =
            slab(&[[0.0, 0.0, 0.26], [s * e_len, 0.0, 0.1], [s * e_len, 0.68, 0.03], [0.0, 1.29, 0.05]], |x, z, w| {
                [x, w, z]
            });
        apply_wear(&mut eg, "skin", Some([s * 1.59, tpy, 14.75]));
        mesh(&mut md, eg, &[&tail_m], e_g, if s < 0.0 { "elevatorLSkin" } else { "elevatorRSkin" });
        elevs.push(e_g);
    }

    // ---- props
    let mut props = Vec::new();
    let blade_shape: [[f64; 3]; 12] = [
        [0.32, -0.12, 0.1],
        [0.55, -0.2, 0.08],
        [1.1, -0.27, 0.06],
        [1.6, -0.27, 0.045],
        [1.85, -0.22, 0.035],
        [2.0, -0.1, 0.025],
        [2.05, 0.05, 0.02],
        [2.0, 0.18, 0.025],
        [1.6, 0.27, 0.04],
        [1.1, 0.29, 0.05],
        [0.55, 0.22, 0.07],
        [0.32, 0.12, 0.09],
    ];
    let bp: Vec<[f64; 3]> = blade_shape.iter().filter(|p| p[0] <= 1.86).copied().collect();
    let blade_g = slab(&bp, |r, c, w| [c, r, w]);
    let tip_shape =
        [[1.85, -0.22, 0.035], [2.0, -0.1, 0.025], [2.05, 0.05, 0.02], [2.0, 0.18, 0.025], [1.85, 0.25, 0.03]];
    let tip_g = slab(&tip_shape, |r, c, w| [c, r, w]);
    for kk in 0..4 {
        let p = group(&mut md, g, &format!("prop{kk}"), C130M::ENG_X[kk], C130M::ENG_Y, C130M::PROP_Z);
        let spin = group(&mut md, p, "spin", 0.0, 0.0, 0.0);
        let mut sg = sphere_geometry_with(SphereParams {
            radius: 1.0,
            width_segments: 12.0,
            height_segments: 6.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: 0.0,
            theta_length: PI / 2.0,
        });
        sg.scale(0.45, 0.45, 0.85);
        sg.rotate_x(-PI / 2.0);
        let sp = mesh(&mut md, sg, &[&spinner], spin, "spinner");
        md.graph[sp].position.z = -0.1;
        let sa = mesh(&mut md, cyl_z(0.47, 0.5, 0.5, 12.0, false), &[&spinner], spin, "spinnerAft");
        md.graph[sa].position.z = 0.2;
        let mut blades = Vec::new();
        for b in 0..4 {
            let arm = group(&mut md, spin, "arm", 0.0, 0.0, 0.0);
            rot(&mut md, arm, |e| e.z = b as f64 * PI / 2.0);
            let pitch = group(&mut md, arm, "pitch", 0.0, 0.0, 0.0);
            mesh(&mut md, blade_g.clone(), &[&prop_m], pitch, "blade");
            mesh(&mut md, tip_g.clone(), &[&tip_m], pitch, "bladeTip");
            let mut cuff = cyl_z(0.13, 0.13, 0.36, 8.0, false);
            cuff.rotate_x(PI / 2.0);
            cuff.translate(0.0, 0.35, 0.0);
            mesh(&mut md, cuff, &[&prop_m], pitch, "cuff");
            blades.push(pitch);
        }
        let disc_m = md.add_material(Material {
            kind: MaterialKind::Basic,
            map: Some("blur".into()),
            transparent: true,
            opacity: 0.0,
            depth_write: false,
            side: Side::Double,
            ..Material::default()
        });
        let disc = mesh(&mut md, circle_geometry(C130M::PROP_R, 40.0, 0.0, 2.0 * PI), &[&disc_m], p, "propDisc");
        md.scene.meshes.get_mut(&disc).unwrap().render_order = 3.0;
        md.graph[disc].position.z = -0.02;
        props.push(Prop { p, spin, blades, disc, disc_m, psi: kk as f64 * 0.7 });
    }

    // ---- gear
    let mut main_g = Vec::new();
    let wheel_geo = cyl_x(C130M::MAIN_WHEEL_R, 0.5, 14.0);
    let hub_geo = cyl_x(0.32, 0.52, 10.0);
    for i in 0..4 {
        let [x, y, z] = C130M::GEAR_MAIN[i];
        let gg = group(&mut md, g, &format!("mainGear{i}"), x, y + C130M::MAIN_WHEEL_R, z);
        let strut = group(&mut md, gg, "strut", 0.0, 0.0, 0.0);
        let mut o = cylinder_geometry(0.11, 0.11, 1.3, 8.0);
        o.translate(0.0, 0.65, 0.0);
        mesh(&mut md, o, &[&gear], strut, "oleo");
        let mut c = cylinder_geometry(0.15, 0.15, 0.5, 8.0);
        c.translate(0.0, 1.15, 0.0);
        mesh(&mut md, c, &[&gear], gg, "cylinder");
        let wl = group(&mut md, strut, "wheel", 0.0, 0.0, 0.0);
        mesh(&mut md, wheel_geo.clone(), &[&tyre], wl, "tyre");
        mesh(&mut md, hub_geo.clone(), &[&hub], wl, "hub");
        let y0 = md.graph[gg].position.y;
        main_g.push((gg, strut, wl, y0));
    }
    let nose_gear = group(&mut md, g, "noseGear", 0.0, -1.55, C130M::GEAR_NOSE[2]);
    let nose_strut = group(&mut md, nose_gear, "noseStrut", 0.0, 0.0, 0.0);
    let nose_steer = group(&mut md, nose_strut, "noseSteer", 0.0, 0.0, 0.0);
    {
        let mut o = cylinder_geometry(0.1, 0.1, 0.75, 8.0);
        o.translate(0.0, -0.37, 0.0);
        mesh(&mut md, o, &[&gear], nose_strut, "noseOleo");
    }
    let nw = group(&mut md, nose_steer, "noseWheels", 0.0, -0.7, 0.0);
    for s in [-1.0, 1.0] {
        let mut t = cyl_x(C130M::NOSE_WHEEL_R, 0.32, 12.0);
        t.translate(s * 0.25, 0.0, 0.0);
        mesh(&mut md, t, &[&tyre], nw, "tyre");
        let mut h = cyl_x(0.22, 0.34, 8.0);
        h.translate(s * 0.25, 0.0, 0.0);
        mesh(&mut md, h, &[&hub], nw, "hub");
    }
    let mut nose_doors = [g; 2];
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let d = group(&mut md, g, "noseDoor", s * 0.55, -1.98, -9.08);
        mesh(&mut md, box_g(0.03, 0.55, 1.9, 0.0, -0.27, 0.0), &[&grey], d, "noseDoorSkin");
        nose_doors[i] = d;
    }
    // ---- ramp and upper cargo door
    let hole_rings = |z0: f64, z1: f64| -> Vec<Vec<[f64; 3]>> {
        rings[C130Geo::fi(z0)..=C130Geo::fi(z1)].iter().map(|r| r[9..18].to_vec()).collect()
    };
    let rh = C130M::RAMP_HINGE;
    let ch = C130M::CARGO_DOOR_HINGE;
    let re = rh[2] + 3.12;
    let ramp = group(&mut md, g, "ramp", rh[0], rh[1], rh[2]);
    {
        let mut rg = loft(&hole_rings(rh[2], re), &|_, _| 0, -1, -1);
        rg.translate(-rh[0], -rh[1], -rh[2]);
        apply_wear(&mut rg, "ramp", Some(rh));
        mesh(&mut md, rg, &[&ramp_m], ramp, "rampSkin");
        let mut fg = box_g(3.0, 0.06, 3.1, 0.0, 0.0, 1.55);
        fg.rotate_x(-m::atan2(cg.s_bot(re) - cg.s_bot(rh[2]), 3.12));
        mesh(&mut md, fg, &[&floor], ramp, "rampFloor");
    }
    let cargo_door = group(&mut md, g, "cargoDoor", ch[0], ch[1], ch[2]);
    {
        let mut dg = loft(&hole_rings(re, ch[2]), &|_, _| 0, -1, -1);
        dg.translate(-ch[0], -ch[1], -ch[2]);
        apply_wear(&mut dg, "ramp", Some(ch));
        mesh(&mut md, dg, &[&ramp_m], cargo_door, "cargoDoorSkin");
    }
    let mut para_doors = Vec::new();
    for s in [-1.0, 1.0] {
        let d = group(&mut md, g, "paraDoor", s * 2.19, -0.53, 4.87);
        let pm = k::m_mat(&mut md, "", 0x9a9ea1, &Opts { side: Some(Side::Double), ..Opts::default() });
        mesh(&mut md, box_g(0.05, 1.75, 0.9, 0.0, 0.0, 0.0), &[&pm], d, "paraDoorSkin");
        let mut wgeo = circle_geometry(0.13, 8.0, 0.0, 2.0 * PI);
        wgeo.rotate_y(s * PI / 2.0);
        wgeo.translate(s * 0.03, 0.35, 0.0);
        mesh(&mut md, wgeo, &[&port], d, "paraDoorWindow");
        let plat = group(&mut md, g, "jumpPlatform", s * 2.22, -1.42, 4.87);
        mesh(&mut md, box_g(0.35, 0.04, 0.9, s * 0.17, 0.0, 0.0), &[&dark], plat, "platform");
        md.graph[plat].visible = false;
        let defl = group(&mut md, g, "airDeflector", s * 2.22, -0.53, 4.35);
        mesh(&mut md, box_g(0.04, 1.6, 0.5, 0.0, 0.0, 0.25), &[&grey], defl, "deflector");
        rot(&mut md, defl, |e| e.y = 0.0);
        para_doors.push(ParaDoor { d, s, plat, defl });
    }

    // ---- lights
    let beacon_m = k::b_mat(&mut md, "beaconOn", 0xff2414);
    let beacon_off = k::m_mat(&mut md, "beaconOff", 0x5a120e, &Opts::default());
    let nav_off = k::m_mat(&mut md, "navOff", 0x333333, &Opts::default());
    let mut beacons = Vec::new();
    for p in [[0.0, 2.42, 2.6], [0.0, -2.14, 1.8], [0.0, 9.06, 14.43]] {
        let h = mesh(&mut md, sphere_geometry(0.11, 8.0, 4.0), &[&beacon_off], g, "beacon");
        md.graph[h].position = v3(p);
        beacons.push(h);
    }
    let mut navs = Vec::new();
    for (p, c) in [([-20.42, 2.32, -0.35], 0xff2a1a), ([20.42, 2.32, -0.35], 0x2aff5a), ([0.0, 1.68, 16.93], 0xffffff)]
    {
        let on = k::b_mat(&mut md, "", c);
        let o = mesh(&mut md, sphere_geometry(0.08, 6.0, 3.0), &[&nav_off], g, "navLight");
        md.graph[o].position = v3(p);
        navs.push((o, on));
    }
    let mut jump_lights = Vec::new();
    for s in [-1.0, 1.0] {
        let rm = k::m_mat(&mut md, "", 0x330000, &Opts::default());
        let r = mesh(&mut md, sphere_geometry(0.05, 6.0, 3.0), &[&rm], g, "jumpRed");
        let gmk = k::m_mat(&mut md, "", 0x003300, &Opts::default());
        let gr = mesh(&mut md, sphere_geometry(0.05, 6.0, 3.0), &[&gmk], g, "jumpGreen");
        md.graph[r].position = v(s * 2.1, 0.55, 4.22);
        md.graph[gr].position = v(s * 2.1, 0.42, 4.22);
        jump_lights.push([(r, rm), (gr, gmk)]);
    }

    // ---- markings
    let decal = |md: &mut Model, tex: &str, w: f64, h: f64, pos: [f64; 3], rot_y: f64, name: &str, rot_x: f64| {
        let mut mat = gm::decal(
            Some(tex),
            &Opts { polygon_offset_factor: Some(-3.0), polygon_offset_units: Some(-3.0), ..Opts::default() },
        );
        mat.key = String::new();
        let key = md.add_material(mat);
        let o = mesh(md, plane_geometry(w, h, 1.0, 1.0), &[&key], g, name);
        md.graph[o].position = v3(pos);
        md.graph[o].set_rotation(Euler::new(rot_x, rot_y, 0.0, Order::YXZ));
        md.scene.meshes.get_mut(&o).unwrap().render_order = 1.0;
        o
    };
    for s in [-1.0, 1.0] {
        decal(&mut md, "marines", 4.6, 0.86, [s * 2.228, 0.97, -4.8], s * PI / 2.0, "marines", 0.0);
        decal(&mut md, "navy", 3.2, 0.4, [s * 2.228, -0.95, -5.7], s * PI / 2.0, "usmc", 0.0);
        decal(&mut md, "star", 2.3, 1.15, [s * 2.278, 0.3, 7.3], s * PI / 2.0, "insignia", 0.0);
        decal(&mut md, "qb", 2.0, 1.5, [s * 0.2, 6.0, 13.6], s * PI / 2.0, "tailCode", 0.0);
        decal(&mut md, "buno", 1.6, 0.6, [s * 0.25, 3.7, 13.9], s * PI / 2.0, "buno", 0.0);
        decal(&mut md, "rescue", 1.0, 0.38, [s * 2.142, 0.35, -8.1], s * PI / 2.0, "rescue", 0.0);
    }
    decal(&mut md, "star", 3.6, 1.8, [-15.0, 2.36, 0.5], 0.0, "insigniaWing", -PI / 2.0);
    {
        let d = decal(&mut md, "star", 3.6, 1.8, [15.0, 1.83, 0.5], 0.0, "insigniaWingLow", PI / 2.0);
        rot(&mut md, d, |e| e.z = PI);
    }
    for s in [-1.0, 1.0] {
        decal(&mut md, "nostep", 1.4, 0.26, [s * 11.8, 2.24, 1.0], 0.0, "noStep", -PI / 2.0);
    }
    for s in [-1.0, 1.0] {
        decal(&mut md, "propwarn", 0.32, 2.6, [s * 2.227, -0.2, C130M::PROP_Z], s * PI / 2.0, "propWarning", 0.0);
    }
    for s in [-1.0, 1.0] {
        decal(&mut md, "walk", 3.4, 0.9, [s * 3.9, 2.16, 1.0], 0.0, "walkway", -PI / 2.0);
    }
    {
        let mut lg = BufferGeometry::new();
        lg.set_attribute(
            "position",
            BufferAttribute::from_f64(&[0.0, 2.27, -8.93, 0.0, 2.62, 2.5, 0.0, 2.62, 2.5, 0.0, 8.0, 13.25], 3),
        );
        let lm = md.add_material(Material {
            kind: MaterialKind::Line,
            color: Color::from_hex(0x202020 as f64),
            ..Material::default()
        });
        let wire = k::mesh(&mut md, lg, &lm, g, "hfWire");
        md.scene.meshes.get_mut(&wire).unwrap().eligible = false;
        body.add(rod_g([0.0, 2.36, 2.5], [0.0, 2.64, 2.5], 0.04, 0.0), &black, None);
    }

    // ---- the crew seen through the windscreen (places only), their headsets, seats, panel
    let mut crew = Vec::new();
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let p = md.graph.create();
        md.graph[p].position = v(s * 0.42, 0.225, -9.72);
        rot(&mut md, p, |e| e.y = PI);
        md.graph[p].name = "crewSeen".into();
        md.graph.add(shell_g, p);
        crew.push(p);
        let mut hs = headset_geometry(&heads[i]);
        hs.rotate_y(PI);
        hs.translate(s * 0.42, 0.225, -9.72);
        front.add(hs, &black, None);
        front.add(box_g(0.5, 0.2, 0.5, s * 0.42, 0.12, -9.78), &dark, None);
    }
    front.add(box_g(1.4, 0.56, 0.12, 0.0, 0.42, -10.52), &black, None);
    front.add(box_g(1.0, 0.04, 0.55, 0.0, 0.7, -10.83), &black, None);
    front.add(box_g(0.19, 0.17, 0.26, 0.0, 0.83, -10.72), &dark, None);

    body.flush(&mut md, g, "airframe");
    front.flush(&mut md, shell_g, "flightDeckExterior");
    // ---- levels
    let near = group(&mut md, g, "skinLOD0", 0.0, 0.0, 0.0);
    let far = group(&mut md, g, "skinLOD2", 0.0, 0.0, 0.0);
    {
        let rs: Vec<Vec<[f64; 3]>> = rings
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 2 == 0 || *i == rings.len() - 1)
            .map(|(_, r)| r.clone())
            .collect();
        far_parts.push(loft(&rs, &|_, _| 0, 0, 0));
        let movers: Vec<ObjId> = flaps
            .iter()
            .map(|f| f.g)
            .chain(ails.iter().map(|a| a.g))
            .chain([rud_g])
            .chain(elevs.iter().copied())
            .collect();
        for o in movers {
            let pos = md.graph[o].position;
            for mm in md.graph.subtree(o) {
                if let Some(p) = md.scene.meshes.get(&mm) {
                    let mut gc = p.geometry.clone();
                    gc.translate(pos.x, pos.y, pos.z);
                    far_parts.push(gc);
                }
            }
        }
        let fm = k::m_mat(&mut md, "", 0xa9adb0, &Opts::default());
        mesh(&mut md, merge(&mut far_parts), &[&fm], far, "farBody");
    }
    let mut lods = Vec::new();
    for o in md.graph.subtree(g) {
        if !md.scene.meshes.contains_key(&o)
            || md.graph[o].parent() == Some(far)
            || md.material(&md.scene.meshes[&o].material).unwrap().kind == MaterialKind::Line
        {
            continue;
        }
        let gg = &mut md.scene.meshes.get_mut(&o).unwrap().geometry;
        if gg.bounding_sphere.is_none() {
            gg.compute_bounding_sphere();
        }
        let r = gg.bounding_sphere.unwrap().radius;
        let far_d = if r < 0.75 || o == pinstripe { 250.0 } else { 900.0 };
        lods.extend(lod::detail(&mut md, o, far_d, 0.0));
    }
    lods.push(lod::create_lod(&mut md, g, &[(near, Some(900.0)), (far, None)]));

    let mut c = C130 {
        model: md,
        shell: vec![shell_g],
        props,
        flaps,
        ails,
        elevs,
        rudder: rud_g,
        main_g,
        nose_gear,
        nose_strut,
        nose_steer,
        nose_doors,
        ramp,
        cargo_door,
        para_doors,
        beacons,
        navs,
        jump_lights,
        seats_down,
        seats_up,
        crew,
        lods,
        canvases: canvas_list(),
        mats: C130Mats { beacon: beacon_m, beacon_off, nav_off },
    };
    c.animate(&C130Look::default(), 0.0, 0.0, false);
    c
}

impl C130 {
    /// `parts.stowSeats(v)`: the side seats folded up, the centre line out (a heavy drop)
    pub fn stow_seats(&mut self, stowed: bool) {
        self.model.graph[self.seats_down].visible = !stowed;
        self.model.graph[self.seats_up].visible = stowed;
    }

    /// `animate(S = {}, dt = 0, time = 0, inside = false)`
    pub fn animate(&mut self, s: &C130Look, dt: f64, time: f64, inside: bool) {
        let md = &mut self.model;
        for kk in 0..4 {
            let (n, beta) = match &s.eng {
                Some(e) => (e[kk].0, e[kk].1.unwrap_or(92.5)),
                None => (0.0, 92.5),
            };
            let pr = &mut self.props[kk];
            pr.psi = (pr.psi - n * 106.9 * dt) % (PI * 2.0);
            let psi = pr.psi;
            rot(md, pr.spin, |e| e.z = if n > 0.35 { psi * 0.02 + time * -2.3 } else { psi });
            let beta = beta * D2R;
            for &b in &pr.blades {
                rot(md, b, |e| e.y = -(beta - 0.0));
            }
            let blur = smooth(n, 0.2, 0.6);
            let op = (if inside { 0.45 } else { 0.85 }) * blur;
            lod::set_base(md, &pr.disc_m, |mm| mm.opacity = op);
            for &b in &pr.blades {
                md.graph[b].visible = blur < 0.97;
            }
            md.graph[pr.disc].visible = blur > 0.01;
        }
        let f = clamp(s.flap, 0.0, 1.0);
        for fl in self.flaps.iter_mut() {
            let p0 = *fl.p0.get_or_insert(md.graph[fl.g].position);
            md.graph[fl.g].position = p0;
            md.graph[fl.g].position.z += f * 0.95;
            md.graph[fl.g].position.y -= f * 0.18;
            md.graph[fl.g].set_quaternion(Quaternion::from_axis_angle(fl.axis, fl.s * -f * 0.61));
        }
        let ail = clamp(s.ail, -0.4, 0.4);
        for a in &self.ails {
            let ang = -a.s * ail * a.s * (if a.s < 0.0 { 1.0 } else { -1.0 });
            md.graph[a.g].set_quaternion(Quaternion::from_axis_angle(a.axis, ang));
        }
        for &e in &self.elevs {
            rot(md, e, |r| r.x = -clamp(s.ele, -0.4, 0.5));
        }
        rot(md, self.rudder, |r| r.y = -clamp(s.rud, -0.62, 0.62));
        let gd = clamp(s.gear, 0.0, 1.0);
        for i in 0..4 {
            let (gg, strut, _, y0) = self.main_g[i];
            md.graph[gg].position.y = y0 + (1.0 - gd) * 0.95;
            md.graph[strut].position.y = s.wow.map_or(0.0, |w| w[i + 1]);
        }
        rot(md, self.nose_strut, |r| r.x = (1.0 - gd) * 1.55);
        rot(md, self.nose_steer, |r| r.y = -s.steer * gd);
        md.graph[self.nose_strut].position.y = s.wow.map_or(0.0, |w| w[0]);
        for i in 0..2 {
            let kk = smooth(gd, 0.0, 0.3);
            rot(md, self.nose_doors[i], |r| {
                r.z = (if i > 0 { -1.0 } else { 1.0 }) * (PI / 2.0 * (1.0 - kk) - 0.35 * kk)
            });
        }
        let rp = clamp(s.ramp, 0.0, 1.25);
        rot(md, self.ramp, |r| r.x = rp * 0.42);
        rot(md, self.cargo_door, |r| r.x = clamp(rp, 0.0, 1.0) * 0.55);
        for i in 0..2 {
            let d = &self.para_doors[i];
            let o = clamp(s.door.map_or(0.0, |dd| dd[i]), 0.0, 1.0);
            md.graph[d.d].position.y = -0.53 + o * 1.5;
            md.graph[d.d].position.x = d.s * (2.19 - o * 0.6);
            md.graph[d.plat].visible = o > 0.9;
            rot(md, d.defl, |r| r.y = -d.s * o * 0.9);
        }
        let live = s.eng.is_some_and(|e| e.iter().any(|x| x.0 > 0.05));
        let fl = live && (time % 1.1) < 0.12;
        for &b in &self.beacons {
            // (the JS assigns the base materials: the LOD range view the build gave these meshes is dropped)
            md.scene.meshes.get_mut(&b).unwrap().material =
                if fl { self.mats.beacon.clone() } else { self.mats.beacon_off.clone() };
            md.graph[b].scale = if fl { v(1.5, 1.5, 1.5) } else { v(1.0, 1.0, 1.0) };
        }
        for (o, on) in &self.navs {
            md.scene.meshes.get_mut(o).unwrap().material = if live { on.clone() } else { self.mats.nav_off.clone() };
        }
        let jl = s.jump_light;
        let blink = (time % 0.5) < 0.3;
        for [(_, rm), (_, gmk)] in &self.jump_lights {
            let rc = Color::from_hex((if jl == "red" { 0xff2010 } else { 0x330000 }) as f64);
            lod::set_base(md, rm, |mm| mm.color = rc);
            let gc = Color::from_hex((if jl == "green" && blink { 0x30ff40 } else { 0x003300 }) as f64);
            lod::set_base(md, gmk, |mm| mm.color = gc);
        }
        for &o in &self.shell {
            md.graph[o].visible = !inside;
        }
    }
}
