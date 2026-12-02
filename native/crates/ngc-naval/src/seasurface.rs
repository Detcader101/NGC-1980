//! `game/js/units/naval/seasurface.js`, its simulation side: what `updateSeaUniforms` hands the sea shader each frame
//! (the largest wave components, the whitecap threshold for the sea state, the main wave direction, the nearest ships
//! afloat). The GLSL itself (SEA_VS, SEA_FS_*, SEABED_GLSL) is the renderer's.

use crate::seamotion::{SEA_GAME_SCALE, Sea};
use ngc_core::jsmath;
use std::f64::consts::PI;

/// `SEA_N`: the components the ships and `seaElevation` use; `SEA_NV`: the ones the GPU draws; `SEA_SHIPS`: hull-foam
/// slots.
pub const SEA_N: usize = 14;
pub const SEA_NV: usize = 8;
pub const SEA_SHIPS: usize = 6;

/// `CAPS`: whitecap coverage per sea state (Monahan and O'Muircheartaigh, about 3x so it reads at game distances).
pub const CAPS: [f64; 8] = [0.0, 0.0, 0.0, 0.004, 0.012, 0.03, 0.07, 0.17];

/// `zOf(p)`: the inverse normal (Acklam's short form).
pub fn z_of(p: f64) -> f64 {
    let t = (-2.0 * jsmath::log(jsmath::min(p, 1.0 - p))).sqrt();
    let z = t
        - (2.515517 + 0.802853 * t + 0.010328 * t * t) / (1.0 + 1.432788 * t + 0.189269 * t * t + 0.001308 * t * t * t);
    if p < 0.5 { -z } else { z }
}
/// `capTh(c)`: the foam-noise level a crest must beat for coverage `c` (2 = none).
pub fn cap_th(c: f64) -> f64 {
    if c <= 0.0 { 2.0 } else { 0.5 + 0.13 * z_of(jsmath::max(1e-4, 1.0 - jsmath::min(0.95, c / 0.3))) }
}
/// `capAt(ss)`: the coverage at a (fractional) sea state.
pub fn cap_at(ss: f64) -> f64 {
    let i = jsmath::min(6.0, ss.floor());
    let f = ss - i;
    let i = i as usize;
    CAPS[i] + (CAPS[i + 1] - CAPS[i]) * f
}

/// The uniforms `createSeaUniforms` makes and `updateSeaUniforms` fills (the SEALIFE ones, `uSeaK` / `uUWCol`, are
/// kept by sealife.js).
#[derive(Clone, Debug, PartialEq)]
pub struct SeaUniforms {
    /// `uWave`: (kx, kz, amplitude, clock phase) per drawn component.
    pub wave: [[f64; 4]; SEA_NV],
    /// `uSeaP`: (Hs game m, whitecap threshold, state 0..1, -).
    pub sea_p: [f64; 4],
    /// `uSeaD`: the main direction the waves travel.
    pub sea_d: [f64; 2],
    /// `uShipP`: (x, z, cos yaw, sin yaw); `uShipD`: (half length, half beam, speed 0..1, on).
    pub ship_p: [[f64; 4]; SEA_SHIPS],
    pub ship_d: [[f64; 4]; SEA_SHIPS],
    /// `uSeaK`: (camera under water, its depth, turbidity, -); `uUWCol`: the water's colour round it.
    pub sea_k: [f64; 4],
    pub uw_col: [f64; 3],
}

impl Default for SeaUniforms {
    /// `createSeaUniforms()`.
    fn default() -> Self {
        SeaUniforms {
            wave: [[0.0, 0.0, 0.0, 1.0]; SEA_NV], // THREE.Vector4() is (0, 0, 0, 1)
            sea_p: [0.8, 2.0, 0.5, 0.0],
            sea_d: [0.0, -1.0],
            ship_p: [[0.0, 0.0, 0.0, 1.0]; SEA_SHIPS],
            ship_d: [[0.0, 0.0, 0.0, 1.0]; SEA_SHIPS],
            sea_k: [0.0, 0.0, 0.05, 0.0],
            uw_col: [0.08, 0.36, 0.44],
        }
    }
}

/// What `updateSeaUniforms` reads of a unit: `u.dims`, `u.gone`, `u.sinking`, `u.sky` (with `u.p.y`), `u.p`,
/// `u.yaw`, `u.speed`, `u.parts.waterline`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfShip {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    /// `u.dims` (L, W); `None` for a unit that is not a ship.
    pub dims: Option<(f64, f64)>,
    pub gone: bool,
    pub sinking: Option<f64>,
    pub sky: bool,
    /// `u.parts.waterline` (hl, hw).
    pub waterline: Option<(f64, f64)>,
    /// `u.speed` (`None` = undefined).
    pub speed: Option<f64>,
}

/// `updateSeaUniforms(U, sea, units, cam)`: once a frame. `cam` = (x, z).
pub fn update_sea_uniforms(u: &mut SeaUniforms, sea: &Sea, units: &[SurfShip], cam: (f64, f64)) {
    // the components by amplitude, largest first (a consistent comparator: V8's sort is stable here)
    let mut by_a: Vec<_> = sea.comps().to_vec();
    by_a.sort_by(|a, b| {
        let d = b.a - a.a;
        if d < 0.0 {
            std::cmp::Ordering::Less
        } else if d > 0.0 {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
    for i in 0..SEA_NV {
        match by_a.get(i) {
            None => u.wave[i] = [0.0; 4],
            Some(c) => u.wave[i] = [c.dx * c.kg, c.dz * c.kg, c.a * SEA_GAME_SCALE, c.ph % (PI * 2.0)],
        }
    }
    let ss_k = sea.ss / 7.0;
    u.sea_p = [sea.hs * SEA_GAME_SCALE, cap_th(cap_at(sea.ss)), ss_k, 0.0]; // y: the whitecap threshold (2 = none)
    u.sea_d = [-jsmath::sin(sea.dir), -jsmath::cos(sea.dir)];
    // ships: the nearest few afloat
    let mut near: Vec<&SurfShip> = units
        .iter()
        .filter(|s| s.dims.is_some() && !s.gone && s.sinking.is_none_or(|k| k < 6.0) && !(s.sky && s.y > 3.0))
        .collect();
    let dist = |s: &SurfShip| jsmath::hypot2(s.x - cam.0, s.z - cam.1);
    near.sort_by(|a, b| {
        let d = dist(a) - dist(b);
        if d < 0.0 {
            std::cmp::Ordering::Less
        } else if d > 0.0 {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
    for i in 0..SEA_SHIPS {
        let Some(s) = near.get(i) else {
            u.ship_d[i] = [0.0; 4];
            continue;
        };
        let (l, w) = s.dims.unwrap();
        let (hl, hw) = s.waterline.unwrap_or((l * 0.5, w * 0.38));
        u.ship_p[i] = [s.x, s.z, jsmath::cos(s.yaw), jsmath::sin(s.yaw)];
        let sp = match s.speed {
            Some(v) if v != 0.0 && !v.is_nan() => v,
            _ => 0.0,
        };
        u.ship_d[i] = [hl, hw, jsmath::min(1.0, sp.abs() / 6.0), 1.0];
    }
}
