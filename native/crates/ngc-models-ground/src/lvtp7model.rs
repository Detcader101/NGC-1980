//! The LVTP-7 (Landing Vehicle, Tracked, Personnel, Model 7) of the US Marine Corps, 1980: **a native unit with no JS
//! source**. Built to the US Army Ballistic Research Laboratory's target description of the vehicle (ARBRL-TR-02083,
//! June 1978, approved for public release: public domain): the hull is lofted from the report's left side, top and
//! front views ([`crate::lvtp7trace`], traced by tools/blueprint/lvtp7/), and every part with a solid in the report's
//! solid table (Appendix B, coordinates in mm) is placed by that solid's numbers ([`lv`]).
//!
//! Parts: the aluminium hull (an upper loft over the tracks and a lower loft between them), the bow plate's headlight
//! wells, the M85 cupola-turret on the right with its .50 and the stub on its roof, the driver's and the troop
//! commander's cupolas on the left, the two cargo hatch leaves, the stern ramp (hinged at its foot) with its troop door,
//! the two water-jet outlets, the running gear (front sprocket, rear idler, six road wheels a side, the right side's
//! staggered 108 mm aft as the solid table has them) on tankmodel.rs's kit. The crew's and the troops' seats are data:
//! [`seats`].
//!
//! Frame: x right, y up from the ground, z aft (nose -z): z = -x_BRL / 1000 - 2.7, x = -y_BRL / 1000,
//! y = z_BRL / 1000 (the BRL frame: x forward from the sprocket centre, y left, z up from the ground, mm).
//! Levels: `Model::lods` holds the near level (everything) and a far level from 250 m (the hull, turret and tracks in a
//! few hundred triangles); the program draws the near level.

use crate::armorloft::{lathe_full, loft_geo, merge_indexed, p, paint_verts, pc, rbox, tube};
use crate::lvtp7trace as trace;
use crate::modelkit::CanvasTex;
use crate::rot;
use crate::tankmodel::{
    BeltCircle, GearDef, GearMats, RunningGear, belt_path, build_running_gear, cyl_y, decal, lm, mat, placed, tr,
    weathered,
};
use ngc_core::jsmath as m;
use ngc_core::three::{ObjId, Order, Vector3};
use ngc_geo::gamemats::{Opts, Rk};
use ngc_geo::loftkit::{Sampler, StationParams, sampler, station_list};
use ngc_geo::{BufferGeometry, Model};
use std::f64::consts::PI;

/// The vehicle's numbers, from ARBRL-TR-02083's solid table (the solid numbers in each comment) and its traced views.
pub mod lv {
    /// z = -x_BRL / 1000 - Z_OFF (z 0 near mid-length: the sprocket centre is at z -2.7)
    pub const Z_OFF: f64 = 2.7;
    /// A BRL point (mm) in the model frame (m).
    pub const fn brl(x: f64, y: f64, z: f64) -> [f64; 3] {
        [-y / 1000.0, z / 1000.0, -x / 1000.0 - Z_OFF]
    }
    /// sprocket centre (784-791: x 0, z 673.10; pitch-line r 239.71)
    pub const SPROCKET: (f64, f64, f64) = (-Z_OFF, 0.67310, 0.23971);
    /// idler centre (792-798: x -5535.95, z 584.20, r 254.00)
    pub const IDLER: (f64, f64, f64) = (5.53595 - Z_OFF, 0.58420, 0.25400);
    /// left road wheels' x (802-857, mm), z 400.26, tyre r 329.43
    pub const WHEELS_L_MM: [f64; 6] = [-710.36, -1472.36, -2234.37, -3047.17, -3859.97, -4647.38];
    /// the right road wheels sit 107.78 mm aft of the left (750 -2342.14, 756 -3154.95, 765 -3967.75, 776 -4755.15)
    pub const RIGHT_STAGGER: f64 = 0.10778;
    pub const WHEEL_R: f64 = 0.32943;
    pub const WHEEL_Y: f64 = 0.40026;
    /// the track: its centre line x (the wheel discs 1165-1403 mm out, the front view's track edge 1.598 m), width 21 in,
    /// thickness from the wheel's foot to the ground (400.26 - 329.43 mm)
    pub const TRACK_X: f64 = 1.331;
    pub const TRACK_W: f64 = 0.533;
    pub const TRACK_T: f64 = 0.0708;
    /// track pitch: 6 in (not in the report: LVT7 track shoes, a published figure; see the findings)
    pub const PITCH: f64 = 0.1524;
    /// the sponsons' underside over the tracks and the belly between them (fig. 6 and fig. 8)
    pub const SPONSON_Y: f64 = 0.96;
    pub const BELLY_Y: f64 = 0.41;
    pub const BELLY_HW: f64 = 1.06;
    /// the hull's widest line (fig. 8: the roof edge rounds in over its last 0.1 m: the upper half's exponent 12)
    pub const YM: f64 = 1.9;
    /// turret ring centre (504: -1269.28, -1054.10, 2426.05; r 526.26), cupola (506: r 599.76 -> 534.93 from 2572.48)
    pub const TURRET: [f64; 3] = brl(-1269.28, -1054.10, 2426.05);
    pub const TURRET_RING_R: f64 = 0.52626;
    /// the .50's barrel (511: from -647.02, -867.16, 2762.51) and receiver (510 BOX from -1189.03, -985.78, 2585.68);
    /// the muzzle where fig. 7 ends it
    pub const MG_BARREL: [f64; 3] = brl(-647.02, -867.16, 2762.51);
    pub const MG_MUZZLE_Z: f64 = -2.56;
    /// the driver's hatch (523: 127.00, 930.28, 2489.73; r 404.62 -> 347.73)
    pub const DRIVER_HATCH: [f64; 3] = brl(127.0, 930.28, 2489.73);
    /// the troop commander's hatch (518: -959.12, 1135.08, 2463.99; r 404.62 -> 347.73)
    pub const CMDR_HATCH: [f64; 3] = brl(-959.12, 1135.08, 2463.99);
    pub const HATCH_R: f64 = 0.40462;
    /// the ramp: hinge at its foot and its top edge (fig. 6's stern line: z 3.25 y 0.50 -> z 3.55 y 2.32), width and
    /// the troop door (fig. 8 rear: 2.10 m; the door 0.80 x 1.39 m, its centre 0.47 m to the left)
    pub const RAMP_HINGE: [f64; 3] = [0.0, 0.50, 3.25];
    pub const RAMP_TOP: [f64; 2] = [2.32, 3.55];
    pub const RAMP_W: f64 = 2.10;
    pub const DOOR: [f64; 4] = [-0.474, 0.79, 0.80, 1.39];
    /// the water-jet outlets (fig. 8 rear: centres 1.40 m out, 1.32 m up, nozzle r 0.17 m)
    pub const JET: [f64; 3] = [1.40, 1.32, 3.30];
    pub const JET_R: f64 = 0.17;
    /// the headlight wells on the bow plate (fig. 8 front: 0.57 m out, 1.94 m up, r 0.21 m)
    pub const LAMP: [f64; 3] = [0.57, 1.94, -4.43];
    pub const LAMP_R: f64 = 0.21;
    /// the cargo hatch leaves (fig. 7: z -0.34 .. 2.74, 0.12 .. 0.84 m out)
    pub const CARGO: [f64; 4] = [-0.34, 2.74, 0.12, 0.84];
    /// the bow tip and the stern (the traced extremes)
    pub const BOW: f64 = -4.44;
    pub const STERN: f64 = 3.555;
}

/// What a seat is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatKind {
    Driver,
    /// the troop commander's station behind the driver (the report's "troop commander"; often called the commander's)
    Commander,
    /// the vehicle commander, who is also the gunner, in the cupola-turret (the report's crew description)
    Gunner,
    Troop,
}

/// A seat in the model's frame: the hip point on the cushion, the eye, the facing (unit, horizontal), where it came
/// from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub kind: SeatKind,
    pub hip: [f64; 3],
    pub eye: [f64; 3],
    pub facing: [f64; 3],
    pub source: &'static str,
}

/// The 3 crew stations and the 25 troop seats. Troops: the report's 25 seated men (solids 254-503): each man's hips
/// (REC base on the cushion) and head (ELL1 centre; the eye 0.08 m ahead of it), facing as his legs point. Crew: the
/// hatches' centres (the report has no crew figures): the eye under the hatch at the vision blocks, the hip 0.80 m
/// under the eye (ANSUR sitting eye height), estimated and marked so.
pub fn seats() -> Vec<Seat> {
    let mut out = Vec::new();
    let fwd = [0.0, 0.0, -1.0];
    let crew = |kind, h: [f64; 3], eye_y: f64, source| Seat {
        kind,
        hip: [h[0], eye_y - 0.80, h[2] + 0.05],
        eye: [h[0], eye_y, h[2]],
        facing: fwd,
        source,
    };
    out.push(crew(SeatKind::Driver, lv::DRIVER_HATCH, 2.37, "hatch 523; eye at the periscopes, estimated"));
    out.push(crew(SeatKind::Commander, lv::CMDR_HATCH, 2.42, "hatch 518; eye at the vision blocks, estimated"));
    out.push(crew(SeatKind::Gunner, lv::TURRET, 2.66, "turret ring 504; eye at the sight, estimated"));
    // (x_BRL, y_BRL, hips z, head z, facing +y_BRL?) per man
    let mut men: Vec<(f64, f64, f64, f64, bool)> = vec![(-5634.7582, 812.8032, 1041.4041, 1763.9049, false)];
    let bench = [-5180.0964, -4725.5616, -4270.9760, -3816.3650, -3361.7032, -2907.2954, -2452.6337, -1997.9719];
    for &x in &bench {
        men.push((x, 812.8032, 1016.0040, 1738.5048, false));
    }
    for (i, &x) in bench.iter().enumerate() {
        let y = if i % 2 == 0 { -116.8405 } else { 116.8405 };
        men.push((x, y, 1050.5481, 1773.0489, y > 0.0));
    }
    for &x in &bench {
        men.push((x, -812.8032, 1016.0040, 1738.5048, true));
    }
    for (x, y, hz, head, plus_y) in men {
        let h = lv::brl(x, y, hz);
        let c = lv::brl(x, y, head);
        // +y_BRL is the model's -x
        let f = if plus_y { [-1.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0] };
        out.push(Seat {
            kind: SeatKind::Troop,
            hip: h,
            eye: [c[0] + f[0] * 0.08, c[1], c[2]],
            facing: f,
            source: "solids 254-503 (hips REC, head ELL1)",
        });
    }
    out
}

/// The animated state: the ramp 0 (up) .. 1 (on the ground), its door, the cargo leaves (left, right) 0 .. 1, the
/// cupola-turret's azimuth and the .50's elevation, the hatches, the tracks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lvtp7Look {
    pub ramp: f64,
    pub door: f64,
    pub cargo: [f64; 2],
    pub turret_az: f64,
    pub mg_el: f64,
    pub hatch_driver: f64,
    pub hatch_cmdr: f64,
    pub track_pos: [f64; 2],
}

/// The built LVTP-7.
#[derive(Clone, Debug)]
pub struct Lvtp7 {
    pub model: Model,
    pub near: ObjId,
    pub far: ObjId,
    pub hull: ObjId,
    pub gear: Vec<RunningGear>,
    pub turret: ObjId,
    pub mg_el: ObjId,
    pub ramp: ObjId,
    pub door: ObjId,
    pub cargo: [ObjId; 2],
    pub hatch_driver: ObjId,
    pub hatch_cmdr: ObjId,
    /// the interior (lvtp7interior.rs) and the turret basket in it
    pub interior: ObjId,
    pub basket: ObjId,
    pub canvases: Vec<CanvasTex>,
}

struct Lines {
    top: Sampler,
    bot: Sampler,
    hw: Sampler,
}

fn lines() -> Lines {
    let top: Vec<(f64, Option<f64>)> = trace::SIDE.iter().map(|&(z, t, _)| (z, t)).collect();
    let bot: Vec<(f64, Option<f64>)> = trace::SIDE.iter().map(|&(z, _, b)| (z, b)).collect();
    Lines { top: sampler(&top, 0.12, None), bot: sampler(&bot, 0.06, None), hw: sampler(&trace::TOP, 0.08, None) }
}

/// The hull roof: the traced top, bridged under the cupolas and the turret (z -3.25 .. -0.78) and held at the stern.
fn roof(l: &Lines, z: f64) -> f64 {
    let (a, b) = (-3.28, -0.76);
    if z > a && z < b {
        let (ya, yb) = (l.top.at(a).unwrap(), l.top.at(b).unwrap());
        return ya + (yb - ya) * (z - a) / (b - a);
    }
    m::min(2.50, l.top.at(m::min(z, 3.50)).unwrap())
}

/// The hull's half width: the top view's, bridged where the turret's ring overhangs the right side (z -2.1 .. -0.8).
fn hull_hw(l: &Lines, z: f64) -> f64 {
    let (a, b) = (-2.1, -0.8);
    if z > a && z < b {
        let (wa, wb) = (l.hw.at(a).unwrap(), l.hw.at(b).unwrap());
        return wa + (wb - wa) * (z - a) / (b - a);
    }
    l.hw.at(z).unwrap()
}

/// The upper hull's underside: the sponsons, the lower bow plate and the leaning stern.
fn under(l: &Lines, z: f64) -> f64 {
    m::max(lv::SPONSON_Y, l.bot.at(z).unwrap())
}

// ------------------------------------------------------------------------------------------------ the faceted hull
//
// The hull as it is built: welded aluminium plates meeting at sharp lines (figs. 6, 7 and 9 draw the plates' edges;
// the solid table builds them from ARB6 / ARB8 plates, FRUSIDE 1-38, FLUSIDE 1-38, MIDDECK 1-8 ...). Each station's
// section is a polygon: the flat roof, the sloped upper side plate of the bow section (from the roof's edge down and out
// to the knuckle), the vertical side over the track, the sponson's underside. The roof's edge and the knuckle are read
// from figs. 6 and 7 (the points below); aft of the bow section (z -0.46, the bulkhead line of fig. 7) the roof runs out
// to the sides with a small chamfer.

/// The faceted section's numbers (figs. 6 and 7 read at the calibration of the trace).
pub mod fv {
    /// the roof's half width over the bow section: the bow plate's top corners (fig. 7: 0.85 m), then the roof's edge
    /// (fig. 7: rows 265-275 right, 745-760 left: 0.89-0.94 m)
    pub const ROOF_EDGE: [(f64, f64); 3] = [(-4.41, 0.85), (-3.95, 0.92), (-1.81, 0.93)];
    /// the knuckle (the sloped plate's lower edge) over the bow section: fig. 6, the hatched plate's lower edge: 1.68 m
    /// at the bow plate's corner, 1.60 at z -3.95, 1.435 at z -2.82, 1.34 at z -1.73
    pub const KNUCKLE: [(f64, f64); 4] = [(-4.41, 1.68), (-3.95, 1.60), (-2.82, 1.435), (-1.73, 1.34)];
    /// the sloped plate ends on a diagonal (fig. 7: from the side at z -1.81 to the roof's edge at z -0.46): between
    /// them the section blends to the full-width roof
    pub const ZA: f64 = -1.81;
    pub const ZB: f64 = -0.46;
    /// the roof's edge chamfer aft of the bow section
    pub const CHAMFER: f64 = 0.05;
    /// the half width of the stern's ramp opening (the ramp 2.10 m wide, fig. 8 rear)
    pub const RAMP_HX: f64 = 1.06;
    /// the armour's thickness used for the inner skin (aluminium 5083: 1.25-1.75 in; 45 mm)
    pub const SKIN: f64 = 0.045;
}

fn lerp_pts(pts: &[(f64, f64)], z: f64) -> f64 {
    if z <= pts[0].0 {
        return pts[0].1;
    }
    for w in pts.windows(2) {
        if z <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * (z - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    pts[pts.len() - 1].1
}

/// One station of the faceted hull: roof `t`, the upper hull's underside `b`, the half width `w` (the vertical side),
/// the roof's half width `rw` and the knuckle `yk`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sec {
    pub t: f64,
    pub b: f64,
    pub w: f64,
    pub rw: f64,
    pub yk: f64,
}

fn sec_at(l: &Lines, z: f64) -> Sec {
    let t = roof(l, z);
    let b = m::min(t - 0.02, under(l, z));
    let w = hull_hw(l, z);
    let (rw, yk) = if z <= fv::ZA {
        (lerp_pts(&fv::ROOF_EDGE, z), lerp_pts(&fv::KNUCKLE, z))
    } else {
        let a = (lerp_pts(&fv::ROOF_EDGE, fv::ZA), lerp_pts(&fv::KNUCKLE, fv::ZA));
        let u = m::min(1.0, (z - fv::ZA) / (fv::ZB - fv::ZA));
        (a.0 + (w - fv::CHAMFER - a.0) * u, a.1 + (t - fv::CHAMFER - a.1) * u)
    };
    let rw = m::min(rw, w);
    let yk = m::max(b + 0.01, m::min(t - 0.01, yk));
    Sec { t, b, w, rw, yk }
}

/// The outer skin's right half, top centre round to bottom centre. Edges: 0 the roof over the cargo hatch, 1 the roof
/// outboard, 2 the sloped plate (or the chamfer), 3 the side, 4 the underside outboard, 5 the underside inboard (over
/// the lower hull, and the ramp's opening at the stern).
fn outer_poly(s: &Sec) -> Vec<[f64; 2]> {
    let c = m::min(lv::CARGO[3], s.rw);
    let xr = m::min(fv::RAMP_HX, s.w);
    subdivide(&[[0.0, s.t], [c, s.t], [s.rw, s.t], [s.w, s.yk], [s.w, s.b], [xr, s.b], [0.0, s.b]], &OUTER_DIV)
}

/// The outer section's edges subdivided (the roof and the sloped plate finely, for the hatches' round openings).
pub(crate) const OUTER_DIV: [usize; 6] = [8, 1, 6, 1, 1, 1];

/// A polyline with edge k split into n[k] equal parts.
pub(crate) fn subdivide(p: &[[f64; 2]], n: &[usize]) -> Vec<[f64; 2]> {
    let mut v = vec![p[0]];
    for (k, w) in p.windows(2).enumerate() {
        for i in 1..=n[k] {
            let u = i as f64 / n[k] as f64;
            v.push([w[0][0] + (w[1][0] - w[0][0]) * u, w[0][1] + (w[1][1] - w[0][1]) * u]);
        }
    }
    v
}

/// The kind (the unsplit edge's index) of each edge of a [`subdivide`]d polyline.
pub(crate) fn kinds(n: &[usize]) -> Vec<usize> {
    n.iter().enumerate().flat_map(|(k, &c)| std::iter::repeat_n(k, c)).collect()
}

/// The roof's openings under the driver's and the troop commander's cupolas (their inner wall r 0.28) and the turret
/// ring (r 0.526): a quad whose centre (x, z) is within reach is left out.
pub(crate) fn in_hatch(x: f64, z: f64) -> bool {
    let near = |c: [f64; 3], r: f64| m::hypot(&[x - c[0], z - c[2]]) < r;
    near(lv::DRIVER_HATCH, 0.30) || near(lv::CMDR_HATCH, 0.30) || near(lv::TURRET, 0.50)
}

/// Where the lower hull (the trough between the tracks) begins: the bow plate passes under the sponsons.
pub(crate) const LOWER_Z0: f64 = -3.47;
/// The ramp's opening in the stern reaches up to here (the ramp's top edge 2.32 m, fig. 6).
pub(crate) const RAMP_TOP_OPEN: f64 = 2.25;

/// The upper hull's stations: dense over the bow and the stern, on the facets' corners, the cargo hatch's ends and the
/// interior's ends.
pub(crate) fn upper_stations() -> Vec<f64> {
    let [cz0, cz1, _, _] = lv::CARGO;
    station_list(
        &[[lv::BOW, -3.2, 0.03], [-3.2, -2.2, 0.1], [-2.2, 3.1, 0.2], [3.1, lv::STERN, 0.02]],
        &[-3.95, -3.25, -2.82, fv::ZA, -1.0, fv::ZB, cz0 + 0.02, cz1 - 0.02, crate::lvtp7interior::iv::STERN_Z],
    )
}

/// The trough's right half (x >= 0): its side, a chamfer, its bottom; `closed` with the top line (for its front cap).
fn trough_poly(l: &Lines, z: f64, closed: bool) -> Vec<[f64; 2]> {
    let b = trough_bottom(l, z);
    let t = lv::SPONSON_Y + 0.08;
    let w = lv::BELLY_HW;
    let c = m::min(0.06, (t - b) / 2.0);
    let mut v = if closed { vec![[0.0, t]] } else { vec![] };
    v.extend([[w, t], [w, b + c], [w - c, b], [0.0, b]]);
    v
}

/// The trough's bottom (fig. 6's bottom line, between the belly and the sponsons' underside).
fn trough_bottom(l: &Lines, z: f64) -> f64 {
    m::max(lv::BELLY_Y, m::min(lv::SPONSON_Y - 0.01, l.bot.at(z).unwrap()))
}

/// The trough's stern cap: the sill under the ramp's hinge, up to the troop compartment's floor.
fn trough_cap_aft(l: &Lines) -> Vec<[f64; 2]> {
    let b = trough_bottom(l, lv::RAMP_HINGE[2]);
    let f = crate::lvtp7interior::iv::FLOOR;
    let w = lv::BELLY_HW;
    vec![[-w, b], [w, b], [w, f], [-w, f]]
}

/// The hull's lines for the interior's builder (the section at z, the trough's bottom).
pub(crate) struct HullLines(Lines);
impl HullLines {
    pub fn new() -> HullLines {
        HullLines(lines())
    }
    pub fn sec(&self, z: f64) -> Sec {
        sec_at(&self.0, z)
    }
    pub fn trough_bottom(&self, z: f64) -> f64 {
        trough_bottom(&self.0, z)
    }
    pub fn roof(&self, z: f64) -> f64 {
        roof(&self.0, z)
    }
}

/// A loft with one strip per polyline edge (every corner a crease; normals smoothed along z), mirrored to x < 0.
/// `sec(z)`: the right half's polyline (x >= 0), clockwise round the solid seen from behind (+z). `out`: facing away
/// from the solid (a skin) or into it (an inner skin). `keep(edge, x, y, z)` at a quad's centre drops quads (openings).
pub(crate) fn facet_loft(
    sec: &dyn Fn(f64) -> Vec<[f64; 2]>,
    kind: &[usize],
    zs: &[f64],
    out: bool,
    keep: &dyn Fn(usize, f64, f64, f64) -> bool,
) -> BufferGeometry {
    let polys: Vec<Vec<[f64; 2]>> = zs.iter().map(|&z| sec(z)).collect();
    let ne = polys[0].len() - 1;
    let (mut pos, mut nor, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
    let flip = if out { 1.0 } else { -1.0 };
    for s in [1.0, -1.0] {
        for e in 0..ne {
            let base = (pos.len() / 3) as u32;
            let pt = |i: usize, k: usize| -> [f64; 3] { [s * polys[i][e + k][0], polys[i][e + k][1], zs[i]] };
            // the edge's outward direction in the section, mirrored with the side
            let d2 = |i: usize| {
                let (a, b) = (polys[i][e], polys[i][e + 1]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let l = m::hypot(&[dx, dy]).max(1e-12);
                [s * -dy / l * flip, dx / l * flip]
            };
            // the quads' normals
            let mut qn = vec![[0.0f64; 3]; zs.len() - 1];
            for (i, q) in qn.iter_mut().enumerate() {
                let (a0, b0, a1) = (pt(i, 0), pt(i, 1), pt(i + 1, 0));
                let b1 = pt(i + 1, 1);
                // the diagonals' cross product: robust for a quad with one collapsed side
                let u = [b1[0] - a0[0], b1[1] - a0[1], b1[2] - a0[2]];
                let v = [a1[0] - b0[0], a1[1] - b0[1], a1[2] - b0[2]];
                let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                let l = m::hypot(&[n[0], n[1], n[2]]);
                let want = d2(i);
                if l < 1e-12 {
                    n = [want[0], want[1], 0.0];
                } else {
                    n = [n[0] / l, n[1] / l, n[2] / l];
                    if n[0] * want[0] + n[1] * want[1] < 0.0 {
                        n = [-n[0], -n[1], -n[2]];
                    }
                }
                *q = n;
            }
            let mut arc0 = 0.0;
            for i in 0..zs.len() {
                // the strip's u: the polyline's length up to the edge
                if e > 0 {
                    arc0 = (0..e)
                        .map(|k| m::hypot(&[polys[i][k + 1][0] - polys[i][k][0], polys[i][k + 1][1] - polys[i][k][1]]))
                        .sum();
                }
                let len = m::hypot(&[polys[i][e + 1][0] - polys[i][e][0], polys[i][e + 1][1] - polys[i][e][1]]);
                let mut n = [0.0; 3];
                for q in [i.wrapping_sub(1), i] {
                    if q < qn.len() {
                        for c in 0..3 {
                            n[c] += qn[q][c];
                        }
                    }
                }
                let l = m::hypot(&[n[0], n[1], n[2]]).max(1e-12);
                for k in 0..2 {
                    pos.extend(pt(i, k));
                    nor.extend([n[0] / l, n[1] / l, n[2] / l]);
                    uv.extend([arc0 + len * k as f64, zs[i]]);
                }
            }
            for i in 0..zs.len() - 1 {
                let (a0, b0, a1, b1) = (pt(i, 0), pt(i, 1), pt(i + 1, 0), pt(i + 1, 1));
                let c = [(a0[0] + b0[0] + a1[0] + b1[0]) / 4.0, (a0[1] + b0[1] + a1[1] + b1[1]) / 4.0];
                if !keep(kind[e], c[0], c[1], (zs[i] + zs[i + 1]) / 2.0) {
                    continue;
                }
                let (ia0, ib0, ia1, ib1) =
                    (base + 2 * i as u32, base + 2 * i as u32 + 1, base + 2 * i as u32 + 2, base + 2 * i as u32 + 3);
                // wind so the geometric normal agrees with qn
                let tri = |p: [f64; 3], q: [f64; 3], r: [f64; 3]| {
                    let (u, v) = ([q[0] - p[0], q[1] - p[1], q[2] - p[2]], [r[0] - p[0], r[1] - p[1], r[2] - p[2]]);
                    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
                };
                let g = tri(a0, b0, b1);
                let g2 = tri(a0, b1, a1);
                let gs = [g[0] + g2[0], g[1] + g2[1], g[2] + g2[2]];
                if gs[0] * qn[i][0] + gs[1] * qn[i][1] + gs[2] * qn[i][2] >= 0.0 {
                    idx.extend([ia0, ib0, ib1, ia0, ib1, ia1]);
                } else {
                    idx.extend([ia0, ib1, ib0, ia0, ia1, ib1]);
                }
            }
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", ngc_geo::BufferAttribute::from_f64(&pos, 3));
    g.set_attribute("normal", ngc_geo::BufferAttribute::from_f64(&nor, 3));
    g.set_attribute("uv", ngc_geo::BufferAttribute::from_f64(&uv, 2));
    g.set_index(idx);
    g
}

/// A flat polygon at `z` (its points (x, y), convex, in order), facing -z (`back`) or +z: a fan from its centroid.
pub(crate) fn flat_poly(pts: &[[f64; 2]], z: f64, back: bool) -> BufferGeometry {
    let n = pts.len();
    let (cx, cy) = (pts.iter().map(|p| p[0]).sum::<f64>() / n as f64, pts.iter().map(|p| p[1]).sum::<f64>() / n as f64);
    let nz = if back { -1.0 } else { 1.0 };
    let (mut pos, mut nor, mut uv, mut idx) = (vec![cx, cy, z], vec![0.0, 0.0, nz], vec![cx, cy], Vec::<u32>::new());
    for p in pts {
        pos.extend([p[0], p[1], z]);
        nor.extend([0.0, 0.0, nz]);
        uv.extend([p[0], p[1]]);
    }
    // signed area: counter-clockwise (x right, y up) faces +z
    let area: f64 = (0..n).map(|i| pts[i][0] * pts[(i + 1) % n][1] - pts[(i + 1) % n][0] * pts[i][1]).sum();
    for i in 0..n as u32 {
        let (a, b) = (1 + i, 1 + (i + 1) % n as u32);
        if (area > 0.0) != back {
            idx.extend([0, a, b]);
        } else {
            idx.extend([0, b, a]);
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", ngc_geo::BufferAttribute::from_f64(&pos, 3));
    g.set_attribute("normal", ngc_geo::BufferAttribute::from_f64(&nor, 3));
    g.set_attribute("uv", ngc_geo::BufferAttribute::from_f64(&uv, 2));
    g.set_index(idx);
    g
}

/// The whole section (both halves) from a right half that runs top centre to bottom centre.
pub(crate) fn full_poly(right: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut v: Vec<[f64; 2]> = right.to_vec();
    for p in right.iter().rev().skip(1).take(right.len() - 2) {
        v.push([-p[0], p[1]]);
    }
    v
}

fn hull_params(l: &Lines, z: f64) -> StationParams {
    let t = roof(l, z);
    let b = m::min(t - 0.02, under(l, z));
    let ym = m::max(b + 0.02, m::min(lv::YM, t - 0.12));
    StationParams { t, b, w: hull_hw(l, z), ym, n_t: 12.0, n_b: 40.0, ..Default::default() }
}

/// The belt's length round the sprocket, the wheels and the idler (tankmodel.rs's `belt_path`, as `update` lays it).
fn belt_len(wheels: &[f64]) -> f64 {
    let half = lv::TRACK_T * 0.8 / 2.0;
    let mut c = vec![BeltCircle { y: lv::SPROCKET.1, z: lv::SPROCKET.0, r: lv::SPROCKET.2 + half, sag: 0.0 }];
    c.push(BeltCircle { y: lv::IDLER.1, z: lv::IDLER.0, r: lv::IDLER.2 + half, sag: 0.0 });
    for &z in wheels.iter().rev() {
        c.push(BeltCircle { y: lv::WHEEL_Y, z, r: lv::WHEEL_R + half, sag: 0.0 });
    }
    belt_path(&c, 0.06).len
}

fn stencil(n: &mut usize, text: &str, w: u32, h: u32) -> CanvasTex {
    *n += 1;
    CanvasTex {
        key: format!("lvtp7.stencil{}:{text}", *n),
        width: w,
        height: h,
        recipe: format!("lvtp7model stencil: {text:?} (m113model's ApcStencil drawing)"),
        draw: crate::canvas::Draw::ApcStencil { text: text.into() },
    }
}

/// Build the LVTP-7 (`seed`: the MERDC pattern's, `dirt` 0..1, `bumper`: the vehicle number stencilled on the sides
/// and the bow: "D10" is the vehicle of the 1982 photograph, AAV Company, 3rd Tank Battalion, Twentynine Palms).
pub fn build_lvtp7(seed: f64, dirt: f64, bumper: &str) -> Lvtp7 {
    let l = lines();
    let mut md = Model::new();
    let root = md.root;
    md.graph[root].name = "LVTP7".into();
    let lod = md.add_group(root, "lod");
    let near = md.add_group(lod, "lodNear");
    let far = md.add_group(lod, "lodFar");
    let mut cv = Vec::new();
    let mut sn = 0usize;
    let paint_m = mat::paint(&mut md);
    let steel = mat::steel(&mut md);
    let bright = mat::bright(&mut md);
    let rubber = mat::rubber(&mut md);
    let glass = mat::glass(&mut md);
    let black = mat::black(&mut md);
    let red = mat::red(&mut md);
    let steel_p = lm(&mut md, Some(0x4c4a3c), &Opts::default(), Rk::Role("armor"));
    let track_steel = lm(&mut md, Some(0x34302a), &Opts::default(), Rk::Role("grimy"));
    let w = weathered(seed, None, dirt);
    let pv = |g: BufferGeometry| paint_verts(g, &w);
    let hull = md.add_group(near, "hull");
    let inner_paint = lm(&mut md, Some(0xc9c7ba), &Opts::default(), Rk::Role("paint"));

    // ---- the hull: the upper loft (sponsons to roof, bow to stern) and the lower one between the tracks
    let zs_u = upper_stations();
    let [cz0, cz1, _, _] = lv::CARGO;
    let upper = facet_loft(&|z| outer_poly(&sec_at(&l, z)), &kinds(&OUTER_DIV), &zs_u, true, &|e, x, y, z| {
        // the cargo hatch's opening (the leaves close it), the cupolas' and the turret's openings, the underside over the
        // lower hull (open into the troop compartment), the ramp's opening in the stern (aft of the inner skin's end the
        // trace's envelope is the ramp itself: the ramp closes it)
        let hatch = e == 0 && z > cz0 + 0.02 && z < cz1 - 0.02;
        let ramp = (e == 5 && z > LOWER_Z0 + 0.07 && y < RAMP_TOP_OPEN)
            || (e >= 3 && z > crate::lvtp7interior::iv::STERN_Z && x.abs() < fv::RAMP_HX - 1e-3);
        !(hatch || ramp || (e <= 2 && in_hatch(x, z)))
    });
    let bow_cap = flat_poly(&full_poly(&outer_poly(&sec_at(&l, zs_u[0]))), zs_u[0], true);
    // the lower hull between the tracks: an open-topped trough from where the bow plate passes under the sponsons to the
    // ramp's hinge; its front closed, its stern closed up to the troop compartment's floor (the ramp's sill)
    let zs_l = station_list(&[[LOWER_Z0, -2.6, 0.04], [-2.6, 3.0, 0.4], [3.0, lv::RAMP_HINGE[2], 0.03]], &[]);
    let lower = facet_loft(&|z| trough_poly(&l, z, false), &[0, 1, 2], &zs_l, true, &|_, _, _, _| true);
    let lower_caps = vec![
        flat_poly(&full_poly(&trough_poly(&l, LOWER_Z0, true)), LOWER_Z0, true),
        flat_poly(&trough_cap_aft(&l), lv::RAMP_HINGE[2], false),
    ];
    // the stern's last station: the ramp's top edge under the roof's end (the ramp is the rest)
    let st = sec_at(&l, lv::STERN);
    let sw = m::min(st.w, fv::RAMP_HX);
    let stern_cap = flat_poly(&[[-sw, RAMP_TOP_OPEN], [sw, RAMP_TOP_OPEN], [sw, st.t], [-sw, st.t]], lv::STERN, false);
    let mut parts = vec![pv(upper), pv(bow_cap), pv(stern_cap), pv(lower)];
    parts.extend(lower_caps.into_iter().map(pv));
    let mut rail = vec![];
    // rub strips along the sponsons' foot, the bow plate's lamp wells' rims, tow eyes
    for s in [-1.0, 1.0] {
        parts.push(pv(tr(rbox(0.03, 0.08, 6.3, 0.01), s * (hull_hw(&l, 0.0) + 0.005), lv::SPONSON_Y + 0.05, 0.0)));
        // the well: a rim proud of the plate round a dark disc (the recess drawn, not cut)
        let r = lv::LAMP_R;
        let mut rim = lathe_full(&[p(r - 0.035, 0.0), pc(r, 0.0), p(r, 0.03), p(r - 0.035, 0.03)], 20);
        rim.rotate_x(-PI / 2.0);
        rim.translate(s * lv::LAMP[0], lv::LAMP[1], lv::BOW + 0.005);
        parts.push(pv(rim));
        let mut well = cyl_y(r - 0.03, 0.01, 20.0, 0.0, 0.0, 0.0);
        well.rotate_x(PI / 2.0);
        well.translate(s * lv::LAMP[0], lv::LAMP[1], lv::BOW - 0.002);
        md.add_mesh(hull, "lampWell", well, &black);
        for k in [-1.0, 1.0] {
            let mut lamp = lathe_full(&[p(0.0, 0.0), pc(0.06, 0.0), p(0.06, 0.03), p(0.0, 0.035)], 14);
            lamp.rotate_x(-PI / 2.0);
            lamp.translate(s * lv::LAMP[0] + k * 0.08, lv::LAMP[1] - 0.04, lv::BOW - 0.004);
            md.add_mesh(hull, "headlight", lamp, &glass);
        }
        parts.push(pv(tr(rbox(0.16, 0.12, 0.10, 0.03), s * 0.95, 1.55, lv::BOW + 0.36)));
        // the bow rail along the bow plate's top edge, on three stanchions a side (the 1982 photograph)
        let (yr, zr) = (roof(&l, lv::BOW + 0.06) + 0.16, lv::BOW + 0.06);
        rail.push(tube([0.0, yr, zr], [s * 0.70, yr, zr], 0.022, 0.022, 8, false));
        rail.push(tube([s * 0.70, yr, zr], [s * 1.30, yr, zr + 0.62], 0.022, 0.022, 8, true));
        for (x, z) in [(0.25, zr), (0.70, zr), (1.30, zr + 0.62)] {
            rail.push(tube([s * x, yr - 0.17, z], [s * x, yr, z], 0.018, 0.018, 6, false));
        }
    }
    // (not in the 1978 drawing: kept out of the shell so the fit compares the body)
    md.add_mesh(hull, "bowRail", merge_indexed(rail), &steel_p);
    // the final drives' housings outboard of the sprockets (fig. 8 front: the hull's 1.65 m reaches down past the
    // tracks' 1.60 m at the sprocket)
    for s in [-1.0, 1.0] {
        let mut fd = lathe_full(&[p(0.0, 0.0), pc(0.21, 0.0), p(0.21, 0.10), pc(0.16, 0.14), p(0.0, 0.15)], 20);
        fd.rotate_z(-s * PI / 2.0);
        fd.translate(s * (lv::TRACK_X + lv::TRACK_W / 2.0 - 0.10), lv::SPROCKET.1, lv::SPROCKET.0);
        parts.push(pv(fd));
    }
    md.add_mesh(hull, "shell", merge_indexed(parts), &paint_m);
    for s in [-1.0, 1.0] {
        // on the stern corners' chamfer beside the ramp (fig. 7: the corners cut back from z 3.3)
        md.add_mesh(hull, "taillight", tr(rbox(0.10, 0.08, 0.04, 0.01), s * 1.25, 2.10, 3.33), &red);
    }

    // ---- the cupola-turret (M85 .50 in its mount) on the right
    let turret = md.add_group(hull, "turret");
    md.graph[turret].position = Vector3::new(lv::TURRET[0], roof(&l, lv::TURRET[2]) - 0.02, lv::TURRET[2]);
    md.add_mesh(
        turret,
        "",
        pv(lathe_full(
            &[
                p(0.50, 0.0),
                pc(0.600, 0.0),
                p(0.600, 0.10),
                pc(0.585, 0.14),
                p(0.535, 0.38),
                pc(0.50, 0.40),
                p(0.0, 0.41),
            ],
            36,
        )),
        &paint_m,
    );
    // its inside: the lining of the dome, seen by the vehicle commander (the turret's basket below it)
    md.add_mesh(
        turret,
        "turretLining",
        lathe_full(&[p(0.0, 0.385), pc(0.48, 0.37), p(0.555, 0.13), p(0.505, 0.0)], 36),
        &inner_paint,
    );
    {
        let vb: Vec<BufferGeometry> = (0..8)
            .map(|k| {
                let a = (k as f64 - 3.5) * 0.42 + PI;
                placed(
                    rbox(0.14, 0.07, 0.03, 0.008),
                    m::sin(a) * 0.57,
                    0.24,
                    -m::cos(a) * 0.57,
                    0.3,
                    -a,
                    0.0,
                    Order::YXZ,
                )
            })
            .collect();
        md.add_mesh(turret, "visionBlocks", merge_indexed(vb), &glass);
    }
    // the raised front of the cupola-turret (fig. 6: z -2.07 .. -1.52 to 2.93 m) and the stub on its roof (figs. 6-8:
    // z -1.68 .. -1.52, fig. 8 front x 1.11 .. 1.36, to 3.17 m): the commander's sight (solid 657: z -1.50 .. -1.66,
    // x 1.13 .. 1.38, y 2.83 .. 3.14; the region table calls it the periscope)
    md.add_mesh(turret, "", pv(tr(rbox(0.66, 0.38, 0.55, 0.03), 0.0, 0.29, -0.355)), &paint_m);
    md.add_mesh(turret, "stub", pv(tr(rbox(0.25, 0.27, 0.16, 0.015), 0.18, 0.585, -0.171)), &paint_m);
    let tpos = md.graph[turret].position;
    let inside = crate::lvtp7interior::build_interior(&mut md, hull, turret, tpos, &zs_u);
    let mg = md.add_group(turret, "mgMount");
    md.graph[mg].position = Vector3::new(lv::MG_BARREL[0] - lv::TURRET[0], 0.30, -0.38);
    let mg_el = md.add_group(mg, "mgEl");
    {
        let barrel_y = lv::MG_BARREL[1] - md.graph[turret].position.y - 0.30;
        let z0 = lv::MG_BARREL[2] - lv::TURRET[2] + 0.38;
        let z1 = lv::MG_MUZZLE_Z - lv::TURRET[2] + 0.38;
        let mut g = vec![tr(rbox(0.16, 0.16, 0.56, 0.02), 0.0, barrel_y - 0.02, z0 + 0.28)];
        g.push(tube([0.0, barrel_y, z0], [0.0, barrel_y, z1], 0.028, 0.028, 10, true));
        g.push(tube([0.0, barrel_y, z1 + 0.06], [0.0, barrel_y, z1], 0.036, 0.036, 10, true));
        md.add_mesh(mg_el, "m85", merge_indexed(g), &black);
    }

    // ---- the driver's and the troop commander's cupolas, their hatches (hinged at the rear)
    let cupola = |md: &mut Model, at: [f64; 3], top: f64, r: f64, name: &str| -> ObjId {
        let base = roof(&l, at[2]) - 0.02;
        let h = top - base;
        md.add_mesh(
            hull,
            name,
            pv(tr(
                lathe_full(
                    &[p(0.28, 0.0), pc(r, 0.0), p(r - 0.03, h * 0.5), pc(r - 0.07, h), p(0.28, h), p(0.28, 0.0)],
                    28,
                ),
                at[0],
                base,
                at[2],
            )),
            &paint_m,
        );
        let vb: Vec<BufferGeometry> = (0..6)
            .map(|k| {
                let a = (k as f64 - 2.5) * 0.5;
                placed(
                    rbox(0.12, 0.07, 0.03, 0.008),
                    at[0] + m::sin(a) * (r - 0.03),
                    base + h * 0.55,
                    at[2] - m::cos(a) * (r - 0.03),
                    0.2,
                    -a,
                    0.0,
                    Order::YXZ,
                )
            })
            .collect();
        md.add_mesh(hull, "", merge_indexed(vb), &glass);
        let hinge = md.add_group(hull, name);
        md.graph[hinge].position = Vector3::new(at[0], base + h - 0.03, at[2] + 0.28);
        md.add_mesh(
            hinge,
            "",
            pv(tr(
                lathe_full(&[p(0.0, 0.0), pc(0.29, 0.0), p(0.29, 0.025), p(0.2, 0.04), p(0.0, 0.045)], 24),
                0.0,
                0.0,
                -0.28,
            )),
            &paint_m,
        );
        hinge
    };
    // the driver's: fig. 6 z -3.24 .. -2.52 at its foot, 2.78 m; the troop commander's (fig. 8 front: nothing on the
    // left over 2.79 m but the housing: the cupola's lid at 2.78 m), and the housing ahead of it (fig. 6 z -2.58 .. -2.07 to 2.81 m, fig. 8 rear x -1.63 .. -0.86:
    // unidentified, modelled as a block)
    let hatch_driver = cupola(&mut md, lv::DRIVER_HATCH, 2.78, 0.37, "driverHatch");
    let hatch_cmdr = cupola(&mut md, lv::CMDR_HATCH, 2.77, 0.40, "cmdrHatch");
    let fy = roof(&l, -2.3) - 0.02;
    md.add_mesh(
        hull,
        "cmdrFwdHousing",
        pv(tr(rbox(0.40, 2.80 - fy, 0.51, 0.04), -1.05, (2.80 + fy) / 2.0, -2.325)),
        &paint_m,
    );

    // ---- cargo hatch leaves, hinged at their outer edges, and the beam between them
    let [cz0, cz1, cx0, cx1] = lv::CARGO;
    let cy = |l: &Lines| roof(l, (cz0 + cz1) / 2.0);
    md.add_mesh(
        hull,
        "",
        pv(tr(rbox(2.0 * cx0, 0.04, cz1 - cz0, 0.01), 0.0, cy(&l) + 0.01, (cz0 + cz1) / 2.0)),
        &paint_m,
    );
    let mut cargo = [hull; 2];
    for (i, s) in [-1.0f64, 1.0].iter().enumerate() {
        let g = md.add_group(hull, if *s < 0.0 { "cargoL" } else { "cargoR" });
        md.graph[g].position = Vector3::new(s * cx1, cy(&l) + 0.02, (cz0 + cz1) / 2.0);
        let mut leaf = vec![tr(rbox(cx1 - cx0, 0.035, cz1 - cz0 - 0.04, 0.01), -s * (cx1 - cx0) / 2.0, 0.0, 0.0)];
        for z in [-1.0, 0.0, 1.0] {
            leaf.push(tube([0.0, 0.0, z * 1.2 - 0.15], [0.0, 0.0, z * 1.2 + 0.15], 0.03, 0.03, 8, true));
        }
        md.add_mesh(g, "", pv(merge_indexed(leaf)), &paint_m);
        cargo[i] = g;
    }

    // ---- the ramp (hinged at its foot) and its troop door (hinged on its outboard edge)
    let ramp = md.add_group(hull, "ramp");
    md.graph[ramp].position = Vector3::new(lv::RAMP_HINGE[0], lv::RAMP_HINGE[1], lv::RAMP_HINGE[2]);
    let ramp_len = m::hypot(&[lv::RAMP_TOP[0] - lv::RAMP_HINGE[1], lv::RAMP_TOP[1] - lv::RAMP_HINGE[2]]);
    let [dx, dy0, dw, dh] = lv::DOOR;
    let door_at = |y: f64| (y - lv::RAMP_HINGE[1]) / (lv::RAMP_TOP[0] - lv::RAMP_HINGE[1]) * ramp_len;
    {
        let mut rp = vec![];
        // the ramp plate round the door opening: below, above, beside
        let (d0, d1) = (door_at(dy0), door_at(dy0 + dh));
        let (xl, xr) = (dx - dw / 2.0, dx + dw / 2.0);
        rp.push(tr(rbox(lv::RAMP_W, d0, 0.08, 0.02), 0.0, d0 / 2.0, -0.04));
        rp.push(tr(rbox(lv::RAMP_W, ramp_len - d1, 0.08, 0.02), 0.0, (ramp_len + d1) / 2.0, -0.04));
        let wl = xl + lv::RAMP_W / 2.0;
        rp.push(tr(rbox(wl, d1 - d0, 0.08, 0.01), -lv::RAMP_W / 2.0 + wl / 2.0, (d0 + d1) / 2.0, -0.04));
        let wr = lv::RAMP_W / 2.0 - xr;
        rp.push(tr(rbox(wr, d1 - d0, 0.08, 0.01), lv::RAMP_W / 2.0 - wr / 2.0, (d0 + d1) / 2.0, -0.04));
        for x in [-0.6, 0.6] {
            rp.push(tr(rbox(0.10, 0.14, 0.12, 0.02), x, 0.08, -0.08));
        }
        md.add_mesh(ramp, "", pv(merge_indexed(rp)), &paint_m);
        // the inner face (the troop compartment's paint) and its stiffeners: two ribs right of the door, one across the
        // top (estimated: the report models the ramp as plates only)
        let mut inner = vec![];
        let zi = -0.085;
        inner.push(tr(rbox(lv::RAMP_W - 0.04, d0 - 0.02, 0.01, 0.0), 0.0, d0 / 2.0, zi));
        inner.push(tr(rbox(lv::RAMP_W - 0.04, ramp_len - d1 - 0.02, 0.01, 0.0), 0.0, (ramp_len + d1) / 2.0, zi));
        inner.push(tr(rbox(wl - 0.02, d1 - d0, 0.01, 0.0), -lv::RAMP_W / 2.0 + wl / 2.0 + 0.01, (d0 + d1) / 2.0, zi));
        inner.push(tr(rbox(wr - 0.02, d1 - d0, 0.01, 0.0), lv::RAMP_W / 2.0 - wr / 2.0 - 0.01, (d0 + d1) / 2.0, zi));
        for x in [0.35, 0.75] {
            inner.push(tr(rbox(0.06, ramp_len - 0.20, 0.06, 0.01), x, ramp_len / 2.0, zi - 0.035));
        }
        inner.push(tr(rbox(lv::RAMP_W - 0.20, 0.06, 0.06, 0.01), 0.0, ramp_len - 0.12, zi - 0.035));
        md.add_mesh(ramp, "rampInner", merge_indexed(inner), &inner_paint);
    }
    let door = md.add_group(ramp, "rampDoor");
    md.graph[door].position = Vector3::new(dx - dw / 2.0, door_at(dy0), -0.04);
    {
        let (r, hh) = (dw / 2.0, door_at(dy0 + dh) - door_at(dy0));
        // a stadium: a rectangle with half-discs top and bottom
        let mut d = vec![tr(rbox(dw, hh - dw, 0.06, 0.01), r, hh / 2.0, 0.0)];
        for (y, a) in [(r, PI), (hh - r, 0.0)] {
            let mut c = ngc_geo::primitives::cylinder_geometry_with(ngc_geo::primitives::CylinderParams {
                radius_top: r,
                radius_bottom: r,
                height: 0.06,
                radial_segments: 20.0,
                theta_start: a - PI / 2.0,
                theta_length: PI,
                ..Default::default()
            });
            c.rotate_x(PI / 2.0);
            c.rotate_z(PI / 2.0);
            c.translate(r, y, 0.0);
            d.push(c);
        }
        d.push(tube([0.12, hh * 0.62, 0.05], [0.12, hh * 0.45, 0.05], 0.015, 0.015, 6, true));
        md.add_mesh(door, "", pv(merge_indexed(d)), &paint_m);
        // its inner face and handle
        let mut di = vec![tr(rbox(dw - 0.04, hh - dw, 0.008, 0.0), r, hh / 2.0, -0.034)];
        for (y, a) in [(r, PI), (hh - r, 0.0)] {
            let mut c = ngc_geo::primitives::cylinder_geometry_with(ngc_geo::primitives::CylinderParams {
                radius_top: r - 0.02,
                radius_bottom: r - 0.02,
                height: 0.008,
                radial_segments: 20.0,
                theta_start: a - PI / 2.0,
                theta_length: PI,
                ..Default::default()
            });
            c.rotate_x(PI / 2.0);
            c.rotate_z(PI / 2.0);
            c.translate(r, y, -0.034);
            di.push(c);
        }
        di.push(tube([0.12, hh * 0.62, -0.08], [0.12, hh * 0.45, -0.08], 0.015, 0.015, 6, true));
        md.add_mesh(door, "doorInner", merge_indexed(di), &inner_paint);
    }

    // ---- the water-jet outlets at the stern corners (nozzle, housing, deflector plate)
    for s in [-1.0, 1.0] {
        let [jx, jy, jz] = lv::JET;
        let mut ring = lathe_full(
            &[p(lv::JET_R, 0.0), pc(lv::JET_R + 0.05, 0.0), p(lv::JET_R + 0.05, 0.12), p(lv::JET_R, 0.12)],
            24,
        );
        ring.rotate_x(PI / 2.0);
        ring.translate(s * jx, jy, jz - 0.12);
        md.add_mesh(hull, "waterJet", pv(ring), &paint_m);
        let mut throat = cyl_y(lv::JET_R, 0.02, 20.0, 0.0, 0.0, 0.0);
        throat.rotate_x(PI / 2.0);
        throat.translate(s * jx, jy, jz - 0.1);
        md.add_mesh(hull, "", throat, &black);
        md.add_mesh(hull, "", pv(tr(rbox(0.50, 0.50, 0.30, 0.03), s * jx, jy, jz - 0.27)), &paint_m);
        md.add_mesh(
            hull,
            "jetDeflector",
            pv(tr(rbox(0.05, 0.55, 0.22, 0.01), s * (jx - 0.28), jy, jz - 0.08)),
            &steel_p,
        );
    }

    // ---- markings: the vehicle number on both sides and the bow
    for s in [-1.0, 1.0] {
        let st = stencil(&mut sn, bumper, 256, 96);
        let hw = l.hw.at(1.0).unwrap();
        decal(&mut md, &mut cv, hull, st, 0.6, 0.22, Vector3::new(s * (hw + 0.005), 1.70, 1.0), s * PI / 2.0, 0.0);
    }
    let st = stencil(&mut sn, bumper, 256, 96);
    decal(&mut md, &mut cv, hull, st, 0.5, 0.18, Vector3::new(0.0, 2.20, lv::BOW - 0.02), PI, 0.0);

    // ---- the running gear: front sprocket, rear idler, six road wheels, no return rollers
    let wheels_l: Vec<f64> = lv::WHEELS_L_MM.iter().map(|&x| -x / 1000.0 - lv::Z_OFF).collect();
    let gear_def = |s: f64| {
        let wz: Vec<f64> = wheels_l.iter().map(|&z| if s > 0.0 { z + lv::RIGHT_STAGGER } else { z }).collect();
        let links = m::round(belt_len(&wz) / lv::PITCH) as usize;
        GearDef {
            x: s * lv::TRACK_X,
            wheels: wz.iter().map(|&z| (z, lv::WHEEL_R)).collect(),
            hub_y0: lv::WHEEL_Y,
            arm_len: 0.40,
            arm_up: 0.12,
            arm_fwd: 1.0,
            housing_in: 0.12,
            rollers: vec![],
            idler: lv::IDLER,
            sprocket: (lv::SPROCKET.0, lv::SPROCKET.1, lv::SPROCKET.2, 12),
            front_is_sprocket: true,
            pitch: lv::PITCH,
            width: lv::TRACK_W,
            thick: lv::TRACK_T * 0.8,
            pads: true,
            links,
            shocks: vec![0, 5],
            disc_w: 0.11,
            disc_gap: 0.10,
        }
    };
    let gm = GearMats {
        steel_p: steel_p.clone(),
        steel: steel.clone(),
        rubber: rubber.clone(),
        track_steel: track_steel.clone(),
        bright: bright.clone(),
    };
    let gear: Vec<RunningGear> =
        [-1.0, 1.0].iter().map(|&s| build_running_gear(&mut md, hull, gear_def(s), &gm, s)).collect();

    // ---- the far level: the hull's two lofts coarse, the turret, the tracks as slabs
    {
        let zs = station_list(&[[lv::BOW, -3.2, 0.25], [-3.2, 3.1, 1.0], [3.1, lv::STERN, 0.15]], &[]);
        let (u, _) = loft_geo(|z| hull_params(&l, z), &zs, 12, true, None);
        let mut f = vec![u];
        f.push(tr(
            rbox(2.0 * lv::BELLY_HW, lv::SPONSON_Y - lv::BELLY_Y, 6.6, 0.05),
            0.0,
            (lv::SPONSON_Y + lv::BELLY_Y) / 2.0,
            0.0,
        ));
        f.push(tr(
            lathe_full(&[p(0.0, 0.0), pc(0.60, 0.0), p(0.535, 0.40), p(0.0, 0.46)], 10),
            lv::TURRET[0],
            roof(&l, lv::TURRET[2]),
            lv::TURRET[2],
        ));
        for c in [lv::DRIVER_HATCH, lv::CMDR_HATCH] {
            f.push(tr(
                lathe_full(&[p(0.0, 0.0), pc(0.46, 0.0), p(0.42, 0.32), p(0.0, 0.33)], 8),
                c[0],
                roof(&l, c[2]),
                c[2],
            ));
        }
        md.add_mesh(far, "farHull", pv(merge_indexed(f)), &paint_m);
        let mut t = vec![];
        for s in [-1.0, 1.0] {
            let z0 = lv::SPROCKET.0 - lv::SPROCKET.2;
            let z1 = lv::IDLER.0 + lv::IDLER.2;
            t.push(tr(rbox(lv::TRACK_W, 0.95, z1 - z0, 0.25), s * lv::TRACK_X, 0.475, (z0 + z1) / 2.0));
        }
        md.add_mesh(far, "farTracks", merge_indexed(t), &track_steel);
    }
    md.lods.push((lod, vec![(near, 0.0), (far, 250.0)]));
    md.graph[far].visible = false;

    let mut v = Lvtp7 {
        model: md,
        near,
        far,
        hull,
        gear,
        turret,
        mg_el,
        ramp,
        door,
        cargo,
        hatch_driver,
        hatch_cmdr,
        interior: inside.group,
        basket: inside.basket,
        canvases: cv,
    };
    v.animate(&Lvtp7Look::default());
    v
}

impl Lvtp7 {
    /// Pose the moving parts.
    pub fn animate(&mut self, s: &Lvtp7Look) {
        let md = &mut self.model;
        for i in 0..2 {
            self.gear[i].update(md, None, s.track_pos[i]);
        }
        rot(md, self.turret, |e| e.y = s.turret_az);
        rot(md, self.mg_el, |e| e.x = s.mg_el);
        let lean = m::atan2(lv::RAMP_TOP[1] - lv::RAMP_HINGE[2], lv::RAMP_TOP[0] - lv::RAMP_HINGE[1]);
        // up: leaning aft by `lean` (the stern face); down: the ramp's top on the ground behind the hinge
        let len = m::hypot(&[lv::RAMP_TOP[0] - lv::RAMP_HINGE[1], lv::RAMP_TOP[1] - lv::RAMP_HINGE[2]]);
        let down = PI / 2.0 + m::asin(lv::RAMP_HINGE[1] / len);
        rot(md, self.ramp, |e| e.x = lean + s.ramp * (down - lean));
        rot(md, self.door, |e| e.y = -s.door * 1.6);
        rot(md, self.cargo[0], |e| e.z = s.cargo[0] * 2.4);
        rot(md, self.cargo[1], |e| e.z = -s.cargo[1] * 2.4);
        rot(md, self.hatch_driver, |e| e.x = -s.hatch_driver * 1.7);
        rot(md, self.hatch_cmdr, |e| e.x = -s.hatch_cmdr * 1.7);
    }
}

/// The trace's overall figures (for the dimension table): length, the hull's width (the median over z 0 .. 3: the
/// turret's ring overhangs the right side, the stern's corners narrow), height over the turret's stub.
pub fn traced_extents() -> (f64, f64, f64) {
    let side: Vec<&(f64, Option<f64>, Option<f64>)> = trace::SIDE.iter().filter(|c| c.1.is_some()).collect();
    let len = side[side.len() - 1].0 - side[0].0;
    let mut mid: Vec<f64> = trace::TOP.iter().filter(|c| (0.0..=3.0).contains(&c.0)).filter_map(|c| c.1).collect();
    mid.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let hw = mid[mid.len() / 2];
    let h = side.iter().filter_map(|c| c.1).fold(0.0, f64::max);
    (len, 2.0 * hw, h)
}
