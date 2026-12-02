//! The whole war held together for a program.
//!
//! `ngc-war` is war.js: it asks its host for everything that is another domain's (the ships and the sea, the decks,
//! the helicopters, the air war, the ground war and its Marines, the people in the helicopters, the sea lanes). This
//! crate is that host, made only of ported crates (ngc-war, ngc-naval, ngc-air, ngc-infantry through the ground war,
//! ngc-world's sea lanes): [`Sim`] builds a war from a seed as tools/sim/headless.mjs and main.js build one, steps it
//! a frame at a time in the JS's order, and gives a program typed read-back to draw and play it.
//!
//! Brief: docs/ngc1980/native-briefs/sim.md. Findings: docs/ngc1980/findings/native-sim.md.
//!
//! # A program's loop
//!
//! ```no_run
//! use ngc_sim::{Player, Sim, SimOptions};
//! let mut sim = Sim::new(&SimOptions::default());
//! let player = Player::none(); // SIM MODE: no player in the war
//! for _ in 0..600 {
//!     sim.step(1.0 / 60.0, &player);
//!     for u in sim.units() { /* place a model at u.pos / u.att */ }
//!     for s in sim.ships() { /* the hull's pose, its guns */ }
//!     let ev = sim.events(); // the shots, impacts, blasts, losses, the feed's lines
//!     # let _ = ev;
//! }
//! ```
//!
//! # What a step does (the JS's order)
//!
//! 1. `W.tickSea(dt)`: the sea (ngc-naval `Navy::tick_sea`).
//! 2. `W.update(dt, PL, peace)`: the war's step; inside it the host answers in the war's order (the ships' phase, each
//!    rotary unit, each air war unit, `ROT.tick`, the rounds against the ground war and the decks, the ground war's
//!    step and think, the ALBATROSS's deck queue, the air war's frame and think, makeAir, the sea lanes).
//! 3. The TASK FORCE's CPU commander (`C.update(dt)`: sim/commanderai.js think every 2 s), when
//!    [`SimOptions::task_force_cpu`] is on (SIM MODE; main.js with the player commanding leaves it off).
//!
//! Every die of the war comes from one generator (`Sfc32` seeded with [`SimOptions::seed`]: SIM MODE's
//! `Math.random`), drawn in the JS order: the same seed and the same frames give the same war.
//!
//! # Reading it back
//!
//! [`Sim::units`] (every unit: kind, side, place, velocity, attitude, state), [`Sim::ships`] (their motion on the sea,
//! guns, turrets, the sky refit), [`Sim::rotary`] (helicopters and their rotors, ramps, nacelles), [`Sim::aircraft`]
//! (jets and drones: gear, surfaces, engines, the deck), [`Sim::islands`] (owner, capture, structures and their guns),
//! [`Sim::rounds`], [`Sim::sams`], [`Sim::ground_rounds`] (everything in flight), [`Sim::marines`] and
//! [`Sim::machines`] (the ground war), [`Sim::squads`] (the people in and round the helicopters),
//! [`Sim::deck_crews`], [`Sim::events`] (what the step did: the program's effects and sounds) and [`Sim::feed`].
//! The views are in [`view`]; the war's own records stay reachable ([`Sim::war`], [`Sim::navy`], ...) for what a view
//! does not carry.
//!
//! # The player
//!
//! Each frame the program fills a [`Player`] from the craft he is in (craft.js `PL`: kind, place, velocity, alive,
//! landed, sight, ...), what he fired ([`PlayerShot`]: applied before the war's update, as main.js's craft fires before
//! `W.update`), and his part in the ALBATROSS's deck ([`PlayerDeck`]: what of his fouls the deck, his jets on
//! approach, his wingman's need of the lane). What the war gives back: [`Events::hurt`] (main.js `hurtPlayer`: route
//! it to his craft), [`Sim::threats`] (missiles and SAMs at him, the sites tracking him, the units hunting him, the
//! radar warning picture). The ground under his craft counts the decks ([`Sim::deck_y`], [`Sim::ship_at`],
//! [`Sim::surf_vel`], [`Sim::deck_at`]); a vehicle's gunnery calls [`Sim::hit_test`], [`Sim::damage`], [`Sim::blast`]
//! between steps; as commander he gives [`Sim::order`]s. A program's war is built with `headless: false`,
//! `strike_wing: false` (he flies the Hornet) and `telemetry: false`; [`Sim::set_ear`] follows the camera.
//!
//! # On a thread of its own
//!
//! A program that draws at its own rate holds the war in a [`thread::WarThread`] instead: the war is built and stepped
//! at a fixed dt on its own thread, and each frame the program reads a [`thread::Frame`] (the last two
//! [`snap::Snapshot`]s: every view above, owned; the events since its last frame, once each) and sends the player,
//! the listener and its calls.
//!
//! What a program must not do: change the war's records between steps (the views are read-only on purpose), or step
//! with a `dt` the JS would not (main.js 3090 clamps a frame's dt to [1e-3, 0.1] s).

pub mod calls;
pub mod check;
pub mod deck;
mod host;
pub mod kills;
pub mod onfoot;
mod player;
pub mod snap;
mod tel;
pub mod thread;
pub mod troops;
pub mod view;
mod wing;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use ngc_core::dice::Counted;
use ngc_core::rng::Sfc32;
use ngc_core::three::Vector3;
use ngc_war::SimZone;
use ngc_war::commanderai::CommanderAI;
use ngc_war::defence::brain::{DefUnit, Mode};
use ngc_war::doctrine::{Doctrine, doctrine};
use ngc_war::fleet::{FLEET_TYPES, Fleet};
use ngc_war::groundwar::groundsim::{GsKind, GsSim};
use ngc_war::policy::install_research;
use ngc_war::strike::StrikeWing;
use ngc_war::techtree::{Start, Tech};
use ngc_war::telemetry::Telemetry;
use ngc_war::update::RedPlans;
use ngc_war::war::{Player as WarPlayer, Store, Target, VisionSource, War};
use ngc_world::net::Net;
pub use ngc_world::profile::TerrainProfile;

pub use calls::{External, Fog, Visibility};
pub use deck::{DeckJetView, PlayerDeckNews};
pub use host::{FAR_EAR, WarLog};
use host::{Host, NavZone, NavalHost, Orders};
pub use onfoot::Foot;
pub use player::{DeckPresence, PlayerDeck, PlayerJet, PlayerShot, Threats, Tracker};
pub use troops::{TroopCraft, TroopFig, TroopLanding, TroopsLanded};
pub use view::*;

/// Which research a side starts with (SIM MODE's `tech`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TechStart {
    /// `'all'`: every node done (SIM MODE's default: the war as the game plays it).
    #[default]
    All,
    /// `'default'`: the tree's default start (research runs during the war).
    Default,
}

/// How a war is built (headless.mjs's `cfg` and what main.js passes createWar).
#[derive(Clone, Debug)]
pub struct SimOptions {
    /// The seed of the war's one generator (`Math.random` in SIM MODE).
    pub seed: u32,
    pub tech: TechStart,
    /// The doctrines (sim/doctrines.js): the TASK FORCE's (its CPU commander's) and the RUNAWAY's.
    pub blue_doctrine: String,
    pub red_doctrine: String,
    /// The RUNAWAY on sim/redai.js's doctrine copy (`builtin` false) instead of war.js think().
    pub red_copy: bool,
    /// The TASK FORCE's CPU commander runs (SIM MODE). Off: the player commands (main.js) and nothing orders for side 1.
    pub task_force_cpu: bool,
    /// The sea state (createWar's `sea ?? 4`).
    pub sea_state: f64,
    /// The zone's baked ground (zone.js `useGrid`), shared between wars: [`bake_ground`] makes it; None bakes it here.
    pub grid: Option<Rc<Vec<f32>>>,
    /// The listener (`ctx.ear`: the camera). The ground war's sounds and its near effects draw dice by it, so it is
    /// part of the war's state: SIM MODE's is [`FAR_EAR`]; a program moves it with [`Sim::set_ear`].
    pub ear: [f64; 3],
    /// The battle maps' bake budget a step, in rows (SIM MODE's `bakeMs` 2 as rows: 3).
    pub bake_rows: usize,
    /// SIM MODE (`ctx.headless`: no renderer). Off, the war is a program's: the ALBATROSS's deck crew walk when the
    /// listener ([`SimOptions::ear`]) is within 450 m and keep out of the player's and the taxiing jets' way.
    pub headless: bool,
    /// SIM MODE's AI Hornet strike wing (sim/strike.js: a CPU pilot flies the player's F/A-18A off the ALBATROSS for
    /// the CPU commander). headless.mjs has it unless `pilot: 'none'` or the doctrine has no air mix; it needs
    /// [`SimOptions::task_force_cpu`]. A program with the player in the Hornet leaves it off.
    pub strike_wing: bool,
    /// SIM MODE's telemetry (sim/telemetry.js: samples every 5 s, the units built and lost, the commanders'
    /// decisions, the fun metrics): [`Sim::telemetry`]. main.js has none: a program leaves it off.
    pub telemetry: bool,
    /// The lived-in world outside the control zone generated at load, out to this many metres (Chebyshev) from the
    /// centre, in a fixed order, and none generated after ([`WORLD_AHEAD`] for a program: about 0.4 s at load).
    /// None (SIM MODE, the JS): world/net.js generates a 1,600 m cell the first time the war asks the ground there,
    /// 10 to 125 ms inside that step (the first, about six minutes in, is a strike Hornet's terrain look-ahead). On,
    /// the war is not SIM MODE's value for value: the cells are built in another order (the roads' beds differ by
    /// millimetres) and the ground beyond the radius is the bare ground less the beds of cells not built (see
    /// findings/native-sim.md, "No stall").
    pub world_ahead: Option<f64>,
    /// (scale1, a native option) The rounds' profile the war is built with: `Scale::Source` (the JS, the default:
    /// every digest) or `Scale::Real` (real muzzle velocities, drag, gravity and reach for the rounds of the
    /// aircraft and the war's guns; findings/native-scale.md). The player's craft must be built on the same scale
    /// (`HueyGame::scale`, `JetPlay::scale`, `TomcatPlay::scale`).
    pub scale: ngc_air::rounds::Scale,
    /// The natural ground the war stands on (not in the JS: a native departure). `Source` (the default: SIM MODE, the
    /// JS's ground) or `Native` (ngc-world's generator: the same islands, sites, roads and coasts, reshaped between them
    /// by erosion). A war on the native ground needs a table baked on it: [`bake_ground_for`] (a [`SimOptions::grid`]
    /// baked on the other profile would put the war on one ground and its lived-in world on another).
    pub terrain: TerrainProfile,
}

/// [`SimOptions::world_ahead`] for a program: 8 km, five cells out (the wars measured reach 4.8 km).
pub const WORLD_AHEAD: f64 = 8000.0;

impl Default for SimOptions {
    fn default() -> Self {
        SimOptions {
            seed: 4,
            tech: TechStart::All,
            blue_doctrine: "BALANCED".into(),
            red_doctrine: "DEFAULT".into(),
            red_copy: false,
            task_force_cpu: true,
            sea_state: 4.0,
            grid: None,
            ear: FAR_EAR,
            bake_rows: 3,
            headless: true,
            strike_wing: true,
            telemetry: true,
            world_ahead: None,
            scale: ngc_air::rounds::Scale::Source,
            terrain: TerrainProfile::Source,
        }
    }
}

/// The zone's ground baked once (sim/zone.js `bake`): hand it to every war through [`SimOptions::grid`].
pub fn bake_ground() -> Rc<Vec<f32>> {
    Rc::new(SimZone::new().bake())
}

/// [`bake_ground`] on the given natural ground ([`SimOptions::terrain`]).
pub fn bake_ground_for(terrain: TerrainProfile) -> Rc<Vec<f32>> {
    Rc::new(SimZone::with_net(Net::with_profile(terrain)).bake())
}

/// The player as the war reads him each frame (craft.js `PL`): the program fills it from the craft he is in.
///
/// `Option` fields mirror the JS's `undefined`: SIM MODE's player ([`Player::none`]) leaves them out; main.js's
/// craft host always gives them (`DEFAULT_PL`: [`Player::flying`] starts from it).
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    /// `PL.kind`: the active craft's kind ('air' a helicopter, 'jet', 'ground' on foot or in a vehicle, ...);
    /// 'none' in SIM MODE.
    pub kind: String,
    /// `PL.craft`: the active craft's id ('huey', 'tomcat', ...; '' none).
    pub craft: String,
    /// He can be targeted and hurt.
    pub alive: bool,
    /// On the ground (a pad's capture counts it).
    pub landed: bool,
    /// In a 2D cave: out of the war.
    pub in_cave: bool,
    /// The avatar's place and velocity (the controlled craft's centre).
    pub pos: V3,
    pub vel: V3,
    /// The radius (m) a round must pass within to hit him (`hitR`, 2.6 by default).
    pub hit_r: Option<f64>,
    /// Fog-of-war sight radius (0: the war's default for the helicopter).
    pub sight: Option<f64>,
    /// Extra sight patches `[x, z, r]` (the jet's radar).
    pub sources: Option<Vec<[f64; 3]>>,
    /// 0..1 how visible he is (scales the enemy's detection and engagement ranges; prone infantry ~0.25).
    pub detect: Option<f64>,
    /// Seconds to take a pad standing on it (0: the war's default).
    pub cap_time: Option<f64>,
    /// What he fired or dropped this frame (applied before the war's update, in this order).
    pub fired: Vec<PlayerShot>,
    /// What of his is on the ALBATROSS's deck, his jets on approach, his wingman's need of the lane.
    pub deck: PlayerDeck,
}
impl Player {
    /// SIM MODE's player: not in the war (dead, far below the sea, no craft).
    pub fn none() -> Player {
        Player {
            kind: "none".into(),
            craft: String::new(),
            alive: false,
            landed: false,
            in_cave: false,
            pos: [0.0, -1000.0, 0.0],
            vel: [0.0; 3],
            hit_r: Some(2.6),
            sight: None,
            sources: None,
            detect: Some(1.0),
            cap_time: None,
            fired: Vec::new(),
            deck: PlayerDeck::default(),
        }
    }
    /// A player in a craft, with craft.js's `DEFAULT_PL` for what the craft does not say.
    pub fn flying(kind: &str, craft: &str, pos: V3, vel: V3) -> Player {
        Player {
            kind: kind.into(),
            craft: craft.into(),
            alive: true,
            landed: false,
            in_cave: false,
            pos,
            vel,
            hit_r: Some(2.6),
            sight: Some(0.0),
            sources: None,
            detect: Some(1.0),
            cap_time: Some(0.0),
            fired: Vec::new(),
            deck: PlayerDeck::default(),
        }
    }
    fn war(&self) -> WarPlayer {
        WarPlayer {
            alive: self.alive,
            in_cave: self.in_cave,
            landed: self.landed,
            kind: self.kind.clone(),
            cap_time: self.cap_time,
            pos: Vector3::new(self.pos[0], self.pos[1], self.pos[2]),
            sight: self.sight,
            sources: self
                .sources
                .as_ref()
                .map(|s| s.iter().map(|v| VisionSource { x: v[0], z: v[1], r: v[2] }).collect()),
            detect: self.detect,
            vel: Vector3::new(self.vel[0], self.vel[1], self.vel[2]),
            hit_r: self.hit_r,
        }
    }
}
impl Default for Player {
    fn default() -> Self {
        Player::none()
    }
}

/// A war: built from a seed, stepped a frame at a time, read back to draw.
pub struct Sim {
    war: War,
    host: Host,
    zone: Rc<RefCell<SimZone>>,
    dice: Counted<Sfc32>,
    red: Doctrine,
    red_copy: Option<Doctrine>,
    commander: Option<CommanderAI>,
    /// (`u._simLost`: the Sea Knights already reported down to the commander)
    sim_lost: BTreeSet<u64>,
    /// the units standing after the last step (a loss is one that stood)
    standing: BTreeSet<u64>,
    lost: Vec<UnitLost>,
    /// (sim5) the kill table and the hits it is kept from
    kills: kills::Tally,
    steps: u64,
    /// The ALBATROSS's turn rate and speed before the last step (id, time, w, speed): her helm's rates for
    /// [`snap::DeckMotion`].
    deck_before: Option<(u64, f64, f64, f64)>,
    /// The squads the player's craft put down ([`Sim::land_troops`]).
    player_squads: Vec<u64>,
    /// `W.peace` (main.js's truce: the ground war holds fire).
    pub peace: bool,
}

impl Sim {
    /// Builds a war as tools/sim/headless.mjs does: the zone's ground (its baked table and the sea lanes), the fleets'
    /// starting spots, both tech trees, main.js's opening store (90 materiel, 250 fuel, a 600 l tank), `W.reset` (the
    /// islands' structures and guns, the carriers), the research policies of both doctrines, the TASK FORCE's CPU
    /// commander. Panics on an unknown doctrine name.
    pub fn new(o: &SimOptions) -> Sim {
        let zone = Rc::new(RefCell::new(SimZone::with_net(Net::with_profile(o.terrain))));
        {
            let mut z = zone.borrow_mut();
            if let Some(r) = o.world_ahead {
                z.net.build_ahead(r);
                z.net.freeze(true);
            }
            let grid = o.grid.clone().unwrap_or_else(|| bake_ground_for(o.terrain));
            z.use_grid(grid.to_vec());
            z.nav_ready();
        }
        let pads = zone.borrow().pads.clone();
        let mut dice = Counted::new(Sfc32::new(o.seed));
        let blue = doctrine(1, Some(&o.blue_doctrine)).expect("the TASK FORCE's doctrine");
        let red = doctrine(2, Some(&o.red_doctrine)).expect("the RUNAWAY's doctrine");
        let red_copy = o.red_copy.then(|| {
            let mut c = red.clone();
            c.builtin = false;
            c
        });
        let start = || if o.tech == TechStart::Default { Start::Default } else { Start::All };
        let mut w = War::on_islands(&pads, [None, Some(Tech::new(1, start())), Some(Tech::new(2, start()))]);
        w.carrier_start = zone.borrow().carrier_start.unwrap();
        w.enemy_start = zone.borrow().enemy_start.unwrap();
        // (W.P is main.js's G: the opening store, fuel 250, materiel 90, a 600 l tank)
        w.p = Store { mat: 90.0, fuel: 250.0, fuel_max: Some(600.0), bship: 0.0 };
        let mut host = Host::new(zone.clone(), o.sea_state, Player::none().war(), o.ear, o.bake_rows);
        host.headless = o.headless;
        // (scale1) the rounds' profile, before the reset builds the guns and the domains
        w.tun.scale = o.scale;
        w.defence.scale = o.scale;
        w.reset(&mut host, &mut dice);
        // (headless.mjs: the telemetry after W.reset: the reset's own owner calls are not its)
        host.tel = o.telemetry.then(|| Telemetry::new(Some(5.0)));
        for (side, doc) in [(1usize, &blue), (2, &red)] {
            if let Some((_, p)) = install_research(w.tech[side].as_ref(), doc) {
                w.research_policy[side] = p;
            }
        }
        // (headless.mjs: the fleet's ledger; the strike wing unless `pilot: 'none'` or no air in the doctrine)
        let strike = o.task_force_cpu && o.strike_wing && blue.mix.air > 0.0;
        if strike {
            host.strike = Some(StrikeWing::new());
        }
        host.fleet = Some(Fleet::new(FLEET_TYPES));
        let commander = o.task_force_cpu.then(|| CommanderAI::new(blue.clone(), strike));
        let standing = w.units.iter().filter(|u| !u.dying && !u.dead).map(|u| u.id).collect();
        host.frame = Default::default();
        Sim {
            war: w,
            host,
            zone,
            dice,
            red,
            red_copy,
            commander,
            sim_lost: BTreeSet::new(),
            standing,
            lost: Vec::new(),
            kills: kills::Tally::default(),
            steps: 0,
            deck_before: None,
            player_squads: Vec::new(),
            peace: false,
        }
    }

    /// One frame of the war (`W.tickSea(dt)`, `W.update(dt, PL, peace)`, the TASK FORCE commander's `C.update(dt)`).
    /// Does nothing once the war is over ([`Sim::over`]): SIM MODE's runner stops there, main.js shows the end; such a
    /// step only empties the step's records ([`Sim::events`] is then empty).
    pub fn step(&mut self, dt: f64, player: &Player) {
        if self.war.over.is_some() {
            self.host.frame.feed.clear();
            self.host.frame.hurt.clear();
            self.host.frame.ground.clear();
            self.lost.clear();
            self.war.fx.clear();
            return;
        }
        self.deck_before = self.war.carrier.and_then(|c| {
            let s = self.host.navy.as_ref()?.ship(c)?;
            Some((c, self.war.time, s.w, s.speed))
        });
        let h = &mut self.host;
        if let Some(l) = h.laps.as_mut() {
            l.start();
            host::hooks_clear();
        }
        h.frame.feed.clear();
        h.frame.hurt.clear();
        h.pl_deck_news.clear();
        h.frame.ground.clear();
        self.lost.clear();
        let pl = player.war();
        h.pl = pl.clone();
        h.time = self.war.time;
        {
            let mut navy = h.navy.take().unwrap();
            navy.tick_sea(dt, &mut NavalHost { h });
            h.navy = Some(navy);
        }
        if let Some(l) = h.laps.as_mut() {
            l.lap("sea");
        }
        // main.js: the player's craft fires before the war's update (its rounds are in W.proj for it); the record of
        // the step's effects starts with them (W.update clears it first: they are put back in front)
        self.war.fx.clear();
        let n0 = self.war.proj.len();
        for s in &player.fired {
            player::fire(&mut self.war, s);
        }
        // (sim5, R4) the player's rounds, named in the kill table as his
        for k in n0..self.war.proj.len() {
            let id = self.war.proj[k].id;
            self.war.player_proj.insert(id);
        }
        let pre = std::mem::take(&mut self.war.fx);
        h.pl_deck = player.deck.clone();
        let plans = RedPlans::Doctrine(self.red_copy.as_ref().unwrap_or(&self.red));
        self.war.update(dt, &pl, self.peace, plans, h, &mut self.dice);
        self.war.fx.splice(0..0, pre);
        if let Some(cmd) = self.commander.as_mut() {
            let w = &mut self.war;
            cmd.t += dt;
            cmd.think_t -= dt;
            self.host.strike_update(w, dt, &mut self.dice);
            if let Some(l) = self.host.laps.as_mut() {
                l.lap("strike");
            }
            if cmd.think_t <= 0.0 && w.over.is_none() {
                cmd.think_t = 2.0;
                // (a Sea Knight shot down: that island waits)
                let downs: Vec<(u64, Target)> = w
                    .units
                    .iter()
                    .filter(|u| u.side == 1 && u.ty == "drone" && u.dying && !self.sim_lost.contains(&u.id))
                    .map(|u| (u.id, u.target))
                    .collect();
                for (id, t) in downs {
                    self.sim_lost.insert(id);
                    if let Target::Island(isl) = t {
                        w.islands[isl].lost_sk = Some(w.time);
                    }
                }
                let mut o = Orders { h: &mut self.host, d: &mut self.dice };
                let n0 = cmd.notes.len();
                let mut navq = NavZone { zone: self.zone.clone() };
                cmd.think(w, &mut o, &mut navq);
                if let Some(t) = self.host.tel.as_mut() {
                    for x in &cmd.notes[n0..] {
                        t.decision(w.time, 1, x, Vec::new());
                    }
                }
                if let Some(l) = self.host.laps.as_mut() {
                    l.lap("commander");
                }
            }
        }
        tel::sample(&self.war, &mut self.host);
        if let Some(l) = self.host.laps.as_mut() {
            l.lap("telemetry");
        }
        self.steps += 1;
        // (sim5) the kill table: the step's hits and destructions, the ground war's
        self.kills.note_fx(&self.war, &self.war.fx);
        if let Some(gw) = self.host.gw.as_ref() {
            let gs = &gw.sim;
            let side_kind = |id: u64| gs.units.iter().find(|u| u.id == id).map(|u| (u.side, u.kind.name().to_string()));
            self.kills.note_ground(&self.host.frame.ground, self.war.time, side_kind);
        }
        // the losses: what stood and now falls, sinks or is gone dead
        for u in self.war.units.iter().chain(self.war.gone.iter()) {
            let down = u.dying || u.dead || u.sinking.is_some();
            if down && self.standing.contains(&u.id) {
                let (cause, by) = self.kills.unit_lost(u, self.war.time);
                self.lost.push(UnitLost {
                    id: u.id,
                    ty: u.ty.clone(),
                    kind: u.kind.clone(),
                    side: u.side,
                    pos: v3(u.p),
                    cause,
                    by,
                });
            }
        }
        self.standing.clear();
        for u in &self.war.units {
            if !(u.dying || u.dead || u.sinking.is_some()) {
                self.standing.insert(u.id);
            }
        }
        if let Some(l) = self.host.laps.as_mut() {
            l.lap("losses");
        }
    }

    // ------------------------------------------------------------------------------------------ the war at large
    /// Game time (s).
    pub fn time(&self) -> f64 {
        self.war.time
    }
    /// Steps taken.
    pub fn steps(&self) -> u64 {
        self.steps
    }
    /// The war's end: (result 'win' / 'lose', why).
    pub fn over(&self) -> Option<(&str, &str)> {
        self.war.over.as_ref().map(|(a, b)| (a.as_str(), b.as_str()))
    }
    /// The war's dice drawn so far.
    pub fn dice_drawn(&self) -> u64 {
        self.dice.calls
    }
    /// The stores: side 1 (the TASK FORCE's: materiel, fuel, the tank) and side 2.
    pub fn store(&self, side: u8) -> &Store {
        if side == 1 { &self.war.p } else { &self.war.e }
    }
    /// Time each step's phases (main.js's perf HUD laps): [`Sim::laps`]. Costs two clock reads a phase.
    pub fn profile(&mut self, on: bool) {
        self.host.laps = on.then(host::Laps::new);
        host::hooks_profile(on);
    }
    /// The last step's phases and their wall time (ms), in order: 'sea', `W.update`'s ('tech', 'war.ships',
    /// 'war.air', 'proj', 'war.guns+aa', 'war.ground', 'war.ai+deck', 'war.structs'), 'strike', 'commander' (a think
    /// step only), 'telemetry', 'losses'. Empty unless [`Sim::profile`] is on.
    pub fn laps(&self) -> &[(&'static str, f64)] {
        self.host.laps.as_ref().map_or(&[], |l| &l.out)
    }
    /// The last step's time inside the host's hooks (ms, inclusive: a sea-lane path inside a unit's update counts in
    /// both): 'ships', 'rot_update', 'air_update', 'air_frame', 'air_think', 'gw_update', 'gw_think', 'deck_update',
    /// 'make_air', 'path', ... Empty unless [`Sim::profile`] is on.
    pub fn hook_laps(&self) -> Vec<(&'static str, f64)> {
        host::hooks_times()
    }
    /// Moves the listener (the camera): the ground war's near effects and sounds go by it.
    pub fn set_ear(&mut self, ear: V3) {
        self.host.ear = ear;
    }
    /// The sea's surface height at a place (ngc-naval's sea: what the program's ocean draws).
    pub fn sea_y(&self, x: f64, z: f64) -> f64 {
        self.host.navy.as_ref().unwrap().sea_y(x, z)
    }
    /// The war's ground (zone.js's zone: the bases, pads, hards, the lived-in world, the baked table, the sea lanes),
    /// read-only. Do not hold the borrow across [`Sim::step`].
    pub fn zone(&self) -> std::cell::Ref<'_, SimZone> {
        self.zone.borrow()
    }
    /// The zone's ground height (raw: under 0 is sea).
    pub fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.zone.borrow_mut().terrain_h(x, z)
    }
    /// What happened over the whole war (the feed, the islands changing hands, what was built, the orders).
    pub fn log(&self) -> &WarLog {
        &self.host.log
    }
    /// The TASK FORCE's CPU commander (its notes and spending), when it runs.
    pub fn commander(&self) -> Option<&CommanderAI> {
        self.commander.as_ref()
    }
    /// SIM MODE's AI Hornet strike wing (its jets' phases, targets and bombs; `stats`), when it flies. Its jets are
    /// also air war units ([`Sim::aircraft`], kind `strike`).
    pub fn strike_wing(&self) -> Option<&ngc_war::strike::StrikeWing> {
        self.host.strike.as_ref()
    }
    /// The fleet's ledger (units in reserve, written off, bought: fleet.js).
    pub fn fleet(&self) -> Option<&ngc_war::fleet::Fleet> {
        self.host.fleet.as_ref()
    }
    /// SIM MODE's telemetry (samples, events, decisions, first shot / loss / capture), when it runs.
    pub fn telemetry(&self) -> Option<&Telemetry> {
        self.host.tel.as_ref()
    }
    /// `T.finish(reason)`: the run's record (the fun metrics), when the telemetry runs.
    pub fn telemetry_record(&self, reason: &str) -> Option<ngc_war::telemetry::Record> {
        let t = self.host.tel.as_ref()?;
        Some(t.finish(&tel::war_view(&self.war, &self.host), reason))
    }

    // ------------------------------------------------------------------------------------------ the records
    /// war.js's state (`W`): units, islands, rounds, the air defence, the trees, the stores.
    pub fn war(&self) -> &War {
        &self.war
    }
    /// The ships and the sea (ngc-naval).
    pub fn navy(&self) -> &ngc_naval::navy::Navy {
        self.host.navy.as_ref().unwrap()
    }
    /// The rotary module's units (ngc-air).
    pub fn rotary_module(&self) -> &ngc_air::rotary::host::Rotary {
        self.host.rot.as_ref().unwrap()
    }
    /// The air war (ngc-air through ngc-war's awwar).
    pub fn air_war(&self) -> &ngc_war::awwar::AirState {
        self.host.air.as_ref().unwrap()
    }
    /// The ground war (its battles, maps, units, casevac).
    pub fn ground_war(&self) -> &ngc_war::groundwar::groundwar::GroundWar {
        self.host.gw.as_ref().unwrap()
    }
    /// The ALBATROSS's deck queue (ngc-naval `DeckOps`: entries, spots, the directors).
    pub fn deck_ops(&self) -> &ngc_naval::deckops::DeckOps {
        self.host.deck.as_ref().unwrap()
    }
    /// The people's pool (squad.js).
    pub fn squad_pool(&self) -> std::cell::Ref<'_, ngc_war::squad::SquadPool> {
        self.host.people.borrow()
    }

    // ------------------------------------------------------------------------------------------ the views
    fn unit_view<'a>(&'a self, u: &'a ngc_war::war::Unit) -> UnitView<'a> {
        let rot = self.host.rot.as_ref().and_then(|r| r.units.iter().find(|r| r.id == u.id));
        let air = self.host.air.as_ref().and_then(|a| a.units.iter().find(|a| a.id == u.id));
        let class = if u.dims {
            UnitClass::Ship
        } else if let Some(r) = rot {
            if matches!(r.craft, ngc_air::rotary::host::Craft::Squad(_)) {
                UnitClass::RotarySquad
            } else {
                UnitClass::Rotary
            }
        } else if air.is_some() {
            UnitClass::Air
        } else if u.ground {
            UnitClass::GroundProxy
        } else {
            UnitClass::War
        };
        let mut att = None;
        let mut landed = u.landed;
        let mut on_deck = false;
        if let Some((_, q)) = u.pose {
            att = Some(quat(q));
        }
        if let Some(r) = rot {
            use ngc_air::rotary::host::Craft;
            match &r.craft {
                Craft::Transport(t) => {
                    att = Some(quat(t.pose.q));
                    let sv = t.craft.sim_view();
                    landed |= sv.landed;
                    on_deck = sv.landed && t.spot.is_some();
                }
                Craft::Wasp(wu) => {
                    att = Some(quat(wu.pose.q));
                    landed |= wu.s.landed;
                }
                Craft::Squad(_) => {}
            }
        }
        if let Some(a) = air {
            if let Some(p) = a.ai.as_ref() {
                att = Some(quat(p.a.q));
                landed |= p.a.on_ground;
                on_deck = p.a.on_ground && (a.deck_e.is_some() || p.a.cat.is_some() || p.a.wire.is_some());
            } else if let Some(d) = a.drone.as_ref() {
                att = Some(yxz_quat(d.gam, -d.hdg, -d.bank));
            }
        }
        let state = if u.dead {
            UnitState::Dead
        } else if u.dying || u.sinking.is_some() {
            UnitState::Dying
        } else if u.stowed {
            UnitState::Stowed
        } else if on_deck {
            UnitState::OnDeck
        } else if landed {
            UnitState::Landed
        } else {
            UnitState::Alive
        };
        UnitView {
            id: u.id,
            ty: &u.ty,
            kind: u.kind.as_deref(),
            side: u.side,
            class,
            state,
            pos: v3(u.p),
            vel: v3(u.v),
            att: att.unwrap_or_else(|| yaw_quat(u.yaw)),
            yaw: u.yaw,
            hp: u.hp,
            hp_max: u.hp_max,
            target: u.target,
            r: u.r,
        }
    }
    /// Every unit of the war (`W.units`), in the war's order.
    pub fn units(&self) -> impl Iterator<Item = UnitView<'_>> {
        self.war.units.iter().map(|u| self.unit_view(u))
    }
    /// One unit by id.
    pub fn unit(&self, id: u64) -> Option<UnitView<'_>> {
        self.war.unit(id).map(|u| self.unit_view(u))
    }
    fn gun_aim(&self, def: Option<u64>) -> Option<GunAim> {
        let d: &DefUnit = self.war.defence.units.iter().find(|d| Some(d.id) == def)?;
        Some(GunAim {
            id: d.id,
            ty: d.ty,
            yaw: d.yaw,
            pitch: d.pitch,
            spin: d.spin,
            radar: d.radar_a,
            dead: d.dead,
            engaged: d.mode == Mode::Track,
        })
    }
    /// The ships with their motion on the sea, guns, turrets and the sky refit.
    pub fn ships(&self) -> impl Iterator<Item = ShipView<'_>> {
        let navy = self.host.navy.as_ref().unwrap();
        self.war.units.iter().filter(|u| u.dims).map(move |u| {
            let s = navy.ship(u.id);
            let (pose_pos, _) = u.pose.unwrap_or((u.p, Default::default()));
            ShipView {
                unit: self.unit_view(u),
                pose_pos: v3(pose_pos),
                heave: s.map_or(0.0, |s| s.att.heave),
                pitch: s.map_or(0.0, |s| s.att.pitch),
                roll: s.map_or(0.0, |s| s.att.roll),
                speed: s.map_or(0.0, |s| s.speed),
                yaw_rate: s.map_or(0.0, |s| s.w),
                sinking: u.sinking,
                length: u.dims_l,
                beam: u.dims_w,
                deck: u.dims_deck,
                tower: if u.ty == "carrier" { u.tower } else { None },
                guns: u
                    .guns
                    .iter()
                    .map(|g| ShipGunView {
                        pos: v3(g.pos),
                        hp: g.hp,
                        max: g.max,
                        dead: g.dead,
                        aim: self.gun_aim(g.def),
                    })
                    .collect(),
                turrets: &u.turrets,
                sky: u.sky.as_ref(),
                albatross: s.and_then(|s| match &s.parts.hull {
                    ngc_naval::ships::Hull::Albatross(a) => Some(&**a),
                    _ => None,
                }),
            }
        })
    }
    /// The helicopters and tilt-rotors (the rotary module's aircraft; its squads on the ground are [`Sim::squads`]).
    pub fn rotary(&self) -> impl Iterator<Item = RotaryView<'_>> {
        use ngc_air::rotary::host::Craft;
        use ngc_air::rotary::transportai::Phase;
        use ngc_air::rotary::unit::Airframe;
        let rot = self.host.rot.as_ref().unwrap();
        rot.units.iter().filter_map(move |r| {
            let u = self.war.unit(r.id)?;
            let unit = self.unit_view(u);
            let base =
                RotaryView { crashing: r.crashing, crashed: r.crashed, ..RotaryView::defaults(unit, r.kind.as_str()) };
            match &r.craft {
                Craft::Transport(t) => {
                    let v = match &t.craft {
                        // ch46unit.js `U.sync` (animS): nr `S.rpm`, F / A `S.rf` / `S.ra` tx, ty, coll `S.c.coll`, n1
                        // `S.eng[0].n1`, light (AI.phase descending or the transit's last 200 m), cone ~ CT / sigma
                        Airframe::Ch46 { s, gun_aim, gun_firing, .. } => {
                            use ngc_core::jsmath::{max, min};
                            let ph = t.ai.phase;
                            RotaryView {
                                rotor: s.omega,
                                gun_aim: gun_aim.map(v3),
                                gun_firing: *gun_firing,
                                tpp: [(s.rf.tx, s.rf.ty), (s.ra.tx, s.ra.ty)],
                                coll: s.c.coll,
                                cone: min(0.12, 0.75 * max(0.0, (s.rf.ct + s.ra.ct) / 2.0) / 0.058),
                                n1: s.eng[0].n1,
                                landing_light: matches!(ph, Phase::Descend | Phase::Descend2)
                                    || (ph == Phase::Transit && t.ai.cmd.dist.is_some_and(|d| d < 200.0)),
                                ..base
                            }
                        }
                        // mv22unit.js `U.sync`: nac, coll `S.c.tcl`, tR / tL `S.rR` / `S.rL`, gear, flap, el `-S.c.lon`,
                        // rud `S.c.ped`, ail `S.c.lat`, th75
                        Airframe::Mv22 { s, .. } => RotaryView {
                            rotor: s.omega,
                            nacelle: Some(s.nac),
                            tpp: [(s.r_r.tx, s.r_r.ty), (s.r_l.tx, s.r_l.ty)],
                            coll: s.c.tcl,
                            th75: s.th75,
                            gear: s.gear,
                            flap: s.flap,
                            controls: [-s.c.lon, s.c.ped, s.c.lat],
                            ..base
                        },
                    };
                    Some(RotaryView { fold: t.fold, ramp: t.ramp, squad: Some(t.squad), ..v })
                }
                // waspunit.js's model inputs: fan `S.power / WASP.P_MAX`, the vanes `S.c.pitch ?? P.ctl.lon` and
                // `P.ctl.lat`, aim (the target from the body), gear `clamp(1 - S.agl / 3, 0, 1)`
                Craft::Wasp(w) => {
                    let b = &w.s.body;
                    Some(RotaryView {
                        rotor: w.s.thrust,
                        gun_firing: w.firing > 0.0,
                        fan: w.s.power / ngc_air::rotary::wasp::spec::P_MAX,
                        // (JS defect carried: waspfm.js never writes `S.c` after its start, so `S.c.pitch` is 0 and the
                        // pitch vanes never follow the pilot's `P.ctl.lon`)
                        vanes: (0.0, w.p.ctl.lat),
                        aim: w.target.map(|g| [g.x - b.pos[0], g.y - b.pos[1], g.z - b.pos[2]]),
                        legs: ngc_air::rotary::rb::clamp(1.0 - w.s.agl / 3.0, 0.0, 1.0),
                        ..base
                    })
                }
                Craft::Squad(_) => None,
            }
        })
    }
    /// The air war's aircraft and drones, with their moving parts.
    pub fn aircraft(&self) -> impl Iterator<Item = AirView<'_>> {
        let st = self.host.air.as_ref().unwrap();
        st.units.iter().filter_map(move |a| {
            let u = self.war.unit(a.id)?;
            let unit = self.unit_view(u);
            let mut v = AirView {
                unit,
                kind: a.kind.as_str(),
                name: &a.name,
                gear: 0.0,
                hook: 0.0,
                canopy: 0.0,
                surf: [0.0; 6],
                engines: [(0.0, 0.0); 2],
                on_ground: false,
                on_cat: false,
                towed: false,
                trapped: false,
                ejected: a.ejected,
                drone: a.ai.is_none(),
                sweep: 0.0,
            };
            if let Some(p) = a.ai.as_ref() {
                let f = &p.a;
                v.gear = f.gear;
                v.hook = f.hook;
                v.canopy = f.canopy;
                v.surf = [f.surf.stab, f.surf.ail, f.surf.rud, f.surf.flap, f.surf.lef, f.surf.brake];
                for (k, e) in f.eng.iter().take(2).enumerate() {
                    v.engines[k] = (e.n, e.ab);
                }
                v.on_ground = f.on_ground;
                v.on_cat = f.cat.is_some();
                v.towed = f.tow.is_some();
                v.trapped = f.wire.is_some();
                v.sweep = f.tc.as_ref().map_or(0.0, |t| t.sweep);
            }
            Some(v)
        })
    }
    /// The islands, their owners and capture, their structures and guns.
    pub fn islands(&self) -> impl Iterator<Item = IslandView<'_>> {
        self.war.islands.iter().enumerate().map(move |(index, i)| IslandView {
            index,
            name: &i.name,
            kind: &i.kind,
            owner: i.owner,
            cap: i.cap,
            x: i.x,
            z: i.z,
            r: i.r,
            pad: i.pad,
            locked: self.war.locked.contains(&index),
            structures: i
                .structs
                .iter()
                .map(|s| StructView {
                    kind: &s.kind,
                    side: s.side,
                    pos: [s.x, s.y, s.z],
                    yaw: s.yaw,
                    r: s.r,
                    h: s.h,
                    hp: s.hp,
                    max: s.max,
                    dead: s.dead,
                    building: s.building,
                    rubble: s.rubble,
                    look: s.look,
                    sam: s.sam.as_deref(),
                    gun: self.gun_aim(s.def),
                    hull: (s.kind == "shipyard").then(|| ngc_core::jsmath::max(0.01, self.war().e.bship / 100.0)),
                })
                .collect(),
        })
    }
    /// The war's rounds in flight (`W.proj`).
    pub fn rounds(&self) -> impl Iterator<Item = RoundView<'_>> {
        self.war.proj.iter().map(|b| RoundView {
            id: b.id,
            kind: &b.kind,
            side: b.side,
            pos: v3(b.p),
            vel: v3(b.v),
            target: b.tgt,
            ball: b.ball,
            age: if b.ball.is_some() { b.bt } else { 0.0 },
            tracer: b.ball.is_none_or(|k| ngc_air::rounds::is_tracer(k, b.id)),
        })
    }
    /// The air defence's missiles in flight.
    pub fn sams(&self) -> impl Iterator<Item = SamView> + '_ {
        self.war.defence.missiles.iter().map(|m| SamView {
            ty: m.ty,
            side: m.side,
            pos: v3(m.p),
            dir: v3(m.dir),
            speed: m.spd,
            age: m.age,
        })
    }
    /// The ground war's rounds in flight.
    pub fn ground_rounds(&self) -> impl Iterator<Item = GroundRoundView> + '_ {
        self.host.gw.as_ref().unwrap().sim.proj.iter().map(|p| GroundRoundView {
            ammo: p.ammo,
            side: p.side,
            pos: [p.x, p.y, p.z],
            vel: [p.vx, p.vy, p.vz],
            grenade: p.gl || p.frag,
            big: p.big,
        })
    }
    /// Every Marine of the ground war.
    pub fn marines(&self) -> impl Iterator<Item = MarineView<'_>> {
        self.host.gw.as_ref().unwrap().sim.units.iter().filter_map(|u| {
            let m = u.mar.as_ref()?;
            Some(MarineView {
                id: u.id,
                side: u.side,
                squad: u.squad.as_deref(),
                role: &m.role,
                alive: u.alive,
                able: m.able,
                evac: m.evac,
                body: m.body.st(),
                ai: m.ai.as_ref(),
                rich: m.rich.as_ref().map(|r| r.st()),
            })
        })
    }
    /// A Marine's rich model (ngc-infantry's: the rifleman, the soldier, the medical state), read-only, when he is
    /// on the detailed path: what a program poses the full soldier from (`MarineView::rich` has only his place
    /// and stance). The guard must be dropped before the next `step`.
    pub fn marine_rich(&self, id: u64) -> Option<std::cell::Ref<'_, ngc_infantry::richmarine::RichMarine>> {
        let u = self.host.gw.as_ref()?.sim.units.iter().find(|u| u.id == id)?;
        u.mar.as_ref()?.rich.as_ref()?.infantry()
    }
    /// Every RUNAWAY machine of the ground war.
    pub fn machines(&self) -> impl Iterator<Item = MachineView<'_>> {
        self.host.gw.as_ref().unwrap().sim.units.iter().filter_map(|u| {
            let rw = u.rw.as_ref()?;
            let parts = match &rw.sim {
                GsSim::Strider(s) => MachineParts::Strider(s),
                GsSim::Hover(s) => MachineParts::Hover(s),
                GsSim::Mbt(m) => MachineParts::Mbt {
                    pos: m.drive.p,
                    yaw: m.drive.yaw,
                    pitch: m.drive.pitch,
                    roll: m.drive.roll,
                    turret_yaw: m.turret_yaw,
                    gun_pitch: m.gun_pitch,
                    wheel_spin: m.drive.wheel_spin,
                },
                GsSim::MbtTrack(m) => MachineParts::Mbt {
                    pos: m.drive.p,
                    yaw: m.drive.yaw,
                    pitch: m.drive.pitch,
                    roll: m.drive.roll,
                    turret_yaw: m.turret_yaw,
                    gun_pitch: m.gun_pitch,
                    wheel_spin: m.drive.wheel_spin,
                },
            };
            debug_assert!(u.kind != GsKind::Marine);
            Some(MachineView {
                id: u.id,
                side: u.side,
                kind: u.kind.name(),
                alive: u.alive,
                pos: [u.x, u.y, u.z],
                yaw: u.yaw,
                hp: u.hp,
                parts,
                mbt_type: rw.mbt_type,
                weapon: rw.weapon_name,
            })
        })
    }
    /// The squads of the people's pool (the troops in and round the helicopters): `sim.squads().iter()`. The pool is
    /// shared with the war (a `RefCell`): drop the guard before the next step.
    pub fn squads(&self) -> SquadsRef<'_> {
        SquadsRef(self.host.people.borrow())
    }
    /// The deck crews round the transports on a carrier's spots.
    pub fn deck_crews(&self) -> impl Iterator<Item = DeckCrewView<'_>> {
        let rot = self.host.rot.as_ref().unwrap();
        self.host.deck_crews.iter().map(move |(&id, c)| {
            let rec = rot.crews.iter().find(|r| r.crew == Some(id));
            let transport = rec.map(|r| r.u);
            let frame = transport.and_then(|t| self.spot_frame(t));
            DeckCrewView {
                crew: id,
                transport,
                frame,
                jerseys: c.members.iter().map(|m| m.jersey).collect(),
                skin: &c.skin,
                poses: &c.poses,
            }
        })
    }
    /// A transport's deck spot as a frame (rotary host.js `deckSpot`: the spot on its side's carrier, afloat and not
    /// airborne).
    fn spot_frame(&self, transport: u64) -> Option<DeckFrame> {
        use ngc_core::jsmath::{cos, sin};
        let rot = self.host.rot.as_ref()?;
        let r = rot.units.iter().find(|r| r.id == transport)?;
        let sp = match &r.craft {
            ngc_air::rotary::host::Craft::Transport(t) => t.spot?,
            _ => return None,
        };
        let cid = if r.side == 1 { self.war.carrier } else { self.war.enemy_carrier }?;
        let c = self.war.unit(cid)?;
        if c.sinking.is_some() || c.sky.as_ref().is_some_and(|s| s.up) {
            return None;
        }
        let (cs, sn) = (cos(c.yaw), sin(c.yaw));
        let x = c.p.x + sp[0] * cs + sp[1] * sn;
        let z = c.p.z - sp[0] * sn + sp[1] * cs;
        let y = self.host.navy.as_ref()?.deck_at(&self.war, cid, x, z).unwrap_or(f64::NAN);
        Some(DeckFrame { pos: [x, y, z], hdg: c.yaw })
    }
    /// What the last step did: the war's shots, impacts, blasts, hits, destructions; the ground war's events; the
    /// units lost; what hurt the player; the feed's new lines. Once the war is over a step steps nothing and empties
    /// these: after it, `events()` is empty (the records of the war's last step are there until the next call to
    /// [`Sim::step`]).
    pub fn events(&self) -> Events<'_> {
        Events {
            war: &self.war.fx,
            ground: &self.host.frame.ground,
            lost: &self.lost,
            hurt: &self.host.frame.hurt,
            feed: &self.host.frame.feed,
        }
    }
    /// The feed's lines of the last step.
    pub fn feed(&self) -> &[FeedLine] {
        &self.host.frame.feed
    }
    /// Moves the last step's records ([`Sim::events`], [`Sim::deck_news`]) onto a batch (the threaded host: they are
    /// handed on once, not copied; after it `events()` is empty until the next step).
    pub(crate) fn take_events(&mut self, b: &mut snap::Batch) {
        let n = self.steps;
        if b.first > b.last {
            b.first = n;
        }
        b.last = n;
        b.war.append(&mut self.war.fx);
        b.ground.append(&mut self.host.frame.ground);
        b.lost.append(&mut self.lost);
        b.hurt.append(&mut self.host.frame.hurt);
        b.feed.append(&mut self.host.frame.feed);
        b.deck_news.append(&mut self.host.pl_deck_news);
    }
    /// The program's handles of his jets in the deck's queue.
    pub(crate) fn player_jets(&self) -> impl Iterator<Item = u64> + '_ {
        self.host.pl_jets.iter().map(|p| p.0)
    }

    // ------------------------------------------------------------------------------------------ the player
    /// What the war aims at the player and who hunts him after the last step: missiles and SAMs at him, the air
    /// defence's sites holding him, the units and pilots after him, the radar warning picture.
    pub fn threats(&self) -> Threats<'_> {
        use ngc_war::defence::brain::FoeKey;
        let w = &self.war;
        let missiles = self.rounds().filter(|r| r.target == Some(Target::Player)).collect();
        let sams = w
            .defence
            .missiles
            .iter()
            .filter(|m| m.tgt == Some(FoeKey::Player))
            .map(|m| SamView { ty: m.ty, side: m.side, pos: v3(m.p), dir: v3(m.dir), speed: m.spd, age: m.age })
            .collect();
        let trackers = w
            .defence
            .units
            .iter()
            .filter(|d| !d.dead && d.key == Some(FoeKey::Player))
            .filter_map(|d| {
                let aim = self.gun_aim(Some(d.id))?;
                let mut g = d.g.clone();
                Some(Tracker {
                    aim,
                    pos: v3(g.get_world_position(d.root)),
                    lock_t: d.lock_t,
                    locked: d.lock_t >= d.lock_full(),
                })
            })
            .collect();
        let mut hunters: Vec<u64> =
            w.units.iter().filter(|u| !u.dead && u.target == Target::Player).map(|u| u.id).collect();
        for a in &self.host.air.as_ref().unwrap().units {
            if a.ai.as_ref().is_some_and(|p| p.tgt.map(|t| t as u64) == Some(ngc_air::airwar::PLAYER_FOE))
                && !hunters.contains(&a.id)
            {
                hunters.push(a.id);
            }
        }
        Threats { missiles, sams, trackers, hunters, rwr: &w.defence.cm.rwr, rwr_threats: w.defence.cm.threats() }
    }
    /// war.js `W.deckY(x, z)`: the highest ship deck under a place (-1e9 none): the ground under the player's craft
    /// counts it (main.js `groundY`).
    pub fn deck_y(&self, x: f64, z: f64) -> f64 {
        self.navy().deck_y(&self.war, x, z, 0)
    }
    /// war.js `W.shipAt(x, z)`: the ship whose deck is at a place.
    pub fn ship_at(&self, x: f64, z: f64) -> Option<u64> {
        self.navy().ship_at(&self.war, x, z)
    }
    /// war.js `W.surfVel(x, z)`: the velocity of the deck at a place (a craft on it rides it).
    pub fn surf_vel(&self, x: f64, z: f64) -> Option<ngc_naval::navy::SurfVel> {
        self.navy().surf_vel(&self.war, x, z)
    }
    /// war.js `W.deckAt(ship, x, z)`: ship `id`'s deck height at a place.
    pub fn deck_at(&self, id: u64, x: f64, z: f64) -> Option<f64> {
        self.navy().deck_at(&self.war, id, x, z)
    }
    /// war.js `W.hitTest(x, y, z, side, rad)`: what of the other side's is there (the vehicles' gunnery).
    pub fn hit_test(&mut self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<ngc_war::tick::HitT> {
        self.war.hit_test(x, y, z, side, rad)
    }
    /// war.js `W.damage(t, dmg, side)` from the player's side (the vehicles' gunnery, a ram): call it between steps,
    /// where main.js's craft update calls it (before the war's update).
    pub fn damage(&mut self, t: ngc_war::tick::HitT, dmg: f64, side: u8) {
        let n0 = self.war.fx.len();
        self.war.cause = Some("player");
        self.war.damage(t, dmg, side, &mut self.host, &mut self.dice);
        self.war.cause = None;
        // (sim5) the kill table hears it now: the step clears the record of effects before its own
        self.kills.note_fx(&self.war, &self.war.fx[n0..]);
    }
    /// war.js `W.blast(x, y, z, r, dmg, side)` from the player's side (a vehicle's shell, a demolition).
    pub fn blast(&mut self, p: V3, r: f64, dmg: f64, side: u8) {
        let pl = self.host.pl.clone();
        let n0 = self.war.fx.len();
        self.war.cause = Some("player");
        self.war.blast(p[0], p[1], p[2], r, dmg, side, false, &pl, &mut self.host, &mut self.dice);
        self.war.cause = None;
        self.kills.note_fx(&self.war, &self.war.fx[n0..]);
    }
    /// (sim5) The kill table: who lost what to what since the war began ([`kills::KillTable`]).
    pub fn kills(&self) -> &kills::KillTable {
        &self.kills.table
    }
    /// The kill table shared (the snapshot's).
    pub(crate) fn kills_arc(&self) -> std::sync::Arc<kills::KillTable> {
        self.kills.table.clone()
    }
    /// war.js `W.visionSources(PL)`: the circles of sight `[x, z, r]` the fog of war is lifted by (main.js updates its
    /// fog every 0.25 s from them; `W.setVisibility(fog)` is not ported: the program keeps its fog).
    pub fn vision_sources(&self, player: &Player) -> Vec<[f64; 3]> {
        self.war.vision_sources(&player.war()).iter().map(|v| [v.x, v.z, v.r]).collect()
    }
    /// war.js `W.setOwner(I, side, how)` (main.js: the pod stolen from a base gives the island to the TASK FORCE).
    pub fn set_owner(&mut self, isl: usize, side: u8, how: &str) {
        self.host.time = self.war.time;
        self.war.set_owner(isl, side, how, &mut self.host, &mut self.dice);
    }
    /// The player's orders as commander (main.js's command menu and keys): war.js `W.sendDrone`, `W.orderAA`,
    /// `W.air.sendEscort`, `W.upgradeCarrier`, `W.orderCarrier`. The answer is the feed's line ('' none). Call them
    /// between steps (main.js does, on a key).
    pub fn order(&mut self, o: Order) -> String {
        use ngc_war::commanderai::TaskForceOrders;
        let mut ord = Orders { h: &mut self.host, d: &mut self.dice };
        let w = &mut self.war;
        match o {
            Order::SendDrone(isl) => ord.send_drone(w, isl),
            Order::OrderAa(isl) => ord.order_aa(w, isl),
            Order::SendEscort(isl) => ord.send_escort(w, isl),
            Order::UpgradeCarrier { free, instant } => w.upgrade_carrier(free, instant),
            Order::OrderCarrier(x, z) => {
                let mut nav = NavZone { zone: self.zone.clone() };
                w.order_carrier(x, z, &mut nav).then(String::new).unwrap_or_else(|| "NO WATER THERE".into())
            }
        }
    }

    // ------------------------------------------------------------------ (sim5) a game mode's hands on the war
    /// (sim5, a mode's request R7) [`Sim::order`] without its materiel cost: the TASK FORCE's store is put back as it
    /// was after the order (a match's reinforcements are the ruleset's, not the economy's). The answer is the order's.
    pub fn order_free(&mut self, o: Order) -> String {
        let mat = self.war.p.mat;
        self.war.p.mat = mat + 1e9;
        let r = self.order(o);
        self.war.p.mat = mat;
        r
    }
    /// (sim5, a mode's request R1) Lock island `isl`'s owner: while locked, the war's own capture (the landing
    /// parties' cap timer, war.js `updateIslands`) holds off; [`Sim::set_owner`] still changes it. Unlocked: the
    /// JS's war.
    pub fn set_owner_lock(&mut self, isl: usize, lock: bool) {
        if lock {
            self.war.locked.insert(isl);
        } else {
            self.war.locked.remove(&isl);
        }
    }
    /// (sim5, a mode's request R2) Side `side`'s objective: its commander (the TASK FORCE's `CommanderAI`, the
    /// RUNAWAY's red AI) sends its next landing to `isl` before its own choice while it does not own it, and puts it
    /// first among its islands to reinforce or fortify while it does. None: its own choice again.
    pub fn set_objective(&mut self, side: u8, isl: Option<usize>) {
        if let Some(o) = (side as usize).checked_sub(1).and_then(|k| self.war.objective.get_mut(k)) {
            *o = isl.filter(|&i| i < self.war.islands.len());
        }
    }
    /// (sim5, a mode's request R3) war.js `W.end(result, why)` from outside: [`Sim::over`] says it and the war steps
    /// no more (a [`thread::WarThread`] stops stepping as at the war's own end). The first end stands.
    pub fn end(&mut self, result: &str, why: &str) {
        self.war.end(result, why, &mut self.host);
    }
}

/// The people's pool borrowed for reading ([`Sim::squads`]).
pub struct SquadsRef<'a>(std::cell::Ref<'a, ngc_war::squad::SquadPool>);
impl SquadsRef<'_> {
    /// Every squad, in the pool's order.
    pub fn iter(&self) -> impl Iterator<Item = SquadView<'_>> {
        self.0.squads.iter().map(|(id, q)| SquadView {
            id: *id,
            side: q.side,
            machine: q.machine,
            state: &q.state,
            figs: &q.figs,
        })
    }
}

/// One of the player's orders as commander ([`Sim::order`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// `W.sendDrone(I)`: a Sea Knight with 13 Marines to an island.
    SendDrone(usize),
    /// `W.orderAA(I)`: an AA gun on one of our islands.
    OrderAa(usize),
    /// `W.air.sendEscort(I)`: an F-14 CAP over an island (None: over the ALBATROSS).
    SendEscort(Option<usize>),
    /// `W.upgradeCarrier({ free, instant })`: the ALBATROSS's sky refit.
    UpgradeCarrier { free: bool, instant: bool },
    /// `W.orderCarrier(x, z)`: the ALBATROSS steams there.
    OrderCarrier(f64, f64),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// main.js `deckHooks.obstacles` / `.landing` on a fresh war's ALBATROSS: the Huey on her deck fouls it, one 30 m
    /// up does not; a parked jet does at any height; a jet on approach (hook and gear down, behind her, low) is a
    /// landing, one with its hook up or 4 km out is not. And the deck's queue sees the landing.
    #[test]
    fn player_on_the_deck() {
        let mut sim = Sim::new(&SimOptions { telemetry: false, ..SimOptions::default() });
        let c = sim.unit(sim.war().carrier.unwrap()).unwrap().pos;
        let deck = c[1] + ngc_war::war::CARRIER_DECK;
        let on = |y: f64| PlayerDeck {
            on_deck: vec![DeckPresence::Huey { pos: [c[0], y, c[2] + 10.0] }],
            ..Default::default()
        };
        let (obs, landing) = player::deck_player(sim.war(), &on(deck + 1.0));
        assert_eq!(obs.len(), 1);
        assert_eq!(obs[0].why, "THE HUEY IS ON THE DECK");
        assert!(obs[0].r == 7.5 && !landing);
        assert!(player::deck_player(sim.war(), &on(deck + 30.0)).0.is_empty());
        let parked = PlayerDeck {
            on_deck: vec![DeckPresence::ParkedJet { pos: [c[0], deck + 50.0, c[2]], label: "HORNET".into() }],
            ..Default::default()
        };
        assert_eq!(player::deck_player(sim.war(), &parked).0[0].why, "THE HORNET IS PARKED IN THE WAY");
        let jet = |hook: bool, d: f64| PlayerDeck {
            jets: vec![PlayerJet {
                pos: [c[0], c[1] + 150.0, c[2] + d],
                on_ground: false,
                hook_down: hook,
                gear_down: true,
                parked: false,
            }],
            ..Default::default()
        };
        assert!(player::deck_player(sim.war(), &jet(true, 1500.0)).1);
        assert!(!player::deck_player(sim.war(), &jet(false, 1500.0)).1);
        assert!(!player::deck_player(sim.war(), &jet(true, 4000.0)).1);
        let mut pl = Player::flying("jet", "jet", [c[0], c[1] + 150.0, c[2] + 1500.0], [0.0; 3]);
        pl.deck = jet(true, 1500.0);
        sim.step(1.0 / 60.0, &pl);
        assert!(sim.deck_ops().landing, "the deck's queue holds for the player's landing");
    }

    /// ch46craft.js 92 `war.rotary.blocked`: the player's Sea Knight blocks the deck spots within 16 m of it, while
    /// it is out.
    #[test]
    fn the_players_sea_knight_blocks_a_spot() {
        use ngc_war::rotwar::RotHooks;
        let mut sim = Sim::new(&SimOptions { telemetry: false, ..SimOptions::default() });
        assert!(!sim.host.blocked(100.0, 100.0));
        sim.set_player_sea_knight(Some([100.0, 100.0]));
        assert!(sim.host.blocked(110.0, 110.0) && !sim.host.blocked(112.0, 112.0));
        sim.set_player_sea_knight(None);
        assert!(!sim.host.blocked(100.0, 100.0));
    }

    /// Once the war is over a step steps nothing and leaves no records of the last step behind (the program's request).
    #[test]
    fn no_events_after_the_end() {
        let mut sim = Sim::new(&SimOptions { telemetry: false, ..SimOptions::default() });
        let pl = Player::none();
        let mut n = 0;
        let any = |s: &Sim| {
            let e = s.events();
            !(e.war.is_empty() && e.ground.is_empty() && e.feed.is_empty())
        };
        while !any(&sim) && n < 5400 {
            sim.step(1.0 / 30.0, &pl);
            n += 1;
        }
        assert!(any(&sim), "something happens in the first three minutes");
        sim.war.over = Some(("lose".into(), "A TEST".into()));
        let (t, s) = (sim.time(), sim.steps());
        sim.step(1.0 / 30.0, &pl);
        let e = sim.events();
        assert!(e.war.is_empty() && e.ground.is_empty() && e.lost.is_empty() && e.hurt.is_empty() && e.feed.is_empty());
        assert_eq!((sim.time(), sim.steps()), (t, s));
    }
}
