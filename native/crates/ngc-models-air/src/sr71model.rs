//! `game/js/units/air/sr71model.js`: the SR-71A Blackbird (61-7964 of the 9th SRW, Beale AFB, August 1981), lofted
//! from the traced USAF three-view (crate::sr71geo), as data, with its three levels of detail (90 m / 420 m).
//!
//! [`build_sr71_model`] returns an [`Sr71`]; [`Sr71::animate`] is the JS `animate(A, dt, time, inside)`: elevons
//! (inboard and outboard), the all-moving canted fins, the inlet spikes, the gear (with its own `lastDown` state), the
//! canopies, the drag chute (stowed / deployed / jettisoned, inflating over 1.2 s: state kept as the JS keeps it), the
//! afterburners with shock diamonds, the lights (the beacon clock `beaconT` kept), the crew / cockpit visibility.
//!
//! Local frame: +x right, +y up, nose along -z, origin at the CG; ground at y = -G.Y_CG.

use crate::lod::{self, LodEntry};
use crate::meshkit::{self as k, CanvasTex, v};
use crate::sr71geo::{
    Elevon, G, Section, Sr71Geo, fin_geometry, fin_plan, fin_pt, h_lo, h_up, nac_y, nacelle_geometry, spike_geometry,
    to_y, to_z,
};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, ObjId, Quaternion, Vector3};
use ngc_geo::airkit;
use ngc_geo::curves::{CatmullRomCurve3, CurveType};
use ngc_geo::extrude::{capsule_geometry, tube_geometry};
use ngc_geo::gamemats::{self as gm, Detail, DetailSpec, Opts, Rk};
use ngc_geo::primitives::{
    ConeParams, CylinderParams, SphereParams, box_geometry, circle_geometry, cone_geometry_with, cylinder_geometry,
    cylinder_geometry_with, sphere_geometry, sphere_geometry_with, torus_geometry,
};
use ngc_geo::{BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// `SR71M`
pub struct Sr71M;
impl Sr71M {
    pub const L: f64 = G::LENGTH;
    pub const GROUND_Y: f64 = -G::Y_CG;
    pub fn eye() -> [f64; 3] {
        [0.0, to_y(2.58), to_z(5.95)]
    }
    pub fn eye_rso() -> [f64; 3] {
        [0.0, to_y(2.62), to_z(7.95)]
    }
    /// canopies: hinge (y, z), X0, X1
    pub fn canopy() -> [([f64; 2], f64, f64); 2] {
        [([to_y(2.70), to_z(6.85)], 5.25, 6.85), ([to_y(2.80), to_z(8.85)], 7.35, 8.85)]
    }
    pub fn nose_gear() -> [f64; 3] {
        [0.0, -G::Y_CG + G::GEAR_NOSE_R, to_z(G::GEAR_NOSE_X)]
    }
    pub fn main_gear() -> [f64; 3] {
        [G::GEAR_MAIN_BL, -G::Y_CG + G::GEAR_WHEEL_R, to_z(G::GEAR_MAIN_X)]
    }
    pub fn nac() -> [f64; 2] {
        [G::NAC_BL, to_y(nac_y(G::NAC_EXIT))]
    }
    pub fn exit_z() -> f64 {
        to_z(G::NAC_EXIT)
    }
    pub fn spike_tip_z() -> f64 {
        to_z(G::NAC_SPIKE_TIP)
    }
    pub const SPIKE_TRAVEL: f64 = G::NAC_SPIKE_TRAVEL;
    pub fn chute() -> [f64; 3] {
        [0.0, to_y(2.86), to_z(G::CHUTE_X)]
    }
}

const PAINT: u32 = 0x15171b;
const AIRD: Detail = k::detail(0.04, 0.05, 1.2, 0x5e6066, 0x6b6f76, 0.0, 0.22, 0x2c2d31);

/// What `animate(A, dt, time, inside)` reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Sr71Look {
    pub elev_l: f64,
    pub elev_r: f64,
    pub rud: f64,
    /// spike positions 0 forward .. 1 aft
    pub spike: [f64; 2],
    /// `A.gear ?? 1`
    pub gear: f64,
    pub on_ground: bool,
    pub strut: [f64; 3],
    pub steer: f64,
    pub wheel_rot: f64,
    pub canopy: f64,
    /// 'stowed' | 'deployed' | 'jettisoned'
    pub chute: String,
    /// per engine (n, ab); None: absent
    pub eng: Option<[(f64, f64); 2]>,
    /// `A.sigma ?? 1`
    pub sigma: f64,
    /// `A.lights !== false`
    pub lights: bool,
}

impl Default for Sr71Look {
    fn default() -> Self {
        Sr71Look {
            elev_l: 0.0,
            elev_r: 0.0,
            rud: 0.0,
            spike: [0.0, 0.0],
            gear: 1.0,
            on_ground: false,
            strut: [0.0; 3],
            steer: 0.0,
            wheel_rot: 0.0,
            canopy: 0.0,
            chute: "stowed".into(),
            eng: None,
            sigma: 1.0,
            lights: true,
        }
    }
}

/// One gear leg.
#[derive(Clone, Debug)]
pub struct Leg {
    pub pv: ObjId,
    pub axle: ObjId,
    pub wheels: Vec<ObjId>,
    pub fold_x: bool,
    pub fold_sign: f64,
    pub len: f64,
}

/// One afterburner.
#[derive(Clone, Debug)]
pub struct Burner {
    pub g: ObjId,
    pub core: ObjId,
    pub inner: ObjId,
    pub diamonds: Vec<ObjId>,
}

/// What `buildSR71Model` returns, with the state `animate` keeps.
pub struct Sr71 {
    pub model: Model,
    pub levels: [ObjId; 3],
    pub body: ObjId,
    pub walls: ObjId,
    pub tub: ObjId,
    pub crew: ObjId,
    pub canopies: [ObjId; 2],
    pub spikes: [ObjId; 2],
    pub burners: Vec<Burner>,
    pub elevons_out: [ObjId; 2],
    pub elevons_in: [ObjId; 2],
    /// the fin pivots and their canted axes
    pub fins: [(ObjId, Vector3); 2],
    pub gear_root: ObjId,
    pub legs: Vec<Leg>,
    pub wells: Vec<ObjId>,
    pub chute_door: ObjId,
    pub chute: ObjId,
    pub chute_can: ObjId,
    pub chute_risers: ObjId,
    pub lights: Vec<ObjId>,
    pub decals: ObjId,
    pub lods: Vec<LodEntry>,
    pub canvases: Vec<CanvasTex>,
    last_down: f64,
    chute_state: String,
    inflate: f64,
    beacon_t: f64,
}

fn v3(a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}
fn rot(md: &mut Model, o: ObjId, f: impl FnOnce(&mut Euler)) {
    let mut e = md.graph[o].rotation();
    f(&mut e);
    md.graph[o].set_rotation(e);
}

/// `decalMat(tex)`: the decal material (roughness 0.6, polygon offset -1 / -1)
fn decal_mat(md: &mut Model, tex: &str) -> String {
    let mut mat = gm::decal(
        Some(tex),
        &Opts {
            roughness: Some(0.6),
            polygon_offset_factor: Some(-1.0),
            polygon_offset_units: Some(-1.0),
            ..Opts::default()
        },
    );
    mat.key = String::new();
    md.add_material(mat)
}

/// `surfDecalGeo(f, nu = 12, nv = 4)`: a decal laid on a surface, f(u, v) -> [x, y, z]
fn surf_decal_geo(f: &dyn Fn(f64, f64) -> [f64; 3], nu: usize, nv: usize) -> BufferGeometry {
    let (mut pos, mut uv): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    let mut idx: Vec<u32> = Vec::new();
    for j in 0..=nv {
        for i in 0..=nu {
            pos.extend_from_slice(&f(i as f64 / nu as f64, j as f64 / nv as f64));
            uv.push(i as f64 / nu as f64);
            uv.push(j as f64 / nv as f64);
        }
    }
    let n1 = (nu + 1) as u32;
    for j in 0..nv as u32 {
        for i in 0..nu as u32 {
            let a = j * n1 + i;
            let b = a + 1;
            let d = a + n1;
            let c = d + 1;
            idx.extend_from_slice(&[a, b, d, b, c, d]);
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    g.set_attribute("uv", BufferAttribute::from_f64(&uv, 2));
    g.set_index(idx);
    g.compute_vertex_normals();
    g
}

/// `onBody(X, x, d = 0.006, top = true)`: a point on the centre body lifted d along the surface normal
fn on_body(sg: &Sr71Geo, xx: f64, x: f64, d: f64, top: bool) -> [f64; 3] {
    let s: Section = sg.section(xx);
    let h = if top { h_up(&s, x) } else { h_lo(&s, x) };
    let e = 0.01;
    let s2 = sg.section(xx);
    let h2 = if top { h_up(&s2, x + e) } else { h_lo(&s2, x + e) };
    let dx = 1.0;
    let dy = (h2 - h) / e;
    let l = m::hypot2(dx, dy);
    let sg_ = if top { 1.0 } else { -1.0 };
    [x - sg_ * dy / l * d, to_y(h) + sg_ * dx / l * d, to_z(xx)]
}

/// `xAtY(X, Y, side)`: the lateral x where the upper surface reaches height Y
fn x_at_y(sg: &Sr71Geo, xx: f64, y: f64, side: f64) -> f64 {
    let s = sg.section(xx);
    let (mut a, mut b) = (s.rb * 0.2, s.w);
    for _ in 0..30 {
        let mm = (a + b) / 2.0;
        if h_up(&s, mm) > y {
            a = mm;
        } else {
            b = mm;
        }
    }
    side * (a + b) / 2.0
}

fn canvas_list(serial: &str, short: &str) -> Vec<CanvasTex> {
    let c = |key: String, w: u32, h: u32, recipe: String| CanvasTex { key, width: w, height: h, recipe };
    let t = |s: &str, px: u32| format!("\"{s}\", bold {px}px sans-serif, #e9e9e2, centred, transparent background");
    vec![
        c("sr71usaf".into(), 1024, 128, t("U.S. AIR FORCE", 104)),
        c("sr71star".into(), 256, 128, "meshkit.js drawStarBar: the national insignia".into()),
        c(format!("sr71nac{short}"), 256, 128, t(short, 96)),
        c(format!("sr71ser{serial}"), 512, 128, t(serial, 100)),
    ]
}

/// `buildSR71Model({ serial = '17964' })`
pub fn build_sr71_model(serial: &str) -> Sr71 {
    let short = &serial[serial.len() - 3..];
    let sg = Sr71Geo::new();
    let mut md = Model::new();
    let root = md.root;
    md.graph[root].name = "sr71".into();
    let l0 = md.add_group(root, "lod0");
    let l1 = md.add_group(root, "lod1");
    let l2 = md.add_group(root, "lod2");
    let s0 = |o: Opts<'static>| Opts { flat_shading: Some(false), ..o };
    let role = |r: &'static str| Opts { rk: Rk::Role(r), ..Opts::default() };
    let paint = k::m_mat(
        &mut md,
        "paint",
        PAINT,
        &s0(Opts {
            shininess: Some(26.0),
            rk: Rk::Spec { role: Some("paint"), detail: DetailSpec::Preset(AIRD) },
            ..Opts::default()
        }),
    );
    let paint2 = k::m_mat(&mut md, "paint2", 0x1b1d22, &s0(Opts { shininess: Some(16.0), ..role("paint") }));
    let ti = k::m_mat(&mut md, "ti", 0x5b5a58, &s0(Opts { shininess: Some(40.0), ..role("metal") }));
    let burn = k::m_mat(&mut md, "burn", 0x3a3430, &s0(Opts { shininess: Some(30.0), ..role("grimy") }));
    let duct = k::m_mat(&mut md, "duct", 0x0b0c0e, &Opts { side: Some(Side::Back), ..role("dark") });
    let dark = k::m_mat(&mut md, "dark", 0x08090a, &role("dark"));
    let gear_m = k::m_mat(&mut md, "gear", 0xb9bbb8, &s0(Opts { shininess: Some(50.0), ..role("metal") }));
    let tyre = k::m_mat(&mut md, "tyre", 0x1c1c1c, &Opts { shininess: Some(4.0), ..role("rubber") });
    let well = k::m_mat(&mut md, "well", 0x3d3f3e, &role("dark"));
    let glass = k::glass_mat(&mut md, "glass", 0x7a98a8, 0.34);
    let frame = k::m_mat(&mut md, "frame", 0x1a1b1e, &s0(Opts::default()));

    // ---- LOD0: the full airframe
    let glass_at = |xx: f64, x: f64, y: f64| {
        let ax = x.abs();
        let post = ax < 0.035; // the centre post: `!(ax < 0.035)`
        if xx > 5.12 && xx < 5.95 && y > 2.48 && ax < 0.50 && !post {
            return true;
        }
        if xx > 6.05 && xx < 6.75 && y > 2.55 && ax > 0.17 && ax < 0.52 {
            return true;
        }
        if xx > 7.55 && xx < 8.25 && y > 2.62 && ax > 0.25 && ax < 0.50 {
            return true;
        }
        false
    };
    let inb_elevon = |xx: f64, x: f64| x.abs() > Elevon::IN_X0 && x.abs() < Elevon::IN_X1 && xx > Elevon::IN_HINGE;
    let body_x = Sr71Geo::body_x();
    let keep = |xx: f64, x: f64, _top: bool| !inb_elevon(xx, x);
    let body_g = sg.body_geometry(Some(&keep), Some(&glass_at), &body_x, 56);
    let body = k::mesh_multi(&mut md, body_g, &[&paint, &glass], l0, "fuselage");
    let wall_xs: Vec<f64> = body_x.iter().copied().filter(|&x| x > 3.3 && x < 10.7).collect();
    let keep_w = |xx: f64, _x: f64, _top: bool| xx > 3.4 && xx < 10.6;
    let wall_g = sg.body_geometry(Some(&keep_w), Some(&glass_at), &wall_xs, 56);
    let wm = k::m_mat(&mut md, "", 0x1d1f22, &Opts { side: Some(Side::Back), ..role("dark") });
    let inv = md.add_material(Material { kind: MaterialKind::Basic, visible: false, ..Material::default() });
    let walls = k::mesh_multi(&mut md, wall_g, &[&wm, &inv], l0, "cockpitWalls");
    md.graph[walls].visible = false;
    for [x0, x1, y] in [[5.1, 6.85, 2.50], [7.35, 8.85, 2.62]] {
        for s in [-1.0, 1.0] {
            let mut pts = Vec::new();
            let mut xx = x0;
            while xx <= x1 + 1e-6 {
                pts.push(v(x_at_y(&sg, xx, y, s), to_y(y) + 0.004, to_z(xx)));
                xx += 0.1;
            }
            let c = CatmullRomCurve3::new(pts, false, CurveType::Centripetal, 0.5);
            k::mesh(&mut md, tube_geometry(&c, 18, 0.018, 4, false), &frame, l0, "canopyFrame");
        }
    }
    let mut tg = box_geometry(0.9, 0.7, 3.4);
    tg.translate(0.0, to_y(2.25), to_z(6.9));
    let tub = k::mesh(&mut md, tg, &dark, l0, "cockpitTub");
    let crew = md.add_group(l0, "crew");
    let suit = k::m_mat(&mut md, "", 0xc9b07a, &role("fabric"));
    let helm = k::m_mat(&mut md, "", 0xe6e2d6, &s0(Opts { shininess: Some(60.0), ..Opts::default() }));
    let visor = k::m_mat(&mut md, "", 0xa07a2a, &Opts { shininess: Some(90.0), ..role("lamp") });
    for [xx, y] in [[6.05, 2.22], [8.0, 2.30]] {
        let mut t = capsule_geometry(0.2, 0.36, 3, 8.0);
        t.translate(0.0, to_y(y + 0.05), to_z(xx + 0.12));
        k::mesh(&mut md, t, &suit, crew, "torso");
        let mut h = sphere_geometry(0.17, 12.0, 9.0);
        h.translate(0.0, to_y(y + 0.42), to_z(xx));
        k::mesh(&mut md, h, &helm, crew, "helmet");
        let mut vg = sphere_geometry_with(SphereParams {
            radius: 0.15,
            width_segments: 10.0,
            height_segments: 6.0,
            phi_start: PI * 0.75,
            phi_length: PI * 0.5,
            theta_start: PI * 0.3,
            theta_length: PI * 0.32,
        });
        vg.translate(0.0, to_y(y + 0.42), to_z(xx - 0.03));
        k::mesh(&mut md, vg, &visor, crew, "visor");
    }
    let cps = Sr71M::canopy();
    let mut canopies = [l0; 2];
    for (kk, c) in cps.iter().enumerate() {
        let gg = md.add_group(l0, &format!("canopy{kk}"));
        md.graph[gg].position = v(0.0, c.0[0], c.0[1]);
        canopies[kk] = gg;
    }
    let mut pg = airkit::cyl_z(0.012, 0.045, G::X_NOSE + 0.05, 8.0, false);
    pg.translate(0.0, to_y(1.47), to_z(G::X_NOSE / 2.0));
    k::mesh(&mut md, pg, &ti, l0, "pitot");
    let mut spikes = [l0; 2];
    let mut burners = Vec::new();
    for (si, s) in [-1.0, 1.0].into_iter().enumerate() {
        k::mesh(&mut md, nacelle_geometry(s, 40), &paint2, l0, "nacelle");
        let lip_x = G::NAC_LIP;
        let lr = 0.80;
        let mut lg = torus_geometry(lr - 0.025, 0.028, 6.0, 40.0, PI * 2.0);
        lg.scale(G::NAC_RX / 0.88, G::NAC_RY / 0.88, 1.0);
        lg.translate(s * G::NAC_BL, to_y(nac_y(lip_x)), to_z(lip_x));
        k::mesh(&mut md, lg, &ti, l0, "cowlLip");
        let mut dg = airkit::cyl_z(lr - 0.05, 0.55, 3.2, 32.0, true);
        dg.scale(G::NAC_RX / 0.88, G::NAC_RY / 0.88, 1.0);
        dg.translate(s * G::NAC_BL, to_y(nac_y(lip_x + 1.6)), to_z(lip_x + 1.6));
        k::mesh(&mut md, dg, &duct, l0, "inletDuct");
        let mut fg = circle_geometry(0.56, 24.0, 0.0, 2.0 * PI);
        fg.translate(s * G::NAC_BL, to_y(nac_y(lip_x + 3.15)), to_z(lip_x + 3.15));
        k::mesh(&mut md, fg, &dark, l0, "compressorFace");
        let sp = md.add_group(l0, "spike");
        md.graph[sp].position = v(s * G::NAC_BL, to_y(nac_y(G::NAC_SPIKE_TIP)), to_z(G::NAC_SPIKE_TIP));
        rot(&mut md, sp, |e| e.x = -G::NAC_TILT);
        k::mesh(&mut md, spike_geometry(32.0), &paint2, sp, "spikeCone");
        spikes[si] = sp;
        let mut bg = cylinder_geometry_with(CylinderParams {
            radius_top: 0.3,
            radius_bottom: 0.42,
            height: 0.42,
            radial_segments: 24.0,
            height_segments: 1.0,
            open_ended: true,
            ..Default::default()
        });
        bg.rotate_x(PI / 2.0);
        bg.translate(0.0, 0.0, 1.13);
        let bm = k::m_mat(&mut md, "", 0x232428, &s0(Opts::default()));
        k::mesh(&mut md, bg, &bm, sp, "spikeBleed");
        let mut eg = airkit::cyl_z(0.84, 0.80, 0.45, 32.0, true);
        eg.translate(s * G::NAC_BL, to_y(nac_y(G::NAC_EXIT)), to_z(G::NAC_EXIT - 0.22));
        k::mesh(&mut md, eg, &burn, l0, "ejectorFlaps");
        let mut ng = airkit::cyl_z(0.62, 0.66, 1.0, 28.0, true);
        ng.translate(s * G::NAC_BL, to_y(nac_y(G::NAC_EXIT)), to_z(G::NAC_EXIT - 0.35));
        let nm = k::m_mat(&mut md, "", 0x2a2420, &Opts { side: Some(Side::Double), ..role("grimy") });
        k::mesh(&mut md, ng, &nm, l0, "nozzle");
        let mut bf = circle_geometry(0.60, 24.0, 0.0, 2.0 * PI);
        bf.rotate_y(PI);
        bf.translate(s * G::NAC_BL, to_y(nac_y(G::NAC_EXIT)), to_z(G::NAC_EXIT - 0.9));
        let bfm = k::m_mat(&mut md, "", 0x40342a, &role("grimy"));
        k::mesh(&mut md, bf, &bfm, l0, "burnerFace");
        let ab = md.add_group(l0, "burner");
        md.graph[ab].position = v(s * G::NAC_BL, to_y(nac_y(G::NAC_EXIT)), to_z(G::NAC_EXIT));
        rot(&mut md, ab, |e| e.x = -G::NAC_TILT);
        let mut cg = airkit::cyl_z(0.58, 0.20, 6.5, 20.0, true);
        cg.translate(0.0, 0.0, 3.2);
        let cm = k::add_m(&mut md, "", 0xffb070);
        let core = k::mesh(&mut md, cg, &cm, ab, "burnerFlame");
        let mut ig = airkit::cyl_z(0.42, 0.05, 4.0, 16.0, true);
        ig.translate(0.0, 0.0, 2.0);
        let im = k::add_m(&mut md, "", 0xdde8ff);
        let inner = k::mesh(&mut md, ig, &im, ab, "burnerCore");
        let mut dms = Vec::new();
        for kk in 0..6 {
            let mut d = sphere_geometry(0.3, 12.0, 8.0);
            d.scale(1.0, 1.0, 1.5);
            d.translate(0.0, 0.0, 0.9 + kk as f64 * 1.05);
            let dmm = k::add_m(&mut md, "", 0xffd0a0);
            dms.push(k::mesh(&mut md, d, &dmm, ab, "shockDiamond"));
        }
        burners.push(Burner { g: ab, core, inner, diamonds: dms });
    }
    // outer wings and elevons
    let mut elevons_out = [l0; 2];
    let mut elevons_in = [l0; 2];
    for (si, s) in [-1.0, 1.0].into_iter().enumerate() {
        k::mesh(&mut md, sg.wing_geometry(s, 0.0, Elevon::OUT_XI, G::NAC_BL, sg.wing_tip, 34, 18), &paint, l0, "wing");
        k::mesh(
            &mut md,
            sg.wing_geometry(s, Elevon::OUT_XI, 1.0, G::NAC_BL, Elevon::OUT_X0, 6, 18),
            &paint,
            l0,
            "wingRootTE",
        );
        k::mesh(
            &mut md,
            sg.wing_geometry(s, Elevon::OUT_XI, 1.0, Elevon::OUT_X1, sg.wing_tip, 8, 18),
            &paint,
            l0,
            "wingTipTE",
        );
        let p0 = sg.wing_pt(Elevon::OUT_X0, Elevon::OUT_XI, true);
        let p1 = sg.wing_pt(Elevon::OUT_X1, Elevon::OUT_XI, true);
        let h0 = v(s * p0[0], to_y(p0[1]), to_z(p0[2]));
        let h1 = v(s * p1[0], to_y(p1[1]), to_z(p1[2]));
        let eg = sg.wing_geometry(s, Elevon::OUT_XI, 1.0, Elevon::OUT_X0, Elevon::OUT_X1, 14, 6);
        let (a, b) = if s > 0.0 { (h0, h1) } else { (h1, h0) };
        elevons_out[si] = k::hinged(&mut md, l0, eg, &[&paint], a, b, "elevonOut");
        let a0 = v(s * Elevon::IN_X0, to_y(G::WING_Y_ROOT), to_z(Elevon::IN_HINGE));
        let a1 = v(s * Elevon::IN_X1, to_y(G::WING_Y_ROOT), to_z(Elevon::IN_HINGE));
        let pgg = sg.body_patch(
            Elevon::IN_HINGE,
            31.38,
            if s > 0.0 { Elevon::IN_X0 } else { -Elevon::IN_X1 },
            if s > 0.0 { Elevon::IN_X1 } else { -Elevon::IN_X0 },
            10,
            10,
        );
        let (a, b) = if s > 0.0 { (a0, a1) } else { (a1, a0) };
        elevons_in[si] = k::hinged(&mut md, l0, pgg, &[&paint], a, b, "elevonIn");
    }
    // fins
    let mut fins = [(l0, Vector3::ZERO); 2];
    for (si, s) in [-1.0, 1.0].into_iter().enumerate() {
        let mut fin = fin_geometry(s, 16, 12);
        let piv = md.add_group(l0, "finPivot");
        let [bx, by, bz] = fin_pt(s, G::FIN_PIVOT_FRAC, 0.0, 0.0);
        let [tx, ty, _] = fin_pt(s, G::FIN_PIVOT_FRAC, 1.0, 0.0);
        let base = v(bx, to_y(by), to_z(bz));
        let axis = v(tx - bx, ty - by, 0.0).normalize();
        md.graph[piv].position = base;
        fin.translate(-base.x, -base.y, -base.z);
        k::mesh(&mut md, fin, &paint2, piv, "fin");
        fins[si] = (piv, axis);
        let [fx0, fy0, fz0] = fin_pt(s, 0.0, 0.0, 0.0);
        let [_, _, fz1] = fin_pt(s, 1.0, 0.0, 0.0);
        let mut rg = capsule_geometry(0.16, (fz1 - fz0).abs() - 0.3, 3, 10.0);
        rg.rotate_x(PI / 2.0);
        rg.scale(0.7, 0.55, 1.0);
        rg.translate(fx0, to_y(fy0 - 0.02), to_z((fz0 + fz1) / 2.0));
        k::mesh(&mut md, rg, &paint2, l0, "finRoot");
    }
    // gear
    let gear_root = md.add_group(l0, "gear");
    let mut legs = Vec::new();
    let mut mk = |md: &mut Model,
                  x: f64,
                  xx: f64,
                  r: f64,
                  nw: usize,
                  attach_y: f64,
                  fold_x: bool,
                  fold_sign: f64,
                  name: &str| {
        let pv = md.add_group(gear_root, name);
        md.graph[pv].position = v(x, to_y(attach_y), to_z(xx));
        let len = attach_y - r;
        let mut sgm = cylinder_geometry(0.075, 0.09, len, 10.0);
        sgm.translate(0.0, -len / 2.0, 0.0);
        k::mesh(md, sgm, &gear_m, pv, "gearStrut");
        let axle = md.add_group(pv, "gearAxle");
        md.graph[axle].position = v(0.0, -len, 0.0);
        let mut wheels = Vec::new();
        for i in 0..nw {
            let off = if nw == 2 { (i as f64 - 0.5) * 0.36 } else { (i as f64 - 1.0) * 0.30 };
            let w = md.add_group(axle, "");
            md.graph[w].position.x = off;
            let mut t = cylinder_geometry(r, r, 0.16, 18.0);
            t.rotate_z(PI / 2.0);
            k::mesh(md, t, &tyre, w, "tyre");
            let mut h = cylinder_geometry(r * 0.55, r * 0.55, 0.18, 10.0);
            h.rotate_z(PI / 2.0);
            k::mesh(md, h, &gear_m, w, "hub");
            wheels.push(w);
        }
        legs.push(Leg { pv, axle, wheels, fold_x, fold_sign, len });
    };
    mk(&mut md, 0.0, G::GEAR_NOSE_X, G::GEAR_NOSE_R, 2, 1.12, true, 1.0, "noseGear");
    for s in [-1.0, 1.0] {
        mk(&mut md, s * G::GEAR_MAIN_BL, G::GEAR_MAIN_X, G::GEAR_WHEEL_R, 3, 1.62, false, s, "mainGear");
    }
    let mut wells = Vec::new();
    let mut wg = box_geometry(0.55, 0.02, 1.9);
    wg.translate(0.0, to_y(1.13), to_z(G::GEAR_NOSE_X - 0.6));
    wells.push(k::mesh(&mut md, wg, &well, gear_root, "gearWell"));
    for s in [-1.0, 1.0] {
        let mut wg = box_geometry(1.5, 0.02, 1.4);
        wg.translate(s * 1.7, to_y(1.58), to_z(G::GEAR_MAIN_X));
        wells.push(k::mesh(&mut md, wg, &well, gear_root, "gearWell"));
    }
    // drag chute
    let mut cdg = box_geometry(0.62, 0.03, 1.15);
    cdg.translate(0.0, to_y(2.86), to_z(G::CHUTE_X));
    let chute_door = k::mesh(&mut md, cdg, &paint2, l0, "chuteDoor");
    let chute = md.add_group(l0, "dragChute");
    md.graph[chute].visible = false;
    let can_m = k::m_mat(&mut md, "", 0xd8c48a, &Opts { side: Some(Side::Double), ..role("fabric") });
    let can_m2 = k::m_mat(&mut md, "", 0xb8402e, &Opts { side: Some(Side::Double), ..role("fabric") });
    let dd = 12.2;
    let can = md.add_group(chute, "");
    md.graph[can].position = v(0.0, 0.0, 0.0);
    let mut cgeo = sphere_geometry_with(SphereParams {
        radius: dd / 2.0,
        width_segments: 24.0,
        height_segments: 8.0,
        phi_start: 0.0,
        phi_length: PI * 2.0,
        theta_start: 0.0,
        theta_length: PI * 0.42,
    });
    cgeo.rotate_x(PI / 2.0);
    k::mesh(&mut md, cgeo, &can_m, can, "chuteCanopy");
    let ring = k::mesh(&mut md, torus_geometry(dd / 2.0 * 0.96, 0.18, 4.0, 32.0, PI * 2.0), &can_m2, can, "chuteBand");
    md.graph[ring].position.z = dd / 2.0 * m::cos(PI * 0.42) * 0.0;
    let mut rgeo = cone_geometry_with(ConeParams {
        radius: dd / 2.0 * 0.9,
        height: 1.0,
        radial_segments: 12.0,
        height_segments: 1.0,
        open_ended: true,
        ..Default::default()
    });
    rgeo.rotate_x(-PI / 2.0);
    let rm = md.add_material(Material {
        kind: MaterialKind::Basic,
        color: Color::from_hex(0xcfc6b0 as f64),
        wireframe: true,
        transparent: true,
        opacity: 0.5,
        ..Material::default()
    });
    let chute_risers = k::mesh(&mut md, rgeo, &rm, chute, "chuteRisers");
    // lights
    let mut lights = Vec::new();
    let tip_le = sg.wing_le(sg.wing_tip - 0.1) + 0.4;
    for (p, c, n) in [
        ([0.0, to_y(2.86) + 0.04, to_z(14.5)], 0xff2a1a, "beacon"),
        ([0.0, to_y(1.10) - 0.04, to_z(16.0)], 0xff2a1a, "beacon"),
        ([-sg.wing_tip + 0.1, to_y(G::WING_Y_TIP), to_z(tip_le)], 0xff2a1a, "navLight"),
        ([sg.wing_tip - 0.1, to_y(G::WING_Y_TIP), to_z(tip_le)], 0x2aff5a, "navLight"),
    ] {
        let bm = k::b_mat(&mut md, "", c);
        let o = k::mesh(&mut md, sphere_geometry(0.06, 8.0, 6.0), &bm, l0, n);
        md.graph[o].position = v3(p);
        lights.push(o);
    }
    // markings
    let decals = md.add_group(l0, "markings");
    let nac_key = format!("sr71nac{short}");
    for s in [-1.0, 1.0] {
        let f = |u: f64, vv: f64| {
            let xx = if s < 0.0 { 10.9 + 3.7 * u } else { 14.6 - 3.7 * u };
            on_body(&sg, xx, x_at_y(&sg, xx, 1.93 + 0.55 * vv, s), 0.006, true)
        };
        let dm = decal_mat(&mut md, "sr71usaf");
        k::mesh(&mut md, surf_decal_geo(&f, 12, 4), &dm, decals, "usaf");
        let f = |u: f64, vv: f64| {
            let xx = if s < 0.0 { 15.1 + 2.4 * u } else { 17.5 - 2.4 * u };
            on_body(&sg, xx, x_at_y(&sg, xx, 1.72 + 1.06 * vv, s), 0.006, true)
        };
        let dm = decal_mat(&mut md, "sr71star");
        k::mesh(&mut md, surf_decal_geo(&f, 12, 4), &dm, decals, "insignia");
        let f = |u: f64, vv: f64| {
            let xx = if s < 0.0 { 19.9 + 1.7 * u } else { 21.6 - 1.7 * u };
            let t = (0.12 + 0.5 * vv) * s;
            let r = 0.886;
            [
                s * G::NAC_BL + m::sin(PI / 2.0 - 0.0) * r * s * m::cos(t) * 1.0 * (G::NAC_RX / 0.88),
                to_y(nac_y(xx) + r * (G::NAC_RY / 0.88) * m::sin(t) * s),
                to_z(xx),
            ]
        };
        let dm = decal_mat(&mut md, &nac_key);
        k::mesh(&mut md, surf_decal_geo(&f, 12, 4), &dm, decals, "nacelleNo");
    }
    let fp = fin_plan();
    let ser_key = format!("sr71ser{serial}");
    for (kk, s) in [(0, -1.0), (1, 1.0)] {
        let base = md.graph[fins[kk].0].position;
        let f = |u: f64, vv: f64| {
            let xi = if s < 0.0 { 0.22 + 0.62 * u } else { 0.84 - 0.62 * u };
            let eta = 0.38 + 0.28 * vv;
            let ch = (fp.r_te[0] - fp.r_le[0]) * (1.0 - eta) + (fp.t_te[0] - fp.t_le[0]) * eta;
            let [x, y, z] = fin_pt(s, xi, eta, 0.012 + 2.0 * G::FIN_TC * ch * xi * (1.0 - xi));
            [x - base.x, to_y(y) - base.y, to_z(z) - base.z]
        };
        let g = surf_decal_geo(&f, 12, 4);
        let sm = decal_mat(&mut md, &ser_key);
        md.material_mut(&sm).unwrap().side = Side::Double;
        k::mesh(&mut md, g, &sm, fins[kk].0, "finSerial");
    }
    for (s, top) in [(-1.0, true), (1.0, false)] {
        let xc = 6.5;
        let xcc = (sg.wing_le(xc) + sg.wing_te(xc)) / 2.0 + 0.4;
        let f = |u: f64, vv: f64| {
            let x = xc - 1.2 + 2.4 * (if top { 1.0 - vv } else { vv });
            let xx = xcc - 0.6 + 1.2 * u;
            let p =
                sg.wing_pt(x, m::max(0.0, m::min(1.0, (xx - sg.wing_le(x)) / (sg.wing_te(x) - sg.wing_le(x)))), top);
            [s * p[0], to_y(p[1]) + (if top { 0.006 } else { -0.006 }), to_z(p[2])]
        };
        let dm = decal_mat(&mut md, "sr71star");
        k::mesh(&mut md, surf_decal_geo(&f, 12, 4), &dm, decals, "wingInsignia");
    }
    // ---- LOD1 / LOD2
    {
        let mut xs: Vec<f64> = Vec::new();
        for (i, &x) in body_x.iter().enumerate() {
            if (i % 3 == 0 || (x > 29.2 && x < 31.6 && i % 2 == 0)) && !xs.contains(&x) {
                xs.push(x);
            }
        }
        let last = body_x[body_x.len() - 1];
        if !xs.contains(&last) {
            xs.push(last);
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        k::mesh(&mut md, sg.body_geometry(None, None, &xs, 24), &paint, l1, "fuselageL1");
    }
    for s in [-1.0, 1.0] {
        k::mesh(&mut md, nacelle_geometry(s, 20), &paint2, l1, "nacelleL1");
        k::mesh(&mut md, sg.wing_geometry(s, 0.0, 1.0, G::NAC_BL, sg.wing_tip, 14, 8), &paint, l1, "wingL1");
        k::mesh(&mut md, fin_geometry(s, 8, 4), &paint2, l1, "finL1");
        let sp = k::mesh(&mut md, spike_geometry(14.0), &paint2, l1, "spikeL1");
        md.graph[sp].position = v(s * G::NAC_BL, to_y(nac_y(G::NAC_SPIKE_TIP)), to_z(G::NAC_SPIKE_TIP));
        rot(&mut md, sp, |e| e.x = -G::NAC_TILT);
        let mut eg = circle_geometry(0.62, 12.0, 0.0, 2.0 * PI);
        eg.rotate_y(PI);
        eg.translate(s * G::NAC_BL, to_y(nac_y(G::NAC_EXIT)), to_z(G::NAC_EXIT));
        k::mesh(&mut md, eg, &dark, l1, "exitL1");
    }
    k::mesh(&mut md, body_low(&sg), &paint, l2, "fuselageL2");
    for s in [-1.0, 1.0] {
        k::mesh(&mut md, nacelle_geometry(s, 10), &paint, l2, "nacelleL2");
        k::mesh(&mut md, sg.wing_geometry(s, 0.0, 1.0, G::NAC_BL, sg.wing_tip, 5, 3), &paint, l2, "wingL2");
        k::mesh(&mut md, fin_geometry(s, 3, 2), &paint, l2, "finL2");
    }
    let lods = vec![lod::create_lod(&mut md, root, &[(l0, Some(90.0)), (l1, Some(420.0)), (l2, None)])];
    Sr71 {
        model: md,
        levels: [l0, l1, l2],
        body,
        walls,
        tub,
        crew,
        canopies,
        spikes,
        burners,
        elevons_out,
        elevons_in,
        fins,
        gear_root,
        legs,
        wells,
        chute_door,
        chute,
        chute_can: can,
        chute_risers,
        lights,
        decals,
        lods,
        canvases: canvas_list(serial, short),
        last_down: -1.0,
        chute_state: "stowed".into(),
        inflate: 0.0,
        beacon_t: 0.0,
    }
}

/// `bodyLow()`: the LOD2 body, 16 stations x 8 per side
fn body_low(sg: &Sr71Geo) -> BufferGeometry {
    let xs = [0.9, 2.0, 3.5, 5.2, 6.5, 8.5, 12.0, 16.5, 18.5, 21.0, 25.0, 28.5, 30.0, 31.3, 32.0, 32.7];
    let n = 8;
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for top in [true, false] {
        let base = (pos.len() / 3) as u32;
        for &xx in &xs {
            let s = sg.section(xx);
            for j in 0..=n {
                let x = -s.w + 2.0 * s.w * (1.0 - m::cos(PI * j as f64 / n as f64)) / 2.0;
                pos.extend_from_slice(&[x, to_y(if top { h_up(&s, x) } else { h_lo(&s, x) }), to_z(xx)]);
            }
        }
        let n1 = (n + 1) as u32;
        for i in 0..(xs.len() - 1) as u32 {
            for j in 0..n as u32 {
                let a = base + i * n1 + j;
                let b = a + 1;
                let d = a + n1;
                let c = d + 1;
                idx.extend_from_slice(&if top { [a, d, b, b, d, c] } else { [a, b, d, b, c, d] });
            }
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    g.set_index(idx);
    g.compute_vertex_normals();
    g
}

impl Sr71 {
    /// `animate(A, dt = 0.016, time = 0, inside = false)`
    pub fn animate(&mut self, a: &Sr71Look, dt: f64, time: f64, inside: bool) {
        let md = &mut self.model;
        for kk in 0..2 {
            let d = if kk == 1 { a.elev_r } else { a.elev_l };
            rot(md, self.elevons_out[kk], |e| e.x = d);
            rot(md, self.elevons_in[kk], |e| e.x = d);
        }
        for kk in 0..2 {
            let (f, axis) = self.fins[kk];
            md.graph[f].set_quaternion(Quaternion::from_axis_angle(axis, a.rud));
        }
        for kk in 0..2 {
            md.graph[self.spikes[kk]].position.z = Sr71M::spike_tip_z() + a.spike[kk] * Sr71M::SPIKE_TRAVEL;
        }
        // gear.set(down, strut, steer, rot)
        {
            let strut = if a.on_ground { a.strut } else { [0.0; 3] };
            let d = m::max(0.0, m::min(1.0, a.gear));
            for (i, l) in self.legs.iter().enumerate() {
                if l.fold_x {
                    rot(md, l.pv, |e| e.x = -(1.0 - d) * 1.62);
                } else {
                    rot(md, l.pv, |e| e.z = l.fold_sign * (1.0 - d) * 1.55);
                }
                md.graph[l.axle].position.y = -l.len + strut[i];
                for &w in &l.wheels {
                    rot(md, w, |e| e.x = a.wheel_rot);
                }
                if i == 0 {
                    rot(md, l.axle, |e| e.y = a.steer);
                }
            }
            if d != self.last_down {
                md.graph[self.gear_root].visible = d > 0.001;
                for &w in &self.wells {
                    md.graph[w].visible = d > 0.02;
                }
                self.last_down = d;
            }
        }
        for kk in 0..2 {
            rot(md, self.canopies[kk], |e| e.x = a.canopy * 0.62);
        }
        // chute.set(st, A, dt, time)
        {
            let st = a.chute.as_str();
            if st != self.chute_state {
                self.chute_state = st.to_string();
                if st == "deployed" {
                    self.inflate = 0.0;
                }
            }
            let vis = st == "deployed";
            md.graph[self.chute].visible = vis;
            if vis {
                self.inflate = m::min(1.0, self.inflate + dt / 1.2);
                let l = 32.0;
                let kk = self.inflate;
                let c = Sr71M::chute();
                md.graph[self.chute].position = v(c[0], c[1] + 0.6, c[2]);
                md.graph[self.chute_can].position = v(m::sin(time * 1.3) * 0.25, 0.2 + m::sin(time * 1.7) * 0.15, l);
                md.graph[self.chute_can].scale = v(0.2 + 0.8 * kk, 0.2 + 0.8 * kk, 0.4 + 0.6 * kk);
                md.graph[self.chute_risers].scale = v(0.2 + 0.8 * kk, 0.2 + 0.8 * kk, l - 1.0);
                md.graph[self.chute_risers].position = v(0.0, 0.1, (l - 1.0) / 2.0 + 1.0);
            }
            md.graph[self.chute_door].visible = st == "stowed";
        }
        for kk in 0..2 {
            let (n, ab) = match a.eng {
                Some(e) => e[kk],
                None => (0.0, 0.0),
            };
            let b = &self.burners[kk];
            let sig = m::min(1.0, a.sigma);
            let on = ab > 0.02 && n > 0.6;
            md.graph[b.g].visible = on;
            if !on {
                continue;
            }
            let fl = 0.55 + 0.8 * ab;
            let fk = 0.85 + 0.15 * m::sin(time * 37.0 + kk as f64 * 2.1);
            let ck = md.scene.meshes[&b.core].material.clone();
            md.material_mut(&ck).unwrap().opacity = (0.30 + 0.4 * ab) * fk * (0.4 + 0.6 * sig);
            md.graph[b.core].scale = v(1.0, 1.0, fl * (0.35 + 0.65 * m::min(1.0, sig * 3.0)));
            let ik = md.scene.meshes[&b.inner].material.clone();
            md.material_mut(&ik).unwrap().opacity = 0.45 * ab * fk * (0.5 + 0.5 * sig);
            md.graph[b.inner].scale = v(1.0, 1.0, fl * (0.4 + 0.6 * m::min(1.0, sig * 3.0)));
            for (i, &d) in b.diamonds.iter().enumerate() {
                md.graph[d].visible = sig > 0.25;
                let dk = md.scene.meshes[&d].material.clone();
                md.material_mut(&dk).unwrap().opacity = (0.55 - i as f64 * 0.07) * ab * sig * fk;
            }
        }
        self.beacon_t += dt;
        let on = a.lights;
        let blink = (self.beacon_t % 1.1) < 0.12;
        for &l in &self.lights {
            let is_beacon = md.graph[l].name == "beacon";
            md.graph[l].visible = on && (!is_beacon || blink);
        }
        md.graph[self.crew].visible = !inside;
        md.graph[self.tub].visible = !inside;
        md.graph[self.walls].visible = inside;
    }
}
