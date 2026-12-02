//! `game/js/units/naval/seavisibility.js`: the game-tuned underwater sight distances (m) for a sea state 0..7 and a
//! depth below the live surface. Invalid inputs fall back to sea state 4 / the surface.

use ngc_core::jsmath;

/// `underwaterVisibility`'s `out`: fog start, fog end, and the range past which bodies are culled.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Visibility {
    pub near: f64,
    pub far: f64,
    pub body_range: f64,
}

/// `underwaterVisibility(seaState = 4, depth = 0)`. `None` is the JS `undefined` (the default parameter).
pub fn underwater_visibility(sea_state: Option<f64>, depth: Option<f64>) -> Visibility {
    let ss = sea_state.unwrap_or(4.0);
    let d = depth.unwrap_or(0.0);
    let sea = if ss.is_finite() { jsmath::min(7.0, jsmath::max(0.0, ss)) } else { 4.0 };
    let below = if d.is_finite() { jsmath::max(0.0, d) } else { 0.0 };
    let far = jsmath::max(34.0, 72.0 - 3.0 * sea - 0.45 * below);
    // bodies are culled only after the fog has hidden them, including a small movement margin
    Visibility { near: 4.0, far, body_range: far + 12.0 }
}
