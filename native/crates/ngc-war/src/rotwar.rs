//! The rotary module on the war (eighth pass): war.js's `ROT.update`, `ROT.tick` and `makeAir` answered by ngc-air's
//! port of units/air/rotary/rotary.js ([`Rotary`]), with [`RotWar`] as its [`RotWorld`] over the port's own [`War`]
//! and the program's [`RotHooks`] (war.js's `createRotary({ W, scene, fx, sfx, terrainH, isWater, feed, addScore,
//! shoot, blast, boomAt, hear, ear })`, `R.ground`: the ground war, and the domains the war does not own).
//!
//! What the war answers itself: the ground under the aircraft (`terrainH`, `W.deckY` through the hooks the war's own
//! rules use), the units (with the ghosts: a target the JS still holds), the islands and structures, `pickExpansion`,
//! `shoot`, `blast` (the war's damage, the ground war's through [`crate::tick::TickHooks::gw_blast`]), the smoke and
//! the radar warning picture (the defence's countermeasures). What the program answers ([`RotHooks`]): the decks'
//! motion (`W.surfVel`, `W.deckAt`, a carrier's yaw rate and attitude: ngc-naval), the listener (`hear`), the ground
//! war's hooks (`R.ground.hotLZ`, `.landing`, casevac.js's unload hook: this crate's `GroundWar` through
//! [`crate::groundwar::onwar::gw_call`]), the models' builds (their dice), the naval deck crew, the people's squads
//! ([`Squads`]), the effects and the rotor sound.

use std::cell::RefCell;
use std::rc::Rc;

use ngc_air::SurfVel;
use ngc_air::rotary::embark::{CrewMember, StickPt};
use ngc_air::rotary::host::{
    CH46_FOOT, CarrierView, Craft, CrewId, Extra, Fx, IslandView, Kind, Landed, MV22_FOOT, PlayerView, Pose, RotTarget,
    RotWorld, Rotary, ShipAtt, SquadId, Squads, StructView, UnitRec, UnitView, Voice, choose_lz as rot_lz,
};
use ngc_air::rotary::transportai::{Phase, Target as LzTarget};
use ngc_core::dice::Dice;
use ngc_core::jsmath::max;
use ngc_core::three::Vector3;

use crate::groundwar::groundwar::{GwTransport, Lz};
use crate::squad::SquadPool;
use crate::tick::TickHooks;
use crate::update::UpdateHooks;
use crate::war::{Player, Target, Unit, War};
use serde_json::{Value, json};

/// What the rotary module did to the war, as it did it (a trace for tests and logs; the war's own state already has
/// it): `ctx.shoot`, `ctx.feed`, `ctx.boomAt`, `ctx.blast`, `ctx.addScore`, `W.pickExpansion()`, a squad pushed into
/// `W.units`, `rwrAdd`.
#[derive(Clone, Debug, PartialEq)]
pub enum RotEvent<'a> {
    Shoot { side: u8, p: [f64; 3], v: [f64; 3], life: f64 },
    Feed { text: &'a str, kind: &'a str },
    Boom { p: [f64; 3], big: f64 },
    Blast { p: [f64; 3], r: f64, dmg: f64, side: u8 },
    Score(f64),
    Pick(Option<usize>),
    AddUnit { id: u64, isl: usize },
    Rwr { brg: f64, dist: f64, k: f64, close: bool, firing: bool },
}

/// What the rotary module asks of the program beyond the war: the other domains.
pub trait RotHooks: UpdateHooks + Squads {
    /// `W.surfVel(x, z)` (ngc-naval: the deck under the point, moving).
    fn surf_vel(&mut self, w: &War, x: f64, z: f64) -> Option<SurfVel>;
    /// `W.deckAt(c, x, z)` on the carrier of `side` (ngc-naval).
    fn deck_at(&mut self, w: &War, side: u8, x: f64, z: f64) -> f64;
    /// A carrier's yaw rate and attitude (`c.w`, `c.att`: ngc-naval's ship).
    fn ship_motion(&self, w: &War, id: u64) -> (f64, Option<ShipAtt>);
    /// `ctx.hear(x, y, z, range)`: the sound level at the listener (war.js: `max(0, 1 - |p - ear| / range)`).
    fn hear(&self, x: f64, y: f64, z: f64, range: f64) -> f64;
    /// `R.ground`: a ground war takes the landed troops.
    fn ground_war(&self) -> bool;
    /// `R.blocked(x, z)` (ch46craft.js 92: the player's Sea Knight on a deck spot; absent in a headless war).
    fn blocked(&self, _x: f64, _z: f64) -> bool {
        false
    }
    /// A model's build (`buildCH46Mesh` / `buildMV22Mesh` + merge): the dice it draws (the models' crates).
    fn model(&mut self, kind: Kind, d: &mut dyn Dice);
    /// `createCrew(members, { seed })` (naval/deckcrew.js).
    fn crew_new(&mut self, members: &mut [CrewMember], seed: f64, d: &mut dyn Dice) -> CrewId;
    fn crew_update(&mut self, crew: CrewId, members: &mut [CrewMember], dt: f64, time: f64, d: &mut dyn Dice);
    fn crew_dispose(&mut self, _crew: CrewId) {}
    /// `R.ground.hotLZ(I, side, FOOT[kind], chooseLZ)` (the ground war's; its chooseLZ is [`choose_lz`]).
    fn hot_lz(&mut self, w: &mut War, isl: usize, side: u8, kind: Kind, d: &mut dyn Dice) -> Option<LzTarget>;
    /// `R.ground.landing(u, U, side, I)` (the ground war's, with casevac.js's `CV.landing` for our Sea Knights).
    #[allow(clippy::too_many_arguments)]
    fn landing(
        &mut self,
        w: &mut War,
        unit: u64,
        squad: SquadId,
        side: u8,
        isl: Option<usize>,
        d: &mut dyn Dice,
    ) -> Landed;
    /// casevac.js's wrapper of the Sea Knight's unload hook: `(done, the ramp held down)`.
    #[allow(clippy::too_many_arguments)]
    fn casevac_unload(
        &mut self,
        w: &mut War,
        unit: u64,
        x: f64,
        z: f64,
        done: bool,
        dt: f64,
        d: &mut dyn Dice,
    ) -> (bool, bool);
    /// The id of a squad the rotary module puts into `W.units` (no ground war): by default one past the largest.
    fn unit_id(&mut self, w: &War) -> u64 {
        w.units.iter().chain(&w.ghosts).chain(&w.gone).map(|u| u.id).max().unwrap_or(0) + 1
    }
    /// What the rotary module did to the war ([`RotEvent`]).
    /// The program's squads (squad.js on [`SquadPool`]), when it keeps them so: the rotary module's [`Squads`] calls go
    /// to it (else to the hooks' own [`Squads`]).
    fn squad_pool(&self) -> Option<Rc<RefCell<SquadPool>>> {
        None
    }
    /// A call on the squad pool begins (`args`: the call's arguments as the rotary tape writes them) ...
    fn squad_begin(&self, _name: &str, _args: &dyn Fn() -> Value) {}
    /// ... and ends (`r`: its answer).
    fn squad_end(&self, _r: &dyn Fn() -> Value) {}
    fn rot_event(&mut self, _e: RotEvent<'_>) {}
    fn rot_fx(&mut self, _e: Fx) {}
    /// rotary.js's `sound()` runs (`ctx.sfx` and `ctx.ear` given: SIM MODE's proxies count).
    fn sound_on(&self) -> bool {
        true
    }
    fn rotor_sound(&mut self, _list: &[Voice], _dt: f64) {}
}

// ------------------------------------------------------------------------------------------------ the records
fn rot_t(t: Target) -> RotTarget {
    match t {
        Target::None => RotTarget::None,
        Target::Player => RotTarget::Player,
        Target::Island(i) => RotTarget::Island(i),
        Target::Struct(i, k) => RotTarget::Struct(i, k),
        Target::Unit(id) => RotTarget::Unit(id),
    }
}
fn war_t(t: RotTarget) -> Target {
    match t {
        RotTarget::None => Target::None,
        RotTarget::Player => Target::Player,
        RotTarget::Island(i) => Target::Island(i),
        RotTarget::Struct(i, k) => Target::Struct(i, k),
        RotTarget::Unit(id) => Target::Unit(id),
    }
}
/// The war's record of a rotary unit as the rotary module reads it.
pub fn rec_of(u: &Unit) -> UnitRec {
    UnitRec {
        id: u.id,
        ty: u.ty.clone(),
        kind: u.kind.clone(),
        side: u.side,
        p: u.p,
        v: u.v,
        yaw: u.yaw,
        hp: u.hp,
        hp_max: u.hp_max,
        r: u.r,
        cd: u.cd,
        ph: u.ph,
        state: u.state.clone(),
        landed: u.landed,
        dead: u.dead,
        dying: u.dying,
        gone: u.gone,
        stowed: u.stowed,
        target: rot_t(u.target),
        raid: rot_t(u.raid),
        home: u.home,
        reinforce: u.reinforce,
        phase: u.phase,
        retarget: u.retarget,
        cap_time: u.cap_time,
    }
}
/// What the rotary module left in its record, back into the war's.
pub fn rec_into(u: &mut Unit, r: &UnitRec) {
    u.ty = r.ty.clone();
    u.kind = r.kind.clone();
    u.side = r.side;
    u.p = r.p;
    u.v = r.v;
    u.yaw = r.yaw;
    u.hp = r.hp;
    u.hp_max = r.hp_max;
    u.r = r.r;
    u.cd = r.cd;
    u.ph = r.ph;
    u.state = r.state.clone();
    u.landed = r.landed;
    u.dead = r.dead;
    u.dying = r.dying;
    u.gone = r.gone;
    u.stowed = r.stowed;
    u.target = war_t(r.target);
    u.raid = war_t(r.raid);
    u.home = r.home;
    u.reinforce = r.reinforce;
    u.phase = r.phase;
    u.retarget = r.retarget;
    u.cap_time = r.cap_time;
}
/// A new war record for a unit the rotary module made (`W.units.push(ru)`).
fn unit_of_rec(r: &UnitRec) -> Unit {
    let mut u = Unit { rot: true, ..Default::default() };
    rec_into(&mut u, r);
    u.id = r.id;
    u
}
fn view_of(u: &Unit) -> UnitView {
    let s = u.rot && matches!(u.kind.as_deref(), Some("ch46" | "mv22" | "wasp"));
    UnitView {
        id: u.id,
        ty: u.ty.clone(),
        kind: u.kind.clone(),
        side: u.side,
        p: Some(u.p),
        v: Some(u.v),
        dead: u.dead,
        dying: u.dying,
        gone: u.gone,
        dims: u.dims,
        rot: u.rot,
        rot_s: s,
        target: rot_t(u.target),
    }
}

// ------------------------------------------------------------------------------------------------ the world
/// The rotary module's world over the war and the program's hooks.
pub struct RotWar<'a> {
    w: RefCell<&'a mut War>,
    h: RefCell<&'a mut dyn RotHooks>,
    pl: Player,
    /// chooseLZ around another point than the island's pad (the ground war's LZ re-pick): `(island, [x, z, h])`
    pad: Option<(usize, [f64; 3])>,
}
impl<'a> RotWar<'a> {
    pub fn new(w: &'a mut War, h: &'a mut dyn RotHooks, pl: &Player) -> RotWar<'a> {
        RotWar { w: RefCell::new(w), h: RefCell::new(h), pl: pl.clone(), pad: None }
    }
}

/// The program's squads: the hooks' [`SquadPool`] (crate::squad, squad.js ported) when they have one, each call
/// bracketed by `squad_begin` / `squad_end` (a test checks it against the JS's tape there), else the hooks' own
/// [`Squads`] (the tape).
impl RotWar<'_> {
    fn pool(&self) -> Option<Rc<RefCell<SquadPool>>> {
        self.h.borrow().squad_pool()
    }
    fn on_pool<R>(
        &self,
        p: &Rc<RefCell<SquadPool>>,
        name: &str,
        args: &dyn Fn() -> Value,
        op: impl FnOnce(&mut SquadPool) -> R,
        ret: impl Fn(&R) -> Value,
    ) -> R {
        self.h.borrow().squad_begin(name, args);
        let r = op(&mut p.borrow_mut());
        self.h.borrow().squad_end(&|| ret(&r));
        r
    }
}
fn stick_json(s: &[StickPt]) -> Value {
    Value::Array(s.iter().map(|p| json!([p.x, p.y, p.z, p.yaw, p.g])).collect())
}
fn path_json(s: &[StickPt]) -> Value {
    Value::Array(s.iter().map(|p| json!([p.x, p.y, p.z, p.g])).collect())
}
impl Squads for RotWar<'_> {
    fn squad_new(&self, side: u8, n: f64, kind: &str, d: &mut dyn Dice) -> SquadId {
        match self.pool() {
            Some(p) => {
                self.on_pool(&p, "squad", &|| json!([side, n, kind]), |s| s.make(side, n, kind, d), |r| json!(r))
            }
            None => self.h.borrow().squad_new(side, n, kind, d),
        }
    }
    fn squad_len(&self, q: SquadId) -> f64 {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.len", &|| json!([q]), |s| s.get(q).figs.len() as f64, |r| json!(r)),
            None => self.h.borrow().squad_len(q),
        }
    }
    fn squad_stick(&self, q: SquadId, stick: &[StickPt], path: &[StickPt], d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => self.on_pool(
                &p,
                "q.stick",
                &|| json!([q, stick_json(stick), path_json(path)]),
                |s| s.get_mut(q).stick(stick, path, d),
                |_| Value::Null,
            ),
            None => self.h.borrow().squad_stick(q, stick, path, d),
        }
    }
    fn squad_embark(&self, q: SquadId, gap: f64, d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.embark", &|| json!([q, gap]), |s| s.get_mut(q).embark(gap), |_| Value::Null),
            None => self.h.borrow().squad_embark(q, gap, d),
        }
    }
    fn squad_boarded(&self, q: SquadId) -> bool {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.boarded", &|| json!([q]), |s| s.get(q).boarded(), |r| json!(r)),
            None => self.h.borrow().squad_boarded(q),
        }
    }
    fn squad_board_now(&self, q: SquadId, d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.boardNow", &|| json!([q]), |s| s.get_mut(q).board_now(), |_| Value::Null),
            None => self.h.borrow().squad_board_now(q, d),
        }
    }
    fn squad_deploy(&self, q: SquadId, path: &[[f64; 3]], slots: &[[f64; 3]], d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => self.on_pool(
                &p,
                "q.deploy",
                &|| json!([q, path, slots, null]),
                |s| s.get_mut(q).deploy(path, slots, None),
                |_| Value::Null,
            ),
            None => self.h.borrow().squad_deploy(q, path, slots, d),
        }
    }
    fn squad_clear(&self, q: SquadId, x: f64, z: f64, r: f64) -> bool {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.clear", &|| json!([q, x, z, r]), |s| s.get(q).clear(x, z, r), |r| json!(r)),
            None => self.h.borrow().squad_clear(q, x, z, r),
        }
    }
    fn squad_kill_all(&self, q: SquadId, d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.killAll", &|| json!([q]), |s| s.get_mut(q).kill_all(true), |_| Value::Null),
            None => self.h.borrow().squad_kill_all(q, d),
        }
    }
    fn squad_dispose(&self, q: SquadId, d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.dispose", &|| json!([q]), |s| s.dispose(q), |_| Value::Null),
            None => self.h.borrow().squad_dispose(q, d),
        }
    }
    fn squad_update(&self, q: SquadId, dt: f64, time: f64, pose: Option<&Pose>, d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => {
                let mut ground = |x: f64, z: f64| self.ground_y(x, z);
                self.on_pool(
                    &p,
                    "q.update",
                    &|| json!([q, dt, time]),
                    |s| s.get_mut(q).update(dt, time, pose, &mut ground, d),
                    |_| Value::Null,
                )
            }
            None => self.h.borrow().squad_update(q, dt, time, pose, d),
        }
    }
    fn squad_state(&self, q: SquadId) -> String {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.state", &|| json!([q]), |s| s.get(q).state.clone(), |r| json!(r)),
            None => self.h.borrow().squad_state(q),
        }
    }
    fn squad_set_state(&self, q: SquadId, st: &str, d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => {
                self.on_pool(&p, "q.setState", &|| json!([q, st]), |s| s.get_mut(q).state = st.into(), |_| Value::Null)
            }
            None => self.h.borrow().squad_set_state(q, st, d),
        }
    }
    fn squad_alive(&self, q: SquadId) -> f64 {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.alive", &|| json!([q]), |s| s.get(q).alive(), |r| json!(r)),
            None => self.h.borrow().squad_alive(q),
        }
    }
    fn squad_holding(&self, q: SquadId) -> f64 {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.holding", &|| json!([q]), |s| s.get(q).holding(), |r| json!(r)),
            None => self.h.borrow().squad_holding(q),
        }
    }
    fn squad_center(&self, q: SquadId) -> (f64, Vector3) {
        match self.pool() {
            Some(p) => {
                let (n, c) = self.on_pool(
                    &p,
                    "q.center",
                    &|| json!([q]),
                    |s| s.get(q).center(),
                    |(n, c)| match c {
                        Some(c) => json!([n, c.x, c.y, c.z]),
                        None => json!([n]),
                    },
                );
                (n, c.unwrap_or(Vector3::new(f64::NAN, f64::NAN, f64::NAN)))
            }
            None => self.h.borrow().squad_center(q),
        }
    }
    fn squad_hit(&self, q: SquadId, n: f64, d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.hit", &|| json!([q, n]), |s| s.get_mut(q).hit(n), |_| Value::Null),
            None => self.h.borrow().squad_hit(q, n, d),
        }
    }
    fn squad_garrison(&self, q: SquadId, d: &mut dyn Dice) {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.garrison", &|| json!([q]), |s| s.get_mut(q).garrison(d), |_| Value::Null),
            None => self.h.borrow().squad_garrison(q, d),
        }
    }
    fn squad_shooter(&self, q: SquadId, d: &mut dyn Dice) -> [f64; 3] {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.shooter", &|| json!([q]), |s| s.get(q).shooter(d), |r| json!(r)),
            None => self.h.borrow().squad_shooter(q, d),
        }
    }
    fn squad_count(&self, q: SquadId, states: &[&str]) -> f64 {
        match self.pool() {
            Some(p) => self.on_pool(&p, "q.count", &|| json!([q, states]), |s| s.get(q).count(states), |r| json!(r)),
            None => self.h.borrow().squad_count(q, states),
        }
    }
    fn squad_seat(&self, q: SquadId, pose: &Pose, d: &mut dyn Dice) {
        match self.pool() {
            // (the seats place the figures: the program's; SIM MODE's figure builds draw none of the war's dice)
            Some(p) => self.on_pool(&p, "q.seat", &|| json!([q]), |_| (), |_| Value::Null),
            None => self.h.borrow().squad_seat(q, pose, d),
        }
    }
    fn squad_keep_aboard(&self, q: SquadId, alive: f64) {
        match self.pool() {
            Some(p) => self.on_pool(
                &p,
                "q.keepAboard",
                &|| json!([q, alive]),
                |s| s.get_mut(q).keep_aboard(alive),
                |_| Value::Null,
            ),
            None => self.h.borrow().squad_keep_aboard(q, alive),
        }
    }
}

impl RotWorld for RotWar<'_> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        let w = self.w.borrow();
        let mut h = self.h.borrow_mut();
        let t = h.terrain_h(x, z);
        let dk = h.deck_y(&w, x, z, 0);
        max(max(t, 0.0), dk)
    }
    fn water(&self, x: f64, z: f64) -> bool {
        let w = self.w.borrow();
        let mut h = self.h.borrow_mut();
        h.is_water(x, z) && h.deck_y(&w, x, z, 0) < -1e8
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        let w = self.w.borrow();
        self.h.borrow_mut().surf_vel(&w, x, z)
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.h.borrow().is_water(x, z)
    }
    fn deck_at(&self, side: u8, x: f64, z: f64) -> f64 {
        let w = self.w.borrow();
        self.h.borrow_mut().deck_at(&w, side, x, z)
    }
    fn smoke_blocks(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.w.borrow().defence.cm.smoke_blocks(a[0], a[1], a[2], b[0], b[1], b[2])
    }
    fn time(&self) -> f64 {
        self.w.borrow().time
    }
    fn units(&self) -> Vec<UnitView> {
        self.w.borrow().units.iter().map(view_of).collect()
    }
    fn unit_view(&self, id: u64) -> Option<UnitView> {
        self.w.borrow().unit_or_ghost(id).map(view_of)
    }
    fn carrier(&self, side: u8) -> Option<CarrierView> {
        let w = self.w.borrow();
        let id = if side == 1 { w.carrier } else { w.enemy_carrier }?;
        let c = w.unit(id)?;
        let (yr, att) = self.h.borrow().ship_motion(&w, id);
        Some(CarrierView {
            p: c.p,
            v: c.v,
            yaw: c.yaw,
            w: yr,
            att,
            sinking: c.sinking,
            sky_up: c.sky.as_ref().is_some_and(|s| s.up),
        })
    }
    fn island(&self, i: usize) -> IslandView {
        let w = self.w.borrow();
        let s = &w.islands[i];
        let pad = match self.pad {
            Some((k, [x, z, h])) if k == i => [x, z, h],
            _ => [s.pad.x, s.pad.z, s.pad.h],
        };
        IslandView { owner: s.owner, owner0: s.owner0, hq: s.kind == "hq", cave: s.cave, name: s.name.clone(), pad }
    }
    fn hq(&self, side: u8) -> usize {
        self.w.borrow().islands.iter().position(|i| i.kind == "hq" && i.owner0 == side).expect("a side's HQ")
    }
    fn structs(&self, isl: usize) -> Vec<[f64; 3]> {
        self.w.borrow().islands[isl].structs.iter().map(|s| [s.x, s.z, s.r]).collect()
    }
    fn struct_view(&self, isl: usize, k: usize) -> StructView {
        let w = self.w.borrow();
        let s = &w.islands[isl].structs[k];
        StructView { x: s.x, y: s.y, z: s.z, h: Some(s.h), dead: s.dead, gone: false, side: Some(s.side) }
    }
    fn ground_war(&self) -> bool {
        self.h.borrow().ground_war()
    }
    fn blocked(&self, x: f64, z: f64) -> bool {
        self.h.borrow().blocked(x, z)
    }
    fn pick_expansion(&self, _d: &mut dyn Dice) -> Option<usize> {
        let r = self.w.borrow().pick_expansion(None);
        self.h.borrow_mut().rot_event(RotEvent::Pick(r));
        r
    }
    fn shoot(&self, side: u8, p: [f64; 3], v: [f64; 3], life: f64, _col: Option<[f64; 3]>, _d: &mut dyn Dice) {
        self.h.borrow_mut().rot_event(RotEvent::Shoot { side, p, v, life });
        self.w.borrow_mut().shoot("b", side, p[0], p[1], p[2], v[0], v[1], v[2], life);
    }
    fn shoot_ball(&self, side: u8, p: [f64; 3], v: [f64; 3], ball: ngc_air::rounds::Ball, _d: &mut dyn Dice) {
        let life = ngc_air::rounds::life(ball);
        self.h.borrow_mut().rot_event(RotEvent::Shoot { side, p, v, life });
        let pv = |a: [f64; 3]| Vector3::new(a[0], a[1], a[2]);
        self.w.borrow_mut().shoot_ball("b", side, pv(p), pv(v), ball);
    }
    fn feed(&self, msg: &str, kind: &str, _d: &mut dyn Dice) {
        let mut h = self.h.borrow_mut();
        h.rot_event(RotEvent::Feed { text: msg, kind });
        h.feed(msg, kind);
    }
    fn boom_at(&self, x: f64, y: f64, z: f64, big: f64, _d: &mut dyn Dice) {
        // (war.js boomAt: a sound at the listener, the program's)
        self.h.borrow_mut().rot_event(RotEvent::Boom { p: [x, y, z], big });
    }
    fn blast(&self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, d: &mut dyn Dice) {
        let mut w = self.w.borrow_mut();
        let mut h = self.h.borrow_mut();
        h.rot_event(RotEvent::Blast { p: [x, y, z], r, dmg, side });
        let th: &mut dyn TickHooks = &mut **h;
        w.cause = Some("rotary"); // (sim5, the kill table: the rotary module's blasts: a WASP's, a crash)
        w.blast(x, y, z, r, dmg, side, false, &self.pl, th, d);
        w.cause = None;
    }
    fn add_score(&self, n: f64, _d: &mut dyn Dice) {
        let mut h = self.h.borrow_mut();
        h.rot_event(RotEvent::Score(n));
        h.add_score(n);
    }
    fn hear(&self, x: f64, y: f64, z: f64, range: f64) -> f64 {
        self.h.borrow().hear(x, y, z, range)
    }
    fn rwr_add(&self, brg: f64, dist: f64, k: f64, close: bool, firing: bool) {
        self.h.borrow_mut().rot_event(RotEvent::Rwr { brg, dist, k, close, firing });
        self.w.borrow_mut().defence.cm.rwr_add("W", brg, dist, k, close, firing);
    }
    fn hot_lz(&self, isl: usize, side: u8, kind: Kind, d: &mut dyn Dice) -> Option<LzTarget> {
        let mut w = self.w.borrow_mut();
        self.h.borrow_mut().hot_lz(&mut w, isl, side, kind, d)
    }
    fn landing(&self, unit: u64, squad: SquadId, side: u8, isl: Option<usize>, d: &mut dyn Dice) -> Landed {
        let mut w = self.w.borrow_mut();
        self.h.borrow_mut().landing(&mut w, unit, squad, side, isl, d)
    }
    fn casevac_unload(&self, unit: u64, x: f64, z: f64, done: bool, dt: f64, d: &mut dyn Dice) -> (bool, bool) {
        let mut w = self.w.borrow_mut();
        self.h.borrow_mut().casevac_unload(&mut w, unit, x, z, done, dt, d)
    }
    fn add_squad_unit(&self, rec: &UnitRec, isl: usize, _d: &mut dyn Dice) -> u64 {
        let mut w = self.w.borrow_mut();
        let mut h = self.h.borrow_mut();
        let id = h.unit_id(&w);
        let mut u = unit_of_rec(rec);
        u.id = id;
        w.units.push(u);
        h.rot_event(RotEvent::AddUnit { id, isl });
        id
    }
    fn model(&self, kind: Kind, d: &mut dyn Dice) {
        self.h.borrow_mut().model(kind, d);
    }
    fn crew_new(&self, members: &mut [CrewMember], seed: f64, d: &mut dyn Dice) -> CrewId {
        self.h.borrow_mut().crew_new(members, seed, d)
    }
    fn crew_update(&self, crew: CrewId, members: &mut [CrewMember], dt: f64, time: f64, d: &mut dyn Dice) {
        self.h.borrow_mut().crew_update(crew, members, dt, time, d);
    }
    fn crew_dispose(&self, crew: CrewId) {
        self.h.borrow_mut().crew_dispose(crew);
    }
    fn fx(&self, e: Fx) {
        self.h.borrow_mut().rot_fx(e);
    }
    fn sound_on(&self) -> bool {
        self.h.borrow().sound_on()
    }
    fn rotor_sound(&self, list: &[Voice], dt: f64) {
        self.h.borrow_mut().rotor_sound(list, dt);
    }
}

// ------------------------------------------------------------------------------------------------ the war's calls
fn view_pl(pl: &Player) -> PlayerView {
    PlayerView { alive: pl.alive, in_cave: pl.in_cave, pos: pl.pos, vel: pl.vel }
}

/// `ROT.update(u, dt, pl, W.peace)` (war.js `updateAir` for a unit with `u.rot`): the unit's war record copied into the
/// rotary module's [`UnitRec`] and back.
#[allow(clippy::too_many_arguments)]
pub fn rot_update(
    rot: &mut Rotary,
    w: &mut War,
    h: &mut dyn RotHooks,
    id: u64,
    dt: f64,
    pl: &Player,
    peace: bool,
    d: &mut dyn Dice,
) {
    let mut rec = rec_of(w.unit(id).expect("a rotary unit in W.units"));
    {
        let world = RotWar::new(w, h, pl);
        rot.update(&world, d, &mut rec, dt, &view_pl(pl), peace);
    }
    rec_into(w.unit_mut(id).expect("the rotary unit still in W.units"), &rec);
}

/// `ROT.tick(dt)` (after the war took its dead and gone out of `W.units`).
pub fn rot_tick(rot: &mut Rotary, w: &mut War, h: &mut dyn RotHooks, dt: f64, pl: &Player, d: &mut dyn Dice) {
    let world = RotWar::new(w, h, pl);
    rot.tick(&world, d, dt);
}

/// war.js `makeAir(type, side, x, y, z, { target, reinforce })`: the rotary module's unit (`ROT.make`) with the tech
/// tree's armour (`hp.<type>`), or the war's own ([`War::make_air_own`]) when it makes none. `id`: the program's id
/// for the new unit. Returns it.
#[allow(clippy::too_many_arguments)]
pub fn make_air(
    rot: &mut Rotary,
    w: &mut War,
    h: &mut dyn RotHooks,
    d: &mut dyn Dice,
    id: u64,
    ty: &str,
    side: u8,
    p: [f64; 3],
    target: Target,
    reinforce: bool,
) -> u64 {
    let pl = Player::default();
    let made = {
        let world = RotWar::new(w, h, &pl);
        rot.make(&world, d, id, ty, side, p, Extra { target: rot_t(target), reinforce })
    };
    match made {
        Some(rec) => {
            let mut u = unit_of_rec(&rec);
            let k = w.tech_mod(side, &format!("hp.{ty}"));
            if k != 1.0 {
                u.hp *= k;
                u.hp_max *= k;
            }
            w.units.push(u);
            id
        }
        None => w.make_air_own(id, ty, side, p, target, reinforce, d),
    }
}

/// The rotary module's transports in transit to an island, as the ground war reads them (`u.rot.AI.phase ===
/// 'transit' && !u.rot.deployed`, not dying, with a target), in `W.units`' order. `hot`: the ground war's
/// `u.hotChecked` of each (the program keeps it beside the unit).
pub fn transports(rot: &Rotary, w: &War, hot: &dyn Fn(u64) -> Option<usize>) -> Vec<GwTransport> {
    let mut out = Vec::new();
    for u in &w.units {
        let Some(r) = rot.unit(u.id) else { continue };
        let Craft::Transport(t) = &r.craft else { continue };
        let Target::Island(isle) = u.target else { continue };
        if t.ai.phase != Phase::Transit || t.deployed || u.dying {
            continue;
        }
        let lz = r.lz.as_ref().map_or([f64::NAN, f64::NAN], |l| [l.x, l.z]);
        out.push(GwTransport {
            token: u.id,
            side: u.side,
            kind: r.kind.as_str().into(),
            target: isle,
            p: [u.p.x, u.p.y, u.p.z],
            lz,
            hot_checked: hot(u.id),
        });
    }
    out
}

/// `u.lz = lz` (the ground war's re-pick away from the fighting): chooseLZ's answer, as the JS keeps it.
pub fn set_lz(rot: &mut Rotary, id: u64, lz: &Lz) {
    if let Some(r) = rot.unit_mut(id) {
        r.lz = Some(LzTarget {
            x: lz.x,
            y: lz.y,
            z: lz.z,
            hdg: Some(lz.hdg),
            vx: Some(0.0),
            vz: Some(0.0),
            ..LzTarget::default()
        });
    }
}

/// `W.rotary.chooseLZ({ pad, structs: I.structs }, FOOT[kind], offs)` for the ground war: around `pad` (`[x, h, z]`)
/// on island `isle`.
#[allow(clippy::too_many_arguments)]
pub fn choose_lz(
    w: &mut War,
    h: &mut dyn RotHooks,
    pad: [f64; 3],
    isle: usize,
    kind: &str,
    offs: &[f64],
) -> Option<Lz> {
    let foot: &[[f64; 3]] = if kind == "mv22" { &MV22_FOOT } else { &CH46_FOOT };
    let pl = Player::default();
    let mut world = RotWar::new(w, h, &pl);
    world.pad = Some((isle, [pad[0], pad[2], pad[1]]));
    let t = rot_lz(&world, isle, foot, offs);
    Some(Lz { x: t.x, y: t.y, z: t.z, hdg: t.hdg.unwrap_or(f64::NAN) })
}

/// The dice the transports' model builds draw from the war's stream ([`RotHooks::model`]): ch46model.js's two rotors'
/// blade phases (`psi: Math.random() * 6`), mv22model.js's two nacelles' and, the first time a run builds an Osprey,
/// the RUNAWAY stencil's spray (`glyph`: 300 dots of two dice each, drawn after the phases; the decal is cached by its
/// name for the rest of the run, so later builds draw only the phases). The phases are the program's (the blades'
/// starting angles).
#[derive(Clone, Debug, Default)]
pub struct ModelDice {
    /// the stencil `rwglyph2` has been drawn in this run
    pub stencil_made: bool,
}
impl ModelDice {
    pub fn build(&mut self, kind: Kind, d: &mut dyn Dice) -> Vec<f64> {
        match kind {
            Kind::Ch46 => vec![d.random() * 6.0, d.random() * 6.0],
            Kind::Mv22 => {
                let psi = vec![d.random() * 6.0, d.random() * 6.0];
                if !self.stencil_made {
                    self.stencil_made = true;
                    for _ in 0..600 {
                        d.random();
                    }
                }
                psi
            }
            _ => Vec::new(),
        }
    }
}
