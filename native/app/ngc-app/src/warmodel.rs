//! One model drawn many times: the war's units of a kind share their meshes and materials.
//!
//! `model::spawn_model` makes a fresh set of meshes (and bakes the model's occlusion: 25 to 250 ms) each time it is
//! called. A war has five freighters, a dozen gunships, dozens of drones over its life: [`Proto`] turns a kind's model
//! into engine meshes and materials once (the same mapping as `spawn_model`: `mesh_of` with the baked occlusion,
//! `model_material_of`, the multi-material groups, the instanced meshes, the far levels of a THREE.LOD hidden), and
//! [`Proto::spawn`] puts up one unit's entities on those handles. The kind's model stays the one copy its animation
//! code moves: a unit is posed by running that code on it with the unit's values and [`Proto::pose`] copying what
//! changed onto that unit's entities.
//!
//! **Far away a unit is one mesh per material** ([`Proto::far`]): the kind's model as it stands when asked (the
//! caller sets its look first and names it by a key), every visible part moved into the root's frame and merged by
//! material (a THREE.LOD drawn at the level its distances give for the far range), made once per key and shared by
//! every unit of the kind that is far. A structure of 120 entities is 6 to 15 far; nothing of it moves out there (the
//! caller switches a unit to its full hierarchy, [`Proto::near`], where its moving parts can be told apart). A unit
//! that has never come near has never had its hierarchy spawned.
//!
//! What a shared model cannot do: a material value the animation changes (a lamp, a rotor disc's opacity) changes for
//! every unit of the kind at once; the war's units are posed in their objects only.

use crate::model::{LodRange, ModelMaterial, drawn, image_of, is_mesh, local, lod_range, mesh_of, model_material_of};
use bevy::asset::{RenderAssetUsages, UntypedAssetId};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexAttributeId, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_core::three::ObjId;
use ngc_geo::Model;
use std::time::Instant;

/// A part's material: the units' own, or a person's (people.rs: figures in the war's squads).
#[derive(Clone)]
enum PartMat {
    Model(Handle<ModelMaterial>),
    Person(Handle<crate::people::PersonMaterial>),
}

impl PartMat {
    fn id(&self) -> UntypedAssetId {
        match self {
            PartMat::Model(h) => h.id().untyped(),
            PartMat::Person(h) => h.id().untyped(),
        }
    }
    fn insert(&self, c: &mut EntityCommands) {
        match self {
            PartMat::Model(h) => c.insert(MeshMaterial3d(h.clone())),
            PartMat::Person(h) => c.insert(MeshMaterial3d(h.clone())),
        };
    }
}

struct Part {
    mesh: Handle<Mesh>,
    /// the same mesh kept on this side (indexed, u32), for the far merge (`Assets<Mesh>` keeps none: render world only)
    cpu: std::sync::Arc<Mesh>,
    mat: PartMat,
    place: Transform,
    shown: bool,
    range: Option<LodRange>,
}

struct Node {
    obj: ObjId,
    parent: Option<usize>,
    rest: Transform,
    visible: bool,
    /// a far level of a THREE.LOD: never shown (the nearest level only, as spawn_model draws them)
    far: bool,
    parts: Vec<Part>,
}

/// A kind's model as engine meshes and materials, made once.
pub struct Proto {
    nodes: Vec<Node>,
    /// THREE.LOD objects' levels: (node of the level, the distance it shows from)
    lods: Vec<Vec<(usize, f64)>>,
    /// the far meshes made so far, by the caller's key (one mesh and its material per material and vertex layout)
    fars: HashMap<u64, Vec<(Handle<Mesh>, PartMat)>>,
    pub meshes: usize,
    pub triangles: usize,
    /// what making it cost (ms): the occlusion bake included
    pub build_ms: f64,
    /// what the far merges cost so far (ms)
    pub far_ms: f64,
    /// The far meshes cast shadows (the sites'; not an aircraft's, a hull's or a man's: set by the caller)
    pub far_shadows: bool,
    /// triangles in the far meshes made, and in the parts they were made from
    pub far_tris: (usize, usize),
}

/// One unit's entities: its full hierarchy (near) or its far meshes.
pub struct Inst {
    pub root: Entity,
    /// one entity per object (empty while far)
    ents: Vec<Entity>,
    /// what was last written to each object (a write marks the transform changed for the engine)
    last: Vec<(Transform, bool)>,
    /// while far: the key of the far meshes shown and their entities
    far: Option<(u64, Vec<Entity>)>,
}

/// A mesh indexed with u32 (the far merge appends meshes: their indices must all be one width).
fn indexed(mut m: Mesh) -> Mesh {
    let idx: Vec<u32> = match m.indices() {
        Some(Indices::U32(_)) => return m,
        Some(Indices::U16(v)) => v.iter().map(|&i| i as u32).collect(),
        None => (0..m.count_vertices() as u32).collect(),
    };
    m.insert_indices(Indices::U32(idx));
    m
}

/// Parts smaller than this share of the far range are left out of the far meshes ([`Proto::far`]).
pub const FAR_SMALL: f32 = 0.0004;

/// A mesh's bounds' half diagonal (m).
fn radius(m: &Mesh) -> f32 {
    let Some(VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { return 0.0 };
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for v in p {
        lo = lo.min(Vec3::from_array(*v));
        hi = hi.max(Vec3::from_array(*v));
    }
    if p.is_empty() { 0.0 } else { (hi - lo).length() * 0.5 }
}

/// A part's mesh moved by `m` (positions, normals and tangents; the winding turned when `m` mirrors).
fn moved(src: &Mesh, m: Mat4) -> Mesh {
    let mut out = src.clone();
    let n3 = Mat3::from_mat4(m).inverse().transpose();
    let t3 = Mat3::from_mat4(m);
    let mirror = t3.determinant() < 0.0;
    if let Some(VertexAttributeValues::Float32x3(p)) = out.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for v in p.iter_mut() {
            *v = m.transform_point3(Vec3::from_array(*v)).to_array();
        }
    }
    if let Some(VertexAttributeValues::Float32x3(n)) = out.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        for v in n.iter_mut() {
            *v = (n3 * Vec3::from_array(*v)).normalize_or_zero().to_array();
        }
    }
    if let Some(VertexAttributeValues::Float32x4(t)) = out.attribute_mut(Mesh::ATTRIBUTE_TANGENT) {
        for v in t.iter_mut() {
            let d = (t3 * Vec3::new(v[0], v[1], v[2])).normalize_or_zero();
            *v = [d.x, d.y, d.z, if mirror { -v[3] } else { v[3] }];
        }
    }
    if mirror && let Some(Indices::U32(i)) = out.indices_mut() {
        for tri in i.as_chunks_mut::<3>().0 {
            tri.swap(1, 2);
        }
    }
    out
}

impl Proto {
    pub fn new(
        model: &Model,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<ModelMaterial>,
        images: &mut Assets<Image>,
        people: &HashMap<String, Handle<crate::people::PersonMaterial>>,
    ) -> Proto {
        let t = Instant::now();
        let mut pics: HashMap<String, Handle<Image>> = HashMap::default();
        for t in &model.textures {
            pics.insert(t.name.clone(), images.add(image_of(t)));
        }
        let baked = crate::bake::bake(model);
        let far_levels: Vec<ObjId> =
            model.lods.iter().flat_map(|(_, levels)| levels.iter().skip(1).map(|(o, _)| *o)).collect();
        let mut handles: HashMap<String, Handle<ModelMaterial>> = HashMap::default();
        let mut index: HashMap<ObjId, usize> = HashMap::default();
        let mut out = Proto {
            nodes: Vec::new(),
            lods: Vec::new(),
            fars: HashMap::default(),
            meshes: 0,
            triangles: 0,
            build_ms: 0.0,
            far_ms: 0.0,
            far_shadows: true,
            far_tris: (0, 0),
        };
        for o in model.graph.subtree(model.root) {
            let node = &model.graph[o];
            let parent = if o == model.root { None } else { node.parent().and_then(|p| index.get(&p).copied()) };
            index.insert(o, out.nodes.len());
            let mut n = Node {
                obj: o,
                parent,
                rest: local(model, o),
                visible: node.visible && !far_levels.contains(&o),
                far: far_levels.contains(&o),
                parts: Vec::new(),
            };
            if let Some(part) = model.scene.meshes.get(&o) {
                let keys = model.mesh_materials(o);
                let active = model.instance_counts.iter().find(|(i, _)| *i == o).map(|(_, n)| *n);
                let places: Vec<Transform> = match model.instances.iter().find(|(i, _)| *i == o) {
                    Some((_, mats)) => mats
                        .iter()
                        .take(active.unwrap_or(mats.len()))
                        .map(|m| Transform::from_matrix(Mat4::from_cols_array(&m.elements.map(|v| v as f32))))
                        .collect(),
                    None => vec![Transform::default()],
                };
                for (slot, key) in keys.iter().enumerate() {
                    let Some(desc) = model.material(key) else { continue };
                    // (the deck crew has its own materials, drawn by crew.rs; a person wears the material `people` holds
                    // for its key, people.rs's, or is left out)
                    let person = crate::people::owns(desc);
                    if !is_mesh(desc) || crate::crew::owns(desc) || (person && !people.contains_key(&desc.key)) {
                        continue;
                    }
                    let ranges: Vec<Option<(usize, usize)>> = if keys.len() > 1 {
                        part.geometry
                            .groups
                            .iter()
                            .filter(|g| g.material_index == slot)
                            .map(|g| Some((g.start, g.count)))
                            .collect()
                    } else {
                        vec![None]
                    };
                    for range in ranges {
                        let mesh = if person {
                            crate::people::mesh_of(&part.geometry, range)
                        } else {
                            mesh_of(&part.geometry, desc, range, baked.get(&o).map(Vec::as_slice))
                        };
                        out.meshes += 1;
                        out.triangles += mesh.indices().map_or(mesh.count_vertices() / 3, |i| i.len() / 3);
                        let mat = if person {
                            PartMat::Person(people[&desc.key].clone())
                        } else {
                            PartMat::Model(
                                handles
                                    .entry(desc.key.clone())
                                    .or_insert_with(|| materials.add(model_material_of(desc, &pics)))
                                    .clone(),
                            )
                        };
                        let cpu = std::sync::Arc::new(indexed(mesh.clone()));
                        let mesh = meshes.add(mesh);
                        let lod = lod_range(desc).filter(|_| drawn(desc));
                        for place in &places {
                            n.parts.push(Part {
                                mesh: mesh.clone(),
                                cpu: cpu.clone(),
                                mat: mat.clone(),
                                place: *place,
                                shown: drawn(desc),
                                range: lod,
                            });
                        }
                    }
                }
            }
            out.nodes.push(n);
        }
        for (_, levels) in &model.lods {
            let l: Vec<(usize, f64)> = levels.iter().filter_map(|(o, d)| Some((*index.get(o)?, *d))).collect();
            out.lods.push(l);
        }
        out.build_ms = t.elapsed().as_secs_f64() * 1e3;
        out
    }

    /// Entities in one unit (and the parts) to draw: all of them.
    pub fn entities(&self) -> usize {
        self.nodes.len() + self.nodes.iter().map(|n| n.parts.len()).sum::<usize>()
    }

    /// Entities a unit has now.
    pub fn entities_of(&self, inst: &Inst) -> usize {
        match &inst.far {
            Some((_, e)) => 1 + e.len(),
            None => 1 + self.entities(),
        }
    }

    /// One unit on the shared meshes, under a root carrying `root_bundle` (its `Transform` places it): near, its
    /// full hierarchy.
    pub fn spawn(&self, commands: &mut Commands, root_bundle: impl Bundle) -> Inst {
        let root = commands.spawn((root_bundle, Visibility::default())).id();
        let mut inst = Inst { root, ents: Vec::new(), last: Vec::new(), far: None };
        self.spawn_nodes(commands, &mut inst);
        inst
    }

    /// One unit drawn far from the start (its far meshes for `key`: see [`Proto::far`]).
    pub fn spawn_far(
        &mut self,
        commands: &mut Commands,
        root_bundle: impl Bundle,
        model: &Model,
        key: u64,
        at: f64,
        meshes: &mut Assets<Mesh>,
    ) -> Inst {
        let root = commands.spawn((root_bundle, Visibility::default())).id();
        let mut inst = Inst { root, ents: Vec::new(), last: Vec::new(), far: None };
        self.far(&mut inst, commands, model, key, at, meshes);
        inst
    }

    fn spawn_nodes(&self, commands: &mut Commands, inst: &mut Inst) {
        inst.ents.clear();
        inst.last.clear();
        for n in &self.nodes {
            let parent = n.parent.map_or(inst.root, |p| inst.ents[p]);
            let vis = if n.visible { Visibility::Inherited } else { Visibility::Hidden };
            let e = commands.spawn((n.rest, vis, ChildOf(parent))).id();
            for p in &n.parts {
                let mut c = commands.spawn((
                    Mesh3d(p.mesh.clone()),
                    p.place,
                    if p.shown { Visibility::Inherited } else { Visibility::Hidden },
                    ChildOf(e),
                ));
                p.mat.insert(&mut c);
                if let Some(r) = p.range {
                    c.insert(r);
                }
            }
            inst.ents.push(e);
            inst.last.push((n.rest, n.visible));
        }
    }

    /// The unit near: its full hierarchy (spawned now if it was far; the caller poses it from here on).
    pub fn near(&self, inst: &mut Inst, commands: &mut Commands) {
        let Some((_, ents)) = inst.far.take() else { return };
        for e in ents {
            commands.entity(e).despawn();
        }
        self.spawn_nodes(commands, inst);
    }

    /// Whether the far meshes for `key` are made (the caller sets the model's look only to make them).
    pub fn has_far(&self, key: u64) -> bool {
        self.fars.contains_key(&key)
    }

    /// The unit far: its hierarchy (if near) replaced by the far meshes for `key`, made from the model as it stands
    /// now when this key is new (each THREE.LOD at the level it shows at `at` m).
    pub fn far(
        &mut self,
        inst: &mut Inst,
        commands: &mut Commands,
        model: &Model,
        key: u64,
        at: f64,
        meshes: &mut Assets<Mesh>,
    ) {
        if inst.far.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        if let Some((_, ents)) = inst.far.take() {
            for e in ents {
                commands.entity(e).despawn();
            }
        }
        if let Some(&top) = inst.ents.first() {
            commands.entity(top).despawn();
        }
        inst.ents.clear();
        inst.last.clear();
        self.make_far(model, key, at, meshes);
        let ents = self.fars[&key]
            .iter()
            .map(|(mesh, mat)| {
                let mut c = commands.spawn((Mesh3d(mesh.clone()), Transform::default(), Visibility::Inherited));
                if !self.far_shadows {
                    c.insert(NotShadowCaster);
                }
                mat.insert(&mut c);
                c.insert(ChildOf(inst.root));
                c.id()
            })
            .collect();
        inst.far = Some((key, ents));
    }

    /// The far meshes for `key` made now from the model as it stands, if they are not yet (see [`Proto::far`]).
    pub fn make_far(&mut self, model: &Model, key: u64, at: f64, meshes: &mut Assets<Mesh>) {
        if self.fars.contains_key(&key) {
            return;
        }
        let t = Instant::now();
        let made = self.merge(model, at, meshes);
        self.fars.insert(key, made);
        self.far_ms += t.elapsed().as_secs_f64() * 1e3;
    }

    /// Every part the model shows now, in the root's frame, merged by material and vertex layout.
    ///
    /// A part smaller than [`FAR_SMALL`] of the range (its bounds' half diagonal) is left out: at 1,200 m a pixel is
    /// about 1.1 m, and 0.5 m parts (the cockpit's, the bolts', the stencils') are not seen.
    fn merge(&mut self, model: &Model, at: f64, meshes: &mut Assets<Mesh>) -> Vec<(Handle<Mesh>, PartMat)> {
        // the LOD levels that do not show at this range
        let mut off = vec![false; self.nodes.len()];
        for levels in &self.lods {
            let pick = levels.iter().rposition(|(_, d)| *d <= at).unwrap_or(0);
            for (k, (n, _)) in levels.iter().enumerate() {
                off[*n] = k != pick;
            }
        }
        let mut world: Vec<Mat4> = Vec::with_capacity(self.nodes.len());
        let mut seen: Vec<bool> = Vec::with_capacity(self.nodes.len());
        let mut groups: Vec<((UntypedAssetId, Vec<MeshVertexAttributeId>), PartMat, Mesh)> = Vec::new();
        for (k, n) in self.nodes.iter().enumerate() {
            let g = &model.graph[n.obj];
            let (pw, pv) = n.parent.map_or((Mat4::IDENTITY, true), |p| (world[p], seen[p]));
            let w = pw * local(model, n.obj).to_matrix();
            let v = pv && g.visible && !off[k];
            world.push(w);
            seen.push(v);
            if !v {
                continue;
            }
            for p in &n.parts {
                if !p.shown || p.range.is_some_and(|r| !(at as f32 >= r.near && (at as f32) < r.far)) {
                    continue;
                }
                let m = moved(&p.cpu, w * p.place.to_matrix());
                let tris = m.indices().map_or(0, |i| i.len() / 3);
                self.far_tris.1 += tris;
                if radius(&m) < at as f32 * FAR_SMALL {
                    continue;
                }
                self.far_tris.0 += tris;
                let mut ids: Vec<MeshVertexAttributeId> = m.attributes().map(|(a, _)| a.id).collect();
                ids.sort();
                let key = (p.mat.id(), ids);
                match groups.iter_mut().find(|(k, _, _)| *k == key) {
                    Some((_, _, into)) => {
                        if into.merge(&m).is_err() {
                            warn!("warmodel: a far part could not be merged (left out)");
                        }
                    }
                    None => groups.push((key, p.mat.clone(), m)),
                }
            }
        }
        groups
            .into_iter()
            .map(|(_, mat, mut m)| {
                m.asset_usage = RenderAssetUsages::RENDER_WORLD;
                (meshes.add(m), mat)
            })
            .collect()
    }

    /// The kind's model as its animation has just left it, onto one unit's objects (only what changed is written;
    /// nothing while the unit is far).
    pub fn pose<F: bevy::ecs::query::QueryFilter>(
        &self,
        model: &Model,
        inst: &mut Inst,
        objects: &mut Query<(&mut Transform, &mut Visibility), F>,
    ) {
        if inst.far.is_some() {
            return;
        }
        for (k, n) in self.nodes.iter().enumerate() {
            let g = &model.graph[n.obj];
            let t = local(model, n.obj);
            let v = g.visible && !n.far;
            if inst.last[k] == (t, v) {
                continue;
            }
            inst.last[k] = (t, v);
            if let Ok((mut tf, mut vis)) = objects.get_mut(inst.ents[k]) {
                *tf = t;
                *vis = if v { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
}

impl Inst {
    pub fn despawn(self, commands: &mut Commands) {
        commands.entity(self.root).despawn();
    }
    /// Drawn by its far meshes now.
    pub fn is_far(&self) -> bool {
        self.far.is_some()
    }
}

/// Near or far with a margin: near inside `near_at`, far beyond `near_at * 1.15`, as it was between.
pub fn wants_far(was_far: bool, d: f32, near_at: f32) -> bool {
    if was_far { d > near_at } else { d > near_at * 1.15 }
}
