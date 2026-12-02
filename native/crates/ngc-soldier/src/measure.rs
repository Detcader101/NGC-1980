//! The measurements of the acceptance tables (SOLDIER.md A2, A3, A7; the stance, lean, sights and recoil timings),
//! run the same way on the new controller and on the old one, at a simulated frame rate: frames of 1/fps s, inputs
//! sampled at each frame's start as a program samples them. Used by the tests (which assert) and by the `trace`
//! example (which prints the tables new against old).

use crate::data::{self, TICK};
use crate::input::Buttons;
use crate::oldpath::OldMarine;
use crate::soldier::{Event, Soldier, Stance};
use crate::step::{FrameInput, Stepper};
use crate::world::BoxWorld;

/// A script: at time t (s), what is held, the move axes and the look's rate (rad/s yaw + left, pitch + up).
pub type Script<'a> = &'a dyn Fn(f64) -> Cue;

/// What a script holds at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cue {
    pub held: Buttons,
    pub move_x: f64,
    pub move_y: f64,
    pub look_rate: [f64; 2],
}

/// One frame's reading of a controller.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// Time at the frame's end (s).
    pub t: f64,
    pub pos: [f64; 3],
    pub speed: f64,
    pub eye_h: f64,
    pub stance: Stance,
    pub settled: bool,
    pub lean: f64,
    pub ads: f64,
    /// The weapon's carriage (1 up).
    pub raise: f64,
    pub shots: u32,
    pub aim_pitch: f64,
    /// The recoil's transient part (pitch, rad).
    pub kick: f64,
    pub sprinting: bool,
}

/// A controller under test.
pub trait Rig {
    fn frame(&mut self, dt: f64, cue: &Cue) -> Sample;
}

/// The new controller on a box world.
pub struct NewRig {
    pub s: Soldier,
    pub st: Stepper,
    pub w: BoxWorld,
    pub t: f64,
    pub shots: u32,
    pub events: Vec<(f64, Event)>,
    prev: Buttons,
}

impl NewRig {
    pub fn new(weapon: &'static str, w: BoxWorld) -> Self {
        let s = Soldier::new([0.0, 0.0, 0.0], 0.0, weapon, 1980);
        let st = Stepper::new(&s);
        Self { s, st, w, t: 0.0, shots: 0, events: Vec::new(), prev: Buttons::NONE }
    }
}

impl Rig for NewRig {
    fn frame(&mut self, dt: f64, c: &Cue) -> Sample {
        let n = self.st.ticks_for(dt);
        // the frame's turn: the rate over the frame's whole ticks (exact for rates that are whole multiples of a
        // power of two per tick, as the scripts use)
        let fi = FrameInput {
            move_x: c.move_x,
            move_y: c.move_y,
            look_yaw: c.look_rate[0] * TICK * n as f64,
            look_pitch: c.look_rate[1] * TICK * n as f64,
            held: c.held,
            pressed: Buttons(c.held.0 & !self.prev.0),
        };
        self.prev = c.held;
        self.st.run(n, &fi, &mut self.s, &mut self.w);
        self.t += dt;
        for e in &self.st.events {
            if matches!(e, Event::Shot { .. }) {
                self.shots += 1;
            }
            self.events.push((self.t, *e));
        }
        let v = self.st.cur;
        Sample {
            t: self.t,
            pos: v.pos,
            speed: v.vel[0].hypot(v.vel[2]),
            eye_h: self.s.eye_h,
            stance: v.stance,
            settled: v.stance_progress >= 1.0,
            lean: v.lean,
            ads: v.ads,
            raise: v.raise,
            shots: self.shots,
            aim_pitch: v.aim_pitch,
            kick: self.s.rec[1],
            sprinting: v.sprinting,
        }
    }
}

/// The old controller (`ngc-infantry`'s MarineSim) on a flat field.
pub struct OldRig {
    pub m: OldMarine,
    pub t: f64,
}

impl OldRig {
    pub fn new() -> Self {
        Self { m: OldMarine::new(1980), t: 0.0 }
    }
}

impl Default for OldRig {
    fn default() -> Self {
        Self::new()
    }
}

impl Rig for OldRig {
    fn frame(&mut self, dt: f64, c: &Cue) -> Sample {
        let fi = FrameInput {
            move_x: c.move_x,
            move_y: c.move_y,
            look_yaw: c.look_rate[0] * dt,
            look_pitch: c.look_rate[1] * dt,
            held: c.held,
            pressed: Buttons::NONE,
        };
        let o = self.m.frame(dt, &fi);
        self.t += dt;
        let rec = self.m.ms.rifleman.soldier.state["recPitch"].as_f64().unwrap_or(0.0);
        Sample {
            t: self.t,
            pos: o.pos,
            speed: o.vel[0].hypot(o.vel[2]),
            eye_h: o.eye_h,
            stance: match o.stance {
                "crouch" => Stance::Crouch,
                "prone" => Stance::Prone,
                _ => Stance::Stand,
            },
            settled: o.stance_t >= 1.0,
            lean: o.lean,
            ads: o.ads,
            raise: 1.0 - o.lower,
            shots: o.shots,
            aim_pitch: o.aim_pitch,
            kick: rec,
            sprinting: o.sprinting,
        }
    }
}

/// Runs a script for `secs` at `fps`, returning a sample per frame.
pub fn run(rig: &mut dyn Rig, fps: f64, secs: f64, script: Script) -> Vec<Sample> {
    let dt = 1.0 / fps;
    let frames = (secs * fps).round() as usize;
    (0..frames).map(|i| rig.frame(dt, &script(i as f64 * dt))).collect()
}

/// Start and stop: still for 0.25 s, the move held for `on` s, then released for 1.5 s.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StartStop {
    /// The steady speed reached (m/s).
    pub top: f64,
    /// From the press to 90 % of it (s).
    pub t90: f64,
    /// From the release to 10 % of the speed at the release (s), and to under 0.05 m/s.
    pub t10: f64,
    pub t_still: f64,
    /// Distance from the release to standing still (m).
    pub dist: f64,
}

pub fn start_stop(rig: &mut dyn Rig, fps: f64, held: Buttons, on: f64) -> StartStop {
    let t_on = 0.25;
    let t_off = t_on + on;
    let s = run(rig, fps, t_off + 1.5, &|t| Cue {
        held: if t >= t_on && t < t_off { held } else { Buttons::NONE },
        move_y: if t >= t_on && t < t_off { 1.0 } else { 0.0 },
        ..Cue::default()
    });
    let dt = 1.0 / fps;
    let before_off: Vec<&Sample> = s.iter().filter(|x| x.t <= t_off + 1e-9).collect();
    let top = before_off.last().map_or(0.0, |x| x.speed);
    let t90 = s.iter().find(|x| x.t > t_on && x.speed >= 0.9 * top).map_or(f64::NAN, |x| x.t - t_on);
    let release = top;
    let at_off = before_off.last().map_or([0.0; 3], |x| x.pos);
    let after: Vec<&Sample> = s.iter().filter(|x| x.t > t_off + 1e-9).collect();
    let t10 = after.iter().find(|x| x.speed <= 0.1 * release).map_or(f64::NAN, |x| x.t - t_off);
    let still = after.iter().find(|x| x.speed < 0.05);
    let t_still = still.map_or(f64::NAN, |x| x.t - t_off);
    let end = after.last().map_or(at_off, |x| x.pos);
    let _ = dt;
    StartStop { top, t90, t10, t_still, dist: (end[0] - at_off[0]).hypot(end[2] - at_off[2]) }
}

/// A stance change: from standing (or after `setup` presses), the button pressed; the time until the change is done.
pub fn stance_time(rig: &mut dyn Rig, fps: f64, setup: &[Buttons], press: Buttons) -> f64 {
    // each setup press held for one frame, then 2 s to settle
    for b in setup {
        run(rig, fps, 1.0 / fps, &|_| Cue { held: *b, ..Cue::default() });
        run(rig, fps, 2.0, &|_| Cue::default());
    }
    let t0 = rig.frame(1.0 / fps, &Cue { held: press, ..Cue::default() }).t - 1.0 / fps;
    let mut s;
    loop {
        s = rig.frame(1.0 / fps, &Cue::default());
        if s.settled || s.t - t0 > 3.0 {
            break;
        }
    }
    s.t - t0
}

/// Lean right held from still: the time to 95 % and 99 % of full lean.
pub fn lean_time(rig: &mut dyn Rig, fps: f64) -> (f64, f64) {
    let s = run(rig, fps, 1.0, &|_| Cue { held: Buttons::LEAN_RIGHT, ..Cue::default() });
    let f = |k: f64| s.iter().find(|x| x.lean >= k).map_or(f64::NAN, |x| x.t);
    (f(0.95), f(0.99))
}

/// From a sprint of 1.5 s: the time from the change to the first shot (fire held) or to the sights (aim held).
pub fn from_sprint(rig: &mut dyn Rig, fps: f64, then: Buttons) -> (bool, f64) {
    let s = run(rig, fps, 1.5, &|_| Cue { held: Buttons::SPRINT, move_y: 1.0, ..Cue::default() });
    let sprinted = s.last().is_some_and(|x| x.sprinting);
    let t0 = s.last().map_or(0.0, |x| x.t);
    let shots0 = s.last().map_or(0, |x| x.shots);
    for _ in 0..(fps as usize * 2) {
        let x = rig.frame(1.0 / fps, &Cue { held: then, move_y: 1.0, ..Cue::default() });
        let done = if then.has(Buttons::FIRE) { x.shots > shots0 } else { x.ads >= 1.0 };
        if done {
            return (sprinted, x.t - t0);
        }
    }
    (sprinted, f64::NAN)
}

/// The sights from standing still: the time to full.
pub fn ads_time(rig: &mut dyn Rig, fps: f64) -> f64 {
    let s = run(rig, fps, 1.5, &|_| Cue { held: Buttons::AIM, ..Cue::default() });
    s.iter().find(|x| x.ads >= 1.0).map_or(f64::NAN, |x| x.t)
}

/// A recoil trace: aimed from the start, the selector pressed `mode_presses` times from 0.5 s, the trigger held from
/// 1 s for `secs` (a multiple of 1/12 s) and let go for 1 s. Every change is on a 1/12 s boundary, so the trace is
/// the same at every frame rate. Per frame: time from the trigger, aim pitch above it, the transient kick, shots.
pub fn recoil(rig: &mut dyn Rig, fps: f64, secs: f64, mode_presses: u32) -> Vec<(f64, f64, f64, u32)> {
    let f0 = 1.0;
    let s = run(rig, fps, f0 + secs + 1.0, &|t| {
        let mut held = Buttons::AIM;
        for i in 0..mode_presses {
            let a = 0.5 + i as f64 / 6.0;
            if t >= a - 1e-9 && t < a + 1.0 / 12.0 - 1e-9 {
                held = held | Buttons::SELECTOR;
            }
        }
        if t >= f0 - 1e-9 && t < f0 + secs - 1e-9 {
            held = held | Buttons::FIRE;
        }
        Cue { held, ..Cue::default() }
    });
    let p0 = *s.iter().rev().find(|x| x.t <= f0 + 1e-9).expect("a frame before the trigger");
    s.iter()
        .filter(|x| x.t > f0 + 1e-9)
        .map(|x| (x.t - f0, x.aim_pitch - p0.aim_pitch, x.kick, x.shots - p0.shots))
        .collect()
}

/// Recovery: from the last shot, the time until the transient kick is under 10 % of its peak after that shot.
pub fn recovery(trace: &[(f64, f64, f64, u32)]) -> f64 {
    let last = trace.last().map_or(0, |x| x.3);
    let Some(i0) = trace.iter().position(|x| x.3 == last) else { return f64::NAN };
    let t0 = trace[i0].0;
    let peak = trace[i0..].iter().fold(0.0f64, |a, x| a.max(x.2.abs()));
    let ip = trace[i0..].iter().position(|x| x.2.abs() >= peak).unwrap_or(0) + i0;
    trace[ip..].iter().find(|x| x.2.abs() <= 0.1 * peak).map_or(f64::NAN, |x| x.0 - t0)
}

/// The A3 script: walk, turn while moving, crouch, lean, aim, fire, prone, stand, sprint, reload: 10 s. Every change on a
/// multiple of 1/12 s (a frame boundary at 60, 144 and 360 fps); look rates whole multiples of 2^-12 rad a tick.
pub fn a3_script(t: f64) -> Cue {
    let q = 1.0 / 4096.0 / TICK; // rad/s: 2^-12 rad a tick
    let k = (t * 12.0 + 1e-9).floor() as i64; // the twelfth of a second
    let mut c = Cue::default();
    match k {
        0..=11 => {}
        12..=29 => {
            c.move_y = 1.0;
            c.look_rate = [6.0 * q, 0.0];
        }
        30..=41 => {
            c.move_y = 1.0;
            c.move_x = 1.0;
            c.held = Buttons::CROUCH;
            c.look_rate = [-3.0 * q, q];
        }
        42..=53 => {
            c.move_x = -1.0;
            c.held = Buttons::LEAN_LEFT | Buttons::AIM;
        }
        54..=65 => {
            c.held = Buttons::AIM | Buttons::FIRE | Buttons::LEAN_LEFT;
            c.look_rate = [0.0, -2.0 * q];
        }
        66..=67 => c.held = Buttons::PRONE,
        68..=83 => {
            c.move_y = 1.0;
            c.look_rate = [2.0 * q, 0.0];
        }
        84..=85 => c.held = Buttons::PRONE,
        86..=101 => {}
        _ => {
            c.move_y = if k < 114 { 1.0 } else { 0.0 };
            c.held = if k < 114 { Buttons::SPRINT } else { Buttons::RELOAD };
            c.look_rate = [-4.0 * q, 0.0];
        }
    }
    c
}

/// The soldier's whole state as text (`Debug` prints every f64 in its shortest round-trip form: equal text is equal
/// bits).
pub fn state_text(s: &Soldier) -> String {
    format!("{s:?}")
}

/// The A3 run at one frame rate: the state text at every 1/12 s (the common frame boundaries).
pub fn a3_run(fps: f64) -> Vec<String> {
    let mut rig = NewRig::new("M16A1", BoxWorld::flat());
    let dt = 1.0 / fps;
    let per = (fps / 12.0).round() as usize; // frames per twelfth (5 at 60, 12 at 144, 30 at 360)
    let mut out = Vec::new();
    for i in 0..(10 * 12 * per) {
        rig.frame(dt, &a3_script(i as f64 * dt));
        if (i + 1) % per == 0 {
            out.push(state_text(&rig.s));
        }
    }
    out
}

/// The sway's peak half-amplitude (MOA) over `secs` s aimed and still, after 1 s to settle, in `stance`.
pub fn sway_peak(stance: Stance, secs: f64, hold: bool) -> f64 {
    let mut s = Soldier::new([0.0; 3], 0.0, "M16A1", 7);
    s.place([0.0; 3], 0.0, stance);
    let mut w = BoxWorld::flat();
    let mut st = Stepper::new(&s);
    let held = if hold { Buttons::AIM | Buttons::BREATH } else { Buttons::AIM };
    let fi = FrameInput { held, ..FrameInput::default() };
    for _ in 0..data::HZ {
        st.run(1, &fi, &mut s, &mut w);
    }
    let n = (secs * data::HZ as f64) as usize;
    let mut peak = 0.0f64;
    let (y0, p0) = (s.yaw, s.pitch);
    for _ in 0..n {
        st.run(1, &fi, &mut s, &mut w);
        let v = st.cur;
        peak = peak.max((v.aim_yaw - y0).abs()).max((v.aim_pitch - p0).abs());
    }
    peak / data::MOA
}
