//! units/groundwar/groundsim.js: the ground war's host loop. One battle per island (its baked map, a RUNAWAY squad AI
//! and a Marine squad AI over the same world query), the machines' sims, the Marines, fire cadences, projectiles,
//! point defence, hits through the hit-info contract, blasts, the level of detail, transits over the sea, the war's
//! own rounds (`seg_hit`, `blast`, `hear_war`, `hit_unit`), casualty evacuation.
//!
//! **The Marines are another domain's** (marine.js, marineai.js, richmarine.js, fieldcare.js, infantry medical /
//! inventory / carepose: the infantry port). This module defines what it needs of them at the call level, as traits
//! with the JS's ownership: a unit's body ([`MarineBody`], `u.body`), a battle's Marine squad AI ([`MarineAi`],
//! `B.mar`), a near Marine's rich model ([`RichMarine`], `u.rich`), casualty care ([`FieldCare`], `GS.FC`, which calls
//! back into the host through [`CareHost`]), and the factory and the few pure functions ([`MarineHost`]). What
//! groundsim reads and writes of them is plain data here ([`MarBody`], [`MarAi`], [`Cas`], [`Crawl`], [`RichView`]).
//! The outside world (the player, AA sites, aircraft) is [`GsHooks`] (groundwar.js's).
//!
//! **The bake budget is an input**: [`GroundSim::step`] takes the rows the battle maps may bake this step (the JS
//! bakes for `bakeMs` of wall-clock time: see gwmap.rs). `GS.richCost.ms` (wall clock, feeds nothing) is not kept.
//!
//! Dice: groundsim's own generator `R` (rwworld's mulberry32, `o.seed ?? 1980`) for spread, fire timing, the lite
//! machines' hit parts, point defence, field care; `Math.random` (the caller's [`Dice`]) for the machines' hits.

use std::fmt::Debug;
use std::rc::Rc;

use ngc_core::jsmath::{atan, atan2, cos, hypot2, hypot3, max, min, pow, round, sin};
use ngc_core::rng::Mulberry32;
use ngc_ground::armor::trackfm::{TrackEnv, soil_of_name};

use super::gwmap::{IslandMaps, Isle};
use super::mbttrack::TrackDrive;
use crate::dice::Dice;
use crate::runaway::Ground;
use crate::runaway::hit::{HitIn, HitType, ammo as rw_ammo, normalize_hit};
use crate::runaway::hovertank::{self as ht, HoverTank};
use crate::runaway::mbt::{self, Mbt, PlaceholderDrive, mbt_params};
use crate::runaway::rwworld::{World, rng};
use crate::runaway::sandbox::{Cadence, Ev, SbEvent, Wpn, wpn};
use crate::runaway::squadai::{KnowId, Order, OrderType, Sound, SquadAi, TKind, Target, Unit, UnitKind, Weapon};
use crate::runaway::strider::{self, Strider};

const PI: f64 = std::f64::consts::PI;
/// m from the island's shore to the camera: inside = full simulation
pub const NEAR: f64 = 560.0;
/// m: machines open up on an aircraft only inside this
pub const AIR_RANGE: f64 = 170.0;
/// walkers keep this far apart (m)
pub const APART: f64 = 1.8;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
#[inline]
fn or(x: f64, d: f64) -> f64 {
    if x != 0.0 && !x.is_nan() { x } else { d }
}

// ------------------------------------------------------------------------------------------------- game tables
/// `GW_AMMO[id]`: hit.js's AMMO plus the war's own rounds: (calibre, mass, velocity, type, pen).
pub fn gw_ammo(id: &str) -> Option<(f64, f64, f64, HitType, Option<f64>)> {
    use HitType::*;
    Some(match id {
        "m16" => return rw_ammo("rifle"),
        "m60" => return rw_ammo("mg"),
        "m203" => (40.0, 0.23, 76.0, Heat, Some(60.0)),
        "cannon20" => (20.0, 0.1, 1030.0, Ap, Some(40.0)),
        "ffar" => (70.0, 6.2, 700.0, Heat, Some(220.0)),
        "m67" => (64.0, 0.4, 15.0, Frag, Some(0.0)),
        _ => return rw_ammo(id),
    })
}
/// `GW_AMMO` keys as static strings (a round keeps its ammunition's name).
pub fn ammo_name(id: &str) -> &'static str {
    const N: [&str; 17] = [
        "rifle", "mg", "hmg", "law", "tankgun", "xm7", "needle", "coil120", "mbt120", "mbt125", "pd", "m16", "m60",
        "m203", "cannon20", "ffar", "m67",
    ];
    N.iter().find(|n| **n == id).copied().unwrap_or_else(|| panic!("no ammunition {id}"))
}

/// A Marine weapon (`MAR_WPN[...]`).
#[derive(Clone, Copy, Debug)]
pub struct MarWpn {
    pub rpm: f64,
    pub burst: [f64; 2],
    pub pause: [f64; 2],
    pub spread: f64,
    pub ammo: &'static str,
    pub loud: f64,
    pub v: f64,
}
/// `MAR_WPN[name]`.
pub fn mar_wpn(name: &str) -> Option<MarWpn> {
    let w = |rpm, burst, pause, spread, ammo, loud, v| MarWpn { rpm, burst, pause, spread, ammo, loud, v };
    Some(match name {
        "rifle" => w(50.0, [0.0; 2], [0.0; 2], 0.0045, "m16", 330.0, 900.0),
        "auto" => w(700.0, [3.0, 6.0], [0.9, 2.2], 0.009, "m16", 360.0, 900.0),
        "mg" => w(550.0, [5.0, 9.0], [0.7, 1.8], 0.007, "m60", 450.0, 853.0),
        "gl" => w(10.0, [0.0; 2], [0.0; 2], 0.02, "m203", 120.0, 76.0),
        "law" => w(6.0, [0.0; 2], [0.0; 2], 0.009, "law", 500.0, 145.0),
        _ => return None,
    })
}
/// `RW_HURT[ammo]`: (hp on a Marine, on an AA site or vehicle, on an aircraft, on the player's helicopter).
pub fn rw_hurt(a: &str) -> Option<[f64; 4]> {
    Some(match a {
        "xm7" => [60.0, 0.15, 0.008, 0.08],
        "needle" => [48.0, 0.12, 0.006, 0.07],
        "mg" => [62.0, 0.15, 0.012, 0.09],
        "coil120" => [600.0, 3.2, 2.5, 0.7],
        "mbt120" | "mbt125" => [600.0, 3.5, 3.0, 0.8],
        "pd" => [30.0, 0.05, 0.03, 0.05],
        _ => return None,
    })
}
/// `RICH_HIT[weapon]`: (dmg, pen, bleed) on the medical sim.
fn rich_hit(w: &str) -> Option<(f64, f64, f64)> {
    Some(match w {
        "xm7" => (45.0, 28.0, 1.1),
        "needle" => (38.0, 26.0, 1.2),
        "mg" => (48.0, 30.0, 1.1),
        "pd" => (30.0, 22.0, 1.0),
        "m16" => (55.0, 30.0, 1.1),
        "m60" => (70.0, 38.0, 1.2),
        "hmg" => (120.0, 60.0, 1.5),
        "cannon20" => (160.0, 70.0, 1.6),
        _ => return None,
    })
}

// ------------------------------------------------------------------------------------------------- the Marines (another domain)
/// The parts of a Marine's body in `M.hp`'s order.
pub const MAR_PARTS: [&str; 7] = ["head", "thorax", "stomach", "armL", "armR", "legL", "legR"];

/// What groundsim reads and writes of a Marine's body (marine.js `M`).
#[derive(Clone, Debug, PartialEq)]
pub struct MarBody {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub vx: f64,
    pub vz: f64,
    pub speed: f64,
    pub alive: bool,
    pub able: bool,
    pub why: String,
    pub laws: f64,
    pub gl: f64,
    pub frags: f64,
    /// `M.hp` in [`MAR_PARTS`] order
    pub hp: [f64; 7],
    pub stance: String,
    pub stance_from: String,
    pub stance_to: String,
    pub stance_t: f64,
    pub gait: f64,
    pub wounded: f64,
    pub mags: f64,
}
impl MarBody {
    /// `Object.values(M.hp).reduce((a, b) => a + b, 0) / 440`
    pub fn tot(&self) -> f64 {
        let mut s = 0.0;
        for v in self.hp {
            s += v;
        }
        s / 440.0
    }
    pub fn hp_of(&self, p: &str) -> f64 {
        self.hp[MAR_PARTS.iter().position(|q| *q == p).unwrap()]
    }
}
/// `M.step(dt, c, env)`'s command.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodyCmd {
    pub vx: Option<f64>,
    pub vz: Option<f64>,
    pub stance: Option<String>,
    pub face: Option<f64>,
    pub crawl: Option<&'static str>,
}
/// `M.hit({ point, hp, kind, why })`.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyHitIn {
    pub point: Option<[f64; 3]>,
    pub hp: f64,
    pub kind: &'static str,
    pub why: Option<String>,
}
/// `{ part, kia, wia }`.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyHit {
    pub part: Option<String>,
    pub kia: bool,
    pub wia: bool,
}
/// A Marine's body (marine.js `createMarine`): the state groundsim reads and writes, and its methods.
pub trait MarineBody: Debug {
    fn st(&self) -> &MarBody;
    fn st_mut(&mut self) -> &mut MarBody;
    /// `M.height()`
    fn height(&self) -> f64;
    /// `M.step(dt, c, env)` (its events are not used by groundsim)
    fn step(&mut self, dt: f64, c: &BodyCmd, env: &dyn Fn(f64, f64) -> f64);
    /// `M.segHit(ax, ay, az, bx, by, bz, pad)`
    fn seg_hit(&self, a: [f64; 3], b: [f64; 3], pad: f64) -> f64;
    /// `M.hit(h)`
    fn hit(&mut self, h: &BodyHitIn) -> BodyHit;
    /// `partAt(M, p)`
    fn part_at(&self, p: [f64; 3]) -> String;
    /// The body on the infantry port (super::infantry), when it is one.
    fn infantry(&self) -> Option<&super::infantry::InfantryBody> {
        None
    }
}

/// What groundsim reads (and the little it writes) of the Marine squad AI's intent for a man (`u.ai`).
#[derive(Clone, Debug, PartialEq)]
pub struct MarAi {
    pub mv: Option<[f64; 2]>,
    pub pace: String,
    pub pace_v: Option<f64>,
    pub stance: String,
    pub face: Option<f64>,
    pub aim: Option<[f64; 3]>,
    pub aim_id: Option<KnowId>,
    pub fire: Option<String>,
    /// `!!a.law`
    pub law: bool,
    /// `!!a.frag` (groundsim clears it when the grenade is thrown)
    pub frag: bool,
    pub supp: f64,
    pub state: String,
}
/// A casualty's care record as the ground war reads and writes it (`u.cas`: held by someone, carried by whom; casevac's
/// call to the Huey or the Sea Knight, and the walking wounded's walk to the collection point).
#[derive(Clone, Debug, PartialEq)]
pub struct Cas {
    pub held: bool,
    pub carry: Option<u64>,
    /// `c.toHuey`: where to walk or be carried to (false / undefined: None)
    pub to_huey: Option<[f64; 2]>,
    /// `!!c.walkCCP`
    pub walk_ccp: bool,
}
/// A casualty crawling (or walking wounded) to cover (`u.crawl`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crawl {
    pub vx: f64,
    pub vz: f64,
    pub walk: bool,
}
/// An M67 drill in progress (`u.thr`).
#[derive(Clone, Debug, PartialEq)]
pub struct Thr {
    pub phase: String,
    pub p: f64,
    pub gone: bool,
}
/// What groundsim reads and writes of a rich Marine (richmarine.js: the rifleman `S`, the medical sim `M`).
#[derive(Clone, Debug, PartialEq)]
pub struct RichView {
    pub pos: [f64; 3],
    pub vel: [f64; 2],
    pub yaw: f64,
    pub aim_yaw: f64,
    pub w_yaw: f64,
    pub cam_yaw: f64,
    pub speed: f64,
    pub stance: String,
    pub stance_from: String,
    pub stance_to: String,
    pub stance_t: f64,
    pub gait_phase: f64,
    /// `M.dead`
    pub dead: bool,
    /// `M.cause`
    pub cause: Option<String>,
    /// `M.ko`
    pub ko: f64,
    /// `RM.medAcc` (groundsim keeps it for a man far away)
    pub med_acc: f64,
    /// `RM.inv` (an inventory handle)
    pub inv: u64,
}
/// `_want`: what the squad AI wants of a rich Marine's trigger finger.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub fire: Option<String>,
    pub aim: Option<[f64; 3]>,
    pub supp: f64,
    pub gap: f64,
    pub burst_s: f64,
    pub pause: f64,
    pub crawl: Option<Crawl>,
}
/// A round a rich Marine fired (`{ x, y, z, dir, v, weapon }`).
#[derive(Clone, Debug, PartialEq)]
pub struct RichShot {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dir: [f64; 3],
    pub v: f64,
    pub weapon: Option<String>,
}
/// A medical hit-info (`{ kind, part, dmg, pen, bleed, dir, victimYaw, source, rangeM }`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RichHit {
    pub kind: String,
    pub part: Option<String>,
    pub dmg: f64,
    pub pen: Option<f64>,
    pub bleed: Option<f64>,
    pub dir: Option<[f64; 3]>,
    pub victim_yaw: Option<f64>,
    pub source: Option<String>,
    pub range_m: Option<f64>,
}
/// A near Marine on the real rifleman and medical sims (richmarine.js `createRichMarine`).
pub trait RichMarine: Debug {
    fn st(&self) -> &RichView;
    fn st_mut(&mut self) -> &mut RichView;
    /// `RM.place(x, z, yaw, env)`
    fn place(&mut self, x: f64, z: f64, yaw: f64, body: &MarBody, env: &dyn Fn(f64, f64) -> f64);
    /// `RM.step(dt, a, env, steer, want)` -> the shots
    fn step(
        &mut self,
        dt: f64,
        a: &MarAi,
        env: &dyn Fn(f64, f64) -> f64,
        steer: [f64; 2],
        want: &Want,
    ) -> Vec<RichShot>;
    /// `RM.hit(h)`
    fn hit(&mut self, h: &RichHit);
    /// `RM.M.hit(h, [])` (a wound carried over from the cheap model)
    fn med_hit(&mut self, h: &RichHit);
    /// `RM.medStep(dt)`
    fn med_step(&mut self, dt: f64);
    /// `RM.state()`: 'ok' | 'down' | 'dead'
    fn state(&mut self) -> String;
    /// `RM.roundsLeft()`
    fn rounds_left(&mut self) -> f64;
    /// `RM.M.bleedRate()` (casevac.js: the wounded near the player)
    fn bleed_rate(&mut self) -> f64;
    /// `RM.M.pain()`
    fn pain(&mut self) -> f64;
    /// The man on the infantry port, when he is one (super::marines::InfantryRich: ngc-infantry's rich Marine, his
    /// whole rifleman, soldier and medical state), read-only, for a program that draws him: `RichView` has his
    /// place and stance but not his pose, his weapon's action or his aim. The guard must be dropped before the
    /// war is stepped again.
    fn infantry(&self) -> Option<std::cell::Ref<'_, ngc_infantry::richmarine::RichMarine>> {
        None
    }
}

/// A sound for the Marine AI (`{ x, y, z, loud, side, kind, src }`).
pub type MarSound = Sound;
/// A battle's Marine squad AI (marineai.js `createMarineAI(M.world, { seed })`). It writes the members' [`MarAi`]
/// (`GsUnit::mar.ai`) and may claim cover spots on the world.
pub trait MarineAi: Debug {
    fn add_squad(&mut self, id: &str, side: u8, members: &[u64], order: &Order, units: &mut [GsUnit]);
    /// `AI.addMember(id, m)`: a man joins a squad in the field (the rest of a stick off the ramp)
    fn add_member(&mut self, id: &str, m: u64, units: &mut [GsUnit]);
    fn order(&mut self, id: &str, order: &Order, units: &mut [GsUnit]);
    fn hear(&mut self, s: &MarSound);
    fn near_miss(&mut self, id: u64, k: f64, units: &mut [GsUnit]);
    fn casualty(&mut self, id: u64, kind: &str, units: &mut [GsUnit]);
    fn update(&mut self, dt: f64, targets: &[GsTarget], units: &mut [GsUnit], world: &World);
    fn steer_vel(&mut self, id: u64, speed: f64, units: &[GsUnit], world: &World) -> [f64; 2];
    /// A man leaves `GS.units` (evacuated, or his body taken away): the AI keeps the object as he last was; `squad`:
    /// the host also takes him out of that squad (`S.members.splice(S.members.indexOf(u), 1)`, evacuate)
    fn unit_gone(&mut self, u: &GsUnit, squad: Option<&str>);
    /// The AI on the infantry port, when it is one (super::infantry::InfantryAi: the tests load and read its state).
    fn infantry(&self) -> Option<&super::infantry::InfantryAi> {
        None
    }
    fn infantry_mut(&mut self) -> Option<&mut super::infantry::InfantryAi> {
        None
    }
}

/// What field care calls back into (groundsim's closures given to `createFieldCare`).
pub trait CareHost {
    /// `kill(u, why)`
    fn kill(&mut self, id: u64, why: &str);
    /// `rtd(u, k)`: back into the fight
    fn rtd(&mut self, id: u64, k: f64) -> bool;
    /// `drag(u, x, z, yaw)`
    fn drag(&mut self, id: u64, x: f64, z: f64, yaw: f64);
    /// `carry(u, m, from)`
    fn carry(&mut self, id: u64, m: Option<u64>, from: Option<u64>);
    /// `ev(e, props)`
    fn ev(&mut self, e: &'static str, f: Vec<(&'static str, Ev)>);
    /// `kitOf(u)`
    fn kit_of(&mut self, id: u64) -> u64;
    /// `patients(B)` (the host's: the player as a patient)
    fn patients(&mut self, island: u64);
    /// groundsim's generator (field care draws from it)
    fn rng(&mut self) -> &mut Mulberry32;
    fn units_mut(&mut self) -> &mut Vec<GsUnit>;
    /// The battle's Marine AI on the infantry port (field care reads and writes its squads and the men's intent)
    fn marine_ai(&mut self, b: usize) -> Option<&mut super::infantry::InfantryAi>;
    /// `B.I.pad`
    fn island_pad(&self, b: usize) -> [f64; 2];
    /// `hAt(x, z)`
    fn h_at(&self, x: f64, z: f64) -> f64;
    /// `worldAt(x, z)`: the ready battle map's query there, given to `f` (false, and `f` not called, where there is none)
    fn world_at(&self, x: f64, z: f64, f: &mut dyn FnMut(&World)) -> bool;
}
/// Casualty care (fieldcare.js `createFieldCare`).
pub trait FieldCare: Debug {
    /// `FC.step(B, dt)`
    fn step(&mut self, battle: usize, island: u64, dt: f64, gs: &mut dyn CareHost);
    /// (the tests read the infantry port's state through it)
    fn as_any(&self) -> &dyn std::any::Any;
}

/// The Marines' factory and their pure functions and tables.
pub trait MarineHost: Debug {
    /// `createMarine({ id, role, x, z, yaw, env, seed })`
    fn body(
        &mut self,
        id: u64,
        role: &str,
        x: f64,
        z: f64,
        yaw: f64,
        seed: Option<f64>,
        env: &dyn Fn(f64, f64) -> f64,
    ) -> Box<dyn MarineBody>;
    /// `createMarineAI(M.world, { seed })` for the island
    fn ai(&mut self, island: u64, seed: f64) -> Box<dyn MarineAi>;
    /// `createRichMarine(u, { inventory })`
    fn rich(&mut self, u: &GsUnit, inv: u64) -> Box<dyn RichMarine>;
    /// `createFieldCare({ ... })`
    fn field_care(&mut self) -> Box<dyn FieldCare>;
    /// `fragmentHits(preset, dist, R, { prone })`
    fn fragment_hits(&mut self, preset: &str, dist: f64, r: &mut Mulberry32, prone: bool) -> Vec<RichHit>;
    /// `INV.loadout(kit)`: an inventory handle
    fn loadout(&mut self, kit: &str) -> u64;
    /// `drillAt(t, thr)`: false when the drill is over (else `thr`'s phase and progress)
    fn drill_at(&mut self, t: f64, thr: &mut Thr) -> bool;
    /// `ROLE_KIT[role]`
    fn role_kit(&self, role: &str) -> Option<String>;
    /// `MAR_T.SPEED[pace]`
    fn pace_speed(&self, pace: &str) -> Option<f64>;
    /// `AI_RELEASE_T`
    fn release_t(&self) -> f64;
    /// `AI_DRILL`'s cook time (`AI_COOK_S`)
    fn cook_s(&self) -> f64;
}

/// A target as groundsim lists it (`targetsFor`): Marines' and machines' and the host's.
#[derive(Clone, Debug, PartialEq)]
pub struct GsTarget {
    pub id: KnowId,
    pub side: u8,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: Option<f64>,
    pub vz: Option<f64>,
    pub h: f64,
    pub alive: bool,
    pub firing: Option<f64>,
    pub cover: Option<f64>,
}
impl GsTarget {
    /// As the RUNAWAY squad AI reads it (`t.vx || 0`, `t.cover || 0`).
    pub fn rw(&self) -> Target {
        Target {
            id: self.id.clone(),
            side: self.side,
            kind: TKind::parse(&self.kind),
            x: self.x,
            y: self.y,
            z: self.z,
            vx: or(self.vx.unwrap_or(0.0), 0.0),
            vz: or(self.vz.unwrap_or(0.0), 0.0),
            h: self.h,
            alive: self.alive,
            firing: self.firing,
            cover: or(self.cover.unwrap_or(0.0), 0.0),
        }
    }
}

/// The outside world (groundwar.js's hooks): `targetsFor`, `extSeg` (with its `apply`), `extBlast`, `patients`.
pub trait GsHooks {
    fn has_targets_for(&self) -> bool {
        false
    }
    fn targets_for(&mut self, _island: u64, _side: u8) -> Vec<GsTarget> {
        Vec::new()
    }
    fn has_ext_seg(&self) -> bool {
        false
    }
    /// `extSeg(p, ax, ay, az, bx, by, bz)`: the entry t of a hit on the outside world (`isle`: the island whose map
    /// holds the segment's middle, `GS.maps.at`, which the JS's hook asks for itself)
    fn ext_seg(&mut self, _p: &GsProj, _a: [f64; 3], _b: [f64; 3], _isle: Option<usize>) -> Option<f64> {
        None
    }
    /// the last `extSeg` answer's `apply(x, y, z)`
    fn ext_apply(&mut self, _x: f64, _y: f64, _z: f64) {}
    fn has_ext_blast(&self) -> bool {
        false
    }
    fn ext_blast(&mut self, _x: f64, _y: f64, _z: f64, _r: f64, _power: f64, _side: u8) {}
    fn has_patients(&self) -> bool {
        false
    }
    fn patients(&mut self, _island: u64) {}
}
/// No hooks (`hooks: {}`).
#[derive(Debug, Default)]
pub struct NoHooks;
impl GsHooks for NoHooks {}

// ------------------------------------------------------------------------------------------------- units
/// An island as groundsim reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GsIsland {
    pub id: u64,
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub pad: [f64; 2],
    pub cave: bool,
}

/// A machine's sim.
pub enum GsSim {
    Strider(Box<Strider>),
    Hover(Box<HoverTank>),
    /// a seized MBT on the placeholder drive
    Mbt(Box<Mbt<PlaceholderDrive>>),
    /// a seized MBT on trackfm (mbttrack.js's drive)
    MbtTrack(Box<Mbt<TrackDrive>>),
}
impl Debug for GsSim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GsSim::Strider(s) => s.fmt(f),
            GsSim::Hover(s) => s.fmt(f),
            GsSim::Mbt(s) => s.fmt(f),
            GsSim::MbtTrack(s) => write!(f, "MbtTrack({} at {:?})", s.id, s.drive.p),
        }
    }
}

/// The unit kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GsKind {
    Strider,
    Hovertank,
    Mbt,
    Marine,
}
impl GsKind {
    pub fn name(self) -> &'static str {
        match self {
            GsKind::Strider => "strider",
            GsKind::Hovertank => "hovertank",
            GsKind::Mbt => "mbt",
            GsKind::Marine => "marine",
        }
    }
    pub fn parse(s: &str) -> GsKind {
        match s {
            "strider" => GsKind::Strider,
            "hovertank" => GsKind::Hovertank,
            "mbt" => GsKind::Mbt,
            _ => GsKind::Marine,
        }
    }
    fn unit_kind(self) -> UnitKind {
        match self {
            GsKind::Hovertank => UnitKind::Hovertank,
            GsKind::Mbt => UnitKind::Mbt,
            _ => UnitKind::Strider,
        }
    }
    /// `HEIGHT[kind]`
    fn height(self) -> f64 {
        match self {
            GsKind::Strider => 2.1,
            GsKind::Hovertank => 2.6,
            GsKind::Mbt => 2.4,
            GsKind::Marine => 1.8,
        }
    }
    /// `RAD[kind]`
    fn rad(self) -> f64 {
        match self {
            GsKind::Marine => 1.2,
            GsKind::Strider => 1.4,
            GsKind::Hovertank => 5.0,
            GsKind::Mbt => 5.5,
        }
    }
}

/// A machine's own part of a unit.
#[derive(Debug)]
pub struct RwPart {
    pub mbt_type: Option<&'static str>,
    pub eye: f64,
    pub gun: Option<f64>,
    pub vehicle: bool,
    /// `u.weaponName` ('' for the vehicles)
    pub weapon_name: &'static str,
    pub weapon: Weapon,
    pub mag: f64,
    pub coax: Option<Cadence>,
    pub head_yaw: Option<f64>,
    pub blind: bool,
    pub prone: bool,
    /// `u._stum`
    pub stum: bool,
    pub shut_t: Option<f64>,
    pub shutdown: bool,
    pub sim: GsSim,
}
/// A Marine's own part of a unit.
#[derive(Debug)]
pub struct MarPart {
    pub role: String,
    pub able: bool,
    pub laws: f64,
    pub gl: f64,
    pub frags: f64,
    pub burst: f64,
    pub law_t: f64,
    pub law_aim: Option<f64>,
    pub seed: f64,
    pub name: Option<String>,
    pub want_law: bool,
    pub last_fire: Option<String>,
    pub thr_t: Option<f64>,
    pub thr: Option<Thr>,
    pub thr_aim: Option<[f64; 3]>,
    pub kit: Option<u64>,
    pub rich_on: bool,
    pub rich_prev: Option<String>,
    pub last_part: Option<String>,
    pub evac: bool,
    pub body: Box<dyn MarineBody>,
    pub ai: Option<MarAi>,
    pub cas: Option<Cas>,
    pub crawl: Option<Crawl>,
    pub rich: Option<Box<dyn RichMarine>>,
}

/// A unit on its way over the sea (`u.transit`).
#[derive(Clone, Debug, PartialEq)]
pub struct Transit {
    pub route: Vec<[f64; 2]>,
    pub i: usize,
    /// the battle it joins
    pub b: usize,
    pub order: Option<Order>,
}

/// A ground-war unit (the adapter both AIs read).
#[derive(Debug)]
pub struct GsUnit {
    pub id: u64,
    pub side: u8,
    pub kind: GsKind,
    pub alive: bool,
    pub up: bool,
    pub cd: f64,
    pub rl: f64,
    pub fired_t: f64,
    pub dead_t: f64,
    pub vx: f64,
    pub vz: f64,
    pub lite: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub h: f64,
    pub hp: f64,
    pub tag: Option<String>,
    /// `u.B` (a battle's index)
    pub b: Option<usize>,
    /// `u.squad.id`
    pub squad: Option<String>,
    pub dead: bool,
    pub transit: Option<Transit>,
    pub rw: Option<RwPart>,
    pub mar: Option<MarPart>,
}
impl GsUnit {
    pub fn rw(&self) -> &RwPart {
        self.rw.as_ref().unwrap()
    }
    pub fn rw_mut(&mut self) -> &mut RwPart {
        self.rw.as_mut().unwrap()
    }
    pub fn mar(&self) -> &MarPart {
        self.mar.as_ref().unwrap()
    }
    pub fn mar_mut(&mut self) -> &mut MarPart {
        self.mar.as_mut().unwrap()
    }
    /// What the RUNAWAY squad AI reads of a machine.
    pub fn view(&self) -> Unit {
        let r = self.rw();
        Unit {
            id: self.id,
            kind: self.kind.unit_kind(),
            x: self.x,
            y: self.y,
            z: self.z,
            yaw: self.yaw,
            head_yaw: r.head_yaw,
            eye: r.eye,
            gun: r.gun,
            alive: self.alive,
            up: self.up,
            prone: r.prone,
            blind: r.blind,
            hp: self.hp,
            weapon: r.weapon,
            vehicle: r.vehicle,
        }
    }
}

/// A battle (one per island).
#[derive(Debug)]
pub struct Battle {
    /// the island (an index into [`GroundSim::islands`] and the maps)
    pub isle: usize,
    pub rw: SquadAi,
    pub mar: Box<dyn MarineAi>,
    pub units: Vec<u64>,
    pub near: bool,
    pub acc: f64,
    pub lod_n: Option<usize>,
    pub sq: u64,
    /// RUNAWAY squad members no longer in `GS.units` (removed dead): the squad AI still reads their last state
    pub ghosts: Vec<Unit>,
}

/// A round in flight.
#[derive(Clone, Debug, PartialEq)]
pub struct GsProj {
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
    pub gl: bool,
    pub big: bool,
    pub b: Option<usize>,
    pub near: Option<Vec<u64>>,
    pub fuse: f64,
    pub frag: bool,
    pub rest: bool,
}

/// `GS.stats` (`[side 1, side 2]` where the JS keys by side).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GsStats {
    pub shots: [f64; 2],
    pub hits: [f64; 2],
    pub rich_shots: f64,
    pub war_hits: [f64; 2],
    pub kills: [f64; 2],
    pub kia: f64,
    pub wia: f64,
    pub rtd: f64,
    pub dow: f64,
    pub evac: f64,
    pub frags: Option<f64>,
    pub frags_dropped: Option<f64>,
}

/// `o.rich`: the rich Marines' radius and cap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RichOpt {
    pub r: f64,
    pub max: Option<f64>,
}

/// `shoot`'s options.
#[derive(Clone, Copy, Debug, Default)]
struct ShootOpt {
    lob: bool,
    life: Option<f64>,
    loud: Option<f64>,
    fuse: Option<f64>,
}

/// A segment hit by the war's rounds (`{ t, unit, x, y, z }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegHit {
    pub t: f64,
    pub unit: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}
/// `applyHit`'s answer (`{ part, pen, kia }`; `None`s are the JS's undefined).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HitRes {
    pub part: Option<String>,
    /// a STRIDER's or a Marine's part (or null) is reported; a vehicle that was dead answers neither part nor pen
    pub has_part: bool,
    pub pen: Option<bool>,
    pub kia: Option<bool>,
}

// ------------------------------------------------------------------------------------------------- the ground
/// `hAt(x, z)`: the island's baked grid where there is one, the live terrain elsewhere.
pub fn h_at(maps: &IslandMaps, t: &dyn Fn(f64, f64) -> f64, x: f64, z: f64) -> f64 {
    match maps.at(x, z) {
        Some(k) if maps.has(k) => maps.map(k).unwrap().height(t, x, z),
        _ => t(x, z),
    }
}
/// `envLand`
struct Land<'a> {
    maps: &'a IslandMaps,
    t: &'a dyn Fn(f64, f64) -> f64,
}
impl Ground for Land<'_> {
    fn height(&self, x: f64, z: f64) -> f64 {
        h_at(self.maps, self.t, x, z)
    }
}
/// `envHover`: rides over the sea
struct HoverEnv<'a> {
    maps: &'a IslandMaps,
    t: &'a dyn Fn(f64, f64) -> f64,
}
impl Ground for HoverEnv<'_> {
    fn height(&self, x: f64, z: f64) -> f64 {
        max(h_at(self.maps, self.t, x, z), 0.0)
    }
}
/// `armorEnv`: height, the soil (an island's pad apron is concrete), the water level.
struct Armor<'a> {
    maps: &'a IslandMaps,
    isles: &'a [GsIsland],
    t: &'a dyn Fn(f64, f64) -> f64,
}
impl Armor<'_> {
    fn on_apron(&self, x: f64, z: f64) -> bool {
        let Some(k) = self.maps.at(x, z) else { return false };
        let i = &self.isles[k];
        hypot2(x - i.pad[0], z - i.pad[1]) < (if i.cave { 20.0 } else { 26.0 })
    }
    fn h(&self, x: f64, z: f64) -> f64 {
        h_at(self.maps, self.t, x, z)
    }
}
impl Ground for Armor<'_> {
    fn height(&self, x: f64, z: f64) -> f64 {
        self.h(x, z)
    }
}
impl TrackEnv for Armor<'_> {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        self.h(x, z)
    }
    fn surface(&mut self, x: f64, z: f64) -> usize {
        if self.on_apron(x, z) {
            return soil_of_name("paved");
        }
        let h = self.h(x, z);
        if h < 1.2 {
            return soil_of_name("sand");
        }
        let e = 1.0;
        let s = hypot2(self.h(x + e, z) - self.h(x - e, z), self.h(x, z + e) - self.h(x, z - e)) / 2.0;
        soil_of_name(if s > 0.7 {
            "rock"
        } else if sin(x * 0.05) * cos(z * 0.047) > 0.3 {
            "dirt"
        } else {
            "grass"
        })
    }
    fn has_water(&self) -> bool {
        true
    }
    fn water(&mut self, x: f64, z: f64) -> Option<f64> {
        Some(if self.h(x, z) < 0.0 { 0.0 } else { f64::NEG_INFINITY })
    }
}

/// `segCyl` (marine.js's: the first t of a segment inside a vertical cylinder, the height band inside the chord).
#[allow(clippy::too_many_arguments)]
pub fn seg_cyl(a: [f64; 3], b: [f64; 3], cx: f64, cz: f64, r: f64, y0: f64, y1: f64) -> f64 {
    let (ax, ay, az) = (a[0], a[1], a[2]);
    let (bx, by, bz) = (b[0], b[1], b[2]);
    let (dx, dz, fx, fz) = (bx - ax, bz - az, ax - cx, az - cz);
    let aa = dx * dx + dz * dz;
    let bb = 2.0 * (fx * dx + fz * dz);
    let c = fx * fx + fz * fz - r * r;
    let (mut t0, mut t1);
    if aa < 1e-9 {
        if c > 0.0 {
            return -1.0;
        }
        t0 = 0.0;
        t1 = 1.0;
    } else {
        let d = bb * bb - 4.0 * aa * c;
        if d < 0.0 {
            return -1.0;
        }
        let s = d.sqrt();
        t0 = (-bb - s) / (2.0 * aa);
        t1 = (-bb + s) / (2.0 * aa);
    }
    t0 = max(0.0, t0);
    t1 = min(1.0, t1);
    if t0 > t1 {
        return -1.0;
    }
    let ya = ay + (by - ay) * t0;
    let yb = ay + (by - ay) * t1;
    if ya >= y0 && ya <= y1 {
        return t0;
    }
    if (ya < y0 && yb < y0) || (ya > y1 && yb > y1) {
        return -1.0;
    }
    let yt = if ya < y0 { y0 } else { y1 };
    let t = t0 + (t1 - t0) * (yt - ya) / or(yb - ya, 1e-9);
    if t >= t0 && t <= t1 { t } else { -1.0 }
}
/// A RUNAWAY machine's body as [`GroundSim::unit_t`] tests it, as plain data (`Copy + Send`): what a program needs to
/// test a round against a machine between the war's steps, on another thread ([`GroundSim::hit_shape`]). The
/// numbers are those `unitT` computes before the pad is added; [`HitShape::seg_t`] adds the pad in the same order, so
/// its answer is `unit_t`'s bit for bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitShape {
    /// A strider standing (or on the light path): its legs (`0.17` m, up to 1.15 m) and its body (`0.3` m, from 1.15
    /// m to its height) at `(x, z)`, from the unit's `y`.
    StriderUp { x: f64, z: f64, y: f64 },
    /// A strider down: one cylinder of 0.9 m, from 0.2 m below `y` to 0.8 m above.
    StriderDown { x: f64, z: f64, y: f64 },
    /// A hover tank or an MBT: a box turned by `yaw` (half sizes `h`, centre `c`).
    Box { c: [f64; 3], yaw: f64, h: [f64; 3] },
}
impl HitShape {
    /// `unitT`'s answer: the entry t along a -> b, or -1.
    pub fn seg_t(&self, a: [f64; 3], b: [f64; 3], pad: f64) -> f64 {
        match *self {
            HitShape::StriderUp { x, z, y } => {
                let t1 = seg_cyl(a, b, x, z, 0.3 + pad, y + 1.15, y + strider::spec::H + pad);
                let t2 = seg_cyl(a, b, x, z, 0.17 + pad, y, y + 1.15);
                if t1 < 0.0 {
                    t2
                } else if t2 < 0.0 {
                    t1
                } else {
                    min(t1, t2)
                }
            }
            HitShape::StriderDown { x, z, y } => seg_cyl(a, b, x, z, 0.9 + pad, y - 0.2, y + 0.8),
            HitShape::Box { c, yaw, h } => seg_box(a, b, c[0], c[1], c[2], yaw, h[0] + pad, h[1] + pad, h[2] + pad),
        }
    }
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
/// `cadence(st, w, dt, want)`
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

fn n(x: f64) -> Ev {
    Ev::N(x)
}
fn s(x: &str) -> Ev {
    Ev::S(x.into())
}
fn os(x: &Option<String>) -> Ev {
    x.as_ref().map_or(Ev::Null, |v| Ev::S(v.clone()))
}

// ------------------------------------------------------------------------------------------------- the ground war
/// `createGroundSim({ terrainH, islands, seed, hooks, rich, care, full })`.
#[derive(Debug)]
pub struct GroundSim {
    pub islands: Vec<GsIsland>,
    pub maps: IslandMaps,
    pub battles: Vec<Battle>,
    pub units: Vec<GsUnit>,
    pub proj: Vec<GsProj>,
    pub events: Vec<SbEvent>,
    pub time: f64,
    pub next_id: u64,
    pub stats: GsStats,
    pub cam: [f64; 3],
    pub peace: bool,
    /// `GS.peaceMar` (groundwar.js sets it)
    pub peace_mar: bool,
    pub rich_opt: Option<RichOpt>,
    /// `GS.richCost.steps` (its `ms` is wall clock: not kept)
    pub rich_steps: f64,
    pub r: Mulberry32,
    pub full: bool,
    pub care: bool,
    pub host: Box<dyn MarineHost>,
    pub fc: Option<Box<dyn FieldCare>>,
    terrain: TerrainFn,
}

/// The terrain function a ground war reads (main.js's `terrainH`).
#[derive(Clone)]
pub struct TerrainFn(pub Rc<dyn Fn(f64, f64) -> f64>);
impl Debug for TerrainFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("terrainH")
    }
}

impl GroundSim {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        terrain: Rc<dyn Fn(f64, f64) -> f64>,
        islands: Vec<GsIsland>,
        seed: f64,
        mut host: Box<dyn MarineHost>,
        rich: Option<RichOpt>,
        care: bool,
        full: bool,
    ) -> GroundSim {
        let maps = IslandMaps::new(islands.iter().map(|i| Isle { x: i.x, z: i.z, r: i.r }).collect(), None, None);
        let fc = if care { Some(host.field_care()) } else { None };
        GroundSim {
            islands,
            maps,
            battles: Vec::new(),
            units: Vec::new(),
            proj: Vec::new(),
            events: Vec::new(),
            time: 0.0,
            next_id: 1,
            stats: GsStats::default(),
            cam: [0.0; 3],
            peace: false,
            peace_mar: false,
            rich_opt: rich,
            rich_steps: 0.0,
            r: rng(seed),
            full,
            care,
            host,
            fc,
            terrain: TerrainFn(terrain),
        }
    }
    pub fn terrain(&self) -> Rc<dyn Fn(f64, f64) -> f64> {
        self.terrain.0.clone()
    }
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
    /// The unit's index in `GS.units`.
    pub fn ix(&self, id: u64) -> Option<usize> {
        self.units.iter().position(|u| u.id == id)
    }
    fn isle_ev(&self, b: Option<usize>) -> Ev {
        b.map_or(Ev::Null, |b| n(self.islands[self.battles[b].isle].id as f64))
    }
    /// `hAt(x, z)`
    pub fn h_at(&self, x: f64, z: f64) -> f64 {
        h_at(&self.maps, &*self.terrain.0, x, z)
    }
    fn with_world<R>(&self, isle: usize, f: impl FnOnce(&World) -> R) -> R {
        self.maps.map(isle).unwrap().with_world(&*self.terrain.0, f)
    }

    /// `GS.place(u, x, z, yaw, y)`: move a man (both models).
    pub fn place(&mut self, id: u64, x: f64, z: f64, yaw: Option<f64>, y: Option<f64>) {
        let k = self.ix(id).unwrap();
        let yy = y.unwrap_or_else(|| self.h_at(x, z));
        let m = self.units[k].mar_mut();
        {
            let b = m.body.st_mut();
            b.x = x;
            b.z = z;
            b.y = yy;
            if let Some(yaw) = yaw {
                b.yaw = yaw;
            }
            b.vx = 0.0;
            b.vz = 0.0;
        }
        if let Some(r) = m.rich.as_mut() {
            let s = r.st_mut();
            s.pos[0] = x;
            s.pos[2] = z;
            s.pos[1] = yy;
            s.vel = [0.0, 0.0];
            if let Some(yaw) = yaw {
                s.yaw = yaw;
                s.aim_yaw = yaw;
                s.w_yaw = yaw;
                s.cam_yaw = yaw;
            }
        }
        self.sync(k);
    }

    // --------------------------------------------------------------------------------------------- battles
    /// `GS.battle(I)`: the island's battle (made with its map and both AIs if there is none).
    pub fn battle(&mut self, isle: usize) -> usize {
        if let Some(b) = self.battles.iter().position(|b| b.isle == isle) {
            return b;
        }
        self.maps.get(isle);
        let id = self.islands[isle].id;
        let mar = self.host.ai(id, 1980.0 + id as f64);
        self.battles.push(Battle {
            isle,
            rw: SquadAi::new(7.0 + id as f64),
            mar,
            units: Vec::new(),
            near: true,
            acc: 0.0,
            lod_n: None,
            sq: 0,
            ghosts: Vec::new(),
        });
        self.battles.len() - 1
    }
    fn in_battle(&mut self, b: Option<usize>, k: usize) {
        self.units[k].b = b;
        let id = self.units[k].id;
        if let Some(b) = b
            && !self.battles[b].units.contains(&id)
        {
            self.battles[b].units.push(id);
        }
    }

    // --------------------------------------------------------------------------------------------- units
    #[allow(clippy::too_many_arguments)]
    fn unit(
        &mut self,
        side: u8,
        kind: GsKind,
        h: f64,
        tag: Option<String>,
        rw: Option<RwPart>,
        mar: Option<MarPart>,
    ) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let cd = self.rnd() * 1.5;
        self.units.push(GsUnit {
            id,
            side,
            kind,
            alive: true,
            up: true,
            cd,
            rl: 0.0,
            fired_t: 99.0,
            dead_t: 0.0,
            vx: 0.0,
            vz: 0.0,
            lite: false,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw: 0.0,
            h,
            hp: 0.0,
            tag,
            b: None,
            squad: None,
            dead: false,
            transit: None,
            rw,
            mar,
        });
        self.units.len() - 1
    }
    fn rw_part(
        sim: GsSim,
        eye: f64,
        gun: Option<f64>,
        vehicle: bool,
        wn: &'static str,
        weapon: Weapon,
        mag: f64,
    ) -> RwPart {
        RwPart {
            mbt_type: None,
            eye,
            gun,
            vehicle,
            weapon_name: wn,
            weapon,
            mag,
            coax: None,
            head_yaw: None,
            blind: false,
            prone: false,
            stum: false,
            shut_t: None,
            shutdown: false,
            sim,
        }
    }
    /// `GS.addStrider(B, x, z, yaw, { weapon, tag })`: the unit's id.
    pub fn add_strider(&mut self, b: Option<usize>, x: f64, z: f64, yaw: f64, coil: bool, tag: Option<String>) -> u64 {
        let mut s = Strider::new(self.next_id);
        s.place(x, z, yaw, &Land { maps: &self.maps, t: &*self.terrain.0 });
        let wn = if coil { "coil" } else { "xm7" };
        let w = wpn(wn);
        let part = Self::rw_part(
            GsSim::Strider(Box::new(s)),
            1.95,
            None,
            false,
            wn,
            Weapon { range: w.range, anti_armor: false, rpm: w.rpm },
            w.mag,
        );
        let k = self.unit(2, GsKind::Strider, 2.1, tag, Some(part), None);
        self.sync(k);
        self.in_battle(b, k);
        self.units[k].id
    }
    /// `GS.addHover(B, x, z, yaw, { tag })`.
    pub fn add_hover(&mut self, b: Option<usize>, x: f64, z: f64, yaw: f64, tag: Option<String>) -> u64 {
        let mut t = HoverTank::new(self.next_id);
        t.place(x, z, yaw, &HoverEnv { maps: &self.maps, t: &*self.terrain.0 });
        let mut part = Self::rw_part(
            GsSim::Hover(Box::new(t)),
            2.6,
            Some(1.6),
            true,
            "",
            Weapon { range: 900.0, anti_armor: true, rpm: 11.0 },
            1.0,
        );
        part.coax = Some(Cadence { mag: 60.0, cd: 0.0, rl: 0.0 });
        let k = self.unit(2, GsKind::Hovertank, 2.6, tag, Some(part), None);
        self.sync(k);
        self.in_battle(b, k);
        self.units[k].id
    }
    /// `GS.addMBT(type, B, x, z, yaw, { placeholder, tag })`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_mbt(
        &mut self,
        ty: &'static str,
        b: Option<usize>,
        x: f64,
        z: f64,
        yaw: f64,
        placeholder: bool,
        tag: Option<String>,
    ) -> u64 {
        let p = mbt_params(ty);
        let h = p.h;
        let id = self.next_id;
        let mut env = Armor { maps: &self.maps, isles: &self.islands, t: &*self.terrain.0 };
        let track = if placeholder { None } else { TrackDrive::new(&p, None) };
        let sim = match track {
            Some(d) => {
                let mut m = Mbt::new(p, d, id);
                m.place::<dyn TrackEnv>(x, z, yaw, &mut env as &mut dyn TrackEnv);
                GsSim::MbtTrack(Box::new(m))
            }
            None => {
                let mut m = Mbt::new(p.clone(), PlaceholderDrive::new(&p), id);
                m.place::<dyn Ground>(x, z, yaw, &mut env as &mut dyn Ground);
                GsSim::Mbt(Box::new(m))
            }
        };
        let mut part =
            Self::rw_part(sim, 2.6, Some(2.0), true, "", Weapon { range: 1200.0, anti_armor: true, rpm: 9.0 }, 1.0);
        part.mbt_type = Some(ty);
        part.coax = Some(Cadence { mag: 100.0, cd: 0.0, rl: 0.0 });
        let k = self.unit(2, GsKind::Mbt, h, tag, Some(part), None);
        self.sync(k);
        self.in_battle(b, k);
        self.units[k].id
    }
    /// `GS.addMarine(B, role, x, z, yaw, { seed, name })`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_marine(
        &mut self,
        b: Option<usize>,
        role: &str,
        x: f64,
        z: f64,
        yaw: f64,
        seed: Option<f64>,
        name: Option<String>,
    ) -> u64 {
        let t = self.terrain.0.clone();
        let maps = &self.maps;
        let env = |x: f64, z: f64| h_at(maps, &*t, x, z);
        let body = self.host.body(self.next_id, role, x, z, yaw, seed, &env);
        let st = body.st().clone();
        let part = MarPart {
            role: role.into(),
            able: true,
            laws: st.laws,
            gl: st.gl,
            frags: st.frags,
            burst: 0.0,
            law_t: 0.0,
            law_aim: None,
            seed: seed.unwrap_or(self.next_id as f64),
            name,
            want_law: false,
            last_fire: None,
            thr_t: None,
            thr: None,
            thr_aim: None,
            kit: None,
            rich_on: false,
            rich_prev: None,
            last_part: None,
            evac: false,
            body,
            ai: None,
            cas: None,
            crawl: None,
            rich: None,
        };
        let k = self.unit(1, GsKind::Marine, 1.8, None, None, Some(part));
        self.sync(k);
        self.in_battle(b, k);
        self.units[k].id
    }

    /// `sync(u)`: the adapter's fields from the sim (or the body).
    pub fn sync(&mut self, k: usize) {
        let hover_y = {
            let u = &self.units[k];
            match u.rw.as_ref().map(|r| &r.sim) {
                Some(GsSim::Hover(s)) => Some(max(self.h_at(s.p[0], s.p[2]), 0.0)),
                _ => None,
            }
        };
        let u = &mut self.units[k];
        if u.kind == GsKind::Marine {
            let m = u.mar.as_mut().unwrap();
            let h = m.body.height();
            let b = m.body.st();
            u.x = b.x;
            u.y = b.y;
            u.z = b.z;
            u.yaw = b.yaw;
            u.alive = b.alive;
            m.able = b.able;
            u.up = b.able;
            u.vx = b.vx;
            u.vz = b.vz;
            u.h = h;
            m.laws = b.laws;
            m.gl = b.gl;
            m.frags = b.frags;
            u.hp = b.tot();
            return;
        }
        let lite = u.lite;
        let r = u.rw.as_mut().unwrap();
        match &r.sim {
            GsSim::Strider(s) => {
                if lite {
                    u.alive = s.alive;
                    return;
                }
                u.x = s.c[0];
                u.z = s.c[2];
                u.y = s.pos()[1];
                u.yaw = s.yaw;
                r.head_yaw = Some(s.head_yaw);
                u.alive = s.alive;
                u.up = s.up();
                r.blind = s.blind;
                r.prone = s.alive && s.mode == strider::Mode::Disabled;
                r.gun = Some(s.muzzle()[1] - u.y);
                u.hp = max(0.0, s.hp[strider::THORAX] / strider::HP[strider::THORAX]);
                u.vx = s.v[0];
                u.vz = s.v[2];
            }
            GsSim::Hover(s) => {
                u.x = s.p[0];
                u.z = s.p[2];
                u.y = hover_y.unwrap();
                u.yaw = s.yaw();
                u.alive = s.alive;
                u.up = s.alive;
                u.hp = max(0.0, s.hp.hull / ht::spec::HP_HULL);
                u.vx = s.v[0];
                u.vz = s.v[2];
            }
            GsSim::Mbt(s) => {
                let d = &s.drive;
                u.x = d.p[0];
                u.z = d.p[2];
                u.y = d.p[1];
                u.yaw = d.yaw;
                u.alive = s.alive;
                u.up = s.alive;
                u.hp = max(0.0, s.hp.hull / s.params.hp.hull);
                u.vx = -sin(d.yaw) * d.speed;
                u.vz = -cos(d.yaw) * d.speed;
            }
            GsSim::MbtTrack(s) => {
                let d = &s.drive;
                u.x = d.p[0];
                u.z = d.p[2];
                u.y = d.p[1];
                u.yaw = d.yaw;
                u.alive = s.alive;
                u.up = s.alive;
                u.hp = max(0.0, s.hp.hull / s.params.hp.hull);
                u.vx = -sin(d.yaw) * d.speed;
                u.vz = -cos(d.yaw) * d.speed;
            }
        }
    }

    // --------------------------------------------------------------------------------------------- squads
    /// `GS.squadRW(B, members, order)`: the squad's id.
    pub fn squad_rw(&mut self, b: usize, members: &[u64], order: Order) -> String {
        self.battles[b].sq += 1;
        let id = format!("R{}-{}", self.islands[self.battles[b].isle].id, self.battles[b].sq);
        self.battles[b].rw.add_squad(&id, 2, members, Some(order));
        for m in members {
            if let Some(k) = self.ix(*m) {
                self.units[k].squad = Some(id.clone());
            }
        }
        id
    }
    /// `GS.squadMarines(B, members, order)`.
    pub fn squad_marines(&mut self, b: usize, members: &[u64], order: Order) -> String {
        self.battles[b].sq += 1;
        let id = format!("M{}-{}", self.islands[self.battles[b].isle].id, self.battles[b].sq);
        let GroundSim { battles, units, .. } = self;
        battles[b].mar.add_squad(&id, 1, members, &order, units);
        for m in members {
            if let Some(k) = self.ix(*m) {
                self.units[k].squad = Some(id.clone());
            }
        }
        id
    }
    /// `GS.order(S, order)` (`marines`: a Marine squad).
    pub fn order(&mut self, b: usize, squad: &str, marines: bool, order: Order) {
        if marines {
            let GroundSim { battles, units, .. } = self;
            battles[b].mar.order(squad, &order, units);
        } else {
            self.battles[b].rw.order(squad, order);
        }
    }
    /// The views the RUNAWAY squad AI reads: every machine, and the battle's removed members.
    fn rw_views(&self, b: usize) -> Vec<Unit> {
        let mut v: Vec<Unit> = self.units.iter().filter(|u| u.rw.is_some()).map(|u| u.view()).collect();
        v.extend(self.battles[b].ghosts.iter().copied());
        v
    }
    fn member_view(&self, b: usize, id: u64) -> Option<Unit> {
        match self.ix(id) {
            Some(k) if self.units[k].rw.is_some() => Some(self.units[k].view()),
            _ => self.battles[b].ghosts.iter().find(|g| g.id == id).copied(),
        }
    }
    /// `GS.join(B, u, order)`: a machine arriving joins the island's machines, or leads its own squad.
    pub fn join(&mut self, b: usize, id: u64, order: Option<Order>) -> String {
        let k = self.ix(id).unwrap();
        self.in_battle(Some(b), k);
        self.units[k].transit = None;
        let found = self.battles[b]
            .rw
            .squads
            .iter()
            .find(|s| {
                s.members.iter().any(|&m| self.member_view(b, m).is_some_and(|u| u.alive && !u.vehicle))
                    && s.state != "dead"
            })
            .map(|s| s.id.clone());
        if let Some(sid) = found {
            self.battles[b].rw.add_member(&sid, id);
            self.units[k].squad = Some(sid.clone());
            return sid;
        }
        let i = &self.islands[self.battles[b].isle];
        let o = order.unwrap_or_else(|| Order::at(OrderType::Defend, i.pad[0], i.pad[1], Some(30.0)));
        self.squad_rw(b, &[id], o)
    }
    /// `GS.transit(u, route, B, order)`.
    pub fn transit(&mut self, id: u64, route: Vec<[f64; 2]>, b: usize, order: Option<Order>) {
        let k = self.ix(id).unwrap();
        self.units[k].transit = Some(Transit { route, i: 0, b, order });
        self.units[k].b = None;
    }

    // --------------------------------------------------------------------------------------------- firing
    /// `shoot(side, src, ammo, from, aim, spread, speed, o)`.
    #[allow(clippy::too_many_arguments)]
    fn shoot(
        &mut self,
        side: u8,
        k: usize,
        ammo: &'static str,
        from: [f64; 3],
        aim: [f64; 3],
        spread: f64,
        speed: Option<f64>,
        o: ShootOpt,
    ) {
        let (_, _, velocity, ty, _) = gw_ammo(ammo).unwrap();
        let v = speed.unwrap_or(velocity);
        let (dx, dy, dz) = (aim[0] - from[0], aim[1] - from[1], aim[2] - from[2]);
        let d = or(hypot3(dx, dy, dz), 1.0);
        let (mut ux, mut uy, mut uz);
        if o.lob {
            let hd = or(hypot2(dx, dz), 1.0);
            let g = 9.81;
            let v2 = v * v;
            let disc = v2 * v2 - g * (g * hd * hd + 2.0 * dy * v2);
            let th = if disc > 0.0 { atan((v2 - disc.sqrt()) / (g * hd)) } else { PI / 4.0 };
            ux = dx / hd * cos(th);
            uz = dz / hd * cos(th);
            uy = sin(th);
        } else {
            let tf = d / v;
            let drop = 0.5 * 9.81 * tf * tf;
            ux = dx / d;
            uy = (dy + drop) / d;
            uz = dz / d;
            let ul = hypot3(ux, uy, uz);
            ux /= ul;
            uy /= ul;
            uz /= ul;
        }
        let ex = self.gauss() * spread;
        let ey = self.gauss() * spread;
        let (px, pz) = (-uz, ux);
        let pl = or(hypot2(px, pz), 1.0);
        ux += px / pl * ex;
        uz += pz / pl * ex;
        uy += ey;
        let l = hypot3(ux, uy, uz);
        let big = ammo == "coil120" || ammo == "mbt120" || ammo == "mbt125";
        let (src, src_b, src_kind) = (self.units[k].id, self.units[k].b, self.units[k].kind);
        self.proj.push(GsProj {
            side,
            src,
            ammo,
            x: from[0],
            y: from[1],
            z: from[2],
            vx: ux / l * v,
            vy: uy / l * v,
            vz: uz / l * v,
            life: o.life.unwrap_or_else(|| min(6.0, 1400.0 / v + 0.5)),
            heat: ty == HitType::Heat,
            gl: ammo == "m203",
            big,
            b: src_b,
            near: None,
            fuse: o.fuse.unwrap_or(0.0),
            frag: ammo == "m67",
            rest: false,
        });
        self.stats.shots[side as usize - 1] += 1.0;
        self.units[k].fired_t = 0.0;
        let loud = o.loud.unwrap_or(330.0);
        let kind = if ty == HitType::Heat || big { "blast" } else { "shot" };
        if let Some(b) = src_b {
            let snd = Sound {
                x: from[0],
                y: from[1],
                z: from[2],
                loud,
                side,
                kind: kind.into(),
                src: Some(KnowId::Id(src)),
                t: 0.0,
            };
            self.battles[b].rw.hear(snd.clone());
            self.battles[b].mar.hear(&snd);
        }
        self.ev(
            "shot",
            vec![
                ("side", n(side as f64)),
                ("src", n(src as f64)),
                ("ammo", s(ammo)),
                ("x", n(from[0])),
                ("y", n(from[1])),
                ("z", n(from[2])),
                ("dx", n(ux / l)),
                ("dy", n(uy / l)),
                ("dz", n(uz / l)),
                ("kind", s(src_kind.name())),
            ],
        );
    }
    /// `cadence(u, w, dt, want)` on a machine's own magazine.
    fn cadence_u(&mut self, k: usize, w: &Wpn, dt: f64, want: bool) -> bool {
        let u = &mut self.units[k];
        let mut c = Cadence { cd: u.cd, rl: u.rl, mag: u.rw().mag };
        let r = cadence(&mut c, w, dt, want);
        u.cd = c.cd;
        u.rl = c.rl;
        u.rw_mut().mag = c.mag;
        r
    }

    // --------------------------------------------------------------------------------------------- RUNAWAY units
    /// `apart(B, u, v)`: walkers keep a body's width apart.
    fn apart(&self, b: usize, k: usize, mut v: [f64; 2]) -> [f64; 2] {
        let u = &self.units[k];
        let (mut px, mut pz) = (0.0, 0.0);
        for oid in &self.battles[b].units {
            let Some(oi) = self.ix(*oid) else { continue };
            let o = &self.units[oi];
            if oi == k || o.kind != GsKind::Strider || !o.alive {
                continue;
            }
            let (dx, dz) = (u.x - o.x, u.z - o.z);
            let d2 = dx * dx + dz * dz;
            if d2 >= APART * APART {
                continue;
            }
            let d = d2.sqrt();
            let kk = (APART - d) / APART;
            if d > 1e-3 {
                px += dx / d * kk;
                pz += dz / d * kk;
            } else {
                let a = u.id as f64 * 2.39996;
                px += cos(a) * kk;
                pz += sin(a) * kk;
            }
        }
        v[0] += px * 1.5;
        v[1] += pz * 1.5;
        v
    }
    /// `dry(u, v, look)`: a commanded velocity that would take a walker or tracks into the sea within `look` m stops.
    fn dry(&self, k: usize, mut v: [f64; 2], look: f64) -> [f64; 2] {
        let u = &self.units[k];
        let l = hypot2(v[0], v[1]);
        if l < 0.05 {
            return v;
        }
        let x = u.x + v[0] / l * look;
        let z = u.z + v[1] / l * look;
        if self.h_at(x, z) < (if u.kind == GsKind::Mbt { 0.4 } else { 0.15 }) {
            v[0] = 0.0;
            v[1] = 0.0;
        }
        v
    }
    /// `landward(B, p)`
    fn landward(&self, b: usize, p: [f64; 2]) -> [f64; 2] {
        let i = &self.islands[self.battles[b].isle];
        let (mut x, mut z) = (p[0], p[1]);
        let mut n = 0;
        while n < 20 && self.h_at(x, z) < 0.6 {
            x += (i.x - x) * 0.12;
            z += (i.z - z) * 0.12;
            n += 1;
        }
        [x, z]
    }
    /// `vehicleStep(u, dt, cmd)`.
    fn vehicle_step(
        &mut self,
        k: usize,
        dt: f64,
        v: [f64; 2],
        face: Option<f64>,
        turret: Option<f64>,
        gun: Option<f64>,
        aim_at: Option<[f64; 3]>,
    ) {
        let lite = self.units[k].lite;
        let destroyed;
        {
            let GroundSim { units, maps, islands, terrain, .. } = self;
            let t = &*terrain.0;
            match &mut units[k].rw_mut().sim {
                GsSim::Hover(s) => {
                    let cmd = ht::Cmd { v: Some(v), face, aim_at, turret, gun, ..Default::default() };
                    destroyed = s.step(dt, &cmd, &HoverEnv { maps, t }).contains(&ht::Event::Destroyed);
                }
                GsSim::Mbt(s) => {
                    let mut cmd = mbt::Cmd { v: Some(v), face, turret, gun, ..Default::default() };
                    let mut env = Armor { maps, isles: islands, t };
                    destroyed = s
                        .step::<dyn Ground>(dt, &mut cmd, &mut env as &mut dyn Ground)
                        .contains(&mbt::Event::Destroyed);
                }
                GsSim::MbtTrack(s) => {
                    let mut env = Armor { maps, isles: islands, t };
                    s.drive.set_detail(!lite, &mut env);
                    let mut cmd = mbt::Cmd { v: Some(v), face, turret, gun, ..Default::default() };
                    destroyed = s
                        .step::<dyn TrackEnv>(dt, &mut cmd, &mut env as &mut dyn TrackEnv)
                        .contains(&mbt::Event::Destroyed);
                }
                GsSim::Strider(_) => unreachable!(),
            }
        }
        if destroyed {
            self.killed(k);
        }
        if !self.sim_alive(k) && self.units[k].alive {
            self.killed(k);
        }
    }
    fn sim_alive(&self, k: usize) -> bool {
        match &self.units[k].rw().sim {
            GsSim::Strider(s) => s.alive,
            GsSim::Hover(s) => s.alive,
            GsSim::Mbt(s) => s.alive,
            GsSim::MbtTrack(s) => s.alive,
        }
    }
    fn muzzle(&self, k: usize) -> [f64; 3] {
        match &self.units[k].rw().sim {
            GsSim::Strider(s) => s.muzzle(),
            GsSim::Hover(s) => s.muzzle(),
            GsSim::Mbt(s) => s.muzzle::<dyn Ground>(),
            GsSim::MbtTrack(s) => s.muzzle::<dyn TrackEnv>(),
        }
    }
    fn gun_dir(&self, k: usize) -> [f64; 3] {
        match &self.units[k].rw().sim {
            GsSim::Hover(s) => s.gun_dir(),
            GsSim::Mbt(s) => s.gun_dir::<dyn Ground>(),
            GsSim::MbtTrack(s) => s.gun_dir::<dyn TrackEnv>(),
            GsSim::Strider(_) => unreachable!(),
        }
    }
    /// `killed(u)`
    fn killed(&mut self, k: usize) {
        let u = &mut self.units[k];
        if u.dead {
            return;
        }
        u.dead = true;
        u.alive = false;
        u.dead_t = 0.0;
        let i = if u.side == 2 { 0 } else { 1 };
        self.stats.kills[i] += 1.0;
        let u = &self.units[k];
        let f = vec![
            ("id", n(u.id as f64)),
            ("kind", s(u.kind.name())),
            ("side", n(u.side as f64)),
            ("x", n(u.x)),
            ("y", n(u.y + (if u.kind == GsKind::Strider { 1.2 } else { 1.5 }))),
            ("z", n(u.z)),
            ("I", self.isle_ev(u.b)),
            ("mbtType", u.rw.as_ref().and_then(|r| r.mbt_type).map_or(Ev::Null, s)),
        ];
        self.ev("destroyed", f);
    }
    /// The target a machine aims at (`tmap.get(a.aimId)`).
    fn tmap_get<'t>(tmap: &'t [GsTarget], id: &Option<KnowId>) -> Option<&'t GsTarget> {
        let id = id.as_ref()?;
        // (a Map: the last set wins)
        tmap.iter().rev().find(|t| t.id == *id)
    }

    /// `driveRW(B, u, dt, peace, tmap)`.
    fn drive_rw(&mut self, b: usize, k: usize, dt: f64, peace: bool, tmap: &[GsTarget]) {
        let id = self.units[k].id;
        if !self.battles[b].rw.ai.contains_key(&id) {
            return;
        }
        if peace {
            self.battles[b].rw.member_mut(id).fire = false;
        }
        let isle = self.battles[b].isle;
        if self.units[k].kind == GsKind::Strider {
            let a = self.battles[b].rw.member(id).clone();
            let sp = if a.run { 4.2 } else { 1.6 };
            let view = self.units[k].view();
            let sv = self.with_world(isle, |w| self.battles[b].rw.steer_vel(&view, sp, w));
            let [vx, vz] = self.dry(k, self.apart(b, k, sv), 2.5);
            if self.units[k].lite {
                let alive = matches!(&self.units[k].rw().sim, GsSim::Strider(s) if s.alive);
                if alive {
                    let v = hypot2(vx, vz);
                    let kk = min(1.0, dt * 3.0);
                    let u = &mut self.units[k];
                    u.vx += (vx - u.vx) * kk;
                    u.vz += (vz - u.vz) * kk;
                    u.x += u.vx * dt;
                    u.z += u.vz * dt;
                    let (x, z) = (u.x, u.z);
                    let y = self.h_at(x, z);
                    let u = &mut self.units[k];
                    u.y = y;
                    if v > 0.2 {
                        u.yaw = atan2(-u.vx, -u.vz);
                    }
                }
            } else {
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
                let evs = {
                    let GroundSim { units, maps, terrain, .. } = self;
                    let GsSim::Strider(s) = &mut units[k].rw_mut().sim else { unreachable!() };
                    s.step(dt, &cmd, &Land { maps, t: &*terrain.0 })
                };
                for e in evs {
                    let (ux, uy, uz) = (self.units[k].x, self.units[k].y, self.units[k].z);
                    match e {
                        strider::Event::Step { x, y, z, v, stumble, .. } => self.ev(
                            "step",
                            vec![
                                ("id", n(id as f64)),
                                ("x", n(x)),
                                ("y", n(y)),
                                ("z", n(z)),
                                ("v", n(v)),
                                ("stumble", n(stumble)),
                            ],
                        ),
                        strider::Event::Fall { why } => self.ev(
                            "fall",
                            vec![("id", n(id as f64)), ("x", n(ux)), ("y", n(uy)), ("z", n(uz)), ("why", Ev::S(why))],
                        ),
                        strider::Event::Impact { x, y, z, .. } => {
                            self.ev("thud", vec![("id", n(id as f64)), ("x", n(x)), ("y", n(y)), ("z", n(z))])
                        }
                        strider::Event::Getup => {
                            self.ev("getup", vec![("id", n(id as f64)), ("x", n(ux)), ("y", n(uy)), ("z", n(uz))])
                        }
                        strider::Event::Destroyed => self.killed(k),
                        _ => {}
                    }
                }
                let stumble = match &self.units[k].rw().sim {
                    GsSim::Strider(s) => s.stumble,
                    _ => unreachable!(),
                };
                let (ux, uy, uz) = (self.units[k].x, self.units[k].y, self.units[k].z);
                if stumble > 0.6 && !self.units[k].rw().stum {
                    self.units[k].rw_mut().stum = true;
                    self.ev("stumble", vec![("id", n(id as f64)), ("x", n(ux)), ("y", n(uy)), ("z", n(uz))]);
                } else if stumble < 0.2 {
                    self.units[k].rw_mut().stum = false;
                }
            }
            // GAME RULE: a machine broken in two places shuts down after a few seconds; only the thorax kills outright
            {
                let r = self.units[k].rw_mut();
                let GsSim::Strider(s) = &mut r.sim else { unreachable!() };
                if s.alive {
                    let hp = &s.hp;
                    let broken = (hp[strider::HEAD] <= 0.0) as u32
                        + (hp[strider::ARM_R] <= 0.0 || hp[strider::WEAPON] <= 0.0) as u32
                        + (hp[strider::LEG_L] <= 0.0) as u32
                        + (hp[strider::LEG_R] <= 0.0) as u32
                        + (hp[strider::STOMACH] <= 0.0) as u32;
                    if broken >= 2 {
                        let st = or(r.shut_t.unwrap_or(0.0), 0.0) + dt;
                        r.shut_t = Some(st);
                        if st > 3.0 {
                            let GsSim::Strider(s) = &mut r.sim else { unreachable!() };
                            s.kill();
                            r.shutdown = true;
                        }
                    }
                }
            }
            if !self.sim_alive(k) && self.units[k].alive {
                self.killed(k);
            }
            let w = wpn(self.units[k].rw().weapon_name);
            let a = self.battles[b].rw.member(id).clone();
            let u = &self.units[k];
            let tga = Self::tmap_get(tmap, &a.aim_id);
            let air_far = tga.is_some_and(|t| t.kind == "air" && hypot2(t.x - u.x, t.z - u.z) > AIR_RANGE);
            let GsSim::Strider(s) = &u.rw().sim else { unreachable!() };
            let want = a.fire && !air_far && s.armed && (u.lite || s.up() || u.rw().prone) && a.aim.is_some();
            if self.cadence_u(k, &w, dt, want) {
                let aim = a.aim.unwrap();
                if self.units[k].lite {
                    let u = &self.units[k];
                    let from = [u.x, u.y + 1.6, u.z];
                    self.shoot(
                        2,
                        k,
                        w.ammo,
                        from,
                        aim,
                        w.spread + 0.004 + a.supp * 0.01,
                        None,
                        ShootOpt { loud: Some(w.loud), ..Default::default() },
                    );
                } else {
                    let GsSim::Strider(s) = &self.units[k].rw().sim else { unreachable!() };
                    let mz = s.muzzle();
                    let err = s.aim_error() + a.supp * 0.01;
                    let ad = s.aim_dir();
                    let (tx, ty, tz) = (aim[0] - mz[0], aim[1] - mz[1], aim[2] - mz[2]);
                    let tl = or(hypot3(tx, ty, tz), 1.0);
                    if (ad[0] * tx + ad[1] * ty + ad[2] * tz) / tl > 0.9993 {
                        self.shoot(
                            2,
                            k,
                            w.ammo,
                            mz,
                            aim,
                            w.spread + err,
                            None,
                            ShootOpt { loud: Some(w.loud), ..Default::default() },
                        );
                    } else {
                        self.units[k].cd = 0.05;
                    }
                }
            }
        } else {
            let kind = self.units[k].kind;
            if let Some(mv) = self.battles[b].rw.member(id).mv
                && kind != GsKind::Hovertank
                && self.h_at(mv[0], mv[1]) < 0.6
            {
                let l = self.landward(b, mv);
                self.battles[b].rw.member_mut(id).mv = Some(l);
            }
            let a = self.battles[b].rw.member(id).clone();
            let veh_sp = if a.run { 12.0 } else { 7.0 };
            let view = self.units[k].view();
            let sv = self.with_world(isle, |w| self.battles[b].rw.steer_vel(&view, veh_sp, w));
            let [mut vx, mut vz] = if kind == GsKind::Mbt { self.dry(k, sv, 7.0) } else { sv };
            let mut face = if a.face.is_some() && hypot2(vx, vz) < 1.0 { a.face } else { None };
            let (mut turret, mut gun, mut aim_at) = (None, None, None);
            if let Some(aim) = a.aim {
                let mz = self.muzzle(k);
                let (dx, dz) = (aim[0] - mz[0], aim[2] - mz[2]);
                turret = Some(atan2(-dx, -dz));
                gun = Some(atan2(aim[1] - mz[1], hypot2(dx, dz)));
                if kind == GsKind::Hovertank {
                    aim_at = Some(aim);
                }
            }
            if kind == GsKind::Mbt && self.h_at(self.units[k].x, self.units[k].z) < 0.3 {
                let i = &self.islands[isle];
                let u = &self.units[k];
                let (dx, dz) = (i.x - u.x, i.z - u.z);
                let d = or(hypot2(dx, dz), 1.0);
                vx = dx / d * 4.0;
                vz = dz / d * 4.0;
                face = None;
            }
            self.vehicle_step(k, dt, [vx, vz], face, turret, gun, aim_at);
            if !self.sim_alive(k) {
                return;
            }
            let tg = Self::tmap_get(tmap, &a.aim_id).cloned();
            let gd = self.gun_dir(k);
            let mz = self.muzzle(k);
            let on_tgt = a.aim.is_some_and(|aim| {
                let (tx, ty, tz) = (aim[0] - mz[0], aim[1] - mz[1], aim[2] - mz[2]);
                let tl = or(hypot3(tx, ty, tz), 1.0);
                (gd[0] * tx + gd[1] * ty + gd[2] * tz) / tl > 0.9985
            });
            let hover = kind == GsKind::Hovertank;
            let main = wpn(if hover { "coilgun" } else { "mbtgun" });
            let coax = wpn(if hover { "coax" } else { "mbtmg" });
            let big_target = tg.as_ref().is_some_and(|t| t.kind == "vehicle" || t.kind == "at" || t.kind == "mg");
            if a.fire && on_tgt && big_target {
                let fired = match &mut self.units[k].rw_mut().sim {
                    GsSim::Hover(s) => s.fire(),
                    GsSim::Mbt(s) => s.fire(),
                    GsSim::MbtTrack(s) => s.fire(),
                    GsSim::Strider(_) => unreachable!(),
                };
                if fired {
                    let am = if hover {
                        "coil120"
                    } else if self.units[k].rw().mbt_type == Some("t90m") {
                        "mbt125"
                    } else {
                        "mbt120"
                    };
                    let speed = match &self.units[k].rw().sim {
                        GsSim::Hover(s) => s.speed,
                        GsSim::Mbt(s) => s.drive.speed,
                        GsSim::MbtTrack(s) => s.drive.speed,
                        GsSim::Strider(_) => unreachable!(),
                    };
                    self.shoot(
                        2,
                        k,
                        am,
                        mz,
                        a.aim.unwrap(),
                        0.0005 + 0.003 * min(1.0, or(speed, 0.0).abs() / 10.0),
                        None,
                        ShootOpt { loud: Some(main.loud), ..Default::default() },
                    );
                    self.ev(
                        "mainGun",
                        vec![
                            ("id", n(id as f64)),
                            ("kind", s(kind.name())),
                            ("x", n(mz[0])),
                            ("y", n(mz[1])),
                            ("z", n(mz[2])),
                            ("dx", n(gd[0])),
                            ("dy", n(gd[1])),
                            ("dz", n(gd[2])),
                        ],
                    );
                }
            }
            let u = &self.units[k];
            let want = a.fire
                && on_tgt
                && tg.as_ref().is_some_and(|t| {
                    t.kind != "vehicle" && !(t.kind == "air" && hypot2(t.x - u.x, t.z - u.z) > AIR_RANGE * 1.5)
                });
            let mut cx = self.units[k].rw().coax.unwrap();
            let go = cadence(&mut cx, &coax, dt, want);
            self.units[k].rw_mut().coax = Some(cx);
            if go {
                let air = tg.as_ref().unwrap().kind == "air";
                self.shoot(
                    2,
                    k,
                    coax.ammo,
                    mz,
                    a.aim.unwrap(),
                    0.002 + (if air { 0.004 } else { 0.0 }),
                    None,
                    ShootOpt { loud: Some(coax.loud), ..Default::default() },
                );
            }
        }
    }

    // --------------------------------------------------------------------------------------------- Marines
    /// `driveMarine(B, u, dt, tmap)`.
    fn drive_marine(&mut self, b: usize, k: usize, dt: f64, tmap: &[GsTarget]) {
        let Some(a) = self.units[k].mar().ai.clone() else { return };
        let id = self.units[k].id;
        let sp = a.pace_v.or_else(|| self.host.pace_speed(&a.pace)).unwrap_or(1.5);
        let isle = self.battles[b].isle;
        let sv = {
            let GroundSim { battles, units, maps, terrain, .. } = self;
            maps.map(isle).unwrap().with_world(&*terrain.0, |w| battles[b].mar.steer_vel(id, sp, units, w))
        };
        let [mut vx, mut vz] = self.dry(k, sv, 2.0);
        if self.units[k].mar().cas.as_ref().is_some_and(|c| c.held) {
            vx = 0.0;
            vz = 0.0;
        }
        if self.units[k].mar().rich_on {
            let _p = crate::prof::span("gs.rich");
            self.drive_rich(b, k, dt, vx, vz, tmap);
            let st = self.units[k].mar().body.st();
            if !st.alive || !st.able || self.peace_mar {
                self.drop_drill(k);
                return;
            }
            let f = a.fire.as_deref();
            if f != Some("gl") && f != Some("law") && f != Some("frag") && self.units[k].mar().thr_t.is_none() {
                self.units[k].mar_mut().burst = 0.0;
                return;
            }
        } else {
            let m = self.units[k].mar();
            let crawl = if !m.body.st().able && !m.cas.as_ref().is_some_and(|c| c.held) { m.crawl } else { None };
            let cmd = match crawl {
                Some(c) => BodyCmd {
                    vx: Some(c.vx),
                    vz: Some(c.vz),
                    stance: Some(if c.walk { "stand" } else { "prone" }.into()),
                    face: None,
                    crawl: Some(if c.walk { "walk" } else { "crawl" }),
                },
                None => {
                    BodyCmd { vx: Some(vx), vz: Some(vz), stance: Some(a.stance.clone()), face: a.face, crawl: None }
                }
            };
            {
                let GroundSim { units, maps, terrain, .. } = self;
                let t = &*terrain.0;
                let env = |x: f64, z: f64| h_at(maps, t, x, z);
                units[k].mar_mut().body.step(dt, &cmd, &env);
            }
            if self.units[k].mar().rich.is_some() {
                let r = self.units[k].mar_mut().rich.as_mut().unwrap();
                let acc = or(r.st().med_acc, 0.0) + dt;
                r.st_mut().med_acc = acc;
                if acc >= 0.5 {
                    r.med_step(acc);
                    r.st_mut().med_acc = 0.0;
                    self.rich_state(k);
                }
            }
        }
        self.units[k].fired_t += dt;
        let st = self.units[k].mar().body.st().clone();
        if !st.alive || !st.able || self.peace_mar {
            self.drop_drill(k);
            return;
        }
        {
            let m = self.units[k].mar();
            if m.thr_t.is_some() || (a.fire.as_deref() == Some("frag") && a.frag && m.frags > 0.0 && a.aim.is_some()) {
                self.throw_step(k, dt);
                return;
            }
        }
        let w = a.fire.as_deref().and_then(mar_wpn);
        let u = &mut self.units[k];
        u.cd = max(0.0, u.cd - dt);
        let m = u.mar_mut();
        if a.law && m.laws > 0.0 {
            m.law_t += dt;
            m.want_law = true;
        } else {
            m.law_t = 0.0;
            m.want_law = false;
        }
        let (Some(w), Some(aim0)) = (w, a.aim) else {
            self.units[k].mar_mut().burst = 0.0;
            return;
        };
        if self.units[k].cd > 0.0 {
            return;
        }
        let tg = Self::tmap_get(tmap, &a.aim_id);
        let moving = st.speed > 0.4;
        let ey = if st.stance_to == "prone" {
            0.32
        } else if st.stance_to == "crouch" {
            1.0
        } else {
            1.5
        };
        let from = [st.x - sin(st.yaw) * 0.6, st.y + ey, st.z - cos(st.yaw) * 0.6];
        let spread = w.spread
            * (1.0 + 2.5 * min(1.0, a.supp) + (if moving { 1.5 } else { 0.0 }) + st.wounded * 2.0)
            * (if st.stance_to == "prone" { 0.7 } else { 1.0 });
        let fire = a.fire.as_deref().unwrap();
        let tof = hypot2(aim0[0] - from[0], aim0[2] - from[2]) / w.v;
        let lead = tof * (if fire == "law" { 0.9 } else { 0.7 });
        let aim = match tg {
            Some(t) => {
                [aim0[0] + or(t.vx.unwrap_or(0.0), 0.0) * lead, aim0[1], aim0[2] + or(t.vz.unwrap_or(0.0), 0.0) * lead]
            }
            None => aim0,
        };
        let opt = ShootOpt { loud: Some(w.loud), ..Default::default() };
        if fire == "law" {
            if self.units[k].mar().laws <= 0.0 {
                return;
            }
            let la = self.units[k].mar().law_aim;
            let la = match la {
                Some(v) if or(v, 0.0) != 0.0 => v,
                _ => {
                    let v = 1.2 + self.rnd();
                    self.units[k].mar_mut().law_aim = Some(v);
                    v
                }
            };
            if self.units[k].mar().law_t < la {
                return;
            }
            self.shoot(1, k, "law", from, aim, spread, Some(w.v), opt);
            let m = self.units[k].mar_mut();
            m.body.st_mut().laws -= 1.0;
            m.laws = m.body.st().laws;
            m.law_t = 0.0;
            m.law_aim = Some(0.0);
            self.units[k].cd = 2.0;
            self.ev(
                "backblast",
                vec![
                    ("x", n(st.x + sin(st.yaw) * 1.5)),
                    ("y", n(st.y + ey)),
                    ("z", n(st.z + cos(st.yaw) * 1.5)),
                    ("yaw", n(st.yaw)),
                ],
            );
            return;
        }
        if fire == "gl" {
            if self.units[k].mar().body.st().gl <= 0.0 {
                return;
            }
            self.shoot(1, k, "m203", from, aim, spread, Some(w.v), ShootOpt { lob: true, ..opt });
            let m = self.units[k].mar_mut();
            m.body.st_mut().gl -= 1.0;
            m.gl = m.body.st().gl;
            let r = self.rnd();
            self.units[k].cd = 60.0 / w.rpm * (0.8 + r * 0.6);
            return;
        }
        if fire == "auto" || fire == "mg" {
            if self.units[k].mar().burst <= 0.0 {
                let r = self.rnd();
                self.units[k].mar_mut().burst = w.burst[0] + (r * (w.burst[1] - w.burst[0] + 1.0)).floor();
            }
            let burst = self.units[k].mar().burst;
            self.shoot(1, k, w.ammo, from, aim, spread * (1.0 + 0.15 * (6.0 - burst)), Some(w.v), opt);
            self.units[k].mar_mut().burst -= 1.0;
            let cd = if self.units[k].mar().burst > 0.0 {
                60.0 / w.rpm
            } else {
                let r = self.rnd();
                w.pause[0] + r * (w.pause[1] - w.pause[0])
            };
            self.units[k].cd = cd;
            return;
        }
        self.shoot(1, k, w.ammo, from, aim, spread, Some(w.v), opt);
        let r = self.rnd();
        self.units[k].cd = 60.0 / w.rpm * (0.6 + r * 0.9);
    }

    /// `throwStep(u, a, M, dt)`: an M67 thrown (the drill takes its time).
    fn throw_step(&mut self, k: usize, dt: f64) {
        let a = self.units[k].mar().ai.clone().unwrap();
        {
            let m = self.units[k].mar_mut();
            if m.thr_t.is_none() {
                m.thr_t = Some(0.0);
                m.thr = Some(Thr { phase: "draw".into(), p: 0.0, gone: false });
                m.thr_aim = a.aim;
            }
            if a.fire.as_deref() == Some("frag")
                && let Some(aim) = a.aim
            {
                m.thr_aim = Some(aim);
            }
            m.thr_t = Some(m.thr_t.unwrap() + dt);
        }
        let release = self.host.release_t();
        let (gone, thr_t) = (self.units[k].mar().thr.as_ref().unwrap().gone, self.units[k].mar().thr_t.unwrap());
        if !gone && thr_t >= release {
            let st = self.units[k].mar().body.st().clone();
            let ey = if st.stance_to == "crouch" { 1.45 } else { 1.85 };
            let (rx, rz) = (cos(st.yaw), -sin(st.yaw));
            let from = [st.x + rx * 0.15, st.y + ey, st.z + rz * 0.15];
            let tg = self.units[k].mar().thr_aim.unwrap();
            let d = hypot2(tg[0] - from[0], tg[2] - from[2]);
            let v = clamp((9.81 * d / 0.94).sqrt() * 1.03, 8.0, 18.0);
            self.shoot(
                1,
                k,
                "m67",
                from,
                [tg[0], tg[1] - 1.0, tg[2]],
                0.03 + 0.02 * min(1.0, a.supp),
                Some(v),
                ShootOpt { lob: true, loud: Some(25.0), fuse: Some(4.5 - 1.0), life: Some(12.0) },
            );
            let m = self.units[k].mar_mut();
            m.body.st_mut().frags -= 1.0;
            m.frags = m.body.st().frags;
            m.thr.as_mut().unwrap().gone = true;
            m.ai.as_mut().unwrap().frag = false;
            self.stats.frags = Some(or(self.stats.frags.unwrap_or(0.0), 0.0) + 1.0);
        }
        let t = self.units[k].mar().thr_t.unwrap();
        let mut thr = self.units[k].mar().thr.clone().unwrap();
        let more = self.host.drill_at(t, &mut thr);
        let m = self.units[k].mar_mut();
        m.thr = Some(thr);
        if !more {
            m.thr_t = None;
            m.thr = None;
            self.units[k].cd = max(self.units[k].cd, 0.4);
        }
    }
    /// `dropDrill(u)`: a man who goes down with the pin out drops the grenade live.
    fn drop_drill(&mut self, k: usize) {
        if self.units[k].mar().thr_t.is_none() {
            return;
        }
        let st = self.units[k].mar().body.st().clone();
        let t = self.units[k].mar().thr.clone();
        let live = t.as_ref().is_some_and(|t| {
            !t.gone
                && (t.phase == "ready" || t.phase == "cook" || t.phase == "throw" || (t.phase == "pin" && t.p > 0.6))
                && (!st.alive || !st.able)
        });
        if live {
            let t = t.unwrap();
            let cooked = if t.phase == "cook" {
                t.p
            } else if t.phase == "throw" {
                self.host.cook_s()
            } else {
                0.0
            };
            let ry = st.yaw + (self.rnd() - 0.5) * 2.4;
            let from = [st.x, st.y + (if st.stance_to == "prone" { 0.4 } else { 1.1 }), st.z];
            let to = [st.x - sin(ry) * 1.2, st.y, st.z - cos(ry) * 1.2];
            self.shoot(
                1,
                k,
                "m67",
                from,
                to,
                0.0,
                Some(2.2),
                ShootOpt { lob: true, loud: Some(10.0), fuse: Some(max(0.3, 4.5 - cooked)), life: Some(12.0) },
            );
            let m = self.units[k].mar_mut();
            let fr = max(0.0, or(m.body.st().frags, 1.0) - 1.0);
            m.body.st_mut().frags = fr;
            m.frags = fr;
            m.thr.as_mut().unwrap().gone = true;
            self.stats.frags_dropped = Some(or(self.stats.frags_dropped.unwrap_or(0.0), 0.0) + 1.0);
            let id = self.units[k].id;
            self.ev(
                "fragDropped",
                vec![("id", n(id as f64)), ("x", n(st.x)), ("y", n(st.y + 0.4)), ("z", n(st.z)), ("cooked", n(cooked))],
            );
        }
        let m = self.units[k].mar_mut();
        m.thr_t = None;
        m.thr = None;
    }

    /// `driveRich(B, u, dt, vx, vz, tmap)`: a near Marine on the real rifleman and medical sims.
    fn drive_rich(&mut self, _b: usize, k: usize, dt: f64, vx: f64, vz: f64, tmap: &[GsTarget]) {
        let a = self.units[k].mar().ai.clone().unwrap();
        let st = self.units[k].mar().body.st().clone();
        let w = match a.fire.as_deref() {
            Some(f @ ("rifle" | "auto" | "mg")) => Some(f.to_string()),
            _ => None,
        };
        let mut aim = None;
        if let Some(a0) = a.aim {
            let tg = Self::tmap_get(tmap, &a.aim_id);
            let tof = hypot2(a0[0] - st.x, a0[2] - st.z) / 900.0;
            let lead = tof * 0.7;
            aim = Some(match tg {
                Some(t) => {
                    [a0[0] + or(t.vx.unwrap_or(0.0), 0.0) * lead, a0[1], a0[2] + or(t.vz.unwrap_or(0.0), 0.0) * lead]
                }
                None => a0,
            });
        }
        let m = self.units[k].mar();
        let fire = if w.is_some() && !self.peace_mar && m.thr_t.is_none() { w.clone() } else { None };
        let crawl = if !st.able && !m.cas.as_ref().is_some_and(|c| c.held) { m.crawl } else { None };
        let gap = 60.0 / 50.0 * (0.6 + self.rnd() * 0.9);
        let burst_s = if w.as_deref() == Some("mg") { 0.6 + self.rnd() * 0.5 } else { 0.25 + self.rnd() * 0.25 };
        let pause = 0.9 + self.rnd() * 1.3;
        let want = Want { fire, aim, supp: a.supp, gap, burst_s, pause, crawl };
        let shots = {
            let GroundSim { units, maps, terrain, .. } = self;
            let t = &*terrain.0;
            let env = |x: f64, z: f64| h_at(maps, t, x, z);
            units[k].mar_mut().rich.as_mut().unwrap().step(dt, &a, &env, [vx, vz], &want)
        };
        self.units[k].fired_t += dt;
        for sh in &shots {
            let m60 = sh.weapon.as_deref() == Some("M60");
            let ammo = if m60 { "m60" } else { "m16" };
            let aw = mar_wpn(if m60 { "mg" } else { "rifle" }).unwrap();
            let to = [
                sh.x + sh.dir[0] * 300.0,
                sh.y + sh.dir[1] * 300.0 + 0.5 * 9.81 * pow(300.0 / sh.v, 2.0),
                sh.z + sh.dir[2] * 300.0,
            ];
            self.shoot(
                1,
                k,
                ammo,
                [sh.x, sh.y, sh.z],
                to,
                0.0,
                Some(sh.v),
                ShootOpt { loud: Some(aw.loud), ..Default::default() },
            );
        }
        if !shots.is_empty() {
            self.units[k].fired_t = 0.0;
            self.stats.rich_shots += shots.len() as f64;
        }
        // the body follows the soldier
        let s = self.units[k].mar().rich.as_ref().unwrap().st().clone();
        let y = self.h_at(s.pos[0], s.pos[2]);
        let rl = self.units[k].mar_mut().rich.as_mut().unwrap().rounds_left();
        let b = self.units[k].mar_mut().body.st_mut();
        b.x = s.pos[0];
        b.z = s.pos[2];
        b.y = y;
        b.yaw = s.yaw;
        b.vx = s.vel[0];
        b.vz = s.vel[1];
        b.speed = s.speed;
        b.stance = s.stance.clone();
        b.stance_from = s.stance_from.clone();
        b.stance_to = s.stance_to.clone();
        b.stance_t = s.stance_t;
        b.gait = s.gait_phase;
        b.mags = round(rl / 18.0);
        self.rich_state(k);
        self.rich_steps += 1.0;
    }
    /// `richState(u)`: MEDINV's state -> the body's alive / able, with the war's events.
    pub fn rich_state(&mut self, k: usize) {
        let st = self.units[k].mar_mut().rich.as_mut().unwrap().state();
        let prev = self.units[k].mar().rich_prev.clone().unwrap_or_else(|| "ok".into());
        if st == prev {
            return;
        }
        let id = self.units[k].id;
        self.units[k].mar_mut().rich_prev = Some(st.clone());
        let b = self.units[k].b;
        let (x, y, z) = (self.units[k].x, self.units[k].y, self.units[k].z);
        if st == "dead" {
            let m = self.units[k].mar_mut();
            let cause = m.rich.as_ref().unwrap().st().cause.clone().filter(|c| !c.is_empty()).unwrap_or_default();
            let bs = m.body.st_mut();
            bs.alive = false;
            bs.able = false;
            bs.why = cause;
            self.stats.kia += 1.0;
            if prev == "ok" {
                if let Some(b) = b {
                    let GroundSim { battles, units, .. } = self;
                    battles[b].mar.casualty(id, "kia", units);
                }
            } else {
                self.stats.dow += 1.0;
            }
            let part =
                self.units[k].mar().last_part.clone().filter(|p| !p.is_empty()).unwrap_or_else(|| "wounds".into());
            let f = vec![
                ("id", n(id as f64)),
                ("x", n(x)),
                ("y", n(y)),
                ("z", n(z)),
                ("part", Ev::S(part)),
                ("dow", Ev::B(prev != "ok")),
                ("I", self.isle_ev(b)),
            ];
            self.ev("kia", f);
        } else if st == "down" {
            self.units[k].mar_mut().body.st_mut().able = false;
            self.stats.wia += 1.0;
            if let Some(b) = b {
                let GroundSim { battles, units, .. } = self;
                battles[b].mar.casualty(id, "wia", units);
            }
            let part = self.units[k].mar().last_part.clone().unwrap_or_default();
            let f = vec![
                ("id", n(id as f64)),
                ("x", n(x)),
                ("y", n(y)),
                ("z", n(z)),
                ("part", Ev::S(part)),
                ("I", self.isle_ev(b)),
            ];
            self.ev("wia", f);
        } else if st == "ok" && prev == "down" {
            self.units[k].mar_mut().body.st_mut().able = true;
            self.stats.rtd += 1.0;
            self.ev("rtd", vec![("id", n(id as f64)), ("x", n(x)), ("y", n(y)), ("z", n(z))]);
        }
        self.sync(k);
    }
    /// `kitOf(u)`
    pub fn kit_of(&mut self, k: usize) -> u64 {
        if let Some(t) = self.units[k].mar().kit {
            return t;
        }
        let m = self.units[k].mar();
        let t = match &m.rich {
            Some(r) => r.st().inv,
            None => {
                let kit = self.host.role_kit(&m.role).unwrap_or_else(|| "rifleman".into());
                self.host.loadout(&kit)
            }
        };
        self.units[k].mar_mut().kit = Some(t);
        t
    }
    /// `enrich(u)`: promote a man to the rich model.
    fn enrich(&mut self, k: usize) {
        if self.units[k].mar().rich.is_none() {
            let inv = self.kit_of(k);
            let r = self.host.rich(&self.units[k], inv);
            let m = self.units[k].mar_mut();
            m.kit = Some(r.st().inv);
            m.rich = Some(r);
            m.rich_prev = Some(if m.body.st().able { "ok" } else { "down" }.into());
            self.carry_wounds(k);
        }
        let GroundSim { units, maps, terrain, .. } = self;
        let t = &*terrain.0;
        let env = |x: f64, z: f64| h_at(maps, t, x, z);
        let m = units[k].mar_mut();
        let b = m.body.st().clone();
        m.rich.as_mut().unwrap().place(b.x, b.z, b.yaw, &b, &env);
        m.rich_on = true;
    }
    /// `carryWounds(u)`: a man promoted while already hurt keeps his wounds.
    fn carry_wounds(&mut self, k: usize) {
        const FULL: [f64; 7] = [35.0, 85.0, 70.0, 60.0, 60.0, 65.0, 65.0];
        let m = self.units[k].mar_mut();
        let b = m.body.st().clone();
        let r = m.rich.as_mut().unwrap();
        for (i, p) in MAR_PARTS.iter().enumerate() {
            let lost = FULL[i] - b.hp[i];
            if lost > 2.0 {
                r.med_hit(&RichHit {
                    kind: "bullet".into(),
                    part: Some((*p).into()),
                    dmg: lost,
                    pen: Some(99.0),
                    bleed: Some(1.0),
                    source: Some("EARLIER WOUND".into()),
                    ..Default::default()
                });
            }
        }
        if !b.able && r.state() == "ok" {
            let ko = r.st().ko;
            r.st_mut().ko = max(ko, 40.0);
        }
    }
    /// `richLod()`
    fn rich_lod(&mut self) {
        let Some(o) = self.rich_opt else { return };
        let c = self.cam;
        let mut cand: Vec<(f64, usize)> = Vec::new();
        for k in 0..self.units.len() {
            let u = &self.units[k];
            if u.kind != GsKind::Marine || !u.alive {
                if u.mar.as_ref().is_some_and(|m| m.rich_on) {
                    self.units[k].mar_mut().rich_on = false;
                }
                continue;
            }
            let d = hypot3(u.x - c[0], u.y - c[1], u.z - c[2]);
            let on = u.mar().rich_on;
            let near = u.b.is_some_and(|b| self.battles[b].near);
            if near && d < (if on { o.r * 1.2 } else { o.r }) {
                cand.push((d, k));
            } else if on {
                self.units[k].mar_mut().rich_on = false;
            }
        }
        // (a consistent comparator: V8's sort is stable)
        cand.sort_by(|a, b| (a.0 - b.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        let mx = o.max.unwrap_or(16.0);
        for (i, &(_, k)) in cand.iter().enumerate() {
            if (i as f64) < mx {
                if !self.units[k].mar().rich_on {
                    self.enrich(k);
                }
            } else {
                self.units[k].mar_mut().rich_on = false;
            }
        }
    }

    // --------------------------------------------------------------------------------------------- targets
    /// `targetsFor(B, side)`
    pub fn targets_for(&mut self, b: usize, side: u8, hooks: &mut dyn GsHooks) -> Vec<GsTarget> {
        let mut out = Vec::new();
        for id in &self.battles[b].units {
            let Some(k) = self.ix(*id) else { continue };
            let u = &self.units[k];
            if u.side == side {
                continue;
            }
            if u.kind == GsKind::Marine {
                let m = u.mar();
                if !u.alive || !m.able {
                    out.push(GsTarget {
                        id: KnowId::Id(u.id),
                        side: 1,
                        kind: "inf".into(),
                        x: u.x,
                        y: u.y,
                        z: u.z,
                        vx: None,
                        vz: None,
                        h: 0.4,
                        alive: false,
                        firing: None,
                        cover: None,
                    });
                    continue;
                }
                let law_up = m.want_law || u.fired_t < 3.0 && m.last_fire.as_deref() == Some("law");
                let kind = if law_up {
                    "at"
                } else if m.role == "ar" && u.fired_t < 2.0 {
                    "mg"
                } else {
                    "inf"
                };
                let st = m.body.st();
                out.push(GsTarget {
                    id: KnowId::Id(u.id),
                    side: 1,
                    kind: kind.into(),
                    x: u.x,
                    y: u.y,
                    z: u.z,
                    vx: Some(u.vx),
                    vz: Some(u.vz),
                    h: u.h,
                    alive: true,
                    firing: Some(u.fired_t),
                    cover: Some(if st.stance_to == "prone" {
                        0.5
                    } else if st.stance_to == "crouch" {
                        0.3
                    } else {
                        0.0
                    }),
                });
            } else {
                out.push(GsTarget {
                    id: KnowId::Id(u.id),
                    side: 2,
                    kind: u.kind.name().into(),
                    x: u.x,
                    y: u.y,
                    z: u.z,
                    vx: Some(u.vx),
                    vz: Some(u.vz),
                    h: u.kind.height(),
                    alive: u.alive,
                    firing: Some(u.fired_t),
                    cover: Some(0.0),
                });
            }
        }
        if hooks.has_targets_for() {
            let id = self.islands[self.battles[b].isle].id;
            out.extend(hooks.targets_for(id, side));
        }
        out
    }

    // --------------------------------------------------------------------------------------------- the battle loop
    /// `stepBattle(B, dt, peace)`
    fn step_battle(&mut self, b: usize, dt: f64, peace: bool, hooks: &mut dyn GsHooks) {
        let p = crate::prof::span("gs.targets");
        let tr = if peace { Vec::new() } else { self.targets_for(b, 2, hooks) };
        let tm = self.targets_for(b, 1, hooks);
        drop(p);
        let isle = self.battles[b].isle;
        {
            let views = self.rw_views(b);
            let trw: Vec<Target> = tr.iter().map(|t| t.rw()).collect();
            let GroundSim { battles, units, maps, terrain, .. } = self;
            let m = maps.map(isle).unwrap();
            m.with_world(&*terrain.0, |w| {
                let _p = crate::prof::span("gs.squad_ai");
                battles[b].rw.update(dt, &trw, &views, w)
            });
            m.with_world(&*terrain.0, |w| {
                let _p = crate::prof::span("gs.marine_ai");
                battles[b].mar.update(dt, &tm, units, w)
            });
        }
        if let Some(mut fc) = self.fc.take() {
            let id = self.islands[isle].id;
            let _p = crate::prof::span("gs.care");
            fc.step(b, id, dt, &mut Care { gs: self, hooks });
            self.fc = Some(fc);
        }
        let ids = self.battles[b].units.clone();
        for id in ids {
            let Some(k) = self.ix(id) else { continue };
            let kind = self.units[k].kind;
            if kind == GsKind::Marine {
                let _p = crate::prof::span("gs.marine_body");
                self.drive_marine(b, k, dt, &tm);
                if let Some(a) = self.units[k].mar().ai.as_ref() {
                    let f = a.fire.clone();
                    let m = self.units[k].mar_mut();
                    m.last_fire = f.or(m.last_fire.take());
                }
            } else if !self.units[k].dead || kind == GsKind::Strider {
                let _p = crate::prof::span("gs.machines");
                self.drive_rw(b, k, dt, peace, &tr);
            }
            self.units[k].fired_t += if kind == GsKind::Marine { 0.0 } else { dt };
            self.sync(k);
        }
    }
    /// `lod(B)`
    fn lod(&mut self, b: usize) {
        let c = self.cam;
        let i = self.islands[self.battles[b].isle];
        let d = hypot2(c[0] - i.x, c[2] - i.z) - i.r;
        let near = d < NEAR || self.full;
        if near == self.battles[b].near && Some(self.battles[b].units.len()) == self.battles[b].lod_n {
            return;
        }
        self.battles[b].near = near;
        self.battles[b].lod_n = Some(self.battles[b].units.len());
        for id in self.battles[b].units.clone() {
            let Some(k) = self.ix(id) else { continue };
            let kind = self.units[k].kind;
            if kind == GsKind::Strider {
                let (up, alive) = match &self.units[k].rw().sim {
                    GsSim::Strider(s) => (s.up(), s.alive),
                    _ => unreachable!(),
                };
                if !near && up && self.units[k].alive {
                    self.units[k].lite = true;
                } else if near && self.units[k].lite {
                    self.units[k].lite = false;
                    if alive {
                        let GroundSim { units, maps, terrain, .. } = self;
                        let u = &mut units[k];
                        let (x, z, yaw) = (u.x, u.z, u.yaw);
                        let GsSim::Strider(s) = &mut u.rw_mut().sim else { unreachable!() };
                        s.place(x, z, yaw, &Land { maps, t: &*terrain.0 });
                    }
                }
            } else if kind == GsKind::Mbt {
                self.units[k].lite = !near;
            }
        }
    }
    /// `GS.step(dt, { cam, peace, bakeMs })` with the bake budget as rows: the step's events.
    pub fn step(
        &mut self,
        dt: f64,
        cam: Option<[f64; 3]>,
        peace: bool,
        bake_rows: usize,
        hooks: &mut dyn GsHooks,
        dice: &mut dyn Dice,
    ) -> &[SbEvent] {
        let _step = crate::prof::span("gs.other");
        self.time += dt;
        self.events.clear();
        if let Some(c) = cam {
            self.cam = c;
        }
        self.peace = peace;
        {
            let t = self.terrain.0.clone();
            let _p = crate::prof::span("gs.maps");
            self.maps.tick(&*t, bake_rows);
        }
        let p = crate::prof::span("gs.lod");
        for b in 0..self.battles.len() {
            self.lod(b);
        }
        self.rich_lod();
        drop(p);
        for b in 0..self.battles.len() {
            if self.battles[b].units.is_empty() {
                continue;
            }
            for id in self.battles[b].units.clone() {
                if let Some(k) = self.ix(id) {
                    self.sync(k);
                }
            }
            if self.battles[b].near {
                self.step_battle(b, dt, peace, hooks);
            } else {
                self.battles[b].acc += dt;
                if self.battles[b].acc >= 0.2 {
                    let d = self.battles[b].acc;
                    self.battles[b].acc = 0.0;
                    self.step_battle(b, d, peace, hooks);
                }
            }
        }
        for k in 0..self.units.len() {
            if self.units[k].transit.is_some() && self.units[k].alive {
                self.step_transit(k, dt);
            }
        }
        let p = crate::prof::span("gs.rounds");
        self.proj_step(dt, hooks, dice);
        drop(p);
        // the dead lie a while, then go
        let mut i = self.units.len();
        while i > 0 {
            i -= 1;
            if self.units[i].alive {
                continue;
            }
            self.units[i].dead_t += dt;
            let lim = if self.units[i].kind == GsKind::Marine { if self.care { 420.0 } else { 120.0 } } else { 150.0 };
            if self.units[i].dead_t > lim {
                let u = self.units.remove(i);
                if let Some(b) = u.b {
                    if let Some(j) = self.battles[b].units.iter().position(|x| *x == u.id) {
                        self.battles[b].units.remove(j);
                    }
                }
                self.ghost(&u);
                self.ev("remove", vec![("id", n(u.id as f64)), ("u", n(u.id as f64))]);
            }
        }
        &self.events
    }
    /// A machine leaving `GS.units` stays readable to the squads it is in.
    fn ghost(&mut self, u: &GsUnit) {
        if u.mar.is_some()
            && let Some(b) = u.b
        {
            // (a Marine's body: the AI still holds the man)
            self.battles[b].mar.unit_gone(u, None);
        }
        if u.rw.is_none() {
            return;
        }
        let v = u.view();
        for b in self.battles.iter_mut() {
            if b.rw.squads.iter().any(|s| s.members.contains(&u.id)) {
                b.ghosts.push(v);
            }
        }
    }
    /// `stepTransit(u, dt)`
    fn step_transit(&mut self, k: usize, dt: f64) {
        let (x, z) = (self.units[k].x, self.units[k].z);
        let t = self.units[k].transit.as_mut().unwrap();
        while t.i < t.route.len() - 1 && hypot2(t.route[t.i][0] - x, t.route[t.i][1] - z) < 25.0 {
            t.i += 1;
        }
        let [tx, tz] = t.route[t.i];
        let (dx, dz) = (tx - x, tz - z);
        let d = or(hypot2(dx, dz), 1.0);
        let last = t.i == t.route.len() - 1;
        let sp = if last { min(14.0, 2.0 + d * 0.4) } else { 15.0 };
        let (b, order) = (t.b, t.order.clone());
        self.vehicle_step(k, dt, [dx / d * sp, dz / d * sp], None, None, None, None);
        self.sync(k);
        if last && d < 12.0 {
            let id = self.units[k].id;
            self.join(b, id, order);
            let u = &self.units[k];
            let f = vec![
                ("id", n(id as f64)),
                ("kind", s(u.kind.name())),
                ("I", n(self.islands[self.battles[b].isle].id as f64)),
                ("x", n(u.x)),
                ("z", n(u.z)),
            ];
            self.ev("arrived", f);
        }
    }

    // --------------------------------------------------------------------------------------------- projectiles
    /// `unitT(u, a, b, pad)`: a segment against one unit: entry t or -1.
    pub fn unit_t(&self, k: usize, a: [f64; 3], b: [f64; 3], pad: f64) -> f64 {
        let u = &self.units[k];
        if u.kind == GsKind::Marine {
            return u.mar().body.seg_hit(a, b, pad);
        }
        match &u.rw().sim {
            GsSim::Strider(s) => {
                let (x, z) = if u.lite { (u.x, u.z) } else { (s.c[0], s.c[2]) };
                if u.lite || s.up() {
                    let t1 = seg_cyl(a, b, x, z, 0.3 + pad, u.y + 1.15, u.y + strider::spec::H + pad);
                    let t2 = seg_cyl(a, b, x, z, 0.17 + pad, u.y, u.y + 1.15);
                    return if t1 < 0.0 {
                        t2
                    } else if t2 < 0.0 {
                        t1
                    } else {
                        min(t1, t2)
                    };
                }
                seg_cyl(a, b, x, z, 0.9 + pad, u.y - 0.2, u.y + 0.8)
            }
            GsSim::Hover(s) => seg_box(
                a,
                b,
                s.p[0],
                s.p[1] + 0.35,
                s.p[2],
                u.yaw,
                ht::spec::W / 2.0 + pad,
                1.1 + pad,
                ht::spec::L / 2.0 + pad,
            ),
            GsSim::Mbt(s) => {
                let p = &s.params;
                let d = &s.drive;
                seg_box(
                    a,
                    b,
                    d.p[0],
                    d.p[1] + p.h / 2.0 + 0.1,
                    d.p[2],
                    u.yaw,
                    p.w / 2.0 + pad,
                    p.h / 2.0 + pad,
                    p.hull_l / 2.0 + pad,
                )
            }
            GsSim::MbtTrack(s) => {
                let p = &s.params;
                let d = &s.drive;
                seg_box(
                    a,
                    b,
                    d.p[0],
                    d.p[1] + p.h / 2.0 + 0.1,
                    d.p[2],
                    u.yaw,
                    p.w / 2.0 + pad,
                    p.h / 2.0 + pad,
                    p.hull_l / 2.0 + pad,
                )
            }
        }
    }
    /// A machine's body as [`GroundSim::unit_t`] tests it (None for a Marine: his body's own test), as plain data.
    pub fn hit_shape(&self, k: usize) -> Option<HitShape> {
        let u = &self.units[k];
        if u.kind == GsKind::Marine {
            return None;
        }
        Some(match &u.rw().sim {
            GsSim::Strider(s) => {
                let (x, z) = if u.lite { (u.x, u.z) } else { (s.c[0], s.c[2]) };
                if u.lite || s.up() {
                    HitShape::StriderUp { x, z, y: u.y }
                } else {
                    HitShape::StriderDown { x, z, y: u.y }
                }
            }
            GsSim::Hover(s) => HitShape::Box {
                c: [s.p[0], s.p[1] + 0.35, s.p[2]],
                yaw: u.yaw,
                h: [ht::spec::W / 2.0, 1.1, ht::spec::L / 2.0],
            },
            GsSim::Mbt(s) => {
                let (p, d) = (&s.params, &s.drive);
                HitShape::Box {
                    c: [d.p[0], d.p[1] + p.h / 2.0 + 0.1, d.p[2]],
                    yaw: u.yaw,
                    h: [p.w / 2.0, p.h / 2.0, p.hull_l / 2.0],
                }
            }
            GsSim::MbtTrack(s) => {
                let (p, d) = (&s.params, &s.drive);
                HitShape::Box {
                    c: [d.p[0], d.p[1] + p.h / 2.0 + 0.1, d.p[2]],
                    yaw: u.yaw,
                    h: [p.w / 2.0, p.h / 2.0, p.hull_l / 2.0],
                }
            }
        })
    }
    /// `candidates(side, ax, az, bx, bz, extra)`: is unit `k` one (checked as the JS's generator yields it)?
    fn candidate(&self, k: usize, side: u8, ax: f64, az: f64, bx: f64, bz: f64, extra: f64) -> bool {
        let (mx, mz) = ((ax + bx) / 2.0, (az + bz) / 2.0);
        let half = hypot2(bx - ax, bz - az) / 2.0 + 6.0 + extra;
        let u = &self.units[k];
        if u.side == side {
            return false;
        }
        if !u.alive && !(u.kind == GsKind::Strider && !u.lite) {
            return false;
        }
        !((u.x - mx).abs() > half || (u.z - mz).abs() > half)
    }
    /// `nearMissAt(p, u, ax, az, bx, bz)` (`near`: the round's set; `big`, `ammo`: the round's)
    #[allow(clippy::too_many_arguments)]
    fn near_miss_at(
        &mut self,
        near: &mut Option<Vec<u64>>,
        big: bool,
        ammo: &str,
        k: usize,
        ax: f64,
        az: f64,
        bx: f64,
        bz: f64,
    ) {
        let u = &self.units[k];
        let Some(b) = u.b else { return };
        if !u.alive {
            return;
        }
        let (cx, cz) = (u.x - ax, u.z - az);
        let l2 = or(pow(bx - ax, 2.0) + pow(bz - az, 2.0), 1.0);
        let kk = clamp((cx * (bx - ax) + cz * (bz - az)) / l2, 0.0, 1.0);
        let dd = hypot2(ax + (bx - ax) * kk - u.x, az + (bz - az) * kk - u.z);
        let marine = u.kind == GsKind::Marine;
        if dd > (if marine { 3.0 } else { 2.5 }) {
            return;
        }
        let id = u.id;
        let set = near.get_or_insert_with(Vec::new);
        if set.contains(&id) {
            return;
        }
        set.push(id);
        if marine {
            let kx = if big {
                0.6
            } else if ammo == "mg" || ammo == "needle" {
                0.14
            } else {
                0.1
            };
            let GroundSim { battles, units, .. } = self;
            battles[b].mar.near_miss(id, kx, units);
        } else {
            self.battles[b].rw.near_miss(id, if big { 0.4 } else { 0.12 });
        }
    }
    /// `groundT(a, b)`: the terrain (and on a ready battle map its obstacles) along a segment: t or -1.
    fn ground_t(&self, a: [f64; 3], b: [f64; 3]) -> f64 {
        let (ax, ay, az, bx, by, bz) = (a[0], a[1], a[2], b[0], b[1], b[2]);
        if let Some(i) = self.maps.at((ax + bx) / 2.0, (az + bz) / 2.0)
            && let Some(m) = self.maps.map(i)
            && m.ready
        {
            return m.with_world(&*self.terrain.0, |w| w.raycast(ax, ay, az, bx, by, bz)).map_or(-1.0, |r| r.t);
        }
        let l = hypot2(bx - ax, bz - az);
        let n = max(1.0, (l / 3.0).ceil());
        let mut i = 1.0;
        while i <= n {
            let t = i / n;
            let (x, z, y) = (ax + (bx - ax) * t, az + (bz - az) * t, ay + (by - ay) * t);
            if y < max((self.terrain.0)(x, z), 0.0) {
                return t;
            }
            i += 1.0;
        }
        -1.0
    }
    /// `applyHit(u, h, hp)`: a hit-info on a unit.
    pub fn apply_hit(&mut self, k: usize, h: &crate::runaway::hit::Hit, hp: f64, dice: &mut dyn Dice) -> HitRes {
        let u = &self.units[k];
        if u.kind == GsKind::Marine && u.mar().rich.is_some() {
            if !u.mar().body.st().alive {
                return HitRes { has_part: true, ..Default::default() };
            }
            let rv = u.mar().rich.as_ref().unwrap().st().clone();
            let hd = h.direction;
            if h.ty == HitType::Blast || h.ty == HitType::Frag || h.point.is_none() {
                let dist = clamp((1.0 - min(1.0, hp / 260.0)) * 9.0, 1.0, 12.0);
                let frags = {
                    let GroundSim { host, r, .. } = self;
                    host.fragment_hits(if hp > 200.0 { "M72" } else { "M406" }, dist, r, rv.stance == "prone")
                };
                let src = if h.weapon.is_empty() { "BLAST".to_string() } else { h.weapon.clone() };
                for mut f in frags {
                    f.source = Some(src.clone());
                    self.units[k].mar_mut().rich.as_mut().unwrap().hit(&f);
                }
                self.units[k].mar_mut().last_part = Some("blast".into());
            } else {
                let Some(pt) = h.point else { unreachable!() };
                let part = self.units[k].mar().body.part_at(pt);
                let spec = rich_hit(&h.weapon).unwrap_or((hp, 40.0, 1.2));
                let glance = part == "head" && hp <= 300.0 && self.rnd() < 0.4;
                let weapon = Some(h.weapon.clone());
                let rh = if glance {
                    RichHit {
                        kind: "blunt".into(),
                        part: Some(part.clone()),
                        dmg: spec.0 * 0.3,
                        source: weapon,
                        ..Default::default()
                    }
                } else {
                    RichHit {
                        kind: "bullet".into(),
                        part: Some(part.clone()),
                        dmg: if hp > 300.0 { hp } else { spec.0 },
                        pen: Some(spec.1),
                        bleed: Some(spec.2),
                        dir: Some([hd[0], hd[1], hd[2]]),
                        victim_yaw: Some(rv.yaw),
                        source: weapon,
                        range_m: None,
                    }
                };
                self.units[k].mar_mut().rich.as_mut().unwrap().hit(&rh);
                self.units[k].mar_mut().last_part = Some(part);
            }
            self.rich_state(k);
            let m = self.units[k].mar();
            return HitRes {
                part: m.last_part.clone(),
                has_part: true,
                pen: Some(true),
                kia: Some(!m.body.st().alive),
            };
        }
        if u.kind == GsKind::Marine {
            if !u.mar().body.st().alive {
                return HitRes { has_part: true, ..Default::default() };
            }
            let was_able = u.mar().body.st().able;
            let hin = BodyHitIn {
                point: h.point,
                hp,
                kind: if h.ty == HitType::Blast || h.ty == HitType::Frag { "blast" } else { "bullet" },
                why: if h.weapon.is_empty() { None } else { Some(h.weapon.clone()) },
            };
            let r = self.units[k].mar_mut().body.hit(&hin);
            let (id, b) = (self.units[k].id, self.units[k].b);
            let (x, y, z) = (self.units[k].x, self.units[k].y, self.units[k].z);
            let able = self.units[k].mar().body.st().able;
            let kind = if r.kia {
                Some("kia")
            } else if r.wia || (was_able && !able) {
                Some("wia")
            } else {
                None
            };
            if let Some(kind) = kind {
                if r.kia {
                    self.stats.kia += 1.0;
                } else {
                    self.stats.wia += 1.0;
                }
                if let Some(b) = b {
                    let GroundSim { battles, units, .. } = self;
                    battles[b].mar.casualty(id, kind, units);
                }
                let f = vec![
                    ("id", n(id as f64)),
                    ("x", n(x)),
                    ("y", n(y)),
                    ("z", n(z)),
                    ("part", os(&r.part)),
                    ("I", self.isle_ev(b)),
                ];
                self.ev(kind, f);
            }
            self.sync(k);
            return HitRes { part: r.part, has_part: true, pen: Some(true), kia: Some(r.kia) };
        }
        let mut hin = h.as_input();
        if u.lite && u.kind == GsKind::Strider && hin.part.is_none() {
            const P: [&str; 7] = ["thorax", "stomach", "legL", "legR", "armL", "armR", "head"];
            hin.part = Some(P[(self.rnd() * 7.0).floor() as usize].into());
        }
        let res = match &mut self.units[k].rw_mut().sim {
            GsSim::Strider(s) => {
                let (p, _, pen) = s.hit(&hin, dice);
                HitRes {
                    part: p.map(|p| strider::PART_NAMES[p].to_string()),
                    has_part: true,
                    pen: Some(pen),
                    kia: None,
                }
            }
            GsSim::Hover(s) => match s.hit(&hin, None, dice) {
                Some((p, _, pen)) => HitRes { part: Some(p), has_part: true, pen: Some(pen), kia: None },
                None => HitRes::default(),
            },
            GsSim::Mbt(s) => match s.hit::<dyn Ground>(&hin, dice) {
                Some((p, _, pen)) => HitRes { part: Some(p), has_part: true, pen: Some(pen), kia: None },
                None => HitRes::default(),
            },
            GsSim::MbtTrack(s) => match s.hit::<dyn TrackEnv>(&hin, dice) {
                Some((p, _, pen)) => HitRes { part: Some(p), has_part: true, pen: Some(pen), kia: None },
                None => HitRes::default(),
            },
        };
        if !self.sim_alive(k) && self.units[k].alive {
            self.killed(k);
        }
        res
    }
    fn hit_ev(&mut self, x: f64, y: f64, z: f64, k: usize, r: &HitRes, ammo: &str, side: u8, war: bool) {
        let u = &self.units[k];
        let mut f = vec![("x", n(x)), ("y", n(y)), ("z", n(z)), ("id", n(u.id as f64)), ("kind", s(u.kind.name()))];
        if r.has_part {
            f.push(("part", os(&r.part)));
        }
        if let Some(p) = r.pen {
            f.push(("pen", Ev::B(p)));
        }
        f.push(("ammo", s(ammo)));
        f.push(("side", n(side as f64)));
        if war {
            f.push(("war", Ev::B(true)));
        }
        self.ev("hit", f);
    }
    fn gw_hit(ammo: &str, vel: [f64; 3], point: [f64; 3], side: u8, src: Option<u64>) -> crate::runaway::hit::Hit {
        let (calibre, mass, velocity, ty, pen) = gw_ammo(ammo).unwrap();
        normalize_hit(&HitIn {
            calibre: Some(calibre),
            mass: Some(mass),
            velocity: Some(velocity),
            vel: Some(vel),
            point: Some(point),
            ty: Some(ty),
            pen,
            side: Some(side),
            weapon: Some(ammo.into()),
            src,
            ..Default::default()
        })
    }
    /// `projStep(dt)`
    fn proj_step(&mut self, dt: f64, hooks: &mut dyn GsHooks, dice: &mut dyn Dice) {
        let mut i = self.proj.len();
        while i > 0 {
            i -= 1;
            self.proj[i].life -= dt;
            let (ax, ay, az) = (self.proj[i].x, self.proj[i].y, self.proj[i].z);
            if self.proj[i].rest {
                self.proj[i].fuse -= dt;
                if self.proj[i].fuse <= 0.0 {
                    let p = self.proj[i].clone();
                    self.explode(&p, p.x, p.y, p.z, None, hooks, dice);
                    self.proj.remove(i);
                }
                continue;
            }
            let (bx, by, bz);
            {
                let p = &mut self.proj[i];
                p.vy -= 9.81 * dt;
                bx = ax + p.vx * dt;
                by = ay + p.vy * dt;
                bz = az + p.vz * dt;
            }
            let (pa, pb) = ([ax, ay, az], [bx, by, bz]);
            if (self.proj[i].heat || self.proj[i].gl) && self.proj[i].side == 1 && self.pd_intercept(bx, by, bz) {
                self.proj.remove(i);
                continue;
            }
            enum What {
                Ground,
                Unit(usize),
                Ext,
            }
            let mut hit_t = 2.0;
            let mut what: Option<What> = None;
            let gt = self.ground_t(pa, pb);
            if gt >= 0.0 {
                hit_t = gt;
                what = Some(What::Ground);
            }
            let side = self.proj[i].side;
            for k in 0..self.units.len() {
                if !self.candidate(k, side, ax, az, bx, bz, 0.0) {
                    continue;
                }
                let t = self.unit_t(k, pa, pb, 0.0);
                if t >= 0.0 && t < hit_t && (self.units[k].alive || self.units[k].kind == GsKind::Strider) {
                    hit_t = t;
                    what = Some(What::Unit(k));
                } else if t < 0.0 {
                    let mut near = self.proj[i].near.take();
                    let (big, ammo) = (self.proj[i].big, self.proj[i].ammo);
                    self.near_miss_at(&mut near, big, ammo, k, ax, az, bx, bz);
                    self.proj[i].near = near;
                }
            }
            if side == 2
                && hooks.has_ext_seg()
                && let Some(t) = hooks.ext_seg(&self.proj[i], pa, pb, self.maps.at((ax + bx) / 2.0, (az + bz) / 2.0))
                && t < hit_t
            {
                hit_t = t;
                what = Some(What::Ext);
            }
            if hit_t <= 1.0 {
                let p = self.proj[i].clone();
                let (hx, hy, hz) = (ax + (bx - ax) * hit_t, ay + (by - ay) * hit_t, az + (bz - az) * hit_t);
                let sp = hypot3(p.vx, p.vy, p.vz);
                if p.frag {
                    let kk = min(2.0, sp * 0.12);
                    let hl = or(hypot2(p.vx, p.vz), 1.0);
                    let (rxp, rzp) = (hx + p.vx / hl * kk, hz + p.vz / hl * kk);
                    let y = self.h_at(rxp, rzp) + 0.05;
                    let q = &mut self.proj[i];
                    q.x = rxp;
                    q.z = rzp;
                    q.y = y;
                    q.vx = 0.0;
                    q.vy = 0.0;
                    q.vz = 0.0;
                    q.rest = true;
                    if q.fuse <= 0.0 {
                        let q = q.clone();
                        self.explode(&q, q.x, q.y, q.z, None, hooks, dice);
                        self.proj.remove(i);
                    }
                    continue;
                }
                let what = what.unwrap();
                let mut direct = None;
                match what {
                    What::Unit(k) => {
                        let h = Self::gw_hit(p.ammo, [p.vx, p.vy, p.vz], [hx, hy, hz], p.side, Some(p.src));
                        let hp = rw_hurt(p.ammo).map_or(60.0, |h| h[0]);
                        let r = self.apply_hit(k, &h, hp, dice);
                        self.stats.hits[p.side as usize - 1] += 1.0;
                        self.hit_ev(hx, hy, hz, k, &r, p.ammo, p.side, false);
                        let u = &self.units[k];
                        if let Some(b) = u.b
                            && u.kind != GsKind::Marine
                        {
                            let id = u.id;
                            self.battles[b].rw.near_miss(id, 0.3);
                        }
                        direct = Some(self.units[k].id);
                    }
                    What::Ext => hooks.ext_apply(hx, hy, hz),
                    What::Ground => {}
                }
                if p.heat || p.big || p.gl {
                    self.explode(&p, hx, hy, hz, direct, hooks, dice);
                } else {
                    let f = vec![
                        ("x", n(hx)),
                        ("y", n(hy)),
                        ("z", n(hz)),
                        ("ammo", s(p.ammo)),
                        ("unit", Ev::B(direct.is_some())),
                        ("ground", Ev::B(matches!(what, What::Ground))),
                        ("side", n(p.side as f64)),
                    ];
                    self.ev("impact", f);
                }
                self.proj.remove(i);
                continue;
            }
            {
                let p = &mut self.proj[i];
                p.x = bx;
                p.y = by;
                p.z = bz;
            }
            if self.proj[i].frag {
                self.proj[i].fuse -= dt;
                if self.proj[i].fuse <= 0.0 {
                    let p = self.proj[i].clone();
                    self.explode(&p, bx, by, bz, None, hooks, dice);
                    self.proj.remove(i);
                    continue;
                }
            }
            if self.proj[i].gl && self.proj[i].life <= 0.0 {
                let p = self.proj[i].clone();
                self.explode(&p, bx, by, bz, None, hooks, dice);
                self.proj.remove(i);
                continue;
            }
            if self.proj[i].life <= 0.0 || self.proj[i].y < -20.0 {
                self.proj.remove(i);
            }
        }
    }
    /// `pdIntercept(x, y, z)`: an RW-7's flechette burst at an incoming rocket.
    pub fn pd_intercept(&mut self, x: f64, y: f64, z: f64) -> bool {
        for k in 0..self.units.len() {
            let u = &self.units[k];
            if u.kind != GsKind::Hovertank || !u.alive {
                continue;
            }
            let GsSim::Hover(s) = &u.rw().sim else { continue };
            if !(s.pd_cool <= 0.0 && s.hp.pd > 0.0) {
                continue;
            }
            let d = hypot3(x - u.x, y - u.y - 1.5, z - u.z);
            if d < 45.0 && d > 6.0 {
                let (id, ux, uy, uz) = (u.id, u.x, u.y, u.z);
                if let GsSim::Hover(s) = &mut self.units[k].rw_mut().sim {
                    s.pd_cool = 1.4;
                }
                let ok = self.rnd() < 0.55;
                self.ev(
                    "pd",
                    vec![
                        ("id", n(id as f64)),
                        ("x", n(x)),
                        ("y", n(y)),
                        ("z", n(z)),
                        ("ok", Ev::B(ok)),
                        ("from", Ev::A(vec![ux, uy + 2.4, uz])),
                    ],
                );
                return ok;
            }
        }
        false
    }
    /// `explode(p, x, y, z, direct)`
    #[allow(clippy::too_many_arguments)]
    fn explode(
        &mut self,
        p: &GsProj,
        x: f64,
        y: f64,
        z: f64,
        direct: Option<u64>,
        hooks: &mut dyn GsHooks,
        dice: &mut dyn Dice,
    ) {
        let big = if p.frag {
            0.5
        } else if p.gl {
            0.45
        } else if p.heat {
            1.0
        } else {
            0.75
        };
        self.ev(
            "blast",
            vec![
                ("x", n(x)),
                ("y", n(y)),
                ("z", n(z)),
                ("big", n(big)),
                ("ammo", s(p.ammo)),
                ("side", n(p.side as f64)),
            ],
        );
        let r = if p.frag {
            6.0
        } else if p.gl {
            5.0
        } else {
            7.0
        };
        self.blast(x, y, z, r, big, p.side, direct, dice);
        if p.side == 2 && hooks.has_ext_blast() {
            hooks.ext_blast(x, y, z, if p.big { 7.0 } else { 5.0 }, big, p.side);
        }
    }
    /// `GS.blast(x, y, z, r, power, side, direct)`
    #[allow(clippy::too_many_arguments)]
    pub fn blast(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        r: f64,
        power: f64,
        side: u8,
        direct: Option<u64>,
        dice: &mut dyn Dice,
    ) {
        for k in 0..self.units.len() {
            if !self.candidate(k, side, x - r, z - r, x + r, z + r, 4.0) {
                continue;
            }
            let u = &self.units[k];
            if !u.alive || Some(u.id) == direct {
                continue;
            }
            let dd = hypot3(u.x - x, u.y + 1.0 - y, u.z - z);
            let marine = u.kind == GsKind::Marine;
            let reach = if marine { r * 1.3 } else { r };
            if dd > reach + or(u.kind.rad(), 1.0) * 0.5 {
                continue;
            }
            let kk = clamp(1.0 - dd / (reach + 0.5), 0.05, 1.0);
            let dx = (u.x - x) / or(dd, 1.0);
            let dz = (u.z - z) / or(dd, 1.0);
            let kind = u.kind;
            let h = if marine {
                crate::runaway::hit::Hit {
                    calibre: 0.0,
                    mass: 0.0,
                    velocity: 0.0,
                    energy: 0.0,
                    direction: [0.0, 0.0, -1.0],
                    part: None,
                    point: None,
                    ty: HitType::Blast,
                    pen: 0.0,
                    impulse: 0.0,
                    side: 0,
                    weapon: String::new(),
                    src: None,
                }
            } else if kind == GsKind::Strider {
                normalize_hit(&HitIn {
                    ty: Some(HitType::Blast),
                    energy: Some(9000.0 * kk * power),
                    impulse: Some(260.0 * kk * power),
                    direction: Some([dx, 0.3, dz]),
                    part: Some("stomach".into()),
                    side: Some(side),
                    ..Default::default()
                })
            } else {
                normalize_hit(&HitIn {
                    ty: Some(HitType::Blast),
                    energy: Some(30000.0 * kk * power),
                    impulse: Some(400.0 * kk * power),
                    direction: Some([dx, -0.5, dz]),
                    part: Some("top".into()),
                    side: Some(side),
                    ..Default::default()
                })
            };
            self.apply_hit(k, &h, if marine { 260.0 * power * kk } else { 0.0 }, dice);
            let u = &self.units[k];
            if let Some(b) = u.b {
                let id = u.id;
                if marine {
                    let GroundSim { battles, units, .. } = self;
                    battles[b].mar.near_miss(id, 0.6 * kk + 0.2, units);
                } else {
                    self.battles[b].rw.near_miss(id, 0.5 * kk);
                }
            }
        }
        // suppression a bit further out
        for b in 0..self.battles.len() {
            let i = self.islands[self.battles[b].isle];
            if hypot2(i.x - x, i.z - z) >= i.r + 80.0 {
                continue;
            }
            let snd = Sound { x, y, z, loud: 600.0, side, kind: "blast".into(), src: None, t: 0.0 };
            self.battles[b].rw.hear(snd.clone());
            self.battles[b].mar.hear(&snd);
            for id in self.battles[b].units.clone() {
                let Some(k) = self.ix(id) else { continue };
                let u = &self.units[k];
                if !(u.alive && u.side != side) {
                    continue;
                }
                let dd = hypot2(u.x - x, u.z - z);
                if dd < r * 2.5 && dd > r {
                    if u.kind == GsKind::Marine {
                        let GroundSim { battles, units, .. } = self;
                        battles[b].mar.near_miss(id, 0.25, units);
                    } else {
                        self.battles[b].rw.near_miss(id, 0.15);
                    }
                }
            }
        }
    }

    // --------------------------------------------------------------------------------------------- the war's rounds
    /// `GS.segHit(side, ammo, a, b, hp, pad)`: a war.js round's path this frame against the ground units.
    #[allow(clippy::too_many_arguments)]
    pub fn seg_hit(
        &mut self,
        side: u8,
        ammo: &str,
        a: [f64; 3],
        b: [f64; 3],
        hp: Option<f64>,
        pad: f64,
        dice: &mut dyn Dice,
    ) -> Option<SegHit> {
        let (ax, az, bx, bz) = (a[0], a[2], b[0], b[2]);
        let (mut best, mut bt) = (None, 2.0);
        for k in 0..self.units.len() {
            if !self.candidate(k, side, ax, az, bx, bz, pad + 2.0) {
                continue;
            }
            let t = self.unit_t(k, a, b, pad);
            if t >= 0.0 && t < bt && self.units[k].alive {
                bt = t;
                best = Some(k);
            } else if t < 0.0 && self.units[k].b.is_some() {
                let mut near = None;
                self.near_miss_at(&mut near, false, ammo, k, ax, az, bx, bz);
            }
        }
        let k = best?;
        let (x, y, z) = (a[0] + (b[0] - a[0]) * bt, a[1] + (b[1] - a[1]) * bt, a[2] + (b[2] - a[2]) * bt);
        let am = if gw_ammo(ammo).is_some() { ammo_name(ammo) } else { "m60" };
        // (src 'war': the machines' hit does not read it)
        let mut h = Self::gw_hit(am, [b[0] - a[0], b[1] - a[1], b[2] - a[2]], [x, y, z], side, None);
        h.weapon = ammo.into();
        let r = self.apply_hit(k, &h, hp.unwrap_or(60.0), dice);
        self.stats.war_hits[side as usize - 1] += 1.0;
        self.hit_ev(x, y, z, k, &r, ammo, side, true);
        Some(SegHit { t: bt, unit: self.units[k].id, x, y, z })
    }
    /// `GS.hearWar(x, y, z, side, loud = 350, src = 'player')`.
    pub fn hear_war(&mut self, x: f64, y: f64, z: f64, side: u8, loud: f64, src: KnowId) {
        for b in 0..self.battles.len() {
            let i = self.islands[self.battles[b].isle];
            if !self.battles[b].units.is_empty() && hypot2(i.x - x, i.z - z) < i.r + loud {
                let snd = Sound { x, y, z, loud, side, kind: "shot".into(), src: Some(src.clone()), t: 0.0 };
                self.battles[b].rw.hear(snd.clone());
                self.battles[b].mar.hear(&snd);
            }
        }
    }
    /// `GS.hitUnit(side, ammo, u, x, y, z, dir, hp)`: the player's own rounds.
    #[allow(clippy::too_many_arguments)]
    pub fn hit_unit(
        &mut self,
        side: u8,
        ammo: &str,
        id: u64,
        p: [f64; 3],
        dir: [f64; 3],
        hp: Option<f64>,
        dice: &mut dyn Dice,
    ) -> HitRes {
        let k = self.ix(id).unwrap();
        let am = if gw_ammo(ammo).is_some() { ammo_name(ammo) } else { "m16" };
        let v = gw_ammo(am).unwrap().2;
        let mut h = Self::gw_hit(am, [dir[0] * v, dir[1] * v, dir[2] * v], p, side, None);
        h.weapon = ammo.into();
        let r = self.apply_hit(k, &h, hp.unwrap_or(60.0), dice);
        self.stats.war_hits[side as usize - 1] += 1.0;
        self.hit_ev(p[0], p[1], p[2], k, &r, ammo, side, true);
        let u = &self.units[k];
        if let Some(b) = u.b
            && u.kind != GsKind::Marine
        {
            self.battles[b].rw.near_miss(id, 0.3);
        }
        r
    }
    /// `GS.casualties(x, z, r)`: the wounded of side 1 within r.
    pub fn casualties(&self, x: f64, z: f64, r: f64) -> Vec<u64> {
        self.units
            .iter()
            .filter(|u| {
                u.kind == GsKind::Marine && u.alive && !u.mar().able && !u.mar().evac && hypot2(u.x - x, u.z - z) < r
            })
            .map(|u| u.id)
            .collect()
    }
    /// `GS.evacuate(u)`: out of the battle, alive.
    pub fn evacuate(&mut self, id: u64) {
        let Some(k) = self.ix(id) else { return };
        self.units[k].mar_mut().evac = true;
        self.stats.evac += 1.0;
        let u = self.units.remove(k);
        if let Some(b) = u.b
            && let Some(j) = self.battles[b].units.iter().position(|x| *x == id)
        {
            self.battles[b].units.remove(j);
        }
        // (`u.squad.members.splice(...)`: the squad's member list is the Marine AI's)
        if let Some(b) = u.b {
            self.battles[b].mar.unit_gone(&u, u.squad.as_deref());
        }
        let f = |e: &'static str, gs: &mut GroundSim| {
            let fl = vec![("id", n(id as f64)), ("x", n(u.x)), ("y", n(u.y)), ("z", n(u.z)), ("u", n(id as f64))];
            gs.ev(e, if e == "evac" { fl } else { vec![("id", n(id as f64)), ("u", n(id as f64))] });
        };
        f("evac", self);
        f("remove", self);
    }
    /// `GS.reset()`
    pub fn reset(&mut self) {
        self.battles.clear();
        self.units.clear();
        self.proj.clear();
        self.events.clear();
        self.time = 0.0;
    }
}

/// Field care's view of the ground war during a step (`createFieldCare`'s callbacks, the host's `patients`).
pub struct Care<'a> {
    pub gs: &'a mut GroundSim,
    pub hooks: &'a mut dyn GsHooks,
}
impl CareHost for Care<'_> {
    fn kill(&mut self, id: u64, why: &str) {
        self.gs.care_kill(id, why)
    }
    fn rtd(&mut self, id: u64, k: f64) -> bool {
        self.gs.care_rtd(id, k)
    }
    fn drag(&mut self, id: u64, x: f64, z: f64, yaw: f64) {
        self.gs.place(id, x, z, Some(yaw), None);
    }
    fn carry(&mut self, id: u64, m: Option<u64>, from: Option<u64>) {
        self.gs.care_carry(id, m, from)
    }
    fn ev(&mut self, e: &'static str, f: Vec<(&'static str, Ev)>) {
        self.gs.ev(e, f);
    }
    fn kit_of(&mut self, id: u64) -> u64 {
        let k = self.gs.ix(id).unwrap();
        self.gs.kit_of(k)
    }
    fn patients(&mut self, island: u64) {
        if self.hooks.has_patients() {
            self.hooks.patients(island);
        }
    }
    fn rng(&mut self) -> &mut Mulberry32 {
        &mut self.gs.r
    }
    fn units_mut(&mut self) -> &mut Vec<GsUnit> {
        &mut self.gs.units
    }
    fn marine_ai(&mut self, b: usize) -> Option<&mut super::infantry::InfantryAi> {
        self.gs.battles[b].mar.infantry_mut()
    }
    fn island_pad(&self, b: usize) -> [f64; 2] {
        self.gs.islands[self.gs.battles[b].isle].pad
    }
    fn h_at(&self, x: f64, z: f64) -> f64 {
        self.gs.h_at(x, z)
    }
    fn world_at(&self, x: f64, z: f64, f: &mut dyn FnMut(&World)) -> bool {
        match self.gs.maps.at(x, z) {
            Some(k) if self.gs.maps.has(k) && self.gs.maps.map(k).unwrap().ready => {
                self.gs.maps.map(k).unwrap().with_world(&*self.gs.terrain.0, |w| f(w));
                true
            }
            _ => false,
        }
    }
}

/// Field care's callbacks into the ground war (`kill`, `rtd`, `carry`).
impl GroundSim {
    pub fn care_kill(&mut self, id: u64, why: &str) {
        let Some(k) = self.ix(id) else { return };
        {
            let m = self.units[k].mar_mut();
            let b = m.body.st_mut();
            b.alive = false;
            b.able = false;
            b.why = why.into();
            if let Some(r) = m.rich.as_mut() {
                r.st_mut().dead = true;
            }
        }
        self.stats.kia += 1.0;
        self.stats.dow += 1.0;
        self.units[k].mar_mut().rich_prev = Some("dead".into());
        let u = &self.units[k];
        let f = vec![
            ("id", n(id as f64)),
            ("x", n(u.x)),
            ("y", n(u.y)),
            ("z", n(u.z)),
            ("part", s("wounds")),
            ("dow", Ev::B(true)),
            ("I", self.isle_ev(u.b)),
        ];
        self.ev("kia", f);
        self.sync(k);
    }
    pub fn care_rtd(&mut self, id: u64, kk: f64) -> bool {
        let Some(k) = self.ix(id) else { return false };
        let b = self.units[k].mar().body.st().clone();
        let tot = b.tot();
        if tot < kk
            || b.hp_of("legL") <= 0.0
            || b.hp_of("legR") <= 0.0
            || b.hp_of("armR") <= 0.0
            || b.hp_of("thorax") <= 0.0
            || b.hp_of("stomach") <= 0.0
        {
            return false;
        }
        {
            let bs = self.units[k].mar_mut().body.st_mut();
            bs.able = true;
            bs.wounded = 1.0 - tot;
        }
        self.stats.rtd += 1.0;
        let u = &self.units[k];
        let f = vec![("id", n(id as f64)), ("x", n(u.x)), ("y", n(u.y)), ("z", n(u.z))];
        self.ev("rtd", f);
        self.sync(k);
        true
    }
    pub fn care_carry(&mut self, id: u64, m: Option<u64>, from: Option<u64>) {
        let Some(k) = self.ix(id) else { return };
        match m {
            Some(mid) => {
                if let Some(c) = self.units[k].mar_mut().cas.as_mut() {
                    c.carry = Some(mid);
                }
                let mk = self.ix(mid).unwrap();
                let (x, z, yaw) = (self.units[mk].x, self.units[mk].z, self.units[mk].yaw);
                self.place(id, x, z, Some(yaw), None);
            }
            None => {
                if let Some(c) = self.units[k].mar_mut().cas.as_mut() {
                    c.carry = None;
                }
                if let Some(fid) = from {
                    let fk = self.ix(fid).unwrap();
                    let (fx, fz, fy) = (self.units[fk].x, self.units[fk].z, self.units[fk].yaw);
                    self.place(id, fx - sin(fy) * 1.0, fz - cos(fy) * 1.0, Some(fy + PI), None);
                }
            }
        }
    }
}
