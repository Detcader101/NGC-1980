//! The air war on the war (eighth pass): war.js's `W.air.update(u, dt, pl)`, `W.air.frame(dt, pl)`, `W.air.think(pl)`
//! and the deck crew's callbacks answered by ngc-air's port of units/air/airwar.js ([`AirWar`]), with [`AwWar`] as its
//! [`AirWarWorld`] over the port's own [`War`] and the program's [`AwHooks`] (war.js's `createAirWar(W, ctx, { shoot,
//! damage, blast, hear, boomAt, feed, CARRIER, COST_ESCORT })`).
//!
//! **How a unit's pilot reaches the air war.** The war keeps its record of every unit ([`Unit`]: what its rules read:
//! the place, the hit points, the flags); the air war's own state of the units it flies (the pilot, which owns the
//! airframe, or the SHAHED's point mass, and the air war's fields) is ngc-air's [`AirUnit`], kept beside the war in
//! [`AirState::units`] under the same id. In the JS they are one object (`u.p` *is* `u.sim.pos`): each call copies the
//! war's record into the air units first ([`pull`]: the place, the velocity, the hit points and flags, `ph`, the decoys:
//! what the war's rounds, damage and the dying fall wrote) and the air units' back after ([`push`]). The war's strike
//! jets (sim/strike.js's HORNETs, flown by `AW.update` too) are air units of a kind airwar.js has no branch for:
//! `AirKind::Strike` (ninth pass; the eighth stood in `AirKind::Shahed` without a drone for it: [`STRIKE_KIND`]).
//! Nothing in the war's own code changes: every existing golden stands.
//!
//! What the war answers itself: the ground, the units, the rounds (`shoot` into `W.proj`, `damage`, `blast`), the
//! islands, the stores, the tech gate, the carrier's orders. What the program answers ([`AwHooks`]): the decks' motion
//! (ngc-naval), the listener, the sea lanes, the deck crew's queue (ngc-naval's `DeckOps`), the models' builds (their
//! dice), the ids of new units.

use ngc_air::SurfVel;
use ngc_air::airframe::Airframe;
use ngc_air::airwar::{
    Aam, AirKind, AirUnit, AirWar, AirWarWorld, DeckNews, DeckReply, PLAYER_FOE, Pad, PlayerView, UnitView, WIsland,
    WShip,
};
use ngc_core::dice::Dice;
use ngc_core::three::Vector3;

use crate::think::NavQueries;
use crate::tick::{HitT, TickHooks};
use crate::update::UpdateHooks;
use crate::war::{CARRIER_DECK, Player, Target, Unit, War};

/// The kind an air unit of the war's own strike wing goes by in ngc-air's air war (see the module's notes).
pub const STRIKE_KIND: AirKind = AirKind::Strike;

/// What the air war did to the war, as it did it (a trace for tests and logs).
#[derive(Clone, Debug, PartialEq)]
pub enum AirEvent<'a> {
    Shoot { kind: &'a str, side: i32, p: Vector3, v: Vector3, life: f64, aam: Option<(Option<u64>, f64)> },
    Damage { ship: u64, amount: f64, kind: f64 },
    Blast { p: [f64; 3], r: f64, dmg: f64, side: f64 },
    Feed { text: &'a str, kind: &'a str },
    Boom { p: [f64; 3], s: f64 },
    Score(f64),
    OrderCarrier { x: f64, z: f64 },
}

/// What the air war asks of the program beyond the war: the other domains.
pub trait AwHooks: UpdateHooks {
    /// `W.surfVel(x, z)` (ngc-naval).
    fn aw_surf_vel(&mut self, w: &War, x: f64, z: f64) -> Option<SurfVel>;
    /// A ship's speed, yaw rate and attitude (`c.speed`, `c.w`, `c.att`'s pitch and roll: ngc-naval's ship).
    fn aw_ship(&self, w: &War, id: u64) -> (f64, f64, Option<(f64, f64)>);
    /// `W.deckAt(c, x, z)` on ship `id` (ngc-naval).
    fn aw_deck_at(&mut self, w: &War, id: u64, x: f64, z: f64) -> f64;
    /// `hear(x, y, z, r)` (war.js: `max(0, 1 - |p - ear| / r)`).
    fn aw_hear(&mut self, x: f64, y: f64, z: f64, r: f64) -> f64;
    /// `ctx.nav` and `ctx.nav.lineClear(x0, z0, x1, z1)` (the sea lanes: ngc-world's nav).
    fn has_nav(&self) -> bool {
        true
    }
    fn nav_line_clear(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> bool;
    /// The deck crew's queue (ngc-naval's `DeckOps`): `deckClear()`, `wantT = t`, `request`, an entry's state, `place`,
    /// `cancel` (without its `onCancel`: the air war runs it).
    fn deck_clear(&mut self) -> String;
    /// `W.deckHooks?.recovery?.()`: the player's wingman needs the landing lane (main.js; none in SIM MODE).
    fn deck_recovery(&mut self) -> bool {
        false
    }
    fn want_deck(&mut self, t: f64);
    fn deck_request(&mut self, w: &War, name: &str, kind: &str, a: &mut Airframe) -> DeckReply;
    fn deck_state(&mut self, e: u64) -> String;
    fn deck_place(&mut self, e: Option<u64>) -> f64;
    fn deck_cancel(&mut self, e: u64, why: &str, a: &mut Airframe);
    /// The models' builds (`buildShrikeModel`, `buildReaperModel`, `buildShahedModel`, `buildTomcatModel`) draw their
    /// dice where the JS builds them: before the next die the air war draws or the next unit it makes. ngc-air's air
    /// war has no hook for a build: the program draws the dice of any build due here (none in SIM MODE).
    fn models_due(&mut self, _d: &mut dyn Dice) {}
    /// A new unit's id (the war's identity for the JS object).
    fn air_unit_id(&mut self, w: &War) -> u64 {
        w.units.iter().chain(&w.ghosts).chain(&w.gone).map(|u| u.id).max().unwrap_or(0) + 1
    }
    /// The id of `W.proj[i]` (an air-to-air round: the pilots name the missiles they dodge), whose own identity is
    /// `id` ([`crate::war::Proj::id`]). (sim5) By default [`AAM_ID_BASE`] + `id`: the round's identity, which a
    /// swap-remove in `updateProj` does not change (the JS's pilot holds the object). It was `AAM_ID_BASE + i` (the
    /// index) until sim5: a pilot's threat then named another missile, or none (the panic of seed 2 at 760 s).
    fn aam_id(&self, _i: usize, id: u64) -> u64 {
        AAM_ID_BASE + id
    }
    fn air_event(&mut self, _e: AirEvent<'_>) {}
}

/// Where the pilots' names for the missiles begin ([`AwHooks::aam_id`]): above every unit's id.
pub const AAM_ID_BASE: u64 = 1 << 40;

/// The air war's state beside the war: ngc-air's [`AirWar`], the units it flies that are in `W.units` (and the war's
/// strike jets) as [`AirUnit`]s, the carriers' recovery-turn marks (`c.recoveryTurn`).
#[derive(Clone, Debug, Default)]
pub struct AirState {
    pub aw: AirWar,
    pub units: Vec<AirUnit>,
    pub recovery_turn: Vec<(u64, f64)>,
    /// (ninth pass) the last records of units a pilot still targets that have left `W.units`: the JS's pilot holds the
    /// object and reads it (dead) until it lets go
    pub held: Vec<crate::war::Unit>,
    /// (sim5) The pilots' threats (`PL.threat`) as they last were, kept while a pilot holds them: a missile that has
    /// left `W.proj` (its record as `updateProj` left it: [`War::aams_gone`]) and a unit that has left `W.units` are
    /// read so (`AirWarWorld::held_aam`, `held_unit`), as the JS's pilot reads the object it holds until its next
    /// think (0.25 s) lets go.
    pub held_aams: Vec<Aam>,
    pub held_threats: Vec<crate::war::Unit>,
}

fn set_pv(u: &mut AirUnit, p: Vector3, v: Vector3) {
    if let Some(a) = u.ai.as_mut() {
        a.a.pos = p;
        a.a.vel = v;
    } else if let Some(d) = u.drone.as_mut() {
        d.pos = p;
        d.vel = v;
    }
}
/// The war's records into the air units (the JS's one object: what the war's rules wrote since).
pub fn pull(st: &mut AirState, w: &War) {
    for u in &mut st.units {
        let Some(r) = w.unit(u.id) else { continue };
        set_pv(u, r.p, r.v);
        u.yaw = r.yaw;
        u.hp = r.hp;
        u.hp_max = r.hp_max;
        u.dying = r.dying;
        u.dead = r.dead;
        u.gone = r.gone;
        u.stowed = r.stowed;
        u.decoys = r.decoys;
        if u.ph.is_some() || !r.ph.is_nan() {
            u.ph = Some(r.ph);
        }
    }
}
/// The air units back into the war's records.
pub fn push(st: &AirState, w: &mut War) {
    for u in &st.units {
        let Some(r) = w.unit_mut(u.id) else { continue };
        copy_into(r, u);
    }
}
fn copy_into(r: &mut Unit, u: &AirUnit) {
    r.p = u.p();
    r.v = u.v();
    r.yaw = u.yaw;
    r.hp = u.hp;
    r.hp_max = u.hp_max;
    r.dying = u.dying;
    r.dead = u.dead;
    r.gone = u.gone;
    r.stowed = u.stowed;
    r.decoys = u.decoys;
    r.ph = u.ph.unwrap_or(f64::NAN);
    if let Some(cd) = u.cd {
        r.cd = cd;
    }
}
/// A new war record for an air unit the air war puts into `W.units`.
fn unit_of(u: &AirUnit) -> Unit {
    let mut r = Unit {
        id: u.id,
        ty: u.kind.as_str().into(),
        side: u.side as u8,
        r: u.r,
        air: true,
        flown: true,
        cd: f64::NAN,
        ..Default::default()
    };
    copy_into(&mut r, u);
    r
}

/// The sea lanes through the program's hooks (war.js's `nav`).
struct Nav<'a>(&'a mut dyn AwHooks);
impl NavQueries for Nav<'_> {
    fn wet(&mut self, x: f64, z: f64) -> bool {
        self.0.wet(x, z)
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64) {
        self.0.nearest_water(x, z)
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        self.0.path(x0, z0, x1, z1)
    }
}

/// The air war's world over the war and the program's hooks, for one call.
pub struct AwWar<'a, 'b> {
    pub w: &'a mut War,
    pub h: std::cell::RefCell<&'a mut dyn AwHooks>,
    pub d: &'a mut (dyn Dice + 'b),
    pub units: &'a mut Vec<AirUnit>,
    pub recovery_turn: &'a mut Vec<(u64, f64)>,
    pub pl: &'a Player,
    pub held: &'a [crate::war::Unit],
    /// (sim5) [`AirState::held_aams`], [`AirState::held_threats`]
    pub held_aams: &'a [Aam],
    pub held_threats: &'a [crate::war::Unit],
}
impl AwWar<'_, '_> {
    fn view_of(&self, u: &crate::war::Unit) -> UnitView {
        UnitView {
            id: u.id,
            side: u.side as i32,
            ty: u.ty.clone(),
            p: u.p,
            v: u.v,
            dims: u.dims,
            dead: u.dead,
            dying: u.dying,
            gone: u.gone,
            air: u.air,
            needs_lane: self
                .units
                .iter()
                .find(|a| a.id == u.id)
                .and_then(|a| a.ai.as_ref())
                .is_some_and(|p| p.needs_lane),
        }
    }
    fn wship(&self, id: u64) -> Option<WShip> {
        let w = &*self.w;
        let c = w.unit(id).or_else(|| w.unit_or_ghost(id)).or_else(|| w.gone.iter().rev().find(|u| u.id == id))?;
        let (speed, yr, att) = self.h.borrow().aw_ship(w, id);
        Some(WShip {
            id,
            side: c.side as i32,
            p: c.p,
            yaw: c.yaw,
            v: c.v,
            speed,
            w: yr,
            att,
            sinking: c.sinking.is_some(),
            sky_up: c.sky.as_ref().is_some_and(|s| s.up),
            recovery_turn: self.recovery_turn.iter().find(|r| r.0 == id).map(|r| r.1),
        })
    }
}

impl AirWarWorld for AwWar<'_, '_> {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.h.borrow().terrain_h(x, z)
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.h.borrow().is_water(x, z)
    }
    fn rnd(&mut self) -> f64 {
        self.h.get_mut().models_due(self.d);
        self.d.random()
    }
    fn has_nav(&self) -> bool {
        self.h.borrow().has_nav()
    }
    fn nav_line_clear(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> bool {
        self.h.borrow_mut().nav_line_clear(x0, z0, x1, z1)
    }
    fn add_score(&mut self, n: f64) {
        self.h.get_mut().air_event(AirEvent::Score(n));
        self.h.get_mut().add_score(n);
    }
    fn shoot_ball(&mut self, kind: &str, side: i32, p: Vector3, v: Vector3, ball: ngc_air::rounds::Ball) {
        let life = ngc_air::rounds::life(ball);
        self.h.get_mut().air_event(AirEvent::Shoot { kind, side, p, v, life, aam: None });
        self.w.shoot_ball(kind, side as u8, p, v, ball);
    }
    fn shoot(&mut self, kind: &str, side: i32, p: Vector3, v: Vector3, life: f64, aam: Option<(Option<u64>, f64)>) {
        self.h.get_mut().air_event(AirEvent::Shoot { kind, side, p, v, life, aam });
        self.w.shoot(kind, side as u8, p.x, p.y, p.z, v.x, v.y, v.z, life);
        if let Some((tgt, spd)) = aam {
            let b = self.w.proj.last_mut().unwrap();
            b.tgt = Some(match tgt {
                Some(PLAYER_FOE) => Target::Player,
                Some(id) => Target::Unit(id),
                None => Target::None,
            });
            b.age = 0.0;
            b.spd = spd;
        }
    }
    fn damage(&mut self, ship: u64, amount: f64, kind: f64) {
        self.h.get_mut().air_event(AirEvent::Damage { ship, amount, kind });
        let th: &mut dyn TickHooks = &mut **self.h.get_mut();
        // (sim5, the kill table) the air war's only damage and blast: a falling aircraft's crash (airwar.js)
        self.w.cause = Some("crash");
        self.w.damage(HitT::Unit(ship), amount, kind as u8, th, self.d);
        self.w.cause = None;
    }
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: f64) {
        self.h.get_mut().air_event(AirEvent::Blast { p: [x, y, z], r, dmg, side });
        let th: &mut dyn TickHooks = &mut **self.h.get_mut();
        self.w.cause = Some("crash");
        self.w.blast(x, y, z, r, dmg, side as u8, false, self.pl, th, self.d);
        self.w.cause = None;
    }
    fn hear(&mut self, x: f64, y: f64, z: f64, r: f64) -> f64 {
        self.h.get_mut().aw_hear(x, y, z, r)
    }
    fn boom_at(&mut self, x: f64, y: f64, z: f64, s: f64) {
        self.h.get_mut().air_event(AirEvent::Boom { p: [x, y, z], s });
    }
    fn feed(&mut self, msg: &str, kind: &str) {
        self.h.get_mut().air_event(AirEvent::Feed { text: msg, kind });
        self.h.get_mut().feed(msg, kind);
    }
    fn carrier_deck(&self) -> f64 {
        CARRIER_DECK
    }
    fn cost_escort(&self) -> f64 {
        self.w.tun.cost("escort")
    }
    fn time(&self) -> f64 {
        self.w.time
    }
    fn deck_y(&self, x: f64, z: f64, pad: Option<f64>) -> f64 {
        // (`W.deckY(x, z, skipSide)`)
        self.h.borrow_mut().deck_y(self.w, x, z, pad.map_or(0, |p| p as u8))
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        self.h.borrow_mut().aw_surf_vel(self.w, x, z)
    }
    fn ship(&self, side: i32) -> Option<WShip> {
        let id = if side == 1 { self.w.carrier } else { self.w.enemy_carrier }?;
        self.wship(id)
    }
    fn ship_by_id(&self, id: u64) -> Option<WShip> {
        self.wship(id)
    }
    fn set_recovery_turn(&mut self, id: u64, t: f64) {
        match self.recovery_turn.iter_mut().find(|r| r.0 == id) {
            Some(r) => r.1 = t,
            None => self.recovery_turn.push((id, t)),
        }
    }
    fn has_deck_at(&self) -> bool {
        true
    }
    fn deck_at(&self, ship: u64, x: f64, z: f64) -> f64 {
        self.h.borrow_mut().aw_deck_at(self.w, ship, x, z)
    }
    fn ship_at(&self, x: f64, z: f64) -> Option<WShip> {
        let id = self.h.borrow_mut().ship_at(self.w, x, z)?;
        self.wship(id)
    }
    fn units(&self) -> Vec<UnitView> {
        self.w
            .units
            .iter()
            .chain(self.held.iter().filter(|g| self.w.unit(g.id).is_none()))
            .map(|u| self.view_of(u))
            .collect()
    }
    fn held_aam(&self, id: u64) -> Option<Aam> {
        self.held_aams.iter().find(|b| b.id == id).copied()
    }
    fn held_unit(&self, id: u64) -> Option<UnitView> {
        self.held_threats.iter().find(|u| u.id == id).map(|u| self.view_of(u))
    }
    fn in_units(&self, id: u64) -> bool {
        self.w.unit(id).is_some()
    }
    fn air_units_mut(&mut self) -> Vec<&mut AirUnit> {
        let order: Vec<u64> = self.w.units.iter().map(|u| u.id).collect();
        let mut v: Vec<(usize, &mut AirUnit)> =
            self.units.iter_mut().filter_map(|a| order.iter().position(|&id| id == a.id).map(|k| (k, a))).collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    }
    fn aams(&self) -> Vec<Aam> {
        self.w
            .proj
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind == "aam")
            .map(|(i, b)| Aam {
                id: self.h.borrow().aam_id(i, b.id),
                side: b.side as i32,
                p: b.p,
                v: b.v,
                tgt: match b.tgt {
                    Some(Target::Unit(id)) => Some(id),
                    Some(Target::Player) => Some(PLAYER_FOE),
                    _ => None,
                },
            })
            .collect()
    }
    fn activate(&mut self, u: AirUnit) {
        if self.w.unit(u.id).is_none() {
            self.w.units.push(unit_of(&u));
        }
        self.units.retain(|a| a.id != u.id);
        self.units.push(u);
    }
    fn deactivate(&mut self, id: u64) -> Option<AirUnit> {
        let i = self.w.units.iter().position(|u| u.id == id)?;
        let r = self.w.units.remove(i);
        let k = self.units.iter().position(|a| a.id == id)?;
        let mut a = self.units.remove(k);
        // (the JS's object leaves W.units as it is)
        set_pv(&mut a, r.p, r.v);
        Some(a)
    }
    fn islands(&self) -> Vec<WIsland> {
        self.w
            .islands
            .iter()
            .map(|i| WIsland {
                name: i.name.clone(),
                owner: i.owner as i32,
                kind: i.kind.clone(),
                x: i.x,
                z: i.z,
                pad: Pad { x: i.pad.x, h: i.pad.h, z: i.pad.z },
                structs: i.structs.iter().map(|s| (s.x, s.y, s.z, s.dead, s.kind.clone())).collect(),
            })
            .collect()
    }
    fn mat(&mut self, side: i32) -> &mut f64 {
        &mut self.w.store(side as u8).mat
    }
    fn spendable(&self, side: i32) -> f64 {
        self.w.spendable(side as u8)
    }
    fn allow(&self, side: i32, key: &str) -> bool {
        self.w.allow(side as u8, key)
    }
    fn gate_msg(&self, side: i32, key: &str) -> String {
        self.w.gate_msg(side as u8, key)
    }
    fn order_carrier(&mut self, x: f64, z: f64) {
        self.h.get_mut().air_event(AirEvent::OrderCarrier { x, z });
        self.w.order_carrier(x, z, &mut Nav(&mut **self.h.get_mut()));
    }
    fn has_deck(&self) -> bool {
        true
    }
    fn deck_clear(&self) -> String {
        self.h.borrow_mut().deck_clear()
    }
    fn deck_recovery(&mut self) -> bool {
        self.h.get_mut().deck_recovery()
    }
    fn want_deck(&mut self) {
        let t = self.w.time;
        self.h.get_mut().want_deck(t);
    }
    fn deck_request(&mut self, name: &str, kind: &str, a: &mut Airframe) -> DeckReply {
        self.h.get_mut().deck_request(self.w, name, kind, a)
    }
    fn deck_state(&self, e: u64) -> String {
        self.h.borrow_mut().deck_state(e)
    }
    fn deck_place(&self, e: Option<u64>) -> f64 {
        self.h.borrow_mut().deck_place(e)
    }
    fn deck_cancel(&mut self, e: u64, why: &str, a: &mut Airframe) {
        self.h.get_mut().deck_cancel(e, why, a);
    }
    fn new_unit_id(&mut self) -> u64 {
        self.h.get_mut().models_due(self.d);
        self.h.get_mut().air_unit_id(self.w)
    }
}

// ------------------------------------------------------------------------------------------------ the war's calls
fn view_pl(pl: &Player) -> PlayerView {
    PlayerView { alive: pl.alive, in_cave: pl.in_cave, pos: pl.pos, vel: pl.vel }
}
/// One call into the air war with the war's records pulled in before and pushed back after.
fn with<R>(
    st: &mut AirState,
    w: &mut War,
    h: &mut dyn AwHooks,
    pl: &Player,
    d: &mut dyn Dice,
    f: impl FnOnce(&mut AirWar, &mut AwWar<'_, '_>) -> R,
) -> R {
    pull(st, w);
    hold(st, w);
    hold_threats(st, w, h);
    let AirState { aw, units, recovery_turn, held, held_aams, held_threats } = st;
    let r = {
        let mut world = AwWar {
            w: &mut *w,
            h: std::cell::RefCell::new(&mut *h),
            d: &mut *d,
            units,
            recovery_turn,
            pl,
            held,
            held_aams,
            held_threats,
        };
        let r = f(aw, &mut world);
        world.h.get_mut().models_due(world.d);
        r
    };
    push(st, w);
    r
}

/// `W.air.update(u, dt, pl)` (war.js `updateAir` for a unit with `u.sim || u.drone`). `Some`: the deck's queue
/// dropped the jet (the launch's `opts.onCancel`: strike.js's for its jets).
#[allow(clippy::too_many_arguments)]
pub fn air_update(
    st: &mut AirState,
    w: &mut War,
    h: &mut dyn AwHooks,
    id: u64,
    dt: f64,
    pl: &Player,
    d: &mut dyn Dice,
) -> Option<DeckNews> {
    with(st, w, h, pl, d, |aw, world| {
        let k = world.units.iter().position(|u| u.id == id).expect("an air unit of the war");
        let mut u = world.units.remove(k);
        let r = aw.update(world, &mut u, dt, view_pl(pl));
        world.units.insert(k.min(world.units.len()), u);
        r
    })
}

/// `W.air.frame(dt, pl)`.
pub fn air_frame(st: &mut AirState, w: &mut War, h: &mut dyn AwHooks, dt: f64, pl: &Player, d: &mut dyn Dice) {
    with(st, w, h, pl, d, |aw, world| aw.frame(world, dt, view_pl(pl)));
}

/// `W.air.think(pl)` (a doctrine's `airArm` throttles it by its air mix: the caller's).
pub fn air_think(st: &mut AirState, w: &mut War, h: &mut dyn AwHooks, pl: &Player, d: &mut dyn Dice) {
    with(st, w, h, pl, d, |aw, world| aw.think(world));
}

/// The deck crew's `attach(e)` for an air unit: on the cat.
pub fn deck_attach(st: &mut AirState, w: &mut War, h: &mut dyn AwHooks, id: u64, d: &mut dyn Dice) -> bool {
    let pl = Player::default();
    with(st, w, h, &pl, d, |aw, world| {
        if let Some(k) = world.units.iter().position(|u| u.id == id) {
            let mut u = world.units.remove(k);
            let r = aw.deck_attach(world, &mut u);
            world.units.insert(k.min(world.units.len()), u);
            r
        } else if let Some(mut u) = aw.pending_mut(id).map(|u| u.clone()) {
            let r = aw.deck_attach(world, &mut u);
            *aw.pending_mut(id).unwrap() = u;
            r
        } else {
            false
        }
    })
}
/// The deck crew's `onSpot(e)`, `onUnspot(e)`, `onAirborne(e)`, `onCancel(e, why)` for an air unit.
pub fn deck_on_spot(st: &mut AirState, w: &mut War, h: &mut dyn AwHooks, id: u64, d: &mut dyn Dice) {
    let pl = Player::default();
    with(st, w, h, &pl, d, |aw, world| aw.deck_on_spot(world, id));
}
pub fn deck_on_unspot(st: &mut AirState, w: &mut War, h: &mut dyn AwHooks, id: u64, d: &mut dyn Dice) {
    let pl = Player::default();
    with(st, w, h, &pl, d, |aw, world| aw.deck_on_unspot(world, id));
}
pub fn deck_on_airborne(st: &mut AirState, w: &mut War, h: &mut dyn AwHooks, id: u64, d: &mut dyn Dice) -> DeckNews {
    let pl = Player::default();
    with(st, w, h, &pl, d, |aw, world| aw.deck_on_airborne(world, id))
}
pub fn deck_on_cancel(
    st: &mut AirState,
    w: &mut War,
    h: &mut dyn AwHooks,
    id: u64,
    why: &str,
    d: &mut dyn Dice,
) -> DeckNews {
    let pl = Player::default();
    with(st, w, h, &pl, d, |aw, world| aw.deck_on_cancel(world, id, why))
}

/// `W.air.deckLaunch(u, { what })` for a jet the war does not hold yet (sim/strike.js's Hornets: `u` is not in
/// `W.units`, so it waits in the air war's hangar, `AW.pending`, until the deck spots it). Returns the deck's entry.
pub fn deck_launch_new(
    st: &mut AirState,
    w: &mut War,
    h: &mut dyn AwHooks,
    u: AirUnit,
    what: &str,
    d: &mut dyn Dice,
) -> u64 {
    let id = u.id;
    if st.aw.pending.iter().all(|p| p.id != id) {
        st.aw.pending.push(u);
    }
    let pl = Player::default();
    with(st, w, h, &pl, d, |aw, world| aw.deck_launch(world, id, what))
}

/// `scene.add(mesh); W.units.push(u)`: an air unit joins the war in the air (sim/strike.js when there is no deck queue).
pub fn join(st: &mut AirState, w: &mut War, u: AirUnit) {
    if w.unit(u.id).is_none() {
        w.units.push(unit_of(&u));
    }
    st.units.retain(|a| a.id != u.id);
    st.units.push(u);
}

/// `W.air.sendEscort(I)` (the TASK FORCE commander's order, outside W.update: an F-14 CAP over the island, or over the
/// carrier; ngc-air's `AirWar::send_escort`). Returns the feed's answer ('' or why not).
pub fn send_escort(
    st: &mut AirState,
    w: &mut War,
    h: &mut dyn AwHooks,
    cap: Option<ngc_air::airwar::CapIsland>,
    d: &mut dyn Dice,
) -> String {
    let pl = Player::default();
    with(st, w, h, &pl, d, |aw, world| aw.send_escort(world, cap))
}

/// (sim5) The pilots' threats kept as they last were (see [`AirState::held_aams`]): each threat a pilot holds is copied
/// while it is in `W.units` or `W.proj`; one that has just left (`W.gone`, [`War::aams_gone`]: this step's) is copied
/// as it left; an older one keeps its copy; a threat no pilot holds is let go.
fn hold_threats(st: &mut AirState, w: &War, h: &dyn AwHooks) {
    let th: Vec<u64> = st.units.iter().filter_map(|u| u.ai.as_ref().and_then(|p| p.threat)).map(|t| t as u64).collect();
    st.held_aams.retain(|b| th.contains(&b.id));
    st.held_threats.retain(|u| th.contains(&u.id));
    if th.is_empty() {
        return;
    }
    let aam_of = |b: &crate::war::Proj, id: u64| Aam {
        id,
        side: b.side as i32,
        p: b.p,
        v: b.v,
        tgt: match b.tgt {
            Some(Target::Unit(id)) => Some(id),
            Some(Target::Player) => Some(PLAYER_FOE),
            _ => None,
        },
    };
    for id in th {
        if id == PLAYER_FOE {
            continue;
        }
        if let Some(u) = w.unit(id).or_else(|| w.gone.iter().rev().find(|u| u.id == id)) {
            match st.held_threats.iter_mut().find(|g| g.id == id) {
                Some(g) => *g = u.clone(),
                None => st.held_threats.push(u.clone()),
            }
            continue;
        }
        let live = w.proj.iter().enumerate().find(|(i, b)| b.kind == "aam" && h.aam_id(*i, b.id) == id);
        // (a missile gone this step: its index in W.proj is no more; the hooks name it by its identity)
        let b = live.map(|x| x.1).or_else(|| w.aams_gone.iter().find(|(i, b)| h.aam_id(*i, b.id) == id).map(|x| &x.1));
        if let Some(b) = b {
            let a = aam_of(b, id);
            match st.held_aams.iter_mut().find(|g| g.id == id) {
                Some(g) => *g = a,
                None => st.held_aams.push(a),
            }
        }
    }
}

/// The units the air war's pilots target that have left `W.units` (removed dead), kept as they last were while a
/// pilot holds them (the JS's pilot holds the object: `contact(id)` reads it, dead, and lets go).
fn hold(st: &mut AirState, w: &War) {
    let tg: Vec<u64> = st.units.iter().filter_map(|u| u.ai.as_ref().and_then(|p| p.tgt)).map(|t| t as u64).collect();
    st.held.retain(|g| tg.contains(&g.id));
    for id in tg {
        // (a copy of each target as it is now, so it can be read after it leaves)
        let Some(u) = w.unit(id).or_else(|| w.gone.iter().rev().find(|u| u.id == id)) else { continue };
        match st.held.iter_mut().find(|g| g.id == id) {
            Some(g) => *g = u.clone(),
            None => st.held.push(u.clone()),
        }
    }
}
