//! The tracked vehicles' parameter tables for trackfm (the `P` objects of game/js/units/armor/m60a3.js and m113.js:
//! running gear, suspension, engine, converter, transmission, hull probes and buoyancy columns, water), written as the
//! JS writes them (same literals, same arithmetic order; the probes and columns built by the same loops).

use ngc_core::jsmath;
use std::f64::consts::PI;

/// A wheel circle of the track envelope (`TRACK.FRONT` / `TRACK.REAR`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub z: f64,
    pub y: f64,
    pub r: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub gauge: f64,
    pub width: f64,
    pub pitch: f64,
    pub shoes: f64,
    pub thick: f64,
    pub wheel_r: f64,
    /// `TRACK.CONTACT` (a published ground contact length)
    pub contact: Option<f64>,
    pub wheels: Vec<f64>,
    pub front: Circle,
    pub rear: Circle,
    pub sprocket_r: f64,
    pub j_sprocket: f64,
    pub run_k: f64,
    pub run_c: f64,
    /// `TRACK.INTERNAL || 1`
    pub internal: f64,
    /// `TRACK.WALL_MU ?? 0.6`
    pub wall_mu: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Susp {
    /// `S.K[i] ?? S.K`: per station, or one rate for all
    pub k: Vec<f64>,
    /// `S.C[i] ?? 0`
    pub c: Vec<f64>,
    pub loadf: Option<Vec<f64>>,
    pub rebound: f64,
    pub bump: f64,
    pub bump_k: f64,
    pub bump_c: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineP {
    pub idle: f64,
    pub gov: f64,
    pub cutoff: f64,
    pub stall_rpm: f64,
    pub light_rpm: f64,
    pub curve: Vec<[f64; 2]>,
    pub friction: [f64; 2],
    pub j: f64,
    pub kgov: f64,
    pub tau: f64,
    pub starter: f64,
    pub starter_rpm: f64,
    pub crank_t: Option<f64>,
    pub fan_w: f64,
    pub sfc: f64,
    pub idle_fuel: f64,
    pub fuel_dens: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Conv {
    pub kf: f64,
    pub stall_tr: f64,
    pub coupling: f64,
    pub overrun: f64,
}

/// A selector position: a gear (`ratio`) or an automatic range (`auto`: the highest gear it shifts up to).
#[derive(Clone, Debug, PartialEq)]
pub struct RangeDef {
    pub name: &'static str,
    pub ratio: Option<f64>,
    pub auto: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lockup {
    pub ranges: Vec<&'static str>,
    pub sr: f64,
    pub on_rpm: f64,
    pub off_rpm: f64,
    pub cap: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Steer {
    /// `REF === 'input'` (cross-drive) or 'output' (controlled differential)
    pub ref_input: bool,
    pub k: f64,
    pub pivot: bool,
    pub cap: f64,
    pub free_diff: bool,
    pub brake_steer: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trans {
    /// in the JS object's key order
    pub ranges: Vec<RangeDef>,
    pub auto: Option<Vec<&'static str>>,
    pub up_rpm: f64,
    pub down_rpm: f64,
    pub final_: f64,
    pub lockup: Option<Lockup>,
    pub j_turbine: f64,
    pub turb_drag: f64,
    pub clutch_cap: f64,
    pub shift_t: f64,
    pub brake: f64,
    pub steer: Steer,
}
impl Trans {
    pub fn range(&self, name: &str) -> Option<&RangeDef> {
        self.ranges.iter().find(|r| r.name == name)
    }
}

/// A hull probe (`HULL.PROBES`): a point with its outward normal, friction, and optional own stiffness / damping.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub name: &'static str,
    pub p: [f64; 3],
    pub n: [f64; 3],
    pub mu: Option<f64>,
    pub k: Option<f64>,
    pub c: Option<f64>,
}

/// A buoyancy column (`HULL.COLS`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Col {
    pub x: f64,
    pub z: f64,
    pub ax: f64,
    pub az: f64,
    pub y0: f64,
    pub y1: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    pub clear: f64,
    pub k: f64,
    pub c: f64,
    pub intake_y: f64,
    /// `INTAKE_Z || 1.5`
    pub intake_z: f64,
    pub deck_y: f64,
    /// `DECK_Z || 0`
    pub deck_z: f64,
    pub probes: Vec<Probe>,
    pub cols: Vec<Col>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct WaterP {
    pub swims: bool,
    pub vane: bool,
    pub pumps: bool,
    pub vane_vol: f64,
    pub vane_y: f64,
    pub vane_z: f64,
    pub cd_x: f64,
    pub cd_y: f64,
    pub cd_v: f64,
    pub front_w: f64,
    pub track_ca: f64,
    pub track_loss: f64,
    pub leak: f64,
    pub leak_ford: f64,
    pub leak_over: f64,
    pub pump: f64,
    pub max_inside: Option<f64>,
    pub flood_crew: Option<f64>,
    pub running_gear_vol: f64,
    pub intake_t: Option<f64>,
}

/// One tracked vehicle's `P`.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackSpec {
    pub name: &'static str,
    pub mass: f64,
    pub cg: [f64; 3],
    pub i: [f64; 3],
    pub fuel_l: Option<f64>,
    pub aero_cda: Option<f64>,
    pub track: Track,
    pub susp: Susp,
    pub engine: EngineP,
    pub conv: Conv,
    pub trans: Trans,
    pub hull: Hull,
    pub water: WaterP,
    pub throw_lat: Option<f64>,
    pub throw_speed: Option<f64>,
    pub throw_time: Option<f64>,
}

fn rd(name: &'static str, ratio: f64) -> RangeDef {
    RangeDef { name, ratio: Some(ratio), auto: None }
}
fn add_probe(v: &mut Vec<Probe>, name: &'static str, p: [f64; 3], n: [f64; 3], mu: Option<f64>) {
    let l = jsmath::hypot3(n[0], n[1], n[2]);
    v.push(Probe { name, p, n: [n[0] / l, n[1] / l, n[2] / l], mu, k: None, c: None });
}

const IN: f64 = 0.0254;
const HP: f64 = 745.7;
const LBFT: f64 = 1.35582;

/// m60a3.js `M60A3`.
pub fn m60a3() -> TrackSpec {
    let c = 0.463;
    let mut probes = Vec::new();
    for x in [-0.95, 0.95] {
        for z in [-2.7, -1.35, 0.0, 1.35, 2.7] {
            add_probe(&mut probes, "belly", [x, c, z], [0.0, -1.0, 0.0], None);
        }
    }
    for x in [-1.0, 0.0, 1.0] {
        add_probe(&mut probes, "nose", [x, 0.78, -3.15], [0.0, -0.82, -0.57], None);
        add_probe(&mut probes, "noseLow", [x, 0.6, -2.9], [0.0, -0.82, -0.57], None);
        add_probe(&mut probes, "noseTip", [x, 1.04, -3.44], [0.0, -0.2, -1.0], None);
        add_probe(&mut probes, "glacis", [x, 1.39, -2.83], [0.0, 0.906, -0.423], None);
    }
    for x in [-1.0, 0.0, 1.0] {
        add_probe(&mut probes, "tailLow", [x, 0.78, 3.25], [0.0, -0.55, 0.83], None);
        add_probe(&mut probes, "tail", [x, 1.3, 3.5], [0.0, 0.0, 1.0], None);
    }
    for s in [-1.0, 1.0] {
        for z in [-2.9, -1.0, 1.0, 2.9] {
            add_probe(&mut probes, "fender", [s * 1.81, 1.5, z], [s, 0.1, 0.0], None);
            add_probe(&mut probes, "roofEdge", [s * 1.7, 1.8, z], [s * 0.6, 0.8, 0.0], None);
        }
    }
    for s in [-1.0, 1.0] {
        for z in [-1.35, 0.9] {
            add_probe(&mut probes, "turret", [s * 1.25, 2.55, z], [s * 0.5, 0.85, 0.0], None);
        }
    }
    add_probe(&mut probes, "turretTop", [0.0, 2.72, -0.5], [0.0, 1.0, 0.0], None);
    add_probe(&mut probes, "cupola", [0.552, 3.28, 0.125], [0.0, 1.0, 0.0], None);
    add_probe(&mut probes, "bustle", [0.0, 2.55, 1.35], [0.0, 0.3, 1.0], None);
    add_probe(&mut probes, "muzzle", [0.0, 2.097, -5.898], [0.0, 0.0, -1.0], Some(0.4));
    let last = probes.last_mut().unwrap();
    last.k = Some(2.5e5);
    last.c = Some(1.2e5);
    let mut cols = Vec::new();
    for z in [-2.2, 0.0, 2.2] {
        for x in [-0.55, 0.55] {
            cols.push(Col { x, z, ax: 0.55, az: 1.1, y0: c, y1: 1.0 });
            cols.push(Col { x: x * 1.36, z, ax: 0.75, az: 1.12, y0: 1.0, y1: 1.95 });
        }
    }
    TrackSpec {
        name: "M60A3 TTS",
        mass: 52617.0,
        cg: [0.0, 1.07, -0.16],
        i: [235e3, 255e3, 82e3],
        fuel_l: Some(1457.0),
        aero_cda: Some(9.0),
        track: Track {
            gauge: 115.0 * IN,
            width: 28.0 * IN,
            pitch: 0.176,
            shoes: 80.0,
            thick: 0.117,
            wheel_r: 13.0 * IN,
            contact: Some(4.235),
            wheels: vec![-2.117, -1.270, -0.423, 0.423, 1.270, 2.117],
            front: Circle { z: -2.91, y: 0.70, r: 0.31 },
            rear: Circle { z: 2.90, y: 1.10, r: 0.335 },
            sprocket_r: 0.176 / (2.0 * jsmath::sin(PI / 11.0)),
            j_sprocket: 320.0,
            run_k: 3e6,
            run_c: 1.5e5,
            internal: 1.0,
            wall_mu: None,
        },
        susp: Susp {
            k: vec![2.1e5; 6],
            c: vec![3.2e4, 3.2e4, 0.0, 0.0, 0.0, 3.2e4],
            loadf: Some(vec![1.162, 1.097, 1.032, 0.968, 0.903, 0.838]),
            rebound: 0.12,
            bump: 0.17,
            bump_k: 3e6,
            bump_c: 8e4,
        },
        engine: EngineP {
            idle: 750.0,
            gov: 2400.0,
            cutoff: 2560.0,
            stall_rpm: 380.0,
            light_rpm: 160.0,
            curve: vec![
                [0.0, 0.0],
                [500.0, 1050.0],
                [800.0, 1540.0],
                [1200.0, 1930.0],
                [1750.0, 1575.0 * LBFT],
                [2100.0, 2060.0],
                [2400.0, 643.0 * HP / (2400.0 / 9.549)],
                [2560.0, 1500.0],
                [2700.0, 0.0],
            ],
            friction: [90.0, 70.0],
            j: 3.6,
            kgov: 120.0,
            tau: 0.15,
            starter: 700.0,
            starter_rpm: 260.0,
            crank_t: Some(2.5),
            fan_w: (750.0 - 643.0) * HP,
            sfc: 0.235 / 3.6e6,
            idle_fuel: 0.0028,
            fuel_dens: Some(0.84),
        },
        conv: Conv { kf: 4.75, stall_tr: 2.4, coupling: 0.86, overrun: 1.1 },
        trans: Trans {
            ranges: vec![rd("R", -3.62), rd("L", 5.1), rd("H", 1.26)],
            auto: None,
            up_rpm: f64::NAN,
            down_rpm: f64::NAN,
            final_: 4.4,
            lockup: Some(Lockup { ranges: vec!["H"], sr: 0.8, on_rpm: 1500.0, off_rpm: 1250.0, cap: 3200.0 }),
            j_turbine: 2.2,
            turb_drag: 0.4,
            clutch_cap: 2.4e4,
            shift_t: 0.7,
            brake: 7.5e4,
            steer: Steer { ref_input: true, k: 0.043, pivot: true, cap: 6.5e4, free_diff: false, brake_steer: None },
        },
        hull: Hull {
            clear: 0.463,
            k: 3e6,
            c: 2.3e5,
            intake_y: 1.42,
            intake_z: 2.2,
            deck_y: 1.55,
            deck_z: 2.4,
            probes,
            cols,
        },
        water: WaterP {
            swims: false,
            cd_x: 1.0,
            cd_y: 1.2,
            cd_v: 1.1,
            front_w: 3.6,
            track_ca: 0.05,
            track_loss: 4.0,
            leak: 0.0,
            leak_ford: 0.003,
            leak_over: 0.35,
            pump: 0.012,
            pumps: true,
            max_inside: Some(30.0),
            flood_crew: Some(1.5),
            running_gear_vol: 1.0,
            ..WaterP::default()
        },
        throw_lat: Some(0.62),
        throw_speed: Some(7.0),
        throw_time: Some(0.7),
    }
}

/// m113.js troop mass.
pub const TROOP_KG: f64 = 95.0;

/// m113.js `M113A2`.
pub fn m113a2() -> TrackSpec {
    let c = 16.0 * IN;
    let mut probes = Vec::new();
    for x in [-0.8, 0.8] {
        for z in [-1.9, -0.95, 0.0, 0.95, 1.9] {
            add_probe(&mut probes, "belly", [x, c, z], [0.0, -1.0, 0.0], None);
        }
    }
    for x in [-0.9, 0.0, 0.9] {
        add_probe(&mut probes, "nose", [x, 0.66, -2.22], [0.0, -0.5, -0.87], None);
        add_probe(&mut probes, "glacis", [x, 1.3, -1.97], [0.0, 0.71, -0.71], None);
        add_probe(&mut probes, "tail", [x, 0.9, 2.5], [0.0, -0.1, 1.0], None);
        add_probe(&mut probes, "ramp", [x, 1.6, 2.36], [0.0, 0.2, 1.0], None);
    }
    for s in [-1.0, 1.0] {
        for z in [-2.0, 0.0, 2.0] {
            add_probe(&mut probes, "side", [s * 1.34, 1.2, z], [s, 0.0, 0.0], None);
            add_probe(&mut probes, "roofEdge", [s * 1.27, 1.85, z], [s * 0.6, 0.8, 0.0], None);
        }
    }
    add_probe(&mut probes, "cupola", [0.06, 2.2, -0.95], [0.0, 1.0, 0.0], None);
    add_probe(&mut probes, "roof", [0.0, 1.85, 0.8], [0.0, 1.0, 0.0], None);
    let mut cols = Vec::new();
    for z in [-1.6, 0.0, 1.6] {
        for x in [-0.445, 0.445] {
            cols.push(Col { x, z, ax: 0.445, az: 0.8, y0: c, y1: 0.95 });
            cols.push(Col {
                x: x * 1.43,
                z,
                ax: 0.635,
                az: if z < 0.0 { 0.72 } else { 0.8 },
                y0: 0.95,
                y1: if z < 0.0 { 1.68 } else { 1.85 },
            });
        }
    }
    TrackSpec {
        name: "M113A2",
        mass: 11343.0,
        cg: [0.0, 0.98, 0.0],
        i: [24e3, 28e3, 9.5e3],
        fuel_l: Some(360.0),
        aero_cda: Some(5.5),
        track: Track {
            gauge: 85.0 * IN,
            width: 15.0 * IN,
            pitch: 6.0 * IN,
            shoes: 63.0,
            thick: 0.075,
            wheel_r: 12.0 * IN,
            contact: Some(105.0 * IN),
            wheels: vec![-1.3335, -0.6668, 0.0, 0.6668, 1.3335],
            front: Circle { z: -2.18, y: 0.53, r: 0.27 },
            rear: Circle { z: 2.03, y: 0.45, r: 0.28 },
            sprocket_r: 6.0 * IN / (2.0 * jsmath::sin(PI / 10.0)),
            j_sprocket: 75.0,
            run_k: 1.5e6,
            run_c: 6e4,
            internal: 0.9,
            wall_mu: None,
        },
        susp: Susp {
            k: vec![8.4e4; 5],
            c: vec![1.4e4, 1.4e4, 0.0, 0.0, 1.4e4],
            loadf: None,
            rebound: 0.10,
            bump: 0.15,
            bump_k: 1.2e6,
            bump_c: 3e4,
        },
        engine: EngineP {
            idle: 600.0,
            gov: 2800.0,
            cutoff: 2950.0,
            stall_rpm: 330.0,
            light_rpm: 150.0,
            curve: vec![
                [0.0, 0.0],
                [400.0, 290.0],
                [800.0, 490.0],
                [1300.0, 492.0 * LBFT * 0.84],
                [1800.0, 535.0],
                [2300.0, 495.0],
                [2800.0, 180.0 * HP / (2800.0 / 9.549)],
                [2950.0, 260.0],
                [3100.0, 0.0],
            ],
            friction: [30.0, 22.0],
            j: 1.25,
            kgov: 40.0,
            tau: 0.1,
            starter: 260.0,
            starter_rpm: 280.0,
            crank_t: Some(1.2),
            fan_w: 32.0 * HP,
            sfc: 0.245 / 3.6e6,
            idle_fuel: 0.0009,
            fuel_dens: Some(0.84),
        },
        conv: Conv { kf: 7.6, stall_tr: 2.2, coupling: 0.86, overrun: 1.1 },
        trans: Trans {
            ranges: vec![
                rd("R", -3.4),
                rd("1", 4.0),
                rd("2", 1.75),
                rd("3", 1.0),
                RangeDef { name: "1-2", ratio: None, auto: Some(2) },
                RangeDef { name: "1-3", ratio: None, auto: Some(3) },
            ],
            auto: Some(vec!["1", "2", "3"]),
            up_rpm: 2350.0,
            down_rpm: 1150.0,
            final_: 3.95,
            lockup: Some(Lockup { ranges: vec!["2", "3"], sr: 0.8, on_rpm: 1500.0, off_rpm: 1250.0, cap: 1100.0 }),
            j_turbine: 0.6,
            turb_drag: 0.12,
            clutch_cap: 6000.0,
            shift_t: 0.45,
            brake: 1.6e4,
            steer: Steer { ref_input: false, k: 0.8, pivot: false, cap: 9000.0, free_diff: false, brake_steer: None },
        },
        hull: Hull {
            clear: 16.0 * IN,
            k: 1.4e6,
            c: 8e4,
            intake_y: 1.80,
            intake_z: -1.4,
            deck_y: 1.62,
            deck_z: -2.1,
            probes,
            cols,
        },
        water: WaterP {
            swims: true,
            vane: true,
            pumps: false,
            vane_vol: 0.5,
            vane_y: 1.15,
            vane_z: -2.85,
            cd_x: 0.85,
            cd_y: 1.1,
            cd_v: 1.2,
            front_w: 2.6,
            track_ca: 0.037,
            track_loss: 2.2,
            leak: 0.0015,
            leak_ford: 0.001,
            leak_over: 0.12,
            pump: 0.0125,
            max_inside: Some(14.0),
            flood_crew: Some(0.6),
            running_gear_vol: 0.7,
            intake_t: None,
        },
        throw_lat: Some(0.6),
        throw_speed: Some(8.0),
        throw_time: Some(0.6),
    }
}
