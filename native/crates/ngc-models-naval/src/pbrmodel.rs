//! The PBR Mk II (River Patrol Boat PBR 31 Mk 2, United Boatbuilders / Uniflite, 1967-): **a native unit with no JS
//! source**. Built to the Navy's own manual, NAVSHIPS 0905-074-9010 "Operation and Service Instructions for River
//! Patrol Boat PBR31 Mk2" (1 Dec. 1967, change 1 of 15 Mar. 1968; public domain): the hull is lofted from fig. 2-1's
//! profile and plan ([`crate::pbrtrace`], traced by tools/blueprint/pbr/) and Table 1-1's dimensions; the fittings are
//! placed from the same figure.
//!
//! The hull is a hard-chine V-bottom ("a relatively shallow V-bottom at the stern, fairing into a more pronounced
//! V-bottom near the bow", manual 1-2): each station is a polygon (deck edge, chine, keel) so the chine stays hard, its
//! deck edge, chine and keel traced from the profile and its beam from the plan. The chine's half breadth is not
//! drawn in a public source (the lines plan is a distribution-limited drawing): estimated from the deck's, said so in
//! [`chine_hw`].
//!
//! Frame: x right (starboard), y up from the baseline (the keel's lowest point), z aft (the bow at -z); z 0 at
//! mid-length. The boat floats with its waterline at [`pb::WATERLINE`] (2 ft static draft, fully loaded).

use crate::navkit::{Kit, hull_mat, kit_mesh, shared};
use crate::pbrtrace as trace;
use ngc_core::jsmath as m;
use ngc_core::three::{ObjId, Vector3};
use ngc_geo::Model;
use ngc_geo::loftkit::{Sampler, sampler};
use std::f64::consts::PI;

/// The boat's numbers (manual Table 1-1, 1-2, 1-3; fig. 2-1 in model metres).
pub mod pb {
    /// length 31 ft 11 in, beam 11 ft 7 in (Table 1-1; the drawn plan reads 3.62 m over the rub rails)
    pub const LENGTH: f64 = 9.728;
    pub const BEAM: f64 = 3.531;
    /// static draft fully loaded: 2 ft (manual 1-3)
    pub const WATERLINE: f64 = 0.6096;
    /// heights from the baseline (Table 1-1): bridge 7 ft 10 in, canopy 9 ft 9 in
    pub const BRIDGE: f64 = 2.388;
    pub const CANOPY: f64 = 2.972;
    /// hoisting weight, fully loaded without crew: 16,400 lb (manual 1-3)
    pub const MASS: f64 = 7439.0;
    pub const BOW: f64 = -4.86;
    pub const STERN: f64 = 4.86;
    /// where the bottom ends and the stern overhangs the water jets (fig. 2-1 sheet 2), its underside
    pub const STEP_Z: f64 = 4.43;
    pub const OVERHANG_Y: f64 = 0.84;
    /// the jets' nozzles (fig. 2-1 sheet 2: z 4.43 .. 4.66, y 0.37 .. 0.63; their spacing estimated)
    pub const JET: [f64; 3] = [0.55, 0.50, 4.55];
    pub const JET_R: f64 = 0.13;
    /// the forward gun tub (sheet 1: centre z -2.65, r 0.72; sheet 2: coaming to 1.78 m), the twin .50s (y 2.01,
    /// muzzles at z -3.90, 0.23 m either side)
    pub const TUB: [f64; 3] = [0.0, 1.78, -2.65];
    pub const TUB_R: f64 = 0.72;
    pub const GUNS: [f64; 3] = [0.23, 2.01, -3.90];
    /// the canopy (sheet 2: z 1.27 .. -0.83, top 2.972 = Table 1-1) and the cabin trunk (z 0.70 .. -1.60, top 2.47)
    pub const CANOPY_Z: [f64; 2] = [-0.83, 1.27];
    pub const CANOPY_HW: f64 = 1.30;
    pub const TRUNK_Z: [f64; 2] = [-1.60, 0.70];
    pub const TRUNK_TOP: f64 = 2.47;
    /// the radome on its mast (sheet 2: z -0.83 .. -0.13, y 3.59 .. 4.20)
    pub const RADOME: [f64; 4] = [-0.83, -0.13, 3.59, 4.20];
    /// the aft M60 (sheet 2: barrel z 3.36 .. 4.77 at y 2.14, its pedestal at z 3.85), the aft ballistic plate
    /// (z 2.27 .. 2.89, y 1.62 .. 2.44)
    pub const AFT_GUN: [f64; 3] = [0.0, 2.14, 3.85];
    pub const AFT_PLATE: [f64; 4] = [2.27, 2.89, 1.62, 2.44];
}

/// What a crew station is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrewKind {
    /// the coxswain (helmsman) at the bridge's wheel
    Coxswain,
    /// the forward gunner in the twin .50 tub
    ForwardGunner,
    /// the aft gunner at the M60
    AftGunner,
    /// the fourth man (engineer / radio, the manual's four-man crew)
    Crew,
}

/// A crew station in the model frame: where he stands (feet), his eye, his facing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub kind: CrewKind,
    pub feet: [f64; 3],
    pub eye: [f64; 3],
    pub facing: [f64; 3],
    pub source: &'static str,
}

/// The four crew stations (the manual: "a four-man crew"). Positions from fig. 2-1 (the wheel on sheet 1, the gun
/// tub, the aft gun's pedestal); the cockpit sole's height is not in the manual's figures: estimated 1.0 m over the
/// baseline (0.6 m under the deck edge), the eyes 1.6 m over the feet.
pub fn stations() -> Vec<Station> {
    let fwd = [0.0, 0.0, -1.0];
    vec![
        Station {
            kind: CrewKind::Coxswain,
            feet: [-0.75, 1.0, 0.45],
            eye: [-0.75, 2.6, 0.45],
            facing: fwd,
            source: "fig. 2-1 sheet 1: the wheel on the port side of the bridge; sole height estimated",
        },
        Station {
            kind: CrewKind::ForwardGunner,
            feet: [0.0, 0.85, pb::TUB[2] + 0.25],
            eye: [0.0, 2.15, pb::TUB[2] + 0.2],
            facing: fwd,
            source: "fig. 2-1: the gun tub; standing in it, estimated",
        },
        Station {
            kind: CrewKind::AftGunner,
            feet: [0.0, 1.0, pb::AFT_GUN[2] - 0.75],
            eye: [0.0, 2.6, pb::AFT_GUN[2] - 0.7],
            facing: [0.0, 0.0, 1.0],
            source: "fig. 2-1: the aft M60's pedestal; he faces aft over it, estimated",
        },
        Station {
            kind: CrewKind::Crew,
            feet: [0.75, 1.0, 0.45],
            eye: [0.75, 2.6, 0.45],
            facing: fwd,
            source: "beside the coxswain under the canopy (manual 2-7: the radio room forward of the bridge), estimated",
        },
    ]
}

/// The traced lines as samplers: deck edge (sheer), chine, keel, half beam.
pub struct Lines {
    pub sheer: Sampler,
    pub chine: Sampler,
    pub keel: Sampler,
    pub hw: Sampler,
}

pub fn lines() -> Lines {
    let col = |f: fn(&trace::Column) -> Option<f64>| -> Vec<(f64, Option<f64>)> {
        trace::SIDE.iter().map(|c| (c.0, f(c))).collect()
    };
    Lines {
        // the gun tub's coaming and the chain plates cross the sheer line for half a metre: a wide median
        sheer: sampler(&col(|c| c.1), 0.3, None),
        chine: sampler(&col(|c| c.2), 0.3, None),
        keel: sampler(&col(|c| c.3), 0.06, None),
        hw: sampler(&trace::TOP, 0.4, None),
    }
}

/// The keel: the traced bottom, the overhang's underside aft of the step.
pub fn keel(l: &Lines, z: f64) -> f64 {
    if z > pb::STEP_Z { pb::OVERHANG_Y } else { l.keel.at(z).unwrap() }
}

/// The chine's height: the traced line, never under the keel (forward of z -4.3 the two meet at the stem).
pub fn chine(l: &Lines, z: f64) -> f64 {
    let k = keel(l, z);
    if z > pb::STEP_Z {
        return k + 0.02;
    }
    m::max(k + 0.02, l.chine.at(z).unwrap())
}

/// The chine's half breadth: **estimated** (no public section drawing): the deck's less a flare of 6 % aft growing
/// to 31 % at the stem (the topsides flare more forward, as the fig. 2-1 plan's deck line pulls in ahead of the
/// chine's sweep).
pub fn chine_hw(l: &Lines, z: f64) -> f64 {
    let f = m::max(0.0, m::min(1.0, (-z - 2.0) / 2.8));
    l.hw.at(z).unwrap() * (0.94 - 0.25 * f)
}

/// The station's hull ring, starboard deck edge -> chine -> keel -> port chine -> port deck edge.
fn ring(l: &Lines, z: f64) -> Vec<[f64; 3]> {
    let (s, c, k, w, wc) = (l.sheer.at(z).unwrap(), chine(l, z), keel(l, z), l.hw.at(z).unwrap(), chine_hw(l, z));
    vec![[w, s, z], [wc, c, z], [0.0, k, z], [-wc, c, z], [-w, s, z]]
}

/// The hull's stations: dense at the stem and the step.
pub fn hull_stations() -> Vec<f64> {
    let mut zs = vec![];
    let mut z = pb::BOW;
    while z < pb::STERN - 1e-9 {
        zs.push(z);
        z += if z < -3.6 {
            0.03
        } else if z < 3.9 {
            0.12
        } else {
            0.03
        };
    }
    zs.push(pb::STEP_Z - 0.01);
    zs.push(pb::STEP_Z + 0.01);
    zs.push(pb::STERN);
    zs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    zs.dedup_by(|a, b| (*a - *b).abs() < 0.005);
    zs
}

/// The built boat.
#[derive(Clone, Debug)]
pub struct Pbr {
    pub model: Model,
    pub hull: ObjId,
    pub guns_fwd: ObjId,
    pub gun_aft: ObjId,
    pub radome: ObjId,
}

const GREEN: u32 = 0x4c5446;
const DECK: u32 = 0x5a5f55;
const DARK: u32 = 0x1c1e1c;
const METAL: u32 = 0x3a3c3a;
const CANVAS: u32 = 0x55593f;
const GLASS: u32 = 0x24343a;

/// Build the PBR Mk II.
pub fn build_pbr() -> Pbr {
    let l = lines();
    let mut md = Model::new();
    let root = md.root;
    md.graph[root].name = "PBR Mk II".into();
    let hullm = shared(&mut md, "pbr.hull", hull_mat);
    let hull = md.add_group(root, "hull");
    let zs = hull_stations();
    // ---- the hull shell and the deck
    let mut k = Kit::new(0.03, 31.0, None);
    let rings: Vec<Vec<[f64; 3]>> = zs.iter().map(|&z| ring(&l, z)).collect();
    k.loft(&rings, GREEN);
    // the transom: a fan from the section's centre over its ring and the deck edges' chord
    {
        let mut last = rings.last().unwrap().clone();
        last.push(last[0]);
        let c = [0.0, (last[0][1] + last[2][1]) / 2.0, pb::STERN];
        k.loft(&[last.clone(), vec![c; last.len()]], GREEN);
    }
    // the stem: the first ring closed the same way
    {
        let mut first = rings[0].clone();
        first.push(first[0]);
        let c = [0.0, (first[0][1] + first[2][1]) / 2.0, pb::BOW];
        k.loft(&[vec![c; first.len()], first], GREEN);
    }
    // the deck: deck edge to deck edge over a 4 cm crown, port -> starboard
    let deck: Vec<Vec<[f64; 3]>> = zs
        .iter()
        .map(|&z| {
            let (s, w) = (l.sheer.at(z).unwrap(), l.hw.at(z).unwrap());
            vec![[-w, s, z], [-w * 0.5, s + 0.03, z], [0.0, s + 0.04, z], [w * 0.5, s + 0.03, z], [w, s, z]]
        })
        .collect();
    k.loft(&deck, DECK);
    // the rub rail along the deck edge (both sides), from 0.4 m aft of the stem
    for sd in [-1.0, 1.0] {
        let rail: Vec<Vec<[f64; 3]>> = zs
            .iter()
            .filter(|&&z| z > pb::BOW + 0.4)
            .map(|&z| {
                let (s, w) = (l.sheer.at(z).unwrap(), l.hw.at(z).unwrap());
                if sd > 0.0 {
                    vec![[w, s, z], [w + 0.035, s - 0.02, z], [w + 0.035, s - 0.07, z], [w, s - 0.09, z]]
                } else {
                    vec![[-w, s - 0.09, z], [-w - 0.035, s - 0.07, z], [-w - 0.035, s - 0.02, z], [-w, s, z]]
                }
            })
            .collect();
        k.loft(&rail, DARK);
    }
    kit_mesh(&mut md, hull, "shell", &k, &hullm);

    // ---- superstructure: the cabin trunk, the bridge's coaming, the canopy, the aft ballistic plate
    let mut s = Kit::new(0.02, 32.0, None);
    let deck_y = |z: f64| l.sheer.at(z).unwrap() + 0.04;
    let [t0, t1] = pb::TRUNK_Z;
    // the trunk: its sides 1.05 m out, its forward face rounded in plan (a half-disc of slabs)
    let trunk_hw = 1.05;
    let mut outline = vec![];
    for i in 0..=12 {
        let a = PI * i as f64 / 12.0;
        outline.push([trunk_hw * m::cos(a), t0 + 0.55 - 0.55 * m::sin(a)]);
    }
    outline.push([-trunk_hw, t1]);
    outline.push([trunk_hw, t1]);
    s.slab(&outline, deck_y(-0.5) - 0.05, pb::TRUNK_TOP, GREEN, GREEN);
    // windows in the trunk's forward face
    for x in [-0.5, 0.0, 0.5] {
        s.bx(0.32, 0.16, 0.02, GLASS, x, pb::TRUNK_TOP - 0.25, t0 + 0.02);
    }
    // the bridge's coaming / ballistic plates aft of the trunk, both sides
    for sd in [-1.0, 1.0] {
        s.bx(0.05, 0.62, 1.5, GREEN, sd * 1.45, deck_y(1.2) + 0.31, 1.45);
    }
    // the canopy: four posts and a canvas top at Table 1-1's height
    let [c0, c1] = pb::CANOPY_Z;
    for (x, z) in [(-1.2, c0 + 0.1), (1.2, c0 + 0.1), (-1.2, c1 - 0.1), (1.2, c1 - 0.1)] {
        s.rod([x, deck_y(z), z], [x, pb::CANOPY - 0.06, z], 0.025, METAL, 6.0);
    }
    s.bx(2.0 * pb::CANOPY_HW, 0.06, c1 - c0, CANVAS, 0.0, pb::CANOPY - 0.03, (c0 + c1) / 2.0);
    // the aft ballistic plate (drawn in profile only: a plate across the cockpit)
    let [p0, p1, py0, py1] = pb::AFT_PLATE;
    s.bx(1.4, py1 - py0, 0.05, GREEN, 0.0, (py0 + py1) / 2.0, (p0 + p1) / 2.0);
    // the engine hatches aft (flush plates)
    for z in [2.0, 3.0, 3.9] {
        s.bx(2.6, 0.03, 0.8, DECK, 0.0, deck_y(z) + 0.01, z);
    }
    // the forward gun tub's coaming and its shield
    let tub_base = deck_y(pb::TUB[2]);
    s.cyl_full(
        pb::TUB_R,
        pb::TUB_R,
        pb::TUB[1] - tub_base + 0.04,
        GREEN,
        0.0,
        (pb::TUB[1] + tub_base) / 2.0,
        pb::TUB[2],
        0.0,
        0.0,
        0.0,
        24.0,
        true,
    );
    s.cyl_full(
        pb::TUB_R - 0.05,
        pb::TUB_R - 0.05,
        0.03,
        DARK,
        0.0,
        tub_base + 0.01,
        pb::TUB[2],
        0.0,
        0.0,
        0.0,
        24.0,
        false,
    );
    s.bx(1.0, 0.36, 0.06, GREEN, 0.0, pb::TUB[1] + 0.18, pb::TUB[2] + 0.55);
    // handrails: forward on the trunk, aft round the stern
    s.rod([-0.9, pb::TRUNK_TOP + 0.08, t0 + 0.4], [0.9, pb::TRUNK_TOP + 0.08, t0 + 0.4], 0.02, METAL, 6.0);
    for sd in [-1.0, 1.0] {
        let x = sd * 1.45;
        s.rod([x, deck_y(4.5) + 0.45, 3.3], [x, deck_y(4.5) + 0.45, 4.6], 0.02, METAL, 6.0);
        for z in [3.3, 4.6] {
            s.rod([x, deck_y(z), z], [x, deck_y(z) + 0.45, z], 0.02, METAL, 6.0);
        }
    }
    // the identification light mast and the radio antenna (sheet 2: forward of the radome)
    s.rod([0.9, pb::TRUNK_TOP, -1.36], [0.9, 3.5, -1.36], 0.03, METAL, 6.0);
    s.rod([-0.9, pb::TRUNK_TOP, -1.18], [-0.9, 4.78, -1.18], 0.012, DARK, 5.0);
    // bow cleats, spring cleats, stern cleats
    for (x, z) in [(0.35, -4.2), (-0.35, -4.2), (1.5, -1.1), (-1.5, -1.1), (1.55, 4.4), (-1.55, 4.4)] {
        s.bx(0.06, 0.05, 0.22, METAL, x, deck_y(z) + 0.025, z);
    }
    kit_mesh(&mut md, hull, "superstructure", &s, &hullm);

    // ---- the water jets under the stern overhang: nozzles and reverse gates
    let mut j = Kit::new(0.02, 33.0, None);
    for sd in [-1.0, 1.0] {
        let [x, y, z] = pb::JET;
        j.cyl_full(pb::JET_R, pb::JET_R * 1.1, 0.36, METAL, sd * x, y, z - 0.05, PI / 2.0, 0.0, 0.0, 16.0, false);
        j.cyl_full(
            pb::JET_R * 0.75,
            pb::JET_R * 0.75,
            0.02,
            DARK,
            sd * x,
            y,
            z + 0.14,
            PI / 2.0,
            0.0,
            0.0,
            16.0,
            false,
        );
        j.bx(0.34, 0.08, 0.30, METAL, sd * x, y + 0.2, z + 0.12);
    }
    kit_mesh(&mut md, hull, "waterJets", &j, &hullm);

    // ---- the radome on its mast over the canopy
    let radome = md.add_group(hull, "radome");
    {
        let [r0, r1, ry0, ry1] = pb::RADOME;
        let mut r = Kit::new(0.0, 34.0, None);
        r.rod([0.0, pb::CANOPY, (r0 + r1) / 2.0], [0.0, ry0, (r0 + r1) / 2.0], 0.04, METAL, 8.0);
        r.cyl_full(
            0.34,
            0.34,
            ry1 - ry0,
            0xd8d8cc,
            0.0,
            (ry0 + ry1) / 2.0,
            (r0 + r1) / 2.0,
            0.0,
            0.0,
            0.0,
            20.0,
            false,
        );
        kit_mesh(&mut md, radome, "", &r, &hullm);
    }
    // ---- the twin .50s in the tub and the aft M60
    let guns_fwd = md.add_group(hull, "gunsFwd");
    md.graph[guns_fwd].position = Vector3::new(0.0, pb::GUNS[1], pb::TUB[2] + 0.25);
    {
        let mut g = Kit::new(0.0, 35.0, None);
        let len = pb::TUB[2] + 0.25 - pb::GUNS[2];
        for sd in [-1.0, 1.0] {
            g.bx(0.13, 0.16, 0.9, DARK, sd * pb::GUNS[0], 0.0, -0.2);
            g.rod([sd * pb::GUNS[0], 0.02, -0.6], [sd * pb::GUNS[0], 0.02, -len], 0.025, DARK, 8.0);
        }
        g.bx(0.5, 0.3, 0.3, METAL, 0.0, -0.25, 0.2);
        g.rod([0.0, -0.35, 0.2], [0.0, pb::TUB[1] - 0.2 - pb::GUNS[1], 0.2], 0.06, METAL, 8.0);
        kit_mesh(&mut md, guns_fwd, "", &g, &hullm);
    }
    let gun_aft = md.add_group(hull, "gunAft");
    md.graph[gun_aft].position = Vector3::new(pb::AFT_GUN[0], pb::AFT_GUN[1], pb::AFT_GUN[2]);
    {
        let mut g = Kit::new(0.0, 36.0, None);
        g.rod([0.0, -0.05, 0.0], [0.0, deck_y(pb::AFT_GUN[2]) - pb::AFT_GUN[1], 0.0], 0.05, METAL, 8.0);
        g.bx(0.1, 0.14, 0.7, DARK, 0.0, 0.0, 0.2);
        g.rod([0.0, 0.02, 0.5], [0.0, 0.02, 4.77 - pb::AFT_GUN[2]], 0.016, DARK, 6.0);
        kit_mesh(&mut md, gun_aft, "", &g, &hullm);
    }
    Pbr { model: md, hull, guns_fwd, gun_aft, radome }
}
