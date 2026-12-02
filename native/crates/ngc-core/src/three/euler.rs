//! `THREE.Euler` (r170).

use super::math_utils::clamp;
use super::{Matrix4, Quaternion, Vector3};
use crate::jsmath as m;

/// The rotation order of an [`Euler`]: intrinsic rotations applied in the order of the letters.
#[allow(clippy::upper_case_acronyms)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Order {
    /// three's default.
    #[default]
    XYZ,
    YXZ,
    ZXY,
    ZYX,
    YZX,
    XZY,
}

impl Order {
    /// The three.js string (`'YXZ'`...).
    pub const fn as_str(self) -> &'static str {
        match self {
            Order::XYZ => "XYZ",
            Order::YXZ => "YXZ",
            Order::ZXY => "ZXY",
            Order::ZYX => "ZYX",
            Order::YZX => "YZX",
            Order::XZY => "XZY",
        }
    }

    /// From the three.js string; `None` for anything else (three warns and leaves the angles alone).
    pub fn parse(s: &str) -> Option<Order> {
        Some(match s {
            "XYZ" => Order::XYZ,
            "YXZ" => Order::YXZ,
            "ZXY" => Order::ZXY,
            "ZYX" => Order::ZYX,
            "YZX" => Order::YZX,
            "XZY" => Order::XZY,
            _ => return None,
        })
    }
}

/// `THREE.Euler`: three angles in radians and their order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Euler {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub order: Order,
}

impl Euler {
    #[inline]
    pub const fn new(x: f64, y: f64, z: f64, order: Order) -> Self {
        Euler { x, y, z, order }
    }

    /// `new THREE.Euler(x, y, z)`: order XYZ.
    #[inline]
    pub const fn xyz(x: f64, y: f64, z: f64) -> Self {
        Euler { x, y, z, order: Order::XYZ }
    }

    /// `setFromRotationMatrix(m, order)`: the upper 3 x 3 is assumed a pure rotation.
    pub fn from_rotation_matrix(mat: &Matrix4, order: Order) -> Self {
        let te = &mat.elements;
        let (m11, m12, m13) = (te[0], te[4], te[8]);
        let (m21, m22, m23) = (te[1], te[5], te[9]);
        let (m31, m32, m33) = (te[2], te[6], te[10]);
        let (x, y, z);
        match order {
            Order::XYZ => {
                y = m::asin(clamp(m13, -1.0, 1.0));
                if m13.abs() < 0.9999999 {
                    x = m::atan2(-m23, m33);
                    z = m::atan2(-m12, m11);
                } else {
                    x = m::atan2(m32, m22);
                    z = 0.0;
                }
            }
            Order::YXZ => {
                x = m::asin(-clamp(m23, -1.0, 1.0));
                if m23.abs() < 0.9999999 {
                    y = m::atan2(m13, m33);
                    z = m::atan2(m21, m22);
                } else {
                    y = m::atan2(-m31, m11);
                    z = 0.0;
                }
            }
            Order::ZXY => {
                x = m::asin(clamp(m32, -1.0, 1.0));
                if m32.abs() < 0.9999999 {
                    y = m::atan2(-m31, m33);
                    z = m::atan2(-m12, m22);
                } else {
                    y = 0.0;
                    z = m::atan2(m21, m11);
                }
            }
            Order::ZYX => {
                y = m::asin(-clamp(m31, -1.0, 1.0));
                if m31.abs() < 0.9999999 {
                    x = m::atan2(m32, m33);
                    z = m::atan2(m21, m11);
                } else {
                    x = 0.0;
                    z = m::atan2(-m12, m22);
                }
            }
            Order::YZX => {
                z = m::asin(clamp(m21, -1.0, 1.0));
                if m21.abs() < 0.9999999 {
                    x = m::atan2(-m23, m22);
                    y = m::atan2(-m31, m11);
                } else {
                    x = 0.0;
                    y = m::atan2(m13, m33);
                }
            }
            Order::XZY => {
                z = m::asin(-clamp(m12, -1.0, 1.0));
                if m12.abs() < 0.9999999 {
                    x = m::atan2(m32, m22);
                    y = m::atan2(m13, m11);
                } else {
                    x = m::atan2(-m23, m33);
                    y = 0.0;
                }
            }
        }
        Euler { x, y, z, order }
    }

    /// `setFromQuaternion(q, order)`: through the rotation matrix, as three does.
    #[inline]
    pub fn from_quaternion(q: Quaternion, order: Order) -> Self {
        Euler::from_rotation_matrix(&Matrix4::make_rotation_from_quaternion(q), order)
    }

    /// `setFromVector3(v, order)`.
    #[inline]
    pub fn from_vector3(v: Vector3, order: Order) -> Self {
        Euler::new(v.x, v.y, v.z, order)
    }

    /// `reorder(newOrder)`: the same rotation in another order.
    #[inline]
    pub fn reorder(self, new_order: Order) -> Self {
        Euler::from_quaternion(Quaternion::from_euler(self), new_order)
    }
}
