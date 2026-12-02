//! Frames into ticks: how a program (or the trace) runs the 360 Hz controller at any frame rate.
//!
//! Each frame the program hands its time step and what it read of the devices: the buttons held, the buttons pressed
//! since the last frame, the move axes, and the mouse's turn over the frame. [`Stepper::frame`] runs every tick whose
//! end the frame's clock has passed and returns the view to draw, interpolated between the last two ticks.
//!
//! - **The look is spread over the frame's ticks.** The frame's mouse turn happened during the frame, so each of its
//!   ticks gets its share (`turn / n`). The rendered frame shows the whole turn either way (the ticks all run before
//!   it is drawn), but the body's path while turning and moving is then the same at every frame rate. A frame with no
//!   tick (above 360 fps) keeps its turn and its presses for the next.
//! - **Presses are given to the first tick** of the frame (a tap shorter than a frame still counts once).
//! - **The clock counts ticks**, not seconds: frame times are added in units of ticks and the whole ticks taken, so
//!   1/60 s is exactly 6 ticks and 1/144 s is 2, 3, 2, 3 ... with nothing lost to rounding.

use crate::data::HZ;
use crate::input::{Buttons, Input};
use crate::soldier::{Event, Soldier, View};
use crate::world::SoldierWorld;

/// What a frame read of the devices.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameInput {
    pub move_x: f64,
    pub move_y: f64,
    /// The turn over the frame (rad): yaw + left, pitch + up.
    pub look_yaw: f64,
    pub look_pitch: f64,
    pub held: Buttons,
    pub pressed: Buttons,
}

/// Runs the ticks of each frame and keeps the last two views for drawing between them.
#[derive(Clone, Debug)]
pub struct Stepper {
    /// Ticks owed (a fraction of one carried to the next frame).
    pub acc: f64,
    pub prev: View,
    pub cur: View,
    /// Ticks run in all, and in the last frame.
    pub ticks: u64,
    pub last_n: u32,
    /// A frame with no tick: its turn and presses wait for the next.
    carry: FrameInput,
    /// The events of the last frame's ticks, in order.
    pub events: Vec<Event>,
}

impl Stepper {
    pub fn new(s: &Soldier) -> Self {
        let v = s.view();
        Self { acc: 0.0, prev: v, cur: v, ticks: 0, last_n: 0, carry: FrameInput::default(), events: Vec::new() }
    }

    /// Starts over from where the soldier is (after a `place`): nothing to interpolate from.
    pub fn reset(&mut self, s: &Soldier) {
        *self = Self::new(s);
    }

    /// How many ticks a frame of `dt` seconds runs (and the remainder kept).
    pub fn ticks_for(&mut self, dt: f64) -> u32 {
        self.acc += dt * HZ as f64;
        let n = (self.acc + 1e-6).floor().max(0.0);
        self.acc = (self.acc - n).max(0.0);
        n as u32
    }

    /// One frame: runs its ticks with `fi` and returns the view to draw (interpolated by the fraction of a tick the
    /// clock is past the last one).
    pub fn frame<W: SoldierWorld + ?Sized>(&mut self, dt: f64, fi: &FrameInput, s: &mut Soldier, w: &mut W) -> View {
        let n = self.ticks_for(dt);
        self.run(n, fi, s, w);
        self.drawn()
    }

    /// Runs `n` ticks of one frame's input (the trace calls this to step frames of an exact tick count).
    pub fn run<W: SoldierWorld + ?Sized>(&mut self, n: u32, fi: &FrameInput, s: &mut Soldier, w: &mut W) {
        self.run_with(n, fi, s, w, |_, _| {});
    }

    // ---- soldier2: a hook after each tick, for what is stepped with the controller on its tick (the skeleton's
    // pose, `pose::Poser::step`), so that it too is the same at every frame rate.
    /// One frame as [`frame`](Self::frame), calling `on_tick` with each tick's view and the world after the tick.
    pub fn frame_with<W: SoldierWorld + ?Sized>(
        &mut self,
        dt: f64,
        fi: &FrameInput,
        s: &mut Soldier,
        w: &mut W,
        on_tick: impl FnMut(&View, &mut W),
    ) -> View {
        let n = self.ticks_for(dt);
        self.run_with(n, fi, s, w, on_tick);
        self.drawn()
    }
    // ---- end soldier2

    /// [`run`](Self::run) with a hook after each tick (soldier2).
    pub fn run_with<W: SoldierWorld + ?Sized>(
        &mut self,
        n: u32,
        fi: &FrameInput,
        s: &mut Soldier,
        w: &mut W,
        mut on_tick: impl FnMut(&View, &mut W),
    ) {
        self.events.clear();
        self.last_n = n;
        let mut f = *fi;
        f.look_yaw += self.carry.look_yaw;
        f.look_pitch += self.carry.look_pitch;
        f.pressed = f.pressed | self.carry.pressed;
        if n == 0 {
            self.carry = FrameInput { look_yaw: f.look_yaw, look_pitch: f.look_pitch, pressed: f.pressed, ..f };
            return;
        }
        self.carry = FrameInput::default();
        let share = 1.0 / n as f64;
        for i in 0..n {
            let inp = Input {
                move_x: f.move_x,
                move_y: f.move_y,
                look_yaw: f.look_yaw * share,
                look_pitch: f.look_pitch * share,
                held: f.held,
                pressed: if i == 0 { f.pressed } else { Buttons::NONE },
            };
            s.step(&inp, w);
            self.events.extend_from_slice(&s.events);
            self.prev = self.cur;
            self.cur = s.view();
            self.ticks += 1;
            on_tick(&self.cur, w);
        }
    }

    /// The view to draw now.
    pub fn drawn(&self) -> View {
        View::lerp(&self.prev, &self.cur, self.acc.clamp(0.0, 1.0))
    }
}
