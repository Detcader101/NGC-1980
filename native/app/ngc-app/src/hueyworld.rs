//! The UH-1H as the game flies it, on the program's world: `ngc_air::hueygame::HueyGame` (main.js's `updateHeli` and
//! what it calls, golden-tested) driven by a [`HueyWorld`] made of what this program has. No engine types here, so that
//! the same code can be run headless (a scratch test on Linux drives it with scripted inputs).
//!
//! What the program has, and what the world answers from it:
//! - **The ground** is main.js's `terrainH` (`SimZone::exact`) or the sea: `groundY = max(terrainH, 0)`, water where
//!   `terrainH <= 0`. **The pads** are the zone's seventeen, each with its island's starting owner and name: a landing on
//!   a friendly one (HOME ISLAND, PELICAN) is serviced as the game does (`serviceAt`, `service`: refuel from the fleet's
//!   stores `G.res`, 250 at the start, repair, rearm the rockets, the bombs and the M130).
//! - **Messages** (`say`, `feed`) go to the HUD's message line; **sounds** are handed to sound.rs; **the cockpit's switch
//!   presses** to the cockpit model; the wreck's **explosion** and the rockets' **flash** to the effects (fxdraw.rs).
//! - **The rotor wash**: fxdraw.rs's `step` stays its one caller (it reads the flight model's state after this frame).
//!   This world only notes whether the game asked for it; the program then hides a wash the game did not ask for.
//! - **A loss**: after the crew timer (`Z.deadT`, 2.4 s) the game calls `autoNext`; here that is main.js's
//!   `toHeli`: a new Huey on the home pad.
//!
//! What it does not have answers "none" or does nothing: the war (no islands to advise about, no battleship, no
//! enemy fire, the door gun's rounds, the rockets and the bombs are counted and go nowhere), moving ships (the
//! ALBATROSS stands still and is a deck to land on: `State::deck`), the 2D cave and its holes, the dropship, the ship's helm, the crew's
//! AI (`heliHome`, `heliAI`), the airlift (sling, winch, troops), the rescue and logistics, the score's display, the
//! crew's voices, the brass (`fx.casing`: not drawn by the program), the pointer lock, the big map, the head look.

use crate::jetworld::Deck;
use ngc_air::SurfVel;
use ngc_air::cmdisp::{CmKind, DropCm};
use ngc_air::craft::Avatar;
use ngc_air::heli::HeliCtl;
use ngc_air::huey::HueySim;
use ngc_air::hueygame::{AiCtl, HueyGame, HueyInput, HueyWorld, Island, Pad, Sfx, Spot, operate_switch_route};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_ground::root::damage::HeliDamage;
use ngc_ground::wheeled::vehiclefm::{Rnd, seeded_rnd};
use ngc_war::SimZone;
use std::cell::RefCell;

/// The program's start heading on the home pad (main.js `spawnSpot()` gives 0; the program has always started her at
/// 0.6 rad, which its chase camera and pictures are set up for).
pub const SPAWN_YAW: f64 = 0.6;
/// main.js `G.res` at the start: the fleet's fuel stores.
pub const RES_START: f64 = 250.0;
/// main.js `toHeli`'s message without a carrier.
pub const NEW_CREW: &str = "NEW CREW  -  A NEW HUEY ON THE HOME PAD";

/// What the world was asked to do in a frame (and by the keys between frames), for the program to carry out.
#[derive(Default)]
pub struct Out {
    /// the last `say(text, seconds)`
    pub said: Option<(String, f64)>,
    /// `feed(text, kind)`
    pub feed: Vec<(String, String)>,
    pub sounds: Vec<Sfx>,
    /// `cockpit.press(id)`
    pub presses: Vec<String>,
    /// `fx.flash(x, y, z, s)`
    pub flashes: Vec<(Vector3, f64)>,
    /// the Huey lost here: `fx.explode(.., 2.4, { fire: 45, debris: 16, color: 0x55613d, oil: true })`
    pub explode: Option<Vector3>,
    /// the game asked for the rotor wash this frame
    pub washed: bool,
    /// the crew timer ran out after a loss (`autoNext`)
    pub auto_next: bool,
}

/// Counts for the report: what the game did that the program does not show otherwise.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub rounds: u32,
    pub rockets: u32,
    pub bombs: u32,
    pub flares: u32,
    pub chaff: u32,
    pub score: f64,
    pub losses: u32,
}

/// The world's own state between frames.
pub struct State {
    /// main.js's `Math.random` (the damage model draws from the same stream)
    rnd: Rnd,
    /// `G.res`
    pub res: f64,
    /// `params.has('cold')`
    pub cold: bool,
    /// the program's view: true from the pilot's seat (main.js `cockpitCam`)
    pub cockpit_cam: bool,
    /// the camera's place (`zCam.position`)
    pub cam: Vector3,
    /// `performance.now()` (ms): the host's clock
    pub now_ms: f64,
    pads: Vec<Pad>,
    spot: Spot,
    /// The ALBATROSS as a deck to land on (jetworld.rs: the ship standing still where carrier.rs put her), when
    /// she is in the world.
    pub deck: Option<Deck>,
    /// How many times faster than the engine's real fuel flow the tank empties. The JS game sets 25 (heli.js
    /// `FUEL_ACCEL`: "~6 min hover / ~10 min cruise; physical flow is unchanged"): a game of fuel runs. The program
    /// flies it at 1, the physical flow (about two and a half hours in the hover), unless `--arcade-fuel`: a
    /// departure from the JS for the sim (findings/native.md, "The Huey burns fuel at the real rate").
    pub fuel_accel: f64,
    pub tally: Tally,
    pub out: Out,
    /// What she fired and dropped since the war last took it (war.rs hands it to `Player::fired`; at most 512 kept
    /// when nobody takes it)
    pub shots: Vec<ngc_sim::PlayerShot>,
}

/// The world for one call into the game: the zone (locked by the caller for the frame), the frame's input, the state.
pub struct World<'a> {
    zone: RefCell<&'a mut SimZone>,
    input: HueyInput,
    st: &'a mut State,
}

impl World<'_> {
    fn h(&self, x: f64, z: f64) -> f64 {
        self.zone.borrow_mut().exact(x, z)
    }
    /// A shot of hers for the war (war.rs takes them each frame).
    fn shot(&mut self, s: ngc_sim::PlayerShot) {
        if self.st.shots.len() < 512 {
            self.st.shots.push(s);
        }
    }
}

impl HueyWorld for World<'_> {
    fn input(&self) -> HueyInput {
        self.input.clone()
    }
    fn random(&mut self) -> f64 {
        (self.st.rnd.borrow_mut())()
    }
    fn now(&self) -> f64 {
        self.st.now_ms
    }

    // the ground and the sea: main.js `groundY` / `waterAt` on `terrainH`, with the carrier's deck as ground
    // (`Math.max(terrainH, 0, war.deckY)`; `isWater && !(war.deckY > -1e8)`)
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        let g = m::max(self.h(x, z), 0.0);
        self.st.deck.as_ref().map_or(g, |d| m::max(g, d.deck_y(x, z)))
    }
    fn water_at(&self, x: f64, z: f64) -> bool {
        self.h(x, z) <= 0.0 && !self.st.deck.as_ref().is_some_and(|d| d.deck_y(x, z) > -1e8)
    }
    /// the one ship there is: the ALBATROSS, standing still
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        self.st.deck.as_ref().and_then(|d| d.surf_vel(x, z))
    }
    fn carrier_at(&self, x: f64, z: f64) -> bool {
        self.st.deck.as_ref().is_some_and(|d| d.ship_at(x, z))
    }
    fn pads(&self) -> Vec<Pad> {
        self.st.pads.clone()
    }
    /// no war: nothing for the advisor to send you to
    fn islands(&self) -> Vec<Island> {
        Vec::new()
    }
    fn battleship(&self) -> Option<(f64, f64)> {
        None
    }
    fn enemy_bship(&self) -> f64 {
        0.0
    }
    /// no caves' holes
    fn hole_of(&self, _x: f64, _z: f64) -> Option<f64> {
        None
    }
    fn enter_cave(&mut self, _x: f64, _z: f64) {}
    fn spawn_spot(&self) -> Spot {
        self.st.spot
    }
    fn param_cold(&self) -> bool {
        self.st.cold
    }

    fn res(&self) -> f64 {
        self.st.res
    }
    fn set_res(&mut self, v: f64) {
        self.st.res = v;
    }
    fn over(&self) -> bool {
        false
    }
    fn bench(&self) -> bool {
        false
    }
    fn bench_ai(&self) -> bool {
        false
    }
    fn playing(&self) -> bool {
        true
    }
    fn zarch(&self) -> bool {
        true
    }
    fn craft(&self) -> String {
        "heli".into()
    }
    fn cave_alive(&self) -> bool {
        false
    }

    fn say(&mut self, text: &str, secs: f64) {
        self.st.out.said = Some((text.to_string(), secs));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.st.out.feed.push((text.to_string(), kind.to_string()));
    }
    /// every cue is queued for sound.rs; audio.js's hit cue exists (answers true)
    fn sfx(&mut self, s: Sfx) -> bool {
        self.st.out.sounds.push(s);
        true
    }
    fn has_huey_sound(&self) -> bool {
        true
    }
    /// the crew's voices are not in the program
    fn voice(&mut self, _kind: &str) {}

    fn fire_bullet(&mut self, p: Vector3, v: Vector3) {
        self.st.tally.rounds += 1;
        self.shot(ngc_sim::PlayerShot::Bullet { p: [p.x, p.y, p.z], v: [v.x, v.y, v.z] });
    }
    fn fire_rocket(&mut self, p: Vector3, v: Vector3) {
        self.st.tally.rockets += 1;
        self.shot(ngc_sim::PlayerShot::Rocket { p: [p.x, p.y, p.z], v: [v.x, v.y, v.z] });
    }
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) {
        self.st.tally.bombs += 1;
        self.shot(ngc_sim::PlayerShot::Bomb { p: [p.x, p.y, p.z], v: [v.x, v.y, v.z] });
    }
    fn flash(&mut self, p: Vector3, s: f64) {
        self.st.out.flashes.push((p, s));
    }
    /// the brass is not drawn by the program (fxdraw.rs: debris and brass not drawn yet)
    fn has_casing(&self) -> bool {
        false
    }
    fn casing(&mut self, _a: [f64; 6]) {}
    fn explode_huey(&mut self, p: Vector3) {
        self.st.out.explode = Some(p);
    }
    fn drop_cm(&mut self, d: DropCm) {
        let (p, v) = ([d.p.x, d.p.y, d.p.z], [d.v.x, d.v.y, d.v.z]);
        match d.kind {
            CmKind::Flare => {
                self.st.tally.flares += 1;
                self.shot(ngc_sim::PlayerShot::Flare { p, v });
            }
            CmKind::Chaff => {
                self.st.tally.chaff += 1;
                self.shot(ngc_sim::PlayerShot::Chaff { p, v });
            }
        }
    }
    /// fxdraw.rs's `step` makes the wash from the flight model's state after this frame
    fn rotor_wash(&mut self, _x: f64, _z: f64, _agl: f64, _rpm: f64, _thrust: f64, _dt: f64) {
        self.st.out.washed = true;
    }

    // no dropship, no helm, no crew AI, no airlift
    fn drop_controlling(&self) -> bool {
        false
    }
    fn drop_active(&self) -> bool {
        false
    }
    fn drop_flying(&self) -> bool {
        false
    }
    fn drop_engine_level(&self) -> f64 {
        0.0
    }
    fn drop_update(&mut self, _dt: f64, _ctl: &HeliCtl, _h: &HueySim) {}
    fn helm_active(&self) -> bool {
        false
    }
    fn helm_update(&mut self, _dt: f64, _ctl: &HeliCtl, _up: bool, _down: bool) {}
    fn heli_ai_phase(&self) -> String {
        "off".into()
    }
    fn heli_ai_dest(&self) -> Option<String> {
        None
    }
    fn heli_ai_step(&mut self, _h: &HueySim, _dt: f64) -> Option<AiCtl> {
        None
    }
    fn heli_ai_off(&mut self) {}
    fn airlift_mass(&self) -> f64 {
        0.0
    }
    fn airlift_ext(&self) -> bool {
        false
    }
    fn airlift_force(&self, _h: f64, _hs: &HueySim, _fw: &mut Vector3, _tw: &mut Vector3) {}
    fn airlift_update(&mut self, _dt: f64, _piloted: bool, _ctl: &HeliCtl, _alive: bool) {}
    fn airlift_lost(&mut self) {}

    // main.js's other hooks
    fn update_rescue(&mut self, _dt: f64, _landed: bool, _in_cave: bool) {}
    fn cancel_rescue(&mut self) {}
    /// no logistics in the program: said so (the game's hint names L when the engine is dead)
    fn call_logistics(&mut self) {
        self.say("NO LOGISTICS IN THIS PROGRAM YET  -  BACKSPACE: A NEW HUEY ON THE PAD", 2.0);
    }
    fn auto_next(&mut self) {
        self.st.out.auto_next = true;
    }
    fn on_unit_lost(&mut self, _id: &str, _why: &str, _mine: bool) {
        self.st.tally.losses += 1;
    }
    fn add_score(&mut self, n: f64) {
        self.st.tally.score += n;
    }
    fn heli_home(&mut self) {}
    fn hurt_active(&mut self, _amount: f64, _why: &str) {}
    /// the model is always drawn (main.js hides it only when stowed or in the cave)
    fn show_heli(&mut self) {}

    fn cockpit_press(&mut self, id: &str) {
        self.st.out.presses.push(id.to_string());
    }
    fn cockpit_visible(&self) -> bool {
        self.st.cockpit_cam
    }
    fn cockpit_cam(&self) -> bool {
        self.st.cockpit_cam
    }
    fn set_cockpit_cam(&mut self, v: bool) {
        self.st.cockpit_cam = v;
    }
    /// the program's outside view follows her
    fn chase_cam(&self) -> bool {
        true
    }
    fn pointer_locked(&self) -> bool {
        false
    }
    fn exit_pointer_lock(&mut self) {}
    fn head_reset(&mut self) {}
    fn big_map(&self) -> bool {
        false
    }
    fn close_big_map(&mut self) {}
    fn cam_pos(&self) -> Vector3 {
        self.st.cam
    }
    fn active_is_air(&self) -> bool {
        false
    }
}

/// A key between frames (main.js's keydown handler for the Huey).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// H: `doSwitch('sas')`
    Sas,
    /// the FORCE TRIM switch: `doSwitch('trim')` (the HOTAS 4's flaps slot in the JS)
    TrimSwitch,
    /// backtick: `doSwitch('sight')`
    Sight,
    /// The program's own, beside the toggle: the sight swung down (deployed), or up (stowed); `doSwitch('sight')`
    /// only when it is not there already (a press that changes nothing says where it is)
    SightDown,
    SightUp,
    /// the reticle lamp: `doSwitch('sightLamp')` (a toggle), and on / off only when it differs
    LampToggle,
    LampOn,
    LampOff,
    /// the reticle's brilliance: up a quarter (`doSwitch('sightBril')` below full; at full it stays), down a quarter
    /// (the knob turned back: the JS has only `brighter`, which wraps from full to a quarter)
    BrilUp,
    BrilDown,
    /// I: `doSwitch('engine')` (cut the fuel, or the quick start)
    Engine,
    /// O: `doSwitch('fire')` (the extinguisher)
    Fire,
    /// U: `doSwitch('hyd')`
    Hyd,
    /// L: `doSwitch('radio')` (logistics)
    Radio,
    /// N: `doSwitch('light')`
    Light,
    /// Insert / Semicolon, Delete / Quote: `cmH.press('flare' | 'chaff')`
    Flare,
    Chaff,
}

/// The helicopter and its world.
pub struct HueyHost {
    pub game: HueyGame,
    /// `Z.pos`, `vel`, `landed`, `facing`
    pub z: Avatar,
    pub st: State,
    /// seconds since the start
    pub clock: f64,
}

/// Whether the flight models fly with their validated native tunes (`NGC_FM=js`: as the JS computes them).
pub fn native_fm() -> bool {
    static N: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *N.get_or_init(|| !std::env::var("NGC_FM").is_ok_and(|v| v == "js"))
}

/// The autorotation fit of findings native-heli-edge.md is on (the default; `NGC_HUEY_AUTO=js` turns it off).
fn huey_auto_fit() -> bool {
    static N: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *N.get_or_init(|| !std::env::var("NGC_HUEY_AUTO").is_ok_and(|v| v == "js"))
}

/// The UH-1H's hover damping (findings native-heli-edge.md: the port's roll damping is about twice what Heffley's
/// derivatives for the aircraft give; two options lie inside 30 % of them): 0 the source's, 1 EDGE, 2 HEFFLEY.
/// **The source's is the default until Jay Jay's hands have chosen**; `NGC_HUEY_DAMP=edge|heffley` starts with
/// another, and the test menu's three entries change it in flight.
static HOVER_DAMP: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(u8::MAX);

fn hover_damping() -> ngc_air::huey::HoverDamping {
    use std::sync::atomic::Ordering::Relaxed;
    let mut v = HOVER_DAMP.load(Relaxed);
    if v == u8::MAX {
        v = match std::env::var("NGC_HUEY_DAMP").as_deref() {
            Ok("edge") => 1,
            Ok("heffley") => 2,
            _ => 0,
        };
        HOVER_DAMP.store(v, Relaxed);
    }
    match v {
        1 => ngc_air::huey::HoverDamping::Edge,
        2 => ngc_air::huey::HoverDamping::Heffley,
        _ => ngc_air::huey::HoverDamping::Source,
    }
}

/// The test menu's entries for the helicopter's handling options (main.rs adds them): each sets the hover damping and
/// says so on the helicopter's message line.
pub fn entries(app: &mut bevy::prelude::App) {
    fn set(world: &mut bevy::prelude::World, v: u8, name: &str) {
        HOVER_DAMP.store(v, std::sync::atomic::Ordering::Relaxed);
        if let Some(mut h) = world.get_non_send_mut::<HueyHost>() {
            h.st.out.said = Some((format!("HOVER DAMPING: {name}"), 3.0));
        }
    }
    crate::testui::entry(
        app,
        "uh-1h handling",
        "hover damping: SOURCE (as the JS game flies her: the stiffest)",
        |w| set(w, 0, "SOURCE"),
    );
    crate::testui::entry(
        app,
        "uh-1h handling",
        "hover damping: EDGE (the least change inside 30 % of the flight data)",
        |w| set(w, 1, "EDGE"),
    );
    crate::testui::entry(
        app,
        "uh-1h handling",
        "hover damping: HEFFLEY (the flight data's own figures: the loosest)",
        |w| set(w, 2, "HEFFLEY"),
    );
}

/// The corrected flight assist is on (the default; `NGC_HUEY_ASSIST=js` keeps the source's slip term).
fn huey_assist_native() -> bool {
    static N: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *N.get_or_init(|| !std::env::var("NGC_HUEY_ASSIST").is_ok_and(|v| v == "js"))
}

impl HueyHost {
    /// The helicopter on the home pad: hot at flight idle with the throttle rolling on, or cold and dark.
    pub fn new(zone: &mut SimZone, cold: bool, seed: u32) -> HueyHost {
        let rnd = seeded_rnd(seed);
        let pads = zone
            .pads
            .iter()
            .map(|p| {
                let isl = &ngc_world::ISLANDS[p.isl];
                Pad { x: p.x, z: p.z, r: p.r, owner: isl.owner as i32, name: isl.name.to_string() }
            })
            .collect();
        let home = zone.pads[0];
        let spot = Spot { x: home.x, y: m::max(zone.exact(home.x, home.z), 0.0), z: home.z, yaw: SPAWN_YAW };
        let mut host = HueyHost {
            game: {
                let mut g = HueyGame::new(HeliDamage::new(rnd.clone()), true);
                g.scale = crate::scale::rounds();
                g
            },
            z: Avatar::default(),
            st: State {
                rnd,
                res: RES_START,
                cold,
                cockpit_cam: false,
                cam: Vector3::new(0.0, 0.0, 0.0),
                now_ms: 0.0,
                pads,
                spot,
                deck: None,
                fuel_accel: 1.0,
                tally: Tally::default(),
                out: Out::default(),
                shots: Vec::new(),
            },
            clock: 0.0,
        };
        host.reset(zone);
        host
    }

    /// For a check (`--deck`): a fresh helicopter on the ALBATROSS's flight deck, port side abaft the island, her
    /// nose along the ship. False when there is no ship.
    pub fn put_on_deck(&mut self, zone: &mut SimZone) -> bool {
        let Some(d) = &self.st.deck else { return false };
        let [x, z] = d.to_world(-6.0, 25.0);
        let y = d.deck_y(x, z);
        if y < -1e8 {
            return false;
        }
        self.st.spot = Spot { x, y, z, yaw: d.yaw };
        self.reset(zone);
        true
    }

    /// The game and its world for one call, borrowed apart.
    fn split<'a>(
        &'a mut self,
        zone: &'a mut SimZone,
        input: HueyInput,
    ) -> (&'a mut HueyGame, &'a mut Avatar, World<'a>) {
        let w = World { zone: RefCell::new(zone), input, st: &mut self.st };
        (&mut self.game, &mut self.z, w)
    }

    /// main.js `toHeli`'s helicopter: `G.fuel = 100; G.cargo = 0; D.reset(); G.rockets = ROCKETS_MAX; G.bombs =
    /// BOMBS_MAX; cmH.reset(); resetZarch(true)`: a fresh helicopter on the home pad (the fleet's stores stay).
    pub fn reset(&mut self, zone: &mut SimZone) {
        let g = &mut self.game;
        g.g.heli_stowed = false;
        g.g.fuel = 100.0;
        g.g.cargo = 0.0;
        g.d.reset();
        g.g.rockets = ngc_air::hueygame::ROCKETS_MAX;
        g.g.bombs = ngc_air::hueygame::BOMBS_MAX;
        g.cm.reset();
        let (game, z, mut w) = self.split(zone, HueyInput::default());
        game.reset_zarch(&mut w, true, None, z);
    }

    /// A key between frames.
    pub fn key(&mut self, zone: &mut SimZone, k: Key) {
        let (game, _, mut w) = self.split(zone, HueyInput::default());
        match k {
            Key::Sas => game.do_switch(&mut w, "sas"),
            Key::TrimSwitch => game.do_switch(&mut w, "trim"),
            Key::Sight => game.do_switch(&mut w, "sight"),
            Key::Engine => game.do_switch(&mut w, "engine"),
            Key::Fire => game.do_switch(&mut w, "fire"),
            Key::Hyd => game.do_switch(&mut w, "hyd"),
            Key::Radio => game.do_switch(&mut w, "radio"),
            Key::Light => game.do_switch(&mut w, "light"),
            Key::SightDown
            | Key::SightUp
            | Key::LampOn
            | Key::LampOff
            | Key::LampToggle
            | Key::BrilUp
            | Key::BrilDown => {
                let Some(s) = &game.sight else { return };
                let (down, lamp, bril) = (s.deployed, s.lamp, s.bril);
                match k {
                    Key::SightDown if !down => game.do_switch(&mut w, "sight"),
                    Key::SightUp if down => game.do_switch(&mut w, "sight"),
                    Key::SightDown | Key::SightUp => w.say(
                        if down { "ARMAMENT SIGHT  -  DOWN ALREADY" } else { "ARMAMENT SIGHT  -  STOWED ALREADY" },
                        1.0,
                    ),
                    Key::LampToggle => game.do_switch(&mut w, "sightLamp"),
                    Key::LampOn | Key::LampOff if lamp != (k == Key::LampOn) => game.do_switch(&mut w, "sightLamp"),
                    Key::BrilUp if bril < 0.99 => game.do_switch(&mut w, "sightBril"),
                    Key::BrilDown if bril > 0.26 => {
                        // the knob back a quarter: what do_switch says and sounds for a turn, without its wrap
                        w.cockpit_press("sightBril");
                        w.sfx(Sfx::Ui);
                        let b = game.sight.as_mut().map_or(1.0, |s| {
                            s.bril = m::max(0.25, s.bril - 0.25);
                            s.bril
                        });
                        w.say(&format!("SIGHT RETICLE {}%", m::round(b * 100.0)), 1.0);
                    }
                    _ => {}
                }
            }
            Key::Flare | Key::Chaff => {
                // `if (cmk && G.mode === 'zarch' && Z.alive && !drop.controlling && !helm.active) cmH.press(cmk)`,
                // with cm.js's "OUT" blip
                if !game.z.alive {
                    return;
                }
                let kind = if k == Key::Flare { CmKind::Flare } else { CmKind::Chaff };
                let empty = game.cm.armed && (if kind == CmKind::Flare { game.cm.flare } else { game.cm.chaff }) <= 0.0;
                game.cm.press(kind, &mut |t, s| w.say(t, s));
                if empty {
                    w.sfx(Sfx::Blip(300.0, 200.0, 0.12, "square", 0.04));
                }
            }
        }
    }

    /// A click on a cockpit switch: main.js `operateSwitch(id)`, routed to the Huey (`doSwitch(id)`).
    pub fn switch(&mut self, zone: &mut SimZone, id: &str) {
        let (game, _, mut w) = self.split(zone, HueyInput::default());
        let route = operate_switch_route(false, "heli", false, false);
        game.operate_switch(&mut w, id, route);
    }

    /// One frame: `heliC.update` = `updateHeli(dt, inp, true)`; then, after a loss and the crew timer, a new Huey.
    pub fn frame(&mut self, zone: &mut SimZone, input: HueyInput, dt: f64) {
        self.clock += dt;
        self.st.now_ms = self.clock * 1000.0;
        let (before, accel) = (self.game.g.fuel, self.st.fuel_accel);
        // She flies in real air (the validation against TM 55-1520-210-10 and the flight-test reports: findings
        // native-fm-audit.md, 66 of 76 published rows against the source's 49): the engine's power and the rotor's
        // thrust fall with height, fast cruise takes its real torque, the fuel flows as the T53 burns it. The JS
        // flies at sea level everywhere with full power; `NGC_FM=js` in the environment is that.
        if native_fm() {
            let alt = self.game.h.pos.y.max(0.0);
            let tune = ngc_air::huey::Tune::native(ngc_air::huey::Air::standard(alt, 0.0));
            // Since 2026-11-23 (findings native-heli-edge.md): her autorotation fitted to the operator's manual's chart
            // (within 5 % from 50 to 80 kt; `NGC_HUEY_AUTO=js` keeps the earlier glide), and the flight assist's
            // slip term with its sign corrected: it centres the ball and follows a turn, where the source's turns
            // the nose away from a sideslip (33 degrees of skid in a 16 degree bank; `NGC_HUEY_ASSIST=js` is that).
            let tune = tune.hover_damping(hover_damping());
            self.game.h.tune = if huey_auto_fit() { tune.autorotation_fit() } else { tune };
            if huey_assist_native() {
                self.game.hi.assist_tune = ngc_air::heli::AssistTune::NATIVE;
            }
        }
        let (game, z, mut w) = self.split(zone, input);
        game.update_heli(&mut w, dt, true, z);
        // what the game took out of the tank this frame (its accelerated burn, and a leak) is taken at the
        // program's rate instead; a frame in which the pad filled her is left alone
        let burned = before - game.g.fuel;
        if burned > 0.0 {
            game.g.fuel = before - burned * accel / ngc_air::helisys::heli_k::FUEL_ACCEL;
        }
        if std::mem::take(&mut self.st.out.auto_next) {
            self.reset(zone);
            self.st.out.said = Some((NEW_CREW.to_string(), 2.5));
        }
    }

    /// main.js `hurtPlayer(amount, why)` with the player in the helicopter: `hurtHeli(amount, why)` (the war's hits on
    /// him: war.rs).
    pub fn hurt(&mut self, zone: &mut SimZone, amount: f64, why: &str) {
        let (game, _, mut w) = self.split(zone, HueyInput::default());
        game.hurt_heli(&mut w, amount, why, None);
    }

    /// main.js `padHint()`'s first line: what the pad is doing for her (the rest of it is the war's).
    pub fn pad_hint(&self) -> String {
        let g = &self.game;
        let Some(svc) = &g.z.svc else { return String::new() };
        if self.st.res < 1.0 && g.g.fuel < 98.0 {
            "FUEL STORES EMPTY  -  TAKE FUEL ISLANDS OR LOOT ENEMY CAVES".into()
        } else if g.g.fuel < 97.0
            || g.d.damaged()
            || g.g.rockets < ngc_air::hueygame::ROCKETS_MAX
            || g.g.bombs < ngc_air::hueygame::BOMBS_MAX
        {
            format!("{}  -  REFUELLING, REPAIRING, REARMING", svc.name)
        } else {
            format!("{}  -  READY", svc.name)
        }
    }
}

impl HueyHost {
    /// For the test menu: a fresh helicopter on the ground at `x`, `z` facing `yaw` (the home pad's, the air base's);
    /// `None`: the home pad again.
    pub fn put_at(&mut self, zone: &mut SimZone, at: Option<(f64, f64, f64)>) {
        let home = zone.pads[0];
        let (x, z, yaw) = at.unwrap_or((home.x, home.z, SPAWN_YAW));
        self.st.spot = Spot { x, y: m::max(zone.exact(x, z), 0.0), z, yaw };
        self.reset(zone);
    }
}
