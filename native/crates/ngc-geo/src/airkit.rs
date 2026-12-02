//! The geometry half of `game/js/units/air/meshkit.js` (the aircraft models' mesh kit: Hornet, Tomcat, Shrike, Reaper,
//! Shahed...): `soup` (with the inside-out fix), `slab`, `loft`, `merge`, `cylZ`, `boxG`, `arch`, the tube, wheel,
//! rod and hinge geometry. Materials, decals, canvases and the scene-graph side (`mesh`, groups) are the renderer's.

use crate::attribute::BufferAttribute;
use crate::curves::{CatmullRomCurve3, CurveType};
use crate::extrude::tube_geometry;
use crate::geometry::BufferGeometry;
use crate::path::triangulate_shape;
use crate::primitives::{BoxParams, CylinderParams, box_geometry, box_geometry_with, cylinder_geometry_with};
use ngc_core::jsmath as m;
use ngc_core::three::{Matrix4, Quaternion, Vector2, Vector3};
use std::f64::consts::PI;

/// `soup(pos, groups)`: a triangle soup; every triangle flipped when the signed volume is negative; flat normals.
/// (`pos` is the JS array the caller hands over: the flip happens in it, as in the JS.)
pub fn soup(pos: &mut [f64], groups: Option<&[(usize, usize, usize)]>) -> BufferGeometry {
    let mut vol = 0.0;
    let mut i = 0;
    while i + 9 <= pos.len() {
        let [ax, ay, az, bx, by, bz, cx, cy, cz] =
            [pos[i], pos[i + 1], pos[i + 2], pos[i + 3], pos[i + 4], pos[i + 5], pos[i + 6], pos[i + 7], pos[i + 8]];
        vol += ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx);
        i += 9;
    }
    if vol < 0.0 {
        let mut i = 0;
        while i < pos.len() {
            for k in 0..3 {
                pos.swap(i + 3 + k, i + 6 + k);
            }
            i += 9;
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    if let Some(gr) = groups {
        for &(s, n, mi) in gr {
            g.add_group(s, n, mi);
        }
    }
    g.compute_vertex_normals();
    g
}

/// One outline point of a `slab`: `[a, b, thick, below = 0.5]`.
#[derive(Clone, Copy, Debug)]
pub struct SlabPt {
    pub a: f64,
    pub b: f64,
    pub thick: f64,
    pub below: Option<f64>,
}

/// `slab(poly, map)`: a thin plate from a 2D outline; `map(a, b, w)` -> [x, y, z] (w across the plate).
pub fn slab(poly: &[SlabPt], map: impl Fn(f64, f64, f64) -> [f64; 3]) -> BufferGeometry {
    let n = poly.len();
    let mut area = 0.0;
    for (i, p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % n];
        area = area + p.a * q.b - q.a * p.b;
    }
    let mut contour: Vec<Vector2> = poly.iter().map(|p| Vector2::new(p.a, p.b)).collect();
    let tris = triangulate_shape(&mut contour, &mut []);
    let below = |p: &SlabPt| p.below.unwrap_or(0.5);
    let top: Vec<[f64; 3]> = poly.iter().map(|p| map(p.a, p.b, p.thick * (1.0 - below(p)))).collect();
    let bot: Vec<[f64; 3]> = poly.iter().map(|p| map(p.a, p.b, -p.thick * below(p))).collect();
    let mut pos: Vec<f64> = Vec::new();
    let mut tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
        pos.extend_from_slice(&a);
        pos.extend_from_slice(&b);
        pos.extend_from_slice(&c);
    };
    for t in &tris {
        let (i, mut j, mut k) = (t[0], t[1], t[2]);
        let (a, b, c) = (poly[i], poly[j], poly[k]);
        if ((b.a - a.a) * (c.b - a.b) - (b.b - a.b) * (c.a - a.a)) * area < 0.0 {
            std::mem::swap(&mut j, &mut k);
        }
        tri(top[i], top[j], top[k]);
        tri(bot[i], bot[k], bot[j]);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        tri(top[i], bot[i], bot[j]);
        tri(top[i], bot[j], top[j]);
    }
    soup(&mut pos, None)
}

/// `loft(rings, matFn, capEnd = -1)`: a skin through rings of points, one group per material index (ascending), an
/// optional fan over the last ring with material `cap_end`.
pub fn loft(rings: &[Vec<[f64; 3]>], mat_fn: impl Fn(usize, usize) -> usize, cap_end: Option<usize>) -> BufferGeometry {
    let mut buckets: Vec<Option<Vec<f64>>> = Vec::new();
    let mut put = |mi: usize, pts: &[[f64; 3]]| {
        if buckets.len() <= mi {
            buckets.resize(mi + 1, None);
        }
        let b = buckets[mi].get_or_insert_with(Vec::new);
        for p in pts {
            b.extend_from_slice(p);
        }
    };
    for r in 0..rings.len().saturating_sub(1) {
        for k in 0..rings[r].len().saturating_sub(1) {
            let (a, b, c, d) = (rings[r][k], rings[r][k + 1], rings[r + 1][k + 1], rings[r + 1][k]);
            let mi = mat_fn(r, k);
            put(mi, &[a, b, c]);
            put(mi, &[a, c, d]);
        }
    }
    if let Some(ce) = cap_end {
        let rr = &rings[rings.len() - 1];
        let len = rr.len() as f64;
        let mut c = [0.0; 3];
        for p in rr {
            c = [c[0] + p[0] / len, c[1] + p[1] / len, c[2] + p[2] / len];
        }
        for k in 0..rr.len().saturating_sub(1) {
            put(ce, &[rr[k], c, rr[k + 1]]);
        }
    }
    let mut pos: Vec<f64> = Vec::new();
    let mut groups = Vec::new();
    for (mi, b) in buckets.iter().enumerate() {
        if let Some(b) = b {
            groups.push((pos.len() / 3, b.len() / 3, mi));
            pos.extend_from_slice(b);
        }
    }
    soup(&mut pos, Some(&groups))
}

/// `merge(geos)`: positions and normals of simple geometries in one (indexed ones expanded first). Like the JS, a
/// non-indexed input gets its normals recomputed in place.
pub fn merge(geos: &mut [BufferGeometry]) -> BufferGeometry {
    let (mut pos, mut nor): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
    for g0 in geos.iter_mut() {
        let mut ni;
        let g: &mut BufferGeometry = if g0.index.is_some() {
            ni = g0.to_non_indexed();
            &mut ni
        } else {
            g0
        };
        g.compute_vertex_normals();
        pos.extend_from_slice(g.position().f32s());
        nor.extend_from_slice(g.attribute("normal").unwrap().f32s());
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(pos, 3));
    g.set_attribute("normal", BufferAttribute::from_f32(nor, 3));
    g
}

/// `cylZ(r0, r1, len, seg = 10, open = false)`: r0 at -z, r1 at +z.
pub fn cyl_z(r0: f64, r1: f64, len: f64, seg: f64, open: bool) -> BufferGeometry {
    let mut g = cylinder_geometry_with(CylinderParams {
        radius_top: r1,
        radius_bottom: r0,
        height: len,
        radial_segments: seg,
        height_segments: 1.0,
        open_ended: open,
        ..Default::default()
    });
    g.rotate_x(PI / 2.0);
    g
}

/// `boxG(w, h, d, x, y, z)`.
pub fn box_g(w: f64, h: f64, d: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    let mut g = box_geometry(w, h, d);
    g.translate(x, y, z);
    g
}

/// `arch(z, top, hw, base, n = 9)`: a canopy / frame cross-section of n points at station z.
pub fn arch(z: f64, top: f64, hw: f64, base: f64, n: usize) -> Vec<[f64; 3]> {
    (0..n)
        .map(|i| {
            let f = -PI / 2.0 + PI * i as f64 / (n - 1) as f64;
            let sn = m::sin(f);
            let cs = m::cos(f);
            [hw * m::sign(sn) * m::pow(sn.abs(), 0.7), base + (top - base) * m::pow(cs.abs(), 0.6), z]
        })
        .collect()
}

/// `tube(pts, r, mat, parent, name, seg = 12)`'s geometry: a centripetal Catmull-Rom tube, 4 sides.
pub fn tube(pts: &[[f64; 3]], r: f64, seg: usize) -> BufferGeometry {
    let c = CatmullRomCurve3::new(
        pts.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect(),
        false,
        CurveType::Centripetal,
        0.5,
    );
    tube_geometry(&c, seg, r, 4, false)
}

/// `wheel(r, w, ...)`'s two geometries: the tyre and the hub (the group sits at (x, y, z)).
pub fn wheel(r: f64, w: f64) -> (BufferGeometry, BufferGeometry) {
    let mut tyre = cylinder_geometry_with(CylinderParams {
        radius_top: r,
        radius_bottom: r,
        height: w,
        radial_segments: 12.0,
        ..Default::default()
    });
    tyre.rotate_z(PI / 2.0);
    let mut hub = cylinder_geometry_with(CylinderParams {
        radius_top: r * 0.55,
        radius_bottom: r * 0.55,
        height: w + 0.02,
        radial_segments: 8.0,
        ..Default::default()
    });
    hub.rotate_z(PI / 2.0);
    (tyre, hub)
}

/// `rod(a, b, w, ...)`: the box geometry and the mesh's pose (position, quaternion).
pub fn rod(a: Vector3, b: Vector3, w: f64) -> (BufferGeometry, Vector3, Quaternion) {
    let d = b.sub(a);
    let g = box_geometry_with(BoxParams { width: w, height: w, depth: d.length(), ..Default::default() });
    let pos = a.add(b).multiply_scalar(0.5);
    let q = Quaternion::from_unit_vectors(Vector3::new(0.0, 0.0, 1.0), d.normalize());
    (g, pos, q)
}

/// `hinged(parent, geo, mat, p0, p1, name)`'s geometry side: the hinge frame (origin p0, +x along p1 - p0) is
/// returned and the geometry is moved into it (`geo.applyMatrix4(frame.invert())`).
pub fn hinged(geo: &mut BufferGeometry, p0: Vector3, p1: Vector3) -> Matrix4 {
    let q = Quaternion::from_unit_vectors(Vector3::new(1.0, 0.0, 0.0), p1.sub(p0).normalize());
    let frame = Matrix4::compose(p0, q, Vector3::ONE);
    geo.apply_matrix4(&frame.invert());
    frame
}
