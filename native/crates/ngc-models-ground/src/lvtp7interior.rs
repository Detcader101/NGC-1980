//! The LVTP-7's interior (a native unit with no JS source; lvtp7model.rs builds the vehicle and calls this): the
//! inner skin of the hull (the troop compartment's floor, the walls over the tracks, the sponsons' tops, the side
//! plates, the roof with the cargo hatch's opening), the stern's ramp opening with its jambs, the three benches, the
//! driver's, the troop commander's and the vehicle commander's (gunner's) stations, the engine compartment's box, the
//! fuel cell, from the US Army Ballistic Research Laboratory's target description (ARBRL-TR-02083, 1978, public domain):
//! its solid table (Appendix B, Table B-I; each part's solid numbers in its comment) and figs. 10-12.
//!
//! What the solid table does not give (its compartment walls are "air" regions, not solids) is placed to clear the
//! solids round it and marked "estimated": the engine compartment's walls, the fuel cell, the driver's platform, the
//! turret basket's floor (from the seat post's foot, solid 649).
//!
//! Frame: lvtp7model.rs's (x right, y up from the ground, z aft); `bx` converts a BRL RPP (mm) into a model box.

use crate::armorloft::{merge_indexed, rbox, tube};
use crate::lvtp7model::{HullLines, SeatKind, facet_loft, flat_poly, fv, in_hatch, kinds, lv, seats, subdivide};
use crate::tankmodel::{lm, tr};
use ngc_core::jsmath as m;
use ngc_core::three::{ObjId, Vector3};
use ngc_geo::gamemats::{Opts, Rk};
use ngc_geo::{BufferGeometry, Model};
use std::f64::consts::PI;

/// The interior's numbers (model metres) and where they come from.
pub mod iv {
    /// the troop compartment's floor: the centre bench's supports stand on it (solids 245-252: z_BRL 571.50)
    pub const FLOOR: f64 = 0.5715;
    /// the sponsons' tops over the tracks: the fire extinguisher stands on the left one (solid 624: z_BRL 1066.80)
    pub const LEDGE: f64 = 1.0668;
    /// the walls between the floor and the sponsons' tops: the benches' braces and hinges end on them (226-242:
    /// |y_BRL| 959.11)
    pub const TUNNEL_X: f64 = 0.95911;
    /// the inner skin ends here at the stern (the ramp's opening; the water-jet units behind its sides, fig. 11)
    pub const STERN_Z: f64 = 3.22;
    /// the inner skin's forward end: a bulkhead ahead of the driver's console (solid 622 ends at x_BRL 990.26, z -3.69)
    pub const FRONT_Z: f64 = -3.70;
    /// the engine compartment (estimated: its walls clear the engine's solids 145-161 aft to z -1.05, the radiator
    /// hoses 209-218 out to x +0.55, the driver's console 620 at x -0.474 and the turret's magazine 644 at x +0.759)
    pub const ENGINE: [f64; 4] = [-0.46, 0.62, -2.95, -1.00];
    /// the driver's platform under his feet (estimated from his figure: feet at z_BRL 1352, solid 673)
    pub const DRIVER_FLOOR: f64 = 1.30;
    /// the turret basket's floor (the commander's seat post's foot: solid 649 from z_BRL 1461.27), radius estimated
    pub const BASKET_FLOOR: f64 = 1.4613;
    pub const BASKET_R: f64 = 0.50;
    /// the fuel cell along the left wall over the sponson (estimated from figs. 10 and 11: behind the left bench, from
    /// the troop compartment's front quarter to the rear seat)
    pub const FUEL_CELL: [f64; 4] = [-0.20, 2.62, LEDGE, 1.80];
}

/// A BRL RPP (mm: x0 x1, y0 y1, z0 z1) as a box in the model frame.
pub fn bx(x: [f64; 2], y: [f64; 2], z: [f64; 2], r: f64) -> BufferGeometry {
    let (mx0, mx1) = (-y[1] / 1000.0, -y[0] / 1000.0);
    let (my0, my1) = (z[0] / 1000.0, z[1] / 1000.0);
    let (mz0, mz1) = (-x[1] / 1000.0 - lv::Z_OFF, -x[0] / 1000.0 - lv::Z_OFF);
    let r = m::min(r, m::min(mx1 - mx0, m::min(my1 - my0, mz1 - mz0)) / 2.0 - 1e-4).max(0.0);
    tr(rbox(mx1 - mx0, my1 - my0, mz1 - mz0, r), (mx0 + mx1) / 2.0, (my0 + my1) / 2.0, (mz0 + mz1) / 2.0)
}

/// A box from model-frame extents.
fn mbox(x: [f64; 2], y: [f64; 2], z: [f64; 2], r: f64) -> BufferGeometry {
    tr(rbox(x[1] - x[0], y[1] - y[0], z[1] - z[0], r), (x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0, (z[0] + z[1]) / 2.0)
}

/// A crew member as the report seats him (its crew figures: head ELL1 centre, the hips' REC base on the seat), beside
/// the published [`seats`] (which this does not change): for a later refit of the crew's seats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrewFigure {
    pub kind: SeatKind,
    pub hip: [f64; 3],
    pub head: [f64; 3],
    pub source: &'static str,
}

/// The report's three crew figures (solids 664-693).
pub fn crew_figures() -> Vec<CrewFigure> {
    vec![
        CrewFigure {
            kind: SeatKind::Driver,
            hip: lv::brl(123.4445, 923.9286, 1730.2548),
            head: lv::brl(123.4445, 923.9286, 2452.7556),
            source: "solids 662 (seat), 664 (head), 667 (hips); legs forward, feet at z_BRL 1352",
        },
        CrewFigure {
            kind: SeatKind::Commander,
            hip: lv::brl(-896.6235, 1125.2244, 1593.8563),
            head: lv::brl(-896.6235, 1125.2244, 2316.3570),
            source: "solids 597 (seat), 674 (head), 677 (hips), 683 (\"TRP CMDR\"); feet at z_BRL 1445",
        },
        CrewFigure {
            kind: SeatKind::Gunner,
            hip: lv::brl(-1483.3658, -1134.8765, 1900.1815),
            head: lv::brl(-1483.3658, -1134.8765, 2622.6822),
            source: "solids 645 (\"CMDR SEAT\"), 684 (head), 687 (hips): the vehicle commander, who is the gunner",
        },
    ]
}

/// The way out of a seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatExit {
    DriverHatch,
    CmdrHatch,
    TurretHatch,
    /// the stern ramp, or the troop door in it when the ramp is up
    Ramp,
}

/// The way out of each published seat, in [`seats`]'s order (new data beside the seats; the seats are unchanged).
pub fn seat_exits() -> Vec<SeatExit> {
    seats()
        .iter()
        .map(|s| match s.kind {
            SeatKind::Driver => SeatExit::DriverHatch,
            SeatKind::Commander => SeatExit::CmdrHatch,
            SeatKind::Gunner => SeatExit::TurretHatch,
            SeatKind::Troop => SeatExit::Ramp,
        })
        .collect()
}

/// Where an exit opens: the hatch's centre on its rim, or the ramp's sill (the troop compartment's floor at its hinge).
pub fn exit_point(e: SeatExit) -> [f64; 3] {
    match e {
        SeatExit::DriverHatch => [lv::DRIVER_HATCH[0], 2.78, lv::DRIVER_HATCH[2]],
        SeatExit::CmdrHatch => [lv::CMDR_HATCH[0], 2.77, lv::CMDR_HATCH[2]],
        SeatExit::TurretHatch => [lv::TURRET[0], 2.93, lv::TURRET[2]],
        SeatExit::Ramp => [0.0, iv::FLOOR, lv::RAMP_HINGE[2]],
    }
}

/// The inner skin's right half (top centre round to the floor's centre), facing into the compartment. Edges: 0 the
/// roof under the cargo hatch, 1 the roof outboard, 2 the sloped plate, 3 the side wall, 4 the sponson's top (the
/// ledge), 5 the wall over the track, 6 the floor.
pub(crate) fn inner_poly(hl: &HullLines, z: f64) -> Vec<[f64; 2]> {
    let s = hl.sec(z);
    let t = s.t - fv::SKIN;
    let w = s.w - fv::SKIN;
    // over the trough the floor; ahead of it the lower bow plate rises: the floor follows it
    let under = if z < crate::lvtp7model::LOWER_Z0 + 0.05 { s.b } else { hl.trough_bottom(z) };
    let fl = m::max(iv::FLOOR, under + 0.06);
    let ld = m::max(iv::LEDGE, m::max(s.b + 0.10, fl));
    let rw = m::max(m::min(s.rw - fv::SKIN, w), m::min(lv::CARGO[3], w));
    let c = m::min(lv::CARGO[3], rw);
    let yk = m::max(ld + 0.02, m::min(t - 0.02, s.yk));
    let tx = m::min(iv::TUNNEL_X, w - 0.01);
    subdivide(&[[0.0, t], [c, t], [rw, t], [w, yk], [w, ld], [tx, ld], [tx, fl], [0.0, fl]], &INNER_DIV)
}

/// The inner section's edges subdivided as the outer's (lvtp7model `OUTER_DIV`).
const INNER_DIV: [usize; 7] = [8, 1, 6, 1, 1, 1, 1];

/// An open cylinder facing its axis (seen from inside): the collar under a roof opening.
fn ring_in(c: [f64; 3], r: f64, y0: f64, y1: f64, n: usize) -> BufferGeometry {
    let mut v = vec![];
    for k in 0..n {
        let (a0, a1) = (k as f64 / n as f64 * 2.0 * PI, (k + 1) as f64 / n as f64 * 2.0 * PI);
        let am = (a0 + a1) / 2.0;
        let p = |a: f64, y: f64| [c[0] + r * m::cos(a), y, c[2] + r * m::sin(a)];
        v.push(quad([p(a0, y0), p(a1, y0), p(a1, y1), p(a0, y1)], [-m::cos(am), 0.0, -m::sin(am)]));
    }
    merge_indexed(v)
}

/// A quad (4 points in order) wound to face `n`.
fn quad(p: [[f64; 3]; 4], n: [f64; 3]) -> BufferGeometry {
    let (a, b, c) = (p[0], p[1], p[2]);
    let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
    let g = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let idx: Vec<u32> =
        if g[0] * n[0] + g[1] * n[1] + g[2] * n[2] >= 0.0 { vec![0, 1, 2, 0, 2, 3] } else { vec![0, 2, 1, 0, 3, 2] };
    let mut pos = vec![];
    let mut nor = vec![];
    let mut uv = vec![];
    for q in p {
        pos.extend(q);
        nor.extend(n);
        uv.extend([q[0] + q[2], q[1]]);
    }
    let mut geo = BufferGeometry::new();
    geo.set_attribute("position", ngc_geo::BufferAttribute::from_f64(&pos, 3));
    geo.set_attribute("normal", ngc_geo::BufferAttribute::from_f64(&nor, 3));
    geo.set_attribute("uv", ngc_geo::BufferAttribute::from_f64(&uv, 2));
    geo.set_index(idx);
    geo
}

/// The materials of the interior.
pub(crate) struct InMats {
    /// the compartment's paint (semi-gloss white: US vehicle interiors of the period; not checked on a dated photo)
    pub paint: String,
    /// seat cushions (olive-drab vinyl)
    pub cushion: String,
    /// the floor's non-skid
    pub floor: String,
    pub steel: String,
    pub black: String,
}

impl InMats {
    pub fn new(md: &mut Model) -> InMats {
        InMats {
            paint: lm(md, Some(0xc9c7ba), &Opts::default(), Rk::Role("paint")),
            cushion: lm(md, Some(0x3d4030), &Opts::default(), Rk::Role("fabric")),
            floor: lm(md, Some(0x56584c), &Opts::default(), Rk::Role("flat")),
            steel: lm(md, Some(0x3c3a36), &Opts::default(), Rk::Role("grimy")),
            black: lm(md, Some(0x141412), &Opts::default(), Rk::Role("dark")),
        }
    }
}

/// The interior's handles.
pub struct Interior {
    pub group: ObjId,
    pub basket: ObjId,
}

/// Build the interior under `hull` (and the turret basket under `turret`, which stands at `turret_at`).
pub(crate) fn build_interior(md: &mut Model, hull: ObjId, turret: ObjId, turret_at: Vector3, zs_u: &[f64]) -> Interior {
    let hl = HullLines::new();
    let im = InMats::new(md);
    let g = md.add_group(hull, "interior");
    let [cz0, cz1, _, _] = lv::CARGO;

    // ---- the inner skin: from the bulkhead ahead of the driver to the stern
    let zs: Vec<f64> = {
        let mut v: Vec<f64> = zs_u.iter().copied().filter(|&z| z > iv::FRONT_Z && z < iv::STERN_Z).collect();
        v.insert(0, iv::FRONT_Z);
        v.push(iv::STERN_Z);
        v
    };
    let kd = kinds(&INNER_DIV);
    let skin = facet_loft(&|z| inner_poly(&hl, z), &kd, &zs, false, &|e, x, _y, z| {
        !(e == 0 && z > cz0 + 0.02 && z < cz1 - 0.02) && !(e <= 2 && in_hatch(x, z)) && e != 6
    });
    let floor = facet_loft(&|z| inner_poly(&hl, z), &kd, &zs, false, &|e, _, _, _| e == 6);
    let mut walls = vec![skin];
    // the bulkhead ahead of the driver (facing aft)
    walls.push(flat_poly(&crate::lvtp7model::full_poly(&inner_poly(&hl, iv::FRONT_Z)), iv::FRONT_Z, false));
    // the stern: the lintel over the ramp's opening and the walls beside it (the water-jet units behind), facing forward
    let ps = inner_poly(&hl, iv::STERN_Z);
    let (ti, ld, wi, yk, rw) = (ps[0][1], ps[4][1], ps[3][0], ps[3][1], ps[2][0]);
    let rx = fv::RAMP_HX;
    walls.push(flat_poly(&[[-rx, RAMP_TOP], [rx, RAMP_TOP], [rx, ti], [-rx, ti]], iv::STERN_Z, true));
    for s in [-1.0, 1.0] {
        let pts = [[rx, ld], [wi, ld], [wi, yk], [rw, ti], [rx, ti]];
        let pts: Vec<[f64; 2]> = pts.iter().map(|p| [s * p[0], p[1]]).collect();
        walls.push(flat_poly(&pts, iv::STERN_Z, true));
        // the wall over the track's end and the sponson beside the opening
        let tx = iv::TUNNEL_X;
        walls.push(flat_poly(
            &[[s * tx, iv::FLOOR], [s * rx, iv::FLOOR], [s * rx, ld], [s * tx, ld]],
            iv::STERN_Z,
            true,
        ));
    }
    // the opening's jambs and lintel, from the inner skin's end to the stern's face (the outer underside leaning aft)
    // (aft of the inner skin's end the hull narrows round the ramp: the jambs reach to where its sides pass x 1.06)
    let zj: Vec<f64> = zs_u.iter().copied().filter(|&z| z >= iv::STERN_Z).collect();
    let z_side = zj.iter().copied().find(|&z| hl.sec(z).w < rx + 0.01).unwrap_or(lv::STERN);
    let bot =
        |z: f64| m::min(RAMP_TOP, if z <= lv::RAMP_HINGE[2] { iv::FLOOR } else { m::max(iv::FLOOR, hl.sec(z).b) });
    for s in [-1.0, 1.0] {
        for w in zj.windows(2).filter(|w| w[1] <= z_side + 1e-9) {
            let (za, zb) = (w[0], w[1]);
            walls.push(quad(
                [[s * rx, bot(za), za], [s * rx, RAMP_TOP, za], [s * rx, RAMP_TOP, zb], [s * rx, bot(zb), zb]],
                [-s, 0.0, 0.0],
            ));
        }
    }
    let z_top = lv::STERN;
    walls.push(quad(
        [[-rx, RAMP_TOP, iv::STERN_Z], [rx, RAMP_TOP, iv::STERN_Z], [rx, RAMP_TOP, z_top], [-rx, RAMP_TOP, z_top]],
        [0.0, -1.0, 0.0],
    ));
    // the cargo hatch's coaming (between the outer roof and the inner)
    for (z, nz) in [(cz0 + 0.02, 1.0), (cz1 - 0.02, -1.0)] {
        let (t, ti) = (hl.sec(z).t, hl.sec(z).t - fv::SKIN);
        let c = lv::CARGO[3];
        walls.push(quad([[-c, ti, z], [c, ti, z], [c, t, z], [-c, t, z]], [0.0, 0.0, nz]));
    }
    for s in [-1.0, 1.0] {
        let c = lv::CARGO[3];
        let zz: Vec<f64> = zs_u.iter().copied().filter(|&z| z >= cz0 + 0.02 && z <= cz1 - 0.02).collect();
        for w in zz.windows(2) {
            let (a, b) = (hl.sec(w[0]).t, hl.sec(w[1]).t);
            walls.push(quad(
                [[s * c, a - fv::SKIN, w[0]], [s * c, a, w[0]], [s * c, b, w[1]], [s * c, b - fv::SKIN, w[1]]],
                [-s, 0.0, 0.0],
            ));
        }
    }
    // the collars under the cupolas' openings, from the inner roof up into the cupolas' inner walls (r 0.28)
    for c in [lv::DRIVER_HATCH, lv::CMDR_HATCH] {
        let t = hl.roof(c[2]);
        walls.push(ring_in(c, 0.285, t - fv::SKIN - 0.04, t + 0.01, 24));
    }
    // and under the turret ring (r 0.526), down to the basket
    let t = hl.roof(lv::TURRET[2]);
    walls.push(ring_in(lv::TURRET, 0.52, t - fv::SKIN - 0.05, t - 0.01, 36));
    md.add_mesh(g, "innerSkin", merge_indexed(walls), &im.paint);
    md.add_mesh(g, "floor", floor, &im.floor);

    // ---- the benches (solids 222-253): frames and braces steel, cushions vinyl
    let mut frame = vec![];
    let mut cush = vec![];
    let f = |frame: &mut Vec<BufferGeometry>, x: [f64; 2], y: [f64; 2], z: [f64; 2]| frame.push(bx(x, y, z, 0.006));
    for sg in [1.0, -1.0] {
        let y = if sg > 0.0 { [700.0268, 863.6034] } else { [-863.6034, -700.0268] };
        // the side benches (224 / 236) and their cushions (225 / 237)
        f(&mut frame, [-5359.4211, -1777.2450], y, [951.2337, 990.6039]);
        cush.push(bx([if sg > 0.0 { -5384.8212 } else { -5359.4211 }, -1777.2450], y, [990.6039, 1016.0040], 0.012));
        // the braces to the walls (226-230 / 238-242)
        let xs: &[[f64; 2]] = if sg > 0.0 {
            &[
                [-5088.9100, -5054.6199],
                [-4291.6009, -4257.3108],
                [-3479.3057, -3445.0156],
                [-2678.1865, -2643.8964],
                [-1888.4974, -1854.2073],
            ]
        } else {
            &[
                [-5187.7164, -5162.3163],
                [-4378.0882, -4352.6881],
                [-3587.5101, -3562.1100],
                [-2787.4070, -2762.0069],
                [-1977.7788, -1952.3787],
            ]
        };
        let yb = if sg > 0.0 { [645.4165, 959.1078] } else { [-959.1078, -863.6034] };
        for &x in xs {
            f(&mut frame, x, yb, [891.0355, 951.2337]);
        }
    }
    // the rear seats: left 222 / 223 (the ninth man's), right 233 / 234 (empty in the report); their hinges
    f(&mut frame, [-5822.2109, -5408.9513], [700.0268, 863.6034], [979.9359, 1016.0040]);
    cush.push(bx([-5822.2109, -5408.9513], [700.0268, 863.6034], [1016.0040, 1041.4041], 0.012));
    f(&mut frame, [-5822.2109, -5514.8697], [-863.6034, -566.9302], [940.6927, 976.7608]);
    cush.push(bx([-5822.2109, -5514.8697], [-863.6034, -566.9302], [976.7608, 1002.1609], 0.012));
    for x in [[-5792.4928, -5767.0927], [-5516.9017, -5491.5016]] {
        f(&mut frame, x, [861.5714, 959.1078], [979.9359, 1016.0040]);
    }
    for x in [[-5881.6472, -5856.2471], [-5527.5698, -5502.1697]] {
        f(&mut frame, x, [-959.1078, -863.6034], [889.8925, 976.7608]);
    }
    // the centre bench in two parts (243 / 244 aft, 248 / 249 forward) on six posts (245-247, 250-252)
    for x in [[-5359.4211, -3573.1591], [-3547.7590, -1736.0968]] {
        f(&mut frame, x, [-167.6407, 167.6407], [982.7299, 1025.1480]);
        cush.push(bx(x, [-167.6407, 167.6407], [1025.1480, 1050.5481], 0.012));
    }
    for x in [
        [-5257.8207, -5232.4206],
        [-4504.4537, -4479.0536],
        [-3700.1596, -3674.7595],
        [-3522.3589, -3496.9588],
        [-2785.7560, -2760.3559],
        [-1863.0973, -1837.6972],
    ] {
        f(&mut frame, x, [-104.9024, 104.9024], [571.5023, 982.7299]);
    }

    // ---- the driver's station (660-663 seat, 620 / 622 console, 625 / 626 the steering wheel)
    f(&mut frame, [-38.1002, 373.6355], [823.9792, 1023.8780], [1603.5083, 1630.9404]);
    f(&mut frame, [-38.1002, 0.0], [823.9792, 1023.8780], [1630.9404, 1943.6157]);
    cush.push(bx([67.5643, 428.4997], [691.6447, 1156.2126], [1630.9404, 1730.2548], 0.02));
    cush.push(bx([0.0, 42.1642], [729.7449, 1118.1124], [1757.6869, 2007.1159], 0.015));
    let mut console = vec![
        bx([333.7573, 683.7707], [474.4739, 660.4026], [1867.3493, 2153.6745], 0.01),
        bx([610.1104, 990.2559], [474.4739, 660.4026], [2047.1668, 2371.0993], 0.01),
    ];
    {
        // 625: the bar across from the console to the wheel's column
        let a = lv::brl(773.4330, 429.2617, 2073.9182);
        let b = lv::brl(773.4330, 429.2617 + 698.5028, 2073.9182);
        console.push(tube(a, b, 0.0254, 0.0254, 8, true));
        // 626: the wheel, 0.38 m across, in the plane the ARB8 lies in (tilted back: its rim from z_BRL 2141 to 2254)
        let c = lv::brl(420.0, 926.98, 2197.35);
        let (r, n) = (0.1894, 20);
        let tilt = m::atan2(96.27, 125.73);
        let pt = |k: usize| {
            let a = k as f64 / n as f64 * 2.0 * PI;
            let (u, v) = (m::cos(a) * r, m::sin(a) * r);
            // u along x, v along the wheel's plane (forward-down to aft-up)
            [c[0] + u, c[1] + v * m::sin(tilt), c[2] - v * m::cos(tilt)]
        };
        for k in 0..n {
            console.push(tube(pt(k), pt(k + 1), 0.014, 0.014, 6, false));
        }
        console.push(tube(c, [c[0], c[1] - 0.18, c[2] - 0.12], 0.025, 0.025, 8, true));
    }
    md.add_mesh(g, "driverConsole", merge_indexed(console), &im.black);
    // his platform (estimated)
    frame.push(mbox([-1.28, -0.47], [1.18, iv::DRIVER_FLOOR], [iv::FRONT_Z, -2.50], 0.01));
    frame.push(mbox([-1.24, -0.50], [iv::FLOOR, 1.18], [-2.95, -2.52], 0.01));

    // ---- the troop commander's station (592-597), his footrest (estimated from his figure's feet, solid 683)
    f(&mut frame, [-936.2477, -784.1011], [1415.0396, 1487.9379], [1037.8481, 1912.6275]);
    f(&mut frame, [-900.6875, -823.7252], [1131.5745, 1415.0396], [1441.7097, 1466.8558]);
    f(&mut frame, [-1071.1222, -669.5466], [1025.4020, 1225.3008], [1466.8558, 1504.1939]);
    f(&mut frame, [-1071.1222, -1029.9741], [1025.4020, 1225.3008], [1504.1939, 1816.8692]);
    cush.push(bx([-1029.9741, -977.9039], [933.7077, 1316.9952], [1629.4164, 1887.7354], 0.015));
    cush.push(bx([-963.1718, -633.4785], [904.4976, 1358.6513], [1504.1939, 1593.8563], 0.02));
    frame.push(mbox([-1.30, -0.95], [iv::LEDGE, 1.40], [-2.65, -2.45], 0.01));

    // ---- the fire extinguisher on the left sponson (624)
    {
        let p = lv::brl(-2336.8092, 1469.6498, 1066.8042);
        let mut e = crate::tankmodel::cyl_y(0.0876, 0.4509, 16.0, p[0], p[1] + 0.2254, p[2]);
        e = merge_indexed(vec![e, tube([p[0], p[1] + 0.45, p[2]], [p[0], p[1] + 0.52, p[2]], 0.025, 0.02, 8, true)]);
        let red = lm(md, Some(0x8a1a12), &Opts::default(), Rk::Role("paint"));
        md.add_mesh(g, "extinguisher", e, &red);
    }

    // ---- the engine compartment (estimated walls; the plenums' grills are the roof over it) and the fuel cell
    {
        let [x0, x1, z0, z1] = iv::ENGINE;
        let top = hl.roof(z1) - fv::SKIN;
        let mut e = vec![mbox([x0, x1], [iv::FLOOR, top], [z0, z1], 0.02)];
        // ahead of the trough, over the lower bow plate
        e.push(mbox([x0, x1], [1.22, top], [iv::FRONT_Z, z0 + 0.05], 0.02));
        // an access panel on its aft wall
        e.push(mbox([x0 + 0.15, x1 - 0.15], [iv::FLOOR + 0.45, top - 0.35], [z1, z1 + 0.012], 0.006));
        for k in 0..6 {
            let y = iv::FLOOR + 0.55 + k as f64 * 0.12;
            e.push(mbox([x0 + 0.25, x1 - 0.25], [y, y + 0.025], [z1 + 0.012, z1 + 0.02], 0.004));
        }
        md.add_mesh(g, "engineCompartment", merge_indexed(e), &im.paint);
        let [fz0, fz1, fy0, fy1] = iv::FUEL_CELL;
        let w = hl.sec(1.0).w - fv::SKIN;
        md.add_mesh(g, "fuelCell", mbox([-w + 0.01, -iv::TUNNEL_X - 0.04], [fy0, fy1], [fz0, fz1], 0.03), &im.paint);
    }
    md.add_mesh(g, "benchFrames", merge_indexed(frame), &im.steel);
    md.add_mesh(g, "cushions", merge_indexed(cush), &im.cushion);

    // ---- the turret basket, turning with the cupola-turret: the vehicle commander's seat (645 / 646 / 647-649), the
    // magazine (644), the basket's floor (estimated)
    let basket = md.add_group(turret, "basket");
    {
        let at = |gm: BufferGeometry| tr(gm, -turret_at.x, -turret_at.y, -turret_at.z);
        let mut b = vec![];
        let c = vec![
            at(bx([-1564.6462, -1310.1372], [-1303.7871, -973.0778], [1799.0891, 1900.1815], 0.02)),
            at(bx([-1615.4464, -1564.6462], [-1286.7691, -982.4759], [2026.1660, 2179.8366], 0.015)),
        ];
        b.push(at(bx([-1615.4464, -1564.6462], [-1286.7691, -982.4759], [1794.7711, 1799.0891], 0.0)));
        b.push(at(bx([-1529.0860, -1429.0096], [-1498.6059, -910.8476], [1715.7768, 1766.3230], 0.01)));
        let p = lv::brl(-1330.9652, -1498.6059, 1461.2678);
        b.push(at(tube(p, [p[0], p[1] + 1.0531, p[2]], 0.0286, 0.0286, 8, true)));
        b.push(at(bx([-1550.1681, -960.3778], [-902.4656, -759.4630], [1917.9616, 2356.1133], 0.01)));
        let mut fl = crate::tankmodel::cyl_y(iv::BASKET_R, 0.02, 28.0, 0.0, iv::BASKET_FLOOR - 0.01 - turret_at.y, 0.0);
        fl = merge_indexed(vec![fl]);
        b.push(fl);
        md.add_mesh(basket, "basketFrame", merge_indexed(b), &im.steel);
        md.add_mesh(basket, "basketSeat", merge_indexed(c), &im.cushion);
    }
    Interior { group: g, basket }
}

/// The top of the ramp's opening (lvtp7model's).
const RAMP_TOP: f64 = crate::lvtp7model::RAMP_TOP_OPEN;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exits_follow_the_seats() {
        let e = seat_exits();
        assert_eq!(e.len(), seats().len());
        assert_eq!(e[0], SeatExit::DriverHatch);
        assert!(e[3..].iter().all(|&x| x == SeatExit::Ramp));
        assert!(exit_point(SeatExit::Ramp)[2] > 3.0);
        let _ = Vector3::new(0.0, 0.0, 0.0);
    }
}
