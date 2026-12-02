//! The ground vehicles as data: what the JS `build...Mesh()` functions return, as `ngc_geo::Model`s (a tree of
//! objects, meshes and material descriptions) with the handles their `animate` / `setVariant` move.
//!
//! - [`modelkit`]: `units/wheeled/modelkit.js`'s scene half (materials, wheels, decals, `charModel`); its geometry half
//!   is `ngc_geo::wheelkit`.
//! - [`m151model`], [`m35model`]: the M151A2 and the M35A2; [`interior`], [`cabin`]: the driver's place and the cab of
//!   every wheeled vehicle; [`civmodel`] (+ [`beetletrace`]): the four civilian cars; [`boxcarmodel`]: the placeholder.
//! - [`mggeo`]: the vehicle machine guns; [`armorloft`]: the armour's smooth-surface kit; [`tankmodel`]: the running
//!   gear kit and the M60A3; [`m113model`]: the M113A2 / M741A1; [`tankinterior`], [`armorstations`]: the crew stations.
//!
//! Engine-free: the output is `ngc_geo` data. The simulation the models animate from is `ngc_ground`, which also gives
//! the models the specs they share with it.

pub mod armorloft;
pub mod armorstations;
pub mod beetletrace;
pub mod boxcarmodel;
pub mod btr60model;
pub mod btr60trace;
pub mod cabin;
pub mod canvas;
pub mod civmodel;
pub mod defkit;
pub mod defmodels;
pub mod interior;
pub mod interiordraw;
pub mod lvtp7interior;
pub mod lvtp7model;
pub mod lvtp7trace;
pub mod m113model;
pub mod m151model;
pub mod m35model;
pub mod mggeo;
pub mod modelkit;
pub mod runaway;
pub mod sams;
pub mod tankinterior;
pub mod tankmodel;

use ngc_core::three::{Euler, ObjId};
use ngc_geo::Model;

/// `o.rotation.x = v` (and `.y`, `.z`): one Euler component written, the quaternion rebuilt.
pub(crate) fn rot(md: &mut Model, o: ObjId, f: impl FnOnce(&mut Euler)) {
    let mut e = md.graph[o].rotation();
    f(&mut e);
    md.graph[o].set_rotation(e);
}

/// `o.position.set(x, y, z)`
pub(crate) fn pos(md: &mut Model, o: ObjId, x: f64, y: f64, z: f64) {
    md.graph[o].position = ngc_core::three::Vector3::new(x, y, z);
}

/// `Math.sign(x)` for the wheel sides (never NaN here).
pub(crate) fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}
