//! (scale1, a native option beside the exact port) The air-defence rows on `Scale::Real` (findings/native-scale.md).
//! Kept out of `tune.rs`, which is generated from the JS.

use super::tune::{Def, def};
use std::sync::LazyLock;

/// (scale1, a native option) The air-defence units on `Scale::Real`: the M163 VADS with its published figures (the
/// M61A1's M56 at 1,030 m/s, 3,000 rounds a minute, a tracer stream out to its maximum effective range against
/// aircraft, 1,200 m: TM 43-0001-27, FM 44-1-2 (1984) 1-6). Every other unit keeps its source row (findings/
/// native-scale.md: the SHILKA's and the CIWS's muzzle velocities were not read; the TALON and the LANCE are
/// fictional; the missiles' figures were not read).
pub static VADS_REAL: LazyLock<Def> = LazyLock::new(|| {
    let mut d = *def("vads");
    let g = d.gun.as_mut().unwrap();
    g.range = 1200.0;
    g.near = 1200.0;
    g.rate = 0.02;
    g.speed = 1030.2;
    g.flak_rate = None;
    d
});

/// (scale1) The row a unit of `key` is built with on `scale`.
pub fn def_on(scale: ngc_air::rounds::Scale, key: &str) -> &'static Def {
    if scale.real() && key == "vads" { &VADS_REAL } else { def(key) }
}

/// (scale1) The real round a unit's gun fires on `Scale::Real` (None: the source rules).
pub fn ball_of(scale: ngc_air::rounds::Scale, key: &str) -> Option<ngc_air::rounds::Ball> {
    (scale.real() && key == "vads").then_some(ngc_air::rounds::Ball::M56)
}
