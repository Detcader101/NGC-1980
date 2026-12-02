//! The air base's aircraft (game/js/units/air/basecraft.js, basesr71.js): the way home of the C-130H and the SR-71A
//! ([`home`]), the C-130H as a base craft ([`c130sortie`]), the SR-71A's base adapter ([`sr71base`]) and the base's
//! deploy / status host ([`ops`]).
//!
//! The layout the JS calls `L` / `ctx.AIRBASE` (world/airbase.js `makeLayout`) is the [`BaseLayout`] trait, implemented
//! for `ngc_world::airbase::Airbase` (the real field) and by tests' made-up layouts.

pub mod c130sortie;
pub mod home;
pub mod ops;
pub mod sr71base;

pub use ngc_world::airbase::{End, Spot};

/// `L.spot(slot, which)`'s `which`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Park,
    Ramp,
}
impl Which {
    pub fn parse(s: &str) -> Which {
        if s == "ramp" { Which::Ramp } else { Which::Park }
    }
}

/// What the base aircraft read of the field (`ctx.AIRBASE`).
pub trait BaseLayout {
    /// `L.name`
    fn name(&self) -> &str;
    /// `L.label` (the field and its runways, for the board)
    fn label(&self) -> &str {
        self.name()
    }
    /// `L.x`, `L.z`: the field's centre in the world.
    fn x(&self) -> f64;
    fn z(&self) -> f64;
    /// `L.E`: the field's elevation.
    fn e(&self) -> f64;
    /// `L.ax`, `L.az`: the runway's axis (the unit vector of +u in the world).
    fn axis(&self) -> (f64, f64);
    /// `L.toW(u, v)`
    fn to_w(&self, u: f64, v: f64) -> (f64, f64);
    /// `L.toL(x, z)`
    fn to_l(&self, x: f64, z: f64) -> (f64, f64);
    /// `L.yawOf(du, dv)`
    fn yaw_of(&self, du: f64, dv: f64) -> f64;
    /// `L.ends`
    fn ends(&self) -> [End; 2];
    /// `L.spot(slot, which)` (`null` for an unknown slot).
    fn spot(&self, slot: &str, which: Which) -> Option<Spot>;
    /// `L.onPavement(x, z, m)`: the kind of paved surface, if any.
    fn on_pavement(&self, x: f64, z: f64, m: f64) -> Option<&'static str>;
    /// `L.onRunway(x, z, m)`
    fn on_runway(&self, x: f64, z: f64, m: f64) -> bool;
    /// `L.hitBuilding(x, z, r)`: the name of what is hit (`b.name`), if anything.
    fn hit_building(&self, x: f64, z: f64, r: f64) -> Option<&'static str>;
    /// `L.paved`: (u0, u1, v0, v1) of every paved surface, in the JS order.
    fn paved(&self) -> Vec<[f64; 4]>;
}

impl BaseLayout for ngc_world::airbase::Airbase {
    fn name(&self) -> &str {
        &self.name
    }
    fn label(&self) -> &str {
        &self.label
    }
    fn x(&self) -> f64 {
        self.x
    }
    fn z(&self) -> f64 {
        self.z
    }
    fn e(&self) -> f64 {
        self.e
    }
    fn axis(&self) -> (f64, f64) {
        (self.ax, self.az)
    }
    fn to_w(&self, u: f64, v: f64) -> (f64, f64) {
        ngc_world::airbase::Airbase::to_w(self, u, v)
    }
    fn to_l(&self, x: f64, z: f64) -> (f64, f64) {
        ngc_world::airbase::Airbase::to_l(self, x, z)
    }
    fn yaw_of(&self, du: f64, dv: f64) -> f64 {
        ngc_world::airbase::Airbase::yaw_of(self, du, dv)
    }
    fn ends(&self) -> [End; 2] {
        self.ends
    }
    fn spot(&self, slot: &str, which: Which) -> Option<Spot> {
        ngc_world::airbase::Airbase::spot(self, slot, which == Which::Ramp)
    }
    fn on_pavement(&self, x: f64, z: f64, m: f64) -> Option<&'static str> {
        ngc_world::airbase::Airbase::on_pavement(self, x, z, m).map(|p| p.name())
    }
    fn on_runway(&self, x: f64, z: f64, m: f64) -> bool {
        ngc_world::airbase::Airbase::on_runway(self, x, z, m)
    }
    fn hit_building(&self, x: f64, z: f64, r: f64) -> Option<&'static str> {
        use ngc_world::airbase::Hit;
        ngc_world::airbase::Airbase::hit_building(self, x, z, r).map(|h| match h {
            Hit::Building(b) => b.name,
            Hit::Tank => "FUEL TANK",
        })
    }
    fn paved(&self) -> Vec<[f64; 4]> {
        self.paved.iter().map(|p| [p.1, p.2, p.3, p.4]).collect()
    }
}

/// `clamp` of basecraft.js / basesr71.js: `Math.max(a, Math.min(b, v))`.
#[inline]
pub(crate) fn clamp(v: f64, a: f64, b: f64) -> f64 {
    crate::max(a, crate::min(b, v))
}

/// `angDiff(a, b)` of basecraft.js / basesr71.js: b - a wrapped once into [-PI, PI].
#[inline]
pub(crate) fn ang_diff(a: f64, b: f64) -> f64 {
    use std::f64::consts::PI;
    let mut d = (b - a) % (2.0 * PI);
    if d > PI {
        d -= 2.0 * PI;
    }
    if d < -PI {
        d += 2.0 * PI;
    }
    d
}

/// `String(n).padStart(2, '0')` for a runway designation.
pub(crate) fn rwy(num: u32) -> String {
    format!("{num:02}")
}

/// `departEnd(L, u)` on a layout: the index into `L.ends`.
pub(crate) fn depart_end_of(l: &dyn BaseLayout, u: f64) -> usize {
    home::depart_end(&l.ends(), u)
}
