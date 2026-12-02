//! game/js/units/infantry/locomotion.js; no vector-library expressions.
use ngc_core::jsmath as m;
const TAU: f64 = std::f64::consts::PI * 2.0;
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}

pub fn step_length(speed: f64, stance: &str) -> f64 {
    if stance == "prone" {
        0.45
    } else if speed < 1.52 {
        0.5 + 0.17 * speed
    } else if speed < 2.74 {
        0.76 + (speed - 1.52) * 0.123
    } else {
        0.91 + (speed - 2.74) * 0.23
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GaitFoot {
    pub support: bool,
    pub lift: f64,
    pub pitch: f64,
    pub along: f64,
}

pub fn gait_foot(phase: f64, speed: f64, side: f64, stride: f64) -> GaitFoot {
    let run = clamp((speed - 1.5) / 3.5, 0.0, 1.0);
    let support = 0.55 - 0.23 * run;
    let u = ((phase / TAU + side * 0.5) % 1.0 + 1.0) % 1.0;
    let blend = clamp(speed / 0.3, 0.0, 1.0);
    let amplitude = blend * blend * (3.0 - 2.0 * blend);
    let span = stride * support * amplitude;
    let mut out = GaitFoot { support: u < support, lift: 0.0, pitch: 0.0, along: 0.0 };
    if out.support {
        out.along = span * (1.0 - 2.0 * u / support);
    } else {
        let t = (u - support) / (1.0 - support);
        out.along = -span + 2.0 * span * t - span / (std::f64::consts::PI * support) * m::sin(TAU * t);
        let s = m::sin(std::f64::consts::PI * t);
        out.lift = (0.09 + 0.14 * run) * (s * s) * amplitude;
        out.pitch = -0.34 * m::sin(TAU * t) * amplitude;
    }
    out
}
