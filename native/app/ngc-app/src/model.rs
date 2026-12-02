//! `ngc_geo::Model` on screen: a ported model (objects, meshes, material descriptions) turned into engine entities.
//!
//! One entity per object, parented as in the model, and under it one entity per mesh part (one per material of a
//! multi-material mesh). The model's own animation code keeps working: it moves objects, hides them, changes
//! material values and swaps materials in the model, and [`sync`] copies all of that across each frame.
//!
//! This is a first, plain mapping of the material description onto the engine's standard material (role roughness
//! and metalness, colour, emissive, sidedness, transparency) with the model's own textures: `map` as the colour
//! texture, `roughnessMap` (green = a roughness multiplier) on dielectrics, `emissiveMap`. Mipmaps are made here (three
//! lets the GPU make them). Every part's material is the look's [`ModelMaterial`]: the standard material with the
//! units' surface detail on top where the description carries it (look.rs step 4: dust, wear, panel lines, streaks).
//! Not mapped yet: bump and alpha maps, the world's surface detail (by class per triangle), the glass and decal
//! shaders, the shader patches (LOD dissolve, fresnel). Depth-only materials (`colorWrite` off)
//! are not drawn. An instanced mesh is drawn as one entity per instance.
//!
//! People (a material with the patch `lp-person-v2`) are built by people.rs and wear its material; `Model::skins`
//! become the engine's skinned meshes on the bone objects' entities, `Model::morph_targets` its morph targets
//! ([`sync_morphs`] copies the influences), and a person's `Model::lods` levels are chosen by distance.

use crate::look;
use bevy::{
    asset::RenderAssetUsages,
    ecs::query::QueryFilter,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::Indices,
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{Extent3d, Face, PrimitiveTopology, TextureDimension, TextureFormat},
};
use ngc_core::three::ObjId;
use ngc_geo::model::{Filter, Texture, Wrap};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, Side};

/// The material every model part is drawn with: the engine's standard material and the look's extension of it.
pub type ModelMaterial = look::UnitMaterial;

/// RenderKit's LOD range view (renderkit/lod.js, the `rklod:<near>:<far>` patch on a material): the part is drawn
/// only while the camera is between the two distances. The JS dissolves across the edges; here it switches, with
/// a margin so that it switches once (`apply_lod_ranges`).
#[derive(Component, Clone, Copy)]
pub struct LodRange {
    pub near: f32,
    pub far: f32,
    /// what `apply_lod_ranges` last decided (None before its first look)
    pub was: Option<bool>,
}

pub(crate) fn lod_range(m: &Material) -> Option<LodRange> {
    let p = m.patches.iter().find_map(|p| p.strip_prefix("rklod:"))?;
    let (near, far) = p.split_once(':')?;
    Some(LodRange { near: near.parse().ok()?, far: far.parse().ok()?, was: None })
}

/// Shows and hides the parts with a LOD range by their distance from the camera. It owns their visibility.
pub fn apply_lod_ranges(
    cam: Single<&GlobalTransform, crate::MainCam>,
    mut parts: Query<(&mut LodRange, &GlobalTransform, &mut Visibility)>,
) {
    /// A band's edge moves out by this share for whatever is already past it: a part that is shown stays until
    /// 4 % beyond its far edge, and the next level, hidden, waits for the same distance; coming back both change
    /// at the edge itself. So two levels never show together, never both hide, and a camera hovering at an edge
    /// does not make them flicker (the JS dissolves instead; a dissolve here is the renderer's job to add).
    const MARGIN: f32 = 1.04;
    let eye = cam.translation();
    for (mut range, at, mut vis) in &mut parts {
        let d = at.translation().distance(eye);
        let on = match range.was {
            None => d >= range.near && d < range.far,
            Some(true) => d >= range.near && d < range.far * MARGIN,
            Some(false) => d >= range.near * MARGIN && d < range.far,
        };
        if range.was != Some(on) {
            range.was = Some(on);
        }
        let v = shown(on);
        if *vis != v {
            *vis = v;
        }
    }
}

/// One drawn part: the entity, the object it belongs to, which of the mesh's materials it uses.
struct Part {
    /// its visibility belongs to [`apply_lod_ranges`]
    ranged: bool,
    entity: Entity,
    obj: ObjId,
    slot: usize,
    key: String,
}

/// The entities a model was spawned as, and what [`sync`] last saw.
pub struct Spawned {
    /// The entity carrying the caller's bundle: its `Transform` places the model in the world.
    pub root: Entity,
    pub by_obj: HashMap<ObjId, Entity>,
    parts: Vec<Part>,
    handles: HashMap<String, Handle<ModelMaterial>>,
    images: HashMap<String, Handle<Image>>,
    seen: HashMap<String, Material>,
    /// mesh entities with morph targets, and their object ([`sync_morphs`])
    morphs: Vec<(Entity, ObjId)>,
    /// objects whose visibility belongs to [`apply_lod_ranges`] (a person's levels of detail), not to [`sync`]
    ranged_objs: Vec<ObjId>,
    pub meshes: usize,
    pub vertices: usize,
    pub triangles: usize,
}

/// A geometry (or one index range of it) as an engine mesh. three ignores a `color` attribute unless the material
/// asks for vertex colours.
pub fn mesh_of(geo: &BufferGeometry, mat: &Material, range: Option<(usize, usize)>, ao: Option<&[f32]>) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    // the game stores attributes in whatever typed array suits them (bytes for the world's colours and normals):
    // read them as numbers, normalised where three would
    let rows = |attr: &ngc_geo::BufferAttribute, n: usize| -> Vec<Vec<f32>> {
        (0..attr.count()).map(|i| (0..n).map(|k| attr.get_component(i, k) as f32).collect()).collect()
    };
    let v3 = |attr: &ngc_geo::BufferAttribute| -> Vec<[f32; 3]> {
        rows(attr, 3).iter().map(|r| [r[0], r[1], r[2]]).collect()
    };
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, v3(geo.position()));
    let has_normals = geo.attribute("normal").is_some();
    if let Some(n) = geo.attribute("normal") {
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, v3(n));
    }
    if let Some(uv) = geo.attribute("uv") {
        let uv: Vec<[f32; 2]> = rows(uv, 2).iter().map(|r| [r[0], r[1]]).collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    }
    if mat.vertex_colors
        && let Some(c) = geo.attribute("color")
    {
        let k = c.item_size.min(4);
        // world/gfx.js stores sqrt(linear) colours and squares them in the shader (the `colorSqrt` patch)
        let sq = mat.patches.iter().any(|p| p == "colorSqrt");
        let col: Vec<[f32; 4]> = rows(c, k)
            .iter()
            .map(|r| {
                let f = |v: f32| if sq { v * v } else { v };
                [f(r[0]), f(r[1]), f(r[2]), if k > 3 { r[3] } else { 1.0 }]
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    }
    let detail = look::detail_of(mat);
    if detail != look::Detail::None {
        // Look step 4: the surface detail is laid out in the mesh's own space, and its shader needs the mesh's own
        // position at every pixel (unit.wgsl says why the world position will not do). It travels in two channels
        // the engine passes through untouched and such a part does not use: x and y as the second UV set, z as the
        // vertex colour's alpha (a detailed material is opaque; its colours, if it has any, keep their r, g, b).
        let own = v3(geo.position());
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, own.iter().map(|p| [p[0], p[1]]).collect::<Vec<[f32; 2]>>());
        if let look::Detail::World(_) = detail {
            // the world's surface class and baked occlusion per vertex (`rkSurf`, two bytes) go as the first UV
            // set: the world's geometry has no UVs of its own, and its materials no textures
            let surf: Vec<[f32; 2]> = match geo.attribute("rkSurf") {
                Some(a) => rows(a, 2).iter().map(|r| [r[0], r[1]]).collect(),
                None => vec![[0.0; 2]; own.len()],
            };
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, surf);
        } else if mesh.attribute(Mesh::ATTRIBUTE_UV_0).is_none() {
            // (the engine's shaders do not compile for a mesh with a second UV set and no first: an empty first set)
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; own.len()]);
        }
        let mut col: Vec<[f32; 4]> = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) => c.clone(),
            _ => vec![[1.0; 4]; own.len()],
        };
        for (c, p) in col.iter_mut().zip(&own) {
            c[3] = p[2];
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    }
    // look step 17: the baked occlusion rides in the tangent's w (nothing here has a normal map; the engine hands
    // w through its vertex stage but for the sign of a mirrored part: unit.wgsl takes its absolute value)
    if let Some(ao) = ao.filter(|a| a.len() == geo.position().count()) {
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_TANGENT,
            ao.iter().map(|&a| [1.0, 0.0, 0.0, a]).collect::<Vec<[f32; 4]>>(),
        );
    }
    // the triangles: the index, or the vertices in order; cut to the group's range for a multi-material mesh
    let all: Vec<u32> = geo.index_u32().unwrap_or_else(|| (0..geo.position().count() as u32).collect());
    let idx = match range {
        Some((start, count)) => all[start.min(all.len())..(start + count).min(all.len())].to_vec(),
        None => all,
    };
    mesh.insert_indices(Indices::U32(idx));
    if mat.flat_shading || !has_normals {
        // three's flatShading takes the face normal in the fragment shader; here every face gets its own vertices
        mesh.duplicate_vertices();
        mesh.compute_flat_normals();
    }
    mesh
}

/// sRGB byte -> linear and back, for averaging colour texels.
/// sRGB byte -> linear light and back, by table (a canvas face is redrawn many times a second, and its mip chain
/// with it: a power function per channel per texel was most of the cost).
fn srgb_tables() -> &'static ([f32; 256], [u8; 4097]) {
    static T: std::sync::OnceLock<([f32; 256], [u8; 4097])> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut dec = [0.0f32; 256];
        for (b, d) in dec.iter_mut().enumerate() {
            let c = b as f32 / 255.0;
            *d = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        }
        let mut enc = [0u8; 4097];
        for (i, e) in enc.iter_mut().enumerate() {
            let l = i as f32 / 4096.0;
            let c = if l <= 0.0031308 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
            *e = (c * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        (dec, enc)
    })
}
fn srgb_decode(b: u8) -> f32 {
    srgb_tables().0[b as usize]
}
fn srgb_encode(l: f32) -> u8 {
    srgb_tables().1[(l.clamp(0.0, 1.0) * 4096.0 + 0.5) as usize]
}

/// A texture as an engine image, with a mip chain (2 x 2 box filter; colour averaged in linear light, as a GPU does for
/// an sRGB texture). The bytes are used as they are: row 0 is v = 0 (three's `flipY` is off for data textures).
/// Whether the models are built with their native refits (the scale audit of 2026-11-14: the UH-1H's doorway, cabin
/// ceiling and skids to TM 55-1520-210-10, the houses' doors and window sills measured from the floor; findings
/// native-models-audit.md). `NGC_MODELS=js` in the environment gives the ported models, as the JS builds them.
pub fn native_models() -> bool {
    static N: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *N.get_or_init(|| !std::env::var("NGC_MODELS").is_ok_and(|v| v == "js"))
}

/// The anisotropic filtering of every trilinear sampler in the program: 16, the most the GPU layer takes. A native
/// departure: the JS game asks for 4 on its canvases and leaves and 8 on its material layers (matlib.js's high
/// tier), which smears the ground, the deck's markings, roofs and instrument faces at the grazing angles a low
/// flight and a cockpit are full of. `NGC_ANISO=<1..16>` in the environment sets another value for comparison.
pub fn anisotropy() -> u16 {
    static A: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("NGC_ANISO").ok().and_then(|v| v.parse::<u16>().ok()).unwrap_or(16).clamp(1, 16))
}

pub fn image_of(t: &Texture) -> Image {
    let mips = t.generate_mipmaps && !matches!(t.min_filter, Filter::Nearest | Filter::Linear);
    let (mut w, mut h) = (t.width as usize, t.height as usize);
    // flipY (a canvas texture): three uploads the picture upside down, so that its top row is v = 1. The engine
    // samples row 0 at v = 0 as three does for an unflipped texture: turn the rows over and keep the UVs.
    let mut level: Vec<u8> =
        if t.flip_y { t.data.chunks(w.max(1) * 4).rev().flatten().copied().collect() } else { t.data.to_vec() };
    let mut data = level.clone();
    let mut levels = 1;
    while mips && (w > 1 || h > 1) {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for j in 0..nh {
            for i in 0..nw {
                for c in 0..4 {
                    let mut sum = 0.0f32;
                    for (dj, di) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                        let (x, y) = ((i * 2 + di).min(w - 1), (j * 2 + dj).min(h - 1));
                        let b = level[(y * w + x) * 4 + c];
                        sum += if t.srgb && c < 3 { srgb_decode(b) } else { b as f32 };
                    }
                    let v = sum / 4.0;
                    next[(j * nw + i) * 4 + c] = if t.srgb && c < 3 { srgb_encode(v) } else { v.round() as u8 };
                }
            }
        }
        data.extend_from_slice(&next);
        (level, w, h) = (next, nw, nh);
        levels += 1;
    }
    let mut image = Image::new(
        Extent3d { width: t.width, height: t.height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        Vec::new(),
        if t.srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm },
        // A canvas face may be drawn again: its asset has to stay in the main world to be replaced (a picture kept
        // for the renderer only is taken out of `Assets` once it is on the GPU).
        if t.flip_y {
            RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD
        } else {
            RenderAssetUsages::RENDER_WORLD
        },
    );
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    let wrap = |w: Wrap| match w {
        Wrap::Repeat => ImageAddressMode::Repeat,
        Wrap::ClampToEdge => ImageAddressMode::ClampToEdge,
        Wrap::MirroredRepeat => ImageAddressMode::MirrorRepeat,
    };
    let linear = |f: bool| if f { ImageFilterMode::Linear } else { ImageFilterMode::Nearest };
    let min_linear =
        !matches!(t.min_filter, Filter::Nearest | Filter::NearestMipmapNearest | Filter::NearestMipmapLinear);
    let mip_linear = matches!(t.min_filter, Filter::NearestMipmapLinear | Filter::LinearMipmapLinear);
    let mag_linear = t.mag_filter != Filter::Nearest;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: wrap(t.wrap_s),
        address_mode_v: wrap(t.wrap_t),
        mag_filter: linear(mag_linear),
        min_filter: linear(min_linear),
        mipmap_filter: linear(mip_linear),
        // anisotropic filtering needs every filter linear
        // (16 whatever the texture asks: `anisotropy()` below)
        anisotropy_clamp: if mag_linear && min_linear && mip_linear { anisotropy() } else { 1 },
        ..default()
    });
    image
}

impl Spawned {
    /// A texture of the model drawn again (a canvas face after a redraw): a new picture takes the old one's place
    /// in every material that shows it. A name the model did not have at spawn is ignored (no material was built
    /// to show it).
    ///
    /// (Replacing the picture under its old handle did not reach the screen in this engine version, with or
    /// without marking the materials changed: measured 2026-11-13, the gauges kept their first faces. A new handle
    /// written into the material does.)
    ///
    /// The picture comes ready made (`image_of`, with its mip chain) from `canvas::Draw2d::redrawn`, whose workers
    /// make it off the main thread.
    ///
    /// **The way since 2026-11-14 is `show_image`**, which writes the picture into the GPU texture the face already
    /// has and comes here only when that way is closed (`NGC_FACES=main` / `new`, or no renderer).
    pub fn show_image(
        &mut self,
        draw: &crate::canvas::Draw2d,
        images: &mut Assets<Image>,
        materials: &mut Assets<ModelMaterial>,
        model: &Model,
        name: &str,
        image: Image,
    ) {
        let Some(id) = self.images.get(name).map(|h| h.id()) else { return };
        let mut image = Some(image);
        if !draw.upload(id, &mut image)
            && let Some(image) = image
        {
            self.put_image(images, materials, model, name, image);
        }
    }

    fn put_image(
        &mut self,
        images: &mut Assets<Image>,
        materials: &mut Assets<ModelMaterial>,
        model: &Model,
        name: &str,
        image: Image,
    ) {
        if !self.images.contains_key(name) {
            return;
        }
        let new = images.add(image);
        let key = name.to_string();
        let name = Some(name);
        for m in &model.materials {
            let (colour, glow) = (m.map.as_deref() == name, m.emissive_map.as_deref() == name);
            if !(colour || glow) {
                continue;
            }
            let Some(mut target) = self.handles.get(&m.key).and_then(|mh| materials.get_mut(mh)) else { continue };
            if colour {
                target.base.base_color_texture = Some(new.clone());
            }
            if glow {
                target.base.emissive_texture = Some(new.clone());
            }
        }
        // the old picture's last handle goes with this: the engine frees it
        self.images.insert(key, new);
    }
}

/// A material description as the engine's standard material; `images` are the model's textures by name.
pub fn material_of(m: &Material, images: &HashMap<String, Handle<Image>>) -> StandardMaterial {
    let tex = |name: &Option<String>| name.as_ref().and_then(|n| images.get(n)).cloned();
    // A texture the model names but does not carry (a canvas the JS draws: an instrument face, a marking) is not
    // drawn yet. PLACEHOLDER: such a surface shows as a blank dark plate, without its glow, instead of a white one.
    let missing = |name: &Option<String>| name.as_ref().is_some_and(|n| !images.contains_key(n));
    let dim = if missing(&m.map) { 0.06 } else { 1.0 };
    let glow = if missing(&m.emissive_map) { 0.0 } else { 1.0 };
    // a Phong highlight has no roughness: the usual conversion from its exponent
    let roughness = match m.kind {
        MaterialKind::Standard | MaterialKind::Physical => m.roughness,
        MaterialKind::Phong => (2.0 / (m.shininess + 2.0)).powf(0.25),
        _ => 1.0,
    };
    let metallic = if matches!(m.kind, MaterialKind::Standard | MaterialKind::Physical) { m.metalness } else { 0.0 };
    let e = m.emissive;
    // three's emissive is added to the lit colour as it is: 1.0 is display white. The engine does the same as long
    // as `emissive_exposure_weight` stays at its default 0 (the camera's exposure is then not applied to it).
    // (Until 2026-11-13 this multiplied by the exposure's white, 9830 nits: every self-lit surface was blown out.)
    let k = m.emissive_intensity as f32;
    StandardMaterial {
        base_color: Color::linear_rgba(
            m.color.r as f32 * dim,
            m.color.g as f32 * dim,
            m.color.b as f32 * dim,
            m.opacity as f32,
        ),
        perceptual_roughness: (roughness as f32).clamp(0.045, 1.0),
        metallic: metallic as f32,
        emissive: LinearRgba::rgb(e.r as f32 * k * glow, e.g as f32 * k * glow, e.b as f32 * k * glow),
        base_color_texture: tex(&m.map),
        emissive_texture: tex(&m.emissive_map),
        // the engine multiplies roughness by green and metalness by blue; the game's maps carry a roughness multiplier
        // in green and nothing in blue, so only a dielectric can take them unchanged
        metallic_roughness_texture: if metallic == 0.0 { tex(&m.roughness_map) } else { None },
        unlit: m.kind == MaterialKind::Basic,
        // the world's ground overlays (road surfaces, lots) lie on the terrain; the JS lifts them in the vertex shader
        // (`groundLift`), here they win the depth test by a bias
        depth_bias: if m.patches.iter().any(|p| p.starts_with("groundLift")) { 8.0 } else { 0.0 },
        alpha_mode: if m.transparent {
            AlphaMode::Blend
        } else if m.alpha_test > 0.0 {
            AlphaMode::Mask(m.alpha_test as f32)
        } else {
            AlphaMode::Opaque
        },
        double_sided: m.side == Side::Double,
        cull_mode: match m.side {
            Side::Front => Some(Face::Back),
            Side::Back => Some(Face::Front),
            Side::Double => None,
        },
        ..default()
    }
}

/// A material description as the model material: the standard material and the look's extension for it.
pub fn model_material_of(m: &Material, images: &HashMap<String, Handle<Image>>) -> ModelMaterial {
    ModelMaterial { base: material_of(m, images), extension: look::unit_surface(m) }
}

pub(crate) fn local(model: &Model, o: ObjId) -> Transform {
    let n = &model.graph[o];
    let (p, q, s) = (n.position, n.quaternion(), n.scale);
    Transform {
        translation: Vec3::new(p.x as f32, p.y as f32, p.z as f32),
        rotation: Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32),
        scale: Vec3::new(s.x as f32, s.y as f32, s.z as f32),
    }
}

fn shown(v: bool) -> Visibility {
    if v { Visibility::Inherited } else { Visibility::Hidden }
}

/// A material that is drawn at all: visible and writing colour.
pub(crate) fn drawn(m: &Material) -> bool {
    m.visible && m.color_write
}

/// Lines, points and sprites are not triangle meshes: not drawn yet (power wires, hover frames).
pub(crate) fn is_mesh(m: &Material) -> bool {
    !matches!(m.kind, MaterialKind::Line | MaterialKind::Points | MaterialKind::Sprite)
}

/// Spawns the model under a new root entity carrying `root_bundle`, which must hold the `Transform` that places the
/// model in the world (the model's root object keeps its own transform below it).
pub fn spawn_model(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ModelMaterial>,
    images: &mut Assets<Image>,
    model: &Model,
    root_bundle: impl Bundle,
) -> Spawned {
    let root = commands.spawn((root_bundle, Visibility::default())).id();
    let mut out = Spawned {
        root,
        by_obj: HashMap::default(),
        parts: Vec::new(),
        handles: HashMap::default(),
        images: HashMap::default(),
        seen: HashMap::default(),
        morphs: Vec::new(),
        ranged_objs: Vec::new(),
        meshes: 0,
        vertices: 0,
        triangles: 0,
    };
    for t in &model.textures {
        out.images.insert(t.name.clone(), images.add(image_of(t)));
    }
    // look step 17: the occlusion of the model on itself, a value a vertex (bake.rs)
    let baked = crate::bake::bake(model);
    // THREE.LOD: the nearest level only, except for a person's levels, which are chosen by the camera's distance as
    // three's LOD.update chooses them (each level from its distance to the next one's; [`apply_lod_ranges`])
    let far_levels: Vec<ObjId> =
        model.lods.iter().flat_map(|(_, levels)| levels.iter().skip(1).map(|(o, _)| *o)).collect();
    let mut level_ranges: Vec<(ObjId, LodRange)> = Vec::new();
    for (_, levels) in &model.lods {
        let person = levels.iter().any(|(o, _)| {
            model
                .graph
                .subtree(*o)
                .into_iter()
                .any(|m| model.mesh_materials(m).iter().any(|k| model.material(k).is_some_and(crate::people::owns)))
        });
        if person {
            for (i, (o, near)) in levels.iter().enumerate() {
                let far = levels.get(i + 1).map_or(f32::INFINITY, |(_, d)| *d as f32);
                level_ranges.push((*o, LodRange { near: *near as f32, far, was: None }));
            }
        }
    }
    // a skinned mesh's part entities, bound to the bones' entities once every object has one
    let mut skinned: Vec<(Entity, usize)> = Vec::new();
    for o in model.graph.subtree(model.root) {
        let node = &model.graph[o];
        let parent = if o == model.root { root } else { out.by_obj[&node.parent().expect("a parent below the root")] };
        let entity =
            commands.spawn((local(model, o), shown(node.visible && !far_levels.contains(&o)), ChildOf(parent))).id();
        if let Some((_, r)) = level_ranges.iter().find(|(l, _)| *l == o) {
            commands.entity(entity).insert(*r);
            out.ranged_objs.push(o);
        }
        out.by_obj.insert(o, entity);
        let Some(part) = model.scene.meshes.get(&o) else { continue };
        let keys = model.mesh_materials(o);
        // an instanced mesh: one entity per instance matrix (local to the object). `Model::instance_counts` says how
        // many of the allocated matrices are in use (the deck crew allocates a tier's worth and uses some, or none);
        // without an entry every matrix is.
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
            let desc = model.material(key).expect("a mesh's material is in the model");
            // (the deck crew's two instanced meshes are drawn by crew.rs: their limbs swing in the vertex stage)
            if !is_mesh(desc) || crate::crew::owns(desc) {
                continue;
            }
            // a multi-material mesh draws each group with the material its index names
            let ranges: Vec<Option<(usize, usize)>> = if keys.len() > 1 {
                let groups = part.geometry.groups.iter().filter(|g| g.material_index == slot);
                groups.map(|g| Some((g.start, g.count))).collect()
            } else {
                vec![None]
            };
            // a person (people.rs): its own mesh layout and material, a skin and morph targets where the model has them
            if crate::people::owns(desc) {
                let skin = model.skins.iter().position(|s| s.mesh == o);
                let morph = model.morph_targets.iter().find(|(i, _)| *i == o).map(|(_, t)| t);
                for range in ranges {
                    let mut mesh = crate::people::mesh_of(&part.geometry, range);
                    if let Some(t) = morph {
                        crate::people::add_morphs(&mut mesh, &part.geometry, t);
                    }
                    out.meshes += 1;
                    out.vertices += mesh.count_vertices();
                    out.triangles += mesh.indices().map_or(0, |i| i.len() / 3);
                    let mesh = meshes.add(mesh);
                    for place in &places {
                        let mut e = commands.spawn((Mesh3d(mesh.clone()), *place, shown(drawn(desc)), ChildOf(entity)));
                        if let Some(t) = morph {
                            let weights = t.influences.iter().map(|w| *w as f32).collect();
                            e.insert(bevy::mesh::morph::MeshMorphWeights::Value { weights });
                        }
                        let e = e.id();
                        let desc = desc.clone();
                        commands.queue(move |world: &mut World| crate::people::dress(world, e, &desc));
                        if morph.is_some() {
                            out.morphs.push((e, o));
                        }
                        if let Some(s) = skin {
                            skinned.push((e, s));
                        }
                    }
                }
                continue;
            }
            for range in ranges {
                let mesh = mesh_of(&part.geometry, desc, range, baked.get(&o).map(Vec::as_slice));
                out.meshes += 1;
                out.vertices += mesh.count_vertices();
                // (a flat-shaded mesh has no index: its vertices are the triangles)
                out.triangles += mesh.indices().map_or(mesh.count_vertices() / 3, |i| i.len() / 3);
                let handle = match out.handles.get(&desc.key) {
                    Some(h) => h.clone(),
                    None => {
                        let h = materials.add(model_material_of(desc, &out.images));
                        out.handles.insert(desc.key.clone(), h.clone());
                        h
                    }
                };
                let mesh = meshes.add(mesh);
                // a part its material hides stays hidden: the range only rules parts that are drawn at all
                let range = lod_range(desc).filter(|_| drawn(desc));
                for place in &places {
                    let mut e = commands.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(handle.clone()),
                        *place,
                        shown(drawn(desc)),
                        ChildOf(entity),
                    ));
                    if let Some(r) = range {
                        e.insert(r);
                    }
                    let e = e.id();
                    out.parts.push(Part { ranged: range.is_some(), entity: e, obj: o, slot, key: desc.key.clone() });
                }
            }
        }
    }
    // THREE.SkinnedMesh (a person on the soldier's rig): the bones are the model's own objects, which `sync` moves.
    // The binding is three's "attached" mode with an identity bind matrix, where a vertex lands at the sum over its
    // bones of weight * bone's world matrix * inverse bind matrix * position: the engine's own skinning.
    for (e, s) in skinned {
        let s = &model.skins[s];
        let joints: Vec<Entity> = s.bones.iter().map(|b| out.by_obj[b]).collect();
        let inverse: Vec<Mat4> =
            s.inverse_bind_matrices.iter().map(|m| Mat4::from_cols_array(&m.elements.map(|v| v as f32))).collect();
        commands.queue(move |world: &mut World| {
            use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
            let inverse_bindposes = world
                .resource_mut::<Assets<SkinnedMeshInverseBindposes>>()
                .add(SkinnedMeshInverseBindposes::from(inverse));
            world.entity_mut(e).insert(SkinnedMesh { inverse_bindposes, joints });
        });
    }
    for m in &model.materials {
        out.seen.insert(m.key.clone(), m.clone());
    }
    out
}

/// The model's morph influences (`Model::morph_targets`, which its animation sets: a person's blink) onto the
/// meshes that have them.
pub fn sync_morphs(model: &Model, spawned: &Spawned, weights: &mut Query<&mut bevy::mesh::morph::MeshMorphWeights>) {
    use bevy::mesh::morph::MeshMorphWeights;
    for (e, o) in &spawned.morphs {
        let Some((_, t)) = model.morph_targets.iter().find(|(i, _)| i == o) else { continue };
        let Ok(mut w) = weights.get_mut(*e) else { continue };
        // (written only when an influence moved: a write marks the weights changed for the renderer)
        let same = match &*w {
            MeshMorphWeights::Value { weights } => weights.iter().zip(&t.influences).all(|(a, b)| *a == *b as f32),
            MeshMorphWeights::Reference(_) => true,
        };
        if same {
            continue;
        }
        if let MeshMorphWeights::Value { weights } = &mut *w {
            for (slot, v) in weights.iter_mut().zip(&t.influences) {
                *slot = *v as f32;
            }
        }
    }
}

/// After the model's animation ran: the same local transforms, visibility, material values and material choices on
/// the entities.
pub fn sync<F1: QueryFilter, F2: QueryFilter>(
    model: &Model,
    spawned: &mut Spawned,
    objects: &mut Query<(&mut Transform, &mut Visibility), F1>,
    parts: &mut Query<(&mut MeshMaterial3d<ModelMaterial>, &mut Visibility), F2>,
    materials: &mut Assets<ModelMaterial>,
) {
    for (&o, &entity) in &spawned.by_obj {
        if let Ok((mut tf, mut vis)) = objects.get_mut(entity) {
            let t = local(model, o);
            if *tf != t {
                *tf = t;
            }
            let v = shown(model.graph[o].visible);
            if *vis != v && !spawned.ranged_objs.contains(&o) {
                *vis = v;
            }
        }
    }
    // material values the animation changed (a rotor disc's opacity, a lamp's colour)
    for m in &model.materials {
        if spawned.seen.get(&m.key) != Some(m) {
            if let Some(h) = spawned.handles.get(&m.key)
                && let Some(mut target) = materials.get_mut(h)
            {
                *target = model_material_of(m, &spawned.images);
            }
            spawned.seen.insert(m.key.clone(), m.clone());
        }
    }
    // a mesh that switched to another material (a beacon going on), and parts whose material is hidden
    for p in &mut spawned.parts {
        let keys = model.mesh_materials(p.obj);
        let Some(key) = keys.get(p.slot) else { continue };
        let Some(desc) = model.material(key) else { continue };
        if let Ok((mut mat, mut vis)) = parts.get_mut(p.entity) {
            if p.key != *key {
                let handle = match spawned.handles.get(&desc.key) {
                    Some(h) => h.clone(),
                    None => {
                        let h = materials.add(model_material_of(desc, &spawned.images));
                        spawned.handles.insert(desc.key.clone(), h.clone());
                        h
                    }
                };
                mat.0 = handle;
                p.key = desc.key.clone();
            }
            let v = shown(drawn(desc));
            if !p.ranged && *vis != v {
                *vis = v;
            }
        }
    }
}
