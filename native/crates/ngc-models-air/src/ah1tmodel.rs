//! The AH-1T SeaCobra (USMC, 1980) as data: **a native unit with no JS source** (the roster brief, roster1.md job A;
//! findings/native-roster-air.md). Built to NAVAIR 01-H1AAB-1 (NATOPS flight manual, 1983, public domain) fig. 1-2
//! "Principal Dimensions": the fuselage, the engine deck and the transmission fairing ("doghouse"), the fin and the
//! boom are lofted from the traced side, top and front views ([`crate::ah1ttrace`]); every other part is placed by
//! the figure's labelled dimensions ([`ah1t`], each with its source) or, where the figure gives none, by a
//! measurement of the figure said so beside it.
//!
//! Subject: BuNo 160111, HMA-269 (MCAS New River), as in 1980: one of the first 33 AH-1Ts, delivered without the
//! TOW provisions (no telescopic sight unit in the nose, no TOW launchers): the M197 20 mm gun in the turret under
//! the nose, the stub wings' four stations with 2.75 in rocket launchers (LAU-61/A inboard, LAU-68 outboard), the
//! 1980 USMC green with black MARINES and a subdued national insignia.
//!
//! Frame: x right, y up, z aft (nose -z), metres; z 0 at the main rotor shaft, the ground at y [`ah1t::GROUND`].
//!
//! Levels (the game's scheme, renderkit/lod.js as in ch46model.rs): every near mesh dissolves out by
//! [`ah1t::FAR_AT`] m (`lod::detail`), and a far level (the fuselage, doghouse, fin and wings, coarse, in one draw)
//! takes over there (`lod::create_lod`).
//!
//! The two cockpits (the gunner in front, the pilot behind and above) are published as data ([`SEATS`], the eye
//! points); their panels are built as far as this pass goes (the findings' cockpit configuration table).

use crate::ah1ttrace;
use crate::lod::{self, LodEntry};
use crate::loftsurf::{Surface, grid_arrays};
use crate::meshkit::{self as k, CanvasTex};
use crate::rotarykit::{BOpts, Bucket, b_mat, canvas, cyl_x, cyl_y, decal, glass, group, ring_geo, rot, side_decal};
use crate::rotarykit::{m_mat, slab3, smooth, sph_g};
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::three::{ObjId, Vector3};
use ngc_geo::gamemats::{DetailSpec, Opts, Rk};
use ngc_geo::loftkit::{GridUv, Sampler, Track, pl, sampler, track};
use ngc_geo::{BufferAttribute, BufferGeometry, Model, Side};
use std::f64::consts::{PI, TAU};

/// The dimension table, in model metres (findings/native-roster-air.md "Dimensions"). "fig. 1-2" = NAVAIR
/// 01-H1AAB-1 fig. 1-2 Principal Dimensions; "drawn" = measured off that figure at the side view's 99.39 px/m.
pub mod ah1t {
    /// fig. 1-2: the ground line (side py 2636) in the model frame
    pub const GROUND: f64 = -1.70;
    /// fig. 1-2: main rotor diameter 48 ft
    pub const R: f64 = 7.3152;
    /// fig. 1-2 top view: blade chord 33 in
    pub const CHORD: f64 = 0.8382;
    /// fig. 1-2: 13 ft 9 in, the ground to the top of the hub
    pub const HUB_TOP: f64 = GROUND + 4.191;
    /// drawn: the blades' plane (side py 2245)
    pub const HUB_Y: f64 = 2.234;
    /// drawn: the doghouse top at the shaft (where the mast leaves it)
    pub const MAST_FOOT: f64 = 1.30;
    /// fig. 1-2: tail rotor diameter 9 ft 8 in
    pub const TR_R: f64 = 1.4732;
    /// drawn: the tail rotor hub (side px 1850..1860, py 2355; top view py 1490: on the right)
    pub const TR_HUB: [f64; 3] = [0.50, 1.127, 8.77];
    /// drawn: the tail rotor blade chord (side view, 30 px)
    pub const TR_CHORD: f64 = 0.30;
    /// fig. 1-2: skid track 7 ft (undeflected)
    pub const SKID_X: f64 = 1.0668;
    /// drawn: the skid tube from its toe to its heel (the label 12 ft 2 in reads 3.71 m; the drawing 3.59 m)
    pub const SKID_Z: [f64; 2] = [-2.63, 0.87];
    /// drawn: the cross tubes (side px 827 and 1034)
    pub const CROSS_Z: [f64; 2] = [-1.58, 0.51];
    /// drawn: the skid tube's radius (3.5 in tube: not in the figure)
    pub const SKID_R: f64 = 0.045;
    /// fig. 1-2: the stub wing span 10 ft 8 in (the tip fairings' outer faces)
    pub const WING_SPAN: f64 = 3.2512;
    /// fig. 1-2 front view: the wing's upper surface at the tip 5 ft 1 in above the ground; this is its chord
    /// plane (the tip's half thickness, 0.06 m, below)
    pub const WING_Y: f64 = GROUND + 1.549 - 0.06;
    /// drawn (top view): the wing's leading and trailing edges at the root and the tip
    pub const WING_ROOT: [f64; 2] = [-0.42, 0.34];
    pub const WING_TIP: [f64; 2] = [-0.55, 0.12];
    /// the store stations' spans from the centre line (drawn: the inboard pylon in the front view; the outboard
    /// one estimated between it and the tip): inboard, outboard
    pub const STATIONS_X: [f64; 2] = [0.86, 1.33];
    /// fig. 1-2: the elevator span 6 ft 11 in (2.108 m; drawn 2.18 m: the drawing kept)
    pub const ELEV_HALF: f64 = 1.09;
    pub const ELEV_ROOT: [f64; 2] = [5.34, 6.07];
    pub const ELEV_TIP: [f64; 2] = [5.55, 6.07];
    /// drawn (side view): the elevator's height
    pub const ELEV_Y: f64 = -0.48;
    /// drawn: the turret (M97) under the nose: centre z, top y, radius, height
    pub const TURRET: [f64; 4] = [-3.52, -0.75, 0.30, 0.52];
    /// drawn: the M197's muzzles (side px 470: 1 ft 3 in ahead of the nose)
    pub const MUZZLE_Z: f64 = -5.17;
    pub const GUN_Y: f64 = -1.066;
    /// the nose tip (side px 507.5)
    pub const NOSE_Z: f64 = -4.795;
    /// the levels' switch distance (as the CH-46)
    pub const FAR_AT: f64 = 700.0;
    /// main rotor speed, 100 % Nr: NOT in the parts of the manual searched (Bell 214 dynamic system: about 300 rpm;
    /// unverified): rad/s
    pub const OMEGA: f64 = 300.0 * std::f64::consts::PI / 30.0;
    /// the tail rotor's speed: unverified (ratio as the UH-1H's, about 5.5 x the main rotor)
    pub const TR_OMEGA: f64 = OMEGA * 5.5;
}
use ah1t as C;

/// A crew station: its name, the seat reference point (the cushion's top, centre), the design eye (estimated: see
/// the findings) and what it is.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub name: &'static str,
    pub seat: [f64; 3],
    pub eye: [f64; 3],
    pub role: &'static str,
}

/// The two crew stations (fig. 1-2's seat outlines and canopy; FO-6 / FO-7 for what each station holds).
pub const SEATS: [Seat; 2] = [
    Seat {
        name: "gunner",
        seat: [0.0, -0.30, -3.10],
        eye: [0.0, 0.42, -3.22],
        role: "copilot / gunner, front seat: the turret's sight and hand control, the gunner's flight controls (FO-7)",
    },
    Seat {
        name: "pilot",
        seat: [0.0, -0.12, -1.66],
        eye: [0.0, 0.60, -1.78],
        role: "pilot, rear seat (higher): flight controls, the wing stores and the fixed-forward gun (FO-6)",
    },
];

/// The gunner's instrument panel traced from FO-7 (Copilot/Gunner Cockpit Diagram, NAVAIR 01-H1AAB-1 change 1,
/// N2/83), scaled by its 3.125 in dials (80 px/in on the archive's page image, leaf 386): (name, x, y, w, h) in
/// inches from the panel outline's top-left corner, x right, y down; w = h = the bezel's diameter for a round
/// instrument (`h` 0), a rectangle's width and height otherwise. The outline is 13.0 x 29.0 in.
pub const GUNNER_PANEL: [(&str, f64, f64, f64, f64); 13] = [
    ("rotor / engine rpm (dual tachometer)", 2.70, 13.25, 3.125, 0.0),
    ("altimeter", 2.70, 16.63, 3.125, 0.0),
    ("attitude indicator", 2.70, 20.50, 3.125, 0.0),
    ("airspeed indicator", 2.70, 24.25, 3.125, 0.0),
    ("heading indicator (compass card)", 6.43, 20.70, 3.125, 0.0),
    ("torque (dual)", 6.43, 24.35, 3.125, 0.0),
    ("gas producer % rpm, engine 1", 4.00, 3.50, 2.25, 0.0),
    ("gas producer % rpm, engine 2", 6.55, 2.50, 2.25, 0.0),
    ("instrument (upper right, unlabelled in the scan)", 9.40, 1.75, 2.25, 0.0),
    ("instrument (right, unlabelled in the scan)", 9.25, 5.25, 2.25, 0.0),
    ("armament control panel", 2.40, 5.00, 4.70, 5.65),
    ("caution panel", 8.60, 17.85, 2.25, 7.40),
    ("caution test / bright-dim panel", 2.50, 26.35, 4.75, 1.75),
];

/// The store stations (wing, side, position of the pylon's lower face, the store fitted in 1980).
pub fn stations() -> Vec<(&'static str, [f64; 3], &'static str)> {
    let y = C::WING_Y - 0.30;
    vec![
        ("left outboard", [-C::STATIONS_X[1], y, -0.18], "LAU-68 (7 x 2.75 in)"),
        ("left inboard", [-C::STATIONS_X[0], y, -0.18], "LAU-61/A (19 x 2.75 in)"),
        ("right inboard", [C::STATIONS_X[0], y, -0.18], "LAU-61/A (19 x 2.75 in)"),
        ("right outboard", [C::STATIONS_X[1], y, -0.18], "LAU-68 (7 x 2.75 in)"),
    ]
}

// ------------------------------------------------------------------------------------------------ lofted surfaces

/// How a loft's (lateral u, vertical v, station s) lands in the model frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    /// stations along z: (u, v, s) -> (x, y, z): the fuselage, the doghouse
    Body,
    /// stations along y, the section in the (x, z) plane: (u, s, v): the fin (v along the chord)
    Fin { x: f64 },
    /// stations along x (a right wing; `side` -1 mirrors it), the section in the (y, z) plane: (s, y + u, v)
    Wing { y: f64, side: f64 },
}

/// A lofted surface: station rows `[s, t, b, w, ym, nT, nB, lean, keel]` through Fritsch-Carlson tracks (the loft
/// kit's), superellipse halves joined at `ym` (as loftkit's `secPt`), the upper half leaning in by `lean` towards
/// its top, the lower half drawn in by `keel` towards its bottom (the AH-1's narrow belly under the cockpit sills).
pub struct Loft {
    tr: Track,
    pub s0: f64,
    pub s1: f64,
    pub axis: Axis,
}

/// The section point (u, v) of one station's parameters at angle `phi` (0 = the top, pi/2 = the right).
pub fn sec(p: &[f64], phi: f64) -> (f64, f64) {
    let (t, b, w, ym, n_t, n_b, lean, keel) = (p[0], p[1], m::max(0.0, p[2]), p[3], p[4], p[5], p[6], p[7]);
    let (s, c) = (m::sin(phi), m::cos(phi));
    let up = c >= 0.0;
    let e = 2.0 / if up { n_t } else { n_b };
    let mut u = w * m::sign(s) * m::pow(s.abs(), e);
    let v = if up { ym + (t - ym) * m::pow(c, e) } else { ym - (ym - b) * m::pow(-c, e) };
    if up && lean > 0.0 && t > ym {
        u *= 1.0 - lean * (v - ym) / (t - ym);
    }
    if !up && keel > 0.0 && ym > b {
        u *= 1.0 - keel * (ym - v) / (ym - b);
    }
    (u, v)
}

impl Loft {
    pub fn new(rows: &[[f64; 9]], axis: Axis) -> Loft {
        let keys: Vec<Vec<f64>> = rows.iter().map(|r| r.to_vec()).collect();
        Loft { tr: track(&keys), s0: rows[0][0], s1: rows[rows.len() - 1][0], axis }
    }
    fn map(&self, s: f64, u: f64, v: f64) -> [f64; 3] {
        match self.axis {
            Axis::Body => [u, v, s],
            Axis::Fin { x } => [x + u, s, v],
            Axis::Wing { y, side } => [side * s, y + u, v],
        }
    }
    /// The section's centre at station s (the outward test of the normals).
    fn centre(&self, s: f64) -> [f64; 3] {
        let p = self.tr.eval(s);
        self.map(s, 0.0, (p[0] + p[1]) / 2.0)
    }
}

impl Surface for Loft {
    fn at(&self, s: f64, phi: f64) -> [f64; 3] {
        let p = self.tr.eval(s.clamp(self.s0, self.s1));
        let (u, v) = sec(&p, phi);
        self.map(s, u, v)
    }
    /// From central differences (as loftkit's `bodySurface`), turned outward.
    fn normal(&self, s: f64, phi: f64) -> [f64; 3] {
        let (e, es) = (1e-3, 2e-3);
        let a = self.at(s, phi - e);
        let b = self.at(s, phi + e);
        let c = self.at(m::max(self.s0, s - es), phi);
        let d = self.at(m::min(self.s1, s + es), phi);
        let p = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let q = [d[0] - c[0], d[1] - c[1], d[2] - c[2]];
        let mut n = [q[1] * p[2] - q[2] * p[1], q[2] * p[0] - q[0] * p[2], q[0] * p[1] - q[1] * p[0]];
        let l = m::hypot3(n[0], n[1], n[2]);
        let pt = self.at(s, phi);
        let ctr = self.centre(s);
        let out = [pt[0] - ctr[0], pt[1] - ctr[1], pt[2] - ctr[2]];
        if l < 1e-10 {
            // a pointed end: along the station axis, away from the middle
            let mid = (self.s0 + self.s1) / 2.0;
            let sg = if s < mid { -1.0 } else { 1.0 };
            return match self.axis {
                Axis::Body => [0.0, 0.0, sg],
                Axis::Fin { .. } => [0.0, sg, 0.0],
                Axis::Wing { side, .. } => [sg * side, 0.0, 0.0],
            };
        }
        for v in n.iter_mut() {
            *v /= l;
        }
        if n[0] * out[0] + n[1] * out[1] + n[2] * out[2] < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        n
    }
    fn z0(&self) -> f64 {
        self.s0
    }
    fn z1(&self) -> f64 {
        self.s1
    }
}

/// A loft's geometry: arc-length UVs (metres), the quads `mat_of(i, j)` puts in material groups (-1 drops one), the
/// winding chosen so that every face looks along its outward normal.
pub fn loft_geo<S: Surface>(
    l: &S,
    ss: &[f64],
    phis: &[f64],
    mat_of: Option<&dyn Fn(usize, usize) -> i32>,
    off: f64,
) -> BufferGeometry {
    let flip = winding_flip(l, ss, phis);
    let a = grid_arrays(l, ss, phis, off, None, GridUv::Arc, flip, true);
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(a.position, 3));
    g.set_attribute("normal", BufferAttribute::from_f32(a.normal, 3));
    g.set_attribute("uv", BufferAttribute::from_f32(a.uv, 2));
    let Some(mat_of) = mat_of else {
        g.set_index(a.index);
        return g;
    };
    let np = phis.len() as u32;
    let mut buckets: Vec<Vec<u32>> = Vec::new();
    for q in a.index.chunks(6) {
        let v = q[0];
        let (i, j) = ((v / np) as usize, (v % np) as usize);
        let mi = mat_of(i, j);
        if mi < 0 {
            continue;
        }
        let mi = mi as usize;
        if buckets.len() <= mi {
            buckets.resize(mi + 1, Vec::new());
        }
        buckets[mi].extend_from_slice(q);
    }
    let mut index = Vec::new();
    for (mi, b) in buckets.iter().enumerate() {
        if b.is_empty() {
            continue;
        }
        g.add_group(index.len(), b.len(), mi);
        index.extend_from_slice(b);
    }
    g.set_index(index);
    g
}

/// Whether grid_arrays's winding must be flipped for this loft's mapping (a quad mid-body: its geometric normal
/// against the outward one).
fn winding_flip<S: Surface>(l: &S, ss: &[f64], phis: &[f64]) -> bool {
    let i = ss.len() / 2;
    let j = phis.len() / 4;
    let p = |i: usize, j: usize| l.at(ss[i], phis[j]);
    let (a, b, d) = (p(i, j), p(i, j + 1), p(i + 1, j));
    // grid_arrays's unflipped triangle (a, d, b)
    let (e1, e2) = ([d[0] - a[0], d[1] - a[1], d[2] - a[2]], [b[0] - a[0], b[1] - a[1], b[2] - a[2]]);
    let gn = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
    let n = l.normal(ss[i], phis[j]);
    gn[0] * n[0] + gn[1] * n[1] + gn[2] * n[2] < 0.0
}

/// `n + 1` angles over the full turn.
pub fn phis(n: usize) -> Vec<f64> {
    (0..=n).map(|j| TAU * j as f64 / n as f64).collect()
}

/// Stations: each range [a, b, step], plus the extra stops, sorted and deduplicated.
pub fn stops(ranges: &[[f64; 3]], extra: &[f64]) -> Vec<f64> {
    crate::stationtable::station_list(ranges, extra)
}

// ------------------------------------------------------------------------------------------------ the traced shape

/// The trace's samplers (running median 0.08 m against the drawing's line weight; masked samples bridged).
pub struct Trace {
    pub top: Sampler,
    pub bot: Sampler,
    pub hw: Sampler,
}

impl Trace {
    pub fn new() -> Trace {
        Trace {
            top: sampler(&ah1ttrace::side_cols(true), 0.08, None),
            bot: sampler(&ah1ttrace::side_cols(false), 0.08, None),
            hw: sampler(&ah1ttrace::top_cols(), 0.08, None),
        }
    }
    fn top(&self, z: f64) -> f64 {
        self.top.at(z).unwrap_or(0.0)
    }
    fn bot(&self, z: f64) -> f64 {
        self.bot.at(z).unwrap_or(-0.5)
    }
    fn hw(&self, z: f64) -> f64 {
        self.hw.at(m::min(z, 8.2)).unwrap_or(0.13)
    }
}

impl Default for Trace {
    fn default() -> Self {
        Trace::new()
    }
}

/// The engine deck under the doghouse (drawn: the cowl line under the transmission fairing, side view; the front
/// view's shoulder at y 0.85).
pub fn deck(z: f64) -> f64 {
    pl(&[[-0.97, 0.80], [-0.4, 0.86], [2.2, 0.86], [2.6, 0.77]], z)
}

/// The boom's top through the fin (the trace's top there is the fin's leading edge).
fn boom_top(z: f64) -> f64 {
    pl(&[[6.9, -0.01], [8.4, 0.06]], z)
}

/// The fuselage's last station (inside the fin).
pub const BODY_END: f64 = 8.36;

/// The fuselage's station rows.
pub fn body_rows(tr: &Trace, ss: &[f64]) -> Vec<[f64; 9]> {
    ss.iter()
        .map(|&z| {
            let nose = smooth(-z, 4.2, 4.79);
            let t = if (-0.97..=2.6).contains(&z) {
                m::min(tr.top(z), deck(z))
            } else if z > 7.0 {
                m::min(tr.top(z), boom_top(z))
            } else {
                tr.top(z)
            };
            let b = m::min(tr.bot(z), t - 0.04);
            // the nose is blunt (0.16 m half width at its tip, top view): one closing station 1 cm ahead of it
            let tip = z < C::NOSE_Z - 1e-3;
            let (t, b) = if tip { (-0.29, -0.31) } else { (t, b) };
            let w = if tip { 0.0 } else { tr.hw(z) };
            let ym = if tip {
                -0.30
            } else {
                pl(
                    &[
                        [-4.79, -0.30],
                        [-4.2, -0.33],
                        [-3.0, -0.22],
                        [-1.5, -0.12],
                        [-0.9, -0.05],
                        [2.5, -0.05],
                        [2.95, -0.43],
                        [6.5, -0.38],
                        [8.36, -0.17],
                    ],
                    z,
                )
                .clamp(b + 0.02, t - 0.02)
            };
            // the canopy's tumblehome over the cockpit, a boxy engine cowl, a rounder boom
            let cockpit = smooth(z, -4.3, -3.8) * (1.0 - smooth(z, -1.1, -0.9));
            let cowl = smooth(z, -1.0, -0.8) * (1.0 - smooth(z, 2.5, 2.8));
            let n_t = 2.4 + 1.2 * cowl - 0.2 * nose;
            let n_b = 2.6 + 0.8 * cockpit + 0.6 * cowl - 0.4 * nose;
            let lean = 0.42 * cockpit + 0.12 * cowl + 0.08;
            let keel = 0.22 * (cockpit + cowl).min(1.0) + 0.1;
            [z, t, b, w, ym, n_t, n_b, lean, keel]
        })
        .collect()
}

/// The doghouse (the transmission fairing on the engine deck): its station rows. The front view gives its half
/// width (0.34 m at y 0.91..1.27); its top is the side view's.
pub fn doghouse_rows(tr: &Trace, ss: &[f64]) -> Vec<[f64; 9]> {
    ss.iter()
        .map(|&z| {
            let d = deck(z);
            let t = m::max(tr.top(z), d + 0.02);
            let w = 0.34 * smooth(z, -0.98, -0.80) * (1.0 - 0.3 * smooth(z, 1.2, 2.3));
            [z, t, d - 0.10, w, d + 0.06, 3.0, 4.0, 0.3, 0.0]
        })
        .collect()
}

/// The fin's leading edge and its aft edge (the trailing edge, then the tip cut) at height y (drawn, fig. 1-2).
pub fn fin_edges(y: f64) -> (f64, f64) {
    let le = 7.21 + 1.225 * y;
    let af = if y < 0.574 { 8.30 + (y + 0.33) * 0.744 } else { 9.04 - (y - 0.574) * 0.882 };
    (le, m::max(le, af))
}

/// The fin's top (the leading edge meets the tip cut).
pub const FIN_TOP: f64 = 1.107;

fn fin_rows(ys: &[f64]) -> Vec<[f64; 9]> {
    ys.iter()
        .map(|&y| {
            let (le, af) = fin_edges(y);
            let th = 0.13 - 0.05 * (y / FIN_TOP).clamp(0.0, 1.0);
            let ym = le + (af - le) * 0.3;
            [y, af, le, if y >= FIN_TOP - 1e-6 { 0.0 } else { th }, ym, 1.5, 2.0, 0.0, 0.0]
        })
        .collect()
}

/// A wing-like loft's rows over its span: root and tip (leading, trailing edge), the half thickness at each.
pub fn wing_rows(ss: &[f64], root: [f64; 2], tip: [f64; 2], th: [f64; 2]) -> Vec<[f64; 9]> {
    let (s0, s1) = (ss[0], ss[ss.len() - 1]);
    ss.iter()
        .map(|&s| {
            let k = (s - s0) / (s1 - s0);
            let le = root[0] + (tip[0] - root[0]) * k;
            let te = root[1] + (tip[1] - root[1]) * k;
            let w = th[0] + (th[1] - th[0]) * k;
            [s, te, le, w, le + (te - le) * 0.3, 1.6, 2.0, 0.0, 0.0]
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------ the model

/// What `animate` reads.
#[derive(Clone, Debug, Default)]
pub struct Ah1tLook {
    /// rotor speed over 100 % (0..1)
    pub nr: Option<f64>,
    /// the turret's azimuth (rad, + left) and the gun's elevation (rad, + up), body frame
    pub turret: Option<(f64, f64)>,
    /// the anti-collision light and the navigation lights
    pub run: bool,
}

/// The rotor's handles.
#[derive(Clone, Debug)]
pub struct Rotor {
    pub spin: ObjId,
    pub disc: ObjId,
    pub disc_m: String,
    pub psi: f64,
}

/// `build_ah1t()`'s result: the model and its handles.
pub struct Ah1t {
    pub model: Model,
    pub main: Rotor,
    pub tail: Rotor,
    pub turret: ObjId,
    pub gun: ObjId,
    pub near: ObjId,
    pub far: ObjId,
    pub lods: Vec<LodEntry>,
    pub canvases: Vec<CanvasTex>,
    pub beacon: ObjId,
    pub beacon_on: String,
    pub beacon_off: String,
}

fn smooth_o(r: &'static str) -> Opts<'static> {
    Opts { rk: Rk::Spec { role: Some(r), detail: DetailSpec::Base }, flat_shading: Some(false), ..Opts::default() }
}
fn role(r: &'static str) -> Opts<'static> {
    Opts { rk: Rk::Role(r), ..Opts::default() }
}

/// The 1980 USMC green (unverified against an FS 595 chip for this airframe: the photo of 1982 and the CH-46's).
const GREEN: u32 = 0x4d5838;

/// Builds the AH-1T.
pub fn build_ah1t() -> Ah1t {
    let tr = Trace::new();
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "ah1t".into();
    let green = m_mat(&mut md, GREEN, &smooth_o("flat"));
    let green_f = m_mat(&mut md, GREEN, &role("flat"));
    let dark = m_mat(&mut md, 0x1d201a, &smooth_o("flat"));
    let black = m_mat(&mut md, 0x141512, &Opts { shininess: Some(6.0), ..role("dark") });
    let metal = m_mat(&mut md, 0x4a4d4f, &Opts { shininess: Some(50.0), ..Opts::default() });
    let blade_m = m_mat(&mut md, 0x23251f, &Opts { shininess: Some(25.0), ..Opts::default() });
    // (darker and denser than the CH-46's: the canopy read as absent from outside at 0.30 in the program)
    let glass_m = glass(&mut md, 0x55686a, 0.50);
    let inner = m_mat(&mut md, 0x2b2e28, &Opts { side: Some(Side::Back), ..role("flat") });
    let panel = m_mat(&mut md, 0x1a1b1a, &role("dark"));
    let seat_m = m_mat(&mut md, 0x34362f, &role("fabric"));
    let tube_m = m_mat(&mut md, 0x2e3128, &role("dark"));
    let dial_m = m_mat(&mut md, 0x2a2c2c, &role("lamp"));
    let near = group(&mut md, g, "nearLOD", 0.0, 0.0, 0.0);
    let far = group(&mut md, g, "farLOD", 0.0, 0.0, 0.0);

    // ---- the fuselage: nose, cockpits, engine deck, boom, to inside the fin. Glass over the canopy's opening
    // (drawn: the sill rises from the gunner's windscreen to the pilot's canopy end), a frame between the two
    // canopies and round the windscreen.
    let zs = stops(
        &[
            [-4.80, -4.3, 0.025],
            [-4.3, -3.0, 0.05],
            [-3.0, -1.1, 0.1],
            [-1.1, -0.8, 0.03],
            [-0.8, 2.4, 0.1],
            [2.4, 3.0, 0.03],
            [3.0, 7.0, 0.2],
            [7.0, BODY_END, 0.08],
        ],
        &[-4.805, -3.95, -2.93, -2.5, -1.05, 2.60, 2.62, 2.64, 2.66],
    );
    let rows = body_rows(&tr, &zs);
    let body = Loft::new(&rows, Axis::Body);
    let ph = phis(48);
    let sill = |z: f64| pl(&[[-3.95, -0.30], [-1.4, 0.10], [-1.08, 0.40], [-1.0, 0.75]], z);
    let frame = |z: f64, y: f64| {
        // the frame between the canopies (drawn: from the roof at z -2.93 down and aft to z -2.51 at the sill)
        let fz = -2.93 + (0.64 - y) * (0.42 / 0.75);
        (z - fz).abs() < 0.04
    };
    let mat_of = |i: usize, j: usize| -> i32 {
        let (za, zb) = (zs[i], zs[i + 1]);
        let zc = (za + zb) / 2.0;
        let p = body.at(zc, (ph[j] + ph[j + 1]) / 2.0);
        // (glass up to the roof line: the canopy has no centre frame)
        if (-3.92..=-1.02).contains(&zc) && p[1] > sill(zc) + 0.03 {
            if frame(zc, p[1]) {
                return 2;
            }
            return 1;
        }
        // the anti-glare panel ahead of the windscreen
        if (-4.3..=-3.95).contains(&zc) && p[1] > -0.2 && p[0].abs() < 0.25 {
            return 2;
        }
        0
    };
    k::mesh_multi(&mut md, loft_geo(&body, &zs, &ph, Some(&mat_of), 0.0), &[&green, &glass_m, &dark], near, "fuselage");
    // the cockpits' lining (the inside of the skin, seen through the glass)
    {
        let zl: Vec<f64> = zs.iter().copied().filter(|z| (-4.0..=-0.95).contains(z)).collect();
        let keep = |i: usize, j: usize| -> i32 {
            let zc = (zl[i] + zl[i + 1]) / 2.0;
            let p = body.at(zc, (ph[j] + ph[j + 1]) / 2.0);
            if p[1] < sill(zc) + 0.05 { 0 } else { -1 }
        };
        k::mesh(&mut md, loft_geo(&body, &zl, &ph, Some(&keep), -0.025), &inner, near, "cockpitLining");
    }

    // ---- the doghouse on the engine deck
    let zd = stops(&[[-0.97, -0.75, 0.025], [-0.75, 2.3, 0.1]], &[]);
    let dog = Loft::new(&doghouse_rows(&tr, &zd), Axis::Body);
    let ph24 = phis(32);
    k::mesh(&mut md, loft_geo(&dog, &zd, &ph24, None, 0.0), &green, near, "doghouse");

    // ---- the fin (sections along its height)
    let ys = stops(&[[-0.30, FIN_TOP, 0.05]], &[]);
    let fin = Loft::new(&fin_rows(&ys), Axis::Fin { x: 0.0 });
    k::mesh(&mut md, loft_geo(&fin, &ys, &ph24, None, 0.0), &green, near, "fin");

    // ---- the stub wings and the elevators (both sides), the wing tips' fairings
    let wing_s = stops(&[[0.40, C::WING_SPAN / 2.0 - 0.07, 0.08]], &[]);
    let elev_s = stops(&[[0.12, C::ELEV_HALF, 0.08]], &[]);
    for side in [1.0, -1.0] {
        let wl =
            Loft::new(&wing_rows(&wing_s, C::WING_ROOT, C::WING_TIP, [0.10, 0.06]), Axis::Wing { y: C::WING_Y, side });
        k::mesh(&mut md, loft_geo(&wl, &wing_s, &ph24, None, 0.0), &green, near, "wing");
        let el =
            Loft::new(&wing_rows(&elev_s, C::ELEV_ROOT, C::ELEV_TIP, [0.045, 0.03]), Axis::Wing { y: C::ELEV_Y, side });
        k::mesh(&mut md, loft_geo(&el, &elev_s, &ph24, None, 0.0), &green, near, "elevator");
        // the tip fairing hangs under the tip (front view: y -0.49..-0.14)
        let tip =
            sph_g(1.0, side * (C::WING_SPAN / 2.0 - 0.07), C::WING_Y - 0.105, -0.22, 0.07, 0.175, 0.38, 10.0, 8.0);
        k::mesh(&mut md, tip, &green_f, near, "wingTip");
    }

    // ---- intakes (the engine air inlets on the deck's sides, z -0.30..0.54 by the side view's lip; the front view's
    // 0.63..0.685 m half width at y 0.12..0.97): boxy lofts, the inlet's mouth dark
    {
        let zi = stops(&[[-0.30, 0.54, 0.06]], &[-0.26, 0.50]);
        let rows: Vec<[f64; 9]> = zi
            .iter()
            .map(|&z| {
                let w = 0.13 * smooth(z, -0.31, -0.20) * (1.0 - 0.6 * smooth(z, 0.30, 0.54));
                [z, 0.98, 0.10, w, 0.54, 4.0, 4.0, 0.0, 0.0]
            })
            .collect();
        let il = Loft::new(&rows, Axis::Body);
        let mut b = Bucket::new();
        for s in [1.0, -1.0] {
            let mut g1 = loft_geo(&il, &zi, &phis(24), None, 0.0);
            g1.translate(s * 0.56, 0.0, 0.0);
            k::mesh(&mut md, g1, &green, near, "intake");
            b.add(sph_g(1.0, s * 0.60, 0.54, -0.27, 0.07, 0.36, 0.03, 10.0, 6.0), &black);
        }
        b.flush(&mut md, near, "intakeMouth");
    }
    // ---- the exhausts (the twin-pac's two nozzles at the cowl's aft end, angled up; drawn at z 2.45..2.6)
    {
        let mut b = Bucket::new();
        for s in [1.0, -1.0] {
            // (the 1982 photo: a round nozzle, about 0.35 m across, at the cowl's aft upper corner, looking aft)
            let mut e = cyl_x(0.18, 0.34, 16.0);
            e.rotate_y(PI / 2.0);
            e.rotate_x(-0.15);
            e.translate(s * 0.24, 0.60, 2.43);
            b.add(e, &dark);
            let mut lip = cyl_x(0.13, 0.02, 16.0);
            lip.rotate_y(PI / 2.0);
            lip.rotate_x(-0.15);
            lip.translate(s * 0.24, 0.625, 2.605);
            b.add(lip, &black);
        }
        b.flush(&mut md, near, "exhaust");
    }

    // ---- the turret (M97) and the M197 20 mm
    let turret = group(&mut md, near, "turret", 0.0, C::TURRET[1] - C::TURRET[3] / 2.0, C::TURRET[0]);
    {
        let mut b = Bucket::new();
        b.add(cyl_y(C::TURRET[2], C::TURRET[2] * 0.92, C::TURRET[3], 18.0, false), &green_f);
        b.add(
            sph_g(1.0, 0.0, -C::TURRET[3] / 2.0, 0.0, C::TURRET[2] * 0.92, 0.10, C::TURRET[2] * 0.92, 14.0, 6.0),
            &green_f,
        );
        b.flush(&mut md, turret, "turretDrum");
    }
    let gun = group(&mut md, turret, "gun", 0.0, C::GUN_Y - (C::TURRET[1] - C::TURRET[3] / 2.0), -0.10);
    {
        let mut b = Bucket::new();
        let len = (C::TURRET[0] - 0.10) - C::MUZZLE_Z;
        for i in 0..3 {
            let a = i as f64 * TAU / 3.0;
            let mut br = cyl_x(0.022, len, 8.0);
            br.rotate_y(PI / 2.0);
            br.translate(0.045 * m::cos(a), 0.045 * m::sin(a), -len / 2.0);
            b.add(br, &metal);
        }
        let mut cl = cyl_x(0.085, 0.07, 12.0);
        cl.rotate_y(PI / 2.0);
        cl.translate(0.0, 0.0, -len + 0.12);
        b.add(cl, &metal);
        let mut hs = cyl_x(0.10, 0.55, 12.0);
        hs.rotate_y(PI / 2.0);
        hs.translate(0.0, 0.0, 0.05);
        b.add(hs, &dark);
        b.flush(&mut md, gun, "m197");
    }

    // ---- the skids: tubes with an upturned toe, two arched cross tubes
    {
        let mut b = Bucket::new();
        let y0 = C::GROUND + C::SKID_R;
        for s in [1.0, -1.0] {
            let x = s * C::SKID_X;
            let pts = [
                [x, y0 + 0.16, C::SKID_Z[0] - 0.06],
                [x, y0 + 0.05, C::SKID_Z[0] + 0.12],
                [x, y0, C::SKID_Z[0] + 0.35],
                [x, y0, C::SKID_Z[1] - 0.2],
                [x, y0 + 0.01, C::SKID_Z[1]],
            ];
            b.add(round_tube(&pts, C::SKID_R, 24, 8), &tube_m);
            for &cz in &C::CROSS_Z {
                let fb = tr.bot(cz) + 0.05;
                let pts = [
                    [s * 0.30, fb, cz],
                    [s * 0.62, fb - 0.02, cz],
                    [s * 0.92, (fb + y0) / 2.0, cz],
                    [x, y0 + 0.06, cz],
                ];
                b.add(round_tube(&pts, 0.042, 12, 8), &tube_m);
            }
        }
        b.flush(&mut md, near, "skids");
    }

    // ---- the pitot tube (fig. 1-1 #18: on the doghouse's front face, pointing ahead; its height read off the
    // figure's perspective)
    {
        let mut b = Bucket::new();
        b.add(round_tube(&[[0.0, 1.08, -0.93], [0.0, 1.08, -1.10], [0.0, 1.08, -1.28]], 0.012, 4, 6), &metal);
        b.flush(&mut md, near, "pitot");
    }

    // ---- the tail skid (drawn: under the fin, z 8.0..8.45)
    {
        let mut b = Bucket::new();
        b.add(round_tube(&[[0.0, -0.66, 7.95], [0.0, -0.80, 8.25], [0.0, -0.88, 8.45]], 0.025, 8, 6), &tube_m);
        b.flush(&mut md, near, "tailSkid");
    }

    // ---- the store stations: pylons and the 1980 rocket launchers
    for (_, p, store) in stations() {
        let mut b = Bucket::new();
        let s = m::sign(p[0]);
        let py = C::WING_Y - 0.08;
        b.add(
            slab3(&[[-0.50, py, 0.06], [0.10, py, 0.06], [0.04, p[1], 0.06], [-0.42, p[1], 0.06]], |zz, yy, w| {
                [p[0] + w * s, yy, zz]
            }),
            &green_f,
        );
        let (r, len) = if store.starts_with("LAU-61") { (0.205, 1.68) } else { (0.127, 1.60) };
        let cy = p[1] - r - 0.01;
        let mut body_g = cyl_x(r, len - 0.25, 18.0);
        body_g.rotate_y(PI / 2.0);
        body_g.translate(p[0], cy, -0.18);
        b.add(body_g, &green_f);
        b.add(sph_g(1.0, p[0], cy, -0.18 - (len - 0.25) / 2.0, r, r, 0.22, 16.0, 6.0), &green_f);
        b.add(sph_g(1.0, p[0], cy, -0.18 + (len - 0.25) / 2.0, r, r, 0.08, 16.0, 4.0), &dark);
        b.flush(&mut md, near, "store");
    }

    // ---- the cockpits: two seats, two panels with their glare shields (FO-6, FO-7: the outlines; the faces are
    // the cockpit pass's), the pilot's and the gunner's sticks
    {
        let mut b = Bucket::new();
        for st in &SEATS {
            let [_, sy, sz] = st.seat;
            b.add(
                slab3(
                    &[
                        [sz - 0.22, sy, 0.48],
                        [sz + 0.22, sy, 0.48],
                        [sz + 0.22, sy - 0.08, 0.48],
                        [sz - 0.22, sy - 0.08, 0.48],
                    ],
                    |zz, yy, w| [w, yy, zz],
                ),
                &seat_m,
            );
            b.add(
                slab3(
                    &[
                        [sz + 0.22, sy - 0.05, 0.46],
                        [sz + 0.30, sy + 0.72, 0.42],
                        [sz + 0.38, sy + 0.72, 0.42],
                        [sz + 0.30, sy - 0.05, 0.46],
                    ],
                    |zz, yy, w| [w, yy, zz],
                ),
                &seat_m,
            );
            // the panel: its face square to the eye, its top under the glare shield (the gunner's: FO-7, below)
            let pz = st.eye[2] - 0.72;
            let gunner = st.name == "gunner";
            let (top, bot) = if gunner { (st.eye[1] - 0.26, 0.0) } else { (st.eye[1] - 0.26, st.eye[1] - 0.76) };
            let pz = if gunner { st.eye[2] - 0.62 - 0.08 } else { pz };
            if !gunner {
                b.add(
                    slab3(
                        &[[pz, bot, 0.62], [pz, top, 0.62], [pz + 0.06, top, 0.62], [pz + 0.06, bot, 0.62]],
                        |zz, yy, w| [w, yy, zz],
                    ),
                    &panel,
                );
                // the pilot's fixed sight on the glare shield (fig. 1-3 item 2: a reflex sight on its mount)
                b.add(
                    slab3(
                        &[
                            [pz - 0.02, top + 0.02, 0.08],
                            [pz + 0.08, top + 0.02, 0.08],
                            [pz + 0.07, top + 0.13, 0.07],
                            [pz, top + 0.13, 0.07],
                        ],
                        |zz, yy, w| [w, yy, zz],
                    ),
                    &black,
                );
            }
            b.add(
                slab3(
                    &[
                        [pz - 0.06, top + 0.03, 0.56],
                        [pz + 0.12, top + 0.01, 0.56],
                        [pz + 0.12, top - 0.02, 0.56],
                        [pz - 0.06, top, 0.56],
                    ],
                    |zz, yy, w| [w, yy, zz],
                ),
                &panel,
            );
            b.add(
                round_tube(
                    &[[0.0, sy - 0.05, sz - 0.42], [0.0, sy + 0.18, sz - 0.48], [0.0, sy + 0.30, sz - 0.52]],
                    0.018,
                    4,
                    6,
                ),
                &black,
            );
        }
        b.flush(&mut md, near, "cockpit");
    }

    // ---- the gunner's panel from FO-7: its outline, the bezels and rectangles at their traced places (faces: the
    // cockpit pass's todo). The outline's top under the glare shield, 0.28 m under the eye, 0.62 m ahead of it.
    {
        let st = SEATS[0];
        let inch = 0.0254;
        let (left, top, pz) = (-0.17, st.eye[1] - 0.28, st.eye[2] - 0.62);
        let mut b = Bucket::new();
        b.add(
            slab3(
                &[
                    [left, top, 0.03],
                    [left + 13.0 * inch, top, 0.03],
                    [left + 13.0 * inch, top - 29.0 * inch, 0.03],
                    [left, top - 29.0 * inch, 0.03],
                ],
                |xx, yy, w| [xx, yy, pz - w / 2.0],
            ),
            &panel,
        );
        for (_, x, y, w, h) in GUNNER_PANEL {
            let (cx, cy) = (left + x * inch, top - y * inch);
            if h == 0.0 {
                let mut bz = cyl_x(w * inch / 2.0, 0.035, 16.0);
                bz.rotate_y(PI / 2.0);
                bz.translate(cx, cy, pz + 0.017);
                b.add(bz, &black);
                let mut face = cyl_x(w * inch / 2.0 * 0.86, 0.004, 16.0);
                face.rotate_y(PI / 2.0);
                face.translate(cx, cy, pz + 0.036);
                b.add(face, &dial_m);
            } else {
                let (x0, x1, y0, y1) = (cx, cx + w * inch, cy, cy - h * inch);
                b.add(
                    slab3(&[[x0, y0, 0.02], [x1, y0, 0.02], [x1, y1, 0.02], [x0, y1, 0.02]], |xx, yy, ww| {
                        [xx, yy, pz + 0.01 + ww / 2.0]
                    }),
                    &black,
                );
            }
        }
        b.flush(&mut md, near, "gunnerPanel");
    }

    // ---- the main rotor: the mast, the two-bladed semi-rigid hub (yoke, grips, pitch horns), the blades, the disc
    let mast = group(&mut md, near, "mast", 0.0, 0.0, 0.0);
    {
        let mut b = Bucket::new();
        let h = C::HUB_Y - C::MAST_FOOT;
        let mut sh = cyl_y(0.075, 0.09, h, 12.0, false);
        sh.translate(0.0, C::MAST_FOOT + h / 2.0, 0.0);
        b.add(sh, &metal);
        let mut sw = cyl_y(0.26, 0.26, 0.06, 16.0, false);
        sw.translate(0.0, C::MAST_FOOT + 0.25, 0.0);
        b.add(sw, &metal);
        b.flush(&mut md, mast, "mastParts");
    }
    let spin = group(&mut md, mast, "rotorHub", 0.0, C::HUB_Y, 0.0);
    {
        let mut b = Bucket::new();
        let mut yoke = cyl_x(0.11, 1.0, 10.0);
        yoke.scale(1.0, 0.7, 1.4);
        b.add(yoke, &metal);
        let mut cap = cyl_y(0.11, 0.07, C::HUB_TOP - C::HUB_Y, 10.0, false);
        cap.translate(0.0, (C::HUB_TOP - C::HUB_Y) / 2.0, 0.0);
        b.add(cap, &metal);
        for s in [1.0, -1.0] {
            let mut grip = cyl_x(0.075, 0.42, 10.0);
            grip.translate(s * 0.65, 0.0, 0.0);
            b.add(grip, &metal);
            b.add(
                round_tube(&[[s * 0.55, 0.0, 0.16], [s * 0.45, -0.22, 0.20], [s * 0.35, -0.42, 0.20]], 0.02, 4, 6),
                &metal,
            );
        }
        b.flush(&mut md, spin, "hubParts");
    }
    {
        let c = C::CHORD;
        for s in [1.0, -1.0] {
            let bl = slab3(
                &[[0.86, -0.25 * c, 0.10], [C::R, -0.25 * c, 0.06], [C::R, 0.75 * c, 0.02], [0.86, 0.75 * c, 0.03]],
                move |a, b, w| [s * a, w, -s * b],
            );
            k::mesh(&mut md, bl, &blade_m, spin, "blade");
        }
    }
    let disc = group(&mut md, mast, "rotorDisc", 0.0, C::HUB_Y, 0.0);
    let disc_m = b_mat(&mut md, 0x181a17, BOpts::disc(0.0));
    {
        let d = k::mesh(&mut md, ring_geo(0.8, C::R, 64), &disc_m, disc, "disc");
        md.scene.meshes.get_mut(&d).unwrap().render_order = 2.0;
        md.graph[disc].scale.y = 0.02;
    }
    let main = Rotor { spin, disc, disc_m, psi: 0.6 };

    // ---- the tail rotor (on the fin's right, its axis along x) and the 90 degree gearbox
    {
        let mut b = Bucket::new();
        b.add(sph_g(1.0, 0.16, C::TR_HUB[1], C::TR_HUB[2] - 0.02, 0.16, 0.15, 0.24, 12.0, 8.0), &green_f);
        let mut sh = cyl_x(0.05, C::TR_HUB[0] - 0.2, 8.0);
        sh.translate(0.2 + (C::TR_HUB[0] - 0.2) / 2.0, C::TR_HUB[1], C::TR_HUB[2]);
        b.add(sh, &metal);
        b.flush(&mut md, near, "trGearbox");
    }
    let tr_spin = group(&mut md, near, "tailRotorHub", C::TR_HUB[0], C::TR_HUB[1], C::TR_HUB[2]);
    {
        let c = C::TR_CHORD;
        for s in [1.0, -1.0] {
            let bl = slab3(
                &[
                    [0.16, -0.25 * c, 0.05],
                    [C::TR_R, -0.25 * c, 0.03],
                    [C::TR_R, 0.75 * c, 0.01],
                    [0.16, 0.75 * c, 0.015],
                ],
                move |a, b, w| [w, s * a, -s * b],
            );
            k::mesh(&mut md, bl, &blade_m, tr_spin, "tailRotorBlade");
        }
        let mut hub = cyl_x(0.08, 0.14, 10.0);
        hub.translate(0.0, 0.0, 0.0);
        k::mesh(&mut md, hub, &metal, tr_spin, "tailRotorHubParts");
    }
    let tr_disc = group(&mut md, near, "tailRotorDisc", C::TR_HUB[0], C::TR_HUB[1], C::TR_HUB[2]);
    let tr_disc_m = b_mat(&mut md, 0x181a17, BOpts::disc(0.0));
    {
        let d = k::mesh(&mut md, ring_geo(0.15, C::TR_R, 40), &tr_disc_m, tr_disc, "trDisc");
        md.scene.meshes.get_mut(&d).unwrap().render_order = 2.0;
        rot(&mut md, tr_disc, |e| e.z = -PI / 2.0);
        md.graph[tr_disc].scale.y = 0.01;
    }
    let tail = Rotor { spin: tr_spin, disc: tr_disc, disc_m: tr_disc_m, psi: 0.0 };

    // ---- lights: the anti-collision beacon on the doghouse, the position lights at the wing tips (red left)
    let beacon_off = m_mat(&mut md, 0x3a1210, &role("lamp"));
    let beacon_on = b_mat(&mut md, 0xff3a24, BOpts::default());
    let beacon = k::mesh(&mut md, sph_g(0.06, 0.0, 1.30, 1.2, 1.0, 0.8, 1.0, 8.0, 6.0), &beacon_off, near, "beacon");
    {
        let red = m_mat(&mut md, 0x8a1a14, &role("lamp"));
        let grn = m_mat(&mut md, 0x1a6a2a, &role("lamp"));
        let tx = C::WING_SPAN / 2.0 - 0.07;
        k::mesh(&mut md, sph_g(0.035, tx, C::WING_Y - 0.02, -0.58, 1.0, 1.0, 1.0, 6.0, 4.0), &grn, near, "navRight");
        k::mesh(&mut md, sph_g(0.035, -tx, C::WING_Y - 0.02, -0.58, 1.0, 1.0, 1.0, 6.0, 4.0), &red, near, "navLeft");
    }

    // ---- markings (1980 USMC): MARINES on the boom, the national insignia under the pilot's canopy, the BuNo
    let canvases = vec![
        canvas("ah1tMarines", 512, 96, "MARINES, black stencil"),
        canvas("ah1tInsig", 256, 128, "the national insignia, subdued (meshkit.js drawStarBar lowvis)"),
        canvas("ah1tBuno", 256, 48, "BuNo 160111"),
    ];
    for s in [1.0, -1.0] {
        // the plane clears the skin over its whole length (the boom tapers aft)
        let x = |z: f64, y: f64, half: f64| m::max(side_x(&body, z - half, y), side_x(&body, z + half, y)) + 0.012;
        let d = decal(&mut md, "ah1tMarines", 1.55, 0.29);
        name_decal(&mut md, d);
        side_decal(&mut md, near, d, s, s * x(3.9, -0.58, 0.78), -0.58, 3.9, 0.0);
        let d = decal(&mut md, "ah1tInsig", 0.62, 0.31);
        name_decal(&mut md, d);
        side_decal(&mut md, near, d, s, s * x(-1.25, -0.40, 0.31), -0.40, -1.25, 0.0);
        let d = decal(&mut md, "ah1tBuno", 0.55, 0.10);
        name_decal(&mut md, d);
        side_decal(&mut md, near, d, s, s * x(6.55, -0.30, 0.28), -0.30, 6.55, 0.0);
    }

    // ---- the far level: the fuselage, doghouse, fin and wings, coarse, one draw
    {
        let zc = stops(&[[C::NOSE_Z, -3.0, 0.15], [-3.0, BODY_END, 0.35]], &[]);
        let bc = Loft::new(&body_rows(&tr, &zc), Axis::Body);
        let p12 = phis(12);
        let mut parts = vec![
            loft_geo(&bc, &zc, &p12, None, 0.0),
            loft_geo(&dog, &zd, &p12, None, 0.0),
            loft_geo(&fin, &ys, &p12, None, 0.0),
        ];
        for side in [1.0, -1.0] {
            let wl = Loft::new(
                &wing_rows(&wing_s, C::WING_ROOT, C::WING_TIP, [0.10, 0.06]),
                Axis::Wing { y: C::WING_Y, side },
            );
            parts.push(loft_geo(&wl, &wing_s, &phis(8), None, 0.0));
        }
        k::mesh(&mut md, crate::rotarykit::merge(&mut parts), &green_f, far, "farBody");
    }
    let mut lods = Vec::new();
    for ob in md.graph.subtree(near) {
        if md.scene.meshes.contains_key(&ob) {
            lods.extend(lod::detail(&mut md, ob, C::FAR_AT, 0.0));
        }
    }
    lods.push(lod::create_lod(&mut md, g, &[(near, Some(C::FAR_AT)), (far, None)]));

    let mut a = Ah1t { model: md, main, tail, turret, gun, near, far, lods, canvases, beacon, beacon_on, beacon_off };
    a.animate(&Ah1tLook::default(), 0.0, 0.0);
    a
}

/// Names a decal (the kit leaves them unnamed) so that a measurement can leave it out.
pub fn name_decal(md: &mut Model, d: ObjId) {
    md.graph[d].name = "decal".into();
}

/// The fuselage's half width at (z, y) on its right side (where a decal sits).
pub fn side_x<S: Surface>(body: &S, z: f64, y: f64) -> f64 {
    let (mut a, mut b) = (0.0, PI);
    for _ in 0..40 {
        let mid = (a + b) / 2.0;
        if body.at(z, mid)[1] > y {
            a = mid;
        } else {
            b = mid;
        }
    }
    body.at(z, (a + b) / 2.0)[0]
}

/// A tube along a Catmull-Rom curve through `pts` with `radial` sides (meshkit's `tube` has four).
pub fn round_tube(pts: &[[f64; 3]], r: f64, seg: usize, radial: usize) -> BufferGeometry {
    use ngc_geo::curves::{CatmullRomCurve3, CurveType};
    let c = CatmullRomCurve3::new(
        pts.iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect(),
        false,
        CurveType::Centripetal,
        0.5,
    );
    ngc_geo::extrude::tube_geometry(&c, seg, r, radial, false)
}

impl Ah1t {
    /// Poses the rotors, the turret and the lights.
    pub fn animate(&mut self, s: &Ah1tLook, dt: f64, time: f64) {
        let md = &mut self.model;
        let nr = s.nr.unwrap_or(0.0);
        self.main.psi = (self.main.psi + nr * C::OMEGA * dt) % TAU;
        let psi = self.main.psi;
        rot(md, self.main.spin, |e| e.y = psi);
        self.tail.psi = (self.tail.psi + nr * C::TR_OMEGA * dt) % TAU;
        let tpsi = self.tail.psi;
        rot(md, self.tail.spin, |e| e.x = tpsi);
        let dk = smooth(nr, 0.35, 0.9);
        for r in [&self.main, &self.tail] {
            lod::set_base(md, &r.disc_m, |mm| mm.opacity = 0.15 * dk);
            md.graph[r.disc].visible = dk > 0.01;
        }
        let (az, el) = s.turret.unwrap_or((0.0, 0.0));
        rot(md, self.turret, |e| e.y = az.clamp(-110f64.to_radians(), 110f64.to_radians()));
        rot(md, self.gun, |e| e.x = el.clamp(-50f64.to_radians(), 18f64.to_radians()));
        let fl = (s.run || nr > 0.05) && (time % 1.1) < 0.1;
        md.scene.meshes.get_mut(&self.beacon).unwrap().material =
            if fl { self.beacon_on.clone() } else { self.beacon_off.clone() };
    }

    /// The canvas textures the decals name, in creation order.
    pub fn canvas_names(&self) -> Vec<String> {
        self.canvases.iter().map(|c| c.key.clone()).collect()
    }

    /// The named decal drawn (native: no JS source). `None` for a name the AH-1T has not.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        let cv = self.canvases.iter().find(|c| c.key == name)?;
        let (w, h) = (cv.width as f64, cv.height as f64);
        let mut x = Ctx2d::with_measure(cv.width, cv.height, measure.clone());
        x.clear_rect(0.0, 0.0, w, h);
        let text = |x: &mut Ctx2d, t: &str, px: f64| {
            x.set_font(&format!("bold {px}px \"Arial Narrow\", Arial, sans-serif"));
            x.set_text_align("center");
            x.set_text_baseline("middle");
            x.set_fill_style("#121410");
            x.fill_text(t, w / 2.0, h / 2.0 + 2.0);
        };
        match name {
            "ah1tMarines" => text(&mut x, "MARINES", 80.0),
            "ah1tBuno" => text(&mut x, "160111", 40.0),
            "ah1tInsig" => k::draw_star_bar(&mut x, w, h, true),
            _ => return None,
        }
        Some(x.into_tape())
    }

    /// The crew stations' eye points in the model frame (gunner, pilot).
    pub fn eyes(&self) -> [Vector3; 2] {
        SEATS.map(|s| Vector3::new(s.eye[0], s.eye[1], s.eye[2]))
    }
}
