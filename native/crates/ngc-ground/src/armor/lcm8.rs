//! The simulation part of `game/js/units/armor/lcm8.js`: the LCM-8 "Mike boat"'s dimensions (`LCM8`) and its deck as a
//! platform (`lcmDeck`: the well, the stern deck and the pilothouse roof, the wing walls, the bow bulwark, the ramp at
//! its angle). Frame (ship convention): x starboard, y up from the waterline, z aft (bow at -z). Not here: the mesh
//! (`buildLCM8Mesh`, `buildHardMesh`: the models pass) and the twin-diesel sound (`lcmSound`).

use ngc_core::jsmath;

/// `LCM8.WELL`: the cargo well (half width, from the ramp hinge aft, floor height).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Well {
    pub x: f64,
    pub z0: f64,
    pub z1: f64,
    pub y: f64,
}
/// `LCM8.PILOTHOUSE` (`roof` above `STERN_DECK`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pilothouse {
    pub z: f64,
    pub w: f64,
    pub d: f64,
    pub roof: f64,
}
/// `LCM8.RAMP`: length, half width, the angles (rad from horizontal) raised and lowered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    pub len: f64,
    pub hw: f64,
    pub up: f64,
    pub down: f64,
}
/// `LCM8`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lcm8 {
    pub l: f64,
    pub b: f64,
    pub draft: f64,
    /// m/s loaded / light
    pub speed: f64,
    pub speed_light: f64,
    pub well: Well,
    pub gunwale: f64,
    pub stern_deck: f64,
    pub bow: f64,
    pub stern: f64,
    pub pilothouse: Pilothouse,
    pub ramp: Ramp,
}
pub const LCM8: Lcm8 = Lcm8 {
    l: 22.43,
    b: 6.42,
    draft: 1.5,
    speed: 4.6,
    speed_light: 6.2,
    well: Well { x: 2.25, z0: -9.6, z1: 3.4, y: 0.4 },
    gunwale: 2.25,
    stern_deck: 2.3,
    bow: -10.6,
    stern: 11.2,
    pilothouse: Pilothouse { z: 6.4, w: 2.9, d: 2.5, roof: 1.56 },
    ramp: Ramp { len: 3.7, hw: 2.2, up: 1.42, down: -0.42 },
};

/// `lcmDeck(lx, lz, ramp)`: the deck under (lx, lz) relative to the boat's `p.y`, or -1e9 off the boat; `ramp` = the
/// ramp angle (rad, + = raised).
pub fn lcm_deck(lx: f64, lz: f64, ramp: f64) -> f64 {
    let w = LCM8.well;
    let ax = lx.abs();
    if lz > LCM8.stern || ax > LCM8.b / 2.0 {
        return -1e9;
    }
    let p = LCM8.pilothouse;
    if ax < p.w / 2.0 && (lz - p.z).abs() < p.d / 2.0 {
        return LCM8.stern_deck + p.roof;
    }
    if lz >= w.z0 && lz <= w.z1 && ax <= w.x {
        return w.y;
    }
    if lz > w.z1 {
        return if lz < w.z1 + 0.5 { LCM8.stern_deck + 0.6 } else { LCM8.stern_deck };
    }
    if ax > w.x && lz >= LCM8.bow {
        return LCM8.gunwale;
    }
    if lz < w.z0 && ax <= LCM8.ramp.hw {
        let r = LCM8.ramp;
        let c = jsmath::cos(ramp);
        let s = jsmath::sin(ramp);
        let along = w.z0 - lz;
        if c < 0.2 {
            return if along < 0.35 { w.y + r.len * s } else { -1e9 };
        }
        if along > r.len * c {
            return -1e9;
        }
        return w.y + along * s / c;
    }
    if lz >= LCM8.bow && lz < w.z0 {
        return LCM8.gunwale;
    }
    -1e9
}
