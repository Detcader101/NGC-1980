//! `THREE.Object3D` (r170) as a transform tree: the part of three's scene graph that simulation code computes with
//! (rigs, turrets, rotor hubs, seats). No geometry, materials or rendering.
//!
//! three's objects point at each other; here they live in a [`Graph`] and are named by [`ObjId`]. What only touches
//! one object is a method on [`Object3D`] (`g[id].rotate_x(a)`); what walks parents or children is a method on the
//! graph (`g.update_matrix_world(id, false)`, `g.get_world_position(id)`).
//!
//! Kept exactly as three does it, because results depend on it:
//! - `rotation` (Euler) and `quaternion` are one orientation kept in step: writing either rewrites the other
//!   ([`Object3D::set_rotation`], [`Object3D::set_quaternion`]). Reading `rotation` after a quaternion write gives the
//!   angles three derives from the quaternion, not the ones last written.
//! - `matrix` and `matrix_world` are caches. They change only in the calls that change them in three
//!   (`update_matrix`, `update_matrix_world`, `update_world_matrix` and what calls those); code that reads a stale
//!   `matrix_world` in the JS reads the same stale one here.
//!
//! One corner is not reproduced: three's `Quaternion.slerp` skips its change notification on two of its early exits,
//! which can leave `rotation` a last bit away from `quaternion` on an object. Here `rotation` always follows.

use super::{Euler, Matrix4, Order, Quaternion, Vector3};
use std::ops::{Index, IndexMut};

/// Names one object of a [`Graph`]. Ids are handed out in creation order, starting at 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjId(pub u32);

/// One `THREE.Object3D`: a local transform, its cached matrices and its place in the tree.
#[derive(Clone, Debug)]
pub struct Object3D {
    pub name: String,
    parent: Option<ObjId>,
    children: Vec<ObjId>,
    /// `up`, used by `lookAt`. Default +Y.
    pub up: Vector3,
    pub position: Vector3,
    rotation: Euler,
    quaternion: Quaternion,
    pub scale: Vector3,
    /// The local matrix, as of the last `update_matrix`.
    pub matrix: Matrix4,
    /// The world matrix, as of the last world update that reached this object.
    pub matrix_world: Matrix4,
    pub matrix_auto_update: bool,
    pub matrix_world_auto_update: bool,
    pub matrix_world_needs_update: bool,
    pub visible: bool,
    /// three turns cameras and lights the other way round in `lookAt` (they look down -Z).
    pub is_camera_or_light: bool,
}

impl Default for Object3D {
    fn default() -> Self {
        Object3D {
            name: String::new(),
            parent: None,
            children: Vec::new(),
            up: Vector3::Y,
            position: Vector3::ZERO,
            rotation: Euler::default(),
            quaternion: Quaternion::IDENTITY,
            scale: Vector3::ONE,
            matrix: Matrix4::IDENTITY,
            matrix_world: Matrix4::IDENTITY,
            matrix_auto_update: true,
            matrix_world_auto_update: true,
            matrix_world_needs_update: false,
            visible: true,
            is_camera_or_light: false,
        }
    }
}

impl Object3D {
    #[inline]
    pub fn parent(&self) -> Option<ObjId> {
        self.parent
    }

    #[inline]
    pub fn children(&self) -> &[ObjId] {
        &self.children
    }

    /// `object.rotation` (read).
    #[inline]
    pub fn rotation(&self) -> Euler {
        self.rotation
    }

    /// `object.quaternion` (read).
    #[inline]
    pub fn quaternion(&self) -> Quaternion {
        self.quaternion
    }

    /// Any write to `object.rotation` (`rotation.set(..)`, `rotation.x = ..`, `rotation.order = ..`): the quaternion
    /// is rebuilt from the angles. For a single component, read, change and write back:
    /// `let mut e = o.rotation(); e.x += d; o.set_rotation(e);`
    #[inline]
    pub fn set_rotation(&mut self, e: Euler) {
        self.rotation = e;
        self.quaternion = Quaternion::from_euler(e);
    }

    /// Any write to `object.quaternion` (`quaternion.copy(q)`, `.set(..)`, `.multiply(q)`, `.normalize()`...): the
    /// Euler angles are rederived from it, in the order the object's `rotation` has.
    #[inline]
    pub fn set_quaternion(&mut self, q: Quaternion) {
        self.quaternion = q;
        self.rotation = Euler::from_quaternion(q, self.rotation.order);
    }

    /// Puts a recorded pair of `object.rotation` and `object.quaternion` back exactly as recorded: neither is
    /// rebuilt from the other. This is for restoring a saved state (a golden's restore before a step), not a
    /// motion: three keeps the two in step through callbacks, so a state saved from the JS holds the angles and the
    /// quaternion the JS had, and converting either into the other here would differ from them in the last bits.
    /// The caller answers for the pair describing one rotation; the matrices follow at the next update, from the
    /// quaternion, as after any other write.
    #[inline]
    pub fn restore_rotation_pair(&mut self, rotation: Euler, quaternion: Quaternion) {
        self.rotation = rotation;
        self.quaternion = quaternion;
    }

    /// `applyQuaternion(q)`: `quaternion.premultiply(q)`.
    #[inline]
    pub fn apply_quaternion(&mut self, q: Quaternion) {
        self.set_quaternion(self.quaternion.premultiply(q));
    }

    /// `setRotationFromAxisAngle(axis, angle)`: the axis is assumed normalised.
    #[inline]
    pub fn set_rotation_from_axis_angle(&mut self, axis: Vector3, angle: f64) {
        self.set_quaternion(Quaternion::from_axis_angle(axis, angle));
    }

    /// `setRotationFromEuler(euler)`: through the quaternion, so `rotation` keeps its own order.
    #[inline]
    pub fn set_rotation_from_euler(&mut self, euler: Euler) {
        self.set_quaternion(Quaternion::from_euler(euler));
    }

    /// `setRotationFromMatrix(m)`: the upper 3 x 3 is assumed a pure rotation.
    #[inline]
    pub fn set_rotation_from_matrix(&mut self, m: &Matrix4) {
        self.set_quaternion(Quaternion::from_rotation_matrix(m));
    }

    /// `setRotationFromQuaternion(q)`.
    #[inline]
    pub fn set_rotation_from_quaternion(&mut self, q: Quaternion) {
        self.set_quaternion(q);
    }

    /// `rotateOnAxis(axis, angle)`: about an axis in object space (assumed normalised).
    #[inline]
    pub fn rotate_on_axis(&mut self, axis: Vector3, angle: f64) {
        let q1 = Quaternion::from_axis_angle(axis, angle);
        self.set_quaternion(self.quaternion.multiply(q1));
    }

    /// `rotateOnWorldAxis(axis, angle)`: about an axis in world space; three assumes no rotated parent.
    #[inline]
    pub fn rotate_on_world_axis(&mut self, axis: Vector3, angle: f64) {
        let q1 = Quaternion::from_axis_angle(axis, angle);
        self.set_quaternion(self.quaternion.premultiply(q1));
    }

    #[inline]
    pub fn rotate_x(&mut self, angle: f64) {
        self.rotate_on_axis(Vector3::X, angle);
    }

    #[inline]
    pub fn rotate_y(&mut self, angle: f64) {
        self.rotate_on_axis(Vector3::Y, angle);
    }

    #[inline]
    pub fn rotate_z(&mut self, angle: f64) {
        self.rotate_on_axis(Vector3::Z, angle);
    }

    /// `translateOnAxis(axis, distance)`: along an axis in object space (assumed normalised).
    #[inline]
    pub fn translate_on_axis(&mut self, axis: Vector3, distance: f64) {
        let v1 = axis.apply_quaternion(self.quaternion);
        self.position = self.position.add(v1.multiply_scalar(distance));
    }

    #[inline]
    pub fn translate_x(&mut self, distance: f64) {
        self.translate_on_axis(Vector3::X, distance);
    }

    #[inline]
    pub fn translate_y(&mut self, distance: f64) {
        self.translate_on_axis(Vector3::Y, distance);
    }

    #[inline]
    pub fn translate_z(&mut self, distance: f64) {
        self.translate_on_axis(Vector3::Z, distance);
    }

    /// `updateMatrix()`: the local matrix from position, quaternion and scale.
    #[inline]
    pub fn update_matrix(&mut self) {
        self.matrix = Matrix4::compose(self.position, self.quaternion, self.scale);
        self.matrix_world_needs_update = true;
    }

    /// `applyMatrix4(m)`: the local transform becomes `m * local`.
    pub fn apply_matrix4(&mut self, m: &Matrix4) {
        if self.matrix_auto_update {
            self.update_matrix();
        }
        self.matrix = self.matrix.premultiply(m);
        let (position, quaternion, scale) = self.matrix.decompose();
        self.position = position;
        self.set_quaternion(quaternion);
        self.scale = scale;
    }
}

/// The objects of one or more trees.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    nodes: Vec<Object3D>,
    /// `topology_generation`
    topology: u64,
}

impl Index<ObjId> for Graph {
    type Output = Object3D;
    #[inline]
    fn index(&self, id: ObjId) -> &Object3D {
        &self.nodes[id.0 as usize]
    }
}

impl IndexMut<ObjId> for Graph {
    #[inline]
    fn index_mut(&mut self, id: ObjId) -> &mut Object3D {
        &mut self.nodes[id.0 as usize]
    }
}

impl Graph {
    pub fn new() -> Self {
        Graph::default()
    }

    /// How many objects were ever created (ids run from 0 to this, exclusive).
    #[inline]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// A counter that changes whenever the trees' shape changes through this type's own calls (`insert` /
    /// `create`, `add`, `remove`, `remove_from_parent`, `clear`, `attach`) and at no other time: not for
    /// positions, rotations, scales, visibility or matrix updates, and not for a call that leaves every parent and
    /// every order of children as it was (adding an object to itself, removing what is not a child, clearing an
    /// object with no children, adding the last child of a parent to that parent again). Not part of three.js: a
    /// native aid for an importer, which need not walk a tree again while this stands still (it compares for
    /// equality: the step is of no meaning). A clone carries it. (An object's `parent` and `children` are
    /// private: nothing else can change the shape.)
    #[inline]
    pub fn topology_generation(&self) -> u64 {
        self.topology
    }

    /// Whether `child` is already the last child of `parent` (adding it again changes nothing).
    fn is_last_child(&self, parent: ObjId, child: ObjId) -> bool {
        self[child].parent == Some(parent) && self[parent].children.last() == Some(&child)
    }

    /// `new THREE.Object3D()`: a parentless object.
    pub fn create(&mut self) -> ObjId {
        self.insert(Object3D::default())
    }

    /// A parentless object with the given state (its tree links are cleared).
    pub fn insert(&mut self, mut object: Object3D) -> ObjId {
        object.parent = None;
        object.children.clear();
        let id = ObjId(self.nodes.len() as u32);
        self.nodes.push(object);
        self.topology = self.topology.wrapping_add(1);
        id
    }

    /// `parent.add(child)`: the child leaves its old parent and becomes the last child. As in three, nothing stops a
    /// cycle; adding an object to itself is refused.
    pub fn add(&mut self, parent: ObjId, child: ObjId) {
        if parent == child {
            return;
        }
        let same = self.is_last_child(parent, child);
        self.remove_from_parent_uncounted(child);
        self[child].parent = Some(parent);
        self[parent].children.push(child);
        if !same {
            self.topology = self.topology.wrapping_add(1);
        }
    }

    /// `parent.remove(child)`: nothing happens if it is not a child of `parent`.
    pub fn remove(&mut self, parent: ObjId, child: ObjId) {
        if let Some(index) = self[parent].children.iter().position(|&c| c == child) {
            self[child].parent = None;
            self[parent].children.remove(index);
            self.topology = self.topology.wrapping_add(1);
        }
    }

    /// `child.removeFromParent()`.
    pub fn remove_from_parent(&mut self, child: ObjId) {
        if let Some(parent) = self[child].parent {
            self.remove(parent, child);
        }
    }

    /// `remove_from_parent` as `add` and `attach` use it: the same change, counted by them once.
    fn remove_from_parent_uncounted(&mut self, child: ObjId) {
        if let Some(parent) = self[child].parent
            && let Some(index) = self[parent].children.iter().position(|&c| c == child)
        {
            self[child].parent = None;
            self[parent].children.remove(index);
        }
    }

    /// `parent.clear()`: removes every child.
    pub fn clear(&mut self, parent: ObjId) {
        let children = std::mem::take(&mut self[parent].children);
        if !children.is_empty() {
            self.topology = self.topology.wrapping_add(1);
        }
        for c in children {
            self[c].parent = None;
        }
    }

    /// `parent.attach(child)`: reparents while keeping the child's world transform.
    pub fn attach(&mut self, parent: ObjId, child: ObjId) {
        self.update_world_matrix(parent, true, false);
        let mut m1 = self[parent].matrix_world.invert();
        if let Some(old) = self[child].parent {
            self.update_world_matrix(old, true, false);
            m1 = m1.multiply(&self[old].matrix_world);
        }
        self[child].apply_matrix4(&m1);
        let same = self.is_last_child(parent, child);
        self.remove_from_parent_uncounted(child);
        self[child].parent = Some(parent);
        self[parent].children.push(child);
        if !same {
            self.topology = self.topology.wrapping_add(1);
        }
        self.update_world_matrix(child, false, true);
    }

    /// `updateMatrixWorld(force)`: this object and everything below it.
    pub fn update_matrix_world(&mut self, id: ObjId, mut force: bool) {
        if self[id].matrix_auto_update {
            self[id].update_matrix();
        }
        if self[id].matrix_world_needs_update || force {
            if self[id].matrix_world_auto_update {
                self[id].matrix_world = match self[id].parent {
                    None => self[id].matrix,
                    Some(p) => Matrix4::multiply_matrices(&self[p].matrix_world, &self[id].matrix),
                };
            }
            self[id].matrix_world_needs_update = false;
            force = true;
        }
        for n in 0..self[id].children.len() {
            let child = self[id].children[n];
            self.update_matrix_world(child, force);
        }
    }

    /// `updateWorldMatrix(updateParents, updateChildren)`.
    pub fn update_world_matrix(&mut self, id: ObjId, update_parents: bool, update_children: bool) {
        let parent = self[id].parent;
        if update_parents && let Some(p) = parent {
            self.update_world_matrix(p, true, false);
        }
        if self[id].matrix_auto_update {
            self[id].update_matrix();
        }
        if self[id].matrix_world_auto_update {
            self[id].matrix_world = match self[id].parent {
                None => self[id].matrix,
                Some(p) => Matrix4::multiply_matrices(&self[p].matrix_world, &self[id].matrix),
            };
        }
        if update_children {
            for n in 0..self[id].children.len() {
                let child = self[id].children[n];
                self.update_world_matrix(child, false, true);
            }
        }
    }

    /// `localToWorld(v)`.
    pub fn local_to_world(&mut self, id: ObjId, v: Vector3) -> Vector3 {
        self.update_world_matrix(id, true, false);
        v.apply_matrix4(&self[id].matrix_world)
    }

    /// `worldToLocal(v)`.
    pub fn world_to_local(&mut self, id: ObjId, v: Vector3) -> Vector3 {
        self.update_world_matrix(id, true, false);
        v.apply_matrix4(&self[id].matrix_world.invert())
    }

    /// `getWorldPosition(target)`.
    pub fn get_world_position(&mut self, id: ObjId) -> Vector3 {
        self.update_world_matrix(id, true, false);
        Vector3::from_matrix_position(&self[id].matrix_world)
    }

    /// `getWorldQuaternion(target)`.
    pub fn get_world_quaternion(&mut self, id: ObjId) -> Quaternion {
        self.update_world_matrix(id, true, false);
        self[id].matrix_world.decompose().1
    }

    /// `getWorldScale(target)`.
    pub fn get_world_scale(&mut self, id: ObjId) -> Vector3 {
        self.update_world_matrix(id, true, false);
        self[id].matrix_world.decompose().2
    }

    /// `getWorldDirection(target)`: the object's +Z in world space.
    pub fn get_world_direction(&mut self, id: ObjId) -> Vector3 {
        self.update_world_matrix(id, true, false);
        let e = &self[id].matrix_world.elements;
        Vector3::new(e[8], e[9], e[10]).normalize()
    }

    /// `lookAt(target)`: turns the object so its +Z points at a world position (its -Z for a camera or a light).
    /// As in three, parents with non-uniform scale are not supported.
    pub fn look_at(&mut self, id: ObjId, target: Vector3) {
        let parent = self[id].parent;
        self.update_world_matrix(id, true, false);
        let position = Vector3::from_matrix_position(&self[id].matrix_world);
        let up = self[id].up;
        let m1 = if self[id].is_camera_or_light {
            Matrix4::IDENTITY.look_at(position, target, up)
        } else {
            Matrix4::IDENTITY.look_at(target, position, up)
        };
        let mut q = Quaternion::from_rotation_matrix(&m1);
        // three notifies `rotation` here and again after the parent's rotation is taken out; only the last one shows
        if let Some(p) = parent {
            let m1 = Matrix4::extract_rotation(&self[p].matrix_world);
            let q1 = Quaternion::from_rotation_matrix(&m1);
            q = q.premultiply(q1.invert());
        }
        self[id].set_quaternion(q);
    }

    /// `traverse(callback)`: the object, then each child's subtree in order.
    pub fn traverse(&self, id: ObjId, f: &mut dyn FnMut(ObjId)) {
        f(id);
        for &c in &self[id].children {
            self.traverse(c, f);
        }
    }

    /// `traverseVisible(callback)`: as `traverse`, skipping invisible objects and everything below them.
    pub fn traverse_visible(&self, id: ObjId, f: &mut dyn FnMut(ObjId)) {
        if !self[id].visible {
            return;
        }
        f(id);
        for &c in &self[id].children {
            self.traverse_visible(c, f);
        }
    }

    /// `traverseAncestors(callback)`: the parent, its parent, and so on up.
    pub fn traverse_ancestors(&self, id: ObjId, f: &mut dyn FnMut(ObjId)) {
        let mut at = self[id].parent;
        while let Some(p) = at {
            f(p);
            at = self[p].parent;
        }
    }

    /// The object and everything below it, in `traverse` order.
    pub fn subtree(&self, id: ObjId) -> Vec<ObjId> {
        let mut out = Vec::new();
        self.traverse(id, &mut |o| out.push(o));
        out
    }

    /// `object.clone(recursive)`: a parentless copy; with `recursive`, of the whole subtree. New ids are handed out
    /// in `traverse` order of the copy. As in three, the copy's `rotation` is rederived from the quaternion.
    pub fn clone_object(&mut self, id: ObjId, recursive: bool) -> ObjId {
        let src = self[id].clone();
        let mut copy = Object3D {
            name: src.name,
            up: src.up,
            position: src.position,
            scale: src.scale,
            matrix: src.matrix,
            matrix_world: src.matrix_world,
            matrix_auto_update: src.matrix_auto_update,
            matrix_world_auto_update: src.matrix_world_auto_update,
            matrix_world_needs_update: src.matrix_world_needs_update,
            visible: src.visible,
            is_camera_or_light: src.is_camera_or_light,
            ..Object3D::default()
        };
        copy.set_rotation(Euler::new(0.0, 0.0, 0.0, src.rotation.order));
        copy.set_quaternion(src.quaternion);
        let new_id = self.insert(copy);
        if recursive {
            for child in src.children {
                let c = self.clone_object(child, true);
                self.add(new_id, c);
            }
        }
        new_id
    }

    /// Sets `rotation.order` alone (`object.rotation.order = 'YXZ'`): the same three angles read in a new order.
    pub fn set_rotation_order(&mut self, id: ObjId, order: Order) {
        let mut e = self[id].rotation;
        e.order = order;
        self[id].set_rotation(e);
    }
}
