//! The first-person viewmodel on screen: `ngc_infantry::viewmodel::Viewmodel::model` (Sol's retained model: sleeves,
//! hands, the weapon with its sights, magazines, brass, muzzle flash) as engine entities, kept in step each frame.
//!
//! **Its own importer** (not model.rs `spawn_model` / `sync`, which take a model whose objects are all there at
//! spawn): this model fills its caches lazily (the first weapon, a second weapon, the magazine in the hand, a hand
//! profile for a new grip, brass from the pool) and moves objects between parents (the weapon in and out of the
//! root, a case back to the pool). Each frame [`ViewDraw::sync`] walks the descendants of `vm.root` (CDX-024: only
//! those are drawn) and
//! - spawns an entity for an object it has not seen (a cache that filled: the only time it uploads anything),
//! - re-parents an entity whose object changed parent,
//! - hides the entities of objects that are no longer under the root (detached weapons, pooled brass),
//! - copies local transforms, visibility, material values and the hands' three morph influences.
//!
//! It reuses the importer's mesh and material builders (model.rs `mesh_of`, `model_material_of`; people.rs
//! `mesh_of`, `dress` for the hands and sleeves, which wear the people's surface).
//!
//! **The pass: one camera, the viewmodel shrunk towards the eye.** The JS draws this model in a scene of its own
//! after the world, depth cleared, with its own two lights. Here it is drawn by the world's camera in the world, at
//! the camera's place, scaled by [`SHRINK`] about the eye: a perspective picture does not change when everything
//! in it is scaled about the eye, so the rifle looks exactly as it would at full size, but it lies within a few
//! centimetres of the eye, closer than any wall or ground the walker lets the eye come to: nothing of the world
//! can cut into it. The camera's near plane comes in with it ([`NEAR`]; the depth is reversed floating point, so
//! the world's depth precision does not suffer). What that buys: the world's sun, sky light, shadow, exposure, tone
//! mapping and grade apply once, as to everything else (a departure from the JS's own lights: written down in
//! findings/native-app-foot.md). What it costs: the screen-space occlusion and the contact shadows see a rifle a
//! few centimetres long; the viewmodel's materials carry look.rs's interior mark, which gives most of that
//! occlusion back (as the cockpits do).

use crate::model::{drawn, is_mesh, local, mesh_of, model_material_of};
use bevy::light::NotShadowCaster;
use bevy::mesh::morph::{MeshMorphWeights, MorphAttributes};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use ngc_core::three::ObjId;
use ngc_geo::{Blending, BufferGeometry, Material, Model};

/// The scale of the viewmodel about the eye. The rifle's muzzle is about 0.9 m out at full size, 0.14 m here; the
/// walker keeps the eye 0.3 m (its radius) from a wall's face along the ground.
pub const SHRINK: f32 = 0.15;
/// The camera's near plane on foot: the JS's viewmodel camera's 0.005 m, shrunk with the model.
pub const NEAR: f32 = 0.005 * SHRINK;

/// Marks the viewmodel's root entity.
#[derive(Component)]
pub struct ViewRoot;

struct Part {
    entity: Entity,
    obj: ObjId,
    slot: usize,
    key: String,
    person: bool,
}

/// The viewmodel's entities and what they last showed.
pub struct ViewDraw {
    pub root: Entity,
    by_obj: HashMap<ObjId, Entity>,
    parent: HashMap<ObjId, ObjId>,
    shown: HashSet<ObjId>,
    /// the graph's shape when the tree was last walked (`Graph::topology_generation`, CDX-20261114-058: the walk
    /// is needed only when an object was added, removed or re-attached; a steady frame skips it)
    walked_at: Option<u64>,
    /// tree walks made (for the report: a steady frame makes none)
    pub walks: u64,
    parts: Vec<Part>,
    morphs: Vec<(Entity, ObjId)>,
    handles: HashMap<String, Handle<crate::model::ModelMaterial>>,
    seen: HashMap<String, Material>,
    /// buffers and materials made, in all and in the last sync (a steady frame makes none)
    pub uploads: u64,
    pub last_uploads: u64,
    /// syncs that made something, and the objects drawn now
    pub fills: u64,
    pub objects: usize,
}

/// The viewmodel's material description as drawn here: marked as an interior (look.rs: most of the screen-space
/// occlusion given back; see the module's comment).
fn dressed(desc: &Material) -> Material {
    let mut d = desc.clone();
    if !d.patches.iter().any(|p| p == crate::look::INTERIOR) {
        d.patches.push(crate::look::INTERIOR.to_string());
    }
    d
}

/// The hands' morph targets (`Model::morph_targets`): three's absolute position and normal targets as the engine's
/// differences from the base. (people.rs `add_morphs` takes the positions only: a figure's blink morphs no normals;
/// the hand's open and index-open profiles do, and the light on the fingers follows them.)
fn add_morphs(mesh: &mut Mesh, geo: &BufferGeometry, targets: &ngc_geo::model::MorphTargets) {
    let n = geo.position().count();
    let get = |name: &str| targets.attributes.iter().find(|(k, _)| k == name).map(|(_, l)| l);
    let Some(pos) = get("position") else { return };
    let nor = get("normal");
    let base_n = geo.attribute("normal");
    let mut all = Vec::with_capacity(pos.len() * n);
    for (ti, t) in pos.iter().enumerate() {
        for i in 0..n {
            let d = |a: &ngc_geo::BufferAttribute, b: Option<&ngc_geo::BufferAttribute>, c: usize| -> f32 {
                let base = b.map_or(0.0, |b| b.get_component(i, c));
                let v = if i < a.count() { a.get_component(i, c) } else { base };
                if targets.relative { v as f32 } else { (v - base) as f32 }
            };
            let dp =
                Vec3::new(d(t, Some(geo.position()), 0), d(t, Some(geo.position()), 1), d(t, Some(geo.position()), 2));
            let dn = match (nor.and_then(|l| l.get(ti)), base_n) {
                (Some(a), Some(b)) => Vec3::new(d(a, Some(b), 0), d(a, Some(b), 1), d(a, Some(b), 2)),
                _ => Vec3::ZERO,
            };
            all.push(MorphAttributes::new(dp, dn, Vec3::ZERO));
        }
    }
    mesh.set_morph_targets(all);
    mesh.set_morph_target_names(targets.names.clone());
}

fn vis(v: bool) -> Visibility {
    if v { Visibility::Inherited } else { Visibility::Hidden }
}

impl ViewDraw {
    /// The root entity (hidden until [`sync`] places it).
    pub fn new(commands: &mut Commands) -> ViewDraw {
        let root = commands.spawn((ViewRoot, Transform::default(), Visibility::Hidden, Name::new("viewmodel"))).id();
        ViewDraw {
            root,
            by_obj: HashMap::default(),
            parent: HashMap::default(),
            shown: HashSet::default(),
            walked_at: None,
            walks: 0,
            parts: Vec::new(),
            morphs: Vec::new(),
            handles: HashMap::default(),
            seen: HashMap::default(),
            uploads: 0,
            last_uploads: 0,
            fills: 0,
            objects: 0,
        }
    }

    /// Entities for a new object and its mesh parts.
    fn spawn_object(
        &mut self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<crate::model::ModelMaterial>,
        model: &Model,
        o: ObjId,
        parent: Entity,
    ) -> Entity {
        let node = &model.graph[o];
        let entity = commands.spawn((local(model, o), vis(node.visible), ChildOf(parent))).id();
        self.by_obj.insert(o, entity);
        let Some(part) = model.scene.meshes.get(&o) else { return entity };
        let keys = model.mesh_materials(o);
        let images = HashMap::default();
        for (slot, key) in keys.iter().enumerate() {
            let Some(desc) = model.material(key) else { continue };
            if !is_mesh(desc) {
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
            let desc = dressed(desc);
            for range in ranges {
                let person = crate::people::owns(&desc);
                let morph = model.morph_targets.iter().find(|(i, _)| *i == o).map(|(_, t)| t);
                let mesh = if person {
                    let mut mesh = crate::people::mesh_of(&part.geometry, range);
                    if let Some(t) = morph {
                        add_morphs(&mut mesh, &part.geometry, t);
                    }
                    mesh
                } else {
                    mesh_of(&part.geometry, &desc, range, None)
                };
                let mesh = meshes.add(mesh);
                self.uploads += 1;
                let id = commands
                    .spawn((Mesh3d(mesh), Transform::default(), vis(drawn(&desc)), NotShadowCaster, ChildOf(entity)))
                    .id();
                if person {
                    if let Some(t) = morph {
                        let weights = t.influences.iter().map(|w| *w as f32).collect();
                        commands.entity(id).insert(MeshMorphWeights::Value { weights });
                    }
                    let d = desc.clone();
                    commands.queue(move |world: &mut World| crate::people::dress(world, id, &d));
                    if morph.is_some() {
                        self.morphs.push((id, o));
                    }
                } else {
                    let h = self.handle(materials, &desc, &images);
                    commands.entity(id).insert(MeshMaterial3d(h));
                }
                self.parts.push(Part { entity: id, obj: o, slot, key: desc.key.clone(), person });
            }
        }
        entity
    }

    /// The model material for a description, made once per key. The muzzle flash's additive blending (three's
    /// `AdditiveBlending`) is the engine's additive alpha mode.
    fn handle(
        &mut self,
        materials: &mut Assets<crate::model::ModelMaterial>,
        desc: &Material,
        images: &HashMap<String, Handle<Image>>,
    ) -> Handle<crate::model::ModelMaterial> {
        if let Some(h) = self.handles.get(&desc.key) {
            return h.clone();
        }
        let h = materials.add(material(desc, images));
        self.uploads += 1;
        self.handles.insert(desc.key.clone(), h.clone());
        self.seen.insert(desc.key.clone(), desc.clone());
        h
    }

    /// After the viewmodel's update: its objects onto the entities, the root at the eye (`eye`: the camera's
    /// transform).
    #[allow(clippy::too_many_arguments)]
    pub fn sync(
        &mut self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<crate::model::ModelMaterial>,
        model: &Model,
        root: ObjId,
        eye: Option<Transform>,
        objects: &mut Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
        parts: &mut Query<(&mut MeshMaterial3d<crate::model::ModelMaterial>, &mut Visibility), With<Mesh3d>>,
        weights: &mut Query<&mut MeshMorphWeights>,
    ) {
        let before = self.uploads;
        // the root: at the eye, shrunk; hidden when there is no eye (not in first person)
        if let Ok((mut tf, mut v)) = objects.get_mut(self.root) {
            let want = vis(eye.is_some());
            if *v != want {
                *v = want;
            }
            if let Some(e) = eye {
                let t = Transform { scale: Vec3::splat(SHRINK), ..e };
                if *tf != t {
                    *tf = t;
                }
            }
        }
        if eye.is_none() {
            self.last_uploads = 0;
            return;
        }
        // what is under the root now, parents first: only when the graph's shape has changed since the last walk
        let shape = model.graph.topology_generation();
        let under = if self.walked_at == Some(shape) { Vec::new() } else { model.graph.subtree(root) };
        let walk = self.walked_at != Some(shape);
        let mut now: HashSet<ObjId> = HashSet::default();
        for &o in &under {
            now.insert(o);
            let p = model.graph[o].parent();
            let parent_entity = match p {
                Some(p) if o != root => self.by_obj.get(&p).copied().unwrap_or(self.root),
                _ => self.root,
            };
            match self.by_obj.get(&o).copied() {
                None => {
                    self.spawn_object(commands, meshes, materials, model, o, parent_entity);
                }
                Some(e) => {
                    if let Some(p) = p
                        && self.parent.get(&o) != Some(&p)
                        && o != root
                    {
                        commands.entity(e).insert(ChildOf(parent_entity));
                    }
                }
            }
            if let Some(p) = p {
                self.parent.insert(o, p);
            }
        }
        if walk {
            self.shown = now;
            self.walked_at = Some(shape);
            self.walks += 1;
        }
        // transforms and visibility; objects no longer under the root are hidden where they are
        for (&o, &e) in &self.by_obj {
            let Ok((mut tf, mut v)) = objects.get_mut(e) else { continue };
            let attached = self.shown.contains(&o);
            let want = vis(attached && model.graph[o].visible);
            if *v != want {
                *v = want;
            }
            if attached {
                let t = local(model, o);
                if *tf != t {
                    *tf = t;
                }
            }
        }
        self.objects = self.shown.len();
        // material values that changed (a unit material; the people's keep theirs)
        for m in &model.materials {
            if let Some(h) = self.handles.get(&m.key) {
                let d = dressed(m);
                if self.seen.get(&m.key) != Some(&d) {
                    if let Some(mut target) = materials.get_mut(h) {
                        *target = material(&d, &HashMap::default());
                    }
                    self.seen.insert(m.key.clone(), d);
                }
            }
        }
        // a mesh that switched material, and parts a material hides
        for i in 0..self.parts.len() {
            let (o, slot) = (self.parts[i].obj, self.parts[i].slot);
            let keys = model.mesh_materials(o);
            let Some(key) = keys.get(slot) else { continue };
            let Some(desc) = model.material(key) else { continue };
            let desc = dressed(desc);
            let switched = self.parts[i].key != desc.key && !self.parts[i].person;
            let h = if switched { Some(self.handle(materials, &desc, &HashMap::default())) } else { None };
            // (the people's parts wear another material: their visibility is their object's)
            if let Ok((mut mat, mut v)) = parts.get_mut(self.parts[i].entity) {
                if let Some(h) = h {
                    mat.0 = h;
                    self.parts[i].key = desc.key.clone();
                }
                let want = vis(drawn(&desc));
                if *v != want {
                    *v = want;
                }
            }
        }
        // the hands' influences (written only when one moved: a write marks the weights changed)
        for (e, o) in &self.morphs {
            let Some((_, t)) = model.morph_targets.iter().find(|(i, _)| i == o) else { continue };
            let Ok(mut w) = weights.get_mut(*e) else { continue };
            let same = match &*w {
                MeshMorphWeights::Value { weights } => weights.iter().zip(&t.influences).all(|(a, b)| *a == *b as f32),
                _ => true,
            };
            if !same && let MeshMorphWeights::Value { weights } = &mut *w {
                for (slot, v) in weights.iter_mut().zip(&t.influences) {
                    *slot = *v as f32;
                }
            }
        }
        self.last_uploads = self.uploads - before;
        if self.last_uploads > 0 {
            self.fills += 1;
        }
    }
}

/// A viewmodel material: the model material, with three's additive blending as the engine's.
fn material(desc: &Material, images: &HashMap<String, Handle<Image>>) -> crate::model::ModelMaterial {
    let mut m = model_material_of(desc, images);
    if desc.blending == Blending::Additive {
        m.base.alpha_mode = AlphaMode::Add;
    }
    m
}
