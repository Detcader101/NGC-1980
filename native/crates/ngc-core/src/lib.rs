//! NGC-1980 native core: what every ported module shares.
//!
//! Conventions (the JS game's, kept): right-handed axes with Y up (three.js), metres, seconds, radians; simulation
//! numbers are `f64` because JS numbers are. Typed-array stores keep their JS width (`Float32Array` -> `f32`).
//!
//! - [`jsmath`]: the JS `Math` functions and integer coercions with JS semantics. Ported code calls these, never
//!   `f64::max`, `f64::round`, `f64::hypot` or `f64::sin` directly: their results differ from JS in corner cases.
//! - [`jsutil`]: JS runtime behaviours that change results: the order V8's `Array.prototype.sort` leaves elements in
//!   when a comparator is not consistent, how a number prints.
//! - [`rng`]: the seeded generators the game uses, bit for bit; [`dice`]: `Math.random` as one generator drawn in the
//!   JS order.
//! - [`damagecore`]: sim/damagecore.js, the component damage core every vehicle's damage model is built on (here
//!   and not in the war crate so that the aircraft, vehicle and ship crates can build on it).
//! - [`three`]: three.js r170 vectors, quaternions, Euler angles and matrices, method for method. Simulation crates
//!   use these, not a general vector library.

pub mod damagecore;
pub mod dice;
pub mod jsmath;
pub mod jsutil;
pub mod rng;
pub mod three;
