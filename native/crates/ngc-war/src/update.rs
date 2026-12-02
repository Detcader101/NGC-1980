//! war.js's tick, `W.update(dt, pl, peace)`, in the JS's order: the tech trees' clocks; the ships' phase (the naval
//! domain's: `Navy::update_ships` in ngc-naval, through [`UpdateHooks::ships`]); the aircraft (`updateAir`: the rotary
//! and the air war's units fly themselves through the hooks; the war's own are the dying fall, `flyTo`, `updateLander`,
//! `updateGunship`); the dead and gone taken out; `ROT.tick`; the rounds (`updateProj`, tick.rs); the guns
//! (`updateGuns`, `enemiesOf`, `gunFire`, with the air defence of units/defence run here, its `shoot` / `damage` /
//! `hitTest` answered by the war); `defence.tick`; the ground war's step; capture; the economy; the LEVIATHAN and the
//! freighters; the commanders' dispatch every 2 s (research, the RUNAWAY's plans: war.js think or a doctrine's copy,
//! with the ground and air arms'); the air war's frame; `deckFrame` (the deck's obstacles and landing flag; the deck
//! itself is ngc-naval's `DeckOps`); the structures' own clocks (a RUNAWAY site growing draws dice).
//!
//! What other domains do during the step is [`UpdateHooks`]: the program implements it with ngc-naval (the ships, the
//! deck), ngc-air (the rotary units, the air war: not yet ported as hosts) and the ground war.

use std::cell::RefCell;

use ngc_core::dice::{Dice, rnd, rnd2};
use ngc_core::jsmath::{asin, atan2, cos, exp, hypot2, hypot3, max, min, sin};
use ngc_core::three::Vector3;

use crate::defence::brain::{Defence, DefenceEnv, Foe, FoeKey, Hit, PlayerView};
use crate::defence::cm::FxEnv;
use crate::doctrine::Doctrine;
use crate::groundwar::groundwar::{GwTransport, Lz};
use crate::islands::IslandHooks;
use crate::orders::ang_diff;
use crate::think::{Builders, NavQueries};
use crate::tick::{HitT, TickHooks};
use crate::war::{Player, Target, Unit, War, WarHooks};

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
/// `x || d` for a number.
#[inline]
fn or(x: f64, d: f64) -> f64 {
    if x == 0.0 || x.is_nan() { d } else { x }
}
#[inline]
fn fwd_x(yaw: f64) -> f64 {
    -sin(yaw)
}
#[inline]
fn fwd_z(yaw: f64) -> f64 {
    -cos(yaw)
}
/// `toLocal(u, x, z)`.
fn to_local(p: Vector3, yaw: f64, x: f64, z: f64) -> (f64, f64) {
    let dx = x - p.x;
    let dz = z - p.z;
    let c = cos(yaw);
    let s = sin(yaw);
    (dx * c - dz * s, dx * s + dz * c)
}

/// An obstacle on the ALBATROSS's deck for the deck's queue (`{ lx, lz, r, why }`).
#[derive(Clone, Debug, PartialEq)]
pub struct DeckObstacle {
    pub lx: f64,
    pub lz: f64,
    pub r: f64,
    pub why: String,
}

/// Who plans for the RUNAWAY (`W.redAI`, SIM MODE's): none (war.js's own think between the ground and air arms'), or a
/// doctrine (sim/redai.js: a built-in doctrine is war.js's own think; any other runs its copy with the arms throttled).
#[derive(Clone, Copy, Debug)]
pub enum RedPlans<'a> {
    Own,
    Doctrine(&'a Doctrine),
}

/// What other domains do during `W.update`.
pub trait UpdateHooks: TickHooks {
    /// The ships' phase: every ship sails (`sailShip`; the war's `checkShip` for one that goes down), the hulls are
    /// shoved apart, each deck's velocity is its motion over the frame (ngc-naval `Navy::update_ships`). It leaves each
    /// ship's record (`p`, `v`, `yaw`, `sinking`, `sky`, `path`, `pose`, its guns' places) as the frame has it.
    fn ships(&mut self, w: &mut War, dt: f64, d: &mut dyn Dice);
    /// `ROT.update(u, dt, pl, W.peace)`: a rotary unit (or a rotary squad) flies itself, dying too.
    fn rot_update(&mut self, w: &mut War, id: u64, dt: f64, pl: &Player, peace: bool, d: &mut dyn Dice);
    /// `ROT.tick(dt)`: garrisons and fallen troops after their units are gone.
    fn rot_tick(&mut self, w: &mut War, dt: f64, d: &mut dyn Dice);
    /// `W.air.update(u, dt, pl)`: an aircraft of the air war on its flight model and pilot.
    fn air_update(&mut self, w: &mut War, id: u64, dt: f64, pl: &Player, d: &mut dyn Dice);
    /// `W.air.frame(dt, pl)`: the launch queue, the drones' rails.
    fn air_frame(&mut self, w: &mut War, dt: f64, pl: &Player, d: &mut dyn Dice);
    /// `W.air.think(pl)`: the enemy air arm's plans (a doctrine's `airArm`: throttled by its air mix).
    fn air_think(&mut self, w: &mut War, pl: &Player, mix: Option<f64>, d: &mut dyn Dice);
    /// `GW.update(dt, pl, peace)`: landings, the island battles, squad proxies, landing craft.
    fn gw_update(&mut self, w: &mut War, dt: f64, pl: &Player, peace: bool, d: &mut dyn Dice);
    /// `GW.think(pl)`: the ground war's plans (a doctrine's `groundArm`: throttled by its ground mix).
    fn gw_think(&mut self, w: &mut War, pl: &Player, mix: Option<f64>, d: &mut dyn Dice);
    /// `GW.presence(I, side)` (the ground war's able units of a side on an island).
    fn presence(&mut self, isl: usize, side: u8) -> f64;
    /// `W.deck.wantT`: when an AI pilot last asked for the deck (the air war sets it).
    fn deck_want_t(&self) -> Option<f64>;
    /// `W.deckHooks.obstacles(c, toLocal)` and `.landing(c, toLocal)` (main.js: the player's helicopter or parked jet,
    /// his jet on approach); none in SIM MODE.
    fn deck_player(&mut self, _w: &War) -> (Vec<DeckObstacle>, bool) {
        (Vec::new(), false)
    }
    /// `W.deck.update(dt, { ship, obstacles, landing })`: the ALBATROSS's flight deck (ngc-naval `DeckOps`).
    fn deck_update(
        &mut self,
        w: &mut War,
        dt: f64,
        ship: bool,
        obstacles: &[DeckObstacle],
        landing: bool,
        d: &mut dyn Dice,
    );
    /// `makeAir(type, side, x, y, z, { target, reinforce })`: the rotary module's unit (or the war's own) with the tech
    /// tree's armour; returns its id.
    #[allow(clippy::too_many_arguments)]
    fn make_air(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        ty: &str,
        side: u8,
        p: [f64; 3],
        target: Target,
        reinforce: bool,
    ) -> u64;
    /// The sea lanes (`nav.wet`, `nav.nearestWater`, `nav.path`).
    fn wet(&mut self, x: f64, z: f64) -> bool;
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64);
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)>;
    /// A side's research is done (`W.tech[side].onDone`): our completions in the feed, the RUNAWAY's fielded units.
    /// (SIM MODE's runner puts its own trees in after createWar: war.js's callbacks are on the trees it replaced, and
    /// nothing is said: such a host overrides this.)
    fn research_done(&mut self, side: u8, name: &str, fields_units: bool) {
        if side == 1 {
            self.feed(&format!("RESEARCH COMPLETE: {name}"), "good");
        } else if fields_units {
            self.feed(&format!("INTEL: THE RUNAWAY HAVE FIELDED {name}"), "bad");
        }
    }
    // ---- (seventh pass) what the ground war asks of the program beyond the war itself ([`crate::groundwar::onwar`])
    /// `W.rotary` is there (the ground war's LZ re-pick runs).
    fn has_rotary(&self) -> bool {
        false
    }
    /// The rotary module's transports in transit to an island (`u.rot.AI.phase === 'transit'`, not deployed, not
    /// dying, with a target): their LZ and hot check (the rotary module's state).
    fn transports(&mut self, _w: &War) -> Vec<GwTransport> {
        Vec::new()
    }
    /// `u.hotChecked = n`
    fn set_hot_checked(&mut self, _id: u64, _n: usize) {}
    /// `u.lz = lz` (a hot island: a new LZ away from the fighting)
    fn set_lz(&mut self, _id: u64, _lz: Lz) {}
    /// `W.rotary.chooseLZ({ pad, structs: I.structs }, FOOT[kind], offs)`
    fn choose_lz(&mut self, _w: &mut War, _pad: [f64; 3], _isle: usize, _kind: &str, _offs: &[f64]) -> Option<Lz> {
        None
    }
    /// The id of a new squad proxy's record in `W.units` (`makeProxy`): by default one past the largest the war holds.
    fn proxy_id(&mut self, w: &War) -> u64 {
        w.units.iter().chain(&w.ghosts).chain(&w.gone).map(|u| u.id).max().unwrap_or(0) + 1
    }
    /// `defence`'s effects (`env.fx`): SIM MODE's fx proxy takes every call (its wind reads 0).
    fn fx(&self) -> Option<FxEnv> {
        Some(FxEnv { wind: Some((0.0, 0.0)) })
    }
    /// A phase of the step is done (`'tech'`, `'war.ships'`, `'war.air'`, `'proj'`, `'war.guns+aa'`, `'war.ground'`,
    /// `'war.ai+deck'`, `'war.structs'`: the perf HUD's laps).
    fn mark(&mut self, _w: &War, _name: &str) {}
}

/// The hooks seen as the narrower traits the war's rules take (`WarHooks`, `NavQueries`, `Builders`): each call
/// borrows the one host in turn.
struct Fwd<'a, 'b, 'c> {
    h: &'a RefCell<&'b mut dyn UpdateHooks>,
    d: &'a RefCell<&'c mut dyn Dice>,
}
impl WarHooks for Fwd<'_, '_, '_> {
    fn presence(&self, isl: usize, side: u8) -> f64 {
        self.h.borrow_mut().presence(isl, side)
    }
    fn set_owner(&mut self, war: &mut War, isl: usize, side: u8, how: &str) {
        let mut h = self.h.borrow_mut();
        let mut d = self.d.borrow_mut();
        let ih: &mut dyn IslandHooks = &mut **h;
        war.set_owner(isl, side, how, ih, &mut **d);
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.h.borrow_mut().feed(text, kind);
    }
}
impl NavQueries for Fwd<'_, '_, '_> {
    fn wet(&mut self, x: f64, z: f64) -> bool {
        self.h.borrow_mut().wet(x, z)
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64) {
        self.h.borrow_mut().nearest_water(x, z)
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        self.h.borrow_mut().path(x0, z0, x1, z1)
    }
}
/// The builders as think() calls them (`makeAir`, `buildAA`, `makeShip`).
struct Build<'a, 'b> {
    h: &'a RefCell<&'b mut dyn UpdateHooks>,
}
impl Builders for Build<'_, '_> {
    fn make_air(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        ty: &str,
        side: u8,
        x: f64,
        y: f64,
        z: f64,
        target: Target,
    ) -> u64 {
        self.h.borrow_mut().make_air(w, d, ty, side, [x, y, z], target, false)
    }
    fn make_air_reinforce(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        ty: &str,
        side: u8,
        p: [f64; 3],
        target: Target,
        reinforce: bool,
    ) -> u64 {
        self.h.borrow_mut().make_air(w, d, ty, side, p, target, reinforce)
    }
    fn build_aa(&mut self, w: &mut War, d: &mut dyn Dice, isl: usize, side: u8) -> Option<usize> {
        let mut h = self.h.borrow_mut();
        let ih: &mut dyn IslandHooks = &mut **h;
        w.build_aa_on(isl, side, false, ih, d)
    }
    fn make_ship(&mut self, w: &mut War, d: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64 {
        self.h.borrow_mut().make_ship(w, d, ty, side, x, z, yaw)
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.h.borrow_mut().feed(text, kind);
    }
}
/// One die source shared by the defence and the war's callbacks inside it.
struct DiceFwd<'a, 'b>(&'a RefCell<&'b mut dyn Dice>);
impl Dice for DiceFwd<'_, '_> {
    fn random(&mut self) -> f64 {
        self.0.borrow_mut().random()
    }
}

/// The handle of a ship's gun or a structure for the defence (`Hit::Other`).
const STRUCT_TAG: u64 = 1 << 48;
const GUN_TAG: u64 = 2 << 48;
fn hit_of(t: HitT) -> Hit {
    match t {
        HitT::Unit(id) => Hit::Foe(FoeKey::Unit(id)),
        HitT::Player => Hit::Foe(FoeKey::Player),
        HitT::Struct(i, k) => Hit::Other(STRUCT_TAG | ((i as u64) << 20) | k as u64),
        HitT::Gun(id, k) => Hit::Other(GUN_TAG | (id << 8) | k as u64),
    }
}
fn hitt_of(h: Hit) -> Option<HitT> {
    match h {
        Hit::Foe(FoeKey::Unit(id)) => Some(HitT::Unit(id)),
        Hit::Foe(FoeKey::Player) => Some(HitT::Player),
        Hit::Foe(FoeKey::Sky) => None,
        Hit::Other(x) if x & (3 << 48) == STRUCT_TAG => {
            Some(HitT::Struct(((x >> 20) & 0x0fff_ffff) as usize, (x & 0xfffff) as usize))
        }
        Hit::Other(x) => Some(HitT::Gun((x & 0xffff_ffff_ffff) >> 8, (x & 0xff) as usize)),
    }
}

/// The war as the air defence's host (war.js's `createDefence({ ... })`): the war's own shoot / damage / hitTest, the
/// foes' live positions, the tech gate.
struct DefHost<'a, 'b> {
    w: &'a mut War,
    h: &'a mut dyn UpdateHooks,
    d: &'a RefCell<&'b mut dyn Dice>,
    pl: &'a Player,
    /// `_skyAim` as enemiesOf last set it
    sky: Vector3,
    /// structures with a defence unit knocked out by the defence's own fire (their units are told after the call)
    kills: Vec<(usize, usize)>,
}
impl DefenceEnv for DefHost<'_, '_> {
    fn time(&self) -> f64 {
        self.w.time
    }
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.h.terrain_h(x, z)
    }
    fn player(&self) -> Option<PlayerView> {
        let p = self.pl;
        Some(PlayerView { pos: p.pos, vel: p.vel, alive: p.alive, in_cave: p.in_cave, hit_r: p.hit_r })
    }
    fn shoot(&mut self, kind: &str, side: u8, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, life: f64) {
        self.w.shoot(kind, side, x, y, z, vx, vy, vz, life);
    }
    fn shoot_ball(&mut self, kind: &str, side: u8, p: Vector3, v: Vector3, ball: ngc_air::rounds::Ball) {
        self.w.shoot_ball(kind, side, p, v, ball);
    }
    fn set_cause(&mut self, cause: &'static str) {
        self.w.cause = Some(cause);
    }
    fn damage(&mut self, t: Hit, dmg: f64, side: u8) {
        let Some(t) = hitt_of(t) else {
            self.w.cause = None;
            return;
        }; // (the sky carrier's aim point: a proxy with no hit points)
        let alive: Vec<(usize, usize)> = self
            .w
            .islands
            .iter()
            .enumerate()
            .flat_map(|(i, isl)| {
                isl.structs.iter().enumerate().filter(|(_, s)| s.def.is_some() && !s.dead).map(move |(k, _)| (i, k))
            })
            .collect();
        let mut d = self.d.borrow_mut();
        self.w.damage(t, dmg, side, self.h, &mut **d);
        // (sim5) the cause named by `set_cause` serves this one call
        self.w.cause = None;
        for (i, k) in alive {
            if self.w.islands[i].structs[k].dead {
                self.kills.push((i, k));
            }
        }
    }
    fn hurt_player(&mut self, a: f64, why: &str) {
        self.h.hurt_player(a, why, None, None, None);
    }
    fn has_hit_test(&self) -> bool {
        true
    }
    fn hit_test(&mut self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<Hit> {
        self.w.hit_test(x, y, z, side, rad).map(hit_of)
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.h.feed(text, kind);
    }
    fn fx(&self) -> Option<FxEnv> {
        self.h.fx()
    }
    fn allow(&self, side: u8, key: &str) -> Option<bool> {
        Some(self.w.allow(side, key))
    }
    fn track(&self, key: FoeKey) -> Option<(Vector3, Vector3)> {
        match key {
            FoeKey::Player => Some((self.pl.pos, self.pl.vel)),
            FoeKey::Sky => {
                let c = self.w.carrier.and_then(|id| self.w.unit(id))?;
                Some((self.sky, c.v))
            }
            FoeKey::Unit(id) => self.w.unit(id).map(|u| (u.p, u.v)),
        }
    }
    fn down(&self, key: FoeKey) -> Option<bool> {
        match key {
            FoeKey::Unit(id) => self.w.unit(id).map(|u| u.dead || u.dying || u.gone),
            _ => Some(false),
        }
    }
}

impl War {
    /// The defence units' view of the war's flags (`o.dead`, `o.ship.sinking !== undefined`): the JS's units ARE the
    /// structures and gun mounts, read live.
    pub fn sync_defence(&mut self) {
        let mut flags: Vec<(u64, bool, Option<bool>)> = Vec::new();
        for i in &self.islands {
            for s in &i.structs {
                if let Some(id) = s.def {
                    flags.push((id, s.dead, None));
                }
            }
        }
        for u in &self.units {
            for g in &u.guns {
                if let Some(id) = g.def {
                    flags.push((id, g.dead, Some(u.sinking.is_some())));
                }
            }
        }
        for (id, dead, sinking) in flags {
            if let Some(x) = self.defence.unit_mut(id) {
                x.dead = dead;
                if let Some(s) = sinking {
                    x.ship_sinking = s;
                }
            }
        }
    }

    /// Each ship's gun mounts sit on her hull: their defence units' parent is the ship's mesh pose this frame.
    pub fn place_ship_guns(&mut self) {
        let mut poses: Vec<(u64, Vector3, ngc_core::three::Quaternion)> = Vec::new();
        for u in &self.units {
            if let Some((p, q)) = u.pose {
                for g in &u.guns {
                    if let Some(id) = g.def {
                        poses.push((id, p, q));
                    }
                }
            }
        }
        for (id, p, q) in poses {
            if let Some(x) = self.defence.unit_mut(id) {
                x.set_parent(p, q);
            }
        }
    }

    /// `W.update(dt, pl, peace)`: one step of the war.
    pub fn update(
        &mut self,
        dt: f64,
        pl: &Player,
        peace: bool,
        red: RedPlans<'_>,
        h: &mut dyn UpdateHooks,
        d: &mut dyn Dice,
    ) {
        self.time += dt;
        self.gone.clear();
        self.fx.clear();
        // TECH TREE: research runs on game time (onDone: our completions in the feed, the RUNAWAY's fielded units)
        for side in [1u8, 2] {
            let done = self.tech[side as usize].as_mut().and_then(|t| t.update(dt));
            if let Some(id) = done {
                let n = self.tech[side as usize].as_ref().unwrap().node(id).unwrap();
                h.research_done(side, n.name, !n.units.is_empty());
            }
        }
        h.mark(self, "tech");
        // the deck motion before aircraft use it, with the separation between overlapping hulls (ngc-naval)
        h.ships(self, dt, d);
        h.mark(self, "war.ships");
        // the aircraft (a unit added meanwhile is flown too: the JS's for-of over a growing array)
        let mut i = 0;
        while i < self.units.len() {
            if !self.units[i].ext && !self.units[i].dims {
                let id = self.units[i].id;
                self.update_air(id, dt, pl, peace, h, d);
            }
            i += 1;
        }
        let mut i = self.units.len();
        while i > 0 {
            i -= 1;
            if self.units[i].dead || self.units[i].gone {
                let u = self.units.remove(i); // (the mesh off the scene, the ship's effects: the renderer's)
                self.gone.push(u.clone());
                self.ghosts.retain(|g| g.id != u.id);
                self.ghosts.push(u);
            }
        }
        self.prune_ghosts();
        h.rot_tick(self, dt, d);
        h.mark(self, "war.air");
        self.update_proj(dt, pl, h, d);
        h.mark(self, "proj");
        self.update_guns(dt, pl, peace, h, d);
        h.mark(self, "war.guns+aa");
        h.gw_update(self, dt, pl, peace, d);
        h.mark(self, "war.ground");
        {
            let hc: RefCell<&mut dyn UpdateHooks> = RefCell::new(h);
            let dc: RefCell<&mut dyn Dice> = RefCell::new(d);
            let mut f = Fwd { h: &hc, d: &dc };
            self.update_capture(dt, pl, &mut f);
            self.update_economy_fed(dt, &mut |t, k| hc.borrow_mut().feed(t, k));
            self.update_battleship(dt, &mut **dc.borrow_mut());
            self.update_freighters(dt, &mut f);
            if !peace {
                self.think_t -= dt;
                if self.think_t <= 0.0 {
                    self.think_t = 2.0;
                    self.research_tick(2, Some(pl), &f);
                    self.research_tick(1, Some(pl), &f);
                    self.plans(pl, red, &hc, &dc);
                }
            }
            let h = hc.into_inner();
            let d = dc.into_inner();
            h.air_frame(self, dt, pl, d);
            self.deck_frame(dt, h, d);
            h.mark(self, "war.ai+deck");
            // the buildings' own clocks (WORLD: a RUNAWAY site grows; the dishes, beams, flags: the renderer's)
            for isl in &mut self.islands {
                for s in &mut isl.structs {
                    if let Some(l) = s.look.as_mut() {
                        l.tick(dt, d);
                    }
                }
            }
            h.mark(self, "war.structs");
        }
        self.prune_ghosts();
    }

    /// The commanders' dispatch: `W.redAI.think(pl, think)` or the war's own (`GW.think(pl); think(pl);
    /// W.air.think(pl)`); a doctrine that is not built in runs `groundArm`, its think, `airArm`, `naval`.
    fn plans(
        &mut self,
        pl: &Player,
        red: RedPlans<'_>,
        hc: &RefCell<&mut dyn UpdateHooks>,
        dc: &RefCell<&mut dyn Dice>,
    ) {
        let doc = match red {
            RedPlans::Doctrine(doc) if !doc.builtin => Some(doc),
            _ => None,
        };
        let (mg, ma) = doc.map_or((None, None), |doc| (Some(doc.mix.ground), Some(doc.mix.air)));
        {
            let mut h = hc.borrow_mut();
            let mut d = dc.borrow_mut();
            h.gw_think(self, pl, mg, &mut **d);
        }
        {
            let mut nav = Fwd { h: hc, d: dc };
            let mut b = Build { h: hc };
            let mut dd = DiceFwd(dc);
            match doc {
                None => self.think(pl, &mut dd, &mut nav, &mut b),
                Some(doc) => self.red_think(doc, pl, &mut dd, &mut nav, &mut b),
            }
        }
        {
            let mut h = hc.borrow_mut();
            let mut d = dc.borrow_mut();
            h.air_think(self, pl, ma, &mut **d);
        }
        if let Some(doc) = doc {
            // naval(): the naval mix scales the yards' rate
            let m = doc.mix.naval;
            if m != 1.0 && self.battleship.is_none() && self.allow(2, "battleship") {
                self.e.bship = max(0.0, self.e.bship + 2.0 * 0.14 * (m - 1.0) * self.tech_mod(2, "bship.rate"));
            }
        }
    }

    // ------------------------------------------------------------------ the aircraft
    /// war.js `makeAir`'s own aircraft (when the rotary module makes none: `ROT.make` answered null): a drone,
    /// transport, escort or gunship of the war's own, with the tech tree's armour (`hp.<type>`), its gun's clock and
    /// rotor phase drawn (two dice). The host gives the id. Returns it.
    #[allow(clippy::too_many_arguments)]
    pub fn make_air_own(
        &mut self,
        id: u64,
        ty: &str,
        side: u8,
        p: [f64; 3],
        target: Target,
        reinforce: bool,
        d: &mut dyn Dice,
    ) -> u64 {
        // (the model: buildDrone / buildTransport / buildTomcat / buildGunship, the renderer's)
        let hp = match ty {
            "drone" => 5.0,
            "transport" => 7.0,
            "gunship" => 3.0,
            "escort" => 4.0,
            _ => f64::NAN,
        };
        let r = if ty == "transport" {
            4.5
        } else if ty == "escort" {
            4.0
        } else {
            3.2
        };
        let cd = rnd2(d, 1.0, 2.5);
        let ph = rnd(d, 6.28, None);
        let mut u = Unit {
            id,
            ty: ty.into(),
            side,
            p: Vector3::new(p[0], p[1], p[2]),
            v: Vector3::default(),
            yaw: 0.0,
            hp,
            hp_max: hp,
            r,
            cd,
            ph,
            state: Some("go".into()),
            target,
            reinforce,
            ..Default::default()
        };
        let k = self.tech_mod(side, &format!("hp.{ty}"));
        if k != 1.0 {
            u.hp *= k;
            u.hp_max *= k;
        }
        self.units.push(u);
        id
    }

    /// `cruise(x, z, alt)`: the height to fly at over land, sea or a deck.
    fn cruise(&self, x: f64, z: f64, alt: f64, h: &mut dyn UpdateHooks) -> f64 {
        let t = h.terrain_h(x, z);
        let dk = h.deck_y(self, x, z, 0);
        max(max(t, 0.0), dk) + alt
    }

    /// `flyTo(u, tx, ty, tz, sp, dt, k = 1.4)`: steer the velocity towards the point, stay over the ground and decks, turn
    /// into the direction of flight. Returns the distance (in plan) to the point.
    #[allow(clippy::too_many_arguments)]
    fn fly_to(&mut self, id: u64, tx: f64, ty: f64, tz: f64, sp: f64, dt: f64, k: f64, h: &mut dyn UpdateHooks) -> f64 {
        let u = self.unit_mut(id).unwrap();
        let dx = tx - u.p.x;
        let dz = tz - u.p.z;
        let d = or(hypot2(dx, dz), 1.0);
        let s = min(sp, d * 0.8);
        let w = Vector3::new(dx / d * s, (ty - u.p.y) * 1.2, dz / d * s);
        u.v = u.v.lerp(w, 1.0 - exp(-k * dt));
        u.p = u.p.add_scaled_vector(u.v, dt);
        let p = u.p;
        let t = h.terrain_h(p.x, p.z);
        let dk = h.deck_y(self, p.x, p.z, 0);
        let floor = max(max(t, 0.0), dk) + 2.5;
        let u = self.unit_mut(id).unwrap();
        if u.p.y < floor {
            u.p.y = floor;
            u.v.y = max(0.0, u.v.y);
        }
        if hypot2(u.v.x, u.v.z) > 2.0 {
            u.yaw += ang_diff(u.yaw, atan2(-u.v.x, -u.v.z)) * min(1.0, 3.0 * dt);
        }
        d
    }

    /// `updateAir(u, dt, pl)`.
    fn update_air(&mut self, id: u64, dt: f64, pl: &Player, peace: bool, h: &mut dyn UpdateHooks, d: &mut dyn Dice) {
        let u = self.unit_mut(id).unwrap();
        if u.rot {
            h.rot_update(self, id, dt, pl, peace, d); // rotary units fly themselves (dying too)
            return;
        }
        u.ph += dt;
        if u.dying {
            u.v.y -= 15.0 * dt;
            u.p = u.p.add_scaled_vector(u.v, dt);
            // (the mesh tumbles: the renderer's) fx.add.spawn(..., rnd(-1, 1), rnd(0, 2), rnd(-1, 1), rnd(0.25, 0.5),
            // ..., rnd(.4, .6), ...): five dice; fx.trail
            rnd2(d, -1.0, 1.0);
            rnd2(d, 0.0, 2.0);
            rnd2(d, -1.0, 1.0);
            rnd2(d, 0.25, 0.5);
            rnd2(d, 0.4, 0.6);
            let p = u.p;
            let t = h.terrain_h(p.x, p.z);
            let dk = h.deck_y(self, p.x, p.z, 0);
            let gy = max(max(t, 0.0), dk);
            if p.y < gy + 0.5 {
                // (wet: the explosion's look; `isWater(...) && W.deckY(...) < 0`)
                if h.is_water(p.x, p.z) {
                    let _wet = h.deck_y(self, p.x, p.z, 0) < 0.0;
                }
                self.cause = Some("crash"); // (sim5, the kill table: an aircraft falling in)
                self.blast(p.x, gy + 1.0, p.z, 6.0, 3.0, 0, false, pl, h, d);
                self.cause = None;
                self.unit_mut(id).unwrap().dead = true;
            }
            return;
        }
        if u.flown {
            h.air_update(self, id, dt, pl, d); // real flight models flown by the AI pilot (units/air/airwar.js)
            return;
        }
        if u.ty == "gunship" {
            self.update_gunship(id, dt, pl, h, d);
        } else {
            self.update_lander(id, dt, h);
        }
        // (rotors, the lamp, the mesh: the renderer's) the smoke of a hurt aircraft draws a die
        let u = self.unit(id).unwrap();
        if u.hp < u.hp_max * 0.5 {
            d.random();
        }
    }

    /// `updateLander(u, dt)`: our drones and their transports fly to the island, land on the pad, hold it.
    fn update_lander(&mut self, id: u64, dt: f64, h: &mut dyn UpdateHooks) {
        let u = self.unit(id).unwrap();
        let (side, ty) = (u.side, u.ty.clone());
        let tgt = match u.target {
            Target::Island(i) if self.islands[i].owner != side => Some(i),
            _ => None,
        };
        let Some(ii) = tgt else {
            // job done or someone beat us to it: pick another or go home
            let next = if side == 2 { self.pick_expansion(None) } else { None };
            if let Some(n) = next
                && side == 2
            {
                let u = self.unit_mut(id).unwrap();
                u.target = Target::Island(n);
                u.landed = false;
                return;
            }
            self.unit_mut(id).unwrap().target = Target::None;
            let [x, _y, z] = self.launch_point(side);
            let p = self.unit(id).unwrap().p;
            let cy = self.cruise(p.x, p.z, 30.0, h);
            let dd = self.fly_to(id, x, cy, z, 20.0, dt, 1.4, h);
            if dd < 12.0 {
                self.unit_mut(id).unwrap().dead = true; // stowed back aboard
            }
            return;
        };
        let pad = self.islands[ii].pad;
        let p = self.unit(id).unwrap().p;
        let dd = hypot2(pad.x - p.x, pad.z - p.z);
        if dd > 6.0 {
            let ty_ = if dd > 60.0 { self.cruise(p.x, p.z, 30.0, h) } else { pad.h + 8.0 };
            self.fly_to(id, pad.x, ty_, pad.z, if ty == "drone" { 24.0 } else { 19.0 }, dt, 1.4, h);
            self.unit_mut(id).unwrap().landed = false;
            return;
        }
        // over the pad: settle and hold
        let u = self.unit_mut(id).unwrap();
        u.p.x += (pad.x - u.p.x) * min(1.0, 2.0 * dt);
        u.p.z += (pad.z - u.p.z) * min(1.0, 2.0 * dt);
        let gy = pad.h + if ty == "transport" { 1.9 } else { 1.2 };
        u.p.y += (gy - u.p.y) * min(1.0, 2.0 * dt);
        u.v = u.v.multiply_scalar(exp(-3.0 * dt));
        u.landed = (u.p.y - gy).abs() < 0.5;
    }

    /// Whether a gunship's target is gone (`t.dead || t.gone || (t.side !== undefined && t.side !== 1)`).
    fn target_gone(&self, t: Target) -> bool {
        match t {
            Target::Unit(id) => self.unit_or_ghost(id).is_none_or(|u| u.dead || u.gone || u.side != 1),
            Target::Struct(i, k) => {
                let s = &self.islands[i].structs[k];
                s.dead || s.side != 1
            }
            Target::Island(i) => self.islands[i].owner != 1,
            _ => false,
        }
    }

    /// `updateGunship(u, dt, pl)`: hunt the player when close, otherwise strike the assigned target or guard its patch.
    fn update_gunship(&mut self, id: u64, dt: f64, pl: &Player, h: &mut dyn UpdateHooks, d: &mut dyn Dice) {
        let u = self.unit_mut(id).unwrap();
        let rt = u.retarget.unwrap_or(0.0) - dt;
        u.retarget = Some(rt);
        if rt <= 0.0 {
            u.retarget = Some(1.0);
            let pd = if pl.alive && !pl.in_cave { pl.pos.distance_to(u.p) } else { 1e9 };
            let det = pl.detect.unwrap_or(1.0);
            if pd < (if u.target == Target::Player { 260.0 } else { 170.0 }) * det {
                u.target = Target::Player;
            } else if u.target == Target::Player {
                u.target = Target::None;
            }
            let t = self.unit(id).unwrap().target;
            if t != Target::None && t != Target::Player && self.target_gone(t) {
                self.unit_mut(id).unwrap().target = Target::None;
            }
            if self.unit(id).unwrap().target == Target::None {
                let up = self.unit(id).unwrap().p;
                let mut best = None;
                let mut bd = 160.0;
                for o in &self.units {
                    if o.side == 1
                        && !o.dead
                        && !o.dying
                        && (o.ty == "drone" || o.ty == "escort" || o.ty == "squad")
                        && o.p.distance_to(up) < bd
                    {
                        best = Some(o.id);
                        bd = o.p.distance_to(up);
                    }
                }
                if let Some(b) = best {
                    self.unit_mut(id).unwrap().target = Target::Unit(b);
                } else {
                    let raid = self.unit(id).unwrap().raid;
                    if raid != Target::None {
                        let gone = self.target_gone(raid);
                        let u = self.unit_mut(id).unwrap();
                        if gone {
                            u.raid = Target::None;
                            u.target = Target::None;
                        } else {
                            u.target = raid;
                        }
                    }
                }
            }
        }
        let u = self.unit(id).unwrap();
        let tp = match u.target {
            Target::Player => Some((pl.pos, pl.vel)),
            Target::Unit(t) => self.unit_or_ghost(t).map(|o| (o.p, o.v)),
            Target::Struct(i, k) => {
                let s = &self.islands[i].structs[k];
                Some((Vector3::new(s.x, s.y + s.h, s.z), Vector3::default()))
            }
            _ => None,
        };
        let (ph, phase, time) = (u.ph, u.phase.unwrap_or(f64::NAN), self.time);
        if let Some((tpv, tv)) = tp {
            let (tx, ty, tz) = (tpv.x, tpv.y, tpv.z);
            // circle-strafe at 40-60 m
            let a = ph * 0.5 + phase;
            let r = 48.0;
            let p = u.p;
            let cy = max(self.cruise(p.x, p.z, 14.0, h), ty + 6.0 + sin(ph) * 4.0);
            self.fly_to(id, tx + cos(a) * r, cy, tz + sin(a) * r, 17.0 + time / 120.0, dt, 1.6, h);
            let u = self.unit_mut(id).unwrap();
            u.cd -= dt;
            let dd = hypot3(tx - u.p.x, ty - u.p.y, tz - u.p.z);
            if u.cd <= 0.0 && dd < 110.0 {
                u.cd = max(0.8, 2.2 - time / 400.0) + rnd(d, 0.8, None);
                let t = dd / 55.0;
                let vx = tx + tv.x * t * 0.6 + rnd2(d, -3.0, 3.0);
                let vy = ty + tv.y * t * 0.6 + rnd2(d, -2.0, 2.0);
                let vz = tz + tv.z * t * 0.6 + rnd2(d, -3.0, 3.0);
                let u = self.unit(id).unwrap();
                let v = Vector3::new(vx, vy, vz).sub(u.p).normalize().multiply_scalar(55.0);
                let p = u.p;
                self.shoot("b", 2, p.x, p.y - 0.8, p.z, v.x, v.y, v.z, 3.0); // (the shot's sound: the program's)
            }
        } else {
            // guard: orbit the home point
            let home = u.home.unwrap_or([f64::NAN; 2]);
            let hx = home[0] + cos(ph * 0.15 + phase) * 70.0;
            let hz = home[1] + sin(ph * 0.15 + phase) * 70.0;
            let p = u.p;
            let cy = self.cruise(p.x, p.z, 26.0 + sin(ph) * 4.0, h);
            self.fly_to(id, hx, cy, hz, 12.0, dt, 1.4, h);
        }
    }

    // ------------------------------------------------------------------ the guns
    /// `enemiesOf(side, pl)`: the aircraft (not the squads on the ground) of the other side, the player (for the
    /// RUNAWAY's guns), the flying ALBATROSS's aim point. Returns the foes and the aim point (`_skyAim`).
    pub fn enemies_of(&self, side: u8, pl: &Player) -> (Vec<Foe>, Option<Vector3>) {
        let mut list = Vec::new();
        for u in &self.units {
            if u.side != side && !u.dead && !u.dying && !u.dims && !u.ground {
                list.push(Foe {
                    key: FoeKey::Unit(u.id),
                    p: u.p,
                    v: u.v,
                    hp: Some(u.hp),
                    r: if u.r.is_nan() { None } else { Some(u.r) },
                    vis: None,
                    dead: u.dead,
                    dying: u.dying,
                    gone: u.gone,
                });
            }
        }
        if side == 2 && pl.alive && !pl.in_cave {
            list.push(Foe {
                key: FoeKey::Player,
                p: pl.pos,
                v: pl.vel,
                hp: None,
                r: None,
                vis: Some(pl.detect.unwrap_or(1.0)),
                dead: false,
                dying: false,
                gone: false,
            });
        }
        let mut sky = None;
        if side == 2
            && let Some(sc) = self.carrier.and_then(|id| self.unit(id))
            && sc.sky.as_ref().is_some_and(|s| s.up)
            && sc.p.y > 8.0
            && sc.sinking.is_none()
        {
            let p = Vector3::new(sc.p.x, sc.p.y + 4.0, sc.p.z);
            sky = Some(p);
            list.push(Foe {
                key: FoeKey::Sky,
                p,
                v: sc.v,
                hp: None,
                r: None,
                vis: None,
                dead: false,
                dying: false,
                gone: false,
            });
        }
        (list, sky)
    }

    /// The foes' flags as they are now (the JS's foe objects are the units themselves, read live).
    fn refresh(&self, foes: &mut [Foe]) {
        for f in foes {
            if let FoeKey::Unit(id) = f.key
                && let Some(u) = self.unit(id)
            {
                f.p = u.p;
                f.v = u.v;
                f.hp = Some(u.hp);
                f.dead = u.dead;
                f.dying = u.dying;
                f.gone = u.gone;
            }
        }
    }

    /// `gunFire(g, gx, gy, gz, side, dt, foes, range)`: a generic mount (no defence unit) leads the nearest foe: flak
    /// bursts at range, a tracer stream close in. Returns where it laid the gun (`aimYaw`, `aimPitch`), if it did.
    #[allow(clippy::too_many_arguments)]
    fn gun_fire(
        &mut self,
        cd: &mut f64,
        gx: f64,
        gy: f64,
        gz: f64,
        side: u8,
        dt: f64,
        foes: &[Foe],
        range: f64,
        d: &mut dyn Dice,
    ) -> Option<(f64, f64)> {
        *cd -= dt;
        if *cd > 0.0 {
            return None;
        }
        if self.tun.scale.real() && side == 1 {
            return self.gun_fire_real(cd, Vector3::new(gx, gy, gz), foes, d);
        }
        let mut best: Option<&Foe> = None;
        let mut bd = range;
        for f in foes {
            let dd = hypot3(f.p.x - gx, f.p.y - gy, f.p.z - gz);
            if dd < bd && dd < range * f.vis.unwrap_or(1.0) && f.p.y > gy - 4.0 {
                bd = dd;
                best = Some(f);
            }
        }
        let Some(best) = best else {
            *cd = 0.5;
            return None;
        };
        let t = bd / 90.0;
        let ax = best.p.x + best.v.x * t - gx;
        let ay = best.p.y + best.v.y * t - gy;
        let az = best.p.z + best.v.z * t - gz;
        let al = or(hypot3(ax, ay, az), 1.0);
        let aim = (atan2(-ax, -az), asin(clamp(ay / al, -1.0, 1.0)));
        if bd < 45.0 {
            // tracer stream
            *cd = if side == 1 { 0.12 } else { 0.2 };
            let sp = 140.0;
            let e = if side == 1 { 0.02 } else { 0.05 };
            let vx = (ax / al + rnd2(d, -e, e)) * sp;
            let vy = (ay / al + rnd2(d, -e, e)) * sp;
            let vz = (az / al + rnd2(d, -e, e)) * sp;
            self.shoot("ciws", side, gx, gy, gz, vx, vy, vz, 0.6);
        } else {
            *cd = if side == 1 { 0.7 } else { 1.1 + rnd(d, 0.6, None) - min(0.5, self.time / 900.0) };
            let err = (if best.is_player() { 7.0 } else { 5.0 }) * (bd / 100.0);
            let bx = gx + ax + rnd2(d, -err, err);
            let by = gy + ay + rnd2(d, -err, err);
            let bz = gz + az + rnd2(d, -err, err);
            let d2 = hypot3(bx - gx, by - gy, bz - gz);
            self.shoot(
                "flak",
                side,
                gx,
                gy,
                gz,
                (bx - gx) / d2 * 90.0,
                (by - gy) / d2 * 90.0,
                (bz - gz) / d2 * 90.0,
                d2 / 90.0,
            );
        }
        Some(aim)
    }

    /// (scale1, `Scale::Real`) The TASK FORCE's generic mount as the M163 VADS it stands for: the M61A1's M56 on
    /// real ballistics out to its maximum effective range against aircraft (1,200 m, FM 44-1-2), a tracer stream all
    /// the way (the VADS has no airburst round), laid by the fire-control solution for the round as it flies; the
    /// JS's cadence (0.12 s) and error (0.02 rad). The RUNAWAY's generic guns (no real weapon) keep the JS's rules.
    fn gun_fire_real(&mut self, cd: &mut f64, g: Vector3, foes: &[Foe], d: &mut dyn Dice) -> Option<(f64, f64)> {
        use ngc_air::rounds::{Ball, aim, spec};
        let s = spec(Ball::M56);
        let range = s.effective;
        let mut best: Option<&Foe> = None;
        let mut bd = range;
        for f in foes {
            let dd = f.p.distance_to(g);
            if dd < bd && dd < range * f.vis.unwrap_or(1.0) && f.p.y > g.y - 4.0 {
                bd = dd;
                best = Some(f);
            }
        }
        let Some(best) = best else {
            *cd = 0.5;
            return None;
        };
        let (dir, _) = aim(s, g, Vector3::default(), best.p, best.v)?;
        *cd = 0.12;
        let e = 0.02;
        let n = Vector3::new(dir.x + rnd2(d, -e, e), dir.y + rnd2(d, -e, e), dir.z + rnd2(d, -e, e));
        self.shoot_ball("ciws", 1, g, n.multiply_scalar(s.mv), Ball::M56);
        Some((atan2(-dir.x, -dir.z), asin(clamp(dir.y, -1.0, 1.0))))
    }

    /// One defence unit's frame with the war as its host; the structures it knocked out are told to their units after.
    fn def_update(
        &mut self,
        def_id: u64,
        dt: f64,
        foes: &[Foe],
        sky: Vector3,
        pl: &Player,
        h: &mut dyn UpdateHooks,
        d: &mut dyn Dice,
    ) {
        self.sync_defence();
        let Some(ui) = self.defence.units.iter().position(|u| u.id == def_id) else { return };
        let mut def = std::mem::replace(&mut self.defence, Defence::new());
        let dc: RefCell<&mut dyn Dice> = RefCell::new(d);
        let kills = {
            let mut env = DefHost { w: self, h, d: &dc, pl, sky, kills: Vec::new() };
            let mut dd = DiceFwd(&dc);
            def.update(&mut env, ui, dt, foes, &mut dd);
            env.kills
        };
        self.defence = def;
        self.def_kills(kills);
    }
    fn def_kills(&mut self, kills: Vec<(usize, usize)>) {
        for (i, k) in kills {
            let sam = self.islands[i].structs[k].sam.is_some();
            if let Some(u) = self.def_unit(i, k) {
                u.dead = true;
                if sam {
                    crate::defence::sa2::set_state(u, true);
                }
            }
        }
    }

    /// `updateGuns(dt, pl, peace)`: the guns going up; each gun's defence unit (or a generic mount's gunFire); the
    /// ships' guns knocked out rebuilt when their side can pay.
    pub fn update_guns(&mut self, dt: f64, pl: &Player, peace: bool, h: &mut dyn UpdateHooks, d: &mut dyn Dice) {
        let (mut f1, _) = self.enemies_of(1, pl);
        let (mut f2, sky) = self.enemies_of(2, pl);
        let sky = sky.unwrap_or_default();
        for ii in 0..self.islands.len() {
            for k in 0..self.islands[ii].structs.len() {
                let s = &self.islands[ii].structs[k];
                if s.kind != "aa" || s.dead || (peace && s.side == 2) {
                    continue;
                }
                if s.building > 0.0 {
                    let s = &mut self.islands[ii].structs[k];
                    s.building -= dt; // (the mesh grows: the renderer's)
                    if s.building <= 0.0 && s.side == 1 {
                        let line = format!("{}: AA GUN READY", self.islands[ii].name);
                        h.feed(&line, "good");
                    }
                    continue;
                }
                let side = s.side;
                if let Some(id) = s.def {
                    let foes = if side == 1 { &mut f1 } else { &mut f2 };
                    self.refresh(foes);
                    let foes = foes.clone();
                    self.def_update(id, dt, &foes, sky, pl, h, d);
                    continue;
                }
                let (x, y, z) = (s.x, s.y + 2.4, s.z);
                let mut cd = s.cd;
                let foes = if side == 1 { f1.clone() } else { f2.clone() };
                let aim = self.gun_fire(&mut cd, x, y, z, side, dt, &foes, 150.0, d);
                let s = &mut self.islands[ii].structs[k];
                s.cd = cd;
                if aim.is_some() {
                    s.aim = aim; // (the turret follows: the renderer's)
                }
            }
        }
        let mut ui = 0;
        while ui < self.units.len() {
            let u = &self.units[ui];
            if !(u.dims && u.sinking.is_none() && !(peace && u.side == 2)) {
                ui += 1;
                continue;
            }
            let (uid, side) = (u.id, u.side);
            for gk in 0..self.units[ui].guns.len() {
                let g = self.units[ui].guns[gk];
                if g.dead {
                    let g = &mut self.units[ui].guns[gk];
                    g.rebuild -= dt;
                    let rb = g.rebuild;
                    if rb <= 0.0 && self.store(side).mat >= 10.0 {
                        self.store(side).mat -= 10.0;
                        let g = &mut self.units[ui].guns[gk];
                        g.dead = false;
                        g.hp = g.max;
                    }
                    continue;
                }
                if let Some(id) = g.def {
                    let foes = if side == 1 { &mut f1 } else { &mut f2 };
                    self.refresh(foes);
                    let foes = foes.clone();
                    self.def_update(id, dt, &foes, sky, pl, h, d);
                    // (a unit's war record may have moved in the vector: find the ship again)
                    ui = self.units.iter().position(|u| u.id == uid).unwrap_or(ui);
                    continue;
                }
                let mut cd = g.cd;
                let foes = if side == 1 { f1.clone() } else { f2.clone() };
                let aim = self.gun_fire(&mut cd, g.pos.x, g.pos.y + 2.0, g.pos.z, side, dt, &foes, g.range, d);
                let g = &mut self.units[ui].guns[gk];
                g.cd = cd;
                if aim.is_some() {
                    g.aim = aim;
                }
            }
            ui += 1;
        }
        // DEFENCE hook: missiles in flight, beams, the cockpit warning
        self.sync_defence();
        let mut def = std::mem::replace(&mut self.defence, Defence::new());
        let dc: RefCell<&mut dyn Dice> = RefCell::new(d);
        let kills = {
            let mut env = DefHost { w: self, h, d: &dc, pl, sky, kills: Vec::new() };
            let mut dd = DiceFwd(&dc);
            def.tick(&mut env, dt, &mut dd);
            env.kills
        };
        self.defence = def;
        self.def_kills(kills);
    }

    // ------------------------------------------------------------------ the deck
    /// `deckFrame(dt)`: what fouls the ALBATROSS's deck (our helicopters sitting or hovering low on it, the player's
    /// own) and whether someone wants to land; the deck's queue runs on them.
    fn deck_frame(&mut self, dt: f64, h: &mut dyn UpdateHooks, d: &mut dyn Dice) {
        let c = self.carrier.and_then(|id| self.unit(id));
        let ok = c.is_some_and(|c| c.sinking.is_none() && !c.sky.as_ref().is_some_and(|s| s.up));
        let mut obs = Vec::new();
        let mut landing_pl = false;
        if ok {
            let c = c.unwrap();
            for u in &self.units {
                if !u.rot
                    || u.dead
                    || u.stowed
                    || u.side != 1
                    || (u.p.x - c.p.x).abs() > 80.0
                    || (u.p.z - c.p.z).abs() > 80.0
                {
                    continue;
                }
                let (lx, lz) = to_local(c.p, c.yaw, u.p.x, u.p.z);
                let hy = u.p.y - c.p.y - c.dims_deck;
                if hy < 14.0 && lx.abs() < 16.0 && lz.abs() < 64.0 {
                    let what = if u.kind.as_deref() == Some("ch46") { "SEA KNIGHT" } else { "HELICOPTER" };
                    obs.push(DeckObstacle { lx, lz, r: 9.0, why: format!("A {what} ON THE DECK") });
                }
            }
            let (ex, landing) = h.deck_player(self);
            obs.extend(ex);
            landing_pl = landing;
        }
        let landing = ok && (self.time - h.deck_want_t().unwrap_or(-1e9) < 0.6 || landing_pl);
        h.deck_update(self, dt, ok, &obs, landing, d);
        // (the JBD and the directors on the ALBATROSS: the deck's and the ship's parts)
    }

    /// The ships' phase alone (for a host that runs it apart from `update`): `u._frameP`, sail, shove, deck velocity
    /// are ngc-naval's; the war only places its ships' gun mounts afterwards.
    pub fn after_ships(&mut self) {
        self.place_ship_guns();
    }

    /// `fwdX`, `fwdZ` (a heading's forward vector).
    pub fn fwd(yaw: f64) -> (f64, f64) {
        (fwd_x(yaw), fwd_z(yaw))
    }
}
