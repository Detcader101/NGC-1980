//! The HORNET as the player's aircraft: port of `game/js/jetplay.js` `createJetPlay`, everything in it that is not
//! drawing, sound or a camera. Per frame ([`JetPlay::update`]): the keyboard's virtual stick and throttle merged with
//! the HOTAS ([`crate::heli::HotasState`], hotas.js `CTL.state`), the HOTAS buttons, the catapult's clear-deck answer,
//! the held eject, the start panel (BATT, APU, ENG CRANK, the one-key start), the damage model's leaks, the flight
//! model's step and its events, the gun, the radar and the AIM-9 lock, the pilot's g tolerance, the warnings and
//! cautions, the deck crew's service, the countermeasures dispenser, the effects' dice and particles, the ejected pilot
//! under his canopy. Commands ([`JetPlay::key`], [`JetPlay::cmd`], [`JetPlay::click`]), the life cycle
//! ([`JetPlay::launch`], [`JetPlay::respot`], [`JetPlay::stow`], [`JetPlay::hurt`]).
//!
//! The host ([`PlayWorld`]) is main.js's `ctx` and `war`: the ground, the carrier, the war's units and weapons, the
//! effects, the messages, `Math.random`. The layer's state is [`JetPlay`] (the JS's `P` object and the closure's
//! `wasGround`), the flight model [`JetPlay::j`] (`P.J`), the damage model [`JetPlay::d`] (`P.D`), the dispenser
//! [`JetPlay::cm`] (`P.cm`).
//!
//! What the cockpit is fed each frame: [`JetPlay::hud_state`] (`hudState`, with [`JetPlay::gun_pipper`],
//! [`JetPlay::ccip`], [`JetPlay::carrier_info`]); `P.wingman` is [`JetPlay::wingman`].
//!
//! Not ported (renderer, sound, cameras, the cockpit): the model and cockpit meshes and their `animate` / `update`,
//! `render`, `cockpitCam`, `chaseCam`, `snapChase`, `hudLine`, `weapLine`, `hint`, `gfx`, the blob shadow, the parachute
//! mesh, every `sfx` call, `cockpit.press`.

// `!(e.start > 0)` is the JS's test (false for NaN as well as for 0), kept as written.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::airframe::{Airframe, Ctl, Dead, Event, Stores};
use crate::cmdisp::{CmKind, CmPose, Dispenser, DispenserSpec};
use crate::heli::HotasState;
use crate::jet;
use crate::jetdamage::{JPARTS, JetDamage, jpart};
use crate::playkit::{CarrierInfo, HudSeeker, JetKeys, PlayWorld, Wpt, deg, pad0, rnd2, with_env};
use crate::{max, min};
use ngc_core::jsmath as m;
use ngc_core::jsutil::{to_fixed, to_fixed_num};
use ngc_core::three::Vector3;

/// jetplay.js `clamp`: `Math.min(b, Math.max(a, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}

pub const BINGO_LB: f64 = 1500.0;
/// `KG_PER_UNIT`: a full HORNET tank = 100 units of the fleet's stores.
pub const KG_PER_UNIT: f64 = jet::FUEL_MAX / 100.0;
/// The start panel's APU spool time (s).
pub const APU_SPOOL: f64 = 12.0;
/// jetmodel.js `JET.STATIONS` (the model's weapon stations, jet frame): AIM-9 rails, Mk-82 racks, the M61's muzzle.
pub const STATION_AAM: [[f64; 3]; 2] = [[-5.86, -0.1, 0.9], [5.86, -0.1, 0.9]];
pub const STATION_BOMB: [[f64; 3]; 4] =
    [[-3.9, -0.47, 0.75], [-2.6, -0.45, 0.55], [2.6, -0.45, 0.55], [3.9, -0.47, 0.75]];
pub const STATION_GUN: [f64; 3] = [0.0, 0.3, -8.95];

/// The HORNET's ALE-39 (`createDispenser({ name: 'ALE-39', flares: 30, chaff: 30, ... })`).
pub fn ale39() -> DispenserSpec {
    DispenserSpec {
        name: "ALE-39",
        flares: 30.0,
        chaff: 30.0,
        program: [2.0, 2.0],
        gap: 0.12,
        ports: vec![[-0.45, -0.85, 3.6], [0.45, -0.85, 3.6]],
        eject: [[0.0, -1.0, 0.15], [0.0, -1.0, 0.1]],
        mirror: false,
    }
}

/// `P.mode`: navigation, air to air (AIM-9), air to ground (Mk-82 CCIP).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JMode {
    Nav,
    Aa,
    Ag,
}
impl JMode {
    pub fn as_str(self) -> &'static str {
        match self {
            JMode::Nav => "NAV",
            JMode::Aa => "AA",
            JMode::Ag => "AG",
        }
    }
    pub fn parse(s: &str) -> JMode {
        match s {
            "NAV" => JMode::Nav,
            "AA" => JMode::Aa,
            "AG" => JMode::Ag,
            _ => panic!("jet mode {s}"),
        }
    }
}
/// `P.apu`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apu {
    Off,
    Start,
    Ready,
}
impl Apu {
    pub fn as_str(self) -> &'static str {
        match self {
            Apu::Off => "OFF",
            Apu::Start => "START",
            Apu::Ready => "READY",
        }
    }
    pub fn parse(s: &str) -> Apu {
        match s {
            "OFF" => Apu::Off,
            "START" => Apu::Start,
            "READY" => Apu::Ready,
            _ => panic!("apu {s}"),
        }
    }
}
/// `P.autoStart`: the one-key start's step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoStart {
    Batt,
    Apu,
    R,
    L,
}
impl AutoStart {
    pub fn as_str(self) -> &'static str {
        match self {
            AutoStart::Batt => "batt",
            AutoStart::Apu => "apu",
            AutoStart::R => "R",
            AutoStart::L => "L",
        }
    }
    pub fn parse(s: &str) -> AutoStart {
        match s {
            "batt" => AutoStart::Batt,
            "apu" => AutoStart::Apu,
            "R" => AutoStart::R,
            "L" => AutoStart::L,
            _ => panic!("autoStart {s}"),
        }
    }
}
/// Where the throttle comes from (`P.thrSrc`): the keys or the HOTAS lever, whichever moved last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThrSrc {
    Kb,
    Hotas,
}
/// `P.view`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Cockpit,
    Chase,
}

/// The keyboard's virtual stick (`P.kb`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KbStick {
    pub pitch: f64,
    pub roll: f64,
    pub yaw: f64,
}
/// A radar contact (`P.contacts[i]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub u: u64,
    pub range: f64,
    pub az: f64,
    pub ship: bool,
    pub alt: String,
    pub locked: bool,
}
/// The designated target (`P.tgt`; its `pos` is the unit's position).
#[derive(Clone, Debug, PartialEq)]
pub struct JTgt {
    pub u: u64,
    pub range: f64,
    pub lock: bool,
    pub off: f64,
    pub name: &'static str,
    pub shoot: bool,
}
/// The ejected pilot (`P.ejected`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ejected {
    pub pos: Vector3,
    pub vel: Vector3,
    pub t: f64,
    pub landed: f64,
    pub done: bool,
}
/// `P.lastDrop`: the bomb and where CCIP said it would land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LastDrop {
    pub pred: Option<Vector3>,
    pub bomb: u64,
}
/// `P.lastLoss` (for tests and post-mortems): numbers rounded to 0.1 as the JS rounds them.
#[derive(Clone, Debug, PartialEq)]
pub struct LastLoss {
    pub why: String,
    pub dead: Option<Dead>,
    pub pos: [f64; 3],
    pub ground: f64,
    pub vel: [f64; 3],
    /// `J.attitude()`: pitch, roll, yaw
    pub att: (f64, f64, f64),
    pub t: f64,
}

/// `DDI_SKIP`: caution keys that are lights of their own, not left-DDI messages.
pub const DDI_SKIP: [&str; 4] = ["L FIRE", "R FIRE", "SPD BRK", "LAUNCH BAR"];
/// `st.ufcOpt`: the UFC's five option windows.
pub const UFC_OPT: [&str; 5] = [":T/R", " RCV", " A/A", " X", " Y"];

/// `st.tgt`: the designated target with its unit's live position (`P.tgt.pos` is the unit's `p`).
#[derive(Clone, Debug, PartialEq)]
pub struct HudTgt {
    pub u: u64,
    pub name: &'static str,
    pub pos: Vector3,
    pub range: f64,
    pub lock: bool,
    pub shoot: bool,
    pub off: f64,
}

/// `jetplay.js` `hudState(hover)`: what the HORNET's cockpit is fed (`ngc_models_air::jetupdate::JetPanel`).
#[derive(Clone, Debug, PartialEq)]
pub struct JetHud {
    /// a generator on line (`P.gens`, both when not yet computed)
    pub power: bool,
    pub batt_power: bool,
    pub batt: bool,
    pub apu: &'static str,
    pub crank: i32,
    pub caut_lights: Vec<&'static str>,
    /// `P.cautions` without `DDI_SKIP`, in the DDI's wording (`DDI_NAME`)
    pub ddi_cautions: Vec<&'static str>,
    pub ufc_opt: [&'static str; 5],
    /// the avionics failing (`dmg.avionics < 0.4`)
    pub flicker: bool,
    pub mode: JMode,
    pub arm: bool,
    pub agl: f64,
    pub bingo: f64,
    /// `None` also when the host no longer answers for the target's unit ([`PlayWorld::unit`])
    pub tgt: Option<HudTgt>,
    /// A/A: the AIM-9 seeker's look direction (the target when locked, else the nose)
    pub seeker: Option<HudSeeker>,
    /// the gun pipper (not in A/G; with the trigger held, a target inside 1200 m, or in A/A)
    pub pipper: Option<Vector3>,
    /// A/G: CCIP
    pub ccip: Option<Vector3>,
    pub carrier: Option<CarrierInfo>,
    /// `st.radar`: 2000 m and the contacts
    pub radar_range: f64,
    pub contacts: Vec<Contact>,
    pub wpt: Option<Wpt>,
    pub cautions: Vec<&'static str>,
    pub master_caution: bool,
    /// `D.fire`
    pub fire: [bool; 2],
    pub lights: bool,
    pub pbrake: bool,
    pub warn: Option<&'static str>,
    pub hover: Option<String>,
    /// `P.cm`: flares, chaff, the dispense queue's length
    pub cm: (f64, f64, usize),
    /// the UFC's scratchpad: the catapult or the wire
    pub ufc: Option<String>,
    /// `st.dmg` (`D.mods()`)
    pub dmg: crate::jetdamage::JetMods,
}

/// What the layer reads from the host each frame besides the world: the keys, `CTL.state`, `inp.fire`, the clock
/// (`performance.now()`, ms) and the test hook `P.autopilot` (the stick it returned, written into `P.ctl`).
#[derive(Clone, Debug, Default)]
pub struct JetInput {
    pub keys: JetKeys,
    pub hotas: HotasState,
    pub fire: bool,
    pub now: f64,
    pub autopilot: Option<Ctl>,
}

/// `createJetPlay(ctx)`: the layer's state (`P`) with the flight model, the damage model and the dispenser.
#[derive(Clone, Debug)]
pub struct JetPlay {
    pub j: Airframe,
    pub d: JetDamage,
    pub cm: Dispenser,
    pub active: bool,
    pub alive: bool,
    pub ejected: Option<Ejected>,
    pub mode: JMode,
    pub arm: bool,
    pub lights: bool,
    pub pbrake: bool,
    pub view: View,
    pub thr: f64,
    pub thr_src: ThrSrc,
    /// `P.lastHw` (undefined until the lever is first seen)
    pub last_hw: Option<f64>,
    pub kb: KbStick,
    pub ctl: Ctl,
    pub tgt: Option<JTgt>,
    pub lock_t: f64,
    pub contacts: Vec<Contact>,
    pub gun_cd: f64,
    pub firing: bool,
    pub aam_side: usize,
    pub cautions: Vec<&'static str>,
    /// `P.mcSeen` (a Set: insertion order kept)
    pub mc_seen: Vec<&'static str>,
    pub master_caution: bool,
    pub blood: f64,
    pub red: f64,
    pub gloc: f64,
    pub shake: f64,
    pub kick: f64,
    /// `performance.now()` when the eject hold began (0 = not held)
    pub eject_hold: f64,
    pub dead_t: f64,
    pub batt: bool,
    pub apu: Apu,
    pub apu_t: f64,
    pub apu_off_t: f64,
    /// `P.crank`: the engine cranking (-1 none)
    pub crank: i32,
    pub auto_start: Option<AutoStart>,
    pub caut_lights: Vec<&'static str>,
    // undefined in the JS until first written
    pub gens: Option<[bool; 2]>,
    pub sb_toggle: Option<bool>,
    pub eject_arm: Option<f64>,
    pub warn: Option<&'static str>,
    pub gcas_t: Option<f64>,
    pub gcas: Option<u8>,
    pub agl: Option<f64>,
    pub bolter_t: Option<f64>,
    pub rearm_t: Option<f64>,
    pub serviced: Option<bool>,
    pub boomed: Option<bool>,
    pub last_drop: Option<LastDrop>,
    pub last_loss: Option<LastLoss>,
    /// `P.voices`: every voice alert called (a Set, for tests)
    pub voices: Vec<&'static str>,
    /// the closure's `wasGround` (effects: the touchdown dust)
    pub was_ground: bool,
    /// `env.mods`: the damage model's mods, kept between frames on the env object as the JS keeps them
    /// (scale1, a native option) The rounds' profile (`crate::rounds`): `Source` (the JS, the default) fires the
    /// M61A1 at 520 m/s and computes the pipper (and the CCIP) on the JS's gravity 9; `Real` fires the M56 at
    /// 1,030 m/s and computes them on the rounds' own drag and standard gravity, from the aircraft's actual velocity
    /// (so at either the game's or the real air's true speeds). The war it fires into must be on the same scale.
    pub scale: crate::rounds::Scale,
    env_mods: Option<crate::airframe::Mods>,
}

impl Default for JetPlay {
    fn default() -> Self {
        Self::new(9.0)
    }
}

fn stores(j: &Airframe) -> (&Vec<bool>, &Vec<bool>) {
    match &j.stores {
        Stores::Hornet { aam, bomb } => (aam, bomb),
        _ => panic!("not a HORNET's stores"),
    }
}
fn stores_mut(j: &mut Airframe) -> (&mut Vec<bool>, &mut Vec<bool>) {
    match &mut j.stores {
        Stores::Hornet { aam, bomb } => (aam, bomb),
        _ => panic!("not a HORNET's stores"),
    }
}
/// `station(a, out)`: a point of the jet frame in the world.
fn station(j: &Airframe, a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2]).apply_quaternion(j.q).add(j.pos)
}
fn set_add(set: &mut Vec<&'static str>, v: &'static str) {
    if !set.contains(&v) {
        set.push(v);
    }
}

impl JetPlay {
    /// `createJetPlay(ctx)` with `ctx.GRAV`.
    pub fn new(grav: f64) -> JetPlay {
        JetPlay {
            j: jet::create_jet_sim(grav),
            d: JetDamage::new(),
            cm: Dispenser::new(ale39()),
            active: false,
            alive: false,
            ejected: None,
            mode: JMode::Nav,
            arm: true,
            lights: true,
            pbrake: false,
            view: View::Cockpit,
            thr: 0.0,
            thr_src: ThrSrc::Kb,
            last_hw: None,
            kb: KbStick::default(),
            ctl: Ctl { pitch: 0.0, roll: 0.0, yaw: 0.0, throttle: vec![0.0, 0.0], brake_l: 0.0, brake_r: 0.0 },
            tgt: None,
            lock_t: 0.0,
            contacts: Vec::new(),
            gun_cd: 0.0,
            firing: false,
            aam_side: 0,
            cautions: Vec::new(),
            mc_seen: Vec::new(),
            master_caution: false,
            blood: 0.0,
            red: 0.0,
            gloc: 0.0,
            shake: 0.0,
            kick: 0.0,
            eject_hold: 0.0,
            dead_t: 0.0,
            batt: true,
            apu: Apu::Off,
            apu_t: 0.0,
            apu_off_t: 0.0,
            crank: -1,
            auto_start: None,
            caut_lights: Vec::new(),
            gens: None,
            sb_toggle: None,
            eject_arm: None,
            warn: None,
            gcas_t: None,
            gcas: None,
            agl: None,
            bolter_t: None,
            rearm_t: None,
            serviced: None,
            boomed: None,
            last_drop: None,
            last_loss: None,
            voices: Vec::new(),
            was_ground: true,
            env_mods: None,
            scale: crate::rounds::Scale::Source,
        }
    }

    // ------------------------------------------------------------------------------------------ life cycle
    /// The fields `launch()` resets when a pilot climbs in (`Object.assign(P, {...})`).
    fn crew_in(&mut self) {
        self.active = true;
        self.alive = true;
        self.ejected = None;
        self.mode = JMode::Nav;
        self.arm = true;
        self.tgt = None;
        self.lock_t = 0.0;
        self.thr = 0.0;
        self.thr_src = ThrSrc::Kb;
        self.blood = 0.0;
        self.red = 0.0;
        self.gloc = 0.0;
        self.dead_t = 0.0;
        self.eject_hold = 0.0;
        self.batt = true;
        self.apu = Apu::Off;
        self.crank = -1;
        self.auto_start = None;
    }
    /// `deckSpot` or, without deck operations, the cat directly ('cat' / '').
    fn spot(&mut self, w: &mut dyn PlayWorld) -> String {
        if let Some(how) = w.deck_spot(&mut self.j, "HORNET") {
            return how;
        }
        let mods = self.env_mods.clone();
        let ok = with_env(&*w, mods, |env| self.j.attach_cat(env));
        if ok { "cat".into() } else { String::new() }
    }
    /// `P.launch()`: a fresh jet spotted on the catapult, engines turning, tanks from the fleet's stores.
    pub fn launch(&mut self, w: &mut dyn PlayWorld) -> bool {
        self.d.reset();
        self.cm.reset();
        {
            let (aam, bomb) = stores_mut(&mut self.j);
            *aam = vec![true, true];
            *bomb = vec![true, true, true, true];
        }
        self.j.gun = jet::GUN_MAX;
        self.j.dead = None;
        self.j.fuel = min(jet::FUEL_MAX, max(jet::FUEL_MAX * 0.35, w.take_fuel(100.0) * KG_PER_UNIT));
        for e in &mut self.j.eng {
            e.run = true;
            e.n = 0.68;
            e.egt = 430.0;
        }
        let how = self.spot(w);
        if how.is_empty() {
            return false;
        }
        for e in &mut self.j.eng {
            e.run = true;
            e.n = 0.68;
            e.egt = 430.0;
        }
        self.crew_in();
        self.j.nz_max = 1.0;
        self.j.nz_min = 1.0;
        self.mc_seen.clear();
        self.serviced = Some(true);
        if how == "cat" {
            w.say("HORNET ON CAT 1  -  THROTTLE TO MIL (OR AB) TO LAUNCH", 3.0);
        } else {
            let s = w.deck_status(&self.j);
            w.say(&format!("HORNET SPOTTED  -  {s}  ·  5 AGAIN: PRIORITY"), 3.0);
        }
        true
    }
    /// A host convenience, not in jetplay.js: the jet placed on the ground or in the air with a pilot in it, the
    /// fields `launch()` sets (what the golden exporter's flights do; `running` false = a cold jet).
    #[allow(clippy::too_many_arguments)]
    pub fn place(&mut self, x: f64, gy: f64, z: f64, yaw: f64, running: bool, airborne: bool, speed: f64, alt: f64) {
        self.j.reset(x, gy, z, yaw, running, airborne, speed, alt);
        self.d.reset();
        self.cm.reset();
        {
            let (aam, bomb) = stores_mut(&mut self.j);
            *aam = vec![true, true];
            *bomb = vec![true, true, true, true];
        }
        self.j.gun = jet::GUN_MAX;
        self.j.dead = None;
        self.j.fuel = jet::FUEL_MAX;
        self.crew_in();
        self.j.nz_max = 1.0;
        self.j.nz_min = 1.0;
        self.mc_seen.clear();
        self.serviced = Some(true);
    }
    /// `P.stow()`.
    pub fn stow(&mut self) {
        self.active = false;
        self.alive = false;
        self.j.cat = None;
    }
    /// `P.respot()`: back to the catapult (or the deck queue).
    pub fn respot(&mut self, w: &mut dyn PlayWorld) {
        let how = self.spot(w);
        if how.is_empty() {
            return;
        }
        if how != "cat" {
            if self.j.eng.iter().any(|e| !e.run) {
                self.auto_start = Some(AutoStart::Batt);
            }
            let s = w.deck_status(&self.j);
            if how == "bump" {
                w.say(&format!("PRIORITY  -  NEXT FOR CAT 1  ·  {s}"), 2.5);
            } else {
                w.say(&format!("SPOTTED  -  {s}"), 2.5);
            }
            return;
        }
        if self.j.eng.iter().any(|e| !e.run) {
            self.auto_start = Some(AutoStart::Batt);
        }
        w.say("SPOTTED ON CAT 1  -  MIL POWER TO LAUNCH", 2.5);
    }
    /// `P.stoppedOnDeck()`.
    pub fn stopped_on_deck(&self, w: &dyn PlayWorld) -> bool {
        self.alive
            && self.ejected.is_none()
            && self.j.on_ground
            && self.j.wire.is_none()
            && self.j.cat.is_none()
            && self.rel_speed(w) < 0.6
            && w.on_carrier(self.j.pos.x, self.j.pos.z)
    }
    fn rel_speed(&self, w: &dyn PlayWorld) -> f64 {
        let sv = w.surf_vel(self.j.pos.x, self.j.pos.z);
        m::hypot2(self.j.vel.x - sv.map_or(0.0, |s| s.vx), self.j.vel.z - sv.map_or(0.0, |s| s.vz))
    }
    fn lose(&mut self, w: &mut dyn PlayWorld, why: &str, now: f64) {
        if !self.alive {
            return;
        }
        self.alive = false;
        self.dead_t = 3.0;
        let j = &self.j;
        let r1 = |v: f64| to_fixed_num(v, 1);
        self.last_loss = Some(LastLoss {
            why: why.into(),
            dead: j.dead,
            pos: [r1(j.pos.x), r1(j.pos.y), r1(j.pos.z)],
            ground: r1(w.ground_y(j.pos.x, j.pos.z)),
            vel: [r1(j.vel.x), r1(j.vel.y), r1(j.vel.z)],
            att: j.attitude(),
            t: now,
        });
        let gy = w.ground_y(j.pos.x, j.pos.z);
        let fire = if w.water_at(j.pos.x, j.pos.z) { 0.0 } else { 80.0 };
        w.fx("explode", &[j.pos.x, max(j.pos.y, gy), j.pos.z, 3.0, fire, 22.0, f64::from(0x8f979e), 3.0]);
        if self.ejected.is_none() {
            w.say(why, 2.5);
            w.on_lost(why, false);
        }
    }
    /// `P.hurt(amount, why)`: a hit from the war.
    pub fn hurt(&mut self, w: &mut dyn PlayWorld, amount: f64, why: &str, now: f64) {
        if !self.alive || self.ejected.is_some() {
            return;
        }
        let part = self.d.hit(amount * 0.8, None, &mut || w.rnd());
        let name = JPARTS[part].1;
        let msg = if self.d.fire[0] && part == jpart("engL") {
            "LEFT ENGINE FIRE  -  PUSH THE L FIRE LIGHT".to_string()
        } else if self.d.fire[1] && part == jpart("engR") {
            "RIGHT ENGINE FIRE  -  PUSH THE R FIRE LIGHT".to_string()
        } else {
            format!("{why}  -  {name} HIT")
        };
        w.say(&msg, 2.0);
        if self.d.hp[jpart("airframe")] <= 0.0 {
            self.lose(w, "BROKE UP IN THE AIR", now);
        }
    }
    fn eject(&mut self, w: &mut dyn PlayWorld) {
        if self.ejected.is_some() || !self.alive {
            return;
        }
        let up = self.j.up();
        let e = Ejected {
            pos: self.j.world_point([0.0, 1.3, -4.3]),
            vel: self.j.vel.add_scaled_vector(up, 26.0),
            t: 0.0,
            landed: -1.0,
            done: false,
        };
        self.ejected = Some(e);
        self.j.canopy = 1.0;
        w.say("EJECT  EJECT  EJECT", 2.5);
        w.fx("flash", &[e.pos.x, e.pos.y, e.pos.z, 0.6]);
        self.view = View::Chase;
        w.on_eject();
    }

    // ------------------------------------------------------------------------------------------ input
    fn voice(&mut self, w: &mut dyn PlayWorld, msg: &'static str, every: f64) {
        set_add(&mut self.voices, msg);
        w.voice(msg, every);
    }
    fn read_controls(&mut self, dt: f64, inp: &JetInput) {
        let st = &inp.hotas;
        let k = &inp.keys;
        let kbx = (if k.right { 1.0 } else { 0.0 }) - (if k.left { 1.0 } else { 0.0 });
        let kby = (if k.back { 1.0 } else { 0.0 }) - (if k.fwd { 1.0 } else { 0.0 });
        let kbz = (if k.rud_r { 1.0 } else { 0.0 }) - (if k.rud_l { 1.0 } else { 0.0 });
        // keys move a virtual stick at a finite rate, so a tap is a small input and holding is full deflection
        let ramp = |cur: f64, tgt: f64, r: f64| cur + clamp(tgt - cur, -r * dt, r * dt);
        self.kb.roll = ramp(self.kb.roll, kbx, if kbx != 0.0 { 3.0 } else { 6.0 });
        self.kb.pitch = ramp(self.kb.pitch, kby, if kby != 0.0 { 2.2 } else { 6.0 });
        self.kb.yaw = ramp(self.kb.yaw, kbz, 4.0);
        let c = &mut self.ctl;
        c.roll = match st.stick {
            Some((Some(x), _)) if x.abs() > 0.001 => x,
            _ => self.kb.roll,
        };
        c.pitch = match st.stick {
            Some((_, Some(y))) if y.abs() > 0.001 => y,
            _ => self.kb.pitch,
        };
        c.yaw = if crate::or0(st.rudder).abs() > 0.001 { st.rudder.unwrap() } else { self.kb.yaw };
        // throttle: whichever moved last, the HOTAS lever or the keys (Shift / Space up, Ctrl / Z down)
        let (up, dn) = (k.thr_up, k.thr_dn);
        if up || dn {
            self.thr_src = ThrSrc::Kb;
            self.thr =
                clamp(self.thr + ((if up { 1.0 } else { 0.0 }) - (if dn { 1.0 } else { 0.0 })) * 0.6 * dt, 0.0, 1.0);
        }
        if let Some(th) = st.throttle {
            if self.last_hw.is_none() {
                self.last_hw = Some(th);
            }
            if (th - self.last_hw.unwrap()).abs() > 0.02 {
                self.thr_src = ThrSrc::Hotas;
                self.last_hw = Some(th);
            }
            if self.thr_src == ThrSrc::Hotas {
                self.thr = th;
                self.last_hw = Some(th);
            }
        }
        let c = &mut self.ctl;
        for kk in 0..2 {
            c.throttle[kk] = if self.j.eng[kk].run { self.thr } else { 0.0 };
        }
        let a = st.actions.unwrap_or_default();
        let wb = if k.wheelbrake || a.wheelbrake || self.pbrake { 1.0 } else { 0.0 };
        c.brake_l = max(crate::or0(st.brake_l), wb);
        c.brake_r = max(crate::or0(st.brake_r), wb);
        if self.gloc > 0.0 {
            // blacked out: hands fall off the controls
            c.pitch = 0.0;
            c.roll = 0.0;
            c.yaw = 0.0;
        }
    }
    /// HOTAS buttons that are edges (keys come through [`JetPlay::key`]).
    fn buttons(&mut self, w: &mut dyn PlayWorld, inp: &JetInput) {
        let pr = inp.hotas.pressed.unwrap_or_default();
        if pr.gear {
            self.cmd(w, "gear");
        }
        if pr.flaps {
            self.cmd(w, "flaps");
        }
        if pr.hook {
            self.cmd(w, "hook");
        }
        if pr.missile {
            self.cmd(w, "missile");
        }
        if pr.bomb {
            self.cmd(w, "bomb");
        }
        if pr.pickle {
            self.cmd(w, "pickle");
        }
        if pr.flare {
            self.cmd(w, "flare");
        }
        if pr.chaff {
            self.cmd(w, "chaff");
        }
        if pr.view {
            w.toggle_view();
        }
        let ab = inp.hotas.actions.unwrap_or_default().airbrake;
        self.j.brake_cmd = if self.sb_toggle == Some(true) || ab { 1.0 } else { 0.0 };
    }
    /// `P.key(code)`: a key command while flying the jet; true if the key was used.
    pub fn key(&mut self, w: &mut dyn PlayWorld, code: &str) -> bool {
        let id = match code {
            "KeyG" => "gear",
            "KeyH" => "hook",
            "KeyL" => "flaps",
            "KeyO" => "airbrake",
            "KeyU" => "canopy",
            "KeyN" => "lights",
            "KeyI" => "engines",
            "KeyR" => "missile",
            "KeyB" => "bomb",
            "Comma" => "arm",
            "Enter" => "pickle",
            "Insert" | "Semicolon" => "flare",
            "Delete" | "Quote" => "chaff",
            _ => return false,
        };
        self.cmd(w, id);
        true
    }
    /// `P.click(id)`: a cockpit control clicked (the DDIs' and the AMPCD's buttons are the cockpit's own).
    pub fn click(&mut self, w: &mut dyn PlayWorld, id: &str) {
        if id.starts_with("ddi") || id.starts_with("ampcd") {
            return;
        }
        self.cmd(w, id);
    }
    /// `P.cmd(id)`: a command from a key, a HOTAS button or a cockpit control.
    pub fn cmd(&mut self, w: &mut dyn PlayWorld, id: &str) {
        if !self.alive || self.ejected.is_some() {
            return;
        }
        let j = &mut self.j;
        match id {
            "gear" => {
                if j.on_ground && crate::truthy(j.gear_cmd) {
                    w.say("WEIGHT ON WHEELS  -  GEAR LOCKED DOWN", 1.4);
                    return;
                }
                if !self.d.mods().mods.gear_ok {
                    w.say("GEAR WILL NOT EXTEND  -  DAMAGED", 1.6);
                    j.gear_cmd = 0.0;
                    return;
                }
                j.gear_cmd = if crate::truthy(j.gear_cmd) { 0.0 } else { 1.0 };
                w.say(if crate::truthy(j.gear_cmd) { "GEAR DOWN" } else { "GEAR UP" }, 1.0);
            }
            "hook" => {
                j.hook_cmd = if crate::truthy(j.hook_cmd) { 0.0 } else { 1.0 };
                if crate::truthy(j.hook_cmd) && !self.d.mods().mods.hook_ok {
                    w.say("HOOK DAMAGED", 1.4);
                } else {
                    w.say(if crate::truthy(j.hook_cmd) { "HOOK DOWN" } else { "HOOK UP" }, 1.0);
                }
            }
            "flaps" => {
                j.flap_sel = (j.flap_sel + 1) % 3;
                w.say(&format!("FLAPS {}", ["AUTO", "HALF", "FULL"][j.flap_sel]), 1.0);
            }
            "airbrake" => {
                let on = self.sb_toggle != Some(true);
                self.sb_toggle = Some(on);
                w.say(if on { "SPEED BRAKE OUT" } else { "SPEED BRAKE IN" }, 1.0);
            }
            "canopy" => {
                if !j.on_ground && !crate::truthy(j.canopy_cmd) {
                    w.say("CANOPY STAYS SHUT IN FLIGHT", 1.2);
                    return;
                }
                j.canopy_cmd = if crate::truthy(j.canopy_cmd) { 0.0 } else { 1.0 };
            }
            "lights" => {
                self.lights = !self.lights;
                w.say(if self.lights { "LIGHTS ON" } else { "LIGHTS OFF" }, 1.0);
            }
            "pbrake" => {
                self.pbrake = !self.pbrake;
                w.say(if self.pbrake { "PARKING BRAKE SET" } else { "PARKING BRAKE OFF" }, 1.0);
            }
            "engines" => {
                // I: shut both down (throttles OFF), or run the whole start: BATT, APU, crank R, crank L
                if j.eng.iter().any(|e| e.run || e.start > 0.0) {
                    for e in &mut j.eng {
                        e.run = false;
                        e.start = 0.0;
                    }
                    self.crank = -1;
                    self.auto_start = None;
                    w.say("THROTTLES OFF  -  ENGINES SHUTTING DOWN", 1.6);
                } else {
                    self.auto_start = Some(AutoStart::Batt);
                    w.say("START  -  BATT ON, APU ON, CRANK RIGHT THEN LEFT", 2.0);
                }
            }
            "engL" | "engR" => {
                self.crank(w, if id == "engL" { 0 } else { 1 });
            }
            "batt" => {
                self.batt = !self.batt;
                w.say(if self.batt { "BATTERY ON" } else { "BATTERY OFF" }, 1.0);
            }
            "apu" => {
                if self.apu != Apu::Off {
                    self.apu = Apu::Off;
                    w.say("APU OFF", 1.0);
                } else if !self.batt {
                    w.say("APU  -  BATTERY SWITCH IS OFF", 1.4);
                } else {
                    self.apu = Apu::Start;
                    self.apu_t = 0.0;
                    w.say("APU START  -  WAIT FOR THE READY LIGHT", 1.6);
                }
            }
            "fireL" | "fireR" => {
                let r = self.d.extinguish(if id == "fireL" { 0 } else { 1 });
                w.say(if r == "FIRE OUT" { "FIRE EXTINGUISHED" } else { r }, 1.5);
            }
            "arm" => {
                self.arm = !self.arm;
                w.say(if self.arm { "MASTER ARM ON" } else { "MASTER ARM SAFE" }, 1.0);
            }
            "cas" => {
                j.cas = !j.cas;
                w.say(if j.cas { "FCS  CAS ON" } else { "FCS DIRECT  -  NO PROTECTION, NO TRIM" }, 2.0);
            }
            "mc" => {
                self.master_caution = false;
                for c in self.cautions.clone() {
                    set_add(&mut self.mc_seen, c);
                }
            }
            "jett" => {
                let (_, bomb) = stores_mut(j);
                let mut n = 0;
                for b in bomb.iter_mut() {
                    if *b {
                        n += 1;
                    }
                    *b = false;
                }
                w.say(if n > 0 { "STORES JETTISONED" } else { "NOTHING TO JETTISON" }, 1.5);
            }
            "eject" => {
                if self.eject_arm.is_some_and(|a| a > 0.0) {
                    self.eject(w);
                } else {
                    self.eject_arm = Some(1.2);
                    w.say("EJECT  -  CLICK THE HANDLE AGAIN", 1.2);
                }
            }
            "missile" => {
                if self.mode != JMode::Aa {
                    self.mode = JMode::Aa;
                    w.say("A/A  -  AIM-9 SELECTED", 1.0);
                } else {
                    self.fire_missile(w);
                }
            }
            "bomb" => {
                if self.mode != JMode::Ag {
                    self.mode = JMode::Ag;
                    w.say("A/G  -  MK-82 CCIP", 1.0);
                } else {
                    self.drop_bomb(w);
                }
            }
            "flare" | "chaff" => {
                self.cm.press(CmKind::parse(id).unwrap(), &mut |t, s| w.say(t, s));
            }
            "pickle" => {
                if self.mode == JMode::Aa {
                    self.fire_missile(w);
                } else if self.mode == JMode::Ag {
                    self.drop_bomb(w);
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------------------------------ weapons
    fn can_release(&self, w: &mut dyn PlayWorld) -> bool {
        if !self.arm {
            w.say("MASTER ARM SAFE", 1.0);
            return false;
        }
        if self.j.on_ground {
            w.say("WEIGHT ON WHEELS  -  WEAPONS INHIBITED", 1.0);
            return false;
        }
        true
    }
    fn fire_missile(&mut self, w: &mut dyn PlayWorld) {
        if !self.can_release(w) {
            return;
        }
        let (aam, _) = stores(&self.j);
        let k = if aam[self.aam_side] {
            self.aam_side as i32
        } else if aam[1 - self.aam_side] {
            1 - self.aam_side as i32
        } else {
            -1
        };
        if k < 0 {
            w.say("NO MISSILES LEFT", 1.2);
            return;
        }
        let k = k as usize;
        stores_mut(&mut self.j).0[k] = false;
        self.aam_side = 1 - k;
        let p = station(&self.j, STATION_AAM[k]);
        let v = self.j.forward().multiply_scalar(15.0).add(self.j.vel);
        let lock = self.tgt.as_ref().is_some_and(|t| t.lock);
        w.fire_missile(p, v, if lock { self.tgt.as_ref().map(|t| t.u) } else { None });
        w.fx("flash", &[p.x, p.y, p.z, 0.5]);
        w.say(if lock { "FOX TWO" } else { "FOX TWO  -  NO LOCK, BORESIGHT" }, 1.2);
    }
    fn drop_bomb(&mut self, w: &mut dyn PlayWorld) {
        if !self.can_release(w) {
            return;
        }
        let (_, bomb) = stores(&self.j);
        let Some(k) = [0, 3, 1, 2].into_iter().find(|&i| bomb[i]) else {
            w.say("BOMBS GONE  -  REARM ON THE ALBATROSS", 1.4);
            return;
        };
        let pred = self.ccip_from(&*w, STATION_BOMB[k]);
        stores_mut(&mut self.j).1[k] = false;
        let bomb = w.drop_bomb(station(&self.j, STATION_BOMB[k]), self.j.vel);
        self.last_drop = Some(LastDrop { pred, bomb });
    }
    fn gun(&mut self, w: &mut dyn PlayWorld, dt: f64, held: bool) {
        self.gun_cd -= dt;
        self.firing = false;
        if !held || self.j.gun <= 0.0 || !self.arm || self.j.on_ground {
            self.gun_cd = max(self.gun_cd, 0.0); // no stored-up burst
            return;
        }
        self.firing = true;
        while self.gun_cd <= 0.0 {
            self.gun_cd += 0.05;
            self.j.gun -= 1.0; // 20 bursts/s, each 5 rounds: 100 rounds/s like the M61's high rate
            let p = station(&self.j, STATION_GUN);
            let f = self.j.forward();
            let vx = f.x + rnd2(w, -0.004, 0.004);
            let vy = f.y + rnd2(w, -0.004, 0.004);
            let vz = f.z + rnd2(w, -0.004, 0.004);
            let v = if self.scale.real() {
                crate::rounds::launch(
                    crate::rounds::spec(crate::rounds::Ball::M56),
                    Vector3::new(vx, vy, vz),
                    self.j.vel,
                )
            } else {
                Vector3::new(vx, vy, vz).multiply_scalar(520.0).add(self.j.vel)
            };
            w.fire_jet_gun(p, v);
            if w.rnd() < 0.5 {
                w.fx("flash", &[p.x, p.y, p.z, 0.25]);
            }
            if self.j.gun <= 0.0 {
                w.say("WINCHESTER  -  GUN EMPTY", 1.2);
                break;
            }
        }
    }
    /// The radar: hostile aircraft and ships in a 120 deg cone ahead out to 2 km; the designated target is the air
    /// contact nearest the nose; in A/A the AIM-9 seeker locks it inside 12 deg after a moment of growl.
    fn radar(&mut self, w: &dyn PlayWorld, dt: f64) {
        self.contacts.clear();
        let iq = self.j.q.invert();
        let mut best: Option<(usize, f64)> = None;
        let mut best_a = 0.55;
        for u in w.units() {
            if u.side != 2 || u.dead || u.dying || u.gone || u.sinking {
                continue;
            }
            let v = u.p.sub(self.j.pos);
            let r = v.length();
            if r > 2000.0 {
                continue;
            }
            let wv = v.apply_quaternion(iq);
            let az = m::atan2(wv.x, -wv.z);
            let el = m::atan2(wv.y, m::hypot2(wv.x, wv.z));
            if az.abs() > 1.05 || el.abs() > 0.8 {
                continue;
            }
            let alt = if u.dims { String::new() } else { pad0(m::round(u.p.y * crate::airframe::FT / 100.0), 2) };
            self.contacts.push(Contact { u: u.id, range: r, az, ship: u.dims, alt, locked: false });
            let off = m::acos(clamp(-wv.z / r, -1.0, 1.0));
            if !u.dims && off < best_a && r < 1500.0 {
                best_a = off;
                best = Some((self.contacts.len() - 1, off));
            }
        }
        let Some((bi, boff)) = best else {
            self.tgt = None;
            self.lock_t = 0.0;
            return;
        };
        let (bu, brange) = (self.contacts[bi].u, self.contacts[bi].range);
        let same = self.tgt.as_ref().is_some_and(|t| t.u == bu);
        let (aam, _) = stores(&self.j);
        self.lock_t = if same
            && self.mode == JMode::Aa
            && boff < (if self.tgt.as_ref().unwrap().lock { 0.35 } else { 0.21 })
            && brange < 1150.0
            && aam.iter().any(|&b| b)
        {
            self.lock_t + dt
        } else {
            0.0
        };
        let lock = self.lock_t > 0.6;
        let kind = w.units().iter().find(|u| u.id == bu).map(|u| u.kind.as_str()).unwrap_or("");
        let name = match kind {
            "gunship" => "RW-3 WASP",
            "transport" => "MV-22 OSPREY",
            "drone" => "SEA KNIGHT",
            _ => "BANDIT",
        };
        self.tgt = Some(JTgt {
            u: bu,
            range: brange,
            lock,
            off: boff,
            name,
            shoot: lock && brange > 120.0 && brange < 1100.0,
        });
        self.contacts[bi].locked = lock;
    }
    /// `ccipFrom(st)`: where a bomb released from station st lands (it falls as war.js drops it: gravity 9, no drag).
    fn ccip_from(&self, w: &dyn PlayWorld, st: [f64; 3]) -> Option<Vector3> {
        if self.scale.real() {
            // (scale1) the Mk 82 as the war flies it on Scale::Real (standard gravity; no drag figure)
            let s = crate::rounds::spec(crate::rounds::Ball::Mk82);
            return crate::rounds::ccip(s, station(&self.j, st), self.j.vel, &|x, z| w.ground_y(x, z));
        }
        let mut p = station(&self.j, st);
        let mut v = self.j.vel;
        for _ in 0..600 {
            v.y -= 9.0 * 0.04;
            p = p.add_scaled_vector(v, 0.04);
            p.y += 0.5 * 9.0 * 0.04 * 0.04;
            if p.y <= w.ground_y(p.x, p.z) {
                return Some(p);
            }
        }
        None
    }

    /// `gunPipper()`: where gun rounds fired now will be when they reach the target's range (450 m without a target
    /// inside 1200 m), less the target's own motion. jetplay.js reads the target unit's `v` without a guard (a TypeError
    /// for a unit without one; tomcatplay.js guards it): here such a target gets no lead.
    pub fn gun_pipper(&self, w: &dyn PlayWorld) -> Vector3 {
        let range = self.tgt.as_ref().map(|t| t.range);
        let lead = self.tgt.as_ref().and_then(|t| w.unit(t.u)).and_then(|u| u.v);
        crate::playkit::gun_pipper_on(
            self.scale,
            station(&self.j, STATION_GUN),
            self.j.forward(),
            self.j.vel,
            range,
            lead,
        )
    }
    /// `ccip()`: the continuously computed impact point of a bomb from the left inboard rack (`JET.STATIONS.bomb[1]`,
    /// whichever racks still carry), `None` with the racks empty or when it would fall longer than 24 s.
    pub fn ccip(&self, w: &dyn PlayWorld) -> Option<Vector3> {
        if stores(&self.j).1.iter().any(|&b| b) { self.ccip_from(w, STATION_BOMB[1]) } else { None }
    }
    /// `carrierInfo()`: TACAN and ICLS (the glide slope flown 2.3 m above the deck).
    pub fn carrier_info(&self, w: &dyn PlayWorld) -> Option<CarrierInfo> {
        crate::playkit::carrier_info(w, self.j.pos, jet::HOOK_TIP[2], 2.3)
    }
    /// `hudState(hover)`: what the cockpit's HUD, DDIs, HI, UFC and lamps are fed this frame (`hover`: the cockpit
    /// control under the pointer, passed through). Not here: `st.rwr` (cm.js's `RWR`, the host's), `st.drawMap`
    /// (main.js's map painter), `st.dmg` beyond what the cockpit reads (`dmg`).
    pub fn hud_state(&self, w: &dyn PlayWorld, hover: Option<&str>) -> JetHud {
        let m = self.d.mods();
        // power: the generators (an engine above ~60%) run the HUD, DDIs, HI and UFC; the battery alone runs the EFD,
        // the warning and caution lights and the APU start
        let gens = self.gens.unwrap_or([true, true]);
        let power = gens[0] || gens[1];
        let tgt = self.tgt.as_ref().and_then(|t| {
            w.unit(t.u).map(|u| HudTgt {
                u: t.u,
                name: t.name,
                pos: u.p,
                range: t.range,
                lock: t.lock,
                shoot: t.shoot,
                off: t.off,
            })
        });
        let seeker = (self.mode == JMode::Aa).then(|| {
            let lock = tgt.as_ref().is_some_and(|t| t.lock);
            HudSeeker {
                dir: if lock { tgt.as_ref().unwrap().pos.sub(self.j.pos).normalize() } else { self.j.forward() },
                locked: lock,
            }
        });
        let pip = self.mode != JMode::Ag
            && (self.firing || self.tgt.as_ref().is_some_and(|t| t.range < 1200.0) || self.mode == JMode::Aa);
        let ufc = match (&self.j.cat, &self.j.wire) {
            (Some(c), _) => Some(if c.stroke { "CAT 1  SHOT" } else { "CAT 1  HOLD" }.to_string()),
            (None, Some(_)) => Some(format!("WIRE {}", ngc_core::jsutil::js_num_str(self.j.trap_wire))),
            _ => None,
        };
        JetHud {
            power,
            batt_power: power || self.batt,
            batt: self.batt,
            apu: self.apu.as_str(),
            crank: self.crank,
            caut_lights: self.caut_lights.clone(),
            ddi_cautions: self
                .cautions
                .iter()
                .filter(|c| !DDI_SKIP.contains(c))
                .map(|&c| match c {
                    "L ENG" => "L EGT HIGH",
                    "R ENG" => "R EGT HIGH",
                    "HYD" => "HYD 1A 2A",
                    o => o,
                })
                .collect(),
            ufc_opt: UFC_OPT,
            flicker: m.avionics < 0.4,
            mode: self.mode,
            arm: self.arm,
            agl: max(0.0, self.agl.unwrap_or(0.0)),
            bingo: BINGO_LB,
            tgt,
            seeker,
            pipper: pip.then(|| self.gun_pipper(w)),
            ccip: if self.mode == JMode::Ag { self.ccip(w) } else { None },
            carrier: self.carrier_info(w),
            radar_range: 2000.0,
            contacts: self.contacts.clone(),
            wpt: crate::playkit::wpt(w, self.j.pos),
            cautions: self.cautions.clone(),
            master_caution: self.master_caution,
            fire: self.d.fire,
            lights: self.lights,
            pbrake: self.pbrake,
            warn: self.warn,
            hover: hover.map(String::from),
            cm: (self.cm.flare, self.cm.chaff, self.cm.queue.len()),
            ufc,
            dmg: m,
        }
    }

    // ------------------------------------------------------------------------------------------ per frame
    /// `P.update(dt, inp)`: one frame of the player's HORNET.
    pub fn update(&mut self, w: &mut dyn PlayWorld, dt: f64, inp: &JetInput) {
        if let Some(a) = self.eject_arm
            && a > 0.0
        {
            self.eject_arm = Some(a - dt);
        }
        if !self.active {
            return;
        }
        if !self.alive {
            self.dead_t -= dt;
            self.update_chute(w, dt);
            return;
        }
        if let Some(ap) = &inp.autopilot {
            self.ctl = ap.clone(); // the test hook: P.autopilot(J, dt, P.ctl) fills P.ctl
        } else {
            self.read_controls(dt, inp);
        }
        self.buttons(w, inp);
        if self.j.cat.is_some() {
            self.j.cat_clear = Some(w.cat_clear());
        }
        // eject: hold the HOTAS eject button or Backspace for a second (real time: a hold is a human second)
        let held = inp.keys.eject || inp.hotas.actions.unwrap_or_default().eject;
        let now = inp.now;
        if !held {
            self.eject_hold = 0.0;
        } else if !crate::truthy(self.eject_hold) {
            self.eject_hold = now;
        } else if now - self.eject_hold > 900.0 {
            self.eject(w);
        }
        if self.ejected.is_some() {
            self.ctl.pitch = 0.0;
            self.ctl.roll = 0.0;
            self.ctl.yaw = 0.0;
            self.update_chute(w, dt);
        }
        let mods = self.d.mods().mods;
        self.env_mods = Some(mods.clone());
        self.start_panel(w, dt);
        self.j.fuel = max(0.0, self.j.fuel - self.d.update(dt));
        let events: Vec<Event> = with_env(&*w, Some(mods), |env| self.j.step(dt, &self.ctl, env).to_vec());
        for e in &events {
            self.handle(w, e, now);
        }
        if let Some(d) = self.j.dead {
            self.lose(w, if d == Dead::Water { "DITCHED IN THE SEA" } else { "CRASHED" }, now);
            return;
        }
        if self.ejected.is_none() {
            let fire = inp.fire || inp.hotas.actions.unwrap_or_default().fire;
            self.gun(w, dt, fire);
            self.radar(&*w, dt);
            self.pilot_g(w, dt);
            self.warnings(w, dt);
            self.service(w, dt);
            let pose = CmPose { pos: self.j.pos, q: self.j.q, vel: self.j.vel };
            if let Some(d) = self.cm.update(dt, Some(&pose), now) {
                w.drop_cm(d);
            }
        }
        self.effects(w, dt);
    }
    /// `P.wingman(dt, pilot, aiEnv)`: nobody in the cockpit but the AI wingman (units/commander/wingman.js): the pilot
    /// flies the jet (`pilot.update` steps it through the flight director's stick and throttles); the jet's own
    /// damage and leaks keep running; a crash is a loss like any other. `pilot` is made for this jet with
    /// [`crate::pilot::Pilot::new_on`] and the WINGMAN table ([`crate::pilot::wingman_params`]); `ai` is the pilot's
    /// world.
    pub fn wingman(
        &mut self,
        w: &mut dyn PlayWorld,
        dt: f64,
        pilot: &mut crate::pilot::Pilot,
        ai: &mut dyn crate::pilot::PilotEnv,
        now: f64,
    ) {
        if !self.active || !self.alive || self.ejected.is_some() {
            return;
        }
        let mods = self.d.mods().mods;
        self.env_mods = Some(mods.clone());
        self.j.fuel = max(0.0, self.j.fuel - self.d.update(dt));
        let mut env = crate::playkit::WingEnv { ai, mods };
        pilot.with_airframe(&mut self.j, |p| p.update(dt, &mut env));
        if let Some(d) = self.j.dead {
            self.lose(w, if d == Dead::Water { "HORNET DITCHED IN THE SEA" } else { "HORNET CRASHED" }, now);
        }
    }
    fn handle(&mut self, w: &mut dyn PlayWorld, e: &Event, now: f64) {
        match e.e {
            "catshot" => {
                self.kick = 1.0;
                w.say("", 0.0);
                w.feed("ALBATROSS: HORNET LAUNCHED", "good");
                let p = self.j.pos;
                for _ in 0..30 {
                    let a0 = p.x + rnd2(w, -1.0, 1.0);
                    let a2 = p.z + rnd2(w, -1.0, 1.0);
                    let a3 = rnd2(w, -3.0, 3.0);
                    let a4 = rnd2(w, 1.0, 4.0);
                    let a5 = rnd2(w, -3.0, 3.0);
                    let a6 = rnd2(w, 1.0, 2.5);
                    w.fx(
                        "mix.spawn",
                        &[a0, p.y - 1.8, a2, a3, a4, a5, a6, 1.4, 6.0, 0.92, 0.94, 0.96, 0.5, -0.2, 1.4, 0.4],
                    );
                }
            }
            "catend" => w.say("AIRBORNE  -  GEAR UP (G), FLAPS AUTO (L)", 2.5),
            "trap" => {
                self.kick = -1.2;
                let wire = e.wire.expect("trap wire");
                w.say(&format!("TRAPPED  -  {wire} WIRE{}", if wire == 3 { "  -  OK PASS" } else { "" }), 3.0);
                w.feed(&format!("ALBATROSS: HORNET RECOVERED, {wire} WIRE"), "good");
                w.add_score(if wire == 3 { 500.0 } else { 300.0 });
            }
            "wirefree" => w.say("CLEAR OF THE WIRE  -  TAXI, OR PRESS 5 FOR THE CAT, Y FOR THE HELICOPTER", 3.5),
            "touchdown" => {
                if crate::truthy(self.j.hook_cmd) && self.j.wire.is_none() && w.on_carrier(self.j.pos.x, self.j.pos.z) {
                    self.bolter_t = Some(1.5);
                }
            }
            "hardland" => {
                self.d.hit(0.35, Some(jpart("gear")), &mut || w.rnd());
                w.say("HARD LANDING  -  GEAR DAMAGED", 1.8);
            }
            "overstress" => {
                let g = e.val.expect("overstress g");
                self.d.hit(0.25 + (g - 9.5) * 0.1, Some(jpart("airframe")), &mut || w.rnd());
                w.say(&format!("OVERSTRESS  {} G  -  AIRFRAME DAMAGED", to_fixed(g, 1)), 2.0);
            }
            "breakup" => self.lose(w, "THE AIRFRAME FAILED", now),
            "flameout" => {
                let side = if e.k.unwrap_or(0) == 1 { "RIGHT" } else { "LEFT" };
                let out = if self.j.fuel <= 0.0 { "  -  OUT OF FUEL" } else { "" };
                w.say(&format!("{side} ENGINE FLAMED OUT{out}"), 2.2);
            }
            "lightoff" => {
                let side = if e.k.unwrap_or(0) == 1 { "RIGHT" } else { "LEFT" };
                w.say(&format!("{side} ENGINE LIGHT-OFF"), 1.2);
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------------------------------ start panel
    /// `crank(k)`: ENG CRANK L / R. BATT ON -> APU ON (READY after APU_SPOOL s) -> crank R -> crank L; a running
    /// engine at 80 %+ can cross-bleed start the other.
    fn crank(&mut self, w: &mut dyn PlayWorld, k: usize) -> bool {
        let name = if k == 1 { "RIGHT" } else { "LEFT" };
        if self.j.eng[k].run {
            w.say(&format!("{name} ENGINE RUNNING"), 1.0);
            return true;
        }
        if !self.batt {
            w.say("ENG CRANK  -  BATTERY OFF", 1.4);
            return false;
        }
        let other = &self.j.eng[1 - k];
        if !(self.apu == Apu::Ready || (other.run && other.n > 0.8)) {
            w.say(
                if self.apu == Apu::Start {
                    "ENG CRANK  -  WAIT FOR APU READY"
                } else {
                    "ENG CRANK  -  NO BLEED AIR: APU ON FIRST"
                },
                1.6,
            );
            return self.apu == Apu::Start;
        }
        if self.d.mods().mods.eng[k] <= 0.05 || self.j.fuel <= 0.0 {
            w.say(&format!("{name} ENGINE WILL NOT START"), 1.4);
            return false;
        }
        self.j.eng[k].start = 0.01;
        self.crank = k as i32;
        w.say(&format!("ENG CRANK {}  -  LIGHT-OFF AT 24%", if k == 1 { "R" } else { "L" }), 1.6);
        true
    }
    fn start_panel(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        if self.apu == Apu::Start {
            self.apu_t += dt;
            if self.apu_t > APU_SPOOL {
                self.apu = Apu::Ready;
                w.say("APU READY", 1.0);
            }
        }
        if self.apu != Apu::Off && !self.batt && !self.gens.is_some_and(|g| g[0] || g[1]) {
            self.apu = Apu::Off;
        }
        if self.crank >= 0 {
            let e = &self.j.eng[self.crank as usize];
            if e.run || !(e.start > 0.0) {
                self.crank = -1;
            }
        }
        let gens = [self.j.eng[0].run && self.j.eng[0].n > 0.6, self.j.eng[1].run && self.j.eng[1].n > 0.6];
        self.gens = Some(gens);
        if self.apu != Apu::Off && gens[0] && gens[1] && self.auto_start.is_none() {
            self.apu_off_t += dt;
            if self.apu_off_t > 60.0 {
                self.apu = Apu::Off;
                w.say("APU OFF  -  60 S AFTER THE SECOND GENERATOR", 1.4);
            }
        } else {
            self.apu_off_t = 0.0;
        }
        // the one-key start (I), step by step as the pilot would do it
        match self.auto_start {
            Some(AutoStart::Batt) => {
                self.batt = true;
                if self.apu == Apu::Off {
                    self.apu = Apu::Start;
                    self.apu_t = 0.0;
                }
                self.auto_start = Some(AutoStart::Apu);
            }
            Some(AutoStart::Apu) if self.apu == Apu::Ready => self.auto_start = Some(AutoStart::R),
            Some(a @ (AutoStart::R | AutoStart::L)) => {
                let k = if a == AutoStart::R { 1 } else { 0 };
                if self.j.eng[k].run {
                    self.auto_start = if k == 1 { Some(AutoStart::L) } else { None };
                } else if self.crank < 0 && !self.crank(w, k) {
                    self.auto_start = None;
                }
            }
            _ => {}
        }
    }
    /// On the ALBATROSS deck, stopped: refuel from the fleet's stores, rearm, repair.
    fn service(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        if let Some(b) = self.bolter_t
            && b > 0.0
        {
            let b = b - dt;
            self.bolter_t = Some(b);
            if b <= 0.0 && self.j.wire.is_none() && !self.j.on_ground {
                w.say("BOLTER  BOLTER  -  POWER UP, GO AROUND", 2.0);
            }
        }
        if !self.stopped_on_deck(&*w) {
            self.serviced = Some(false);
            return;
        }
        let need = min(jet::FUEL_MAX - self.j.fuel, 240.0 * dt);
        if need > 0.0 {
            self.j.fuel += w.take_fuel(need / KG_PER_UNIT) * KG_PER_UNIT;
        }
        let rt = self.rearm_t.map_or(0.0, |r| if crate::truthy(r) { r } else { 0.0 }) - dt;
        self.rearm_t = Some(rt);
        if rt <= 0.0 {
            self.rearm_t = Some(0.5);
            let (aam, bomb) = stores_mut(&mut self.j);
            if !aam[0] || !aam[1] {
                let i = if aam[0] { 1 } else { 0 };
                aam[i] = true;
            } else if let Some(i) = bomb.iter().position(|b| !b) {
                bomb[i] = true;
            } else {
                self.j.gun = min(jet::GUN_MAX, self.j.gun + 30.0);
            }
        }
        if self.d.damaged() {
            self.d.repair(0.2 * dt);
        }
        self.cm.rearm(dt);
        let (aam, bomb) = stores(&self.j);
        let full = self.cm.full()
            && self.j.fuel > jet::FUEL_MAX - 1.0
            && aam.iter().all(|&b| b)
            && bomb.iter().all(|&b| b)
            && self.j.gun >= jet::GUN_MAX
            && !self.d.damaged();
        if full && self.serviced != Some(true) {
            self.serviced = Some(true);
            w.say(
                if self.j.tow.is_some() {
                    "ALBATROSS DECK CREW  -  FUELLED AND ARMED ON THE SPOT"
                } else {
                    "ALBATROSS DECK CREW  -  FUELLED AND ARMED  -  5: CAT  ·  Y: HELICOPTER"
                },
                3.0,
            );
        }
    }
    /// The pilot's g tolerance: above ~5 g blood drains from the head (grey-out, then G-LOC for a few seconds with the
    /// hands off the stick); below -2.5 g, red-out.
    fn pilot_g(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        let n = self.j.nz;
        self.blood = clamp(
            self.blood
                + (if n > 5.0 {
                    (n - 5.0) * 0.13
                } else if n < 4.5 {
                    -0.22
                } else {
                    0.0
                }) * dt,
            0.0,
            1.05,
        );
        self.red = clamp(self.red + (if n < -2.5 { (-2.5 - n) * 0.25 } else { -0.4 }) * dt, 0.0, 1.0);
        if self.blood >= 1.0 && self.gloc <= 0.0 {
            self.gloc = 4.0;
            w.say("", 0.0);
        }
        if self.gloc > 0.0 {
            self.gloc -= dt;
            if self.gloc <= 0.0 {
                self.blood = 0.6;
                w.say("YOU BLACKED OUT  -  EASE THE PULL", 2.0);
            }
        }
    }
    /// `escapeFails(delay, agl0, rising)`: after `delay` s the pilot rolls wings level and pulls (4 g, or what the wing
    /// gives; 3 g with the gear down) up to a 45 deg climb; true if that path comes within the clearance of the ground.
    fn escape_fails(&self, w: &dyn PlayWorld, delay: f64, agl0: f64, rising: bool) -> bool {
        let j = &self.j;
        let v = j.vel;
        let vh = m::hypot2(v.x, v.z);
        let v0 = max(m::hypot2(vh, v.y), 1.0);
        let hx = if vh > 0.1 { v.x / vh } else { 0.0 };
        let hz = if vh > 0.1 { v.z / vh } else { 0.0 };
        let n_av = clamp(j.qbar * 37.16 * 1.3 / (j.mass() * 9.81), 1.2, if j.gear > 0.5 { 3.0 } else { 4.0 });
        let clr = clamp(agl0 * 0.5, 0.0, 12.0);
        let wall_only = j.gear > 0.5;
        let y_off = 1.9;
        let y0 = j.pos.y;
        let g0 = w.ground_y(j.pos.x, j.pos.z);
        let (mut x, mut y, mut z) = (j.pos.x, y0, j.pos.z);
        let mut gam = m::atan2(v.y, vh);
        let mut vv = v0;
        let dt = 0.2;
        let t_end = delay + 9.0;
        let mut t = dt;
        while t <= t_end {
            if t > delay {
                gam = min(gam + (n_av - m::cos(gam)) * 9.81 / vv * dt, std::f64::consts::PI / 4.0);
            }
            let c = m::cos(gam);
            x += hx * vv * c * dt;
            z += hz * vv * c * dt;
            y += vv * m::sin(gam) * dt;
            vv = max(v0 * v0 - 2.0 * 9.81 * (y - y0), 900.0).sqrt();
            let gy = w.ground_y(x, z);
            if y - y_off - gy < clr && (!wall_only || gy > y0 - y_off - 2.0) && (!rising || gy > g0 + 8.0) {
                return true;
            }
            if y - gy > 2500.0 {
                return false; // clear of anything this world has
            }
            t += dt;
        }
        false
    }
    fn warnings(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        let j = &self.j;
        let agl = j.pos.y - w.ground_y(j.pos.x, j.pos.z) - 1.9;
        let lb = j.fuel * crate::airframe::LB;
        let md = self.d.mods();
        self.warn = None;
        // ground collision: time to impact at the current descent, gear up or fast
        let tti = if j.vel.y < -1.0 { agl / -j.vel.y } else { 99.0 };
        let sink = (tti < 3.5 || (agl < 60.0 && j.vel.y < -6.0)) && !(j.gear > 0.9 && j.vel.y > -6.0);
        // terrain ahead: fly the escape the pilot would fly and see if it clears
        let gt = self.gcas_t.map_or(0.0, |g| if crate::truthy(g) { g } else { 0.0 }) - dt;
        self.gcas_t = Some(gt);
        if gt <= 0.0 && !self.j.on_ground {
            self.gcas_t = Some(0.1);
            self.gcas = Some(if self.escape_fails(&*w, 1.0, agl, false) {
                2
            } else if self.escape_fails(&*w, 3.0, agl, true) {
                1
            } else {
                0
            });
        }
        if self.j.on_ground {
            self.gcas = Some(0);
        }
        // voice alerts: the 1980 Hornet's set (NATOPS voice alert system); no "pull up" voice in 1980
        let gens = self.gens;
        let pw = self.batt || gens.is_some_and(|g| g[0] || g[1]);
        let (on_ground, gear, vy) = (self.j.on_ground, self.j.gear, self.j.vel.y);
        if !on_ground && (sink || self.gcas == Some(2)) {
            self.warn = Some("PULL UP");
            self.voice(w, "Altitude, altitude", 2.5);
        } else if !on_ground && self.gcas == Some(1) {
            self.warn = Some("TERRAIN");
            self.voice(w, "Altitude, altitude", 4.0);
        } else if !on_ground && agl < 60.0 && gear < 0.5 && vy < -1.5 {
            self.voice(w, "Altitude, altitude", 4.0);
        }
        if pw && lb < BINGO_LB && !on_ground {
            self.voice(w, "Bingo, bingo", 30.0);
        }
        if pw && lb < 800.0 && !on_ground {
            self.voice(w, "Fuel low, fuel low", 30.0);
        }
        if pw && self.d.fire[0] {
            self.voice(w, "Engine fire left, engine fire left", 6.0);
        }
        if pw && self.d.fire[1] {
            self.voice(w, "Engine fire right, engine fire right", 6.0);
        }
        if pw && !md.mods.fcs_ok {
            self.voice(w, "Flight controls, flight controls", 12.0);
        }
        if pw && !on_ground {
            for k in [0, 1] {
                let e = &self.j.eng[k];
                if !e.run && e.n > 0.3 && !(e.start > 0.0) {
                    self.voice(w, if k == 1 { "Engine right, engine right" } else { "Engine left, engine left" }, 8.0);
                }
            }
        }
        let j = &self.j;
        let mut cz: Vec<&'static str> = self.d.cautions();
        if lb < 800.0 {
            cz.push("FUEL LO");
        }
        if lb < BINGO_LB {
            cz.push("BINGO");
        }
        if j.canopy > 0.02 && !j.on_ground {
            cz.push("CANOPY");
        }
        if j.surf.brake > 0.05 {
            cz.push("SPD BRK");
        }
        if j.launch_bar && j.cat.is_none() {
            cz.push("LAUNCH BAR");
        }
        if j.hook_cmd != m::round(j.hook) {
            cz.push("HOOK");
        }
        let g = gens.unwrap_or([true, true]);
        if !g[0] {
            cz.push("L GEN");
        }
        if !g[1] {
            cz.push("R GEN");
        }
        self.cautions = if pw { cz } else { Vec::new() };
        if self.cautions.iter().any(|c| !self.mc_seen.contains(c)) {
            self.master_caution = true;
            for c in self.cautions.clone() {
                set_add(&mut self.mc_seen, c);
            }
        }
        let cautions = &self.cautions;
        self.mc_seen.retain(|c| cautions.contains(c));
        // the caution light panel (its own captions; the rest are left-DDI messages)
        let l = &mut self.caut_lights;
        l.clear();
        if pw {
            if lb < 800.0 {
                l.push("FUEL LO");
            }
            if !md.mods.fcs_ok {
                l.push("FCES");
            }
            if !g[0] {
                l.push("L GEN");
            }
            if !g[1] {
                l.push("R GEN");
            }
            if self.batt && !g[0] && !g[1] && self.apu == Apu::Off {
                l.push("BATT SW");
            }
        }
        self.agl = Some(agl);
    }
    /// Shake, vapour, the shock cone, damage smoke, the cat stroke's steam, the touchdown dust: the shake and kick
    /// are state (the cameras read them), the particles go to the host (`fx`), every die is drawn as the JS draws it.
    fn effects(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        let j = &self.j;
        let a = deg(j.alpha);
        let p = j.pos;
        let stroke = j.cat.is_some_and(|c| c.stroke);
        self.shake = clamp((a - 16.0) / 14.0, 0.0, 1.0) * 0.6
            + j.sep * 0.8
            + (if j.on_ground { min(1.0, j.tas / 40.0) * 0.35 } else { 0.0 })
            + (if stroke { 0.5 } else { 0.0 });
        self.kick *= m::exp(-3.0 * dt);
        let kt = crate::airframe::KT;
        if !j.on_ground && j.nz > 5.0 && j.eas * kt > 230.0 && w.rnd() < 0.7 {
            // vapour off the LEX and wingtips under hard g
            let j = &self.j;
            for s in [-1.0, 1.0] {
                let q = station(j, [s * 1.5, 0.3, -2.5]);
                let r = rnd2(w, 0.15, 0.35);
                w.fx(
                    "add.spawn",
                    &[
                        q.x,
                        q.y,
                        q.z,
                        j.vel.x * 0.9,
                        j.vel.y * 0.9,
                        j.vel.z * 0.9,
                        r,
                        1.5,
                        4.0,
                        0.9,
                        0.93,
                        1.0,
                        0.25,
                        0.0,
                        0.5,
                    ],
                );
                let q = station(j, [s * 5.8, 0.0, 2.4]);
                let r = rnd2(w, 0.3, 0.6);
                w.fx(
                    "add.spawn",
                    &[
                        q.x,
                        q.y,
                        q.z,
                        j.vel.x * 0.9,
                        j.vel.y * 0.9,
                        j.vel.z * 0.9,
                        r,
                        0.5,
                        1.2,
                        0.9,
                        0.93,
                        1.0,
                        0.3,
                        0.0,
                        0.5,
                    ],
                );
            }
        }
        let j = &self.j;
        if j.mach > 0.97 && j.mach < 1.06 && w.rnd() < 0.8 {
            let q = station(j, [0.0, 0.2, 1.0]);
            w.fx(
                "add.spawn",
                &[
                    q.x,
                    q.y,
                    q.z,
                    j.vel.x * 0.95,
                    j.vel.y * 0.95,
                    j.vel.z * 0.95,
                    0.2,
                    6.0,
                    9.0,
                    0.9,
                    0.93,
                    1.0,
                    0.3,
                    0.0,
                    0.4,
                ],
            );
        }
        if j.mach > 1.0 && self.boomed != Some(true) {
            self.boomed = Some(true);
        } else if j.mach < 0.95 {
            self.boomed = Some(false);
        }
        for k in [0usize, 1] {
            let hp = self.d.hp[jpart(if k == 1 { "engR" } else { "engL" })];
            if (self.d.fire[k] || hp < 0.5) && w.rnd() < (if self.d.fire[k] { 0.9 } else { 0.4 }) {
                let q = station(&self.j, [if k == 1 { 0.38 } else { -0.38 }, -0.12, 6.1]);
                if self.d.fire[k] {
                    let a0 = rnd2(w, -1.0, 1.0);
                    let a1 = rnd2(w, -1.0, 1.0);
                    let a2 = rnd2(w, -1.0, 1.0);
                    let a3 = rnd2(w, 0.2, 0.4);
                    let a4 = rnd2(w, 0.4, 0.6);
                    w.fx("add.spawn", &[q.x, q.y, q.z, a0, a1, a2, a3, 1.5, 0.5, 1.0, a4, 0.1, 0.9, 0.0, 1.0]);
                }
                w.fx("trail", &[q.x, q.y, q.z, 1.4]);
            }
        }
        let j = &self.j;
        if j.cat.is_some_and(|c| c.stroke) && w.rnd() < 0.6 {
            let deck = w.carrier().map(|c| c.deck);
            if let Some(deck) = deck {
                let a0 = p.x + rnd2(w, -1.0, 1.0);
                let a2 = p.z + rnd2(w, -1.0, 1.0);
                let a3 = rnd2(w, -2.0, 2.0);
                let a4 = rnd2(w, 1.0, 3.0);
                let a5 = rnd2(w, -2.0, 2.0);
                let a6 = rnd2(w, 0.8, 1.6);
                w.fx(
                    "mix.spawn",
                    &[a0, deck + 0.3, a2, a3, a4, a5, a6, 1.2, 4.0, 0.92, 0.94, 0.96, 0.45, -0.2, 1.2, 0.4],
                );
            }
        }
        let j = &self.j;
        if j.on_ground && !self.was_ground {
            let gy = w.ground_y(p.x, p.z);
            for _ in 0..8 {
                let a0 = p.x + rnd2(w, -2.0, 2.0);
                let a2 = p.z + 1.0 + rnd2(w, -1.0, 1.0);
                let a3 = rnd2(w, -3.0, 3.0);
                let a4 = rnd2(w, 0.5, 1.5);
                let a5 = rnd2(w, -3.0, 3.0);
                let a6 = rnd2(w, 0.6, 1.2);
                w.fx("mix.spawn", &[a0, gy + 0.2, a2, a3, a4, a5, a6, 0.8, 2.4, 0.5, 0.5, 0.52, 0.5, 0.0, 1.4]);
            }
        }
        self.was_ground = self.j.on_ground;
    }
    fn update_chute(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        let Some(mut e) = self.ejected else { return };
        e.t += dt;
        if e.landed < 0.0 {
            let open = e.t > 1.3;
            if open {
                e.vel = e.vel.multiply_scalar(m::exp(-1.6 * dt));
                e.vel.y = max(e.vel.y - 9.0 * dt, -5.5);
            } else {
                e.vel.y -= 9.0 * dt;
            }
            e.pos = e.pos.add_scaled_vector(e.vel, dt);
            let gy = w.ground_y(e.pos.x, e.pos.z);
            if e.pos.y < gy + 0.6 {
                e.pos.y = gy + 0.6;
                e.landed = e.t;
                self.ejected = Some(e);
                w.say(
                    if w.water_at(e.pos.x, e.pos.z) {
                        "PILOT IN THE WATER  -  RESCUE HELICOPTER INBOUND"
                    } else {
                        "PILOT DOWN SAFE  -  RESCUE INBOUND"
                    },
                    3.0,
                );
            }
        } else if e.t - e.landed > 4.0 && !e.done {
            e.done = true;
            self.ejected = Some(e);
            w.on_lost("PILOT RESCUED  -  THE HORNET IS LOST", true);
        }
        self.ejected = Some(e);
    }
}
