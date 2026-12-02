//! Bell AH-1T SeaCobra flight model: **a native unit with no JS source** (dyn1; findings/native-dyn.md).
//!
//! Built on the UH-1H model's equations (`huey.rs`, the port of hueyfm.js) with the AH-1T's own figures from her
//! NATOPS flight manual (NAVAIR 01-H1AAB-1, public domain) and, where the manual is silent, the AH-1G's data in
//! Heffley et al., NASA CR-3144 (1979) Table IV-1 and Fig. IV-3 (marked "AH-1G" below) or an estimate (marked
//! "est."). Validated by `cargo run --release -p ngc-air --example validate ah1t`.
//!
//! Twins (same equations, own constants; the port is called where it takes parameters):
//! - [`crate::huey::inflow_target`], [`crate::huey::vrs_level`], [`crate::huey::Air`]: called as they are.
//! - `main_rotor` is `HueySim::main_rotor` without the stabilizer bar (the T's flex-beam yoke has none: the SCAS
//!   damps instead), with the AH-1T's rotor; `tail_rotor` is `HueySim::tail_rotor` (a tractor on the right of the
//!   fin here); `drivetrain` is `HueySim::drivetrain` with the T400-WV-402's two power sections on one governor and
//!   a combining gearbox; `sub` is `HueySim::sub` plus the stub wings (two halves) and the SCAS; `contact` and
//!   `rotor_strike` are `HueySim::contact` / `rotor_strike` with her skids.
//!
//! The host interface is the Huey's: [`crate::huey::Ctl`] (collective, cyclic, pedals, throttle, starter, beep),
//! [`crate::huey::Env`] (ground height, water, deck, damage), the same event kinds, the same read-outs where they
//! mean the same thing. Her own: two throttles ([`Ah1tSim::throttles`]), the SCAS channels ([`Scas`]), the stores
//! ([`Stores`]), torque in percent (`torque`, the twin needle; `torque_sec`, each section's).
//!
//! Frames: three.js axes for the airframe (x right, y up, nose -z); dynamics in FRD body axes about the CG; `w` in
//! three body axes, as the Huey keeps it.

use crate::huey::{Air, Applied, Ctl, Dead, Env, Event, EventKind, Mods, inflow_target, vrs_level};
use crate::{from_f, to_f};
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use std::f64::consts::PI;

const LB: f64 = 2.20462;
const D2R: f64 = PI / 180.0;

/// The airframe's numbers, each with its source.
pub mod fig {
    use std::f64::consts::PI;
    /// NAVAIR 01-H1AAB-1 fig. 1-2: main rotor diameter 48 ft (= ngc_models_air ah1tmodel::ah1t::R)
    pub const R: f64 = 7.3152;
    /// fig. 1-2: blade chord 33 in
    pub const CHORD: f64 = 0.8382;
    /// two blades (manual 1-17: two-bladed semi-rigid seesaw, preconed, underslung)
    pub const SIGMA: f64 = 2.0 * CHORD / (PI * R);
    /// lift slope (as the UH-1H's: est.)
    pub const A: f64 = 5.73;
    /// blade twist -10 deg (AH-1G, CR-3144 Table IV-1; the T's 214 blade: est.)
    pub const TWIST: f64 = -10.0 * PI / 180.0;
    /// 100 % Nr: NOT in the manual (it gives percent only, fig. 1-37); 300 rpm, the roster's Bell 214 estimate
    /// (ah1tmodel::ah1t::OMEGA). Unverified.
    pub const OMEGA: f64 = 300.0 * PI / 30.0;
    /// precone (as the UH-1H's: est.)
    pub const PRECONE: f64 = 0.048;
    /// Lock number from the AH-1G's blade flapping inertia (1873 kg m2, Table IV-1) scaled to the T's longer, wider
    /// blade (x 1.59): 5.7 (est.)
    pub const LOCK: f64 = 5.7;
    /// AH-1G: shaft tilt zero (Table IV-1)
    pub const SHAFT_TILT: f64 = 0.0873;
    /// hub in FRD about the CG: the blade plane (fig. 1-2 drawn, y 2.234 in the model frame) 1.98 m over the CG
    /// (AH-1G: hub WL 152.8 in, CG WL 75 in, Fig. IV-3), 0.10 m ahead of it (AH-1G: CG FS 190.8-201 against the hub's
    /// FS 200)
    pub const HUB: [f64; 3] = [0.10, 0.0, -1.984];
    /// the CG in the model frame (ah1tmodel: x right, y up, z aft; z 0 at the shaft), from the two lines above
    pub const CG_MODEL: [f64; 3] = [0.0, 0.25, -0.10];
    /// rotor polar inertia: the AH-1G's two blades (2 x 1873 kg m2) x 1.59 for the T's blade, plus the hub (est.)
    pub const I_ROTOR: f64 = 6200.0;
    pub const I_TAIL_REF: f64 = 250.0;
    /// both power sections' free turbines and the combining gearbox, referred to the rotor (est.)
    pub const I_ENG_REF: f64 = 300.0;
    pub const MAST_STOP: f64 = 0.19;
    /// retreating-blade stall onset at 0.75 R, 14 deg (a NACA 0012-class section at the retreating blade's Mach;
    /// est.), full by 18 deg
    pub const STALL_A: f64 = 0.244;
    pub const CD0: f64 = 0.0072;
    /// manual 4-9: "minimum blade angle (full down collective stick) of approximately 6.75 degrees"
    pub const COLL_MIN: f64 = 6.75 * PI / 180.0;
    /// collective range (est.: the UH-1H's 15.7 deg plus her heavier disc loading)
    pub const COLL_SPAN: f64 = 17.0 * PI / 180.0;
    pub const CYC_LON: f64 = 0.21;
    pub const CYC_LAT: f64 = 0.175;
    /// fig. 1-2: tail rotor diameter 9 ft 8 in
    pub const TR_R: f64 = 1.4732;
    /// two blades of 0.30 m chord (fig. 1-2 drawn)
    pub const TR_SIGMA: f64 = 2.0 * 0.30 / (PI * TR_R);
    /// tail rotor / main rotor speed: the AH-1G's tail tip speed (5.125 x 314 rpm x 1.295 m = 218 m/s, Table IV-1)
    /// on the T's tail rotor (est.)
    pub const TR_RATIO: f64 = 4.71;
    /// tail rotor hub in FRD: fig. 1-2 drawn (model x 0.50 right, y 1.127, z 8.77) about CG_MODEL
    pub const TR_HUB: [f64; 3] = [-8.87, 0.50, -0.877];
    pub const TR_PITCH0: f64 = 0.072;
    pub const TR_PITCH_K: f64 = 0.245;
    /// the fin in the tractor's wake (as the UH-1H's pusher blockage: est.)
    pub const TR_BLOCK: f64 = 0.92;
    /// the UH-1H's 70 x the disc area ratio
    pub const TR_DAMP: f64 = 90.0;
    /// Fuselage (Talbot's form, the UH-1H's coefficients; D1 is the tune's flat plate, D3 for her narrow body:
    /// 0.6 x the UH-1H's, est.)
    pub mod fus {
        pub const D2: f64 = 9.62;
        pub const D3: f64 = 18.5;
        pub const L1: f64 = 3.13;
        pub const Y1: f64 = 0.29;
        pub const M1: f64 = 13.95;
        pub const N1: f64 = 5.5;
    }
    /// stub wing: span 10 ft 8 in (fig. 1-2), aspect ratio 3.91 (AH-1G) -> 2.70 m2; incidence 14 deg (AH-1G, Table
    /// IV-1, as the scan's text reads it); two halves, each at its centre of pressure (FRD)
    pub const WING_S: f64 = 2.70;
    pub const WING_AR: f64 = 3.91;
    pub const WING_INC: f64 = 14.0 * PI / 180.0;
    pub const WING_POS: [[f64; 3]; 2] = [[0.13, -0.95, 0.46], [0.13, 0.95, 0.46]];
    /// synchronized elevator: 2 x 0.683 m2 (AH-1G), AR 3.5 (span 2.18 m drawn): 0.6125 x a x S
    pub const STAB_H1: f64 = 3.34;
    pub const STAB_POS: [f64; 3] = [-5.62, 0.0, 0.73];
    /// the elevator rigged so it carries no load in the best-range cruise (122 KCAS, 12,700 lb, 4000 ft, manual
    /// 11-18): the UH-1H table is kept for the linkage, this added to its incidence (est.: no AH-1 rigging is open)
    pub const SE_RIG: f64 = 0.10;
    /// fin 1.728 m2, AR 1.56 (AH-1G): 0.6125 x 2.75 x S
    pub const FIN_K1: f64 = 2.91;
    pub const FIN_POS: [f64; 3] = [-8.1, 0.0, -0.75];
    pub const FIN_CAMBER: f64 = 0.08;
    /// skids: track 7 ft, the cross tubes and heel (fig. 1-2 drawn), the ground 1.95 m under the CG
    pub const SKID_Z: f64 = 1.95;
    pub const SKIDS: [[f64; 2]; 6] =
        [[1.6, -1.067], [1.6, 1.067], [0.3, -1.067], [0.3, 1.067], [-0.95, -1.067], [-0.95, 1.067]];
    pub const TAIL_SKID: [f64; 3] = [-8.4, 0.0, 1.25];
    /// the turret's underside
    pub const NOSE: [f64; 3] = [3.42, 0.0, 1.52];
    /// manual p. 1-1: 1970 shp at 100 % torque and 100 % rpm (both power sections)
    pub const SHP_100: f64 = 1970.0;
    /// manual 11-2 example: 37 %Q single engine = 750 shp
    pub const SHP_PER_PCT_SINGLE: f64 = 750.0 / 37.0;
    pub const N1_IDLE: f64 = 0.70;
    pub const N1_MAX: f64 = 1.015;
    /// the examples' helicopter: 12,700 lb with 2025 lb of fuel (manual 11-10 .. 11-49); the 8-TOW configuration
    pub const MASS_OP: f64 = (12700.0 - 2025.0) / 2.20462;
    pub const FUEL_KG: f64 = 2025.0 / 2.20462;
    /// inertias about the CG at 12,700 lb: the AH-1G's at 8000 lb (3661 / 17354 / 14643 kg m2, Fig. IV-3) x the mass
    /// ratio, x 1.21 in pitch and yaw for the T's 10 % longer fuselage and boom (est.)
    pub const I: [f64; 3] = [5800.0, 33400.0, 28200.0];
    pub const I_MASS: f64 = 12700.0 / 2.20462;
}
use fig as U;

/// Torque at the rotor for 100 %Q (N m).
pub const Q_NM_100: f64 = U::SHP_100 * 745.7 / U::OMEGA;
const AREA: f64 = PI * U::R * U::R;
const TR_AREA: f64 = PI * U::TR_R * U::TR_R;

/// What hangs on the stub wings: the drag it adds (flat plate, sq ft).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stores {
    Clean,
    /// eight TOW missiles in two launchers (the manual's performance examples)
    Tow8,
    /// 1980: two LAU-61/A and two LAU-68 (ah1tmodel::stations()); their drag is the TOW installation's (est.)
    Rockets,
}

/// Native options and the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tune {
    pub air: Air,
    /// the clean airframe's flat plate (sq ft): fitted on fig. 11-13 sheet 4 (clean, 12,700 lb, 4000 ft, 75.3 %Q:
    /// 141 KCAS)
    pub f_clean: f64,
    /// the 8-TOW installation's flat plate (sq ft): fitted on the same sheet's 8-TOW line (131 KCAS)
    pub f_tow: f64,
    pub stores: Stores,
    /// the advancing tip's drag rise (the UH-1H native's: NACA 0012)
    pub mach_k: f64,
    pub mach_dd: f64,
    /// the blade's profile drag at zero lift (the UH-1H's 0.0072 is the start; fitted on the hover OGE example)
    pub cd0: f64,
}
impl Tune {
    pub fn new(air: Air, stores: Stores) -> Tune {
        Tune { air, f_clean: 12.5, f_tow: 8.0, stores, mach_k: 0.5, mach_dd: 0.80, cd0: 0.0103 }
    }
    pub fn flat_plate_ft2(&self) -> f64 {
        self.f_clean + if self.stores == Stores::Clean { 0.0 } else { self.f_tow }
    }
}

/// The stability and control augmentation system (manual 1-37): rate damping in pitch, roll and yaw, each channel
/// switched on its own, authority +-12.5 % of the control travel, actuator lags 0.08 s (cyclic) and 0.05 s (yaw)
/// (the AH-1G's, CR-3144 Fig. IV-2). Gains in control travel per rad/s (est.).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scas {
    pub on: [bool; 3],
    pub gain: [f64; 3],
    pub authority: f64,
}
impl Default for Scas {
    fn default() -> Self {
        Scas { on: [true; 3], gain: [0.6, 0.35, 0.8], authority: 0.125 }
    }
}

/// T400-WV-402 power available, both sections (shp), at the intermediate rating (30 min). Fitted on the manual's
/// examples: 81.5 %Q at 4000 ft standard (the hover-weight example, fig. 11-7 / 11-8), going as delta^1.4 (fig. 11-13
/// sheet 4's maximum continuous torque, 0..12,000 ft) and theta^-2.83 (manual 3-1: "one percent loss in horsepower
/// for each 1 degree celsius above standard").
pub fn power_available_int(air: &Air) -> f64 {
    0.815 * U::SHP_100 * (air.delta / 0.8637).powf(1.4) * (air.theta / 0.97536).powf(-2.83)
}
/// Maximum continuous (both sections, shp): fig. 11-5's example (70 %Q at 4000 ft standard) on the same law, and the
/// transmission's continuous limit 84.9 %Q.
pub fn power_available_mcp(air: &Air) -> f64 {
    (0.70 * U::SHP_100 * (air.delta / 0.8637).powf(1.4) * (air.theta / 0.97536).powf(-2.83)).min(0.849 * U::SHP_100)
}
/// Fuel flow (lb/hr) of one power section delivering `shp`: referred fuel flow linear in referred power, fitted on
/// the 4000 ft examples (40 %Q: 626 lb/hr, fig. 11-15; 75.3 %Q: 934 lb/hr, fig. 11-13 sheet 4).
pub fn t400_fuel_lbh(shp: f64, air: &Air) -> f64 {
    let k = air.delta * air.theta.sqrt();
    (162.35 + 0.4429 * shp.max(0.0) / k) * k
}

/// The simulation state. Field names follow [`crate::huey::HueySim`] where they mean the same.
#[derive(Clone, Debug)]
pub struct Ah1tSim {
    pub grav: f64,
    pub pos: Vector3,
    pub vel: Vector3,
    pub q: Quaternion,
    pub w: Vector3,
    pub omega: f64,
    /// gas producer speeds (Ng / 100 %), engines 1 (left) and 2 (right)
    pub n1: [f64; 2],
    /// governor integrator (Ng demand)
    pub n1i: f64,
    pub n2: f64,
    pub run: [bool; 2],
    pub starter: bool,
    pub clutch: bool,
    /// shaft power of each section (W)
    pub gas_sec: [f64; 2],
    pub gas_p: f64,
    pub q_eng: f64,
    /// torque, twin needle (%Q, 100 = 1970 shp at 100 % Nr)
    pub torque: f64,
    /// each section's torque on the single-engine scale (%Q)
    pub torque_sec: [f64; 2],
    /// kg/s, both sections
    pub fuel_flow: f64,
    pub li: f64,
    pub li_t: f64,
    pub tx: f64,
    pub ty: f64,
    pub ct: f64,
    pub thrust: f64,
    pub q_rotor: f64,
    pub q_tail: f64,
    pub tail_t: f64,
    pub tr_li: f64,
    pub mu: f64,
    pub stall: f64,
    pub vrs: f64,
    pub ge: f64,
    pub etl: f64,
    pub mast_bump: f64,
    /// the controls after the servos, before the SCAS
    pub c: Applied,
    /// the SCAS's outputs (lon, lat, ped), in control travel
    pub scas_out: [f64; 3],
    pub scas: Scas,
    /// two throttles (0 cut-off .. 1 open); None: both follow `Ctl::throttle`
    pub throttles: Option<[f64; 2]>,
    /// an engine failed (damage, or a training cut that the host scripts)
    pub engine_fail: [bool; 2],
    pub coll: f64,
    pub landed: bool,
    pub agl: f64,
    pub contacts: f64,
    pub driven: bool,
    pub vib: f64,
    pub ias: f64,
    pub slip: f64,
    pub nz: f64,
    pub alt: f64,
    pub mass_op: f64,
    pub fuel_kg: f64,
    pub events: Vec<Event>,
    pub t: f64,
    pub low_rpm: bool,
    pub settle: bool,
    pub dead: Option<Dead>,
    /// seconds above the 5-minute transmission limit (100 %Q) in this flight
    pub overtorque_s: f64,
    pub skid_slip: [[f64; 2]; 6],
    pub was_down: bool,
    pub nsum: f64,
    pub tail_hit: bool,
    pub q_shaft: f64,
    n2p: Option<f64>,
    dn2: f64,
    pub tune: Tune,
}

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    v.max(a).min(b)
}
/// hueyfm.js `sstep` (twin).
fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn cross(a: Vector3, b: Vector3) -> Vector3 {
    Vector3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}
fn v3(a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}
fn shaft() -> (Vector3, Vector3, Vector3) {
    let (cs, sn) = (U::SHAFT_TILT.cos(), U::SHAFT_TILT.sin());
    (Vector3::new(cs, 0.0, sn), Vector3::new(0.0, 1.0, 0.0), Vector3::new(-sn, 0.0, cs))
}
/// The synchronized elevator's incidence against the longitudinal stick: the UH-1H's table (huey.rs SE_X / SE_Y;
/// the AH-1's linkage is "non-linear gearing" in CR-3144 without numbers: est.).
const SE_X: [f64; 15] = [
    -0.1638, -0.1525, -0.127, -0.1016, -0.0762, -0.0508, -0.0254, 0.0, 0.0254, 0.0508, 0.0762, 0.1016, 0.127, 0.1525,
    0.1638,
];
const SE_Y: [f64; 15] = [
    0.0224, 0.0174, 0.0, -0.0192, -0.0384, -0.0541, -0.069, -0.082, -0.085, -0.0803, -0.0628, -0.03, 0.0035, 0.0593,
    0.0942,
];
fn lerp_table(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    if x <= xs[0] {
        return ys[0];
    }
    for i in 1..xs.len() {
        if x <= xs[i] {
            let t = (x - xs[i - 1]) / (xs[i] - xs[i - 1]);
            return ys[i - 1] + (ys[i] - ys[i - 1]) * t;
        }
    }
    ys[ys.len() - 1]
}
/// The UH-1H elevator's lift curve (hueyfm.js): linear to 0.3 rad, then falling to a flat plate.
fn cl_surface(a: f64) -> f64 {
    if a.abs() < 0.3 { a } else { a.signum() * (0.3 * (1.3 - a.abs())).max(0.69 * a.sin().abs()) }
}

impl Ah1tSim {
    pub fn new(grav: f64, tune: Tune) -> Self {
        Ah1tSim {
            grav,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            q: Quaternion::IDENTITY,
            w: Vector3::ZERO,
            omega: U::OMEGA,
            n1: [0.0; 2],
            n1i: 0.9,
            n2: 0.0,
            run: [false; 2],
            starter: false,
            clutch: true,
            gas_sec: [0.0; 2],
            gas_p: 0.0,
            q_eng: 0.0,
            torque: 0.0,
            torque_sec: [0.0; 2],
            fuel_flow: 0.0,
            li: 0.04,
            li_t: 0.05,
            tx: 0.0,
            ty: 0.0,
            ct: 0.0,
            thrust: 0.0,
            q_rotor: 0.0,
            q_tail: 0.0,
            tail_t: 0.0,
            tr_li: 0.05,
            mu: 0.0,
            stall: 0.0,
            vrs: 0.0,
            ge: 0.0,
            etl: 0.0,
            mast_bump: 0.0,
            c: Applied::default(),
            scas_out: [0.0; 3],
            scas: Scas::default(),
            throttles: None,
            engine_fail: [false; 2],
            coll: 0.0,
            landed: true,
            agl: 0.0,
            contacts: 0.0,
            driven: false,
            vib: 0.0,
            ias: 0.0,
            slip: 0.0,
            nz: 1.0,
            alt: 0.0,
            mass_op: U::MASS_OP,
            fuel_kg: U::FUEL_KG,
            events: Vec::new(),
            t: 0.0,
            low_rpm: false,
            settle: false,
            dead: None,
            overtorque_s: 0.0,
            skid_slip: [[0.0; 2]; 6],
            was_down: false,
            nsum: 0.0,
            tail_hit: false,
            q_shaft: 0.0,
            n2p: None,
            dn2: 0.0,
            tune,
        }
    }
    pub fn mass(&self) -> f64 {
        self.mass_op + self.fuel_kg
    }
    /// Gross weight (lb).
    pub fn gross_lb(&self) -> f64 {
        self.mass() * LB
    }
    /// Set the gross weight (lb) through the operating weight, the fuel kept.
    pub fn set_gross_lb(&mut self, lb: f64) {
        self.mass_op = lb / LB - self.fuel_kg;
    }
    /// Rotor speed / 100 % Nr.
    pub fn rpm(&self) -> f64 {
        self.omega / U::OMEGA
    }
    pub fn up(&self) -> Vector3 {
        Vector3::new(0.0, 1.0, 0.0).apply_quaternion(self.q)
    }
    pub fn forward(&self) -> Vector3 {
        Vector3::new(0.0, 0.0, -1.0).apply_quaternion(self.q)
    }
    pub fn heading(&self) -> f64 {
        let f = self.forward();
        f.x.atan2(-f.z)
    }
    /// `(pitch, roll, yaw)`: roll + = LEFT wing down (three z), as `HueySim::attitude`.
    pub fn attitude(&self) -> (f64, f64, f64) {
        let e = Euler::from_quaternion(self.q, Order::YXZ);
        (e.x, e.z, e.y)
    }
    pub fn world_point(&self, fr: [f64; 3]) -> Vector3 {
        from_f(v3(fr)).apply_quaternion(self.q).add(self.pos)
    }
    /// The inertias at the present mass (the estimate scales with mass).
    fn inertia(&self) -> [f64; 3] {
        let k = self.mass() / U::I_MASS;
        [U::I[0] * k, U::I[1] * k, U::I[2] * k]
    }

    /// As `HueySim::reset`: landed puts her on the ground; rpm >= 0.9 running and governed, < 0 cold and dark,
    /// else both sections at idle.
    pub fn reset(&mut self, pos: Vector3, yaw: f64, landed: bool, rpm: f64) {
        self.pos = pos;
        self.vel = Vector3::ZERO;
        self.w = Vector3::ZERO;
        self.q = Quaternion::from_euler(Euler::new(0.0, yaw, 0.0, Order::YXZ));
        self.landed = landed;
        self.settle = landed;
        self.dead = None;
        self.events.clear();
        self.tx = 0.0;
        self.ty = 0.0;
        self.mast_bump = 0.0;
        self.stall = 0.0;
        self.vrs = 0.0;
        self.overtorque_s = 0.0;
        let hot = rpm >= 0.9;
        let cold = rpm < 0.0;
        self.run = [!cold; 2];
        let n1 = if cold {
            0.0
        } else if hot {
            0.9
        } else {
            U::N1_IDLE
        };
        self.n1 = [n1; 2];
        self.n1i = n1;
        self.n2p = None;
        self.dn2 = 0.0;
        self.omega = if cold {
            0.0
        } else if hot {
            U::OMEGA * rpm.min(1.0)
        } else {
            U::OMEGA * 0.62
        };
        self.n2 = self.omega / U::OMEGA;
        self.clutch = true;
        let or = U::OMEGA * U::R;
        let ct0 = self.mass() * self.grav / (self.tune.air.rho * AREA * or * or);
        self.li = if landed { 0.01 } else { (ct0 / 2.0).sqrt() };
        self.c =
            Applied { coll: if landed { 0.0 } else { 0.45 }, lon: 0.0, lat: 0.0, ped: if landed { 0.0 } else { -0.2 } };
        self.scas_out = [0.0; 3];
    }

    fn ev(&mut self, e: EventKind) {
        self.events.push(Event { e, vy: None, hs: None });
    }

    /// One frame (substeps of at most 1/240 s), as `HueySim::step`; returns the first event by the Huey's priority.
    pub fn step(&mut self, dt: f64, ctl: &Ctl, env: &Env) -> Option<EventKind> {
        self.events.clear();
        let n = (dt / (1.0 / 240.0)).ceil().max(1.0) as usize;
        let h = dt / n as f64;
        for _ in 0..n {
            if self.dead.is_some() {
                break;
            }
            self.sub(h, ctl, env);
        }
        use EventKind::*;
        [Water, Rotor, Crash, Tailstrike, Hardland, Land].into_iter().find(|&p| self.events.iter().any(|e| e.e == p))
    }

    // ---------------------------------------------------------------- controls: the servos, then the SCAS
    fn servos(&mut self, h: f64, ctl: &Ctl, mm: &Mods, wb: Vector3) {
        let r = if mm.hyd >= 1.0 { 6.0 } else { 0.9 };
        let k = if mm.hyd >= 1.0 { 1.0 } else { 0.75 };
        let mv = |cur: f64, t: f64| cur + clamp(t - cur, -r * h, r * h);
        let c = &mut self.c;
        c.coll = mv(c.coll, clamp(ctl.coll, 0.0, 1.0) * if mm.hyd >= 1.0 { 1.0 } else { 0.9 });
        c.lon = mv(c.lon, clamp(ctl.cy, -1.0, 1.0) * k);
        c.lat = mv(c.lat, clamp(ctl.cx, -1.0, 1.0) * k);
        c.ped += clamp(clamp(ctl.pedal, -1.0, 1.0) - c.ped, -4.0 * h, 4.0 * h);
        self.coll = c.coll;
        // SCAS: rate damping (FRD rates: p roll right, q pitch up, r yaw right); off without hydraulics
        let s = self.scas;
        let live = mm.hyd_ok && self.omega > 0.5 * U::OMEGA;
        let tgt = [-s.gain[0] * wb.y, -s.gain[1] * wb.x, -s.gain[2] * wb.z];
        let tau = [0.08, 0.08, 0.05];
        for i in 0..3 {
            let t = if s.on[i] && live { clamp(tgt[i], -s.authority, s.authority) } else { 0.0 };
            self.scas_out[i] += (t - self.scas_out[i]) * (h / tau[i]).min(1.0);
        }
    }
    fn lon(&self) -> f64 {
        clamp(self.c.lon + self.scas_out[0], -1.0, 1.0)
    }
    fn lat(&self) -> f64 {
        clamp(self.c.lat + self.scas_out[1], -1.0, 1.0)
    }
    fn ped(&self) -> f64 {
        clamp(self.c.ped + self.scas_out[2], -1.0, 1.0)
    }

    // ---------------------------------------------------------------- main rotor (HueySim::main_rotor's twin)
    fn main_rotor(&mut self, h: f64, mm: &Mods, vb: Vector3, wb: Vector3, z_ground: f64) {
        let air = self.tune.air;
        let (xs, ys, zs) = shaft();
        let om = self.omega.max(0.5);
        let vt = om * U::R;
        let vh = vb.add(cross(wb, v3(U::HUB)));
        let (us, vs, ws) = (vh.dot(xs), vh.dot(ys), vh.dot(zs));
        let (mx, my) = (us / vt, vs / vt);
        let mu = mx.hypot(my);
        self.mu = mu;
        let lc = -ws / vt + mx * self.tx + my * self.ty;
        let th0 = U::COLL_MIN + U::COLL_SPAN * self.c.coll;
        let th75 = th0 + 0.75 * U::TWIST;
        let lam = self.li + lc;
        let mut ct = (U::SIGMA * U::A / 2.0)
            * (th0 * (1.0 / 3.0 + mu * mu / 2.0) + U::TWIST * (1.0 / 4.0 + mu * mu / 4.0) - lam / 2.0);
        let lon = -U::CYC_LON * self.lon();
        let lat = U::CYC_LAT * self.lat();
        let a1 = mu * (8.0 / 3.0 * th0 + 2.0 * U::TWIST - 2.0 * lam) / (1.0 - mu * mu / 2.0);
        // the retreating blade at 0.75 R: pitch, flapping, MINUS the inflow angle (the inflow is + down here). huey.rs
        // (hueyfm.js) adds it, which puts a fast, heavy rotor in "stall" at a sixth of its real loading: a native
        // departure (findings: "Native departures")
        let a_ret = th75 + (lon + a1).max(0.0) * if mx > 0.0 { 1.0 } else { 0.0 } - lam.atan2((0.75 - mu).max(0.12));
        let ct_max = U::SIGMA * (0.135 - 0.25 * mu * mu);
        self.stall = sstep(U::STALL_A, U::STALL_A + 0.07, a_ret).max(sstep(ct_max * 0.9, ct_max * 1.2, ct));
        ct *= 1.0 - 0.18 * self.stall;
        let lh = (ct.abs() / 2.0).sqrt() + 1e-4;
        let zr = z_ground.max(0.55 * U::R);
        let ge = if z_ground.is_finite() {
            let a = U::R / (4.0 * zr);
            let b = mu / lh;
            a * a / (1.0 + b * b * 1.5)
        } else {
            0.0
        };
        self.ge = ge;
        self.li_t = inflow_target(ct, lc, mu) * (1.0 - ge);
        let tau = clamp(0.849 / (4.0 * lam.abs().max(0.02) * om), 0.04, 0.35);
        self.li += (self.li_t - self.li) * (h / tau).min(1.0);
        self.vrs = vrs_level(ct, lc, mu);
        self.etl = sstep(0.5, 1.6, mu / lh);
        if self.vrs > 0.05 {
            ct *= 1.0 - self.vrs * (0.1 + 0.12 * (self.t * 7.3).sin() * (self.t * 2.9 + 1.0).sin());
        }
        let ct_eff = ct * mm.lift;
        self.ct = ct_eff;
        self.thrust = ct_eff * air.rho * AREA * vt * vt;
        let cdm = 6.0 * ct.abs() / (U::SIGMA * U::A);
        let tip = ((vt + us.abs()) / air.sound - self.tune.mach_dd).max(0.0);
        let cd = self.tune.cd0 - 0.0216 * cdm
            + 0.4 * cdm * cdm
            + self.tune.mach_k * tip * tip
            + 0.02 * self.stall
            + 0.012 * (1.0 - mm.lift);
        let cq = ct * (1.12 * self.li + lc) + U::SIGMA * cd / 8.0 * (1.0 + 4.65 * mu * mu);
        self.q_rotor = cq * air.rho * AREA * vt * vt * U::R;
        // tip-path plane (no stabilizer bar)
        let tf = 16.0 / (U::LOCK * om);
        let rt = om / U::OMEGA;
        let (mut ttx, mut tty) = (lon, lat);
        if mu > 1e-4 {
            let (dx, dy) = (mx / mu, my / mu);
            let kx = (mu.atan2(lam.abs().max(1e-4)) / 2.0).tan();
            let b1 = (4.0 / 3.0 * mu * U::PRECONE + kx * self.li * 1.1) / (1.0 + mu * mu / 2.0);
            ttx += -a1 * dx - b1 * dy;
            tty += -a1 * dy + b1 * dx;
        }
        let (p, q) = (wb.x, wb.y);
        ttx += tf * q * 0.62 - 0.55 * p / om;
        tty += -tf * p * 0.62 - 0.55 * q / om;
        ttx -= 0.05 * self.stall;
        tty -= 0.035 * self.stall;
        let kf = (h / tf.max(0.02)).min(1.0);
        self.tx += (ttx - self.tx) * kf;
        self.ty += (tty - self.ty) * kf;
        let lean = self.tx.hypot(self.ty);
        if lean > U::MAST_STOP {
            self.tx *= U::MAST_STOP / lean;
            self.ty *= U::MAST_STOP / lean;
            if ct.abs() < 0.0009 && rt > 0.5 {
                self.mast_bump += h;
            }
        }
    }

    // ---------------------------------------------------------------- tail rotor (HueySim::tail_rotor's twin)
    fn tail_rotor(&mut self, h: f64, mm: &Mods, vb: Vector3, wb: Vector3) {
        let air = self.tune.air;
        let om = (self.omega * U::TR_RATIO).max(1.0);
        let vtip = om * U::TR_R;
        let vt = cross(wb, v3(U::TR_HUB)).add(vb);
        let th = U::TR_PITCH0 - U::TR_PITCH_K * self.ped();
        let lc = vt.y / vtip;
        let mu = vt.x.hypot(vt.z) / vtip;
        let lam = self.tr_li + lc;
        let ct = clamp((U::TR_SIGMA * U::A / 2.0) * (th * (1.0 / 3.0 + mu * mu / 2.0) - lam / 2.0), -0.018, 0.018);
        let tgt = inflow_target(ct, lc, mu);
        self.tr_li += (tgt - self.tr_li) * (h / 0.03).min(1.0);
        let live = if mm.tail > 0.0 { 1.0 } else { 0.0 };
        self.tail_t = (ct * air.rho * TR_AREA * vtip * vtip * U::TR_BLOCK
            - U::TR_DAMP * vt.y * (om / (U::OMEGA * U::TR_RATIO)).min(1.0))
            * mm.tail;
        let cdm = 6.0 * ct.abs() / (U::TR_SIGMA * U::A);
        let cq = ct * (1.15 * self.tr_li + lc) + U::TR_SIGMA * (0.009 + 0.4 * cdm * cdm) / 8.0 * (1.0 + 4.65 * mu * mu);
        self.q_tail = (cq * air.rho * TR_AREA * vtip * vtip * U::TR_R).max(0.0) * live * U::TR_RATIO;
    }

    // ---------------------------------------------------------------- T400 twin pac and drivetrain (drivetrain's twin)
    fn drivetrain(&mut self, h: f64, ctl: &Ctl, mm: &Mods, env: &Env) {
        let air = self.tune.air;
        let grips = self.throttles.unwrap_or([ctl.throttle; 2]);
        let fuel_ok = env.fuel.is_none_or(|f| f > 0.0) && ctl.fuel;
        self.starter = ctl.starter && self.n1.iter().any(|&n| n < 0.6);
        let g_idle = 0.18;
        // the governor (one Nf demand for both sections; the beep trims 97..101.5 %, manual 1-12)
        let beep = clamp(ctl.beep, -0.03, 0.015);
        let e = (1.0 + beep) - self.n2;
        let n2p = self.n2p.unwrap_or(self.n2);
        self.dn2 += ((self.n2 - n2p) / h - self.dn2) * (h * 8.0).min(1.0);
        self.n2p = Some(self.n2);
        let raw = self.n1i + e * 5.0 - self.dn2 * 1.2 + 0.04 * self.c.coll;
        let mut wind_up = true;
        let p_sec = power_available_int(&air) * 745.7 / 2.0 * mm.power;
        let full = ((U::N1_MAX - 0.68) / 0.32).powf(1.6);
        let mut gas_total = 0.0;
        let mut ff = 0.0;
        for i in 0..2 {
            let grip = clamp(grips[i], 0.0, 1.0);
            let cutoff = grip < 0.02;
            let ok = fuel_ok && mm.engine_ok && !self.engine_fail[i];
            if self.run[i] && (!ok || cutoff) {
                self.run[i] = false;
                self.ev(EventKind::Flameout);
            }
            if !self.run[i] && ok && !cutoff && self.n1[i] > 0.12 && (self.starter || self.n1[i] > 0.5) {
                self.run[i] = true;
                self.ev(EventKind::Lightoff);
            }
            let n1_grip = if grip <= g_idle {
                U::N1_IDLE * (0.9 + 0.1 * grip / g_idle)
            } else {
                U::N1_IDLE + (U::N1_MAX - U::N1_IDLE) * (grip - g_idle) / (1.0 - g_idle)
            };
            let hi = n1_grip.min(U::N1_MAX);
            let n1c = if !self.run[i] {
                if self.starter { 0.26 } else { 0.0 }
            } else if ctl.gov_emer {
                n1_grip
            } else {
                if (raw > hi && e > 0.0) || (raw < U::N1_IDLE && e < 0.0) {
                    wind_up = false;
                }
                clamp(raw, U::N1_IDLE, hi)
            };
            let n = &mut self.n1[i];
            if self.run[i] && *n >= 0.4 {
                *n += clamp((n1c - *n) * 2.2, -0.28, 0.1) * h;
            } else if self.run[i] {
                *n += clamp((n1c.max(if self.starter { 0.45 } else { 0.33 }) - *n) * 0.35, -0.05, 0.05) * h;
            } else {
                *n += if n1c > 0.0 { (n1c - *n) * 0.22 } else { -*n * 0.12 } * h;
            }
            *n = n.max(0.0);
            let gas = if self.run[i] {
                p_sec * (((*n - 0.68) / 0.32).max(0.0).powf(1.6) / full + 0.006 * sstep(0.12, 0.6, *n))
            } else {
                0.0
            };
            self.gas_sec[i] = gas;
            gas_total += gas;
            if self.run[i] {
                ff += t400_fuel_lbh(gas / 745.7, &air);
            }
        }
        if !ctl.gov_emer {
            let top = self.n1.iter().cloned().fold(U::N1_IDLE, f64::max).max(U::N1_MAX);
            if wind_up {
                self.n1i = clamp(self.n1i + e * 2.2 * h, U::N1_IDLE, top);
            }
        }
        self.fuel_flow = ff / (3600.0 * LB);
        self.gas_p = gas_total;
        let qe = gas_total / U::OMEGA * (2.0 - self.n2).max(0.0);
        let q_load = self.q_rotor
            + self.q_tail
            + 400.0 * (self.omega / U::OMEGA)
            + if mm.xmsn_ok { 0.0 } else { 12000.0 } * self.omega.signum();
        let ir = U::I_ROTOR + U::I_TAIL_REF;
        let ie = U::I_ENG_REF;
        let qef = 80.0 * self.n2 + 600.0 * self.n2 * self.n2 + 500.0 * (self.n2 - 1.08).max(0.0);
        let nr = self.omega / U::OMEGA;
        let engaged = self.n2 >= nr - 1e-4;
        let s = if engaged { ((ir * (qe - qef) + ie * q_load) / (ir + ie)).max(0.0) } else { 0.0 };
        self.clutch = engaged && s > 0.0;
        let om0 = self.omega;
        self.omega = (self.omega + (s - q_load) / ir * h).max(0.0);
        if self.clutch {
            self.n2 = self.omega / U::OMEGA;
        } else {
            self.n2 = (self.n2 + (qe - qef) / ie / U::OMEGA * h).max(0.0);
        }
        self.q_eng = s;
        self.torque = s / Q_NM_100 * 100.0;
        let share = if gas_total > 1.0 { s * self.omega / gas_total } else { 0.0 };
        for i in 0..2 {
            self.torque_sec[i] = self.gas_sec[i] * share / 745.7 / U::SHP_PER_PCT_SINGLE;
        }
        if self.torque > 100.0 {
            self.overtorque_s += h;
        }
        self.driven = self.clutch && self.run.iter().any(|&r| r);
        self.q_shaft = self.q_rotor + U::I_ROTOR * (self.omega - om0) / h;
        self.low_rpm = self.omega / U::OMEGA < 0.92 && (self.run.iter().any(|&r| r) || self.omega > 3.0);
    }

    // ---------------------------------------------------------------- one substep (HueySim::sub's twin)
    fn sub(&mut self, h: f64, ctl: &Ctl, env: &Env) {
        let air = self.tune.air;
        let fs = air.sigma();
        let (xs, ys, zs) = shaft();
        self.t += h;
        let mm = env.mods.unwrap_or(Mods::NONE);
        let mass = self.mass();
        let [ixx, iyy, izz] = self.inertia();
        let g = self.grav;
        let iq = self.q.invert();
        let vb = to_f(self.vel.apply_quaternion(iq));
        let mut wb = to_f(self.w);
        self.servos(h, ctl, &mm, wb);
        if let Some(f) = env.fuel {
            self.fuel_kg = U::FUEL_KG * clamp(f, 0.0, 100.0) / 100.0;
        }
        if self.settle {
            self.settle_skids(env);
        }
        let hub_w = self.world_point(U::HUB);
        let zg = hub_w.y - (env.ground_y)(hub_w.x, hub_w.z).max(-50.0);
        self.main_rotor(h, &mm, vb, wb, zg);
        self.tail_rotor(h, &mm, vb, wb);
        self.drivetrain(h, ctl, &mm, env);

        let mut fb = Vector3::ZERO;
        let mut mb = Vector3::ZERO;
        let hub = v3(U::HUB);
        let n = xs.multiply_scalar(self.tx).add_scaled_vector(ys, self.ty).add_scaled_vector(zs, -1.0).normalize();
        let mut f = n.multiply_scalar(self.thrust);
        let hv = vb.add(cross(wb, hub));
        let ip = hv.add_scaled_vector(zs, -hv.dot(zs));
        let ipl = ip.length();
        let vtm = self.omega.max(1.0) * U::R;
        if ipl > 0.1 {
            f = f.add_scaled_vector(ip, -(U::SIGMA * 0.0087 / 4.0) * self.mu * air.rho * AREA * vtm * vtm / ipl);
        }
        fb = fb.add(f);
        mb = mb.add(cross(hub, f));
        mb = mb.add_scaled_vector(zs, self.q_shaft);
        let f = Vector3::new(0.0, self.tail_t, 0.0);
        fb = fb.add(f);
        mb = mb.add(cross(v3(U::TR_HUB), f));
        // fuselage (Talbot's form) with the rotor's downwash at low speed
        let vlen = vb.length();
        let (u, vv) = (vb.x, vb.y);
        let vi = self.li.max(0.0) * self.omega.max(1.0) * U::R;
        let wake = 1.0 - sstep(4.0, 18.0, u.hypot(vv));
        let w = vb.z - 0.9 * vi * wake;
        let au = u.abs();
        use U::fus as F;
        let d1 = 0.5 * 1.225 * self.tune.flat_plate_ft2() / 10.7639;
        let l1t = if au > 3.0 { F::L1 * w * w / au } else { 0.0 };
        fb.x += u * (-d1 * au + l1t) * fs;
        fb.y += vv * (-F::D2 * vv.abs() - F::Y1 * au) * fs;
        fb.z += w * (-F::D3 * w.abs() - F::L1 * au) * fs;
        mb.y += F::M1 * w * au * sstep(5.0, 15.0, au) * fs;
        mb.z += -F::N1 * vv * u * sstep(3.0, 10.0, au) * fs;
        mb.z += -2600.0 * wb.z * (0.4 + wake) - 850.0 * wb.z * wb.z.abs();
        mb.x += -600.0 * wb.x;
        // the rotor's wash on the tail surfaces and the wings (the UH-1H elevator's)
        let vhz = u.hypot(vv);
        let ee = (vhz - 11.0) / 6.0;
        let dw = vi * (0.9 * wake + 1.6 * (-(ee * ee)).exp() + 1.4 * sstep(12.0, 30.0, vhz));
        // stub wings: two halves in the rotor's wash (the full wake in the hover)
        let q0 = 0.5 * air.rho;
        let a_w = 2.0 * PI * U::WING_AR / (U::WING_AR + 2.0);
        for pos in U::WING_POS {
            let p = v3(pos);
            let lv = vb.add(cross(wb, p));
            let wl = lv.z - vi * (1.6 * wake + 0.5 * (1.0 - wake));
            let ul = lv.x.abs().max(0.5);
            let a = wl.atan2(ul) + U::WING_INC;
            let v2 = ul * ul + wl * wl;
            // attached to 0.25 rad (CL 1.04), then a flat plate
            let sa = a.sin();
            let (cl, cd) = if a.abs() < 0.25 {
                (a_w * a, 0.012 + (a_w * a).powi(2) / (PI * U::WING_AR * 0.8))
            } else {
                let cl = a.signum() * (1.04 - 2.0 * (a.abs() - 0.25)).max(0.0).max(0.9 * (2.0 * a).sin().abs());
                (cl, 0.05 + 1.2 * sa * sa)
            };
            let s = q0 * v2 * U::WING_S / 2.0;
            let vn = v2.sqrt();
            // the wing moves along e = (ul, wl) / |v| (x flipped flying backwards); lift on (ez, -ex), drag on -e
            let (ex, ez) = (ul / vn, wl / vn);
            let sx = if lv.x < 0.0 { -1.0 } else { 1.0 };
            let f = Vector3::new(sx * (ez * cl * s - ex * cd * s), 0.0, -ex * cl * s - ez * cd * s);
            fb = fb.add(f);
            mb = mb.add(cross(p, f));
        }
        // synchronized elevator
        {
            let stab = v3(U::STAB_POS);
            let hv = vb.add(cross(wb, stab));
            let wl = hv.z - dw;
            let ul = hv.x.abs().max(1.0);
            let inc = lerp_table(&SE_X, &SE_Y, -self.lon() * 0.1638) + U::SE_RIG;
            let a = wl.atan2(ul) + inc;
            let v2 = ul * ul + wl * wl;
            let cl = cl_surface(a);
            let f = Vector3::new(0.0, 0.0, -U::STAB_H1 * v2 * cl * fs);
            fb = fb.add(f);
            mb = mb.add(cross(stab, f));
        }
        // fin
        {
            let fin = v3(U::FIN_POS);
            let hv = vb.add(cross(wb, fin));
            let ul = hv.x.abs().max(1.0);
            let b = hv.y.atan2(ul);
            let v2 = ul * ul + hv.y * hv.y;
            let cl = (if b.abs() < 0.35 { b } else { b.signum() * 0.35 }) - U::FIN_CAMBER;
            let f = Vector3::new(0.0, -U::FIN_K1 * v2 * cl * sstep(2.0, 12.0, ul) * fs, 0.0);
            fb = fb.add(f);
            mb = mb.add(cross(fin, f));
        }
        self.nz = -fb.z / (mass * g);
        let mut fw = Vector3::ZERO;
        let mut tw = Vector3::ZERO;
        self.contact(h, env, &mm, mass, iq, &mut fw, &mut tw);
        let mut f = from_f(fb).apply_quaternion(self.q).add(fw);
        f.y -= mass * g;
        self.vel = self.vel.add_scaled_vector(f, h / mass);
        self.pos = self.pos.add_scaled_vector(self.vel, h);
        mb = mb.add(to_f(tw.apply_quaternion(iq)));
        let (p, q, r) = (wb.x, wb.y, wb.z);
        wb.x += (mb.x + (iyy - izz) * q * r) / ixx * h;
        wb.y += (mb.y + (izz - ixx) * p * r) / iyy * h;
        wb.z += (mb.z + (ixx - iyy) * p * q) / izz * h;
        self.w = from_f(wb);
        let ang = self.w.length() * h;
        if ang > 1e-9 {
            self.q = self.q.multiply(Quaternion::from_axis_angle(self.w.normalize(), ang)).normalize();
        }
        self.ias = vb.x.hypot(vb.y) * crate::huey::KT * fs.sqrt();
        self.slip = clamp(vb.y / vlen.max(5.0) * 2.5, -1.0, 1.0);
        self.alt = self.pos.y;
        self.vib = (0.15 * self.stall
            + 0.5 * self.vrs
            + mm.vib
            + if self.etl > 0.2 && self.etl < 0.8 { 0.08 } else { 0.0 }
            + (self.mu - 0.25).max(0.0) * 2.0)
            .min(1.0);
        self.rotor_strike(env);
    }

    // ---------------------------------------------------------------- skids (HueySim::contact's twin)
    fn ground_at(env: &Env, x: f64, z: f64) -> f64 {
        (env.ground_y)(x, z)
    }
    fn surface_vel(env: &Env, x: f64, z: f64) -> Vector3 {
        match env.surf_vel.and_then(|f| f(x, z)) {
            Some(sv) => Vector3::new(sv.vx + sv.w * (z - sv.cz), sv.vy, sv.vz - sv.w * (x - sv.cx)),
            None => Vector3::ZERO,
        }
    }
    fn settle_skids(&mut self, env: &Env) {
        self.settle = false;
        let mut g = -1e9_f64;
        for [x, y] in U::SKIDS {
            let p = self.world_point([x, y, U::SKID_Z]);
            g = g.max((env.ground_y)(p.x, p.z));
        }
        self.pos.y = g + U::SKID_Z - 0.035;
        self.vel = Self::surface_vel(env, self.pos.x, self.pos.z);
        self.landed = true;
        self.was_down = true;
        self.skid_slip = [[0.0; 2]; 6];
    }
    fn eff_mass(&self, r: Vector3, d: Vector3, mass: f64, iq: Quaternion) -> f64 {
        let emb = to_f(r.cross(d).apply_quaternion(iq));
        let [ixx, iyy, izz] = self.inertia();
        1.0 / (1.0 / mass + emb.x * emb.x / ixx + emb.y * emb.y / iyy + emb.z * emb.z / izz)
    }
    #[allow(clippy::too_many_arguments)]
    fn contact(&mut self, h: f64, env: &Env, mm: &Mods, mass: f64, iq: Quaternion, fw: &mut Vector3, tw: &mut Vector3) {
        let ow = self.w.apply_quaternion(self.q);
        let (k, c) = (240000.0, 21000.0);
        let tol = mm.skid_tol;
        let mut n = 0.0;
        let mut nsum = 0.0;
        let mut first: Option<(f64, f64)> = None;
        let mut gmin = 1e9_f64;
        let mut fwd = self.forward();
        fwd.y = 0.0;
        if fwd.length_sq() < 1e-6 {
            fwd = Vector3::new(0.0, 0.0, -1.0);
        }
        let fwd = fwd.normalize();
        let lat = Vector3::new(-fwd.z, 0.0, fwd.x);
        for i in 0..U::SKIDS.len() {
            let [sx, sy] = U::SKIDS[i];
            let r = from_f(Vector3::new(sx, sy, U::SKID_Z)).apply_quaternion(self.q);
            let p = r.add(self.pos);
            let pen = Self::ground_at(env, p.x, p.z) - p.y;
            gmin = gmin.min(-pen);
            if pen <= 0.0 {
                self.skid_slip[i] = [0.0, 0.0];
                continue;
            }
            if (env.water)(p.x, p.z) {
                self.ev(EventKind::Water);
                self.dead = Some(Dead::Water);
                return;
            }
            let w = ow.cross(r).add(self.vel).sub(Self::surface_vel(env, p.x, p.z));
            if first.is_none() {
                first = Some((w.y, w.x.hypot(w.z)));
            }
            let nf = (k * pen.min(0.25) - c * w.y * if w.y < 0.0 { 1.0 } else { 0.3 }
                + if pen > 0.25 { 3e6 * (pen - 0.25) } else { 0.0 })
            .max(0.0);
            n += 1.0;
            nsum += nf;
            let (vl, vs) = (w.dot(fwd), w.dot(lat));
            let share = nf / nf.max(self.nsum).max(1.0) * 0.5 / h;
            self.skid_slip[i][0] += vl * h;
            self.skid_slip[i][1] += vs * h;
            let fl = -(vl + self.skid_slip[i][0] * 6.0) * self.eff_mass(r, fwd, mass, iq) * share;
            let fs = -(vs + self.skid_slip[i][1] * 6.0) * self.eff_mass(r, lat, mass, iq) * share;
            let (ml, ms) = (0.45 * nf, 0.7 * nf);
            if fl.abs() > ml {
                self.skid_slip[i][0] = 0.0;
            }
            if fs.abs() > ms {
                self.skid_slip[i][1] = 0.0;
            }
            let f = Vector3::new(0.0, nf, 0.0)
                .add_scaled_vector(fwd, clamp(fl, -ml, ml))
                .add_scaled_vector(lat, clamp(fs, -ms, ms));
            *fw = fw.add(f);
            *tw = tw.add(r.cross(f));
        }
        self.agl = gmin.max(0.0);
        self.contacts = n;
        self.nsum = nsum;
        let tilt = clamp(self.up().y, -1.0, 1.0).acos();
        if n > 0.0 && !self.was_down {
            if let Some((vy, hs)) = first {
                if vy < -8.0 * tol || hs > 14.0 * tol || tilt > 0.7 {
                    self.ev(EventKind::Crash);
                    self.dead = Some(Dead::Crash);
                    return;
                }
                let e = if vy < -4.5 * tol || hs > 9.0 * tol || tilt > 0.42 {
                    EventKind::Hardland
                } else {
                    EventKind::Land
                };
                self.events.push(Event { e, vy: Some(vy), hs: Some(hs) });
            }
        }
        if n > 0.0 && tilt > 0.75 {
            self.ev(EventKind::Crash);
            self.dead = Some(Dead::Crash);
            return;
        }
        self.was_down = n > 0.0;
        let wt = mass * self.grav;
        self.landed =
            n >= 2.0 && nsum > 0.08 * wt && self.vel.distance_to(Self::surface_vel(env, self.pos.x, self.pos.z)) < 2.5;
        let p = self.world_point(U::TAIL_SKID);
        let g_t = Self::ground_at(env, p.x, p.z);
        if p.y < g_t - 0.25 {
            if (self.vel.length() > 2.0 || self.attitude().0 > 0.15) && !self.tail_hit {
                self.tail_hit = true;
                self.ev(EventKind::Tailstrike);
            }
            self.pos.y += (g_t - 0.25 - p.y).min(0.05);
            if self.vel.y < 0.0 {
                self.vel.y *= 0.5;
            }
        } else if p.y > g_t {
            self.tail_hit = false;
        }
        let p = self.world_point(U::NOSE);
        if p.y < Self::ground_at(env, p.x, p.z) - 0.3 {
            self.ev(EventKind::Crash);
            self.dead = Some(Dead::Crash);
        }
    }
    fn rotor_strike(&mut self, env: &Env) {
        if self.omega < 3.0 {
            return;
        }
        let (xs, ys, zs) = shaft();
        let hub = self.world_point(U::HUB);
        let n = xs.multiply_scalar(self.tx).add_scaled_vector(ys, self.ty).add_scaled_vector(zs, -1.0).normalize();
        for k in 0..8 {
            let a = k as f64 * 0.785;
            let e = Vector3::new(a.cos(), a.sin(), 0.0);
            let e = e.add_scaled_vector(n, -e.dot(n)).normalize();
            let w = from_f(e.multiply_scalar(U::R)).apply_quaternion(self.q).add(hub);
            if w.y < (env.ground_y)(w.x, w.z) {
                self.ev(EventKind::Rotor);
                self.dead = Some(Dead::Rotor);
                return;
            }
        }
    }
}

/// Angles in degrees for read-outs.
pub fn deg(r: f64) -> f64 {
    r / D2R
}
