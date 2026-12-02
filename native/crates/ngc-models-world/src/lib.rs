//! The built world as data: the meshes the JS builds on the terrain, for the program to draw.
//!
//! - [`models`], [`townkit`], [`arch`]: the building and prop recipes (`game/js/world/models.js`, `townkit.js`,
//!   `arch.js`) on `ngc_geo::worldkit::Geo` (kit.js), expression by expression, drawing the same dice;
//! - [`gfx`]: `world/gfx.js` (the vertex-colour convention, the world and ground materials as descriptions,
//!   `geoFrom`);
//! - [`chunkgen`]: `world/chunkgen.js` `buildGeo` / `buildChunk` (one chunk's roads, lots, buildings, poles, props,
//!   trees as five merged meshes, the power wires and the spots the ambient life needs);
//! - [`airbasemesh`]: `world/airbasemesh.js` (the air base);
//! - [`structures`]: `world/structures.js` (the faction structures on the islands);
//! - [`nature`], [`natureplace`], [`natureshader`], [`outcrops`]: `renderkit/nature.js` and `renderkit/outcrops.js` (the
//!   tree species, scrub, ground clutter and rock outcrops as geometry, where their instances stand round the camera,
//!   and the formulas of their shaders).
//!
//! Engine-free: the output is `ngc_geo` data (`GeoBuild` buffers, `BufferGeometry`, `Model`, `Material`).

pub mod airbasemesh;
pub mod arch;
pub mod chunkgen;
pub mod gfx;
pub mod models;
pub mod nature;
pub mod natureplace;
pub mod natureshader;
pub mod outcrops;
pub mod structures;
pub mod townkit;

use ngc_core::jsmath::to_int32;
use ngc_core::rng::Mulberry32;
use ngc_world::layout::{Item, P};

/// `rng(seed)` of world/rng.js with its helpers, as the recipes take it (`r()`, `r.pick`, `r.int`).
#[derive(Clone, Debug)]
pub struct Rng(pub Mulberry32);

impl Rng {
    /// `rng(seed)`: `seed | 0` stirred with 0x9e3779b9.
    pub fn new(seed: f64) -> Rng {
        Rng(Mulberry32::world(to_int32(seed)))
    }
    /// `r()`.
    #[inline]
    pub fn f(&mut self) -> f64 {
        self.0.next_f64()
    }
    /// `r.pick(a)`.
    #[inline]
    pub fn pick<T: Copy>(&mut self, a: &[T]) -> T {
        a[self.0.pick_index(a.len())]
    }
    /// `r.int(lo, hi)`.
    #[inline]
    pub fn int(&mut self, lo: f64, hi: f64) -> f64 {
        self.0.int(lo, hi)
    }
}

/// JS truthiness of an item property (absent, 0, NaN, '' and false are false).
pub fn truthy(it: &Item, k: &str) -> bool {
    match it.get(k) {
        None => false,
        Some(P::N(v)) => *v != 0.0 && !v.is_nan(),
        Some(P::S(s)) => !s.is_empty(),
        Some(P::B(b)) => *b,
    }
}

/// `v || d` for a number.
#[inline]
pub fn or(v: f64, d: f64) -> f64 {
    if v == 0.0 || v.is_nan() { d } else { v }
}

/// `it.k ?? d` for a numeric property.
#[inline]
pub fn num_or(it: &Item, k: &str, d: f64) -> f64 {
    match it.get(k) {
        Some(P::N(v)) => *v,
        _ => d,
    }
}

/// A string property (`it.kind`, `it.crop`...), `None` when absent.
pub fn str_of<'a>(it: &'a Item, k: &str) -> Option<&'a str> {
    match it.get(k) {
        Some(P::S(s)) => Some(s),
        _ => None,
    }
}

/// `it.seed | 0`.
#[inline]
pub fn seed_of(it: &Item) -> i32 {
    to_int32(it.num("seed"))
}

/// A colour property (a hex number) as `col(hex)` reads it.
#[inline]
pub fn hex(v: f64) -> u32 {
    to_int32(v) as u32
}
