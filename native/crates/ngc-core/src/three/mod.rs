//! three.js maths (r170, the revision in game/vendor) in `f64`, method for method.
//!
//! The JS game computes with `THREE.Vector3`, `Quaternion`, `Euler`, `Matrix4`. A general vector library gives other
//! bits: it forms `lerp`, the quaternion product, `slerp`, a vector turned by a quaternion and the Euler conversions
//! with other expressions, and it disagrees in the corners (three normalises a zero vector to zero, not to NaN).
//! Every method here is the three.js expression, in the same order of operations, so simulation code ported line by
//! line gives the JS result. Tested against three itself: tools/golden/core/three.mjs, tests/three.rs.
//!
//! How a port reads: three mutates in place and chains (`a.copy(b).add(c).multiplyScalar(2)`); these types are `Copy`
//! values and every method returns the result (`a = b.add(c).multiply_scalar(2.0)`). A `setFrom...` / `make...` method
//! that overwrites the whole object is an associated function (`Quaternion::from_euler(e)`,
//! `Matrix4::make_rotation_x(t)`); one that keeps part of the object takes `self` (`m.look_at(..)`, `m.set_position(..)`).
//!
//! [`Graph`] is `THREE.Object3D` as a transform tree (parents, children, the rotation / quaternion pair, the cached
//! matrices and when they go stale): what rigs, turrets and rotor hubs are computed with. See object3d.rs.
//!
//! [`Color`] is `THREE.Color` with three's colour management (a hex colour is sRGB, stored linear).
//!
//! Not here on purpose: anything three draws with (cameras, buffers; geometry is the ngc-geo crate). `Box3`,
//! `Triangle` and `Ray` (geom.rs) have only the methods a port has needed: add a method when one needs it, with
//! its golden case. There is no `Sphere` yet.

// The methods carry three's names (`add`, `sub`, `min`...), which are also operator-trait names.
#![allow(clippy::should_implement_trait)]

mod color;
mod euler;
mod geom;
mod matrix;
mod object3d;
mod quaternion;
mod vector;

pub use color::{Color, linear_to_srgb, srgb_to_linear};
pub use euler::{Euler, Order};
pub use geom::{Box3, Ray, Triangle};
pub use matrix::{Matrix3, Matrix4};
pub use object3d::{Graph, ObjId, Object3D};
pub use quaternion::Quaternion;
pub use vector::{Vector2, Vector3, Vector4};

/// `THREE.MathUtils`.
pub mod math_utils {
    use crate::jsmath as m;

    /// `Math.PI / 180`.
    pub const DEG2RAD: f64 = std::f64::consts::PI / 180.0;
    /// `180 / Math.PI`.
    pub const RAD2DEG: f64 = 180.0 / std::f64::consts::PI;

    /// `MathUtils.clamp(value, min, max)`: `Math.max(min, Math.min(max, value))`, NaN in, NaN out.
    #[inline]
    pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
        m::max(min, m::min(max, value))
    }

    /// `MathUtils.euclideanModulo(n, m)`: `((n % m) + m) % m`.
    #[inline]
    pub fn euclidean_modulo(n: f64, modulus: f64) -> f64 {
        ((n % modulus) + modulus) % modulus
    }

    /// `MathUtils.mapLinear(x, a1, a2, b1, b2)`.
    #[inline]
    pub fn map_linear(x: f64, a1: f64, a2: f64, b1: f64, b2: f64) -> f64 {
        b1 + (x - a1) * (b2 - b1) / (a2 - a1)
    }

    /// `MathUtils.inverseLerp(x, y, value)`.
    #[inline]
    pub fn inverse_lerp(x: f64, y: f64, value: f64) -> f64 {
        if x != y { (value - x) / (y - x) } else { 0.0 }
    }

    /// `MathUtils.lerp(x, y, t)`: `(1 - t) * x + t * y`.
    #[inline]
    pub fn lerp(x: f64, y: f64, t: f64) -> f64 {
        (1.0 - t) * x + t * y
    }

    /// `MathUtils.damp(x, y, lambda, dt)`.
    #[inline]
    pub fn damp(x: f64, y: f64, lambda: f64, dt: f64) -> f64 {
        lerp(x, y, 1.0 - m::exp(-lambda * dt))
    }

    /// `MathUtils.pingpong(x, length)`.
    #[inline]
    pub fn pingpong(x: f64, length: f64) -> f64 {
        length - (euclidean_modulo(x, length * 2.0) - length).abs()
    }

    /// `MathUtils.smoothstep(x, min, max)`.
    #[inline]
    pub fn smoothstep(x: f64, min: f64, max: f64) -> f64 {
        if x <= min {
            return 0.0;
        }
        if x >= max {
            return 1.0;
        }
        let x = (x - min) / (max - min);
        x * x * (3.0 - 2.0 * x)
    }

    /// `MathUtils.smootherstep(x, min, max)`.
    #[inline]
    pub fn smootherstep(x: f64, min: f64, max: f64) -> f64 {
        if x <= min {
            return 0.0;
        }
        if x >= max {
            return 1.0;
        }
        let x = (x - min) / (max - min);
        x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
    }

    /// `MathUtils.degToRad(degrees)`.
    #[inline]
    pub fn deg_to_rad(degrees: f64) -> f64 {
        degrees * DEG2RAD
    }

    /// `MathUtils.radToDeg(radians)`.
    #[inline]
    pub fn rad_to_deg(radians: f64) -> f64 {
        radians * RAD2DEG
    }
}

/// JS `a || 1` for a length: 0 and NaN give 1.
#[inline]
pub(crate) fn or_one(a: f64) -> f64 {
    if a == 0.0 || a.is_nan() { 1.0 } else { a }
}
