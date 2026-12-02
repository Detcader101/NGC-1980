//! The program's automatic checks of the TOMCAT (not the game's), as jetauto.rs's for the HORNET: `--autotomcat` (the
//! launch from cat 1 on the throttle keys, then a climbing left turn in zone 5 afterburner while the CADC sweeps the
//! wings back) and `--tomcatland` (a straight-in approach from 1.5 km astern down the angled deck's ICLS, to a trap, a
//! bolter or whatever happens at the ramp). The game's own controls are used where a player would use them (the
//! throttle keys on the cat, G, L and H as key presses); the flying is tomcatplay.js's test hook `P.autopilot` (the
//! stick and throttles it returns are what the flight model flies; the CADC still sweeps the wings), a simple attitude
//! and glide path hold of this program's. Engine-free (the scratch test runs it on Linux).

use ngc_air::airframe::{Airframe, Carrier, Ctl, DECKOPS, KT, land_frame};
use ngc_air::fd::{Fd, FdOpts};
use ngc_air::playkit::JetKeys;
use ngc_air::tomcat::HOOK_TIP;
use ngc_air::tomcatplay::TomcatPlay;
use ngc_core::jsmath as m;
use std::f64::consts::PI;

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    v.max(a).min(b)
}
const DEG: f64 = PI / 180.0;
/// The glide slope the ICLS flies (`carrierInfo`: 3.5 degrees to 2.3 m over the aim point).
const GS: f64 = 3.5 * DEG;
/// On-speed angle of attack: 15 units (the indexer's donut; 1.43 units a degree).
const ON_SPEED: f64 = 15.0 / 1.43 * DEG;
/// Where the hook should meet the deck: between wires 2 and 3 (as jetauto.rs aims the HORNET's).
const AIM_Z: f64 = 41.0 - HOOK_TIP[2];

/// Which check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Launch,
    Approach,
}

/// What the check has seen, for the report.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    /// the stroke began (`catshot`) and ended (`catend`): times (s from the start)
    pub shot_at: Option<f64>,
    pub end_at: Option<f64>,
    /// at the end of the stroke: the cat's speed (m/s), the equivalent airspeed (kt), her height (m)
    pub end_cat_v: Option<f64>,
    pub end_kt: Option<f64>,
    pub end_y: Option<f64>,
    /// the lowest she got in the 20 s after the stroke (m above the sea) and when
    pub sink: Option<(f64, f64)>,
    /// the wing sweep: the least and the most seen in flight (deg), and when it first passed 40 deg
    pub sweep: Option<(f64, f64)>,
    pub swept_at: Option<f64>,
    /// the approach: at the first touchdown (or the trap)
    pub touch: Option<String>,
    /// the flight model's events in order, with their times
    pub events: Vec<(f64, &'static str, Option<f64>)>,
    /// the wire caught (1 - 4)
    pub wire: Option<usize>,
}

/// The check's pilot: one call a frame, before the jet's update.
pub struct AutoTomcat {
    pub kind: Kind,
    pub t: f64,
    /// seconds since the end of the stroke (the launch) or since the start (the approach)
    fly_t: f64,
    thr: f64,
    pressed: Vec<&'static str>,
    pub seen: Seen,
    done_cfg: u32,
    bolter: bool,
    trapped: bool,
    hold: Hold,
    /// the approach, the frame before: speed (kt EAS), AoA (units), vertical speed, offset from the centreline, lz
    prev: Option<(f64, f64, f64, f64, f64)>,
}

/// What the check does this frame: held keys, key presses (DOM codes), and the stick and throttles if it flies.
pub struct AutoIn {
    pub keys: JetKeys,
    pub presses: Vec<&'static str>,
    pub autopilot: Option<Ctl>,
}

/// The hands of the check: the game's own flight director (fd.js, the AI pilot's: for the Tomcat's mechanical stick
/// and SAS its pitch loop solves the stabilator for a load factor) asked for the g that turns the flight path toward
/// `gam` (rad) at bank `bank` (rad, + right wing down), the pedals on the sideslip as the AI's.
#[derive(Clone, Debug, Default)]
struct Hold {
    fd: Option<Fd>,
}
impl Hold {
    fn ctl(&mut self, a: &Airframe, gam: f64, bank: f64, thr: f64, gain: f64, dt: f64) -> Ctl {
        // (a copy: the FD's pitch loop fills the airframe's coefficient cache, which the flight model owns)
        let mut a = a.clone();
        let fd = self.fd.get_or_insert_with(|| Fd::new(&a, FdOpts { grav: Some(9.0), ..FdOpts::default() }));
        let (_, roll, _) = a.attitude();
        let vh = m::hypot2(a.vel.x, a.vel.z);
        let g = m::atan2(a.vel.y, vh);
        // level flight's 1 g along the path, more in a bank; the path error turned into g at this speed
        let n = m::cos(g) / roll.cos().max(0.5) + gain * (gam - g) * a.tas.max(30.0) / 9.0;
        let n = clamp(n, -1.0, 5.0);
        Ctl {
            pitch: fd.pitch_for(&mut a, n, dt),
            roll: fd.roll_for(&a, bank),
            yaw: clamp(a.beta * 3.0, -0.6, 0.6),
            throttle: vec![thr, thr],
            brake_l: 0.0,
            brake_r: 0.0,
        }
    }
}
/// Hands off: the stick centred, the throttles at `thr`.
fn hands_off(thr: f64) -> Ctl {
    Ctl { pitch: 0.0, roll: 0.0, yaw: 0.0, throttle: vec![thr, thr], brake_l: 0.0, brake_r: 0.0 }
}

impl AutoTomcat {
    pub fn new(kind: Kind) -> AutoTomcat {
        AutoTomcat {
            kind,
            t: 0.0,
            fly_t: 0.0,
            thr: 0.7,
            pressed: Vec::new(),
            seen: Seen::default(),
            done_cfg: 0,
            bolter: false,
            trapped: false,
            hold: Hold::default(),
            prev: None,
        }
    }
    fn press(&mut self, k: &'static str) {
        self.pressed.push(k);
    }

    /// The approach's start: on the landing frame's centreline `dist` m astern of the aim point, on the glide slope,
    /// heading up the angled deck: (x, z, yaw, height above the sea).
    pub fn approach_start(c: Carrier, dist: f64) -> (f64, f64, f64, f64) {
        let l = land_frame(c, &DECKOPS);
        let (co, si) = (m::cos(l.yaw), m::sin(l.yaw));
        let (u, v) = (DECKOPS.land_x, AIM_Z + dist);
        let x = l.x + u * co + v * si;
        let z = l.z - u * si + v * co;
        (x, z, l.yaw, l.deck + 2.3 + dist * m::tan(GS))
    }

    /// The flight model's events of the last step and the state after it (call after the jet's update).
    pub fn after(&mut self, tp: &TomcatPlay) {
        let a = &tp.a;
        for e in &a.events {
            self.seen.events.push((self.t, e.e, e.val));
            if e.e == "trap" {
                self.seen.wire = e.wire;
            }
            match e.e {
                "touchdown" | "trap" if self.seen.touch.is_none() => {
                    self.seen.touch = self.prev.map(|(kt, u, vs, lx, lz)| {
                        format!(
                            "{} at {:.2} s: {kt:.0} kt EAS, AoA {u:.1} units, sink {vs:.1} m/s, {lx:+.1} m off the centreline, {:.1} m short of the aim point",
                            e.e,
                            self.t,
                            lz - AIM_Z
                        )
                    });
                }
                "catshot" => self.seen.shot_at = Some(self.t),
                "catend" => {
                    self.seen.end_at = Some(self.t);
                    self.seen.end_cat_v = e.val;
                    self.seen.end_kt = Some(a.eas * KT);
                    self.seen.end_y = Some(a.pos.y);
                }
                _ => {}
            }
        }
        if self.seen.end_at.is_some() && self.fly_t < 20.0 {
            let y = a.pos.y;
            if self.seen.sink.is_none_or(|(s, _)| y < s) {
                self.seen.sink = Some((y, self.t));
            }
        }
        if !a.on_ground {
            let sw = a.tc.as_ref().map_or(20.0, |t| t.sweep);
            let (lo, hi) = self.seen.sweep.unwrap_or((sw, sw));
            self.seen.sweep = Some((lo.min(sw), hi.max(sw)));
            if sw > 40.0 && self.seen.swept_at.is_none() {
                self.seen.swept_at = Some(self.t);
            }
        }
    }

    /// This frame's controls.
    pub fn step(&mut self, tp: &TomcatPlay, c: Carrier, dt: f64) -> AutoIn {
        self.t += dt;
        self.pressed.clear();
        let ap = match self.kind {
            Kind::Launch => self.launch(tp, dt),
            Kind::Approach => self.approach(tp, c, dt),
        };
        AutoIn { keys: ap.0.unwrap_or_default(), presses: std::mem::take(&mut self.pressed), autopilot: ap.1 }
    }

    /// On the cat: the throttle keys to MIL and a little over (Shift held), held for the shot; after the stroke: wings
    /// level, a 10 degree climb at MIL, gear up (G) at 2 s, flaps up (L) at 4 s; from 8 s zone 5 afterburner and a 30
    /// degree left bank, climbing at 5 degrees: she gathers speed and the CADC sweeps the wings back.
    fn launch(&mut self, tp: &TomcatPlay, dt: f64) -> (Option<JetKeys>, Option<Ctl>) {
        let a = &tp.a;
        if self.seen.end_at.is_none() {
            let keys = JetKeys { thr_up: tp.thr < 0.82, ..JetKeys::default() };
            return (Some(keys), None);
        }
        self.fly_t += dt;
        if self.fly_t > 2.0 && self.done_cfg == 0 {
            self.done_cfg = 1;
            self.press("KeyG");
        }
        if self.fly_t > 4.0 && self.done_cfg == 1 {
            self.done_cfg = 2;
            self.press("KeyL");
        }
        if self.fly_t > 8.0 {
            return (None, Some(self.hold.ctl(a, 5.0 * DEG, -30.0 * DEG, 1.0, 1.0, dt)));
        }
        (None, Some(self.hold.ctl(a, 10.0 * DEG, 0.0, 0.85, 1.0, dt)))
    }

    /// The approach: gear (G), flaps down (they are down off the cat: L only if up), hook (H) at the start; the
    /// throttles on the angle of attack (15 units), the stick on the glide slope and the centreline, as the ICLS
    /// needles would be flown; at touchdown full power (a bolter flies away), idle once the wire holds.
    fn approach(&mut self, tp: &TomcatPlay, c: Carrier, dt: f64) -> (Option<JetKeys>, Option<Ctl>) {
        let a = &tp.a;
        if self.done_cfg == 0 {
            self.done_cfg = 1;
            if a.gear_cmd == 0.0 {
                self.press("KeyG");
            }
            if a.flap_sel == 0 {
                self.press("KeyL");
            }
            if a.hook_cmd == 0.0 {
                self.press("KeyH");
            }
        }
        self.fly_t += dt;
        let l = land_frame(c, &DECKOPS);
        let (co, si) = (m::cos(l.yaw), m::sin(l.yaw));
        let (dx, dz) = (a.pos.x - l.x, a.pos.z - l.z);
        let lx = dx * co - dz * si - DECKOPS.land_x;
        let lz = dx * si + dz * co;
        let r = lz - AIM_Z;
        let vx = a.vel.x * co - a.vel.z * si;
        let vz = a.vel.x * si + a.vel.z * co;
        self.prev = Some((a.eas * KT, a.alpha / DEG * 1.43, a.vel.y, lx, lz));
        if a.wire.is_some() {
            self.trapped = true;
        }
        if self.trapped {
            let b = if a.wire.is_none() { 1.0 } else { 0.0 };
            return (None, Some(Ctl { brake_l: b, brake_r: b, ..hands_off(0.0) }));
        }
        if a.on_ground {
            if stopped(a) {
                return (None, Some(hands_off(0.0)));
            }
            self.bolter = true;
            return (None, Some(Ctl { pitch: 0.25, ..hands_off(1.0) }));
        }
        if self.bolter {
            return (None, Some(self.hold.ctl(a, 8.0 * DEG, 0.0, 1.0, 1.0, dt)));
        }
        let want_y = l.deck + 2.3 + m::max(r, 0.0) * m::tan(GS);
        let vs = vz.abs() * -m::tan(GS) + 0.35 * (want_y - a.pos.y);
        let vh = m::hypot2(a.vel.x, a.vel.z);
        let gam = m::atan2(vs, vh);
        let bank = clamp(-0.004 * lx - 0.05 * vx, -12.0 * DEG, 12.0 * DEG);
        self.thr = clamp(self.thr + (a.alpha - ON_SPEED) * 4.0 * dt, 0.0, 0.84);
        let mut ctl = self.hold.ctl(a, gam, bank, self.thr, 1.0, dt);
        ctl.pitch = clamp(ctl.pitch, -0.6, 0.6);
        (None, Some(ctl))
    }

    /// What happened at the ramp (the approach check): the trap and its wire, a bolter, the loss, or still on the way.
    pub fn verdict(&self, tp: &TomcatPlay) -> String {
        let ev = |n: &str| self.seen.events.iter().find(|(_, e, _)| *e == n).copied();
        let touch = ev("touchdown");
        if let Some((t, _, v)) = ev("trap") {
            let w = self.seen.wire.unwrap_or(0);
            return format!(
                "TRAPPED at {t:.2} s, wire {w}{} at {:.1} m/s; {}",
                if w == 3 { " (the target wire: OK PASS)" } else { "" },
                v.unwrap_or(f64::NAN),
                if stopped(&tp.a) { "stopped on deck" } else { "rolling" }
            );
        }
        if let Some(l) = &tp.last_loss {
            return format!(
                "LOST: {} at x {:.1} y {:.1} z {:.1}, velocity {:?}{}",
                l.why,
                l.pos[0],
                l.pos[1],
                l.pos[2],
                l.vel,
                touch.map_or(String::new(), |(t, _, _)| format!("; touched down at {t:.2} s"))
            );
        }
        if self.bolter {
            return format!(
                "BOLTER: touched down at {:.2} s without a wire, full power, flying away (y {:.1} m)",
                touch.map_or(f64::NAN, |(t, _, _)| t),
                tp.a.pos.y
            );
        }
        format!("no touchdown yet (y {:.1} m)", tp.a.pos.y)
    }
}

/// `stoppedOnDeck` without the world: on the ground, no wire, no cat, slow (the check's own test).
fn stopped(a: &Airframe) -> bool {
    a.on_ground && a.wire.is_none() && a.cat.is_none() && m::hypot2(a.vel.x, a.vel.z) < 0.6
}
