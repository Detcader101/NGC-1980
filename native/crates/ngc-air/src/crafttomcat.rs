//! game/js/crafttomcat.js `createTomcatCraft`: the F-14A as a craft, as craftjet.rs does it for the HORNET. The flying
//! is [`TomcatPlay`]'s (tomcatplay.rs); this is the part the game host sees: taking one from the ALBATROSS's deck (8,
//! with the hangar count `G.tomcats`), two seats (PILOT and RIO), climbing out on deck and walking away (Y: she stays
//! parked and rides the carrier), climbing back in by the boarding ladder on the left side, the wingman who flies her
//! while the player is elsewhere, losing her, the keys, the status line and what war.js sees.
//!
//! Where the JS calls the craft host itself (`crafts.control` / `crafts.setActive` inside `launch`) the port returns a
//! [`LaunchStep`] and the host runs that step (and, for a command launch, [`TomcatCraft::launch_after_control`]).
//!
//! The host world is [`TomcatCraftWorld`]: main.js's ctx for this craft plus the layer's own world
//! ([`TomcatCraftWorld::play`], `ctx.playCtx`). The JS builds the layer with its own `onLost` (`D.lost`), an `onEject`
//! that does nothing and a `toggleView` that flips the program's cockpit view ([`TomcatCraftWorld::toggle_view`]);
//! [`TomcatCraft`] puts those in front of the layer's world. The wingman (units/commander/wingman.js: ngc-war) is the
//! world's: [`TomcatCraftWorld::create_wingman`] and [`TomcatCraftWorld::recall`].
//!
//! Not here (the program's): `camera`, `render`, `silence` / `TP.silence()` (sound only: [`TomcatCraft::silenced`]
//! counts the JS's calls), `hud`, `menuNote`, `fov` / `zoomK` / `zoom`, `cockpitObj`, `click` (the cockpit's, through
//! [`TomcatPlay::click`]), `gfx`, `glocNow`, `head` re-centring and `TP.snapChase()` ([`TomcatCraft::look_reset`]).

use crate::SurfVel;
use crate::airframe::{Airframe, Carrier};
use crate::cmdisp::DropCm;
use crate::craft::{Avatar, Bounds, Craft, Frame, From, HostInfo, Js, Pl, Seat, Source, to_world};
use crate::craftjet::{Deferred, LaunchStep, Park};
use crate::jetplay::ThrSrc;
use crate::pilot::{Pilot, PilotEnv, State};
use crate::playkit::{Island, PlayProj, PlayUnit, PlayWorld, RwrThreat};
use crate::tomcatplay::{TomcatInput, TomcatPlay};
use crate::tomcatsys::start_set;
use ngc_core::jsmath as m;
use ngc_core::three::{Quaternion, Vector3};

/// crafttomcat.js `COST_TOMCAT`: materiel for a new airframe when the hangar is empty (a HORNET is 80).
pub const COST_TOMCAT: f64 = 100.0;
/// `TOMCAT_AF.REST_H`: the CG's height over the deck on the wheels.
pub const H0: f64 = 2.38;

fn clamp_c(v: f64, a: f64, b: f64) -> f64 {
    crate::min(b, crate::max(a, v))
}

/// main.js's ctx for the TOMCAT craft (and `G`), plus the layer's world (`ctx.playCtx`).
pub trait TomcatCraftWorld {
    /// The layer's world (`ctx.playCtx`). Its `on_lost`, `on_eject` and `toggle_view` are not called through here:
    /// the craft gives the layer its own (`D.lost`, nothing, [`TomcatCraftWorld::toggle_view`]).
    fn play(&mut self) -> &mut dyn PlayWorld;
    fn play_ref(&self) -> &dyn PlayWorld;
    /// The layer's world and the AI pilot's world at once (`TP.wingman(dt, D.wing, ctx.aiEnv)`).
    fn wing_worlds(&mut self) -> (&mut dyn PlayWorld, &mut dyn PilotEnv);
    /// What `D.update(dt, inp)` hands `TP.update` this frame (the keys, CTL.state, the trigger, performance.now()).
    fn tomcat_input(&self) -> TomcatInput;
    /// `performance.now()` (ms: `TP.hurt`'s clock)
    fn now(&self) -> f64;
    /// `G.mode === 'zarch'` (not in a cave)
    fn zarch(&self) -> bool;
    /// `war.carrier` exists and is not sinking
    fn carrier_ok(&self) -> bool;
    /// `G.tomcats`, `G.mat`, `G.tomcatDownT`, `G.over`
    fn tomcats(&mut self) -> &mut f64;
    fn mat(&mut self) -> &mut f64;
    fn tomcat_down_t(&mut self) -> &mut f64;
    fn over(&self) -> bool;
    /// `ctx.catBusy && ctx.catBusy(D)` (`None` or '': free)
    fn cat_busy(&mut self) -> Option<String> {
        None
    }
    /// `ctx.catFouled && ctx.catFouled()`: a parked jet stands on cat 1
    fn cat_fouled(&mut self) -> bool {
        false
    }
    fn heli_on_deck(&mut self) -> bool;
    fn heli_stowed(&mut self) -> bool;
    fn stow_heli(&mut self);
    fn unstow_heli(&mut self);
    fn spot_heli(&mut self);
    fn turn_into_clear(&mut self);
    /// `ctx.deckCancel?.(A)`: out of the deck crew's launch queue
    fn deck_cancel(&mut self) {}
    /// `ctx.GR.settle(park, true)`
    fn settle(&mut self, park: &mut Park);
    /// `ctx.GR.carry(park)`
    fn carry(&mut self, park: &mut Park);
    /// `ctx.advise(dt)` (the LSO / deck advice while she flies)
    fn advise(&mut self, _dt: f64) {}
    /// `ctx.toHeli(msg)`: back to the helicopter after a loss
    fn to_heli(&mut self, msg: &str);
    /// `ctx.onUnitLost?.(id, why, mine)`
    fn on_unit_lost(&mut self, _id: &str, _why: &str, _mine: bool) {}
    /// `CTL.toggle()` (J: the HOTAS on / off)
    fn ctl_toggle(&mut self) {}
    /// The layer's `toggleView` as the craft gives it: `ctx.view.cockpit = !ctx.view.cockpit` and, when that leaves the
    /// cockpit, `TP.snapChase()` (the program's camera).
    fn toggle_view(&mut self) {}
    /// `ctx.createWingman(A, 'TOMCAT', 'TOMCAT')` (ngc-war wingman.rs `create_wingman`)
    fn create_wingman(&mut self, a: &mut Airframe) -> Pilot;
    /// `D.wing.recall()` (ngc-war wingman.rs `recall`)
    fn recall(&mut self, _p: &mut Pilot, _a: &mut Airframe) {}
}

/// The TOMCAT craft (`D`).
pub struct TomcatCraft {
    pub tp: TomcatPlay,
    pub park: Park,
    /// `D.wing`: the AI wingman flying her while the player is elsewhere
    pub wing: Option<Pilot>,
    /// Set where the JS re-centres the head and snaps the chase camera (the program clears it).
    pub look_reset: bool,
    /// Times the JS called `TP.silence()` (the engines' sound, the seeker tone, the gun: the program's sound).
    pub silenced: u32,
}

/// The layer's world while the craft runs the layer: `onLost` is `D.lost`, `onEject` nothing, `toggleView` the craft's.
struct Cw<'a, W: ?Sized> {
    w: &'a mut W,
    park_on: &'a mut bool,
    wing: &'a mut Option<Pilot>,
    mine: bool,
}
/// `D.lost(why, ejected)`
fn lost<W: TomcatCraftWorld + ?Sized>(
    w: &mut W,
    park_on: &mut bool,
    wing: &mut Option<Pilot>,
    mine: bool,
    why: &str,
    ejected: bool,
) {
    w.deck_cancel();
    *park_on = false;
    *wing = None;
    w.play().feed(if ejected { "TOMCAT LOST  -  CREW RECOVERED" } else { "TOMCAT AND CREW LOST" }, "bad");
    if mine {
        *w.tomcat_down_t() = if ejected { 0.5 } else { 3.0 };
        if ejected {
            w.play().say(why, 2.5);
        }
    }
    w.on_unit_lost("tomcat", why, mine);
}
macro_rules! fwd {
    ($s:ident . $f:ident ( $($a:expr),* )) => { $s.w.play().$f($($a),*) };
}
impl<W: TomcatCraftWorld + ?Sized> PlayWorld for Cw<'_, W> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        self.w.play_ref().ground_y(x, z)
    }
    fn water_at(&self, x: f64, z: f64) -> bool {
        self.w.play_ref().water_at(x, z)
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        self.w.play_ref().surf_vel(x, z)
    }
    fn carrier(&self) -> Option<Carrier<'_>> {
        self.w.play_ref().carrier()
    }
    fn on_carrier(&self, x: f64, z: f64) -> bool {
        self.w.play_ref().on_carrier(x, z)
    }
    fn units(&self) -> &[PlayUnit] {
        self.w.play_ref().units()
    }
    fn proj(&self) -> &[PlayProj] {
        self.w.play_ref().proj()
    }
    fn rwr(&self) -> (f64, &[RwrThreat]) {
        self.w.play_ref().rwr()
    }
    fn rnd(&mut self) -> f64 {
        fwd!(self.rnd())
    }
    fn cat_clear(&mut self) -> bool {
        fwd!(self.cat_clear())
    }
    fn take_fuel(&mut self, units: f64) -> f64 {
        fwd!(self.take_fuel(units))
    }
    fn deck_spot(&mut self, a: &mut Airframe, who: &str) -> Option<String> {
        fwd!(self.deck_spot(a, who))
    }
    fn deck_status(&mut self, a: &Airframe) -> String {
        fwd!(self.deck_status(a))
    }
    fn say(&mut self, text: &str, secs: f64) {
        fwd!(self.say(text, secs))
    }
    fn feed(&mut self, text: &str, kind: &str) {
        fwd!(self.feed(text, kind))
    }
    fn fx(&mut self, kind: &str, args: &[f64]) {
        fwd!(self.fx(kind, args))
    }
    fn fire_missile(&mut self, p: Vector3, v: Vector3, tgt: Option<u64>) {
        fwd!(self.fire_missile(p, v, tgt))
    }
    fn fire_jet_gun(&mut self, p: Vector3, v: Vector3) {
        fwd!(self.fire_jet_gun(p, v))
    }
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) -> u64 {
        fwd!(self.drop_bomb(p, v))
    }
    fn drop_cm(&mut self, d: DropCm) {
        fwd!(self.drop_cm(d))
    }
    fn add_score(&mut self, n: f64) {
        fwd!(self.add_score(n))
    }
    fn on_lost(&mut self, why: &str, ejected: bool) {
        lost(self.w, self.park_on, self.wing, self.mine, why, ejected)
    }
    /// `onEject: () => {}`
    fn on_eject(&mut self) {}
    fn toggle_view(&mut self) {
        self.w.toggle_view()
    }
    fn voice(&mut self, msg: &str, every: f64) {
        fwd!(self.voice(msg, every))
    }
    fn wing_tip_world(&mut self, side: f64) -> Vector3 {
        fwd!(self.wing_tip_world(side))
    }
    fn selected_island(&self) -> Option<Island> {
        self.w.play_ref().selected_island()
    }
}

impl TomcatCraft {
    pub fn new(tp: TomcatPlay) -> TomcatCraft {
        TomcatCraft { tp, park: Park::default(), wing: None, look_reset: false, silenced: 0 }
    }
    fn yaw_of(&self) -> f64 {
        let f = self.tp.a.forward();
        m::atan2(-f.x, -f.z)
    }
    /// `D.present()`
    pub fn is_present(&self) -> bool {
        self.tp.active && self.tp.alive && self.tp.ejected.is_none()
    }
    /// `D.frame(out)`
    pub fn frame_of(&self) -> Frame {
        let a = &self.tp.a;
        Frame { x: a.pos.x, y: a.pos.y, z: a.pos.z, yaw: self.yaw_of() }
    }
    /// `D.bounds()`
    pub fn bounds_of(&self) -> Option<Bounds> {
        if !(self.is_present() && self.tp.a.on_ground) {
            return None;
        }
        let y = self.yaw_of();
        let (c, s, ox) = (m::cos(y), m::sin(y), 0.8);
        let a = &self.tp.a;
        Some(Bounds {
            x: a.pos.x + ox * s,
            z: a.pos.z + ox * c,
            yaw: y,
            hl: 9.6,
            hw: 1.7,
            y0: a.pos.y - H0,
            y1: a.pos.y + 2.6,
        })
    }
    fn reset_look(&mut self) {
        self.look_reset = true;
    }
    fn run<W: TomcatCraftWorld + ?Sized, R>(
        &mut self,
        w: &mut W,
        mine: bool,
        f: impl FnOnce(&mut TomcatPlay, &mut dyn PlayWorld) -> R,
    ) -> R {
        let mut cw = Cw { w, park_on: &mut self.park.on, wing: &mut self.wing, mine };
        f(&mut self.tp, &mut cw)
    }
    /// `TP.silence()`: sound only.
    fn silence(&mut self) {
        self.silenced += 1;
    }

    // ---------------------------------------------------------------- taking a Tomcat
    /// `D.launch(o)`: 8 on the ALBATROSS deck from the helicopter, or the commander's order (`command`).
    pub fn launch<W: TomcatCraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, command: bool) -> LaunchStep {
        let mine = h.is("tomcat");
        if !w.zarch() {
            w.play().say("CLIMB OUT OF THE CAVE FIRST", 1.6);
            return LaunchStep::Done(Some(false));
        }
        if !w.carrier_ok() {
            w.play().say("NO CARRIER  -  NO TOMCATS", 1.6);
            return LaunchStep::Done(Some(false));
        }
        if command {
            if self.is_present() {
                return LaunchStep::Done(Some(false));
            }
            if w.cat_busy().is_some_and(|s| !s.is_empty()) {
                // (the JS asks twice: `if (ctx.catBusy && ctx.catBusy(D)) say(ctx.catBusy(D), 2)`)
                let b = w.cat_busy().unwrap_or_default();
                w.play().say(&b, 2.0);
                return LaunchStep::Done(Some(false));
            }
            let stowed = w.heli_on_deck() && !w.heli_stowed();
            if stowed {
                w.stow_heli();
            }
            if !self.run(w, mine, |p, pw| p.launch(pw)) {
                if stowed {
                    w.unstow_heli();
                }
                return LaunchStep::Done(Some(false));
            }
            self.park.on = false;
            self.wing = None;
            return LaunchStep::ControlThen;
        }
        if h.active == Some("tomcat") {
            let a = &self.tp.a;
            if self.tp.stopped_on_deck(w.play_ref()) || a.cat.is_some() || a.tow.is_some() {
                self.run(w, mine, |p, pw| p.respot(pw));
                w.turn_into_clear();
            } else {
                w.play().say("TRAP ON THE ALBATROSS FIRST: GEAR, FLAPS DN, HOOK DOWN", 2.0);
            }
            return LaunchStep::Done(None);
        }
        if self.is_present() && !self.park.on {
            return LaunchStep::Control;
        }
        if h.active != Some("heli") {
            let msg = if self.is_present() && self.park.on {
                "WALK TO THE PARKED TOMCAT AND CLIMB IN (Y AT THE LADDER, LEFT SIDE)"
            } else {
                "LAND THE HELICOPTER ON THE ALBATROSS TO TAKE A TOMCAT"
            };
            w.play().say(msg, 1.8);
            return LaunchStep::Done(None);
        }
        if !w.heli_on_deck() {
            w.play().say("LAND ON THE ALBATROSS TO TAKE A TOMCAT", 1.8);
            return LaunchStep::Done(None);
        }
        if w.cat_fouled() {
            w.play().say("CAT 1 IS FOULED  -  A PARKED JET IS ON IT", 1.8);
            return LaunchStep::Done(None);
        }
        if self.is_present() && self.park.on {
            w.stow_heli();
            self.park.on = false;
            if !self.run(w, mine, |p, pw| p.launch(pw)) {
                w.unstow_heli();
                return LaunchStep::Done(None);
            }
            // (`crafts.setActive('tomcat')` comes before turnIntoClear in the JS: it calls no craft)
            self.reset_look();
            w.turn_into_clear();
            return LaunchStep::SetActive;
        }
        if *w.tomcats() <= 0.0 {
            if *w.mat() < COST_TOMCAT {
                w.play().say(&format!("NO TOMCATS LEFT  -  A NEW ONE COSTS {COST_TOMCAT} MATERIEL"), 2.0);
                return LaunchStep::Done(None);
            }
            *w.mat() -= COST_TOMCAT;
            *w.tomcats() += 1.0;
            w.play().feed("NEW TOMCAT DELIVERED TO THE ALBATROSS", "good");
        }
        *w.tomcats() -= 1.0;
        w.stow_heli();
        if !self.run(w, mine, |p, pw| p.launch(pw)) {
            w.unstow_heli();
            *w.tomcats() += 1.0;
            return LaunchStep::Done(None);
        }
        self.park.on = false;
        self.reset_look();
        w.turn_into_clear();
        LaunchStep::SetActive
    }
    /// The rest of a command launch after `crafts.control('tomcat', 0, 'command')` answered `ok`.
    pub fn launch_after_control<W: TomcatCraftWorld + ?Sized>(&mut self, w: &mut W, ok: bool) -> bool {
        if !ok {
            return false;
        }
        self.reset_look();
        w.turn_into_clear();
        true
    }

    // ---------------------------------------------------------------- in and out
    /// `D.canExit()`
    pub fn can_exit_msg<W: TomcatCraftWorld + ?Sized>(&self, w: &W) -> String {
        let hold = self.tp.a.cat.as_ref().is_some_and(|c| !c.stroke);
        if self.tp.stopped_on_deck(w.play_ref()) || hold {
            String::new()
        } else {
            "STOP ON THE ALBATROSS DECK FIRST".into()
        }
    }
    /// `D.exitSpots()` for the host's seat `seat` (`crafts.seat`): that seat's exit, the right side, behind her.
    pub fn exit_spots(&self, seat: usize) -> Vec<Frame> {
        let f = self.frame_of();
        let yaw = self.yaw_of();
        let s = SEATS_EXIT.get(seat).copied().unwrap_or(SEATS_EXIT[0]);
        [s, [2.2, -H0, -5.0], [0.0, -H0, -12.0]]
            .iter()
            .map(|p| {
                let q = to_world(f, *p);
                Frame { x: q.x, y: q.y, z: q.z, yaw }
            })
            .collect()
    }
    /// `D.flying()`: in the air, rolling, or being shot off the cat.
    pub fn flying_now<W: TomcatCraftWorld + ?Sized>(&self, w: &W) -> bool {
        let a = &self.tp.a;
        self.is_present()
            && (!a.on_ground
                || a.cat.as_ref().is_some_and(|c| c.stroke)
                || (a.cat.is_none() && !self.tp.stopped_on_deck(w.play_ref())))
    }
    /// `D.recall()`
    pub fn recall<W: TomcatCraftWorld + ?Sized>(&mut self, w: &mut W) {
        if let Some(p) = self.wing.as_mut() {
            w.recall(p, &mut self.tp.a);
        }
    }
    /// `D.status()`
    pub fn status(&self) -> &'static str {
        if !self.is_present() {
            return "";
        }
        match &self.wing {
            Some(p) => match p.state {
                State::Cap | State::Climb => "CAP",
                State::Trapped => "RECOVERING",
                State::Cat => "LAUNCHING",
                _ => "RETURNING",
            },
            None if self.park.on => "PARKED ON DECK",
            None => "FLYING",
        }
    }
    /// `parkHere()`: the crew climbs down (engines off, canopy up, parking brake set); she rides the deck where she
    /// stopped.
    fn park_here<W: TomcatCraftWorld + ?Sized>(&mut self, w: &mut W) {
        if self.tp.a.tow.is_some() {
            w.deck_cancel();
        }
        self.wing = None;
        let a = &mut self.tp.a;
        if a.cat.is_some() {
            a.cat = None;
            a.launch_bar = false;
            self.park.cat = Some(true);
        } else {
            self.park.cat = Some(false);
        }
        self.tp.shutdown();
        self.tp.a.canopy_cmd = 1.0;
        self.tp.pbrake = true;
        self.tp.firing = false;
        self.silence();
        self.tp.seat = 0;
        let a = &self.tp.a;
        let yaw = self.yaw_of();
        let p = &mut self.park;
        p.x = a.pos.x;
        p.y = a.pos.y - H0;
        p.z = a.pos.z;
        p.yaw = yaw;
        p.plat = None;
        p.loc = None;
        w.settle(&mut self.park);
        self.park.on = true;
        if w.heli_stowed() {
            w.spot_heli();
        }
    }
    /// `D.lost(why, ejected)` when the program calls it itself.
    pub fn lost<W: TomcatCraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, why: &str, ejected: bool) {
        lost(w, &mut self.park.on, &mut self.wing, h.is("tomcat"), why, ejected)
    }
    /// `D.writeOff()`
    pub fn write_off<W: TomcatCraftWorld + ?Sized>(&mut self, w: &mut W) {
        w.deck_cancel();
        self.tp.stow();
        self.silence(); // (`P.stow` ends with `P.silence()`)
        self.park.on = false;
        *w.tomcat_down_t() = 0.0;
        self.wing = None;
    }
    /// `D.pl.sources()`: the AWG-9's big patch of sight ahead of the nose (from the avatar `Z`).
    pub fn sources(&self, z: &Avatar) -> Option<Vec<Source>> {
        if !self.tp.alive {
            return None;
        }
        let f = self.tp.a.forward();
        let l = m::hypot2(f.x, f.z);
        let l = if crate::truthy(l) { l } else { 1.0 };
        Some(vec![Source { x: z.pos.x + f.x / l * 600.0, z: z.pos.z + f.z / l * 600.0, r: 460.0 }])
    }
}

/// The seats' exit points (`D.seats[i].exit`).
const SEATS_EXIT: [[f64; 3]; 2] = [[-2.2, -H0, -5.4], [-2.2, -H0, -4.0]];

impl<W: TomcatCraftWorld + ?Sized> Craft<W> for TomcatCraft {
    fn id(&self) -> &str {
        "tomcat"
    }
    fn label(&self) -> &str {
        "TOMCAT"
    }
    fn kind(&self) -> crate::craft::Kind {
        "air"
    }
    /// The boarding ladder and steps are on the left side under the cockpits.
    fn seats(&self) -> Vec<Seat> {
        vec![
            Seat {
                id: "pilot",
                label: "PILOT",
                role: "driver",
                door: Some([-1.3, -1.3, -5.4]),
                exit: Some(SEATS_EXIT[0]),
                reach: Some(2.6),
                ..Seat::default()
            },
            Seat {
                id: "rio",
                label: "RIO",
                role: "crew",
                door: Some([-1.3, -1.3, -4.2]),
                exit: Some(SEATS_EXIT[1]),
                reach: Some(2.6),
                ..Seat::default()
            },
        ]
    }
    fn present(&self, _w: &W) -> bool {
        self.is_present()
    }
    fn frame(&self, _w: &W) -> Option<Frame> {
        Some(self.frame_of())
    }
    /// `D.enter(seat, from)`: from the wingman (where he is), the seat, from the deck on foot, or by the commander
    /// (the deck crew has her turning again: the start on the switches set, the engines cranked).
    fn enter(&mut self, w: &mut W, h: HostInfo, seat: usize, from: From) -> Js<bool> {
        if !self.is_present() {
            return Ok(false);
        }
        if let Some(p) = self.wing.take() {
            self.tp.thr = clamp_c(p.fd.thr, 0.0, 1.0);
            self.tp.thr_src = ThrSrc::Kb;
            self.tp.kb.pitch = 0.0;
            self.tp.kb.roll = 0.0;
            self.tp.kb.yaw = 0.0;
            self.tp.pbrake = false;
            let a = &self.tp.a;
            let msg = if a.on_ground {
                "YOU HAVE THE TOMCAT".to_string()
            } else {
                format!(
                    "YOU HAVE THE TOMCAT  -  {} FT  {} KT",
                    ngc_core::jsutil::js_num_str(m::round(a.pos.y * 3.28)),
                    ngc_core::jsutil::js_num_str(m::round(a.eas * 1.944))
                )
            };
            w.play().say(&msg, 2.0);
        }
        self.tp.seat = 0;
        if seat == 1 {
            self.run(w, h.is("tomcat"), |p, pw| p.set_seat(pw, 1));
        }
        if from == From::Foot {
            let s = if seat != 0 { "RIO" } else { "PILOT" };
            w.play().say(
                &format!(
                    "IN THE TOMCAT  -  {s}  ·  I: AUTO START (OR CRANK + THROTTLES BY HAND)  ·  8 TO THE CATAPULT  ·  [ ] SEAT  ·  Y CLIMB OUT"
                ),
                2.5,
            );
            self.reset_look();
            self.tp.a.canopy_cmd = 0.0;
        }
        if from == From::Command {
            self.reset_look();
            if self.park.on {
                self.tp.a.canopy_cmd = 0.0;
                self.tp.pbrake = true;
                start_set(&mut self.tp.ss, true);
                for e in self.tp.a.eng.iter_mut() {
                    if !e.run && e.n < 0.5 {
                        e.start = 0.01;
                    }
                }
            }
        }
        self.park.on = false;
        Ok(true)
    }
    fn can_exit(&self, w: &W) -> String {
        self.can_exit_msg(w)
    }
    /// `D.setSeat(i)` = `TP.setSeat(i)` (the host's [ / ]).
    fn set_seat(&mut self, w: &mut W, i: usize) -> Option<bool> {
        // (the host's `crafts.active === D` is this craft whenever it cycles its seats)
        Some(self.run(w, true, |p, pw| p.set_seat(pw, i)))
    }
    fn has_set_seat(&self) -> bool {
        true
    }
    /// `D.exit(next)`: flying when the commander switches away, the wingman flies her; otherwise she parks here.
    fn exit(&mut self, w: &mut W, _h: HostInfo, next: Option<&str>) -> Js<()> {
        if self.is_present() && self.flying_now(w) && next.is_some_and(|n| n != "tomcat") {
            self.wing = Some(w.create_wingman(&mut self.tp.a));
            self.tp.firing = false;
            self.silence();
            self.tp.seat = 0;
            self.tp.a.canopy_cmd = 0.0;
            let msg = if self.tp.a.on_ground {
                "TOMCAT: THE DECK CREW HAS HER"
            } else {
                "TOMCAT: WINGMAN HAS THE JET  -  CAP OVER THE ALBATROSS"
            };
            w.play().feed(msg, "info");
            return Ok(());
        }
        self.park_here(w);
        Ok(())
    }
    /// `D.idle(dt)`: the wingman flies her; parked on deck the engines spool down and cool, the canopy opens.
    fn idle(&mut self, w: &mut W, h: HostInfo, dt: f64) {
        if let Some(mut p) = self.wing.take() {
            if !self.is_present() {
                return;
            }
            let now = w.now();
            let mut lost_now: Option<(String, bool)> = None;
            {
                let (pw, ai) = w.wing_worlds();
                let mut dw = Deferred { w: pw, lost: &mut lost_now };
                self.tp.wingman(&mut dw, dt, &mut p, ai, now);
            }
            self.wing = Some(p);
            if let Some((why, ej)) = lost_now {
                // (tomcatplay's lose ends with onLost: nothing of the layer's call follows it)
                lost(w, &mut self.park.on, &mut self.wing, h.is("tomcat"), &why, ej);
            }
            if self.wing.as_ref().is_some_and(|p| p.recovered) && self.tp.a.on_ground && self.tp.a.wire.is_none() {
                w.play().feed("TOMCAT RECOVERED ABOARD THE ALBATROSS", "good");
                self.park_here(w);
            }
            return;
        }
        if !self.park.on || !self.is_present() {
            return;
        }
        for e in self.tp.a.eng.iter_mut() {
            e.n = crate::max(0.0, e.n - 0.1 * dt);
            e.ab = 0.0;
            e.egt += (20.0 - e.egt) * crate::min(1.0, 0.1 * dt);
        }
        self.tp.a.canopy = crate::min(1.0, self.tp.a.canopy + dt * 0.25);
        self.park.dt = Some(dt);
    }
    fn has_after_war(&self) -> bool {
        true
    }
    /// `D.afterWar()`: after the ships moved, she rides the deck exactly on the spot she stopped.
    fn after_war(&mut self, w: &mut W, _h: HostInfo) {
        if !self.park.on || !self.is_present() {
            return;
        }
        w.carry(&mut self.park);
        let dt = crate::max(self.park.dt.filter(|&d| crate::truthy(d)).unwrap_or(0.016), 1e-3);
        if let Some(c) = self.park.carried {
            let a = &mut self.tp.a;
            a.pos = Vector3::new(self.park.x, self.park.y + H0, self.park.z);
            if crate::truthy(c.dyaw) {
                a.q = a.q.premultiply(Quaternion::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), c.dyaw));
            }
            a.vel = Vector3::new(c.dx / dt, c.dy / dt, c.dz / dt);
        }
        w.settle(&mut self.park);
    }
    /// `D.update(dt, inp)`: the layer flies; the avatar follows (the player's seat under its canopy after an ejection).
    fn update(&mut self, w: &mut W, h: HostInfo, dt: f64, z: &mut Avatar) {
        let inp = w.tomcat_input();
        self.run(w, h.is("tomcat"), |p, pw| p.update(pw, dt, &inp));
        let a = &self.tp.a;
        match (self.tp.eject_pos(), &self.tp.ejected) {
            (Some(e), Some(ej)) => {
                z.pos = e;
                z.vel = ej.seats[self.tp.seat].vel;
            }
            _ => {
                z.pos = a.pos;
                z.vel = a.vel;
            }
        }
        z.landed = a.on_ground;
        let f = a.forward();
        let fl = m::hypot2(f.x, f.z);
        if fl > 0.15 {
            z.facing = (f.x / fl, f.z / fl);
        }
        if self.tp.alive && self.tp.eject_pos().is_none() {
            w.advise(dt);
        }
        if *w.tomcat_down_t() > 0.0 {
            *w.tomcat_down_t() -= dt;
            if *w.tomcat_down_t() <= 0.0 && !w.over() {
                self.tp.stow();
                self.silence();
                self.park.on = false;
                let msg = if w.carrier_ok() { "HELICOPTER ON THE ALBATROSS" } else { "HELICOPTER ON THE HOME PAD" };
                w.to_heli(msg);
            }
        }
    }
    /// `D.key(code)`: J toggles the HOTAS; the layer's keys; the helicopter's own keys are swallowed.
    fn key(&mut self, w: &mut W, h: HostInfo, code: &str, _shift: bool) -> bool {
        if code == "KeyJ" {
            w.ctl_toggle();
            return true;
        }
        if self.run(w, h.is("tomcat"), |p, pw| p.key(pw, code)) {
            return true;
        }
        ["KeyH", "KeyI", "KeyO", "KeyU", "KeyL", "KeyN", "KeyC", "KeyB"].contains(&code)
    }
    fn first_person(&self, _w: &W) -> bool {
        false // (`ctx.view.cockpit && alive && !ejected`: the program's view)
    }
    fn hurt(&mut self, w: &mut W, h: HostInfo, amount: f64, why: &str, _at: Option<Vector3>) {
        let now = w.now();
        self.run(w, h.is("tomcat"), |p, pw| p.hurt(pw, amount, why, now));
    }
    fn bounds(&self, _w: &W) -> Option<Vec<Bounds>> {
        self.bounds_of().map(|b| vec![b])
    }
    /// `D.pl` (`sources` reads the avatar: [`TomcatCraft::sources`]).
    fn pl(&self, _w: &W) -> Pl {
        Pl {
            alive: Some(self.tp.alive && self.tp.ejected.is_none()),
            in_cave: Some(false),
            landed: Some(false),
            hit_r: Some(5.5),
            sight: Some(260.0),
            sources: None,
            detect: None,
            cap_time: None,
        }
    }
}
