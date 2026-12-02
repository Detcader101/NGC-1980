//! The carrier's deck crew on screen: `ngc_infantry::deckcrew` (Sol's port of units/naval/deckcrew.js, the people
//! of the JS branch ngc/look-people) drawn by the program.
//!
//! **What the port gives.** [`DeckCrew::attach`] fills the ship model's empty crew group with two instanced meshes
//! (one person in the rest pose at crowd detail for those within 25 m of the camera, one at far detail for the
//! rest), each with room for the whole crew, and [`DeckCrew::update`] writes every frame which members are in which
//! tier, where they stand (an instance matrix each), how their limbs are swung (`aArm`, `aLeg`), their skin tone
//! (`aSkin`) and their jersey (the instance colour). The JS swings the limbs in the vertex shader (the material
//! patch `lp-deckcrew-v1`).
//!
//! **How it is drawn here.** The model importer draws an instanced mesh as one entity an instance and knows nothing
//! of per-instance attributes, so these two meshes are taken out of its hands ([`owns`]) and drawn by this module:
//! each tier is a pool of entities sharing one mesh and one material, and the engine batches them into one draw.
//! What the JS keeps in per-instance buffers is a table in the material (four rows a person), which each entity
//! finds by its mesh tag; `crew.wgsl` swings the limbs from it, in the picture and (`crew_prepass.wgsl`) in the
//! depth and shadow passes. The person's own extra vertex attributes travel in the engine's standard slots
//! ([`mesh_of`]).
//!
//! **Not the JS's:** the JS turns off frustum culling for the two meshes (their instances are anywhere on the
//! deck); here every person is an entity with its own bounds, so the engine culls each by itself. A raised arm
//! reaches a little out of the rest pose's bounds, which only matters when the rest of the person is off the
//! picture.
//!
//! **Not here yet:** nothing runs deck operations in the program, so the directors stand at their posts and nobody
//! is ever driven out of an aircraft's way ([`DeckHost`] answers "no avoidance").
//!
//! **The surface** is the people's (people.rs, person.wgsl: `lp-person-v2`'s cloth, skin, roughness per vertex,
//! creases and pores), behind crew.wgsl's vertex stage. A departure: the JS's deck crew wears the plain standard
//! material (roughness 0.82) with the jersey and skin colours; its geometry carries the person's channels, and here
//! they are used.

use crate::model::{ModelMaterial, Spawned};
use crate::people::{PERSON_SHADER, PersonParams, pack};
use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};
use ngc_core::three::ObjId;
use ngc_geo::{BufferGeometry, Material, Model};
use ngc_infantry::deckcrew::{CrewHost, DeckCrew};
use ngc_infantry::humanfig::HumanFigures;
use ngc_models_naval::albatross::{Albatross, CrewPlace};
use serde_json::{Value, json};

const CREW_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0009");
const CREW_PREPASS_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e000a");

/// deckcrew.js's material (`customProgramCacheKey`), which the port keeps as the material's key and patch.
const PATCH: &str = "lp-deckcrew-v1";
/// The most people one tier draws: the size of the shaders' table (the ALBATROSS has 36).
const CAP: usize = 64;
/// Four rows a person, two tiers. KEEP IN STEP with `CrewRows` in crew.wgsl and crew_prepass.wgsl.
const ROWS: usize = CAP * 2 * 4;

/// The table `crew.wgsl` reads: the limbs' pivots, then four rows a person (arms, legs, skin, jersey).
#[derive(ShaderType, Debug, Clone)]
pub struct CrewRows {
    pub pivots: Vec4,
    pub rows: [Vec4; ROWS],
}

/// The extension of the standard material for the deck crew. Not bindless: there is one material of this kind and
/// a few dozen people (look.rs `UnitSurface` says when that matters).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct CrewSurface {
    #[uniform(100)]
    pub table: CrewRows,
    /// the people's surface (people.rs; the same binding as its own extension's)
    #[uniform(101)]
    pub person: PersonParams,
}

impl MaterialExtension for CrewSurface {
    // the limbs are swung in the vertex stage, in the picture and in the depth and shadow passes alike
    fn vertex_shader() -> ShaderRef {
        CREW_SHADER.into()
    }
    // the people's surface (person.wgsl) on what crew.wgsl hands it
    fn fragment_shader() -> ShaderRef {
        PERSON_SHADER.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        CREW_PREPASS_SHADER.into()
    }
}

pub type CrewMaterial = ExtendedMaterial<StandardMaterial, CrewSurface>;

pub struct CrewPlugin;

impl Plugin for CrewPlugin {
    fn build(&self, app: &mut App) {
        let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
        let _ = shaders.insert(&CREW_SHADER, Shader::from_wgsl(include_str!("crew.wgsl"), "ngc1980/crew.wgsl"));
        let _ = shaders.insert(
            &CREW_PREPASS_SHADER,
            Shader::from_wgsl(include_str!("crew_prepass.wgsl"), "ngc1980/crew_prepass.wgsl"),
        );
        app.add_plugins(MaterialPlugin::<CrewMaterial>::default());
    }
}

/// The crew's entities: a mesh with the crew's material, and not a model part.
pub type CrewFilter =
    (With<Mesh3d>, With<MeshMaterial3d<CrewMaterial>>, Without<MeshMaterial3d<ModelMaterial>>, Without<Camera3d>);

/// Whether a material is the deck crew's: the importer leaves its meshes to this module.
pub fn owns(m: &Material) -> bool {
    m.patches.iter().any(|p| p == PATCH)
}

/// What the crew asks of the ship: where the tug's seat is. Nothing runs deck operations in the program, so there
/// is nothing to get out of the way of (`has_avoid` stays false, as on a deck where no aircraft moves).
struct DeckHost {
    seat: [f64; 4],
}

impl CrewHost for DeckHost {
    fn seat(&mut self, _member: usize) -> [f64; 4] {
        self.seat
    }
}

/// One of albatross.js's crew entries as deckcrew.js is handed it: a field the JS leaves out is left out (the
/// update tells a director by the field being there at all; the tug's driver has a mode and a jersey and takes
/// his place from the seat).
fn member(p: &CrewPlace) -> Value {
    if p.seated || p.mode == Some("seated") {
        return json!({ "mode": "seated", "jersey": p.jersey });
    }
    let mut m = json!({ "x": p.x, "y": p.y, "z": p.z, "jersey": p.jersey });
    if let Some(yaw) = p.yaw {
        m["yaw"] = json!(yaw);
    }
    if let Some(mode) = p.mode {
        m["mode"] = json!(mode);
    }
    if p.hands {
        m["hands"] = json!(true);
    }
    if let Some(path) = &p.path {
        m["path"] = json!(path);
    }
    if let Some(speed) = p.speed {
        m["speed"] = json!(speed);
    }
    if let Some(d) = p.director {
        m["director"] = json!(d);
    }
    m
}

/// Puts the crew into the ship's model (before the model is imported). `None` when the ship was built without a
/// crew group.
pub fn attach(ship: &mut Albatross, figures: &mut HumanFigures) -> Option<DeckCrew> {
    let group = ship.parts.crew?;
    let members: Vec<Value> = ship.crew.iter().map(member).collect();
    let mut host = DeckHost { seat: ship.tug.seat };
    Some(DeckCrew::attach(&mut ship.model, group, members, ship.crew_seed, figures, &mut host))
}

/// One tier: its mesh object in the model and the pool of entities it is drawn as.
struct Tier {
    obj: ObjId,
    entities: Vec<Entity>,
}

/// The deck crew of one ship: the port's state and what it is drawn as.
pub struct CrewDraw {
    pub crew: DeckCrew,
    tiers: [Tier; 2],
    material: Handle<CrewMaterial>,
    /// people drawn at the last update: near, far
    pub drawn: [usize; 2],
    /// vertices of one person: near, far
    pub vertices: [usize; 2],
}

impl CrewDraw {
    /// For the report beside a picture.
    pub fn summary(&self) -> String {
        format!(
            "deck crew: {} people, {} drawn near ({} vertices each) and {} far ({} each)",
            self.crew.members.len(),
            self.drawn[0],
            self.vertices[0],
            self.drawn[1],
            self.vertices[1]
        )
    }
}

fn lookup<T>(list: &[(ObjId, T)], o: ObjId) -> Option<&T> {
    list.iter().find(|(i, _)| *i == o).map(|(_, v)| v)
}

/// The rest-pose person as an engine mesh. The engine's standard slots carry what the JS has as attributes of its
/// own: `aLimb` (a vertex's share in each of the four limbs) as the two UV sets, which the depth and shadow passes
/// have too; the person's channels (`aFig`, `aRM`, `aPaint`: the jersey's share is `aPaint`, the skin `aFig.z`) in
/// the tangent, packed as the people's surface takes them (people.rs `pack`).
fn mesh_of(geo: &BufferGeometry) -> Mesh {
    let n = geo.position().count();
    let get = |name: &str, i: usize, c: usize| geo.attribute(name).map_or(0.0, |a| a.get_component(i, c) as f32);
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        (0..n).map(|i| [get("position", i, 0), get("position", i, 1), get("position", i, 2)]).collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        (0..n).map(|i| [get("normal", i, 0), get("normal", i, 1), get("normal", i, 2)]).collect::<Vec<_>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        (0..n).map(|i| [get("color", i, 0), get("color", i, 1), get("color", i, 2), 1.0]).collect::<Vec<[f32; 4]>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        (0..n).map(|i| [get("aLimb", i, 0), get("aLimb", i, 1)]).collect::<Vec<[f32; 2]>>(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_1,
        (0..n).map(|i| [get("aLimb", i, 2), get("aLimb", i, 3)]).collect::<Vec<[f32; 2]>>(),
    );
    // the person's channels as people.rs packs them for the people's surface (person_io.wgsl): aFig, aRM, aPaint
    let get64 = |name: &str, i: usize, c: usize, or: f64| geo.attribute(name).map_or(or, |a| a.get_component(i, c));
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_TANGENT,
        (0..n)
            .map(|i| {
                [
                    pack(get64("aFig", i, 0, 0.0), get64("aFig", i, 1, 0.0)),
                    pack(get64("aFig", i, 2, 0.0), get64("aFig", i, 3, 0.0)),
                    pack(get64("aRM", i, 0, 0.82), get64("aRM", i, 1, 0.0)),
                    get("aPaint", i, 0),
                ]
            })
            .collect::<Vec<[f32; 4]>>(),
    );
    mesh.insert_indices(Indices::U32(geo.index_u32().unwrap_or_else(|| (0..n as u32).collect())));
    mesh
}

/// The limbs' pivots from the material's description (`limbPivots`: figinst.js PIVOT), shoulder then hip.
fn pivots(desc: &Material) -> Vec4 {
    let v: Option<Value> =
        desc.extra.iter().find(|(k, _)| k == "limbPivots").and_then(|(_, s)| serde_json::from_str(s).ok());
    let at = |joint: &str, i: usize, or: f32| v.as_ref().and_then(|v| v[joint][i].as_f64()).map_or(or, |x| x as f32);
    Vec4::new(at("shoulder", 0, 0.19), at("shoulder", 1, 1.43), at("hip", 0, 0.095), at("hip", 1, 0.92))
}

/// The entities of an attached crew, under the imported model's objects. Every one starts hidden; [`sync`] shows
/// those in use.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<CrewMaterial>,
    model: &Model,
    spawned: &Spawned,
    crew: DeckCrew,
) -> CrewDraw {
    let desc = model.material(PATCH).expect("the deck crew's material is in the model");
    let material = materials.add(CrewMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: desc.roughness as f32,
            metallic: desc.metalness as f32,
            ..default()
        },
        // the people's surface with figMaterial()'s defaults: the skin tone is each member's, in his vertex colour
        extension: CrewSurface {
            table: CrewRows { pivots: pivots(desc), rows: [Vec4::ZERO; ROWS] },
            person: PersonParams::default(),
        },
    });
    let mut vertices = [0; 2];
    let mut tier = |t: usize, obj: ObjId| {
        let part = model.scene.meshes.get(&obj).expect("a crew tier is a mesh");
        let mesh = mesh_of(&part.geometry);
        vertices[t] = mesh.count_vertices();
        let mesh = meshes.add(mesh);
        let room = lookup(&model.instances, obj).map_or(0, Vec::len).min(CAP);
        let parent = spawned.by_obj[&obj];
        let entities = (0..room)
            .map(|k| {
                commands
                    .spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        MeshTag((t * CAP + k) as u32),
                        Transform::default(),
                        Visibility::Hidden,
                        ChildOf(parent),
                    ))
                    .id()
            })
            .collect();
        Tier { obj, entities }
    };
    let tiers = [tier(0, crew.people), tier(1, crew.people_far)];
    CrewDraw { crew, tiers, material, drawn: [0; 2], vertices }
}

/// One frame of the crew: deckcrew.js's update, then the camera for the next one (the JS catches it in the meshes'
/// `onBeforeRender`, after the update), then the entities and the shaders' table follow the model.
pub fn step(
    draw: &mut CrewDraw,
    ship: &mut Albatross,
    dt: f64,
    t: f64,
    eye: Vec3,
    people: &mut Query<(&mut Transform, &mut Visibility), CrewFilter>,
    materials: &mut Assets<CrewMaterial>,
) {
    let mut host = DeckHost { seat: ship.tug.seat };
    draw.crew.update(&mut ship.model, dt, t, &mut host);
    draw.crew.capture_camera(&mut ship.model, [eye.x as f64, eye.y as f64, eye.z as f64]);
    // (albatross.js hides the crew's group beyond 450 m: its entity is hidden with it, and the table can rest)
    if !ship.model.graph[draw.crew.group].visible {
        draw.drawn = [0; 2];
        return;
    }
    let model = &ship.model;
    let Some(mut material) = materials.get_mut(&draw.material) else { return };
    let rows = &mut material.extension.table.rows;
    for (t, tier) in draw.tiers.iter().enumerate() {
        let count = lookup(&model.instance_counts, tier.obj).copied().unwrap_or(0).min(tier.entities.len());
        let places = lookup(&model.instances, tier.obj);
        let jerseys = lookup(&model.instance_colors, tier.obj);
        let geo = &model.scene.meshes[&tier.obj].geometry;
        let get = |name: &str, i: usize, c: usize| geo.attribute(name).map_or(0.0, |a| a.get_component(i, c) as f32);
        for (k, &e) in tier.entities.iter().enumerate() {
            let Ok((mut tf, mut vis)) = people.get_mut(e) else { continue };
            if k >= count {
                if *vis != Visibility::Hidden {
                    *vis = Visibility::Hidden;
                }
                continue;
            }
            if let Some(m) = places.and_then(|p| p.get(k)) {
                *tf = Transform::from_matrix(Mat4::from_cols_array(&m.elements.map(|v| v as f32)));
            }
            if *vis != Visibility::Inherited {
                *vis = Visibility::Inherited;
            }
            let row = (t * CAP + k) * 4;
            rows[row] = Vec4::new(get("aArm", k, 0), get("aArm", k, 1), get("aArm", k, 2), get("aArm", k, 3));
            rows[row + 1] = Vec4::new(get("aLeg", k, 0), get("aLeg", k, 1), 0.0, 0.0);
            rows[row + 2] = Vec4::new(get("aSkin", k, 0), get("aSkin", k, 1), get("aSkin", k, 2), 0.0);
            let c = jerseys.and_then(|j| j.get(k));
            rows[row + 3] = c.map_or(Vec4::ONE, |c| Vec4::new(c.r as f32, c.g as f32, c.b as f32, 0.0));
        }
        draw.drawn[t] = count;
    }
}
