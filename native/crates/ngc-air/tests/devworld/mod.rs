//! game/js/units/air/rotary/devworld.js, rebuilt for the rotary AI tests and benches (tools/rotarymission.mjs,
//! waspmission.mjs fly in it): one hilly island with a flat pad, open sea, the ALBATROSS (8 m deck) steaming at 6 m/s
//! and turning slowly, the KRAKEN 6.5 km out. It is a bench world (the brief leaves devworld.js out of the crate).
#![allow(dead_code)]

use ngc_air::rotary::rb::{Ground, Surf};
use ngc_air::rotary::transportai::{Target, TransportWorld};
use ngc_core::jsmath as m;

/// devworld.js `clamp` (`v < a ? a : v > b ? b : v`).
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Deck {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub sp: f64,
    pub w: f64,
    pub l: f64,
    pub wd: f64,
    pub h: f64,
}
const fn mk_deck(x: f64, z: f64, yaw: f64, sp: f64, w: f64) -> Deck {
    Deck { x, z, yaw, sp, w, l: 120.0, wd: 40.0, h: 8.0 }
}
pub const PAD: (f64, f64, f64, f64) = (520.0, -260.0, 6.0, 8.5);

pub struct DevWorld {
    /// [the ALBATROSS, the KRAKEN]
    pub decks: [Deck; 2],
}
impl DevWorld {
    pub fn new() -> Self {
        DevWorld { decks: [mk_deck(0.0, 0.0, 1.0, 6.0, 0.004), mk_deck(-4000.0, 5150.0, 0.4, 5.0, 0.0)] }
    }
    /// The world with the decks where a record found them (x, z, yaw, sp, w).
    pub fn with_decks(d: [[f64; 5]; 2]) -> Self {
        DevWorld { decks: d.map(|d| mk_deck(d[0], d[1], d[2], d[3], d[4])) }
    }
    pub fn hills(x: f64, z: f64) -> f64 {
        14.0 * m::sin(x * 0.035 + 1.3) * m::cos(z * 0.04) + 9.0 * m::sin(x * 0.09 + z * 0.07) + 8.0
    }
    pub fn terrain(x: f64, z: f64) -> f64 {
        let (px, pz, ph, _) = PAD;
        let d = m::hypot2(x - px, z - pz);
        let isl = clamp(1.0 - (d - 70.0) / 40.0, 0.0, 1.0);
        let mut h = -14.0 + (Self::hills(x, z) * 0.9 + 14.0) * isl;
        if d < 52.0 {
            let k = clamp((d - 30.0) / 22.0, 0.0, 1.0);
            h = ph + (h - ph) * k * k * (3.0 - 2.0 * k);
        }
        h
    }
    fn to_local(d: &Deck, x: f64, z: f64) -> (f64, f64) {
        let dx = x - d.x;
        let dz = z - d.z;
        let c = m::cos(d.yaw);
        let s = m::sin(d.yaw);
        (dx * c - dz * s, dx * s + dz * c)
    }
    fn to_world(d: &Deck, lx: f64, lz: f64) -> (f64, f64) {
        let c = m::cos(d.yaw);
        let s = m::sin(d.yaw);
        (d.x + lx * c + lz * s, d.z - lx * s + lz * c)
    }
    pub fn deck_at(&self, x: f64, z: f64) -> Option<&Deck> {
        self.decks.iter().find(|d| {
            let (lx, lz) = Self::to_local(d, x, z);
            lx.abs() < d.wd / 2.0 && lz.abs() < d.l / 2.0
        })
    }
    fn vel_of(d: &Deck) -> (f64, f64) {
        (-m::sin(d.yaw) * d.sp, -m::cos(d.yaw) * d.sp)
    }
    pub fn ground_y(&self, x: f64, z: f64) -> f64 {
        m::max(m::max(Self::terrain(x, z), 0.0), if self.deck_at(x, z).is_some() { 8.0 } else { -1e9 })
    }
    pub fn water(&self, x: f64, z: f64) -> bool {
        self.deck_at(x, z).is_none() && Self::terrain(x, z) < 0.0
    }
    pub fn surf_vel(&self, x: f64, z: f64) -> Option<Surf> {
        self.deck_at(x, z).map(|d| {
            let (vx, vz) = Self::vel_of(d);
            Surf { vx, vz, w: d.w, cx: d.x, cz: d.z }
        })
    }
    pub fn los(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> bool {
        let d = m::hypot2(bx - ax, bz - az);
        let n = (d / 6.0).ceil();
        let mut i = 1.0;
        while i < n {
            let k = i / n;
            if self.ground_y(ax + (bx - ax) * k, az + (bz - az) * k) > ay + (by - ay) * k {
                return false;
            }
            i += 1.0;
        }
        true
    }
    pub fn with_ground<R>(&self, f: impl FnOnce(&Ground) -> R) -> R {
        let gy = |x: f64, z: f64| self.ground_y(x, z);
        let wa = |x: f64, z: f64| self.water(x, z);
        let sv = |x: f64, z: f64| self.surf_vel(x, z);
        f(&Ground { ground_y: &gy, water: Some(&wa), surf_vel: Some(&sv) })
    }
    pub fn move_decks(&mut self, dt: f64) {
        for d in &mut self.decks {
            d.x += -m::sin(d.yaw) * d.sp * dt;
            d.z += -m::cos(d.yaw) * d.sp * dt;
            d.yaw += d.w * dt;
        }
    }
    fn spot_on(d: &Deck, lx: f64, lz: f64) -> Target {
        let (x, z) = Self::to_world(d, lx, lz);
        let (vx, vz) = Self::vel_of(d);
        Target {
            x,
            y: d.h,
            z,
            hdg: Some(d.yaw),
            vx: Some(vx - d.w * (z - d.z) * 0.0),
            vz: Some(vz),
            ..Target::default()
        }
    }
    pub fn spot(&self, lx: f64, lz: f64) -> Target {
        Self::spot_on(&self.decks[0], lx, lz)
    }
    pub fn kraken_spot(&self, lx: f64, lz: f64) -> Target {
        Self::spot_on(&self.decks[1], lx, lz)
    }
    /// A landing zone beside the pad, tail toward the pad.
    pub fn lz(&self, off: f64) -> Target {
        Target {
            x: PAD.0 + off,
            y: PAD.2,
            z: PAD.1,
            hdg: Some(-std::f64::consts::PI / 2.0),
            vx: Some(0.0),
            vz: Some(0.0),
            ..Target::default()
        }
    }
}
impl TransportWorld for DevWorld {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        DevWorld::ground_y(self, x, z)
    }
    fn floor_along(&self, x: f64, z: f64, ux: f64, uz: f64, l: f64) -> f64 {
        let mut mm = DevWorld::ground_y(self, x, z);
        let mut s = 10.0;
        while s <= l {
            mm = m::max(mm, DevWorld::ground_y(self, x + ux * s, z + uz * s));
            s += 10.0;
        }
        mm
    }
}
impl ngc_air::rotary::waspai::WaspWorld for DevWorld {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        DevWorld::ground_y(self, x, z)
    }
    fn los(&self, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> bool {
        DevWorld::los(self, ax, ay, az, bx, by, bz)
    }
    fn floor_along(&self, x: f64, z: f64, ux: f64, uz: f64, l: f64) -> f64 {
        <DevWorld as TransportWorld>::floor_along(self, x, z, ux, uz, l)
    }
}
