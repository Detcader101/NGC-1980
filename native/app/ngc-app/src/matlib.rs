//! Texture sets for the built world: the photoscan layers of the JS's `renderkit/matlib.js` (branch
//! ngc/look-materials, MW2019-LOOK.md step 4) as two texture arrays for `unit.wgsl`.
//!
//! Seven CC0 scans from Poly Haven (docs/ngc1980/CREDITS.md), packed by the JS side's `tools/materials/pack.mjs` into
//! three lossy WebPs each (`assets/materials/<layer>_{c,n,m}.webp`, compiled into the program):
//! - `_c` 1024 x 1024 RGB: the albedo as a FACTOR on the game's own colour, stored divided by 2, 3 or 4 (the stored
//!   scale does not matter: the measured mean puts it back to exactly 1);
//! - `_n` 2048 x 1024 grey: the surface's slope, du | dv side by side (-1..1 as 0..1);
//! - `_m` 1536 x 512 grey: height | roughness | ambient occlusion at half size.
//!
//! They are put together as matlib.js's `ASM` shader does on the GPU: array A = factor rgb + height, array B = du,
//! dv, roughness, occlusion, each source read with its rows turned over (a texture's row 0 is the bottom there) and
//! the half-size planes enlarged bilinearly with wrap-round. Then `measureMeans`: per layer the mean factor (the
//! shader divides by it), the mean occlusion, and the perceptual gain that makes up for a contrasty factor reading
//! darker than its mean.
//!
//! **The ground's set** (look step 9, native only): nine more scans (grass, dry grass, forest floor, soil, mud, bedded
//! and massive rock, sand, shingle) packed by the same tool (now `native/tools/materials/`) and built into a second
//! pair of arrays for `terrain.wgsl`. The JS generates its ground layers on the GPU (renderkit/terrainmat.js); the
//! native build uses photographs of ground with the JS's rules for what lies where.
//!
//! **Not the same bytes as the JS's arrays:** the WebPs are decoded here by the `image` crate, there by Chrome; the two
//! decoders differ in the last bit or two (the chroma upsampling above all). This is look work, not parity work.
//! **Not here:** the JS's eight GENERATED layers (deck non-skid, olive drab paint, cotton, ERDL, steel plate, canvas,
//! rubber, hessian: graphs rendered on the GPU), so units, sandbags, painted steel and canvas keep the procedural
//! detail only; the decal atlas (bullet strikes, oil stains); wetness.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// A layer's side in texels (matlib.js's high tier).
pub const RES: usize = 1024;

/// One texture set (matlib.js `MAT_LAYERS`, the image layers): `tile` metres a repeat, `ao` occlusion strength (the
/// mean correction needs it). The rest of a layer's row (slope strength, roughness share, albedo strength, dust
/// response) is only the shader's: `unit.wgsl` `mat_t` / `mat_w`, in this order.
pub struct MatLayer {
    pub id: &'static str,
    pub tile: f32,
    pub ao: f32,
}

/// The layers, in the order of the arrays. (`unit.wgsl` has the same order as constants: M_CONCRETE ... M_WOOD.)
pub const LAYERS: [MatLayer; 7] = [
    MatLayer { id: "concrete", tile: 2.16, ao: 0.7 },
    MatLayer { id: "cfloor", tile: 2.0, ao: 0.7 },
    MatLayer { id: "plaster", tile: 2.0, ao: 0.6 },
    MatLayer { id: "brick", tile: 3.0, ao: 0.5 },
    MatLayer { id: "asphalt", tile: 2.08, ao: 0.6 },
    MatLayer { id: "dirt", tile: 2.0, ao: 0.7 },
    // (the scan's 10 cm boards at 1.6 m: 16 cm weatherboarding)
    MatLayer { id: "wood", tile: 1.6, ao: 0.7 },
];

/// The ground's layers (look step 9), in the order of its arrays (`terrain.wgsl` has the same order as constants:
/// G_GRASS ... G_GRAVEL). `tile` is the scan's real size; the shader chooses its own repeat for each use.
pub const GROUND_LAYERS: [MatLayer; 9] = [
    MatLayer { id: "grass", tile: 2.0, ao: 0.5 },
    MatLayer { id: "dry", tile: 2.0, ao: 0.5 },
    MatLayer { id: "forest", tile: 2.0, ao: 0.5 },
    MatLayer { id: "soil", tile: 1.3, ao: 0.6 },
    MatLayer { id: "mud", tile: 1.3, ao: 0.6 },
    MatLayer { id: "cliff", tile: 1.8, ao: 0.7 },
    MatLayer { id: "granite", tile: 2.4, ao: 0.7 },
    MatLayer { id: "sand", tile: 2.5, ao: 0.6 },
    MatLayer { id: "gravel", tile: 2.2, ao: 0.7 },
];

/// A layer's three packed files: colour, slopes, masks.
type LayerFiles = [&'static [u8]; 3];

macro_rules! layer_files {
    ($($id:literal),+ $(,)?) => {
        [$([
            include_bytes!(concat!("../assets/materials/", $id, "_c.webp")) as &[u8],
            include_bytes!(concat!("../assets/materials/", $id, "_n.webp")) as &[u8],
            include_bytes!(concat!("../assets/materials/", $id, "_m.webp")) as &[u8],
        ]),+]
    };
}

/// The packed files, in `LAYERS` order.
const FILES: [LayerFiles; 7] = layer_files!("concrete", "cfloor", "plaster", "brick", "asphalt", "dirt", "wood");
/// The packed files, in `GROUND_LAYERS` order.
const GROUND_FILES: [LayerFiles; 9] =
    layer_files!("grass", "dry", "forest", "soil", "mud", "cliff", "granite", "sand", "gravel");

/// The two arrays and what `measureMeans` found: per layer `k` = the mean correction for r, g, b and the gain.
pub struct MatLib {
    pub a: Image,
    pub b: Image,
    pub k: Vec<Vec4>,
    /// for the log: the mean factor (x 2) and the mean occlusion of each layer
    pub means: Vec<[f32; 4]>,
}

/// A decoded file as RGB8 rows, top row first.
struct Src {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
}

fn decode(bytes: &[u8], what: &str) -> Src {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)
        .unwrap_or_else(|e| panic!("texture set file {what}: {e}"))
        .to_rgb8();
    Src { w: img.width() as usize, h: img.height() as usize, rgb: img.into_raw() }
}

/// matlib.js `plane(t, k, S, d, chn)`: one channel of plane `k` (side `s`, at x offset `k * s`) of a source, at
/// texel `d` of a `RES` destination whose rows run upwards: the source's rows are read turned over; a source smaller
/// than the destination is enlarged bilinearly with wrap-round, one the same size is copied (the JS's box filter
/// for a larger source is not needed: no source is larger than 1024).
fn plane(src: &Src, k: usize, s: usize, dx: usize, dy: usize, chn: usize) -> f32 {
    let at = |x: usize, y: usize| src.rgb[((s - 1 - y) * src.w + k * s + x) * 3 + chn] as f32;
    if s == RES {
        return at(dx, dy);
    }
    let scale = s as f32 / RES as f32;
    let (sx, sy) = ((dx as f32 + 0.5) * scale - 0.5, (dy as f32 + 0.5) * scale - 0.5);
    let (ix, iy) = (sx.floor(), sy.floor());
    let (fx, fy) = (sx - ix, sy - iy);
    let wrap = |v: f32| (v as i64).rem_euclid(s as i64) as usize;
    let (x0, y0, x1, y1) = (wrap(ix), wrap(iy), wrap(ix + 1.0), wrap(iy + 1.0));
    let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * fx;
    let bot = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * fx;
    top + (bot - top) * fy
}

/// A layer's mip chain: the RES x RES image, then each smaller level (2 x 2 box, data not colour) down to 1 x 1.
/// Returns the bytes and the number of levels.
fn mip_chain(layer: Vec<u8>) -> (Vec<u8>, u32) {
    let mut data = Vec::new();
    let mut levels = 0;
    {
        let (mut level, mut side) = (layer, RES);
        loop {
            data.extend_from_slice(&level);
            levels += 1;
            if side == 1 {
                break;
            }
            let half = side / 2;
            let mut next = vec![0u8; half * half * 4];
            for j in 0..half {
                for i in 0..half {
                    for c in 0..4 {
                        let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                            .iter()
                            .map(|(di, dj)| level[((j * 2 + dj) * side + i * 2 + di) * 4 + c] as u32)
                            .sum();
                        next[(j * half + i) * 4 + c] = ((s + 2) / 4) as u8;
                    }
                }
            }
            (level, side) = (next, half);
        }
    }
    (data, levels)
}

/// One array: the layers' mip chains one after another; repeating, trilinear, anisotropy 16 (matlib.js's high tier is 8:
/// `model::anisotropy`).
fn array_image(chains: Vec<(Vec<u8>, u32)>) -> Image {
    let levels = chains[0].1;
    let layers = chains.len();
    let data: Vec<u8> = chains.into_iter().flat_map(|(d, _)| d).collect();
    let mut image = Image::new(
        Extent3d { width: RES as u32, height: RES as u32, depth_or_array_layers: layers as u32 },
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

/// One layer, built: its two mip chains, its mean correction and gain, and the means for the log.
struct Built {
    a: (Vec<u8>, u32),
    b: (Vec<u8>, u32),
    k: Vec4,
    means: [f32; 4],
}

/// The built world's set: decodes the files and builds the arrays and the means, a layer a thread (1.2 s on one
/// thread, measured; a quarter of a second on seven).
pub fn build() -> MatLib {
    build_set(&LAYERS, &FILES)
}

/// The ground's set.
pub fn build_ground() -> MatLib {
    build_set(&GROUND_LAYERS, &GROUND_FILES)
}

/// A pair of one-texel arrays of `layers` layers: what a material binds when its set is switched off (a binding
/// needs an array texture of the right kind whether or not the shader reads it).
pub fn placeholder(layers: usize) -> (Image, Image) {
    let one = || {
        Image::new(
            Extent3d { width: 1, height: 1, depth_or_array_layers: layers as u32 },
            TextureDimension::D2,
            vec![128u8; layers * 4],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        )
    };
    (one(), one())
}

fn build_set(layers: &'static [MatLayer], files: &'static [LayerFiles]) -> MatLib {
    let built: Vec<Built> = std::thread::scope(|sc| {
        let jobs: Vec<_> = layers.iter().zip(files).map(|(l, f)| sc.spawn(move || build_layer(l, f))).collect();
        jobs.into_iter().map(|j| j.join().expect("a texture set's thread")).collect()
    });
    let (mut k, mut means) = (Vec::new(), Vec::new());
    let (mut la, mut lb) = (Vec::new(), Vec::new());
    for b in built {
        k.push(b.k);
        means.push(b.means);
        la.push(b.a);
        lb.push(b.b);
    }
    MatLib { a: array_image(la), b: array_image(lb), k, means }
}

fn build_layer(layer: &MatLayer, files: &LayerFiles) -> Built {
    {
        let id = layer.id;
        let c = decode(files[0], &format!("{id}_c"));
        let n = decode(files[1], &format!("{id}_n"));
        let m = decode(files[2], &format!("{id}_m"));
        assert_eq!((c.w, c.h), (RES, RES), "{id}_c");
        assert_eq!((n.w, n.h), (2 * RES, RES), "{id}_n");
        assert_eq!((m.w, m.h), (3 * m.h, m.h), "{id}_m");
        let ms = m.h;
        let (mut a, mut b) = (vec![0u8; RES * RES * 4], vec![0u8; RES * RES * 4]);
        let byte = |v: f32| (v + 0.5).floor().clamp(0.0, 255.0) as u8;
        for y in 0..RES {
            for x in 0..RES {
                let o = (y * RES + x) * 4;
                a[o] = byte(plane(&c, 0, RES, x, y, 0));
                a[o + 1] = byte(plane(&c, 0, RES, x, y, 1));
                a[o + 2] = byte(plane(&c, 0, RES, x, y, 2));
                a[o + 3] = byte(plane(&m, 0, ms, x, y, 0));
                b[o] = byte(plane(&n, 0, RES, x, y, 0));
                b[o + 1] = byte(plane(&n, 1, RES, x, y, 0));
                b[o + 2] = byte(plane(&m, 1, ms, x, y, 0));
                b[o + 3] = byte(plane(&m, 2, ms, x, y, 0));
            }
        }
        // ---- measureMeans: the mean factor and occlusion (the deepest mip), and the perceptual gain: the factor's
        // luminance over its mean at 32 x 32 points of mip 0, 1 / E[f^(1 / 2.2)]^2.2, capped at 1.6
        let count = (RES * RES) as f64;
        let mean =
            |buf: &[u8], ch: usize| buf.as_chunks::<4>().0.iter().map(|p| p[ch] as f64).sum::<f64>() / count / 255.0;
        let mc = [mean(&a, 0), mean(&a, 1), mean(&a, 2)];
        let ao = mean(&b, 3);
        let lum = |r: f64, g: f64, bl: f64| r * 0.2126 + g * 0.7152 + bl * 0.0722;
        let mref = lum(mc[0], mc[1], mc[2]).max(0.02);
        let mut g = 0.0;
        for j in 0..32 {
            for i in 0..32 {
                // a point on a texel corner: the bilinear fetch is the mean of the four texels round it
                let (cx, cy) = (i * RES / 32 + RES / 64, j * RES / 32 + RES / 64);
                let mut s = [0.0f64; 3];
                for (dx, dy) in [(0usize, 0usize), (1, 0), (0, 1), (1, 1)] {
                    let o = ((cy - 1 + dy) * RES + cx - 1 + dx) * 4;
                    for (ch, v) in s.iter_mut().enumerate() {
                        *v += a[o + ch] as f64 / 255.0 / 4.0;
                    }
                }
                g += (lum(s[0], s[1], s[2]) / mref).max(0.0).powf(1.0 / 2.2);
            }
        }
        let g = (g / 1024.0).powf(2.2);
        let gain = 1.0 + (1.0 / g.max(0.2) - 1.0).clamp(0.0, 1.0).min(0.6);
        let ao_eff = 1.0 - layer.ao as f64 * (1.0 - ao);
        let corr = |v: f64| (0.5 / v.max(0.05) / ao_eff.max(0.5)) as f32;
        Built {
            k: Vec4::new(corr(mc[0]), corr(mc[1]), corr(mc[2]), gain as f32),
            means: [(mc[0] * 2.0) as f32, (mc[1] * 2.0) as f32, (mc[2] * 2.0) as f32, ao as f32],
            a: mip_chain(a),
            b: mip_chain(b),
        }
    }
}
