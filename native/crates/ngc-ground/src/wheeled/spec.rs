//! The wheeled vehicle tables: the spec shape vehiclefm.js reads, and the data of game/js/units/wheeled/m151.js,
//! m35.js and civilian.js. Every number is written as the JS writes it (same literal, same arithmetic order) so the
//! prepared values come out bit-identical (tests/spec_golden.rs).

use std::f64::consts::PI;

pub const KMH: f64 = 3.6;
pub const HP: f64 = 745.7;
pub const LBFT: f64 = 1.3558;
pub const MPH: f64 = 2.23694;
pub const IN: f64 = 0.0254;
pub const FT: f64 = 0.3048;
pub const LB: f64 = 0.45359;
pub const GAL: f64 = 3.78541;

/// Which propeller drives an axle (`axle.driven`: 'F' | 'R' | null).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driven {
    F,
    R,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diff {
    Open,
    Locked,
    Lockable,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Axle {
    pub z: f64,
    pub wheels: [usize; 2],
    pub solid: bool,
    /// `axle.bogie`: axles with the same key share their load (the M35's walking bogie)
    pub bogie: Option<&'static str>,
    pub freq: f64,
    pub bump: f64,
    pub droop: f64,
    pub zeta: [f64; 2],
    pub rc: f64,
    pub camber0: Option<f64>,
    pub camber_gain: Option<f64>,
    pub toe_gain: Option<f64>,
    pub arb: Option<f64>,
    pub driven: Option<Driven>,
    /// `axle.final` (undefined on an undriven axle: NaN here, never read there)
    pub final_: f64,
    pub diff: Option<Diff>,
    /// spring rate override N/m
    pub k: Option<f64>,
    /// unsprung mass override kg
    pub unsprung: Option<f64>,
}

impl Default for Axle {
    fn default() -> Self {
        Axle {
            z: 0.0,
            wheels: [0, 1],
            solid: false,
            bogie: None,
            freq: 1.5,
            bump: 0.08,
            droop: 0.08,
            zeta: [0.25, 0.35],
            rc: 0.0,
            camber0: None,
            camber_gain: None,
            toe_gain: None,
            arb: None,
            driven: None,
            final_: f64::NAN,
            diff: None,
            k: None,
            unsprung: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WheelSpec {
    pub id: &'static str,
    pub x: f64,
    pub z: f64,
    pub axle: usize,
    pub tyre: &'static str,
    pub steer: bool,
    pub front: bool,
    pub dual: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Turbo {
    pub rpm0: f64,
    pub rpm1: f64,
    pub lag: f64,
    pub na: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Starter {
    pub torque: f64,
    pub rpm: f64,
    pub catch: f64,
    pub crank_time: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Engine {
    pub name: &'static str,
    pub diesel: bool,
    pub disp: f64,
    pub curve: Vec<[f64; 2]>,
    pub installed: Option<f64>,
    pub turbo: Option<Turbo>,
    pub governor: Option<[f64; 2]>,
    pub fric: [f64; 3],
    pub inertia: f64,
    pub idle: f64,
    pub stall: f64,
    pub redline: f64,
    pub idle_thr: f64,
    pub idle_gain: f64,
    pub idle_max: f64,
    pub starter: Starter,
    pub clutch_cap: f64,
    pub eta_ind: [f64; 2],
    pub oil_psi: f64,
    pub oil_rpm: f64,
    pub aircooled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gearbox {
    pub ratios: Vec<f64>,
    pub reverse: f64,
    pub synchro: Vec<bool>,
    pub pattern: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    PartTime,
    Full,
    Sprag,
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Transfer {
    pub high: f64,
    /// `transfer.low` (null when there is no low range)
    pub low: Option<f64>,
    pub front: Front,
    pub low_locks: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drive {
    pub gb_i: f64,
    pub prop_i: f64,
    pub loss: Option<f64>,
    pub spin_loss: f64,
    pub sprag_lead: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Park {
    Rear,
    Prop,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AirBrakes {
    pub max: f64,
    pub warn: f64,
    pub fill: f64,
    pub use_: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Brakes {
    pub front: f64,
    pub rear: f64,
    pub park: Park,
    pub park_t: f64,
    pub air: Option<AirBrakes>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cooling {
    pub thermostat: f64,
    pub heat_frac: f64,
    pub ua: f64,
    pub heat_cap: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    pub ford: f64,
    pub kit: bool,
    pub kit_ford: f64,
    pub sealed: bool,
    pub intake: [f64; 3],
    pub kit_intake: [f64; 3],
    pub ignition: [f64; 3],
    pub points: Vec<[f64; 3]>,
    pub vol: f64,
    pub hull_h: f64,
    pub area: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub id: String,
    pub role: &'static str,
    pub at: [f64; 3],
    pub eye: [f64; 3],
    pub gun: Option<&'static str>,
    pub face: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dims {
    pub l: f64,
    pub w: f64,
    pub h: f64,
    pub wheelbase: f64,
    pub track: f64,
    pub clearance: f64,
    pub box_: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Published {
    pub vmax: f64,
    pub range: Option<f64>,
    pub turn_circle: Option<f64>,
    pub ford: f64,
}

/// A vehicle spec (the object m151.js / m35.js / civilian.js export).
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    pub side: i32,
    pub kind: &'static str,
    pub mass: f64,
    pub payload_xc: Option<f64>,
    pub cg: [f64; 3],
    pub dims: Dims,
    pub axles: Vec<Axle>,
    pub bogie_pairs: Vec<[usize; 2]>,
    pub wheels: Vec<WheelSpec>,
    /// steer { max, ackermann (?? 0.9), zRef, turns }
    pub steer_max: f64,
    pub steer_ackermann: Option<f64>,
    pub steer_zref: f64,
    pub steer_turns: f64,
    pub engine: Engine,
    pub gearbox: Gearbox,
    pub transfer: Transfer,
    pub drive: Drive,
    pub brakes: Brakes,
    pub cda: f64,
    pub fuel_capacity: f64,
    pub diesel_fuel: bool,
    pub volts: Option<f64>,
    pub cooling: Option<Cooling>,
    pub water: Water,
    pub hull: Vec<[f64; 3]>,
    pub collide: Vec<[f64; 4]>,
    pub seats: Vec<Seat>,
    /// damage component boxes in the JS object's key order (a null box stays: `radiator: null` on the Beetle)
    pub components: Vec<(&'static str, Option<[f64; 6]>)>,
    pub cargo_at: Option<[f64; 3]>,
    pub inertia: Option<[f64; 3]>,
    pub published: Published,
}

fn seat(id: &str, role: &'static str, at: [f64; 3], eye: [f64; 3]) -> Seat {
    Seat { id: id.to_string(), role, at, eye, gun: None, face: None }
}

fn w(id: &'static str, x: f64, z: f64, axle: usize, tyre: &'static str, steer: bool, front: bool) -> WheelSpec {
    WheelSpec { id, x, z, axle, tyre, steer, front, dual: false }
}

fn std_starter(torque: f64, rpm: f64, catch: f64, crank_time: f64) -> Starter {
    Starter { torque, rpm, catch, crank_time: Some(crank_time) }
}

// ------------------------------------------------------------------------------------------------ M151A2
pub fn m151() -> Spec {
    let wb = 85.0 * IN;
    let track = 53.0 * IN;
    let (zf, zr, xt) = (-wb / 2.0, wb / 2.0, track / 2.0);
    let ty = "7.00-16 NDT";
    Spec {
        id: "m151",
        name: "M151A2 MUTT",
        side: 1,
        kind: "jeep",
        mass: 1100.0,
        payload_xc: Some(800.0 * LB),
        cg: [0.0, 0.60, zf + 0.48 * wb],
        dims: Dims {
            l: 133.0 * IN,
            w: 64.0 * IN,
            h: 71.0 * IN,
            wheelbase: wb,
            track,
            clearance: 9.5 * IN,
            box_: [3.38, 1.63, 1.15],
        },
        axles: vec![
            Axle {
                z: zf,
                wheels: [0, 1],
                solid: false,
                freq: 1.7,
                bump: 0.085,
                droop: 0.095,
                zeta: [0.28, 0.42],
                rc: 0.10,
                camber0: Some(0.0),
                camber_gain: Some(0.35),
                driven: Some(Driven::F),
                final_: 4.86,
                diff: Some(Diff::Open),
                ..Axle::default()
            },
            Axle {
                z: zr,
                wheels: [2, 3],
                solid: false,
                freq: 1.85,
                bump: 0.085,
                droop: 0.110,
                zeta: [0.28, 0.42],
                rc: 0.30,
                camber0: Some(0.0),
                camber_gain: Some(0.85),
                toe_gain: Some(0.45),
                driven: Some(Driven::R),
                final_: 4.86,
                diff: Some(Diff::Open),
                ..Axle::default()
            },
        ],
        bogie_pairs: vec![],
        wheels: vec![
            w("FL", -xt, zf, 0, ty, true, true),
            w("FR", xt, zf, 0, ty, true, true),
            w("RL", -xt, zr, 1, ty, false, false),
            w("RR", xt, zr, 1, ty, false, false),
        ],
        steer_max: 0.47,
        steer_ackermann: Some(0.85),
        steer_zref: zr,
        steer_turns: 4.0,
        engine: Engine {
            name: "L-142 4-cyl 2.3 l petrol",
            diesel: false,
            disp: 2.32,
            curve: vec![
                [0.0, 60.0],
                [500.0, 112.0],
                [800.0, 135.0],
                [1200.0, 158.0],
                [1800.0, 128.0 * LBFT],
                [2400.0, 170.0],
                [3000.0, 158.0],
                [3500.0, 143.0],
                [4000.0, 71.0 * HP / (4000.0 / 60.0 * 2.0 * PI)],
                [4400.0, 108.0],
                [5000.0, 75.0],
            ],
            installed: Some(0.87),
            turbo: None,
            governor: None,
            fric: [14.0, 4.0, 1.2],
            inertia: 0.20,
            idle: 650.0,
            stall: 280.0,
            redline: 4400.0,
            idle_thr: 0.115,
            idle_gain: 0.9,
            idle_max: 0.32,
            starter: std_starter(70.0, 260.0, 170.0, 0.35),
            clutch_cap: 290.0,
            eta_ind: [0.29, 0.33],
            oil_psi: 40.0,
            oil_rpm: 2000.0,
            aircooled: false,
        },
        gearbox: Gearbox {
            ratios: vec![6.42, 3.55, 1.84, 1.00],
            reverse: 6.11,
            synchro: vec![true; 4],
            pattern: "1-2 / 3-4 / R",
        },
        transfer: Transfer { high: 1.0, low: None, front: Front::PartTime, low_locks: false },
        drive: Drive { gb_i: 0.05, prop_i: 0.03, loss: Some(0.09), spin_loss: 2.5, sprag_lead: None },
        brakes: Brakes { front: 1150.0, rear: 760.0, park: Park::Rear, park_t: 1100.0, air: None },
        cda: 2.0,
        fuel_capacity: 17.0 * GAL,
        diesel_fuel: false,
        volts: Some(24.0),
        cooling: Some(Cooling { thermostat: 82.0, heat_frac: 0.30, ua: 380.0, heat_cap: 1.15e5 }),
        water: Water {
            ford: 21.0 * IN,
            kit: true,
            kit_ford: 60.0 * IN,
            sealed: true,
            intake: [0.25, 0.95, -1.05],
            kit_intake: [0.55, 1.75, -0.55],
            ignition: [0.0, 0.70, -1.25],
            points: vec![
                [-0.7, 0.36, -1.4],
                [0.7, 0.36, -1.4],
                [-0.7, 0.36, 1.3],
                [0.7, 0.36, 1.3],
                [-0.75, 0.85, -1.4],
                [0.75, 0.85, -1.4],
                [-0.75, 0.85, 1.3],
                [0.75, 0.85, 1.3],
            ],
            vol: 0.55,
            hull_h: 0.55,
            area: 1.1,
        },
        hull: vec![
            [-0.6, 0.42, -1.70],
            [0.6, 0.42, -1.70],
            [0.0, 0.31, -0.98],
            [-0.55, 0.40, 1.68],
            [0.55, 0.40, 1.68],
            [0.0, 0.25, zf],
            [0.0, 0.25, zr],
            [0.0, 0.27, 0.0],
            [-0.81, 0.55, -1.68],
            [0.81, 0.55, -1.68],
            [-0.81, 0.55, 1.68],
            [0.81, 0.55, 1.68],
            [-0.81, 1.02, -1.55],
            [0.81, 1.02, -1.55],
            [-0.81, 1.02, 1.62],
            [0.81, 1.02, 1.62],
            [-0.81, 0.98, 0.0],
            [0.81, 0.98, 0.0],
            [-0.72, 1.48, -0.52],
            [0.72, 1.48, -0.52],
            [0.0, 1.72, 0.45],
        ],
        collide: vec![
            [-0.5, 0.6, -1.6, 0.28],
            [0.5, 0.6, -1.6, 0.28],
            [-0.62, 0.65, -0.5, 0.3],
            [0.62, 0.65, -0.5, 0.3],
            [-0.62, 0.65, 0.6, 0.3],
            [0.62, 0.65, 0.6, 0.3],
            [-0.5, 0.65, 1.55, 0.28],
            [0.5, 0.65, 1.55, 0.28],
            [0.0, 1.1, 0.0, 0.45],
        ],
        seats: vec![
            seat("driver", "driver", [-0.36, 0.62, 0.05], [-0.36, 1.38, 0.14]),
            seat("front", "passenger", [0.36, 0.62, 0.05], [0.36, 1.38, 0.14]),
            Seat { gun: Some("M60"), ..seat("gunner", "gunner", [0.0, 0.62, 0.95], [0.0, 1.62, 0.55]) },
            seat("rearL", "passenger", [-0.36, 0.62, 0.95], [-0.36, 1.34, 0.92]),
        ],
        components: vec![
            ("engine", Some([-0.42, 0.40, -1.55, 0.42, 0.95, -0.80])),
            ("radiator", Some([-0.45, 0.45, -1.72, 0.45, 0.92, -1.58])),
            ("fuelTank", Some([-0.62, 0.40, -0.05, -0.12, 0.62, 0.55])),
            ("battery", Some([0.25, 0.45, 0.05, 0.6, 0.65, 0.4])),
            ("gearbox", Some([-0.2, 0.30, -0.80, 0.2, 0.62, -0.25])),
        ],
        cargo_at: None,
        inertia: None,
        published: Published {
            vmax: 66.0 / 2.23694,
            range: Some(300.0 * 1609.34),
            turn_circle: Some(35.75 * FT),
            ford: 21.0 * IN,
        },
    }
}

// ------------------------------------------------------------------------------------------------ M35A2
pub fn m35() -> Spec {
    let wb = 154.0 * IN;
    let bogie = 52.0 * IN;
    let track = 72.0 * IN;
    let zf = -wb / 2.0;
    let zb = wb / 2.0;
    let z1 = zb - bogie / 2.0;
    let z2 = zb + bogie / 2.0;
    let xt = track / 2.0;
    let ty = "9.00-20 NDT";
    let rear = |z: f64, wheels: [usize; 2]| Axle {
        z,
        wheels,
        solid: true,
        bogie: Some("rear"),
        freq: 2.0,
        bump: 0.11,
        droop: 0.24,
        zeta: [0.10, 0.12],
        rc: 0.72,
        driven: Some(Driven::R),
        final_: 6.72,
        diff: Some(Diff::Open),
        ..Axle::default()
    };
    let dual =
        |id: &'static str, x: f64, z: f64, axle: usize| WheelSpec { dual: true, ..w(id, x, z, axle, ty, false, false) };
    let mut seats = vec![
        seat("driver", "driver", [-0.48, 1.42, -0.74], [-0.48, 2.25, -0.80]),
        seat("front", "passenger", [0.48, 1.42, -0.74], [0.48, 2.25, -0.80]),
        Seat { gun: Some("M2"), ..seat("ring", "gunner", [0.48, 1.85, -0.95], [0.48, 2.62, -0.95]) },
    ];
    for i in 0..16 {
        let s = if i < 8 { -1.0 } else { 1.0 };
        let k = (i % 8) as f64;
        seats.push(Seat {
            face: Some(-s),
            ..seat(&format!("troop{i}"), "troop", [s * 0.92, 1.72, 0.2 + k * 0.44], [s * 0.82, 2.48, 0.2 + k * 0.44])
        });
    }
    Spec {
        id: "m35",
        name: "M35A2 2 1/2-ton 6x6",
        side: 1,
        kind: "truck",
        mass: 13030.0 * LB,
        payload_xc: Some(5000.0 * LB),
        cg: [0.0, 1.05, zb - 0.42 * wb],
        dims: Dims {
            l: 22.0 * FT + 4.0 * IN,
            w: 8.0 * FT,
            h: 9.0 * FT + 4.0 * IN,
            wheelbase: wb,
            track,
            clearance: 11.5 * IN,
            box_: [6.7, 2.44, 2.0],
        },
        axles: vec![
            Axle {
                z: zf,
                wheels: [0, 1],
                solid: true,
                freq: 1.75,
                bump: 0.09,
                droop: 0.08,
                zeta: [0.25, 0.35],
                rc: 0.78,
                driven: Some(Driven::F),
                final_: 6.72,
                diff: Some(Diff::Open),
                ..Axle::default()
            },
            rear(z1, [2, 3]),
            rear(z2, [4, 5]),
        ],
        bogie_pairs: vec![[2, 4], [3, 5]],
        wheels: vec![
            w("FL", -xt, zf, 0, ty, true, true),
            w("FR", xt, zf, 0, ty, true, true),
            dual("ML", -xt, z1, 1),
            dual("MR", xt, z1, 1),
            dual("RL", -xt, z2, 2),
            dual("RR", xt, z2, 2),
        ],
        steer_max: 0.40,
        steer_ackermann: Some(0.85),
        steer_zref: zb,
        steer_turns: 7.0,
        engine: Engine {
            name: "LDT-465-1C multifuel 7.8 l turbo",
            diesel: true,
            disp: 7.83,
            curve: vec![
                [0.0, 200.0],
                [500.0, 280.0],
                [800.0, 340.0],
                [1200.0, 395.0],
                [1600.0, 432.0],
                [2000.0, 330.0 * LBFT],
                [2300.0, 405.0],
                [2600.0, 134.0 * HP / (2600.0 / 60.0 * 2.0 * PI)],
                [2850.0, 320.0],
                [3000.0, 250.0],
            ],
            installed: Some(0.94),
            turbo: Some(Turbo { rpm0: 850.0, rpm1: 1800.0, lag: 1.1, na: 0.70 }),
            governor: Some([2600.0, 2850.0]),
            fric: [42.0, 12.0, 5.0],
            inertia: 1.9,
            idle: 650.0,
            stall: 330.0,
            redline: 2850.0,
            idle_thr: 0.14,
            idle_gain: 1.4,
            idle_max: 0.4,
            starter: std_starter(300.0, 200.0, 140.0, 1.2),
            clutch_cap: 950.0,
            eta_ind: [0.38, 0.44],
            oil_psi: 45.0,
            oil_rpm: 1800.0,
            aircooled: false,
        },
        gearbox: Gearbox {
            ratios: vec![6.06, 3.50, 1.80, 1.00, 0.78],
            reverse: 6.00,
            synchro: vec![false, true, true, true, true],
            pattern: "R-1-2-3-4-5",
        },
        transfer: Transfer { high: 1.0, low: Some(1.96), front: Front::Sprag, low_locks: false },
        drive: Drive { gb_i: 0.4, prop_i: 0.25, loss: Some(0.10), spin_loss: 25.0, sprag_lead: Some(1.03) },
        brakes: Brakes {
            front: 4200.0,
            rear: 4600.0,
            park: Park::Prop,
            park_t: 2600.0,
            air: Some(AirBrakes { max: 120.0, warn: 60.0, fill: 1.4, use_: 7.0 }),
        },
        cda: 5.2,
        fuel_capacity: 50.0 * GAL,
        diesel_fuel: true,
        volts: Some(24.0),
        cooling: Some(Cooling { thermostat: 82.0, heat_frac: 0.28, ua: 1500.0, heat_cap: 4.5e5 }),
        water: Water {
            ford: 30.0 * IN,
            kit: true,
            kit_ford: 72.0 * IN,
            sealed: true,
            intake: [0.95, 1.62, -1.75],
            kit_intake: [0.95, 2.75, -1.2],
            ignition: [0.0, 1.0, -2.3],
            points: vec![
                [-1.0, 0.75, -2.8],
                [1.0, 0.75, -2.8],
                [-1.1, 1.15, 3.6],
                [1.1, 1.15, 3.6],
                [-1.1, 1.15, 0.2],
                [1.1, 1.15, 0.2],
                [-1.0, 1.5, -1.2],
                [1.0, 1.5, -1.2],
            ],
            vol: 2.0,
            hull_h: 0.9,
            area: 3.2,
        },
        hull: vec![
            [-1.05, 0.70, -3.02],
            [1.05, 0.70, -3.02],
            [0.0, 0.32, zf],
            [0.0, 0.33, z1],
            [0.0, 0.33, z2],
            [-0.45, 0.62, 0.4],
            [0.45, 0.62, 0.4],
            [-0.45, 0.62, 3.5],
            [0.45, 0.62, 3.5],
            [-1.22, 1.12, -0.25],
            [1.22, 1.12, -0.25],
            [-1.22, 1.12, 3.72],
            [1.22, 1.12, 3.72],
            [-1.22, 2.05, -0.25],
            [1.22, 2.05, -0.25],
            [-1.22, 2.05, 3.72],
            [1.22, 2.05, 3.72],
            [-1.0, 2.35, -1.55],
            [1.0, 2.35, -1.55],
            [-1.0, 2.35, -0.45],
            [1.0, 2.35, -0.45],
            [-0.6, 1.75, -2.85],
            [0.6, 1.75, -2.85],
            [-1.22, 2.8, 0.2],
            [1.22, 2.8, 0.2],
            [-1.22, 2.8, 3.5],
            [1.22, 2.8, 3.5],
        ],
        collide: vec![
            [-0.75, 1.0, -2.9, 0.4],
            [0.75, 1.0, -2.9, 0.4],
            [-0.8, 1.7, -1.0, 0.55],
            [0.8, 1.7, -1.0, 0.55],
            [-0.95, 1.6, 0.4, 0.5],
            [0.95, 1.6, 0.4, 0.5],
            [-0.95, 1.6, 1.8, 0.5],
            [0.95, 1.6, 1.8, 0.5],
            [-0.95, 1.6, 3.3, 0.5],
            [0.95, 1.6, 3.3, 0.5],
        ],
        seats,
        components: vec![
            ("engine", Some([-0.5, 0.75, -2.65, 0.5, 1.55, -1.65])),
            ("radiator", Some([-0.55, 0.8, -2.95, 0.55, 1.6, -2.75])),
            ("fuelTank", Some([-1.12, 0.65, -1.35, -0.62, 1.1, -0.45])),
            ("battery", Some([0.62, 0.7, -1.35, 1.12, 1.05, -0.65])),
            ("gearbox", Some([-0.3, 0.6, -1.65, 0.3, 1.05, -0.9])),
            ("cargo", Some([-1.15, 1.32, -0.2, 1.15, 2.0, 3.7])),
        ],
        cargo_at: Some([0.0, 1.6, 1.75]),
        inertia: None,
        published: Published {
            vmax: 56.0 / 2.23694,
            range: Some(350.0 * 1609.34),
            turn_circle: Some(72.0 * FT),
            ford: 30.0 * IN,
        },
    }
}

// ------------------------------------------------------------------------------------------------ civilian.js helpers
fn quad(wb: f64, tf: f64, tr: f64, tyre: &'static str) -> Vec<WheelSpec> {
    vec![
        w("FL", -tf / 2.0, -wb / 2.0, 0, tyre, true, true),
        w("FR", tf / 2.0, -wb / 2.0, 0, tyre, true, true),
        w("RL", -tr / 2.0, wb / 2.0, 1, tyre, false, false),
        w("RR", tr / 2.0, wb / 2.0, 1, tyre, false, false),
    ]
}

fn box_hull(l: f64, wd: f64, y_lo: f64, _y_hi: f64, z_off: f64, extra: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let x = wd / 2.0;
    let z0 = -l / 2.0 + z_off;
    let z1 = l / 2.0 + z_off;
    let mut v = vec![
        [-x * 0.8, y_lo, z0 + 0.1],
        [x * 0.8, y_lo, z0 + 0.1],
        [-x * 0.8, y_lo, z1 - 0.1],
        [x * 0.8, y_lo, z1 - 0.1],
        [0.0, y_lo - 0.02, z_off],
        [-x, y_lo + 0.25, z0],
        [x, y_lo + 0.25, z0],
        [-x, y_lo + 0.25, z1],
        [x, y_lo + 0.25, z1],
    ];
    v.extend_from_slice(extra);
    v
}

fn spheres(l: f64, wd: f64, y: f64, z_off: f64, r: f64) -> Vec<[f64; 4]> {
    let x = wd / 2.0 - r * 0.8;
    let z0 = -l / 2.0 + r + z_off;
    let z1 = l / 2.0 - r + z_off;
    let zm = z_off;
    vec![
        [-x, y, z0, r],
        [x, y, z0, r],
        [-x, y, zm, r],
        [x, y, zm, r],
        [-x, y, z1, r],
        [x, y, z1, r],
        [0.0, y + 0.45, zm, r * 1.3],
    ]
}

fn water8(
    ford: f64,
    intake: [f64; 3],
    ignition: [f64; 3],
    points: Vec<[f64; 3]>,
    vol: f64,
    hull_h: f64,
    area: f64,
) -> Water {
    Water {
        ford,
        kit: false,
        kit_ford: f64::NAN,
        sealed: false,
        intake,
        kit_intake: [f64::NAN; 3],
        ignition,
        points,
        vol,
        hull_h,
        area,
    }
}

fn comps5(
    e: [f64; 6],
    rad: Option<[f64; 6]>,
    tank: [f64; 6],
    bat: [f64; 6],
    gb: [f64; 6],
) -> Vec<(&'static str, Option<[f64; 6]>)> {
    vec![
        ("engine", Some(e)),
        ("radiator", rad),
        ("fuelTank", Some(tank)),
        ("battery", Some(bat)),
        ("gearbox", Some(gb)),
    ]
}

fn petrol(
    name: &'static str,
    disp: f64,
    installed: f64,
    curve: Vec<[f64; 2]>,
    fric: [f64; 3],
    inertia: f64,
    idle: f64,
    stall: f64,
    redline: f64,
    idle_thr: f64,
    idle_gain: f64,
    idle_max: f64,
    starter: Starter,
    clutch_cap: f64,
    eta_ind: [f64; 2],
    oil_psi: f64,
    oil_rpm: f64,
) -> Engine {
    Engine {
        name,
        diesel: false,
        disp,
        curve,
        installed: Some(installed),
        turbo: None,
        governor: None,
        fric,
        inertia,
        idle,
        stall,
        redline,
        idle_thr,
        idle_gain,
        idle_max,
        starter,
        clutch_cap,
        eta_ind,
        oil_psi,
        oil_rpm,
        aircooled: false,
    }
}

// ------------------------------------------------------------------------------------------------ Land Rover Series III 109
pub fn landrover() -> Spec {
    let lrwb = 109.0 * IN;
    let lrt = 51.5 * IN;
    Spec {
        id: "landrover",
        name: "Land Rover Series III 109",
        side: 0,
        kind: "civ4x4",
        mass: 1530.0,
        payload_xc: None,
        cg: [0.0, 0.78, lrwb / 2.0 - 0.47 * lrwb],
        dims: Dims {
            l: 175.0 * IN,
            w: 66.0 * IN,
            h: 81.0 * IN,
            wheelbase: lrwb,
            track: lrt,
            clearance: 8.25 * IN,
            box_: [4.45, 1.68, 1.4],
        },
        axles: vec![
            Axle {
                z: -lrwb / 2.0,
                wheels: [0, 1],
                solid: true,
                freq: 1.5,
                bump: 0.085,
                droop: 0.09,
                zeta: [0.22, 0.32],
                rc: 0.62,
                driven: Some(Driven::F),
                final_: 4.7,
                diff: Some(Diff::Open),
                ..Axle::default()
            },
            Axle {
                z: lrwb / 2.0,
                wheels: [2, 3],
                solid: true,
                freq: 1.75,
                bump: 0.10,
                droop: 0.10,
                zeta: [0.22, 0.32],
                rc: 0.66,
                driven: Some(Driven::R),
                final_: 4.7,
                diff: Some(Diff::Open),
                ..Axle::default()
            },
        ],
        bogie_pairs: vec![],
        wheels: quad(lrwb, lrt, lrt, "7.50-16"),
        steer_max: 0.42,
        steer_ackermann: Some(0.8),
        steer_zref: lrwb / 2.0,
        steer_turns: 3.75,
        engine: petrol(
            "2286 cc 4-cyl petrol",
            2.29,
            0.95,
            vec![
                [0.0, 90.0],
                [500.0, 130.0],
                [900.0, 152.0],
                [1500.0, 120.0 * LBFT],
                [2000.0, 160.0],
                [2500.0, 152.0],
                [3000.0, 143.0],
                [3500.0, 132.0],
                [4000.0, 70.0 * HP / (4000.0 / 60.0 * 2.0 * PI)],
                [4500.0, 98.0],
                [5000.0, 70.0],
            ],
            [14.0, 4.2, 1.3],
            0.24,
            600.0,
            270.0,
            4600.0,
            0.11,
            0.9,
            0.32,
            std_starter(65.0, 240.0, 160.0, 0.45),
            300.0,
            [0.29, 0.33],
            45.0,
            2000.0,
        ),
        gearbox: Gearbox {
            ratios: vec![3.68, 2.22, 1.50, 1.00],
            reverse: 4.02,
            synchro: vec![true; 4],
            pattern: "R-1-2-3-4",
        },
        transfer: Transfer { high: 1.148, low: Some(2.35), front: Front::PartTime, low_locks: true },
        drive: Drive { gb_i: 0.06, prop_i: 0.03, loss: Some(0.10), spin_loss: 3.0, sprag_lead: None },
        brakes: Brakes { front: 1250.0, rear: 900.0, park: Park::Prop, park_t: 700.0, air: None },
        cda: 1.85,
        fuel_capacity: 16.0 * 4.546,
        diesel_fuel: false,
        volts: Some(12.0),
        cooling: Some(Cooling { thermostat: 82.0, heat_frac: 0.30, ua: 380.0, heat_cap: 1.3e5 }),
        water: water8(
            0.50,
            [0.3, 1.05, -1.6],
            [0.1, 0.72, -1.7],
            vec![
                [-0.7, 0.45, -1.9],
                [0.7, 0.45, -1.9],
                [-0.7, 0.45, 2.0],
                [0.7, 0.45, 2.0],
                [-0.8, 1.0, -1.9],
                [0.8, 1.0, -1.9],
                [-0.8, 1.0, 2.0],
                [0.8, 1.0, 2.0],
            ],
            1.0,
            0.6,
            1.4,
        ),
        hull: box_hull(
            4.45,
            1.68,
            0.30,
            1.9,
            0.1,
            &[[-0.8, 2.0, -0.6], [0.8, 2.0, -0.6], [-0.8, 1.9, 2.1], [0.8, 1.9, 2.1]],
        ),
        collide: spheres(4.45, 1.68, 0.75, 0.1, 0.32),
        seats: vec![
            seat("driver", "driver", [0.42, 0.84, -0.03], [0.42, 1.60, 0.11]),
            seat("front", "passenger", [-0.42, 0.84, -0.03], [-0.42, 1.60, 0.11]),
            seat("mid", "passenger", [0.0, 0.84, -0.03], [0.0, 1.60, 0.11]),
        ],
        components: comps5(
            [-0.45, 0.5, -2.1, 0.45, 1.15, -1.2],
            Some([-0.45, 0.5, -2.3, 0.45, 1.1, -2.15]),
            [0.1, 0.45, -0.7, 0.8, 0.75, -0.1],
            [-0.7, 0.8, -1.6, -0.4, 1.0, -1.2],
            [-0.25, 0.4, -1.2, 0.25, 0.75, -0.5],
        ),
        cargo_at: None,
        inertia: None,
        published: Published { vmax: 105.0 / 3.6, range: None, turn_circle: Some(47.0 * FT), ford: 0.5 },
    }
}

// ------------------------------------------------------------------------------------------------ Toyota Hilux 4WD (1980)
pub fn hilux() -> Spec {
    let hxwb = 2.585;
    let hxt = 1.39;
    Spec {
        id: "hilux",
        name: "Toyota Hilux 4WD (RN37)",
        side: 0,
        kind: "pickup",
        mass: 1360.0,
        payload_xc: None,
        cg: [0.0, 0.68, hxwb / 2.0 - 0.56 * hxwb],
        dims: Dims { l: 4.40, w: 1.65, h: 1.71, wheelbase: hxwb, track: hxt, clearance: 0.22, box_: [4.4, 1.65, 1.15] },
        axles: vec![
            Axle {
                z: -hxwb / 2.0,
                wheels: [0, 1],
                solid: true,
                freq: 1.45,
                bump: 0.08,
                droop: 0.09,
                zeta: [0.25, 0.35],
                rc: 0.55,
                driven: Some(Driven::F),
                final_: 4.375,
                diff: Some(Diff::Open),
                ..Axle::default()
            },
            Axle {
                z: hxwb / 2.0,
                wheels: [2, 3],
                solid: true,
                freq: 1.7,
                bump: 0.10,
                droop: 0.10,
                zeta: [0.22, 0.32],
                rc: 0.58,
                driven: Some(Driven::R),
                final_: 4.375,
                diff: Some(Diff::Open),
                ..Axle::default()
            },
        ],
        bogie_pairs: vec![],
        wheels: quad(hxwb, hxt, hxt, "7.00-15"),
        steer_max: 0.56,
        steer_ackermann: Some(0.85),
        steer_zref: hxwb / 2.0,
        steer_turns: 3.6,
        engine: petrol(
            "20R 2.2 l 4-cyl petrol",
            2.19,
            1.0,
            vec![
                [0.0, 85.0],
                [600.0, 130.0],
                [1000.0, 145.0],
                [1800.0, 160.0],
                [2800.0, 122.0 * LBFT],
                [3400.0, 160.0],
                [4000.0, 150.0],
                [4800.0, 90.0 * HP / (4800.0 / 60.0 * 2.0 * PI)],
                [5300.0, 118.0],
                [5800.0, 90.0],
            ],
            [12.0, 3.6, 1.0],
            0.17,
            750.0,
            300.0,
            5400.0,
            0.1,
            0.9,
            0.3,
            std_starter(55.0, 260.0, 170.0, 0.3),
            280.0,
            [0.30, 0.34],
            50.0,
            2500.0,
        ),
        gearbox: Gearbox {
            ratios: vec![3.58, 2.06, 1.38, 1.00],
            reverse: 3.80,
            synchro: vec![true; 4],
            pattern: "R-1-2-3-4",
        },
        transfer: Transfer { high: 1.0, low: Some(2.28), front: Front::PartTime, low_locks: false },
        drive: Drive { gb_i: 0.05, prop_i: 0.03, loss: Some(0.09), spin_loss: 2.5, sprag_lead: None },
        brakes: Brakes { front: 1300.0, rear: 750.0, park: Park::Rear, park_t: 900.0, air: None },
        cda: 1.25,
        fuel_capacity: 60.0,
        diesel_fuel: false,
        volts: Some(12.0),
        cooling: Some(Cooling { thermostat: 82.0, heat_frac: 0.30, ua: 360.0, heat_cap: 1.1e5 }),
        water: water8(
            0.45,
            [0.25, 0.95, -1.75],
            [0.1, 0.75, -1.6],
            vec![
                [-0.7, 0.45, -1.9],
                [0.7, 0.45, -1.9],
                [-0.7, 0.45, 2.0],
                [0.7, 0.45, 2.0],
                [-0.8, 0.95, -1.9],
                [0.8, 0.95, -1.9],
                [-0.8, 0.95, 2.0],
                [0.8, 0.95, 2.0],
            ],
            1.0,
            0.5,
            1.3,
        ),
        hull: box_hull(
            4.40,
            1.65,
            0.28,
            1.0,
            0.05,
            &[[-0.7, 1.72, -0.75], [0.7, 1.72, -0.75], [-0.7, 1.72, 0.25], [0.7, 1.72, 0.25]],
        ),
        collide: spheres(4.40, 1.65, 0.7, 0.05, 0.3),
        seats: vec![
            seat("driver", "driver", [0.38, 0.78, -0.12], [0.38, 1.50, 0.0]),
            seat("front", "passenger", [-0.38, 0.78, -0.12], [-0.38, 1.50, 0.0]),
            seat("bed", "passenger", [0.0, 0.95, 1.2], [0.0, 1.7, 1.2]),
        ],
        components: comps5(
            [-0.45, 0.45, -2.1, 0.45, 1.0, -1.25],
            Some([-0.45, 0.45, -2.25, 0.45, 1.0, -2.1]),
            [-0.6, 0.35, 0.9, 0.2, 0.6, 1.6],
            [0.4, 0.75, -1.7, 0.7, 0.95, -1.4],
            [-0.25, 0.35, -1.25, 0.25, 0.7, -0.6],
        ),
        cargo_at: None,
        inertia: None,
        published: Published { vmax: 145.0 / 3.6, range: None, turn_circle: None, ford: 0.45 },
    }
}

// ------------------------------------------------------------------------------------------------ VW Beetle 1200 (1980)
pub fn beetle() -> Spec {
    let vwwb = 2.40;
    let mut engine = petrol(
        "1192 cc air-cooled flat four",
        1.19,
        1.0,
        vec![
            [0.0, 45.0],
            [600.0, 62.0],
            [1200.0, 75.0],
            [2000.0, 82.0],
            [2800.0, 79.0],
            [3600.0, 25000.0 / (3600.0 / 60.0 * 2.0 * PI)],
            [4000.0, 58.0],
            [4400.0, 45.0],
        ],
        [6.0, 2.4, 0.8],
        0.13,
        850.0,
        330.0,
        4400.0,
        0.13,
        0.9,
        0.35,
        std_starter(32.0, 260.0, 170.0, 0.35),
        140.0,
        [0.28, 0.31],
        42.0,
        2500.0,
    );
    engine.aircooled = true;
    Spec {
        id: "beetle",
        name: "VW Beetle 1200",
        side: 0,
        kind: "car",
        mass: 800.0,
        payload_xc: None,
        cg: [0.0, 0.52, vwwb / 2.0 - 0.41 * vwwb],
        dims: Dims {
            l: 4.06,
            w: 1.55,
            h: 1.50,
            wheelbase: vwwb,
            track: 1.31,
            clearance: 0.15,
            box_: [4.06, 1.55, 1.1],
        },
        axles: vec![
            Axle {
                z: -vwwb / 2.0,
                wheels: [0, 1],
                solid: false,
                freq: 1.25,
                bump: 0.08,
                droop: 0.08,
                zeta: [0.22, 0.32],
                rc: 0.05,
                camber0: Some(0.01),
                camber_gain: Some(0.05),
                arb: Some(2500.0),
                driven: None,
                ..Axle::default()
            },
            Axle {
                z: vwwb / 2.0,
                wheels: [2, 3],
                solid: false,
                freq: 1.4,
                bump: 0.08,
                droop: 0.10,
                zeta: [0.22, 0.32],
                rc: 0.33,
                camber0: Some(0.0),
                camber_gain: Some(1.3),
                driven: Some(Driven::R),
                final_: 4.375,
                diff: Some(Diff::Open),
                ..Axle::default()
            },
        ],
        bogie_pairs: vec![],
        wheels: quad(vwwb, 1.31, 1.35, "5.60-15"),
        steer_max: 0.62,
        steer_ackermann: Some(0.85),
        steer_zref: vwwb / 2.0,
        steer_turns: 2.6,
        engine,
        gearbox: Gearbox {
            ratios: vec![3.80, 2.06, 1.26, 0.89],
            reverse: 3.88,
            synchro: vec![true; 4],
            pattern: "R-1-2-3-4",
        },
        transfer: Transfer { high: 1.0, low: None, front: Front::None, low_locks: false },
        drive: Drive { gb_i: 0.03, prop_i: 0.02, loss: Some(0.06), spin_loss: 1.5, sprag_lead: None },
        brakes: Brakes { front: 700.0, rear: 450.0, park: Park::Rear, park_t: 700.0, air: None },
        cda: 0.85,
        fuel_capacity: 40.0,
        diesel_fuel: false,
        volts: Some(12.0),
        cooling: Some(Cooling { thermostat: 90.0, heat_frac: 0.26, ua: 300.0, heat_cap: 9e4 }),
        water: water8(
            0.30,
            [0.1, 0.85, 1.75],
            [0.0, 0.5, 1.55],
            vec![
                [-0.6, 0.3, -1.6],
                [0.6, 0.3, -1.6],
                [-0.6, 0.3, 1.6],
                [0.6, 0.3, 1.6],
                [-0.7, 0.8, -1.6],
                [0.7, 0.8, -1.6],
                [-0.7, 0.8, 1.6],
                [0.7, 0.8, 1.6],
            ],
            1.2,
            0.7,
            1.2,
        ),
        hull: box_hull(
            4.06,
            1.55,
            0.22,
            0.9,
            0.05,
            &[[-0.6, 1.5, -0.1], [0.6, 1.5, -0.1], [-0.55, 1.42, 0.65], [0.55, 1.42, 0.65]],
        ),
        collide: spheres(4.06, 1.55, 0.6, 0.05, 0.3),
        seats: vec![
            seat("driver", "driver", [-0.33, 0.58, -0.05], [-0.33, 1.18, 0.08]),
            seat("front", "passenger", [0.33, 0.58, -0.05], [0.33, 1.18, 0.08]),
            seat("rearL", "passenger", [-0.33, 0.55, 0.75], [-0.33, 1.16, 0.75]),
            seat("rearR", "passenger", [0.33, 0.55, 0.75], [0.33, 1.16, 0.75]),
        ],
        components: comps5(
            [-0.5, 0.3, 1.25, 0.5, 0.85, 1.95],
            None,
            [-0.5, 0.45, -1.85, 0.5, 0.7, -1.35],
            [0.2, 0.3, 0.75, 0.5, 0.5, 1.0],
            [-0.3, 0.25, 0.75, 0.3, 0.55, 1.3],
        ),
        cargo_at: None,
        inertia: None,
        published: Published { vmax: 115.0 / 3.6, range: None, turn_circle: None, ford: 0.3 },
    }
}

// ------------------------------------------------------------------------------------------------ Lada 2101
pub fn lada() -> Spec {
    let ldwb = 2.424;
    Spec {
        id: "lada",
        name: "Lada 2101 (VAZ-2101)",
        side: 0,
        kind: "car",
        mass: 955.0,
        payload_xc: None,
        cg: [0.0, 0.54, ldwb / 2.0 - 0.53 * ldwb],
        dims: Dims {
            l: 4.073,
            w: 1.611,
            h: 1.44,
            wheelbase: ldwb,
            track: 1.349,
            clearance: 0.17,
            box_: [4.07, 1.61, 1.05],
        },
        axles: vec![
            Axle {
                z: -ldwb / 2.0,
                wheels: [0, 1],
                solid: false,
                freq: 1.25,
                bump: 0.08,
                droop: 0.08,
                zeta: [0.25, 0.35],
                rc: 0.07,
                camber0: Some(0.0),
                camber_gain: Some(0.3),
                arb: Some(9000.0),
                ..Axle::default()
            },
            Axle {
                z: ldwb / 2.0,
                wheels: [2, 3],
                solid: true,
                freq: 1.4,
                bump: 0.10,
                droop: 0.10,
                zeta: [0.22, 0.32],
                rc: 0.36,
                driven: Some(Driven::R),
                final_: 4.3,
                diff: Some(Diff::Open),
                ..Axle::default()
            },
        ],
        bogie_pairs: vec![],
        wheels: quad(ldwb, 1.349, 1.305, "155SR13"),
        steer_max: 0.62,
        steer_ackermann: Some(0.9),
        steer_zref: ldwb / 2.0,
        steer_turns: 3.0,
        engine: petrol(
            "VAZ-2101 1.2 l OHC petrol",
            1.198,
            1.0,
            vec![
                [0.0, 45.0],
                [800.0, 64.0],
                [1500.0, 76.0],
                [2500.0, 83.0],
                [3400.0, 87.0],
                [4400.0, 84.0],
                [5000.0, 77.0],
                [5600.0, 47070.0 / (5600.0 / 60.0 * 2.0 * PI)],
                [6000.0, 70.0],
                [6400.0, 58.0],
            ],
            [6.0, 2.2, 0.6],
            0.11,
            850.0,
            330.0,
            6200.0,
            0.1,
            0.9,
            0.3,
            std_starter(30.0, 280.0, 180.0, 0.3),
            160.0,
            [0.30, 0.34],
            55.0,
            3000.0,
        ),
        gearbox: Gearbox {
            ratios: vec![3.75, 2.30, 1.49, 1.00],
            reverse: 3.87,
            synchro: vec![true; 4],
            pattern: "R-1-2-3-4",
        },
        transfer: Transfer { high: 1.0, low: None, front: Front::None, low_locks: false },
        drive: Drive { gb_i: 0.03, prop_i: 0.02, loss: Some(0.06), spin_loss: 1.5, sprag_lead: None },
        brakes: Brakes { front: 950.0, rear: 420.0, park: Park::Rear, park_t: 650.0, air: None },
        cda: 0.85,
        fuel_capacity: 39.0,
        diesel_fuel: false,
        volts: Some(12.0),
        cooling: Some(Cooling { thermostat: 80.0, heat_frac: 0.30, ua: 300.0, heat_cap: 8e4 }),
        water: water8(
            0.30,
            [0.2, 0.8, -1.55],
            [0.0, 0.7, -1.45],
            vec![
                [-0.6, 0.3, -1.7],
                [0.6, 0.3, -1.7],
                [-0.6, 0.3, 1.7],
                [0.6, 0.3, 1.7],
                [-0.75, 0.75, -1.7],
                [0.75, 0.75, -1.7],
                [-0.75, 0.75, 1.7],
                [0.75, 0.75, 1.7],
            ],
            1.6,
            0.6,
            1.2,
        ),
        hull: box_hull(
            4.07,
            1.61,
            0.22,
            0.85,
            0.0,
            &[[-0.6, 1.42, -0.2], [0.6, 1.42, -0.2], [-0.6, 1.4, 0.6], [0.6, 1.4, 0.6]],
        ),
        collide: spheres(4.07, 1.61, 0.58, 0.0, 0.3),
        seats: vec![
            seat("driver", "driver", [-0.35, 0.52, -0.02], [-0.35, 1.13, 0.08]),
            seat("front", "passenger", [0.35, 0.52, -0.02], [0.35, 1.13, 0.08]),
            seat("rearL", "passenger", [-0.35, 0.52, 0.8], [-0.35, 1.12, 0.8]),
            seat("rearR", "passenger", [0.35, 0.52, 0.8], [0.35, 1.12, 0.8]),
        ],
        components: comps5(
            [-0.45, 0.35, -1.95, 0.45, 0.85, -1.15],
            Some([-0.45, 0.35, -2.05, 0.45, 0.8, -1.95]),
            [-0.55, 0.45, 1.1, 0.55, 0.7, 1.6],
            [0.35, 0.6, -1.5, 0.65, 0.8, -1.2],
            [-0.25, 0.3, -1.15, 0.25, 0.6, -0.5],
        ),
        cargo_at: None,
        inertia: None,
        published: Published { vmax: 142.0 / 3.6, range: None, turn_circle: None, ford: 0.3 },
    }
}

/// index.js `WHEELED_IDS` order.
pub const WHEELED_IDS: [&str; 6] = ["m151", "m35", "landrover", "hilux", "beetle", "lada"];

/// The spec of a wheeled vehicle id (index.js `WHEELED[id].spec`).
pub fn by_id(id: &str) -> Spec {
    match id {
        "m151" => m151(),
        "m35" => m35(),
        "landrover" => landrover(),
        "hilux" => hilux(),
        "beetle" => beetle(),
        "lada" => lada(),
        _ => panic!("unknown wheeled vehicle {id}"),
    }
}
