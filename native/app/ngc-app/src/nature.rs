//! Trees on the islands: renderkit/nature.js as the native program draws it.
//!
//! What is ported and tested lives in `ngc_models_world`: the species' meshes at three levels (`nature::tree_geo`),
//! the leaf atlas as a drawing (`nature::draw_leaf_atlas`), each tree's pose and colour from its place
//! (`natureplace::Forest::add`), and the shader's maths (`natureshader`). This module puts them on screen.
//!
//! **Departures from the JS, each because the engine does the job itself:**
//! - The JS keeps sixteen instanced sets and refills them as the camera moves (which trees are in the detail, mid
//!   and far set, inside the view cone), and its shader lets a pixel through by a screen-door mask per set. Here a
//!   tree is three entities, one per level, each with the engine's `VisibilityRange` at the JS's distances
//!   (`uNatLod`: detail to 200..320 m, mid to 410..630 m, the lite mesh beyond): the engine cross-fades them with
//!   its own dither and culls by its own frustum. Nothing is refilled.
//! - A tree's pose (`aP`, `aR`) is its entity's transform; its colour (`aC`) and seed travel in the mesh tag
//!   (8 bits each: colour in steps of 1.5 / 255, the seed in 256 steps).
//! - The leaf cards are cut out by an alpha test, not alpha-to-coverage (the program anti-aliases over time, not
//!   by multisampling).
//!
//! The wind is the JS's (`natureshader::nat_wind`), in a vertex stage of our own in the picture and in the depth
//! and shadow passes; its clock is the engine's, which does not stop (there is no pause yet).
//!
//! **Where the trees and the scrub stand** is main.js's host code, ported and golden-tested as
//! `ngc_world::naturehost` (`zone_trees`, `NatureHost::build_shrubs`): the JS's own 9,600 trees and 6,000
//! bushes, on main.js's ground (`ngc_war::SimZone`: islandH with the pads, cave aprons and landing hards), which
//! is the ground the program draws and flies over.
//!
//! The villages' own trees (gardens, hedgerows: `ChunkGeo::vtrees`, which world.rs collects) are sources of the
//! same forest, drawn at the detail and mid levels as the scrub is.
//!
//! **Not here yet:** the ground clutter, the rock outcrops, the wild chunks' forests, felling; the scrub does not
//! yet keep off the war's structures (there is no war in the program: the JS plants it on the first frame with
//! one).

use crate::canvas::Draw2d;
use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::camera::visibility::VisibilityRange;
use bevy::mesh::{MeshTag, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};
use ngc_canvas::Ctx2d;
use ngc_models_world::nature::{LEAF_ATLAS, Level, draw_leaf_atlas, leaf_atlas_finish, nature_tier, tree_geo};
use ngc_models_world::natureplace::Forest;
use ngc_models_world::natureshader::nat_rot;
use ngc_war::SimZone;
use ngc_war::landinghard::on_hard;
use ngc_world::ISLANDS;
use ngc_world::forest::SCRUB;
use ngc_world::naturehost::{KeepBase, KeepPad, NatureGround, NatureHost, ZoneKeep, zone_tree_source, zone_trees};
use ngc_world::solid::SPart;
use std::time::Instant;

const NATURE_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0004");
const NATURE_PREPASS_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0005");

/// The uniforms of `nature.wgsl`.
#[derive(ShaderType, Debug, Clone, Copy, Default)]
pub struct NatureParams {
    /// x: `uNatGain` (1.4 trees and bushes, 1.5 rocks, 1.9 grass); y: 1 for the clutter (it shrinks into the ground
    /// with distance); z: the clutter's radius (`uClutR`, m); w: 1 for grass (the tuft takes the ground's grass colour)
    pub p0: Vec4,
    /// rgb: the ground's grass colour (grass only)
    pub p1: Vec4,
}

/// The extension of the standard material for trees: the leaf atlas and the gain. Bindless, as every extension
/// for something drawn in numbers must be (look.rs `UnitSurface` says why).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
#[data(50, NatureParams, binding_array(101))]
#[bindless(index_table(range(50..53), binding(100)))]
pub struct NatureSurface {
    pub params: NatureParams,
    #[texture(51)]
    #[sampler(52)]
    pub atlas: Handle<Image>,
}

impl From<&NatureSurface> for NatureParams {
    fn from(s: &NatureSurface) -> Self {
        s.params
    }
}

impl MaterialExtension for NatureSurface {
    // the wind moves the vertices, in the picture and in the depth and shadow passes alike
    fn vertex_shader() -> ShaderRef {
        NATURE_SHADER.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        NATURE_PREPASS_SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        NATURE_SHADER.into()
    }
    // the depth and shadow passes cut the leaf cards out as the picture does
    fn prepass_fragment_shader() -> ShaderRef {
        NATURE_PREPASS_SHADER.into()
    }
}

pub type NatureMaterial = ExtendedMaterial<StandardMaterial, NatureSurface>;

pub struct NaturePlugin;

impl Plugin for NaturePlugin {
    fn build(&self, app: &mut App) {
        let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
        let _ = shaders.insert(&NATURE_SHADER, Shader::from_wgsl(include_str!("nature.wgsl"), "ngc1980/nature.wgsl"));
        let _ = shaders.insert(
            &NATURE_PREPASS_SHADER,
            Shader::from_wgsl(include_str!("nature_prepass.wgsl"), "ngc1980/nature_prepass.wgsl"),
        );
        app.add_plugins(MaterialPlugin::<NatureMaterial>::default());
    }
}

/// A nature mesh for the engine. The seven attributes of `Builder::geometry()` in the engine's standard slots:
/// position, normal; the vertex colour with `aCard` as its alpha; `aLUv` (the leaf atlas) as the first UV set;
/// `aSway` and `aLeaf` as the second.
fn mesh_of(kind: u8, level: Level) -> (Mesh, usize) {
    mesh_from(&tree_geo(kind, level).geometry())
}

/// The same for any nature geometry (the clutter's meshes too).
pub fn mesh_from(g: &ngc_geo::BufferGeometry) -> (Mesh, usize) {
    let f = |name: &str, n: usize| -> Vec<Vec<f32>> {
        let a = g.attribute(name).unwrap_or_else(|| panic!("a nature mesh has {name}"));
        (0..a.count()).map(|i| (0..n).map(|k| a.get_component(i, k) as f32).collect()).collect()
    };
    let (pos, nor, col) = (f("position", 3), f("normal", 3), f("color", 3));
    let (sway, leaf, luv, card) = (f("aSway", 1), f("aLeaf", 1), f("aLUv", 2), f("aCard", 1));
    let n = pos.len();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos.iter().map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor.iter().map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>());
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        (0..n).map(|i| [col[i][0], col[i][1], col[i][2], card[i][0]]).collect::<Vec<[f32; 4]>>(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, luv.iter().map(|p| [p[0], p[1]]).collect::<Vec<[f32; 2]>>());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, (0..n).map(|i| [sway[i][0], leaf[i][0]]).collect::<Vec<[f32; 2]>>());
    (mesh, n / 3)
}

/// The leaf atlas: the ported drawing rasterised, then the JS's pass over the pixels. A data texture as in the JS:
/// not flipped, no colour space, mipmapped, anisotropy 4.
fn leaf_atlas(draw: &Draw2d) -> Image {
    let mut g = Ctx2d::new(LEAF_ATLAS.width, LEAF_ATLAS.height);
    draw_leaf_atlas(&mut g);
    let mut t = draw.texture(LEAF_ATLAS.name, g.tape(), false, false);
    let mut px = t.data.to_vec();
    leaf_atlas_finish(&mut px);
    t.data = px.into();
    t.flip_y = false;
    t.anisotropy = LEAF_ATLAS.anisotropy;
    crate::model::image_of(&t)
}

/// The leaf atlas, for whoever else draws nature (clutter.rs).
#[derive(Resource)]
pub struct NatureAtlas(pub Handle<Image>);

/// A nature material: the standard material as three's Lambert would look, and the extension's parameters.
pub fn material(atlas: Handle<Image>, p0: Vec4, p1: Vec4) -> NatureMaterial {
    NatureMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            // three's Lambert: a matt surface with no highlight to speak of
            perceptual_roughness: 0.95,
            reflectance: 0.2,
            // the cards show both faces; trunks and hulls drop their back faces in the shader
            double_sided: true,
            cull_mode: None,
            // (the shaders cut the cards out themselves; the mode makes the depth and shadow passes run them)
            alpha_mode: AlphaMode::Mask(0.3),
            ..default()
        },
        extension: NatureSurface { params: NatureParams { p0, p1 }, atlas },
    }
}

/// An instance's pose and tag from its record (`aP` x y z scale, `aR` yaw tilt-x tilt-z seed) and colour (`aC`):
/// natRot(aR) as the rotation, the colour (0..1.5 in 8 bits a channel) and the seed (8 bits) as the mesh's tag.
pub fn instance(rec: &[f32], col: &[f32]) -> (Transform, MeshTag) {
    let rot = nat_rot([rec[4] as f64, rec[5] as f64, rec[6] as f64, rec[7] as f64]);
    let cols = rot.map(|c| c.map(|v| v as f32));
    let transform = Transform {
        translation: Vec3::new(rec[0], rec[1], rec[2]),
        rotation: Quat::from_mat3(&Mat3::from_cols_array_2d(&cols)),
        scale: Vec3::splat(rec[3]),
    };
    let q = |v: f32, top: f32| (v / top * 255.0).round().clamp(0.0, 255.0) as u32;
    (transform, MeshTag(q(col[0], 1.5) | q(col[1], 1.5) << 8 | q(col[2], 1.5) << 16 | q(rec[7], 1.0) << 24))
}

/// main.js's ground and world as the nature host asks for them (`ngc_world::naturehost::NatureGround`).
struct Host<'a> {
    zone: &'a mut SimZone,
}

impl NatureGround for Host<'_> {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        self.zone.terrain_h(x, z)
    }
    fn cleared_at(&mut self, x: f64, z: f64) -> bool {
        self.zone.net.cleared_at(x, z)
    }
    fn clearing_at(&mut self, x: f64, z: f64) -> bool {
        self.zone.net.clearing_at(x, z).is_some()
    }
    fn on_hard(&mut self, x: f64, z: f64, m: f64) -> bool {
        on_hard(&self.zone.hards, x, z, m).is_some()
    }
    // (the world solid is asked only by the clutter's `openGround`, which the program does not run yet)
    fn solid_near(&mut self, _x: f64, _z: f64, _r: f64) -> Vec<SPart> {
        Vec::new()
    }
}

/// Where a card tree's far level ends (m, a hand-over band): beyond it the woods are terrain.wgsl's canopy term
/// (`flora_canopy`, the same distances: KEEP IN STEP). The JS draws its far set to the horizon (`NGC_TREES=0`).
pub const FAR_TREES: std::ops::Range<f32> = 2000.0..3000.0;
/// Where the scrub and the villages' trees end (the JS's mid set: 410 .. 630 m); terrain.wgsl's canopy term takes the
/// scrub on from there.
pub const FAR_SCRUB_END: std::ops::Range<f32> = 410.0..630.0;

/// A card tree's level (0 detail, 1 mid, 2 far) and its own range, for [`ForceLevel`].
#[derive(Component)]
pub struct CardLevel(pub u8, pub VisibilityRange);

/// For measuring how the levels match (poppath.rs `levels`): every card tree drawn at this level at every distance
/// (`None`: each at its own ranges).
#[derive(Resource, Default, PartialEq)]
pub struct ForceLevel(pub Option<u8>);

/// Applies [`ForceLevel`] when it changes.
pub fn force_level(force: Res<ForceLevel>, mut trees: Query<(&CardLevel, &mut VisibilityRange)>) {
    if !force.is_changed() {
        return;
    }
    let always = VisibilityRange { start_margin: 0.0..0.0, end_margin: 1.0e6..1.0e6, use_aabb: false };
    let never = VisibilityRange { start_margin: 1.0e6..1.0e6, end_margin: 2.0e6..2.0e6, use_aabb: false };
    for (level, mut range) in &mut trees {
        *range = match force.0 {
            None => level.1.clone(),
            Some(f) if f == level.0 => always.clone(),
            Some(_) => never.clone(),
        };
    }
}

/// Plants the zone's trees and scrub.
pub fn spawn_forest(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    natures: &mut Assets<NatureMaterial>,
    images: &mut Assets<Image>,
    draw: &Draw2d,
    zone: &mut SimZone,
    village: &[(Vec<f32>, Vec<u8>)],
) {
    // main.js: the zone's trees with their species, then the maquis (no war yet: no structures to keep off)
    let mut host = Host { zone };
    let keep = ZoneKeep {
        pads: host.zone.pads.iter().map(|p| KeepPad { x: p.x, z: p.z, r: p.r, cave: ISLANDS[p.isl].cave() }).collect(),
        bases: host.zone.bases.iter().map(|b| KeepBase { x: b.x, z: b.z }).collect(),
    };
    let t0 = Instant::now();
    let trees = zone_trees(&mut host, &keep);
    let (d, kinds) = zone_tree_source(&trees);
    let mut nat = NatureHost::new(keep);
    let (scrub_d, scrub_k) = nat.build_shrubs(&mut host, None);
    let place_ms = t0.elapsed().as_secs_f64() * 1e3;
    let mut forest = Forest::new(Forest::game_tris());
    forest.add("zone", &d, &kinds, true);
    forest.add("zone-scrub", &scrub_d, &scrub_k, false);
    // each zone piece's village, garden and hedgerow trees (main.js: forest.add('zone-v<i>', vtrees, vkinds))
    let mut sources: Vec<(String, usize)> = vec![("zone".to_string(), 3), ("zone-scrub".to_string(), 2)];
    let mut village_trees = 0;
    for (i, (d, k)) in village.iter().enumerate() {
        let id = format!("zone-v{i}");
        forest.add(&id, d, k, false);
        village_trees += k.len();
        sources.push((id, 2));
    }

    let t1 = Instant::now();
    let atlas = images.add(leaf_atlas(draw));
    let atlas_ms = t1.elapsed().as_secs_f64() * 1e3;
    commands.insert_resource(NatureAtlas(atlas.clone()));
    let material = natures.add(material(atlas.clone(), Vec4::new(1.4, 0.0, 0.0, 0.0), Vec4::ZERO));

    // the photoscanned stones, rocks and bushes (flora.rs): the clutter takes them from the resource, the scrub here
    let tier = nature_tier("high").expect("the high tier");
    let flora = crate::flora::enabled().then(|| {
        crate::flora::build(
            meshes,
            images,
            natures,
            tier.clutter_r as f32,
            crate::clutter::GAIN_ROCK,
            crate::clutter::GAIN_BUSH,
            atlas.clone(),
        )
    });
    if let Some(f) = &flora {
        commands.insert_resource(f.clone());
    }
    // the oaks, pines and scrub of photographed cards (trees.rs): their own three levels instead of the JS's
    let cards =
        crate::trees::enabled().then(|| crate::trees::build(meshes, images, natures, 1.4, tier.clutter_r as f32));
    if let Some(c) = &cards {
        commands.insert_resource(c.clone());
    }
    // their levels' distances (m, each with a hand-over band): the detail level (a few dozen turning cards) to
    // 105 .. 140 m, the mid level (a score of larger ones) to 280 .. 350 m, then the far level's cards; the scrub's at
    // a third of those. The hand-over is nature.wgsl's own (`lod_presence`: the cards grow and shrink one by one, the
    // rest dissolves), so the bands are wide; with the engine's dither they had to be narrow (115 .. 135 and
    // 300 .. 340 m until app-flora3: at 60 .. 90 m the dither showed as a chequer on the near crowns).
    let card_ranges = |scrub: bool, end: std::ops::Range<f32>| {
        let k = if scrub { 0.35 } else { 1.0 };
        let (a, b) = ((105.0 * k)..(140.0 * k), (280.0 * k)..(350.0 * k));
        [
            VisibilityRange { start_margin: 0.0..0.0, end_margin: a.clone(), use_aabb: false },
            VisibilityRange { start_margin: a, end_margin: b.clone(), use_aabb: false },
            VisibilityRange { start_margin: b, end_margin: end, use_aabb: false },
        ]
    };

    // the high tier's LOD distances (`uNatLod`: detailR -+ band, then 410 and 630 m)
    let (d0, d1) = ((tier.detail_r - tier.band) as f32, (tier.detail_r + tier.band) as f32);
    let ranges = [
        VisibilityRange { start_margin: 0.0..0.0, end_margin: d0..d1, use_aabb: false },
        VisibilityRange { start_margin: d0..d1, end_margin: 410.0..630.0, use_aabb: false },
        VisibilityRange { start_margin: 410.0..630.0, end_margin: 1.0e6..1.0e6, use_aabb: false },
    ];
    let levels = [Level::Detail, Level::Mid, Level::Lite];
    let mut handles: Vec<[Handle<Mesh>; 3]> = Vec::new();
    let mut tris = [[0usize; 3]; 4];
    for kind in 0..4u8 {
        handles.push(std::array::from_fn(|l| {
            let (mesh, n) = mesh_of(kind, levels[l]);
            tris[kind as usize][l] = n;
            meshes.add(mesh)
        }));
    }

    let mut count = [0usize; 4];
    // for pictures: the nearest tree of each kind to the open grass by the pad (distance, x y z, scale)
    let mut nearest: [Option<(f32, [f32; 4])>; 4] = [None; 4];
    // the zone's trees are drawn to the horizon (the JS's far set); the scrub and the villages' trees go with the
    // mid set
    for (id, levels_drawn) in &sources {
        let levels_drawn = *levels_drawn;
        let src = forest.source(id).expect("a source just added");
        for i in 0..src.n {
            let rec = &src.d[i * 8..i * 8 + 8];
            let col = &src.c[i * 3..i * 3 + 3];
            let kind = src.k[i] as usize;
            count[kind] += 1;
            let d = (rec[0] + 1543.0).hypot(rec[2] - 1478.0);
            if nearest[kind].is_none_or(|(e, _)| d < e) {
                nearest[kind] = Some((d, [rec[0], rec[1], rec[2], rec[3]]));
            }
            let (transform, tag) = instance(rec, col);
            // a tree or bush of photographed cards (trees.rs), drawn as far as the JS draws this source
            if let Some(sp) = cards.as_ref().and_then(|c| c.of(kind as u8)) {
                let end = if levels_drawn >= 3 { FAR_TREES } else { FAR_SCRUB_END };
                for (l, range) in card_ranges(kind == SCRUB as usize, end).into_iter().enumerate() {
                    commands.spawn((
                        Mesh3d(sp.lods[l].clone()),
                        MeshMaterial3d(sp.material.clone()),
                        transform,
                        MeshTag(tag.0),
                        CardLevel(l as u8, range.clone()),
                        range,
                    ));
                }
                continue;
            }
            // the scrub's detail level: a scanned bush instead (flora.rs: two levels of the scan, then the JS's crown in
            // the scan's colour to where the detail level ends); the mid level beyond, as the JS's
            let scan = if kind == SCRUB as usize {
                flora.as_ref().and_then(|f| crate::flora::Flora::pick(&f.scrub, rec[7]))
            } else {
                None
            };
            if let Some(shape) = scan {
                for (l, mesh) in shape.lods.iter().enumerate() {
                    let mut range = shape.ranges[l].clone();
                    if l + 1 == shape.lods.len() {
                        range.end_margin = d0..d1;
                    }
                    commands.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(shape.materials[l].clone()),
                        transform,
                        MeshTag(tag.0),
                        range,
                    ));
                }
            }
            for l in (if scan.is_some() { 1 } else { 0 })..levels_drawn {
                commands.spawn((
                    Mesh3d(handles[kind][l].clone()),
                    MeshMaterial3d(material.clone()),
                    transform,
                    MeshTag(tag.0),
                    ranges[l].clone(),
                ));
            }
        }
    }
    info!(
        "forest: fir {}, pine {}, oak {}, scrub {} (main.js's own lists; {village_trees} of the trees stand in the villages and hedgerows), placed in {place_ms:.0} ms; the leaf atlas drawn in {atlas_ms:.0} ms; triangles at detail / mid / lite: pine {:?}, oak {:?}, \
         scrub {:?}",
        count[0], count[1], count[2], count[3], tris[1], tris[2], tris[3]
    );
    info!("forest: the nearest fir, pine, oak, scrub to (-1543, 1478) (distance, x y z scale): {nearest:?}");
}
