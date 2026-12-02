//! The friendly air base outside the control zone: a port of `game/js/world/airbase.js` (`planAirbase`,
//! `approachObst`, `makeLayout`) and of `AIRBASE` / `rawH` in `game/js/world.js`.
//!
//! A 1980 USAF field in the Beale AFB mould (one 12,000 x 300 ft runway, a full-length parallel taxiway, a parking
//! ramp, a maintenance hangar, SR-71 shelters...). Where: on the friendly side of the zone past the sea band, at the
//! lowest-relief spot of a fixed search over candidate sites along the two friendly edges.
//!
//! Local frame: u along the runway, v across it (+v towards the zone). world = O + u * a + v * n. Lengths in metres.
//! The THREE side (`airbasemesh.js`) and the far-land GLSL snippet are renderer work, not here.

use std::sync::OnceLock;

use ngc_core::jsmath::{atan2, hypot2, max, min, round, sign, tan};

use crate::noise::wild_h;
use crate::sites::{BOUND, ISLANDS, SiteKind};
use crate::terrain::{ZONE_E, zone};

/// Published feet.
pub const FT: f64 = 0.3048;

/// `AB`: the field's dimensions (sources in docs/ngc1980/reference/airbase/SOURCES.md).
pub mod ab {
    use super::FT;
    /// Runway 12,000 x 300 ft.
    pub const RWY_L: f64 = 12000.0 * FT;
    pub const RWY_W: f64 = 300.0 * FT;
    /// Paved overrun each end: 1,000 ft.
    pub const OVR: f64 = 1000.0 * FT;
    /// Taxiway 75 ft wide, 1,000 ft from the runway.
    pub const TWY_W: f64 = 75.0 * FT;
    pub const TWY_V: f64 = 1000.0 * FT;
    pub const APRON_V0: f64 = 1000.0 * FT + 75.0 / 2.0 * FT;
    pub const APRON_V1: f64 = 520.0;
    pub const APRON_U0: f64 = -1000.0;
    pub const APRON_U1: f64 = 620.0;
    /// ALSF-1 approach lights: 2,400 ft.
    pub const ALS: f64 = 2400.0 * FT;
    /// Edge lights at most 200 ft apart.
    pub const EDGE_LT: f64 = 200.0 * FT;
    /// `FENCE`: u, v0, v1.
    pub const FENCE_U: f64 = 2640.0;
    pub const FENCE_V0: f64 = -240.0;
    pub const FENCE_V1: f64 = 720.0;
    /// `FLAT`: the flattened field (u half length, v0..v1) and the blend back to the natural ground.
    pub const FLAT_U: f64 = 2700.0;
    pub const FLAT_V0: f64 = -290.0;
    pub const FLAT_V1: f64 = 760.0;
    pub const FLAT_BLEND: f64 = 380.0;
}

/// The model a building uses (`type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingType {
    Dch,
    Barn,
    Tower,
    Block,
    Fire,
    Shed,
}

/// One of `AB_BUILDINGS`: centre (u, v), footprint w (along u) x d (along v), height h; doors face -v.
#[derive(Clone, Copy, Debug)]
pub struct Building {
    pub id: &'static str,
    pub typ: BuildingType,
    pub name: &'static str,
    pub u: f64,
    pub v: f64,
    pub w: f64,
    pub d: f64,
    pub h: f64,
    pub door: Option<f64>,
    pub bay: Option<f64>,
    pub floors: Option<u8>,
}

const fn b(
    id: &'static str,
    typ: BuildingType,
    name: &'static str,
    u: f64,
    v: f64,
    w: f64,
    d: f64,
    h: f64,
    door: Option<f64>,
    bay: Option<f64>,
    floors: Option<u8>,
) -> Building {
    Building { id, typ, name, u, v, w, d, h, door, bay, floors }
}

use BuildingType as T;
/// `AB_BUILDINGS`, in the JS order.
pub const AB_BUILDINGS: [Building; 13] = [
    b("dch", T::Dch, "MAINTENANCE HANGAR", -700.0, 562.0, 150.0, 84.0, 21.0, Some(18.3), Some(36.0), None),
    b("barn1", T::Barn, "SR-71 SHELTER 1", -500.0, 543.0, 40.0, 46.0, 12.5, Some(9.0), None, None),
    b("barn2", T::Barn, "SR-71 SHELTER 2", -456.0, 543.0, 40.0, 46.0, 12.5, Some(9.0), None, None),
    b("barn3", T::Barn, "SR-71 SHELTER 3", -412.0, 543.0, 40.0, 46.0, 12.5, Some(9.0), None, None),
    b("barn4", T::Barn, "SR-71 SHELTER 4", -368.0, 543.0, 40.0, 46.0, 12.5, Some(9.0), None, None),
    b("tower", T::Tower, "CONTROL TOWER", -170.0, 538.0, 8.0, 8.0, 32.0, None, None, None),
    b("baseops", T::Block, "BASE OPERATIONS", -150.0, 566.0, 46.0, 22.0, 8.0, None, None, Some(2)),
    b("fire", T::Fire, "FIRE STATION", 40.0, 548.0, 40.0, 22.0, 7.5, None, None, None),
    b("sqops", T::Block, "SQUADRON OPERATIONS", -900.0, 560.0, 50.0, 24.0, 7.0, None, None, Some(2)),
    b("supply", T::Shed, "BASE SUPPLY", -900.0, 622.0, 70.0, 30.0, 9.0, None, None, None),
    b("shops", T::Shed, "ENGINE AND AVIONICS SHOPS", -700.0, 640.0, 60.0, 28.0, 8.0, None, None, None),
    b("pump", T::Block, "FUEL PUMP HOUSE", 250.0, 560.0, 14.0, 8.0, 4.5, None, None, Some(1)),
    b("guard", T::Block, "MAIN GATE", -150.0, 712.0, 6.0, 4.0, 3.2, None, None, Some(1)),
];

/// `AB_TANKS`: the fuel farm (u, v, radius, height).
pub const AB_TANKS: [[f64; 4]; 4] =
    [[300.0, 600.0, 12.0, 11.0], [336.0, 600.0, 12.0, 11.0], [300.0, 640.0, 12.0, 11.0], [336.0, 640.0, 12.0, 11.0]];

/// One of `AB_SLOTS`: where a base aircraft lives (park inside, ramp in front of the doors), local (u, v).
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub key: &'static str,
    pub building: &'static str,
    pub park: (f64, f64),
    pub ramp: (f64, f64),
}

/// `AB_SLOTS`, in the JS key order.
pub const AB_SLOTS: [Slot; 4] = [
    Slot { key: "c130", building: "dch", park: (-737.0, 540.0), ramp: (-737.0, 486.0) },
    Slot { key: "c130b", building: "dch", park: (-663.0, 540.0), ramp: (-663.0, 486.0) },
    Slot { key: "sr71", building: "barn1", park: (-500.0, 541.0), ramp: (-500.0, 490.0) },
    Slot { key: "sr71b", building: "barn2", park: (-456.0, 541.0), ramp: (-456.0, 490.0) },
];

#[inline]
fn sm(a: f64, b: f64, x: f64) -> f64 {
    let t = min(1.0, max(0.0, (x - a) / (b - a)));
    t * t * (3.0 - 2.0 * t)
}

/// The chosen site: origin, the local axes, the field's elevation and how the search scored it.
#[derive(Clone, Debug)]
pub struct Site {
    pub x: f64,
    pub z: f64,
    pub ax: f64,
    pub az: f64,
    pub nx: f64,
    pub nz: f64,
    pub e: f64,
    pub score: f64,
    /// 'z' or 'x': which zone edge the base lies off.
    pub edge: char,
    /// The runway points at the zone rather than running along its edge.
    pub perp: bool,
    pub d: f64,
    pub t: f64,
    /// Each runway end's approach corridor: metres of ground above the 3 degree glide path + 150 m.
    pub end_obst: Option<[f64; 2]>,
}

/// A paved surface's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paved {
    Runway,
    Overrun,
    Taxiway,
    Ramp,
    Hangar,
}

impl Paved {
    pub fn name(self) -> &'static str {
        match self {
            Paved::Runway => "runway",
            Paved::Overrun => "overrun",
            Paved::Taxiway => "taxiway",
            Paved::Ramp => "ramp",
            Paved::Hangar => "hangar",
        }
    }
}

/// A runway end: the threshold (u), the landing direction (+1 = along +u), the designation, the approach obstacle.
#[derive(Clone, Copy, Debug)]
pub struct End {
    pub dir: f64,
    pub u: f64,
    pub num: u32,
    pub obst: f64,
}

/// What `hitBuilding` hit.
#[derive(Clone, Copy, Debug)]
pub enum Hit {
    Building(&'static Building),
    Tank,
}

impl Hit {
    pub fn id(&self) -> &'static str {
        match self {
            Hit::Building(b) => b.id,
            Hit::Tank => "tank",
        }
    }
}

/// A spot in world terms (`spot()`).
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub yaw: f64,
}

/// The layout for a chosen site (`makeLayout`).
#[derive(Clone, Debug)]
pub struct Airbase {
    pub name: String,
    pub x: f64,
    pub z: f64,
    pub ax: f64,
    pub az: f64,
    pub nx: f64,
    pub nz: f64,
    pub e: f64,
    pub site: Site,
    /// Game yaw of the +u direction (forward = (-sin, -cos)).
    pub yaw: f64,
    /// Paved surfaces: (kind, u0, u1, v0, v1), in the JS order.
    pub paved: Vec<(Paved, f64, f64, f64, f64)>,
    pub connectors: [f64; 5],
    pub ends: [End; 2],
    pub label: String,
}

impl Airbase {
    /// `toW(u, v)`.
    #[inline]
    pub fn to_w(&self, u: f64, v: f64) -> (f64, f64) {
        (self.x + u * self.ax + v * self.nx, self.z + u * self.az + v * self.nz)
    }

    /// `toL(x, z)`.
    #[inline]
    pub fn to_l(&self, x: f64, z: f64) -> (f64, f64) {
        let dx = x - self.x;
        let dz = z - self.z;
        (dx * self.ax + dz * self.az, dx * self.nx + dz * self.nz)
    }

    /// `yawOf(du, dv)`: game yaw for a local direction.
    pub fn yaw_of(&self, du: f64, dv: f64) -> f64 {
        let wx = du * self.ax + dv * self.nx;
        let wz = du * self.az + dv * self.nz;
        atan2(-wx, -wz)
    }

    /// `H(x, z, h)`: the flattened ground: E inside the field, blending back to the natural ground h.
    pub fn h(&self, x: f64, z: f64, h: f64) -> f64 {
        let dx = x - self.x;
        let dz = z - self.z;
        let u = dx * self.ax + dz * self.az;
        let v = dx * self.nx + dz * self.nz;
        let eu = max(u.abs() - ab::FLAT_U, 0.0);
        let ev = max(max(ab::FLAT_V0 - v, v - ab::FLAT_V1), 0.0);
        if eu >= ab::FLAT_BLEND || ev >= ab::FLAT_BLEND {
            return h;
        }
        let e = (eu * eu + ev * ev).sqrt();
        if e >= ab::FLAT_BLEND {
            return h;
        }
        self.e + (h - self.e) * sm(0.0, ab::FLAT_BLEND, e)
    }

    /// `keep(x, z, m)`: inside the field (+ margin m): no towns, farms, roads, forest or scrub.
    #[inline]
    pub fn keep(&self, x: f64, z: f64, m: f64) -> bool {
        let dx = x - self.x;
        let dz = z - self.z;
        let u = dx * self.ax + dz * self.az;
        let v = dx * self.nx + dz * self.nz;
        u.abs() < ab::FLAT_U + m && v > ab::FLAT_V0 - m && v < ab::FLAT_V1 + m
    }

    /// `spot(slot, which)`: `which` false = 'park', true = 'ramp'. None for an unknown slot.
    pub fn spot(&self, slot: &str, ramp: bool) -> Option<Spot> {
        let s = AB_SLOTS.iter().find(|s| s.key == slot)?;
        let p = if ramp { s.ramp } else { s.park };
        let w = self.to_w(p.0, p.1);
        Some(Spot { x: w.0, z: w.1, y: self.e, yaw: self.yaw_of(0.0, -1.0) })
    }

    /// `onPavement(x, z, m)`: the paved surface under (x, z), if any.
    pub fn on_pavement(&self, x: f64, z: f64, m: f64) -> Option<Paved> {
        let (u, v) = self.to_l(x, z);
        for p in &self.paved {
            if u > p.1 - m && u < p.2 + m && v > p.3 - m && v < p.4 + m {
                return Some(p.0);
            }
        }
        None
    }

    /// `onRunway(x, z, m)`.
    pub fn on_runway(&self, x: f64, z: f64, m: f64) -> bool {
        let (u, v) = self.to_l(x, z);
        u.abs() < ab::RWY_L / 2.0 + ab::OVR + m && v.abs() < ab::RWY_W / 2.0 + m
    }

    /// `hitBuilding(x, z, r)`: the building footprint hit (a hangar's open bay counts as inside, not a hit).
    pub fn hit_building(&self, x: f64, z: f64, r: f64) -> Option<Hit> {
        let (u, v) = self.to_l(x, z);
        for b in &AB_BUILDINGS {
            let du = (u - b.u).abs() - b.w / 2.0 - r;
            let dv0 = (b.v - b.d / 2.0) - v - r;
            let dv1 = v - (b.v + b.d / 2.0) - r;
            if du > 0.0 || dv0 > 0.0 || dv1 > 0.0 {
                continue;
            }
            if b.typ == T::Barn && (u - b.u).abs() < b.w / 2.0 - 1.2 - r && v < b.v + b.d / 2.0 - 1.0 - r {
                continue;
            }
            if b.typ == T::Dch && (u - b.u).abs() < b.w / 2.0 - 1.5 - r && v < b.v - b.d / 2.0 + b.bay.unwrap() - r {
                continue;
            }
            return Some(Hit::Building(b));
        }
        for t in &AB_TANKS {
            if hypot2(u - t[0], v - t[1]) < t[2] + r {
                return Some(Hit::Tank);
            }
        }
        None
    }
}

/// `planAirbase({ natH, BOUND, home, name })`: the search over candidate sites, then the layout.
pub fn plan_airbase(nat_h: &dyn Fn(f64, f64) -> f64, bound: f64, home: (f64, f64), name: &str) -> Airbase {
    let sx = {
        let s = sign(home.0);
        if s == 0.0 || s.is_nan() { -1.0 } else { s }
    };
    let sz = {
        let s = sign(home.1);
        if s == 0.0 || s.is_nan() { 1.0 } else { s }
    };
    let mut best: Option<Site> = None;
    for edge in ['z', 'x'] {
        for perp in [false, true] {
            let mut d = if perp { 3800.0 } else { 2600.0 };
            while d <= (if perp { 7400.0 } else { 6200.0 }) {
                let mut t = -0.8;
                while t <= 1.81 {
                    let along = t * bound;
                    // (x, z, ax, az, nx, nz)
                    let s: [f64; 6] = if !perp {
                        if edge == 'z' {
                            [sx * along, sz * (bound + d), 1.0, 0.0, 0.0, -sz]
                        } else {
                            [sx * (bound + d), sz * along, 0.0, 1.0, -sx, 0.0]
                        }
                    } else if edge == 'z' {
                        [sx * along, sz * (bound + d), 0.0, -sz, -sx, 0.0]
                    } else {
                        [sx * (bound + d), sz * along, -sx, 0.0, 0.0, -sz]
                    };
                    let at = |u: f64, v: f64| nat_h(s[0] + u * s[2] + v * s[4], s[1] + u * s[3] + v * s[5]);
                    let mut hs: Vec<f64> = Vec::new();
                    let mut sea = 0usize;
                    let mut u = -ab::FLAT_U;
                    while u <= ab::FLAT_U + 1.0 {
                        let mut v = ab::FLAT_V0;
                        while v <= ab::FLAT_V1 + 1.0 {
                            let h = at(u, v);
                            hs.push(h);
                            if h < 2.0 {
                                sea += 1;
                            }
                            v += (ab::FLAT_V1 - ab::FLAT_V0) / 4.0;
                        }
                        u += ab::FLAT_U / 5.0;
                    }
                    let mut land: Vec<f64> = hs.iter().copied().filter(|&h| h >= 2.0).collect();
                    land.sort_by(|a, b| a.partial_cmp(b).unwrap()); // numbers, no NaN: any sort gives the JS order
                    let e = if land.len() as f64 > hs.len() as f64 * 0.3 {
                        max(6.0, min(90.0, round(land[land.len() >> 1])))
                    } else {
                        6.0
                    };
                    let mut dev = 0.0;
                    let mut worst = 0.0;
                    for &h in &hs {
                        let ee = (max(h, 0.0) - e).abs();
                        dev += ee;
                        worst = max(worst, ee);
                    }
                    dev /= hs.len() as f64;
                    let ob = approach_obst(&at, e, 900.0, 1000.0, 8000.0);
                    let o = max(0.0, min(ob[0], ob[1]));
                    let o2 = max(0.0, max(ob[0], ob[1]));
                    let score = dev
                        + worst * 0.15
                        + (sea as f64 / hs.len() as f64) * 40.0
                        + o * 3.0
                        + o2 * 0.4
                        + d * 0.003
                        + t.abs() * 2.0
                        + (if edge == 'x' { 1.0 } else { 0.0 });
                    if best.as_ref().is_none_or(|b| score < b.score) {
                        best = Some(Site {
                            x: s[0],
                            z: s[1],
                            ax: s[2],
                            az: s[3],
                            nx: s[4],
                            nz: s[5],
                            e,
                            score,
                            edge,
                            perp,
                            d,
                            t,
                            end_obst: Some(ob),
                        });
                    }
                    t += 0.1;
                }
                d += 400.0;
            }
        }
    }
    let mut best = best.expect("a site");
    {
        let s = &best;
        let at = |u: f64, v: f64| nat_h(s.x + u * s.ax + v * s.nx, s.z + u * s.az + v * s.nz);
        let ob = approach_obst(&at, s.e, 1500.0, 500.0, 8000.0);
        best.end_obst = Some(ob);
    }
    make_layout(best, name)
}

/// `approachObst`: [end 0 (lands +u), end 1]: the max over a `len` m corridor (+-half m wide, every `step` m) of
/// ground - E - (3 degree glide path from the threshold + 150 m), the glide path capped at 330 m.
fn approach_obst(at: &dyn Fn(f64, f64) -> f64, e: f64, half: f64, step: f64, len: f64) -> [f64; 2] {
    let tan3 = tan(3.0 * std::f64::consts::PI / 180.0);
    [1.0, -1.0].map(|dir: f64| {
        let mut m = -1e9;
        let mut s0 = 0.0;
        while s0 <= len {
            let mut v = -half;
            while v <= half {
                m = max(m, at(-dir * (ab::RWY_L / 2.0 + s0), v) - e - min(330.0, s0 * tan3) - 150.0);
                v += half / 2.0;
            }
            s0 += step;
        }
        m
    })
}

/// `makeLayout(s)`: the layout object for a chosen site (also used with a fixed site).
pub fn make_layout(s: Site, name: &str) -> Airbase {
    let (ax, az, nx, nz) = (s.ax, s.az, s.nx, s.nz);
    let r = ab::RWY_L / 2.0;
    let w = ab::RWY_W / 2.0;
    let t = ab::TWY_W / 2.0;
    let tv = ab::TWY_V;
    let mut paved = vec![
        (Paved::Runway, -r, r, -w, w),
        (Paved::Overrun, -r - ab::OVR, -r, -w, w),
        (Paved::Overrun, r, r + ab::OVR, -w, w),
        (Paved::Taxiway, -r + 18.0, r - 18.0, tv - t, tv + t),
    ];
    let connectors = [-r + 18.0 + t, -900.0, 0.0, 900.0, r - 18.0 - t];
    for cu in connectors {
        paved.push((Paved::Taxiway, cu - t, cu + t, w, tv - t));
    }
    paved.push((Paved::Ramp, ab::APRON_U0, ab::APRON_U1, tv + t, ab::APRON_V1));
    for b in &AB_BUILDINGS {
        if b.typ == T::Dch || b.typ == T::Barn {
            let v1 = if b.typ == T::Dch { b.v - b.d / 2.0 + b.bay.unwrap() } else { b.v + b.d / 2.0 };
            paved.push((Paved::Hangar, b.u - b.w / 2.0, b.u + b.w / 2.0, b.v - b.d / 2.0, v1));
        }
    }
    // designations: the runway number is the landing heading / 10 (true north: the world has no magnetic variation)
    let hdg_of = |du: f64| -> u32 {
        let wx = du * ax;
        let wz = du * az;
        let mut deg = atan2(wx, -wz) * 180.0 / std::f64::consts::PI;
        deg = (deg + 360.0) % 360.0;
        let n = round(deg / 10.0) % 36.0;
        if n == 0.0 { 36 } else { n as u32 }
    };
    let obst = s.end_obst.unwrap_or([0.0, 0.0]);
    let ends = [
        End { dir: 1.0, u: -r, num: hdg_of(1.0), obst: obst[0] },
        End { dir: -1.0, u: r, num: hdg_of(-1.0), obst: obst[1] },
    ];
    let label = format!("{}  \u{b7}  RWY {:02}/{:02}", name, ends[0].num, ends[1].num);
    Airbase {
        name: name.to_string(),
        x: s.x,
        z: s.z,
        ax,
        az,
        nx,
        nz,
        e: s.e,
        yaw: atan2(-ax, -az),
        site: s,
        paved,
        connectors,
        ends,
        label,
    }
}

/// `AIRBASE`: the friendly HQ's air base, planned once on the wild land.
pub fn airbase() -> &'static Airbase {
    static AB: OnceLock<Airbase> = OnceLock::new();
    AB.get_or_init(|| {
        let home = ISLANDS.iter().find(|i| i.kind == SiteKind::Hq && i.owner == 1).expect("the friendly HQ");
        plan_airbase(&wild_h, BOUND, (home.x, home.z), "WESTGATE AFB")
    })
}

/// `rawH(x, z)`: the natural ground: the zone grid inside `ZONE_E - 5`, else the wild land with the air base's field
/// flattened in (the zone grid's outer ring already is `wild_h`: no seam).
#[inline]
pub fn raw_h(x: f64, z: f64) -> f64 {
    if max(x.abs(), z.abs()) < ZONE_E - 5.0 { zone().height(x, z) } else { airbase().h(x, z, wild_h(x, z)) }
}
