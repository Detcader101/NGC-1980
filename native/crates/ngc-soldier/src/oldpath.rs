//! The old controller, driven headless for the comparison (brief goal 4): `ngc-infantry`'s `MarineSim` (marinesim.js:
//! the `Rifleman` and `Soldier` of soldier.js, then footsim.js's `Walker`), called read-only as a library on a flat
//! field, frame by frame as the program calls it (`MarineSim::step(dt)`: 1/120 s sub-steps with a remainder, look,
//! stance and actions in the first sub-step only).
//!
//! The same [`FrameInput`] as the new controller's, turned into marine.js's input object: the move axes, the look (the
//! source's `look[0]` is a turn to the right), sprint, walk, the stance as a request on the frame of the press (the
//! source toggles crouch and prone on a repeated request), aim, fire, lean (right - left), breath hold.

use crate::input::Buttons;
use crate::step::FrameInput;
use ngc_infantry::{
    footsim::WalkerWorld,
    inventory::Inventory,
    marinesim::{MarineSim, MarineWorld},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};

/// A flat field of grass at height 0.
#[derive(Default)]
pub struct Flat;

impl WalkerWorld for Flat {
    fn floor(&mut self, _x: f64, _z: f64, y: f64, step: f64, _tall: Option<f64>) -> f64 {
        if 0.0 > y + step { f64::INFINITY } else { 0.0 }
    }
    fn sample(&mut self, _x: f64, _z: f64, o: &mut Value) {
        *o = json!({"h":0,"surface":"grass","water":0,"ny":1});
    }
    fn collide(&mut self, _probe: &mut Value) -> f64 {
        0.0
    }
    fn ladder_at(&mut self, _x: f64, _z: f64, _y: f64, _r: f64) -> Option<Value> {
        None
    }
    fn carry(&mut self, _s: &mut Value) {}
    fn settle(&mut self, _s: &mut Value, _on: bool) {}
}
impl MarineWorld for Flat {}

/// What the comparison reads of the old man after a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OldState {
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub eye_h: f64,
    pub stance: &'static str,
    pub stance_t: f64,
    pub lean: f64,
    pub ads: f64,
    pub lower: f64,
    pub yaw: f64,
    pub aim_pitch: f64,
    pub sprinting: bool,
    pub shots: u32,
}

/// The old Marine on a flat field.
pub struct OldMarine {
    pub ms: MarineSim,
    inv: Inventory,
    alloc: ItemAllocator,
    world: Flat,
    prev: Buttons,
    /// Shots fired so far.
    pub shots: u32,
}

impl OldMarine {
    pub fn new(seed: u32) -> Self {
        let mut inv = Inventory::default();
        let mut alloc = ItemAllocator::default();
        let ms = MarineSim::new(&json!({"seed": seed}), &mut inv, None, &mut alloc);
        let mut o = Self { ms, inv, alloc, world: Flat, prev: Buttons::NONE, shots: 0 };
        o.ms.place(0.0, 0.0, 0.0, 0.0, "stand");
        o
    }

    /// One frame of `dt` seconds.
    pub fn frame(&mut self, dt: f64, fi: &FrameInput) -> OldState {
        let pressed = |b: Buttons| fi.pressed.has(b) || (fi.held.has(b) && !self.prev.has(b));
        let stance = if pressed(Buttons::PRONE) {
            json!("prone")
        } else if pressed(Buttons::CROUCH) {
            json!("crouch")
        } else {
            Value::Null
        };
        let lean = fi.held.has(Buttons::LEAN_RIGHT) as i32 - fi.held.has(Buttons::LEAN_LEFT) as i32;
        let mut input = json!({
            "move": [fi.move_x, fi.move_y],
            "look": [-fi.look_yaw, fi.look_pitch],
            "sprint": fi.held.has(Buttons::SPRINT),
            "walk": fi.held.has(Buttons::WALK),
            "stance": stance,
            "ads": fi.held.has(Buttons::AIM),
            "fire": fi.held.has(Buttons::FIRE),
            "lean": lean,
            "holdBreath": fi.held.has(Buttons::BREATH),
            "actions": [],
        });
        self.prev = fi.held;
        let ev = self.ms.step(dt, &mut input, &mut self.world, &mut self.inv, &mut self.alloc);
        self.shots +=
            ev.as_array().map_or(0, |a| a.iter().filter(|e| e["e"] == "shot" || e["ev"]["e"] == "shot").count() as u32);
        self.state()
    }

    pub fn state(&self) -> OldState {
        let w = &self.ms.walker.state;
        let s = &self.ms.rifleman.soldier.state;
        let n = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
        OldState {
            pos: [n(w, "x"), n(w, "y"), n(w, "z")],
            vel: [n(w, "vx"), n(w, "vy"), n(w, "vz")],
            eye_h: n(s, "eyeH"),
            stance: match s["stance"].as_str().unwrap_or("") {
                "crouch" => "crouch",
                "prone" => "prone",
                _ => "stand",
            },
            stance_t: n(s, "stanceT"),
            lean: n(s, "lean"),
            ads: n(s, "ads"),
            lower: n(s, "lower"),
            yaw: n(s, "yaw"),
            aim_pitch: n(s, "aimPitch"),
            sprinting: s["sprinting"] == true,
            shots: self.shots,
        }
    }
}
