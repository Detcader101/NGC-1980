//! Photoscanned stones, rocks and bushes (a native addition, look work: not in the JS).
//!
//! The JS's clutter draws its stones and rocks as facetted grey pebbles (`ngc_models_world::nature::rock_geo`, a
//! dozen triangles) and its bushes, and the island's 6,000 scrub, as fans of leaf cards round a green lump (the
//! scrub's crown, `tree_geo(SCRUB, ..)`). Here they are CC0 photoscans from Poly Haven (docs/ngc1980/CREDITS.md),
//! packed by `native/tools/models/pack.mjs` into `assets/flora/` and compiled in:
//! - `<id>.mesh`: each shape at three levels of detail, normalised to the size of the clutter mesh it stands in for,
//!   so `natureplace::gen_cell`'s sizes, sinking and tilts keep their meaning (pack.mjs `FIT`);
//! - rocks and stones: `_c` the colour as a factor around 1 (the island's rock colour stays the instance's, as the
//!   JS's: the scan adds only its own light and dark), `_n` the normal map, `_m` occlusion and roughness;
//! - bushes: `_c` the leaf colour (a mean luminance of 0.5 under the leaves), `_a` the leaves' cut-out.
//!
//! They are drawn by `nature.wgsl` as the rest of the island's plants and clutter (the same instance colour and seed
//! in the mesh tag, the same shrink into the ground, the same wind and leaf light), each shape one bindless material:
//! rocks and stones as the standard material's colour, normal, occlusion and roughness maps; a bush as a crown of
//! leaf cards with the scan's own texture as its leaf atlas. Which shape an instance gets is its seed's.
//! A level of detail is an entity with the engine's `VisibilityRange`, as the trees' levels are.
//!
//! `NGC_FLORA=0` in the environment draws the JS's meshes instead (a comparison in the same build).

use crate::nature::{NatureMaterial, NatureParams, NatureSurface};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};

/// What a scan stands in for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// the clutter's rocks (kind 2)
    Rock,
    /// the clutter's stones (kind 3)
    Stone,
    /// the clutter's bushes (kind 1) and the island's scrub
    Bush,
}

/// One packed Poly Haven asset: its shapes and its maps.
struct Set {
    id: &'static str,
    kind: Kind,
    mesh: &'static [u8],
    c: &'static [u8],
    /// rocks and stones: the normal map (x | y) and occlusion | roughness; bushes: the cut-out
    n: &'static [u8],
    m: &'static [u8],
}

macro_rules! stone_set {
    ($id:literal, $kind:expr) => {
        Set {
            id: $id,
            kind: $kind,
            mesh: include_bytes!(concat!("../assets/flora/", $id, ".mesh")),
            c: include_bytes!(concat!("../assets/flora/", $id, "_c.webp")),
            n: include_bytes!(concat!("../assets/flora/", $id, "_n.webp")),
            m: include_bytes!(concat!("../assets/flora/", $id, "_m.webp")),
        }
    };
}
macro_rules! bush_set {
    ($id:literal) => {
        Set {
            id: $id,
            kind: Kind::Bush,
            mesh: include_bytes!(concat!("../assets/flora/", $id, ".mesh")),
            c: include_bytes!(concat!("../assets/flora/", $id, "_c.webp")),
            n: include_bytes!(concat!("../assets/flora/", $id, "_a.webp")),
            m: &[],
        }
    };
}

/// The sets (native/tools/models/sets.mjs, in its order).
const SETS: [Set; 7] = [
    stone_set!("namaqualand_boulder_03", Kind::Rock),
    stone_set!("namaqualand_boulder_04", Kind::Rock),
    stone_set!("namaqualand_boulder_05", Kind::Rock),
    stone_set!("rock_07", Kind::Rock),
    stone_set!("namaqualand_stones_01", Kind::Stone),
    stone_set!("rock_09", Kind::Stone),
    bush_set!("wild_rooibos_bush"),
];

/// The levels' distances per kind (m: the end of level 0, the end of level 1; each with a cross-fade band of a
/// tenth either side). A rock is 0.7 to 3 m across, a stone 14 to 60 cm, a clutter bush 1 to 2.5 m.
fn lod_ranges(kind: Kind) -> [f32; 2] {
    match kind {
        Kind::Rock => [22.0, 55.0],
        Kind::Stone => [7.0, 22.0],
        Kind::Bush => [14.0, 40.0],
    }
}

/// The rocks' colour: the scan's factor (stored halved, a mean of 1) times this, under the instance's own colour
/// (the island's rock times a random factor, times the clutter's rock gain): the JS's pebbles' grey vertex colours
/// average about 0.86 of the instance's colour, lighter on top.
const ROCK_LEVEL: f32 = 0.86;
/// The bushes' leaf colour under the instance's tint (gain 1.4 and `nature.wgsl`'s 1.35 on the atlas): the scan's
/// texture has a mean luminance of 0.5 and its own hue (the rooibos's olive-brown); this brings it to the luminance
/// of the JS's scrub crown and half way to its green. (The first trial, worked out from the palette, came out at
/// (36, 40, 17) on screen beside the old bush's (82, 93, 39): a dense crown of needles shades itself.)
const BUSH_COLOUR: [f32; 3] = [0.21, 0.36, 0.15];

/// The bushes' far level (from 40 m) is the JS's scrub crown: its own colours times this, towards the scan's darker,
/// less yellow green.
pub const FAR_SCRUB: [f32; 3] = [0.58, 0.64, 0.56];

/// The rocks' and stones' normal maps, steepened: at 1 a rock at 2 m read smooth, a photograph on a blob (the scans'
/// relief is in their geometry, which the levels of detail simplify away).
const NORMAL_GAIN: f32 = 1.7;

/// One shape: its levels and its material.
#[derive(Clone)]
pub struct Shape {
    pub lods: Vec<Handle<Mesh>>,
    /// one per level (a bush's last level is the JS's crown, with its own)
    pub materials: Vec<Handle<NatureMaterial>>,
    pub ranges: Vec<VisibilityRange>,
    /// it casts a shadow
    pub casts: bool,
}

/// The shapes for the clutter (they shrink into the ground with distance) and for the scrub (they do not).
#[derive(Resource, Clone, Default)]
pub struct Flora {
    pub rocks: Vec<Shape>,
    pub stones: Vec<Shape>,
    pub bushes: Vec<Shape>,
    /// the scrub's bushes (the forest's material: no shrink)
    pub scrub: Vec<Shape>,
    /// for the log: triangles at each level, per kind (the first shape's)
    pub tris: Vec<(String, Vec<usize>)>,
}

// The clutter shrinks into the ground with distance from the camera (`nature.wgsl` `clutter_shrink`), in the shadow
// passes too: there the shaders measure from the view's LOD origin, which the engine sets to the camera's place for a
// directional light's cascades. (The first pass wrote the camera's place into these materials, `eye`: a written
// material has every entity that wears it prepared again: 3.7 ms a frame in flight, then a longer frame every 6 m.)

impl Flora {
    /// The shape an instance gets, by its seed (0..1; a hash of it, so that the shape does not follow the rank the
    /// seed also is).
    pub fn pick(shapes: &[Shape], seed: f32) -> Option<&Shape> {
        if shapes.is_empty() {
            return None;
        }
        let h = (seed as f64 * 7.919 + 0.31).fract();
        shapes.get(((h * shapes.len() as f64) as usize).min(shapes.len() - 1))
    }

    pub fn of(&self, kind: Kind) -> &[Shape] {
        match kind {
            Kind::Rock => &self.rocks,
            Kind::Stone => &self.stones,
            Kind::Bush => &self.bushes,
        }
    }
}

/// `NGC_FLORA=0` keeps the JS's meshes.
pub fn enabled() -> bool {
    !std::env::var("NGC_FLORA").is_ok_and(|v| v == "0")
}

/// One level of a shape as read from a `.mesh`.
struct Level {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    leaf: Vec<u8>,
    idx: Vec<u32>,
}

/// Reads a `.mesh` (pack.mjs writes it): shapes, each a list of levels.
fn read_mesh(bytes: &[u8], what: &str) -> Vec<Vec<Level>> {
    let mut at = 0usize;
    let mut take = |n: usize| -> &[u8] {
        let s = &bytes[at..at + n];
        at += n;
        s
    };
    assert_eq!(take(4), b"NGCF", "{what}: not a flora mesh");
    let u32_of = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    assert_eq!(u32_of(take(4)), 1, "{what}: version");
    let shapes = u32_of(take(4)) as usize;
    let f32s = |s: &[u8]| -> Vec<f32> { s.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect() };
    let mut out = Vec::with_capacity(shapes);
    for _ in 0..shapes {
        let levels = u32_of(take(4)) as usize;
        let mut lv = Vec::with_capacity(levels);
        for _ in 0..levels {
            let n = u32_of(take(4)) as usize;
            let m = u32_of(take(4)) as usize;
            let pos = f32s(take(n * 12));
            let nor = f32s(take(n * 12));
            let uv = f32s(take(n * 8));
            let leaf = take((n + 3) & !3)[..n].to_vec();
            let idx = take(m * 4).as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
            lv.push(Level {
                pos: pos.as_chunks::<3>().0.to_vec(),
                nor: nor.as_chunks::<3>().0.to_vec(),
                uv: uv.as_chunks::<2>().0.to_vec(),
                leaf,
                idx,
            });
        }
        out.push(lv);
    }
    out
}

/// A level as the engine's mesh, in the slots `nature.wgsl` reads (nature.rs `mesh_from`): the vertex colour white
/// with `aCard` as its alpha (1 for a bush: both faces, cut out by the atlas), the scan's UVs first, (`aSway`,
/// `aLeaf`) second: the sway is the height above the root (the wind bends a vertex by it), the leaf flag the
/// flutter and the light through the leaves. Rocks and stones get tangents for their normal maps.
fn mesh_of(l: &Level, kind: Kind) -> Mesh {
    let card = if kind == Kind::Bush { 1.0 } else { 0.0 };
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, l.pos.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, l.nor.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32, 1.0, 1.0, card]; l.pos.len()]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, l.uv.clone());
    let sway = |p: &[f32; 3], leaf: u8| if kind == Kind::Bush { [p[1].max(0.0), leaf as f32] } else { [0.0, 0.0] };
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_1,
        l.pos.iter().zip(&l.leaf).map(|(p, &f)| sway(p, f)).collect::<Vec<_>>(),
    );
    mesh.insert_indices(Indices::U32(l.idx.clone()));
    if kind != Kind::Bush
        && let Err(e) = mesh.generate_tangents()
    {
        warn!("flora: no tangents ({e}): the normal map is not applied");
    }
    mesh
}

/// A decoded file as RGB8, top row first.
fn decode(bytes: &[u8], what: &str) -> (usize, usize, Vec<u8>) {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)
        .unwrap_or_else(|e| panic!("flora file {what}: {e}"))
        .to_rgb8();
    (img.width() as usize, img.height() as usize, img.into_raw())
}

/// An RGBA8 image (linear data, not colour) with its mip chain (2 x 2 box), repeating, trilinear, anisotropy 16
/// (`model::anisotropy`).
fn image_with_mips(w: usize, h: usize, rgba: Vec<u8>) -> Image {
    let (mut lw, mut lh) = (w, h);
    let mut level = rgba;
    let mut data = level.clone();
    let mut levels = 1;
    while lw > 1 || lh > 1 {
        let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
        let mut next = vec![0u8; nw * nh * 4];
        for j in 0..nh {
            for i in 0..nw {
                for c in 0..4 {
                    let mut s = 0u32;
                    for (dj, di) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                        let (x, y) = ((i * 2 + di).min(lw - 1), (j * 2 + dj).min(lh - 1));
                        s += level[(y * lw + x) * 4 + c] as u32;
                    }
                    next[(j * nw + i) * 4 + c] = ((s + 2) / 4) as u8;
                }
            }
        }
        data.extend_from_slice(&next);
        (level, lw, lh) = (next, nw, nh);
        levels += 1;
    }
    let mut image = Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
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

/// A set's images, decoded: [colour, normal, occlusion-roughness] for rocks and stones, [colour with the cut-out
/// as alpha] for a bush.
fn images_of(s: &Set) -> Vec<Image> {
    let (w, h, c) = decode(s.c, &format!("{}_c", s.id));
    if s.kind == Kind::Bush {
        let (aw, ah, a) = decode(s.n, &format!("{}_a", s.id));
        assert_eq!((aw, ah), (w, h), "{}: the cut-out's size", s.id);
        let rgba = (0..w * h).flat_map(|i| [c[i * 3], c[i * 3 + 1], c[i * 3 + 2], a[i * 3]]).collect();
        return vec![image_with_mips(w, h, rgba)];
    }
    let colour = (0..w * h).flat_map(|i| [c[i * 3], c[i * 3 + 1], c[i * 3 + 2], 255]).collect();
    // the normal: x | y side by side, z rebuilt (+z out of the surface); the slopes steepened by [`NORMAL_GAIN`]
    let (nw, nh, n) = decode(s.n, &format!("{}_n", s.id));
    assert_eq!((nw, nh), (2 * w, h), "{}: the normal map's size", s.id);
    let mut normal = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = (n[(y * nw + x) * 3] as f32 / 127.5 - 1.0, n[(y * nw + w + x) * 3] as f32 / 127.5 - 1.0);
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
            let v = Vec3::new(nx * NORMAL_GAIN, ny * NORMAL_GAIN, nz).normalize_or(Vec3::Z);
            let (nx, ny, nz) = (v.x, v.y, v.z);
            let b = |v: f32| ((v * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            normal.extend_from_slice(&[b(nx), b(ny), b(nz), 255]);
        }
    }
    // occlusion | roughness at half size, enlarged by doubling (masks, not detail): R occlusion, G roughness, B metal 0
    let (mw, mh, m) = decode(s.m, &format!("{}_m", s.id));
    let hw = mw / 2;
    let mut masks = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = ((x * hw / w).min(hw - 1), (y * mh / h).min(mh - 1));
            masks.extend_from_slice(&[m[(sy * mw + sx) * 3], m[(sy * mw + hw + sx) * 3], 0, 255]);
        }
    }
    vec![image_with_mips(w, h, colour), image_with_mips(w, h, normal), image_with_mips(w, h, masks)]
}

/// A rock's or stone's material: the standard material with the scan's maps, opaque and single-sided (the depth
/// pass then needs no fragment stage); the nature extension for the instance colour, the shrink and the wind.
fn stone_material(img: &[Handle<Image>], p0: Vec4) -> NatureMaterial {
    NatureMaterial {
        base: StandardMaterial {
            // (the factor is stored halved)
            base_color: Color::linear_rgb(2.0 * ROCK_LEVEL, 2.0 * ROCK_LEVEL, 2.0 * ROCK_LEVEL),
            base_color_texture: Some(img[0].clone()),
            normal_map_texture: Some(img[1].clone()),
            metallic_roughness_texture: Some(img[2].clone()),
            occlusion_texture: Some(img[2].clone()),
            perceptual_roughness: 1.0,
            metallic: 0.0,
            reflectance: 0.3,
            cull_mode: Some(Face::Back),
            double_sided: false,
            alpha_mode: AlphaMode::Opaque,
            ..default()
        },
        // (the atlas is not read for a surface that is not a card: any texture will do)
        extension: NatureSurface { params: NatureParams { p0, p1: Vec4::ZERO }, atlas: img[0].clone() },
    }
}

/// Decodes the packed sets and builds their meshes and materials. `clutter_r`: the clutter's radius (its shrink);
/// the clutter's rock gain and the bushes' are clutter.rs's and nature.rs's (`gain_rock`, `gain_bush`).
pub fn build(
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    natures: &mut Assets<NatureMaterial>,
    clutter_r: f32,
    gain_rock: f32,
    gain_bush: f32,
    atlas: Handle<Image>,
) -> Flora {
    // the bushes' far level: the JS's scrub crown (`clutter_geos()[1]`, the leaf atlas), in the scan's colour. A
    // scanned bush's needles thin out to nothing past 40 m: from 60 m up the bushes below were gone.
    let crown = meshes.add(crate::nature::mesh_from(&ngc_models_world::nature::clutter_geos()[1].geometry()).0);
    let far = |p0: Vec4| {
        let mut m = crate::nature::material(atlas.clone(), p0, Vec4::ZERO);
        m.base.base_color = Color::linear_rgb(FAR_SCRUB[0], FAR_SCRUB[1], FAR_SCRUB[2]);
        m
    };
    let far_clutter = natures.add(far(Vec4::new(gain_bush, 1.0, clutter_r, 0.0)));
    let far_scrub = natures.add(far(Vec4::new(1.4, 0.0, 0.0, 0.0)));
    let t0 = std::time::Instant::now();
    let mut flora = Flora::default();
    let decoded: Vec<Vec<Image>> = std::thread::scope(|sc| {
        let jobs: Vec<_> = SETS.iter().map(|s| sc.spawn(move || images_of(s))).collect();
        jobs.into_iter().map(|j| j.join().expect("a flora set's thread")).collect()
    });
    for (s, imgs) in SETS.iter().zip(decoded) {
        let img: Vec<Handle<Image>> = imgs.into_iter().map(|i| images.add(i)).collect();
        let [a, b] = lod_ranges(s.kind);
        let ranges = [
            VisibilityRange { start_margin: 0.0..0.0, end_margin: a * 0.9..a * 1.1, use_aabb: false },
            VisibilityRange { start_margin: a * 0.9..a * 1.1, end_margin: b * 0.9..b * 1.1, use_aabb: false },
            VisibilityRange { start_margin: b * 0.9..b * 1.1, end_margin: 1.0e6..1.0e6, use_aabb: false },
        ];
        let (clutter_mat, scrub_mat) = if s.kind == Kind::Bush {
            let colour = Vec4::new(BUSH_COLOUR[0], BUSH_COLOUR[1], BUSH_COLOUR[2], 0.0);
            let m = |p0: Vec4| {
                let mut m = crate::nature::material(img[0].clone(), p0, Vec4::ZERO);
                // (the leaf colour: the vertex colour is white, the base colour carries it)
                m.base.base_color = Color::linear_rgb(colour.x, colour.y, colour.z);
                m
            };
            (
                natures.add(m(Vec4::new(gain_bush, 1.0, clutter_r, 0.0))),
                Some(natures.add(m(Vec4::new(1.4, 0.0, 0.0, 0.0)))),
            )
        } else {
            (natures.add(stone_material(&img, Vec4::new(gain_rock, 1.0, clutter_r, 0.0))), None)
        };
        // rocks and bushes cast shadows (stones are too small to): their shrink is measured from the camera's place in
        // the shadow passes as in the picture and its depth (nature.wgsl `clutter_eye`)
        let casts = s.kind != Kind::Stone;
        for (k, levels) in read_mesh(s.mesh, s.id).iter().enumerate() {
            let mut lods: Vec<Handle<Mesh>> = levels.iter().map(|l| meshes.add(mesh_of(l, s.kind))).collect();
            if k == 0 {
                flora.tris.push((s.id.to_string(), levels.iter().map(|l| l.idx.len() / 3).collect()));
            }
            let n = lods.len();
            let shape = |m: &Handle<NatureMaterial>, lods: Vec<Handle<Mesh>>, last: Option<&Handle<NatureMaterial>>| {
                let mut materials = vec![m.clone(); lods.len()];
                if let Some(l) = last {
                    materials[lods.len() - 1] = l.clone();
                }
                Shape { ranges: ranges[..lods.len()].to_vec(), lods, materials, casts }
            };
            match s.kind {
                Kind::Rock => flora.rocks.push(shape(&clutter_mat, lods, None)),
                Kind::Stone => flora.stones.push(shape(&clutter_mat, lods, None)),
                Kind::Bush => {
                    // the scan's two levels, then the JS's crown
                    lods.truncate(2.min(n));
                    lods.push(crown.clone());
                    flora.bushes.push(shape(&clutter_mat, lods.clone(), Some(&far_clutter)));
                    if let Some(m) = &scrub_mat {
                        flora.scrub.push(shape(m, lods, Some(&far_scrub)));
                    }
                }
            }
        }
    }
    info!(
        "flora: {} rocks, {} stones, {} bushes from {} scans, built in {:.0} ms; triangles per level {:?}",
        flora.rocks.len(),
        flora.stones.len(),
        flora.bushes.len(),
        SETS.len(),
        t0.elapsed().as_secs_f64() * 1e3,
        flora.tris
    );
    flora
}
