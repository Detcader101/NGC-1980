//! NGC-1980 native: the flight models, ported expression by expression from the JS reference build.
//!
//! - [`huey`]: `game/js/hueyfm.js`, the Bell UH-1H (blade-element main rotor with dynamic inflow, teetering hub,
//!   stabilizer bar, tail-rotor fan, T53 engine with a freewheel and an N2 governor, fuselage, skids).
//!
//! Frames and units are the JS ones: three.js axes for the airframe (x right, y up, nose along -z), FRD body axes for
//! the dynamics (x forward, y right, z down), metres, seconds, radians, kilograms.
//!
//! Ground: a model takes the ground as callbacks exactly where the JS takes `env.groundY` / `env.water` /
//! `env.surfVel`, so the same code flies over the zone terrain (`ngc_world::zone().height`), the island, a ship's deck.
//!
//! Golden tests: `tests/*_golden.rs` against `native/golden/air/` (exporters `tools/golden/air/`); the node benches'
//! assertions are ported unchanged in `tests/*bench.rs`.

pub mod ah1t;
pub mod airframe;
pub mod airlift;
pub mod airwar;
pub mod base;
pub mod c130;
pub mod c130damage;
pub mod cmdisp;
pub mod craft;
pub mod craftjet;
pub mod crafttomcat;
pub mod fd;
pub mod fixedwing;
pub mod gameproj;
pub mod heli;
pub mod helisys;
pub mod huey;
pub mod hueygame;
pub mod hueysight;
pub mod jet;
pub mod jetdamage;
pub mod jetplay;
pub mod jsfmt;
pub mod pilot;
pub mod playkit;
pub mod rotary;
pub mod rounds;
pub mod rwfm;
pub mod sr71;
pub mod sr71damage;
pub mod sr71play;
pub mod tomcat;
pub mod tomcatdamage;
pub mod tomcatplay;
pub mod tomcatsys;

use ngc_core::jsmath;
use ngc_core::three::Vector3;

/// three body axes -> FRD (`toF`: `out.set(-v.z, v.x, -v.y)`).
#[inline]
pub fn to_f(v: Vector3) -> Vector3 {
    Vector3::new(-v.z, v.x, -v.y)
}

/// FRD -> three body axes (`fromF`: `out.set(vf.y, -vf.z, -vf.x)`).
#[inline]
pub fn from_f(vf: Vector3) -> Vector3 {
    Vector3::new(vf.y, -vf.z, -vf.x)
}

/// The surface velocity a moving deck reports (`env.surfVel(x, z)`): `{ vx, vy, vz, w, cx, cz }`. A `vy` the JS leaves
/// undefined is 0 here (every reader spells it `sv.vy || 0` or tests it for truth).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfVel {
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub w: f64,
    pub cx: f64,
    pub cz: f64,
}

/// JS truthiness of a number (`if (x)`): false for 0, -0 and NaN.
#[inline]
pub(crate) fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

/// `x || 0` for a number that may be undefined.
#[inline]
pub(crate) fn or0(x: Option<f64>) -> f64 {
    match x {
        Some(v) if truthy(v) => v,
        _ => 0.0,
    }
}

/// `Math.max(a, b)` / `Math.min(a, b)` (NaN-propagating, signed zeros as JS orders them).
#[inline]
pub(crate) fn max(a: f64, b: f64) -> f64 {
    jsmath::max(a, b)
}
#[inline]
pub(crate) fn min(a: f64, b: f64) -> f64 {
    jsmath::min(a, b)
}
