//! Hybrid ray tracing: a scene for rays of the program's own, and the effects that use it (`--rt`, `NGC_RT`).
//! The plan and every measurement: docs/ngc1980/findings/native-app-gfx.md.
//!
//! **The device.** wgpu 29's ray queries (`Features::EXPERIMENTAL_RAY_QUERY`, Vulkan). The program asks for nothing:
//! bevy_render 0.19.1 already asks the device for every feature its adapter has (`renderer/mod.rs`,
//! `WgpuSettingsPriority::Functionality`). Without the feature everything here switches itself off with one line in
//! the log, and the picture is the one without rays.
//!
//! **The scene.** One bottom-level structure (BLAS) per mesh asset, built once from the engine's own vertex and index
//! buffers (the mesh allocator is given `BLAS_INPUT` on its slabs when the device has ray queries: no copy of the
//! geometry is kept), and one top-level structure (TLAS) rebuilt every frame from the parts drawn with the units'
//! material (vehicles, aircraft, ships, the carrier, the built world, the flight line, cockpits, the posed Marine):
//! opaque ones, visible ones (by `InheritedVisibility`: the frustum's own culling would drop what stands behind the
//! eye and casts into the view; the levels of detail switch by visibility, so the shown one is the one traced),
//! within [`SCENE_RADIUS`] of the eye. **Left out:** the ground (it receives; its own relief's shadow is the
//! cascades'), grass, clutter and trees (alpha-tested cards; the cascades keep their shadows), the deck crew (posed
//! in the vertex shader), glass and blended surfaces, the sea, the effects.
//!
//! **The sun's shadow by rays** (`--rt shadows`, the first effect). `rt_shadow.wgsl`: one ray a pixel from the
//! depth prepass's surface to a point of the sun's disc, between the prepass and the main pass (the slot of the
//! engine's own occlusion: bevy_pbr-0.19.1 `ssao/mod.rs`). The materials that receive it (`unit.wgsl`,
//! `terrain.wgsl`) take `min(cascade, ray)` near the eye through `rtsun.wgsl`, which says why it has to be done
//! round the engine's lighting call rather than inside it.

use crate::model::ModelMaterial;
use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::camera::primitives::Aabb;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::globals::{GlobalsBuffer, GlobalsUniform};
use bevy::render::mesh::allocator::{MeshAllocator, MeshAllocatorSettings};
use bevy::render::mesh::{RenderMesh, RenderMeshBufferInfo};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    acceleration_structure, texture_2d, texture_depth_2d, texture_storage_2d, uniform_buffer,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::settings::WgpuFeatures;
use bevy::render::texture::GpuImage;
use bevy::render::view::{ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Extract, ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderSystems};
use bevy::shader::Shader;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

/// The rays' reach from the eye (m): the receivers nearer than this take the rays' shadow, fading to the cascades
/// over its last quarter. (`rtsun.wgsl` `RT_RANGE` is the same number.)
pub const RANGE: f32 = 150.0;
/// The longest shadow ray (m): a 20 m house throws a 45 m shadow with the sun 24 degrees up.
const MAX_RAY: f32 = 120.0;
/// Parts further than this from the eye (by their bounds) are left out of the scene: no ray from a receiver within
/// [`RANGE`] reaches them.
const SCENE_RADIUS: f32 = RANGE + MAX_RAY + 30.0;
/// The occlusion rays: their length (m), their reach from the eye (m; `rtsun.wgsl` `RT_AO_RANGE`), rays a pixel.
const AO_LENGTH: f32 = 1.0;
const AO_REACH: f32 = 40.0;
const AO_RAYS: f32 = 2.0;
/// The reflections' rays: how far they go (m), and the scene's reach from the eye when they are on (the far shore
/// and the carrier seen across the water).
const REFL_LENGTH: f32 = 3000.0;
const REFL_SCENE: f32 = 3200.0;
/// The reflections' own ground: the zone's heights on a grid this coarse (m). The drawn ground (6 million
/// vertices on a 2.5 m grid) would be 12 million triangles of BLAS for a reflection seen through waves.
const GROUND_CELL: f64 = 20.0;
/// The ground's colour for a reflection that meets it (linear: grass and soil).
const GROUND_ALBEDO: [f32; 3] = [0.07, 0.09, 0.045];
/// The instance masks: what a shadow or occlusion ray sees (the units' material), what only a reflection does.
const MASK_UNITS: u8 = 1;
const MASK_GROUND: u8 = 2;
/// The sun's angular radius (rad): 0.53 degrees across.
const SUN_RADIUS: f32 = 0.004_63;
/// The rays' texture is this large whatever the window (4K: 33 MB); a larger view runs without rays.
pub const MASK_W: u32 = 3840;
pub const MASK_H: u32 = 2160;

const SHADOW_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0101");
const RTSUN_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0102");

/// The switch when neither `--rt` nor `NGC_RT` gives one.
pub const DEFAULT: &str = "off";

/// What `--rt` / `NGC_RT` asked for (comma-separated: `shadows`; `off` for none; `on` for every effect built).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RtSwitch {
    pub shadows: bool,
    pub ao: bool,
    pub reflections: bool,
    /// `show`: the rays' own shadow tinted red in the picture (a check of where they add to the cascades)
    pub show: bool,
}

impl RtSwitch {
    pub fn parse(s: &str) -> Self {
        let mut r = RtSwitch::default();
        for w in s.split(',').map(str::trim) {
            match w {
                "on" | "all" => (r.shadows, r.ao, r.reflections) = (true, true, true),
                "reflections" | "refl" => r.reflections = true,
                "shadows" => r.shadows = true,
                "ao" => r.ao = true,
                "show" => r.show = true,
                _ => {}
            }
        }
        r
    }

    fn any(&self) -> bool {
        self.shadows || self.ao || self.reflections
    }
}

/// The rays' texture, read by the materials: set by [`RtPlugin`] before anything is spawned.
pub struct RtLook {
    pub mask: Handle<Image>,
    /// what the sea's reflection rays met (rgb: its light; a: the frame's stamp, 0 = nothing met)
    pub refl: Handle<Image>,
}

static LOOK: OnceLock<RtLook> = OnceLock::new();

/// For the report beside a picture: the scene's size last frame and the CPU's cost of keeping it.
static ON: AtomicBool = AtomicBool::new(false);
static INSTANCES: AtomicU64 = AtomicU64::new(0);
static BLAS_N: AtomicU64 = AtomicU64::new(0);
static TRIANGLES: AtomicU64 = AtomicU64::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static MICROS: AtomicU64 = AtomicU64::new(0);
static EXTRACT_MICROS: AtomicU64 = AtomicU64::new(0);

/// The rays' line in the report beside a picture (and the GPU's time per pass with `--gputime`).
pub fn summary() -> String {
    let gpu = GPU.lock().map(|g| g.clone()).unwrap_or_default();
    let gpu = if gpu.is_empty() { String::new() } else { format!("gpu ms per pass (averages): {gpu}\n") };
    gpu + &rays_summary()
}

fn rays_summary() -> String {
    if !ON.load(Ordering::Relaxed) {
        return "rays: off\n".into();
    }
    let frames = FRAMES.load(Ordering::Relaxed).max(1);
    format!(
        "rays: {} instances in the scene (last frame), {} BLAS of {} triangles; on the CPU {:.3} ms a frame to gather the scene (main thread) and {:.3} ms to build it (render thread) over {} frames\n",
        INSTANCES.load(Ordering::Relaxed),
        BLAS_N.load(Ordering::Relaxed),
        TRIANGLES.load(Ordering::Relaxed),
        EXTRACT_MICROS.load(Ordering::Relaxed) as f64 / 1e3 / frames as f64,
        MICROS.load(Ordering::Relaxed) as f64 / 1e3 / frames as f64,
        frames
    )
}

/// The rays' texture: what every receiving material binds (a 1-texel stand-in when the plugin is not added).
pub fn look() -> &'static RtLook {
    LOOK.get().expect("RtPlugin is added before any material is made")
}

pub struct RtPlugin {
    pub switch: RtSwitch,
    /// `--gputime`: the engine's GPU timestamps on every pass (bevy_render `RenderDiagnosticsPlugin`), their
    /// averages in the report beside a picture
    pub gputime: bool,
}

/// The GPU's time per pass, for the report (`--gputime`).
static GPU: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn collect_gpu(store: Res<bevy::diagnostic::DiagnosticsStore>) {
    let mut lines: Vec<(String, f64)> = store
        .iter()
        .filter_map(|d| {
            let p = d.path().as_str();
            let name = p.strip_prefix("render/")?.strip_suffix("/elapsed_gpu")?;
            Some((name.to_string(), d.average()?))
        })
        .collect();
    lines.sort_by(|a, b| b.1.total_cmp(&a.1));
    let text: Vec<String> = lines.iter().take(24).map(|(n, ms)| format!("{n} {ms:.3}")).collect();
    if let Ok(mut g) = GPU.lock() {
        *g = text.join(", ");
    }
}

impl Plugin for RtPlugin {
    fn build(&self, app: &mut App) {
        let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
        let _ = shaders.insert(&RTSUN_SHADER, Shader::from_wgsl(include_str!("rtsun.wgsl"), "ngc1980/rtsun.wgsl"));
        let _ =
            shaders.insert(&SHADOW_SHADER, Shader::from_wgsl(include_str!("rt_shadow.wgsl"), "ngc1980/rt_shadow.wgsl"));
        // the rays' texture: storage for the pass, sampled by the materials (`textureLoad` at the pixel)
        // (wgpu clears a texture before its first use: alpha 0 matches no frame's stamp, so until the pass has run
        // every material keeps the engine's own shadow; without rays one texel of zeros, never matched either)
        let mut image = if self.switch.any() {
            Image::new_uninit(
                Extent3d { width: MASK_W, height: MASK_H, depth_or_array_layers: 1 },
                TextureDimension::D2,
                TextureFormat::Rgba8Unorm,
                RenderAssetUsages::RENDER_WORLD,
            )
        } else {
            Image::new_fill(
                Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                TextureDimension::D2,
                &[0, 0, 0, 0],
                TextureFormat::Rgba8Unorm,
                RenderAssetUsages::RENDER_WORLD,
            )
        };
        image.texture_descriptor.usage =
            TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let (rw, rh) = if self.switch.reflections { (MASK_W, MASK_H) } else { (1, 1) };
        let mut refl = Image::new_fill(
            Extent3d { width: rw, height: rh, depth_or_array_layers: 1 },
            TextureDimension::D2,
            &[0; 8],
            TextureFormat::Rgba16Float,
            RenderAssetUsages::RENDER_WORLD,
        );
        refl.texture_descriptor.usage =
            TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let mask = images.add(image);
        let refl = images.add(refl);
        let _ = LOOK.set(RtLook { mask: mask.clone(), refl: refl.clone() });
        app.insert_resource(RtMask(mask, refl));
        if self.gputime {
            app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin).add_systems(Last, collect_gpu);
        }
        if self.switch.reflections {
            app.add_systems(PostStartup, ground_for_rays);
        }
    }

    fn finish(&self, app: &mut App) {
        if !self.switch.any() {
            info!("rays: off (--rt shadows to switch them on)");
            return;
        }
        let mask = app.world().resource::<RtMask>().clone();
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        let device = render_app.world().resource::<RenderDevice>();
        if !device.features().contains(WgpuFeatures::EXPERIMENTAL_RAY_QUERY) {
            warn!("rays: the device has no ray queries (wgpu EXPERIMENTAL_RAY_QUERY, Vulkan only): ray tracing off");
            return;
        }
        // the engine's mesh buffers become readable by the BLAS builds (the allocator is made from these settings at
        // `RenderStartup`, after every plugin's `finish`: bevy_render-0.19.1 `init_gpu_resource`)
        render_app.world_mut().resource_mut::<MeshAllocatorSettings>().extra_buffer_usages |= BufferUsages::BLAS_INPUT;
        info!(
            "rays: on (shadows {}, occlusion {}, reflections {}): the sun's shadow by rays within {RANGE} m, rays up to {MAX_RAY} m, scene within {SCENE_RADIUS} m; occlusion {AO_RAYS} rays of {AO_LENGTH} m within {AO_REACH} m; reflections on the sea up to {REFL_LENGTH} m",
            self.switch.shadows, self.switch.ao, self.switch.reflections
        );
        ON.store(true, Ordering::Relaxed);
        render_app
            .insert_resource(mask)
            .insert_resource(RtParamsCpu {
                shadows: self.switch.shadows,
                ao: self.switch.ao,
                reflections: self.switch.reflections,
                show: self.switch.show,
            })
            .init_resource::<RtFrame>()
            .init_resource::<RtScene>()
            .init_gpu_resource::<RtPipeline>()
            .add_systems(ExtractSchedule, extract_scene)
            .add_systems(Render, build_scene.in_set(RenderSystems::PrepareResources))
            .add_systems(Core3d, trace.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass));
    }
}

/// The reflections' ground (a mesh no entity draws: the engine still uploads it, and its BLAS is built from that).
#[derive(Resource, Clone)]
struct RtGround(Handle<Mesh>);

/// The zone's ground on a [`GROUND_CELL`] grid, for the reflection rays only.
fn ground_for_rays(mut commands: Commands, ground: Option<Res<crate::huey::Ground>>, mut meshes: ResMut<Assets<Mesh>>) {
    let Some(ground) = ground else { return };
    let Ok(mut zone) = ground.0.lock() else { return };
    let t = Instant::now();
    let e = ngc_world::ZONE_E;
    let n = (2.0 * e / GROUND_CELL).round() as usize + 1;
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            let (x, z) = (-e + i as f64 * GROUND_CELL, -e + j as f64 * GROUND_CELL);
            pos.push([x as f32, zone.exact(x, z) as f32, z as f32]);
        }
    }
    let mut idx: Vec<u32> = Vec::with_capacity((n - 1) * (n - 1) * 6);
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = (j * n + i) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_indices(bevy::mesh::Indices::U32(idx));
    info!(
        "rays: the reflections' ground, {n} x {n} points at {GROUND_CELL} m, in {:.0} ms",
        t.elapsed().as_secs_f64() * 1e3
    );
    commands.insert_resource(RtGround(meshes.add(mesh)));
}

#[derive(Resource, Clone)]
struct RtMask(Handle<Image>, Handle<Image>);

#[derive(Resource, Clone, Copy)]
struct RtParamsCpu {
    shadows: bool,
    ao: bool,
    reflections: bool,
    show: bool,
}

/// This frame's ray scene as the main world has it.
#[derive(Resource, Default)]
struct RtFrame {
    /// mesh, transform, the colour a reflection gives it (sRGB 8 bits a channel), the instance mask
    instances: Vec<(AssetId<Mesh>, [f32; 12], u32, u8)>,
    sun: Vec3,
    /// the sun's light on a surface facing it (linear rgb times lux)
    sun_light: Vec3,
    eye: Vec3,
    have_sun: bool,
    /// parts looked at / taken / left out as not opaque
    seen: u32,
    far: u32,
}

/// The acceleration structures.
#[derive(Resource, Default)]
struct RtScene {
    blas: HashMap<AssetId<Mesh>, Blas>,
    /// meshes a BLAS cannot be built from (not triangles, the position not first), reported once
    refused: HashSet<AssetId<Mesh>>,
    tlas: Option<Tlas>,
    capacity: u32,
    /// the TLAS holds this frame's instances
    ready: bool,
    triangles: u64,
    frames: u32,
}

fn extract_scene(
    mut frame: ResMut<RtFrame>,
    parts: Extract<
        Query<
            (&Mesh3d, &MeshMaterial3d<ModelMaterial>, &GlobalTransform, &InheritedVisibility, Option<&Aabb>),
            Without<NotShadowCaster>,
        >,
    >,
    ground: Extract<Option<Res<RtGround>>>,
    materials: Extract<Res<Assets<ModelMaterial>>>,
    cams: Extract<Query<&GlobalTransform, crate::MainCam>>,
    suns: Extract<Query<(&GlobalTransform, &DirectionalLight)>>,
    params: Res<RtParamsCpu>,
    mut seen_mats: Local<(u32, HashMap<AssetId<ModelMaterial>, Option<u32>>)>,
) {
    let t0 = Instant::now();
    let f = &mut *frame;
    f.instances.clear();
    f.seen = 0;
    f.far = 0;
    let Some(eye) = cams.iter().next().map(|t| t.translation()) else {
        return;
    };
    f.eye = eye;
    match suns.iter().next() {
        // (the light shines along its forward axis: the sun is behind it)
        Some((t, light)) => {
            f.sun = t.back().as_vec3();
            f.sun_light = light.color.to_linear().to_vec3() * light.illuminance;
            f.have_sun = true;
        }
        None => f.have_sun = false,
    }
    let reach = if params.reflections { REFL_SCENE } else { SCENE_RADIUS };
    // per material: opaque, and its colour for a reflection (kept between frames, looked at afresh every 300)
    seen_mats.0 += 1;
    if seen_mats.0.is_multiple_of(300) {
        seen_mats.1.clear();
    }
    let seen_mats = &mut seen_mats.1;
    let pack = |c: [f32; 3]| -> u32 {
        let e = |v: f32| (bevy::color::Srgba::gamma_function(v.clamp(0.0, 1.0)) * 255.0).round() as u32;
        e(c[0]) | (e(c[1]) << 8) | (e(c[2]) << 16)
    };
    let push = |f: &mut RtFrame, mesh: &Mesh3d, at: &GlobalTransform, aabb: Option<&Aabb>, colour: u32, mask: u8| {
        let a = at.affine();
        // bounds: the mesh's box round its centre, its largest extent scaled by the part's largest scale
        let (centre, radius) = match aabb {
            Some(b) => {
                let s = a.matrix3.x_axis.length().max(a.matrix3.y_axis.length()).max(a.matrix3.z_axis.length());
                (a.transform_point3(Vec3::from(b.center)), Vec3::from(b.half_extents).length() * s)
            }
            None => (a.translation.into(), 0.0),
        };
        if centre.distance(eye) - radius > reach {
            f.far += 1;
            return;
        }
        let (x, y, z, t) = (a.matrix3.x_axis, a.matrix3.y_axis, a.matrix3.z_axis, a.translation);
        // 3 x 4, rows, row-major (wgpu `TlasInstance::transform`)
        let m = [x.x, y.x, z.x, t.x, x.y, y.y, z.y, t.y, x.z, y.z, z.z, t.z];
        f.instances.push((mesh.id(), m, colour, mask));
    };
    for (mesh, mat, at, vis, aabb) in &parts {
        if !vis.get() {
            continue;
        }
        f.seen += 1;
        let colour = *seen_mats.entry(mat.id()).or_insert_with(|| {
            let m = materials.get(mat.id())?;
            // (the blue channel's lowest bit is the ground's mark: a unit never carries it)
            matches!(m.base.alpha_mode, AlphaMode::Opaque)
                .then(|| pack(m.base.base_color.to_linear().to_f32_array_no_alpha()) & !0x1_0000)
        });
        let Some(colour) = colour else { continue };
        push(f, mesh, at, aabb, colour, MASK_UNITS);
    }
    // the ground, for the reflections only (the shadows and the occlusion leave it to the cascades and the screen)
    if params.reflections
        && let Some(g) = ground.as_ref()
    {
        let m = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        f.instances.push((g.0.id(), m, pack(GROUND_ALBEDO) | 0x1_0000, MASK_GROUND));
    }
    EXTRACT_MICROS.fetch_add(t0.elapsed().as_micros() as u64, Ordering::Relaxed);
}

/// The BLAS of every mesh that has none yet (from the engine's buffers), then this frame's TLAS: one command
/// buffer, submitted before the frame's own (the mesh data written this frame is on the GPU by then).
fn build_scene(
    mut scene: ResMut<RtScene>,
    frame: Res<RtFrame>,
    meshes: Res<RenderAssets<RenderMesh>>,
    allocator: Res<MeshAllocator>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let t0 = Instant::now();
    let scene = &mut *scene;
    scene.ready = false;
    scene.frames += 1;
    // a mesh the engine dropped: its BLAS goes too
    scene.blas.retain(|id, _| meshes.get(*id).is_some());

    // ---- the BLAS still missing (at most ~4 million triangles a frame: the first frames carry the whole world)
    struct Pending<'a> {
        id: AssetId<Mesh>,
        size: BlasTriangleGeometrySizeDescriptor,
        vbuf: &'a Buffer,
        first_vertex: u32,
        stride: u64,
        ibuf: Option<(&'a Buffer, u32)>,
    }
    let mut pending: Vec<Pending> = Vec::new();
    let mut budget: u64 = 4_000_000;
    let mut queued: HashSet<AssetId<Mesh>> = HashSet::default();
    for (id, ..) in &frame.instances {
        if scene.blas.contains_key(id) || scene.refused.contains(id) || queued.contains(id) {
            continue;
        }
        let Some(rm) = meshes.get(*id) else { continue };
        let Some(vs) = allocator.mesh_vertex_slice(id) else { continue };
        let layout = rm.layout.0.layout();
        let pos_first = rm.layout.0.attribute_ids().first() == Some(&Mesh::ATTRIBUTE_POSITION.id)
            && layout.attributes.first().is_some_and(|a| a.offset == 0 && a.format == VertexFormat::Float32x3);
        if rm.primitive_topology() != PrimitiveTopology::TriangleList || !pos_first {
            scene.refused.insert(*id);
            continue;
        }
        let (ibuf, index_format, index_count, tris) = match &rm.buffer_info {
            RenderMeshBufferInfo::Indexed { count, index_format } => {
                let Some(is) = allocator.mesh_index_slice(id) else { continue };
                (Some((is.buffer, is.range.start)), Some(*index_format), Some(*count), *count as u64 / 3)
            }
            RenderMeshBufferInfo::NonIndexed => (None, None, None, rm.vertex_count as u64 / 3),
        };
        if tris == 0 {
            scene.refused.insert(*id);
            continue;
        }
        if tris > budget && !pending.is_empty() {
            break;
        }
        budget = budget.saturating_sub(tris);
        scene.triangles += tris;
        queued.insert(*id);
        pending.push(Pending {
            id: *id,
            size: BlasTriangleGeometrySizeDescriptor {
                vertex_format: VertexFormat::Float32x3,
                vertex_count: rm.vertex_count,
                index_format,
                index_count,
                flags: AccelerationStructureGeometryFlags::OPAQUE,
            },
            vbuf: vs.buffer,
            first_vertex: vs.range.start,
            stride: layout.array_stride,
            ibuf,
        });
    }
    let wgpu = device.wgpu_device();
    let mut built: Vec<(AssetId<Mesh>, Blas)> = Vec::with_capacity(pending.len());
    for p in &pending {
        let blas = wgpu.create_blas(
            &CreateBlasDescriptor {
                label: Some("ngc rt blas"),
                flags: AccelerationStructureFlags::PREFER_FAST_TRACE,
                update_mode: AccelerationStructureUpdateMode::Build,
            },
            BlasGeometrySizeDescriptors::Triangles { descriptors: vec![p.size.clone()] },
        );
        built.push((p.id, blas));
    }
    let entries: Vec<BlasBuildEntry> = pending
        .iter()
        .zip(&built)
        .map(|(p, (_, blas))| BlasBuildEntry {
            blas,
            geometry: BlasGeometries::TriangleGeometries(vec![BlasTriangleGeometry {
                size: &p.size,
                vertex_buffer: p.vbuf,
                first_vertex: p.first_vertex,
                vertex_stride: p.stride,
                index_buffer: p.ibuf.map(|(b, _)| &**b),
                first_index: p.ibuf.map(|(_, f)| f),
                transform_buffer: None,
                transform_buffer_offset: None,
            }]),
        })
        .collect();

    // ---- the TLAS: this frame's instances whose BLAS exists (or is built in this same call)
    let n_want = frame.instances.len() as u32;
    if scene.tlas.is_none() || scene.capacity < n_want.max(1) {
        let capacity = (n_want.max(1024)).next_power_of_two();
        scene.tlas = Some(wgpu.create_tlas(&CreateTlasDescriptor {
            label: Some("ngc rt tlas"),
            max_instances: capacity,
            flags: AccelerationStructureFlags::PREFER_FAST_TRACE,
            update_mode: AccelerationStructureUpdateMode::Build,
        }));
        scene.capacity = capacity;
    }
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("ngc rt build") });
    {
        let new: HashMap<AssetId<Mesh>, usize> = built.iter().enumerate().map(|(i, (id, _))| (*id, i)).collect();
        let instances: Vec<TlasInstance> = frame
            .instances
            .iter()
            .filter_map(|(id, m, colour, mask)| {
                let blas = scene.blas.get(id).or_else(|| new.get(id).map(|&i| &built[i].1))?;
                Some(TlasInstance::new(blas, *m, *colour, *mask))
            })
            .collect();
        let tlas = scene.tlas.as_mut().expect("made above");
        let cap = scene.capacity as usize;
        let n = instances.len().min(cap);
        let slots = tlas.get_mut_slice(0..cap).expect("the TLAS's own size");
        for (slot, inst) in slots.iter_mut().zip(instances.into_iter().map(Some).chain(std::iter::repeat(None))) {
            *slot = inst;
        }
        encoder.build_acceleration_structures(entries.iter(), std::iter::once(&*tlas));
        if scene.frames % 600 == 1 || !pending.is_empty() {
            debug!(
                "rays: {} parts visible, {} in the scene, {} too far; {} BLAS ({} built now), {} triangles",
                frame.seen,
                n,
                frame.far,
                scene.blas.len() + built.len(),
                built.len(),
                scene.triangles
            );
        }
    }
    drop(entries);
    queue.submit([encoder.finish()]);
    for (id, blas) in built {
        scene.blas.insert(id, blas);
    }
    scene.ready = frame.have_sun;
    INSTANCES.store(frame.instances.len() as u64, Ordering::Relaxed);
    BLAS_N.store(scene.blas.len() as u64, Ordering::Relaxed);
    TRIANGLES.store(scene.triangles, Ordering::Relaxed);
    FRAMES.fetch_add(1, Ordering::Relaxed);
    MICROS.fetch_add(t0.elapsed().as_micros() as u64, Ordering::Relaxed);
}

/// The pass's pipeline and its bind group's layout.
#[derive(Resource)]
struct RtPipeline {
    layout: BindGroupLayoutDescriptor,
    pipeline: CachedComputePipelineId,
}

impl FromWorld for RtPipeline {
    fn from_world(world: &mut World) -> Self {
        let layout = BindGroupLayoutDescriptor::new(
            "ngc_rt_shadow_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::COMPUTE,
                (
                    uniform_buffer::<ViewUniform>(true),
                    uniform_buffer::<GlobalsUniform>(false),
                    texture_depth_2d(),
                    texture_2d(TextureSampleType::Float { filterable: false }),
                    acceleration_structure(),
                    texture_storage_2d(TextureFormat::Rgba8Unorm, StorageTextureAccess::WriteOnly),
                    uniform_buffer::<RtParams>(false),
                    texture_storage_2d(TextureFormat::Rgba16Float, StorageTextureAccess::WriteOnly),
                ),
            ),
        );
        let pipeline = world.resource::<PipelineCache>().queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("ngc_rt_shadow".into()),
            layout: vec![layout.clone()],
            shader: SHADOW_SHADER,
            entry_point: Some("trace".into()),
            ..default()
        });
        RtPipeline { layout, pipeline }
    }
}

/// `rt_shadow.wgsl`'s `RtParams`.
#[derive(ShaderType, Clone, Copy)]
struct RtParams {
    sun: Vec4,
    p0: Vec4,
    p1: Vec4,
    /// xyz: the sun's light (linear rgb times lux), w: the reflections' length (m; 0 = off)
    p2: Vec4,
}

/// The rays, for the camera's view: between the prepass and the main pass.
fn trace(
    view: ViewQuery<(&ExtractedCamera, &ViewPrepassTextures, &ViewUniformOffset)>,
    pipe: Res<RtPipeline>,
    cache: Res<PipelineCache>,
    scene: Res<RtScene>,
    frame: Res<RtFrame>,
    params: Res<RtParamsCpu>,
    mask: Res<RtMask>,
    images: Res<RenderAssets<GpuImage>>,
    view_uniforms: Res<ViewUniforms>,
    globals: Res<GlobalsBuffer>,
    mut ctx: RenderContext,
) {
    let (camera, prepass, offset) = view.into_inner();
    let (Some(size), Some(pipeline), Some(tlas), Some(depth), Some(normal), Some(target)) = (
        camera.physical_viewport_size,
        cache.get_compute_pipeline(pipe.pipeline),
        scene.tlas.as_ref().filter(|_| scene.ready),
        prepass.depth_view(),
        prepass.normal_view(),
        images.get(&mask.0),
    ) else {
        return;
    };
    let Some(refl) = images.get(&mask.1) else {
        return;
    };
    if size.x > MASK_W || size.y > MASK_H {
        return;
    }
    let (Some(view_binding), Some(globals_binding)) = (view_uniforms.uniforms.binding(), globals.buffer.binding())
    else {
        return;
    };
    let p = RtParams {
        sun: frame.sun.extend(SUN_RADIUS),
        p0: Vec4::new(MAX_RAY, RANGE, if params.shadows { 1.0 } else { 0.0 }, if params.show { 1.0 } else { 0.0 }),
        p1: Vec4::new(if params.ao { AO_LENGTH } else { 0.0 }, AO_REACH, AO_RAYS, 0.0),
        p2: frame.sun_light.extend(if params.reflections { REFL_LENGTH } else { 0.0 }),
    };
    let mut bytes = encase::UniformBuffer::new(Vec::<u8>::new());
    bytes.write(&p).expect("the rays' parameters");
    let device = ctx.render_device().clone();
    let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("ngc rt params"),
        contents: bytes.as_ref(),
        usage: BufferUsages::UNIFORM,
    });
    let bind = device.create_bind_group(
        "ngc_rt_shadow",
        &cache.get_bind_group_layout(&pipe.layout),
        &BindGroupEntries::sequential((
            view_binding,
            globals_binding,
            depth,
            normal,
            tlas.as_binding(),
            &target.texture_view,
            buffer.as_entire_binding(),
            &refl.texture_view,
        )),
    );
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let span = diagnostics.time_span(ctx.command_encoder(), "ngc_rt");
    let encoder = ctx.command_encoder();
    let mut pass =
        encoder.begin_compute_pass(&ComputePassDescriptor { label: Some("ngc_rt_shadow"), timestamp_writes: None });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind, &[offset.offset]);
    pass.dispatch_workgroups(size.x.div_ceil(8), size.y.div_ceil(8), 1);
    drop(pass);
    span.end(ctx.command_encoder());
}
