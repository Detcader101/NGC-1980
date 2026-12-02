//! An external (sling) load under a helicopter's cargo hook: port of `game/js/units/air/airlift/sling.js` (`HOOKS`,
//! `LOADS`, `loadOf`, `hookCheck`, `createSling`, `coupledPeriod`, `hookExt`, `downwashAt`).
//!
//! The load is a rigid body hung from a single point: the hook -> a nylon pendant -> the sling's apex -> the bridle. It
//! swings as a pendulum of length strop + (apex to CG) about the hook and bounces on the pendant's stretch; the rope pulls
//! only. Integrated in the helicopter's own substep through [`crate::huey::Env::ext`] ([`SlingHook`]), so the tension at
//! the hook goes straight back into the airframe. Forces on the load: gravity, the pendant, bluff-body drag in the
//! relative air (wind and downwash), the sail-and-oscillate side force above the load's stable airspeed, the ground,
//! the sea.

use crate::huey::HueySim;
use crate::{max, min};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::cell::RefCell;
use std::f64::consts::PI;

pub const G: f64 = 9.81;
pub const RHO: f64 = 1.225;
const KT: f64 = 1.94384;
pub const LB: f64 = 0.45359237;

/// A cargo hook: its rating (kg), the ultimate factor, the maximum gross weight, where it hangs (three body axes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hook {
    pub name: &'static str,
    pub limit: f64,
    pub ult: f64,
    pub max_gross: Option<f64>,
    pub at: Option<[f64; 3]>,
}
/// `HOOKS.uh1h`: 4,000 lb (TM 55-1520-210-10).
pub const UH1H_HOOK: Hook =
    Hook { name: "UH-1H", limit: 4000.0 * LB, ult: 2.5, max_gross: Some(9500.0 * LB), at: Some([0.0, -1.28, 0.15]) };
/// `HOOKS.ch46e`: 10,000 lb.
pub const CH46E_HOOK: Hook =
    Hook { name: "CH-46E", limit: 10000.0 * LB, ult: 2.5, max_gross: None, at: Some([0.0, -1.65, 0.2]) };
/// `HOOKS.ch53d`: 20,000 lb.
pub const CH53D_HOOK: Hook = Hook { name: "CH-53D", limit: 20000.0 * LB, ult: 2.5, max_gross: None, at: None };

/// A load (`LOADS[type]`): mass (kg), areas front / side / top (m2), CG and sling apex above its base, pendant length,
/// the airspeed it rides steadily to (kt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub label: &'static str,
    pub mass: f64,
    pub a: [f64; 3],
    pub cg: f64,
    pub apex: f64,
    pub strop: f64,
    pub v_kt: f64,
}
/// `LOADS`.
pub const LOADS: [(&str, Load); 8] = [
    ("m151", Load { label: "M151A2", mass: 1100.0, a: [2.6, 4.6, 5.5], cg: 0.60, apex: 3.4, strop: 3.0, v_kt: 60.0 }),
    (
        "landrover",
        Load { label: "LAND ROVER 109", mass: 1530.0, a: [3.0, 5.6, 7.4], cg: 0.78, apex: 3.6, strop: 3.0, v_kt: 60.0 },
    ),
    ("hilux", Load { label: "HILUX", mass: 1360.0, a: [2.7, 5.4, 7.0], cg: 0.68, apex: 3.4, strop: 3.0, v_kt: 60.0 }),
    (
        "beetle",
        Load { label: "VW BEETLE", mass: 800.0, a: [2.2, 4.2, 5.8], cg: 0.52, apex: 3.2, strop: 3.0, v_kt: 60.0 },
    ),
    ("lada", Load { label: "LADA 2101", mass: 955.0, a: [2.2, 4.7, 6.1], cg: 0.54, apex: 3.2, strop: 3.0, v_kt: 60.0 }),
    (
        "m35",
        Load { label: "M35A2", mass: 13030.0 * LB, a: [6.5, 16.0, 16.0], cg: 1.05, apex: 4.9, strop: 4.0, v_kt: 70.0 },
    ),
    ("m113", Load { label: "M113A2", mass: 11343.0, a: [5.0, 10.5, 13.5], cg: 1.0, apex: 4.4, strop: 4.0, v_kt: 70.0 }),
    ("m60", Load { label: "M60A3", mass: 52617.0, a: [8.5, 21.0, 25.0], cg: 1.4, apex: 5.2, strop: 4.0, v_kt: 50.0 }),
];
/// `LOADS[type]` (`None` for an unknown type).
pub fn load(ty: &str) -> Option<Load> {
    LOADS.iter().find(|l| l.0 == ty).map(|l| l.1)
}
/// `loadOf(type, mass)`: the type's load (the M151 for an unknown type), with its mass replaced when one is given
/// (truthy).
pub fn load_of(ty: &str, mass: Option<f64>) -> Load {
    let l = load(ty).unwrap_or(LOADS[0].1);
    match mass {
        Some(ms) if crate::truthy(ms) => Load { mass: ms, ..l },
        _ => l,
    }
}
/// `n.toLocaleString('en-US')` for an integer-valued number: thousands separated by commas.
fn en_us(n: f64) -> String {
    let s = crate::jsfmt::to_fixed(n.abs(), 0);
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0.0 && n != 0.0 { format!("-{out}") } else { out }
}
/// `hookCheck(hook, load)`: '' or the reason, in kg and lb.
pub fn hook_check(hook: &Hook, load: &Load) -> String {
    if load.mass <= hook.limit {
        return String::new();
    }
    let lb = |v: f64| m::round(v / LB / 10.0) * 10.0;
    format!(
        "TOO HEAVY: {} {} KG ({} LB)  -  {} HOOK LIMIT {} KG ({} LB)",
        load.label,
        en_us(m::round(load.mass)),
        en_us(lb(load.mass)),
        hook.name,
        en_us(m::round(hook.limit)),
        en_us(lb(hook.limit))
    )
}

/// The sling's world (`env` of `step`).
pub struct SlingEnv<'a> {
    pub ground: &'a dyn Fn(f64, f64) -> f64,
    pub water: Option<&'a dyn Fn(f64, f64) -> bool>,
    /// `[x, z]` (m/s)
    pub wind: Option<[f64; 2]>,
    /// the rotor's downwash at the load (m/s, + down), `|| 0`
    pub wash: f64,
    pub hook_yaw: Option<f64>,
    /// the hook's rated load (kg; tested for truth) and ultimate factor (`|| 2.5`)
    pub limit: Option<f64>,
    pub ult: Option<f64>,
    /// no rope (jettisoned / falling)
    pub free: bool,
}

/// `createSling(o)`: the load's state.
#[derive(Clone, Debug, PartialEq)]
pub struct Sling {
    pub m: f64,
    pub strop: f64,
    pub lb: f64,
    pub l: f64,
    pub k: f64,
    pub c: f64,
    pub spec: Load,
    pub p: [f64; 3],
    pub v: [f64; 3],
    /// the force on the hook (world)
    pub f: [f64; 3],
    pub t: f64,
    pub tg: f64,
    pub tpeak: f64,
    pub taut: bool,
    pub ground: bool,
    pub wet: bool,
    pub depth: f64,
    pub g_n: f64,
    pub impact: f64,
    pub swing: [f64; 2],
    pub swing_deg: f64,
    pub yaw: f64,
    pub osc_ph: f64,
    pub air: f64,
    pub wash: f64,
    pub parted: bool,
    pub over: f64,
}

impl Sling {
    /// `createSling(o)`: the pendant stretches 8 % at 1 g and damps at 15 % of critical.
    pub fn new(o: Load) -> Self {
        let mm = o.mass;
        let lb = o.apex - o.cg;
        let strop = o.strop;
        let k = mm * G / (0.08 * strop);
        let c = 2.0 * 0.15 * (k * mm).sqrt();
        Sling {
            m: mm,
            strop,
            lb,
            l: strop + lb,
            k,
            c,
            spec: o,
            p: [0.0; 3],
            v: [0.0; 3],
            f: [0.0; 3],
            t: 0.0,
            tg: 0.0,
            tpeak: 0.0,
            taut: false,
            ground: false,
            wet: false,
            depth: 0.0,
            g_n: 0.0,
            impact: 0.0,
            swing: [0.0; 2],
            swing_deg: 0.0,
            yaw: 0.0,
            osc_ph: 0.0,
            air: 0.0,
            wash: 0.0,
            parted: false,
            over: 0.0,
        }
    }
    /// `place(x, gy, z, yaw)`: the load at rest on the ground.
    pub fn place(&mut self, x: f64, gy: f64, z: f64, yaw: f64) {
        self.p = [x, gy + self.spec.cg, z];
        self.v = [0.0; 3];
        self.yaw = yaw;
        self.t = 0.0;
        self.tpeak = 0.0;
        self.parted = false;
        self.over = 0.0;
        self.impact = 0.0;
    }
    pub fn pendulum_period(&self) -> f64 {
        2.0 * PI * (self.l / G).sqrt()
    }

    /// `step(h, hp, hv, env)`: one substep with the hook at `hp` moving at `hv` (world); returns the force the rope
    /// puts on the hook (world, N).
    pub fn step(&mut self, h: f64, hp: [f64; 3], hv: [f64; 3], env: &SlingEnv) -> [f64; 3] {
        let o = self.spec;
        let mm = self.m;
        let (k, c) = (self.k, self.c);
        let p = &mut self.p;
        let v = &mut self.v;
        let mut fx = 0.0;
        let mut fy = -mm * G;
        let mut fz = 0.0;
        self.f = [0.0; 3];
        // ---- the pendant (pulls only)
        let dx = p[0] - hp[0];
        let dy = p[1] - hp[1];
        let dz = p[2] - hp[2];
        let d = m::hypot3(dx, dy, dz);
        let d = if crate::truthy(d) { d } else { 1e-6 };
        let ux = dx / d;
        let uy = dy / d;
        let uz = dz / d;
        self.t = 0.0;
        self.taut = false;
        if !env.free && d > self.l {
            let rate = (v[0] - hv[0]) * ux + (v[1] - hv[1]) * uy + (v[2] - hv[2]) * uz;
            self.t = max(0.0, k * (d - self.l) + c * rate);
            self.taut = self.t > 0.0;
            fx -= self.t * ux;
            fy -= self.t * uy;
            fz -= self.t * uz;
            self.f = [self.t * ux, self.t * uy, self.t * uz];
        }
        self.tg = self.t / (mm * G);
        // the weak link: a snatch past the hook's ultimate load parts the load (it falls)
        if let Some(limit) = env.limit
            && crate::truthy(limit)
            && !env.free
        {
            let ult = match env.ult {
                Some(u) if crate::truthy(u) => u,
                _ => 2.5,
            };
            if self.t > limit * G * ult {
                self.over += h;
                if self.over > 0.06 {
                    self.parted = true;
                }
            } else {
                self.over = max(0.0, self.over - h);
            }
        }
        // ---- the air: wind, downwash, the load's own motion; a bluff body on its front / side / top areas
        let (wx, wz) = match env.wind {
            Some(w) => (w[0], w[1]),
            None => (0.0, 0.0),
        };
        let wash = env.wash;
        self.wash = wash;
        let ax = v[0] - wx;
        let ay = v[1] + wash;
        let az = v[2] - wz;
        let vv = m::hypot3(ax, ay, az);
        if vv > 0.05 {
            let vh = m::hypot2(ax, az);
            let cs = m::cos(self.yaw);
            let sn = m::sin(self.yaw);
            let along = if vh > 0.01 { ((ax * -sn + az * -cs) / vh).abs() } else { 1.0 };
            let ah = o.a[0] * along + o.a[1] * (1.0 - along);
            let fh = vh / vv;
            let fv = ay.abs() / vv;
            let a = ah * fh * fh + o.a[2] * fv * fv;
            let q = 0.5 * RHO * vv;
            fx -= q * a * ax;
            fy -= q * a * ay;
            fz -= q * a * az;
            // flying a bluff load faster than it rides steadily: it sails and oscillates sideways
            let vlim = o.v_kt / KT;
            let r = vh / vlim;
            self.air = vh;
            if r > 0.75 && vh > 1.0 {
                self.osc_ph += h * (G / self.l).sqrt() * (1.0 + 0.04 * m::sin(self.osc_ph * 0.13));
                let amp = 0.25 * (r * r - 0.56) * 0.5 * RHO * vh * vh * o.a[0];
                let s = m::sin(self.osc_ph);
                fx += amp * s * (-az / vh);
                fz += amp * s * (ax / vh);
            }
        } else {
            self.air = 0.0;
        }
        // ---- the ground under the load (its wheels / tracks), and the sea
        let gy = (env.ground)(p[0], p[2]);
        let bottom = p[1] - o.cg;
        let pen = gy - bottom;
        self.ground = false;
        self.g_n = 0.0;
        if pen > 0.0 {
            let kg = mm * 900.0;
            let cg = 2.0 * (kg * mm).sqrt() * 0.7;
            if v[1] < -0.5 && self.impact < -v[1] {
                self.impact = -v[1];
            }
            let n = max(0.0, kg * min(pen, 0.4) - cg * v[1] + (if pen > 0.4 { mm * 400.0 * (pen - 0.4) } else { 0.0 }));
            fy += n;
            self.ground = true;
            self.g_n = n;
            // friction: holds it still (deadbeat), up to mu N
            let vh = m::hypot2(v[0], v[2]);
            if vh > 1e-4 {
                let want = mm * vh / h * 0.5;
                let f = min(want, 0.7 * n);
                fx -= f * v[0] / vh;
                fz -= f * v[2] / vh;
            }
        }
        let wet = env.water.is_some_and(|w| w(p[0], p[2])) && bottom < 0.0;
        self.wet = wet;
        self.depth = if wet { min(-bottom, 3.0) } else { 0.0 };
        if wet {
            let sub = min(1.0, -bottom / (o.cg * 2.2));
            fy += mm * G * 0.35 * sub; // displaced water (a vehicle floats a little)
            fx -= 900.0 * o.a[0] * v[0] * sub;
            fy -= 900.0 * o.a[2] * v[1] * sub;
            fz -= 900.0 * o.a[0] * v[2] * sub;
        }
        // ---- integrate (semi-implicit)
        v[0] += fx / mm * h;
        v[1] += fy / mm * h;
        v[2] += fz / mm * h;
        p[0] += v[0] * h;
        p[1] += v[1] * h;
        p[2] += v[2] * h;
        self.tpeak = max(self.tpeak * m::exp(-h / 3.0), self.t);
        // swing: the pendant's angle from the vertical (world x / z components, rad)
        self.swing = [m::atan2(p[0] - hp[0], hp[1] - p[1]), m::atan2(p[2] - hp[2], hp[1] - p[1])];
        self.swing_deg = m::hypot2(self.swing[0], self.swing[1]) * 180.0 / PI;
        // the load's yaw: weathervanes slowly toward the bridle's heading
        if let Some(hy) = env.hook_yaw
            && !self.ground
        {
            let mut e = hy - self.yaw;
            e = m::atan2(m::sin(e), m::cos(e));
            self.yaw += e * min(1.0, h * 0.25);
        }
        self.f
    }
}

/// `coupledPeriod(M, m, L)`: the coupled two-body pendulum's period.
pub fn coupled_period(big_m: f64, mm: f64, l: f64) -> f64 {
    2.0 * PI / (G * (big_m + mm) / (big_m * l)).sqrt()
}

/// sling.js `qrot(q, v)`: v rotated by q (written out, not three's applyQuaternion: the same expressions).
pub fn qrot(q: ngc_core::three::Quaternion, v: [f64; 3]) -> [f64; 3] {
    let (x, y, z) = (v[0], v[1], v[2]);
    let (qx, qy, qz, qw) = (q.x, q.y, q.z, q.w);
    let ix = qw * x + qy * z - qz * y;
    let iy = qw * y + qz * x - qx * z;
    let iz = qw * z + qx * y - qy * x;
    let iw = -qx * x - qy * y - qz * z;
    [
        ix * qw + iw * -qx + iy * -qz - iz * -qy,
        iy * qw + iw * -qy + iz * -qx - ix * -qz,
        iz * qw + iw * -qz + ix * -qy - iy * -qx,
    ]
}

/// `envOf(H, S)`: hands the sling's world for this substep to the callback.
pub type EnvOf<'a> = dyn FnMut(&HueySim, &Sling, &mut dyn FnMut(&SlingEnv)) + 'a;

/// What [`SlingHook`] last saw (`ext.hp`, `ext.hv`): the hook's world position and velocity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HookSeen {
    pub hp: [f64; 3],
    pub hv: [f64; 3],
}

/// The hook of a hueyfm.js airframe at `at` (three body axes): `hookExt(getSling, at, envOf)`'s closure, the Huey's
/// `env.ext` in its 240 Hz substep. The rope's pull on the hook goes into the airframe's world force `fw` and its torque
/// about the CG `tw`. `sling` is `getSling()` (`None`: nothing on the hook); `env_of(H, S)` gives the sling's world for
/// this substep and is called with the sling borrowed.
pub fn hook_ext_step(
    h: f64,
    hh: &HueySim,
    fw: &mut Vector3,
    tw: &mut Vector3,
    at: [f64; 3],
    sling: Option<&mut Sling>,
    env_of: &mut EnvOf,
    seen: &mut HookSeen,
) {
    let Some(s) = sling else { return };
    let r = qrot(hh.q, at);
    let w = qrot(hh.q, [hh.w.x, hh.w.y, hh.w.z]); // lever (world) and the world angular velocity
    let hp = [hh.pos.x + r[0], hh.pos.y + r[1], hh.pos.z + r[2]];
    let hv = [
        hh.vel.x + w[1] * r[2] - w[2] * r[1],
        hh.vel.y + w[2] * r[0] - w[0] * r[2],
        hh.vel.z + w[0] * r[1] - w[1] * r[0],
    ];
    let mut f = [0.0; 3];
    let snap = s.clone();
    env_of(hh, &snap, &mut |env| f = s.step(h, hp, hv, env));
    fw.x += f[0];
    fw.y += f[1];
    fw.z += f[2];
    tw.x += r[1] * f[2] - r[2] * f[1];
    tw.y += r[2] * f[0] - r[0] * f[2];
    tw.z += r[0] * f[1] - r[1] * f[0];
    *seen = HookSeen { hp, hv };
}

/// `ext.hookWorld(H)`: the hook's world position.
pub fn hook_world(hh: &HueySim, at: [f64; 3]) -> [f64; 3] {
    let r = qrot(hh.q, at);
    [hh.pos.x + r[0], hh.pos.y + r[1], hh.pos.z + r[2]]
}

/// A sling on a hook, ready to be the Huey's `env.ext` (`hookExt`): the load in a `RefCell` (the flight model calls its
/// hook through `&`), the sling's world from `env_of`.
pub struct SlingHook<'a> {
    pub at: [f64; 3],
    pub sling: RefCell<Option<Sling>>,
    pub env_of: RefCell<Box<EnvOf<'a>>>,
    pub seen: RefCell<HookSeen>,
}
impl<'a> SlingHook<'a> {
    pub fn new(at: [f64; 3], sling: Option<Sling>, env_of: Box<EnvOf<'a>>) -> Self {
        SlingHook {
            at,
            sling: RefCell::new(sling),
            env_of: RefCell::new(env_of),
            seen: RefCell::new(HookSeen::default()),
        }
    }
    /// The `env.ext` callback.
    pub fn ext(&self, h: f64, hh: &HueySim, fw: &mut Vector3, tw: &mut Vector3) {
        let mut s = self.sling.borrow_mut();
        let mut e = self.env_of.borrow_mut();
        hook_ext_step(h, hh, fw, tw, self.at, s.as_mut(), &mut **e, &mut self.seen.borrow_mut());
    }
}

/// `downwashAt(H, R, px, pz)`: the rotor's downwash at a point below the disc (m/s, + down).
pub fn downwash_at(hh: &HueySim, r: f64, px: f64, pz: f64) -> f64 {
    let vi = max(0.0, if crate::truthy(hh.li) { hh.li } else { 0.0 })
        * max(if crate::truthy(hh.omega) { hh.omega } else { 0.0 }, 0.0)
        * r;
    let sp = m::hypot2(hh.vel.x, hh.vel.z);
    let d = m::hypot2(px - hh.pos.x, pz - hh.pos.z);
    let under = max(0.0, 1.0 - max(0.0, d - r * 0.6) / (r * 0.6));
    2.0 * vi * under * max(0.0, 1.0 - sp / 12.0)
}
