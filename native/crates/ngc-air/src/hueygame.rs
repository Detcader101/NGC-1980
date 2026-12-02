//! The UH-1H as the game has it: port of main.js's helicopter layer. `updateHeli(dt, inp, piloted)` (the input
//! layer, the dropship / helm hand-over, the HOTAS switch buttons, the engine controls, the crew's AI, the flight
//! model's step with the sling load, the systems, the events, mast bumping, the fuel, the avatar and the door gun's
//! aim, the rescue, the sound's inputs, servicing on a friendly pad or the deck, the ditch / crash / hard landing /
//! tail strike checks, the weapons, the M130 dispenser, the cave's hole) and what it calls: `advise`, `serviceAt`,
//! `service`, `refuelAtBase`, `killPlayerZ`, `hurtHeli`, `doSwitch`, `toggleEngine`, `operateSwitch` and
//! `pickSwitch`'s rules, `heliLook` (the exterior model's inputs), `heliPanel` (the cockpit's), `hueyLine`,
//! `hueyHint`, `hueySound`'s inputs, `resetZarch`, and the craft entry `heliC` ([`Craft`]).
//!
//! The state main.js keeps for the helicopter is [`HueyGame`]: the flight model `H`, the input layer `HI`, the
//! systems `SY`, the damage model `D`, the M130 dispenser `cmH`, the reflex sight (`cockpit.sight`), the part of the
//! avatar record `Z` and of the game state `G` that is the helicopter's ([`HueyZ`], [`HueyG`]). Everything else main.js
//! reaches for is [`HueyWorld`]: the ground and the sea, the war (ships, pads, islands, the guns' rounds), the effects,
//! the sounds, the messages, the dropship, the helm, the crew's AI, the sling, the rescue, the views, the dice.
//!
//! The rotor wash block (`ngc_fx::rotor_wash`) is the world's: [`HueyWorld::rotor_wash`] is called where the JS block
//! stands, every frame the helicopter is alive after the crash checks. `Z.pos`, `Z.vel`, `Z.landed`, `Z.facing` are
//! the craft host's [`Avatar`]; the rest of `Z` the helicopter writes is [`HueyZ`].

use crate::cmdisp::{CmKind, CmPose, DispenserSpec, DropCm};
use crate::craft::{Avatar, Bounds, Craft, Frame, From, HostInfo, Js, Kind, Pl, Seat, to_world};
use crate::heli::{HeliCtl, HeliInput, HotasState, Keys};
use crate::helisys::{AutoSeq, EngineCtl, Gov, HeliSystems, SwitchPos, fuel_burn_pct, heli_k};
use crate::huey::{Ctl, Env, EventKind, HueySim, Mods};
use crate::hueysight::Sight;
use crate::{SurfVel, max, min, or0, truthy};
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, to_fixed, to_fixed_num};
use ngc_core::three::Vector3;
use ngc_ground::root::damage::{HeliDamage, PARTS};
use std::f64::consts::PI;

pub use crate::cmdisp::Dispenser;

/// main.js `ROCKETS_MAX`, `BOMBS_MAX`, `RES_MAX` (the fleet's fuel stores).
pub const ROCKETS_MAX: f64 = 16.0;
pub const BOMBS_MAX: f64 = 6.0;
pub const RES_MAX: f64 = 600.0;

/// main.js `KIND_NAME[kind]` (`undefined` printed for a kind it does not know).
pub fn kind_name(kind: &str) -> &'static str {
    match kind {
        "hq" => "HEADQUARTERS",
        "fortress" => "CAVE FORTRESS",
        "fuel" => "FUEL",
        "factory" => "FACTORY",
        "radar" => "RADAR",
        _ => "undefined",
    }
}

/// main.js `COMPASS` / `bearing(dx, dz)`.
pub const COMPASS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
pub fn bearing(dx: f64, dz: f64) -> &'static str {
    let i = m::round(((m::atan2(dx, -dz) * 180.0 / PI + 360.0) % 360.0) / 45.0) % 8.0;
    COMPASS[i as usize]
}

/// main.js `lerp(a, b, t)`.
#[inline]
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// `cmH`: the Huey's M130 flare / chaff dispenser (one 30-cartridge module on the left of the tail boom: 18 flares,
/// 12 chaff; a press drops a pair of flares or one chaff).
pub fn m130_spec() -> DispenserSpec {
    DispenserSpec {
        name: "M130",
        flares: 18.0,
        chaff: 12.0,
        program: [2.0, 1.0],
        gap: 0.22,
        ports: vec![[-0.62, 0.15, 3.0]],
        eject: [[-0.55, -0.8, 0.25], [-0.8, -0.5, 0.2]],
        mirror: false,
    }
}

/// damage.js `mods()` as the flight model takes it.
pub fn fm_mods(d: &HeliDamage) -> Mods {
    let x = d.mods();
    Mods {
        engine_ok: x.engine_ok,
        power: x.power,
        xmsn_ok: x.xmsn_ok,
        lift: x.lift,
        tail: x.tail,
        hyd: x.hyd,
        hyd_ok: x.hyd_ok,
        skid_tol: x.skid_tol,
        vib: x.vib,
    }
}
fn set_hp(d: &mut HeliDamage, id: &str, v: f64) {
    let i = PARTS.iter().position(|p| p.0 == id).unwrap();
    d.hp[i] = v;
}
fn part_name(id: &str) -> &'static str {
    PARTS.iter().find(|p| p.0 == id).map(|p| p.1).unwrap_or("")
}

// ------------------------------------------------------------------------------------------------ the world

/// What the frame's input gives the helicopter: the keys `HI.read` asks for, the ones main.js reads itself
/// (`kd('Home')`, `kd('PageUp')`, `kd('PageDown')`, `kd('KeyG')`, `kd('KeyB')`, the helm's `kd('Space', 'ShiftLeft')`
/// / `kd('ControlLeft', 'KeyZ')`), `CTL.state` (`None`: `{}`), `hwOn()` and the game input's `inp.fire`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HueyInput {
    pub keys: Keys,
    pub home: bool,
    pub page_up: bool,
    pub page_down: bool,
    pub key_g: bool,
    pub key_b: bool,
    pub helm_up: bool,
    pub helm_down: bool,
    pub hotas: Option<HotasState>,
    pub hw: bool,
    pub fire: bool,
}

/// A friendly or enemy pad (`PADS[i]`: x, z, r, `isl.owner`, `isl.name`).
#[derive(Clone, Debug, PartialEq)]
pub struct Pad {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub owner: i32,
    pub name: String,
}
/// An island as the advisor reads it (`ISLANDS[i]`: owner, cave, pad x / z, name, kind).
#[derive(Clone, Debug, PartialEq)]
pub struct Island {
    pub owner: i32,
    pub cave: bool,
    pub pad_x: f64,
    pub pad_z: f64,
    pub name: String,
    pub kind: String,
}
/// Where a fresh helicopter starts (`spawnSpot()`, or a pad the commander gave).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
}
/// `serviceAt(x, z)`: `{ name: 'ALBATROSS', deck: true }` or `{ name, pad }` (`pad`: the index into the world's pads).
#[derive(Clone, Debug, PartialEq)]
pub struct Svc {
    pub name: String,
    pub deck: bool,
    pub pad: Option<usize>,
}
/// What the crew's AI puts on the controls (`heliAI.step(H, dt, env)`: `{ cx, cy, pedal, coll }`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AiCtl {
    pub cx: f64,
    pub cy: f64,
    pub pedal: f64,
    pub coll: f64,
}
/// `sfx.huey({ ... })`: the blade slap, turbine and low-rotor horn's inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HueySound {
    pub nr: f64,
    pub n1: f64,
    pub load: f64,
    pub torque: f64,
    pub vib: f64,
    pub horn: bool,
    pub inside: bool,
    pub spd: f64,
    pub on: f64,
}
/// The sounds the layer asks for (audio.js).
#[derive(Clone, Debug, PartialEq)]
pub enum Sfx {
    /// `sfx.ui?.('select')`
    Ui,
    /// `sfx.refuel?.()`
    Refuel,
    /// `sfx.hit?.()`: [`HueyWorld::sfx`] answers false when there is no hit cue (then `sfx.boom(0.3)`)
    Hit,
    Boom(f64),
    Shot,
    Dock,
    Engine(f64),
    /// `sfx.blip?.(f0, f1, dur, wave, vol)`
    Blip(f64, f64, f64, &'static str, f64),
    Huey(HueySound),
}
/// What `operateSwitch(id)` hands the click to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchRoute {
    /// `drop.clickSwitch(id, alternate)` (the dropship's cockpit)
    Drop,
    /// `JP.click(id)`
    Jet,
    /// `tomcatC.click(id)`
    Tomcat,
    /// `crafts.active.click(id)` for the armour's crew stations
    Armour,
    /// `crafts.active.click(id)` for another craft with switches
    Craft,
    /// the Huey: `doSwitch(id)`
    Heli,
}
/// Which cockpit `pickSwitch` looks into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchCockpit {
    DropDeck,
    Jet,
    Tomcat,
    Heli,
    Armour,
    Craft,
    None,
}

/// What main.js reaches for from the helicopter layer. Queries take `&self`; the effects are in the JS's order.
pub trait HueyWorld {
    /// The frame's input (the craft host's `update(dt, input)`, the keys, `CTL.state`, `hwOn()`).
    fn input(&self) -> HueyInput;
    /// `Math.random()` (main.js `rnd`; the damage model draws from its own [`HeliDamage::rnd`], the same stream in the
    /// game).
    fn random(&mut self) -> f64;
    /// `performance.now()` (ms).
    fn now(&self) -> f64;

    // the ground, the sea, the war's ships and islands
    fn ground_y(&self, x: f64, z: f64) -> f64;
    fn water_at(&self, x: f64, z: f64) -> bool;
    /// `war.surfVel(x, z)`
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel>;
    /// `war.shipAt(x, z)` is the carrier (`war.carrier`) and it is afloat (`sinking === undefined`).
    fn carrier_at(&self, x: f64, z: f64) -> bool;
    fn pads(&self) -> Vec<Pad>;
    fn islands(&self) -> Vec<Island>;
    /// `war.battleship` afloat: its position (x, z).
    fn battleship(&self) -> Option<(f64, f64)>;
    /// `war.E.bship`: how far the enemy's battleship is built (%).
    fn enemy_bship(&self) -> f64;
    /// `holeOf(x, z)`: a cave's hole there, its rim height `hb.h`.
    fn hole_of(&self, x: f64, z: f64) -> Option<f64>;
    /// `enterCave(holeOf(x, z))`
    fn enter_cave(&mut self, x: f64, z: f64);
    /// `spawnSpot()`: the carrier's helicopter spot while she is afloat, else the home pad.
    fn spawn_spot(&self) -> Spot;
    /// `params.has('cold')`
    fn param_cold(&self) -> bool;

    // game state that is not the helicopter's
    /// `G.res`, the fleet's fuel stores.
    fn res(&self) -> f64;
    fn set_res(&mut self, v: f64);
    fn over(&self) -> bool;
    fn bench(&self) -> bool;
    fn bench_ai(&self) -> bool;
    /// `G.state === 'play'`
    fn playing(&self) -> bool;
    /// `G.mode === 'zarch'`
    fn zarch(&self) -> bool;
    /// `G.craft`
    fn craft(&self) -> String;
    /// `T.alive` (the 2D cave's helicopter)
    fn cave_alive(&self) -> bool;

    // messages and sounds
    fn say(&mut self, text: &str, secs: f64);
    fn feed(&mut self, text: &str, kind: &str);
    /// A sound; the answer matters only for [`Sfx::Hit`] (false: there is no hit cue).
    fn sfx(&mut self, s: Sfx) -> bool;
    /// `!!sfx.huey`
    fn has_huey_sound(&self) -> bool;
    /// `voices.event(kind)` ('doorGun')
    fn voice(&mut self, kind: &str);

    // weapons and effects
    fn fire_bullet(&mut self, p: Vector3, v: Vector3);
    fn fire_rocket(&mut self, p: Vector3, v: Vector3);
    fn drop_bomb(&mut self, p: Vector3, v: Vector3);
    /// `fx.flash(x, y, z, s)`
    fn flash(&mut self, p: Vector3, s: f64);
    /// `!!fx.casing` (the RenderKit build's brass)
    fn has_casing(&self) -> bool;
    /// `fx.casing(x, y, z, vx, vy, vz)`
    fn casing(&mut self, a: [f64; 6]);
    /// `fx.explode(x, y, z, 2.4, { fire: 45, debris: 16, color: 0x55613d, oil: true })`: the Huey lost
    fn explode_huey(&mut self, p: Vector3);
    /// a cartridge out of the M130 (cm.js `dropFlare` / `dropChaff`; the squib's sound is the program's)
    fn drop_cm(&mut self, d: DropCm);
    /// main.js's rotor-wash block (`ngc_fx::rotor_wash` with `Z.washT`), every frame the helicopter is alive
    fn rotor_wash(&mut self, x: f64, z: f64, agl: f64, rpm: f64, thrust: f64, dt: f64);

    // the dropship (drop.js), the ship's helm (helm.js), the crew's AI (heliai.js), the sling (airlift)
    fn drop_controlling(&self) -> bool;
    fn drop_active(&self) -> bool;
    fn drop_flying(&self) -> bool;
    fn drop_engine_level(&self) -> f64;
    fn drop_update(&mut self, dt: f64, ctl: &HeliCtl, h: &HueySim);
    fn helm_active(&self) -> bool;
    /// `helm.update(dt, ctl, { up, down })`
    fn helm_update(&mut self, dt: f64, ctl: &HeliCtl, up: bool, down: bool);
    /// `heliAI.phase` ('off', 'landed', ...)
    fn heli_ai_phase(&self) -> String;
    fn heli_ai_dest(&self) -> Option<String>;
    fn heli_ai_step(&mut self, h: &HueySim, dt: f64) -> Option<AiCtl>;
    fn heli_ai_off(&mut self);
    /// `airlift.mass()`
    fn airlift_mass(&self) -> f64;
    /// `!!airlift.ext()`: a sling load on the hook
    fn airlift_ext(&self) -> bool;
    /// the hook's force (`airlift.ext()(h, H, Fw, Tw)`)
    fn airlift_force(&self, h: f64, hs: &HueySim, fw: &mut Vector3, tw: &mut Vector3);
    fn airlift_update(&mut self, dt: f64, piloted: bool, ctl: &HeliCtl, alive: bool);
    fn airlift_lost(&mut self);

    // main.js's other hooks
    /// `updateRescue(dt, landed, inCave)`
    fn update_rescue(&mut self, dt: f64, landed: bool, in_cave: bool);
    fn cancel_rescue(&mut self);
    fn call_logistics(&mut self);
    fn auto_next(&mut self);
    fn on_unit_lost(&mut self, id: &str, why: &str, mine: bool);
    fn add_score(&mut self, n: f64);
    /// `heliHome()`: the crew takes her home (left in the air)
    fn heli_home(&mut self);
    /// `crafts.active.hurt(amount, why, null, null)` (hurtHeli with another craft active)
    fn hurt_active(&mut self, amount: f64, why: &str);
    /// `shipMesh.visible = shipShadow.visible = true`
    fn show_heli(&mut self);

    // the cockpit and the views
    /// `cockpit.press(id)`: the switch's animation
    fn cockpit_press(&mut self, id: &str);
    /// `cockpit.group.visible`
    fn cockpit_visible(&self) -> bool;
    fn cockpit_cam(&self) -> bool;
    fn set_cockpit_cam(&mut self, v: bool);
    fn chase_cam(&self) -> bool;
    /// `document.pointerLockElement` is set
    fn pointer_locked(&self) -> bool;
    fn exit_pointer_lock(&mut self);
    /// `head.yaw = head.pitch = 0`
    fn head_reset(&mut self);
    /// `bigMap`
    fn big_map(&self) -> bool;
    /// `bigMap = false; setMapSize()`
    fn close_big_map(&mut self);
    /// `zCam.position`
    fn cam_pos(&self) -> Vector3;
    /// `crafts.active && crafts.active.kind === 'air'`
    fn active_is_air(&self) -> bool;
}

// ------------------------------------------------------------------------------------------------ the state

/// The part of main.js's avatar record `Z` the helicopter keeps (`Z.pos`, `vel`, `landed`, `facing` are the
/// [`Avatar`]). JS `undefined` fields read as `x || 0` are 0 here, `x || 1` too (`rk_side`).
#[derive(Clone, Debug, PartialEq)]
pub struct HueyZ {
    pub alive: bool,
    pub dead_t: f64,
    pub handed_on: bool,
    /// `Z.lean` (the cave's; reset with the helicopter)
    pub lean: (f64, f64),
    pub throttle: f64,
    /// `Z.ctl`: the last frame's controls (the HUD's ASSIST / MANUAL and source)
    pub ctl: Option<(HeliCtl, EngineCtl)>,
    pub aim_off: (f64, f64),
    pub aim: Vector3,
    pub svc: Option<Svc>,
    pub fire_cd: f64,
    pub rk_cd: f64,
    pub bm_cd: f64,
    pub rk_side: f64,
    pub rearm_t: f64,
    pub refuelling: bool,
    pub unloaded: f64,
    /// `Z.lastDeath`: why, where (to 0.1 m), when (ms)
    pub last_death: Option<(String, [f64; 3], f64)>,
    /// the avatar write `enter(seat, 'command')` makes (`Z.pos.copy(H.pos); Z.vel.copy(H.vel)`), applied by `avatar`
    pub pending_avatar: Option<(Vector3, Vector3)>,
}
impl Default for HueyZ {
    fn default() -> Self {
        HueyZ {
            alive: true,
            dead_t: 0.0,
            handed_on: false,
            lean: (0.0, 0.0),
            throttle: 0.0,
            ctl: None,
            aim_off: (0.0, 0.0),
            aim: Vector3::new(0.0, 0.0, -1.0),
            svc: None,
            fire_cd: 0.0,
            rk_cd: 0.0,
            bm_cd: 0.0,
            rk_side: 0.0,
            rearm_t: 0.0,
            refuelling: false,
            unloaded: 0.0,
            last_death: None,
            pending_avatar: None,
        }
    }
}

/// The part of main.js's game state `G` that is the helicopter's.
#[derive(Clone, Debug, PartialEq)]
pub struct HueyG {
    /// the tank, %
    pub fuel: f64,
    /// fuel drums aboard from the caves
    pub cargo: f64,
    pub rockets: f64,
    pub bombs: f64,
    /// the landing light
    pub light: bool,
    /// `G.heliColl` (the collective kept while the stick flies the dropship / the ship)
    pub heli_coll: Option<f64>,
    pub heli_stowed: bool,
    /// `G.advT` (the advisor's timer, `?? 12`)
    pub adv_t: Option<f64>,
}
impl Default for HueyG {
    fn default() -> Self {
        HueyG {
            fuel: 100.0,
            cargo: 0.0,
            rockets: ROCKETS_MAX,
            bombs: BOMBS_MAX,
            light: false,
            heli_coll: None,
            heli_stowed: false,
            adv_t: None,
        }
    }
}

/// `heliLook()`: what the exterior model animates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeliLook {
    pub nr: f64,
    pub tx: f64,
    pub ty: f64,
    pub cone: f64,
    pub coll: f64,
    pub ped: f64,
    pub rockets: f64,
    pub light: bool,
    pub aim: Vector3,
    pub firing: bool,
    pub tail_lost: bool,
    pub rotor_hp: f64,
    pub run: bool,
    pub n1: f64,
}

/// `heliPanel(hover).sw`: the switches as the cockpit shows them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelSwitches {
    pub bat: bool,
    pub generator: bool,
    pub inv: bool,
    pub engine: bool,
    pub gov: Gov,
    pub hyd: bool,
    pub trim: bool,
    pub light: bool,
    pub sas: bool,
    pub lowrpm: bool,
    pub starter: bool,
}
/// `heliPanel(hover)`: everything the cockpit shows (hueycockpit.js). `rwr` (the APR-39's picture) is the war's and
/// `cm` is [`HueyGame::cm`]: the program hands both to the cockpit with these.
#[derive(Clone, Debug, PartialEq)]
pub struct HeliPanel {
    pub ias: f64,
    pub alt: f64,
    pub vsi: f64,
    pub pitch: f64,
    pub roll: f64,
    pub hdg: f64,
    pub slip: f64,
    pub turn: f64,
    pub agl: f64,
    pub landed: bool,
    pub nr: f64,
    pub n2: f64,
    pub n1: f64,
    pub torque: f64,
    pub egt: f64,
    pub eng_oil_p: f64,
    pub eng_oil_t: f64,
    pub xmsn_oil_p: f64,
    pub xmsn_oil_t: f64,
    pub fuel_lb: f64,
    pub fuel_pct: f64,
    pub volts: f64,
    pub amps: f64,
    pub ac: bool,
    pub hyd_psi: f64,
    pub throttle: f64,
    pub cautions: Vec<&'static str>,
    pub master_caution: bool,
    pub rpm_warn: bool,
    pub fire: bool,
    pub hover: Option<String>,
    pub avionics: f64,
    pub vrs: f64,
    pub stall: f64,
    pub sw: PanelSwitches,
    /// `ctl`: the controls after the servos (`H.c`): cx = lat, cy = lon, pedal = ped, coll
    pub ctl: (f64, f64, f64, f64),
}

/// main.js's helicopter: the flight model, the input layer, the systems, the damage model, the dispenser, the sight,
/// and the helicopter's part of `Z` and `G`.
pub struct HueyGame {
    pub h: HueySim,
    pub hi: HeliInput,
    pub sy: HeliSystems,
    pub d: HeliDamage,
    pub cm: Dispenser,
    /// `cockpit.sight` (the hi-fi cockpit has one)
    pub sight: Option<Sight>,
    pub z: HueyZ,
    pub g: HueyG,
    /// (scale1, a native option) The rounds' profile (`crate::rounds`): `Source` (the JS, the default) fires the
    /// door gun at 75 m/s and the rockets at 105 m/s; `Real` fires the M60D's M80 at 838 m/s with the whole
    /// platform velocity and the FFAR off the launcher at 34 m/s. The war it fires into must be on the same scale.
    pub scale: crate::rounds::Scale,
}

/// `_parkCtl`: nobody aboard (collective down, cyclic centred).
fn park_ctl() -> HeliCtl {
    HeliCtl {
        cx: 0.0,
        cy: 0.0,
        pedal: 0.0,
        coll: 0.0,
        sas: false,
        fire: false,
        winch: false,
        rocket: false,
        bomb: false,
        hat_x: 0.0,
        hat_y: 0.0,
        source: "PARKED".into(),
        raw: (0.0, 0.0, 0.0),
        starter: None,
        press: None,
    }
}

impl HueyGame {
    /// The helicopter as main.js makes it: `createHeliSim()` (9.81), `createHeliInput`, `createHeliSystems`,
    /// `createDamage()` on the game's dice, the M130, the sight when the cockpit has one.
    pub fn new(d: HeliDamage, sight: bool) -> HueyGame {
        HueyGame {
            h: HueySim::new(9.81),
            hi: HeliInput::new(),
            sy: HeliSystems::new(),
            d,
            cm: Dispenser::new(m130_spec()),
            sight: if sight { Some(Sight::new()) } else { None },
            z: HueyZ::default(),
            g: HueyG::default(),
            scale: crate::rounds::Scale::Source,
        }
    }

    // -------------------------------------------------------------------------------------------- resetZarch
    /// `resetZarch(fromPad, spot)`: a fresh helicopter at `spot` (else `spawnSpot()`): on the deck / pad hot at flight
    /// idle with the throttle rolling on (`?cold`: cold and dark), in the air running.
    pub fn reset_zarch<W: HueyWorld + ?Sized>(
        &mut self,
        w: &mut W,
        from_pad: bool,
        spot: Option<Spot>,
        z: &mut Avatar,
    ) {
        let sp = spot.unwrap_or_else(|| w.spawn_spot());
        w.heli_ai_off();
        self.z.handed_on = false;
        let cold = from_pad && w.param_cold();
        self.h.reset(
            Vector3::new(sp.x, sp.y - heli_k::SKID_Y, sp.z),
            sp.yaw,
            from_pad,
            if cold {
                -1.0
            } else if from_pad {
                0.0
            } else {
                1.0
            },
        );
        self.hi.set_collective(0.0);
        self.sy.reset(&mut self.d, cold);
        if !from_pad {
            self.sy.grip = 1.0;
            self.sy.auto = None;
        }
        z.pos = self.h.pos;
        z.vel = Vector3::new(0.0, 0.0, 0.0);
        self.z.lean = (0.0, 0.0);
        z.landed = from_pad;
        self.z.alive = true;
        w.show_heli();
    }

    // -------------------------------------------------------------------------------------------- switches
    /// `doSwitch(id)`: a cockpit switch (clicked, or a key / HOTAS button).
    pub fn do_switch<W: HueyWorld + ?Sized>(&mut self, w: &mut W, id: &str) {
        w.cockpit_press(id);
        w.sfx(Sfx::Ui);
        match id {
            "engine" => self.toggle_engine(w),
            "hyd" => {
                self.d.hyd_boost = !self.d.hyd_boost;
                w.say(if self.d.hyd_boost { "HYDRAULIC BOOST ON" } else { "HYDRAULIC BOOST OFF" }, 1.4);
            }
            "sas" => self.hi.toggle_sas(&mut |t, s| w.say(t, s)),
            "light" => {
                self.g.light = !self.g.light;
                w.say(if self.g.light { "LANDING LIGHT ON" } else { "LANDING LIGHT OFF" }, 1.2);
            }
            "radio" => w.call_logistics(),
            "sight" if self.sight.is_some() => {
                let on = self.sight.as_mut().unwrap().toggle(None);
                w.say(if on { "ARMAMENT SIGHT  -  OPERATE" } else { "ARMAMENT SIGHT  -  STOWED" }, 1.2);
            }
            "sightLamp" if self.sight.is_some() => {
                let on = self.sight.as_mut().unwrap().lamp_toggle();
                w.say(if on { "SIGHT RETICLE LAMP ON" } else { "SIGHT RETICLE LAMP OFF" }, 1.2);
            }
            "sightBril" if self.sight.is_some() => {
                let b = self.sight.as_mut().unwrap().brighter();
                w.say(&format!("SIGHT RETICLE {}%", js_num_str(m::round(b * 100.0))), 1.0);
            }
            "fire" => {
                let r = self.d.extinguish();
                w.say(if r == "FIRE OUT" { "FIRE EXTINGUISHED" } else { r }, 1.6);
                if r == "FIRE OUT" {
                    w.sfx(Sfx::Refuel);
                }
            }
            "bat" | "gen" | "inv" | "gov" | "trim" | "lowrpm" | "starter" | "mc" => {
                let on = self.sy.toggle(id);
                let name = match id {
                    "bat" => Some("BATTERY"),
                    "gen" => Some("MAIN GENERATOR"),
                    "inv" => Some("INVERTER"),
                    "gov" => Some("GOVERNOR"),
                    "trim" => Some("FORCE TRIM"),
                    "lowrpm" => Some("LOW RPM AUDIO"),
                    "starter" => Some("STARTER"),
                    _ => None,
                };
                if let Some(name) = name {
                    let b = matches!(on, Some(SwitchPos::On(true)) | Some(SwitchPos::Gov(_)));
                    let t = if id == "gov" {
                        let g = match on {
                            Some(SwitchPos::Gov(g)) => g,
                            _ => unreachable!(),
                        };
                        format!(
                            "GOVERNOR {}{}",
                            g.as_str(),
                            if g == Gov::Emer { "  -  MANAGE THE RPM WITH THE THROTTLE (PGUP / PGDN)" } else { "" }
                        )
                    } else if id == "starter" {
                        (if b { "STARTER ENGAGED  -  RELEASES AT 40% N1" } else { "STARTER RELEASED" }).to_string()
                    } else {
                        format!("{name} {}", if b { "ON" } else { "OFF" })
                    };
                    w.say(&t, 1.6);
                }
            }
            _ => {}
        }
    }

    /// `toggleEngine()` (I): cut the fuel (autorotate); with the engine stopped, the whole start sequence on one key.
    pub fn toggle_engine<W: HueyWorld + ?Sized>(&mut self, w: &mut W) {
        if self.d.engine_switch && (self.h.run || self.sy.auto.is_some()) {
            self.d.engine_switch = false;
            self.sy.cut();
            w.say("MAIN FUEL OFF  -  ENGINE CUT  -  AUTOROTATE", 1.8);
            return;
        }
        if self.d.h("engine") <= 0.05 {
            self.d.engine_switch = !self.d.engine_switch;
            w.say("ENGINE WILL NOT START", 1.6);
            return;
        }
        if self.h.run {
            self.d.engine_switch = true;
            w.say("MAIN FUEL ON", 1.2);
            return;
        }
        self.sy.quick_start(&mut self.d);
        w.say("ENGINE START  -  STARTER ENGAGED", 1.8);
    }

    /// `operateSwitch(id, alternate)`: the click goes to the dropship, the jets, the armour, another craft, or the
    /// Huey's `doSwitch`. Answers where it went; the program makes the call for every route but [`SwitchRoute::Heli`].
    pub fn operate_switch<W: HueyWorld + ?Sized>(&mut self, w: &mut W, id: &str, route: SwitchRoute) -> SwitchRoute {
        if route == SwitchRoute::Heli {
            self.do_switch(w, id);
        }
        route
    }

    // -------------------------------------------------------------------------------------------- damage, death
    /// `hurtHeli(amount, why, part)`: break a part instead of killing outright (`part` `None`: by exposure).
    pub fn hurt_heli<W: HueyWorld + ?Sized>(&mut self, w: &mut W, amount: f64, why: &str, part: Option<&str>) {
        if w.bench() {
            return;
        }
        if w.craft() != "heli" {
            w.hurt_active(amount, why);
            return;
        }
        let p = self.d.hit(amount, part);
        let name = part_name(p);
        if !w.sfx(Sfx::Hit) {
            w.sfx(Sfx::Boom(0.3));
        }
        let mm = self.d.mods();
        let msg = if p == "tail" && mm.tail == 0.0 {
            "TAIL ROTOR SHOT AWAY  -  CUT THE ENGINE OR FLY FAST".to_string()
        } else if p == "engine" && self.d.fire {
            "ENGINE FIRE  -  PRESS O TO EXTINGUISH".to_string()
        } else if p == "rotor" && mm.lift == 0.0 {
            "MAIN ROTOR DESTROYED".to_string()
        } else if p == "fuel" && self.d.h("fuel") < 0.75 {
            "FUEL TANK HIT  -  LEAKING".to_string()
        } else {
            format!("{why}  -  {name} HIT")
        };
        w.say(&msg, 2.0);
    }

    /// `killPlayerZ(why)`: the helicopter is lost.
    pub fn kill_player_z<W: HueyWorld + ?Sized>(&mut self, w: &mut W, why: &str) {
        w.cancel_rescue();
        if !self.z.alive {
            return;
        }
        self.z.alive = false;
        self.z.dead_t = 2.4;
        let p = self.h.pos;
        self.z.last_death =
            Some((why.to_string(), [to_fixed_num(p.x, 1), to_fixed_num(p.y, 1), to_fixed_num(p.z, 1)], w.now()));
        w.explode_huey(p);
        w.sfx(Sfx::Boom(1.2));
        w.sfx(Sfx::Engine(0.0));
        w.heli_ai_off();
        self.z.handed_on = false;
        w.airlift_lost();
        let mine = w.craft() == "heli";
        w.on_unit_lost("heli", why, mine);
        if !mine {
            w.feed(&format!("HUEY LOST  -  {why}"), "bad");
            return;
        }
        w.say(why, 2.0);
    }

    // -------------------------------------------------------------------------------------------- service, advisor
    /// `serviceAt(x, z)`: refuel / repair / rearm / unload on our carrier's deck or a friendly pad.
    pub fn service_at<W: HueyWorld + ?Sized>(w: &W, x: f64, z: f64) -> Option<Svc> {
        if w.carrier_at(x, z) {
            return Some(Svc { name: "ALBATROSS".into(), deck: true, pad: None });
        }
        for (i, p) in w.pads().iter().enumerate() {
            if p.owner == 1 && m::hypot2(x - p.x, z - p.z) < p.r + 1.0 {
                return Some(Svc { name: p.name.clone(), deck: false, pad: Some(i) });
            }
        }
        None
    }

    /// `service(svc, dt, piloted)`: a parked helicopter is serviced quietly.
    pub fn service<W: HueyWorld + ?Sized>(&mut self, w: &mut W, svc: &Svc, dt: f64, piloted: bool) {
        let say = |w: &mut W, t: &str, s: f64| {
            if piloted {
                w.say(t, s)
            }
        };
        let fill = min(min(w.res(), 20.0 * dt), 100.0 - self.g.fuel);
        let res = w.res() - fill;
        w.set_res(res);
        self.g.fuel += fill;
        if self.g.cargo > 0.0 {
            let u = min(min(self.g.cargo, 30.0 * dt), RES_MAX - w.res());
            self.g.cargo -= u;
            let res = w.res() + u;
            w.set_res(res);
            self.z.unloaded = (if truthy(self.z.unloaded) { self.z.unloaded } else { 0.0 }) + u;
            if self.g.cargo <= 0.01 && self.z.unloaded > 0.0 {
                say(w, &format!("FUEL UNLOADED  -  STORES {}", js_num_str(m::round(w.res()))), 2.0);
                w.add_score(m::round(self.z.unloaded * 5.0));
                self.z.unloaded = 0.0;
            }
        }
        if self.d.damaged() {
            self.d.repair(0.25 * dt);
            if !self.d.damaged() {
                say(w, "REPAIRS COMPLETE", 1.5);
            }
        }
        self.z.rearm_t = (if truthy(self.z.rearm_t) { self.z.rearm_t } else { 0.0 }) - dt;
        let cm_loading = self.cm.rearm(dt);
        let arming = self.g.rockets < ROCKETS_MAX || self.g.bombs < BOMBS_MAX;
        if arming && self.z.rearm_t <= 0.0 {
            self.z.rearm_t = 0.35;
            if self.g.rockets < ROCKETS_MAX {
                self.g.rockets = min(ROCKETS_MAX, self.g.rockets + 2.0);
            } else {
                self.g.bombs += 1.0;
            }
            if piloted {
                w.sfx(Sfx::Blip(700.0, 900.0, 0.05, "square", 0.05));
            }
        }
        if fill > 0.0 || arming || cm_loading {
            self.z.refuelling = true;
        } else if self.z.refuelling {
            self.z.refuelling = false;
            let t = if w.res() < 1.0 {
                "FUEL STORES EMPTY  -  TAKE FUEL ISLANDS OR LOOT ENEMY CAVES".to_string()
            } else {
                format!("{}  -  FUELLED AND ARMED", svc.name)
            };
            say(w, &t, 1.6);
        }
    }

    /// `refuelAtBase()` (the 2D cave's home pad).
    pub fn refuel_at_base<W: HueyWorld + ?Sized>(&mut self, w: &mut W) {
        w.sfx(Sfx::Dock);
        w.sfx(Sfx::Engine(0.0));
        if self.g.fuel < 99.0 {
            w.say("REFUELLED", 1.5);
        }
        self.g.fuel = 100.0;
    }

    /// `advise(dt)`: every so often, the next thing worth doing. `p` is the avatar's position (`Z.pos`).
    pub fn advise<W: HueyWorld + ?Sized>(&mut self, w: &mut W, dt: f64, p: Vector3) {
        self.g.adv_t = Some(self.g.adv_t.unwrap_or(12.0) - dt);
        if self.g.adv_t.unwrap() > 0.0 {
            return;
        }
        self.g.adv_t = Some(45.0);
        if let Some((bx, bz)) = w.battleship() {
            w.feed(
                &format!(
                    "ADVISOR: THE LEVIATHAN IS {}m {}  -  BOMB IT (B) BEFORE IT REACHES THE ALBATROSS",
                    js_num_str(m::round(m::hypot2(bx - p.x, bz - p.z))),
                    bearing(bx - p.x, bz - p.z)
                ),
                "bad",
            );
            return;
        }
        if w.enemy_bship() > 55.0 {
            w.feed(
                &format!(
                    "ADVISOR: THE LEVIATHAN IS {}% BUILT  -  BOMB THEIR FACTORIES AND THE IRONHOLD SHIPYARD",
                    js_num_str(w.enemy_bship().floor())
                ),
                "bad",
            );
            return;
        }
        let isl = w.islands();
        let mut best: Option<&Island> = None;
        let mut bd = 1e9;
        for i in &isl {
            if i.owner != 1 && !i.cave {
                let d = m::hypot2(i.pad_x - p.x, i.pad_z - p.z) * (if i.owner == 0 { 1.0 } else { 1.6 });
                if d < bd {
                    bd = d;
                    best = Some(i);
                }
            }
        }
        if let Some(b) = best {
            let d = js_num_str(m::round(m::hypot2(b.pad_x - p.x, b.pad_z - p.z)));
            let dir = bearing(b.pad_x - p.x, b.pad_z - p.z);
            let t = if b.owner == 0 {
                format!(
                    "ADVISOR: {} ({}) IS UNCLAIMED, {d}m {dir}  -  LAND ON ITS PAD OR SEND A SEA KNIGHT (M, 1)",
                    b.name,
                    kind_name(&b.kind)
                )
            } else {
                format!("ADVISOR: {} IS ENEMY-HELD, {d}m {dir}  -  SILENCE ITS GUNS, THEN LAND ON IT", b.name)
            };
            w.feed(&t, "info");
            return;
        }
        if let Some(f) = isl.iter().find(|i| i.cave && i.owner == 2) {
            w.feed(&format!("ADVISOR: STEAL THE POD FROM THE CAVE UNDER {} TO TAKE IT", f.name), "info");
        }
    }

    // -------------------------------------------------------------------------------------------- views
    /// `heliLook()`: what the exterior model animates.
    pub fn heli_look(&self) -> HeliLook {
        let h = &self.h;
        HeliLook {
            nr: h.rpm(),
            tx: h.tx,
            ty: h.ty,
            cone: 0.03 + 0.03 * min(1.5, h.thrust / (h.mass() * 9.81)),
            coll: h.c.coll,
            ped: h.c.ped,
            rockets: self.g.rockets,
            light: self.g.light,
            aim: self.z.aim,
            firing: self.z.fire_cd > 0.06,
            tail_lost: self.d.h("tail") <= 0.0,
            rotor_hp: self.d.h("rotor"),
            run: h.run,
            n1: h.n1,
        }
    }

    /// `heliPanel(hover)`: everything the cockpit shows (`hover`: the switch under the cursor).
    pub fn heli_panel(&self, hover: Option<&str>) -> HeliPanel {
        let h = &self.h;
        let (pitch, roll, _) = h.attitude();
        let mm = self.d.mods();
        let s = &self.sy;
        HeliPanel {
            ias: h.ias,
            alt: h.pos.y * 3.28084,
            vsi: h.vel.y * 196.85,
            pitch,
            roll: -roll,
            hdg: h.heading(),
            slip: h.slip,
            turn: -h.w.y,
            agl: h.agl,
            landed: h.landed,
            nr: h.rpm(),
            n2: h.n2,
            n1: h.n1,
            torque: h.torque,
            egt: h.egt,
            eng_oil_p: s.eng_oil_p,
            eng_oil_t: s.eng_oil_t,
            xmsn_oil_p: s.xmsn_oil_p,
            xmsn_oil_t: s.xmsn_oil_t,
            fuel_lb: self.g.fuel / 100.0 * 1358.0,
            fuel_pct: self.g.fuel,
            volts: s.volts,
            amps: s.amps,
            ac: s.ac,
            hyd_psi: if mm.hyd_ok { 1000.0 * min(1.0, h.rpm() * 1.5) } else { 0.0 },
            throttle: s.grip,
            cautions: s.cautions.clone(),
            master_caution: s.master_caution,
            rpm_warn: s.rpm_warn,
            fire: self.d.fire,
            hover: hover.map(String::from),
            avionics: self.d.h("avionics"),
            vrs: h.vrs,
            stall: h.stall,
            sw: PanelSwitches {
                bat: s.bat,
                generator: s.generator,
                inv: s.inv,
                engine: self.d.engine_switch,
                gov: s.gov,
                hyd: self.d.hyd_boost,
                trim: s.trim,
                light: self.g.light,
                sas: self.hi.sas,
                lowrpm: s.low_rpm_audio,
                starter: h.starter,
            },
            ctl: (h.c.lat, h.c.lon, h.c.ped, h.c.coll),
        }
    }

    /// `hueyLine(ias, hdg, agl, c)`: the numbers line under the external views (`c`: `Z.ctl || {}`: its `sas` and
    /// `source`).
    pub fn huey_line(&self, ias: f64, hdg: f64, agl: f64, sas: bool, source: &str) -> String {
        let h = &self.h;
        let flags: Vec<&str> = [
            (h.vrs > 0.4, "VORTEX RING!"),
            (self.sy.rpm_warn, "RPM!"),
            (h.stall > 0.3, "BLADE STALL!"),
            (h.torque > 52.0, "OVERTORQUE"),
            (self.sy.gov == Gov::Emer, "GOV EMER"),
        ]
        .iter()
        .filter(|f| f.0)
        .map(|f| f.1)
        .collect();
        let flags = flags.join("  ");
        // `(H.vel.y * 196.85 / 100).toFixed(0) * 100`: the string back to a number
        let vs = to_fixed_num(h.vel.y * 196.85 / 100.0, 0) * 100.0;
        let mut hd = to_fixed(hdg, 0);
        while hd.chars().count() < 3 {
            hd.insert(0, '0');
        }
        format!(
            "NR {}%  TQ {} PSI  N1 {}%  EGT {}°  IAS {}kt  VS {}fpm  AGL {}m  HDG {}  COLL {}%  {}  [{}]{}",
            to_fixed(h.rpm() * 100.0, 0),
            to_fixed(h.torque, 0),
            to_fixed(h.n1 * 100.0, 0),
            to_fixed(h.egt, 0),
            to_fixed(ias, 0),
            js_num_str(vs),
            to_fixed(agl, 0),
            hd,
            to_fixed(h.coll * 100.0, 0),
            if sas { "ASSIST" } else { "MANUAL" },
            source,
            if flags.is_empty() { String::new() } else { format!("  {flags}") }
        )
    }

    /// `hueyHint()`: what to do next, from the start sequence to the emergencies.
    pub fn huey_hint(&self) -> String {
        let h = &self.h;
        let s = &self.sy;
        let n1 = js_num_str(m::round(h.n1 * 100.0));
        if !h.run && h.n1 < 0.1 && s.auto.is_none() && !h.starter {
            return (if self.d.h("engine") <= 0.05 {
                "ENGINE DEAD  -  AUTOROTATE, OR CALL LOGISTICS ON THE GROUND (L)"
            } else if !h.landed {
                "ENGINE OUT  -  COLLECTIVE DOWN, KEEP 324 RPM, 70 KT, FLARE AT ~100 FT, CUSHION WITH THE COLLECTIVE"
            } else {
                "ENGINE OFF  -  I: QUICK START  ·  BY HAND: BAT, MAIN FUEL, THROTTLE TO IDLE (PGUP), HOLD STARTER (HOME) TO 40% N1"
            })
            .to_string();
        }
        if h.hung {
            return format!("HUNG START  -  N1 {n1}%  -  HOLD THE STARTER (HOME) TO 40% N1");
        }
        if h.starter || s.auto == Some(AutoSeq::Crank) || (h.run && h.n1 < 0.6) {
            return format!(
                "STARTING  -  N1 {n1}%  EGT {}°C{}{}",
                to_fixed(h.egt, 0),
                if h.run { "  -  LIGHT-OFF" } else { "" },
                if h.n1 > 0.4 { "  -  RELEASE THE STARTER" } else { "" }
            );
        }
        if h.landed && s.grip < 0.95 {
            return if s.auto == Some(AutoSeq::Rollon) {
                format!("THROTTLE ROLLING ON  -  NR {}%", js_num_str(m::round(h.rpm() * 100.0)))
            } else {
                "FLIGHT IDLE  -  OPEN THE THROTTLE (PGUP) TO 6600 RPM".to_string()
            };
        }
        if h.landed && h.rpm() < 0.95 {
            return format!("ROTOR COMING UP TO 324 RPM  -  NR {}%", js_num_str(m::round(h.rpm() * 100.0)));
        }
        if h.landed {
            return String::new();
        }
        if !h.driven && h.rpm() > 0.3 {
            return "AUTOROTATION  -  COLLECTIVE TO HOLD 324 RPM, 70 KT, FLARE AT ~100 FT, CUSHION WITH THE COLLECTIVE"
                .into();
        }
        if h.vrs > 0.5 {
            return "VORTEX RING STATE  -  FORWARD CYCLIC: FLY OUT OF YOUR OWN DOWNWASH".into();
        }
        if h.stall > 0.3 {
            return "RETREATING BLADE STALL  -  SLOW DOWN, LOWER THE COLLECTIVE".into();
        }
        if s.rpm_warn && h.rpm() < 0.93 {
            return "LOW ROTOR RPM  -  LOWER THE COLLECTIVE".into();
        }
        if h.torque > 52.0 {
            return "OVERTORQUE  -  50 PSI IS THE LIMIT".into();
        }
        String::new()
    }

    /// `hueySound(piloted)`: the blade slap, turbine and low-rotor horn (audio.js); without `sfx.huey` the generic
    /// engine tone.
    pub fn huey_sound<W: HueyWorld + ?Sized>(&self, w: &mut W, piloted: bool) {
        let h = &self.h;
        if !w.has_huey_sound() {
            w.sfx(Sfx::Engine(h.rpm() * (0.25 + 0.75 * h.coll)));
            return;
        }
        let vol = if piloted {
            if w.craft() == "heli" { 1.0 } else { 0.0 }
        } else {
            max(0.0, 1.0 - w.cam_pos().distance_to(h.pos) / 220.0) * (if w.active_is_air() { 0.0 } else { 1.0 })
        };
        let alive = if w.zarch() { self.z.alive } else { w.cave_alive() };
        let s = HueySound {
            nr: h.rpm(),
            n1: h.n1,
            load: h.thrust / (h.mass() * 9.81),
            torque: h.torque,
            vib: h.vib,
            horn: piloted && self.sy.horn,
            inside: piloted && w.cockpit_visible(),
            spd: m::hypot2(h.vel.x, h.vel.z),
            on: if w.playing() && alive && !self.g.heli_stowed { vol } else { 0.0 },
        };
        w.sfx(Sfx::Huey(s));
    }

    // -------------------------------------------------------------------------------------------- updateHeli
    /// `updateHeli(dt, inp, piloted)`: the Huey on the surface. piloted: you fly it (the input, the weapons, the
    /// rescue, the helm, the advisor, the avatar `z`); parked: nobody aboard, collective down, the engine left running,
    /// the crew's AI may fly her home, she still refuels on a friendly pad and can still be lost.
    pub fn update_heli<W: HueyWorld + ?Sized>(&mut self, w: &mut W, dt: f64, piloted: bool, z: &mut Avatar) {
        if let Some((p, v)) = self.z.pending_avatar.take() {
            z.pos = p;
            z.vel = v;
        }
        if piloted && self.z.alive {
            self.advise(w, dt, z.pos);
        }
        if !self.z.alive {
            // COMMANDER: a lost Huey is gone; with the commander aboard, the next unit comes after the crew timer
            self.z.dead_t -= dt;
            if self.z.dead_t <= 0.0 && !w.over() && piloted && !self.z.handed_on {
                self.z.handed_on = true;
                w.auto_next();
            }
            return;
        }
        if self.g.heli_stowed {
            return;
        }
        let mods = fm_mods(&self.d);
        let mut ctl: HeliCtl;
        let eng: EngineCtl;
        let mut inp_fire = false;
        let mut inp: Option<HueyInput> = None;
        if piloted {
            let i = w.input();
            inp_fire = i.fire;
            let mut said: Vec<(String, f64)> = Vec::new();
            ctl = self.hi.read(
                dt,
                Some(&self.h),
                &i.keys,
                i.hotas.as_ref(),
                i.hw,
                self.sy.trim,
                Some(&mods),
                &mut |t, s| said.push((t.to_string(), s)),
            );
            for (t, s) in said {
                w.say(&t, s);
            }
            // the raw stick (not the stability assist's output)
            let mut raw = ctl.clone();
            raw.cx = ctl.raw.0;
            raw.cy = ctl.raw.1;
            raw.pedal = ctl.raw.2;
            w.drop_update(dt, &raw, &self.h);
            let at_helm = w.helm_active();
            w.helm_update(dt, &raw, i.helm_up, i.helm_down);
            if at_helm && !w.helm_active() {
                self.hi.set_collective(self.g.heli_coll.unwrap_or(0.0));
            }
            if w.drop_controlling() || w.helm_active() {
                // the stick flies the dropship / canopies / ship
                ctl.cx = 0.0;
                ctl.cy = 0.0;
                ctl.pedal = 0.0;
                ctl.fire = false;
                ctl.rocket = false;
                ctl.bomb = false;
                inp_fire = false;
                ctl.coll = self.g.heli_coll.unwrap_or(0.0);
            } else {
                self.g.heli_coll = Some(ctl.coll);
            }
            self.sy.starter_key = i.home || ctl.starter == Some(true);
            if let Some(hp) = ctl.press {
                if !w.drop_controlling() && !w.helm_active() {
                    if hp.sas {
                        self.do_switch(w, "sas");
                    }
                    if hp.trim {
                        self.do_switch(w, "trim");
                    }
                    if hp.light {
                        self.do_switch(w, "light");
                    }
                    if hp.view {
                        let v = !w.cockpit_cam();
                        w.set_cockpit_cam(v);
                        if !v && w.pointer_locked() {
                            w.exit_pointer_lock();
                        }
                        let t = if v {
                            "COCKPIT VIEW"
                        } else if w.chase_cam() {
                            "CHASE CAMERA"
                        } else {
                            "FIXED CAMERA"
                        };
                        w.say(t, 1.2);
                    }
                }
            }
            let key_grip = (if i.page_up { 1.0 } else { 0.0 }) - (if i.page_down { 1.0 } else { 0.0 });
            eng = self.sy.controls(dt, &self.h, &self.d, key_grip);
            // tests (scenes): the crew's AI flies her with you aboard
            if w.bench_ai() && w.heli_ai_phase() != "off" {
                if let Some(a) = w.heli_ai_step(&self.h, dt) {
                    ctl.cx = a.cx;
                    ctl.cy = a.cy;
                    ctl.pedal = a.pedal;
                    ctl.coll = a.coll;
                }
            }
            inp = Some(i);
        } else {
            ctl = park_ctl();
            self.sy.starter_key = false;
            if w.heli_ai_phase() != "off" {
                // COMMANDER: left in the air - the crew flies her home
                if let Some(a) = w.heli_ai_step(&self.h, dt) {
                    ctl.cx = a.cx;
                    ctl.cy = a.cy;
                    ctl.pedal = a.pedal;
                    ctl.coll = a.coll;
                }
                if w.heli_ai_phase() == "landed" && self.h.landed && self.h.c.coll < 0.05 {
                    w.heli_ai_off();
                    let t = match w.heli_ai_dest() {
                        Some(d) if !d.is_empty() => format!("HUEY DOWN SAFELY AT {d}"),
                        _ => "HUEY DOWN SAFELY".to_string(),
                    };
                    w.feed(&t, "good");
                }
            }
            if w.drop_active() || w.drop_flying() {
                w.drop_update(dt, &ctl, &self.h);
            }
            eng = self.sy.controls(dt, &self.h, &self.d, 0.0);
        }
        // fuel drums from the caves; AIRLIFT: the troops aboard
        self.h.extra_mass = Some(self.g.cargo * 3.0 + w.airlift_mass());
        let mut c = Ctl { coll: ctl.coll, cx: ctl.cx, cy: ctl.cy, pedal: ctl.pedal, ..Ctl::default() };
        eng.merge(&mut c);
        let ev = {
            let wr: &W = w;
            let gy = |x: f64, z: f64| wr.ground_y(x, z);
            let wa = |x: f64, z: f64| wr.water_at(x, z);
            let sv = |x: f64, z: f64| wr.surf_vel(x, z);
            let ext = |hh: f64, hs: &HueySim, fw: &mut Vector3, tw: &mut Vector3| wr.airlift_force(hh, hs, fw, tw);
            let env = Env {
                ground_y: &gy,
                water: &wa,
                surf_vel: Some(&sv),
                mods: Some(mods),
                fuel: Some(self.g.fuel),
                ext: if wr.airlift_ext() { Some(&ext) } else { None },
            };
            self.h.step(dt, &c, &env)
        };
        self.sy.update(dt, &self.h, self.h.landed, &self.d, self.g.fuel, self.g.light);
        w.airlift_update(dt, piloted, &ctl, self.z.alive);
        if piloted {
            for e in self.h.events.clone() {
                if e.e == EventKind::Overtemp {
                    self.d.hit(0.2, Some("engine"));
                    w.say("ENGINE OVERTEMP  -  EGT PAST 760°C", 2.0);
                }
                if e.e == EventKind::Flameout
                    && self.d.engine_switch
                    && self.g.fuel > 0.0
                    && self.d.h("engine") > 0.05
                    && !self.sy.quick
                {
                    w.say("FLAME-OUT  -  AUTOROTATE", 1.6);
                }
            }
        }
        if self.h.mast_bump > 0.25 {
            self.h.mast_bump = 0.0;
            self.d.hit(0.3, Some("rotor"));
            w.say("MAST BUMPING  -  LOW G: EASE THE CYCLIC, COLLECTIVE UP", 2.5);
            w.sfx(Sfx::Boom(0.3));
        }
        self.g.fuel = max(0.0, self.g.fuel - self.d.update(dt));
        let fw = self.h.forward();
        if piloted {
            z.pos = self.h.pos;
            z.vel = self.h.vel;
            z.landed = self.h.landed;
            self.z.throttle = self.h.coll * self.h.rpm();
            self.z.ctl = Some((ctl.clone(), eng));
            let fl = m::hypot2(fw.x, fw.z);
            if fl > 0.15 {
                z.facing = (fw.x / fl, fw.z / fl);
            }
            let k = 1.0 - m::exp(-6.0 * dt);
            self.z.aim_off.0 = lerp(self.z.aim_off.0, -or0(Some(ctl.hat_x)) * 0.26, k);
            self.z.aim_off.1 = lerp(self.z.aim_off.1, or0(Some(ctl.hat_y)) * 0.26, k);
            let right = Vector3::new(1.0, 0.0, 0.0).apply_quaternion(self.h.q);
            self.z.aim = fw.apply_axis_angle(self.h.up(), self.z.aim_off.0).apply_axis_angle(right, self.z.aim_off.1);
        }
        // the T53 fuel flow, scaled to the game tank (heli.js)
        self.g.fuel = max(0.0, self.g.fuel - fuel_burn_pct(&self.h) * dt);
        if piloted && self.g.fuel <= 0.0 && !self.h.landed {
            w.say("FUEL EXHAUSTED  -  AUTOROTATE AND SET DOWN SAFELY", 0.5);
        }
        if piloted {
            w.update_rescue(dt, self.h.landed, false);
        }
        // they share a mixer: one at a time
        if piloted && w.drop_flying() {
            let l = w.drop_engine_level();
            w.sfx(Sfx::Engine(l));
        } else if piloted && w.helm_active() {
            w.sfx(Sfx::Engine(0.3));
        } else {
            self.huey_sound(w, piloted);
        }
        let svc = if self.h.landed { Self::service_at(w, self.h.pos.x, self.h.pos.z) } else { None };
        self.z.svc = svc.clone();
        if let Some(svc) = svc {
            self.service(w, &svc, dt, piloted);
        } else if ev == Some(EventKind::Water) {
            self.kill_player_z(w, "DITCHED IN THE WATER");
        } else if ev == Some(EventKind::Rotor) {
            self.kill_player_z(w, "ROTOR STRIKE");
        } else if ev == Some(EventKind::Tailstrike) {
            set_hp(&mut self.d, "tail", 0.0);
            w.say("TAIL STRIKE  -  TAIL ROTOR GONE", 2.2);
            w.sfx(Sfx::Boom(0.5));
        } else if ev == Some(EventKind::Hardland) {
            self.d.hit(0.35, Some("skids"));
            self.d.hit(0.15, Some("xmsn"));
            w.say("HARD LANDING  -  SKIDS AND GEARBOX DAMAGED", 2.0);
            w.sfx(Sfx::Boom(0.4));
        } else if ev == Some(EventKind::Crash) {
            self.kill_player_z(w, "CRASHED");
        }
        if !self.z.alive {
            return;
        }
        // rotor downwash: dust (or spray over water) blown out radially under the disc (ngc_fx::rotor_wash)
        w.rotor_wash(self.h.pos.x, self.h.pos.z, self.h.agl, self.h.rpm(), self.h.thrust, dt);
        if !piloted {
            return;
        }
        let i = inp.unwrap();
        // weapons: door gun (F / trigger), rocket pods (G / button 3), bombs (B / button 5)
        self.z.fire_cd -= dt;
        self.z.rk_cd = (if truthy(self.z.rk_cd) { self.z.rk_cd } else { 0.0 }) - dt;
        self.z.bm_cd = (if truthy(self.z.bm_cd) { self.z.bm_cd } else { 0.0 }) - dt;
        let p = self.h.pos;
        if (inp_fire || ctl.fire) && self.z.fire_cd <= 0.0 {
            // (scale1) Real: the M60D's 550-650 rounds a minute (FM 1-140 A-12): 600, one every 0.1 s
            self.z.fire_cd = if self.scale.real() { 0.1 } else { 0.14 };
            w.sfx(Sfx::Shot);
            w.voice("doorGun");
            let aim = self.z.aim;
            let v = if self.scale.real() {
                crate::rounds::launch(crate::rounds::spec(crate::rounds::Ball::M80), aim, z.vel)
            } else {
                aim.multiply_scalar(75.0).add_scaled_vector(z.vel, 0.5)
            };
            w.fire_bullet(p.add_scaled_vector(aim, 5.0), v);
            if w.has_casing() {
                // RENDERKIT fx: brass out of the door
                let rk = Vector3::new(1.5, -0.5, -0.4).apply_quaternion(self.h.q);
                let a0 = p.x + rk.x;
                let a1 = p.y + rk.y;
                let a2 = p.z + rk.z;
                let a3 = z.vel.x + rnd2(w, -1.0, 1.0) + rk.x * 1.5;
                let a4 = z.vel.y + rnd2(w, 0.5, 2.0);
                let a5 = z.vel.z + rnd2(w, -1.0, 1.0) + rk.z * 1.5;
                w.casing([a0, a1, a2, a3, a4, a5]);
            }
        }
        if ((i.key_g && !w.drop_controlling()) || ctl.rocket) && self.z.rk_cd <= 0.0 {
            if self.g.rockets > 0.0 {
                self.z.rk_cd = 0.2;
                self.g.rockets -= 1.0;
                self.z.rk_side = -(if truthy(self.z.rk_side) { self.z.rk_side } else { 1.0 });
                let p0 = p.add(Vector3::new(1.7 * self.z.rk_side, -0.4, -0.6).apply_quaternion(self.h.q));
                // the M158 launchers are fixed, boresighted to the airframe: the rockets leave along the forward axis
                let v = if self.scale.real() {
                    crate::rounds::launch(crate::rounds::spec(crate::rounds::Ball::Ffar), fw, z.vel)
                } else {
                    fw.multiply_scalar(105.0).add(z.vel)
                };
                w.fire_rocket(p0, v);
                w.flash(p0, 0.35);
                if let Some(s) = self.sight.as_mut() {
                    if w.cockpit_visible() && !s.deployed {
                        s.toggle(Some(true));
                        w.say("ARMAMENT SIGHT  -  OPERATE (`)", 1.2);
                    }
                }
            } else {
                self.z.rk_cd = 1.0;
                w.say("ROCKETS EMPTY  -  REARM ON THE CARRIER OR A FRIENDLY PAD", 1.4);
            }
        }
        if ((i.key_b && !w.drop_controlling()) || ctl.bomb) && self.z.bm_cd <= 0.0 {
            if self.g.bombs > 0.0 {
                self.z.bm_cd = 0.45;
                self.g.bombs -= 1.0;
                w.drop_bomb(p.add(Vector3::new(0.0, -2.3, 0.0)), z.vel);
            } else {
                self.z.bm_cd = 1.0;
                w.say("BOMBS GONE  -  REARM ON THE CARRIER OR A FRIENDLY PAD", 1.4);
            }
        }
        // CM: the M130 dispenser - HOTAS buttons, then the queued program leaves the tail boom
        if !w.drop_controlling() && !w.helm_active() {
            let pr = i.hotas.as_ref().and_then(|s| s.pressed).unwrap_or_default();
            if pr.flare {
                self.cm_press(w, CmKind::Flare);
            }
            if pr.chaff {
                self.cm_press(w, CmKind::Chaff);
            }
        }
        let pose = CmPose { pos: self.h.pos, q: self.h.q, vel: self.h.vel };
        if let Some(d) = self.cm.update(dt, Some(&pose), w.now()) {
            w.drop_cm(d);
        }
        if let Some(hb) = w.hole_of(p.x, p.z) {
            if p.y < hb - 0.5 && z.vel.y < 0.0 {
                w.enter_cave(p.x, p.z);
            }
        }
    }

    /// `cmH.press(kind)` with cm.js's "OUT" blip.
    fn cm_press<W: HueyWorld + ?Sized>(&mut self, w: &mut W, k: CmKind) {
        let empty = self.cm.armed && (if k == CmKind::Flare { self.cm.flare } else { self.cm.chaff }) <= 0.0;
        self.cm.press(k, &mut |t, s| w.say(t, s));
        if empty {
            w.sfx(Sfx::Blip(300.0, 200.0, 0.12, "square", 0.04));
        }
    }

    // -------------------------------------------------------------------------------------------- the craft entry
    /// `heliC.frame(out)`'s yaw: main.js `yawOfQ(H.q)`.
    pub fn yaw(&self) -> f64 {
        let f = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(self.h.q);
        m::atan2(-f.x, -f.z)
    }
    fn frame_of(&self) -> Frame {
        Frame { x: self.h.pos.x, y: self.h.pos.y, z: self.h.pos.z, yaw: self.yaw() }
    }
    /// `heliC.exitSpots()`: both cockpit doors and both cabin doors, facing out.
    pub fn exit_spots(&self) -> Vec<Frame> {
        let f = self.frame_of();
        let y = heli_k::SKID_Y;
        [[2.4, y, -1.9], [-2.4, y, -1.9], [2.4, y, 1.5], [-2.4, y, 1.5]]
            .iter()
            .map(|p| {
                let q = to_world(f, *p);
                Frame { x: q.x, y: q.y, z: q.z, yaw: q.yaw - PI / 2.0 }
            })
            .collect()
    }
}

/// main.js `rnd(a, b)`: `a + Math.random() * (b - a)`.
fn rnd2<W: HueyWorld + ?Sized>(w: &mut W, a: f64, b: f64) -> f64 {
    a + w.random() * (b - a)
}

/// `pickSwitch`'s choice of cockpit: the dropship's deck when its cockpit is the view, else the jet's, the
/// TOMCAT's, the Huey's (by `G.craft`), else the armour's crew stations, else the active craft's own switches.
pub fn switch_cockpit(drop_cockpit_view: bool, craft: &str, armour: bool, craft_switches: bool) -> SwitchCockpit {
    if drop_cockpit_view {
        SwitchCockpit::DropDeck
    } else if craft == "jet" {
        SwitchCockpit::Jet
    } else if craft == "tomcat" {
        SwitchCockpit::Tomcat
    } else if craft == "heli" {
        SwitchCockpit::Heli
    } else if armour {
        SwitchCockpit::Armour
    } else if craft_switches {
        SwitchCockpit::Craft
    } else {
        SwitchCockpit::None
    }
}
/// `pickSwitch`'s rule: nothing unless the chosen cockpit is shown; the nearest hit box under the ray (the program's
/// raycast: `(distance, switch id)`) counts within 2.5 m.
pub fn pick_switch(ck: SwitchCockpit, visible: bool, nearest: Option<(f64, &str)>) -> Option<String> {
    if ck == SwitchCockpit::None || !visible {
        return None;
    }
    match nearest {
        Some((d, id)) if d < 2.5 => Some(id.to_string()),
        _ => None,
    }
}
/// `operateSwitch`'s routing.
pub fn operate_switch_route(drop_cockpit_view: bool, craft: &str, armour: bool, active_click: bool) -> SwitchRoute {
    if drop_cockpit_view {
        SwitchRoute::Drop
    } else if craft == "jet" {
        SwitchRoute::Jet
    } else if craft == "tomcat" {
        SwitchRoute::Tomcat
    } else if armour {
        SwitchRoute::Armour
    } else if craft != "heli" && active_click {
        SwitchRoute::Craft
    } else {
        SwitchRoute::Heli
    }
}

/// The UH-1H's craft entry (main.js `heliC`): enterable, parkable, routable. Its flying stays in [`HueyGame`].
impl<W: HueyWorld> Craft<W> for HueyGame {
    fn id(&self) -> &str {
        "heli"
    }
    fn label(&self) -> &str {
        "UH-1H HUEY"
    }
    fn kind(&self) -> Kind {
        "air"
    }
    /// the pilot sits on the right; either cockpit door works
    fn seats(&self) -> Vec<Seat> {
        vec![Seat {
            id: "pilot",
            label: "PILOT",
            role: "driver",
            doors: Some(vec![[1.45, -0.8, -1.9], [-1.45, -0.8, -1.9]]),
            exit: Some([2.4, heli_k::SKID_Y, -1.9]),
            reach: Some(2.4),
            ..Seat::default()
        }]
    }
    fn present(&self, w: &W) -> bool {
        self.z.alive && !self.g.heli_stowed && w.zarch()
    }
    fn frame(&self, _w: &W) -> Option<Frame> {
        Some(self.frame_of())
    }
    fn enter(&mut self, w: &mut W, _h: HostInfo, _seat: usize, from: From) -> Js<bool> {
        if !self.z.alive || self.g.heli_stowed {
            return Ok(false);
        }
        if from == From::Foot {
            self.hi.set_collective(0.0);
            self.g.heli_coll = Some(0.0);
            w.head_reset();
            w.say(
                if self.h.run {
                    "IN THE HUEY  -  COLLECTIVE UP TO LIFT  ·  Y GET OUT"
                } else {
                    "IN THE HUEY  -  I TO START THE ENGINE"
                },
                2.2,
            );
        }
        if from == From::Command {
            // COMMANDER: you take her from the crew where she is (the collective where they had it)
            let air = !self.h.landed;
            w.heli_ai_off();
            self.hi.set_collective(if air { self.h.c.coll } else { 0.0 });
            self.g.heli_coll = Some(if air { self.h.c.coll } else { 0.0 });
            w.head_reset();
            self.z.pending_avatar = Some((self.h.pos, self.h.vel));
            let t = if air {
                format!("YOU HAVE THE HUEY  -  {} FT", js_num_str(m::round(self.h.agl * 3.28)))
            } else if self.h.run {
                "IN THE HUEY  -  COLLECTIVE UP TO LIFT".to_string()
            } else {
                "IN THE HUEY  -  I TO START THE ENGINE".to_string()
            };
            w.say(&t, 2.0);
        }
        Ok(true)
    }
    fn can_exit(&self, w: &W) -> String {
        if !w.zarch() {
            return "NOT IN A CAVE".into();
        }
        if w.drop_controlling() || w.helm_active() {
            return "NOT WHILE YOU ARE FLYING THE DROPSHIP OR AT THE HELM".into();
        }
        if !self.h.landed {
            return "LAND FIRST".into();
        }
        let sv = w.surf_vel(self.h.pos.x, self.h.pos.z);
        let rel =
            m::hypot2(self.h.vel.x - sv.map(|s| s.vx).unwrap_or(0.0), self.h.vel.z - sv.map(|s| s.vz).unwrap_or(0.0));
        if rel > 1.0 {
            return "SETTLE ON THE SKIDS FIRST".into();
        }
        if self.h.coll > 0.15 {
            return "COLLECTIVE DOWN FIRST (CTRL / Z)".into();
        }
        String::new()
    }
    fn exit(&mut self, w: &mut W, _h: HostInfo, _next: Option<&str>) -> Js<()> {
        self.hi.set_collective(0.0);
        self.g.heli_coll = Some(0.0);
        w.cancel_rescue();
        if w.big_map() {
            w.close_big_map();
        }
        // COMMANDER: left in the air - the crew takes her home
        if self.z.alive && !self.g.heli_stowed && !self.h.landed && w.zarch() {
            w.heli_home();
        }
        Ok(())
    }
    fn update(&mut self, w: &mut W, _h: HostInfo, dt: f64, z: &mut Avatar) {
        self.update_heli(w, dt, true, z);
    }
    fn idle(&mut self, w: &mut W, _h: HostInfo, dt: f64) {
        let mut none = Avatar::default();
        self.update_heli(w, dt, false, &mut none);
    }
    /// The heli has no `avatar` in main.js (it writes `Z` in `updateHeli`); here it hands over the write
    /// `enter(seat, 'command')` makes, which the JS makes at once.
    fn avatar(&self, _w: &W, z: &mut Avatar) {
        if let Some((p, v)) = self.z.pending_avatar {
            z.pos = p;
            z.vel = v;
        }
    }
    fn hurt(&mut self, w: &mut W, _h: HostInfo, amount: f64, why: &str, _at: Option<Vector3>) {
        self.hurt_heli(w, amount, why, None);
    }
    /// cabin and tail boom, for walkers and vehicles bumping into a parked Huey
    fn bounds(&self, _w: &W) -> Option<Vec<Bounds>> {
        if !self.z.alive || self.g.heli_stowed {
            return None;
        }
        let y = self.yaw();
        let c = m::cos(y);
        let s = m::sin(y);
        let y0 = self.h.pos.y + heli_k::SKID_Y;
        let p = self.h.pos;
        Some(vec![
            Bounds { x: p.x + 0.3 * s, z: p.z + 0.3 * c, yaw: y, hl: 2.7, hw: 1.35, y0, y1: y0 + 3.2 },
            Bounds { x: p.x + 6.2 * s, z: p.z + 6.2 * c, yaw: y, hl: 3.4, hw: 0.45, y0: y0 + 1.1, y1: y0 + 4.0 },
        ])
    }
    fn pl(&self, w: &W) -> Pl {
        Pl {
            alive: Some(if w.zarch() { self.z.alive } else { w.cave_alive() }),
            landed: Some(w.zarch() && self.z.alive && self.h.landed),
            in_cave: Some(!w.zarch()),
            hit_r: Some(heli_k::HIT_R),
            sight: Some(0.0),
            ..Pl::default()
        }
    }
}

/// `heliC.silence()`: with another craft active the Huey's sound is switched off (`sfx.huey?.({ ... on: 0 })`).
pub fn silence<W: HueyWorld + ?Sized>(w: &mut W) {
    if w.craft() != "heli" && w.has_huey_sound() {
        w.sfx(Sfx::Huey(HueySound::default()));
    }
}
