//! The near ground displaced as geometry: what tessellation buys a 2019 frame, without a tessellation stage
//! (ngc/native-appgfx; findings/native-app-gfx.md section 2). wgpu has no hull or domain shader
//! (wgpu-types-29.0.4 `binding.rs` `ShaderStages`), so the dense geometry is made on the CPU and lifted on the GPU:
//!
//! - **The patch** is the zone grid's 2.5 m cells round the eye drawn once more, each cell cut into a fine grid
//!   ([`SUB`] a side) whose points lie exactly on the ground's own two triangles (the same split, the same heights,
//!   normals, colours and surface weights interpolated as the rasteriser interpolates them: ground.rs
//!   `near_point`). Undisplaced it is the plain ground to the last bit of precision, so it can lie on top of it.
//! - **The lift** is in `terrain.wgsl`'s vertex stage (its `NGC_RELIEF_PATCH` block): each point is raised along the
//!   normal by the blended scans' own height (the same layer blend the colour takes: `ground_splat_d`), up to a few
//!   centimetres (`relief_depth_g`), faded out between [`FADE`]'s two distances from the eye. Upwards only: the plain
//!   ground beneath loses the depth test (the main pass compares `GreaterEqual` and writes depth: bevy_pbr-0.19.1
//!   `render/mesh.rs`), and a boot or a wheel standing on the simulation's ground is inside the relief by at most
//!   its depth, never floating over it. Grass, clutter and the rocks stand on the simulation's height: the same.
//! - **Re-centred** when the eye leaves the middle cell by more than one cell: the fade is worked out from the
//!   eye each frame on the GPU, not from the patch's centre, so a re-centre changes nothing on screen; the fade ends
//!   inside the patch wherever the eye is between re-centres. Hidden when the eye is more than [`HIGH`] above the
//!   ground (the relief is below a pixel there).
//! - **What sees it:** the main pass only. The prepass (and with it the screen-space occlusion, the contact shadows,
//!   the rays' mask), the shadow cascades and the rays' scene see the flat ground.
//!
//! `--relief-ground s` (1 = the depths as set, 0 = off: no patch at all).

use crate::look::{GroundParams, PadData, TerrainMaterial};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, PrimitiveTopology, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use ngc_world::{ZONE_C, ZONE_E};
use std::time::Instant;

/// Fine cells per 2.5 m ground cell, a side: 32 = 7.8 cm.
const SUB: usize = 32;
/// Ground cells each way from the middle cell: 5 = a patch 27.5 m a side.
const HALF: i64 = 5;
/// The lift's fade (m from the eye): full to the first, none from the second. The eye is never nearer than
/// `HALF - 2` cells (the re-centre's slack) to the patch's edge: 7.5 m.
const FADE: [f32; 2] = [4.0, 7.0];
/// The eye's height above the ground (m) above which the patch is hidden.
const HIGH: f32 = 30.0;

/// The patch's extension of the standard material: the terrain's own bindings (the same `terrain.wgsl`, the same
/// slots) and one uniform of its own for the vertex stage.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct GroundPatchSurface {
    #[uniform(100)]
    pub pads: PadData,
    #[uniform(101)]
    pub ground: GroundParams,
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    pub ground_a: Handle<Image>,
    #[texture(104, dimension = "2d_array")]
    #[sampler(105)]
    pub ground_b: Handle<Image>,
    #[texture(106)]
    #[sampler(107)]
    pub rt_mask: Handle<Image>,
    /// x, y: the fade (m from the eye), z: the points' spacing (m), w: strength
    #[uniform(108)]
    pub patch: Vec4,
}

impl MaterialExtension for GroundPatchSurface {
    fn vertex_shader() -> ShaderRef {
        crate::look::TERRAIN_SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        crate::look::TERRAIN_SHADER.into()
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // (the prepass keeps the engine's own vertex stage: its descriptor gets the define too, and ignores it)
        descriptor.vertex.shader_defs.push("NGC_RELIEF_PATCH".into());
        Ok(())
    }
}

pub type GroundPatchMaterial = ExtendedMaterial<StandardMaterial, GroundPatchSurface>;

pub struct ReliefPlugin {
    /// `--relief-ground s`
    pub strength: f32,
}

#[derive(Resource)]
struct Patch {
    strength: f32,
    entity: Option<Entity>,
    mesh: Option<Handle<Mesh>>,
    centre: Option<(i64, i64)>,
    builds: u32,
    build_ms: f64,
    verts: usize,
}

impl Plugin for ReliefPlugin {
    fn build(&self, app: &mut App) {
        if self.strength <= 0.0 {
            return;
        }
        app.add_plugins(MaterialPlugin::<GroundPatchMaterial>::default());
        app.insert_resource(Patch {
            strength: self.strength,
            entity: None,
            mesh: None,
            centre: None,
            builds: 0,
            build_ms: 0.0,
            verts: 0,
        });
        app.add_systems(PostUpdate, follow);
        if let Ok(mut r) = REPORT.lock() {
            *r = Some(Report { strength: self.strength, builds: 0, build_ms: 0.0, verts: 0 });
        }
    }
}

/// The report's line (a `--shot` run).
pub fn summary() -> String {
    let Ok(p) = REPORT.lock() else { return String::new() };
    match p.as_ref() {
        Some(p) if p.builds > 0 => format!(
            "relief: the near ground patch {} points, built {} times at {:.2} ms each on average (--relief-ground {})\n",
            p.verts,
            p.builds,
            p.build_ms / p.builds as f64,
            p.strength
        ),
        Some(p) => format!("relief: the near ground patch never built (--relief-ground {})\n", p.strength),
        None => "relief: the near ground patch off (--relief-ground 0)\n".into(),
    }
}

/// What the report says (the report is written from a system that does not see this plugin's resource).
#[derive(Clone)]
struct Report {
    strength: f32,
    builds: u32,
    build_ms: f64,
    verts: usize,
}
static REPORT: std::sync::Mutex<Option<Report>> = std::sync::Mutex::new(None);
fn report(p: &Patch) {
    if let Ok(mut r) = REPORT.lock() {
        *r = Some(Report { strength: p.strength, builds: p.builds, build_ms: p.build_ms, verts: p.verts });
    }
}

fn cell_of(v: f32) -> i64 {
    ((v as f64 + ZONE_E) / ZONE_C).floor() as i64
}

/// Keeps the patch round the eye.
#[allow(clippy::too_many_arguments)]
fn follow(
    mut commands: Commands,
    mut patch: ResMut<Patch>,
    cam: Query<&Transform, crate::MainCam>,
    ground: Query<&MeshMaterial3d<TerrainMaterial>>,
    terrain: Res<Assets<TerrainMaterial>>,
    mut mats: ResMut<Assets<GroundPatchMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut vis: Query<&mut Visibility>,
) {
    let Some(eye) = cam.iter().next().map(|t| t.translation) else { return };
    let (ci, cj) = (cell_of(eye.x), cell_of(eye.z));
    let Some(under) = crate::ground::near_point(ci, cj) else {
        // off the zone grid (or before the ground is there)
        if let Some(e) = patch.entity
            && let Ok(mut v) = vis.get_mut(e)
        {
            *v = Visibility::Hidden;
        }
        return;
    };
    let low = eye.y - under.pos[1] < HIGH;
    if patch.entity.is_none() {
        if !low {
            return;
        }
        // the plain ground's material, its sets, pads and rays' texture, once it exists
        let Some(t) = ground.iter().next().and_then(|m| terrain.get(&m.0)) else { return };
        let tb = Instant::now();
        let Some(mesh) = build(ci, cj) else { return };
        patch.verts = mesh.count_vertices();
        let x = &t.extension;
        let mat = mats.add(GroundPatchMaterial {
            base: t.base.clone(),
            extension: GroundPatchSurface {
                pads: x.pads.clone(),
                ground: x.ground.clone(),
                ground_a: x.ground_a.clone(),
                ground_b: x.ground_b.clone(),
                rt_mask: x.rt_mask.clone(),
                patch: Vec4::new(FADE[0], FADE[1], ZONE_C as f32 / SUB as f32, patch.strength),
            },
        });
        let mesh = meshes.add(mesh);
        let e = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat),
                Transform::IDENTITY,
                NotShadowCaster,
                NoFrustumCulling,
                Visibility::Visible,
            ))
            .id();
        (patch.entity, patch.mesh, patch.centre) = (Some(e), Some(mesh), Some((ci, cj)));
        patch.builds += 1;
        patch.build_ms += tb.elapsed().as_secs_f64() * 1e3;
        report(&patch);
        return;
    }
    let (Some(e), Some(handle)) = (patch.entity, patch.mesh.clone()) else { return };
    if let Ok(mut v) = vis.get_mut(e) {
        let want = if low { Visibility::Visible } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if !low {
        return;
    }
    let stale = patch.centre.is_none_or(|(i, j)| (ci - i).abs() > 1 || (cj - j).abs() > 1);
    if !stale {
        return;
    }
    let t = Instant::now();
    if let Some(mesh) = build(ci, cj) {
        patch.verts = mesh.count_vertices();
        let _ = meshes.insert(&handle, mesh);
        patch.centre = Some((ci, cj));
        patch.builds += 1;
        patch.build_ms += t.elapsed().as_secs_f64() * 1e3;
        report(&patch);
    }
}

/// The patch round cell (ci, cj): every ground cell within [`HALF`] cut into [`SUB`] x [`SUB`].
fn build(ci: i64, cj: i64) -> Option<Mesh> {
    let side = SUB + 1;
    let cells = ((2 * HALF + 1) * (2 * HALF + 1)) as usize;
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(cells * side * side);
    let mut nor: Vec<[f32; 3]> = Vec::with_capacity(cells * side * side);
    let mut col: Vec<[f32; 4]> = Vec::with_capacity(cells * side * side);
    let mut uv0: Vec<[f32; 2]> = Vec::with_capacity(cells * side * side);
    let mut uv1: Vec<[f32; 2]> = Vec::with_capacity(cells * side * side);
    let mut idx: Vec<u32> = Vec::with_capacity(cells * SUB * SUB * 6);
    for j in cj - HALF..=cj + HALF {
        for i in ci - HALF..=ci + HALF {
            let (Some(p00), Some(p10), Some(p01), Some(p11)) = (
                crate::ground::near_point(i, j),
                crate::ground::near_point(i + 1, j),
                crate::ground::near_point(i, j + 1),
                crate::ground::near_point(i + 1, j + 1),
            ) else {
                continue;
            };
            let base = pos.len() as u32;
            for b in 0..side {
                for a in 0..side {
                    let (u, v) = (a as f32 / SUB as f32, b as f32 / SUB as f32);
                    // ground.rs's split: (00, 01, 10) and (10, 01, 11), the diagonal from 10 to 01 (u + v = 1);
                    // the fine grid's diagonals run the same way, so none crosses it
                    let (o, wu, wv, ou, ov) =
                        if u + v <= 1.0 { (&p00, u, v, &p10, &p01) } else { (&p11, 1.0 - u, 1.0 - v, &p01, &p10) };
                    let w0 = 1.0 - wu - wv;
                    let mix3 = |f: fn(&crate::ground::GroundPoint) -> [f32; 3]| {
                        let (x, y, z) = (f(o), f(ou), f(ov));
                        [0, 1, 2].map(|c| x[c] * w0 + y[c] * wu + z[c] * wv)
                    };
                    pos.push(mix3(|p| p.pos));
                    nor.push(mix3(|p| p.nor));
                    col.push([0, 1, 2, 3].map(|c| o.col[c] * w0 + ou.col[c] * wu + ov.col[c] * wv));
                    uv0.push([0, 1].map(|c| o.uv0[c] * w0 + ou.uv0[c] * wu + ov.uv0[c] * wv));
                    uv1.push([0, 1].map(|c| o.uv1[c] * w0 + ou.uv1[c] * wu + ov.uv1[c] * wv));
                }
            }
            for b in 0..SUB {
                for a in 0..SUB {
                    let k00 = base + (b * side + a) as u32;
                    let (k10, k01, k11) = (k00 + 1, k00 + side as u32, k00 + side as u32 + 1);
                    idx.extend_from_slice(&[k00, k01, k10, k10, k01, k11]);
                }
            }
        }
    }
    if idx.is_empty() {
        return None;
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv0);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uv1);
    mesh.insert_indices(Indices::U32(idx));
    Some(mesh)
}
