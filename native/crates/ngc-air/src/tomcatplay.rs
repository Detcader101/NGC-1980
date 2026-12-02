//! The F-14A TOMCAT as the player's aircraft: port of `game/js/units/air/tomcatplay.js` `createTomcatPlay`, everything
//! in it that is not drawing, sound or a camera. Per frame ([`TomcatPlay::update`]): the pilot's keyboard stick (with
//! the g feel past 6.5 g) and throttles merged with the HOTAS, the AFCS ([`crate::tomcatsys`]), or in the RIO's seat
//! the pilot AI ([`crate::fd`]) flying the heading / altitude / speed the RIO asks for; the HOTAS buttons, the wing
//! sweep switches and the pitch trim; the start on the switches (`startStep` / `startPost` around the sim's step) with
//! the deck's air cart; fuel dump; the flight model's step and its events; the gun, the AWG-9 (track while scan, the
//! hook, STT), the Sidewinder seeker, the RWR; the crew's g; the warnings, cautions and advisories; the deck crew's
//! service; the HUD mode's automatic phase; the dispenser; the effects' dice and particles; both ejection seats.
//! Commands ([`TomcatPlay::key`], [`TomcatPlay::cmd`]), seats ([`TomcatPlay::set_seat`]), the life cycle.
//!
//! The host is [`PlayWorld`] (main.js's `ctx` and `war`). From the model (tomcatmodel.js, the renderer's) the layer
//! takes the TF30 nozzle exits ([`TomcatPlay::nozzles`], data) and, for the vapour, a wingtip in the world
//! ([`PlayWorld::wing_tip_world`], the model's live pose); from the cockpit (tomcatcockpit.js) the TID range
//! ([`TomcatPlay::tid_range`], whose `press` doubles / halves it) and the seats' eye points ([`SEATS`]).
//!
//! What the cockpits are fed each frame: [`TomcatPlay::hud_state`] (`hudState`, with [`TomcatPlay::gun_pipper`],
//! [`TomcatPlay::carrier_info`]); `P.wingman` is [`TomcatPlay::wingman`].
//!
//! Not ported (renderer, sound, cameras, the cockpit): `render`, `renderParked`, `cockpitCam`, `chaseCam`, `snapChase`,
//! `hudLine`, `weapLine`, `hint` / `startHint`, `gfx`, every `snd` / `sfx` call, the meshes' visibility.

// `!(e.start > 0)` and its kind are the JS's tests (false for NaN as well as for 0), kept as written.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::airframe::{Airframe, Ctl, Dead, Event, FT, KT, LB, Stores};
use crate::cmdisp::{CmKind, CmPose, Dispenser, DispenserSpec};
use crate::fd::{Fd, FdOpts, SteerOpts, wrap};
use crate::heli::HotasState;
use crate::jetplay::{KbStick, ThrSrc, View};
use crate::playkit::{CarrierInfo, HudSeeker, JetKeys, PlayWorld, Wpt, deg, pad0, rnd2, with_env};
use crate::tomcat::{self, SweepMode};
use crate::tomcatdamage::{TPARTS, TomcatDamage};
use crate::tomcatsys::{
    Afcs, ApMode, Crank, StartAir, SwMode, SweepControl, afcs_engage, afcs_step, start_auto, start_post, start_press,
    start_set, start_step, sweep_press, sweep_step,
};
use crate::{max, min};
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, to_fixed, to_fixed_num};
use ngc_core::three::Vector3;
use std::f64::consts::PI;

/// tomcatplay.js `clamp`: `Math.min(b, Math.max(a, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
const D2R: f64 = PI / 180.0;

/// `TCFG`: the game's tuning.
pub mod tcfg {
    pub const FUEL_X: f64 = 2.0;
    pub const BINGO_LB: f64 = 3000.0;
    pub const RADAR_R: f64 = 4000.0;
    pub const ALT_LOW: f64 = 60.0;
    /// `RADAR_AZ` / `RADAR_EL` (65 / 50 deg)
    pub fn radar_az() -> f64 {
        65.0 * super::D2R
    }
    pub fn radar_el() -> f64 {
        50.0 * super::D2R
    }
}
/// `KG_PER_UNIT`: a full TOMCAT tank = 100 units of the fleet's stores.
pub const KG_PER_UNIT: f64 = tomcat::FUEL_MAX / 100.0;
/// tomcatcockpit.js `TEYE` raised 0.2 m: where the seats leave from (pilot, RIO).
pub const SEATS: [[f64; 3]; 2] = [[0.0, 0.5800000000000001, -6.87], [0.0, 0.76, -5.64]];
/// tomcatmodel.js `nozzles`: the TF30 nozzle exits (jet frame).
pub const NOZZLES: [[f64; 3]; 2] = [[-1.62564, -0.7, 7.2229199999999985], [1.62564, -0.7, 7.2229199999999985]];
/// tomcatcockpit.js `ADVS`: advisories (green) that do not light the MASTER CAUTION.
pub const ADVS: [&str; 4] = ["START VALVE", "LADDER", "SPD BRK", "LAUNCH BAR"];

/// The TOMCAT's ALE-39 (`createDispenser({ name: 'ALE-39', ... ports under the beavertail ... })`).
pub fn ale39() -> DispenserSpec {
    DispenserSpec {
        name: "ALE-39",
        flares: 30.0,
        chaff: 30.0,
        program: [2.0, 2.0],
        gap: 0.12,
        ports: vec![[0.0, -0.85, 4.6], [0.0, -0.85, 5.3]],
        eject: [[0.0, -1.0, 0.12], [0.0, -1.0, 0.08]],
        mirror: false,
    }
}

/// The selected weapon (`P.wpn`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wpn {
    Sw,
    Sp,
    Ph,
    Gun,
}
impl Wpn {
    pub fn as_str(self) -> &'static str {
        match self {
            Wpn::Sw => "SW",
            Wpn::Sp => "SP",
            Wpn::Ph => "PH",
            Wpn::Gun => "GUN",
        }
    }
    pub fn parse(s: &str) -> Wpn {
        match s {
            "SW" => Wpn::Sw,
            "SP" => Wpn::Sp,
            "PH" => Wpn::Ph,
            "GUN" => Wpn::Gun,
            _ => panic!("weapon {s}"),
        }
    }
    /// `WOF`: the store kind
    fn store(self) -> &'static str {
        match self {
            Wpn::Sw | Wpn::Gun => "aim9",
            Wpn::Sp => "aim7",
            Wpn::Ph => "aim54",
        }
    }
    /// `TCFG.RNG[w]`: the game-level envelope (m)
    fn rng(self) -> [f64; 2] {
        match self {
            Wpn::Sw => [150.0, 1100.0],
            Wpn::Sp => [250.0, 1700.0],
            Wpn::Ph => [450.0, 3600.0],
            Wpn::Gun => [0.0, 800.0],
        }
    }
    fn name(self) -> &'static str {
        match self {
            Wpn::Sw => "SIDEWINDER",
            Wpn::Sp => "SPARROW",
            Wpn::Ph => "PHOENIX",
            Wpn::Gun => "GUN",
        }
    }
}

/// An AWG-9 track (`trk` values): kept 8 s after the unit leaves the scan.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub u: u64,
    pub n: f64,
    /// `vrel`: heading and ground speed of the unit
    pub vrel_hdg: f64,
    pub vrel_spd: f64,
    pub range: f64,
    pub az: f64,
    pub el: f64,
    pub brg: f64,
    pub ship: bool,
    pub alt: String,
    pub name: String,
    pub hooked: bool,
    pub locked: bool,
    /// `performance.now()` when last in the scan (ms)
    pub seen: f64,
}
/// What the HUD aims at (`P.tgt`).
#[derive(Clone, Debug, PartialEq)]
pub struct TTgt {
    pub u: u64,
    pub range: f64,
    pub lock: bool,
    /// `shoot`: `P.arm && ok && ...`, which is `null` when the Sidewinder has no seeker target (`ok` is `P.seek`)
    pub shoot: Option<bool>,
    pub name: String,
}
/// The Sidewinder seeker (`P.seek`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seek {
    pub u: u64,
    pub off: f64,
    pub locked: bool,
}
/// One mark of the RWR picture (`P.rwr[i]`).
#[derive(Clone, Debug, PartialEq)]
pub struct RwrMark {
    pub brg: f64,
    pub r: f64,
    pub sym: String,
    pub lock: bool,
    pub launch: bool,
}
/// What the RIO asks the pilot AI for (`P.rio`): heading (rad), altitude (m), speed (kt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rio {
    pub hdg: f64,
    pub alt: f64,
    pub spd: f64,
}
/// One ejection seat under its canopy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeatOut {
    pub pos: Vector3,
    pub vel: Vector3,
    pub t: f64,
    pub landed: f64,
    pub out: bool,
}
/// `P.ejected`: both seats (0 the pilot, 1 the RIO, who goes first).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TEjected {
    pub t: f64,
    pub done: bool,
    pub seats: [SeatOut; 2],
}
/// `P.lastLoss`.
#[derive(Clone, Debug, PartialEq)]
pub struct TLastLoss {
    pub why: String,
    pub dead: Option<Dead>,
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub att: (f64, f64, f64),
    pub t: f64,
}

/// `st.tgt`: what the HUD aims at, with its unit's live position (`P.tgt.pos` is the unit's `p`).
#[derive(Clone, Debug, PartialEq)]
pub struct TomcatHudTgt {
    pub u: u64,
    pub pos: Vector3,
    pub range: f64,
    pub lock: bool,
    pub shoot: Option<bool>,
    pub name: String,
}
/// `st.sweep`: the sweep control as the gauges show it ('STUCK' with the CADC failed; the handle at 20 unless the
/// emergency handle is out).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudSweep {
    pub mode: &'static str,
    pub cmd: f64,
    pub handle: f64,
    pub thumb: f64,
}

/// tomcatplay.js `hudState(hover)`: what the TOMCAT's cockpits are fed (`ngc_models_air::tomcatupdate::TomcatPanel`).
#[derive(Clone, Debug, PartialEq)]
pub struct TomcatHud {
    pub seat: usize,
    /// `P.ss.bus`, `P.ss.ess`, `P.ss`
    pub power: bool,
    pub ess: bool,
    pub ss: crate::tomcatsys::Start,
    pub sas_ch: [bool; 3],
    pub dump: bool,
    /// the avionics failing (`avionics < 0.4`)
    pub flicker: bool,
    pub avionics: f64,
    /// `P.hudMode`
    pub mode: String,
    pub arm: bool,
    pub wpn: Wpn,
    /// rounds (the gun) or the selected missiles left
    pub count: f64,
    pub agl: f64,
    pub bingo: f64,
    /// `None` also when the host no longer answers for the target's unit ([`PlayWorld::unit`])
    pub tgt: Option<TomcatHudTgt>,
    /// A/A with the Sidewinder: the seeker's look direction (its target, else the nose)
    pub seeker: Option<HudSeeker>,
    /// the gun pipper (A/A with the gun, A/G, or the trigger held)
    pub pipper: Option<Vector3>,
    pub carrier: Option<CarrierInfo>,
    /// `P.tracks`: the AWG-9's tracks in the scan this frame
    pub tracks: Vec<Track>,
    pub lock: bool,
    pub tid_range: f64,
    pub wpt: Option<Wpt>,
    pub cautions: Vec<&'static str>,
    pub master_caution: bool,
    pub fire: [bool; 2],
    pub lights: bool,
    pub pbrake: bool,
    pub hover: Option<String>,
    pub sweep: HudSweep,
    pub afcs: ApMode,
    pub sas: bool,
    pub hsd_mode: &'static str,
    /// `A.nzMax`, `A.nzMin`
    pub gmax: f64,
    pub gmin: f64,
    pub rwr: Vec<RwrMark>,
    pub rwr_launch: bool,
    /// `P.cm`: flares, chaff
    pub cm: (f64, f64),
    pub wheels: bool,
    pub alt_low: bool,
    pub shaker: f64,
    /// each engine's compressor stall
    pub stalled: [bool; 2],
    pub stall_cue: Option<&'static str>,
    pub stby_off: bool,
}

/// What the layer reads from the host each frame besides the world (as [`crate::jetplay::JetInput`]).
#[derive(Clone, Debug, Default)]
pub struct TomcatInput {
    pub keys: JetKeys,
    pub hotas: HotasState,
    pub fire: bool,
    /// `performance.now()` (ms)
    pub now: f64,
    /// the test hook `P.autopilot`: the stick it returned
    pub autopilot: Option<Ctl>,
}

/// `createTomcatPlay(ctx)`: the layer's state (`P`) with the flight model, the damage model, the AI's flight director
/// (`P.FD`, for the RIO's seat) and the dispenser.
pub struct TomcatPlay {
    pub a: Airframe,
    pub d: TomcatDamage<'static>,
    pub fd: Fd,
    pub cm: Dispenser,
    pub nozzles: [[f64; 3]; 2],
    pub active: bool,
    pub alive: bool,
    pub ejected: Option<TEjected>,
    /// 0 the pilot, 1 the RIO
    pub seat: usize,
    pub view: View,
    pub thr: f64,
    pub thr_src: ThrSrc,
    pub last_hw: Option<f64>,
    pub kb: KbStick,
    pub ctl: Ctl,
    pub sweep: SweepControl,
    pub ap: Afcs,
    pub ss: crate::tomcatsys::Start,
    pub sas_ch: [bool; 3],
    pub dump: bool,
    pub sas: bool,
    pub hud_mode: String,
    pub hud_auto: bool,
    /// 'NAV' | 'TID'
    pub hsd_mode: &'static str,
    pub arm: bool,
    pub wpn: Wpn,
    pub lights: bool,
    pub pbrake: bool,
    /// the tracks in the scan this frame (unit ids, in `war.units` order)
    pub tracks: Vec<u64>,
    /// the hooked track (its unit id)
    pub hook: Option<u64>,
    pub lock: bool,
    pub lock_t: f64,
    pub tgt: Option<TTgt>,
    pub seek: Option<Seek>,
    pub seek_t: f64,
    pub gun_cd: f64,
    pub firing: bool,
    pub rwr: Vec<RwrMark>,
    pub rwr_launch: bool,
    pub cautions: Vec<&'static str>,
    pub mc_seen: Vec<&'static str>,
    pub master_caution: bool,
    pub blood: f64,
    pub red: f64,
    pub gloc: f64,
    pub shake: f64,
    pub kick: f64,
    pub eject_hold: f64,
    pub dead_t: f64,
    pub rio: Rio,
    pub alt_low: bool,
    pub alt_tone: Option<bool>,
    pub wheels: bool,
    pub shaker: f64,
    pub stall_cue: Option<&'static str>,
    pub sweep_lag: Option<f64>,
    pub agl: Option<f64>,
    pub sb_toggle: Option<bool>,
    pub eject_arm: Option<f64>,
    pub bolter_t: Option<f64>,
    pub rearm_t: Option<f64>,
    pub serviced: Option<bool>,
    pub boomed: Option<bool>,
    pub last_loss: Option<TLastLoss>,
    /// the closure's `wasGround`
    pub was_ground: bool,
    /// the closure's `trk` (insertion order) and `trkN`
    pub trk: Vec<Track>,
    pub trk_n: f64,
    /// tomcatcockpit.js `tidRange` (m)
    pub tid_range: f64,
    /// (scale1, a native option) The rounds' profile (`crate::rounds`): `Source` (the JS, the default) fires the
    /// M61A1 at 520 m/s and computes the pipper (and the CCIP) on the JS's gravity 9; `Real` fires the M56 at
    /// 1,030 m/s and computes them on the rounds' own drag and standard gravity, from the aircraft's actual velocity
    /// (so at either the game's or the real air's true speeds). The war it fires into must be on the same scale.
    pub scale: crate::rounds::Scale,
    env_mods: Option<crate::airframe::Mods>,
}

fn set_add(set: &mut Vec<&'static str>, v: &'static str) {
    if !set.contains(&v) {
        set.push(v);
    }
}
fn station(a: &Airframe, l: [f64; 3]) -> Vector3 {
    Vector3::new(l[0], l[1], l[2]).apply_quaternion(a.q).add(a.pos)
}
fn stores(a: &Airframe) -> &Vec<tomcat::Store> {
    match &a.stores {
        Stores::List(s) => s,
        _ => panic!("not a TOMCAT's stores"),
    }
}
fn stores_mut(a: &mut Airframe) -> &mut Vec<tomcat::Store> {
    match &mut a.stores {
        Stores::List(s) => s,
        _ => panic!("not a TOMCAT's stores"),
    }
}
fn part_name(id: &str) -> &'static str {
    TPARTS.iter().find(|p| p.0 == id).map(|p| p.1).unwrap_or("")
}
fn threat_sym(kind: &str) -> &'static str {
    match kind {
        "shrike" => "S",
        "reaper" => "R",
        "shahed" => "D",
        "gunship" => "G",
        "transport" => "T",
        "drone" => "D",
        "wasp" => "W",
        "osprey" => "O",
        "carrier" => "K",
        "battleship" => "L",
        _ => "U",
    }
}

impl TomcatPlay {
    /// `createTomcatPlay(ctx)` with `ctx.GRAV` (the sim: `createTomcatSim(GRAV, { fuelX: TCFG.FUEL_X, seed: 1981 })`).
    pub fn new(grav: f64) -> TomcatPlay {
        let a = tomcat::create_tomcat_sim(grav, Some(tcfg::FUEL_X), Some(1981));
        let fd = Fd::new(&a, FdOpts { gmax: Some(5.0), ..FdOpts::default() });
        TomcatPlay {
            a,
            d: TomcatDamage::new(|| 0.0),
            fd,
            cm: Dispenser::new(ale39()),
            nozzles: NOZZLES,
            active: false,
            alive: false,
            ejected: None,
            seat: 0,
            view: View::Cockpit,
            thr: 0.0,
            thr_src: ThrSrc::Kb,
            last_hw: None,
            kb: KbStick::default(),
            ctl: Ctl { pitch: 0.0, roll: 0.0, yaw: 0.0, throttle: vec![0.0, 0.0], brake_l: 0.0, brake_r: 0.0 },
            sweep: SweepControl::default(),
            ap: Afcs::default(),
            ss: crate::tomcatsys::Start::new(true),
            sas_ch: [true; 3],
            dump: false,
            sas: true,
            hud_mode: "T.O.".into(),
            hud_auto: true,
            hsd_mode: "NAV",
            arm: true,
            wpn: Wpn::Sw,
            lights: true,
            pbrake: false,
            tracks: Vec::new(),
            hook: None,
            lock: false,
            lock_t: 0.0,
            tgt: None,
            seek: None,
            seek_t: 0.0,
            gun_cd: 0.0,
            firing: false,
            rwr: Vec::new(),
            rwr_launch: false,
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
            rio: Rio { hdg: 0.0, alt: 300.0, spd: 150.0 },
            alt_low: false,
            alt_tone: None,
            wheels: false,
            shaker: 0.0,
            stall_cue: None,
            sweep_lag: None,
            agl: None,
            sb_toggle: None,
            eject_arm: None,
            bolter_t: None,
            rearm_t: None,
            serviced: None,
            boomed: None,
            last_loss: None,
            was_ground: true,
            trk: Vec::new(),
            trk_n: 0.0,
            tid_range: 4000.0,
            env_mods: None,
            scale: crate::rounds::Scale::Source,
        }
    }
    /// `P.afcs`: 'OFF' | 'ATT' | 'ALT'.
    pub fn afcs(&self) -> ApMode {
        self.ap.mode
    }
    /// `count(w)`: the stores of a weapon still on.
    pub fn count(&self, w: Wpn) -> usize {
        stores(&self.a).iter().filter(|s| s.on && s.w == w.store()).count()
    }
    fn track(&self, u: u64) -> Option<&Track> {
        self.trk.iter().find(|t| t.u == u)
    }

    // ------------------------------------------------------------------------------------------ life cycle
    fn crew_in(&mut self) {
        self.active = true;
        self.alive = true;
        self.ejected = None;
        self.seat = 0;
        self.thr = 0.0;
        self.thr_src = ThrSrc::Kb;
        self.blood = 0.0;
        self.red = 0.0;
        self.gloc = 0.0;
        self.dead_t = 0.0;
        self.eject_hold = 0.0;
        self.hook = None;
        self.lock = false;
        self.tgt = None;
        self.sas = true;
        self.hud_mode = "T.O.".into();
        self.hud_auto = true;
        self.arm = true;
        self.wpn = Wpn::Sw;
    }
    fn spot(&mut self, w: &mut dyn PlayWorld) -> String {
        if let Some(how) = w.deck_spot(&mut self.a, "TOMCAT") {
            return how;
        }
        let mods = self.env_mods.clone();
        let ok = with_env(&*w, mods, |env| self.a.attach_cat(env));
        if ok { "cat".into() } else { String::new() }
    }
    /// `P.launch()`: a fresh Tomcat on cat 1, engines turning, tanks from the fleet's stores, the 1980 CAP fit.
    pub fn launch(&mut self, w: &mut dyn PlayWorld) -> bool {
        self.d.reset();
        self.cm.reset();
        self.a.stores = Stores::List(tomcat::loadout("cap"));
        self.a.gun = tomcat::GUN_MAX;
        self.a.dead = None;
        self.a.fuel = min(tomcat::FUEL_MAX, max(tomcat::FUEL_MAX * 0.35, w.take_fuel(100.0) * KG_PER_UNIT));
        for e in &mut self.a.eng {
            e.run = true;
            e.n = 0.68;
            e.egt = 430.0;
            e.stalled = Some(false);
        }
        {
            let tc = self.a.tc.as_mut().unwrap();
            tc.sweep = 20.0;
            tc.sweep_mode = SweepMode::Auto;
            tc.sweep_cmd = 20.0;
        }
        self.a.trim = Some(0.02);
        self.a.cas = true;
        let how = self.spot(w);
        if how.is_empty() {
            return false;
        }
        self.a.flap_sel = 2;
        for e in &mut self.a.eng {
            e.run = true;
            e.n = 0.68;
            e.egt = 430.0;
        }
        self.crew_in();
        self.sweep = SweepControl::default();
        self.ap = Afcs::default();
        start_set(&mut self.ss, true);
        self.sas_ch = [true; 3];
        self.dump = false;
        self.a.nz_max = 1.0;
        self.a.nz_min = 1.0;
        self.mc_seen.clear();
        self.serviced = Some(true);
        if how == "cat" {
            w.say("TOMCAT ON CAT 1  -  THROTTLES TO MIL (OR ZONE 5) FOR THE SHOT", 3.0);
        } else {
            let s = w.deck_status(&self.a);
            w.say(&format!("TOMCAT SPOTTED  -  {s}  ·  8 AGAIN: PRIORITY"), 3.0);
        }
        true
    }
    /// A host convenience, not in tomcatplay.js: the crew in the jet on the ground or in the air (the fields
    /// `launch()` sets; `running` false = a cold jet, `shutdown()`), as the golden exporter's flights place it.
    #[allow(clippy::too_many_arguments)]
    pub fn place(&mut self, x: f64, gy: f64, z: f64, yaw: f64, running: bool, airborne: bool, speed: f64, alt: f64) {
        self.a.reset(x, gy, z, yaw, running, airborne, speed, alt);
        self.d.reset();
        self.cm.reset();
        self.a.stores = Stores::List(tomcat::loadout("cap"));
        self.a.gun = tomcat::GUN_MAX;
        self.a.dead = None;
        self.a.fuel = tomcat::FUEL_MAX;
        if running {
            for e in &mut self.a.eng {
                e.stalled = Some(false);
            }
        }
        self.crew_in();
        if !running {
            self.shutdown();
        }
        self.a.nz_max = 1.0;
        self.a.nz_min = 1.0;
        self.mc_seen.clear();
        self.serviced = Some(true);
    }
    /// `P.stow()`.
    pub fn stow(&mut self) {
        self.active = false;
        self.alive = false;
        self.a.cat = None;
    }
    /// `P.respot()`.
    pub fn respot(&mut self, w: &mut dyn PlayWorld) {
        let how = self.spot(w);
        if how.is_empty() {
            return;
        }
        if how != "cat" {
            let s = w.deck_status(&self.a);
            if how == "bump" {
                w.say(&format!("PRIORITY  -  NEXT FOR CAT 1  ·  {s}"), 2.5);
            } else {
                w.say(&format!("SPOTTED  -  {s}"), 2.5);
            }
            return;
        }
        self.a.flap_sel = 2;
        self.ss.thr_off = [false, false];
        self.ss.crank = Crank::Off;
        self.ss.auto = None;
        for e in &mut self.a.eng {
            if !e.run {
                e.start = 0.01;
            }
        }
        w.say("SPOTTED ON CAT 1  -  MIL POWER FOR THE SHOT", 2.5);
    }
    /// `P.shutdown()`: the crew climbs out, cold.
    pub fn shutdown(&mut self) {
        start_set(&mut self.ss, false);
        self.dump = false;
        for e in &mut self.a.eng {
            e.run = false;
            e.start = 0.0;
            e.stalled = Some(false);
        }
    }
    /// `P.stoppedOnDeck()`.
    pub fn stopped_on_deck(&self, w: &dyn PlayWorld) -> bool {
        self.alive
            && self.ejected.is_none()
            && self.a.on_ground
            && self.a.wire.is_none()
            && self.a.cat.is_none()
            && self.rel_speed(w) < 0.6
            && w.on_carrier(self.a.pos.x, self.a.pos.z)
    }
    fn rel_speed(&self, w: &dyn PlayWorld) -> f64 {
        let sv = w.surf_vel(self.a.pos.x, self.a.pos.z);
        m::hypot2(self.a.vel.x - sv.map_or(0.0, |s| s.vx), self.a.vel.z - sv.map_or(0.0, |s| s.vz))
    }
    fn lose(&mut self, w: &mut dyn PlayWorld, why: &str, now: f64) {
        if !self.alive {
            return;
        }
        self.alive = false;
        self.dead_t = 3.0;
        let a = &self.a;
        let r1 = |v: f64| to_fixed_num(v, 1);
        self.last_loss = Some(TLastLoss {
            why: why.into(),
            dead: a.dead,
            pos: [r1(a.pos.x), r1(a.pos.y), r1(a.pos.z)],
            vel: [r1(a.vel.x), r1(a.vel.y), r1(a.vel.z)],
            att: a.attitude(),
            t: now,
        });
        let gy = w.ground_y(a.pos.x, a.pos.z);
        let fire = if w.water_at(a.pos.x, a.pos.z) { 0.0 } else { 90.0 };
        w.fx("explode", &[a.pos.x, max(a.pos.y, gy), a.pos.z, 3.4, fire, 26.0, f64::from(0xa9afb4), 3.5]);
        if self.ejected.is_none() {
            w.say(why, 2.5);
            w.on_lost(why, false);
        }
    }
    /// `P.hurt(amount, why)`.
    pub fn hurt(&mut self, w: &mut dyn PlayWorld, amount: f64, why: &str, now: f64) {
        if !self.alive || self.ejected.is_some() {
            return;
        }
        let part = self.d.hit_with(amount * 0.8, None, &mut || w.rnd());
        let name = part_name(part);
        self.kick = 0.6;
        let msg = if self.d.fire[0] && part == "engL" {
            "LEFT ENGINE FIRE  -  PUSH THE L FIRE LIGHT".to_string()
        } else if self.d.fire[1] && part == "engR" {
            "RIGHT ENGINE FIRE  -  PUSH THE R FIRE LIGHT".to_string()
        } else {
            format!("{why}  -  {name} HIT")
        };
        w.say(&msg, 2.0);
        if self.d.hp("airframe") <= 0.0 {
            self.lose(w, "THE TOMCAT BROKE UP", now);
        }
    }
    /// Ejection: the canopy goes, then the RIO, then the pilot 0.4 s later (the F-14's command sequence).
    fn eject(&mut self, w: &mut dyn PlayWorld) {
        if self.ejected.is_some() || !self.alive {
            return;
        }
        let up = self.a.up();
        let seat = |i: usize| SeatOut {
            pos: self.a.world_point(SEATS[i]),
            vel: self.a.vel.add_scaled_vector(up, 26.0),
            t: -(if i != 0 { 0.0 } else { 0.4 }),
            landed: -1.0,
            out: false,
        };
        self.ejected = Some(TEjected { t: 0.0, done: false, seats: [seat(0), seat(1)] });
        self.a.canopy = 1.0;
        w.say("EJECT  EJECT  EJECT", 2.5);
        self.view = View::Chase;
        w.on_eject();
    }

    // ------------------------------------------------------------------------------------------ input
    fn read_controls(&mut self, dt: f64, inp: &TomcatInput) {
        let st = &inp.hotas;
        let k = &inp.keys;
        let kbx = (if k.right { 1.0 } else { 0.0 }) - (if k.left { 1.0 } else { 0.0 });
        let kby = (if k.back { 1.0 } else { 0.0 }) - (if k.fwd { 1.0 } else { 0.0 });
        let kbz = (if k.rud_r { 1.0 } else { 0.0 }) - (if k.rud_l { 1.0 } else { 0.0 });
        let ramp = |cur: f64, tgt: f64, r: f64| cur + clamp(tgt - cur, -r * dt, r * dt);
        // the hand on a mechanical stick feels the g and stops pulling past ~6.5 g
        self.kb.roll = ramp(self.kb.roll, kbx, if kbx != 0.0 { 3.0 } else { 6.0 });
        let feel = if kby > 0.0 && self.a.nz > 6.5 && self.kb.pitch > 0.0 { self.kb.pitch } else { kby };
        self.kb.pitch = ramp(self.kb.pitch, feel, if kby != 0.0 { 1.6 } else { 6.0 });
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
        self.throttle_in(dt, inp);
        let a = st.actions.unwrap_or_default();
        let wb = if k.wheelbrake || a.wheelbrake || self.pbrake { 1.0 } else { 0.0 };
        let c = &mut self.ctl;
        c.brake_l = max(crate::or0(st.brake_l), wb);
        c.brake_r = max(crate::or0(st.brake_r), wb);
        if self.gloc > 0.0 {
            c.pitch = 0.0;
            c.roll = 0.0;
            c.yaw = 0.0;
        }
    }
    /// `throttleIn(dt, st)`: whichever moved last, the HOTAS lever or the keys.
    fn throttle_in(&mut self, dt: f64, inp: &TomcatInput) {
        let (up, dn) = (inp.keys.thr_up, inp.keys.thr_dn);
        if up || dn {
            self.thr_src = ThrSrc::Kb;
            self.thr =
                clamp(self.thr + ((if up { 1.0 } else { 0.0 }) - (if dn { 1.0 } else { 0.0 })) * 0.5 * dt, 0.0, 1.0);
        }
        if let Some(th) = inp.hotas.throttle {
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
        for k in 0..2 {
            self.ctl.throttle[k] = if self.a.eng[k].run && !self.ss.thr_off[k] { self.thr } else { 0.0 };
        }
    }
    fn buttons(&mut self, w: &mut dyn PlayWorld, inp: &TomcatInput) {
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
        if pr.missile || pr.pickle {
            self.cmd(w, "missile");
        }
        if pr.bomb {
            self.cmd(w, "nexttrk");
        }
        if pr.view {
            w.toggle_view();
        }
        if pr.sweepauto {
            self.cmd(w, "sweepAuto");
        }
        if pr.flare {
            self.cmd(w, "flare");
        }
        if pr.chaff {
            self.cmd(w, "chaff");
        }
        let ab = inp.hotas.actions.unwrap_or_default().airbrake;
        self.a.brake_cmd = if self.sb_toggle == Some(true) || ab { 1.0 } else { 0.0 };
    }
    /// `P.key(code)`: the keyboard while flying it (the RIO's seat has its own keys); true if the key was used.
    pub fn key(&mut self, w: &mut dyn PlayWorld, code: &str) -> bool {
        if self.seat == 1 {
            let r = match code {
                "Insert" => Some("flare"),
                "Delete" => Some("chaff"),
                "KeyB" | "KeyE" => Some("nexttrk"),
                "KeyQ" => Some("prevtrk"),
                "KeyL" => Some("stt"),
                "KeyR" | "Enter" => Some("rio:launch"),
                "KeyC" => Some("wpn"),
                "Equal" => Some("rio:rng+"),
                "Minus" => Some("rio:rng-"),
                "Comma" => Some("arm"),
                _ => None,
            };
            if let Some(r) = r {
                self.cmd(w, r);
                return true;
            }
            return [
                "KeyG",
                "KeyH",
                "KeyO",
                "KeyU",
                "KeyN",
                "KeyI",
                "Backquote",
                "Semicolon",
                "Quote",
                "Digit9",
                "Digit0",
            ]
            .contains(&code);
        }
        let id = match code {
            "Insert" => Some("flare"),
            "Delete" => Some("chaff"),
            "KeyG" => Some("gear"),
            "KeyH" => Some("hook"),
            "KeyL" => Some("flaps"),
            "KeyO" => Some("airbrake"),
            "KeyU" => Some("canopy"),
            "KeyN" => Some("lights"),
            "KeyI" => Some("engines"),
            "KeyR" | "Enter" => Some("missile"),
            "KeyC" => Some("wpn"),
            "KeyB" => Some("nexttrk"),
            "Comma" => Some("arm"),
            "Backquote" => Some("afcsCycle"),
            "Digit0" => Some("sweepAuto"),
            "Digit9" => Some("emer"),
            _ => None,
        };
        if let Some(id) = id {
            self.cmd(w, id);
            return true;
        }
        ["Minus", "Equal", "Semicolon", "Quote"].contains(&code) // held: sweep, trim (read every frame)
    }
    /// `P.click(id)`: a cockpit control clicked.
    pub fn click(&mut self, w: &mut dyn PlayWorld, id: &str) {
        self.cmd(w, id);
    }
    /// `P.cmd(id)`: a command from a key, a HOTAS button or a cockpit control.
    pub fn cmd(&mut self, w: &mut dyn PlayWorld, id: &str) {
        if !self.alive || self.ejected.is_some() {
            return;
        }
        // cockpit.press(id): the TID range is the cockpit's (doubled / halved by the RIO's range keys)
        if id == "rio:rng+" {
            self.tid_range = min(16000.0, self.tid_range * 2.0);
        }
        if id == "rio:rng-" {
            self.tid_range = max(1000.0, self.tid_range / 2.0);
        }
        let truthy = crate::truthy;
        match id {
            "gear" => {
                let a = &mut self.a;
                if a.on_ground && truthy(a.gear_cmd) {
                    w.say("WEIGHT ON WHEELS  -  GEAR LOCKED DOWN", 1.4);
                    return;
                }
                if !self.d.mods().mods.gear_ok {
                    w.say("GEAR WILL NOT EXTEND  -  DAMAGED", 1.6);
                    a.gear_cmd = 0.0;
                    return;
                }
                a.gear_cmd = if truthy(a.gear_cmd) { 0.0 } else { 1.0 };
                w.say(if truthy(a.gear_cmd) { "GEAR DOWN" } else { "GEAR UP" }, 1.0);
            }
            "hook" => {
                let a = &mut self.a;
                a.hook_cmd = if truthy(a.hook_cmd) { 0.0 } else { 1.0 };
                if truthy(a.hook_cmd) && !self.d.mods().mods.hook_ok {
                    w.say("HOOK DAMAGED", 1.4);
                } else {
                    w.say(if truthy(a.hook_cmd) { "HOOK DOWN" } else { "HOOK UP" }, 1.0);
                }
            }
            "flaps" => {
                let a = &mut self.a;
                a.flap_sel = if a.flap_sel != 0 { 0 } else { 2 };
                let sweep = a.tc.as_ref().unwrap().sweep;
                w.say(
                    if a.flap_sel != 0 {
                        if sweep > 21.0 { "FLAPS DN  -  WINGS COMING FORWARD" } else { "FLAPS DN" }
                    } else {
                        "FLAPS UP"
                    },
                    1.0,
                );
            }
            "airbrake" => {
                let on = self.sb_toggle != Some(true);
                self.sb_toggle = Some(on);
                w.say(if on { "SPEED BRAKES OUT" } else { "SPEED BRAKES IN" }, 1.0);
            }
            "canopy" => {
                let a = &mut self.a;
                if !a.on_ground && !truthy(a.canopy_cmd) {
                    w.say("CANOPY STAYS SHUT IN FLIGHT", 1.2);
                    return;
                }
                a.canopy_cmd = if truthy(a.canopy_cmd) { 0.0 } else { 1.0 };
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
                // I: both throttles OFF, or the whole start on the switches (startAuto)
                if self.a.eng.iter().any(|e| e.run) || self.ss.auto.is_some() {
                    self.ss.auto = None;
                    self.ss.crank = Crank::Off;
                    self.ss.thr_off = [true, true];
                    w.say("BOTH THROTTLES OFF  -  ENGINES WINDING DOWN", 1.6);
                    return;
                }
                if !self.d.mods().mods.eng.iter().any(|&h| h > 0.05) || self.a.fuel <= 0.0 {
                    w.say("NO START  -  ENGINES DAMAGED OR NO FUEL", 2.0);
                    return;
                }
                start_auto(&mut self.ss, &self.a);
                w.say("ENGINE START  -  RIGHT ENGINE FIRST: CRANK R, THROTTLE IDLE AT 20%, THEN THE LEFT", 2.5);
            }
            "crankL" | "crankR" | "thrL" | "thrR" | "genL" | "genR" => {
                let msg = start_press(&mut self.ss, &self.a, id);
                if !msg.is_empty() {
                    w.say(&msg, 2.0);
                }
            }
            "dump" => {
                self.dump = !self.dump;
                w.say(
                    if self.dump {
                        "FUEL DUMP ON  -  1,500 LB / MIN FROM THE TAIL (STOPS AT 4,000 LB)"
                    } else {
                        "FUEL DUMP OFF"
                    },
                    1.8,
                );
            }
            "fireL" | "fireR" => {
                let r = self.d.extinguish(if id == "fireL" { 0 } else { 1 });
                w.say(if r == "FIRE OUT" { "FIRE EXTINGUISHED" } else { r }, 1.5);
            }
            "arm" => {
                self.arm = !self.arm;
                w.say(if self.arm { "MASTER ARM ON" } else { "MASTER ARM OFF" }, 1.0);
            }
            "sas" => {
                let on = !self.sas_ch.iter().all(|&b| b);
                self.sas_ch = [on, on, on];
                self.set_sas();
                w.say(if on { "STAB AUG ON  -  PITCH ROLL YAW" } else { "STAB AUG OFF  -  NO DAMPERS" }, 1.6);
            }
            "sasP" | "sasR" | "sasY" => {
                let i = match id {
                    "sasP" => 0,
                    "sasR" => 1,
                    _ => 2,
                };
                self.sas_ch[i] = !self.sas_ch[i];
                self.set_sas();
                w.say(
                    &format!(
                        "{} STAB AUG {}{}",
                        ["PITCH", "ROLL", "YAW"][i],
                        if self.sas_ch[i] { "ON" } else { "OFF" },
                        if self.sas { "" } else { "  -  ALL THREE FOR THE DAMPERS AND THE AUTOPILOT" }
                    ),
                    1.6,
                );
            }
            "afcs" | "afcsCycle" => {
                let next = if id == "afcs" {
                    if self.ap.mode == ApMode::Off { ApMode::Att } else { ApMode::Off }
                } else {
                    match self.ap.mode {
                        ApMode::Off => ApMode::Att,
                        ApMode::Att => ApMode::Alt,
                        ApMode::Alt => ApMode::Off,
                    }
                };
                self.set_afcs(w, next);
            }
            "alt" => {
                let m = if self.ap.mode == ApMode::Alt { ApMode::Att } else { ApMode::Alt };
                self.set_afcs(w, m);
            }
            "mc" => {
                self.master_caution = false;
                for c in self.cautions.clone() {
                    set_add(&mut self.mc_seen, c);
                }
            }
            "jett" => {
                let mut n = 0;
                for s in stores_mut(&mut self.a).iter_mut() {
                    if s.on && s.w != "aim9" {
                        s.on = false;
                        n += 1;
                    }
                }
                w.say(
                    if n > 0 { "ACM JETTISON  -  PHOENIX AND SPARROW STATIONS CLEAN" } else { "NOTHING TO JETTISON" },
                    1.6,
                );
            }
            "eject" => {
                if self.eject_arm.is_some_and(|a| a > 0.0) {
                    self.eject(w);
                } else {
                    self.eject_arm = Some(1.2);
                    w.say("EJECT  -  PULL AGAIN", 1.2);
                }
            }
            "wpn" | "rio:wpn" => {
                let l: &[Wpn] =
                    if id == "rio:wpn" { &[Wpn::Ph, Wpn::Sp, Wpn::Sw] } else { &[Wpn::Sw, Wpn::Sp, Wpn::Ph, Wpn::Gun] };
                let i = l.iter().position(|&x| x == self.wpn).map_or(-1, |i| i as i64);
                self.wpn = l[((i + 1) % l.len() as i64) as usize];
                if self.hud_auto && self.seat == 0 && !self.a.on_ground {
                    self.hud_mode = "A/A".into();
                }
                let tail = if self.wpn == Wpn::Gun {
                    format!("  {} RDS", js_num_str(self.a.gun * 5.0))
                } else {
                    format!("  {} LEFT", self.count(self.wpn))
                };
                w.say(&format!("{}{tail}", self.wpn.name()), 1.1);
            }
            "missile" => {
                if self.hud_mode != "A/A" {
                    self.hud_mode = "A/A".into();
                    self.hud_auto = true;
                    if self.wpn == Wpn::Gun {
                        self.wpn = Wpn::Sw;
                    }
                    w.say(&format!("A/A  -  {}", self.wpn.name()), 1.0);
                } else {
                    self.fire_missile(w);
                }
            }
            "rio:launch" => {
                if self.wpn == Wpn::Gun || self.wpn == Wpn::Sw {
                    self.wpn = Wpn::Ph;
                }
                self.fire_missile(w);
            }
            "nexttrk" | "prevtrk" | "rio:next" => self.cycle_track(w, if id == "prevtrk" { -1 } else { 1 }),
            "stt" | "rio:stt" => {
                if self.lock {
                    self.lock = false;
                    w.say("BREAK LOCK  -  TWS", 1.0);
                } else if let Some(t) = self.hook.and_then(|u| self.track(u)).filter(|t| t.range < 3200.0) {
                    let n = pad0(t.n, 2);
                    self.lock = true;
                    w.say(&format!("STT  -  TRACK {n} LOCKED"), 1.2);
                } else {
                    w.say("NO TRACK HOOKED IN STT RANGE", 1.2);
                }
            }
            "emerFwd" | "emerAft" => {
                if self.sweep.mode != SwMode::Emer && self.sweep.mode != SwMode::Over {
                    w.say("EMERGENCY SWEEP HANDLE  -  RAISE THE GUARD FIRST (CLICK THE HANDLE OR 9)", 1.8);
                    return;
                }
                sweep_press(&mut self.sweep, &self.a, if id == "emerFwd" { "fwd" } else { "aft" });
                let h = self.sweep.handle;
                w.say(
                    &format!(
                        "EMERGENCY SWEEP HANDLE  {}°{}",
                        js_num_str(m::round(h)),
                        if h > 68.5 { "  -  OVERSWEEP" } else { "" }
                    ),
                    1.2,
                );
            }
            "sweepAuto" | "sweepFwd" | "sweepAft" | "emer" => {
                let k = match id {
                    "sweepAuto" => "auto",
                    "sweepFwd" => "fwd",
                    "sweepAft" => "aft",
                    _ => "emer",
                };
                let msg = sweep_press(&mut self.sweep, &self.a, k);
                if !msg.is_empty() {
                    w.say(&msg, 2.0);
                }
            }
            _ if id.starts_with("hud:") => {
                self.hud_mode = id[4..].to_string();
                self.hud_auto = false;
            }
            "flare" | "chaff" => {
                self.cm.press(CmKind::parse(id).unwrap(), &mut |t, s| w.say(t, s));
            }
            "hsdmode" => self.hsd_mode = if self.hsd_mode == "NAV" { "TID" } else { "NAV" },
            "rio:rng+" | "rio:rng-" => {
                w.say(&format!("TID {} NM", to_fixed(self.tid_range / 1852.0, 1)), 0.8);
            }
            _ => {}
        }
    }
    /// The stability augmentation: three channel switches; the sim has one SAS (all three on) or DIRECT.
    fn set_sas(&mut self) {
        self.sas = self.sas_ch.iter().all(|&b| b);
        if !self.sas {
            afcs_engage(&mut self.ap, &self.a, ApMode::Off, true);
        }
    }
    fn set_afcs(&mut self, w: &mut dyn PlayWorld, mode: ApMode) {
        let why = afcs_engage(&mut self.ap, &self.a, mode, self.sas && self.d.mods().sas_ok);
        if !why.is_empty() {
            w.say(why, 1.6);
            return;
        }
        self.fd.gi = 0.0;
        let msg = match mode {
            ApMode::Off => "AUTOPILOT OFF".to_string(),
            ApMode::Att => "AUTOPILOT  -  ATTITUDE HOLD (STICK STEERING)".to_string(),
            ApMode::Alt => {
                format!("AUTOPILOT  -  ALTITUDE HOLD {} FT", js_num_str(m::round(self.a.pos.y * FT / 100.0) * 100.0))
            }
        };
        w.say(&msg, 1.6);
    }

    // ------------------------------------------------------------------------------------------ sweep, trim, AFCS, RIO
    fn sweep_ctl(&mut self, dt: f64, inp: &TomcatInput) {
        let a = inp.hotas.actions.unwrap_or_default();
        let fwd = (self.seat == 0 && inp.keys.sweep_fwd) || a.sweepfwd;
        let aft = (self.seat == 0 && inp.keys.sweep_aft) || a.sweepaft;
        sweep_step(&mut self.sweep, &mut self.a, fwd, aft, dt, self.d.mods().cadc_ok);
    }
    fn trim_ctl(&mut self, dt: f64, inp: &TomcatInput) {
        // the stick hat trims when it is not the look hat
        let hat =
            if inp.hotas.actions.is_some_and(|a| a.lookhat == Some(false)) { crate::or0(inp.hotas.hat_y) } else { 0.0 };
        let t = (if inp.keys.trim_up { 1.0 } else { 0.0 }) - (if inp.keys.trim_dn { 1.0 } else { 0.0 }) - hat;
        if crate::truthy(t) {
            self.a.trim = Some(clamp(crate::or0(self.a.trim) + t * 0.025 * dt, -0.12, 0.14));
        }
    }
    fn afcs_apply(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        let sas_ok = self.sas && self.d.mods().sas_ok;
        if afcs_step(&mut self.ap, &mut self.a, &mut self.fd, &mut self.ctl, dt, sas_ok) == "drop" {
            w.say("AUTOPILOT DISENGAGED", 1.4);
        }
    }
    /// The RIO's seat: the pilot (AI) flies the heading, altitude and speed the RIO asks for.
    fn rio_pilot(&mut self, w: &dyn PlayWorld, dt: f64, inp: &TomcatInput) {
        if self.a.on_ground || self.a.cat.is_some() {
            self.ctl.pitch = 0.0;
            self.ctl.roll = 0.0;
            self.ctl.yaw = 0.0;
            self.throttle_in(dt, inp);
            return;
        }
        let k = &inp.keys;
        let kx = (if k.right { 1.0 } else { 0.0 }) - (if k.left { 1.0 } else { 0.0 });
        let ky = (if k.fwd { 1.0 } else { 0.0 }) - (if k.back { 1.0 } else { 0.0 });
        let (su, sd) = (k.spd_up, k.spd_dn);
        let r = &mut self.rio;
        r.hdg = wrap(r.hdg + kx * 0.35 * dt);
        r.alt = clamp(r.alt + ky * 40.0 * dt, 80.0, 3000.0);
        r.spd = clamp(r.spd + ((if su { 1.0 } else { 0.0 }) - (if sd { 1.0 } else { 0.0 })) * 25.0 * dt, 160.0, 600.0);
        let a = &self.a;
        let agl = a.pos.y - w.ground_y(a.pos.x, a.pos.z);
        let gam = clamp((r.alt - a.pos.y) * 0.004, if agl < 120.0 { 0.12 } else { -0.2 }, 0.3);
        let r = self.rio;
        self.fd.steer(
            &mut self.a,
            Fd::dir_hdg(r.hdg, gam),
            dt,
            SteerOpts {
                gmax: Some(4.0),
                k: 1.2,
                eas: Some(r.spd / KT * 1.0),
                ab: r.spd > 330.0,
                ..SteerOpts::default()
            },
        );
        let f = &self.fd.ctl;
        let c = &mut self.ctl;
        c.pitch = f.pitch;
        c.roll = f.roll;
        c.yaw = f.yaw;
        self.thr = f.throttle[0];
        c.throttle[0] = if self.a.eng[0].run { f.throttle[0] } else { 0.0 };
        c.throttle[1] = if self.a.eng[1].run { f.throttle[1] } else { 0.0 };
        c.brake_l = 0.0;
        c.brake_r = 0.0;
    }
    /// `P.setSeat(i)`: 0 the pilot, 1 the RIO.
    pub fn set_seat(&mut self, w: &mut dyn PlayWorld, i: usize) -> bool {
        if !self.alive || self.ejected.is_some() {
            return false;
        }
        self.seat = i;
        if i == 1 {
            let a = &self.a;
            self.rio.hdg = a.heading();
            self.rio.alt = max(a.pos.y, w.ground_y(a.pos.x, a.pos.z) + 150.0);
            self.rio.spd = clamp(a.eas * KT, 250.0, 450.0);
            self.fd.reset();
            self.fd.ti = self.thr;
            self.fd.thr = self.thr;
            w.say(
                "RIO  -  AWG-9: B / Q / E HOOK, L LOCK, R LAUNCH, C WEAPON, - / = RANGE  ·  A D W S STEER THE PILOT",
                3.5,
            );
        } else {
            self.kb = KbStick::default();
            w.say("PILOT", 1.0);
        }
        true
    }

    // ------------------------------------------------------------------------------------------ weapons
    fn can_release(&self, w: &mut dyn PlayWorld) -> bool {
        if !self.arm {
            w.say("MASTER ARM OFF", 1.0);
            return false;
        }
        if self.a.on_ground {
            w.say("WEIGHT ON WHEELS  -  WEAPONS INHIBITED", 1.0);
            return false;
        }
        true
    }
    fn fire_missile(&mut self, w: &mut dyn PlayWorld) {
        if !self.can_release(w) {
            return;
        }
        let wp = if self.wpn == Wpn::Gun { Wpn::Sw } else { self.wpn };
        let Some(si) = stores(&self.a).iter().position(|s| s.on && s.w == wp.store()) else {
            let n = match wp {
                Wpn::Sw => "SIDEWINDERS",
                Wpn::Sp => "SPARROWS",
                _ => "PHOENIX",
            };
            w.say(&format!("NO {n} LEFT"), 1.2);
            return;
        };
        let (tgt, call) = match wp {
            Wpn::Sw => {
                let t = self.seek.filter(|s| s.locked).map(|s| s.u);
                (t, if t.is_some() { "FOX TWO".to_string() } else { "FOX TWO  -  NO TONE, BORESIGHT".into() })
            }
            Wpn::Sp => {
                let t = if self.lock { self.hook } else { None };
                (t, if t.is_some() { "FOX ONE".to_string() } else { "FOX ONE  -  NO LOCK, IT WILL NOT GUIDE".into() })
            }
            _ => match self.hook {
                Some(u) => {
                    let n = pad0(self.track(u).map_or(0.0, |t| t.n), 2);
                    (Some(u), format!("FOX THREE  -  TRACK {n}"))
                }
                None => (None, "FOX THREE  -  NO TRACK, BORESIGHT".to_string()),
            },
        };
        let st = {
            let s = &mut stores_mut(&mut self.a)[si];
            s.on = false;
            s.st.clone()
        };
        let p = station(&self.a, tomcat::station(&st).expect("station"));
        let mut v = self.a.forward().multiply_scalar(if wp == Wpn::Ph { 22.0 } else { 15.0 }).add(self.a.vel);
        if wp != Wpn::Sw {
            v = v.add_scaled_vector(self.a.up(), -4.0); // dropped off the pylon / ejected from the tunnel
        }
        w.fire_missile(p, v, tgt);
        w.fx("flash", &[p.x, p.y, p.z, 0.5]);
        w.say(&call, 1.4);
    }
    fn gun(&mut self, w: &mut dyn PlayWorld, dt: f64, held: bool) {
        self.gun_cd -= dt;
        self.firing = false;
        if !held || self.a.gun <= 0.0 || !self.arm || self.a.on_ground || self.seat != 0 {
            self.gun_cd = max(self.gun_cd, 0.0);
            return;
        }
        self.firing = true;
        let gun = tomcat::station("gun").unwrap();
        while self.gun_cd <= 0.0 {
            self.gun_cd += 0.05;
            self.a.gun -= 1.0; // the M61A1: ~100 rounds/s high rate (tracer bursts of 5)
            let p = station(&self.a, gun);
            let f = self.a.forward();
            let vx = f.x + rnd2(w, -0.004, 0.004);
            let vy = f.y + rnd2(w, -0.004, 0.004);
            let vz = f.z + rnd2(w, -0.004, 0.004);
            let v = if self.scale.real() {
                crate::rounds::launch(
                    crate::rounds::spec(crate::rounds::Ball::M56),
                    Vector3::new(vx, vy, vz),
                    self.a.vel,
                )
            } else {
                Vector3::new(vx, vy, vz).multiply_scalar(520.0).add(self.a.vel)
            };
            w.fire_jet_gun(p, v);
            if w.rnd() < 0.5 {
                w.fx("flash", &[p.x, p.y, p.z, 0.25]);
            }
            if self.a.gun <= 0.0 {
                w.say("GUN EMPTY", 1.2);
                break;
            }
        }
    }
    /// The AWG-9 at game level: hostile aircraft and ships in the scan volume become numbered tracks; the hooked track
    /// is the one the HUD and the missiles use; STT locks it. The Sidewinder's seeker locks a heat source inside 12 deg.
    fn radar(&mut self, w: &mut dyn PlayWorld, dt: f64, now: f64) {
        self.tracks.clear();
        let iq = self.a.q.invert();
        let on = self.d.mods().avionics > 0.15;
        let mut seek_best: Option<(u64, f64)> = None;
        let mut seek_a = 0.21;
        for u in w.units() {
            if u.side != 2 || u.dead || u.dying || u.gone || u.sinking {
                continue;
            }
            let v = u.p.sub(self.a.pos);
            let r = v.length();
            if r > tcfg::RADAR_R || !on {
                continue;
            }
            let wv = v.apply_quaternion(iq);
            let az = m::atan2(wv.x, -wv.z);
            let el = m::atan2(wv.y, m::hypot2(wv.x, wv.z));
            if az.abs() > tcfg::radar_az() || el.abs() > tcfg::radar_el() {
                continue;
            }
            let ti = match self.trk.iter().position(|t| t.u == u.id) {
                Some(i) => i,
                None => {
                    self.trk_n = self.trk_n % 99.0 + 1.0;
                    self.trk.push(Track {
                        u: u.id,
                        n: self.trk_n,
                        vrel_hdg: 0.0,
                        vrel_spd: 0.0,
                        range: 0.0,
                        az: 0.0,
                        el: 0.0,
                        brg: 0.0,
                        ship: false,
                        alt: String::new(),
                        name: String::new(),
                        hooked: false,
                        locked: false,
                        seen: 0.0,
                    });
                    self.trk.len() - 1
                }
            };
            let name = match &u.name {
                Some(n) if !n.is_empty() => n.as_str(),
                _ if !u.kind.is_empty() => u.kind.as_str(),
                _ => "BANDIT",
            };
            let t = &mut self.trk[ti];
            t.range = r;
            t.az = az;
            t.el = el;
            t.brg = m::atan2(v.x, -v.z);
            t.ship = u.dims;
            t.alt = if u.dims { "--".into() } else { pad0(m::round(u.p.y * FT / 100.0), 3) };
            t.name = name.to_uppercase().chars().take(12).collect();
            t.hooked = false;
            t.locked = false;
            t.seen = now;
            if let Some(uv) = u.v {
                t.vrel_hdg = m::atan2(uv.x, -uv.z);
                t.vrel_spd = m::hypot2(uv.x, uv.z);
            }
            self.tracks.push(u.id);
            let off = m::acos(clamp(-wv.z / r, -1.0, 1.0));
            if !u.dims && off < seek_a && r < Wpn::Sw.rng()[1] + 100.0 {
                seek_a = off;
                seek_best = Some((u.id, off));
            }
        }
        let tracks = &self.tracks;
        self.trk.retain(|t| tracks.contains(&t.u) || !(now - t.seen > 8000.0));
        // the hook: kept while tracked; in A/A with nothing hooked, the RIO hooks the air track nearest the nose
        if let Some(h) = self.hook
            && !self.tracks.contains(&h)
        {
            if self.lock {
                w.say("LOCK BROKEN", 1.0);
            }
            self.hook = None;
            self.lock = false;
        }
        if self.hook.is_none() && self.hud_mode == "A/A" {
            let mut best = None;
            let mut bo = 9.0;
            for &u in &self.tracks {
                let t = self.track(u).unwrap();
                if t.ship {
                    continue;
                }
                let o = m::hypot2(t.az, t.el);
                if o < bo {
                    bo = o;
                    best = Some(u);
                }
            }
            self.hook = best;
        }
        if let Some(h) = self.hook {
            let lock = self.lock;
            let ti = self.trk.iter().position(|t| t.u == h).unwrap();
            self.trk[ti].hooked = true;
            self.trk[ti].locked = lock;
            if lock && self.trk[ti].range > 3400.0 {
                self.lock = false;
                w.say("LOCK BROKEN  -  OUT OF RANGE", 1.0);
            }
        }
        // the Sidewinder seeker (pilot's A/A, SW selected)
        let sw_on = self.hud_mode == "A/A" && self.wpn == Wpn::Sw && self.count(Wpn::Sw) > 0 && self.arm;
        match seek_best {
            Some((u, off)) if sw_on => {
                self.seek_t = if self.seek.is_some_and(|s| s.u == u) { self.seek_t + dt } else { 0.0 };
                self.seek = Some(Seek { u, off, locked: self.seek_t > 0.6 && off < 0.21 });
            }
            _ => {
                self.seek = None;
                self.seek_t = 0.0;
            }
        }
        // what the HUD shows: the hooked track (or the seeker's), and the in-range cue for the selected weapon
        let h: Option<(u64, f64, String)> = match self.hook {
            Some(u) => {
                let t = self.track(u).unwrap();
                Some((u, t.range, t.name.clone()))
            }
            None => self.seek.map(|s| {
                let p = w.units().iter().find(|x| x.id == s.u).unwrap().p;
                (s.u, p.distance_to(self.a.pos), String::new())
            }),
        };
        self.tgt = h.map(|(u, range, name)| {
            let [r0, r1] = self.wpn.rng();
            let ok: Option<bool> = match self.wpn {
                Wpn::Sw => self.seek.map(|s| s.locked),
                Wpn::Sp => Some(self.lock),
                Wpn::Ph => Some(self.hook.is_some()),
                Wpn::Gun => Some(true),
            };
            let shoot = if !self.arm {
                Some(false)
            } else {
                match ok {
                    None => None,
                    Some(false) => Some(false),
                    Some(true) => Some(range > r0 && range < r1 && (self.wpn == Wpn::Gun || self.count(self.wpn) > 0)),
                }
            };
            TTgt {
                u,
                range,
                lock: (self.lock && self.hook.is_some()) || self.seek.is_some_and(|s| s.locked),
                shoot,
                name,
            }
        });
    }
    /// `cycleTrack(dir)`: the next air track by range.
    fn cycle_track(&mut self, w: &mut dyn PlayWorld, dir: i64) {
        let mut air: Vec<&Track> =
            self.tracks.iter().map(|&u| self.track(u).unwrap()).filter(|t| !t.ship).collect::<Vec<_>>();
        air.sort_by(|a, b| a.range.partial_cmp(&b.range).unwrap());
        if air.is_empty() {
            w.say("NO TRACKS", 1.0);
            return;
        }
        let i = air.iter().position(|t| Some(t.u) == self.hook).map_or(-1, |i| i as i64);
        let len = air.len() as i64;
        let n = air[(i + dir + len).rem_euclid(len) as usize];
        let msg = format!("TRACK {}  {}  {} NM", pad0(n.n, 2), n.name, to_fixed(n.range / 1852.0, 1));
        self.hook = Some(n.u);
        self.lock = false;
        w.say(&msg, 1.2);
    }
    /// ALR-45 / -50: who is looking at us (hostile aircraft and ships near us, missiles in the air at us, the ground
    /// air defence's picture).
    fn rwr_scan(&mut self, w: &dyn PlayWorld) {
        self.rwr.clear();
        self.rwr_launch = false;
        let hd = self.a.heading();
        let pos = self.a.pos;
        for u in w.units() {
            if u.side != 2 || u.dead || u.dying || u.sinking {
                continue;
            }
            let d = u.p.distance_to(pos);
            if d > 2600.0 {
                continue;
            }
            self.rwr.push(RwrMark {
                brg: wrap(m::atan2(u.p.x - pos.x, -(u.p.z - pos.z)) - hd),
                r: d / 2600.0,
                sym: threat_sym(&u.kind).into(),
                lock: u.ai_tgt_player,
                launch: false,
            });
        }
        for b in w.proj() {
            if !b.aam || b.side != 2 {
                continue;
            }
            let d = b.p.distance_to(pos);
            if d > 1800.0 {
                continue;
            }
            if pos.sub(b.p).dot(b.v) <= 0.0 {
                continue; // only those closing on us
            }
            self.rwr.push(RwrMark {
                brg: wrap(m::atan2(b.p.x - pos.x, -(b.p.z - pos.z)) - hd),
                r: d / 2600.0,
                sym: "M".into(),
                lock: true,
                launch: true,
            });
            self.rwr_launch = true;
        }
        let (t, threats) = w.rwr();
        if t > 0.0 {
            for o in threats {
                let mk = o.kind == "M";
                self.rwr.push(RwrMark {
                    brg: wrap(o.brg - hd),
                    r: min(1.0, o.d / 2600.0),
                    sym: if o.kind == "T" { "8".into() } else { o.kind.clone() },
                    lock: o.locked || mk,
                    launch: mk,
                });
                if mk {
                    self.rwr_launch = true;
                }
            }
        }
    }

    /// `gunPipper()`: where gun rounds fired now will be at the target's range (450 m without a target inside
    /// 1200 m), less the target's own motion when it has a velocity.
    pub fn gun_pipper(&self, w: &dyn PlayWorld) -> Vector3 {
        let range = self.tgt.as_ref().map(|t| t.range);
        let lead = self.tgt.as_ref().and_then(|t| w.unit(t.u)).and_then(|u| u.v);
        let gun = tomcat::station("gun").unwrap();
        crate::playkit::gun_pipper_on(self.scale, station(&self.a, gun), self.a.forward(), self.a.vel, range, lead)
    }
    /// `carrierInfo()`: TACAN and ICLS (the glide slope flown 2.4 m above the deck).
    pub fn carrier_info(&self, w: &dyn PlayWorld) -> Option<CarrierInfo> {
        crate::playkit::carrier_info(w, self.a.pos, tomcat::HOOK_TIP[2], 2.4)
    }
    /// `hudState(hover)`: what the cockpit's HUD, VDI, HSD, TID, DDD, gauges and lamps are fed this frame (`hover`:
    /// the control under the pointer, passed through). Not here: `st.eng` (the airframe's engines: read them from
    /// [`TomcatPlay::a`]), `st.cm` beyond its counts.
    pub fn hud_state(&self, w: &dyn PlayWorld, hover: Option<&str>) -> TomcatHud {
        let m = self.d.mods();
        let tgt = self.tgt.as_ref().and_then(|t| {
            w.unit(t.u).map(|u| TomcatHudTgt {
                u: t.u,
                pos: u.p,
                range: t.range,
                lock: t.lock,
                shoot: t.shoot,
                name: t.name.clone(),
            })
        });
        let seeker = (self.hud_mode == "A/A" && self.wpn == Wpn::Sw).then(|| HudSeeker {
            dir: match self.seek.and_then(|s| w.unit(s.u)) {
                Some(u) => u.p.sub(self.a.pos).normalize(),
                None => self.a.forward(),
            },
            locked: self.seek.is_some_and(|s| s.locked),
        });
        let pip = (self.hud_mode == "A/A" && self.wpn == Wpn::Gun) || self.hud_mode == "A/G" || self.firing;
        let sw = &self.sweep;
        TomcatHud {
            seat: self.seat,
            power: self.ss.bus,
            ess: self.ss.ess,
            ss: self.ss.clone(),
            sas_ch: self.sas_ch,
            dump: self.dump,
            flicker: m.avionics < 0.4,
            avionics: m.avionics,
            mode: self.hud_mode.clone(),
            arm: self.arm,
            wpn: self.wpn,
            count: if self.wpn == Wpn::Gun { self.a.gun * 5.0 } else { self.count(self.wpn) as f64 },
            agl: max(0.0, self.agl.unwrap_or(0.0)),
            bingo: tcfg::BINGO_LB,
            tgt,
            seeker,
            pipper: pip.then(|| self.gun_pipper(w)),
            carrier: self.carrier_info(w),
            tracks: self.tracks.iter().filter_map(|&u| self.track(u).cloned()).collect(),
            lock: self.lock,
            tid_range: self.tid_range,
            wpt: crate::playkit::wpt(w, self.a.pos),
            cautions: self.cautions.clone(),
            master_caution: self.master_caution,
            fire: self.d.fire,
            lights: self.lights,
            pbrake: self.pbrake,
            hover: hover.map(String::from),
            sweep: HudSweep {
                // `P.sweep.cmdNow ?? A.sweep`: cmdNow is always a number (createSweepControl, sweepStep)
                mode: if sw.frozen.is_some() { "STUCK" } else { sw.mode.as_str() },
                cmd: sw.cmd_now,
                handle: if matches!(sw.mode, SwMode::Emer | SwMode::Over) { sw.handle } else { 20.0 },
                thumb: sw.thumb,
            },
            afcs: self.afcs(),
            sas: self.sas,
            hsd_mode: self.hsd_mode,
            gmax: self.a.nz_max,
            gmin: self.a.nz_min,
            rwr: self.rwr.clone(),
            rwr_launch: self.rwr_launch,
            cm: (self.cm.flare, self.cm.chaff),
            wheels: self.wheels,
            alt_low: self.alt_low,
            shaker: self.shaker,
            stalled: [self.a.eng[0].stalled.unwrap_or(false), self.a.eng[1].stalled.unwrap_or(false)],
            stall_cue: self.stall_cue,
            stby_off: false,
        }
    }

    // ------------------------------------------------------------------------------------------ per frame
    /// `P.update(dt, inp)`: one frame of the player's TOMCAT.
    pub fn update(&mut self, w: &mut dyn PlayWorld, dt: f64, inp: &TomcatInput) {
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
            self.update_chutes(w, dt);
            return;
        }
        if let Some(ap) = &inp.autopilot {
            self.ctl = ap.clone(); // the test hook P.autopilot(A, dt, P.ctl)
        } else if self.seat == 1 && self.ejected.is_none() {
            self.rio_pilot(&*w, dt, inp);
        } else {
            self.read_controls(dt, inp);
            self.afcs_apply(w, dt);
        }
        if inp.autopilot.is_none() {
            self.buttons(w, inp);
            self.sweep_ctl(dt, inp);
            if self.seat == 0 {
                self.trim_ctl(dt, inp);
            }
        } else {
            self.sweep_ctl(dt, inp);
        }
        self.a.cas = self.sas;
        if self.a.cat.is_some() {
            self.a.cat_clear = Some(w.cat_clear());
        }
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
            self.update_chutes(w, dt);
        }
        let dm = self.d.mods();
        self.env_mods = Some(dm.mods.clone());
        self.a.stall_risk = Some(max(self.d.stall_risk(0), self.d.stall_risk(1)));
        self.a.fuel = max(0.0, self.a.fuel - self.d.update(dt));
        let ext = self.deck_power(&*w);
        let eng = [dm.mods.eng[0], dm.mods.eng[1]];
        for (e, k) in start_step(&mut self.ss, &mut self.a, dt, ext, Some(eng)) {
            self.start_event(w, e, k);
        }
        if self.dump {
            self.dump_fuel(w, dt);
        }
        let events: Vec<Event> = with_env(&*w, Some(dm.mods), |env| self.a.step(dt, &self.ctl, env).to_vec());
        start_post(&self.ss, &mut self.a);
        for e in &events {
            self.handle(w, e, now);
        }
        if let Some(d) = self.a.dead {
            self.lose(w, if d == Dead::Water { "DITCHED IN THE SEA" } else { "CRASHED" }, now);
            return;
        }
        if self.ejected.is_none() {
            let fire = inp.fire || inp.hotas.actions.unwrap_or_default().fire;
            self.gun(w, dt, fire);
            self.radar(w, dt, now);
            self.rwr_scan(&*w);
            self.pilot_g(w, dt);
            self.warnings(w, dt);
            self.service(w, dt);
            self.auto_hud();
            let pose = CmPose { pos: self.a.pos, q: self.a.q, vel: self.a.vel };
            if let Some(d) = self.cm.update(dt, Some(&pose), now) {
                w.drop_cm(d);
            }
        }
        self.effects(w, dt);
    }
    /// `P.wingman(dt, pilot, aiEnv)`: the AI wingman flies it while the commander is in another unit (as the HORNET's);
    /// the CADC keeps sweeping the wings.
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
        sweep_step(&mut self.sweep, &mut self.a, false, false, dt, self.d.mods().cadc_ok);
        let mods = self.d.mods().mods;
        self.env_mods = Some(mods.clone());
        self.a.stall_risk = Some(max(self.d.stall_risk(0), self.d.stall_risk(1)));
        self.a.fuel = max(0.0, self.a.fuel - self.d.update(dt));
        let mut env = crate::playkit::WingEnv { ai, mods };
        pilot.with_airframe(&mut self.a, |p| p.update(dt, &mut env));
        if let Some(d) = self.a.dead {
            self.lose(w, if d == Dead::Water { "TOMCAT DITCHED IN THE SEA" } else { "TOMCAT CRASHED" }, now);
        }
    }
    /// The deck crew's external power and air start cart: plugged in whenever the jet stands on the ALBATROSS.
    fn deck_power(&self, w: &dyn PlayWorld) -> bool {
        self.a.on_ground && self.rel_speed(w) < 1.5 && w.on_carrier(self.a.pos.x, self.a.pos.z)
    }
    fn start_event(&mut self, w: &mut dyn PlayWorld, e: &str, k: usize) {
        let side = if k == 1 { "RIGHT" } else { "LEFT" };
        let s = if k == 1 { "R" } else { "L" };
        match e {
            "crankout" => {
                let next = if self.a.eng[1 - k].run {
                    ""
                } else if k == 1 {
                    "  -  NOW THE LEFT: CRANK L"
                } else {
                    "  -  NOW THE RIGHT: CRANK R"
                };
                w.say(&format!("{side} ENGINE  -  CRANK SWITCH OUT AT 50%{next}"), 2.0);
            }
            "autocrank" => {
                let air = match self.ss.cranking[k].unwrap_or(StartAir::Cart) {
                    StartAir::Cart => "AIR START CART",
                    StartAir::Xbleed => "CROSS-BLEED",
                    StartAir::Windmill => "WINDMILL",
                };
                w.say(&format!("ENG CRANK {s}  -  {air}"), 1.6);
            }
            "autoidle" => w.say(&format!("{s} THROTTLE IDLE AT 20%  -  FUEL AND IGNITION"), 1.6),
            "autodone" => w.say("BOTH ENGINES AT IDLE  -  GENERATORS ON LINE", 2.0),
            "noair" => w.say("NO START AIR  -  DECK CART, THE OTHER ENGINE (CROSS-BLEED) OR 225 KNOTS (WINDMILL)", 2.5),
            _ => {}
        }
    }
    /// FUEL DUMP: 1,500 lb/min from the mast, stops at 4,000 lb; lit by a burning afterburner. Not on the deck.
    fn dump_fuel(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        if self.a.on_ground || self.a.fuel * LB <= 4000.0 {
            return;
        }
        self.a.fuel = max(4000.0 / LB, self.a.fuel - 1500.0 / 60.0 / LB * dt);
        let ab = max(self.a.eng[0].ab, self.a.eng[1].ab);
        for i in 0..2 {
            let p = station(&self.a, [0.0, -0.1, 9.5 + i as f64 * 0.6]);
            let v = self.a.vel;
            if ab > 0.3 {
                let a0 = v.x * 0.85 + rnd2(w, -1.0, 1.0);
                let a1 = v.y * 0.85 + rnd2(w, -1.0, 1.0);
                let a2 = v.z * 0.85 + rnd2(w, -1.0, 1.0);
                let a3 = rnd2(w, 0.6, 1.2);
                let a4 = rnd2(w, 0.45, 0.7);
                w.fx("add.spawn", &[p.x, p.y, p.z, a0, a1, a2, a3, 0.5, 3.0, 1.0, a4, 0.15, 0.9, 0.0, 1.0]);
            } else {
                let a3 = rnd2(w, 1.2, 2.0);
                w.fx(
                    "mix.spawn",
                    &[
                        p.x,
                        p.y,
                        p.z,
                        v.x * 0.85,
                        v.y * 0.85,
                        v.z * 0.85,
                        a3,
                        0.4,
                        3.5,
                        0.86,
                        0.88,
                        0.92,
                        0.35,
                        0.0,
                        0.5,
                    ],
                );
            }
        }
    }
    /// The HUD mode follows the phase of flight until the pilot picks one.
    fn auto_hud(&mut self) {
        if !self.hud_auto {
            return;
        }
        let a = &self.a;
        if a.on_ground || a.cat.is_some() {
            if self.hud_mode != "A/A" {
                self.hud_mode = "T.O.".into();
            }
        } else if crate::truthy(a.gear_cmd) && a.flap_sel != 0 {
            self.hud_mode = "LDG".into();
        } else if self.hud_mode == "T.O." || self.hud_mode == "LDG" {
            self.hud_mode = "CRUISE".into();
        }
    }
    fn handle(&mut self, w: &mut dyn PlayWorld, e: &Event, now: f64) {
        let k = e.k.unwrap_or(0);
        let side = if k == 1 { "RIGHT" } else { "LEFT" };
        match e.e {
            "catshot" => {
                self.kick = 1.0;
                w.say("", 0.0);
                w.feed("ALBATROSS: TOMCAT LAUNCHED", "good");
                let p = self.a.pos;
                for _ in 0..34 {
                    let a0 = p.x + rnd2(w, -1.5, 1.5);
                    let a2 = p.z + rnd2(w, -1.5, 1.5);
                    let a3 = rnd2(w, -3.0, 3.0);
                    let a4 = rnd2(w, 1.0, 4.0);
                    let a5 = rnd2(w, -3.0, 3.0);
                    let a6 = rnd2(w, 1.0, 2.5);
                    w.fx(
                        "mix.spawn",
                        &[a0, p.y - 2.3, a2, a3, a4, a5, a6, 1.4, 6.0, 0.92, 0.94, 0.96, 0.5, -0.2, 1.4, 0.4],
                    );
                }
            }
            "catend" => w.say("AIRBORNE  -  GEAR UP (G), FLAPS UP (L), THE CADC FLIES THE WINGS", 3.0),
            "trap" => {
                self.kick = -1.3;
                let wire = e.wire.expect("trap wire");
                w.say(&format!("TRAPPED  -  {wire} WIRE{}", if wire == 3 { "  -  OK PASS" } else { "" }), 3.0);
                w.feed(&format!("ALBATROSS: TOMCAT RECOVERED, {wire} WIRE"), "good");
                w.add_score(if wire == 3 { 600.0 } else { 350.0 });
            }
            "wirefree" => w.say("CLEAR OF THE WIRE  -  HOOK UP, TAXI  ·  8: BACK TO THE CAT  ·  Y: CLIMB OUT", 3.5),
            "touchdown" => {
                if crate::truthy(self.a.hook_cmd) && self.a.wire.is_none() && w.on_carrier(self.a.pos.x, self.a.pos.z) {
                    self.bolter_t = Some(1.5);
                }
            }
            "hardland" => {
                self.d.hit_with(0.35, Some("gear"), &mut || w.rnd());
                w.say("HARD LANDING  -  GEAR DAMAGED", 1.8);
            }
            "overstress" => {
                let g = e.val.expect("overstress g");
                self.d.hit_with(0.25 + (g - 9.6) * 0.1, Some("airframe"), &mut || w.rnd());
                w.say(&format!("OVERSTRESS  {} G  -  AIRFRAME DAMAGED", to_fixed(g, 1)), 2.0);
            }
            "breakup" => self.lose(w, "THE AIRFRAME FAILED", now),
            "flameout" => {
                let why = if e.why == Some("stall") {
                    " (STALL)"
                } else if self.a.fuel <= 0.0 {
                    "  -  OUT OF FUEL"
                } else {
                    ""
                };
                w.say(&format!("{side} ENGINE FLAMED OUT{why}  -  AIRSTART: ENG CRANK + THROTTLE IDLE (OR I)"), 2.8);
                self.mc_seen.retain(|c| *c != "L GEN");
                self.mc_seen.retain(|c| *c != "R GEN");
            }
            "lightoff" => {
                if self.ss.wet[k] {
                    // a wet start: the pooled fuel goes up at once, TIT through the red line
                    self.ss.wet[k] = false;
                    self.a.eng[k].egt = 1010.0;
                    self.d.hit_with(0.12, Some(if k == 1 { "engR" } else { "engL" }), &mut || w.rnd());
                    w.say(&format!("{side} ENGINE HOT START  -  TIT OVER LIMIT (FUEL BEFORE 15%)"), 2.5);
                } else {
                    w.say(&format!("{side} ENGINE LIGHT-OFF  -  TIT RISING"), 1.4);
                }
            }
            "compstall" => {
                self.kick = 0.5;
                self.shake = 1.0;
                self.stall_cue = Some(if k == 1 { "R STALL" } else { "L STALL" });
                w.say(&format!("{side} ENGINE COMPRESSOR STALL  -  THROTTLES IDLE, NOSE DOWN"), 3.0);
                let p = station(&self.a, self.nozzles[k]);
                w.fx("flash", &[p.x, p.y, p.z, 0.8]);
                for _ in 0..10 {
                    let a0 = rnd2(w, -2.0, 2.0);
                    let a1 = rnd2(w, -2.0, 2.0);
                    let a2 = rnd2(w, -2.0, 2.0);
                    let a3 = rnd2(w, 0.3, 0.6);
                    let a4 = rnd2(w, 0.5, 0.7);
                    w.fx("add.spawn", &[p.x, p.y, p.z, a0, a1, a2, a3, 1.2, 0.4, 1.0, a4, 0.2, 0.9, 0.0, 1.0]);
                }
            }
            "stallclear" => {
                self.stall_cue = None;
                w.say(&format!("{side} ENGINE RECOVERED  -  POWER UP SLOWLY"), 2.0);
            }
            _ => {}
        }
    }
    /// Stopped on the ALBATROSS: fuel from the fleet's stores, missiles back on, the gun, repairs.
    fn service(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        if let Some(b) = self.bolter_t
            && b > 0.0
        {
            let b = b - dt;
            self.bolter_t = Some(b);
            if b <= 0.0 && self.a.wire.is_none() && !self.a.on_ground {
                w.say("BOLTER  BOLTER  -  POWER UP, GO AROUND", 2.0);
            }
        }
        if !self.stopped_on_deck(&*w) {
            self.serviced = Some(false);
            return;
        }
        let need = min(tomcat::FUEL_MAX - self.a.fuel, 400.0 * dt);
        if need > 0.0 {
            self.a.fuel += w.take_fuel(need / KG_PER_UNIT) * KG_PER_UNIT;
        }
        let rt = self.rearm_t.map_or(0.0, |r| if crate::truthy(r) { r } else { 0.0 }) - dt;
        self.rearm_t = Some(rt);
        if rt <= 0.0 {
            self.rearm_t = Some(0.6);
            if let Some(s) = stores_mut(&mut self.a).iter_mut().find(|s| !s.on) {
                s.on = true;
            } else {
                self.a.gun = min(tomcat::GUN_MAX, self.a.gun + 30.0);
            }
        }
        if self.d.damaged() {
            self.d.repair(0.2 * dt);
        }
        self.cm.rearm(dt);
        let full = self.cm.full()
            && self.a.fuel > tomcat::FUEL_MAX - 1.0
            && stores(&self.a).iter().all(|s| s.on)
            && self.a.gun >= tomcat::GUN_MAX
            && !self.d.damaged();
        if full && self.serviced != Some(true) {
            self.serviced = Some(true);
            w.say(
                if self.a.tow.is_some() {
                    "ALBATROSS DECK CREW  -  FUELLED AND ARMED ON THE SPOT"
                } else {
                    "ALBATROSS DECK CREW  -  FUELLED AND ARMED  -  8: CAT  ·  Y: CLIMB OUT"
                },
                3.0,
            );
        }
    }
    /// The crew's g tolerance (as the HORNET's).
    fn pilot_g(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        let n = self.a.nz;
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
    /// The 1980 warnings (lights and tones) and the caution / advisory panel.
    fn warnings(&mut self, w: &dyn PlayWorld, dt: f64) {
        let a = &self.a;
        let agl = a.pos.y - w.ground_y(a.pos.x, a.pos.z) - 2.4;
        let lb = a.fuel * LB;
        let u = deg(a.alpha) * 1.43;
        self.agl = Some(agl);
        // APN-194: ALT LOW below the set height, a tone while sinking through it (not on deck / gear down slow)
        self.alt_low = !a.on_ground && agl < tcfg::ALT_LOW && !(a.gear > 0.9 && a.eas * KT < 180.0);
        self.alt_tone = Some(self.alt_low && a.vel.y < -1.0);
        // WHEELS: gear up, slow, low and descending
        self.wheels = !a.on_ground && a.gear < 0.99 && a.eas * KT < 165.0 && agl < 450.0 && a.vel.y < -1.3;
        // stall warning: the rudder pedal shaker from ~20 units
        self.shaker = if a.on_ground { 0.0 } else { clamp((u - 20.0) / 8.0, 0.0, 1.0) };
        if !a.eng.iter().any(|e| e.stalled == Some(true)) {
            self.stall_cue = None;
        }
        let mut cz: Vec<&'static str> = self.d.cautions();
        let ss = &self.ss;
        for k in [0usize, 1] {
            let e = &a.eng[k];
            let r = k == 1;
            if !ss.gens[k] {
                cz.push(if r { "R GEN" } else { "L GEN" });
            }
            if e.stalled == Some(true) {
                cz.push(if r { "R INLET" } else { "L INLET" });
            }
            if e.start > 0.0 || ss.cranking[k].is_some() {
                cz.push("START VALVE");
            }
            if e.oil < 15.0 {
                cz.push(if r { "R OIL PRESS" } else { "L OIL PRESS" });
            }
            if !e.run {
                cz.push(if r { "R FUEL PRESS" } else { "L FUEL PRESS" });
            }
        }
        if a.eng.iter().all(|e| e.n < 0.4) && a.eas * KT < 150.0 {
            cz.push("HYD PRESS"); // no pump turning
        }
        if ss.emerg {
            cz.push("EMERG GEN");
        }
        if !ss.bus {
            cz.push("TRANS/RECT");
        }
        if lb < 2000.0 {
            cz.push("FUEL LOW");
        }
        if lb < tcfg::BINGO_LB {
            cz.push("BINGO");
        }
        if a.canopy > 0.02 {
            cz.push("CANOPY");
        }
        if a.canopy > 0.5 && a.on_ground {
            cz.push("LADDER");
        }
        if a.surf.brake > 0.05 {
            cz.push("SPD BRK");
        }
        if a.launch_bar && a.cat.is_none() {
            cz.push("LAUNCH BAR");
        }
        if a.hook_cmd != m::round(a.hook) {
            cz.push("HOOK");
        }
        let sweep = a.tc.as_ref().unwrap().sweep;
        if (sweep - self.sweep.cmd_now).abs() > 6.0 {
            let l = self.sweep_lag.map_or(0.0, |x| if crate::truthy(x) { x } else { 0.0 }) + dt;
            self.sweep_lag = Some(l);
            if l > 5.0 {
                cz.push("WING SWEEP");
            }
        } else {
            self.sweep_lag = Some(0.0);
        }
        if self.ap.drop > 0.0 {
            self.ap.drop -= dt;
            cz.push("AUTO PILOT");
        }
        for (i, c) in ["PITCH STAB", "ROLL STAB", "YAW STAB"].into_iter().enumerate() {
            if !self.sas_ch[i] {
                cz.push(c);
            }
        }
        // no essential bus: the caption lights are dark
        let mut uniq: Vec<&'static str> = Vec::new();
        if self.ss.ess {
            for c in cz {
                set_add(&mut uniq, c);
            }
        }
        // a new CAUTION (amber) lights the MASTER CAUTION with the chime; ADVISORIES (green) do not
        if uniq.iter().any(|c| !self.mc_seen.contains(c) && !ADVS.contains(c)) {
            self.master_caution = true;
        }
        for &c in &uniq {
            set_add(&mut self.mc_seen, c);
        }
        self.mc_seen.retain(|c| uniq.contains(c));
        self.cautions = uniq;
    }
    /// Shake, vapour, the shock cone, the TF30s' smoke, a stalled engine's belches, damage smoke, the cat's steam, the
    /// touchdown dust: shake and kick are state, the particles go to the host, every die is drawn as the JS draws it.
    fn effects(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        let a = &self.a;
        let al = deg(a.alpha);
        let p = a.pos;
        let stroke = a.cat.is_some_and(|c| c.stroke);
        self.shake = max(
            self.shake * m::exp(-4.0 * dt),
            clamp((al - 17.0) / 14.0, 0.0, 1.0) * 0.6
                + a.sep * 0.8
                + (if a.on_ground { min(1.0, a.tas / 40.0) * 0.35 } else { 0.0 })
                + (if stroke { 0.5 } else { 0.0 })
                + self.shaker * 0.25,
        );
        self.kick *= m::exp(-3.0 * dt);
        if !a.on_ground && a.nz > 4.5 && a.eas * KT > 220.0 && w.rnd() < 0.7 {
            // vapour off the gloves and tips
            for s in [-1.0, 1.0] {
                let t = w.wing_tip_world(s);
                let v = self.a.vel;
                let r = rnd2(w, 0.3, 0.6);
                w.fx(
                    "add.spawn",
                    &[t.x, t.y, t.z, v.x * 0.9, v.y * 0.9, v.z * 0.9, r, 0.5, 1.2, 0.9, 0.93, 1.0, 0.3, 0.0, 0.5],
                );
                let q = station(&self.a, [s * 1.95, 0.05, -3.2]);
                let r = rnd2(w, 0.15, 0.35);
                w.fx(
                    "add.spawn",
                    &[q.x, q.y, q.z, v.x * 0.9, v.y * 0.9, v.z * 0.9, r, 1.6, 4.0, 0.9, 0.93, 1.0, 0.25, 0.0, 0.5],
                );
            }
        }
        let a = &self.a;
        if a.mach > 0.97 && a.mach < 1.06 && w.rnd() < 0.8 {
            let q = station(a, [0.0, 0.3, 0.0]);
            w.fx(
                "add.spawn",
                &[
                    q.x,
                    q.y,
                    q.z,
                    a.vel.x * 0.95,
                    a.vel.y * 0.95,
                    a.vel.z * 0.95,
                    0.2,
                    7.0,
                    10.0,
                    0.9,
                    0.93,
                    1.0,
                    0.3,
                    0.0,
                    0.4,
                ],
            );
        }
        if a.mach > 1.0 && self.boomed != Some(true) {
            self.boomed = Some(true);
        } else if a.mach < 0.95 {
            self.boomed = Some(false);
        }
        for k in [0usize, 1] {
            let e = self.a.eng[k];
            let stalled = e.stalled == Some(true);
            let fire = self.d.fire[k];
            let hp = self.d.hp(if k == 1 { "engR" } else { "engL" });
            if (fire || hp < 0.5 || stalled) && w.rnd() < (if fire || stalled { 0.9 } else { 0.4 }) {
                let q = station(&self.a, self.nozzles[k]);
                if fire || (stalled && w.rnd() < 0.3) {
                    let a0 = rnd2(w, -1.0, 1.0);
                    let a1 = rnd2(w, -1.0, 1.0);
                    let a2 = rnd2(w, -1.0, 1.0);
                    let a3 = rnd2(w, 0.2, 0.5);
                    let a4 = rnd2(w, 0.4, 0.6);
                    w.fx("add.spawn", &[q.x, q.y, q.z, a0, a1, a2, a3, 1.5, 0.5, 1.0, a4, 0.1, 0.9, 0.0, 1.0]);
                }
                w.fx("trail", &[q.x, q.y, q.z, if stalled { 1.0 } else { 1.4 }]);
            }
            if e.run && e.n > 0.9 && e.ab < 0.05 && w.rnd() < 0.25 {
                // the TF30's smoky dry exhaust
                let nz = self.nozzles[k];
                let q = station(&self.a, [nz[0], nz[1], nz[2] + 0.4]);
                w.fx("trail", &[q.x, q.y, q.z, 0.5]);
            }
        }
        if self.a.cat.is_some_and(|c| c.stroke) && w.rnd() < 0.6 {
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
        if self.a.on_ground && !self.was_ground {
            let gy = w.ground_y(p.x, p.z);
            for _ in 0..8 {
                let a0 = p.x + rnd2(w, -2.5, 2.5);
                let a2 = p.z + 1.0 + rnd2(w, -1.0, 1.0);
                let a3 = rnd2(w, -3.0, 3.0);
                let a4 = rnd2(w, 0.5, 1.5);
                let a5 = rnd2(w, -3.0, 3.0);
                let a6 = rnd2(w, 0.6, 1.2);
                w.fx("mix.spawn", &[a0, gy + 0.2, a2, a3, a4, a5, a6, 0.8, 2.4, 0.5, 0.5, 0.52, 0.5, 0.0, 1.4]);
            }
        }
        self.was_ground = self.a.on_ground;
    }
    fn update_chutes(&mut self, w: &mut dyn PlayWorld, dt: f64) {
        let Some(mut e) = self.ejected else { return };
        e.t += dt;
        for i in 0..2 {
            let s = &mut e.seats[i];
            s.t += dt;
            if s.t < 0.0 {
                // still in the seat
                s.pos = self.a.world_point(SEATS[i]);
                s.vel = self.a.vel.add_scaled_vector(self.a.up(), 26.0);
                continue;
            }
            if !s.out {
                s.out = true;
                w.fx("flash", &[s.pos.x, s.pos.y, s.pos.z, 0.6]);
            }
            if s.landed < 0.0 {
                let open = s.t > 1.3;
                if open {
                    s.vel = s.vel.multiply_scalar(m::exp(-1.6 * dt));
                    s.vel.y = max(s.vel.y - 9.0 * dt, -5.5);
                } else {
                    s.vel.y -= 9.0 * dt;
                }
                s.pos = s.pos.add_scaled_vector(s.vel, dt);
                let gy = w.ground_y(s.pos.x, s.pos.z);
                if s.pos.y < gy + 0.6 {
                    s.pos.y = gy + 0.6;
                    s.landed = s.t;
                    if i == self.seat {
                        w.say(
                            if w.water_at(s.pos.x, s.pos.z) {
                                "IN THE WATER  -  RESCUE HELICOPTER INBOUND FOR BOTH OF YOU"
                            } else {
                                "DOWN SAFE  -  RESCUE INBOUND"
                            },
                            3.0,
                        );
                    }
                }
            }
        }
        let me = e.seats[self.seat];
        if e.seats.iter().all(|s| s.landed >= 0.0) && me.t - me.landed > 4.0 && !e.done {
            e.done = true;
            self.ejected = Some(e);
            w.on_lost("CREW RESCUED  -  THE TOMCAT IS LOST", true);
        }
        self.ejected = Some(e);
    }
    /// `P.ejectPos()`: the player's seat under its canopy.
    pub fn eject_pos(&self) -> Option<Vector3> {
        self.ejected.map(|e| e.seats[self.seat].pos)
    }
}
