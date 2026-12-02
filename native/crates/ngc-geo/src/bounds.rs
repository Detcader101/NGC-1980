//! `THREE.Box3` and `THREE.Sphere` (r170), as far as the geometry layer needs them, and `Triangle.getNormal`.

use crate::BufferAttribute;
use ngc_core::three::{Matrix4, Vector3};

/// `THREE.Box3`. The default is empty (`min` = +Infinity, `max` = -Infinity).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    pub min: Vector3,
    pub max: Vector3,
}

impl Default for Box3 {
    fn default() -> Self {
        Box3::EMPTY
    }
}

impl Box3 {
    pub const EMPTY: Box3 = Box3 {
        min: Vector3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY),
        max: Vector3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
    };

    pub const fn new(min: Vector3, max: Vector3) -> Self {
        Box3 { min, max }
    }

    /// `setFromBufferAttribute(attribute)`.
    pub fn from_buffer_attribute(a: &BufferAttribute) -> Self {
        let mut b = Box3::EMPTY;
        for i in 0..a.count() {
            b = b.expand_by_point(a.vec3(i));
        }
        b
    }

    /// `setFromPoints(points)`.
    pub fn from_points(points: &[Vector3]) -> Self {
        let mut b = Box3::EMPTY;
        for &p in points {
            b = b.expand_by_point(p);
        }
        b
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.max.x < self.min.x || self.max.y < self.min.y || self.max.z < self.min.z
    }

    /// `getCenter(target)`.
    pub fn get_center(&self) -> Vector3 {
        if self.is_empty() { Vector3::ZERO } else { self.min.add(self.max).multiply_scalar(0.5) }
    }

    /// `getSize(target)`.
    pub fn get_size(&self) -> Vector3 {
        if self.is_empty() { Vector3::ZERO } else { self.max.sub(self.min) }
    }

    /// `expandByPoint(point)`.
    #[inline]
    pub fn expand_by_point(mut self, p: Vector3) -> Self {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
        self
    }

    /// `union(box)`.
    pub fn union(mut self, b: &Box3) -> Self {
        self.min = self.min.min(b.min);
        self.max = self.max.max(b.max);
        self
    }

    /// `containsPoint(point)`.
    pub fn contains_point(&self, p: Vector3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.y >= self.min.y
            && p.y <= self.max.y
            && p.z >= self.min.z
            && p.z <= self.max.z
    }

    /// `applyMatrix4(matrix)`: the box around the eight transformed corners (an empty box stays as it is).
    pub fn apply_matrix4(self, mat: &Matrix4) -> Self {
        if self.is_empty() {
            return self;
        }
        let (a, b) = (self.min, self.max);
        Box3::from_points(&[
            Vector3::new(a.x, a.y, a.z).apply_matrix4(mat),
            Vector3::new(a.x, a.y, b.z).apply_matrix4(mat),
            Vector3::new(a.x, b.y, a.z).apply_matrix4(mat),
            Vector3::new(a.x, b.y, b.z).apply_matrix4(mat),
            Vector3::new(b.x, a.y, a.z).apply_matrix4(mat),
            Vector3::new(b.x, a.y, b.z).apply_matrix4(mat),
            Vector3::new(b.x, b.y, a.z).apply_matrix4(mat),
            Vector3::new(b.x, b.y, b.z).apply_matrix4(mat),
        ])
    }

    /// `getBoundingSphere(target)`.
    pub fn get_bounding_sphere(&self) -> Sphere {
        if self.is_empty() {
            Sphere::EMPTY
        } else {
            Sphere { center: self.get_center(), radius: 0.5 * self.get_size().length() }
        }
    }
}

/// `THREE.Sphere`. The default is `center` (0, 0, 0), `radius` -1 (empty).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub center: Vector3,
    pub radius: f64,
}

impl Default for Sphere {
    fn default() -> Self {
        Sphere::EMPTY
    }
}

impl Sphere {
    /// `makeEmpty()`: centre at the origin, radius -1.
    pub const EMPTY: Sphere = Sphere { center: Vector3::ZERO, radius: -1.0 };

    pub const fn new(center: Vector3, radius: f64) -> Self {
        Sphere { center, radius }
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.radius < 0.0
    }

    /// `applyMatrix4(matrix)`.
    pub fn apply_matrix4(self, mat: &Matrix4) -> Self {
        Sphere { center: self.center.apply_matrix4(mat), radius: self.radius * mat.get_max_scale_on_axis() }
    }
}

/// `Triangle.getNormal(a, b, c, target)`: `(c - b) x (a - b)`, normalised; zero for a degenerate triangle.
pub fn triangle_normal(a: Vector3, b: Vector3, c: Vector3) -> Vector3 {
    let t = c.sub(b);
    let u = a.sub(b);
    let t = t.cross(u);
    let r = t.length_sq();
    if r > 0.0 { t.multiply_scalar(1.0 / r.sqrt()) } else { Vector3::ZERO }
}
