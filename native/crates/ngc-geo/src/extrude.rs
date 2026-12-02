//! three.js r170's `ShapeGeometry`, `ExtrudeGeometry` (with the default `WorldUVGenerator`) and `TubeGeometry`, and
//! `CapsuleGeometry` (a lathe of a two-arc `Path`).
//!
//! Faithful to three's quirks, which change vertices: `triangulateShape` pops a closing point from the arrays it is
//! given and the generators go on with the shortened arrays; ExtrudeGeometry fixes the winding of the holes only when
//! it had to reverse the outline (ShapeGeometry fixes them always); an extrusion along a path switches the bevel off.

use crate::attribute::BufferAttribute;
use crate::curves::{Curve, compute_frenet_frames};
use crate::geometry::BufferGeometry;
use crate::path::{Path, Shape, is_clock_wise, triangulate_shape};
use crate::primitives::lathe_impl;
use ngc_core::jsmath as m;
use ngc_core::three::{Vector2, Vector3};
use std::f64::consts::PI;

// ------------------------------------------------------------------------------------------------ ShapeGeometry

/// `new THREE.ShapeGeometry(shape, curveSegments)` with one shape: no groups.
pub fn shape_geometry(shape: &Shape, curve_segments: usize) -> BufferGeometry {
    shape_impl(&[shape], curve_segments, false)
}

/// `new THREE.ShapeGeometry([shapes], curveSegments)`: one group per shape (material index = its position).
pub fn shape_geometry_array(shapes: &[&Shape], curve_segments: usize) -> BufferGeometry {
    shape_impl(shapes, curve_segments, true)
}

fn shape_impl(shapes: &[&Shape], e: usize, array: bool) -> BufferGeometry {
    let mut n: Vec<u32> = Vec::new(); // indices
    let (mut i, mut r, mut s) = (Vec::<f64>::new(), Vec::<f64>::new(), Vec::<f64>::new());
    let mut groups = Vec::new();
    let (mut a, mut o) = (0usize, 0usize); // groupStart, groupCount
    for (k, t) in shapes.iter().enumerate() {
        let index_offset = i.len() / 3;
        let l = t.extract_points(e);
        let mut c = l.shape;
        let mut h = l.holes;
        if !is_clock_wise(&c) {
            c.reverse();
        }
        for hole in h.iter_mut() {
            if is_clock_wise(hole) {
                hole.reverse();
            }
        }
        let u = triangulate_shape(&mut c, &mut h);
        for hole in &h {
            c.extend_from_slice(hole);
        }
        for p in &c {
            i.extend_from_slice(&[p.x, p.y, 0.0]);
            r.extend_from_slice(&[0.0, 0.0, 1.0]);
            s.extend_from_slice(&[p.x, p.y]);
        }
        for f in &u {
            n.extend_from_slice(&[
                (f[0] + index_offset) as u32,
                (f[1] + index_offset) as u32,
                (f[2] + index_offset) as u32,
            ]);
            o += 3;
        }
        if array {
            groups.push((a, o, k));
            a += o;
            o = 0;
        }
    }
    crate::primitives::finish("ShapeGeometry", n, &i, &r, &s, groups)
}

// ------------------------------------------------------------------------------------------------ ExtrudeGeometry

/// ExtrudeGeometry's options, three's defaults by [`Default`].
#[derive(Clone, Copy)]
pub struct ExtrudeOptions<'a> {
    pub curve_segments: usize,
    pub steps: usize,
    pub depth: f64,
    pub bevel_enabled: bool,
    pub bevel_thickness: f64,
    /// `bevelSize`; `None` = `bevelThickness - 0.1`.
    pub bevel_size: Option<f64>,
    pub bevel_offset: f64,
    pub bevel_segments: usize,
    pub extrude_path: Option<&'a dyn Curve<Vector3>>,
}

impl Default for ExtrudeOptions<'_> {
    fn default() -> Self {
        ExtrudeOptions {
            curve_segments: 12,
            steps: 1,
            depth: 1.0,
            bevel_enabled: true,
            bevel_thickness: 0.2,
            bevel_size: None,
            bevel_offset: 0.0,
            bevel_segments: 3,
            extrude_path: None,
        }
    }
}

/// `new THREE.ExtrudeGeometry(shapes, options)` (one shape or several: three treats both the same). Non-indexed;
/// per shape a group 0 (the lids) and a group 1 (the sides); normals by `computeVertexNormals`.
pub fn extrude_geometry(shapes: &[&Shape], opts: &ExtrudeOptions) -> BufferGeometry {
    let mut verts: Vec<f64> = Vec::new(); // verticesArray (i)
    let mut uvs: Vec<f64> = Vec::new(); // uvArray (r)
    let mut groups: Vec<(usize, usize, usize)> = Vec::new();
    for t in shapes {
        add_shape(t, opts, &mut verts, &mut uvs, &mut groups);
    }
    let mut g = BufferGeometry::new();
    g.kind = "ExtrudeGeometry";
    for (s, c, mi) in groups {
        g.add_group(s, c, mi);
    }
    g.set_attribute("position", BufferAttribute::from_f64(&verts, 3));
    g.set_attribute("uv", BufferAttribute::from_f64(&uvs, 2));
    g.compute_vertex_normals();
    g
}

/// `scalePt2(pt, vec, size)`: `pt.clone().addScaledVector(vec, size)`.
#[inline]
fn scale_pt2(t: Vector2, e: Vector2, n: f64) -> Vector2 {
    t.add_scaled_vector(e, n)
}

/// `getBevelVec(inPt, inPrev, inNext)`.
fn get_bevel_vec(t: Vector2, e: Vector2, n: Vector2) -> Vector2 {
    let (i, r, s);
    let a = t.x - e.x;
    let o = t.y - e.y;
    let l = n.x - t.x;
    let c = n.y - t.y;
    let h = a * a + o * o;
    let u = a * c - o * l;
    if u.abs() > f64::EPSILON {
        let u = h.sqrt();
        let d = (l * l + c * c).sqrt();
        let p = e.x - o / u;
        let mm = e.y + a / u;
        let f = ((n.x - c / d - p) * c - (n.y + l / d - mm) * l) / (a * c - o * l);
        i = p + a * f - t.x;
        r = mm + o * f - t.y;
        let g = i * i + r * r;
        if g <= 2.0 {
            return Vector2::new(i, r);
        }
        s = (g / 2.0).sqrt();
    } else {
        let mut tt = false;
        if a > f64::EPSILON {
            if l > f64::EPSILON {
                tt = true;
            }
        } else if a < -f64::EPSILON {
            if l < -f64::EPSILON {
                tt = true;
            }
        } else if m::sign(o) == m::sign(c) {
            tt = true;
        }
        if tt {
            i = -o;
            r = a;
            s = h.sqrt();
        } else {
            i = a;
            r = o;
            s = (h / 2.0).sqrt();
        }
    }
    Vector2::new(i / s, r / s)
}

/// The movement of every point of a closed contour (`getBevelVec` with its neighbours).
fn movements(e: &[Vector2]) -> Vec<Vector2> {
    let len = e.len();
    let mut out = Vec::with_capacity(len);
    let (mut n, mut i) = (len.wrapping_sub(1), 1usize);
    for t in 0..len {
        if n == len {
            n = 0;
        }
        if i == len {
            i = 0;
        }
        out.push(get_bevel_vec(e[t], e[n], e[i]));
        n = n.wrapping_add(1);
        i += 1;
    }
    out
}

fn add_shape(
    t: &Shape,
    opts: &ExtrudeOptions,
    verts: &mut Vec<f64>,
    uvs: &mut Vec<f64>,
    groups: &mut Vec<(usize, usize, usize)>,
) {
    let mut s: Vec<f64> = Vec::new(); // placeholder
    let a = opts.curve_segments;
    let o = opts.steps;
    let l = opts.depth;
    let mut c = opts.bevel_enabled;
    let mut h = opts.bevel_thickness;
    let mut u = opts.bevel_size.unwrap_or(h - 0.1);
    let mut d = opts.bevel_offset;
    let mut p = opts.bevel_segments;
    let mm = opts.extrude_path;
    let mut g: Vec<Vector3> = Vec::new(); // extrudePts
    let mut v = None; // splineTube
    let mut big_m = false; // extrudeByPath
    if let Some(path) = mm {
        g = path.get_spaced_points(o);
        big_m = true;
        c = false;
        v = Some(compute_frenet_frames(path, o, false));
    }
    if !c {
        p = 0;
        h = 0.0;
        u = 0.0;
        d = 0.0;
    }
    let sp = t.extract_points(a);
    let mut b = sp.shape;
    let mut tt = sp.holes;
    if !is_clock_wise(&b) {
        b.reverse();
        for hole in tt.iter_mut() {
            if is_clock_wise(hole) {
                hole.reverse();
            }
        }
    }
    let w = triangulate_shape(&mut b, &mut tt);
    let e_contour = b.clone(); // E: the contour (after triangulateShape's pop)
    for hole in &tt {
        b.extend_from_slice(hole);
    }
    let r_len = b.len(); // vlen
    let pmv = movements(&e_contour); // contourMovements
    let mut lmv: Vec<Vec<Vector2>> = Vec::new(); // holesMovements
    let mut dmv = pmv.clone(); // verticesMovements
    for hole in &tt {
        let um = movements(hole);
        dmv.extend_from_slice(&um);
        lmv.push(um);
    }
    let mut f = |x: f64, y: f64, z: f64| s.extend_from_slice(&[x, y, z]);
    let pf = p as f64;
    // the front bevel
    for k in 0..p {
        let e = k as f64 / pf;
        let n = h * m::cos(e * PI / 2.0);
        let i = u * m::sin(e * PI / 2.0) + d;
        for (q, mv) in e_contour.iter().zip(&pmv) {
            let e = scale_pt2(*q, *mv, i);
            f(e.x, e.y, -n);
        }
        for (hole, um) in tt.iter().zip(&lmv) {
            for (q, mv) in hole.iter().zip(um) {
                let r = scale_pt2(*q, *mv, i);
                f(r.x, r.y, -n);
            }
        }
    }
    let bs = u + d;
    let place = |k: usize, e: Vector2, f: &mut dyn FnMut(f64, f64, f64)| {
        let fr = v.as_ref().unwrap();
        let x = fr.normals[k].multiply_scalar(e.x);
        let y2 = fr.binormals[k].multiply_scalar(e.y);
        let y = g[k].add(x).add(y2);
        f(y.x, y.y, y.z);
    };
    for k in 0..r_len {
        let e = if c { scale_pt2(b[k], dmv[k], bs) } else { b[k] };
        if big_m {
            place(0, e, &mut f);
        } else {
            f(e.x, e.y, 0.0);
        }
    }
    for st in 1..=o {
        for k in 0..r_len {
            let n = if c { scale_pt2(b[k], dmv[k], bs) } else { b[k] };
            if big_m {
                place(st, n, &mut f);
            } else {
                f(n.x, n.y, l / o as f64 * st as f64);
            }
        }
    }
    // the back bevel
    for k in (0..p).rev() {
        let e = k as f64 / pf;
        let n = h * m::cos(e * PI / 2.0);
        let i = u * m::sin(e * PI / 2.0) + d;
        for (q, mv) in e_contour.iter().zip(&pmv) {
            let e = scale_pt2(*q, *mv, i);
            f(e.x, e.y, l + n);
        }
        for (hole, um) in tt.iter().zip(&lmv) {
            for (q, mv) in hole.iter().zip(um) {
                let r = scale_pt2(*q, *mv, i);
                if big_m {
                    f(r.x, r.y + g[o - 1].y, g[o - 1].x + n);
                } else {
                    f(r.x, r.y, l + n);
                }
            }
        }
    }
    drop(f);

    let add_vertex = |verts: &mut Vec<f64>, k: usize| verts.extend_from_slice(&[s[3 * k], s[3 * k + 1], s[3 * k + 2]]);
    let add_uv = |uvs: &mut Vec<f64>, t: Vector2| uvs.extend_from_slice(&[t.x, t.y]);
    // f3: a lid triangle, generateTopUV
    let f3 = |verts: &mut Vec<f64>, uvs: &mut Vec<f64>, a: usize, b: usize, cc: usize| {
        add_vertex(verts, a);
        add_vertex(verts, b);
        add_vertex(verts, cc);
        let n = verts.len() / 3;
        let e = &*verts;
        for k in [n - 3, n - 2, n - 1] {
            add_uv(uvs, Vector2::new(e[3 * k], e[3 * k + 1]));
        }
    };
    // f4: a side quad as two triangles, generateSideWallUV
    let f4 = |verts: &mut Vec<f64>, uvs: &mut Vec<f64>, a: usize, b: usize, cc: usize, dd: usize| {
        for k in [a, b, dd, b, cc, dd] {
            add_vertex(verts, k);
        }
        let n = verts.len() / 3;
        let e = &*verts;
        let at = |k: usize| (e[3 * k], e[3 * k + 1], e[3 * k + 2]);
        let (va, vb, vc, vd) = (at(n - 6), at(n - 3), at(n - 2), at(n - 1));
        let o = if (va.1 - vb.1).abs() < (va.0 - vb.0).abs() {
            [
                Vector2::new(va.0, 1.0 - va.2),
                Vector2::new(vb.0, 1.0 - vb.2),
                Vector2::new(vc.0, 1.0 - vc.2),
                Vector2::new(vd.0, 1.0 - vd.2),
            ]
        } else {
            [
                Vector2::new(va.1, 1.0 - va.2),
                Vector2::new(vb.1, 1.0 - vb.2),
                Vector2::new(vc.1, 1.0 - vc.2),
                Vector2::new(vd.1, 1.0 - vd.2),
            ]
        };
        for k in [0, 1, 3, 1, 2, 3] {
            add_uv(uvs, o[k]);
        }
    };
    // buildLidFaces
    let start = verts.len() / 3;
    if c {
        let mut off = 0;
        for n in &w {
            f3(verts, uvs, n[2] + off, n[1] + off, n[0] + off);
        }
        let layer = o + 2 * p;
        off = r_len * layer;
        for n in &w {
            f3(verts, uvs, n[0] + off, n[1] + off, n[2] + off);
        }
    } else {
        for e in &w {
            f3(verts, uvs, e[2], e[1], e[0]);
        }
        for e in &w {
            f3(verts, uvs, e[0] + r_len * o, e[1] + r_len * o, e[2] + r_len * o);
        }
    }
    groups.push((start, verts.len() / 3 - start, 0));
    // buildSideFaces
    let start = verts.len() / 3;
    let mut layer_offset = 0;
    let sidewalls = |verts: &mut Vec<f64>, uvs: &mut Vec<f64>, contour_len: usize, e: usize| {
        let mut n = contour_len;
        while n > 0 {
            n -= 1;
            let i = n;
            let r = if n == 0 { contour_len - 1 } else { n - 1 };
            for k in 0..o + 2 * p {
                let n1 = r_len * k;
                let s2 = r_len * (k + 1);
                f4(verts, uvs, e + i + n1, e + r + n1, e + r + s2, e + i + s2);
            }
        }
    };
    sidewalls(verts, uvs, e_contour.len(), layer_offset);
    layer_offset += e_contour.len();
    for hole in &tt {
        sidewalls(verts, uvs, hole.len(), layer_offset);
        layer_offset += hole.len();
    }
    groups.push((start, verts.len() / 3 - start, 1));
}

// ------------------------------------------------------------------------------------------------ TubeGeometry

/// `new THREE.TubeGeometry(path, tubularSegments, radius, radialSegments, closed)` (three's defaults 64, 1, 8, false).
pub fn tube_geometry(
    path: &dyn Curve<Vector3>,
    tubular_segments: usize,
    radius: f64,
    radial_segments: usize,
    closed: bool,
) -> BufferGeometry {
    let (e, n, i) = (tubular_segments, radius, radial_segments);
    let s = compute_frenet_frames(path, e, closed);
    let (mut h, mut u, mut d, mut p) = (Vec::<f64>::new(), Vec::<f64>::new(), Vec::<f64>::new(), Vec::<u32>::new());
    let mut segment = |r: usize| {
        let c = path.get_point_at(r as f64 / e as f64);
        let l = s.normals[r];
        let dd = s.binormals[r];
        for t in 0..=i {
            let ev = t as f64 / i as f64 * PI * 2.0;
            let rs = m::sin(ev);
            let sc = -m::cos(ev);
            let o = Vector3::new(sc * l.x + rs * dd.x, sc * l.y + rs * dd.y, sc * l.z + rs * dd.z).normalize();
            u.extend_from_slice(&[o.x, o.y, o.z]);
            h.extend_from_slice(&[c.x + n * o.x, c.y + n * o.y, c.z + n * o.z]);
        }
    };
    for t in 0..e {
        segment(t);
    }
    segment(if closed { 0 } else { e });
    for t in 0..=e {
        for nn in 0..=i {
            d.extend_from_slice(&[t as f64 / e as f64, nn as f64 / i as f64]);
        }
    }
    let w = i + 1;
    for t in 1..=e {
        for ee in 1..=i {
            let a0 = (w * (t - 1) + (ee - 1)) as u32;
            let b0 = (w * t + (ee - 1)) as u32;
            let c0 = (w * t + ee) as u32;
            let d0 = (w * (t - 1) + ee) as u32;
            p.extend_from_slice(&[a0, b0, d0]);
            p.extend_from_slice(&[b0, c0, d0]);
        }
    }
    crate::primitives::finish("TubeGeometry", p, &h, &u, &d, vec![])
}

// ------------------------------------------------------------------------------------------------ CapsuleGeometry

/// `new THREE.CapsuleGeometry(radius, length, capSegments, radialSegments)` (defaults 1, 1, 4, 8): a lathe of the
/// points of a path of two quarter arcs.
pub fn capsule_geometry(radius: f64, length: f64, cap_segments: usize, radial_segments: f64) -> BufferGeometry {
    let mut r = Path::new();
    r.absarc(0.0, -length / 2.0, radius, 1.5 * PI, 0.0, false);
    r.absarc(0.0, length / 2.0, radius, 0.0, 0.5 * PI, false);
    let pts = r.get_points(cap_segments);
    lathe_impl("CapsuleGeometry", &pts, radial_segments, 0.0, 2.0 * PI)
}
