//! The program's automatic checks of the HORNET (not the game's): `--autojet` (the launch from cat 1 on the keys,
//! then a climbing left turn) and `--autoland` (a straight-in approach from 1.5 km astern down the angled deck's
//! ICLS, to a trap, a bolter or whatever happens at the ramp). The game's own controls are used where a player would
//! use them (the throttle keys on the cat, G, L and H as key presses); the flying is jetplay.js's test hook
//! `P.autopilot` (the stick and throttles it returns are what the flight model flies), a simple attitude and glide
//! path hold of this program's. Engine-free (the scratch test runs it on Linux).

use ngc_air::airframe::{Airframe, Carrier, Ctl, DECKOPS, KT, land_frame};
use ngc_air::jet::HOOK_TIP;
use ngc_air::jetplay::JetPlay;
use ngc_air::playkit::JetKeys;
use ngc_core::jsmath as m;
use std::f64::consts::PI;

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    v.max(a).min(b)
}
const DEG: f64 = PI / 180.0;
/// The glide slope the ICLS flies (jetplay.js `carrierInfo`: 3.5 degrees to 2.3 m over the aim point).
const GS: f64 = 3.5 * DEG;
/// On-speed angle of attack (the indexer's green: 7.4 .. 8.8 degrees).
const ON_SPEED: f64 = 8.1 * DEG;

/// Which check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Launch,
    Approach,
}

/// What the check has seen, for the report.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    /// the stroke began (`catshot`) and ended (`catend`): times (s from the start), the speed at the bow
    pub shot_at: Option<f64>,
    pub end_at: Option<f64>,
    /// at the end of the stroke: the cat's speed (`catend`'s value, m/s), the jet's equivalent airspeed (kt) and her
    /// height (m)
    pub end_cat_v: Option<f64>,
    pub end_kt: Option<f64>,
    pub end_y: Option<f64>,
    /// the lowest she got after the stroke (m above the sea) and when
    pub sink: Option<(f64, f64)>,
    /// the approach: at the first touchdown (or the trap, if the hook caught first): speed (kt EAS), AoA (deg), sink
    /// rate (m/s), distance off the angled deck's centreline (m), how far up the deck (m from the ramp)
    pub touch: Option<String>,
    /// the flight model's events in order, with their times
    pub events: Vec<(f64, &'static str, Option<f64>)>,
    /// the wire caught (1 - 4)
    pub wire: Option<usize>,
}

/// The check's pilot: one call a frame, before the jet's update.
pub struct AutoJet {
    pub kind: Kind,
    pub t: f64,
    /// seconds since the end of the stroke (the launch) or since the start (the approach)
    fly_t: f64,
    thr: f64,
    pressed: Vec<&'static str>,
    pub seen: Seen,
    done_cfg: u32,
    bolter: bool,
    /// the approach: a wire was caught
    trapped: bool,
    /// the approach, the frame before: speed (kt EAS), AoA (deg), vertical speed, offset from the centreline, lz
    prev: Option<(f64, f64, f64, f64, f64)>,
}

/// What the check does this frame: held keys, key presses (DOM codes), and the stick and throttles if it flies.
pub struct AutoIn {
    pub keys: JetKeys,
    pub presses: Vec<&'static str>,
    pub autopilot: Option<Ctl>,
}

/// An attitude hold: bank `bank` (rad, + right wing down), the flight path `gam` (rad) through the CAS's g command.
fn hold(j: &Airframe, gam: f64, bank: f64, thr: f64, gain: f64) -> Ctl {
    let (_, roll, _) = j.attitude();
    let vh = m::hypot2(j.vel.x, j.vel.z);
    let g = m::atan2(j.vel.y, vh);
    Ctl {
        pitch: clamp(gain * (gam - g), -0.35, 0.45),
        roll: clamp(1.2 * (bank - roll), -0.45, 0.45),
        yaw: 0.0,
        throttle: vec![thr, thr],
        brake_l: 0.0,
        brake_r: 0.0,
    }
}

impl AutoJet {
    pub fn new(kind: Kind) -> AutoJet {
        AutoJet {
            kind,
            t: 0.0,
            fly_t: 0.0,
            thr: 0.65,
            pressed: Vec::new(),
            seen: Seen::default(),
            done_cfg: 0,
            bolter: false,
            trapped: false,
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
        let aim_z = 41.0 - HOOK_TIP[2];
        let (u, v) = (DECKOPS.land_x, aim_z + dist);
        let x = l.x + u * co + v * si;
        let z = l.z - u * si + v * co;
        (x, z, l.yaw, l.deck + 2.3 + dist * m::tan(GS))
    }

    /// The flight model's events of the last step and the state after it (call after the jet's update).
    pub fn after(&mut self, jp: &JetPlay, dt: f64) {
        let j = &jp.j;
        for e in &j.events {
            self.seen.events.push((self.t, e.e, e.val));
            if e.e == "trap" {
                self.seen.wire = e.wire;
            }
            match e.e {
                "touchdown" | "trap" if self.seen.touch.is_none() => {
                    self.seen.touch = self.prev.map(|(kt, a, vs, lx, lz)| {
                        format!(
                            "{} at {:.2} s: {kt:.0} kt EAS, AoA {a:.1} deg, sink {vs:.1} m/s, {lx:+.1} m off the centreline, {:.1} m short of the aim point",
                            e.e, self.t, lz - (41.0 - HOOK_TIP[2])
                        )
                    });
                }
                "catshot" => self.seen.shot_at = Some(self.t),
                "catend" => {
                    self.seen.end_at = Some(self.t);
                    self.seen.end_cat_v = e.val;
                    self.seen.end_kt = Some(j.eas * KT);
                    self.seen.end_y = Some(j.pos.y);
                }
                _ => {}
            }
        }
        if self.seen.end_at.is_some() && self.fly_t < 20.0 {
            let y = j.pos.y;
            if self.seen.sink.is_none_or(|(s, _)| y < s) {
                self.seen.sink = Some((y, self.t));
            }
        }
        let _ = dt;
    }

    /// This frame's controls.
    pub fn step(&mut self, jp: &JetPlay, c: Carrier, dt: f64) -> AutoIn {
        self.t += dt;
        self.pressed.clear();
        let ap = match self.kind {
            Kind::Launch => self.launch(jp, dt),
            Kind::Approach => self.approach(jp, c, dt),
        };
        let mut keys = JetKeys::default();
        if let Some(k) = ap.0 {
            keys = k;
        }
        AutoIn { keys, presses: std::mem::take(&mut self.pressed), autopilot: ap.1 }
    }

    /// On the cat: the throttle keys to MIL and a little over (the game's keys: Shift held), held for the shot;
    /// after the stroke: wings level, a 10 degree climb, gear up (G) at 2 s, flaps to AUTO (L, L from HALF) at 4 s;
    /// from 8 s a 30 degree left bank, still climbing.
    fn launch(&mut self, jp: &JetPlay, dt: f64) -> (Option<JetKeys>, Option<Ctl>) {
        let j = &jp.j;
        if self.seen.end_at.is_none() {
            // the keys: thr_up while the lever is under 0.82 (MIL is 0.8; AB from 0.84)
            let keys = JetKeys { thr_up: jp.thr < 0.82, ..JetKeys::default() };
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
            self.press("KeyL");
        }
        let thr = if j.gear > 0.5 { 0.83 } else { 0.8 };
        let bank = if self.fly_t > 8.0 { -30.0 * DEG } else { 0.0 };
        (None, Some(hold(j, 10.0 * DEG, bank, thr, 2.0)))
    }

    /// The approach: gear (G), full flaps (L, L from AUTO), hook (H) at the start; the throttles on the angle of
    /// attack (on speed), the stick on the glide slope and the centreline (the landing frame's), as the ICLS needles
    /// would be flown; at touchdown full power (the Navy's way: a bolter flies away), idle once the wire holds.
    fn approach(&mut self, jp: &JetPlay, c: Carrier, dt: f64) -> (Option<JetKeys>, Option<Ctl>) {
        let j = &jp.j;
        if self.done_cfg == 0 {
            self.done_cfg = 1;
            self.press("KeyG");
            self.press("KeyL");
            self.press("KeyL");
            self.press("KeyH");
        }
        self.fly_t += dt;
        let l = land_frame(c, &DECKOPS);
        let (co, si) = (m::cos(l.yaw), m::sin(l.yaw));
        let aim_z = 41.0 - HOOK_TIP[2];
        let (dx, dz) = (j.pos.x - l.x, j.pos.z - l.z);
        let lx = dx * co - dz * si - DECKOPS.land_x;
        let lz = dx * si + dz * co;
        let r = lz - aim_z;
        let vx = j.vel.x * co - j.vel.z * si;
        let vz = j.vel.x * si + j.vel.z * co;
        self.prev = Some((j.eas * KT, j.alpha / DEG, j.vel.y, lx, lz));
        if j.wire.is_some() {
            self.trapped = true;
        }
        if self.trapped {
            // trapped: idle, hands off, the brakes on once the wire lets go
            let b = if j.wire.is_none() { 1.0 } else { 0.0 };
            return (None, Some(Ctl { brake_l: b, brake_r: b, ..hold(j, 0.0, 0.0, 0.0, 0.0) }));
        }
        if j.on_ground {
            if jp.stopped_on_deck_hint() {
                return (None, Some(hold(j, 0.0, 0.0, 0.0, 0.0)));
            }
            // on the deck without a wire: full power, a bolter
            self.bolter = true;
            return (None, Some(Ctl { pitch: 0.25, ..hold(j, 0.0, 0.0, 1.0, 0.0) }));
        }
        if self.bolter {
            return (None, Some(hold(j, 8.0 * DEG, 0.0, 1.0, 2.0)));
        }
        // the glide slope: the height it wants here, and the sink rate that flies it
        let want_y = l.deck + 2.3 + m::max(r, 0.0) * m::tan(GS);
        let vs = vz.abs() * -m::tan(GS) + 0.25 * (want_y - j.pos.y);
        let vh = m::hypot2(j.vel.x, j.vel.z);
        let gam = m::atan2(vs, vh);
        // the centreline: bank toward it, no more than 12 degrees
        let bank = clamp(-0.004 * lx - 0.05 * vx, -12.0 * DEG, 12.0 * DEG);
        // the throttles on the angle of attack
        self.thr = clamp(self.thr + (j.alpha - ON_SPEED) * 3.0 * dt, 0.0, 0.84);
        let mut ctl = hold(j, gam, bank, self.thr, 2.5);
        ctl.pitch = clamp(ctl.pitch, -0.3, 0.3);
        (None, Some(ctl))
    }
}

impl AutoJet {
    /// What happened at the ramp (the approach check): the trap and its wire, a bolter, the loss, or still on the way.
    pub fn verdict(&self, jp: &JetPlay) -> String {
        let ev = |n: &str| self.seen.events.iter().find(|(_, e, _)| *e == n).copied();
        let touch = ev("touchdown");
        if let Some((t, _, v)) = ev("trap") {
            let w = self.seen.wire.unwrap_or(0);
            return format!(
                "TRAPPED at {t:.2} s, wire {w}{} at {:.1} m/s; {}",
                if w == 3 { " (the target wire: OK PASS)" } else { "" },
                v.unwrap_or(f64::NAN),
                if jp.stopped_on_deck_hint() { "stopped on deck" } else { "rolling" }
            );
        }
        if let Some(l) = &jp.last_loss {
            return format!(
                "LOST: {} at x {:.1} y {:.1} z {:.1} (ground {:.1}), velocity {:?}{}",
                l.why,
                l.pos[0],
                l.pos[1],
                l.pos[2],
                l.ground,
                l.vel,
                touch.map_or(String::new(), |(t, _, _)| format!("; touched down at {t:.2} s"))
            );
        }
        if self.bolter {
            return format!(
                "BOLTER: touched down at {:.2} s without a wire, full power, flying away (y {:.1} m)",
                touch.map_or(f64::NAN, |(t, _, _)| t),
                jp.j.pos.y
            );
        }
        format!("no touchdown yet (y {:.1} m)", jp.j.pos.y)
    }
}

/// `stoppedOnDeck` without the world: on the ground, no wire, no cat, slow (the check's own test).
trait Stopped {
    fn stopped_on_deck_hint(&self) -> bool;
}
impl Stopped for JetPlay {
    fn stopped_on_deck_hint(&self) -> bool {
        let j = &self.j;
        j.on_ground && j.wire.is_none() && j.cat.is_none() && m::hypot2(j.vel.x, j.vel.z) < 0.6
    }
}
