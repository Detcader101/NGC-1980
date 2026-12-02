//! game/js/units/armor/m60a3.js: the M60A3 TTS as a whole (createM60A3): the track sim, the game armour
//! (M60A3_ARMOR + armordamage's extra components), the turret and gun drives with the stabiliser, the sights, the laser
//! rangefinder and the ballistic computer, the main gun with its racks and loader, the coax and the commander's .50,
//! the crew, electrics, fire and Halon. Expression by expression. `Math.random` (the Halon's success) is an [`Rnd`].

use super::armordamage::{ArmorDamage, VehParts, extend_armor};
use super::ballistics::{
    Armor, Comp, Hit, HitResult, Kill, Plate, fire_table, kill_state, make_armor, plate, resolve_hit, round,
};
use super::params::{TrackSpec, m60a3};
use super::trackfm::{ResetOpts, TEvent, TrackEnv, TrackSim};
use crate::wheeled::vehiclefm::{EvVal, Rnd};
use ngc_core::jsmath;
use std::f64::consts::PI;
use std::rc::Rc;

const D2R: f64 = PI / 180.0;

/// The turret table (`M60A3.TURRET`).
pub struct Turret {
    pub ring: [f64; 3],
    pub trunnion: [f64; 3],
    pub muzzle_fwd: f64,
    pub traverse: f64,
    pub elev_rate: f64,
    pub el_max: f64,
    pub el_min: f64,
    pub manual_trav: f64,
    pub manual_elev: f64,
    pub servo_tau: f64,
    pub acc: f64,
    pub stab_gain: f64,
    pub recoil_len: f64,
}
pub fn turret() -> Turret {
    Turret {
        ring: [0.0, 1.754, -0.51],
        trunnion: [0.0, 2.097, -1.631],
        muzzle_fwd: 4.267,
        traverse: 22.5 * PI / 180.0,
        elev_rate: 4.0 * PI / 180.0,
        el_max: 20.0 * PI / 180.0,
        el_min: -10.0 * PI / 180.0,
        manual_trav: 2.2 * PI / 180.0,
        manual_elev: 0.9 * PI / 180.0,
        servo_tau: 0.07,
        acc: 60.0 * PI / 180.0,
        stab_gain: 0.95,
        recoil_len: 0.30,
    }
}

fn hc(id: &str, kind: &'static str, turret: bool, c: [f64; 3], h: [f64; 3], ext: bool) -> Comp {
    Comp { id: id.into(), kind, turret, c, h, ext, hp: 1.0 }
}

/// `M60A3_ARMOR`: plates and components (before `extendArmor`).
pub fn m60a3_armor() -> (Vec<Plate>, Vec<Comp>) {
    let mut p = Vec::new();
    let s65 = jsmath::sin(65.0 * D2R);
    let c65 = jsmath::cos(65.0 * D2R);
    let s55 = jsmath::sin(55.0 * D2R);
    let c55 = jsmath::cos(55.0 * D2R);
    p.push(plate(
        "glacis",
        false,
        [0.0, 1.3, -3.1],
        [0.0, s65, -c65],
        [1.0, 0.0, 0.0],
        1.6,
        0.75,
        110.0,
        false,
        false,
        None,
    ));
    p.push(plate(
        "lowerFront",
        false,
        [0.0, 0.7, -3.2],
        [0.0, -s55, -c55],
        [1.0, 0.0, 0.0],
        1.6,
        0.3,
        100.0,
        false,
        false,
        None,
    ));
    for s in [-1.0, 1.0] {
        let tr = if s < 0.0 { "trackL" } else { "trackR" };
        p.push(plate(
            if s < 0.0 { "sideL" } else { "sideR" },
            false,
            [s * 1.1, 1.0, -1.2],
            [s, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            2.1,
            0.5,
            75.0,
            false,
            false,
            Some(tr),
        ));
        p.push(plate(
            if s < 0.0 { "sideRearL" } else { "sideRearR" },
            false,
            [s * 1.1, 1.0, 2.2],
            [s, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            1.2,
            0.5,
            45.0,
            false,
            false,
            Some(tr),
        ));
        p.push(plate(
            if s < 0.0 { "trackRunL" } else { "trackRunR" },
            false,
            [s * 1.82, 0.55, 0.0],
            [s, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            3.2,
            0.45,
            25.0,
            false,
            true,
            Some(tr),
        ));
    }
    p.push(plate(
        "rear",
        false,
        [0.0, 1.1, 3.45],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0],
        1.6,
        0.6,
        30.0,
        false,
        false,
        None,
    ));
    p.push(plate(
        "deck",
        false,
        [0.0, 1.95, 1.8],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
        1.6,
        1.6,
        30.0,
        false,
        false,
        None,
    ));
    p.push(plate(
        "belly",
        false,
        [0.0, 0.47, 0.0],
        [0.0, -1.0, 0.0],
        [1.0, 0.0, 0.0],
        1.1,
        3.3,
        18.0,
        false,
        false,
        None,
    ));
    p.push(plate(
        "mantlet",
        true,
        [0.0, 0.343, -1.40],
        [0.0, 0.2, -1.0],
        [1.0, 0.0, 0.0],
        0.5,
        0.35,
        180.0,
        false,
        false,
        Some("gun"),
    ));
    for s in [-1.0, 1.0] {
        p.push(plate(
            "turretFront",
            true,
            [s * 0.85, 0.42, -0.95],
            [s * 0.5, 0.35, -0.8],
            [0.0, 1.0, 0.0],
            0.4,
            0.45,
            220.0,
            false,
            false,
            None,
        ));
        p.push(plate(
            "turretSide",
            true,
            [s * 1.33, 0.42, 0.35],
            [s, 0.3, 0.0],
            [0.0, 0.0, 1.0],
            1.45,
            0.4,
            85.0,
            false,
            false,
            None,
        ));
    }
    p.push(plate(
        "bustle",
        true,
        [0.0, 0.62, 2.0],
        [0.0, 0.15, 1.0],
        [1.0, 0.0, 0.0],
        1.1,
        0.3,
        50.0,
        false,
        false,
        None,
    ));
    p.push(plate(
        "turretRoof",
        true,
        [0.0, 0.95, 0.25],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
        1.25,
        1.75,
        25.0,
        false,
        false,
        Some("sightThermal"),
    ));
    p.push(plate(
        "cupola",
        true,
        [0.6, 1.15, 0.3],
        [0.0, 0.6, -0.8],
        [1.0, 0.0, 0.0],
        0.4,
        0.25,
        50.0,
        false,
        false,
        Some("cupola"),
    ));
    let c = vec![
        hc("driver", "crew", false, [0.0, 1.1, -2.3], [0.4, 0.45, 0.45], false),
        hc("hullAmmo", "ammo", false, [0.75, 1.0, -2.2], [0.4, 0.4, 0.6], false),
        hc("floorAmmo", "ammo", false, [-0.6, 0.75, -0.6], [0.45, 0.2, 0.5], false),
        hc("fuelL", "fuel", false, [-0.9, 1.1, 1.1], [0.25, 0.45, 0.45], false),
        hc("fuelR", "fuel", false, [0.9, 1.1, 1.1], [0.25, 0.45, 0.45], false),
        hc("engine", "engine", false, [0.0, 1.15, 2.1], [0.8, 0.55, 0.7], false),
        hc("transmission", "drive", false, [0.0, 0.9, 3.05], [0.9, 0.35, 0.3], false),
        hc("trackL", "track", false, [-1.46, 0.5, 0.0], [0.36, 0.5, 3.3], true),
        hc("trackR", "track", false, [1.46, 0.5, 0.0], [0.36, 0.5, 3.3], true),
        hc("gunner", "crew", true, [0.5, -0.1, -0.55], [0.3, 0.45, 0.35], false),
        hc("commander", "crew", true, [0.55, 0.15, 0.35], [0.3, 0.55, 0.35], false),
        hc("loader", "crew", true, [-0.6, -0.1, 0.0], [0.3, 0.6, 0.4], false),
        hc("readyAmmo", "ammo", true, [0.0, 0.6, 1.72], [0.8, 0.22, 0.24], false),
        hc("breech", "gun", true, [0.0, 0.343, -0.2], [0.25, 0.25, 0.7], false),
        hc("turretDrive", "hydraulic", true, [0.2, -0.45, -0.3], [0.35, 0.2, 0.3], false),
        hc("computer", "fc", true, [0.85, 0.1, -0.2], [0.15, 0.2, 0.25], false),
        hc("laser", "fc", true, [0.55, 0.7, -0.75], [0.15, 0.15, 0.2], false),
        hc("sightDay", "sight", true, [0.5, 0.85, -0.7], [0.12, 0.12, 0.15], false),
        hc("sightThermal", "sight", true, [0.75, 0.85, -0.45], [0.18, 0.15, 0.2], true),
        hc("radio", "radio", true, [0.1, 0.75, 1.75], [0.4, 0.13, 0.13], false),
        hc("gun", "gun", true, [0.0, 0.343, -3.255], [0.12, 0.12, 2.134], true),
        hc("cupola", "mg", true, [0.6, 1.1, 0.3], [0.4, 0.2, 0.4], true),
    ];
    (p, c)
}

/// `RACKS`: id, capacity, game load time.
pub const RACKS: [(&str, f64, f64); 3] =
    [("readyAmmo", 13.0, 7.5), ("hullAmmo", 26.0, 13.0), ("floorAmmo", 24.0, 11.0)];
/// `DEFAULT_LOAD`.
pub fn default_load() -> Vec<(&'static str, Vec<(&'static str, f64)>)> {
    vec![
        ("readyAmmo", vec![("M735", 7.0), ("M456", 5.0), ("M393", 1.0)]),
        ("hullAmmo", vec![("M735", 14.0), ("M456", 9.0), ("M393", 3.0)]),
        ("floorAmmo", vec![("M735", 12.0), ("M456", 8.0), ("M393", 4.0)]),
    ]
}

/// The tank's input for a frame (`inp`); `None` = not given (`??` / `undefined`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    pub throttle: Option<f64>,
    pub brake: Option<f64>,
    pub steer: Option<f64>,
    pub range: Option<&'static str>,
    pub park: Option<bool>,
    pub starter: bool,
    pub fuel_on: Option<bool>,
    pub master: Option<bool>,
    pub power: Option<bool>,
    pub stab: Option<bool>,
    pub sight: Option<&'static str>,
    pub tts_mag: Option<f64>,
    pub tts_polarity: Option<&'static str>,
    pub ammo: Option<&'static str>,
    pub trav: f64,
    pub elev: f64,
    pub lase: bool,
    pub dump: bool,
    pub autoload: Option<bool>,
    pub fire: bool,
    pub manual_fire: bool,
    pub coax: bool,
    pub cup_trav: f64,
    pub cup_elev: f64,
    pub fire50: bool,
    pub extinguish: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Laser {
    pub range: Option<f64>,
    pub t: f64,
    pub ready: bool,
    pub returns: f64,
    pub fault: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Fc {
    pub range: f64,
    pub ammo: &'static str,
    pub se: f64,
    pub lead: f64,
    pub track: f64,
    pub solved: bool,
    pub battlesight: bool,
    pub tof: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Gun {
    /// 'empty' | 'loading' | 'ready'
    pub state: &'static str,
    pub round: Option<&'static str>,
    pub load_t: f64,
    pub load_need: f64,
    pub recoil: f64,
    pub fired: f64,
    pub rack: Option<&'static str>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Coax {
    pub ammo: f64,
    pub t: f64,
    pub firing: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Mg50 {
    pub ammo: f64,
    pub ready: f64,
    pub t: f64,
    pub az: f64,
    pub el: f64,
    pub firing: bool,
    /// `m.reload` (undefined at first: 0 reads the same)
    pub reload: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Crew {
    pub driver: f64,
    pub gunner: f64,
    pub commander: f64,
    pub loader: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Elec {
    pub batt: f64,
    pub volts: f64,
    pub generator: bool,
    pub master: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Fire {
    pub where_: Option<String>,
    pub t: f64,
    pub halon: f64,
    pub halon_due: Option<f64>,
}

/// `createM60A3(opt)`.
pub struct M60A3 {
    pub fm: TrackSim,
    pub armor: Armor,
    pub tu: Turret,
    pub az: f64,
    pub el: f64,
    pub az_rate: f64,
    pub el_rate: f64,
    pub los_az: f64,
    pub los_el: f64,
    pub stab: bool,
    pub power: bool,
    pub hyd_p: f64,
    pub sight: &'static str,
    pub tts_mag: f64,
    pub tts_polarity: &'static str,
    pub tts_cool: f64,
    pub laser: Laser,
    pub fc: Fc,
    pub gun: Gun,
    pub next: &'static str,
    pub racks: Vec<(&'static str, Vec<(&'static str, f64)>)>,
    pub coax: Coax,
    pub mg50: Mg50,
    pub crew: Crew,
    pub elec: Elec,
    pub gyro: f64,
    pub fire: Fire,
    pub bailed: bool,
    pub events: Vec<TEvent>,
    pub time: f64,
    /// `T.cmdAz` / `T.cmdEl` (undefined at first: `|| 0`)
    pub cmd_az: f64,
    pub cmd_el: f64,
    pub stab_mode: &'static str,
    /// `T.driveK` (set by the damage model; `?? 1`)
    pub drive_k: Option<f64>,
    pub dmg_x: ArmorDamage,
    pub rnd: Rnd,
}

impl M60A3 {
    /// `createM60A3(opt)`: `seed` = `opt.seed || 7` (the armour's dice), `substep` the track sim's; `rnd` stands for
    /// `Math.random`.
    pub fn new(seed: Option<u32>, substep: Option<f64>, rnd: Rnd) -> M60A3 {
        let spec: Rc<TrackSpec> = Rc::new(m60a3());
        let fm = TrackSim::new(spec, substep);
        let (plates, mut comps) = m60a3_armor();
        extend_armor(&mut comps, "m60");
        let tu = turret();
        let armor = make_armor(tu.ring, plates, comps, seed.filter(|s| *s != 0).unwrap_or(7));
        let mut t = M60A3 {
            fm,
            armor,
            tu,
            az: 0.0,
            el: 0.0,
            az_rate: 0.0,
            el_rate: 0.0,
            los_az: 0.0,
            los_el: 0.0,
            stab: true,
            power: true,
            hyd_p: 0.0,
            sight: "day",
            tts_mag: 8.0,
            tts_polarity: "wh",
            tts_cool: 0.0,
            laser: Laser { range: None, t: 0.0, ready: true, returns: 0.0, fault: false },
            fc: Fc {
                range: 1200.0,
                ammo: "M735",
                se: 0.0,
                lead: 0.0,
                track: 0.0,
                solved: false,
                battlesight: true,
                tof: f64::NAN,
            },
            gun: Gun { state: "empty", round: None, load_t: 0.0, load_need: 0.0, recoil: 0.0, fired: 0.0, rack: None },
            next: "M735",
            racks: default_load(),
            coax: Coax { ammo: 5950.0, t: 0.0, firing: false },
            mg50: Mg50 { ammo: 900.0, ready: 180.0, t: 0.0, az: 0.0, el: 0.0, firing: false, reload: 0.0 },
            crew: Crew { driver: 1.0, gunner: 1.0, commander: 1.0, loader: 1.0 },
            elec: Elec { batt: 1.0, volts: 24.0, generator: false, master: true },
            gyro: 1.0,
            fire: Fire { where_: None, t: 0.0, halon: 2.0, halon_due: None },
            bailed: false,
            events: Vec::new(),
            time: 0.0,
            cmd_az: 0.0,
            cmd_el: 0.0,
            stab_mode: "",
            drive_k: None,
            dmg_x: ArmorDamage::new("m60"),
            rnd,
        };
        t.solve(1200.0, true);
        t
    }

    fn hp(&self, id: &str) -> f64 {
        self.armor.hp(id)
    }
    fn rnd(&self) -> f64 {
        (self.rnd.borrow_mut())()
    }

    pub fn ammo_count(&self, ty: &str) -> f64 {
        let mut s = 0.0;
        for (id, _, _) in RACKS {
            s += self.rack_count(id, ty);
        }
        s
    }
    fn rack_count(&self, rack: &str, ty: &str) -> f64 {
        self.racks.iter().find(|r| r.0 == rack).and_then(|r| r.1.iter().find(|x| x.0 == ty)).map_or(0.0, |x| x.1)
    }
    pub fn ammo_total(&self) -> f64 {
        let mut s = 0.0;
        for (id, _, _) in RACKS {
            if let Some(r) = self.racks.iter().find(|r| r.0 == id) {
                let mut a = 0.0;
                for (_, n) in &r.1 {
                    a += n;
                }
                s += a;
            }
        }
        s
    }

    fn turret_dir(&self, az: f64, el: f64) -> [f64; 3] {
        let r = &self.fm.r;
        let ce = jsmath::cos(el);
        let x = -jsmath::sin(az) * ce;
        let y = jsmath::sin(el);
        let z = -jsmath::cos(az) * ce;
        [r[0] * x + r[1] * y + r[2] * z, r[3] * x + r[4] * y + r[5] * z, r[6] * x + r[7] * y + r[8] * z]
    }
    pub fn gun_dir(&self) -> [f64; 3] {
        self.turret_dir(self.az, self.el)
    }
    pub fn sight_dir(&self) -> [f64; 3] {
        self.turret_dir(self.los_az, self.los_el)
    }
    /// `T.turretPoint(p)`: a turret-frame point (relative to the ring centre) in world.
    pub fn turret_point(&self, p: &[f64; 3]) -> [f64; 3] {
        let c = jsmath::cos(self.az);
        let s = jsmath::sin(self.az);
        let r = self.tu.ring;
        self.fm.to_world(&[r[0] + c * p[0] + s * p[2], r[1] + p[1], r[2] - s * p[0] + c * p[2]])
    }
    pub fn muzzle(&self) -> [f64; 3] {
        let (tr, r, l) = (self.tu.trunnion, self.tu.ring, self.tu.muzzle_fwd);
        let ce = jsmath::cos(self.el);
        self.turret_point(&[tr[0] - r[0], tr[1] - r[1] + jsmath::sin(self.el) * l, tr[2] - r[2] - ce * l])
    }
    fn sync_muzzle_probe(&mut self) {
        let (tr, r, l) = (self.tu.trunnion, self.tu.ring, self.tu.muzzle_fwd);
        let ce = jsmath::cos(self.el);
        let c = jsmath::cos(self.az);
        let s = jsmath::sin(self.az);
        let (az, el) = (self.az, self.el);
        let Some(mz) = self.fm.contacts.iter_mut().find(|c| c.name == "muzzle") else { return };
        let px = 0.0;
        let py = tr[1] - r[1] + jsmath::sin(el) * l;
        let pz = tr[2] - r[2] - ce * l;
        mz.b = [r[0] + c * px + s * pz, r[1] + py, r[2] - s * px + c * pz];
        let dx = -jsmath::sin(az) * ce;
        let dz = -jsmath::cos(az) * ce;
        mz.n = [dx, jsmath::sin(el), dz];
    }

    fn start_load(&mut self) {
        if self.gun.state != "empty" || self.hp("breech") <= 0.0 {
            return;
        }
        let loader = if self.crew.loader > 0.0 {
            "loader"
        } else if self.crew.commander > 0.0 {
            "commander"
        } else {
            return;
        };
        let next = self.next;
        let Some(&(rack_id, _, rack_t)) = RACKS.iter().find(|(id, _, _)| self.rack_count(id, next) > 0.0) else {
            return;
        };
        if let Some(r) = self.racks.iter_mut().find(|r| r.0 == rack_id) {
            if let Some(x) = r.1.iter_mut().find(|x| x.0 == next) {
                x.1 -= 1.0;
            }
        }
        let moving = if self.fm.out.fwd.abs() > 4.0 { 1.25 } else { 1.0 };
        let wound = if loader == "commander" {
            2.4
        } else if self.crew.loader < 0.5 {
            1.7
        } else {
            1.0
        };
        self.gun.state = "loading";
        self.gun.round = Some(next);
        self.gun.load_t = 0.0;
        self.gun.load_need = rack_t * moving * wound;
        self.gun.rack = Some(rack_id);
    }

    /// `T.step(dt, env, inp)`: the events of this frame.
    pub fn step(&mut self, dt: f64, env: &mut dyn TrackEnv, inp: &Input) -> &[TEvent] {
        self.events.clear();
        self.time += dt;
        self.crew = Crew {
            driver: self.hp("driver"),
            gunner: self.hp("gunner"),
            commander: self.hp("commander"),
            loader: self.hp("loader"),
        };
        self.fm.dmg.engine = self.hp("engine");
        self.fm.dmg.trans = self.hp("transmission") * self.drive_k.unwrap_or(1.0);
        if self.hp("trackL") <= 0.0 && !self.fm.dmg.thrown[0] {
            self.fm.dmg.thrown[0] = true;
        }
        if self.hp("trackR") <= 0.0 && !self.fm.dmg.thrown[1] {
            self.fm.dmg.thrown[1] = true;
        }
        let drv = self.crew.driver > 0.0;
        let c = &mut self.fm.ctl;
        c.throttle = if drv { inp.throttle.unwrap_or(c.throttle) } else { 0.0 };
        c.brake = if drv { inp.brake.unwrap_or(0.0) } else { 0.3 };
        c.steer = if drv { inp.steer.unwrap_or(0.0) } else { 0.0 };
        c.range = if drv { inp.range.unwrap_or(c.range) } else { "N" };
        c.park = inp.park.unwrap_or(c.park);
        c.starter = inp.starter && self.elec.master && self.elec.batt > 0.05;
        c.fuel_on = inp.fuel_on.unwrap_or(c.fuel_on);
        let prev_w = self.sight_dir();
        let evs: Vec<TEvent> = self.fm.step(dt, env).to_vec();
        for e in evs {
            let dug = e.ty == "gunDug";
            self.events.push(e);
            if dug {
                if let Some(g) = self.armor.comp_mut("gun") {
                    if g.hp > 0.0 {
                        g.hp = jsmath::max(0.0, g.hp - 0.25);
                        let hp = g.hp;
                        self.events.push(TEvent::with(
                            "component",
                            vec![
                                ("id", EvVal::Str("gun".into())),
                                ("hp", EvVal::Num(hp)),
                                ("destroyed", EvVal::Bool(hp <= 0.0)),
                                ("cause", EvVal::Str("dug in".into())),
                            ],
                        ));
                    }
                }
            }
        }
        // ---- electrics
        self.elec.generator = self.fm.eng.running && self.fm.eng.w * 9.549 > 1000.0;
        let draw = (if self.power { 0.0009 } else { 0.0 }) + (if self.sight == "tts" { 0.0002 } else { 0.0 });
        self.elec.batt =
            jsmath::max(0.0, jsmath::min(1.0, self.elec.batt + (if self.elec.generator { 0.004 } else { -draw }) * dt));
        self.elec.volts = if self.elec.generator { 28.0 } else { 22.0 + 3.0 * self.elec.batt };
        if let Some(m) = inp.master {
            self.elec.master = m;
        }
        let pwr = inp.power.unwrap_or(self.power) && self.elec.batt > 0.05 && self.elec.master;
        self.power = inp.power.unwrap_or(self.power);
        self.hyd_p +=
            ((if pwr && self.hp("turretDrive") > 0.0 { 1.0 } else { 0.0 }) - self.hyd_p) * jsmath::min(1.0, dt / 1.5);
        if let Some(s) = inp.stab {
            self.stab = s;
        }
        if let Some(s) = inp.sight {
            self.sight = s;
        }
        if let Some(m) = inp.tts_mag.filter(|m| *m != 0.0 && !m.is_nan()) {
            self.tts_mag = m;
        }
        if let Some(p) = inp.tts_polarity {
            self.tts_polarity = p;
        }
        self.tts_cool = if pwr && self.hp("sightThermal") > 0.0 {
            jsmath::min(1.0, self.tts_cool + dt / 60.0)
        } else {
            jsmath::max(0.0, self.tts_cool - dt / 30.0)
        };
        if let Some(a) = inp.ammo {
            if a != self.next {
                self.next = a;
            }
        }
        // ---- turret and gun drive, stabiliser
        let gun = self.crew.gunner > 0.0 || self.crew.commander > 0.0;
        let slow = if self.crew.gunner > 0.0 { 1.0 } else { 0.6 };
        let powered = self.hyd_p > 0.5;
        let hydraulic = if powered { self.hyd_p } else { 0.0 };
        let shape = |v: f64| jsmath::sign(v) * jsmath::pow(v.abs(), 1.6);
        let tu = &self.tu;
        let t_cmd =
            if gun { -shape(or0(inp.trav)) * (if powered { tu.traverse * slow } else { tu.manual_trav }) } else { 0.0 };
        let e_cmd =
            if gun { shape(or0(inp.elev)) * (if powered { tu.elev_rate * slow } else { tu.manual_elev }) } else { 0.0 };
        let hull_yaw = self.fm.w[1];
        self.gyro = if pwr { jsmath::min(1.0, self.gyro + dt / 20.0) } else { jsmath::max(0.0, self.gyro - dt / 40.0) };
        let stab = powered && self.stab && self.gyro >= 1.0;
        self.stab_mode = if !powered {
            "MANUAL"
        } else if self.stab && self.gyro < 1.0 {
            "STAB RUN-UP"
        } else if stab {
            "STAB"
        } else {
            "POWER"
        };
        let k = if stab { tu.stab_gain } else { 0.0 };
        let lag = 1.0 - jsmath::exp(-dt / tu.servo_tau);
        let lim = |v: f64, m: f64| jsmath::max(-m, jsmath::min(m, v));
        self.cmd_az = or0(self.cmd_az)
            + (if powered { lim((t_cmd - or0(self.cmd_az)) * lag, tu.acc * dt) } else { t_cmd - or0(self.cmd_az) });
        self.cmd_el = or0(self.cmd_el)
            + (if powered { lim((e_cmd - or0(self.cmd_el)) * lag, tu.acc * dt) } else { e_cmd - or0(self.cmd_el) });
        let b0 = prev_w;
        let rn = self.fm.r;
        let bx = rn[0] * b0[0] + rn[3] * b0[1] + rn[6] * b0[2];
        let by = rn[1] * b0[0] + rn[4] * b0[1] + rn[7] * b0[2];
        let bz = rn[2] * b0[0] + rn[5] * b0[1] + rn[8] * b0[2];
        let mut d_ha = jsmath::atan2(-bx, -bz) - self.los_az;
        d_ha = jsmath::atan2(jsmath::sin(d_ha), jsmath::cos(d_ha));
        let d_he = jsmath::asin(jsmath::max(-1.0, jsmath::min(1.0, by))) - self.los_el;
        let max_a = tu.traverse * 1.5 * jsmath::max(0.2, hydraulic) * dt;
        let max_e = (if stab { 0.6 } else { tu.elev_rate }) * dt;
        let d_a = lim(self.cmd_az * dt + k * d_ha, max_a);
        let d_e = lim(self.cmd_el * dt + k * d_he, max_e);
        self.az_rate = d_a / dt;
        self.el_rate = d_e / dt;
        self.los_az += d_a;
        self.los_el += d_e;
        self.los_az = ((self.los_az + PI) % (2.0 * PI) + 2.0 * PI) % (2.0 * PI) - PI;
        if self.los_el > tu.el_max - self.fc.se {
            self.los_el = tu.el_max - self.fc.se;
            self.el_rate = jsmath::min(0.0, self.el_rate);
        }
        if self.los_el < tu.el_min {
            self.los_el = tu.el_min;
            self.el_rate = jsmath::max(0.0, self.el_rate);
        }
        self.fc.track +=
            ((if stab { self.cmd_az } else { self.az_rate + hull_yaw }) - self.fc.track) * jsmath::min(1.0, dt / 1.0);
        self.az = self.los_az + (if self.fc.solved { self.fc.lead } else { 0.0 });
        self.el = self.los_el + (if self.fc.solved || self.fc.battlesight { self.fc.se } else { 0.0 });
        self.sync_muzzle_probe();
        // ---- laser rangefinder and computer
        self.laser.t = jsmath::max(0.0, self.laser.t - dt);
        self.laser.ready = self.laser.t <= 0.0 && pwr && self.hp("laser") > 0.0;
        if inp.lase && self.laser.ready && gun {
            self.laser.t = 2.5;
            let d = self.sight_dir();
            let o = self.turret_point(&[0.55, 0.75, -0.8]);
            let r = if env.has_raycast() { env.raycast(&o, &d, 5000.0) } else { None };
            let rr = r.filter(|v| *v != 0.0 && !v.is_nan());
            self.laser.range = match rr {
                Some(v) if v >= 200.0 => Some(jsmath::round(v / 10.0) * 10.0),
                _ => None,
            };
            self.laser.returns = if rr.is_some() { 1.0 } else { 0.0 };
            if let Some(x) = self.laser.range.filter(|x| *x != 0.0) {
                self.solve(x, false);
            }
            let range = self.laser.range;
            self.events.push(TEvent::with("lase", vec![("range", range.map_or(EvVal::Null, EvVal::Num))]));
        }
        if inp.dump {
            self.fc.solved = false;
            self.fc.lead = 0.0;
            self.fc.range = 1200.0;
            self.fc.battlesight = true;
            self.solve(1200.0, true);
        }
        let cur = self.gun.round.unwrap_or(self.next);
        if self.fc.ammo != cur {
            self.fc.ammo = cur;
            let (r, b) = (self.fc.range, !self.fc.solved);
            self.solve(r, b);
        }
        // ---- loader
        if self.gun.state == "empty" && inp.autoload.unwrap_or(true) {
            self.start_load();
        }
        if self.gun.state == "loading" {
            self.gun.load_t += dt;
            if self.gun.load_t >= self.gun.load_need {
                self.gun.state = "ready";
                let r = self.gun.round.unwrap();
                self.events.push(TEvent::with("loaded", vec![("round", EvVal::Str(r.into()))]));
            }
        }
        self.gun.recoil = jsmath::max(0.0, self.gun.recoil - dt * 1.2);
        // ---- the main gun
        if inp.fire
            && self.gun.state == "ready"
            && self.hp("gun") > 0.0
            && self.hp("breech") > 0.0
            && gun
            && (pwr || inp.manual_fire)
        {
            let rid = self.gun.round.unwrap();
            self.gun.state = "empty";
            self.gun.round = None;
            self.gun.recoil = self.tu.recoil_len;
            self.gun.fired += 1.0;
            let dir = self.gun_dir();
            let p = self.muzzle();
            let r0 = round(rid);
            let vel = self.fm.vel;
            self.events.push(TEvent::with(
                "shot",
                vec![
                    ("weapon", EvVal::Str("main".into())),
                    ("round", EvVal::Str(rid.into())),
                    ("p", EvVal::Vec3(p)),
                    ("dir", EvVal::Vec3(dir)),
                    ("v0", EvVal::Num(r0.mv)),
                    ("vel", EvVal::Vec3(vel)),
                ],
            ));
            let at = self.turret_point(&[0.0, 0.38, -1.05]);
            self.fm.impulse(&at, &[-dir[0] * 14000.0, -dir[1] * 14000.0, -dir[2] * 14000.0]);
        }
        // ---- coax
        self.coax.firing = inp.coax && self.coax.ammo > 0.0 && gun && pwr;
        self.coax.t = if self.coax.firing { self.coax.t - dt } else { jsmath::max(0.0, self.coax.t - dt) };
        while self.coax.firing && self.coax.t <= 0.0 && self.coax.ammo > 0.0 {
            self.coax.t += 60.0 / 750.0;
            self.coax.ammo -= 1.0;
            let dir = self.gun_dir();
            let p = self.turret_point(&[0.42, 0.38, -1.25]);
            let tracer = self.coax.ammo % 5.0 == 0.0;
            self.events.push(TEvent::with(
                "shot",
                vec![
                    ("weapon", EvVal::Str("coax".into())),
                    ("round", EvVal::Str("M80".into())),
                    ("p", EvVal::Vec3(p)),
                    ("dir", EvVal::Vec3(dir)),
                    ("v0", EvVal::Num(round("M80").mv)),
                    ("tracer", EvVal::Bool(tracer)),
                ],
            ));
        }
        // ---- the commander's .50
        let cmd = self.crew.commander > 0.0;
        if cmd {
            self.mg50.az += -or0(inp.cup_trav) * 0.6 * dt;
            self.mg50.el = jsmath::max(-0.26, jsmath::min(1.05, self.mg50.el + or0(inp.cup_elev) * 0.4 * dt));
        }
        self.mg50.firing = inp.fire50 && cmd && self.mg50.ready > 0.0 && self.hp("cupola") > 0.0;
        self.mg50.t = if self.mg50.firing { self.mg50.t - dt } else { jsmath::max(0.0, self.mg50.t - dt) };
        while self.mg50.firing && self.mg50.t <= 0.0 && self.mg50.ready > 0.0 {
            self.mg50.t += 60.0 / 450.0;
            self.mg50.ready -= 1.0;
            self.mg50.ammo -= 1.0;
            let dir = self.turret_dir(self.az + self.mg50.az, self.mg50.el);
            let p = self.turret_point(&[0.6 + jsmath::sin(-self.mg50.az) * 0.1, 1.35, 0.1]);
            let tracer = self.mg50.ammo % 5.0 == 0.0;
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
        if self.mg50.ready <= 0.0 && self.mg50.ammo > 0.0 && self.mg50.reload == 0.0 {
            self.mg50.reload = 8.0;
        }
        if self.mg50.reload != 0.0 && !self.mg50.reload.is_nan() {
            self.mg50.reload -= dt;
            if self.mg50.reload <= 0.0 {
                self.mg50.reload = 0.0;
                self.mg50.ready = jsmath::min(180.0, self.mg50.ammo);
            }
        }
        // ---- fire
        if self.fire.where_.is_some() {
            self.fire.t += dt;
            if self.fire.halon_due.is_some_and(|d| self.fire.t > d) && self.fire.halon > 0.0 {
                self.fire.halon -= 1.0;
                let w = self.fire.where_.clone().unwrap();
                self.events.push(TEvent::with("halon", vec![("where", EvVal::Str(w))]));
                if self.rnd() < 0.8 {
                    self.fire.where_ = None;
                }
                self.fire.halon_due = None;
                self.fire.t = 0.0;
            }
            if self.fire.where_.is_some() && self.fire.t > 25.0 && !self.bailed {
                self.bailed = true;
                self.events.push(TEvent::new("bailout"));
            }
            if self.fire.where_.as_deref() == Some("engine") {
                if let Some(ce) = self.armor.comp_mut("engine") {
                    ce.hp = jsmath::max(0.0, ce.hp - dt * 0.01);
                }
            }
        }
        if inp.extinguish && self.fire.where_.is_some() && self.fire.halon > 0.0 {
            self.fire.halon -= 1.0;
            let w = self.fire.where_.clone().unwrap();
            self.events.push(TEvent::with("halon", vec![("where", EvVal::Str(w))]));
            if self.rnd() < 0.85 {
                self.fire.where_ = None;
            }
            self.fire.t = 0.0;
        }
        let parts = VehParts {
            drive_k: &mut self.drive_k,
            gyro: Some(&mut self.gyro),
            fire_where: &mut self.fire.where_,
            fire_halon: Some(&mut self.fire.halon),
            bailed: Some(&mut self.bailed),
        };
        let ex = self.dmg_x.update(dt, &mut self.fm, &mut self.armor, parts);
        self.events.extend(ex);
        &self.events
    }

    /// The computer: superelevation for the range and round, lead = tracking rate x time of flight (`solve`).
    fn solve(&mut self, range: f64, battle: bool) {
        let id = self.gun.round.unwrap_or(self.next);
        let tab = fire_table(id).at(range);
        let fc_ok = self.hp("computer") > 0.0;
        self.fc.range = range;
        self.fc.ammo = id;
        self.fc.se = tab.el;
        self.fc.tof = tab.tof;
        self.fc.lead =
            if fc_ok && !battle { jsmath::max(-0.025, jsmath::min(0.025, self.fc.track * tab.tof)) } else { 0.0 };
        self.fc.solved = fc_ok && !battle;
        self.fc.battlesight = battle || !fc_ok;
    }

    /// `T.hit(h)`: a hit from outside (hull-frame ray): damage and systems.
    pub fn hit(&mut self, h: &Hit) -> (HitResult, Kill) {
        let mut r = resolve_hit(&mut self.armor, h, self.az);
        let mut i = 0;
        while i < r.events.len() {
            let e = r.events[i].clone();
            let s = |k: &str| {
                e.x.iter()
                    .find(|(kk, _)| *kk == k)
                    .and_then(|(_, v)| if let EvVal::Str(s) = v { Some(s.clone()) } else { None })
            };
            let n = |k: &str| {
                e.x.iter()
                    .find(|(kk, _)| *kk == k)
                    .and_then(|(_, v)| if let EvVal::Num(x) = v { Some(*x) } else { None })
            };
            if e.ty == "fire" && self.fire.where_.is_none() {
                let w = s("where").unwrap();
                self.fire.halon_due = if w == "engine" { None } else { Some(0.3) };
                self.fire.where_ = Some(w);
                self.fire.t = 0.0;
            }
            if e.ty == "cookoff" {
                self.fire.where_ = Some("ammo".into());
                self.fire.t = 0.0;
                self.fire.halon_due = None;
                if !self.bailed {
                    self.bailed = true;
                    r.events.push(TEvent::with("bailout", vec![("why", EvVal::Str("cookoff".into()))]));
                }
            }
            if e.ty == "component" && s("id").as_deref() == Some("trackL") {
                self.fm.dmg.thrown[0] = n("hp").unwrap() <= 0.0 || self.fm.dmg.thrown[0];
            }
            if e.ty == "component" && s("id").as_deref() == Some("trackR") {
                self.fm.dmg.thrown[1] = n("hp").unwrap() <= 0.0 || self.fm.dmg.thrown[1];
            }
            i += 1;
        }
        let k = kill_state(&self.armor);
        (r, k)
    }

    /// `T.reset(x, z, yaw, env, o)`; `cold`: MASTER off, engine stopped, turret power off, gyros stopped.
    pub fn reset(&mut self, x: f64, z: f64, yaw: f64, env: Option<&mut dyn TrackEnv>, o: &ResetOpts, cold: bool) {
        self.fm.reset(x, z, yaw, env, o);
        self.az = 0.0;
        self.los_az = 0.0;
        self.el = 0.0;
        self.los_el = 0.0;
        self.az_rate = 0.0;
        self.el_rate = 0.0;
        self.cmd_az = 0.0;
        self.cmd_el = 0.0;
        self.fc.track = 0.0;
        self.laser.range = None;
        self.laser.t = 0.0;
        self.mg50.az = 0.0;
        self.mg50.el = 0.0;
        self.gun.recoil = 0.0;
        self.solve(1200.0, true);
        self.elec.master = !cold;
        self.power = !cold;
        self.hyd_p = if cold { 0.0 } else { 1.0 };
        self.gyro = if cold { 0.0 } else { 1.0 };
        self.tts_cool = if cold { 0.0 } else { 1.0 };
        if cold {
            self.fm.eng.running = false;
            self.fm.eng.w = 0.0;
        }
    }
}

#[inline]
fn or0(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 { 0.0 } else { x }
}
