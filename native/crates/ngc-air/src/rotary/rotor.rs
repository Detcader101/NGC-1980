//! One rotor or proprotor disc for the AI rotorcraft: port of `game/js/units/air/rotary/rotor.js`. Blade-element
//! strips with the azimuth-mean tangential speed, momentum inflow with a lag, the vortex ring, ground effect, an
//! external inflow (rotor-on-rotor interference), the tip-path plane with flapback and lateral flapping, an
//! articulated / gimballed hub moment, an in-plane H-force. Shaft axes: x forward in the hub plane, y right, z down.

use super::rb::{V3, clamp, sstep};
use crate::{max, or0};
use ngc_core::jsmath as m;

/// rotor.js `inflowTarget` (the same derivation as hueyfm.js's, written with a different local order: kept as it is).
pub fn inflow_target(ct: f64, lc: f64, mu: f64) -> f64 {
    let s = if ct < 0.0 { -1.0 } else { 1.0 };
    let c = ct.abs();
    let lh = (c / 2.0).sqrt() + 1e-6;
    let x = s * lc / lh;
    let mut li = lh;
    for _ in 0..6 {
        let l = x * lh + li;
        let r = (mu * mu + l * l).sqrt();
        let f = li * r - lh * lh;
        let df = r + li * l / r;
        li = max(1e-6, li - f / df);
    }
    if x < 0.0 {
        let mm = mu / lh;
        let xc = max(x, -2.0);
        let emp = lh * (1.15 - 1.125 * xc - 1.372 * xc * xc - 1.718 * m::pow(xc, 3.0) - 0.655 * m::pow(xc, 4.0));
        let wbs = if x < -2.0 { lh * (-x / 2.0 - (x * x / 4.0 - 1.0).sqrt()) } else { emp };
        let w = (1.0 - sstep(0.6, 1.5, mm)) * sstep(0.0, 0.25, -x);
        li = li + (wbs - li) * w;
    }
    s * li
}
pub fn vrs_level(ct: f64, lc: f64, mu: f64) -> f64 {
    let lh = (ct.abs() / 2.0).sqrt() + 1e-6;
    let x = -lc / lh;
    let mm = mu / lh;
    sstep(0.25, 0.6, x) * (1.0 - sstep(1.3, 2.0, x)) * (1.0 - sstep(0.5, 1.2, mm))
}

/// The rotor's parameters `P`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotorParams {
    pub r: f64,
    pub nb: f64,
    pub chord: f64,
    /// root cut-out, fraction of R
    pub root: f64,
    /// rad over the radius (- = washout)
    pub twist: f64,
    pub a: f64,
    pub cd0: f64,
    pub d2: f64,
    pub a_stall: f64,
    pub omega0: f64,
    /// +1 = counter-clockwise seen from the thrust side
    pub dir: f64,
    pub lock: f64,
    /// hinge offset fraction (`P.e || 0`)
    pub e: f64,
    /// blade first mass moment about the hinge (`P.Sb || 0`)
    pub sb: f64,
    /// hub / gimbal spring (`P.kSpring || 0`)
    pub k_spring: f64,
    /// `P.tipLoss ?? 0.97`
    pub tip_loss: Option<f64>,
    /// strips (`P.N || 8`)
    pub n: usize,
    /// induced power factor (`P.kInd ?? 1.12`)
    pub k_ind: Option<f64>,
}

/// The rotor's input for one substep (`I`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotorInput {
    pub u: f64,
    pub v: f64,
    pub w: f64,
    pub p: f64,
    pub q: f64,
    pub th75: f64,
    pub lon: f64,
    pub lat: f64,
    pub om: f64,
    /// hub height over the ground (`I.zg ?? Infinity`)
    pub zg: f64,
    /// external inflow, m/s, + = down (`I.lx || 0`)
    pub lx: f64,
    /// `I.rho ?? 1.225`
    pub rho: f64,
    /// damage factor (`I.lift ?? 1`)
    pub lift: f64,
}
impl Default for RotorInput {
    fn default() -> Self {
        RotorInput {
            u: 0.0,
            v: 0.0,
            w: 0.0,
            p: 0.0,
            q: 0.0,
            th75: 0.0,
            lon: 0.0,
            lat: 0.0,
            om: 0.0,
            zg: f64::INFINITY,
            lx: 0.0,
            rho: 1.225,
            lift: 1.0,
        }
    }
}

/// `createRotor(P)`: the disc's state and its last outputs.
#[derive(Clone, Debug, PartialEq)]
pub struct Rotor {
    pub p: RotorParams,
    pub a: f64,
    pub sigma: f64,
    pub xs: Vec<f64>,
    pub dx: f64,
    pub li: f64,
    pub tx: f64,
    pub ty: f64,
    pub t: f64,
    pub q: f64,
    pub ct: f64,
    pub cq: f64,
    pub mu: f64,
    pub lam: f64,
    pub lc: f64,
    pub stall: f64,
    pub vrs: f64,
    pub ge: f64,
    pub a_ret: f64,
    pub power: f64,
    /// force (N) and hub moment (N m) on the airframe, shaft axes
    pub f: V3,
    pub m: V3,
    /// induced velocity (m/s)
    pub vi: f64,
    /// `R._t`: the vortex-ring clock (undefined until the first ring)
    pub clock: Option<f64>,
}

impl Rotor {
    pub fn new(p: RotorParams) -> Rotor {
        let n = if p.n == 0 { 8 } else { p.n };
        let dx = (1.0 - p.root) / n as f64;
        let xs = (0..n).map(|i| p.root + (i as f64 + 0.5) * dx).collect();
        Rotor {
            a: std::f64::consts::PI * p.r * p.r,
            sigma: p.nb * p.chord / (std::f64::consts::PI * p.r),
            xs,
            dx,
            p,
            li: 0.05,
            tx: 0.0,
            ty: 0.0,
            t: 0.0,
            q: 0.0,
            ct: 0.0,
            cq: 0.0,
            mu: 0.0,
            lam: 0.0,
            lc: 0.0,
            stall: 0.0,
            vrs: 0.0,
            ge: 0.0,
            a_ret: 0.0,
            power: 0.0,
            f: [0.0; 3],
            m: [0.0; 3],
            vi: 0.0,
            clock: None,
        }
    }
    /// `reset(li)` (the JS default is 0.05).
    pub fn reset(&mut self, li: f64) {
        self.li = li;
        self.tx = 0.0;
        self.ty = 0.0;
        self.stall = 0.0;
        self.vrs = 0.0;
    }
    /// `step(h, I)`.
    pub fn step(&mut self, h: f64, inp: &RotorInput) {
        let p = self.p;
        let om = max(inp.om, 0.5);
        let vt = om * p.r;
        let rho = inp.rho;
        let k_lift = inp.lift;
        let mx = inp.u / vt;
        let my = inp.v / vt;
        let mu = m::hypot2(mx, my);
        self.mu = mu;
        let lc = -inp.w / vt + mx * self.tx + my * self.ty;
        let lx = or0(Some(inp.lx)) / vt;
        let lam = self.li + lc + lx;
        self.lc = lc;
        self.lam = lam;
        // blade-element strips
        let (mut t, mut q) = (0.0, 0.0);
        let ip = m::hypot2(inp.u, inp.v);
        let half = mu * mu / 2.0;
        let up = lam * vt;
        let th75 = inp.th75;
        let tw = p.twist;
        let b = p.tip_loss.unwrap_or(0.97);
        for &x in &self.xs {
            let ut = vt * (x * x + half).sqrt();
            let phi = m::atan2(up, ut);
            let u2 = ut * ut + up * up;
            let al = th75 + tw * (x - 0.75) - phi;
            let aa = al.abs();
            let ws = sstep(p.a_stall, p.a_stall + 0.14, aa);
            let m_adv = (vt * x + ip) / 340.0;
            let cl = (p.a * al * (1.0 - ws) + 1.1 * m::sin(2.0 * al) * ws) * k_lift;
            let sa = m::sin(al);
            let dm = max(0.0, m_adv - 0.85);
            let cd = p.cd0 + p.d2 * al * al + 1.6 * ws * (sa * sa) + 0.3 * (dm * dm);
            let qq = 0.5 * rho * p.chord * u2 * p.nb * self.dx * p.r;
            let c = m::cos(phi);
            let s = m::sin(phi);
            if x <= b {
                t += qq * (cl * c - cd * s);
            }
            q += qq * (cl * s + cd * c) * x * p.r;
        }
        // retreating-side stall
        let uret = max(0.1 * vt, vt * (0.75 - mu));
        let a_ret = th75 - m::atan2(up, uret) + max(0.0, self.tx) * 0.5;
        self.a_ret = a_ret;
        self.stall = sstep(p.a_stall, p.a_stall + 0.08, a_ret) * sstep(0.12, 0.25, mu);
        t *= 1.0 - 0.2 * self.stall;
        q *= 1.0 + 0.15 * self.stall;
        let mut ct = t / (rho * self.a * vt * vt);
        // inflow
        let lh = (ct.abs() / 2.0).sqrt() + 1e-4;
        let zr = max(inp.zg, 0.55 * p.r);
        let ge = if zr.is_finite() {
            let a = p.r / (4.0 * zr);
            let bb = mu / lh;
            a * a / (1.0 + bb * bb * 1.5)
        } else {
            0.0
        };
        self.ge = ge;
        let tgt = inflow_target(ct, lc + lx, mu) * (1.0 - ge) * p.k_ind.unwrap_or(1.12);
        let tau = clamp(0.849 / (4.0 * max(0.02, lam.abs()) * om), 0.03, 0.35);
        self.li += (tgt - self.li) * (1.0 - m::exp(-h / tau));
        self.vrs = vrs_level(ct, lc + lx, mu);
        if self.vrs > 0.05 {
            let ck = or0(self.clock) + h;
            self.clock = Some(ck);
            let k = 1.0 - self.vrs * (0.1 + 0.12 * m::sin(ck * 7.3) * m::sin(ck * 2.9 + 1.0));
            t *= k;
            ct *= k;
        }
        self.t = t;
        self.q = q;
        self.ct = ct;
        self.cq = q / (rho * self.a * vt * vt * p.r);
        self.vi = self.li * vt;
        self.power = q * om;
        // tip-path plane
        let th0 = th75 - 0.75 * tw;
        let cone = clamp(p.lock / 8.0 * (th75 - 4.0 / 3.0 * lam) * 0.8, 0.0, 0.14);
        let a1 = mu * (8.0 / 3.0 * th0 + 2.0 * tw - 2.0 * lam) / (1.0 - mu * mu / 2.0);
        let mut ttx = inp.lon;
        let mut tty = inp.lat;
        if mu > 1e-4 {
            let ux = mx / mu;
            let uy = my / mu;
            let kx = m::tan(m::atan2(mu, max(1e-4, lam.abs())) / 2.0);
            let b1 = (4.0 / 3.0 * mu * cone + kx * self.li * 1.1) / (1.0 + mu * mu / 2.0) * p.dir;
            ttx += -a1 * ux - b1 * uy;
            tty += -a1 * uy + b1 * ux;
        }
        let tf = 16.0 / (p.lock * om);
        ttx += tf * inp.q - p.dir * inp.p / om;
        tty += -tf * inp.p - p.dir * inp.q / om;
        let k = 1.0 - m::exp(-h / max(0.01, tf));
        self.tx += (clamp(ttx, -0.3, 0.3) - self.tx) * k;
        self.ty += (clamp(tty, -0.3, 0.3) - self.ty) * k;
        // loads on the airframe (shaft axes)
        let nl = m::hypot3(self.tx, self.ty, 1.0);
        self.f = [t * self.tx / nl, t * self.ty / nl, -t / nl];
        if ip > 0.1 {
            let hf = self.sigma * p.cd0 / 4.0 * mu * rho * self.a * vt * vt;
            self.f[0] -= hf * inp.u / ip;
            self.f[1] -= hf * inp.v / ip;
        }
        let k_hub = or0(Some(p.k_spring)) + p.nb / 2.0 * or0(Some(p.e)) * p.r * or0(Some(p.sb)) * om * om;
        self.m = [k_hub * self.ty, -k_hub * self.tx, p.dir * q];
    }
}
