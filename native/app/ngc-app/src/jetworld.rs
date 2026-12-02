//! The F/A-18A as the game flies it, on the program's world: `ngc_air::craftjet::JetCraft` (craft.js's HORNET:
//! launch, park, hand-over) over `ngc_air::jetplay::JetPlay` (jetplay.js: the catapult, the flight, the trap, the
//! weapons), golden-tested, driven by a [`World`] made of what this program has. No engine types here, so that the
//! same code can be run headless (a scratch test on Linux drives it with scripted inputs).
//!
//! What the program has, and what the world answers from it:
//! - **The ground** is main.js's `jetGroundY`: `max(terrainH, 0, war.deckY)` with `terrainH` = `SimZone::exact`; the
//!   sea where `terrainH <= 0` and no deck is over it (`waterAt`).
//! - **The ALBATROSS standing still** ([`Deck`]): carrier.rs's model at its place and heading, `p.y` 0, no heave, pitch
//!   or roll, her speed 0. `war.deckY` is her `localDeck` with the lifts and the aircraft parked on them (ngc-naval's
//!   `deckWith`, from the model's own lifts and footprints), `war.shipAt` her reach (`halfW` 27.4, `L / 2 + 4`),
//!   `war.surfVel` zero velocity, no turn rate, `env.carrier()` her place with `deck` = `CARRIER.DECK` 8 and `deckAt`
//!   the same flat 8 m (war.js `deckAt` with no attitude). `ctx.catClear()` is main.js's `laneClear(c, c.yaw) > 320`
//!   on the zone's terrain. The platform layer (`GR.settle` / `GR.carry`) is platform.js's for a ship that does not
//!   move: a parked jet is attached to her and carried by nothing.
//! - **The fleet's stores** (`G.res`): the program shares them with the helicopter (the caller copies them in and out);
//!   `G.mat` 90 and `G.jets` 1 at the start (a command launch takes neither).
//! - **Messages** (`say`, `feed`) go to the HUD; **the effects** (`fx`) are handed to the program as the JS's numbers;
//!   **the view toggle** (the HOTAS view button) and **the way back to the helicopter** after a loss (`ctx.toHeli`)
//!   are flags the program reads.
//!
//! What it does not have answers "none" or does nothing: the war (no units for the radar or the RWR, no projectiles;
//! the gun's bursts, the AIM-9s, the bombs and the flares / chaff are counted and go nowhere), deck operations (no
//! `deckSpot`: the jet attaches to cat 1 itself, as the JS does without them; no `catBusy`, no `deckCancel`), the
//! carrier's helm (`turnIntoClear` asked, nothing turns), the helicopter on the deck (`heliOnDeck` false: the
//! program's Huey cannot land on her, hueyworld.rs), the advisor (`advise`), the commander's losses (`onUnitLost`),
//! the HOTAS toggle (J), the Betty's voice (counted), the selected island (none: no waypoint), the score (counted).
//! The wingman ([`JetCraftWorld::create_wingman`]: ngc-war's) is built only when she is left flying, which the program
//! never does (it leaves her only when she may be left: stopped on deck or held on the cat).

use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Env, KT};
use ngc_air::cmdisp::{CmKind, DropCm};
use ngc_air::craft::{Avatar, Craft, From, HostInfo};
use ngc_air::craftjet::{Carried, JetCraft, JetCraftWorld, LaunchStep, Park, PlatLoc};
use ngc_air::jetplay::{JetInput, JetPlay};
use ngc_air::pilot::{Contact, Pilot, PilotEnv, Ship};
use ngc_air::playkit::{PlayUnit, PlayWorld};
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_models_naval::albatross::{Albatross, Parked, fp_top, local_deck};
use ngc_war::SimZone;
use std::cell::RefCell;

/// ships.js `CARRIER.DECK`: the flight deck's height above her waterline.
pub const DECK: f64 = 8.0;
/// war.js `shipAt`: how far out the ALBATROSS reaches (`parts.halfW`: the lifts, the sponson) and her length.
const HALF_W: f64 = 27.4;
const L: f64 = 120.0;
/// war.js `COST.jet` is the craft's; main.js `G.mat` at the start.
pub const MAT_START: f64 = 90.0;

/// war.js `deckAt(c, x, z)` for a ship with no attitude: `dims.DECK + p.y`.
fn flat_deck(_x: f64, _z: f64) -> f64 {
    DECK
}

/// The ALBATROSS's motion when the war sails her (war.rs writes it once a frame from ngc-sim's ship; [`Deck::refresh`]
/// and carrier.rs read it). None: she stands where carrier.rs put her (no `--war`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShipMotion {
    /// her place (`u.p`) and heading
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    /// the sea's motion of the hull (ngc-naval `Att`): heave, pitch, roll and their rates
    pub heave: f64,
    pub pitch: f64,
    pub roll: f64,
    pub v_heave: f64,
    pub v_pitch: f64,
    pub v_roll: f64,
    /// her velocity (`u.v`) and turn rate (`u.w`)
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub w: f64,
    /// she is going down (war.js `deckY` skips a ship 4 s into her sinking; `surfVel` from the first frame)
    pub sinking: Option<f64>,
}
pub static SHIP_MOTION: std::sync::Mutex<Option<ShipMotion>> = std::sync::Mutex::new(None);
/// The war's ALBATROSS this frame, if the war sails her.
pub fn ship_motion() -> Option<ShipMotion> {
    SHIP_MOTION.lock().ok().and_then(|m| *m)
}
/// ngc-naval seamotion.rs `ship_point_y` / `ship_point_vy`: a point of the hull (ship frame) on the moving sea.
fn ship_point_y(s: &ShipMotion, lx: f64, ly: f64, lz: f64) -> f64 {
    let y1 = lx * m::sin(s.roll) + ly * m::cos(s.roll);
    s.y + s.heave + y1 * m::cos(s.pitch) - lz * m::sin(s.pitch)
}
fn ship_point_vy(s: &ShipMotion, lx: f64, ly: f64, lz: f64) -> f64 {
    let y1 = lx * m::sin(s.roll) + ly * m::cos(s.roll);
    let dy1 = (lx * m::cos(s.roll) - ly * m::sin(s.roll)) * s.v_roll;
    s.v_heave + dy1 * m::cos(s.pitch) - y1 * m::sin(s.pitch) * s.v_pitch - lz * m::cos(s.pitch) * s.v_pitch
}

/// One deck-edge lift as the deck reads it: its platform (ship frame), its side, its height now.
#[derive(Clone, Copy, Debug)]
struct LiftAt {
    x0: f64,
    x1: f64,
    z0: f64,
    z1: f64,
    sd: f64,
    y: f64,
}

/// The ALBATROSS as the jet's world reads her: standing still at `x`, `z`, heading `yaw` (war.js units: forward =
/// (-sin yaw, -cos yaw)), her waterline at y 0.
#[derive(Clone, Debug)]
pub struct Deck {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    lifts: Vec<LiftAt>,
    parked: Vec<Parked>,
    /// her motion on the sea when the war sails her (zero: standing still on a flat sea)
    motion: ShipMotion,
}

impl Deck {
    /// The ship as carrier.rs placed her (`at`: x, z, heading) with her model's lifts and parked aircraft.
    pub fn new(at: [f64; 3], ship: &Albatross) -> Deck {
        let mut d = Deck {
            x: at[0],
            z: at[1],
            yaw: at[2],
            lifts: Vec::new(),
            parked: ship.parked.clone(),
            motion: ShipMotion::default(),
        };
        d.refresh(ship);
        d
    }
    /// The lifts where the model's animation has them now, and her place and motion when the war sails her.
    pub fn refresh(&mut self, ship: &Albatross) {
        if let Some(m) = ship_motion() {
            (self.x, self.z, self.yaw, self.motion) = (m.x, m.z, m.yaw, m);
        }
        self.lifts = ship
            .lifts
            .iter()
            .map(|l| LiftAt { x0: l.e.x0, x1: l.e.x1, z0: l.e.z0, z1: l.e.z1, sd: l.sd, y: l.y })
            .collect();
    }
    /// platform.js `toLocal(u, x, z)`: (x starboard, z aft).
    pub fn to_local(&self, x: f64, z: f64) -> [f64; 2] {
        let (dx, dz) = (x - self.x, z - self.z);
        let (c, s) = (m::cos(self.yaw), m::sin(self.yaw));
        [dx * c - dz * s, dx * s + dz * c]
    }
    /// platform.js `toWorld(u, lx, lz)`.
    pub fn to_world(&self, lx: f64, lz: f64) -> [f64; 2] {
        let (c, s) = (m::cos(self.yaw), m::sin(self.yaw));
        [self.x + lx * c + lz * s, self.z - lx * s + lz * c]
    }
    /// ngc-naval albatross.rs `lift_at`: the lift there (0.3 m inboard of the platform too).
    fn lift_at(&self, lx: f64, lz: f64) -> Option<usize> {
        self.lifts.iter().position(|l| {
            let inx = if l.sd > 0.0 { lx > l.x0 - 0.3 && lx < l.x1 } else { lx > l.x0 && lx < l.x1 + 0.3 };
            inx && lz > l.z0 && lz < l.z1
        })
    }
    /// `parts.localDeck(lx, lz)` (`deckWith`): the deck with the lifts and the aircraft parked on them.
    fn local_deck(&self, lx: f64, lz: f64) -> f64 {
        let mut h = local_deck(lx, lz);
        if let Some(i) = self.lift_at(lx, lz)
            && self.lifts[i].y > h
        {
            h = self.lifts[i].y;
        }
        for p in &self.parked {
            let (dx, dz) = (lx - p.x, lz - p.z);
            if dx * dx + dz * dz > p.fp.r * p.fp.r {
                continue;
            }
            let t = fp_top(&p.fp, dx * p.c - dz * p.s, dx * p.s + dz * p.c);
            if t > -1e8 {
                let y = self.lifts.get(p.lift).map_or(0.0, |l| l.y) + p.offset + t;
                if y > h {
                    h = y;
                }
            }
        }
        h
    }
    /// war.js `deckY(x, z)`: her deck (or island) under (x, z), else -1e9.
    pub fn deck_y(&self, x: f64, z: f64) -> f64 {
        if (x - self.x).abs() > 70.0 || (z - self.z).abs() > 70.0 {
            return -1e9;
        }
        if self.motion.sinking.is_some_and(|k| k > 4.0) {
            return -1e9;
        }
        let [lx, lz] = self.to_local(x, z);
        let h = self.local_deck(lx, lz);
        // (on the moving sea: ngc-naval `Navy::deck_y`; standing still the motion is zero and this is `h`)
        if h < -1e8 { -1e9 } else { ship_point_y(&self.motion, lx, h, lz) }
    }
    /// war.js `shipAt(x, z) === war.carrier`.
    pub fn ship_at(&self, x: f64, z: f64) -> bool {
        if !((x - self.x).abs() < 70.0) || !((z - self.z).abs() < 70.0) {
            return false;
        }
        let [lx, lz] = self.to_local(x, z);
        lx.abs() < HALF_W && lz.abs() < L / 2.0 + 4.0
    }
    /// `env.carrier()`.
    pub fn carrier(&self) -> Carrier<'static> {
        Carrier {
            x: self.x,
            z: self.z,
            yaw: self.yaw,
            deck: DECK,
            deck_at: Some(&flat_deck),
            att: None,
            land_ang: None,
        }
    }
    /// war.js `surfVel(x, z)` over her (ngc-naval `Navy::surf_vel`): her velocity, turn and the sea's motion of the deck
    /// there; all zero while she stands still.
    pub fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        let mo = &self.motion;
        if !self.ship_at(x, z) || mo.sinking.is_some_and(|k| k != 0.0 && !k.is_nan()) {
            return None;
        }
        let [lx, lz] = self.to_local(x, z);
        let h = m::max(0.0, self.local_deck(lx, lz));
        let vy = mo.vy + ship_point_vy(mo, lx, h, lz);
        Some(SurfVel { vx: mo.vx, vy, vz: mo.vz, w: mo.w, cx: self.x, cz: self.z })
    }
    /// main.js `laneClear(c, yaw)`: open water ahead of her bow along `yaw` (m) before land comes up.
    pub fn lane_clear(&self, zone: &mut SimZone, yaw: f64) -> f64 {
        let max = 700.0;
        let (fx, fz) = (-m::sin(yaw), -m::cos(yaw));
        let (bx, bz) = (self.x - m::sin(self.yaw) * 66.0, self.z - m::cos(self.yaw) * 66.0);
        let mut d = 0.0;
        while d <= max {
            if zone.exact(bx + fx * d, bz + fz * d) > -1.0 {
                return d;
            }
            d += 15.0;
        }
        max + 1.0
    }
}

/// What the world was asked to do in a frame (and by the keys between frames), for the program to carry out.
#[derive(Default, Debug)]
pub struct Out {
    /// the last `say(text, seconds)`
    pub said: Option<(String, f64)>,
    /// `feed(text, kind)`
    pub feed: Vec<(String, String)>,
    /// `fx(kind, args)`: 'explode', 'flash', 'trail', 'add.spawn', 'mix.spawn' with the JS's numbers
    pub fx: Vec<(String, Vec<f64>)>,
    /// `ctx.toggleView()` (the HOTAS view button)
    pub toggle_view: bool,
    /// `ctx.toHeli(msg)`: the loss is over, back to the helicopter
    pub to_heli: Option<String>,
    /// `ctx.onEject()`
    pub ejected: bool,
    /// `sfx.betty(msg)`: the voice alerts called
    pub voices: Vec<String>,
    /// `turnIntoClear()` asked (she does not turn here)
    pub turn_asked: bool,
}

/// Counts for the report: what the game did that the program does not show otherwise.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    /// `war.fireJetGun` calls (each a burst of 5 rounds)
    pub bursts: u32,
    pub missiles: u32,
    pub bombs: u32,
    pub flares: u32,
    pub chaff: u32,
    pub score: f64,
    pub losses: u32,
}

/// The world's own state between frames.
pub struct State {
    /// main.js's `Math.random`
    rnd: Mulberry32,
    /// `G.res`, `G.mat`, `G.jets`, `G.jetDownT`
    pub res: f64,
    pub mat: f64,
    pub jets: f64,
    pub jet_down_t: f64,
    /// `performance.now()` (ms): the host's clock
    pub now_ms: f64,
    /// what `D.update` hands `JP.update` this frame
    pub input: JetInput,
    pub tally: Tally,
    pub out: Out,
    /// main.js `catBusy(D)` for the HORNET: the TOMCAT's line, '' when cat 1 is free of her (the program writes it
    /// before each frame and each hand-over: tomcat.rs, drive.rs)
    pub cat_busy: String,
    /// What she fired and dropped since the war last took it (war.rs hands it to `Player::fired`; at most 512 kept
    /// when nobody takes it)
    pub shots: Vec<ngc_sim::PlayerShot>,
}

impl State {
    /// A shot of hers for the war (war.rs takes them each frame).
    fn shot(&mut self, s: ngc_sim::PlayerShot) {
        if self.shots.len() < 512 {
            self.shots.push(s);
        }
    }
    pub fn new(seed: u32, res: f64) -> State {
        State {
            rnd: Mulberry32::new(seed),
            res,
            mat: MAT_START,
            jets: 1.0,
            jet_down_t: 0.0,
            now_ms: 0.0,
            input: JetInput::default(),
            tally: Tally::default(),
            out: Out::default(),
            cat_busy: String::new(),
            shots: Vec::new(),
        }
    }
}

/// The ground under everything: main.js `terrainH` on the zone, locked by the caller for the frame.
type Zone<'a, 'z> = &'a RefCell<&'z mut SimZone>;

/// The layer's world (jetplay.js's `ctx` and `war`).
pub struct Play<'a, 'z> {
    zone: Zone<'a, 'z>,
    deck: &'a Deck,
    pub st: &'a mut State,
}
/// The AI pilot's world (main.js `wingmanEnv`): the terrain and the carrier.
pub struct Ai<'a, 'z> {
    zone: Zone<'a, 'z>,
    deck: &'a Deck,
}
/// main.js's ctx for the HORNET craft, with both.
pub struct World<'a, 'z> {
    pub play: Play<'a, 'z>,
    ai: Ai<'a, 'z>,
}

impl<'a, 'z> World<'a, 'z> {
    pub fn new(zone: Zone<'a, 'z>, deck: &'a Deck, st: &'a mut State) -> World<'a, 'z> {
        World { play: Play { zone, deck, st }, ai: Ai { zone, deck } }
    }
}

fn terrain(zone: Zone, x: f64, z: f64) -> f64 {
    zone.borrow_mut().exact(x, z)
}
/// main.js `jetGroundY`.
fn ground_y(zone: Zone, deck: &Deck, x: f64, z: f64) -> f64 {
    m::max(m::max(terrain(zone, x, z), 0.0), deck.deck_y(x, z))
}
/// main.js `waterAt`.
fn water_at(zone: Zone, deck: &Deck, x: f64, z: f64) -> bool {
    terrain(zone, x, z) <= 0.0 && !(deck.deck_y(x, z) > -1e8)
}

impl PlayWorld for Play<'_, '_> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        ground_y(self.zone, self.deck, x, z)
    }
    fn water_at(&self, x: f64, z: f64) -> bool {
        water_at(self.zone, self.deck, x, z)
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        self.deck.surf_vel(x, z)
    }
    fn carrier(&self) -> Option<Carrier<'_>> {
        Some(self.deck.carrier())
    }
    fn on_carrier(&self, x: f64, z: f64) -> bool {
        self.deck.ship_at(x, z)
    }
    /// no war: nothing on the radar
    fn units(&self) -> &[PlayUnit] {
        &[]
    }
    fn rnd(&mut self) -> f64 {
        self.st.rnd.next_f64()
    }
    fn cat_clear(&mut self) -> bool {
        self.deck.lane_clear(&mut self.zone.borrow_mut(), self.deck.yaw) > 320.0
    }
    fn take_fuel(&mut self, units: f64) -> f64 {
        let t = m::max(0.0, m::min(units, self.st.res));
        self.st.res -= t;
        t
    }
    fn say(&mut self, text: &str, secs: f64) {
        self.st.out.said = Some((text.to_string(), secs));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.st.out.feed.push((text.to_string(), kind.to_string()));
    }
    fn fx(&mut self, kind: &str, args: &[f64]) {
        self.st.out.fx.push((kind.to_string(), args.to_vec()));
    }
    fn fire_missile(&mut self, p: Vector3, v: Vector3, tgt: Option<u64>) {
        self.st.tally.missiles += 1;
        self.st.shot(ngc_sim::PlayerShot::Missile { p: [p.x, p.y, p.z], v: [v.x, v.y, v.z], target: tgt });
    }
    /// counted, drawn as a tracer, and handed to the war (with `--war`: war.rs)
    fn fire_jet_gun(&mut self, p: Vector3, v: Vector3) {
        self.st.tally.bursts += 1;
        self.st.shot(ngc_sim::PlayerShot::JetGun { p: [p.x, p.y, p.z], v: [v.x, v.y, v.z] });
        // (approunds) on real rounds: drawn by shotsdraw.rs (one tracer in five) or by the war, not a spark
        if crate::scale::rounds().real() {
            return;
        }
        let spark = vec![p.x, p.y, p.z, v.x, v.y, v.z, 0.8, 0.9, 0.7, 1.0, 0.85, 0.5, 1.0, 9.0, 0.0, 0.0];
        self.st.out.fx.push(("add.spawn".into(), spark));
    }
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) -> u64 {
        self.st.tally.bombs += 1;
        self.st.shot(ngc_sim::PlayerShot::Bomb { p: [p.x, p.y, p.z], v: [v.x, v.y, v.z] });
        self.st.tally.bombs as u64
    }
    fn drop_cm(&mut self, d: DropCm) {
        let (p, v) = ([d.p.x, d.p.y, d.p.z], [d.v.x, d.v.y, d.v.z]);
        match d.kind {
            CmKind::Flare => {
                self.st.tally.flares += 1;
                self.st.shot(ngc_sim::PlayerShot::Flare { p, v });
            }
            CmKind::Chaff => {
                self.st.tally.chaff += 1;
                self.st.shot(ngc_sim::PlayerShot::Chaff { p, v });
            }
        }
    }
    fn add_score(&mut self, n: f64) {
        self.st.tally.score += n;
    }
    /// (the craft runs `D.lost` instead: this is never called through it)
    fn on_lost(&mut self, _why: &str, _ejected: bool) {}
    fn on_eject(&mut self) {
        self.st.out.ejected = true;
    }
    fn toggle_view(&mut self) {
        self.st.out.toggle_view = !self.st.out.toggle_view;
    }
    fn voice(&mut self, msg: &str, _every: f64) {
        self.st.out.voices.push(msg.to_string());
    }
}

impl PilotEnv for Ai<'_, '_> {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        let (zone, deck) = (self.zone, self.deck);
        let gy = |x: f64, z: f64| ground_y(zone, deck, x, z);
        let wa = |x: f64, z: f64| water_at(zone, deck, x, z);
        let sv = |x: f64, z: f64| deck.surf_vel(x, z);
        let car = || Some(deck.carrier());
        f(&Env { ground_y: &gy, water: Some(&wa), surf_vel: Some(&sv), carrier: Some(&car), mods: None })
    }
    fn has_terrain(&self) -> bool {
        true
    }
    fn terrain(&self, x: f64, z: f64) -> f64 {
        m::max(terrain(self.zone, x, z), 0.0)
    }
    /// no war: no contact ever named
    fn contact(&self, id: usize) -> Contact {
        Contact {
            id,
            p: Vector3::ZERO,
            v: Vector3::ZERO,
            air: false,
            dead: true,
            dying: false,
            gone: true,
            aam: false,
            tgt: None,
            type_name: None,
        }
    }
    fn carrier(&self) -> Option<Ship> {
        let d = self.deck;
        Some(Ship {
            x: d.x,
            z: d.z,
            yaw: d.yaw,
            deck: DECK,
            vx: Some(0.0),
            vz: Some(0.0),
            speed: Some(0.0),
            w: Some(0.0),
            land_ang: None,
        })
    }
}

impl JetCraftWorld for World<'_, '_> {
    fn play(&mut self) -> &mut dyn PlayWorld {
        &mut self.play
    }
    fn play_ref(&self) -> &dyn PlayWorld {
        &self.play
    }
    fn wing_worlds(&mut self) -> (&mut dyn PlayWorld, &mut dyn PilotEnv) {
        (&mut self.play, &mut self.ai)
    }
    fn jet_input(&self) -> JetInput {
        self.play.st.input.clone()
    }
    fn now(&self) -> f64 {
        self.play.st.now_ms
    }
    fn zarch(&self) -> bool {
        true
    }
    fn carrier_ok(&self) -> bool {
        true
    }
    fn jets(&mut self) -> &mut f64 {
        &mut self.play.st.jets
    }
    fn mat(&mut self) -> &mut f64 {
        &mut self.play.st.mat
    }
    fn jet_down_t(&mut self) -> &mut f64 {
        &mut self.play.st.jet_down_t
    }
    fn over(&self) -> bool {
        false
    }
    /// main.js `catBusy(D)`: the TOMCAT on cat 1 ([`State::cat_busy`])
    fn cat_busy(&mut self) -> Option<String> {
        Some(self.play.st.cat_busy.clone())
    }
    /// the program's Huey cannot land on the ALBATROSS (hueyworld.rs: no carrier deck)
    fn heli_on_deck(&mut self) -> bool {
        false
    }
    fn heli_stowed(&mut self) -> bool {
        false
    }
    fn stow_heli(&mut self) {}
    fn unstow_heli(&mut self) {}
    fn spot_heli(&mut self) {}
    /// she does not sail here: asked, and nothing turns
    fn turn_into_clear(&mut self) {
        self.play.st.out.turn_asked = true;
    }
    /// platform.js `PF.settle(o, true)` on a ship that does not move.
    fn settle(&mut self, park: &mut Park) {
        let d = self.play.deck;
        let deck = d.deck_y(park.x, park.z);
        let mut ship = deck > -1e8 && (park.y - deck).abs() < 0.6 && d.ship_at(park.x, park.z);
        // standing hard against something taller on her deck: still on her
        if !ship && park.plat.is_some() && deck > park.y + 0.6 && d.ship_at(park.x, park.z) {
            ship = true;
        }
        if !ship {
            park.plat = None;
            park.loc = None;
            return;
        }
        park.plat = Some(1);
        // `toShip`: no heave, pitch or roll
        let [lx, lz] = d.to_local(park.x, park.z);
        park.loc = Some(PlatLoc { x: lx, y: park.y, z: lz, wx: park.x, wy: park.y, wz: park.z, syaw: d.yaw, ly: None });
    }
    /// platform.js `PF.carry(o)`: her motion since the last settle (none: she stands still).
    fn carry(&mut self, park: &mut Park) {
        park.carried = None;
        let Some(l) = park.loc.filter(|_| park.plat.is_some()) else {
            park.plat = None;
            park.loc = None;
            return;
        };
        let d = self.play.deck;
        let [wx, wz] = d.to_world(l.x, l.z);
        let (dx, dz, dy, dyaw) = (wx - l.wx, wz - l.wz, l.y - l.wy, d.yaw - l.syaw);
        park.x += dx;
        park.z += dz;
        park.y += dy;
        park.yaw += dyaw;
        park.carried = Some(Carried { dx, dy, dz, dyaw });
    }
    fn to_heli(&mut self, msg: &str) {
        self.play.st.out.to_heli = Some(msg.to_string());
    }
    fn on_unit_lost(&mut self, _id: &str, _why: &str, _mine: bool) {
        self.play.st.tally.losses += 1;
    }
    fn create_wingman(&mut self, j: &mut Airframe) -> Pilot {
        ngc_war::wingman::create_wingman(j, "HORNET", "HORNET")
    }
    fn recall(&mut self, p: &mut Pilot, j: &mut Airframe) {
        ngc_war::wingman::recall(p, j);
    }
}

/// What the program's crafts are called in craft.js's terms.
const HELI: HostInfo<'static> = HostInfo { active: Some("heli"), seat: 0 };
const JET: HostInfo<'static> = HostInfo { active: Some("jet"), seat: 0 };

/// The HORNET in the program: the craft, the world's state, the standing carrier, the avatar `Z` while she is flown.
pub struct JetHost {
    pub craft: JetCraft,
    pub st: State,
    pub deck: Deck,
    pub z: Avatar,
    /// the player is in her (`crafts.active === D`)
    pub active: bool,
}

impl JetHost {
    /// main.js: the HORNET craft registered, no jet out yet (`JP.active` false).
    pub fn new(deck: Deck, seed: u32, res: f64) -> JetHost {
        JetHost {
            craft: JetCraft::new(crate::scale::hornet()),
            st: State::new(seed, res),
            deck,
            z: Avatar::default(),
            active: false,
        }
    }
    fn h(&self) -> HostInfo<'static> {
        if self.active { JET } else { HELI }
    }
    /// `D.present()`: a jet is out (on deck, on the cat or flying) with her pilot.
    pub fn present(&self) -> bool {
        self.craft.is_present()
    }

    /// F6 (the game's 5, the commander's order) from the helicopter or a vehicle, as main.js's commander does it: no
    /// jet out, `D.launch({ command: true })` and the steps the host runs for it (`crafts.control('jet', 0, 'command')`,
    /// then the rest of the launch); a jet out (parked on deck), `crafts.control('jet', 0, 'command')` (the deck crew
    /// has her turning again). True when the player is now in her.
    pub fn take(&mut self, zone: &mut SimZone) -> bool {
        let cell = RefCell::new(zone);
        let h = self.h();
        let mut w = World::new(&cell, &self.deck, &mut self.st);
        if self.craft.is_present() {
            let ok = Craft::enter(&mut self.craft, &mut w, h, 0, From::Command).unwrap_or(false);
            self.active = ok;
            return ok;
        }
        let ok = match self.craft.launch(&mut w, h, true) {
            LaunchStep::Done(_) => false,
            LaunchStep::SetActive => true,
            LaunchStep::Control => Craft::enter(&mut self.craft, &mut w, h, 0, From::Command).unwrap_or(false),
            LaunchStep::ControlThen => {
                let ok = Craft::enter(&mut self.craft, &mut w, h, 0, From::Command).unwrap_or(false);
                self.craft.launch_after_control(&mut w, ok)
            }
        };
        if ok {
            self.active = true;
        }
        ok
    }
    /// `D.canExit()`: '' when she may be left (stopped on her deck, or held on the cat); nothing to leave after a loss.
    pub fn can_exit(&mut self, zone: &mut SimZone) -> String {
        if !self.present() {
            return String::new();
        }
        let cell = RefCell::new(zone);
        let w = World::new(&cell, &self.deck, &mut self.st);
        self.craft.can_exit_msg(&w)
    }
    /// Out of her into `next` (craft.js: the previous craft's `exit(next)`; main.js `toHeli` exits only a present
    /// one): she parks where she stopped.
    pub fn leave(&mut self, zone: &mut SimZone, next: &str) {
        if self.present() {
            let cell = RefCell::new(zone);
            let h = self.h();
            let mut w = World::new(&cell, &self.deck, &mut self.st);
            let _ = Craft::exit(&mut self.craft, &mut w, h, Some(next));
        }
        self.active = false;
    }

    /// One frame (craft.js `update` / `afterWar` for this craft): the key presses between frames (`D.key`; Digit5 /
    /// F6 in her is the game's 5: back to the catapult), then the jet's `update` with `input` when the player is in
    /// her, else its `idle` (parked: the engines spool down, the canopy opens), then `afterWar` (she rides the deck).
    pub fn frame(&mut self, zone: &mut SimZone, keys: &[&str], input: JetInput, dt: f64) {
        self.st.now_ms += dt * 1000.0;
        self.st.input = input;
        let cell = RefCell::new(zone);
        let h = self.h();
        let mut w = World::new(&cell, &self.deck, &mut self.st);
        if self.active {
            for &code in keys {
                if code == "Digit5" || code == "F6" {
                    self.craft.launch(&mut w, h, false);
                } else {
                    Craft::key(&mut self.craft, &mut w, h, code, false);
                }
            }
            Craft::update(&mut self.craft, &mut w, h, dt, &mut self.z);
        } else if self.craft.is_present() {
            Craft::idle(&mut self.craft, &mut w, h, dt);
        }
        if self.craft.is_present() {
            Craft::after_war(&mut self.craft, &mut w, h);
        }
    }
    /// Runs `f` with the layer and its world (the HUD's reads: `hudState`, `stoppedOnDeck`).
    pub fn with_play<R>(&mut self, zone: &mut SimZone, f: impl FnOnce(&mut JetPlay, &mut Play) -> R) -> R {
        let cell = RefCell::new(zone);
        let mut w = World::new(&cell, &self.deck, &mut self.st);
        f(&mut self.craft.jp, &mut w.play)
    }

    // ------------------------------------------------------------------------------------ the HUD's lines
    /// jetplay.js `P.hudLine()` (`src`: hotas.js `CTL.state.source`, `pedals`: `hasPedals`).
    pub fn hud_line(&self, src: &str, pedals: bool) -> String {
        let jp = &self.craft.jp;
        let j = &jp.j;
        let thr = m::round(jp.thr * 100.0);
        let ab = m::max(j.eng[0].ab, j.eng[1].ab);
        let flaps = ["AUTO", "HALF", "FULL"][j.flap_sel.min(2)];
        let n = |v: f64| ngc_core::jsutil::js_num_str(m::round(v));
        format!(
            "IAS {}kt  M{}  ALT {}ft  G {}  AOA {}°  THR {}%{}  RPM {}/{}  FUEL {}lb  {}  FLAPS {flaps}{}{}  {}  [{}{}]",
            n(j.eas * KT),
            ngc_core::jsutil::to_fixed(j.mach, 2),
            n(j.pos.y * ngc_air::airframe::FT),
            ngc_core::jsutil::to_fixed(j.nz, 1),
            ngc_core::jsutil::to_fixed(j.alpha * 180.0 / std::f64::consts::PI, 0),
            ngc_core::jsutil::js_num_str(thr),
            if ab > 0.05 { " AB" } else { "" },
            n(j.eng[0].n * 100.0),
            n(j.eng[1].n * 100.0),
            n(j.fuel * ngc_air::airframe::LB),
            if j.gear > 0.99 {
                "GEAR DN"
            } else if j.gear > 0.01 {
                "GEAR ~"
            } else {
                "GEAR UP"
            },
            if j.hook_cmd != 0.0 { "  HOOK" } else { "" },
            if j.surf.brake > 0.1 { "  SPDBRK" } else { "" },
            if j.cas { "CAS" } else { "DIRECT" },
            if src.is_empty() || src == "NONE" { "KEYBOARD" } else { src },
            if pedals { " + PEDALS" } else { "" },
        )
    }
    /// jetplay.js `P.weapLine()`.
    pub fn weap_line(&self) -> String {
        let jp = &self.craft.jp;
        let (aam, bomb) = match &jp.j.stores {
            ngc_air::airframe::Stores::Hornet { aam, bomb } => {
                (aam.iter().filter(|b| **b).count(), bomb.iter().filter(|b| **b).count())
            }
            _ => (0, 0),
        };
        format!(
            "{}  {}  AIM-9 {aam}  MK-82 {bomb}  GUN {}  FLR {}  CHF {}",
            jp.mode.as_str(),
            if jp.arm { "ARM" } else { "SAFE" },
            ngc_core::jsutil::js_num_str(jp.j.gun * 5.0),
            ngc_core::jsutil::js_num_str(jp.cm.flare),
            ngc_core::jsutil::js_num_str(jp.cm.chaff),
        )
    }
    /// craftjet.js `D.hud()`'s hint (no cockpit switch under the cursor): stopped on deck the craft's own line, else
    /// jetplay.js `P.hint()`. Y is the program's way back to the helicopter (walking the deck is not ported).
    pub fn hint(&mut self, zone: &mut SimZone) -> String {
        self.with_play(zone, |jp, w| {
            let j = &jp.j;
            if j.tow.is_none() && jp.stopped_on_deck(w) {
                return "5: BACK TO THE CATAPULT  ·  Y: BACK TO THE UH-1H  ·  REFUELLING / REARMING".to_string();
            }
            if !jp.alive {
                return if jp.ejected.is_some() {
                    "UNDER THE CANOPY  -  WAITING FOR RESCUE".into()
                } else {
                    String::new()
                };
            }
            if j.on_ground && !j.eng[0].run && !j.eng[1].run {
                return if jp.crank >= 0 {
                    format!("CRANKING {}  -  LIGHT-OFF AT 24%", if jp.crank == 1 { "RIGHT" } else { "LEFT" })
                } else {
                    match jp.apu {
                        ngc_air::jetplay::Apu::Start => "APU STARTING  -  WAIT FOR THE GREEN READY LIGHT".into(),
                        ngc_air::jetplay::Apu::Ready => "APU READY  -  ENG CRANK R, THEN L (RIGHT CONSOLE)".into(),
                        _ => "ENGINES OFF  -  I: FULL START, OR BATT, APU, ENG CRANK ON THE RIGHT CONSOLE".into(),
                    }
                };
            }
            if let Some(c) = &j.cat
                && !c.stroke
            {
                if j.cat_clear == Some(false) {
                    return "CAT 1 HOLD  -  THE ALBATROSS IS TURNING INTO CLEAR WATER FOR THE LAUNCH".into();
                }
                return if j.eng[0].n > 0.95 {
                    "MIL POWER  -  STAND BY FOR THE SHOT".into()
                } else {
                    "HOOKED UP ON CAT 1  -  THROTTLE TO MIL (80%+) OR AFTERBURNER".into()
                };
            }
            if j.wire.is_some_and(|w| w.held > 0.0) {
                return "TRAPPED  -  THROTTLE TO IDLE, HOOK UP (H)".into();
            }
            if j.fuel * ngc_air::airframe::LB < ngc_air::jetplay::BINGO_LB {
                return "BINGO FUEL  -  RECOVER ON THE ALBATROSS: GEAR, FULL FLAPS, HOOK, 8° AOA, ICLS NEEDLES".into();
            }
            String::new()
        })
    }
}
