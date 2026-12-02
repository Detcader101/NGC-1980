//! The BTR-60PB, the Soviet Army's and the Soviet Naval Infantry's eight-wheeled amphibious armoured personnel carrier
//! of 1980: **a native unit with no JS source** (the game's opposing force has no carrier yet). Built to the US Army's
//! own drawings of it: USAREUR Pamphlet 30-60-1 Vol. IV (HQ US Army Europe, 1 March 1973, unclassified, no
//! distribution statement: public domain), the flank and top views of pages 102-103 traced into [`crate::btr60trace`]
//! (tools/blueprint/btr60/) and the data table of page 91 ([`bt`]); every figure that is not from those is marked
//! estimated, with what it was estimated from (docs/ngc1980/reference/btr-60pb/SOURCES.md).
//!
//! Parts: the welded hull as plates (a polygon section per station: the roof, the upper side plates leaning in, the
//! ledge along the knuckle, the lower plates, the chines and the belly; the bow's glacis and the driver's front plate
//! with the two windows and their visor covers; the engine deck with its grille, the silencers on the rear corners, the
//! water-jet's cover on the stern), the wheel arches cut into the lower plates, eight 13.00x18 wheels on the table's
//! axle spacing (the front four steer), the BRDM-2's conical turret with the 14.5 mm KPVT and the coaxial 7.62 mm PKT,
//! the two crew hatches in front of it and the two troop hatches behind it, three firing ports a side, the side
//! hatches, the handrails, the antenna, the headlights and the commander's searchlight, the folded breakwater, a
//! tactical number. Inside: an inner skin, a floor, the crew's three seats and two troop benches ([`seats`]: data).
//!
//! Frame: x right, y up from the ground, z aft (bow -z), z 0 at the middle of the wheelbase. Levels: `Model::lods`
//! holds the near level and a far level from 250 m (hull, turret, wheels in a few hundred triangles).

use crate::armorloft::{lathe_full, merge_indexed, p, paint_verts, pc, rbox, tube};
use crate::btr60trace as trace;
use crate::lvtp7model::{Seat, SeatKind, facet_loft, flat_poly, full_poly, kinds, subdivide};
use crate::modelkit::{self as mk, CanvasTex, WheelKey};
use crate::tankmodel::{cyl_y, decal, lm, mat, stencil, tr, vnoise};
use crate::{pos, rot};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, ObjId, Vector3};
use ngc_geo::gamemats::{Opts, Rk};
use ngc_geo::loftkit::{Sampler, sampler, station_list};
use ngc_geo::primitives::{CylinderParams, cylinder_geometry_with};
use ngc_geo::{BufferGeometry, Model, Side};
use std::f64::consts::PI;

/// The vehicle's numbers: the pamphlet's data table (page 91), the traced views (pages 102-103: the drawing's rows
/// named), or estimated (said so).
pub mod bt {
    /// The axles' z (wheelbase 1350 + 1525 + 1350 mm, page 91; z 0 at its middle)
    pub const AXLES: [f64; 4] = [-2.1125, -0.7625, 0.7625, 2.1125];
    /// Half the track (2370 mm, page 91)
    pub const TRACK_HALF: f64 = 1.185;
    /// The tyre (13.00x18, page 91): the drawn radius (192.6 px at 346.21 px/m; nominal 0.559) and section width
    pub const TYRE_R: f64 = 0.556;
    pub const TYRE_W: f64 = 0.33;
    /// The hub's height: the tyre's drawn radius (the drawing's ground is the tyres' foot)
    pub const HUB_Y: f64 = 0.556;
    /// The ledge along the knuckle: its top and the foot of its face (flank rows 786 and 806), how far in the upper
    /// plate starts from its edge (top view: the line 53 px inside the outline at 358.6 px/m)
    pub const LEDGE_TOP: f64 = 1.338;
    pub const LEDGE_BOT: f64 = 1.281;
    pub const LEDGE_IN: f64 = 0.148;
    /// The lower plates' foot (the chine: flank row 1000) and its half width (estimated: inside the tyres' inner faces,
    /// 1.185 - 0.165 = 1.02, with 2 cm to spare)
    pub const CHINE_Y: f64 = 0.72;
    pub const CHINE_HW: f64 = 1.0;
    /// The belly's half width (estimated from the front-left photograph DD-ST-85-01237)
    pub const BELLY_HW: f64 = 0.85;
    /// The knuckle's half width amidships (the top view's greatest width, scaled to the table's 2825 mm)
    pub const KNUCKLE_HW: f64 = 1.4125;
    /// The roof's edge (top view rows 277 / 870 amidships; narrowing over the bow: the front plate and the glacis)
    pub const ROOF_EDGE: [(f64, f64); 6] =
        [(-3.58, 0.54), (-3.29, 0.61), (-3.0, 0.67), (-2.72, 0.736), (-2.52, 0.78), (-2.29, 0.827)];
    /// The turret (the BRDM-2's): its centre (top view, px 1177), the roof ring and the cone's foot (the top view's outer
    /// circle, r 0.69), the cone's top (the inner circle, r 0.40), the top's height (the table's 2310 mm "w/turret":
    /// the drawing's 2.638 m and its cone 0.52 m tall disagree with it, see SOURCES.md)
    pub const TURRET_Z: f64 = -0.63;
    pub const TURRET_R0: f64 = 0.69;
    pub const TURRET_R1: f64 = 0.40;
    pub const TURRET_TOP: f64 = 2.31;
    /// The axis of the KPVT's bore (2130 mm, page 91); the barrel's muzzle (flank: px 530) and the PKT's (px 765)
    pub const BORE_Y: f64 = 2.13;
    pub const KPVT_MUZZLE_Z: f64 = -2.40;
    pub const PKT_MUZZLE_Z: f64 = -1.72;
    /// Elevation +30 / depression -5 deg, traverse 360 (page 91)
    pub const GUN_EL: (f64, f64) = (-5.0, 30.0);
    /// The crew's two semicircular hatches in front of the turret (top view: centre z -1.89, x -/+0.45, about
    /// 0.43 m across)
    pub const CREW_HATCH: [[f64; 3]; 2] = [[-0.45, 0.0, -1.89], [0.45, 0.0, -1.89]];
    pub const CREW_HATCH_R: f64 = 0.22;
    /// The two rectangular troop hatches behind the turret (top view): (x0, x1, z0, z1), the left one longer
    pub const TROOP_HATCH: [[f64; 4]; 2] = [[-0.76, -0.04, 0.698, 1.535], [0.04, 0.79, 0.133, 0.617]];
    /// The engine compartment from here aft (top view: the engine deck's front edge, px 1931)
    pub const ENGINE_Z: f64 = 1.586;
    /// The radiator grille on the engine deck (top view: the hatched panel)
    pub const GRILLE: [f64; 4] = [-0.76, 0.79, 1.616, 2.047];
    /// The firing ports: three a side on the upper side plates (flank px 740, 1195, 1650; FM 100-2-3: "three firing
    /// ports in each side"), their height
    pub const PORTS_Z: [f64; 3] = [-1.79, -0.48, 0.835];
    pub const PORT_Y: f64 = 1.64;
    /// The side hatch on each upper side plate (flank: the panel with two hinges, px 930-1135, rows 575-715)
    pub const SIDE_HATCH: [f64; 4] = [-1.243, -0.651, 1.54, 1.946];
    /// The silencers on the rear corners (flank: from (2.424, 1.875) down to (2.944, 1.329); top view rows 134-245)
    pub const SILENCER: [[f64; 2]; 2] = [[2.424, 1.875], [2.944, 1.329]];
    pub const SILENCER_X: f64 = 1.07;
    /// The driver's (left) and the commander's (right) windows in the upper glacis with their visor covers (top view:
    /// the two rounded panels at z -2.70 .. -2.36, x 0.14 .. 0.63; taken symmetric, 0.20 .. 0.60)
    pub const WINDOW_X: [f64; 2] = [0.20, 0.60];
    pub const WINDOW_Z: [f64; 2] = [-2.70, -2.36];
    /// The glacis' top edge meets the roof here (flank px 580, row 540): (z, y)
    pub const GLACIS_TOP: [f64; 2] = [-2.255, 2.049];
    /// The antenna's foot (flank px 652, top view left front) and its tip (flank row 65)
    pub const ANTENNA: [f64; 3] = [-0.70, 2.04, -2.05];
    pub const ANTENNA_TOP: f64 = 3.42;
    /// The commander's searchlight (flank px 580-630, rows 450-510; the cutaway's item 1 by his hatch)
    pub const SEARCHLIGHT: [f64; 3] = [0.62, 2.14, -2.21];
    /// The interior's floor (estimated: the belly 0.545 plus the floor's frames)
    pub const FLOOR_Y: f64 = 0.66;
    /// Combat weight 10.3 t (page 91)
    pub const MASS_KG: f64 = 10300.0;
}

/// The animated state: the front wheels' steer (rad, + = left), the wheels' roll (rad), the turret's azimuth, the guns'
/// elevation (rad, + = up), the hatches 0 (shut) .. 1 (open): the crew's (left, right), the troops' (left, right), the
/// visor covers 0 (up: the driver's and the commander's view) .. 1 (shut over the windows).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Btr60Look {
    pub steer: f64,
    pub roll: f64,
    pub turret_az: f64,
    pub gun_el: f64,
    pub crew_hatch: [f64; 2],
    pub troop_hatch: [f64; 2],
    pub visors_shut: f64,
}

/// The built BTR-60PB.
#[derive(Clone, Debug)]
pub struct Btr60 {
    pub model: Model,
    pub near: ObjId,
    pub far: ObjId,
    pub hull: ObjId,
    /// the wheels: [axle][left, right] (the group the wheel turns in; the front two axles' steer pivots are their parents)
    pub wheels: Vec<[ObjId; 2]>,
    pub steer: Vec<ObjId>,
    pub turret: ObjId,
    pub guns: ObjId,
    pub crew_hatches: [ObjId; 2],
    pub troop_hatches: [ObjId; 2],
    pub visors: ObjId,
    /// the visor covers' turn lying on the plate (shut)
    pub visor_rest: f64,
    pub interior: ObjId,
    pub canvases: Vec<CanvasTex>,
}

// ------------------------------------------------------------------------------------------------ the lines

struct Lines {
    top: Sampler,
    bot: Sampler,
    hw: Sampler,
}

fn lines() -> Lines {
    let top: Vec<(f64, Option<f64>)> = trace::SIDE.iter().map(|&(z, t, _)| (z, t)).collect();
    // the belly: the flank's lowest line, without the tyres (between the bow's and the stern's ends, a sample under
    // 0.50 m is a tyre's)
    let bot: Vec<(f64, Option<f64>)> =
        trace::SIDE.iter().map(|&(z, _, b)| (z, b.filter(|&v| !(z > -2.75 && z < 2.75 && v < 0.50)))).collect();
    Lines { top: sampler(&top, 0.04, None), bot: sampler(&bot, 0.04, None), hw: sampler(&trace::TOP, 0.04, None) }
}

/// The bow's tip and the stern (the flank's first and last columns).
pub const BOW: f64 = -3.7339;
pub const STERN: f64 = 3.2734;

/// The roof line: the flank's top; where the trace is masked (the handrail, the stowed bar, the searchlight, the guns
/// and the antenna stand over it, z -2.93 .. -1.14) the glacis' top edge rises straight to the roof's front corner
/// (flank px 580, row 540: [`bt::GLACIS_TOP`]), and the roof runs straight under the turret to z 0.25.
fn roof(l: &Lines, z: f64) -> f64 {
    let (a, b) = (-2.95, 0.25);
    let [gz, gy] = bt::GLACIS_TOP;
    if z > a && z < gz {
        let ya = l.top.at(a).unwrap();
        return ya + (gy - ya) * (z - a) / (gz - a);
    }
    if z >= gz && z < b {
        let yb = l.top.at(b).unwrap();
        return gy + (yb - gy) * (z - gz) / (b - gz);
    }
    l.top.at(z).unwrap()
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

/// One station's section, the right half from the roof's centre round to the belly's: the roof, the upper plate, the
/// ledge's top and face, the lower plate, the chine, the belly.
#[derive(Clone, Copy, Debug)]
pub struct Sec {
    pub top: f64,
    pub rw: f64,
    pub kw: f64,
    pub kyt: f64,
    pub kyb: f64,
    pub cw: f64,
    pub cy: f64,
    pub bw: f64,
    pub by: f64,
}

fn sec_at(l: &Lines, z: f64) -> Sec {
    let z = m::max(BOW, m::min(STERN, z));
    let top = roof(l, z);
    let by = m::min(l.bot.at(z).unwrap(), top - 0.04);
    let kw = l.hw.at(z).unwrap();
    // the ledge's height: level amidships, rising into the bow's tip (flank: the knuckle meets the tip near y 1.43)
    let ky =
        if z < -2.65 { bt::LEDGE_TOP + (1.43 - bt::LEDGE_TOP) * (-2.65 - z) / (-2.65 - BOW) } else { bt::LEDGE_TOP };
    let kyt = m::max(by + 0.02, m::min(ky, top - 0.02));
    let kyb = m::max(by + 0.01, m::min(kyt - (bt::LEDGE_TOP - bt::LEDGE_BOT), kyt - 0.005));
    let f = kw / bt::KNUCKLE_HW;
    let li = bt::LEDGE_IN * m::min(1.0, f);
    let rw = m::max(0.05, m::min(lerp_pts(&bt::ROOF_EDGE, z), kw - li - 0.02));
    let cy = by + (bt::CHINE_Y - 0.545) / (bt::LEDGE_BOT - 0.545) * (kyb - by);
    Sec { top, rw, kw, kyt, kyb, cw: bt::CHINE_HW * f, cy, bw: bt::BELLY_HW * f, by }
}

/// The section's polyline (right half), edges split for the openings: the roof 8, the upper plate 4, the lower plate 8.
pub(crate) const DIV: [usize; 7] = [8, 4, 1, 1, 8, 1, 2];

fn outer_poly(s: &Sec) -> Vec<[f64; 2]> {
    subdivide(
        &[
            [0.0, s.top],
            [s.rw, s.top],
            [s.kw - bt::LEDGE_IN * m::min(1.0, s.kw / bt::KNUCKLE_HW), s.kyt],
            [s.kw, s.kyt],
            [s.kw, s.kyb],
            [s.cw, s.cy],
            [s.bw, s.by],
            [0.0, s.by],
        ],
        &DIV,
    )
}

/// The inner skin (the plates 10-14 mm thick, page 91, and the frames: 4 cm in), down to the floor.
fn inner_poly(s: &Sec) -> Vec<[f64; 2]> {
    let o = outer_poly(s);
    let floor = m::max(bt::FLOOR_Y, s.by + 0.04);
    o.iter()
        .map(|q| {
            [
                m::max(0.0, q[0] - 0.04 * (q[0] / s.kw.max(0.1)).min(1.0) - 0.0),
                m::max(floor, m::min(q[1], s.top - 0.04)),
            ]
        })
        .collect()
}

/// Opening tests (x, y, z at a quad's centre).
fn in_turret_ring(x: f64, z: f64) -> bool {
    m::hypot(&[x, z - bt::TURRET_Z]) < bt::TURRET_R0 - 0.08
}
fn in_crew_hatch(x: f64, z: f64) -> bool {
    bt::CREW_HATCH.iter().any(|c| m::hypot(&[x - c[0], z - c[2]]) < bt::CREW_HATCH_R - 0.02)
}
fn in_troop_hatch(x: f64, z: f64) -> bool {
    bt::TROOP_HATCH.iter().any(|h| x > h[0] + 0.03 && x < h[1] - 0.03 && z > h[2] + 0.03 && z < h[3] - 0.03)
}
fn in_window(x: f64, z: f64) -> bool {
    let ax = x.abs();
    z > bt::WINDOW_Z[0] + 0.02
        && z < bt::WINDOW_Z[1] - 0.02
        && ax > bt::WINDOW_X[0] + 0.02
        && ax < bt::WINDOW_X[1] - 0.02
}
/// The wheel arches: the lower plates are cut round each tyre (its radius plus 7 cm).
fn in_arch(y: f64, z: f64) -> bool {
    bt::AXLES.iter().any(|&a| m::hypot(&[z - a, y - bt::HUB_Y]) < bt::TYRE_R + 0.07)
}
pub const ARCH_R: f64 = bt::TYRE_R + 0.07;
/// The arch's shell and inner wall reach 6 cm past the cut (a quad of the lower plate is cut by its centre: its corners
/// reach 5 cm further), showing as the arch's rim
pub const ARCH_SHELL_R: f64 = ARCH_R + 0.06;

/// The hull's stations: dense over the bow and the stern and round the arches.
fn stations() -> Vec<f64> {
    let mut extra = vec![bt::WINDOW_Z[0], bt::WINDOW_Z[1], bt::GLACIS_TOP[0], bt::ENGINE_Z];
    for a in bt::AXLES {
        extra.extend([a - ARCH_R, a + ARCH_R]);
    }
    station_list(&[[BOW, -2.5, 0.025], [-2.5, 2.3, 0.05], [2.3, STERN, 0.025]], &extra)
}

// ------------------------------------------------------------------------------------------------ paint

fn rx(mut g: BufferGeometry, a: f64) -> BufferGeometry {
    g.rotate_x(a);
    g
}

fn rz(mut g: BufferGeometry, a: f64) -> BufferGeometry {
    g.rotate_z(a);
    g
}

fn rgb(h: u32) -> Color {
    Color::from_hex(h as f64)
}

/// Soviet protective green of the period (estimated: the DoD photographs show a camouflaged vehicle; the green is the
/// standard finish), with mud low down, dust on the tops and the grime of use.
fn soviet_green(seed: f64, dirt: f64) -> impl Fn(Vector3, Vector3) -> Color {
    move |w: Vector3, n: Vector3| {
        let v = vnoise(w.x * 1.3 + seed, w.y * 1.3, w.z * 1.3) * 0.08;
        let c = rgb(0x4a5432).lerp(rgb(0x3c4628), 0.5 + v);
        let low = m::max(0.0, m::min(1.0, 1.0 - (w.y - 0.35) / 0.9)) * 0.7 * dirt;
        let top = m::max(0.0, n.y) * 0.25 * dirt;
        let spot = vnoise(w.x * 6.0, w.y * 6.0, w.z * 6.0) * 0.18;
        c.lerp(rgb(0x4a3f2e), m::min(0.8, low * (0.6 + spot))).lerp(rgb(0x9a8c6a), top + spot * 0.4)
    }
}

// ------------------------------------------------------------------------------------------------ the model

/// An arch's shell: the part of a cylinder (axis x, radius r) above y `y0` round the hub, from x `x0` to `x1`.
fn arch_shell(a: f64, x0: f64, x1: f64, y0: f64) -> BufferGeometry {
    let r = ARCH_SHELL_R;
    let phi0 = m::asin(m::max(-1.0, m::min(1.0, (y0 - bt::HUB_Y) / r)));
    let mut g = cylinder_geometry_with(CylinderParams {
        radius_top: r,
        radius_bottom: r,
        height: x1 - x0,
        radial_segments: 20.0,
        height_segments: 1.0,
        open_ended: true,
        theta_start: PI + phi0,
        theta_length: PI - 2.0 * phi0,
    });
    // the cylinder's axis is y and its theta 0 at +z: turn the axis onto x
    g.rotate_z(-PI / 2.0);
    g.translate((x0 + x1) / 2.0, bt::HUB_Y, a);
    g
}

/// The arch's inner wall at x: the circle's segment above y0, as a flat polygon in the y-z plane.
fn arch_wall(a: f64, x: f64, y0: f64) -> BufferGeometry {
    let r = ARCH_SHELL_R;
    let phi0 = m::asin(m::max(-1.0, m::min(1.0, (y0 - bt::HUB_Y) / r)));
    let n = 16;
    let mut pts = vec![];
    for i in 0..=n {
        let ph = phi0 + (PI - 2.0 * phi0) * i as f64 / n as f64;
        // (u, v) = (-dz, y): flat_poly's x becomes -z after the turn about y
        pts.push([-(r * m::cos(ph)), bt::HUB_Y + r * m::sin(ph)]);
    }
    let mut g = flat_poly(&pts, 0.0, false);
    g.rotate_y(PI / 2.0);
    g.translate(x, 0.0, a);
    g
}

/// Builds the BTR-60PB (`seed`: the paint's noise; `dirt` 0 .. 1; `number`: the tactical number on the sides).
pub fn build_btr60(seed: f64, dirt: f64, number: &str) -> Btr60 {
    let l = lines();
    let mut md = Model::new();
    let root = md.root;
    md.graph[root].name = "BTR60PB".into();
    let lod = md.add_group(root, "lod");
    let near = md.add_group(lod, "lodNear");
    let far = md.add_group(lod, "lodFar");
    let mut cv = Vec::new();
    let mut sn = 0usize;
    let paint_m = mat::paint(&mut md);
    let steel = mat::steel(&mut md);
    let rubber = mat::rubber(&mut md);
    let glass = mat::glass(&mut md);
    let black = mat::black(&mut md);
    let lamp = mat::lamp(&mut md);
    let rim_m = lm(&mut md, Some(0x434b2d), &Opts::default(), Rk::Role("paint"));
    let arch_m = lm(&mut md, Some(0x353b25), &Opts { side: Some(Side::Double), ..Opts::default() }, Rk::Role("grimy"));
    let inner_m = lm(&mut md, Some(0x9fa48c), &Opts { side: Some(Side::Double), ..Opts::default() }, Rk::Role("paint"));
    let seat_m = lm(&mut md, Some(0x3a3328), &Opts::default(), Rk::Role("fabric"));
    let w = soviet_green(seed, dirt);
    let pv = |g: BufferGeometry| paint_verts(g, &w);
    let hull = md.add_group(near, "hull");

    // ---- the hull: one loft of plates, bow to stern, with its openings; the bow's and the stern's faces
    let zs = stations();
    let kd = kinds(&DIV);
    let skin = facet_loft(&|z| outer_poly(&sec_at(&l, z)), &kd, &zs, true, &|e, x, y, z| {
        let roof_open = e == 0 && (in_turret_ring(x, z) || in_crew_hatch(x, z) || in_troop_hatch(x, z));
        let window = e == 0 && in_window(x, z);
        let arch = e == 4 && in_arch(y, z);
        !(roof_open || window || arch)
    });
    let bow_cap = flat_poly(&full_poly(&outer_poly(&sec_at(&l, BOW))), BOW, true);
    let stern_cap = flat_poly(&full_poly(&outer_poly(&sec_at(&l, STERN))), STERN, false);
    let mut parts = vec![pv(skin), pv(bow_cap), pv(stern_cap)];
    let mut dark = vec![];
    let mut arches = vec![];
    for &a in &bt::AXLES {
        for s in [-1.0, 1.0] {
            // out to the hull's narrowest knuckle over the arch (the stern's cut corners narrow it over the fourth)
            let kmin = (0..=8)
                .map(|k| sec_at(&l, a - ARCH_SHELL_R + 2.0 * ARCH_SHELL_R * k as f64 / 8.0).kw)
                .fold(bt::KNUCKLE_HW, f64::min);
            let mut g = arch_shell(a, bt::CHINE_HW - 0.02, kmin - 0.005, bt::CHINE_Y);
            let mut wall = arch_wall(a, bt::CHINE_HW - 0.02, bt::CHINE_Y);
            if s < 0.0 {
                g.scale(-1.0, 1.0, 1.0);
                wall.scale(-1.0, 1.0, 1.0);
            }
            arches.push(g);
            arches.push(wall);
        }
    }
    md.add_mesh(hull, "wheelArches", merge_indexed(arches), &arch_m);

    // the turret's ring plate on the roof
    let ry = roof(&l, bt::TURRET_Z);
    parts.push(pv(tr(
        lathe_full(
            &[
                p(bt::TURRET_R0 - 0.08, 0.0),
                pc(bt::TURRET_R0, 0.0),
                pc(bt::TURRET_R0, 0.03),
                p(bt::TURRET_R0 - 0.08, 0.03),
            ],
            40,
        ),
        0.0,
        ry - 0.005,
        bt::TURRET_Z,
    )));

    // the windows in the upper glacis: dark panes set 3 cm in, the visor covers hinged at their top edge (open: up)
    let [wz0, wz1] = bt::WINDOW_Z;
    let (wy0, wy1) = (roof(&l, wz0), roof(&l, wz1));
    let slope = m::atan2(wy1 - wy0, wz1 - wz0);
    let wlen = m::hypot(&[wy1 - wy0, wz1 - wz0]);
    let ww = bt::WINDOW_X[1] - bt::WINDOW_X[0];
    for s in [-1.0, 1.0] {
        let xc = s * (bt::WINDOW_X[0] + bt::WINDOW_X[1]) / 2.0;
        let mut pane = rbox(ww, 0.01, wlen, 0.003);
        pane.rotate_x(-slope);
        pane.translate(xc, (wy0 + wy1) / 2.0 - 0.03, (wz0 + wz1) / 2.0);
        md.add_mesh(hull, "window", pane, &glass);
    }
    let visors = md.add_group(hull, "visors");
    pos(&mut md, visors, 0.0, wy1 + 0.015, wz1);
    for s in [-1.0, 1.0] {
        let xc = s * (bt::WINDOW_X[0] + bt::WINDOW_X[1]) / 2.0;
        // laid along -z from the hinge; the group's turn lays it on the plate
        let cov = tr(rbox(ww + 0.06, 0.02, wlen + 0.05, 0.006), xc, 0.0, -(wlen + 0.05) / 2.0);
        md.add_mesh(visors, "visorCover", pv(cov), &paint_m);
    }

    // crew hatches (semicircular, hinged forward) and troop hatches (hinged on the outer edge), each a group at its hinge
    let mut crew_hatches = [ObjId(0); 2];
    for (i, c) in bt::CREW_HATCH.iter().enumerate() {
        let y = roof(&l, c[2]);
        let g = md.add_group(hull, "crewHatch");
        pos(&mut md, g, c[0], y + 0.005, c[2] - bt::CREW_HATCH_R);
        let mut lid = lathe_full(
            &[p(0.0, -0.01), pc(bt::CREW_HATCH_R + 0.02, -0.01), pc(bt::CREW_HATCH_R + 0.02, 0.02), p(0.0, 0.025)],
            20,
        );
        lid.translate(0.0, 0.0, bt::CREW_HATCH_R);
        md.add_mesh(g, "lid", pv(lid), &paint_m);
        parts.push(pv(tr(
            lathe_full(
                &[
                    p(bt::CREW_HATCH_R - 0.02, 0.0),
                    pc(bt::CREW_HATCH_R + 0.04, 0.0),
                    pc(bt::CREW_HATCH_R + 0.04, 0.025),
                    p(bt::CREW_HATCH_R - 0.02, 0.025),
                ],
                20,
            ),
            c[0],
            y - 0.01,
            c[2],
        )));
        crew_hatches[i] = g;
    }
    let mut troop_hatches = [ObjId(0); 2];
    for (i, h) in bt::TROOP_HATCH.iter().enumerate() {
        let (zc, zl) = ((h[2] + h[3]) / 2.0, h[3] - h[2]);
        let y = roof(&l, zc);
        let outer = if i == 0 { h[0] } else { h[1] };
        let g = md.add_group(hull, "troopHatch");
        pos(&mut md, g, outer, y + 0.002, zc);
        let wdt = h[1] - h[0];
        let lid = tr(rbox(wdt + 0.03, 0.03, zl + 0.03, 0.008), if i == 0 { wdt / 2.0 } else { -wdt / 2.0 }, 0.0, 0.0);
        md.add_mesh(g, "lid", pv(lid), &paint_m);
        parts.push(pv(tr(rbox(wdt + 0.08, 0.02, zl + 0.08, 0.005), (h[0] + h[1]) / 2.0, y - 0.005, zc)));
        troop_hatches[i] = g;
    }

    // the engine deck's grille: a dark recess under bars
    let [gx0, gx1, gz0, gz1] = bt::GRILLE;
    let gy = roof(&l, (gz0 + gz1) / 2.0);
    dark.push(tr(rbox(gx1 - gx0, 0.01, gz1 - gz0, 0.002), (gx0 + gx1) / 2.0, gy + 0.003, (gz0 + gz1) / 2.0));
    let nb = 9;
    for i in 0..=nb {
        let z = gz0 + (gz1 - gz0) * i as f64 / nb as f64;
        parts.push(pv(tr(rbox(gx1 - gx0, 0.025, 0.02, 0.004), (gx0 + gx1) / 2.0, gy + 0.02, z)));
    }

    // firing ports, side hatches, handrails, the steps over the arches, the silencers, a side's tactical number
    let side_x = |y: f64| {
        // the upper plate's x at height y (amidships)
        let s = sec_at(&l, 0.0);
        let x0 = s.kw - bt::LEDGE_IN;
        s.rw + (x0 - s.rw) * (s.top - y) / (s.top - s.kyt)
    };
    let plate_tilt = {
        let s = sec_at(&l, 0.0);
        m::atan2(s.kw - bt::LEDGE_IN - s.rw, s.top - s.kyt)
    };
    for s in [-1.0, 1.0] {
        for &z in &bt::PORTS_Z {
            let x = side_x(bt::PORT_Y);
            let mut cap = lathe_full(&[p(0.0, 0.0), pc(0.075, 0.0), p(0.07, 0.03), p(0.0, 0.035)], 14);
            cap.rotate_z(-s * (PI / 2.0 - plate_tilt));
            cap.translate(s * x, bt::PORT_Y, z);
            parts.push(pv(cap));
            let mut hole = cyl_y(0.03, 0.01, 10.0, 0.0, 0.0, 0.0);
            hole.rotate_z(-s * (PI / 2.0 - plate_tilt));
            hole.translate(s * (x + 0.03 * m::cos(plate_tilt)), bt::PORT_Y + 0.03 * m::sin(plate_tilt), z);
            dark.push(hole);
        }
        let [hz0, hz1, hy0, hy1] = bt::SIDE_HATCH;
        let yc = (hy0 + hy1) / 2.0;
        let mut panel = rbox(0.025, (hy1 - hy0) / m::cos(plate_tilt), hz1 - hz0, 0.01);
        panel.rotate_z(s * plate_tilt);
        panel.translate(s * (side_x(yc) + 0.008), yc, (hz0 + hz1) / 2.0);
        parts.push(pv(panel));
        // handrails: two rows on the upper plates (flank rows ~610 and ~740)
        for (y, z0, z1) in [
            (1.85, -2.25, -1.45),
            (1.84, -0.20, 0.55),
            (1.83, 1.05, 1.75),
            (1.47, -2.0, -1.2),
            (1.47, -0.4, 0.4),
            (1.46, 1.42, 2.17),
        ] {
            let x = side_x(y) + 0.06;
            let pts = [[x - 0.04, y, z0], [x, y, z0 + 0.03], [x, y, z1 - 0.03], [x - 0.04, y, z1]];
            for k in 0..3 {
                let (a, b) = (pts[k], pts[k + 1]);
                parts.push(pv(tube([s * a[0], a[1], a[2]], [s * b[0], b[1], b[2]], 0.012, 0.012, 6, false)));
            }
        }
        // the steps over the arches (flank: the V brackets between the wheels)
        for (z0, z1) in [(-1.62, -1.24), (-0.17, 0.20), (1.24, 1.59)] {
            let x = bt::CHINE_HW + 0.18;
            let zc = (z0 + z1) / 2.0;
            let pts = [[x - 0.12, 1.27, z0], [x, 0.95, zc - 0.06], [x, 0.95, zc + 0.06], [x - 0.12, 1.27, z1]];
            for k in 0..3 {
                let (a, b) = (pts[k], pts[k + 1]);
                parts.push(pv(tube([s * a[0], a[1], a[2]], [s * b[0], b[1], b[2]], 0.015, 0.015, 6, false)));
            }
        }
        // the silencer on the rear corner, its pipe into the hull
        let [[sz0, sy0], [sz1, sy1]] = bt::SILENCER;
        let sx = s * bt::SILENCER_X;
        dark.push(tube([sx, sy0, sz0], [sx, sy1, sz1], 0.085, 0.085, 14, true));
        parts.push(pv(tube(
            [sx, sy0 + 0.02, sz0 - 0.02],
            [s * (bt::SILENCER_X - 0.25), sy0 + 0.05, sz0 - 0.12],
            0.035,
            0.035,
            8,
            false,
        )));
        // the headlights on the upper plates' front ends (flank px 430-500, rows 640-740)
        for (y, z) in [(1.68, -2.64), (1.52, -2.60)] {
            let sc = sec_at(&l, z);
            let li = bt::LEDGE_IN * m::min(1.0, sc.kw / bt::KNUCKLE_HW);
            let x = sc.rw + (sc.kw - li - sc.rw) * (sc.top - y) / (sc.top - sc.kyt);
            let mut lmp = lathe_full(&[p(0.0, 0.0), pc(0.075, 0.0), p(0.07, 0.07), p(0.0, 0.08)], 14);
            lmp.rotate_x(-PI / 2.0);
            lmp.translate(s * (x - 0.02), y, z);
            md.add_mesh(hull, "headlight", lmp, &lamp);
        }
        // the tactical number on the upper plate behind the last firing port
        let ny = 1.66;
        let at = Vector3::new(s * (side_x(ny) + 0.012), ny, 1.40);
        decal(
            &mut md,
            &mut cv,
            hull,
            stencil(&mut sn, number, 256, 96, "#e8e4d4"),
            0.62,
            0.23,
            at,
            s * PI / 2.0,
            -plate_tilt,
        );
    }
    // the water jet's cover on the stern (the BTR-60PA photographs, page 94: a round cover on the rear plate)
    let mut jet = lathe_full(&[p(0.0, 0.0), pc(0.26, 0.0), p(0.25, 0.04), p(0.0, 0.05)], 24);
    jet.rotate_x(PI / 2.0);
    jet.translate(0.0, 1.0, STERN);
    parts.push(pv(jet));
    // the breakwater folded down on the glacis (the cutaway's item 15): a plate 4 cm off the lower glacis
    {
        let zs_b = [BOW + 0.05, -3.3, -2.95];
        let mut q = vec![];
        for w2 in zs_b.windows(2) {
            let (za, zb) = (w2[0], w2[1]);
            let (ya, yb) = (l.bot.at(za).unwrap() - 0.04, l.bot.at(zb).unwrap() - 0.04);
            let hw = m::min(sec_at(&l, za).kw, sec_at(&l, zb).kw) - 0.05;
            let len = m::hypot(&[zb - za, yb - ya]);
            let mut g = rbox(2.0 * hw, 0.02, len, 0.005);
            g.rotate_x(-m::atan2(yb - ya, zb - za));
            g.translate(0.0, (ya + yb) / 2.0, (za + zb) / 2.0);
            q.push(g);
        }
        parts.push(pv(merge_indexed(q)));
        // the tow hooks under the bow
        for s in [-1.0, 1.0] {
            // on the lower glacis (flank px 300-350, rows 970-1010)
            parts.push(pv(tube([s * 0.45, 0.80, -3.06], [s * 0.45, 0.72, -2.95], 0.03, 0.03, 8, true)));
        }
    }
    // the antenna and the searchlight
    let [ax, ay, az] = bt::ANTENNA;
    parts.push(pv(tube([ax, ay, az], [ax, ay + 0.10, az], 0.035, 0.03, 10, true)));
    md.add_mesh(hull, "antenna", tube([ax, ay + 0.1, az], [ax, bt::ANTENNA_TOP, az], 0.008, 0.004, 5, false), &black);
    let [lx, ly, lz] = bt::SEARCHLIGHT;
    let mut light = lathe_full(&[p(0.0, 0.0), pc(0.10, 0.0), p(0.11, 0.10), pc(0.11, 0.14), p(0.0, 0.14)], 16);
    light.rotate_x(-PI / 2.0);
    light.translate(lx, ly + 0.07, lz + 0.07);
    parts.push(pv(light));
    md.add_mesh(
        hull,
        "searchlightLens",
        tr(rx(cyl_y(0.095, 0.01, 16.0, 0.0, 0.0, 0.0), PI / 2.0), lx, ly + 0.07, lz - 0.075),
        &glass,
    );

    md.add_mesh(hull, "hull", merge_indexed(parts), &paint_m);
    md.add_mesh(hull, "dark", merge_indexed(dark), &black);

    // ---- the wheels: eight 13.00x18 on the table's track; the front two axles steer
    let wkey = WheelKey {
        r: bt::TYRE_R,
        w: bt::TYRE_W,
        rim: Some("mil"),
        tread: Some("xc"),
        rim_r: Some(0.27),
        studs: Some(8),
    };
    let mut wheels = vec![];
    let mut steer = vec![];
    let gear = md.add_group(near, "wheels");
    for (i, &a) in bt::AXLES.iter().enumerate() {
        let mut pair = [ObjId(0); 2];
        for (k, s) in [-1.0, 1.0].into_iter().enumerate() {
            let pivot = md.add_group(gear, if i < 2 { "steer" } else { "axle" });
            pos(&mut md, pivot, s * bt::TRACK_HALF, bt::HUB_Y, a);
            if i < 2 {
                steer.push(pivot);
            }
            let wg = mk::wheel_mesh(&mut md, pivot, &wkey, s, &rubber, &rim_m);
            // the hub's reduction gear (the cutaway's item 10)
            md.add_mesh(
                wg,
                "hub",
                tr(rz(cyl_y(0.11, 0.08, 12.0, 0.0, 0.0, 0.0), PI / 2.0), s * (bt::TYRE_W / 2.0 + 0.01), 0.0, 0.0),
                &steel,
            );
            pair[k] = wg;
        }
        wheels.push(pair);
    }

    // ---- the turret: the BRDM-2's cone, the KPVT with the PKT beside it in the mantlet, the sight on its roof
    let turret = md.add_group(near, "turret");
    pos(&mut md, turret, 0.0, ry + 0.02, bt::TURRET_Z);
    let th = bt::TURRET_TOP - ry - 0.02;
    let cone = lathe_full(&[p(0.0, 0.0), pc(bt::TURRET_R0 - 0.04, 0.0), pc(bt::TURRET_R1, th), p(0.0, th)], 36);
    md.add_mesh(turret, "cone", pv(cone), &paint_m);
    md.add_mesh(turret, "sight", pv(tr(rbox(0.16, 0.08, 0.14, 0.02), -0.12, th + 0.03, -0.18)), &paint_m);
    md.add_mesh(turret, "sightGlass", tr(rbox(0.12, 0.04, 0.01, 0.003), -0.12, th + 0.03, -0.255), &glass);
    let guns = md.add_group(turret, "guns");
    // the mantlet where the bore's axis leaves the cone's front face
    let bore = bt::BORE_Y - (ry + 0.02);
    let face_r = bt::TURRET_R0 - 0.04 - (bt::TURRET_R0 - 0.04 - bt::TURRET_R1) * bore / th;
    pos(&mut md, guns, 0.0, bore, -face_r + 0.05);
    let mut g = vec![];
    g.push(rbox(0.30, 0.16, 0.20, 0.03));
    let kz = bt::KPVT_MUZZLE_Z - (bt::TURRET_Z - face_r + 0.05);
    g.push(tube([0.0, 0.0, -0.08], [0.0, 0.0, -0.75], 0.05, 0.05, 12, true));
    g.push(tube([0.0, 0.0, -0.75], [0.0, 0.0, kz + 0.12], 0.024, 0.024, 10, false));
    g.push(tube([0.0, 0.0, kz + 0.12], [0.0, 0.0, kz], 0.04, 0.034, 10, true));
    let pz = bt::PKT_MUZZLE_Z - (bt::TURRET_Z - face_r + 0.05);
    g.push(tube([0.15, -0.02, -0.08], [0.15, -0.02, pz], 0.012, 0.012, 8, true));
    md.add_mesh(guns, "kpvtPkt", merge_indexed(g), &steel);

    // ---- inside: the inner skin, the floor, the engine compartment's bulkhead, the turret's lining, seats and benches
    let interior = md.add_group(near, "interior");
    let zi = station_list(
        &[[-2.85, -2.5, 0.05], [-2.5, bt::ENGINE_Z, 0.1]],
        &[bt::WINDOW_Z[0], bt::WINDOW_Z[1], bt::GLACIS_TOP[0]],
    );
    let inner = facet_loft(&|z| inner_poly(&sec_at(&l, z)), &kd, &zi, false, &|e, x, _, z| {
        let roof_open = e == 0 && (in_turret_ring(x, z) || in_crew_hatch(x, z) || in_troop_hatch(x, z));
        let window = e == 0 && in_window(x, z);
        !(roof_open || window)
    });
    let mut inn = vec![inner];
    inn.push(flat_poly(&full_poly(&inner_poly(&sec_at(&l, zi[0]))), zi[0], false));
    inn.push(flat_poly(&full_poly(&inner_poly(&sec_at(&l, bt::ENGINE_Z))), bt::ENGINE_Z, true));
    let mut lining = lathe_full(
        &[
            p(0.0, th - 0.03),
            pc(bt::TURRET_R1 - 0.03, th - 0.03),
            pc(bt::TURRET_R0 - 0.10, 0.0),
            p(bt::TURRET_R0 - 0.10, -0.06),
        ],
        28,
    );
    lining.translate(0.0, 0.0, 0.0);
    md.add_mesh(turret, "lining", lining, &inner_m);
    md.add_mesh(interior, "innerSkin", merge_indexed(inn), &inner_m);
    let mut seats_g = vec![];
    for st in seats() {
        let [hx, hy, hz] = st.hip;
        match st.kind {
            SeatKind::Troop => {}
            _ => {
                seats_g.push(tr(rbox(0.42, 0.08, 0.42, 0.02), hx, hy - 0.06, hz - 0.08));
                seats_g.push(tr(rbox(0.42, 0.45, 0.07, 0.02), hx, hy + 0.20, hz + 0.16));
                if st.kind != SeatKind::Gunner {
                    seats_g.push(tr(
                        rbox(0.06, hy - 0.1 - bt::FLOOR_Y, 0.06, 0.01),
                        hx,
                        (hy - 0.1 + bt::FLOOR_Y) / 2.0,
                        hz - 0.08,
                    ));
                }
            }
        }
    }
    for &bz in &TROOP_BENCH_Z {
        seats_g.push(tr(rbox(2.0 * TROOP_BENCH_HW, 0.08, 0.42, 0.02), 0.0, TROOP_HIP_Y - 0.06, bz + 0.08));
        seats_g.push(tr(rbox(2.0 * TROOP_BENCH_HW, 0.45, 0.07, 0.02), 0.0, TROOP_HIP_Y + 0.20, bz + 0.32));
        seats_g.push(tr(
            rbox(2.0 * TROOP_BENCH_HW - 0.2, TROOP_HIP_Y - 0.1 - bt::FLOOR_Y, 0.05, 0.01),
            0.0,
            (TROOP_HIP_Y - 0.1 + bt::FLOOR_Y) / 2.0,
            bz + 0.08,
        ));
    }
    md.add_mesh(interior, "seats", merge_indexed(seats_g), &seat_m);
    // the gunner's seat hangs in the turret: its parts move with it (rebuilt there)
    let gseat = seats()[2];
    let mut gs = vec![tr(rbox(0.40, 0.07, 0.40, 0.02), 0.0, gseat.hip[1] - 0.06 - (ry + 0.02), 0.08)];
    gs.push(tr(
        rbox(0.04, th + 0.02 - (gseat.hip[1] - (ry + 0.02)), 0.04, 0.01),
        0.0,
        (gseat.hip[1] - (ry + 0.02) + th) / 2.0,
        0.28,
    ));
    md.add_mesh(turret, "gunnerSeat", merge_indexed(gs), &seat_m);

    // ---- the far level
    {
        let zf = station_list(&[[BOW, -2.5, 0.3], [-2.5, 2.3, 1.2], [2.3, STERN, 0.3]], &[bt::GLACIS_TOP[0]]);
        let fh = facet_loft(
            &|z| {
                let s = sec_at(&l, z);
                vec![[0.0, s.top], [s.rw, s.top], [s.kw, s.kyt], [s.cw, s.cy], [0.0, s.by]]
            },
            &[0, 1, 2, 3],
            &zf,
            true,
            &|_, _, _, _| true,
        );
        let mut f = vec![fh];
        f.push(tr(
            lathe_full(&[p(0.0, 0.0), pc(bt::TURRET_R0, 0.0), pc(bt::TURRET_R1, th), p(0.0, th)], 10),
            0.0,
            ry,
            bt::TURRET_Z,
        ));
        md.add_mesh(far, "farHull", pv(merge_indexed(f)), &paint_m);
        let mut wf = vec![];
        for &a in &bt::AXLES {
            for s in [-1.0, 1.0] {
                wf.push(tr(
                    rz(cyl_y(bt::TYRE_R, bt::TYRE_W, 10.0, 0.0, 0.0, 0.0), PI / 2.0),
                    s * bt::TRACK_HALF,
                    bt::HUB_Y,
                    a,
                ));
            }
        }
        md.add_mesh(far, "farWheels", merge_indexed(wf), &rubber);
    }
    md.lods.push((lod, vec![(near, 0.0), (far, 250.0)]));
    md.graph[far].visible = false;

    let mut v = Btr60 {
        model: md,
        near,
        far,
        hull,
        wheels,
        steer,
        turret,
        guns,
        crew_hatches,
        troop_hatches,
        visors,
        visor_rest: -slope,
        interior,
        canvases: cv,
    };
    v.animate(&Btr60Look::default());
    v
}

impl Btr60 {
    /// Pose the moving parts.
    pub fn animate(&mut self, s: &Btr60Look) {
        let md = &mut self.model;
        for &p in &self.steer {
            rot(md, p, |e| e.y = s.steer);
        }
        for pair in &self.wheels {
            for &w in pair {
                rot(md, w, |e| e.x = s.roll);
            }
        }
        rot(md, self.turret, |e| e.y = s.turret_az);
        let el = m::max(bt::GUN_EL.0, m::min(bt::GUN_EL.1, s.gun_el.to_degrees())).to_radians();
        rot(md, self.guns, |e| e.x = el);
        for i in 0..2 {
            rot(md, self.crew_hatches[i], |e| e.x = s.crew_hatch[i] * 1.75);
            let sgn = if i == 0 { -1.0 } else { 1.0 };
            rot(md, self.troop_hatches[i], |e| e.z = sgn * s.troop_hatch[i] * 1.9);
        }
        let rest = self.visor_rest;
        rot(md, self.visors, |e| e.x = rest + (1.0 - s.visors_shut) * 1.3);
    }
}

// ------------------------------------------------------------------------------------------------ seats as data

/// The troop benches: two, across the troop compartment between the turret and the engine compartment (estimated: the
/// pamphlet's cutaway, item 4 "hatches and seats for men", draws seats under the troop hatches; FM 100-2-3 (1991)
/// gives "up to eight passengers"), the men on them facing forward.
pub const TROOP_BENCH_Z: [f64; 2] = [0.42, 1.12];
pub const TROOP_BENCH_HW: f64 = 0.95;
pub const TROOP_HIP_Y: f64 = 1.08;
pub const TROOP_X: [f64; 4] = [-0.72, -0.24, 0.24, 0.72];

/// The 3 crew stations and the 8 troop seats (the eye 0.80 m over the hip: ANSUR's sitting eye height). Crew: the
/// driver on the left and the commander on the right behind the front plate's windows (the pamphlet's cutaway, items
/// 14 and 17), the eye 0.40 m behind the windows; the gunner under the turret's sight.
pub fn seats() -> Vec<Seat> {
    let fwd = [0.0, 0.0, -1.0];
    let crew = |kind, x: f64, eye: [f64; 2], source| Seat {
        kind,
        hip: [x, eye[0] - 0.80, eye[1] + 0.12],
        eye: [x, eye[0], eye[1]],
        facing: fwd,
        source,
    };
    let mut out = vec![
        crew(
            SeatKind::Driver,
            -(bt::WINDOW_X[0] + bt::WINDOW_X[1]) / 2.0,
            [1.80, -2.22],
            "cutaway p. 92 item 14 (left front); eye 0.35 m behind the window, estimated",
        ),
        crew(
            SeatKind::Commander,
            (bt::WINDOW_X[0] + bt::WINDOW_X[1]) / 2.0,
            [1.80, -2.22],
            "cutaway p. 92 item 17 (right front); eye 0.35 m behind the window, estimated",
        ),
        crew(
            SeatKind::Gunner,
            -0.12,
            [2.16, bt::TURRET_Z - 0.06],
            "under the turret's sight (BRDM-2 turret); estimated",
        ),
    ];
    for &z in &TROOP_BENCH_Z {
        for &x in &TROOP_X {
            out.push(Seat {
                kind: SeatKind::Troop,
                hip: [x, TROOP_HIP_Y, z],
                eye: [x, TROOP_HIP_Y + 0.80, z - 0.10],
                facing: fwd,
                source: "a transverse bench under the troop hatches; estimated (FM 100-2-3: up to eight passengers)",
            });
        }
    }
    out
}

/// The way out of each seat in [`seats`]' order: the crew's hatches for the driver and the commander, the left crew
/// hatch for the gunner (the BRDM-2 turret has none of its own), the troop hatch over each bench (the front bench the
/// right one, the rear bench the left one): the hatch's centre on the roof.
pub fn exit_points() -> Vec<[f64; 3]> {
    let l = lines();
    let h = |x: f64, z: f64| [x, roof(&l, z) + 0.05, z];
    let crew = |i: usize| h(bt::CREW_HATCH[i][0], bt::CREW_HATCH[i][2]);
    let troop = |i: usize| {
        let t = bt::TROOP_HATCH[i];
        h((t[0] + t[1]) / 2.0, (t[2] + t[3]) / 2.0)
    };
    let mut out = vec![crew(0), crew(1), crew(0)];
    for _ in 0..4 {
        out.push(troop(1));
    }
    for _ in 0..4 {
        out.push(troop(0));
    }
    out
}

/// The section at z (for tests and a later interior pass).
pub fn section(z: f64) -> Sec {
    sec_at(&lines(), z)
}

/// The trace's overall figures (for the dimension table): length (bow tip to stern), the hull's width (the top view's
/// greatest), height over the drawn turret.
pub fn traced_extents() -> (f64, f64, f64) {
    let side: Vec<&(f64, Option<f64>, Option<f64>)> =
        trace::SIDE.iter().filter(|c| c.1.is_some() || c.2.is_some()).collect();
    let len = side[side.len() - 1].0 - side[0].0;
    let hw = trace::TOP.iter().filter_map(|c| c.1).fold(0.0, f64::max);
    let h = trace::SIDE.iter().filter_map(|c| c.1).fold(0.0, f64::max);
    (len, 2.0 * hw, h)
}
