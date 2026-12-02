//! The parametric fixed-wing airframe: port of `game/js/units/air/airframe.js` (`createAirframe`, `aeroCoeffs`, `ATM`,
//! `rhoAt`, `DECKOPS`, `landFrame`, `landToShip`, `sasGearing`).
//!
//! The HORNET's flight model generalised: a parameter set ([`Params`]) and the per-type hooks the JS passes as
//! functions on that set (`config`, `aeroAt`, `hull`, `flapLock`, `engineHook`, `onReset`, `mass`, `storeDrag`) are
//! dispatched on [`Kind`]; [`crate::jet`] holds the Hornet's numbers, [`crate::tomcat`] the Tomcat's.
//!
//! World scale (jetfm.js): the air is 4x sea-level density (sound speed 170 m/s), so forces, g and EAS are real and true
//! speeds half. Frames: three.js axes for the airframe (x right, y up, nose -z); FRD body axes for the dynamics, and
//! `w` is (p, q, r) in FRD here (unlike the Huey).
//!
//! State the JS keeps in its closure (`flyT`, the SAS flyaway timer after a cat shot, and `tStep`) is kept in
//! [`Airframe`] (`fly_t`, `t_step`). Its per-sim scratch objects (`_m`, `_c`, `_cfg`, `st`) are written before they are
//! read in every substep, so they are locals.

use crate::tomcat;
use crate::{SurfVel, from_f, max, min, or0, to_f, truthy};
use ngc_core::jsmath as m;
use ngc_core::three::{Euler, Order, Quaternion, Vector3};

/// `ATM`: the game's air (4x sea-level density, sound at 170 m/s, scale height 6 km) and the real sea-level density.
pub mod atm {
    pub const RHO0: f64 = 4.9;
    pub const A0: f64 = 170.0;
    pub const H: f64 = 6000.0;
    pub const RHO_SL: f64 = 1.225;
}

/// The real atmosphere (ISA, troposphere and the stratosphere to 20 km) at a height in metres: (density kg/m3, speed
/// of sound m/s). Native (fm-audit): the airframe's [`AfTune::real_air`].
pub fn isa(h: f64) -> (f64, f64) {
    let h = h.clamp(0.0, 20000.0);
    let (t, p) = if h < 11000.0 {
        let t = 288.15 - 0.0065 * h;
        (t, 101325.0 * (t / 288.15).powf(5.25588))
    } else {
        (216.65, 22632.06 * (-(h - 11000.0) / 6341.62).exp())
    };
    (p / (287.053 * t), (1.4 * 287.053 * t).sqrt())
}

/// Native options beside the exact port (docs/ngc1980/findings/native-fm-audit.md). [`AfTune::source`] is what
/// airframe.js computes (the game's air: 4x sea-level density, sound at 170 m/s, true speeds half the real ones);
/// [`AfTune::native`] flies the same airframe in the real atmosphere (forces, g and EAS were already real, so the
/// true speeds, the Mach number and the turn radii become the real aircraft's). The program then passes the real
/// gravity (9.81) to [`Airframe::new`] and a deck whose catapult end speed is real (`DeckOps::cat_v` is a true speed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AfTune {
    pub real_air: bool,
}
impl AfTune {
    pub const fn source() -> AfTune {
        AfTune { real_air: false }
    }
    pub const fn native() -> AfTune {
        AfTune { real_air: true }
    }
}
impl Default for AfTune {
    fn default() -> Self {
        AfTune::source()
    }
}

pub const KT: f64 = 1.94384;
pub const FT: f64 = 3.28084;
pub const LB: f64 = 2.20462;

/// `DECKOPS`: the carrier deck (ship frame: x starboard, z aft, bow at -z): catapult track, arresting wires, and the
/// angled deck (USS Midway after SCB-101.66: 13.5 deg to port) whose landing frame crosses the ship's at `LAND_PIVOT`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeckOps {
    pub cat_x: f64,
    pub cat_z0: f64,
    pub cat_z1: f64,
    pub cat_v: f64,
    pub land_x: f64,
    pub wires: [f64; 4],
    pub runout: f64,
    /// `LAND_ANG` (0 = a straight deck)
    pub land_ang: f64,
    pub land_pivot: [f64; 2],
}
pub const DECKOPS: DeckOps = DeckOps {
    cat_x: -2.5,
    cat_z0: -6.0,
    cat_z1: -50.0,
    cat_v: 38.0,
    land_x: -2.5,
    wires: [44.0, 39.5, 35.0, 30.5],
    runout: 26.0,
    land_ang: 13.5 * std::f64::consts::PI / 180.0,
    land_pivot: [-2.5, 35.0],
};

/// airframe.js `clamp`: `Math.min(b, Math.max(a, v))` (NaN propagates; not hueyfm.js's).
#[inline]
pub fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
/// airframe.js `sstep`.
#[inline]
pub fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// `rhoAt(h)`: the game's air density at height h.
#[inline]
pub fn rho_at(h: f64) -> f64 {
    atm::RHO0 * m::exp(-max(0.0, h) / atm::H)
}

/// A carrier as a landing aircraft sees it (`env.carrier()`): position, heading, deck height (or a deck that heaves,
/// pitches and rolls: `deck_at`), attitude, and the landing-deck angle override (`landAng`).
#[derive(Clone, Copy)]
pub struct Carrier<'a> {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub deck: f64,
    pub deck_at: Option<&'a dyn Fn(f64, f64) -> f64>,
    /// `c.att`: { pitch, roll }
    pub att: Option<(f64, f64)>,
    /// `c.landAng` (`??` the deck's angle)
    pub land_ang: Option<f64>,
}

/// `landFrame(c, out, DK)`: the carrier with x, z, yaw moved onto the angled deck's landing frame.
pub fn land_frame<'a>(c: Carrier<'a>, dk: &DeckOps) -> Carrier<'a> {
    let a = c.land_ang.unwrap_or(dk.land_ang);
    if !truthy(a) {
        return c;
    }
    let ca = m::cos(a);
    let sa = m::sin(a);
    let u = dk.land_x;
    let v = dk.wires[2];
    let ox = dk.land_pivot[0] - (u * ca + v * sa);
    let oz = dk.land_pivot[1] - (-u * sa + v * ca);
    let co = m::cos(c.yaw);
    let si = m::sin(c.yaw);
    Carrier { x: c.x + ox * co + oz * si, z: c.z - ox * si + oz * co, yaw: c.yaw + a, land_ang: Some(0.0), ..c }
}
/// `landToShip(u, v, DK)`: a point of the landing frame (u across, v along: aft +) in the ship frame.
pub fn land_to_ship(u: f64, v: f64, dk: &DeckOps) -> [f64; 2] {
    let a = if truthy(dk.land_ang) { dk.land_ang } else { 0.0 };
    let ca = m::cos(a);
    let sa = m::sin(a);
    let u0 = dk.land_x;
    let v0 = dk.wires[2];
    let ox = dk.land_pivot[0] - (u0 * ca + v0 * sa);
    let oz = dk.land_pivot[1] - (-u0 * sa + v0 * ca);
    [ox + u * ca + v * sa, oz - u * sa + v * ca]
}

// ------------------------------------------------------------------------------------------------- aero
/// Deflection limits / rates of the stabilator, ailerons, rudder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surfaces3 {
    pub stab: f64,
    pub ail: f64,
    pub rud: f64,
}
/// An aerodynamic coefficient set `K` (names as in the JS).
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aero {
    pub CL0: f64,
    pub CLA: f64,
    pub CLMAX: f64,
    pub CLMIN: f64,
    pub DCL_FLAP: f64,
    pub DCL_LEF: f64,
    pub CLDE: f64,
    pub CD0: f64,
    pub KIND: f64,
    pub WAVE: f64,
    pub MW0: f64,
    pub MW1: f64,
    pub CD_GEAR: f64,
    pub CD_FLAP: f64,
    pub CD_LEF: f64,
    pub CD_BRAKE: f64,
    pub CD_STORE: f64,
    pub SEP0: f64,
    pub SEPF: f64,
    pub SEP1: f64,
    pub CMA: f64,
    pub CMQ: f64,
    pub CMDE: f64,
    pub CM0: f64,
    pub CLB: f64,
    pub CLP: f64,
    pub CLR: f64,
    pub CLDA: f64,
    pub CLDR: f64,
    pub CNB: f64,
    pub CNP: f64,
    pub CNR: f64,
    pub CNDA: f64,
    /// adverse yaw growing with AoA (`if (K.CNDA_A)`: 0 = absent)
    pub CNDA_A: f64,
    pub CNDR: f64,
    pub CYB: f64,
    pub CYDR: f64,
    pub LIM: Surfaces3,
    pub RATE: Surfaces3,
}

/// The configuration the coefficients see (`cfg`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cfg {
    pub flap: f64,
    pub lef: f64,
    pub gear: f64,
    pub brake: f64,
    pub stab: f64,
    pub rud: f64,
    pub stores: f64,
}
/// `aeroCoeffs` output.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Coeffs {
    pub sep: f64,
    pub cl: f64,
    pub cd: f64,
    pub cy: f64,
}

fn cl_attached(k: &Aero, a: f64, dcl: f64) -> f64 {
    let lin = k.CL0 + k.CLA * a + dcl;
    let pk = k.CLMAX + 0.7 * dcl;
    let nk = k.CLMIN;
    if lin > 0.72 * pk {
        let k0 = 0.72 * pk;
        let r = pk - k0;
        return k0 + r * m::tanh((lin - k0) / r);
    }
    if lin < 0.72 * nk {
        let k0 = 0.72 * nk;
        let r = nk - k0;
        return k0 + r * m::tanh((lin - k0) / r);
    }
    lin
}
/// `sepOf(K, a, flap)`: how far past the stall (0 attached .. 1 fully separated).
#[inline]
pub fn sep_of(k: &Aero, a: f64, flap: f64) -> f64 {
    if a >= 0.0 { sstep(k.SEP0 - k.SEPF * flap, k.SEP1, a) } else { sstep(0.3, 0.6, -a) }
}
/// `aeroCoeffs(K, a, b, M, cfg)`.
pub fn aero_coeffs(k: &Aero, a: f64, b: f64, mach: f64, cfg: &Cfg) -> Coeffs {
    let s = sep_of(k, a, cfg.flap);
    let dcl = k.DCL_FLAP * cfg.flap + k.DCL_LEF * cfg.lef;
    let att = cl_attached(k, a, dcl);
    let cl = (1.0 - s) * att + s * m::sin(2.0 * a) + k.CLDE * cfg.stab * (1.0 - 0.5 * s);
    let wave = k.WAVE * sstep(k.MW0, k.MW1, mach);
    let sa = m::sin(a);
    let sb = m::sin(b);
    let cd = k.CD0
        + wave
        + (1.0 - s) * k.KIND * att * att
        + s * (0.1 + 1.6 * sa * sa)
        + 0.5 * sb * sb
        + k.CD_GEAR * cfg.gear
        + k.CD_FLAP * m::pow(cfg.flap, 1.5)
        + k.CD_LEF * cfg.lef
        + k.CD_BRAKE * cfg.brake
        + k.CD_STORE * cfg.stores;
    let cy = k.CYB * b + k.CYDR * cfg.rud;
    Coeffs { sep: s, cl, cd, cy }
}
#[derive(Clone, Copy, Debug, Default)]
struct Moments {
    cl: f64,
    cm: f64,
    cn: f64,
}
#[allow(clippy::too_many_arguments)]
fn moments_bare(k: &Aero, a: f64, b: f64, ph: f64, qh: f64, rh: f64, s: f64, cfg: &Cfg) -> Moments {
    Moments {
        cl: k.CLB * (1.0 + 1.5 * s) * b + k.CLP * (1.0 - 0.6 * s) * ph + k.CLR * rh,
        cm: k.CM0 + k.CMA * m::sin(a) * (1.0 + 0.6 * s) + k.CMQ * (1.0 - 0.3 * s) * qh - 0.05 * cfg.flap
            + 0.004 * cfg.gear
            + 0.01 * cfg.brake,
        cn: k.CNB * (1.0 - 1.5 * s) * m::sin(b) * m::cos(a) + k.CNP * ph + k.CNR * (1.0 - 0.4 * s) * rh,
    }
}
#[inline]
fn eff_de(k: &Aero, s: f64) -> f64 {
    k.CMDE * (1.0 - 0.4 * s)
}
#[inline]
fn eff_da(k: &Aero, s: f64) -> f64 {
    k.CLDA * (1.0 - 0.5 * s)
}
#[inline]
fn eff_dr(k: &Aero, s: f64, a: f64) -> f64 {
    k.CNDR * (1.0 - 0.3 * s) * max(0.2, m::cos(a))
}

// ------------------------------------------------------------------------------------------------- parameters
/// The turbofan schedule (`P.eng`). `ab_delay` / `ram_ab` 0 = absent (the JS tests them for truth).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngParams {
    pub idle: f64,
    pub span: f64,
    pub thr_mil: f64,
    pub thr_ab: f64,
    pub ab_span: f64,
    pub up_lo: f64,
    pub up_hi: f64,
    pub dn: f64,
    pub ff_idle: f64,
    pub ff_mil: f64,
    pub ff_ab: f64,
    pub ab_delay: f64,
    pub ab_rate: f64,
    pub ram_ab: f64,
}
/// The flight control law (`P.fcs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fcs {
    /// CAS by dynamic inversion (the Hornet): g command, AoA limiter, roll-rate command, sideslip with turn coordination.
    Ndi { nmax: f64, nmax_pa: f64, nmin: f64, nmin_pa: f64, alim: f64, alim_pa: f64, pmax: f64 },
    /// mechanical stick with stability augmentation (the F-14A). `gexp` is `FC.gexp ?? 1`.
    Sas { q0: f64, gexp: f64, gmin: f64, kq: f64, q0r: f64, gminr: f64, kp: f64, kr: f64, kb: f64, kari: f64 },
}
/// `sasGearing(FC, qb)`: the SAS stick-to-stabilator gearing, falling off above q0 (the feel system).
pub fn sas_gearing(q0: f64, gexp: f64, gmin: f64, qb: f64) -> f64 {
    clamp(m::pow(q0 / max(qb, 1.0), gexp), gmin, 1.0)
}

/// Which aircraft: the per-type hooks of the JS parameter set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hornet,
    Tomcat,
    /// RW-4 SHRIKE (rwfm.js)
    Shrike,
    /// MQ-9 REAPER (rwfm.js): a turboprop in place of the turbofans
    Reaper,
}

/// A parameter set `P` (airframe.js header). Names follow the JS.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    pub name: &'static str,
    pub kind: Kind,
    pub empty: f64,
    pub fuel_max: f64,
    pub gun_max: f64,
    pub s: f64,
    pub b: f64,
    pub c: f64,
    pub i: [f64; 3],
    pub tmil: f64,
    pub tab: f64,
    pub gear: [[f64; 3]; 3],
    pub k: [f64; 3],
    pub damp: [f64; 3],
    pub stroke: f64,
    pub hook_tip: [f64; 3],
    pub hull: Vec<[f64; 3]>,
    pub vne_gear: f64,
    pub neng: usize,
    pub eng_y: f64,
    pub rest_h: f64,
    pub cat_stab: f64,
    pub n_over: f64,
    pub n_break: f64,
    /// `P.FUEL_X` (game fuel factor for AI sorties; `None` / 1 = real)
    pub fuel_x: Option<f64>,
    pub deck: DeckOps,
    pub aero: Aero,
    pub eng: EngParams,
    pub fcs: Fcs,
}

// ------------------------------------------------------------------------------------------------- state
/// One engine (`A.eng[k]`). The TF30 hook's fields are `None` until first written, as in the JS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Engine {
    pub n: f64,
    pub ab: f64,
    pub egt: f64,
    pub run: bool,
    pub start: f64,
    pub thrust: f64,
    pub ff: f64,
    pub nozzle: f64,
    pub oil: f64,
    /// afterburner light-off timer (`e.abT || 0`)
    pub ab_t: Option<f64>,
    /// smoothed throttle (tomcatfm.js tf30)
    pub thr_f: Option<f64>,
    pub stalled: Option<bool>,
    pub stall_t: Option<f64>,
    pub clear_t: Option<f64>,
    /// shaft power (rwfm.js turboprop)
    pub power: Option<f64>,
}
impl Engine {
    fn new() -> Self {
        Engine {
            n: 0.0,
            ab: 0.0,
            egt: 20.0,
            run: false,
            start: 0.0,
            thrust: 0.0,
            ff: 0.0,
            nozzle: 0.8,
            oil: 0.0,
            ab_t: None,
            thr_f: None,
            stalled: None,
            stall_t: None,
            clear_t: None,
            power: None,
        }
    }
}
/// `A.surf`: control surfaces and configuration.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surf {
    pub stab: f64,
    pub ail: f64,
    pub rud: f64,
    pub flap: f64,
    pub lef: f64,
    pub brake: f64,
}
/// `A.cat`: on the catapult shuttle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cat {
    /// 'hold' (false) or 'stroke' (true)
    pub stroke: bool,
    pub t: f64,
    pub s: f64,
    pub v: f64,
}
/// `A.wire`: an arresting wire caught.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wire {
    pub k: usize,
    pub a: f64,
    pub held: f64,
}
/// `A.tow`: on the deck under a director (units/naval/deckops.js), ship frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tow {
    pub lx: f64,
    pub lz: f64,
    /// `T.hdg || 0`
    pub hdg: Option<f64>,
    /// `T.v || 0`
    pub v: Option<f64>,
}
/// Stores: the Hornet's two AAM rails and four bomb racks, or a station list (`{ w, st, on }`: Tomcat, SHRIKE, REAPER).
#[derive(Clone, Debug, PartialEq)]
pub enum Stores {
    Hornet { aam: Vec<bool>, bomb: Vec<bool> },
    List(Vec<tomcat::Store>),
}
/// `A.dead`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dead {
    Water,
    Crash,
}
impl Dead {
    pub fn as_str(self) -> &'static str {
        match self {
            Dead::Water => "water",
            Dead::Crash => "crash",
        }
    }
}
/// An event (`A.events[]`): its name and its extras.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub e: &'static str,
    /// engine index (`{ k }`)
    pub k: Option<usize>,
    /// `{ g }` / `{ vy }` / `{ vg }` / `{ v }`
    pub val: Option<f64>,
    /// `{ wire }` (trap)
    pub wire: Option<usize>,
    /// `{ why }`: tomcatfm.js's stall flame-out ('stall')
    pub why: Option<&'static str>,
}
impl Event {
    fn new(e: &'static str) -> Self {
        Event { e, k: None, val: None, wire: None, why: None }
    }
}

/// `env.mods` for the airframe (`NOMODS1` / `NOMODS2` when absent).
#[derive(Clone, Debug, PartialEq)]
pub struct Mods {
    pub eng: Vec<f64>,
    pub hyd: f64,
    pub fcs_ok: bool,
    pub gear_ok: bool,
    pub hook_ok: bool,
    /// `mods.fire[k]`: an engine fire
    pub fire: Option<Vec<bool>>,
}
impl Mods {
    pub fn none(neng: usize) -> Self {
        Mods { eng: vec![1.0; neng], hyd: 1.0, fcs_ok: true, gear_ok: true, hook_ok: true, fire: None }
    }
}

/// The world under the jet (`env`).
pub struct Env<'a> {
    pub ground_y: &'a dyn Fn(f64, f64) -> f64,
    /// `env.water` (absent = never water)
    pub water: Option<&'a dyn Fn(f64, f64) -> bool>,
    pub surf_vel: Option<&'a dyn Fn(f64, f64) -> Option<SurfVel>>,
    pub carrier: Option<&'a dyn Fn() -> Option<Carrier<'a>>>,
    pub mods: Option<Mods>,
}

/// The pilot's controls (`ctl`): pitch + aft, roll + right, yaw + right, throttle per engine 0..1, wheel brakes.
#[derive(Clone, Debug, PartialEq)]
pub struct Ctl {
    pub pitch: f64,
    pub roll: f64,
    pub yaw: f64,
    pub throttle: Vec<f64>,
    pub brake_l: f64,
    pub brake_r: f64,
}

/// The Tomcat's own state (tomcatfm.js / tomcatsys.js read and write these on the airframe object).
#[derive(Clone, Debug)]
pub struct TomcatState {
    pub sweep: f64,
    /// 'auto' | 'manual' | 'over' | 'emer'
    pub sweep_mode: tomcat::SweepMode,
    pub sweep_cmd: f64,
    pub vane: f64,
    /// `A.rng`: mulberry32 for the compressor stalls
    pub rng: ngc_core::rng::Mulberry32,
    /// `A._K` / `A._Ksw`: the coefficient set for the last (sweep + 1000 vane) key, cached as the JS caches it
    pub k_cache: Option<(f64, Aero)>,
}

/// `createAirframe(P, GRAV)`: the simulation state. Field names follow the JS.
#[derive(Clone, Debug)]
pub struct Airframe {
    /// Native options (not in the JS); `AfTune::source()` by default.
    pub tune: AfTune,
    pub p: Params,
    pub grav: f64,
    pub pos: Vector3,
    pub vel: Vector3,
    pub q: Quaternion,
    /// (p, q, r) in FRD
    pub w: Vector3,
    pub eng: Vec<Engine>,
    pub fuel: f64,
    pub stores: Stores,
    pub gun: f64,
    pub surf: Surf,
    pub gear: f64,
    pub gear_cmd: f64,
    pub hook: f64,
    pub hook_cmd: f64,
    /// 0 up, 1 half, 2 full
    pub flap_sel: usize,
    /// `A.brakeCmd` (tested for truth)
    pub brake_cmd: f64,
    pub canopy: f64,
    pub canopy_cmd: f64,
    pub cas: bool,
    pub steer: f64,
    pub wow: [f64; 3],
    pub slip: [f64; 3],
    pub on_ground: bool,
    pub cat: Option<Cat>,
    pub wire: Option<Wire>,
    pub tow: Option<Tow>,
    pub launch_bar: bool,
    pub events: Vec<Event>,
    pub alpha: f64,
    pub beta: f64,
    pub tas: f64,
    pub eas: f64,
    pub mach: f64,
    pub qbar: f64,
    pub nz: f64,
    pub ny: f64,
    pub nz_max: f64,
    pub nz_min: f64,
    pub sep: f64,
    pub rho: f64,
    pub pa: bool,
    pub limiter: bool,
    pub i: [f64; 3],
    pub cat_x: f64,
    pub land_x: f64,
    pub trap_wire: f64,
    pub dead: Option<Dead>,
    // undefined in the JS until written
    pub n_int: Option<f64>,
    pub a_ref: Option<f64>,
    pub launch_t: Option<f64>,
    pub hard_t: Option<f64>,
    pub nx: Option<f64>,
    /// `A.trim || 0` (SAS law)
    pub trim: Option<f64>,
    pub cas_active: Option<bool>,
    pub over_t: Option<bool>,
    /// `A.catClear !== false`
    pub cat_clear: Option<bool>,
    /// tomcatfm.js tf30: the largest stall risk seen (`A.stallP || 0`), and a multiplier (`A.stallRisk ?? 1`)
    pub stall_p: Option<f64>,
    pub stall_risk: Option<f64>,
    pub tc: Option<TomcatState>,
    // the JS closure's own state
    /// `flyT`: the SAS law's hands-off flyaway after the cat shot
    pub fly_t: f64,
    /// `tStep`: time into the current frame step
    pub t_step: f64,
}

#[inline]
fn v3(a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

impl Airframe {
    /// `createAirframe(P, GRAV)` (the JS default is 9.0).
    pub fn new(p: Params, grav: f64) -> Self {
        let neng = p.neng;
        let stores = match p.kind {
            Kind::Hornet => crate::jet::init_stores(),
            Kind::Tomcat => Stores::List(tomcat::loadout("cap")),
            Kind::Shrike => crate::rwfm::shrike_init_stores(),
            Kind::Reaper => Stores::List(vec![]),
        };
        Airframe {
            tune: AfTune::source(),
            grav,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            q: Quaternion::IDENTITY,
            w: Vector3::ZERO,
            eng: (0..neng).map(|_| Engine::new()).collect(),
            fuel: p.fuel_max,
            stores,
            gun: p.gun_max,
            surf: Surf::default(),
            gear: 1.0,
            gear_cmd: 1.0,
            hook: 0.0,
            hook_cmd: 0.0,
            flap_sel: 1,
            brake_cmd: 0.0,
            canopy: 0.0,
            canopy_cmd: 0.0,
            cas: true,
            steer: 0.0,
            wow: [0.0; 3],
            slip: [0.0; 3],
            on_ground: true,
            cat: None,
            wire: None,
            tow: None,
            launch_bar: false,
            events: Vec::new(),
            alpha: 0.0,
            beta: 0.0,
            tas: 0.0,
            eas: 0.0,
            mach: 0.0,
            qbar: 0.0,
            nz: 1.0,
            ny: 0.0,
            nz_max: 1.0,
            nz_min: 1.0,
            sep: 0.0,
            rho: atm::RHO0,
            pa: true,
            limiter: false,
            i: p.i,
            cat_x: p.deck.cat_x,
            land_x: p.deck.land_x,
            trap_wire: 0.0,
            dead: None,
            n_int: None,
            a_ref: None,
            launch_t: None,
            hard_t: None,
            nx: None,
            trim: None,
            cas_active: None,
            over_t: None,
            cat_clear: None,
            stall_p: None,
            stall_risk: None,
            tc: None,
            fly_t: 0.0,
            t_step: 0.0,
            p,
        }
    }

    // ------------------------------------------------------------------ helpers
    /// `A.mass` (`P.mass(A)`).
    pub fn mass(&self) -> f64 {
        match self.p.kind {
            Kind::Hornet => crate::jet::mass(self),
            Kind::Tomcat => tomcat::mass(self),
            Kind::Shrike => crate::rwfm::shrike_mass(self),
            Kind::Reaper => crate::rwfm::reaper_mass(self),
        }
    }
    pub fn store_drag(&self) -> f64 {
        match self.p.kind {
            Kind::Hornet => crate::jet::store_drag(self),
            Kind::Tomcat => tomcat::store_drag(self),
            Kind::Shrike => 0.0,
            Kind::Reaper => 1.0,
        }
    }
    pub fn forward(&self) -> Vector3 {
        Vector3::new(0.0, 0.0, -1.0).apply_quaternion(self.q)
    }
    pub fn up(&self) -> Vector3 {
        Vector3::new(0.0, 1.0, 0.0).apply_quaternion(self.q)
    }
    pub fn heading(&self) -> f64 {
        let f = self.forward();
        m::atan2(f.x, -f.z)
    }
    /// `{ pitch, roll, yaw }`, roll + = right wing down.
    pub fn attitude(&self) -> (f64, f64, f64) {
        let e = Euler::from_quaternion(self.q, Order::YXZ);
        (e.x, -e.z, e.y)
    }
    /// `worldPoint(local)`: a point in three body axes, in the world.
    pub fn world_point(&self, l: [f64; 3]) -> Vector3 {
        v3(l).apply_quaternion(self.q).add(self.pos)
    }
    pub fn total_thrust(&self) -> f64 {
        let mut t = 0.0;
        for e in &self.eng {
            t += e.thrust;
        }
        t
    }
    /// `A.hookTip()`.
    pub fn hook_tip(&self) -> Vector3 {
        self.world_point(self.p.hook_tip)
    }
    fn ev(&mut self, e: &'static str) {
        self.events.push(Event::new(e));
    }
    pub(crate) fn ev_k_why(&mut self, e: &'static str, k: usize, why: &'static str) {
        self.events.push(Event { k: Some(k), why: Some(why), ..Event::new(e) });
    }
    pub(crate) fn ev_k(&mut self, e: &'static str, k: usize) {
        self.events.push(Event { k: Some(k), ..Event::new(e) });
    }
    fn ev_v(&mut self, e: &'static str, v: f64) {
        self.events.push(Event { val: Some(v), ..Event::new(e) });
    }

    /// `reset(x, groundY, z, yaw, { running, airborne, speed, alt })`: on the ground (or a deck) at x, z, heading yaw.
    #[allow(clippy::too_many_arguments)]
    pub fn reset(
        &mut self,
        x: f64,
        ground_y: f64,
        z: f64,
        yaw: f64,
        running: bool,
        airborne: bool,
        speed: f64,
        alt: f64,
    ) {
        self.q = Quaternion::from_euler(Euler::new(0.0, yaw, 0.0, Order::YXZ));
        self.pos = Vector3::new(x, ground_y + self.p.rest_h + alt, z);
        self.vel = Vector3::new(-m::sin(yaw) * speed, 0.0, -m::cos(yaw) * speed);
        self.w = Vector3::ZERO;
        let idle = self.p.eng.idle;
        for e in &mut self.eng {
            e.n = if running { idle } else { 0.0 };
            e.ab = 0.0;
            e.egt = if running { 420.0 } else { 20.0 };
            e.run = running;
            e.start = 0.0;
        }
        self.surf = Surf::default();
        self.gear = if airborne { 0.0 } else { 1.0 };
        self.gear_cmd = self.gear;
        self.hook = 0.0;
        self.hook_cmd = 0.0;
        self.flap_sel = if airborne { 0 } else { 1 };
        self.brake_cmd = 0.0;
        self.canopy = 0.0;
        self.canopy_cmd = 0.0;
        self.on_ground = !airborne;
        self.cat = None;
        self.wire = None;
        self.launch_bar = false;
        self.wow = [0.0; 3];
        self.nz_max = 1.0;
        self.nz_min = 1.0;
        self.events.clear();
        self.trap_wire = 0.0;
        self.dead = None;
        self.n_int = Some(0.0);
        self.fly_t = 0.0;
        if self.p.kind == Kind::Tomcat {
            tomcat::on_reset(self, airborne);
        }
    }

    /// `step(dt, ctl, env)`: one frame (substeps of at most 1/240 s); returns this frame's events.
    pub fn step(&mut self, dt: f64, ctl: &Ctl, env: &Env) -> &[Event] {
        self.events.clear();
        let n = max(1.0, (dt / (1.0 / 240.0)).ceil());
        let h = dt / n;
        self.t_step = 0.0;
        let mut i = 0.0;
        while i < n && self.dead.is_none() {
            self.sub(h, ctl, env);
            self.t_step += h;
            i += 1.0;
        }
        &self.events
    }

    // ------------------------------------------------------------------ engines (turbofans)
    fn engines(&mut self, h: f64, ctl: &Ctl, mach: f64, mods: &Mods) {
        let e_p = self.p.eng;
        for k in 0..self.p.neng {
            let hp = mods.eng[k];
            let thr = clamp(ctl.throttle[k], 0.0, 1.0);
            if self.eng[k].run && (self.fuel <= 0.0 || hp <= 0.02) {
                self.eng[k].run = false;
                self.ev_k("flameout", k);
            }
            let mut ncmd;
            let mut ab_cmd = 0.0;
            if self.eng[k].run {
                ncmd = if thr < e_p.thr_mil { e_p.idle + e_p.span * thr / e_p.thr_mil } else { 1.0 };
                ab_cmd = if thr > e_p.thr_ab { (thr - e_p.thr_ab) / e_p.ab_span } else { 0.0 };
                ncmd = min(ncmd, e_p.idle + e_p.span * min(1.0, hp * 1.3));
            } else if self.eng[k].start > 0.0 {
                self.eng[k].start += h;
                ncmd = 0.3;
                if self.eng[k].n > 0.24 && self.fuel > 0.0 && hp > 0.05 {
                    self.eng[k].run = true;
                    self.eng[k].start = 0.0;
                    self.ev_k("lightoff", k);
                }
                if self.eng[k].start > 20.0 {
                    self.eng[k].start = 0.0;
                }
            } else {
                ncmd = min(0.12, self.eas / 900.0);
            }
            let rho = self.rho;
            let fuel_x = self.p.fuel_x;
            let (tmil, tab) = (self.p.tmil, self.p.tab);
            let e = &mut self.eng[k];
            let up = if e.run { if e.n < e_p.idle { e_p.up_lo } else { e_p.up_hi } } else { 0.07 };
            let dn = if e.run { e_p.dn } else { 0.06 };
            e.n += clamp((ncmd - e.n) * 2.5, -dn, up) * h;
            if truthy(e_p.ab_delay) {
                if e.run && ab_cmd > 0.0 && e.n > 0.97 {
                    let ab_t = or0(e.ab_t) + h;
                    e.ab_t = Some(ab_t);
                    if ab_t < e_p.ab_delay {
                        ab_cmd = 0.0;
                    }
                } else {
                    e.ab_t = Some(0.0);
                    ab_cmd = 0.0;
                }
                if ab_cmd > 0.0 {
                    e.ab += (ab_cmd - e.ab) * min(1.0, e_p.ab_rate * h);
                } else {
                    e.ab = max(0.0, e.ab - 4.0 * h);
                }
            } else if e.run && ab_cmd > 0.0 && e.n > 0.97 {
                e.ab += (ab_cmd - e.ab) * min(1.0, 3.0 * h);
            } else {
                e.ab = max(0.0, e.ab - 4.0 * h);
            }
            let d = max(0.0, (e.n - 0.55) / 0.45);
            let dry = d * d;
            let sig = if self.tune.real_air { m::pow(rho / atm::RHO_SL, 0.8) } else { m::pow(rho / atm::RHO0, 0.8) };
            let ram = 1.0 + 0.15 * mach;
            if truthy(e_p.ram_ab) {
                e.thrust = if e.run || e.n > 0.5 {
                    (tmil * dry * ram + (tab - tmil) * e.ab * (1.0 + e_p.ram_ab * mach)) * sig * max(0.25, hp)
                } else {
                    0.0
                };
            } else {
                e.thrust = if e.run || e.n > 0.5 {
                    (tmil * dry + (tab - tmil) * e.ab) * sig * ram * max(0.25, hp)
                } else {
                    0.0
                };
            }
            let f = max(0.0, (e.n - 0.6) / 0.4);
            e.ff = if e.run { e_p.ff_idle + e_p.ff_mil * (f * f) + e_p.ff_ab * e.ab } else { 0.0 };
            if let Some(fx) = fuel_x
                && truthy(fx)
            {
                e.ff *= fx;
            }
            let ff = e.ff;
            self.fuel = max(0.0, self.fuel - ff * h);
            let fire = mods.fire.as_ref().is_some_and(|f| f[k]);
            let e = &mut self.eng[k];
            let egt_t = if e.run {
                420.0
                    + 360.0 * clamp((e.n - 0.68) / 0.32, 0.0, 1.0)
                    + 60.0 * e.ab
                    + (1.0 - hp) * 180.0
                    + (if fire { 350.0 } else { 0.0 })
            } else {
                20.0 + 200.0 * e.n
            };
            e.egt += (egt_t - e.egt) * min(1.0, 1.2 * h);
            let nz_t = if e.ab > 0.01 {
                0.3 + 0.7 * e.ab
            } else if e.n < 0.68 {
                0.8
            } else {
                0.75 - 0.65 * clamp((e.n - 0.68) / 0.32, 0.0, 1.0)
            };
            e.nozzle += (nz_t - e.nozzle) * min(1.0, 2.0 * h);
            e.oil = 25.0 * min(1.0, e.n / 0.3) + 70.0 * clamp((e.n - 0.2) / 0.8, 0.0, 1.0);
            if self.p.kind == Kind::Tomcat {
                tomcat::tf30(self, k, h, thr);
            }
        }
    }

    // ------------------------------------------------------------------ flight control system
    #[allow(clippy::too_many_arguments)]
    fn fcs(&mut self, h: f64, ctl: &Ctl, mods: &Mods, st: &St, cfg: &Cfg, k: &Aero) {
        let (a, b, s, mass) = (st.a, st.b, st.s, st.m);
        let (v, qb) = if self.tune.real_air {
            (max(st.v, 24.0), max(st.qb, 0.5 * self.rho * 576.0))
        } else {
            (max(st.v, 12.0), max(st.qb, 0.5 * self.rho * 144.0))
        };
        let [ixx, iyy, izz] = self.i;
        let (sw, bb, cc) = (self.p.s, self.p.b, self.p.c);
        let grav = self.grav;
        let att = self.attitude();
        let cth = m::cos(att.0);
        let (p, q, r) = (self.w.x, self.w.y, self.w.z);
        let (de, da, dr);
        let cas = self.cas && mods.fcs_ok && !self.on_ground;
        self.cas_active = Some(cas);
        self.limiter = false;
        if !cas {
            de = ctl.pitch * k.LIM.stab;
            da = ctl.roll * k.LIM.ail;
            dr = ctl.yaw * k.LIM.rud;
            self.n_int = Some(0.0);
            self.a_ref = Some(a);
        } else {
            match self.p.fcs {
                Fcs::Sas { .. } => {
                    (de, da, dr) = self.sas_law(h, ctl, st, k, att);
                }
                Fcs::Ndi { nmax, nmax_pa, nmin, nmin_pa, alim, alim_pa, pmax } => {
                    let pa = self.pa;
                    let nmax = if pa { nmax_pa } else { nmax };
                    let nmin = if pa { nmin_pa } else { nmin };
                    let alim = if pa { alim_pa } else { alim };
                    let mut ncmd =
                        if ctl.pitch >= 0.0 { cth + ctl.pitch * (nmax - cth) } else { cth + -ctl.pitch * (nmin - cth) };
                    if let Some(lt) = self.launch_t
                        && lt > 0.0
                    {
                        self.launch_t = Some(lt - h);
                        if ctl.pitch.abs() < 0.3 && att.0 < 0.21 {
                            ncmd += 0.35;
                        }
                    }
                    let mut n_int = clamp(or0(self.n_int) + (ncmd - self.nz) * 0.05 * h, -0.04, 0.04);
                    let t = self.total_thrust();
                    let cl_req = (ncmd * mass * grav - t * m::sin(a)) / (qb * sw);
                    let dcl = k.DCL_FLAP * self.surf.flap + k.DCL_LEF * self.surf.lef;
                    let mut acmd = (cl_req - k.CL0 - dcl) / k.CLA + n_int;
                    if acmd > alim {
                        acmd = alim;
                        self.limiter = ctl.pitch > 0.2;
                        n_int = min(n_int, 0.0);
                    }
                    if acmd < -0.2 {
                        acmd = -0.2;
                        n_int = max(n_int, 0.0);
                    }
                    self.n_int = Some(n_int);
                    let mut a_ref = self.a_ref.unwrap_or(a);
                    a_ref +=
                        clamp((acmd - a_ref) * 5.0 * h, -0.9 * h, (if a_ref > alim - 0.12 { 0.35 } else { 0.9 }) * h);
                    self.a_ref = Some(a_ref);
                    let qss = clamp((self.nz - cth * m::cos(att.1)) * grav / v, -1.5, 1.5);
                    let qref = qss + 3.0 * (a_ref - a);
                    let qdot = clamp(4.5 * (qref - q), -4.0, 4.0);
                    let ph = p * bb / (2.0 * v);
                    let qh = q * cc / (2.0 * v);
                    let rh = r * bb / (2.0 * v);
                    let mm = moments_bare(k, a, b, ph, qh, rh, s, cfg);
                    de = (iyy * qdot / (qb * sw * cc) - mm.cm) / eff_de(k, s);
                    let sh = |x: f64| x * (0.35 + 0.65 * x * x);
                    let pmax = pmax * (1.0 - 0.75 * s) * (if pa { 0.55 } else { 1.0 });
                    let pdot = 9.0 * (sh(ctl.roll) * pmax - p);
                    da = (ixx * pdot / (qb * sw * bb) - mm.cl) / eff_da(k, s);
                    let rco = (p * m::sin(a) + grav / v * cth * m::sin(att.1)) / max(0.3, m::cos(a));
                    let rcmd = rco + 3.0 * (b - (-ctl.yaw * 0.12));
                    let rdot = 6.0 * (rcmd - r);
                    dr = (izz * rdot / (qb * sw * bb) - mm.cn - k.CNDA * clamp(da, -k.LIM.ail, k.LIM.ail))
                        / eff_dr(k, s, a);
                }
            }
        }
        let hk = if mods.hyd > 0.3 { 1.0 } else { 0.3 };
        let act = |cur: f64, cmd: f64, lim: f64, rate: f64| {
            cur + clamp(clamp(cmd, -lim, lim) - cur, -rate * hk * h, rate * hk * h)
        };
        self.surf.stab = act(self.surf.stab, de, k.LIM.stab, k.RATE.stab);
        self.surf.ail = act(self.surf.ail, da, k.LIM.ail, k.RATE.ail);
        self.surf.rud = act(self.surf.rud, dr, k.LIM.rud, k.RATE.rud);
    }
    /// Mechanical controls with stability augmentation (the F-14A's way).
    fn sas_law(&mut self, h: f64, ctl: &Ctl, st: &St, k: &Aero, att: (f64, f64, f64)) -> (f64, f64, f64) {
        let Fcs::Sas { q0, gexp, gmin, kq, q0r, gminr, kp, kr, kb, kari } = self.p.fcs else { unreachable!() };
        let (a, b, v, qb) = (st.a, st.b, st.v, st.qb);
        let (p, q, r) = (self.w.x, self.w.y, self.w.z);
        let cth = m::cos(att.0);
        let g = sas_gearing(q0, gexp, gmin, qb);
        let mut de = or0(self.trim) + ctl.pitch * k.LIM.stab * g + kq * q * g;
        if let Some(lt) = self.launch_t
            && lt > 0.0
        {
            self.launch_t = Some(0.0);
            self.fly_t = 7.0;
        }
        if self.fly_t > 0.0 {
            self.fly_t -= h;
            if ctl.pitch.abs() > 0.3 {
                self.fly_t = 0.0;
            } else {
                de += clamp(0.9 * (0.18 - att.0) - 0.4 * q, 0.0, 0.14) * min(1.0, self.fly_t / 2.0);
            }
        }
        let da = ctl.roll * k.LIM.ail * clamp(q0r / max(qb, 1.0), gminr, 1.0) - kp * p;
        let rss = self.grav / max(v, 12.0) * cth * m::sin(att.1) + p * m::sin(a);
        let dr = ctl.yaw * k.LIM.rud - kr * (r - rss) - kb * b + kari * clamp(a / 0.35, -0.3, 1.0) * da;
        (de, da, dr)
    }

    // ------------------------------------------------------------------ one substep
    fn sub(&mut self, h: f64, ctl: &Ctl, env: &Env) {
        let none = Mods::none(self.p.neng);
        let mods = env.mods.as_ref().unwrap_or(&none);
        let mass = self.mass();
        let grav = self.grav;
        let sound = if self.tune.real_air {
            let (r, a) = isa(self.pos.y);
            self.rho = r;
            a
        } else {
            self.rho = rho_at(self.pos.y);
            atm::A0
        };
        let iq = self.q.invert();
        let vb = to_f(self.vel.apply_quaternion(iq));
        let v = vb.length();
        let a = if v > 1.0 { m::atan2(vb.z, vb.x) } else { 0.0 };
        let b = if v > 1.0 { m::asin(clamp(vb.y / v, -1.0, 1.0)) } else { 0.0 };
        let qb = 0.5 * self.rho * v * v;
        let mach = v / sound;
        let mut st = St { a, b, v, qb, s: 0.0, m: mass };
        self.alpha = a;
        self.beta = b;
        self.tas = v;
        self.qbar = qb;
        self.mach = mach;
        self.eas = (2.0 * qb / atm::RHO_SL).sqrt();

        // configuration
        if self.p.kind == Kind::Tomcat {
            tomcat::config(self, h, mach, mods);
        }
        if !mods.gear_ok && self.gear_cmd == 1.0 && self.gear < 0.05 {
            self.gear_cmd = 0.0;
        }
        self.gear = if (self.gear_cmd - self.gear).abs() < 0.2 * h {
            self.gear_cmd
        } else {
            self.gear + m::sign(self.gear_cmd - self.gear) * 0.2 * h
        };
        self.hook =
            clamp(self.hook + m::sign((if mods.hook_ok { self.hook_cmd } else { 0.0 }) - self.hook) * h, 0.0, 1.0);
        let mut flap_t = if self.eas > self.p.vne_gear { 0.0 } else { [0.0, 0.5, 1.0][self.flap_sel] };
        self.pa = self.gear > 0.5 || self.flap_sel > 0;
        let mut lef_t = if self.pa { 0.85 } else { clamp((a - 0.04) / 0.4, 0.0, 1.0) * clamp(1.6 - mach, 0.0, 1.0) };
        if self.p.kind == Kind::Tomcat && tomcat::flap_lock(self) {
            flap_t = 0.0;
            lef_t = 0.0;
        }
        self.surf.flap += clamp(flap_t - self.surf.flap, -0.3 * h, 0.3 * h);
        self.surf.lef += clamp(lef_t - self.surf.lef, -0.8 * h, 0.8 * h);
        self.surf.brake += clamp(
            (if truthy(self.brake_cmd) && !(self.on_ground && self.eas < 30.0) { 1.0 } else { 0.0 }) - self.surf.brake,
            -1.2 * h,
            1.2 * h,
        );
        self.canopy = clamp(self.canopy + m::sign(self.canopy_cmd - self.canopy) * 0.25 * h, 0.0, 1.0);

        if self.p.kind == Kind::Reaper {
            crate::rwfm::turboprop(self, h, ctl, mods);
        } else {
            self.engines(h, ctl, mach, mods);
        }
        if self.tow.is_some() {
            self.towed(env);
            return;
        }
        if self.cat.is_some() {
            self.catapult(h, env);
            return;
        }

        let k = match self.p.kind {
            Kind::Tomcat => tomcat::aero_at(self),
            _ => self.p.aero,
        };
        let s = sep_of(&k, a, self.surf.flap);
        st.s = s;
        self.sep = s;
        let mut cfg = Cfg {
            flap: self.surf.flap,
            lef: self.surf.lef,
            gear: self.gear,
            brake: self.surf.brake,
            stab: 0.0,
            rud: 0.0,
            stores: self.store_drag(),
        };
        self.fcs(h, ctl, mods, &st, &cfg, &k);
        cfg.stab = self.surf.stab;
        cfg.rud = self.surf.rud;
        let c = aero_coeffs(&k, a, b, mach, &cfg);
        // forces in FRD body axes
        let mut fb = Vector3::ZERO;
        let mut mb = Vector3::ZERO;
        if v > 0.5 {
            let uw = m::hypot2(vb.x, vb.z);
            let uw = if truthy(uw) { uw } else { 1.0 };
            let ps = self.p.s;
            let l = qb * ps * c.cl;
            let dg = qb * ps * c.cd;
            let y = qb * ps * c.cy;
            fb.x += l * vb.z / uw - dg * vb.x / v;
            fb.y += y - dg * vb.y / v;
            fb.z += -l * vb.x / uw - dg * vb.z / v;
            let (bb, cc) = (self.p.b, self.p.c);
            let ph = self.w.x * bb / (2.0 * v);
            let qh = self.w.y * cc / (2.0 * v);
            let rh = self.w.z * bb / (2.0 * v);
            let mm = moments_bare(&k, a, b, ph, qh, rh, s, &cfg);
            let mut cn = mm.cn + k.CNDA * self.surf.ail + eff_dr(&k, s, a) * self.surf.rud;
            if truthy(k.CNDA_A) {
                cn += k.CNDA_A * max(0.0, a) * self.surf.ail;
            }
            let cl = mm.cl + eff_da(&k, s) * self.surf.ail + k.CLDR * self.surf.rud;
            let cm = mm.cm + eff_de(&k, s) * self.surf.stab;
            mb = Vector3::new(qb * ps * bb * cl, qb * ps * cc * cm, qb * ps * bb * cn);
        }
        if self.p.neng == 2 {
            let tl = self.eng[0].thrust;
            let tr = self.eng[1].thrust;
            fb.x += tl + tr;
            mb.z += self.p.eng_y * (tl - tr);
        } else {
            fb.x += self.eng[0].thrust;
        }
        self.nz = -fb.z / (mass * grav);
        self.ny = fb.y / (mass * grav);
        // gear, hook and wire forces (world)
        let mut fw = Vector3::ZERO;
        let mut tw = Vector3::ZERO;
        let hp0 = self.hook_tip();
        let ground = self.gear_forces(h, ctl, env, &mut fw, &mut tw);
        if self.wire.is_some() {
            self.wire_force(env, mass, &mut fw);
        }
        if ground {
            self.nz += -to_f(fw.apply_quaternion(iq)).z / (mass * grav);
        }
        // integrate
        let mut f = from_f(fb).apply_quaternion(self.q).add(fw);
        f.y -= mass * grav;
        self.vel = self.vel.add_scaled_vector(f, h / mass);
        self.pos = self.pos.add_scaled_vector(self.vel, h);
        let r = to_f(tw.apply_quaternion(iq));
        mb = mb.add(r);
        let [ixx, iyy, izz] = self.i;
        let (p, q, r) = (self.w.x, self.w.y, self.w.z);
        self.w.x += (mb.x + (iyy - izz) * q * r) / ixx * h;
        self.w.y += (mb.y + (izz - ixx) * p * r) / iyy * h;
        self.w.z += (mb.z + (ixx - iyy) * p * q) / izz * h;
        let ax = from_f(self.w);
        let ang = ax.length() * h;
        if ang > 1e-9 {
            let dq = Quaternion::from_axis_angle(ax.normalize(), ang);
            self.q = self.q.multiply(dq).normalize();
        }
        if self.hook > 0.95 && self.wire.is_none() {
            self.check_wire(env, hp0);
        }
        if !self.on_ground {
            self.nz_max = max(self.nz_max, self.nz);
            self.nz_min = min(self.nz_min, self.nz);
        }
        if self.nz > self.p.n_over && self.over_t != Some(true) {
            self.over_t = Some(true);
            let g = self.nz;
            self.ev_v("overstress", g);
        } else if self.nz < self.p.n_over - 1.5 {
            self.over_t = Some(false);
        }
        if self.nz > self.p.n_break {
            self.ev("breakup");
        }
        self.hull(env);
    }

    // ------------------------------------------------------------------ undercarriage
    fn ground_at(&self, env: &Env, x: f64, z: f64) -> f64 {
        let g = (env.ground_y)(x, z);
        let Some(svf) = env.surf_vel else { return g };
        if !truthy(self.t_step) {
            return g;
        }
        match svf(x, z) {
            Some(sv) if truthy(sv.vy) => g + sv.vy * self.t_step,
            _ => g,
        }
    }
    fn surface_vel(env: &Env, x: f64, z: f64) -> Vector3 {
        match env.surf_vel.and_then(|f| f(x, z)) {
            Some(sv) => Vector3::new(
                sv.vx + sv.w * (z - sv.cz),
                if truthy(sv.vy) { sv.vy } else { 0.0 },
                sv.vz - sv.w * (x - sv.cx),
            ),
            None => Vector3::ZERO,
        }
    }
    fn wet(env: &Env, x: f64, z: f64) -> bool {
        env.water.is_some_and(|w| w(x, z))
    }
    fn gear_forces(&mut self, h: f64, ctl: &Ctl, env: &Env, fw: &mut Vector3, tw: &mut Vector3) -> bool {
        let ow = from_f(self.w).apply_quaternion(self.q);
        let mut any = false;
        let gear_down = self.gear > 0.98;
        let vg = m::hypot2(self.vel.x, self.vel.z);
        self.steer = clamp(ctl.yaw, -1.0, 1.0)
            * (0.1 + 0.95 * (1.0 - sstep(8.0, 22.0, self.tas)))
            * (if self.cat.is_some() { 0.0 } else { 1.0 });
        let grav = self.grav;
        for i in 0..3 {
            let gp = self.p.gear[i];
            let r = v3(gp).apply_quaternion(self.q);
            let wp = r.add(self.pos);
            let gy = self.ground_at(env, wp.x, wp.z);
            let pen = gy - wp.y;
            if !gear_down || pen <= 0.0 {
                self.wow[i] = max(0.0, self.wow[i] - 2.0 * h);
                continue;
            }
            if Self::wet(env, wp.x, wp.z) {
                self.die(Dead::Water);
                return true;
            }
            any = true;
            let pv = ow.cross(r).add(self.vel).sub(Self::surface_vel(env, wp.x, wp.z));
            if pen > self.p.stroke && pv.y < -3.0 {
                self.ev("gearcollapse");
                self.die(Dead::Crash);
                return true;
            }
            if !self.on_ground && pv.y < -7.5 {
                self.ev("gearcollapse");
                self.die(Dead::Crash);
                return true;
            }
            if !self.on_ground && pv.y < -4.6 && !self.hard_t.is_some_and(truthy) {
                self.hard_t = Some(0.5);
                self.ev_v("hardland", pv.y);
            }
            let c = min(pen, self.p.stroke);
            self.wow[i] = c;
            let mut nf = self.p.k[i] * c - self.p.damp[i] * pv.y * (if pv.y < 0.0 { 1.0 } else { 0.4 });
            if pen > self.p.stroke {
                nf += 4e6 * (pen - self.p.stroke);
            }
            nf = max(0.0, nf);
            // tyre: rolling direction (nose wheel steered), lateral and longitudinal friction against the surface
            let st = if i == 0 { self.steer * 0.6 } else { 0.0 };
            let mut d = Vector3::new(m::sin(st), 0.0, -m::cos(st)).apply_quaternion(self.q);
            d.y = 0.0;
            let d = d.normalize();
            let l = Vector3::new(-d.z, 0.0, d.x);
            let vlat = pv.dot(l);
            let vlong = pv.dot(d);
            let mu = 0.85;
            let brk = if i == 1 {
                ctl.brake_l
            } else if i == 2 {
                ctl.brake_r
            } else {
                0.0
            };
            let mw = nf / grav / h;
            let flat = clamp(-vlat * mw * 0.5, -mu * nf, mu * nf);
            let bmax = 0.6 * clamp(brk, 0.0, 1.0) * nf;
            self.slip[i] = if bmax > 0.0 { self.slip[i] + vlong * h } else { 0.0 };
            let fbk = -(vlong + self.slip[i] * 6.0) * mw * 0.5;
            if fbk.abs() > bmax {
                self.slip[i] = 0.0;
            }
            let flong = -0.02 * nf * m::tanh(vlong / 0.4) + clamp(fbk, -bmax, bmax);
            let f = Vector3::new(0.0, nf, 0.0).add_scaled_vector(l, flat).add_scaled_vector(d, flong);
            *fw = fw.add(f);
            *tw = tw.add(r.cross(f));
        }
        if let Some(ht) = self.hard_t
            && truthy(ht)
        {
            self.hard_t = Some(ht - h);
        }
        if any && !self.on_ground {
            self.ev_v("touchdown", vg);
        }
        if !any && self.on_ground {
            self.ev("airborne");
        }
        self.on_ground = any;
        any
    }
    /// Airframe touching the ground: water = ditched, anything faster than a gentle scrape = crash.
    fn hull(&mut self, env: &Env) {
        let hull = match self.p.kind {
            Kind::Tomcat => tomcat::hull(self),
            _ => self.p.hull.clone(),
        };
        for hp in hull {
            let wp = self.world_point(hp);
            let gy = self.ground_at(env, wp.x, wp.z);
            if wp.y >= gy {
                continue;
            }
            if Self::wet(env, wp.x, wp.z) {
                self.die(Dead::Water);
                return;
            }
            let rel = Self::surface_vel(env, wp.x, wp.z).sub(self.vel).length();
            if rel > 9.0 || gy - wp.y > 0.6 {
                self.die(Dead::Crash);
                return;
            }
            self.pos.y += gy - wp.y;
            if self.vel.y < 0.0 {
                self.vel.y *= 0.3;
            }
            self.ev("scrape");
        }
    }
    /// `A.die(why)`.
    pub fn die(&mut self, why: Dead) {
        if self.dead.is_some() {
            return;
        }
        self.dead = Some(why);
        self.ev(why.as_str());
    }

    // ------------------------------------------------------------------ carrier: catapult and arresting gear
    fn deck_h(c: &Carrier, x: f64, z: f64) -> f64 {
        match c.deck_at {
            Some(f) => f(x, z),
            None => c.deck,
        }
    }
    fn deck_local(c: &Carrier, x: f64, z: f64) -> [f64; 2] {
        let dx = x - c.x;
        let dz = z - c.z;
        let co = m::cos(c.yaw);
        let si = m::sin(c.yaw);
        [dx * co - dz * si, dx * si + dz * co]
    }
    fn deck_world(c: &Carrier, lx: f64, lz: f64) -> Vector3 {
        let co = m::cos(c.yaw);
        let si = m::sin(c.yaw);
        Vector3::new(c.x + lx * co + lz * si, 0.0, c.z - lx * si + lz * co)
    }
    /// `A.attachCat(env)`: spot the jet on the catapult shuttle.
    pub fn attach_cat(&mut self, env: &Env) -> bool {
        let Some(c) = env.carrier.and_then(|f| f()) else { return false };
        let running = self.eng.iter().any(|e| e.run);
        self.reset(0.0, 0.0, 0.0, c.yaw, running, false, 0.0, 0.0);
        self.pos = Self::deck_world(&c, self.cat_x, self.p.deck.cat_z0);
        self.pos.y = Self::deck_h(&c, self.pos.x, self.pos.z) + self.p.rest_h;
        self.cat = Some(Cat { stroke: false, t: 0.0, s: 0.0, v: 0.0 });
        self.launch_bar = true;
        self.flap_sel = 1;
        self.on_ground = true;
        true
    }
    fn catapult(&mut self, h: f64, env: &Env) {
        let Some(c) = env.carrier.and_then(|f| f()) else {
            self.cat = None;
            return;
        };
        let mut cat = self.cat.unwrap();
        let dk = self.p.deck;
        let fx = -m::sin(c.yaw);
        let fz = -m::cos(c.yaw);
        if !cat.stroke {
            let mil = self.eng.iter().all(|e| e.n > 0.965);
            cat.t = if mil && self.cat_clear != Some(false) { cat.t + h } else { 0.0 };
            if cat.t > 1.6 {
                cat.stroke = true;
                self.ev("catshot");
            }
        } else {
            let t = self.total_thrust();
            let stroke = dk.cat_z0 - dk.cat_z1;
            cat.v += (dk.cat_v * dk.cat_v / (2.0 * stroke) + t / self.mass() * 0.6) * h;
            cat.s += cat.v * h;
            self.nz = 1.0;
            self.nx = Some((dk.cat_v * dk.cat_v / (2.0 * stroke)) / self.grav);
        }
        self.pos = Self::deck_world(&c, self.cat_x, dk.cat_z0 - cat.s);
        self.pos.y = Self::deck_h(&c, self.pos.x, self.pos.z) + self.p.rest_h - (if !cat.stroke { 0.12 } else { 0.0 });
        let (cp, cr) = match c.att {
            Some((p, r)) => (p, r),
            None => (0.0, 0.0),
        };
        self.q = Quaternion::from_euler(Euler::new(
            (if !cat.stroke { -0.012 } else { 0.0 }) + (if c.att.is_some() { cp } else { 0.0 }),
            c.yaw,
            if c.att.is_some() { cr } else { 0.0 },
            Order::YXZ,
        ));
        self.vel = Self::surface_vel(env, self.pos.x, self.pos.z);
        self.vel.x += fx * cat.v;
        self.vel.z += fz * cat.v;
        self.w = Vector3::ZERO;
        self.wow = [0.12, 0.13, 0.13];
        self.on_ground = true;
        self.surf.stab += clamp(self.p.cat_stab - self.surf.stab, -0.7 * h, 0.7 * h);
        self.cat = Some(cat);
        if cat.s >= dk.cat_z0 - dk.cat_z1 {
            self.cat = None;
            self.launch_bar = false;
            self.on_ground = false;
            self.w.y = 0.12;
            self.launch_t = Some(2.5);
            self.ev_v("catend", cat.v);
        }
    }
    fn towed(&mut self, env: &Env) {
        let Some(c) = env.carrier.and_then(|f| f()) else {
            self.tow = None;
            return;
        };
        let t = self.tow.unwrap();
        let yaw = c.yaw - or0(t.hdg);
        self.pos = Self::deck_world(&c, t.lx, t.lz);
        self.pos.y = Self::deck_h(&c, self.pos.x, self.pos.z) + self.p.rest_h;
        let (cp, cr) = c.att.unwrap_or((0.0, 0.0));
        self.q = Quaternion::from_euler(Euler::new(cp, yaw, cr, Order::YXZ));
        self.vel = Self::surface_vel(env, self.pos.x, self.pos.z);
        self.vel.x += -m::sin(yaw) * or0(t.v);
        self.vel.z += -m::cos(yaw) * or0(t.v);
        self.w = Vector3::ZERO;
        self.wow = [0.12, 0.13, 0.13];
        self.on_ground = true;
        self.wire = None;
    }
    /// `A.checkWire(env, prev)`: the hook tip crossing a wire near the deck catches it.
    pub fn check_wire(&mut self, env: &Env, prev: Vector3) {
        if self.wire.is_some() || self.hook < 0.95 {
            return;
        }
        let Some(cf) = env.carrier else { return };
        let Some(c) = cf() else { return };
        let hk = self.hook_tip();
        let dk = self.p.deck;
        let cl = land_frame(c, &dk);
        let [lx, lz] = Self::deck_local(&cl, hk.x, hk.z);
        let [_, plz] = Self::deck_local(&cl, prev.x, prev.z);
        let above = hk.y - Self::deck_h(&c, hk.x, hk.z);
        if above > 0.45 || above < -1.5 || (lx - self.land_x).abs() > 11.0 {
            return;
        }
        for k in 0..dk.wires.len() {
            let wz = dk.wires[k];
            if plz >= wz && lz < wz {
                let mut rel = Self::surface_vel(env, self.pos.x, self.pos.z).sub(self.vel);
                rel.y = 0.0;
                let v = rel.length();
                if v < 6.0 {
                    return;
                }
                self.wire = Some(Wire { k: k + 1, a: v * v / (2.0 * dk.runout), held: 0.0 });
                self.trap_wire = (k + 1) as f64;
                self.events.push(Event { val: Some(v), wire: Some(k + 1), ..Event::new("trap") });
                return;
            }
        }
    }
    fn wire_force(&mut self, env: &Env, mass: f64, fw: &mut Vector3) {
        let mut w = self.wire.unwrap();
        let sv = Self::surface_vel(env, self.pos.x, self.pos.z);
        let mut p = self.vel.sub(sv);
        p.y = 0.0;
        let v = p.length();
        if v > 0.4 {
            let t = self.total_thrust() * max(0.0, self.forward().dot(p) / v);
            *fw = fw.add_scaled_vector(p, -mass * (w.a + t / mass) / v);
            self.wire = Some(w);
        } else {
            w.held += 1.0 / 240.0;
            *fw = fw.add_scaled_vector(p, -mass * 8.0);
            let t = self.total_thrust();
            let mut f = self.forward().multiply_scalar(-t);
            f.y = 0.0;
            *fw = fw.add(f);
            self.wire = Some(w);
            if w.held > 0.6 && self.eng.iter().all(|e| e.n < 0.8) {
                self.wire = None;
                self.ev("wirefree");
            }
        }
    }
}

/// The substep's air data (`st`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct St {
    a: f64,
    b: f64,
    v: f64,
    qb: f64,
    s: f64,
    m: f64,
}
