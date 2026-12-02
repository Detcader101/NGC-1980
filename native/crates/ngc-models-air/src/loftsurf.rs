//! `gridArrays` of game/js/units/air/loftkit.js over any surface object. The JS passes whatever has `at`, `normal`,
//! `z0`, `z1`: a `bodySurface`, a wrapped one (tomcatgeo.js `canopyGeo`'s `Sx`: phi taken modulo 2 pi) or a hand-made
//! one (`nacelleGeo`'s superellipse duct with a dummy normal). `ngc_geo::loftkit::grid_arrays` takes a `BodySurface`
//! only, so this is the same function line for line over the [`Surface`] trait (TODO(ngc-geo): make the kit's generic).

use ngc_core::jsmath as m;
use ngc_geo::loftkit::{BodySurface, GridArrays, GridUv, TAU};

/// What `gridArrays` reads of `S`: `at(z, phi, o)`, `normal(z, phi, o)`, `z0`, `z1`.
pub trait Surface {
    fn at(&self, z: f64, phi: f64) -> [f64; 3];
    fn normal(&self, z: f64, phi: f64) -> [f64; 3];
    fn z0(&self) -> f64;
    fn z1(&self) -> f64;
}

impl Surface for BodySurface {
    fn at(&self, z: f64, phi: f64) -> [f64; 3] {
        BodySurface::at(self, z, phi)
    }
    fn normal(&self, z: f64, phi: f64) -> [f64; 3] {
        BodySurface::normal(self, z, phi)
    }
    fn z0(&self) -> f64 {
        self.z0
    }
    fn z1(&self) -> f64 {
        self.z1
    }
}

/// `{ ...S, at: (z, p, o) => S.at(z, (p + TAU) % TAU, o), normal: ... }`: phi wrapped into 0..2 pi.
pub struct Wrapped<'a, S: Surface>(pub &'a S);

impl<S: Surface> Surface for Wrapped<'_, S> {
    fn at(&self, z: f64, phi: f64) -> [f64; 3] {
        self.0.at(z, (phi + TAU) % TAU)
    }
    fn normal(&self, z: f64, phi: f64) -> [f64; 3] {
        self.0.normal(z, (phi + TAU) % TAU)
    }
    fn z0(&self) -> f64 {
        self.0.z0()
    }
    fn z1(&self) -> f64 {
        self.0.z1()
    }
}

/// A surface from closures (`{ at, normal, z0, z1 }` written in place).
pub struct FnSurface<A: Fn(f64, f64) -> [f64; 3], N: Fn(f64, f64) -> [f64; 3]> {
    pub at: A,
    pub normal: N,
    pub z0: f64,
    pub z1: f64,
}

impl<A: Fn(f64, f64) -> [f64; 3], N: Fn(f64, f64) -> [f64; 3]> Surface for FnSurface<A, N> {
    fn at(&self, z: f64, phi: f64) -> [f64; 3] {
        (self.at)(z, phi)
    }
    fn normal(&self, z: f64, phi: f64) -> [f64; 3] {
        (self.normal)(z, phi)
    }
    fn z0(&self) -> f64 {
        self.z0
    }
    fn z1(&self) -> f64 {
        self.z1
    }
}

/// `gridArrays(S, zs, phis, { off, keep, uv, flip, mirrorLeft })` (keep and the options as in `ngc_geo::loftkit`).
pub fn grid_arrays<S: Surface + ?Sized>(
    s: &S,
    zs: &[f64],
    phis: &[f64],
    off: f64,
    keep: Option<&dyn Fn(usize, usize) -> bool>,
    uv: GridUv,
    flip: bool,
    mirror_left: bool,
) -> GridArrays {
    let (nz, np) = (zs.len(), phis.len());
    let mut position = vec![0f32; nz * np * 3];
    let mut normal = vec![0f32; nz * np * 3];
    let mut uvs = vec![0f32; nz * np * 2];
    for i in 0..nz {
        for j in 0..np {
            let k = i * np + j;
            let p = s.at(zs[i], phis[j]);
            let n = s.normal(zs[i], phis[j]);
            position[k * 3] = (p[0] + n[0] * off) as f32;
            position[k * 3 + 1] = (p[1] + n[1] * off) as f32;
            position[k * 3 + 2] = (p[2] + n[2] * off) as f32;
            normal[k * 3] = n[0] as f32;
            normal[k * 3 + 1] = n[1] as f32;
            normal[k * 3 + 2] = n[2] as f32;
            let t = match &uv {
                GridUv::Func(f) => f(zs[i], phis[j]),
                _ => [(zs[i] - s.z0()) / (s.z1() - s.z0()), phis[j] / TAU],
            };
            uvs[k * 2] = t[0] as f32;
            uvs[k * 2 + 1] = t[1] as f32;
        }
    }
    if let GridUv::Arc = uv {
        let pp = |i: usize, j: usize| {
            let b = (i * np + j) * 3;
            [position[b] as f64, position[b + 1] as f64, position[b + 2] as f64]
        };
        let dist = |a: [f64; 3], b: [f64; 3]| m::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
        for j in 0..np {
            let mut u = 0.0;
            for i in 0..nz {
                if i > 0 {
                    u += dist(pp(i, j), pp(i - 1, j));
                }
                uvs[(i * np + j) * 2] = u as f32;
            }
        }
        for i in 0..nz {
            let mut acc = vec![0.0];
            for j in 1..np {
                acc.push(acc[j - 1] + dist(pp(i, j), pp(i, j - 1)));
            }
            let total = acc[np - 1];
            for j in 0..np {
                let ph = ((phis[j] % TAU) + TAU) % TAU;
                let left = ph > std::f64::consts::PI + 1e-6 || (j == np - 1 && np > 1);
                uvs[(i * np + j) * 2 + 1] = (if left { total - acc[j] } else { acc[j] }) as f32;
                if left && mirror_left {
                    uvs[(i * np + j) * 2] = -uvs[(i * np + j) * 2];
                }
            }
        }
    }
    let mut index = Vec::new();
    for i in 0..nz.saturating_sub(1) {
        for j in 0..np.saturating_sub(1) {
            if let Some(keep) = keep
                && !keep(i, j)
            {
                continue;
            }
            let a = (i * np + j) as u32;
            let b = a + 1;
            let d = a + np as u32;
            let c = d + 1;
            if flip {
                index.extend_from_slice(&[a, b, d, b, c, d]);
            } else {
                index.extend_from_slice(&[a, d, b, b, d, c]);
            }
        }
    }
    GridArrays { position, normal, uv: uvs, index }
}
