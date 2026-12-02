//! units/groundwar/mbttrack.js: the seized MBTs on the TANK agent's tracked-vehicle sim (ngc-ground's trackfm): the
//! two parameter sets (the M60A3's spec cloned and re-dimensioned: hull probes and buoyancy columns scaled, the torsion
//! bars' preload levelled over each hull's CG), the drive factory mbt.js takes (`createTrackDrive`: a driver on
//! trackfm's controls, with a level of detail that falls back to mbt.js's placeholder drive and comes back where it
//! left off), and the road routes (Dijkstra over a road graph's junctions, pure pursuit along the result).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ngc_core::jsmath::{hypot2, hypot3, max, min, round, sin};
use ngc_core::jsutil::{js_num_str, to_fixed_num};
use ngc_ground::armor::params::{Col, Lockup, Probe, RangeDef, Steer, TrackSpec, m60a3};
use ngc_ground::armor::trackfm::{ResetOpts, TEvent, TrackEnv, TrackSim};

use crate::runaway::Ground;
use crate::runaway::mbt::{Drive, DriveCmd, MbtParams, PlaceholderDrive};

const PI: f64 = std::f64::consts::PI;
const IN: f64 = 0.0254;
const HP: f64 = 745.7;
const LBFT: f64 = 1.35582;

/// `hullShape(P, L, W, Hd, Ht, gunFwd, gunY)`: hull probes and buoyancy columns (the M60A3's layout scaled).
#[allow(clippy::too_many_arguments)]
fn hull_shape(p: &mut TrackSpec, l: f64, w: f64, hd: f64, ht: f64, gun_fwd: f64, gun_y: f64) {
    let c = p.hull.clear;
    let (hl, hw) = (l / 2.0, w / 2.0);
    let mut pr: Vec<Probe> = Vec::new();
    let mut cc: Vec<Col> = Vec::new();
    let mut add = |name: &'static str, pp: [f64; 3], n: [f64; 3], mu: Option<f64>| {
        let ll = hypot3(n[0], n[1], n[2]);
        pr.push(Probe { name, p: pp, n: [n[0] / ll, n[1] / ll, n[2] / ll], mu, k: None, c: None });
    };
    for x in [-hw * 0.52, hw * 0.52] {
        for z in [-hl * 0.78, -hl * 0.39, 0.0, hl * 0.39, hl * 0.78] {
            add("belly", [x, c, z], [0.0, -1.0, 0.0], None);
        }
    }
    for x in [-hw * 0.55, 0.0, hw * 0.55] {
        add("nose", [x, c + 0.15, -hl * 0.92], [0.0, -0.6, -0.8], None);
        add("noseTip", [x, c + 0.55, -hl], [0.0, -0.2, -1.0], None);
        add("glacis", [x, hd - 0.1, -hl * 0.86], [0.0, 0.42, -0.9], None);
    }
    for x in [-hw * 0.55, 0.0, hw * 0.55] {
        add("tailLow", [x, c + 0.2, hl * 0.95], [0.0, -0.55, 0.83], None);
        add("tail", [x, hd - 0.2, hl], [0.0, 0.0, 1.0], None);
    }
    for s in [-1.0, 1.0] {
        for z in [-hl * 0.85, -hl * 0.3, hl * 0.3, hl * 0.85] {
            add("fender", [s * hw, hd - 0.25, z], [s, 0.1, 0.0], None);
            add("roofEdge", [s * (hw - 0.1), hd, z], [s * 0.6, 0.8, 0.0], None);
        }
    }
    for s in [-1.0, 1.0] {
        for z in [-0.9, 0.9] {
            add("turret", [s * hw * 0.62, ht - 0.15, z], [s * 0.5, 0.85, 0.0], None);
        }
    }
    add("turretTop", [0.0, ht, 0.0], [0.0, 1.0, 0.0], None);
    add("muzzle", [0.0, gun_y, -gun_fwd], [0.0, 0.0, -1.0], Some(0.4));
    let last = pr.last_mut().unwrap();
    last.k = Some(2.5e5);
    last.c = Some(1.2e5);
    for z in [-hl * 0.63, 0.0, hl * 0.63] {
        for x in [-hw * 0.3, hw * 0.3] {
            cc.push(Col { x, z, ax: hw * 0.3, az: hl * 0.32, y0: c, y1: hd * 0.6 });
            cc.push(Col { x: x * 1.36, z, ax: hw * 0.41, az: hl * 0.32, y0: hd * 0.6, y1: hd });
        }
    }
    p.hull.probes = pr;
    p.hull.cols = cc;
}

/// `levelPreload(P)`: the torsion bars' preload per station (linear in z, mean 1, no moment about the CG).
fn level_preload(p: &mut TrackSpec) {
    let z = &p.track.wheels;
    let n = z.len() as f64;
    let zm = z.iter().fold(0.0, |s, v| s + v) / n;
    let s2 = z.iter().fold(0.0, |s, v| s + (v - zm) * (v - zm));
    let a = n * (p.cg[2] - zm) / s2;
    p.susp.loadf = Some(z.iter().map(|v| to_fixed_num(1.0 + a * (v - zm), 4)).collect());
}

fn rd(name: &'static str, ratio: f64) -> RangeDef {
    RangeDef { name, ratio: Some(ratio), auto: None }
}

/// `TRACK_PARAMS.m1a2` / `.t90m` (None: no trackfm set, the placeholder drive).
pub fn track_params(id: &str) -> Option<TrackSpec> {
    let mut p = m60a3();
    match id {
        "m1a2" => {
            p.name = "M1A2 SEPv3";
            p.mass = 66800.0;
            p.cg = [0.0, 1.05, 0.15];
            p.i = [330e3, 360e3, 105e3];
            p.fuel_l = Some(1907.0);
            p.aero_cda = Some(8.5);
            let t = &mut p.track;
            t.gauge = 3.0;
            t.width = 0.635;
            t.pitch = 0.192;
            t.shoes = 78.0;
            t.thick = 0.09;
            t.wheel_r = 25.5 * IN / 2.0;
            t.wheels = vec![-2.13, -1.42, -0.71, 0.0, 0.71, 1.42, 2.13];
            t.front = ngc_ground::armor::params::Circle { z: -3.25, y: 0.62, r: 0.33 };
            t.rear = ngc_ground::armor::params::Circle { z: 3.3, y: 0.7, r: 0.35 };
            t.j_sprocket = 420.0;
            t.sprocket_r = 0.192 / (2.0 * sin(PI / 11.0));
            p.susp.k = vec![2.0e5; 7]; // (`K: 2.0e5`: one rate for every station; trackfm.rs reads K per station)
            p.susp.c = vec![3.8e4, 3.8e4, 0.0, 0.0, 0.0, 0.0, 3.8e4];
            p.susp.rebound = 0.15;
            p.susp.bump = 0.23;
            level_preload(&mut p);
            let e = &mut p.engine;
            e.idle = 1000.0;
            e.gov = 3000.0;
            e.cutoff = 3150.0;
            e.stall_rpm = 250.0;
            e.light_rpm = 120.0;
            e.curve = vec![
                [0.0, 4200.0],
                [500.0, 4800.0],
                [1000.0, 3950.0 * LBFT],
                [2000.0, 4500.0],
                [3000.0, 1500.0 * HP / (3000.0 / 9.549)],
                [3150.0, 2200.0],
                [3300.0, 0.0],
            ];
            e.friction = [60.0, 40.0];
            e.j = 2.2;
            e.kgov = 140.0;
            e.tau = 1.8;
            e.starter = 600.0;
            e.starter_rpm = 300.0;
            e.fan_w = 40.0 * HP;
            e.sfc = 0.36 / 3.6e6;
            e.idle_fuel = 0.012;
            e.fuel_dens = Some(0.81);
            p.conv = ngc_ground::armor::params::Conv { kf: 5.2, stall_tr: 1.7, coupling: 0.86, overrun: 1.1 };
            let tr = &mut p.trans;
            // (a JS object's integer-like keys come first, ascending; then the others in insertion order)
            tr.ranges = vec![
                rd("1", 4.9),
                rd("2", 2.75),
                rd("3", 1.75),
                rd("4", 1.2),
                rd("R", -2.95),
                RangeDef { name: "D", ratio: None, auto: Some(4) },
            ];
            tr.auto = Some(vec!["1", "2", "3", "4"]);
            tr.up_rpm = 2700.0;
            tr.down_rpm = 1500.0;
            tr.final_ = 4.4;
            tr.lockup =
                Some(Lockup { ranges: vec!["2", "3", "4"], sr: 0.8, on_rpm: 1700.0, off_rpm: 1400.0, cap: 6000.0 });
            tr.j_turbine = 2.6;
            tr.turb_drag = 0.45;
            tr.clutch_cap = 3.6e4;
            tr.shift_t = 0.6;
            tr.brake = 1.1e5;
            tr.steer = Steer { ref_input: true, k: 0.05, pivot: true, cap: 9e4, free_diff: false, brake_steer: None };
            let h = &mut p.hull;
            h.clear = 0.48;
            h.k = 3.6e6;
            h.c = 2.8e5;
            h.intake_y = 1.5;
            h.intake_z = 3.2;
            h.deck_y = 1.6;
            h.deck_z = 3.3;
            hull_shape(&mut p, 7.93, 3.66, 1.62, 2.44, 5.7, 2.05);
            p.water.swims = false;
        }
        "t90m" => {
            p.name = "T-90M";
            p.mass = 48000.0;
            p.cg = [0.0, 0.95, 0.1];
            p.i = [210e3, 230e3, 80e3];
            p.fuel_l = Some(1600.0);
            p.aero_cda = Some(7.8);
            let t = &mut p.track;
            t.gauge = 2.79;
            t.width = 0.58;
            t.pitch = 0.137;
            t.shoes = 96.0;
            t.thick = 0.08;
            t.wheel_r = 0.375;
            t.wheels = vec![-2.05, -1.23, -0.41, 0.41, 1.23, 2.05];
            t.front = ngc_ground::armor::params::Circle { z: -2.95, y: 0.58, r: 0.3 };
            t.rear = ngc_ground::armor::params::Circle { z: 3.0, y: 0.62, r: 0.33 };
            t.j_sprocket = 300.0;
            t.sprocket_r = 0.137 / (2.0 * sin(PI / 13.0));
            p.susp.k = vec![1.9e5; 6];
            p.susp.c = vec![3e4, 3e4, 0.0, 0.0, 0.0, 3e4];
            p.susp.rebound = 0.12;
            p.susp.bump = 0.18;
            level_preload(&mut p);
            let e = &mut p.engine;
            e.idle = 800.0;
            e.gov = 2000.0;
            e.cutoff = 2150.0;
            e.stall_rpm = 380.0;
            e.light_rpm = 160.0;
            e.curve = vec![
                [0.0, 0.0],
                [500.0, 2600.0],
                [900.0, 4200.0],
                [1400.0, 4700.0],
                [2000.0, 1130.0 * HP / (2000.0 / 9.549)],
                [2150.0, 2600.0],
                [2300.0, 0.0],
            ];
            e.friction = [100.0, 80.0];
            e.j = 3.2;
            e.kgov = 120.0;
            e.tau = 0.15;
            e.starter = 700.0;
            e.starter_rpm = 280.0;
            e.fan_w = 60.0 * HP;
            e.sfc = 0.235 / 3.6e6;
            e.idle_fuel = 0.003;
            e.fuel_dens = Some(0.84);
            p.conv = ngc_ground::armor::params::Conv { kf: 3.3, stall_tr: 1.25, coupling: 0.9, overrun: 1.05 };
            let tr = &mut p.trans;
            tr.ranges = vec![
                rd("1", 8.0),
                rd("2", 5.0),
                rd("3", 3.4),
                rd("4", 2.45),
                rd("5", 1.75),
                rd("6", 1.25),
                rd("7", 0.72),
                rd("R", -2.9),
                RangeDef { name: "D", ratio: None, auto: Some(7) },
            ];
            tr.auto = Some(vec!["1", "2", "3", "4", "5", "6", "7"]);
            tr.up_rpm = 1850.0;
            tr.down_rpm = 1100.0;
            tr.final_ = 4.6;
            tr.lockup = Some(Lockup {
                ranges: vec!["2", "3", "4", "5", "6", "7"],
                sr: 0.82,
                on_rpm: 1100.0,
                off_rpm: 900.0,
                cap: 7000.0,
            });
            tr.j_turbine = 1.6;
            tr.turb_drag = 0.35;
            tr.clutch_cap = 3e4;
            tr.shift_t = 0.9;
            tr.brake = 8e4;
            tr.steer = Steer { ref_input: true, k: 0.045, pivot: true, cap: 7e4, free_diff: false, brake_steer: None };
            let h = &mut p.hull;
            h.clear = 0.49;
            h.k = 3.2e6;
            h.c = 2.4e5;
            h.intake_y = 1.3;
            h.intake_z = 2.6;
            h.deck_y = 1.42;
            h.deck_z = 2.9;
            hull_shape(&mut p, 6.86, 3.78, 1.42, 2.23, 5.95, 1.82);
            p.water.swims = false;
        }
        _ => return None,
    }
    Some(p)
}

/// The armour world as the placeholder drive reads it (its height).
struct AsGround<'a>(RefCell<&'a mut dyn TrackEnv>);
impl Ground for AsGround<'_> {
    fn height(&self, x: f64, z: f64) -> f64 {
        self.0.borrow_mut().height(x, z)
    }
}

/// `createTrackDrive(Pm)`: trackfm's hull under mbt.js, with the placeholder (`lite`) for the level of detail.
pub struct TrackDrive {
    pub p: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub speed: f64,
    pub yaw_rate: f64,
    pub wheel_spin: [f64; 2],
    pub engine: f64,
    pub full: bool,
    pub sim: TrackSim,
    pub lite: PlaceholderDrive,
    pub events: Vec<TEvent>,
    pub rpm: f64,
    pub gear: &'static str,
    gov: f64,
}

impl TrackDrive {
    /// `createTrackDrive(Pm, { substep })`: None when the tank has no trackfm set (the JS then returns the
    /// placeholder drive itself).
    pub fn new(pm: &MbtParams, substep: Option<f64>) -> Option<TrackDrive> {
        let p = track_params(pm.id)?;
        let gov = p.engine.gov;
        let sim = TrackSim::new(Rc::new(p), Some(substep.unwrap_or(1.0 / 120.0)));
        Some(TrackDrive {
            p: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            speed: 0.0,
            yaw_rate: 0.0,
            wheel_spin: [0.0; 2],
            engine: 0.3,
            full: true,
            sim,
            lite: PlaceholderDrive::new(pm),
            events: Vec::new(),
            rpm: 0.0,
            gear: "N",
            gov,
        })
    }
    /// `sync()`: the adapter's outputs from whichever drive is live; the yaw before.
    fn sync(&mut self) -> f64 {
        if self.full {
            self.p = self.sim.origin();
            let (heading, pitch, roll) = self.sim.attitude();
            let y0 = self.yaw;
            self.yaw = heading;
            self.pitch = pitch;
            self.roll = -roll;
            self.speed = self.sim.out.fwd;
            self.wheel_spin = self.sim.track_pos;
            self.rpm = self.sim.eng.w * 9.549 / self.gov;
            self.engine = min(1.0, self.sim.eng.load);
            self.gear = self.sim.range;
            return y0;
        }
        let l = &self.lite;
        self.p = l.p;
        self.yaw = l.yaw;
        self.pitch = l.pitch;
        self.roll = l.roll;
        self.speed = l.speed;
        self.yaw_rate = l.yaw_rate;
        self.wheel_spin = l.wheel_spin;
        self.rpm = 0.4 + 0.6 * l.engine;
        self.engine = l.engine;
        self.yaw
    }
    /// `D.setDetail(full, env)`: hand over between trackfm and the placeholder without a jump.
    pub fn set_detail(&mut self, full: bool, env: &mut dyn TrackEnv) {
        if full == self.full {
            return;
        }
        if full {
            let l = self.lite.clone();
            let o = ResetOpts {
                range: Some(if l.speed < 0.0 { "R" } else { "D" }),
                park: Some(false),
                running: Some(true),
                speed: Some(l.speed),
                ..Default::default()
            };
            self.sim.reset(l.p[0], l.p[2], l.yaw, Some(env), &o);
            self.sim.out.fwd = l.speed;
            self.sim.out.speed = l.speed.abs();
            self.sim.track_pos = l.wheel_spin;
        } else {
            let (p, yaw, speed, ws) = (self.p, self.yaw, self.speed, self.wheel_spin);
            let mut g = AsGround(RefCell::new(env));
            Drive::<AsGround>::place(&mut self.lite, p[0], p[2], yaw, &mut g);
            self.lite.speed = speed;
            self.lite.wheel_spin = ws;
        }
        self.full = full;
        self.sync();
    }
    /// `slopeUnder(env)`: the grade along the heading (3 m ahead and astern of the origin).
    fn slope_under(&self, env: &mut dyn TrackEnv) -> f64 {
        let (fx, fz) = (-sin(self.yaw), -ngc_core::jsmath::cos(self.yaw));
        (env.height(self.p[0] + fx * 3.0, self.p[2] + fz * 3.0)
            - env.height(self.p[0] - fx * 3.0, self.p[2] - fz * 3.0))
            / 6.0
    }
}

impl<'a> Drive<dyn TrackEnv + 'a> for TrackDrive {
    fn place(&mut self, x: f64, z: f64, yaw: f64, env: &mut (dyn TrackEnv + 'a)) {
        let o = ResetOpts { range: Some("N"), park: Some(true), running: Some(true), ..Default::default() };
        self.sim.reset(x, z, yaw, Some(&mut *env), &o);
        let mut g = AsGround(RefCell::new(env));
        Drive::<AsGround>::place(&mut self.lite, x, z, yaw, &mut g);
        self.sync();
    }
    fn step(&mut self, dt: f64, c: DriveCmd, env: &mut (dyn TrackEnv + 'a)) {
        self.events.clear();
        if !self.full {
            let mut g = AsGround(RefCell::new(env));
            Drive::<AsGround>::step(&mut self.lite, dt, c, &mut g);
            self.sync();
            return;
        }
        let thr = c.throttle;
        let v = self.sim.out.fwd;
        let steer = c.steer;
        let slope = if thr.abs() <= 0.02 && steer.abs() > 0.1 && v.abs() < 0.8 { self.slope_under(env) } else { 0.0 };
        let running = self.sim.eng.running;
        let ctl = &mut self.sim.ctl;
        ctl.park = false;
        ctl.fuel_on = true;
        ctl.starter = !running;
        if thr > 0.02 {
            if v < -0.6 {
                ctl.brake = 1.0;
                ctl.throttle = 0.0;
            } else {
                ctl.range = "D";
                ctl.throttle = min(1.0, thr);
                ctl.brake = c.brake;
            }
        } else if thr < -0.02 {
            if v > 0.6 {
                ctl.brake = 1.0;
                ctl.throttle = 0.0;
            } else {
                ctl.range = "R";
                ctl.throttle = min(1.0, -thr);
                ctl.brake = c.brake;
            }
        } else if steer.abs() > 0.1 && v.abs() < 0.8 {
            ctl.range = "N";
            ctl.throttle = 0.35 + 0.45 * steer.abs();
            ctl.brake = if slope.abs() > 0.03 { 0.5 } else { 0.0 };
        } else {
            ctl.throttle = 0.0;
            ctl.brake = max(c.brake, if v.abs() < 0.3 { 1.0 } else { 0.35 });
        }
        ctl.steer = steer;
        let ev = self.sim.step(dt, env).to_vec();
        self.events.extend(ev);
        let y0 = self.sync();
        let mut dy = self.yaw - y0;
        if dy > PI {
            dy -= 2.0 * PI;
        }
        if dy < -PI {
            dy += 2.0 * PI;
        }
        self.yaw_rate = if dt > 0.0 { dy / dt } else { 0.0 };
    }
    fn p(&self) -> [f64; 3] {
        self.p
    }
    fn yaw(&self) -> f64 {
        self.yaw
    }
    fn pitch(&self) -> f64 {
        self.pitch
    }
    fn roll(&self) -> f64 {
        self.roll
    }
    fn speed(&self) -> f64 {
        self.speed
    }
    fn yaw_rate(&self) -> f64 {
        self.yaw_rate
    }
    fn wheel_spin(&self) -> [f64; 2] {
        self.wheel_spin
    }
}

// ------------------------------------------------------------------------------------------------- road routes
/// A road of the world's road graph (`roadGraph`): polyline, arc lengths, junctions (`{ s, road, end }`).
#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    pub id: f64,
    pub xs: Vec<f64>,
    pub zs: Vec<f64>,
    pub s: Vec<f64>,
    pub len: f64,
    pub junctions: Vec<(f64, f64, bool)>,
}
/// A node joining road ends: (road id, at its end).
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub roads: Vec<(f64, bool)>,
}
/// `roadRoute`'s options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RouteOpts {
    pub max_off: f64,
    pub step: f64,
    pub only_if_shorter: bool,
    pub detour: f64,
}
impl Default for RouteOpts {
    fn default() -> Self {
        RouteOpts { max_off: 70.0, step: 8.0, only_if_shorter: false, detour: 1.6 }
    }
}

struct Near {
    r: usize,
    s: f64,
    d: f64,
    x: f64,
    z: f64,
}
struct Vert {
    r: usize,
    s: f64,
    e: Vec<(usize, f64)>,
}

/// `roadRoute(graph, x0, z0, x1, z1, o)`: [[x, z], ...] or None.
#[allow(clippy::too_many_arguments)]
pub fn road_route(
    roads: &[Road],
    nodes: &[Node],
    x0: f64,
    z0: f64,
    x1: f64,
    z1: f64,
    o: RouteOpts,
) -> Option<Vec<[f64; 2]>> {
    if roads.is_empty() {
        return None;
    }
    let nearest = |x: f64, z: f64| -> Option<Near> {
        let mut best: Option<Near> = None;
        for (ri, r) in roads.iter().enumerate() {
            for i in 0..r.xs.len().saturating_sub(1) {
                let (ax, az, bx, bz) = (r.xs[i], r.zs[i], r.xs[i + 1], r.zs[i + 1]);
                let (dx, dz) = (bx - ax, bz - az);
                let l2 = dx * dx + dz * dz;
                let l2 = if l2 != 0.0 && !l2.is_nan() { l2 } else { 1.0 };
                let k = max(0.0, min(1.0, ((x - ax) * dx + (z - az) * dz) / l2));
                let (px, pz) = (ax + dx * k, az + dz * k);
                let d = hypot2(x - px, z - pz);
                if best.as_ref().is_none_or(|b| d < b.d) {
                    best = Some(Near { r: ri, s: r.s[i] + (r.s[i + 1] - r.s[i]) * k, d, x: px, z: pz });
                }
            }
        }
        best
    };
    let a = nearest(x0, z0)?;
    let b = nearest(x1, z1)?;
    if a.d > o.max_off || b.d > o.max_off {
        return None;
    }
    let mut verts: Vec<Vert> = Vec::new();
    let mut vmap: HashMap<String, usize> = HashMap::new();
    let mut vert = |verts: &mut Vec<Vert>, ri: usize, s: f64| -> usize {
        let k = format!("{}:{}", js_num_str(roads[ri].id), js_num_str(round(s)));
        *vmap.entry(k).or_insert_with(|| {
            verts.push(Vert { r: ri, s, e: Vec::new() });
            verts.len() - 1
        })
    };
    let by_id = |id: f64| roads.iter().position(|r| r.id == id);
    for (ri, r) in roads.iter().enumerate() {
        let mut pts = vec![0.0, r.len];
        pts.extend(r.junctions.iter().map(|j| j.0));
        if ri == a.r {
            pts.push(a.s);
        }
        if ri == b.r {
            pts.push(b.s);
        }
        let mut sorted: Vec<f64> = Vec::new();
        for s in pts.iter().map(|&s| round(s)) {
            if !sorted.contains(&s) {
                sorted.push(s);
            }
        }
        sorted.sort_by(|x, y| x.partial_cmp(y).unwrap());
        for i in 0..sorted.len().saturating_sub(1) {
            let u = vert(&mut verts, ri, sorted[i]);
            let w = vert(&mut verts, ri, sorted[i + 1]);
            let c = sorted[i + 1] - sorted[i];
            verts[u].e.push((w, c));
            verts[w].e.push((u, c));
        }
        for j in &r.junctions {
            let Some(oi) = by_id(j.1) else { continue };
            let u = vert(&mut verts, ri, j.0);
            let w = vert(&mut verts, oi, if j.2 { roads[oi].len } else { 0.0 });
            verts[u].e.push((w, 0.0));
            verts[w].e.push((u, 0.0));
        }
    }
    for n in nodes {
        for i in 0..n.roads.len() {
            for j in i + 1..n.roads.len() {
                let (Some(ra), Some(rb)) = (by_id(n.roads[i].0), by_id(n.roads[j].0)) else { continue };
                let u = vert(&mut verts, ra, if n.roads[i].1 { roads[ra].len } else { 0.0 });
                let w = vert(&mut verts, rb, if n.roads[j].1 { roads[rb].len } else { 0.0 });
                verts[u].e.push((w, 0.0));
                verts[w].e.push((u, 0.0));
            }
        }
    }
    let src = vert(&mut verts, a.r, a.s);
    let dst = vert(&mut verts, b.r, b.s);
    let mut dist: HashMap<usize, f64> = HashMap::from([(src, 0.0)]);
    let mut prev: HashMap<usize, usize> = HashMap::new();
    let mut open = vec![src];
    while !open.is_empty() {
        let mut bi = 0;
        for i in 1..open.len() {
            if dist[&open[i]] < dist[&open[bi]] {
                bi = i;
            }
        }
        let u = open.remove(bi);
        if u == dst {
            break;
        }
        for (w, c) in verts[u].e.clone() {
            let nd = dist[&u] + c;
            if nd < dist.get(&w).copied().unwrap_or(f64::INFINITY) {
                dist.insert(w, nd);
                prev.insert(w, u);
                if !open.contains(&w) {
                    open.push(w);
                }
            }
        }
    }
    let dd = *dist.get(&dst)?;
    let mut chain = vec![dst];
    let mut v = dst;
    while let Some(&p) = prev.get(&v) {
        chain.insert(0, p);
        v = p;
    }
    let mut out = vec![[a.x, a.z]];
    let at = |r: &Road, s: f64| {
        let mut i = 0;
        while i < r.s.len() - 2 && r.s[i + 1] < s {
            i += 1;
        }
        let den = r.s[i + 1] - r.s[i];
        let k = (s - r.s[i]) / (if den != 0.0 && !den.is_nan() { den } else { 1.0 });
        [r.xs[i] + (r.xs[i + 1] - r.xs[i]) * k, r.zs[i] + (r.zs[i + 1] - r.zs[i]) * k]
    };
    for i in 0..chain.len() - 1 {
        let (u, w) = (&verts[chain[i]], &verts[chain[i + 1]]);
        if u.r != w.r {
            continue;
        }
        let n = max(1.0, ((w.s - u.s).abs() / o.step).ceil());
        let mut k = 1.0;
        while k <= n {
            out.push(at(&roads[u.r], u.s + (w.s - u.s) * k / n));
            k += 1.0;
        }
    }
    out.push([x1, z1]);
    let road_len = dd + a.d + b.d;
    let straight = hypot2(x1 - x0, z1 - z0);
    if o.only_if_shorter && road_len > straight * o.detour {
        return None;
    }
    Some(out)
}

/// `routeTarget(route, st, x, z, look = 12)`: the point to steer at (st: the index, advanced as points are passed).
pub fn route_target(route: &[[f64; 2]], st: &mut usize, x: f64, z: f64, look: f64) -> [f64; 2] {
    while *st < route.len() - 1 && hypot2(route[*st][0] - x, route[*st][1] - z) < look {
        *st += 1;
    }
    route[*st]
}
