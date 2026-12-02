//! The geometry kit: three.js r170's geometry layer in Rust, engine-free.
//!
//! Every aircraft, vehicle, ship, building, weapon and figure in the JS game is built in code from three.js geometry
//! (there are no model files), so the native build has to produce the same vertices. This crate is that layer, ported
//! method for method from the vendored build (game/vendor/three.module.min.js) and tested against three itself:
//! tools/golden/geo/*.mjs write the goldens, tests/*.rs replay them.
//!
//! - [`BufferGeometry`] and [`BufferAttribute`]: attributes keep their JS element type (`f32` for a
//!   `Float32BufferAttribute`), arithmetic is `f64`, and values are rounded exactly where three writes into a typed array.
//! - [`primitives`]: `BoxGeometry`, `CylinderGeometry`, `ConeGeometry`, `SphereGeometry`, `PlaneGeometry`, `Torus`,
//!   `Circle`, `Ring`, the polyhedra, `Lathe`, `Edges`.
//! - [`curves`] and [`path`]: `Curve` and the curve classes, `CurvePath`, `Path`, `Shape`, `ShapeUtils`; [`earcut`] as
//!   three bundles it; [`extrude`]: `ShapeGeometry`, `ExtrudeGeometry`, `TubeGeometry`, `CapsuleGeometry`.
//!
//! Vectors and matrices are `ngc_core::three`.

pub mod airkit;
pub mod attribute;
pub mod bounds;
pub mod curves;
pub mod detailnoise;
pub mod earcut;
pub mod extrude;
pub mod gamemats;
pub mod geometry;
pub mod jsfmt;
pub mod loftkit;
pub mod merge;
pub mod model;
pub mod path;
pub mod primitives;
pub mod wheelkit;
pub mod worldkit;

pub use attribute::{Array, BufferAttribute};
pub use bounds::{Box3, Sphere, triangle_normal};
pub use geometry::{BufferGeometry, Group, array_needs_uint32};
pub use model::{Blending, Material, MaterialKind, Model, Physical, Side, UnitDetail};
