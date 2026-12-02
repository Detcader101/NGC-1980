//! units/runaway/hovertank.js: the RW-7 hover tank, a ducted-fan air-cushion vehicle as a 6-DOF rigid body: four lift
//! fans into four skirt cells (each cell's pressure from its fan curve against the hem's leakage, solved by bisection),
//! skirt contact, thrust vectoring with no grip (turns drift), an active attitude and ride trim, turret weight shift,
//! coilgun recoil, drag and a speed governor. Damage through the hit contract (two dice: the gun behind a holed
//! turret, the fan behind a holed side or rear).

use ngc_core::jsmath::{acos, asin, atan2, cos, hypot2, hypot3, hypot4, max, min, sign, sin};

use super::Ground;
use super::hit::{HitIn, machine_damage, normalize_hit};
use crate::dice::Dice;

/// `RW7`: the machine's numbers (DESIGN values).
pub mod spec {
    pub const G: f64 = 9.81;
    pub const RHO: f64 = 1.225;
    pub const MASS: f64 = 16500.0;
    pub const L: f64 = 7.8;
    pub const W: f64 = 3.9;
    pub const HULL_H: f64 = 1.25;
    pub const I: [f64; 3] = [26000.0, 105000.0, 92000.0];
    pub const CELLS: [[f64; 2]; 4] = [[-0.95, 1.9], [0.95, 1.9], [-0.95, -1.9], [0.95, -1.9]];
    pub const CELL_A: f64 = 6.4;
    pub const CELL_PERIM: f64 = 10.2;
    pub const CD_LEAK: f64 = 0.6;
    pub const PMAX: f64 = 14000.0;
    pub const QMAX: f64 = 620.0;
    pub const PLENUM_T: f64 = 0.03;
    pub const GAP_T: f64 = 0.42;
    pub const SKIRT_Y: f64 = -0.55;
    pub const SKIRT_K: f64 = 2.4e6;
    pub const SKIRT_D: f64 = 1.6e5;
    pub const SKIRT_MU: f64 = 0.45;
    pub const VEC_MAX: f64 = 0.45;
    pub const YAW_MAX: f64 = 0.75;
    pub const CDA: [f64; 3] = [7.5, 4.0, 18.0];
    pub const TOP: f64 = 19.0;
    pub const TURRET_MASS: f64 = 3800.0;
    pub const TURRET_Y: f64 = 0.83;
    pub const TURRET_OFF: f64 = 0.55;
    pub const RECOIL: f64 = 7200.0;
    /// `HP`: hull, turret, fan, skirt, weapon, pd
    pub const HP_HULL: f64 = 420.0;
    pub const HP_TURRET: f64 = 220.0;
    pub const HP_FAN: f64 = 70.0;
    pub const HP_SKIRT: f64 = 60.0;
    pub const HP_WEAPON: f64 = 90.0;
    pub const HP_PD: f64 = 40.0;
}
use spec as R;

/// `RW7.ARMOUR[part] ?? 60`.
pub fn armour(part: &str) -> f64 {
    match part {
        "front" => 120.0,
        "side" => 60.0,
        "rear" => 40.0,
        "top" => 30.0,
        "turret" => 140.0,
        "fan" => 20.0,
        "skirt" => 5.0,
        _ => 60.0,
    }
}

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
fn ang_diff(a: f64, b: f64) -> f64 {
    super::strider::ang_diff(a, b)
}
#[inline]
fn or(x: f64, d: f64) -> f64 {
    if x != 0.0 && !x.is_nan() { x } else { d }
}
/// `qmul(a, b)`: [x, y, z, w].
pub fn qmul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let x = a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1];
    let y = a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0];
    let z = a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3];
    let w = a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2];
    [x, y, z, w]
}
/// `qrot(q, v)`: v rotated by q.
pub fn qrot(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let [x, y, z, w] = q;
    let ix = w * v[0] + y * v[2] - z * v[1];
    let iy = w * v[1] + z * v[0] - x * v[2];
    let iz = w * v[2] + x * v[1] - y * v[0];
    let iw = -x * v[0] - y * v[1] - z * v[2];
    [ix * w + iw * -x + iy * -z - iz * -y, iy * w + iw * -y + iz * -x - ix * -z, iz * w + iw * -z + ix * -y - iy * -x]
}
pub fn qconj(q: [f64; 4]) -> [f64; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}
fn qnorm(q: [f64; 4]) -> [f64; 4] {
    let l = or(hypot4(q[0], q[1], q[2], q[3]), 1.0);
    [q[0] / l, q[1] / l, q[2] / l, q[3] / l]
}
/// `qFromYaw(y)`.
pub fn q_from_yaw(y: f64) -> [f64; 4] {
    [0.0, sin(y / 2.0), 0.0, cos(y / 2.0)]
}

/// `cmd`: manual (`lift`, `fwd`, `strafe`, `yaw`) or the autopilot (`vx`, `vz`, `face`); the turret (`aimAt` a world
/// point, or `turret` a world yaw) and `gun` (pitch).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cmd {
    pub lift: Option<f64>,
    pub fwd: f64,
    pub strafe: f64,
    pub yaw: f64,
    /// `vx` / `vz` (the autopilot when given)
    pub v: Option<[f64; 2]>,
    pub face: Option<f64>,
    pub aim_at: Option<[f64; 3]>,
    pub turret: Option<f64>,
    pub gun: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Fire,
    Hit { part: String, dmg: f64, pen: bool },
    Destroyed,
}

/// `T.hp`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hp {
    pub hull: f64,
    pub turret: f64,
    pub fan: f64,
    pub skirt: f64,
    pub weapon: f64,
    pub pd: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub min_gap: f64,
    pub max_tilt: f64,
    pub scrape: f64,
}

/// `createHoverTank()`.
#[derive(Clone, Debug, PartialEq)]
pub struct HoverTank {
    pub id: u64,
    pub p: [f64; 3],
    pub v: [f64; 3],
    pub q: [f64; 4],
    /// body axes: x pitch, y yaw, z roll
    pub w: [f64; 3],
    pub v_int: [f64; 2],
    pub att_i: [f64; 2],
    pub fan: [f64; 4],
    pub fan_cmd: [f64; 4],
    pub press: [f64; 4],
    pub gap: [f64; 4],
    pub gap_rate: [f64; 4],
    pub contact: [f64; 4],
    pub turret_yaw: f64,
    pub gun_pitch: f64,
    pub turret_tgt: f64,
    pub gun_tgt: f64,
    pub hp: Hp,
    pub fan_hp: [f64; 4],
    pub alive: bool,
    pub events: Vec<Event>,
    pub time: f64,
    pub lift: f64,
    pub speed: f64,
    pub drift: f64,
    pub vec: [f64; 2],
    pub recoil: f64,
    pub charge: f64,
    pub pd_cool: f64,
    pub stats: Stats,
    /// `T.rideI` (undefined until the first substep)
    pub ride_i: Option<f64>,
}

impl HoverTank {
    pub fn new(id: u64) -> HoverTank {
        HoverTank {
            id,
            p: [0.0; 3],
            v: [0.0; 3],
            q: [0.0, 0.0, 0.0, 1.0],
            w: [0.0; 3],
            v_int: [0.0; 2],
            att_i: [0.0; 2],
            fan: [1.0; 4],
            fan_cmd: [1.0; 4],
            press: [0.0; 4],
            gap: [0.4; 4],
            gap_rate: [0.0; 4],
            contact: [0.0; 4],
            turret_yaw: 0.0,
            gun_pitch: 0.0,
            turret_tgt: 0.0,
            gun_tgt: 0.0,
            hp: Hp {
                hull: R::HP_HULL,
                turret: R::HP_TURRET,
                fan: R::HP_FAN,
                skirt: R::HP_SKIRT,
                weapon: R::HP_WEAPON,
                pd: R::HP_PD,
            },
            fan_hp: [R::HP_FAN; 4],
            alive: true,
            events: Vec::new(),
            time: 0.0,
            lift: 1.0,
            speed: 0.0,
            drift: 0.0,
            vec: [0.0; 2],
            recoil: 0.0,
            charge: 1.0,
            pd_cool: 0.0,
            stats: Stats { min_gap: 9.0, max_tilt: 0.0, scrape: 0.0 },
            ride_i: None,
        }
    }

    /// `T.place(x, z, yaw, env)`: on the cushion, parallel to the ground under it.
    pub fn place(&mut self, x: f64, z: f64, yaw: f64, env: &dyn Ground) {
        let (fx, fz) = (-sin(yaw) * 3.0, -cos(yaw) * 3.0);
        let (rx, rz) = (cos(yaw) * 1.8, -sin(yaw) * 1.8);
        let pt = atan2(env.height(x + fx, z + fz) - env.height(x - fx, z - fz), 6.0);
        let rl = atan2(env.height(x - rx, z - rz) - env.height(x + rx, z + rz), 3.6);
        self.q = qmul(
            qmul(q_from_yaw(yaw), [sin(pt / 2.0), 0.0, 0.0, cos(pt / 2.0)]),
            [0.0, 0.0, sin(-rl / 2.0), cos(rl / 2.0)],
        );
        self.p = [x, env.height(x, z) - R::SKIRT_Y + R::GAP_T, z];
        self.v = [0.0; 3];
        self.w = [0.0; 3];
        self.v_int = [0.0; 2];
        self.press = [6300.0; 4];
        self.gap = [R::GAP_T; 4];
        self.gap_rate = [0.0; 4];
    }

    /// `T.yaw`.
    pub fn yaw(&self) -> f64 {
        let f = qrot(self.q, [0.0, 0.0, -1.0]);
        atan2(-f[0], -f[2])
    }
    pub fn up(&self) -> [f64; 3] {
        qrot(self.q, [0.0, 1.0, 0.0])
    }
    pub fn forward(&self) -> [f64; 3] {
        qrot(self.q, [0.0, 0.0, -1.0])
    }
    /// `T.toWorld(l)`.
    pub fn to_world(&self, l: [f64; 3]) -> [f64; 3] {
        let o = qrot(self.q, l);
        [o[0] + self.p[0], o[1] + self.p[1], o[2] + self.p[2]]
    }
    pub fn tilt(&self) -> f64 {
        let u = self.up();
        acos(clamp(u[1], -1.0, 1.0))
    }
    /// `T.muzzle()`.
    pub fn muzzle(&self) -> [f64; 3] {
        let (c, s, cp) = (cos(self.turret_yaw), sin(self.turret_yaw), cos(self.gun_pitch));
        let l = 6.15;
        self.to_world([-0.25 - s * cp * l, R::TURRET_Y + 0.25 + sin(self.gun_pitch) * l, -0.2 - c * cp * l])
    }
    /// `T.gunDir()`.
    pub fn gun_dir(&self) -> [f64; 3] {
        let (c, s, cp) = (cos(self.turret_yaw), sin(self.turret_yaw), cos(self.gun_pitch));
        qrot(self.q, [-s * cp, sin(self.gun_pitch), -c * cp])
    }
    /// `T.fire()`: the coilgun's recoil (the caller spawns the slug).
    pub fn fire(&mut self) -> bool {
        if self.charge < 1.0 || self.hp.weapon <= 0.0 || !self.alive {
            return false;
        }
        self.charge = 0.0;
        let d = self.gun_dir();
        for k in 0..3 {
            self.v[k] -= d[k] * R::RECOIL / R::MASS;
        }
        let db = qrot(qconj(self.q), d);
        let arm = R::TURRET_Y + 0.25;
        self.w[0] += -db[2] * R::RECOIL * arm / R::I[0] * -1.0;
        self.w[2] += db[0] * R::RECOIL * arm / R::I[2];
        self.events.push(Event::Fire);
        true
    }
    /// `T.hit(raw)` (`raw.fan`: the fan a 'fan' hit strikes): the part, damage, penetration (`None`: destroyed).
    pub fn hit(&mut self, raw: &HitIn, fan: Option<usize>, dice: &mut dyn Dice) -> Option<(String, f64, bool)> {
        let h = normalize_hit(raw);
        if !self.alive {
            return None;
        }
        let db = qrot(qconj(self.q), h.direction);
        let mut part = match &h.part {
            Some(p) if !p.is_empty() => p.clone(),
            _ => {
                if db[1] < -0.6 {
                    "top".into()
                } else if db[2].abs() > db[0].abs() {
                    if db[2] > 0.0 { "front".into() } else { "rear".into() }
                } else {
                    "side".into()
                }
            }
        };
        if part == "top"
            && let Some(pt) = h.point
            && pt[1] > self.p[1] + 0.9
        {
            part = "turret".into();
        }
        let (dmg, pen, _, _) = machine_damage(&h, armour(&part), None, 1.0 / 400.0);
        if part == "turret" {
            self.hp.turret -= dmg;
            if pen && dice.random() < 0.3 {
                self.hp.weapon -= dmg;
            }
        } else if part == "fan" {
            let i = fan.unwrap_or(0);
            self.fan_hp[i] = max(0.0, self.fan_hp[i] - dmg);
        } else {
            self.hp.hull -= dmg;
        }
        if pen && (part == "side" || part == "rear") {
            let i = (dice.random() * 4.0).floor() as usize;
            self.fan_hp[i] = max(0.0, self.fan_hp[i] - dmg * 0.4);
        }
        for k in 0..3 {
            self.v[k] += h.direction[k] * h.impulse / R::MASS;
        }
        if self.hp.hull <= 0.0 || self.hp.turret <= 0.0 {
            self.kill();
        }
        self.events.push(Event::Hit { part: part.clone(), dmg, pen });
        Some((part, dmg, pen))
    }
    pub fn kill(&mut self) {
        if !self.alive {
            return;
        }
        self.alive = false;
        self.events.push(Event::Destroyed);
    }

    /// `T.step(dt, cmd, env)`: substeps at 240 Hz; the events since the last step.
    pub fn step(&mut self, dt: f64, cmd: &Cmd, env: &dyn Ground) -> Vec<Event> {
        let n = max(1.0, (dt / (1.0 / 240.0)).ceil());
        let h = dt / n;
        let mut i = 0.0;
        while i < n {
            self.sub(h, cmd, env);
            i += 1.0;
        }
        std::mem::take(&mut self.events)
    }

    /// `T.pointVel(lp)`: a local point's world velocity.
    pub fn point_vel(&self, lp: [f64; 3]) -> [f64; 3] {
        let wb = self.w;
        let cr = [wb[1] * lp[2] - wb[2] * lp[1], wb[2] * lp[0] - wb[0] * lp[2], wb[0] * lp[1] - wb[1] * lp[0]];
        let cw = qrot(self.q, cr);
        [self.v[0] + cw[0], self.v[1] + cw[1], self.v[2] + cw[2]]
    }

    fn sub(&mut self, h: f64, cmd: &Cmd, env: &dyn Ground) {
        let g = R::G;
        self.time += h;
        self.charge = min(1.0, self.charge + h / 5.5);
        self.pd_cool = max(0.0, self.pd_cool - h);
        let yaw = self.yaw();
        // ---- controls
        let (mut fwd, mut str, mut yr) = (cmd.fwd, cmd.strafe, cmd.yaw);
        let mut fwd_p = fwd;
        let fwd_w = self.forward();
        let rgt_w = qrot(self.q, [1.0, 0.0, 0.0]);
        if let Some([cvx, cvz]) = cmd.v {
            let ex = cvx - self.v[0];
            let ez = cvz - self.v[2];
            self.v_int[0] = clamp(self.v_int[0] + ex * h * 1.2, -5.0, 5.0);
            self.v_int[1] = clamp(self.v_int[1] + ez * h * 1.2, -5.0, 5.0);
            let ax = clamp(ex * 0.9 + self.v_int[0], -5.0, 5.0);
            let az = clamp(ez * 0.9 + self.v_int[1], -5.0, 5.0);
            fwd = (ax * fwd_w[0] + az * fwd_w[2]) / (R::VEC_MAX * g);
            str = (ax * rgt_w[0] + az * rgt_w[2]) / (R::VEC_MAX * g);
            fwd_p = (clamp(ex * 0.9, -5.0, 5.0) * fwd_w[0] + clamp(ez * 0.9, -5.0, 5.0) * fwd_w[2]) / (R::VEC_MAX * g);
            let sp = hypot2(cvx, cvz);
            let face = cmd.face.unwrap_or(if sp > 1.0 { atan2(-cvx, -cvz) } else { yaw });
            yr = clamp(ang_diff(yaw, face) * 1.6, -1.0, 1.0);
        }
        let vl = hypot2(fwd, str);
        if vl > 1.0 {
            fwd /= vl;
            str /= vl;
        }
        self.vec = [fwd, str];
        let lift_cmd = cmd.lift.unwrap_or(1.0);
        // ---- attitude trim
        let f = fwd_w;
        let pitch = asin(clamp(f[1], -1.0, 1.0));
        let right = rgt_w;
        let roll = asin(clamp(-right[1], -1.0, 1.0));
        let yaw_h = yaw;
        let (hfx, hfz) = (-sin(yaw_h) * 3.0, -cos(yaw_h) * 3.0);
        let (hrx, hrz) = (cos(yaw_h) * 1.8, -sin(yaw_h) * 1.8);
        let p = self.p;
        let g_p = atan2(env.height(p[0] + hfx, p[2] + hfz) - env.height(p[0] - hfx, p[2] - hfz), 6.0);
        let g_r = atan2(env.height(p[0] - hrx, p[2] - hrz) - env.height(p[0] + hrx, p[2] + hrz), 3.6);
        let tp = clamp(g_p * 0.9 - clamp(fwd_p, -1.0, 1.0) * 0.04, -0.45, 0.45);
        let tr = clamp(g_r * 0.9, -0.45, 0.45);
        self.att_i[0] = clamp(self.att_i[0] + (pitch - tp) * h * 4.0, -1.0, 1.0);
        self.att_i[1] = clamp(self.att_i[1] + (roll - tr) * h * 4.0, -1.0, 1.0);
        let ep = (pitch - tp) * 2.2 + self.att_i[0] + self.w[0] * 0.55;
        let er = (roll - tr) * 2.2 + self.att_i[1] - self.w[2] * 0.55;
        for i in 0..4 {
            let [cx, cz] = R::CELLS[i];
            let front = if cz < 0.0 { 1.0 } else { -1.0 };
            let right_side = if cx > 0.0 { 1.0 } else { -1.0 };
            if i == 0 {
                let mg = (self.gap[0] + self.gap[1] + self.gap[2] + self.gap[3]) / 4.0;
                self.ride_i = Some(clamp(or(self.ride_i.unwrap_or(0.0), 0.0) + (R::GAP_T - mg) * h * 0.8, -0.25, 0.3));
            }
            let ride_i = self.ride_i.unwrap();
            let ride = 0.5 * (R::GAP_T - self.gap[i]) - 0.35 * self.gap_rate[i] + ride_i;
            self.fan_cmd[i] = clamp(lift_cmd * (0.78 + ride - ep * front * 0.25 + er * right_side * 0.25), 0.0, 1.0);
            let alive = if self.fan_hp[i] > 0.0 && self.alive { 1.0 } else { 0.0 };
            self.fan[i] += clamp(self.fan_cmd[i] * alive - self.fan[i], -h / 0.15, h / 0.12);
        }
        // ---- forces (world) and moments (body)
        let mut ff = [0.0, -R::MASS * g, 0.0];
        let mut mm = [0.0; 3];
        let qi = qconj(self.q);
        let add_at = |ff: &mut [f64; 3], mm: &mut [f64; 3], fw: [f64; 3], lp: [f64; 3]| {
            ff[0] += fw[0];
            ff[1] += fw[1];
            ff[2] += fw[2];
            let fb = qrot(qi, fw);
            mm[0] += lp[1] * fb[2] - lp[2] * fb[1];
            mm[1] += lp[2] * fb[0] - lp[0] * fb[2];
            mm[2] += lp[0] * fb[1] - lp[1] * fb[0];
        };
        self.lift = 0.0;
        let mut scrape = 0.0;
        for i in 0..4 {
            let [cx, cz] = R::CELLS[i];
            let lp = [cx, R::SKIRT_Y, cz];
            let wp = self.to_world(lp);
            let mut gg: f64 = 1e9;
            for (ox, oz) in [(0.0, 0.0), (0.8, 0.9), (-0.8, 0.9), (0.8, -0.9), (-0.8, -0.9)] {
                let pp = self.to_world([cx + ox, R::SKIRT_Y, cz + oz]);
                gg = min(gg, pp[1] - env.height(pp[0], pp[2]));
            }
            let gw = wp[1] - env.height(wp[0], wp[2]);
            let gg = min(gg * 0.6 + gw * 0.4, gw);
            let gdot = clamp((gg - self.gap[i]) / h, -6.0, 6.0);
            self.gap_rate[i] += (gdot - self.gap_rate[i]) * min(1.0, h / 0.03);
            self.gap[i] = gg;
            self.stats.min_gap = min(self.stats.min_gap, gg);
            let n = self.fan[i];
            let leak_a = R::CELL_PERIM * max(0.004, gg) * R::CD_LEAK;
            let mut lo = 0.0;
            let mut hi = (R::PMAX * max(n, 1e-3)).sqrt();
            let pump = R::CELL_A * self.gap_rate[i] * 1.0;
            for _ in 0..18 {
                let m = (lo + hi) / 2.0;
                let pp = m * m;
                if R::QMAX * n * (1.0 - pp / R::PMAX) > leak_a * (2.0 * pp / R::RHO).sqrt() + pump {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            if pump < 0.0 && lo >= hi - 1e-6 {
                lo = R::PMAX.sqrt();
            }
            let pe = lo * lo;
            self.press[i] += (pe - self.press[i]) * min(1.0, h / R::PLENUM_T);
            let up = self.up();
            let l = self.press[i] * R::CELL_A;
            self.lift += l;
            add_at(&mut ff, &mut mm, [up[0] * l, up[1] * l, up[2] * l], [cx, R::SKIRT_Y, cz]);
            self.contact[i] = 0.0;
            if gg < 0.05 {
                let pen = 0.05 - gg;
                let vel = self.point_vel([cx, R::SKIRT_Y, cz]);
                let nrm = env.normal(wp[0], wp[2]).unwrap_or([0.0, 1.0, 0.0]);
                let vn = vel[0] * nrm[0] + vel[1] * nrm[1] + vel[2] * nrm[2];
                let nn = max(0.0, R::SKIRT_K * pen * pen * 8.0 - R::SKIRT_D * vn * min(1.0, pen * 10.0));
                self.contact[i] = nn;
                scrape += nn;
                let vt = [vel[0] - vn * nrm[0], vel[1] - vn * nrm[1], vel[2] - vn * nrm[2]];
                let vtl = or(hypot3(vt[0], vt[1], vt[2]), 1.0);
                let fr = min(R::SKIRT_MU * nn, R::MASS * 0.25 * vtl / h * 0.1);
                add_at(
                    &mut ff,
                    &mut mm,
                    [nrm[0] * nn - vt[0] / vtl * fr, nrm[1] * nn - vt[1] / vtl * fr, nrm[2] * nn - vt[2] / vtl * fr],
                    [cx, R::SKIRT_Y, cz],
                );
            }
        }
        self.stats.scrape = scrape;
        let fl = (self.fan[0] + self.fan[1] + self.fan[2] + self.fan[3]) / 4.0;
        let vf = R::VEC_MAX * R::MASS * g * min(1.15, fl / 0.78);
        for k in 0..3 {
            ff[k] += (fwd_w[k] * fwd + rgt_w[k] * str) * vf;
        }
        let yaw_rate_cmd = yr * R::YAW_MAX;
        let yaw_torq_max = R::I[1] * 1.2 * fl;
        mm[1] += clamp((yaw_rate_cmd - self.w[1]) * R::I[1] * 3.0, -yaw_torq_max, yaw_torq_max);
        let tm = R::TURRET_MASS * g * R::TURRET_OFF;
        mm[0] += tm * (1.0 - cos(self.turret_yaw));
        mm[2] += tm * sin(self.turret_yaw);
        let vb = qrot(qi, self.v);
        let q2 = 0.5 * R::RHO;
        let db = [
            -sign(vb[0]) * q2 * R::CDA[2] * vb[0] * vb[0] - vb[0] * 900.0,
            -sign(vb[1]) * q2 * R::CDA[1] * vb[1] * vb[1] * 6.0,
            -sign(vb[2]) * q2 * R::CDA[0] * vb[2] * vb[2] - vb[2] * 500.0,
        ];
        let dw = qrot(self.q, db);
        for k in 0..3 {
            ff[k] += dw[k];
        }
        let sp = hypot2(self.v[0], self.v[2]);
        if sp > R::TOP {
            let k = (sp - R::TOP) * R::MASS * 8.0;
            ff[0] -= self.v[0] / sp * k;
            ff[2] -= self.v[2] / sp * k;
        }
        mm[0] -= self.w[0] * 9000.0;
        mm[1] -= self.w[1] * 18000.0;
        mm[2] -= self.w[2] * 9000.0;
        for k in 0..3 {
            self.v[k] += ff[k] / R::MASS * h;
            self.p[k] += self.v[k] * h;
        }
        for k in 0..3 {
            self.w[k] += mm[k] / R::I[k] * h;
        }
        let dq = [self.w[0] * h / 2.0, self.w[1] * h / 2.0, self.w[2] * h / 2.0, 1.0];
        self.q = qnorm(qmul(self.q, dq));
        let gy = env.height(self.p[0], self.p[2]);
        if self.p[1] < gy + 0.25 {
            self.p[1] = gy + 0.25;
            if self.v[1] < 0.0 {
                self.v[1] = 0.0;
            }
        }
        // ---- turret / gun slew
        if let Some(a) = cmd.aim_at {
            let o = self.to_world([-0.25, R::TURRET_Y + 0.25, -0.2]);
            let l = qrot(qconj(self.q), [a[0] - o[0], a[1] - o[1], a[2] - o[2]]);
            self.turret_tgt = atan2(-l[0], -l[2]);
            self.gun_tgt = clamp(atan2(l[1], hypot2(l[0], l[2])), -0.12, 0.35);
        } else if let Some(t) = cmd.turret {
            self.turret_tgt = ang_diff(yaw, t);
        }
        if let Some(gn) = cmd.gun {
            self.gun_tgt = clamp(gn, -0.12, 0.35);
        }
        self.turret_yaw += clamp(ang_diff(self.turret_yaw, self.turret_tgt), -0.9 * h, 0.9 * h);
        self.gun_pitch += clamp(self.gun_tgt - self.gun_pitch, -0.5 * h, 0.5 * h);
        self.speed = sp;
        let vbn = qrot(qi, self.v);
        self.drift = if sp > 1.0 { atan2(vbn[0], -vbn[2]) } else { 0.0 };
        self.stats.max_tilt = max(self.stats.max_tilt, self.tilt());
        if !self.alive {
            for i in 0..4 {
                self.fan_hp[i] = max(0.0, self.fan_hp[i] - h * 40.0);
            }
        }
    }
}
