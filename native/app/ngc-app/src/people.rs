//! People on screen: the people's surface as a shader of the program, and the Marine by HOME ISLAND's pad.
//!
//! **The surface.** Every person ngc-infantry builds (Sol's port) wears figgeo.js's `figMaterial`, the material patch
//! `lp-person-v2` (camouflage and the helmet cover per pixel, the skin tone, hair, roughness and metalness per
//! vertex, creases and pores as a bump, skin lit with wrapped light). Here it is [`PersonMaterial`]: the standard
//! material and [`PersonSurface`], whose shader is `person.wgsl` (a port of the patch; it says what departs). The
//! model importer (model.rs) gives it to every mesh whose material carries the patch ([`owns`]), and the deck crew
//! (crew.rs) wears the same fragment stage behind its own vertex stage.
//!
//! The person's channels (`aFig`, `aRM`, `aPaint`) are attributes of the JS's own; they travel in the engine's
//! tangent slot, two to a component ([`pack`], person_io.wgsl). Not bindless: a few dozen people, a handful of
//! materials (look.rs `UnitSurface` says when that would matter).
//!
//! **The Marine by the pad** ([`init`]): `soldiermodel::build_marine` (the hero, near and mid levels of detail,
//! skinned on the rig's 17 bones, the eyelids as a morph target, his M16A1), posed each frame by the game's own
//! `poseSkeleton` (`soldiermodel::pose_skeleton` with `make_pose({})`: standing at ease, his feet on the ground the
//! program answers, the rifle in his hands, the blink) while the camera is within [`POSE_RANGE`] of him ([`animate`]). `NGC_PEOPLE=0` leaves him out (the "before" of a frame-time comparison);
//! `NGC_LIDS=<0..1>` holds his eyelids at that (a check of the morph target).

use crate::model::{Spawned, spawn_model};
use bevy::asset::uuid_handle;
use bevy::ecs::system::SystemState;
use bevy::mesh::morph::MeshMorphWeights;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};
use ngc_core::rng::Mulberry32;
use ngc_core::three::{Euler, Quaternion, Vector3};
use ngc_geo::{BufferGeometry, Material};
use ngc_ground::play::wheeledplay::WheeledPlay;
use ngc_infantry::figures::{Figure, FigureLibrary};
use ngc_infantry::humanfig::HumanFigures;
use ngc_infantry::soldiermodel::{self, Skeleton};
use ngc_infantry::vehiclefig;
use serde_json::{Value, json};
use std::time::Instant;

pub const PERSON_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0010");
const PERSON_IO_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0011");

/// figgeo.js's material (`customProgramCacheKey`), which the port keeps as a patch name on the material.
pub const PATCH: &str = "lp-person-v2";

/// The share of the screen-space occlusion a cockpit's interior is given back. KEEP IN STEP with look.rs
/// `INTERIOR_GIVEN_BACK` (the gloves and sleeves in the seat view are lit as the cockpit round them is).
const INTERIOR_GIVEN_BACK: f32 = 0.8;

/// Where the Marine stands: beside HOME ISLAND's pad (x -1500, z 1530), clear of a helicopter's rotor on it.
pub const MARINE_AT: [f64; 2] = [-1490.0, 1530.0];

/// The uniforms of `person.wgsl` (its `PersonParams`): figgeo.js's `lpCam`, `lpMit`, `lpSeed`, `lpPlain`, `lpSkin`.
#[derive(ShaderType, Debug, Clone, Copy)]
pub struct PersonParams {
    /// the uniform's four colours (linear), then the Mitchell cover's
    pub cam: [Vec4; 4],
    pub mit: [Vec4; 4],
    /// xyz: the pattern's offset; w: 1 = plain OG-107
    pub seed: Vec4,
    /// rgb: the skin tone relative to the modelled one; w: an interior's share of the screen-space occlusion given
    /// back (look.rs INTERIOR)
    pub skin: Vec4,
}

impl Default for PersonParams {
    /// figMaterial() with no options: ERDL, seed 0, the modelled skin tone.
    fn default() -> Self {
        let hex = |h: u32| {
            let c = ngc_core::three::Color::from_hex(h as f64);
            Vec4::new(c.r as f32, c.g as f32, c.b as f32, 1.0)
        };
        PersonParams {
            cam: [0x7a8752, 0x4a5733, 0x5c4b31, 0x1f2119].map(hex),
            mit: [0x6f7b42, 0x55633a, 0x3c4829, 0x2b311e].map(hex),
            seed: Vec4::ZERO,
            skin: Vec4::new(1.0, 1.0, 1.0, 0.0),
        }
    }
}

/// The people's extension of the standard material. Binding 101: crew.rs's extension carries the same uniform at
/// the same place, so that one fragment stage serves both.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct PersonSurface {
    #[uniform(101)]
    pub params: PersonParams,
}

impl MaterialExtension for PersonSurface {
    fn vertex_shader() -> ShaderRef {
        PERSON_SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        PERSON_SHADER.into()
    }
}

pub type PersonMaterial = ExtendedMaterial<StandardMaterial, PersonSurface>;

/// The people's materials made so far, by the description's key and patches (one per figMaterial key, as the JS
/// shares them; a cockpit's copy is marked as an interior and is another).
#[derive(Resource, Default)]
pub struct PersonCache(HashMap<String, Handle<PersonMaterial>>);

pub struct PeoplePlugin;

impl Plugin for PeoplePlugin {
    fn build(&self, app: &mut App) {
        let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
        let _ = shaders
            .insert(&PERSON_IO_SHADER, Shader::from_wgsl(include_str!("person_io.wgsl"), "ngc1980/person_io.wgsl"));
        let _ = shaders.insert(&PERSON_SHADER, Shader::from_wgsl(include_str!("person.wgsl"), "ngc1980/person.wgsl"));
        app.init_resource::<PersonCache>().add_plugins(MaterialPlugin::<PersonMaterial>::default());
    }
}

/// Whether a material is the people's (`lp-person-v2`): the importer gives its meshes [`PersonMaterial`].
/// How a standing man holds a bare M16: the native grip (Sol's `PoseProfile::NativeStandingM16`: the rifle across
/// the chest at low ready, the support hand's grip centre on the handguard) or, with `NGC_GRIP=js` in the
/// environment, the source's pose, whose support hand misses the handguard by 0.34 m.
pub fn grip_profile() -> soldiermodel::PoseProfile {
    static JS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *JS.get_or_init(|| std::env::var("NGC_GRIP").is_ok_and(|v| v == "js")) {
        soldiermodel::PoseProfile::Source
    } else {
        soldiermodel::PoseProfile::NativeStandingM16
    }
}

pub fn owns(m: &Material) -> bool {
    m.patches.iter().any(|p| p == PATCH)
}

/// The patch's uniforms from the material's description (`Material::extra`, as figgeo.rs writes them).
pub fn params_of(m: &Material) -> PersonParams {
    let mut p = PersonParams::default();
    let get = |k: &str| m.extra.iter().find(|(n, _)| n == k).and_then(|(_, s)| serde_json::from_str::<Value>(s).ok());
    let v3 = |v: &Value| {
        Vec4::new(
            v[0].as_f64().unwrap_or(0.0) as f32,
            v[1].as_f64().unwrap_or(0.0) as f32,
            v[2].as_f64().unwrap_or(0.0) as f32,
            1.0,
        )
    };
    if let Some(Value::Array(c)) = get("lpCam") {
        for (slot, c) in p.cam.iter_mut().zip(&c) {
            *slot = v3(c);
        }
    }
    if let Some(Value::Array(c)) = get("lpMit") {
        for (slot, c) in p.mit.iter_mut().zip(&c) {
            *slot = v3(c);
        }
    }
    if let Some(s) = get("lpSeed") {
        p.seed = v3(&s).with_w(0.0);
    }
    if let Some(v) = get("lpPlain") {
        p.seed.w = v.as_f64().unwrap_or(0.0) as f32;
    }
    if let Some(s) = get("lpSkin") {
        p.skin = v3(&s).with_w(0.0);
    }
    if m.patches.iter().any(|p| p == crate::look::INTERIOR) {
        p.skin.w = INTERIOR_GIVEN_BACK;
    }
    p
}

/// Two channels in one float: each as a whole number of 255ths (0 .. 1023), `hi * 1024 + lo`. KEEP IN STEP with
/// person_io.wgsl `unpack2`.
pub fn pack(hi: f64, lo: f64) -> f32 {
    let q = |v: f64| (v * 255.0).round().clamp(0.0, 1023.0) as f32;
    q(hi) * 1024.0 + q(lo)
}

/// A person's geometry (or one index range of it) as an engine mesh: position, normal, colour, the channels in the
/// tangent slot, and the skin's joints and weights when the geometry has them.
pub fn mesh_of(geo: &BufferGeometry, range: Option<(usize, usize)>) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
    let n = geo.position().count();
    let get = |name: &str, i: usize, c: usize, or: f64| geo.attribute(name).map_or(or, |a| a.get_component(i, c));
    let v3 = |name: &str| -> Vec<[f32; 3]> { (0..n).map(|i| [0, 1, 2].map(|c| get(name, i, c, 0.0) as f32)).collect() };
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, v3("position"));
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, v3("normal"));
    let col: Vec<[f32; 4]> = (0..n)
        .map(|i| [get("color", i, 0, 1.0) as f32, get("color", i, 1, 1.0) as f32, get("color", i, 2, 1.0) as f32, 1.0])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    // figgeo.js: aFig (camouflage, cover, skin, fold), aRM (roughness, metalness; three's default when absent is
    // the material's 0.9 / 0), aPaint
    let ch: Vec<[f32; 4]> = (0..n)
        .map(|i| {
            [
                pack(get("aFig", i, 0, 0.0), get("aFig", i, 1, 0.0)),
                pack(get("aFig", i, 2, 0.0), get("aFig", i, 3, 0.0)),
                pack(get("aRM", i, 0, 0.9), get("aRM", i, 1, 0.0)),
                get("aPaint", i, 0, 0.0) as f32,
            ]
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, ch);
    if let (Some(si), Some(_)) = (geo.attribute("skinIndex"), geo.attribute("skinWeight")) {
        let idx: Vec<[u16; 4]> = (0..n).map(|i| [0, 1, 2, 3].map(|c| si.get_component(i, c) as u16)).collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(idx));
        let w: Vec<[f32; 4]> = (0..n).map(|i| [0, 1, 2, 3].map(|c| get("skinWeight", i, c, 0.0) as f32)).collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, w);
    }
    let all: Vec<u32> = geo.index_u32().unwrap_or_else(|| (0..n as u32).collect());
    let idx = match range {
        Some((start, count)) => all[start.min(all.len())..(start + count).min(all.len())].to_vec(),
        None => all,
    };
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// A mesh's morph targets (`Model::morph_targets`) as the engine's: the position targets as differences from the
/// base (three's absolute targets, `morphTargetsRelative` false, are `target - position`), no normal or tangent
/// differences (the JS morphs no normals: the geometry has no `morphAttributes.normal`).
pub fn add_morphs(mesh: &mut Mesh, geo: &BufferGeometry, targets: &ngc_geo::model::MorphTargets) {
    use bevy::mesh::morph::MorphAttributes;
    let n = geo.position().count();
    let pos = geo.position();
    let Some((_, list)) = targets.attributes.iter().find(|(name, _)| name == "position") else { return };
    let mut all = Vec::with_capacity(list.len() * n);
    for t in list {
        for i in 0..n {
            let d = |c: usize| {
                let v = if i < t.count() { t.get_component(i, c) } else { pos.get_component(i, c) };
                if targets.relative { v as f32 } else { (v - pos.get_component(i, c)) as f32 }
            };
            all.push(MorphAttributes::new(Vec3::new(d(0), d(1), d(2)), Vec3::ZERO, Vec3::ZERO));
        }
    }
    mesh.set_morph_targets(all);
    mesh.set_morph_target_names(targets.names.clone());
}

/// The people's surface is on: `NGC_PEOPLE=plain` gives the importer's people the units' plain material instead
/// (the "before" of a comparison: the standard material with the vertex colours, as until 2026-11-13).
pub fn surface_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("NGC_PEOPLE").is_ok_and(|v| v == "plain"))
}

/// Gives a person's part entity its material (the importer queues this: it has no access to these assets).
pub fn dress(world: &mut World, e: Entity, desc: &Material) {
    if surface_on() {
        let h = material(world, desc);
        world.entity_mut(e).insert(MeshMaterial3d(h));
    } else {
        let m = crate::model::model_material_of(desc, &HashMap::default());
        let h = world.resource_mut::<Assets<crate::model::ModelMaterial>>().add(m);
        world.entity_mut(e).insert(MeshMaterial3d(h));
    }
}

/// The material of a person's part, made once per key ([`PersonCache`]).
pub fn material(world: &mut World, desc: &Material) -> Handle<PersonMaterial> {
    let key = format!("{}|{}", desc.key, desc.patches.join(","));
    if let Some(h) = world.resource::<PersonCache>().0.get(&key) {
        return h.clone();
    }
    let base = crate::model::material_of(desc, &HashMap::default());
    let h = world
        .resource_mut::<Assets<PersonMaterial>>()
        .add(PersonMaterial { base, extension: PersonSurface { params: params_of(desc) } });
    world.resource_mut::<PersonCache>().0.insert(key, h.clone());
    h
}

/// The Marine by the pad: the model, what it was spawned as, and his blink.
#[derive(Resource)]
pub struct People {
    /// his rig, with his place in its root bone (the pose asks the ground under his feet in world metres)
    pub sk: Skeleton,
    figures: HumanFigures,
    pub spawned: Spawned,
    /// the pose's cost, summed, and the frames it ran (for the report)
    pose_ms: f64,
    posed: u32,
    /// the eyelids held at this (`NGC_LIDS`)
    lids: Option<f64>,
}

/// The Marine's options (soldiermodel.js buildMarine): the hero levels of detail, his M16A1.
fn marine_options() -> Value {
    json!({ "seed": 1, "detail": "high", "weapon": "M16A1" })
}

/// The camera's distance within which he is posed each frame (m). Beyond it he keeps the pose he had.
const POSE_RANGE: f32 = 90.0;

/// Builds the Marine and stands him by the pad (after `setup`: the ground is a resource by then).
pub fn init(world: &mut World) {
    let args = world.resource::<crate::Args>().clone();
    if args.bare || std::env::var("NGC_PEOPLE").is_ok_and(|v| v == "0") {
        return;
    }
    // ---- soldier2: NGC_SOLDIER_BODY=new (the default) draws the new soldier in his place (soldierdraw.rs); the old
    // figure stays for NGC_SOLDIER_BODY=old and beside the new one in the `--show marine2*` comparisons. The riders
    // (init_riders) are not his: they stay as they are.
    if !crate::soldierdraw::old_figure_drawn() {
        init_riders(world);
        return;
    }
    // ---- end soldier2
    let t = Instant::now();
    let mut figures = ngc_infantry::humanfig::HumanFigures::new();
    let mut sk = soldiermodel::build_marine(&marine_options(), &mut figures);
    let [x, z] = MARINE_AT;
    let y = world.resource::<crate::huey::Ground>().0.lock().map_or(0.0, |mut g| g.exact(x, z));
    // his place and heading go into the rig's root bone, as the game places a soldier: facing south (+z), the pad
    // on his right, the afternoon sun on his face (the rig faces -z)
    let root = sk.bone("root");
    sk.model.graph[root].position = Vector3::new(x, y, z);
    sk.model.graph[root].set_rotation(Euler::xyz(0.0, std::f64::consts::PI, 0.0));
    {
        let ground = world.resource::<crate::huey::Ground>();
        let mut zone = ground.0.lock().expect("ground");
        let mut sample = |sx: f64, sz: f64| zone.exact(sx, sz).max(0.0);
        soldiermodel::pose_skeleton_with_profile(
            &mut sk,
            &soldiermodel::make_pose(&json!({})),
            0.0,
            Some(&mut sample),
            &mut figures,
            grip_profile(),
        );
    }
    sk.update_matrices();
    let build_ms = t.elapsed().as_secs_f64() * 1e3;
    let mut state: SystemState<(
        Commands,
        ResMut<Assets<Mesh>>,
        ResMut<Assets<crate::model::ModelMaterial>>,
        ResMut<Assets<Image>>,
    )> = SystemState::new(world);
    let Ok((mut commands, mut meshes, mut materials, mut images)) = state.get_mut(world) else { return };
    let spawned = spawn_model(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &sk.model,
        (Transform::default(), Name::new("marine")),
    );
    state.apply(world);
    let lids = std::env::var("NGC_LIDS").ok().and_then(|v| v.parse::<f64>().ok());
    info!(
        "people: the Marine by the pad at x {x:.0}, y {y:.2}, z {z:.0}: built in {build_ms:.0} ms, {} mesh parts, {} vertices, {} triangles (all levels), {} skins, {} morph targets",
        spawned.meshes,
        spawned.vertices,
        spawned.triangles,
        sk.model.skins.len(),
        sk.model.morph_targets.len()
    );
    world.insert_resource(People { sk, figures, spawned, pose_ms: 0.0, posed: 0, lids });
    init_riders(world);
}

/// A Marine in a wheeled vehicle (wheeledcraft.js `figs.me`: `figure('marine')`, rotary figures.js buildMarine):
/// the figure, its entities, the vehicle.
pub struct Rider {
    car: u64,
    figure: Figure,
    spawned: Spawned,
    shown: bool,
}

/// The riders of the program's wheeled vehicles. On the main thread with the vehicles (drive.rs `Drive`).
pub struct Riders {
    list: Vec<Rider>,
    figures: HumanFigures,
    rnd: Mulberry32,
    /// `NGC_RIDERS=all`: a parked vehicle shows a Marine in its driver's seat too (a check, for a picture of his
    /// face from a free camera; the JS seats the player's own Marine only in the vehicle he is in)
    all: bool,
}

/// The figure's place in the vehicle: wheeledcraft.js `placeFig` with the seat's offset (`at.y - 0.47` for a
/// uniformed figure seated, the gun's `stand` for the gunner) and yaw (`-face * PI / 2`).
fn place(figure: &mut Figure, play: &WheeledPlay, seat: usize, figures: &mut HumanFigures, rnd: &mut Mulberry32) {
    let s = &play.sim;
    let body = (Vector3::new(s.pos[0], s.pos[1], s.pos[2]), Quaternion::new(s.q[0], s.q[1], s.q[2], s.q[3]));
    let gunner = play.gun.is_some() && play.t.gun.is_some_and(|g| play.seats.get(seat).is_some_and(|x| x.id == g.seat));
    let mut random = || rnd.next_f64();
    if let (true, Some(g)) = (gunner, play.t.gun) {
        let local = Vector3::new(g.stand[0], g.stand[1], g.stand[2]);
        vehiclefig::place_uniformed(figure, body, local, play.aim[0], "stand", figures, &mut random);
    } else {
        let st = &play.seats[seat.min(play.seats.len() - 1)];
        let local = Vector3::new(st.at[0], st.at[1] - 0.47, st.at[2]);
        let yaw = if st.face != 0.0 { -st.face * std::f64::consts::PI / 2.0 } else { 0.0 };
        vehiclefig::place_uniformed(figure, body, local, yaw, "seated", figures, &mut random);
    }
}

fn driver_seat(play: &WheeledPlay) -> usize {
    play.seats.iter().position(|s| s.role == "driver").unwrap_or(0)
}

/// One uniformed rider for each of the M151A2 and the M35A2, built at the start (the JS builds him the first time
/// he is seated: the same figure, at another moment) and seated once, so that the lazily built seated rig is in the
/// model before its entities are spawned. Hidden until [`riders`] shows him.
fn init_riders(world: &mut World) {
    let Some(drive) = world.get_non_send::<crate::drive::Drive>() else { return };
    let t = Instant::now();
    let mut figures = HumanFigures::new();
    let mut library = FigureLibrary::default();
    let mut rnd = Mulberry32::new(1980);
    let mut built = Vec::new();
    for car in &drive.cars {
        if !matches!(car.kind, crate::drive::Active::M151 | crate::drive::Active::M35) {
            continue;
        }
        let mut random = || rnd.next_f64();
        let mut figure = vehiclefig::uniformed_driver(&mut library, &mut figures, &mut random);
        place(&mut figure, &car.play, driver_seat(&car.play), &mut figures, &mut rnd);
        built.push((car.id, figure));
    }
    let build_ms = t.elapsed().as_secs_f64() * 1e3;
    let mut state: SystemState<(
        Commands,
        ResMut<Assets<Mesh>>,
        ResMut<Assets<crate::model::ModelMaterial>>,
        ResMut<Assets<Image>>,
    )> = SystemState::new(world);
    let Ok((mut commands, mut meshes, mut materials, mut images)) = state.get_mut(world) else { return };
    let built: Vec<Rider> = built
        .into_iter()
        .map(|(car, figure)| {
            let spawned = spawn_model(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &figure.model,
                (Transform::default(), Name::new("rider")),
            );
            // (hidden until seated: spawn_model gives the root its visibility)
            commands.entity(spawned.root).insert(Visibility::Hidden);
            Rider { car, figure, spawned, shown: false }
        })
        .collect();
    state.apply(world);
    let all = std::env::var("NGC_RIDERS").is_ok_and(|v| v == "all");
    info!("people: {} riders for the wheeled vehicles built in {build_ms:.0} ms", built.len());
    world.insert_non_send(Riders { list: built, figures, rnd, all });
}

/// Each frame, after the vehicles moved (wheeledcraft.js render's "people" block): the player's Marine in his seat
/// while he is in a wheeled vehicle and not looking through his own eyes (the gunner standing at the gun), nobody
/// else (`NGC_RIDERS=all`: a parked vehicle's driver too, within 260 m).
#[allow(clippy::type_complexity)]
pub fn riders(
    drive: Option<NonSend<crate::drive::Drive>>,
    active: Option<Res<crate::drive::Active>>,
    riders: Option<NonSendMut<Riders>>,
    cam: Single<&GlobalTransform, crate::MainCam>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut MeshMaterial3d<crate::model::ModelMaterial>, &mut Visibility), With<Mesh3d>>,
    mut materials: ResMut<Assets<crate::model::ModelMaterial>>,
) {
    let (Some(drive), Some(mut riders)) = (drive, riders) else { return };
    let Riders { list, figures, rnd, all, .. } = &mut *riders;
    let eye = cam.translation();
    for r in list.iter_mut() {
        let Some(car) = drive.cars.iter().find(|c| c.id == r.car) else { continue };
        let play = &car.play;
        let me = active.as_ref().is_some_and(|a| **a == car.kind);
        let p = play.sim.pos;
        let dist = eye.distance(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32));
        let near = me || dist < 260.0;
        let seat = if me {
            Some(play.seat)
        } else if *all {
            Some(driver_seat(play))
        } else {
            None
        };
        let show = near && play.exists && !(me && play.view == "first") && seat.is_some();
        if show {
            place(&mut r.figure, play, seat.unwrap_or(0), figures, rnd);
            crate::model::sync(&r.figure.model, &mut r.spawned, &mut objects, &mut parts, &mut materials);
        }
        if show != r.shown {
            r.shown = show;
            if let Ok((_, mut vis)) = objects.get_mut(r.spawned.root) {
                *vis = if show { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
}

/// Each frame: the Marine posed by the game's own pose code while the camera is near him (the gait at rest, his
/// feet on the ground, the rifle held, the blink), then his bones and the morph influences onto the entities.
pub fn animate(
    time: Res<Time>,
    people: Option<ResMut<People>>,
    ground: Res<crate::huey::Ground>,
    cam: Single<&Transform, crate::MainCam>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut MeshMaterial3d<crate::model::ModelMaterial>, &mut Visibility), With<Mesh3d>>,
    mut materials: ResMut<Assets<crate::model::ModelMaterial>>,
    mut weights: Query<&mut MeshMorphWeights>,
) {
    let Some(mut people) = people else { return };
    let people = &mut *people;
    let at = Vec3::new(MARINE_AT[0] as f32, cam.translation.y, MARINE_AT[1] as f32);
    if cam.translation.distance(at) < POSE_RANGE {
        let t = Instant::now();
        let dt = time.delta_secs_f64().clamp(1e-3, 0.05);
        {
            let mut zone = ground.0.lock().expect("ground");
            let mut sample = |sx: f64, sz: f64| zone.exact(sx, sz).max(0.0);
            soldiermodel::pose_skeleton_with_profile(
                &mut people.sk,
                &soldiermodel::make_pose(&json!({})),
                dt,
                Some(&mut sample),
                &mut people.figures,
                grip_profile(),
            );
        }
        people.pose_ms += t.elapsed().as_secs_f64() * 1e3;
        people.posed += 1;
        crate::model::sync(&people.sk.model, &mut people.spawned, &mut objects, &mut parts, &mut materials);
    }
    // (a check of the morph target: the lids held)
    if let Some(v) = people.lids {
        for (_, t) in &mut people.sk.model.morph_targets {
            t.influences.fill(v);
        }
    }
    crate::model::sync_morphs(&people.sk.model, &people.spawned, &mut weights);
}

/// For the report beside a picture.
pub fn summary(people: &People) -> String {
    format!(
        "people: the Marine by the pad ({} mesh parts, {} vertices over his levels of detail), posed in {} frames at {:.3} ms each\n",
        people.spawned.meshes,
        people.spawned.vertices,
        people.posed,
        if people.posed > 0 { people.pose_ms / people.posed as f64 } else { 0.0 }
    )
}
