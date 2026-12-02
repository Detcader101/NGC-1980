//! The world's ground: a port of `game/js/world.js` (gradient noise, the endless land outside the control zone) and
//! `game/js/world/terrain.js` (the zone: one large island with bays, a mountain spine, a plateau, rivers; baked on a
//! 2.5 m grid with a surface type per cell).
//!
//! Ported expression by expression, in the JS order of operations, so the baked grid matches the JS grid to the bit
//! wherever only `+ - * / sqrt` are involved. Golden tests: `tests/golden.rs` against `native/golden/world/`.
//!
//! Also: the air base outside the zone (`airbase`: `world/airbase.js`, `rawH`), the lived-in world's network and
//! road beds (`net`: `world/net.js`, `islandH` = `Net::island_h`) and the lots whose platforms are part of the
//! ground (`layout`: `world/layout.js`).

pub mod airbase;
pub mod chunkgen;
pub mod coast;
pub mod damage;
pub mod doors;
pub mod erode;
pub mod forest;
pub mod hydro;
mod jsutil;
pub mod layout;
pub mod native;
pub mod naturehost;
pub mod nav;
pub mod net;
pub mod noise;
pub mod profile;
pub mod rooms;
pub mod sites;
pub mod solid;
pub mod survey;
pub mod terrain;
pub mod visibility;

pub use airbase::{Airbase, airbase, raw_h};
pub use noise::{fbm, noise, ridged, wild_h};
pub use profile::TerrainProfile;
pub use sites::{BOUND, ISLANDS, SEA_FLOOR, Site, SiteKind, fleet_start, in_zone, island_at};
pub use terrain::{PlanSample, SURF_NAMES, Surface, ZONE_C, ZONE_E, ZONE_N, Zone, zone};

/// `sm(a, b, x)` as `world/terrain.js` writes it: smoothstep with the clamp spelt as two comparisons.
/// (`world.js` spells the clamp with `Math.min` / `Math.max`; the two agree for every input, NaN included.)
#[inline]
pub(crate) fn sm(a: f64, b: f64, x: f64) -> f64 {
    let t = (x - a) / (b - a);
    let u = if t < 0.0 {
        0.0
    } else if t > 1.0 {
        1.0
    } else {
        t
    };
    u * u * (3.0 - 2.0 * u)
}

/// `mix(a, b, t)`.
#[inline]
pub(crate) fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
