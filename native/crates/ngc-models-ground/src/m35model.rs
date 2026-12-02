//! `game/js/units/wheeled/m35model.js`: the M35A2 2 1/2-ton 6x6 cargo truck exterior (TM 9-2320-209-10 dimensions,
//! stations from the traced photo `m35trace.js`), with its variants (`setVariant`: bed cover canvas / bows / off, the
//! M36 ring mount with its M2, the troop seats up or down, the windshield folded) and its animation (`animate(look)`:
//! wheel travel, steer and spin; the solid axle beams, differentials and propeller shafts drawn to the hubs).
//!
//! Model frame = vehiclefm's: x right, y up, nose -z, origin on the ground midway between the front axle and the bogie
//! centre.

use crate::mggeo::{self, GunMats};
use crate::modelkit::{
    self as mk, CanvasTex, Look, MatOpts, WheelKey, add, build, builder, decal, glass_mat, lamp_mat, mat, pal, stencil,
    wear,
};
use crate::{pos, rot, sign};
use ngc_core::jsmath as m;
use ngc_core::three::{ObjId, Vector3};
use ngc_geo::Model;
use ngc_geo::primitives::{CylinderParams, box_geometry, cylinder_geometry_with, plane_geometry, torus_geometry};
use ngc_geo::wheelkit::{box_, cyl_x, cyl_y, cyl_z, extrude_x, extrude_z, rod, sphere, tube};
use std::collections::HashMap;
use std::f64::consts::PI;

/// `M35_DIMS`: the stations from the side trace (metres, model frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M35Dims {
    pub zf: f64,
    pub z1: f64,
    pub z2: f64,
    pub xt: f64,
    pub r: f64,
    pub front: f64,
    pub rear: f64,
    pub bed0: f64,
    pub bedy: f64,
    pub cab0: f64,
    pub cab1: f64,
    pub framey: f64,
    pub hoody: f64,
    pub hoodf: f64,
    pub fendy: f64,
    pub cowly: f64,
    pub rad: f64,
}

/// `M35_DIMS` (ZF / Z1 / Z2 the M35 spec's axles, XT half its track, R the 9.00-20 NDT tyre's radius).
pub fn m35_dims() -> M35Dims {
    let s = ngc_ground::wheeled::spec::m35();
    M35Dims {
        zf: s.axles[0].z,
        z1: s.axles[1].z,
        z2: s.axles[2].z,
        xt: s.dims.track / 2.0,
        r: ngc_ground::wheeled::tyre::tyre("9.00-20 NDT").r,
        front: -3.08,
        rear: 3.60,
        bed0: -0.20,
        bedy: 1.27,
        cab0: -1.84,
        cab1: -0.42,
        framey: 1.0,
        hoody: 1.73,
        hoodf: 1.67,
        fendy: 1.26,
        cowly: 1.74,
        rad: -2.88,
    }
}

/// The variant options: `cover` 'canvas' | 'bows' | 'off', `ring` (the M36 ring mount with an M2), `seats` 'down' | 'up',
/// `screen` (absent; 'down' folds the windshield), bumper codes and registration number.
#[derive(Clone, Debug, PartialEq)]
pub struct M35Opts {
    pub cover: String,
    pub ring: bool,
    pub seats: String,
    pub screen: Option<String>,
    pub bumper: String,
    pub number: String,
}

impl Default for M35Opts {
    fn default() -> Self {
        M35Opts {
            cover: "canvas".into(),
            ring: false,
            seats: "down".into(),
            screen: None,
            bumper: "2-504 FA  HQ-12".into(),
            number: "USA 4C6620".into(),
        }
    }
}

/// One wheel station: `corner<id>` (travel), its steering group, `hub<id>` (spins) with one or two tyres.
#[derive(Clone, Debug)]
pub struct M35Wheel {
    pub corner: ObjId,
    pub steer_g: ObjId,
    pub wm: ObjId,
    pub tyres: Vec<ObjId>,
    pub side: f64,
}

/// A solid axle: its beam and differential (re-drawn to the hubs each frame), the spec axle's wheels and z.
#[derive(Clone, Debug)]
pub struct AxleBeam {
    pub beam: ObjId,
    pub diff: ObjId,
    pub wheels: [usize; 2],
    pub z: f64,
}

/// What `buildM35Mesh` returns.
#[derive(Clone, Debug)]
pub struct M35 {
    pub model: Model,
    pub opts: M35Opts,
    /// `shell`: `cabTop.getObjectByName('cabCanvas')` (the cab roof canvas) and the rear window
    pub shell: Vec<ObjId>,
    pub wheels: Vec<M35Wheel>,
    pub axle_beams: Vec<AxleBeam>,
    pub props: Vec<ObjId>,
    pub screen: ObjId,
    pub cab_top: ObjId,
    pub bows: ObjId,
    pub cover: ObjId,
    pub seats: ObjId,
    /// the troop seats' pivots with their side
    pub seat_pivots: Vec<(ObjId, f64)>,
    pub ring: ObjId,
    pub m2: ObjId,
    pub spare: ObjId,
    pub canvases: Vec<CanvasTex>,
    pub charred: HashMap<ObjId, String>,
}

/// `buildM35Mesh(o)`
pub fn build_m35_mesh(o: impl FnOnce(&mut M35Opts)) -> M35 {
    let mut opts = M35Opts::default();
    o(&mut opts);
    let spec = ngc_ground::wheeled::spec::m35();
    let tt = ngc_ground::wheeled::tyre::tyre("9.00-20 NDT");
    let (r, tw) = (tt.r, tt.w);
    let d = m35_dims();
    let (z1, z2) = (d.z1, d.z2);
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "m35".into();
    let mut cv: Vec<CanvasTex> = Vec::new();
    let no = MatOpts::default();
    let v = Vector3::new;
    let od = mat(&mut md, pal::OD, &no);
    let od_d = mat(&mut md, pal::OD_DARK, &no);
    let black = mat(&mut md, pal::BLACK, &no);
    let _steel = mat(&mut md, pal::STEEL, &no);
    let steel_d = mat(&mut md, pal::STEEL_DARK, &no);
    let canvas = mat(&mut md, pal::CANVAS, &no);
    let canvas_d = mat(&mut md, pal::CANVAS_DARK, &no);
    let seat_m = mat(&mut md, pal::SEAT, &no);
    let tyre_m = mat(&mut md, pal::TYRE_WALL, &no);
    let rim_m = mat(&mut md, pal::OD_DARK, &no);
    let wood = mat(&mut md, 0x5a4c34, &no);
    let frame_m = mat(&mut md, 0x3a3f29, &no);
    let glass = glass_mat(&mut md, pal::GLASS, 0.28);
    let lamp_w = lamp_mat(&mut md, pal::LAMP_W, 0.15);
    let lamp_r = lamp_mat(&mut md, pal::LAMP_R, 0.3);
    let bo = mat(&mut md, pal::BLACKOUT, &no);
    let mut b = builder(Some(wear(0.55, 0.5, 0.3, 1.35, 0.75)));
    let mut rk = builder(Some(wear(0.4, 0.2, 0.3, 1.35, 0.75)));
    let mut ch = builder(Some(wear(0.6, 0.6, 0.4, 1.35, 0.75)));
    let bx = |w: f64, h: f64, dd: f64, x: f64, y: f64, z: f64| box_(w, h, dd, x, y, z, 0.0, 0.0, 0.0);

    // ------------------------------------------------------------------ chassis: frame rails, crossmembers, bumper
    for s in [-1.0, 1.0] {
        add(&md, &mut ch, bx(0.08, 0.25, 6.62, s * 0.44, 0.88, (d.front + 0.06 + d.rear - 0.02) / 2.0), &frame_m);
        add(&md, &mut ch, bx(0.012, 0.25, 6.62, s * 0.40, 0.88, (d.front + 0.06 + d.rear - 0.02) / 2.0), &frame_m);
    }
    for z in [-2.85, -1.6, -0.3, 0.6, 1.95, 3.2, 3.55] {
        add(&md, &mut ch, bx(0.84, 0.16, 0.10, 0.0, 0.88, z), &frame_m);
    }
    add(&md, &mut b, bx(2.30, 0.24, 0.16, 0.0, 0.78, d.front + 0.08), &od_d);
    add(&md, &mut b, bx(2.30, 0.03, 0.22, 0.0, 0.91, d.front + 0.11), &od);
    for s in [-1.0, 1.0] {
        let mut t = torus_geometry(0.07, 0.022, 6.0, 12.0, 2.0 * PI);
        t.rotate_y(PI / 2.0);
        t.translate(s * 0.62, 0.66, d.front);
        add(&md, &mut b, t, &steel_d);
        add(&md, &mut b, bx(0.08, 0.16, 0.16, s * 0.62, 0.72, d.front + 0.04), &steel_d);
    }
    // ------------------------------------------------------------------ radiator, brush guard, hood, cowl
    add(&md, &mut b, bx(0.92, 0.72, 0.16, 0.0, 1.28, d.rad + 0.14), &steel_d);
    for i in -5..=5 {
        add(&md, &mut b, bx(0.03, 0.66, 0.03, i as f64 * 0.08, 1.28, d.rad + 0.05), &black);
    }
    add(&md, &mut b, bx(1.02, 0.05, 0.06, 0.0, d.hoodf - 0.02, d.rad + 0.02), &od_d);
    add(&md, &mut b, bx(1.02, 0.05, 0.06, 0.0, 0.95, d.rad + 0.02), &od_d);
    for i in -5..=5 {
        add(&md, &mut b, bx(0.025, d.hoodf - 0.97, 0.025, i as f64 * 0.09, (d.hoodf + 0.93) / 2.0, d.rad), &od_d);
    }
    for s in [-1.0, 1.0] {
        add(&md, &mut b, bx(0.05, d.hoodf - 0.92, 0.06, s * 0.51, (d.hoodf + 0.93) / 2.0, d.rad + 0.02), &od_d);
    }
    let hood_p = [
        [d.rad + 0.04, d.hoodf + 0.03],
        [d.cab0 + 0.02, d.hoody + 0.04],
        [d.cab0 + 0.02, d.hoody + 0.08],
        [d.rad + 0.04, d.hoodf + 0.07],
    ];
    add(&md, &mut b, extrude_x(&hood_p, -0.42, 0.42), &od);
    add(
        &md,
        &mut b,
        bx(0.03, 0.03, -d.rad + d.cab0 - 0.1, 0.0, (d.hoodf + d.hoody) / 2.0 + 0.085, (d.rad + d.cab0) / 2.0),
        &steel_d,
    );
    for s in [-1.0, 1.0] {
        let (x0, x1) = if s > 0.0 { (0.45, 0.48) } else { (-0.48, -0.45) };
        add(
            &md,
            &mut b,
            extrude_x(
                &[[d.rad + 0.04, 1.05], [d.cab0 + 0.02, 1.05], [d.cab0 + 0.02, d.hoody], [d.rad + 0.04, d.hoodf]],
                x0,
                x1,
            ),
            &od,
        );
        add(
            &md,
            &mut b,
            tube(
                &[v(s * 0.455, d.hoodf + 0.015, d.rad + 0.05), v(s * 0.455, d.hoody + 0.015, d.cab0 + 0.03)],
                0.03,
                2,
                6,
                false,
            ),
            &od,
        );
        for k in 0..6 {
            add(&md, &mut b, bx(0.012, 0.035, 0.30, s * 0.485, 1.48 - k as f64 * 0.07, -2.25), &black);
        }
        add(&md, &mut b, bx(0.06, 0.05, 0.05, s * 0.46, 1.6, d.rad + 0.15), &steel_d);
    }
    add(&md, &mut b, bx(1.9, d.cowly - 1.1, 0.06, 0.0, (d.cowly + 1.1) / 2.0, d.cab0), &od);
    add(&md, &mut b, bx(1.96, 0.06, 0.09, 0.0, d.cowly, d.cab0 + 0.05), &od);
    for s in [-1.0, 1.0] {
        let (x0, x1) = if s > 0.0 { (0.97, 1.0) } else { (-1.0, -0.97) };
        add(&md, &mut b, extrude_x(&[[d.cab0, 1.12], [-1.46, 1.12], [-1.46, 1.79], [d.cab0, d.cowly]], x0, x1), &od);
    }
    // ------------------------------------------------------------------ front fenders, lights, steps
    for s in [-1.0, 1.0] {
        let (x0, x1) = if s > 0.0 { (0.46, 1.16) } else { (-1.16, -0.46) };
        let fy = d.fendy;
        add(
            &md,
            &mut b,
            extrude_x(
                &[
                    [-2.665, 0.94],
                    [-2.64, 1.10],
                    [-2.58, fy - 0.03],
                    [-2.50, fy],
                    [-1.56, fy],
                    [-1.47, fy - 0.05],
                    [-1.38, 0.82],
                    [-1.35, 0.62],
                    [-1.39, 0.62],
                    [-1.42, 0.80],
                    [-1.50, fy - 0.09],
                    [-1.56, fy - 0.04],
                    [-2.50, fy - 0.04],
                    [-2.56, fy - 0.07],
                    [-2.61, 1.09],
                    [-2.63, 0.94],
                ],
                x0,
                x1,
            ),
            &od,
        );
        add(&md, &mut b, bx(0.03, 0.07, 0.96, s * 1.15, fy - 0.035, -2.03), &od);
        add(&md, &mut b, bx(0.04, 0.12, 0.96, s * 0.5, fy - 0.06, -2.03), &od);
        let hx = s * 0.80;
        add(&md, &mut b, cyl_z(0.11, 0.12, hx, fy + 0.12, -2.58, 14.0, 0.11), &steel_d);
        add(&md, &mut b, cyl_z(0.095, 0.02, hx, fy + 0.12, -2.65, 14.0, 0.095), &lamp_w);
        for dx in [-0.13, 0.13] {
            add(&md, &mut b, rod(v(hx + dx, fy, -2.52), v(hx + dx, fy + 0.3, -2.64), 0.025, 6.0), &od_d);
        }
        add(&md, &mut b, rod(v(hx - 0.13, fy + 0.3, -2.64), v(hx + 0.13, fy + 0.3, -2.64), 0.025, 6.0), &od_d);
        add(&md, &mut b, bx(0.10, 0.07, 0.07, s * 1.02, fy + 0.06, -2.55), &bo);
        add(&md, &mut b, bx(0.30, 0.04, 0.42, s * 1.06, 0.56, -0.98), &steel_d);
        add(&md, &mut b, bx(0.03, 0.30, 0.42, s * 1.0, 0.70, -0.98), &steel_d);
    }
    add(&md, &mut b, bx(0.46, 0.48, 0.98, 0.90, 0.74, 0.02), &od);
    let cap = mat(&mut md, 0x8a1a12, &no);
    add(&md, &mut b, cyl_y(0.05, 0.06, 0.90, 1.01, 0.30, 10.0, 0.05), &cap);
    for z in [-0.36, 0.40] {
        add(&md, &mut b, bx(0.5, 0.04, 0.05, 0.90, 0.99, z), &steel_d);
    }
    add(&md, &mut b, bx(0.48, 0.42, 0.88, -0.88, 0.88, -0.9), &od);
    add(&md, &mut b, bx(0.48, 0.34, 0.66, 0.88, 0.86, -1.0), &od);
    // ------------------------------------------------------------------ cab
    let floor = mat(&mut md, 0x3c4129, &no); // floorMat(): the module's lazily made mat(0x3c4129) (= the M151's floor)
    add(&md, &mut b, bx(1.96, 0.04, d.cab1 - d.cab0 - 0.04, 0.0, 1.15, (d.cab0 + d.cab1) / 2.0), &floor);
    add(
        &md,
        &mut b,
        extrude_x(&[[d.cab0 + 0.02, 1.15], [d.cab0 + 0.02, 1.5], [-1.5, 1.17], [-1.5, 1.15]], -0.97, 0.97),
        &floor,
    );
    for s in [-1.0, 1.0] {
        add(&md, &mut b, bx(0.04, 0.62, 0.98, s * 0.99, 1.47, -0.97), &od);
        add(&md, &mut b, bx(0.05, 0.14, 1.36, s * 0.985, 1.09, -1.05), &od);
        add(&md, &mut b, bx(0.04, 0.04, 0.98, s * 1.0, 1.79, -0.97), &od_d);
        add(&md, &mut b, bx(0.03, 0.10, 0.04, s * 1.02, 1.6, -0.58), &steel_d);
        add(&md, &mut b, bx(0.035, 0.12, 0.08, s * 1.0, 1.3, -1.43), &steel_d);
        add(&md, &mut b, bx(0.035, 0.12, 0.08, s * 1.0, 1.65, -1.43), &steel_d);
    }
    add(&md, &mut b, bx(1.96, 0.84, 0.05, 0.0, 1.57, d.cab1), &od);
    add(&md, &mut b, bx(1.7, 0.10, 0.48, 0.0, 1.40, -0.75), &seat_m);
    add(&md, &mut b, box_(1.7, 0.46, 0.08, 0.0, 1.68, -0.5, 0.12, 0.0, 0.0), &seat_m);
    add(&md, &mut b, bx(0.06, 0.45, 0.06, 0.0, 1.68, -0.48), &steel_d);
    // ------------------------------------------------------------------ behind the cab: spare wheel, exhaust stack
    let wkey = WheelKey { r, w: tw, rim: Some("truck"), tread: Some("ndt"), rim_r: None, studs: None };
    let spare = mk::wheel_mesh(&mut md, g, &wkey, 1.0, &tyre_m, &rim_m);
    rot(&mut md, spare, |e| e.y = PI / 2.0);
    pos(&mut md, spare, -0.55, 1.62, d.cab1 + 0.2);
    md.graph[spare].name = "spare".into();
    add(&md, &mut b, bx(0.08, 0.9, 0.08, -0.55, 1.4, d.cab1 + 0.32), &steel_d);
    let mut xb = builder(Some(wear(0.55, 0.0, 0.3, 1.35, 0.35)));
    let (sx, sz) = (1.08, -1.55);
    add(&md, &mut xb, cyl_y(0.055, 1.5, sx, 1.93, sz, 10.0, 0.055), &steel_d);
    let od_dark = mat(&mut md, pal::OD_DARK, &no);
    add(&md, &mut xb, cyl_y(0.09, 0.85, sx, 1.75, sz, 10.0, 0.09), &od_dark);
    add(
        &md,
        &mut xb,
        tube(&[v(sx, 2.66, sz), v(sx, 2.74, sz - 0.03), v(sx, 2.78, sz - 0.12)], 0.055, 6, 8, false),
        &steel_d,
    );
    {
        let st = md.add_group(g, "exhaustStack");
        build(&mut md, &mut xb, st, "m35Stack");
    }
    add(&md, &mut b, rod(v(sx, 1.2, sz), v(0.6, 1.0, -1.95), 0.08, 8.0), &steel_d);
    // ------------------------------------------------------------------ cargo bed
    let (bz0, bz1) = (d.bed0, d.rear - 0.02);
    let (bl, bzc) = (bz1 - bz0, (bz0 + bz1) / 2.0);
    add(&md, &mut b, bx(2.44, 0.06, bl, 0.0, d.bedy, bzc), &od);
    for k in 0..8 {
        add(&md, &mut b, bx(2.44, 0.07, 0.07, 0.0, d.bedy - 0.065, bz0 + 0.2 + k as f64 * (bl - 0.4) / 7.0), &od_d);
    }
    add(&md, &mut b, bx(2.44, 0.12, 0.08, 0.0, d.bedy - 0.12, bz1 - 0.04), &od_d);
    for s in [-1.0, 1.0] {
        add(&md, &mut b, bx(0.05, 0.40, bl, s * 1.2, d.bedy + 0.2, bzc), &od);
        add(&md, &mut b, bx(0.07, 0.04, bl, s * 1.21, d.bedy + 0.41, bzc), &od_d);
        for k in 0..=7 {
            add(
                &md,
                &mut b,
                bx(0.07, 0.40, 0.05, s * 1.225, d.bedy + 0.2, bz0 + 0.05 + k as f64 * (bl - 0.1) / 7.0),
                &od_d,
            );
        }
        for yy in [1.98, 2.22] {
            add(&md, &mut rk, bx(0.05, 0.08, bl - 0.1, s * 1.19, yy, bzc), &wood);
        }
        for k in 0..=7 {
            add(&md, &mut rk, bx(0.06, 0.62, 0.06, s * 1.19, 1.98, bz0 + 0.05 + k as f64 * (bl - 0.1) / 7.0), &od_d);
        }
        add(&md, &mut b, bx(0.36, 0.04, 2.25, s * 0.98, 1.22, (z1 + z2) / 2.0), &od);
        add(&md, &mut b, bx(0.30, 0.42, 0.012, s * 0.98, 0.78, z2 + 0.68), &black);
    }
    add(&md, &mut b, bx(2.44, 0.84, 0.05, 0.0, d.bedy + 0.42, bz0 - 0.02), &od);
    for k in -3..=3 {
        add(&md, &mut b, bx(0.06, 0.84, 0.03, k as f64 * 0.33, d.bedy + 0.42, bz0 + 0.02), &od_d);
    }
    add(&md, &mut b, bx(2.36, 0.46, 0.05, 0.0, d.bedy + 0.24, bz1), &od);
    for k in -3..=3 {
        add(&md, &mut b, bx(0.05, 0.46, 0.04, k as f64 * 0.33, d.bedy + 0.24, bz1 + 0.03), &od_d);
    }
    for s in [-1.0, 1.0] {
        add(
            &md,
            &mut b,
            rod(v(s * 1.17, d.bedy + 0.46, bz1 - 0.02), v(s * 1.17, d.bedy + 0.30, bz1 + 0.05), 0.012, 0.0),
            &steel_d,
        );
        add(&md, &mut b, bx(0.18, 0.12, 0.08, s * 0.95, 0.98, bz1 + 0.05), &steel_d);
        add(&md, &mut b, bx(0.06, 0.06, 0.012, s * 0.98, 0.99, bz1 + 0.095), &lamp_r);
        add(&md, &mut b, bx(0.05, 0.06, 0.012, s * 0.90, 0.99, bz1 + 0.095), &bo);
        add(&md, &mut b, bx(0.40, 0.04, 0.12, s * 0.55, 0.72, bz1 + 0.1), &steel_d);
    }
    add(&md, &mut b, bx(0.22, 0.2, 0.08, 0.0, 0.82, bz1 + 0.06), &steel_d);
    {
        let mut t = torus_geometry(0.06, 0.02, 6.0, 12.0, PI * 1.5);
        t.rotate_y(PI / 2.0);
        t.translate(0.0, 0.78, bz1 + 0.16);
        add(&md, &mut b, t, &steel_d);
    }
    // ------------------------------------------------------------------ running gear (static parts)
    for s in [-1.0, 1.0] {
        add(&md, &mut ch, bx(0.07, 0.08, 1.35, s * 0.44, 0.72, d.zf), &steel_d);
        add(&md, &mut ch, bx(0.07, 0.04, 1.1, s * 0.44, 0.67, d.zf), &steel_d);
        add(&md, &mut ch, bx(0.18, 0.24, 0.30, s * 0.46, 0.8, (z1 + z2) / 2.0), &steel_d);
        add(&md, &mut ch, cyl_x(0.08, 0.22, s * 0.52, 0.72, (z1 + z2) / 2.0, 12.0, 0.08), &steel_d);
        add(&md, &mut ch, bx(0.08, 0.10, 1.55, s * 0.62, 0.72, (z1 + z2) / 2.0), &steel_d);
    }
    // ------------------------------------------------------------------ markings
    for s in [-1.0, 1.0] {
        let st = decal(&mut md, &mut cv, g, mk::star_tex(false), 0.48, 0.48, 0.92);
        pos(&mut md, st, s * 1.022, 1.47, -0.97);
        rot(&mut md, st, |e| e.y = s * PI / 2.0);
        let n = decal(&mut md, &mut cv, g, stencil(&opts.number), 0.62, 0.12, 0.92);
        pos(&mut md, n, s * 0.486, 1.55, -2.3);
        rot(&mut md, n, |e| e.y = s * PI / 2.0);
    }
    let hs = decal(&mut md, &mut cv, g, mk::star_tex(false), 0.55, 0.55, 0.92);
    rot(&mut md, hs, |e| e.x = -PI / 2.0 + 0.045);
    pos(&mut md, hs, 0.0, 1.848, -2.15);
    {
        let codes: Vec<String> = opts.bumper.split("  ").map(str::to_string).collect();
        for (k, x) in [(0usize, -0.62), (1, 0.62)] {
            let t = codes.get(k).cloned().unwrap_or_default();
            let dd = decal(&mut md, &mut cv, g, stencil(&t), 0.62, 0.11, 0.92);
            pos(&mut md, dd, x, 0.78, d.front - 0.005);
            rot(&mut md, dd, |e| e.y = PI);
        }
    }
    {
        let dd = decal(&mut md, &mut cv, g, stencil(&opts.bumper.replacen("  ", "   ", 1)), 1.0, 0.13, 0.92);
        pos(&mut md, dd, 0.0, d.bedy + 0.24, bz1 + 0.06);
    }
    build(&mut md, &mut b, g, "m35Body");
    build(&mut md, &mut ch, g, "m35Chassis");
    build(&mut md, &mut rk, g, "m35Racks");

    // ------------------------------------------------------------------ windshield and the cab top
    let screen = md.add_group(g, "windshield");
    pos(&mut md, screen, 0.0, d.cowly + 0.02, d.cab0 + 0.04);
    let mut sb = builder(Some(wear(0.4, 0.0, 0.25, 99.0, 0.35)));
    let (sw, sh) = (1.9, 0.43);
    add(&md, &mut sb, bx(sw, 0.04, 0.04, 0.0, 0.0, 0.0), &od);
    add(&md, &mut sb, bx(sw, 0.04, 0.04, 0.0, sh, 0.0), &od);
    for x in [-sw / 2.0, 0.0, sw / 2.0] {
        add(&md, &mut sb, bx(0.04, sh, 0.04, x, sh / 2.0, 0.0), &od);
    }
    for x in [-0.5, 0.5] {
        add(&md, &mut sb, rod(v(x, sh - 0.03, -0.02), v(x + 0.25, sh - 0.33, -0.03), 0.012, 0.0), &black);
    }
    add(&md, &mut sb, bx(0.2, 0.14, 0.02, -sw / 2.0 - 0.18, sh * 0.6, 0.03), &steel_d);
    add(&md, &mut sb, rod(v(-sw / 2.0, sh * 0.6, 0.0), v(-sw / 2.0 - 0.1, sh * 0.6, 0.02), 0.02, 0.0), &steel_d);
    add(&md, &mut sb, bx(0.2, 0.14, 0.02, sw / 2.0 + 0.18, sh * 0.6, 0.03), &steel_d);
    add(&md, &mut sb, rod(v(sw / 2.0, sh * 0.6, 0.0), v(sw / 2.0 + 0.1, sh * 0.6, 0.02), 0.02, 0.0), &steel_d);
    sb.wear = None;
    build(&mut md, &mut sb, screen, "shieldFrame");
    for x in [-sw / 4.0, sw / 4.0] {
        let gp = md.add_mesh(screen, "", plane_geometry(sw / 2.0 - 0.06, sh - 0.05, 1.0, 1.0), &glass);
        pos(&mut md, gp, x, sh / 2.0, 0.0);
    }
    let cab_top = md.add_group(g, "cabTop");
    let mut cb = builder(Some(wear(0.3, 0.0, 0.4, 99.0, 0.35)));
    add(
        &md,
        &mut cb,
        extrude_x(
            &[
                [d.cab0 + 0.02, 2.22],
                [-1.35, 2.30],
                [-0.6, 2.40],
                [d.cab1 + 0.05, 2.40],
                [d.cab1 + 0.05, 2.36],
                [-0.6, 2.36],
                [-1.35, 2.26],
                [d.cab0 + 0.02, 2.18],
            ],
            -1.0,
            1.0,
        ),
        &canvas,
    );
    add(&md, &mut cb, bx(1.96, 0.42, 0.02, 0.0, 2.18, d.cab1 + 0.03), &canvas_d);
    for s in [-1.0, 1.0] {
        let (x0, x1) = if s > 0.0 { (0.99, 1.01) } else { (-1.01, -0.99) };
        add(
            &md,
            &mut cb,
            extrude_x(
                &[
                    [d.cab0 + 0.04, d.cowly - 0.03],
                    [d.cab1 + 0.03, 1.76],
                    [d.cab1 + 0.03, 2.37],
                    [-0.6, 2.37],
                    [-1.35, 2.27],
                    [d.cab0 + 0.04, 2.19],
                ],
                x0,
                x1,
            ),
            &canvas_d,
        );
    }
    for (z, y) in [(d.cab0 + 0.05, 2.2), (d.cab1 + 0.02, 2.38)] {
        for s in [-1.0, 1.0] {
            add(&md, &mut cb, rod(v(s * 0.99, d.cowly, z), v(s * 0.99, y, z), 0.03, 6.0), &steel_d);
        }
    }
    let cab_meshes = build(&mut md, &mut cb, cab_top, "cabCanvas");
    let rear_glass = glass_mat(&mut md, 0x8899a0, 0.35);
    let rw = md.add_mesh(cab_top, "", plane_geometry(0.6, 0.18, 1.0, 1.0), &rear_glass);
    pos(&mut md, rw, 0.0, 2.2, d.cab1 + 0.045);
    rot(&mut md, rw, |e| e.y = PI);

    // ------------------------------------------------------------------ bed cover: bows + canvas
    let bows = md.add_group(g, "bows");
    let cover = md.add_group(g, "cover");
    let mut bb = builder(None);
    let mut kb = builder(Some(wear(0.3, 0.0, 0.45, 99.0, 0.35)));
    let (y_top, nb) = (spec.dims.h, 5);
    for k in 0..nb {
        let z = bz0 + 0.12 + k as f64 * (bl - 0.24) / (nb - 1) as f64;
        add(
            &md,
            &mut bb,
            tube(
                &[
                    v(-1.2, 2.25, z),
                    v(-1.2, y_top - 0.25, z),
                    v(-1.0, y_top - 0.04, z),
                    v(1.0, y_top - 0.04, z),
                    v(1.2, y_top - 0.25, z),
                    v(1.2, 2.25, z),
                ],
                0.02,
                18,
                5,
                false,
            ),
            &steel_d,
        );
    }
    add(&md, &mut bb, bx(0.04, 0.04, bl - 0.2, 0.0, y_top - 0.03, bzc), &steel_d);
    build(&mut md, &mut bb, bows, "bowSteel");
    let prof =
        [[-1.25, 1.62], [-1.25, y_top - 0.24], [-1.02, y_top], [1.02, y_top], [1.25, y_top - 0.24], [1.25, 1.62]];
    for i in 0..prof.len() - 1 {
        let ([x0, y0], [x1, y1]) = (prof[i], prof[i + 1]);
        let (l, a) = (m::hypot(&[x1 - x0, y1 - y0]), m::atan2(y1 - y0, x1 - x0));
        let mut p = bx(l, 0.02, bl + 0.04, 0.0, 0.0, 0.0);
        p.rotate_z(a);
        p.translate((x0 + x1) / 2.0, (y0 + y1) / 2.0, bzc);
        add(&md, &mut kb, p, &canvas);
    }
    let end =
        |y0: f64| [[-1.24, y0], [1.24, y0], [1.24, y_top - 0.24], [1.02, y_top], [-1.02, y_top], [-1.24, y_top - 0.24]];
    add(&md, &mut kb, extrude_z(&end(1.63), bz0 - 0.03, bz0 - 0.01), &canvas_d);
    add(&md, &mut kb, extrude_z(&end(2.35), bz1 + 0.01, bz1 + 0.03), &canvas_d);
    add(&md, &mut kb, cyl_x(0.07, 2.4, 0.0, 2.32, bz1 + 0.05, 10.0, 0.07), &canvas);
    for k in 0..9 {
        let z = bz0 + 0.2 + k as f64 * 0.45;
        add(&md, &mut kb, rod(v(-1.262, 1.64, z), v(-1.262, 1.50, z), 0.012, 0.0), &black);
    }
    for k in 0..9 {
        let z = bz0 + 0.2 + k as f64 * 0.45;
        add(&md, &mut kb, rod(v(1.262, 1.64, z), v(1.262, 1.50, z), 0.012, 0.0), &black);
    }
    build(&mut md, &mut kb, cover, "bedCanvas");
    let cs = decal(&mut md, &mut cv, cover, mk::stencil_tex("U.S. ARMY", 512, 96, "#e2dfcf"), 1.2, 0.22, 0.92);
    pos(&mut md, cs, 1.252, 2.55, 1.6);
    rot(&mut md, cs, |e| e.y = PI / 2.0);

    // ------------------------------------------------------------------ troop seats
    let seats = md.add_group(g, "troopSeats");
    let mut seat_pivots = Vec::new();
    for s in [-1.0, 1.0] {
        let piv = md.add_group(seats, "");
        pos(&mut md, piv, s * 1.13, d.bedy + 0.42, bzc);
        md.add_mesh(piv, "", bx(0.34, 0.04, bl - 0.3, -s * 0.17, 0.0, 0.0), &wood);
        for k in 0..5 {
            md.add_mesh(
                piv,
                "",
                bx(0.03, 0.42, 0.03, -s * 0.3, -0.21, -bl / 2.0 + 0.3 + k as f64 * (bl - 0.6) / 4.0),
                &steel_d,
            );
        }
        seat_pivots.push((piv, s));
    }

    // ------------------------------------------------------------------ M36 ring mount over the cab with an M2
    let ring = md.add_group(g, "ringMount");
    let mut rb = builder(Some(wear(0.25, 0.0, 0.25, 99.0, 0.35)));
    let rc = [0.48, 2.62, -0.95];
    {
        let mut t = torus_geometry(0.52, 0.035, 6.0, 32.0, 2.0 * PI);
        t.rotate_x(PI / 2.0);
        t.translate(rc[0], rc[1], rc[2]);
        add(&md, &mut rb, t, &od_d);
    }
    for (dx, dz) in [(-0.45, -0.3), (0.45, -0.3), (-0.45, 0.3), (0.45, 0.3)] {
        add(
            &md,
            &mut rb,
            rod(v(rc[0] + dx, rc[1], rc[2] + dz), v(rc[0] + dx * 1.1, 1.85, rc[2] + dz * 1.3), 0.05, 6.0),
            &od_d,
        );
    }
    rb.wear = None;
    build(&mut md, &mut rb, ring, "ringSteel");
    let m2 = md.add_group(ring, "m2");
    pos(&mut md, m2, rc[0], rc[1] + 0.12, rc[2] - 0.52);
    let mut mb = builder(None);
    let gm = mat(&mut md, 0x1e201e, &no);
    add(&md, &mut mb, bx(0.10, 0.12, 0.16, 0.0, 0.0, 0.0), &gm);
    build(&mut md, &mut mb, m2, "m2gun");
    {
        let can = mat(&mut md, pal::OD, &no);
        let gun =
            mggeo::build_m2hb(&mut md, m2, &GunMats { metal: gm.clone(), dark: Some(gm.clone()), can: Some(can) });
        pos(&mut md, gun.group, 0.0, 0.07, 0.05);
    }

    // ------------------------------------------------------------------ wheels and solid axles
    let wheels: Vec<M35Wheel> = spec
        .wheels
        .iter()
        .map(|w| {
            let side = sign(w.x);
            let corner = md.add_group(g, &format!("corner{}", w.id));
            pos(&mut md, corner, w.x, r, w.z);
            let steer_g = md.add_group(corner, "");
            let wm = md.add_group(steer_g, &format!("hub{}", w.id));
            let ks: &[f64] = if w.dual { &[-1.0, 1.0] } else { &[0.0] };
            let tyres = ks
                .iter()
                .enumerate()
                .map(|(j, &k)| {
                    let tyre = mk::wheel_mesh(&mut md, wm, &wkey, side, &tyre_m, &rim_m);
                    md.graph[tyre].name =
                        format!("{}{}", w.id, if w.dual { if j > 0 { "-outer" } else { "-inner" } } else { "-single" });
                    md.graph[tyre].position.x = side * k * (tw + 0.035) / 2.0;
                    tyre
                })
                .collect();
            md.add_mesh(corner, "", cyl_x(0.13, 0.12, -side * 0.12, 0.0, 0.0, 12.0, 0.13), &steel_d);
            if w.front {
                md.add_mesh(corner, "", sphere(0.12, -side * 0.22, 0.0, 0.0, 10.0, 8.0), &steel_d);
            }
            M35Wheel { corner, steer_g, wm, tyres, side }
        })
        .collect();
    let mut axle_beams = Vec::new();
    for a in &spec.axles {
        let beam = md.add_mesh(g, "axleBeam", box_geometry(1.0, 0.13, 0.13), &steel_d);
        let mut dg = sphere(0.2, 0.0, 0.0, 0.0, 12.0, 8.0);
        dg.scale(1.0, 0.85, 1.0);
        let diff = md.add_mesh(g, "axleDiff", dg, &steel_d);
        axle_beams.push(AxleBeam { beam, diff, wheels: a.wheels, z: a.z });
    }
    md.add_mesh(g, "transferCase", bx(0.36, 0.3, 0.34, 0.0, 0.78, -0.55), &steel_d);
    let props: Vec<ObjId> = spec
        .axles
        .iter()
        .map(|_| {
            let mut pg = cylinder_geometry_with(CylinderParams {
                radius_top: 0.04,
                radius_bottom: 0.04,
                height: 1.0,
                radial_segments: 8.0,
                ..Default::default()
            });
            pg.rotate_x(PI / 2.0);
            md.add_mesh(g, "propShaft", pg, &steel_d)
        })
        .collect();

    let shell = vec![cab_meshes[0], rw];
    let mut api = M35 {
        model: md,
        opts,
        shell,
        wheels,
        axle_beams,
        props,
        screen,
        cab_top,
        bows,
        cover,
        seats,
        seat_pivots,
        ring,
        m2,
        spare,
        canvases: cv,
        charred: HashMap::new(),
    };
    api.set_variant(|_| {});
    let rest = Look { wheels: vec![Default::default(); api.wheels.len()], ..Look::default() };
    api.animate(&rest);
    api
}

impl M35 {
    /// `setVariant(v)`: the cover and bows, the ring mount, the troop seats (folded up against the racks: rotation.z
    /// -s 1.5), the windshield (folded: rotation.x -1.5).
    pub fn set_variant(&mut self, v: impl FnOnce(&mut M35Opts)) {
        v(&mut self.opts);
        let md = &mut self.model;
        md.graph[self.cover].visible = self.opts.cover == "canvas";
        md.graph[self.bows].visible = self.opts.cover != "off";
        md.graph[self.ring].visible = self.opts.ring;
        let up = self.opts.seats == "up";
        for &(p, s) in &self.seat_pivots {
            rot(md, p, |e| e.z = if up { -s * 1.5 } else { 0.0 });
        }
        let down = self.opts.screen.as_deref() == Some("down");
        rot(md, self.screen, |e| e.x = if down { -1.5 } else { 0.0 });
    }

    /// `animate(look)`: per wheel the corner's height (travel, a flat tyre 0.1 m), steer and spin; each solid axle's
    /// beam between its two hubs (0.25 m inboard), its differential (0.18 m right on the front axle); each propeller
    /// shaft from the transfer case to its differential (`lookAt` the differential: a WORLD point in three, see the JS
    /// defect in the findings).
    pub fn animate(&mut self, look: &Look) {
        let r = ngc_ground::wheeled::tyre::tyre("9.00-20 NDT").r;
        let md = &mut self.model;
        for (i, w) in self.wheels.iter().enumerate() {
            let Some(l) = look.wheels.get(i) else { continue };
            md.graph[w.corner].position.y = r + l.dy - l.flat * 0.1;
            rot(md, w.steer_g, |e| e.y = -l.steer);
            rot(md, w.wm, |e| e.x = -l.spin);
        }
        for ab in &self.axle_beams {
            let l = md.graph[self.wheels[ab.wheels[0]].corner].position;
            let rr = md.graph[self.wheels[ab.wheels[1]].corner].position;
            let a = Vector3::new(l.x + 0.25, l.y, l.z);
            let b = Vector3::new(rr.x - 0.25, rr.y, rr.z);
            let p = a.add(b).multiply_scalar(0.5);
            md.graph[ab.beam].position = p;
            md.graph[ab.beam].scale.x = a.distance_to(b);
            rot(md, ab.beam, |e| e.z = m::atan2(b.y - a.y, b.x - a.x));
            md.graph[ab.diff].position = p;
            md.graph[ab.diff].position.x += if ab.z < 0.0 { 0.18 } else { 0.0 };
        }
        for (k, &p) in self.props.iter().enumerate() {
            let d = md.graph[self.axle_beams[k].diff].position;
            let a = Vector3::new(0.02, 0.78, -0.55);
            md.graph[p].position = a.add(d).multiply_scalar(0.5);
            md.graph.look_at(p, d); // JS defect carried: `d` is in the model frame, lookAt reads a world point
            md.graph[p].scale = Vector3::new(1.0, 1.0, a.distance_to(d));
        }
    }

    /// `charModel(group, on)`
    pub fn char_model(&mut self, on: bool) {
        let root = self.model.root;
        mk::char_model(&mut self.model, root, on, &mut self.charred);
    }
}
