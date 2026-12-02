//! Fixed-seed 2D gradient noise and the land outside the control zone: `noise`, `fbm`, `ridged`, `wildH` of
//! `game/js/world.js`. Pure maths; the same world every run.

use std::sync::OnceLock;

use ngc_core::jsmath::{cos, max, min, sin, to_int32, to_uint32};

use crate::mix;
use crate::sites::{BOUND, SEA_FLOOR};

/// The permutation table: a Fisher-Yates shuffle driven by an LCG whose product is formed in a double (it passes
/// 2^53, so it is rounded before the `>>> 0`; the port repeats exactly that).
fn perm() -> &'static [u8; 512] {
    static PERM: OnceLock<[u8; 512]> = OnceLock::new();
    PERM.get_or_init(|| {
        let mut a = [0u8; 256];
        for (i, v) in a.iter_mut().enumerate() {
            *v = i as u8;
        }
        let mut s: u32 = 1234567;
        for i in (1..=255usize).rev() {
            s = to_uint32(s as f64 * 1103515245.0 + 12345.0);
            let j = (s % (i as u32 + 1)) as usize;
            a.swap(i, j);
        }
        let mut p = [0u8; 512];
        for (i, v) in p.iter_mut().enumerate() {
            *v = a[i & 255];
        }
        p
    })
}

const GX: [f64; 8] = [1.0, -1.0, 1.0, -1.0, 1.414, -1.414, 0.0, 0.0];
const GZ: [f64; 8] = [1.0, 1.0, -1.0, -1.0, 0.0, 0.0, 1.414, -1.414];

#[inline]
fn grad(h: u8, dx: f64, dz: f64) -> f64 {
    let h = (h & 7) as usize;
    GX[h] * dx + GZ[h] * dz
}

/// 2D gradient noise, about -0.7..0.7.
pub fn noise(x: f64, z: f64) -> f64 {
    let p = perm();
    let xi = x.floor();
    let zi = z.floor();
    let xf = x - xi;
    let zf = z - zi;
    let xx = (to_int32(xi) & 255) as usize;
    let zz = (to_int32(zi) & 255) as usize;
    let u = xf * xf * xf * (xf * (xf * 6.0 - 15.0) + 10.0);
    let v = zf * zf * zf * (zf * (zf * 6.0 - 15.0) + 10.0);
    let a = grad(p[p[xx] as usize + zz], xf, zf);
    let b = grad(p[p[xx + 1] as usize + zz], xf - 1.0, zf);
    let c = grad(p[p[xx] as usize + zz + 1], xf, zf - 1.0);
    let d = grad(p[p[xx + 1] as usize + zz + 1], xf - 1.0, zf - 1.0);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

/// Fractal sum of `oct` octaves, normalised.
pub fn fbm(mut x: f64, mut z: f64, oct: u32) -> f64 {
    let mut s = 0.0;
    let mut a = 1.0;
    let mut n = 0.0;
    for _ in 0..oct {
        s += noise(x, z) * a;
        n += a;
        a *= 0.5;
        let t = x * 1.6 - z * 1.2;
        z = x * 1.2 + z * 1.6;
        x = t + 17.3;
    }
    s / n
}

/// Sharp crests: `1 - |noise|`, squared, each octave weighted by the last (rugged on the ridges).
pub fn ridged(mut x: f64, mut z: f64, oct: u32) -> f64 {
    let mut s = 0.0;
    let mut a = 1.0;
    let mut w = 1.0;
    let mut n = 0.0;
    for _ in 0..oct {
        let mut r = 1.0 - noise(x, z).abs() * 1.6;
        r = if r < 0.0 { 0.0 } else { r * r };
        s += r * a * w;
        n += a;
        w = min(1.0, r * 1.8);
        a *= 0.5;
        let t = x * 1.7 - z * 1.1;
        z = x * 1.1 + z * 1.7;
        x = t - 9.1;
    }
    s / n
}

/// `sm` as `world.js` spells it (clamp by `Math.min` / `Math.max`).
#[inline]
fn sm_w(a: f64, b: f64, x: f64) -> f64 {
    let t = min(1.0, max(0.0, (x - a) / (b - a)));
    t * t * (3.0 - 2.0 * t)
}

/// Rolling hills (the original Zarch landscape).
fn hills(x: f64, z: f64) -> f64 {
    14.0 * sin(x * 0.035 + 1.3) * cos(z * 0.04)
        + 9.0 * sin(x * 0.09 + z * 0.07)
        + 5.0 * sin(z * 0.13 - x * 0.05)
        + 2.5 * sin(x * 0.31) * sin(z * 0.27)
        + 8.0
}

/// How far outside the zone, and the land: `< 0` sea, `> 0` land. Returns `(near, land)`.
fn landness(x: f64, z: f64) -> (f64, f64) {
    let d = max(x.abs(), z.abs()) - BOUND;
    let near = sm_w(400.0, 2400.0, d);
    let land = (fbm(x / 7000.0 + 31.7, z / 7000.0 - 12.3, 4) * 1.7 + 0.04) * near - (1.0 - near) * 0.5;
    (near, land)
}

/// The natural ground beyond the control zone: open sea for a kilometre or two round the zone, then continents with
/// coasts, lowlands and mountain ranges.
pub fn wild_h(x: f64, z: f64) -> f64 {
    let (near, land) = landness(x, z);
    if land < -0.12 {
        return SEA_FLOOR - 26.0 * near * min(1.0, -land * 2.0); // open sea, deepening offshore
    }
    let coast = sm_w(-0.02, 0.25, land);
    let low = 2.0 + coast * (40.0 + 45.0 * fbm(x / 1900.0 + 3.1, z / 1900.0 - 8.4, 3)) + coast * hills(x, z) * 0.5; // plains and hills
    let belt = sm_w(-0.08, 0.24, fbm(x / 8000.0 - 7.1, z / 8000.0 + 3.3, 3)); // where the mountain ranges run
    let r = ridged(x / 2400.0, z / 2400.0, 5);
    let mtn = belt * coast * r * r * 1700.0; // ranges, peaks past 1 km
    mix(SEA_FLOOR - 4.0, low + mtn, sm_w(-0.12, 0.0, land))
}

/// `forestAt(x, z, h, slopeY)`: forests on gentle slopes between the beach and the tree line (~360 m).
pub fn forest_at(x: f64, z: f64, h: f64, slope_y: f64) -> bool {
    h > 3.5
        && h < 360.0 - 60.0 * noise(x / 300.0, z / 300.0)
        && slope_y > 0.82
        && fbm(x / 1700.0 + 5.5, z / 1700.0 + 9.2, 3) > -0.08
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sm;

    #[test]
    fn perm_is_a_permutation() {
        let p = perm();
        let mut seen = [false; 256];
        for &v in &p[..256] {
            seen[v as usize] = true;
        }
        assert!(seen.iter().all(|&s| s));
        assert_eq!(&p[..256], &p[256..]);
    }

    #[test]
    fn noise_is_zero_on_the_lattice_and_bounded() {
        assert_eq!(noise(0.0, 0.0), 0.0);
        assert_eq!(noise(17.0, -4.0), 0.0);
        let mut g = ngc_core::rng::Mulberry32::new(7);
        for _ in 0..10_000 {
            let v = noise(g.range(-500.0, 500.0), g.range(-500.0, 500.0));
            assert!(v.abs() < 1.0, "{v}");
        }
    }

    #[test]
    fn the_two_smoothsteps_agree() {
        let mut g = ngc_core::rng::Mulberry32::new(9);
        for _ in 0..10_000 {
            let (a, b, x) = (g.range(-5.0, 5.0), g.range(-5.0, 5.0), g.range(-8.0, 8.0));
            assert_eq!(sm(a, b, x).to_bits(), sm_w(a, b, x).to_bits());
        }
    }
}
