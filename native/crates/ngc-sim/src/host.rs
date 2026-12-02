//! The program's side of the war (what main.js and tools/sim/headless.mjs hold around war.js): every domain the war
//! does not own, on its port, held for the whole war, answering the war's hooks in the war's order. Moved here from
//! ngc-war's tests/nativewar.rs (ninth war pass), with the frame's read-back captured as it happens (the feed's lines,
//! the ground war's events, the hurts aimed at the player).
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ngc_air::rotary::embark::{CrewMember, StickPt};
use ngc_air::rotary::host::{Kind, Landed, Pose, Rotary, ShipAtt, SquadId, Squads};
use ngc_air::rotary::transportai::Target as LzTarget;
use ngc_core::dice::Dice;
use ngc_core::jsmath::{cos, hypot2, hypot3, max, sin};
use ngc_core::three::{Quaternion, Vector3};
use ngc_naval::deckcrew::{CrewMode as NavalMode, CrewSpec, DeckCrew};
use ngc_naval::deckops::{DeckAircraft, DeckHooks, DeckOps, Entry, Obstacle, Request, Tow};
use ngc_naval::navy::{Navy, NavyHost, refit_guns};
use ngc_naval::ships::ShipParts;
use ngc_war::SimZone;
use ngc_war::awwar::{self, AirState, AwHooks};
use ngc_war::commanderai::TaskForceOrders;
use ngc_war::fleet::Fleet;
use ngc_war::groundwar::groundsim::{GroundSim, GsIsland, RichOpt};
use ngc_war::groundwar::groundwar::{GroundWar, GwTransport, Lz, Stick, gw_t};
use ngc_war::groundwar::marines::Marines;
use ngc_war::groundwar::onwar::gw_call;
use ngc_war::islands::IslandHooks;
use ngc_war::orders::OrderHooks;
use ngc_war::rotwar::{self, ModelDice, RotHooks};
use ngc_war::runaway::sandbox::SbEvent;
use ngc_war::squad::{PoolStick, SquadPool};
use ngc_war::strike::StrikeWing;
use ngc_war::telemetry::Telemetry;
use ngc_war::think::{Builders, NavQueries};
use ngc_war::tick::TickHooks;
use ngc_war::update::{DeckObstacle, UpdateHooks};
use ngc_war::war::{Player as WarPlayer, Target, War};

use crate::view::{FeedLine, PlayerHurt};
use crate::wing::{FeedOnly, JetIds, StrikeEnv, sync_in, sync_out};

/// SIM MODE's listener: far from every fight (tools/sim/headless.mjs puts the camera there).
pub const FAR_EAR: [f64; 3] = [5e4, 5e4, 5e4];

/// The player's deck entries' ids start here (far above the war's).
pub(crate) const PL_ENTRY: u64 = 1 << 60;

/// What happened over the war, for a summary (the headless runner's counters).
#[derive(Clone, Debug, Default)]
pub struct WarLog {
    /// Every line of the feed: (game time, text, kind: 'info', 'good', 'bad', ...).
    pub feed: Vec<(f64, String, String)>,
    /// Every change of an island's owner: (game time, island index, new owner); the start's at t 0.
    pub owners: Vec<(f64, usize, u8)>,
    /// What was built: "air <type> (side <s>)" / "ship <type> (side <s>)" -> how many.
    pub made: BTreeMap<String, usize>,
    pub landings: usize,
    pub hot_lz: usize,
    pub escorts: usize,
    /// The TASK FORCE commander's orders and their answers: (game time, "call: answer").
    pub orders: Vec<(f64, String)>,
}

/// The frame's captures (cleared at the start of each step).
#[derive(Clone, Debug, Default)]
pub(crate) struct Frame {
    pub feed: Vec<FeedLine>,
    pub hurt: Vec<PlayerHurt>,
    pub ground: Vec<SbEvent>,
}

/// Every domain the war does not own, held for the whole war.
pub(crate) struct Host {
    pub zone: Rc<RefCell<SimZone>>,
    pub navy: Option<Navy>,
    pub rot: Option<Rotary>,
    pub air: Option<AirState>,
    pub gw: Option<GroundWar>,
    pub deck: Option<DeckOps>,
    pub want_t: Option<f64>,
    pub people: Rc<RefCell<SquadPool>>,
    pub models: ModelDice,
    pub hot: BTreeMap<u64, usize>,
    /// each ship's gun mounts on the hull (the defence's guns ride them)
    pub gun_lp: BTreeMap<u64, Vec<Vector3>>,
    /// the player as the war reads him this frame (`PL`)
    pub pl: WarPlayer,
    pub next: Cell<u64>,
    pub crews: u64,
    /// the rotary module's deck crews (naval/deckcrew.js on ngc-naval), by the crew's id
    pub deck_crews: BTreeMap<u64, DeckCrew>,
    pub time: f64,
    /// the listener (`ctx.ear`: the camera; SIM MODE's is far away)
    pub ear: [f64; 3],
    /// SIM MODE (`ctx.headless`): no deck crew walking
    pub headless: bool,
    /// the battle maps' bake budget a step, in rows (SIM MODE's `bakeMs` 2 as rows)
    pub bake_rows: usize,
    pub log: WarLog,
    pub frame: Frame,
    /// how many of the ground war's current events the frame has taken
    pub gw_seen: usize,
    /// SIM MODE's AI Hornet strike wing (sim/strike.js) and the fleet's ledger it draws its jets from
    pub strike: Option<StrikeWing>,
    pub fleet: Option<Fleet>,
    /// the wing's jets: their ids in the war and the air war
    pub jet_ids: JetIds,
    /// the jets the wing brought home (`u.recovered`: the telemetry does not count them lost)
    pub recovered: BTreeSet<u64>,
    /// SIM MODE's telemetry (sim/telemetry.js)
    pub tel: Option<Telemetry>,
    /// the player's part in the ALBATROSS's deck queue this frame (main.js `war.deckHooks`)
    pub pl_deck: crate::player::PlayerDeck,
    /// the step's phases timed (`W.update`'s marks, the perf HUD's laps), when a program asks ([`crate::Sim::profile`])
    pub laps: Option<Laps>,
    /// the player's jets in the deck's queue: (the program's handle, the deck entry)
    pub pl_jets: Vec<(u64, u64)>,
    /// the player's deck entries made (their ids are apart from the war's: `PL_ENTRY`)
    pub pl_entries: u64,
    /// what the deck did with his jets since the step began
    pub pl_deck_news: Vec<crate::deck::PlayerDeckNews>,
    /// the fog of war's last word (`W.setVisibility`)
    pub vis: std::sync::Arc<crate::calls::Visibility>,
    /// where the player's Sea Knight is while it is out (ch46craft.js 92 `war.rotary.blocked`)
    pub pl_sea_knight: Option<[f64; 2]>,
}

impl Host {
    pub fn new(zone: Rc<RefCell<SimZone>>, sea_state: f64, pl: WarPlayer, ear: [f64; 3], bake_rows: usize) -> Host {
        Host {
            zone,
            navy: Some(Navy::new(sea_state)),
            rot: None,
            air: None,
            gw: None,
            deck: None,
            want_t: None,
            people: Rc::new(RefCell::new(SquadPool::default())),
            models: ModelDice::default(),
            hot: BTreeMap::new(),
            gun_lp: BTreeMap::new(),
            pl,
            next: Cell::new(0),
            crews: 0,
            deck_crews: BTreeMap::new(),
            time: 0.0,
            ear,
            bake_rows,
            headless: true,
            log: WarLog::default(),
            frame: Frame::default(),
            gw_seen: 0,
            strike: None,
            fleet: None,
            jet_ids: JetIds::new(),
            recovered: BTreeSet::new(),
            tel: None,
            pl_deck: Default::default(),
            laps: None,
            pl_jets: Vec::new(),
            pl_entries: 0,
            pl_deck_news: Vec::new(),
            vis: Default::default(),
            pl_sea_knight: None,
        }
    }
    /// A deck entry's id for one of the player's jets (apart from the war's ids: `new_id` is not drawn, so a program's
    /// calls do not shift the war's).
    pub fn pl_entry_id(&mut self) -> u64 {
        self.pl_entries += 1;
        PL_ENTRY + self.pl_entries
    }
    /// The deck's `attach` for the player's jet: `A.attachCat(env)` (jetplay.js: false without a carrier afloat;
    /// else the jet is on the shuttle, `A.cat = { state: 'hold' }`); the program puts its airframe there on the news.
    pub fn pl_attach(&mut self, w: &War, e: &mut Entry) -> bool {
        if !w.carrier.and_then(|c| w.unit(c)).is_some_and(|c| c.sinking.is_none()) {
            return false;
        }
        e.a.cat = Some("hold".into());
        if let Some(&(jet, _)) = self.pl_jets.iter().find(|p| p.1 == e.id) {
            self.pl_deck_news.push(crate::deck::PlayerDeckNews::OnCat { jet });
        }
        true
    }
    /// The player's entry left the queue: off the bow (`why` None) or cancelled.
    pub fn pl_deck_gone(&mut self, entry: u64, why: Option<&str>) {
        let Some(i) = self.pl_jets.iter().position(|p| p.1 == entry) else { return };
        let (jet, _) = self.pl_jets.remove(i);
        self.pl_deck_news.push(match why {
            None => crate::deck::PlayerDeckNews::Airborne { jet },
            Some(w) => crate::deck::PlayerDeckNews::Cancelled { jet, why: w.into() },
        });
    }
    /// A call into the deck's queue between steps (main.js's `deckSpot`, `deckCancel`) with the deck's callbacks routed
    /// as in the step (the AI jets' to the air war, the player's to the program's news).
    pub fn with_deck<R>(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        f: impl FnOnce(&mut DeckOps, &mut dyn DeckHooks) -> R,
    ) -> R {
        let mut ops = self.deck.take().unwrap();
        let mut st = self.air.take().unwrap();
        for en in &mut ops.entries {
            if let Some(u) = air_of_entry(&mut st, en.id)
                && let Some(p) = u.ai.as_ref()
            {
                en.a.tow = tow_of_air(p.a.tow);
                en.a.cat = cat_of_air(&p.a);
            }
        }
        let now = w.time;
        let r = {
            let mut hk = DeckAir { st: &mut st, w, h: self, d, now };
            let r = f(&mut ops, &mut hk);
            for en in &ops.entries {
                hk.sync(en);
            }
            r
        };
        self.air = Some(st);
        self.deck = Some(ops);
        r
    }
    pub fn new_id(&self) -> u64 {
        self.next.set(self.next.get() + 1);
        self.next.get()
    }
    pub fn say(&mut self, text: &str, kind: &str) {
        self.log.feed.push((self.time, text.into(), kind.into()));
        self.frame.feed.push(FeedLine { t: self.time, text: text.into(), kind: kind.into() });
    }
    /// war.js `tickParts`' `avoid` for the player near ship `id` (`W._pl`): under a helicopter or a jet coming down
    /// (9 m), or on foot / in a vehicle on its deck (a body's width, `soft`).
    pub fn player_avoid(&self, w: &War, id: u64) -> Option<PlayerAvoid> {
        let pl = &self.pl;
        let u = w.unit(id)?;
        if !(pl.alive && (pl.pos.x - u.p.x).abs() < 90.0 && (pl.pos.z - u.p.z).abs() < 90.0) {
            return None;
        }
        // toLocal(u, x, z)
        let dx = pl.pos.x - u.p.x;
        let dz = pl.pos.z - u.p.z;
        let c = cos(u.yaw);
        let s = sin(u.yaw);
        let (hx, hz) = (dx * c - dz * s, dx * s + dz * c);
        let hy = pl.pos.y - u.p.y - u.dims_deck;
        if pl.kind == "foot" || pl.kind == "ground" {
            let r = if pl.kind == "foot" { 1.05 } else { 3.2 };
            (hy < 2.6 && hy > -0.6).then_some(PlayerAvoid { hx, hz, r, eps: 0.01, soft: Some(r) })
        } else {
            (hy < 14.0 && hy > -2.0).then_some(PlayerAvoid { hx, hz, r: 9.0, eps: 0.1, soft: None })
        }
    }
    /// The strike wing's jet of this id, if it is one.
    fn jet_name(&self, id: u64) -> Option<String> {
        self.jet_ids.iter().find(|(_, v)| **v == id).map(|(k, _)| k.clone())
    }
    /// The deck's `onAirborne` / `onCancel` of a strike jet (strike.js's `opts`), after the air war's own.
    pub fn strike_deck_news(&mut self, st: &mut AirState, w: &mut War, id: u64, cancel: bool) {
        let Some(name) = self.jet_name(id) else { return };
        let Some(mut wing) = self.strike.take() else { return };
        sync_in(&mut wing, &self.jet_ids, st, w);
        let mut f = FeedOnly(Vec::new());
        if cancel {
            wing.on_cancel(&name);
        } else {
            wing.on_airborne(&name, &mut f);
        }
        sync_out(&wing, &self.jet_ids, st, w);
        self.strike = Some(wing);
        for l in f.0 {
            self.say(&l, "info");
        }
    }
    /// `SW.update(dt)` (commanderai.js `C.update`, before the think).
    pub fn strike_update(&mut self, w: &mut War, dt: f64, d: &mut dyn Dice) {
        let Some(mut wing) = self.strike.take() else { return };
        let mut st = self.air.take().unwrap();
        sync_in(&mut wing, &self.jet_ids, &mut st, w);
        self.air = Some(st);
        let mut fleet = self.fleet.take();
        {
            let mut env = StrikeEnv { w: &mut *w, h: &mut *self, d, join: Vec::new() };
            wing.update(dt, &mut env, fleet.as_mut());
            env.join_spawned(&wing);
        }
        self.fleet = fleet;
        for j in &wing.jets {
            if j.recovered == Some(true)
                && let Some(&id) = self.jet_ids.get(&j.name)
            {
                self.recovered.insert(id);
            }
        }
        let mut st = self.air.take().unwrap();
        sync_out(&wing, &self.jet_ids, &mut st, w);
        self.air = Some(st);
        self.strike = Some(wing);
    }
    /// The ground war's events since the frame last looked (a step clears them first: then all of them).
    pub fn harvest_ground(&mut self) {
        let Some(gw) = self.gw.as_ref() else { return };
        let ev = &gw.sim.events;
        if ev.len() < self.gw_seen {
            self.gw_seen = 0;
        }
        self.frame.ground.extend(ev[self.gw_seen..].iter().cloned());
        self.gw_seen = ev.len();
    }
    /// casevac.js's feed lines (the ground war drains them itself at its step's end; a call outside the step leaves
    /// them for the host).
    fn drain_casevac(&mut self) {
        let lines: Vec<(String, &'static str)> =
            self.gw.as_mut().map_or(Vec::new(), |gw| std::mem::take(&mut gw.cv.feed));
        for (t, k) in lines {
            self.say(&t, k);
        }
    }
    /// `placeShip`: each ship's pose from the naval port, its guns' world places on it.
    fn pose_ships(&self, w: &mut War) {
        let navy = self.navy.as_ref().unwrap();
        for u in w.units.iter_mut().filter(|u| u.dims) {
            let Some(s) = navy.ship(u.id) else { continue };
            let (p, e) = s.pose(u);
            let q = Quaternion::from_euler(e);
            u.pose = Some((p, q));
            if let Some(lp) = self.gun_lp.get(&u.id) {
                for (g, l) in u.guns.iter_mut().zip(lp) {
                    g.pos = l.apply_quaternion(q).add(p);
                }
            }
        }
    }
    fn ground_war(&self, w: &War) -> GroundWar {
        let isles: Vec<GsIsland> = w
            .islands
            .iter()
            .enumerate()
            .map(|(k, i)| GsIsland { id: k as u64, x: i.x, z: i.z, r: i.r, pad: [i.pad.x, i.pad.z], cave: i.cave })
            .collect();
        let zone = self.zone.clone();
        let terrain: Rc<dyn Fn(f64, f64) -> f64> = Rc::new(move |x, z| zone.borrow_mut().terrain_h(x, z));
        let rich = Some(RichOpt { r: gw_t::RICH_R, max: Some(gw_t::RICH_MAX) });
        let sim = GroundSim::new(terrain, isles, 1980.0, Box::new(Marines::default()), rich, true, false);
        GroundWar::new(sim, self.ear)
    }
    fn hear_at(&self, x: f64, y: f64, z: f64, range: f64) -> f64 {
        max(0.0, 1.0 - hypot3(x - self.ear[0], y - self.ear[1], z - self.ear[2]) / range)
    }
}

/// The ships' host for the naval port: the zone's ground, the war's checkShip.
pub(crate) struct NavalHost<'a> {
    pub h: &'a mut Host,
}
impl NavyHost for NavalHost<'_> {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        self.h.zone.borrow_mut().terrain_h(x, z)
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.h.say(text, kind);
    }
    fn check_ship(&mut self, w: &mut War, id: u64, d: &mut dyn Dice) {
        w.check_ship(id, self.h, d);
    }
    /// SIM MODE (`ctx.headless`), or a program's war (the deck crew walk near the camera).
    fn headless(&self) -> bool {
        self.h.headless
    }
    /// `hypot3(u.p - ear)`
    fn parts_dist(&self, w: &War, id: u64) -> f64 {
        let u = w.unit(id).unwrap();
        let e = self.h.ear;
        hypot3(u.p.x - e[0], u.p.y - e[1], u.p.z - e[2])
    }
    fn crew_avoids(&self, w: &War, id: u64) -> bool {
        self.h.player_avoid(w, id).is_some() || (w.carrier == Some(id) && self.h.deck.is_some())
    }
    /// The player's `avoid` first, then (the ALBATROSS) `W.deck.crewAvoid`.
    fn crew_avoid(&self, w: &War, id: u64, lx: f64, lz: f64) -> Option<[f64; 2]> {
        if let Some(a) = self.h.player_avoid(w, id)
            && let Some(r) = a.at(lx, lz)
        {
            return Some(r);
        }
        if w.carrier == Some(id) {
            return self.h.deck.as_ref().and_then(|ops| ops.crew_avoid(lx, lz));
        }
        None
    }
    /// JS DEFECT carried: on the ALBATROSS the player's `avoid` is wrapped in a new function with the deck's, which
    /// has no `soft`: a Marine on foot there makes the crew scatter as from a helicopter (inside his 1.05 m).
    fn crew_avoid_soft(&self, w: &War, id: u64) -> Option<f64> {
        if w.carrier == Some(id) && self.h.deck.is_some() {
            return None;
        }
        self.h.player_avoid(w, id).and_then(|a| a.soft)
    }
}

impl IslandHooks for Host {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.zone.borrow_mut().terrain_h(x, z)
    }
    /// The world's models' sizes (`userData.r`, `.h`) and whether they show their own ruin: the same for every side,
    /// no dice (as islands.json records buildStructure).
    fn build_structure(&mut self, _: &War, _: &mut dyn Dice, kind: &str, _: u8) -> (f64, f64, bool) {
        match kind {
            "hq" => (9.0, 12.0, true),
            "shipyard" => (13.0, 14.0, false),
            "fuel" => (10.0, 8.0, true),
            "factory" => (10.0, 9.0, true),
            "radar" => (9.0, 9.0, true),
            k => panic!("a structure of kind {k}"),
        }
    }
    fn struct_angle(&self, isl: usize) -> f64 {
        ngc_world::net::struct_angle(&ngc_world::sites::ISLANDS[isl])
    }
    fn on_owner(&mut self, w: &War, isl: usize, was: u8) {
        self.log.owners.push((w.time, isl, w.islands[isl].owner));
        let i = &w.islands[isl];
        if let Some(t) = self.tel.as_mut() {
            t.on_owner(w.time, &i.name, &i.kind, was, i.owner);
        }
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.say(text, kind);
    }
    fn reset_domain(&mut self, w: &mut War, _: &mut dyn Dice, which: &str) {
        match which {
            "ROT.reset()" => {
                let mut r = Rotary::new();
                r.scale = w.tun.scale; // (scale1)
                self.rot = Some(r);
            }
            "GW.reset()" => {
                self.gw = Some(self.ground_war(w));
                self.gw_seen = 0;
            }
            "W.air.reset()" => {
                let mut aw = ngc_air::airwar::AirWar::new();
                aw.scale = w.tun.scale; // (scale1)
                self.air = Some(AirState { aw, ..Default::default() });
            }
            "W.deck.reset()" => self.deck = Some(DeckOps::new()),
            _ => {}
        }
    }
    fn make_ship(&mut self, w: &mut War, d: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64 {
        let id = self.new_id();
        // (the guns' mounts as makeShip's refit chooses them)
        let fit = refit_guns(&mut ShipParts::for_type(ty, side), ty, side);
        self.gun_lp.insert(id, fit.iter().map(|g| g.1).collect());
        *self.log.made.entry(format!("ship {ty} (side {side})")).or_default() += 1;
        let def0 = w.next_def;
        let id = self.navy.as_mut().unwrap().make_ship_in(w, d, id, ty, side, x, z, yaw);
        // (sim5, a parity fix) war.js keeps the mounts on the war's unit (`u.guns = m.guns.map(..)`, each with its
        // defence unit `g.def`): hitTest tests them first, damage flattens them (`GUN DESTROYED`, the rebuild), the
        // ships' phase runs each one's defence unit. The naval port kept them on its `NavalShip` only, so a ship of the
        // native war had no guns: her Phalanx and Sea Sparrow never fired and no round ever struck a mount. The
        // defence units are the ones `DefenceYard` attached, in the guns' order, ids from `W.next_def`.
        // (sim5, a parity fix: F5) and her dimensions (`u.dims = m.dims`): the hull's beam and deck height and a
        // carrier's island, which hitTest and blast measure her by; the naval port set only her length, so her hull was
        // a box of no width under the deck and the island was never struck
        let dims = self.navy.as_ref().unwrap().ship(id).map(|s| s.parts.dims);
        let guns: Vec<ngc_war::war::ShipGun> = self.navy.as_ref().unwrap().ship(id).map_or(Vec::new(), |s| {
            s.guns
                .iter()
                .enumerate()
                .map(|(i, g)| ngc_war::war::ShipGun {
                    pos: g.pos,
                    hp: g.hp,
                    max: g.max,
                    dead: false,
                    rebuild: 0.0,
                    def: Some(def0 + i as u64),
                    cd: g.cd,
                    range: g.range,
                    aim: None,
                })
                .collect()
        });
        debug_assert_eq!(w.next_def, def0 + guns.len() as u64, "the defence units of the guns, in order");
        if let Some(u) = w.units.iter_mut().find(|u| u.id == id) {
            u.guns = guns;
            if let Some(dm) = dims {
                u.dims_w = dm.W;
                u.dims_deck = dm.DECK;
                u.tower = dm.tower;
            }
        }
        self.pose_ships(w);
        id
    }
}

impl TickHooks for Host {
    fn seg_hit(&mut self, w: &mut War, i: usize, from: Vector3, d: &mut dyn Dice) -> bool {
        let mut gw = self.gw.take().unwrap();
        let b = w.proj[i].clone();
        let (mut heard, mut to) = (b.gw, [b.p.x, b.p.y, b.p.z]);
        let (hit, boom) = gw.seg_hit(b.side, &b.kind, b.life, &mut heard, [from.x, from.y, from.z], &mut to, d);
        self.gw = Some(gw);
        self.harvest_ground();
        let p = &mut w.proj[i];
        p.gw = heard;
        p.p = Vector3::new(to[0], to[1], to[2]);
        if boom {
            p.boom = true;
        } else if hit {
            p.gw_hit = true;
        }
        hit
    }
    fn gw_blast(&mut self, _: &War, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, d: &mut dyn Dice) {
        if let Some(gw) = self.gw.as_mut() {
            gw.blast(x, y, z, r, dmg, side, d);
        }
        self.harvest_ground();
    }
    fn deck_y(&mut self, w: &War, x: f64, z: f64, skip: u8) -> f64 {
        self.navy.as_ref().unwrap().deck_y(w, x, z, skip)
    }
    fn ship_at(&mut self, w: &War, x: f64, z: f64) -> Option<u64> {
        self.navy.as_ref().unwrap().ship_at(w, x, z)
    }
    fn ship_hit(&mut self, _: &War, id: u64, k: f64, d: &mut dyn Dice) {
        if let Some(s) = self.navy.as_mut().and_then(|n| n.ship_mut(id)) {
            s.ship_dmg().hit(k, None, d);
        }
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.zone.borrow_mut().is_water(x, z)
    }
    /// main.js `hurtPlayer(a, why, at, dir, kind)`: recorded for the program (its own health, its camera's kick).
    fn hurt_player(&mut self, a: f64, why: &str, at: Option<Vector3>, dir: Option<Vector3>, kind: Option<&str>) {
        self.frame.hurt.push(PlayerHurt {
            amount: a,
            why: why.into(),
            at: at.map(|v| [v.x, v.y, v.z]),
            dir: dir.map(|v| [v.x, v.y, v.z]),
            kind: kind.map(str::to_string),
        });
    }
}

impl UpdateHooks for Host {
    fn ships(&mut self, w: &mut War, dt: f64, d: &mut dyn Dice) {
        let _g = HookTimer::new("ships");
        let mut navy = self.navy.take().unwrap();
        navy.update_ships(w, dt, &mut NavalHost { h: self }, d);
        self.navy = Some(navy);
        self.pose_ships(w);
        w.place_ship_guns();
        w.sync_defence();
    }
    fn rot_update(&mut self, w: &mut War, id: u64, dt: f64, pl: &WarPlayer, peace: bool, d: &mut dyn Dice) {
        let _g = HookTimer::new("rot_update");
        let mut rot = self.rot.take().unwrap();
        rotwar::rot_update(&mut rot, w, self, id, dt, pl, peace, d);
        self.rot = Some(rot);
    }
    fn rot_tick(&mut self, w: &mut War, dt: f64, d: &mut dyn Dice) {
        let _g = HookTimer::new("rot_tick");
        let mut rot = self.rot.take().unwrap();
        let pl = self.pl.clone();
        rotwar::rot_tick(&mut rot, w, self, dt, &pl, d);
        self.rot = Some(rot);
    }
    fn air_update(&mut self, w: &mut War, id: u64, dt: f64, pl: &WarPlayer, d: &mut dyn Dice) {
        let _g = HookTimer::new("air_update");
        let mut st = self.air.take().unwrap();
        if st.units.iter().any(|u| u.id == id) {
            let news = awwar::air_update(&mut st, w, self, id, dt, pl, d);
            // (the deck dropped a jet: strike.js's opts.onCancel writes it off)
            if let Some(ngc_air::airwar::DeckNews::Cancelled(jid, _)) = news {
                self.strike_deck_news(&mut st, w, jid, true);
            }
        }
        self.air = Some(st);
    }
    fn air_frame(&mut self, w: &mut War, dt: f64, pl: &WarPlayer, d: &mut dyn Dice) {
        let _g = HookTimer::new("air_frame");
        let mut st = self.air.take().unwrap();
        awwar::air_frame(&mut st, w, self, dt, pl, d);
        self.air = Some(st);
    }
    fn air_think(&mut self, w: &mut War, pl: &WarPlayer, _mix: Option<f64>, d: &mut dyn Dice) {
        let _g = HookTimer::new("air_think");
        let mut st = self.air.take().unwrap();
        awwar::air_think(&mut st, w, self, pl, d);
        self.air = Some(st);
    }
    fn gw_update(&mut self, w: &mut War, dt: f64, _: &WarPlayer, peace: bool, d: &mut dyn Dice) {
        let _g = HookTimer::new("gw_update");
        let _p = ngc_war::prof::span("gw.other");
        self.harvest_ground();
        let mut gw = self.gw.take().unwrap();
        gw.ear = self.ear;
        let pl = self.pl.clone();
        let rows = self.bake_rows;
        gw_call(&mut gw, w, &pl, self, d, |gw, ow, dd| gw.update(ow, dt, peace, rows, dd));
        self.gw = Some(gw);
        // (the step cleared the events first: take them all)
        self.gw_seen = 0;
        self.harvest_ground();
        self.drain_casevac();
    }
    fn gw_think(&mut self, w: &mut War, _: &WarPlayer, _mix: Option<f64>, d: &mut dyn Dice) {
        let _g = HookTimer::new("gw_think");
        let mut gw = self.gw.take().unwrap();
        let pl = self.pl.clone();
        gw_call(&mut gw, w, &pl, self, d, |gw, ow, dd| gw.think(ow, dd));
        self.gw = Some(gw);
        self.harvest_ground();
        self.drain_casevac();
    }
    fn presence(&mut self, isl: usize, side: u8) -> f64 {
        self.gw.as_ref().unwrap().presence_id(isl as u64, side)
    }
    fn has_rotary(&self) -> bool {
        true
    }
    fn transports(&mut self, w: &War) -> Vec<GwTransport> {
        let _g = HookTimer::new("transports");
        let hot = &self.hot;
        rotwar::transports(self.rot.as_ref().unwrap(), w, &|id| hot.get(&id).copied())
    }
    fn set_hot_checked(&mut self, id: u64, n: usize) {
        self.hot.insert(id, n);
    }
    fn set_lz(&mut self, id: u64, lz: Lz) {
        rotwar::set_lz(self.rot.as_mut().unwrap(), id, &lz);
    }
    fn choose_lz(&mut self, w: &mut War, pad: [f64; 3], isle: usize, kind: &str, offs: &[f64]) -> Option<Lz> {
        let _g = HookTimer::new("choose_lz");
        rotwar::choose_lz(w, self, pad, isle, kind, offs)
    }
    fn proxy_id(&mut self, _: &War) -> u64 {
        self.new_id()
    }
    fn deck_want_t(&self) -> Option<f64> {
        self.want_t
    }
    /// A phase of the step is done: timed when a program profiles the war.
    fn mark(&mut self, _w: &War, name: &str) {
        if let Some(l) = self.laps.as_mut() {
            l.lap(lap_name(name));
        }
    }
    /// main.js `war.deckHooks.obstacles` and `.landing`: what of the player's fouls the deck, his jet on approach.
    fn deck_player(&mut self, w: &War) -> (Vec<DeckObstacle>, bool) {
        crate::player::deck_player(w, &self.pl_deck)
    }
    fn deck_update(&mut self, w: &mut War, dt: f64, ship: bool, obs: &[DeckObstacle], landing: bool, d: &mut dyn Dice) {
        let _g = HookTimer::new("deck_update");
        let mut ops = self.deck.take().unwrap();
        let mut st = self.air.take().unwrap();
        // (the deck's aircraft are the air war's units: their tow and catapult from the airframes)
        for en in &mut ops.entries {
            if let Some(u) = air_of_entry(&mut st, en.id)
                && let Some(p) = u.ai.as_ref()
            {
                en.a.tow = tow_of_air(p.a.tow);
                en.a.cat = cat_of_air(&p.a);
            }
        }
        let ob: Vec<Obstacle> =
            obs.iter().map(|b| Obstacle { lx: b.lx, lz: b.lz, r: b.r, why: Some(b.why.clone()) }).collect();
        let now = w.time;
        {
            let mut hk = DeckAir { st: &mut st, w, h: self, d, now };
            ops.update(dt, Some(ship), &ob, landing, &mut hk);
            for en in &ops.entries {
                hk.sync(en);
            }
        }
        // deckFrame: the JBD and the two directors follow the queue (`c.parts.setJBD(W.deck.jbd)`, the crew's
        // director members placed where the deck's directors are)
        if ship
            && let Some(alb) = w
                .carrier
                .and_then(|c| self.navy.as_mut().and_then(|n| n.ship_mut(c)))
                .and_then(|s| s.parts.albatross_mut())
        {
            alb.set_jbd(ops.jbd, None);
            if let Some(c) = alb.crew.as_mut() {
                for p in c.members.iter_mut() {
                    let Some(k) = p.director else { continue };
                    let d = &ops.directors[k as usize];
                    p.x = d.lx;
                    p.x0 = d.lx;
                    p.z = d.lz;
                    p.z0 = d.lz;
                    p.yaw = d.yaw;
                    p.mode = if d.walking == Some(true) {
                        NavalMode::March
                    } else if d.mode == "signal" {
                        NavalMode::Signal
                    } else {
                        NavalMode::Idle
                    };
                }
            }
        }
        self.air = Some(st);
        self.deck = Some(ops);
    }
    fn make_air(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        ty: &str,
        side: u8,
        p: [f64; 3],
        target: Target,
        reinforce: bool,
    ) -> u64 {
        let _g = HookTimer::new("make_air");
        let id = self.new_id();
        *self.log.made.entry(format!("air {ty} (side {side})")).or_default() += 1;
        let mut rot = self.rot.take().unwrap();
        rotwar::make_air(&mut rot, w, self, d, id, ty, side, p, target, reinforce);
        self.rot = Some(rot);
        id
    }
    fn wet(&mut self, x: f64, z: f64) -> bool {
        let _g = HookTimer::new("wet");
        self.zone.borrow_mut().nav_ready().wet(x, z)
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64) {
        let _g = HookTimer::new("nearest_water");
        self.zone.borrow_mut().nav_ready().nearest_water(x, z)
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        let _g = HookTimer::new("path");
        self.zone.borrow_mut().nav_ready().path(x0, z0, x1, z1)
    }
}

/// The people are the squad pool's (every call goes there through `squad_pool`).
impl Squads for Host {
    fn squad_new(&self, _: u8, _: f64, _: &str, _: &mut dyn Dice) -> SquadId {
        unreachable!("the squads are the pool's")
    }
    fn squad_len(&self, _: SquadId) -> f64 {
        unreachable!()
    }
    fn squad_stick(&self, _: SquadId, _: &[StickPt], _: &[StickPt], _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_embark(&self, _: SquadId, _: f64, _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_boarded(&self, _: SquadId) -> bool {
        unreachable!()
    }
    fn squad_board_now(&self, _: SquadId, _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_deploy(&self, _: SquadId, _: &[[f64; 3]], _: &[[f64; 3]], _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_clear(&self, _: SquadId, _: f64, _: f64, _: f64) -> bool {
        unreachable!()
    }
    fn squad_kill_all(&self, _: SquadId, _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_dispose(&self, _: SquadId, _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_update(&self, _: SquadId, _: f64, _: f64, _: Option<&Pose>, _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_state(&self, _: SquadId) -> String {
        unreachable!()
    }
    fn squad_set_state(&self, _: SquadId, _: &str, _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_alive(&self, _: SquadId) -> f64 {
        unreachable!()
    }
    fn squad_holding(&self, _: SquadId) -> f64 {
        unreachable!()
    }
    fn squad_center(&self, _: SquadId) -> (f64, Vector3) {
        unreachable!()
    }
    fn squad_hit(&self, _: SquadId, _: f64, _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_garrison(&self, _: SquadId, _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_shooter(&self, _: SquadId, _: &mut dyn Dice) -> [f64; 3] {
        unreachable!()
    }
    fn squad_count(&self, _: SquadId, _: &[&str]) -> f64 {
        unreachable!()
    }
    fn squad_seat(&self, _: SquadId, _: &Pose, _: &mut dyn Dice) {
        unreachable!()
    }
    fn squad_keep_aboard(&self, _: SquadId, _: f64) {
        unreachable!()
    }
}

impl RotHooks for Host {
    fn surf_vel(&mut self, w: &War, x: f64, z: f64) -> Option<ngc_air::SurfVel> {
        let s = self.navy.as_ref().unwrap().surf_vel(w, x, z)?;
        Some(ngc_air::SurfVel { vx: s.vx, vy: s.vy, vz: s.vz, w: s.w, cx: s.cx, cz: s.cz })
    }
    fn deck_at(&mut self, w: &War, side: u8, x: f64, z: f64) -> f64 {
        let id = if side == 1 { w.carrier } else { w.enemy_carrier };
        id.and_then(|id| self.navy.as_ref().unwrap().deck_at(w, id, x, z)).unwrap_or(f64::NAN)
    }
    fn ship_motion(&self, _: &War, id: u64) -> (f64, Option<ShipAtt>) {
        match self.navy.as_ref().unwrap().ship(id) {
            Some(s) => {
                let a = s.att;
                (
                    s.w,
                    Some(ShipAtt {
                        heave: a.heave,
                        pitch: a.pitch,
                        roll: a.roll,
                        v_heave: a.v_heave,
                        v_pitch: a.v_pitch,
                        v_roll: a.v_roll,
                    }),
                )
            }
            None => (f64::NAN, None),
        }
    }
    fn hear(&self, x: f64, y: f64, z: f64, range: f64) -> f64 {
        self.hear_at(x, y, z, range)
    }
    fn ground_war(&self) -> bool {
        true
    }
    fn blocked(&self, x: f64, z: f64) -> bool {
        // (ch46craft.js 92: `D.present() && Math.hypot(B.pos[0] - x, B.pos[2] - z) < 16`)
        self.pl_sea_knight.is_some_and(|p| ngc_core::jsmath::hypot2(p[0] - x, p[1] - z) < 16.0)
    }
    fn model(&mut self, kind: Kind, d: &mut dyn Dice) {
        self.models.build(kind, d);
    }
    /// naval/deckcrew.js `createCrew(members, { seed })` on ngc-naval's `DeckCrew` (its own generator: no war dice)
    fn crew_new(&mut self, members: &mut [CrewMember], seed: f64, _d: &mut dyn Dice) -> u64 {
        self.crews += 1;
        let specs: Vec<CrewSpec> = members
            .iter()
            .map(|m| CrewSpec {
                x: m.x,
                z: m.z,
                yaw: Some(m.yaw),
                jersey: m.jersey,
                mode: Some(m.mode),
                path: &[],
                speed: m.speed,
                hands: m.hands,
                director: None,
                y: m.y,
            })
            .collect();
        let c = DeckCrew::new(&specs, seed, 0.0, [0.0; 4]);
        crew_out(&c, members);
        self.deck_crews.insert(self.crews, c);
        self.crews
    }
    /// `crew.update(dt, t)`: what embark.js set on the members (a walk to a post, a signal) in, the walk out
    fn crew_update(&mut self, crew: u64, members: &mut [CrewMember], dt: f64, _: f64, _: &mut dyn Dice) {
        let Some(c) = self.deck_crews.get_mut(&crew) else { return };
        for (n, m) in c.members.iter_mut().zip(members.iter()) {
            n.x = m.x;
            n.z = m.z;
            n.yaw = m.yaw;
            n.mode = NavalMode::of(Some(m.mode));
            n.path = m.path.map_or(Vec::new(), |p| p.to_vec());
            n.seg = m.seg.map_or(0, |s| s as usize);
            n.s = m.s.unwrap_or(0.0);
            if let Some(v) = m.speed {
                n.speed = v;
            }
            n.x0 = m.x0.unwrap_or(n.x0);
            n.z0 = m.z0.unwrap_or(n.z0);
            n.yaw0 = m.yaw0.unwrap_or(n.yaw0);
        }
        c.update(dt, None, [0.0; 4]);
        crew_out(c, members);
    }
    fn crew_dispose(&mut self, crew: u64) {
        self.deck_crews.remove(&crew);
    }
    fn hot_lz(&mut self, w: &mut War, isl: usize, side: u8, kind: Kind, d: &mut dyn Dice) -> Option<LzTarget> {
        let mut gw = self.gw.take().unwrap();
        let pl = self.pl.clone();
        let r = gw_call(&mut gw, w, &pl, self, d, |gw, ow, _| gw.hot_lz(ow, isl, side, kind.as_str()));
        self.gw = Some(gw);
        self.harvest_ground();
        self.log.hot_lz += r.is_some() as usize;
        r.map(|l| LzTarget {
            x: l.x,
            y: l.y,
            z: l.z,
            hdg: Some(l.hdg),
            vx: Some(0.0),
            vz: Some(0.0),
            ..LzTarget::default()
        })
    }
    fn landing(
        &mut self,
        w: &mut War,
        unit: u64,
        squad: SquadId,
        side: u8,
        isl: Option<usize>,
        d: &mut dyn Dice,
    ) -> Landed {
        let isle = isl.expect("a landing on an island");
        let ch46 = w.unit(unit).and_then(|u| u.kind.as_deref()) == Some("ch46");
        let stick: Box<dyn Stick> = Box::new(PoolStick { pool: self.people.clone(), q: squad });
        let mut gw = self.gw.take().unwrap();
        let pl = self.pl.clone();
        let p = gw_call(&mut gw, w, &pl, self, d, |gw, ow, _| gw.landing(ow, unit, stick, side, isle, ch46));
        self.gw = Some(gw);
        self.harvest_ground();
        self.log.landings += 1;
        Landed { id: p, casevac: side == 1 && ch46 }
    }
    fn casevac_unload(
        &mut self,
        _: &mut War,
        unit: u64,
        x: f64,
        z: f64,
        done: bool,
        dt: f64,
        _: &mut dyn Dice,
    ) -> (bool, bool) {
        let gw = self.gw.as_mut().unwrap();
        let Some(fl) = gw.cv.flights.iter().rposition(|f| f.unit == unit) else { return (done, false) };
        let y = self.zone.borrow_mut().terrain_h(x, z);
        let r = gw.cv.unload(fl, done, dt, [x, y, z], &mut gw.sim);
        self.harvest_ground();
        self.drain_casevac();
        r
    }
    fn unit_id(&mut self, _: &War) -> u64 {
        self.new_id()
    }
    fn squad_pool(&self) -> Option<Rc<RefCell<SquadPool>>> {
        Some(self.people.clone())
    }
}

impl AwHooks for Host {
    fn aw_surf_vel(&mut self, w: &War, x: f64, z: f64) -> Option<ngc_air::SurfVel> {
        let _g = HookTimer::new("aw_surf_vel");
        RotHooks::surf_vel(self, w, x, z)
    }
    fn aw_ship(&self, _: &War, id: u64) -> (f64, f64, Option<(f64, f64)>) {
        self.navy
            .as_ref()
            .unwrap()
            .ship(id)
            .map_or((f64::NAN, f64::NAN, None), |s| (s.speed, s.w, Some((s.att.pitch, s.att.roll))))
    }
    fn aw_deck_at(&mut self, w: &War, id: u64, x: f64, z: f64) -> f64 {
        let _g = HookTimer::new("aw_deck_at");
        self.navy.as_ref().unwrap().deck_at(w, id, x, z).unwrap_or(f64::NAN)
    }
    fn aw_hear(&mut self, x: f64, y: f64, z: f64, r: f64) -> f64 {
        self.hear_at(x, y, z, r)
    }
    fn nav_line_clear(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> bool {
        let _g = HookTimer::new("nav_line_clear");
        self.zone.borrow_mut().nav_ready().line_clear(x0, z0, x1, z1)
    }
    fn deck_clear(&mut self) -> String {
        let _g = HookTimer::new("deck_clear");
        self.deck.as_ref().unwrap().deck_clear()
    }
    /// main.js `war.deckHooks.recovery`: the player's wingman needs the lane.
    fn deck_recovery(&mut self) -> bool {
        self.pl_deck.needs_lane
    }
    fn want_deck(&mut self, t: f64) {
        self.want_t = Some(t);
    }
    fn deck_request(
        &mut self,
        w: &War,
        name: &str,
        kind: &str,
        a: &mut ngc_air::airframe::Airframe,
    ) -> ngc_air::airwar::DeckReply {
        let _g = HookTimer::new("deck_request");
        let id = self.new_id();
        let r = Request {
            id,
            name: name.into(),
            player: false,
            kind: kind.into(),
            prio: None,
            a: DeckAircraft { tow: tow_of_air(a.tow), cat: cat_of_air(a), sweep_mode: None },
        };
        // (a spot taken at once is the reply's `spotted`: the air war's own handling; no callbacks run here)
        let e = self.deck.as_mut().unwrap().request(r, &mut Quiet { now: w.time });
        let en = self.deck.as_ref().unwrap().entry(e).cloned();
        let spotted = en.as_ref().is_some_and(|x| x.spot_i >= 0);
        // (the JS's entry holds the airframe itself: a spot taken at once put its tow on it)
        if let Some(x) = en {
            a.tow = tow_to_air(x.a.tow);
        }
        ngc_air::airwar::DeckReply { entry: e, spotted }
    }
    fn deck_state(&mut self, e: u64) -> String {
        self.deck.as_ref().unwrap().status(e)
    }
    fn deck_place(&mut self, e: Option<u64>) -> f64 {
        e.map_or(f64::NAN, |e| self.deck.as_ref().unwrap().place(e) as f64)
    }
    fn deck_cancel(&mut self, e: u64, why: &str, a: &mut ngc_air::airframe::Airframe) {
        let now = self.time;
        self.deck.as_mut().unwrap().cancel(e, why, &mut Quiet { now });
        a.tow = None;
    }
    fn air_unit_id(&mut self, _: &War) -> u64 {
        self.new_id()
    }
}

/// The deck's callbacks where the caller handles the outcome itself (a request, a cancel).
struct Quiet {
    now: f64,
}
impl DeckHooks for Quiet {
    fn attach(&mut self, _: &mut Entry) -> bool {
        false
    }
    fn on_airborne(&mut self, _: &Entry) {}
    fn on_cancel(&mut self, _: &Entry, _: &str) {}
    fn on_spot(&mut self, _: &Entry) {}
    fn on_unspot(&mut self, _: &Entry) {}
    fn feed(&mut self, _: &str) {}
    fn now(&self) -> f64 {
        self.now
    }
}

/// The deck's callbacks routed to the air war (ngc-war tests/update.rs `DeckAir`, without its log).
struct DeckAir<'a, 'c> {
    st: &'a mut AirState,
    w: &'a mut War,
    h: &'a mut Host,
    d: &'a mut (dyn Dice + 'c),
    now: f64,
}
fn air_of_entry(st: &mut AirState, e: u64) -> Option<&mut ngc_air::airwar::AirUnit> {
    st.units.iter_mut().chain(st.aw.pending.iter_mut()).find(|u| u.deck_e == Some(e))
}
fn tow_to_air(t: Option<Tow>) -> Option<ngc_air::airframe::Tow> {
    t.map(|t| ngc_air::airframe::Tow {
        lx: t.lx,
        lz: t.lz,
        hdg: (!t.hdg.is_nan()).then_some(t.hdg),
        v: (!t.v.is_nan()).then_some(t.v),
    })
}
fn tow_of_air(t: Option<ngc_air::airframe::Tow>) -> Option<Tow> {
    t.map(|t| Tow { lx: t.lx, lz: t.lz, hdg: t.hdg.unwrap_or(f64::NAN), v: t.v.unwrap_or(f64::NAN) })
}
fn cat_of_air(a: &ngc_air::airframe::Airframe) -> Option<String> {
    a.cat.as_ref().map(|c| (if c.stroke { "stroke" } else { "hold" }).to_string())
}
impl DeckAir<'_, '_> {
    fn sync(&mut self, e: &Entry) -> Option<u64> {
        let u = air_of_entry(self.st, e.id)?;
        if let Some(p) = u.ai.as_mut() {
            p.a.tow = tow_to_air(e.a.tow);
        }
        Some(u.id)
    }
}
impl DeckHooks for DeckAir<'_, '_> {
    fn attach(&mut self, e: &mut Entry) -> bool {
        if e.player {
            return self.h.pl_attach(self.w, e);
        }
        let ok = match self.sync(e) {
            Some(id) => awwar::deck_attach(self.st, self.w, self.h, id, self.d),
            None => false,
        };
        e.a.cat = air_of_entry(self.st, e.id).and_then(|u| u.ai.as_ref().and_then(|p| cat_of_air(&p.a)));
        ok
    }
    fn on_airborne(&mut self, e: &Entry) {
        if e.player {
            self.h.pl_deck_gone(e.id, None);
            return;
        }
        if let Some(id) = self.sync(e) {
            awwar::deck_on_airborne(self.st, self.w, self.h, id, self.d);
            self.h.strike_deck_news(self.st, self.w, id, false);
        }
    }
    fn on_cancel(&mut self, e: &Entry, why: &str) {
        if e.player {
            self.h.pl_deck_gone(e.id, Some(why));
            return;
        }
        if let Some(id) = self.sync(e) {
            awwar::deck_on_cancel(self.st, self.w, self.h, id, why, self.d);
            self.h.strike_deck_news(self.st, self.w, id, true);
        }
    }
    fn on_spot(&mut self, e: &Entry) {
        if let Some(id) = self.sync(e) {
            awwar::deck_on_spot(self.st, self.w, self.h, id, self.d);
        }
    }
    fn on_unspot(&mut self, e: &Entry) {
        if let Some(id) = self.sync(e) {
            awwar::deck_on_unspot(self.st, self.w, self.h, id, self.d);
        }
    }
    fn feed(&mut self, msg: &str) {
        let now = self.now;
        self.h.log.feed.push((now, msg.into(), "info".into()));
        self.h.frame.feed.push(FeedLine { t: now, text: msg.into(), kind: "info".into() });
    }
    fn now(&self) -> f64 {
        self.now
    }
    /// (sim5) The deck lent to the callbacks: the host's `deck` is out while the deck runs (`deck_update`,
    /// `with_deck`), and the air war's `onSpot` reads `W.deck.place(e)` (`AwHooks::deck_place`): a copy of the deck as
    /// it stands at the callback (the JS's live deck), put back by the real one when the call returns.
    fn seen(&mut self, deck: &ngc_naval::deckops::DeckOps) {
        self.h.deck = Some(deck.clone());
    }
}

// ------------------------------------------------------------------------------------------------ the TASK FORCE
/// The TASK FORCE commander's orders on the war (`sim/commanderai.js`'s `W.*` calls), its own dice the war's.
pub(crate) struct Orders<'a, 'b> {
    pub h: &'a mut Host,
    pub d: &'a mut (dyn Dice + 'b),
}
/// The builders the orders reach (war.js makeAir / buildAA / makeShip), on the host.
struct Build<'a, 'b> {
    h: &'a RefCell<&'b mut Host>,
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
        UpdateHooks::make_air(&mut **self.h.borrow_mut(), w, d, ty, side, [x, y, z], target, false)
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
        UpdateHooks::make_air(&mut **self.h.borrow_mut(), w, d, ty, side, p, target, reinforce)
    }
    fn build_aa(&mut self, w: &mut War, d: &mut dyn Dice, isl: usize, side: u8) -> Option<usize> {
        w.build_aa_on(isl, side, false, &mut **self.h.borrow_mut(), d)
    }
    fn make_ship(&mut self, w: &mut War, d: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64 {
        IslandHooks::make_ship(&mut **self.h.borrow_mut(), w, d, ty, side, x, z, yaw)
    }
    fn feed(&mut self, text: &str, kind: &str) {
        IslandHooks::feed(&mut **self.h.borrow_mut(), text, kind);
    }
}
/// casevac.js's pool of Marines back from the sickbay (`CV.poolCredit` / `poolUse`).
struct OrdersHooks<'a, 'b> {
    h: &'a RefCell<&'b mut Host>,
}
impl OrderHooks for OrdersHooks<'_, '_> {
    fn presence(&self, _: &War, isl: usize, side: u8) -> f64 {
        self.h.borrow().gw.as_ref().unwrap().presence_id(isl as u64, side)
    }
    fn pool_credit(&mut self, cost: f64) -> Option<f64> {
        Some(self.h.borrow_mut().gw.as_mut().unwrap().cv.pool_credit(cost))
    }
    fn pool_use(&mut self) -> Option<f64> {
        Some(self.h.borrow_mut().gw.as_mut().unwrap().cv.pool_use())
    }
}
impl TaskForceOrders for Orders<'_, '_> {
    fn presence(&self, _: &War, isl: usize, side: u8) -> Option<f64> {
        Some(self.h.gw.as_ref().unwrap().presence_id(isl as u64, side))
    }
    fn send_drone(&mut self, w: &mut War, isl: usize) -> String {
        let cell = RefCell::new(&mut *self.h);
        let r = w.send_drone(isl, self.d, &mut Build { h: &cell }, &mut OrdersHooks { h: &cell });
        self.h.log.orders.push((w.time, format!("sendDrone {isl}: {r}")));
        r
    }
    fn order_aa(&mut self, w: &mut War, isl: usize) -> String {
        let cell = RefCell::new(&mut *self.h);
        let r = w.order_aa(isl, self.d, &mut Build { h: &cell });
        self.h.log.orders.push((w.time, format!("orderAA {isl}: {r}")));
        r
    }
    fn send_escort(&mut self, w: &mut War, isl: Option<usize>) -> String {
        let cap = isl.map(|i| {
            let isle = &w.islands[i];
            let p = &isle.pad;
            ngc_air::airwar::CapIsland { name: isle.name.clone(), pad: ngc_air::airwar::Pad { x: p.x, h: p.h, z: p.z } }
        });
        let mut st = self.h.air.take().unwrap();
        let r = awwar::send_escort(&mut st, w, self.h, cap, self.d);
        self.h.air = Some(st);
        self.h.log.escorts += r.starts_with("TOMCAT") as usize;
        self.h.log.orders.push((w.time, format!("sendEscort {isl:?}: {r}")));
        r
    }
    fn upgrade_carrier(&mut self, w: &mut War) -> String {
        let r = w.upgrade_carrier(false, false);
        self.h.log.orders.push((w.time, format!("upgradeCarrier: {r}")));
        r
    }
    fn order_carrier(&mut self, w: &mut War, x: f64, z: f64) -> bool {
        let mut nav = NavFwd { h: self.h };
        w.order_carrier(x, z, &mut nav)
    }
    fn strike_out(&self) -> Option<f64> {
        self.h.strike.as_ref().map(|s| s.out() as f64)
    }
    fn strike_launch(&mut self, w: &mut War, t: Target, why: &str) -> String {
        let Some(mut wing) = self.h.strike.take() else { return "NO STRIKE WING".into() };
        let mut fleet = self.h.fleet.take();
        let r = {
            let mut env = StrikeEnv { w: &mut *w, h: &mut *self.h, d: &mut *self.d, join: Vec::new() };
            let r = wing.launch(t, why, &mut env, fleet.as_mut());
            env.join_spawned(&wing);
            r
        };
        self.h.fleet = fleet;
        self.h.strike = Some(wing);
        self.h.log.orders.push((w.time, format!("strike {t:?} {why}: {r}")));
        r
    }
    fn fleet_jets(&self) -> Option<f64> {
        self.h.fleet.as_ref().and_then(|f| f.n_of("jet"))
    }
}
struct NavFwd<'a> {
    h: &'a mut Host,
}
impl NavQueries for NavFwd<'_> {
    fn wet(&mut self, x: f64, z: f64) -> bool {
        let _g = HookTimer::new("wet");
        UpdateHooks::wet(self.h, x, z)
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64) {
        UpdateHooks::nearest_water(self.h, x, z)
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        UpdateHooks::path(self.h, x0, z0, x1, z1)
    }
}
/// The sea lanes for the commander (the zone's nav).
pub(crate) struct NavZone {
    pub zone: Rc<RefCell<SimZone>>,
}
impl NavQueries for NavZone {
    fn wet(&mut self, x: f64, z: f64) -> bool {
        let _g = HookTimer::new("wet");
        self.zone.borrow_mut().nav_ready().wet(x, z)
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64) {
        self.zone.borrow_mut().nav_ready().nearest_water(x, z)
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        self.zone.borrow_mut().nav_ready().path(x0, z0, x1, z1)
    }
}

/// The deck crew's members as embark.js reads them (place, heading, the walk's progress).
fn crew_out(c: &DeckCrew, members: &mut [CrewMember]) {
    for (n, m) in c.members.iter().zip(members.iter_mut()) {
        m.x = n.x;
        m.z = n.z;
        m.yaw = n.yaw;
        if m.path.is_some() {
            m.seg = Some(n.seg as f64);
            m.s = Some(n.s);
        }
        m.speed = Some(n.speed);
    }
}

/// The player's `avoid` round a ship's deck crew (war.js `tickParts`): `(x, z) => r < R ? [dx || eps, dz] : null`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlayerAvoid {
    hx: f64,
    hz: f64,
    r: f64,
    eps: f64,
    pub soft: Option<f64>,
}
impl PlayerAvoid {
    fn at(&self, x: f64, z: f64) -> Option<[f64; 2]> {
        let dx = x - self.hx;
        let dz = z - self.hz;
        let r = hypot2(dx, dz);
        (r < self.r).then_some([if dx == 0.0 || dx.is_nan() { self.eps } else { dx }, dz])
    }
}

/// The step's phases and how long each took (ms), in order.
#[derive(Clone, Debug)]
pub struct Laps {
    t: std::time::Instant,
    pub out: Vec<(&'static str, f64)>,
}
impl Laps {
    pub fn new() -> Laps {
        Laps { t: std::time::Instant::now(), out: Vec::new() }
    }
    pub fn start(&mut self) {
        self.out.clear();
        self.t = std::time::Instant::now();
    }
    pub fn lap(&mut self, name: &'static str) {
        let now = std::time::Instant::now();
        self.out.push((name, (now - self.t).as_secs_f64() * 1000.0));
        self.t = now;
    }
}
impl Default for Laps {
    fn default() -> Self {
        Laps::new()
    }
}
/// `W.update`'s mark names (`'tech'`, `'war.ships'`, ...) as static names.
fn lap_name(name: &str) -> &'static str {
    match name {
        "tech" => "tech",
        "war.ships" => "war.ships",
        "war.air" => "war.air",
        "proj" => "proj",
        "war.guns+aa" => "war.guns+aa",
        "war.ground" => "war.ground",
        "war.ai+deck" => "war.ai+deck",
        "war.structs" => "war.structs",
        _ => "war.other",
    }
}

thread_local! {
    /// The hooks' inclusive wall times this step (ms), when profiling ([`crate::Sim::profile`]).
    static HOOKS: std::cell::RefCell<Option<Vec<(&'static str, f64)>>> = const { std::cell::RefCell::new(None) };
}
/// Times one hook call into [`HOOKS`] (a drop guard: no borrow of the host).
pub(crate) struct HookTimer(Option<(&'static str, std::time::Instant)>);
impl HookTimer {
    pub fn new(name: &'static str) -> HookTimer {
        HookTimer(HOOKS.with(|h| h.borrow().is_some()).then(|| (name, std::time::Instant::now())))
    }
}
impl Drop for HookTimer {
    fn drop(&mut self) {
        if let Some((name, t0)) = self.0 {
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            HOOKS.with(|h| {
                if let Some(v) = h.borrow_mut().as_mut() {
                    match v.iter_mut().find(|e| e.0 == name) {
                        Some(e) => e.1 += ms,
                        None => v.push((name, ms)),
                    }
                }
            });
        }
    }
}
/// Profiling the hooks on or off; the step's start clears them.
pub(crate) fn hooks_profile(on: bool) {
    HOOKS.with(|h| *h.borrow_mut() = on.then(Vec::new));
}
pub(crate) fn hooks_clear() {
    HOOKS.with(|h| {
        if let Some(v) = h.borrow_mut().as_mut() {
            v.clear();
        }
    });
}
pub(crate) fn hooks_times() -> Vec<(&'static str, f64)> {
    HOOKS.with(|h| h.borrow().clone().unwrap_or_default())
}
