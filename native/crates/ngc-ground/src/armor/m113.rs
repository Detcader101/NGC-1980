//! game/js/units/armor/m113.js: the M113A2 as a whole (createM113): the track sim with its troops as payload, the
//! aluminium hull's game armour, the commander's M2HB, the rear ramp, the trim vane and bilge pumps, mounting and
//! dismounting, electrics. Expression by expression.

use super::armordamage::{ArmorDamage, VehParts, extend_armor};
use super::ballistics::{Armor, Comp, Hit, HitResult, Kill, Plate, kill_state, make_armor, plate, resolve_hit, round};
use super::params::{TROOP_KG, m113a2};
use super::trackfm::{ResetOpts, TEvent, TrackEnv, TrackSim};
use crate::wheeled::vehiclefm::EvVal;
use ngc_core::jsmath;
use std::rc::Rc;

/// The M2HB (`M113A2.MG`).
pub const MG_PIVOT: [f64; 3] = [0.06, 2.27, -0.95];
pub const MG_RPM: f64 = 500.0;
pub const MG_BELT: f64 = 100.0;

fn hc(id: &str, kind: &'static str, c: [f64; 3], h: [f64; 3], ext: bool) -> Comp {
    Comp { id: id.into(), kind, turret: false, c, h, ext, hp: 1.0 }
}

/// `M113_ARMOR` (before `extendArmor`).
pub fn m113_armor() -> (Vec<Plate>, Vec<Comp>) {
    let s45 = std::f64::consts::FRAC_1_SQRT_2;
    let mut p = Vec::new();
    p.push(plate(
        "upperFront",
        false,
        [0.0, 1.40, -1.87],
        [0.0, s45, -s45],
        [1.0, 0.0, 0.0],
        1.25,
        0.32,
        20.0,
        true,
        false,
        None,
    ));
    p.push(plate(
        "lowerFront",
        false,
        [0.0, 0.7, -2.25],
        [0.0, -0.5, -0.87],
        [1.0, 0.0, 0.0],
        1.0,
        0.35,
        18.0,
        true,
        false,
        None,
    ));
    for s in [-1.0, 1.0] {
        p.push(plate(
            if s < 0.0 { "sideL" } else { "sideR" },
            false,
            [s * 1.27, 1.4, 0.0],
            [s, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            2.4,
            0.42,
            18.0,
            true,
            false,
            None,
        ));
        p.push(plate(
            if s < 0.0 { "lowerSideL" } else { "lowerSideR" },
            false,
            [s * 1.27, 0.75, 0.0],
            [s, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            2.4,
            0.25,
            14.0,
            true,
            false,
            Some(if s < 0.0 { "trackL" } else { "trackR" }),
        ));
    }
    p.push(plate(
        "ramp",
        false,
        [0.0, 1.15, 2.45],
        [0.0, 0.2, 1.0],
        [1.0, 0.0, 0.0],
        1.2,
        0.7,
        16.0,
        true,
        false,
        None,
    ));
    p.push(plate(
        "roof",
        false,
        [0.0, 1.85, 0.2],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
        1.25,
        2.2,
        13.0,
        true,
        false,
        None,
    ));
    p.push(plate(
        "belly",
        false,
        [0.0, 0.44, 0.0],
        [0.0, -1.0, 0.0],
        [1.0, 0.0, 0.0],
        0.9,
        2.4,
        11.0,
        true,
        false,
        None,
    ));
    let c = vec![
        hc("driver", "crew", [-0.65, 1.2, -1.7], [0.3, 0.45, 0.35], false),
        hc("commander", "crew", [0.25, 1.4, -0.4], [0.3, 0.6, 0.3], false),
        hc("engine", "engine", [0.5, 1.05, -1.7], [0.5, 0.5, 0.55], false),
        hc("transmission", "drive", [0.0, 0.75, -2.15], [0.85, 0.25, 0.2], false),
        hc("fuel", "fuel", [-0.75, 1.0, 1.6], [0.2, 0.45, 0.6], false),
        hc("troopsL", "crew", [-0.75, 1.15, 0.9], [0.3, 0.55, 1.2], false),
        hc("troopsR", "crew", [0.75, 1.15, 0.9], [0.3, 0.55, 1.2], false),
        hc("radio", "radio", [0.4, 1.4, 0.1], [0.2, 0.2, 0.2], false),
        hc("mg", "mg", [0.25, 2.2, -0.4], [0.3, 0.15, 0.5], true),
        hc("trackL", "track", [-1.08, 0.45, 0.0], [0.2, 0.45, 2.2], true),
        hc("trackR", "track", [1.08, 0.45, 0.0], [0.2, 0.45, 2.2], true),
    ];
    (p, c)
}

/// A seat index or all (`dismount` / `mount`: a seat index, 'all', 'any').
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    I(usize),
    All,
    Any,
}

/// The APC's input for a frame (`inp`); `None` = not given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    pub throttle: Option<f64>,
    pub brake: Option<f64>,
    pub steer: Option<f64>,
    pub range: Option<&'static str>,
    pub park: Option<bool>,
    pub starter: bool,
    pub fuel_on: Option<bool>,
    pub mg_trav: f64,
    pub mg_elev: f64,
    pub fire50: bool,
    pub ramp: Option<bool>,
    pub vane: Option<bool>,
    pub pumps: Option<bool>,
    pub dismount: Option<Seat>,
    pub mount: Option<Seat>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mg {
    pub az: f64,
    pub el: f64,
    pub ammo: f64,
    pub ready: f64,
    pub t: f64,
    pub firing: bool,
    pub reload: f64,
}

/// `createM113(opt)`.
pub struct M113 {
    pub fm: TrackSim,
    pub armor: Armor,
    pub mg: Mg,
    pub ramp: f64,
    pub ramp_want: f64,
    pub vane: f64,
    pub vane_want: f64,
    /// `V.pumpSwitch` (undefined at first: false)
    pub pump_switch: bool,
    pub seats: Vec<bool>,
    pub crew_driver: f64,
    pub crew_commander: f64,
    pub batt: f64,
    pub volts: f64,
    pub generator: bool,
    pub fire_where: Option<String>,
    pub events: Vec<TEvent>,
    pub time: f64,
    pub drive_k: Option<f64>,
    pub dmg_x: ArmorDamage,
}

impl M113 {
    /// `createM113(opt)`: `troops` = `opt.troops ?? 11`, `seed` = `opt.seed || 11`.
    pub fn new(troops: Option<usize>, seed: Option<u32>, substep: Option<f64>) -> M113 {
        let troops = troops.unwrap_or(11);
        let mut fm = TrackSim::new(Rc::new(m113a2()), substep);
        fm.payload = troops as f64 * TROOP_KG;
        let (plates, mut comps) = m113_armor();
        extend_armor(&mut comps, "m113");
        let armor = make_armor([0.0; 3], plates, comps, seed.filter(|s| *s != 0).unwrap_or(11));
        M113 {
            fm,
            armor,
            mg: Mg { az: 0.0, el: 0.0, ammo: 2000.0, ready: 100.0, t: 0.0, firing: false, reload: 0.0 },
            ramp: 0.0,
            ramp_want: 0.0,
            vane: 0.0,
            vane_want: 0.0,
            pump_switch: false,
            seats: (0..11).map(|i| i < troops).collect(),
            crew_driver: 1.0,
            crew_commander: 1.0,
            batt: 1.0,
            volts: 24.0,
            generator: false,
            fire_where: None,
            events: Vec::new(),
            time: 0.0,
            drive_k: None,
            dmg_x: ArmorDamage::new("m113"),
        }
    }

    fn hp(&self, id: &str) -> f64 {
        self.armor.hp(id)
    }
    pub fn mg_dir(&self) -> [f64; 3] {
        let r = &self.fm.r;
        let ce = jsmath::cos(self.mg.el);
        let x = -jsmath::sin(self.mg.az) * ce;
        let y = jsmath::sin(self.mg.el);
        let z = -jsmath::cos(self.mg.az) * ce;
        [r[0] * x + r[1] * y + r[2] * z, r[3] * x + r[4] * y + r[5] * z, r[6] * x + r[7] * y + r[8] * z]
    }
    fn seated(&self) -> f64 {
        self.seats.iter().filter(|s| **s).count() as f64
    }

    /// `V.step(dt, env, inp)`.
    pub fn step(&mut self, dt: f64, env: &mut dyn TrackEnv, inp: &Input) -> &[TEvent] {
        self.events.clear();
        self.time += dt;
        self.crew_driver = self.hp("driver");
        self.crew_commander = self.hp("commander");
        self.fm.dmg.engine = self.hp("engine");
        self.fm.dmg.trans = self.hp("transmission") * self.drive_k.unwrap_or(1.0);
        if self.hp("trackL") <= 0.0 {
            self.fm.dmg.thrown[0] = true;
        }
        if self.hp("trackR") <= 0.0 {
            self.fm.dmg.thrown[1] = true;
        }
        let drv = self.crew_driver > 0.0;
        let c = &mut self.fm.ctl;
        c.throttle = if drv { inp.throttle.unwrap_or(c.throttle) } else { 0.0 };
        c.brake = if drv { inp.brake.unwrap_or(0.0) } else { 0.3 };
        c.steer = if drv { inp.steer.unwrap_or(0.0) } else { 0.0 };
        c.range = if drv { inp.range.unwrap_or(c.range) } else { "N" };
        c.park = inp.park.unwrap_or(c.park);
        c.starter = inp.starter;
        c.fuel_on = inp.fuel_on.unwrap_or(c.fuel_on);
        if let Some(r) = inp.ramp {
            self.ramp_want = if r { 1.0 } else { 0.0 };
        }
        if let Some(v) = inp.vane {
            self.vane_want = if v { 1.0 } else { 0.0 };
        }
        if let Some(p) = inp.pumps {
            self.pump_switch = p;
        }
        self.fm.water.pumps = self.pump_switch && self.batt > 0.05;
        let pwr = self.batt > 0.05;
        if pwr {
            self.ramp += jsmath::max(-dt / 8.0, jsmath::min(dt / 8.0, self.ramp_want - self.ramp));
        }
        self.vane += jsmath::max(-dt / 6.0, jsmath::min(dt / 6.0, self.vane_want - self.vane));
        self.fm.water.vane = self.vane > 0.95;
        self.fm.water.extra_leak = if self.ramp > 0.05 { 0.3 * self.ramp } else { 0.0 };
        self.fm.payload = self.seated() * TROOP_KG;
        let evs: Vec<TEvent> = self.fm.step(dt, env).to_vec();
        self.events.extend(evs);
        self.generator = self.fm.eng.running && self.fm.eng.w * 9.549 > 900.0;
        self.batt = jsmath::max(
            0.0,
            jsmath::min(
                1.0,
                self.batt
                    + (if self.generator { 0.004 } else { -(if self.fm.water.pumps { 0.0006 } else { 0.0001 }) }) * dt,
            ),
        );
        self.volts = if self.generator { 28.0 } else { 22.0 + 3.0 * self.batt };
        let cmd = self.crew_commander > 0.0 && self.hp("mg") > 0.0;
        if cmd {
            self.mg.az += -or0(inp.mg_trav) * 0.8 * dt;
            self.mg.el = jsmath::max(-0.17, jsmath::min(0.9, self.mg.el + or0(inp.mg_elev) * 0.5 * dt));
        }
        self.mg.t = jsmath::max(0.0, self.mg.t - dt);
        self.mg.firing = inp.fire50 && cmd && self.mg.ready > 0.0;
        while self.mg.firing && self.mg.t <= 0.0 && self.mg.ready > 0.0 {
            self.mg.t += 60.0 / MG_RPM;
            self.mg.ready -= 1.0;
            self.mg.ammo -= 1.0;
            let dir = self.mg_dir();
            let pv = MG_PIVOT;
            let p = self.fm.to_world(&[
                pv[0] - jsmath::sin(self.mg.az) * 1.29,
                pv[1],
                pv[2] - jsmath::cos(self.mg.az) * 1.29,
            ]);
            let tracer = self.mg.ammo % 5.0 == 0.0;
            self.events.push(TEvent::with(
                "shot",
                vec![
                    ("weapon", EvVal::Str("mg50".into())),
                    ("round", EvVal::Str("M2AP".into())),
                    ("p", EvVal::Vec3(p)),
                    ("dir", EvVal::Vec3(dir)),
                    ("v0", EvVal::Num(round("M2AP").mv)),
                    ("tracer", EvVal::Bool(tracer)),
                ],
            ));
        }
        if self.mg.ready <= 0.0 && self.mg.ammo > 0.0 && self.mg.reload == 0.0 {
            self.mg.reload = 7.0;
        }
        if self.mg.reload != 0.0 && !self.mg.reload.is_nan() {
            self.mg.reload -= dt;
            if self.mg.reload <= 0.0 {
                self.mg.reload = 0.0;
                self.mg.ready = jsmath::min(MG_BELT, self.mg.ammo);
            }
        }
        if let Some(d) = inp.dismount {
            if self.ramp > 0.9 {
                let idx: Vec<usize> = match d {
                    Seat::All => (0..self.seats.len()).filter(|i| self.seats[*i]).collect(),
                    Seat::I(i) => vec![i],
                    Seat::Any => vec![],
                };
                for i in idx {
                    if self.seats.get(i).copied().unwrap_or(false) {
                        self.seats[i] = false;
                        self.events.push(TEvent::with("dismount", vec![("seat", EvVal::Num(i as f64))]));
                    }
                }
            }
        }
        if let Some(m) = inp.mount {
            if self.ramp > 0.9 {
                let i = match m {
                    Seat::Any => self.seats.iter().position(|s| !*s),
                    Seat::I(i) => Some(i),
                    Seat::All => None,
                };
                if let Some(i) = i {
                    if i < self.seats.len() && !self.seats[i] {
                        self.seats[i] = true;
                        self.events.push(TEvent::with("mount", vec![("seat", EvVal::Num(i as f64))]));
                    }
                }
            }
        }
        let parts = VehParts {
            drive_k: &mut self.drive_k,
            gyro: None,
            fire_where: &mut self.fire_where,
            fire_halon: None,
            bailed: None,
        };
        let ex = self.dmg_x.update(dt, &mut self.fm, &mut self.armor, parts);
        self.events.extend(ex);
        &self.events
    }

    /// `V.hit(h)`.
    pub fn hit(&mut self, h: &Hit) -> (HitResult, Kill) {
        let r = resolve_hit(&mut self.armor, h, 0.0);
        for e in &r.events {
            if e.ty == "fire" && self.fire_where.is_none() {
                if let Some((_, EvVal::Str(w))) = e.x.iter().find(|(k, _)| *k == "where") {
                    self.fire_where = Some(w.clone());
                }
            }
        }
        let k = kill_state(&self.armor);
        (r, k)
    }

    /// `V.reset(x, z, yaw, env, o)` (`o.ramp`, `o.vane`, `o.pumps` beside the track sim's options).
    pub fn reset(
        &mut self,
        x: f64,
        z: f64,
        yaw: f64,
        env: Option<&mut dyn TrackEnv>,
        o: &ResetOpts,
        ramp: bool,
        vane: bool,
        pumps: bool,
    ) {
        self.fm.reset(x, z, yaw, env, o);
        self.ramp = if ramp { 1.0 } else { 0.0 };
        self.ramp_want = self.ramp;
        self.vane = if vane { 1.0 } else { 0.0 };
        self.vane_want = self.vane;
        self.fm.water.vane = self.vane > 0.95;
        self.pump_switch = pumps;
        self.fm.water.pumps = self.pump_switch;
        self.fm.payload = self.seated() * TROOP_KG;
    }
}

#[inline]
fn or0(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 0.0 } else { x }
}
