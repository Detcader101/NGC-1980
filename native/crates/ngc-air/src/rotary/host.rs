//! The war's AI rotorcraft and the troops they carry: port of `game/js/units/air/rotary/rotary.js`
//! (`createRotary`: `R.make`, `R.update`, `R.tick`, `R.reset`, `R.chooseLZ`).
//!
//! 'drone' is a CH-46E Sea Knight with 13 Marines (ours), 'transport' an MV-22B with the RUNAWAY's machine troopers,
//! 'gunship' an RW-3 WASP; 'squad' the troops on the ground when the ground war is not there to take them. The war
//! keeps its own record of each unit ([`UnitRec`]: what ngc-war's `Unit` holds); this module keeps the rest
//! ([`RotUnit`]: the flight model, the pilot, the mission AI, the loading, the damage model, the door guns) under the
//! unit's id, and asks the war and the other domains everything else through [`RotWorld`] (the ground under the
//! aircraft, the units, the islands, the carriers, the rounds, the blasts, the feed, the ground war's hooks, the
//! people's squads, the naval deck crew, the models' builds and the effects).
//!
//! Every die is drawn from the `d` each call is given, in the JS order; a [`RotWorld`] call that draws dice in the JS
//! (a squad's figures, a model's build, a blast reaching the ground war) is given `d` too.

use super::ch46damage::{CH46_DMG_PARTS, Ch46Damage, Ch46Hp, Ch46Sys, part};
use super::pilot::{Cmd, state_of};
use super::rb::attitude;
use super::tiltpilot::TiltCmd;
use super::transportai::{Phase, Target, TransportWorld};
use super::unit::{Airframe, TransportUnit};
use super::waspai::{Me, WaspCtx, WaspWorld};
use super::waspunit::{WaspTgt, WaspUnit};
use crate::SurfVel;
use crate::{max, min};
use ngc_core::dice::{Dice, rnd};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::f64::consts::PI;

pub type Id = u64;
/// A squad of figures (squad.js: the people's), by the handle the world gave it.
pub type SquadId = u64;
/// A deck crew (naval/deckcrew.js), by the handle the world gave it.
pub type CrewId = u64;

/// What a unit is to this module (`u.kind`; 'squad' for the troops on the ground).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ch46,
    Mv22,
    Wasp,
    Squad,
}
impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Ch46 => "ch46",
            Kind::Mv22 => "mv22",
            Kind::Wasp => "wasp",
            Kind::Squad => "squad",
        }
    }
}

/// A unit's target (`u.target`, `u.raid`): ngc-war's `Target`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum RotTarget {
    #[default]
    None,
    Player,
    Island(usize),
    Struct(usize, usize),
    Unit(Id),
}

/// The war's record of a rotary unit (the fields of ngc-war's `Unit` this module reads and writes). The program copies
/// it in before a call and back after.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitRec {
    pub id: Id,
    /// `u.type`: 'drone', 'transport', 'gunship', 'squad'.
    pub ty: String,
    pub kind: Option<String>,
    pub side: u8,
    pub p: Vector3,
    pub v: Vector3,
    pub yaw: f64,
    pub hp: f64,
    pub hp_max: f64,
    pub r: f64,
    pub cd: f64,
    pub ph: f64,
    pub state: Option<String>,
    pub landed: bool,
    pub dead: bool,
    pub dying: bool,
    pub gone: bool,
    pub stowed: bool,
    pub target: RotTarget,
    pub raid: RotTarget,
    /// A WASP's guard point (`u.home`, set by war.js's spawnGunship).
    pub home: Option<[f64; 2]>,
    pub reinforce: bool,
    /// A WASP's `u.id` (war.js: `rnd(6.28)`; ngc-war's `phase`).
    pub phase: Option<f64>,
    pub retarget: Option<f64>,
    pub cap_time: Option<f64>,
}

/// A unit of `W.units` as this module reads it (the unit being updated is read from its [`UnitRec`] instead).
#[derive(Clone, Debug, PartialEq)]
pub struct UnitView {
    pub id: Id,
    pub ty: String,
    pub kind: Option<String>,
    pub side: u8,
    pub p: Option<Vector3>,
    pub v: Option<Vector3>,
    pub dead: bool,
    pub dying: bool,
    pub gone: bool,
    /// `o.dims`: a ship.
    pub dims: bool,
    /// `o.rot`: a rotary unit (or squad); `o.rot.S`: one with a flight model.
    pub rot: bool,
    pub rot_s: bool,
    pub target: RotTarget,
}
impl UnitView {
    fn kind_is(&self, k: &str) -> bool {
        self.kind.as_deref() == Some(k)
    }
}

/// An island as this module reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct IslandView {
    pub owner: u8,
    pub owner0: u8,
    /// `I.kind === 'hq'`.
    pub hq: bool,
    pub cave: bool,
    pub name: String,
    /// `I.pad`: x, z, h.
    pub pad: [f64; 3],
}

/// A structure a WASP may raid (`u.raid` / `u.target`): where it is and whether it still stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StructView {
    pub x: f64,
    /// NaN when the JS leaves it undefined.
    pub y: f64,
    pub z: f64,
    pub h: Option<f64>,
    pub dead: bool,
    pub gone: bool,
    pub side: Option<u8>,
}

/// A ship's attitude (`u.att`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShipAtt {
    pub heave: f64,
    pub pitch: f64,
    pub roll: f64,
    pub v_heave: f64,
    pub v_pitch: f64,
    pub v_roll: f64,
}
/// A carrier (`W.carrier` for side 1, `W.enemyCarrier` for side 2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarrierView {
    pub p: Vector3,
    pub v: Vector3,
    pub yaw: f64,
    /// Its yaw rate (`c.w`).
    pub w: f64,
    pub att: Option<ShipAtt>,
    /// `c.sinking` (undefined: `None`).
    pub sinking: Option<f64>,
    /// `c.sky && c.sky.up`.
    pub sky_up: bool,
}
/// A deck spot (`deckSpot(c, lx, lz)`): where, the deck's height and motion there, the ship's attitude (`...c.att`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeckSpot {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub hdg: f64,
    pub vx: f64,
    pub vz: f64,
    pub vy: f64,
    pub w: f64,
    pub att: Option<ShipAtt>,
}
impl DeckSpot {
    /// As the mission AI reads it (`home()`).
    pub fn target(&self) -> Target {
        Target {
            x: self.x,
            y: self.y,
            z: self.z,
            hdg: Some(self.hdg),
            vx: Some(self.vx),
            vz: Some(self.vz),
            vy: Some(self.vy),
            ..Target::default()
        }
    }
}

/// The player as the WASPs and the squads read him (`pl`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerView {
    pub alive: bool,
    pub in_cave: bool,
    pub pos: Vector3,
    pub vel: Vector3,
}

/// An effect (the renderer's; the arguments as the JS passes them, dice already drawn).
#[derive(Clone, Debug, PartialEq)]
pub enum Fx {
    /// `fx.trail(x, y, z, size)`
    Trail([f64; 4]),
    /// `fx.add.spawn(...)`: x, y, z, vx, vy, vz, size, life, ... as the JS's literal list.
    Spawn(Vec<f64>),
    /// `fx.mix.spawn(...)`
    Mix(Vec<f64>),
    /// `fx.explode(x, y, z, r, { fire, oil, debris, color })`
    Explode { p: [f64; 3], r: f64, fire: f64, oil: bool, debris: f64, color: u32 },
    /// `ctx.sfx.blip(f0, f1, dur, wave, gain)`
    Blip { f0: f64, f1: f64, dur: f64, wave: &'static str, gain: f64 },
}

/// A rotor voice (`sound(dt)`'s list for rotorsound.js).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    pub kind: Kind,
    pub p: Vector3,
    pub v: Vector3,
    pub nr: f64,
    pub load: Option<f64>,
    pub nac: Option<f64>,
    pub chirp: bool,
}

/// The landing hand-over (`R.ground.landing(u, U, side, I)`): the squad proxy's id, and whether the casevac took the
/// unload hook (casevac.js `CV.landing`: our Sea Knights take the island's wounded home).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landed {
    pub id: Id,
    pub casevac: bool,
}

/// The troops a transport carries (squad.js: the people agent's), by handle: every call the rotary modules make on a
/// squad, in the JS's order. `d`: the squad draws dice (its figures' builds and gait phases, the stick's waits, the
/// guards' looks round).
pub trait Squads {
    /// `createSquad({ side, n, kind: 'marine' | 'machine' })` (squad.js).
    fn squad_new(&self, side: u8, n: f64, kind: &str, d: &mut dyn Dice) -> SquadId;
    fn squad_len(&self, q: SquadId) -> f64;
    fn squad_stick(
        &self,
        q: SquadId,
        stick: &[super::embark::StickPt],
        path: &[super::embark::StickPt],
        d: &mut dyn Dice,
    );
    fn squad_embark(&self, q: SquadId, gap: f64, d: &mut dyn Dice);
    fn squad_boarded(&self, q: SquadId) -> bool;
    fn squad_board_now(&self, q: SquadId, d: &mut dyn Dice);
    /// `Q.deploy(path, slots)`: path `[x, y, z]`, slots `[x, z, yaw]`.
    fn squad_deploy(&self, q: SquadId, path: &[[f64; 3]], slots: &[[f64; 3]], d: &mut dyn Dice);
    fn squad_clear(&self, q: SquadId, x: f64, z: f64, r: f64) -> bool;
    fn squad_kill_all(&self, q: SquadId, d: &mut dyn Dice);
    fn squad_dispose(&self, q: SquadId, d: &mut dyn Dice);
    /// `Q.update(dt, time)`; `pose`: the aircraft's model (position, quaternion) for figures in its frame.
    fn squad_update(&self, q: SquadId, dt: f64, time: f64, pose: Option<&Pose>, d: &mut dyn Dice);
    fn squad_state(&self, q: SquadId) -> String;
    fn squad_set_state(&self, q: SquadId, s: &str, d: &mut dyn Dice);
    fn squad_alive(&self, q: SquadId) -> f64;
    fn squad_holding(&self, q: SquadId) -> f64;
    /// `Q.center(out)`: how many, and where.
    fn squad_center(&self, q: SquadId) -> (f64, Vector3);
    fn squad_hit(&self, q: SquadId, n: f64, d: &mut dyn Dice);
    fn squad_garrison(&self, q: SquadId, d: &mut dyn Dice);
    /// `Q.figs.find(F => F.st === 'hold' && Math.random() < 0.5) || Q.figs.find(F => F.st === 'hold')`: where it is.
    fn squad_shooter(&self, q: SquadId, d: &mut dyn Dice) -> [f64; 3];
    /// `Q.figs.filter(F => states.includes(F.st)).length`
    fn squad_count(&self, q: SquadId, states: &[&str]) -> f64;
    /// ch46troops.js's seats: the living aboard placed in the troop seats of the aircraft at `pose` (figures.js may
    /// build a full figure on first use: dice).
    fn squad_seat(&self, q: SquadId, pose: &Pose, d: &mut dyn Dice);
    /// ch46troops.js's dismount: the first `alive` figures aboard file out, the rest (the dead of cabin hits) stay
    /// (`F.st = 'gone'`).
    fn squad_keep_aboard(&self, q: SquadId, alive: f64);
}

/// Everything the rotary module asks of the war and the other domains. All `&self`: an implementation keeps its state
/// in cells (the flight model's ground callbacks read it while the mission AI's hooks call into it).
pub trait RotWorld: Squads {
    // ---- the ground the flight models fly over (rotary.js `groundY`, `env`, `world`)
    /// `Math.max(terrainH(x, z), 0, W.deckY(x, z))`
    fn ground_y(&self, x: f64, z: f64) -> f64;
    /// `isWater(x, z) && W.deckY(x, z) < -1e8`
    fn water(&self, x: f64, z: f64) -> bool;
    /// `W.surfVel(x, z)`
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel>;
    /// `isWater(x, z)` (the landing zone's choice)
    fn is_water(&self, x: f64, z: f64) -> bool;
    /// `W.deckAt(c, x, z)` on the carrier of `side`
    fn deck_at(&self, side: u8, x: f64, z: f64) -> f64;
    /// `smokeBlocks(ax, ay, az, bx, by, bz)` (defence/cm.js)
    fn smoke_blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool;
    // ---- the war, read
    fn time(&self) -> f64;
    /// `W.units` in order.
    fn units(&self) -> Vec<UnitView>;
    /// A unit by id, in `W.units` or taken out of it since (a target the JS still holds: ngc-war's ghosts).
    fn unit_view(&self, id: Id) -> Option<UnitView> {
        self.units().into_iter().find(|o| o.id == id)
    }
    /// The carrier of a side, as it is (`carrierOf` filters it).
    fn carrier(&self, side: u8) -> Option<CarrierView>;
    fn island(&self, i: usize) -> IslandView;
    /// The HQ island a side started on (`I.kind === 'hq' && I.owner0 === side`).
    fn hq(&self, side: u8) -> usize;
    /// `I.structs` as `[x, z, r]` (the landing zone's choice).
    fn structs(&self, isl: usize) -> Vec<[f64; 3]>;
    /// A structure (a WASP's raid).
    fn struct_view(&self, isl: usize, k: usize) -> StructView;
    /// `R.blocked(x, z)` (the player's Sea Knight on a deck spot; absent in a headless war).
    fn blocked(&self, _x: f64, _z: f64) -> bool {
        false
    }
    /// `R.ground`: the ground war takes the landed troops.
    fn ground_war(&self) -> bool;
    /// `!!W.pickExpansion`.
    fn has_pick_expansion(&self) -> bool {
        true
    }
    // ---- the war, called
    /// `W.pickExpansion()`: the RUNAWAY's next island.
    fn pick_expansion(&self, d: &mut dyn Dice) -> Option<usize>;
    /// `ctx.shoot('b', side, x, y, z, vx, vy, vz, life)` (+ `b.col`).
    fn shoot(&self, side: u8, p: [f64; 3], v: [f64; 3], life: f64, col: Option<[f64; 3]>, d: &mut dyn Dice);
    /// (scale1, `Scale::Real`) A round on real ballistics: the war tags it with its ball (`War::shoot_ball`). The
    /// default is [`RotWorld::shoot`] with the lifetime that gives the ball its maximum range.
    fn shoot_ball(&self, side: u8, p: [f64; 3], v: [f64; 3], ball: crate::rounds::Ball, d: &mut dyn Dice) {
        self.shoot(side, p, v, crate::rounds::life(ball), None, d);
    }
    fn feed(&self, msg: &str, kind: &str, d: &mut dyn Dice);
    fn boom_at(&self, x: f64, y: f64, z: f64, big: f64, d: &mut dyn Dice);
    /// `ctx.blast(x, y, z, r, dmg, side)`: the war's damage (and the ground war's).
    #[allow(clippy::too_many_arguments)]
    fn blast(&self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, d: &mut dyn Dice);
    fn add_score(&self, n: f64, d: &mut dyn Dice);
    /// `ctx.hear(x, y, z, range)`: the sound level at the camera.
    fn hear(&self, x: f64, y: f64, z: f64, range: f64) -> f64;
    /// `rwrAdd('W', bearing, dist, strength, close, firing)` (defence/cm.js: the radar warning picture).
    fn rwr_add(&self, _brg: f64, _dist: f64, _k: f64, _close: bool, _firing: bool) {}
    // ---- the ground war
    /// `R.ground.hotLZ(I, side, FOOT[kind], chooseLZ)`: a landing zone away from the fighting, or none.
    fn hot_lz(&self, isl: usize, side: u8, kind: Kind, d: &mut dyn Dice) -> Option<Target>;
    /// `R.ground.landing(u, U, side, I)`.
    fn landing(&self, unit: Id, squad: SquadId, side: u8, isl: Option<usize>, d: &mut dyn Dice) -> Landed;
    /// The casevac's unload hook (after `landing` answered `casevac`): `(done, the ramp held down)`.
    #[allow(clippy::too_many_arguments)]
    fn casevac_unload(&self, unit: Id, x: f64, z: f64, done: bool, dt: f64, d: &mut dyn Dice) -> (bool, bool);
    /// `W.units.push(s)` of a squad made here (`addSquad`): the war gives it an id.
    fn add_squad_unit(&self, rec: &UnitRec, isl: usize, d: &mut dyn Dice) -> Id;
    // ---- models, the deck crew (the people: [`Squads`])
    /// A model's build (`buildCH46Mesh` / `buildMV22Mesh` / `buildWaspMesh` + merge): draws dice (blade phases).
    fn model(&self, kind: Kind, d: &mut dyn Dice);
    /// `createCrew(members, { seed })` (naval/deckcrew.js): it sets the members' walking state.
    fn crew_new(&self, members: &mut [super::embark::CrewMember], seed: f64, d: &mut dyn Dice) -> CrewId;
    fn crew_update(
        &self,
        crew: CrewId,
        members: &mut [super::embark::CrewMember],
        dt: f64,
        time: f64,
        d: &mut dyn Dice,
    );
    fn crew_dispose(&self, _crew: CrewId) {}
    // ---- effects and sound (the renderer's)
    fn fx(&self, _e: Fx) {}
    /// rotary.js's `sound()` runs (`ctx.sfx` and `ctx.ear` given).
    fn sound_on(&self) -> bool {
        true
    }
    fn rotor_sound(&self, _list: &[Voice], _dt: f64) {}
}

/// A model's place (`model.group.position` / `.quaternion` as last synced).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub p: Vector3,
    pub q: ngc_core::three::Quaternion,
}
impl Pose {
    /// `g.localToWorld(v)` (the group's world matrix: the scene's is the identity).
    pub fn to_world(&self, v: Vector3) -> Vector3 {
        let mw = ngc_core::three::Matrix4::compose(self.p, self.q, Vector3::new(1.0, 1.0, 1.0));
        v.apply_matrix4(&mw)
    }
}

/// `WASP_TUNE`: the WASP's game balance (hit points, hit sphere, aim error, the ambushers' share).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaspTune {
    pub hp: f64,
    pub r: f64,
    pub aim: f64,
    pub aim_per_m: f64,
    pub ambush: f64,
}
pub const WASP_TUNE: WaspTune = WaspTune { hp: 6.0, r: 2.2, aim: 0.03, aim_per_m: 0.0006, ambush: 0.35 };

/// Deck spots on a carrier (local x, z): the CH-46s take the middle and bow spots (the Huey lives on the aft one).
pub const SPOTS_CH46: [[f64; 2]; 2] = [[-2.0, -2.0], [-2.0, -35.0]];
pub const SPOTS_MV22: [[f64; 2]; 2] = [[-1.0, -36.0], [-1.0, 34.0]];
/// The footprints the landing zone must keep clear (local circles `[x, z, r]`, nose -z).
pub const CH46_FOOT: [[f64; 3]; 5] =
    [[0.0, 0.0, 1.8], [0.0, -4.5, 1.6], [0.0, 4.5, 1.6], [0.0, -5.08, 7.62], [0.0, 5.08, 7.62]];
pub const MV22_FOOT: [[f64; 3]; 5] =
    [[0.0, 0.0, 1.8], [0.0, -5.5, 1.6], [0.0, 5.5, 1.6], [-7.0, 0.0, 5.9], [7.0, 0.0, 5.9]];
/// The door gunners engage in these phases.
const GUN_PHASES: [Phase; 7] =
    [Phase::Transit, Phase::Waveoff, Phase::Hoverchk, Phase::Descend, Phase::Ground, Phase::Lift2, Phase::Lift];

/// The AI CH-46's component damage (`u.cdm`: ch46damage.js on the player's parts; war.js deals hit points only).
#[derive(Clone, Debug, PartialEq)]
pub struct Cdm {
    pub hp: Ch46Hp,
    pub sys: Ch46Sys,
    pub last_hp: f64,
    pub fire_t: f64,
    pub d: Ch46Damage,
}

/// This module's own state of a unit (rotary.js's fields on `u`, and `u.rot`).
#[derive(Clone, Debug, PartialEq)]
pub struct RotUnit {
    pub id: Id,
    pub kind: Kind,
    pub side: u8,
    /// `u.lz`
    pub lz: Option<Target>,
    /// `u._lp`: where the unit was after the last update (placed from outside since: the flight model follows).
    pub lp: Option<Vector3>,
    pub eng_hit: bool,
    pub crashing: bool,
    pub crash_t: Option<f64>,
    pub catastrophic: bool,
    pub crashed: bool,
    pub cdm: Option<Cdm>,
    /// The door gunners' clocks and target (`u.gT`, `u.gB`, `u.gC`, `u.gTgt`).
    pub g_t: Option<f64>,
    pub g_b: Option<f64>,
    pub g_c: Option<f64>,
    pub g_tgt: Option<Id>,
    /// `u.squadUnit`: the troops on the ground (the ground war's proxy, or a squad made here).
    pub squad_unit: Option<Id>,
    /// The deck spot it took (`[lx, lz]`), or none (the home pad).
    pub spot: Option<[f64; 2]>,
    /// A WASP: lying in wait, the fall's clock, why it fell, a target last frame (the sound's chirp).
    pub ambush: bool,
    pub die_t: Option<f64>,
    pub crash_why: Option<&'static str>,
    pub had_tgt: bool,
    pub craft: Craft,
}
/// `u.rot`.
#[derive(Clone, Debug, PartialEq)]
pub enum Craft {
    Transport(Box<TransportUnit>),
    Wasp(Box<WaspUnit>),
    /// A squad on the ground (`u.squad`).
    Squad(SquadId),
}

/// `crews` entries: a transport with a deck crew / stick out (its squad, its deck crew).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrewRec {
    pub u: Id,
    pub q: SquadId,
    pub crew: Option<CrewId>,
}

/// `R.squads` entries: a squad made here and the island it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadRec {
    pub q: SquadId,
    pub u: Id,
    pub isl: usize,
    pub side: u8,
    pub t: f64,
    pub gone: bool,
}

/// `createRotary(ctx)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Rotary {
    pub units: Vec<RotUnit>,
    /// `crews`: transports with a deck crew / stick out, cleared when they go.
    pub crews: Vec<CrewRec>,
    pub squads: Vec<SquadRec>,
    pub time: f64,
    pub tune: WaspTune,
    /// (scale1, a native option) The rounds' profile: on `Scale::Real` the CH-46's door guns fire the M2's M33 and
    /// the squads their rifles on real ballistics, lead for the round as it flies and open fire at half the weapon's
    /// maximum effective range (findings/native-scale.md, 2.). The WASP's pulses stay (fictional).
    pub scale: crate::rounds::Scale,
}
impl Default for Rotary {
    fn default() -> Self {
        Self::new()
    }
}

// ------------------------------------------------------------------------------------------------ the world, adapted
/// `world` / `world2` (the AIs' view of the ground): `groundY`, `floorAlong`, `los`.
pub struct AiWorld<'a>(pub &'a dyn RotWorld);
impl AiWorld<'_> {
    pub fn floor_along(&self, x: f64, z: f64, ux: f64, uz: f64, l: f64) -> f64 {
        let w = self.0;
        let mut mm = w.ground_y(x, z);
        let mut s = 12.0;
        while s <= l {
            mm = max(mm, w.ground_y(x + ux * s, z + uz * s));
            s += 12.0;
        }
        mm
    }
    /// `world2.los`: the ground between, then the smoke.
    pub fn los(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> bool {
        let d = m::hypot2(bx - ax, bz - az);
        let n = (d / 8.0).ceil();
        let mut i = 1.0;
        while i < n {
            let k = i / n;
            if self.0.ground_y(ax + (bx - ax) * k, az + (bz - az) * k) > ay + (by - ay) * k {
                return false;
            }
            i += 1.0;
        }
        !self.0.smoke_blocks([ax, ay, az], [bx, by, bz])
    }
}
impl TransportWorld for AiWorld<'_> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        self.0.ground_y(x, z)
    }
    fn floor_along(&self, x: f64, z: f64, ux: f64, uz: f64, l: f64) -> f64 {
        AiWorld::floor_along(self, x, z, ux, uz, l)
    }
}
impl WaspWorld for AiWorld<'_> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        self.0.ground_y(x, z)
    }
    fn los(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> bool {
        AiWorld::los(self, ax, ay, az, bx, by, bz)
    }
    fn floor_along(&self, x: f64, z: f64, ux: f64, uz: f64, l: f64) -> f64 {
        AiWorld::floor_along(self, x, z, ux, uz, l)
    }
}

/// `carrierOf(side)`: our carrier if it is afloat and not airborne.
pub fn carrier_of(w: &dyn RotWorld, side: u8) -> Option<CarrierView> {
    let c = w.carrier(side)?;
    if c.sinking.is_none() && !c.sky_up { Some(c) } else { None }
}
/// `deckSpot(c, lx, lz)`.
pub fn deck_spot(w: &dyn RotWorld, side: u8, c: &CarrierView, lx: f64, lz: f64) -> DeckSpot {
    let cs = m::cos(c.yaw);
    let sn = m::sin(c.yaw);
    let x = c.p.x + lx * cs + lz * sn;
    let z = c.p.z - lx * sn + lz * cs;
    let y = w.deck_at(side, x, z);
    let vx = c.v.x + c.w * (z - c.p.z);
    let vz = c.v.z - c.w * (x - c.p.x);
    let vy = match w.surf_vel(x, z) {
        Some(s) if s.vy != 0.0 && !s.vy.is_nan() => s.vy,
        _ => 0.0,
    };
    DeckSpot { x, y, z, hdg: c.yaw, vx, vz, vy, w: c.w, att: c.att }
}
/// `deck()` of a unit on a spot: the spot on our carrier, if both are there.
pub fn spot_deck(w: &dyn RotWorld, side: u8, spot: Option<[f64; 2]>) -> Option<DeckSpot> {
    let c = carrier_of(w, side)?;
    let sp = spot?;
    Some(deck_spot(w, side, &c, sp[0], sp[1]))
}
/// `homePad(side)`.
pub fn home_pad(w: &dyn RotWorld, side: u8) -> Target {
    let i = w.island(w.hq(side));
    Target {
        x: i.pad[0] + 14.0,
        y: i.pad[2],
        z: i.pad[1],
        hdg: Some(0.0),
        vx: Some(0.0),
        vz: Some(0.0),
        ..Target::default()
    }
}
/// `home()`: `deck() || homePad(side)`.
pub fn home_of(w: &dyn RotWorld, side: u8, spot: Option<[f64; 2]>) -> Target {
    match spot_deck(w, side, spot) {
        Some(d) => d.target(),
        None => home_pad(w, side),
    }
}

/// `chooseLZ(I, foot, offs)`: a landing zone beside the island's pad, clear of every building for the rotors and the
/// fuselage, on flat ground, the tail toward the pad (the ramp opens onto it).
pub fn choose_lz(w: &dyn RotWorld, isl: usize, foot: &[[f64; 3]], offs: &[f64]) -> Target {
    let p = w.island(isl).pad;
    let (px, pz, ph) = (p[0], p[1], p[2]);
    let structs = w.structs(isl);
    let mut best: Option<(Target, f64)> = None;
    for &off in offs {
        let mut k = 0.0;
        while k < 16.0 {
            let a = k / 16.0 * PI * 2.0;
            let x = px + m::cos(a) * off;
            let z = pz + m::sin(a) * off;
            let hdgs: Vec<f64> = if off != 0.0 {
                vec![m::atan2(-m::cos(a), -m::sin(a)) + PI]
            } else {
                vec![0.0, PI / 2.0, PI, -PI / 2.0]
            };
            for &hdg in &hdgs {
                let cs = m::cos(hdg);
                let sn = m::sin(hdg);
                let mut ok = true;
                let mut flat: f64 = 0.0;
                for &[lx, lz, r] in foot {
                    let wx = x + lx * cs + lz * sn;
                    let wz = z - lx * sn + lz * cs;
                    for s in &structs {
                        if m::hypot2(s[0] - wx, s[1] - wz) < s[2] * 0.9 + r + 1.0 {
                            ok = false;
                            break;
                        }
                    }
                    if !ok {
                        break;
                    }
                    let gy = w.ground_y(wx, wz);
                    if r < 3.0 {
                        flat = max(flat, (gy - ph).abs());
                        if w.is_water(wx, wz) {
                            ok = false;
                        }
                    }
                }
                if !ok || flat > 1.2 {
                    continue;
                }
                let score = (off - 18.0).abs() + flat * 4.0;
                if best.is_none_or(|b| score < b.1) {
                    let t = Target { x, y: ph, z, hdg: Some(hdg), vx: Some(0.0), vz: Some(0.0), ..Target::default() };
                    best = Some((t, score));
                }
            }
            if best.is_some() && off == offs[0] {
                break;
            }
            k += 1.0;
        }
    }
    match best {
        Some((t, _)) => t,
        None => Target { x: px, y: ph, z: pz, hdg: Some(0.0), vx: Some(0.0), vz: Some(0.0), ..Target::default() },
    }
}
/// chooseLZ's default offsets.
pub const LZ_OFFS: [f64; 5] = [18.0, 16.0, 21.0, 13.0, 0.0];

/// `padSlots(cx, cz, n, r0, r1, a0)` (squad.js's pure helper: the unit wrappers hand its slots to `squad.deploy`):
/// the leader in the middle, the rest on two rings facing out. Returns `[x, z, yaw]`.
pub fn pad_slots(cx: f64, cz: f64, n: f64, r0: f64, r1: f64, a0: f64) -> Vec<[f64; 3]> {
    let mut out = vec![[cx + m::cos(a0) * 1.2, cz + m::sin(a0) * 1.2, 0.0]];
    let k1 = min(n - 1.0, 6.0);
    let k2 = n - 1.0 - k1;
    let mut i = 0.0;
    while i < k1 {
        let a = a0 + (i + 0.5) / k1 * PI * 2.0;
        out.push([cx + m::cos(a) * r0, cz + m::sin(a) * r0, m::atan2(-m::cos(a), -m::sin(a)) + PI]);
        i += 1.0;
    }
    let mut i = 0.0;
    while i < k2 {
        let a = a0 + i / k2 * PI * 2.0;
        out.push([cx + m::cos(a) * r1, cz + m::sin(a) * r1, m::atan2(-m::cos(a), -m::sin(a)) + PI]);
        i += 1.0;
    }
    for s in out.iter_mut().skip(1) {
        s[2] = m::atan2(-(s[0] - cx), -(s[1] - cz)) + PI; // face away from the centre
    }
    out[0][2] = m::atan2(-(out[1][0] - cx), -(out[1][1] - cz));
    out
}

/// The unit being updated as the JS reads its live object.
fn live(o: &mut UnitView, u: &UnitRec) {
    if o.id == u.id {
        o.p = Some(u.p);
        o.v = Some(u.v);
        o.dead = u.dead;
        o.dying = u.dying;
        o.gone = u.gone;
        o.target = u.target;
    }
}
/// `W.units` with the unit being updated read from its record.
fn views(w: &dyn RotWorld, u: &UnitRec) -> Vec<UnitView> {
    let mut v = w.units();
    for o in &mut v {
        live(o, u);
    }
    v
}
/// A unit by id (live or a ghost), the one being updated read from its record.
fn view_of(w: &dyn RotWorld, u: &UnitRec, id: Id) -> Option<UnitView> {
    let mut o = w.unit_view(id)?;
    live(&mut o, u);
    Some(o)
}

/// The things a make call is given (`extra`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Extra {
    pub target: RotTarget,
    pub reinforce: bool,
}

impl Rotary {
    pub fn new() -> Rotary {
        Rotary {
            units: Vec::new(),
            crews: Vec::new(),
            squads: Vec::new(),
            time: 0.0,
            tune: WASP_TUNE,
            scale: crate::rounds::Scale::Source,
        }
    }
    pub fn unit(&self, id: Id) -> Option<&RotUnit> {
        self.units.iter().find(|u| u.id == id)
    }
    pub fn unit_mut(&mut self, id: Id) -> Option<&mut RotUnit> {
        self.units.iter_mut().find(|u| u.id == id)
    }

    // -------------------------------------------------------------------------------------------- make
    /// `R.make(type, side, x, y, z, extra)`: a unit (its war record) or none (not ours: the war builds it). `id`: the
    /// war's id for it.
    #[allow(clippy::too_many_arguments)]
    pub fn make(
        &mut self,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
        id: Id,
        ty: &str,
        side: u8,
        p: [f64; 3],
        extra: Extra,
    ) -> Option<UnitRec> {
        match ty {
            "drone" => Some(self.make_transport(w, d, id, Kind::Ch46, side, extra)),
            "transport" => Some(self.make_transport(w, d, id, Kind::Mv22, side, extra)),
            "gunship" => Some(self.make_wasp(w, d, id, side, p, extra)),
            _ => None,
        }
    }
    /// `freeSpot(kind, side)`: a deck spot nobody of ours is sitting on.
    fn free_spot(w: &dyn RotWorld, kind: Kind, side: u8) -> Option<([f64; 2], DeckSpot)> {
        let c = carrier_of(w, side)?;
        let spots = if kind == Kind::Mv22 { &SPOTS_MV22 } else { &SPOTS_CH46 };
        for &[lx, lz] in spots {
            let s = deck_spot(w, side, &c, lx, lz);
            let taken = w.units().iter().any(|u| {
                u.rot && {
                    let p = u.p.unwrap_or_default();
                    m::hypot2(p.x - s.x, p.z - s.z) < 14.0 && p.y < s.y + 6.0
                }
            });
            if !taken && !w.blocked(s.x, s.z) {
                return Some(([lx, lz], s));
            }
        }
        None
    }
    /// `makeCH46(side, extra)` / `makeMV22(side, extra)`.
    #[allow(clippy::too_many_arguments)]
    fn make_transport(
        &mut self,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
        id: Id,
        kind: Kind,
        side: u8,
        extra: Extra,
    ) -> UnitRec {
        let ch = kind == Kind::Ch46;
        let sp = Self::free_spot(w, kind, side);
        let start = match &sp {
            Some((_, s)) => (s.x, s.y, s.z, s.hdg),
            None => {
                let h = home_pad(w, side);
                (h.x, h.y, h.z, 0.0)
            }
        };
        let isl = match extra.target {
            RotTarget::Island(i) => i,
            t => panic!("a transport sent to {t:?}"),
        };
        let foot: &[[f64; 3]] = if ch { &CH46_FOOT } else { &MV22_FOOT };
        // GROUND WAR hook: a hot island: land away from the fighting
        let hot = if w.ground_war() { w.hot_lz(isl, side, kind, d) } else { None };
        let lz = match hot {
            Some(z) => z,
            None => choose_lz(w, isl, foot, &LZ_OFFS),
        };
        let u = UnitRec {
            id,
            ty: (if ch { "drone" } else { "transport" }).into(),
            kind: Some(kind.as_str().into()),
            side,
            p: Vector3::new(start.0, start.1 + 2.0, start.2),
            v: Vector3::default(),
            yaw: start.3,
            hp: if ch { 10.0 } else { 12.0 },
            hp_max: if ch { 10.0 } else { 12.0 },
            r: if ch { 7.0 } else { 7.5 },
            cd: 0.0,
            ph: 0.0,
            state: Some("go".into()),
            landed: false,
            dead: false,
            dying: false,
            gone: false,
            stowed: false,
            target: extra.target,
            raid: RotTarget::None,
            home: None,
            reinforce: extra.reinforce,
            phase: None,
            retarget: None,
            cap_time: None,
        };
        let spot = sp.map(|s| s.0);
        let pad = w.island(isl).pad;
        // the CH-46's modex is drawn as the options are built (before the unit is)
        let modex = if ch { Some(1.0 + rnd(d, 30.0, None).floor()) } else { None };
        let tu =
            TransportUnit::new(kind, side, [start.0, start.1, start.2], start.3, [pad[0], pad[1]], spot, modex, w, d);
        self.crews.push(CrewRec { u: id, q: tu.squad, crew: tu.embark.as_ref().and_then(|e| e.crew) });
        self.units.push(RotUnit {
            id,
            kind,
            side,
            lz: Some(lz),
            lp: None,
            eng_hit: false,
            crashing: false,
            crash_t: None,
            catastrophic: false,
            crashed: false,
            cdm: None,
            g_t: None,
            g_b: None,
            g_c: None,
            g_tgt: None,
            squad_unit: None,
            spot,
            ambush: false,
            die_t: None,
            crash_why: None,
            had_tgt: false,
            craft: Craft::Transport(Box::new(tu)),
        });
        u
    }
    /// `makeWasp(side, x, y, z, extra)` (war.js's spawnGunship sets id / home / raid / target after).
    fn make_wasp(
        &mut self,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
        id: Id,
        side: u8,
        p: [f64; 3],
        extra: Extra,
    ) -> UnitRec {
        let t = self.tune;
        let yaw = rnd(d, 6.283, None);
        let ph = rnd(d, 6.28, None);
        let u = UnitRec {
            id,
            ty: "gunship".into(),
            kind: Some("wasp".into()),
            side,
            p: Vector3::new(p[0], p[1], p[2]),
            v: Vector3::default(),
            yaw,
            hp: t.hp,
            hp_max: t.hp,
            r: t.r,
            cd: 0.0,
            ph,
            state: Some("go".into()),
            landed: false,
            dead: false,
            dying: false,
            gone: false,
            stowed: false,
            target: extra.target,
            raid: RotTarget::None,
            home: None,
            reinforce: extra.reinforce,
            phase: None,
            retarget: None,
            cap_time: None,
        };
        let wid = d.random();
        let wu = WaspUnit::new(p, yaw, [p[0], p[2]], wid, 90.0, w, d);
        self.units.push(RotUnit {
            id,
            kind: Kind::Wasp,
            side,
            lz: None,
            lp: None,
            eng_hit: false,
            crashing: false,
            crash_t: None,
            catastrophic: false,
            crashed: false,
            cdm: None,
            g_t: None,
            g_b: None,
            g_c: None,
            g_tgt: None,
            squad_unit: None,
            spot: None,
            ambush: false,
            die_t: None,
            crash_why: None,
            had_tgt: false,
            craft: Craft::Wasp(Box::new(wu)),
        });
        u
    }

    // -------------------------------------------------------------------------------------------- update
    /// `R.update(u, dt, pl, peace)`: one unit flies itself (dying too). Returns true (handled).
    pub fn update(
        &mut self,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
        u: &mut UnitRec,
        dt: f64,
        pl: &PlayerView,
        peace: bool,
    ) -> bool {
        if u.ty == "squad" {
            return self.update_squad(w, d, u, dt, pl, peace);
        }
        self.time = w.time();
        let ri = self.units.iter().position(|r| r.id == u.id).expect("a rotary unit this module did not make");
        let mut ru = std::mem::replace(&mut self.units[ri].craft, Craft::Squad(0));
        let r = &mut self.units[ri];
        // placed from outside (a script, a test) since our last write: the flight model follows
        if let Some(lp) = r.lp {
            let body = match &mut ru {
                Craft::Transport(t) => Some(t.craft.body_mut()),
                Craft::Wasp(x) => Some(&mut x.s.body),
                Craft::Squad(_) => None,
            };
            if let Some(b) = body
                && u.p.distance_to_squared(lp) > 0.25
            {
                b.pos = [u.p.x, u.p.y, u.p.z];
                b.vel = [u.v.x, u.v.y, u.v.z];
            }
        }
        match &mut ru {
            Craft::Transport(t) => {
                let mut squads = std::mem::take(&mut self.squads);
                let sc = self.scale;
                update_transport(w, d, u, &mut self.units[ri], t, dt, &mut squads, sc);
                self.squads.append(&mut squads);
            }
            Craft::Wasp(x) => update_wasp(w, d, u, &mut self.units[ri], x, dt, pl, peace, self.tune),
            Craft::Squad(_) => {}
        }
        let r = &mut self.units[ri];
        r.craft = ru;
        r.lp = Some(u.p);
        true
    }

    /// `updateSquad(u, dt, pl, peace)`: squads on the ground hold the pad, shoot at enemies near, lose figures to hits.
    fn update_squad(
        &mut self,
        w: &dyn RotWorld,
        d: &mut dyn Dice,
        u: &mut UnitRec,
        dt: f64,
        pl: &PlayerView,
        peace: bool,
    ) -> bool {
        let q = self.squads.iter().find(|s| s.u == u.id).expect("a squad this module did not make").q;
        let isl = match u.target {
            RotTarget::Island(i) => i,
            t => panic!("a squad holding {t:?}"),
        };
        if u.dying || u.hp <= 0.0 {
            w.squad_kill_all(q, d);
            u.dead = true;
            let name = w.island(isl).name;
            if u.side == 1 {
                w.feed(&format!("{name}: MARINE SQUAD WIPED OUT"), "bad", d);
            } else {
                w.feed(&format!("{name}: ENEMY LANDING PARTY DESTROYED"), "good", d);
            }
            if u.side == 2 {
                w.add_score(300.0, d);
            }
            return true;
        }
        let lost = w.squad_alive(q) - u.hp.ceil();
        if lost > 0.0 {
            w.squad_hit(q, lost, d);
        }
        let (n, c) = w.squad_center(q);
        if n != 0.0 {
            u.p = Vector3::new(c.x, c.y + 1.0, c.z);
        }
        let pad = w.island(isl).pad;
        u.landed = w.squad_holding(q) > 0.0 && m::hypot2(u.p.x - pad[0], u.p.z - pad[1]) < 14.0;
        // small arms: holding figures fire at the nearest enemy aircraft or troops in reach (game level)
        u.cd -= dt;
        if u.cd <= 0.0 && w.squad_holding(q) != 0.0 && !(peace && u.side == 2) {
            u.cd = rnd(d, 0.5, Some(1.4)) * 6.0 / max(1.0, w.squad_holding(q));
            let mut best: Option<(Vector3, Vector3)> = None;
            // (scale1) Real: blue the M16A1's M193, red the seized rifle; open fire at half the maximum effective range
            let ball = if u.side == 1 { crate::rounds::Ball::M193 } else { crate::rounds::Ball::Xm7 };
            let rs = crate::rounds::spec(ball);
            let real = self.scale.real();
            let mut bd = if real {
                0.5 * rs.effective
            } else if u.side == 1 {
                130.0
            } else {
                110.0
            };
            let pl_reach = if real { 0.5 * rs.effective } else { 110.0 };
            for o in views(w, u) {
                if o.side != u.side
                    && o.side != 0
                    && !o.dims
                    && !o.dead
                    && !o.dying
                    && let Some(op) = o.p
                {
                    let dd = op.distance_to(u.p);
                    if dd < bd {
                        bd = dd;
                        best = Some((op, o.v.unwrap_or(Vector3::new(f64::NAN, f64::NAN, f64::NAN))));
                    }
                }
            }
            if best.is_none() && u.side == 2 && pl.alive && !pl.in_cave && pl.pos.distance_to(u.p) < pl_reach {
                best = Some((pl.pos, pl.vel));
            }
            if let Some((bp, bv)) = best {
                let f = w.squad_shooter(q, d);
                let (sx, sy, sz) = (f[0], f[1] + 1.3, f[2]);
                let t = bd / 90.0;
                let e = if real { 0.035 } else { 0.035 + bd / 4000.0 };
                let mut v = Vector3::new(bp.x + bv.x * t - sx, bp.y + bv.y * t - sy, bp.z + bv.z * t - sz).normalize();
                let sp = if real { rs.mv } else { 90.0 };
                if real
                    && let Some((dir, _)) = crate::rounds::aim(
                        rs,
                        Vector3::new(sx, sy, sz),
                        Vector3::default(),
                        bp,
                        if bv.x.is_nan() { Vector3::default() } else { bv },
                    )
                {
                    v = dir;
                }
                let vx = (v.x + rnd(d, -e, Some(e))) * sp;
                let vy = (v.y + rnd(d, -e, Some(e))) * sp;
                let vz = (v.z + rnd(d, -e, Some(e))) * sp;
                if real {
                    w.shoot_ball(u.side, [sx, sy, sz], [vx, vy, vz], ball, d);
                } else {
                    w.shoot(u.side, [sx, sy, sz], [vx, vy, vz], 1.6, None, d);
                }
                w.fx(Fx::Spawn(vec![
                    sx + v.x * 0.9,
                    sy + v.y * 0.9,
                    sz + v.z * 0.9,
                    0.0,
                    0.0,
                    0.0,
                    0.05,
                    0.6,
                    0.3,
                    1.0,
                    0.85,
                    0.5,
                    1.0,
                ]));
                if w.hear(sx, sy, sz, 220.0) > 0.05 && d.random() < 0.5 {
                    let g = 0.05 * w.hear(sx, sy, sz, 220.0);
                    w.fx(Fx::Blip {
                        f0: if u.side == 1 { 700.0 } else { 1300.0 },
                        f1: 200.0,
                        dur: 0.06,
                        wave: "square",
                        gain: g,
                    });
                }
            }
        }
        true
    }

    // -------------------------------------------------------------------------------------------- tick
    /// `R.tick(dt)`: after the war is done with its units: the sound, crews of units gone, garrisons stay on their
    /// island, the dead lie a while.
    pub fn tick(&mut self, w: &dyn RotWorld, d: &mut dyn Dice, dt: f64) {
        self.time = w.time();
        self.sound(w, dt);
        let units = w.units();
        let find = |id: Id| units.iter().find(|o| o.id == id);
        let mut i = self.crews.len();
        while i > 0 {
            i -= 1;
            let c = self.crews[i];
            let gone = match find(c.u) {
                None => true,
                Some(o) => o.dead || o.gone,
            };
            if gone {
                if let Some(k) = c.crew {
                    w.crew_dispose(k);
                }
                if w.squad_state(c.q) == "boarding" {
                    w.squad_kill_all(c.q, d);
                }
                self.crews.remove(i);
            }
        }
        let mut i = self.squads.len();
        while i > 0 {
            i -= 1;
            let s = self.squads[i];
            let q = s.q;
            let udead = match find(s.u) {
                None => true,
                Some(o) => o.dead,
            };
            if udead && !s.gone {
                self.squads[i].gone = true;
                if w.squad_alive(q) != 0.0 && w.island(s.isl).owner == s.side {
                    w.squad_garrison(q, d);
                }
            }
            if self.squads[i].gone {
                self.squads[i].t += dt;
                let s = self.squads[i];
                if w.squad_state(q) == "garrison" && w.island(s.isl).owner != s.side {
                    // the island fell: the garrison is gone
                    w.squad_kill_all(q, d);
                    w.squad_set_state(q, "dead", d);
                }
                let leave = (w.squad_state(q) != "garrison" && s.t > 45.0)
                    || (w.squad_state(q) == "garrison"
                        && self.squads.iter().filter(|o| o.isl == s.isl && w.squad_state(o.q) == "garrison").count()
                            > 1
                        && s.t > 60.0);
                if leave {
                    w.squad_dispose(q, d);
                    self.squads.remove(i);
                    continue;
                }
            }
            w.squad_update(q, dt, w.time(), None, d);
            // (side 2: the figures' visibility follows the unit's mesh: the renderer's)
        }
        // (the JS drops a unit's objects when nothing holds them: here, when it is out of W.units and of the crews)
        let crews = &self.crews;
        self.units.retain(|r| crews.iter().any(|c| c.u == r.id) || units.iter().any(|o| o.id == r.id));
    }

    /// `sound(dt)`: the nearest of each type get a voice (rotorsound.js, the program's).
    fn sound(&mut self, w: &dyn RotWorld, dt: f64) {
        if !w.sound_on() {
            return;
        }
        let mut list = Vec::new();
        for o in w.units() {
            if !o.rot_s || o.dead {
                continue;
            }
            let Some(r) = self.units.iter_mut().find(|r| r.id == o.id) else { continue };
            let (p, v) = (o.p.unwrap_or_default(), o.v.unwrap_or_default());
            let voice = match &r.craft {
                Craft::Transport(t) => match &t.craft {
                    Airframe::Ch46 { s, .. } => Voice {
                        kind: Kind::Ch46,
                        p,
                        v,
                        nr: s.rpm(),
                        load: Some((s.rf.t + s.ra.t) / (s.mass() * 9.81)),
                        nac: None,
                        chirp: false,
                    },
                    Airframe::Mv22 { s, .. } => Voice {
                        kind: Kind::Mv22,
                        p,
                        v,
                        nr: if t.folding { 0.0 } else { s.rpm() },
                        load: Some((s.r_r.t + s.r_l.t) / (s.mass() * 9.81)),
                        nac: Some(s.nac),
                        chirp: false,
                    },
                },
                Craft::Wasp(x) => {
                    let tg = x.target.is_some();
                    let chirp = tg && !r.had_tgt;
                    let nr = if o.dying { 0.1 } else { x.s.power / 260e3 };
                    Voice { kind: Kind::Wasp, p, v, nr, load: None, nac: None, chirp }
                }
                Craft::Squad(_) => continue,
            };
            if let Craft::Wasp(x) = &r.craft {
                r.had_tgt = x.target.is_some();
            }
            list.push(voice);
        }
        w.rotor_sound(&list, dt);
    }

    /// `R.reset()`: every squad and crew disposed.
    pub fn reset(&mut self, w: &dyn RotWorld, d: &mut dyn Dice) {
        for s in &self.squads {
            w.squad_dispose(s.q, d);
        }
        self.squads.clear();
        for c in std::mem::take(&mut self.crews) {
            if let Some(k) = c.crew {
                w.crew_dispose(k);
            }
            w.squad_dispose(c.q, d);
        }
    }
}

// ------------------------------------------------------------------------------------------------ transports
/// `updateTransport(u, U, dt)`.
#[allow(clippy::too_many_arguments)]
fn update_transport(
    w: &dyn RotWorld,
    d: &mut dyn Dice,
    u: &mut UnitRec,
    r: &mut RotUnit,
    t: &mut TransportUnit,
    dt: f64,
    squads: &mut Vec<SquadRec>,
    scale: crate::rounds::Scale,
) {
    let ch = r.kind == Kind::Ch46;
    // mission changes: target taken by us already before the Marines got there -> home with them aboard
    if let RotTarget::Island(isl) = u.target
        && !u.dying
        && w.island(isl).owner == u.side
        && !u.reinforce
        && !t.deployed
        && !t.ai.homing()
    {
        // the enemy commander re-tasks its Osprey to the next island; ours bring the Marines home
        let next = if u.side == 2 && w.has_pick_expansion() { w.pick_expansion(d) } else { None };
        match next {
            Some(n) if !w.island(n).cave => {
                u.target = RotTarget::Island(n);
                r.lz = Some(choose_lz(w, n, &MV22_FOOT, &LZ_OFFS));
                let pad = w.island(n).pad;
                t.pad = [pad[0], pad[1]];
                if matches!(t.ai.phase, Phase::Ground | Phase::Descend) {
                    t.ai.set(Phase::Lift2);
                } else if !matches!(t.ai.phase, Phase::Spool | Phase::Lift) {
                    t.ai.set(Phase::Transit);
                }
            }
            _ => {
                t.ai.go_home();
                u.target = RotTarget::None;
            }
        }
    }
    // the AI CH-46 on the same component model as the player's (ch46damage.js)
    if ch && !r.crashing {
        ai_ch46_damage(w, d, u, r, t, dt);
    }
    // damage: below half an engine quits (single-engine: abort, go home); dying = both out, autorotate down
    if !r.eng_hit && u.hp < u.hp_max * 0.5 && !u.dying {
        r.eng_hit = true;
        let k = if d.random() < 0.5 { 0 } else { 1 };
        t.craft.set_eng_ok(k, false);
        if ch {
            if !t.deployed {
                t.ai.go_home();
            }
            let msg = format!("SEA KNIGHT HIT  -  ONE ENGINE OUT{}", if t.deployed { "" } else { ", RETURNING" });
            w.feed(&msg, "bad", d);
        }
        // (the Osprey's cross-shaft keeps both rotors turning: it presses on)
    }
    if u.dying && !r.crashing {
        start_crash(w, d, u, r, t);
    }
    if r.crashing {
        crash_step(w, d, u, r, t, dt);
    } else {
        let lz = r.lz;
        let mut ctx = super::unit::UnitCtx {
            id: u.id,
            side: u.side,
            spot: r.spot,
            lz,
            target: u.target,
            p: u.p,
            squad_unit: &mut r.squad_unit,
            dead: &mut u.dead,
            stowed: &mut u.stowed,
            squads,
        };
        t.update(dt, w.time(), w, d, &mut ctx);
    }
    let b = &t.craft.body();
    u.p = Vector3::new(b.pos[0], b.pos[1], b.pos[2]);
    u.v = Vector3::new(b.vel[0], b.vel[1], b.vel[2]);
    u.yaw = attitude(b.q).yaw;
    if t.dead.is_some() && !r.crashed {
        crash(w, d, u, r, t);
    }
    if u.hp < u.hp_max * 0.6 && d.random() < 0.5 {
        let x = u.p.x + rnd(d, -1.0, Some(1.0));
        let y = u.p.y + 2.5;
        let z = u.p.z + rnd(d, -1.0, Some(1.0));
        w.fx(Fx::Trail([x, y, z, 1.2]));
    }
    if ch && !r.crashing {
        door_guns(w, d, u, r, t, dt, scale);
    }
    match &t.craft {
        Airframe::Ch46 { s, .. } => {
            let (agl, tt) = (s.agl, (s.rf.t + s.ra.t) / 2.0);
            downwash(w, d, u, agl, tt, 7.62);
        }
        Airframe::Mv22 { s, .. } => {
            if s.nac > 1.2 {
                let (agl, tt) = (s.agl, (s.r_r.t + s.r_l.t) / 2.0);
                downwash(w, d, u, agl, tt, 9.0);
            }
        }
    }
}

/// `CH46_W`: the parts' weights summed.
fn ch46_w() -> f64 {
    CH46_DMG_PARTS.iter().fold(0.0, |s, p| s + p.w)
}

/// `aiCH46Damage(u, S, dt)`: the war's hits into the parts; damaged engines give less, transmissions run dry, a fire is
/// fought with the bottles, a lost sync shaft or a seized transmission brings her down.
fn ai_ch46_damage(
    w: &dyn RotWorld,
    d: &mut dyn Dice,
    u: &mut UnitRec,
    r: &mut RotUnit,
    t: &mut TransportUnit,
    dt: f64,
) {
    let Airframe::Ch46 { s, .. } = &mut t.craft else { unreachable!() };
    let c = r.cdm.get_or_insert_with(|| Cdm {
        hp: [1.0; 15],
        sys: Ch46Sys { ecl: [1.0, 1.0], afcs: true, sas: true },
        last_hp: u.hp,
        fire_t: 0.0,
        d: Ch46Damage::new(),
    });
    if u.hp < c.last_hp {
        // each hit point lost: a part by its exposure (war.js gives no hit point for these)
        let n = max(1.0, m::round(c.last_hp - u.hp));
        c.last_hp = u.hp;
        let total = ch46_w();
        let mut i = 0.0;
        while i < n {
            let mut rr = d.random() * total;
            let mut id = part("cabin");
            for (k, p) in CH46_DMG_PARTS.iter().enumerate() {
                rr -= p.w;
                if rr <= 0.0 {
                    id = k;
                    break;
                }
            }
            c.hp[id] = max(0.0, c.hp[id] - 0.16 * (0.7 + d.random() * 0.6));
            let hp = c.hp;
            c.d.after(id, &hp, &mut || d.random());
            i += 1.0;
        }
    }
    let (rpm, torque) = (s.rpm(), s.torque);
    let evs = c.d.update(dt, &mut c.hp, &mut c.sys, rpm, torque, &mut s.mods, &mut || d.random());
    for e in evs {
        if e.e == "syncFail" || e.e == "seized" {
            u.dying = true;
            let what = if e.e == "syncFail" { "SYNC SHAFT FAILED" } else { "TRANSMISSION SEIZED" };
            w.feed(&format!("SEA KNIGHT {what}  -  GOING DOWN"), if u.side == 1 { "bad" } else { "good" }, d);
        }
    }
    let h = &c.hp;
    let mm = s.mods.get_or_insert_with(Default::default);
    let (rf, ra, fx_, ax) = (h[part("rotorF")], h[part("rotorA")], h[part("fxmsn")], h[part("axmsn")]);
    mm.lift_f = Some(0.55 + 0.45 * min(1.0, rf * 1.4) * (if fx_ > 0.0 { 1.0 } else { 0.15 }));
    mm.lift_a = Some(0.55 + 0.45 * min(1.0, ra * 1.4) * (if ax > 0.0 { 1.0 } else { 0.15 }));
    for k in 0..2 {
        if h[part(if k == 0 { "eng1" } else { "eng2" })] <= 0.05 || c.sys.ecl[k] == 0.0 {
            s.eng[k].ok = false;
        }
    }
    if crate::truthy(c.d.fire[0]) || crate::truthy(c.d.fire[1]) {
        c.fire_t += dt;
        if c.fire_t > 4.0 && c.d.bottles > 0.0 {
            c.fire_t = 0.0;
            c.d.extinguish(&mut c.sys, &mut || d.random());
        }
        if d.random() < dt * 12.0 {
            w.fx(Fx::Trail([u.p.x + m::sin(u.yaw) * 4.0, u.p.y + 1.8, u.p.z + m::cos(u.yaw) * 4.0, 1.4]));
        }
    } else {
        c.fire_t = 0.0;
    }
}

/// `doorGuns(u, U, dt)`: the CH-46's door gunners (M2 .50 cal, right crew door and left window): near the zone they
/// engage enemies below within ~150 m on their own side of the aircraft, in short bursts (game level: the war's rounds).
#[allow(clippy::too_many_arguments)]
fn door_guns(
    w: &dyn RotWorld,
    d: &mut dyn Dice,
    u: &mut UnitRec,
    r: &mut RotUnit,
    t: &mut TransportUnit,
    dt: f64,
    scale: crate::rounds::Scale,
) {
    use crate::rounds::{Ball, aim, spec};
    let m33 = spec(Ball::M33);
    // (scale1) Real: open fire at half the M2's maximum effective range (FM 1-140 E-3's rule: 915 m)
    let reach = if scale.real() { 0.5 * m33.effective } else { 150.0 };
    let Airframe::Ch46 { gun_aim, gun_firing, .. } = &mut t.craft else { unreachable!() };
    r.g_t = Some(r.g_t.map_or(0.0, |x| if crate::truthy(x) { x } else { 0.0 }) - dt);
    r.g_b = Some(r.g_b.map_or(0.0, |x| if crate::truthy(x) { x } else { 0.0 }) - dt);
    let units = views(w, u);
    if r.g_t.unwrap() <= 0.0 {
        // look for a target a few times a second
        r.g_t = Some(0.4);
        r.g_tgt = None;
        let ph = t.ai.phase;
        if GUN_PHASES.contains(&ph) && !(ph == Phase::Transit && t.ai.cmd.dist.is_some_and(|x| x > 450.0)) {
            let mut bd = reach;
            for o in &units {
                if o.side != u.side
                    && o.side != 0
                    && let Some(op) = o.p
                    && !o.dead
                    && !o.dying
                    && !o.dims
                    && op.y < u.p.y + 8.0
                {
                    let dd = op.distance_to(u.p);
                    if dd < bd {
                        bd = dd;
                        r.g_tgt = Some(o.id);
                    }
                }
            }
        }
        if r.g_tgt.is_none() {
            *gun_aim = None;
            *gun_firing = false;
        }
    }
    let tgt = r.g_tgt.and_then(|id| view_of(w, u, id));
    let Some(tv) = tgt.filter(|o| !o.dead) else {
        *gun_firing = false;
        return;
    };
    let tp = tv.p.unwrap();
    let side = {
        let vx = tp.x - u.p.x;
        let vz = tp.z - u.p.z;
        let c = m::cos(u.yaw);
        let s = m::sin(u.yaw);
        vx * c - vz * s
    }; // + = right of the nose
    let gp = super::unit::CH46_GUNS[if side > 0.0 { 0 } else { 1 }];
    let sw = t.pose.to_world(Vector3::new(gp[0], gp[1], gp[2]));
    let (sx, sy, sz) = (sw.x, sw.y, sw.z);
    let dd = m::hypot3(tp.x - sx, tp.y - sy, tp.z - sz);
    let tt = dd / 100.0;
    let mut v = Vector3::new(
        tp.x + tv.v.map_or(0.0, |v| v.x * tt) - sx,
        tp.y + 0.8 - sy,
        tp.z + tv.v.map_or(0.0, |v| v.z * tt) - sz,
    )
    .normalize();
    if scale.real() {
        // (scale1) the lead and the drop for the M33 as it flies, from the moving aircraft
        let tgt = Vector3::new(tp.x, tp.y + 0.8, tp.z);
        let tvel = tv.v.unwrap_or_default();
        if let Some((dir, _)) = aim(m33, Vector3::new(sx, sy, sz), u.v, tgt, tvel) {
            v = dir;
        }
    }
    *gun_aim = Some(v);
    if r.g_b.unwrap() <= 0.0 {
        // bursts
        r.g_b = Some(if *gun_firing { rnd(d, 1.2, Some(2.5)) } else { rnd(d, 0.6, Some(1.2)) });
        *gun_firing = !*gun_firing;
    }
    r.g_c = Some(r.g_c.map_or(0.0, |x| if crate::truthy(x) { x } else { 0.0 }) - dt);
    if *gun_firing && r.g_c.unwrap() <= 0.0 {
        r.g_c = Some(0.14);
        // (scale1) Real: the gunner's error without the range term (that stood for the slow round's lead error;
        // the lead is now the round's own)
        let e = if scale.real() { 0.03 } else { 0.03 + dd / 5000.0 };
        let p = [sx + v.x * 1.9, sy + v.y * 1.9, sz + v.z * 1.9];
        let sp = if scale.real() { m33.mv } else { 100.0 };
        let vx = (v.x + rnd(d, -e, Some(e))) * sp + u.v.x;
        let vy = (v.y + rnd(d, -e, Some(e))) * sp + u.v.y;
        let vz = (v.z + rnd(d, -e, Some(e))) * sp + u.v.z;
        if scale.real() {
            w.shoot_ball(u.side, p, [vx, vy, vz], Ball::M33, d);
        } else {
            w.shoot(u.side, p, [vx, vy, vz], 1.6, None, d);
        }
        if w.hear(sx, sy, sz, 260.0) > 0.05 && d.random() < 0.6 {
            let g = 0.06 * w.hear(sx, sy, sz, 260.0);
            w.fx(Fx::Blip { f0: 420.0, f1: 120.0, dur: 0.05, wave: "square", gain: g });
        }
    }
}

/// `startCrash(u, U)`: shot down: both engines out (or a rotor gone), the AI pilot autorotates for the ground.
fn start_crash(w: &dyn RotWorld, d: &mut dyn Dice, u: &mut UnitRec, r: &mut RotUnit, t: &mut TransportUnit) {
    r.crashing = true;
    r.crash_t = Some(0.0);
    t.craft.set_eng_ok(0, false);
    t.craft.set_eng_ok(1, false);
    r.catastrophic = d.random() < 0.4;
    if r.catastrophic {
        // `S.mods = { liftA: 0.2 }` (the Osprey's flight model reads no liftA: nothing changes for her but an empty set)
        match &mut t.craft {
            Airframe::Ch46 { s, .. } => s.mods = Some(super::ch46::Mods { lift_a: Some(0.2), ..Default::default() }),
            Airframe::Mv22 { s, .. } => s.mods = Some(super::mv22::Mods::default()),
        }
    }
    if !t.squad_external {
        w.squad_kill_all(t.squad, d);
        let msg = if u.side == 1 {
            "SEA KNIGHT GOING DOWN  -  MARINES ABOARD"
        } else {
            "ENEMY OSPREY GOING DOWN  -  TROOPERS ABOARD"
        };
        w.feed(msg, if u.side == 1 { "bad" } else { "good" }, d);
    }
}

/// `crashStep(u, U, dt)`: autorotation: collective holds rotor rpm, nose for ~70 kt, flare low, cushion at the bottom.
fn crash_step(w: &dyn RotWorld, d: &mut dyn Dice, u: &mut UnitRec, r: &mut RotUnit, t: &mut TransportUnit, dt: f64) {
    let ct = r.crash_t.unwrap_or(f64::NAN) + dt;
    r.crash_t = Some(ct);
    let time = w.time();
    let st = state_of(t.craft.body());
    let agl = t.craft.agl();
    let flare = agl < 25.0;
    let cushion = agl < 5.0;
    let fx_ = -m::sin(st.yaw);
    let fz = -m::cos(st.yaw);
    let gr = super::unit::ground(w);
    let e = match &mut t.craft {
        Airframe::Ch46 { s, p, .. } => {
            p.i.coll = max(0.0, min(1.0, p.i.coll + (s.rpm() - 1.0) * 1.2 * dt));
            let coll = if cushion { min(1.0, p.i.coll + 0.4) } else { p.i.coll };
            let vf = if flare { 0.0 } else { 36.0 };
            let c = p.step(
                &st,
                dt,
                &Cmd {
                    vx: Some(fx_ * vf),
                    vz: Some(fz * vf),
                    hdg: Some(st.yaw),
                    coll_fix: Some(coll),
                    pitch: if flare { Some(0.25) } else { None },
                    ..Cmd::default()
                },
            );
            let ctl = super::ch46::Ctl {
                coll: Some(c.coll),
                lon: Some(c.lon),
                lat: Some(c.lat),
                ped: Some(c.ped),
                eng: [Some(false), Some(false)],
                ..Default::default()
            };
            s.step(dt, &ctl, &super::ch46::Env { ground: gr.ground(), mods: None, rho: None, floats: false })
        }
        Airframe::Mv22 { s, p, .. } => {
            let v = m::hypot2(st.vx, st.vz);
            let c = p.step(
                &st,
                dt,
                &TiltCmd {
                    vx: Some(fx_ * v),
                    vz: Some(fz * v),
                    vy: Some(-8.0),
                    hdg: Some(st.yaw),
                    coll_fix: Some(if cushion { 0.6 } else { 0.15 }),
                    ..TiltCmd::default()
                },
                s,
            );
            let ctl = super::mv22::Ctl {
                tcl: Some(c.tcl),
                lon: Some(c.lon),
                lat: Some(c.lat),
                ped: Some(c.ped),
                nac: Some(c.nac),
                gear: Some(c.gear),
                flap: Some(c.flap),
                eng: [Some(false), Some(false)],
                rotor_brake: false,
            };
            s.step(dt, &ctl, &super::mv22::Env { ground: gr.ground(), mods: None, rho: None, floats: false })
        }
    };
    t.sync();
    if !t.squad_external {
        w.squad_update(t.squad, dt, time, Some(&t.pose), d);
    }
    let sdead = t.craft.dead().is_some();
    let contacts = t.craft.body().contacts;
    if sdead
        || matches!(e, Some("land") | Some("hardland") | Some("crash"))
        || ct > 40.0
        || (crate::truthy(contacts) && ct > 2.0)
    {
        t.dead = t.dead.or(Some("crash"));
    }
    if d.random() < 0.8 {
        w.fx(Fx::Trail([u.p.x, u.p.y + 2.0, u.p.z, 1.6]));
        let a = rnd(d, -1.0, Some(1.0));
        let b = rnd(d, 0.0, Some(2.0));
        let c = rnd(d, -1.0, Some(1.0));
        let sz = rnd(d, 0.3, Some(0.6));
        let k = rnd(d, 0.4, Some(0.6));
        w.fx(Fx::Spawn(vec![u.p.x, u.p.y + 2.0, u.p.z, a, b, c, sz, 1.6, 0.5, 1.0, k, 0.1, 0.9, -1.0, 1.0]));
    }
}

/// `crash(u, U)`: the wreck burns; the Marines aboard died with her.
fn crash(w: &dyn RotWorld, d: &mut dyn Dice, u: &mut UnitRec, r: &mut RotUnit, t: &mut TransportUnit) {
    r.crashed = true;
    let gy = w.ground_y(u.p.x, u.p.z);
    let wet = w.water(u.p.x, u.p.z);
    w.fx(Fx::Explode {
        p: [u.p.x, gy + 1.0, u.p.z],
        r: 3.0,
        fire: if wet { 0.0 } else { 80.0 },
        oil: wet,
        debris: 14.0,
        color: if u.side == 1 { 0x46553b } else { 0x5a5650 },
    });
    w.boom_at(u.p.x, gy, u.p.z, 1.1, d);
    w.blast(u.p.x, gy + 1.0, u.p.z, 9.0, 4.0, u.side, d);
    u.dead = true;
    u.dying = true;
    if !t.squad_external {
        w.squad_dispose(t.squad, d);
    }
}

/// `downwash(u, agl, T, Rr)`: dust or spray thrown out under a rotor in ground effect.
fn downwash(w: &dyn RotWorld, d: &mut dyn Dice, u: &UnitRec, agl: f64, tt: f64, rr: f64) {
    if agl > rr * 2.5 || tt < 5000.0 {
        return;
    }
    let k = (1.0 - agl / (rr * 2.5)) * min(1.0, tt / 60000.0);
    let wet = w.water(u.p.x, u.p.z);
    let gy = w.ground_y(u.p.x, u.p.z);
    for _ in 0..4 {
        if d.random() < k {
            let a = rnd(d, 6.283, None);
            let sp = rnd(d, 10.0, Some(22.0));
            let r2 = rnd(d, 2.0, Some(rr));
            let (x, y, z) = (u.p.x + m::cos(a) * r2, gy + 0.3, u.p.z + m::sin(a) * r2);
            let (vx, vz) = (m::cos(a) * sp, m::sin(a) * sp);
            let vy = rnd(d, 0.5, Some(2.5));
            if wet {
                let s = rnd(d, 0.6, Some(1.1));
                w.fx(Fx::Mix(vec![x, y, z, vx, vy, vz, s, 0.7, 3.0, 0.85, 0.92, 0.97, 0.4, 2.0, 1.4, 0.3]));
            } else {
                let s = rnd(d, 0.6, Some(1.2));
                w.fx(Fx::Mix(vec![x, y, z, vx, vy, vz, s, 0.8, 3.4, 0.55, 0.48, 0.36, 0.45, 1.5, 1.5, 0.3]));
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ WASPs
/// `updateWasp(u, dt, pl, peace)`: the old gunship's targeting (hunt the player when close, else our drones / escorts /
/// squads near, else the raid target, else guard home), flown by the WASP mind.
#[allow(clippy::too_many_arguments)]
fn update_wasp(
    w: &dyn RotWorld,
    d: &mut dyn Dice,
    u: &mut UnitRec,
    r: &mut RotUnit,
    x: &mut WaspUnit,
    dt: f64,
    pl: &PlayerView,
    peace: bool,
    tune: WaspTune,
) {
    let time = w.time();
    if u.dying {
        // fans dead: it tumbles out of the sky trailing fire
        x.s.mods = Some(super::wasp::Mods { power: Some(0.0), ..Default::default() });
        x.s.body.w[0] += rnd(d, -3.0, Some(3.0)) * dt;
        x.s.body.w[1] += rnd(d, -3.0, Some(3.0)) * dt;
        x.update(dt, time, None, &WaspCall { peace: true, ..WaspCall::default() }, u.side, tune, w, d);
        let a = rnd(d, -1.0, Some(1.0));
        let b = rnd(d, 0.0, Some(2.0));
        let c = rnd(d, -1.0, Some(1.0));
        let s = rnd(d, 0.25, Some(0.5));
        w.fx(Fx::Spawn(vec![u.p.x, u.p.y, u.p.z, a, b, c, s, 1.4, 0.4, 0.6, 0.9, 1.0, 0.9, -1.0, 1.0]));
        w.fx(Fx::Trail([u.p.x, u.p.y, u.p.z, 1.1]));
        let gy = w.ground_y(u.p.x, u.p.z);
        let down = x.dead.is_some() || u.p.y < gy + 1.0 || {
            let t = r.die_t.map_or(0.0, |v| if crate::truthy(v) { v } else { 0.0 }) + dt;
            r.die_t = Some(t);
            t > 12.0
        };
        if down {
            let wet = w.water(u.p.x, u.p.z);
            w.fx(Fx::Explode {
                p: [u.p.x, max(gy, u.p.y - 1.0), u.p.z],
                r: 1.8,
                fire: if wet { 0.0 } else { 30.0 },
                oil: wet,
                debris: 8.0,
                color: 0xc8c6be,
            });
            w.boom_at(u.p.x, gy, u.p.z, 0.8, d);
            w.blast(u.p.x, gy + 1.0, u.p.z, 5.0, 2.0, u.side, d);
            u.dead = true;
        }
    } else {
        let rt = u.retarget.map_or(0.0, |v| if crate::truthy(v) { v } else { 0.0 }) - dt;
        u.retarget = Some(rt);
        let pd = if pl.alive && !pl.in_cave { pl.pos.distance_to(u.p) } else { 1e9 };
        if rt <= 0.0 {
            u.retarget = Some(1.0);
            // an ambusher (WASP_TUNE.ambush of them) picks the player up further out when he is flying its way
            let ambusher =
                u.phase.map_or(0.0, |v| if crate::truthy(v) { v } else { 0.0 }) > 6.283 * (1.0 - tune.ambush);
            let closing0 = if pd < 1e8 {
                -((pl.pos.x - u.p.x) * pl.vel.x + (pl.pos.z - u.p.z) * pl.vel.z) / max(1.0, pd)
            } else {
                0.0
            };
            let is_pl = u.target == RotTarget::Player;
            if pd < (if is_pl { 260.0 } else { 170.0 }) || (ambusher && pd < 320.0 && (closing0 > 4.0 || r.ambush)) {
                u.target = RotTarget::Player;
            } else if is_pl {
                u.target = RotTarget::None;
            }
            if !matches!(u.target, RotTarget::None | RotTarget::Player) {
                let (dead, gone, side) = target_state(w, u, u.target);
                if dead || gone || side == Some(u.side) {
                    u.target = RotTarget::None;
                }
            }
            if u.target == RotTarget::None {
                let mut best = None;
                let mut bd = 160.0;
                for o in views(w, u) {
                    if o.side != u.side
                        && o.side != 0
                        && !o.dead
                        && !o.dying
                        && matches!(o.ty.as_str(), "drone" | "escort" | "squad" | "transport")
                        && o.p.unwrap().distance_to(u.p) < bd
                    {
                        best = Some(o.id);
                        bd = o.p.unwrap().distance_to(u.p);
                    }
                }
                if let Some(b) = best {
                    u.target = RotTarget::Unit(b);
                } else if u.raid != RotTarget::None {
                    let (dead, gone, side) = target_state(w, u, u.raid);
                    if dead || gone || side == Some(u.side) {
                        u.raid = RotTarget::None;
                        u.target = RotTarget::None;
                    } else {
                        u.target = u.raid;
                    }
                }
            }
            // swarm slots: the WASPs on the same target share a ring
            let all = views(w, u);
            let mates: Vec<Id> = all
                .iter()
                .filter(|o| {
                    o.kind_is("wasp") && !o.dead && !o.dying && o.target == u.target && u.target != RotTarget::None
                })
                .map(|o| o.id)
                .collect();
            let idx = mates.iter().position(|&i| i == u.id).map_or(-1.0, |i| i as f64);
            x.ai.o.slot = Some(max(0.0, idx));
            x.ai.o.slots = Some(max(1.0, mates.len() as f64));
            x.ai.o.home = u.home.or(x.ai.o.home);
            // some lie in wait instead of charging - when the player is coming their way
            r.ambush = u.target == RotTarget::Player
                && ambusher
                && pd > 120.0
                && (closing0 > 4.0 || (r.ambush && closing0 > -2.0));
        }
        let tgt = match u.target {
            RotTarget::Player => {
                Some(WaspTgt { x: pl.pos.x, y: pl.pos.y, z: pl.pos.z, vx: pl.vel.x, vy: pl.vel.y, vz: pl.vel.z })
            }
            RotTarget::Unit(id) => {
                let o = view_of(w, u, id).expect("a WASP's target the war no longer knows");
                let t = o.p.unwrap();
                let v = o.v;
                Some(WaspTgt {
                    x: t.x,
                    y: t.y,
                    z: t.z,
                    vx: v.map_or(0.0, |v| v.x),
                    vy: v.map_or(0.0, |v| v.y),
                    vz: v.map_or(0.0, |v| v.z),
                })
            }
            RotTarget::Struct(i, k) => {
                let s = w.struct_view(i, k);
                let h = match s.h {
                    Some(h) if crate::truthy(h) => h,
                    _ => 2.0,
                };
                Some(WaspTgt { x: s.x, y: s.y + h, z: s.z, vx: 0.0, vy: 0.0, vz: 0.0 })
            }
            RotTarget::Island(i) => {
                // (an island has no position fields the JS reads: x / y / z undefined)
                let _ = i;
                Some(WaspTgt { x: f64::NAN, y: f64::NAN, z: f64::NAN, vx: 0.0, vy: 0.0, vz: 0.0 })
            }
            RotTarget::None => None,
        };
        let others: Vec<Option<Me>> = views(w, u)
            .iter()
            .filter(|o| o.kind_is("wasp") && o.id != u.id && !o.dead && o.p.unwrap().distance_to_squared(u.p) < 900.0)
            .map(|o| {
                let (p, v) = (o.p.unwrap(), o.v.unwrap_or_default());
                Some(Me { x: p.x, y: p.y, z: p.z, vx: v.x, vy: v.y, vz: v.z, yaw: f64::NAN })
            })
            .collect();
        if u.target == RotTarget::Player && pl.alive && !pl.in_cave {
            // CM: its sensor on the player shows on the radar warning picture (with line of sight)
            let dd = pl.pos.distance_to(u.p);
            if dd < 260.0 && AiWorld(w).los(u.p.x, u.p.y, u.p.z, pl.pos.x, pl.pos.y + 1.0, pl.pos.z) {
                w.rwr_add(
                    m::atan2(u.p.x - pl.pos.x, -(u.p.z - pl.pos.z)),
                    dd,
                    max(0.0, 1.0 - dd / 260.0),
                    dd < 130.0,
                    x.firing > 0.0,
                );
            }
        }
        let call = WaspCall {
            reach: Some(110.0),
            ambush: r.ambush,
            peace: peace || (u.target == RotTarget::Player && !pl.alive),
            others: Some(others),
            burst_gap: Some(max(1.0, 2.4 - time / 400.0)),
        };
        x.update(dt, time, tgt, &call, u.side, tune, w, d);
    }
    let b = &x.s.body;
    u.p = Vector3::new(b.pos[0], b.pos[1], b.pos[2]);
    u.v = Vector3::new(b.vel[0], b.vel[1], b.vel[2]);
    u.yaw = attitude(b.q).yaw;
    if u.hp < u.hp_max && d.random() < 0.3 {
        w.fx(Fx::Trail([u.p.x, u.p.y, u.p.z, 0.7]));
    }
    if !u.dying
        && let Some(why) = x.dead
    {
        // flew into something (kept for the tests)
        u.dying = true;
        r.crash_why = Some(why);
    }
}

/// A WASP target's `dead`, `gone`, `side` (a unit, a structure, an island).
fn target_state(w: &dyn RotWorld, u: &UnitRec, t: RotTarget) -> (bool, bool, Option<u8>) {
    match t {
        RotTarget::Unit(id) => match view_of(w, u, id) {
            Some(o) => (o.dead, o.gone, Some(o.side)),
            None => panic!("a WASP's target the war no longer knows"),
        },
        RotTarget::Struct(i, k) => {
            let s = w.struct_view(i, k);
            (s.dead, s.gone, s.side)
        }
        _ => (false, false, None),
    }
}

/// What rotary.js hands the WASP unit each frame (`ctx` of `U.update`; the falling one gets `{ peace: true }`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaspCall {
    pub reach: Option<f64>,
    pub ambush: bool,
    pub peace: bool,
    pub others: Option<Vec<Option<Me>>>,
    pub burst_gap: Option<f64>,
}
impl WaspCall {
    /// The mind's `ctx` (`{ ...ctx, time, los }`).
    pub fn ai_ctx(&self, time: f64, los: bool) -> WaspCtx {
        WaspCtx {
            reach: self.reach,
            ambush: self.ambush,
            time: Some(time),
            others: self.others.clone(),
            me_index: None,
            los: Some(los),
        }
    }
}
