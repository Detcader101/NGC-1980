//! A tracked vehicle as the player's craft: the simulation of `game/js/units/armor/armorcraft.js`
//! (`createArmorCraft`) for the M60A3 TTS and the M113A2, everything that is not drawing or sound: the seats at the
//! hatches, getting in and out, reading the player (keyboard, pad, HOTAS) into the vehicle's controls (`readDriving`,
//! `readTurret`: the gun laid toward an aim direction through the power control handle's shaping, the loader's own
//! loading, the commander's .50 / cupola), the crew's start-up and shut-down (`crewProc`), the step on armorworld.rs's
//! environment with the deck carried and settled, the AI driver (armordriver.rs) driving on until you touch the
//! controls, the gunnery (armorgunnery.rs) of every shot, the events and what they say, the hatches, RUNAWAY fire into
//! the armour model (`hurt`: the rays, the crew's wounds, the wreck), the keys and the cab's clickable controls
//! (`click`, the ids of armorstations.rs), the mouse, the camera per station as numbers, the HUD lines.
//! Expression by expression; golden-tested by tests/armorplay_golden.rs (tools/golden/ground/armorplay.mjs).
//!
//! The JS's craft `D` is [`ArmorPlay`], its vehicle `V` is [`Veh`], its `IN` object [`ArmIn`]; `ctx` is an
//! [`ArmorPlayHost`] (the armour world's host, the war's hit interface for the gunnery, the messages, the crew's
//! wounds), and the shared armour world (`ctx.AW`) is handed to each call. Not here (renderer, sound, DOM): the model,
//! the interiors, the crew figures, the sight overlay and the TTS picture (armorsight.js), the hover frame, the damage
//! effects, exhaust / dust / wake / muzzle smoke, the audio, the scorched colours and the lifted turret of a cook-off.

use crate::armor::armordamage::VehParts;
use crate::armor::armordriver::{DriveInput, DriverOpts, TrackDriver};
use crate::armor::armorgunnery::{GShot, Gunnery, GunneryWorld, ShotEv};
use crate::armor::armorstations::Stations;
use crate::armor::armorworld::{ArmorEnvState, ArmorEnvView, ArmorHost, ArmorWorld};
use crate::armor::ballistics::{Armor, Hit, Kill, RKind, Round, round as round_of};
use crate::armor::m60a3::{self, M60A3};
use crate::armor::m113::{self, M113, MG_PIVOT};
use crate::armor::trackfm::{ResetOpts, TEvent, TrackSim};
use crate::play::wheeledplay::PadIn;
use crate::root::platform::Rider;
use crate::wheeled::vehiclefm::{EvVal, Rnd};
use ngc_core::jsmath;
use ngc_core::jsutil::to_fixed;
use ngc_core::three::{Euler, Matrix4, Order, Quaternion, Vector3};
use std::f64::consts::PI;

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
fn wrap(a: f64) -> f64 {
    jsmath::atan2(jsmath::sin(a), jsmath::cos(a))
}
const D2R: f64 = PI / 180.0;

// ------------------------------------------------------------------------------------------------ RUNAWAY rounds
const fn rw(
    id: &'static str,
    name: &'static str,
    short: &'static str,
    kind: RKind,
    cal: f64,
    mv: f64,
    drag: f64,
    pen: f64,
) -> Round {
    Round { id, name, short, kind, cal, mv, drag, pen, pen_loss_km: None, blast: None, tracer: None }
}
/// `RW_ROUNDS`: RUNAWAY fire as rounds for the armour model (a cannon stream, a guided missile, a shell's blast, flak).
pub const RW_GUN: Round = rw("RW23", "RUNAWAY CANNON", "CANNON", RKind::Ke, 23.0, 1000.0, 3e-4, 40.0);
pub const RW_MISSILE: Round = rw("RWATGM", "RUNAWAY MISSILE", "MISSILE", RKind::Heat, 130.0, 300.0, 1e-4, 420.0);
pub const RW_SHELL: Round = rw("RWHE", "HE SHELL", "SHELL", RKind::Hep, 120.0, 600.0, 1e-4, 55.0);
pub const RW_FRAG: Round = rw("FRAG", "FRAGMENTS", "FRAG", RKind::Ball, 14.0, 900.0, 1e-3, 14.0);
/// `roundFor(amount, why)`.
pub fn round_for(amount: f64, why: &str) -> Round {
    let w = why.to_uppercase();
    if w.contains("MISSILE") || amount >= 0.5 {
        return RW_MISSILE;
    }
    if w.contains("FLAK") {
        return RW_FRAG;
    }
    if w.contains("BLAST") || w.contains("SHELL") {
        return if amount >= 0.25 { RW_SHELL } else { RW_FRAG };
    }
    RW_GUN
}

// ------------------------------------------------------------------------------------------------ per-type data
/// A seat (craft-local frame: x right, y up from the ground under the hull, -z forward; door = where you climb on).
#[derive(Clone, Debug, PartialEq)]
pub struct ASeat {
    pub id: String,
    pub label: String,
    /// 'driver' | 'gunner' | 'commander' | 'loader' | 'troop'
    pub role: &'static str,
    /// the armour model's crew component ('driver' ... 'troopsL' / 'troopsR')
    pub crew: &'static str,
    pub door: [f64; 3],
    pub exit: [f64; 3],
    /// 'driver' | 'loader' | 'cupola' | 'cargo'
    pub hatch: Option<&'static str>,
    /// the M113's bench seat
    pub troop: Option<usize>,
    pub reach: Option<f64>,
}
/// `TYPES[type]`.
#[derive(Clone, Debug, PartialEq)]
pub struct AType {
    pub label: &'static str,
    pub short: &'static str,
    pub hit_r: f64,
    pub sight: f64,
    pub cyl: f64,
    pub l: f64,
    pub w: f64,
    pub h: f64,
    pub chase: f64,
    pub steer_floor: f64,
    pub steer_kmh: f64,
    pub fwd: &'static str,
    pub low: &'static str,
    pub crew: &'static [&'static str],
    pub seats: Vec<ASeat>,
}
#[allow(clippy::too_many_arguments)]
fn seat(
    id: &str,
    label: &str,
    role: &'static str,
    crew: &'static str,
    door: [f64; 3],
    exit: [f64; 3],
    hatch: Option<&'static str>,
) -> ASeat {
    ASeat { id: id.into(), label: label.into(), role, crew, door, exit, hatch, troop: None, reach: None }
}
/// `TYPES['m60' | 'm113']`.
pub fn atype(ty: &str) -> AType {
    if ty == "m60" {
        return AType {
            label: "M60A3 TTS",
            short: "M60A3",
            hit_r: 3.3,
            sight: 190.0,
            cyl: 12.0,
            l: 6.95,
            w: 3.63,
            h: 3.2,
            chase: 13.0,
            steer_floor: 0.35,
            steer_kmh: 40.0,
            fwd: "H",
            low: "L",
            crew: &["driver", "gunner", "commander", "loader"],
            seats: vec![
                seat("driver", "DRIVER", "driver", "driver", [-2.05, 1.2, -2.6], [-2.75, 0.0, -2.6], Some("driver")),
                seat("gunner", "GUNNER", "gunner", "gunner", [2.05, 1.25, -0.6], [2.75, 0.0, -0.6], None),
                seat(
                    "commander",
                    "TANK COMMANDER",
                    "commander",
                    "commander",
                    [2.05, 1.25, 0.9],
                    [2.75, 0.0, 1.0],
                    Some("cupola"),
                ),
                seat("loader", "LOADER", "loader", "loader", [-2.05, 1.25, 0.3], [-2.75, 0.0, 0.3], Some("loader")),
            ],
        };
    }
    let mut seats = vec![
        seat("driver", "DRIVER", "driver", "driver", [-1.55, 1.1, -1.6], [-2.25, 0.0, -1.6], Some("driver")),
        seat(
            "commander",
            "COMMANDER  -  .50 CAL",
            "commander",
            "commander",
            [1.55, 1.1, -0.4],
            [2.25, 0.0, -0.4],
            Some("cupola"),
        ),
    ];
    for i in 0..11 {
        let mut s = seat(
            &format!("troop{i}"),
            &format!("TROOP SEAT {}", i + 1),
            "troop",
            if i < 5 { "troopsL" } else { "troopsR" },
            [0.0, 0.95, 2.95],
            [((i % 3) as f64 - 1.0) * 0.7, 0.0, 3.75],
            Some("cargo"),
        );
        s.troop = Some(i);
        s.reach = Some(2.2);
        seats.push(s);
    }
    AType {
        label: "M113A2",
        short: "M113A2",
        hit_r: 2.7,
        sight: 160.0,
        cyl: 6.0,
        l: 4.86,
        w: 2.69,
        h: 2.5,
        chase: 10.0,
        steer_floor: 0.22,
        steer_kmh: 30.0,
        fwd: "1-3",
        low: "1-2",
        crew: &["driver", "commander"],
        seats,
    }
}

/// tankmodel.js `TANK.DRIVER_EYE`, `GUNNER_EYE_T`, `COMMANDER_EYE_T` (hull / turret frames)
pub const TANK_DRIVER_EYE: [f64; 3] = [0.0, 1.60, -1.95];
pub const TANK_GUNNER_EYE_T: [f64; 3] = [0.56, 0.58, -0.40];
pub const TANK_COMMANDER_EYE_T: [f64; 3] = [0.552, 1.08, 0.635];
/// tankinterior.js `M113_EYES.driver` / `.troops`
pub const M113_EYE_DRIVER: [f64; 3] = [-0.62, 1.6, -1.19];
pub const M113_EYE_TROOPS: [f64; 3] = [0.0, 1.3, 2.05];

// ------------------------------------------------------------------------------------------------ the vehicle
/// `V`: the vehicle sim.
pub enum Veh {
    M60(Box<M60A3>),
    M113(Box<M113>),
}
impl Veh {
    pub fn fm(&self) -> &TrackSim {
        match self {
            Veh::M60(v) => &v.fm,
            Veh::M113(v) => &v.fm,
        }
    }
    pub fn fm_mut(&mut self) -> &mut TrackSim {
        match self {
            Veh::M60(v) => &mut v.fm,
            Veh::M113(v) => &mut v.fm,
        }
    }
    pub fn armor(&self) -> &Armor {
        match self {
            Veh::M60(v) => &v.armor,
            Veh::M113(v) => &v.armor,
        }
    }
    pub fn armor_mut(&mut self) -> &mut Armor {
        match self {
            Veh::M60(v) => &mut v.armor,
            Veh::M113(v) => &mut v.armor,
        }
    }
    /// `V.fire && V.fire.where`
    pub fn fire_where(&self) -> Option<&str> {
        match self {
            Veh::M60(v) => v.fire.where_.as_deref(),
            Veh::M113(v) => v.fire_where.as_deref(),
        }
    }
    pub fn m60(&self) -> &M60A3 {
        match self {
            Veh::M60(v) => v,
            Veh::M113(_) => panic!("not an M60A3"),
        }
    }
    pub fn m60_mut(&mut self) -> &mut M60A3 {
        match self {
            Veh::M60(v) => v,
            Veh::M113(_) => panic!("not an M60A3"),
        }
    }
    pub fn m113(&self) -> &M113 {
        match self {
            Veh::M113(v) => v,
            Veh::M60(_) => panic!("not an M113A2"),
        }
    }
    pub fn m113_mut(&mut self) -> &mut M113 {
        match self {
            Veh::M113(v) => v,
            Veh::M60(_) => panic!("not an M113A2"),
        }
    }
    /// `V.hit(h)`.
    pub fn hit(&mut self, h: &Hit) -> (crate::armor::ballistics::HitResult, Kill) {
        match self {
            Veh::M60(v) => v.hit(h),
            Veh::M113(v) => v.hit(h),
        }
    }
    /// `V.dmgX.repair(dt)`.
    pub fn repair(&mut self, dt: f64) -> bool {
        match self {
            Veh::M60(v) => {
                let parts = VehParts {
                    drive_k: &mut v.drive_k,
                    gyro: Some(&mut v.gyro),
                    fire_where: &mut v.fire.where_,
                    fire_halon: Some(&mut v.fire.halon),
                    bailed: Some(&mut v.bailed),
                };
                v.dmg_x.repair(dt, &mut v.fm, &mut v.armor, parts)
            }
            Veh::M113(v) => {
                let parts = VehParts {
                    drive_k: &mut v.drive_k,
                    gyro: None,
                    fire_where: &mut v.fire_where,
                    fire_halon: None,
                    bailed: None,
                };
                v.dmg_x.repair(dt, &mut v.fm, &mut v.armor, parts)
            }
        }
    }
}

/// `IN`: the controls the craft hands the vehicle each frame (the union of the M60A3's and the M113A2's).
#[derive(Clone, Debug, PartialEq)]
pub struct ArmIn {
    pub master: bool,
    pub throttle: f64,
    pub brake: f64,
    pub steer: f64,
    pub range: &'static str,
    pub park: bool,
    pub starter: bool,
    pub fuel_on: bool,
    pub trav: f64,
    pub elev: f64,
    pub fire: bool,
    pub coax: bool,
    pub lase: bool,
    pub dump: bool,
    pub ammo: &'static str,
    pub stab: bool,
    pub power: bool,
    pub sight: &'static str,
    pub tts_mag: f64,
    pub tts_polarity: &'static str,
    pub cup_trav: f64,
    pub cup_elev: f64,
    pub fire50: bool,
    pub extinguish: bool,
    pub mg_trav: f64,
    pub mg_elev: f64,
    pub ramp: bool,
    pub vane: bool,
    pub pumps: bool,
    /// `IN.autoload` (undefined until the first frame)
    pub autoload: Option<bool>,
}
impl Default for ArmIn {
    fn default() -> ArmIn {
        ArmIn {
            master: false,
            throttle: 0.0,
            brake: 0.0,
            steer: 0.0,
            range: "N",
            park: true,
            starter: false,
            fuel_on: true,
            trav: 0.0,
            elev: 0.0,
            fire: false,
            coax: false,
            lase: false,
            dump: false,
            ammo: "M735",
            stab: true,
            power: true,
            sight: "day",
            tts_mag: 8.0,
            tts_polarity: "wh",
            cup_trav: 0.0,
            cup_elev: 0.0,
            fire50: false,
            extinguish: false,
            mg_trav: 0.0,
            mg_elev: 0.0,
            ramp: false,
            vane: false,
            pumps: false,
            autoload: None,
        }
    }
}
impl ArmIn {
    /// The M60A3's input object (`IN` as m60a3.js reads it).
    pub fn m60(&self) -> m60a3::Input {
        m60a3::Input {
            throttle: Some(self.throttle),
            brake: Some(self.brake),
            steer: Some(self.steer),
            range: Some(self.range),
            park: Some(self.park),
            starter: self.starter,
            fuel_on: Some(self.fuel_on),
            master: Some(self.master),
            power: Some(self.power),
            stab: Some(self.stab),
            sight: Some(self.sight),
            tts_mag: Some(self.tts_mag),
            tts_polarity: Some(self.tts_polarity),
            ammo: Some(self.ammo),
            trav: self.trav,
            elev: self.elev,
            lase: self.lase,
            dump: self.dump,
            autoload: self.autoload,
            fire: self.fire,
            manual_fire: false,
            coax: self.coax,
            cup_trav: self.cup_trav,
            cup_elev: self.cup_elev,
            fire50: self.fire50,
            extinguish: self.extinguish,
        }
    }
    /// The M113A2's.
    pub fn m113(&self) -> m113::Input {
        m113::Input {
            throttle: Some(self.throttle),
            brake: Some(self.brake),
            steer: Some(self.steer),
            range: Some(self.range),
            park: Some(self.park),
            starter: self.starter,
            fuel_on: Some(self.fuel_on),
            mg_trav: self.mg_trav,
            mg_elev: self.mg_elev,
            fire50: self.fire50,
            ramp: Some(self.ramp),
            vane: Some(self.vane),
            pumps: Some(self.pumps),
            dismount: None,
            mount: None,
        }
    }
    /// `Object.assign(IN, driver.update(dt))`.
    fn assign(&mut self, a: &DriveInput) {
        self.throttle = a.throttle;
        self.brake = a.brake;
        self.steer = a.steer;
        self.range = a.range;
        self.park = a.park;
    }
}

/// `D.hatch` / `D.hatchWant`: 0 shut .. 1 open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hatches {
    pub driver: f64,
    pub loader: f64,
    pub cupola: f64,
    pub cargo: f64,
}
impl Hatches {
    pub const KEYS: [&'static str; 4] = ["driver", "loader", "cupola", "cargo"];
    pub fn get(&self, k: &str) -> f64 {
        match k {
            "driver" => self.driver,
            "loader" => self.loader,
            "cupola" => self.cupola,
            "cargo" => self.cargo,
            _ => f64::NAN,
        }
    }
    pub fn set(&mut self, k: &str, v: f64) {
        match k {
            "driver" => self.driver = v,
            "loader" => self.loader = v,
            "cupola" => self.cupola = v,
            "cargo" => self.cargo = v,
            _ => {}
        }
    }
}

/// `D.proc`: the crew's start-up procedure (the calls already made).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub t: f64,
    pub pw: f64,
    pub off: f64,
    pub calls: Vec<&'static str>,
}

// ------------------------------------------------------------------------------------------------ the host
/// What `ctx` gives the craft beyond the armour world's host and the war's hit interface (`GunneryWorld`, whose
/// `ground` is `ctx.ground` and `is_water` `ctx.isWater`; its `on_hit` / `on_miss` / `solid` are the craft's own).
pub trait ArmorPlayHost: ArmorHost + GunneryWorld {
    /// `say(text, secs)`
    fn say(&mut self, _text: &str, _secs: f64) {}
    /// `ctx.feed(text, kind)`
    fn feed(&mut self, _text: &str, _kind: &str) {}
    /// `crafts.active === D`
    fn is_active(&self) -> bool;
    /// `crafts.active?.kind === 'air'`
    fn active_is_air(&self) -> bool {
        false
    }
    /// `ctx.crewHit(amount, why, at)`: the player was hurt
    fn crew_hit(&mut self, _amount: f64, _why: &str, _at: Option<[f64; 3]>) {}
    /// `ctx.crewKilled(why)`
    fn crew_killed(&mut self, _why: &str) {}
    /// `ctx.unitLost(D, why, me)` (COMMANDER: the fleet's loss)
    fn unit_lost(&mut self, _why: &str, _me: bool) {}
    /// `setTimeout(() => { if (crafts.active === D) ctx.bail(D) }, 600)`: force the player out (a bail-out)
    fn bail_later(&mut self) {}
    /// `ctx.serviceAt(x, z)`: a service point's name there (the field repair), none = none / no such host
    fn service_at(&mut self, _x: f64, _z: f64) -> Option<String> {
        None
    }
    /// `ctx.camZ().position`: the camera (sleep past 900 m)
    fn cam_pos(&self) -> Option<[f64; 3]> {
        None
    }
    /// `ctx.hover()`: the control under the crosshair
    fn hover(&self) -> Option<String> {
        None
    }
    /// `war.surfVel(x, z)` (the deck's velocity: the avatar's)
    fn surf_vel(&mut self, _x: f64, _z: f64) -> Option<[f64; 2]> {
        None
    }
    /// `GR.clearView(x, y, z, pos, D)`: pull the chase camera in front of what hides the vehicle
    fn clear_view(&mut self, _x: f64, _y: f64, _z: f64, _p: &mut [f64; 3]) {}
    /// `fx.explode(x, y, z, scale, { fire: 90, debris, color, shake: 1 })` + `sfx.boom(v)` + `fx.burn(...)` of a wreck
    fn wreck_fx(&mut self, _p: [f64; 3], _big: bool) {}
    /// `sfx.thump(v)` (`sfx.hit()` when there is one: `thump(None)`)
    fn thump(&mut self, _v: Option<f64>) {}
    /// `fx.flash(x, y, z, 0.9)`: the main gun's muzzle flash
    fn flash(&mut self, _p: [f64; 3]) {}
    /// `fx.shake = Math.min(1.5, fx.shake + v)`
    fn add_shake(&mut self, _v: f64) {}
    /// `fx.impact(x, y, z, 'metal')`: a RUNAWAY round on the armour
    fn hit_fx(&mut self, _p: [f64; 3]) {}
    /// the HUD's name of the platform it stands on (`st.plat.type === 'carrier' ? 'ALBATROSS DECK' : st.plat.name || 'DECK'`)
    fn plat_label(&self, _id: u64) -> String {
        "DECK".into()
    }
}

/// The gunnery's world for this craft: the host's war and ground, the houses as `solid`, the crew's calls.
struct GW<'a, H: ArmorPlayHost> {
    h: &'a mut H,
    aw: &'a mut ArmorWorld,
    active: bool,
}
impl<H: ArmorPlayHost> GunneryWorld for GW<'_, H> {
    type Hit = H::Hit;
    fn hit_test(&mut self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<H::Hit> {
        GunneryWorld::hit_test(self.h, x, y, z, side, rad)
    }
    fn hit_dead(&self, t: &H::Hit) -> (bool, bool) {
        self.h.hit_dead(t)
    }
    fn damage(&mut self, t: &H::Hit, dmg: f64, side: u8) {
        self.h.damage(t, dmg, side)
    }
    fn hit_name(&self, t: &H::Hit) -> String {
        self.h.hit_name(t)
    }
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8) {
        self.h.blast(x, y, z, r, dmg, side)
    }
    /// `ground: (x, z) => Math.max(ctx.ground(x, z), 0)`
    fn ground(&mut self, x: f64, z: f64) -> f64 {
        jsmath::max(GunneryWorld::ground(self.h, x, z), 0.0)
    }
    /// `solid`: inside one of the village houses (`AW.houses()`)
    fn solid(&mut self, x: f64, y: f64, z: f64) -> bool {
        self.aw.house_solid(self.h, x, y, z)
    }
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        self.h.is_water(x, z)
    }
    /// `onHit: (t, R) => { if (crafts.active === D && R.cal >= 100) say('COMMANDER: TARGET!...') }`
    fn on_hit(&mut self, t: &H::Hit, r: &Round) {
        if self.active && r.cal >= 100.0 {
            let (dead, dying) = self.h.hit_dead(t);
            self.h.say(
                &format!(
                    "COMMANDER: TARGET!{}",
                    if dead || dying { "  -  DESTROYED" } else { "  -  RE-ENGAGE IF IT STILL STANDS" }
                ),
                1.6,
            );
        }
    }
    /// `onMiss: (R, s) => { if (crafts.active === D && R.cal >= 100) say('COMMANDER: MISSED ...') }`
    fn on_miss(&mut self, r: &Round, over: bool) {
        if self.active && r.cal >= 100.0 {
            self.h.say(&format!("COMMANDER: MISSED  -  {}, RE-LASE", if over { "OVER" } else { "SHORT" }), 1.6);
        }
    }
    fn tracer(&mut self, x: f64, y: f64, z: f64, big: bool) {
        self.h.tracer(x, y, z, big)
    }
    fn impact(&mut self, x: f64, y: f64, z: f64, w: &'static str) {
        self.h.impact(x, y, z, w)
    }
    fn splash(&mut self, x: f64, z: f64) {
        self.h.splash(x, z)
    }
    fn spark(&mut self, p: [f64; 3], v: [f64; 3], life: f64) {
        self.h.spark(p, v, life)
    }
    fn explode(&mut self, x: f64, y: f64, z: f64, scale: f64) {
        self.h.explode(x, y, z, scale)
    }
    fn ear(&mut self) -> Option<[f64; 3]> {
        self.h.ear()
    }
    fn audio_impact(&mut self, big: bool, dist: f64) {
        self.h.audio_impact(big, dist)
    }
}

/// One frame's input: the held keys, the pad, the mouse button, `CTL.state`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmorInput {
    /// the held key codes (`keyDown(code)`)
    pub keys: Vec<String>,
    /// `input.pad` (not keyboard-only): axes, buttons (pressed, value), `xr`
    pub pad: Option<PadIn>,
    /// `input.fire` (the mouse button)
    pub fire: bool,
    /// `ctx.CTL.state` (none = no CTL) and `ctx.hwOn()`
    pub hotas: Option<ArmHotas>,
    pub hw_on: bool,
}
impl ArmorInput {
    fn kd(&self, code: &str) -> bool {
        self.keys.iter().any(|k| k == code)
    }
}
/// `CTL.state` as the craft reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmHotas {
    pub source: String,
    pub stick: Option<[f64; 2]>,
    pub has_pedals: bool,
    pub rudder: f64,
    pub throttle: Option<f64>,
    pub brake_l: f64,
    pub brake_r: f64,
    /// `actions.fire`, `actions.pickle`
    pub fire: bool,
    pub pickle: bool,
    /// `pressed.missile` (this frame's edge)
    pub missile: bool,
}

/// A sound the craft asks the program for (armoraudio.js's one-shots: `snd()?.mainGun()` ...), drained each frame.
#[derive(Clone, Debug, PartialEq)]
pub enum ArmSound {
    /// `a.mainGun()`: the 105 mm fired
    MainGun,
    /// `a.mg(weapon)`: a machine-gun round ('coax' | 'mg50')
    Mg(String),
    /// `a.loaded()`: the breech closed on a round
    Loaded,
    /// `a.impact(big, dist)`: a tree knocked down
    Impact { big: bool, dist: f64 },
    /// `a.click(heavy)`: a switch (heavy: MASTER / turret power)
    Click(bool),
    /// `audio.hatch(shut, mine)`: a hatch slams shut / springs open (the player's craft only)
    Hatch { shut: bool, mine: bool },
}

/// A camera pose as numbers (`D.camera(cam, dt, view)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmCam {
    pub pos: Vector3,
    pub quat: Quaternion,
}

/// The sight picture over the frame (`SG.draw(state)`; none = hidden).
#[derive(Clone, Debug, PartialEq)]
pub enum SightOverlay {
    /// the gunner's M35E1 day sight or the TTS: `{ mode: 'day' | 'tts', fov, note }`
    Sight { tts: bool, fov: f64, note: String },
    /// the 7x50 binoculars
    Binos { fov: f64 },
    /// the chase view: the gun (or the .50) laid on this world point, `ready` the gun's colour, the label beside it
    Chase { point: [f64; 3], ready: bool, label: String },
}

/// `D.hud()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmorHud {
    pub line: String,
    pub hint: String,
    pub weap: String,
    pub fuel: f64,
    pub fuel_label: String,
}

/// `createArmorCraft(ctx, type, id)`: the craft `D`.
pub struct ArmorPlay {
    pub id: String,
    pub ty: &'static str,
    pub m60: bool,
    pub t: AType,
    pub st_rules: Stations,
    pub v: Veh,
    pub seats: Vec<ASeat>,
    pub exists: bool,
    pub dead: bool,
    pub seat: usize,
    /// 'eye' | 'chase'
    pub view: &'static str,
    pub station: bool,
    pub head: [f64; 2],
    pub orbit: [f64; 2],
    /// `D.aim` (yaw, pitch, set)
    pub aim: [f64; 2],
    pub aim_set: bool,
    pub aim_range: Option<f64>,
    pub hatch: Hatches,
    pub hatch_want: Hatches,
    pub contact_t: f64,
    pub binos: bool,
    pub want_run: bool,
    pub proc: Proc,
    pub asleep: bool,
    pub still: f64,
    pub unattended: f64,
    pub low_range: bool,
    pub crank: f64,
    pub wreck_t: f64,
    pub sunk_t: f64,
    pub why: String,
    pub inp: ArmIn,
    /// `AW.env(D)`
    pub env: ArmorEnvState,
    /// `st`: the platform rider
    pub st: Rider,
    pub driver: TrackDriver,
    pub gunnery: Gunnery,
    pub thr_last: Option<f64>,
    pub hw_thr: bool,
    pub pad_prev: Vec<bool>,
    pub fire_tap: bool,
    pub trig_was: bool,
    pub load_req: bool,
    /// `D.slewAz` (the commander's override)
    pub slew_az: Option<f64>,
    pub travel_lock: bool,
    pub rest_t: f64,
    pub rest_off: f64,
    pub chase_p: Option<Vector3>,
    pub inside_cam: bool,
    pub burning: bool,
    pub rep_said: bool,
    /// the one-shot sounds since the program last drained them
    pub sounds: Vec<ArmSound>,
    /// the substep the vehicles are made with (`createM60A3()` default)
    substep: Option<f64>,
}

/// The pieces a call borrows: the shared armour world.
pub struct ArmCtx<'a> {
    pub aw: &'a mut ArmorWorld,
}

fn ev_s(e: &TEvent, k: &str) -> Option<String> {
    e.x.iter().find(|p| p.0 == k).and_then(|p| match &p.1 {
        EvVal::Str(s) => Some(s.clone()),
        _ => None,
    })
}
fn ev_n(e: &TEvent, k: &str) -> Option<f64> {
    e.x.iter().find(|p| p.0 == k).and_then(|p| match &p.1 {
        EvVal::Num(n) => Some(*n),
        _ => None,
    })
}
fn ev_b(e: &TEvent, k: &str) -> bool {
    e.x.iter().find(|p| p.0 == k).is_some_and(|p| match &p.1 {
        EvVal::Bool(b) => *b,
        EvVal::Num(n) => *n != 0.0 && !n.is_nan(),
        EvVal::Str(s) => !s.is_empty(),
        EvVal::Vec3(_) => true,
        EvVal::Null => false,
    })
}
/// `CREW_NAME[who] || who`
fn crew_name(k: &str) -> String {
    match k {
        "driver" => "DRIVER",
        "gunner" => "GUNNER",
        "commander" => "COMMANDER",
        "loader" => "LOADER",
        "troopsL" => "TROOPS (LEFT BENCH)",
        "troopsR" => "TROOPS (RIGHT BENCH)",
        _ => return k.to_string(),
    }
    .to_string()
}
/// `COMP_NAME[id]`
fn comp_name(id: &str) -> Option<&'static str> {
    Some(match id {
        "engine" => "ENGINE",
        "transmission" => "TRANSMISSION",
        "trackL" => "LEFT TRACK",
        "trackR" => "RIGHT TRACK",
        "gun" => "MAIN GUN",
        "breech" => "BREECH",
        "turretDrive" => "TURRET DRIVE",
        "computer" => "BALLISTIC COMPUTER",
        "laser" => "RANGEFINDER",
        "sightDay" => "DAY SIGHT",
        "sightThermal" => "THERMAL SIGHT",
        "radio" => "RADIO",
        "cupola" => "CUPOLA",
        "mg" => ".50 CAL",
        "fuelL" => "LEFT FUEL TANK",
        "fuelR" => "RIGHT FUEL TANK",
        "fuel" => "FUEL TANK",
        "readyAmmo" => "READY RACK",
        "hullAmmo" => "HULL RACK",
        "floorAmmo" => "FLOOR AMMUNITION",
        _ => return None,
    })
}
/// `dmgName(id)`: armordamage.js's parts too.
pub fn dmg_name(id: &str) -> String {
    if let Some(n) = comp_name(id) {
        return n.into();
    }
    let b = id.as_bytes();
    if b.len() == 4 && id.starts_with("rw") && (b[2] == b'L' || b[2] == b'R') && b[3].is_ascii_digit() {
        return format!("{} ROAD WHEEL {}", if b[2] == b'L' { "LEFT" } else { "RIGHT" }, (b[3] - b'0') as u32 + 1);
    }
    match id {
        "finalL" => "LEFT FINAL DRIVE".into(),
        "finalR" => "RIGHT FINAL DRIVE".into(),
        "stab" => "STABILISER".into(),
        _ => id.to_uppercase(),
    }
}
fn ammo_name(id: &str) -> &'static str {
    round_of(id).name
}
fn ammo_short(id: &str) -> &'static str {
    round_of(id).short
}
/// A round id as the static the vehicles keep.
fn ammo_id(id: &str) -> &'static str {
    round_of(id).id
}
/// JS `String(n)` of a whole number.
fn js_int(v: f64) -> String {
    ngc_core::jsutil::js_num_str(v)
}

impl ArmorPlay {
    /// `createArmorCraft(ctx, type, id)` (`newSim()` included); `rnd` = `Math.random` for the M60A3's dice (Halon).
    pub fn new(ty: &str, id: &str, self_id: u64, rnd: Rnd) -> ArmorPlay {
        let m60 = ty == "m60";
        let t = atype(ty);
        let ty: &'static str = if m60 { "m60" } else { "m113" };
        let v = Self::make_veh(m60, None, rnd);
        let driver = Self::make_driver(&v, &t, m60);
        let mut d = ArmorPlay {
            id: id.into(),
            ty,
            m60,
            seats: t.seats.clone(),
            t,
            st_rules: Stations::new(ty),
            v,
            exists: false,
            dead: false,
            seat: 0,
            view: "eye",
            station: false,
            head: [0.0, 0.0],
            orbit: [0.0, 0.22],
            aim: [0.0, 0.0],
            aim_set: false,
            aim_range: None,
            hatch: Hatches { driver: 1.0, loader: 1.0, cupola: 1.0, cargo: 0.0 },
            hatch_want: Hatches { driver: 1.0, loader: 1.0, cupola: 1.0, cargo: 0.0 },
            contact_t: 0.0,
            binos: false,
            want_run: false,
            proc: Proc::default(),
            asleep: false,
            still: 0.0,
            unattended: 0.0,
            low_range: false,
            crank: 0.0,
            wreck_t: 0.0,
            sunk_t: 0.0,
            why: String::new(),
            inp: ArmIn::default(),
            env: ArmorEnvState::new(Some(self_id)),
            st: Rider::default(),
            driver,
            gunnery: Gunnery::new(),
            thr_last: None,
            hw_thr: false,
            pad_prev: Vec::new(),
            fire_tap: false,
            trig_was: false,
            load_req: false,
            slew_az: None,
            travel_lock: false,
            rest_t: 0.0,
            rest_off: 0.0,
            chase_p: None,
            inside_cam: false,
            burning: false,
            rep_said: false,
            sounds: Vec::new(),
            substep: None,
        };
        d.reset_inp();
        d
    }
    fn make_veh(m60: bool, substep: Option<f64>, rnd: Rnd) -> Veh {
        let mut v = if m60 {
            Veh::M60(Box::new(M60A3::new(None, substep, rnd)))
        } else {
            Veh::M113(Box::new(M113::new(None, None, substep)))
        };
        v.fm_mut().h = 1.0 / 120.0;
        v
    }
    fn make_driver(v: &Veh, t: &AType, m60: bool) -> TrackDriver {
        let mut d = TrackDriver::new(
            v.fm(),
            DriverOpts {
                half_w: Some(t.w / 2.0),
                half_l: Some(t.l / 2.0),
                push: Some(if m60 { 2.2e5 } else { 0.0 }),
                ..DriverOpts::default()
            },
        );
        d.hold();
        d
    }
    /// `IN.ammo = 'M735'; IN.sight = 'day'; IN.stab = true; IN.ramp = false; IN.vane = false; IN.pumps = false;`
    fn reset_inp(&mut self) {
        self.inp.ammo = "M735";
        self.inp.sight = "day";
        self.inp.stab = true;
        self.inp.ramp = false;
        self.inp.vane = false;
        self.inp.pumps = false;
    }
    /// `newSim()`: a fresh vehicle and AI driver.
    pub fn new_sim(&mut self, rnd: Rnd) {
        self.v = Self::make_veh(self.m60, self.substep, rnd);
        self.driver = Self::make_driver(&self.v, &self.t, self.m60);
        self.reset_inp();
    }
    pub fn fm(&self) -> &TrackSim {
        self.v.fm()
    }
    fn heading(&self) -> f64 {
        self.v.fm().attitude().0
    }
    /// `crewOk(k)`: the crewman is not dead (no such component: fine).
    pub fn crew_ok(&self, k: &str) -> bool {
        match self.v.armor().comps.iter().find(|c| c.id == k) {
            None => true,
            Some(c) => c.hp > 0.0,
        }
    }
    fn dir_hull(&self, wx: f64, wy: f64, wz: f64) -> [f64; 3] {
        let r = &self.v.fm().r;
        [r[0] * wx + r[3] * wy + r[6] * wz, r[1] * wx + r[4] * wy + r[7] * wz, r[2] * wx + r[5] * wy + r[8] * wz]
    }
    fn hull_dir(&self, bx: f64, by: f64, bz: f64) -> [f64; 3] {
        let r = &self.v.fm().r;
        [r[0] * bx + r[1] * by + r[2] * bz, r[3] * bx + r[4] * by + r[5] * bz, r[6] * bx + r[7] * by + r[8] * bz]
    }
    /// `dirYP(d)`: a world direction as yaw / pitch.
    fn dir_yp(d: &[f64; 3]) -> [f64; 2] {
        [jsmath::atan2(-d[0], -d[2]), jsmath::asin(clamp(d[1], -1.0, 1.0))]
    }
    /// `azelDir(az, el)`: the world direction of a hull-relative azimuth (+ left) / elevation.
    fn azel_dir(&self, az: f64, el: f64) -> [f64; 3] {
        self.hull_dir(-jsmath::sin(az) * jsmath::cos(el), jsmath::sin(el), -jsmath::cos(az) * jsmath::cos(el))
    }
    fn view<'a, H: ArmorPlayHost>(aw: &'a mut ArmorWorld, h: &'a mut H, e: &'a mut ArmorEnvState) -> ArmorEnvView<'a> {
        ArmorEnvView { aw, h, e }
    }

    // ---------------------------------------------------------------- spawning, entering, leaving
    /// `D.spawnAt({ x, z, yaw, state })`: 'cold' (default) or 'hot'.
    pub fn spawn_at<H: ArmorPlayHost>(
        &mut self,
        c: &mut ArmCtx,
        h: &mut H,
        x: f64,
        z: f64,
        yaw: f64,
        hot: bool,
        rnd: Rnd,
    ) {
        self.new_sim(rnd);
        Self::view(c.aw, h, &mut self.env).prep(x, z);
        {
            let mut env = Self::view(c.aw, h, &mut self.env);
            let o = ResetOpts { range: Some("N"), park: Some(true), running: Some(hot), ..ResetOpts::default() };
            match &mut self.v {
                Veh::M60(v) => v.reset(x, z, yaw, Some(&mut env), &o, !hot),
                Veh::M113(v) => v.reset(x, z, yaw, Some(&mut env), &o, false, false, false),
            }
        }
        self.inp.master = hot;
        self.inp.power = hot;
        self.inp.fuel_on = true;
        self.want_run = hot;
        self.proc = Proc { t: 0.0, pw: 0.0, off: 0.0, calls: if hot { vec!["stab"] } else { Vec::new() } };
        self.st.plat = None;
        self.st.loc = None;
        c.aw.settle(h, self.v.fm(), &mut self.st);
        if self.m60 {
            let w = self.v.m60().muzzle();
            let g = Self::view(c.aw, h, &mut self.env).height_at(w[0], w[2]);
            if w[1] < g + 0.6 {
                let v = self.v.m60_mut();
                let e = jsmath::min(0.34, jsmath::atan2(g + 1.0 - w[1], 6.0) + 0.05);
                v.los_el = e;
                v.el = e;
            }
        }
        self.exists = true;
        self.dead = false;
        self.asleep = false;
        self.still = 0.0;
        self.wreck_t = 0.0;
        self.sunk_t = 0.0;
        self.why.clear();
        self.low_range = false;
        self.crank = 0.0;
        self.burning = false;
        self.gunnery.clear();
    }
    /// `D.stow()`.
    pub fn stow(&mut self) {
        self.exists = false;
        self.driver.hold();
    }
    /// `D.enter(seat, from)`.
    pub fn enter<H: ArmorPlayHost>(&mut self, h: &mut H, seat: usize) -> bool {
        if !self.exists {
            return false;
        }
        if self.dead {
            h.say(
                &format!(
                    "THE {} IS A WRECK{}",
                    self.t.label,
                    if self.why.is_empty() { String::new() } else { format!("  -  {}", self.why) }
                ),
                1.6,
            );
            return false;
        }
        self.seat = seat;
        self.view = "eye";
        self.station = false;
        self.head = [0.0, 0.0];
        self.orbit[0] = 0.0;
        self.aim_set = false;
        self.asleep = false;
        self.unattended = 0.0;
        let s = self.seats[seat].clone();
        if let (Some(tr), Veh::M113(v)) = (s.troop, &mut self.v) {
            v.seats[tr] = false;
        }
        if let Some(hk) = s.hatch {
            self.hatch.set(hk, 1.0);
            self.hatch_want.set(hk, if s.role == "loader" || (!self.m60 && s.role == "commander") { 1.0 } else { 0.0 });
        }
        self.binos = false;
        let (running, flooded) = (self.v.fm().eng.running, self.v.fm().eng.flooded);
        if !running && !flooded {
            self.start_up();
        }
        let cold = !running && s.role == "driver";
        let mid = if cold {
            format!("  ·  {}START: I (OR CLICK THE SWITCHES)", if self.inp.master { "" } else { "MASTER ON, " })
        } else if !running {
            "  ·  THE CREW IS STARTING UP".into()
        } else {
            String::new()
        };
        h.say(&format!("{}  -  {}{mid}  ·  {}", self.t.label, s.label, Self::hint_short(&s)), 2.6);
        true
    }
    /// `D.setSeat(i)`.
    pub fn set_seat(&mut self, i: usize) -> bool {
        if i >= self.seats.len() {
            return false;
        }
        let was = self.seats[self.seat].troop;
        let s = self.seats[i].clone();
        if let Veh::M113(v) = &mut self.v {
            if let Some(tr) = was {
                v.seats[tr] = true;
            }
            if let Some(tr) = s.troop {
                v.seats[tr] = false;
            }
        }
        self.seat = i;
        self.station = false;
        self.head = [0.0, 0.0];
        self.aim_set = false;
        if s.hatch.is_some() && s.role == "loader" {
            self.hatch_want.loader = 1.0;
        }
        if s.hatch.is_some() && !self.m60 && s.role == "commander" {
            self.hatch_want.cupola = 1.0;
        }
        self.binos = false;
        true
    }
    /// `D.canExit()`: '' or why not.
    pub fn can_exit(&self) -> String {
        if self.dead {
            return String::new();
        }
        let v = self.v.fm().out.fwd.abs();
        if v > 1.5 && !self.v.fm().water.afloat {
            return format!("STOP FIRST  -  {} km/h", js_int(jsmath::round(v * 3.6)));
        }
        String::new()
    }
    /// `D.exit()`.
    pub fn exit(&mut self) {
        let s = self.seats[self.seat].clone();
        if let (Some(tr), Veh::M113(v)) = (s.troop, &mut self.v) {
            v.seats[tr] = true;
        }
        let i = &mut self.inp;
        i.fire = false;
        i.coax = false;
        i.fire50 = false;
        i.trav = 0.0;
        i.elev = 0.0;
        i.cup_trav = 0.0;
        i.cup_elev = 0.0;
        i.mg_trav = 0.0;
        i.mg_elev = 0.0;
        if self.driver.state != "driving" {
            i.throttle = 0.0;
            i.steer = 0.0;
            i.brake = 1.0;
        }
        if let Some(hk) = s.hatch {
            self.hatch_want.set(hk, 1.0);
            self.hatch.set(hk, jsmath::max(self.hatch.get(hk), 0.7));
        }
        self.unattended = 0.0;
        self.binos = false;
    }
    /// `crafts.toWorld(D, p)` over `D.frame` (origin, heading).
    pub fn to_world(&self, p: &[f64; 3]) -> [f64; 4] {
        let o = self.v.fm().origin();
        let yaw = self.heading();
        let (c, s) = (jsmath::cos(yaw), jsmath::sin(yaw));
        [o[0] + p[0] * c + p[2] * s, o[1] + p[1], o[2] - p[0] * s + p[2] * c, yaw]
    }
    /// `D.exitSpots()`: [x, y, z, yaw] by the player's own hatch first; last, off the roof.
    pub fn exit_spots(&self) -> Vec<[f64; 4]> {
        let mut order = vec![self.seat];
        order.extend((0..self.seats.len()).filter(|&i| i != self.seat));
        let o = self.v.fm().origin();
        let mut out = Vec::new();
        for i in order {
            let s = &self.seats[i];
            if i != self.seat && s.troop.is_some() && i > 2 {
                continue;
            }
            let w = self.to_world(&s.exit);
            out.push([w[0], o[1], w[2], w[3]]);
        }
        out.push([o[0], o[1] + self.t.h * 0.75, o[2], self.heading()]);
        out
    }

    // ---------------------------------------------------------------- reading the player
    fn btn(pad: &PadIn, i: usize) -> bool {
        pad.buttons.get(i).is_some_and(|b| b.0 || b.1 > 0.5)
    }
    fn pad_edge(&self, pad: &PadIn, i: usize) -> bool {
        Self::btn(pad, i) && !self.pad_prev.get(i).copied().unwrap_or(false)
    }
    /// `readDriving(dt, input)`: false when the AI driver keeps driving.
    fn read_driving(&mut self, dt: f64, i: &ArmorInput) -> bool {
        let s = self.seats[self.seat].clone();
        let ds = s.role == "driver";
        let pad = i.pad.as_ref();
        let fwd = i.kd("KeyW") || (ds && i.kd("ArrowUp"));
        let back = i.kd("KeyS") || (ds && i.kd("ArrowDown"));
        let mut steer = (if i.kd("KeyD") || (ds && i.kd("ArrowRight")) { 1.0 } else { 0.0 })
            - (if i.kd("KeyA") || (ds && i.kd("ArrowLeft")) { 1.0 } else { 0.0 });
        let mut thr = if fwd { 1.0 } else { 0.0 };
        let mut brk = if i.kd("Space") { 1.0 } else { 0.0 };
        let mut rev = back;
        let mut analog = false;
        if let Some(p) = pad {
            let a0 = p.axes.first().copied().unwrap_or(0.0);
            let ax = if a0.abs() > 0.15 { a0 } else { 0.0 };
            if ax != 0.0 {
                steer = ax;
                analog = true;
            }
            let a1 = p.axes.get(1).copied().unwrap_or(f64::NAN);
            let rt = if p.xr { jsmath::max(0.0, -a1) } else { p.buttons.get(7).map_or(0.0, |b| b.1) };
            let lt = if p.xr { jsmath::max(0.0, a1) } else { p.buttons.get(6).map_or(0.0, |b| b.1) };
            if rt > 0.05 {
                thr = jsmath::max(thr, rt);
            }
            if lt > 0.05 {
                rev = true;
            }
            if Self::btn(p, 0) {
                brk = 1.0;
            }
        }
        if let (true, Some(cs)) = (i.hw_on, &i.hotas) {
            if !cs.source.is_empty() && cs.source != "NONE" {
                if let (true, Some(st)) = (ds, cs.stick) {
                    if st[0].abs() > 0.05 {
                        steer = st[0];
                        analog = true;
                    }
                }
                if cs.has_pedals && cs.rudder.abs() > 0.05 {
                    steer = cs.rudder;
                    analog = true;
                }
                if let Some(t) = cs.throttle {
                    if self.thr_last.is_none() {
                        self.thr_last = Some(t);
                    }
                    if (t - self.thr_last.unwrap()).abs() > 0.03 || self.hw_thr {
                        self.hw_thr = true;
                        self.thr_last = Some(t);
                        thr = jsmath::max(thr, t);
                    }
                }
                let br = jsmath::max(cs.brake_l, cs.brake_r);
                if br > 0.05 {
                    brk = jsmath::max(brk, br);
                }
            }
        }
        let any = thr > 0.02 || rev || steer.abs() > 0.02 || brk > 0.0;
        if any && self.driver.state == "driving" {
            self.driver.hold();
        }
        if !any && self.driver.state == "driving" {
            return false;
        }
        if !self.crew_ok("driver") {
            self.inp.throttle = 0.0;
            self.inp.brake = 0.3;
            self.inp.steer = 0.0;
            return true;
        }
        let fm = self.v.fm();
        let kmh = fm.out.fwd.abs() * 3.6;
        let steer_max = if i.kd("ShiftRight") || analog {
            1.0
        } else {
            jsmath::max(self.t.steer_floor, 1.0 - kmh / self.t.steer_kmh)
        };
        let sm = |v: f64, t: f64, r: f64| v + clamp(t - v, -r * dt, r * dt);
        let v = fm.out.fwd;
        let mut want_thr = 0.0;
        let mut want_range = self.inp.range;
        if rev && !fwd && thr < 0.05 {
            if v > 0.6 {
                brk = 1.0;
            } else {
                want_range = "R";
                want_thr = match pad {
                    Some(p) if p.xr => jsmath::max(0.5, p.axes.get(1).copied().unwrap_or(f64::NAN)),
                    Some(p) if p.buttons.get(6).is_some() => jsmath::max(0.5, p.buttons[6].1),
                    _ => 0.7,
                };
            }
        } else if thr > 0.02 {
            if v < -0.6 {
                brk = 1.0;
            } else {
                want_range = if self.low_range { self.t.low } else { self.t.fwd };
                want_thr = thr;
            }
        }
        if steer.abs() > 0.05 && want_thr == 0.0 && v.abs() < 1.5 && brk == 0.0 {
            if self.m60 {
                want_range = "N";
                want_thr = 0.5;
            } else {
                want_range = if self.low_range { self.t.low } else { self.t.fwd };
                want_thr = 0.35;
            }
        }
        self.inp.throttle = sm(self.inp.throttle, want_thr, if want_thr > self.inp.throttle { 1.6 } else { 4.0 });
        self.inp.steer = sm(self.inp.steer, clamp(steer, -1.0, 1.0) * steer_max, 3.0);
        self.inp.brake = brk;
        if want_thr > 0.0 {
            self.inp.range = want_range;
            self.inp.park = false;
            self.still = 0.0;
        } else if v.abs() < 0.4 {
            self.still += dt;
            if self.still > 0.8 {
                self.inp.park = true;
                self.inp.range = "N";
            }
        } else {
            self.still = 0.0;
        }
        true
    }
    /// `handle(err, G, max)`: a power control handle's command for an error (the inverse of its |i|^1.6 shaping).
    fn handle(err: f64, g: f64, max: f64) -> f64 {
        let r = clamp(err * g / max, -1.0, 1.0);
        jsmath::sign(r) * jsmath::pow(r.abs(), 1.0 / 1.6)
    }
    fn head_out(&self, s: &ASeat) -> bool {
        s.hatch.is_some_and(|k| self.hatch.get(k) > 0.6)
    }
    /// `lookingAbout(s)`: the commander buttoned up, looking about the cupola at its controls (E).
    fn looking_about(&self, s: &ASeat) -> bool {
        s.role == "commander" && self.station && !self.head_out(s)
    }
    /// `readTurret(dt, input)`.
    fn read_turret<H: ArmorPlayHost>(&mut self, c: &mut ArmCtx, h: &mut H, i: &ArmorInput) {
        let s = self.seats[self.seat].clone();
        let pad = i.pad.as_ref();
        let cs = if i.hw_on { i.hotas.as_ref() } else { None };
        {
            let n = &mut self.inp;
            n.trav = 0.0;
            n.elev = 0.0;
            n.cup_trav = 0.0;
            n.cup_elev = 0.0;
            n.mg_trav = 0.0;
            n.mg_elev = 0.0;
            n.fire = false;
            n.coax = false;
            n.fire50 = false;
            n.autoload = Some(true);
        }
        let ka = (if i.kd("ArrowRight") { 1.0 } else { 0.0 }) - (if i.kd("ArrowLeft") { 1.0 } else { 0.0 });
        let ke = (if i.kd("ArrowUp") { 1.0 } else { 0.0 }) - (if i.kd("ArrowDown") { 1.0 } else { 0.0 });
        let slow = if i.kd("ShiftLeft") { 0.25 } else { 1.0 };
        let mut ra = ka * slow;
        let mut re = ke * slow;
        if let Some(p) = pad {
            let x = p.axes.get(2).copied().unwrap_or(0.0);
            let y = p.axes.get(3).copied().unwrap_or(0.0);
            let x = if x.is_nan() { 0.0 } else { x };
            let y = if y.is_nan() { 0.0 } else { y };
            if x.abs() > 0.15 {
                ra = x * x.abs();
            }
            if y.abs() > 0.15 {
                re = -y * y.abs();
            }
        }
        if let Some(cs) = cs {
            if cs.source == "HOTAS" && s.role != "driver" {
                if let Some(st) = cs.stick {
                    if st[0].abs() > 0.05 {
                        ra = st[0];
                    }
                    if st[1].abs() > 0.05 {
                        re = -st[1];
                    }
                }
            }
        }
        let manual = ra != 0.0 || re != 0.0;
        let trig = i.fire || self.fire_tap || pad.is_some_and(|p| Self::btn(p, 5)) || cs.is_some_and(|c| c.fire);
        if self.fire_tap && !i.fire {
            self.trig_was = false;
        }
        self.fire_tap = false;
        let second = i.kd("KeyG") || pad.is_some_and(|p| Self::btn(p, 4)) || cs.is_some_and(|c| c.pickle);
        if s.role == "gunner" && self.m60 {
            let cur = Self::dir_yp(&self.v.m60().sight_dir());
            if !self.aim_set || manual {
                self.aim = cur;
                self.aim_set = true;
            }
            let v = self.v.m60();
            if manual {
                self.inp.trav = ra;
                self.inp.elev = re;
            } else {
                self.inp.trav =
                    -Self::handle(wrap(self.aim[0] - cur[0]), 6.0, if v.hyd_p > 0.5 { 22.5 * D2R } else { 2.2 * D2R });
                self.inp.elev =
                    Self::handle(self.aim[1] - cur[1], 6.0, if v.hyd_p > 0.5 { 4.0 * D2R } else { 0.9 * D2R });
            }
            let lp = v.los_el;
            if (lp >= 20.0 * D2R - v.fc.se - 1e-3 && self.aim[1] > cur[1])
                || (lp <= -10.0 * D2R + 1e-3 && self.aim[1] < cur[1])
            {
                self.aim[1] = cur[1];
            }
            let w = v.muzzle();
            if w[1] < c.aw.terrain(h, w[0], w[2]) + 0.4 {
                if self.aim[1] < cur[1] {
                    self.aim[1] = cur[1];
                }
                if self.inp.elev < 0.0 {
                    self.inp.elev = 0.0;
                }
            }
            if trig && !self.trig_was {
                let g = &self.v.m60().gun;
                if g.state == "ready" {
                    self.inp.fire = true;
                } else {
                    let t = if g.state == "loading" {
                        format!("LOADER: {} - LOADING", ammo_short(g.round.unwrap_or("M735")))
                    } else {
                        "GUN EMPTY".into()
                    };
                    h.say(&t, 0.9);
                }
            }
            self.trig_was = trig;
            self.inp.coax = second;
            if let Some(p) = pad {
                if self.pad_edge(p, 2) {
                    self.inp.lase = true;
                }
            }
            if cs.is_some_and(|c| c.missile) {
                self.inp.lase = true;
            }
            if let Some(p) = pad {
                if self.pad_edge(p, 3) {
                    self.toggle_sight(h);
                }
            }
        } else if s.role == "loader" && self.m60 {
            self.inp.autoload = Some(false);
            if (trig && !self.trig_was) || self.load_req {
                self.load_req = false;
                let v = self.v.m60();
                if v.gun.state == "empty" {
                    if v.ammo_count(self.inp.ammo) > 0.0 {
                        self.inp.autoload = Some(true);
                        h.say(&format!("LOADING {}", ammo_name(self.inp.ammo)), 1.2);
                    } else {
                        h.say(&format!("NO {} LEFT  -  Q FOR ANOTHER ROUND", ammo_short(self.inp.ammo)), 1.4);
                    }
                } else {
                    h.say(
                        if v.gun.state == "loading" { "STILL RAMMING THE ROUND" } else { "THE GUN IS ALREADY UP" },
                        1.0,
                    );
                }
            }
            self.trig_was = trig;
        } else if self.looking_about(&s) {
            self.trig_was = trig;
            self.aim_set = false;
        } else if s.role == "commander" && self.m60 && self.hatch.cupola > 0.6 {
            self.inp.cup_trav = clamp(ra, -1.0, 1.0);
            self.inp.cup_elev = clamp(re, -1.0, 1.0);
            if trig && !self.trig_was {
                h.say("THE M85 FIRES FROM INSIDE THE CUPOLA  -  H TO BUTTON UP", 1.4);
            }
            self.trig_was = trig;
            self.aim_set = false;
        } else if s.role == "commander" {
            let (az, el) = match &self.v {
                Veh::M60(v) => (v.az + v.mg50.az, v.mg50.el),
                Veh::M113(v) => (v.mg.az, v.mg.el),
            };
            let cur = Self::dir_yp(&self.azel_dir(az, el));
            if !self.aim_set || manual {
                self.aim = cur;
                self.aim_set = true;
            }
            let m60 = self.m60;
            let ta =
                if manual { ra } else { -Self::handle(wrap(self.aim[0] - cur[0]), 5.0, if m60 { 0.6 } else { 0.8 }) };
            let te = if manual { re } else { Self::handle(self.aim[1] - cur[1], 5.0, if m60 { 0.4 } else { 0.5 }) };
            if m60 {
                self.inp.cup_trav = clamp(ta, -1.0, 1.0);
                self.inp.cup_elev = clamp(te, -1.0, 1.0);
            } else {
                self.inp.mg_trav = clamp(ta, -1.0, 1.0);
                self.inp.mg_elev = clamp(te, -1.0, 1.0);
            }
            let lim = if m60 { [-0.26, 1.05] } else { [-0.17, 0.9] };
            if (el >= lim[1] - 1e-3 && self.aim[1] > cur[1]) || (el <= lim[0] + 1e-3 && self.aim[1] < cur[1]) {
                self.aim[1] = cur[1];
            }
            self.inp.fire50 = trig;
        }
        if let Some(p) = pad {
            self.pad_prev = p.buttons.iter().map(|b| b.0 || b.1 > 0.5).collect();
        }
    }
    fn toggle_sight<H: ArmorPlayHost>(&mut self, h: &mut H) {
        self.inp.sight = if self.inp.sight == "day" { "tts" } else { "day" };
        let t = if self.inp.sight == "tts" {
            format!(
                "TTS THERMAL {}X{}",
                js_int(self.inp.tts_mag),
                if self.v.m60().tts_cool < 0.95 { "  -  COOLING" } else { "" }
            )
        } else {
            "M35E1 DAY SIGHT 8X".into()
        };
        h.say(&t, 1.1);
    }

    // ---------------------------------------------------------------- the crew's procedures, the step
    /// `startUp()`.
    pub fn start_up(&mut self) {
        self.want_run = true;
        self.inp.fuel_on = true;
        self.proc.t = 0.0;
        self.proc.calls.clear();
        self.proc.pw = 0.0;
    }
    fn call<H: ArmorPlayHost>(&mut self, h: &mut H, active: bool, k: &'static str, t: &str, d: f64) {
        if !self.proc.calls.contains(&k) {
            self.proc.calls.push(k);
            if active {
                h.say(t, d);
            }
        }
    }
    /// `crewProc(dt, active)`: each crewman his part of the start-up; unattended, the crew shuts down.
    fn crew_proc<H: ArmorPlayHost>(&mut self, h: &mut H, dt: f64, active: bool) {
        let me = if active { Some(self.seats[self.seat].role) } else { None };
        self.proc.t += dt;
        if self.want_run && !self.dead {
            if me != Some("driver") && self.crew_ok("driver") {
                if !self.inp.master {
                    if self.proc.t > 0.8 {
                        self.inp.master = true;
                        self.proc.t = 0.0;
                        self.sounds.push(ArmSound::Click(true));
                        self.call(h, active, "master", "DRIVER: MASTER ON", 1.4);
                    }
                } else if !self.v.fm().eng.running && !self.v.fm().eng.flooded && self.crank <= 0.0 && self.proc.t > 1.2
                {
                    self.crank = 5.0;
                    self.inp.fuel_on = true;
                    self.proc.t = 0.0;
                    self.call(h, active, "start", "DRIVER: STARTING", 1.4);
                }
            }
            if self.m60 && self.v.fm().eng.running && !self.inp.power {
                if me != Some("gunner") && self.crew_ok("gunner") {
                    self.proc.pw += dt;
                    if self.proc.pw > 1.5 {
                        self.inp.power = true;
                        self.proc.pw = 0.0;
                        self.sounds.push(ArmSound::Click(true));
                        self.call(h, active, "power", "GUNNER: TURRET POWER ON  -  STAB RUNNING UP", 1.4);
                    }
                } else if me == Some("gunner") {
                    self.call(
                        h,
                        active,
                        "powerHint",
                        "TURRET POWER OFF  -  I (OR E: THE SWITCH ON THE RIGHT WALL)",
                        2.4,
                    );
                }
            }
        }
        if self.m60 && self.inp.power && self.v.m60().hyd_p > 0.5 && self.v.m60().gyro >= 1.0 {
            self.call(h, active, "stab", "GUNNER: STAB UP", 1.4);
        }
        if !self.want_run && !self.v.fm().eng.running && !active {
            self.proc.off += dt;
            if self.proc.off > 6.0 && (self.inp.master || self.inp.power) {
                self.inp.master = false;
                self.inp.power = false;
            }
        } else {
            self.proc.off = 0.0;
        }
    }
    /// `step(dt, active)`.
    fn step<H: ArmorPlayHost>(
        &mut self,
        c: &mut ArmCtx,
        h: &mut H,
        dt: f64,
        active: bool,
        rnd: &mut dyn FnMut() -> f64,
    ) {
        self.v.fm_mut().h = if active || self.driver.state == "driving" { 1.0 / 240.0 } else { 1.0 / 120.0 };
        self.contact(h, dt, active);
        self.crew_proc(h, dt, active);
        if self.crank > 0.0 {
            let fm = self.v.fm();
            let up = fm.eng.running && fm.eng.w * 9.549 > fm.p.engine.stall_rpm + 80.0;
            self.crank -= dt;
            self.inp.starter = !up && !fm.eng.flooded && self.inp.master;
            if up || self.crank <= 0.0 {
                self.crank = 0.0;
                self.inp.starter = false;
            }
        } else {
            self.inp.starter = false;
        }
        if !active {
            if self.driver.state == "driving" || self.driver.state == "arrived" {
                let a = {
                    let mut env = Self::view(c.aw, h, &mut self.env);
                    self.driver.update(self.v.fm(), Some(&mut env), dt)
                };
                self.inp.assign(&a);
            } else {
                self.inp.throttle = 0.0;
                self.inp.steer = 0.0;
                self.inp.brake = if self.v.fm().out.fwd.abs() > 0.3 { 1.0 } else { 0.0 };
                if self.v.fm().out.fwd.abs() < 0.4 {
                    self.inp.park = true;
                    self.inp.range = "N";
                }
            }
            let n = &mut self.inp;
            n.trav = 0.0;
            n.elev = 0.0;
            n.cup_trav = 0.0;
            n.cup_elev = 0.0;
            n.mg_trav = 0.0;
            n.mg_elev = 0.0;
            n.fire = false;
            n.coax = false;
            n.fire50 = false;
            n.autoload = Some(true);
            self.unattended += dt;
            if self.unattended > 40.0 && self.v.fm().eng.running && self.driver.state != "driving" {
                self.inp.fuel_on = false;
                self.want_run = false;
            }
        } else {
            self.unattended = 0.0;
        }
        let player_gunner = active && self.seats[self.seat].role == "gunner";
        if self.m60 && self.driver.state == "driving" && !player_gunner {
            let v = self.v.m60();
            self.inp.stab = false;
            self.inp.trav = clamp(v.los_az * 3.0, -1.0, 1.0);
            self.inp.elev = clamp((0.16 - v.los_el) * 5.0, -1.0, 1.0);
            self.travel_lock = true;
        } else if self.travel_lock && (player_gunner || self.driver.state != "driving") {
            self.inp.stab = true;
            self.travel_lock = false;
        }
        if self.m60 {
            if let Some(sa) = self.slew_az {
                if self.v.m60().hyd_p < 0.5 || player_gunner || self.dead {
                    self.slew_az = None;
                } else {
                    let v = self.v.m60_mut();
                    let err = wrap(sa - v.az);
                    self.inp.trav = clamp(-err * 4.0, -1.0, 1.0);
                    v.mg50.az = err;
                    if err.abs() < 0.004 {
                        self.slew_az = None;
                        if active {
                            h.say("GUNNER: IDENTIFIED", 1.2);
                        }
                    }
                }
            }
        }
        if !self.inp.fuel_on && !self.v.fm().eng.running && self.crank > 0.0 {
            self.inp.fuel_on = true;
        }
        let o = self.v.fm().origin();
        Self::view(c.aw, h, &mut self.env).prep(o[0], o[2]);
        c.aw.carry(h, self.v.fm_mut(), &mut self.st);
        let mut evs: Vec<TEvent> = {
            let mut env = Self::view(c.aw, h, &mut self.env);
            match &mut self.v {
                Veh::M60(v) => {
                    let inp = self.inp.m60();
                    v.step(dt, &mut env, &inp).to_vec()
                }
                Veh::M113(v) => {
                    let inp = self.inp.m113();
                    v.step(dt, &mut env, &inp).to_vec()
                }
            }
        };
        // the field repair at a service point (a friendly pad, the carrier), standing still: parts, tracks, fuel
        if self.v.fm().out.fwd.abs() < 0.3 && !self.dead {
            if let Some(sv) = h.service_at(o[0], o[2]) {
                let w = self.v.repair(dt);
                let fm = self.v.fm_mut();
                fm.eng.fuel = jsmath::min(fm.p.fuel_l.unwrap_or(fm.eng.fuel), fm.eng.fuel + 40.0 * dt);
                if w && !self.rep_said {
                    self.rep_said = true;
                    if h.is_active() {
                        h.say(&format!("{sv}  -  THE CREW AND THE FITTERS ARE ON IT (STAY STILL)"), 2.0);
                    }
                } else if !w && self.rep_said {
                    self.rep_said = false;
                    if h.is_active() {
                        h.say("REPAIRS COMPLETE", 1.5);
                    }
                }
            }
        }
        c.aw.settle(h, self.v.fm(), &mut self.st);
        self.inp.lase = false;
        self.inp.dump = false;
        self.inp.extinguish = false;
        // the gun pushed into a house wall or a tree, or the tank barely moving: the barrel is not bent
        if self.m60 && evs.iter().any(|e| e.ty == "gunDug") {
            let w = self.v.m60().muzzle();
            if w[1] > c.aw.terrain(h, w[0], w[2]) + 0.15 || self.v.fm().out.fwd.abs() < 1.5 {
                if let Some(g) = self.v.armor_mut().comps.iter_mut().find(|c| c.id == "gun") {
                    g.hp = jsmath::min(1.0, g.hp + 0.25);
                }
                let mut i = evs.len();
                while i > 0 {
                    i -= 1;
                    if evs[i].ty == "component" && ev_s(&evs[i], "id").as_deref() == Some("gun") {
                        evs.remove(i);
                    }
                }
            }
        }
        for e in &evs {
            self.on_event(c, h, e, active, rnd);
        }
        let o = self.v.fm().origin();
        if o[1] + self.t.h * 0.8 < -0.3 && !self.dead {
            self.sunk_t += dt;
            if self.sunk_t > 4.0 {
                self.wreck(h, "SANK", false);
            }
        } else {
            self.sunk_t = 0.0;
        }
    }
    fn tell<H: ArmorPlayHost>(&self, h: &mut H, active: bool, t: &str, s: f64, kind: Option<&str>) {
        if active {
            h.say(t, s);
        } else if let Some(k) = kind {
            h.feed(&format!("{}: {t}", self.t.short), k);
        }
    }
    /// `onEvent(e, active)`.
    fn on_event<H: ArmorPlayHost>(
        &mut self,
        c: &mut ArmCtx,
        h: &mut H,
        e: &TEvent,
        active: bool,
        rnd: &mut dyn FnMut() -> f64,
    ) {
        match e.ty {
            "shot" => {
                let weapon = ev_s(e, "weapon").unwrap_or_default();
                let aim_r = if weapon == "main" { Some(self.v.m60().fc.range) } else { None };
                if let Some(sh) = ShotEv::from_event(e, aim_r) {
                    let _: &GShot = self.gunnery.fire(&sh, 1, rnd);
                    self.sounds.push(if weapon == "main" { ArmSound::MainGun } else { ArmSound::Mg(weapon.clone()) });
                    if weapon == "main" {
                        h.flash(sh.p);
                        h.add_shake(if active { 0.5 } else { 0.1 });
                        if active {
                            let r = ev_s(e, "round").unwrap_or_default();
                            let t = if self.seats[self.seat].role == "gunner" {
                                format!("GUNNER: ON THE WAY!  -  {}", ammo_short(&r))
                            } else {
                                format!("ON THE WAY  -  {}", ammo_name(&r))
                            };
                            h.say(&t, 1.0);
                        }
                    }
                }
            }
            "loaded" => {
                self.sounds.push(ArmSound::Loaded);
                let r = ev_s(e, "round").unwrap_or_default();
                if active && self.seats[self.seat].role != "loader" {
                    h.say(&format!("LOADER: UP!  -  {}", ammo_short(&r)), 0.9);
                } else if active {
                    h.say(&format!("UP  -  {} IN THE BREECH", ammo_short(&r)), 0.9);
                }
            }
            "lase" => {
                let r = ev_n(e, "range").filter(|r| *r != 0.0 && !r.is_nan());
                let t = match r {
                    Some(r) => format!("RANGE {} m", js_int(r)),
                    None => "NO RETURN  -  MULTIPLE OR NONE".into(),
                };
                self.tell(h, active, &t, 1.2, None);
            }
            "stall" => {
                let fm = self.v.fm();
                let t = if fm.eng.flooded {
                    "ENGINE DROWNED"
                } else if fm.eng.fuel <= 0.0 {
                    "OUT OF FUEL"
                } else {
                    "ENGINE STALLED"
                };
                self.tell(h, active, t, 1.6, None);
            }
            "start" => self.tell(h, active, "ENGINE RUNNING", 1.0, None),
            "flooded" => {
                let t = if ev_s(e, "where").as_deref() == Some("crew") {
                    "WATER IN THE CREW COMPARTMENT"
                } else {
                    "WATER OVER THE AIR INTAKE  -  ENGINE DROWNED"
                };
                self.tell(h, active, t, 2.2, Some("bad"));
            }
            "thrown" => {
                let t =
                    format!("TRACK THROWN  -  {}  ·  MOBILITY KILL", if ev_b(e, "side") { "RIGHT" } else { "LEFT" });
                self.tell(h, active, &t, 2.4, Some("bad"));
            }
            "bellied" => self.tell(h, active, "BELLIED  -  HIGH-CENTRED, BACK OFF", 2.0, None),
            "rollover" => self.tell(h, active, "ROLLED OVER", 2.5, Some("bad")),
            "swimming" => {
                if ev_b(e, "on") {
                    let t = if self.m60 {
                        "AFLOAT?!".to_string()
                    } else {
                        format!(
                            "SWIMMING{}{}",
                            if self.v.m113().vane > 0.95 { "" } else { "  -  RAISE THE TRIM VANE (N)" },
                            if self.v.fm().water.pumps { "" } else { "  ·  BILGE PUMPS OFF (B)" }
                        )
                    };
                    self.tell(h, active, &t, 2.2, None);
                } else {
                    self.tell(h, active, "TRACKS ON THE BOTTOM", 1.2, None);
                }
            }
            "sinking" => self.tell(h, active, "TAKING WATER  -  PUMPS / RAMP!", 2.2, Some("bad")),
            "knockdown" => {
                let hd = self.heading();
                let id = ev_s(e, "id").unwrap_or_default();
                if c.aw.fell(h, &id, -jsmath::sin(hd), -jsmath::cos(hd)).is_some() {
                    self.sounds.push(ArmSound::Impact { big: true, dist: 5.0 });
                }
            }
            "impact" => {
                let sp = ev_n(e, "speed").unwrap_or(f64::NAN);
                if sp > 3.5 {
                    h.thump(Some(jsmath::min(1.0, sp / 8.0)));
                    if active && sp > 6.0 {
                        h.crew_hit((sp - 6.0) * 0.03, "THROWN ABOUT", None);
                    }
                }
            }
            "halon" => {
                let w = ev_s(e, "where").unwrap_or_else(|| "undefined".into()).to_uppercase();
                let t = format!(
                    "HALON  -  {w} FIRE{}",
                    if self.v.fire_where().is_some() { " STILL BURNING" } else { " OUT" }
                );
                self.tell(h, active, &t, 1.8, None);
            }
            "bailout" => {
                let why = if ev_s(e, "why").as_deref() == Some("cookoff") {
                    "AMMUNITION COOK-OFF"
                } else {
                    "ON FIRE  -  CREW BAILED OUT"
                };
                self.wreck(h, why, true);
            }
            _ => {}
        }
    }
    /// `D.update(dt, input)`: the player's frame.
    pub fn update<H: ArmorPlayHost>(
        &mut self,
        c: &mut ArmCtx,
        h: &mut H,
        dt: f64,
        i: &ArmorInput,
        rnd: &mut dyn FnMut() -> f64,
    ) {
        if self.dead {
            self.wreck_t += dt;
            self.gun_update(c, h, dt, rnd);
            return;
        }
        self.asleep = false;
        let s = self.seats[self.seat].clone();
        self.read_driving(dt, i);
        if self.driver.state == "driving" {
            let a = {
                let mut env = Self::view(c.aw, h, &mut self.env);
                self.driver.update(self.v.fm(), Some(&mut env), dt)
            };
            self.inp.assign(&a);
        }
        self.read_turret(c, h, i);
        self.hatches(dt, h.is_active());
        self.step(c, h, dt, true, rnd);
        self.gun_update(c, h, dt, rnd);
        if let (Some(tr), Veh::M113(v)) = (s.troop, &mut self.v) {
            if s.role == "troop" {
                v.seats[tr] = false;
            }
        }
    }
    fn gun_update<H: ArmorPlayHost>(&mut self, c: &mut ArmCtx, h: &mut H, dt: f64, rnd: &mut dyn FnMut() -> f64) {
        let active = h.is_active();
        let mut w = GW { h, aw: c.aw, active };
        self.gunnery.update(dt, &mut w, rnd);
    }
    /// `D.idle(dt)`: nobody in it (the AI driver, or parked with the crew).
    pub fn idle<H: ArmorPlayHost>(&mut self, c: &mut ArmCtx, h: &mut H, dt: f64, rnd: &mut dyn FnMut() -> f64) {
        if !self.exists {
            return;
        }
        self.gun_update(c, h, dt, rnd);
        self.hatches(dt, h.is_active());
        if self.dead {
            self.wreck_t += dt;
            if self.asleep {
                return;
            }
        }
        let o = self.v.fm().origin();
        let far = h.cam_pos().is_some_and(|p| jsmath::hypot2(p[0] - o[0], p[2] - o[2]) > 900.0);
        let fm = self.v.fm();
        let pk = if self.st.plat.is_some() { 4.0 } else { 1.0 };
        let rest = jsmath::hypot3(fm.vel[0], fm.vel[1], fm.vel[2]) < 0.04 * pk
            && jsmath::hypot3(fm.w[0], fm.w[1], fm.w[2]) < 0.02 * pk;
        if self.driver.state != "driving" && ((!fm.eng.running && rest) || (far && rest) || self.dead) {
            self.rest_t += dt;
            if self.rest_t > (if self.st.plat.is_some() { 4.0 } else { 2.0 }) {
                self.asleep = true;
                let o = self.v.fm().origin();
                let mut env = Self::view(c.aw, h, &mut self.env);
                env.prep(o[0], o[2]);
                self.rest_off = o[1] - env.height_at(o[0], o[2]);
                return;
            }
        } else {
            self.rest_t = 0.0;
        }
        self.asleep = false;
        self.step(c, h, dt, false, rnd);
    }
    /// `D.afterWar()`: the ships moved after the vehicle: carry it again (asleep on a deck: as it lies).
    pub fn after_war<H: ArmorPlayHost>(&mut self, c: &mut ArmCtx, h: &mut H) {
        if !self.exists || (self.asleep && self.st.plat.is_none()) {
            return;
        }
        c.aw.carry(h, self.v.fm_mut(), &mut self.st);
        if self.asleep && self.st.plat.is_some() {
            let o = self.v.fm().origin();
            let mut env = Self::view(c.aw, h, &mut self.env);
            env.prep(o[0], o[2]);
            let g = env.height_at(o[0], o[2]);
            self.v.fm_mut().pos[1] += g + self.rest_off - o[1];
        }
        c.aw.settle(h, self.v.fm(), &mut self.st);
        if self.asleep && self.st.plat.is_none() {
            self.wake();
        }
    }
    /// `D.wake()`.
    pub fn wake(&mut self) {
        self.asleep = false;
        self.rest_t = 0.0;
    }
    /// `D.order(pts, o)`: the crew drives a route (the landing craft, scripts).
    pub fn order(&mut self, pts: Vec<[f64; 2]>, speed: Option<f64>, arrive: Option<f64>, loop_: bool) {
        self.crank_up();
        self.driver.follow(pts, speed, arrive, loop_);
    }
    /// `D.crankUp()`: an order: the crew starts at once.
    pub fn crank_up(&mut self) {
        self.wake();
        self.unattended = 0.0;
        if !self.v.fm().eng.running && !self.v.fm().eng.flooded {
            self.start_up();
            self.inp.master = true;
            self.crank = 5.0;
            for k in ["master", "start"] {
                if !self.proc.calls.contains(&k) {
                    self.proc.calls.push(k);
                }
            }
        }
    }

    // ---------------------------------------------------------------- damage: RUNAWAY fire into the armour model
    /// `D.hurt(amount, why, at, dir)`.
    pub fn hurt<H: ArmorPlayHost>(
        &mut self,
        h: &mut H,
        amount: f64,
        why: &str,
        at: Option<[f64; 3]>,
        dir: Option<[f64; 3]>,
        rnd: &mut dyn FnMut() -> f64,
    ) {
        if self.dead || !self.exists {
            return;
        }
        self.wake();
        self.button_up(h);
        let r0 = round_for(amount, why);
        let active = h.is_active();
        let s = self.seats[self.seat].clone();
        let o = self.v.fm().origin();
        let mut rays: Vec<[f64; 6]> = Vec::new();
        match (at, dir) {
            (Some(a), Some(d)) if jsmath::hypot3(d[0], d[1], d[2]) > 1.0 => {
                let l = jsmath::hypot3(d[0], d[1], d[2]);
                rays.push([
                    a[0] - d[0] / l * 9.0,
                    a[1] - d[1] / l * 9.0,
                    a[2] - d[2] / l * 9.0,
                    d[0] / l,
                    d[1] / l,
                    d[2] / l,
                ]);
            }
            _ => {
                let n = if r0.id == RW_FRAG.id { 3 } else { 1 };
                for _ in 0..n {
                    let a = rnd() * PI * 2.0;
                    let e = 0.35 + rnd() * 0.9;
                    let dx = jsmath::cos(a) * jsmath::cos(e);
                    let dy = -jsmath::sin(e);
                    let dz = jsmath::sin(a) * jsmath::cos(e);
                    let bx = (rnd() - 0.5) * self.t.w * 0.8;
                    let by = 1.0 + rnd() * 1.6;
                    let bz = (rnd() - 0.5) * self.t.l * 0.8;
                    let w = self.hull_dir(bx, by, bz);
                    let (tx, ty, tz) = (o[0] + w[0], o[1] + w[1], o[2] + w[2]);
                    rays.push([tx - dx * 9.0, ty - dy * 9.0, tz - dz * 9.0, dx, dy, dz]);
                }
            }
        }
        let mut worst: Option<crate::armor::ballistics::HitResult> = None;
        let mut perfor = false;
        for r in &rays {
            let ro = self.dir_hull(r[0] - o[0], r[1] - o[1], r[2] - o[2]);
            let rd = self.dir_hull(r[3], r[4], r[5]);
            let (hr, kill) = self.v.hit(&Hit { round: r0, range: 300.0, o: ro, d: rd });
            if hr.result == "miss" {
                continue;
            }
            if hr.result == "perforated" || hr.result == "scab" {
                perfor = true;
            }
            for e in &hr.events {
                self.crew_event(h, e, active, &s, amount, why);
            }
            worst = Some(hr);
            if kill.k && !self.dead {
                let w = if self.v.armor().cookoff { "AMMUNITION COOK-OFF" } else { "KNOCKED OUT" };
                self.wreck(h, w, true);
                return;
            }
        }
        if active
            && s.hatch.is_some_and(|k| self.hatch.get(k) > 0.5)
            && self.view == "eye"
            && r0.cal < 30.0
            && rnd() < 0.3
        {
            h.crew_hit(amount * 0.8, &format!("{why}  -  HEAD OUT"), at);
        }
        if let (true, Some(w), false) = (active, &worst, self.dead) {
            let zone = w.zone.unwrap_or("undefined").to_uppercase();
            if w.result == "ricochet" {
                h.say(&format!("{} - RICOCHET OFF THE {zone}", r0.short), 1.1);
            } else if !perfor {
                h.say(&format!("{} HIT  -  {zone} HELD", r0.short), 1.1);
            }
            h.thump(None);
            h.add_shake(0.25);
        }
        if worst.is_some() {
            let r = rays[0];
            h.hit_fx([r[0] + r[3] * 9.0, r[1] + r[4] * 9.0, r[2] + r[5] * 9.0]);
        }
    }
    /// `buttonUp()`: under fire the crew buttons up; 30 s after the last round it rides head out again.
    pub fn button_up<H: ArmorPlayHost>(&mut self, h: &mut H) {
        let active = h.is_active();
        let mine = if active { self.seats[self.seat].hatch } else { None };
        if self.contact_t <= 0.0 && active {
            h.say(&format!("{}: BUTTON UP!", if self.m60 { "TANK COMMANDER" } else { "TRACK COMMANDER" }), 1.6);
        }
        self.contact_t = 30.0;
        for k in ["driver", "loader", "cupola"] {
            if !(k == "cupola" && !self.m60) {
                self.hatch_want.set(k, 0.0);
            }
        }
        if mine == Some("cupola") && !self.m60 {
            self.hatch_want.cupola = 1.0;
        }
        self.binos = false;
    }
    fn contact<H: ArmorPlayHost>(&mut self, h: &mut H, dt: f64, active: bool) {
        if self.contact_t <= 0.0 {
            return;
        }
        self.contact_t -= dt;
        if self.contact_t <= 0.0 {
            let mine = if active { self.seats[self.seat].hatch } else { None };
            for k in ["driver", "loader", "cupola"] {
                if Some(k) != mine {
                    self.hatch_want.set(k, 1.0);
                }
            }
            if active {
                h.say("ALL CLEAR  -  THE CREW IS BACK UP IN THE HATCHES", 1.6);
            }
        }
    }
    fn crew_event<H: ArmorPlayHost>(
        &mut self,
        h: &mut H,
        e: &TEvent,
        active: bool,
        s: &ASeat,
        _amount: f64,
        why: &str,
    ) {
        let short = self.t.short;
        if e.ty == "crew" {
            let who = ev_s(e, "who").unwrap_or_default();
            let wound = ev_s(e, "wound").unwrap_or_default();
            let mine = active && who == s.crew;
            if mine {
                if wound == "killed" {
                    h.crew_killed(&format!("{short} {} KILLED", crew_name(&who)));
                } else {
                    h.crew_hit(if wound == "serious" { 0.5 } else { 0.15 }, &format!("{why}  -  WOUNDED"), None);
                }
            } else if active || !h.active_is_air() {
                let w =
                    if wound == "killed" { "KILLED".to_string() } else { format!("{} WOUND", wound.to_uppercase()) };
                h.feed(&format!("{short}: {} {w}", crew_name(&who)), "bad");
            }
        } else if e.ty == "component" && ev_b(e, "destroyed") {
            let nm = dmg_name(&ev_s(e, "id").unwrap_or_default());
            if active {
                h.say(&format!("{nm} KNOCKED OUT"), 2.0);
            } else {
                h.feed(&format!("{short}: {nm} KNOCKED OUT"), "bad");
            }
        } else if e.ty == "fire" && active {
            let w = ev_s(e, "where").unwrap_or_default();
            let nm = comp_name(&w).map_or_else(|| w.clone(), String::from);
            h.say(
                &format!(
                    "FIRE  -  {nm}{}",
                    if self.m60 && w != "engine" { "  ·  HALON" } else { "  ·  X: EXTINGUISHER" }
                ),
                2.2,
            );
        } else if e.ty == "hit" && ev_s(e, "result").as_deref() == Some("perforated") && active {
            let z = ev_s(e, "zone").unwrap_or_else(|| "undefined".into()).to_uppercase();
            h.say(&format!("PENETRATION  -  {z}"), 1.6);
        }
    }
    /// `wreck(why, burn)`.
    pub fn wreck<H: ArmorPlayHost>(&mut self, h: &mut H, why: &str, burn: bool) {
        if self.dead {
            return;
        }
        self.dead = true;
        self.why = why.into();
        self.wreck_t = 0.0;
        self.inp.fuel_on = false;
        self.inp.throttle = 0.0;
        self.inp.fire = false;
        self.inp.coax = false;
        self.inp.fire50 = false;
        self.driver.hold();
        let o = self.v.fm().origin();
        if burn {
            h.wreck_fx([o[0], o[1] + 2.0, o[2]], self.v.armor().cookoff);
            self.burning = true;
        }
        h.feed(&format!("{} {why}", self.t.label), "bad");
        let me = h.is_active();
        h.unit_lost(why, me);
        if me {
            h.say(&format!("{}  -  {why}  -  BAIL OUT!", self.t.label), 3.0);
            h.bail_later();
        }
    }

    // ---------------------------------------------------------------- what war.js sees
    /// `D.pl.landed()`.
    pub fn landed(&self) -> bool {
        let fm = self.v.fm();
        fm.load[0] + fm.load[1] > 0.3 * fm.mass * 9.81 && fm.out.fwd.abs() < 1.0
    }
    /// `D.pl.detect()`.
    pub fn detect(&self) -> f64 {
        if self.v.fm().eng.running { 0.85 } else { 0.6 }
    }
    /// `D.avatar(Z)`: position, velocity (with the deck's), facing.
    pub fn avatar<H: ArmorPlayHost>(&self, h: &mut H) -> ([f64; 3], [f64; 3], [f64; 2]) {
        let o = self.v.fm().origin();
        let pv = if self.st.plat.is_some() { h.surf_vel(o[0], o[2]) } else { None };
        let fm = self.v.fm();
        let vel = [fm.vel[0] + pv.map_or(0.0, |p| p[0]), fm.vel[1], fm.vel[2] + pv.map_or(0.0, |p| p[1])];
        let hd = self.heading();
        ([o[0], o[1] + self.t.h * 0.45, o[2]], vel, [-jsmath::sin(hd), -jsmath::cos(hd)])
    }
    /// `D.bounds()`.
    pub fn bounds(&self, id: u64) -> Option<crate::root::ground::GBox> {
        if !self.exists {
            return None;
        }
        let o = self.v.fm().origin();
        Some(crate::root::ground::GBox {
            x: o[0],
            z: o[2],
            yaw: self.heading(),
            hl: self.t.l / 2.0,
            hw: self.t.w / 2.0,
            y0: o[1],
            y1: o[1] + self.t.h,
            id: Some(id),
        })
    }

    // ---------------------------------------------------------------- keys
    /// `D.key(code)`: true when the craft took it.
    pub fn key<H: ArmorPlayHost>(&mut self, h: &mut H, code: &str) -> bool {
        let s = self.seats[self.seat].clone();
        let role = s.role;
        if code == "KeyF" || code == "KeyX" {
            self.fire_tap = true;
        }
        match code {
            "KeyV" => {
                self.view = if self.view == "eye" { "chase" } else { "eye" };
                self.aim_set = false;
                h.say(
                    &if self.view == "eye" {
                        format!("{}'S VIEW", s.label)
                    } else {
                        "CHASE VIEW  -  MOUSE ORBITS".into()
                    },
                    1.0,
                );
                return true;
            }
            "KeyH" => {
                if let Some(hk) = s.hatch {
                    let v = if self.hatch_want.get(hk) > 0.5 { 0.0 } else { 1.0 };
                    self.hatch_want.set(hk, v);
                    h.say(
                        if v != 0.0 {
                            if role == "troop" { "CARGO HATCH OPEN  -  STANDING UP" } else { "HATCH OPEN  -  HEAD OUT" }
                        } else {
                            "HATCH CLOSED  -  BUTTONED UP"
                        },
                        1.2,
                    );
                }
                return true;
            }
            "KeyI" => {
                self.station_power(h, role);
                return true;
            }
            "KeyC" => {
                if self.view == "eye" && self.head_out(&s) {
                    self.binos = !self.binos;
                    h.say(if self.binos { "BINOCULARS 7 X 50" } else { "BINOCULARS DOWN" }, 0.9);
                } else if self.view == "eye" {
                    h.say("BINOCULARS: HEAD OUT FIRST (H)", 1.2);
                }
                return true;
            }
            "KeyZ" => {
                self.low_range = !self.low_range;
                h.say(
                    &if self.low_range {
                        format!("LOW RANGE ({})", self.t.low)
                    } else {
                        format!("HIGH RANGE ({})", self.t.fwd)
                    },
                    1.2,
                );
                return true;
            }
            "KeyX" => {
                if self.v.fire_where().is_some() {
                    self.inp.extinguish = true;
                    h.say("EXTINGUISHER", 1.0);
                    return true;
                }
                return false;
            }
            _ => {}
        }
        if self.m60 {
            if code == "KeyQ" && (role == "gunner" || role == "loader" || role == "commander") {
                let l = ["M735", "M456", "M393"];
                let i = l.iter().position(|x| *x == self.inp.ammo).map_or(-1, |i| i as i64);
                let n = l[((i + 1) % 3) as usize];
                self.inp.ammo = n;
                h.say(&format!("LOADER: {} NEXT  ({} LEFT)", ammo_name(n), js_int(self.v.m60().ammo_count(n))), 1.4);
                return true;
            }
            if role == "gunner" {
                match code {
                    "KeyT" => {
                        self.inp.lase = true;
                        return true;
                    }
                    "KeyR" => {
                        self.inp.dump = true;
                        h.say("COMPUTER DUMPED  -  BATTLESIGHT 1200", 1.1);
                        return true;
                    }
                    "KeyO" => {
                        self.toggle_sight(h);
                        return true;
                    }
                    "KeyN" => {
                        self.inp.tts_mag = if self.inp.tts_mag == 8.0 { 3.0 } else { 8.0 };
                        h.say(&format!("TTS {}X", js_int(self.inp.tts_mag)), 0.9);
                        return true;
                    }
                    "KeyU" => {
                        self.inp.tts_polarity = if self.inp.tts_polarity == "wh" { "bh" } else { "wh" };
                        h.say(if self.inp.tts_polarity == "wh" { "WHITE HOT" } else { "BLACK HOT" }, 0.9);
                        return true;
                    }
                    "KeyB" => {
                        self.inp.stab = !self.inp.stab;
                        h.say(&format!("STABILISER {}", if self.inp.stab { "ON" } else { "OFF" }), 1.0);
                        return true;
                    }
                    "KeyE" => {
                        self.station = !self.station;
                        self.head = [0.0, 0.0];
                        h.say(if self.station { "GUNNER'S STATION" } else { "SIGHT" }, 0.8);
                        return true;
                    }
                    "KeyG" => return true,
                    _ => {}
                }
            }
        }
        if code == "KeyE" && role == "commander" {
            self.station = !self.station;
            self.head = [0.0, 0.0];
            self.aim_set = false;
            let t = if self.station {
                if self.head_out(&s) { "LOOK ABOUT" } else { "LOOKING ABOUT THE CUPOLA  -  THE CONTROLS" }
            } else if self.m60 {
                "ON THE M28 SIGHT"
            } else {
                "ON THE .50"
            };
            h.say(t, 0.9);
            return true;
        }
        if !self.m60 {
            let v = self.v.m113();
            if code == "KeyR" {
                self.inp.ramp = v.ramp_want <= 0.5;
                h.say(if self.inp.ramp { "RAMP DOWN" } else { "RAMP UP" }, 1.1);
                return true;
            }
            if code == "KeyN" && role != "troop" {
                self.inp.vane = v.vane_want <= 0.5;
                h.say(if self.inp.vane { "TRIM VANE UP" } else { "TRIM VANE STOWED" }, 1.1);
                return true;
            }
            if code == "KeyB" && role != "troop" {
                self.inp.pumps = !v.pump_switch;
                h.say(&format!("BILGE PUMPS {}", if self.inp.pumps { "ON" } else { "OFF" }), 1.1);
                return true;
            }
        }
        [
            "KeyF", "KeyG", "KeyO", "KeyU", "KeyL", "KeyE", "KeyQ", "KeyR", "KeyN", "KeyB", "KeyC", "Home", "PageUp",
            "PageDown",
        ]
        .contains(&code)
    }
    /// `stationPower(role)`: I at your own station.
    fn station_power<H: ArmorPlayHost>(&mut self, h: &mut H, role: &str) {
        let (running, flooded) = (self.v.fm().eng.running, self.v.fm().eng.flooded);
        if role == "driver" {
            if running {
                self.inp.fuel_on = false;
                self.want_run = false;
                h.say("ENGINE OFF", 1.2);
                return;
            }
            if flooded {
                h.say("ENGINE DROWNED  -  IT WILL NOT START", 1.4);
                return;
            }
            if !self.inp.master {
                self.sounds.push(ArmSound::Click(true));
            }
            self.inp.master = true;
            self.inp.fuel_on = true;
            self.crank = 5.0;
            self.want_run = true;
            h.say("MASTER ON  -  STARTER", 1.2);
            return;
        }
        if role == "gunner" && self.m60 {
            self.inp.power = !self.inp.power;
            self.sounds.push(ArmSound::Click(true));
            let t = if self.inp.power {
                format!("TURRET POWER ON{}", if self.v.m60().gyro < 1.0 { "  -  STAB RUNNING UP" } else { "" })
            } else {
                "TURRET POWER OFF  -  HANDWHEELS".into()
            };
            h.say(&t, 1.3);
            return;
        }
        if running {
            self.inp.fuel_on = false;
            self.want_run = false;
            h.say("DRIVER, SHUT IT DOWN", 1.3);
        } else {
            self.start_up();
            h.say("DRIVER, START UP", 1.3);
        }
    }
    /// `D.firstPerson()`.
    pub fn first_person(&self) -> bool {
        self.view == "eye"
    }
    /// `inSight()`: the player looks through the M60A3 gunner's sight.
    fn in_sight(&self, active: bool) -> bool {
        active && self.view == "eye" && self.m60 && self.seats[self.seat].role == "gunner" && !self.station
    }
    /// `D.cockpitObj()` as rules: the ids of the controls the crosshair can work now (none: no clickable station).
    pub fn cockpit_ids(&self, active: bool) -> Option<Vec<&'static str>> {
        if !active || self.view != "eye" || self.dead {
            return None;
        }
        let s = self.seats[self.seat].clone();
        let r = s.role;
        if !self.inside_cam
            || self.in_sight(active)
            || (r == "gunner" && !self.station)
            || (r == "commander" && !self.looking_about(&s))
        {
            return None;
        }
        Some(self.st_rules.hits_for(r))
    }
    /// `D.click(id)`: a control in the station clicked (armorstations.rs ids, `k:arg`).
    pub fn click<H: ArmorPlayHost>(&mut self, h: &mut H, id: &str) {
        let mut sp = id.splitn(2, ':');
        let k = sp.next().unwrap_or("");
        let arg = sp.next().unwrap_or("undefined");
        self.sounds.push(ArmSound::Click(false));
        match k {
            "master" => {
                self.inp.master = !self.inp.master;
                if !self.inp.master {
                    self.want_run = false;
                }
                h.say(
                    &format!(
                        "MASTER {}{}",
                        if self.inp.master { "ON" } else { "OFF" },
                        if !self.inp.master && self.m60 { "  -  TURRET AND SIGHTS DEAD" } else { "" }
                    ),
                    1.0,
                );
            }
            "start" => {
                let fm = self.v.fm();
                if fm.eng.running {
                    h.say("ENGINE RUNNING", 0.9);
                } else if !self.inp.master {
                    h.say("NOTHING  -  THE MASTER SWITCH IS OFF", 1.3);
                } else if fm.eng.flooded {
                    h.say("ENGINE DROWNED", 1.2);
                } else {
                    self.inp.fuel_on = true;
                    self.crank = 4.0;
                    self.want_run = true;
                    h.say("STARTER", 0.9);
                }
            }
            "halon" => {
                if self.v.fire_where().is_some() {
                    self.inp.extinguish = true;
                    h.say("EXTINGUISHER PULLED", 1.0);
                } else {
                    h.say("NO FIRE  -  LEAVE IT", 0.9);
                }
            }
            "park" => {
                self.inp.park = !self.inp.park;
                if self.inp.park {
                    self.inp.range = "N";
                }
                h.say(
                    if self.inp.park {
                        "PARKING BRAKE ON"
                    } else {
                        "PARKING BRAKE OFF  -  IT SETS ITSELF WHEN YOU STOP"
                    },
                    1.2,
                );
            }
            "range" => {
                self.key(h, "KeyZ");
            }
            "dhatch" | "lhatch" | "chatch" | "cargo" => {
                self.key(h, "KeyH");
            }
            "tpower" => self.station_power(h, "gunner"),
            "stab" => {
                self.key(h, "KeyB");
            }
            "tts" => self.toggle_sight(h),
            "ttsmag" => {
                self.key(h, "KeyN");
            }
            "ttspol" => {
                self.key(h, "KeyU");
            }
            "lase" => self.inp.lase = true,
            "dump" => {
                self.key(h, "KeyR");
            }
            "ammo" => {
                let a = ammo_id(arg);
                self.inp.ammo = a;
                h.say(
                    &format!(
                        "{}  -  LOADER: {} NEXT  ({} LEFT)",
                        ammo_name(a),
                        ammo_short(a),
                        js_int(self.v.m60().ammo_count(a))
                    ),
                    1.3,
                );
            }
            "rack" => {
                let a = ammo_id(arg);
                let v = self.v.m60();
                let ready = v
                    .racks
                    .iter()
                    .find(|r| r.0 == "readyAmmo")
                    .and_then(|r| r.1.iter().find(|x| x.0 == a))
                    .map_or(0.0, |x| x.1);
                if !(ready > 0.0) {
                    let n = v.ammo_count(a);
                    h.say(
                        &format!(
                            "NO {} IN THE READY RACK{}",
                            ammo_short(a),
                            if n != 0.0 { "  -  THE HULL RACKS ARE SLOWER" } else { "" }
                        ),
                        1.4,
                    );
                    if n == 0.0 {
                        return;
                    }
                }
                self.inp.ammo = a;
                let st = self.v.m60().gun.state;
                if st == "empty" {
                    self.load_req = true;
                } else {
                    h.say(
                        &format!(
                            "{} NEXT  -  THE GUN IS {}",
                            ammo_short(a),
                            if st == "ready" { "UP" } else { "LOADING" }
                        ),
                        1.1,
                    );
                }
            }
            "breech" => {
                let st = self.v.m60().gun.state;
                if st == "empty" {
                    self.load_req = true;
                } else {
                    h.say(if st == "loading" { "STILL RAMMING THE ROUND" } else { "THE GUN IS ALREADY UP" }, 1.0);
                }
            }
            "override" => {
                let v = self.v.m60();
                if v.hyd_p < 0.5 {
                    h.say("NO TURRET POWER", 1.2);
                    return;
                }
                self.slew_az = Some(v.az + v.mg50.az);
                h.say("COMMANDER: GUNNER, TARGET - ON MY LINE", 1.4);
            }
            "can50" => {
                let (reload, ready, ammo, belt) = match &self.v {
                    Veh::M60(v) => (v.mg50.reload, v.mg50.ready, v.mg50.ammo, 180.0),
                    Veh::M113(v) => (v.mg.reload, v.mg.ready, v.mg.ammo, 100.0),
                };
                if reload != 0.0 && !reload.is_nan() {
                    h.say("ALREADY CHANGING THE CAN", 1.0);
                } else if ready >= jsmath::min(belt, ammo) {
                    h.say("THE CAN IS FULL", 0.9);
                } else if ammo <= ready {
                    h.say("NO MORE .50", 1.1);
                } else {
                    match &mut self.v {
                        Veh::M60(v) => {
                            v.mg50.ready = 0.0;
                            v.mg50.reload = 4.0;
                        }
                        Veh::M113(v) => {
                            v.mg.ready = 0.0;
                            v.mg.reload = 4.0;
                        }
                    }
                    h.say("NEW CAN ON THE .50", 1.2);
                }
            }
            "ramp" => {
                self.inp.ramp = self.v.m113().ramp_want <= 0.5;
                h.say(if self.inp.ramp { "RAMP DOWN" } else { "RAMP UP" }, 1.1);
            }
            "vane" => {
                self.inp.vane = self.v.m113().vane_want <= 0.5;
                h.say(if self.inp.vane { "TRIM VANE UP" } else { "TRIM VANE STOWED" }, 1.1);
            }
            "pumps" => {
                self.inp.pumps = !self.v.m113().pump_switch;
                h.say(&format!("BILGE PUMPS {}", if self.inp.pumps { "ON" } else { "OFF" }), 1.1);
            }
            "radio" => {
                let fm = self.v.fm();
                let kill = self.v.armor().comps.iter().filter(|c| c.hp <= 0.0 && c.kind != "crew").count();
                let fuel_l = fm.p.fuel_l.unwrap_or(f64::NAN);
                let mid = match &self.v {
                    Veh::M60(v) => format!(", {} MAIN GUN ROUNDS", js_int(v.ammo_total())),
                    Veh::M113(v) => format!(", {} DISMOUNTS", v.seats.iter().filter(|x| **x).count()),
                };
                h.feed(
                    &format!(
                        "{} ON THE NET: FUEL {}%{mid}, {}, {}",
                        self.t.short,
                        js_int(jsmath::round(fm.eng.fuel / fuel_l * 100.0)),
                        if kill > 0 { format!("{kill} SYSTEMS DOWN") } else { "ALL SYSTEMS UP".into() },
                        if fm.eng.running { "RUNNING" } else { "SHUT DOWN" }
                    ),
                    "good",
                );
                h.say("RADIO  -  STATUS REPORT SENT", 1.0);
            }
            _ => {}
        }
    }
    fn hint_short(s: &ASeat) -> &'static str {
        match s.role {
            "driver" => "W / S DRIVE  ·  A / D STEER",
            "gunner" => "MOUSE LAYS THE GUN  ·  CLICK FIRES",
            "commander" => "MOUSE AIMS THE .50  ·  CLICK FIRES",
            "loader" => "Q PICKS THE NEXT ROUND",
            _ => "R RAMP  ·  H CARGO HATCH",
        }
    }

    // ---------------------------------------------------------------- mouse
    /// `D.look(dx, dy)`.
    pub fn look(&mut self, dx: f64, dy: f64) {
        const SENS: f64 = 0.0025;
        let s = self.seats[self.seat].clone();
        if self.view == "chase" {
            self.orbit[0] -= dx * SENS;
            self.orbit[1] = clamp(self.orbit[1] + dy * SENS, -0.12, 1.2);
            return;
        }
        let tc_out = (s.role == "commander" && self.m60 && self.hatch.cupola > 0.6) || self.looking_about(&s);
        if ((s.role == "gunner" && !self.station) || s.role == "commander") && !tc_out {
            let k = if s.role == "gunner" { self.sight_fov() / 55.0 } else { 1.0 };
            if !self.aim_set {
                return;
            }
            self.aim[0] -= dx * SENS * k;
            self.aim[1] = clamp(self.aim[1] - dy * SENS * k, -0.6, 0.9);
            return;
        }
        let k = if self.binos { 0.15 } else { 1.0 };
        self.head[0] =
            clamp(self.head[0] - dx * SENS * k, if tc_out { -3.1 } else { -2.6 }, if tc_out { 3.1 } else { 2.6 });
        self.head[1] = clamp(self.head[1] - dy * SENS * k, -1.0, 0.9);
    }
    /// `sightFov()`: the gunner's sight's field (deg).
    pub fn sight_fov(&self) -> f64 {
        match &self.v {
            Veh::M60(v) => {
                if v.sight == "tts" {
                    if v.tts_mag == 3.0 { 13.5 } else { 5.0 }
                } else {
                    6.0
                }
            }
            Veh::M113(_) => 6.0,
        }
    }
    /// `D.fov(ck)`.
    pub fn fov(&self, active: bool, ck: f64) -> f64 {
        if self.in_sight(active) {
            self.sight_fov()
        } else if self.binos && self.view == "eye" {
            7.5
        } else {
            ck
        }
    }

    // ---------------------------------------------------------------- cameras
    fn hull_q(&self) -> Quaternion {
        let q = self.v.fm().q;
        Quaternion::new(q.x, q.y, q.z, q.w)
    }
    fn hull_pt(&self, b: &[f64; 3]) -> Vector3 {
        let w = self.v.fm().to_world(b);
        Vector3::new(w[0], w[1], w[2])
    }
    fn tur_pt(&self, p: &[f64; 3]) -> Vector3 {
        let w = self.v.m60().turret_point(p);
        Vector3::new(w[0], w[1], w[2])
    }
    fn yxz(x: f64, y: f64) -> Quaternion {
        Quaternion::from_euler(Euler::new(x, y, 0.0, Order::YXZ))
    }
    fn about_y(a: f64) -> Quaternion {
        Quaternion::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), a)
    }
    /// `D.camera(cam, dt, view)`: where the camera is for the seat and view. `prev` is the camera's pose before the
    /// call; `rnd`: the shake.
    pub fn camera<H: ArmorPlayHost>(
        &mut self,
        c: &mut ArmCtx,
        h: &mut H,
        dt: f64,
        locked: bool,
        rnd: &mut dyn FnMut() -> f64,
    ) -> ArmCam {
        let s = self.seats[self.seat].clone();
        self.inside_cam = false;
        let released = !locked;
        if released
            && !self.binos
            && !(s.role == "gunner" && !self.station)
            && (s.role != "commander" || (self.m60 && self.hatch.cupola > 0.6) || self.looking_about(&s))
        {
            let k = jsmath::exp(-4.0 * dt);
            self.head[0] *= k;
            self.head[1] *= k;
        }
        if self.view == "chase" {
            return self.chase(c, h, dt, locked);
        }
        let q = self.hull_q();
        let (pos, quat): (Vector3, Quaternion);
        if s.role == "driver" {
            let eye = if self.m60 { TANK_DRIVER_EYE } else { M113_EYE_DRIVER };
            let out = self.head_out(&s);
            pos = self.hull_pt(&if out {
                [eye[0], eye[1] + (if self.m60 { 0.58 } else { 0.52 }), eye[2] + 0.05]
            } else {
                eye
            });
            self.inside_cam = !out;
            quat = q.multiply(Self::yxz(self.head[1] - (if out { 0.06 } else { 0.12 }), self.head[0]));
        } else if s.role == "gunner" {
            if self.station {
                pos = self.tur_pt(&TANK_GUNNER_EYE_T);
                self.inside_cam = true;
                quat = q.multiply(Self::about_y(self.v.m60().az)).multiply(Self::yxz(self.head[1] - 0.1, self.head[0]));
            } else {
                pos = self.tur_pt(&[0.55, 0.94, -0.48]);
                self.inside_cam = true;
                let d = self.v.m60().sight_dir();
                let t = Vector3::new(pos.x + d[0], pos.y + d[1], pos.z + d[2]);
                let w = self.hull_dir(0.0, 1.0, 0.0);
                let up = Vector3::new(w[0], w[1], w[2]);
                // `_m` keeps its translation between calls; setFromRotationMatrix reads the 3x3 only
                quat = Quaternion::from_rotation_matrix(&Matrix4::IDENTITY.look_at(pos, t, up));
            }
        } else if s.role == "commander" {
            let out = self.head_out(&s);
            if self.m60 {
                let cu = TANK_COMMANDER_EYE_T;
                pos = self.tur_pt(&[cu[0], cu[1] + 0.045 + (if out { 0.62 } else { 0.0 }), cu[2]]);
                self.inside_cam = !out;
                let v = self.v.m60();
                quat = if out {
                    q.multiply(Self::about_y(v.az)).multiply(Self::yxz(self.head[1] - 0.06, self.head[0]))
                } else if self.station {
                    q.multiply(Self::about_y(v.az + v.mg50.az)).multiply(Self::yxz(self.head[1] - 0.1, self.head[0]))
                } else {
                    q.multiply(Self::about_y(v.az + v.mg50.az)).multiply(Self::yxz(v.mg50.el * 0.6 - 0.04, 0.0))
                };
            } else {
                let pv = MG_PIVOT;
                let v = self.v.m113();
                let (ca, sa) = (jsmath::cos(v.mg.az), jsmath::sin(v.mg.az));
                let mut p = self.hull_pt(&if out {
                    [pv[0] + sa * 0.2, 2.4, pv[2] + ca * 0.2]
                } else {
                    [pv[0] + sa * 0.2, 1.95, pv[2] + ca * 0.2]
                });
                self.inside_cam = !out;
                if !out && self.station {
                    p = self.hull_pt(&[pv[0], 1.9, pv[2] + 0.1]);
                    quat = q.multiply(Self::yxz(self.head[1] - 0.1, self.head[0] + PI));
                } else {
                    quat = q.multiply(Self::about_y(v.mg.az)).multiply(Self::yxz(v.mg.el * 0.8 - 0.06, 0.0));
                }
                pos = p;
            }
        } else if s.role == "loader" {
            let out = self.head_out(&s);
            pos = self.tur_pt(&if out { [-0.62, 1.55, 0.15] } else { [-0.6, 0.62, 0.05] });
            self.inside_cam = !out;
            quat = q.multiply(Self::about_y(self.v.m60().az)).multiply(Self::yxz(self.head[1] - 0.05, self.head[0]));
        } else {
            let out = self.head_out(&s);
            let tr = s.troop.unwrap_or(0);
            pos =
                self.hull_pt(&if out { [if tr % 2 == 1 { 0.35 } else { -0.35 }, 2.45, 1.35] } else { M113_EYE_TROOPS });
            self.inside_cam = !out;
            quat = q.multiply(Self::yxz(self.head[1] - 0.05, self.head[0] + 0.0));
        }
        let mut pos = pos;
        if self.inside_cam || self.head_out(&s) {
            let sh = jsmath::min(0.012, self.v.fm().out.fwd.abs() * 0.0009);
            pos.y += (rnd() - 0.5) * sh;
        }
        ArmCam { pos, quat }
    }
    fn chase<H: ArmorPlayHost>(&mut self, c: &mut ArmCtx, h: &mut H, dt: f64, locked: bool) -> ArmCam {
        let s = self.seats[self.seat].clone();
        let yaw = self.heading() + self.orbit[0];
        let d = self.t.chase;
        let up = 2.2 + d * jsmath::sin(self.orbit[1]);
        let o = self.v.fm().origin();
        let mut cp = Vector3::new(
            o[0] + jsmath::sin(yaw) * d * jsmath::cos(self.orbit[1]),
            o[1] + up,
            o[2] + jsmath::cos(yaw) * d * jsmath::cos(self.orbit[1]),
        );
        {
            let g = GunneryWorld::ground(h, cp.x, cp.z);
            if cp.y < g + 1.6 {
                cp.y = g + 1.6;
            }
        }
        let ch = match self.chase_p {
            None => cp,
            Some(p) => p.lerp(cp, 1.0 - jsmath::exp(-7.0 * dt)),
        };
        let ch = if ch.distance_to(cp) > 30.0 { cp } else { ch };
        self.chase_p = Some(ch);
        let mut p = [ch.x, ch.y, ch.z];
        h.clear_view(o[0], o[1] + 2.2, o[2], &mut p);
        let g = GunneryWorld::ground(h, p[0], p[2]);
        if p[1] < g + 0.8 {
            p[1] = g + 0.8;
        }
        let pos = Vector3::new(p[0], p[1], p[2]);
        // cam.lookAt (a camera: from its position to the target, up +y; the world matrix is composed first, so the
        // position it looks from is the one just set), then a little over the vehicle
        let m = Matrix4::IDENTITY.look_at(pos, Vector3::new(o[0], o[1] + 2.0, o[2]), Vector3::new(0.0, 1.0, 0.0));
        let quat = Quaternion::from_rotation_matrix(&m)
            .multiply(Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), 0.12));
        if (s.role == "gunner" && self.m60) || s.role == "commander" {
            // cam.getWorldDirection: -(the world matrix's z column), normalised
            let mw = Matrix4::compose(pos, quat, Vector3::new(1.0, 1.0, 1.0));
            let e = &mw.elements;
            let v = Vector3::new(e[8], e[9], e[10]).normalize().negate();
            let sp = if s.role == "gunner" {
                self.v.m60().turret_point(&[0.55, 0.85, -0.9])
            } else {
                self.v.fm().to_world(&if self.m60 { [0.6, 3.3, 0.2] } else { MG_PIVOT })
            };
            let r0 = {
                let mut env = Self::view(c.aw, h, &mut self.env);
                env.raycast_full(&[pos.x, pos.y, pos.z], &[v.x, v.y, v.z], 2500.0, true)
            };
            let r = r0.filter(|r0| *r0 != 0.0 && *r0 > self.t.chase + 4.0);
            let rr = r.unwrap_or(2500.0);
            let (tx, ty, tz) = (pos.x + v.x * rr, pos.y + v.y * rr, pos.z + v.z * rr);
            let (dx, dy, dz) = (tx - sp[0], ty - sp[1], tz - sp[2]);
            let l = jsmath::hypot3(dx, dy, dz);
            let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
            self.aim = [jsmath::atan2(-dx, -dz), jsmath::asin(dy / l)];
            self.aim_set = true;
            self.aim_range = r;
        }
        if !locked {
            self.orbit[0] *= jsmath::exp(-1.2 * dt);
        }
        ArmCam { pos, quat }
    }

    // ---------------------------------------------------------------- hatches, the render's rules
    /// `hatches(dt)`: each hatch toward where it is wanted (0.8 s full travel).
    fn hatches(&mut self, dt: f64, active: bool) {
        let mine = self.seats[self.seat].hatch;
        for k in Hatches::KEYS {
            let was = self.hatch.get(k);
            let now = was + clamp(self.hatch_want.get(k) - was, -dt / 0.8, dt / 0.8);
            self.hatch.set(k, now);
            if active && ((was > 0.02 && now <= 0.02) || (was < 0.02 && now >= 0.02)) {
                self.sounds.push(ArmSound::Hatch { shut: now <= 0.02, mine: Some(k) == mine });
            }
        }
    }
    /// What `D.render(dt)` decides for the player's craft beyond drawing (`drawOverlay`): which sight picture covers
    /// the screen (armorsight.rs has its numbers), and the binoculars come down once the head is not out of a hatch.
    /// The chase view's gun mark is a world point (the renderer projects it with its camera).
    pub fn render_tick<H: ArmorPlayHost>(&mut self, c: &mut ArmCtx, h: &mut H, active: bool) -> Option<SightOverlay> {
        if !self.exists || !active {
            return None;
        }
        let s = self.seats[self.seat].clone();
        if self.in_sight(active) {
            let v = self.v.m60();
            let note = if v.hyd_p < 0.5 { "TURRET POWER OFF  -  HANDWHEELS" } else { "" };
            return Some(SightOverlay::Sight { tts: v.sight == "tts", fov: self.sight_fov(), note: note.into() });
        }
        if self.binos && self.view == "eye" && self.head_out(&s) {
            return Some(SightOverlay::Binos { fov: 7.5 });
        }
        if self.binos && !self.head_out(&s) {
            self.binos = false;
        }
        if self.view == "chase" && ((s.role == "gunner" && self.m60) || s.role == "commander") {
            let gunner = s.role == "gunner";
            let gd = if gunner {
                self.v.m60().gun_dir()
            } else {
                match &self.v {
                    Veh::M60(v) => self.azel_dir(v.az + v.mg50.az, v.mg50.el),
                    Veh::M113(v) => self.azel_dir(v.mg.az, v.mg.el),
                }
            };
            let p0 = if gunner {
                self.v.m60().muzzle()
            } else {
                self.v.fm().to_world(&if self.m60 { [0.6, 3.3, 0.2] } else { MG_PIVOT })
            };
            let r = {
                let mut env = Self::view(c.aw, h, &mut self.env);
                env.raycast_full(&p0, &gd, 2500.0, true)
            }
            .filter(|r| *r != 0.0)
            .unwrap_or(1500.0);
            let point = [p0[0] + gd[0] * r, p0[1] + gd[1] * r, p0[2] + gd[2] * r];
            let label = match &self.v {
                Veh::M60(v) if gunner => format!(
                    "{} {}  {} m",
                    ammo_short(v.gun.round.unwrap_or(v.next)),
                    if v.gun.state == "ready" {
                        "READY"
                    } else if v.gun.state == "loading" {
                        "LOADING"
                    } else {
                        "EMPTY"
                    },
                    js_int(jsmath::round(r))
                ),
                Veh::M60(v) => format!(".50  {}", js_int(v.mg50.ready)),
                Veh::M113(v) => format!(".50  {}", js_int(v.mg.ready)),
            };
            let ready = !gunner || self.v.m60().gun.state == "ready";
            return Some(SightOverlay::Chase { point, ready, label });
        }
        None
    }

    // ---------------------------------------------------------------- HUD
    /// `D.hud()`.
    pub fn hud<H: ArmorPlayHost>(&self, h: &H, active: bool) -> ArmorHud {
        let s = self.seats[self.seat].clone();
        let fm = self.v.fm();
        let e = &fm.eng;
        let kill = {
            let k: Vec<String> = self
                .v
                .armor()
                .comps
                .iter()
                .filter(|c| c.hp <= 0.0 && c.kind != "crew")
                .map(|c| comp_name(&c.id).map_or_else(|| c.id.clone(), String::from))
                .collect();
            if k.is_empty() { "OK".to_string() } else { format!("{} OUT", k[..k.len().min(2)].join(", ")) }
        };
        let water = if fm.water.afloat {
            format!(
                "  ·  AFLOAT {} km/h{}",
                to_fixed(fm.out.fwd.abs() * 3.6, 1),
                if fm.water.inside > 0.05 {
                    format!("  ·  WATER IN {} m³", to_fixed(fm.water.inside, 1))
                } else {
                    String::new()
                }
            )
        } else if fm.water.depth > 0.1 {
            format!("  ·  FORDING {} m", to_fixed(fm.water.depth, 1))
        } else {
            String::new()
        };
        let surf = match self.st.plat {
            Some(p) => h.plat_label(p),
            None => fm.soils[fm.soil[0]].id.to_uppercase(),
        };
        let km = |v: f64| js_int(jsmath::round(v.abs() * 3.6));
        let eng = if e.running {
            format!("{} RPM", js_int(jsmath::round(e.w * 9.549)))
        } else if e.flooded {
            "ENGINE DROWNED".into()
        } else if self.inp.master {
            "ENGINE OFF".into()
        } else {
            "COLD - MASTER OFF".into()
        };
        let mut line = format!(
            "{}  ·  {}  ·  {} km/h {}{}  ·  {eng}  ·  {surf}{water}  ·  {}",
            self.t.label,
            s.label,
            km(fm.out.fwd),
            fm.range,
            if self.inp.park { " P" } else { "" },
            if self.dead { self.why.clone() } else { kill }
        );
        if let Veh::M60(v) = &self.v {
            let deg = (jsmath::round(-v.az / D2R) % 360.0 + 360.0) % 360.0;
            line += &format!("  ·  TURRET {:0>3}°  ·  {}", js_int(deg), v.stab_mode);
        }
        let hint = if self.dead {
            "KNOCKED OUT  -  Y TO GET OUT".to_string()
        } else if fm.eng.flooded {
            "ENGINE DROWNED  -  GET OUT".into()
        } else {
            match s.role {
                "driver" => format!(
                    "W / S DRIVE  ·  A / D STEER (R-SHIFT: FULL)  ·  SPACE BRAKE  ·  Z {} RANGE  ·  H HATCH  ·  I {}{}  ·  V VIEW  ·  [ ] SEAT  ·  Y OUT",
                    if self.low_range { "HIGH" } else { "LOW" },
                    if fm.eng.running { "ENGINE OFF" } else { "MASTER + START" },
                    if self.m60 { "" } else { "  ·  R RAMP  ·  N VANE  ·  B PUMPS" }
                ),
                "gunner" => {
                    if self.view == "chase" {
                        "MOUSE: LAY THE GUN ON THE RING  ·  CLICK / F FIRE  ·  G COAX  ·  T LASE  ·  Q ROUND  ·  V SIGHT  ·  W A S D: DRIVER".into()
                    } else {
                        "MOUSE / ARROWS LAY  ·  CLICK / F FIRE  ·  G COAX  ·  T LASE  ·  R DUMP  ·  Q ROUND  ·  O DAY / TTS  ·  N 3X / 8X  ·  U WH / BH  ·  B STAB  ·  I TURRET POWER  ·  E LOOK UP  ·  W A S D: DRIVER".into()
                    }
                }
                "commander" => {
                    if self.m60 && self.hatch.cupola > 0.6 {
                        "HEAD OUT  -  MOUSE LOOKS  ·  C BINOCULARS  ·  E LOOK ABOUT  ·  H BUTTON UP (THE M85 FIRES FROM INSIDE)  ·  Q ROUND  ·  V VIEW  ·  W A S D: DRIVER  ·  [ ] SEAT  ·  Y OUT".into()
                    } else if self.looking_about(&s) {
                        "LOOKING ABOUT  -  CLICK THE CONTROLS  ·  E BACK ON THE GUN  ·  H HATCH  ·  W A S D: DRIVER  ·  [ ] SEAT  ·  Y OUT".into()
                    } else {
                        format!(
                            "MOUSE: THE .50  ·  CLICK / F FIRE  ·  E LOOK ABOUT  ·  H {}{}  ·  V VIEW  ·  W A S D: DRIVER  ·  [ ] SEAT  ·  Y OUT",
                            if self.m60 { "HEAD OUT" } else { "HATCH" },
                            if self.m60 { "  ·  Q ROUND" } else { "  ·  C BINOCULARS  ·  R RAMP  ·  N VANE  ·  B PUMPS" }
                        )
                    }
                }
                "loader" => {
                    let st = self.v.m60().gun.state;
                    format!(
                        "{}  ·  Q NEXT ROUND (SABOT / HEAT / HEP)  ·  H HATCH  ·  C BINOCULARS  ·  V VIEW  ·  W A S D: DRIVER  ·  [ ] SEAT  ·  Y OUT",
                        if st == "empty" {
                            "GUN EMPTY  -  CLICK THE RACK OR F: LOAD"
                        } else if st == "loading" {
                            "RAMMING THE ROUND"
                        } else {
                            "UP"
                        }
                    )
                }
                _ => "R RAMP  ·  H STAND UP IN THE CARGO HATCH  ·  V VIEW  ·  W A S D: DRIVER  ·  [ ] SEAT  ·  Y OUT BY THE RAMP".into(),
            }
        };
        let weap = match &self.v {
            Veh::M60(v) => {
                let g = &v.gun;
                let sum =
                    |k: &str| v.racks.iter().find(|r| r.0 == k).map_or(0.0, |r| r.1.iter().map(|x| x.1).sum::<f64>());
                format!(
                    "{}{}  ·  NEXT {} {}  ·  RACKS {} / {} / {}  ·  COAX {}  ·  .50 {}/{}{}",
                    g.round.map_or(String::new(), |r| format!("{} ", ammo_short(r))),
                    if g.state == "ready" {
                        "READY".to_string()
                    } else if g.state == "loading" {
                        format!("LOADING {}%", js_int(jsmath::round(100.0 * g.load_t / jsmath::max(0.1, g.load_need))))
                    } else {
                        "EMPTY".into()
                    },
                    ammo_short(self.inp.ammo),
                    js_int(v.ammo_count(self.inp.ammo)),
                    js_int(sum("readyAmmo")),
                    js_int(sum("hullAmmo")),
                    js_int(sum("floorAmmo")),
                    js_int(v.coax.ammo),
                    js_int(v.mg50.ready),
                    js_int(v.mg50.ammo),
                    match v.laser.range {
                        Some(r) if r != 0.0 && !r.is_nan() => format!("  ·  RANGE {}", js_int(r)),
                        _ => String::new(),
                    }
                )
            }
            Veh::M113(v) => format!(
                ".50 CAL {}/{}  ·  TROOPS {}  ·  RAMP {}  ·  VANE {}  ·  PUMPS {}",
                js_int(v.mg.ready),
                js_int(v.mg.ammo),
                v.seats.iter().filter(|x| **x).count(),
                if v.ramp > 0.95 {
                    "DOWN"
                } else if v.ramp < 0.05 {
                    "UP"
                } else {
                    "..."
                },
                if v.vane > 0.95 { "UP" } else { "STOWED" },
                if fm.water.pumps { "ON" } else { "OFF" }
            ),
        };
        let hint = match (h.hover(), self.cockpit_ids(active)) {
            (Some(hv), Some(_)) => format!("{}  -  CLICK", self.st_rules.label_of(&hv)),
            _ => hint,
        };
        ArmorHud {
            line,
            hint,
            weap,
            fuel: e.fuel / fm.p.fuel_l.unwrap_or(f64::NAN) * 100.0,
            fuel_label: "DIESEL".into(),
        }
    }
    /// `D.menuNote()`.
    pub fn menu_note(&self) -> String {
        let fm = self.v.fm();
        format!(
            "{}  {} L DIESEL{}{}",
            self.t.short,
            js_int(jsmath::round(fm.eng.fuel)),
            match &self.v {
                Veh::M60(v) => format!("  ·  {} ROUNDS", js_int(v.ammo_total())),
                Veh::M113(_) => String::new(),
            },
            if self.dead { format!("  ·  {}", self.why) } else { String::new() }
        )
    }
}
