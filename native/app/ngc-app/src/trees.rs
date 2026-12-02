//! Trees and bushes of photographed cards (look work, a native addition: not in the JS).
//!
//! The JS's trees are a few flat-shaded limbs under a round crown of leaf cards drawn from its own leaf atlas; from
//! the air they read as lollipops. Here the island's oaks, maritime pines and maquis scrub (`natureplace` still says
//! where each stands, its kind, size, tilt and tint) are built by `native/tools/models/trees.mjs`:
//! - an atlas per species: twelve tiles of real foliage (clusters of a CC0 scan's leaves and twigs, Poly Haven:
//!   island_tree_02 for the oak, pine_sapling_small for the pine, searsia_lucida for the scrub; docs/ngc1980/CREDITS.md)
//!   rendered with their own cut-out and normals; three tiles of the whole tree (from two sides and from above) for
//!   the far level; one of the scan's bark;
//! - the tree: a trunk and limbs of bark (our own skeleton, in the JS's unit size), and a crown of a few dozen of
//!   those foliage cards at the branch ends, each turning to the eye about its pivot (`nature.wgsl` `card_corner`:
//!   never seen edge-on), at three levels: the detail, a mid level of fewer, larger cards, and the far level of
//!   three fixed cards (two crossed, one flat) of the whole tree, thinned as they turn edge-on.
//!
//! Drawn by `nature.wgsl` like every other plant (the wind, the leaf light, the instance's colour and seed), one
//! bindless material per species; `NGC_TREES=0` keeps the JS's trees in the same build.

use crate::nature::NatureMaterial;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// `NGC_TREES=0` keeps the JS's trees.
pub fn enabled() -> bool {
    !std::env::var("NGC_TREES").is_ok_and(|v| v == "0")
}

/// One species as trees.mjs packs it.
struct Src {
    id: &'static str,
    tree: &'static [u8],
    c: &'static [u8],
    a: &'static [u8],
    n: &'static [u8],
    /// the leaves' colour factor: the atlas's leaves have a mean luminance of 0.5 and the scan's own hue
    /// (trees-report.json `leaf_mean`); this brings them to the species' green under the instance's tint and gain
    leaf: [f32; 3],
    /// the bark's colour factor (the bark tile has a mean luminance of 0.5)
    bark: [f32; 3],
}

macro_rules! species {
    ($id:literal, $leaf:expr, $bark:expr) => {
        Src {
            id: $id,
            tree: include_bytes!(concat!("../assets/flora/tree_", $id, ".tree")),
            c: include_bytes!(concat!("../assets/flora/tree_", $id, "_c.webp")),
            a: include_bytes!(concat!("../assets/flora/tree_", $id, "_a.webp")),
            n: include_bytes!(concat!("../assets/flora/tree_", $id, "_n.webp")),
            leaf: $leaf,
            bark: $bark,
        }
    };
}

/// The oak, the pine, the scrub (`ngc_world::forest` BROAD, PINE, SCRUB). The leaf factors aim the leaves' albedo at
/// (0.075, 0.13, 0.035), (0.055, 0.10, 0.04), (0.06, 0.11, 0.035): a little darker and less saturated than the JS's
/// crowns (which stood brighter than the grass under them), as the target look's foliage is.
const SPECIES: [Src; 3] = [
    species!("broad", [0.095, 0.15, 0.19], [0.12, 0.12, 0.12]),
    species!("pine", [0.062, 0.108, 0.1], [0.18, 0.113, 0.1]),
    species!("scrub", [0.08, 0.127, 0.12], [0.095, 0.08, 0.063]),
];

/// The grass tufts (trees.mjs `grassSpecies`): four tufts of three crossed cards of the scan's own tufts, drawn by
/// the clutter's tuft materials (clutter.rs: the ground's grass colour, the shrink) with this atlas.
const GRASS: Src = species!("grass", [1.0, 1.0, 1.0], [1.0, 1.0, 1.0]);

/// The grass cards are drawn unless `NGC_GRASS=0` (the JS's blades). From a man's height they read as a rough meadow,
/// better than the blades; until app-flora3 they were off by default because from 13 m up (the village camera) each
/// card tuft's contact shadow was a dark wedge on the ground: the tufts are now laid flat in the depth prepass the
/// contact shadows read (nature_prepass.wgsl `GRASS_DEPTH_H`).
pub fn grass_enabled() -> bool {
    !std::env::var("NGC_GRASS").is_ok_and(|v| v == "0")
}

/// The grass: its tufts and its atlas.
#[derive(Clone)]
pub struct Grass {
    pub tufts: Vec<Handle<Mesh>>,
    pub atlas: Handle<Image>,
}

/// One species' levels and material.
#[derive(Clone)]
pub struct Species {
    pub lods: [Handle<Mesh>; 3],
    pub material: Handle<NatureMaterial>,
    pub tris: [usize; 3],
}

/// The species (by `ngc_world::forest` kind: 1 pine, 2 oak, 3 scrub).
#[derive(Resource, Clone)]
pub struct CardTrees {
    pub pine: Species,
    pub broad: Species,
    pub scrub: Species,
    /// the grass tufts (not with `NGC_GRASS=0`)
    pub grass: Option<Grass>,
    /// the scrub's material for the clutter's bushes (clutter.rs): the same, shrinking into the ground with distance
    pub scrub_clutter: Handle<NatureMaterial>,
}

impl CardTrees {
    pub fn of(&self, kind: u8) -> Option<&Species> {
        match kind {
            ngc_world::forest::PINE => Some(&self.pine),
            ngc_world::forest::BROAD => Some(&self.broad),
            ngc_world::forest::SCRUB => Some(&self.scrub),
            _ => None,
        }
    }
}

/// The levels of a `.tree` (trees.mjs writes it) as the engine's meshes, in the slots nature.wgsl reads.
fn read_tree(bytes: &[u8], what: &str) -> Vec<(Mesh, usize)> {
    let mut at = 0usize;
    let mut take = |n: usize| -> &[u8] {
        let s = &bytes[at..at + n];
        at += n;
        s
    };
    assert_eq!(take(4), b"NGCT", "{what}: not a tree");
    let u32_of = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    assert_eq!(u32_of(take(4)), 1, "{what}: version");
    let levels = u32_of(take(4)) as usize;
    let f32s = |s: &[u8]| -> Vec<f32> { s.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect() };
    let mut out = Vec::with_capacity(levels);
    for _ in 0..levels {
        let n = u32_of(take(4)) as usize;
        let m = u32_of(take(4)) as usize;
        let pos = f32s(take(n * 12));
        let nor = f32s(take(n * 12));
        let col = f32s(take(n * 16));
        let uv = f32s(take(n * 8));
        let uvb = f32s(take(n * 8));
        let idx: Vec<u32> = take(m * 4).as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos.as_chunks::<3>().0.to_vec());
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor.as_chunks::<3>().0.to_vec());
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col.as_chunks::<4>().0.to_vec());
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv.as_chunks::<2>().0.to_vec());
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uvb.as_chunks::<2>().0.to_vec());
        mesh.insert_indices(Indices::U32(idx));
        out.push((mesh, m / 3));
    }
    out
}

fn decode(bytes: &[u8], what: &str) -> (usize, usize, Vec<u8>) {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)
        .unwrap_or_else(|e| panic!("tree file {what}: {e}"))
        .to_rgb8();
    (img.width() as usize, img.height() as usize, img.into_raw())
}

/// The atlas's tiles: 4 x 4 of 256 texels in the colour half.
const TILE: usize = 256;
const GRID: usize = 4;

/// The atlas texture: 2048 x 1024 RGBA8, linear data; the left half the colour with the cut-out as alpha, the right
/// half the normals' x and y (z rebuilt in the shader) with the same alpha. Its mips keep each tile's coverage:
/// a box-filtered cut-out thins out with distance (a crown seen from the air would go to nothing), so in each mip
/// each tile's alpha is scaled until as many of its texels pass the shader's half-way cut as in the full size.
fn atlas(s: &Src) -> Image {
    let (cw, ch, c) = decode(s.c, &format!("tree_{}_c", s.id));
    let (aw, ah, a) = decode(s.a, &format!("tree_{}_a", s.id));
    let (nw, nh, n) = decode(s.n, &format!("tree_{}_n", s.id));
    assert!(
        cw == GRID * TILE && ch == cw && (aw, ah) == (cw, ch) && (nw, nh) == (2 * cw, ch),
        "tree_{}: the atlas's size",
        s.id
    );
    let (w, h) = (2 * cw, ch);
    let mut level = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..cw {
            let p = y * cw + x;
            let alpha = a[p * 3];
            let l = (y * w + x) * 4;
            level[l..l + 4].copy_from_slice(&[c[p * 3], c[p * 3 + 1], c[p * 3 + 2], alpha]);
            let r = (y * w + cw + x) * 4;
            level[r..r + 4].copy_from_slice(&[n[(y * nw + x) * 3], n[(y * nw + cw + x) * 3], 0, alpha]);
        }
    }
    // each tile's coverage at the full size
    let covered = |lv: &[u8], lw: usize, t: usize, k: f32| -> f32 {
        let ts = (TILE * lw / w).max(1);
        let (tx, ty) = ((t % GRID) * ts, (t / GRID) * ts);
        let mut n = 0;
        for y in ty..ty + ts {
            for x in tx..tx + ts {
                if lv[(y * lw + x) * 4 + 3] as f32 * k >= 127.5 {
                    n += 1;
                }
            }
        }
        n as f32 / (ts * ts) as f32
    };
    let want: Vec<f32> = (0..GRID * GRID).map(|t| covered(&level, w, t, 1.0)).collect();
    let mut data = level.clone();
    let (mut lw, mut lh, mut levels) = (w, h, 1u32);
    while lw > 1 || lh > 1 {
        let (nw2, nh2) = ((lw / 2).max(1), (lh / 2).max(1));
        let mut next = vec![0u8; nw2 * nh2 * 4];
        for j in 0..nh2 {
            for i in 0..nw2 {
                for ch in 0..4 {
                    let mut s = 0u32;
                    for (dj, di) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                        let (x, y) = ((i * 2 + di).min(lw - 1), (j * 2 + dj).min(lh - 1));
                        s += level[(y * lw + x) * 4 + ch] as u32;
                    }
                    next[(j * nw2 + i) * 4 + ch] = ((s + 2) / 4) as u8;
                }
            }
        }
        // the coverage kept, tile by tile (while a tile is still a few texels across)
        let ts = TILE * nw2 / w;
        if ts >= 2 {
            for (t, &goal) in want.iter().enumerate() {
                let (mut lo, mut hi) = (0.5f32, 8.0f32);
                for _ in 0..14 {
                    let mid = 0.5 * (lo + hi);
                    if covered(&next, nw2, t, mid) < goal {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let k = 0.5 * (lo + hi);
                let (tx, ty) = ((t % GRID) * ts, (t / GRID) * ts);
                for y in ty..ty + ts {
                    for x in tx..tx + ts {
                        for half in [0, nw2 / 2] {
                            let q = (y * nw2 + half + x) * 4 + 3;
                            next[q] = (next[q] as f32 * k).round().min(255.0) as u8;
                        }
                    }
                }
            }
        }
        data.extend_from_slice(&next);
        (level, lw, lh) = (next, nw2, nh2);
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
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: crate::model::anisotropy(),
        ..default()
    });
    image
}

/// Decodes the species (a thread each) and builds their meshes and materials. `gain`: the trees' (nature.rs, the JS's
/// 1.4).
pub fn build(
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    natures: &mut Assets<NatureMaterial>,
    gain: f32,
    clutter_r: f32,
) -> CardTrees {
    let t0 = std::time::Instant::now();
    let grass_on = grass_enabled();
    let (decoded, grass_atlas): (Vec<Image>, Option<Image>) = std::thread::scope(|sc| {
        let jobs: Vec<_> = SPECIES.iter().map(|s| sc.spawn(move || atlas(s))).collect();
        let g = grass_on.then(|| sc.spawn(|| atlas(&GRASS)));
        (
            jobs.into_iter().map(|j| j.join().expect("a tree species' thread")).collect(),
            g.map(|j| j.join().expect("the grass's thread")),
        )
    });
    let grass = grass_atlas.map(|img| Grass {
        tufts: read_tree(GRASS.tree, GRASS.id).into_iter().map(|(m, _)| meshes.add(m)).collect(),
        atlas: images.add(img),
    });
    let mut out = Vec::new();
    for (s, img) in SPECIES.iter().zip(decoded) {
        let atlas = images.add(img);
        // p1: the bark's colour, w 3 = a card tree (nature.wgsl: the bark tile, the cards' normals, no held-up mask)
        let mut m = crate::nature::material(
            atlas,
            Vec4::new(gain, 0.0, 0.0, 0.0),
            Vec4::new(s.bark[0], s.bark[1], s.bark[2], 3.0),
        );
        m.base.base_color = Color::linear_rgb(s.leaf[0], s.leaf[1], s.leaf[2]);
        let material = natures.add(m);
        let levels = read_tree(s.tree, s.id);
        assert_eq!(levels.len(), 3, "tree_{}: three levels", s.id);
        let tris = [levels[0].1, levels[1].1, levels[2].1];
        let mut it = levels.into_iter().map(|(mesh, _)| meshes.add(mesh));
        let lods = [it.next().unwrap(), it.next().unwrap(), it.next().unwrap()];
        out.push(Species { lods, material, tris });
    }
    info!(
        "trees: oak, pine and scrub of photographed cards, built in {:.0} ms; triangles per level {:?}",
        t0.elapsed().as_secs_f64() * 1e3,
        out.iter().map(|s| s.tris).collect::<Vec<_>>()
    );
    let mut it = out.into_iter();
    let (broad, pine, scrub) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
    // (the clutter's: p0.y 1 = it shrinks into the ground within the clutter's radius, p0.z)
    let mut m = natures.get(&scrub.material).expect("the scrub's material").clone();
    m.extension.params.p0 = Vec4::new(gain, 1.0, clutter_r, 0.0);
    let scrub_clutter = natures.add(m);
    CardTrees { broad, pine, scrub, grass, scrub_clutter }
}

/// For the frame-time tail in flight (the brief asks for it, the report's p99 and max alone are noisy): every frame's
/// time, and every 600 frames a line in the log with how many were longer than 10, 16.7 and 25 ms and the longest.
#[derive(Default)]
pub struct FrameTail {
    last: Option<std::time::Instant>,
    n: u32,
    over: [u32; 3],
    max: f32,
}

pub fn frame_tail(mut t: Local<FrameTail>) {
    let now = std::time::Instant::now();
    if let Some(last) = t.last {
        let ms = (now - last).as_secs_f32() * 1e3;
        t.n += 1;
        for (o, lim) in [10.0, 16.7, 25.0].iter().enumerate() {
            if ms > *lim {
                t.over[o] += 1;
            }
        }
        t.max = t.max.max(ms);
        if t.n == 600 {
            info!(
                "frame tail: of 600 frames {} over 10 ms, {} over 16.7, {} over 25; longest {:.1} ms",
                t.over[0], t.over[1], t.over[2], t.max
            );
            *t = FrameTail { last: Some(now), ..default() };
            return;
        }
    }
    t.last = Some(now);
}
