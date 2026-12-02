//! `game/js/units/naval/leviathan.js`, the simulation side: the RW-9 LEVIATHAN (the RUNAWAY railgun monitor, 96 m,
//! real size): the deck plan, the sensor blade's block, the waterline, the railgun turrets (their heat and recoil),
//! the point-defence mounts. Deck contract: deck y = 5 inside the hull outline; the blade block |x - 2.6| < 3.6,
//! -6 < z < 12 stands 11 m above it. The meshes are the renderer's.

use crate::albatross::{Dims, Mount};
use ngc_core::jsmath;
use ngc_core::three::Vector3;
use std::f64::consts::PI;

/// `LEV`.
pub const LEV: Dims = Dims { L: 96.0, W: 16.0, DECK: 5.0, tower: None };
pub const DECK: f64 = 5.0;

/// `deckHalf(lz)`: the wave-piercing bow narrows to a point, a rounded stern.
pub fn deck_half(lz: f64) -> f64 {
    if lz < -38.0 || lz > 47.0 {
        return 0.0;
    }
    if lz < -6.0 {
        return 6.0 * jsmath::pow((lz + 38.0) / 32.0, 0.55);
    }
    if lz > 38.0 {
        return 6.0 * (jsmath::max(0.0, 1.0 - jsmath::pow((lz - 38.0) / 9.5, 2.0)) * 0.7 + 0.3).sqrt();
    }
    6.0
}
/// `localDeck(lx, lz)`.
pub fn local_deck(lx: f64, lz: f64) -> f64 {
    let mut h = -1e9;
    if lx.abs() < deck_half(lz) {
        h = DECK;
    }
    if (lx - 2.6).abs() < 3.6 && lz > -6.0 && lz < 12.0 {
        h = DECK + 11.0;
    }
    h
}
/// `parts.waterHalf(z)`.
pub fn water_half(z: f64) -> f64 {
    if z < -50.0 {
        0.0
    } else if z < -6.0 {
        7.2 * jsmath::pow((z + 50.0) / 44.0, 0.65)
    } else {
        7.2
    }
}

/// A railgun turret (`railTurret(z)`): where it stands, whether it faces aft, its heat (the bore's glow) and the
/// cradle's recoil (`cradle.position.z`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RailTurret {
    pub z: f64,
    pub y: f64,
    pub aft: bool,
    /// `t.rotation.y` as built (PI for the aft turret).
    pub ry: f64,
    pub heat: f64,
    pub cradle_z: f64,
}
impl RailTurret {
    /// `t.userData.fire()`: the cradle kicks back, the bore flares.
    pub fn fire(&mut self) {
        self.heat = 1.0;
        self.cradle_z = 1.0;
    }
    /// `t.userData.tick(dt)`: the bore cools, the cradle runs out.
    pub fn tick(&mut self, dt: f64) {
        self.heat = jsmath::max(0.0, self.heat - dt * 0.6);
        self.cradle_z += (-0.8 - self.cradle_z) * jsmath::min(1.0, dt * 1.5);
    }
    /// The bore's opacity and colour (`0.5 + 0.5 heat`; rgb 1 + heat, 1 + 0.6 heat, 1).
    pub fn bore(&self) -> (f64, [f64; 3]) {
        (0.5 + 0.5 * self.heat, [1.0 + self.heat, 1.0 + self.heat * 0.6, 1.0])
    }
}
/// The three turrets (z -30, -17 superfiring, 33 aft).
pub fn turrets() -> [RailTurret; 3] {
    let t =
        |z: f64| RailTurret { z, y: DECK, aft: z > 0.0, ry: if z > 0.0 { PI } else { 0.0 }, heat: 0.0, cradle_z: -0.8 };
    let mut a = [t(-30.0), t(-17.0), t(33.0)];
    a[1].y = DECK + 1.0;
    a
}
/// The point-defence lasers (`PD`): x, z, out.
pub const PD: [(f64, f64, [f64; 3]); 4] = [
    (-4.6, -8.0, [-1.0, 0.0, -0.3]),
    (4.6, -10.0, [1.0, 0.0, -0.3]),
    (-4.4, 26.0, [-1.0, 0.0, 0.5]),
    (5.2, 38.0, [1.0, 0.0, 0.6]),
];
/// `parts.mounts`: the four lasers, then the three railguns.
pub fn mounts() -> Vec<Mount> {
    let mut m: Vec<Mount> = PD
        .iter()
        .enumerate()
        .map(|(i, &(x, z, out))| Mount {
            kind: "laser",
            pos: Vector3::new(x, DECK + 1.0, z),
            dir: Vector3::new(out[0], out[1], out[2]).normalize(),
            gun: Some(i),
            arc: None,
            yaw: jsmath::atan2(-out[0], -out[2]),
        })
        .collect();
    for t in turrets() {
        m.push(Mount {
            kind: "railgun",
            pos: Vector3::new(0.0, t.y, t.z),
            dir: Vector3::new(0.0, 0.0, if t.aft { 1.0 } else { -1.0 }),
            gun: None,
            arc: None,
            yaw: 0.0,
        });
    }
    m
}
pub const BOW: [f64; 3] = [0.0, 0.0, -47.0];
pub const STERN: [f64; 3] = [0.0, 0.0, 46.0];
