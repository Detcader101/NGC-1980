//! `THREE.BufferAttribute` (r170): a typed array with an item size.
//!
//! three builds a geometry in plain JS arrays of doubles and rounds once, when the array becomes a `Float32Array`
//! (`new Float32BufferAttribute(array, n)`); every later write (`setXYZ`) rounds again, every read (`getX`) widens the
//! stored value back to a double. [`Array`] keeps the JS element type, so a value is rounded or wrapped exactly where
//! three's typed array would do it: `f32` by round-to-nearest-even (`Math.fround`), the integer types by the JS
//! `ToUint8` / `ToInt16` ... conversions (modulo, NaN to 0). `normalized` attributes scale on read and write as three's
//! `denormalize` / `normalize` helpers do.

use ngc_core::jsmath as m;
use ngc_core::three::{Matrix3, Matrix4, Vector2, Vector3, Vector4};

/// A JS typed array.
#[derive(Clone, Debug, PartialEq)]
pub enum Array {
    F32(Vec<f32>),
    F64(Vec<f64>),
    U8(Vec<u8>),
    I8(Vec<i8>),
    U16(Vec<u16>),
    I16(Vec<i16>),
    U32(Vec<u32>),
    I32(Vec<i32>),
}

impl Array {
    /// `new <Type>Array(n)`: zeros.
    pub fn zeros_like(&self, n: usize) -> Array {
        match self {
            Array::F32(_) => Array::F32(vec![0.0; n]),
            Array::F64(_) => Array::F64(vec![0.0; n]),
            Array::U8(_) => Array::U8(vec![0; n]),
            Array::I8(_) => Array::I8(vec![0; n]),
            Array::U16(_) => Array::U16(vec![0; n]),
            Array::I16(_) => Array::I16(vec![0; n]),
            Array::U32(_) => Array::U32(vec![0; n]),
            Array::I32(_) => Array::I32(vec![0; n]),
        }
    }

    /// `array.length`.
    pub fn len(&self) -> usize {
        match self {
            Array::F32(a) => a.len(),
            Array::F64(a) => a.len(),
            Array::U8(a) => a.len(),
            Array::I8(a) => a.len(),
            Array::U16(a) => a.len(),
            Array::I16(a) => a.len(),
            Array::U32(a) => a.len(),
            Array::I32(a) => a.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `array[i]` as a JS number.
    #[inline]
    pub fn get(&self, i: usize) -> f64 {
        match self {
            Array::F32(a) => a[i] as f64,
            Array::F64(a) => a[i],
            Array::U8(a) => a[i] as f64,
            Array::I8(a) => a[i] as f64,
            Array::U16(a) => a[i] as f64,
            Array::I16(a) => a[i] as f64,
            Array::U32(a) => a[i] as f64,
            Array::I32(a) => a[i] as f64,
        }
    }

    /// `array[i] = v`, with the typed array's conversion.
    #[inline]
    pub fn set(&mut self, i: usize, v: f64) {
        match self {
            Array::F32(a) => a[i] = v as f32,
            Array::F64(a) => a[i] = v,
            Array::U8(a) => a[i] = m::to_uint32(v) as u8,
            Array::I8(a) => a[i] = m::to_int32(v) as i8,
            Array::U16(a) => a[i] = m::to_uint32(v) as u16,
            Array::I16(a) => a[i] = m::to_int32(v) as i16,
            Array::U32(a) => a[i] = m::to_uint32(v),
            Array::I32(a) => a[i] = m::to_int32(v),
        }
    }

    /// The JS constructor's name (`array.constructor.name`).
    pub fn type_name(&self) -> &'static str {
        match self {
            Array::F32(_) => "Float32Array",
            Array::F64(_) => "Float64Array",
            Array::U8(_) => "Uint8Array",
            Array::I8(_) => "Int8Array",
            Array::U16(_) => "Uint16Array",
            Array::I16(_) => "Int16Array",
            Array::U32(_) => "Uint32Array",
            Array::I32(_) => "Int32Array",
        }
    }

    /// The bytes of the typed array's buffer, little-endian (what a golden hashes).
    pub fn le_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Array::F32(a) => a.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes())),
            Array::F64(a) => a.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes())),
            Array::U8(a) => out.extend_from_slice(a),
            Array::I8(a) => a.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes())),
            Array::U16(a) => a.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes())),
            Array::I16(a) => a.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes())),
            Array::U32(a) => a.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes())),
            Array::I32(a) => a.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes())),
        }
        out
    }

    /// Every element as a JS number.
    pub fn to_f64(&self) -> Vec<f64> {
        (0..self.len()).map(|i| self.get(i)).collect()
    }

    /// The `f32` elements of a `Float32Array` (panics on any other type).
    pub fn as_f32(&self) -> &[f32] {
        match self {
            Array::F32(a) => a,
            _ => panic!("not a Float32Array: {}", self.type_name()),
        }
    }

    /// `denormalize(v, array)` (three's MathUtils, used by `getX` on a normalized attribute).
    #[inline]
    fn denormalize(&self, v: f64) -> f64 {
        match self {
            Array::F32(_) => v,
            Array::U32(_) => v / 4294967295.0,
            Array::U16(_) => v / 65535.0,
            Array::U8(_) => v / 255.0,
            Array::I32(_) => m::max(v / 2147483647.0, -1.0),
            Array::I16(_) => m::max(v / 32767.0, -1.0),
            Array::I8(_) => m::max(v / 127.0, -1.0),
            Array::F64(_) => panic!("Invalid component type."),
        }
    }

    /// `normalize(v, array)` (used by `setX` on a normalized attribute).
    #[inline]
    fn normalize(&self, v: f64) -> f64 {
        match self {
            Array::F32(_) => v,
            Array::U32(_) => m::round(4294967295.0 * v),
            Array::U16(_) => m::round(65535.0 * v),
            Array::U8(_) => m::round(255.0 * v),
            Array::I32(_) => m::round(2147483647.0 * v),
            Array::I16(_) => m::round(32767.0 * v),
            Array::I8(_) => m::round(127.0 * v),
            Array::F64(_) => panic!("Invalid component type."),
        }
    }
}

/// `THREE.BufferAttribute`.
#[derive(Clone, Debug, PartialEq)]
pub struct BufferAttribute {
    pub array: Array,
    pub item_size: usize,
    pub normalized: bool,
}

impl BufferAttribute {
    pub fn new(array: Array, item_size: usize, normalized: bool) -> Self {
        BufferAttribute { array, item_size, normalized }
    }

    /// `new Float32BufferAttribute(values, itemSize)`: the JS array of doubles rounded once to `f32`.
    pub fn from_f64(values: &[f64], item_size: usize) -> Self {
        BufferAttribute::new(Array::F32(values.iter().map(|&v| v as f32).collect()), item_size, false)
    }

    /// A `Float32Array` attribute from `f32` values as they are.
    pub fn from_f32(values: Vec<f32>, item_size: usize) -> Self {
        BufferAttribute::new(Array::F32(values), item_size, false)
    }

    /// `count`: `array.length / itemSize`.
    #[inline]
    pub fn count(&self) -> usize {
        self.array.len() / self.item_size
    }

    /// The `f32` values (panics unless the array is a `Float32Array`).
    pub fn f32s(&self) -> &[f32] {
        self.array.as_f32()
    }

    #[inline]
    fn read(&self, k: usize) -> f64 {
        let v = self.array.get(k);
        if self.normalized { self.array.denormalize(v) } else { v }
    }

    #[inline]
    fn write(&mut self, k: usize, v: f64) {
        let v = if self.normalized { self.array.normalize(v) } else { v };
        self.array.set(k, v);
    }

    /// `getComponent(index, component)`.
    #[inline]
    pub fn get_component(&self, index: usize, component: usize) -> f64 {
        self.read(index * self.item_size + component)
    }

    /// `setComponent(index, component, value)`.
    #[inline]
    pub fn set_component(&mut self, index: usize, component: usize, value: f64) {
        self.write(index * self.item_size + component, value);
    }

    #[inline]
    pub fn get_x(&self, i: usize) -> f64 {
        self.read(i * self.item_size)
    }
    #[inline]
    pub fn get_y(&self, i: usize) -> f64 {
        self.read(i * self.item_size + 1)
    }
    #[inline]
    pub fn get_z(&self, i: usize) -> f64 {
        self.read(i * self.item_size + 2)
    }
    #[inline]
    pub fn get_w(&self, i: usize) -> f64 {
        self.read(i * self.item_size + 3)
    }

    #[inline]
    pub fn set_x(&mut self, i: usize, x: f64) {
        self.write(i * self.item_size, x);
    }

    /// `setXY(index, x, y)`.
    #[inline]
    pub fn set_xy(&mut self, i: usize, x: f64, y: f64) {
        let k = i * self.item_size;
        self.write(k, x);
        self.write(k + 1, y);
    }

    /// `setXYZ(index, x, y, z)`.
    #[inline]
    pub fn set_xyz(&mut self, i: usize, x: f64, y: f64, z: f64) {
        let k = i * self.item_size;
        self.write(k, x);
        self.write(k + 1, y);
        self.write(k + 2, z);
    }

    /// `setXYZW(index, x, y, z, w)`.
    #[inline]
    pub fn set_xyzw(&mut self, i: usize, x: f64, y: f64, z: f64, w: f64) {
        let k = i * self.item_size;
        self.write(k, x);
        self.write(k + 1, y);
        self.write(k + 2, z);
        self.write(k + 3, w);
    }

    /// `Vector3.fromBufferAttribute(attribute, index)`.
    #[inline]
    pub fn vec3(&self, i: usize) -> Vector3 {
        Vector3::new(self.get_x(i), self.get_y(i), self.get_z(i))
    }

    /// `Vector2.fromBufferAttribute(attribute, index)`.
    #[inline]
    pub fn vec2(&self, i: usize) -> Vector2 {
        Vector2::new(self.get_x(i), self.get_y(i))
    }

    /// `Vector4.fromBufferAttribute(attribute, index)`.
    #[inline]
    pub fn vec4(&self, i: usize) -> Vector4 {
        Vector4::new(self.get_x(i), self.get_y(i), self.get_z(i), self.get_w(i))
    }

    /// `setXYZ(i, v.x, v.y, v.z)`.
    #[inline]
    pub fn set_vec3(&mut self, i: usize, v: Vector3) {
        self.set_xyz(i, v.x, v.y, v.z);
    }

    /// `applyMatrix3(m)`: item size 2 as `Vector2`, 3 as `Vector3`, any other size untouched.
    pub fn apply_matrix3(&mut self, mat: &Matrix3) {
        if self.item_size == 2 {
            for i in 0..self.count() {
                let v = self.vec2(i).apply_matrix3(mat);
                self.set_xy(i, v.x, v.y);
            }
        } else if self.item_size == 3 {
            for i in 0..self.count() {
                let v = self.vec3(i).apply_matrix3(mat);
                self.set_vec3(i, v);
            }
        }
    }

    /// `applyMatrix4(m)`: every item as a point (`Vector3.applyMatrix4`).
    pub fn apply_matrix4(&mut self, mat: &Matrix4) {
        for i in 0..self.count() {
            let v = self.vec3(i).apply_matrix4(mat);
            self.set_vec3(i, v);
        }
    }

    /// `applyNormalMatrix(m)`.
    pub fn apply_normal_matrix(&mut self, mat: &Matrix3) {
        for i in 0..self.count() {
            let v = self.vec3(i).apply_normal_matrix(mat);
            self.set_vec3(i, v);
        }
    }

    /// `transformDirection(m)`.
    pub fn transform_direction(&mut self, mat: &Matrix4) {
        for i in 0..self.count() {
            let v = self.vec3(i).transform_direction(mat);
            self.set_vec3(i, v);
        }
    }
}
