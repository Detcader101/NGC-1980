//! game/js/units/wheeled/vehiclefm.js: wheeled vehicle dynamics (M151A2, M35A2, the 1980 civilian cars).
//!
//! Rigid body (6 DOF, Euler through the world angular momentum), a quarter car per wheel (unsprung mass, strut
//! travel, tyre spring), roll-centre jacking, tyres (tyre.rs), a drivetrain solved exactly every substep as a small
//! mixed LCP (clutch, gearbox, transfer case, sprag, differentials, brakes, rolling resistance as Coulomb rows),
//! engine, fuel, cooling, oil, electrics, air brakes, water. Ported expression by expression; the JS comments are
//! not repeated here (read vehiclefm.js beside this file).
//!
//! The JS closure state is kept: `lam_clutch` (the clutch row's impulse, carried between substeps and frames), the
//! substep and probe count, and the ground / collision query objects (`gout`, `gout2`, `cout`) that persist between
//! queries exactly as the JS objects do (an env that leaves `mu` unset leaves the last value in place).
//!
//! JS defects carried (findings/native-ground.md): the friction-scaled surface cache is keyed by surface NAME and the
//! rounded factor, so a wet surface and the dry one share a slot, and a factor that rounds to the same percent gets
//! the first one's friction (`scaled`).

use super::damage::Damage;
use super::spec::{Diff, Driven, Front, KMH, Park, Spec};
use super::tyre::{SURFACES, Surface, TyreState, TyreType, tyre, tyre_step};
use ngc_core::jsmath;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

const RHO_AIR: f64 = 1.225;
const RHO_W: f64 = 1000.0;
/// rad/s -> rpm (`60 / (2 * Math.PI)`)
pub const RPM: f64 = 60.0 / (2.0 * PI);

#[inline]
pub(crate) fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
#[inline]
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
/// JS `x || 0` for a number: NaN and zeros give +0.
#[inline]
pub(crate) fn or0(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 0.0 } else { x }
}

/// vehiclefm.js `table`: piecewise-linear [[x, y], ...].
pub fn table(pts: &[[f64; 2]], x: f64) -> f64 {
    if x <= pts[0][0] {
        return pts[0][1];
    }
    for i in 1..pts.len() {
        if x <= pts[i][0] {
            let [x0, y0] = pts[i - 1];
            let [x1, y1] = pts[i];
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    pts[pts.len() - 1][1]
}

/// The levels of detail (`LODS`): tyre probes and the substep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lod {
    Near,
    Mid,
    Far,
}
impl Lod {
    pub fn probes(self) -> u32 {
        match self {
            Lod::Near => 9,
            Lod::Mid => 5,
            Lod::Far => 1,
        }
    }
    pub fn sub(self) -> f64 {
        match self {
            Lod::Near => 1.0 / 600.0,
            Lod::Mid => 1.0 / 480.0,
            Lod::Far => 1.0 / 240.0,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Lod::Near => "near",
            Lod::Mid => "mid",
            Lod::Far => "far",
        }
    }
}

fn probe_off(probes: u32) -> &'static [f64] {
    const P9: [f64; 8] = [0.25, -0.25, 0.5, -0.5, 0.7, -0.7, 0.87, -0.87];
    const P5: [f64; 4] = [0.5, -0.5, 0.87, -0.87];
    if probes > 5 {
        &P9
    } else if probes > 1 {
        &P5
    } else {
        &[]
    }
}

// ------------------------------------------------------------------------------------------------ small vector maths
#[inline]
fn dot(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
fn cross(a: &[f64; 3], b: &[f64; 3]) -> [f64; 3] {
    let x = a[1] * b[2] - a[2] * b[1];
    let y = a[2] * b[0] - a[0] * b[2];
    let z = a[0] * b[1] - a[1] * b[0];
    [x, y, z]
}
#[inline]
fn norm(a: &mut [f64; 3]) {
    let l = or1(jsmath::hypot3(a[0], a[1], a[2]));
    a[0] /= l;
    a[1] /= l;
    a[2] /= l;
}
/// JS `x || 1`.
#[inline]
fn or1(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 1.0 } else { x }
}
/// quaternion [x, y, z, w] -> rotation matrix columns (body axes in world): R[0..2] = X, R[3..5] = Y, R[6..8] = Z
pub fn q_to_r(q: &[f64; 4]) -> [f64; 9] {
    let [x, y, z, w] = *q;
    let (xx, yy, zz, xy, xz, yz, wx, wy, wz) = (x * x, y * y, z * z, x * y, x * z, y * z, w * x, w * y, w * z);
    [
        1.0 - 2.0 * (yy + zz),
        2.0 * (xy + wz),
        2.0 * (xz - wy),
        2.0 * (xy - wz),
        1.0 - 2.0 * (xx + zz),
        2.0 * (yz + wx),
        2.0 * (xz + wy),
        2.0 * (yz - wx),
        1.0 - 2.0 * (xx + yy),
    ]
}
/// body -> world
#[inline]
pub fn bw(r: &[f64; 9], b: &[f64; 3]) -> [f64; 3] {
    [
        r[0] * b[0] + r[3] * b[1] + r[6] * b[2],
        r[1] * b[0] + r[4] * b[1] + r[7] * b[2],
        r[2] * b[0] + r[5] * b[1] + r[8] * b[2],
    ]
}
/// world -> body
#[inline]
pub fn wb(r: &[f64; 9], w: &[f64; 3]) -> [f64; 3] {
    let (x, y, z) = (w[0], w[1], w[2]);
    [r[0] * x + r[1] * y + r[2] * z, r[3] * x + r[4] * y + r[5] * z, r[6] * x + r[7] * y + r[8] * z]
}

// ------------------------------------------------------------------------------------------------ the drivetrain solver
const MAXR: usize = 24;

/// The drivetrain solver (`createSolver`): shafts with inertia joined by bounded linear velocity constraints.
#[derive(Clone, Debug)]
pub struct Solver {
    pub n: usize,
    pub inv_i: Vec<f64>,
    pub w: Vec<f64>,
    pub nr: usize,
    idx: [usize; MAXR * 3],
    c: [f64; MAXR * 3],
    cnt: [usize; MAXR],
    lo: [f64; MAXR],
    hi: [f64; MAXR],
    pub lam: [f64; MAXR],
    st: [i8; MAXR],
    a: Vec<f64>,
    b: [f64; MAXR],
    m: Vec<f64>,
    map: [usize; MAXR],
    x: [f64; MAXR],
}

impl Solver {
    pub fn new(n: usize) -> Solver {
        Solver {
            n,
            inv_i: vec![0.0; n],
            w: vec![0.0; n],
            nr: 0,
            idx: [0; MAXR * 3],
            c: [0.0; MAXR * 3],
            cnt: [0; MAXR],
            lo: [0.0; MAXR],
            hi: [0.0; MAXR],
            lam: [0.0; MAXR],
            st: [0; MAXR],
            a: vec![0.0; MAXR * MAXR],
            b: [0.0; MAXR],
            m: vec![0.0; MAXR * (MAXR + 1)],
            map: [0; MAXR],
            x: [0.0; MAXR],
        }
    }
    pub fn clear(&mut self) {
        self.nr = 0;
    }
    /// a row: pairs (node, coeff) (1..3; a negative node = none), bounds; returns the row index
    #[allow(clippy::too_many_arguments)]
    pub fn row(&mut self, a: i32, ca: f64, b: i32, cb: f64, c: i32, cc: f64, lo: f64, hi: f64) -> usize {
        let r = self.nr;
        self.nr += 1;
        let o = r * 3;
        self.idx[o] = a as usize;
        self.c[o] = ca;
        let mut k = 1;
        if b >= 0 {
            self.idx[o + 1] = b as usize;
            self.c[o + 1] = cb;
            k = 2;
        }
        if c >= 0 {
            self.idx[o + 2] = c as usize;
            self.c[o + 2] = cc;
            k = 3;
        }
        self.cnt[r] = k;
        self.lo[r] = lo;
        self.hi[r] = hi;
        r
    }
    pub fn solve(&mut self) {
        let nr = self.nr;
        if nr == 0 {
            return;
        }
        for i in 0..nr {
            let mut v = 0.0;
            let oi = i * 3;
            for k in 0..self.cnt[i] {
                v += self.c[oi + k] * self.w[self.idx[oi + k]];
            }
            self.b[i] = -v;
            for j in 0..=i {
                let mut a = 0.0;
                let oj = j * 3;
                for k in 0..self.cnt[i] {
                    for l in 0..self.cnt[j] {
                        if self.idx[oi + k] == self.idx[oj + l] {
                            a += self.c[oi + k] * self.c[oj + l] * self.inv_i[self.idx[oi + k]];
                        }
                    }
                }
                self.a[i * MAXR + j] = a;
                self.a[j * MAXR + i] = a;
            }
            self.a[i * MAXR + i] += 1e-9;
            self.st[i] = 0;
        }
        for _it in 0..12 {
            let mut nf = 0;
            for i in 0..nr {
                if self.st[i] == 0 {
                    self.map[nf] = i;
                    nf += 1;
                } else {
                    self.lam[i] = if self.st[i] < 0 { self.lo[i] } else { self.hi[i] };
                }
            }
            let wd = nf + 1;
            for a in 0..nf {
                let i = self.map[a];
                let mut rhs = self.b[i];
                for j in 0..nr {
                    if self.st[j] != 0 {
                        rhs -= self.a[i * MAXR + j] * self.lam[j];
                    }
                }
                for c in 0..nf {
                    self.m[a * wd + c] = self.a[i * MAXR + self.map[c]];
                }
                self.m[a * wd + nf] = rhs;
            }
            let m = &mut self.m;
            for col in 0..nf {
                let mut p = col;
                let mut best = m[col * wd + col].abs();
                for r in col + 1..nf {
                    let v = m[r * wd + col].abs();
                    if v > best {
                        best = v;
                        p = r;
                    }
                }
                if p != col {
                    for c in col..wd {
                        m.swap(col * wd + c, p * wd + c);
                    }
                }
                let d = or_eps(m[col * wd + col]);
                for r in col + 1..nf {
                    let f = m[r * wd + col] / d;
                    if f != 0.0 && !f.is_nan() {
                        for c in col..wd {
                            m[r * wd + c] -= f * m[col * wd + c];
                        }
                    }
                }
            }
            for r in (0..nf).rev() {
                let mut s = m[r * wd + nf];
                for c in r + 1..nf {
                    s -= m[r * wd + c] * self.x[c];
                }
                self.x[r] = s / or_eps(m[r * wd + r]);
            }
            for a in 0..nf {
                self.lam[self.map[a]] = self.x[a];
            }
            let mut changed = false;
            let mut worst: i32 = -1;
            let mut wv = 0.0;
            for i in 0..nr {
                if self.st[i] == 0 {
                    let v = if self.lam[i] > self.hi[i] {
                        self.lam[i] - self.hi[i]
                    } else if self.lam[i] < self.lo[i] {
                        self.lo[i] - self.lam[i]
                    } else {
                        0.0
                    };
                    if v > wv {
                        wv = v;
                        worst = i as i32;
                    }
                }
            }
            if worst >= 0 {
                let w = worst as usize;
                self.st[w] = if self.lam[w] > self.hi[w] { 1 } else { -1 };
                changed = true;
            } else {
                for i in 0..nr {
                    if self.st[i] != 0 {
                        let mut r = -self.b[i];
                        for j in 0..nr {
                            r += self.a[i * MAXR + j] * self.lam[j];
                        }
                        if (self.st[i] > 0 && r > 1e-7) || (self.st[i] < 0 && r < -1e-7) {
                            self.st[i] = 0;
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for i in 0..nr {
            let oi = i * 3;
            let l = self.lam[i];
            for k in 0..self.cnt[i] {
                let n = self.idx[oi + k];
                self.w[n] += self.c[oi + k] * l * self.inv_i[n];
            }
        }
    }
}
/// JS `x || 1e-12`.
#[inline]
fn or_eps(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 1e-12 } else { x }
}

// ------------------------------------------------------------------------------------------------ spec preparation
/// What `prepareSpec` derives per wheel (`P.wk[i]`).
#[derive(Clone, Debug, PartialEq)]
pub struct WheelK {
    pub k: f64,
    pub travel: f64,
    pub s0: f64,
    pub s_free: f64,
    pub cb: f64,
    pub cr: f64,
    pub kbs: f64,
    pub cbs: f64,
    pub mu: f64,
    pub kt: f64,
    pub ct: f64,
    pub pen_max: f64,
    pub pen0: f64,
    pub t: TyreType,
    pub r: f64,
    pub y_top: f64,
    pub arb: f64,
}

/// `spec._prep`.
#[derive(Clone, Debug, PartialEq)]
pub struct Prep {
    pub axle_load: Vec<f64>,
    pub wheel_load: Vec<f64>,
    pub wk: Vec<WheelK>,
    pub m_uns: f64,
    pub cg_s: [f64; 3],
    pub i: [f64; 3],
    pub n_nodes: usize,
}

/// vehiclefm.js `prepareSpec`.
pub fn prepare_spec(spec: &Spec) -> Prep {
    let g = 9.81;
    let m = spec.mass;
    let cg = spec.cg;
    // axle groups in the order their keys first appear (a JS Map)
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, a) in spec.axles.iter().enumerate() {
        let k = match a.bogie {
            Some(b) => b.to_string(),
            None => format!("a{i}"),
        };
        match groups.iter_mut().find(|(kk, _)| *kk == k) {
            Some((_, v)) => v.push(i),
            None => groups.push((k, vec![i])),
        }
    }
    struct G {
        ax: Vec<usize>,
        z: f64,
    }
    let gs: Vec<G> = groups
        .into_iter()
        .map(|(_, ax)| {
            let mut s = 0.0;
            for &i in &ax {
                s += spec.axles[i].z;
            }
            let z = s / ax.len() as f64;
            G { ax, z }
        })
        .collect();
    let mut loads = vec![0.0; spec.axles.len()];
    assert!(gs.len() == 2, "vehiclefm: need two axle groups");
    let (f, r) = if gs[0].z < gs[1].z { (&gs[0], &gs[1]) } else { (&gs[1], &gs[0]) };
    let l = r.z - f.z;
    let lf = m * g * (r.z - cg[2]) / l;
    let lr = m * g - lf;
    for &i in &f.ax {
        loads[i] = lf / f.ax.len() as f64;
    }
    for &i in &r.ax {
        loads[i] = lr / r.ax.len() as f64;
    }
    let wheel_load: Vec<f64> = spec.wheels.iter().map(|w| loads[w.axle] / 2.0).collect();
    let wk: Vec<WheelK> = spec
        .wheels
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let a = &spec.axles[w.axle];
            let single = tyre(w.tyre);
            let t = if w.dual {
                TyreType { kz: single.kz * 2.0, fz0: single.fz0 * 2.0, i: single.i * 2.0, w: single.w * 2.0, ..single }
            } else {
                single
            };
            let mu = a.unsprung.unwrap_or(m * (if a.solid { 0.045 } else { 0.035 }));
            let msp = jsmath::max(0.2 * wheel_load[i] / g, wheel_load[i] / g - mu);
            let k = a.k.unwrap_or(msp * jsmath::pow(2.0 * PI * a.freq, 2.0));
            let travel = a.bump + a.droop;
            let s0 = a.bump;
            let s_free = s0 + msp * g / k;
            let c_crit = 2.0 * (k * msp).sqrt();
            let kbs = k * 6.0;
            let kt = t.kz;
            let pen0 = wheel_load[i] / kt;
            WheelK {
                k,
                travel,
                s0,
                s_free,
                cb: a.zeta[0] * c_crit,
                cr: a.zeta[1] * c_crit,
                kbs,
                cbs: 2.0 * 0.3 * (kbs * mu).sqrt(),
                mu,
                kt,
                ct: 2.0 * 0.12 * (kt * mu).sqrt(),
                pen_max: 0.6 * t.r * 0.42,
                pen0,
                t,
                r: t.r,
                y_top: t.r - pen0 + a.bump,
                arb: a.arb.unwrap_or(0.0),
            }
        })
        .collect();
    let mut m_uns = 0.0;
    for k in &wk {
        m_uns += k.mu;
    }
    let mb = m - m_uns;
    let mut cs = [cg[0] * m, cg[1] * m, cg[2] * m];
    for (i, w) in spec.wheels.iter().enumerate() {
        cs[0] -= wk[i].mu * w.x;
        cs[1] -= wk[i].mu * (wk[i].r - wk[i].pen0);
        cs[2] -= wk[i].mu * w.z;
    }
    let cg_s = [cs[0] / mb, cs[1] / mb, cs[2] / mb];
    let [bl, bw_, bh] = spec.dims.box_;
    let inertia = spec.inertia.unwrap_or([
        m / 12.0 * (bl * bl + bh * bh) * 0.82,
        m / 12.0 * (bl * bl + bw_ * bw_) * 0.85,
        m / 12.0 * (bw_ * bw_ + bh * bh) * 0.85,
    ]);
    Prep { axle_load: loads, wheel_load, wk, m_uns, cg_s, i: inertia, n_nodes: 4 + spec.wheels.len() }
}

// ------------------------------------------------------------------------------------------------ surfaces in the sim
thread_local! {
    // vehiclefm.js `_wetCache` (keyed by the surface object: only the table's surfaces reach it, so by index) and
    // `_muCache` (keyed by `s.name + ':' + Math.round(k * 100)`). Module state in the JS, shared by every sim of the
    // process; here per thread (each test runs on its own thread, like a fresh Node process).
    static MU_CACHE: RefCell<HashMap<String, Surface>> = RefCell::new(HashMap::new());
}

/// vehiclefm.js `WET_OF`: a wet version of a surface (mud stays mud, hard surfaces get the wet friction).
pub fn wet_of(s: &Surface) -> Surface {
    Surface { mu: jsmath::min(s.mu, if s.name == "tarmac" || s.name == "deck" { 0.6 } else { s.mu * 0.8 }), ..*s }
}

/// vehiclefm.js `SCALED`: a surface with its friction scaled by the ground query's mu.
/// JS DEFECT CARRIED: the cache key is the surface's NAME and the rounded percentage, so (1) a wet surface and the dry
/// one of the same name share an entry (whichever came first wins), (2) a factor that rounds to the same percent as an
/// earlier one gets the earlier one's friction.
pub fn scaled(s: &Surface, k: f64) -> Surface {
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    if !(k > 0.0) || k == 1.0 {
        return *s;
    }
    let key = format!("{}:{}", s.name, ngc_core::jsutil::js_num_str(jsmath::round(k * 100.0)));
    MU_CACHE.with(|c| *c.borrow_mut().entry(key).or_insert(Surface { mu: s.mu * k, ..*s }))
}

/// Empty the friction-scaled surface cache (a fresh JS module state).
pub fn reset_surface_caches() {
    MU_CACHE.with(|c| c.borrow_mut().clear());
}

// ------------------------------------------------------------------------------------------------ the environment
/// `env.ground`'s output object. It persists in the sim between queries (`gout`, `gout2`): fields an env does not
/// write keep their last value, as on the JS object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundOut {
    pub h: f64,
    pub nx: f64,
    pub ny: f64,
    pub nz: f64,
    /// a tyre.rs surface index (an env with names maps them with `surf_of_name`)
    pub surf: usize,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    /// the grip multiplier; `None` = undefined (`?? 1`)
    pub mu: Option<f64>,
}
impl Default for GroundOut {
    fn default() -> Self {
        GroundOut { h: 0.0, nx: 0.0, ny: 1.0, nz: 0.0, surf: 0, vx: 0.0, vy: 0.0, vz: 0.0, mu: None }
    }
}

/// What `env.collide` reports for a contact.
#[derive(Clone, Debug, PartialEq)]
pub struct CollideOut {
    pub depth: f64,
    pub nx: f64,
    pub ny: f64,
    pub nz: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    /// `None` = undefined (`?? 0.4`)
    pub mu: Option<f64>,
    pub id: Option<String>,
}
impl Default for CollideOut {
    fn default() -> Self {
        CollideOut { depth: 0.0, nx: 0.0, ny: 1.0, nz: 0.0, vx: 0.0, vy: 0.0, vz: 0.0, mu: Some(0.5), id: None }
    }
}

/// The host's world as the sim sees it (`env`). Defaults are the JS's for an env without the field.
pub trait Env {
    /// `env.g ?? 9.81`
    fn g(&self) -> f64 {
        9.81
    }
    fn ground(&mut self, x: f64, z: f64, out: &mut GroundOut);
    /// `!!env.water`
    fn has_water(&self) -> bool {
        false
    }
    /// `env.water(x, z)`; none = -Infinity (also for `undefined`)
    fn water(&mut self, _x: f64, _z: f64) -> f64 {
        f64::NEG_INFINITY
    }
    /// `!!env.collide`
    fn has_collide(&self) -> bool {
        false
    }
    /// `env.collide(x, y, z, r, out)`: fill `out` and return true for a contact (the JS returns the object or null).
    fn collide(&mut self, _x: f64, _y: f64, _z: f64, _r: f64, _out: &mut CollideOut) -> bool {
        false
    }
    fn wind(&self) -> Option<[f64; 3]> {
        None
    }
    /// `env.ambient ?? 24`
    fn ambient(&self) -> f64 {
        24.0
    }
}

// ------------------------------------------------------------------------------------------------ events and dice
/// A value in an event payload.
#[derive(Clone, Debug, PartialEq)]
pub enum EvVal {
    Num(f64),
    Str(String),
    Vec3([f64; 3]),
    Bool(bool),
    Null,
}

/// `{ e, ...x }`: an event name and its payload in the JS's key order.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub e: &'static str,
    pub x: Vec<(&'static str, EvVal)>,
}
impl Event {
    pub fn num(&self, k: &str) -> Option<f64> {
        self.x
            .iter()
            .find_map(|(kk, v)| if *kk == k { if let EvVal::Num(n) = v { Some(*n) } else { None } } else { None })
    }
    pub fn vec3(&self, k: &str) -> Option<[f64; 3]> {
        self.x
            .iter()
            .find_map(|(kk, v)| if *kk == k { if let EvVal::Vec3(n) = v { Some(*n) } else { None } } else { None })
    }
}

/// The dice (`Math.random` in the JS): shared by the sim (misfires) and its damage model.
pub type Rnd = Rc<RefCell<dyn FnMut() -> f64>>;

/// A seeded stand-in for `Math.random` (mulberry32).
pub fn seeded_rnd(seed: u32) -> Rnd {
    let mut g = ngc_core::rng::Mulberry32::new(seed);
    Rc::new(RefCell::new(move || g.next_f64()))
}

// ------------------------------------------------------------------------------------------------ controls
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    H,
    L,
    N,
}
impl Range {
    pub fn name(self) -> &'static str {
        match self {
            Range::H => "H",
            Range::L => "L",
            Range::N => "N",
        }
    }
}

/// The controls (`ctl`). `None` / defaults are the JS's for a missing field.
#[derive(Clone, Debug, PartialEq)]
pub struct Ctl {
    pub throttle: f64,
    pub brake: f64,
    /// `ctl.clutch ?? 0` (NaN stands for undefined: `?? 0` turns it into 0)
    pub clutch: Option<f64>,
    pub steer: f64,
    pub handbrake: f64,
    /// `ctl.gear | 0`
    pub gear: f64,
    /// `ctl.range || 'H'`
    pub range: Option<Range>,
    pub fwd: bool,
    pub lock: bool,
    /// `ctl.ignition !== false`
    pub ignition: bool,
    pub starter: bool,
    pub horn: bool,
    pub kit: bool,
}
impl Default for Ctl {
    fn default() -> Self {
        Ctl {
            throttle: 0.0,
            brake: 0.0,
            clutch: None,
            steer: 0.0,
            handbrake: 0.0,
            gear: 0.0,
            range: None,
            fwd: false,
            lock: false,
            ignition: true,
            starter: false,
            horn: false,
            kit: false,
        }
    }
}

// ------------------------------------------------------------------------------------------------ the sim's state
#[derive(Clone, Debug, PartialEq)]
pub struct Wheel {
    pub id: &'static str,
    pub i: usize,
    pub ts: TyreState,
    pub s: f64,
    pub sv: f64,
    pub pen_prev: f64,
    pub n: f64,
    pub contact: bool,
    pub was_contact: bool,
    pub fz: f64,
    pub fs: f64,
    pub fd: f64,
    pub fbx: f64,
    pub fjack: f64,
    pub steer: f64,
    pub spin: f64,
    pub omega: f64,
    pub surf: usize,
    pub mu_scale: f64,
    pub camber: f64,
    /// the contact point (`W.cx`, `W.cy`, `W.cz`)
    pub cx: f64,
    pub cy: f64,
    pub cz: f64,
    pub vx: f64,
    pub vy: f64,
    pub r: f64,
    pub r_eff: f64,
    pub slide: f64,
    pub sink_vis: f64,
    pub air: bool,
    pub depth_w: f64,
    pub brake_t: f64,
    /// the hardpoint (`W.Hx`...)
    pub hx: f64,
    pub hy: f64,
    pub hz: f64,
    /// the wheel centre (`W.Cx`, `W.Cy`, `W.Cz`)
    pub wcx: f64,
    pub wcy: f64,
    pub wcz: f64,
    pub pt: bool,
    pub nx: f64,
    pub ny: f64,
    pub nz: f64,
    pub gvx: f64,
    pub gvy: f64,
    pub gvz: f64,
    /// NaN until the first contact (undefined in the JS)
    pub toe: f64,
    pub tq: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineState {
    pub rpm: f64,
    pub running: bool,
    pub thr: f64,
    pub tq: f64,
    pub tq_ind: f64,
    pub power: f64,
    pub fuel_flow: f64,
    pub boost: f64,
    pub temp: f64,
    pub oil_p: f64,
    pub starter: bool,
    pub crank: f64,
    pub misfire: f64,
    pub wet: f64,
    pub smoke: f64,
    pub seized: bool,
    pub hydrolock: bool,
    pub load: f64,
    pub governed: bool,
    /// NaN = undefined (never reset by `reset`)
    pub run_t: f64,
    /// NaN = undefined (set by the first substep)
    pub fric: f64,
}

/// `S.mods`: what the damage model does to the sim.
#[derive(Clone, Debug, PartialEq)]
pub struct Mods {
    pub power: f64,
    pub seized: bool,
    pub brake: f64,
    /// `mods.steer ?? 1`
    pub steer: Option<f64>,
    /// `mods.pull || 0`
    pub pull: f64,
    /// `mods.drive ?? 1`
    pub drive: Option<f64>,
}

/// One wheeled vehicle (`createVehicleSim`).
pub struct VehicleSim {
    pub spec: Rc<Spec>,
    pub prep: Rc<Prep>,
    pub pos: [f64; 3],
    pub q: [f64; 4],
    pub vel: [f64; 3],
    pub w: [f64; 3],
    pub l: [f64; 3],
    pub cgw: [f64; 3],
    pub cgb: [f64; 3],
    pub mass_now: f64,
    pub inertia: [f64; 3],
    pub load_kg: f64,
    pub wheels: Vec<Wheel>,
    pub solver: Solver,
    pub gear: i32,
    pub range: Range,
    pub fwd: bool,
    pub lock: bool,
    pub clutch_eng: f64,
    pub shift_t: f64,
    pub eng: EngineState,
    pub fuel_l: f64,
    pub air_psi: f64,
    pub battery: f64,
    pub gen_on: bool,
    pub volts: f64,
    pub amps: f64,
    pub speed: f64,
    pub kmh: f64,
    pub slip_max: f64,
    pub yaw_rate: f64,
    pub lat_g: f64,
    pub lon_g: f64,
    pub up: [f64; 3],
    pub fwdv: [f64; 3],
    pub roll: f64,
    pub pitch: f64,
    pub heading: f64,
    pub in_water: f64,
    pub depth: f64,
    pub hull_contact: f64,
    pub odometer: f64,
    pub trip_fuel: f64,
    pub on_ground: bool,
    pub upside_down: bool,
    pub contact_force: f64,
    pub events: Vec<Event>,
    pub between: Vec<Event>,
    pub in_step: bool,
    pub dmg: Option<Box<Damage>>,
    pub mods: Mods,
    pub acc: [f64; 3],
    /// `S._t`: simulated time (substeps)
    pub t: f64,
    pub ev_cool: HashMap<&'static str, f64>,
    pub kit: bool,
    pub horn: bool,
    pub lights: bool,
    pub last_ctl: Option<Ctl>,
    /// NaN = undefined (set by the first substep)
    pub clutch_tq: f64,
    /// `null` when the vehicle has no sprag row (and undefined before the first substep: also None)
    pub sprag_tq: Option<f64>,
    pub last_up: f64,
    /// `S._lastBrake || 0`
    pub last_brake: f64,
    /// `S._wetBrakes` (undefined at first: 0 behaves the same)
    pub wet_brakes: f64,
    pub lod: Option<Lod>,
    // closure state
    pub sub_dt: f64,
    pub probes: u32,
    pub steer_c: f64,
    pub throttle_cmd: f64,
    pub lam_clutch: f64,
    pub gout: GroundOut,
    pub gout2: GroundOut,
    pub cout: CollideOut,
    pub rnd: Rnd,
}

/// `createVehicleSim(spec, opts)` options.
#[derive(Clone, Debug, Default)]
pub struct SimOpts {
    pub sub: Option<f64>,
    pub probes: Option<u32>,
}

impl VehicleSim {
    /// `createVehicleSim(spec, opts)`; `rnd` stands for `Math.random`.
    pub fn new(spec: Rc<Spec>, opts: SimOpts, rnd: Rnd) -> VehicleSim {
        let prep = Rc::new(prepare_spec(&spec));
        let wheels = spec
            .wheels
            .iter()
            .enumerate()
            .map(|(i, w)| Wheel {
                id: w.id,
                i,
                ts: TyreState::default(),
                s: prep.wk[i].s0,
                sv: 0.0,
                pen_prev: 0.0,
                n: 0.0,
                contact: false,
                was_contact: false,
                fz: 0.0,
                fs: 0.0,
                fd: 0.0,
                fbx: 0.0,
                fjack: 0.0,
                steer: 0.0,
                spin: 0.0,
                omega: 0.0,
                surf: 0,
                mu_scale: 1.0,
                camber: 0.0,
                cx: 0.0,
                cy: 0.0,
                cz: 0.0,
                vx: 0.0,
                vy: 0.0,
                r: prep.wk[i].r,
                r_eff: prep.wk[i].r,
                slide: 0.0,
                sink_vis: 0.0,
                air: true,
                depth_w: 0.0,
                brake_t: 0.0,
                hx: 0.0,
                hy: 0.0,
                hz: 0.0,
                wcx: 0.0,
                wcy: 0.0,
                wcz: 0.0,
                pt: false,
                nx: 0.0,
                ny: 0.0,
                nz: 0.0,
                gvx: 0.0,
                gvy: 0.0,
                gvz: 0.0,
                toe: f64::NAN,
                tq: 0.0,
            })
            .collect();
        let mut s = VehicleSim {
            pos: [0.0; 3],
            q: [0.0, 0.0, 0.0, 1.0],
            vel: [0.0; 3],
            w: [0.0; 3],
            l: [0.0; 3],
            cgw: [0.0; 3],
            cgb: prep.cg_s,
            mass_now: spec.mass,
            inertia: prep.i,
            load_kg: 0.0,
            wheels,
            solver: Solver::new(prep.n_nodes),
            gear: 0,
            range: Range::H,
            fwd: false,
            lock: false,
            clutch_eng: 1.0,
            shift_t: 0.0,
            eng: EngineState {
                rpm: 0.0,
                running: false,
                thr: 0.0,
                tq: 0.0,
                tq_ind: 0.0,
                power: 0.0,
                fuel_flow: 0.0,
                boost: 0.0,
                temp: 20.0,
                oil_p: 0.0,
                starter: false,
                crank: 0.0,
                misfire: 0.0,
                wet: 0.0,
                smoke: 0.0,
                seized: false,
                hydrolock: false,
                load: 0.0,
                governed: false,
                run_t: f64::NAN,
                fric: f64::NAN,
            },
            fuel_l: spec.fuel_capacity,
            air_psi: 0.0,
            battery: 1.0,
            gen_on: false,
            volts: spec.volts.unwrap_or(12.0),
            amps: 0.0,
            speed: 0.0,
            kmh: 0.0,
            slip_max: 0.0,
            yaw_rate: 0.0,
            lat_g: 0.0,
            lon_g: 0.0,
            up: [0.0, 1.0, 0.0],
            fwdv: [0.0, 0.0, -1.0],
            roll: 0.0,
            pitch: 0.0,
            heading: 0.0,
            in_water: 0.0,
            depth: 0.0,
            hull_contact: 0.0,
            odometer: 0.0,
            trip_fuel: 0.0,
            on_ground: false,
            upside_down: false,
            contact_force: 0.0,
            events: Vec::new(),
            between: Vec::new(),
            in_step: false,
            dmg: None,
            mods: Mods { power: 1.0, seized: false, brake: 1.0, steer: None, pull: 0.0, drive: None },
            acc: [0.0; 3],
            t: 0.0,
            ev_cool: HashMap::new(),
            kit: false,
            horn: false,
            lights: false,
            last_ctl: None,
            clutch_tq: f64::NAN,
            sprag_tq: None,
            last_up: 1.0,
            last_brake: 0.0,
            wet_brakes: 0.0,
            lod: None,
            sub_dt: opts.sub.filter(|v| *v != 0.0 && !v.is_nan()).unwrap_or(1.0 / 600.0),
            probes: opts.probes.unwrap_or(9),
            steer_c: 0.0,
            throttle_cmd: 0.0,
            lam_clutch: 0.0,
            gout: GroundOut::default(),
            gout2: GroundOut::default(),
            cout: CollideOut::default(),
            rnd,
            spec,
            prep,
        };
        s.reset([0.0, 0.0, 0.0], 0.0, &ResetOpts::default());
        s
    }

    pub fn rpm(&self) -> f64 {
        self.eng.rpm
    }
    pub fn mass(&self) -> f64 {
        self.mass_now
    }

    fn rnd(&self) -> f64 {
        (self.rnd.borrow_mut())()
    }

    /// `S.ev(e, x, cool)`: raise an event (cooldown per name; between steps it waits for the next step).
    pub fn ev(&mut self, e: &'static str, x: Option<Vec<(&'static str, EvVal)>>, cool: f64) {
        if cool != 0.0 && !cool.is_nan() {
            let t = or0(self.ev_cool.get(e).copied().unwrap_or(0.0));
            if self.t < t {
                return;
            }
            self.ev_cool.insert(e, self.t + cool);
        }
        let has_x = x.is_some();
        let ev = Event { e, x: x.unwrap_or_default() };
        if self.in_step {
            self.events.push(ev.clone());
        } else {
            self.between.push(ev.clone());
        }
        if self.between.len() > 64 {
            self.between.remove(0);
        }
        if let Some(mut d) = self.dmg.take() {
            d.on_event(self, &ev, has_x);
            self.dmg = Some(d);
        }
    }

    /// Run `f` with the damage model and the sim (the damage model is taken out of the sim meanwhile; what it raises
    /// reaches the sim's event list, and the sim's own `onEvent` call is skipped for it: none of the damage model's
    /// events is one `onEvent` acts on).
    pub fn with_dmg<R>(&mut self, f: impl FnOnce(&mut Damage, &mut VehicleSim) -> R) -> Option<R> {
        let mut d = self.dmg.take()?;
        let r = f(&mut d, self);
        self.dmg = Some(d);
        Some(r)
    }

    pub fn update_pose(&mut self) {
        let r = q_to_r(&self.q);
        let a = bw(&r, &self.cgb);
        self.pos = [self.cgw[0] - a[0], self.cgw[1] - a[1], self.cgw[2] - a[2]];
        self.up = [r[3], r[4], r[5]];
        self.fwdv = [-r[6], -r[7], -r[8]];
        self.speed = dot(&self.vel, &self.fwdv);
        self.kmh = self.speed * KMH;
        self.heading = jsmath::atan2(self.fwdv[0], -self.fwdv[2]);
        self.pitch = jsmath::asin(clamp(self.fwdv[1], -1.0, 1.0));
        self.roll = jsmath::atan2(r[1], r[4]);
        self.yaw_rate = dot(&self.w, &self.up);
        self.upside_down = self.up[1] < -0.1;
    }

    /// `reset(pos, yaw, o)`: model origin at pos, heading yaw (rad, three's y rotation: + = turn left).
    pub fn reset(&mut self, pos: [f64; 3], yaw: f64, o: &ResetOpts) {
        self.q = [0.0, jsmath::sin(yaw / 2.0), 0.0, jsmath::cos(yaw / 2.0)];
        self.pos = pos;
        let r = q_to_r(&self.q);
        let a = bw(&r, &self.cgb);
        self.cgw = [pos[0] + a[0], pos[1] + a[1], pos[2] + a[2]];
        self.vel = [0.0; 3];
        self.w = [0.0; 3];
        self.l = [0.0; 3];
        for v in self.solver.w.iter_mut() {
            *v = 0.0;
        }
        self.events.clear();
        self.between.clear();
        for wh in self.wheels.iter_mut() {
            let k = &self.prep.wk[wh.i];
            wh.s = k.s0;
            wh.sv = 0.0;
            wh.pen_prev = k.pen0;
            wh.ts = TyreState::default();
            wh.contact = false;
            wh.was_contact = false;
            wh.fbx = 0.0;
            wh.omega = 0.0;
        }
        let e = &self.spec.engine;
        let run = o.running != Some(false);
        self.eng.rpm = if run { e.idle } else { 0.0 };
        self.eng.running = run;
        self.eng.thr = 0.0;
        self.eng.temp = o.temp.unwrap_or(if run { 82.0 } else { 20.0 });
        self.eng.boost = 0.0;
        self.eng.crank = 0.0;
        self.eng.misfire = 0.0;
        self.eng.wet = 0.0;
        self.eng.seized = false;
        self.eng.hydrolock = false;
        self.eng.smoke = 0.0;
        self.solver.w[0] = self.eng.rpm / RPM;
        self.gear = o.gear.unwrap_or(0);
        self.range = Range::H;
        self.fwd = o.fwd;
        self.fuel_l = o.fuel.unwrap_or(self.spec.fuel_capacity);
        self.air_psi = match &self.spec.brakes.air {
            Some(a) if run => a.max,
            _ => 0.0,
        };
        self.clutch_eng = 1.0;
        self.on_ground = false;
        self.upside_down = false;
        self.odometer = 0.0;
        self.trip_fuel = 0.0;
        self.last_up = 1.0;
        self.update_pose();
    }

    /// `placeOnGround(env)`: after reset(), sit the vehicle on the ground under it, at rest on its springs.
    pub fn place_on_ground(&mut self, env: &mut dyn Env) {
        let mut g = GroundOut { h: 0.0, nx: 0.0, ny: 1.0, nz: 0.0, ..GroundOut::default() };
        let yaw = self.heading;
        let c = jsmath::cos(yaw);
        let s = jsmath::sin(yaw);
        let (mut hf, mut hr, mut hl, mut hrr, mut nf, mut nr, mut nl, mut nrr, mut sum) =
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let spec = self.spec.clone();
        let zs: Vec<f64> = spec.wheels.iter().map(|w| w.z).collect();
        let zmin = zs.iter().fold(f64::INFINITY, |a, &b| jsmath::min(a, b));
        let zmax = zs.iter().fold(f64::NEG_INFINITY, |a, &b| jsmath::max(a, b));
        let z_mid = (zmin + zmax) / 2.0;
        for w in &spec.wheels {
            let wx = self.pos[0] + w.x * c - w.z * s;
            let wz = self.pos[2] + w.x * s + w.z * c;
            env.ground(wx, wz, &mut g);
            sum += g.h;
            if w.z < z_mid {
                hf += g.h;
                nf += 1.0;
            } else {
                hr += g.h;
                nr += 1.0;
            }
            if w.x < 0.0 {
                hl += g.h;
                nl += 1.0;
            } else {
                hrr += g.h;
                nrr += 1.0;
            }
        }
        let (zf, zr) = (zmin, zmax);
        let xl = spec.wheels.iter().fold(f64::INFINITY, |a, w| jsmath::min(a, w.x));
        let xr = spec.wheels.iter().fold(f64::NEG_INFINITY, |a, w| jsmath::max(a, w.x));
        let pitch = jsmath::atan2(hf / nf - hr / nr, zr - zf);
        let roll = jsmath::atan2(hl / nl - hrr / nrr, xr - xl);
        let y = sum / spec.wheels.len() as f64;
        let cy = jsmath::cos(yaw / 2.0);
        let sy = jsmath::sin(-yaw / 2.0);
        let cp = jsmath::cos(pitch / 2.0);
        let sp = jsmath::sin(pitch / 2.0);
        let cr = jsmath::cos(-roll / 2.0);
        let sr = jsmath::sin(-roll / 2.0);
        let qy = [0.0, sy, 0.0, cy];
        let qx = [sp, 0.0, 0.0, cp];
        let qz = [0.0, 0.0, sr, cr];
        let mul = |a: [f64; 4], b: [f64; 4]| -> [f64; 4] {
            [
                a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
                a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
                a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
                a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
            ]
        };
        self.q = mul(mul(qy, qx), qz);
        let r = q_to_r(&self.q);
        let a = bw(&r, &self.cgb);
        self.cgw = [self.pos[0] + a[0], y + a[1], self.pos[2] + a[2]];
        self.vel = [0.0; 3];
        self.w = [0.0; 3];
        self.l = [0.0; 3];
        self.update_pose();
    }

    /// `setLoad(items)`: payload (kg at a model-frame point, box size); recomputes mass, CG and inertia.
    pub fn set_load(&mut self, items: &[LoadItem]) {
        let m0 = self.spec.mass - self.prep.m_uns;
        let c0 = self.prep.cg_s;
        let mut m = m0;
        let (mut cx, mut cy, mut cz) = (c0[0] * m0, c0[1] * m0, c0[2] * m0);
        for it in items {
            m += it.kg;
            cx += it.at[0] * it.kg;
            cy += it.at[1] * it.kg;
            cz += it.at[2] * it.kg;
        }
        let ncg = [cx / m, cy / m, cz / m];
        let mut ii = self.prep.i;
        let p2 = |x: f64| jsmath::pow(x, 2.0);
        ii[0] += m0 * (p2(c0[1] - ncg[1]) + p2(c0[2] - ncg[2]));
        ii[1] += m0 * (p2(c0[0] - ncg[0]) + p2(c0[2] - ncg[2]));
        ii[2] += m0 * (p2(c0[0] - ncg[0]) + p2(c0[1] - ncg[1]));
        for it in items {
            let d = [it.at[0] - ncg[0], it.at[1] - ncg[1], it.at[2] - ncg[2]];
            let sz = it.size.unwrap_or([0.5, 0.5, 0.5]);
            ii[0] += it.kg * (p2(d[1]) + p2(d[2]) + (p2(sz[1]) + p2(sz[2])) / 12.0);
            ii[1] += it.kg * (p2(d[0]) + p2(d[2]) + (p2(sz[0]) + p2(sz[2])) / 12.0);
            ii[2] += it.kg * (p2(d[0]) + p2(d[1]) + (p2(sz[0]) + p2(sz[1])) / 12.0);
        }
        let r = q_to_r(&self.q);
        let a = bw(&r, &self.cgb);
        let (ox, oy, oz) = (self.cgw[0] - a[0], self.cgw[1] - a[1], self.cgw[2] - a[2]);
        self.cgb = ncg;
        self.mass_now = m + self.prep.m_uns;
        self.inertia = ii;
        self.load_kg = m - m0;
        self.l_from_w_now();
        let a = bw(&r, &self.cgb);
        self.cgw = [ox + a[0], oy + a[1], oz + a[2]];
    }

    /// `worldPoint(p)`: the world position of a model-frame point.
    pub fn world_point(&self, p: &[f64; 3]) -> [f64; 3] {
        let r = q_to_r(&self.q);
        let o = bw(&r, p);
        [o[0] + self.pos[0], o[1] + self.pos[1], o[2] + self.pos[2]]
    }

    /// `pointVel(p)`: the world velocity of a model-frame point.
    pub fn point_vel(&self, p: &[f64; 3]) -> [f64; 3] {
        let r = q_to_r(&self.q);
        let t = [p[0] - self.cgb[0], p[1] - self.cgb[1], p[2] - self.cgb[2]];
        let a = bw(&r, &t);
        let o = cross(&self.w, &a);
        [o[0] + self.vel[0], o[1] + self.vel[1], o[2] + self.vel[2]]
    }

    /// `impulse(at, J)`: push the body (N s at a world point).
    pub fn impulse(&mut self, at: &[f64; 3], j: &[f64; 3]) {
        let mb = self.mass_now - self.prep.m_uns;
        self.vel[0] += j[0] / mb;
        self.vel[1] += j[1] / mb;
        self.vel[2] += j[2] / mb;
        let a = [at[0] - self.cgw[0], at[1] - self.cgw[1], at[2] - self.cgw[2]];
        let b = cross(&a, j);
        self.l[0] += b[0];
        self.l[1] += b[1];
        self.l[2] += b[2];
        let r = q_to_r(&self.q);
        self.w_from_l(&r);
    }

    /// `transport(dx, dy, dz, dyaw)`: kinematic carry by a moving deck.
    pub fn transport(&mut self, dx: f64, dy: f64, dz: f64, dyaw: f64) {
        if dyaw != 0.0 && !dyaw.is_nan() {
            let c = jsmath::cos(dyaw);
            let s = jsmath::sin(dyaw);
            let (ox, oz) = (self.pos[0], self.pos[2]);
            let rot = |v: &mut [f64; 3]| {
                let (x, z) = (v[0], v[2]);
                v[0] = x * c + z * s;
                v[2] = -x * s + z * c;
            };
            let rx = self.cgw[0] - ox;
            let rz = self.cgw[2] - oz;
            self.cgw[0] = ox + rx * c + rz * s;
            self.cgw[2] = oz - rx * s + rz * c;
            rot(&mut self.vel);
            rot(&mut self.w);
            rot(&mut self.l);
            let h = dyaw / 2.0;
            let qy = [0.0, jsmath::sin(h), 0.0, jsmath::cos(h)];
            let q = self.q;
            let x = qy[3] * q[0] + qy[1] * q[2];
            let y = qy[3] * q[1] + qy[1] * q[3];
            let z = qy[3] * q[2] - qy[1] * q[0];
            let w = qy[3] * q[3] - qy[1] * q[1];
            self.q = [x, y, z, w];
        }
        self.cgw[0] += dx;
        self.cgw[1] += dy;
        self.cgw[2] += dz;
        self.update_pose();
    }

    /// `launch(v, gear)`: start already rolling at v m/s, shafts consistent with the drivetrain in `gear`.
    pub fn launch(&mut self, v: f64, gear: f64) {
        let f = self.fwdv;
        self.vel = [f[0] * v, f[1] * v, f[2] * v];
        let (mut wr, mut wf) = (0.0, 0.0);
        for wh in self.wheels.iter_mut() {
            let om = v / wh.r;
            wh.omega = om;
            self.solver.w[4 + wh.i] = om;
        }
        for a in &self.spec.axles {
            if a.driven == Some(Driven::R) {
                wr = a.final_ * v / self.wheels[a.wheels[0]].r;
            } else if a.driven == Some(Driven::F) {
                wf = a.final_ * v / self.wheels[a.wheels[0]].r;
            }
        }
        self.solver.w[2] = wr;
        self.solver.w[3] = wf;
        self.solver.w[1] = or1(self.spec.transfer.high) * wr;
        self.gear = jsmath::to_int32(gear);
        self.solver.w[0] = if gear > 0.0 {
            self.spec.gearbox.ratios[(gear - 1.0) as usize] * self.solver.w[1]
        } else {
            jsmath::max(self.solver.w[0], self.spec.engine.idle / RPM)
        };
        self.eng.rpm = self.solver.w[0] * RPM;
        self.eng.running = true;
        self.update_pose();
    }

    /// `setLod(l)`.
    pub fn set_lod(&mut self, l: Lod) {
        self.sub_dt = l.sub();
        self.probes = l.probes();
        self.lod = Some(l);
    }

    /// `step(dt, ctl, env)`: one frame (substeps of at most `sub_dt`); returns the events.
    pub fn step(&mut self, dt: f64, ctl: &Ctl, env: &mut dyn Env) -> &[Event] {
        self.events.clear();
        let between = std::mem::take(&mut self.between);
        self.events.extend(between);
        self.in_step = true;
        self.last_ctl = Some(ctl.clone());
        let dt = jsmath::min(dt, 0.1);
        let n = jsmath::max(1.0, (dt / self.sub_dt - 1e-6).ceil());
        let h = dt / n;
        self.frame_controls(dt, ctl);
        let mut i = 0.0;
        while i < n {
            self.sub(h, ctl, env);
            i += 1.0;
        }
        self.systems(dt, ctl, env);
        self.update_pose();
        self.in_step = false;
        &self.events
    }

    // ---------------------------------------------------------------------------------------------- per-frame controls
    fn frame_controls(&mut self, _dt: f64, ctl: &Ctl) {
        let spec = self.spec.clone();
        let gb = &spec.gearbox;
        let want = clamp(jsmath::to_int32(ctl.gear) as f64, -1.0, gb.ratios.len() as f64) as i32;
        if want != self.gear {
            let clutch_down = or_nan0(ctl.clutch) > 0.7;
            let mut ok = clutch_down || want == 0;
            if ok && want != 0 {
                let syn = want > 0 && gb.synchro[(want - 1) as usize];
                let w_out = self.solver.w[1];
                if !syn && w_out.abs() > 0.6 && want != 0 {
                    ok = false;
                    self.ev("grind", Some(vec![("gear", EvVal::Num(want as f64))]), 0.4);
                }
                if want < 0 && self.speed > 1.5 {
                    ok = false;
                    self.ev("grind", Some(vec![("gear", EvVal::Num(want as f64))]), 0.4);
                }
                if want > 0 && self.speed < -1.5 {
                    ok = false;
                    self.ev("grind", Some(vec![("gear", EvVal::Num(want as f64))]), 0.4);
                }
            }
            if ok {
                self.gear = want;
                self.shift_t = 0.25;
            }
        }
        if spec.transfer.low.is_some_and(|v| v != 0.0) {
            let r = ctl.range.unwrap_or(Range::H);
            if r != self.range && (self.speed.abs() < 1.5 || or_nan0(ctl.clutch) > 0.7) {
                self.range = r;
            }
        }
        self.fwd = if spec.transfer.front == Front::PartTime { ctl.fwd } else { spec.transfer.front == Front::Full };
        self.lock = ctl.lock;
        self.kit = ctl.kit && spec.water.kit;
        self.steer_c =
            clamp(clamp(or0(ctl.steer), -1.0, 1.0) * self.mods.steer.unwrap_or(1.0) + or0(self.mods.pull), -1.0, 1.0)
                * spec.steer_max;
        let zr = spec.steer_zref;
        let steer_c = self.steer_c;
        let ack_k = spec.steer_ackermann.unwrap_or(0.9);
        for wh in self.wheels.iter_mut() {
            let ws = &spec.wheels[wh.i];
            if !ws.steer {
                wh.steer = 0.0;
                continue;
            }
            let lw = zr - ws.z;
            if steer_c.abs() < 1e-4 {
                wh.steer = 0.0;
                continue;
            }
            let r0 = lw / jsmath::tan(steer_c.abs());
            let sgn = jsmath::sign(steer_c);
            let ack = jsmath::atan(lw / (r0 - sgn * ws.x)) * sgn;
            wh.steer = lerp(steer_c, ack, ack_k);
        }
        self.horn = ctl.horn;
        self.throttle_cmd = clamp(or0(ctl.throttle), 0.0, 1.0);
    }

    // ---------------------------------------------------------------------------------------------- engine torque
    fn engine_torque(&mut self, h: f64, ctl: &Ctl) -> f64 {
        let spec = self.spec.clone();
        let e_spec = &spec.engine;
        let w = self.solver.w[0];
        let rpm = jsmath::max(0.0, w * RPM);
        self.eng.rpm = rpm;
        let ign = ctl.ignition;
        let fuel_ok = self.fuel_l > 0.05;
        let power_mod = self.mods.power;
        self.eng.starter =
            ctl.starter && !self.eng.running && self.battery > 0.05 && !self.eng.seized && !self.eng.hydrolock;
        let mut t_start = 0.0;
        if self.eng.starter {
            t_start = e_spec.starter.torque
                * jsmath::max(0.0, 1.0 - rpm / e_spec.starter.rpm)
                * jsmath::min(1.0, self.battery * 2.0);
            self.eng.crank += h;
        } else {
            self.eng.crank = 0.0;
        }
        if !self.eng.running
            && self.eng.starter
            && ign
            && fuel_ok
            && rpm > e_spec.starter.catch
            && self.eng.crank > e_spec.starter.crank_time.unwrap_or(0.4)
            && !self.eng.seized
            && !self.eng.hydrolock
            && self.eng.wet < 0.8
        {
            self.eng.running = true;
            self.eng.run_t = 0.0;
            self.ev("start", None, 0.0);
        }
        if self.eng.running {
            self.eng.run_t = or0(self.eng.run_t) + h;
        }
        let stalled = rpm < e_spec.stall && (self.eng.run_t > 0.8 || rpm < e_spec.stall * 0.45);
        let drowned = self.eng.wet >= 0.95;
        if self.eng.running && (!ign || !fuel_ok || self.eng.seized || self.eng.hydrolock || stalled || drowned) {
            self.eng.running = false;
            let name = if self.eng.hydrolock {
                "hydrolock"
            } else if self.eng.seized {
                "seized"
            } else if !fuel_ok {
                "outOfFuel"
            } else if !ign {
                "engineOff"
            } else if drowned {
                "drowned"
            } else {
                "stall"
            };
            self.ev(name, None, 0.0);
        }
        let mut thr = self.throttle_cmd;
        if self.eng.running {
            let idle_thr = clamp(
                e_spec.idle_thr + e_spec.idle_gain * (e_spec.idle - rpm) / e_spec.idle,
                0.0,
                if or0(self.eng.run_t) < 1.5 && rpm < e_spec.idle * 0.9 { 1.0 } else { e_spec.idle_max },
            );
            thr = jsmath::max(thr, idle_thr);
            if let Some(gov) = e_spec.governor {
                let gv = clamp((gov[1] - rpm) / (gov[1] - gov[0]), 0.0, 1.0);
                self.eng.governed = gv < 0.99;
                thr = jsmath::min(thr, gv);
            } else if rpm > e_spec.redline {
                thr = 0.0;
            }
            if self.eng.misfire > 0.0 && self.rnd() < self.eng.misfire * 0.5 {
                thr *= 0.2;
            }
        } else {
            thr = 0.0;
        }
        self.eng.thr = thr;
        if let Some(tb) = &e_spec.turbo {
            let tgt = clamp((rpm - tb.rpm0) / (tb.rpm1 - tb.rpm0), 0.0, 1.0) * clamp(thr * 1.2, 0.0, 1.0);
            self.eng.boost += (tgt - self.eng.boost) * jsmath::min(1.0, h / tb.lag);
        }
        let mut full = table(&e_spec.curve, rpm) * e_spec.installed.unwrap_or(1.0);
        if let Some(tb) = &e_spec.turbo {
            full *= lerp(tb.na, 1.0, self.eng.boost);
        }
        let fric = e_spec.fric[0] + e_spec.fric[1] * rpm / 1000.0 + e_spec.fric[2] * jsmath::pow(rpm / 1000.0, 2.0);
        let t_ind = if self.eng.running { thr * (full + fric) * power_mod } else { 0.0 };
        self.eng.tq_ind = t_ind;
        self.eng.fric = fric;
        self.eng.smoke = if e_spec.diesel {
            clamp(thr - self.eng.boost * 0.9 - 0.2, 0.0, 1.0) * (if rpm > 600.0 { 1.0 } else { 0.0 })
        } else {
            0.0
        };
        t_ind + t_start
    }

    // ---------------------------------------------------------------------------------------------- substep
    fn sub(&mut self, h: f64, ctl: &Ctl, env: &mut dyn Env) {
        let spec = self.spec.clone();
        let prep = self.prep.clone();
        self.t += h;
        let g = env.g();
        let m = self.mass_now - prep.m_uns;
        let cg = self.cgb;
        let r = q_to_r(&self.q);
        let mut f = [0.0, -m * g, 0.0];
        let mut tq = [0.0; 3];
        let xa = [r[0], r[1], r[2]];
        let ya = [r[3], r[4], r[5]];
        let za = [r[6], r[7], r[8]];
        let cgw = self.cgw;
        let add_f = |f: &mut [f64; 3], tq: &mut [f64; 3], fx: f64, fy: f64, fz: f64, px: f64, py: f64, pz: f64| {
            f[0] += fx;
            f[1] += fy;
            f[2] += fz;
            let rx = px - cgw[0];
            let ry = py - cgw[1];
            let rz = pz - cgw[2];
            tq[0] += ry * fz - rz * fy;
            tq[1] += rz * fx - rx * fz;
            tq[2] += rx * fy - ry * fx;
        };
        let (vel, wv) = (self.vel, self.w);
        let vel_at = |px: f64, py: f64, pz: f64| -> [f64; 3] {
            let rx = px - cgw[0];
            let ry = py - cgw[1];
            let rz = pz - cgw[2];
            [vel[0] + wv[1] * rz - wv[2] * ry, vel[1] + wv[2] * rx - wv[0] * rz, vel[2] + wv[0] * ry - wv[1] * rx]
        };
        let has_water = env.has_water();
        let brake_scale = self.mods.brake
            * (if let Some(_air) = &spec.brakes.air { clamp((self.air_psi - 15.0) / 55.0, 0.0, 1.0) } else { 1.0 });
        let ax = self.acc[0] * ya[0] + self.acc[1] * ya[1] + self.acc[2] * ya[2];
        let mut on_g = 0;
        let probe_set = if self.probes > 1 { probe_off(self.probes) } else { &[] };
        // ---------------- suspension: a quarter car per wheel
        for wi in 0..self.wheels.len() {
            let ws = &spec.wheels[wi];
            let k = &prep.wk[wi];
            let wh = &mut self.wheels[wi];
            wh.was_contact = wh.contact;
            let b = bw(&r, &[ws.x - cg[0], k.y_top - cg[1], ws.z - cg[2]]);
            let hx = cgw[0] + b[0];
            let hy = cgw[1] + b[1];
            let hz = cgw[2] + b[2];
            let s = wh.s;
            let cx = hx - ya[0] * s;
            let cy = hy - ya[1] * s;
            let cz = hz - ya[2] * s;
            wh.hx = hx;
            wh.hy = hy;
            wh.hz = hz;
            wh.wcx = cx;
            wh.wcy = cy;
            wh.wcz = cz;
            let flat = wh.ts.flat;
            let rr = k.r * (1.0 - 0.22 * flat) - wh.ts.sink;
            wh.r_eff = rr;
            let sx = cx - ya[0] * rr;
            let sz = cz - ya[2] * rr;
            env.ground(sx, sz, &mut self.gout);
            let gout = self.gout;
            let mut n_ = [gout.nx, gout.ny, gout.nz];
            let mut pen = rr - (n_[0] * (cx - sx) + n_[1] * (cy - gout.h) + n_[2] * (cz - sz));
            let mut surf = gout.surf;
            let mut gvx = or0(gout.vx);
            let mut gvy = or0(gout.vy);
            let mut gvz = or0(gout.vz);
            let mut pt = false;
            let mut mu = gout.mu.unwrap_or(1.0);
            if self.probes > 1 && pen > -0.3 {
                let hxx = -za[0];
                let hzz = -za[2];
                let hl = or1(jsmath::hypot2(hxx, hzz));
                let fx = hxx / hl;
                let fz = hzz / hl;
                for &po in probe_set {
                    let off = po * rr;
                    let px = sx + fx * off;
                    let pz = sz + fz * off;
                    env.ground(px, pz, &mut self.gout2);
                    let g2 = self.gout2;
                    let dx = cx - px;
                    let dy = cy - g2.h;
                    let dz = cz - pz;
                    let d = or1(jsmath::hypot3(dx, dy, dz));
                    let pp = rr - d;
                    if pp > pen + 0.002 && dy > 0.0 {
                        pen = pp;
                        pt = true;
                        surf = g2.surf;
                        mu = g2.mu.unwrap_or(1.0);
                        gvx = or0(g2.vx);
                        gvy = or0(g2.vy);
                        gvz = or0(g2.vz);
                        n_ = [dx / d, dy / d, dz / d];
                        if g2.ny * n_[1] + g2.nx * n_[0] + g2.nz * n_[2] > 0.995 {
                            n_ = [g2.nx, g2.ny, g2.nz];
                        }
                    }
                }
            }
            wh.surf = surf;
            wh.mu_scale = mu;
            if pen > 0.0 {
                let v_max = jsmath::hypot3(self.vel[0], self.vel[1], self.vel[2])
                    + jsmath::hypot3(self.w[0], self.w[1], self.w[2]) * 3.0
                    + wh.sv.abs()
                    + 1.0;
                pen = jsmath::min(pen, jsmath::max(0.0, or0(wh.pen_prev)) + v_max * h + 0.004);
            }
            wh.contact = pen > 0.0;
            let mut nn = 0.0;
            if wh.contact {
                let pen_dot = if wh.was_contact { clamp((pen - wh.pen_prev) / h, -4.0, 4.0) } else { 0.0 };
                let kt = k.kt * (1.0 - 0.75 * flat);
                let bott = k.pen_max * (1.0 - 0.6 * flat);
                nn = kt * pen + k.ct * pen_dot + (if pen > bott { kt * 6.0 * (pen - bott) } else { 0.0 });
                if pen_dot < 0.0 && n_[1] < 0.94 {
                    nn *= 1.0 - 0.65 * clamp((0.94 - n_[1]) / 0.3, 0.0, 1.0);
                }
                nn = clamp(nn, 0.0, prep.wheel_load[wi] * 15.0);
                on_g += 1;
            }
            wh.pen_prev = if pen > 0.0 { pen } else { 0.0 };
            wh.n = nn;
            wh.pt = pt;
            wh.nx = n_[0];
            wh.ny = n_[1];
            wh.nz = n_[2];
            wh.gvx = gvx;
            wh.gvy = gvy;
            wh.gvz = gvz;
            let rc = rr - jsmath::max(0.0, pen);
            wh.cx = cx - n_[0] * rc;
            wh.cy = cy - n_[1] * rc;
            wh.cz = cz - n_[2] * rc;
            wh.air = !wh.contact;
            let sv = wh.sv;
            let mut fs = jsmath::max(0.0, k.k * (k.s_free - s));
            let mut fd = -(if sv < 0.0 { k.cb } else { k.cr }) * sv;
            if s < 0.025 {
                fs += k.kbs * (0.025 - s) + (if s < 0.0 { k.kbs * 2.0 * -s } else { 0.0 });
                if sv < 0.0 {
                    fd += k.cbs * -sv;
                }
            }
            if s > k.travel {
                fs -= k.kbs * (s - k.travel);
                if sv > 0.0 {
                    fd -= k.cbs * sv;
                }
            }
            wh.fs = fs;
            wh.fd = fd;
            let (wcx, wcy, wcz) = (wh.cx, wh.cy, wh.cz);
            let depth_w = if has_water { jsmath::max(0.0, env.water(wcx, wcz) - wcy) } else { 0.0 };
            self.wheels[wi].depth_w = depth_w;
        }
        self.on_ground = on_g > 0;
        // anti-roll bars, the walking bogie, the roll-centre link forces
        for a in &spec.axles {
            let [li, ri] = a.wheels;
            if let Some(arb) = a.arb.filter(|v| *v != 0.0 && !v.is_nan()) {
                let d = self.wheels[ri].s - self.wheels[li].s;
                self.wheels[li].fs += arb * d;
                self.wheels[ri].fs -= arb * d;
            }
        }
        for &[i, j] in &spec.bogie_pairs {
            let f2 = (self.wheels[i].fs + self.wheels[j].fs) / 2.0;
            self.wheels[i].fs = f2;
            self.wheels[j].fs = f2;
        }
        for a in &spec.axles {
            let [li, ri] = a.wheels;
            let half = (spec.wheels[ri].x - spec.wheels[li].x).abs() / 2.0;
            let (lfbx, rfbx) = (self.wheels[li].fbx, self.wheels[ri].fbx);
            for wi in [li, ri] {
                let wh = &mut self.wheels[wi];
                if !wh.contact {
                    wh.fjack = 0.0;
                    continue;
                }
                let side = jsmath::sign(spec.wheels[wi].x);
                let hrc = jsmath::max(0.0, a.rc - (prep.wk[wi].y_top - wh.s - wh.r_eff));
                wh.fjack =
                    if a.solid { -side * (lfbx + rfbx) * hrc / (2.0 * half) } else { -side * wh.fbx * hrc / half };
            }
        }
        // ---------------- tyres, body forces, wheel travel
        for wi in 0..self.wheels.len() {
            let ws = &spec.wheels[wi];
            let k = &prep.wk[wi];
            let a = &spec.axles[ws.axle];
            let node = 4 + wi;
            let wh = &mut self.wheels[wi];
            wh.omega = self.solver.w[node];
            let fb = wh.fs + wh.fd + wh.fjack;
            add_f(&mut f, &mut tq, ya[0] * fb, ya[1] * fb, ya[2] * fb, wh.wcx, wh.wcy, wh.wcz);
            let mut gy_ = 0.0;
            if !wh.contact {
                wh.ts.fx = 0.0;
                wh.ts.fy = 0.0;
                wh.fbx *= 0.9;
                wh.fz = 0.0;
                wh.slide = 0.0;
                wh.tq = 0.0;
            } else {
                let fz = wh.n;
                wh.fz = fz;
                let n_ = [wh.nx, wh.ny, wh.nz];
                let toe = match a.toe_gain {
                    Some(tg) if tg != 0.0 && !tg.is_nan() => jsmath::sign(ws.x) * tg * (wh.s - k.s0),
                    _ => 0.0,
                };
                wh.toe = toe;
                let sd = jsmath::sin(wh.steer + toe);
                let cd = jsmath::cos(wh.steer + toe);
                let f_ = [xa[0] * sd - za[0] * cd, xa[1] * sd - za[1] * cd, xa[2] * sd - za[2] * cd];
                let fnn = dot(&f_, &n_);
                let mut ex = [f_[0] - n_[0] * fnn, f_[1] - n_[1] * fnn, f_[2] - n_[2] * fnn];
                norm(&mut ex);
                let ey = cross(&ex, &n_);
                let mut v = vel_at(wh.cx, wh.cy, wh.cz);
                v[0] -= wh.gvx;
                v[1] -= wh.gvy;
                v[2] -= wh.gvz;
                let vx = dot(&v, &ex);
                let vy = dot(&v, &ey);
                wh.vx = vx;
                wh.vy = vy;
                let mut gam = 0.0;
                if !a.solid {
                    let side = jsmath::sign(ws.x);
                    let gb = a.camber0.unwrap_or(0.0) + a.camber_gain.unwrap_or(0.0) * (wh.s - k.s0);
                    let cg_ = jsmath::cos(gb);
                    let sg = jsmath::sin(gb) * side;
                    let t_ = [ya[0] * cg_ + xa[0] * sg, ya[1] * cg_ + xa[1] * sg, ya[2] * cg_ + xa[2] * sg];
                    gam = jsmath::asin(clamp(dot(&t_, &ey), -1.0, 1.0));
                }
                wh.camber = gam;
                let surf = SURFACES.get(wh.surf).copied().unwrap_or(SURFACES[0]);
                let base = if wh.depth_w > 0.05 { wet_of(&surf) } else { surf };
                let sf = scaled(&base, wh.mu_scale);
                tyre_step(&k.t, &mut wh.ts, &sf, fz, vx, vy, wh.omega * wh.r_eff, gam, h);
                let (fx, fy) = (wh.ts.fx, wh.ts.fy);
                wh.slide = wh.ts.slide;
                let mut gx = n_[0] * fz + fx * ex[0] + fy * ey[0];
                let mut gy = n_[1] * fz + fx * ex[1] + fy * ey[1];
                let mut gz = n_[2] * fz + fx * ex[2] + fy * ey[2];
                if wh.ts.bull > 0.0 {
                    let fbb = -wh.ts.bull * fz * jsmath::max(-1.0, jsmath::min(1.0, vx / 0.3));
                    gx += fbb * ex[0];
                    gy += fbb * ex[1];
                    gz += fbb * ex[2];
                }
                gy_ = gx * ya[0] + gy * ya[1] + gz * ya[2];
                add_f(&mut f, &mut tq, gx - ya[0] * gy_, gy - ya[1] * gy_, gz - ya[2] * gy_, wh.cx, wh.cy, wh.cz);
                wh.fbx = (fx * ex[0] + fy * ey[0]) * xa[0]
                    + (fx * ex[1] + fy * ey[1]) * xa[1]
                    + (fx * ex[2] + fy * ey[2]) * xa[2];
                wh.tq = -fx * wh.r_eff;
                if wh.depth_w > 0.05 {
                    let dv = jsmath::min(1.0, wh.depth_w / (2.0 * k.r));
                    let area = 2.0 * k.r * k.t.w * dv * 0.9;
                    let sp = jsmath::hypot2(v[0], v[2]);
                    if sp > 0.05 {
                        let ff = 0.5 * RHO_W * 1.0 * area * sp;
                        add_f(&mut f, &mut tq, -ff * v[0], 0.0, -ff * v[2], wh.cx, wh.cy + 0.3, wh.cz);
                    }
                }
            }
            let acc = (fb - gy_) / k.mu + ax;
            wh.sv += acc * h;
            wh.s += wh.sv * h;
            if wh.s < -0.15 {
                wh.s = -0.15;
                if wh.sv < 0.0 {
                    wh.sv = 0.0;
                }
            }
            if wh.s > k.travel + 0.04 {
                wh.s = k.travel + 0.04;
                if wh.sv > 0.0 {
                    wh.sv = 0.0;
                }
            }
        }
        // ---------------- drivetrain (one exact solve per substep)
        let t_e = self.engine_torque(h, ctl);
        let e_spec = &spec.engine;
        let dr = &spec.drive;
        let gb = &spec.gearbox;
        let tc = &spec.transfer;
        self.solver.inv_i[0] = 1.0 / e_spec.inertia;
        self.solver.inv_i[1] = 1.0 / dr.gb_i;
        self.solver.inv_i[2] = 1.0 / dr.prop_i;
        self.solver.inv_i[3] = 1.0 / dr.prop_i;
        for wi in 0..self.wheels.len() {
            self.solver.inv_i[4 + wi] = 1.0 / prep.wk[wi].t.i;
        }
        self.solver.w[0] += t_e * h / e_spec.inertia;
        for wi in 0..self.wheels.len() {
            self.solver.w[4 + wi] += or0(self.wheels[wi].tq) * h / prep.wk[wi].t.i;
        }
        self.solver.clear();
        let fe = if self.eng.seized || self.eng.hydrolock { f64::INFINITY } else { self.eng.fric * h };
        self.solver.row(0, 1.0, -1, 0.0, -1, 0.0, -fe, fe);
        let ped = clamp(or_nan0(ctl.clutch), 0.0, 1.0);
        self.clutch_eng = clamp((1.0 - ped - 0.08) / 0.62, 0.0, 1.0) * self.mods.drive.unwrap_or(1.0);
        let mut r_c: i64 = -1;
        if self.gear != 0 {
            let ratio = if self.gear < 0 { -gb.reverse } else { gb.ratios[(self.gear - 1) as usize] };
            let cap = e_spec.clutch_cap * jsmath::pow(self.clutch_eng, 1.5) * h;
            if cap > 0.0 {
                r_c = self.solver.row(0, 1.0, 1, -ratio, -1, 0.0, -cap, cap) as i64;
            }
        }
        let rng = match self.range {
            Range::L => tc.low.unwrap_or(0.0),
            Range::N => 0.0,
            Range::H => tc.high,
        };
        let mut r_t: i64 = -1;
        if rng != 0.0 && !rng.is_nan() {
            self.solver.row(1, 1.0, 2, -rng, -1, 0.0, f64::NEG_INFINITY, f64::INFINITY);
            if tc.front == Front::Sprag {
                if self.range == Range::L || self.fwd {
                    self.solver.row(1, 1.0, 3, -rng, -1, 0.0, f64::NEG_INFINITY, f64::INFINITY);
                } else {
                    r_t = self.solver.row(3, rng * dr.sprag_lead.unwrap_or(1.0), 1, -1.0, -1, 0.0, 0.0, f64::INFINITY)
                        as i64;
                }
            } else if tc.front == Front::Full
                || (tc.front == Front::PartTime && (self.fwd || (self.range == Range::L && tc.low_locks)))
            {
                self.solver.row(1, 1.0, 3, -rng, -1, 0.0, f64::NEG_INFINITY, f64::INFINITY);
            }
        }
        let t_loss = dr.loss.unwrap_or(0.08)
            * (self.lam_clutch / h).abs()
            * (if self.gear != 0 {
                if self.gear < 0 { gb.reverse } else { gb.ratios[(self.gear - 1) as usize] }
            } else {
                0.0
            })
            .abs()
            + dr.spin_loss;
        self.solver.row(1, 1.0, -1, 0.0, -1, 0.0, -t_loss * h, t_loss * h);
        for a in &spec.axles {
            let Some(drv) = a.driven else { continue };
            let [li, ri] = a.wheels;
            let prop = if drv == Driven::F { 3 } else { 2 };
            self.solver.row(
                4 + li as i32,
                0.5 * a.final_,
                4 + ri as i32,
                0.5 * a.final_,
                prop,
                -1.0,
                f64::NEG_INFINITY,
                f64::INFINITY,
            );
            if a.diff == Some(Diff::Locked) || (a.diff == Some(Diff::Lockable) && self.lock) {
                self.solver.row(4 + li as i32, 1.0, 4 + ri as i32, -1.0, -1, 0.0, f64::NEG_INFINITY, f64::INFINITY);
            }
        }
        let brk = clamp(or0(ctl.brake), 0.0, 1.0) * brake_scale;
        let hb = clamp(or0(ctl.handbrake), 0.0, 1.0);
        let wrecked = self.dmg.as_ref().is_some_and(|d| d.state.wrecked);
        for wi in 0..self.wheels.len() {
            let ws = &spec.wheels[wi];
            let wh = &mut self.wheels[wi];
            let bf = if ws.front { spec.brakes.front } else { spec.brakes.rear };
            let mut tb = brk * bf * (if wh.depth_w > 0.2 || self.wet_brakes > 0.0 { 0.5 } else { 1.0 });
            if wrecked {
                tb += bf * 0.6;
            }
            if hb != 0.0 && spec.brakes.park == Park::Rear && !ws.front {
                tb += hb * spec.brakes.park_t;
            }
            let trr = if wh.contact { wh.ts.crr * wh.fz * wh.r_eff } else { 0.5 };
            wh.brake_t = tb;
            self.solver.row(4 + wi as i32, 1.0, -1, 0.0, -1, 0.0, -(tb + trr) * h, (tb + trr) * h);
        }
        if hb != 0.0 && spec.brakes.park == Park::Prop {
            self.solver.row(2, 1.0, -1, 0.0, -1, 0.0, -hb * spec.brakes.park_t * h, hb * spec.brakes.park_t * h);
        }
        self.solver.solve();
        self.lam_clutch = if r_c >= 0 { self.solver.lam[r_c as usize] } else { 0.0 };
        self.clutch_tq = self.lam_clutch / h;
        self.sprag_tq = if r_t >= 0 { Some(self.solver.lam[r_t as usize] / h) } else { None };
        self.eng.tq = t_e - 0.0;
        self.eng.load = clamp(self.eng.thr, 0.0, 1.0);
        for wi in 0..self.wheels.len() {
            let om = self.solver.w[4 + wi];
            let wh = &mut self.wheels[wi];
            wh.omega = om;
            wh.spin = (wh.spin + wh.omega * h) % (PI * 2.0);
        }
        // ---------------- hull contacts
        let mut hull_c = 0.0;
        for p in &spec.hull {
            let b = bw(&r, &[p[0] - cg[0], p[1] - cg[1], p[2] - cg[2]]);
            let px = cgw[0] + b[0];
            let py = cgw[1] + b[1];
            let pz = cgw[2] + b[2];
            env.ground(px, pz, &mut self.gout);
            let gout = self.gout;
            let depth = (gout.h - py) * gout.ny;
            if depth <= 0.0 {
                continue;
            }
            hull_c += 1.0;
            let mut v = vel_at(px, py, pz);
            v[0] -= or0(gout.vx);
            v[1] -= or0(gout.vy);
            v[2] -= or0(gout.vz);
            let vn = v[0] * gout.nx + v[1] * gout.ny + v[2] * gout.nz;
            let kh = m * g * 12.0;
            let ch = 2.0 * 0.6 * (kh * m / 4.0).sqrt();
            let fnn = jsmath::max(0.0, kh * jsmath::min(depth, 0.2) - ch * vn);
            if vn < -3.0 {
                self.ev("scrape", Some(vec![("speed", EvVal::Num(-vn)), ("at", EvVal::Vec3([px, py, pz]))]), 0.3);
            }
            let tx = v[0] - gout.nx * vn;
            let ty = v[1] - gout.ny * vn;
            let tz = v[2] - gout.nz * vn;
            let vt = jsmath::hypot3(tx, ty, tz);
            let mu = 0.55;
            let ft = mu * fnn / jsmath::max(vt, 0.25);
            add_f(
                &mut f,
                &mut tq,
                gout.nx * fnn - tx * ft,
                gout.ny * fnn - ty * ft,
                gout.nz * fnn - tz * ft,
                px,
                py,
                pz,
            );
        }
        self.hull_contact = hull_c;
        // ---------------- obstacles (host collision)
        self.contact_force = 0.0;
        if env.has_collide() {
            for c in &spec.collide {
                let b = bw(&r, &[c[0] - cg[0], c[1] - cg[1], c[2] - cg[2]]);
                let px = cgw[0] + b[0];
                let py = cgw[1] + b[1];
                let pz = cgw[2] + b[2];
                let mut out = std::mem::take(&mut self.cout);
                let hit = env.collide(px, py, pz, c[3], &mut out);
                self.cout = out;
                #[allow(clippy::neg_cmp_op_on_partial_ord)]
                if !hit || !(self.cout.depth > 0.0) {
                    continue;
                }
                let hitv = self.cout.clone();
                let mut v = vel_at(px, py, pz);
                v[0] -= or0(hitv.vx);
                v[1] -= or0(hitv.vy);
                v[2] -= or0(hitv.vz);
                let vn = v[0] * hitv.nx + v[1] * hitv.ny + v[2] * hitv.nz;
                let kc = m * 400.0;
                let cc = 2.0 * 0.5 * (kc * m).sqrt();
                let fnn = jsmath::max(0.0, kc * jsmath::min(hitv.depth, 0.25) - cc * vn);
                if vn < -2.0 {
                    self.ev(
                        "impact",
                        Some(vec![
                            ("speed", EvVal::Num(-vn)),
                            ("at", EvVal::Vec3([px, py, pz])),
                            ("n", EvVal::Vec3([hitv.nx, hitv.ny, hitv.nz])),
                            (
                                "id",
                                match &hitv.id {
                                    Some(s) => EvVal::Str(s.clone()),
                                    None => EvVal::Null,
                                },
                            ),
                            ("local", EvVal::Vec3([c[0], c[1], c[2]])),
                        ]),
                        0.25,
                    );
                }
                let tx = v[0] - hitv.nx * vn;
                let ty = v[1] - hitv.ny * vn;
                let tz = v[2] - hitv.nz * vn;
                let vt = jsmath::hypot3(tx, ty, tz);
                let ft = hitv.mu.unwrap_or(0.4) * fnn / jsmath::max(vt, 0.3);
                add_f(
                    &mut f,
                    &mut tq,
                    hitv.nx * fnn - tx * ft,
                    hitv.ny * fnn - ty * ft,
                    hitv.nz * fnn - tz * ft,
                    px,
                    py,
                    pz,
                );
                self.contact_force += fnn;
            }
        }
        // ---------------- water: buoyancy of the (leaky) hull and drag
        self.in_water = 0.0;
        if has_water {
            let bb = &spec.water;
            let np = bb.points.len() as f64;
            for p in &bb.points {
                let b = bw(&r, &[p[0] - cg[0], p[1] - cg[1], p[2] - cg[2]]);
                let px = cgw[0] + b[0];
                let py = cgw[1] + b[1];
                let pz = cgw[2] + b[2];
                let wy = env.water(px, pz);
                #[allow(clippy::neg_cmp_op_on_partial_ord)]
                if !(wy > py) {
                    continue;
                }
                let sub_ = jsmath::min(1.0, (wy - py) / bb.hull_h);
                self.in_water = jsmath::max(self.in_water, sub_);
                let fbu = RHO_W * g * bb.vol * sub_ / np;
                let v = vel_at(px, py, pz);
                let area = bb.area * sub_ / np;
                let sp = jsmath::hypot3(v[0], v[1], v[2]);
                let fd = 0.5 * RHO_W * 1.1 * area * sp;
                add_f(&mut f, &mut tq, -fd * v[0], fbu - fd * v[1] * 2.0, -fd * v[2], px, py, pz);
            }
        }
        // ---------------- aerodynamic drag
        {
            let wind = env.wind();
            let vx = self.vel[0] - wind.map_or(0.0, |w| w[0]);
            let vy = self.vel[1] - wind.map_or(0.0, |w| w[1]);
            let vz = self.vel[2] - wind.map_or(0.0, |w| w[2]);
            let sp = jsmath::hypot3(vx, vy, vz);
            if sp > 0.1 {
                let k = 0.5 * RHO_AIR * spec.cda * sp;
                f[0] -= k * vx;
                f[1] -= k * vy;
                f[2] -= k * vz;
            }
        }
        // ---------------- integrate the body
        {
            let mt = self.mass_now;
            let gy = -g * ya[1];
            f[0] += prep.m_uns * (0.0 - gy * ya[0]);
            f[1] += prep.m_uns * (-g - gy * ya[1]);
            f[2] += prep.m_uns * (0.0 - gy * ya[2]);
            let fy = f[0] * ya[0] + f[1] * ya[1] + f[2] * ya[2];
            for c in 0..3 {
                let par = fy * ya[c];
                let acc = par / m + (f[c] - par) / mt;
                self.acc[c] = acc + (if c == 1 { g } else { 0.0 });
                self.vel[c] += acc * h;
            }
        }
        self.l[0] += tq[0] * h;
        self.l[1] += tq[1] * h;
        self.l[2] += tq[2] * h;
        self.w_from_l(&r);
        self.cgw[0] += self.vel[0] * h;
        self.cgw[1] += self.vel[1] * h;
        self.cgw[2] += self.vel[2] * h;
        let q = &mut self.q;
        let wx = self.w[0] * h * 0.5;
        let wy = self.w[1] * h * 0.5;
        let wz = self.w[2] * h * 0.5;
        let (qx, qy, qz, qw) = (q[0], q[1], q[2], q[3]);
        q[0] += wx * qw + wy * qz - wz * qy;
        q[1] += wy * qw + wz * qx - wx * qz;
        q[2] += wz * qw + wx * qy - wy * qx;
        q[3] += -wx * qx - wy * qy - wz * qz;
        let ql = jsmath::hypot4(q[0], q[1], q[2], q[3]);
        q[0] /= ql;
        q[1] /= ql;
        q[2] /= ql;
        q[3] /= ql;
        let r2 = q_to_r(&self.q);
        self.w_from_l(&r2);
        self.odometer += dot(&self.vel, &self.fwdv).abs() * h;
    }

    /// w (world) from the angular momentum and the inertia in body axes; a safety cap at 40 rad/s
    fn w_from_l(&mut self, rm: &[f64; 9]) {
        let mut b = wb(rm, &self.l);
        b[0] /= self.inertia[0];
        b[1] /= self.inertia[1];
        b[2] /= self.inertia[2];
        let wl = jsmath::hypot3(b[0], b[1], b[2]);
        if wl > 40.0 {
            let k = 40.0 / wl;
            b[0] *= k;
            b[1] *= k;
            b[2] *= k;
            self.l[0] *= k;
            self.l[1] *= k;
            self.l[2] *= k;
        }
        self.w = bw(rm, &b);
    }
    fn l_from_w(&mut self, rm: &[f64; 9]) {
        let mut b = wb(rm, &self.w);
        b[0] *= self.inertia[0];
        b[1] *= self.inertia[1];
        b[2] *= self.inertia[2];
        self.l = bw(rm, &b);
    }
    /// `S._LFromW()`: keep L consistent after w was set from outside.
    pub fn l_from_w_now(&mut self) {
        let r = q_to_r(&self.q);
        self.l_from_w(&r);
    }

    // ---------------------------------------------------------------------------------------------- slow systems (per frame)
    fn systems(&mut self, dt: f64, ctl: &Ctl, env: &mut dyn Env) {
        let spec = self.spec.clone();
        let e_spec = &spec.engine;
        let rpm = self.eng.rpm;
        let w = rpm / RPM;
        let p_ind = jsmath::max(0.0, self.eng.tq_ind) * w;
        let thr = self.eng.thr;
        let enrich = if e_spec.diesel {
            0.85 + 0.15 * clamp(thr / 0.3, 0.0, 1.0)
        } else {
            0.4 + 0.6 * clamp(thr / 0.35, 0.0, 1.0)
        };
        let eta = (e_spec.eta_ind[0] + (e_spec.eta_ind[1] - e_spec.eta_ind[0]) * clamp(thr, 0.0, 1.0)) * enrich;
        let lhv = if e_spec.diesel { 42.8e6 } else { 43.5e6 };
        let dens = if e_spec.diesel { 0.84 } else { 0.74 };
        self.eng.fuel_flow = if self.eng.running { p_ind / (eta * lhv) } else { 0.0 };
        self.eng.power = jsmath::max(0.0, self.eng.tq_ind - self.eng.fric) * w;
        let used = self.eng.fuel_flow * dt / dens;
        self.fuel_l = jsmath::max(0.0, self.fuel_l - used);
        self.trip_fuel += used;
        let amb = env.ambient();
        if let Some(c) = &spec.cooling {
            let q_in = self.eng.fuel_flow * lhv * c.heat_frac + 0.0;
            let open = clamp((self.eng.temp - c.thermostat) / 10.0 + 0.08, 0.08, 1.0);
            let air = clamp(0.25 + 0.75 * rpm / e_spec.redline + self.speed.abs() / 20.0, 0.0, 2.0);
            let lvl = match &self.dmg {
                Some(d) => d.state.coolant,
                None => 1.0,
            };
            let q_out = c.ua * (self.eng.temp - amb) * open * air * (0.15 + 0.85 * lvl) + 20.0 * (self.eng.temp - amb);
            self.eng.temp += (q_in - q_out) / (c.heat_cap * (0.4 + 0.6 * lvl)) * dt;
            if self.in_water > 0.3 {
                self.eng.temp += (amb - self.eng.temp) * 0.02 * dt;
            }
        }
        let oil = match &self.dmg {
            Some(d) => d.state.oil,
            None => 1.0,
        };
        self.eng.oil_p = if rpm > 50.0 {
            e_spec.oil_psi
                * clamp(jsmath::pow(rpm / e_spec.oil_rpm, 0.6), 0.0, 1.08)
                * clamp(oil * 1.6 - 0.1, 0.0, 1.0)
                * clamp(1.25 - (self.eng.temp - 60.0) / 160.0, 0.55, 1.2)
        } else {
            0.0
        };
        let gen_dead = self.dmg.as_ref().is_some_and(|d| d.gen_dead());
        self.gen_on = self.eng.running && rpm > e_spec.idle * 0.85 && !gen_dead;
        if self.eng.starter {
            self.battery = jsmath::max(0.0, self.battery - dt * 0.004);
        } else if self.gen_on {
            self.battery = jsmath::min(1.0, self.battery + dt * 0.002);
        }
        self.amps = if self.eng.starter {
            -150.0
        } else if self.gen_on {
            (if self.battery < 0.98 { 25.0 } else { 4.0 }) - (if self.lights { 8.0 } else { 0.0 })
        } else {
            -(if self.lights { 8.0 } else { 1.0 })
        };
        if let Some(a) = &spec.brakes.air {
            let b = clamp(or0(ctl.brake), 0.0, 1.0);
            if self.eng.running && self.air_psi < a.max {
                self.air_psi = jsmath::min(a.max, self.air_psi + a.fill * (rpm / e_spec.redline) * dt);
            }
            let db = b - or0(self.last_brake);
            if db > 0.0 {
                self.air_psi = jsmath::max(0.0, self.air_psi - db * a.use_);
            }
            self.last_brake = b;
            if self.air_psi < a.warn && self.eng.running {
                self.ev("lowAir", None, 2.0);
            }
        }
        self.wet_brakes = jsmath::max(0.0, or0(self.wet_brakes) - dt * 0.05);
        for wh in &self.wheels {
            if wh.depth_w > 0.25 {
                self.wet_brakes = 1.0;
            }
        }
        let wt = &spec.water;
        if env.has_water() {
            let intake = self.world_point(if self.kit { &wt.kit_intake } else { &wt.intake });
            let wy = env.water(intake[0], intake[2]);
            self.depth = 0.0;
            for wh in &self.wheels {
                self.depth = jsmath::max(self.depth, wh.depth_w);
            }
            if wy > intake[1] && self.eng.running {
                self.eng.hydrolock = true;
                self.ev("hydrolock", None, 0.0);
            }
            let ign = self.world_point(&wt.ignition);
            let wi = env.water(ign[0], ign[2]);
            self.eng.wet = clamp(
                self.eng.wet + (if wi > ign[1] && !wt.sealed && !self.kit { dt * 0.8 } else { -dt * 0.05 }),
                0.0,
                1.0,
            );
            self.eng.misfire = self.eng.wet;
            if self.depth > (if self.kit { wt.kit_ford } else { wt.ford }) {
                self.ev("deepWater", Some(vec![("depth", EvVal::Num(self.depth))]), 3.0);
            }
        }
        if self.up[1] < 0.35 && self.last_up >= 0.35 {
            self.ev("rollover", Some(vec![("speed", EvVal::Num(self.speed.abs()))]), 0.0);
        }
        self.last_up = self.up[1];
        self.slip_max = 0.0;
        for wh in &self.wheels {
            self.slip_max = jsmath::max(self.slip_max, wh.slide);
        }
        let r = q_to_r(&self.q);
        self.lat_g = dot(&self.acc, &[r[0], r[1], r[2]]) / 9.81;
        self.lon_g = dot(&self.acc, &self.fwdv) / 9.81;
        if let Some(mut d) = self.dmg.take() {
            d.update(self, dt, env);
            self.dmg = Some(d);
        }
        if self.horn && self.battery < 0.02 {
            self.horn = false;
        }
    }
}

/// `ctl.clutch ?? 0`.
#[inline]
fn or_nan0(x: Option<f64>) -> f64 {
    x.unwrap_or(0.0)
}

/// `reset(pos, yaw, o)` options.
#[derive(Clone, Debug, Default)]
pub struct ResetOpts {
    /// `o.running !== false`
    pub running: Option<bool>,
    pub gear: Option<i32>,
    pub fuel: Option<f64>,
    pub temp: Option<f64>,
    pub fwd: bool,
}

/// A `setLoad` item: kg at a model-frame point, an optional box size.
#[derive(Clone, Debug)]
pub struct LoadItem {
    pub kg: f64,
    pub at: [f64; 3],
    pub size: Option<[f64; 3]>,
}
