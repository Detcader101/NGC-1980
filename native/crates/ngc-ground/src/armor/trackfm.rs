//! game/js/units/armor/trackfm.js: tracked-vehicle dynamics (M60A3, M113A2). A 6-DOF hull, massless roadwheels on
//! torsion bars sampling the ground circle, the rigid track envelope (idler / sprocket arcs, inclined runs) and the
//! bottom run between wheels, Wong's exponential track-ground shear on 2-D shear displacements, Bekker sinkage and
//! compaction, a four-body drivetrain (engine, converter turbine, two sprockets) solved by sequential impulses, a
//! diesel with an all-speed governor, a Trilok converter, water (buoyancy columns, drag, track paddling, ingress),
//! hull probes, obstacles. Ported expression by expression; read trackfm.js beside this file.
//!
//! The JS closure state is kept in the sim: the rate-limited event clock (`last_ev`), the knocked-down obstacles,
//! the obstacle list of the last query (it persists when the env has no `obstacles`), the contacts' shear
//! displacements. The debug force sums (`sim.debug` / `sim.dbg`, for the dev page) are not ported.

use super::params::TrackSpec;
use crate::wheeled::vehiclefm::EvVal;
use ngc_core::jsmath;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::rc::Rc;

pub const G0: f64 = 9.81;
pub const RHO_W: f64 = 1000.0;
pub const RHO_A: f64 = 1.225;
pub const KMH: f64 = 3.6;
pub const RPM: f64 = 30.0 / PI;

// --------------------------------------------------------------------------------------------------- surfaces
/// A soil (`SOILS` entry): Bekker / Mohr-Coulomb values, or a hard surface with pad friction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soil {
    pub id: &'static str,
    pub hard: bool,
    pub mu: f64,
    pub n: f64,
    pub kc: f64,
    pub kphi: f64,
    pub c: f64,
    pub phi: f64,
    pub k: f64,
    pub roll: f64,
    pub tanphi: f64,
}
const fn hard(id: &'static str, mu: f64, k: f64, roll: f64) -> Soil {
    Soil {
        id,
        hard: true,
        mu,
        n: f64::NAN,
        kc: f64::NAN,
        kphi: f64::NAN,
        c: f64::NAN,
        phi: f64::NAN,
        k,
        roll,
        tanphi: f64::NAN,
    }
}
const fn soft(id: &'static str, n: f64, kc: f64, kphi: f64, c: f64, phi: f64, k: f64, roll: f64) -> Soil {
    Soil { id, hard: false, mu: f64::NAN, n, kc, kphi, c, phi, k, roll, tanphi: f64::NAN }
}
/// `SOILS` in key order (tanphi filled in by [`soils`]).
const SOILS0: [Soil; 8] = [
    hard("paved", 0.75, 0.004, 0.0),
    hard("rock", 0.62, 0.006, 0.005),
    soft("dirt", 0.2, 16.43, 1724.69, 6.9, 30.0, 0.015, 0.01),
    soft("grass", 0.9, 52.53, 1127.97, 4.83, 20.0, 0.025, 0.02),
    soft("sand", 1.1, 0.99, 1528.43, 1.04, 28.0, 0.025, 0.02),
    soft("mud", 0.5, 5.27, 167.55, 20.69, 11.0, 0.04, 0.03),
    soft("bog", 0.5, 0.8, 32.0, 3.0, 4.0, 0.05, 0.05),
    soft("snow", 1.6, 4.37, 196.72, 1.03, 19.7, 0.04, 0.02),
];
/// The soil table with `tanphi = Math.tan(phi * Math.PI / 180)` for the soft soils.
pub fn soils() -> [Soil; 8] {
    let mut s = SOILS0;
    for x in s.iter_mut() {
        if !x.hard {
            x.tanphi = jsmath::tan(x.phi * PI / 180.0);
        }
    }
    s
}
pub mod soil {
    pub const PAVED: usize = 0;
    pub const ROCK: usize = 1;
    pub const DIRT: usize = 2;
    pub const GRASS: usize = 3;
    pub const SAND: usize = 4;
    pub const MUD: usize = 5;
    pub const BOG: usize = 6;
    pub const SNOW: usize = 7;
}
/// `SOILS[id] ? id : 'dirt'` for a name.
pub fn soil_of_name(id: &str) -> usize {
    SOILS0.iter().position(|s| s.id == id).unwrap_or(soil::DIRT)
}

// ------------------------------------------------------------------------------------------------- tiny maths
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
#[inline]
fn sgn(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}
/// trackfm.js `interp`: piecewise linear, clamped at the ends.
pub fn interp(tab: &[[f64; 2]], x: f64) -> f64 {
    if x <= tab[0][0] {
        return tab[0][1];
    }
    for i in 1..tab.len() {
        if x <= tab[i][0] {
            let [x0, y0] = tab[i - 1];
            let [x1, y1] = tab[i];
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    tab[tab.len() - 1][1]
}
/// A quaternion `{x, y, z, w}`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}
/// `quatToMat`: row-major 3x3, body -> world.
pub fn quat_to_mat(q: &Quat) -> [f64; 9] {
    let Quat { x, y, z, w } = *q;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz, yy, yz, zz, wx, wy, wz) = (x * x2, x * y2, x * z2, y * y2, y * z2, z * z2, w * x2, w * y2, w * z2);
    [1.0 - (yy + zz), xy - wz, xz + wy, xy + wz, 1.0 - (xx + zz), yz - wx, xz - wy, yz + wx, 1.0 - (xx + yy)]
}
/// `quatFromYPR(yaw, pitch, roll)` (three.js 'YXZ').
pub fn quat_from_ypr(yaw: f64, pitch: f64, roll: f64) -> Quat {
    let (cy, sy) = (jsmath::cos(yaw / 2.0), jsmath::sin(yaw / 2.0));
    let (cp, sp) = (jsmath::cos(pitch / 2.0), jsmath::sin(pitch / 2.0));
    let (cr, sr) = (jsmath::cos(roll / 2.0), jsmath::sin(roll / 2.0));
    Quat {
        x: cy * sp * cr + sy * cp * sr,
        y: sy * cp * cr - cy * sp * sr,
        z: cy * cp * sr - sy * sp * cr,
        w: cy * cp * cr + sy * sp * sr,
    }
}

// ------------------------------------------------------------------------------------------------- events
/// `{ type, ...x }`.
#[derive(Clone, Debug, PartialEq)]
pub struct TEvent {
    pub ty: &'static str,
    pub x: Vec<(&'static str, EvVal)>,
}
impl TEvent {
    pub fn new(ty: &'static str) -> TEvent {
        TEvent { ty, x: Vec::new() }
    }
    pub fn with(ty: &'static str, x: Vec<(&'static str, EvVal)>) -> TEvent {
        TEvent { ty, x }
    }
}

// ------------------------------------------------------------------------------------------------- the environment
/// An obstacle (`env.obstacles` entry): a vertical cylinder or a box in plan, with a top height.
#[derive(Clone, Debug, PartialEq)]
pub struct Obstacle {
    pub cyl: bool,
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub hx: f64,
    pub hz: f64,
    /// `o.yaw || 0`
    pub yaw: f64,
    pub top: f64,
    pub id: String,
    pub break_n: Option<f64>,
}

/// trackfm's environment interface (`env`).
pub trait TrackEnv {
    fn height(&mut self, x: f64, z: f64) -> f64;
    /// a soil index (`soil_of_name` for a name); `env.surface` absent = dirt
    fn surface(&mut self, _x: f64, _z: f64) -> usize {
        soil::DIRT
    }
    /// `!!env.water`
    fn has_water(&self) -> bool {
        false
    }
    /// `env.water(x, z)`: None = null (counts as 0 in arithmetic, as in the JS; undefined: return Some(NaN))
    fn water(&mut self, _x: f64, _z: f64) -> Option<f64> {
        None
    }
    fn has_obstacles(&self) -> bool {
        false
    }
    /// `env.obstacles(x, z, r) || []`
    fn obstacles(&mut self, _x: f64, _z: f64, _r: f64) -> Vec<Obstacle> {
        Vec::new()
    }
    fn has_normal(&self) -> bool {
        false
    }
    fn normal(&mut self, _x: f64, _z: f64, _out: &mut [f64; 3]) {}
    /// `env.raycast(o, d, max)` (read by the M60A3's laser rangefinder, not by the sim)
    fn raycast(&mut self, _o: &[f64; 3], _d: &[f64; 3], _max: f64) -> Option<f64> {
        None
    }
    fn has_raycast(&self) -> bool {
        false
    }
}

// ------------------------------------------------------------------------------------------------- the sim's state
#[derive(Clone, Debug, PartialEq)]
pub struct Ctl {
    pub throttle: f64,
    pub brake: f64,
    pub steer: f64,
    pub range: &'static str,
    pub park: bool,
    pub starter: bool,
    pub fuel_on: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Eng {
    pub w: f64,
    pub running: bool,
    pub crank: f64,
    pub fuel: f64,
    pub torque: f64,
    pub power: f64,
    pub load: f64,
    pub inj: f64,
    pub temp: f64,
    pub oil_p: f64,
    pub flooded: bool,
    /// NaN = undefined
    pub grace: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dmg {
    pub engine: f64,
    pub trans: f64,
    pub final_l: f64,
    pub final_r: f64,
    pub thrown: [bool; 2],
    pub steer: f64,
    pub brakes: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WaterSt {
    pub depth: f64,
    pub afloat: bool,
    pub inside: f64,
    pub pumps: bool,
    pub vane: bool,
    pub ingress: f64,
    pub sunk: bool,
    pub bilge: f64,
    /// NaN = undefined (`|| 0`)
    pub intake_t: f64,
    pub crew_flood: bool,
    pub sink_warn: bool,
    /// host openings, m3/s (`wst.extraLeak`)
    pub extra_leak: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wheel {
    pub z: f64,
    pub k: f64,
    pub c: f64,
    pub pre: f64,
    pub s: f64,
    pub s_prev: f64,
    pub ds: f64,
    pub n: f64,
    pub on: bool,
    pub j: [f64; 3],
    pub a: f64,
    pub hp: f64,
    /// `wh.raw` (undefined = None)
    pub raw: Option<f64>,
    pub edge: bool,
}

/// A rigid envelope contact or a hull probe (`env0` entry).
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub b: [f64; 3],
    pub n: [f64; 3],
    pub t: [f64; 3],
    pub side: i32,
    /// 'run' or 'hull'
    pub run: bool,
    pub mu: f64,
    pub name: &'static str,
    pub k: Option<f64>,
    pub c: Option<f64>,
    pub j: [f64; 3],
    pub big_n: f64,
    pub d: f64,
    pub on: bool,
}

/// A contact point of the bottom run between two roadwheels.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Gap {
    pub j: [f64; 3],
    pub n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub rolled: bool,
    pub bellied: bool,
    pub roll_t: f64,
    pub bel_t: f64,
    pub throw_t: [f64; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    pub speed: f64,
    pub fwd: f64,
    pub yaw_rate: f64,
    pub pitch: f64,
    pub roll: f64,
    pub heading: f64,
    pub drawbar: f64,
    pub spr_torque: [f64; 2],
    pub conv_sr: f64,
    pub conv_tr: f64,
    pub impact: f64,
}

/// Whose shear displacement an active contact uses.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Owner {
    Wheel(usize, usize),
    Gap(usize, usize),
    Env(usize),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Track,
    Wheel,
    Hull,
}
#[derive(Clone, Copy, Debug)]
struct Act {
    c: Owner,
    p: [f64; 3],
    n: [f64; 3],
    t: [f64; 3],
    big_n: f64,
    side: i32,
    kind: Kind,
    tau_max: f64,
    k: f64,
    damp: f64,
    xp: f64,
}

/// `reset(x, z, yaw, env, o)` options.
#[derive(Clone, Debug, Default)]
pub struct ResetOpts {
    pub pitch: Option<f64>,
    pub roll: Option<f64>,
    pub y: Option<f64>,
    pub drop: Option<f64>,
    pub speed: Option<f64>,
    pub running: Option<bool>,
    pub range: Option<&'static str>,
    pub park: Option<bool>,
}

#[derive(Clone, Debug)]
struct Cons {
    j: [f64; 4],
    lo: f64,
    hi: f64,
    lam: f64,
    bias: f64,
}

/// `createTrackSim(P, opt)`.
pub struct TrackSim {
    pub p: Rc<TrackSpec>,
    pub soils: [Soil; 8],
    pub h: f64,
    pub t: f64,
    pub mass: f64,
    pub i: [f64; 3],
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub q: Quat,
    pub w: [f64; 3],
    pub r: [f64; 9],
    pub ctl: Ctl,
    pub eng: Eng,
    pub turb: f64,
    pub spr: [f64; 2],
    pub spr_ang: [f64; 2],
    pub track_pos: [f64; 2],
    pub range: &'static str,
    pub shift_t: f64,
    pub auto_gear: f64,
    pub lockup: bool,
    pub dmg: Dmg,
    pub water: WaterSt,
    pub soil: [usize; 2],
    pub sink: [f64; 2],
    pub load_f: [f64; 2],
    pub slip_f: [f64; 2],
    pub slip: [f64; 2],
    pub load: [f64; 2],
    pub wheels: [Vec<Wheel>; 2],
    pub contacts: Vec<Contact>,
    pub gaps: [Vec<Gap>; 2],
    pub hull_load: f64,
    pub state: State,
    pub out: Out,
    pub events: Vec<TEvent>,
    /// extra mass the host carries (troops, cargo): `sim.payload || 0`
    pub payload: f64,
    pub water_trq: [f64; 2],
    pub contact_len: f64,
    // closure state
    b2: f64,
    rw: f64,
    n_w: usize,
    wheel_load0: f64,
    z_front: f64,
    col_vol_below: f64,
    bound: f64,
    pub last_ev: HashMap<&'static str, f64>,
    pub knocked: HashSet<String>,
    pub obs_list: Vec<Obstacle>,
    act: Vec<Act>,
    last_wall: bool,
    tn_edge: bool,
    w_x: f64,
    w_y: f64,
    w_z: f64,
    side_d: [f64; 2],
    side_f0: [f64; 2],
    side_n: [f64; 2],
    side_lat: [f64; 2],
    cons: Vec<Cons>,
}

impl TrackSim {
    /// `createTrackSim(P, opt)`; `substep` = `opt.substep || 1 / 240`.
    pub fn new(p: Rc<TrackSpec>, substep: Option<f64>) -> TrackSim {
        let t = &p.track;
        let s = &p.susp;
        let b2 = t.gauge / 2.0;
        let rw = t.wheel_r + t.thick;
        let n_w = t.wheels.len();
        let wheel_load0 = p.mass * G0 / (2.0 * n_w as f64);
        let z_front = t.wheels.iter().fold(f64::INFINITY, |a, &b| jsmath::min(a, b));
        let z_rear = t.wheels.iter().fold(f64::NEG_INFINITY, |a, &b| jsmath::max(a, b));
        let contact_len = t.contact.unwrap_or((z_rear - z_front) + 2.0 * rw * 0.32);
        let mk_side = || -> Vec<Wheel> {
            (0..n_w)
                .map(|i| {
                    let k = s.k[i];
                    let c = s.c.get(i).copied().unwrap_or(0.0);
                    Wheel {
                        z: t.wheels[i],
                        k,
                        c,
                        pre: wheel_load0 / k
                            * (match &s.loadf {
                                Some(l) => l[i],
                                None => 1.0,
                            }),
                        s: 0.0,
                        s_prev: 0.0,
                        ds: 0.0,
                        n: 0.0,
                        on: false,
                        j: [0.0; 3],
                        a: 0.0,
                        hp: 1.0,
                        raw: None,
                        edge: false,
                    }
                })
                .collect()
        };
        let wheels = [mk_side(), mk_side()];
        let mut env0 = Vec::new();
        for side in 0..2 {
            let x = if side == 1 { b2 } else { -b2 };
            let arc = |env0: &mut Vec<Contact>, c: super::params::Circle, side_sign: f64, n: usize| {
                let rr = c.r + t.thick;
                for k in 0..n {
                    let a = (k as f64 + 0.5) / n as f64 * PI * 0.84 + 0.05;
                    let ry = -jsmath::cos(a);
                    let rz = side_sign * jsmath::sin(a);
                    env0.push(Contact {
                        b: [x, c.y + ry * rr, c.z + rz * rr],
                        n: [0.0, ry, rz],
                        t: [0.0, rz, -ry],
                        side,
                        run: true,
                        mu: 1.0,
                        name: "",
                        k: None,
                        c: None,
                        j: [0.0; 3],
                        big_n: 0.0,
                        d: 0.0,
                        on: false,
                    });
                }
            };
            arc(&mut env0, t.front, -1.0, 8);
            arc(&mut env0, t.rear, 1.0, 8);
            let run = |env0: &mut Vec<Contact>, z0: f64, y0: f64, z1: f64, y1: f64, n: usize| {
                let dz = z1 - z0;
                let dy = y1 - y0;
                let l = jsmath::hypot2(dz, dy);
                let tz = dz / l;
                let ty = dy / l;
                let (mut ny, mut nz) = (-tz, ty);
                if ny > 0.0 {
                    ny = -ny;
                    nz = -nz;
                }
                for k in 1..=n {
                    let f = k as f64 / (n as f64 + 1.0);
                    env0.push(Contact {
                        b: [x, y0 + dy * f, z0 + dz * f],
                        n: [0.0, ny, nz],
                        t: [0.0, ty, tz],
                        side,
                        run: true,
                        mu: 1.0,
                        name: "",
                        k: None,
                        c: None,
                        j: [0.0; 3],
                        big_n: 0.0,
                        d: 0.0,
                        on: false,
                    });
                }
            };
            run(&mut env0, t.front.z + 0.15, t.front.y - t.front.r * 0.75, z_front - 0.05, 0.0, 4);
            run(&mut env0, z_rear + 0.05, 0.0, t.rear.z - 0.15, t.rear.y - t.rear.r * 0.75, 4);
        }
        for h in &p.hull.probes {
            env0.push(Contact {
                b: h.p,
                n: h.n,
                t: [0.0; 3],
                side: -1,
                run: false,
                mu: h.mu.unwrap_or(0.5),
                name: h.name,
                k: h.k,
                c: h.c,
                j: [0.0; 3],
                big_n: 0.0,
                d: 0.0,
                on: false,
            });
        }
        let gaps = [vec![Gap::default(); (n_w - 1) * 2], vec![Gap::default(); (n_w - 1) * 2]];
        let col_vol_below = p.water.running_gear_vol / jsmath::max(1.0, p.hull.cols.len() as f64);
        let mut bound = 0.0;
        for c in &env0 {
            bound = jsmath::max(bound, jsmath::hypot2(c.b[0], c.b[2]));
        }
        bound += 0.5;
        let blank = Act {
            c: Owner::Env(0),
            p: [0.0; 3],
            n: [0.0; 3],
            t: [0.0; 3],
            big_n: 0.0,
            side: 0,
            kind: Kind::Hull,
            tau_max: 0.0,
            k: 0.0,
            damp: 0.0,
            xp: 0.0,
        };
        TrackSim {
            soils: soils(),
            h: substep.filter(|v| *v != 0.0 && !v.is_nan()).unwrap_or(1.0 / 240.0),
            t: 0.0,
            mass: p.mass,
            i: p.i,
            pos: [0.0; 3],
            vel: [0.0; 3],
            q: Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
            w: [0.0; 3],
            r: [0.0; 9],
            ctl: Ctl { throttle: 0.0, brake: 0.0, steer: 0.0, range: "N", park: true, starter: false, fuel_on: true },
            eng: Eng {
                w: 0.0,
                running: false,
                crank: 0.0,
                fuel: p.fuel_l.unwrap_or(1000.0),
                torque: 0.0,
                power: 0.0,
                load: 0.0,
                inj: 0.0,
                temp: 70.0,
                oil_p: 0.0,
                flooded: false,
                grace: f64::NAN,
            },
            turb: 0.0,
            spr: [0.0; 2],
            spr_ang: [0.0; 2],
            track_pos: [0.0; 2],
            range: "N",
            shift_t: 0.0,
            auto_gear: 1.0,
            lockup: false,
            dmg: Dmg {
                engine: 1.0,
                trans: 1.0,
                final_l: 1.0,
                final_r: 1.0,
                thrown: [false; 2],
                steer: 1.0,
                brakes: 1.0,
            },
            water: WaterSt {
                depth: 0.0,
                afloat: false,
                inside: 0.0,
                pumps: p.water.pumps,
                vane: false,
                ingress: 0.0,
                sunk: false,
                bilge: 0.0,
                intake_t: f64::NAN,
                crew_flood: false,
                sink_warn: false,
                extra_leak: 0.0,
            },
            soil: [soil::DIRT; 2],
            sink: [0.0; 2],
            load_f: [0.0; 2],
            slip_f: [0.0; 2],
            slip: [0.0; 2],
            load: [0.0; 2],
            wheels,
            contacts: env0,
            gaps,
            hull_load: 0.0,
            state: State { rolled: false, bellied: false, roll_t: 0.0, bel_t: 0.0, throw_t: [0.0; 2] },
            out: Out {
                speed: 0.0,
                fwd: 0.0,
                yaw_rate: 0.0,
                pitch: 0.0,
                roll: 0.0,
                heading: 0.0,
                drawbar: 0.0,
                spr_torque: [0.0; 2],
                conv_sr: 0.0,
                conv_tr: 1.0,
                impact: 0.0,
            },
            events: Vec::new(),
            payload: 0.0,
            water_trq: [0.0; 2],
            contact_len,
            b2,
            rw,
            n_w,
            wheel_load0,
            z_front,
            col_vol_below,
            bound,
            last_ev: HashMap::new(),
            knocked: HashSet::new(),
            obs_list: Vec::new(),
            act: vec![blank; 200],
            last_wall: false,
            tn_edge: false,
            w_x: 0.0,
            w_y: 0.0,
            w_z: 0.0,
            side_d: [0.0; 2],
            side_f0: [0.0; 2],
            side_n: [0.0; 2],
            side_lat: [0.0; 2],
            cons: vec![Cons { j: [0.0; 4], lo: 0.0, hi: 0.0, lam: 0.0, bias: 0.0 }; 8],
            p,
        }
    }

    pub fn range_ratio(&self, name: &str) -> f64 {
        match self.p.trans.range(name) {
            Some(r) => match r.ratio {
                Some(x) => x * self.p.trans.final_,
                None => 0.0,
            },
            None => 0.0,
        }
    }

    // ---------------------------------------------------------------------------------------------- reset / pose
    pub fn reset(&mut self, x: f64, z: f64, yaw: f64, env: Option<&mut dyn TrackEnv>, o: &ResetOpts) {
        let p = self.p.clone();
        let (mut pitch, mut roll, mut gy) = (o.pitch, o.roll, o.y);
        if let Some(env) = env {
            let fx = -jsmath::sin(yaw);
            let fz = -jsmath::cos(yaw);
            let rx = jsmath::cos(yaw);
            let rz = -jsmath::sin(yaw);
            let l2 = self.contact_len / 2.0;
            let b2 = self.b2;
            let mut h = |a: f64, b: f64| env.height(x + fx * a + rx * b, z + fz * a + rz * b);
            let h_fl = h(l2, -b2);
            let h_fr = h(l2, b2);
            let h_rl = h(-l2, -b2);
            let h_rr = h(-l2, b2);
            if pitch.is_none() {
                pitch = Some(jsmath::atan2((h_fl + h_fr) - (h_rl + h_rr), 2.0 * self.contact_len));
            }
            if roll.is_none() {
                roll = Some(jsmath::atan2((h_fr + h_rr) - (h_fl + h_rl), 2.0 * p.track.gauge));
            }
            if gy.is_none() {
                gy = Some(jsmath::max((h_fl + h_fr + h_rl + h_rr) / 4.0, env.height(x, z) - 0.3));
            }
        }
        let or0 = |v: Option<f64>| match v {
            Some(x) if x != 0.0 && !x.is_nan() => x,
            _ => 0.0,
        };
        self.q = quat_from_ypr(yaw, or0(pitch), or0(roll));
        self.r = quat_to_mat(&self.q);
        let r = self.r;
        let cg = p.cg;
        let oy = gy.unwrap_or(0.0) + o.drop.unwrap_or(0.0);
        self.pos[0] = x + r[0] * cg[0] + r[1] * cg[1] + r[2] * cg[2];
        self.pos[1] = oy + r[3] * cg[0] + r[4] * cg[1] + r[5] * cg[2];
        self.pos[2] = z + r[6] * cg[0] + r[7] * cg[1] + r[8] * cg[2];
        self.sink = [0.0; 2];
        self.load_f = [p.mass * G0 / 2.0; 2];
        self.slip_f = [0.0; 2];
        self.vel = [0.0; 3];
        self.w = [0.0; 3];
        self.spr = [0.0; 2];
        self.turb = 0.0;
        let speed = o.speed.unwrap_or(0.0);
        let has_speed = speed != 0.0 && !speed.is_nan();
        if has_speed {
            let fx = -r[2];
            let fz = -r[8];
            self.vel[0] = fx * speed;
            self.vel[2] = fz * speed;
            self.spr[0] = speed / p.track.sprocket_r;
            self.spr[1] = self.spr[0];
        }
        for side in self.wheels.iter_mut() {
            for w in side.iter_mut() {
                w.s = 0.0;
                w.s_prev = 0.0;
                w.j = [0.0; 3];
                w.raw = None;
                w.ds = 0.0;
                w.n = 0.0;
                w.on = false;
                w.edge = false;
            }
        }
        for c in self.contacts.iter_mut() {
            c.j = [0.0; 3];
            c.big_n = 0.0;
            c.on = false;
        }
        for side in self.gaps.iter_mut() {
            for c in side.iter_mut() {
                c.j = [0.0; 3];
                c.n = 0.0;
            }
        }
        let run = o.running.unwrap_or(true);
        self.eng.running = run;
        self.eng.w = if run { p.engine.idle / RPM } else { 0.0 };
        self.eng.flooded = false;
        self.eng.inj = 0.0;
        self.ctl.range = o.range.unwrap_or("N");
        self.ctl.park = o.park.unwrap_or(!has_speed);
        self.ctl.throttle = 0.0;
        self.ctl.brake = 0.0;
        self.ctl.steer = 0.0;
        let x_auto = p.trans.range(self.ctl.range).and_then(|r| r.auto).is_some();
        self.range = if x_auto { p.trans.auto.as_ref().unwrap()[0] } else { self.ctl.range };
        self.auto_gear = 1.0;
        self.shift_t = 10.0;
        self.lockup = false;
        if has_speed && p.trans.range(self.range).is_some() {
            self.turb = self.spr[0] * self.range_ratio(self.range);
            self.eng.w = jsmath::max(self.eng.w, self.turb * 1.05);
        }
        let wst = &mut self.water;
        wst.afloat = false;
        wst.inside = 0.0;
        wst.ingress = 0.0;
        wst.sunk = false;
        wst.depth = 0.0;
        wst.intake_t = 0.0;
        wst.crew_flood = false;
        wst.sink_warn = false;
        self.dmg.thrown = [false; 2];
        self.state = State { rolled: false, bellied: false, roll_t: 0.0, bel_t: 0.0, throw_t: [0.0; 2] };
        self.load = [0.0; 2];
        self.slip = [0.0; 2];
        self.knocked.clear();
        self.last_ev.clear();
        self.t = 0.0;
        self.events.clear();
    }

    /// `sim.origin()`: the hull frame origin in world.
    pub fn origin(&self) -> [f64; 3] {
        let c = self.p.cg;
        let r = &self.r;
        [
            self.pos[0] - (r[0] * c[0] + r[1] * c[1] + r[2] * c[2]),
            self.pos[1] - (r[3] * c[0] + r[4] * c[1] + r[5] * c[2]),
            self.pos[2] - (r[6] * c[0] + r[7] * c[1] + r[8] * c[2]),
        ]
    }
    /// `sim.toWorld(b)`: a hull-frame point in world.
    pub fn to_world(&self, b: &[f64; 3]) -> [f64; 3] {
        self.tw3(b[0], b[1], b[2])
    }
    #[inline]
    fn tw3(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let cg = self.p.cg;
        let (dx, dy, dz) = (x - cg[0], y - cg[1], z - cg[2]);
        let r = &self.r;
        [
            self.pos[0] + r[0] * dx + r[1] * dy + r[2] * dz,
            self.pos[1] + r[3] * dx + r[4] * dy + r[5] * dz,
            self.pos[2] + r[6] * dx + r[7] * dy + r[8] * dz,
        ]
    }
    #[inline]
    fn dw3(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let r = &self.r;
        [r[0] * x + r[1] * y + r[2] * z, r[3] * x + r[4] * y + r[5] * z, r[6] * x + r[7] * y + r[8] * z]
    }
    #[inline]
    fn point_vel(&self, p: &[f64; 3]) -> [f64; 3] {
        let (rx, ry, rz) = (p[0] - self.pos[0], p[1] - self.pos[1], p[2] - self.pos[2]);
        [
            self.vel[0] + self.w_y * rz - self.w_z * ry,
            self.vel[1] + self.w_z * rx - self.w_x * rz,
            self.vel[2] + self.w_x * ry - self.w_y * rx,
        ]
    }
    /// `sim.attitude()`: heading (+ left), pitch (+ nose up), roll.
    pub fn attitude(&self) -> (f64, f64, f64) {
        let r = &self.r;
        let (fx, fy, fz) = (-r[2], -r[5], -r[8]);
        (jsmath::atan2(-fx, -fz), jsmath::asin(clamp(fy, -1.0, 1.0)), jsmath::atan2(r[3], r[4]))
    }

    // ---------------------------------------------------------------------------------------------- engine maps
    fn converter(&self, we: f64, wt: f64) -> [f64; 4] {
        let c = &self.p.conv;
        if we < 1.0 && wt.abs() < 1.0 {
            return [0.0, 0.0, 0.0, 1.0];
        }
        if wt <= we * 1.0 {
            let sr = if we > 1e-3 { clamp(wt / we, -1.0, 1.0) } else { 0.0 };
            let tr = if sr < c.coupling { lerp(c.stall_tr, 1.0, jsmath::max(0.0, sr) / c.coupling) } else { 1.0 };
            let kf = c.kf
                * (if sr < c.coupling {
                    1.0
                } else {
                    1.0 / jsmath::max(0.004, (1.0 - sr) / (1.0 - c.coupling)).sqrt()
                });
            let tp = jsmath::pow(we / kf, 2.0) * (if sr < 0.0 { 1.0 + 0.5 * -sr } else { 1.0 });
            return [tp, tp * tr, sr, tr];
        }
        let sr = wt / jsmath::max(we, 1.0);
        let kf = c.kf * c.overrun / jsmath::max(0.004, (sr - 1.0) / (1.0 - c.coupling)).sqrt();
        let tp = -jsmath::pow(wt / kf, 2.0);
        [tp, tp, sr, 1.0]
    }

    // ---------------------------------------------------------------------------------------------- contact helpers
    fn depth_along(
        &mut self,
        env: &mut dyn TrackEnv,
        px: f64,
        py: f64,
        pz: f64,
        ex: f64,
        ey: f64,
        ez: f64,
        h0: f64,
    ) -> f64 {
        self.last_wall = false;
        if py >= h0 {
            return 0.0;
        }
        if ey > 0.35 {
            let t0 = (h0 - py) / ey;
            if t0 < 0.03 || py + t0 * ey >= env.height(px + t0 * ex, pz + t0 * ez) - 1e-3 {
                return jsmath::min(t0, 1.2);
            }
        }
        self.last_wall = true;
        let (mut lo, mut hi) = (0.0, -1.0);
        let mut t = 0.06;
        while t <= 1.2 {
            if py + t * ey >= env.height(px + t * ex, pz + t * ez) {
                hi = t;
                break;
            }
            lo = t;
            t += 0.06;
        }
        if hi < 0.0 {
            return 1.2;
        }
        for _ in 0..4 {
            let m = (lo + hi) / 2.0;
            if py + m * ey >= env.height(px + m * ex, pz + m * ez) {
                hi = m;
            } else {
                lo = m;
            }
        }
        hi
    }
    fn terrain_normal(&mut self, env: &mut dyn TrackEnv, x: f64, z: f64) -> [f64; 3] {
        let e = 0.25;
        let h0 = env.height(x, z);
        let hx1 = env.height(x + e, z);
        let hx0 = env.height(x - e, z);
        let hz1 = env.height(x, z + e);
        let hz0 = env.height(x, z - e);
        self.tn_edge = (hx1 + hx0 - 2.0 * h0).abs() > 0.05 || (hz1 + hz0 - 2.0 * h0).abs() > 0.05;
        if env.has_normal() {
            let mut out = [0.0, 1.0, 0.0];
            env.normal(x, z, &mut out);
            return out;
        }
        let dx = (hx1 - hx0) / (2.0 * e);
        let dz = (hz1 - hz0) / (2.0 * e);
        let l = jsmath::hypot3(dx, 1.0, dz);
        [-dx / l, 1.0 / l, -dz / l]
    }
    fn edge_sink(soil: &Soil, n: f64) -> f64 {
        if soil.hard { 0.0 } else { 0.3 * clamp((n - 2e4) / 1.2e5, 0.0, 1.0) }
    }
    fn soil_at(env: &mut dyn TrackEnv, x: f64, z: f64) -> usize {
        let id = env.surface(x, z);
        if id < 8 { id } else { soil::DIRT }
    }
    fn j_of(&mut self, o: Owner) -> &mut [f64; 3] {
        match o {
            Owner::Wheel(s, i) => &mut self.wheels[s][i].j,
            Owner::Gap(s, i) => &mut self.gaps[s][i].j,
            Owner::Env(i) => &mut self.contacts[i].j,
        }
    }
    /// trackfm.js `shear`: the force at a contact (world) and its slope with the slip velocity.
    #[allow(clippy::too_many_arguments)]
    fn shear(
        &mut self,
        c: Owner,
        n: &[f64; 3],
        u: &[f64; 3],
        relax: f64,
        tau_max: f64,
        k: f64,
        damp: f64,
        dt: f64,
        commit: bool,
    ) -> ([f64; 3], f64) {
        let cj = *self.j_of(c);
        let jn = cj[0] * n[0] + cj[1] * n[1] + cj[2] * n[2];
        let (mut jx, mut jy, mut jz) = (cj[0] - n[0] * jn, cj[1] - n[1] * jn, cj[2] - n[2] * jn);
        let un = u[0] * n[0] + u[1] * n[1] + u[2] * n[2];
        let (ux, uy, uz) = (u[0] - n[0] * un, u[1] - n[1] * un, u[2] - n[2] * un);
        let f = 1.0 / (1.0 + relax * dt);
        jx = (jx + ux * dt) * f;
        jy = (jy + uy * dt) * f;
        jz = (jz + uz * dt) * f;
        let mut jm = jsmath::hypot3(jx, jy, jz);
        let jcap = 3.0 * k;
        if jm > jcap {
            let s = jcap / jm;
            jx *= s;
            jy *= s;
            jz *= s;
            jm = jcap;
        }
        let e = jsmath::exp(-jm / k);
        let tau = tau_max * (1.0 - e);
        let kj = if jm > 1e-9 { tau / jm } else { tau_max / k };
        let (mut fx, mut fy, mut fz) = (-kj * jx - damp * ux, -kj * jy - damp * uy, -kj * jz - damp * uz);
        let fm = jsmath::hypot3(fx, fy, fz);
        if fm > tau_max && fm > 0.0 {
            let s = tau_max / fm;
            fx *= s;
            fy *= s;
            fz *= s;
        }
        if commit {
            *self.j_of(c) = [jx, jy, jz];
        }
        ([fx, fy, fz], if fm > tau_max { damp * 0.2 } else { (tau_max / k) * e * dt * f + damp })
    }

    #[allow(clippy::too_many_arguments)]
    fn add_act(
        &mut self,
        n_act: &mut usize,
        c: Owner,
        p: &[f64; 3],
        n: &[f64; 3],
        t: &[f64; 3],
        big_n: f64,
        side: i32,
        kind: Kind,
        soil: usize,
        mu: f64,
    ) -> usize {
        let idx = *n_act;
        *n_act += 1;
        let mut a = Act { c, p: *p, n: *n, t: *t, big_n, side, kind, tau_max: 0.0, k: 0.0, damp: 0.0, xp: 0.0 };
        if kind == Kind::Track {
            let tn = t[0] * n[0] + t[1] * n[1] + t[2] * n[2];
            let (px, py, pz) = (t[0] - n[0] * tn, t[1] - n[1] * tn, t[2] - n[2] * tn);
            let pl = jsmath::hypot3(px, py, pz);
            if pl > 0.15 {
                a.t = [px / pl, py / pl, pz / pl];
            }
        }
        let s0 = self.soils[soil];
        if kind == Kind::Hull {
            a.tau_max = big_n * mu * (if s0.hard { 1.0 } else { 0.8 });
            a.k = 0.01;
        } else if s0.hard {
            a.tau_max = big_n * s0.mu * mu;
            a.k = s0.k;
        } else {
            let area = self.p.track.width * self.contact_len / (self.n_w as f64 + 2.0);
            a.tau_max = (s0.c
                * 1000.0
                * area
                * (if big_n > 0.0 { jsmath::min(1.0, big_n / (self.wheel_load0 * 0.25)) } else { 0.0 })
                + big_n * s0.tanphi)
                * mu;
            a.k = s0.k;
        }
        a.damp = 0.6 * (jsmath::max(1.0, a.tau_max / a.k) * self.mass / 14.0).sqrt();
        self.act[idx] = a;
        idx
    }

    fn once(&mut self, ty: &'static str, x: Vec<(&'static str, EvVal)>) {
        if self.t - self.last_ev.get(ty).copied().unwrap_or(-9.0) < 0.6 {
            return;
        }
        self.last_ev.insert(ty, self.t);
        self.events.push(TEvent::with(ty, x));
    }

    // ---------------------------------------------------------------------------------------------- one substep
    fn substep(&mut self, dt: f64, env: &mut dyn TrackEnv) {
        let p = self.p.clone();
        let tr = &p.track;
        let s_p = &p.susp;
        self.r = quat_to_mat(&self.q);
        let r = self.r;
        let up = [r[1], r[4], r[7]];
        self.w_x = r[0] * self.w[0] + r[1] * self.w[1] + r[2] * self.w[2];
        self.w_y = r[3] * self.w[0] + r[4] * self.w[1] + r[5] * self.w[2];
        self.w_z = r[6] * self.w[0] + r[7] * self.w[1] + r[8] * self.w[2];
        let mut f = [0.0, -self.mass * G0, 0.0];
        let mut tq = [0.0; 3];
        let add_f = |f: &mut [f64; 3], tq: &mut [f64; 3], pos: &[f64; 3], p: &[f64; 3], fv: &[f64; 3]| {
            f[0] += fv[0];
            f[1] += fv[1];
            f[2] += fv[2];
            let (rx, ry, rz) = (p[0] - pos[0], p[1] - pos[1], p[2] - pos[2]);
            tq[0] += ry * fv[2] - rz * fv[1];
            tq[1] += rz * fv[0] - rx * fv[2];
            tq[2] += rx * fv[1] - ry * fv[0];
        };
        let mut n_act = 0usize;
        self.side_n = [0.0; 2];
        let mut side_cnt = [0.0; 2];
        let mut hull_n = 0.0;
        let mut max_impact = 0.0;
        for s in 0..2 {
            let pw = self.tw3(if s == 1 { self.b2 } else { -self.b2 }, 0.0, 0.0);
            self.soil[s] = Self::soil_at(env, pw[0], pw[2]);
        }
        let b2 = self.b2;
        let rw = self.rw;
        // ---- 1. roadwheels (sprung)
        let rebound = s_p.rebound;
        let bump = s_p.bump;
        for s in 0..2 {
            let x = if s == 1 { b2 } else { -b2 };
            let soil = self.soils[self.soil[s]];
            let sink = self.sink[s];
            let thrown = self.dmg.thrown[s];
            let rad = if thrown { tr.wheel_r } else { rw };
            for wi in 0..self.n_w {
                let (mut best, mut best_a, mut lift0) = (-1e9, 0.0, 0.0);
                let hub_y = rw;
                let (wz, wedge, wn) = (self.wheels[s][wi].z, self.wheels[s][wi].edge, self.wheels[s][wi].n);
                for k in -3..=3 {
                    let a = k as f64 * 0.25 * rad;
                    let yb = hub_y - (rad * rad - a * a).sqrt();
                    let pw = self.tw3(x, yb, wz + a);
                    let gh = env.height(pw[0], pw[2]) - sink - (if wedge { Self::edge_sink(&soil, wn) } else { 0.0 });
                    let lift = (gh - pw[1]) / jsmath::max(0.35, up[1]);
                    if k == 0 {
                        lift0 = lift;
                    }
                    if lift > best {
                        best = lift;
                        best_a = a;
                    }
                }
                let wh = &mut self.wheels[s][wi];
                wh.s_prev = wh.s;
                if wh.hp <= 0.0 {
                    wh.on = false;
                    wh.s = 0.0;
                    wh.n = 0.0;
                    continue;
                }
                if best < -rebound {
                    wh.on = false;
                    wh.s = -rebound;
                    wh.raw = Some(-rebound + sink);
                    wh.n = 0.0;
                    wh.ds = 0.0;
                    continue;
                }
                let s_new = best;
                let raw = best + sink;
                wh.ds = clamp((raw - wh.raw.unwrap_or(raw)) / dt, -2.5, 2.5);
                wh.raw = Some(raw);
                wh.s = s_new;
                let mut fs = jsmath::min(wh.k * (s_new + wh.pre), s_p.bump_k * (s_new + rebound));
                if s_new > bump {
                    fs += s_p.bump_k * (s_new - bump) + s_p.bump_c * jsmath::max(0.0, wh.ds);
                }
                fs += wh.c * wh.ds;
                if s_new > bump + 0.12 {
                    max_impact = jsmath::max(max_impact, wh.ds);
                }
                let nn = jsmath::max(0.0, fs) * (if wh.hp < 1.0 { 0.5 + 0.5 * wh.hp } else { 1.0 });
                wh.n = nn;
                wh.on = nn > 0.0;
                wh.a = best_a;
                if !wh.on {
                    continue;
                }
                let ry = jsmath::max(0.0, rad * rad - best_a * best_a).sqrt();
                let yb = hub_y + s_new - ry;
                let pw = self.tw3(x, yb, wz + best_a);
                let mut edge = best_a != 0.0 && best - lift0 > 0.01;
                let n_w_;
                if edge {
                    n_w_ = self.dw3(0.0, ry / rad, -best_a / rad);
                } else {
                    let tn = self.terrain_normal(env, pw[0], pw[2]);
                    edge = self.tn_edge;
                    n_w_ = if self.tn_edge { self.dw3(0.0, ry / rad, -best_a / rad) } else { tn };
                }
                self.wheels[s][wi].edge = edge;
                let t_w = self.dw3(0.0, 0.0, 1.0);
                let xpatch = jsmath::max(0.15, wz - self.z_front + 0.2);
                let a = self.add_act(
                    &mut n_act,
                    Owner::Wheel(s, wi),
                    &pw,
                    &n_w_,
                    &t_w,
                    nn,
                    s as i32,
                    if thrown { Kind::Wheel } else { Kind::Track },
                    self.soil[s],
                    1.0,
                );
                self.act[a].xp =
                    if self.spr[s] >= 0.0 { xpatch } else { jsmath::max(0.15, self.contact_len - xpatch + 0.4) };
                self.side_n[s] += nn;
                side_cnt[s] += 1.0;
            }
            if !thrown {
                for i in 0..self.n_w - 1 {
                    for fi in 0..2 {
                        let gi = i * 2 + fi;
                        let (az, bz, as_, bs) = (
                            self.wheels[s][i].z,
                            self.wheels[s][i + 1].z,
                            self.wheels[s][i].s,
                            self.wheels[s][i + 1].s,
                        );
                        let fr = if fi == 1 { 0.67 } else { 0.33 };
                        let zb = az + (bz - az) * fr;
                        let yb = as_ + (bs - as_) * fr + 0.012;
                        let mut pw = self.tw3(x, yb, zb);
                        let gh0 = env.height(pw[0], pw[2]) - sink;
                        let tn = self.terrain_normal(env, pw[0], pw[2]);
                        let gh = gh0 - (if self.tn_edge { Self::edge_sink(&soil, self.gaps[s][gi].n) } else { 0.0 });
                        if pw[1] >= gh {
                            let c = &mut self.gaps[s][gi];
                            c.n = 0.0;
                            c.j[0] *= 0.9;
                            c.j[1] *= 0.9;
                            c.j[2] *= 0.9;
                            continue;
                        }
                        let n_w_;
                        let mut d;
                        if !self.tn_edge && tn[1] > 0.4 {
                            n_w_ = tn;
                            d = (gh - pw[1]) * tn[1];
                        } else {
                            n_w_ = up;
                            d = (gh - pw[1]) * jsmath::max(0.3, up[1]);
                        }
                        d = jsmath::min(d, 0.3);
                        let v = self.point_vel(&pw);
                        let nn = jsmath::max(
                            0.0,
                            tr.run_k * d - tr.run_c * (v[0] * n_w_[0] + v[1] * n_w_[1] + v[2] * n_w_[2]),
                        );
                        self.gaps[s][gi].n = nn;
                        if nn == 0.0 || nn.is_nan() {
                            continue;
                        }
                        pw[0] += n_w_[0] * d;
                        pw[1] += n_w_[1] * d;
                        pw[2] += n_w_[2] * d;
                        let t_w = self.dw3(0.0, 0.0, 1.0);
                        let a = self.add_act(
                            &mut n_act,
                            Owner::Gap(s, gi),
                            &pw,
                            &n_w_,
                            &t_w,
                            nn,
                            s as i32,
                            Kind::Track,
                            self.soil[s],
                            1.0,
                        );
                        self.act[a].xp = if self.spr[s] >= 0.0 {
                            jsmath::max(0.15, zb - self.z_front + 0.2)
                        } else {
                            jsmath::max(0.15, self.contact_len - (zb - self.z_front) + 0.4)
                        };
                        self.side_n[s] += nn;
                    }
                }
            }
        }
        // ---- 2. rigid envelope and hull probes
        if env.has_obstacles() {
            self.obs_list = env.obstacles(self.pos[0], self.pos[2], self.bound);
        }
        for ci in 0..self.contacts.len() {
            let c = self.contacts[ci].clone();
            if c.run && self.dmg.thrown[c.side as usize] {
                continue;
            }
            let mut pw = self.to_world(&c.b);
            let n_b = self.dw3(c.n[0], c.n[1], c.n[2]);
            let sink = if c.side >= 0 { self.sink[c.side as usize] } else { 0.0 };
            let gh = env.height(pw[0], pw[2]) - sink;
            let mut d = 0.0;
            let (mut nx, mut ny, mut nz) = (-n_b[0], -n_b[1], -n_b[2]);
            let mut on_wall = false;
            if pw[1] < gh {
                d = self.depth_along(env, pw[0], pw[1], pw[2], nx, ny, nz, gh);
                on_wall = true;
                if !self.last_wall {
                    let tn = self.terrain_normal(env, pw[0], pw[2]);
                    if !self.tn_edge && tn[1] > 0.4 {
                        nx = tn[0];
                        ny = tn[1];
                        nz = tn[2];
                        d = (gh - pw[1]) * tn[1];
                        on_wall = false;
                    }
                }
            }
            let (mut od, mut onx, mut onz) = (0.0, 0.0, 0.0);
            let mut oid: Option<usize> = None;
            for (oi, o) in self.obs_list.iter().enumerate() {
                if self.knocked.contains(&o.id) {
                    continue;
                }
                if pw[1] > o.top {
                    continue;
                }
                if o.cyl {
                    let dx = pw[0] - o.x;
                    let dz = pw[2] - o.z;
                    let dd = jsmath::hypot2(dx, dz);
                    if dd < o.r && o.r - dd > od {
                        od = o.r - dd;
                        onx = if dd > 1e-6 { dx / dd } else { 1.0 };
                        onz = if dd > 1e-6 { dz / dd } else { 0.0 };
                        oid = Some(oi);
                    }
                } else {
                    let co = jsmath::cos(o.yaw);
                    let si = jsmath::sin(o.yaw);
                    let dx = pw[0] - o.x;
                    let dz = pw[2] - o.z;
                    let lx = dx * co - dz * si;
                    let lz = dx * si + dz * co;
                    let px = o.hx - lx.abs();
                    let pz = o.hz - lz.abs();
                    if px > 0.0 && pz > 0.0 {
                        let m = jsmath::min(px, pz);
                        if m > od {
                            od = m;
                            oid = Some(oi);
                            if px < pz {
                                let sx = sgn(lx);
                                onx = sx * co;
                                onz = -sx * si;
                            } else {
                                let sz = sgn(lz);
                                onx = sz * si;
                                onz = sz * co;
                            }
                        }
                    }
                }
            }
            if od > d {
                d = od;
                nx = onx;
                ny = 0.0;
                nz = onz;
            }
            let cc = &mut self.contacts[ci];
            cc.on = d > 0.0;
            cc.d = d;
            if !cc.on {
                cc.big_n = 0.0;
                cc.j[0] *= 0.9;
                cc.j[1] *= 0.9;
                cc.j[2] *= 0.9;
                continue;
            }
            d = jsmath::min(d, 0.5);
            let v = self.point_vel(&pw);
            let dn = -(v[0] * nx + v[1] * ny + v[2] * nz);
            if dn > 1.5 {
                max_impact = jsmath::max(max_impact, dn);
            }
            let k = c.k.unwrap_or(if c.run { tr.run_k } else { p.hull.k });
            let cd = c.c.unwrap_or(if c.run { tr.run_c } else { p.hull.c });
            let nn = jsmath::max(0.0, k * d + cd * dn);
            self.contacts[ci].big_n = nn;
            if let Some(oi) = oid {
                let o = &self.obs_list[oi];
                if od == d && o.break_n.is_some_and(|b| b != 0.0 && nn > b) && !self.knocked.contains(&o.id) {
                    let id = o.id.clone();
                    self.knocked.insert(id.clone());
                    self.events.push(TEvent::with("knockdown", vec![("id", EvVal::Str(id))]));
                }
            }
            pw[0] += nx * d;
            pw[1] += ny * d;
            pw[2] += nz * d;
            let n_w_ = [nx, ny, nz];
            if c.run {
                let t_w = self.dw3(c.t[0], c.t[1], c.t[2]);
                let side = c.side as usize;
                let mu = if on_wall || od >= d { tr.wall_mu.unwrap_or(0.6) } else { 1.0 };
                let a = self.add_act(
                    &mut n_act,
                    Owner::Env(ci),
                    &pw,
                    &n_w_,
                    &t_w,
                    nn,
                    c.side,
                    Kind::Track,
                    self.soil[side],
                    mu,
                );
                self.act[a].xp = 0.15;
                self.side_n[side] += nn;
            } else {
                let sa = Self::soil_at(env, pw[0], pw[2]);
                let a = self.add_act(&mut n_act, Owner::Env(ci), &pw, &n_w_, &[0.0; 3], nn, -1, Kind::Hull, sa, c.mu);
                self.act[a].xp = 1.0;
                hull_n += nn;
                if c.name == "muzzle" && d > 0.05 {
                    self.once("gunDug", vec![]);
                }
            }
        }
        self.out.impact = max_impact;
        if max_impact > 4.0 {
            self.once("impact", vec![("speed", EvVal::Num(max_impact))]);
        }
        // ---- 3. soil: sinkage per track (Bekker), compaction resistance
        let mut resist = [0.0; 2];
        for s in 0..2 {
            let so = self.soils[self.soil[s]];
            self.load[s] = self.side_n[s];
            if so.hard {
                self.sink[s] = 0.0;
                continue;
            }
            self.load_f[s] = lerp(self.load_f[s], self.side_n[s], jsmath::min(1.0, dt / 0.5));
            self.slip_f[s] = lerp(self.slip_f[s], clamp(self.slip[s], 0.0, 1.0), jsmath::min(1.0, dt / 0.8));
            let b = if self.dmg.thrown[s] { 0.25 } else { tr.width };
            let pk = self.load_f[s] / (b * self.contact_len) / 1000.0;
            let z0 = jsmath::pow(jsmath::max(0.0, pk) / (so.kc / b + so.kphi), 1.0 / so.n);
            let zt = jsmath::min(p.hull.clear + 0.25, z0 * (1.0 + 1.2 * self.slip_f[s]));
            let rate = if zt > self.sink[s] { 0.25 } else { 0.05 };
            self.sink[s] += clamp(zt - self.sink[s], -rate * dt, rate * dt);
            resist[s] = b * (so.kc / b + so.kphi) * 1000.0 * jsmath::pow(self.sink[s], so.n + 1.0) / (so.n + 1.0);
        }
        // ---- 4. drivetrain
        let rr = tr.sprocket_r;
        self.side_d = [0.0; 2];
        self.side_f0 = [0.0; 2];
        for i in 0..n_act {
            let a = self.act[i];
            if a.kind != Kind::Track {
                continue;
            }
            let side = a.side as usize;
            let om = self.spr[side] * (if self.dmg.thrown[side] { 0.0 } else { 1.0 });
            let mut u = self.point_vel(&a.p);
            u[0] += a.t[0] * rr * om;
            u[1] += a.t[1] * rr * om;
            u[2] += a.t[2] * rr * om;
            let relax = (rr * om).abs() / a.xp + 0.0;
            let (fc, dfdu) = self.shear(a.c, &a.n, &u, relax, a.tau_max, a.k, a.damp, dt, false);
            let ft = fc[0] * a.t[0] + fc[1] * a.t[1] + fc[2] * a.t[2];
            self.side_f0[side] += ft * rr;
            let tl = a.t[0] * a.t[0] + a.t[1] * a.t[1] + a.t[2] * a.t[2];
            self.side_d[side] += rr * rr * dfdu * tl;
        }
        self.drivetrain(dt, &resist);
        // ---- 5. final shear forces with the new sprocket speeds -> hull
        self.side_lat = [0.0; 2];
        let mut slip_num = [0.0; 2];
        let mut slip_den = [0.0; 2];
        let pos = self.pos;
        for i in 0..n_act {
            let a = self.act[i];
            let fcn = [a.n[0] * a.big_n, a.n[1] * a.big_n, a.n[2] * a.big_n];
            add_f(&mut f, &mut tq, &pos, &a.p, &fcn);
            let mut u = self.point_vel(&a.p);
            let relax;
            if a.kind == Kind::Track {
                let side = a.side as usize;
                let om = self.spr[side] * (if self.dmg.thrown[side] { 0.0 } else { 1.0 });
                u[0] += a.t[0] * rr * om;
                u[1] += a.t[1] * rr * om;
                u[2] += a.t[2] * rr * om;
                relax = (rr * om).abs() / a.xp;
                slip_num[side] += (u[0] * a.t[0] + u[1] * a.t[1] + u[2] * a.t[2]).abs() * a.big_n;
                slip_den[side] += jsmath::max(0.3, (rr * om).abs()) * a.big_n;
            } else if a.kind == Kind::Wheel {
                let (tx, ty, tz) = (a.t[0], a.t[1], a.t[2]);
                let ut = u[0] * tx + u[1] * ty + u[2] * tz;
                u[0] -= tx * ut;
                u[1] -= ty * ut;
                u[2] -= tz * ut;
                relax = 2.0;
            } else {
                relax = 0.5;
            }
            let (fc, _) = self.shear(a.c, &a.n, &u, relax, a.tau_max, a.k, a.damp, dt, true);
            add_f(&mut f, &mut tq, &pos, &a.p, &fc);
            if a.side >= 0 {
                let dw = self.dw3(1.0, 0.0, 0.0);
                self.side_lat[a.side as usize] += fc[0] * dw[0] + fc[1] * dw[1] + fc[2] * dw[2];
            }
        }
        for s in 0..2 {
            self.slip[s] = if slip_den[s] > 0.0 { slip_num[s] / slip_den[s] } else { 0.0 };
        }
        self.hull_load = hull_n;
        // ---- 6. motion resistance
        let dw = self.dw3(0.0, 0.0, -1.0);
        let vf = self.vel[0] * dw[0] + self.vel[1] * dw[1] + self.vel[2] * dw[2];
        for s in 0..2 {
            let so = self.soils[self.soil[s]];
            let rt = resist[s] + so.roll * self.side_n[s];
            let fr = -rt * vf / (vf.abs() + 0.15);
            let pw = self.tw3(if s == 1 { b2 } else { -b2 }, 0.0, 0.0);
            add_f(&mut f, &mut tq, &pos, &pw, &[dw[0] * fr, dw[1] * fr, dw[2] * fr]);
        }
        let vm = jsmath::hypot3(self.vel[0], self.vel[1], self.vel[2]);
        if vm > 0.1 {
            let cda = match p.aero_cda {
                Some(x) if x != 0.0 && !x.is_nan() => x,
                _ => 8.0,
            };
            let k = -0.5 * RHO_A * cda * vm;
            f[0] += k * self.vel[0];
            f[1] += k * self.vel[1];
            f[2] += k * self.vel[2];
        }
        // ---- 7. water
        self.water(dt, env, &mut f, &mut tq);
        // ---- 8. integrate the rigid body
        let im = 1.0 / self.mass;
        self.vel[0] += f[0] * im * dt;
        self.vel[1] += f[1] * im * dt;
        self.vel[2] += f[2] * im * dt;
        self.pos[0] += self.vel[0] * dt;
        self.pos[1] += self.vel[1] * dt;
        self.pos[2] += self.vel[2] * dt;
        let tb0 = r[0] * tq[0] + r[3] * tq[1] + r[6] * tq[2];
        let tb1 = r[1] * tq[0] + r[4] * tq[1] + r[7] * tq[2];
        let tb2 = r[2] * tq[0] + r[5] * tq[1] + r[8] * tq[2];
        let [ix, iy, iz] = self.i;
        let w = &mut self.w;
        let g0 = (iy - iz) * w[1] * w[2];
        let g1 = (iz - ix) * w[2] * w[0];
        let g2 = (ix - iy) * w[0] * w[1];
        w[0] += (tb0 + g0) / ix * dt;
        w[1] += (tb1 + g1) / iy * dt;
        w[2] += (tb2 + g2) / iz * dt;
        let q = self.q;
        let (hx, hy, hz) = (w[0] * dt * 0.5, w[1] * dt * 0.5, w[2] * dt * 0.5);
        let qx = q.x + (q.w * hx + q.y * hz - q.z * hy);
        let qy = q.y + (q.w * hy + q.z * hx - q.x * hz);
        let qz = q.z + (q.w * hz + q.x * hy - q.y * hx);
        let qw = q.w - (q.x * hx + q.y * hy + q.z * hz);
        let qn = 1.0 / jsmath::hypot4(qx, qy, qz, qw);
        self.q = Quat { x: qx * qn, y: qy * qn, z: qz * qn, w: qw * qn };
        // ---- 9. state checks
        let st = &mut self.state;
        if r[4] < 0.35 {
            st.roll_t += dt;
            if st.roll_t > 1.5 && !st.rolled {
                st.rolled = true;
                self.events.push(TEvent::new("rollover"));
            }
        } else {
            st.roll_t = 0.0;
            if r[4] > 0.7 {
                st.rolled = false;
            }
        }
        let total_n = self.side_n[0] + self.side_n[1] + hull_n;
        let st = &mut self.state;
        if total_n > 0.0 && hull_n > 0.5 * total_n && vm < 1.0 {
            st.bel_t += dt;
            if st.bel_t > 2.0 && !st.bellied {
                st.bellied = true;
                self.events.push(TEvent::new("bellied"));
            }
        } else {
            st.bel_t = 0.0;
            st.bellied = false;
        }
        let sp = vf.abs();
        for s in 0..2 {
            if self.dmg.thrown[s] {
                continue;
            }
            let lat = self.side_lat[s].abs();
            let lim = or_(p.throw_lat, 0.55) * jsmath::max(1.0, self.side_n[s]);
            if sp > or_(p.throw_speed, 6.0) && lat > lim {
                self.state.throw_t[s] += dt;
            } else {
                self.state.throw_t[s] = jsmath::max(0.0, self.state.throw_t[s] - dt * 0.5);
            }
            if self.state.throw_t[s] > or_(p.throw_time, 0.6) {
                self.dmg.thrown[s] = true;
                self.events.push(TEvent::with("thrown", vec![("side", EvVal::Num(s as f64))]));
            }
        }
        self.t += dt;
        let _ = side_cnt;
    }

    // ---------------------------------------------------------------------------------------------- drivetrain
    fn drivetrain(&mut self, dt: f64, _resist: &[f64; 2]) {
        let p = self.p.clone();
        let e = &p.engine;
        let x = &p.trans;
        let r = p.track.sprocket_r;
        let mut want: &'static str = self.ctl.range;
        if x.range(want).is_none() && want != "N" {
            want = "N";
        }
        if x.auto.is_some() && x.range(want).and_then(|r| r.auto).is_some() {
            want = self.auto_shift(want);
        }
        if want != self.range && x.range(want).is_some() {
            let wm = (self.spr[0] + self.spr[1]) / 2.0;
            let tw = wm * self.range_ratio(want);
            if tw * RPM > e.cutoff * 1.05 || tw * RPM < -e.cutoff * 0.3 {
                want = self.range;
            }
        }
        if want != self.range {
            self.range = want;
            self.shift_t = 0.0;
        }
        self.shift_t += dt;
        let in_gear = self.range != "N" && self.dmg.trans > 0.05;
        let g = if in_gear { self.range_ratio(self.range) } else { 0.0 };
        // ---- engine
        let rpm = self.eng.w * RPM;
        let gov = e.gov * (if self.eng.flooded { 0.0 } else { 1.0 });
        if self.eng.running {
            if !self.ctl.fuel_on || self.eng.fuel <= 0.0 || self.eng.flooded || self.dmg.engine <= 0.0 {
                self.eng.running = false;
                let why = if self.eng.flooded {
                    "flooded"
                } else if self.eng.fuel <= 0.0 {
                    "fuel"
                } else if self.dmg.engine <= 0.0 {
                    "damage"
                } else {
                    "off"
                };
                self.events.push(TEvent::with("stall", vec![("why", EvVal::Str(why.into()))]));
            } else if rpm < e.stall_rpm && !gt0(self.eng.grace) {
                self.eng.running = false;
                self.events.push(TEvent::with("stall", vec![("why", EvVal::Str("lugged".into()))]));
            }
        } else if self.ctl.starter
            && self.ctl.fuel_on
            && self.eng.fuel > 0.0
            && !self.eng.flooded
            && self.dmg.engine > 0.0
            && rpm > e.light_rpm
        {
            self.eng.crank += dt;
            if self.eng.crank > e.crank_t.unwrap_or(1.5) {
                self.eng.running = true;
                self.eng.crank = 0.0;
                self.eng.grace = 1.5;
                self.events.push(TEvent::new("start"));
            }
        } else if !self.eng.running {
            self.eng.crank = 0.0;
        }
        if self.eng.grace > 0.0 {
            self.eng.grace -= dt;
        }
        let w_set = (e.idle + clamp(self.ctl.throttle, 0.0, 1.0) * (gov - e.idle)) / RPM;
        let tmax = interp(&e.curve, rpm) * (0.35 + 0.65 * self.dmg.engine);
        let mut t_cmd = if self.eng.running { clamp(e.kgov * (w_set - self.eng.w), 0.0, tmax) } else { 0.0 };
        if self.eng.running && rpm > e.cutoff {
            t_cmd = 0.0;
        }
        self.eng.inj += (t_cmd - self.eng.inj) * jsmath::min(1.0, dt / e.tau);
        let starter_t = if self.ctl.starter && !self.eng.running {
            e.starter * clamp(1.0 - rpm / e.starter_rpm, 0.0, 1.0)
        } else {
            0.0
        };
        let [tp, tt, sr, trr] = self.converter(self.eng.w, self.turb);
        self.out.conv_sr = sr;
        self.out.conv_tr = trr;
        let tfric = e.friction[0] + e.friction[1] * rpm / 1000.0;
        let mut tb = [0.0; 4];
        tb[0] = self.eng.inj + starter_t
            - tfric
                * sgn(self.eng.w)
                * jsmath::min(1.0, self.eng.w.abs() / 5.0)
                * clamp(1.0 - self.eng.inj / jsmath::max(1.0, tmax), 0.0, 1.0)
            - tp;
        tb[1] = tt - x.turb_drag * self.turb;
        // ---- sprockets
        let v_kmh = (r * (self.spr[0] + self.spr[1]) / 2.0).abs() * KMH;
        let ib = [e.j, x.j_turbine, p.track.j_sprocket, p.track.j_sprocket];
        let mut ie = [0.0; 4];
        for s in 0..2 {
            let om = self.spr[s];
            let thrown = self.dmg.thrown[s];
            let win = (self.load[s] + 1e3) / 1000.0 / G0;
            let rin = win * (222.0 + 3.0 * v_kmh) * p.track.internal;
            tb[2 + s] =
                (if thrown { 0.0 } else { self.side_f0[s] }) - rin * r * jsmath::tanh(om / 0.4) - self.water_trq[s];
            ie[2 + s] = ib[2 + s] + (if thrown { 0.0 } else { self.side_d[s] }) * dt;
        }
        ie[0] = ib[0];
        ie[1] = ib[1];
        let mut wv = [
            self.eng.w + dt * tb[0] / ie[0],
            self.turb + dt * tb[1] / ie[1],
            self.spr[0] + dt * tb[2] / ie[2],
            self.spr[1] + dt * tb[3] / ie[3],
        ];
        // ---- constraints
        let mut nc = 0usize;
        let cons = &mut self.cons;
        let mut con = |j0: f64, j1: f64, j2: f64, j3: f64, cap: f64| {
            let c = &mut cons[nc];
            nc += 1;
            c.j = [j0, j1, j2, j3];
            c.lo = -cap * dt;
            c.hi = cap * dt;
            c.lam = 0.0;
            c.bias = 0.0;
        };
        let st = clamp(self.ctl.steer, -1.0, 1.0) * self.dmg.steer;
        let ast = st.abs();
        let ss = sgn(st);
        let cap_r = x.clutch_cap
            * clamp(self.shift_t / x.shift_t, 0.02, 1.0)
            * (if self.dmg.trans > 0.4 { 1.0 } else { self.dmg.trans * 2.5 });
        if in_gear {
            con(0.0, -1.0, g / 2.0, g / 2.0, cap_r);
        }
        let lock_cap = x.lockup.as_ref().map_or(f64::NAN, |lu| lu.cap);
        match &x.lockup {
            Some(lu) if in_gear && lu.ranges.contains(&self.range) => {
                let trpm = self.turb * RPM;
                if !self.lockup && trpm > lu.on_rpm && sr > lu.sr && self.ctl.throttle > 0.05 {
                    self.lockup = true;
                } else if self.lockup && (trpm < lu.off_rpm || self.ctl.throttle < 0.02) {
                    self.lockup = false;
                }
            }
            _ => self.lockup = false,
        }
        if self.lockup {
            con(1.0, -1.0, 0.0, 0.0, lock_cap);
        }
        let sx = &x.steer;
        let cap_s = sx.cap;
        if !sx.free_diff {
            if sx.ref_input {
                con(0.0, if in_gear || sx.pivot { -st * sx.k } else { 0.0 }, 1.0, -1.0, cap_s);
            } else {
                let se = st * st.abs();
                con(0.0, 0.0, 1.0 - se * sx.k / 2.0, -1.0 - se * sx.k / 2.0, cap_s);
            }
        }
        let brk = clamp(self.ctl.brake, 0.0, 1.0) * x.brake * self.dmg.brakes;
        let pk = if self.ctl.park { x.brake * 0.8 } else { 0.0 };
        let bs = match sx.brake_steer {
            Some(b) if b != 0.0 && !b.is_nan() => jsmath::max(0.0, ast - b) / (1.0 - b) * x.brake * 0.5,
            _ => 0.0,
        };
        con(0.0, 0.0, 1.0, 0.0, brk + pk + (if ss > 0.0 { 0.0 } else { bs }));
        con(0.0, 0.0, 0.0, 1.0, brk + pk + (if ss > 0.0 { bs } else { 0.0 }));
        for _ in 0..14 {
            for k in 0..nc {
                let c = &mut self.cons[k];
                let j = c.j;
                let (mut jv, mut em) = (0.0, 0.0);
                for b in 0..4 {
                    if j[b] != 0.0 && !j[b].is_nan() {
                        jv += j[b] * wv[b];
                        em += j[b] * j[b] / ie[b];
                    }
                }
                #[allow(clippy::neg_cmp_op_on_partial_ord)]
                if em <= 0.0 {
                    continue;
                }
                let mut dl = -(jv - c.bias) / em;
                let old = c.lam;
                c.lam = clamp(old + dl, c.lo, c.hi);
                dl = c.lam - old;
                if dl != 0.0 && !dl.is_nan() {
                    for b in 0..4 {
                        if j[b] != 0.0 && !j[b].is_nan() {
                            wv[b] += j[b] * dl / ie[b];
                        }
                    }
                }
            }
        }
        if wv[0] < 0.0 {
            wv[0] = 0.0;
        }
        self.eng.w = wv[0];
        self.turb = wv[1];
        self.spr[0] = wv[2];
        self.spr[1] = wv[3];
        for s in 0..2 {
            self.spr_ang[s] += self.spr[s] * dt;
            self.track_pos[s] += self.spr[s] * r * dt;
            self.out.spr_torque[s] = self.side_f0[s];
        }
        let eng = &mut self.eng;
        eng.torque = eng.inj;
        eng.power = eng.inj * eng.w;
        eng.load = if tmax > 0.0 { eng.inj / tmax } else { 0.0 };
        if eng.running {
            eng.fuel = jsmath::max(
                0.0,
                eng.fuel
                    - (e.sfc * (jsmath::max(0.0, eng.power) + e.fan_w * jsmath::pow(eng.w * RPM / e.gov, 3.0))
                        + e.idle_fuel)
                        * dt
                        / or_(e.fuel_dens, 0.84),
            );
        }
        eng.oil_p =
            if eng.running { clamp(eng.w * RPM / e.gov * 1.2, 0.3, 1.0) } else { jsmath::max(0.0, eng.oil_p - dt) };
        eng.temp += ((if eng.running { 82.0 + 20.0 * eng.load } else { 30.0 }) - eng.temp) * dt / 120.0;
    }

    fn auto_shift(&mut self, sel: &'static str) -> &'static str {
        let x = &self.p.trans;
        let max = x.range(sel).unwrap().auto.unwrap() as f64;
        let names = x.auto.as_ref().unwrap();
        let mut g = clamp(self.auto_gear, 1.0, max);
        let tw = (self.spr[0] + self.spr[1]).abs() / 2.0 * self.range_ratio(names[g as usize - 1]) * RPM;
        if tw > x.up_rpm && g < max && self.shift_t > 1.0 {
            g += 1.0;
        } else if g > 1.0 {
            let lower_w = (self.spr[0] + self.spr[1]).abs() / 2.0 * self.range_ratio(names[g as usize - 2]) * RPM;
            if lower_w < x.down_rpm && self.shift_t > 1.0 {
                g -= 1.0;
            }
        }
        self.auto_gear = g;
        names[g as usize - 1]
    }

    // ---------------------------------------------------------------------------------------------- water
    fn water(&mut self, dt: f64, env: &mut dyn TrackEnv, f: &mut [f64; 3], tq: &mut [f64; 3]) {
        let p = self.p.clone();
        let w_p = &p.water;
        self.water_trq = [0.0; 2];
        if !env.has_water() {
            self.water.depth = 0.0;
            self.water.afloat = false;
            return;
        }
        let o = self.origin();
        let wl = env.water(o[0], o[2]);
        let dry = match wl {
            None => true,
            Some(v) => !gt(v, -1e8),
        };
        let wl = wl.unwrap_or(0.0);
        let pos = self.pos;
        let mut add_f3 = |p: &[f64; 3], fx: f64, fy: f64, fz: f64| {
            f[0] += fx;
            f[1] += fy;
            f[2] += fz;
            let (rx, ry, rz) = (p[0] - pos[0], p[1] - pos[1], p[2] - pos[2]);
            tq[0] += ry * fz - rz * fy;
            tq[1] += rz * fx - rx * fz;
            tq[2] += rx * fy - ry * fx;
        };
        if dry {
            self.water.depth = 0.0;
            if self.water.afloat {
                self.events.push(TEvent::with("swimming", vec![("on", EvVal::Bool(false))]));
            }
            self.water.afloat = false;
            self.water.intake_t = jsmath::max(0.0, or0(self.water.intake_t) - dt * 0.5);
            self.drain(dt);
            return;
        }
        self.water.depth = jsmath::max(0.0, wl - o[1]);
        if self.water.depth <= 0.0 {
            if self.water.afloat {
                self.events.push(TEvent::with("swimming", vec![("on", EvVal::Bool(false))]));
            }
            self.water.afloat = false;
            self.water.intake_t = jsmath::max(0.0, or0(self.water.intake_t) - dt * 0.5);
            self.drain(dt);
            return;
        }
        let wat = |env: &mut dyn TrackEnv, x: f64, z: f64| env.water(x, z).unwrap_or(0.0);
        let (mut buoy, mut sub_vol_tot) = (0.0, 0.0);
        let ncols = p.hull.cols.len() as f64;
        for col in &p.hull.cols {
            let pb = self.tw3(col.x, col.y0, col.z);
            let yb = pb[1];
            let pt = self.tw3(col.x, col.y1, col.z);
            let yt = pt[1];
            let wlc = wat(env, pb[0], pb[2]);
            let hgt = col.y1 - col.y0;
            let sub = clamp((wlc - yb) / jsmath::max(0.05, yt - yb), 0.0, 1.0);
            if sub <= 0.0 {
                continue;
            }
            let vol = 4.0 * col.ax * col.az * hgt * sub + self.col_vol_below * clamp((wlc - yb + 0.3) / 0.3, 0.0, 1.0);
            sub_vol_tot += vol;
            let fb = RHO_W * G0 * vol;
            buoy += fb;
            let cp = [
                pb[0] + (pt[0] - pb[0]) * sub * 0.5,
                pb[1] + (pt[1] - pb[1]) * sub * 0.5,
                pb[2] + (pt[2] - pb[2]) * sub * 0.5,
            ];
            add_f3(&cp, 0.0, fb, 0.0);
            let u = self.point_vel(&cp);
            let fw = w_p.cd_v * 0.5 * RHO_W * 4.0 * col.ax * col.az;
            let dw = self.dw3(0.0, 0.0, -1.0);
            let tw = self.dw3(1.0, 0.0, 0.0);
            let uf = u[0] * dw[0] + u[2] * dw[2];
            let us = u[0] * tw[0] + u[2] * tw[2];
            let sub_h = hgt * sub;
            let kf = -0.5 * RHO_W * w_p.cd_x * (w_p.front_w * 2.0 / ncols) * sub_h * uf.abs() * uf;
            let ks = -0.5 * RHO_W * w_p.cd_y * col.az * sub_h * us.abs() * us;
            add_f3(&cp, dw[0] * kf + tw[0] * ks, -fw * u[1].abs() * u[1], dw[2] * kf + tw[2] * ks);
        }
        if w_p.vane && self.water.vane {
            let pv = self.tw3(0.0, w_p.vane_y, w_p.vane_z);
            let sub = clamp((wat(env, pv[0], pv[2]) - pv[1]) / 0.6 + 0.5, 0.0, 1.0);
            if sub > 0.0 {
                let fb = RHO_W * G0 * w_p.vane_vol * sub;
                buoy += fb;
                add_f3(&pv, 0.0, fb, 0.0);
            }
        }
        let track_w = (self.load[0] + self.load[1]) / (self.mass * G0);
        let afloat = if self.water.afloat { track_w < 0.15 } else { buoy > 0.9 * self.mass * G0 && track_w < 0.04 };
        if afloat != self.water.afloat {
            self.water.afloat = afloat;
            self.events.push(TEvent::with("swimming", vec![("on", EvVal::Bool(afloat))]));
        }
        if w_p.track_ca != 0.0 && !w_p.track_ca.is_nan() {
            let dw = self.dw3(0.0, 0.0, -1.0);
            let vfw = self.vel[0] * dw[0] + self.vel[2] * dw[2];
            let wet = clamp(self.water.depth / (p.hull.clear + 0.4), 0.0, 1.0);
            for s in 0..2 {
                if self.dmg.thrown[s] {
                    continue;
                }
                let vt = self.spr[s] * p.track.sprocket_r;
                let du = vt - vfw;
                let thrust = 0.5 * RHO_W * w_p.track_ca * wet * du * du.abs();
                let pw = self.tw3(if s == 1 { self.b2 } else { -self.b2 }, 0.2, 0.0);
                add_f3(&pw, dw[0] * thrust, 0.0, dw[2] * thrust);
                self.water_trq[s] =
                    thrust * p.track.sprocket_r + w_p.track_loss * wet * vt * vt.abs() * p.track.sprocket_r;
            }
        }
        let pi = self.tw3(0.0, p.hull.intake_y, p.hull.intake_z);
        let under = wat(env, pi[0], pi[2]) - pi[1];
        let intake_t = or_(w_p.intake_t, 0.8);
        self.water.intake_t = clamp(
            or0(self.water.intake_t) + (if under > 0.0 { dt * jsmath::min(3.0, 0.5 + under / 0.1) } else { -dt * 0.5 }),
            0.0,
            2.0 * intake_t,
        );
        if !self.eng.flooded && self.water.intake_t > intake_t {
            self.eng.flooded = true;
            self.events.push(TEvent::with("flooded", vec![("where", EvVal::Str("engine".into()))]));
        }
        let swimmer = w_p.swims;
        let ready = swimmer && (!w_p.vane || self.water.vane);
        let mut leak = 0.0;
        let pd = self.tw3(0.0, p.hull.deck_y, p.hull.deck_z);
        let over = wat(env, pd[0], pd[2]) - pd[1];
        if over > 0.0 {
            leak += (if ready { w_p.leak_over * 0.25 } else { w_p.leak_over }) * jsmath::min(1.0, over / 0.3);
        }
        if sub_vol_tot > 0.0 {
            leak += if swimmer { w_p.leak } else { w_p.leak_ford };
        }
        let xl = self.water.extra_leak;
        if xl != 0.0 && !xl.is_nan() && self.water.depth > 0.6 {
            leak += xl;
        }
        let pump = if self.water.pumps && self.water.inside > 0.0 { w_p.pump } else { 0.0 };
        self.water.ingress = leak;
        self.water.bilge = pump;
        self.water.inside = clamp(self.water.inside + (leak - pump) * dt, 0.0, or_(w_p.max_inside, 20.0));
        let flood_crew = or_(w_p.flood_crew, 2.0);
        if self.water.inside > flood_crew && !self.water.crew_flood {
            self.water.crew_flood = true;
            self.events.push(TEvent::with("flooded", vec![("where", EvVal::Str("crew".into()))]));
        }
        if self.water.afloat && self.water.inside > 0.3 && leak > pump && !self.water.sink_warn {
            self.water.sink_warn = true;
            self.events.push(TEvent::new("sinking"));
        }
        if self.water.inside < 0.5 * flood_crew {
            self.water.crew_flood = false;
        }
        if self.water.inside < 0.05 {
            self.water.sink_warn = false;
        }
    }
    /// `sim.water.drain(dt)`.
    fn drain(&mut self, dt: f64) {
        let w = &mut self.water;
        if w.inside > 0.0 {
            let pump = if w.pumps { or_(Some(self.p.water.pump), 0.01) } else { 0.002 };
            w.inside = jsmath::max(0.0, w.inside - pump * dt - 0.004 * dt);
        }
    }

    // ---------------------------------------------------------------------------------------------- public step
    /// `sim.step(dt, env)`: the events of this call.
    pub fn step(&mut self, dt: f64, env: &mut dyn TrackEnv) -> &[TEvent] {
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        if !(dt > 0.0) {
            self.events.clear();
            return &self.events;
        }
        self.events.clear();
        self.mass = self.p.mass
            + self.payload
            + self.water.inside * RHO_W
            + (self.eng.fuel - self.p.fuel_l.unwrap_or(1000.0)) * 0.84;
        let dt = jsmath::min(dt, 0.1);
        let n = jsmath::max(1.0, jsmath::round(dt / self.h));
        let h = dt / n;
        let mut i = 0.0;
        while i < n {
            self.substep(h, env);
            i += 1.0;
        }
        self.r = quat_to_mat(&self.q);
        let r = self.r;
        let (fx, fy, fz) = (-r[2], -r[5], -r[8]);
        self.out.fwd = self.vel[0] * fx + self.vel[1] * fy + self.vel[2] * fz;
        self.out.speed = jsmath::hypot3(self.vel[0], self.vel[1], self.vel[2]);
        self.out.yaw_rate = r[3] * self.w[0] + r[4] * self.w[1] + r[5] * self.w[2];
        let (h_, p_, r_) = self.attitude();
        self.out.heading = h_;
        self.out.pitch = p_;
        self.out.roll = r_;
        &self.events
    }

    /// `sim.impulse(p, J)`: an impulse (N s, world) at a world point.
    pub fn impulse(&mut self, p: &[f64; 3], j: &[f64; 3]) {
        self.r = quat_to_mat(&self.q);
        let r = self.r;
        self.vel[0] += j[0] / self.mass;
        self.vel[1] += j[1] / self.mass;
        self.vel[2] += j[2] / self.mass;
        let (rx, ry, rz) = (p[0] - self.pos[0], p[1] - self.pos[1], p[2] - self.pos[2]);
        let (tx, ty, tz) = (ry * j[2] - rz * j[1], rz * j[0] - rx * j[2], rx * j[1] - ry * j[0]);
        self.w[0] += (r[0] * tx + r[3] * ty + r[6] * tz) / self.i[0];
        self.w[1] += (r[1] * tx + r[4] * ty + r[7] * tz) / self.i[1];
        self.w[2] += (r[2] * tx + r[5] * ty + r[8] * tz) / self.i[2];
    }

    /// `sim.wheelTravel(side, i)`.
    pub fn wheel_travel(&self, side: usize, i: usize) -> f64 {
        self.wheels[side][i].s
    }
}

/// `x > 0` (false for NaN), written as a call so `!(x > 0)` keeps its JS shape.
#[inline]
fn gt0(x: f64) -> bool {
    x > 0.0
}
#[inline]
fn gt(x: f64, y: f64) -> bool {
    x > y
}
/// JS `x || d` for an optional number.
#[inline]
fn or_(x: Option<f64>, d: f64) -> f64 {
    match x {
        Some(v) if v != 0.0 && !v.is_nan() => v,
        _ => d,
    }
}
/// JS `x || 0`.
#[inline]
fn or0(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 0.0 } else { x }
}

/// trackfm.js `flatEnv(o)`: a flat plane with one soil, optional water.
pub struct FlatEnv {
    pub h: f64,
    pub soil: usize,
    pub water: Option<f64>,
}
impl TrackEnv for FlatEnv {
    fn height(&mut self, _x: f64, _z: f64) -> f64 {
        self.h
    }
    fn surface(&mut self, _x: f64, _z: f64) -> usize {
        self.soil
    }
    fn has_water(&self) -> bool {
        self.water.is_some()
    }
    fn water(&mut self, _x: f64, _z: f64) -> Option<f64> {
        self.water
    }
}
