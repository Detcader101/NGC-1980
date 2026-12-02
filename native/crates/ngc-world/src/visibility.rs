//! The shared distance policy: a port of `game/js/world/visibility.js` (`LOD`, `smooth`, `drawDistance`,
//! `lodWeights`). The fog-chunk and shader patches (`radialFog`, `lodShader`) are renderer work.

use ngc_core::jsmath::{max, min};

/// `LOD`: near / far blend distance and width, the detail layer's, the prefetch margin, the longest draw distance (m).
pub mod lod {
    pub const NEAR: f64 = 520.0;
    pub const BLEND: f64 = 110.0;
    pub const DETAIL: f64 = 240.0;
    pub const DETAIL_BLEND: f64 = 70.0;
    pub const PREFETCH: f64 = 600.0;
    pub const MAX_DRAW: f64 = 2600.0;
}

/// `smooth(a, b, x)`.
pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = max(0.0, min(1.0, (x - a) / (b - a)));
    t * t * (3.0 - 2.0 * t)
}

/// `drawDistance(height, jet)`.
pub fn draw_distance(height: f64, jet: bool) -> f64 {
    min(lod::MAX_DRAW, (if jet { 1100.0 } else { 720.0 }) + max(0.0, height) * 1.6)
}

/// `lodWeights(d)`: { near, far, detail }.
#[derive(Clone, Copy, Debug)]
pub struct LodWeights {
    pub near: f64,
    pub far: f64,
    pub detail: f64,
}

pub fn lod_weights(d: f64) -> LodWeights {
    LodWeights {
        near: 1.0 - smooth(lod::NEAR - lod::BLEND, lod::NEAR + lod::BLEND, d),
        far: smooth(lod::NEAR - lod::BLEND, lod::NEAR + lod::BLEND, d),
        detail: 1.0 - smooth(lod::DETAIL - lod::DETAIL_BLEND, lod::DETAIL + lod::DETAIL_BLEND, d),
    }
}
