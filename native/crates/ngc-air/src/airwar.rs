//! game/js/units/air/airwar.js `createAirWar`: the air war's sim-flown aircraft hooked into war.js. Our F-14A escorts
//! (command 4: through the deck crew's queue to the catapult, CAP over the ALBATROSS or an ordered island, intercept,
//! dogfight, bingo, pattern, trap) and the RUNAWAY's air arm (RW-4 SHRIKE fighters off the KRAKEN, an MQ-9 REAPER
//! spotting for SHAHED salvos launched from their islands). Every aircraft is a flight model flown by the AI pilot
//! ([`Pilot`], which owns its airframe: the JS's `u.sim` is `u.ai.a`); the SHAHED is a point mass ([`Shahed`]).
//!
//! **Who owns the units.** As in the JS, a unit in `W.units` is the war's: the program keeps it and hands it to
//! [`AirWar::update`] (`W.air.update(u, dt, pl)`) and to [`AirWar::deck_attach`] / [`AirWar::deck_on_spot`]. A unit
//! waiting outside the war (an escort below deck, a SHAHED on its rail: `AW.pending`) is the air war's
//! ([`AirWar::pending`]); `activate` moves it into the war ([`AirWarWorld::activate`]) and `deactivate` takes it
//! back ([`AirWarWorld::deactivate`]). Everything else the rules read or ask of the war, the deck crew (naval
//! deckops.js) and main.js's ctx is [`AirWarWorld`]; `W.units` as the rules read it is a list of [`UnitView`]s.
//!
//! **The deck crew's queue.** `W.deck.request` (the naval domain's `DeckOps::request`) may spot the jet at once;
//! [`AirWarWorld::deck_request`] answers whether it did, and the air war runs the JS's `onSpot` itself. Later calls of
//! the deck's callbacks are the program's to route: `attach` -> [`AirWar::deck_attach`], `onSpot` ->
//! [`AirWar::deck_on_spot`], `onUnspot` -> [`AirWar::deck_on_unspot`], `onAirborne` -> [`AirWar::deck_on_airborne`],
//! `onCancel` -> [`AirWar::deck_on_cancel`] (a cancel the air war asks for itself, `W.deck.cancel(u.deckE, 'LOST')`,
//! runs its `onCancel` inline: [`AirWarWorld::deck_cancel`] must not call it again).
//!
//! Not here (the program's): the models (`buildTomcatModel`, `mergeUnit`, `buildShrikeModel`, ...: `mesh`, `parts`,
//! the scene), `pose`'s mesh, exhaust and vapour particles (they read the model: no dice), `A.lights`, the drone's
//! mesh, `AW.sound` (airsound.js; its WebAudio noise draws a die per source, outside the rules).

use crate::airframe::{Airframe, Carrier, Ctl, Dead, Env};
use crate::pilot::{Contact, DeckPos, Pilot, PilotEnv, PilotOpts, PilotParams, Point, Ship, Shot, State, pilots};
use crate::rwfm::{REAPER_STATIONS, SHRIKE_STATIONS, Shahed, create_reaper_sim, create_shrike_sim, shahed_guide};
use crate::tomcat::{create_tomcat_sim, station};
use crate::{SurfVel, max, min};
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, v8_sort};
use ngc_core::three::Vector3;
use std::f64::consts::PI;

/// `AIR`: the air war's numbers.
pub mod air {
    pub const ESCORT_MAX: usize = 3;
    pub const FUEL_X: f64 = 8.0;
    pub const SHRIKE_MAX: usize = 4;
    pub const CAT_GAP: f64 = 6.0;
}
/// The id the player stands for among the foes (`AW.playerFoe`: `{ player: true, air: true, type: 'PLAYER', r: 3 }`).
pub const PLAYER_FOE: u64 = u64::MAX;

/// `u.type` of the air war's units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirKind {
    Escort,
    Shrike,
    Reaper,
    Shahed,
    /// sim/strike.js's AI Hornets (the war's strike jets, flown here: airwar.js has no branch for them)
    Strike,
}
impl AirKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AirKind::Escort => "escort",
            AirKind::Shrike => "shrike",
            AirKind::Reaper => "reaper",
            AirKind::Shahed => "shahed",
            AirKind::Strike => "strike",
        }
    }
    pub fn parse(s: &str) -> AirKind {
        match s {
            "escort" => AirKind::Escort,
            "shrike" => AirKind::Shrike,
            "reaper" => AirKind::Reaper,
            "shahed" => AirKind::Shahed,
            "strike" => AirKind::Strike,
            _ => panic!("air kind {s}"),
        }
    }
    /// `AIR.HP[type]`
    pub fn hp(self) -> f64 {
        match self {
            AirKind::Escort => 4.0,
            AirKind::Shrike => 2.0,
            AirKind::Reaper => 3.0,
            AirKind::Shahed => 1.0,
            // (strike.js STRIKE.HP)
            AirKind::Strike => 4.0,
        }
    }
    /// `AIR.R[type]`
    pub fn r(self) -> f64 {
        match self {
            AirKind::Escort => 4.5,
            AirKind::Shrike => 3.5,
            AirKind::Reaper => 5.0,
            AirKind::Shahed => 2.0,
            // (strike.js STRIKE.R)
            AirKind::Strike => 4.5,
        }
    }
    /// `AIR.COST[type]` (the escort's is war.js's `H.COST_ESCORT`)
    pub fn cost(self) -> f64 {
        match self {
            AirKind::Shrike => 30.0,
            AirKind::Reaper => 20.0,
            AirKind::Shahed => 6.0,
            AirKind::Escort => f64::NAN,
            AirKind::Strike => f64::NAN,
        }
    }
}

/// An island's pad (`I.pad`: x, the pad's height h, z).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    pub x: f64,
    pub h: f64,
    pub z: f64,
}
/// `u.cap`: the island an escort holds CAP over (`I && I.pad ? I : null`).
#[derive(Clone, Debug, PartialEq)]
pub struct CapIsland {
    pub name: String,
    pub pad: Pad,
}
/// `enemyBase()`: the KRAKEN's deck 40 m up, or over IRONHOLD's pad (`ship`: the KRAKEN's id).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Base {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub ship: Option<u64>,
}
/// A salvo's target (`u.tgt`): a ship (its live position: `ship`), else a point (`island`: the island's name).
#[derive(Clone, Debug, PartialEq)]
pub struct SalvoTgt {
    pub ship: Option<u64>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub island: Option<String>,
}
/// `P.anchor` as the air war sets it: a fixed point, or a ship's position object (`W.carrier.p`: the JS anchor moves
/// with her; the pilot's copy is refreshed from [`AirWarWorld::ship`] before each of its updates).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    Fixed(Point),
    Ship(u64),
}

/// One of the air war's units (the war's `u` with the air war's fields).
#[derive(Clone, Debug)]
pub struct AirUnit {
    /// The war's id for the JS object.
    pub id: u64,
    pub kind: AirKind,
    pub side: i32,
    /// `u.ai` (and `u.sim` = `u.ai.a`); `None` for a SHAHED
    pub ai: Option<Pilot>,
    /// `u.drone`
    pub drone: Option<Shahed>,
    pub yaw: f64,
    pub hp: f64,
    pub hp_max: f64,
    pub r: f64,
    /// `u.cd`, `u.ph` (`undefined` for a SHAHED)
    pub cd: Option<f64>,
    pub ph: Option<f64>,
    pub name: String,
    pub cap: Option<CapIsland>,
    pub decoys: Option<f64>,
    pub home: Option<Base>,
    pub tgt: Option<SalvoTgt>,
    pub delay: Option<f64>,
    /// `u.deckE`: the deck crew's entry
    pub deck_e: Option<u64>,
    /// `opts.what` of the deck launch (the attach's feed line)
    pub deck_what: Option<String>,
    /// where the pilot's anchor comes from (see [`Anchor`])
    pub anchor: Option<Anchor>,
    pub cat_t: Option<f64>,
    pub turn_t: Option<f64>,
    pub rec_t: Option<f64>,
    pub going_home: bool,
    pub ejected: bool,
    pub dying: bool,
    pub dead: bool,
    pub gone: bool,
    pub stowed: bool,
    pub told_down: bool,
}
impl AirUnit {
    /// `u.p` (the airframe's or the drone's position)
    pub fn p(&self) -> Vector3 {
        match (&self.ai, &self.drone) {
            (Some(p), _) => p.a.pos,
            (None, Some(d)) => d.pos,
            _ => Vector3::ZERO,
        }
    }
    /// `u.v`
    pub fn v(&self) -> Vector3 {
        match (&self.ai, &self.drone) {
            (Some(p), _) => p.a.vel,
            (None, Some(d)) => d.vel,
            _ => Vector3::ZERO,
        }
    }
    fn v_mut(&mut self) -> &mut Vector3 {
        match (&mut self.ai, &mut self.drone) {
            (Some(p), _) => &mut p.a.vel,
            (None, Some(d)) => &mut d.vel,
            _ => panic!("a unit without a body"),
        }
    }
    fn sim(&self) -> &Airframe {
        &self.ai.as_ref().expect("a sim-flown unit").a
    }
    fn sim_mut(&mut self) -> &mut Airframe {
        &mut self.ai.as_mut().expect("a sim-flown unit").a
    }
    /// `addSimUnit(type, side, A, pilot, model, extra)`'s object (the `ph` die drawn by the caller).
    fn sim_unit(id: u64, kind: AirKind, side: i32, mut ai: Pilot, ph: f64, name: String) -> AirUnit {
        ai.unit = Some(id as usize);
        AirUnit {
            id,
            kind,
            side,
            ai: Some(ai),
            drone: None,
            yaw: 0.0,
            hp: kind.hp(),
            hp_max: kind.hp(),
            r: kind.r(),
            cd: Some(0.0),
            ph: Some(ph),
            name,
            cap: None,
            decoys: None,
            home: None,
            tgt: None,
            delay: None,
            deck_e: None,
            deck_what: None,
            anchor: None,
            cat_t: None,
            turn_t: None,
            rec_t: None,
            going_home: false,
            ejected: false,
            dying: false,
            dead: false,
            gone: false,
            stowed: false,
            told_down: false,
        }
    }
}

/// A unit of `W.units` as the rules read it (the foes the pilots see, the counts, the recovery check).
#[derive(Clone, Debug, PartialEq)]
pub struct UnitView {
    pub id: u64,
    pub side: i32,
    /// `u.type`
    pub ty: String,
    pub p: Vector3,
    pub v: Vector3,
    /// `!!u.dims` (a ship)
    pub dims: bool,
    pub dead: bool,
    pub dying: bool,
    pub gone: bool,
    pub air: bool,
    /// `u.ai?.needsLane`
    pub needs_lane: bool,
}
/// A round of `W.proj` the pilots see (`kind === 'aam'` only).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aam {
    pub id: u64,
    pub side: i32,
    pub p: Vector3,
    pub v: Vector3,
    /// `b.tgt` (a unit's id, [`PLAYER_FOE`])
    pub tgt: Option<u64>,
}
/// A ship as the rules read it (`W.carrier`, `W.enemyCarrier`, `W.shipAt`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WShip {
    pub id: u64,
    pub side: i32,
    pub p: Vector3,
    pub yaw: f64,
    pub v: Vector3,
    pub speed: f64,
    /// `c.w || 0`
    pub w: f64,
    pub att: Option<(f64, f64)>,
    /// `c.sinking !== undefined`
    pub sinking: bool,
    /// `c.sky && c.sky.up`
    pub sky_up: bool,
    /// `c.recoveryTurn` (the air war's own mark on the ship)
    pub recovery_turn: Option<f64>,
}
/// An island as `think` / `salvo` / `enemyBase` read it.
#[derive(Clone, Debug, PartialEq)]
pub struct WIsland {
    pub name: String,
    pub owner: i32,
    pub kind: String,
    pub x: f64,
    pub z: f64,
    pub pad: Pad,
    /// `I.structs`: (x, y, z, dead, kind)
    pub structs: Vec<(f64, f64, f64, bool, String)>,
}
/// `AW.pl`: the player as the enemy sees him.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerView {
    pub alive: bool,
    pub in_cave: bool,
    pub pos: Vector3,
    pub vel: Vector3,
}
/// What `W.deck.request` answered: the entry and whether it spotted the jet at once (`onSpot` inside the request).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeckReply {
    pub entry: u64,
    pub spotted: bool,
}
/// What the deck's `onAirborne` / `onCancel` ask of the caller of `deckLaunch` (`opts.onAirborne` / `opts.onCancel`:
/// strike.js's; the air war's own escorts have none).
#[derive(Clone, Debug, PartialEq)]
pub enum DeckNews {
    Airborne(u64),
    Cancelled(u64, String),
}

/// war.js's `W`, its hooks `H` and main.js's ctx as the air war reads and calls them.
pub trait AirWarWorld {
    // ---- ctx
    fn terrain_h(&self, x: f64, z: f64) -> f64;
    fn is_water(&self, x: f64, z: f64) -> bool;
    /// `Math.random()`
    fn rnd(&mut self) -> f64;
    /// Particles and flashes: `fx.add.spawn` ('add'), `fx.mix.spawn` ('mix'), `fx.flash` ('flash'), `fx.trail`
    /// ('trail'), `fx.explode` ('explode': x, y, z, size, debris, crater, fire). The dice are drawn by the caller.
    fn fx(&mut self, _kind: &str, _args: &[f64]) {}
    /// `sfx.catShot`, `sfx.thump`, `sfx.noiseBurst`, `sfx.missile`, `sfx.rocket`
    fn sfx(&mut self, _kind: &str, _args: &[f64]) {}
    /// `ctx.nav` exists; `ctx.nav.lineClear(x0, z0, x1, z1)`
    fn has_nav(&self) -> bool {
        false
    }
    fn nav_line_clear(&self, _x0: f64, _z0: f64, _x1: f64, _z1: f64) -> bool {
        true
    }
    /// `ctx.addScore?.(n)`
    fn add_score(&mut self, _n: f64) {}
    // ---- H (war.js's hooks)
    /// `shoot(kind, side, x, y, z, vx, vy, vz, life, extra)`: 'jb' (jet cannon) or 'aam' (`aam`: the target's id and the
    /// round's speed: `{ tgt, age: 0, spd }`).
    #[allow(clippy::too_many_arguments)]
    fn shoot(&mut self, kind: &str, side: i32, p: Vector3, v: Vector3, life: f64, aam: Option<(Option<u64>, f64)>);
    /// (scale1, `Scale::Real`) A round on real ballistics (the war tags it). Default: [`AirWarWorld::shoot`] with the
    /// ball's lifetime.
    fn shoot_ball(&mut self, kind: &str, side: i32, p: Vector3, v: Vector3, ball: crate::rounds::Ball) {
        self.shoot(kind, side, p, v, crate::rounds::life(ball), None);
    }
    /// `damage(ship, amount, kind)`
    fn damage(&mut self, ship: u64, amount: f64, kind: f64);
    /// `blast(x, y, z, r, dmg, side)`
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: f64);
    /// `hear(x, y, z, r)`: how loud a sound there is at the ear (0: out of earshot)
    fn hear(&mut self, x: f64, y: f64, z: f64, r: f64) -> f64;
    /// `boomAt(x, y, z, s)`
    fn boom_at(&mut self, x: f64, y: f64, z: f64, s: f64);
    fn feed(&mut self, msg: &str, kind: &str);
    /// `CARRIER.DECK`: the deck's height over a carrier's origin
    fn carrier_deck(&self) -> f64;
    /// `H.COST_ESCORT`
    fn cost_escort(&self) -> f64;
    // ---- W
    /// `W.time`
    fn time(&self) -> f64;
    /// `W.deckY(x, z)` / `W.deckY(x, z, pad)`
    fn deck_y(&self, x: f64, z: f64, pad: Option<f64>) -> f64;
    /// `W.surfVel(x, z)`
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel>;
    /// `W.carrier` (side 1) / `W.enemyCarrier` (side 2), sinking or not
    fn ship(&self, side: i32) -> Option<WShip>;
    /// A ship by id (`AW.spot.ship`, a salvo's target ship): the object the JS still holds
    fn ship_by_id(&self, id: u64) -> Option<WShip>;
    /// Mark the ALBATROSS's `recoveryTurn`.
    fn set_recovery_turn(&mut self, id: u64, t: f64);
    /// `W.deckAt` exists (the live deck: `W.deckAt(c, x, z)`)
    fn has_deck_at(&self) -> bool {
        false
    }
    fn deck_at(&self, _ship: u64, _x: f64, _z: f64) -> f64 {
        f64::NAN
    }
    /// `W.shipAt(x, z)`
    fn ship_at(&self, x: f64, z: f64) -> Option<WShip>;
    /// `W.units` in order
    fn units(&self) -> Vec<UnitView>;
    /// `W.units.includes(u)`
    fn in_units(&self, id: u64) -> bool;
    /// The war's air-war units in `W.units` order (`frame`'s news: `u.toldDown`); the war sets `toldDown` on its other
    /// aircraft itself.
    fn air_units_mut(&mut self) -> Vec<&mut AirUnit>;
    /// `W.proj`'s air-to-air rounds
    fn aams(&self) -> Vec<Aam>;
    /// (sim5) A missile a pilot still holds (`PL.threat`) that has left `W.proj`, as it last was: the JS's pilot holds
    /// the object and reads it, stale, until its next think lets go. None (the default): no such missile.
    fn held_aam(&self, _id: u64) -> Option<Aam> {
        None
    }
    /// (sim5) A unit a pilot still holds as its threat (`PL.threat`) that has left `W.units` (removed dead, or
    /// deactivated), as it last was (the JS's pilot reads the object). None (the default): no such unit.
    fn held_unit(&self, _id: u64) -> Option<UnitView> {
        None
    }
    /// `activate(u)`: into `W.units` (and the scene)
    fn activate(&mut self, u: AirUnit);
    /// `deactivate(u)`: out of `W.units` (and the scene)
    fn deactivate(&mut self, id: u64) -> Option<AirUnit>;
    /// `W.islands`
    fn islands(&self) -> Vec<WIsland>;
    /// `W.P.mat` (side 1) / `W.E.mat` (side 2)
    fn mat(&mut self, side: i32) -> &mut f64;
    /// `W.spendable ? W.spendable(side) : W.E.mat`
    fn spendable(&self, side: i32) -> f64;
    /// `!W.allow || W.allow(side, key)`
    fn allow(&self, _side: i32, _key: &str) -> bool {
        true
    }
    /// `W.gateMsg(side, key)`
    fn gate_msg(&self, _side: i32, _key: &str) -> String {
        String::new()
    }
    /// `W.orderCarrier(x, z)`
    fn order_carrier(&mut self, x: f64, z: f64);
    /// `W.deckHooks?.recovery?.()`
    fn deck_recovery(&mut self) -> bool {
        false
    }
    // ---- W.deck (naval deckops.js)
    /// `W.deck` exists
    fn has_deck(&self) -> bool;
    /// `W.deck.deckClear()`
    fn deck_clear(&self) -> String;
    /// `W.deck.wantT = W.time`
    fn want_deck(&mut self);
    /// `W.deck.request({ name, A, kind, ... })` (the deck may spot the jet: `A.tow`)
    fn deck_request(&mut self, name: &str, kind: &str, a: &mut Airframe) -> DeckReply;
    /// `e.state` of an entry ('hangar', 'spot', ...)
    fn deck_state(&self, e: u64) -> String;
    /// `W.deck.place(e)` (`None`: `undefined`, which the JS's `indexOf` puts at 0)
    fn deck_place(&self, e: Option<u64>) -> f64;
    /// `W.deck.cancel(e, why)` without its `onCancel` (the air war runs it): out of the queue, `A.tow` cleared
    fn deck_cancel(&mut self, e: u64, why: &str, a: &mut Airframe);
    /// A new unit's id (the war's identity for the JS object)
    fn new_unit_id(&mut self) -> u64;
}

/// `AW`: the air war's state.
#[derive(Clone, Debug)]
pub struct AirWar {
    /// `AW.pending`: units waiting outside the war (in order)
    pub pending: Vec<AirUnit>,
    pub queue: f64,
    pub last_cat: f64,
    pub modex: f64,
    /// `AW.spot`: when and which ship the REAPER last spotted
    pub spot: Option<(f64, u64)>,
    pub shrike_t: f64,
    pub reaper_t: f64,
    pub shahed_t: f64,
    /// `AW.laneCheck` (`undefined` until the first frame)
    pub lane_check: Option<f64>,
    /// `AW.pl`
    pub pl: Option<PlayerView>,
    /// (scale1, a native option) The rounds' profile: on `Scale::Real` the AI F-14As fire the M61A1's M56 at
    /// 1,030 m/s on real ballistics and their pilots lead for it. The SHRIKE (fictional), the missiles (no open
    /// figures read) and every flight model keep the source rules.
    pub scale: crate::rounds::Scale,
}
impl Default for AirWar {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn rnd2<W: AirWarWorld + ?Sized>(w: &mut W, a: f64, b: f64) -> f64 {
    a + w.rnd() * (b - a)
}
#[inline]
fn hypot(a: f64, b: f64) -> f64 {
    m::hypot2(a, b)
}

/// The world as an airframe sim and the AI pilot of side `side` see it (`makeEnv(side)`), for one call.
struct AwEnv<'a, W: ?Sized> {
    w: &'a mut W,
    side: i32,
    /// `W.units` at the call (the unit flying is in it, as it was before the call)
    units: Vec<UnitView>,
    aams: Vec<Aam>,
    pl: Option<PlayerView>,
    /// the shooter (`A.unit`): its side and name
    me_side: i32,
    me_name: String,
    scale: crate::rounds::Scale,
}
fn ground<W: AirWarWorld + ?Sized>(w: &W, x: f64, z: f64) -> f64 {
    max(w.terrain_h(x, z), 0.0)
}
fn carrier_of<W: AirWarWorld + ?Sized>(w: &W, side: i32) -> Option<WShip> {
    w.ship(side).filter(|c| !c.sinking)
}
impl<W: AirWarWorld + ?Sized> AwEnv<'_, W> {
    fn contact_of(&self, u: &UnitView) -> Contact {
        Contact {
            id: u.id as usize,
            p: u.p,
            v: u.v,
            air: u.air,
            dead: u.dead,
            dying: u.dying,
            gone: u.gone,
            aam: false,
            tgt: None,
            type_name: Some(u.ty.clone()),
        }
    }
    fn player(&self) -> Option<Contact> {
        let pl = self.pl?;
        Some(Contact {
            id: PLAYER_FOE as usize,
            p: pl.pos,
            v: pl.vel,
            air: true,
            dead: false,
            dying: false,
            gone: false,
            aam: false,
            tgt: None,
            type_name: Some("PLAYER".into()),
        })
    }
    fn aam_of(b: &Aam) -> Contact {
        Contact {
            id: b.id as usize,
            p: b.p,
            v: b.v,
            air: false,
            dead: false,
            dying: false,
            gone: false,
            aam: true,
            tgt: b.tgt.map(|t| t as usize),
            type_name: None,
        }
    }
}
/// `(A.P.STATIONS || TSTATIONS)[st]` (`None`: undefined)
fn station_of(a: &Airframe, st: &str) -> Option<[f64; 3]> {
    match a.p.name {
        "SHRIKE" => SHRIKE_STATIONS.iter().find(|s| s.0 == st).map(|s| s.1),
        "REAPER" => REAPER_STATIONS.iter().find(|s| s.0 == st).map(|s| s.1),
        _ => station(st),
    }
}
impl<W: AirWarWorld + ?Sized> PilotEnv for AwEnv<'_, W> {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        let w = &*self.w;
        let gy = |x: f64, z: f64| max(max(w.terrain_h(x, z), 0.0), w.deck_y(x, z, None));
        let wa = |x: f64, z: f64| w.is_water(x, z) && w.deck_y(x, z, None) < -1e8;
        let sv = |x: f64, z: f64| w.surf_vel(x, z);
        let c = carrier_of(w, self.side);
        let deck = w.carrier_deck();
        let side = self.side;
        let da = c.map(|c| move |x: f64, z: f64| w.deck_at(c.id, x, z));
        let car = || {
            c.map(|c| Carrier {
                x: c.p.x,
                z: c.p.z,
                yaw: c.yaw,
                deck: deck + c.p.y,
                deck_at: if w.has_deck_at() { da.as_ref().map(|f| f as &dyn Fn(f64, f64) -> f64) } else { None },
                att: c.att,
                land_ang: if side == 1 { None } else { Some(0.0) },
            })
        };
        f(&Env { ground_y: &gy, water: Some(&wa), surf_vel: Some(&sv), carrier: Some(&car), mods: None })
    }
    fn has_terrain(&self) -> bool {
        true
    }
    fn terrain(&self, x: f64, z: f64) -> f64 {
        ground(&*self.w, x, z)
    }
    fn foes(&self, s: i32) -> Option<Vec<Contact>> {
        let mut out: Vec<Contact> = self
            .units
            .iter()
            .filter(|u| u.side != s && !u.dims && !u.dead && !u.dying && !u.gone)
            .map(|u| self.contact_of(u))
            .collect();
        if s == 2
            && let Some(pl) = self.pl
            && pl.alive
            && !pl.in_cave
        {
            out.extend(self.player());
        }
        Some(out)
    }
    fn missiles(&self, s: i32) -> Option<Vec<Contact>> {
        Some(self.aams.iter().filter(|b| b.side != s).map(Self::aam_of).collect())
    }
    fn contact(&self, id: usize) -> Contact {
        if id == PLAYER_FOE as usize {
            return self.player().expect("the player foe");
        }
        if let Some(u) = self.units.iter().find(|u| u.id as usize == id) {
            return self.contact_of(u);
        }
        if let Some(b) = self.aams.iter().find(|b| b.id as usize == id) {
            return Self::aam_of(b);
        }
        // (sim5) a missile or a unit the pilot holds that has left the war's lists: the JS reads the object it holds
        if let Some(b) = self.w.held_aam(id as u64) {
            return Self::aam_of(&b);
        }
        if let Some(u) = self.w.held_unit(id as u64) {
            return self.contact_of(&u);
        }
        panic!("contact {id}: not in W.units nor W.proj")
    }
    fn in_flight(&self, tgt: usize) -> Option<f64> {
        Some(self.aams.iter().filter(|b| b.tgt.map(|t| t as usize) == Some(tgt)).count() as f64)
    }
    fn can_fire(&self) -> bool {
        true
    }
    /// `fire(kind, A, st, tgt, Wp)`: the gun's rounds ('jb') with the muzzle's dispersion, the noise and the flash;
    /// a missile off its station ('aam'), the flash, the launch sound, our side's FOX call.
    fn fire(&mut self, kind: &'static str, a: &Airframe, store: Option<usize>, tgt: usize, wp: Shot) {
        let f = a.forward();
        let tgt = Some(tgt as u64);
        if kind == "gun" {
            let Shot::Gun(g) = wp else { panic!("the gun's shot") };
            let gp = a.world_point(station_of(a, "gun").unwrap_or([0.0, 0.0, -8.0]));
            let e = 0.006;
            let rx = rnd2(self.w, -e, e);
            let ry = rnd2(self.w, -e, e);
            let rz = rnd2(self.w, -e, e);
            let v = Vector3::new(
                (f.x + rx) * g.speed + a.vel.x,
                (f.y + ry) * g.speed + a.vel.y,
                (f.z + rz) * g.speed + a.vel.z,
            );
            if self.scale.real() && a.p.name == "TOMCAT" {
                // (scale1) the M56 (the pilot's `gun.speed` is the M56's on this scale: `AirWar::add_escort`)
                self.w.shoot_ball("jb", self.me_side, gp, v, crate::rounds::Ball::M56);
            } else {
                self.w.shoot("jb", self.me_side, gp, v, 1.2, None);
            }
            if self.w.hear(gp.x, gp.y, gp.z, 400.0) > 0.0 && self.w.rnd() < 0.25 {
                let h = self.w.hear(gp.x, gp.y, gp.z, 400.0);
                self.w.sfx("noiseBurst", &[1800.0, 500.0, 0.08, 0.08 * h]);
            }
            if self.w.rnd() < 0.4 {
                self.w.fx("flash", &[gp.x, gp.y, gp.z, 0.2]);
            }
            return;
        }
        let Shot::Missile(wp) = wp else { panic!("a missile's shot") };
        let st = match (&a.stores, store) {
            (crate::airframe::Stores::List(l), Some(i)) => l[i].st.clone(),
            _ => String::new(),
        };
        let sp = station_of(a, &st).unwrap_or([0.0, -1.0, 0.0]);
        let p = a.world_point(sp);
        let v = Vector3::new(f.x * wp.v0 + a.vel.x, f.y * wp.v0 + a.vel.y, f.z * wp.v0 + a.vel.z);
        self.w.shoot("aam", self.me_side, p, v, wp.life, Some((tgt, a.vel.length() + wp.v0)));
        self.w.fx("flash", &[p.x, p.y, p.z, 0.5]);
        if self.w.hear(p.x, p.y, p.z, 500.0) > 0.0 {
            self.w.sfx("missile", &[]);
        }
        if self.me_side == 1 {
            let call = if kind == "aim54" {
                "THREE"
            } else if kind == "aim7" {
                "ONE"
            } else {
                "TWO"
            };
            let msg = format!("{}: FOX {call}", self.me_name);
            self.w.feed(&msg, "");
        }
    }
    fn carrier(&self) -> Option<Ship> {
        let c = carrier_of(&*self.w, self.side)?;
        Some(Ship {
            x: c.p.x,
            z: c.p.z,
            yaw: c.yaw,
            deck: self.w.carrier_deck() + c.p.y,
            vx: Some(c.v.x),
            vz: Some(c.v.z),
            speed: Some(c.speed),
            w: Some(c.w),
            land_ang: if self.side == 1 { None } else { Some(0.0) },
        })
    }
    fn has_want_deck(&self) -> bool {
        self.side == 1
    }
    fn want_deck(&mut self) {
        if self.side == 1 && self.w.has_deck() {
            self.w.want_deck();
        }
    }
    fn deck_clear(&self) -> String {
        if self.side == 1 && self.w.has_deck() { self.w.deck_clear() } else { String::new() }
    }
}

/// The escort's radio calls worth a line in the feed (`createPilot(A, { onSay })` in `sendEscort`).
fn escort_call(msg: &str) -> Option<&'static str> {
    if msg.starts_with("RTB  BINGO") {
        Some("BINGO  -  RTB")
    } else if msg.starts_with("RTB  WINCHESTER") {
        Some("WINCHESTER  -  RTB")
    } else if msg.starts_with("WAVEOFF  BOLTER") {
        Some("BOLTER  -  GOING AROUND")
    } else if msg.starts_with("WAVEOFF") {
        Some("WAVE OFF  -  GOING AROUND")
    } else {
        None
    }
}
/// Feed the escort's calls said since `from` (the pilot's `said` count).
fn feed_calls<W: AirWarWorld + ?Sized>(w: &mut W, u: &AirUnit, from: u64) {
    if u.kind != AirKind::Escort {
        return;
    }
    let p = u.ai.as_ref().unwrap();
    let n = (p.said - from) as usize;
    let lines: Vec<String> = p.log[p.log.len().saturating_sub(n)..].iter().map(|l| l.msg.clone()).collect();
    for l in lines {
        if let Some(call) = escort_call(&l) {
            w.feed(&format!("{}: {call}", u.name), "");
        }
    }
}

/// `_idle`: the stick and throttles of a jet on a spot or under tow.
fn idle_ctl() -> Ctl {
    Ctl { pitch: 0.0, roll: 0.0, yaw: 0.0, throttle: vec![0.3, 0.3], brake_l: 1.0, brake_r: 1.0 }
}

impl AirWar {
    /// `createAirWar(W, ctx, H)`'s `AW`.
    pub fn new() -> AirWar {
        AirWar {
            pending: Vec::new(),
            queue: 0.0,
            last_cat: -99.0,
            modex: 200.0,
            spot: None,
            shrike_t: 330.0,
            reaper_t: 200.0,
            shahed_t: 280.0,
            lane_check: None,
            pl: None,
            scale: crate::rounds::Scale::Source,
        }
    }
    fn env<'a, W: AirWarWorld + ?Sized>(&self, w: &'a mut W, side: i32, me: &AirUnit) -> AwEnv<'a, W> {
        let units = w.units();
        let aams = w.aams();
        AwEnv { w, side, units, aams, pl: self.pl, me_side: me.side, me_name: me.name.clone(), scale: self.scale }
    }
    fn pending_idx(&self, id: u64) -> Option<usize> {
        self.pending.iter().position(|u| u.id == id)
    }
    /// A pending unit by id (the program's route for the deck's callbacks on a jet still in the hangar).
    pub fn pending_mut(&mut self, id: u64) -> Option<&mut AirUnit> {
        self.pending.iter_mut().find(|u| u.id == id)
    }
    /// `activate(u)`: out of `AW.pending` and into `W.units`.
    fn activate<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, id: u64) {
        if let Some(i) = self.pending_idx(id) {
            let u = self.pending.remove(i);
            if !w.in_units(id) {
                w.activate(u);
            }
        }
    }
    /// `deactivate(u)`: out of `W.units` and into `AW.pending`.
    fn deactivate<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, id: u64) {
        if let Some(u) = w.deactivate(id)
            && self.pending_idx(id).is_none()
        {
            self.pending.push(u);
        }
    }

    // ---------------------------------------------------------------- DECK OPS
    /// `AW.deckLaunch(u, { what })`: the jet goes through the deck crew's queue (the hangar until it is spotted, the
    /// director's tow to cat 1, then its own pilot on the cat). `u` is in `W.units` or already pending. Returns the
    /// entry.
    pub fn deck_launch<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, id: u64, what: &str) -> u64 {
        if w.in_units(id) {
            self.deactivate(w, id);
        }
        let i = self.pending_idx(id).expect("deckLaunch: a unit of the air war");
        let u = &mut self.pending[i];
        // (the JS sets the state first; `deactivate` / the push do not read it)
        u.ai.as_mut().unwrap().set(State::Deck, "");
        u.deck_what = Some(what.to_string());
        let (name, kind) = (u.name.clone(), u.kind.as_str());
        let old = u.deck_e;
        let r = w.deck_request(&name, kind, &mut u.ai.as_mut().unwrap().a);
        if r.spotted {
            // onSpot inside the request: `u.deckE` is not set yet (the JS reads the old value: `place(undefined)` = 0)
            self.activate(w, id);
            if w.deck_place(old) > 1.0 {
                let n = w.deck_place(old);
                w.feed(&format!("{name} SPOTTED  -  NUMBER {} FOR CAT 1", js_num_str(n)), "");
            }
        }
        self.set_deck_e(w, id, Some(r.entry));
        if w.deck_state(r.entry) != "hangar" {
            self.activate(w, id);
        }
        r.entry
    }
    fn set_deck_e<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, id: u64, e: Option<u64>) {
        if let Some(u) = self.pending_mut(id) {
            u.deck_e = e;
        } else if let Some(u) = w.air_units_mut().into_iter().find(|u| u.id == id) {
            u.deck_e = e;
        }
    }
    /// The deck's `attach(e)`: on the cat (`u.ai.launch(ENV[side])`), with the feed line.
    pub fn deck_attach<W: AirWarWorld + ?Sized>(&self, w: &mut W, u: &mut AirUnit) -> bool {
        let said = u.ai.as_ref().unwrap().said;
        let ok = {
            let env = self.env(w, u.side, u);
            u.ai.as_mut().unwrap().launch(&env)
        };
        feed_calls(w, u, said);
        if ok {
            let what = u.deck_what.clone().unwrap_or_else(|| "CAP".into());
            w.feed(&format!("{} ON CAT 1  -  {what}", u.name), "");
        }
        ok
    }
    /// The deck's `onSpot(e)` (after the request): into the war, the queue's number when not the first.
    pub fn deck_on_spot<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, id: u64) {
        let (name, e) = self.name_deck_e(w, id);
        self.activate(w, id);
        if w.deck_place(e) > 1.0 {
            let n = w.deck_place(e);
            w.feed(&format!("{name} SPOTTED  -  NUMBER {} FOR CAT 1", js_num_str(n)), "");
        }
    }
    fn name_deck_e<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, id: u64) -> (String, Option<u64>) {
        if let Some(u) = self.pending_mut(id) {
            return (u.name.clone(), u.deck_e);
        }
        w.air_units_mut().into_iter().find(|u| u.id == id).map_or((String::new(), None), |u| (u.name.clone(), u.deck_e))
    }
    /// The deck's `onUnspot(e)`: back down to the hangar.
    pub fn deck_on_unspot<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, id: u64) {
        self.deactivate(w, id);
    }
    /// The deck's `onAirborne(e)`: `u.deckE = null`, then the launch's `opts.onAirborne(u)`.
    pub fn deck_on_airborne<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, id: u64) -> DeckNews {
        self.set_deck_e(w, id, None);
        DeckNews::Airborne(id)
    }
    /// The deck's `onCancel(e, why)`: `u.deckE = null`; 'NO DECK' (the ship is gone) kills a jet still in the hangar;
    /// then the launch's `opts.onCancel(u, why)`.
    pub fn deck_on_cancel<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, id: u64, why: &str) -> DeckNews {
        self.set_deck_e(w, id, None);
        if why == "NO DECK" {
            // (out of AW.pending, dead: nothing holds a pending one after that)
            if let Some(i) = self.pending_idx(id) {
                self.pending.remove(i);
            } else if let Some(u) = w.air_units_mut().into_iter().find(|u| u.id == id) {
                u.dead = true;
            }
        }
        DeckNews::Cancelled(id, why.to_string())
    }
    /// `onDeck(u, dt)`: spotted or under tow, the engines turn at idle; lost there, out of the queue.
    fn on_deck<W: AirWarWorld + ?Sized>(&self, w: &mut W, u: &mut AirUnit, dt: f64) -> Option<DeckNews> {
        if u.dying || u.dead || u.sim().dead.is_some() {
            let e = u.deck_e.expect("onDeck: an entry");
            w.deck_cancel(e, "LOST", u.sim_mut());
            // (the entry's onCancel, inline: `u.deckE = null`, 'LOST' kills nothing more)
            u.deck_e = None;
            return Some(DeckNews::Cancelled(u.id, "LOST".into()));
        }
        let ctl = idle_ctl();
        {
            let env = self.env(w, u.side, u);
            let a = &mut u.ai.as_mut().unwrap().a;
            env.with_air(&mut |e| {
                a.step(dt, &ctl, e);
            });
        }
        self.pose(w, u);
        None
    }

    // ---------------------------------------------------------------- our escorts
    /// `AW.sendEscort(I)`: a TOMCAT off the ALBATROSS's deck for CAP over the ship or over island `cap` (one with a
    /// pad). The answer is the command's reply line.
    pub fn send_escort<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, cap: Option<CapIsland>) -> String {
        let Some(c) = carrier_of(w, 1) else { return "NO DECK TO LAUNCH FROM  -  THE ALBATROSS IS GONE".into() };
        let n = w.units().iter().filter(|u| u.ty == "escort" && !u.dead && !u.dying).count()
            + self.pending.iter().filter(|u| u.kind == AirKind::Escort).count();
        if !w.allow(1, "escort") {
            return w.gate_msg(1, "escort");
        }
        if n >= air::ESCORT_MAX {
            return "THREE TOMCATS ALREADY UP".into();
        }
        if *w.mat(1) < w.cost_escort() {
            return "NOT ENOUGH MATERIEL".into();
        }
        let ce = w.cost_escort();
        *w.mat(1) -= ce;
        self.modex += 1.0;
        let modex = if self.modex > 212.0 {
            self.modex = 201.0;
            201.0
        } else {
            self.modex
        };
        let a = create_tomcat_sim(9.0, Some(air::FUEL_X), Some(modex as u32));
        let name = format!("VICTORY {}", js_num_str(modex));
        let deck = w.carrier_deck();
        let mut p = Pilot::new(a, PilotOpts { side: Some(1), name: Some(name.clone()), ..PilotOpts::default() });
        if self.scale.real()
            && let Some(g) = p.t_.gun.as_mut()
        {
            // (scale1) the F-14A's M61A1 on Scale::Real: the pilot leads for the M56
            g.speed = crate::rounds::spec(crate::rounds::Ball::M56).mv;
            // (sim5) and from the M56's own flight (its drop and slowing: `rounds::aim`)
            g.ball = Some(crate::rounds::Ball::M56);
        }
        p.a.reset(c.p.x, deck + c.p.y, c.p.z, c.yaw, true, false, 0.0, 0.0);
        let ph = w.rnd() * 6.28;
        let id = w.new_unit_id();
        let mut u = AirUnit::sim_unit(id, AirKind::Escort, 1, p, ph, name);
        u.cap = cap.clone();
        u.decoys = Some(6.0);
        self.pending.push(u);
        let what = match &cap {
            Some(i) => format!("CAP {}", i.name),
            None => "CAP OVER THE SHIP".into(),
        };
        let e = self.deck_launch(w, id, &what);
        let place = w.deck_place(Some(e));
        let state = if w.deck_state(e) == "hangar" { "IN THE HANGAR" } else { "SPOTTED" };
        format!(
            "TOMCAT {} TO THE CAT  -  {state}  -  NUMBER {} FOR CAT 1  -  CAP OVER {}",
            js_num_str(modex),
            js_num_str(place),
            cap.map_or("THE ALBATROSS".to_string(), |i| i.name)
        )
    }
    /// `laneClear(c, yaw, max)`: open water ahead of the bow along heading `yaw`.
    fn lane_clear<W: AirWarWorld + ?Sized>(w: &W, c: &WShip, yaw: f64, maxd: f64) -> bool {
        let fx_ = -m::sin(yaw);
        let fz = -m::cos(yaw);
        let mut d = 60.0;
        while d <= maxd {
            if w.terrain_h(c.p.x + fx_ * d, c.p.z + fz * d) > -1.0 {
                return false;
            }
            d += 20.0;
        }
        true
    }
    /// `turnIntoClear(c)`: steam onto the nearest heading with a clear run.
    fn turn_into_clear<W: AirWarWorld + ?Sized>(w: &mut W, c: &WShip) {
        if c.sky_up {
            return;
        }
        for k in 1..=24 {
            for s in [1.0, -1.0] {
                let y = c.yaw + s * f64::from(k) * PI / 12.0;
                if Self::lane_clear(&*w, c, y, 700.0) {
                    w.order_carrier(c.p.x - m::sin(y) * 500.0, c.p.z - m::cos(y) * 500.0);
                    w.feed("ALBATROSS: TURNING INTO CLEAR WATER TO LAUNCH THE TOMCATS", "");
                    return;
                }
            }
        }
    }

    // ---------------------------------------------------------------- the RUNAWAY air arm
    /// `enemyBase()`: the KRAKEN's deck, or IRONHOLD.
    pub fn enemy_base<W: AirWarWorld + ?Sized>(w: &W) -> Base {
        if let Some(c) = carrier_of(w, 2) {
            return Base { x: c.p.x, y: w.carrier_deck() + c.p.y + 40.0, z: c.p.z, yaw: c.yaw, ship: Some(c.id) };
        }
        let isl = w.islands();
        let i = isl.iter().find(|i| i.name == "IRONHOLD").expect("IRONHOLD");
        Base { x: i.pad.x, y: i.pad.h + 60.0, z: i.pad.z, yaw: m::atan2(i.pad.x, i.pad.z), ship: None }
    }
    /// `W.carrier ? W.carrier.p : fallback` as an anchor.
    fn carrier_anchor<W: AirWarWorld + ?Sized>(w: &W, fallback: Point) -> Anchor {
        match w.ship(1) {
            Some(c) => Anchor::Ship(c.id),
            None => Anchor::Fixed(fallback),
        }
    }
    /// `AW.spawnShrike(at, anchor)`: two fighters off the KRAKEN's rail (or IRONHOLD's).
    pub fn spawn_shrike<W: AirWarWorld + ?Sized>(
        &mut self,
        w: &mut W,
        at: Option<Base>,
        anchor: Option<Anchor>,
    ) -> u64 {
        let b = at.unwrap_or_else(|| Self::enemy_base(&*w));
        let a = create_shrike_sim(9.0, Some(6.0));
        let mut p = Pilot::new(a, PilotOpts { side: Some(2), ..PilotOpts::default() });
        let x = b.x + rnd2(w, -20.0, 20.0);
        let z = b.z + rnd2(w, -20.0, 20.0);
        let alt = max(b.y, ground(&*w, b.x, b.z) + 60.0);
        p.a.reset(x, 0.0, z, b.yaw, true, true, 80.0, alt);
        for e in p.a.eng.iter_mut() {
            e.n = 0.95;
        }
        let anc = anchor.unwrap_or_else(|| Self::carrier_anchor(&*w, Point { x: b.x, y: Some(0.0), z: b.z }));
        p.anchor = Some(self.anchor_point(w, anc));
        p.spawn_air(State::Cap);
        w.fx("mix", &[b.x, b.y, b.z, 0.0, 2.0, 0.0, 3.0, 2.0, 6.0, 0.8, 0.9, 1.0, 0.5, -0.3, 1.2]);
        let ph = w.rnd() * 6.28;
        let id = w.new_unit_id();
        let mut u = AirUnit::sim_unit(id, AirKind::Shrike, 2, p, ph, "RW-4 SHRIKE".into());
        u.decoys = Some(2.0);
        u.home = Some(b);
        u.anchor = Some(anc);
        w.activate(u);
        id
    }
    /// `AW.spawnReaper(orbit)`: the drone that finds the ALBATROSS.
    pub fn spawn_reaper<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, orbit: Option<Anchor>) -> u64 {
        let b = Self::enemy_base(&*w);
        let a = create_reaper_sim(9.0, Some(3.0));
        let t = PilotParams { cap_alt: 230.0, cap_r: 260.0, ..pilots(a.p.name) };
        let mut p = Pilot::new(a, PilotOpts { side: Some(2), params: Some(t), ..PilotOpts::default() });
        let alt = max(b.y, ground(&*w, b.x, b.z) + 80.0);
        p.a.reset(b.x, 0.0, b.z, b.yaw, true, true, 28.0, alt);
        p.a.eng[0].n = 0.7;
        let anc = orbit.unwrap_or_else(|| Self::carrier_anchor(&*w, Point { x: 0.0, y: Some(0.0), z: 0.0 }));
        p.anchor = Some(self.anchor_point(w, anc));
        p.spawn_air(State::Patrol);
        let ph = w.rnd() * 6.28;
        let id = w.new_unit_id();
        let mut u = AirUnit::sim_unit(id, AirKind::Reaper, 2, p, ph, "MQ-9 REAPER".into());
        u.home = Some(b);
        u.anchor = Some(anc);
        w.activate(u);
        id
    }
    fn anchor_point<W: AirWarWorld + ?Sized>(&self, w: &W, a: Anchor) -> Point {
        match a {
            Anchor::Fixed(p) => p,
            Anchor::Ship(id) => {
                let p = w.ship_by_id(id).expect("the anchor's ship").p;
                Point { x: p.x, y: Some(p.y), z: p.z }
            }
        }
    }
    /// `AW.salvo(tgt, n, from)`: SHAHEDs off a rail on the enemy island nearest the target, 1.3 s apart.
    pub fn salvo<W: AirWarWorld + ?Sized>(
        &mut self,
        w: &mut W,
        tgt: SalvoTgt,
        n: usize,
        from: Option<WIsland>,
    ) -> Vec<u64> {
        let isl = from.or_else(|| {
            let mut own: Vec<WIsland> = w.islands().into_iter().filter(|i| i.owner == 2).collect();
            v8_sort(&mut own, |a, b| hypot(a.x - tgt.x, a.z - tgt.z) - hypot(b.x - tgt.x, b.z - tgt.z));
            own.into_iter().next()
        });
        let Some(isl) = isl else { return Vec::new() };
        let mut out = Vec::new();
        let nf = n as f64;
        for k in 0..n {
            let kf = k as f64;
            let mut d = Shahed::new(9.0);
            let x = isl.pad.x + 14.0;
            let z = isl.pad.z + 10.0 + kf * 3.0;
            d.launch(x, isl.pad.h + 2.0, z, m::atan2(tgt.x - x, -(tgt.z - z)) + (kf - (nf - 1.0) / 2.0) * 0.12, 0.35);
            let id = w.new_unit_id();
            self.pending.push(AirUnit {
                id,
                kind: AirKind::Shahed,
                side: 2,
                ai: None,
                drone: Some(d),
                yaw: 0.0,
                hp: 1.0,
                hp_max: 1.0,
                r: AirKind::Shahed.r(),
                cd: None,
                ph: None,
                name: "SHAHED".into(),
                cap: None,
                decoys: None,
                home: None,
                tgt: Some(tgt.clone()),
                delay: Some(0.2 + kf * 1.3),
                deck_e: None,
                deck_what: None,
                anchor: None,
                cat_t: None,
                turn_t: None,
                rec_t: None,
                going_home: false,
                ejected: false,
                dying: false,
                dead: false,
                gone: false,
                stowed: false,
                told_down: false,
            });
            out.push(id);
        }
        out
    }

    // ---------------------------------------------------------------- per unit
    /// `AW.update(u, dt, pl)`: one unit of the war with `u.sim` or `u.drone`. `Some` when the deck's queue dropped it
    /// (the launch's `opts.onCancel`).
    pub fn update<W: AirWarWorld + ?Sized>(
        &mut self,
        w: &mut W,
        u: &mut AirUnit,
        dt: f64,
        pl: PlayerView,
    ) -> Option<DeckNews> {
        self.pl = Some(pl);
        if u.drone.is_some() {
            self.update_shahed(w, u, dt);
            return None;
        }
        if u.deck_e.is_some() && u.sim().tow.is_some() {
            return self.on_deck(w, u, dt);
        }
        match u.kind {
            AirKind::Escort => {
                let c = carrier_of(&*w, 1);
                if u.ai.as_ref().unwrap().state == State::Cat {
                    u.cat_t = Some(u.cat_t.unwrap_or(0.0) + dt);
                    let clear = c.as_ref().is_some_and(|c| Self::lane_clear(&*w, c, c.yaw, 400.0));
                    u.sim_mut().cat_clear = Some(clear);
                    if !clear && let Some(c) = c.as_ref() {
                        let t = u.turn_t.unwrap_or(0.0) - dt;
                        u.turn_t = Some(t);
                        if t <= 0.0 {
                            u.turn_t = Some(12.0);
                            Self::turn_into_clear(w, c);
                        }
                    }
                }
                let anc = if let Some(cap) = &u.cap {
                    Some((cap.pad.x, cap.pad.h, cap.pad.z))
                } else {
                    c.as_ref().map(|c| (c.p.x, c.p.y, c.p.z))
                };
                if let Some((x, y, z)) = anc {
                    // `_anchor(u, x, y, z)`: the unit's own anchor object, y floored at 0
                    let a = Point { x, y: Some(max(0.0, y)), z };
                    u.anchor = Some(Anchor::Fixed(a));
                    u.ai.as_mut().unwrap().anchor = Some(a);
                }
                let a = u.sim();
                if a.fuel <= 0.0 && !u.ejected && !a.on_ground && a.eng.iter().all(|e| !e.run) {
                    u.ejected = true;
                    w.feed(&format!("{}: FLAMED OUT  -  CREW EJECTED", u.name), "bad");
                    u.hp = 0.0;
                    u.dying = true;
                    u.v_mut().y = 2.0;
                }
            }
            AirKind::Shrike | AirKind::Reaper => {
                let low = if u.kind == AirKind::Shrike { 220.0 } else { 120.0 };
                if u.sim().fuel < low && !u.going_home {
                    u.going_home = true;
                    let home = u.home.expect("a home");
                    let p = u.ai.as_mut().unwrap();
                    p.t_.radar = 0.0;
                    p.tgt = None;
                    let hp = Point { x: home.x, y: Some(home.y), z: home.z };
                    p.anchor = Some(hp);
                    u.anchor = Some(Anchor::Fixed(hp));
                    p.set(State::Cap, "HOME");
                }
                if u.going_home {
                    let (a, h) = (u.sim().pos, u.home.unwrap());
                    if hypot(a.x - h.x, a.z - h.z) < 260.0 {
                        u.dead = true;
                        u.stowed = true;
                        *w.mat(2) += u.kind.cost() * 0.5;
                        return None;
                    }
                }
                if u.kind == AirKind::Reaper {
                    self.spotting(w, u);
                }
            }
            AirKind::Shahed => {}
            AirKind::Strike => {}
        }
        // a live anchor (the carrier's position object) as the pilot reads it now
        if let Some(Anchor::Ship(id)) = u.anchor
            && let Some(s) = w.ship_by_id(id)
        {
            u.ai.as_mut().unwrap().anchor = Some(Point { x: s.p.x, y: Some(s.p.y), z: s.p.z });
        }
        let said = u.ai.as_ref().unwrap().said;
        {
            let mut env = self.env(w, u.side, u);
            u.ai.as_mut().unwrap().update(dt, &mut env);
        }
        feed_calls(w, u, said);
        if let Some(d) = u.sim().dead {
            u.dying = true;
            u.hp = 0.0;
            let v = u.v_mut();
            *v = v.multiply_scalar(0.3);
            if u.side == 1 {
                let how = if d == Dead::Water { "WENT IN THE WATER" } else { "CRASHED" };
                w.feed(&format!("{} {how}", u.name), "bad");
            }
        }
        let p = u.ai.as_ref().unwrap();
        if p.recovered && p.a.dead.is_none() && !u.dying {
            let t = u.rec_t.unwrap_or(0.0) + dt;
            u.rec_t = Some(t);
            if t > 2.5 {
                u.dead = true;
                u.stowed = true;
                let how = match &p.trapped {
                    Some(e) => format!("{} WIRE", e.wire.map_or("undefined".to_string(), |k| js_num_str(k as f64))),
                    None => "ON DECK".to_string(),
                };
                w.feed(&format!("{} RECOVERED  -  {how}", u.name), "good");
                *w.mat(1) += 15.0;
            }
        }
        self.pose(w, u);
        None
    }
    /// `pose(u, dt)` without the model: the damage smoke's die, the cat stroke's and the trap's sounds and the cat's
    /// steam (dice).
    fn pose<W: AirWarWorld + ?Sized>(&self, w: &mut W, u: &AirUnit) {
        if u.hp < u.hp_max * 0.5 && w.rnd() < 0.4 {
            let p = u.p();
            w.fx("trail", &[p.x, p.y, p.z, 0.9]);
        }
        let a = u.sim();
        for e in a.events.iter() {
            if e.e == "catshot" && w.hear(a.pos.x, a.pos.y, a.pos.z, 500.0) > 0.0 {
                w.sfx("catShot", &[]);
                for _ in 0..14 {
                    let x = a.pos.x + rnd2(w, -2.0, 2.0);
                    let y = a.pos.y - 1.5;
                    let z = a.pos.z + rnd2(w, -2.0, 2.0);
                    let vx = rnd2(w, -2.0, 2.0);
                    let vy = rnd2(w, 1.0, 4.0);
                    let vz = rnd2(w, -2.0, 2.0);
                    let s = rnd2(w, 1.0, 2.0);
                    w.fx("mix", &[x, y, z, vx, vy, vz, s, 1.0, 4.0, 0.95, 0.95, 0.95, 0.5, -0.5, 1.5, 0.5]);
                }
            }
            if e.e == "trap" && w.hear(a.pos.x, a.pos.y, a.pos.z, 400.0) > 0.0 {
                w.sfx("thump", &[0.6]);
            }
        }
    }
    /// `spotting(u)`: the REAPER over the ALBATROSS tells the enemy where she is.
    fn spotting<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, u: &AirUnit) {
        let Some(c) = carrier_of(&*w, 1) else { return };
        let p = u.p();
        let d = hypot(p.x - c.p.x, p.z - c.p.z);
        if d < 600.0 {
            if self.spot.is_none_or(|(t, _)| w.time() - t > 60.0) {
                w.feed("RADAR: ENEMY REAPER OVER THE ALBATROSS  -  SHE IS BEING SPOTTED", "bad");
            }
            self.spot = Some((w.time(), c.id));
        }
    }
    /// `updateShahed(u, dt)`: guided to its target; the warhead on the ground, the deck or the target.
    fn update_shahed<W: AirWarWorld + ?Sized>(&self, w: &mut W, u: &mut AirUnit, dt: f64) {
        let t = u.tgt.clone().expect("a salvo's target");
        let tp = match t.ship {
            Some(s) => {
                let sp = w.ship_by_id(s).expect("the target ship").p;
                Vector3::new(sp.x, w.carrier_deck() + sp.y + 1.0, sp.z)
            }
            None => Vector3::new(t.x, t.y, t.z),
        };
        let d = u.drone.as_mut().unwrap();
        {
            let wr = &*w;
            let g = |x: f64, z: f64| ground(wr, x, z);
            shahed_guide(d, tp, &g, 70.0, 380.0);
        }
        d.step(dt);
        if d.t < 2.5 {
            w.fx("add", &[d.pos.x, d.pos.y, d.pos.z, 0.0, 0.0, 0.0, 0.12, 0.8, 0.4, 1.0, 0.7, 0.3, 1.0]);
        }
        let floor = max(ground(&*w, d.pos.x, d.pos.z), w.deck_y(d.pos.x, d.pos.z, Some(2.0)));
        let there = hypot(d.pos.x - tp.x, d.pos.z - tp.z) < 5.0 && d.pos.y < tp.y + 4.0;
        if d.pos.y <= floor + 0.3 || there || d.t > 150.0 {
            let (x, y, z) = (d.pos.x, max(d.pos.y, floor), d.pos.z);
            let fire = if w.is_water(x, z) { 0.0 } else { 25.0 };
            w.fx("explode", &[x, y, z, 2.2, 6.0, 2.4, fire]);
            w.boom_at(x, y, z, 1.1);
            let ship =
                if w.deck_y(x, z, None) > 0.5 && y < w.deck_y(x, z, None) + 2.0 { w.ship_at(x, z) } else { None };
            if let Some(s) = ship
                && s.side == 1
                && !s.sinking
            {
                w.damage(s.id, 20.0, 2.0);
            }
            w.blast(x, y + 1.0, z, 10.0, 16.0, 2.0);
            u.dead = true;
        }
    }

    // ---------------------------------------------------------------- once a frame
    /// `AW.frame(dt, pl)`: the ALBATROSS turns for a clear recovery when a jet needs the lane; the news of aircraft
    /// down; SHAHEDs off their rails. (The air war's sound, `AW.sound.update`, is the program's.)
    pub fn frame<W: AirWarWorld + ?Sized>(&mut self, w: &mut W, dt: f64, pl: PlayerView) {
        self.pl = Some(pl);
        let lc = self.lane_check.unwrap_or(0.0) - dt;
        self.lane_check = Some(lc);
        if lc <= 0.0 {
            self.lane_check = Some(2.0);
            let c = carrier_of(&*w, 1);
            let wanted =
                w.units().iter().any(|u| u.side == 1 && !u.dead && !u.dying && u.needs_lane) || w.deck_recovery();
            if let Some(c) = c
                && wanted
                && !c.sky_up
                && w.time() - c.recovery_turn.unwrap_or(f64::NEG_INFINITY) >= 30.0
            {
                let yaw = {
                    let wr = &*w;
                    let th = |x: f64, z: f64| wr.terrain_h(x, z);
                    let nav = |x: f64, z: f64| !wr.has_nav() || wr.nav_line_clear(c.p.x, c.p.z, x, z);
                    crate::pilot::recovery_course(
                        DeckPos { x: c.p.x, z: c.p.z, yaw: c.yaw, deck: wr.carrier_deck() + c.p.y },
                        &th,
                        Some(&nav),
                    )
                };
                if let Some(yaw) = yaw {
                    let t = w.time();
                    w.set_recovery_turn(c.id, t);
                    w.order_carrier(c.p.x - m::sin(yaw) * 600.0, c.p.z - m::cos(yaw) * 600.0);
                    w.feed("ALBATROSS: TURNING FOR A CLEAR RECOVERY APPROACH", "");
                }
            }
        }
        let mut news: Vec<(String, &'static str, bool)> = Vec::new();
        for u in w.air_units_mut() {
            if u.dying && !u.told_down {
                u.told_down = true;
                match u.kind {
                    AirKind::Escort if !u.ejected => {
                        let how = if u.ai.as_ref().is_some_and(|p| p.a.dead.is_some()) {
                            "CRASHED"
                        } else {
                            "SHOT DOWN, CREW EJECTED"
                        };
                        news.push((format!("{} IS DOWN  -  {how}", u.name), "bad", false));
                    }
                    AirKind::Shrike => news.push(("SPLASH ONE SHRIKE".into(), "good", false)),
                    AirKind::Reaper => news.push(("ENEMY REAPER SHOT DOWN".into(), "good", true)),
                    _ => {}
                }
            }
        }
        for (msg, kind, score) in news {
            w.feed(&msg, kind);
            if score {
                w.add_score(300.0);
            }
        }
        let ids: Vec<u64> = self.pending.iter().map(|u| u.id).collect();
        for id in ids {
            let Some(i) = self.pending_idx(id) else { continue };
            let u = &mut self.pending[i];
            if u.drone.is_none() {
                continue;
            }
            let dl = u.delay.unwrap_or(f64::NAN) - dt;
            u.delay = Some(dl);
            if dl <= 0.0 {
                let dp = u.drone.as_ref().unwrap().pos;
                self.activate(w, id);
                if w.hear(dp.x, dp.y, dp.z, 400.0) > 0.0 {
                    w.sfx("rocket", &[]);
                }
                for _ in 0..8 {
                    let vx = rnd2(w, -2.0, 2.0);
                    let vy = rnd2(w, 0.0, 2.0);
                    let vz = rnd2(w, -2.0, 2.0);
                    let s = rnd2(w, 0.8, 1.6);
                    w.fx("mix", &[dp.x, dp.y, dp.z, vx, vy, vz, s, 1.2, 3.0, 0.85, 0.85, 0.85, 0.5, -0.2, 1.0, 0.4]);
                }
            }
        }
    }

    // ---------------------------------------------------------------- the enemy commander's air plans
    /// `AW.think(pl)`: every 2 s of the enemy commander: fighters to answer our Tomcats (and a sweep now and then), a
    /// REAPER to find the ALBATROSS, SHAHED salvos at the spotted ship or at one of our islands' buildings.
    pub fn think<W: AirWarWorld + ?Sized>(&mut self, w: &mut W) {
        let t = w.time();
        let alive = |w: &W, ty: &str| w.units().iter().filter(|u| u.ty == ty && !u.dead && !u.dying).count();
        let escorts = alive(&*w, "escort");
        let shrikes = alive(&*w, "shrike");
        self.shrike_t -= 2.0;
        if ((escorts > shrikes && t > 90.0) || self.shrike_t <= 0.0)
            && shrikes < air::SHRIKE_MAX
            && w.spendable(2) >= AirKind::Shrike.cost() * 2.0
            && w.allow(2, "shrike")
        {
            self.shrike_t = max(150.0, 260.0 - t / 10.0);
            *w.mat(2) -= AirKind::Shrike.cost() * 2.0;
            let b = Self::enemy_base(&*w);
            for i in 0..2 {
                let fi = f64::from(i);
                let anc = w.ship(1).map(|c| Anchor::Ship(c.id));
                self.spawn_shrike(w, Some(Base { x: b.x + fi * 30.0, z: b.z + fi * 30.0, ..b }), anc);
            }
            w.feed("RADAR: TWO RUNAWAY FIGHTERS (RW-4 SHRIKE) AIRBORNE", "bad");
        }
        self.reaper_t -= 2.0;
        if self.reaper_t <= 0.0
            && alive(&*w, "reaper") < 1
            && w.spendable(2) >= AirKind::Reaper.cost()
            && carrier_of(&*w, 1).is_some()
            && w.allow(2, "reaper")
        {
            self.reaper_t = 200.0;
            *w.mat(2) -= AirKind::Reaper.cost();
            let c = carrier_of(&*w, 1).unwrap();
            self.spawn_reaper(w, Some(Anchor::Ship(c.id)));
        }
        self.shahed_t -= 2.0;
        if self.shahed_t <= 0.0 && w.spendable(2) >= AirKind::Shahed.cost() * 4.0 && w.allow(2, "shahed") {
            self.shahed_t = max(110.0, 190.0 - t / 15.0);
            let deck = w.carrier_deck();
            let spotted = self.spot.and_then(|(st, id)| {
                let s = w.ship_by_id(id)?;
                (t - st < 40.0 && !s.sinking).then_some(s)
            });
            let tgt = if let Some(s) = spotted {
                Some(SalvoTgt { ship: Some(s.id), x: s.p.x, y: deck, z: s.p.z, island: None })
            } else {
                let ours: Vec<WIsland> = w.islands().into_iter().filter(|i| i.owner == 1 && i.kind != "hq").collect();
                let k = (w.rnd() * ours.len() as f64).floor();
                let i = ours.get(k as usize);
                i.and_then(|i| {
                    i.structs.iter().find(|s| !s.3 && s.4 != "aa").map(|s| SalvoTgt {
                        ship: None,
                        x: s.0,
                        y: s.1 + 2.0,
                        z: s.2,
                        island: Some(i.name.clone()),
                    })
                })
            };
            if let Some(tgt) = tgt {
                let n = min(3.0 + min(3.0, (t / 400.0).floor()), (w.spendable(2) / AirKind::Shahed.cost()).floor());
                let ship = tgt.ship.is_some();
                let isl = tgt.island.clone().unwrap_or_default();
                if !self.salvo(w, tgt, n as usize, None).is_empty() {
                    *w.mat(2) -= AirKind::Shahed.cost() * n;
                    let msg = if ship {
                        format!("RADAR: {} SHAHED DRONES INBOUND ON THE ALBATROSS", js_num_str(n))
                    } else {
                        format!("RADAR: {} SHAHED DRONES HEADING FOR {isl}", js_num_str(n))
                    };
                    w.feed(&msg, "bad");
                }
            }
        }
    }
    /// `AW.reset()` (the sound's silence is the program's).
    pub fn reset(&mut self) {
        self.pending.clear();
        self.queue = 0.0;
        self.last_cat = -99.0;
        self.spot = None;
        self.lane_check = Some(0.0);
        self.shrike_t = 330.0;
        self.reaper_t = 200.0;
        self.shahed_t = 280.0;
    }
}
