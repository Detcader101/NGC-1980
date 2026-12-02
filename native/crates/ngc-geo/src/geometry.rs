//! `THREE.BufferGeometry` (r170): named attributes, an optional index, groups, bounds.
//!
//! Method for method from game/vendor/three.module.min.js. Attributes keep three's insertion order (a JS object's
//! string keys iterate in insertion order: `toNonIndexed` and every `for (k in attributes)` walk it), and a value is
//! rounded to the attribute's element type exactly where three writes into the typed array. Not ported: morph
//! attributes (the game's geometry code sets none), interleaved buffers, `computeTangents` (no caller in the game),
//! `toJSON`, events, ids and uuids.

use crate::attribute::{Array, BufferAttribute};
use crate::bounds::{Box3, Sphere};
use ngc_core::jsmath as m;
use ngc_core::three::{Matrix3, Matrix4, Quaternion, Vector3};

/// A draw group: `{ start, count, materialIndex }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    pub start: usize,
    pub count: usize,
    pub material_index: usize,
}

/// `THREE.BufferGeometry`.
#[derive(Clone, Debug, PartialEq)]
pub struct BufferGeometry {
    pub name: String,
    /// three's `type` (`"BoxGeometry"`, ...): set by the generators, `"BufferGeometry"` otherwise.
    pub kind: &'static str,
    /// The index, an integer attribute of item size 1 (`Uint16Array` or `Uint32Array` when set from a plain array).
    pub index: Option<BufferAttribute>,
    attributes: Vec<(String, BufferAttribute)>,
    pub groups: Vec<Group>,
    pub bounding_box: Option<Box3>,
    pub bounding_sphere: Option<Sphere>,
    /// `drawRange.start`, `drawRange.count` (`Infinity` by default).
    pub draw_range: (f64, f64),
}

impl Default for BufferGeometry {
    fn default() -> Self {
        BufferGeometry::new()
    }
}

/// `arrayNeedsUint32(array)`: any value of 65535 or more (scanned from the end, as three does).
pub fn array_needs_uint32(a: &[u32]) -> bool {
    a.iter().rev().any(|&v| v >= 65535)
}

impl BufferGeometry {
    pub fn new() -> Self {
        BufferGeometry {
            name: String::new(),
            kind: "BufferGeometry",
            index: None,
            attributes: Vec::new(),
            groups: Vec::new(),
            bounding_box: None,
            bounding_sphere: None,
            draw_range: (0.0, f64::INFINITY),
        }
    }

    // ------------------------------------------------------------------------------------------- index, attributes

    /// `setIndex(array)` with a plain array: a `Uint32BufferAttribute` when any value is 65535 or more, else `Uint16`.
    pub fn set_index(&mut self, index: Vec<u32>) {
        let arr = if array_needs_uint32(&index) {
            Array::U32(index)
        } else {
            Array::U16(index.into_iter().map(|v| v as u16).collect())
        };
        self.index = Some(BufferAttribute::new(arr, 1, false));
    }

    /// `setIndex(attribute)` with a buffer attribute (kept as it is), or `setIndex(null)`.
    pub fn set_index_attribute(&mut self, index: Option<BufferAttribute>) {
        self.index = index;
    }

    /// The index values as `u32` (whatever the array type).
    pub fn index_u32(&self) -> Option<Vec<u32>> {
        self.index.as_ref().map(|ix| (0..ix.array.len()).map(|i| ix.array.get(i) as u32).collect())
    }

    /// `getAttribute(name)`.
    pub fn attribute(&self, name: &str) -> Option<&BufferAttribute> {
        self.attributes.iter().find(|(k, _)| k == name).map(|(_, a)| a)
    }

    /// The attribute `name`, mutable.
    pub fn attribute_mut(&mut self, name: &str) -> Option<&mut BufferAttribute> {
        self.attributes.iter_mut().find(|(k, _)| k == name).map(|(_, a)| a)
    }

    /// `setAttribute(name, attribute)`: a new name goes last, an existing one keeps its place.
    pub fn set_attribute(&mut self, name: &str, attribute: BufferAttribute) {
        if let Some(slot) = self.attribute_mut(name) {
            *slot = attribute;
        } else {
            self.attributes.push((name.to_string(), attribute));
        }
    }

    /// `deleteAttribute(name)`.
    pub fn delete_attribute(&mut self, name: &str) {
        self.attributes.retain(|(k, _)| k != name);
    }

    /// `hasAttribute(name)`.
    pub fn has_attribute(&self, name: &str) -> bool {
        self.attribute(name).is_some()
    }

    /// The attributes in three's order (`Object.keys(geometry.attributes)`).
    pub fn attributes(&self) -> impl Iterator<Item = (&str, &BufferAttribute)> {
        self.attributes.iter().map(|(k, a)| (k.as_str(), a))
    }

    /// The `position` attribute (panics when there is none).
    pub fn position(&self) -> &BufferAttribute {
        self.attribute("position").expect("geometry has no position attribute")
    }

    /// `addGroup(start, count, materialIndex)`.
    pub fn add_group(&mut self, start: usize, count: usize, material_index: usize) {
        self.groups.push(Group { start, count, material_index });
    }

    /// `clearGroups()`.
    pub fn clear_groups(&mut self) {
        self.groups.clear();
    }

    /// `setDrawRange(start, count)`.
    pub fn set_draw_range(&mut self, start: f64, count: f64) {
        self.draw_range = (start, count);
    }

    // ------------------------------------------------------------------------------------------- transforms

    /// `applyMatrix4(matrix)`: positions as points, normals through the normal matrix, tangents as directions; the
    /// bounds are recomputed when they had been computed.
    pub fn apply_matrix4(&mut self, mat: &Matrix4) -> &mut Self {
        if let Some(p) = self.attribute_mut("position") {
            p.apply_matrix4(mat);
        }
        if let Some(n) = self.attribute_mut("normal") {
            let nm = Matrix3::get_normal_matrix(mat);
            n.apply_normal_matrix(&nm);
        }
        if let Some(t) = self.attribute_mut("tangent") {
            t.transform_direction(mat);
        }
        if self.bounding_box.is_some() {
            self.compute_bounding_box();
        }
        if self.bounding_sphere.is_some() {
            self.compute_bounding_sphere();
        }
        self
    }

    /// `applyQuaternion(q)`.
    pub fn apply_quaternion(&mut self, q: Quaternion) -> &mut Self {
        self.apply_matrix4(&Matrix4::make_rotation_from_quaternion(q))
    }

    /// `rotateX(angle)`.
    pub fn rotate_x(&mut self, angle: f64) -> &mut Self {
        self.apply_matrix4(&Matrix4::make_rotation_x(angle))
    }

    /// `rotateY(angle)`.
    pub fn rotate_y(&mut self, angle: f64) -> &mut Self {
        self.apply_matrix4(&Matrix4::make_rotation_y(angle))
    }

    /// `rotateZ(angle)`.
    pub fn rotate_z(&mut self, angle: f64) -> &mut Self {
        self.apply_matrix4(&Matrix4::make_rotation_z(angle))
    }

    /// `translate(x, y, z)`.
    pub fn translate(&mut self, x: f64, y: f64, z: f64) -> &mut Self {
        self.apply_matrix4(&Matrix4::make_translation(x, y, z))
    }

    /// `scale(x, y, z)`.
    pub fn scale(&mut self, x: f64, y: f64, z: f64) -> &mut Self {
        self.apply_matrix4(&Matrix4::make_scale(x, y, z))
    }

    /// `lookAt(vector)`: the rotation an `Object3D` at the origin takes to face `v` (three's module-level object).
    pub fn look_at(&mut self, v: Vector3) -> &mut Self {
        let r = Matrix4::IDENTITY.look_at(v, Vector3::ZERO, Vector3::Y);
        let q = Quaternion::from_rotation_matrix(&r);
        self.apply_matrix4(&Matrix4::compose(Vector3::ZERO, q, Vector3::ONE))
    }

    /// `center()`: translate so the bounding box's centre is at the origin.
    pub fn center(&mut self) -> &mut Self {
        self.compute_bounding_box();
        let o = self.bounding_box.unwrap().get_center().negate();
        self.translate(o.x, o.y, o.z)
    }

    /// `setFromPoints(points)`: a new `position` attribute, or the existing one overwritten point by point.
    pub fn set_from_points(&mut self, points: &[Vector3]) -> &mut Self {
        let z = |v: f64| if v == 0.0 || v.is_nan() { 0.0 } else { v }; // `p.z || 0`
        if let Some(p) = self.attribute_mut("position") {
            for i in 0..p.count() {
                let q = points[i];
                p.set_xyz(i, q.x, q.y, z(q.z));
            }
        } else {
            let mut e = Vec::with_capacity(points.len() * 3);
            for q in points {
                e.extend_from_slice(&[q.x, q.y, z(q.z)]);
            }
            self.set_attribute("position", BufferAttribute::from_f64(&e, 3));
        }
        self
    }

    // ------------------------------------------------------------------------------------------- bounds

    /// `computeBoundingBox()`.
    pub fn compute_bounding_box(&mut self) {
        self.bounding_box = Some(match self.attribute("position") {
            Some(p) => Box3::from_buffer_attribute(p),
            None => Box3::EMPTY,
        });
    }

    /// `computeBoundingSphere()`: centre of the bounding box, radius to the farthest vertex.
    pub fn compute_bounding_sphere(&mut self) {
        let mut s = self.bounding_sphere.unwrap_or(Sphere::EMPTY);
        if let Some(t) = self.attribute("position") {
            let n = Box3::from_buffer_attribute(t).get_center();
            let mut i = 0.0;
            for e in 0..t.count() {
                i = m::max(i, n.distance_to_squared(t.vec3(e)));
            }
            s = Sphere { center: n, radius: i.sqrt() };
        }
        self.bounding_sphere = Some(s);
    }

    // ------------------------------------------------------------------------------------------- normals

    /// `computeVertexNormals()`: face normals `(c - b) x (a - b)` added to each corner in triangle order, every sum
    /// stored in the normal attribute (and so rounded to its type) as it goes, normalised at the end.
    pub fn compute_vertex_normals(&mut self) {
        let Some(e) = self.attribute("position") else { return };
        let e = e.clone();
        match self.attribute_mut("normal") {
            None => {
                let count = e.count();
                self.set_attribute("normal", BufferAttribute::new(Array::F32(vec![0.0; 3 * count]), 3, false));
            }
            Some(n) => {
                for t in 0..n.count() {
                    n.set_xyz(t, 0.0, 0.0, 0.0);
                }
            }
        }
        let index = self.index.clone();
        let n = self.attribute_mut("normal").unwrap();
        if let Some(t) = index {
            let mut u = 0;
            while u < t.count() {
                let (d, p, mm) = (t.get_x(u) as usize, t.get_x(u + 1) as usize, t.get_x(u + 2) as usize);
                let (i, r, s) = (e.vec3(d), e.vec3(p), e.vec3(mm));
                let c = s.sub(r);
                let h = i.sub(r);
                let c = c.cross(h);
                let a = n.vec3(d).add(c);
                let o = n.vec3(p).add(c);
                let l = n.vec3(mm).add(c);
                n.set_vec3(d, a);
                n.set_vec3(p, o);
                n.set_vec3(mm, l);
                u += 3;
            }
        } else {
            let mut t = 0;
            while t < e.count() {
                let (i, r, s) = (e.vec3(t), e.vec3(t + 1), e.vec3(t + 2));
                let c = s.sub(r);
                let h = i.sub(r);
                let c = c.cross(h);
                n.set_vec3(t, c);
                n.set_vec3(t + 1, c);
                n.set_vec3(t + 2, c);
                t += 3;
            }
        }
        self.normalize_normals();
    }

    /// `normalizeNormals()`.
    pub fn normalize_normals(&mut self) {
        let t = self.attribute_mut("normal").expect("normalizeNormals: no normal attribute");
        for e in 0..t.count() {
            let v = t.vec3(e).normalize();
            t.set_vec3(e, v);
        }
    }

    // ------------------------------------------------------------------------------------------- copies

    /// `toNonIndexed()`: every attribute expanded through the index (same array type, same `normalized`), the
    /// groups copied; nothing else (no name, no bounds). A geometry without an index comes back as a copy (three
    /// warns and returns the geometry itself).
    pub fn to_non_indexed(&self) -> BufferGeometry {
        let Some(ix) = &self.index else { return self.clone() };
        let n: Vec<usize> = (0..ix.array.len()).map(|k| ix.array.get(k) as usize).collect();
        let mut e = BufferGeometry::new();
        for (name, t) in &self.attributes {
            let isz = t.item_size;
            let mut s = t.array.zeros_like(n.len() * isz);
            let mut o = 0;
            for &r in &n {
                for a in r * isz..r * isz + isz {
                    s.set(o, t.array.get(a));
                    o += 1;
                }
            }
            e.set_attribute(name, BufferAttribute::new(s, isz, t.normalized));
        }
        for g in &self.groups {
            e.add_group(g.start, g.count, g.material_index);
        }
        e
    }

    /// The number of vertices (`position.count`), 0 without positions.
    pub fn vertex_count(&self) -> usize {
        self.attribute("position").map_or(0, |p| p.count())
    }
}
