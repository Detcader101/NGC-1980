//! The surface detail's noise tile against the JS: native/golden/geo/detailnoise.json (exporter:
//! tools/golden/geo/detailnoise.mjs), renderkit/detail.js `noiseTexture()` (src/detailnoise.rs).

use ngc_geo::detailnoise::{DETAIL_BUMP, DETAIL_FAR, N, noise_texture};
use ngc_geo::model::{Filter, Wrap};
use ngc_golden::{Golden, f64_of, f64s, sha256_hex};

#[test]
fn the_noise_tile_is_the_js_tile_byte_for_byte() {
    let g = Golden::load("geo/detailnoise.json");
    let want = &g.case("noise")["output"];
    let t = noise_texture();
    assert_eq!((t.width as f64, t.height as f64), (f64_of(&want["width"]), f64_of(&want["height"])));
    assert_eq!(t.data.len() as f64, f64_of(&want["bytes"]));
    // readable checks first: the first 64 texels and four probes, then every byte by its hash
    let head: Vec<f64> = t.data[..256].iter().map(|&b| b as f64).collect();
    assert_eq!(head, f64s(&want["head"]), "the first 64 texels");
    for p in want["probes"].as_array().unwrap() {
        let (i, j) = (f64_of(&p["i"]) as usize, f64_of(&p["j"]) as usize);
        let got: Vec<f64> = t.data[(j * N + i) * 4..(j * N + i) * 4 + 4].iter().map(|&b| b as f64).collect();
        assert_eq!(got, f64s(&p["rgba"]), "texel {i}, {j}");
    }
    assert_eq!(sha256_hex(&t.data), want["sha256"].as_str().unwrap(), "all {} bytes", t.data.len());
    // three's constants: 1000 RepeatWrapping, 1006 LinearFilter, 1008 LinearMipmapLinearFilter
    assert_eq!((f64_of(&want["wrapS"]), f64_of(&want["wrapT"])), (1000.0, 1000.0));
    assert_eq!((t.wrap_s, t.wrap_t), (Wrap::Repeat, Wrap::Repeat));
    assert_eq!((f64_of(&want["magFilter"]), f64_of(&want["minFilter"])), (1006.0, 1008.0));
    assert_eq!((t.mag_filter, t.min_filter), (Filter::Linear, Filter::LinearMipmapLinear));
    assert_eq!(t.generate_mipmaps, want["generateMipmaps"].as_bool().unwrap());
    assert_eq!(t.flip_y, want["flipY"].as_bool().unwrap());
    assert_eq!(t.anisotropy as f64, f64_of(&want["anisotropy"]));
    assert_eq!(t.srgb, !want["colorSpace"].as_str().unwrap().is_empty());
    assert_eq!(t.name, want["name"].as_str().unwrap());
    assert_eq!((DETAIL_FAR, DETAIL_BUMP), (f64_of(&want["detailFar"]), f64_of(&want["detailBump"])));
}
