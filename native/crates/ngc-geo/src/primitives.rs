//! three.js r170's primitive geometries, each a faithful port of the class's constructor with all its parameters.
//!
//! Vertex order, index order and groups are part of the result (later code picks vertices by index, and normals depend
//! on triangle order): every loop keeps three's bounds (`<=` on segment counts), its special cases at the poles and
//! caps, and its arithmetic shape; values go through a JS array of doubles and are rounded to `f32` once, as
//! `Float32BufferAttribute` does. A segment count three floors is floored here; one three takes as it is (Circle,
//! Ring) is taken as it is, loop bounds and all. Defaults are three's, given by [`Default`] on each parameter struct.

use crate::attribute::BufferAttribute;
use crate::geometry::BufferGeometry;
use ngc_core::jsmath as m;
use ngc_core::three::{Vector2, Vector3};
use std::f64::consts::PI;

/// `Math.floor`.
#[inline]
fn floor(x: f64) -> f64 {
    x.floor()
}

/// A geometry from the four JS arrays three's generators fill (index, position, normal, uv), set in three's order.
pub(crate) fn finish(
    kind: &'static str,
    index: Vec<u32>,
    pos: &[f64],
    nrm: &[f64],
    uv: &[f64],
    groups: Vec<(usize, usize, usize)>,
) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.kind = kind;
    for (s, c, mi) in groups {
        g.add_group(s, c, mi);
    }
    g.set_index(index);
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    g.set_attribute("normal", BufferAttribute::from_f64(nrm, 3));
    g.set_attribute("uv", BufferAttribute::from_f64(uv, 2));
    g
}

/// `setIndex(array)` for an index array of JS numbers that need not be integers (Circle and Ring take fractional
/// segment counts as they come): three's Uint16 / Uint32 choice on the doubles, then the typed array's conversion.
pub(crate) fn index_from_js(index: &[f64]) -> BufferAttribute {
    use crate::attribute::Array;
    let wide = index.iter().rev().any(|&v| v >= 65535.0);
    let mut a = if wide { Array::U32(vec![0; index.len()]) } else { Array::U16(vec![0; index.len()]) };
    for (i, &v) in index.iter().enumerate() {
        a.set(i, v);
    }
    BufferAttribute::new(a, 1, false)
}

// ------------------------------------------------------------------------------------------------ BoxGeometry

/// `BoxGeometry(width, height, depth, widthSegments, heightSegments, depthSegments)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxParams {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub width_segments: f64,
    pub height_segments: f64,
    pub depth_segments: f64,
}

impl Default for BoxParams {
    fn default() -> Self {
        BoxParams {
            width: 1.0,
            height: 1.0,
            depth: 1.0,
            width_segments: 1.0,
            height_segments: 1.0,
            depth_segments: 1.0,
        }
    }
}

/// `new THREE.BoxGeometry(width, height, depth)` with one segment per side.
pub fn box_geometry(width: f64, height: f64, depth: f64) -> BufferGeometry {
    box_geometry_with(BoxParams { width, height, depth, ..Default::default() })
}

/// `new THREE.BoxGeometry(...)`: six planes (+x, -x, +y, -y, +z, -z), one group each.
pub fn box_geometry_with(p: BoxParams) -> BufferGeometry {
    let (t, e, n) = (p.width, p.height, p.depth);
    let i = floor(p.width_segments);
    let r = floor(p.height_segments);
    let s = floor(p.depth_segments);
    let mut o: Vec<u32> = Vec::new();
    let mut l: Vec<f64> = Vec::new();
    let mut c: Vec<f64> = Vec::new();
    let mut h: Vec<f64> = Vec::new();
    let mut groups = Vec::new();
    let mut u = 0usize; // numberOfVertices
    let mut d = 0usize; // groupStart
    // buildPlane(u, v, w, udir, vdir, width, height, depth, gridX, gridY, materialIndex); axes as 0 / 1 / 2
    let mut plane =
        |ua: usize, va: usize, wa: usize, ui: f64, vr: f64, sw: f64, pw: f64, mw: f64, f: f64, g: f64, v: usize| {
            let seg_w = sw / f;
            let seg_h = pw / g;
            let y_half = sw / 2.0;
            let m_half = pw / 2.0;
            let s_half = mw / 2.0;
            let b = f as usize + 1;
            let tt = g as usize + 1;
            let mut w = 0usize;
            let mut ecount = 0usize;
            let mut a = [0.0f64; 3]; // the reused Vector3 A
            for sy in 0..tt {
                let ay = sy as f64 * seg_h - m_half;
                for ox in 0..b {
                    let ux = ox as f64 * seg_w - y_half;
                    a[ua] = ux * ui;
                    a[va] = ay * vr;
                    a[wa] = s_half;
                    l.extend_from_slice(&a);
                    a[ua] = 0.0;
                    a[va] = 0.0;
                    a[wa] = if mw > 0.0 { 1.0 } else { -1.0 };
                    c.extend_from_slice(&a);
                    h.push(ox as f64 / f);
                    h.push(1.0 - sy as f64 / g);
                    w += 1;
                }
            }
            let (gi, fi) = (g as usize, f as usize);
            for ty in 0..gi {
                for ex in 0..fi {
                    let n0 = u + ex + b * ty;
                    let i0 = u + ex + b * (ty + 1);
                    let r0 = u + (ex + 1) + b * (ty + 1);
                    let s0 = u + (ex + 1) + b * ty;
                    o.extend_from_slice(&[n0 as u32, i0 as u32, s0 as u32]);
                    o.extend_from_slice(&[i0 as u32, r0 as u32, s0 as u32]);
                    ecount += 6;
                }
            }
            groups.push((d, ecount, v));
            d += ecount;
            u += w;
        };
    let (x, y, z) = (0, 1, 2);
    plane(z, y, x, -1.0, -1.0, n, e, t, s, r, 0);
    plane(z, y, x, 1.0, -1.0, n, e, -t, s, r, 1);
    plane(x, z, y, 1.0, 1.0, t, n, e, i, s, 2);
    plane(x, z, y, 1.0, -1.0, t, n, -e, i, s, 3);
    plane(x, y, z, 1.0, -1.0, t, e, n, i, r, 4);
    plane(x, y, z, -1.0, -1.0, t, e, -n, i, r, 5);
    finish("BoxGeometry", o, &l, &c, &h, groups)
}

// ------------------------------------------------------------------------------------------------ CylinderGeometry

/// `CylinderGeometry(radiusTop, radiusBottom, height, radialSegments, heightSegments, openEnded, thetaStart, thetaLength)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CylinderParams {
    pub radius_top: f64,
    pub radius_bottom: f64,
    pub height: f64,
    pub radial_segments: f64,
    pub height_segments: f64,
    pub open_ended: bool,
    pub theta_start: f64,
    pub theta_length: f64,
}

impl Default for CylinderParams {
    fn default() -> Self {
        CylinderParams {
            radius_top: 1.0,
            radius_bottom: 1.0,
            height: 1.0,
            radial_segments: 32.0,
            height_segments: 1.0,
            open_ended: false,
            theta_start: 0.0,
            theta_length: 2.0 * PI,
        }
    }
}

/// `new THREE.CylinderGeometry(radiusTop, radiusBottom, height, radialSegments)`.
pub fn cylinder_geometry(radius_top: f64, radius_bottom: f64, height: f64, radial_segments: f64) -> BufferGeometry {
    cylinder_geometry_with(CylinderParams { radius_top, radius_bottom, height, radial_segments, ..Default::default() })
}

/// `new THREE.CylinderGeometry(...)`: the side (group 0), then the top cap (group 1) and the bottom cap (group 2)
/// unless open-ended or of zero radius.
pub fn cylinder_geometry_with(p: CylinderParams) -> BufferGeometry {
    cylinder_impl("CylinderGeometry", p)
}

fn cylinder_impl(kind: &'static str, p: CylinderParams) -> BufferGeometry {
    let (t, e, n) = (p.radius_top, p.radius_bottom, p.height);
    let i = floor(p.radial_segments);
    let r = floor(p.height_segments);
    let (a, o) = (p.theta_start, p.theta_length);
    let (iu, ru) = (i as usize, r as usize);
    let mut c: Vec<u32> = Vec::new(); // indices
    let mut h: Vec<f64> = Vec::new(); // vertices
    let mut u: Vec<f64> = Vec::new(); // normals
    let mut d: Vec<f64> = Vec::new(); // uvs
    let mut idx = 0u32; // index (p)
    let mut grid: Vec<Vec<u32>> = Vec::new(); // indexArray (m)
    let f = n / 2.0;
    let mut g = 0usize; // groupStart
    let mut groups = Vec::new();

    // generateTorso
    {
        let mut count = 0usize; // groupCount (_)
        let x = (e - t) / n; // slope
        for l in 0..=ru {
            let mut row = Vec::new();
            let gv = l as f64 / r;
            let rad = gv * (e - t) + t;
            for tt in 0..=iu {
                let ev = tt as f64 / i;
                let rr = ev * o + a;
                let sl = m::sin(rr);
                let cm = m::cos(rr);
                h.extend_from_slice(&[rad * sl, -gv * n + f, rad * cm]);
                let s = Vector3::new(sl, x, cm).normalize();
                u.extend_from_slice(&[s.x, s.y, s.z]);
                d.extend_from_slice(&[ev, 1.0 - gv]);
                row.push(idx);
                idx += 1;
            }
            grid.push(row);
        }
        for nn in 0..iu {
            for ii in 0..ru {
                let s = grid[ii][nn];
                let a2 = grid[ii + 1][nn];
                let o2 = grid[ii + 1][nn + 1];
                let l2 = grid[ii][nn + 1];
                if t > 0.0 || ii != 0 {
                    c.extend_from_slice(&[s, a2, l2]);
                    count += 3;
                }
                if e > 0.0 || ii != ru - 1 {
                    c.extend_from_slice(&[a2, o2, l2]);
                    count += 3;
                }
            }
        }
        groups.push((g, count, 0));
        g += count;
    }

    // generateCap(top)
    let mut cap = |top: bool| {
        let r0 = idx;
        let mut v = 0usize;
        let rad = if top { t } else { e };
        let x = if top { 1.0 } else { -1.0 };
        for _ in 1..=iu {
            h.extend_from_slice(&[0.0, f * x, 0.0]);
            u.extend_from_slice(&[0.0, x, 0.0]);
            d.extend_from_slice(&[0.5, 0.5]);
            idx += 1;
        }
        let y = idx;
        for tt in 0..=iu {
            let ev = tt as f64 / i * o + a;
            let nc = m::cos(ev);
            let rs = m::sin(ev);
            h.extend_from_slice(&[rad * rs, f * x, rad * nc]);
            u.extend_from_slice(&[0.0, x, 0.0]);
            d.extend_from_slice(&[0.5 * nc + 0.5, 0.5 * rs * x + 0.5]);
            idx += 1;
        }
        for tt in 0..iu as u32 {
            let ec = r0 + tt;
            let ic = y + tt;
            if top {
                c.extend_from_slice(&[ic, ic + 1, ec]);
            } else {
                c.extend_from_slice(&[ic + 1, ic, ec]);
            }
            v += 3;
        }
        groups.push((g, v, if top { 1 } else { 2 }));
        g += v;
    };
    if !p.open_ended {
        if t > 0.0 {
            cap(true);
        }
        if e > 0.0 {
            cap(false);
        }
    }
    finish(kind, c, &h, &u, &d, groups)
}

// ------------------------------------------------------------------------------------------------ ConeGeometry

/// `ConeGeometry(radius, height, radialSegments, heightSegments, openEnded, thetaStart, thetaLength)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConeParams {
    pub radius: f64,
    pub height: f64,
    pub radial_segments: f64,
    pub height_segments: f64,
    pub open_ended: bool,
    pub theta_start: f64,
    pub theta_length: f64,
}

impl Default for ConeParams {
    fn default() -> Self {
        ConeParams {
            radius: 1.0,
            height: 1.0,
            radial_segments: 32.0,
            height_segments: 1.0,
            open_ended: false,
            theta_start: 0.0,
            theta_length: 2.0 * PI,
        }
    }
}

/// `new THREE.ConeGeometry(radius, height, radialSegments)`.
pub fn cone_geometry(radius: f64, height: f64, radial_segments: f64) -> BufferGeometry {
    cone_geometry_with(ConeParams { radius, height, radial_segments, ..Default::default() })
}

/// `new THREE.ConeGeometry(...)`: a cylinder with a top radius of 0.
pub fn cone_geometry_with(p: ConeParams) -> BufferGeometry {
    cylinder_impl(
        "ConeGeometry",
        CylinderParams {
            radius_top: 0.0,
            radius_bottom: p.radius,
            height: p.height,
            radial_segments: p.radial_segments,
            height_segments: p.height_segments,
            open_ended: p.open_ended,
            theta_start: p.theta_start,
            theta_length: p.theta_length,
        },
    )
}

// ------------------------------------------------------------------------------------------------ SphereGeometry

/// `SphereGeometry(radius, widthSegments, heightSegments, phiStart, phiLength, thetaStart, thetaLength)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphereParams {
    pub radius: f64,
    pub width_segments: f64,
    pub height_segments: f64,
    pub phi_start: f64,
    pub phi_length: f64,
    pub theta_start: f64,
    pub theta_length: f64,
}

impl Default for SphereParams {
    fn default() -> Self {
        SphereParams {
            radius: 1.0,
            width_segments: 32.0,
            height_segments: 16.0,
            phi_start: 0.0,
            phi_length: 2.0 * PI,
            theta_start: 0.0,
            theta_length: PI,
        }
    }
}

/// `new THREE.SphereGeometry(radius, widthSegments, heightSegments)`.
pub fn sphere_geometry(radius: f64, width_segments: f64, height_segments: f64) -> BufferGeometry {
    sphere_geometry_with(SphereParams { radius, width_segments, height_segments, ..Default::default() })
}

/// `new THREE.SphereGeometry(...)`.
pub fn sphere_geometry_with(p: SphereParams) -> BufferGeometry {
    let t = p.radius;
    let e = m::max(3.0, floor(p.width_segments));
    let n = m::max(2.0, floor(p.height_segments));
    let (i, r, s, a) = (p.phi_start, p.phi_length, p.theta_start, p.theta_length);
    let (eu, nu) = (e as usize, n as usize);
    let o = m::min(s + a, PI); // thetaEnd
    let mut l = 0u32;
    let mut c: Vec<Vec<u32>> = Vec::new();
    let mut d: Vec<u32> = Vec::new();
    let (mut pp, mut mm, mut ff) = (Vec::new(), Vec::new(), Vec::new());
    for dy in 0..=nu {
        let mut g = Vec::new();
        let v = dy as f64 / n;
        let mut u_off = 0.0;
        if dy == 0 && s == 0.0 {
            u_off = 0.5 / e;
        } else if dy == nu && o == PI {
            u_off = -0.5 / e;
        }
        for nx in 0..=eu {
            let ou = nx as f64 / e;
            let h = Vector3::new(
                -t * m::cos(i + ou * r) * m::sin(s + v * a),
                t * m::cos(s + v * a),
                t * m::sin(i + ou * r) * m::sin(s + v * a),
            );
            pp.extend_from_slice(&[h.x, h.y, h.z]);
            let u = h.normalize();
            mm.extend_from_slice(&[u.x, u.y, u.z]);
            ff.extend_from_slice(&[ou + u_off, 1.0 - v]);
            g.push(l);
            l += 1;
        }
        c.push(g);
    }
    for ty in 0..nu {
        for ix in 0..eu {
            let a1 = c[ty][ix + 1];
            let b1 = c[ty][ix];
            let c1 = c[ty + 1][ix];
            let d1 = c[ty + 1][ix + 1];
            if ty != 0 || s > 0.0 {
                d.extend_from_slice(&[a1, b1, d1]);
            }
            if ty != nu - 1 || o < PI {
                d.extend_from_slice(&[b1, c1, d1]);
            }
        }
    }
    finish("SphereGeometry", d, &pp, &mm, &ff, vec![])
}

// ------------------------------------------------------------------------------------------------ PlaneGeometry

/// `new THREE.PlaneGeometry(width, height, widthSegments, heightSegments)`: in the XY plane, facing +Z.
pub fn plane_geometry(width: f64, height: f64, width_segments: f64, height_segments: f64) -> BufferGeometry {
    let (t, e) = (width, height);
    let r = t / 2.0;
    let s = e / 2.0;
    let a = floor(width_segments);
    let o = floor(height_segments);
    let l = a as usize + 1;
    let c = o as usize + 1;
    let h = t / a;
    let u = e / o;
    let (mut d, mut p, mut mm, mut f) = (Vec::<u32>::new(), Vec::new(), Vec::new(), Vec::new());
    for ty in 0..c {
        let ey = ty as f64 * u - s;
        for nx in 0..l {
            let ix = nx as f64 * h - r;
            p.extend_from_slice(&[ix, -ey, 0.0]);
            mm.extend_from_slice(&[0.0, 0.0, 1.0]);
            f.push(nx as f64 / a);
            f.push(1.0 - ty as f64 / o);
        }
    }
    for ty in 0..o as usize {
        for ex in 0..a as usize {
            let n0 = (ex + l * ty) as u32;
            let i0 = (ex + l * (ty + 1)) as u32;
            let r0 = (ex + 1 + l * (ty + 1)) as u32;
            let s0 = (ex + 1 + l * ty) as u32;
            d.extend_from_slice(&[n0, i0, s0]);
            d.extend_from_slice(&[i0, r0, s0]);
        }
    }
    finish("PlaneGeometry", d, &p, &mm, &f, vec![])
}

// ------------------------------------------------------------------------------------------------ TorusGeometry

/// `new THREE.TorusGeometry(radius, tube, radialSegments, tubularSegments, arc)` (three's defaults: 1, 0.4, 12, 48, 2 pi).
pub fn torus_geometry(radius: f64, tube: f64, radial_segments: f64, tubular_segments: f64, arc: f64) -> BufferGeometry {
    let (t, e, r) = (radius, tube, arc);
    let n = floor(radial_segments);
    let i = floor(tubular_segments);
    let (nu, iu) = (n as usize, i as usize);
    let (mut s, mut a, mut o, mut l) = (Vec::<u32>::new(), Vec::new(), Vec::new(), Vec::new());
    for sj in 0..=nu {
        for di in 0..=iu {
            let p = di as f64 / i * r;
            let mv = sj as f64 / n * PI * 2.0;
            let h = Vector3::new((t + e * m::cos(mv)) * m::cos(p), (t + e * m::cos(mv)) * m::sin(p), e * m::sin(mv));
            a.extend_from_slice(&[h.x, h.y, h.z]);
            let c = Vector3::new(t * m::cos(p), t * m::sin(p), 0.0);
            let u = h.sub(c).normalize();
            o.extend_from_slice(&[u.x, u.y, u.z]);
            l.push(di as f64 / i);
            l.push(sj as f64 / n);
        }
    }
    let w = iu + 1;
    for tj in 1..=nu {
        for ei in 1..=iu {
            let n0 = (w * tj + ei - 1) as u32;
            let r0 = (w * (tj - 1) + ei - 1) as u32;
            let a0 = (w * (tj - 1) + ei) as u32;
            let o0 = (w * tj + ei) as u32;
            s.extend_from_slice(&[n0, r0, o0]);
            s.extend_from_slice(&[r0, a0, o0]);
        }
    }
    finish("TorusGeometry", s, &a, &o, &l, vec![])
}

// ------------------------------------------------------------------------------------------------ CircleGeometry

/// JS `for (let i = 0; i < end; i++)` with a bound that need not be an integer: how many times the body runs.
#[inline]
fn js_below(end: f64) -> usize {
    if end > 0.0 { end.ceil() as usize } else { 0 }
}

/// JS `for (let i = start; i <= end; i++)` with a bound that need not be an integer: how many times the body runs.
#[inline]
fn js_upto(start: f64, end: f64) -> usize {
    if end >= start { (end - start).floor() as usize + 1 } else { 0 }
}

/// `new THREE.CircleGeometry(radius, segments, thetaStart, thetaLength)` (defaults 1, 32, 0, 2 pi). `segments` is
/// raised to 3 but not floored, as in three.
pub fn circle_geometry(radius: f64, segments: f64, theta_start: f64, theta_length: f64) -> BufferGeometry {
    let t = radius;
    let e = m::max(3.0, segments);
    let (n, i) = (theta_start, theta_length);
    let mut r: Vec<f64> = Vec::new();
    let mut s: Vec<f64> = vec![0.0, 0.0, 0.0];
    let mut a: Vec<f64> = vec![0.0, 0.0, 1.0];
    let mut o: Vec<f64> = vec![0.5, 0.5];
    let mut h = 3;
    for k in 0..js_upto(0.0, e) {
        let u = n + k as f64 / e * i;
        let lx = t * m::cos(u);
        let ly = t * m::sin(u);
        s.extend_from_slice(&[lx, ly, 0.0]);
        a.extend_from_slice(&[0.0, 0.0, 1.0]);
        let cx = (s[h] / t + 1.0) / 2.0;
        let cy = (s[h + 1] / t + 1.0) / 2.0;
        o.extend_from_slice(&[cx, cy]);
        h += 3;
    }
    for k in 0..js_upto(1.0, e) {
        let tt = 1.0 + k as f64;
        r.extend_from_slice(&[tt, tt + 1.0, 0.0]);
    }
    finish_js("CircleGeometry", &r, &s, &a, &o)
}

/// [`finish`] with an index of JS numbers.
fn finish_js(kind: &'static str, index: &[f64], pos: &[f64], nrm: &[f64], uv: &[f64]) -> BufferGeometry {
    let mut g = finish(kind, vec![], pos, nrm, uv, vec![]);
    g.set_index_attribute(Some(index_from_js(index)));
    g
}

// ------------------------------------------------------------------------------------------------ RingGeometry

/// `new THREE.RingGeometry(innerRadius, outerRadius, thetaSegments, phiSegments, thetaStart, thetaLength)`
/// (defaults 0.5, 1, 32, 1, 0, 2 pi). Segment counts are raised to 3 / 1, not floored.
pub fn ring_geometry(
    inner_radius: f64,
    outer_radius: f64,
    theta_segments: f64,
    phi_segments: f64,
    theta_start: f64,
    theta_length: f64,
) -> BufferGeometry {
    let (t, e) = (inner_radius, outer_radius);
    let n = m::max(3.0, theta_segments);
    let i = m::max(1.0, phi_segments);
    let (r, s) = (theta_start, theta_length);
    let (mut a, mut o, mut l, mut c) = (Vec::<f64>::new(), Vec::new(), Vec::new(), Vec::new());
    let mut h = t;
    let u = (e - t) / i;
    for _ in 0..js_upto(0.0, i) {
        for k in 0..js_upto(0.0, n) {
            let iv = r + k as f64 / n * s;
            let d = Vector3::new(h * m::cos(iv), h * m::sin(iv), 0.0);
            o.extend_from_slice(&[d.x, d.y, d.z]);
            l.extend_from_slice(&[0.0, 0.0, 1.0]);
            let p = Vector2::new((d.x / e + 1.0) / 2.0, (d.y / e + 1.0) / 2.0);
            c.extend_from_slice(&[p.x, p.y]);
        }
        h += u;
    }
    for j in 0..js_below(i) {
        let ev = j as f64 * (n + 1.0);
        for k in 0..js_below(n) {
            let iv = k as f64 + ev;
            let (r0, s0, o0, l0) = (iv, iv + n + 1.0, iv + n + 2.0, iv + 1.0);
            a.extend_from_slice(&[r0, s0, l0]);
            a.extend_from_slice(&[s0, o0, l0]);
        }
    }
    finish_js("RingGeometry", &a, &o, &l, &c)
}

// ------------------------------------------------------------------------------------------------ PolyhedronGeometry

/// `new THREE.PolyhedronGeometry(vertices, indices, radius, detail)`: every face subdivided `detail` times, the
/// points pushed onto the sphere of `radius`, spherical UVs with three's seam corrections; non-indexed. Flat normals
/// (`computeVertexNormals`) at detail 0, the normalised positions otherwise. (`detail` is an integer here; three does
/// not floor it, and the game passes integers.)
pub fn polyhedron_geometry(vertices: &[f64], indices: &[usize], radius: f64, detail: u32) -> BufferGeometry {
    polyhedron_impl("PolyhedronGeometry", vertices, indices, radius, detail)
}

fn polyhedron_impl(kind: &'static str, t: &[f64], e: &[usize], n: f64, i: u32) -> BufferGeometry {
    let mut r: Vec<f64> = Vec::new(); // vertexBuffer
    let mut s: Vec<f64> = Vec::new(); // uvBuffer
    let push = |r: &mut Vec<f64>, v: Vector3| r.extend_from_slice(&[v.x, v.y, v.z]);
    let vertex = |k: usize| Vector3::new(t[3 * k], t[3 * k + 1], t[3 * k + 2]);
    // subdivide(detail) / subdivideFace(a, b, c, detail)
    let cols = i as usize + 1;
    let colsf = (i + 1) as f64;
    for f in e.as_chunks::<3>().0 {
        let (a, b, c) = (vertex(f[0]), vertex(f[1]), vertex(f[2]));
        let mut v: Vec<Vec<Vector3>> = Vec::with_capacity(cols + 1);
        for ii in 0..=cols {
            let aj = a.lerp(c, ii as f64 / colsf);
            let bj = b.lerp(c, ii as f64 / colsf);
            let rows = cols - ii;
            let mut row = Vec::with_capacity(rows + 1);
            for j in 0..=rows {
                row.push(if j == 0 && ii == cols { aj } else { aj.lerp(bj, j as f64 / rows as f64) });
            }
            v.push(row);
        }
        for ii in 0..cols {
            for j in 0..2 * (cols - ii) - 1 {
                let k = j / 2;
                if j % 2 == 0 {
                    push(&mut r, v[ii][k + 1]);
                    push(&mut r, v[ii + 1][k]);
                    push(&mut r, v[ii][k]);
                } else {
                    push(&mut r, v[ii][k + 1]);
                    push(&mut r, v[ii + 1][k + 1]);
                    push(&mut r, v[ii + 1][k]);
                }
            }
        }
    }
    // applyRadius(radius)
    for k in (0..r.len()).step_by(3) {
        let v = Vector3::new(r[k], r[k + 1], r[k + 2]).normalize().multiply_scalar(n);
        r[k] = v.x;
        r[k + 1] = v.y;
        r[k + 2] = v.z;
    }
    // generateUVs()
    let azimuth = |v: Vector3| m::atan2(v.z, -v.x);
    let inclination = |v: Vector3| m::atan2(-v.y, (v.x * v.x + v.z * v.z).sqrt());
    for k in (0..r.len()).step_by(3) {
        let v = Vector3::new(r[k], r[k + 1], r[k + 2]);
        let u = azimuth(v) / 2.0 / PI + 0.5;
        let w = inclination(v) / PI + 0.5;
        s.push(u);
        s.push(1.0 - w);
    }
    // correctUVs()
    let mut u = 0;
    let mut d = 0;
    while u < r.len() {
        let a = Vector3::new(r[u], r[u + 1], r[u + 2]);
        let b = Vector3::new(r[u + 3], r[u + 4], r[u + 5]);
        let c = Vector3::new(r[u + 6], r[u + 7], r[u + 8]);
        let (ua, ub, uc) = (s[d], s[d + 2], s[d + 4]);
        let centroid = a.add(b).add(c).divide_scalar(3.0);
        let p = azimuth(centroid);
        for (ux, stride, vector) in [(ua, d, a), (ub, d + 2, b), (uc, d + 4, c)] {
            if p < 0.0 && ux == 1.0 {
                s[stride] = ux - 1.0;
            }
            if vector.x == 0.0 && vector.z == 0.0 {
                s[stride] = p / 2.0 / PI + 0.5;
            }
        }
        u += 9;
        d += 6;
    }
    // correctSeam()
    for k in (0..s.len()).step_by(6) {
        let (x0, x1, x2) = (s[k], s[k + 2], s[k + 4]);
        let mx = m::max(m::max(x0, x1), x2);
        let mn = m::min(m::min(x0, x1), x2);
        if mx > 0.9 && mn < 0.1 {
            if x0 < 0.2 {
                s[k] += 1.0;
            }
            if x1 < 0.2 {
                s[k + 2] += 1.0;
            }
            if x2 < 0.2 {
                s[k + 4] += 1.0;
            }
        }
    }
    let mut g = BufferGeometry::new();
    g.kind = kind;
    g.set_attribute("position", BufferAttribute::from_f64(&r, 3));
    g.set_attribute("normal", BufferAttribute::from_f64(&r, 3));
    g.set_attribute("uv", BufferAttribute::from_f64(&s, 2));
    if i == 0 {
        g.compute_vertex_normals();
    } else {
        g.normalize_normals();
    }
    g
}

/// `new THREE.TetrahedronGeometry(radius, detail)`.
pub fn tetrahedron_geometry(radius: f64, detail: u32) -> BufferGeometry {
    let v = [1.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, -1.0];
    let ix = [2, 1, 0, 0, 3, 2, 1, 3, 0, 2, 3, 1];
    polyhedron_impl("TetrahedronGeometry", &v, &ix, radius, detail)
}

/// `new THREE.OctahedronGeometry(radius, detail)`.
pub fn octahedron_geometry(radius: f64, detail: u32) -> BufferGeometry {
    let v = [1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0];
    let ix = [0, 2, 4, 0, 4, 3, 0, 3, 5, 0, 5, 2, 1, 2, 5, 1, 5, 3, 1, 3, 4, 1, 4, 2];
    polyhedron_impl("OctahedronGeometry", &v, &ix, radius, detail)
}

/// `new THREE.IcosahedronGeometry(radius, detail)`.
pub fn icosahedron_geometry(radius: f64, detail: u32) -> BufferGeometry {
    let t = (1.0 + 5f64.sqrt()) / 2.0;
    #[rustfmt::skip]
    let v = [
        -1.0, t, 0.0, 1.0, t, 0.0, -1.0, -t, 0.0, 1.0, -t, 0.0, 0.0, -1.0, t, 0.0, 1.0, t, 0.0, -1.0, -t, 0.0, 1.0, -t,
        t, 0.0, -1.0, t, 0.0, 1.0, -t, 0.0, -1.0, -t, 0.0, 1.0,
    ];
    #[rustfmt::skip]
    let ix = [
        0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8, 3, 9, 4, 3, 4, 2,
        3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1,
    ];
    polyhedron_impl("IcosahedronGeometry", &v, &ix, radius, detail)
}

/// `new THREE.DodecahedronGeometry(radius, detail)`.
pub fn dodecahedron_geometry(radius: f64, detail: u32) -> BufferGeometry {
    let t = (1.0 + 5f64.sqrt()) / 2.0;
    let r = 1.0 / t;
    #[rustfmt::skip]
    let v = [
        -1.0, -1.0, -1.0, -1.0, -1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, 1.0, -1.0,
        1.0, 1.0, 1.0, 0.0, -r, -t, 0.0, -r, t, 0.0, r, -t, 0.0, r, t, -r, -t, 0.0, -r, t, 0.0, r, -t, 0.0, r, t, 0.0, -t,
        0.0, -r, t, 0.0, -r, -t, 0.0, r, t, 0.0, r,
    ];
    #[rustfmt::skip]
    let ix = [
        3, 11, 7, 3, 7, 15, 3, 15, 13, 7, 19, 17, 7, 17, 6, 7, 6, 15, 17, 4, 8, 17, 8, 10, 17, 10, 6, 8, 0, 16, 8, 16, 2,
        8, 2, 10, 0, 12, 1, 0, 1, 18, 0, 18, 16, 6, 10, 2, 6, 2, 13, 6, 13, 15, 2, 16, 18, 2, 18, 3, 2, 3, 13, 18, 1, 9,
        18, 9, 11, 18, 11, 3, 4, 14, 12, 4, 12, 0, 4, 0, 8, 11, 9, 5, 11, 5, 19, 11, 19, 7, 19, 5, 14, 19, 14, 4, 19, 4,
        17, 1, 12, 14, 1, 14, 5, 1, 5, 9,
    ];
    polyhedron_impl("DodecahedronGeometry", &v, &ix, radius, detail)
}

// ------------------------------------------------------------------------------------------------ LatheGeometry

/// `new THREE.LatheGeometry(points, segments, phiStart, phiLength)` (defaults: three's three-point profile, 12, 0,
/// 2 pi): the profile (x = radius, y = height) swept around Y. Smooth normals from the profile's segment normals.
pub fn lathe_geometry(points: &[Vector2], segments: f64, phi_start: f64, phi_length: f64) -> BufferGeometry {
    lathe_impl("LatheGeometry", points, segments, phi_start, phi_length)
}

/// three's default lathe profile: (0, -0.5), (0.5, 0), (0, 0.5).
pub fn lathe_default_points() -> Vec<Vector2> {
    vec![Vector2::new(0.0, -0.5), Vector2::new(0.5, 0.0), Vector2::new(0.0, 0.5)]
}

pub(crate) fn lathe_impl(kind: &'static str, t: &[Vector2], segments: f64, n: f64, phi_length: f64) -> BufferGeometry {
    let e = floor(segments);
    let i = ngc_core::three::math_utils::clamp(phi_length, 0.0, 2.0 * PI);
    let (mut r, mut s, mut a, mut o, mut l) =
        (Vec::<u32>::new(), Vec::new(), Vec::new(), Vec::<f64>::new(), Vec::new());
    let c = 1.0 / e;
    let mut mprev = Vector3::ZERO;
    let last = t.len() - 1;
    for j in 0..=last {
        if j == 0 {
            let f = t[j + 1].x - t[j].x;
            let g = t[j + 1].y - t[j].y;
            let d = Vector3::new(1.0 * g, -f, 0.0 * g);
            mprev = d;
            let d = d.normalize();
            o.extend_from_slice(&[d.x, d.y, d.z]);
        } else if j == last {
            o.extend_from_slice(&[mprev.x, mprev.y, mprev.z]);
        } else {
            let f = t[j + 1].x - t[j].x;
            let g = t[j + 1].y - t[j].y;
            let d = Vector3::new(1.0 * g, -f, 0.0 * g);
            let p = d;
            let d = Vector3::new(d.x + mprev.x, d.y + mprev.y, d.z + mprev.z).normalize();
            o.extend_from_slice(&[d.x, d.y, d.z]);
            mprev = p;
        }
    }
    let eu = e as usize;
    for ri in 0..=eu {
        let d = n + ri as f64 * c * i;
        let p = m::sin(d);
        let mc = m::cos(d);
        for nj in 0..=last {
            s.extend_from_slice(&[t[nj].x * p, t[nj].y, t[nj].x * mc]);
            a.push(ri as f64 / e);
            a.push(nj as f64 / last as f64);
            l.extend_from_slice(&[o[3 * nj] * p, o[3 * nj + 1], o[3 * nj] * mc]);
        }
    }
    let len = t.len();
    for ni in 0..eu {
        for ej in 0..last {
            let base = ej + ni * len;
            let (s0, a0, o0, l0) = (base as u32, (base + len) as u32, (base + len + 1) as u32, (base + 1) as u32);
            r.extend_from_slice(&[s0, a0, l0]);
            r.extend_from_slice(&[o0, l0, a0]);
        }
    }
    let mut g = BufferGeometry::new();
    g.kind = kind;
    g.set_index(r);
    g.set_attribute("position", BufferAttribute::from_f64(&s, 3));
    g.set_attribute("uv", BufferAttribute::from_f64(&a, 2));
    g.set_attribute("normal", BufferAttribute::from_f64(&l, 3));
    g
}

// ------------------------------------------------------------------------------------------------ EdgesGeometry

/// `new THREE.EdgesGeometry(geometry, thresholdAngle)` (default 1 degree): line segments along the edges whose two
/// faces meet at more than the threshold, and along open edges. Vertices are hashed by their positions rounded to
/// 1e-4; the edge table keeps JS object key order (insertion order: the keys are never array indices).
pub fn edges_geometry(geometry: &BufferGeometry, threshold_angle: f64) -> BufferGeometry {
    use crate::bounds::triangle_normal;
    use ngc_core::jsutil::js_num_str;
    use std::collections::HashMap;
    struct Edge {
        index0: usize,
        index1: usize,
        normal: Vector3,
    }
    let i = m::pow(10.0, 4.0);
    let r = m::cos(ngc_core::three::math_utils::DEG2RAD * threshold_angle);
    let s = geometry.index.as_ref();
    let a = geometry.position();
    let o = s.map_or(a.count(), |s| s.count());
    let mut keys: Vec<String> = Vec::new();
    let mut u: HashMap<String, Option<Edge>> = HashMap::new();
    let mut d: Vec<f64> = Vec::new();
    let hash = |v: Vector3| {
        format!("{},{},{}", js_num_str(m::round(v.x * i)), js_num_str(m::round(v.y * i)), js_num_str(m::round(v.z * i)))
    };
    let mut t = 0;
    while t < o {
        let l = match s {
            Some(s) => [s.get_x(t) as usize, s.get_x(t + 1) as usize, s.get_x(t + 2) as usize],
            None => [t, t + 1, t + 2],
        };
        let tri = [a.vec3(l[0]), a.vec3(l[1]), a.vec3(l[2])];
        let xu = triangle_normal(tri[0], tri[1], tri[2]);
        let h = [hash(tri[0]), hash(tri[1]), hash(tri[2])];
        if h[0] != h[1] && h[1] != h[2] && h[2] != h[0] {
            for j in 0..3 {
                let e = (j + 1) % 3;
                let (n, ii) = (&h[j], &h[e]);
                let (sv, av) = (tri[j], tri[e]);
                let ok = format!("{n}_{ii}");
                let pk = format!("{ii}_{n}");
                if let Some(Some(edge)) = u.get(&pk) {
                    if xu.dot(edge.normal) <= r {
                        d.extend_from_slice(&[sv.x, sv.y, sv.z]);
                        d.extend_from_slice(&[av.x, av.y, av.z]);
                    }
                    u.insert(pk, None);
                } else if let std::collections::hash_map::Entry::Vacant(slot) = u.entry(ok) {
                    keys.push(slot.key().clone());
                    slot.insert(Some(Edge { index0: l[j], index1: l[e], normal: xu }));
                }
            }
        }
        t += 3;
    }
    for k in &keys {
        if let Some(Some(edge)) = u.get(k) {
            let v0 = a.vec3(edge.index0);
            let v1 = a.vec3(edge.index1);
            d.extend_from_slice(&[v0.x, v0.y, v0.z]);
            d.extend_from_slice(&[v1.x, v1.y, v1.z]);
        }
    }
    let mut g = BufferGeometry::new();
    g.kind = "EdgesGeometry";
    g.set_attribute("position", BufferAttribute::from_f64(&d, 3));
    g
}
