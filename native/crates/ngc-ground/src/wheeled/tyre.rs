//! game/js/units/wheeled/tyre.js: the tyre and the ground under it (Pacejka magic formula on normalised slip,
//! combined slip by the similarity method, transient slip as deflection states, camber thrust, load sensitivity, soil
//! sinkage and bulldozing, rolling resistance). Expression by expression; the comments of the JS are not repeated.

use ngc_core::jsmath;
use std::cell::RefCell;
use std::collections::HashMap;

/// A ground surface (tyre.js `SURFACES` entry). `Copy`: vehiclefm.js makes wet and friction-scaled copies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub name: &'static str,
    pub mu: f64,
    pub cx: f64,
    pub ex: f64,
    pub cy: f64,
    pub ey: f64,
    pub crr: f64,
    pub sink: f64,
    pub kc: f64,
    pub rough: f64,
    pub tread: f64,
    pub dust: f64,
}

const fn s(
    name: &'static str,
    mu: f64,
    cx: f64,
    ex: f64,
    cy: f64,
    ey: f64,
    crr: f64,
    sink: f64,
    kc: f64,
    rough: f64,
    tread: f64,
    dust: f64,
) -> Surface {
    Surface { name, mu, cx, ex, cy, ey, crr, sink, kc, rough, tread, dust }
}

pub const SURF_NAMES: [&str; 9] = ["tarmac", "wet", "dirt", "grass", "sand", "mud", "deck", "rock", "snow"];
pub const SURFACES: [Surface; 9] = [
    s("tarmac", 0.95, 1.65, 0.10, 1.30, -0.60, 0.012, 0.0, 0.0, 0.002, 0.92, 0.0),
    s("wet", 0.62, 1.60, 0.30, 1.30, -0.40, 0.014, 0.0, 0.0, 0.002, 0.95, 0.0),
    s("dirt", 0.68, 1.35, 0.60, 1.15, 0.30, 0.035, 0.01, 0.004, 0.012, 1.08, 0.8),
    s("grass", 0.48, 1.30, 0.50, 1.15, 0.20, 0.055, 0.03, 0.01, 0.015, 1.10, 0.15),
    s("sand", 0.55, 1.15, 0.85, 1.05, 0.70, 0.12, 0.10, 0.05, 0.008, 1.10, 1.0),
    s("mud", 0.33, 1.10, 0.90, 1.05, 0.80, 0.10, 0.20, 0.08, 0.010, 1.30, 0.0),
    s("deck", 0.90, 1.60, 0.10, 1.30, -0.50, 0.012, 0.0, 0.0, 0.001, 0.95, 0.0),
    s("rock", 0.75, 1.45, 0.30, 1.20, 0.00, 0.030, 0.0, 0.0, 0.035, 1.05, 0.3),
    s("snow", 0.25, 1.20, 0.70, 1.10, 0.50, 0.04, 0.06, 0.02, 0.004, 1.25, 0.0),
];

/// tyre.js `SURF`: the index of a surface name.
pub mod surf {
    pub const TARMAC: usize = 0;
    pub const WET: usize = 1;
    pub const DIRT: usize = 2;
    pub const GRASS: usize = 3;
    pub const SAND: usize = 4;
    pub const MUD: usize = 5;
    pub const DECK: usize = 6;
    pub const ROCK: usize = 7;
    pub const SNOW: usize = 8;
}

/// `SURF[name] ?? 0` (the string half of tyre.js `surfIndex`).
pub fn surf_of_name(name: &str) -> usize {
    SURF_NAMES.iter().position(|n| *n == name).unwrap_or(0)
}

/// The tread of a tyre type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tread {
    /// military non-directional cross-country (NDT)
    Xc,
    Road,
}

/// A tyre type (tyre.js `TYRES` entry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TyreType {
    pub kz: f64,
    pub r: f64,
    pub w: f64,
    pub fz0: f64,
    pub c_k: f64,
    pub c_a: f64,
    pub d_k: f64,
    pub d_a: f64,
    pub d_mu: f64,
    pub c_g: f64,
    pub lx: f64,
    pub ly: f64,
    pub crr: f64,
    pub press: f64,
    pub tread: Tread,
    pub i: f64,
}

const fn t(
    kz: f64,
    r: f64,
    w: f64,
    fz0: f64,
    c_k: f64,
    c_a: f64,
    d_k: f64,
    d_a: f64,
    d_mu: f64,
    c_g: f64,
    lx: f64,
    ly: f64,
    crr: f64,
    press: f64,
    tread: Tread,
    i: f64,
) -> TyreType {
    TyreType { kz, r, w, fz0, c_k, c_a, d_k, d_a, d_mu, c_g, lx, ly, crr, press, tread, i }
}

/// tyre.js `TYRES`, in the JS object's key order.
pub const TYRES: [(&str, TyreType); 7] = [
    (
        "7.00-16 NDT",
        t(170e3, 0.381, 0.18, 3600.0, 13.0, 9.5, -0.15, -0.25, -0.12, 0.9, 0.30, 0.45, 1.25, 205.0, Tread::Xc, 1.6),
    ),
    (
        "9.00-20 NDT",
        t(390e3, 0.508, 0.229, 12000.0, 11.0, 7.0, -0.15, -0.25, -0.10, 0.7, 0.45, 0.70, 1.15, 310.0, Tread::Xc, 10.0),
    ),
    (
        "11.00-20 NDT",
        t(520e3, 0.546, 0.28, 15000.0, 11.0, 7.0, -0.15, -0.25, -0.10, 0.7, 0.45, 0.70, 1.15, 310.0, Tread::Xc, 14.0),
    ),
    (
        "7.50-16",
        t(190e3, 0.400, 0.19, 4500.0, 13.0, 9.0, -0.15, -0.25, -0.12, 0.9, 0.32, 0.48, 1.15, 230.0, Tread::Xc, 1.9),
    ),
    (
        "7.00-15",
        t(180e3, 0.370, 0.18, 4000.0, 14.0, 10.5, -0.15, -0.25, -0.12, 0.9, 0.28, 0.42, 1.05, 220.0, Tread::Road, 1.4),
    ),
    (
        "5.60-15",
        t(140e3, 0.318, 0.145, 3000.0, 14.0, 11.0, -0.15, -0.25, -0.12, 1.0, 0.24, 0.36, 1.0, 170.0, Tread::Road, 0.75),
    ),
    (
        "155SR13",
        t(
            165e3,
            0.287,
            0.155,
            3200.0,
            18.0,
            15.0,
            -0.15,
            -0.25,
            -0.10,
            0.8,
            0.20,
            0.32,
            0.85,
            180.0,
            Tread::Road,
            0.65,
        ),
    ),
];

/// `TYRES[name]`. Panics on an unknown size (the JS would fail on `undefined` a line later).
pub fn tyre(name: &str) -> TyreType {
    TYRES.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("tyre.js: no tyre {name:?}")).1
}

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

/// tyre.js `TYRE_TUNING.plowK` (mutable in the JS for experiments; nothing in the game changes it).
pub const PLOW_K: f64 = 3.2;

thread_local! {
    // tyre.js `_B`: B per (C, E), keyed by C * 1000 + E. A pure function of its key (no two surfaces share one), so the
    // cache order cannot change a result; kept per thread for speed.
    static PEAK_B: RefCell<HashMap<u64, f64>> = RefCell::new(HashMap::new());
}

/// tyre.js `peakB`: B with the maximum of sin(C atan(B x - E(B x - atan B x))) at x = 1, by 60 bisections.
pub fn peak_b(c: f64, e: f64) -> f64 {
    let k = (c * 1000.0 + e).to_bits();
    if let Some(b) = PEAK_B.with(|m| m.borrow().get(&k).copied()) {
        return b;
    }
    let target = jsmath::tan(std::f64::consts::PI / (2.0 * c));
    let (mut lo, mut hi) = (0.01_f64, 50.0_f64);
    for _ in 0..60 {
        let m = (lo + hi) / 2.0;
        let phi = m - e * (m - jsmath::atan(m));
        if phi < target {
            lo = m;
        } else {
            hi = m;
        }
    }
    let b = (lo + hi) / 2.0;
    PEAK_B.with(|m| m.borrow_mut().insert(k, b));
    b
}

/// tyre.js `mf`: the magic formula on normalised slip x (peak 1 at x = 1).
pub fn mf(x: f64, c: f64, e: f64) -> f64 {
    let b = peak_b(c, e);
    let bx = b * x;
    jsmath::sin(c * jsmath::atan(bx - e * (bx - jsmath::atan(bx))))
}

/// tyre.js `mfSlope`: the slope of the normalised curve at 0 (B C).
pub fn mf_slope(c: f64, e: f64) -> f64 {
    peak_b(c, e) * c
}

/// tyre.js `tyreState()`: the per-wheel tyre state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TyreState {
    pub ux: f64,
    pub uy: f64,
    pub sink: f64,
    pub plow: f64,
    pub bull: f64,
    pub kappa: f64,
    pub alpha: f64,
    pub fx: f64,
    pub fy: f64,
    pub slide: f64,
    pub mu: f64,
    pub crr: f64,
    pub slip_v: f64,
    pub pressure: f64,
    pub flat: f64,
}

impl Default for TyreState {
    fn default() -> Self {
        TyreState {
            ux: 0.0,
            uy: 0.0,
            sink: 0.0,
            plow: 0.0,
            bull: 0.0,
            kappa: 0.0,
            alpha: 0.0,
            fx: 0.0,
            fy: 0.0,
            slide: 0.0,
            mu: 0.0,
            crr: 0.0,
            slip_v: 0.0,
            pressure: 1.0,
            flat: 0.0,
        }
    }
}

/// tyre.js `tyreStep(T, st, surf, Fz, vx, vy, wr, gamma, dt)`: one tyre step; updates `st`.
pub fn tyre_step(
    tt: &TyreType,
    st: &mut TyreState,
    surf: &Surface,
    fz: f64,
    vx: f64,
    vy: f64,
    wr: f64,
    gamma: f64,
    dt: f64,
) {
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    if !(fz > 0.0) {
        st.ux *= 0.5;
        st.uy *= 0.5;
        st.fx = 0.0;
        st.fy = 0.0;
        st.kappa = 0.0;
        st.alpha = 0.0;
        st.slide = 0.0;
        st.slip_v = 0.0;
        st.mu = 0.0;
        return;
    }
    let flat = st.flat;
    let xc = tt.tread == Tread::Xc;
    let dfz = fz / tt.fz0 - 1.0;
    let tread = if xc { surf.tread } else { 1.0 / jsmath::max(0.9, surf.tread * 0.92) };
    let v_slide = jsmath::hypot2(wr - vx, vy);
    let mu = surf.mu
        * tread
        * clamp(1.0 + tt.d_mu * dfz, 0.6, 1.15)
        * (1.0 - 0.55 * flat)
        * (1.0 - 0.25 * clamp((v_slide - 0.5) / 8.0, 0.0, 1.0));
    let ck = jsmath::max(0.2, tt.c_k * (1.0 + tt.d_k * dfz)) * fz * (1.0 - 0.5 * flat);
    let ca = jsmath::max(0.2, tt.c_a * (1.0 + tt.d_a * dfz)) * fz * (1.0 - 0.6 * flat);
    let lx = tt.lx * (1.0 + flat);
    let ly = tt.ly * (1.0 + flat);
    let avx = vx.abs();
    let sx = wr - vx;
    st.ux += (sx - avx * st.ux / lx) * dt;
    st.uy += (-vy - avx * st.uy / ly) * dt;
    let k_px = mf_slope(surf.cx, surf.ex) * mu * fz / ck;
    let a_py = mf_slope(surf.cy, surf.ey) * mu * fz / ca;
    st.ux = clamp(st.ux, -lx * k_px * 4.0, lx * k_px * 4.0);
    st.uy = clamp(st.uy, -ly * a_py * 4.0, ly * a_py * 4.0);
    let kappa = st.ux / lx;
    let tan_a = st.uy / ly;
    let tan_ae = tan_a + tt.c_g * gamma / tt.c_a;
    let nx = kappa / k_px;
    let ny = tan_ae / a_py;
    let s = jsmath::hypot2(nx, ny);
    let mut fx = 0.0;
    let mut fy = 0.0;
    if s > 1e-9 {
        let muy = mu * (1.0 - 0.6 * gamma * gamma);
        fx = mu * fz * mf(s, surf.cx, surf.ex) * nx / s;
        fy = muy * fz * mf(s, surf.cy, surf.ey) * ny / s;
    }
    let lw = clamp(1.0 - jsmath::hypot2(vx, vy) / 3.0, 0.0, 1.0);
    if lw > 0.0 {
        let m = fz / 9.81;
        fx += lw * 2.0 * 0.7 * (ck / lx * m).sqrt() * sx * 0.5;
        fy += lw * 2.0 * 0.7 * (ca / ly * m).sqrt() * (-vy) * 0.5;
        let cap = mu * fz * 1.05;
        let f = jsmath::hypot2(fx, fy);
        if f > cap {
            fx *= cap / f;
            fy *= cap / f;
        }
    }
    if surf.sink > 0.0 && st.plow > 0.002 {
        let cap = fz * PLOW_K * (st.plow / tt.r).sqrt() * (if xc { 1.1 } else { 1.0 });
        let vyl = vy.abs();
        fy += -jsmath::sign(vy) * cap * jsmath::min(1.0, vyl / 0.6);
    }
    st.fx = fx;
    st.fy = fy;
    st.kappa = kappa;
    st.alpha = jsmath::atan(tan_a);
    st.mu = mu;
    st.slide = clamp(s - 1.0, 0.0, 3.0);
    st.slip_v = jsmath::hypot2(sx, vy);
    if surf.sink > 0.0 {
        let pz = jsmath::max(0.25, tt.press * (1.0 - 0.6 * flat) / 200.0) * (1.0 + 0.3 * (fz / tt.fz0 - 1.0));
        let zs = surf.sink * clamp(0.2 + 0.35 * pz, 0.15, 1.0);
        let spin = clamp(kappa.abs() - 0.15, 0.0, 2.0);
        let target = jsmath::min(surf.sink * 1.6, zs + surf.sink * 0.9 * spin);
        let rate = if st.sink < target { 0.03 + surf.kc * 2.0 * spin } else { 0.03 + 0.02 * avx };
        st.sink += clamp(target - st.sink, -rate * dt, rate * dt);
        let lat = jsmath::max(0.0, vy.abs() - 0.5);
        st.plow += (if lat > 0.0 { jsmath::min(surf.sink * 1.2, st.plow + 0.001) - st.plow } else { -st.plow })
            * jsmath::min(1.0, dt * (if lat > 0.0 { 5.0 * lat } else { 3.0 + avx * 0.5 }));
    } else {
        st.sink = jsmath::max(0.0, st.sink - 0.5 * dt);
        st.plow = 0.0;
    }
    st.crr = surf.crr * tt.crr * (1.0 + avx / (if xc { 40.0 } else { 70.0 })) * (1.0 + 9.0 * flat);
    st.bull = 0.55 * jsmath::min(0.35, st.sink / tt.r);
}
