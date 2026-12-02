//! `THREE.Matrix4` and `Matrix3` (r170). Column-major `elements`, as in three; `set` takes row-major arguments.
//!
//! The long formulas (determinant, inverse) keep the single-letter names of three's minified build so they can be
//! compared with game/vendor/three.module.min.js character by character.

use super::{Euler, Order, Quaternion, Vector3};
use crate::jsmath as m;

// ------------------------------------------------------------------------------------------------ Matrix4

/// `THREE.Matrix4`. The default is the identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix4 {
    pub elements: [f64; 16],
}

impl Default for Matrix4 {
    fn default() -> Self {
        Matrix4::IDENTITY
    }
}

impl Matrix4 {
    pub const IDENTITY: Matrix4 =
        Matrix4 { elements: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] };

    /// `set(n11, n12, ..., n44)`: arguments by rows, stored by columns.
    #[allow(clippy::too_many_arguments)]
    #[rustfmt::skip]
    #[inline]
    pub const fn set(
        n11: f64, n12: f64, n13: f64, n14: f64,
        n21: f64, n22: f64, n23: f64, n24: f64,
        n31: f64, n32: f64, n33: f64, n34: f64,
        n41: f64, n42: f64, n43: f64, n44: f64,
    ) -> Self {
        Matrix4 { elements: [n11, n21, n31, n41, n12, n22, n32, n42, n13, n23, n33, n43, n14, n24, n34, n44] }
    }

    /// `fromArray(array, offset)`: 16 numbers by columns.
    #[inline]
    pub fn from_array(array: &[f64], offset: usize) -> Self {
        let mut elements = [0.0; 16];
        elements.copy_from_slice(&array[offset..offset + 16]);
        Matrix4 { elements }
    }

    /// `copyPosition(m)`: the translation of `m`, the rest of `self`.
    #[inline]
    pub fn copy_position(mut self, mat: &Matrix4) -> Self {
        self.elements[12] = mat.elements[12];
        self.elements[13] = mat.elements[13];
        self.elements[14] = mat.elements[14];
        self
    }

    /// `setFromMatrix3(m)`.
    #[rustfmt::skip]
    #[inline]
    pub fn from_matrix3(mat: &Matrix3) -> Self {
        let me = &mat.elements;
        Matrix4::set(
            me[0], me[3], me[6], 0.0,
            me[1], me[4], me[7], 0.0,
            me[2], me[5], me[8], 0.0,
            0.0, 0.0, 0.0, 1.0,
        )
    }

    /// `extractBasis(xAxis, yAxis, zAxis)`: the three columns.
    #[inline]
    pub fn extract_basis(&self) -> (Vector3, Vector3, Vector3) {
        (
            Vector3::from_matrix_column(self, 0),
            Vector3::from_matrix_column(self, 1),
            Vector3::from_matrix_column(self, 2),
        )
    }

    /// `makeBasis(xAxis, yAxis, zAxis)`.
    #[rustfmt::skip]
    #[inline]
    pub fn make_basis(x_axis: Vector3, y_axis: Vector3, z_axis: Vector3) -> Self {
        Matrix4::set(
            x_axis.x, y_axis.x, z_axis.x, 0.0,
            x_axis.y, y_axis.y, z_axis.y, 0.0,
            x_axis.z, y_axis.z, z_axis.z, 0.0,
            0.0, 0.0, 0.0, 1.0,
        )
    }

    /// `extractRotation(m)`: the rotation part of `m` (its columns scaled to unit length), no translation.
    pub fn extract_rotation(mat: &Matrix4) -> Self {
        let me = &mat.elements;
        let scale_x = 1.0 / Vector3::from_matrix_column(mat, 0).length();
        let scale_y = 1.0 / Vector3::from_matrix_column(mat, 1).length();
        let scale_z = 1.0 / Vector3::from_matrix_column(mat, 2).length();
        let mut te = [0.0; 16];
        te[0] = me[0] * scale_x;
        te[1] = me[1] * scale_x;
        te[2] = me[2] * scale_x;
        te[3] = 0.0;
        te[4] = me[4] * scale_y;
        te[5] = me[5] * scale_y;
        te[6] = me[6] * scale_y;
        te[7] = 0.0;
        te[8] = me[8] * scale_z;
        te[9] = me[9] * scale_z;
        te[10] = me[10] * scale_z;
        te[11] = 0.0;
        te[12] = 0.0;
        te[13] = 0.0;
        te[14] = 0.0;
        te[15] = 1.0;
        Matrix4 { elements: te }
    }

    /// `makeRotationFromEuler(euler)`.
    pub fn make_rotation_from_euler(euler: Euler) -> Self {
        let mut te = [0.0; 16];
        let (x, y, z) = (euler.x, euler.y, euler.z);
        let (a, b) = (m::cos(x), m::sin(x));
        let (c, d) = (m::cos(y), m::sin(y));
        let (e, f) = (m::cos(z), m::sin(z));
        match euler.order {
            Order::XYZ => {
                let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
                te[0] = c * e;
                te[4] = -c * f;
                te[8] = d;
                te[1] = af + be * d;
                te[5] = ae - bf * d;
                te[9] = -b * c;
                te[2] = bf - ae * d;
                te[6] = be + af * d;
                te[10] = a * c;
            }
            Order::YXZ => {
                let (ce, cf, de, df) = (c * e, c * f, d * e, d * f);
                te[0] = ce + df * b;
                te[4] = de * b - cf;
                te[8] = a * d;
                te[1] = a * f;
                te[5] = a * e;
                te[9] = -b;
                te[2] = cf * b - de;
                te[6] = df + ce * b;
                te[10] = a * c;
            }
            Order::ZXY => {
                let (ce, cf, de, df) = (c * e, c * f, d * e, d * f);
                te[0] = ce - df * b;
                te[4] = -a * f;
                te[8] = de + cf * b;
                te[1] = cf + de * b;
                te[5] = a * e;
                te[9] = df - ce * b;
                te[2] = -a * d;
                te[6] = b;
                te[10] = a * c;
            }
            Order::ZYX => {
                let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
                te[0] = c * e;
                te[4] = be * d - af;
                te[8] = ae * d + bf;
                te[1] = c * f;
                te[5] = bf * d + ae;
                te[9] = af * d - be;
                te[2] = -d;
                te[6] = b * c;
                te[10] = a * c;
            }
            Order::YZX => {
                let (ac, ad, bc, bd) = (a * c, a * d, b * c, b * d);
                te[0] = c * e;
                te[4] = bd - ac * f;
                te[8] = bc * f + ad;
                te[1] = f;
                te[5] = a * e;
                te[9] = -b * e;
                te[2] = -d * e;
                te[6] = ad * f + bc;
                te[10] = ac - bd * f;
            }
            Order::XZY => {
                let (ac, ad, bc, bd) = (a * c, a * d, b * c, b * d);
                te[0] = c * e;
                te[4] = -f;
                te[8] = d * e;
                te[1] = ac * f + bd;
                te[5] = a * e;
                te[9] = ad * f - bc;
                te[2] = bc * f - ad;
                te[6] = b * e;
                te[10] = bd * f + ac;
            }
        }
        // bottom row
        te[3] = 0.0;
        te[7] = 0.0;
        te[11] = 0.0;
        // last column
        te[12] = 0.0;
        te[13] = 0.0;
        te[14] = 0.0;
        te[15] = 1.0;
        Matrix4 { elements: te }
    }

    /// `makeRotationFromQuaternion(q)`: `compose(zero, q, one)`.
    #[inline]
    pub fn make_rotation_from_quaternion(q: Quaternion) -> Self {
        Matrix4::compose(Vector3::ZERO, q, Vector3::ONE)
    }

    /// `lookAt(eye, target, up)`: sets the rotation part of `self` so that -Z looks from `eye` towards `target`;
    /// the other elements of `self` stay.
    pub fn look_at(mut self, eye: Vector3, target: Vector3, up: Vector3) -> Self {
        let mut z = eye.sub(target);
        if z.length_sq() == 0.0 {
            // eye and target are in the same position
            z.z = 1.0;
        }
        z = z.normalize();
        let mut x = Vector3::cross_vectors(up, z);
        if x.length_sq() == 0.0 {
            // up and z are parallel
            if up.z.abs() == 1.0 {
                z.x += 0.0001;
            } else {
                z.z += 0.0001;
            }
            z = z.normalize();
            x = Vector3::cross_vectors(up, z);
        }
        x = x.normalize();
        let y = Vector3::cross_vectors(z, x);
        let te = &mut self.elements;
        te[0] = x.x;
        te[4] = y.x;
        te[8] = z.x;
        te[1] = x.y;
        te[5] = y.y;
        te[9] = z.y;
        te[2] = x.z;
        te[6] = y.z;
        te[10] = z.z;
        self
    }

    /// `multiply(m)`: `this * m`.
    #[inline]
    pub fn multiply(&self, mat: &Matrix4) -> Self {
        Matrix4::multiply_matrices(self, mat)
    }

    /// `premultiply(m)`: `m * this`.
    #[inline]
    pub fn premultiply(&self, mat: &Matrix4) -> Self {
        Matrix4::multiply_matrices(mat, self)
    }

    /// `multiplyMatrices(a, b)`.
    pub fn multiply_matrices(a: &Matrix4, b: &Matrix4) -> Self {
        let (ae, be) = (&a.elements, &b.elements);
        let mut te = [0.0; 16];
        let (a11, a12, a13, a14) = (ae[0], ae[4], ae[8], ae[12]);
        let (a21, a22, a23, a24) = (ae[1], ae[5], ae[9], ae[13]);
        let (a31, a32, a33, a34) = (ae[2], ae[6], ae[10], ae[14]);
        let (a41, a42, a43, a44) = (ae[3], ae[7], ae[11], ae[15]);
        let (b11, b12, b13, b14) = (be[0], be[4], be[8], be[12]);
        let (b21, b22, b23, b24) = (be[1], be[5], be[9], be[13]);
        let (b31, b32, b33, b34) = (be[2], be[6], be[10], be[14]);
        let (b41, b42, b43, b44) = (be[3], be[7], be[11], be[15]);
        te[0] = a11 * b11 + a12 * b21 + a13 * b31 + a14 * b41;
        te[4] = a11 * b12 + a12 * b22 + a13 * b32 + a14 * b42;
        te[8] = a11 * b13 + a12 * b23 + a13 * b33 + a14 * b43;
        te[12] = a11 * b14 + a12 * b24 + a13 * b34 + a14 * b44;
        te[1] = a21 * b11 + a22 * b21 + a23 * b31 + a24 * b41;
        te[5] = a21 * b12 + a22 * b22 + a23 * b32 + a24 * b42;
        te[9] = a21 * b13 + a22 * b23 + a23 * b33 + a24 * b43;
        te[13] = a21 * b14 + a22 * b24 + a23 * b34 + a24 * b44;
        te[2] = a31 * b11 + a32 * b21 + a33 * b31 + a34 * b41;
        te[6] = a31 * b12 + a32 * b22 + a33 * b32 + a34 * b42;
        te[10] = a31 * b13 + a32 * b23 + a33 * b33 + a34 * b43;
        te[14] = a31 * b14 + a32 * b24 + a33 * b34 + a34 * b44;
        te[3] = a41 * b11 + a42 * b21 + a43 * b31 + a44 * b41;
        te[7] = a41 * b12 + a42 * b22 + a43 * b32 + a44 * b42;
        te[11] = a41 * b13 + a42 * b23 + a43 * b33 + a44 * b43;
        te[15] = a41 * b14 + a42 * b24 + a43 * b34 + a44 * b44;
        Matrix4 { elements: te }
    }

    /// `multiplyScalar(s)`: every element.
    #[inline]
    pub fn multiply_scalar(mut self, s: f64) -> Self {
        for v in &mut self.elements {
            *v *= s;
        }
        self
    }

    /// `determinant()`.
    pub fn determinant(&self) -> f64 {
        let t = &self.elements;
        let (e, n, i, r) = (t[0], t[4], t[8], t[12]);
        let (s, a, o, l) = (t[1], t[5], t[9], t[13]);
        let (c, h, u, d) = (t[2], t[6], t[10], t[14]);
        t[3] * (r * o * h - i * l * h - r * a * u + n * l * u + i * a * d - n * o * d)
            + t[7] * (e * o * d - e * l * u + r * s * u - i * s * d + i * l * c - r * o * c)
            + t[11] * (e * l * h - e * a * d - r * s * h + n * s * d + r * a * c - n * l * c)
            + t[15] * (-i * a * c - e * o * h + e * a * u + i * s * h - n * s * u + n * o * c)
    }

    /// `transpose()`.
    #[inline]
    pub fn transpose(mut self) -> Self {
        let te = &mut self.elements;
        te.swap(1, 4);
        te.swap(2, 8);
        te.swap(6, 9);
        te.swap(3, 12);
        te.swap(7, 13);
        te.swap(11, 14);
        self
    }

    /// `setPosition(v)`: the translation column; the rest of `self` stays.
    #[inline]
    pub fn set_position(mut self, v: Vector3) -> Self {
        self.elements[12] = v.x;
        self.elements[13] = v.y;
        self.elements[14] = v.z;
        self
    }

    /// `invert()`: the inverse, or all zeros when the determinant is 0.
    pub fn invert(&self) -> Self {
        let t = &self.elements;
        let (e, n, i, r) = (t[0], t[1], t[2], t[3]);
        let (s, a, o, l) = (t[4], t[5], t[6], t[7]);
        let (c, h, u, d) = (t[8], t[9], t[10], t[11]);
        let (p, m, f, g) = (t[12], t[13], t[14], t[15]);
        let v = h * f * l - m * u * l + m * o * d - a * f * d - h * o * g + a * u * g;
        let w = p * u * l - c * f * l - p * o * d + s * f * d + c * o * g - s * u * g;
        let x = c * m * l - p * h * l + p * a * d - s * m * d - c * a * g + s * h * g;
        let y = p * h * o - c * m * o - p * a * u + s * m * u + c * a * f - s * h * f;
        let det = e * v + n * w + i * x + r * y;
        if det == 0.0 {
            return Matrix4 { elements: [0.0; 16] };
        }
        let inv = 1.0 / det;
        let mut te = [0.0; 16];
        te[0] = v * inv;
        te[1] = (m * u * r - h * f * r - m * i * d + n * f * d + h * i * g - n * u * g) * inv;
        te[2] = (a * f * r - m * o * r + m * i * l - n * f * l - a * i * g + n * o * g) * inv;
        te[3] = (h * o * r - a * u * r - h * i * l + n * u * l + a * i * d - n * o * d) * inv;
        te[4] = w * inv;
        te[5] = (c * f * r - p * u * r + p * i * d - e * f * d - c * i * g + e * u * g) * inv;
        te[6] = (p * o * r - s * f * r - p * i * l + e * f * l + s * i * g - e * o * g) * inv;
        te[7] = (s * u * r - c * o * r + c * i * l - e * u * l - s * i * d + e * o * d) * inv;
        te[8] = x * inv;
        te[9] = (p * h * r - c * m * r - p * n * d + e * m * d + c * n * g - e * h * g) * inv;
        te[10] = (s * m * r - p * a * r + p * n * l - e * m * l - s * n * g + e * a * g) * inv;
        te[11] = (c * a * r - s * h * r - c * n * l + e * h * l + s * n * d - e * a * d) * inv;
        te[12] = y * inv;
        te[13] = (c * m * i - p * h * i + p * n * u - e * m * u - c * n * f + e * h * f) * inv;
        te[14] = (p * a * i - s * m * i - p * n * o + e * m * o + s * n * f - e * a * f) * inv;
        te[15] = (s * h * i - c * a * i + c * n * o - e * h * o - s * n * u + e * a * u) * inv;
        Matrix4 { elements: te }
    }

    /// `scale(v)`: the columns scaled by v.x, v.y, v.z.
    #[inline]
    pub fn scale(mut self, v: Vector3) -> Self {
        let te = &mut self.elements;
        let (x, y, z) = (v.x, v.y, v.z);
        te[0] *= x;
        te[4] *= y;
        te[8] *= z;
        te[1] *= x;
        te[5] *= y;
        te[9] *= z;
        te[2] *= x;
        te[6] *= y;
        te[10] *= z;
        te[3] *= x;
        te[7] *= y;
        te[11] *= z;
        self
    }

    /// `getMaxScaleOnAxis()`.
    #[inline]
    pub fn get_max_scale_on_axis(&self) -> f64 {
        let te = &self.elements;
        let scale_x_sq = te[0] * te[0] + te[1] * te[1] + te[2] * te[2];
        let scale_y_sq = te[4] * te[4] + te[5] * te[5] + te[6] * te[6];
        let scale_z_sq = te[8] * te[8] + te[9] * te[9] + te[10] * te[10];
        m::max(m::max(scale_x_sq, scale_y_sq), scale_z_sq).sqrt()
    }

    /// `makeTranslation(x, y, z)`.
    #[rustfmt::skip]
    #[inline]
    pub const fn make_translation(x: f64, y: f64, z: f64) -> Self {
        Matrix4::set(
            1.0, 0.0, 0.0, x,
            0.0, 1.0, 0.0, y,
            0.0, 0.0, 1.0, z,
            0.0, 0.0, 0.0, 1.0,
        )
    }

    /// `makeRotationX(theta)`.
    #[rustfmt::skip]
    #[inline]
    pub fn make_rotation_x(theta: f64) -> Self {
        let (c, s) = (m::cos(theta), m::sin(theta));
        Matrix4::set(
            1.0, 0.0, 0.0, 0.0,
            0.0, c, -s, 0.0,
            0.0, s, c, 0.0,
            0.0, 0.0, 0.0, 1.0,
        )
    }

    /// `makeRotationY(theta)`.
    #[rustfmt::skip]
    #[inline]
    pub fn make_rotation_y(theta: f64) -> Self {
        let (c, s) = (m::cos(theta), m::sin(theta));
        Matrix4::set(
            c, 0.0, s, 0.0,
            0.0, 1.0, 0.0, 0.0,
            -s, 0.0, c, 0.0,
            0.0, 0.0, 0.0, 1.0,
        )
    }

    /// `makeRotationZ(theta)`.
    #[rustfmt::skip]
    #[inline]
    pub fn make_rotation_z(theta: f64) -> Self {
        let (c, s) = (m::cos(theta), m::sin(theta));
        Matrix4::set(
            c, -s, 0.0, 0.0,
            s, c, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        )
    }

    /// `makeRotationAxis(axis, angle)`: the axis is assumed normalised.
    #[rustfmt::skip]
    pub fn make_rotation_axis(axis: Vector3, angle: f64) -> Self {
        let c = m::cos(angle);
        let s = m::sin(angle);
        let t = 1.0 - c;
        let (x, y, z) = (axis.x, axis.y, axis.z);
        let (tx, ty) = (t * x, t * y);
        Matrix4::set(
            tx * x + c, tx * y - s * z, tx * z + s * y, 0.0,
            tx * y + s * z, ty * y + c, ty * z - s * x, 0.0,
            tx * z - s * y, ty * z + s * x, t * z * z + c, 0.0,
            0.0, 0.0, 0.0, 1.0,
        )
    }

    /// `makeScale(x, y, z)`.
    #[rustfmt::skip]
    #[inline]
    pub const fn make_scale(x: f64, y: f64, z: f64) -> Self {
        Matrix4::set(
            x, 0.0, 0.0, 0.0,
            0.0, y, 0.0, 0.0,
            0.0, 0.0, z, 0.0,
            0.0, 0.0, 0.0, 1.0,
        )
    }

    /// `makeShear(xy, xz, yx, yz, zx, zy)`.
    #[rustfmt::skip]
    #[inline]
    pub const fn make_shear(xy: f64, xz: f64, yx: f64, yz: f64, zx: f64, zy: f64) -> Self {
        Matrix4::set(
            1.0, yx, zx, 0.0,
            xy, 1.0, zy, 0.0,
            xz, yz, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        )
    }

    /// `compose(position, quaternion, scale)`.
    pub fn compose(position: Vector3, quaternion: Quaternion, scale: Vector3) -> Self {
        let mut te = [0.0; 16];
        let (x, y, z, w) = (quaternion.x, quaternion.y, quaternion.z, quaternion.w);
        let (x2, y2, z2) = (x + x, y + y, z + z);
        let (xx, xy, xz) = (x * x2, x * y2, x * z2);
        let (yy, yz, zz) = (y * y2, y * z2, z * z2);
        let (wx, wy, wz) = (w * x2, w * y2, w * z2);
        let (sx, sy, sz) = (scale.x, scale.y, scale.z);
        te[0] = (1.0 - (yy + zz)) * sx;
        te[1] = (xy + wz) * sx;
        te[2] = (xz - wy) * sx;
        te[3] = 0.0;
        te[4] = (xy - wz) * sy;
        te[5] = (1.0 - (xx + zz)) * sy;
        te[6] = (yz + wx) * sy;
        te[7] = 0.0;
        te[8] = (xz + wy) * sz;
        te[9] = (yz - wx) * sz;
        te[10] = (1.0 - (xx + yy)) * sz;
        te[11] = 0.0;
        te[12] = position.x;
        te[13] = position.y;
        te[14] = position.z;
        te[15] = 1.0;
        Matrix4 { elements: te }
    }

    /// `decompose(position, quaternion, scale)`: the three parts of a transform matrix.
    pub fn decompose(&self) -> (Vector3, Quaternion, Vector3) {
        let te = &self.elements;
        let mut sx = Vector3::new(te[0], te[1], te[2]).length();
        let sy = Vector3::new(te[4], te[5], te[6]).length();
        let sz = Vector3::new(te[8], te[9], te[10]).length();
        // if the determinant is negative, one scale has to be negated
        let det = self.determinant();
        if det < 0.0 {
            sx = -sx;
        }
        let position = Vector3::new(te[12], te[13], te[14]);
        // scale the rotation part
        let mut m1 = *self;
        let inv_sx = 1.0 / sx;
        let inv_sy = 1.0 / sy;
        let inv_sz = 1.0 / sz;
        m1.elements[0] *= inv_sx;
        m1.elements[1] *= inv_sx;
        m1.elements[2] *= inv_sx;
        m1.elements[4] *= inv_sy;
        m1.elements[5] *= inv_sy;
        m1.elements[6] *= inv_sy;
        m1.elements[8] *= inv_sz;
        m1.elements[9] *= inv_sz;
        m1.elements[10] *= inv_sz;
        let quaternion = Quaternion::from_rotation_matrix(&m1);
        (position, quaternion, Vector3::new(sx, sy, sz))
    }

    /// `makePerspective(left, right, top, bottom, near, far)` in three's default (WebGL) clip space, z in [-1, 1].
    pub fn make_perspective(left: f64, right: f64, top: f64, bottom: f64, near: f64, far: f64) -> Self {
        let mut te = [0.0; 16];
        let x = 2.0 * near / (right - left);
        let y = 2.0 * near / (top - bottom);
        let a = (right + left) / (right - left);
        let b = (top + bottom) / (top - bottom);
        let c = -(far + near) / (far - near);
        let d = -2.0 * far * near / (far - near);
        te[0] = x;
        te[4] = 0.0;
        te[8] = a;
        te[12] = 0.0;
        te[1] = 0.0;
        te[5] = y;
        te[9] = b;
        te[13] = 0.0;
        te[2] = 0.0;
        te[6] = 0.0;
        te[10] = c;
        te[14] = d;
        te[3] = 0.0;
        te[7] = 0.0;
        te[11] = -1.0;
        te[15] = 0.0;
        Matrix4 { elements: te }
    }

    /// `makeOrthographic(left, right, top, bottom, near, far)` in three's default (WebGL) clip space.
    pub fn make_orthographic(left: f64, right: f64, top: f64, bottom: f64, near: f64, far: f64) -> Self {
        let mut te = [0.0; 16];
        let w = 1.0 / (right - left);
        let h = 1.0 / (top - bottom);
        let p = 1.0 / (far - near);
        let x = (right + left) * w;
        let y = (top + bottom) * h;
        let z = (far + near) * p;
        let z_inv = -2.0 * p;
        te[0] = 2.0 * w;
        te[4] = 0.0;
        te[8] = 0.0;
        te[12] = -x;
        te[1] = 0.0;
        te[5] = 2.0 * h;
        te[9] = 0.0;
        te[13] = -y;
        te[2] = 0.0;
        te[6] = 0.0;
        te[10] = z_inv;
        te[14] = -z;
        te[3] = 0.0;
        te[7] = 0.0;
        te[11] = 0.0;
        te[15] = 1.0;
        Matrix4 { elements: te }
    }

    /// `toArray()`: 16 numbers by columns.
    #[inline]
    pub fn to_array(&self) -> [f64; 16] {
        self.elements
    }
}

// ------------------------------------------------------------------------------------------------ Matrix3

/// `THREE.Matrix3`. The default is the identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix3 {
    pub elements: [f64; 9],
}

impl Default for Matrix3 {
    fn default() -> Self {
        Matrix3::IDENTITY
    }
}

impl Matrix3 {
    pub const IDENTITY: Matrix3 = Matrix3 { elements: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };

    /// `set(n11, n12, ..., n33)`: arguments by rows, stored by columns.
    #[allow(clippy::too_many_arguments)]
    #[rustfmt::skip]
    #[inline]
    pub const fn set(
        n11: f64, n12: f64, n13: f64,
        n21: f64, n22: f64, n23: f64,
        n31: f64, n32: f64, n33: f64,
    ) -> Self {
        Matrix3 { elements: [n11, n21, n31, n12, n22, n32, n13, n23, n33] }
    }

    #[inline]
    pub fn from_array(array: &[f64], offset: usize) -> Self {
        let mut elements = [0.0; 9];
        elements.copy_from_slice(&array[offset..offset + 9]);
        Matrix3 { elements }
    }

    /// `setFromMatrix4(m)`: the upper 3 x 3.
    #[rustfmt::skip]
    #[inline]
    pub fn from_matrix4(mat: &Matrix4) -> Self {
        let me = &mat.elements;
        Matrix3::set(
            me[0], me[4], me[8],
            me[1], me[5], me[9],
            me[2], me[6], me[10],
        )
    }

    /// `multiply(m)`: `this * m`.
    #[inline]
    pub fn multiply(&self, mat: &Matrix3) -> Self {
        Matrix3::multiply_matrices(self, mat)
    }

    /// `premultiply(m)`: `m * this`.
    #[inline]
    pub fn premultiply(&self, mat: &Matrix3) -> Self {
        Matrix3::multiply_matrices(mat, self)
    }

    /// `multiplyMatrices(a, b)`.
    pub fn multiply_matrices(a: &Matrix3, b: &Matrix3) -> Self {
        let (ae, be) = (&a.elements, &b.elements);
        let mut te = [0.0; 9];
        let (a11, a12, a13) = (ae[0], ae[3], ae[6]);
        let (a21, a22, a23) = (ae[1], ae[4], ae[7]);
        let (a31, a32, a33) = (ae[2], ae[5], ae[8]);
        let (b11, b12, b13) = (be[0], be[3], be[6]);
        let (b21, b22, b23) = (be[1], be[4], be[7]);
        let (b31, b32, b33) = (be[2], be[5], be[8]);
        te[0] = a11 * b11 + a12 * b21 + a13 * b31;
        te[3] = a11 * b12 + a12 * b22 + a13 * b32;
        te[6] = a11 * b13 + a12 * b23 + a13 * b33;
        te[1] = a21 * b11 + a22 * b21 + a23 * b31;
        te[4] = a21 * b12 + a22 * b22 + a23 * b32;
        te[7] = a21 * b13 + a22 * b23 + a23 * b33;
        te[2] = a31 * b11 + a32 * b21 + a33 * b31;
        te[5] = a31 * b12 + a32 * b22 + a33 * b32;
        te[8] = a31 * b13 + a32 * b23 + a33 * b33;
        Matrix3 { elements: te }
    }

    #[inline]
    pub fn multiply_scalar(mut self, s: f64) -> Self {
        for v in &mut self.elements {
            *v *= s;
        }
        self
    }

    /// `determinant()`.
    #[inline]
    pub fn determinant(&self) -> f64 {
        let te = &self.elements;
        let (a, b, c) = (te[0], te[1], te[2]);
        let (d, e, f) = (te[3], te[4], te[5]);
        let (g, h, i) = (te[6], te[7], te[8]);
        a * e * i - a * f * h - b * d * i + b * f * g + c * d * h - c * e * g
    }

    /// `invert()`: the inverse, or all zeros when the determinant is 0.
    pub fn invert(&self) -> Self {
        let t = &self.elements;
        let (e, n, i) = (t[0], t[1], t[2]);
        let (r, s, a) = (t[3], t[4], t[5]);
        let (o, l, c) = (t[6], t[7], t[8]);
        let h = c * s - a * l;
        let u = a * o - c * r;
        let d = l * r - s * o;
        let det = e * h + n * u + i * d;
        if det == 0.0 {
            return Matrix3 { elements: [0.0; 9] };
        }
        let inv = 1.0 / det;
        let mut te = [0.0; 9];
        te[0] = h * inv;
        te[1] = (i * l - c * n) * inv;
        te[2] = (a * n - i * s) * inv;
        te[3] = u * inv;
        te[4] = (c * e - i * o) * inv;
        te[5] = (i * r - a * e) * inv;
        te[6] = d * inv;
        te[7] = (n * o - l * e) * inv;
        te[8] = (s * e - n * r) * inv;
        Matrix3 { elements: te }
    }

    /// `transpose()`.
    #[inline]
    pub fn transpose(mut self) -> Self {
        let te = &mut self.elements;
        te.swap(1, 3);
        te.swap(2, 6);
        te.swap(5, 7);
        self
    }

    /// `getNormalMatrix(matrix4)`: the inverse transpose of the upper 3 x 3.
    #[inline]
    pub fn get_normal_matrix(mat: &Matrix4) -> Self {
        Matrix3::from_matrix4(mat).invert().transpose()
    }

    #[inline]
    pub fn to_array(&self) -> [f64; 9] {
        self.elements
    }
}
