//! The C-130 heavy-equipment drop: port of `game/js/units/air/airlift/heavydrop.js` (`RIGGING`, `rigging`,
//! `c130Check`, `TL`, `openFrac`, `dragArea`, `createLoadFlight`, `simulateDrop`, `landingOutcome`). A vehicle on a
//! platform extracted by a ring-slot chute, lowered by a cluster of G-11A canopies (reefed, then disreefed), drifting
//! with the wind, landing on its honeycomb; streamers, slopes, water and trees decide how the landing went.

use crate::jsfmt::to_fixed;
use crate::{max, min};
use ngc_core::jsmath as m;
use std::f64::consts::PI;

pub const G: f64 = 9.81;
pub const RHO: f64 = 1.225;
const LB: f64 = 0.45359237;
/// C-130H max payload (kg).
pub const C130_MAX_PAYLOAD: f64 = 19356.0;
/// G-11A: drag area (m2), rated load (kg), cluster efficiency, diameter (m).
pub mod g11 {
    pub const CDS: f64 = 504.0;
    pub const RATED: f64 = 5000.0 * super::LB;
    pub const EFF: f64 = 0.92;
    pub const D: f64 = 30.5;
}
/// Ring-slot extraction chutes: nominal diameter (m) by size (ft).
fn ring(ft: u32) -> f64 {
    match ft {
        15 => 4.57,
        22 => 6.71,
        28 => 8.53,
        _ => f64::NAN,
    }
}
fn ring_cds(ft: u32) -> f64 {
    let d = ring(ft);
    PI * d * d / 4.0 * 0.55
}

/// `RIGGING[type]`: the vehicle, its platform (+ honeycomb + rigging), canopies, extraction chute, platform size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    pub label: &'static str,
    pub mass: f64,
    pub platform: f64,
    pub chutes: f64,
    pub ext: u32,
    pub len: f64,
    pub wid: f64,
    pub tall: f64,
}
pub const RIGGING: [(&str, Rig); 4] = [
    (
        "m151",
        Rig { label: "M151A2", mass: 1100.0, platform: 650.0, chutes: 1.0, ext: 15, len: 3.7, wid: 2.74, tall: 1.8 },
    ),
    (
        "m35",
        Rig {
            label: "M35A2",
            mass: 13030.0 * LB,
            platform: 1450.0,
            chutes: 4.0,
            ext: 22,
            len: 7.3,
            wid: 2.74,
            tall: 2.9,
        },
    ),
    (
        "m113",
        Rig { label: "M113A2", mass: 11343.0, platform: 1800.0, chutes: 6.0, ext: 28, len: 7.3, wid: 2.74, tall: 2.5 },
    ),
    (
        "m60",
        Rig { label: "M60A3", mass: 52617.0, platform: 3000.0, chutes: 8.0, ext: 28, len: 9.0, wid: 3.6, tall: 3.3 },
    ),
];
fn rig_of(ty: &str) -> Option<Rig> {
    RIGGING.iter().find(|r| r.0 == ty).map(|r| r.1)
}
/// `rigging(type)`: the rig with its rigged mass and drag areas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rigged {
    pub ty: &'static str,
    pub rig: Rig,
    pub rigged: f64,
    pub ext_cds: f64,
    pub main_cds: f64,
}
pub fn rigging(ty: &str) -> Option<Rigged> {
    let (name, r) = *RIGGING.iter().find(|r| r.0 == ty)?;
    Some(Rigged {
        ty: name,
        rig: r,
        rigged: r.mass + r.platform,
        ext_cds: ring_cds(r.ext),
        main_cds: r.chutes * g11::CDS * g11::EFF,
    })
}
/// `c130Check(type)`: '' or the reason.
pub fn c130_check(ty: &str) -> String {
    let Some(r) = rig_of(ty) else { return "NOT AN AIR DROP LOAD".into() };
    let rig = r.mass + r.platform;
    if rig > C130_MAX_PAYLOAD {
        return format!(
            "TOO HEAVY FOR A C-130: {} {} t ({} t RIGGED)  -  MAX PAYLOAD {} t",
            r.label,
            to_fixed(r.mass / 1000.0, 1),
            to_fixed(rig / 1000.0, 1),
            to_fixed(C130_MAX_PAYLOAD / 1000.0, 1)
        );
    }
    String::new()
}

/// `TL`: the opening timeline (s after leaving the ramp) and the reefed drag fraction.
pub mod tl {
    pub const DEPLOY: f64 = 0.8;
    pub const REEFED: f64 = 1.6;
    pub const DISREEF: f64 = 3.6;
    pub const FULL: f64 = 5.5;
    pub const REEF: f64 = 0.1;
}
fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = min(1.0, max(0.0, (x - a) / (b - a)));
    t * t * (3.0 - 2.0 * t)
}
/// `openFrac(t)`: how open the mains are.
pub fn open_frac(t: f64) -> f64 {
    if t < tl::DEPLOY {
        0.0
    } else if t < tl::DISREEF {
        tl::REEF * sstep(tl::DEPLOY, tl::REEFED, t)
    } else {
        tl::REEF + (1.0 - tl::REEF) * sstep(tl::DISREEF, tl::FULL, t)
    }
}
/// `dragArea(R, t, streamers)`.
pub fn drag_area(r: &Rigged, t: f64, streamers: f64) -> f64 {
    let ch = r.rig.chutes;
    let mains = r.main_cds * (ch - streamers) / ch + r.main_cds / ch * streamers * 0.06;
    (if t < tl::REEFED + 0.4 { r.ext_cds } else { r.ext_cds * 0.3 }) + mains * open_frac(t)
}

/// The phase of a load in the air (`L.phase`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPhase {
    Ext,
    Reefed,
    Disreef,
    Canopy,
    Down,
}
/// `createLoadFlight(R, p, v, wind, o)`: one load in the air after it leaves the ramp.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadFlight {
    pub r: Rigged,
    pub p: [f64; 3],
    pub v: [f64; 3],
    pub t: f64,
    pub g: f64,
    pub g_max: f64,
    pub phase: DropPhase,
    pub streamers: f64,
    pub landed: bool,
    pub vz_land: f64,
    pub wind: [f64; 2],
    pub swing: f64,
    pub swing_v: f64,
}
impl LoadFlight {
    pub fn new(r: Rigged, p: [f64; 3], v: [f64; 3], wind: [f64; 2], streamers: f64) -> Self {
        LoadFlight {
            r,
            p,
            v,
            t: 0.0,
            g: 0.0,
            g_max: 0.0,
            phase: DropPhase::Ext,
            streamers,
            landed: false,
            vz_land: 0.0,
            wind,
            swing: 0.0,
            swing_v: 0.0,
        }
    }
    /// `step(h, groundAt)`.
    pub fn step(&mut self, h: f64, ground_at: &dyn Fn(f64, f64) -> f64) {
        if self.landed {
            return;
        }
        self.t += h;
        let mm = self.r.rigged;
        let rx = self.v[0] - self.wind[0];
        let ry = self.v[1];
        let rz = self.v[2] - self.wind[1];
        let vv = m::hypot3(rx, ry, rz);
        let vv = if crate::truthy(vv) { vv } else { 1e-6 };
        let cds = drag_area(&self.r, self.t, self.streamers);
        let q = 0.5 * RHO * vv * cds;
        let ax = -q * rx / mm;
        let ay = -G - q * ry / mm;
        let az = -q * rz / mm;
        self.g = q * vv / (mm * G);
        self.g_max = max(self.g_max, self.g);
        self.v[0] += ax * h;
        self.v[1] += ay * h;
        self.v[2] += az * h;
        self.p[0] += self.v[0] * h;
        self.p[1] += self.v[1] * h;
        self.p[2] += self.v[2] * h;
        self.phase = if self.t < tl::DEPLOY {
            DropPhase::Ext
        } else if self.t < tl::DISREEF {
            DropPhase::Reefed
        } else if self.t < tl::FULL {
            DropPhase::Disreef
        } else {
            DropPhase::Canopy
        };
        // the load swings under the cluster (a damped pendulum: visual only)
        let acc = m::hypot2(ax, az);
        self.swing_v +=
            (-self.swing * G / 22.0 - self.swing_v * 0.25 + (if self.t < tl::FULL { acc * 0.02 } else { 0.0 })) * h;
        self.swing += self.swing_v * h;
        let gy = ground_at(self.p[0], self.p[2]);
        if self.p[1] <= gy {
            self.landed = true;
            self.vz_land = -self.v[1];
            self.p[1] = gy;
            self.phase = DropPhase::Down;
        }
    }
}

/// What `simulateDrop` measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub vz: f64,
    pub vz_land: f64,
    pub g_max: f64,
    pub t: f64,
    pub land: [f64; 2],
    pub drift: f64,
    pub throw: f64,
}
/// `simulateDrop(R, { v0, alt, wind, streamers, h })`: the whole descent over flat ground from (0, alt, 0).
pub fn simulate_drop(r: &Rigged, v0: [f64; 3], alt: f64, wind: [f64; 2], streamers: f64, h: f64) -> Drop {
    let mut l = LoadFlight::new(*r, [0.0, alt, 0.0], v0, wind, streamers);
    let (mut n, mut v_sum, mut t_steady, mut z_steady) = (0.0, 0.0, 0.0, 0.0);
    while !l.landed && l.t < 300.0 {
        l.step(h, &|_, _| 0.0);
        if l.t > tl::FULL + 4.0 {
            v_sum += -l.v[1];
            n += 1.0;
        }
        if !crate::truthy(t_steady) && l.t > tl::FULL {
            t_steady = l.t;
            z_steady = l.p[2];
        }
    }
    Drop {
        vz: if crate::truthy(n) { v_sum / n } else { -l.v[1] },
        vz_land: l.vz_land,
        g_max: l.g_max,
        t: l.t,
        land: [l.p[0], l.p[2]],
        drift: l.p[0],
        throw: -z_steady,
    }
}

/// `landingOutcome({ slope, water, clear, vz })`.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub ok: bool,
    pub lost: bool,
    pub damage: f64,
    pub why: &'static str,
}
pub fn landing_outcome(slope: f64, water: f64, clear: bool, vz: f64) -> Outcome {
    let (mut damage, mut lost, mut why) = (0.0, false, "ON THE DZ");
    let worse = |d: f64, w: &'static str, damage: &mut f64, why: &mut &'static str| {
        if d > *damage {
            *damage = d;
            *why = w;
        }
    };
    if vz > 16.0 {
        lost = true;
        why = "CANOPIES FAILED  -  DESTROYED ON IMPACT";
    } else if vz > 11.0 {
        worse(0.6, "A CANOPY FAILED  -  HARD LANDING, THE HONEYCOMB BOTTOMED OUT", &mut damage, &mut why);
    }
    if water > 1.5 {
        lost = true;
        why = "IN THE SEA  -  LOST";
    } else if water > 0.3 {
        worse(0.3, "IN THE SURF  -  WET, DAMAGED", &mut damage, &mut why);
    }
    if slope > 0.6 {
        lost = true;
        why = "ROLLED DOWN THE SLOPE  -  LOST";
    } else if slope > 0.35 {
        worse(0.5, "TIPPED OVER ON THE SLOPE  -  DAMAGED", &mut damage, &mut why);
    }
    if !clear {
        worse(0.3, "CAME DOWN IN THE TREES / ON A ROOF  -  DAMAGED", &mut damage, &mut why);
    }
    Outcome { ok: !lost, lost, damage: if lost { 1.0 } else { damage }, why }
}
