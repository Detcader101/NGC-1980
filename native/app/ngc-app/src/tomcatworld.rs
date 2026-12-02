//! The F-14A as the game flies it, on the program's world: `ngc_air::crafttomcat::TomcatCraft` (crafttomcat.js: the
//! launch, the two seats, parking, the hand-over) over `ngc_air::tomcatplay::TomcatPlay` (tomcatplay.js: the swing
//! wing, the TF30s and their stalls, the start, the AFCS, the AWG-9, the catapult, the trap, the weapons),
//! golden-tested, driven by a [`World`] made of what this program has. No engine types here, so that the same code can
//! be run headless (a scratch test on Linux drives it with scripted inputs).
//!
//! The world is the HORNET's (jetworld.rs) on the same standing ALBATROSS ([`Deck`]): main.js gives both jets one
//! `jetPlayCtx` and the same commander hooks (`jetCmd`). What it answers, as jetworld.rs says: the ground is
//! `jetGroundY` on the zone, the sea is `waterAt`, the carrier stands still (her speed 0, no heave, pitch or roll),
//! the fleet's stores are the helicopter's (the caller copies them in and out), messages go to the HUD, the effects
//! are handed to the program as the JS's numbers. What the TOMCAT asks that the HORNET did not:
//! - **`ctx.wingTipWorld(side)`**: tomcatplay.js's vapour comes off the model's swept wing tips
//!   (`model.wingTipLocal(s).applyMatrix4(model.group.matrixWorld)`: the pose the model was last drawn at). The program
//!   writes them into [`State::tips`] each time it draws the model; until then they are the origin.
//! - **`catBusy(D)`** (main.js: cat 1 is one catapult for both jets): [`State::cat_busy`] is the other jet's line, set
//!   by the program before each frame and each hand-over ([`cat_busy_line`]). The HORNET's world got the same field.
//! - The hangar `G.tomcats` and `G.tomcatDownT`; the seat ([ / ]: `setSeat`).
//!
//! What it does not have answers "none" or does nothing, as for the HORNET: the war (no units for the AWG-9 or the
//! ALR-45, no rounds; the gun's bursts, the Sidewinders, Sparrows and Phoenixes, the flares and chaff are counted), deck
//! operations (no `deckSpot`: she attaches to cat 1 herself; no `deckCancel`), the carrier's helm (`turnIntoClear`
//! asked, nothing turns), the helicopter on the deck (`heliOnDeck` false), the advisor, the commander's losses
//! (counted), the HOTAS toggle (J), the selected island, the score (counted). The wingman (ngc-war's) is built only
//! when she is left flying, which the program never does. `ctx.catFouled` is not given to the craft by main.js either.

use crate::jetworld::{DECK, Deck, MAT_START, Out, Tally};
use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Env, FT, KT, LB, Stores};
use ngc_air::cmdisp::{CmKind, DropCm};
use ngc_air::craft::{Avatar, Craft, From, HostInfo};
use ngc_air::craftjet::{Carried, LaunchStep, Park, PlatLoc};
use ngc_air::crafttomcat::{TomcatCraft, TomcatCraftWorld};
use ngc_air::pilot::{Contact, Pilot, PilotEnv, Ship};
use ngc_air::playkit::{PlayUnit, PlayWorld};
use ngc_air::tomcatplay::{TomcatInput, TomcatPlay, Wpn, tcfg};
use ngc_air::tomcatsys::{ApMode, Crank, START_GEN, START_IGN};
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, to_fixed};
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_war::SimZone;
use std::cell::RefCell;

const D2R: f64 = std::f64::consts::PI / 180.0;

/// The world's own state between frames.
pub struct State {
    /// main.js's `Math.random`
    rnd: Mulberry32,
    /// `G.res`, `G.mat`, `G.tomcats`, `G.tomcatDownT`
    pub res: f64,
    pub mat: f64,
    pub tomcats: f64,
    pub tomcat_down_t: f64,
    /// `performance.now()` (ms): the host's clock
    pub now_ms: f64,
    /// what `D.update` hands `TP.update` this frame
    pub input: TomcatInput,
    /// main.js `catBusy(D)` for her: the HORNET's line ('' when cat 1 is free of her)
    pub cat_busy: String,
    /// `ctx.wingTipWorld(-1 | 1)`: the model's wing tips where it was last drawn
    pub tips: [Vector3; 2],
    pub tally: Tally,
    pub out: Out,
    // ---- war3: what she fired and dropped since it was last taken (at most 512 kept when nobody takes it), as
    // jetworld.rs keeps the HORNET's: with a war, war.rs hands it to `Player::fired`; without one, on
    // `NGC_ROUNDS=real`, shotsdraw.rs flies and draws it (approunds)
    pub shots: Vec<ngc_sim::PlayerShot>,
}

impl State {
    fn shot(&mut self, s: ngc_sim::PlayerShot) {
        if self.shots.len() < 512 {
            self.shots.push(s);
        }
    }
    // ---- end war3
    pub fn new(seed: u32, res: f64) -> State {
        State {
            rnd: Mulberry32::new(seed),
            res,
            mat: MAT_START,
            tomcats: 1.0,
            tomcat_down_t: 0.0,
            now_ms: 0.0,
            input: TomcatInput::default(),
            cat_busy: String::new(),
            tips: [Vector3::ZERO; 2],
            tally: Tally::default(),
            out: Out::default(),
            shots: Vec::new(),
        }
    }
}

/// main.js `catBusy(D)` for the other jet: '' unless `other` is out and on cat 1 (hooked up, or parked on it).
pub fn cat_busy_line(label: &str, present: bool, on_cat: bool, parked_on_cat: bool) -> String {
    if present && (on_cat || parked_on_cat) {
        format!("CAT 1 IS BUSY  -  THE {label} IS ON IT (SWITCH TO IT AND LAUNCH, OR STAND IT DOWN)")
    } else {
        String::new()
    }
}

/// The ground under everything: main.js `terrainH` on the zone, locked by the caller for the frame.
type Zone<'a, 'z> = &'a RefCell<&'z mut SimZone>;

/// The layer's world (`jetPlayCtx` and `war`).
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
/// main.js's ctx for the TOMCAT craft, with both.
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
    /// no war: nothing on the AWG-9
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
        self.st.shot(ngc_sim::PlayerShot::Missile { p: [p.x, p.y, p.z], v: [v.x, v.y, v.z], target: tgt }); // war3
    }
    /// counted, and drawn as a tracer (as the HORNET's: the war's rounds are not in the program, they hit nothing)
    fn fire_jet_gun(&mut self, p: Vector3, v: Vector3) {
        self.st.tally.bursts += 1;
        self.st.shot(ngc_sim::PlayerShot::JetGun { p: [p.x, p.y, p.z], v: [v.x, v.y, v.z] }); // war3
        // ---- (approunds) on real rounds the round is flown and drawn as a tracer (shotsdraw.rs without the war, the
        // war with it), not as a spark
        if crate::scale::rounds().real() {
            return;
        }
        // ---- (end approunds)
        let spark = vec![p.x, p.y, p.z, v.x, v.y, v.z, 0.8, 0.9, 0.7, 1.0, 0.85, 0.5, 1.0, 9.0, 0.0, 0.0];
        self.st.out.fx.push(("add.spawn".into(), spark));
    }
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) -> u64 {
        self.st.tally.bombs += 1;
        // (war3; on real rounds without a war shotsdraw.rs flies it: approunds)
        self.st.shot(ngc_sim::PlayerShot::Bomb { p: [p.x, p.y, p.z], v: [v.x, v.y, v.z] });
        self.st.tally.bombs as u64
    }
    fn drop_cm(&mut self, d: DropCm) {
        let (p, v) = ([d.p.x, d.p.y, d.p.z], [d.v.x, d.v.y, d.v.z]); // war3: each handed to the war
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
    /// `model.wingTipLocal(side).applyMatrix4(model.group.matrixWorld)`: where the program last drew them
    fn wing_tip_world(&mut self, side: f64) -> Vector3 {
        self.st.tips[if side < 0.0 { 0 } else { 1 }]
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

impl TomcatCraftWorld for World<'_, '_> {
    fn play(&mut self) -> &mut dyn PlayWorld {
        &mut self.play
    }
    fn play_ref(&self) -> &dyn PlayWorld {
        &self.play
    }
    fn wing_worlds(&mut self) -> (&mut dyn PlayWorld, &mut dyn PilotEnv) {
        (&mut self.play, &mut self.ai)
    }
    fn tomcat_input(&self) -> TomcatInput {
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
    fn tomcats(&mut self) -> &mut f64 {
        &mut self.play.st.tomcats
    }
    fn mat(&mut self) -> &mut f64 {
        &mut self.play.st.mat
    }
    fn tomcat_down_t(&mut self) -> &mut f64 {
        &mut self.play.st.tomcat_down_t
    }
    fn over(&self) -> bool {
        false
    }
    /// main.js `catBusy(D)`: the HORNET on cat 1 (the program writes her line)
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
    /// platform.js `PF.settle(o, true)` on a ship that does not move (as jetworld.rs's).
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
    /// crafttomcat.js `toggleView`: the program flips its view ([`Out::toggle_view`])
    fn toggle_view(&mut self) {
        self.play.st.out.toggle_view = !self.play.st.out.toggle_view;
    }
    fn create_wingman(&mut self, a: &mut Airframe) -> Pilot {
        ngc_war::wingman::create_wingman(a, "TOMCAT", "TOMCAT")
    }
    fn recall(&mut self, p: &mut Pilot, a: &mut Airframe) {
        ngc_war::wingman::recall(p, a);
    }
}

/// What the program's crafts are called in craft.js's terms.
const HELI: HostInfo<'static> = HostInfo { active: Some("heli"), seat: 0 };
const TOMCAT: HostInfo<'static> = HostInfo { active: Some("tomcat"), seat: 0 };

/// The TOMCAT in the program: the craft, the world's state, the standing carrier, the avatar `Z` while she is flown.
pub struct TomcatHost {
    pub craft: TomcatCraft,
    pub st: State,
    pub deck: Deck,
    pub z: Avatar,
    /// the player is in her (`crafts.active === D`)
    pub active: bool,
}

impl TomcatHost {
    /// main.js: the TOMCAT craft registered, none out yet (`TP.active` false).
    pub fn new(deck: Deck, seed: u32, res: f64) -> TomcatHost {
        TomcatHost {
            craft: TomcatCraft::new(crate::scale::tomcat()),
            st: State::new(seed, res),
            deck,
            z: Avatar::default(),
            active: false,
        }
    }
    fn h(&self) -> HostInfo<'static> {
        if self.active { TOMCAT } else { HELI }
    }
    /// `D.present()`: a Tomcat is out (on deck, on the cat or flying) with her crew.
    pub fn present(&self) -> bool {
        self.craft.is_present()
    }
    /// main.js `catBusy` as the HORNET asks it of her: her line, '' when she is not on cat 1.
    pub fn cat_line(&self) -> String {
        let a = &self.craft.tp.a;
        let p = &self.craft.park;
        cat_busy_line("TOMCAT", self.present(), a.cat.is_some(), p.on && p.cat == Some(true))
    }

    /// F7 (the commander's order) from the helicopter or a vehicle, as main.js's commander does it (the HORNET's F6):
    /// none out, `D.launch({ command: true })` and the steps the host runs for it; one out (parked on deck),
    /// `crafts.control('tomcat', 0, 'command')`. True when the player is now in her.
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
    /// Out of her into `next` (craft.js: the previous craft's `exit(next)`): she parks where she stopped.
    pub fn leave(&mut self, zone: &mut SimZone, next: &str) {
        if self.present() {
            let cell = RefCell::new(zone);
            let h = self.h();
            let mut w = World::new(&cell, &self.deck, &mut self.st);
            let _ = Craft::exit(&mut self.craft, &mut w, h, Some(next));
        }
        self.active = false;
    }
    /// The host's [ / ]: `D.setSeat(i)` (0 the pilot, 1 the RIO).
    pub fn set_seat(&mut self, zone: &mut SimZone, i: usize) -> bool {
        let cell = RefCell::new(zone);
        let h = self.h();
        let mut w = World::new(&cell, &self.deck, &mut self.st);
        Craft::set_seat(&mut self.craft, &mut w, i).unwrap_or(false) && h.is("tomcat")
    }

    /// One frame (craft.js `update` / `afterWar` for this craft): the key presses between frames (`D.key`; Digit8 /
    /// F7 in her is the game's 8: back to the catapult), then `update` with `input` when the player is in her, else
    /// `idle` (parked: the TF30s spool down and cool, the canopy opens), then `afterWar` (she rides the deck).
    pub fn frame(&mut self, zone: &mut SimZone, keys: &[&str], input: TomcatInput, dt: f64) {
        self.st.now_ms += dt * 1000.0;
        self.st.input = input;
        let cell = RefCell::new(zone);
        let h = self.h();
        let mut w = World::new(&cell, &self.deck, &mut self.st);
        if self.active {
            for &code in keys {
                if code == "Digit8" || code == "F7" {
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
    /// Runs `f` with the layer and its world (the cockpit's reads: `hudState`, `stoppedOnDeck`).
    pub fn with_play<R>(&mut self, zone: &mut SimZone, f: impl FnOnce(&mut TomcatPlay, &mut Play) -> R) -> R {
        let cell = RefCell::new(zone);
        let mut w = World::new(&cell, &self.deck, &mut self.st);
        f(&mut self.craft.tp, &mut w.play)
    }

    // ------------------------------------------------------------------------------------ the HUD's lines
    /// tomcatplay.js `P.hudLine()` (`src`: hotas.js `CTL.state.source`, `pedals`: `hasPedals`).
    pub fn hud_line(&self, src: &str, pedals: bool) -> String {
        let tp = &self.craft.tp;
        let a = &tp.a;
        let ab = m::max(a.eng[0].ab, a.eng[1].ab);
        let sw = &tp.sweep;
        let n = |v: f64| js_num_str(m::round(v));
        let sweep = a.tc.as_ref().map_or(20.0, |t| t.sweep);
        let afcs = match tp.afcs() {
            ApMode::Off => String::new(),
            ApMode::Att => " AP ATT".into(),
            ApMode::Alt => " AP ALT".into(),
        };
        format!(
            "IAS {}kt  M{}  ALT {}ft  G {}  AOA {}u  SWEEP {}° {}  THR {}%{}  RPM {}/{}{}  FUEL {}lb  {}  FLAPS {}{}{}  {}{afcs}  TRIM {}°  {}  [{}{}]",
            n(a.eas * KT),
            to_fixed(a.mach, 2),
            n(a.pos.y * FT),
            to_fixed(a.nz, 1),
            to_fixed(a.alpha * 180.0 / std::f64::consts::PI * 1.43, 0),
            n(sweep),
            if sw.frozen.is_some() { "STUCK" } else { sw.mode.as_str() },
            n(tp.thr * 100.0),
            if ab > 0.05 { " AB" } else { "" },
            n(a.eng[0].n * 100.0),
            n(a.eng[1].n * 100.0),
            if a.eng.iter().any(|e| e.stalled == Some(true)) { " STALL" } else { "" },
            n(a.fuel * LB),
            if a.gear > 0.99 {
                "GEAR DN"
            } else if a.gear > 0.01 {
                "GEAR ~"
            } else {
                "GEAR UP"
            },
            if a.flap_sel != 0 { "DN" } else { "UP" },
            if a.hook_cmd != 0.0 { "  HOOK" } else { "" },
            if a.surf.brake > 0.1 { "  SPDBRK" } else { "" },
            if tp.sas { "SAS" } else { "NO SAS" },
            to_fixed(a.trim.unwrap_or(0.0) / D2R, 1),
            if tp.seat != 0 { "RIO" } else { "PILOT" },
            if src.is_empty() || src == "NONE" { "KEYBOARD" } else { src },
            if pedals { " + PEDALS" } else { "" },
        )
    }
    /// tomcatplay.js `P.weapLine()`.
    pub fn weap_line(&self) -> String {
        let tp = &self.craft.tp;
        let trk = tp
            .hook
            .and_then(|u| tp.trk.iter().find(|t| t.u == u))
            .map_or(String::new(), |t| format!("  TRK {:0>2}{}", js_num_str(t.n), if tp.lock { " STT" } else { "" }));
        format!(
            "{}  {}  [{}]  SW {}  SP {}  PH {}  GUN {}{trk}  FLR {}  CHF {}",
            tp.hud_mode,
            if tp.arm { "ARM" } else { "SAFE" },
            tp.wpn.as_str(),
            tp.count(Wpn::Sw),
            tp.count(Wpn::Sp),
            tp.count(Wpn::Ph),
            js_num_str(tp.a.gun * 5.0),
            js_num_str(tp.cm.flare),
            js_num_str(tp.cm.chaff),
        )
    }
    /// tomcatplay.js `P.hint()` (no cockpit switch under the cursor). Stopped on deck, Y is the program's way back to
    /// the helicopter (walking the deck is not ported).
    pub fn hint(&mut self, zone: &mut SimZone) -> String {
        self.with_play(zone, |tp, w| {
            let a = &tp.a;
            if !tp.alive {
                return if tp.ejected.is_some() {
                    "UNDER THE CANOPY  -  WAITING FOR RESCUE".into()
                } else {
                    String::new()
                };
            }
            if let Some(c) = tp.stall_cue {
                return format!("{c}  -  THROTTLES TO IDLE, NOSE DOWN BELOW 15 UNITS, THEN POWER UP SLOWLY");
            }
            if tp.seat == 0 && (!a.eng.iter().all(|e| e.run) || tp.ss.auto.is_some() || tp.ss.crank != Crank::Off) {
                let h = start_hint(tp);
                if !h.is_empty() {
                    return h;
                }
            }
            if let Some(c) = &a.cat
                && !c.stroke
            {
                if a.cat_clear == Some(false) {
                    return "CAT 1 HOLD  -  THE ALBATROSS IS TURNING INTO CLEAR WATER FOR THE LAUNCH".into();
                }
                return if a.eng[0].n > 0.95 {
                    "MIL POWER  -  SALUTE, STAND BY FOR THE SHOT".into()
                } else {
                    "HOOKED UP ON CAT 1  -  THROTTLES TO MIL (80%+) OR ZONE 5 AFTERBURNER".into()
                };
            }
            if a.wire.is_some_and(|w| w.held > 0.0) {
                return "TRAPPED  -  THROTTLES TO IDLE, HOOK UP (H)".into();
            }
            if tp.stopped_on_deck(w) {
                return "8: BACK TO THE CATAPULT  ·  Y: BACK TO THE UH-1H  ·  REFUELLING / REARMING".into();
            }
            if a.fuel * LB < tcfg::BINGO_LB {
                return "BINGO FUEL  -  RECOVER ON THE ALBATROSS: GEAR, FLAPS DN, HOOK, 15 UNITS, ICLS NEEDLES".into();
            }
            if tp.seat == 1 {
                return "RIO  -  B/Q/E HOOK TRACK  ·  L STT LOCK  ·  R LAUNCH  ·  C WEAPON  ·  - / = TID RANGE  ·  A D W S SHIFT CTRL: STEER THE PILOT  ·  [ ] SEAT".into();
            }
            String::new()
        })
    }
}

/// tomcatplay.js `startHint()`: what to do next in the start (or the airstart), from the switches' state.
fn start_hint(tp: &TomcatPlay) -> String {
    let a = &tp.a;
    let ss = &tp.ss;
    let rpm = |k: usize| js_num_str(m::round(a.eng[k].n * 100.0));
    let k = match (ss.auto, ss.crank) {
        (Some(k), _) => k,
        (None, Crank::R) => 1,
        (None, Crank::L) => 0,
        (None, Crank::Off) => usize::from(!a.eng[1].run),
    };
    let e = &a.eng[k];
    let s = if k == 1 { "R" } else { "L" };
    let side = if k == 1 { Crank::R } else { Crank::L };
    let pre = if ss.auto.is_some() { "AUTO START  -  " } else { "" };
    let tit = js_num_str(m::round(e.egt * 1.25));
    if e.run && e.n < START_GEN {
        return format!(
            "{pre}{s} ENGINE LIGHT-OFF  -  RPM {}%  TIT {tit}°C  -  THE CRANK SWITCH DROPS OUT AT 50%",
            rpm(k)
        );
    }
    if e.run && ss.crank != Crank::Off {
        return format!("{pre}{s} ENGINE {}%  -  CRANK OUT AT 50%", rpm(k));
    }
    if e.run {
        return String::new();
    }
    if ss.cranking[k].is_some() {
        if ss.thr_off[k] {
            return if e.n < START_IGN {
                format!("{pre}CRANKING {s}  -  RPM {}%  -  {s} THROTTLE TO IDLE AT 20% (CLICK ITS FINGER LIFT)", rpm(k))
            } else {
                format!("{pre}{s} RPM {}%  -  {s} THROTTLE TO IDLE NOW: FUEL AND IGNITION", rpm(k))
            };
        }
        return format!(
            "{pre}{s} RPM {}%  -  FUEL AND IGNITION ON  -  LIGHT-OFF AT ~24%{}",
            rpm(k),
            if ss.wet[k] { "  -  WET START!" } else { "" }
        );
    }
    if ss.crank == side {
        return format!(
            "ENG CRANK {s}  -  NO START AIR: {}",
            if a.on_ground {
                "STOP ON THE DECK FOR THE CART"
            } else {
                "CROSS-BLEED OFF THE OTHER ENGINE, OR DIVE FOR 225 KNOTS"
            }
        );
    }
    if !a.on_ground {
        return format!(
            "{s} ENGINE OUT  -  AIRSTART: ENG CRANK {s} (CROSS-BLEED OR WINDMILL ABOVE 225 KT), {s} THROTTLE IDLE  ·  I: AUTO"
        );
    }
    let cold = !a.eng[0].run && !a.eng[1].run;
    format!(
        "{}START THE {} ENGINE: ENG CRANK {s} (RIGHT CONSOLE), {s} THROTTLE OFF -> IDLE AT 20%  ·  I: AUTO START",
        if cold { "COLD JET  -  " } else { "" },
        if k == 1 { "RIGHT" } else { "LEFT" }
    )
}

/// The stores as the model shows them (`A.stores`: weapon, station, still on).
pub fn stores_of(a: &Airframe) -> Vec<(String, String, bool)> {
    match &a.stores {
        Stores::List(l) => l.iter().map(|s| (s.w.to_string(), s.st.clone(), s.on)).collect(),
        Stores::Hornet { .. } => Vec::new(),
    }
}
