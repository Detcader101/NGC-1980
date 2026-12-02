//! `THREE.Vector2`, `Vector3`, `Vector4` (r170).

use super::math_utils::clamp;
use super::{Euler, Matrix3, Matrix4, Quaternion, or_one};
use crate::jsmath as m;
use std::ops::{Add, Mul, Neg, Sub};

// ------------------------------------------------------------------------------------------------ Vector3

/// `THREE.Vector3`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vector3 {
    pub const ZERO: Vector3 = Vector3::new(0.0, 0.0, 0.0);
    pub const ONE: Vector3 = Vector3::new(1.0, 1.0, 1.0);
    pub const X: Vector3 = Vector3::new(1.0, 0.0, 0.0);
    pub const Y: Vector3 = Vector3::new(0.0, 1.0, 0.0);
    pub const Z: Vector3 = Vector3::new(0.0, 0.0, 1.0);

    #[inline]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Vector3 { x, y, z }
    }

    /// `setScalar(s)`.
    #[inline]
    pub const fn splat(s: f64) -> Self {
        Vector3 { x: s, y: s, z: s }
    }

    /// `getComponent(index)`.
    #[inline]
    pub fn get_component(self, index: usize) -> f64 {
        match index {
            0 => self.x,
            1 => self.y,
            2 => self.z,
            _ => panic!("index is out of range: {index}"),
        }
    }

    /// `setComponent(index, value)`.
    #[inline]
    pub fn set_component(mut self, index: usize, value: f64) -> Self {
        match index {
            0 => self.x = value,
            1 => self.y = value,
            2 => self.z = value,
            _ => panic!("index is out of range: {index}"),
        }
        self
    }

    #[inline]
    pub fn add(self, v: Vector3) -> Self {
        Vector3::new(self.x + v.x, self.y + v.y, self.z + v.z)
    }

    #[inline]
    pub fn add_scalar(self, s: f64) -> Self {
        Vector3::new(self.x + s, self.y + s, self.z + s)
    }

    /// `addScaledVector(v, s)`: `this += v * s`.
    #[inline]
    pub fn add_scaled_vector(self, v: Vector3, s: f64) -> Self {
        Vector3::new(self.x + v.x * s, self.y + v.y * s, self.z + v.z * s)
    }

    #[inline]
    pub fn sub(self, v: Vector3) -> Self {
        Vector3::new(self.x - v.x, self.y - v.y, self.z - v.z)
    }

    #[inline]
    pub fn sub_scalar(self, s: f64) -> Self {
        Vector3::new(self.x - s, self.y - s, self.z - s)
    }

    /// `multiply(v)`: component by component.
    #[inline]
    pub fn multiply(self, v: Vector3) -> Self {
        Vector3::new(self.x * v.x, self.y * v.y, self.z * v.z)
    }

    #[inline]
    pub fn multiply_scalar(self, s: f64) -> Self {
        Vector3::new(self.x * s, self.y * s, self.z * s)
    }

    /// `divide(v)`: component by component.
    #[inline]
    pub fn divide(self, v: Vector3) -> Self {
        Vector3::new(self.x / v.x, self.y / v.y, self.z / v.z)
    }

    /// `divideScalar(s)`: three multiplies by `1 / s`; so does this.
    #[inline]
    pub fn divide_scalar(self, s: f64) -> Self {
        self.multiply_scalar(1.0 / s)
    }

    /// `applyEuler(euler)`.
    #[inline]
    pub fn apply_euler(self, euler: Euler) -> Self {
        self.apply_quaternion(Quaternion::from_euler(euler))
    }

    /// `applyAxisAngle(axis, angle)`.
    #[inline]
    pub fn apply_axis_angle(self, axis: Vector3, angle: f64) -> Self {
        self.apply_quaternion(Quaternion::from_axis_angle(axis, angle))
    }

    /// `applyMatrix3(m)`.
    #[inline]
    pub fn apply_matrix3(self, mat: &Matrix3) -> Self {
        let (x, y, z) = (self.x, self.y, self.z);
        let e = &mat.elements;
        Vector3::new(e[0] * x + e[3] * y + e[6] * z, e[1] * x + e[4] * y + e[7] * z, e[2] * x + e[5] * y + e[8] * z)
    }

    /// `applyNormalMatrix(m)`.
    #[inline]
    pub fn apply_normal_matrix(self, mat: &Matrix3) -> Self {
        self.apply_matrix3(mat).normalize()
    }

    /// `applyMatrix4(m)`: a point, with the perspective divide.
    #[inline]
    pub fn apply_matrix4(self, mat: &Matrix4) -> Self {
        let (x, y, z) = (self.x, self.y, self.z);
        let e = &mat.elements;
        let w = 1.0 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
        Vector3::new(
            (e[0] * x + e[4] * y + e[8] * z + e[12]) * w,
            (e[1] * x + e[5] * y + e[9] * z + e[13]) * w,
            (e[2] * x + e[6] * y + e[10] * z + e[14]) * w,
        )
    }

    /// `applyQuaternion(q)`.
    #[inline]
    pub fn apply_quaternion(self, q: Quaternion) -> Self {
        let (vx, vy, vz) = (self.x, self.y, self.z);
        let (qx, qy, qz, qw) = (q.x, q.y, q.z, q.w);
        // t = 2 * cross(q.xyz, v)
        let tx = 2.0 * (qy * vz - qz * vy);
        let ty = 2.0 * (qz * vx - qx * vz);
        let tz = 2.0 * (qx * vy - qy * vx);
        // v + q.w * t + cross(q.xyz, t)
        Vector3::new(
            vx + qw * tx + qy * tz - qz * ty,
            vy + qw * ty + qz * tx - qx * tz,
            vz + qw * tz + qx * ty - qy * tx,
        )
    }

    /// `transformDirection(m)`: the upper 3 x 3 of `m`, then normalise.
    #[inline]
    pub fn transform_direction(self, mat: &Matrix4) -> Self {
        let (x, y, z) = (self.x, self.y, self.z);
        let e = &mat.elements;
        Vector3::new(e[0] * x + e[4] * y + e[8] * z, e[1] * x + e[5] * y + e[9] * z, e[2] * x + e[6] * y + e[10] * z)
            .normalize()
    }

    #[inline]
    pub fn min(self, v: Vector3) -> Self {
        Vector3::new(m::min(self.x, v.x), m::min(self.y, v.y), m::min(self.z, v.z))
    }

    #[inline]
    pub fn max(self, v: Vector3) -> Self {
        Vector3::new(m::max(self.x, v.x), m::max(self.y, v.y), m::max(self.z, v.z))
    }

    /// `clamp(min, max)`, component by component.
    #[inline]
    pub fn clamp(self, min: Vector3, max: Vector3) -> Self {
        Vector3::new(
            m::max(min.x, m::min(max.x, self.x)),
            m::max(min.y, m::min(max.y, self.y)),
            m::max(min.z, m::min(max.z, self.z)),
        )
    }

    #[inline]
    pub fn clamp_scalar(self, min: f64, max: f64) -> Self {
        Vector3::new(
            m::max(min, m::min(max, self.x)),
            m::max(min, m::min(max, self.y)),
            m::max(min, m::min(max, self.z)),
        )
    }

    #[inline]
    pub fn clamp_length(self, min: f64, max: f64) -> Self {
        let length = self.length();
        self.divide_scalar(or_one(length)).multiply_scalar(m::max(min, m::min(max, length)))
    }

    #[inline]
    pub fn floor(self) -> Self {
        Vector3::new(self.x.floor(), self.y.floor(), self.z.floor())
    }

    #[inline]
    pub fn ceil(self) -> Self {
        Vector3::new(self.x.ceil(), self.y.ceil(), self.z.ceil())
    }

    /// `round()`: `Math.round` (halves up).
    #[inline]
    pub fn round(self) -> Self {
        Vector3::new(m::round(self.x), m::round(self.y), m::round(self.z))
    }

    #[inline]
    pub fn round_to_zero(self) -> Self {
        Vector3::new(self.x.trunc(), self.y.trunc(), self.z.trunc())
    }

    #[inline]
    pub fn negate(self) -> Self {
        Vector3::new(-self.x, -self.y, -self.z)
    }

    #[inline]
    pub fn dot(self, v: Vector3) -> f64 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }

    #[inline]
    pub fn length_sq(self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    #[inline]
    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    #[inline]
    pub fn manhattan_length(self) -> f64 {
        self.x.abs() + self.y.abs() + self.z.abs()
    }

    /// `normalize()`: a zero vector stays zero (`divideScalar(length() || 1)`).
    #[inline]
    pub fn normalize(self) -> Self {
        self.divide_scalar(or_one(self.length()))
    }

    #[inline]
    pub fn set_length(self, length: f64) -> Self {
        self.normalize().multiply_scalar(length)
    }

    /// `lerp(v, alpha)`: `this += (v - this) * alpha`.
    #[inline]
    pub fn lerp(self, v: Vector3, alpha: f64) -> Self {
        Vector3::new(self.x + (v.x - self.x) * alpha, self.y + (v.y - self.y) * alpha, self.z + (v.z - self.z) * alpha)
    }

    /// `lerpVectors(v1, v2, alpha)`.
    #[inline]
    pub fn lerp_vectors(v1: Vector3, v2: Vector3, alpha: f64) -> Self {
        Vector3::new(v1.x + (v2.x - v1.x) * alpha, v1.y + (v2.y - v1.y) * alpha, v1.z + (v2.z - v1.z) * alpha)
    }

    /// `cross(v)` = `crossVectors(this, v)`.
    #[inline]
    pub fn cross(self, v: Vector3) -> Self {
        Vector3::cross_vectors(self, v)
    }

    /// `crossVectors(a, b)`.
    #[inline]
    pub fn cross_vectors(a: Vector3, b: Vector3) -> Self {
        let (ax, ay, az) = (a.x, a.y, a.z);
        let (bx, by, bz) = (b.x, b.y, b.z);
        Vector3::new(ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx)
    }

    /// `projectOnVector(v)`.
    #[inline]
    pub fn project_on_vector(self, v: Vector3) -> Self {
        let denominator = v.length_sq();
        if denominator == 0.0 {
            return Vector3::ZERO;
        }
        let scalar = v.dot(self) / denominator;
        v.multiply_scalar(scalar)
    }

    /// `projectOnPlane(planeNormal)`.
    #[inline]
    pub fn project_on_plane(self, plane_normal: Vector3) -> Self {
        self.sub(self.project_on_vector(plane_normal))
    }

    /// `reflect(normal)`.
    #[inline]
    pub fn reflect(self, normal: Vector3) -> Self {
        self.sub(normal.multiply_scalar(2.0 * self.dot(normal)))
    }

    /// `angleTo(v)`.
    #[inline]
    pub fn angle_to(self, v: Vector3) -> f64 {
        let denominator = (self.length_sq() * v.length_sq()).sqrt();
        if denominator == 0.0 {
            return std::f64::consts::PI / 2.0;
        }
        let theta = self.dot(v) / denominator;
        m::acos(clamp(theta, -1.0, 1.0))
    }

    #[inline]
    pub fn distance_to(self, v: Vector3) -> f64 {
        self.distance_to_squared(v).sqrt()
    }

    #[inline]
    pub fn distance_to_squared(self, v: Vector3) -> f64 {
        let (dx, dy, dz) = (self.x - v.x, self.y - v.y, self.z - v.z);
        dx * dx + dy * dy + dz * dz
    }

    #[inline]
    pub fn manhattan_distance_to(self, v: Vector3) -> f64 {
        (self.x - v.x).abs() + (self.y - v.y).abs() + (self.z - v.z).abs()
    }

    /// `setFromSphericalCoords(radius, phi, theta)`.
    #[inline]
    pub fn from_spherical_coords(radius: f64, phi: f64, theta: f64) -> Self {
        let sin_phi_radius = m::sin(phi) * radius;
        Vector3::new(sin_phi_radius * m::sin(theta), m::cos(phi) * radius, sin_phi_radius * m::cos(theta))
    }

    /// `setFromCylindricalCoords(radius, theta, y)`.
    #[inline]
    pub fn from_cylindrical_coords(radius: f64, theta: f64, y: f64) -> Self {
        Vector3::new(radius * m::sin(theta), y, radius * m::cos(theta))
    }

    /// `setFromMatrixPosition(m)`.
    #[inline]
    pub fn from_matrix_position(mat: &Matrix4) -> Self {
        let e = &mat.elements;
        Vector3::new(e[12], e[13], e[14])
    }

    /// `setFromMatrixScale(m)`.
    #[inline]
    pub fn from_matrix_scale(mat: &Matrix4) -> Self {
        let sx = Vector3::from_matrix_column(mat, 0).length();
        let sy = Vector3::from_matrix_column(mat, 1).length();
        let sz = Vector3::from_matrix_column(mat, 2).length();
        Vector3::new(sx, sy, sz)
    }

    /// `setFromMatrixColumn(m, index)`.
    #[inline]
    pub fn from_matrix_column(mat: &Matrix4, index: usize) -> Self {
        Vector3::from_array(&mat.elements, index * 4)
    }

    /// `setFromMatrix3Column(m, index)`.
    #[inline]
    pub fn from_matrix3_column(mat: &Matrix3, index: usize) -> Self {
        Vector3::from_array(&mat.elements, index * 3)
    }

    /// `setFromEuler(e)`: the three angles as a vector.
    #[inline]
    pub fn from_euler(e: Euler) -> Self {
        Vector3::new(e.x, e.y, e.z)
    }

    /// `fromArray(array, offset)`.
    #[inline]
    pub fn from_array(array: &[f64], offset: usize) -> Self {
        Vector3::new(array[offset], array[offset + 1], array[offset + 2])
    }

    /// `toArray()`.
    #[inline]
    pub fn to_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
}

impl Add for Vector3 {
    type Output = Vector3;
    #[inline]
    fn add(self, v: Vector3) -> Vector3 {
        Vector3::add(self, v)
    }
}

impl Sub for Vector3 {
    type Output = Vector3;
    #[inline]
    fn sub(self, v: Vector3) -> Vector3 {
        Vector3::sub(self, v)
    }
}

impl Mul<f64> for Vector3 {
    type Output = Vector3;
    #[inline]
    fn mul(self, s: f64) -> Vector3 {
        self.multiply_scalar(s)
    }
}

impl Neg for Vector3 {
    type Output = Vector3;
    #[inline]
    fn neg(self) -> Vector3 {
        self.negate()
    }
}

// ------------------------------------------------------------------------------------------------ Vector2

/// `THREE.Vector2`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector2 {
    pub x: f64,
    pub y: f64,
}

impl Vector2 {
    pub const ZERO: Vector2 = Vector2::new(0.0, 0.0);

    #[inline]
    pub const fn new(x: f64, y: f64) -> Self {
        Vector2 { x, y }
    }

    #[inline]
    pub const fn splat(s: f64) -> Self {
        Vector2 { x: s, y: s }
    }

    #[inline]
    pub fn add(self, v: Vector2) -> Self {
        Vector2::new(self.x + v.x, self.y + v.y)
    }

    #[inline]
    pub fn add_scalar(self, s: f64) -> Self {
        Vector2::new(self.x + s, self.y + s)
    }

    #[inline]
    pub fn add_scaled_vector(self, v: Vector2, s: f64) -> Self {
        Vector2::new(self.x + v.x * s, self.y + v.y * s)
    }

    #[inline]
    pub fn sub(self, v: Vector2) -> Self {
        Vector2::new(self.x - v.x, self.y - v.y)
    }

    #[inline]
    pub fn sub_scalar(self, s: f64) -> Self {
        Vector2::new(self.x - s, self.y - s)
    }

    #[inline]
    pub fn multiply(self, v: Vector2) -> Self {
        Vector2::new(self.x * v.x, self.y * v.y)
    }

    #[inline]
    pub fn multiply_scalar(self, s: f64) -> Self {
        Vector2::new(self.x * s, self.y * s)
    }

    #[inline]
    pub fn divide(self, v: Vector2) -> Self {
        Vector2::new(self.x / v.x, self.y / v.y)
    }

    #[inline]
    pub fn divide_scalar(self, s: f64) -> Self {
        self.multiply_scalar(1.0 / s)
    }

    /// `applyMatrix3(m)`: a 2D point (the third coordinate is 1).
    #[inline]
    pub fn apply_matrix3(self, mat: &Matrix3) -> Self {
        let (x, y) = (self.x, self.y);
        let e = &mat.elements;
        Vector2::new(e[0] * x + e[3] * y + e[6], e[1] * x + e[4] * y + e[7])
    }

    #[inline]
    pub fn min(self, v: Vector2) -> Self {
        Vector2::new(m::min(self.x, v.x), m::min(self.y, v.y))
    }

    #[inline]
    pub fn max(self, v: Vector2) -> Self {
        Vector2::new(m::max(self.x, v.x), m::max(self.y, v.y))
    }

    #[inline]
    pub fn clamp(self, min: Vector2, max: Vector2) -> Self {
        Vector2::new(m::max(min.x, m::min(max.x, self.x)), m::max(min.y, m::min(max.y, self.y)))
    }

    #[inline]
    pub fn clamp_scalar(self, min: f64, max: f64) -> Self {
        Vector2::new(m::max(min, m::min(max, self.x)), m::max(min, m::min(max, self.y)))
    }

    #[inline]
    pub fn clamp_length(self, min: f64, max: f64) -> Self {
        let length = self.length();
        self.divide_scalar(or_one(length)).multiply_scalar(m::max(min, m::min(max, length)))
    }

    #[inline]
    pub fn floor(self) -> Self {
        Vector2::new(self.x.floor(), self.y.floor())
    }

    #[inline]
    pub fn ceil(self) -> Self {
        Vector2::new(self.x.ceil(), self.y.ceil())
    }

    #[inline]
    pub fn round(self) -> Self {
        Vector2::new(m::round(self.x), m::round(self.y))
    }

    #[inline]
    pub fn negate(self) -> Self {
        Vector2::new(-self.x, -self.y)
    }

    #[inline]
    pub fn dot(self, v: Vector2) -> f64 {
        self.x * v.x + self.y * v.y
    }

    /// `cross(v)`: the z of the 3D cross product.
    #[inline]
    pub fn cross(self, v: Vector2) -> f64 {
        self.x * v.y - self.y * v.x
    }

    #[inline]
    pub fn length_sq(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    #[inline]
    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    #[inline]
    pub fn manhattan_length(self) -> f64 {
        self.x.abs() + self.y.abs()
    }

    #[inline]
    pub fn normalize(self) -> Self {
        self.divide_scalar(or_one(self.length()))
    }

    /// `angle()`: the angle to the positive x axis, in [0, 2 pi).
    #[inline]
    pub fn angle(self) -> f64 {
        m::atan2(-self.y, -self.x) + std::f64::consts::PI
    }

    #[inline]
    pub fn angle_to(self, v: Vector2) -> f64 {
        let denominator = (self.length_sq() * v.length_sq()).sqrt();
        if denominator == 0.0 {
            return std::f64::consts::PI / 2.0;
        }
        let theta = self.dot(v) / denominator;
        m::acos(clamp(theta, -1.0, 1.0))
    }

    #[inline]
    pub fn distance_to(self, v: Vector2) -> f64 {
        self.distance_to_squared(v).sqrt()
    }

    #[inline]
    pub fn distance_to_squared(self, v: Vector2) -> f64 {
        let (dx, dy) = (self.x - v.x, self.y - v.y);
        dx * dx + dy * dy
    }

    #[inline]
    pub fn set_length(self, length: f64) -> Self {
        self.normalize().multiply_scalar(length)
    }

    #[inline]
    pub fn lerp(self, v: Vector2, alpha: f64) -> Self {
        Vector2::new(self.x + (v.x - self.x) * alpha, self.y + (v.y - self.y) * alpha)
    }

    #[inline]
    pub fn lerp_vectors(v1: Vector2, v2: Vector2, alpha: f64) -> Self {
        Vector2::new(v1.x + (v2.x - v1.x) * alpha, v1.y + (v2.y - v1.y) * alpha)
    }

    /// `rotateAround(center, angle)`.
    #[inline]
    pub fn rotate_around(self, center: Vector2, angle: f64) -> Self {
        let (c, s) = (m::cos(angle), m::sin(angle));
        let x = self.x - center.x;
        let y = self.y - center.y;
        Vector2::new(x * c - y * s + center.x, x * s + y * c + center.y)
    }

    #[inline]
    pub fn from_array(array: &[f64], offset: usize) -> Self {
        Vector2::new(array[offset], array[offset + 1])
    }

    #[inline]
    pub fn to_array(self) -> [f64; 2] {
        [self.x, self.y]
    }
}

impl Add for Vector2 {
    type Output = Vector2;
    #[inline]
    fn add(self, v: Vector2) -> Vector2 {
        Vector2::add(self, v)
    }
}

impl Sub for Vector2 {
    type Output = Vector2;
    #[inline]
    fn sub(self, v: Vector2) -> Vector2 {
        Vector2::sub(self, v)
    }
}

impl Mul<f64> for Vector2 {
    type Output = Vector2;
    #[inline]
    fn mul(self, s: f64) -> Vector2 {
        self.multiply_scalar(s)
    }
}

impl Neg for Vector2 {
    type Output = Vector2;
    #[inline]
    fn neg(self) -> Vector2 {
        self.negate()
    }
}

// ------------------------------------------------------------------------------------------------ Vector4

/// `THREE.Vector4`. The default is (0, 0, 0, 1), as in three.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vector4 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Default for Vector4 {
    fn default() -> Self {
        Vector4::new(0.0, 0.0, 0.0, 1.0)
    }
}

impl Vector4 {
    #[inline]
    pub const fn new(x: f64, y: f64, z: f64, w: f64) -> Self {
        Vector4 { x, y, z, w }
    }

    #[inline]
    pub fn add(self, v: Vector4) -> Self {
        Vector4::new(self.x + v.x, self.y + v.y, self.z + v.z, self.w + v.w)
    }

    #[inline]
    pub fn add_scaled_vector(self, v: Vector4, s: f64) -> Self {
        Vector4::new(self.x + v.x * s, self.y + v.y * s, self.z + v.z * s, self.w + v.w * s)
    }

    #[inline]
    pub fn sub(self, v: Vector4) -> Self {
        Vector4::new(self.x - v.x, self.y - v.y, self.z - v.z, self.w - v.w)
    }

    #[inline]
    pub fn multiply(self, v: Vector4) -> Self {
        Vector4::new(self.x * v.x, self.y * v.y, self.z * v.z, self.w * v.w)
    }

    #[inline]
    pub fn multiply_scalar(self, s: f64) -> Self {
        Vector4::new(self.x * s, self.y * s, self.z * s, self.w * s)
    }

    #[inline]
    pub fn divide_scalar(self, s: f64) -> Self {
        self.multiply_scalar(1.0 / s)
    }

    /// `applyMatrix4(m)`.
    #[inline]
    pub fn apply_matrix4(self, mat: &Matrix4) -> Self {
        let (x, y, z, w) = (self.x, self.y, self.z, self.w);
        let e = &mat.elements;
        Vector4::new(
            e[0] * x + e[4] * y + e[8] * z + e[12] * w,
            e[1] * x + e[5] * y + e[9] * z + e[13] * w,
            e[2] * x + e[6] * y + e[10] * z + e[14] * w,
            e[3] * x + e[7] * y + e[11] * z + e[15] * w,
        )
    }

    #[inline]
    pub fn negate(self) -> Self {
        Vector4::new(-self.x, -self.y, -self.z, -self.w)
    }

    #[inline]
    pub fn dot(self, v: Vector4) -> f64 {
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

    #[inline]
    pub fn normalize(self) -> Self {
        self.divide_scalar(or_one(self.length()))
    }

    #[inline]
    pub fn lerp(self, v: Vector4, alpha: f64) -> Self {
        Vector4::new(
            self.x + (v.x - self.x) * alpha,
            self.y + (v.y - self.y) * alpha,
            self.z + (v.z - self.z) * alpha,
            self.w + (v.w - self.w) * alpha,
        )
    }

    #[inline]
    pub fn from_array(array: &[f64], offset: usize) -> Self {
        Vector4::new(array[offset], array[offset + 1], array[offset + 2], array[offset + 3])
    }

    #[inline]
    pub fn to_array(self) -> [f64; 4] {
        [self.x, self.y, self.z, self.w]
    }
}
