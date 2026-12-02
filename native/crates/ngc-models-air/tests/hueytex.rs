//! hueyhifi.js buildTextures (and hueygeo.js bake / vnoise / fbm / hash2 / glyphs) against
//! tools/golden/models/hueytex.mjs: the UH-1H's ten baked textures, byte for byte, at the desktop resolution, the XR
//! one, and with stencil planes (a fixed stub pattern: the lettering path); then the noise building blocks.
//!
//! A texture passes when its SHA-256 equals the JS's. When one does not, the test prints the bands of columns and the
//! grid texels that differ, and with NGC_TEXDUMP=<dir> (raw bytes from `TEXDUMP=<dir> node
//! tools/golden/models/hueytex.mjs`) the count of differing bytes and the largest difference.

use ngc_golden::{Golden, Tol, compare, f64s, sha256_hex};
use ngc_models_air::hueygeo::{Bake, fbm, hash2, vnoise};
use ngc_models_air::hueytex::{GLYPH_TEXT, HueyGlyphs, HueyTextures, bake_huey_textures, huey_surfaces};
use std::time::Instant;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/hueytex.json"))
}

/// The exporter's stub canvas alpha (hueytex.mjs glyphPattern).
fn glyph_pattern(x: usize, y: usize, w: usize, h: usize) -> u8 {
    let a = (x as u32 + 1).wrapping_mul(0x9e3779b1);
    let b = (y as u32 + w as u32 * 131 + h as u32).wrapping_mul(0x85ebca6b);
    let v = (a ^ b) >> 24;
    if v < 110 { 0 } else { v as u8 }
}

fn stub_glyphs() -> HueyGlyphs {
    HueyGlyphs::from_planes(|t| {
        let mut a = vec![0u8; t.w * t.h];
        for y in 0..t.h {
            for x in 0..t.w {
                a[y * t.w + x] = glyph_pattern(x, y, t.w, t.h);
            }
        }
        Some(a)
    })
}

/// The bake's arrays in the exporter's order (skin.map, skin.aux ... glassMask.aux).
fn arrays(t: &HueyTextures) -> Vec<(&Bake, bool)> {
    let mut v = Vec::new();
    for b in [&t.skin, &t.dog, &t.fin, &t.door, &t.glass_mask] {
        v.push((b, true));
        v.push((b, false));
    }
    v
}

fn band_sha(data: &[u8], w: usize, h: usize, bands: usize, b: usize) -> String {
    let bw = w / bands;
    let mut part = Vec::with_capacity(bw * h * 4);
    for j in 0..h {
        part.extend_from_slice(&data[(j * w + b * bw) * 4..(j * w + (b + 1) * bw) * 4]);
    }
    sha256_hex(&part)
}

/// Compares one variant; returns (textures hash-equal, textures).
fn check_variant(name: &str, t: &HueyTextures) -> (usize, usize) {
    let c = golden().case(name);
    let bands = c["input"]["bands"].as_u64().unwrap() as usize;
    let grid = c["input"]["grid"].as_u64().unwrap() as usize;
    let want = c["output"]["textures"].as_array().unwrap();
    let got = arrays(t);
    assert_eq!(got.len(), want.len(), "{name}: texture count");
    let named = t.textures();
    let dump = std::env::var("NGC_TEXDUMP").ok();
    let mut equal = 0;
    for (i, ((b, is_map), w)) in got.iter().zip(want).enumerate() {
        let tex = &named[i];
        let tname = w["name"].as_str().unwrap();
        let l = format!("{name} {tname}");
        // what the program needs to know: name, size, colour space, sampler settings
        assert_eq!(tex.name, tname, "{l}: name");
        assert_eq!(tex.width as u64, w["width"].as_u64().unwrap(), "{l}: width");
        assert_eq!(tex.height as u64, w["height"].as_u64().unwrap(), "{l}: height");
        assert_eq!(tex.srgb, w["srgb"].as_bool().unwrap(), "{l}: colour space");
        assert_eq!(tex.srgb, *is_map, "{l}: map is sRGB, aux is data");
        let wrap = |x: ngc_geo::model::Wrap| match x {
            ngc_geo::model::Wrap::Repeat => "repeat",
            ngc_geo::model::Wrap::ClampToEdge => "clamp",
            ngc_geo::model::Wrap::MirroredRepeat => "mirror",
        };
        let filt = |x: ngc_geo::model::Filter| match x {
            ngc_geo::model::Filter::Nearest => "nearest",
            ngc_geo::model::Filter::NearestMipmapNearest => "nearest-mipmap-nearest",
            ngc_geo::model::Filter::NearestMipmapLinear => "nearest-mipmap-linear",
            ngc_geo::model::Filter::Linear => "linear",
            ngc_geo::model::Filter::LinearMipmapNearest => "linear-mipmap-nearest",
            ngc_geo::model::Filter::LinearMipmapLinear => "linear-mipmap-linear",
        };
        assert_eq!(wrap(tex.wrap_s), w["wrapS"].as_str().unwrap(), "{l}: wrapS");
        assert_eq!(wrap(tex.wrap_t), w["wrapT"].as_str().unwrap(), "{l}: wrapT");
        assert_eq!(filt(tex.mag_filter), w["magFilter"].as_str().unwrap(), "{l}: magFilter");
        assert_eq!(filt(tex.min_filter), w["minFilter"].as_str().unwrap(), "{l}: minFilter");
        assert_eq!(tex.generate_mipmaps, w["generateMipmaps"].as_bool().unwrap(), "{l}: generateMipmaps");
        assert_eq!(tex.flip_y, w["flipY"].as_bool().unwrap(), "{l}: flipY");
        assert_eq!(tex.anisotropy as u64, w["anisotropy"].as_u64().unwrap(), "{l}: anisotropy");
        assert_eq!(w["format"], "rgba", "{l}: format");
        assert_eq!(w["type"], "u8", "{l}: type");
        let data: &[u8] = &tex.data;
        assert_eq!(data, if *is_map { &b.map[..] } else { &b.aux[..] }, "{l}: the Texture carries the bake");
        let (wd, ht) = (tex.width as usize, tex.height as usize);
        if sha256_hex(data) == w["sha"].as_str().unwrap() {
            equal += 1;
            continue;
        }
        // locate the mismatch
        let bad: Vec<usize> =
            (0..bands).filter(|&k| band_sha(data, wd, ht, bands, k) != w["bands"][k].as_str().unwrap()).collect();
        let wg = f64s(&w["grid"]);
        let (mut gdiff, mut gmax) = (0usize, 0i32);
        let mut first = Vec::new();
        for gj in 0..grid {
            for gi in 0..grid {
                let x = ((gi as f64 + 0.5) * wd as f64 / grid as f64).floor() as usize;
                let y = ((gj as f64 + 0.5) * ht as f64 / grid as f64).floor() as usize;
                for ch in 0..4 {
                    let g = data[(y * wd + x) * 4 + ch] as i32;
                    let jv = wg[(gj * grid + gi) * 4 + ch] as i32;
                    if g != jv {
                        gdiff += 1;
                        gmax = gmax.max((g - jv).abs());
                        if first.len() < 8 {
                            first.push(format!("({x},{y})[{ch}] {g} vs {jv}"));
                        }
                    }
                }
            }
        }
        println!("{l}: hash differs; bands {bad:?} of {bands}; grid {gdiff} bytes differ (max {gmax}): {first:?}");
        if let Some(dir) = &dump {
            let p = std::path::Path::new(dir).join(format!("{name}.{tname}.rgba"));
            let js = std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            assert_eq!(js.len(), data.len());
            let mut n = 0usize;
            let mut mx = 0i32;
            let mut texels = std::collections::BTreeSet::new();
            for (k, (a, bb)) in data.iter().zip(&js).enumerate() {
                if a != bb {
                    n += 1;
                    mx = mx.max((*a as i32 - *bb as i32).abs());
                    texels.insert(k / 4);
                }
            }
            let ex: Vec<String> = texels.iter().take(6).map(|&t| format!("({},{})", t % wd, t / wd)).collect();
            println!(
                "{l}: {n} of {} bytes differ ({} texels), largest difference {mx}; first texels {ex:?}",
                data.len(),
                texels.len()
            );
        }
    }
    (equal, want.len())
}

#[test]
fn noise_building_blocks() {
    let c = golden().case("noise");
    let pts = c["input"]["pts"].as_array().unwrap();
    let ints = c["input"]["ints"].as_array().unwrap();
    let p: Vec<[f64; 2]> = pts.iter().map(|v| [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()]).collect();
    let q: Vec<[f64; 2]> = ints.iter().map(|v| [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()]).collect();
    let vn: Vec<f64> = p.iter().map(|&[x, y]| vnoise(x, y)).collect();
    let fb: Vec<f64> = p.iter().map(|&[x, y]| fbm(x, y)).collect();
    let hs: Vec<f64> = q.iter().map(|&[a, b]| hash2(a, b)).collect();
    for (label, got, key) in [("vnoise", vn, "vnoise"), ("fbm", fb, "fbm"), ("hash2", hs, "hash2")] {
        let s = compare(label, &got, &f64s(&c["output"][key]), Tol::EXACT);
        println!("{}", s.summary());
        s.assert_ok();
    }
}

fn run(name: &str, xr: bool, glyphs: &HueyGlyphs) {
    let (s, d) = huey_surfaces();
    let t0 = Instant::now();
    let t = bake_huey_textures(&s, &d, xr, glyphs);
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let (eq, n) = check_variant(name, &t);
    println!("{name}: {eq} / {n} textures hash-equal (bake {ms:.0} ms)");
    assert_eq!(eq, n, "{name}: every texture byte-identical to the JS");
}

#[test]
fn desktop_bake() {
    run("desktop", false, &HueyGlyphs::none());
}

#[test]
fn xr_bake() {
    run("xr", true, &HueyGlyphs::none());
}

#[test]
fn stencil_path_bake() {
    let g = stub_glyphs();
    assert!(g.army.has_canvas() && GLYPH_TEXT.len() == 8);
    run("glyphs", false, &g);
}
