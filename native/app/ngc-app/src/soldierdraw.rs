//! The new soldier drawn (soldier2; SOLDIER.md job 2): the body of soldier-body1 (`native/assets/soldier/`) on the
//! engine's skinned meshes, posed every tick by the crate `ngc-soldier` (`pose::Poser` on the controller's view),
//! with the old crate's measured M16A1 in his hands.
//!
//! **Loading.** Our own reader of the GLB (compiled into the program, as matlib.rs does its texture sets): the meshes
//! with their four joints and weights a vertex, the skin's inverse bind matrices, the materials as the engine's
//! standard material (base colour and normal maps, their texture transforms, roughness, two-sided; the brows' and
//! lashes' cards alpha-tested); the textures from `soldier.tex` (WebP: `progtex.py`; the program has no JPEG
//! decoder), mip-mapped here, anisotropic. Tangents are generated (MikkTSpace) where a normal map is bound.
//! Not the engine's glTF loader: that would want JPEG and would give its own joint entities and animation player,
//! which the crate's pose replaces.
//!
//! **Joints.** One entity a joint (63), parented as the skeleton, under the soldier's root entity (his feet and
//! heading); each frame their local transforms are the crate's last tick's (`Poser::local`). The three levels of
//! detail share them: near within 25 m of the camera, middle to 80 m, far beyond (SOLDIER.md "Tiers").
//!
//! **Where he stands.** `NGC_SOLDIER_BODY=new` (the default): the Marine by HOME ISLAND's pad (people.rs) is this
//! soldier, at the ready; `NGC_SOLDIER_BODY=old`: the old figure as before. `--show marine2`: the new beside the old
//! (both drawn), at the ready; `--show marine2-lineup`: the old, then the new at the ready, aimed, crouched,
//! crouched and aimed, prone, in a row to the west; `--show marine2-walk`: the old, and the new walking a line north
//! of him and back (`ngc_soldier::script::walk_line`); `--show marine2-drill` (soldier4): the new one 2.5 m west of
//! the old, kneeling, aiming, going prone, getting up and walking off (`ngc_soldier::script::drill`, a 16 s loop).
//! Pictures of other postures: `NGC_SOLDIER_POSE` = ready / aim
//! / crouch / crouchaim / prone for the one beside the old figure.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemState;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Affine2;
use bevy::mesh::UvChannel;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};
use ngc_soldier::data::HZ;
use ngc_soldier::input::{Buttons, Input};
use ngc_soldier::pose::{Poser, assets};
use ngc_soldier::world::{Capsule, Contact, SoldierWorld};
use ngc_soldier::{Soldier, script};
use serde_json::{Value, json};
use std::time::Instant;

static GLB: &[u8] = include_bytes!("../../../assets/soldier/soldier.glb");
static TEX: &[u8] = include_bytes!("../../../assets/soldier/soldier.tex");

/// The body's switch: `NGC_SOLDIER_BODY=old` keeps the old figure by the pad; anything else (the default) draws the
/// new soldier in his place.
pub fn new_body() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("NGC_SOLDIER_BODY").is_ok_and(|v| v == "old"))
}

/// What `--show` asks of this file (None: not one of ours).
fn show() -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    let s = args.iter().position(|a| a == "--show").and_then(|i| args.get(i + 1)).cloned()?;
    s.starts_with("marine2").then_some(s)
}

/// For people.rs: the old figure is drawn (the switch says old, or a showcase that compares the two).
pub fn old_figure_drawn() -> bool {
    !new_body() || show().is_some()
}

/// For showcase.rs: a name of ours (stood by this file, not by the showcase's list).
pub fn shows(name: &str) -> bool {
    matches!(name, "marine2" | "marine2-lineup" | "marine2-walk" | "marine2-drill")
}

// ---------------------------------------------------------------- the GLB
struct Glb {
    js: Value,
    bin: &'static [u8],
}

impl Glb {
    fn parse(b: &'static [u8]) -> Glb {
        let u32_at = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as usize;
        assert_eq!(&b[0..4], b"glTF", "soldier.glb");
        let jl = u32_at(12);
        let js: Value = serde_json::from_slice(&b[20..20 + jl]).expect("soldier.glb JSON");
        let o = 20 + jl;
        let bl = u32_at(o);
        Glb { js, bin: &b[o + 8..o + 8 + bl] }
    }
    /// An accessor as f32 components (normalized integers scaled), with its component count.
    fn floats(&self, i: usize) -> (Vec<f32>, usize) {
        let (raw, ct, n, norm, count, stride) = self.view(i);
        let mut out = Vec::with_capacity(count * n);
        for k in 0..count {
            for c in 0..n {
                let v = read_comp(raw, ct, k * stride + c * comp_size(ct));
                out.push(if norm { v / comp_max(ct) } else { v });
            }
        }
        (out, n)
    }
    fn ints(&self, i: usize) -> Vec<u32> {
        let (raw, ct, n, _, count, stride) = self.view(i);
        let mut out = Vec::with_capacity(count * n);
        for k in 0..count {
            for c in 0..n {
                out.push(read_comp(raw, ct, k * stride + c * comp_size(ct)) as u32);
            }
        }
        out
    }
    fn view(&self, i: usize) -> (&'static [u8], u64, usize, bool, usize, usize) {
        let a = &self.js["accessors"][i];
        let bv = &self.js["bufferViews"][a["bufferView"].as_u64().unwrap_or(0) as usize];
        let ct = a["componentType"].as_u64().unwrap_or(5126);
        let n = match a["type"].as_str().unwrap_or("SCALAR") {
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            _ => 1,
        };
        let off = bv["byteOffset"].as_u64().unwrap_or(0) as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
        let count = a["count"].as_u64().unwrap_or(0) as usize;
        let stride = bv["byteStride"].as_u64().map(|s| s as usize).unwrap_or(n * comp_size(ct));
        let len = bv["byteLength"].as_u64().unwrap_or(0) as usize;
        let bin: &'static [u8] = self.bin;
        (&bin[off..(off + len).min(bin.len())], ct, n, a["normalized"].as_bool().unwrap_or(false), count, stride)
    }
}

fn comp_size(ct: u64) -> usize {
    match ct {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        _ => 4,
    }
}
fn comp_max(ct: u64) -> f32 {
    match ct {
        5121 => 255.0,
        5123 => 65535.0,
        5120 => 127.0,
        5122 => 32767.0,
        _ => 1.0,
    }
}
fn read_comp(b: &[u8], ct: u64, o: usize) -> f32 {
    match ct {
        5121 => b[o] as f32,
        5120 => b[o] as i8 as f32,
        5123 => u16::from_le_bytes([b[o], b[o + 1]]) as f32,
        5122 => i16::from_le_bytes([b[o], b[o + 1]]) as f32,
        5125 => u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as f32,
        _ => f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]),
    }
}

/// soldier.tex: (name, WebP bytes).
fn textures() -> Vec<(String, &'static [u8])> {
    let b = TEX;
    assert_eq!(&b[0..8], b"NGCTEX01", "soldier.tex");
    let n = u32::from_le_bytes([b[8], b[9], b[10], b[11]]) as usize;
    let mut at = 12;
    let mut out = vec![];
    for _ in 0..n {
        let l = b[at] as usize;
        let name = String::from_utf8_lossy(&b[at + 1..at + 1 + l]).into_owned();
        at += 1 + l;
        let len = u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize;
        at += 4;
        out.push((name, &b[at..at + len]));
        at += len;
    }
    out
}

/// A WebP as a mip-mapped RGBA8 image (box-filtered levels), repeating, trilinear, anisotropic.
fn image_of(bytes: &[u8], srgb: bool) -> Image {
    let img =
        image::load_from_memory_with_format(bytes, image::ImageFormat::WebP).expect("soldier.tex WebP").to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut data = img.into_raw();
    let mut levels = 1u32;
    let (mut lw, mut lh) = (w, h);
    let mut level = data.clone();
    while lw > 1 || lh > 1 {
        let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for j in 0..nh {
            for i in 0..nw {
                for c in 0..4 {
                    let mut s = 0u32;
                    for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let (x, y) = ((i * 2 + di).min(lw - 1), (j * 2 + dj).min(lh - 1));
                        s += level[(y * lw + x) * 4 + c] as u32;
                    }
                    next[(j * nw + i) * 4 + c] = ((s + 2) / 4) as u8;
                }
            }
        }
        data.extend_from_slice(&next);
        level = next;
        lw = nw;
        lh = nh;
        levels += 1;
    }
    let mut image = Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm },
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: crate::model::anisotropy(),
        ..default()
    });
    image
}

/// One drawable part: its level (0 near, 1 middle, 2 far), mesh and material.
struct Part {
    lod: u8,
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
}

/// The body's meshes and materials, made once.
#[derive(Resource)]
pub struct BodyAssets {
    parts: Vec<Part>,
    ibm: Handle<SkinnedMeshInverseBindposes>,
    rifle: ngc_geo::Model,
    triangles: [usize; 3],
}

fn build_assets(
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    ibms: &mut Assets<SkinnedMeshInverseBindposes>,
) -> BodyAssets {
    let g = Glb::parse(GLB);
    let tex = textures();
    // which images are colour (sRGB) and which data (normal maps)
    let mut srgb = vec![true; g.js["images"].as_array().map_or(0, |a| a.len())];
    for m in g.js["materials"].as_array().into_iter().flatten() {
        // data, not colour: normal maps and the packed occlusion / roughness / metalness maps
        for t in [&m["normalTexture"], &m["occlusionTexture"], &m["pbrMetallicRoughness"]["metallicRoughnessTexture"]] {
            if let Some(i) = t["index"].as_u64() {
                let src = g.js["textures"][i as usize]["source"].as_u64().unwrap_or(0) as usize;
                srgb[src] = false;
            }
        }
    }
    let img_handles: Vec<Handle<Image>> = g.js["images"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, im)| {
            let name = im["name"].as_str().unwrap_or("");
            let bytes = tex.iter().find(|(n, _)| n == name).map(|(_, b)| *b).expect("an image in soldier.tex");
            images.add(image_of(bytes, srgb[i]))
        })
        .collect();
    let tex_of = |t: &Value| -> Option<Handle<Image>> {
        let i = t["index"].as_u64()? as usize;
        let src = g.js["textures"][i]["source"].as_u64()? as usize;
        img_handles.get(src).cloned()
    };
    let uvt = |t: &Value| -> Option<Affine2> {
        let x = &t["extensions"]["KHR_texture_transform"];
        if x.is_null() {
            return None;
        }
        let sc =
            x["scale"].as_array().map_or([1.0, 1.0], |a| [a[0].as_f64().unwrap_or(1.0), a[1].as_f64().unwrap_or(1.0)]);
        let of =
            x["offset"].as_array().map_or([0.0, 0.0], |a| [a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0)]);
        Some(Affine2::from_scale_angle_translation(
            Vec2::new(sc[0] as f32, sc[1] as f32),
            0.0,
            Vec2::new(of[0] as f32, of[1] as f32),
        ))
    };
    // Each texture may carry its own KHR_texture_transform (the print tiles on the base colour only, the pores and the
    // weave on the normal map only...). The engine's standard material has one transform for all its textures but
    // two UV channels with a choice per texture: the material's (at most two) distinct transforms are baked into the
    // mesh's UV0 and UV1, and each texture reads the channel of its transform.
    let mut mat_handles = vec![];
    let mut has_normal = vec![];
    let mut mat_uvs: Vec<[Affine2; 2]> = vec![];
    for m in g.js["materials"].as_array().into_iter().flatten() {
        let pbr = &m["pbrMetallicRoughness"];
        let f = pbr["baseColorFactor"]
            .as_array()
            .map_or([1.0f32; 4], |a| [0, 1, 2, 3].map(|k| a[k].as_f64().unwrap_or(1.0) as f32));
        let blend = m["alphaMode"].as_str() == Some("BLEND");
        let slots =
            [&pbr["baseColorTexture"], &m["normalTexture"], &pbr["metallicRoughnessTexture"], &m["occlusionTexture"]];
        let mut chans: Vec<Affine2> = vec![];
        let mut pick = [UvChannel::Uv0, UvChannel::Uv0, UvChannel::Uv0, UvChannel::Uv0];
        for (k, t) in slots.iter().enumerate() {
            if t["index"].is_null() {
                continue;
            }
            let a = uvt(t).unwrap_or(Affine2::IDENTITY);
            let c = match chans.iter().position(|x| *x == a) {
                Some(c) => c,
                None if chans.len() < 2 => {
                    chans.push(a);
                    chans.len() - 1
                }
                None => {
                    warn!("soldierdraw: a material with three UV transforms: the third reads the first's");
                    0
                }
            };
            pick[k] = if c == 0 { UvChannel::Uv0 } else { UvChannel::Uv1 };
        }
        while chans.len() < 2 {
            chans.push(Affine2::IDENTITY);
        }
        mat_uvs.push([chans[0], chans[1]]);
        let normal = tex_of(&m["normalTexture"]);
        has_normal.push(normal.is_some());
        let orm = tex_of(&pbr["metallicRoughnessTexture"]);
        mat_handles.push(mats.add(StandardMaterial {
            base_color: Color::linear_rgba(f[0], f[1], f[2], f[3]),
            base_color_texture: tex_of(&pbr["baseColorTexture"]),
            base_color_channel: pick[0].clone(),
            normal_map_texture: normal,
            normal_map_channel: pick[1].clone(),
            // glTF: roughness in green, metalness in blue (scaled by the factors, 1 by default), occlusion in red
            metallic_roughness_texture: orm,
            metallic_roughness_channel: pick[2].clone(),
            occlusion_texture: tex_of(&m["occlusionTexture"]),
            occlusion_channel: pick[3].clone(),
            perceptual_roughness: pbr["roughnessFactor"].as_f64().unwrap_or(1.0) as f32,
            metallic: pbr["metallicFactor"].as_f64().unwrap_or(1.0) as f32,
            reflectance: 0.4,
            double_sided: true,
            cull_mode: None::<Face>,
            alpha_mode: if blend { AlphaMode::Mask(0.4) } else { AlphaMode::Opaque },
            ..default()
        }));
    }
    let mut parts = vec![];
    let mut triangles = [0usize; 3];
    for n in g.js["nodes"].as_array().into_iter().flatten() {
        let Some(mi) = n["mesh"].as_u64() else { continue };
        let name = n["name"].as_str().unwrap_or("");
        let lod = if name.starts_with("lod0_") {
            0
        } else if name == "soldier_lod1" {
            1
        } else if name == "soldier_lod2" {
            2
        } else {
            continue;
        };
        for p in g.js["meshes"][mi as usize]["primitives"].as_array().into_iter().flatten() {
            let at = &p["attributes"];
            let acc = |k: &str| at[k].as_u64().map(|x| x as usize);
            let (pos, _) = g.floats(acc("POSITION").expect("POSITION"));
            let (nor, _) = g.floats(acc("NORMAL").expect("NORMAL"));
            let (uv, _) = g.floats(acc("TEXCOORD_0").expect("TEXCOORD_0"));
            let joints = g.ints(acc("JOINTS_0").expect("JOINTS_0"));
            let (wts, _) = g.floats(acc("WEIGHTS_0").expect("WEIGHTS_0"));
            let idx = g.ints(p["indices"].as_u64().expect("indices") as usize);
            let nv = pos.len() / 3;
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_POSITION,
                (0..nv).map(|i| [pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]]).collect::<Vec<_>>(),
            );
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_NORMAL,
                (0..nv).map(|i| [nor[i * 3], nor[i * 3 + 1], nor[i * 3 + 2]]).collect::<Vec<_>>(),
            );
            let mat = p["material"].as_u64().unwrap_or(0) as usize;
            let [t0, t1] = mat_uvs.get(mat).copied().unwrap_or([Affine2::IDENTITY; 2]);
            let chan = |t: Affine2| {
                (0..nv).map(|i| t.transform_point2(Vec2::new(uv[i * 2], uv[i * 2 + 1])).to_array()).collect::<Vec<_>>()
            };
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, chan(t0));
            if t1 != Affine2::IDENTITY || t0 != Affine2::IDENTITY {
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, chan(t1));
            }
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_JOINT_INDEX,
                VertexAttributeValues::Uint16x4(
                    (0..nv).map(|i| [0, 1, 2, 3].map(|c| joints[i * 4 + c] as u16)).collect(),
                ),
            );
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_JOINT_WEIGHT,
                (0..nv).map(|i| [0, 1, 2, 3].map(|c| wts[i * 4 + c])).collect::<Vec<_>>(),
            );
            mesh.insert_indices(Indices::U32(idx.clone()));
            if has_normal.get(mat).copied().unwrap_or(false)
                && let Err(e) = mesh.generate_tangents()
            {
                warn!("soldierdraw: tangents for {name}: {e}");
            }
            triangles[lod as usize] += idx.len() / 3;
            parts.push(Part { lod, mesh: meshes.add(mesh), mat: mat_handles[mat].clone() });
        }
    }
    let skin = &g.js["skins"][0];
    let (ib, _) = g.floats(skin["inverseBindMatrices"].as_u64().expect("inverse binds") as usize);
    let ibm: Vec<Mat4> = ib.chunks(16).map(Mat4::from_cols_slice).collect();
    let ibm = ibms.add(SkinnedMeshInverseBindposes::from(ibm));
    let rifle = ngc_infantry::weaponmodels::build_weapon_model("M16A1", &json!({})).model;
    BodyAssets { parts, ibm, rifle, triangles }
}

// ---------------------------------------------------------------- the soldiers
/// The program's ground as the soldier asks it (the showcase's: the zone's exact height; nothing to walk into).
struct PadWorld<'a>(&'a mut ngc_war::SimZone);

impl SoldierWorld for PadWorld<'_> {
    fn floor(&mut self, x: f64, z: f64, _y: f64, _step: f64) -> f64 {
        self.0.exact(x, z).max(0.0)
    }
    fn push_out(&mut self, _c: &Capsule) -> Option<Contact> {
        None
    }
}

/// How a drawn soldier is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Ready,
    Aim,
    Crouch,
    CrouchAim,
    Prone,
    Walk,
    /// soldier4: the drill (down to a knee, aimed, prone, up, walking off and stopping, a turn: `script::drill`)
    Drill,
}

impl Act {
    fn input(self, t: f64, dt: f64) -> Input {
        let at = |a: f64| (a..a + dt).contains(&t);
        let mut i = Input::default();
        match self {
            Act::Ready => {}
            Act::Aim => i.held = Buttons::AIM,
            Act::Crouch => {
                if at(0.05) {
                    i.pressed = Buttons::CROUCH;
                }
            }
            Act::CrouchAim => {
                if at(0.05) {
                    i.pressed = Buttons::CROUCH;
                }
                i.held = Buttons::AIM;
            }
            Act::Prone => {
                if at(0.05) {
                    i.pressed = Buttons::PRONE;
                }
                i.held = Buttons::AIM;
            }
            Act::Walk => return script::walk_line(t, dt),
            Act::Drill => return script::drill(t, dt),
        }
        i
    }
    fn parse(s: &str) -> Act {
        match s {
            "aim" => Act::Aim,
            "crouch" => Act::Crouch,
            "crouchaim" => Act::CrouchAim,
            "prone" => Act::Prone,
            _ => Act::Ready,
        }
    }
}

/// One drawn soldier: his controller and pose, his entities.
pub struct Drawn {
    act: Act,
    soldier: Soldier,
    poser: Poser,
    acc: f64,
    t: f64,
    root: Entity,
    joints: Vec<Entity>,
    lods: [Vec<Entity>; 3],
    rifle: Entity,
}

/// Every drawn soldier, and what they cost.
#[derive(Resource, Default)]
pub struct Bodies {
    list: Vec<Drawn>,
    frames: u32,
    pose_s: f64,
    write_s: f64,
    triangles: [usize; 3],
}

pub struct SoldierDrawPlugin;

impl Plugin for SoldierDrawPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bodies>().add_systems(PostStartup, init).add_systems(Update, animate);
    }
}

/// Where the soldiers stand, by what was asked.
fn plan() -> Vec<(Act, [f64; 2], f64)> {
    let [x, z] = crate::people::MARINE_AT;
    let south = std::f64::consts::PI; // facing +z, as the old figure (the rig faces -z; yaw pi turns him)
    match show().as_deref() {
        Some("marine2") => {
            let act = std::env::var("NGC_SOLDIER_POSE").map(|s| Act::parse(&s)).unwrap_or(Act::Ready);
            vec![(act, [x - 1.2, z], south)]
        }
        Some("marine2-lineup") => [Act::Ready, Act::Aim, Act::Crouch, Act::CrouchAim, Act::Prone]
            .iter()
            .enumerate()
            .map(|(k, a)| (*a, [x - 1.3 * (k as f64 + 1.0), z], south))
            .collect(),
        // soldier4: the drill, 2.5 m west of the old figure, facing west (seen from the south: his right side)
        Some("marine2-drill") => vec![(Act::Drill, [x - 2.5, z], std::f64::consts::FRAC_PI_2)],
        // the walk: 6 m westward from 2.5 m north-east of the old figure, and back (yaw pi/2: facing -x)
        Some(_) => vec![(Act::Walk, [x + 2.5, z - 2.5], std::f64::consts::FRAC_PI_2)],
        None if new_body() => vec![(Act::Ready, [x, z], south)],
        None => vec![],
    }
}

fn init(world: &mut World) {
    if world.resource::<crate::Args>().bare {
        return;
    }
    let plan = plan();
    if plan.is_empty() {
        return;
    }
    let t0 = Instant::now();
    let body = {
        let mut st: SystemState<(
            ResMut<Assets<Mesh>>,
            ResMut<Assets<StandardMaterial>>,
            ResMut<Assets<Image>>,
            ResMut<Assets<SkinnedMeshInverseBindposes>>,
        )> = SystemState::new(world);
        let Ok((mut meshes, mut mats, mut images, mut ibms)) = st.get_mut(world) else { return };
        build_assets(&mut meshes, &mut mats, &mut images, &mut ibms)
    };
    let load_ms = t0.elapsed().as_secs_f64() * 1e3;
    let (skel, _) = assets();
    let mut list = vec![];
    for (act, [x, z], yaw) in plan {
        let y = world.resource::<crate::huey::Ground>().0.lock().map_or(0.0, |mut g| g.exact(x, z).max(0.0));
        let soldier = Soldier::new([x, y, z], yaw, "M16A1", 11);
        // the entities: the root (his feet and heading), the joints as the skeleton, the parts skinned to them
        let root = world
            .spawn((Transform::from_xyz(x as f32, y as f32, z as f32), Visibility::default(), Name::new("soldier2")))
            .id();
        let mut joints: Vec<Entity> = Vec::with_capacity(skel.len());
        for k in 0..skel.len() {
            let t = skel.rest_t[k];
            let r = skel.rest_r[k];
            let tf = Transform::from_xyz(t.x as f32, t.y as f32, t.z as f32)
                .with_rotation(Quat::from_xyzw(r.x as f32, r.y as f32, r.z as f32, r.w as f32));
            let parent = skel.parent[k].map_or(root, |p| joints[p]);
            let e = world.spawn((tf, Visibility::default(), Name::new(skel.names[k].clone()), ChildOf(parent))).id();
            joints.push(e);
        }
        let mut lods: [Vec<Entity>; 3] = [vec![], vec![], vec![]];
        for p in &body.parts {
            let e = world
                .spawn((
                    Mesh3d(p.mesh.clone()),
                    MeshMaterial3d(p.mat.clone()),
                    SkinnedMesh { inverse_bindposes: body.ibm.clone(), joints: joints.clone() },
                    Transform::IDENTITY,
                    if p.lod == 0 { Visibility::Inherited } else { Visibility::Hidden },
                    NoFrustumCulling,
                    ChildOf(root),
                ))
                .id();
            lods[p.lod as usize].push(e);
        }
        // the rifle: the old crate's measured M16A1 through the model importer, its frame the crate's weapon frame
        let rifle = {
            let mut st: SystemState<(
                Commands,
                ResMut<Assets<Mesh>>,
                ResMut<Assets<crate::model::ModelMaterial>>,
                ResMut<Assets<Image>>,
            )> = SystemState::new(world);
            let Ok((mut commands, mut meshes, mut materials, mut images)) = st.get_mut(world) else { return };
            let sp = crate::model::spawn_model(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &body.rifle,
                (Transform::IDENTITY, Name::new("soldier2 rifle")),
            );
            st.apply(world);
            sp.root
        };
        list.push(Drawn { act, soldier, poser: Poser::new(), acc: 0.0, t: 0.0, root, joints, lods, rifle });
        info!("soldierdraw: a soldier ({act:?}) at x {x:.1}, y {y:.2}, z {z:.1}, yaw {:.0} deg", yaw.to_degrees());
    }
    info!(
        "soldierdraw: body loaded in {load_ms:.0} ms: {} parts, triangles near {} / middle {} / far {}",
        body.parts.len(),
        body.triangles[0],
        body.triangles[1],
        body.triangles[2]
    );
    let mut b = world.resource_mut::<Bodies>();
    b.list = list;
    b.triangles = body.triangles;
    world.insert_resource(body);
}

/// Steps each soldier's ticks for the frame (the controller and the pose on the 360 Hz tick), writes the joints, the
/// root and the rifle, picks the level of detail.
pub fn animate(
    time: Res<Time>,
    mut bodies: ResMut<Bodies>,
    ground: Res<crate::huey::Ground>,
    cam: Single<&Transform, crate::MainCam>,
    mut tfs: Query<&mut Transform, Without<Camera3d>>,
    mut vis: Query<&mut Visibility>,
) {
    if bodies.list.is_empty() {
        return;
    }
    let dt = time.delta_secs_f64().clamp(0.0, 0.1);
    let tick = 1.0 / HZ as f64;
    let cam_at = cam.translation;
    let mut zone = ground.0.lock().expect("ground");
    let (mut pose_s, mut write_s) = (0.0, 0.0);
    for d in bodies.list.iter_mut() {
        let t0 = Instant::now();
        d.acc += dt * HZ as f64;
        let n = (d.acc + 1e-6).floor();
        d.acc -= n;
        let mut w = PadWorld(&mut zone);
        for _ in 0..n as u32 {
            let inp = d.act.input(d.t, tick);
            d.soldier.step(&inp, &mut w);
            d.poser.step(&d.soldier.view(), &mut w);
            d.t += tick;
        }
        let t1 = Instant::now();
        let (local, pelvis) = d.poser.local();
        for (k, e) in d.joints.iter().enumerate() {
            if let Ok(mut tf) = tfs.get_mut(*e) {
                let q = local[k];
                tf.rotation = Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32);
                if k == 1 {
                    tf.translation = Vec3::new(pelvis.x as f32, pelvis.y as f32, pelvis.z as f32);
                }
            }
        }
        let (at, yaw) = d.poser.placement();
        if let Ok(mut tf) = tfs.get_mut(d.root) {
            tf.translation = Vec3::new(at.x as f32, at.y as f32, at.z as f32);
            tf.rotation = Quat::from_rotation_y(yaw as f32);
        }
        let (wq, wo) = d.poser.weapon();
        if let Ok(mut tf) = tfs.get_mut(d.rifle) {
            tf.translation = Vec3::new(wo.x as f32, wo.y as f32, wo.z as f32);
            tf.rotation = Quat::from_xyzw(wq.x as f32, wq.y as f32, wq.z as f32, wq.w as f32);
        }
        // the level of detail by the camera's distance (SOLDIER.md: near to 25 m, middle to 80 m, far beyond)
        let dist = cam_at.distance(Vec3::new(at.x as f32, at.y as f32 + 1.0, at.z as f32));
        let lod = if dist <= 25.0 {
            0
        } else if dist <= 80.0 {
            1
        } else {
            2
        };
        for (l, es) in d.lods.iter().enumerate() {
            for e in es {
                if let Ok(mut v) = vis.get_mut(*e) {
                    let want = if l == lod { Visibility::Inherited } else { Visibility::Hidden };
                    if *v != want {
                        *v = want;
                    }
                }
            }
        }
        pose_s += (t1 - t0).as_secs_f64();
        write_s += t1.elapsed().as_secs_f64();
    }
    bodies.pose_s += pose_s;
    bodies.write_s += write_s;
    bodies.frames += 1;
    if bodies.frames == 300 || bodies.frames == 590 {
        info!(
            "soldierdraw: {} soldiers, frame {}: controller and pose {:.1} us a frame, joints written {:.1} us a frame (means)",
            bodies.list.len(),
            bodies.frames,
            bodies.pose_s / bodies.frames as f64 * 1e6,
            bodies.write_s / bodies.frames as f64 * 1e6
        );
    }
}
