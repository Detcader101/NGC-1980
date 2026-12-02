//! `game/js/units/naval/kraken.js`, the simulation side: the KRAKEN (a seized Ford-class supercarrier, same game scale
//! as the ALBATROSS): the flight-deck polygon with the angled-deck sponson and the elevator bulges, the island block,
//! the weapon mounts. Deck contract (war.js deckY via parts.localDeck): deck y = 8, island |x - 10.5| < 2.9,
//! |z - 22| < 9, 13 m above the deck. The meshes (hull kit, deck texture, decals, drones, radars) are the renderer's.

use crate::albatross::{Dims, Mount};
use ngc_core::jsmath;
use ngc_core::three::Vector3;

/// `KRK`.
pub const KRK: Dims = Dims { L: 120.0, W: 28.0, DECK: 8.0, tower: Some([10.5, 22.0, 13.0]) };
pub const DECK: f64 = 8.0;

/// `DECK_POLY`: the flight deck outline (x starboard, z aft).
pub const DECK_POLY: [[f64; 2]; 25] = [
    [13.2, 60.0],
    [14.0, 40.0],
    [14.0, 10.0],
    [16.6, 8.0],
    [16.6, -6.0],
    [14.4, -8.0],
    [14.4, -10.0],
    [16.6, -12.0],
    [16.6, -26.0],
    [14.0, -28.0],
    [13.6, -40.0],
    [12.8, -52.0],
    [10.2, -61.0],
    [6.0, -65.2],
    [0.0, -66.0],
    [-6.0, -65.2],
    [-10.2, -61.0],
    [-12.8, -52.0],
    [-13.6, -40.0],
    [-14.2, -26.0],
    [-20.5, -14.0],
    [-22.5, 6.0],
    [-21.5, 30.0],
    [-18.5, 52.0],
    [-15.5, 60.0],
];
/// `ELEVS`: [x0, z0, x1, z1] of the deck-edge elevators.
pub const ELEVS: [[f64; 4]; 3] = [[10.0, -26.0, 16.6, -12.0], [10.0, -6.0, 16.6, 8.0], [-20.5, 34.0, -15.0, 48.0]];

/// `inPoly(x, z, P)`: the even-odd test.
pub fn in_poly(x: f64, z: f64, p: &[[f64; 2]]) -> bool {
    let mut c = false;
    let mut j = p.len() - 1;
    for i in 0..p.len() {
        let (xi, zi, xj, zj) = (p[i][0], p[i][1], p[j][0], p[j][1]);
        if (zi > z) != (zj > z) && x < (xj - xi) * (z - zi) / (zj - zi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

/// `localDeck(lx, lz)`.
pub fn local_deck(lx: f64, lz: f64) -> f64 {
    let mut h = -1e9;
    if lz > -66.0 && lz < 60.0 && lx > -23.0 && lx < 17.0 && in_poly(lx, lz, &DECK_POLY) {
        h = DECK;
    }
    if (lx - 10.5).abs() < 2.9 && (lz - 22.0).abs() < 9.0 {
        h = DECK + 13.0;
    }
    h
}

/// `hullHalf(z)`: the hull's own deck edge under the sponsons (symmetric).
pub fn hull_half(z: f64) -> f64 {
    jsmath::min(crate::albatross::deck_half(z), 13.6)
}

/// The KRAKEN's mounts (`MOUNTS`): seized RAM launchers forward, RUNAWAY lasers aft.
pub const MOUNTS: [(&str, f64, f64, f64, [f64; 3]); 4] = [
    ("ram", 15.6, -38.0, DECK - 1.2, [1.0, 0.0, -0.5]),
    ("ram", -15.4, -32.0, DECK - 1.2, [-1.0, 0.0, -0.5]),
    ("laser", -19.4, 56.0, DECK - 1.0, [-1.0, 0.0, 0.6]),
    ("laser", 15.4, 54.0, DECK - 1.0, [1.0, 0.0, 0.6]),
];
/// `parts.mounts`.
pub fn mounts() -> Vec<Mount> {
    MOUNTS
        .iter()
        .enumerate()
        .map(|(i, &(kind, x, z, y, out))| Mount {
            kind,
            pos: Vector3::new(x, y, z),
            dir: Vector3::new(out[0], out[1], out[2]).normalize(),
            gun: Some(i),
            arc: None,
            yaw: jsmath::atan2(-out[0], -out[2]),
        })
        .collect()
}
/// The masthead beacon (`lamp.visible = (t % 1.1) < 0.5`).
pub fn lamp_on(t: f64) -> bool {
    (t % 1.1) < 0.5
}
pub const BOW: [f64; 3] = [0.0, 1.0, -60.0];
pub const STERN: [f64; 3] = [0.0, 0.0, 57.0];
