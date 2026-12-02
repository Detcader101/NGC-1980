//! The surface detail's noise tile: `noiseTexture()` of game/js/renderkit/detail.js.
//!
//! One generated 256 x 256 RGBA texture that every detailed material samples instead of computing noise per pixel.
//! R: value-noise fbm with features 1/4 to 1/16 of the tile; G: fbm 1/16 to 1/64; B: white noise per texel (pores,
//! aggregate); A: ridges (`|noise - 0.5|`, near 0 on a thin line: cracks). All four channels tile. The mip chain
//! band-limits the noise, so detail does not shimmer at a distance.
//!
//! Golden: native/golden/geo/detailnoise.json (the bytes' SHA-256), test tests/detailnoise.rs.

use crate::model::{Filter, Texture, Wrap};

/// The texture's side, in texels.
pub const N: usize = 256;

/// The detail's range and bump strength on the high tier (`DETAIL_U`: rkDFar 150 m, rkDBump 1).
pub const DETAIL_FAR: f64 = 150.0;
pub const DETAIL_BUMP: f64 = 1.0;

/// `noiseTexture()`: repeat wrapping, linear magnification, trilinear minification with generated mipmaps,
/// anisotropy 1, no colour space (data), not flipped.
pub fn noise_texture() -> Texture {
    let mut a = vec![0u8; N * N * 4];
    // the JS's own generator: s = (s * 1664525 + 1013904223) >>> 0, as a fraction of 2^32
    let mut s: u32 = 1980;
    let mut rnd = move || -> f64 {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        s as f64 / 4_294_967_296.0
    };
    // a lattice of P x P random values, kept as the JS keeps them (a Float32Array)
    let mut lat = |p: usize| -> Vec<f32> { (0..p * p).map(|_| rnd() as f32).collect() };
    // periodic value noise, x and y in lattice units
    let vn = |g: &[f32], p: usize, x: f64, y: f64| -> f64 {
        let (xi, yi) = (x.floor(), y.floor());
        let (fx, fy) = (x - xi, y - yi);
        let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let wrap = |i: f64| (i as i64).rem_euclid(p as i64) as usize;
        let (i0, j0) = (wrap(xi), wrap(yi));
        let (i1, j1) = ((i0 + 1) % p, (j0 + 1) % p);
        let (ca, cb) = (g[j0 * p + i0] as f64, g[j0 * p + i1] as f64);
        let (cc, cd) = (g[j1 * p + i0] as f64, g[j1 * p + i1] as f64);
        ca + (cb - ca) * u + (cc - ca) * v + (ca - cb - cc + cd) * u * v
    };
    let oct: Vec<(usize, Vec<f32>)> = [4, 8, 16, 32, 64].iter().map(|&p| (p, lat(p))).collect();
    let ridge = (12usize, lat(12));
    let byte = |v: f64| -> u8 { (v + 0.5).floor().clamp(0.0, 255.0) as u8 };
    let nf = N as f64;
    for j in 0..N {
        for i in 0..N {
            let at = |p: usize| (i as f64 / nf * p as f64, j as f64 / nf * p as f64);
            let n = |k: usize| {
                let (x, y) = at(oct[k].0);
                vn(&oct[k].1, oct[k].0, x, y)
            };
            let r = n(0) * 0.5 + n(1) * 0.3 + n(2) * 0.2;
            let g = n(2) * 0.5 + n(3) * 0.3 + n(4) * 0.2;
            let (x, y) = at(ridge.0);
            let rd = (vn(&ridge.1, ridge.0, x, y) - 0.5).abs() * 2.0;
            let o = (j * N + i) * 4;
            a[o] = byte(r * 255.0);
            a[o + 1] = byte(g * 255.0);
            a[o + 2] = byte(rnd() * 255.0);
            a[o + 3] = byte(rd * 255.0);
        }
    }
    let mut t = Texture::data_texture("rk-detail-noise", N as u32, N as u32, a);
    t.wrap_s = Wrap::Repeat;
    t.wrap_t = Wrap::Repeat;
    t.mag_filter = Filter::Linear;
    t.min_filter = Filter::LinearMipmapLinear;
    t.generate_mipmaps = true;
    t.anisotropy = 1;
    t
}
