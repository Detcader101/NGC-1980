//! SR-71A: port of `game/js/units/air/sr71fm.js` (`SR71`, `aero`, `j58`, `spikeSched`, `isaFromSigma`, `sigmaOfFt`,
//! `worldHOfFt`, `createSR71Sim` with its autopilot). J58s with inlet spikes, bypass doors, unstarts and restarts,
//! afterburner fill, CIT; the delta's vortex lift and transonic drag rise; elevons, SAS, the surface limiter; gear,
//! drag chute, skin temperature, fuel leaks and refuelling. Numbers and tags in the JS.
//!
//! Randomness: the JS draws unstarts from `A.rand` (`Math.random` unless the host seeds it); here `rng` is a
//! mulberry32 the caller seeds (the golden exporter gives the JS sim the same generator).
//!
//! JS defect carried: as in c130fm.js, the wheel brakes' slip-anchor update is inside the comment at the end of the
//! `bmax` line, so `slip` never builds up.

use crate::airframe::{atm, rho_at};
use crate::{from_f, max, min, or0, to_f, truthy};
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use std::f64::consts::PI;

pub const KT: f64 = 1.94384;
pub const FT: f64 = 3.28084;
pub const LB: f64 = 2.20462;
pub const FPM: f64 = 196.85;
pub fn k_eq() -> f64 {
    (atm::RHO0 / atm::RHO_SL).sqrt()
}
/// sr71fm.js `clamp`: `Math.min(b, Math.max(a, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
#[inline]
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
#[inline]
fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn pl(pts: &[[f64; 2]], x: f64) -> f64 {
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
const D2R: f64 = PI / 180.0;

/// `isaFromSigma(sig)`: the ISA altitude (m) and temperature (K) with that density ratio.
pub fn isa_from_sigma(sig: f64) -> (f64, f64) {
    let s11 = 0.29707;
    if sig >= s11 {
        let d = (1.0 - m::pow(sig, 1.0 / 4.2559)) / 2.25577e-5;
        return (d, 288.15 - 0.0065 * d);
    }
    let d = 11000.0 - 6341.6 * m::log(sig / s11);
    (d, if d < 20000.0 { 216.65 } else { 216.65 + 0.001 * (d - 20000.0) })
}
/// `sigmaOfFt(ft)`.
pub fn sigma_of_ft(ft: f64) -> f64 {
    let d = ft / FT;
    if d < 11000.0 { m::pow(1.0 - 2.25577e-5 * d, 4.2559) } else { 0.29707 * m::exp(-(d - 11000.0) / 6341.6) }
}
/// `worldHOfFt(ft)`: the world height with the density of that altitude.
pub fn world_h_of_ft(ft: f64) -> f64 {
    -atm::H * m::log(sigma_of_ft(ft))
}

/// `SR71`.
pub mod spec {
    use super::LB;
    pub const LENGTH: f64 = 32.74;
    pub const SPAN: f64 = 16.947;
    pub const S: f64 = 149.1;
    pub const B: f64 = 16.947;
    pub const C: f64 = 12.06;
    pub const EMPTY: f64 = 60000.0 / LB;
    pub const FUEL_MAX: f64 = 80000.0 / LB;
    pub const MTOW: f64 = 140000.0 / LB;
    pub const RTB_FUEL: f64 = 18000.0 / LB;
    pub const I50: [f64; 3] = [7.2e5, 4.4e6, 4.8e6];
    pub const T_AB0: f64 = 25500.0 * 4.44822;
    pub const T_AB_PER_KT: f64 = 13.0 * 4.44822;
    pub const MIL_FRAC: f64 = 0.69;
    pub const MIN_AB: f64 = 0.85;
    pub const MIN_AB_HI: f64 = 0.55;
    pub const IDLE_FRAC: f64 = 0.06;
    pub const ENG_X: [f64; 2] = [-4.226, 4.226];
    pub const ENG_Y: f64 = 0.10;
    pub const GEAR: [[f64; 3]; 3] = [[0.0, -1.93, -10.6], [-2.54, -1.93, 1.5], [2.54, -1.93, 1.5]];
    pub const K: [f64; 3] = [1.4e6, 5.2e6, 5.2e6];
    pub const DAMP: [f64; 3] = [1.6e5, 5.5e5, 5.5e5];
    pub const STROKE: [f64; 3] = [0.32, 0.36, 0.36];
    pub const HULL: [[f64; 3]; 10] = [
        [0.0, -0.5, -20.4],
        [0.0, -0.85, -8.0],
        [0.0, -0.95, 0.5],
        [0.0, 0.45, 11.4],
        [-8.4, -0.42, 7.3],
        [8.4, -0.42, 7.3],
        [-4.23, -0.95, -1.5],
        [4.23, -0.95, -1.5],
        [-3.6, 3.55, 9.0],
        [3.6, 3.55, 9.0],
    ];
    pub const KEAS_MAX: f64 = 450.0;
    pub const KEAS_MIN_SS: f64 = 310.0;
    pub const MACH_MAX: f64 = 3.3;
    pub const CIT_MAX: f64 = 427.0;
    pub const V_CHUTE: f64 = 210.0;
    pub const V_GEAR: f64 = 300.0;
    pub const V_TO: f64 = 210.0;
    pub const V_TD: f64 = 155.0;
    pub const CHUTE_CDS: f64 = 62.0;
    pub const SPIKE_START: f64 = 1.6;
    pub const SPIKE_FULL: f64 = 3.2;
}
use spec as P;
const L_EUP: f64 = 24.0 * D2R;
const L_EDN: f64 = 11.0 * D2R;
const L_ROLL: f64 = 12.0 * D2R;
const L_RUD: f64 = 20.0 * D2R;
const L_RUD_LIM: f64 = 10.0 * D2R;
const R_E: f64 = 30.0 * D2R;
const R_R: f64 = 40.0 * D2R;

const CD0_T: [[f64; 2]; 11] = [
    [0.0, 0.0095],
    [0.8, 0.0098],
    [0.92, 0.0122],
    [1.0, 0.0195],
    [1.1, 0.0228],
    [1.25, 0.0225],
    [1.6, 0.0195],
    [2.0, 0.0172],
    [2.5, 0.0138],
    [3.2, 0.0114],
    [3.5, 0.011],
];
const KP: f64 = 2.95;
const KV: f64 = 2.9;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cfg {
    pub gear: f64,
    pub rud: f64,
    pub extra: f64,
    pub flap_e: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Coeffs {
    pub cl: f64,
    pub cd: f64,
    pub cy: f64,
    pub burst: f64,
}
/// `aero(a, b, M, cfg)`.
pub fn aero(a: f64, b: f64, mach: f64, cfg: &Cfg) -> Coeffs {
    let sa = m::sin(a);
    let ca = m::cos(a);
    let burst = sstep(0.33, 0.55, a.abs());
    let sub = (KP * sa * ca * ca + KV * m::sign(sa) * sa * sa * ca) * (1.0 - 0.55 * burst)
        + burst * 0.55 * m::sin(2.0 * a) * 0.9;
    let cla = if mach > 1.15 { min(KP, 4.0 / (mach * mach - 1.0).sqrt()) } else { KP };
    let sup = cla * sa * ca;
    let ws = sstep(0.95, 1.3, mach);
    let cl = 0.015 + lerp(sub, sup, ws) + 0.25 * cfg.flap_e;
    let suction = lerp(0.25, 0.22, ws);
    let sb = m::sin(b);
    let cd =
        pl(&CD0_T, mach) + (cl * m::tan(a)).abs() * (1.0 - suction) + 0.4 * (sb * sb) + 0.015 * cfg.gear + cfg.extra;
    Coeffs { cl, cd, cy: -0.55 * b + 0.09 * cfg.rud, burst }
}
fn cma(mm: f64) -> f64 {
    lerp(-0.12, -0.16, sstep(1.0, 3.0, mm))
}
fn cmde(mm: f64) -> f64 {
    lerp(-0.34, -0.15, sstep(0.9, 2.5, mm))
}
const CMQ: f64 = -2.6;
const CM0: f64 = 0.004;
fn cnb(mm: f64) -> f64 {
    lerp(0.14, 0.045, sstep(1.2, 3.2, mm))
}
const CNR: f64 = -0.32;
fn cndr(mm: f64) -> f64 {
    lerp(0.075, 0.035, sstep(1.0, 3.0, mm))
}
const CNDA: f64 = 0.004;
fn clb(a: f64) -> f64 {
    -0.05 - 0.45 * a
}
const CLP: f64 = -0.24;
const CLR: f64 = 0.06;
fn clda(mm: f64) -> f64 {
    lerp(0.085, 0.04, sstep(1.0, 3.0, mm))
}
const CLDR: f64 = 0.008;

fn ram_f(mach: f64) -> f64 {
    let x = min(mach, 3.6);
    m::pow(1.0 + 0.2 * (x * x), 3.5) / (1.0 + 0.1 * mach + 0.2 * mach * mach) * (1.0 - 0.85 * sstep(3.25, 3.65, mach))
}
/// `j58(thr, M, sig, kias)`: thrust per engine.
pub fn j58(thr: f64, mach: f64, sig: f64, kias: f64) -> f64 {
    let tab = sig * (P::T_AB0 * ram_f(mach) + P::T_AB_PER_KT * min(kias, 250.0) * (1.0 - sstep(0.4, 0.9, mach)));
    let mil = tab * P::MIL_FRAC * clamp(1.0 - 0.17 * mach, 0.25, 1.0);
    let idle = tab * P::IDLE_FRAC * clamp(1.0 - 0.3 * mach, 0.1, 1.0);
    if thr <= 0.66 {
        return idle + (mil - idle) * m::pow(max(0.0, thr) / 0.66, 1.6);
    }
    let min_ab = P::MIN_AB_HI + (P::MIN_AB - P::MIN_AB_HI) * clamp((sig - 0.03) / 0.5, 0.0, 1.0);
    tab * (min_ab + (1.0 - min_ab) * (thr - 0.66) / 0.34)
}
fn tsfc(ab: bool, mach: f64) -> f64 {
    if ab { 2.2 + 0.15 * mach } else { 1.0 + 0.2 * mach }
}
/// `spikeSched(M)`.
pub fn spike_sched(mach: f64) -> f64 {
    clamp((mach - P::SPIKE_START) / (P::SPIKE_FULL - P::SPIKE_START), 0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Engine {
    pub n: f64,
    pub ab: f64,
    pub run: bool,
    pub start: f64,
    pub thrust: f64,
    pub ff: f64,
    pub egt: f64,
    pub nozzle: f64,
    pub spike: f64,
    pub bypass: f64,
    pub unstart: f64,
    pub restart: f64,
    pub cit: f64,
    pub over_t: f64,
    pub damaged: f64,
    pub thr: f64,
    pub ab_fill: Option<f64>,
    pub lit: Option<bool>,
    pub calm: Option<f64>,
}
/// `newEngine(running)`.
pub fn new_engine(running: bool) -> Engine {
    Engine {
        n: if running { 0.68 } else { 0.0 },
        ab: 0.0,
        run: running,
        start: 0.0,
        thrust: 0.0,
        ff: 0.0,
        egt: if running { 420.0 } else { 20.0 },
        nozzle: 0.8,
        spike: 0.0,
        bypass: 1.0,
        unstart: 0.0,
        restart: 0.0,
        cit: 15.0,
        over_t: 0.0,
        damaged: 0.0,
        thr: 0.0,
        ab_fill: None,
        lit: None,
        calm: None,
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surf {
    pub elev_l: f64,
    pub elev_r: f64,
    pub pitch: f64,
    pub roll: f64,
    pub rud: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chute {
    Stowed,
    Deployed,
    Failed,
    Jettisoned,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApPitch {
    Att,
    Keas,
    Mach,
    Alt,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ap {
    pub on: bool,
    pub pitch: ApPitch,
    /// 'att' (false) or 'hdg' (true)
    pub roll_hdg: bool,
    pub keas: f64,
    pub mach: f64,
    pub alt: f64,
    pub hdg: f64,
    pub att: f64,
    pub bank: f64,
    pub i: f64,
    pub last: Option<ApPitch>,
    pub g: Option<f64>,
    pub k_prev: Option<f64>,
    pub k_dot: Option<f64>,
    pub m_prev: Option<f64>,
    pub m_dot: Option<f64>,
}
/// sr71damage.js effects (`A.dm`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dm {
    pub thrust: [f64; 2],
    pub unstart_hz: [f64; 2],
    pub spike_stuck: [bool; 2],
    pub no_restart: [bool; 2],
    pub egt: [f64; 2],
    pub rate: f64,
    pub gear_rate: f64,
    pub steer: bool,
    pub brakes: f64,
    pub gear_tol: f64,
    pub chute_bad: bool,
    pub drag: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub e: &'static str,
    pub k: Option<usize>,
    /// g / vy / vg / kias
    pub val: Option<f64>,
    pub val2: Option<f64>,
    pub val3: Option<f64>,
    pub i: Option<usize>,
}
impl Event {
    fn new(e: &'static str) -> Event {
        Event { e, k: None, val: None, val2: None, val3: None, i: None }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ctl {
    pub pitch: f64,
    pub roll: f64,
    pub yaw: f64,
    pub throttle: Option<[f64; 2]>,
    pub brake_l: f64,
    pub brake_r: f64,
    pub trim_rate: f64,
}
/// `A.rand`: the JS default is `Math.random`; the golden exporter gives the sim a mulberry32, the bench `() => 1`.
#[derive(Clone, Debug)]
pub enum Rand {
    Mulberry(Mulberry32),
    Const(f64),
}
impl Rand {
    pub fn draw(&mut self) -> f64 {
        match self {
            Rand::Mulberry(r) => r.next_f64(),
            Rand::Const(v) => *v,
        }
    }
}
/// `reset`'s options (`o`): the JS defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResetOpts {
    pub pitch: f64,
    pub running: bool,
    pub thr: f64,
    pub gear: f64,
    pub trim: f64,
    pub fuel: Option<f64>,
    pub skin_t: f64,
}
impl Default for ResetOpts {
    fn default() -> ResetOpts {
        ResetOpts { pitch: 0.0, running: true, thr: 0.5, gear: 0.0, trim: 0.0, fuel: None, skin_t: 15.0 }
    }
}
pub struct Env<'a> {
    pub ground_y: &'a dyn Fn(f64, f64) -> f64,
    pub water: Option<&'a dyn Fn(f64, f64) -> bool>,
}

/// `createSR71Sim(GRAV)` (the JS default is 9.80665).
#[derive(Clone, Debug)]
pub struct Sr71 {
    pub grav: f64,
    pub pos: Vector3,
    pub vel: Vector3,
    pub q: Quaternion,
    pub w: Vector3,
    pub eng: [Engine; 2],
    pub fuel: f64,
    pub surf: Surf,
    pub trim: f64,
    pub gear: f64,
    pub gear_cmd: f64,
    pub chute: Chute,
    pub canopy: f64,
    pub canopy_cmd: f64,
    pub steer: f64,
    pub wow: [f64; 3],
    pub slip: [f64; 3],
    pub on_ground: bool,
    pub events: Vec<Event>,
    pub dead: Option<&'static str>,
    pub alpha: f64,
    pub beta: f64,
    pub tas: f64,
    pub eas: f64,
    pub kias: f64,
    pub keas: f64,
    pub mach: f64,
    pub qbar: f64,
    pub nz: f64,
    pub ny: f64,
    pub rho: f64,
    pub sigma: f64,
    pub alt_ft: f64,
    pub isa_t: f64,
    pub cit: f64,
    pub skin_t: f64,
    pub burst: f64,
    /// 'auto' (true) or manual
    pub spike_auto: bool,
    pub spike_manual: [f64; 2],
    pub restart_arm: bool,
    pub sas: [bool; 3],
    pub limiter: bool,
    pub rand: Rand,
    pub leak: f64,
    pub refuel: f64,
    pub t_sim: f64,
    pub strut: [f64; 3],
    pub wheel_rot: f64,
    pub nz_max: f64,
    pub nz_min: f64,
    pub overspeed_t: f64,
    pub damage: f64,
    pub dm: Option<Dm>,
    pub ap: Ap,
    pub gear_t: Option<f64>,
    pub over_g: Option<bool>,
    pub os_ev: Option<bool>,
    pub hard_t: Option<f64>,
    pub tyre_ev: Option<bool>,
    pub chute_infl: Option<f64>,
    pub force_unstart: Option<usize>,
}

impl Sr71 {
    pub fn new(grav: f64, seed: u32) -> Sr71 {
        Sr71 {
            grav,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            q: Quaternion::IDENTITY,
            w: Vector3::ZERO,
            eng: [new_engine(true); 2],
            fuel: 50000.0 / LB,
            surf: Surf::default(),
            trim: 0.0,
            gear: 1.0,
            gear_cmd: 1.0,
            chute: Chute::Stowed,
            canopy: 0.0,
            canopy_cmd: 0.0,
            steer: 0.0,
            wow: [0.0; 3],
            slip: [0.0; 3],
            on_ground: false,
            events: vec![],
            dead: None,
            alpha: 0.0,
            beta: 0.0,
            tas: 0.0,
            eas: 0.0,
            kias: 0.0,
            keas: 0.0,
            mach: 0.0,
            qbar: 0.0,
            nz: 1.0,
            ny: 0.0,
            rho: atm::RHO0,
            sigma: 1.0,
            alt_ft: 0.0,
            isa_t: 288.0,
            cit: 15.0,
            skin_t: 15.0,
            burst: 0.0,
            spike_auto: true,
            spike_manual: [0.0; 2],
            restart_arm: true,
            sas: [true; 3],
            limiter: true,
            rand: Rand::Mulberry(Mulberry32::new(seed)),
            leak: 0.0,
            refuel: 0.0,
            t_sim: 0.0,
            strut: [0.0; 3],
            wheel_rot: 0.0,
            nz_max: 1.0,
            nz_min: 1.0,
            overspeed_t: 0.0,
            damage: 0.0,
            dm: None,
            ap: Ap {
                on: false,
                pitch: ApPitch::Att,
                roll_hdg: false,
                keas: 450.0,
                mach: 3.2,
                alt: 0.0,
                hdg: 0.0,
                att: 0.0,
                bank: 0.0,
                i: 0.0,
                last: None,
                g: None,
                k_prev: None,
                k_dot: None,
                m_prev: None,
                m_dot: None,
            },
            gear_t: None,
            over_g: None,
            os_ev: None,
            hard_t: None,
            tyre_ev: None,
            chute_infl: None,
            force_unstart: None,
        }
    }
    pub fn mass(&self) -> f64 {
        P::EMPTY + self.fuel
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
    pub fn heading(&self) -> f64 {
        let f = self.forward();
        m::atan2(-f.x, -f.z)
    }
    pub fn total_thrust(&self) -> f64 {
        self.eng[0].thrust + self.eng[1].thrust
    }
    fn ev(&mut self, e: Event) {
        self.events.push(e);
    }
    /// `reset(p, yaw, speed, o)`.
    pub fn reset(&mut self, p: Vector3, yaw: f64, speed: f64, o: &ResetOpts) {
        let running = o.running;
        self.q = Quaternion::from_euler(Euler::new(o.pitch, yaw, 0.0, Order::YXZ));
        self.pos = p;
        self.w = Vector3::ZERO;
        self.vel = Vector3::new(-m::sin(yaw) * speed, 0.0, -m::cos(yaw) * speed);
        self.eng = [new_engine(running), new_engine(running)];
        for e in &mut self.eng {
            e.thr = o.thr;
            e.n = if !running { 0.0 } else { 0.95 };
        }
        let sig = rho_at(p.y) / atm::RHO0;
        let t = isa_from_sigma(sig).1;
        let mach = speed * k_eq() / (1.4 * 287.05 * t).sqrt();
        for e in &mut self.eng {
            e.spike = spike_sched(mach);
            e.ab = if o.thr > 0.66 { 1.0 } else { 0.0 };
            e.ab_fill = Some(if truthy(e.ab) { 99.0 } else { 0.0 });
            e.n = if !running { 0.0 } else { max(e.n, if o.thr > 0.66 { 1.0 } else { e.n }) };
        }
        self.gear = o.gear;
        self.gear_cmd = o.gear;
        self.chute = Chute::Stowed;
        self.trim = o.trim;
        self.surf = Surf::default();
        if let Some(f) = o.fuel {
            self.fuel = f;
        }
        self.on_ground = false;
        self.wow = [0.0; 3];
        self.slip = [0.0; 3];
        self.dead = None;
        self.events.clear();
        self.nz_max = 1.0;
        self.nz_min = 1.0;
        self.damage = 0.0;
        self.leak = 0.0;
        self.skin_t = o.skin_t;
        self.ap.on = false;
    }
    /// `resetGround(x, gy, z, yaw, o)`: `o` with gear 1 and thr 0.
    pub fn reset_ground(&mut self, x: f64, gy: f64, z: f64, yaw: f64, o: &ResetOpts) {
        let running = o.running;
        self.reset(Vector3::new(x, gy + 1.97 - 0.045, z), yaw, 0.0, &ResetOpts { gear: 1.0, thr: 0.0, ..*o });
        self.on_ground = true;
        for e in &mut self.eng {
            e.thr = 0.0;
            e.n = if !running { 0.0 } else { 0.68 };
        }
        if !running {
            for e in &mut self.eng {
                let (fill, lit, calm) = (e.ab_fill, e.lit, e.calm);
                *e = new_engine(false);
                // Object.assign keeps the fields newEngine does not name
                e.ab_fill = fill;
                e.lit = lit;
                e.calm = calm;
            }
        }
    }
    pub fn start_engine(&mut self, k: usize) -> bool {
        let e = self.eng[k];
        if e.run || e.start > 0.0 {
            return false;
        }
        self.eng[k].start = 0.001;
        self.ev(Event { k: Some(k), ..Event::new("start") });
        true
    }
    pub fn stop_engine(&mut self, k: usize) {
        self.eng[k].run = false;
        self.eng[k].start = 0.0;
        self.ev(Event { k: Some(k), ..Event::new("shutdown") });
    }
    pub fn deploy_chute(&mut self) -> bool {
        if self.chute != Chute::Stowed {
            return false;
        }
        if self.kias > P::V_CHUTE + 15.0 {
            self.chute = Chute::Failed;
            self.ev(Event::new("chuteFail"));
            return false;
        }
        if self.dm.is_some_and(|d| d.chute_bad) {
            self.chute = Chute::Failed;
            self.ev(Event::new("chuteFail"));
            return false;
        }
        self.chute = Chute::Deployed;
        self.ev(Event::new("chute"));
        true
    }
    pub fn jettison_chute(&mut self) {
        if self.chute == Chute::Deployed {
            self.chute = Chute::Jettisoned;
            self.ev(Event::new("chuteJett"));
        }
    }
    /// `step(dt, ctl, env)`: substeps of at most 1/200 s.
    pub fn step(&mut self, dt: f64, ctl: &Ctl, env: &Env) -> &[Event] {
        self.events.clear();
        let n = max(1.0, (dt / (1.0 / 200.0)).ceil());
        let h = dt / n;
        let mut i = 0.0;
        while i < n && self.dead.is_none() {
            self.sub(h, ctl, env);
            i += 1.0;
        }
        &self.events
    }

    fn engines(&mut self, h: f64, ctl: &Ctl) {
        let mach = self.mach;
        let sig = self.sigma;
        self.cit = self.isa_t * (1.0 + 0.2 * mach * mach) - 273.15;
        for k in 0..2 {
            let thr = clamp(ctl.throttle.map_or(0.5, |t| t[k]), 0.0, 1.0);
            self.eng[k].thr = thr;
            if self.eng[k].start > 0.0 {
                let e = &mut self.eng[k];
                e.start += h;
                e.n = min(0.68, e.n + h * (if e.start < 18.0 { 0.017 } else { 0.03 }));
                if e.n >= 0.30 && e.lit != Some(true) {
                    e.lit = Some(true);
                    self.ev(Event { k: Some(k), ..Event::new("teb") });
                }
                let e = &mut self.eng[k];
                if e.n >= 0.67 {
                    e.run = true;
                    e.start = 0.0;
                    e.lit = Some(false);
                    self.ev(Event { k: Some(k), ..Event::new("running") });
                }
            }
            if self.fuel <= 0.0 && self.eng[k].run {
                self.eng[k].run = false;
                self.ev(Event { k: Some(k), ..Event::new("flameout") });
            }
            let fill = 3.0 + 4.0 * (1.0 - self.sigma);
            let dm = self.dm;
            let (spike_auto, manual) = (self.spike_auto, self.spike_manual[k]);
            let e = &mut self.eng[k];
            let n_t = if e.run {
                0.68 + 0.32 * clamp(thr / 0.66, 0.0, 1.0)
            } else if e.start > 0.0 {
                e.n
            } else {
                max(0.0, e.n - h * 0.05)
            };
            e.n += clamp(n_t - e.n, -h / 2.5, h / 3.0);
            let ab_cmd = if e.run && thr > 0.66 && e.n > 0.95 { 1.0 } else { 0.0 };
            e.ab_fill = Some(if truthy(ab_cmd) { or0(e.ab_fill) + h } else { 0.0 });
            e.ab += clamp(
                (if truthy(ab_cmd) && e.ab_fill.unwrap() > fill * 0.6 { 1.0 } else { 0.0 }) - e.ab,
                -h / 0.8,
                h / (fill * 0.4),
            );
            let stuck = dm.is_some_and(|d| d.spike_stuck[k]);
            let want = if stuck {
                e.spike
            } else if spike_auto {
                spike_sched(mach)
            } else {
                manual
            };
            let mut restarted = false;
            if e.restart > 0.0 {
                e.restart -= h;
                if !stuck {
                    e.spike += clamp(0.0 - e.spike, -h / 1.2, h / 1.2);
                }
                e.bypass = min(1.0, e.bypass + h);
                if e.restart <= 0.0 && truthy(e.unstart) && !dm.is_some_and(|d| d.no_restart[k]) {
                    e.unstart = 0.0;
                    restarted = true;
                }
            } else {
                e.spike += clamp(want - e.spike, -h / 2.5, h / 2.5);
                e.bypass += clamp(
                    (if mach < 1.4 { 1.0 } else { 0.15 + 0.4 * (1.0 - spike_sched(mach)) }) - e.bypass,
                    -h / 2.0,
                    h / 2.0,
                );
            }
            e.calm = Some(max(0.0, or0(e.calm) - h));
            if e.restart > 0.0 {
                e.calm = Some(4.0);
            }
            if restarted {
                self.ev(Event { k: Some(k), ..Event::new("restarted") });
            }
            let e = self.eng[k];
            if !truthy(e.unstart) && e.run && mach > 2.2 && e.calm.unwrap() <= 0.0 {
                let mis = (e.spike - spike_sched(mach)).abs();
                let a = self.alpha * 57.3;
                let b = (self.beta * 57.3).abs();
                let hz = (if !self.spike_auto && mis > 0.22 { 3.0 } else { 0.0 })
                    + (if a > 10.0 { (a - 10.0) * 0.6 } else { 0.0 })
                    + (if b > 2.5 { (b - 2.5) * 0.8 } else { 0.0 })
                    + 1.0 / 2400.0
                    + (if self.force_unstart == Some(k) { 1e6 } else { 0.0 })
                    + dm.map_or(0.0, |d| d.unstart_hz[k]);
                if self.rand.draw() < hz * h {
                    self.eng[k].unstart = 1.0;
                    self.ev(Event { k: Some(k), ..Event::new("unstart") });
                    self.force_unstart = None;
                    if self.restart_arm {
                        for f in &mut self.eng {
                            f.restart = max(f.restart, 3.5);
                        }
                    }
                }
            }
            // thrust
            let (kias, cit, fuel) = (self.kias, self.cit, self.fuel);
            let e = &mut self.eng[k];
            let base = if e.run || e.n > 0.2 { j58(thr, mach, sig, kias) } else { 0.0 };
            let spool = if e.run { sstep(0.6, 1.0, e.n) } else { e.n * 0.2 };
            let dry = if e.run || e.n > 0.2 { j58(min(thr, 0.66), mach, sig, kias) } else { 0.0 };
            let mut t = lerp(dry, base, if truthy(ab_cmd) { e.ab } else { 0.0 }) * spool;
            if truthy(e.unstart) {
                t *= 0.22;
            }
            if truthy(e.damaged) {
                t *= 0.5;
            }
            if let Some(d) = dm {
                t *= d.thrust[k];
            }
            e.thrust = max(0.0, t);
            e.ff = if e.run {
                max(1800.0, (e.thrust / 4.44822) * tsfc(e.ab > 0.5, mach) * (if truthy(e.unstart) { 2.5 } else { 1.0 }))
            } else {
                0.0
            };
            let ff = e.ff;
            let new_fuel = max(0.0, fuel - ff / LB / 3600.0 * h / k_eq());
            let egt_t = if e.run {
                380.0
                    + 440.0 * sstep(0.68, 1.0, e.n)
                    + 30.0 * e.ab
                    + max(0.0, cit - 400.0) * 2.0
                    + (if truthy(e.unstart) { 120.0 } else { 0.0 })
                    + dm.map_or(0.0, |d| d.egt[k])
            } else {
                20.0 + 200.0 * e.n
            };
            e.egt += (egt_t - e.egt) * min(1.0, h * 0.8);
            e.nozzle = if e.ab > 0.1 { 0.5 + 0.5 * e.ab } else { 0.35 + 0.2 * (1.0 - e.n) };
            e.cit = cit;
            let mut dmg_ev = false;
            if cit > P::CIT_MAX {
                e.over_t += h;
                if e.over_t > 30.0 && !truthy(e.damaged) {
                    e.damaged = 1.0;
                    dmg_ev = true;
                }
            } else {
                e.over_t = max(0.0, e.over_t - h * 0.2);
            }
            self.fuel = new_fuel;
            if dmg_ev {
                self.ev(Event { k: Some(k), ..Event::new("engineDamage") });
            }
        }
    }

    fn sub(&mut self, h: f64, ctl: &Ctl, env: &Env) {
        let mass = self.mass();
        let km = mass / 50000.0;
        let ii = [P::I50[0] * (0.5 + 0.5 * km), P::I50[1] * (0.6 + 0.4 * km), P::I50[2] * (0.6 + 0.4 * km)];
        let grav = self.grav;
        self.rho = rho_at(self.pos.y);
        self.sigma = self.rho / atm::RHO0;
        let (d, t) = isa_from_sigma(max(1e-5, self.sigma));
        self.alt_ft = d * FT;
        self.isa_t = t;
        let iq = self.q.invert();
        let vb = to_f(self.vel.apply_quaternion(iq));
        let vv = vb.length();
        let a = if vv > 1.0 { m::atan2(vb.z, vb.x) } else { 0.0 };
        let b = if vv > 1.0 { m::asin(clamp(vb.y / vv, -1.0, 1.0)) } else { 0.0 };
        let qb = 0.5 * self.rho * vv * vv;
        let vr = vv * k_eq();
        let a_snd = (1.4 * 287.05 * self.isa_t).sqrt();
        self.alpha = a;
        self.beta = b;
        self.tas = vv;
        self.qbar = qb;
        self.eas = (2.0 * qb / atm::RHO_SL).sqrt();
        self.keas = self.eas * KT;
        self.mach = vr / a_snd;
        self.kias = self.keas * (1.0 + 0.125 * (1.0 - self.sigma) * (self.mach * self.mach));
        let trec = self.isa_t * (1.0 + 0.18 * self.mach * self.mach) - 273.15;
        self.skin_t += (trec - self.skin_t) * min(1.0, h / (if self.skin_t < trec { 240.0 } else { 1800.0 }));
        let gr = self.dm.map_or(1.0, |d| d.gear_rate);
        self.gear += clamp(self.gear_cmd - self.gear, -h / 12.0 * gr, h / 12.0 * gr);
        if self.gear > 0.02 && self.keas > P::V_GEAR + 30.0 && !self.gear_t.is_some_and(truthy) {
            self.gear_t = Some(1.0);
            self.ev(Event::new("gearOverspeed"));
            self.damage += 0.02;
        } else if self.keas < P::V_GEAR {
            self.gear_t = Some(0.0);
        }
        self.canopy += clamp(self.canopy_cmd - self.canopy, -h / 4.0, h / 4.0);
        self.trim = clamp(self.trim + clamp(ctl.trim_rate, -1.0, 1.0) * 0.1 * h, -0.6, 0.6);
        let mut pc = clamp(ctl.pitch, -1.0, 1.0);
        let mut rc = clamp(ctl.roll, -1.0, 1.0);
        let yc = clamp(ctl.yaw, -1.0, 1.0);
        let has_stick = pc.abs() > 0.02 || rc.abs() > 0.02;
        if self.ap.on
            && !self.on_ground
            && let Some((p, r)) = self.autopilot(h, has_stick)
        {
            pc = p;
            rc = r;
        }
        let gear_ = clamp(7000.0 / max(qb, 7000.0), 0.4, 1.0);
        let gear_r = clamp(9000.0 / max(qb, 9000.0), 0.55, 1.0);
        let (p_, q_, r_) = (self.w.x, self.w.y, self.w.z);
        let kd = clamp(4000.0 / max(qb, 1500.0), 0.15, 1.6);
        let pitch_cmd = (if pc >= 0.0 { pc * L_EUP } else { pc * L_EDN }) * gear_
            + self.trim * L_EUP
            + (if self.sas[0] { -0.55 * q_ * kd } else { 0.0 });
        let roll_cmd = rc * L_ROLL * gear_r + (if self.sas[1] { -0.18 * p_ * kd } else { 0.0 });
        let rud_max = if self.limiter && self.mach > 0.5 { L_RUD_LIM } else { L_RUD };
        let rud_cmd = clamp(
            yc * rud_max + (if self.sas[2] { -0.9 * (r_ - 0.0) * kd + 0.35 * m::sin(b) } else { 0.0 }),
            -rud_max,
            rud_max,
        );
        let rk = self.dm.map_or(1.0, |d| d.rate);
        let act = |cur: f64, cmd: f64, lo: f64, hi: f64, rate: f64| {
            cur + clamp(clamp(cmd, -lo, hi) - cur, -rate * rk * h, rate * rk * h)
        };
        self.surf.pitch = act(self.surf.pitch, pitch_cmd, L_EDN, L_EUP, R_E);
        self.surf.roll = act(self.surf.roll, roll_cmd, L_ROLL, L_ROLL, R_E);
        self.surf.rud = act(self.surf.rud, rud_cmd, rud_max, rud_max, R_R);
        self.surf.elev_l = -self.surf.pitch + self.surf.roll;
        self.surf.elev_r = -self.surf.pitch - self.surf.roll;
        self.engines(h, ctl);
        // aerodynamic forces
        let chute = self.chute == Chute::Deployed;
        if chute && self.kias > P::V_CHUTE + 25.0 {
            self.chute = Chute::Failed;
            self.ev(Event::new("chuteFail"));
        }
        let cfg = Cfg {
            gear: self.gear,
            rud: self.surf.rud,
            flap_e: -self.surf.pitch * 0.35,
            extra: 0.006 * (self.eng[0].unstart + self.eng[1].unstart)
                + 0.002 * (self.eng[0].bypass + self.eng[1].bypass) * sstep(0.5, 1.2, self.mach)
                + (if self.canopy > 0.05 { 0.02 * self.canopy } else { 0.0 })
                + self.dm.map_or(0.0, |d| d.drag),
        };
        let c = aero(a, b, self.mach, &cfg);
        self.burst = c.burst;
        let mut fb = Vector3::ZERO;
        let mut mb = Vector3::ZERO;
        if vv > 0.5 {
            let uw = m::hypot2(vb.x, vb.z);
            let uw = if truthy(uw) { uw } else { 1.0 };
            let l = qb * P::S * c.cl;
            let dg = qb * P::S * c.cd
                + if chute {
                    let infl = min(1.0, or0(self.chute_infl) + h / 1.2);
                    self.chute_infl = Some(infl);
                    qb * P::CHUTE_CDS * infl
                } else {
                    self.chute_infl = Some(0.0);
                    0.0
                };
            let y = qb * P::S * c.cy;
            fb.x += l * vb.z / uw - dg * vb.x / vv;
            fb.y += y - dg * vb.y / vv;
            fb.z += -l * vb.x / uw - dg * vb.z / vv;
            let vrm = max(vr, 30.0);
            let ph = p_ * P::B / (2.0 * vrm);
            let qh = q_ * P::C / (2.0 * vrm);
            let rh = r_ * P::B / (2.0 * vrm);
            let mm = self.mach;
            let s = c.burst;
            let unst = (self.eng[1].unstart - self.eng[0].unstart) * 0.004;
            let cl = clb(a) * b
                + CLP * (1.0 - 0.5 * s) * ph
                + CLR * rh
                + clda(mm) * self.surf.roll * (1.0 - 0.4 * s)
                + CLDR * self.surf.rud
                + unst * 0.6
                + s * 0.01 * m::sin(self.t_sim * 1.3);
            let cm = CM0
                + cma(mm) * m::sin(a) * (1.0 + 0.5 * s)
                + CMQ * qh
                + cmde(mm) * -self.surf.pitch * (1.0 - 0.4 * s)
                + 0.01 * self.gear
                - 0.05 * s;
            let cn = cnb(mm) * (1.0 - 0.8 * s) * m::sin(b)
                + CNR * rh
                + cndr(mm) * self.surf.rud
                + CNDA * self.surf.roll
                + unst;
            mb = Vector3::new(qb * P::S * P::B * cl, qb * P::S * P::C * cm, qb * P::S * P::B * cn);
        }
        for k in 0..2 {
            let t = self.eng[k].thrust;
            fb.x += t;
            mb.z += -t * P::ENG_X[k];
            mb.y += -t * P::ENG_Y;
        }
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
        self.w.x += (mb.x + (ii[1] - ii[2]) * q_ * r_) / ii[0] * h;
        self.w.y += (mb.y + (ii[2] - ii[0]) * p_ * r_) / ii[1] * h;
        self.w.z += (mb.z + (ii[0] - ii[1]) * p_ * q_) / ii[2] * h;
        let ax = from_f(self.w);
        let ang = ax.length() * h;
        if ang > 1e-9 {
            self.q = self.q.multiply(Quaternion::from_axis_angle(ax.normalize(), ang)).normalize();
        }
        self.t_sim += h;
        if !self.on_ground {
            self.nz_max = max(self.nz_max, self.nz);
            self.nz_min = min(self.nz_min, self.nz);
        }
        let g_lim = if self.mach > 2.0 { 2.5 } else { 3.0 };
        if !self.on_ground && self.wow.iter().all(|&w| !truthy(w)) && self.nz > g_lim + 0.3 && self.over_g != Some(true)
        {
            self.over_g = Some(true);
            let g = self.nz;
            self.ev(Event { val: Some(g), ..Event::new("overstress") });
            self.damage += 0.05;
        } else if self.nz < g_lim {
            self.over_g = Some(false);
        }
        if self.keas > P::KEAS_MAX + 10.0 {
            self.overspeed_t += h;
            if self.overspeed_t > 0.5 && self.os_ev != Some(true) {
                self.os_ev = Some(true);
                self.ev(Event::new("overspeed"));
            }
            if self.keas > 520.0 {
                self.damage += h * 0.02;
            }
        } else {
            self.overspeed_t = 0.0;
            self.os_ev = Some(false);
        }
        self.leak = if self.on_ground && self.skin_t < 60.0 { 0.012 } else { 0.0 };
        self.fuel = max(0.0, self.fuel - self.leak * h);
        if self.refuel > 0.0 {
            self.fuel = min(P::FUEL_MAX, self.fuel + self.refuel * h);
        }
        self.hull(env);
    }

    /// The autopilot: pitch hold of KEAS / Mach / altitude / attitude, roll hold of heading / attitude; returns the
    /// stick (pitch, roll), or None when the pilot's stick overrides it.
    fn autopilot(&mut self, h: f64, override_: bool) -> Option<(f64, f64)> {
        if override_ {
            self.ap.i = 0.0;
            self.ap.last = None;
            return None;
        }
        let att = self.attitude();
        let v = max(1.0, self.vel.length());
        let gam = m::asin(clamp(self.vel.y / v, -1.0, 1.0));
        let (keas, mach, nz, heading, pos_y) = (self.keas, self.mach, self.nz, self.heading(), self.pos.y);
        let (wx, wy, grav) = (self.w.x, self.w.y, self.grav);
        let ap = &mut self.ap;
        if ap.last != Some(ap.pitch) {
            ap.last = Some(ap.pitch);
            ap.g = Some(gam);
            ap.i = 0.0;
        }
        let kd = (keas - ap.k_prev.unwrap_or(keas)) / h;
        ap.k_prev = Some(keas);
        ap.k_dot = Some(or0(ap.k_dot) + (kd - or0(ap.k_dot)) * min(1.0, h * 0.5));
        let md = (mach - ap.m_prev.unwrap_or(mach)) / h;
        ap.m_prev = Some(mach);
        ap.m_dot = Some(or0(ap.m_dot) + (md - or0(ap.m_dot)) * min(1.0, h * 0.5));
        let gc = match ap.pitch {
            ApPitch::Keas => {
                let e = keas - ap.keas;
                let g = clamp(ap.g.unwrap() + clamp(e * 0.00025, -0.003, 0.003) * h * 10.0, -0.35, 0.45);
                ap.g = Some(g);
                g + clamp(e * 0.0012 + ap.k_dot.unwrap() * 0.012, -0.06, 0.06)
            }
            ApPitch::Mach => {
                let e = mach - ap.mach;
                let g = clamp(ap.g.unwrap() + clamp(e * 0.08, -0.003, 0.003) * h * 10.0, -0.35, 0.45);
                ap.g = Some(g);
                g + clamp(e * 0.4 + ap.m_dot.unwrap() * 4.0, -0.06, 0.06)
            }
            ApPitch::Alt => {
                let vs = clamp((ap.alt - pos_y) * 0.04, -12.0, 12.0);
                m::asin(clamp(vs / v, -0.5, 0.5))
            }
            ApPitch::Att => gam + clamp(ap.att - att.0, -0.15, 0.15),
        };
        let vr = v * k_eq();
        let nzc = m::cos(gam) * m::pow(m::cos(att.1), -1.0) * 0.0
            + m::cos(gam) / max(0.5, m::cos(att.1))
            + clamp((gc - gam) * vr / grav / 3.0, -0.8, 1.3);
        let en = nzc - nz;
        ap.i = clamp(ap.i + en * h * 0.25, -0.6, 0.6);
        let pitch = clamp(en * 0.25 + ap.i - wy * 0.8, -0.8, 0.8);
        let mut bank_t = ap.bank;
        if ap.roll_hdg {
            let mut d = ap.hdg - heading;
            while d > PI {
                d -= 2.0 * PI;
            }
            while d < -PI {
                d += 2.0 * PI;
            }
            bank_t = clamp(-d * 1.5, -0.6, 0.6);
        }
        let roll = clamp((bank_t - att.1) * 2.0 - wx * 0.6, -0.5, 0.5);
        Some((pitch, roll))
    }

    fn gear_forces(&mut self, h: f64, ctl: &Ctl, env: &Env, fw: &mut Vector3, tw: &mut Vector3) -> bool {
        let ow = from_f(self.w).apply_quaternion(self.q);
        let mut any = false;
        let down = self.gear > 0.98;
        let vg = m::hypot2(self.vel.x, self.vel.z);
        self.steer = clamp(clamp(ctl.yaw, -1.0, 1.0) * lerp(0.7, 0.14, sstep(5.0, 30.0, vg)), -0.7, 0.7)
            * (if self.dm.is_some_and(|d| !d.steer) { 0.0 } else { 1.0 });
        let g_tol = self.dm.map_or(1.0, |d| d.gear_tol);
        let grav = self.grav;
        for i in 0..3 {
            let gp = P::GEAR[i];
            let r = Vector3::new(gp[0], gp[1], gp[2]).apply_quaternion(self.q);
            let wp = r.add(self.pos);
            let gy = (env.ground_y)(wp.x, wp.z);
            let pen = gy - wp.y;
            if !down || pen <= 0.0 {
                self.wow[i] = 0.0;
                self.strut[i] = max(0.0, self.strut[i] - h);
                continue;
            }
            if env.water.is_some_and(|w| w(wp.x, wp.z)) && gy <= 0.5 {
                self.die("ditch");
                return true;
            }
            any = true;
            let pv = ow.cross(r).add(self.vel);
            if !self.on_ground && pv.y < -4.5 * g_tol {
                self.ev(Event::new("gearcollapse"));
                self.die("crash");
                return true;
            }
            if !self.on_ground && pv.y < -2.6 * g_tol && !self.hard_t.is_some_and(truthy) {
                self.hard_t = Some(0.5);
                self.ev(Event { val: Some(pv.y), ..Event::new("hardland") });
            }
            let c = min(pen, P::STROKE[i]);
            self.wow[i] = c;
            self.strut[i] = c;
            let mut nf = P::K[i] * c - P::DAMP[i] * pv.y * (if pv.y < 0.0 { 1.0 } else { 0.4 });
            if pen > P::STROKE[i] {
                nf += 3e7 * (pen - P::STROKE[i]);
            }
            nf = max(0.0, nf);
            let st = if i == 0 { self.steer } else { 0.0 };
            let mut d = Vector3::new(m::sin(st), 0.0, -m::cos(st)).apply_quaternion(self.q);
            d.y = 0.0;
            let d = d.normalize();
            let l = Vector3::new(-d.z, 0.0, d.x);
            let vlat = pv.dot(l);
            let vlong = pv.dot(d);
            let mu = 0.75;
            let brk = if i == 1 {
                ctl.brake_l
            } else if i == 2 {
                ctl.brake_r
            } else {
                0.0
            };
            let mw = nf / grav / h;
            let flat = clamp(-vlat * mw * 0.5, -mu * nf, mu * nf);
            let bmax = 0.35 * clamp(brk, 0.0, 1.0) * nf * self.dm.map_or(1.0, |d| d.brakes); // (the slip-anchor update is inside the JS comment)
            let fbk = -(vlong + self.slip[i] * 6.0) * mw * 0.5;
            if fbk.abs() > bmax {
                self.slip[i] = 0.0;
            }
            let flong = -0.014 * nf * m::tanh(vlong / 0.4) + clamp(fbk, -bmax, bmax);
            let f = Vector3::new(0.0, nf, 0.0).add_scaled_vector(l, flat).add_scaled_vector(d, flong);
            *fw = fw.add(f);
            *tw = tw.add(r.cross(f));
            if vg * KT * k_eq() > 239.0 && self.tyre_ev != Some(true) {
                self.tyre_ev = Some(true);
                self.ev(Event::new("tyreLimit"));
            }
        }
        self.wheel_rot -= vg / 0.43 * h;
        if let Some(ht) = self.hard_t
            && truthy(ht)
        {
            self.hard_t = Some(max(0.0, ht - h));
        }
        if any && !self.on_ground {
            let (vy, kias) = (self.vel.y, self.kias);
            self.ev(Event { val: Some(vg), val2: Some(vy), val3: Some(kias), ..Event::new("touchdown") });
        }
        if !any && self.on_ground {
            let kias = self.kias;
            self.ev(Event { val3: Some(kias), ..Event::new("airborne") });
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
                self.die("crash");
                return;
            }
            if self.vel.length() > 8.0 || gy - wp.y > 0.5 {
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
}
