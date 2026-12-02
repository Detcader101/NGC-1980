//! Scripted inputs for the showcase and the pose's tests: the same stream for the program (`--show marine2-walk`)
//! and the headless measurements (tests/pose.rs, examples/posedump.rs).

use crate::input::{Buttons, Input};
use std::f64::consts::PI;

/// One tick's input at time `t` (s) of a script, given the tick length.
pub type Script = fn(t: f64, dt: f64) -> Input;

fn turn(t: f64, dt: f64, t0: f64, dur: f64, total: f64) -> f64 {
    // a smooth turn of `total` radians between t0 and t0 + dur, given as this tick's share
    let s = |x: f64| {
        let u = ((x - t0) / dur).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    total * (s(t + dt) - s(t))
}

/// The showcase walk (a loop of 11.6 s): a second at the ready, the walk toggle on, 4 s of walking forward (about
/// 6 m at quick time), a stop, a half turn on the spot, 4 s back, a stop, a half turn back: the walk, the turn and the
/// stop seen from the side.
pub fn walk_line(t: f64, dt: f64) -> Input {
    let first = t < 11.6;
    let t = t % 11.6;
    let mut i = Input::default();
    if first && (1.0..1.0 + dt).contains(&t) {
        i.pressed = Buttons::WALK;
    }
    if (1.0..5.0).contains(&t) || (6.4..10.4).contains(&t) {
        i.move_y = 1.0;
    }
    i.look_yaw = turn(t, dt, 5.4, 0.7, PI) + turn(t, dt, 10.8, 0.7, PI);
    i
}

/// A tour of every state the pose blends (for the tests): still, walk, run, sprint, stop, aim while walking, lean
/// both ways, backwards, sideways, crouch, crouched walk, prone, stand up, a stance reversed half-way, a sprint
/// stopped by aiming. 30 s.
pub fn tour(t: f64, dt: f64) -> Input {
    let mut i = Input::default();
    let at = |a: f64| (a..a + dt).contains(&t);
    let span = |a: f64, b: f64| (a..b).contains(&t);
    if at(1.0) {
        i.pressed = Buttons::WALK;
    }
    if span(1.0, 3.0) || span(3.2, 5.0) || span(5.2, 7.0) {
        i.move_y = 1.0;
    }
    if at(3.2) {
        i.pressed = Buttons::WALK; // walk off: run
    }
    if span(5.2, 7.0) {
        i.held = Buttons::SPRINT;
    }
    if span(7.5, 9.5) {
        i.held = Buttons::AIM;
        i.move_y = 0.6;
    }
    if span(8.0, 8.6) {
        i.held = i.held | Buttons::LEAN_LEFT;
    }
    if span(8.8, 9.4) {
        i.held = i.held | Buttons::LEAN_RIGHT;
    }
    if span(10.0, 11.5) {
        i.move_y = -1.0;
    }
    if span(12.0, 13.5) {
        i.move_x = 1.0;
    }
    if span(13.5, 14.5) {
        i.move_x = -1.0;
        i.move_y = 1.0;
    }
    if at(15.0) {
        i.pressed = Buttons::CROUCH;
    }
    if span(16.0, 18.0) {
        i.move_y = 1.0;
    }
    if at(18.5) {
        i.pressed = Buttons::PRONE;
    }
    if span(20.5, 21.5) {
        i.move_y = 1.0;
    }
    if at(22.0) {
        i.pressed = Buttons::PRONE; // up
    }
    if at(24.0) {
        i.pressed = Buttons::CROUCH;
    }
    if at(24.12) {
        i.pressed = Buttons::CROUCH; // reversed half-way
    }
    if span(25.0, 26.5) {
        i.held = Buttons::SPRINT;
        i.move_y = 1.0;
    }
    if span(26.0, 26.5) {
        i.held = Buttons::AIM;
    }
    i.look_yaw = turn(t, dt, 27.0, 1.0, PI * 0.75);
    i.look_pitch = turn(t, dt, 28.0, 0.5, 0.4) + turn(t, dt, 28.8, 0.5, -0.7);
    i
}

/// The drill the owner judges the soldier by (soldier4; also `--show marine2-drill`): standing at the ready, down
/// to a knee, the sights, prone from the knee, up to standing, then walking off and stopping, a turn back, and again.
/// A loop of 16 s: 0 ready; 1.0 kneel; 2.2-3.4 aimed on the knee; 4.0 prone; 7.0 up (prone -> standing, 1.1 s);
/// 9.0 the walk toggle on and walking 3 s; 12.0 stopped; 12.6 a half turn on the spot; 14.6 the walk toggle off.
pub fn drill(t: f64, dt: f64) -> Input {
    let t = t % 16.0;
    let at = |a: f64| (a..a + dt).contains(&t);
    let mut i = Input::default();
    if at(1.0) {
        i.pressed = Buttons::CROUCH;
    }
    if (2.2..3.4).contains(&t) {
        i.held = Buttons::AIM;
    }
    if at(4.0) || at(7.0) {
        i.pressed = Buttons::PRONE;
    }
    if at(9.0) || at(14.6) {
        i.pressed = Buttons::WALK;
    }
    if (9.0..12.0).contains(&t) {
        i.move_y = 1.0;
    }
    i.look_yaw = turn(t, dt, 12.6, 0.8, PI);
    i
}

/// Leaning while aimed, standing (soldier4's sheets): 1 s aimed, 1.2 s full left, 1.2 s full right, back.
pub fn lean(t: f64, _dt: f64) -> Input {
    let mut i = Input { held: Buttons::AIM, ..Default::default() };
    if (1.0..2.2).contains(&t) {
        i.held = i.held | Buttons::LEAN_LEFT;
    }
    if (2.6..3.8).contains(&t) {
        i.held = i.held | Buttons::LEAN_RIGHT;
    }
    i
}
