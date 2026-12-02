//! `game/js/units/naval/cv41plan.js`: the real flight-deck edges of USS Midway (CVA-41) after SCB-101.66 (the PD 1970
//! deck plan), traced into the game's ship frame (x starboard, z aft, the real ship x 0.432), every 0.5 m from
//! z -66 to 60. The table itself is generated into [`crate::tables`].

use crate::tables::{CV41_DZ, CV41_PORT, CV41_STBD, CV41_Z0};
use ngc_core::jsmath;

/// `cv41Edge(z)`: the real [port, starboard] deck edge at z (linear between samples).
pub fn cv41_edge(z: f64) -> [f64; 2] {
    let f = (z - CV41_Z0) / CV41_DZ;
    let i = jsmath::max(0.0, jsmath::min((CV41_PORT.len() - 2) as f64, f.floor()));
    let t = jsmath::max(0.0, jsmath::min(1.0, f - i));
    let i = i as usize;
    [CV41_PORT[i] + (CV41_PORT[i + 1] - CV41_PORT[i]) * t, CV41_STBD[i] + (CV41_STBD[i + 1] - CV41_STBD[i]) * t]
}
