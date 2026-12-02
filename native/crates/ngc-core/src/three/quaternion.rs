//! `THREE.Quaternion` (r170).

use super::math_utils::clamp;
use super::{Euler, Matrix4, Order, Vector3};
use crate::jsmath as m;

/// `THREE.Quaternion`. The default is the identity (0, 0, 0, 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quaternion {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Default for Quaternion {
    fn default() -> Self {
        Quaternion::IDENTITY
    }
}

impl Quaternion {
    pub const IDENTITY: Quaternion = Quaternion::new(0.0, 0.0, 0.0, 1.0);

    #[inline]
    pub const fn new(x: f64, y: f64, z: f64, w: f64) -> Self {
        Quaternion { x, y, z, w }
    }

    /// `setFromEuler(euler)`.
    pub fn from_euler(euler: Euler) -> Self {
        let (x, y, z) = (euler.x, euler.y, euler.z);
        let c1 = m::cos(x / 2.0);
        let c2 = m::cos(y / 2.0);
        let c3 = m::cos(z / 2.0);
        let s1 = m::sin(x / 2.0);
        let s2 = m::sin(y / 2.0);
        let s3 = m::sin(z / 2.0);
        match euler.order {
            Order::XYZ => Quaternion::new(
                s1 * c2 * c3 + c1 * s2 * s3,
                c1 * s2 * c3 - s1 * c2 * s3,
                c1 * c2 * s3 + s1 * s2 * c3,
                c1 * c2 * c3 - s1 * s2 * s3,
            ),
            Order::YXZ => Quaternion::new(
                s1 * c2 * c3 + c1 * s2 * s3,
                c1 * s2 * c3 - s1 * c2 * s3,
                c1 * c2 * s3 - s1 * s2 * c3,
                c1 * c2 * c3 + s1 * s2 * s3,
            ),
            Order::ZXY => Quaternion::new(
                s1 * c2 * c3 - c1 * s2 * s3,
                c1 * s2 * c3 + s1 * c2 * s3,
                c1 * c2 * s3 + s1 * s2 * c3,
                c1 * c2 * c3 - s1 * s2 * s3,
            ),
            Order::ZYX => Quaternion::new(
                s1 * c2 * c3 - c1 * s2 * s3,
                c1 * s2 * c3 + s1 * c2 * s3,
                c1 * c2 * s3 - s1 * s2 * c3,
                c1 * c2 * c3 + s1 * s2 * s3,
            ),
            Order::YZX => Quaternion::new(
                s1 * c2 * c3 + c1 * s2 * s3,
                c1 * s2 * c3 + s1 * c2 * s3,
                c1 * c2 * s3 - s1 * s2 * c3,
                c1 * c2 * c3 - s1 * s2 * s3,
            ),
            Order::XZY => Quaternion::new(
                s1 * c2 * c3 - c1 * s2 * s3,
                c1 * s2 * c3 - s1 * c2 * s3,
                c1 * c2 * s3 + s1 * s2 * c3,
                c1 * c2 * c3 + s1 * s2 * s3,
            ),
        }
    }

    /// `setFromAxisAngle(axis, angle)`: the axis is assumed normalised.
    #[inline]
    pub fn from_axis_angle(axis: Vector3, angle: f64) -> Self {
        let half_angle = angle / 2.0;
        let s = m::sin(half_angle);
        Quaternion::new(axis.x * s, axis.y * s, axis.z * s, m::cos(half_angle))
    }

    /// `setFromRotationMatrix(m)`: the upper 3 x 3 is assumed a pure rotation.
    pub fn from_rotation_matrix(mat: &Matrix4) -> Self {
        let te = &mat.elements;
        let (m11, m12, m13) = (te[0], te[4], te[8]);
        let (m21, m22, m23) = (te[1], te[5], te[9]);
        let (m31, m32, m33) = (te[2], te[6], te[10]);
        let trace = m11 + m22 + m33;
        if trace > 0.0 {
            let s = 0.5 / (trace + 1.0).sqrt();
            Quaternion { w: 0.25 / s, x: (m32 - m23) * s, y: (m13 - m31) * s, z: (m21 - m12) * s }
        } else if m11 > m22 && m11 > m33 {
            let s = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
            Quaternion { w: (m32 - m23) / s, x: 0.25 * s, y: (m12 + m21) / s, z: (m13 + m31) / s }
        } else if m22 > m33 {
            let s = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
            Quaternion { w: (m13 - m31) / s, x: (m12 + m21) / s, y: 0.25 * s, z: (m23 + m32) / s }
        } else {
            let s = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
            Quaternion { w: (m21 - m12) / s, x: (m13 + m31) / s, y: (m23 + m32) / s, z: 0.25 * s }
        }
    }

    /// `setFromUnitVectors(vFrom, vTo)`: both assumed normalised.
    pub fn from_unit_vectors(v_from: Vector3, v_to: Vector3) -> Self {
        let mut r = v_from.dot(v_to) + 1.0;
        let q = if r < f64::EPSILON {
            // vFrom and vTo point in opposite directions
            r = 0.0;
            if v_from.x.abs() > v_from.z.abs() {
                Quaternion::new(-v_from.y, v_from.x, 0.0, r)
            } else {
                Quaternion::new(0.0, -v_from.z, v_from.y, r)
            }
        } else {
            Quaternion::new(
                v_from.y * v_to.z - v_from.z * v_to.y,
                v_from.z * v_to.x - v_from.x * v_to.z,
                v_from.x * v_to.y - v_from.y * v_to.x,
                r,
            )
        };
        q.normalize()
    }

    /// `angleTo(q)`.
    #[inline]
    pub fn angle_to(self, q: Quaternion) -> f64 {
        2.0 * m::acos(clamp(self.dot(q), -1.0, 1.0).abs())
    }

    /// `rotateTowards(q, step)`.
    #[inline]
    pub fn rotate_towards(self, q: Quaternion, step: f64) -> Self {
        let angle = self.angle_to(q);
        if angle == 0.0 {
            return self;
        }
        let t = m::min(1.0, step / angle);
        self.slerp(q, t)
    }

    /// `invert()`: the conjugate (the quaternion is assumed to have unit length).
    #[inline]
    pub fn invert(self) -> Self {
        self.conjugate()
    }

    #[inline]
    pub fn conjugate(self) -> Self {
        Quaternion::new(self.x * -1.0, self.y * -1.0, self.z * -1.0, self.w)
    }

    #[inline]
    pub fn dot(self, v: Quaternion) -> f64 {
        self.x * v.x + self.y * v.y + self.z * v.z + self.w * v.w
    }

    #[inline]
    pub fn length_sq(self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w
    }

    #[inline]
    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt()
    }

    /// `normalize()`: a zero quaternion becomes the identity.
    #[inline]
    pub fn normalize(self) -> Self {
        let mut l = self.length();
        if l == 0.0 {
            Quaternion::IDENTITY
        } else {
            l = 1.0 / l;
            Quaternion::new(self.x * l, self.y * l, self.z * l, self.w * l)
        }
    }

    /// `multiply(q)`: `this * q`.
    #[inline]
    pub fn multiply(self, q: Quaternion) -> Self {
        Quaternion::multiply_quaternions(self, q)
    }

    /// `premultiply(q)`: `q * this`.
    #[inline]
    pub fn premultiply(self, q: Quaternion) -> Self {
        Quaternion::multiply_quaternions(q, self)
    }

    /// `multiplyQuaternions(a, b)`.
    #[inline]
    pub fn multiply_quaternions(a: Quaternion, b: Quaternion) -> Self {
        let (qax, qay, qaz, qaw) = (a.x, a.y, a.z, a.w);
        let (qbx, qby, qbz, qbw) = (b.x, b.y, b.z, b.w);
        Quaternion::new(
            qax * qbw + qaw * qbx + qay * qbz - qaz * qby,
            qay * qbw + qaw * qby + qaz * qbx - qax * qbz,
            qaz * qbw + qaw * qbz + qax * qby - qay * qbx,
            qaw * qbw - qax * qbx - qay * qby - qaz * qbz,
        )
    }

    /// `slerp(qb, t)`.
    pub fn slerp(self, qb: Quaternion, t: f64) -> Self {
        if t == 0.0 {
            return self;
        }
        if t == 1.0 {
            return qb;
        }
        let (x, y, z, w) = (self.x, self.y, self.z, self.w);
        let mut cos_half_theta = w * qb.w + x * qb.x + y * qb.y + z * qb.z;
        // `this` now holds qb, negated when the two are more than a quarter turn apart
        let mut q = if cos_half_theta < 0.0 {
            cos_half_theta = -cos_half_theta;
            Quaternion::new(-qb.x, -qb.y, -qb.z, -qb.w)
        } else {
            qb
        };
        if cos_half_theta >= 1.0 {
            return Quaternion::new(x, y, z, w);
        }
        let sqr_sin_half_theta = 1.0 - cos_half_theta * cos_half_theta;
        if sqr_sin_half_theta <= f64::EPSILON {
            let s = 1.0 - t;
            q.w = s * w + t * q.w;
            q.x = s * x + t * q.x;
            q.y = s * y + t * q.y;
            q.z = s * z + t * q.z;
            return q.normalize();
        }
        let sin_half_theta = sqr_sin_half_theta.sqrt();
        let half_theta = m::atan2(sin_half_theta, cos_half_theta);
        let ratio_a = m::sin((1.0 - t) * half_theta) / sin_half_theta;
        let ratio_b = m::sin(t * half_theta) / sin_half_theta;
        q.w = w * ratio_a + q.w * ratio_b;
        q.x = x * ratio_a + q.x * ratio_b;
        q.y = y * ratio_a + q.y * ratio_b;
        q.z = z * ratio_a + q.z * ratio_b;
        q
    }

    /// `slerpQuaternions(qa, qb, t)`.
    #[inline]
    pub fn slerp_quaternions(qa: Quaternion, qb: Quaternion, t: f64) -> Self {
        qa.slerp(qb, t)
    }

    #[inline]
    pub fn from_array(array: &[f64], offset: usize) -> Self {
        Quaternion::new(array[offset], array[offset + 1], array[offset + 2], array[offset + 3])
    }

    #[inline]
    pub fn to_array(self) -> [f64; 4] {
        [self.x, self.y, self.z, self.w]
    }
}
