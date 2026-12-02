//! units/runaway/strider.js: the RW-1 STRIDER, a balancing biped. The CoM is a variable-height linear inverted
//! pendulum over a centre of pressure held inside the support polygon; footholds are placed by DCM ("capture point")
//! stepping with timing adaptation; falls are a rigid pendulum about the support edge, then lying, then a mechanical
//! get-up. Hits come through the hit-info contract (hit.rs). The mesh pose (`S.pose()`) is ported too: hits resolve
//! their body part from it and the weapon's muzzle comes out of it.
//!
//! The one die (`Math.random`) is the body part of a hit with a point but no part on a machine that is down: it comes
//! from the caller's [`Dice`].

use ngc_core::jsmath::{asin, atan2, cos, exp, hypot2, hypot3, max, min, sin, tan};

use super::hit::{HitIn, machine_damage, normalize_hit, resolve_part};
use super::{Ground, cosh, sinh};
use crate::dice::Dice;

const PI: f64 = std::f64::consts::PI;

/// `STRIDER`: the machine's numbers (DESIGN values, INFERRED).
pub mod spec {
    pub const G: f64 = 9.81;
    pub const MASS: f64 = 150.0;
    pub const I_TORSO: f64 = 14.0;
    pub const H: f64 = 2.2;
    pub const PELVIS_H: f64 = 1.2;
    pub const COM_UP: f64 = 0.2;
    pub const HIP_HALF: f64 = 0.13;
    pub const THIGH: f64 = 0.52;
    pub const SHIN: f64 = 0.58;
    pub const HOCK_UP: f64 = 0.4;
    pub const HOCK_BACK: f64 = 0.17;
    pub const FOOT_L: f64 = 0.30;
    pub const FOOT_W: f64 = 0.14;
    pub const FOOT_FWD: f64 = 0.04;
    pub const STEP_W: f64 = 0.26;
    pub const WALK: f64 = 1.6;
    pub const RUN: f64 = 4.6;
    pub const HZ: f64 = 240.0;
    pub const ACC: f64 = 3.2;
    pub const SWING_V: f64 = 11.0;
    pub const A_LAT: f64 = 1.6;
    pub const T_WALK: f64 = 0.56;
    pub const T_RUN: f64 = 0.27;
    pub const T_MIN: f64 = 0.19;
    pub const CLEAR_WALK: f64 = 0.12;
    pub const CLEAR_RUN: f64 = 0.22;
    pub const TURN: f64 = 3.0;
    pub const TURN_STAND: f64 = 4.5;
    pub const AIM_RATE: f64 = 7.0;
    pub const AIM_LIMIT: f64 = 1.25;
    pub const LEAN_K: f64 = 160.0;
    pub const LEAN_D: f64 = 22.0;
    pub const CROUCH: f64 = 0.3;
    pub const GETUP_T: f64 = 1.9;
    pub const DOWN_T: f64 = 1.1;
}
use spec as S_;

/// The body parts, in `PARTS` order: head, thorax, stomach, armL, armR, legL, legR, weapon.
pub const ARMOUR: [f64; 8] = [4.0, 10.0, 8.0, 5.0, 5.0, 8.0, 8.0, 4.0];
pub const HP: [f64; 8] = [18.0, 60.0, 40.0, 22.0, 22.0, 34.0, 34.0, 14.0];
pub const HEAD: usize = 0;
pub const THORAX: usize = 1;
pub const STOMACH: usize = 2;
pub const ARM_L: usize = 3;
pub const ARM_R: usize = 4;
pub const LEG_L: usize = 5;
pub const LEG_R: usize = 6;
pub const WEAPON: usize = 7;
pub const PART_NAMES: [&str; 8] = super::hit::PARTS;
/// A part's index from its name (`None`: not a STRIDER part).
pub fn part_index(name: &str) -> Option<usize> {
    PART_NAMES.iter().position(|p| *p == name)
}

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
fn sstep(x: f64) -> f64 {
    let x = clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// `angDiff(a, b)`: b - a wrapped to (-pi, pi].
pub fn ang_diff(a: f64, b: f64) -> f64 {
    let mut d = (b - a) % (2.0 * PI);
    if d > PI {
        d -= 2.0 * PI;
    }
    if d < -PI {
        d += 2.0 * PI;
    }
    d
}
pub fn fwd_of(yaw: f64) -> [f64; 2] {
    [-sin(yaw), -cos(yaw)]
}
pub fn left_of(yaw: f64) -> [f64; 2] {
    [-cos(yaw), sin(yaw)]
}
#[inline]
fn or(x: f64, d: f64) -> f64 {
    if x != 0.0 && !x.is_nan() { x } else { d }
}

/// `terrainNormal(env, x, z, e = 0.25)`: the world's normal, else central differences.
pub fn terrain_normal(env: &dyn Ground, x: f64, z: f64) -> [f64; 3] {
    if let Some(n) = env.normal(x, z) {
        return n;
    }
    let e = 0.25;
    let hx = env.height(x + e, z) - env.height(x - e, z);
    let hz = env.height(x, z + e) - env.height(x, z - e);
    let nx = -hx / (2.0 * e);
    let nz = -hz / (2.0 * e);
    let l = hypot3(nx, 1.0, nz);
    [nx / l, 1.0 / l, nz / l]
}

/// `ik2(a, t, l1, l2, hint)`: the middle joint, the (clamped) end and the stretch.
pub fn ik2(a: [f64; 3], t: [f64; 3], l1: f64, l2: f64, hint: [f64; 3]) -> ([f64; 3], [f64; 3], f64) {
    let (dx, dy, dz) = (t[0] - a[0], t[1] - a[1], t[2] - a[2]);
    let d0 = or(hypot3(dx, dy, dz), 1e-6);
    let dmax = (l1 + l2) * 0.9995;
    let dmin = (l1 - l2).abs() + 1e-3;
    let d = clamp(d0, dmin, dmax);
    let (ux, uy, uz) = (dx / d0, dy / d0, dz / d0);
    let hd = hint[0] * ux + hint[1] * uy + hint[2] * uz;
    let (mut nx, mut ny, mut nz) = (hint[0] - hd * ux, hint[1] - hd * uy, hint[2] - hd * uz);
    let nl = or(hypot3(nx, ny, nz), 1.0);
    nx /= nl;
    ny /= nl;
    nz /= nl;
    let ca = clamp((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d), -1.0, 1.0);
    let sa = (1.0 - ca * ca).sqrt();
    let mid = [a[0] + l1 * (ca * ux + sa * nx), a[1] + l1 * (ca * uy + sa * ny), a[2] + l1 * (ca * uz + sa * nz)];
    let end = [a[0] + ux * d, a[1] + uy * d, a[2] + uz * d];
    (mid, end, d0 / (l1 + l2))
}

fn pad_corners(f: &Foot, out: &mut Vec<[f64; 2]>) {
    let [fx, fz] = fwd_of(f.yaw);
    let [lx, lz] = left_of(f.yaw);
    let (cx, cz) = (f.x + fx * S_::FOOT_FWD, f.z + fz * S_::FOOT_FWD);
    for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
        out.push([
            cx + fx * a * S_::FOOT_L / 2.0 + lx * b * S_::FOOT_W / 2.0,
            cz + fz * a * S_::FOOT_L / 2.0 + lz * b * S_::FOOT_W / 2.0,
        ]);
    }
}
/// `hull(pts)`: monotone chain, counter-clockwise. (The comparator is consistent: a stable sort gives V8's order.)
fn hull(pts: &mut [[f64; 2]]) -> Vec<[f64; 2]> {
    pts.sort_by(|a, b| {
        let d = a[0] - b[0];
        let d = if d != 0.0 && !d.is_nan() { d } else { a[1] - b[1] };
        if d < 0.0 {
            std::cmp::Ordering::Less
        } else if d > 0.0 {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
    let cr = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lo: Vec<[f64; 2]> = Vec::new();
    let mut up: Vec<[f64; 2]> = Vec::new();
    for &p in pts.iter() {
        while lo.len() >= 2 && cr(lo[lo.len() - 2], lo[lo.len() - 1], p) <= 0.0 {
            lo.pop();
        }
        lo.push(p);
    }
    for &p in pts.iter().rev() {
        while up.len() >= 2 && cr(up[up.len() - 2], up[up.len() - 1], p) <= 0.0 {
            up.pop();
        }
        up.push(p);
    }
    up.pop();
    lo.pop();
    lo.extend(up);
    lo
}
/// `clampToPoly(poly, x, z)`: (x, z, inside, distance outside).
pub fn clamp_to_poly(poly: &[[f64; 2]], x: f64, z: f64) -> (f64, f64, bool, f64) {
    let mut inside = true;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (b[0] - a[0]) * (z - a[1]) - (b[1] - a[1]) * (x - a[0]) < 0.0 {
            inside = false;
            break;
        }
    }
    if inside {
        return (x, z, true, 0.0);
    }
    let (mut bx, mut bz, mut bd) = (x, z, 1e9);
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
        let l2 = or(ex * ex + ez * ez, 1e-9);
        let t = clamp(((x - a[0]) * ex + (z - a[1]) * ez) / l2, 0.0, 1.0);
        let (px, pz) = (a[0] + ex * t, a[1] + ez * t);
        let d = hypot2(x - px, z - pz);
        if d < bd {
            bd = d;
            bx = px;
            bz = pz;
        }
    }
    (bx, bz, false, bd)
}

/// A swing in progress (`f.sw`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    pub x0: f64,
    pub y0: f64,
    pub z0: f64,
    pub yaw0: f64,
    pub tx: f64,
    pub tz: f64,
    pub lock: bool,
}

/// A foot (`S.feet[i]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    pub i: usize,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub n: [f64; 3],
    pub stance: bool,
    pub lift: f64,
    pub sw: Option<Swing>,
    pub glitch: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Stand,
    Walk,
    Fall,
    Down,
    Getup,
    Dead,
    Disabled,
}
impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Stand => "stand",
            Mode::Walk => "walk",
            Mode::Fall => "fall",
            Mode::Down => "down",
            Mode::Getup => "getup",
            Mode::Dead => "dead",
            Mode::Disabled => "disabled",
        }
    }
    pub fn parse(s: &str) -> Mode {
        match s {
            "walk" => Mode::Walk,
            "fall" => Mode::Fall,
            "down" => Mode::Down,
            "getup" => Mode::Getup,
            "dead" => Mode::Dead,
            "disabled" => Mode::Disabled,
            _ => Mode::Stand,
        }
    }
}

/// A fall (`S.fall`): the pendulum about the pivot, then the get-up's pendulum.
#[derive(Clone, Debug, PartialEq)]
pub struct Fall {
    pub px: f64,
    pub py: f64,
    pub pz: f64,
    pub dir: [f64; 2],
    pub l: f64,
    pub l0: f64,
    pub th: f64,
    pub thd: f64,
    pub why: String,
    pub yaw: f64,
    pub settle: f64,
    pub impact: bool,
    pub fwd_dot: f64,
    /// `F.th0` / `F.Lg` (set when the get-up starts)
    pub th0: Option<f64>,
    pub lg: f64,
}

/// `S.prep`: the weight shift before the first step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prep {
    pub st: usize,
    pub t: f64,
    /// `dx` / `dz` (undefined until the CoP servo sets them: NaN)
    pub dx: f64,
    pub dz: f64,
}

/// The machine's events (`{ e: ... }`).
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Fall { why: String },
    Impact { x: f64, y: f64, z: f64, v: f64 },
    Disabled,
    Getup,
    Up,
    Step { foot: usize, x: f64, y: f64, z: f64, v: f64, run: f64, stumble: f64 },
    Blind,
    Disarmed,
    Destroyed,
    Hit { part: usize, dmg: f64, pen: bool },
}

/// `cmd`: the desired ground velocity, crouch, aim (a point, or a yaw / pitch), the look and face yaws, run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cmd {
    pub vx: f64,
    pub vz: f64,
    pub crouch: f64,
    pub aim: Option<[f64; 3]>,
    pub aim_yaw: Option<f64>,
    pub aim_pitch: f64,
    pub look: Option<f64>,
    pub face: Option<f64>,
    pub run: bool,
}

/// The bench's statistics (`S.stats`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub max_stretch: f64,
    pub min_foot_clear: f64,
    /// `legStop` (undefined until the strut first stops the body)
    pub leg_stop: Option<f64>,
}

/// `S.glitch`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glitch {
    pub gyro: f64,
    pub arms: f64,
}

/// `createStrider()`: the machine's state.
#[derive(Clone, Debug, PartialEq)]
pub struct Strider {
    pub id: u64,
    pub c: [f64; 3],
    pub v: [f64; 3],
    pub yaw: f64,
    pub aim_yaw: f64,
    pub aim_pitch: f64,
    pub head_yaw: f64,
    pub head_pitch: f64,
    pub lean: [f64; 2],
    pub lean_v: [f64; 2],
    pub feet: [Foot; 2],
    /// -1 double support, else the stance foot
    pub stance: i32,
    pub v_i: [f64; 2],
    pub t: f64,
    pub big_t: f64,
    pub v_ref: [f64; 2],
    pub cop: [f64; 3],
    pub xi: [f64; 2],
    pub omega: f64,
    pub mode: Mode,
    pub stumble: f64,
    pub fall: Option<Fall>,
    pub getup: f64,
    pub down_t: f64,
    pub hp: [f64; 8],
    pub dmg_taken: f64,
    pub glitch: Glitch,
    pub blind: bool,
    pub armed: bool,
    pub alive: bool,
    pub crouch: f64,
    pub run: f64,
    pub speed: f64,
    pub servo: f64,
    pub events: Vec<Event>,
    pub time: f64,
    pub step_count: u64,
    pub falls: u64,
    pub body_h: f64,
    pub stats: Stats,
    pub prep: Option<Prep>,
    /// `S.plan` (set by the first step)
    pub plan: Option<[f64; 2]>,
    pub dev: Option<f64>,
    /// `S.slope` (`|| 0`: undefined reads as 0)
    pub slope: Option<f64>,
    /// `S.stepT0`, `S.stepC`, `S.vRefStep` (undefined before the first touchdown)
    pub step_t0: Option<f64>,
    pub step_c: Option<[f64; 2]>,
    pub v_ref_step: Option<[f64; 2]>,
}

/// The pose of one leg (`P.legs[i]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LegPose {
    pub hip: [f64; 3],
    pub knee: [f64; 3],
    pub hock: [f64; 3],
    pub toe: [f64; 3],
    pub n: [f64; 3],
    pub stretch: f64,
    pub lift: f64,
    pub foot_f: [f64; 3],
}
/// The pose of one arm (`P.arms[i]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmPose {
    pub sh: [f64; 3],
    pub elbow: [f64; 3],
    pub hand: [f64; 3],
}
/// A body basis: forward, up, left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Basis {
    pub f: [f64; 3],
    pub u: [f64; 3],
    pub l: [f64; 3],
}
/// `S.pose()`: world-space joints and the body basis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub ground: f64,
    pub pelvis: [f64; 3],
    pub basis: Basis,
    pub torso: Basis,
    pub chest: [f64; 3],
    pub head: [f64; 3],
    pub head_yaw: f64,
    pub head_pitch: f64,
    pub legs: [LegPose; 2],
    pub arms: [ArmPose; 2],
    pub muzzle: [f64; 3],
    pub gun: Basis,
    pub gun_pos: [f64; 3],
}

fn add3(a: [f64; 3], b: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: [f64; 3]) -> [f64; 3] {
    let l = or(hypot3(a[0], a[1], a[2]), 1.0);
    [a[0] / l, a[1] / l, a[2] / l]
}
/// Rodrigues: v about the unit axis k by a.
fn rot(v: [f64; 3], k: [f64; 3], a: f64) -> [f64; 3] {
    let (c, s) = (cos(a), sin(a));
    let d = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
    let x = cross(k, v);
    [
        v[0] * c + x[0] * s + k[0] * d * (1.0 - c),
        v[1] * c + x[1] * s + k[1] * d * (1.0 - c),
        v[2] * c + x[2] * s + k[2] * d * (1.0 - c),
    ]
}

const LEG: f64 = (S_::THIGH + S_::SHIN) * 0.985;

impl Strider {
    /// `createStrider({ id })`.
    pub fn new(id: u64) -> Strider {
        let foot = |i| Foot {
            i,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw: 0.0,
            n: [0.0, 1.0, 0.0],
            stance: true,
            lift: 0.0,
            sw: None,
            glitch: 0.0,
        };
        Strider {
            id,
            c: [0.0; 3],
            v: [0.0; 3],
            yaw: 0.0,
            aim_yaw: 0.0,
            aim_pitch: 0.0,
            head_yaw: 0.0,
            head_pitch: 0.0,
            lean: [0.0; 2],
            lean_v: [0.0; 2],
            feet: [foot(0), foot(1)],
            stance: -1,
            v_i: [0.0; 2],
            t: 0.0,
            big_t: S_::T_WALK,
            v_ref: [0.0; 2],
            cop: [0.0; 3],
            xi: [0.0; 2],
            omega: 3.0,
            mode: Mode::Stand,
            stumble: 0.0,
            fall: None,
            getup: 0.0,
            down_t: 0.0,
            hp: HP,
            dmg_taken: 0.0,
            glitch: Glitch::default(),
            blind: false,
            armed: true,
            alive: true,
            crouch: 0.0,
            run: 0.0,
            speed: 0.0,
            servo: 0.0,
            events: Vec::new(),
            time: 0.0,
            step_count: 0,
            falls: 0,
            body_h: 0.0,
            stats: Stats { max_stretch: 0.0, min_foot_clear: 1e9, leg_stop: None },
            prep: None,
            plan: None,
            dev: None,
            slope: None,
            step_t0: None,
            step_c: None,
            v_ref_step: None,
        }
    }

    /// `S.place(x, z, yaw, env)`.
    pub fn place(&mut self, x: f64, z: f64, yaw: f64, env: &dyn Ground) {
        self.yaw = yaw;
        self.aim_yaw = yaw;
        self.head_yaw = yaw;
        self.aim_pitch = 0.0;
        self.head_pitch = 0.0;
        let [lx, lz] = left_of(yaw);
        for f in self.feet.iter_mut() {
            let s = if f.i == 0 { 1.0 } else { -1.0 };
            f.x = x + lx * s * S_::STEP_W / 2.0;
            f.z = z + lz * s * S_::STEP_W / 2.0;
            f.y = env.height(f.x, f.z);
            f.yaw = yaw;
            f.n = terrain_normal(env, f.x, f.z);
            f.stance = true;
            f.sw = None;
            f.lift = 0.0;
        }
        let gy = (self.feet[0].y + self.feet[1].y) / 2.0;
        self.c = [x, gy + S_::PELVIS_H + S_::COM_UP, z];
        self.v = [0.0; 3];
        self.lean = [0.0; 2];
        self.lean_v = [0.0; 2];
        self.stance = -1;
        self.mode = Mode::Stand;
        self.fall = None;
        self.t = 0.0;
        self.v_ref = [0.0; 2];
        self.prep = None;
    }

    pub fn forward(&self) -> [f64; 2] {
        fwd_of(self.yaw)
    }
    /// `S.pos()`: the feet-level reference point.
    pub fn pos(&self) -> [f64; 3] {
        [self.c[0], self.c[1] - S_::COM_UP - S_::PELVIS_H, self.c[2]]
    }
    /// `S.up`.
    pub fn up(&self) -> bool {
        self.mode == Mode::Stand || self.mode == Mode::Walk
    }
    /// `S.aimDir()`.
    pub fn aim_dir(&self) -> [f64; 3] {
        let cp = cos(self.aim_pitch);
        [-sin(self.aim_yaw) * cp, sin(self.aim_pitch), -cos(self.aim_yaw) * cp]
    }
    /// `S.muzzle()`.
    pub fn muzzle(&self) -> [f64; 3] {
        self.pose().muzzle
    }
    /// `S.aimError()`: rad, 1 sigma.
    pub fn aim_error(&self) -> f64 {
        if !self.up() {
            return if self.mode == Mode::Disabled && self.alive { 0.012 } else { 0.3 };
        }
        let sp = hypot2(self.v[0], self.v[2]);
        0.0012
            + 0.004 * sp
            + 0.08 * self.stumble
            + 0.02 * min(1.0, self.glitch.arms * 4.0)
            + (if self.hp[ARM_R] <= 0.0 { 0.05 } else { 0.0 })
            + (if self.hp[ARM_L] <= 0.0 { 0.015 } else { 0.0 })
    }

    /// `S.hit(raw)`: (the part hit, damage, penetrated); a destroyed machine answers the part it was given (if any).
    pub fn hit(&mut self, raw: &HitIn, dice: &mut dyn Dice) -> (Option<usize>, f64, bool) {
        let h = normalize_hit(raw);
        if !self.alive {
            return (h.part.as_deref().and_then(part_index), 0.0, false);
        }
        let name: String = match &h.part {
            Some(p) => p.clone(),
            None => {
                if let Some(pt) = h.point {
                    let p = self.pose();
                    let [lx, lz] = left_of(self.yaw);
                    let gy = p.ground;
                    let lat = pt[0] - self.c[0];
                    let latz = pt[2] - self.c[2];
                    if self.up() {
                        resolve_part(pt[1] - gy, lat * lx + latz * lz, S_::H).to_string()
                    } else {
                        ["thorax", "stomach", "legL", "legR", "armL", "armR"][(dice.random() * 6.0).floor() as usize]
                            .to_string()
                    }
                } else {
                    "thorax".to_string()
                }
            }
        };
        let part = part_index(&name).unwrap_or(THORAX);
        let (rdmg, pen, residual, _) = machine_damage(&h, ARMOUR[part], None, 1.0 / 120.0);
        let dmg = rdmg * (if h.ty == super::hit::HitType::Blast { 1.0 } else { 1.0 });
        self.hp[part] = max(0.0, self.hp[part] - dmg);
        self.dmg_taken += dmg;
        let j = h.impulse * (if pen { 0.55 } else { 1.0 });
        let d = h.direction;
        self.v[0] += d[0] * j / S_::MASS;
        self.v[1] += d[1] * j / S_::MASS * 0.3;
        self.v[2] += d[2] * j / S_::MASS;
        let arm = [0.75, 0.35, 0.05, 0.35, 0.35, -0.6, -0.6, 0.3][part];
        let [fx, fz] = fwd_of(self.yaw);
        let [lx, lz] = left_of(self.yaw);
        let jf = (d[0] * fx + d[2] * fz) * j;
        let jl = (d[0] * lx + d[2] * lz) * j;
        self.lean_v[0] += jf * arm / S_::I_TORSO;
        self.lean_v[1] -= jl * arm / S_::I_TORSO;
        let blast = h.ty == super::hit::HitType::Blast;
        let e_in = h.energy * residual + (if blast { h.energy } else { 0.0 });
        let gl = min(0.4, e_in / 12000.0 + (if dmg > 4.0 { 0.03 } else { 0.0 }));
        if part == LEG_L || part == LEG_R {
            let f = &mut self.feet[if part == LEG_L { 0 } else { 1 }];
            f.glitch = max(f.glitch, gl);
        } else if part == STOMACH || part == THORAX {
            self.glitch.gyro = max(self.glitch.gyro, gl * 0.7);
        } else if part == ARM_L || part == ARM_R || part == WEAPON {
            self.glitch.arms = max(self.glitch.arms, gl);
        }
        if blast {
            self.glitch.gyro = max(self.glitch.gyro, min(0.6, h.energy / 20000.0));
            for f in self.feet.iter_mut() {
                f.glitch = max(f.glitch, min(0.5, h.energy / 25000.0));
            }
        }
        if self.hp[HEAD] <= 0.0 && !self.blind {
            self.blind = true;
            self.events.push(Event::Blind);
        }
        if (self.hp[ARM_R] <= 0.0 || self.hp[WEAPON] <= 0.0) && self.armed {
            self.armed = false;
            self.events.push(Event::Disarmed);
        }
        if self.hp[THORAX] <= 0.0 {
            self.kill();
        } else if (self.hp[LEG_L] <= 0.0 || self.hp[LEG_R] <= 0.0) && self.up() {
            self.start_fall(if self.hp[LEG_L] <= 0.0 { 0 } else { 1 }, "leg");
        }
        self.events.push(Event::Hit { part, dmg, pen });
        (Some(part), dmg, pen)
    }
    /// `S.kill()`.
    pub fn kill(&mut self) {
        if !self.alive {
            return;
        }
        self.alive = false;
        self.armed = false;
        self.events.push(Event::Destroyed);
        if self.up() {
            self.start_fall(-1, "dead");
        } else {
            self.mode = Mode::Dead;
        }
    }
    /// `S.push(jx, jy, jz)`: an impulse, N s.
    pub fn push(&mut self, jx: f64, jy: f64, jz: f64) {
        self.v[0] += jx / S_::MASS;
        self.v[1] += jy / S_::MASS;
        self.v[2] += jz / S_::MASS;
    }

    /// `S.step(dt, cmd, env)`: substeps at HZ; the events since the last step.
    pub fn step(&mut self, dt: f64, cmd: &Cmd, env: &dyn Ground) -> Vec<Event> {
        let n = max(1.0, (dt / (1.0 / S_::HZ)).ceil());
        let h = dt / n;
        let mut i = 0.0;
        while i < n {
            self.sub(h, cmd, env);
            i += 1.0;
        }
        std::mem::take(&mut self.events)
    }

    fn support_poly(&self) -> Vec<[f64; 2]> {
        let mut support = Vec::with_capacity(8);
        if self.stance >= 0 {
            pad_corners(&self.feet[self.stance as usize], &mut support);
            support
        } else {
            pad_corners(&self.feet[0], &mut support);
            pad_corners(&self.feet[1], &mut support);
            hull(&mut support)
        }
    }
    fn hip_of(&self, i: usize, c: [f64; 3]) -> [f64; 3] {
        let [lx, lz] = left_of(self.yaw);
        let s = if i == 0 { 1.0 } else { -1.0 };
        [c[0] + lx * s * S_::HIP_HALF, c[1] - S_::COM_UP, c[2] + lz * s * S_::HIP_HALF]
    }
    fn hock_of(f: &Foot) -> [f64; 3] {
        let [fx, fz] = fwd_of(f.yaw);
        let n = f.n;
        let back = S_::HOCK_BACK * (1.0 - 0.6 * f.lift);
        let up = S_::HOCK_UP + 0.05 * f.lift;
        [f.x + n[0] * up - fx * back, f.y + n[1] * up + 0.0, f.z + n[2] * up - fz * back]
    }
    fn max_pelvis_for(&self, f: &Foot, cx: f64, cz: f64) -> f64 {
        let h = self.hip_of(f.i, [cx, 0.0, cz]);
        let k = Self::hock_of(f);
        let dh = hypot2(h[0] - k[0], h[2] - k[2]);
        if dh >= LEG { k[1] } else { k[1] + (LEG * LEG - dh * dh).sqrt() }
    }

    fn start_fall(&mut self, foot: i32, why: &str) {
        if matches!(self.mode, Mode::Fall | Mode::Down | Mode::Dead) {
            return;
        }
        let poly = self.support_poly();
        let (cx2, cz2, _, _) = clamp_to_poly(&poly, self.xi[0], self.xi[1]);
        let (mut px, mut pz) = (cx2, cz2);
        let mut py =
            if self.stance >= 0 { self.feet[self.stance as usize].y } else { (self.feet[0].y + self.feet[1].y) / 2.0 };
        if foot >= 0 {
            let f = &self.feet[foot as usize];
            px = f.x;
            pz = f.z;
            py = f.y;
        }
        let (mut dx, mut dz) = (self.c[0] - px, self.c[2] - pz);
        let mut dl = hypot2(dx, dz);
        if dl < 0.03 {
            dx = or(self.v[0], -sin(self.yaw) * 0.1);
            dz = or(self.v[2], -cos(self.yaw) * 0.1);
            dl = or(hypot2(dx, dz), 1.0);
        }
        let dir = [dx / dl, dz / dl];
        let l = hypot3(self.c[0] - px, self.c[1] - py, self.c[2] - pz);
        let th = atan2(hypot2(self.c[0] - px, self.c[2] - pz), self.c[1] - py);
        let vh = self.v[0] * dir[0] + self.v[2] * dir[1];
        let thd = (vh * cos(th) - self.v[1] * sin(th)) / l;
        self.fall = Some(Fall {
            px,
            py,
            pz,
            dir,
            l,
            l0: l,
            th,
            thd: max(thd, 0.15),
            why: why.into(),
            yaw: self.yaw,
            settle: 0.0,
            impact: false,
            fwd_dot: dir[0] * -sin(self.yaw) + dir[1] * -cos(self.yaw),
            th0: None,
            lg: 0.0,
        });
        self.mode = Mode::Fall;
        self.falls += 1;
        self.prep = None;
        self.stance = -1;
        for f in self.feet.iter_mut() {
            f.sw = None;
            f.stance = true;
        }
        self.events.push(Event::Fall { why: why.into() });
    }

    fn sub(&mut self, h: f64, cmd: &Cmd, env: &dyn Ground) {
        self.time += h;
        for f in self.feet.iter_mut() {
            f.glitch = max(0.0, f.glitch - h);
        }
        self.glitch.gyro = max(0.0, self.glitch.gyro - h);
        self.glitch.arms = max(0.0, self.glitch.arms - h);
        self.aim(h, cmd);
        match self.mode {
            Mode::Fall => self.fall_step(h, env),
            Mode::Down | Mode::Dead | Mode::Disabled => self.down_step(h),
            Mode::Getup => self.getup_step(h, env),
            _ => self.balance_step(h, cmd, env),
        }
    }

    fn aim(&mut self, h: f64, cmd: &Cmd) {
        // (`let ty = S.aimYaw` in the JS: every branch below overwrites it)
        let mut ty;
        let mut tp = 0.0;
        if let Some(a) = cmd.aim.filter(|_| !self.blind) {
            let (dx, dz) = (a[0] - self.c[0], a[2] - self.c[2]);
            let dy = a[1] - (self.c[1] + 0.35);
            ty = atan2(-dx, -dz);
            tp = atan2(dy, hypot2(dx, dz));
        } else if let Some(y) = cmd.aim_yaw {
            ty = y;
            tp = or(cmd.aim_pitch, 0.0);
        } else {
            ty = self.yaw;
        }
        let rel = clamp(ang_diff(self.yaw, ty), -S_::AIM_LIMIT, S_::AIM_LIMIT);
        ty = self.yaw + rel;
        let r = S_::AIM_RATE * h * (if self.glitch.arms > 0.0 { 0.3 } else { 1.0 });
        let dy = ang_diff(self.aim_yaw, ty);
        let dp = tp - self.aim_pitch;
        self.aim_yaw += clamp(dy, -r, r);
        self.aim_pitch += clamp(dp, -r * 0.6, r * 0.6);
        self.aim_pitch = clamp(self.aim_pitch, -0.9, 1.0);
        let hy = cmd.look.unwrap_or(self.aim_yaw);
        let k = min(1.0, h / 0.06);
        self.head_yaw += ang_diff(self.head_yaw, hy) * k;
        self.head_pitch += (self.aim_pitch * 0.8 - self.head_pitch) * k;
    }

    fn balance_step(&mut self, h: f64, cmd: &Cmd, env: &dyn Ground) {
        let g = S_::G;
        // ---- commanded velocity, speed limits from damage and the grade
        let sl0 = or(self.slope.unwrap_or(0.0), 0.0);
        let grade = if sl0 > 0.0 { 1.0 - 1.5 * sl0 } else { 1.0 + 0.5 * sl0 };
        let gyro_ok = self.hp[STOMACH] > 0.0;
        let max_sp = (if cmd.run { max(S_::WALK, S_::RUN * clamp(grade, 0.4, 1.0)) } else { S_::WALK })
            * (if gyro_ok { 1.0 } else { 0.5 })
            * (if self.hp[LEG_L] < 12.0 || self.hp[LEG_R] < 12.0 { 0.6 } else { 1.0 });
        let (mut cvx, mut cvz) = (or(cmd.vx, 0.0), or(cmd.vz, 0.0));
        let cs = hypot2(cvx, cvz);
        if cs > max_sp {
            cvx *= max_sp / cs;
            cvz *= max_sp / cs;
        }
        {
            let mut sr = hypot2(self.v_ref[0], self.v_ref[1]);
            let mut th = atan2(self.v_ref[0], self.v_ref[1]);
            let sd = hypot2(cvx, cvz);
            let thd = if sd > 1e-3 { atan2(cvx, cvz) } else { th };
            let dth = ang_diff(th, thd);
            let mut s_tgt = sd;
            if sr < 0.3 {
                th = thd;
            } else {
                let rmax = S_::A_LAT / max(sr, 0.6) * h;
                th += clamp(dth, -rmax, rmax);
                s_tgt = sd * clamp(cos(dth), 0.12, 1.0);
            }
            sr += clamp(s_tgt - sr, -S_::ACC * 1.5 * h, S_::ACC * h);
            self.v_ref[0] = sr * sin(th);
            self.v_ref[1] = sr * cos(th);
        }
        let vr = hypot2(self.v_ref[0], self.v_ref[1]);
        self.run = clamp((vr - S_::WALK) / (S_::RUN - S_::WALK), 0.0, 1.0);
        let v = self.v;
        self.crouch += clamp(
            or(cmd.crouch, 0.0) * (1.0 - clamp((hypot2(v[0], v[2]) - 1.2) / 1.5, 0.0, 1.0)) - self.crouch,
            -h * 2.5,
            h * 2.5,
        );
        // ---- body yaw
        let mut face = match cmd.face {
            Some(f) => f,
            None => {
                if vr > 0.4 {
                    atan2(-(self.v_ref[0] * 0.1 + v[0] * 0.9), -(self.v_ref[1] * 0.1 + v[2] * 0.9))
                } else {
                    self.aim_yaw
                }
            }
        };
        if vr > 0.4 && cmd.face.is_none() {
            let back = ang_diff(face, self.aim_yaw).abs() > 1.9;
            if back {
                face += PI;
            }
        }
        let yr = (if vr > 0.4 { S_::TURN } else { S_::TURN_STAND }) * h;
        self.yaw += clamp(ang_diff(self.yaw, face), -yr, yr);

        // ---- slope along the motion
        let c = self.c;
        let g_c = env.height(c[0], c[2]);
        let mut slope = 0.0;
        if vr > 0.2 {
            let (ux, uz) = (self.v_ref[0] / vr, self.v_ref[1] / vr);
            slope = (env.height(c[0] + ux * 0.6, c[2] + uz * 0.6) - env.height(c[0] - ux * 0.6, c[2] - uz * 0.6)) / 1.2;
        }
        self.slope = Some(slope);
        let t0 = max(
            S_::T_MIN + 0.04,
            (S_::T_WALK + (S_::T_RUN - S_::T_WALK) * self.run.sqrt()) / (1.0 + 1.3 * slope.abs()),
        );

        // ---- height
        let mut pelvis = g_c + S_::PELVIS_H
            - S_::CROUCH * self.crouch
            - 0.2 * self.run
            - (0.25 + 0.3 * self.run) * slope.abs()
            - 0.12 * self.stumble;
        if !gyro_ok {
            pelvis -= 0.15;
        }
        for k in 0..2 {
            let f = self.feet[k];
            if f.stance {
                pelvis = min(pelvis, self.max_pelvis_for(&f, c[0], c[2]) - 0.02);
                if f.glitch > 0.0 {
                    pelvis -= 0.22 * min(1.0, f.glitch * 5.0);
                }
            }
        }
        self.body_h = pelvis - g_c;
        let y_t = pelvis + S_::COM_UP;
        let gx = (env.height(c[0] + 0.3, c[2]) - env.height(c[0] - 0.3, c[2])) / 0.6;
        let gz = (env.height(c[0], c[2] + 0.3) - env.height(c[0], c[2] - 0.3)) / 0.6;
        let vy_t = clamp(gx * v[0] + gz * v[2], -3.0, 3.0);
        let mut ay = 120.0 * (y_t - c[1]) + 24.0 * (vy_t - v[1]);
        ay = clamp(ay, -g * 0.6, g * 1.2);

        // ---- CoP and the pendulum
        let poly = self.support_poly();
        let py =
            if self.stance >= 0 { self.feet[self.stance as usize].y } else { (self.feet[0].y + self.feet[1].y) / 2.0 };
        let hh = max(0.4, c[1] - py);
        let om = (g / hh).sqrt();
        self.omega = om;
        self.xi[0] = c[0] + v[0] / om;
        self.xi[1] = c[2] + v[2] / om;
        if vr < 0.05 {
            self.v_i = [0.0, 0.0];
        }
        let vpx0 = self.v_ref[0] + self.v_i[0] - v[0];
        let vpz0 = self.v_ref[1] + self.v_i[1] - v[2];
        let vpl = hypot2(vpx0, vpz0);
        let vpk = if vpl > 1.0 { 1.0 / vpl } else { 1.0 };
        let v_px = v[0] + vpx0 * vpk;
        let v_pz = v[2] + vpz0 * vpk;
        let e_t = exp(om * t0);
        let bs = t0 / (e_t - 1.0);
        let bl = S_::STEP_W / (e_t + 1.0);
        let (px, pz);
        let gyro_gl = self.glitch.gyro > 0.0;
        if self.stance < 0 {
            let mut mx = (self.feet[0].x + self.feet[1].x) / 2.0;
            let mut mz = (self.feet[0].z + self.feet[1].z) / 2.0;
            let k = if gyro_gl {
                0.5
            } else if self.prep.is_some() {
                6.0
            } else {
                3.0
            };
            if let Some(prep) = self.prep.as_mut() {
                let st = self.feet[prep.st];
                let ot = self.feet[1 - prep.st];
                let [fx, fz] = fwd_of(st.yaw);
                let (sx, sz) = (st.x + fx * S_::FOOT_FWD, st.z + fz * S_::FOOT_FWD);
                let (ix, iz) = (ot.x - st.x, ot.z - st.z);
                let il = or(hypot2(ix, iz), 1.0);
                let sb = min(1.0, 0.12 / max(1e-6, vr * bs));
                mx = sx + ix / il * bl + self.v_ref[0] * bs * sb;
                mz = sz + iz / il * bl + self.v_ref[1] * bs * sb;
                prep.dx = mx;
                prep.dz = mz;
            }
            let xi = self.xi;
            px = xi[0] + (k / om) * (xi[0] - mx);
            pz = xi[1] + (k / om) * (xi[1] - mz);
        } else {
            let f = self.feet[self.stance as usize];
            let [fx, fz] = fwd_of(f.yaw);
            let (cx0, cz0) = (f.x + fx * S_::FOOT_FWD, f.z + fz * S_::FOOT_FWD);
            let e = exp(om * self.t);
            let plan = self.plan.unwrap();
            let (ex, ez) = (cx0 + plan[0] * e, cz0 + plan[1] * e);
            let k_a = if f.glitch > 0.0 || gyro_gl { 0.0 } else { 1.2 };
            let xi = self.xi;
            self.dev = Some(hypot2(xi[0] - ex, xi[1] - ez));
            px = cx0 + k_a * (xi[0] - ex);
            pz = cz0 + k_a * (xi[1] - ez);
        }
        let (qx, qz, _, _) = clamp_to_poly(&poly, px, pz);
        self.cop = [qx, py, qz];
        let k = (g + ay) / hh;
        let c = &mut self.c;
        let v = &mut self.v;
        v[0] += k * (c[0] - qx) * h;
        v[2] += k * (c[2] - qz) * h;
        v[1] += ay * h;
        c[0] += v[0] * h;
        c[1] += v[1] * h;
        c[2] += v[2] * h;
        // the stance leg is a strut of limited length
        for fi in 0..2 {
            let f = self.feet[fi];
            if f.stance && f.glitch <= 0.0 {
                let hp = self.hip_of(f.i, self.c);
                let kp = Self::hock_of(&f);
                let (dx, dy, dz) = (hp[0] - kp[0], hp[1] - kp[1], hp[2] - kp[2]);
                let d = hypot3(dx, dy, dz);
                let lm = (S_::THIGH + S_::SHIN) * 0.995;
                if d > lm {
                    let (ux, uy, uz) = (dx / d, dy / d, dz / d);
                    let e = d - lm;
                    self.c[0] -= ux * e;
                    self.c[1] -= uy * e;
                    self.c[2] -= uz * e;
                    let v = &mut self.v;
                    let vo = v[0] * ux + v[1] * uy + v[2] * uz;
                    if vo > 0.0 {
                        v[0] -= vo * ux;
                        v[1] -= vo * uy;
                        v[2] -= vo * uz;
                        self.stats.leg_stop = Some(or(self.stats.leg_stop.unwrap_or(0.0), 0.0) + vo);
                    }
                }
            }
        }
        let (c, v) = (self.c, self.v);
        self.xi[0] = c[0] + v[0] / om;
        self.xi[1] = c[2] + v[2] / om;

        // ---- stepping
        if self.stance < 0 {
            let xi = self.xi;
            let (_, _, in_poly, d_out) = clamp_to_poly(&poly, xi[0], xi[1]);
            let feet_yaw = self.feet[0].yaw + ang_diff(self.feet[0].yaw, self.feet[1].yaw) / 2.0;
            let twist = ang_diff(feet_yaw, self.yaw).abs();
            let urgent = !in_poly && d_out > 0.015;
            if self.prep.is_none() && (vr > 0.08 || urgent || twist > 0.5) {
                let [lx, lz] = left_of(self.yaw);
                let mx = (self.feet[0].x + self.feet[1].x) / 2.0;
                let mz = (self.feet[0].z + self.feet[1].z) / 2.0;
                let tx = (xi[0] - mx) + self.v_ref[0] * 0.3;
                let tz = (xi[1] - mz) + self.v_ref[1] * 0.3;
                let lat = tx * lx + tz * lz;
                let sw = if lat.abs() > 0.03 { if lat > 0.0 { 0 } else { 1 } } else { (self.step_count % 2) as usize };
                self.prep = Some(Prep { st: 1 - sw, t: 0.0, dx: f64::NAN, dz: f64::NAN });
                if urgent {
                    self.begin_step(1 - sw, t0 * 0.75);
                    self.prep = None;
                }
            } else if let Some(prep) = self.prep.as_mut() {
                prep.t += h;
                if prep.t > 0.4 || urgent || hypot2(xi[0] - prep.dx, xi[1] - prep.dz) < 0.025 {
                    let st = prep.st;
                    self.prep = None;
                    self.begin_step(st, t0);
                }
            }
        } else {
            self.t += h;
            let si = self.stance as usize;
            let st = self.feet[si];
            let swi = 1 - si;
            let sw = self.feet[swi];
            let swing = sw.sw.unwrap();
            let [fx, fz] = fwd_of(st.yaw);
            let (cx0, cz0) = (st.x + fx * S_::FOOT_FWD, st.z + fz * S_::FOOT_FWD);
            let mut gy = self.yaw;
            let vpl2 = hypot2(v_px, v_pz);
            if vpl2 > 0.3 {
                let ty = atan2(-v_px, -v_pz);
                let mut d = ang_diff(self.yaw, ty);
                if d > PI / 2.0 {
                    d -= PI;
                }
                if d < -PI / 2.0 {
                    d += PI;
                }
                gy = self.yaw + clamp(d, -0.6, 0.6);
            }
            let s = if sw.i == 0 { 1.0 } else { -1.0 };
            let [lx, lz] = left_of(gy);
            let [blx, blz] = left_of(self.yaw);
            let [nfx, nfz] = fwd_of(self.yaw);
            let bh = self.body_h - S_::HOCK_UP;
            let _reach = max(0.01, LEG * LEG - bh * bh).sqrt() + 0.04; // (computed and unused in the JS)
            let kk = Self::hock_of(&st);
            let dy_s = c[1] - S_::COM_UP - kk[1];
            let tau_nom = max(0.012, t0 - self.t);
            let tau_min = min(tau_nom, max(0.012, S_::T_MIN - self.t));
            let locked = swing.lock;
            struct Best {
                tau: f64,
                tx: f64,
                tz: f64,
                cost: f64,
                over: f64,
                over_s: f64,
                hx: f64,
                hz: f64,
                reach3: f64,
            }
            let mut best: Option<Best> = None;
            let nc = if locked { 1 } else { 9 };
            let xi = self.xi;
            for i in 0..nc {
                let tau = if locked {
                    max(0.0, self.big_t - self.t)
                } else {
                    tau_nom + (tau_min - tau_nom) * i as f64 / (nc - 1) as f64
                };
                let ch = cosh(om * tau);
                let sh = sinh(om * tau);
                let e = ch + sh;
                let c_tx = cx0 + (c[0] - cx0) * ch + v[0] / om * sh;
                let c_tz = cz0 + (c[2] - cz0) * ch + v[2] / om * sh;
                let x_tx = cx0 + (xi[0] - cx0) * e;
                let x_tz = cz0 + (xi[1] - cz0) * e;
                let mut tx = x_tx - v_px * bs + lx * s * bl - nfx * S_::FOOT_FWD;
                let mut tz = x_tz - v_pz * bs + lz * s * bl - nfz * S_::FOOT_FWD;
                if locked {
                    tx = swing.tx;
                    tz = swing.tz;
                }
                let lat_rel = (tx - st.x) * blx + (tz - st.z) * blz;
                if s * lat_rel < 0.08 {
                    tx += blx * s * (0.08 - s * lat_rel);
                    tz += blz * s * (0.08 - s * lat_rel);
                }
                let hx = c_tx + blx * s * S_::HIP_HALF;
                let hz = c_tz + blz * s * S_::HIP_HALF;
                let hkx = tx - nfx * S_::HOCK_BACK;
                let hkz = tz - nfz * S_::HOCK_BACK;
                let dyv = c[1] + vy_t * tau - S_::COM_UP - (env.height(tx, tz) + S_::HOCK_UP);
                let reach3 = max(0.01, LEG * LEG * 0.97 - dyv * dyv).sqrt();
                let over = max(0.0, hypot2(hkx - hx, hkz - hz) - reach3);
                let dy_t = dy_s + vy_t * tau;
                let dmax_s = max(0.01, LEG * LEG - dy_t * dy_t).sqrt() * 0.98;
                let shx = c_tx - blx * s * S_::HIP_HALF - kk[0];
                let shz = c_tz - blz * s * S_::HIP_HALF - kk[2];
                let over_s = max(0.0, hypot2(shx, shz) - dmax_s);
                let over_t = max(0.0, hypot2(tx - sw.x, tz - sw.z) - S_::SWING_V * tau - 0.03);
                let cost = over + over_s + over_t * 0.25;
                if best.as_ref().is_none_or(|b| cost < b.cost - 1e-4) {
                    best = Some(Best { tau, tx, tz, cost, over, over_s, hx, hz, reach3 });
                }
                if cost < 1e-4 {
                    break;
                }
            }
            let best = best.unwrap();
            let (tau, mut tx, mut tz, cost) = (best.tau, best.tx, best.tz, best.cost);
            if best.over > 0.0 {
                let dx = tx - nfx * S_::HOCK_BACK - best.hx;
                let dz = tz - nfz * S_::HOCK_BACK - best.hz;
                let dl = hypot2(dx, dz);
                let r = best.reach3 * 1.02;
                if dl > r {
                    tx = best.hx + dx * r / dl + nfx * S_::HOCK_BACK;
                    tz = best.hz + dz * r / dl + nfz * S_::HOCK_BACK;
                }
            }
            if !locked {
                self.big_t = self.t + tau;
                let w = self.feet[swi].sw.as_mut().unwrap();
                w.tx = tx;
                w.tz = tz;
                if tau < 0.07 {
                    w.lock = true;
                }
            }
            let need = if tau_nom > 0.08 && !locked {
                clamp((1.0 - tau / tau_nom) * 1.0 + cost * 4.0, 0.0, 1.0)
            } else {
                clamp(cost * 4.0, 0.0, 1.0)
            };
            self.stumble = max(self.stumble - h * 1.2, need);
            let fatal = best.over + best.over_s;
            if fatal > 0.4 && (locked || tau <= tau_min + 1e-6) {
                self.start_fall(-1, "balance");
                return;
            }
            if self.hp[STOMACH] <= 0.0 && self.glitch.gyro > 0.2 && need > 0.6 {
                self.start_fall(-1, "gyro");
                return;
            }
            self.swing_foot(swi, h, env);
            if self.t >= self.big_t - 1e-6 {
                self.touchdown(swi, env, vr, t0);
            }
        }
        // ---- torso lean
        let (c, _) = (self.c, self.v);
        let fwd = fwd_of(self.yaw);
        let lf = left_of(self.yaw);
        let acc_f = (k * (c[0] - qx) * fwd[0] + k * (c[2] - qz) * fwd[1]) / g;
        let acc_l = (k * (c[0] - qx) * lf[0] + k * (c[2] - qz) * lf[1]) / g;
        let lp = clamp(acc_f * 0.35 + 0.06 * self.run + 0.1 * self.crouch, -0.5, 0.5);
        let lr = clamp(-acc_l * 0.25, -0.3, 0.3);
        let kk = if gyro_gl { 0.25 } else { 1.0 };
        for j in 0..2 {
            let tgt = if j == 1 { lr } else { lp };
            self.lean_v[j] += (S_::LEAN_K * kk * (tgt - self.lean[j]) - S_::LEAN_D * kk.sqrt() * self.lean_v[j]) * h;
            self.lean[j] += self.lean_v[j] * h;
        }
        if self.lean[0].abs() > 0.85 || self.lean[1].abs() > 0.75 {
            self.start_fall(-1, "lean");
            return;
        }
        self.speed = hypot2(self.v[0], self.v[2]);
        self.servo = clamp(
            self.speed / S_::RUN + 3.0 * hypot2(self.lean_v[0], self.lean_v[1]) * 0.05 + self.stumble * 0.6,
            0.0,
            1.5,
        );
        for fi in 0..2 {
            let f = self.feet[fi];
            if f.stance {
                let hp = self.hip_of(f.i, self.c);
                let kp = Self::hock_of(&f);
                self.stats.max_stretch = max(
                    self.stats.max_stretch,
                    hypot3(hp[0] - kp[0], hp[1] - kp[1], hp[2] - kp[2]) / (S_::THIGH + S_::SHIN),
                );
            }
        }
        self.mode = if self.stance < 0 { Mode::Stand } else { Mode::Walk };
    }

    fn begin_step(&mut self, stance: usize, t: f64) {
        self.stance = stance as i32;
        self.t = 0.0;
        self.big_t = t;
        self.feet[stance].stance = true;
        let sw = &mut self.feet[1 - stance];
        sw.stance = false;
        sw.sw = Some(Swing { x0: sw.x, y0: sw.y, z0: sw.z, yaw0: sw.yaw, tx: sw.x, tz: sw.z, lock: false });
        let st = self.feet[stance];
        let [fx, fz] = fwd_of(st.yaw);
        let om = self.omega;
        self.plan = Some([
            self.c[0] + self.v[0] / om - (st.x + fx * S_::FOOT_FWD),
            self.c[2] + self.v[2] / om - (st.z + fz * S_::FOOT_FWD),
        ]);
    }

    fn swing_foot(&mut self, fi: usize, h: f64, env: &dyn Ground) {
        let (st_t, big_t, run, stumble, yaw) = (self.t, self.big_t, self.run, self.stumble, self.yaw);
        let f = &mut self.feet[fi];
        let w = f.sw.unwrap();
        let tau = max(h, big_t - st_t + h);
        let (dx, dz) = (w.tx - f.x, w.tz - f.z);
        let d = hypot2(dx, dz);
        let k = min(1.0, h / tau);
        let vmax = S_::SWING_V * h;
        let mv = min(d * k * (if tau > 0.12 { 1.25 } else { 1.0 }), vmax);
        let kk = if d > 1e-6 { min(1.0, mv / d) } else { 1.0 };
        let (x, z) = (f.x + dx * kk, f.z + dz * kk);
        let clr = (S_::CLEAR_WALK + (S_::CLEAR_RUN - S_::CLEAR_WALK) * run) * (1.0 - 0.4 * stumble);
        let g = env.height(x, z);
        let g_t = env.height(w.tx, w.tz);
        let up = sstep(st_t / 0.07) * sstep((big_t - st_t) / 0.09);
        let gm = max(
            max(g, g_t * sstep(1.0 - (big_t - st_t) / 0.15) + g * (1.0 - sstep(1.0 - (big_t - st_t) / 0.15))),
            env.height(x + dx * 0.3, z + dz * 0.3),
        );
        let y_t = max(gm, min(w.y0, gm + 0.5)) * 0.0 + gm + clr * up;
        f.y += (y_t - f.y) * min(1.0, h / 0.025);
        f.y = max(f.y, g);
        f.x = x;
        f.z = z;
        f.yaw += ang_diff(f.yaw, yaw) * min(1.0, h / max(h, tau) * 1.5);
        f.lift = up;
        f.n = terrain_normal(env, x, z);
        if st_t > 0.08 && big_t - st_t > 0.08 {
            self.stats.min_foot_clear = min(self.stats.min_foot_clear, f.y - g);
        }
    }

    fn touchdown(&mut self, fi: usize, env: &dyn Ground, vr: f64, t0: f64) {
        {
            let yaw = self.yaw;
            let f = &mut self.feet[fi];
            let w = f.sw.unwrap();
            f.x = w.tx;
            f.z = w.tz;
            f.y = env.height(f.x, f.z);
            f.n = terrain_normal(env, f.x, f.z);
            f.yaw = yaw;
            f.lift = 0.0;
        }
        for _ in 0..3 {
            let f = self.feet[fi];
            let hp = self.hip_of(f.i, self.c);
            let kp = Self::hock_of(&f);
            let (dx, dy, dz) = (kp[0] - hp[0], kp[1] - hp[1], kp[2] - hp[2]);
            let d = hypot3(dx, dy, dz);
            let lm = (S_::THIGH + S_::SHIN) * 0.985;
            if d <= lm {
                break;
            }
            let dh = hypot2(dx, dz);
            let want = max(0.0, lm * lm - dy * dy).sqrt();
            let k = if dh > 1e-3 { max(0.0, want) / dh } else { 1.0 };
            let f = &mut self.feet[fi];
            f.x = hp[0] + dx * k + (f.x - kp[0]);
            f.z = hp[2] + dz * k + (f.z - kp[2]);
            f.y = env.height(f.x, f.z);
            f.n = terrain_normal(env, f.x, f.z);
        }
        let impact_v = self.v[1].abs() + 0.4 + 1.2 * self.speed / S_::RUN + self.stumble;
        if let Some(st0) = self.step_t0
            && self.time - st0 > 0.1
            && self.stumble < 0.3
        {
            let dt = self.time - st0;
            let (sc, vs) = (self.step_c.unwrap(), self.v_ref_step.unwrap());
            let ex = self.v_ref[0] - (self.c[0] - sc[0]) / dt;
            let ez = self.v_ref[1] - (self.c[2] - sc[1]) / dt;
            if hypot2(ex, ez) < 0.9 && hypot2(self.v_ref[0] - vs[0], self.v_ref[1] - vs[1]) < 0.05 {
                self.v_i[0] = clamp(self.v_i[0] + 0.25 * ex, -0.8, 0.8);
                self.v_i[1] = clamp(self.v_i[1] + 0.25 * ez, -0.8, 0.8);
            }
        }
        self.step_t0 = Some(self.time);
        self.step_c = Some([self.c[0], self.c[2]]);
        self.v_ref_step = Some([self.v_ref[0], self.v_ref[1]]);
        {
            let f = &mut self.feet[fi];
            f.sw = None;
            f.stance = true;
        }
        self.step_count += 1;
        let f = self.feet[fi];
        self.events.push(Event::Step {
            foot: f.i,
            x: f.x,
            y: f.y,
            z: f.z,
            v: impact_v,
            run: self.run,
            stumble: self.stumble,
        });
        let oi = self.stance as usize;
        let old = self.feet[oi];
        let mx = (f.x + old.x) / 2.0;
        let mz = (f.z + old.z) / 2.0;
        let xi_off = hypot2(self.xi[0] - mx, self.xi[1] - mz);
        let twist = ang_diff(f.yaw + ang_diff(f.yaw, old.yaw) / 2.0, self.yaw).abs();
        if vr < 0.08 && xi_off < 0.1 && hypot2(self.v[0], self.v[2]) < 0.25 && twist < 0.3 {
            self.stance = -1;
            self.feet[oi].stance = true;
            return;
        }
        self.begin_step(f.i, t0);
    }

    fn fall_step(&mut self, h: f64, env: &dyn Ground) {
        let g = S_::G;
        {
            let f = self.fall.as_mut().unwrap();
            f.thd += (g / f.l * sin(f.th)) * h;
            f.th += f.thd * h;
        }
        for j in 0..2 {
            self.lean[j] *= max(0.0, 1.0 - h * 6.0);
            self.lean_v[j] = 0.0;
        }
        let f = self.fall.as_mut().unwrap();
        if f.why == "dead" || f.why == "leg" {
            f.l = max(f.l0 * 0.55, f.l - h * 1.4);
        }
        let gy = env.height(f.px + f.dir[0] * f.l * sin(f.th), f.pz + f.dir[1] * f.l * sin(f.th));
        let lie_th = PI / 2.0 - asin(clamp(0.3 / f.l, 0.0, 1.0)) + atan2(f.py - gy, f.l);
        self.set_fall_pose();
        let f = self.fall.as_mut().unwrap();
        if f.th >= lie_th {
            f.th = lie_th;
            if !f.impact {
                f.impact = true;
                let v = f.thd * f.l;
                self.events.push(Event::Impact { x: self.c[0], y: self.c[1], z: self.c[2], v });
            }
            let f = self.fall.as_mut().unwrap();
            f.thd = -f.thd * 0.18;
            if f.thd.abs() < 0.25 {
                f.thd = 0.0;
                self.mode = if self.alive { Mode::Down } else { Mode::Dead };
                self.down_t = 0.0;
                self.v = [0.0; 3];
            }
        }
        self.stumble = 1.0;
        self.speed = 0.0;
        self.servo = 0.3;
    }
    fn set_fall_pose(&mut self) {
        let f = self.fall.as_ref().unwrap();
        let (s, c) = (sin(f.th), cos(f.th));
        self.c[0] = f.px + f.dir[0] * f.l * s;
        self.c[1] = f.py + f.l * c;
        self.c[2] = f.pz + f.dir[1] * f.l * s;
    }
    fn down_step(&mut self, h: f64) {
        self.down_t += h;
        self.speed = 0.0;
        self.stumble = 0.0;
        self.servo = 0.0;
        if self.mode == Mode::Down {
            let can_stand = self.alive && self.hp[LEG_L] > 0.0 && self.hp[LEG_R] > 0.0;
            if !can_stand {
                self.mode = Mode::Disabled;
                self.events.push(Event::Disabled);
                return;
            }
            if self.down_t > S_::DOWN_T + (if self.hp[STOMACH] <= 0.0 { 1.5 } else { 0.0 }) {
                self.mode = Mode::Getup;
                self.getup = 0.0;
                self.events.push(Event::Getup);
            }
        }
    }
    fn getup_step(&mut self, h: f64, env: &dyn Ground) {
        self.getup += h / S_::GETUP_T;
        let u = self.getup;
        let k = if u < 0.2 {
            0.0
        } else if u < 0.45 {
            0.75 * sstep((u - 0.2) / 0.25)
        } else if u < 0.62 {
            0.75
        } else {
            0.75 + 0.25 * sstep((u - 0.62) / 0.38)
        };
        if self.fall.as_ref().unwrap().th0.is_none() {
            let pel = self.pose().pelvis;
            let c = self.c;
            let f = self.fall.as_mut().unwrap();
            let dir = f.dir;
            let gy = env.height(pel[0], pel[2]);
            f.px = pel[0] - dir[0] * 0.15;
            f.pz = pel[2] - dir[1] * 0.15;
            f.py = gy;
            let (hx, hz) = (c[0] - f.px, c[2] - f.pz);
            let hl = or(hypot2(hx, hz), 1e-3);
            f.dir = [hx / hl, hz / hl];
            f.l = hypot2(hl, c[1] - f.py);
            f.th = atan2(hl, c[1] - f.py);
            f.th0 = Some(f.th);
            f.lg = f.l;
        }
        let l1 = S_::PELVIS_H + S_::COM_UP - 0.05;
        {
            let f = self.fall.as_mut().unwrap();
            f.th = f.th0.unwrap() * (1.0 - k);
            f.l = f.lg + (l1 - f.lg) * k;
        }
        self.set_fall_pose();
        self.servo = if !(0.45..=0.62).contains(&u) { 1.2 } else { 0.0 };
        if self.getup >= 1.0 {
            let f = self.fall.take().unwrap();
            let (x, z) = (f.px, f.pz);
            self.mode = Mode::Stand;
            let yaw = self.yaw;
            let [lx, lz] = left_of(yaw);
            for ft in self.feet.iter_mut() {
                let s = if ft.i == 0 { 1.0 } else { -1.0 };
                ft.x = x + lx * s * S_::STEP_W / 2.0;
                ft.z = z + lz * s * S_::STEP_W / 2.0;
                ft.y = env.height(ft.x, ft.z);
                ft.yaw = yaw;
                ft.n = terrain_normal(env, ft.x, ft.z);
                ft.stance = true;
                ft.sw = None;
                ft.lift = 0.0;
                ft.glitch = 0.0;
            }
            self.c = [x, self.c[1], z];
            self.v = [0.0; 3];
            self.lean = [0.0; 2];
            self.lean_v = [0.0; 2];
            self.v_ref = [0.0; 2];
            self.stance = -1;
            self.stumble = 0.0;
            self.events.push(Event::Up);
        }
    }

    /// `S.pose()`.
    pub fn pose(&self) -> Pose {
        let mut p = Pose::default();
        let [fx, fz] = fwd_of(self.yaw);
        let [lx, lz] = left_of(self.yaw);
        let (mut f, mut u, mut l) = ([fx, 0.0, fz], [0.0, 1.0, 0.0], [lx, 0.0, lz]);
        f = rot(f, l, -self.lean[0]);
        u = rot(u, l, -self.lean[0]);
        u = rot(u, f, self.lean[1]);
        l = rot(l, f, self.lean[1]);
        if let Some(fl) = &self.fall {
            let axis = norm([fl.dir[1], 0.0, -fl.dir[0]]);
            let ang = fl.th;
            f = rot(f, axis, ang);
            u = rot(u, axis, ang);
            l = rot(l, axis, ang);
        }
        p.basis = Basis { f, u, l };
        let pel = add3(self.c, u, -S_::COM_UP);
        p.pelvis = pel;
        p.ground = match &self.fall {
            Some(fl) => fl.py,
            None => min(self.feet[0].y, self.feet[1].y),
        };
        let tw = ang_diff(self.yaw, self.aim_yaw);
        let mut t = Basis { f: rot(f, u, tw), l: rot(l, u, tw), u };
        let tp = self.aim_pitch * 0.3;
        t.f = rot(t.f, t.l, -tp);
        t.u = rot(u, t.l, -tp);
        p.torso = t;
        p.chest = add3(pel, t.u, 0.42);
        p.head = add3(p.chest, t.u, 0.31);
        p.head = add3(p.head, t.f, 0.02);
        p.head_yaw = self.head_yaw;
        p.head_pitch = self.head_pitch;
        for i in 0..2 {
            let s = if i == 0 { 1.0 } else { -1.0 };
            let ft = &self.feet[i];
            let lp = &mut p.legs[i];
            lp.hip = add3(pel, l, s * S_::HIP_HALF);
            let (mut toe, mut hock, mut n);
            if self.mode == Mode::Stand || self.mode == Mode::Walk {
                toe = [ft.x, ft.y, ft.z];
                hock = Self::hock_of(ft);
                n = ft.n;
            } else {
                let bend = if self.alive { 0.25 } else { 0.55 };
                toe = add3(lp.hip, u, -(S_::PELVIS_H - 0.05) * (1.0 - bend * 0.5));
                toe = add3(toe, f, 0.15 + bend * 0.25);
                let gy = p.ground;
                if toe[1] < gy {
                    toe[1] = gy;
                }
                hock = add3(toe, u, S_::HOCK_UP);
                hock = add3(hock, f, -S_::HOCK_BACK);
                if hock[1] < gy + 0.08 {
                    hock[1] = gy + 0.08;
                }
                n = u;
                if self.mode == Mode::Getup
                    && let Some(fl) = &self.fall
                {
                    let [plx, plz] = left_of(fl.yaw);
                    let [pfx, pfz] = fwd_of(fl.yaw);
                    let side = if i == 0 { 1.0 } else { -1.0 };
                    let ftp = [fl.px + plx * side * S_::STEP_W / 2.0, gy, fl.pz + plz * side * S_::STEP_W / 2.0];
                    let hk = [ftp[0] - pfx * S_::HOCK_BACK, gy + S_::HOCK_UP, ftp[2] - pfz * S_::HOCK_BACK];
                    let reach_k =
                        hypot3(hk[0] - lp.hip[0], hk[1] - lp.hip[1], hk[2] - lp.hip[2]) / (S_::THIGH + S_::SHIN);
                    let w = clamp((1.15 - reach_k) / 0.3, 0.0, 1.0) * clamp(self.getup * 5.0, 0.0, 1.0);
                    for k in 0..3 {
                        toe[k] += (ftp[k] - toe[k]) * w;
                        hock[k] += (hk[k] - hock[k]) * w;
                    }
                    lp.foot_f = [pfx, 0.0, pfz];
                    n = [0.0, 1.0, 0.0];
                }
            }
            let hint = [f[0] + l[0] * s * 0.15, f[1] + l[1] * s * 0.15, f[2] + l[2] * s * 0.15];
            let (mid, end, stretch) = ik2(lp.hip, hock, S_::THIGH, S_::SHIN, hint);
            lp.knee = mid;
            lp.hock = end;
            lp.toe = toe;
            lp.n = n;
            lp.stretch = stretch;
            lp.lift = ft.lift;
            if self.mode != Mode::Getup {
                lp.foot_f = [-sin(ft.yaw), 0.0, -cos(ft.yaw)];
            }
        }
        let ad = self.aim_dir();
        let gf = if !self.up() { t.f } else { ad };
        let gl = norm(cross([0.0, 1.0, 0.0], gf));
        let gu = cross(gf, gl);
        p.gun = Basis { f: gf, u: gu, l: gl };
        let mut sh = [add3(p.chest, t.l, 0.24), add3(p.chest, t.l, -0.24)];
        for q in sh.iter_mut() {
            *q = add3(*q, t.u, 0.12);
        }
        let mut gp = add3(sh[1], gu, -0.16);
        gp = add3(gp, gf, 0.32);
        gp = add3(gp, gl, 0.04);
        p.gun_pos = gp;
        p.muzzle = add3(gp, gf, 0.78);
        let hands = [add3(gp, gf, 0.42), add3(gp, gu, -0.04)];
        for i in 0..2 {
            let s = if i == 0 { 1.0 } else { -1.0 };
            let a = &mut p.arms[i];
            a.sh = sh[i];
            let arm_ok = self.hp[if i == 0 { ARM_L } else { ARM_R }] > 0.0 && self.up();
            // JS defect carried: `add3(add3([0, 0, 0], sh, T.u, -0.62), sh, T.f, 0.05)` writes sh + T.f * 0.05 over
            // the inner result (add3's first argument is only where it writes), so the hanging arm's hand target is
            // 5 cm in front of the shoulder, not 62 cm below it
            let tgt = if arm_ok && self.armed { hands[i] } else { add3(sh[i], t.f, 0.05) };
            let hint = [
                t.l[0] * s * 0.6 - t.u[0] * 0.8 - t.f[0] * 0.2,
                t.l[1] * s * 0.6 - t.u[1] * 0.8 - t.f[1] * 0.2,
                t.l[2] * s * 0.6 - t.u[2] * 0.8 - t.f[2] * 0.2,
            ];
            let (mid, end, _) = ik2(a.sh, tgt, 0.36, 0.38, hint);
            a.elbow = mid;
            a.hand = end;
        }
        p
    }
}

/// `flatEnv(y)`.
pub struct FlatEnv(pub f64);
impl Ground for FlatEnv {
    fn height(&self, _x: f64, _z: f64) -> f64 {
        self.0
    }
}
/// `slopeEnv(deg, dirYaw)`: a plane rising toward the yaw direction.
pub struct SlopeEnv {
    t: f64,
    fx: f64,
    fz: f64,
}
impl SlopeEnv {
    pub fn new(deg: f64, dir_yaw: f64) -> SlopeEnv {
        let t = tan(deg * PI / 180.0);
        let [fx, fz] = fwd_of(dir_yaw);
        SlopeEnv { t, fx, fz }
    }
}
impl Ground for SlopeEnv {
    fn height(&self, x: f64, z: f64) -> f64 {
        (x * self.fx + z * self.fz) * self.t
    }
    fn normal(&self, _x: f64, _z: f64) -> Option<[f64; 3]> {
        let l = hypot2(self.t, 1.0);
        Some([-self.fx * self.t / l, 1.0 / l, -self.fz * self.t / l])
    }
}
