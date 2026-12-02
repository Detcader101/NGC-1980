//! `game/js/hueygeo.js`: the geometry kit of the hi-fi UH-1H. Smooth lofted surfaces from cross-section tables with
//! analytic normals, UVs, an arc-length texture space, curves on those surfaces (marching squares on a signed-distance
//! field), sweeps along them, airfoil lofts, rounded boxes, welding, merging, mirroring, and the signed distances.
//!
//! Against `ngc_geo::loftkit` (the same idea, distilled later into units/air/loftkit.js): `track` is the same
//! Fritsch-Carlson monotone cubic and is reused; the cross-section is NOT the same (this one is the ray
//! parameterisation `r = (|sin|^n + |cos|^n)^(-1/n)`, loftkit's the `|sin|^(2/n)` form) and the grid / station helpers
//! differ in rounding and attributes, so they are ported here from this file.
//!
//! The texture half (`vnoise`, `fbm`, `hash2`, `glyphs`, `bake`) is here too; hueyhifi.js `buildTextures`, which bakes
//! the skin with it, is `crate::hueytex`. The canvas text `glyphs` draws is not pixel arithmetic: see [`Glyphs`].

use ngc_core::jsmath as m;
use ngc_core::jsutil::to_fixed_num;
use ngc_core::three::{Matrix4, Quaternion, Vector2, Vector3};
use ngc_geo::BufferGeometry;
use ngc_geo::attribute::{Array, BufferAttribute};
use ngc_geo::curves::{CatmullRomCurve3, CurveType};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry, tube_geometry};
use ngc_geo::loftkit::{Track, track};
use ngc_geo::model::{Filter, Texture, Wrap};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{CylinderParams, cylinder_geometry_with, lathe_geometry};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f64::consts::PI;

pub const TAU: f64 = PI * 2.0;

/// `clamp(v, a, b)`: `Math.min(b, Math.max(a, v))`.
#[inline]
pub fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}

/// `sstep(a, b, x)`: smoothstep.
#[inline]
pub fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `mix(a, b, t)`.
#[inline]
pub fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// JS truthiness of a number (`lean && ...`).
#[inline]
fn truthy(v: f64) -> bool {
    v != 0.0 && !v.is_nan()
}

// ------------------------------------------------------------------------------------------------ cross-section

/// `secPt(T, B, W, ym, nT, nB, phi, o, lean, crown)`: superellipse halves joined at the widest line `ym`, by the ray
/// parameterisation (even spacing round the section). phi 0 = top centre, PI/2 = right (+x), PI = keel. Returns (x, y).
pub fn sec_pt(t: f64, b: f64, w: f64, ym: f64, n_t: f64, n_b: f64, phi: f64, lean: f64, crown: f64) -> (f64, f64) {
    let s = m::sin(phi);
    let c = m::cos(phi);
    let up = c >= 0.0;
    let n = if up { n_t } else { n_b };
    let r = m::pow(m::pow(s.abs(), n) + m::pow(c.abs(), n), -1.0 / n);
    let mut x = w * s * r;
    let mut y = if up { ym + (t - ym) * c * r } else { ym + (ym - b) * c * r };
    if truthy(lean) && up && t > ym {
        x *= 1.0 - lean * (y - ym) / (t - ym);
    }
    if truthy(crown) && up && w > 0.0 {
        let q = m::min(1.0, (x / w).abs() / 0.6);
        y -= crown * q * q * c * c;
    }
    (x, y)
}

// ------------------------------------------------------------------------------------------------ body surface

/// `bodySurface(keys)`: keys `[z, T, B, W, ym, nT, nB, lean?, crown?]` -> a surface with `at`, `normal`, `params`,
/// `yToPhi`, `xToPhi`.
pub struct BodySurface {
    tr: Track,
    /// the JS closure's `p` (its length, the number of value columns, decides whether lean / crown are read)
    p: RefCell<Vec<f64>>,
    pub z0: f64,
    pub z1: f64,
}

/// `bodySurface(keys)`.
pub fn body_surface(keys: &[Vec<f64>]) -> BodySurface {
    let tr = track(keys);
    let cols = keys[0].len() - 1;
    BodySurface { tr, p: RefCell::new(vec![0.0; cols]), z0: keys[0][0], z1: keys[keys.len() - 1][0] }
}

impl BodySurface {
    /// `at(z, phi)`: a surface point.
    pub fn at(&self, z: f64, phi: f64) -> Vector3 {
        let mut p = self.p.borrow_mut();
        self.tr.eval_into(z, &mut p);
        let n = p.len();
        let (x, y) = sec_pt(
            p[0],
            p[1],
            m::max(0.0, p[2]),
            p[3],
            m::max(2.0, p[4]),
            m::max(2.0, p[5]),
            phi,
            if n > 6 { m::max(0.0, p[6]) } else { 0.0 },
            if n > 7 { m::max(0.0, p[7]) } else { 0.0 },
        );
        Vector3::new(x, y, z)
    }

    /// `normal(z, phi)`: from central differences of the surface (unit length).
    pub fn normal(&self, z: f64, phi: f64) -> Vector3 {
        let e = 1e-3;
        let ez = 2e-3;
        let a = self.at(z, phi - e);
        let bq = self.at(z, phi + e);
        let c = self.at(m::max(self.z0, z - ez), phi);
        let d = self.at(m::min(self.z1, z + ez), phi);
        let (px, py, pz) = (bq.x - a.x, bq.y - a.y, bq.z - a.z);
        let (zx, zy, zz) = (d.x - c.x, d.y - c.y, d.z - c.z);
        let nx = zy * pz - zz * py;
        let ny = zz * px - zx * pz;
        let nz = zx * py - zy * px;
        let l = m::hypot3(nx, ny, nz);
        if l < 1e-10 {
            return Vector3::new(0.0, 0.0, if z < (self.z0 + self.z1) / 2.0 { -1.0 } else { 1.0 });
        }
        Vector3::new(nx / l, ny / l, nz / l)
    }

    /// `params(z)`: the interpolated [T, B, W, ym, nT, nB, lean, crown] (as many as the keys have).
    pub fn params(&self, z: f64) -> Vec<f64> {
        self.tr.eval(z)
    }

    /// `yToPhi(z, y, side = 1)`: the phi on one side (+1 right / -1 left) where the section reaches height y.
    pub fn y_to_phi(&self, z: f64, y: f64, side: f64) -> f64 {
        let (mut a, mut b) = (0.0, PI);
        for _ in 0..40 {
            let mm = (a + b) / 2.0;
            let o = self.at(z, mm);
            if o.y > y {
                a = mm;
            } else {
                b = mm;
            }
        }
        let mm = (a + b) / 2.0;
        if side > 0.0 { mm } else { TAU - mm }
    }

    /// `xToPhi(z, x, top = true, side = 1)`: the phi on the upper (top) or lower half of one side where |x| is reached.
    pub fn x_to_phi(&self, z: f64, x: f64, top: bool, side: f64) -> f64 {
        let (mut a, mut b) = if top { (0.0, PI / 2.0) } else { (PI / 2.0, PI) };
        for _ in 0..40 {
            let mm = (a + b) / 2.0;
            let o = self.at(z, mm);
            if (o.x < x.abs()) == top {
                a = mm;
            } else {
                b = mm;
            }
        }
        let mm = (a + b) / 2.0;
        if side > 0.0 { mm } else { TAU - mm }
    }
}

// ------------------------------------------------------------------------------------------------ arc-length space

/// `arcSpace(S, { n = 256, zs = 96 })`: one texel density over a lofted body (u = z, v = arc length from the keel).
/// It keeps the JS's per-column cache (`column(z)` rebuilds the arc table when z changes); the table is a function of
/// z alone, so the cache cannot change a result.
pub struct ArcSpace<'s> {
    s: &'s BodySurface,
    n: usize,
    pub pmax: f64,
    tab: RefCell<Vec<f64>>,
    cz: Cell<f64>,
    cp: Cell<f64>,
}

fn perim(s: &BodySurface, n: usize, z: f64, tab: Option<&mut [f64]>) -> f64 {
    let (mut l, mut px, mut py) = (0.0, 0.0, 0.0);
    let mut tab = tab;
    for i in 0..=n {
        let o = s.at(z, PI + TAU * i as f64 / n as f64);
        if i > 0 {
            l += m::hypot2(o.x - px, o.y - py);
        }
        px = o.x;
        py = o.y;
        if let Some(t) = tab.as_deref_mut() {
            t[i] = l;
        }
    }
    l
}

/// `arcSpace(S)` with the defaults.
pub fn arc_space(s: &BodySurface) -> ArcSpace<'_> {
    arc_space_with(s, 256, 96)
}

/// `arcSpace(S, { n, zs })`.
pub fn arc_space_with(s: &BodySurface, n: usize, zs: usize) -> ArcSpace<'_> {
    let mut pmax: f64 = 0.0;
    for i in 0..=zs {
        pmax = m::max(pmax, perim(s, n, s.z0 + (s.z1 - s.z0) * i as f64 / zs as f64, None));
    }
    ArcSpace { s, n, pmax, tab: RefCell::new(vec![0.0; n + 1]), cz: Cell::new(f64::NAN), cp: Cell::new(0.0) }
}

impl ArcSpace<'_> {
    /// `column(z)`: the perimeter at z (the arc table rebuilt when z changed).
    pub fn column(&self, z: f64) -> f64 {
        if z != self.cz.get() {
            self.cz.set(z);
            let mut t = self.tab.borrow_mut();
            self.cp.set(perim(self.s, self.n, z, Some(&mut t)));
        }
        self.cp.get()
    }

    /// `uv(z, phi)` -> [u, v].
    pub fn uv(&self, z: f64, phi: f64) -> [f64; 2] {
        self.column(z);
        let mut t = ((phi - PI) % TAU + TAU) % TAU;
        if phi - PI >= TAU - 1e-9 {
            t = TAU;
        }
        let n = self.n as f64;
        let f = t / TAU * n;
        let i = m::min(n - 1.0, f.floor()) as usize;
        let tab = self.tab.borrow();
        let s = tab[i] + (tab[i + 1] - tab[i]) * (f - i as f64);
        [(z - self.s.z0) / (self.s.z1 - self.s.z0), s / self.pmax]
    }

    /// `phiAt(v)` for the current column (`None` past the perimeter).
    pub fn phi_at(&self, v: f64) -> Option<f64> {
        let s = v * self.pmax;
        if s > self.cp.get() {
            return None;
        }
        let tab = self.tab.borrow();
        let (mut a, mut b) = (0usize, self.n);
        while b - a > 1 {
            let mm = (a + b) >> 1;
            if tab[mm] <= s {
                a = mm;
            } else {
                b = mm;
            }
        }
        let f = (s - tab[a]) / m::max(1e-9, tab[b] - tab[a]);
        Some((PI + TAU * (a as f64 + f) / self.n as f64) % TAU)
    }
}

// ------------------------------------------------------------------------------------------------ grids, stations

/// `gridGeo`'s options: `off` along the normal, `keep(i, j)` per quad, `uv(z, phi)` (default: z over the length,
/// phi / TAU), `flip`.
#[derive(Default)]
pub struct GridOpts<'a> {
    pub off: f64,
    pub keep: Option<&'a dyn Fn(usize, usize) -> bool>,
    pub uv: Option<&'a dyn Fn(f64, f64) -> [f64; 2]>,
    pub flip: bool,
}

/// `gridGeo(S, zs, phis, opts)`: a grid mesh over a surface (position, normal, uv; Uint16 / Uint32 index).
pub fn grid_geo(s: &BodySurface, zs: &[f64], phis: &[f64], o: &GridOpts) -> BufferGeometry {
    let (nz, np) = (zs.len(), phis.len());
    let mut pos = vec![0f32; nz * np * 3];
    let mut nor = vec![0f32; nz * np * 3];
    let mut uvs = vec![0f32; nz * np * 2];
    for i in 0..nz {
        for j in 0..np {
            let k = i * np + j;
            let p = s.at(zs[i], phis[j]);
            let n = s.normal(zs[i], phis[j]);
            pos[k * 3] = (p.x + n.x * o.off) as f32;
            pos[k * 3 + 1] = (p.y + n.y * o.off) as f32;
            pos[k * 3 + 2] = (p.z + n.z * o.off) as f32;
            nor[k * 3] = n.x as f32;
            nor[k * 3 + 1] = n.y as f32;
            nor[k * 3 + 2] = n.z as f32;
            let t = match o.uv {
                Some(f) => f(zs[i], phis[j]),
                None => [(zs[i] - s.z0) / (s.z1 - s.z0), phis[j] / TAU],
            };
            uvs[k * 2] = t[0] as f32;
            uvs[k * 2 + 1] = t[1] as f32;
        }
    }
    let mut idx: Vec<u32> = Vec::new();
    for i in 0..nz.saturating_sub(1) {
        for j in 0..np.saturating_sub(1) {
            if let Some(keep) = o.keep
                && !keep(i, j)
            {
                continue;
            }
            let a = (i * np + j) as u32;
            let b = a + 1;
            let d = a + np as u32;
            let c = d + 1;
            if o.flip {
                idx.extend_from_slice(&[a, b, d, b, c, d]);
            } else {
                idx.extend_from_slice(&[a, d, b, b, d, c]);
            }
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(pos, 3));
    g.set_attribute("normal", BufferAttribute::from_f32(nor, 3));
    g.set_attribute("uv", BufferAttribute::from_f32(uvs, 2));
    g.set_index(idx);
    g
}

/// A JS `Set` of numbers in insertion order (SameValueZero: 0 and -0 are one value, the first kept), then
/// `[...s].sort((p, q) => p - q)` (a consistent comparator: stable).
fn set_sorted(vals: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let mut s: Vec<f64> = Vec::new();
    for v in vals {
        if !s.contains(&v) {
            s.push(v);
        }
    }
    s.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    s
}

/// `steps(a, b, n, extra)`: evenly spaced values (rounded to 5 decimals) with extra stops strictly inside (a, b).
pub fn steps(a: f64, b: f64, n: usize, extra: &[f64]) -> Vec<f64> {
    let nf = n as f64;
    let mut v: Vec<f64> = (0..=n).map(|i| to_fixed_num(a + (b - a) * i as f64 / nf, 5)).collect();
    for &e in extra {
        if e > a && e < b {
            v.push(to_fixed_num(e, 5));
        }
    }
    set_sorted(v)
}

/// `stations(ranges, extra)`: stations along z with a spacing per range `[z0, z1, step]` (5 decimals).
pub fn stations(ranges: &[[f64; 3]], extra: &[f64]) -> Vec<f64> {
    let mut v = Vec::new();
    for &[a, b, st] in ranges {
        let n = m::max(1.0, m::round((b - a) / st));
        let mut i = 0.0;
        while i <= n {
            v.push(to_fixed_num(a + (b - a) * i / n, 5));
            i += 1.0;
        }
    }
    for &e in extra {
        v.push(to_fixed_num(e, 5));
    }
    set_sorted(v)
}

// ------------------------------------------------------------------------------------------------ contours

/// A polyline of `contours`: points [z, phi], closed or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub pts: Vec<[f64; 2]>,
    pub closed: bool,
}

/// An edge point's key: the JS's `a${i},${j}` (an edge along z) / `b${i},${j}` (along phi).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct EdgeKey(bool, usize, usize);

/// `contours(f, z0, z1, p0, p1, nz, np)`: marching squares on a signed distance f(z, phi) (sampled into a
/// Float32Array, as the JS) -> polylines. The JS walks its adjacency `Map` in insertion order and takes the first
/// unused neighbour: kept (a Vec of keys in insertion order beside the lookup).
pub fn contours(f: &dyn Fn(f64, f64) -> f64, z0: f64, z1: f64, p0: f64, p1: f64, nz: usize, np: usize) -> Vec<Line> {
    let w = np + 1;
    let zf = |i: usize| z0 + (z1 - z0) * i as f64 / nz as f64;
    let pf = |j: usize| p0 + (p1 - p0) * j as f64 / np as f64;
    let mut v = vec![0f32; (nz + 1) * w];
    for i in 0..=nz {
        for j in 0..=np {
            v[i * w + j] = f(zf(i), pf(j)) as f32;
        }
    }
    let mut pt: HashMap<EdgeKey, [f64; 2]> = HashMap::new();
    let mut adj_ix: HashMap<EdgeKey, usize> = HashMap::new();
    let mut adj: Vec<(EdgeKey, Vec<EdgeKey>)> = Vec::new();
    let mut edge_pt = |key: EdgeKey, ia: usize, ja: usize, ib: usize, jb: usize| {
        pt.entry(key).or_insert_with(|| {
            let a = v[ia * w + ja] as f64;
            let b = v[ib * w + jb] as f64;
            let t = a / (a - b);
            [mix(zf(ia), zf(ib), t), mix(pf(ja), pf(jb), t)]
        });
        key
    };
    let mut link = |a: EdgeKey, b: EdgeKey| {
        for (x, y) in [(a, b), (b, a)] {
            let k = *adj_ix.entry(x).or_insert_with(|| {
                adj.push((x, Vec::new()));
                adj.len() - 1
            });
            adj[k].1.push(y);
        }
    };
    for i in 0..nz {
        for j in 0..np {
            let v00 = v[i * w + j];
            let v10 = v[(i + 1) * w + j];
            let v11 = v[(i + 1) * w + j + 1];
            let v01 = v[i * w + j + 1];
            let c = (if v00 < 0.0 { 1 } else { 0 })
                | (if v10 < 0.0 { 2 } else { 0 })
                | (if v11 < 0.0 { 4 } else { 0 })
                | (if v01 < 0.0 { 8 } else { 0 });
            if c == 0 || c == 15 {
                continue;
            }
            // the four edges: e0 (i,j)-(i+1,j), e1 (i+1,j)-(i+1,j+1), e2 (i,j+1)-(i+1,j+1), e3 (i,j)-(i,j+1)
            let segs: &[[u8; 2]] = match c {
                1 => &[[3, 0]],
                2 => &[[0, 1]],
                3 => &[[3, 1]],
                4 => &[[1, 2]],
                6 => &[[0, 2]],
                7 => &[[3, 2]],
                8 => &[[2, 3]],
                9 => &[[2, 0]],
                11 => &[[2, 1]],
                12 => &[[1, 3]],
                13 => &[[1, 0]],
                14 => &[[0, 3]],
                5 => &[[3, 0], [1, 2]],
                10 => &[[0, 1], [2, 3]],
                _ => unreachable!(),
            };
            for &[ea, eb] in segs {
                let mut e = |k: u8| match k {
                    0 => edge_pt(EdgeKey(true, i, j), i, j, i + 1, j),
                    1 => edge_pt(EdgeKey(false, i + 1, j), i + 1, j, i + 1, j + 1),
                    2 => edge_pt(EdgeKey(true, i, j + 1), i, j + 1, i + 1, j + 1),
                    _ => edge_pt(EdgeKey(false, i, j), i, j, i, j + 1),
                };
                let ka = e(ea);
                let kb = e(eb);
                link(ka, kb);
            }
        }
    }
    let mut used: std::collections::HashSet<EdgeKey> = std::collections::HashSet::new();
    let neighbours = |k: &EdgeKey| -> &[EdgeKey] { adj_ix.get(k).map(|&i| adj[i].1.as_slice()).unwrap_or(&[]) };
    let mut lines = Vec::new();
    for (start, _) in &adj {
        if used.contains(start) {
            continue;
        }
        let mut line: std::collections::VecDeque<EdgeKey> = std::collections::VecDeque::from([*start]);
        used.insert(*start);
        let mut cur = *start;
        while let Some(nx) = neighbours(&cur).iter().find(|k| !used.contains(k)).copied() {
            used.insert(nx);
            line.push_back(nx);
            cur = nx;
        }
        cur = *start;
        while let Some(nx) = neighbours(&cur).iter().find(|k| !used.contains(k)).copied() {
            used.insert(nx);
            line.push_front(nx);
            cur = nx;
        }
        let closed = line.len() > 2 && neighbours(&line[0]).contains(&line[line.len() - 1]);
        if line.len() > 3 {
            lines.push(Line { pts: line.iter().map(|k| pt[k]).collect(), closed });
        }
    }
    lines
}

// ------------------------------------------------------------------------------------------------ sweeps

/// `resample(pts3, closed, step)`: roughly even spacing, near duplicates dropped. (The JS's closing test
/// `out[last] !== pts3[last]` compares objects: only the first point is shared, every later one is a clone.)
pub fn resample(pts3: &[Vector3], closed: bool, step: f64) -> Vec<Vector3> {
    let mut out = vec![pts3[0]];
    let mut out_is_first = true; // out holds only pts3[0] itself (the same object)
    let mut acc = 0.0;
    let all: Vec<Vector3> = if closed {
        let mut a = pts3.to_vec();
        a.push(pts3[0]);
        a
    } else {
        pts3.to_vec()
    };
    for i in 1..all.len() {
        let a = all[i - 1];
        let b = all[i];
        let d = a.distance_to(b);
        acc += d;
        if acc >= step {
            out.push(b);
            out_is_first = false;
            acc = 0.0;
        }
    }
    if closed && out.len() > 2 && out[out.len() - 1].distance_to(out[0]) < step * 0.5 {
        out.pop();
        out_is_first = out.len() == 1;
    }
    if !closed && !(out_is_first && out.len() == 1 && pts3.len() == 1) {
        out.push(pts3[pts3.len() - 1]);
    }
    out
}

/// `sweep(path, norms, profile, closed)`: a 2D profile [[across, out]...] swept along a path with per-point normals
/// -> indexed geometry with computed vertex normals.
pub fn sweep(path: &[Vector3], norms: &[Vector3], profile: &[[f64; 2]], closed: bool) -> BufferGeometry {
    let n = path.len();
    let mm = profile.len();
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for i in 0..n {
        let a = path[if closed { (i + n - 1) % n } else { i.saturating_sub(1) }];
        let b = path[if closed { (i + 1) % n } else { (i + 1).min(n - 1) }];
        let t = b.sub(a).normalize();
        let nv = norms[i];
        let nv = nv.add_scaled_vector(t, -nv.dot(t)).normalize();
        let bv = Vector3::cross_vectors(t, nv);
        for &[u, w] in profile {
            pos.push(path[i].x + bv.x * u + nv.x * w);
            pos.push(path[i].y + bv.y * u + nv.y * w);
            pos.push(path[i].z + bv.z * u + nv.z * w);
        }
    }
    let rows = if closed { n } else { n - 1 };
    for i in 0..rows {
        for k in 0..mm {
            let k2 = (k + 1) % mm;
            let i2 = (i + 1) % n;
            let a = (i * mm + k) as u32;
            let b = (i * mm + k2) as u32;
            let c = (i2 * mm + k2) as u32;
            let d = (i2 * mm + k) as u32;
            idx.extend_from_slice(&[a, d, b, b, d, c]);
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    g.set_index(idx);
    g.compute_vertex_normals();
    g
}

/// `stripProfile(w, h, below = 0.01, seg = 6)`: a rounded strip lying on a surface (frames, seals, rails).
pub fn strip_profile(w: f64, h: f64, below: f64, seg: usize) -> Vec<[f64; 2]> {
    let mut p = vec![[-w / 2.0, -below]];
    for k in 0..=seg {
        let a = PI * k as f64 / seg as f64;
        p.push([-m::cos(a) * w / 2.0, m::sin(a) * h]);
    }
    p.push([w / 2.0, -below]);
    p
}

/// `surfStrip(S, line, profile, step = 0.03, off = 0)`: a frame on a surface curve.
pub fn surf_strip(s: &BodySurface, line: &Line, profile: &[[f64; 2]], step: f64, off: f64) -> BufferGeometry {
    let mut pts = Vec::with_capacity(line.pts.len());
    let mut nrm = Vec::with_capacity(line.pts.len());
    for &[z, ph] in &line.pts {
        let p = s.at(z, ph);
        let n = s.normal(z, ph);
        pts.push(Vector3::new(p.x + n.x * off, p.y + n.y * off, p.z + n.z * off));
        nrm.push(n);
    }
    let rs = resample(&pts, line.closed, step);
    let rn: Vec<Vector3> = rs
        .iter()
        .map(|p| {
            let (mut best, mut bd) = (0usize, 1e9);
            for (i, q) in pts.iter().enumerate() {
                let d = q.distance_to_squared(*p);
                if d < bd {
                    bd = d;
                    best = i;
                }
            }
            nrm[best]
        })
        .collect();
    sweep(&rs, &rn, profile, line.closed)
}

// ------------------------------------------------------------------------------------------------ airfoils

/// `naca(x, t)`: NACA 00xx half thickness at chord fraction x (closed trailing edge).
pub fn naca(x: f64, t: f64) -> f64 {
    5.0 * t
        * (0.2969 * m::max(0.0, x).sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * m::pow(x, 3.0)
            - 0.1036 * m::pow(x, 4.0))
}

/// An axis name: 'x' | 'y' | 'z'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    fn ix(self) -> usize {
        match self {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        }
    }
}

/// An airfoil loft station `{ s, le, chord, t, twist, off, pivot }` (`le`, `twist`, `off`, `pivot` optional: 0).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Station {
    pub s: f64,
    pub le: f64,
    pub chord: f64,
    pub t: f64,
    pub twist: f64,
    pub off: f64,
    pub pivot: f64,
}

/// `airfoilLoft`'s options (the JS defaults by [`Default`]: span x, chord z, thick y, n 24, no camber, capB only).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirfoilOpts {
    pub span: Axis,
    pub chord: Axis,
    pub thick: Axis,
    pub n: usize,
    pub camber: f64,
    pub cap_a: bool,
    pub cap_b: bool,
    pub flip: bool,
}

impl Default for AirfoilOpts {
    fn default() -> Self {
        AirfoilOpts {
            span: Axis::X,
            chord: Axis::Z,
            thick: Axis::Y,
            n: 24,
            camber: 0.0,
            cap_a: false,
            cap_b: true,
            flip: false,
        }
    }
}

/// `airfoilLoft(stations, opts)`: a NACA section lofted along a span axis, ends capped with a slightly pushed-out fan.
pub fn airfoil_loft(st: &[Station], o: &AirfoilOpts) -> BufferGeometry {
    let n = o.n;
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let ring: Vec<(f64, f64)> = (0..n)
        .map(|k| {
            let th = TAU * k as f64 / n as f64;
            (0.5 * (1.0 + m::cos(th)), if m::sin(th) >= 0.0 { 1.0 } else { -1.0 })
        })
        .collect();
    let put = |pos: &mut Vec<f64>, s: f64, c: f64, t: f64| {
        let mut v = [0.0; 3];
        v[o.span.ix()] = s;
        v[o.chord.ix()] = c;
        v[o.thick.ix()] = t;
        pos.extend_from_slice(&v);
    };
    for s in st {
        let cs = m::cos(s.twist);
        let sn = m::sin(s.twist);
        for &(x, sg) in &ring {
            let cx = x * s.chord;
            let ty = sg * naca(x, s.t) * s.chord + o.camber * s.chord * 4.0 * x * (1.0 - x) + s.off;
            let cq = cx - s.pivot * s.chord;
            let c2 = cq * cs + ty * sn;
            let t2 = -cq * sn + ty * cs;
            put(&mut pos, s.s, s.le + s.pivot * s.chord + c2, t2);
        }
    }
    let rows = st.len();
    for i in 0..rows.saturating_sub(1) {
        for k in 0..n {
            let k2 = (k + 1) % n;
            let a = (i * n + k) as u32;
            let b = (i * n + k2) as u32;
            let c = ((i + 1) * n + k2) as u32;
            let d = ((i + 1) * n + k) as u32;
            if o.flip {
                idx.extend_from_slice(&[a, b, d, b, c, d]);
            } else {
                idx.extend_from_slice(&[a, d, b, b, d, c]);
            }
        }
    }
    let cap = |pos: &mut Vec<f64>, idx: &mut Vec<u32>, i: usize, outward: f64| {
        let (mut cx, mut cy, mut cz) = (0.0, 0.0, 0.0);
        for k in 0..n {
            cx += pos[(i * n + k) * 3];
            cy += pos[(i * n + k) * 3 + 1];
            cz += pos[(i * n + k) * 3 + 2];
        }
        let c = (pos.len() / 3) as u32;
        let nf = n as f64;
        let mut v = [cx / nf, cy / nf, cz / nf];
        v[o.span.ix()] += outward * st[i].t * st[i].chord * 0.6;
        pos.extend_from_slice(&v);
        for k in 0..n {
            let a = (i * n + k) as u32;
            let b = (i * n + (k + 1) % n) as u32;
            if (outward > 0.0) != o.flip {
                idx.extend_from_slice(&[a, b, c]);
            } else {
                idx.extend_from_slice(&[b, a, c]);
            }
        }
    };
    if o.cap_a {
        cap(&mut pos, &mut idx, 0, -1.0);
    }
    if o.cap_b {
        cap(&mut pos, &mut idx, rows - 1, 1.0);
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    g.set_index(idx);
    g.compute_vertex_normals();
    g
}

// ------------------------------------------------------------------------------------------------ solids

/// `rbox(w, h, d, r = 0.01, seg = 2)`: a box with rounded edges and smooth normals (an extruded rectangle with a round
/// bevel, welded).
pub fn rbox(w: f64, h: f64, d: f64, r: f64, seg: usize) -> BufferGeometry {
    let r = m::min(m::min(m::min(r, w / 2.0 - 1e-4), h / 2.0 - 1e-4), d / 2.0 - 1e-4);
    let sw = w / 2.0 - r;
    let sh = h / 2.0 - r;
    let mut s = Shape::new();
    s.move_to(-sw, -sh);
    s.line_to(sw, -sh);
    s.line_to(sw, sh);
    s.line_to(-sw, sh);
    s.line_to(-sw, -sh);
    let mut g = extrude_geometry(
        &[&s],
        &ExtrudeOptions {
            depth: m::max(1e-4, d - 2.0 * r),
            bevel_enabled: true,
            bevel_thickness: r,
            bevel_size: Some(r),
            bevel_segments: seg,
            curve_segments: 2,
            ..ExtrudeOptions::default()
        },
    );
    g.translate(0.0, 0.0, -(d - 2.0 * r) / 2.0);
    smooth_geo(&g, 1e-4)
}

/// `rbox(w, h, d)` with the defaults (r 0.01, seg 2).
pub fn rbox4(w: f64, h: f64, d: f64, r: f64) -> BufferGeometry {
    rbox(w, h, d, r, 2)
}

/// `smoothGeo(g, eps = 1e-4)`: weld coincident vertices (keys `Math.round(v / eps)`) and recompute smooth normals,
/// dropping UVs.
pub fn smooth_geo(g: &BufferGeometry, eps: f64) -> BufferGeometry {
    let ni;
    let g = if g.index.is_some() {
        ni = g.to_non_indexed();
        &ni
    } else {
        g
    };
    let p = g.attribute("position").expect("position");
    let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for i in 0..p.count() {
        let (x, y, z) = (p.get_x(i), p.get_y(i), p.get_z(i));
        // `${Math.round(x / eps)}`: integers, -0 printed as 0
        let key = (m::round(x / eps) as i64, m::round(y / eps) as i64, m::round(z / eps) as i64);
        let k = *map.entry(key).or_insert_with(|| {
            let k = (pos.len() / 3) as u32;
            pos.extend_from_slice(&[x, y, z]);
            k
        });
        idx.push(k);
    }
    let mut out = BufferGeometry::new();
    out.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    out.set_index(idx);
    out.compute_vertex_normals();
    out
}

/// `lathe(prof, seg = 16)`: a lathe of [r, y] around +y (r clamped at 0).
pub fn lathe(prof: &[[f64; 2]], seg: usize) -> BufferGeometry {
    let pts: Vec<Vector2> = prof.iter().map(|&[r, y]| Vector2::new(m::max(0.0, r), y)).collect();
    lathe_geometry(&pts, seg as f64, 0.0, TAU)
}

/// `V3(x, y, z)`.
#[inline]
pub fn v3(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3::new(x, y, z)
}

/// `alignY(geo, a, b)`: a +y geometry placed from a towards b.
pub fn align_y(geo: &mut BufferGeometry, a: Vector3, b: Vector3) {
    let d = b.sub(a);
    let q = Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), d.normalize());
    geo.apply_matrix4(&Matrix4::compose(a, q, Vector3::new(1.0, 1.0, 1.0)));
}

/// `rod(a, b, r, seg = 10, r2 = r)`: a cylinder from a (radius r) to b (radius r2).
pub fn rod2(a: Vector3, b: Vector3, r: f64, seg: usize, r2: f64) -> BufferGeometry {
    let l = a.distance_to(b);
    let mut g = cylinder_geometry_with(CylinderParams {
        radius_top: r2,
        radius_bottom: r,
        height: l,
        radial_segments: seg as f64,
        height_segments: 1.0,
        ..CylinderParams::default()
    });
    g.translate(0.0, l / 2.0, 0.0);
    align_y(&mut g, a, b);
    g
}

/// `rod(a, b, r, seg)` with the same radius at both ends.
pub fn rod(a: [f64; 3], b: [f64; 3], r: f64, seg: usize) -> BufferGeometry {
    rod2(Vector3::new(a[0], a[1], a[2]), Vector3::new(b[0], b[1], b[2]), r, seg, r)
}

/// `rod(a, b, r, seg)` from vectors.
pub fn rod_v(a: Vector3, b: Vector3, r: f64, seg: usize) -> BufferGeometry {
    rod2(a, b, r, seg, r)
}

/// `tube(pts, r, seg = 32, rad = 10, closed = false)`: a TubeGeometry along a centripetal Catmull-Rom curve.
pub fn tube(pts: &[[f64; 3]], r: f64, seg: usize, rad: usize) -> BufferGeometry {
    tube_v(&pts.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect::<Vec<_>>(), r, seg, rad, false)
}

/// `tube(pts, r, seg, rad, closed)` from vectors.
pub fn tube_v(pts: &[Vector3], r: f64, seg: usize, rad: usize, closed: bool) -> BufferGeometry {
    let c = CatmullRomCurve3::new(pts.to_vec(), closed, CurveType::Centripetal, 0.5);
    tube_geometry(&c, seg, r, rad, closed)
}

/// `merge(geos)`: position, normal (computed first where missing: the JS does that to the input) and, when every
/// geometry has one, uv, into one geometry with a Uint32 index.
pub fn merge(mut geos: Vec<BufferGeometry>) -> BufferGeometry {
    let has_uv = geos.iter().all(|g| g.has_attribute("uv"));
    let (mut nv, mut ni) = (0usize, 0usize);
    for g in &geos {
        let c = g.attribute("position").unwrap().count();
        nv += c;
        ni += g.index.as_ref().map_or(c, |ix| ix.count());
    }
    let mut pos = vec![0f32; nv * 3];
    let mut nor = vec![0f32; nv * 3];
    let mut uv = if has_uv { Some(vec![0f32; nv * 2]) } else { None };
    let mut idx = vec![0u32; ni];
    let (mut ov, mut oi) = (0usize, 0usize);
    for g in geos.iter_mut() {
        if !g.has_attribute("normal") {
            g.compute_vertex_normals();
        }
        let p = g.attribute("position").unwrap();
        let n = g.attribute("normal").unwrap();
        let c = p.count();
        for i in 0..c {
            pos[(ov + i) * 3] = p.get_x(i) as f32;
            pos[(ov + i) * 3 + 1] = p.get_y(i) as f32;
            pos[(ov + i) * 3 + 2] = p.get_z(i) as f32;
            nor[(ov + i) * 3] = n.get_x(i) as f32;
            nor[(ov + i) * 3 + 1] = n.get_y(i) as f32;
            nor[(ov + i) * 3 + 2] = n.get_z(i) as f32;
        }
        if let Some(uvs) = uv.as_mut() {
            let u = g.attribute("uv").unwrap();
            for i in 0..c {
                uvs[(ov + i) * 2] = u.get_x(i) as f32;
                uvs[(ov + i) * 2 + 1] = u.get_y(i) as f32;
            }
        }
        if let Some(ix) = &g.index {
            for i in 0..ix.count() {
                // getX(i) + ov, stored into a Uint32Array
                idx[oi] = m::to_uint32(ix.get_x(i) + ov as f64);
                oi += 1;
            }
        } else {
            for i in 0..c {
                idx[oi] = (ov + i) as u32;
                oi += 1;
            }
        }
        ov += c;
    }
    let mut out = BufferGeometry::new();
    out.set_attribute("position", BufferAttribute::from_f32(pos, 3));
    out.set_attribute("normal", BufferAttribute::from_f32(nor, 3));
    if let Some(uvs) = uv {
        out.set_attribute("uv", BufferAttribute::from_f32(uvs, 2));
    }
    out.set_index_attribute(Some(BufferAttribute::new(Array::U32(idx), 1, false)));
    out
}

/// `mirrorX(g)`: a copy mirrored across x = 0, winding fixed (indexed geometries), normals recomputed.
pub fn mirror_x(g: &BufferGeometry) -> BufferGeometry {
    let mut mg = g.clone();
    mg.scale(-1.0, 1.0, 1.0);
    if let Some(ix) = mg.index.as_mut() {
        let a = &mut ix.array;
        let mut i = 0;
        while i < a.len() {
            let t = a.get(i + 1);
            a.set(i + 1, a.get(i + 2));
            a.set(i + 2, t);
            i += 3;
        }
    }
    mg.compute_vertex_normals();
    mg
}

/// `triCount(g)`.
pub fn tri_count(g: &BufferGeometry) -> f64 {
    (match &g.index {
        Some(ix) => ix.count(),
        None => g.attribute("position").map_or(0, |p| p.count()),
    }) as f64
        / 3.0
}

// ------------------------------------------------------------------------------------------------ noise and glyphs

const NG: usize = 256;

/// `LAT`: the value-noise lattice, a Float32Array of 256 x 256 LCG values built at module load (seed 1969).
fn lat() -> &'static [f32] {
    static LAT: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    LAT.get_or_init(|| {
        let mut a = vec![0f32; NG * NG];
        let mut s: u64 = 1969;
        for v in a.iter_mut() {
            // (s * 1664525 + 1013904223) >>> 0: the product stays under 2^53, exact as a double
            s = (s * 1664525 + 1013904223) & 0xffff_ffff;
            *v = (s as f64 / 4294967296.0) as f32;
        }
        a
    })
}

/// `vnoise(x, y)`: bilinear value noise with a smoothstep fade on the 256-periodic lattice.
pub fn vnoise(x: f64, y: f64) -> f64 {
    let xi = x.floor();
    let yi = y.floor();
    let fx = x - xi;
    let fy = y - yi;
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let i0 = (m::to_int32(xi) & 255) as usize;
    let j0 = (m::to_int32(yi) & 255) as usize;
    let i1 = (i0 + 1) & 255;
    let j1 = (j0 + 1) & 255;
    let l = lat();
    let a = l[j0 * NG + i0] as f64;
    let b = l[j0 * NG + i1] as f64;
    let c = l[j1 * NG + i0] as f64;
    let d = l[j1 * NG + i1] as f64;
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

/// `fbm(x, y)`: three octaves of [`vnoise`].
pub fn fbm(x: f64, y: f64) -> f64 {
    vnoise(x, y) * 0.5 + vnoise(x * 2.03 + 5.1, y * 2.03 + 1.7) * 0.3 + vnoise(x * 4.1 + 9.2, y * 4.1 + 3.3) * 0.2
}

/// `hash2(a, b)`: an integer hash of two numbers (each through `| 0`) to [0, 1).
pub fn hash2(a: f64, b: f64) -> f64 {
    let ha = (m::to_int32(a) ^ 0x9e3779b9u32 as i32) as u32;
    // (b | 0) + 0x7f4a7c15 is a double sum; Math.imul takes it through ToInt32
    let hb = m::to_uint32(m::to_int32(b) as f64 + 2135587861.0);
    let mut h = ha.wrapping_mul(0x85ebca6b) ^ hb.wrapping_mul(0xc2b2ae35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b3c6d);
    h ^= h >> 12;
    h as f64 / 4294967296.0
}

/// `glyphs(lines, { font, W, H, align })`: text drawn white on a W x H 2D canvas, sampled as coverage (u, v in 0..1,
/// v = 0 at the top) by bilinear interpolation of the canvas alpha.
///
/// Drawing the text is the canvas's (the browser's font rasteriser), not pixel arithmetic: a `Glyphs` is built from
/// that alpha plane when one is supplied ([`Glyphs::from_alpha`]). Without one it samples nothing, as the JS does when
/// there is no `document` (under Node: no lettering on the skin).
#[derive(Clone, Debug)]
pub struct Glyphs {
    pub w: usize,
    pub h: usize,
    /// The canvas's alpha channel, W x H, row 0 at the top (`getImageData(...).data[k * 4 + 3]`).
    alpha: Option<std::sync::Arc<[u8]>>,
}

impl Glyphs {
    /// No canvas (`typeof document === 'undefined'`): `() => 0`.
    pub fn none(w: usize, h: usize) -> Glyphs {
        Glyphs { w, h, alpha: None }
    }

    /// The canvas's alpha plane (W x H bytes, row 0 at the top).
    pub fn from_alpha(w: usize, h: usize, alpha: Vec<u8>) -> Glyphs {
        assert_eq!(alpha.len(), w * h, "glyph plane {w} x {h}");
        Glyphs { w, h, alpha: Some(alpha.into()) }
    }

    pub fn has_canvas(&self) -> bool {
        self.alpha.is_some()
    }

    /// The sampler: coverage at (u, v).
    pub fn sample(&self, u: f64, v: f64) -> f64 {
        let Some(d) = self.alpha.as_deref() else { return 0.0 };
        if u < 0.0 || u > 1.0 || v < 0.0 || v > 1.0 {
            return 0.0;
        }
        let (wf, hf) = (self.w as f64, self.h as f64);
        let fx = u * (wf - 1.0);
        let fy = v * (hf - 1.0);
        let i = fx.floor();
        let j = fy.floor();
        let tx = fx - i;
        let ty = fy - j;
        let a = |k: f64| d[k as usize] as f64 / 255.0;
        let i1 = m::min(wf - 1.0, i + 1.0);
        let j1 = m::min(hf - 1.0, j + 1.0);
        mix(mix(a(j * wf + i), a(j * wf + i1), tx), mix(a(j1 * wf + i), a(j1 * wf + i1), tx), ty)
    }
}

// ------------------------------------------------------------------------------------------------ texture baking

/// What `bake`'s per-texel function fills: colour 0..255 sRGB, alpha 0..1, bump 0..1 (0.5 flat), roughness 0..1
/// (a multiplier).
#[derive(Clone, Copy, Debug, Default)]
pub struct Texel {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
    pub bump: f64,
    pub rough: f64,
}

/// What `bake` returns before it wraps the arrays in DataTextures: the colour map (RGBA: sRGB colour + alpha) and the
/// aux map (R bump height, G roughness multiplier, B 0, A 255), row-major, row j at v = (j + 0.5) / H.
#[derive(Clone, Debug)]
pub struct Bake {
    pub width: u32,
    pub height: u32,
    pub map: Vec<u8>,
    pub aux: Vec<u8>,
    pub aniso: u32,
}

/// A value stored into a Uint8Array after `clamp(v, 0, 255)`: ToUint8 truncates (NaN stores 0).
#[inline]
fn u8_of(v: f64) -> u8 {
    clamp(v, 0.0, 255.0) as u8
}

/// `bake(W, H, fn, column, { aniso = 8 })`: column by column (`column(u)` first, its result handed to every texel of
/// the column, as the JS caches per-z work in the closure it shares with `fn`), then `fn(u, v, o)` per texel.
pub fn bake<C>(
    w: usize,
    h: usize,
    mut column: impl FnMut(f64) -> C,
    mut f: impl FnMut(&C, f64, f64, &mut Texel),
    aniso: u32,
) -> Bake {
    let mut col = vec![0u8; w * h * 4];
    let mut aux = vec![0u8; w * h * 4];
    let mut o = Texel { r: 0.0, g: 0.0, b: 0.0, a: 1.0, bump: 0.5, rough: 1.0 };
    for i in 0..w {
        let u = (i as f64 + 0.5) / w as f64;
        let c = column(u);
        for j in 0..h {
            o.r = 0.0;
            o.g = 0.0;
            o.b = 0.0;
            o.a = 1.0;
            o.bump = 0.5;
            o.rough = 1.0;
            f(&c, u, (j as f64 + 0.5) / h as f64, &mut o);
            let k = (j * w + i) * 4;
            col[k] = u8_of(o.r);
            col[k + 1] = u8_of(o.g);
            col[k + 2] = u8_of(o.b);
            col[k + 3] = u8_of(o.a * 255.0);
            aux[k] = u8_of(o.bump * 255.0);
            aux[k + 1] = u8_of(o.rough * 255.0);
            aux[k + 2] = 0;
            aux[k + 3] = 255;
        }
    }
    Bake { width: w as u32, height: h as u32, map: col, aux, aniso }
}

impl Bake {
    /// `mk(data, srgb)` for both arrays: DataTextures named `<base>.map` (sRGB) and `<base>.aux` (data), wrapping in
    /// u (RepeatWrapping), clamped in v, linear / trilinear with mipmaps, the bake's anisotropy, no flip.
    pub fn textures(self, base: &str) -> [Texture; 2] {
        let (w, h, aniso) = (self.width, self.height, self.aniso);
        let mk = |suffix: &str, data: Vec<u8>, srgb: bool| {
            let mut t = Texture::data_texture(&format!("{base}.{suffix}"), w, h, data);
            t.srgb = srgb;
            t.wrap_s = Wrap::Repeat;
            t.wrap_t = Wrap::ClampToEdge;
            t.mag_filter = Filter::Linear;
            t.min_filter = Filter::LinearMipmapLinear;
            t.generate_mipmaps = true;
            t.anisotropy = aniso;
            t
        };
        [mk("map", self.map, true), mk("aux", self.aux, false)]
    }
}

// ------------------------------------------------------------------------------------------------ signed distances

/// `sdBox(px, py, hx, hy, r = 0)`: a rounded box (negative inside).
pub fn sd_box(px: f64, py: f64, hx: f64, hy: f64, r: f64) -> f64 {
    let qx = px.abs() - hx + r;
    let qy = py.abs() - hy + r;
    m::hypot2(m::max(qx, 0.0), m::max(qy, 0.0)) + m::min(m::max(qx, qy), 0.0) - r
}

/// `sdPoly(px, py, pts, r = 0)`: a polygon (negative inside).
pub fn sd_poly(px: f64, py: f64, pts: &[[f64; 2]], r: f64) -> f64 {
    let mut d = f64::INFINITY;
    let mut s = 1.0;
    let n = pts.len();
    let mut j = n - 1;
    for i in 0..n {
        let [ax, ay] = pts[j];
        let [bx, by] = pts[i];
        let (ex, ey) = (bx - ax, by - ay);
        let (wx, wy) = (px - ax, py - ay);
        let t = clamp((wx * ex + wy * ey) / (ex * ex + ey * ey), 0.0, 1.0);
        let dx = wx - ex * t;
        let dy = wy - ey * t;
        d = m::min(d, dx * dx + dy * dy);
        let c1 = py >= ay;
        let c2 = py < by;
        let c3 = ex * wy > ey * wx;
        if (c1 && c2 && c3) || (!c1 && !c2 && !c3) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt() - r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_and_stations() {
        assert_eq!(steps(0.0, 1.0, 4, &[0.3, 1.0]), vec![0.0, 0.25, 0.3, 0.5, 0.75, 1.0]);
        assert_eq!(stations(&[[0.0, 1.0, 0.5]], &[2.0]), vec![0.0, 0.5, 1.0, 2.0]);
    }

    #[test]
    fn distances() {
        assert!((sd_box(2.0, 0.0, 1.0, 1.0, 0.0) - 1.0).abs() < 1e-15);
        let sq = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        assert!(sd_poly(0.5, 0.5, &sq, 0.0) < 0.0);
        assert!((sd_poly(2.0, 0.5, &sq, 0.0) - 1.0).abs() < 1e-15);
    }
}
