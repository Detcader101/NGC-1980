//! game/js/craftjet.js `createJetCraft`: the HORNET as a craft. The flying is [`JetPlay`]'s (jetplay.rs); this is what
//! main.js used to hold: taking a jet from the ALBATROSS's deck (5), getting out on deck and walking away (Y: she stays
//! parked and rides the carrier), climbing back in, the wingman who flies her while the player is elsewhere, losing
//! her, the keys, the status line and what war.js sees.
//!
//! Where the JS calls the craft host itself (`crafts.control` / `crafts.setActive` inside `launch`) the port returns a
//! [`LaunchStep`] and the host runs that step (and, for a command launch, [`JetCraft::launch_after_control`]) in the JS
//! order.
//!
//! The host world is [`JetCraftWorld`]: main.js's ctx for this craft plus the player layer's own world
//! ([`JetCraftWorld::play`]); `jetplay`'s `onLost` is main.js's `D.lost` ([`JetCraft`] intercepts it).
//! The wingman (units/commander/wingman.js: ngc-war) is the world's: [`JetCraftWorld::create_wingman`] and
//! [`JetCraftWorld::recall`] make and recall the [`Pilot`]; the craft flies her with it through
//! [`JetPlay::wingman`].
//!
//! Not here (the program's): `camera`, `render`, `silence`, `hud`, `fov` / `zoomK`, the sounds `sfx.jetGun?.(false)` /
//! `sfx.seeker?.(0)` where the JS stops the gun and the seeker tone ([`JetCraft::guns_off`] counts them), `head`
//! re-centring and `JP.snapChase()` ([`JetCraft::look_reset`]).

use crate::SurfVel;
use crate::airframe::{Airframe, Carrier};
use crate::cmdisp::DropCm;
use crate::craft::{Avatar, Bounds, Craft, Frame, From, HostInfo, Js, Pl, Seat, Source, to_world};
use crate::jetplay::{JetInput, JetPlay, ThrSrc};
use crate::pilot::{Pilot, PilotEnv, State};
use crate::playkit::{Island, PlayProj, PlayUnit, PlayWorld, RwrThreat};
use ngc_core::jsmath as m;
use ngc_core::three::{Quaternion, Vector3};

/// war.js `COST.jet`: a new Hornet's price in materiel.
pub const COST_JET: f64 = 80.0;

fn clamp_c(v: f64, a: f64, b: f64) -> f64 {
    crate::min(b, crate::max(a, v))
}

/// platform.js's link of a parked object to its ship (`o.loc`), the platform layer's: the craft only clears it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlatLoc {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub wx: f64,
    pub wy: f64,
    pub wz: f64,
    pub syaw: f64,
    pub ly: Option<f64>,
}
/// `o.carried`: the ship's motion `carry` added.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Carried {
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub dyaw: f64,
}
/// `park`: where she stands parked on deck (x, y = the deck under the wheels, z, yaw) and her link to the ship.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Park {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    /// `park.plat`: the ship (the platform layer's id)
    pub plat: Option<u64>,
    pub loc: Option<PlatLoc>,
    pub carried: Option<Carried>,
    pub on: bool,
    /// `park.cat`: she was on the catapult when the pilot climbed out (undefined until the first park)
    pub cat: Option<bool>,
    /// `park.dt`: the last idle frame's dt (undefined until then)
    pub dt: Option<f64>,
}

/// main.js's ctx for the Hornet craft (and `G`), plus the layer's world.
pub trait JetCraftWorld {
    /// The player layer's world (jetplay.js's ctx). Its `on_lost` is not called through here: the craft runs `D.lost`.
    fn play(&mut self) -> &mut dyn PlayWorld;
    fn play_ref(&self) -> &dyn PlayWorld;
    /// The layer's world and the AI pilot's world at once (`JP.wingman(dt, D.wing, ctx.aiEnv)`).
    fn wing_worlds(&mut self) -> (&mut dyn PlayWorld, &mut dyn PilotEnv);
    /// What `D.update(dt, inp)` hands `JP.update` this frame (the keys, CTL.state, the trigger, performance.now()).
    fn jet_input(&self) -> JetInput;
    /// `performance.now()` (ms: `JP.hurt`'s clock)
    fn now(&self) -> f64;
    /// `G.mode === 'zarch'` (not in a cave)
    fn zarch(&self) -> bool;
    /// `war.carrier` exists and is not sinking
    fn carrier_ok(&self) -> bool;
    /// `G.jets`, `G.mat`, `G.jetDownT`, `G.over`
    fn jets(&mut self) -> &mut f64;
    fn mat(&mut self) -> &mut f64;
    fn jet_down_t(&mut self) -> &mut f64;
    fn over(&self) -> bool;
    /// `ctx.catBusy && ctx.catBusy(D)` (`None` or '': free)
    fn cat_busy(&mut self) -> Option<String> {
        None
    }
    fn heli_on_deck(&mut self) -> bool;
    fn heli_stowed(&mut self) -> bool;
    fn stow_heli(&mut self);
    fn unstow_heli(&mut self);
    fn spot_heli(&mut self);
    fn turn_into_clear(&mut self);
    /// `ctx.deckCancel?.(J)`: out of the deck crew's launch queue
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
    /// `ctx.createWingman(J, 'HORNET', 'HORNET')` (ngc-war wingman.rs `create_wingman`)
    fn create_wingman(&mut self, j: &mut Airframe) -> Pilot;
    /// `D.wing.recall()` (ngc-war wingman.rs `recall`)
    fn recall(&mut self, _p: &mut Pilot, _j: &mut Airframe) {}
}

/// What the host does to finish a `launch` the JS finished by calling it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchStep {
    /// The JS's return value (`undefined` = `None`).
    Done(Option<bool>),
    /// `crafts.setActive('jet')`, then nothing (the rest is done).
    SetActive,
    /// `crafts.control('jet', 0, 'command')` and return `undefined` (she is out with the wingman: take her where she is)
    Control,
    /// `crafts.control('jet', 0, 'command')`, then [`JetCraft::launch_after_control`] with its answer.
    ControlThen,
}

/// The HORNET craft (`D`).
#[derive(Clone)]
pub struct JetCraft {
    pub jp: JetPlay,
    pub park: Park,
    /// `D.wing`: the AI wingman flying her while the player is elsewhere
    pub wing: Option<Pilot>,
    /// Set where the JS re-centres the head and snaps the chase camera (the program clears it).
    pub look_reset: bool,
    /// Times the JS stopped the gun and the seeker tone (`sfx.jetGun?.(false); sfx.seeker?.(0)`); the program's sound.
    pub guns_off: u32,
}

/// The layer's world while the craft runs the layer: everything forwarded, `onLost` is `D.lost`.
struct Cw<'a, W: ?Sized> {
    w: &'a mut W,
    park_on: &'a mut bool,
    wing: &'a mut Option<Pilot>,
    mine: bool,
}
/// `D.lost(why, ejected)`
fn lost<W: JetCraftWorld + ?Sized>(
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
    w.play().feed(if ejected { "HORNET LOST  -  PILOT RECOVERED" } else { "HORNET AND PILOT LOST" }, "bad");
    if mine {
        *w.jet_down_t() = if ejected { 0.5 } else { 3.0 };
        if ejected {
            w.play().say(why, 2.5);
        }
    }
    w.on_unit_lost("jet", why, mine);
}
macro_rules! fwd {
    ($s:ident . $f:ident ( $($a:expr),* )) => { $s.w.play().$f($($a),*) };
}
impl<W: JetCraftWorld + ?Sized> PlayWorld for Cw<'_, W> {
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
    fn on_eject(&mut self) {
        fwd!(self.on_eject())
    }
    fn toggle_view(&mut self) {
        fwd!(self.toggle_view())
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

impl JetCraft {
    pub fn new(jp: JetPlay) -> JetCraft {
        JetCraft { jp, park: Park::default(), wing: None, look_reset: false, guns_off: 0 }
    }
    fn yaw_of(&self) -> f64 {
        let f = self.jp.j.forward();
        m::atan2(-f.x, -f.z)
    }
    /// `D.present()`
    pub fn is_present(&self) -> bool {
        self.jp.active && self.jp.alive && self.jp.ejected.is_none()
    }
    /// `D.frame(out)`
    pub fn frame_of(&self) -> Frame {
        let j = &self.jp.j;
        Frame { x: j.pos.x, y: j.pos.y, z: j.pos.z, yaw: self.yaw_of() }
    }
    /// `D.bounds()`
    pub fn bounds_of(&self) -> Option<Bounds> {
        if !(self.is_present() && self.jp.j.on_ground) {
            return None;
        }
        let y = self.yaw_of();
        let (c, s, ox) = (m::cos(y), m::sin(y), 1.2);
        let j = &self.jp.j;
        Some(Bounds {
            x: j.pos.x + ox * s,
            z: j.pos.z + ox * c,
            yaw: y,
            hl: 8.2,
            hw: 1.5,
            y0: j.pos.y - 1.7,
            y1: j.pos.y + 3.0,
        })
    }
    fn reset_look(&mut self) {
        self.look_reset = true;
    }
    fn run<W: JetCraftWorld + ?Sized, R>(
        &mut self,
        w: &mut W,
        mine: bool,
        f: impl FnOnce(&mut JetPlay, &mut dyn PlayWorld) -> R,
    ) -> R {
        let mut cw = Cw { w, park_on: &mut self.park.on, wing: &mut self.wing, mine };
        f(&mut self.jp, &mut cw)
    }

    // ---------------------------------------------------------------- taking a jet
    /// `D.launch(o)`: 5 on the ALBATROSS deck from the helicopter, or the commander's order (`command`).
    pub fn launch<W: JetCraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, command: bool) -> LaunchStep {
        let mine = h.is("jet");
        if !w.zarch() {
            w.play().say("CLIMB OUT OF THE CAVE FIRST", 1.6);
            return LaunchStep::Done(Some(false));
        }
        if !w.carrier_ok() {
            w.play().say("NO CARRIER  -  NO JETS", 1.6);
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
        if h.active == Some("jet") {
            let j = &self.jp.j;
            if self.jp.stopped_on_deck(w.play_ref()) || j.cat.is_some() || j.tow.is_some() {
                self.run(w, mine, |p, pw| p.respot(pw));
                w.turn_into_clear();
            } else {
                w.play().say("TRAP ON THE ALBATROSS FIRST: GEAR, FLAPS FULL, HOOK DOWN", 2.0);
            }
            return LaunchStep::Done(None);
        }
        if self.is_present() && !self.park.on {
            return LaunchStep::Control;
        }
        if h.active != Some("heli") {
            let msg = if self.is_present() && self.park.on {
                "WALK TO THE PARKED HORNET AND GET IN (Y)"
            } else {
                "LAND THE HELICOPTER ON THE ALBATROSS TO TAKE A JET"
            };
            w.play().say(msg, 1.8);
            return LaunchStep::Done(None);
        }
        if !w.heli_on_deck() {
            w.play().say("LAND ON THE ALBATROSS TO TAKE A JET", 1.8);
            return LaunchStep::Done(None);
        }
        if self.is_present() && self.park.on {
            w.stow_heli();
            self.park.on = false;
            if !self.run(w, mine, |p, pw| p.launch(pw)) {
                w.unstow_heli();
                return LaunchStep::Done(None);
            }
            self.reset_look();
            w.turn_into_clear();
            return LaunchStep::SetActive;
        }
        if *w.jets() <= 0.0 {
            if *w.mat() < COST_JET {
                w.play().say(&format!("NO HORNETS LEFT  -  A NEW ONE COSTS {COST_JET} MATERIEL"), 2.0);
                return LaunchStep::Done(None);
            }
            *w.mat() -= COST_JET;
            *w.jets() += 1.0;
            w.play().feed("NEW HORNET DELIVERED TO THE ALBATROSS", "good");
        }
        *w.jets() -= 1.0;
        w.stow_heli();
        if !self.run(w, mine, |p, pw| p.launch(pw)) {
            w.unstow_heli();
            *w.jets() += 1.0;
            return LaunchStep::Done(None);
        }
        self.park.on = false;
        self.reset_look();
        w.turn_into_clear();
        LaunchStep::SetActive
    }
    /// The rest of a command launch after `crafts.control('jet', 0, 'command')` answered `ok`.
    pub fn launch_after_control<W: JetCraftWorld + ?Sized>(&mut self, w: &mut W, ok: bool) -> bool {
        if !ok {
            return false;
        }
        self.reset_look();
        w.turn_into_clear();
        true
    }

    // ---------------------------------------------------------------- in and out
    /// `D.canExit()`
    pub fn can_exit_msg<W: JetCraftWorld + ?Sized>(&self, w: &W) -> String {
        let hold = self.jp.j.cat.as_ref().is_some_and(|c| !c.stroke);
        if self.jp.stopped_on_deck(w.play_ref()) || hold {
            String::new()
        } else {
            "STOP ON THE ALBATROSS DECK FIRST".into()
        }
    }
    /// `D.exitSpots()`
    pub fn exit_spots(&self) -> Vec<Frame> {
        let f = self.frame_of();
        let yaw = self.yaw_of();
        [[-2.3, -1.92, -3.4], [2.3, -1.92, -3.4], [0.0, -1.92, -11.0]]
            .iter()
            .map(|p| {
                let q = to_world(f, *p);
                Frame { x: q.x, y: q.y, z: q.z, yaw }
            })
            .collect()
    }
    /// `D.flying()`: in the air, rolling, or being shot off the cat.
    pub fn flying_now<W: JetCraftWorld + ?Sized>(&self, w: &W) -> bool {
        let j = &self.jp.j;
        self.is_present()
            && (!j.on_ground
                || j.cat.as_ref().is_some_and(|c| c.stroke)
                || (j.cat.is_none() && !self.jp.stopped_on_deck(w.play_ref())))
    }
    /// `D.recall()`
    pub fn recall<W: JetCraftWorld + ?Sized>(&mut self, w: &mut W) {
        if let Some(p) = self.wing.as_mut() {
            w.recall(p, &mut self.jp.j);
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
    /// `parkHere()`: the pilot climbs down; she stays where she stopped and rides the deck.
    fn park_here<W: JetCraftWorld + ?Sized>(&mut self, w: &mut W) {
        if self.jp.j.tow.is_some() {
            w.deck_cancel();
        }
        self.wing = None;
        let j = &mut self.jp.j;
        if j.cat.is_some() {
            j.cat = None;
            j.launch_bar = false;
            self.park.cat = Some(true);
        } else {
            self.park.cat = Some(false);
        }
        for e in j.eng.iter_mut() {
            e.run = false;
            e.start = 0.0;
        }
        j.canopy_cmd = 1.0;
        self.jp.pbrake = true;
        self.jp.firing = false;
        self.guns_off += 1;
        let j = &self.jp.j;
        let yaw = self.yaw_of();
        let p = &mut self.park;
        p.x = j.pos.x;
        p.y = j.pos.y - 1.92;
        p.z = j.pos.z;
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
    pub fn lost<W: JetCraftWorld + ?Sized>(&mut self, w: &mut W, h: HostInfo, why: &str, ejected: bool) {
        lost(w, &mut self.park.on, &mut self.wing, h.is("jet"), why, ejected)
    }
    /// `D.writeOff()`
    pub fn write_off<W: JetCraftWorld + ?Sized>(&mut self, w: &mut W) {
        w.deck_cancel();
        self.jp.stow();
        self.park.on = false;
        *w.jet_down_t() = 0.0;
        self.wing = None;
    }
    /// `D.pl.sources()`: the radar's patch of sight ahead of the nose (from the avatar `Z`).
    pub fn sources(&self, z: &Avatar) -> Option<Vec<Source>> {
        if !self.jp.alive {
            return None;
        }
        let f = self.jp.j.forward();
        let l = m::hypot2(f.x, f.z);
        let l = if crate::truthy(l) { l } else { 1.0 };
        Some(vec![Source { x: z.pos.x + f.x / l * 420.0, z: z.pos.z + f.z / l * 420.0, r: 320.0 }])
    }
}

impl<W: JetCraftWorld + ?Sized> Craft<W> for JetCraft {
    fn id(&self) -> &str {
        "jet"
    }
    fn label(&self) -> &str {
        "HORNET"
    }
    fn kind(&self) -> crate::craft::Kind {
        "air"
    }
    fn seats(&self) -> Vec<Seat> {
        vec![Seat {
            id: "pilot",
            label: "PILOT",
            role: "driver",
            door: Some([-1.7, -0.9, -3.2]),
            exit: Some([-2.3, -1.92, -3.4]),
            reach: Some(2.4),
            ..Seat::default()
        }]
    }
    fn present(&self, _w: &W) -> bool {
        self.is_present()
    }
    fn frame(&self, _w: &W) -> Option<Frame> {
        Some(self.frame_of())
    }
    /// `D.enter(seat, from)`: from the wingman (where he is, the throttle where he had it), from the deck on foot, or
    /// by the commander (the deck crew has her turning again).
    fn enter(&mut self, w: &mut W, _h: HostInfo, _seat: usize, from: From) -> Js<bool> {
        if !self.is_present() {
            return Ok(false);
        }
        if let Some(p) = self.wing.take() {
            self.jp.thr = clamp_c(p.fd.thr, 0.0, 1.0);
            self.jp.thr_src = ThrSrc::Kb;
            self.jp.kb.pitch = 0.0;
            self.jp.kb.roll = 0.0;
            self.jp.kb.yaw = 0.0;
            self.jp.pbrake = false;
            let j = &self.jp.j;
            let msg = if j.on_ground {
                "YOU HAVE THE HORNET".to_string()
            } else {
                format!(
                    "YOU HAVE THE HORNET  -  {} FT  {} KT",
                    ngc_core::jsutil::js_num_str(m::round(j.pos.y * 3.28)),
                    ngc_core::jsutil::js_num_str(m::round(j.eas * 1.944))
                )
            };
            w.play().say(&msg, 2.0);
        }
        if from == From::Foot {
            w.play().say("IN THE HORNET  -  I ENGINES  ·  5 TO THE CATAPULT  ·  Y GET OUT", 2.5);
            self.reset_look();
            self.jp.j.canopy_cmd = 0.0;
        }
        if from == From::Command {
            self.reset_look();
            if self.park.on {
                self.jp.j.canopy_cmd = 0.0;
                self.jp.pbrake = true;
                for e in self.jp.j.eng.iter_mut() {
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
    /// `D.exit(next)`: flying when the commander switches away, the wingman flies her; otherwise she parks here.
    fn exit(&mut self, w: &mut W, _h: HostInfo, next: Option<&str>) -> Js<()> {
        if self.is_present() && self.flying_now(w) && next.is_some_and(|n| n != "jet") {
            self.wing = Some(w.create_wingman(&mut self.jp.j));
            self.jp.firing = false;
            self.guns_off += 1;
            self.jp.j.canopy_cmd = 0.0;
            let msg = if self.jp.j.on_ground {
                "HORNET: THE DECK CREW HAS HER"
            } else {
                "HORNET: WINGMAN HAS THE JET  -  CAP OVER THE ALBATROSS"
            };
            w.play().feed(msg, "info");
            return Ok(());
        }
        self.park_here(w);
        Ok(())
    }
    /// `D.idle(dt)`: the wingman flies her; parked on deck the engines spool down and the canopy opens.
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
                self.jp.wingman(&mut dw, dt, &mut p, ai, now);
            }
            self.wing = Some(p);
            if let Some((why, ej)) = lost_now {
                // (jetplay's lose ends with onLost: nothing of the layer's call follows it)
                lost(w, &mut self.park.on, &mut self.wing, h.is("jet"), &why, ej);
            }
            if self.wing.as_ref().is_some_and(|p| p.recovered) && self.jp.j.on_ground && self.jp.j.wire.is_none() {
                w.play().feed("HORNET RECOVERED ABOARD THE ALBATROSS", "good");
                self.park_here(w);
            }
            return;
        }
        if !self.park.on || !self.is_present() {
            return;
        }
        for e in self.jp.j.eng.iter_mut() {
            e.n = crate::max(0.0, e.n - 0.12 * dt);
            e.ab = 0.0;
        }
        self.jp.j.canopy = crate::min(1.0, self.jp.j.canopy + dt * 0.25);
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
            let j = &mut self.jp.j;
            j.pos = Vector3::new(self.park.x, self.park.y + 1.92, self.park.z);
            if crate::truthy(c.dyaw) {
                j.q = j.q.premultiply(Quaternion::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), c.dyaw));
            }
            j.vel = Vector3::new(c.dx / dt, c.dy / dt, c.dz / dt);
        }
        w.settle(&mut self.park);
    }
    /// `D.update(dt, inp)`: the layer flies; the avatar follows (the ejected pilot when there is one).
    fn update(&mut self, w: &mut W, h: HostInfo, dt: f64, z: &mut Avatar) {
        let inp = w.jet_input();
        self.run(w, h.is("jet"), |p, pw| p.update(pw, dt, &inp));
        let j = &self.jp.j;
        match &self.jp.ejected {
            Some(e) => {
                z.pos = e.pos;
                z.vel = e.vel;
            }
            None => {
                z.pos = j.pos;
                z.vel = j.vel;
            }
        }
        z.landed = j.on_ground;
        let f = j.forward();
        let fl = m::hypot2(f.x, f.z);
        if fl > 0.15 {
            z.facing = (f.x / fl, f.z / fl);
        }
        if self.jp.alive && self.jp.ejected.is_none() {
            w.advise(dt);
        }
        if *w.jet_down_t() > 0.0 {
            *w.jet_down_t() -= dt;
            if *w.jet_down_t() <= 0.0 && !w.over() {
                self.jp.stow();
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
        if self.run(w, h.is("jet"), |p, pw| p.key(pw, code)) {
            return true;
        }
        ["KeyH", "KeyI", "KeyO", "KeyU", "KeyL", "KeyN"].contains(&code)
    }
    fn first_person(&self, _w: &W) -> bool {
        false // (`ctx.view.cockpit && alive && !ejected`: the program's view)
    }
    fn hurt(&mut self, w: &mut W, h: HostInfo, amount: f64, why: &str, _at: Option<Vector3>) {
        let now = w.now();
        self.run(w, h.is("jet"), |p, pw| p.hurt(pw, amount, why, now));
    }
    fn bounds(&self, _w: &W) -> Option<Vec<Bounds>> {
        self.bounds_of().map(|b| vec![b])
    }
    /// `D.pl` (`sources` reads the avatar: [`JetCraft::sources`]).
    fn pl(&self, _w: &W) -> Pl {
        Pl {
            alive: Some(self.jp.alive && self.jp.ejected.is_none()),
            in_cave: Some(false),
            landed: Some(false),
            hit_r: Some(4.5),
            sight: Some(220.0),
            sources: None,
            detect: None,
            cap_time: None,
        }
    }
}

/// The layer's world during `JP.wingman` (and crafttomcat.rs's `TP.wingman`): `onLost` is kept for `D.lost` right
/// after the call.
pub(crate) struct Deferred<'a, 'b> {
    pub(crate) w: &'a mut dyn PlayWorld,
    pub(crate) lost: &'b mut Option<(String, bool)>,
}
impl PlayWorld for Deferred<'_, '_> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        self.w.ground_y(x, z)
    }
    fn water_at(&self, x: f64, z: f64) -> bool {
        self.w.water_at(x, z)
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        self.w.surf_vel(x, z)
    }
    fn carrier(&self) -> Option<Carrier<'_>> {
        self.w.carrier()
    }
    fn on_carrier(&self, x: f64, z: f64) -> bool {
        self.w.on_carrier(x, z)
    }
    fn units(&self) -> &[PlayUnit] {
        self.w.units()
    }
    fn proj(&self) -> &[PlayProj] {
        self.w.proj()
    }
    fn rwr(&self) -> (f64, &[RwrThreat]) {
        self.w.rwr()
    }
    fn rnd(&mut self) -> f64 {
        self.w.rnd()
    }
    fn cat_clear(&mut self) -> bool {
        self.w.cat_clear()
    }
    fn take_fuel(&mut self, units: f64) -> f64 {
        self.w.take_fuel(units)
    }
    fn deck_spot(&mut self, a: &mut Airframe, who: &str) -> Option<String> {
        self.w.deck_spot(a, who)
    }
    fn deck_status(&mut self, a: &Airframe) -> String {
        self.w.deck_status(a)
    }
    fn say(&mut self, text: &str, secs: f64) {
        self.w.say(text, secs)
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.w.feed(text, kind)
    }
    fn fx(&mut self, kind: &str, args: &[f64]) {
        self.w.fx(kind, args)
    }
    fn fire_missile(&mut self, p: Vector3, v: Vector3, tgt: Option<u64>) {
        self.w.fire_missile(p, v, tgt)
    }
    fn fire_jet_gun(&mut self, p: Vector3, v: Vector3) {
        self.w.fire_jet_gun(p, v)
    }
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) -> u64 {
        self.w.drop_bomb(p, v)
    }
    fn drop_cm(&mut self, d: DropCm) {
        self.w.drop_cm(d)
    }
    fn add_score(&mut self, n: f64) {
        self.w.add_score(n)
    }
    fn on_lost(&mut self, why: &str, ejected: bool) {
        *self.lost = Some((why.to_string(), ejected));
    }
    fn on_eject(&mut self) {
        self.w.on_eject()
    }
    fn toggle_view(&mut self) {
        self.w.toggle_view()
    }
    fn voice(&mut self, msg: &str, every: f64) {
        self.w.voice(msg, every)
    }
    fn wing_tip_world(&mut self, side: f64) -> Vector3 {
        self.w.wing_tip_world(side)
    }
    fn selected_island(&self) -> Option<Island> {
        self.w.selected_island()
    }
}
