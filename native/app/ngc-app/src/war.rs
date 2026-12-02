//! The war on screen (`--war [seed]`): `ngc_sim`'s war on its own threaded host ([`WarThread`]), read each frame as
//! a [`Frame`] (its last two snapshots and the events since the last frame) and drawn.
//!
//! The zone's ground table the war plans on (`ngc_war::SimZone::bake`, 5 s on one core) is baked on a thread of its
//! own from the first line of `main`, while the window, the ground's meshes and the models are built. As soon as it is
//! there the war's thread is started with it ([`WarThread::spawn`]: it builds the war there, steps the warp there,
//! publishes its first snapshot and starts its clock). Without `--warp`, `--deck` or `--war-cam` nothing waits for
//! it: the war is drawn from the frame its first snapshot arrives. With them (the picture tools), [`init`] waits for
//! the warp's snapshot, so that a picture's frames count from a war in progress.
//!
//! **Each frame** ([`step`], after the craft and the camera have moved): the frame's read (`WarThread::frame`); the
//! drawing systems place every moving thing between the two snapshots at [`Frame::alpha`] (the war drawn one step
//! late, interpolated: `thread::matched`, `lerp`, `slerp`), the ALBATROSS at the present war time (the player stands
//! on her: `DeckMotion::at`); the feed, the hits on the player, the radar warning picture from the frame's events and
//! snapshot. [`launch`] (the last of the war's systems, after the man on foot's frame) hands the war the player as his
//! craft has him (what he fired accumulates until a step takes it), the listener at the camera and the man on foot's
//! hits. The war steps at 60 a second on its own clock whatever the frame rate (ngc-sim's fixed steps: a native
//! departure, findings/native-sim.md).
//!
//! **A war that fails never takes the game down.** A panic on the war's thread is caught there
//! (`WarThread::failed`); the last snapshot stays readable, so the war stands still where it was, the feed says so
//! in one red line, the report beside a picture gives the message, and the game flies on. `NGC_WAR_FAIL_AT=<s>` makes
//! the war's thread panic as it begins the step at `s` seconds of war (appmodes1: ngc-sim's own hook,
//! `ThreadOptions::fail_at_step`; the test of that).
//!
//! The program's own zone (`huey::Ground`) is never baked (it answers `exact` everywhere): the war's table is a second
//! copy of the same ground, made once.

use crate::Args;
use crate::drive::{Active, Drive};
use crate::hueyworld::HueyHost;
use crate::jet::JetGame;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_sim::snap::Snapshot;
use ngc_sim::thread::{Answer, Frame, ThreadOptions, WarThread, lerp, lerp_angle, matched};
use ngc_sim::view::{AirView, Events, IslandView, MachineView, MarineView, RotaryView, RoundView, ShipView, UnitView};
use ngc_sim::{GroundRoundView, Player, SamView, SimOptions};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

/// The zone's table, baked on its own thread from the start of `main` (and what it cost there).
#[derive(Resource)]
pub struct Prebake(Mutex<Option<JoinHandle<(Vec<f32>, f64)>>>);

/// Starts the bake when the war is asked for (an empty one when it is not).
pub fn prebake(args: &Args) -> Prebake {
    if args.war.is_none() {
        return Prebake(Mutex::new(None));
    }
    let terrain = args.terrain;
    let h = std::thread::spawn(move || {
        let t = Instant::now();
        let grid = ngc_war::SimZone::with_net(ngc_world::net::Net::with_profile(terrain)).bake();
        (grid, t.elapsed().as_secs_f64() * 1e3)
    });
    Prebake(Mutex::new(Some(h)))
}

/// A program's war (not SIM MODE): not headless, no telemetry; the AI strike wing flies from the ALBATROSS.
fn options(seed: u32, terrain: ngc_world::TerrainProfile) -> SimOptions {
    SimOptions {
        seed,
        headless: false,
        telemetry: false,
        strike_wing: true,
        // the lived-in world's cells built at load (0.36 s), so that no step builds one (the 100 ms steps)
        world_ahead: Some(ngc_sim::WORLD_AHEAD),
        // (the same scale as the player's craft: scale.rs)
        scale: crate::scale::rounds(),
        // (the ground the table was baked on: --terrain)
        terrain,
        ..Default::default()
    }
}

/// The snapshot read with `Sim`'s own iterator names, so that the drawing code written for `Sim`'s views runs on it
/// (each record lends its old view type: `snap::*::view`).
pub trait Views {
    fn units(&self) -> impl Iterator<Item = UnitView<'_>>;
    fn ships(&self) -> impl Iterator<Item = ShipView<'_>>;
    fn rotary(&self) -> impl Iterator<Item = RotaryView<'_>>;
    fn aircraft(&self) -> impl Iterator<Item = AirView<'_>>;
    fn islands(&self) -> impl Iterator<Item = IslandView<'_>>;
    fn rounds(&self) -> impl Iterator<Item = RoundView<'_>>;
    fn sams(&self) -> impl Iterator<Item = SamView> + '_;
    fn ground_rounds(&self) -> impl Iterator<Item = GroundRoundView> + '_;
    fn marines(&self) -> impl Iterator<Item = MarineView<'_>>;
    fn machines(&self) -> impl Iterator<Item = MachineView<'_>>;
}
impl Views for Snapshot {
    fn units(&self) -> impl Iterator<Item = UnitView<'_>> {
        self.units.iter().map(ngc_sim::snap::Unit::view)
    }
    fn ships(&self) -> impl Iterator<Item = ShipView<'_>> {
        self.ships.iter().map(ngc_sim::snap::Ship::view)
    }
    fn rotary(&self) -> impl Iterator<Item = RotaryView<'_>> {
        self.rotary.iter().map(ngc_sim::snap::Rotary::view)
    }
    fn aircraft(&self) -> impl Iterator<Item = AirView<'_>> {
        self.aircraft.iter().map(ngc_sim::snap::Air::view)
    }
    fn islands(&self) -> impl Iterator<Item = IslandView<'_>> {
        self.islands.iter().map(ngc_sim::snap::Island::view)
    }
    fn rounds(&self) -> impl Iterator<Item = RoundView<'_>> {
        self.rounds.iter().map(ngc_sim::snap::Round::view)
    }
    fn sams(&self) -> impl Iterator<Item = SamView> + '_ {
        self.sams.iter().cloned()
    }
    fn ground_rounds(&self) -> impl Iterator<Item = GroundRoundView> + '_ {
        self.ground_rounds.iter().cloned()
    }
    fn marines(&self) -> impl Iterator<Item = MarineView<'_>> {
        self.marines.iter().map(ngc_sim::snap::Marine::view)
    }
    fn machines(&self) -> impl Iterator<Item = MachineView<'_>> {
        self.machines.iter().map(ngc_sim::snap::Machine::view)
    }
}

/// What the man on foot's rounds did to the war (the report's counts).
#[derive(Default, Clone, Copy, Debug)]
pub struct FootTally {
    /// rounds of his that met one of the war's men or machines, or one of its units, guns or structures
    pub rounds_hit: usize,
    /// of them: the ground war's men (TASK FORCE, RUNAWAY) and machines; the war's aircraft, guns and structures
    pub men_ours: usize,
    pub men_theirs: usize,
    pub machines: usize,
    pub war_things: usize,
    /// men the war said were killed by his hits (`HitRes::kia`)
    pub kills: usize,
    /// the war's hits on him
    pub hurt: usize,
}

/// A hit of the man on foot waiting for the war's answer (a step later).
struct FootAnswer {
    answer: Answer<Option<ngc_war::groundwar::groundsim::HitRes>>,
    /// a Marine (else a machine), his side, what the feed calls him
    marine: bool,
    side: u8,
    name: String,
}

/// The war and what it cost.
pub struct WarHost {
    /// the war's thread (None until the bake is there: [`step`] starts it then)
    war: Option<WarThread>,
    /// the bake, when the war is started without waiting for it
    pending: Option<JoinHandle<(Vec<f32>, f64)>>,
    options: SimOptions,
    threads: ThreadOptions,
    pub seed: u32,
    /// this frame's read (None until the first snapshot)
    frame: Option<Frame>,
    /// the first frame's events are the warp's (thousands): only its feed is kept
    first: bool,
    /// where this frame's drawing stands: the shown war time (a step late), `alpha` between the snapshots, the
    /// present war time (the ALBATROSS's), and the shown time less the newest snapshot's (≤ 0: rounds go back along
    /// their velocity by it)
    pub alpha: f64,
    pub present: f64,
    pub shown: f64,
    pub tau: f64,
    /// the view's magnification (the program's 60 deg field of view over the camera's: binoculars, sights, the TCS);
    /// the drawing systems divide a distance by it before their near / far tests (SWEEP 21)
    pub zoom: f32,
    /// every unit at `alpha` (place, attitude); every Marine (place, heading); every ship (place with heave,
    /// heading, pitch, roll)
    poses: HashMap<u64, ([f64; 3], [f64; 4])>,
    men: HashMap<u64, ([f64; 3], f64)>,
    hulls: HashMap<u64, ([f64; 3], [f64; 3])>,
    /// what this frame's read cost on the main thread (ms) and the frames it ran
    read: Vec<f32>,
    /// the start: the bake on its thread, and how long the start waited for it and the warp's snapshot (ms)
    bake_ms: f64,
    wait_ms: f64,
    /// the feed's lines seen so far (war time, text, kind), the last few kept
    feed: Vec<(f64, String, String)>,
    /// the player as the war saw him at the last frame
    pub player: Player,
    /// what the drawing systems report (warships.rs, ...), by system, for the report beside a picture
    pub notes: std::collections::BTreeMap<&'static str, String>,
    /// the war's hits on the player so far
    pub hurt: usize,
    /// the most missiles and SAMs aimed at him, sites tracking him and units hunting him at once
    threat_most: (usize, usize, usize),
    /// the war's thread failed: why, and the war time it stood still at
    failed: Option<(String, f64)>,
    // ---- appmodes1: the ground table kept for a restart (the test menu's modes: modes.rs)
    grid: Option<Vec<f32>>,
    // ---- end appmodes1
    /// the man on foot's hits waiting for their answers, and what they did
    foot_wait: Vec<FootAnswer>,
    pub foot: FootTally,
    /// the vehicles' hits and blasts handed to the war
    vehicle: (usize, usize),
}

impl WarHost {
    /// The newest snapshot (None until the war is built).
    pub fn snap(&self) -> Option<Arc<Snapshot>> {
        self.frame.as_ref().map(|f| f.now.clone())
    }
    /// The events of the steps since the last frame (None: no step has run since; the first frame's are the
    /// warp's and are left out but for the feed).
    pub fn events(&self) -> Option<Events<'_>> {
        let f = self.frame.as_ref()?;
        let b = &f.events;
        if b.first > b.last {
            return None;
        }
        Some(Events { war: &b.war, ground: &b.ground, lost: &b.lost, hurt: &b.hurt, feed: &b.feed })
    }
    /// The war time the frame is drawn at.
    pub fn time(&self) -> f64 {
        self.shown
    }
    /// A unit's place and attitude at this frame's `alpha` (None: not in the newest snapshot).
    pub fn pose(&self, id: u64) -> Option<([f64; 3], [f64; 4])> {
        self.poses.get(&id).copied()
    }
    /// A unit's place and attitude for drawing: its pose at `alpha`, else the view's own.
    pub fn place(&self, u: &UnitView) -> ([f64; 3], [f64; 4]) {
        self.pose(u.id).unwrap_or((u.pos, u.att))
    }
    /// A ground war Marine's place and heading at `alpha` (his body's).
    pub fn man(&self, id: u64) -> Option<([f64; 3], f64)> {
        self.men.get(&id).copied()
    }
    /// A hull's place (with its heave) and heading, pitch, roll at `alpha`.
    pub fn hull(&self, id: u64) -> Option<([f64; 3], [f64; 3])> {
        self.hulls.get(&id).copied()
    }
    /// The air war's aircraft in the newest snapshot (sound.rs).
    pub fn aircraft(&self) -> Vec<AirView<'_>> {
        self.frame.as_ref().map_or(Vec::new(), |f| f.now.aircraft.iter().map(ngc_sim::snap::Air::view).collect())
    }
    /// The rotary module's helicopters in the newest snapshot (sound.rs).
    pub fn rotary(&self) -> Vec<RotaryView<'_>> {
        self.frame.as_ref().map_or(Vec::new(), |f| f.now.rotary.iter().map(ngc_sim::snap::Rotary::view).collect())
    }
    fn trim_feed(&mut self) {
        let n = self.feed.len();
        if n > 12 {
            self.feed.drain(..n - 12);
        }
    }
    fn say(&mut self, text: String, kind: &str) {
        let t = self.frame.as_ref().map_or(0.0, |f| f.now.time);
        self.feed.push((t, text, kind.to_string()));
        self.trim_feed();
    }
    /// Starts the war's thread with the ground table.
    fn start(&mut self, grid: Vec<f32>, bake_ms: f64) {
        self.bake_ms = bake_ms;
        self.grid = Some(grid.clone()); // appmodes1
        self.war = Some(WarThread::spawn(&self.options, Some(grid), self.threads.clone()));
    }
    /// The bake finished (without waiting for it): the war's thread started.
    fn poll_bake(&mut self) {
        if self.war.is_some() || !self.pending.as_ref().is_some_and(JoinHandle::is_finished) {
            return;
        }
        match self.pending.take().map(JoinHandle::join) {
            Some(Ok((grid, ms))) => self.start(grid, ms),
            _ => {
                self.failed = Some(("the ground table's bake failed".into(), 0.0));
                self.say("THE WAR HAS STOPPED  -  ITS GROUND TABLE FAILED".into(), "bad");
            }
        }
    }
    /// The war's thread has failed: noted once (the feed's red line, the report's message).
    fn check_failed(&mut self) {
        if self.failed.is_some() {
            return;
        }
        let Some(msg) = self.war.as_ref().and_then(WarThread::failed) else { return };
        let t = self.frame.as_ref().map_or(0.0, |f| f.now.time);
        error!("war: the war's thread failed at {t:.1} s of war: {msg}; the war stands still, the game goes on");
        let short: String = msg.chars().take(70).collect();
        self.failed = Some((msg, t));
        self.say(format!("THE WAR HAS STOPPED AT {t:.0} S  -  {}", short.to_uppercase()), "bad");
    }
}

// ---- appmodes1 (the game modes, modes.rs: the war's thread and frame read, the mode's lines in the feed, a restart)
impl WarHost {
    /// The war's thread (None until the bake is there).
    pub fn thread(&self) -> Option<&WarThread> {
        self.war.as_ref()
    }
    /// This frame's read (None until the first snapshot).
    pub fn frame_ref(&self) -> Option<&Frame> {
        self.frame.as_ref()
    }
    /// The war's thread has failed (nothing more is sent to it).
    pub fn has_failed(&self) -> bool {
        self.failed.is_some()
    }
    /// A line in the war's feed (kind: "good", "bad", "warn" or "").
    pub fn mode_say(&mut self, text: String, kind: &str) {
        self.say(text, kind);
    }
    /// A new war of the same seed from its start, on the ground table kept from the first (false: the table is not
    /// there yet). The old war's thread is stopped; the drawing finds the new war's units by their ids.
    pub fn restart(&mut self) -> bool {
        let Some(grid) = self.grid.clone() else { return false };
        self.war = None;
        self.frame = None;
        self.first = true;
        self.failed = None;
        self.feed.clear();
        self.foot_wait.clear();
        self.hurt = 0;
        self.threads.warp = 0.0;
        self.threads.hold_at = None;
        self.threads.fail_at_step = None;
        self.war = Some(WarThread::spawn(&self.options, Some(grid), self.threads.clone()));
        true
    }
}
// ---- end appmodes1

fn camera(world: &mut World) -> Option<[f64; 3]> {
    let mut q = world.query_filtered::<&Transform, crate::MainCam>();
    q.iter(world).next().map(|t| t.translation.as_dvec3().to_array())
}

/// Waits (at load) for the war's thread to publish a snapshot of at least `steps` steps (or to end the war, or to
/// fail).
fn wait_for(war: &WarThread, steps: u64) -> Option<Arc<Snapshot>> {
    loop {
        if let Some(s) = war.latest()
            && (s.steps >= steps || s.over.is_some())
        {
            return Some(s);
        }
        if war.failed().is_some() {
            return war.latest();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Startup, after the craft are built: the war's thread started (and, for the picture tools, its warp waited for).
pub fn init(world: &mut World) {
    let (seed, warp, terrain, deck, cam_mode, on_foot) = {
        let a = world.resource::<Args>();
        let Some(seed) = a.war else { return };
        (seed, a.warp, a.terrain, a.deck, a.war_cam.clone(), a.foot)
    };
    let dt = 1.0 / 60.0;
    let n = if warp > 0.0 { (warp / dt).round() as u64 } else { 0 };
    let battle = matches!(cam_mode.as_deref(), Some("battle" | "close")) && n > BATTLE_LAST;
    let wait = n > 0 || deck || cam_mode.is_some();
    // with `--war-cam battle` the warp holds 20 s short: the fight is found then and the ear moved there for its last
    // 20 s (the ground war fights in detail only near the listener), stepped on the war's thread by a call
    let main_steps = if battle { n - BATTLE_LAST } else { n };
    // appmodes1: `NGC_WAR_FAIL_AT=<s>` through ngc-sim's own test hook (the step that begins at s seconds of war)
    let fail_at_step =
        std::env::var("NGC_WAR_FAIL_AT").ok().and_then(|v| v.parse::<f64>().ok()).map(|s| (s / dt).round() as u64 + 1);
    let threads = ThreadOptions {
        dt,
        warp: main_steps as f64 * dt,
        hold_at: battle.then_some(main_steps),
        fail_at_step,
        ..Default::default()
    };
    // (the man on foot is placed at his first frame: until then the war's warp is fought without him)
    let player = if on_foot { None } else { player_now(world) };
    let mut host = WarHost {
        war: None,
        pending: None,
        options: options(seed, terrain),
        threads,
        seed,
        frame: None,
        first: true,
        alpha: 1.0,
        present: 0.0,
        shown: 0.0,
        tau: 0.0,
        zoom: 1.0,
        poses: HashMap::default(),
        men: HashMap::default(),
        hulls: HashMap::default(),
        read: Vec::new(),
        bake_ms: 0.0,
        wait_ms: 0.0,
        feed: Vec::new(),
        player: player.clone().unwrap_or_else(Player::none),
        notes: Default::default(),
        hurt: 0,
        threat_most: (0, 0, 0),
        failed: None,
        grid: None,
        foot_wait: Vec::new(),
        foot: FootTally::default(),
        vehicle: (0, 0),
    };
    let t = Instant::now();
    let pre = world.remove_resource::<Prebake>().and_then(|p| p.0.into_inner().ok().flatten());
    if wait {
        let (grid, bake_ms) = match pre.map(JoinHandle::join) {
            Some(Ok(g)) => g,
            _ => {
                let t = Instant::now();
                let g = ngc_war::SimZone::with_net(ngc_world::net::Net::with_profile(terrain)).bake();
                (g, t.elapsed().as_secs_f64() * 1e3)
            }
        };
        host.start(grid, bake_ms);
    } else {
        host.pending = pre;
        host.poll_bake();
    }
    // the warp's player and listener: the craft he starts in, the camera
    let ear = camera(world).or(player.as_ref().map(|p| p.pos));
    if let Some(w) = &host.war {
        w.set_player(host.player.clone());
        if let Some(e) = ear {
            w.set_ear(e);
        }
    }
    let mut fight = None;
    let back = if cam_mode.as_deref() == Some("close") { 14.0 } else { 60.0 };
    if wait && let Some(w) = &host.war {
        let snap = wait_for(w, main_steps);
        if battle && let Some(s) = &snap {
            let (spot, note) = battle_spot(s, ear.unwrap_or([0.0; 3]), back, world);
            fight = spot;
            host.notes.insert("cam", note);
            let at = fight.map(|(at, _)| at.as_dvec3().to_array()).or(ear);
            if let Some(e) = at {
                w.set_ear(e);
            }
            // the last 20 s stepped at once (a call on the war's thread while it holds), the feed's lines kept
            let pl = host.player.clone();
            let lines = w.call(move |sim| {
                let mut lines = Vec::new();
                for _ in 0..BATTLE_LAST {
                    if sim.over().is_some() {
                        break;
                    }
                    sim.step(dt, &pl);
                    let t = sim.time();
                    lines.extend(sim.feed().iter().map(|f| (t, f.text.clone(), f.kind.clone())));
                }
                lines
            });
            w.hold_at(None);
            if let Some(l) = lines.wait() {
                host.feed.extend(l);
            }
            wait_for(w, n);
        }
    }
    host.trim_feed();
    host.wait_ms = t.elapsed().as_secs_f64() * 1e3;
    // the first frame now, so that what starts on her deck or at the fight finds the war where the warp left it
    if let Some(w) = host.war.as_mut()
        && let Some(mut f) = w.frame()
    {
        strip_warp(&mut f);
        host.first = false;
        for line in &f.events.feed {
            host.feed.push((line.t, line.text.clone(), line.kind.clone()));
        }
        host.trim_feed();
        host.frame = Some(f);
    }
    if let Some(mode) = &cam_mode {
        if on_foot {
            // `--foot` with `--war-cam battle`: the man starts at the fight (where the camera would stand, facing it)
            if let Some((at, look)) = fight
                && let Some(mut link) = world.get_resource_mut::<crate::foot::FootLink>()
            {
                let yaw = f64::atan2((at.x - look.x) as f64, (at.z - look.z) as f64);
                let y = at.y as f64 - if back < 20.0 { 2.5 } else { 8.0 };
                link.enter = Some(([at.x as f64, y, at.z as f64], yaw));
            }
        } else {
            let cam = match mode.as_str() {
                "battle" | "close" => WarCam::Battle(fight),
                "strike" => WarCam::Strike(None),
                _ => WarCam::Carrier,
            };
            world.insert_resource(WarCamera(cam, Vec::new(), None));
        }
    }
    // the ALBATROSS where the war has her now; a Huey started on her deck (`--deck`) is put on it again there (she
    // sailed away from under it during the warp)
    let alb = host.frame.as_ref().and_then(|f| f.now.albatross.as_ref().map(|d| d.at(f.now.time)));
    if let Some(p) = alb {
        crate::warships::publish_pose(&p);
        if deck {
            let ground = world.remove_resource::<crate::huey::Ground>();
            let carrier = world.remove_resource::<crate::carrier::Carrier>();
            if let (Some(g), Some(c), Some(mut heli)) = (&ground, &carrier, world.get_non_send_mut::<HueyHost>())
                && let Ok(mut zone) = g.0.lock()
            {
                if let Some(d) = heli.st.deck.as_mut() {
                    d.refresh(c.ship());
                }
                if !heli.put_on_deck(&mut zone) {
                    warn!("war: --deck, and the war's ALBATROSS has no deck to stand on");
                }
            }
            if let Some(g) = ground {
                world.insert_resource(g);
            }
            if let Some(c) = carrier {
                world.insert_resource(c);
            }
        }
    }
    host.check_failed();
    info!(
        "war: seed {seed}; its thread {}; the start waited {:.0} ms{}",
        if host.war.is_some() { "started" } else { "waits for the ground table's bake" },
        host.wait_ms,
        host.frame.as_ref().map_or(String::new(), |f| format!(" (war at {:.0} s, {} steps)", f.now.time, f.now.steps)),
    );
    world.insert_non_send(host);
    // the radar warning cue (cm.js `createRwrCue`'s words: left, 200 px down)
    world.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(17.0), ..default() },
        TextColor(Color::WHITE),
        TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.85) },
        Node { position_type: PositionType::Absolute, top: px(200), left: px(16), ..default() },
        RwrCue { hold: 0.0 },
    ));
    // the feed's lines on screen: three, bottom left, each fading out (main.js's ticker)
    for k in 0..FEED_LINES {
        world.spawn((
            Text::new(""),
            TextFont { font_size: FontSize::Px(18.0), ..default() },
            TextColor(Color::NONE),
            TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.85) },
            Node { position_type: PositionType::Absolute, bottom: px(64 - 24 * k as i32), left: px(14), ..default() },
            FeedLine(k),
        ));
    }
}

/// How many of the feed's lines show, and how long one stays (s of war; the last 2 s it fades).
const FEED_LINES: usize = 3;
const FEED_SECS: f64 = 8.0;

/// A line of the feed on screen (0 the oldest of the three).
#[derive(Component)]
pub struct FeedLine(usize);

/// Once a frame: the feed's newest lines that are younger than [`FEED_SECS`], oldest first, fading; each line in
/// its kind's colour (a native departure: main.js's ticker colours them by CSS class, here bad red, good green, warn
/// amber, the rest white) over a dark shadow, so that it reads over sky, sea or snow at a glance. A war that failed
/// stands still, and its red line with it.
pub fn feed(war: Option<NonSend<WarHost>>, mut lines: Query<(&FeedLine, &mut Text, &mut TextColor)>) {
    let Some(war) = war else { return };
    let now = war.frame.as_ref().map_or(0.0, |f| f.now.time);
    let live: Vec<&(f64, String, String)> = war.feed.iter().filter(|(t, ..)| now - t < FEED_SECS).collect();
    let shown = &live[live.len().saturating_sub(FEED_LINES)..];
    for (FeedLine(k), mut text, mut colour) in &mut lines {
        let (s, a, kind) = match shown.get(*k) {
            Some((t, s, kind)) => (s.as_str(), ((FEED_SECS - (now - t)) / 2.0).clamp(0.0, 1.0) as f32, kind.as_str()),
            None => ("", 0.0, ""),
        };
        if text.0 != s {
            text.0 = s.to_string();
        }
        let (r, g, b) = match kind {
            "bad" => (1.0, 0.45, 0.38),
            "good" => (0.55, 1.0, 0.55),
            "warn" => (1.0, 0.8, 0.35),
            _ => (0.92, 0.95, 0.9),
        };
        let c = Color::srgba(r, g, b, a);
        if colour.0 != c {
            colour.0 = c;
        }
    }
}

/// The crafts the player can be in, as the war reads him from them (regular system parameters: the war's systems
/// are not exclusive, so the rest of the frame runs beside them).
#[derive(bevy::ecs::system::SystemParam)]
pub struct Crafts<'w> {
    active: Option<Res<'w, Active>>,
    flight: Option<Res<'w, crate::huey::Flight>>,
    heli: Option<NonSendMut<'w, HueyHost>>,
    jet: Option<NonSendMut<'w, JetGame>>,
    tomcat: Option<NonSendMut<'w, crate::tomcat::TomcatGame>>,
    drive: Option<NonSendMut<'w, Drive>>,
    foot: Option<NonSendMut<'w, crate::foot::FootGame>>,
}

impl Crafts<'_> {
    /// The player as craft.js's `PL` reads him from the craft he is in (None: the free camera, nobody in the war).
    fn player(&self) -> Option<Player> {
        let v = |a: ngc_core::three::Vector3| [a.x, a.y, a.z];
        match self.active.as_deref().copied() {
            Some(Active::Jet) => {
                let z = &self.jet.as_ref()?.host.z;
                let mut p = Player::flying("air", "jet", v(z.pos), v(z.vel));
                p.landed = z.landed;
                Some(p)
            }
            Some(Active::Tomcat) => {
                let z = &self.tomcat.as_ref()?.host.z;
                let mut p = Player::flying("air", "tomcat", v(z.pos), v(z.vel));
                p.landed = z.landed;
                Some(p)
            }
            // foot.js `F.pl`: the man on foot (ngc-sim `Player::on_foot`)
            Some(Active::Foot) => Some(Player::on_foot(&self.foot.as_ref()?.war_foot()?)),
            Some(a) if a != Active::Huey => {
                let d = self.drive.as_ref()?;
                let (id, pos, vel) = if a.tank() {
                    let t = d.tanks.units.iter().find(|t| t.kind == a)?;
                    let f = t.play.v.fm();
                    (t.play.id.as_str(), f.pos, f.vel)
                } else {
                    let c = d.cars.iter().find(|c| c.kind == a)?;
                    (c.play.id.as_str(), c.play.sim.pos, c.play.sim.vel)
                };
                let mut p = Player::flying("ground", id, pos, vel);
                p.landed = true;
                Some(p)
            }
            _ => {
                let f = self.flight.as_ref()?;
                let z = &self.heli.as_ref()?.z;
                let mut p = Player::flying("air", "heli", v(z.pos), v(z.vel));
                p.landed = z.landed;
                p.alive = f.alive;
                Some(p)
            }
        }
    }

    /// What the player's craft fired and dropped since the last frame (main.js: the crafts' calls into war.js go into
    /// `W.proj` at once; here they ride the next step's `Player::fired`): the Huey's door gun, rockets, bombs,
    /// flares and chaff (hueyworld.rs), the HORNET's and the TOMCAT's gun, missiles, bombs and countermeasures
    /// (jetworld.rs, tomcatworld.rs). Every craft's list is emptied; only the active one's goes in.
    fn take_shots(&mut self, player: &Player) -> Vec<ngc_sim::PlayerShot> {
        let heli = self.heli.as_mut().map(|h| std::mem::take(&mut h.st.shots));
        let jet = self.jet.as_mut().map(|j| std::mem::take(&mut j.host.st.shots));
        let tomcat = self.tomcat.as_mut().map(|j| std::mem::take(&mut j.host.st.shots));
        match player.craft.as_str() {
            "heli" if player.alive => heli.unwrap_or_default(),
            "jet" => jet.unwrap_or_default(),
            "tomcat" => tomcat.unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The player now, with what he fired.
    fn player_firing(&mut self) -> Player {
        let mut p = self.player().unwrap_or_else(Player::none);
        p.fired = self.take_shots(&p);
        p
    }
}

/// The player as the war reads him (Startup: the warp's player).
fn player_now(world: &mut World) -> Option<Player> {
    let mut st = bevy::ecs::system::SystemState::<Crafts>::new(world);
    let c = st.get_mut(world);
    c.ok()?.player()
}

/// The first read carries the whole warp's events (thousands): only its feed is kept.
fn strip_warp(f: &mut Frame) {
    let b = &mut f.events;
    b.war.clear();
    b.ground.clear();
    b.lost.clear();
    b.hurt.clear();
    b.deck_news.clear();
}

/// Once a frame, after the craft and the camera have moved: the frame's read of the war (the snapshots, the events),
/// where each thing is drawn at, the ALBATROSS at the present time, the feed, and what the war did to the player.
/// The game's pause reaches the war's own clock. The war steps on its thread by itself, so stopping the program's
/// systems (the pause menu, testui.rs) would leave it fighting on behind the menu: its clock is stopped and started
/// with the pause (`WarThread::pause`: calls are still served, the last snapshot stays drawn).
pub fn pause(war: Option<NonSend<WarHost>>, mut was: Local<bool>) {
    let Some(host) = war else { return };
    let now = crate::testui::paused();
    if now != *was
        && let Some(w) = host.war.as_ref()
    {
        w.pause(now);
        *was = now;
    }
}

pub fn step(
    ground: Res<crate::huey::Ground>,
    proj: Single<&Projection, crate::MainCam>,
    war: Option<NonSendMut<WarHost>>,
    mut crafts: Crafts,
) {
    let Some(mut host) = war else { return };
    let h = &mut *host;
    // (a native departure: the JS tests the plain distance, so a pose freezes through a magnified sight)
    if let Projection::Perspective(p) = *proj {
        h.zoom = ((30f32.to_radians().tan() / (p.fov * 0.5).tan()).max(1.0)).min(40.0);
    }
    let t0 = Instant::now();
    h.poll_bake();
    h.check_failed();
    let Some(w) = h.war.as_mut() else { return };
    let Some(mut f) = w.frame() else { return };
    if h.first {
        h.first = false;
        strip_warp(&mut f);
    }
    let at = Instant::now();
    let alpha = f.alpha(at);
    h.alpha = alpha;
    h.present = f.war_time(at);
    h.shown = f.show_time(at).max(f.prev.as_ref().map_or(f.now.time, |p| p.time));
    h.tau = (h.shown - f.now.time).min(0.0);
    // every unit, Marine and hull where this frame draws it
    h.poses.clear();
    for (id, p, q) in f.unit_poses(alpha) {
        h.poses.insert(id, (p, q));
    }
    let prev_men = f.prev.as_ref().map_or(&[][..], |p| &p.marines[..]);
    h.men.clear();
    for (m, p) in matched(&f.now.marines, prev_men) {
        let b = &m.body;
        let (at, yaw) = match p {
            Some(p) => {
                (lerp([p.body.x, p.body.y, p.body.z], [b.x, b.y, b.z], alpha), lerp_angle(p.body.yaw, b.yaw, alpha))
            }
            None => ([b.x, b.y, b.z], b.yaw),
        };
        h.men.insert(m.id, (at, yaw));
    }
    let prev_ships = f.prev.as_ref().map_or(&[][..], |p| &p.ships[..]);
    h.hulls.clear();
    for (s, p) in matched(&f.now.ships, prev_ships) {
        let v = match p {
            Some(p) => (
                lerp(p.pose_pos, s.pose_pos, alpha),
                [
                    lerp_angle(p.unit.yaw, s.unit.yaw, alpha),
                    p.pitch + (s.pitch - p.pitch) * alpha,
                    p.roll + (s.roll - p.roll) * alpha,
                ],
            ),
            None => (s.pose_pos, [s.unit.yaw, s.pitch, s.roll]),
        };
        h.hulls.insert(s.unit.id, v);
    }
    // the ALBATROSS at the present war time (the flight models and the walker read her there; her hull is drawn there)
    if let Some(d) = &f.now.albatross {
        crate::warships::publish_pose(&d.at(h.present));
    }
    // the feed
    for line in &f.events.feed {
        h.feed.push((line.t, line.text.clone(), line.kind.clone()));
    }
    h.trim_feed();
    // the radar warning picture
    let (aimed, tracking, hunting) = publish_rwr(&f.now.threats);
    h.threat_most = (h.threat_most.0.max(aimed), h.threat_most.1.max(tracking), h.threat_most.2.max(hunting));
    let hurts: Vec<(f64, String, Option<[f64; 3]>, Option<[f64; 3]>, Option<String>)> =
        f.events.hurt.iter().map(|x| (x.amount, x.why.clone(), x.at, x.dir, x.kind.clone())).collect();
    // the man on foot's rounds are tested against this frame's snapshot (none once the war has failed)
    crate::warfoot::set(if h.failed.is_none() { Some(f.now.clone()) } else { None });
    h.frame = Some(f);
    keep(&mut h.read, (t0.elapsed().as_secs_f64() * 1e3) as f32);
    h.hurt += hurts.len();
    if hurts.is_empty() {
        return;
    }
    // main.js `hurtPlayer`: the helicopter's damage model takes the war's hits (`hurtHeli`), a jet's its own
    // (`crafts.active.hurt` = jetplay.js / tomcatplay.js `P.hurt`), a vehicle's its own (drive.rs `hurt_active`), the
    // man on foot his (foot.js `F.hurt` -> marine.js `Mr.hurt`: footplayer.rs)
    let eye = h.player.pos;
    let Ok(mut zone) = ground.0.lock() else { return };
    match (h.player.kind.as_str(), h.player.craft.as_str()) {
        (_, "heli") => {
            if let Some(heli) = crafts.heli.as_mut() {
                for (amount, why, ..) in &hurts {
                    heli.hurt(&mut zone, *amount, why);
                }
            }
        }
        (_, "jet") => {
            if let Some(j) = crafts.jet.as_mut() {
                let now = j.host.st.now_ms;
                j.host.with_play(&mut zone, |jp, w| {
                    for (amount, why, ..) in &hurts {
                        jp.hurt(w, *amount, why, now);
                    }
                });
            }
        }
        (_, "tomcat") => {
            if let Some(j) = crafts.tomcat.as_mut() {
                let now = j.host.st.now_ms;
                j.host.with_play(&mut zone, |tp, w| {
                    for (amount, why, ..) in &hurts {
                        tp.hurt(w, *amount, why, now);
                    }
                });
            }
        }
        ("foot", _) => {
            drop(zone);
            if let Some(g) = crafts.foot.as_mut() {
                for (amount, why, at, dir, k) in &hurts {
                    g.war_hurt(*amount, why, *at, *dir, k.as_deref());
                }
            }
            h.foot.hurt += hurts.len();
        }
        ("ground", _) => {
            let active = crafts.active.as_deref().copied();
            if let (Some(a), Some(d)) = (active, crafts.drive.as_mut()) {
                for (amount, why, at, dir, k) in &hurts {
                    crate::drive::hurt_active(
                        d,
                        &mut zone,
                        a,
                        eye,
                        *amount,
                        why,
                        *at,
                        *dir,
                        k.as_deref().unwrap_or(""),
                    );
                }
            }
        }
        _ => {}
    }
}

/// Once a frame, after every system that reads the war and after the man on foot's frame: the war's thread handed
/// the player (with what he fired since the last frame), the listener at the camera, and the man on foot's hits on
/// the war; the answers to his earlier hits taken.
pub fn launch(cam: Single<&Transform, crate::MainCam>, war: Option<NonSendMut<WarHost>>, mut crafts: Crafts) {
    // (every craft's list of shots is emptied each frame, with the war or without it)
    let player = crafts.player_firing();
    let hits = crate::warfoot::take();
    let calls = crate::warfoot::take_calls();
    let Some(mut host) = war else { return };
    let h = &mut *host;
    if h.failed.is_some() {
        // (a war that stands still takes nothing more: its inbox would only grow)
        return;
    }
    let Some(w) = h.war.as_ref() else { return };
    w.set_player(player.clone());
    w.set_ear(cam.translation.as_dvec3().to_array());
    h.player = player;
    // the vehicles' rounds that met the war (tanks.rs's gunnery on the snapshot: armorgunnery.js `war.damage`,
    // `war.blast`), at the next step
    for c in calls {
        match c {
            crate::warfoot::Call::Damage(t, d, s) => {
                h.vehicle.0 += 1;
                w.damage(t, d, s);
            }
            crate::warfoot::Call::Blast(p, r, d, s) => {
                h.vehicle.1 += 1;
                w.blast(p, r, d, s);
            }
        }
    }
    // the man on foot's rounds that met the war (marine.js `warHit`)
    let snap = h.frame.as_ref().map(|f| f.now.clone());
    for hit in hits {
        h.foot.rounds_hit += 1;
        match hit.target {
            crate::warfoot::Target::Ground(id) => {
                let man = snap.as_ref().and_then(|s| s.marines.iter().find(|m| m.id == id));
                let machine = snap.as_ref().and_then(|s| s.machines.iter().find(|m| m.id == id));
                let (marine, side, name) = match (man, machine) {
                    (Some(m), _) => {
                        (true, m.side, if m.side == 1 { "A MARINE".into() } else { "A RUNAWAY SOLDIER".into() })
                    }
                    (None, Some(m)) => (false, m.side, m.kind.to_uppercase()),
                    _ => (false, 0, "IT".into()),
                };
                match (marine, side) {
                    (true, 1) => h.foot.men_ours += 1,
                    (true, _) => h.foot.men_theirs += 1,
                    _ => h.foot.machines += 1,
                }
                let answer = w.hit_ground_unit(id, &hit.round, hit.at, hit.dir);
                h.foot_wait.push(FootAnswer { answer, marine, side, name });
            }
            crate::warfoot::Target::War(t) => {
                h.foot.war_things += 1;
                w.foot_round_hit(t, &hit.round);
            }
        }
    }
    // the answers (a step later): the feed's line when he hits a man (marine.js's `say` for ours, a native line for
    // theirs), a kill counted
    let mut lines = Vec::new();
    h.foot_wait.retain(|a| match a.answer.try_take() {
        None => true,
        Some(None) => false,
        Some(Some(r)) => {
            let part = r.part.as_deref().map(|p| format!("  -  {}", part_name(p))).unwrap_or_default();
            let kia = r.kia == Some(true);
            if a.marine && a.side == 1 {
                lines.push((format!("CEASE FIRE!  -  YOU HIT {}{part}", a.name), "bad"));
            } else if a.marine {
                lines.push((format!("YOU HIT {}{part}{}", a.name, if kia { "  -  DOWN" } else { "" }), "good"));
            } else if r.pen == Some(false) {
                lines.push((format!("{}: NO PENETRATION", a.name), "warn"));
            }
            false
        }
    });
    for (l, k) in lines {
        if l.ends_with("DOWN") {
            h.foot.kills += 1;
        }
        h.say(l, k);
    }
}

/// A body part as the feed says it.
fn part_name(p: &str) -> &'static str {
    match p {
        "head" => "HEAD",
        "thorax" => "CHEST",
        "stomach" => "STOMACH",
        "armL" => "LEFT ARM",
        "armR" => "RIGHT ARM",
        "legL" => "LEFT LEG",
        "legR" => "RIGHT LEG",
        _ => "HIT",
    }
}

/// For the report beside a picture: the war's thread's counts and costs, the census, the feed's last lines.
pub fn summary(h: &mut WarHost) -> String {
    h.check_failed();
    let stat = |v: &[f32]| {
        let mut c = v.to_vec();
        c.sort_by(f32::total_cmp);
        let mean = if c.is_empty() { 0.0 } else { c.iter().sum::<f32>() / c.len() as f32 };
        let pct = |p: f32| if c.is_empty() { 0.0 } else { c[((c.len() - 1) as f32 * p) as usize] };
        (c.len(), mean, pct(0.99), c.last().copied().unwrap_or(0.0))
    };
    let (n, mean, p99, worst) = stat(&h.read);
    let st = h.war.as_ref().map(WarThread::stats).unwrap_or_default();
    let mut s = String::new();
    if let Some((msg, t)) = &h.failed {
        s.push_str(&format!(
            "war FAILED at {t:.1} s of war (the war stood still from then, the game went on): {msg}\n"
        ));
    }
    let Some(f) = h.frame.as_ref() else {
        s.push_str(&format!("war: seed {}: no snapshot (the war was never built)\n", h.seed));
        return s;
    };
    let snap = f.now.clone();
    s.push_str(&format!(
        "war: seed {}, {:.1} s of war ({} steps){}; on its own thread (ngc_sim::thread::WarThread, fixed steps of 1/60 s); ground table {:.0} ms on its own thread, the start waited {:.0} ms; build {:.0} ms, warp {:.0} ms\n\
         war step on its thread: {} steps, mean {:.3} ms, worst {:.3} ms; snapshot mean {:.3} ms, worst {:.3}; {} snapshots; the war ran slow {} times ({:.2} s of war)\n\
         war read on the main thread: {n} frames, mean {mean:.3} ms, p99 {p99:.3} ms, worst {worst:.3} ms\n\
         war player: {} {} at ({:.0}, {:.1}, {:.0}){}; hit by the war {} times; at most {} missiles at him, {} sites tracking him, {} units hunting him\n",
        h.seed,
        snap.time,
        snap.steps,
        snap.over.as_ref().map_or(String::new(), |(r, why)| format!(", over: {r} ({why})")),
        h.bake_ms,
        h.wait_ms,
        st.build_ms,
        st.warp_ms,
        st.steps,
        st.step_ms_mean,
        st.step_ms_max,
        st.snap_ms_mean,
        st.snap_ms_max,
        st.snapshots,
        st.slow,
        st.slow_s,
        h.player.kind,
        h.player.craft,
        h.player.pos[0],
        h.player.pos[1],
        h.player.pos[2],
        if h.player.landed { ", landed" } else { "" },
        h.hurt,
        h.threat_most.0,
        h.threat_most.1,
        h.threat_most.2,
    ));
    // the census (by side and type, from the snapshot: check::census reads the Sim)
    let mut census: std::collections::BTreeMap<String, usize> = Default::default();
    for u in &snap.units {
        if matches!(u.state, ngc_sim::UnitState::Dead) {
            continue;
        }
        *census.entry(format!("{}:{}", u.side, u.ty)).or_default() += 1;
    }
    let census: Vec<String> = census.iter().map(|(k, n)| format!("{k} {n}")).collect();
    s.push_str(&format!("war census (side:type, alive): {}\n", census.join(", ")));
    // appmodes1: the kill table (ngc-sim sim5: who lost what to what)
    s.push_str(&format!("war kills (losses by side and cause): {}\n", snap.kills.line()));
    // appmodes1: what the man on foot's rounds and the tanks' gunnery test against now (the war's own radii and the
    // carrier's island), and the rounds drawn on real rounds (only the tracers of a belt's mix)
    let mut radii: std::collections::BTreeMap<&str, (f64, f64)> = Default::default();
    for u in &snap.units {
        let k = match u.class {
            ngc_sim::UnitClass::Air => "aircraft",
            ngc_sim::UnitClass::Rotary => "helicopters",
            ngc_sim::UnitClass::Ship => "ships",
            _ => continue,
        };
        let e = radii.entry(k).or_insert((f64::INFINITY, 0.0));
        if u.r.is_finite() {
            *e = (e.0.min(u.r), e.1.max(u.r));
        }
    }
    let radii: Vec<String> = radii
        .iter()
        .map(|(k, (a, b))| if a.is_finite() { format!("{k} {a:.1}-{b:.1} m") } else { format!("{k} none (no u.r)") })
        .collect();
    let towers: Vec<String> = snap
        .ships
        .iter()
        .filter_map(|s| s.tower.map(|t| format!("{} [{:.1}, {:.1}, {:.1}]", s.unit.ty, t[0], t[1], t[2])))
        .collect();
    let balls = snap.rounds.iter().filter(|r| r.ball.is_some()).count();
    let tracers = snap.rounds.iter().filter(|r| r.ball.is_some() && r.tracer).count();
    s.push_str(&format!(
        "war hit tests on the snapshot (Snapshot::hit_test): units' own r: {}; carrier's island (tower): {}; rounds in flight with a ball {balls}, tracers among them {tracers} (only those drawn on real rounds)\n",
        radii.join(", "),
        if towers.is_empty() { "none".into() } else { towers.join(", ") }
    ));
    s.push_str(&format!(
        "war in the air and on the ground: {} rounds, {} missiles, {} ground rounds, {} Marines, {} machines\n",
        snap.rounds.len(),
        snap.sams.len(),
        snap.ground_rounds.len(),
        snap.marines.iter().filter(|m| m.alive).count(),
        snap.machines.iter().filter(|m| m.alive).count(),
    ));
    if h.player.kind == "foot" || h.foot.rounds_hit > 0 {
        let t = h.foot;
        s.push_str(&format!(
            "war and the man on foot: {} of his rounds hit (men: {} ours, {} theirs; {} machines; {} of the war's aircraft, guns, structures), {} killed by his hits; the war hit him {} times\n",
            t.rounds_hit, t.men_ours, t.men_theirs, t.machines, t.war_things, t.kills, t.hurt
        ));
    }
    if h.vehicle != (0, 0) {
        s.push_str(&format!(
            "war and the vehicles' guns: {} hits and {} blasts handed to the war\n",
            h.vehicle.0, h.vehicle.1
        ));
    }
    for n in h.notes.values() {
        s.push_str(n);
    }
    for (t, line, _) in h.feed.iter().rev().take(6).rev() {
        s.push_str(&format!("war feed {t:.0} s: {line}\n"));
    }
    s
}

/// With `--war-cam battle`: the warp's last steps (20 s) are fought with the ear at the fight found before them.
const BATTLE_LAST: u64 = 1200;

/// Where `--war-cam` keeps the free camera.
#[derive(Clone, Copy, Debug)]
pub enum WarCam {
    /// 60 m behind the TASK FORCE's line from the nearest ground fight (the camera, the point it looks at); None: no
    /// fight found (the carrier then)
    Battle(Option<(Vec3, Vec3)>),
    /// Off the ALBATROSS's starboard bow, moving with her.
    Carrier,
    /// Behind a strike Hornet in the air (its id once found), following it.
    Strike(Option<u64>),
}

#[derive(Resource)]
pub struct WarCamera(pub WarCam, Vec<(f64, Vec3)>, Option<Vec3>);

/// The nearest ground fight to `from`: a TASK FORCE Marine with an enemy (a machine or a RUNAWAY soldier) within
/// 250 m (else the closest such pair anywhere, within 1.5 km of each other); the camera 60 m behind him from the
/// enemy, 8 m over the ground, looking at the middle of the two. Also says what it found (for the report).
fn battle_spot(sim: &Snapshot, from: [f64; 3], back: f64, world: &World) -> (Option<(Vec3, Vec3)>, String) {
    let (spot, note) = battle_pair(sim, from);
    let Some((p, f)) = spot else { return (None, note) };
    let Some(ground) = world.get_resource::<crate::huey::Ground>() else { return (None, note) };
    let Ok(mut zone) = ground.0.lock() else { return (None, note) };
    let mid = [(p[0] + f[0]) * 0.5, 0.0, (p[2] + f[2]) * 0.5];
    let away = Vec2::new((p[0] - f[0]) as f32, (p[2] - f[2]) as f32).normalize_or(Vec2::X);
    let (cx, cz) = (p[0] + away.x as f64 * back, p[2] + away.y as f64 * back);
    let at =
        Vec3::new(cx as f32, (zone.exact(cx, cz).max(0.0) + if back < 20.0 { 2.5 } else { 8.0 }) as f32, cz as f32);
    let look = Vec3::new(mid[0] as f32, (zone.exact(mid[0], mid[2]).max(0.0) + 2.0) as f32, mid[2] as f32);
    let note = format!(
        "{}war cam battle: the camera at {:.0},{:.1},{:.0} looking at {:.0},{:.1},{:.0}\n",
        note, at.x, at.y, at.z, look.x, look.y, look.z
    );
    (Some((at, look)), note)
}

/// The Marine and the enemy of [`battle_spot`], and what was found.
fn battle_pair(sim: &Snapshot, from: [f64; 3]) -> (Option<([f64; 3], [f64; 3])>, String) {
    let foes: Vec<[f64; 3]> = sim
        .machines()
        .filter(|m| m.alive && m.side == 2)
        .map(|m| m.pos)
        .chain(sim.marines().filter(|m| m.alive && m.side == 2).map(|m| [m.body.x, m.body.y, m.body.z]))
        .collect();
    let d2 = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2);
    let ours: Vec<[f64; 3]> =
        sim.marines().filter(|m| m.alive && m.side == 1 && !m.evac).map(|m| [m.body.x, m.body.y, m.body.z]).collect();
    // (the Marine, his nearest enemy, their distance)
    let pairs: Vec<([f64; 3], [f64; 3], f64)> = ours
        .iter()
        .filter_map(|&p| {
            let f = foes.iter().copied().min_by(|a, b| d2(*a, p).total_cmp(&d2(*b, p)))?;
            Some((p, f, d2(f, p).sqrt()))
        })
        .collect();
    let near = pairs
        .iter()
        .filter(|(_, _, d)| *d < 250.0)
        .min_by(|a, b| d2(a.0, from).total_cmp(&d2(b.0, from)))
        .or_else(|| pairs.iter().filter(|(_, _, d)| *d < 1500.0).min_by(|a, b| a.2.total_cmp(&b.2)));
    let note = format!(
        "war cam battle: {} Marines (side 1) alive, {} enemies on the ground; {}\n",
        ours.len(),
        foes.len(),
        near.map_or("no Marine within 1.5 km of an enemy".to_string(), |(p, f, d)| format!(
            "the fight: a Marine at ({:.0}, {:.0}), his enemy {d:.0} m off at ({:.0}, {:.0})",
            p[0], p[2], f[0], f[2]
        ))
    );
    (near.map(|(p, f, _)| (*p, *f)), note)
}

/// Once a frame after the war's read: the free camera where `--war-cam` keeps it.
pub fn cam(
    war: Option<NonSend<WarHost>>,
    time: Res<Time>,
    mode: Option<ResMut<WarCamera>>,
    mut eye: Single<&mut Transform, crate::MainCam>,
) {
    let (Some(war), Some(mut mode)) = (war, mode) else { return };
    let Some(sim) = war.snap() else { return };
    let v = |a: [f64; 3]| Vec3::new(a[0] as f32, a[1] as f32, a[2] as f32);
    let mut put = |at: Vec3, look: Vec3| {
        let tf = Transform::from_translation(at).looking_at(look, Vec3::Y);
        if **eye != tf {
            **eye = tf;
        }
    };
    if let WarCam::Strike(id) = mode.0 {
        let flying = |a: &AirView| {
            a.kind == "strike"
                && !a.on_ground
                && !matches!(a.unit.state, ngc_sim::UnitState::Stowed | ngc_sim::UnitState::Dead)
        };
        let jet = id.and_then(|i| sim.aircraft().find(|a| a.unit.id == i && flying(a))).or_else(|| {
            // a new one: on its run (a target) first
            let mut c: Vec<_> = sim.aircraft().filter(|a| flying(a)).collect();
            c.sort_by_key(|a| u8::from(a.unit.target == ngc_war::war::Target::None));
            c.into_iter().next()
        });
        if let Some(a) = jet {
            mode.0 = WarCam::Strike(Some(a.unit.id));
            let p = v(war.place(&a.unit).0);
            let dir = v(a.unit.vel).normalize_or(Vec3::Z);
            put(p - dir * 40.0 + Vec3::Y * 7.0, p + dir * 60.0);
            return;
        }
    }
    if let WarCam::Battle(Some((at, look))) = mode.0 {
        // NATIVE: the camera turns to where the ground war's shots of the last 4 s came from (within 400 m of it),
        // smoothly; with none, to the fight found at the start
        let now = war.time();
        if let Some(ev) = war.events() {
            use ngc_sim::view::GroundEvent;
            for g in ev.ground {
                if g.name() == "shot"
                    && let Some(p) = g.at()
                {
                    let p = v(p) + Vec3::Y * 1.2;
                    if p.distance(at) < 400.0 {
                        mode.1.push((now, p));
                    }
                }
            }
        }
        mode.1.retain(|(t, _)| now - t < 4.0);
        let n = mode.1.len().min(400);
        let k = mode.1.len() - n;
        let target = if n > 0 { mode.1[k..].iter().map(|(_, p)| *p).sum::<Vec3>() / n as f32 } else { look };
        let cur = mode.2.unwrap_or(look);
        let next = cur + (target - cur) * (time.delta_secs() * 1.5).min(1.0);
        mode.2 = Some(next);
        put(at, next);
        return;
    }
    // the carrier (and what has no Hornet in the air or no fight): at the present time, as she is drawn
    let Some(d) = &sim.albatross else { return };
    let s = d.at(war.present);
    let p = Vec3::new(s.x as f32, s.y as f32, s.z as f32);
    let fwd = if d.speed > 1.0 {
        Vec3::new(s.vx as f32, 0.0, s.vz as f32).normalize_or(Vec3::Z)
    } else {
        Vec3::new((s.yaw as f32).sin(), 0.0, (s.yaw as f32).cos())
    };
    let right = Vec3::new(-fwd.z, 0.0, fwd.x);
    put(p + right * 150.0 + fwd * 60.0 + Vec3::Y * 30.0, p + Vec3::Y * 12.0);
}

/// The radar warning picture after the last step (units/defence/cm.js `RWR`: its threats, the LOCK, MISSILE LAUNCH
/// and LASER lamps), for the cockpits (huey.rs's APR-39 lamps, jet.rs's scope) and the chase view's cue; None without
/// the war.
static RWR: Mutex<Option<ngc_models_air::jetupdate::JetRwr>> = Mutex::new(None);

/// The war's radar warning picture as the HORNET's cockpit takes it (`st.rwr = RWR`).
pub fn jet_rwr() -> Option<ngc_models_air::jetupdate::JetRwr> {
    RWR.lock().ok()?.clone()
}

/// The war's radar warning lamps as the Huey's cockpit takes them (main.js `heliPanel`'s `rwr: RWR`).
pub fn rwr_lamps() -> Option<ngc_models_air::hueycockpit::RwrLamps> {
    let r = RWR.lock().ok()?;
    let r = r.as_ref()?;
    Some(ngc_models_air::hueycockpit::RwrLamps { locked: r.locked, launch: r.launch, laser: r.laser })
}

/// The snapshot's threats: the picture published, and the threats aimed at the player counted for the report.
fn publish_rwr(t: &ngc_sim::snap::Threats) -> (usize, usize, usize) {
    let threats = t
        .rwr_threats
        .iter()
        .map(|x| ngc_models_air::rwrscope::RwrThreat {
            kind: x.kind.clone(),
            brg: x.brg,
            lock: x.lock,
            locked: x.locked,
            firing: x.firing,
        })
        .collect();
    let pic =
        ngc_models_air::jetupdate::JetRwr { threats, locked: t.rwr.locked, launch: t.rwr.launch, laser: t.rwr.laser };
    if let Ok(mut g) = RWR.lock() {
        *g = Some(pic);
    }
    (t.missiles.len() + t.sams.len(), t.trackers.len(), t.hunters.len())
}

/// The chase view's radar warning words (cm.js `createRwrCue`: MISSILE LAUNCH flashing, LASER, LOCK, SEARCH; held
/// 1.5 s after the last threat), top left, while the player flies.
#[derive(Component)]
pub struct RwrCue {
    hold: f64,
}

/// Once a frame: the cue's words from the picture.
pub fn rwr_cue(
    war: Option<NonSend<WarHost>>,
    time: Res<Time>,
    mut cue: Query<(&mut RwrCue, &mut Text, &mut TextColor)>,
) {
    let Some(war) = war else { return };
    let Ok((mut c, mut text, mut colour)) = cue.single_mut() else { return };
    let t = time.elapsed_secs_f64();
    let pic = RWR.lock().ok().and_then(|g| g.clone());
    let flying = war.player.kind == "air" && war.player.alive;
    let busy = flying && pic.as_ref().is_some_and(|r| !r.threats.is_empty());
    if busy {
        c.hold = t + 1.5;
    }
    let (s, rgb) = match pic {
        Some(r) if flying && t < c.hold => {
            if r.launch {
                (if (t * 4.0) % 1.0 < 0.55 { "MISSILE LAUNCH" } else { "" }, (1.0, 0.29, 0.23))
            } else if r.laser {
                ("LASER", (0.5, 0.91, 1.0))
            } else if r.locked {
                ("LOCK", (1.0, 0.71, 0.23))
            } else if !r.threats.is_empty() {
                ("SEARCH", (0.6, 1.0, 0.6))
            } else {
                ("", (1.0, 1.0, 1.0))
            }
        }
        _ => ("", (1.0, 1.0, 1.0)),
    };
    if text.0 != s {
        text.0 = s.to_string();
    }
    let col = Color::srgb(rgb.0, rgb.1, rgb.2);
    if colour.0 != col {
        colour.0 = col;
    }
}

/// `NGC_WAR_DRAW=0`: the war stepped and not drawn (the A/B switch for what the drawing costs).
pub fn draw_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("NGC_WAR_DRAW").is_ok_and(|v| v == "0"))
}

/// A frame's cost kept for the report: the last 36,000 frames (ten minutes at 60 fps), not the whole session.
pub fn keep(v: &mut Vec<f32>, x: f32) {
    if v.len() >= 36_000 {
        v.drain(..12_000);
    }
    v.push(x);
}
