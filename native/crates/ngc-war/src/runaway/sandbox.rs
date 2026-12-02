//! units/runaway/sandbox.js: the RUNAWAY battle host: the machines' sims under the squad AI, 1980 dummy targets that
//! shoot back, projectiles (point defence, hits through the hit contract, near misses, blasts), sounds; the scenario
//! presets (`setupScenario`, `placeDefenders`).
//!
//! The world query is not owned by the state: [`Sandbox`] keeps the island (its ground and the prepared obstacles)
//! apart from everything that changes ([`SbState`]), and every step sees the world over the island's ground.
//! Dice: the sandbox's own generator (`R`, mulberry32) for spread, dummy damage and point defence; the machines' hits
//! draw `Math.random` (the caller's [`Dice`]).

use ngc_core::jsmath::{atan2, cos, hypot2, hypot3, max, min, sin};

use super::Ground;
use super::hit::{HitIn, HitType, ammo, normalize_hit};
use super::hovertank::{self as ht, HoverTank};
use super::mbt::{self, Mbt, PlaceholderDrive, mbt_params};
use super::rwworld::{Baked, Obstacle, Prepared, Taken, Tree, World, rng, sandbox_height, sandbox_island};
use super::squadai::{KnowId, Order, Sound, SquadAi, TKind, Target, Unit, UnitKind, Weapon};
use super::strider::{self, Strider};
use crate::dice::Dice;
use ngc_core::rng::Mulberry32;

const PI: f64 = std::f64::consts::PI;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
#[inline]
fn or(x: f64, d: f64) -> f64 {
    if x != 0.0 && !x.is_nan() { x } else { d }
}

/// A weapon (`WPN[...]`): rpm, rounds per magazine, reload s, spread rad, range m, ammo class, sound radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wpn {
    pub rpm: f64,
    pub mag: f64,
    pub reload: f64,
    pub spread: f64,
    pub range: f64,
    pub ammo: &'static str,
    pub loud: f64,
    pub anti_armor: bool,
}
/// `WPN[name]`.
pub fn wpn(name: &str) -> Wpn {
    let w = |rpm, mag, reload, spread, range, ammo, loud, anti_armor| Wpn {
        rpm,
        mag,
        reload,
        spread,
        range,
        ammo,
        loud,
        anti_armor,
    };
    match name {
        "xm7" => w(160.0, 20.0, 2.6, 0.0025, 320.0, "xm7", 330.0, false),
        "coil" => w(90.0, 12.0, 3.0, 0.0012, 420.0, "needle", 180.0, false),
        "coilgun" => w(11.0, 1.0, 0.0, 0.0008, 900.0, "coil120", 700.0, true),
        "coax" => w(420.0, 60.0, 3.0, 0.004, 380.0, "needle", 250.0, false),
        "mbtgun" => w(9.0, 1.0, 0.0, 0.001, 1200.0, "mbt120", 900.0, true),
        "mbtmg" => w(500.0, 100.0, 4.0, 0.005, 500.0, "mg", 400.0, false),
        "rifle" => w(90.0, 20.0, 3.0, 0.006, 320.0, "rifle", 330.0, false),
        "mg" => w(450.0, 100.0, 5.0, 0.008, 600.0, "mg", 450.0, false),
        "law" => w(6.0, 1.0, 7.0, 0.012, 200.0, "law", 500.0, true),
        "tankgun" => w(7.0, 1.0, 0.0, 0.002, 1200.0, "tankgun", 900.0, true),
        _ => panic!("no weapon {name}"),
    }
}

/// A machine's sim.
#[derive(Clone, Debug)]
pub enum Sim {
    Strider(Box<Strider>),
    Hover(Box<HoverTank>),
    Mbt(Box<Mbt<PlaceholderDrive>>),
}

/// A magazine and its cadence (`cd`, `rl`, `mag`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cadence {
    pub cd: f64,
    pub rl: f64,
    pub mag: f64,
}

/// A RUNAWAY unit (the adapter the AI reads, and its sim).
#[derive(Clone, Debug)]
pub struct SbUnit {
    pub id: u64,
    pub kind: UnitKind,
    pub mbt_type: Option<&'static str>,
    pub sim: Sim,
    pub eye: f64,
    pub gun: Option<f64>,
    pub vehicle: bool,
    pub weapon_name: &'static str,
    pub weapon: Weapon,
    pub cad: Cadence,
    pub coax: Option<Cadence>,
    pub h: f64,
    pub tag: Option<String>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub head_yaw: Option<f64>,
    pub alive: bool,
    pub up: bool,
    pub blind: bool,
    pub prone: bool,
    pub hp: f64,
    pub vx: f64,
    pub vz: f64,
    /// `m._stum`
    pub stum: bool,
}
impl SbUnit {
    /// What the squad AI reads.
    pub fn view(&self) -> Unit {
        Unit {
            id: self.id,
            kind: self.kind,
            x: self.x,
            y: self.y,
            z: self.z,
            yaw: self.yaw,
            head_yaw: self.head_yaw,
            eye: self.eye,
            gun: self.gun,
            alive: self.alive,
            up: self.up,
            prone: self.prone,
            blind: self.blind,
            hp: self.hp,
            weapon: self.weapon,
            vehicle: self.vehicle,
        }
    }
}

/// A 1980 dummy.
#[derive(Clone, Debug, PartialEq)]
pub struct Dummy {
    pub id: u64,
    pub kind: TKind,
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub h: f64,
    pub hp: f64,
    pub alive: bool,
    pub wpn: Wpn,
    pub wpn_name: &'static str,
    pub cad: Cadence,
    pub firing: f64,
    pub crouch: bool,
    pub supp: f64,
    pub spot: super::squadai::OrdMap<u64, f64>,
    pub target: Option<u64>,
    pub yaw: f64,
    pub vx: f64,
    pub vz: f64,
    pub advance: Option<[f64; 2]>,
    pub cover: f64,
    pub laws: f64,
}
/// `dummyH(d)`.
pub fn dummy_h(d: &Dummy) -> f64 {
    if d.kind == TKind::Vehicle {
        d.h
    } else if d.crouch {
        if d.firing < 1.2 { 1.5 } else { 1.15 }
    } else {
        1.8
    }
}

/// A round in flight.
#[derive(Clone, Debug, PartialEq)]
pub struct Proj {
    pub side: u8,
    pub src: u64,
    pub ammo: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub life: f64,
    pub heat: bool,
    pub id: u64,
    pub meta: Option<&'static str>,
    pub err: Option<f64>,
    pub near: Option<Vec<u64>>,
    pub dead: bool,
}

/// An event value.
#[derive(Clone, Debug, PartialEq)]
pub enum Ev {
    N(f64),
    B(bool),
    S(String),
    A(Vec<f64>),
    Null,
}
/// A host event (`{ e, t, ... }`).
#[derive(Clone, Debug, PartialEq)]
pub struct SbEvent {
    pub e: &'static str,
    pub t: f64,
    pub f: Vec<(&'static str, Ev)>,
}
impl SbEvent {
    pub fn num(&self, k: &str) -> Option<f64> {
        self.f.iter().find(|(a, _)| *a == k).and_then(|(_, v)| if let Ev::N(x) = v { Some(*x) } else { None })
    }
}

/// `B.stats`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub shots: [f64; 2],
    pub hits: [f64; 2],
    pub kills: [f64; 2],
    pub falls: f64,
    pub stumbles: f64,
    pub pd: f64,
    /// `end[side]`: what each side's rounds ended in
    pub end: [super::squadai::OrdMap<String, f64>; 2],
}

/// The island's ground: the sandbox island (baked) or a flat one at a height.
#[derive(Clone, Debug)]
pub enum Ground_ {
    Island(Baked<fn(f64, f64) -> f64>),
    Flat(f64),
}
impl Ground_ {
    pub fn h(&self, x: f64, z: f64) -> f64 {
        match self {
            Ground_::Island(b) => b.at(x, z),
            Ground_::Flat(y) => *y,
        }
    }
    pub fn water(&self, x: f64, z: f64) -> bool {
        match self {
            Ground_::Island(b) => b.at(x, z) < 0.15,
            Ground_::Flat(_) => false,
        }
    }
}

/// The island a sandbox fights on: its ground, the prepared obstacles, trees, spawn points.
#[derive(Clone, Debug)]
pub struct Isl {
    pub ground: Ground_,
    pub prep: Prepared,
    pub trees: Vec<Tree>,
    pub spawn_rw: Vec<[f64; 2]>,
    pub spawn_tf: Vec<[f64; 2]>,
    pub pad: [f64; 2],
}
impl Isl {
    /// `sandboxIsland(seed)` as the sandbox makes its world from it.
    pub fn sandbox(seed: f64) -> Isl {
        let (obs, trees) = sandbox_island(seed);
        let ground = Ground_::Island(Baked::new(sandbox_height as fn(f64, f64) -> f64, 560.0, 1.0));
        Isl::new(
            ground,
            obs,
            trees,
            vec![[-40.0, -125.0], [0.0, -135.0], [40.0, -125.0]],
            vec![[-60.0, 105.0], [0.0, 120.0], [55.0, 95.0]],
            [0.0, 30.0],
        )
    }
    pub fn new(
        ground: Ground_,
        obs: Vec<Obstacle>,
        trees: Vec<Tree>,
        spawn_rw: Vec<[f64; 2]>,
        spawn_tf: Vec<[f64; 2]>,
        pad: [f64; 2],
    ) -> Isl {
        let h = |x: f64, z: f64| ground.h(x, z);
        let w = |x: f64, z: f64| ground.water(x, z);
        let prep = Prepared::new(&h, Some(&w), obs);
        Isl { ground, prep, trees, spawn_rw, spawn_tf, pad }
    }
    /// The world query over the island's ground.
    pub fn with_world<R>(&self, f: impl FnOnce(&World) -> R) -> R {
        let h = |x: f64, z: f64| self.ground.h(x, z);
        let w = |x: f64, z: f64| self.ground.water(x, z);
        f(&World::view(&h, Some(&w), &self.prep))
    }
}

/// `env` for the machines: the island's height, the world query's normal.
struct Env<'a, 'w> {
    w: &'a World<'w>,
}
impl Ground for Env<'_, '_> {
    fn height(&self, x: f64, z: f64) -> f64 {
        (self.w.height)(x, z)
    }
    fn normal(&self, x: f64, z: f64) -> Option<[f64; 3]> {
        Some(self.w.normal(x, z, 0.5))
    }
}

/// Everything in a sandbox that changes.
#[derive(Clone, Debug)]
pub struct SbState {
    pub ai: SquadAi,
    pub units: Vec<SbUnit>,
    pub dummies: Vec<Dummy>,
    pub proj: Vec<Proj>,
    pub events: Vec<SbEvent>,
    pub time: f64,
    pub stats: Stats,
    pub next_id: u64,
    pub r: Mulberry32,
}

/// `createSandbox({ seed, island })`.
#[derive(Clone, Debug)]
pub struct Sandbox {
    pub isl: Isl,
    pub st: SbState,
}

fn seg_cyl(a: [f64; 3], b: [f64; 3], cx: f64, cz: f64, r: f64, y0: f64, y1: f64) -> f64 {
    let (ax, ay, az) = (a[0], a[1], a[2]);
    let (bx, by, bz) = (b[0], b[1], b[2]);
    let (dx, dz, fx, fz) = (bx - ax, bz - az, ax - cx, az - cz);
    let aa = dx * dx + dz * dz;
    let bb = 2.0 * (fx * dx + fz * dz);
    let c = fx * fx + fz * fz - r * r;
    let t;
    if c <= 0.0 {
        t = 0.0;
    } else {
        let d = bb * bb - 4.0 * aa * c;
        if d < 0.0 || aa < 1e-9 {
            return -1.0;
        }
        t = (-bb - d.sqrt()) / (2.0 * aa);
        if !(0.0..=1.0).contains(&t) {
            return -1.0;
        }
    }
    let y = ay + (by - ay) * t;
    if y >= y0 && y <= y1 { t } else { -1.0 }
}
#[allow(clippy::too_many_arguments)]
fn seg_box(a: [f64; 3], b: [f64; 3], cx: f64, cy: f64, cz: f64, yaw: f64, hx: f64, hy: f64, hz: f64) -> f64 {
    let (c, s) = (cos(yaw), sin(yaw));
    let l = |x: f64, z: f64| [(x - cx) * c - (z - cz) * s, (x - cx) * s + (z - cz) * c];
    let [lax, laz] = l(a[0], a[2]);
    let [lbx, lbz] = l(b[0], b[2]);
    let (mut t0, mut t1) = (0.0, 1.0);
    for (p, q, h) in [(lax, lbx, hx), (a[1] - cy, b[1] - cy, hy), (laz, lbz, hz)] {
        let d = q - p;
        if d.abs() < 1e-9 {
            if p.abs() > h {
                return -1.0;
            }
            continue;
        }
        let mut u0 = (-h - p) / d;
        let mut u1 = (h - p) / d;
        if u0 > u1 {
            std::mem::swap(&mut u0, &mut u1);
        }
        t0 = max(t0, u0);
        t1 = min(t1, u1);
        if t0 > t1 {
            return -1.0;
        }
    }
    t0
}

/// `cadence(st, wpn, dt, want)`: true when a round may go now.
fn cadence(st: &mut Cadence, w: &Wpn, dt: f64, want: bool) -> bool {
    st.cd = max(0.0, st.cd - dt);
    if st.rl > 0.0 {
        st.rl -= dt;
        if st.rl <= 0.0 {
            st.mag = w.mag;
        }
        return false;
    }
    if !want || st.cd > 0.0 {
        return false;
    }
    st.cd = 60.0 / w.rpm;
    st.mag -= 1.0;
    if st.mag <= 0.0 && w.reload > 0.0 {
        st.rl = w.reload;
    } else if st.mag <= 0.0 {
        st.mag = w.mag;
    }
    true
}

impl SbState {
    fn rnd(&mut self) -> f64 {
        self.r.next_f64()
    }
    fn gauss(&mut self) -> f64 {
        let mut u = 0.0;
        for _ in 0..6 {
            u += self.rnd();
        }
        (u - 3.0) / 0.5f64.sqrt()
    }
    fn ev(&mut self, e: &'static str, f: Vec<(&'static str, Ev)>) {
        self.events.push(SbEvent { e, t: self.time, f });
    }
    #[allow(clippy::too_many_arguments)]
    fn sound(&mut self, x: f64, y: f64, z: f64, loud: f64, side: u8, kind: &str, src: Option<u64>) {
        self.ai.hear(Sound { x, y, z, loud, side, kind: kind.into(), src: src.map(KnowId::Id), t: 0.0 });
        self.ev(
            "sound",
            vec![
                ("x", Ev::N(x)),
                ("y", Ev::N(y)),
                ("z", Ev::N(z)),
                ("loud", Ev::N(loud)),
                ("kind", Ev::S(kind.into())),
            ],
        );
    }
    pub fn unit(&self, id: u64) -> Option<&SbUnit> {
        self.units.iter().find(|u| u.id == id)
    }

    /// `sync(m)`.
    fn sync(&mut self, k: usize, g: &Ground_) {
        let m = &mut self.units[k];
        match &m.sim {
            Sim::Strider(s) => {
                m.x = s.c[0];
                m.z = s.c[2];
                m.y = s.pos()[1];
                m.yaw = s.yaw;
                m.head_yaw = Some(s.head_yaw);
                m.alive = s.alive;
                m.up = s.up();
                m.blind = s.blind;
                m.prone = s.alive && s.mode == strider::Mode::Disabled;
                m.gun = Some(s.muzzle()[1] - m.y);
                m.hp = max(0.0, s.hp[strider::THORAX] / strider::HP[strider::THORAX]);
                m.vx = s.v[0];
                m.vz = s.v[2];
            }
            Sim::Hover(s) => {
                m.x = s.p[0];
                m.z = s.p[2];
                m.y = g.h(s.p[0], s.p[2]);
                m.yaw = s.yaw();
                m.alive = s.alive;
                m.up = s.alive;
                m.hp = max(0.0, s.hp.hull / ht::spec::HP_HULL);
                m.vx = s.v[0];
                m.vz = s.v[2];
            }
            Sim::Mbt(s) => {
                m.x = s.drive.p[0];
                m.z = s.drive.p[2];
                m.y = s.drive.p[1];
                m.yaw = s.drive.yaw;
                m.alive = s.alive;
                m.up = s.alive;
                m.hp = max(0.0, s.hp.hull / s.params.hp.hull);
                m.vx = -sin(s.drive.yaw) * s.drive.speed;
                m.vz = -cos(s.drive.yaw) * s.drive.speed;
            }
        }
    }

    /// `shoot(side, src, wpn, from, aimPt, extraSpread)`: the round's index.
    fn shoot(&mut self, side: u8, src: u64, w: &Wpn, from: [f64; 3], aim: [f64; 3], extra: f64) -> usize {
        let (_, _, velocity, ty, _) = ammo(w.ammo).unwrap();
        let (dx, dy, dz) = (aim[0] - from[0], aim[1] - from[1], aim[2] - from[2]);
        let d = or(hypot3(dx, dy, dz), 1.0);
        let tf = d / velocity;
        let drop = 0.5 * 9.81 * tf * tf * (if ty == HitType::Heat { 1.0 } else { 1.0 });
        let (mut ux, mut uy, mut uz) = (dx / d, (dy + drop) / d, dz / d);
        let ul = hypot3(ux, uy, uz);
        ux /= ul;
        uy /= ul;
        uz /= ul;
        let sp = w.spread + extra;
        let ex = self.gauss() * sp;
        let ey = self.gauss() * sp;
        let (px, pz) = (-uz, ux);
        let pl = or(hypot2(px, pz), 1.0);
        let qx = -uy * pz / pl;
        let qy = (ux * pz - uz * px) / pl * 1.0;
        let qz = uy * px / pl;
        ux += px / pl * ex + qx * ey;
        uy += qy * ey;
        uz += pz / pl * ex + qz * ey;
        let l = hypot3(ux, uy, uz);
        let id = self.next_id;
        self.next_id += 1;
        let p = Proj {
            side,
            src,
            ammo: w.ammo,
            x: from[0],
            y: from[1],
            z: from[2],
            vx: ux / l * velocity,
            vy: uy / l * velocity,
            vz: uz / l * velocity,
            life: min(4.0, w.range * 1.4 / velocity + 0.5),
            heat: ty == HitType::Heat,
            id,
            meta: None,
            err: None,
            near: None,
            dead: false,
        };
        self.proj.push(p);
        self.stats.shots[side as usize - 1] += 1.0;
        self.sound(from[0], from[1], from[2], w.loud, side, if w.anti_armor { "blast" } else { "shot" }, Some(src));
        self.ev(
            "shot",
            vec![
                ("side", Ev::N(side as f64)),
                ("src", Ev::N(src as f64)),
                ("ammo", Ev::S(w.ammo.into())),
                ("x", Ev::N(from[0])),
                ("y", Ev::N(from[1])),
                ("z", Ev::N(from[2])),
                ("dx", Ev::N(ux / l)),
                ("dy", Ev::N(uy / l)),
                ("dz", Ev::N(uz / l)),
            ],
        );
        self.proj.len() - 1
    }

    fn drive_unit(&mut self, k: usize, dt: f64, w: &World, dice: &mut dyn Dice) {
        let env = Env { w };
        let view = self.units[k].view();
        let id = view.id;
        let a = self.ai.member(id).clone();
        if self.units[k].kind == UnitKind::Strider {
            let sp = if a.run { 4.2 } else { 1.6 };
            let [vx, vz] = self.ai.steer_vel(&view, sp, w);
            let mut cmd = strider::Cmd {
                vx,
                vz,
                run: a.run,
                crouch: a.crouch,
                aim: a.aim,
                look: if a.aim.is_some() { None } else { a.look },
                ..Default::default()
            };
            if a.aim.is_none() && a.mv.is_some() {
                cmd.aim_yaw = Some(atan2(-vx, -vz));
                if hypot2(vx, vz) < 0.2 {
                    cmd.aim_yaw = None;
                }
            }
            let Sim::Strider(s) = &mut self.units[k].sim else { unreachable!() };
            let evs = s.step(dt, &cmd, &env);
            let (stumble, c) = (s.stumble, s.c);
            for e in evs {
                match e {
                    strider::Event::Step { x, y, z, v, stumble, .. } => self.ev(
                        "step",
                        vec![
                            ("id", Ev::N(id as f64)),
                            ("x", Ev::N(x)),
                            ("y", Ev::N(y)),
                            ("z", Ev::N(z)),
                            ("v", Ev::N(v)),
                            ("stumble", Ev::N(stumble)),
                        ],
                    ),
                    strider::Event::Fall { why } => {
                        self.stats.falls += 1.0;
                        self.ev("fall", vec![("id", Ev::N(id as f64)), ("why", Ev::S(why))]);
                    }
                    strider::Event::Impact { x, y, z, .. } => self
                        .ev("thud", vec![("id", Ev::N(id as f64)), ("x", Ev::N(x)), ("y", Ev::N(y)), ("z", Ev::N(z))]),
                    strider::Event::Destroyed => {
                        self.stats.kills[0] += 1.0;
                        self.ev(
                            "destroyed",
                            vec![
                                ("id", Ev::N(id as f64)),
                                ("x", Ev::N(c[0])),
                                ("y", Ev::N(c[1])),
                                ("z", Ev::N(c[2])),
                                ("kind", Ev::S("strider".into())),
                            ],
                        );
                    }
                    strider::Event::Getup => self.ev("getup", vec![("id", Ev::N(id as f64))]),
                    _ => {}
                }
            }
            if stumble > 0.6 && !self.units[k].stum {
                self.stats.stumbles += 1.0;
                self.units[k].stum = true;
                self.ev("stumble", vec![("id", Ev::N(id as f64))]);
            } else if stumble < 0.2 {
                self.units[k].stum = false;
            }
            let wp = wpn(self.units[k].weapon_name);
            let prone = self.units[k].prone;
            let Sim::Strider(s) = &self.units[k].sim else { unreachable!() };
            let want = a.fire && s.armed && (s.up() || prone) && a.aim.is_some();
            if cadence(&mut self.units[k].cad, &wp, dt, want) {
                let Sim::Strider(s) = &self.units[k].sim else { unreachable!() };
                let mz = s.muzzle();
                let err = s.aim_error() + a.supp * 0.01;
                let ad = s.aim_dir();
                let aim = a.aim.unwrap();
                let (tx, ty, tz) = (aim[0] - mz[0], aim[1] - mz[1], aim[2] - mz[2]);
                let tl = hypot3(tx, ty, tz);
                if (ad[0] * tx + ad[1] * ty + ad[2] * tz) / tl > 0.9993 {
                    let pi = self.shoot(2, id, &wp, mz, aim, err);
                    let seen = self
                        .ai
                        .squad_of(id)
                        .and_then(|s| a.aim_id.as_ref().and_then(|ai| s.know.get(ai)))
                        .is_some_and(|k| k.borrow().seen);
                    self.proj[pi].meta = Some(if seen { "seen" } else { "blind" });
                    self.proj[pi].err = Some(err);
                } else {
                    self.units[k].cad.cd = 0.05;
                }
            }
        } else {
            let veh_sp = if a.run { 12.0 } else { 7.0 };
            let [vx, vz] = self.ai.steer_vel(&view, veh_sp, w);
            let face = if a.face.is_some() && hypot2(vx, vz) < 1.0 { a.face } else { None };
            let (mut turret, mut gun, mut aim_at) = (None, None, None);
            if let Some(aim) = a.aim {
                let mz = match &self.units[k].sim {
                    Sim::Hover(s) => s.muzzle(),
                    Sim::Mbt(s) => s.muzzle::<dyn Ground>(),
                    _ => unreachable!(),
                };
                let (dx, dz) = (aim[0] - mz[0], aim[2] - mz[2]);
                turret = Some(atan2(-dx, -dz));
                gun = Some(atan2(aim[1] - mz[1], hypot2(dx, dz)));
                if self.units[k].kind == UnitKind::Hovertank {
                    aim_at = Some(aim);
                }
            }
            let destroyed = match &mut self.units[k].sim {
                Sim::Hover(s) => {
                    let cmd = ht::Cmd { v: Some([vx, vz]), face, aim_at, turret, gun, ..Default::default() };
                    s.step(dt, &cmd, &env).contains(&ht::Event::Destroyed)
                }
                Sim::Mbt(s) => {
                    let mut cmd = mbt::Cmd { v: Some([vx, vz]), face, turret, gun, ..Default::default() };
                    let mut e = Env { w };
                    s.step(dt, &mut cmd, &mut e as &mut dyn Ground).contains(&mbt::Event::Destroyed)
                }
                _ => unreachable!(),
            };
            let u = &self.units[k];
            if destroyed {
                let (x, y, z, kind) = (u.x, u.y + 1.5, u.z, u.kind.name());
                self.stats.kills[0] += 1.0;
                self.ev(
                    "destroyed",
                    vec![
                        ("id", Ev::N(id as f64)),
                        ("x", Ev::N(x)),
                        ("y", Ev::N(y)),
                        ("z", Ev::N(z)),
                        ("kind", Ev::S(kind.into())),
                    ],
                );
            }
            let (alive, gd, mz, speed) = match &self.units[k].sim {
                Sim::Hover(s) => (s.alive, s.gun_dir(), s.muzzle(), s.speed),
                Sim::Mbt(s) => (s.alive, s.gun_dir::<dyn Ground>(), s.muzzle::<dyn Ground>(), s.drive.speed),
                _ => unreachable!(),
            };
            if !alive {
                return;
            }
            let tg = match &a.aim_id {
                Some(KnowId::Id(n)) => self.dummies.iter().find(|d| d.id == *n).cloned(),
                _ => None,
            };
            let on_tgt = a.aim.is_some_and(|aim| {
                let (tx, ty, tz) = (aim[0] - mz[0], aim[1] - mz[1], aim[2] - mz[2]);
                let tl = hypot3(tx, ty, tz);
                (gd[0] * tx + gd[1] * ty + gd[2] * tz) / tl > 0.9985
            });
            let hover = self.units[k].kind == UnitKind::Hovertank;
            let main = wpn(if hover { "coilgun" } else { "mbtgun" });
            let coax = wpn(if hover { "coax" } else { "mbtmg" });
            let big = tg.as_ref().is_some_and(|t| matches!(t.kind, TKind::Vehicle | TKind::At | TKind::Mg));
            if a.fire && on_tgt && big {
                let fired = match &mut self.units[k].sim {
                    Sim::Hover(s) => s.fire(),
                    Sim::Mbt(s) => s.fire(),
                    _ => unreachable!(),
                };
                if fired {
                    self.shoot(2, id, &main, mz, a.aim.unwrap(), 0.0005 + 0.003 * min(1.0, speed / 10.0));
                    let kind = self.units[k].kind.name();
                    self.ev(
                        "mainGun",
                        vec![
                            ("id", Ev::N(id as f64)),
                            ("kind", Ev::S(kind.into())),
                            ("x", Ev::N(mz[0])),
                            ("y", Ev::N(mz[1])),
                            ("z", Ev::N(mz[2])),
                        ],
                    );
                }
            }
            let want = a.fire && on_tgt && tg.as_ref().is_some_and(|t| t.kind != TKind::Vehicle);
            let mut cx = self.units[k].coax.unwrap();
            let go = cadence(&mut cx, &coax, dt, want);
            self.units[k].coax = Some(cx);
            if go {
                self.shoot(2, id, &coax, mz, a.aim.unwrap(), 0.002);
            }
        }
        let _ = dice;
    }

    fn dummy_step(&mut self, k: usize, dt: f64, w: &World, g: &Ground_) {
        if !self.dummies[k].alive {
            return;
        }
        {
            let d = &mut self.dummies[k];
            d.supp = max(0.0, d.supp - dt * 0.15);
            d.firing += dt;
            d.y = g.h(d.x, d.z);
        }
        let target_alive = self.dummies[k].target.and_then(|t| self.unit(t)).is_some_and(|u| u.alive);
        let d = &mut self.dummies[k];
        if let Some(adv) = d.advance
            && d.supp < 0.4
            && d.kind != TKind::Vehicle
        {
            let (dx, dz) = (adv[0] - d.x, adv[1] - d.z);
            let l = hypot2(dx, dz);
            if l > 2.0 && !target_alive {
                let [ux, uz] = w.steer(d.x, d.z, dx, dz, 0.5, 4.0, 0.0);
                d.vx = ux * 1.6;
                d.vz = uz * 1.6;
                d.x += d.vx * dt;
                d.z += d.vz * dt;
                d.crouch = false;
            } else {
                d.vx = 0.0;
                d.vz = 0.0;
                d.crouch = true;
            }
        }
        let (mut best, mut bs): (Option<usize>, f64) = (None, 0.0);
        let d = &mut self.dummies[k];
        for (ui, m) in self.units.iter().enumerate() {
            if !m.alive {
                continue;
            }
            let (dx, dz) = (m.x - d.x, m.z - d.z);
            let dist = hypot2(dx, dz);
            if dist > d.wpn.range * 1.2 && dist > 350.0 {
                continue;
            }
            let eye = d.y + (if d.crouch { 1.05 } else { 1.6 });
            let vis = w.los(d.x, eye, d.z, m.x, m.y + m.h * 0.65, m.z);
            let mut sp = or(d.spot.get(&m.id).copied().unwrap_or(0.0), 0.0);
            sp = if vis {
                min(
                    1.5,
                    sp + dt
                        * (1.0 + hypot2(m.vx, m.vz) * 0.6 + (if m.vehicle { 1.5 } else { 0.0 }))
                        * clamp(1.5 - dist / 400.0, 0.2, 1.5),
                )
            } else {
                max(0.0, sp - dt * 0.3)
            };
            d.spot.set(m.id, sp);
            if sp < 1.0 || !vis {
                continue;
            }
            let mut s = 1.0 / (1.0 + dist / 100.0);
            if d.kind == TKind::At {
                s *= if m.vehicle {
                    3.0
                } else if dist < 90.0 {
                    0.6
                } else {
                    0.0
                };
            }
            if d.kind == TKind::Vehicle {
                s *= if m.vehicle { 2.5 } else { 1.0 };
            }
            if !d.wpn.anti_armor && m.vehicle {
                s *= 0.15;
            }
            if dist > d.wpn.range {
                s = 0.0;
            }
            if s > bs {
                bs = s;
                best = Some(ui);
            }
        }
        d.target = best.map(|ui| self.units[ui].id);
        let Some(bi) = best else { return };
        let b = self.units[bi].clone();
        let d = &mut self.dummies[k];
        d.yaw = atan2(-(b.x - d.x), -(b.z - d.z));
        let want = d.supp < 0.85 && (d.kind != TKind::At || d.laws > 0.0);
        let wp = d.wpn;
        if cadence(&mut d.cad, &wp, dt, want) {
            let from = [d.x, d.y + (if d.crouch { 1.15 } else { 1.5 }), d.z];
            let lead = if b.vehicle { 0.4 } else { 0.25 };
            let aim = [b.x + b.vx * lead, b.y + b.h * (if b.vehicle { 0.45 } else { 0.62 }), b.z + b.vz * lead];
            let extra = d.supp * 0.02 + (if d.crouch { 0.0 } else { 0.002 });
            let id = d.id;
            self.shoot(1, id, &wp, from, aim, extra);
            let d = &mut self.dummies[k];
            d.firing = 0.0;
            if d.kind == TKind::At {
                d.laws -= 1.0;
            }
        }
    }

    fn kill_dummy(&mut self, k: usize) {
        let d = &mut self.dummies[k];
        d.alive = false;
        let (id, x, y, z, kind) = (d.id, d.x, d.y + 1.0, d.z, d.kind.name());
        self.stats.kills[1] += 1.0;
        self.ev(
            "destroyed",
            vec![
                ("dummy", Ev::N(id as f64)),
                ("x", Ev::N(x)),
                ("y", Ev::N(y)),
                ("z", Ev::N(z)),
                ("kind", Ev::S(kind.into())),
            ],
        );
    }

    fn proj_step(&mut self, dt: f64, w: &World, dice: &mut dyn Dice) {
        let mut i = self.proj.len();
        while i > 0 {
            i -= 1;
            let (ax, ay, az, bx, by, bz);
            {
                let p = &mut self.proj[i];
                p.life -= dt;
                ax = p.x;
                ay = p.y;
                az = p.z;
                p.vy -= 9.81 * dt;
                bx = ax + p.vx * dt;
                by = ay + p.vy * dt;
                bz = az + p.vz * dt;
            }
            let (pa, pb) = ([ax, ay, az], [bx, by, bz]);
            let p = self.proj[i].clone();
            // point defence
            if p.heat && p.side == 1 {
                for ui in 0..self.units.len() {
                    let m = &self.units[ui];
                    let Sim::Hover(s) = &m.sim else { continue };
                    if !(m.alive && s.pd_cool <= 0.0 && s.hp.pd > 0.0) {
                        continue;
                    }
                    let d = hypot3(bx - m.x, by - m.y - 1.5, bz - m.z);
                    if d < 45.0 && d > 6.0 {
                        let (mid, mx, my, mz) = (m.id, m.x, m.y, m.z);
                        if let Sim::Hover(s) = &mut self.units[ui].sim {
                            s.pd_cool = 1.4;
                        }
                        let ok = self.rnd() < 0.55;
                        self.ev(
                            "pd",
                            vec![
                                ("id", Ev::N(mid as f64)),
                                ("x", Ev::N(bx)),
                                ("y", Ev::N(by)),
                                ("z", Ev::N(bz)),
                                ("ok", Ev::B(ok)),
                                ("from", Ev::A(vec![mx, my + 2.4, mz])),
                            ],
                        );
                        if ok {
                            self.stats.pd += 1.0;
                            self.ev(
                                "impact",
                                vec![
                                    ("x", Ev::N(bx)),
                                    ("y", Ev::N(by)),
                                    ("z", Ev::N(bz)),
                                    ("ammo", Ev::S(p.ammo.into())),
                                    ("air", Ev::B(true)),
                                ],
                            );
                            self.proj.remove(i);
                        }
                        break;
                    }
                }
                if i >= self.proj.len() || self.proj[i].id != p.id {
                    continue;
                }
            }
            enum What {
                World(Option<usize>),
                Unit(usize),
                Dummy(usize),
            }
            let mut hit_t = 2.0;
            let mut what: Option<What> = None;
            if let Some(wr) = w.raycast(ax, ay, az, bx, by, bz) {
                hit_t = wr.t;
                what = Some(What::World(wr.ob));
            }
            if p.side == 1 {
                for ui in 0..self.units.len() {
                    let m = &self.units[ui];
                    if !m.alive && m.kind != UnitKind::Strider {
                        continue;
                    }
                    let t = match &m.sim {
                        Sim::Strider(s) => {
                            if s.up() {
                                let t1 = seg_cyl(pa, pb, s.c[0], s.c[2], 0.3, m.y + 1.15, m.y + strider::spec::H);
                                let t2 = seg_cyl(pa, pb, s.c[0], s.c[2], 0.17, m.y, m.y + 1.15);
                                max(
                                    -1.0,
                                    if t1 < 0.0 {
                                        t2
                                    } else if t2 < 0.0 {
                                        t1
                                    } else {
                                        min(t1, t2)
                                    },
                                )
                            } else {
                                seg_cyl(pa, pb, s.c[0], s.c[2], 0.9, m.y - 0.2, m.y + 0.8)
                            }
                        }
                        Sim::Hover(s) => seg_box(
                            pa,
                            pb,
                            s.p[0],
                            s.p[1] + 0.35,
                            s.p[2],
                            m.yaw,
                            ht::spec::W / 2.0,
                            1.1,
                            ht::spec::L / 2.0,
                        ),
                        Sim::Mbt(s) => seg_box(
                            pa,
                            pb,
                            s.drive.p[0],
                            s.drive.p[1] + s.params.h / 2.0 + 0.1,
                            s.drive.p[2],
                            m.yaw,
                            s.params.w / 2.0,
                            s.params.h / 2.0,
                            s.params.hull_l / 2.0,
                        ),
                    };
                    if t >= 0.0 && t < hit_t {
                        hit_t = t;
                        what = Some(What::Unit(ui));
                    }
                    if t < 0.0 && m.alive {
                        let (cx, cz) = (m.x - ax, m.z - az);
                        let l2 = or((bx - ax) * (bx - ax) + (bz - az) * (bz - az), 1.0);
                        let k = clamp((cx * (bx - ax) + cz * (bz - az)) / l2, 0.0, 1.0);
                        let dd = hypot2(ax + (bx - ax) * k - m.x, az + (bz - az) * k - m.z);
                        let mid = m.id;
                        if dd < 2.5 && !self.proj[i].near.as_ref().is_some_and(|n| n.contains(&mid)) {
                            self.proj[i].near.get_or_insert_with(Vec::new).push(mid);
                            self.ai.near_miss(mid, 0.12);
                        }
                    }
                }
            } else {
                for di in 0..self.dummies.len() {
                    let d = &self.dummies[di];
                    if !d.alive {
                        continue;
                    }
                    let t = if d.kind == TKind::Vehicle {
                        seg_box(pa, pb, d.x, d.y + 1.4, d.z, d.yaw, 1.8, 1.4, 3.4)
                    } else {
                        seg_cyl(pa, pb, d.x, d.z, 0.32, d.y, d.y + dummy_h(d))
                    };
                    if t >= 0.0 && t < hit_t {
                        hit_t = t;
                        what = Some(What::Dummy(di));
                    }
                    if t < 0.0 {
                        let dd = hypot2((ax + bx) / 2.0 - d.x, (az + bz) / 2.0 - d.z);
                        let did = d.id;
                        if dd < 3.0 && !self.proj[i].near.as_ref().is_some_and(|n| n.contains(&did)) {
                            self.proj[i].near.get_or_insert_with(Vec::new).push(did);
                            let d = &mut self.dummies[di];
                            d.supp = min(1.2, d.supp + (if p.ammo == "coil120" { 0.6 } else { 0.09 }));
                        }
                    }
                }
            }
            if hit_t <= 1.0 {
                let what = what.unwrap();
                {
                    let key = format!(
                        "{}{}",
                        match &what {
                            What::Unit(_) | What::Dummy(_) => "target",
                            What::World(Some(_)) => "obstacle",
                            What::World(None) => "terrain",
                        },
                        p.meta.map_or(String::new(), |m| format!("-{m}"))
                    );
                    let o = &mut self.stats.end[p.side as usize - 1];
                    let v = o.get(&key).copied().unwrap_or(0.0);
                    o.set(key, or(v, 0.0) + 1.0);
                }
                let (hx, hy, hz) = (ax + (bx - ax) * hit_t, ay + (by - ay) * hit_t, az + (bz - az) * hit_t);
                let sp = hypot3(p.vx, p.vy, p.vz);
                let (calibre, mass, _, ty, pen) = ammo(p.ammo).unwrap();
                let h = normalize_hit(&HitIn {
                    calibre: Some(calibre),
                    mass: Some(mass),
                    velocity: Some(sp),
                    vel: Some([p.vx, p.vy, p.vz]),
                    point: Some([hx, hy, hz]),
                    ty: Some(ty),
                    pen,
                    side: Some(p.side),
                    weapon: Some(p.ammo.into()),
                    src: Some(p.src),
                    ..Default::default()
                });
                let hit_unit = if let What::Unit(ui) = what { Some(ui) } else { None };
                match what {
                    What::Unit(ui) => {
                        let hin = h.as_input();
                        let is_strider = matches!(self.units[ui].sim, Sim::Strider(_));
                        let (part, pen): (Option<String>, Option<bool>) = match &mut self.units[ui].sim {
                            Sim::Strider(s) => {
                                let (part, _, pen) = s.hit(&hin, dice);
                                (part.map(|p| strider::PART_NAMES[p].to_string()), Some(pen))
                            }
                            Sim::Hover(s) => match s.hit(&hin, None, dice) {
                                Some((pt, _, pen)) => (Some(pt), Some(pen)),
                                None => (None, None),
                            },
                            Sim::Mbt(s) => match s.hit::<dyn Ground>(&hin, dice) {
                                Some((pt, _, pen)) => (Some(pt), Some(pen)),
                                None => (None, None),
                            },
                        };
                        self.stats.hits[p.side as usize - 1] += 1.0;
                        let uid = self.units[ui].id;
                        let mut f =
                            vec![("x", Ev::N(hx)), ("y", Ev::N(hy)), ("z", Ev::N(hz)), ("id", Ev::N(uid as f64))];
                        match (part, is_strider) {
                            (Some(pt), _) => f.push(("part", Ev::S(pt))),
                            // (a destroyed STRIDER answers the hit's own part: null)
                            (None, true) => f.push(("part", Ev::Null)),
                            _ => {}
                        }
                        if let Some(pn) = pen {
                            f.push(("pen", Ev::B(pn)));
                        }
                        f.push(("ammo", Ev::S(p.ammo.into())));
                        self.ev("hit", f);
                        self.ai.near_miss(uid, 0.3);
                    }
                    What::Dummy(di) => {
                        let d = &self.dummies[di];
                        let a = p.ammo;
                        let dmg = if d.kind == TKind::Vehicle {
                            if a == "coil120" || a == "mbt120" {
                                260.0
                            } else if a == "needle" {
                                1.0
                            } else {
                                0.5
                            }
                        } else if a == "coil120" || a == "mbt120" {
                            200.0
                        } else if a == "needle" {
                            45.0
                        } else if a == "xm7" {
                            40.0
                        } else {
                            30.0
                        };
                        let rr = self.rnd();
                        let d = &mut self.dummies[di];
                        d.hp -= dmg * (0.7 + 0.6 * rr);
                        d.supp = min(1.2, d.supp + 0.5);
                        let did = d.id;
                        self.stats.hits[p.side as usize - 1] += 1.0;
                        self.ev(
                            "hit",
                            vec![
                                ("x", Ev::N(hx)),
                                ("y", Ev::N(hy)),
                                ("z", Ev::N(hz)),
                                ("dummy", Ev::N(did as f64)),
                                ("ammo", Ev::S(p.ammo.into())),
                            ],
                        );
                        if self.dummies[di].hp <= 0.0 {
                            self.kill_dummy(di);
                        }
                    }
                    What::World(_) => {}
                }
                let hit_dummy = if let What::Dummy(di) = what { Some(di) } else { None };
                if p.heat || p.ammo == "coil120" || p.ammo == "mbt120" {
                    let big = if p.heat { 1.0 } else { 0.7 };
                    self.ev("blast", vec![("x", Ev::N(hx)), ("y", Ev::N(hy)), ("z", Ev::N(hz)), ("big", Ev::N(big))]);
                    self.sound(hx, hy, hz, 600.0, p.side, "blast", None);
                    for ui in 0..self.units.len() {
                        let m = &self.units[ui];
                        if m.kind == UnitKind::Strider && m.alive && p.side == 1 {
                            let dd = hypot3(m.x - hx, m.y + 1.0 - hy, m.z - hz);
                            if dd < 7.0 && hit_unit != Some(ui) {
                                let k = 1.0 - dd / 7.0;
                                let (mx, mz, mid) = (m.x, m.z, m.id);
                                let raw = HitIn {
                                    ty: Some(HitType::Blast),
                                    energy: Some(9000.0 * k * big),
                                    impulse: Some(260.0 * k * big),
                                    direction: Some([(mx - hx) / or(dd, 1.0), 0.3, (mz - hz) / or(dd, 1.0)]),
                                    part: Some("stomach".into()),
                                    side: Some(1),
                                    ..Default::default()
                                };
                                if let Sim::Strider(s) = &mut self.units[ui].sim {
                                    s.hit(&raw, dice);
                                }
                                self.ai.near_miss(mid, 0.5 * k);
                            }
                        }
                    }
                    for di in 0..self.dummies.len() {
                        let d = &self.dummies[di];
                        if d.alive && p.side == 2 {
                            let dd = hypot2(d.x - hx, d.z - hz);
                            if dd < 5.0 && hit_dummy != Some(di) && d.kind != TKind::Vehicle {
                                let d = &mut self.dummies[di];
                                d.hp -= 80.0 * (1.0 - dd / 5.0);
                                d.supp = 1.2;
                                if d.hp <= 0.0 {
                                    self.kill_dummy(di);
                                }
                            }
                        }
                    }
                } else {
                    let unit = matches!(what, What::Unit(_) | What::Dummy(_));
                    self.ev(
                        "impact",
                        vec![
                            ("x", Ev::N(hx)),
                            ("y", Ev::N(hy)),
                            ("z", Ev::N(hz)),
                            ("ammo", Ev::S(p.ammo.into())),
                            ("unit", Ev::B(unit)),
                        ],
                    );
                }
                self.proj.remove(i);
                continue;
            }
            let p = &mut self.proj[i];
            p.x = bx;
            p.y = by;
            p.z = bz;
            if p.life <= 0.0 || p.y < -20.0 {
                let side = p.side;
                self.proj.remove(i);
                let o = &mut self.stats.end[side as usize - 1];
                let v = o.get(&"miss".to_string()).copied().unwrap_or(0.0);
                o.set("miss".into(), or(v, 0.0) + 1.0);
            }
        }
    }

    /// `B.targets()`.
    pub fn targets(&self) -> Vec<Target> {
        self.dummies
            .iter()
            .map(|d| Target {
                id: KnowId::Id(d.id),
                side: 1,
                kind: d.kind,
                x: d.x,
                y: d.y,
                z: d.z,
                vx: d.vx,
                vz: d.vz,
                h: dummy_h(d),
                alive: d.alive,
                firing: Some(d.firing),
                cover: if d.crouch { 0.6 } else { 0.0 },
            })
            .collect()
    }
}

impl Sandbox {
    /// `createSandbox({ seed })` on the sandbox island.
    pub fn new(seed: f64) -> Sandbox {
        Sandbox::on(Isl::sandbox(seed), seed, seed)
    }
    /// `createSandbox({ seed, island })`: `R` is `rng(opt.seed ?? 11)`, the AI's `opt.seed ?? 7`.
    pub fn on(isl: Isl, r_seed: f64, ai_seed: f64) -> Sandbox {
        Sandbox {
            isl,
            st: SbState {
                ai: SquadAi::new(ai_seed),
                units: Vec::new(),
                dummies: Vec::new(),
                proj: Vec::new(),
                events: Vec::new(),
                time: 0.0,
                stats: Stats::default(),
                next_id: 1,
                r: rng(r_seed),
            },
        }
    }

    fn place_sim(&self, sim: &mut Sim, x: f64, z: f64, yaw: f64) {
        self.isl.with_world(|w| {
            let env = Env { w };
            match sim {
                Sim::Strider(s) => s.place(x, z, yaw, &env),
                Sim::Hover(s) => s.place(x, z, yaw, &env),
                Sim::Mbt(s) => s.place(x, z, yaw, &mut Env { w } as &mut dyn Ground),
            }
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn add_unit(
        &mut self,
        kind: UnitKind,
        mut sim: Sim,
        x: f64,
        z: f64,
        yaw: f64,
        eye: f64,
        gun: Option<f64>,
        weapon_name: &'static str,
        weapon: Weapon,
        mag: f64,
        coax: Option<Cadence>,
        h: f64,
        tag: Option<String>,
        mbt_type: Option<&'static str>,
    ) -> u64 {
        self.place_sim(&mut sim, x, z, yaw);
        let id = self.st.next_id;
        self.st.next_id += 1;
        self.st.units.push(SbUnit {
            id,
            kind,
            mbt_type,
            sim,
            eye,
            gun,
            vehicle: kind != UnitKind::Strider,
            weapon_name,
            weapon,
            cad: Cadence { cd: 0.0, rl: 0.0, mag },
            coax,
            h,
            tag,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw: 0.0,
            head_yaw: None,
            alive: true,
            up: true,
            blind: false,
            prone: false,
            hp: 1.0,
            vx: 0.0,
            vz: 0.0,
            stum: false,
        });
        let k = self.st.units.len() - 1;
        self.st.sync(k, &self.isl.ground);
        id
    }
    /// `B.addStrider(x, z, yaw, { weapon, tag })`.
    pub fn add_strider(&mut self, x: f64, z: f64, yaw: f64, coil: bool, tag: Option<String>) -> u64 {
        let wn = if coil { "coil" } else { "xm7" };
        let w = wpn(wn);
        let s = Strider::new(self.st.next_id);
        self.add_unit(
            UnitKind::Strider,
            Sim::Strider(Box::new(s)),
            x,
            z,
            yaw,
            1.95,
            None,
            wn,
            Weapon { range: w.range, anti_armor: false, rpm: w.rpm },
            w.mag,
            None,
            2.1,
            tag,
            None,
        )
    }
    /// `B.addHover(x, z, yaw)`.
    pub fn add_hover(&mut self, x: f64, z: f64, yaw: f64) -> u64 {
        let t = HoverTank::new(self.st.next_id);
        self.add_unit(
            UnitKind::Hovertank,
            Sim::Hover(Box::new(t)),
            x,
            z,
            yaw,
            2.6,
            Some(1.6),
            "",
            Weapon { range: 900.0, anti_armor: true, rpm: 11.0 },
            1.0,
            Some(Cadence { cd: 0.0, rl: 0.0, mag: 60.0 }),
            2.6,
            None,
            None,
        )
    }
    /// `B.addMBT(type, x, z, yaw)` (the placeholder drive).
    pub fn add_mbt(&mut self, ty: &'static str, x: f64, z: f64, yaw: f64) -> u64 {
        let p = mbt_params(ty);
        let h = p.h;
        let t = Mbt::new(p.clone(), PlaceholderDrive::new(&p), self.st.next_id);
        self.add_unit(
            UnitKind::Mbt,
            Sim::Mbt(Box::new(t)),
            x,
            z,
            yaw,
            2.6,
            Some(2.0),
            "",
            Weapon { range: 1200.0, anti_armor: true, rpm: 9.0 },
            1.0,
            Some(Cadence { cd: 0.0, rl: 0.0, mag: 100.0 }),
            h,
            None,
            Some(ty),
        )
    }
    /// `B.addSquad(members, order)`.
    pub fn add_squad(&mut self, members: &[u64], order: Order) -> usize {
        let id = format!("S{}", self.st.ai.squads.len() + 1);
        self.st.ai.add_squad(&id, 2, members, Some(order))
    }
    /// `B.addDummy(kind, x, z, { crouch, yaw, advance })`.
    pub fn add_dummy(&mut self, kind: TKind, x: f64, z: f64, crouch: bool, yaw: f64, advance: Option<[f64; 2]>) -> u64 {
        let (h, hp, wn) = match kind {
            TKind::Vehicle => (3.0, 500.0, "tankgun"),
            TKind::Mg => (1.8, 100.0, "mg"),
            TKind::At => (1.8, 100.0, "law"),
            _ => (1.8, 100.0, "rifle"),
        };
        let w = wpn(wn);
        let id = self.st.next_id;
        self.st.next_id += 1;
        let cd = self.st.rnd() * 2.0;
        let y = self.isl.ground.h(x, z);
        self.st.dummies.push(Dummy {
            id,
            kind,
            x,
            z,
            y,
            h,
            hp,
            alive: true,
            wpn: w,
            wpn_name: wn,
            cad: Cadence { cd, rl: 0.0, mag: w.mag },
            firing: f64::INFINITY,
            crouch,
            supp: 0.0,
            spot: Default::default(),
            target: None,
            yaw,
            vx: 0.0,
            vz: 0.0,
            advance,
            cover: 0.0,
            laws: if kind == TKind::At { 3.0 } else { f64::INFINITY },
        });
        id
    }

    /// `B.step(dt)`: the events of the step.
    pub fn step(&mut self, dt: f64, dice: &mut dyn Dice) -> &[SbEvent] {
        let Sandbox { isl, st } = self;
        st.time += dt;
        st.events.clear();
        for k in 0..st.units.len() {
            st.sync(k, &isl.ground);
        }
        isl.with_world(|w| {
            let views: Vec<Unit> = st.units.iter().map(|u| u.view()).collect();
            let targets = st.targets();
            st.ai.update(dt, &targets, &views, w);
            for k in 0..st.units.len() {
                st.drive_unit(k, dt, w, dice);
            }
            for k in 0..st.dummies.len() {
                st.dummy_step(k, dt, w, &isl.ground);
            }
            st.proj_step(dt, w, dice);
        });
        for k in 0..st.units.len() {
            st.sync(k, &isl.ground);
        }
        &st.events
    }

    /// `setupScenario(B, name)`.
    pub fn setup(&mut self, name: &str) {
        let rw = self.isl.spawn_rw.clone();
        let pad = self.isl.pad;
        let sq = |b: &mut Sandbox, n: usize, cx: f64, cz: f64| -> Vec<u64> {
            (0..n)
                .map(|i| {
                    let tag = format!("R1-{:0>2}", b.st.units.len() + 1);
                    b.add_strider(cx + (i % 3) as f64 * 3.0 - 3.0, cz + (i / 3) as f64 * 3.0, PI, i == 0, Some(tag))
                })
                .collect()
        };
        use super::squadai::OrderType::*;
        match name {
            "patrol" => {
                let a = sq(self, 4, rw[0][0], rw[0][1]);
                let o = Order {
                    ty: Patrol,
                    x: None,
                    z: None,
                    r: None,
                    points: vec![[-40.0, -60.0], [40.0, -40.0], [60.0, 40.0], [-50.0, 30.0]],
                };
                self.add_squad(&a, o);
            }
            "assault" | "combined" => {
                let mut a = sq(self, 4, rw[0][0], rw[0][1]);
                let mut b = sq(self, 4, rw[2][0], rw[2][1]);
                if name == "combined" {
                    a.push(self.add_hover(rw[1][0], rw[1][1] - 10.0, PI));
                    b.push(self.add_mbt("m1a2", rw[1][0] + 18.0, rw[1][1] - 16.0, PI));
                }
                self.add_squad(&a, Order::at(Take, pad[0], pad[1] + 40.0, Some(30.0)));
                self.add_squad(&b, Order::at(Take, pad[0] + 20.0, pad[1] + 60.0, Some(30.0)));
                self.place_defenders(9, name == "combined", false);
            }
            "outnumbered" => {
                let a = sq(self, 3, 0.0, -40.0);
                self.add_squad(&a, Order::at(Take, 0.0, 90.0, Some(20.0)));
                self.place_defenders(14, true, false);
            }
            "flank" => {
                let a = sq(self, 4, -10.0, -30.0);
                self.add_squad(&a, Order::at(Take, 0.0, 100.0, Some(20.0)));
                self.place_defenders(7, false, true);
            }
            "defend" => {
                let mut a = sq(self, 4, pad[0], pad[1]);
                a.push(self.add_hover(pad[0] + 15.0, pad[1] - 25.0, 0.0));
                self.add_squad(&a, Order::at(Defend, pad[0], pad[1], Some(28.0)));
                for i in 0..8 {
                    let kind = [TKind::Inf, TKind::Inf, TKind::Mg, TKind::At][i % 4];
                    let fi = i as f64;
                    self.add_dummy(
                        kind,
                        -60.0 + fi * 16.0,
                        150.0 + (i % 2) as f64 * 8.0,
                        false,
                        0.0,
                        Some([pad[0] + (fi - 4.0) * 5.0, pad[1] + 12.0]),
                    );
                }
            }
            _ => panic!("scenario {name}"),
        }
    }
    /// `placeDefenders(B, n, withTank, dugIn)`.
    pub fn place_defenders(&mut self, n: usize, with_tank: bool, dug_in: bool) {
        let mut spots: Vec<(usize, usize)> = Vec::new();
        for (oi, o) in self.isl.prep.obstacles.iter().enumerate() {
            for (k, cp) in o.cover.iter().enumerate() {
                if o.mat == "wall" && cp.nz > 0.6 && cp.z > 40.0 && cp.z < 140.0 && cp.x.abs() < 110.0 {
                    spots.push((oi, k));
                }
            }
        }
        let cz = |s: &(usize, usize)| self.isl.prep.obstacles[s.0].cover[s.1].z;
        spots.sort_by(|a, b| {
            let d = cz(a) - cz(b);
            d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        let kinds = [
            TKind::Mg,
            TKind::Inf,
            TKind::At,
            TKind::Inf,
            TKind::Inf,
            TKind::Mg,
            TKind::At,
            TKind::Inf,
            TKind::Inf,
            TKind::Mg,
            TKind::Inf,
            TKind::At,
            TKind::Inf,
            TKind::Inf,
        ];
        let mut used: Vec<[f64; 2]> = Vec::new();
        for s in spots {
            if used.len() >= n {
                break;
            }
            let (x, z) = {
                let cp = &self.isl.prep.obstacles[s.0].cover[s.1];
                (cp.x, cp.z)
            };
            if used.iter().any(|u| hypot2(u[0] - x, u[1] - z) < (if dug_in { 4.0 } else { 7.0 })) {
                continue;
            }
            if dug_in && x.abs() > 45.0 {
                continue;
            }
            used.push([x, z]);
            self.isl.prep.obstacles[s.0].cover[s.1].taken.set(Taken::Tf);
            self.add_dummy(kinds[used.len() - 1], x, z, true, 0.0, None);
        }
        if with_tank {
            self.add_dummy(TKind::Vehicle, 20.0, 150.0, false, 0.0, None);
        }
    }
}
