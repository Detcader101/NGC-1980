//! `game/js/units/air/sr71geo.js`: the SR-71A airframe from the USAF three-view scaled by the flight manual's
//! dimensions (crate::sr71trace), converted into the model frame (`z = X - X_CG`, `y = Y - Y_CG`): the centre body (a
//! round fuselage joined to the sharp chine / inboard wing by a concave fillet), the nacelles, spikes, outer wings
//! (biconvex with the conical-camber droop), the canted fins, and the elevon split lines.
//!
//! The JS builds its five samplers and the planform tables at module load; here they are [`Sr71Geo`].

use crate::sr71trace as tr;
use ngc_core::jsmath as m;
use ngc_core::three::Vector2;
use ngc_geo::loftkit::{Sampler, pl, sampler, smooth01};
use ngc_geo::primitives::lathe_geometry;
use ngc_geo::{BufferAttribute, BufferGeometry};
use std::f64::consts::PI;

pub const D2R: f64 = PI / 180.0;
pub const FT: f64 = 0.3048;

/// `G`: the dimension table (trace frame metres unless noted).
pub struct G;
impl G {
    pub const LENGTH: f64 = 107.4 * FT;
    pub const SPAN: f64 = 55.6 * FT;
    pub const HEIGHT: f64 = 18.5 * FT;
    pub const TREAD: f64 = 16.67 * FT;
    pub const S_REF: f64 = 1605.0 * FT * FT;
    pub const MAC: f64 = 12.06;
    pub const X_MAC: f64 = 18.55;
    pub const X_CG: f64 = 18.55 + 0.22 * 12.06;
    pub const Y_CG: f64 = 1.97;
    pub const X_PITOT: f64 = 0.0;
    pub const X_NOSE: f64 = 0.85;
    pub const X_TAIL: f64 = 107.4 * FT;
    // NAC
    pub const NAC_BL: f64 = tr::NACELLE_BL;
    pub const NAC_Y: f64 = 2.00;
    pub const NAC_TILT: f64 = 0.022;
    pub const NAC_RX: f64 = 0.88;
    pub const NAC_RY: f64 = 0.95;
    pub const NAC_LIP: f64 = 18.30;
    pub const NAC_EXIT: f64 = 29.85;
    pub const NAC_SPIKE_TIP: f64 = 16.97;
    pub const NAC_SPIKE_TRAVEL: f64 = 26.0 * 0.0254;
    pub const NAC_CONE: f64 = 18.0 * D2R;
    // FIN
    pub const FIN_CANT: f64 = tr::FIN_CANT * D2R;
    pub const FIN_ROOT_Y: f64 = 3.0;
    pub const FIN_TC: f64 = 0.04;
    pub const FIN_PIVOT_FRAC: f64 = 0.42;
    // WING
    pub const WING_Y_ROOT: f64 = 1.60;
    pub const WING_Y_TIP: f64 = 1.555;
    pub const WING_TC_ROOT: f64 = 0.030;
    pub const WING_TC_TIP: f64 = 0.024;
    pub const WING_DROOP: f64 = 0.10;
    // GEAR
    pub const GEAR_NOSE_X: f64 = 10.6;
    pub const GEAR_MAIN_X: f64 = 22.7;
    pub const GEAR_MAIN_BL: f64 = 16.67 * FT / 2.0;
    pub const GEAR_WHEEL_R: f64 = 0.43;
    pub const GEAR_NOSE_R: f64 = 0.42;
    pub const CHUTE_X: f64 = 23.9;
    pub const GROUND: f64 = 0.0;
    /// `G.FIN.side`: the traced side outline moved forward by 0.55 m (onto the top view's nacelle)
    pub fn fin_side() -> [[f64; 2]; 4] {
        tr::FIN_SIDE.map(|[x, y]| [x - 0.55, y])
    }
}

/// `toZ(X)`, `toY(Y)`
pub fn to_z(x: f64) -> f64 {
    x - G::X_CG
}
pub fn to_y(y: f64) -> f64 {
    y - G::Y_CG
}

const X_TE_IN0: f64 = 29.45;
const X_TE_IN1: f64 = 31.38;
const X_LE_KINK: f64 = 18.7;
const Z_WS: f64 = 4.95;
const SE_N: f64 = 2.2;
/// `NU`: samples across each surface of the body loft
pub const NU: usize = 56;

/// the centre body section at X (`section(X, o)`)
#[derive(Clone, Copy, Debug, Default)]
pub struct Section {
    pub x: f64,
    pub w: f64,
    pub yc: f64,
    pub yb: f64,
    pub rb: f64,
    pub h_t: f64,
    pub h_b: f64,
    pub t: f64,
    pub b: f64,
    pub up_p: f64,
    pub up_h: f64,
    pub lo_p: f64,
    pub lo_h: f64,
    pub tail: bool,
    pub can: f64,
}

fn smax(a: f64, b: f64, k: f64) -> f64 {
    let h = m::max(k - (a - b).abs(), 0.0) / k;
    m::max(a, b) + h * h * k * 0.25
}
fn smin(a: f64, b: f64, k: f64) -> f64 {
    -smax(-a, -b, k)
}

/// `hUp(s, x)`: the upper surface's height at lateral x
pub fn h_up(s: &Section, x: f64) -> f64 {
    let ax = m::min(x.abs(), s.w);
    let u = if s.tail { m::min(1.0, ax / s.rb) } else { ax / s.rb };
    let body = if u <= 1.0 { s.yb + s.h_t * m::pow(1.0 - m::pow(u, SE_N), 1.0 / SE_N) } else { -1e3 };
    let ramp = s.yc + s.up_h * m::pow(m::max(0.0, (s.w - ax) / s.w), s.up_p);
    let mut h = if s.tail { body } else { smax(body, ramp, 0.12 * m::min(1.0, s.rb)) };
    if s.can > 0.0 {
        let w = 0.56;
        let q = ax / w;
        if q < 1.0 {
            h += s.can * m::pow(1.0 - q * q, 0.6);
        }
    }
    h
}

/// `hLo(s, x)`
pub fn h_lo(s: &Section, x: f64) -> f64 {
    let ax = m::min(x.abs(), s.w);
    let u = if s.tail { m::min(1.0, ax / s.rb) } else { ax / s.rb };
    let body = if u <= 1.0 { s.yb - s.h_b * m::pow(1.0 - m::pow(u, SE_N), 1.0 / SE_N) } else { 1e3 };
    let ramp = s.yc - s.lo_h * m::pow(m::max(0.0, (s.w - ax) / s.w), s.lo_p);
    if s.tail { body } else { smin(body, ramp, 0.10 * m::min(1.0, s.rb)) }
}

/// `ELEVON`: the elevon split lines
pub struct Elevon;
impl Elevon {
    pub const OUT_XI: f64 = 0.80;
    pub const OUT_X0: f64 = G::NAC_BL + 0.9;
    pub const OUT_X1: f64 = 7.7;
    pub const IN_X0: f64 = 1.05;
    pub const IN_X1: f64 = 3.2;
    pub const IN_HINGE: f64 = 29.95;
}

/// `FIN`: the fin in fin coordinates (a along the root, h up the canted span)
#[derive(Clone, Copy, Debug)]
pub struct FinPlan {
    pub r_le: [f64; 2],
    pub t_le: [f64; 2],
    pub t_te: [f64; 2],
    pub r_te: [f64; 2],
    pub span: f64,
    pub root: f64,
    pub tip: f64,
    pub pivot_x: f64,
}

/// `FIN`
pub fn fin_plan() -> FinPlan {
    let s = G::fin_side();
    let c = m::cos(G::FIN_CANT);
    let f = |[x, y]: [f64; 2]| [x, (y - G::FIN_ROOT_Y) / c];
    let (r_le, t_le, t_te, r_te) = (f(s[0]), f(s[1]), f(s[2]), f(s[3]));
    FinPlan {
        r_le,
        t_le,
        t_te,
        r_te,
        span: (t_le[1] + t_te[1]) / 2.0,
        root: r_te[0] - r_le[0],
        tip: t_te[0] - t_le[0],
        pivot_x: r_le[0] + G::FIN_PIVOT_FRAC * (r_te[0] - r_le[0]),
    }
}

/// `finPt(side, xi, eta, w = 0)`: [bl, Y, X] (trace frame)
pub fn fin_pt(side: f64, xi: f64, eta: f64, w: f64) -> [f64; 3] {
    let f = fin_plan();
    let le = f.r_le[0] + (f.t_le[0] - f.r_le[0]) * eta;
    let te = f.r_te[0] + (f.t_te[0] - f.r_te[0]) * eta;
    let h = f.span * eta;
    let x = le + (te - le) * xi;
    let c = m::cos(G::FIN_CANT);
    let s = m::sin(G::FIN_CANT);
    let bl = side * (G::NAC_BL - h * s);
    let y = G::FIN_ROOT_Y + h * c;
    [bl + side * w * c, y + w * s, x]
}

/// `finGeometry(side, nC = 14, nS = 10)`
pub fn fin_geometry(side: f64, nc: usize, ns: usize) -> BufferGeometry {
    let f = fin_plan();
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for sgn in [1.0, -1.0] {
        let base = (pos.len() / 3) as u32;
        for i in 0..=ns {
            for j in 0..=nc {
                let eta = i as f64 / ns as f64;
                let xi = (1.0 - m::cos(PI * j as f64 / nc as f64)) / 2.0;
                let le = f.r_le[0] + (f.t_le[0] - f.r_le[0]) * eta;
                let te = f.r_te[0] + (f.t_te[0] - f.r_te[0]) * eta;
                let t = G::FIN_TC * (te - le);
                let w = sgn * 2.0 * t * xi * (1.0 - xi);
                let [x, y, xx] = fin_pt(side, xi, eta, w);
                pos.extend_from_slice(&[x, to_y(y), to_z(xx)]);
            }
        }
        let n1 = (nc + 1) as u32;
        for i in 0..ns as u32 {
            for j in 0..nc as u32 {
                let a = base + i * n1 + j;
                let b = a + 1;
                let d = a + n1;
                let c = d + 1;
                if sgn * side > 0.0 {
                    idx.extend_from_slice(&[a, d, b, b, d, c]);
                } else {
                    idx.extend_from_slice(&[a, b, d, b, c, d]);
                }
            }
        }
    }
    indexed(&pos, idx)
}

fn indexed(pos: &[f64], idx: Vec<u32>) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    g.set_index(idx);
    g.compute_vertex_normals();
    g
}

/// `spikeGeometry(seg = 32)`: the inlet spike (tip at the origin, axis +z aft)
pub fn spike_geometry(seg: f64) -> BufferGeometry {
    let tc = m::tan(G::NAC_CONE);
    let prof = [
        [0.0, 0.0],
        [0.9, 0.9 * tc],
        [1.35, 0.9 * tc + 0.45 * 0.2],
        [2.1, 0.58],
        [2.9, 0.62],
        [3.6, 0.55],
        [4.4, 0.40],
    ];
    let pts: Vec<Vector2> = prof.iter().map(|&[z, r]| Vector2::new(r, z)).collect();
    let mut g = lathe_geometry(&pts, seg, 0.0, PI * 2.0);
    g.rotate_x(PI / 2.0);
    g
}

const NR: [[f64; 2]; 6] =
    [[G::NAC_LIP, 0.80], [G::NAC_LIP + 0.35, 0.855], [19.6, 0.88], [28.0, 0.88], [29.0, 0.86], [G::NAC_EXIT, 0.835]];
/// `nacR(X)`
pub fn nac_r(x: f64) -> f64 {
    pl(&NR, x)
}
/// `nacY(X)`: the nacelle axis rises aft
pub fn nac_y(x: f64) -> f64 {
    G::NAC_Y + G::NAC_TILT * (x - 20.0)
}

/// `nacelleGeometry(side, nTheta = 40)`
pub fn nacelle_geometry(side: f64, n_theta: usize) -> BufferGeometry {
    let mut xs = Vec::new();
    let mut x = G::NAC_LIP;
    while x <= G::NAC_EXIT + 1e-6 {
        xs.push(m::min(x, G::NAC_EXIT));
        x += if x < G::NAC_LIP + 1.0 || x > 28.0 { 0.1 } else { 0.5 };
    }
    if xs[xs.len() - 1] < G::NAC_EXIT {
        xs.push(G::NAC_EXIT);
    }
    let (mut pos, mut nor): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    let cols = n_theta + 1;
    for &xx in &xs {
        let r = nac_r(xx);
        let dr = (nac_r(xx + 0.01) - nac_r(xx - 0.01)) / 0.02;
        for j in 0..cols {
            let t = (j as f64 / n_theta as f64) * PI * 2.0;
            let c = m::cos(t);
            let s = m::sin(t);
            pos.extend_from_slice(&[
                side * G::NAC_BL + G::NAC_RX / 0.88 * r * s,
                to_y(nac_y(xx) + G::NAC_RY / 0.88 * r * c),
                to_z(xx),
            ]);
            let nx = s / G::NAC_RX;
            let ny = c / G::NAC_RY;
            let l = m::hypot3(nx, ny, dr);
            nor.extend_from_slice(&[nx / l, ny / l, -dr / l]);
        }
    }
    let mut idx = Vec::new();
    let c32 = cols as u32;
    for i in 0..(xs.len() - 1) as u32 {
        for j in 0..n_theta as u32 {
            let a = i * c32 + j;
            let b = a + 1;
            let d = a + c32;
            let c = d + 1;
            idx.extend_from_slice(&[a, d, b, b, d, c]);
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    g.set_attribute("normal", BufferAttribute::from_f64(&nor, 3));
    g.set_index(idx);
    g
}

/// The profiles and the planform (module-level in the JS).
pub struct Sr71Geo {
    side_top: Sampler,
    side_bot: Sampler,
    top_hw: Sampler,
    chine_line: Sampler,
    body_line: Sampler,
    le_slope: f64,
    plan: Vec<[f64; 3]>,
    pub wing_tip: f64,
}

impl Default for Sr71Geo {
    fn default() -> Self {
        Sr71Geo::new()
    }
}

impl Sr71Geo {
    pub fn new() -> Sr71Geo {
        let side_top = sampler(&tr::side_cols(true), 0.2, None);
        let side_bot = sampler(&tr::side_cols(false), 0.2, None);
        let top_hw = sampler(&tr::top_cols(), 0.15, None);
        let chine_line = sampler(&tr::LINES_CHINE.iter().map(|&[z, y]| (z, Some(y))).collect::<Vec<_>>(), 0.3, None);
        let body_line = sampler(&tr::LINES_BODY.iter().map(|&[z, x]| (z, Some(x))).collect::<Vec<_>>(), 0.3, None);
        let le_slope = (top_hw.at(18.7).unwrap() - top_hw.at(17.4).unwrap()) / 1.3;
        let mut plan = Vec::new();
        let mut last = -1.0;
        for w in tr::WING.iter().filter(|w| w[0] >= G::NAC_BL) {
            if w[0] - last >= 0.04 {
                plan.push(*w);
                last = w[0];
            }
        }
        let wing_tip = plan[plan.len() - 1][0];
        Sr71Geo { side_top, side_bot, top_hw, chine_line, body_line, le_slope, plan, wing_tip }
    }

    pub fn side_top(&self, x: f64) -> f64 {
        self.side_top.at(x).unwrap()
    }
    pub fn top_hw(&self, x: f64) -> f64 {
        self.top_hw.at(x).unwrap()
    }

    /// `bodyW(X)`: the centre body's planform half width
    pub fn body_w(&self, x: f64) -> f64 {
        if x < X_LE_KINK {
            return self.top_hw(x);
        }
        if x < X_TE_IN0 {
            return m::min(G::NAC_BL, self.top_hw(X_LE_KINK) + self.le_slope * (x - X_LE_KINK));
        }
        m::min(G::NAC_BL, self.top_hw(x))
    }

    fn spine(&self, x: f64) -> f64 {
        if x < Z_WS {
            self.side_top(x)
        } else if x < 9.2 {
            pl(&[[Z_WS, self.side_top(Z_WS)], [6.2, 2.62], [7.6, 2.76], [9.2, 2.80]], x)
        } else if x < 28.4 {
            pl(&[[9.2, 2.80], [18.0, 2.822], [24.0, 2.84], [28.4, 2.80]], x)
        } else {
            pl(&[[28.4, 2.80], [30.5, 2.68], [31.4, 2.62], [32.0, 2.55], [32.74, 2.43]], x)
        }
    }

    /// `canopyH(X)`
    pub fn canopy_h(&self, x: f64) -> f64 {
        if x < Z_WS || x > 9.3 { 0.0 } else { m::max(0.0, self.side_top(x) - self.spine(x)) }
    }

    fn edge_y(&self, x: f64) -> f64 {
        if x < 17.0 {
            self.chine_line.at(x).unwrap()
        } else if x < 20.5 {
            1.664 + (1.60 - 1.664) * smooth01(17.0, 20.5, x)
        } else if x < X_TE_IN0 {
            1.60
        } else {
            pl(&[[X_TE_IN0, 1.60], [X_TE_IN1, 1.76], [31.6, 2.12], [32.74, 2.30]], x)
        }
    }

    fn body_r(&self, x: f64) -> f64 {
        if x < 3.0 {
            0.42 * self.top_hw(x)
        } else if x < 31.38 {
            m::min(self.body_line.at(x).unwrap(), m::max(0.05, self.body_w(x)))
        } else {
            self.body_w(x)
        }
    }

    /// `section(X)`
    pub fn section(&self, x: f64) -> Section {
        let w = m::max(0.004, self.body_w(x));
        let yc = self.edge_y(x);
        let t0 = self.spine(x);
        let b = self.side_bot.at(x).unwrap();
        let rb = m::max(0.004, m::min(w * 0.995, self.body_r(x)));
        let tail = x > X_TE_IN1;
        let yb = if tail { yc } else { (t0 + b) / 2.0 };
        let h_t = m::max(0.003, t0 - yb);
        let h_b = m::max(0.003, yb - b);
        let wing = smooth01(16.5, 19.5, x) * (1.0 - smooth01(30.6, 31.4, x));
        let up_p = 1.7 + 0.35 * wing;
        let up_h = m::max(0.002, (yb + h_t * (0.18 - 0.16 * wing)) - yc);
        let lo_p = 2.4 - 0.85 * wing;
        let lo_h = m::max(0.002, (yc - (b + h_b * 0.15)) * (0.55 + 0.45 * wing));
        Section { x, w, yc, yb, rb, h_t, h_b, t: t0, b, up_p, up_h, lo_p, lo_h, tail, can: self.canopy_h(x) }
    }

    /// `BODY_X`: the body stations
    pub fn body_x() -> Vec<f64> {
        let mut s: Vec<f64> = Vec::new();
        let mut add = |a: f64, b: f64, st: f64| {
            let n = m::max(1.0, m::round((b - a) / st)) as usize;
            for i in 0..=n {
                let vv = ngc_core::jsutil::to_fixed_num(a + (b - a) * i as f64 / n as f64, 4);
                if !s.contains(&vv) {
                    s.push(vv);
                }
            }
        };
        add(G::X_NOSE, 3.0, 0.06);
        add(3.0, 4.9, 0.12);
        add(4.9, 9.4, 0.08);
        add(9.4, 16.4, 0.35);
        add(16.4, 19.5, 0.12);
        add(19.5, 29.2, 0.4);
        add(29.2, 31.6, 0.05);
        add(31.6, G::X_TAIL - 0.02, 0.12);
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        s
    }

    /// `bodyGeometry({ keep, glassAt, xs, nu })`: the centre body loft, top then bottom; group 0 skin, 1 glass.
    pub fn body_geometry(
        &self,
        keep: Option<&dyn Fn(f64, f64, bool) -> bool>,
        glass_at: Option<&dyn Fn(f64, f64, f64) -> bool>,
        xs: &[f64],
        nu: usize,
    ) -> BufferGeometry {
        let u_at = |j: usize| (1.0 - m::cos(PI * j as f64 / nu as f64)) / 2.0;
        let (mut pos, mut nor, mut uv): (Vec<f64>, Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new(), Vec::new());
        let mut idx: Vec<u32> = Vec::new();
        let mut grp: Vec<(usize, usize, usize)> = Vec::new();
        let p = |xx: f64, x: f64, top: bool| -> [f64; 3] {
            let s = self.section(xx);
            [x, if top { h_up(&s, x) } else { h_lo(&s, x) }, xx]
        };
        let nrm = |xx: f64, x: f64, top: bool| -> [f64; 3] {
            let e = 2e-3;
            let ex = if xx < 3.0 { 0.03 } else { 0.12 };
            let a = p(xx, x - e, top);
            let bq = p(xx, x + e, top);
            let xm = m::max(G::X_NOSE, xx - ex);
            let c = p(xm, x * (self.section(xm).w / self.section(xx).w), top);
            let xp = m::min(G::X_TAIL, xx + ex);
            let dq = p(xp, x * (self.section(xp).w / self.section(xx).w), top);
            let ax = bq[0] - a[0];
            let ay = bq[1] - a[1];
            let bz = dq[2] - c[2];
            let by = dq[1] - c[1];
            let (mut nx, mut ny, mut nz) = (by * 0.0 - bz * ay, bz * ax - 0.0 * 0.0, 0.0 * ay - by * ax);
            if !top {
                nx = -nx;
                ny = -ny;
                nz = -nz;
            }
            let l0 = m::hypot3(nx, ny, nz);
            let l = if l0 == 0.0 || l0.is_nan() { 1.0 } else { l0 };
            [nx / l, ny / l, nz / l]
        };
        let rows = xs.len();
        let cols = nu + 1;
        for top in [true, false] {
            let base = pos.len() / 3;
            for &xx in xs {
                let w = self.section(xx).w;
                let mut acc = 0.0;
                let mut last: Option<[f64; 2]> = None;
                for j in 0..cols {
                    let x = -w + 2.0 * w * u_at(j);
                    let q = p(xx, x, top);
                    let n = nrm(xx, x, top);
                    pos.extend_from_slice(&[q[0], to_y(q[1]), to_z(q[2])]);
                    nor.extend_from_slice(&n);
                    if let Some(l) = last {
                        acc += m::hypot2(q[0] - l[0], q[1] - l[1]);
                    }
                    last = Some([q[0], q[1]]);
                    uv.push(xx);
                    uv.push((if top { 1.0 } else { -1.0 }) * (acc - 0.0));
                }
            }
            let start = idx.len();
            let (mut gl, mut sk): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
            for i in 0..rows - 1 {
                for j in 0..cols - 1 {
                    let xm = (xs[i] + xs[i + 1]) / 2.0;
                    let s = self.section(xm);
                    let xl = -s.w + 2.0 * s.w * (u_at(j) + u_at(j + 1)) / 2.0;
                    if let Some(k) = keep
                        && !k(xm, xl, top)
                    {
                        continue;
                    }
                    let a = (base + i * cols + j) as u32;
                    let b = a + 1;
                    let d = a + cols as u32;
                    let c = d + 1;
                    let tri = if top { [a, d, b, b, d, c] } else { [a, b, d, b, c, d] };
                    let glass = match glass_at {
                        Some(f) => top && f(xm, xl, h_up(&s, xl)),
                        None => false,
                    };
                    if glass { gl.extend_from_slice(&tri) } else { sk.extend_from_slice(&tri) }
                }
            }
            grp.push((start, sk.len(), 0));
            idx.extend_from_slice(&sk);
            if !gl.is_empty() {
                grp.push((idx.len(), gl.len(), 1));
                idx.extend_from_slice(&gl);
            }
        }
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
        g.set_attribute("normal", BufferAttribute::from_f64(&nor, 3));
        g.set_attribute("uv", BufferAttribute::from_f64(&uv, 2));
        g.set_index(idx);
        for (s, n, mi) in grp {
            if n > 0 {
                g.add_group(s, n, mi);
            }
        }
        g
    }

    /// `bodyPatch(X0, X1, x0, x1, nX = 10, nx = 10)`: the body surface over a patch (the inboard elevons)
    pub fn body_patch(&self, x0_: f64, x1_: f64, x0: f64, x1: f64, n_x: usize, nx: usize) -> BufferGeometry {
        let mut pos: Vec<f64> = Vec::new();
        let mut idx: Vec<u32> = Vec::new();
        for top in [true, false] {
            let base = (pos.len() / 3) as u32;
            for i in 0..=n_x {
                for j in 0..=nx {
                    let xx = x0_ + (x1_ - x0_) * i as f64 / n_x as f64;
                    let s = self.section(xx);
                    let xr = x0 + (x1 - x0) * j as f64 / nx as f64;
                    let x = m::sign(xr) * m::min(s.w, xr.abs());
                    pos.extend_from_slice(&[x, to_y(if top { h_up(&s, x) } else { h_lo(&s, x) }), to_z(xx)]);
                }
            }
            let n1 = (nx + 1) as u32;
            for i in 0..n_x as u32 {
                for j in 0..nx as u32 {
                    let a = base + i * n1 + j;
                    let b = a + 1;
                    let d = a + n1;
                    let c = d + 1;
                    idx.extend_from_slice(&if top { [a, d, b, b, d, c] } else { [a, b, d, b, c, d] });
                }
            }
        }
        indexed(&pos, idx)
    }

    // ---- the outer wing
    fn le_p(&self, x: f64) -> f64 {
        let t: Vec<[f64; 2]> = self.plan.iter().map(|p| [p[0], p[1]]).collect();
        pl(&t, x)
    }
    /// `wingLE(x)`
    pub fn wing_le(&self, x: f64) -> f64 {
        if x < G::NAC_BL + 0.95 { m::max(self.le_p(x), G::NAC_LIP + 0.4) } else { self.le_p(x) }
    }
    /// `wingTE(x)`
    pub fn wing_te(&self, x: f64) -> f64 {
        let t: Vec<[f64; 2]> = self.plan.iter().map(|p| [p[0], p[2]]).collect();
        pl(&t, x)
    }
    /// `wingY(x)`
    pub fn wing_y(&self, x: f64) -> f64 {
        G::WING_Y_ROOT + (G::WING_Y_TIP - G::WING_Y_ROOT) * smooth01(G::NAC_BL, self.wing_tip, x)
    }
    /// `wingPt(x, xi, top)`: [x, Y, X] on the biconvex section with the leading-edge droop
    pub fn wing_pt(&self, x: f64, xi: f64, top: bool) -> [f64; 3] {
        let le = self.wing_le(x);
        let te = self.wing_te(x);
        let c = te - le;
        let sp = smooth01(G::NAC_BL + 0.8, self.wing_tip, x);
        let t = c * (G::WING_TC_ROOT + (G::WING_TC_TIP - G::WING_TC_ROOT) * sp);
        let half = 2.0 * t * xi * (1.0 - xi);
        let droop = -G::WING_DROOP * sp * m::pow(m::max(0.0, 1.0 - xi / 0.35), 2.0) * m::min(1.0, c / 3.0);
        [x, self.wing_y(x) + droop + (if top { half } else { -half }), le + c * xi]
    }
    /// `wingGeometry(side, xi0 = 0, xi1 = 1, x0 = NAC.bl, x1 = WING_TIP, nS = 34, nC = 18)`
    #[allow(clippy::too_many_arguments)]
    pub fn wing_geometry(
        &self,
        side: f64,
        xi0: f64,
        xi1: f64,
        x0: f64,
        x1: f64,
        ns: usize,
        nc: usize,
    ) -> BufferGeometry {
        let mut pos: Vec<f64> = Vec::new();
        let mut idx: Vec<u32> = Vec::new();
        let xs_at = |i: usize| {
            let t = i as f64 / ns as f64;
            x0 + (x1 - x0) * (1.0 - m::pow(1.0 - t, 1.6))
        };
        for top in [true, false] {
            let base = (pos.len() / 3) as u32;
            for i in 0..=ns {
                for j in 0..=nc {
                    let xi = xi0 + (xi1 - xi0) * (1.0 - m::cos(PI * j as f64 / nc as f64)) / 2.0;
                    let [x, y, xx] = self.wing_pt(xs_at(i), xi, top);
                    pos.extend_from_slice(&[side * x, to_y(y), to_z(xx)]);
                }
            }
            let n1 = (nc + 1) as u32;
            for i in 0..ns as u32 {
                for j in 0..nc as u32 {
                    let a = base + i * n1 + j;
                    let b = a + 1;
                    let d = a + n1;
                    let c = d + 1;
                    let flip = (if top { 1.0 } else { -1.0 }) * side > 0.0;
                    idx.extend_from_slice(&if flip { [a, b, d, b, c, d] } else { [a, d, b, b, d, c] });
                }
            }
        }
        indexed(&pos, idx)
    }
}
