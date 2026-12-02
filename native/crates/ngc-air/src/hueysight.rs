//! The UH-1H pilot's armament sight as the game uses it: port of the numbers of `game/js/hueysight.js` (`MIL`,
//! `SIGHT_HARMONY`, `sightLine`, the sight line's frame and the mount's placement in `buildHueySight`, and the
//! sight's switches and animation: `toggle`, `lampToggle`, `brighter`, `update`). Engine-free: the mesh, its hit
//! boxes and the reticle's shader are the cockpit model's (`ngc_models_air::hueysight`, which builds the same numbers
//! into the model); main.js's helicopter layer ([`crate::hueygame`]) works the sight through [`Sight`], and the program
//! hands [`Sight::state`] and [`SightPose`] to the model.

use crate::min;
use ngc_core::three::{Matrix3, Matrix4, Vector3};
use std::f64::consts::PI;

/// `MIL`: the US Army mil (rad).
pub const MIL: f64 = PI * 2.0 / 6400.0;

/// `SIGHT_HARMONY`: the sight line is harmonised so the pipper sits on the rocket pair's mean point of impact at
/// `range` (m) for rockets at `v` (m/s) dropping at `g` (m/s^2), launched from `launch` (airframe frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Harmony {
    pub range: f64,
    pub v: f64,
    pub g: f64,
    pub launch: [f64; 3],
}
pub const SIGHT_HARMONY: Harmony = Harmony { range: 250.0, v: 105.0, g: 1.2, launch: [0.0, -0.4, -0.6] };

/// `sightLine(eye, H)`: the unit sight line from the design eye (aircraft frame: x right, y up, -z forward).
pub fn sight_line(eye: Vector3, h: &Harmony) -> Vector3 {
    let t = h.range / h.v;
    let drop = 0.5 * h.g * t * t;
    Vector3::new(h.launch[0] - eye.x, h.launch[1] - drop - eye.y, h.launch[2] - h.range - eye.z).normalize()
}

/// (scale1, a native option) The harmony range on `Scale::Real`: FM 1-140 E-3 sets a sight "at about half the
/// effective range of the weapons", and the FFAR's maximum effective range is 3,000 m (FM 1-140 H-3): 1,500 m.
pub const REAL_HARMONY_RANGE: f64 = 1500.0;

/// (scale1) The sight line for the rounds' profile: `Source` is [`sight_line`] on [`SIGHT_HARMONY`] (105 m/s,
/// g 1.2, 250 m: the pipper 1.6 deg below the boresight); `Real` puts the pipper on the FFAR's point of impact at
/// [`REAL_HARMONY_RANGE`] fired in a hover (FM 1-140's sight card is entered at 0 kt), flown on
/// `crate::rounds` (the Mk 40's burn, drag and standard gravity) from `SIGHT_HARMONY.launch`.
pub fn sight_line_for(eye: Vector3, scale: crate::rounds::Scale) -> Vector3 {
    if !scale.real() {
        return sight_line(eye, &SIGHT_HARMONY);
    }
    let s = crate::rounds::spec(crate::rounds::Ball::Ffar);
    let dir = Vector3::new(0.0, 0.0, -1.0);
    let l = SIGHT_HARMONY.launch;
    let (_, at) =
        crate::rounds::fly(s, dir, Vector3::default(), REAL_HARMONY_RANGE).expect("the FFAR reaches its harmony range");
    Vector3::new(l[0] + at.x - eye.x, l[1] + at.y - eye.y, l[2] + at.z - eye.z).normalize()
}

/// (scale1) [`sight_frame`] on the rounds' profile ([`sight_line_for`]).
pub fn sight_frame_for(eye: Vector3, scale: crate::rounds::Scale) -> SightFrame {
    let bore = sight_line_for(eye, scale);
    let right = Vector3::cross_vectors(bore, Vector3::new(0.0, 1.0, 0.0)).normalize();
    let up = Vector3::cross_vectors(right, bore);
    let glass_at = eye.add_scaled_vector(bore, 0.35);
    let root = Vector3::new(glass_at.x, glass_at.y - (-0.2 + GLASS_Y), glass_at.z - 0.018);
    SightFrame { bore, right, up, root }
}

/// The arm's stowed angle about the hub (`STOW`: swung up inboard, just under the ceiling).
pub const STOW: f64 = -1.45;
/// The combining glass below the housing (`glassY`) and its radius (`glassR`).
pub const GLASS_Y: f64 = -0.105;
pub const GLASS_R: f64 = 0.052;

/// The sight line's frame (the reticle's `uBore`, `uRight`, `uUp`) and where `buildHueySight` puts the mount
/// (`root.position`: the glass centre on the sight line 0.35 m ahead of the eye).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightFrame {
    pub bore: Vector3,
    pub right: Vector3,
    pub up: Vector3,
    pub root: Vector3,
}

/// The frame for a design eye (hueycockpit.js `HUEY_EYE` in the game).
pub fn sight_frame(eye: Vector3) -> SightFrame {
    let bore = sight_line(eye, &SIGHT_HARMONY);
    let right = Vector3::cross_vectors(bore, Vector3::new(0.0, 1.0, 0.0)).normalize();
    let up = Vector3::cross_vectors(right, bore);
    let glass_at = eye.add_scaled_vector(bore, 0.35);
    let root = Vector3::new(glass_at.x, glass_at.y - (-0.2 + GLASS_Y), glass_at.z - 0.018);
    SightFrame { bore, right, up, root }
}

/// What `update` sets on the model: the arm's angle about the hub (`arm.rotation.z`), the lamp switch's
/// (`lampSw.rotation.x`), the reticle's brightness (`uLamp`) and the reticle's world-to-aircraft rotation
/// (`uToLocal`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SightPose {
    pub arm_z: f64,
    pub lamp_sw_x: f64,
    pub lamp: f64,
    pub to_local: Matrix3,
}

/// The sight's state (`S`): deployed (OPERATE) or stowed, the animation `k` 0 stowed .. 1 operating, the reticle
/// lamp switch, the rheostat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub deployed: bool,
    pub k: f64,
    pub lamp: bool,
    pub bril: f64,
}

impl Default for Sight {
    fn default() -> Self {
        Self::new()
    }
}

impl Sight {
    /// `{ deployed: false, k: 0, lamp: true, bril: 0.85 }`.
    pub fn new() -> Self {
        Sight { deployed: false, k: 0.0, lamp: true, bril: 0.85 }
    }
    /// `toggle(v = !S.deployed)`.
    pub fn toggle(&mut self, v: Option<bool>) -> bool {
        self.deployed = v.unwrap_or(!self.deployed);
        self.deployed
    }
    /// `lampToggle()`.
    pub fn lamp_toggle(&mut self) -> bool {
        self.lamp = !self.lamp;
        self.lamp
    }
    /// `brighter()`: 0.25 steps, from full back to 0.25.
    pub fn brighter(&mut self) -> f64 {
        self.bril = if self.bril >= 0.99 { 0.25 } else { min(1.0, self.bril + 0.25) };
        self.bril
    }
    /// `update(dt, frame)`: `frame` is the aircraft's world matrix (the cockpit group's parent).
    pub fn update(&mut self, dt: f64, frame: &Matrix4) -> SightPose {
        self.k += ((if self.deployed { 1.0 } else { 0.0 }) - self.k) * min(1.0, dt * 5.0);
        if dt == 0.0 {
            self.k = if self.deployed { 1.0 } else { 0.0 };
        }
        let e = self.k * self.k * (3.0 - 2.0 * self.k);
        SightPose {
            arm_z: STOW * (1.0 - e),
            lamp_sw_x: if self.lamp { -0.45 } else { 0.45 },
            lamp: if self.lamp && self.k > 0.98 { self.bril } else { 0.0 },
            to_local: Matrix3::from_matrix4(&Matrix4::extract_rotation(frame)).transpose(),
        }
    }
}

#[cfg(test)]
mod scale_tests {
    use super::*;
    use crate::rounds::Scale;

    #[test]
    fn the_source_sight_line_is_the_ports_and_the_real_one_is_lower() {
        let eye = Vector3::new(0.25, 0.9, -1.4);
        assert_eq!(sight_line_for(eye, Scale::Source), sight_line(eye, &SIGHT_HARMONY));
        let l = SIGHT_HARMONY.launch;
        let from_launch = Vector3::new(l[0], l[1], l[2]);
        let dep = |s: Scale| {
            let b = sight_line_for(from_launch, s);
            (-b.y).atan2(-b.z) / MIL
        };
        let (src, real) = (dep(Scale::Source), dep(Scale::Real));
        println!("the pipper below the rockets' line, seen from the launcher: source {src:.1} mil, real {real:.1} mil");
        assert!(real > src);
    }
}
