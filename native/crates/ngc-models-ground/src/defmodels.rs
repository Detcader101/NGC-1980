//! `game/js/units/defence/models.js`: the air-defence unit models, each with the userData contract brain.js and
//! war.js read (`yaw` traverses about y, `pitch` elevates about x under it, `spin` barrel clusters, `radar` /
//! `dish`, `muzzles` / `cells` / `lens` in the pitch frame, `vents` in the yaw frame, the tell `lamp`, the hidden
//! muzzle `flashes`, the `team` material war.js recolours, the LANCE's `glow` and fin material, the height `h`).
//!
//! - [`build_vads`] (M163 VADS on this crate's M741A1 carrier), [`build_shilka`] (ZSU-23-4), [`build_talon`] (the RW
//!   TALON truck, or its deck-pedestal mount), [`build_lance`] (the RW-5 LANCE laser turret); `buildCIWS` /
//!   `buildSparrow` are ngc-models-naval's (`defence::build_ciws` / `build_sparrow`), wrapped by [`build_defence`]
//!   with the SA-2 site ([`crate::sams::build_sa2_site`]).
//! - Module state kept: `SEED` (each model's bake seed is `SEED++`, process-wide, shared with ngc-models-naval's two
//!   builders: `defkit::next_seed`; `defkit::reset_seed` for a fresh module).
//!
//! The behaviour (aiming, firing, the radar sweep) is ngc-war's (`defence::brain`, `rig`): these are the models it
//! moves, by the handles in [`DefModel`].

use crate::armorloft::{Prof, lathe, loft_geo, p as lp, pc, rbox};
use crate::defkit::{self as kit, BakeOpts, DefKit, Mat, Paint, Stats, paint};
use crate::m113model::{ApcLook, build_m113_mesh};
use crate::modelkit::CanvasTex;
use ngc_core::jsmath as m;
use ngc_core::three::{Color, ObjId, Quaternion, Vector3};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry, shape_geometry};
use ngc_geo::loftkit::{StationParams, TAU, pl, station_list};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    BoxParams, SphereParams, box_geometry_with, circle_geometry, plane_geometry, sphere_geometry_with,
};
use ngc_geo::{Blending, BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// models.js `P`: the shared paints.
pub mod pnt {
    use super::{Paint, paint};
    pub const OD: Paint = paint(0x4b5132, 1.0, 1.0, 1.0);
    pub const OD_DARK: Paint = paint(0x3a3f28, 1.0, 1.0, 1.0);
    pub const SOV_GREEN: Paint = paint(0x4f5a38, 1.0, 1.0, 1.0);
    pub const SOV_DARK: Paint = paint(0x3b4429, 1.0, 1.0, 1.0);
    pub const TRACK: Paint = paint(0x2b2a27, 0.6, 1.0, 0.0);
    pub const RUBBER: Paint = paint(0x1c1c1b, 0.4, 1.0, 0.0);
    pub const STEEL: Paint = paint(0x55585a, 0.8, 1.0, 1.0);
    pub const GUN: Paint = paint(0x232425, 0.5, 0.0, 1.0);
    pub const BLACK: Paint = paint(0x151617, 0.3, 0.0, 1.0);
    pub const STENCIL: Paint = paint(0xd8d6c8, 0.2, 0.3, 0.0);
    pub const RED: Paint = paint(0xa0281e, 0.4, 0.0, 1.0);
    pub const SKIN: Paint = paint(0xb98e6c, 0.2, 0.0, 0.0);
    pub const HELMET: Paint = paint(0x46492f, 0.5, 0.0, 1.0);
    pub const RW_GREEN: Paint = paint(0x4d553a, 1.0, 1.0, 1.0);
    pub const RW_DARK: Paint = paint(0x30352a, 1.0, 1.0, 1.0);
    pub const RW_SAND: Paint = paint(0x8a7d5c, 1.0, 1.0, 1.0);
    pub const GLASS: Paint = paint(0x1c2a33, 0.1, 0.0, 0.0);
    pub const CERAMIC: Paint = paint(0xd3d1c9, 0.35, 0.6, 0.4);
    pub const COMPOSITE: Paint = paint(0x2a2d31, 0.4, 0.4, 1.0);
    pub const LENS_DARK: Paint = paint(0x0d1418, 0.1, 0.0, 0.0);
}
use pnt as pp;

/// A built air-defence model and its userData contract.
pub struct DefModel {
    pub model: Model,
    /// `type`: 'vads' | 'shilka' | 'ciws' | 'sparrow' | 'talon' | 'lance' | 'sa2'
    pub kind: &'static str,
    pub yaw: ObjId,
    pub pitch: ObjId,
    pub spin: Vec<ObjId>,
    pub radar: Option<ObjId>,
    pub dish: Option<ObjId>,
    pub muzzles: Vec<Vector3>,
    /// (cover, launch point in the pitch frame)
    pub cells: Vec<(ObjId, Vector3)>,
    pub lamp: ObjId,
    pub flashes: Vec<ObjId>,
    /// the team material's key
    pub team: String,
    /// the LANCE's seams and lens (`glow`) and radiator fins (`finM`)
    pub glow: Option<String>,
    pub fin_m: Option<String>,
    pub lens: Option<Vector3>,
    pub vents: Vec<Vector3>,
    pub h: f64,
    /// the VADS's carrier (the M741A1 hull model) as grafted: its root here
    pub carrier: Option<ObjId>,
    /// the canvases its materials name (the VADS carrier's stencils)
    pub canvases: Vec<CanvasTex>,
    /// `userData.stats` after the bake
    pub stats: Stats,
}

impl DefModel {
    /// The canvas textures (the VADS carrier's stencils; none for the others), in creation order.
    pub fn canvas_names(&self) -> Vec<String> {
        crate::canvas::names(&self.canvases)
    }
    /// The named canvas (static).
    pub fn draw_canvas(&self, name: &str, measure: &ngc_canvas::Measure) -> Option<ngc_canvas::Tape> {
        crate::canvas::draw_seeded(&self.canvases, name, measure)
    }
}

/// `teamMat(side)`: a new material.
fn team(k: &mut DefKit, side: u8) -> String {
    k.material("team", kit::team_mat(side))
}

/// `lampMat(c)` on a `SphereGeometry(r, 6, 4)` at (x, y, z) under `p`.
fn lamp(k: &mut DefKit, p: ObjId, r: f64, col: u32, x: f64, y: f64, z: f64) -> ObjId {
    let lm = k.material("lamp", kit::basic(col));
    let g = sphere_geometry_with(SphereParams {
        radius: r,
        width_segments: 6.0,
        height_segments: 4.0,
        phi_start: 0.0,
        phi_length: PI * 2.0,
        theta_start: 0.0,
        theta_length: PI,
    });
    let o = k.add(p, Mat::Key(&lm), g);
    k.at(o, x, y, z);
    o
}

/// `flash(p, x, y, z, s = 1)`: two crossed quads and a star, hidden until a round goes.
fn flash(k: &mut DefKit, p: ObjId, x: f64, y: f64, z: f64, s: f64) -> ObjId {
    let g = k.group(p, x, y, z);
    let mut sh = Shape::new();
    for i in 0..12 {
        let a = i as f64 / 12.0 * PI * 2.0;
        let r = (if i % 2 != 0 { 0.18 } else { 0.5 }) * s;
        if i == 0 {
            sh.move_to(m::cos(a) * r, m::sin(a) * r);
        } else {
            sh.line_to(m::cos(a) * r, m::sin(a) * r);
        }
    }
    let fm = k.material(
        "flash",
        Material {
            kind: MaterialKind::Basic,
            color: Color::from_hex(0xffd890 as f64),
            transparent: true,
            opacity: 0.95,
            blending: Blending::Additive,
            depth_write: false,
            side: Side::Double,
            ..Material::default()
        },
    );
    k.add(g, Mat::Key(&fm), shape_geometry(&sh, 12));
    for ry in [0.0, PI / 2.0] {
        let mut geo = plane_geometry(0.5 * s, 1.6 * s, 1.0, 1.0);
        geo.rotate_x(PI / 2.0);
        geo.translate(0.0, 0.0, -0.7 * s);
        let q = k.add(g, Mat::Key(&fm), geo);
        k.rot(q, |e| e.z = ry);
    }
    k.model.graph[g].visible = false;
    g
}

/// `rotary(p, len, rb, rc, { clamps = 2, housing = 0.22 })`: a six-barrel cluster along -z; the spinning group.
fn rotary(k: &mut DefKit, p: ObjId, len: f64, rb: f64, rc: f64, clamps: usize, housing: f64) -> ObjId {
    use Mat::Paint as Pt;
    let sp = k.group(p, 0.0, 0.0, 0.0);
    k.part(sp);
    for i in 0..6 {
        let a = i as f64 / 6.0 * PI * 2.0;
        k.cyl(sp, Pt(pp::GUN), rb, rb * 1.15, len, m::cos(a) * rc, m::sin(a) * rc, -len / 2.0, 'z', 6.0);
    }
    for kk in 0..clamps {
        let r = rc + rb * 1.6;
        k.cyl(sp, Pt(pp::STEEL), r, r, 0.06, 0.0, 0.0, -len * (kk + 1) as f64 / (clamps + 1) as f64, 'z', 10.0);
    }
    let r = rc + rb * 1.2;
    k.cyl(sp, Pt(pp::GUN), r, r, 0.05, 0.0, 0.0, -len + 0.06, 'z', 10.0); // muzzle clamp
    k.cyl(p, Pt(pp::GUN), housing, housing, 0.5, 0.0, 0.0, 0.2, 'z', 10.0); // the rotor housing (does not spin)
    sp
}

/// `tracks(p, {...})`'s options.
struct Tracks {
    xc: f64,
    w: f64,
    n: usize,
    r: f64,
    z_a: f64,
    z_b: f64,
    spr_z: f64,
    spr_y: f64,
    spr_r: f64,
    idl_z: f64,
    idl_y: f64,
    idl_r: f64,
    mat: Paint,
    wheel: Paint,
    rollers: usize,
}

/// `tracks(p, o)`: both sides; road wheels, sprocket, idler, the links as straight runs with grousers.
fn tracks(k: &mut DefKit, p: ObjId, o: &Tracks) {
    use Mat::Paint as Pt;
    for sd in [-1.0, 1.0] {
        let x = sd * o.xc;
        let (w, r) = (o.w, o.r);
        for i in 0..o.n {
            let z = o.z_a + (o.z_b - o.z_a) * i as f64 / (o.n - 1) as f64;
            k.cyl(p, Pt(pp::RUBBER), r, r, w * 0.82, x, r + 0.05, z, 'x', 12.0);
            k.cyl(p, Pt(o.wheel), r * 0.72, r * 0.72, w * 0.86, x, r + 0.05, z, 'x', 10.0);
            k.cyl(p, Pt(pp::STEEL), r * 0.22, r * 0.22, w * 0.92, x, r + 0.05, z, 'x', 6.0);
        }
        for i in 0..o.rollers {
            let z = o.z_a + (o.z_b - o.z_a) * (i as f64 + 0.5) / o.rollers as f64;
            k.cyl(p, Pt(pp::STEEL), 0.1, 0.1, w * 0.5, x, o.spr_y + o.spr_r * 0.55, z, 'x', 8.0);
        }
        // sprocket and idler, with the track wrapped round them
        k.cyl(p, Pt(o.mat), o.spr_r + 0.06, o.spr_r + 0.06, w, x, o.spr_y, o.spr_z, 'x', 12.0);
        k.cyl(p, Pt(pp::STEEL), o.spr_r * 0.85, o.spr_r * 0.85, w * 1.04, x, o.spr_y, o.spr_z, 'x', 9.0);
        for kk in 0..9 {
            let a = kk as f64 / 9.0 * PI * 2.0;
            k.bx(
                p,
                Pt(pp::GUN),
                w * 1.06,
                0.09,
                0.09,
                x,
                o.spr_y + m::sin(a) * o.spr_r * 0.9,
                o.spr_z + m::cos(a) * o.spr_r * 0.9,
                a,
                0.0,
                0.0,
            );
        }
        k.cyl(p, Pt(o.mat), o.idl_r + 0.06, o.idl_r + 0.06, w, x, o.idl_y, o.idl_z, 'x', 12.0);
        k.cyl(p, Pt(pp::STEEL), o.idl_r * 0.8, o.idl_r * 0.8, w * 1.04, x, o.idl_y, o.idl_z, 'x', 9.0);
        let run = |k: &mut DefKit, z0: f64, y0: f64, z1: f64, y1: f64, out: f64| {
            let l = m::hypot2(z1 - z0, y1 - y0);
            let a = m::atan2(y1 - y0, z1 - z0);
            k.bx(p, Pt(o.mat), w, 0.07, l, x, (y0 + y1) / 2.0, (z0 + z1) / 2.0, -a, 0.0, 0.0);
            let n = (l / 0.17).floor() as usize;
            for kk in 0..n {
                let t = (kk as f64 + 0.5) / n as f64;
                k.bx(
                    p,
                    Pt(pp::GUN),
                    w * 0.96,
                    0.045,
                    0.05,
                    x,
                    y0 + (y1 - y0) * t + m::cos(a) * out * 0.05,
                    z0 + (z1 - z0) * t - m::sin(a) * out * 0.05,
                    -a,
                    0.0,
                    0.0,
                );
            }
        };
        let [fz, fy, fr, rz, ry, rr] = if o.spr_z < o.idl_z {
            [o.spr_z, o.spr_y, o.spr_r, o.idl_z, o.idl_y, o.idl_r]
        } else {
            [o.idl_z, o.idl_y, o.idl_r, o.spr_z, o.spr_y, o.spr_r]
        };
        run(k, o.z_a, 0.035, o.z_b, 0.035, -1.0); // ground run
        run(k, fz + 0.02, fy - fr - 0.05, o.z_a, 0.035, -1.0);
        run(k, o.z_b, 0.035, rz - 0.02, ry - rr - 0.05, -1.0);
        run(k, fz, fy + fr + 0.05, rz, ry + rr + 0.05, 1.0); // top run
    }
}

/// `crewman(p, x, y, z, kit, helm, { soviet })`: torso, arms on the controls, head in a helmet.
#[allow(clippy::too_many_arguments)]
fn crewman(k: &mut DefKit, p: ObjId, x: f64, y: f64, z: f64, kt: Paint, helm: Paint, soviet: bool) -> ObjId {
    use Mat::Paint as Pt;
    let g = k.group(p, x, y, z);
    k.b(g, Pt(kt), 0.44, 0.55, 0.3, 0.0, 0.28, 0.0);
    k.bx(g, Pt(kt), 0.12, 0.4, 0.12, -0.25, 0.3, -0.12, 0.6, 0.0, 0.0);
    k.bx(g, Pt(kt), 0.12, 0.4, 0.12, 0.25, 0.3, -0.12, 0.6, 0.0, 0.0);
    k.b(g, Pt(pp::SKIN), 0.2, 0.22, 0.2, 0.0, 0.68, 0.0);
    if soviet {
        k.sphere(g, Pt(helm), 0.15, 0.0, 0.78, 0.01, 8.0, 5.0, PI * 2.0, PI / 2.0);
        k.b(g, Pt(helm), 0.34, 0.06, 0.3, 0.0, 0.75, 0.02); // padded tanker's helmet
    } else {
        k.sphere(g, Pt(helm), 0.17, 0.0, 0.76, 0.0, 9.0, 5.0, PI * 2.0, PI / 2.0);
        k.cyl(g, Pt(helm), 0.19, 0.19, 0.03, 0.0, 0.76, 0.0, 'y', 9.0); // M1 steel pot with its brim
    }
    g
}

/// `plate(p, m, prof, w, x0)`: a side profile [[z, y]...] extruded w thick along x, centred on x0, rolled edges.
fn plate(k: &mut DefKit, p: ObjId, mt: Paint, prof: &[[f64; 2]], w: f64, x0: f64) -> ObjId {
    let pts: Vec<ngc_core::three::Vector2> = prof.iter().map(|&[z, y]| ngc_core::three::Vector2::new(z, y)).collect();
    let sh = Shape::from_points(&pts);
    let mut g = extrude_geometry(
        &[&sh],
        &ExtrudeOptions {
            depth: w - 0.016,
            bevel_enabled: true,
            bevel_thickness: 0.008,
            bevel_size: Some(0.008),
            bevel_segments: 2,
            ..Default::default()
        },
    );
    g.rotate_y(-PI / 2.0);
    g.translate(x0 + w / 2.0 - 0.008, 0.0, 0.0);
    k.add(p, Mat::Paint(mt), g)
}

/// `mesh(p, m, geo)`
fn mesh(k: &mut DefKit, p: ObjId, mt: Paint, g: BufferGeometry) -> ObjId {
    k.add(p, Mat::Paint(mt), g)
}

fn tr(mut g: BufferGeometry, x: f64, y: f64, z: f64) -> BufferGeometry {
    g.translate(x, y, z);
    g
}
fn rx(mut g: BufferGeometry, a: f64) -> BufferGeometry {
    g.rotate_x(a);
    g
}

/// `finish(g, ud, opts)`: the bake with `seed: SEED++`.
fn finish(k: &mut DefKit, o: BakeOpts) -> Stats {
    let seed = kit::next_seed() as f64;
    k.bake(BakeOpts { seed, ..o })
}

#[allow(clippy::too_many_arguments)]
fn done(
    k: DefKit,
    kind: &'static str,
    yaw: ObjId,
    pitch: ObjId,
    lamp: ObjId,
    team: String,
    h: f64,
    stats: Stats,
) -> DefModel {
    DefModel {
        model: k.model,
        kind,
        yaw,
        pitch,
        spin: Vec::new(),
        radar: None,
        dish: None,
        muzzles: Vec::new(),
        cells: Vec::new(),
        lamp,
        flashes: Vec::new(),
        team,
        glow: None,
        fin_m: None,
        lens: None,
        vents: Vec::new(),
        h,
        carrier: None,
        canvases: Vec::new(),
        stats,
    }
}

const fn v3(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3 { x, y, z }
}

// =========================================================================== M163 VADS

/// `buildVADS(side = 1)`: the M741A1 carrier (this crate's M113 hull model, variant 'm741', codes 5-52ADA / A-23,
/// seed 4.1, dirt 0.8) with the one-man open turret: ring, sloped side shields, the gunner, the six-barrel M168 on the
/// left, the AN/VPS-2 radar pod on the right; baked smooth.
pub fn build_vads(side: u8) -> DefModel {
    use Mat::Paint as Pt;
    let mut k = DefKit::new();
    let g = k.model.root;
    let team = team(&mut k, side);
    let hull = k.group(g, 0.0, 0.0, 0.0);
    k.part(hull);
    let mut carrier = build_m113_mesh(4.1, 0.8, true, ("5-52ADA", "A-23"));
    carrier.animate(&ApcLook::default());
    let ids = ngc_models_naval::navkit::graft(&mut k.model, g, &carrier.model, &|key: &str| format!("m741.{key}"));
    let carrier_root = ids[&carrier.model.root];
    let (roof, rz) = (1.85, -0.02);
    // the team air-recognition panel on the rear deck (war.js recolours it by identity)
    k.b(hull, Mat::Key(&team), 0.9, 0.02, 0.6, -0.4, roof + 0.012, 1.4);
    let yaw = k.group(g, 0.0, roof, rz);
    k.part(yaw);
    mesh(
        &mut k,
        yaw,
        pp::OD,
        lathe(
            &[lp(0.0, 0.0), pc(0.85, 0.0), lp(0.85, 0.05), pc(0.81, 0.13), pc(0.78, 0.15), lp(0.0, 0.15)],
            36,
            0.0,
            TAU,
        ),
    );
    for sd in [-1.0, 1.0] {
        plate(&mut k, yaw, pp::OD, &[[-0.82, 0.05], [-0.14, 0.81], [0.74, 0.81], [0.74, 0.05]], 0.05, sd * 0.78); // side shields
    }
    mesh(&mut k, yaw, pp::OD, tr(rbox(1.6, 0.62, 0.05, 0.02), 0.0, 0.36, 0.72)); // rear plate of the tub
    mesh(&mut k, yaw, pp::STEEL, tr(rbox(0.5, 0.06, 0.4, 0.02), 0.15, 0.32, 0.3)); // the gunner's seat pan
    crewman(&mut k, yaw, 0.15, 0.32, 0.32, pp::OD, pp::HELMET, false);
    mesh(&mut k, yaw, pp::OD_DARK, tr(rbox(0.46, 0.34, 0.38, 0.06), 0.15, 0.62, -0.08)); // sight head
    k.bx(yaw, Pt(pp::GLASS), 0.36, 0.22, 0.03, 0.15, 0.68, -0.28, -0.2, 0.0, 0.0);
    let pitch = k.group(yaw, -0.32, 0.55, -0.2);
    k.part(pitch);
    k.cyl(pitch, Pt(pp::OD), 0.16, 0.16, 0.7, 0.0, 0.0, 0.0, 'x', 16.0); // trunnion
    mesh(&mut k, pitch, pp::OD_DARK, tr(rbox(0.46, 0.42, 0.9, 0.07), -0.08, -0.04, 0.25)); // feeder / receiver housing
    k.cyl(pitch, Pt(pp::OD_DARK), 0.34, 0.34, 0.5, -0.08, -0.22, 0.72, 'x', 20.0); // ammunition drum stub
    let sp = k.group(pitch, -0.08, 0.02, 0.1);
    let barrels = rotary(&mut k, sp, 1.52, 0.034, 0.09, 2, 0.2);
    let radar = k.group(pitch, 0.85, 0.12, -0.15);
    k.part(radar); // AN/VPS-2 range-only radar on the right
    mesh(&mut k, pitch, pp::OD, tr(rbox(0.4, 0.12, 0.12, 0.03), 0.6, 0.0, -0.1));
    mesh(
        &mut k,
        radar,
        pp::OD,
        rx(
            lathe(&[lp(0.0, -0.21), pc(0.27, -0.21), lp(0.27, -0.17), pc(0.24, -0.14), lp(0.24, 0.21)], 20, 0.0, TAU),
            -PI / 2.0,
        ),
    );
    mesh(
        &mut k,
        radar,
        pp::OD_DARK,
        rx(
            lathe(&[lp(0.24, 0.21), lp(0.235, 0.27), lp(0.2, 0.35), lp(0.12, 0.41), lp(0.0, 0.43)], 20, 0.0, TAU),
            -PI / 2.0,
        ),
    );
    let lmp = lamp(&mut k, yaw, 0.06, 0xffaa22, 0.15, 0.9, 0.05);
    let muz = -1.44;
    let fl = flash(&mut k, pitch, -0.08, 0.02, muz, 0.7);
    let stats = finish(&mut k, BakeOpts { smooth: true, ..BakeOpts::default() });
    let mut d = done(k, "vads", yaw, pitch, lmp, team, 2.66, stats);
    d.spin = vec![barrels];
    d.muzzles = vec![v3(-0.08, 0.02, muz)];
    d.flashes = vec![fl];
    d.carrier = Some(carrier_root);
    d.canvases = carrier.canvases.clone();
    d
}

// =========================================================================== ZSU-23-4

fn sp(t: f64, b: f64, w: f64, ym: f64, n_t: f64, n_b: f64, lean: f64) -> StationParams {
    StationParams { t, b, w, ym, n_t, n_b, lean, ..Default::default() }
}

/// `buildShilka(side = 1)`: lofted hull and turret, the running gear, the quad 23 mm in its cradle, the RPK-2 dish
/// on its mast; baked smooth.
pub fn build_shilka(side: u8) -> DefModel {
    use Mat::Paint as Pt;
    let mut k = DefKit::new();
    let g = k.model.root;
    let team = team(&mut k, side);
    let hull = k.group(g, 0.0, 0.0, 0.0);
    k.part(hull);
    let (roof, belly, f, r, sh) = (1.66, 0.40, -3.11, 3.39, 0.82);
    let top_h = [[f, 0.95], [f + 0.45, roof], [r - 0.08, roof], [r, roof - 0.2]];
    let low_h = [[f, 0.62], [f + 0.4, belly], [r - 0.45, belly], [r, 0.62]];
    let (ga, _) = loft_geo(
        |z| {
            let t = m::min(pl(&top_h, z) - 0.01, sh + 0.15);
            let b = pl(&low_h, z);
            sp(t, b, 1.05, b + 0.5 * (t - b), 10.0, 14.0, 0.0)
        },
        &station_list(&[[f + 0.004, f + 0.6, 0.04], [f + 0.6, r - 0.6, 0.5], [r - 0.6, r, 0.04]], &[]),
        32,
        true,
        None,
    );
    mesh(&mut k, hull, pp::SOV_GREEN, ga);
    let (gb, _) = loft_geo(
        |z| {
            let t = m::max(sh + 0.003, pl(&top_h, z));
            sp(t, sh, 1.5, m::min(sh + 0.03, (sh + t) / 2.0), 16.0, 20.0, 0.0)
        },
        &station_list(&[[f, f + 0.6, 0.03], [f + 0.6, r - 0.3, 0.5], [r - 0.3, r, 0.03]], &[]),
        40,
        true,
        None,
    );
    mesh(&mut k, hull, pp::SOV_GREEN, gb);
    tracks(
        &mut k,
        hull,
        &Tracks {
            xc: 1.24,
            w: 0.38,
            n: 6,
            r: 0.30,
            z_a: -1.92,
            z_b: 1.92,
            spr_z: 2.68,
            spr_y: 0.61,
            spr_r: 0.28,
            idl_z: -2.68,
            idl_y: 0.67,
            idl_r: 0.27,
            mat: pp::TRACK,
            wheel: pp::SOV_GREEN,
            rollers: 0,
        },
    );
    for sd in [-1.0, 1.0] {
        for (z, l) in [(-1.7, 1.0), (-0.4, 1.2), (1.0, 1.1)] {
            mesh(&mut k, hull, pp::SOV_DARK, tr(rbox(0.12, 0.5, l, 0.025), sd * 1.52, 1.18, z)); // boxes on the hull sides
        }
    }
    mesh(&mut k, hull, pp::SOV_DARK, tr(rbox(0.8, 0.12, 0.6, 0.03), -0.6, roof + 0.05, f + 0.75));
    mesh(
        &mut k,
        hull,
        pp::SOV_GREEN,
        tr(
            lathe(&[lp(0.0, 0.0), pc(0.3, 0.0), lp(0.3, 0.05), lp(0.24, 0.07), lp(0.0, 0.075)], 18, 0.0, TAU),
            -0.55,
            roof + 0.05,
            f + 0.85,
        ),
    ); // driver's hatch
    for sd in [-1.0, 1.0] {
        mesh(&mut k, hull, pp::STEEL, tr(rbox(0.2, 0.16, 0.12, 0.03), sd * 0.85, 1.12, f - 0.02));
        k.cyl(hull, Pt(pp::GLASS), 0.05, 0.05, 0.04, sd * 0.85, 1.12, f - 0.09, 'z', 12.0);
    }
    for i in 0..7 {
        mesh(&mut k, hull, pp::SOV_DARK, tr(rbox(1.6, 0.03, 0.06, 0.01), 0.0, roof + 0.02, 2.35 + i as f64 * 0.13)); // engine deck louvres
    }
    for sd in [-1.0, 1.0] {
        k.cyl(hull, Pt(pp::STEEL), 0.12, 0.12, 0.3, sd * 0.7, 0.85, r + 0.05, 'z', 14.0);
    }
    for sd in [-1.0, 1.0] {
        mesh(&mut k, hull, pp::SOV_DARK, tr(rbox(0.22, 0.42, 0.75, 0.04), sd * 1.25, roof + 0.21, 2.75)); // fuel drums / boxes
    }
    // turret: the big welded box, one loft along z
    let yaw = k.group(g, 0.0, roof, 0.2);
    k.part(yaw);
    let t_t = [
        [-2.05, 0.45],
        [-1.97, 0.70],
        [-1.2, 0.66],
        [-0.4, 0.78],
        [0.0, 0.89],
        [0.5, 0.88],
        [0.85, 0.66],
        [1.7, 0.52],
        [1.85, 0.30],
    ];
    let t_w = [[-2.05, 1.32], [-1.85, 1.45], [1.6, 1.45], [1.85, 1.34]];
    let (gt, _) = loft_geo(
        |z| sp(pl(&t_t, z), 0.05, pl(&t_w, z), 0.26, 9.0, 16.0, 0.10),
        &station_list(&[[-2.05, -1.8, 0.03], [-1.8, 1.6, 0.1], [1.6, 1.85, 0.03]], &[]),
        40,
        true,
        None,
    );
    mesh(&mut k, yaw, pp::SOV_GREEN, gt);
    for sd in [-1.0, 1.0] {
        mesh(&mut k, yaw, pp::SOV_DARK, tr(rbox(0.12, 0.45, 2.2, 0.03), sd * 1.5, 0.5, 0.3)); // side panniers
    }
    mesh(&mut k, yaw, pp::SOV_DARK, tr(rbox(1.6, 0.15, 0.8, 0.04), 0.0, 0.92, 0.6));
    for sd in [-1.0, 1.0] {
        mesh(
            &mut k,
            yaw,
            pp::SOV_GREEN,
            tr(
                lathe(&[lp(0.0, 0.0), pc(0.3, 0.0), lp(0.3, 0.06), lp(0.24, 0.09), lp(0.0, 0.095)], 18, 0.0, TAU),
                sd * 0.6,
                0.87,
                0.1,
            ),
        );
    }
    crewman(&mut k, yaw, -0.6, 0.62, 0.1, pp::SOV_DARK, pp::HELMET, true);
    for sd in [-1.0, 1.0] {
        for i in 0..3 {
            mesh(
                &mut k,
                yaw,
                pp::BLACK,
                tr(rbox(0.12, 0.09, 0.08, 0.015), sd * 0.6 + (i as f64 - 1.0) * 0.16, 1.02, -0.25),
            ); // periscopes
        }
    }
    mesh(&mut k, yaw, pp::BLACK, tr(rbox(0.7, 0.2, 0.12, 0.03), 0.55, 0.95, -0.55)); // optical sight box
    for sd in [-1.0, 1.0] {
        k.star(yaw, Pt(pp::RED), 0.24, sd * 1.565, 0.5, -0.6, sd * PI / 2.0, 0.0);
    }
    for sd in [-1.0, 1.0] {
        for kk in 0..3 {
            k.b(yaw, Pt(pp::STENCIL), 0.02, 0.24, 0.13, sd * 1.565, 0.52, 0.25 + kk as f64 * 0.2); // turret number
        }
    }
    k.b(yaw, Mat::Key(&team), 0.8, 0.02, 0.5, 0.5, 0.62, 1.3);
    // quad 23 mm in a recess at the front: the gun cradle pitches
    let pitch = k.group(yaw, 0.0, 0.65, -1.9);
    k.part(pitch);
    mesh(&mut k, pitch, pp::SOV_DARK, tr(rbox(1.6, 0.6, 0.6, 0.07), 0.0, 0.0, 0.15));
    k.cyl(pitch, Pt(pp::SOV_GREEN), 0.2, 0.2, 2.2, 0.0, -0.05, 0.2, 'x', 16.0);
    let (mut muzzles, mut flashes) = (Vec::new(), Vec::new());
    let bar = rx(
        lathe(
            &[
                lp(0.0, -0.05),
                pc(0.078, -0.05),
                pc(0.078, 0.85),
                lp(0.045, 0.9),
                lp(0.035, 1.0),
                pc(0.032, 2.04),
                pc(0.05, 2.06),
                pc(0.05, 2.28),
                pc(0.03, 2.28),
                lp(0.03, 2.12),
            ],
            14,
            0.0,
            TAU,
        ),
        -PI / 2.0,
    );
    for x in [-0.62, 0.62] {
        for y in [-0.12, 0.18] {
            mesh(&mut k, pitch, pp::GUN, tr(bar.clone(), x, y, 0.05));
            muzzles.push(v3(x, y, -2.28));
            flashes.push(flash(&mut k, pitch, x, y, -2.3, 0.55));
        }
    }
    // RPK-2 (Tobol) dish on its mast at the back of the turret
    let radar = k.group(yaw, 0.0, 0.85, 1.25);
    k.part(radar);
    mesh(
        &mut k,
        radar,
        pp::SOV_DARK,
        lathe(&[lp(0.0, 0.0), pc(0.16, 0.0), pc(0.12, 0.65), pc(0.1, 0.65), lp(0.0, 0.65)], 12, 0.0, TAU),
    );
    let dish = k.group(radar, 0.0, 0.82, 0.0);
    k.part(dish);
    {
        let mut pr: Vec<Prof> = Vec::new();
        for kk in 0..=8 {
            let rr = 0.5 * kk as f64 / 8.0;
            pr.push(lp(rr, 0.76 * rr * rr));
        }
        pr.push(pc(0.52, 0.2));
        pr.push(pc(0.5, 0.215));
        for kk in (0..=8).rev() {
            let rr = 0.48 * kk as f64 / 8.0;
            pr.push(lp(rr, 0.02 + 0.76 * rr * rr));
        }
        mesh(&mut k, dish, pp::SOV_GREEN, rx(lathe(&pr, 24, 0.0, TAU), -PI / 2.0));
    }
    k.cyl(dish, Pt(pp::STEEL), 0.025, 0.025, 0.5, 0.0, 0.0, -0.05, 'z', 6.0);
    k.cyl(dish, Pt(pp::SOV_DARK), 0.08, 0.08, 0.12, 0.0, 0.0, -0.32, 'z', 10.0); // feed horn
    for sd in [-1.0, 1.0] {
        let o = k.cyl(dish, Pt(pp::STEEL), 0.015, 0.015, 0.5, sd * 0.16, 0.0, -0.1, 'z', 6.0);
        k.rot(o, |e| e.y = sd * 0.5);
    }
    let lmp = lamp(&mut k, yaw, 0.07, 0xffaa22, -0.9, 1.0, 0.9);
    let stats = finish(&mut k, BakeOpts { smooth: true, ..BakeOpts::default() });
    let mut d = done(k, "shilka", yaw, pitch, lmp, team, 3.1, stats);
    d.radar = Some(radar);
    d.dish = Some(dish);
    d.muzzles = muzzles;
    d.flashes = flashes;
    d
}

// =========================================================================== RW TALON

/// `buildTalon(side = 2, { mount })`: the 8x8 truck with the combat module, or (`mount`) the module on a deck
/// pedestal.
pub fn build_talon(side: u8, mount: bool) -> DefModel {
    use Mat::Paint as Pt;
    let mut k = DefKit::new();
    let g = k.model.root;
    let team = team(&mut k, side);
    let body = k.group(g, 0.0, 0.0, 0.0);
    k.part(body);
    let iff = k.material("iff", kit::basic(0x7ff6ff));
    let i_f = Mat::Key(&iff);
    let wt = 2.55;
    if !mount {
        for sd in [-1.0, 1.0] {
            k.b(body, Pt(pp::RW_DARK), 0.18, 0.32, 9.0, sd * 0.5, 1.0, 0.2);
        }
        for z in [-3.35, -1.85, 1.55, 2.95] {
            for sd in [-1.0, 1.0] {
                let x = sd * (wt / 2.0 - 0.25);
                k.cyl(body, Pt(pp::RUBBER), 0.6, 0.6, 0.44, x, 0.6, z, 'x', 14.0);
                k.cyl(body, Pt(pp::RW_GREEN), 0.34, 0.34, 0.46, x, 0.6, z, 'x', 10.0);
                k.cyl(body, Pt(pp::STEEL), 0.1, 0.1, 0.48, x, 0.6, z, 'x', 6.0);
                for kk in 0..14 {
                    let a = kk as f64 / 14.0 * PI * 2.0;
                    k.bx(
                        body,
                        Pt(pp::RUBBER),
                        0.4,
                        0.05,
                        0.1,
                        x,
                        0.6 + m::sin(a) * 0.6,
                        z + m::cos(a) * 0.6,
                        a,
                        0.0,
                        0.0,
                    );
                }
                k.cyl(body, Pt(pp::RW_DARK), 0.1, 0.1, wt - 0.7, 0.0, 0.6, z, 'x', 6.0);
            }
        }
        for sd in [-1.0, 1.0] {
            k.b(body, Pt(pp::RW_GREEN), 0.5, 0.05, 2.4, sd * (wt / 2.0 - 0.25), 1.27, -2.6);
            k.b(body, Pt(pp::RW_GREEN), 0.5, 0.05, 2.3, sd * (wt / 2.0 - 0.25), 1.27, 2.25);
        }
        let (cz0, cz1) = (-4.75, -2.6);
        k.prism(body, Pt(pp::RW_GREEN), &[[cz0, 1.2], [cz0, 2.35], [cz0 + 0.15, 3.0], [cz1, 3.0], [cz1, 1.2]], wt, 0.0);
        k.bx(body, Pt(pp::GLASS), wt - 0.3, 0.6, 0.04, 0.0, 2.62, cz0 + 0.07, -0.2, 0.0, 0.0);
        for sd in [-1.0, 1.0] {
            k.b(body, Pt(pp::GLASS), 0.03, 0.55, 0.9, sd * (wt / 2.0 + 0.005), 2.55, cz0 + 0.65);
        }
        k.b(body, Pt(pp::RW_DARK), wt - 0.2, 0.08, 0.35, 0.0, 3.0, cz0 + 0.1); // sun visor
        k.b(body, Pt(pp::RW_DARK), wt - 0.4, 0.55, 0.05, 0.0, 1.75, cz0 - 0.02);
        for i in 0..6 {
            k.b(body, Pt(pp::BLACK), wt - 0.6, 0.04, 0.03, 0.0, 1.55 + i as f64 * 0.08, cz0 - 0.05);
        }
        k.b(body, Pt(pp::STEEL), wt + 0.05, 0.25, 0.25, 0.0, 1.15, cz0 - 0.1); // bumper
        for sd in [-1.0, 1.0] {
            k.b(body, Pt(pp::STENCIL), 0.3, 0.14, 0.03, sd * 0.95, 1.38, cz0 - 0.02);
            k.b(body, Pt(pp::BLACK), 0.04, 0.35, 0.22, sd * (wt / 2.0 + 0.25), 2.6, cz0 + 0.2);
            k.b(body, Pt(pp::STEEL), 0.3, 0.03, 0.03, sd * (wt / 2.0 + 0.12), 2.75, cz0 + 0.25);
        }
        for sd in [-1.0, 1.0] {
            for kk in 0..2 {
                k.b(body, Pt(pp::STEEL), 0.3, 0.04, 0.25, sd * (wt / 2.0 - 0.1), 1.0 + kk as f64 * 0.32, cz0 + 1.6);
            }
        }
        for [x, y, z, w, h, d] in [
            [1.28, 2.2, -4.1, 0.02, 0.45, 0.6],
            [-1.28, 2.5, -3.4, 0.02, 0.35, 0.8],
            [1.28, 1.8, -3.2, 0.02, 0.3, 0.5],
            [0.3, 3.01, -3.8, 0.9, 0.02, 0.5],
        ] {
            k.b(body, Pt(pp::RW_SAND), w, h, d, x, y, z);
        }
        // RUNAWAY refit: sensor pod on the cab roof, IFF strips, the stencil over a scraped old number
        let pod = k.group(body, 0.0, 3.0, -3.7);
        k.b(pod, Pt(pp::STEEL), 0.9, 0.08, 0.3, 0.0, 0.04, 0.0);
        k.cyl(pod, Pt(pp::CERAMIC), 0.22, 0.22, 0.25, 0.0, 0.25, 0.0, 'y', 8.0);
        k.sphere(pod, Pt(pp::CERAMIC), 0.25, 0.0, 0.42, 0.0, 10.0, 6.0, PI * 2.0, PI);
        k.sphere(pod, Pt(pp::LENS_DARK), 0.11, 0.0, 0.45, -0.18, 8.0, 5.0, PI * 2.0, PI);
        for sd in [-1.0, 1.0] {
            k.b(body, i_f, 0.02, 0.06, 1.7, sd * (wt / 2.0 + 0.01), 2.08, -3.7);
        }
        k.b(body, i_f, wt - 0.4, 0.05, 0.02, 0.0, 2.05, cz0 - 0.03);
        for sd in [-1.0, 1.0] {
            k.b(body, Pt(pp::RW_SAND), 0.02, 0.35, 0.7, sd * (wt / 2.0 + 0.008), 1.6, -3.7);
            for [dy, dz, h, d] in [
                [0.06, -0.2, 0.18, 0.04],
                [0.0, -0.05, 0.05, 0.22],
                [-0.06, 0.12, 0.18, 0.04],
                [0.08, 0.22, 0.04, 0.12],
            ] {
                k.b(body, Pt(pp::STENCIL), 0.02, h, d, sd * (wt / 2.0 + 0.014), 1.6 + dy, -3.7 + dz);
            }
        }
        // equipment body behind the cab, fuel tanks, generator, ladders, jacks
        k.b(body, Pt(pp::RW_GREEN), wt - 0.1, 1.5, 2.6, 0.0, 2.0, -1.0);
        for sd in [-1.0, 1.0] {
            for i in 0..2 {
                k.b(body, Pt(pp::RW_DARK), 0.03, 1.1, 0.9, sd * (wt / 2.0 - 0.03), 2.05, -1.65 + i as f64 * 1.1);
            }
            k.b(body, Pt(pp::STEEL), 0.12, 0.4, 0.06, sd * (wt / 2.0 + 0.02), 2.0, -1.2);
        }
        for i in 0..6 {
            k.b(body, Pt(pp::BLACK), 0.04, 0.6, 0.08, -wt / 2.0 + 0.02, 2.0, -0.4 + i as f64 * 0.12 - 0.3); // generator louvres
        }
        for sd in [-1.0, 1.0] {
            k.cyl(body, Pt(pp::RW_DARK), 0.3, 0.3, 1.1, sd * 0.95, 1.05, -0.1, 'z', 10.0);
            k.b(body, Pt(pp::RW_DARK), 0.5, 0.4, 0.9, sd * 0.95, 1.0, 0.9);
        }
        k.b(body, Pt(pp::RW_GREEN), wt - 0.1, 0.5, 4.0, 0.0, 1.45, 2.2); // rear platform for the combat module
        for sd in [-1.0, 1.0] {
            for z in [0.4, 3.8] {
                k.cyl(body, Pt(pp::STEEL), 0.07, 0.07, 0.6, sd * 1.1, 1.0, z, 'y', 6.0);
                k.cyl(body, Pt(pp::STEEL), 0.2, 0.2, 0.06, sd * 1.1, 0.68, z, 'y', 8.0);
            }
        }
        k.b(body, Pt(pp::RW_DARK), 0.5, 0.05, 0.05, 0.9, 1.25, 4.3);
        for kk in 0..4 {
            k.b(body, Pt(pp::STEEL), 0.45, 0.04, 0.04, 0.9, 0.45 + kk as f64 * 0.22, 4.3); // ladder
        }
        for sd in [-1.0, 1.0] {
            k.b(body, Pt(pp::RED), 0.2, 0.08, 0.03, sd * 1.05, 1.4, 4.22);
        }
        k.b(body, Mat::Key(&team), 1.0, 0.02, 0.8, 0.0, 2.76, -1.0);
    } else {
        // a deck pedestal: armoured drum, cable trunk, a RUNAWAY sensor box, IFF band, deck plate with bolts
        k.cyl(body, Pt(pp::RW_DARK), 1.25, 1.4, 0.25, 0.0, 0.12, 0.0, 'y', 12.0);
        k.cyl(body, Pt(pp::RW_GREEN), 0.95, 1.1, 0.9, 0.0, 0.7, 0.0, 'y', 12.0);
        for i in 0..12 {
            let a = i as f64 / 12.0 * PI * 2.0;
            k.cyl(body, Pt(pp::STEEL), 0.05, 0.05, 0.08, m::cos(a) * 1.3, 0.27, m::sin(a) * 1.3, 'y', 5.0);
        }
        k.b(body, Pt(pp::RW_DARK), 0.35, 0.7, 0.4, 0.0, 0.55, 1.15);
        k.b(body, Pt(pp::CERAMIC), 0.4, 0.3, 0.35, 0.85, 0.85, 0.5);
        k.cyl(body, i_f, 1.11, 1.11, 0.05, 0.0, 1.0, 0.0, 'y', 12.0);
    }
    // combat module: rotating base, central body with the tracking radar face, a gun pair and a missile pack each side
    let yaw = k.group(g, 0.0, if mount { 1.15 } else { 1.7 }, if mount { 0.0 } else { 2.3 });
    k.part(yaw);
    k.cyl(yaw, Pt(pp::RW_DARK), 1.0, 1.05, 0.3, 0.0, 0.15, 0.0, 'y', 14.0);
    k.b(yaw, Pt(pp::RW_GREEN), 1.5, 1.4, 2.2, 0.0, 1.0, 0.2);
    k.b(yaw, Pt(pp::RW_DARK), 1.3, 0.1, 1.9, 0.0, 1.75, 0.25);
    for sd in [-1.0, 1.0] {
        k.b(yaw, Pt(pp::RW_DARK), 0.04, 0.8, 1.4, sd * 0.77, 1.0, 0.35);
    }
    for sd in [-1.0, 1.0] {
        k.b(yaw, i_f, 0.02, 0.05, 1.9, sd * 0.765, 1.55, 0.2);
    }
    // search radar: a flat panel on a short mast, spinning
    let radar = k.group(yaw, 0.0, 1.8, 0.7);
    k.part(radar);
    k.cyl(radar, Pt(pp::RW_DARK), 0.12, 0.15, 0.35, 0.0, 0.17, 0.0, 'y', 8.0);
    k.bx(radar, Pt(pp::RW_GREEN), 1.6, 0.85, 0.16, 0.0, 0.75, 0.0, -0.25, 0.0, 0.0);
    k.bx(radar, Pt(pp::BLACK), 1.45, 0.7, 0.02, 0.0, 0.77, -0.09, -0.25, 0.0, 0.0);
    k.b(radar, Pt(pp::CERAMIC), 0.25, 0.25, 0.25, 0.9, 0.45, 0.05);
    let pitch = k.group(yaw, 0.0, 1.05, -0.4);
    k.part(pitch);
    k.b(pitch, Pt(pp::RW_GREEN), 1.2, 0.95, 0.5, 0.0, 0.0, -0.6);
    k.b(pitch, Pt(pp::BLACK), 1.0, 0.75, 0.04, 0.0, 0.0, -0.87); // tracking radar face
    let dish = k.group(pitch, 0.0, 0.0, -0.9);
    k.part(dish);
    k.cyl(dish, Pt(pp::CERAMIC), 0.3, 0.3, 0.08, 0.0, 0.0, 0.0, 'z', 10.0);
    k.cyl(pitch, Pt(pp::RW_DARK), 0.16, 0.16, 3.0, 0.0, 0.0, 0.0, 'x', 10.0);
    let (mut muzzles, mut flashes, mut cells) = (Vec::new(), Vec::new(), Vec::new());
    for sd in [-1.0, 1.0] {
        k.b(pitch, Pt(pp::RW_DARK), 0.35, 0.4, 1.2, sd * 1.25, -0.35, 0.05);
        for dx in [-0.08, 0.08] {
            let x = sd * 1.25 + dx;
            k.cyl(pitch, Pt(pp::GUN), 0.045, 0.05, 2.1, x, -0.33, -1.6, 'z', 6.0);
            k.cyl(pitch, Pt(pp::BLACK), 0.065, 0.06, 0.25, x, -0.33, -2.68, 'z', 7.0);
            muzzles.push(v3(x, -0.33, -2.85));
            flashes.push(flash(&mut k, pitch, x, -0.33, -2.85, 0.6));
        }
        let (px, py) = (sd * 1.25, 0.4);
        for rr in 0..2 {
            for c in 0..3 {
                let x = px + (c as f64 - 1.0) * 0.2;
                let y = py + (rr as f64 - 0.5) * 0.22;
                k.cyl(pitch, Pt(pp::RW_GREEN), 0.095, 0.095, 2.6, x, y, -0.6, 'z', 8.0);
                let cm = k.material("cover", kit::lam(0x2c3324, None));
                let cover = k.add(pitch, Mat::Key(&cm), circle_geometry(0.085, 8.0, 0.0, PI * 2.0));
                k.rot(cover, |e| e.y = PI);
                k.at(cover, x, y, -1.91);
                cells.push((cover, v3(x, y, -2.0)));
            }
        }
        k.b(pitch, Pt(pp::RW_DARK), 0.7, 0.06, 2.4, px, py + 0.26, -0.6);
        k.b(pitch, Pt(pp::RW_DARK), 0.7, 0.06, 2.4, px, py - 0.26, -0.6);
    }
    let lmp = lamp(&mut k, yaw, 0.09, 0xff2a1a, 0.0, 1.86, -0.6);
    let stats = finish(&mut k, BakeOpts::default());
    let mut d = done(k, "talon", yaw, pitch, lmp, team, 3.9, stats);
    d.radar = Some(radar);
    d.dish = Some(dish);
    d.muzzles = muzzles;
    d.flashes = flashes;
    d.cells = cells;
    d
}

// =========================================================================== RW-5 LANCE

/// `strut(p, m, a, b, w, h)`: a box from point a to point b (in p's frame).
fn strut(k: &mut DefKit, p: ObjId, mt: Paint, a: [f64; 3], b: [f64; 3], w: f64, h: f64) -> ObjId {
    let d = Vector3::new(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let l = d.length();
    let o =
        k.add(p, Mat::Paint(mt), box_geometry_with(BoxParams { width: w, height: h, depth: l, ..Default::default() }));
    k.at(o, (a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0);
    k.model.graph[o].set_quaternion(Quaternion::from_unit_vectors(Vector3::new(0.0, 0.0, 1.0), d.normalize()));
    o
}

/// `buildLance(side = 2)`: the RW-5 laser turret: claw legs, plinth, the wedge torso on its glowing bearing, the
/// sensor head, the radiator fins (`vents`), the emitter (`lens`).
pub fn build_lance(side: u8) -> DefModel {
    use Mat::Paint as Pt;
    let mut k = DefKit::new();
    let g = k.model.root;
    let team = team(&mut k, side);
    let base = k.group(g, 0.0, 0.0, 0.0);
    k.part(base);
    let glow = k.material("glow", kit::basic(0x6fe8ff));
    let gl = Mat::Key(&glow);
    // three jointed claw legs, not quite evenly spaced
    for (a, reach) in [(0.5, 2.6), (2.55, 2.4), (4.35, 2.7)] {
        let leg = k.group(base, 0.0, 0.0, 0.0);
        k.rot(leg, |e| e.y = a);
        strut(&mut k, leg, pp::COMPOSITE, [0.55, 1.15, 0.0], [1.7, 1.45, 0.0], 0.32, 0.36); // upper arm
        strut(&mut k, leg, pp::COMPOSITE, [1.7, 1.45, 0.0], [reach, 0.18, 0.0], 0.26, 0.3); // fore arm
        strut(&mut k, leg, pp::CERAMIC, [0.6, 1.36, 0.0], [1.72, 1.66, 0.0], 0.4, 0.08); // armour plate on top
        k.cyl(leg, Pt(pp::CERAMIC), 0.2, 0.2, 0.44, 1.7, 1.45, 0.0, 'z', 6.0); // knee
        k.b(leg, Pt(pp::COMPOSITE), 0.75, 0.16, 0.6, reach + 0.1, 0.08, 0.0); // foot pad
        k.b(leg, Pt(pp::CERAMIC), 0.4, 0.1, 0.5, reach + 0.05, 0.2, 0.0);
        k.bx(leg, gl, 1.0, 0.03, 0.03, 1.15, 1.42, 0.2, 0.0, 0.0, 0.26);
    }
    k.cyl(base, Pt(pp::COMPOSITE), 0.7, 0.95, 1.55, 0.0, 0.78, 0.0, 'y', 6.0);
    k.cyl(base, Pt(pp::CERAMIC), 0.82, 0.78, 0.22, 0.0, 1.45, 0.0, 'y', 6.0);
    k.cyl(base, Pt(pp::CERAMIC), 0.86, 1.04, 0.5, 0.0, 0.32, 0.0, 'y', 6.0); // armoured skirt
    for i in 0..3 {
        let a = i as f64 / 3.0 * PI * 2.0 + 1.2;
        k.b(base, gl, 0.04, 0.7, 0.04, m::cos(a) * 0.86, 0.95, m::sin(a) * 0.86);
    }
    k.cyl(base, gl, 0.74, 0.74, 0.05, 0.0, 1.6, 0.0, 'y', 6.0); // the glowing bearing
    for [x, z] in [[0.45, 0.62], [-0.6, 0.3]] {
        k.b(base, Pt(pp::COMPOSITE), 0.25, 0.35, 0.2, x, 0.3, z); // conduit boxes
    }
    let yaw = k.group(g, 0.0, 1.62, 0.0);
    k.part(yaw);
    // torso: a wedge, sharp chin forward (-z), with a darker lower band
    k.prism(
        yaw,
        Pt(pp::CERAMIC),
        &[[-1.55, 0.45], [-1.15, 1.1], [-0.3, 1.5], [1.0, 1.45], [1.4, 0.95], [1.35, 0.15], [-0.9, 0.05]],
        1.5,
        0.0,
    );
    k.prism(yaw, Pt(pp::COMPOSITE), &[[-1.5, 0.4], [-1.32, 0.62], [1.37, 0.62], [1.34, 0.12], [-0.9, 0.02]], 1.6, 0.0);
    k.prism(yaw, Pt(pp::COMPOSITE), &[[-0.4, 1.5], [0.9, 1.45], [0.85, 1.62], [-0.2, 1.64]], 0.5, -0.15); // spine
    for z in [-0.7, 0.1, 0.8] {
        k.b(yaw, Pt(pp::COMPOSITE), 1.52, 0.03, 0.03, 0.0, 1.0, z); // panel lines
    }
    for sd in [-1.0, 1.0] {
        k.b(yaw, gl, 0.03, 0.03, 2.4, sd * 0.81, 0.64, 0.05);
    }
    k.bx(yaw, gl, 1.2, 0.03, 0.03, 0.0, 1.18, -1.2, -0.65, 0.0, 0.0);
    k.bx(yaw, Mat::Key(&team), 0.5, 0.02, 0.6, -0.4, 1.53, 0.4, 0.0, 0.0, 0.04);
    // RW-5 stencil glyph on the left flank (machine marks, not letters)
    for [dy, dz, h, d] in [
        [0.1, -0.25, 0.25, 0.05],
        [0.1, -0.12, 0.05, 0.22],
        [0.0, 0.05, 0.25, 0.05],
        [0.18, 0.18, 0.05, 0.18],
        [0.0, 0.3, 0.12, 0.05],
    ] {
        k.b(yaw, Pt(pp::STENCIL), 0.02, h, d, -0.76, 0.95 + dy, dz);
    }
    // sensor head on the left: angular, three lenses and a status point
    let sens = k.group(yaw, -0.95, 1.05, -0.75);
    k.prism_z(
        sens,
        Pt(pp::COMPOSITE),
        &[[-0.28, -0.3], [0.2, -0.32], [0.3, 0.1], [0.05, 0.35], [-0.3, 0.25]],
        0.75,
        0.0,
    );
    k.b(sens, Pt(pp::CERAMIC), 0.6, 0.08, 0.8, 0.0, 0.36, 0.02);
    for [x, y, r] in [[-0.05, 0.08, 0.13], [0.12, -0.15, 0.08], [-0.17, -0.17, 0.06]] {
        k.cyl(sens, Pt(pp::LENS_DARK), r, r, 0.06, x, y, -0.39, 'z', 10.0);
    }
    strut(&mut k, yaw, pp::COMPOSITE, [-0.75, 1.0, -0.6], [-0.95, 1.05, -0.75], 0.18, 0.18);
    // radiator stack on the back: fins glow red after a shot
    let fin_m = k.material("fin", kit::basic(0x2a2d31));
    let mut vents = Vec::new();
    k.b(yaw, Pt(pp::COMPOSITE), 1.2, 0.18, 0.9, 0.0, 1.52, 0.95);
    for i in 0..7 {
        let x = -0.54 + i as f64 * 0.18;
        k.b(yaw, Mat::Key(&fin_m), 0.05, 0.7, 0.85, x, 1.95, 0.95);
        vents.push(v3(x, 2.35, 0.95));
    }
    // emitter on the right: trunnion out of the torso, long faceted barrel, focusing head, lens
    let pitch = k.group(yaw, 1.05, 1.0, -0.45);
    k.part(pitch);
    k.cyl(pitch, Pt(pp::COMPOSITE), 0.3, 0.3, 0.6, -0.25, 0.0, 0.0, 'x', 8.0);
    k.cyl(pitch, Pt(pp::CERAMIC), 0.38, 0.38, 0.75, 0.0, 0.0, 0.35, 'z', 8.0); // breech / capacitor housing
    k.cyl(pitch, Pt(pp::COMPOSITE), 0.4, 0.34, 0.45, 0.0, 0.0, 0.95, 'z', 8.0);
    k.cyl(pitch, Pt(pp::COMPOSITE), 0.2, 0.25, 3.3, 0.0, 0.0, -1.65, 'z', 8.0); // tube
    for z in [-0.6, -1.25, -1.9, -2.55] {
        k.cyl(pitch, Pt(pp::CERAMIC), 0.29, 0.29, 0.32, 0.0, 0.0, z, 'z', 8.0);
        k.cyl(pitch, gl, 0.27, 0.27, 0.05, 0.0, 0.0, z - 0.2, 'z', 8.0);
    }
    k.cyl(pitch, Pt(pp::CERAMIC), 0.36, 0.26, 0.7, 0.0, 0.0, -3.5, 'z', 8.0); // focusing head
    k.cyl(pitch, Pt(pp::COMPOSITE), 0.37, 0.37, 0.12, 0.0, 0.0, -3.88, 'z', 8.0);
    k.b(pitch, Pt(pp::COMPOSITE), 0.1, 0.18, 2.6, 0.24, 0.17, -1.6); // conduit along the tube
    let lens = k.add(pitch, gl, circle_geometry(0.27, 16.0, 0.0, PI * 2.0));
    k.rot(lens, |e| e.y = PI);
    k.at(lens, 0.0, 0.0, -3.95);
    let lmp = lamp(&mut k, yaw, 0.06, 0x6fe8ff, -0.85, 1.48, -0.7);
    let stats = finish(&mut k, BakeOpts { mud_h: 0.6, ..BakeOpts::default() });
    let mut d = done(k, "lance", yaw, pitch, lmp, team, 4.0, stats);
    d.muzzles = vec![v3(0.0, 0.0, -4.0)];
    d.lens = Some(v3(0.0, 0.0, -4.0));
    d.vents = vents;
    d.glow = Some(glow);
    d.fin_m = Some(fin_m);
    d
}

// =========================================================================== the dispatcher

/// ngc-models-naval's mount as a [`DefModel`] (its stats counted here).
fn from_mount(mm: ngc_models_naval::defence::DefMount) -> DefModel {
    let mut k = DefKit::new();
    k.model = mm.model;
    let stats = k.stats();
    let mut d = done(k, mm.kind, mm.yaw, mm.pitch, mm.lamp, mm.team, mm.h, stats);
    d.spin = mm.spin;
    d.muzzles = mm.muzzles;
    d.cells = mm.cells;
    d.flashes = mm.flashes;
    d
}

/// `buildDefence(type, side)` (models.js `BUILD`): 'vads' | 'shilka' | 'ciws' | 'sparrow' | 'talon' | 'lance' |
/// 'talonm' (the TALON's deck mount) | 'lancem' | 'sa2' (the SA-2 site: [`crate::sams::build_sa2_site`]). `None` for
/// another key.
pub fn build_defence(kind: &str, side: u8) -> Option<DefModel> {
    Some(match kind {
        "vads" => build_vads(side),
        "shilka" => build_shilka(side),
        "ciws" => from_mount(ngc_models_naval::defence::build_ciws(side, None)),
        "sparrow" => from_mount(ngc_models_naval::defence::build_sparrow(side, None)),
        "talon" => build_talon(side, false),
        "lance" | "lancem" => build_lance(side),
        "talonm" => build_talon(side, true),
        "sa2" => crate::sams::build_sa2_site(side).into_def_model(),
        _ => return None,
    })
}
