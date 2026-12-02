//! Lockheed C-130H Hercules: port of `game/js/units/air/c130fm.js` (`C130`, `aeroCoeffs`, `clmaxOf`, `slipDcl`,
//! `aStallOf`, `propForces`, `createC130Sim` with its autopilot). Four T56s driving 54H60 props (three-station blade
//! elements with momentum inflow solved by bisection), the alpha / beta control logic, condition levers, starts on
//! bleed air, NTS, autofeather; aero with slipstream lift, buffet and wing drop; tricycle gear with tandem mains; hull
//! points. World scale as the jets (4x density, real-equivalent props). Numbers and tags in the JS.
//!
//! JS defect carried: the wheel brakes' slip-anchor update (`A.slip[i] = bmax > 0 ? A.slip[i] + vlong * h : 0;`) is
//! inside the `// anti-skid ...` comment on the line before, so `slip` never builds up and the brakes hold by the
//! deadbeat term alone.

use crate::airframe::{atm, rho_at};
use crate::{from_f, max, min, or0, to_f, truthy};
use ngc_core::jsmath as m;
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use std::f64::consts::PI;

pub const KT: f64 = 1.94384;
pub const FT: f64 = 3.28084;
pub const LB: f64 = 2.20462;
pub const FPM: f64 = 196.85;
pub const INLB: f64 = 0.112985;
/// real TAS / world TAS (2.0): `Math.sqrt(ATM.RHO0 / ATM.RHO_SL)`
pub fn k_eq() -> f64 {
    (atm::RHO0 / atm::RHO_SL).sqrt()
}

/// `C130`.
pub mod spec {
    pub const SPAN: f64 = 40.41;
    pub const LENGTH: f64 = 29.79;
    pub const HEIGHT: f64 = 11.66;
    pub const S: f64 = 162.1;
    pub const B: f64 = 40.41;
    pub const C: f64 = 4.16;
    pub const EMPTY: f64 = 35600.0;
    pub const MTOW: f64 = 70307.0;
    pub const FUEL_MAX: f64 = 20500.0;
    pub const I60: [f64; 3] = [1.55e6, 1.95e6, 3.45e6];
    pub const ENG_X: [f64; 4] = [-10.18, -5.08, 5.08, 10.18];
    pub const ENG_Y: f64 = 1.17;
    pub const PROP_Z: f64 = -3.55;
    pub const THRUST_ARM: f64 = 0.5;
    pub const SHP_MAX: f64 = 4591.0;
    pub const ENG_RPM: f64 = 13820.0;
    pub const PROP_RPM: f64 = 1021.0;
    pub const EXHAUST_N: f64 = 3100.0;
    pub const PROP_R: f64 = 2.057;
    pub const BLADES: f64 = 4.0;
    pub const CHORD: f64 = 0.58;
    pub const TWIST: f64 = 0.44;
    pub const J_SHAFT: f64 = 260.0;
    pub const BETA_FEATHER: f64 = 92.5;
    pub const BETA_LPS: f64 = 23.0;
    pub const BETA_REV: f64 = -6.5;
    pub const BETA_GI: f64 = 7.0;
    pub const TORQUE_MAX: f64 = 19600.0;
    pub const TIT_MAX: f64 = 1083.0;
    pub const TIT_CONT: f64 = 1010.0;
    pub const Q_GI: f64 = 18.0;
    pub const Q_FI: f64 = 34.0;
    pub const Q_MAX: f64 = 90.0;
    pub const GEAR: [[f64; 3]; 5] =
        [[0.0, -2.75, -9.05], [-2.17, -2.72, -0.16], [2.17, -2.72, -0.16], [-2.17, -2.72, 1.38], [2.17, -2.72, 1.38]];
    pub const K: [f64; 5] = [5.2e5, 1.25e6, 1.25e6, 1.25e6, 1.25e6];
    pub const DAMP: [f64; 5] = [6.5e4, 1.4e5, 1.4e5, 1.4e5, 1.4e5];
    pub const STROKE: [f64; 5] = [0.42, 0.32, 0.32, 0.32, 0.32];
    pub const HULL: [[f64; 3]; 14] = [
        [0.0, -0.6, -12.78],
        [0.0, -2.0, -9.0],
        [0.0, -2.1, -3.0],
        [0.0, -2.1, 3.0],
        [0.0, -1.87, 5.9],
        [0.0, -0.62, 9.02],
        [0.0, 1.36, 16.4],
        [-10.18, 1.17 - 2.06, -3.55],
        [-5.08, 1.17 - 2.06, -3.55],
        [5.08, 1.17 - 2.06, -3.55],
        [10.18, 1.17 - 2.06, -3.55],
        [-20.2, 2.3, -0.1],
        [20.2, 2.3, -0.1],
        [0.0, 9.0, 14.5],
    ];
    /// `V_FLAP(f)`: 230 - 100 f
    pub fn v_flap(f: f64) -> f64 {
        230.0 - 100.0 * f
    }
    pub const V_FLAP100: f64 = 145.0;
    pub const V_GEAR: f64 = 165.0;
    pub const V_DOORS: f64 = 185.0;
    pub const V_RAMP: f64 = 150.0;
    pub const DOOR: [[f64; 3]; 2] = [[-2.14, -0.55, 4.87], [2.14, -0.55, 4.87]];
    pub const RAMP_HINGE: [f64; 3] = [0.0, -1.45, 5.9];
}
use spec as P;

/// c130fm.js `clamp`: `v < a ? a : v > b ? b : v`.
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
#[inline]
fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
const D2R: f64 = PI / 180.0;

// ------------------------------------------------------------------------------------------------- aero
const CL0: f64 = 0.45;
const CLA: f64 = 5.0;
const DCL_FLAP: f64 = 1.2;
const CLMIN: f64 = -1.0;
const KP_SLIP: f64 = 0.55;
const CD0: f64 = 0.031;
const KIND: f64 = 0.0404;
const CL_MIND: f64 = 0.1;
const CMA: f64 = -1.0;
const CMQ: f64 = -26.0;
const CMDE: f64 = 2.1;
const CM0: f64 = 0.03;
const CM_FLAP: f64 = -0.10;
const CLB: f64 = -0.11;
const CLP: f64 = -0.50;
const CLR: f64 = 0.15;
const CLDA: f64 = 0.16;
const CLDR: f64 = 0.008;
const CNB: f64 = 0.10;
const CNP: f64 = -0.03;
const CNR: f64 = -0.20;
const CNDA: f64 = -0.008;
const CNDR: f64 = 0.085;
const CYB: f64 = -1.0;
const CYDR: f64 = -0.20;
/// `LIM`, `RATE`, `TRIM_E`
pub const LIM_ELE_UP: f64 = 0.38;
pub const LIM_ELE_DN: f64 = 0.26;
pub const LIM_AIL: f64 = 0.35;
pub const LIM_RUD: f64 = 0.61;
pub const RATE_ELE: f64 = 0.9;
pub const RATE_AIL: f64 = 1.0;
pub const RATE_RUD: f64 = 0.9;
pub const TRIM_E: f64 = 0.14;

/// `clmaxOf(f)`: power-off CLmax for a flap setting.
pub fn clmax_of(f: f64) -> f64 {
    if f <= 0.5 { 2.0 + 0.9 * f } else { 2.45 + 0.7 * (f - 0.5) }
}
/// `slipDcl(Tc, flap)`: slipstream dCL.
pub fn slip_dcl(tc: f64, flap: f64) -> f64 {
    KP_SLIP * (0.6 + 0.8 * flap) * max(-0.1, tc)
}
fn cl_attached(a: f64, f: f64, dclp: f64) -> f64 {
    let lin = CL0 + CLA * a + DCL_FLAP * f + dclp;
    let pk = clmax_of(f) + 0.9 * dclp;
    if lin > 0.8 * pk {
        let k0 = 0.8 * pk;
        let r = pk - k0;
        return k0 + r * m::tanh((lin - k0) / r);
    }
    if lin < 0.75 * CLMIN {
        let k0 = 0.75 * CLMIN;
        let r = CLMIN - k0;
        return k0 + r * m::tanh((lin - k0) / r);
    }
    lin
}
/// `aStallOf(f, dclp)`.
pub fn a_stall_of(f: f64, dclp: f64) -> f64 {
    (clmax_of(f) + 0.9 * dclp - CL0 - DCL_FLAP * f - dclp) / CLA
}
fn sep_of(a: f64, f: f64, dclp: f64) -> f64 {
    let as_ = a_stall_of(f, dclp) + 0.03;
    if a >= 0.0 { sstep(as_, as_ + 0.16, a) } else { sstep(0.22, 0.45, -a) }
}
/// The configuration the coefficients see.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cfg {
    pub flap: f64,
    pub gear: f64,
    pub ramp: f64,
    pub door_l: f64,
    pub door_r: f64,
    /// `cfg.dclp || 0`
    pub dclp: f64,
    /// `cfg.dmg || 0`
    pub dmg: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Coeffs {
    pub sep: f64,
    pub att: f64,
    pub cl: f64,
    pub cd: f64,
    pub cy: f64,
}
/// `aeroCoeffs(a, b, cfg)`.
pub fn aero_coeffs(a: f64, b: f64, cfg: &Cfg) -> Coeffs {
    let dclp = cfg.dclp;
    let s = sep_of(a, cfg.flap, dclp);
    let att = cl_attached(a, cfg.flap, dclp);
    let cl = (1.0 - s) * att + s * 1.15 * m::sin(2.0 * a);
    let sa = m::sin(a);
    let sb = m::sin(b);
    let ci = att - CL_MIND;
    let cd = CD0
        + (1.0 - s) * KIND * ci * ci
        + s * (0.12 + 1.3 * sa * sa)
        + 0.6 * sb * sb
        + 0.010 * cfg.flap
        + 0.045 * cfg.flap * cfg.flap
        + 0.012 * cfg.gear
        + 0.014 * cfg.ramp
        + 0.0025 * (cfg.door_l + cfg.door_r)
        + cfg.dmg;
    Coeffs { sep: s, att, cl, cd, cy: CYB * b }
}

// ------------------------------------------------------------------------------------------------- propeller
const ST: [f64; 3] = [0.45, 0.70, 0.9125];
const DRS: [f64; 3] = [0.25, 0.25, 0.175];
const TIPF: [f64; 3] = [1.0, 1.0, 0.8];
fn cl_blade(ab: f64) -> f64 {
    let s = sstep(0.24, 0.5, ab.abs());
    (1.0 - s) * 5.7 * clamp(ab, -0.32, 0.32) + s * 1.05 * m::sin(2.0 * ab)
}
fn cd_blade(ab: f64, mach: f64) -> f64 {
    let s = sstep(0.24, 0.5, ab.abs());
    let sn = m::sin(ab);
    0.015 + 0.25 * min(ab * ab, 0.04) + s * 1.2 * (sn * sn) + 0.09 * sstep(0.72, 0.98, mach)
}
#[allow(clippy::too_many_arguments)]
fn element(i: usize, br: f64, va: f64, v: f64, ut: f64, rho: f64, r: f64, dr: f64) -> (f64, f64) {
    let ua = va + v;
    let phi = m::atan2(ua, ut);
    let ab = br - phi;
    let w2 = ua * ua + ut * ut;
    let cl = cl_blade(ab) * TIPF[i];
    let cd = cd_blade(ab, w2.sqrt() / 340.0);
    let qc = 0.5 * rho * w2 * P::CHORD * P::BLADES * dr;
    (qc * (cl * m::cos(phi) - cd * m::sin(phi)), qc * (cl * m::sin(phi) + cd * m::cos(phi)) * r)
}
/// `propForces(betaDeg, Va, omega, rho, vi)`: thrust (N, + forward) and the air's torque on the shaft (N m); the
/// station inflows `vi` are the bisection's starting guesses and are updated.
pub fn prop_forces(beta_deg: f64, va: f64, omega: f64, rho: f64, vi: &mut [f64; 3]) -> (f64, f64) {
    let r0 = P::PROP_R;
    let (mut t, mut q) = (0.0, 0.0);
    for i in 0..3 {
        let r = ST[i] * r0;
        let dr = DRS[i] * r0;
        let ut = max(0.5, omega * r);
        let br = beta_deg * D2R + P::TWIST * (0.75 - ST[i]);
        let mm = 4.0 * PI * r * rho * dr;
        let res = |v: f64| element(i, br, va, v, ut, rho, r, dr).0 - mm * (va + v).abs() * v;
        let vmin = -0.45 * max(va, 15.0);
        let vmax = 90.0;
        let mut lo = max(vmin, vi[i] - 6.0);
        let mut hi = min(vmax, vi[i] + 6.0);
        if res(lo) < 0.0 {
            lo = vmin;
        }
        if res(hi) > 0.0 {
            hi = vmax;
        }
        for _ in 0..14 {
            let mid = 0.5 * (lo + hi);
            if res(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let v = 0.5 * (lo + hi);
        vi[i] = v;
        let (dt, dq) = element(i, br, va, v, ut, rho, r, dr);
        t += dt;
        q += dq;
    }
    (t, q)
}

// ------------------------------------------------------------------------------------------------- sim
/// Condition lever (OPS order, forward = run).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    Feather,
    Airstart,
    Stop,
    Run,
}
impl Cond {
    pub fn parse(s: &str) -> Option<Cond> {
        Some(match s {
            "feather" => Cond::Feather,
            "airstart" => Cond::Airstart,
            "stop" => Cond::Stop,
            "run" => Cond::Run,
            _ => return None,
        })
    }
}
/// `e.fire`: false, true (burning) or 'out' (truthy too).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fire {
    No,
    Burning,
    Out,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Engine {
    pub cond: Cond,
    pub run: bool,
    pub n: f64,
    pub beta: f64,
    pub shp: f64,
    pub tit: f64,
    pub ff: f64,
    pub torque: f64,
    pub thrust: f64,
    pub qa: f64,
    pub vi: [f64; 3],
    pub start: f64,
    pub fire: Fire,
    pub hp: f64,
    pub nts: bool,
    pub auto_feathered: bool,
    pub lever: f64,
    pub light: bool,
    pub starter: bool,
    // written on the way (kept across reset's Object.assign, as in the JS)
    pub peak_tit: Option<f64>,
    pub shp_gov: Option<f64>,
    pub ndot: Option<f64>,
    pub shp_cmd: Option<f64>,
    pub was_run: Option<bool>,
}
/// `newEngine(running)` applied over an engine (`Object.assign(e, newEngine(running))`: the fields it does not name stay).
fn new_engine_over(e: &mut Engine, running: bool) {
    e.cond = if running { Cond::Run } else { Cond::Stop };
    e.run = running;
    e.n = if running { 1.0 } else { 0.0 };
    e.beta = if running { P::BETA_LPS + 10.0 } else { P::BETA_FEATHER };
    e.shp = if running { 1500.0 } else { 0.0 };
    e.tit = if running { 760.0 } else { 20.0 };
    e.ff = 0.0;
    e.torque = 0.0;
    e.thrust = 0.0;
    e.qa = 0.0;
    e.vi = [10.0, 10.0, 10.0];
    e.start = 0.0;
    e.fire = Fire::No;
    e.hp = 1.0;
    e.nts = false;
    e.auto_feathered = false;
    e.lever = 50.0;
    e.light = false;
    e.starter = false;
}
fn new_engine(running: bool) -> Engine {
    let mut e = Engine {
        cond: Cond::Run,
        run: false,
        n: 0.0,
        beta: 0.0,
        shp: 0.0,
        tit: 0.0,
        ff: 0.0,
        torque: 0.0,
        thrust: 0.0,
        qa: 0.0,
        vi: [0.0; 3],
        start: 0.0,
        fire: Fire::No,
        hp: 1.0,
        nts: false,
        auto_feathered: false,
        lever: 0.0,
        light: false,
        starter: false,
        peak_tit: None,
        shp_gov: None,
        ndot: None,
        shp_cmd: None,
        was_run: None,
    };
    new_engine_over(&mut e, running);
    e
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surf {
    pub ele: f64,
    pub ail: f64,
    pub rud: f64,
}
/// `A.dm`: c130damage.js effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dm {
    pub prop: [f64; 4],
    pub flap_rate: f64,
    pub gear_rate: f64,
    pub ramp_rate: f64,
    pub rate: f64,
    pub auth: f64,
    pub drag: f64,
    pub steer: bool,
    pub brakes: f64,
}
/// `A.apState`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ApState {
    pub i: f64,
    pub it: f64,
    pub ir: f64,
    pub thr: f64,
    pub last_t: f64,
    pub k_prev: Option<f64>,
    pub k_dot: Option<f64>,
    pub vs_f: Option<f64>,
    pub iq: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gtc {
    pub cmd: bool,
    pub n: f64,
}
/// An event: name, engine, value, hull point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub e: &'static str,
    pub k: Option<usize>,
    /// `{ N }` / `{ g }` / `{ vy }` (hardland) / `{ t }` (onspeed)
    pub val: Option<f64>,
    /// onspeed's peakTit, touchdown's vy
    pub val2: Option<f64>,
    pub i: Option<usize>,
}
impl Event {
    fn new(e: &'static str) -> Event {
        Event { e, k: None, val: None, val2: None, i: None }
    }
}
/// `ctl`: yoke, pedals, levers (degrees) or throttles (0..1), brakes, tiller, trim.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ctl {
    pub pitch: f64,
    pub roll: f64,
    pub yaw: f64,
    pub lever: Option<[f64; 4]>,
    pub throttle: Option<[f64; 4]>,
    pub brake_l: f64,
    pub brake_r: f64,
    pub tiller: Option<f64>,
    pub trim_rate: f64,
}
pub struct Env<'a> {
    pub ground_y: &'a dyn Fn(f64, f64) -> f64,
    pub water: Option<&'a dyn Fn(f64, f64) -> bool>,
    /// `env.wind` = { x, z } world m/s
    pub wind: Option<(f64, f64)>,
}
/// The autopilot's command.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ApCmd {
    pub track: f64,
    pub alt: f64,
    pub kias: f64,
    pub bank_max: Option<f64>,
    pub vs_max: Option<f64>,
    pub flc: bool,
}

/// `createC130Sim(GRAV)` (the JS default is 9.80665).
#[derive(Clone, Debug, PartialEq)]
pub struct C130 {
    pub grav: f64,
    pub pos: Vector3,
    pub vel: Vector3,
    pub q: Quaternion,
    pub w: Vector3,
    pub eng: [Engine; 4],
    pub fuel: f64,
    pub payload: f64,
    pub surf: Surf,
    pub trim: f64,
    pub flap: f64,
    pub flap_sel: f64,
    pub gear: f64,
    pub gear_cmd: f64,
    pub ramp: f64,
    pub ramp_cmd: f64,
    pub door: [f64; 2],
    pub door_cmd: [f64; 2],
    pub auto_feather_arm: bool,
    pub steer: f64,
    pub wow: [f64; 5],
    pub slip: [f64; 5],
    pub on_ground: bool,
    pub events: Vec<Event>,
    pub dead: Option<&'static str>,
    pub dm: Option<Dm>,
    pub alpha: f64,
    pub beta: f64,
    pub tas: f64,
    pub eas: f64,
    pub kias: f64,
    pub mach: f64,
    pub qbar: f64,
    pub nz: f64,
    pub ny: f64,
    pub sep: f64,
    pub buffet: f64,
    pub rho: f64,
    pub sigma: f64,
    pub tc: f64,
    pub wind: Option<(f64, f64)>,
    pub t_sim: f64,
    pub ap: ApState,
    pub battery: bool,
    pub gtc: Gtc,
    pub bleed_valve: bool,
    pub nz_max: Option<f64>,
    pub nz_min: Option<f64>,
    pub over_t: Option<bool>,
    pub hard_t: Option<f64>,
}

impl C130 {
    pub fn new(grav: f64) -> C130 {
        C130 {
            grav,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            q: Quaternion::IDENTITY,
            w: Vector3::ZERO,
            eng: [new_engine(true); 4],
            fuel: 9000.0,
            payload: 1200.0,
            surf: Surf::default(),
            trim: 0.0,
            flap: 0.0,
            flap_sel: 0.0,
            gear: 1.0,
            gear_cmd: 1.0,
            ramp: 0.0,
            ramp_cmd: 0.0,
            door: [0.0; 2],
            door_cmd: [0.0; 2],
            auto_feather_arm: true,
            steer: 0.0,
            wow: [0.0; 5],
            slip: [0.0; 5],
            on_ground: false,
            events: vec![],
            dead: None,
            dm: None,
            alpha: 0.0,
            beta: 0.0,
            tas: 0.0,
            eas: 0.0,
            kias: 0.0,
            mach: 0.0,
            qbar: 0.0,
            nz: 1.0,
            ny: 0.0,
            sep: 0.0,
            buffet: 0.0,
            rho: atm::RHO0,
            sigma: 1.0,
            tc: 0.0,
            wind: None,
            t_sim: 0.0,
            ap: ApState { thr: 0.5, ..ApState::default() },
            battery: true,
            gtc: Gtc::default(),
            bleed_valve: true,
            nz_max: None,
            nz_min: None,
            over_t: None,
            hard_t: None,
        }
    }
    /// `A.bleed`: air on the manifold (the GTC on speed, or a running engine).
    pub fn bleed(&self) -> f64 {
        if self.bleed_valve && (self.gtc.n > 0.95 || self.eng.iter().any(|e| e.run && e.n > 0.9)) { 1.0 } else { 0.0 }
    }
    pub fn mass(&self) -> f64 {
        P::EMPTY + self.fuel + self.payload
    }
    pub fn forward(&self) -> Vector3 {
        Vector3::new(0.0, 0.0, -1.0).apply_quaternion(self.q)
    }
    /// `{ pitch, roll, yaw }`, roll + = right wing down.
    pub fn attitude(&self) -> (f64, f64, f64) {
        let e = Euler::from_quaternion(self.q, Order::YXZ);
        (e.x, -e.z, e.y)
    }
    pub fn world_point(&self, l: [f64; 3]) -> Vector3 {
        Vector3::new(l[0], l[1], l[2]).apply_quaternion(self.q).add(self.pos)
    }
    pub fn total_thrust(&self) -> f64 {
        let mut t = 0.0;
        for e in &self.eng {
            t += e.thrust;
        }
        t
    }
    /// `A.heading` (0 = -z, a right turn decreases it).
    pub fn heading(&self) -> f64 {
        let f = self.forward();
        m::atan2(-f.x, -f.z)
    }
    pub fn track(&self) -> f64 {
        m::atan2(-self.vel.x, -self.vel.z)
    }
    fn ev(&mut self, e: Event) {
        self.events.push(e);
    }
    /// `reset(p, yaw, speed, o)`: in the air. `o`: pitch, running (default true), lever (60), flap, gear, trim, fuel.
    #[allow(clippy::too_many_arguments)]
    pub fn reset(
        &mut self,
        p: Vector3,
        yaw: f64,
        speed: f64,
        pitch: f64,
        running: bool,
        lever: f64,
        flap: f64,
        gear: f64,
        trim: f64,
        fuel: Option<f64>,
    ) {
        self.q = Quaternion::from_euler(Euler::new(pitch, yaw, 0.0, Order::YXZ));
        self.pos = p;
        self.w = Vector3::ZERO;
        self.vel = Vector3::new(-m::sin(yaw) * speed, 0.0, -m::cos(yaw) * speed);
        for e in &mut self.eng {
            new_engine_over(e, running);
            e.lever = lever;
        }
        self.flap = flap;
        self.flap_sel = flap;
        self.gear = gear;
        self.gear_cmd = gear;
        self.ramp = 0.0;
        self.ramp_cmd = 0.0;
        self.door = [0.0; 2];
        self.door_cmd = [0.0; 2];
        self.trim = trim;
        self.surf = Surf::default();
        if let Some(f) = fuel {
            self.fuel = f;
        }
        self.on_ground = false;
        self.wow = [0.0; 5];
        self.slip = [0.0; 5];
        self.dead = None;
        self.events.clear();
        self.nz_max = Some(1.0);
        self.nz_min = Some(1.0);
        self.ap.i = 0.0;
        self.ap.it = 0.0;
        self.ap.ir = 0.0;
        self.ap.thr = 0.5;
    }
    /// `resetGround(x, gy, z, yaw, o)`.
    pub fn reset_ground(&mut self, x: f64, gy: f64, z: f64, yaw: f64, running: bool) {
        self.reset(Vector3::new(x, gy + 2.62, z), yaw, 0.0, 0.0, running, P::Q_GI, 0.0, 1.0, 0.0, None);
        self.on_ground = true;
        for e in &mut self.eng {
            e.lever = P::Q_GI;
        }
        if !running {
            for e in &mut self.eng {
                new_engine_over(e, false);
            }
            self.battery = false;
            self.gtc.cmd = false;
            self.gtc.n = 0.0;
        }
    }
    pub fn set_cond(&mut self, k: usize, c: Cond) {
        self.eng[k].cond = c;
    }
    /// `startEngine(k)`.
    pub fn start_engine(&mut self, k: usize) -> bool {
        let e = self.eng[k];
        if e.run || e.cond != Cond::Run || e.start > 0.0 {
            return false;
        }
        if !self.battery {
            self.ev(Event { k: Some(k), ..Event::new("nopower") });
            return false;
        }
        if !truthy(self.bleed()) {
            self.ev(Event { k: Some(k), ..Event::new("nobleed") });
            return false;
        }
        let e = &mut self.eng[k];
        e.start = 0.001;
        e.starter = true;
        e.peak_tit = Some(0.0);
        self.ev(Event { k: Some(k), ..Event::new("starter") });
        true
    }
    /// `step(dt, ctl, env)`: substeps of at most 1/240 s; returns the events.
    pub fn step(&mut self, dt: f64, ctl: &Ctl, env: &Env) -> &[Event] {
        self.events.clear();
        let n = max(1.0, (dt / (1.0 / 240.0)).ceil());
        let h = dt / n;
        let mut i = 0.0;
        while i < n && self.dead.is_none() {
            self.sub(h, ctl, env);
            i += 1.0;
        }
        &self.events
    }

    fn engines(&mut self, h: f64, ctl: &Ctl, va: f64, v_real_tas: f64) {
        let sig = self.sigma;
        let rho_r = atm::RHO_SL * sig;
        let mr = v_real_tas / 340.0;
        let shp_top = P::SHP_MAX * m::pow(sig, 0.9) * (1.0 + 0.2 * mr * mr);
        let omega0 = P::PROP_RPM * 2.0 * PI / 60.0;
        for k in 0..4 {
            let mut lever = match ctl.lever {
                Some(l) => l[k],
                None => P::Q_FI + clamp(ctl.throttle.map_or(0.5, |t| t[k]), 0.0, 1.0) * (P::Q_MAX - P::Q_FI),
            };
            if !self.on_ground {
                lever = max(lever, P::Q_FI);
            }
            let (fuel, battery, on_ground, dm, afa) =
                (self.fuel, self.battery, self.on_ground, self.dm, self.auto_feather_arm);
            // `A.bleed` is a getter read live below, after this engine's run flag may have changed: the other engines' part now
            let others_bleed = (0..4).any(|j| j != k && self.eng[j].run && self.eng[j].n > 0.9);
            let (bleed_valve, gtc_n) = (self.bleed_valve, self.gtc.n);
            let mut evs: Vec<Event> = vec![];
            let e = &mut self.eng[k];
            e.lever = clamp(lever, 0.0, P::Q_MAX);
            let fuel_ok = fuel > 0.0 && e.hp > 0.05;
            let want_fuel = (e.cond == Cond::Run || e.cond == Cond::Airstart) && fuel_ok;
            if e.run && (!want_fuel || e.fire == Fire::Out) {
                e.run = false;
                e.starter = false;
                evs.push(Event {
                    k: Some(k),
                    ..Event::new(if e.cond == Cond::Feather { "shutdown" } else { "flameout" })
                });
            }
            if !e.run && want_fuel && e.cond == Cond::Airstart && e.n > 0.16 {
                e.run = true;
                e.start = 0.0;
                evs.push(Event { k: Some(k), val: Some(e.n), ..Event::new("lightoff") });
            }
            if e.start > 0.0 {
                e.start += h;
                if !e.run && want_fuel && battery && e.n >= 0.16 {
                    e.run = true;
                    evs.push(Event { k: Some(k), val: Some(e.n), ..Event::new("lightoff") });
                }
                if e.starter && e.n >= 0.6 {
                    e.starter = false;
                    evs.push(Event { k: Some(k), val: Some(e.n), ..Event::new("starterout") });
                }
                if e.run {
                    e.peak_tit = Some(max(or0(e.peak_tit), e.tit));
                }
                if e.run && e.n > 0.94 && !e.starter {
                    evs.push(Event { k: Some(k), val: Some(e.start), val2: e.peak_tit, ..Event::new("onspeed") });
                    e.start = 0.0;
                }
                if e.start > 60.0 || !want_fuel {
                    if e.start > 60.0 {
                        evs.push(Event { k: Some(k), ..Event::new("hungstart") });
                    }
                    e.start = 0.0;
                    e.starter = false;
                    if e.n < 0.6 {
                        e.run = false;
                    }
                }
            }
            let accel = e.run && e.start > 0.0 && e.n < 0.94;
            let omega = max(0.0, e.n * omega0);
            let feathering = e.cond == Cond::Feather || e.auto_feathered;
            if e.run {
                let mut shp_cmd;
                if e.lever >= P::Q_FI {
                    let x = (e.lever - P::Q_FI) / (P::Q_MAX - P::Q_FI);
                    shp_cmd = 350.0 + (shp_top - 350.0) * m::pow(x, 1.15);
                    if e.n < 0.97 {
                        shp_cmd = max(shp_cmd, min(shp_top, shp_cmd + (0.985 - e.n) * 60000.0));
                    }
                    if e.n > 1.04 {
                        shp_cmd *= 0.5;
                    }
                } else {
                    let gov = clamp(
                        e.shp_gov.unwrap_or(800.0) + ((1.0 - e.n) * 60000.0 - or0(e.ndot) * 20000.0) * h,
                        0.0,
                        shp_top,
                    );
                    e.shp_gov = Some(gov);
                    shp_cmd = clamp(gov + (1.0 - e.n) * 20000.0, 0.0, shp_top);
                }
                if accel {
                    let x = (e.n - 0.16) / 0.78;
                    let lim = 40.0 + 700.0 * (x * x);
                    shp_cmd = min(shp_cmd, lim);
                    e.shp_gov = Some(min(e.shp_gov.unwrap_or(lim), lim));
                }
                shp_cmd *= max(0.3, e.hp);
                e.shp_cmd = Some(shp_cmd);
                e.shp += clamp((shp_cmd - e.shp) * min(1.0, h / 0.4), -4000.0 * h, 3000.0 * h);
            } else {
                e.shp = 0.0;
            }
            let mut q_eng = if e.run {
                e.shp * 745.7 / max(omega, omega0 * 0.3)
            } else {
                -15400.0 * e.n * e.n - 300.0 * m::sign(e.n)
            };
            if !e.run && e.start > 0.0 {
                q_eng = -1500.0 * e.n * e.n;
            }
            e.torque = (q_eng * omega) / 745.7 * 63025.0 / max(1.0, e.n * P::ENG_RPM);
            if e.start > 0.0 && e.n < 0.6 {
                e.torque = max(0.0, e.torque);
            }
            if e.starter {
                let bleed =
                    if bleed_valve && (gtc_n > 0.95 || others_bleed || (e.run && e.n > 0.9)) { 1.0 } else { 0.0 };
                q_eng += 1700.0 * bleed * max(0.0, 1.0 - e.n / 0.8);
            }
            // blade angle
            let mut b_rate = 0.0;
            if feathering {
                b_rate = 18.0;
            } else if e.lever < P::Q_FI && on_ground {
                let b_cmd = if e.lever <= P::Q_GI {
                    P::BETA_REV + (P::BETA_GI - P::BETA_REV) * e.lever / P::Q_GI
                } else {
                    P::BETA_GI + (P::BETA_LPS - P::BETA_GI) * (e.lever - P::Q_GI) / (P::Q_FI - P::Q_GI)
                };
                b_rate = clamp((b_cmd - e.beta) * 8.0, -25.0, 25.0);
            } else if e.n > 0.05 || e.run || e.cond == Cond::Airstart {
                let ant = if e.run { clamp((e.shp_cmd.unwrap_or(e.shp) - e.shp) * 0.006, -12.0, 12.0) } else { 0.0 };
                b_rate = clamp((e.n - 1.0) * 300.0 + or0(e.ndot) * 60.0 + ant, -20.0, 20.0);
                e.nts = !e.run && e.torque < -1260.0 && e.n > 0.2;
                if e.nts {
                    b_rate = max(b_rate, 10.0);
                }
                if e.cond == Cond::Airstart && !e.run && e.beta > P::BETA_LPS + 1.0 {
                    b_rate = -14.0;
                    e.nts = false;
                }
                if e.beta + b_rate * h < P::BETA_LPS && !e.nts {
                    b_rate = (P::BETA_LPS - e.beta) / h * 0.5;
                }
            }
            if let Some(dm) = dm {
                let pq = dm.prop[k];
                if feathering {
                    if pq < 0.15 {
                        b_rate = 0.0;
                    }
                } else if pq < 0.45 && e.n > 0.3 && !on_ground {
                    b_rate = if e.n > 1.06 {
                        min(20.0, (e.n - 1.05) * 400.0)
                    } else if e.n > 1.035 {
                        max(0.0, min(b_rate, 0.0))
                    } else {
                        -4.0
                    };
                }
            }
            e.beta = clamp(e.beta + b_rate * h, P::BETA_REV - 1.0, P::BETA_FEATHER);
            if afa
                && !e.auto_feathered
                && e.lever > 60.0
                && !e.run
                && e.n > 0.3
                && e.cond != Cond::Feather
                && e.was_run == Some(true)
            {
                e.auto_feathered = true;
                evs.push(Event { k: Some(k), ..Event::new("autofeather") });
            }
            if e.cond == Cond::Airstart || (e.run && e.cond == Cond::Run) {
                e.auto_feathered = false;
            }
            e.was_run = Some(e.run);
            // prop aerodynamics and the shaft
            let (pt, pq) = prop_forces(e.beta, va, omega, rho_r, &mut e.vi);
            let ndot = (q_eng - pq - 400.0 * e.n) / P::J_SHAFT / omega0;
            e.ndot = Some(ndot);
            e.n = max(0.0, e.n + ndot * h);
            if feathering && e.beta > 85.0 && e.n < 0.02 {
                e.n = 0.0;
            }
            e.qa = pq;
            e.thrust = pt + (if e.run { P::EXHAUST_N * e.shp / P::SHP_MAX } else { 0.0 });
            // gauges
            let tit_t = if e.run {
                (if accel {
                    690.0 + 120.0 * clamp(1.0 - (e.n - 0.16) / 0.7, 0.0, 1.0)
                } else {
                    560.0 + 523.0 * m::pow(clamp(e.shp / shp_top, 0.0, 1.2), 0.9)
                }) + (if e.fire != Fire::No { 300.0 } else { 0.0 })
                    + (1.0 - e.hp) * 150.0
            } else {
                20.0 + 120.0 * e.n
            };
            e.tit += (tit_t - e.tit) * min(1.0, h * 1.5);
            e.ff = if e.run { 600.0 * e.n + 0.36 * e.shp } else { 0.0 };
            let ff = e.ff;
            self.fuel = max(0.0, self.fuel - ff / LB / 3600.0 * h);
            for x in evs {
                self.ev(x);
            }
        }
    }

    fn sub(&mut self, h: f64, ctl: &Ctl, env: &Env) {
        let mass = self.mass();
        let km = mass / 60000.0;
        let ii = [P::I60[0] * (0.6 + 0.4 * km), P::I60[1] * (0.6 + 0.4 * km), P::I60[2] * (0.6 + 0.4 * km)];
        let grav = self.grav;
        self.rho = rho_at(self.pos.y);
        self.sigma = self.rho / atm::RHO0;
        self.gtc.n = clamp(
            self.gtc.n + (if self.gtc.cmd && self.battery && self.fuel > 0.0 { h / 22.0 } else { -h / 12.0 }),
            0.0,
            1.0,
        );
        let mut v = self.vel;
        if let Some((wx, wz)) = env.wind.or(self.wind) {
            v.x -= wx;
            v.z -= wz;
        }
        let iq = self.q.invert();
        let vb = to_f(v.apply_quaternion(iq));
        let vv = vb.length();
        let a = if vv > 1.0 { m::atan2(vb.z, vb.x) } else { 0.0 };
        let b = if vv > 1.0 { m::asin(clamp(vb.y / vv, -1.0, 1.0)) } else { 0.0 };
        let qb = 0.5 * self.rho * vv * vv;
        let vr = vv * k_eq();
        self.alpha = a;
        self.beta = b;
        self.tas = vv;
        self.qbar = qb;
        self.eas = (2.0 * qb / atm::RHO_SL).sqrt();
        self.kias = self.eas * KT;
        self.mach = vr / 340.0;
        // configuration
        let dm = self.dm;
        let (fr, gr, rr) = dm.map_or((1.0, 1.0, 1.0), |d| (d.flap_rate, d.gear_rate, d.ramp_rate));
        self.flap += clamp(self.flap_sel - self.flap, -0.08 * h * fr, 0.08 * h * fr);
        self.gear += clamp(self.gear_cmd - self.gear, -h / 16.0 * gr, h / 16.0 * gr);
        self.ramp += clamp(self.ramp_cmd - self.ramp, -h / 12.0 * rr, h / 12.0 * rr);
        for i in 0..2 {
            self.door[i] += clamp(self.door_cmd[i] - self.door[i], -h / 3.0, h / 3.0);
        }
        self.trim = clamp(self.trim + clamp(ctl.trim_rate, -1.0, 1.0) * 0.12 * h, -1.0, 1.0);
        let (rk, au) = dm.map_or((1.0, 1.0), |d| (d.rate, d.auth));
        let act = |cur: f64, cmd: f64, lo: f64, hi: f64, rate: f64| {
            cur + clamp(clamp(cmd * au, -lo, hi) - cur, -rate * rk * h, rate * rk * h)
        };
        let pc = clamp(ctl.pitch, -1.0, 1.0);
        self.surf.ele = act(
            self.surf.ele,
            if pc >= 0.0 { pc * LIM_ELE_UP } else { pc * LIM_ELE_DN },
            LIM_ELE_DN,
            LIM_ELE_UP,
            RATE_ELE,
        );
        self.surf.ail = act(self.surf.ail, clamp(ctl.roll, -1.0, 1.0) * LIM_AIL, LIM_AIL, LIM_AIL, RATE_AIL);
        self.surf.rud = act(self.surf.rud, clamp(ctl.yaw, -1.0, 1.0) * LIM_RUD, LIM_RUD, LIM_RUD, RATE_RUD);
        let va = max(0.0, vb.x) * k_eq();
        self.engines(h, ctl, va, vr);
        // slipstream
        let mut tsum = 0.0;
        let mut lmom = 0.0;
        for k in 0..4 {
            tsum += self.eng[k].thrust;
        }
        let qbs = max(qb, 200.0) * P::S;
        let tc = clamp(tsum / qbs, -0.3, 1.6);
        self.tc = tc;
        let slip_k = KP_SLIP * (0.6 + 0.8 * self.flap);
        let cfg = Cfg {
            flap: self.flap,
            gear: self.gear,
            ramp: self.ramp,
            door_l: self.door[0],
            door_r: self.door[1],
            dmg: dm.map_or(0.0, |d| d.drag),
            dclp: slip_k * max(-0.1, tc),
        };
        let c = aero_coeffs(a, b, &cfg);
        let s = c.sep;
        self.sep = s;
        self.buffet = clamp(sstep(0.86, 1.0, c.att / (clmax_of(self.flap) + 0.9 * cfg.dclp)) * 0.6 + s, 0.0, 1.0)
            * sstep(20.0, 40.0, self.eas);
        let mut fb = Vector3::ZERO;
        let mut mb = Vector3::ZERO;
        if vv > 0.5 {
            let uw = m::hypot2(vb.x, vb.z);
            let uw = if truthy(uw) { uw } else { 1.0 };
            let l = qb * P::S * c.cl;
            let dg = qb * P::S * c.cd;
            let y = qb * P::S * (c.cy + CYDR * self.surf.rud);
            fb.x += l * vb.z / uw - dg * vb.x / vv;
            fb.y += y - dg * vb.y / vv;
            fb.z += -l * vb.x / uw - dg * vb.z / vv;
            let vrm = max(vr, 20.0);
            let ph = self.w.x * P::B / (2.0 * vrm);
            let qh = self.w.y * P::C / (2.0 * vrm);
            let rh = self.w.z * P::B / (2.0 * vrm);
            let tail = 1.0 + 0.25 * clamp(tc, 0.0, 1.2);
            let drop = s * (0.025 * m::tanh(b * 25.0 + ph * 40.0) + 0.01 * m::sin(self.t_sim * 1.7));
            let cl = CLB * (1.0 + s) * b
                + CLP * (1.0 - 0.6 * s) * ph
                + CLR * rh
                + CLDA * (1.0 - 0.5 * s) * self.surf.ail
                + CLDR * self.surf.rud
                + drop;
            let cm = CM0
                + CMA * m::sin(a) * (1.0 + 0.4 * s)
                + CMQ * qh
                + CMDE * tail * (1.0 - 0.5 * s) * (self.surf.ele + TRIM_E * self.trim)
                + CM_FLAP * self.flap
                + 0.006 * self.gear
                - 0.22 * s;
            let cn = CNB * (1.0 - 0.7 * s) * m::sin(b)
                + CNP * ph
                + CNR * rh
                + CNDA * self.surf.ail
                + CNDR * tail * self.surf.rud;
            mb = Vector3::new(qb * P::S * P::B * cl, qb * P::S * P::C * cm, qb * P::S * P::B * cn);
        }
        for k in 0..4 {
            let t = self.eng[k].thrust;
            let y = P::ENG_X[k];
            fb.x += t;
            mb.z += -t * y;
            mb.y += -t * P::THRUST_ARM;
            let dl = slip_k * t / 4.0 * 0.6;
            lmom += -dl * y;
        }
        mb.x += lmom;
        self.nz = -fb.z / (mass * grav);
        self.ny = fb.y / (mass * grav);
        let mut fw = Vector3::ZERO;
        let mut tw = Vector3::ZERO;
        let ground = self.gear_forces(h, ctl, env, &mut fw, &mut tw);
        if ground {
            self.nz += -to_f(fw.apply_quaternion(iq)).z / (mass * grav);
        }
        let mut f = from_f(fb).apply_quaternion(self.q).add(fw);
        f.y -= mass * grav;
        self.vel = self.vel.add_scaled_vector(f, h / mass);
        self.pos = self.pos.add_scaled_vector(self.vel, h);
        mb = mb.add(to_f(tw.apply_quaternion(iq)));
        let (p, q, r) = (self.w.x, self.w.y, self.w.z);
        self.w.x += (mb.x + (ii[1] - ii[2]) * q * r) / ii[0] * h;
        self.w.y += (mb.y + (ii[2] - ii[0]) * p * r) / ii[1] * h;
        self.w.z += (mb.z + (ii[0] - ii[1]) * p * q) / ii[2] * h;
        let ax = from_f(self.w);
        let ang = ax.length() * h;
        if ang > 1e-9 {
            self.q = self.q.multiply(Quaternion::from_axis_angle(ax.normalize(), ang)).normalize();
        }
        self.t_sim += h;
        if !self.on_ground {
            self.nz_max = Some(max(self.nz_max.unwrap_or(1.0), self.nz));
            self.nz_min = Some(min(self.nz_min.unwrap_or(1.0), self.nz));
        }
        if self.nz > 3.0 && self.over_t != Some(true) {
            self.over_t = Some(true);
            let g = self.nz;
            self.ev(Event { val: Some(g), ..Event::new("overstress") });
        } else if self.nz < 2.5 {
            self.over_t = Some(false);
        }
        self.hull(env);
    }

    fn gear_forces(&mut self, h: f64, ctl: &Ctl, env: &Env, fw: &mut Vector3, tw: &mut Vector3) -> bool {
        let ow = from_f(self.w).apply_quaternion(self.q);
        let mut any = false;
        let gear_down = self.gear > 0.98;
        let vg = m::hypot2(self.vel.x, self.vel.z);
        let til = ctl.tiller.map_or(0.0, |t| clamp(t, -1.0, 1.0));
        self.steer = clamp(
            til * 1.05
                + clamp(ctl.yaw, -1.0, 1.0)
                    * 0.09
                    * (if til == 0.0 { 1.0 + 3.0 * (1.0 - sstep(4.0, 12.0, vg)) } else { 1.0 }),
            -1.05,
            1.05,
        ) * (if self.dm.is_some_and(|d| !d.steer) { 0.0 } else { 1.0 });
        let grav = self.grav;
        for i in 0..5 {
            let g = P::GEAR[i];
            let r = Vector3::new(g[0], g[1], g[2]).apply_quaternion(self.q);
            let wp = r.add(self.pos);
            let gy = (env.ground_y)(wp.x, wp.z);
            let pen = gy - wp.y;
            if !gear_down || pen <= 0.0 {
                self.wow[i] = max(0.0, self.wow[i] - 2.0 * h);
                continue;
            }
            if env.water.is_some_and(|w| w(wp.x, wp.z)) && gy <= 0.5 {
                self.die("ditch");
                return true;
            }
            any = true;
            let pv = ow.cross(r).add(self.vel);
            if pen > P::STROKE[i] && pv.y < -3.5 {
                self.ev(Event::new("gearcollapse"));
                self.die("crash");
                return true;
            }
            if !self.on_ground && pv.y < -5.0 {
                self.ev(Event::new("gearcollapse"));
                self.die("crash");
                return true;
            }
            if !self.on_ground && pv.y < -3.0 && !self.hard_t.is_some_and(truthy) {
                self.hard_t = Some(0.5);
                self.ev(Event { val: Some(pv.y), ..Event::new("hardland") });
            }
            let c = min(pen, P::STROKE[i]);
            self.wow[i] = c;
            let mut nf = P::K[i] * c - P::DAMP[i] * pv.y * (if pv.y < 0.0 { 1.0 } else { 0.4 });
            if pen > P::STROKE[i] {
                nf += 2e7 * (pen - P::STROKE[i]);
            }
            nf = max(0.0, nf);
            let st = if i == 0 { self.steer } else { 0.0 };
            let mut d = Vector3::new(m::sin(st), 0.0, -m::cos(st)).apply_quaternion(self.q);
            d.y = 0.0;
            let d = d.normalize();
            let l = Vector3::new(-d.z, 0.0, d.x);
            let vlat = pv.dot(l);
            let vlong = pv.dot(d);
            let mu = 0.8;
            let brk = (if i == 1 || i == 3 {
                ctl.brake_l
            } else if i == 2 || i == 4 {
                ctl.brake_r
            } else {
                0.0
            }) * self.dm.map_or(1.0, |d| d.brakes);
            let mw = nf / grav / h;
            let flat = clamp(-vlat * mw * 0.5, -mu * nf, mu * nf);
            let bmax = 0.42 * clamp(brk, 0.0, 1.0) * nf; // (the JS's slip-anchor update is inside a comment: see the module doc)
            let fbk = -(vlong + self.slip[i] * 6.0) * mw * 0.5;
            if fbk.abs() > bmax {
                self.slip[i] = 0.0;
            }
            let flong = -0.015 * nf * m::tanh(vlong / 0.4) + clamp(fbk, -bmax, bmax);
            let f = Vector3::new(0.0, nf, 0.0).add_scaled_vector(l, flat).add_scaled_vector(d, flong);
            *fw = fw.add(f);
            *tw = tw.add(r.cross(f));
        }
        if let Some(ht) = self.hard_t
            && truthy(ht)
        {
            self.hard_t = Some(max(0.0, ht - h));
        }
        if any && !self.on_ground {
            let vy = self.vel.y;
            self.ev(Event { val: Some(vg), val2: Some(vy), ..Event::new("touchdown") });
        }
        if !any && self.on_ground {
            self.ev(Event::new("airborne"));
        }
        self.on_ground = any;
        any
    }
    fn hull(&mut self, env: &Env) {
        for i in 0..P::HULL.len() {
            let wp = self.world_point(P::HULL[i]);
            let gy = (env.ground_y)(wp.x, wp.z);
            if wp.y >= gy {
                continue;
            }
            if env.water.is_some_and(|w| w(wp.x, wp.z)) && gy <= 0.5 {
                let why = if self.tas < 40.0 && self.vel.y.abs() < 3.0 { "ditch" } else { "crash" };
                self.die(why);
                return;
            }
            let rel = self.vel.length();
            if (7..=10).contains(&i) && self.eng[i - 7].n > 0.1 {
                self.ev(Event { k: Some(i - 7), ..Event::new("propstrike") });
                self.eng[i - 7].hp = 0.0;
            }
            if rel > 12.0 || gy - wp.y > 0.8 {
                self.die("crash");
                return;
            }
            self.pos.y += gy - wp.y;
            if self.vel.y < 0.0 {
                self.vel.y *= 0.3;
            }
            self.ev(Event { i: Some(i), ..Event::new("scrape") });
        }
    }
    fn die(&mut self, why: &'static str) {
        if self.dead.is_some() {
            return;
        }
        self.dead = Some(why);
        self.ev(Event::new(why));
    }

    /// `A.autopilot(dt, cmd)`: flies the controls a pilot does; returns them (throttles, trim rate included).
    pub fn autopilot(&mut self, dt: f64, cmd: &ApCmd) -> Ctl {
        let ang_diff = |x: f64, y: f64| {
            let mut d = (y - x) % (2.0 * PI);
            if d > PI {
                d -= 2.0 * PI;
            }
            if d < -PI {
                d += 2.0 * PI;
            }
            d
        };
        let att = self.attitude();
        let v = max(self.tas, 10.0);
        let e =
            ang_diff(if m::hypot2(self.vel.x, self.vel.z) > 5.0 { self.track() } else { self.heading() }, cmd.track);
        let bmax = cmd.bank_max.unwrap_or(if self.flap > 0.2 { 0.44 } else { 0.52 });
        let bank_want = clamp(-e * 2.2, -bmax, bmax);
        let roll = clamp((bank_want - att.1) * 2.4 - self.w.x * 1.6, -1.0, 1.0);
        let vs_max = cmd.vs_max.unwrap_or(5.0);
        let mut vs_w = clamp((cmd.alt - self.pos.y) * 0.22, -vs_max, vs_max);
        let s = &mut self.ap;
        let kdot = (self.kias - s.k_prev.unwrap_or(self.kias)) / max(dt, 1e-3);
        s.k_prev = Some(self.kias);
        let kd0 = s.k_dot.unwrap_or(0.0);
        s.k_dot = Some(kd0 + (kdot - kd0) * min(1.0, dt * 2.0));
        if cmd.flc && (cmd.alt - self.pos.y).abs() > 40.0 {
            let vs_f = clamp(s.vs_f.unwrap_or(self.vel.y) + (self.kias - cmd.kias) * 0.04 * dt, -vs_max, vs_max);
            s.vs_f = Some(vs_f);
            let vs_s = clamp(vs_f + (self.kias - cmd.kias) * 0.18 + s.k_dot.unwrap() * 0.8, -vs_max, vs_max);
            vs_w = if m::sign(cmd.alt - self.pos.y) > 0.0 {
                min(vs_w, max(0.3, vs_s))
            } else {
                max(vs_w, min(-0.3, vs_s))
            };
        } else {
            s.vs_f = Some(self.vel.y);
        }
        let vs_want = vs_w;
        let vs_err = vs_want - self.vel.y;
        let gam_want = m::asin(clamp(vs_want / v, -0.3, 0.3));
        s.i = clamp(s.i + vs_err * 0.004 * dt, -0.15, 0.15);
        let th_want = gam_want + clamp(self.alpha, -0.1, 0.25) * 0.9 + s.i + vs_err * 0.012;
        let q_want = clamp((th_want - att.0) * 1.2, -0.12, 0.12)
            + (1.0 / max(0.5, m::cos(att.1)) - 1.0) * 9.8 / v * m::sin(att.1.abs());
        let mut iq = clamp(or0(s.iq) + (q_want - self.w.y) * 1.5 * dt, -0.7, 0.7);
        let pitch = clamp((q_want - self.w.y) * 9.0 + iq, -1.0, 1.0);
        let trim_rate = clamp(iq * 2.5, -1.0, 1.0) * (if iq.abs() > 0.03 { 1.0 } else { 0.0 });
        if truthy(trim_rate) {
            iq -= trim_rate * 0.12 * dt * TRIM_E / LIM_ELE_UP * 1.0;
        }
        s.iq = Some(iq);
        let sp_err = cmd.kias - self.kias;
        s.it = clamp(s.it + sp_err * 0.0025 * dt, -0.4, 0.6);
        let mut thr = clamp(0.35 + s.it + sp_err * 0.03 - self.vel.y * 0.01, 0.0, 1.0);
        let mut tq = 0.0;
        for en in &self.eng {
            if en.run {
                tq = max(tq, en.torque);
            }
        }
        let s = &mut self.ap;
        if tq > 18800.0 {
            s.it -= (tq - 18800.0) * 2e-6;
            thr = min(thr, s.thr - 0.02);
        }
        s.thr += clamp(thr - s.thr, -0.5 * dt, 0.5 * dt);
        s.ir = clamp(s.ir + self.beta * 3.0 * dt, -0.8, 0.8);
        let yaw = clamp(self.beta * 6.0 + s.ir - self.w.z * 0.5, -1.0, 1.0);
        Ctl { pitch, roll, yaw, throttle: Some([s.thr; 4]), trim_rate, ..Ctl::default() }
    }
}
