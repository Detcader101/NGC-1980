//! `game/js/units/air/loftkit.js`: lofted bodies from traced three-views (no three.js in the JS either): profile
//! samplers with a running median, piecewise-linear parameters, station lists, Fritsch-Carlson monotone tracks,
//! superellipse cross-sections, the analytic body surface (points, central-difference normals, bisection helpers) and
//! the grid arrays (positions, normals, UVs by arc length or otherwise, an index with openings cut out).
//! Used by the Hornet, Tomcat, SR-71, C-130, CH-46 and the armour lofts.

use crate::jsfmt::to_fixed_num;
use ngc_core::jsmath as m;
use std::cell::RefCell;

pub const TAU: f64 = std::f64::consts::PI * 2.0;

/// `clamp(v, a, b)`: `Math.min(b, Math.max(a, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}

// ------------------------------------------------------------------------------------------------ samplers

/// What `sampler` returns: a function of z (`None` where the JS returns `null`: no samples at all, or the override's).
pub struct Sampler {
    zs: Vec<f64>,
    sm: Vec<f64>,
    over: Option<Box<dyn Fn(f64) -> Option<f64>>>,
}

impl Sampler {
    /// The sampled value at `z`.
    pub fn at(&self, z: f64) -> Option<f64> {
        if let Some(o) = &self.over
            && let Some(v) = o(z)
        {
            return Some(v);
        }
        let zs = &self.zs;
        if zs.is_empty() {
            return None;
        }
        let sm = &self.sm;
        if z <= zs[0] {
            return Some(sm[0]);
        }
        if z >= zs[zs.len() - 1] {
            return Some(sm[sm.len() - 1]);
        }
        let (mut a, mut b) = (0usize, zs.len() - 1);
        while b - a > 1 {
            let mm = (a + b) >> 1;
            if zs[mm] <= z {
                a = mm;
            } else {
                b = mm;
            }
        }
        let d = zs[b] - zs[a];
        let t = (z - zs[a]) / if d == 0.0 || d.is_nan() { 1.0 } else { d };
        Some(sm[a] + (sm[b] - sm[a]) * t)
    }
}

/// `sampler(cols, key, { median = 0.1, override })`: `cols` are (z, value) with `None` for a null / missing value.
/// A sampler with no samples answers `None` everywhere (the JS returns `() => null` and ignores the override).
pub fn sampler(cols: &[(f64, Option<f64>)], median: f64, over: Option<Box<dyn Fn(f64) -> Option<f64>>>) -> Sampler {
    let mut zs = Vec::new();
    let mut vs = Vec::new();
    for &(z, v) in cols {
        if let Some(v) = v {
            zs.push(z);
            vs.push(v);
        }
    }
    if zs.is_empty() {
        return Sampler { zs, sm: Vec::new(), over: None };
    }
    let mut sm = vs.clone();
    if median > 0.0 {
        let (mut j0, mut j1) = (0usize, 0usize);
        for i in 0..zs.len() {
            while zs[j0] < zs[i] - median / 2.0 {
                j0 += 1;
            }
            while j1 + 1 < zs.len() && zs[j1 + 1] <= zs[i] + median / 2.0 {
                j1 += 1;
            }
            let mut w = vs[j0..j1 + 1].to_vec();
            // (a, b) => a - b: consistent, V8's sort is stable
            w.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            sm[i] = w[w.len() >> 1];
        }
    }
    Sampler { zs, sm, over }
}

/// A front view's row `{ y, left, right }`.
#[derive(Clone, Copy, Debug)]
pub struct FrontRow {
    pub y: f64,
    pub left: Option<f64>,
    pub right: Option<f64>,
}

/// `frontSampler(rows, opts)`: half-width w(y), the mean of both sides, median-smoothed.
pub fn front_sampler(rows: &[FrontRow], median: f64, over: Option<Box<dyn Fn(f64) -> Option<f64>>>) -> Sampler {
    let mut cols: Vec<(f64, Option<f64>)> = rows
        .iter()
        .map(|r| {
            (
                r.y,
                match (r.left, r.right) {
                    (Some(l), Some(rr)) => Some((l + rr) / 2.0),
                    _ => None,
                },
            )
        })
        .collect();
    cols.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    sampler(&cols, median, over)
}

/// `pl(pts)(z)`: piecewise-linear through [[z, v]...].
pub fn pl(pts: &[[f64; 2]], z: f64) -> f64 {
    if z <= pts[0][0] {
        return pts[0][1];
    }
    for i in 1..pts.len() {
        if z <= pts[i][0] {
            let [z0, v0] = pts[i - 1];
            let [z1, v1] = pts[i];
            return v0 + (v1 - v0) * (z - z0) / (z1 - z0);
        }
    }
    pts[pts.len() - 1][1]
}

/// `smooth01(a, b, z)`.
pub fn smooth01(a: f64, b: f64, z: f64) -> f64 {
    let t = clamp((z - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ------------------------------------------------------------------------------------------------ stations

/// `stationList(ranges, extra)`: stops at `toFixed(5)` precision, deduplicated (first kept), ascending.
pub fn station_list(ranges: &[[f64; 3]], extra: &[f64]) -> Vec<f64> {
    let mut s: Vec<f64> = Vec::new();
    let mut add = |v: f64| {
        // Set semantics (SameValueZero: 0 and -0 are one value, the first inserted is kept)
        if !s.contains(&v) {
            s.push(v);
        }
    };
    for &[a, b, st] in ranges {
        let n = m::max(1.0, m::round((b - a) / st));
        let mut i = 0.0;
        while i <= n {
            add(to_fixed_num(a + (b - a) * i / n, 5));
            i += 1.0;
        }
    }
    for &e in extra {
        add(to_fixed_num(e, 5));
    }
    // (p, q) => p - q: consistent, stable
    s.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    s
}

/// One station's parameters (`at(z)`'s result): `lean` and `crown` default to 0.
#[derive(Clone, Copy, Debug, Default)]
pub struct StationParams {
    pub t: f64,
    pub b: f64,
    pub w: f64,
    pub ym: f64,
    pub n_t: f64,
    pub n_b: f64,
    pub lean: f64,
    pub crown: f64,
}

/// `stationKeys(zs, at)`: rows [z, T, B, W, ym, nT, nB, lean, crown].
pub fn station_keys(zs: &[f64], at: impl Fn(f64) -> StationParams) -> Vec<Vec<f64>> {
    zs.iter()
        .map(|&z| {
            let p = at(z);
            let or0 = |v: f64| if v == 0.0 || v.is_nan() { 0.0 } else { v }; // `p.lean || 0`
            vec![z, p.t, p.b, p.w, p.ym, p.n_t, p.n_b, or0(p.lean), or0(p.crown)]
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------ tracks

/// `track(keys)`: every column through a Fritsch-Carlson monotone cubic.
pub struct Track {
    keys: Vec<Vec<f64>>,
    zs: Vec<f64>,
    tang: Vec<Vec<f64>>,
}

/// `track(keys)`.
pub fn track(keys: &[Vec<f64>]) -> Track {
    let n = keys.len();
    let mc = keys[0].len() - 1;
    let zs: Vec<f64> = keys.iter().map(|k| k[0]).collect();
    let mut tang = Vec::with_capacity(mc);
    for c in 1..=mc {
        let y: Vec<f64> = keys.iter().map(|k| k[c]).collect();
        let mut d = Vec::with_capacity(n);
        let mut t = vec![0.0; n];
        for i in 0..n - 1 {
            d.push((y[i + 1] - y[i]) / (zs[i + 1] - zs[i]));
        }
        t[0] = d[0];
        t[n - 1] = d[n - 2];
        for i in 1..n - 1 {
            t[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 };
        }
        for i in 0..n - 1 {
            if d[i] == 0.0 {
                t[i] = 0.0;
                t[i + 1] = 0.0;
                continue;
            }
            let a = t[i] / d[i];
            let b = t[i + 1] / d[i];
            let s = a * a + b * b;
            if s > 9.0 {
                let k = 3.0 / s.sqrt();
                t[i] = k * a * d[i];
                t[i + 1] = k * b * d[i];
            }
        }
        tang.push(t);
    }
    Track { keys: keys.to_vec(), zs, tang }
}

impl Track {
    /// The interpolated columns at `z` (`f(z, out)` writes `out[0..m]`).
    pub fn eval_into(&self, z: f64, out: &mut [f64]) {
        let n = self.keys.len();
        let zs = &self.zs;
        let mut i = 0;
        if z >= zs[n - 1] {
            i = n - 2;
        } else {
            while i < n - 2 && zs[i + 1] < z {
                i += 1;
            }
        }
        let h = zs[i + 1] - zs[i];
        let s = clamp((z - zs[i]) / h, 0.0, 1.0);
        let s2 = s * s;
        let s3 = s2 * s;
        let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
        let h10 = s3 - 2.0 * s2 + s;
        let h01 = -2.0 * s3 + 3.0 * s2;
        let h11 = s3 - s2;
        for c in 0..self.tang.len() {
            out[c] = h00 * self.keys[i][c + 1]
                + h10 * h * self.tang[c][i]
                + h01 * self.keys[i + 1][c + 1]
                + h11 * h * self.tang[c][i + 1];
        }
    }

    /// The interpolated columns at `z`.
    pub fn eval(&self, z: f64) -> Vec<f64> {
        let mut out = vec![0.0; self.tang.len()];
        self.eval_into(z, &mut out);
        out
    }
}

// ------------------------------------------------------------------------------------------------ cross-section

/// `secPt(T, B, W, ym, nT, nB, phi, o, lean, crown)`: superellipse halves joined at ym; (x, y).
pub fn sec_pt(t: f64, b: f64, w: f64, ym: f64, n_t: f64, n_b: f64, phi: f64, lean: f64, crown: f64) -> (f64, f64) {
    let s = m::sin(phi);
    let c = m::cos(phi);
    let up = c >= 0.0;
    let e = 2.0 / if up { n_t } else { n_b };
    let mut x = w * m::sign(s) * m::pow(s.abs(), e);
    let mut y = if up { ym + (t - ym) * m::pow(c, e) } else { ym - (ym - b) * m::pow(-c, e) };
    let truthy = |v: f64| v != 0.0 && !v.is_nan();
    if truthy(lean) && up && t > ym {
        x *= 1.0 - lean * (y - ym) / (t - ym);
    }
    if truthy(crown) && up && w > 0.0 {
        let q = m::min(1.0, (x / w).abs() / 0.6);
        y -= crown * q * q * c * c;
    }
    (x, y)
}

// ------------------------------------------------------------------------------------------------ the surface

/// `bodySurface(keys)`.
pub struct BodySurface {
    tr: Track,
    p: RefCell<Vec<f64>>,
    pub z0: f64,
    pub z1: f64,
}

/// `bodySurface(keys)`.
pub fn body_surface(keys: &[Vec<f64>]) -> BodySurface {
    let tr = track(keys);
    let n = tr.tang.len();
    BodySurface { tr, p: RefCell::new(vec![0.0; n]), z0: keys[0][0], z1: keys[keys.len() - 1][0] }
}

impl BodySurface {
    /// `at(z, phi)`: a surface point.
    pub fn at(&self, z: f64, phi: f64) -> [f64; 3] {
        let mut p = self.p.borrow_mut();
        self.tr.eval_into(z, &mut p);
        let or0 = |v: Option<&f64>| match v {
            Some(&v) if v != 0.0 && !v.is_nan() => v,
            _ => 0.0,
        };
        let (x, y) = sec_pt(
            p[0],
            p[1],
            m::max(0.0, p[2]),
            p[3],
            m::max(2.0, p[4]),
            m::max(2.0, p[5]),
            phi,
            m::max(0.0, or0(p.get(6))),
            m::max(0.0, or0(p.get(7))),
        );
        [x, y, z]
    }

    /// `normal(z, phi)`: from central differences of the surface.
    pub fn normal(&self, z: f64, phi: f64) -> [f64; 3] {
        let e = 1e-3;
        let ez = 2e-3;
        let a = self.at(z, phi - e);
        let bq = self.at(z, phi + e);
        let c = self.at(m::max(self.z0, z - ez), phi);
        let d = self.at(m::min(self.z1, z + ez), phi);
        let (px, py, pz) = (bq[0] - a[0], bq[1] - a[1], bq[2] - a[2]);
        let (zx, zy, zz) = (d[0] - c[0], d[1] - c[1], d[2] - c[2]);
        let nx = zy * pz - zz * py;
        let ny = zz * px - zx * pz;
        let nz = zx * py - zy * px;
        let l = m::hypot3(nx, ny, nz);
        if l < 1e-10 {
            return [0.0, 0.0, if z < (self.z0 + self.z1) / 2.0 { -1.0 } else { 1.0 }];
        }
        [nx / l, ny / l, nz / l]
    }

    /// `params(z)`.
    pub fn params(&self, z: f64) -> Vec<f64> {
        self.tr.eval(z)
    }

    /// `yToPhi(z, y, side = 1)`: the phi where the section reaches height y.
    pub fn y_to_phi(&self, z: f64, y: f64, side: f64) -> f64 {
        let (mut a, mut b) = (0.0, std::f64::consts::PI);
        for _ in 0..40 {
            let mm = (a + b) / 2.0;
            let o = self.at(z, mm);
            if o[1] > y {
                a = mm;
            } else {
                b = mm;
            }
        }
        let mm = (a + b) / 2.0;
        if side > 0.0 { mm } else { TAU - mm }
    }

    /// `xToPhi(z, x, top = true, side = 1)`.
    pub fn x_to_phi(&self, z: f64, x: f64, top: bool, side: f64) -> f64 {
        let pi = std::f64::consts::PI;
        let (mut a, mut b) = if top { (0.0, pi / 2.0) } else { (pi / 2.0, pi) };
        for _ in 0..40 {
            let mm = (a + b) / 2.0;
            let o = self.at(z, mm);
            if (o[0] < x.abs()) == top {
                a = mm;
            } else {
                b = mm;
            }
        }
        let mm = (a + b) / 2.0;
        if side > 0.0 { mm } else { TAU - mm }
    }
}

// ------------------------------------------------------------------------------------------------ grid arrays

/// `gridArrays`'s `uv` option.
pub enum GridUv<'a> {
    /// omitted: (z - z0) / length, phi / TAU
    Default,
    /// `'arc'`: arc-length metres
    Arc,
    /// a function (z, phi) -> [u, v]
    Func(&'a dyn Fn(f64, f64) -> [f64; 2]),
}

/// `gridArrays`'s options.
pub struct GridOpts<'a> {
    pub off: f64,
    pub keep: Option<&'a dyn Fn(usize, usize) -> bool>,
    pub uv: GridUv<'a>,
    pub flip: bool,
    pub mirror_left: bool,
}

impl Default for GridOpts<'_> {
    fn default() -> Self {
        GridOpts { off: 0.0, keep: None, uv: GridUv::Default, flip: false, mirror_left: true }
    }
}

/// `gridArrays(S, zs, phis, opts)`'s result.
#[derive(Clone, Debug, PartialEq)]
pub struct GridArrays {
    pub position: Vec<f32>,
    pub normal: Vec<f32>,
    pub uv: Vec<f32>,
    pub index: Vec<u32>,
}

/// `gridArrays(S, zs, phis, { off, keep, uv, flip, mirrorLeft })`.
pub fn grid_arrays(s: &BodySurface, zs: &[f64], phis: &[f64], o: &GridOpts) -> GridArrays {
    let (nz, np) = (zs.len(), phis.len());
    let mut position = vec![0f32; nz * np * 3];
    let mut normal = vec![0f32; nz * np * 3];
    let mut uvs = vec![0f32; nz * np * 2];
    for i in 0..nz {
        for j in 0..np {
            let k = i * np + j;
            let p = s.at(zs[i], phis[j]);
            let n = s.normal(zs[i], phis[j]);
            position[k * 3] = (p[0] + n[0] * o.off) as f32;
            position[k * 3 + 1] = (p[1] + n[1] * o.off) as f32;
            position[k * 3 + 2] = (p[2] + n[2] * o.off) as f32;
            normal[k * 3] = n[0] as f32;
            normal[k * 3 + 1] = n[1] as f32;
            normal[k * 3 + 2] = n[2] as f32;
            let t = match &o.uv {
                GridUv::Func(f) => f(zs[i], phis[j]),
                _ => [(zs[i] - s.z0) / (s.z1 - s.z0), phis[j] / TAU],
            };
            uvs[k * 2] = t[0] as f32;
            uvs[k * 2 + 1] = t[1] as f32;
        }
    }
    if let GridUv::Arc = o.uv {
        let pp = |i: usize, j: usize| {
            let b = (i * np + j) * 3;
            [position[b] as f64, position[b + 1] as f64, position[b + 2] as f64]
        };
        let dist = |a: [f64; 3], b: [f64; 3]| m::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
        for j in 0..np {
            let mut u = 0.0;
            for i in 0..nz {
                if i > 0 {
                    u += dist(pp(i, j), pp(i - 1, j));
                }
                uvs[(i * np + j) * 2] = u as f32;
            }
        }
        for i in 0..nz {
            let mut acc = vec![0.0];
            for j in 1..np {
                acc.push(acc[j - 1] + dist(pp(i, j), pp(i, j - 1)));
            }
            let total = acc[np - 1];
            for j in 0..np {
                let ph = ((phis[j] % TAU) + TAU) % TAU;
                let left = ph > std::f64::consts::PI + 1e-6 || (j == np - 1 && np > 1);
                uvs[(i * np + j) * 2 + 1] = (if left { total - acc[j] } else { acc[j] }) as f32;
                if left && o.mirror_left {
                    uvs[(i * np + j) * 2] = -uvs[(i * np + j) * 2];
                }
            }
        }
    }
    let mut index = Vec::new();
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
                index.extend_from_slice(&[a, b, d, b, c, d]);
            } else {
                index.extend_from_slice(&[a, d, b, b, d, c]);
            }
        }
    }
    GridArrays { position, normal, uv: uvs, index }
}
