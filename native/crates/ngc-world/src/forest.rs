//! Woods and scrub: a port of `game/js/world/forest.js` (`zoneWood`, `forestTile`, `treeKind`, `scrubTile`) and of
//! `forestAt` in `game/js/world.js` (in `noise.rs`).
//!
//! Stable world-aligned tiles on a 12 m lattice: a tree belongs to exactly one tile and comes back at exactly the same
//! position and scale. The height function and `clearedAt` generate the lived-in world lazily ([`Net`]): call order
//! matters as everywhere in the net, and the tiles keep the JS order (rows of z, then x; height, the two slope
//! samples, forestAt, clearedAt).

use ngc_core::jsmath::{hypot2, hypot3, max, sin, to_int32};
use ngc_core::rng::hash2;

use crate::net::Net;
use crate::noise::{fbm, forest_at, noise};
use crate::sites::{BOUND, ISLANDS};

/// `hash(i, j)` of forest.js (`natureHash`): the integer lattice hash (`hash2` with s = 0).
#[inline]
pub fn nature_hash(i: f64, j: f64) -> f64 {
    hash2(i, j, 0.0)
}

/// `zoneWood(x, z)`: the control zone's woodland field (main.js's zone trees use the same).
pub fn zone_wood(x: f64, z: f64) -> bool {
    fbm(x / 900.0 + 5.5, z / 900.0 + 9.2, 3) + 0.3 * noise(x / 240.0 + 1.3, z / 240.0 - 4.1) > 0.12
}

/// `nearSite`: within a site's radius + 200 m (farmland and towns round each place).
fn near_site(x: f64, z: f64) -> bool {
    for i in ISLANDS.iter() {
        let r = i.r + 200.0;
        if (x - i.x).abs() < r && (z - i.z).abs() < r && hypot2(x - i.x, z - i.z) < r {
            return true;
        }
    }
    false
}

/// A height function for the tiles: islandH in the game (`Net::island_h`).
pub type Height<'a> = &'a mut dyn FnMut(&mut Net, f64, f64) -> f64;

/// `forestTile(x0, z0, size, height)`: the trees of a square tile, `[x, y, z, scale]` each.
pub fn forest_tile(net: &mut Net, x0: f64, z0: f64, size: f64, height: Height) -> Vec<f64> {
    const S: f64 = 12.0;
    let mut out = Vec::new();
    for j in (z0 / S).floor() as i64..=((z0 + size) / S).floor() as i64 {
        for i in (x0 / S).floor() as i64..=((x0 + size) / S).floor() as i64 {
            let (fi, fj) = (i as f64, j as f64);
            let x = (fi + nature_hash(fi, fj) * 0.9) * S;
            let z = (fj + nature_hash(fj, fi * 7.0 + 3.0) * 0.9) * S;
            if x < x0 || x >= x0 + size || z < z0 || z >= z0 + size || nature_hash(fi * 3.0 + 1.0, fj) < 0.35 {
                continue;
            }
            if max(x.abs(), z.abs()) < BOUND + 300.0 && (!zone_wood(x, z) || near_site(x, z)) {
                continue; // woods in the zone too, off the sites' ground
            }
            let y = height(net, x, z);
            if y < 3.0 {
                continue;
            }
            let sy = 2.0 / hypot3(2.0, height(net, x + 2.0, z) - y, height(net, x, z + 2.0) - y);
            if !forest_at(x, z, y, sy) || net.cleared_at(x, z) {
                continue;
            }
            out.extend([x, y, z, 2.0 + nature_hash(fi + 11.0, fj * 5.0) * 1.6]);
        }
    }
    out
}

/// Tree kinds (`TREE_KINDS`).
pub const TREE_KINDS: [&str; 4] = ["fir", "pine", "broad", "scrub"];
pub const FIR: u8 = 0;
pub const PINE: u8 = 1;
pub const BROAD: u8 = 2;
pub const SCRUB: u8 = 3;

fn smooth01(t: f64) -> f64 {
    let t = if t < 0.0 {
        0.0
    } else if t > 1.0 {
        1.0
    } else {
        t
    };
    t * t * (3.0 - 2.0 * t)
}

/// `treeKind(x, z, y, u, geo)`: which tree grows where. `geo`: the zone island's geology ("granite", "volcanic",
/// "limestone", "sandstone"; another name counts as 0.4 pine bias) or None on the mainland; `u`: a 0..1 hash.
pub fn tree_kind(x: f64, z: f64, y: f64, u: f64, geo: Option<&str>) -> u8 {
    let v = nature_hash(to_int32((x * 3.7).floor()) as f64, to_int32((z * 3.1).floor()) as f64);
    // stands: species come in groups (a low-frequency field), not salt and pepper
    let stand = sin(x * 0.011 + sin(z * 0.007) * 2.1) * 0.5 + sin(z * 0.013 - x * 0.004) * 0.5;
    if let Some(geo) = geo {
        let pine_bias = match geo {
            "granite" => 0.38,
            "volcanic" => 0.5,
            "limestone" => 0.62,
            "sandstone" => 0.35,
            _ => 0.4,
        };
        let coast = if y < 6.0 { 0.25 } else { 0.0 };
        return if u * 0.6 + (stand * 0.5 + 0.5) * 0.4 < pine_bias + coast { PINE } else { BROAD };
    }
    let fir = smooth01((y - 170.0 + 50.0 * stand) / 90.0); // the fir belt starts ~170-220 m
    if v < fir {
        return FIR;
    }
    let pine = if y < 40.0 { 0.7 } else { 0.35 + 0.25 * stand };
    if u < pine { PINE } else { BROAD }
}

/// `scrubTile(x0, z0, size, height)`: maquis on the wild lands' open dry ground, `[x, y, z, scale]` each.
pub fn scrub_tile(net: &mut Net, x0: f64, z0: f64, size: f64, height: Height) -> Vec<f64> {
    const S: f64 = 12.0;
    let mut out = Vec::new();
    for j in (z0 / S).floor() as i64..=((z0 + size) / S).floor() as i64 {
        for i in (x0 / S).floor() as i64..=((x0 + size) / S).floor() as i64 {
            let (fi, fj) = (i as f64, j as f64);
            if nature_hash(fi * 5.0 + 7.0, fj * 3.0 + 1.0) > 0.38 {
                continue;
            }
            let x = (fi + 0.15 + nature_hash(fi + 3.0, fj * 11.0) * 0.7) * S;
            let z = (fj + 0.15 + nature_hash(fj + 9.0, fi * 13.0) * 0.7) * S;
            if x < x0 || x >= x0 + size || z < z0 || z >= z0 + size || max(x.abs(), z.abs()) < BOUND + 300.0 {
                continue;
            }
            let y = height(net, x, z);
            if y < 2.5 || y > 330.0 {
                continue;
            }
            let sy = 2.0 / hypot3(2.0, height(net, x + 2.0, z) - y, height(net, x, z + 2.0) - y);
            if sy < 0.7 || forest_at(x, z, y, sy) && nature_hash(fi, fj * 7.0) < 0.7 || net.cleared_at(x, z) {
                continue;
            }
            out.extend([x, y, z, 0.7 + nature_hash(fi * 2.0 + 1.0, fj + 5.0) * 0.9]);
        }
    }
    out
}
