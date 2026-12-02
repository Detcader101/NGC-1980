//! basecraft.js `createC130Sortie`: the C-130H as a base craft: placing it (spawnAt / parkAt / lineUp), in and out
//! (the crew flies her home when the player leaves in the air), the pilot's inputs (keyboard and HOTAS), the HOLD and
//! HOME autopilots and the keyboard's hands-off attitude hold, the flight engineer's start and shutdown, the component
//! damage and its AI crew, the base's obstacles, the sortie and the hand-in, losing her, keys and the flight deck's
//! switches, what war.js sees.
//!
//! Golden: tools/golden/air/c130sortie.mjs (the real craft under Node). Not here (the program's): the camera, the
//! model's pose, the flight deck's drawing (`deck.update` with the caution lights and the checklist), the sound, the
//! damage view, `hud()` / `menuNote()` (UI strings). Each is listed in findings/native-air.md with the data it gets.

use super::home::{HomeState, home_autopilot};
use super::ops::{BaseCraft, Mode, Sortie};
use super::{BaseLayout, Spot, Which, clamp, depart_end_of, rwy};
use crate::c130::{ApCmd, C130, Cond, Ctl, Env};
use crate::c130damage::{C130Damage, C130DmgEvent, c130_parts};
use crate::craft::{Avatar, Bounds, Craft, Frame, From, HostInfo, Js, Pl, Seat, to_world};
use crate::heli::HotasState;
use crate::{max, min, or0};
use ngc_core::damagecore::HitAt;
use ngc_core::dice::Dice;
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::f64::consts::PI;

/// T.O. 1C-130H-1: 3, 4, 2, 1 (the GTC feeds no. 3 first)
pub const START_ORDER: [usize; 4] = [2, 3, 1, 0];
/// c130model.js `C130M.LENGTH`
pub const LENGTH: f64 = 29.79;

/// The keys the C-130 reads (`ctx.keyDown(...)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C130Keys {
    /// D / ArrowRight
    pub right: bool,
    /// A / ArrowLeft
    pub left: bool,
    /// S / ArrowDown
    pub down: bool,
    /// W / ArrowUp
    pub up: bool,
    pub e: bool,
    pub q: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub r: bool,
    pub period: bool,
    pub comma: bool,
    pub space: bool,
    pub bracket_right: bool,
    pub bracket_left: bool,
}
impl C130Keys {
    /// From the held DOM `code`s.
    pub fn from_codes(held: &[&str]) -> C130Keys {
        let h = |c: &[&str]| c.iter().any(|k| held.contains(k));
        C130Keys {
            right: h(&["KeyD", "ArrowRight"]),
            left: h(&["KeyA", "ArrowLeft"]),
            down: h(&["KeyS", "ArrowDown"]),
            up: h(&["KeyW", "ArrowUp"]),
            e: h(&["KeyE"]),
            q: h(&["KeyQ"]),
            shift: h(&["ShiftLeft", "ShiftRight"]),
            ctrl: h(&["ControlLeft", "ControlRight"]),
            r: h(&["KeyR"]),
            period: h(&["Period"]),
            comma: h(&["Comma"]),
            space: h(&["Space"]),
            bracket_right: h(&["BracketRight"]),
            bracket_left: h(&["BracketLeft"]),
        }
    }
}

/// What the C-130 needs of main.js's ctx (BASE_CTX).
pub trait C130World {
    /// `ctx.terrainH(x, z)` (the C-130's ground is `max(terrainH, 0)`, the sea where `terrainH <= 0`)
    fn terrain_h(&self, x: f64, z: f64) -> f64;
    /// The held keys (`ctx.keyDown`).
    fn keys(&self) -> C130Keys;
    /// `ctx.hwOn() ? ctx.CTL.state : null`
    fn hotas(&self) -> Option<HotasState>;
    /// `Math.random()` (the damage model's dice)
    fn rnd(&mut self) -> f64;
    fn say(&mut self, text: &str, secs: f64);
    fn feed(&mut self, text: &str, kind: &str);
    /// `ctx.G.bench`: hits are ignored
    fn bench(&self) -> bool {
        false
    }
    /// `fx.explode(x, y, z, size, { fire, oil, debris, color, crater })` as [x, y, z, size, fire, oil, debris, color,
    /// crater] (oil 1 / 0).
    fn fx(&mut self, _kind: &str, _args: &[f64]) {}
    /// `sfx.alarm?.()`, `sfx.boom?.(1.4)`, `sfx.hit?.()`, `sfx.blip?.(...)`: the sound the program makes.
    fn sfx(&mut self, _kind: &str, _args: &[f64]) {}
    /// `ctx.onUnitLost?.('c130', why, mine)`
    fn on_unit_lost(&mut self, _id: &str, _why: &str, _mine: bool) {}
    /// `ctx.onSortieEnd?.(D, mine)`
    fn on_sortie_end(&mut self, _id: &str, _mine: bool) {}
    /// `ctx.autoNext?.()`: the next unit after a loss
    fn auto_next(&mut self) {}
}
struct WDice<'a, W: C130World + ?Sized>(&'a mut W);
impl<W: C130World + ?Sized> Dice for WDice<'_, W> {
    fn random(&mut self) -> f64 {
        self.0.rnd()
    }
}

/// `D.ap`: the HOME mode (the way home, basecraft.js `homeAutopilot`) or the HOLD (heading, height, speed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum C130Ap {
    Home(HomeState),
    Hold { track: f64, alt: f64, kias: f64 },
}

/// The flight engineer's job (`crewStart`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CrewStart {
    #[default]
    None,
    Start,
    Stop,
}

/// The keyboard's smoothing and its hands-off hold (`kb`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kb {
    pub roll: f64,
    pub pitch: f64,
    pub yaw: f64,
    pub no_input: f64,
    /// `kb.hold`: (track, alt)
    pub hold: Option<(f64, f64)>,
}

/// `createC130Sortie(ctx)`.
pub struct C130Sortie {
    pub l: &'static (dyn BaseLayout + Sync),
    pub s: C130,
    pub dmg: C130Damage,
    pub out: bool,
    pub parked: bool,
    pub crew: bool,
    pub hp: f64,
    /// `D.lastHw` (the HOTAS lever's last value, undefined until read)
    pub last_hw: Option<f64>,
    pub ap: Option<C130Ap>,
    /// `D.view === 'cockpit'`
    pub cockpit: bool,
    pub sortie: Sortie,
    /// `D.warp` (tests only: n sim steps a frame)
    pub warp: Option<u32>,
    pub ctl: Ctl,
    pub kb: Kb,
    pub park_brake: bool,
    pub crew_start: CrewStart,
    pub crew_t: f64,
    pub mc_reset: bool,
    pub t: f64,
    /// `lastC`: the controls flown last (the flight deck draws the yoke from them)
    pub last_c: Ctl,
    pub dead_t: f64,
    /// Set by `KeyV` (`snapChase = true`, `look` reset): the program's camera snaps
    pub snap_chase: bool,
}

fn idle_ctl() -> Ctl {
    Ctl { lever: Some([18.0; 4]), brake_l: 1.0, brake_r: 1.0, ..Ctl::default() }
}

impl C130Sortie {
    pub fn new(l: &'static (dyn BaseLayout + Sync)) -> C130Sortie {
        let ctl = Ctl { lever: Some([18.0; 4]), tiller: Some(0.0), ..Ctl::default() };
        C130Sortie {
            l,
            s: C130::new(9.80665),
            dmg: C130Damage::new(),
            out: false,
            parked: true,
            crew: false,
            hp: 14.0,
            last_hw: None,
            ap: None,
            cockpit: true,
            sortie: Sortie { stopped: true, on_base: true, ..Sortie::default() },
            warp: None,
            ctl,
            kb: Kb { roll: 0.0, pitch: 0.0, yaw: 0.0, no_input: 9.0, hold: None },
            park_brake: true,
            crew_start: CrewStart::None,
            crew_t: 0.0,
            mc_reset: false,
            t: 0.0,
            last_c: ctl,
            dead_t: 0.0,
            snap_chase: true,
        }
    }
    fn gy<W: C130World + ?Sized>(w: &W, x: f64, z: f64) -> f64 {
        max(w.terrain_h(x, z), 0.0)
    }
    /// `D.present()`
    pub fn present(&self) -> bool {
        self.out && self.s.dead.is_none()
    }
    fn lever0(&self) -> f64 {
        self.ctl.lever.unwrap()[0]
    }

    // ---------------------------------------------------------------- placing it
    /// `D.spawnAt(spot, mode = 'hot')`
    pub fn spawn_at<W: C130World + ?Sized>(&mut self, _w: &mut W, sp: Spot, mode: Mode) -> bool {
        self.s.reset_ground(sp.x, sp.y, sp.z, sp.yaw, mode != Mode::Cold);
        self.s.fuel = 9000.0;
        self.s.payload = 2500.0;
        let f = if mode == Mode::Runway { 0.5 } else { 0.0 };
        self.s.flap = f;
        self.s.flap_sel = f;
        self.s.trim = 0.08;
        self.ctl.lever = Some([18.0; 4]);
        self.park_brake = mode != Mode::Runway;
        self.crew_start = CrewStart::None;
        self.ap = None;
        self.crew = false;
        self.hp = 14.0;
        self.dmg.repair(1.0);
        self.dmg.clear_sim(&mut self.s);
        self.sortie = Sortie { airborne: false, on_base: true, stopped: true, done: false, t: 0.0, stop_t: 0.0 };
        self.out = true;
        self.parked = false;
        self.snap_chase = true;
        self.t = 0.0;
        self.dead_t = 0.0;
        true
    }
    /// `D.parkAt(spot)`
    pub fn park_at(&mut self, sp: Spot) {
        self.s.reset_ground(sp.x, sp.y, sp.z, sp.yaw, false);
        self.out = false;
        self.parked = true;
        self.crew = false;
        self.ap = None;
    }
    /// `D.lineUp()`: quick start lined up for take-off (departEnd), engines running, 50 % flaps.
    pub fn line_up<W: C130World + ?Sized>(&mut self, w: &mut W) {
        let l = self.l;
        let e = l.ends()[depart_end_of(l, l.to_l(self.s.pos.x, self.s.pos.z).0)];
        let (x, z) = l.to_w(e.u + e.dir * 60.0, 0.0);
        self.s.reset_ground(x, l.e(), z, l.yaw_of(e.dir, 0.0), true);
        self.s.flap_sel = 0.5;
        self.s.flap = 0.5;
        self.ctl.lever = Some([18.0; 4]);
        self.park_brake = false;
        self.snap_chase = true;
        w.say(&format!("LINED UP ON RUNWAY {}  -  SHIFT POWER UP, PULL BACK AT ~105 KIAS", rwy(e.num)), 3.0);
    }

    // ---------------------------------------------------------------- in / out
    /// `D.enter(seat, from)`
    pub fn enter<W: C130World + ?Sized>(&mut self, w: &mut W, from: From) -> bool {
        if !self.present() {
            return false;
        }
        self.crew = false;
        self.kb.hold = None;
        if from == From::Command {
            let name = self.l.name().to_string();
            if self.s.eng.iter().all(|e| e.run) {
                w.say(&format!("C-130H ON THE RAMP AT {name}, ENGINES RUNNING  -  B BRAKE OFF, SHIFT POWER, Q/E STEER, V VIEW, H AUTOPILOT"), 4.0);
            } else {
                w.say(&format!("C-130H COLD ON THE RAMP AT {name}  -  K: THE ENGINEER STARTS ALL FOUR  ·  SHIFT+K QUICK START  ·  SHIFT+L LINE UP ON THE RUNWAY"), 4.0);
            }
        }
        true
    }
    /// `D.canExit()`
    pub fn can_exit(&self) -> String {
        if !self.s.on_ground {
            "LAND FIRST".into()
        } else if m::hypot2(self.s.vel.x, self.s.vel.z) > 1.0 {
            "STOP FIRST".into()
        } else {
            String::new()
        }
    }
    /// `D.exitSpots()`
    pub fn exit_spots<W: C130World + ?Sized>(&self, w: &W) -> Vec<Frame> {
        let f = self.frame();
        [[-3.2, -2.64, -8.6], [3.2, -2.64, -8.6]]
            .iter()
            .map(|p| {
                let q = to_world(f, *p);
                Frame { x: q.x, y: Self::gy(w, q.x, q.z), z: q.z, yaw: q.yaw }
            })
            .collect()
    }
    /// `D.exit(next)`: left for another unit: in the air the crew flies her home and lands; on the ground at the base
    /// she is towed in.
    pub fn exit<W: C130World + ?Sized>(&mut self, w: &mut W, next_is_me: bool) {
        if !self.present() || next_is_me {
            return;
        }
        if !self.s.on_ground {
            self.crew = true;
            self.ap = Some(C130Ap::Home(HomeState::default()));
            w.feed(&format!("C-130: THE CREW IS FLYING HER HOME TO {}", self.l.name()), "info");
            return;
        }
        if self.l.on_pavement(self.s.pos.x, self.s.pos.z, 30.0).is_some() {
            self.crew = true;
            self.sortie.done = true;
            return;
        }
        self.crew = true;
        self.ap = Some(C130Ap::Home(HomeState::default()));
    }
    /// `D.flying()`
    pub fn flying(&self) -> bool {
        self.present() && !self.s.on_ground
    }
    /// `D.frame(out)`
    pub fn frame(&self) -> Frame {
        Frame { x: self.s.pos.x, y: self.s.pos.y, z: self.s.pos.z, yaw: self.s.heading() }
    }

    // ---------------------------------------------------------------- the pilot's inputs
    fn read<W: C130World + ?Sized>(&mut self, w: &mut W, dt: f64) -> bool {
        let kd = w.keys();
        let hh = w.hotas();
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        let kx = b(kd.right) - b(kd.left);
        let ky = b(kd.down) - b(kd.up);
        let kp = b(kd.e) - b(kd.q);
        let k = 1.0 - m::exp(-5.0 * dt);
        self.kb.roll += (kx * 0.75 - self.kb.roll) * k;
        self.kb.pitch += (ky * 0.6 - self.kb.pitch) * k;
        self.kb.yaw += (kp - self.kb.yaw) * k;
        let (mut roll, mut pitch, mut yaw) = (self.kb.roll, self.kb.pitch, self.kb.yaw);
        let mut stick = kx.abs() + ky.abs() > 0.0;
        if let Some(h) = &hh
            && let Some((sx, sy)) = h.stick
        {
            let (sx, sy) = (sx.unwrap_or(f64::NAN), sy.unwrap_or(f64::NAN));
            if sx.abs() > 0.02 || sy.abs() > 0.02 {
                roll = sx;
                pitch = sy;
                stick = true;
            }
        }
        if let Some(h) = &hh
            && or0(h.rudder).abs() > 0.02
        {
            yaw = h.rudder.unwrap();
        }
        // power levers: SHIFT up / CTRL down (ground: the beta range from ground idle 18 deg; R held: reverse)
        let (up, dn) = (kd.shift, kd.ctrl);
        let lo = if self.s.on_ground { 18.0 } else { 34.0 };
        let mut lev = self.lever0();
        if up || dn {
            lev = clamp(lev + (b(up) - b(dn)) * 30.0 * dt, lo, 90.0);
        }
        if let Some(h) = &hh
            && let Some(thr) = h.throttle
        {
            if self.last_hw.is_none() {
                self.last_hw = Some(thr);
            }
            if (thr - self.last_hw.unwrap()).abs() > 0.02 {
                self.last_hw = Some(thr);
                lev = if self.s.on_ground { 18.0 + thr * 72.0 } else { 34.0 + thr * 56.0 };
            }
        }
        lev = if kd.r && self.s.on_ground { max(0.0, min(self.lever0(), 18.0) - 40.0 * dt) } else { max(lo, lev) };
        self.ctl.lever = Some([lev; 4]);
        let til = self.ctl.tiller.unwrap();
        self.ctl.tiller = Some(til + ((b(kd.period) - b(kd.comma)) - til) * k);
        let br = if kd.space {
            1.0
        } else {
            max(
                hh.as_ref().map(|h| or0(h.brake_l)).unwrap_or(0.0),
                if hh.as_ref().is_some_and(|h| h.actions.is_some_and(|a| a.wheelbrake)) { 1.0 } else { 0.0 },
            )
        };
        let bk = if self.park_brake { 1.0 } else { br };
        self.ctl.brake_l = bk;
        self.ctl.brake_r = bk;
        self.ctl.trim_rate = b(kd.bracket_right) - b(kd.bracket_left);
        self.ctl.roll = roll;
        self.ctl.pitch = pitch;
        self.ctl.yaw = yaw;
        if stick && matches!(self.ap, Some(C130Ap::Hold { .. })) {
            self.ap = None;
            w.say("AUTOPILOT OFF  -  YOU HAVE CONTROL", 1.4);
        }
        self.kb.no_input = if stick || kp.abs() > 0.0 { 0.0 } else { self.kb.no_input + dt };
        stick
    }

    // ---------------------------------------------------------------- autopilot: hold, and the way home
    fn approach<W: C130World + ?Sized>(&mut self, w: &mut W, dt: f64) -> Ctl {
        let Some(C130Ap::Home(mut h)) = self.ap else { unreachable!("approach without HOME") };
        let mut msgs: Vec<String> = vec![];
        let c = {
            let gy = |x: f64, z: f64| Self::gy(w, x, z);
            let mut say = |m: &str| msgs.push(m.to_string());
            home_autopilot(&mut self.s, &mut h, self.l, dt, &gy, Some(&mut say))
        };
        self.ap = Some(C130Ap::Home(h));
        for m in msgs {
            w.feed(&m, "info");
        }
        c
    }
    /// a crew take-off when she is sent home from the ground somewhere else (rare: a field landing)
    fn crew_takeoff(&mut self, dt: f64) -> Ctl {
        let mut c = self.s.autopilot(
            dt,
            &ApCmd { track: self.s.heading(), alt: self.s.pos.y + 200.0, kias: 160.0, ..ApCmd::default() },
        );
        if self.s.on_ground {
            c.pitch = if self.s.kias > 105.0 { 0.5 } else { 0.0 };
        }
        Ctl { lever: Some([90.0; 4]), brake_l: 0.0, brake_r: 0.0, ..c }
    }

    // ---------------------------------------------------------------- the engineer: start / shut down
    fn engineer<W: C130World + ?Sized>(&mut self, w: &mut W, dt: f64) {
        if self.crew_start == CrewStart::None {
            return;
        }
        self.crew_t += dt;
        if self.crew_t < 1.1 {
            return;
        }
        self.crew_t = 0.0;
        let s = &mut self.s;
        if self.crew_start == CrewStart::Stop {
            for e in &mut s.eng {
                if e.cond != Cond::Stop {
                    e.cond = Cond::Stop;
                    return;
                }
            }
            self.crew_start = CrewStart::None;
            w.feed("C-130: ENGINES SHUT DOWN", "info");
            return;
        }
        if !s.battery {
            s.battery = true;
            return;
        }
        if !s.gtc.cmd {
            s.gtc.cmd = true;
            w.feed("C-130: GTC START", "info");
            return;
        }
        if s.gtc.n < 0.95 && !s.eng.iter().any(|e| e.run) {
            return;
        }
        for k in START_ORDER {
            let e = &s.eng[k];
            if e.run && e.n > 0.94 {
                continue;
            }
            if e.start > 0.0 {
                return;
            }
            if e.cond != Cond::Run {
                s.set_cond(k, Cond::Run);
                return;
            }
            if s.start_engine(k) {
                w.feed(&format!("C-130: STARTING NUMBER {}", k + 1), "info");
            }
            return;
        }
        if s.gtc.cmd {
            s.gtc.cmd = false;
            s.bleed_valve = false;
            return;
        }
        if s.flap_sel != 0.5 {
            s.flap_sel = 0.5;
            return;
        }
        self.crew_start = CrewStart::None;
        w.feed("C-130: ALL FOUR RUNNING  -  BEFORE TAXI CHECKLIST COMPLETE", "good");
        w.say("ENGINES RUNNING  -  B BRAKE OFF, SHIFT POWER, Q/E (OR , .) STEER", 2.5);
    }
    fn quick_start<W: C130World + ?Sized>(&mut self, w: &mut W) {
        for e in &mut self.s.eng {
            e.cond = Cond::Run;
            e.run = true;
            e.n = 1.0;
            e.start = 0.0;
            e.starter = false;
            e.tit = 760.0;
        }
        self.s.battery = true;
        self.s.gtc.cmd = false;
        self.s.bleed_valve = false;
        self.crew_start = CrewStart::None;
        w.say("QUICK START  -  ALL FOUR ENGINES RUNNING", 1.6);
    }

    // ---------------------------------------------------------------- per frame
    /// `D.update(dt, inp)` while the player is in it.
    pub fn update<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool, dt: f64) {
        if !self.present() {
            self.lost_tick(w, mine, dt);
            return;
        }
        let n = self.warp.unwrap_or(1).max(1);
        let mut i = 0;
        while i < n && self.present() {
            self.step(w, mine, dt, true);
            i += 1;
        }
    }
    /// `D.idle(dt)` while nobody is in it.
    pub fn idle<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool, dt: f64) {
        if self.present() {
            let n = self.warp.unwrap_or(1).max(1);
            let mut i = 0;
            while i < n && self.present() {
                self.step(w, mine, dt, false);
                i += 1;
            }
        } else {
            self.lost_tick(w, mine, dt);
        }
    }
    fn lost_tick<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool, dt: f64) {
        if self.dead_t > 0.0 {
            self.dead_t -= dt;
            if self.dead_t <= 0.0 && mine {
                w.auto_next();
            }
        }
    }
    fn step<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool, dt: f64, piloted: bool) {
        self.t += dt;
        self.engineer(w, dt);
        let c: Ctl;
        if piloted && !self.crew {
            let stick = self.read(w, dt);
            match self.ap {
                Some(C130Ap::Home(_)) => c = self.approach(w, dt),
                Some(C130Ap::Hold { track, alt, kias }) => {
                    let a = self.s.autopilot(dt, &ApCmd { track, alt, kias, ..ApCmd::default() });
                    let lv = a.throttle.unwrap().map(|x| 34.0 + x * 56.0);
                    c = Ctl { lever: Some(lv), brake_l: 0.0, brake_r: 0.0, ..a };
                    self.ctl.lever = Some([lv[0]; 4]);
                }
                None if !self.s.on_ground && w.hotas().is_none() && self.kb.no_input > 0.3 => {
                    // keyboard, hands off: hold the attitude it was left in (heading and height)
                    if self.kb.hold.is_none() {
                        let gy = Self::gy(w, self.s.pos.x, self.s.pos.z);
                        let alt = if self.s.pos.y - gy < 250.0 && self.s.vel.y > 0.5 {
                            max(self.s.pos.y, gy + 300.0)
                        } else {
                            self.s.pos.y
                        };
                        self.kb.hold = Some((self.s.track(), alt));
                    }
                    let (track, alt) = self.kb.hold.unwrap();
                    let a = self.s.autopilot(dt, &ApCmd { track, alt, kias: self.s.kias, ..ApCmd::default() });
                    c = Ctl {
                        yaw: a.yaw + self.ctl.yaw,
                        lever: self.ctl.lever,
                        brake_l: 0.0,
                        brake_r: 0.0,
                        trim_rate: self.ctl.trim_rate,
                        ..a
                    };
                }
                None => {
                    if stick {
                        self.kb.hold = None;
                    }
                    if !self.s.on_ground {
                        self.s.ap.iq = Some(self.s.surf.ele / 0.38);
                    }
                    c = self.ctl;
                }
            }
        } else if self.crew {
            let fin = matches!(self.ap, Some(C130Ap::Home(h)) if h.final_);
            c = if self.sortie.done {
                idle_ctl()
            } else if self.s.on_ground && !fin {
                self.crew_takeoff(dt)
            } else {
                self.approach(w, dt)
            };
        } else {
            c = idle_ctl();
        }
        self.last_c = c;
        let ev: Vec<(&'static str, Option<f64>)> = {
            let gy = |x: f64, z: f64| Self::gy(w, x, z);
            let wa = |x: f64, z: f64| w.terrain_h(x, z) <= 0.0;
            let env = Env { ground_y: &gy, water: Some(&wa), wind: Some((0.0, 0.0)) };
            self.s.step(dt, &c, &env).iter().map(|e| (e.e, if e.e == "touchdown" { e.val2 } else { None })).collect()
        };
        // the component model; the flight engineer runs the boldface if the pilot has not in 6 s (the crew: 3 s)
        let evs = self.dmg.update(dt, &mut self.s, &mut WDice(w));
        for e in evs {
            match e {
                C130DmgEvent::Fire(k) => {
                    w.feed(&format!("C-130: NUMBER {} ENGINE FIRE", k + 1), "bad");
                    if piloted {
                        w.say(&format!("NUMBER {} ENGINE FIRE  -  PULL THE FIRE HANDLE (OVERHEAD)", k + 1), 2.2);
                    }
                }
                C130DmgEvent::Seized(k) if piloted => w.say(&format!("NUMBER {} ENGINE SEIZED  -  NO OIL", k + 1), 2.0),
                _ => {}
            }
        }
        let delay = if piloted && !self.crew { 6.0 } else { 3.0 };
        for (k, what) in self.dmg.ai_crew(dt, &mut self.s, delay, &mut WDice(w)) {
            w.feed(&format!("C-130 ENGINEER: NUMBER {}  -  {what}", k + 1), "info");
            if piloted {
                w.say(&format!("ENGINEER: NUMBER {}  -  {what}", k + 1), 1.8);
            }
        }
        if self.ap.is_some() && !self.dmg.ap_ok && piloted && !self.crew {
            self.ap = None;
            w.say("AUTOPILOT OFF  -  NO POWER / AUTOPILOT DAMAGED", 1.8);
        }
        if self.dmg.hp("airframe") <= 0.0 {
            self.lose(w, mine, "STRUCTURAL FAILURE");
            return;
        }
        for (e, vy) in &ev {
            if *e == "touchdown" && piloted {
                let vy = m::round(-vy.unwrap() * 393.7);
                w.say(&format!("TOUCHDOWN  -  {} FPM{}", vy, if vy > 600.0 { "  (FIRM)" } else { "" }), 1.6);
            }
            if *e == "hardland" && piloted {
                w.say("HARD LANDING", 1.6);
            }
            if *e == "nopower" && piloted {
                w.say("NO POWER  -  BATTERY ON (K: THE ENGINEER RUNS THE START)", 1.8);
            }
            if *e == "nobleed" && piloted {
                w.say("NO BLEED AIR  -  START THE GTC FIRST", 1.8);
            }
        }
        if let Some(d) = self.s.dead {
            let why = if d == "crash" { "CRASHED".to_string() } else { d.to_uppercase() };
            self.lose(w, mine, &why);
            return;
        }
        // obstacles on the base the flight model does not know: hangars, buildings, tanks
        if self.s.on_ground
            && let Some(name) = self.l.hit_building(self.s.pos.x, self.s.pos.z, 6.0)
        {
            let gs = m::hypot2(self.s.vel.x, self.s.vel.z);
            if gs > 0.3 {
                if gs > 6.0 {
                    self.lose(w, mine, &format!("HIT THE {name}"));
                    return;
                }
                self.s.vel = Vector3::new(0.0, 0.0, 0.0);
                if piloted {
                    w.say(&format!("STOP  -  THE {name} IS IN THE WAY"), 1.4);
                }
            }
        }
        // the sortie: airborne once, then stopped on the base's pavement -> it can be handed in
        let gs = m::hypot2(self.s.vel.x, self.s.vel.z);
        let so = &mut self.sortie;
        so.t += dt;
        if !self.s.on_ground && self.s.pos.y - Self::gy(w, self.s.pos.x, self.s.pos.z) > 15.0 {
            so.airborne = true;
        }
        so.on_base = self.s.on_ground && self.l.on_pavement(self.s.pos.x, self.s.pos.z, 10.0).is_some();
        so.stopped = so.on_base && gs < 1.0;
        so.stop_t = if so.stopped { so.stop_t + dt } else { 0.0 };
        if self.crew && matches!(self.ap, Some(C130Ap::Home(h)) if h.rollout) && gs < 1.0 {
            so.done = true;
        }
        if so.done || (so.airborne && so.stop_t > 2.0 && self.park_brake && self.s.eng.iter().all(|e| !e.run)) {
            self.hand_in_now(w, mine);
        }
        if piloted && self.s.buffet > 0.3 {
            w.sfx("alarm", &[]);
        }
    }
    fn hand_in_now<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool) {
        if !self.out {
            return;
        }
        let sp = self.l.spot("c130", Which::Park).expect("the C-130's hangar");
        self.park_at(sp);
        w.feed(&format!("{}: C-130H PARKED IN THE HANGAR  -  SORTIE COMPLETE", self.l.name()), "good");
        w.on_sortie_end("c130", mine);
    }
    /// `D.handIn()`: '' = handed in, else why not.
    pub fn hand_in<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool) -> String {
        if !self.present() {
            return "NOT OUT".into();
        }
        if !self.sortie.on_base || !self.sortie.stopped {
            return "STOP ON THE BASE FIRST".into();
        }
        self.hand_in_now(w, mine);
        String::new()
    }
    fn lose<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool, why: &str) {
        let gy = Self::gy(w, self.s.pos.x, self.s.pos.z);
        let wet = w.terrain_h(self.s.pos.x, self.s.pos.z) <= 0.0;
        let p = self.s.pos;
        w.fx(
            "explode",
            &[
                p.x,
                max(gy, 0.0),
                p.z,
                5.0,
                if wet { 0.0 } else { 80.0 },
                if wet { 1.0 } else { 0.0 },
                24.0,
                f64::from(0xa9adb0u32),
                if wet { 0.0 } else { 5.0 },
            ],
        );
        w.sfx("boom", &[1.4]);
        self.out = false;
        w.feed(&format!("C-130H LOST  -  {why}"), "bad");
        if mine {
            w.say(&format!("C-130 {why}"), 2.5);
            self.dead_t = 3.0;
        }
        w.on_unit_lost("c130", why, mine);
        // a replacement comes from depot: the hangar is empty until then
    }
    /// `D.hurt(amount, why, at)`: the structure soaks part, the rest goes into the components.
    pub fn hurt<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool, amount: f64, why: &str, at: Option<Vector3>) {
        if !self.present() || w.bench() {
            return;
        }
        self.hp -= amount * 0.6;
        w.sfx("hit", &[]);
        let mut pt = None;
        if let Some(at) = at
            && at.x.is_finite()
        {
            let v = at.sub(self.s.pos).apply_quaternion(self.s.q.invert());
            if v.length() < 25.0 {
                pt = Some([v.x, v.y, v.z]);
            }
        }
        let hit = match pt {
            Some(p) => HitAt::Point(p),
            None => HitAt::Weight,
        };
        let id = self.dmg.hit(min(0.6, amount * 0.07), hit, &mut WDice(w));
        let name = c130_parts().into_iter().find(|p| p.0.id == id).map(|p| p.1).unwrap_or("");
        w.say(&format!("{}  -  {name}", if why.is_empty() { "HIT" } else { why }), 1.6);
        if self.hp <= 0.0 {
            self.lose(w, mine, "SHOT DOWN");
        }
    }

    // ---------------------------------------------------------------- keys, switches
    fn home_msg(&self) -> String {
        format!("AUTOPILOT: HOME TO {}  -  APPROACH AND LANDING (STICK TO TAKE OVER)", self.l.name())
    }
    /// `D.key(code, e)`: true = used.
    pub fn key<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool, code: &str, shift: bool) -> bool {
        let s = &mut self.s;
        match code {
            "KeyK" => {
                if shift {
                    if s.on_ground {
                        self.quick_start(w);
                    }
                    return true;
                }
                if !s.on_ground {
                    w.say("THE ENGINES STAY ON IN THE AIR (CONDITION LEVERS ON THE OVERHEAD IF YOU MEAN IT)", 2.0);
                    return true;
                }
                self.crew_start = if s.eng.iter().any(|e| e.run) { CrewStart::Stop } else { CrewStart::Start };
                self.crew_t = 0.0;
                w.say(
                    if self.crew_start == CrewStart::Stop {
                        "ENGINEER: SHUTTING DOWN"
                    } else {
                        "ENGINEER: STARTING ENGINES  -  BATTERY, GTC, 3, 4, 2, 1"
                    },
                    2.0,
                );
                true
            }
            "KeyL" => {
                if shift
                    && s.on_ground
                    && self.l.on_pavement(s.pos.x, s.pos.z, 30.0).is_some()
                    && m::hypot2(s.vel.x, s.vel.z) < 2.0
                {
                    if !s.eng.iter().all(|e| e.run) {
                        self.quick_start(w);
                    }
                    self.line_up(w);
                } else if shift {
                    w.say("LINE UP: STOPPED ON THE BASE ONLY", 1.4);
                }
                true
            }
            "KeyB" => {
                self.park_brake = !self.park_brake;
                w.say(if self.park_brake { "PARKING BRAKE SET" } else { "PARKING BRAKE OFF" }, 1.0);
                true
            }
            "KeyG" => {
                if s.on_ground && crate::truthy(s.gear_cmd) {
                    w.say("NOT ON THE GROUND", 1.0);
                    return true;
                }
                s.gear_cmd = if crate::truthy(s.gear_cmd) { 0.0 } else { 1.0 };
                w.say(if crate::truthy(s.gear_cmd) { "GEAR DOWN" } else { "GEAR UP" }, 1.0);
                true
            }
            "KeyZ" | "KeyX" => {
                s.flap_sel = if code == "KeyZ" { max(0.0, s.flap_sel - 0.5) } else { min(1.0, s.flap_sel + 0.5) };
                w.say(&format!("FLAPS {} %", m::round(s.flap_sel * 100.0)), 1.0);
                true
            }
            "KeyH" => {
                if shift {
                    self.ap = Some(C130Ap::Home(HomeState::default()));
                    let msg = self.home_msg();
                    w.say(&msg, 2.4);
                    return true;
                }
                if s.on_ground {
                    w.say("AUTOPILOT: IN THE AIR ONLY", 1.2);
                    return true;
                }
                self.ap = if self.ap.is_some() {
                    None
                } else {
                    Some(C130Ap::Hold { track: s.track(), alt: s.pos.y, kias: max(140.0, s.kias) })
                };
                if let Some(C130Ap::Hold { track, alt, kias }) = self.ap {
                    s.ap.i = 0.0;
                    s.ap.it = 0.0;
                    s.ap.ir = 0.0;
                    let deg = m::round((((-track * 180.0 / PI) % 360.0) + 360.0) % 360.0);
                    w.say(
                        &format!(
                            "AUTOPILOT ON  -  HOLDING {deg} DEG, {} FT, {} KIAS",
                            m::round(alt * 3.28 / 100.0) * 100.0,
                            m::round(kias)
                        ),
                        1.8,
                    );
                } else {
                    w.say("AUTOPILOT OFF", 1.8);
                }
                true
            }
            "KeyN" => {
                self.ap = Some(C130Ap::Home(HomeState::default()));
                let msg = self.home_msg();
                w.say(&msg, 2.4);
                true
            }
            "KeyO" => {
                let r = self.hand_in(w, mine);
                if !r.is_empty() {
                    w.say(
                        if r == "STOP ON THE BASE FIRST" {
                            "HAND HER IN: STOPPED ON THE BASE (RUNWAY, TAXIWAY OR RAMP)"
                        } else {
                            &r
                        },
                        1.6,
                    );
                }
                true
            }
            "KeyV" => {
                self.cockpit = !self.cockpit;
                self.snap_chase = true;
                w.say(
                    if self.cockpit {
                        "FLIGHT DECK  -  CLICK TO LOOK ROUND, THE CROSSHAIR WORKS THE SWITCHES"
                    } else {
                        "CHASE CAMERA"
                    },
                    1.2,
                );
                true
            }
            "KeyF" | "KeyI" | "KeyU" | "KeyT" | "KeyC" => true,
            _ => false,
        }
    }
    /// `D.click(id, alt)`: a switch on the flight deck.
    pub fn click<W: C130World + ?Sized>(&mut self, w: &mut W, mine: bool, id: &str, alt: bool) {
        let k = id.chars().last().and_then(|c| c.to_digit(10)).map(|d| d as usize);
        w.sfx("blip", &[1400.0, 900.0, 0.04, 0.05]);
        let s = &mut self.s;
        if id.starts_with("cond") {
            let k = k.unwrap();
            let c = s.eng[k].cond;
            let nc = if alt {
                Cond::Stop
            } else if c == Cond::Run {
                Cond::Feather
            } else if c == Cond::Feather {
                Cond::Airstart
            } else {
                Cond::Run
            };
            s.set_cond(k, nc);
            w.say(&format!("CONDITION LEVER {}: {}", k + 1, cond_name(s.eng[k].cond).to_uppercase()), 1.2);
        } else if id.starts_with("fire") {
            let k = k.unwrap();
            let r = self.dmg.pull_fire(k, s, &mut WDice(w));
            w.say(&format!("NUMBER {} FIRE HANDLE  -  {r}", k + 1), 1.8);
        } else if id.starts_with("start") {
            s.start_engine(k.unwrap());
        } else if id == "gear" {
            s.gear_cmd = if crate::truthy(s.gear_cmd) { 0.0 } else { 1.0 };
        } else if id == "flap" {
            s.flap_sel = if s.flap_sel >= 1.0 { 0.0 } else { s.flap_sel + 0.5 };
        } else if id == "ap" || id == "apAlt" {
            self.key(w, mine, "KeyH", false);
        } else if id == "af" {
            s.auto_feather_arm = !s.auto_feather_arm;
        } else if id == "bat" {
            s.battery = !s.battery;
        } else if id == "gtc" {
            s.gtc.cmd = !s.gtc.cmd;
        } else if id == "bleed" {
            s.bleed_valve = !s.bleed_valve;
        } else if id == "doorL" || id == "doorR" {
            let i = if id == "doorL" { 0 } else { 1 };
            s.door_cmd[i] = if crate::truthy(s.door_cmd[i]) { 0.0 } else { 1.0 };
        } else if id == "ramp" {
            s.ramp_cmd = if crate::truthy(s.ramp_cmd) { 0.0 } else { 1.0 };
        } else if id == "mc" {
            self.mc_reset = true;
        }
    }

    // ---------------------------------------------------------------- what war.js sees
    /// `D.pl`
    pub fn pl(&self) -> Pl {
        Pl {
            alive: Some(self.present()),
            landed: Some(self.present() && self.s.on_ground),
            in_cave: Some(false),
            hit_r: Some(14.0),
            sight: Some(0.0),
            ..Pl::default()
        }
    }
    /// `D.avatar(Z)`
    pub fn avatar(&self, z: &mut Avatar) {
        if !self.present() {
            return;
        }
        z.pos = self.s.pos;
        z.vel = self.s.vel;
        let f = self.s.forward();
        let l = m::hypot2(f.x, f.z);
        let l = if l == 0.0 { 1.0 } else { l };
        z.facing = (f.x / l, f.z / l);
    }
    /// `D.bounds()`
    pub fn bounds(&self) -> Option<Bounds> {
        if !self.present() || !self.s.on_ground {
            return None;
        }
        Some(Bounds {
            x: self.s.pos.x,
            z: self.s.pos.z,
            yaw: self.s.heading(),
            hl: LENGTH / 2.0,
            hw: 2.2,
            y0: self.s.pos.y - 2.64,
            y1: self.s.pos.y + 9.0,
        })
    }
}

pub(crate) fn cond_name(c: Cond) -> &'static str {
    match c {
        Cond::Feather => "feather",
        Cond::Airstart => "airstart",
        Cond::Stop => "stop",
        Cond::Run => "run",
    }
}

/// The C-130 as a craft of the craft host and a base aircraft of the base host.
impl<W: C130World + ?Sized> Craft<W> for C130Sortie {
    fn id(&self) -> &str {
        "c130"
    }
    fn label(&self) -> &str {
        "C-130H HERCULES"
    }
    fn seats(&self) -> Vec<Seat> {
        vec![Seat {
            id: "pilot",
            label: "AIRCRAFT COMMANDER",
            role: "driver",
            door: Some([-1.8, -2.0, -8.6]),
            exit: Some([-3.2, -2.64, -8.6]),
            reach: Some(3.0),
            ..Seat::default()
        }]
    }
    fn present(&self, _w: &W) -> bool {
        C130Sortie::present(self)
    }
    fn frame(&self, _w: &W) -> Option<Frame> {
        Some(C130Sortie::frame(self))
    }
    fn enter(&mut self, w: &mut W, _h: HostInfo, _seat: usize, from: From) -> Js<bool> {
        Ok(C130Sortie::enter(self, w, from))
    }
    fn can_exit(&self, _w: &W) -> String {
        C130Sortie::can_exit(self)
    }
    fn exit(&mut self, w: &mut W, _h: HostInfo, next: Option<&str>) -> Js<()> {
        C130Sortie::exit(self, w, next == Some("c130"));
        Ok(())
    }
    fn update(&mut self, w: &mut W, h: HostInfo, dt: f64, _z: &mut Avatar) {
        C130Sortie::update(self, w, h.is("c130"), dt);
    }
    fn idle(&mut self, w: &mut W, h: HostInfo, dt: f64) {
        C130Sortie::idle(self, w, h.is("c130"), dt);
    }
    fn key(&mut self, w: &mut W, h: HostInfo, code: &str, shift: bool) -> bool {
        C130Sortie::key(self, w, h.is("c130"), code, shift)
    }
    fn first_person(&self, _w: &W) -> bool {
        C130Sortie::present(self) && self.cockpit
    }
    fn avatar(&self, _w: &W, z: &mut Avatar) {
        C130Sortie::avatar(self, z);
    }
    fn hurt(&mut self, w: &mut W, h: HostInfo, amount: f64, why: &str, at: Option<Vector3>) {
        C130Sortie::hurt(self, w, h.is("c130"), amount, why, at);
    }
    fn bounds(&self, _w: &W) -> Option<Vec<Bounds>> {
        C130Sortie::bounds(self).map(|b| vec![b])
    }
    fn pl(&self, _w: &W) -> Pl {
        C130Sortie::pl(self)
    }
    fn base(&mut self) -> Option<&mut dyn BaseCraft<W>> {
        Some(self)
    }
    fn base_ref(&self) -> Option<&dyn BaseCraft<W>> {
        Some(self)
    }
}
impl<W: C130World + ?Sized> BaseCraft<W> for C130Sortie {
    fn base_slot(&self) -> &str {
        "c130"
    }
    fn spawn_at(&mut self, w: &mut W, sp: Spot, mode: Mode) -> Js<bool> {
        Ok(C130Sortie::spawn_at(self, w, sp, mode))
    }
    fn park_at(&mut self, _w: &mut W, sp: Option<Spot>) -> Js<()> {
        let sp = sp.ok_or("Cannot read properties of null (reading 'x')")?;
        C130Sortie::park_at(self, sp);
        Ok(())
    }
    fn has_line_up(&self) -> bool {
        true
    }
    fn line_up(&mut self, w: &mut W) {
        C130Sortie::line_up(self, w);
    }
    fn sortie(&self) -> Option<Sortie> {
        Some(self.sortie)
    }
    fn crew(&self) -> bool {
        self.crew
    }
    fn flying(&self, _w: &W) -> Option<bool> {
        Some(C130Sortie::flying(self))
    }
}
