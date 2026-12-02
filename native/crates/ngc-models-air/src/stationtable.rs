//! `game/js/stationtable.js`: station tables from traced three-views (shared by the UH-1H and, later, other aircraft).
//!
//! `sampler`, `frontSampler`, `pl`, `smooth01` and `stationKeys` are line for line the functions units/air/loftkit.js
//! distilled from this file, already ported (and golden-tested) as `ngc_geo::loftkit`: they are re-exported here.
//! `stationList` differs: this one rounds the stops to 4 decimals (`toFixed(4)`), loftkit's to 5.

use ngc_core::jsmath as m;
use ngc_core::jsutil::to_fixed_num;
pub use ngc_geo::loftkit::{FrontRow, Sampler, StationParams, front_sampler, pl, sampler, smooth01, station_keys};

/// `stationList(ranges, extra)`: stops at `toFixed(4)`, deduplicated as a JS `Set` (0 and -0 are one value, the
/// first inserted kept), ascending.
pub fn station_list(ranges: &[[f64; 3]], extra: &[f64]) -> Vec<f64> {
    let mut s: Vec<f64> = Vec::new();
    let mut add = |v: f64| {
        if !s.contains(&v) {
            s.push(v);
        }
    };
    for &[a, b, st] in ranges {
        let n = m::max(1.0, m::round((b - a) / st));
        let mut i = 0.0;
        while i <= n {
            add(to_fixed_num(a + (b - a) * i / n, 4));
            i += 1.0;
        }
    }
    for &e in extra {
        add(to_fixed_num(e, 4));
    }
    // (p, q) => p - q: consistent, so V8's sort is a stable sort
    s.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    s
}

/// `pl(pts)` as a closure, the way the JS holds it (`const NOSE_BOT = pl([...])`).
pub fn pl_fn(pts: &'static [[f64; 2]]) -> impl Fn(f64) -> f64 {
    move |z| pl(pts, z)
}
