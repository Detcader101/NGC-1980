//! LVTP-7 amphibious assault vehicle on land and afloat: **a native unit with no JS source** (dyn1; findings/
//! native-dyn.md). Validated by `cargo run --release -p ngc-ground --example lvtp7`.
//!
//! On land and in the water she is the ported tracked-vehicle model (`armor::trackfm::TrackSim`, trackfm.js's: the
//! hull, roadwheels on torsion bars, the track envelope, the soil, the diesel, the converter and transmission, the
//! buoyancy columns, the water drag, the tracks paddling, the ingress), called as it is with her own `TrackSpec`
//! ([`spec`]; params.rs's `m113a2()` is its twin). What the port does not have, this module adds around it: **two
//! water jets** driven off the engine (a pump load on the engine shaft, the jets' thrust from the pump's power by
//! momentum), **steering buckets** that deflect a jet outboard, and **reverse** (both buckets closed).
//!
//! Frame (the `TrackSpec`'s, as the M113's): x right, y up from the ground, z aft, z 0 at the CG; her model frame
//! (`ngc_models_ground::lvtp7model`, z 0 at the sprocket - 2.7 m) is shifted by [`Z_SHIFT`].

use crate::armor::params::*;
use crate::armor::trackfm::{Ctl, TrackEnv, TrackSim};
use std::rc::Rc;

const IN: f64 = 0.0254;
const HP: f64 = 745.7;
/// spec z = model z + Z_SHIFT (the CG at z -0.333 in the model frame: BRL Table II)
pub const Z_SHIFT: f64 = 0.333;
/// the pump's constant against the estimate from the engine's curve (the fan's and friction's shares at 2700 rpm
/// are estimates): set so the governor holds 2700 rpm at full rack afloat (ADA111447)
const PUMP_TRIM: f64 = 0.50;
/// fresh water (the port's `RHO_W`)
const RHO_W: f64 = 1000.0;

/// Her figures (each with its source; "est." where no open document gives one).
pub mod fig {
    /// combat loaded, BRL ARBRL-TR-02083 Table II (the actual vehicle: 23,654 kg)
    pub const MASS: f64 = 23654.0;
    /// the CG (model frame: x -0.024, y 1.225, z -0.333; Table II)
    pub const CG: [f64; 3] = [-0.024, 1.225, 0.0];
    /// inertias about the CG (Table II: roll 121,069, pitch 401,793, yaw 441,336 kg m2) in the spec's order (about
    /// x right = pitch, y up = yaw, z aft = roll)
    pub const I: [f64; 3] = [401793.0, 441336.0, 121069.0];
    /// the 8V-53T: 400 hp at 2800 rpm (the brief; Detroit Diesel's rating, not in a document read here)
    pub const RATED_HP: f64 = 400.0;
    pub const GOV_RPM: f64 = 2800.0;
    /// the water jets: two, outlets at x +-1.40, y 1.32, z 3.30 (model frame), r 0.17 (fig. 8 rear: lvtp7model JET)
    pub const JET: [f64; 3] = [1.40, 1.32, 3.30];
    pub const JET_R: f64 = 0.17;
    /// ADA111447: afloat, full rack, the engine torque-limited at 2700 rpm by the jets: the pump absorbs the
    /// engine's net torque there (fixes the pump's constant)
    pub const JET_RPM: f64 = 2700.0;
    /// pump (and duct) efficiency (est.: a mixed-flow waterjet pump of the period)
    pub const PUMP_ETA: f64 = 0.70;
    /// a bucket deflects its jet up to 45 deg outboard, the deflected jet keeping 70 % of its thrust (est.); closed,
    /// it turns the jet forward at 45 % (est.)
    pub const BUCKET_MAX: f64 = 45.0;
    pub const BUCKET_EFF: f64 = 0.70;
    pub const REVERSE: f64 = 0.45;
    /// the hull's lines (model frame) from the BRL trace (lvtp7trace SIDE / TOP) and lvtp7model::lv: belly y 0.41
    /// between the tracks (half width 1.06), the sponsons at y 0.96, the full hull half width 1.663 above them, the
    /// deck edge y 2.45; bow underside (z, y, half width) and stern
    pub const BELLY_Y: f64 = 0.41;
    pub const BELLY_HW: f64 = 1.06;
    pub const SPONSON_Y: f64 = 0.96;
    pub const HULL_HW: f64 = 1.663;
    pub const DECK_Y: f64 = 2.45;
    pub const BOW: [[f64; 3]; 4] =
        [[-2.8, 0.41, 1.644], [-3.2, 0.783, 1.644], [-3.6, 1.043, 1.388], [-4.0, 1.345, 1.109]];
    pub const STERN: [f64; 3] = [3.2, 0.463, 1.663];
    /// the bow plate's top edge (model frame z -4.40, y 2.265): the "deck" the port floods over
    pub const BOW_TOP: [f64; 2] = [-4.25, 2.27];
}

/// Her `TrackSpec`: the M113A2's (params.rs) as the template, every figure of hers replaced; see `fig` and the
/// comments for the estimates.
pub fn spec() -> TrackSpec {
    let z = |zm: f64| zm + Z_SHIFT;
    let c = 16.0 * IN;
    let mut probes = Vec::new();
    let mut add = |name: &'static str, p: [f64; 3], n: [f64; 3]| {
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        probes.push(Probe { name, p, n: [n[0] / l, n[1] / l, n[2] / l], mu: None, k: None, c: None });
    };
    for x in [-0.9, 0.0, 0.9] {
        for zm in [-2.6, -1.3, 0.0, 1.3, 2.9] {
            add("belly", [x, c, z(zm)], [0.0, -1.0, 0.0]);
        }
        add("bow", [x, 0.85, z(-3.3)], [0.0, -0.55, -0.83]);
        add("bowTop", [x, 1.8, z(-4.3)], [0.0, 0.2, -1.0]);
        add("ramp", [x, 1.4, z(3.5)], [0.0, 0.0, 1.0]);
    }
    for s in [-1.0, 1.0] {
        for zm in [-3.0, -1.0, 1.0, 3.0] {
            add("side", [s * 1.66, 1.6, z(zm)], [s, 0.0, 0.0]);
            add("roofEdge", [s * 1.6, 2.45, z(zm)], [s * 0.6, 0.8, 0.0]);
        }
    }
    add("cupola", [1.054, 3.0, z(-1.43)], [0.0, 1.0, 0.0]);
    add("roof", [0.0, 2.5, z(1.5)], [0.0, 1.0, 0.0]);
    // buoyancy columns: the belly between the tracks, the full-width hull over the sponsons, the bow and the stern
    let mut cols = Vec::new();
    let mut zm = -2.4;
    while zm < 3.0 {
        for x in [-0.53, 0.53] {
            cols.push(Col { x, z: z(zm), ax: 0.53, az: 0.4, y0: fig::BELLY_Y, y1: fig::SPONSON_Y });
        }
        for x in [-0.8315, 0.8315] {
            cols.push(Col { x, z: z(zm), ax: 0.8315, az: 0.4, y0: fig::SPONSON_Y, y1: fig::DECK_Y });
        }
        zm += 0.8;
    }
    for [zb, y0, hw] in fig::BOW {
        for s in [-0.5, 0.5] {
            cols.push(Col { x: s * hw, z: z(zb), ax: hw / 2.0, az: 0.2, y0, y1: fig::DECK_Y - 0.12 });
        }
    }
    let [zs, ys, hws] = fig::STERN;
    for s in [-0.5, 0.5] {
        cols.push(Col { x: s * hws, z: z(zs), ax: hws / 2.0, az: 0.2, y0: ys, y1: fig::DECK_Y });
    }
    // the 8V-53T's torque (N m) against rpm: 400 hp at 2800 (1017 N m), the peak 1.25 x that at 1800 (est.: the
    // Detroit 53 series' shape, as params.rs's 6V-53 for the M113)
    let rated = fig::RATED_HP * HP / (fig::GOV_RPM / 9.549);
    TrackSpec {
        name: "LVTP-7",
        mass: fig::MASS,
        cg: fig::CG,
        i: fig::I,
        // 171 US gal (est.)
        fuel_l: Some(647.0),
        aero_cda: Some(9.0),
        track: Track {
            gauge: 2.0 * 1.331,
            width: 21.0 * IN,
            pitch: 6.0 * IN,
            shoes: 83.0,
            thick: 0.0708,
            wheel_r: 0.3294,
            contact: Some(3.94),
            wheels: vec![z(-1.990), z(-1.228), z(-0.466), z(0.347), z(1.160), z(1.947)],
            front: Circle { z: z(-2.700), y: 0.6731, r: 0.2397 },
            rear: Circle { z: z(2.836), y: 0.5842, r: 0.2540 },
            sprocket_r: 6.0 * IN / (2.0 * (std::f64::consts::PI / 10.0).sin()),
            j_sprocket: 150.0,
            run_k: 3.0e6,
            run_c: 1.2e5,
            internal: 0.9,
            wall_mu: None,
        },
        susp: Susp {
            // 19.3 kN a wheel static on 0.13 m of travel, as the M113's
            k: vec![1.48e5; 6],
            c: vec![2.6e4, 2.6e4, 0.0, 0.0, 0.0, 2.6e4],
            loadf: None,
            rebound: 0.10,
            bump: 0.18,
            bump_k: 2.4e6,
            bump_c: 6e4,
        },
        engine: EngineP {
            idle: 650.0,
            gov: fig::GOV_RPM,
            cutoff: 2950.0,
            stall_rpm: 330.0,
            light_rpm: 150.0,
            curve: vec![
                [0.0, 0.0],
                [400.0, 0.5 * rated],
                [800.0, 0.9 * rated],
                [1300.0, 1.16 * rated],
                [1800.0, 1.25 * rated],
                [2300.0, 1.16 * rated],
                [2800.0, rated],
                [2950.0, 0.7 * rated],
                [3100.0, 0.0],
            ],
            friction: [55.0, 40.0],
            j: 2.5,
            kgov: 40.0,
            tau: 0.1,
            starter: 450.0,
            starter_rpm: 280.0,
            crank_t: Some(1.2),
            fan_w: 45.0 * HP,
            sfc: 0.245 / 3.6e6,
            idle_fuel: 0.0015,
            fuel_dens: Some(0.84),
        },
        // matched to the engine as the M113A2's converter is to its 6V-53 (stall at the same fraction of the peak; est.)
        conv: Conv { kf: 5.0, stall_tr: 2.2, coupling: 0.86, overrun: 1.1 },
        trans: Trans {
            // FMC HS-400-3A1: four forward, two reverse, hydrostatic steering (ratios est.; the top range and final
            // drive put 2800 rpm at 40 mph, the published road speed)
            ranges: vec![
                RangeDef { name: "R", ratio: Some(-4.0), auto: None },
                RangeDef { name: "1", ratio: Some(4.5), auto: None },
                RangeDef { name: "2", ratio: Some(2.4), auto: None },
                RangeDef { name: "3", ratio: Some(1.45), auto: None },
                RangeDef { name: "4", ratio: Some(1.0), auto: None },
                RangeDef { name: "1-4", ratio: None, auto: Some(4) },
            ],
            auto: Some(vec!["1", "2", "3", "4"]),
            up_rpm: 2500.0,
            down_rpm: 1300.0,
            final_: (fig::GOV_RPM / 9.549) * (6.0 * IN / (2.0 * (std::f64::consts::PI / 10.0).sin()))
                / (40.0 * 0.44704),
            lockup: Some(Lockup { ranges: vec!["2", "3", "4"], sr: 0.8, on_rpm: 1500.0, off_rpm: 1250.0, cap: 2400.0 }),
            j_turbine: 1.0,
            turb_drag: 0.2,
            clutch_cap: 12000.0,
            shift_t: 0.45,
            brake: 3.4e4,
            steer: Steer { ref_input: false, k: 0.8, pivot: true, cap: 18000.0, free_diff: false, brake_steer: None },
        },
        hull: Hull {
            clear: c,
            k: 2.8e6,
            c: 1.6e5,
            // the engine's air intake: the grille on the right front of the deck (est.)
            intake_y: 2.50,
            intake_z: z(-2.0),
            deck_y: fig::BOW_TOP[1],
            deck_z: z(fig::BOW_TOP[0]),
            probes,
            cols,
        },
        water: WaterP {
            swims: true,
            vane: false,
            pumps: true,
            vane_vol: 0.0,
            vane_y: 0.0,
            vane_z: 0.0,
            // fitted: 7.0 mph at the jets' full power (ADA111447)
            cd_x: 0.55,
            cd_y: 1.1,
            cd_v: 1.2,
            front_w: 2.0 * fig::HULL_HW,
            track_ca: 0.037,
            track_loss: 2.2,
            leak: 0.0015,
            leak_ford: 0.001,
            leak_over: 0.12,
            pump: 0.02,
            max_inside: Some(30.0),
            flood_crew: Some(1.0),
            running_gear_vol: 1.2,
            intake_t: None,
        },
        throw_lat: Some(0.6),
        throw_speed: Some(8.0),
        throw_time: Some(0.6),
    }
}

/// The water drive's controls.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct WaterCtl {
    /// the jets' power take-off engaged
    pub jets: bool,
    /// the steering buckets: -1 full left .. +1 full right (one jet deflected outboard at a time)
    pub steer: f64,
    /// both buckets closed: the jets thrust astern
    pub reverse: bool,
}

/// The LVTP-7: the ported track model with her spec, and the jets.
pub struct Lvtp7 {
    pub sim: TrackSim,
    pub water_ctl: WaterCtl,
    /// each jet's thrust (N, along its own deflected axis)
    pub jet_thrust: [f64; 2],
    /// the pump torque on the engine (N m, both jets)
    pub pump_torque: f64,
    /// the bow's freeboard (m): the bow plate's top over the water there (afloat; None on land)
    pub freeboard_bow: Option<f64>,
    pub freeboard_stern: Option<f64>,
    k_pump: f64,
}

impl Lvtp7 {
    pub fn new() -> Lvtp7 {
        let p = Rc::new(spec());
        // the pump's constant: at 2700 rpm full rack it takes the engine's net torque (curve - fan - friction)
        let w = fig::JET_RPM / 9.549;
        let e = &p.engine;
        let curve = crate::armor::trackfm::interp(&e.curve, fig::JET_RPM);
        let fan = e.fan_w / (e.gov / 9.549) * (fig::JET_RPM / e.gov).powi(2);
        let fric = e.friction[0] + e.friction[1] * w / 100.0;
        let k_pump = (curve - fan - fric).max(100.0) / (w * w) * PUMP_TRIM;
        Lvtp7 {
            sim: TrackSim::new(p, None),
            water_ctl: WaterCtl::default(),
            jet_thrust: [0.0; 2],
            pump_torque: 0.0,
            freeboard_bow: None,
            freeboard_stern: None,
            k_pump,
        }
    }

    /// One frame: the drive controls (throttle, brake, steer, range: the port's), the water drive's, the world.
    /// Substeps of 1/240 s so the pump's load on the engine is felt within the frame.
    pub fn step(&mut self, dt: f64, ctl: &Ctl, wctl: WaterCtl, env: &mut dyn TrackEnv) {
        self.sim.ctl = ctl.clone();
        self.water_ctl = wctl;
        let n = (dt * 240.0).ceil().max(1.0) as usize;
        let h = dt / n as f64;
        for _ in 0..n {
            self.jets(h, env);
            self.sim.step(h, env);
        }
        self.freeboards(env);
    }

    /// The jets: the pump's load on the engine and the thrust, applied as impulses at the outlets.
    fn jets(&mut self, h: f64, env: &mut dyn TrackEnv) {
        let w = self.sim.eng.w.max(0.0);
        let on = self.water_ctl.jets && self.sim.eng.running;
        self.pump_torque = if on { self.k_pump * w * w } else { 0.0 };
        let j_eng = self.sim.p.engine.j;
        self.sim.eng.w = (self.sim.eng.w - self.pump_torque * h / j_eng).max(0.0);
        self.jet_thrust = [0.0; 2];
        if !on || !env.has_water() {
            return;
        }
        let r = self.sim.r;
        let fwd = [-r[2], -r[5], -r[8]];
        let right = [r[0], r[3], r[6]];
        let v = self.sim.vel[0] * fwd[0] + self.sim.vel[1] * fwd[1] + self.sim.vel[2] * fwd[2];
        let a_j = std::f64::consts::PI * fig::JET_R * fig::JET_R;
        let p_w = fig::PUMP_ETA * self.pump_torque * w / 2.0;
        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            let pl = [side * fig::JET[0], fig::JET[1], fig::JET[2] + Z_SHIFT];
            let pw = self.sim.to_world(&pl);
            // the inlet (under the hull, ahead of the stern: est.) must be in the water, fading over 0.3 m
            let pi = self.sim.to_world(&[side * 0.9, fig::BELLY_Y, 2.4 + Z_SHIFT]);
            let wl = env.water(pi[0], pi[2]).unwrap_or(f64::NEG_INFINITY);
            let wet = ((wl - pi[1]) / 0.3).clamp(0.0, 1.0);
            if wet <= 0.0 {
                continue;
            }
            let vin = v.max(0.0);
            // 0.5 rho A vj (vj^2 - vin^2) = P: Newton on vj
            let mut vj = (2.0 * p_w / (RHO_W * a_j)).cbrt().max(vin + 0.1);
            for _ in 0..8 {
                let f = 0.5 * RHO_W * a_j * vj * (vj * vj - vin * vin) - p_w;
                let df = 0.5 * RHO_W * a_j * (3.0 * vj * vj - vin * vin);
                vj = (vj - f / df.max(1e-6)).max(vin);
            }
            let t = RHO_W * a_j * vj * (vj - vin) * wet;
            self.jet_thrust[i] = t;
            // the buckets: steering right deflects the right jet outboard (its push to the left, at the stern)
            let s = self.water_ctl.steer.clamp(-1.0, 1.0);
            let defl = if s * side > 0.0 { s.abs() * fig::BUCKET_MAX.to_radians() } else { 0.0 };
            let (along, across) = if self.water_ctl.reverse {
                (-fig::REVERSE, 0.0)
            } else {
                let k = 1.0 - (1.0 - fig::BUCKET_EFF) * defl / fig::BUCKET_MAX.to_radians();
                (defl.cos() * k, -side * defl.sin() * k)
            };
            let f = [
                (fwd[0] * along + right[0] * across) * t,
                (fwd[1] * along + right[1] * across) * t,
                (fwd[2] * along + right[2] * across) * t,
            ];
            self.sim.impulse(&pw, &[f[0] * h, f[1] * h, f[2] * h]);
        }
    }

    fn freeboards(&mut self, env: &mut dyn TrackEnv) {
        let fb = |s: &TrackSim, env: &mut dyn TrackEnv, zm: f64, y: f64| {
            let p = s.to_world(&[0.0, y, zm + Z_SHIFT]);
            env.water(p[0], p[2]).map(|wl| p[1] - wl)
        };
        if self.sim.water.afloat {
            // the bow wave: the water heaped against the bluff bow plate to its stagnation head v^2 / 2g (the
            // port's water is flat; native, no coefficient fitted)
            let v = self.sim.out.fwd.max(0.0);
            let wave = v * v / (2.0 * 9.81);
            self.freeboard_bow = fb(&self.sim, env, fig::BOW_TOP[0], fig::BOW_TOP[1]).map(|f| f - wave);
            // over the bow plate: the water pours in (the port's own over-the-deck rate, with the bilge pumps)
            let over = -self.freeboard_bow.unwrap_or(0.0);
            self.sim.water.extra_leak =
                if over > 0.0 { self.sim.p.water.leak_over * 0.25 * (over / 0.3).min(1.0) } else { 0.0 };
            self.freeboard_stern = fb(&self.sim, env, 3.5, fig::DECK_Y - 0.15);
        } else {
            self.freeboard_bow = None;
            self.freeboard_stern = None;
            self.sim.water.extra_leak = 0.0;
        }
    }
    /// Speed over the ground along the hull (m/s, + forward).
    pub fn fwd_speed(&self) -> f64 {
        self.sim.out.fwd
    }
    /// Engine speed (rpm).
    pub fn rpm(&self) -> f64 {
        self.sim.eng.w * 9.549
    }
}
impl Default for Lvtp7 {
    fn default() -> Self {
        Self::new()
    }
}
