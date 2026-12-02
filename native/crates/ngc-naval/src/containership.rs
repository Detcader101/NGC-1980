//! `game/js/units/naval/containership.js`, the simulation side: the RUNAWAY supply ship (an autonomous container
//! feeder, real size): the deck plan, the container stacks and the deckhouse roof as standing surfaces, the
//! waterline, the forecastle laser. Deck contract: deck y = 4. The meshes (hull, containers, decals) are the renderer's.

use crate::albatross::{Dims, Mount};
use ngc_core::jsmath;
use ngc_core::three::Vector3;

/// `BOX`.
pub const BOX: Dims = Dims { L: 80.0, W: 15.0, DECK: 4.0, tower: None };
pub const DECK: f64 = 4.0;
/// A 20 ft ISO container (m): `CW`, `CH`, `CL`; the bays from `Z0` aft, rows across.
pub const CW: f64 = 2.44;
pub const CH: f64 = 2.59;
pub const CL: f64 = 6.06;
pub const BAYS: usize = 8;
pub const ROWS: usize = 5;
pub const Z0: f64 = -24.0;
/// `PLAN`: stack heights (tiers) per bay and row.
pub const PLAN: [[u32; 5]; 8] = [
    [2, 3, 3, 3, 2],
    [3, 3, 3, 3, 3],
    [3, 3, 4, 3, 3],
    [2, 3, 3, 3, 3],
    [3, 3, 3, 3, 2],
    [3, 4, 3, 3, 3],
    [2, 3, 3, 2, 2],
    [1, 2, 2, 2, 1],
];
/// `FORECASTLE`, `HOUSE`.
pub const FORECASTLE_Y: f64 = DECK + 1.6;
pub const FORECASTLE_AFT: f64 = -27.0;
pub const HOUSE_Y: f64 = FORECASTLE_Y;
pub const HOUSE_Z: f64 = -30.5;
pub const HOUSE_ROOF: [f64; 5] = [12.2, 0.3, 5.8, 5.85, 0.2]; // roofW, roofH, roofD, roofY, roofZ

/// `deckHalf(lz)`.
pub fn deck_half(lz: f64) -> f64 {
    if lz < -40.0 || lz > 40.0 {
        return 0.0;
    }
    if lz < -26.0 {
        return 7.4 * jsmath::max(0.0, (lz + 40.0) / 14.0).sqrt() * 0.85 + 7.4 * 0.15 * ((lz + 40.0) / 14.0);
    }
    if lz > 34.0 {
        return 7.4 - (lz - 34.0) / 6.0 * 1.6;
    }
    7.4
}
/// `localDeck(lx, lz)`.
pub fn local_deck(lx: f64, lz: f64) -> f64 {
    let mut h = -1e9;
    if lx.abs() < deck_half(lz) {
        h = if lz < FORECASTLE_AFT { FORECASTLE_Y } else { DECK };
    }
    let b = ((lz - Z0) / (CL + 0.15)).floor();
    let r = ((lx + ROWS as f64 * CW / 2.0) / CW).floor();
    if b >= 0.0 && b < BAYS as f64 && r >= 0.0 && r < ROWS as f64 && lz < Z0 + BAYS as f64 * (CL + 0.15) {
        h = DECK + 0.3 + PLAN[b as usize][r as usize] as f64 * CH;
    }
    let [w, rh, d, ry, rz] = HOUSE_ROOF;
    if lx.abs() < w / 2.0 && (lz - HOUSE_Z - rz).abs() < d / 2.0 {
        h = HOUSE_Y + ry + rh / 2.0;
    }
    h
}
/// `parts.waterHalf(z)`.
pub fn water_half(z: f64) -> f64 {
    if z < -26.0 { deck_half(z) * 0.9 } else { 7.3 }
}
/// `parts.mounts`: the point-defence laser on the forecastle.
pub fn mounts() -> Vec<Mount> {
    vec![Mount {
        kind: "laser",
        pos: Vector3::new(0.0, DECK + 3.0, -35.5),
        dir: Vector3::new(0.0, 0.0, -1.0),
        gun: Some(0),
        arc: None,
        yaw: 0.0,
    }]
}
pub const BOW: [f64; 3] = [0.0, 0.0, -40.0];
pub const STERN: [f64; 3] = [0.0, 0.0, 39.0];
