//! units/runaway/mbt.js: the seized MBTs (M1A2 SEPv3, T-90M): their parameter sets, the placeholder drive (a
//! longitudinal force balance and a skid-steer yaw response, attitude from the ground under the track ends) and the
//! tank on top of any drive with the same small interface ([`Drive`]: the placeholder here, mbttrack.js's trackfm
//! drive in the ground war): turret, gun, damage (two dice: tracks behind a holed side, the gun behind a holed turret),
//! the autopilot from a desired velocity.

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sign, sin};

use super::Ground;
use super::hit::{HitIn, machine_damage, normalize_hit};
use crate::dice::Dice;

const PI: f64 = std::f64::consts::PI;

/// A tank's parameter set (`MBT.m1a2`, `MBT.t90m`).
#[derive(Clone, Debug, PartialEq)]
pub struct MbtParams {
    pub name: &'static str,
    pub id: &'static str,
    pub mass: f64,
    pub hull_l: f64,
    pub len_gun: f64,
    pub w: f64,
    pub h: f64,
    pub clearance: f64,
    pub track_w: f64,
    pub gauge: f64,
    pub contact_l: f64,
    pub wheels: u32,
    pub wheel_r: f64,
    pub sprocket_aft: bool,
    pub power: f64,
    pub vmax: f64,
    pub vrev: f64,
    pub turret_ring: [f64; 2],
    pub turret_h: f64,
    pub gun_l: f64,
    pub gun_y: f64,
    pub gun_z: f64,
    pub traverse: f64,
    pub elev: [f64; 2],
    pub ammo: &'static str,
    pub reload: f64,
    /// front, side, rear, turret, top
    pub armour: [f64; 5],
    pub hp: MbtHp,
}

/// `hp`: hull, turret, engine, tracks, gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MbtHp {
    pub hull: f64,
    pub turret: f64,
    pub engine: f64,
    pub tracks: f64,
    pub gun: f64,
}

impl MbtParams {
    /// `P.armour[part] ?? 120`.
    pub fn armour(&self, part: &str) -> f64 {
        match part {
            "front" => self.armour[0],
            "side" => self.armour[1],
            "rear" => self.armour[2],
            "turret" => self.armour[3],
            "top" => self.armour[4],
            _ => 120.0,
        }
    }
}

pub fn m1a2() -> MbtParams {
    MbtParams {
        name: "M1A2 SEPv3",
        id: "m1a2",
        mass: 66800.0,
        hull_l: 7.93,
        len_gun: 9.77,
        w: 3.66,
        h: 2.44,
        clearance: 0.48,
        track_w: 0.635,
        gauge: 3.0,
        contact_l: 4.6,
        wheels: 7,
        wheel_r: 0.32,
        sprocket_aft: true,
        power: 1119000.0,
        vmax: 67.0 / 3.6,
        vrev: 30.0 / 3.6,
        turret_ring: [0.0, 0.35],
        turret_h: 0.85,
        gun_l: 4.25,
        gun_y: 2.05,
        gun_z: -1.9,
        traverse: 0.7,
        elev: [-0.17, 0.35],
        ammo: "mbt120",
        reload: 6.5,
        armour: [600.0, 120.0, 60.0, 650.0, 40.0],
        hp: MbtHp { hull: 520.0, turret: 300.0, engine: 120.0, tracks: 160.0, gun: 100.0 },
    }
}
pub fn t90m() -> MbtParams {
    MbtParams {
        name: "T-90M",
        id: "t90m",
        mass: 48000.0,
        hull_l: 6.86,
        len_gun: 9.63,
        w: 3.78,
        h: 2.23,
        clearance: 0.49,
        track_w: 0.58,
        gauge: 2.79,
        contact_l: 4.27,
        wheels: 6,
        wheel_r: 0.375,
        sprocket_aft: true,
        power: 843000.0,
        vmax: 60.0 / 3.6,
        vrev: 4.8,
        turret_ring: [0.0, 0.1],
        turret_h: 0.75,
        gun_l: 4.85,
        gun_y: 1.82,
        gun_z: -1.45,
        traverse: 0.75,
        elev: [-0.1, 0.24],
        ammo: "mbt125",
        reload: 7.0,
        armour: [550.0, 110.0, 50.0, 600.0, 35.0],
        hp: MbtHp { hull: 460.0, turret: 260.0, engine: 110.0, tracks: 150.0, gun: 90.0 },
    }
}
/// `MBT[id]`.
pub fn mbt_params(id: &str) -> MbtParams {
    match id {
        "t90m" => t90m(),
        _ => m1a2(),
    }
}

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
fn ang_diff(a: f64, b: f64) -> f64 {
    super::strider::ang_diff(a, b)
}

/// What a drive is told: `{ throttle -1..1, steer -1..1, brake 0..1 }`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DriveCmd {
    pub throttle: f64,
    pub steer: f64,
    pub brake: f64,
}

/// The drive interface mbt.js sits on (`drive.place`, `drive.step`, `p`, `yaw`, `pitch`, `roll`, `speed`, `yawRate`,
/// `wheelSpin`), over a ground of type `E`.
pub trait Drive<E: ?Sized> {
    fn place(&mut self, x: f64, z: f64, yaw: f64, env: &mut E);
    fn step(&mut self, dt: f64, c: DriveCmd, env: &mut E);
    fn p(&self) -> [f64; 3];
    fn yaw(&self) -> f64;
    fn pitch(&self) -> f64;
    fn roll(&self) -> f64;
    fn speed(&self) -> f64;
    fn yaw_rate(&self) -> f64;
    fn wheel_spin(&self) -> [f64; 2];
}

/// `createPlaceholderDrive(P)`.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceholderDrive {
    pub p: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub speed: f64,
    pub yaw_rate: f64,
    pub wheel_spin: [f64; 2],
    pub engine: f64,
    pub slip: f64,
    mass: f64,
    w: f64,
    h: f64,
    contact_l: f64,
    gauge: f64,
    power: f64,
    vmax: f64,
    vrev: f64,
}

struct Under {
    y: f64,
    pitch: f64,
    roll: f64,
}

impl PlaceholderDrive {
    pub fn new(p: &MbtParams) -> PlaceholderDrive {
        PlaceholderDrive {
            p: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            speed: 0.0,
            yaw_rate: 0.0,
            wheel_spin: [0.0; 2],
            engine: 0.3,
            slip: 0.0,
            mass: p.mass,
            w: p.w,
            h: p.h,
            contact_l: p.contact_l,
            gauge: p.gauge,
            power: p.power,
            vmax: p.vmax,
            vrev: p.vrev,
        }
    }
    /// `ground(env)`: the track footprint's four corners (at the drive's current position: the JS ignores the x, z it
    /// is given).
    fn ground<E: Ground + ?Sized>(&self, env: &E) -> Under {
        let (c, s) = (cos(self.yaw), sin(self.yaw));
        let (hl, hg) = (self.contact_l / 2.0, self.gauge / 2.0);
        let (fx, fz, rx, rz) = (-s, -c, c, -s);
        let h = |a: f64, b: f64| env.height(self.p[0] + fx * a + rx * b, self.p[2] + fz * a + rz * b);
        let (fl, fr, rl, rr) = (h(hl, -hg), h(hl, hg), h(-hl, -hg), h(-hl, hg));
        Under {
            y: max((fl + fr + rl + rr) / 4.0, max(max(max(fl, fr), rl), rr) - 0.15),
            pitch: atan2((fl + fr) - (rl + rr), 2.0 * self.contact_l),
            roll: atan2((fl + rl) - (fr + rr), 2.0 * self.gauge),
        }
    }
}

impl<E: Ground + ?Sized> Drive<E> for PlaceholderDrive {
    fn place(&mut self, x: f64, z: f64, yaw: f64, env: &mut E) {
        self.p = [x, 0.0, z];
        self.yaw = yaw;
        self.speed = 0.0;
        self.yaw_rate = 0.0;
        let g = self.ground(&*env);
        self.p[1] = g.y;
        self.pitch = g.pitch;
        self.roll = g.roll;
    }
    fn step(&mut self, dt: f64, c: DriveCmd, env: &mut E) {
        let gg = 9.81;
        let mu = 0.75;
        let crr = 0.045;
        let cda = 0.9 * self.w * self.h;
        let thr = clamp(c.throttle, -1.0, 1.0);
        let st = clamp(c.steer, -1.0, 1.0);
        let br = clamp(c.brake, 0.0, 1.0);
        self.engine += clamp(thr.abs() - self.engine, -dt * 1.5, dt * 0.8);
        let v = self.speed;
        let g = self.ground(&*env);
        let n = self.mass * gg * cos(g.pitch);
        let grip = mu * n;
        let mut ft = sign(thr)
            * min(grip, self.power * self.engine / max(2.5, v.abs()))
            * (if thr != 0.0 && !thr.is_nan() { 1.0 } else { 0.0 });
        if v > self.vmax && thr > 0.0 {
            ft = 0.0;
        }
        if v < -self.vrev && thr < 0.0 {
            ft = 0.0;
        }
        ft *= 1.0 - 0.35 * st.abs();
        let roll = crr * n * sign(v) * min(1.0, v.abs() * 2.0);
        let grade = self.mass * gg * sin(g.pitch);
        let air = 0.5 * 1.225 * cda * v * v.abs();
        let brake = br * grip * sign(v) * min(1.0, v.abs() * 3.0);
        self.speed += (ft - roll - grade - air - brake) / self.mass * dt;
        if (thr == 0.0 || br > 0.3)
            && self.speed.abs() < (if br > 0.3 { 0.6 } else { 0.05 })
            && grade.abs() < grip * 0.8
        {
            self.speed = 0.0;
        }
        let w_max = min(0.55, 0.4 * gg / max(1.0, v.abs()));
        self.yaw_rate += (st * w_max * (if v < -1.0 { -1.0 } else { 1.0 }) * -1.0 - self.yaw_rate) * min(1.0, dt * 3.0);
        self.yaw += self.yaw_rate * dt;
        let (fx, fz) = (-sin(self.yaw), -cos(self.yaw));
        self.p[0] += fx * self.speed * dt;
        self.p[2] += fz * self.speed * dt;
        let g2 = self.ground(&*env);
        self.p[1] += (g2.y - self.p[1]) * min(1.0, dt * 12.0);
        self.pitch += (g2.pitch - self.pitch) * min(1.0, dt * 8.0);
        self.roll += (g2.roll - self.roll) * min(1.0, dt * 8.0);
        for k in 0..2 {
            self.wheel_spin[k] +=
                (self.speed + (if k == 1 { 1.0 } else { -1.0 }) * self.yaw_rate * self.gauge / 2.0) * dt;
        }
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

/// `cmd`: direct (`throttle`, `steer`, `brake`) or the autopilot (`vx`, `vz`, `face`); `turret` (a world yaw), `gun`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cmd {
    pub throttle: f64,
    pub steer: f64,
    pub brake: f64,
    pub v: Option<[f64; 2]>,
    pub face: Option<f64>,
    pub turret: Option<f64>,
    pub gun: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Fire,
    Hit { part: String, dmg: f64, pen: bool },
    Destroyed,
}

/// `createMBT(P, { drive })`.
#[derive(Clone, Debug, PartialEq)]
pub struct Mbt<D> {
    pub id: u64,
    pub params: MbtParams,
    pub drive: D,
    pub turret_yaw: f64,
    pub gun_pitch: f64,
    pub reload: f64,
    pub hp: MbtHp,
    pub alive: bool,
    pub events: Vec<Event>,
}

impl<D> Mbt<D> {
    pub fn new(params: MbtParams, drive: D, id: u64) -> Mbt<D> {
        let hp = params.hp;
        Mbt { id, params, drive, turret_yaw: 0.0, gun_pitch: 0.0, reload: 0.0, hp, alive: true, events: Vec::new() }
    }
    /// `T.fire()`.
    pub fn fire(&mut self) -> bool {
        if self.reload > 0.0 || !self.alive || self.hp.gun <= 0.0 {
            return false;
        }
        self.reload = self.params.reload;
        self.events.push(Event::Fire);
        true
    }
    pub fn kill(&mut self) {
        if !self.alive {
            return;
        }
        self.alive = false;
        self.events.push(Event::Destroyed);
    }
}

impl<D> Mbt<D> {
    /// `T.muzzle()`.
    pub fn muzzle<E: ?Sized>(&self) -> [f64; 3]
    where
        D: Drive<E>,
    {
        let d = &self.drive;
        let p = d.p();
        let y = d.yaw() + self.turret_yaw;
        let cp = cos(self.gun_pitch + d.pitch());
        let [rx, rz] = self.params.turret_ring;
        let (c, s) = (cos(d.yaw()), sin(d.yaw()));
        let bx = p[0] + rx * c + rz * s;
        let bz = p[2] - rx * s + rz * c;
        let lg = self.params.gun_l - self.params.gun_z;
        [bx - sin(y) * cp * lg, p[1] + self.params.gun_y + sin(self.gun_pitch + d.pitch()) * lg, bz - cos(y) * cp * lg]
    }
    /// `T.gunDir()`.
    pub fn gun_dir<E: ?Sized>(&self) -> [f64; 3]
    where
        D: Drive<E>,
    {
        let y = self.drive.yaw() + self.turret_yaw;
        let p = self.gun_pitch + self.drive.pitch();
        let cp = cos(p);
        [-sin(y) * cp, sin(p), -cos(y) * cp]
    }
    /// `T.hit(raw)`: the part, damage, penetration (`None`: destroyed).
    pub fn hit<E: ?Sized>(&mut self, raw: &HitIn, dice: &mut dyn Dice) -> Option<(String, f64, bool)>
    where
        D: Drive<E>,
    {
        let h = normalize_hit(raw);
        if !self.alive {
            return None;
        }
        let yaw = self.drive.yaw();
        let (fx, fz) = (-sin(yaw), -cos(yaw));
        let d = h.direction;
        let along = d[0] * fx + d[2] * fz;
        let high = h.point.is_some_and(|pt| pt[1] > self.drive.p()[1] + self.params.h * 0.62);
        let part: String = match &h.part {
            Some(p) if !p.is_empty() => p.clone(),
            _ => (if d[1] < -0.7 {
                "top"
            } else if high {
                "turret"
            } else if along < -0.6 {
                "front"
            } else if along > 0.6 {
                "rear"
            } else {
                "side"
            })
            .into(),
        };
        let (dmg, pen, _, _) = machine_damage(&h, self.params.armour(&part), None, 1.0 / 500.0);
        if part == "turret" {
            self.hp.turret -= dmg;
        } else {
            self.hp.hull -= dmg;
        }
        if pen {
            if part == "rear" {
                self.hp.engine -= dmg;
            }
            if part == "side" && dice.random() < 0.4 {
                self.hp.tracks -= dmg;
            }
            if part == "turret" && dice.random() < 0.3 {
                self.hp.gun -= dmg;
            }
        }
        if self.hp.hull <= 0.0 || self.hp.turret <= 0.0 {
            self.kill();
        }
        self.events.push(Event::Hit { part: part.clone(), dmg, pen });
        Some((part, dmg, pen))
    }
    /// `T.place(x, z, yaw, env)`.
    pub fn place<E: ?Sized>(&mut self, x: f64, z: f64, yaw: f64, env: &mut E)
    where
        D: Drive<E>,
    {
        self.drive.place(x, z, yaw, env);
    }
    /// `T.step(dt, cmd, env)`; the events since the last step. Returns the brake the autopilot set too (the JS writes
    /// it into the caller's `cmd`).
    pub fn step<E: ?Sized>(&mut self, dt: f64, cmd: &mut Cmd, env: &mut E) -> Vec<Event>
    where
        D: Drive<E>,
    {
        self.reload = max(0.0, self.reload - dt);
        let mut thr = cmd.throttle;
        let mut st = cmd.steer;
        if !self.alive {
            thr = 0.0;
            st = 0.0;
        } else if let Some([vx, vz]) = cmd.v {
            let yaw = self.drive.yaw();
            let sp = hypot2(vx, vz);
            let want = if sp > 0.5 { atan2(-vx, -vz) } else { cmd.face.unwrap_or(yaw) };
            let mut e = ang_diff(yaw, want);
            let mut rev = false;
            if sp > 0.5 && e.abs() > 2.2 && sp < 4.0 {
                e = ang_diff(yaw, want + PI);
                rev = true;
            }
            st = clamp(-e * 2.0, -1.0, 1.0);
            let vt = (if rev { -1.0 } else { 1.0 }) * sp * max(0.0, cos(e));
            let speed = self.drive.speed();
            thr = clamp((vt - speed) * 0.6, -1.0, 1.0);
            if vt.abs() < 0.3 && speed.abs() < 0.6 {
                thr = 0.0;
            }
            cmd.brake = if vt == 0.0 || vt * speed < 0.0 { 0.6 } else { 0.0 };
        }
        if self.hp.engine <= 0.0 {
            thr = 0.0;
        }
        if self.hp.tracks <= 0.0 {
            thr *= 0.0;
            st = 0.0;
        }
        let brake = if cmd.brake != 0.0 && !cmd.brake.is_nan() { cmd.brake } else { 0.0 };
        self.drive.step(dt, DriveCmd { throttle: thr, steer: st, brake }, env);
        if let Some(t) = cmd.turret {
            let tr = self.params.traverse;
            self.turret_yaw += clamp(ang_diff(self.turret_yaw, ang_diff(self.drive.yaw(), t)), -tr * dt, tr * dt);
        }
        if let Some(gn) = cmd.gun {
            self.gun_pitch += clamp(
                clamp(gn - self.drive.pitch(), self.params.elev[0], self.params.elev[1]) - self.gun_pitch,
                -0.3 * dt,
                0.3 * dt,
            );
        }
        std::mem::take(&mut self.events)
    }
}
