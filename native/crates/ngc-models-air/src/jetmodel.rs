//! `game/js/jetmodel.js`: the HORNET, the F/A-18A of 1980 (a full-scale development jet of the NATC in the McDonnell
//! Douglas test scheme, numbered by `fsd`), built to the drawings (crate::hornetgeo), as data.
//!
//! [`build_jet_mesh`] returns a [`Jet`]: the [`Model`] (RenderKit surface on), the parts its animation moves, the LOD
//! registry and the canvas textures its decals name. [`Jet::animate`] is the JS `animate(s, dt, time, inside)`:
//! stabilators (with differential), ailerons, rudders, flaps, leading-edge flaps, speedbrake, canopy, gear (nose with
//! launch bar, mains on a slerp), hook, F404 nozzles (the petal ring's exit moves) and afterburner, lights, the AIM-9s
//! and Mk 82s, the cockpit shell.
//!
//! Local frame: +x right wing, +y up, nose along -z, origin at the CG (main wheel centres 0.6 m aft of it).
//!
//! Module state kept: `fsdNext` (the FSD jet the next build without `fsd` takes: [`FSD_NEXT`]). The canvas cache
//! (`_tex`) is the renderer's (the textures by key: [`Jet::canvases`]).

use crate::hornetgeo::{
    Airfoil, COCKPIT_OPEN, FIN_H, FinRudder, HG, HornetGeo, Lex, WSplit, airfoil_geo, canopy_w, duct_at, duct_geo,
    fin_le, fin_pt, fin_te, hinge_z, outward, sill, stab_le_r, stab_te, stab_y, wing_le, wing_tc, wing_te, wing_y,
};
use crate::lod::{self, LodEntry};
use crate::meshkit::{self as k, CanvasTex, v};
use crate::storesgeo::{aim9l_parts, mk82_parts};
use ngc_core::jsmath as m;
use ngc_core::three::math_utils::{clamp, smoothstep};
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector2, Vector3};
use ngc_geo::airkit::{self, SlabPt};
use ngc_geo::curves::{CatmullRomCurve3, CurveType};
use ngc_geo::extrude::{shape_geometry, tube_geometry};
use ngc_geo::gamemats::{DetailSpec, Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    BoxParams, CylinderParams, box_geometry, box_geometry_with, circle_geometry, cone_geometry, cylinder_geometry,
    cylinder_geometry_with, plane_geometry, sphere_geometry, torus_geometry,
};
use ngc_geo::{BufferAttribute, BufferGeometry, Model, Side};
use std::f64::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `FSD`: the full-scale development single-seaters of 1980 (FSD number, BuNo): the player's #3 first.
pub const FSD: [(u32, u32); 9] = [
    (3, 160777),
    (1, 160775),
    (2, 160776),
    (4, 160778),
    (5, 160779),
    (6, 160780),
    (8, 160782),
    (9, 160783),
    (11, 160785),
];
/// `fsdNext`: module state, the next build without `fsd` takes `FSD[1 + fsdNext++ % 8]`.
pub static FSD_NEXT: AtomicUsize = AtomicUsize::new(0);

/// `COCKPIT_SHIFT`: jetcockpit.js builds in the old frame and is shifted by this as a block
pub const COCKPIT_SHIFT: [f64; 3] = [HG.eye[0] - 0.0, HG.eye[1] - 0.98, HG.eye[2] + 4.35];

/// `JET`
pub struct Jet0;
impl Jet0 {
    pub const L: f64 = HG.length;
    pub const SPAN: f64 = HG.span_rails;
    pub const EYE: [f64; 3] = HG.eye;
    pub const GEAR_NOSE: [f64; 3] = [0.0, -2.05, HG.nose_wheel[1]];
    pub const GEAR_MAIN_L: [f64; 3] = [-HG.main_wheel[0], -2.05, 0.6];
    pub const GEAR_MAIN_R: [f64; 3] = [HG.main_wheel[0], -2.05, 0.6];
    pub const WHEEL_R_NOSE: f64 = HG.r_nose;
    pub const WHEEL_R_MAIN: f64 = HG.r_main;
    pub const HOOK_PIVOT: [f64; 3] = HG.hook.pivot;
    pub const HOOK_LEN: f64 = HG.hook.len;
    pub const HOOK_UP: f64 = HG.hook.up;
    /// tip-rail AIM-9 centres
    pub const AAM: [[f64; 3]; 2] = [[-5.86, -0.10, 0.9], [5.86, -0.10, 0.9]];
    /// Mk 82 stations 2, 3, 7, 8
    pub const BOMB: [[f64; 3]; 4] = [[-3.9, -0.47, 0.75], [-2.6, -0.45, 0.55], [2.6, -0.45, 0.55], [3.9, -0.47, 0.75]];
    pub const GUN: [f64; 3] = [0.0, 0.30, -8.95];
    pub const COCKPIT: [f64; 4] = [COCKPIT_OPEN[0], COCKPIT_OPEN[1], 0.62, 0.6];
    pub const SEAT: [f64; 3] = [0.0, 0.02 + COCKPIT_SHIFT[1], -4.22 + COCKPIT_SHIFT[2]];
    pub const CANOPY_HINGE: [f64; 3] = [0.0, 0.80, HG.z_canopy_end + 0.05];
    pub const CANOPY_OPEN: f64 = 0.75;
    /// `HOOK_DOWN`: the tip on the deck (y -1.95)
    pub fn hook_down() -> f64 {
        m::asin((1.95 + HG.hook.pivot[1]) / HG.hook.len)
    }
}

/// What `animate(s, ...)` reads (absent fields: the JS defaults; `def(v, d)`).
#[derive(Clone, Debug, PartialEq)]
pub struct JetLook {
    pub stab: f64,
    pub stab_diff: f64,
    pub ail: f64,
    pub rud: f64,
    pub flap: f64,
    pub lef: f64,
    pub brake: f64,
    pub canopy: f64,
    /// `def(s.gear, 1)`
    pub gear: f64,
    pub wow: Option<[f64; 3]>,
    pub steer: f64,
    pub launch_bar: bool,
    pub hook: f64,
    /// `s.n || [0, 0]`, `s.nozzle || [1, 1]`, `s.ab || [0, 0]`
    pub n: [f64; 2],
    pub nozzle: [f64; 2],
    pub ab: [f64; 2],
    /// `!!s.lights`
    pub lights: bool,
    /// `s.stores`: `{ aam: [l, r], bomb: [4] }` (None: absent, every store shown); a missing entry is false
    pub stores: Option<([bool; 2], [bool; 4])>,
}

impl Default for JetLook {
    fn default() -> Self {
        JetLook {
            stab: 0.0,
            stab_diff: 0.0,
            ail: 0.0,
            rud: 0.0,
            flap: 0.0,
            lef: 0.0,
            brake: 0.0,
            canopy: 0.0,
            gear: 1.0,
            wow: None,
            steer: 0.0,
            launch_bar: false,
            hook: 0.0,
            n: [0.0, 0.0],
            nozzle: [1.0, 1.0],
            ab: [0.0, 0.0],
            lights: false,
            stores: None,
        }
    }
}

/// The control surfaces and fin tips (`surf`).
#[derive(Clone, Debug)]
pub struct JetSurf {
    pub lef: [ObjId; 2],
    pub flap: [ObjId; 2],
    pub ail: [ObjId; 2],
    pub rud: [ObjId; 2],
    pub stab: [ObjId; 2],
    pub fin_tip: [Vector3; 2],
}

/// One main gear leg.
#[derive(Clone, Debug)]
pub struct JetMain {
    pub mg: ObjId,
    pub sl: ObjId,
    pub u: Vector3,
    pub k: f64,
    pub q_up: Quaternion,
}

/// One F404 nozzle and afterburner.
#[derive(Clone, Debug)]
pub struct JetEngine {
    pub group: ObjId,
    pub petals: ObjId,
    /// the exit ring's vertices: index, unit x, unit y
    pub base: Vec<(usize, f64, f64)>,
    pub face_m: String,
    pub fl: ObjId,
    pub outer: ObjId,
    pub core: ObjId,
    pub dm: String,
    pub diamonds: Vec<ObjId>,
    pub ph: f64,
}

/// What `buildJetMesh` returns, with the state its `animate` keeps.
pub struct Jet {
    pub model: Model,
    /// the FSD number and BuNo this jet carries
    pub fsd: (u32, u32),
    pub surf: JetSurf,
    pub brake: ObjId,
    pub canopy: ObjId,
    pub windscreen: ObjId,
    pub ext: ObjId,
    pub shell: Vec<ObjId>,
    pub nose: ObjId,
    pub steer: ObjId,
    pub nose_oleo: ObjId,
    pub launch_bar: ObjId,
    pub mains: Vec<JetMain>,
    pub hook: ObjId,
    pub eng: Vec<JetEngine>,
    pub aam: [ObjId; 2],
    pub bombs: [ObjId; 4],
    pub lights: ObjId,
    pub strobes: [ObjId; 2],
    pub beacons: [ObjId; 2],
    pub fuselage: ObjId,
    /// `lod`: the three skin levels
    pub lod: [ObjId; 3],
    pub lods: Vec<LodEntry>,
    pub canvases: Vec<CanvasTex>,
    hook_a: f64,
}

fn v3(a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}
fn sp(a: f64, b: f64, thick: f64, below: Option<f64>) -> SlabPt {
    SlabPt { a, b, thick, below }
}
fn rot(md: &mut Model, o: ObjId, f: impl FnOnce(&mut Euler)) {
    let mut e = md.graph[o].rotation();
    f(&mut e);
    md.graph[o].set_rotation(e);
}

/// `cos(a, b, n)`: n + 1 cosine-spaced fractions from a to b
fn cosp(a: f64, b: f64, n: usize) -> Vec<f64> {
    (0..=n).map(|i| a + (b - a) * (1.0 - m::cos(PI * i as f64 / n as f64)) / 2.0).collect()
}

/// `twoTone(geo, below = -0.35)`: faces looking down get material 1, the rest 0 (a non-indexed geometry).
fn two_tone(geo: &BufferGeometry, below: f64) -> BufferGeometry {
    let p = geo.position().array.to_f64();
    let (mut up, mut dn): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < p.len() {
        let a = Vector3::new(p[i], p[i + 1], p[i + 2]);
        let b = Vector3::new(p[i + 3], p[i + 4], p[i + 5]);
        let c = Vector3::new(p[i + 6], p[i + 7], p[i + 8]);
        let n = c.sub(b).cross(a.sub(b)).normalize();
        let dst = if n.y < below { &mut dn } else { &mut up };
        dst.extend_from_slice(&p[i..i + 9]);
        i += 9;
    }
    let mut g = BufferGeometry::new();
    let (nu, nd) = (up.len() / 3, dn.len() / 3);
    up.extend_from_slice(&dn);
    g.set_attribute("position", BufferAttribute::from_f64(&up, 3));
    g.add_group(0, nu, 0);
    g.add_group(nu, nd, 1);
    g.compute_vertex_normals();
    g
}

/// the Hornet's `tube(pts, r, mat, parent, name)`: a centripetal Catmull-Rom tube, `max(8, 2 n)` segments, 5 sides
fn tube_g(pts: &[Vector3], r: f64) -> BufferGeometry {
    let c = CatmullRomCurve3::new(pts.to_vec(), false, CurveType::Centripetal, 0.5);
    tube_geometry(&c, 8.max(pts.len() * 2), r, 5, false)
}

fn canvas_list(fsd_no: u32, buno: u32) -> Vec<CanvasTex> {
    let c =
        |key: String, w: u32, h: u32, recipe: &str| CanvasTex { key, width: w, height: h, recipe: recipe.to_string() };
    let st = |t: &str, px: u32, col: &str| {
        format!("\"{t}\", bold {px}px \"Arial Narrow\", Arial, sans-serif, {col}, centred")
    };
    vec![
        c(format!("fsdNose{fsd_no}"), 128, 128, &st(&fsd_no.to_string(), 110, "#16191c")),
        c("fsdNavy".into(), 256, 64, &st("NAVY", 54, "#16191c")),
        c(
            "ejectTri".into(),
            64,
            64,
            "the ejection-seat warning: red (#d42a1c) triangle, cream (#f2f0e8) inner triangle, \"EJECT\" bold 10px #111",
        ),
        c("testSq".into(), 32, 32, "a day-glo test square: #ff6a1a, 2 px clear border"),
        c(
            "starBar".into(),
            256,
            128,
            "jetmodel.js starBar: the national insignia (blue border, white star, bars with a red stripe)",
        ),
        // (the JS makes the chevron on the left side's pass, MARINES on the right side's: creation order)
        c("chevron".into(), 64, 64, "the red (#c8202a) intake chevron, 9 px stroke"),
        c("titleMarines".into(), 512, 64, &st("MARINES", 56, "#16191c")),
        c(format!("fsdFinW{fsd_no}"), 128, 128, &st(&fsd_no.to_string(), 116, "#f4f4f0")),
        c(format!("buno{buno}"), 256, 48, &st(&buno.to_string(), 40, "#16191c")),
    ]
}

/// `buildJetMesh(side = 1, fsd)`: `fsd` None takes the next FSD jet (module state [`FSD_NEXT`]).
pub fn build_jet_mesh(side: u32, fsd: Option<usize>) -> Jet {
    let hgeo = HornetGeo::new();
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "hornet".to_string();
    let team: u32 = if side == 2 { 0xff3322 } else { 0x223f8c };
    let fi = fsd.unwrap_or_else(|| 1 + FSD_NEXT.fetch_add(1, Ordering::Relaxed) % (FSD.len() - 1));
    let (fsd_no, buno) = FSD[fi];
    let base = || Opts {
        flat_shading: Some(false),
        shininess: Some(45.0),
        rk: Rk::Spec { role: None, detail: DetailSpec::Base },
        ..Opts::default()
    };
    let sm = || Opts { flat_shading: Some(false), ..Opts::default() };
    let role = |r: &'static str| Opts { rk: Rk::Role(r), ..Opts::default() };
    let grey = k::m_mat(&mut md, "grey", 0xeeeeea, &base());
    let under = k::m_mat(&mut md, "under", 0xe6e7e3, &base());
    let blue = k::m_mat(&mut md, "blue", 0x223f8c, &base());
    let radome = k::m_mat(
        &mut md,
        "radome",
        0xd8cfae,
        &Opts { flat_shading: Some(false), shininess: Some(30.0), ..role("flat") },
    );
    let glare = k::m_mat(&mut md, "glare", 0x2a2d30, &Opts { flat_shading: Some(false), ..role("dark") });
    let dark = k::m_mat(&mut md, "dark", 0x24272a, &Opts::default());
    let black = k::m_mat(&mut md, "black", 0x0c0d0e, &Opts { shininess: Some(5.0), ..role("dark") });
    let stripe = k::m_mat(
        &mut md,
        "stripe",
        0x223f8c,
        &Opts {
            flat_shading: Some(false),
            shininess: Some(45.0),
            polygon_offset: Some(true),
            polygon_offset_factor: Some(-2.0),
            ..Opts::default()
        },
    );
    let metal = k::m_mat(&mut md, "metal", 0x4a4d52, &Opts { shininess: Some(50.0), ..Opts::default() });
    let gear = k::m_mat(&mut md, "gear", 0xd9dcde, &Opts::default());
    let tyre = k::m_mat(&mut md, "tyre", 0x1b1b1b, &Opts { shininess: Some(4.0), ..role("rubber") });
    let team_m =
        k::m_mat(&mut md, "team", team, &Opts { emissive: Some(team), emissive_intensity: Some(0.15), ..sm() });
    let glass = k::glass_mat(&mut md, "glass", 0x9fc6d8, 0.18);
    let frame_m = k::m_mat(&mut md, "frame", 0x34383c, &Opts::default());
    let duct_in = k::m_mat(
        &mut md,
        "ductIn",
        0x8d9092,
        &Opts { side: Some(Side::Back), shininess: Some(10.0), ..Opts::default() },
    );
    let pair2 = [grey.as_str(), under.as_str()];
    let blue_top = [blue.as_str(), under.as_str()];

    // ---- levels of detail for the lofted skins
    let fuse_mats = [grey.as_str(), under.as_str(), radome.as_str(), glare.as_str()];
    let lod = [md.add_group(g, "skinLOD0"), md.add_group(g, "skinLOD1"), md.add_group(g, "skinLOD2")];
    let fuse = k::mesh_multi(&mut md, hgeo.fuselage_geo(0), &fuse_mats, lod[0], "fuselage");
    k::mesh_multi(&mut md, hgeo.fuselage_geo(1), &fuse_mats, lod[1], "fuselage1");
    k::mesh_multi(&mut md, hgeo.fuselage_geo(2), &fuse_mats, lod[2], "fuselage2");
    for s in [-1.0, 1.0] {
        for (l, &lg) in lod.iter().enumerate() {
            let name = format!(
                "intake{}{}",
                if s < 0.0 { "L" } else { "R" },
                if l > 0 { l.to_string() } else { String::new() }
            );
            k::mesh_multi(&mut md, duct_geo(s, l), &pair2, lg, &name);
        }
    }
    for s in [-1.0, 1.0] {
        let d = duct_at(HG.z_intake);
        let cx = (d.xo + d.xi) / 2.0;
        let cy = (d.top + d.bot) / 2.0;
        let th = k::mesh(
            &mut md,
            plane_geometry((d.xo - d.xi) * 0.94, (d.top - d.bot) * 0.94, 1.0, 1.0),
            &black,
            g,
            "intakeThroat",
        );
        md.graph[th].position = v(s * cx, cy, HG.z_intake + 0.6);
        let mut wg = box_geometry_with(BoxParams {
            width: d.xo - d.xi - 0.02,
            height: d.top - d.bot - 0.02,
            depth: 0.6,
            ..Default::default()
        });
        wg.translate(0.0, 0.0, 0.3);
        let wall = k::mesh(&mut md, wg, &duct_in, g, "intakeWall");
        md.graph[wall].position = v(s * cx, cy, HG.z_intake + 0.005);
        let mut spg = box_geometry(0.02, d.top - d.bot - 0.08, 0.9);
        spg.translate(s * (d.xi - 0.035), cy, HG.z_intake + 0.35);
        k::mesh(&mut md, spg, &grey, g, "splitter");
    }
    // the aft bulkhead round the nozzles
    {
        let (s0, _) = hgeo.fuselage_surface(0);
        let pts: Vec<Vector2> = (0..48)
            .map(|kk| {
                let o = s0.at(HG.noz.z0, PI * 2.0 * kk as f64 / 48.0);
                Vector2::new(o[0], o[1])
            })
            .collect();
        let cap = k::mesh(&mut md, shape_geometry(&Shape::from_points(&pts), 12), &dark, g, "aftBulkhead");
        md.graph[cap].position.z = HG.noz.z0 - 0.003;
    }
    // decals tangent to the lofted skin
    let (fs0, _) = hgeo.fuselage_surface(0);
    let on_skin = |md: &mut Model, tex: &str, w: f64, h: f64, s: f64, z: f64, y: f64, name: &str| {
        let ph = fs0.y_to_phi(z, y, s);
        let p = fs0.at(z, ph);
        let n = fs0.normal(z, ph);
        let d = k::decal(md, Some(tex), w, h, g, name, false);
        md.graph[d].position = v(p[0] + n[0] * 0.006, p[1] + n[1] * 0.006, p[2] + n[2] * 0.006);
        let target = md.graph[d].position.add(v(n[0], n[1], n[2]));
        md.graph.look_at(d, target);
        d
    };
    let nose_no = format!("fsdNose{fsd_no}");
    for s in [-1.0, 1.0] {
        on_skin(&mut md, &nose_no, 0.26, 0.26, s, -8.75, -0.18, "sideNumber");
        k::mesh(&mut md, hgeo.chine_stripe_geo(s, 40), &stripe, g, "chineStripe");
        on_skin(&mut md, "testSq", 0.2, 0.17, s, -6.75, 0.32, "testMark");
        on_skin(&mut md, "testSq", 0.16, 0.08, s, -8.95, -0.05, "testMark");
        on_skin(&mut md, "ejectTri", 0.16, 0.16, s, -6.7, 0.38, "ejectWarning");
    }
    {
        let z = Jet0::GUN[2];
        let mut b = box_geometry(0.08, 0.035, 0.22);
        b.translate(0.0, hgeo.fuse_t(z) + 0.004, z);
        k::mesh(&mut md, b, &black, g, "gunPort");
    }

    // ---- LEX, insignia, titles, chevrons
    let lex_poly = |n: usize| -> Vec<SlabPt> {
        let edge = hgeo.lex_outline(n);
        let mut poly: Vec<SlabPt> = edge.iter().map(|&[x, z]| sp(x, z, 0.03, Some(0.5))).collect();
        for &[_, z] in edge.iter().rev() {
            poly.push(sp(m::max(0.3, hgeo.fuse_w(z) - 0.08), z, 0.16, Some(0.6)));
        }
        poly
    };
    let y_at = |x: f64| Lex::Y_IN + (Lex::Y_OUT - Lex::Y_IN) * m::min(1.0, m::max(0.0, (x - 0.55) / 0.85));
    for s in [-1.0, 1.0] {
        let sl = airkit::slab(&lex_poly(36), |a, b, w| [s * a, y_at(a) + w, b]);
        k::mesh_multi(&mut md, two_tone(&sl, -0.35), &blue_top, g, "lex");
        let d = duct_at(-1.4);
        let rd = k::decal(&mut md, Some("starBar"), 0.9, 0.45, g, "insignia", false);
        md.graph[rd].position = v(s * (d.xo + 0.008), -0.28, -1.4);
        rot(&mut md, rd, |e| e.y = s * PI / 2.0);
        let (tt, tw) = if s > 0.0 { ("titleMarines", 1.25) } else { ("fsdNavy", 0.72) };
        let d2 = duct_at(-0.55);
        let ti = k::decal(&mut md, Some(tt), tw, 0.2, g, "navyTitle", false);
        md.graph[ti].position = v(s * (d2.xo + 0.008), -0.3, -0.55);
        rot(&mut md, ti, |e| e.y = s * PI / 2.0);
        let cv = k::decal(&mut md, Some("chevron"), 0.28, 0.28, g, "intakeChevron", false);
        md.graph[cv].position = v(s * (duct_at(HG.z_intake + 0.2).xo + 0.008), -0.28, HG.z_intake + 0.22);
        rot(&mut md, cv, |e| e.y = s * PI / 2.0);
        if s > 0.0 {
            md.graph[cv].scale.x = -1.0;
        }
    }

    // ---- wings
    let w = HG.wing;
    let wing_piece = |s: f64, x0: f64, x1: f64, f0: f64, f1: f64, nu: usize, nc: usize| {
        let map = |x: f64, z: f64, h: f64| [s * x, wing_y(x) + h, z];
        let mut a = Airfoil::new(x0, x1, &wing_le, &wing_te, &wing_tc, &map);
        a.nu = nu;
        a.nc = 14;
        a.chord_pts = if f0 == 0.0 && f1 == 1.0 { None } else { Some(cosp(f0, f1, nc)) };
        a.split = true;
        a.cap1 = true;
        outward(airfoil_geo(&a))
    };
    let mut lef = [g; 2];
    let mut flap = [g; 2];
    let mut ail = [g; 2];
    for (si, s) in [-1.0, 1.0].into_iter().enumerate() {
        let ss = if s < 0.0 { "L" } else { "R" };
        let hp = |x: f64, f: f64| v(s * x, wing_y(x), hinge_z(x, f));
        let pair = |a: Vector3, b: Vector3| if s > 0.0 { (a, b) } else { (b, a) };
        let geos = [
            wing_piece(s, w.x0, w.tip_x, WSplit::LEF, WSplit::TE, 16, 8),
            wing_piece(s, w.x0, WSplit::LEF_X[0], 0.0, WSplit::LEF, 2, 8),
            wing_piece(s, w.x0, WSplit::FLAP_X[0], WSplit::TE, 1.0, 2, 8),
            wing_piece(s, WSplit::AIL_X[1], w.tip_x, WSplit::TE, 1.0, 2, 8),
        ];
        for (i, geo) in geos.into_iter().enumerate() {
            let name = format!("wing{ss}{}", if i > 0 { i.to_string() } else { String::new() });
            k::mesh_multi(&mut md, geo, &blue_top, g, &name);
        }
        let (a, b) = pair(hp(WSplit::LEF_X[0], WSplit::LEF), hp(w.tip_x, WSplit::LEF));
        lef[si] = k::hinged(
            &mut md,
            g,
            wing_piece(s, WSplit::LEF_X[0], w.tip_x, 0.0, WSplit::LEF, 14, 8),
            &blue_top,
            a,
            b,
            &format!("lef{ss}"),
        );
        let (a, b) = pair(hp(WSplit::FLAP_X[0], WSplit::TE), hp(WSplit::FLAP_X[1], WSplit::TE));
        flap[si] = k::hinged(
            &mut md,
            g,
            wing_piece(s, WSplit::FLAP_X[0], WSplit::FLAP_X[1], WSplit::TE, 1.0, 8, 8),
            &blue_top,
            a,
            b,
            &format!("flap{ss}"),
        );
        let (a, b) = pair(hp(WSplit::AIL_X[0], WSplit::TE), hp(WSplit::AIL_X[1], WSplit::TE));
        ail[si] = k::hinged(
            &mut md,
            g,
            wing_piece(s, WSplit::AIL_X[0], WSplit::AIL_X[1], WSplit::TE, 1.0, 8, 8),
            &blue_top,
            a,
            b,
            &format!("ail{ss}"),
        );
        let r = HG.rail;
        let rl = r.z1 - r.z0;
        let mut rg = box_geometry(0.08, 0.11, rl);
        rg.translate(s * r.x, r.y, (r.z0 + r.z1) / 2.0);
        k::mesh(&mut md, rg, &metal, g, &format!("rail{ss}"));
        let mut rn = cone_geometry(0.055, 0.3, 6.0);
        rn.rotate_x(-PI / 2.0);
        rn.translate(s * r.x, r.y, r.z0 - 0.12);
        k::mesh(&mut md, rn, &metal, g, "railNose");
        for p in Jet0::BOMB.iter().filter(|p| m::sign(p[0]) == s) {
            let (x, z) = (p[0], p[2]);
            let top = wing_y(x.abs()) - 0.02;
            let mut pg = box_geometry(0.08, top + 0.31, 1.5);
            pg.translate(x, (top - 0.31) / 2.0, z - 0.05);
            k::mesh(&mut md, pg, &grey, g, "pylon");
        }
    }

    // ---- vertical tails
    let ft = HG.fin;
    let fin_tc = |vv: f64| ft.tc - 0.015 * vv / FIN_H;
    /// a chord bound: a number or a function of v (`typeof f === 'function'`)
    #[derive(Clone, Copy)]
    enum Fb<'a> {
        N(f64),
        F(&'a dyn Fn(f64) -> f64),
    }
    let fin_piece = |s: f64, v0: f64, v1: f64, f0: Fb, f1: Fb, nu: usize| {
        let map = |vv: f64, z: f64, h: f64| fin_pt(s, vv, z, h);
        let mut a = Airfoil::new(v0, v1, &fin_le, &fin_te, &fin_tc, &map);
        a.nu = nu;
        a.nc = 12;
        a.cap1 = true;
        let fun = matches!(f0, Fb::F(_)) || matches!(f1, Fb::F(_));
        let cf = move |vv: f64| {
            let a0 = match f0 {
                Fb::F(f) => f(vv),
                Fb::N(x) => x,
            };
            let a1 = match f1 {
                Fb::F(f) => f(vv),
                Fb::N(x) => x,
            };
            cosp(a0, a1, 8)
        };
        if fun {
            a.chord_fn = Some(&cf);
        } else if let (Fb::N(x0), Fb::N(x1)) = (f0, f1) {
            a.chord_pts = if x0 == 0.0 && x1 == 1.0 { None } else { Some(cosp(x0, x1, 8)) };
        }
        outward(airfoil_geo(&a))
    };
    let f_hinge = |vv: f64| (FinRudder::hinge(vv) - fin_le(vv)) / (fin_te(vv) - fin_le(vv));
    let band = FIN_H - 0.3;
    let f_blue = |vv: f64| {
        m::min(
            1.0,
            (0.42 + 1.3 * m::pow(m::max(0.0, vv / FIN_H), 1.6) + 3.0 * m::max(0.0, vv - (FIN_H - 0.95)))
                / (fin_te(vv) - fin_le(vv)),
        )
    };
    let strip = |s: f64, v0: f64, v1: f64, fa: &dyn Fn(f64) -> f64, fb: &dyn Fn(f64) -> f64, nu: usize| {
        let a0 = |vv: f64| fa(vv);
        let a1 = |vv: f64| m::max(fa(vv) + 1e-4, fb(vv));
        fin_piece(s, v0, v1, Fb::F(&a0), Fb::F(&a1), nu)
    };
    let fin_pair = |md: &mut Model, s: f64, v0: f64, v1: f64, f_end: Fb, nu: usize, name: &str| {
        let fe = |vv: f64| match f_end {
            Fb::F(f) => f(vv),
            Fb::N(x) => x,
        };
        let fm = |vv: f64| m::min(f_blue(vv), fe(vv));
        let zero = |_vv: f64| 0.0;
        k::mesh(md, strip(s, v0, v1, &zero, &fm, nu), &blue, g, &format!("{name}B"));
        k::mesh(md, strip(s, v0, v1, &fm, &fe, nu), &grey, g, name)
    };
    let mut rud = [g; 2];
    let mut fin_tip = [Vector3::ZERO; 2];
    for (si, s) in [-1.0, 1.0].into_iter().enumerate() {
        let ss = if s < 0.0 { "L" } else { "R" };
        fin_pair(&mut md, s, -0.30, FinRudder::V0, Fb::N(1.0), 2, &format!("fin{ss}"));
        fin_pair(&mut md, s, FinRudder::V0, FinRudder::V1, Fb::F(&f_hinge), 8, &format!("fin{ss}1"));
        fin_pair(&mut md, s, FinRudder::V1, band, Fb::N(1.0), 8, &format!("fin{ss}2"));
        k::mesh(&mut md, fin_piece(s, band, FIN_H, Fb::N(0.0), Fb::N(1.0), 2), &team_m, g, &format!("finTip{ss}"));
        let a = v3(fin_pt(s, FinRudder::V0, FinRudder::hinge(FinRudder::V0), 0.0));
        let b = v3(fin_pt(s, FinRudder::V1, FinRudder::hinge(FinRudder::V1), 0.0));
        let rg = fin_piece(s, FinRudder::V0, FinRudder::V1, Fb::F(&f_hinge), Fb::N(1.0), 8);
        rud[si] = k::hinged(&mut md, g, rg, &[&grey], a, b, &format!("rudder{ss}"));
        fin_tip[si] = v3(fin_pt(s, FIN_H, fin_te(FIN_H) - 0.1, 0.0));
        let on_fin = |md: &mut Model, tex: &str, w: f64, h: f64, z: f64, vv: f64, name: &str| {
            let piv = md.add_group(g, "");
            md.graph[piv].position = v3(fin_pt(s, vv, z, 0.05));
            rot(md, piv, |e| e.z = -s * ft.cant);
            let d = k::decal(md, Some(tex), w, h, piv, name, false);
            rot(md, d, |e| e.y = s * PI / 2.0);
            d
        };
        on_fin(&mut md, &format!("fsdFinW{fsd_no}"), 0.5, 0.5, fin_le(FIN_H - 0.32) + 0.62, FIN_H - 0.32, "finNumber");
        on_fin(&mut md, &format!("buno{buno}"), 0.6, 0.11, fin_le(0.35) + 1.35, 0.35, "bunoFin");
    }
    // national insignia: top of the left wing, underside of the right wing
    {
        let xs = 3.3;
        let zc = 0.9;
        let c = wing_te(xs) - wing_le(xs);
        let ht = wing_tc(xs) * c / 2.0 * 0.85;
        let up = k::decal(&mut md, Some("starBar"), 1.5, 0.75, g, "wingStarTop", false);
        md.graph[up].position = v(-xs, wing_y(xs) + ht + 0.01, zc);
        md.graph[up].set_rotation(Euler::new(-PI / 2.0, 0.0, 0.0, Order::XYZ));
        md.graph[up].rotate_y(-w.dihedral);
        let dn = k::decal(&mut md, Some("starBar"), 1.16, 0.58, g, "wingStarLow", false);
        md.graph[dn].position = v(xs, wing_y(xs) - ht - 0.01, zc);
        md.graph[dn].set_rotation(Euler::new(PI / 2.0, 0.0, PI, Order::XYZ));
    }

    // ---- all-moving stabilators
    let st = HG.stab;
    let mut stab = [g; 2];
    for (si, s) in [-1.0, 1.0].into_iter().enumerate() {
        let ss = if s < 0.0 { "L" } else { "R" };
        let tc = |_x: f64| st.tc;
        let map = |x: f64, z: f64, h: f64| [s * x, stab_y(x) + h, z];
        let mut a = Airfoil::new(st.x0, st.tip - 0.02, &stab_le_r, &stab_te, &tc, &map);
        a.nu = 12;
        a.nc = 12;
        a.split = true;
        a.cap1 = true;
        let geo = outward(airfoil_geo(&a));
        let p0 = v(s * st.x0, stab_y(st.x0), st.pivot_z);
        let p1 = v(s * st.tip, stab_y(st.tip), st.pivot_z);
        let (a, b) = if s > 0.0 { (p0, p1) } else { (p1, p0) };
        stab[si] = k::hinged(&mut md, g, geo, &pair2, a, b, &format!("stab{ss}"));
    }

    // ---- spine speedbrake
    let sb = [2.85, 4.05];
    let sb_y = |z: f64| hgeo.fuse_t(z) + 0.012;
    {
        let mut bw = box_geometry(0.56, 0.02, sb[1] - sb[0]);
        bw.translate(0.0, (sb_y(sb[0]) + sb_y(sb[1])) / 2.0 - 0.02, (sb[0] + sb[1]) / 2.0);
        bw.rotate_x(0.0);
        k::mesh(&mut md, bw, &black, g, "brakeWell");
    }
    let bg = airkit::slab(
        &[
            sp(-0.3, sb[0], 0.04, None),
            sp(0.3, sb[0], 0.04, None),
            sp(0.27, sb[1], 0.03, None),
            sp(-0.27, sb[1], 0.03, None),
        ],
        |a, b, w| [a, sb_y(b) + w, b],
    );
    let brake =
        k::hinged(&mut md, g, bg, &[&grey], v(-0.3, sb_y(sb[0]), sb[0]), v(0.3, sb_y(sb[0]), sb[0]), "speedbrake");

    // ---- windscreen and canopy
    let ws = md.add_group(g, "windscreen");
    k::mesh(&mut md, hgeo.canopy_geo(HG.z_ws, HG.z_bow, 0.0, 24, 0), &glass, ws, "windscreenGlass");
    k::mesh(&mut md, tube_g(&hgeo.canopy_hoop(HG.z_bow, 0.02, 14), 0.032), &frame_m, ws, "windscreenBow");
    k::mesh(&mut md, tube_g(&hgeo.canopy_hoop(HG.z_ws + 0.03, 0.012, 14), 0.022), &frame_m, ws, "windscreenBase");
    for s in [-1.0, 1.0] {
        let pts = hgeo.canopy_sill_pts(s, HG.z_ws + 0.03, HG.z_bow, 4, 0.012);
        k::mesh(&mut md, tube_g(&pts, 0.022), &frame_m, ws, "windscreenSide");
    }
    // what you see of the cockpit from outside
    let ext = md.add_group(g, "extCockpit");
    {
        let tub_m = k::m_mat(&mut md, "", 0x2e3236, &Opts { side: Some(Side::Back), ..Opts::default() });
        let seat_m = k::m_mat(&mut md, "", 0x3a3f44, &Opts::default());
        let pad_m = k::m_mat(&mut md, "", 0x4a5040, &Opts::default());
        let (z0, z1, sz) = (HG.z_ws + 0.55, HG.z_canopy_end - 0.32, Jet0::SEAT[2]);
        let bx = |w: f64, h: f64, d: f64, rx: Option<f64>, t: [f64; 3]| {
            let mut b = box_geometry(w, h, d);
            if let Some(r) = rx {
                b.rotate_x(r);
            }
            b.translate(t[0], t[1], t[2]);
            b
        };
        k::mesh(&mut md, bx(0.76, 0.95, z1 - z0, None, [0.0, 0.14, (z0 + z1) / 2.0]), &tub_m, ext, "tub");
        let gm1 = k::m_mat(&mut md, "", 0x1c1e20, &Opts::default());
        k::mesh(&mut md, bx(0.72, 0.1, 0.42, None, [0.0, 0.62, HG.z_bow + 0.32]), &gm1, ext, "glareshield");
        let gm2 = k::m_mat(&mut md, "", 0x26292c, &Opts::default());
        k::mesh(&mut md, bx(0.7, 0.42, 0.06, None, [0.0, 0.38, HG.z_bow + 0.52]), &gm2, ext, "panelFace");
        k::mesh(&mut md, bx(0.2, 0.2, 0.012, Some(-0.25), [0.0, 0.82, HG.z_bow + 0.38]), &frame_m, ext, "hudFrame");
        k::mesh(&mut md, bx(0.5, 0.12, 0.5, None, [0.0, 0.0, sz - 0.05]), &seat_m, ext, "seatPan");
        k::mesh(&mut md, bx(0.5, 0.78, 0.14, Some(-0.21), [0.0, 0.38, sz + 0.24]), &seat_m, ext, "seatBack");
        k::mesh(&mut md, bx(0.36, 0.3, 0.22, Some(-0.21), [0.0, 0.9, sz + 0.36]), &pad_m, ext, "headbox");
        let mut tg_ = torus_geometry(0.07, 0.014, 6.0, 12.0, PI);
        tg_.translate(0.0, 1.04, sz + 0.33);
        let gm3 = k::m_mat(&mut md, "", 0xd8b018, &Opts::default());
        k::mesh(&mut md, tg_, &gm3, ext, "faceCurtain");
    }
    // the canopy rails / cockpit coaming
    for s in [-1.0, 1.0] {
        let mut pos: Vec<f64> = Vec::new();
        let mut idx: Vec<u32> = Vec::new();
        let n = 40;
        let (z0, z1) = (HG.z_ws + 0.02, HG.z_canopy_end - 0.25);
        for i in 0..=n {
            let z = z0 + (z1 - z0) * i as f64 / n as f64;
            let wz = canopy_w(z);
            let y = sill(z) - 0.015;
            pos.extend_from_slice(&[s * (wz - 0.16), y - 0.01, z, s * (wz + 0.05), y, z]);
            if i > 0 {
                let kk = ((i - 1) * 2) as u32;
                if s > 0.0 {
                    idx.extend_from_slice(&[kk, kk + 1, kk + 2, kk + 1, kk + 3, kk + 2]);
                } else {
                    idx.extend_from_slice(&[kk, kk + 2, kk + 1, kk + 1, kk + 2, kk + 3]);
                }
            }
        }
        let mut cgm = BufferGeometry::new();
        cgm.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
        cgm.set_index(idx);
        cgm.compute_vertex_normals();
        let cm = k::m_mat(&mut md, "", 0x26292c, &Opts { side: Some(Side::Double), ..Opts::default() });
        k::mesh(&mut md, cgm, &cm, g, "coaming");
    }
    let cg = md.add_group(g, "canopy");
    md.graph[cg].position = v3(Jet0::CANOPY_HINGE);
    let cv = md.add_group(cg, "");
    md.graph[cv].position = v3(Jet0::CANOPY_HINGE).negate();
    k::mesh(&mut md, hgeo.canopy_geo(HG.z_bow + 0.01, HG.z_canopy_end, 0.0, 28, 0), &glass, cv, "canopyGlass");
    k::mesh(&mut md, tube_g(&hgeo.canopy_hoop(HG.z_bow + 0.04, 0.02, 14), 0.026), &frame_m, cv, "canopyBow");
    k::mesh(&mut md, tube_g(&hgeo.canopy_hoop(HG.z_canopy_end - 0.06, 0.01, 12), 0.04), &frame_m, cv, "canopyAft");
    for s in [-1.0, 1.0] {
        let pts = hgeo.canopy_sill_pts(s, HG.z_bow + 0.02, HG.z_canopy_end - 0.04, 10, 0.02);
        k::mesh(&mut md, tube_g(&pts, 0.03), &frame_m, cv, "canopySill");
    }
    {
        let mut hb = box_geometry(0.05, 0.12, 0.05);
        hb.translate(0.0, Jet0::CANOPY_HINGE[1] + 0.06, Jet0::CANOPY_HINGE[2] - 0.03);
        k::mesh(&mut md, hb, &frame_m, cv, "canopyHinge");
    }

    // ---- engines
    let nz = HG.noz;
    let lp = nz.r_base - 0.02;
    let mut eng = Vec::new();
    for s in [-1.0, 1.0] {
        let e = md.add_group(g, if s < 0.0 { "engineL" } else { "engineR" });
        md.graph[e].position = v(s * nz.x, nz.y, 0.0);
        let sh = k::mesh(&mut md, airkit::cyl_z(nz.r_base, lp, 0.3, 20.0, true), &metal, e, "shroud");
        md.graph[sh].position.z = nz.z0 + 0.15;
        let pet = airkit::cyl_z(lp, lp, HG.nozzle_exit - nz.z0 - 0.3, 20.0, true);
        let mut base = Vec::new();
        {
            let pp = pet.position();
            for i in 0..pp.count() {
                if pp.get_z(i) > 0.0 {
                    base.push((i, pp.get_x(i) / lp, pp.get_y(i) / lp));
                }
            }
        }
        let pm = k::m_mat(
            &mut md,
            "",
            0x3c3f43,
            &Opts { shininess: Some(60.0), side: Some(Side::Double), ..Opts::default() },
        );
        let petals = k::mesh(&mut md, pet, &pm, e, "petals");
        md.graph[petals].position.z = (nz.z0 + 0.3 + HG.nozzle_exit) / 2.0;
        let lm = k::m_mat(&mut md, "", 0x111213, &Opts { side: Some(Side::Back), ..Opts::default() });
        let ln = k::mesh(&mut md, airkit::cyl_z(0.29, 0.29, 0.8, 16.0, true), &lm, e, "liner");
        md.graph[ln].position.z = nz.z0 + 0.25;
        let face_m = k::b_mat(&mut md, "", 0x000000);
        let face = k::mesh(&mut md, circle_geometry(0.30, 16.0, 0.0, 2.0 * PI), &face_m, e, "burnerFace");
        md.graph[face].position.z = nz.z0 - 0.1;
        let tm = k::m_mat(&mut md, "", 0x1a1a1a, &Opts::default());
        let tc = k::mesh(&mut md, airkit::cyl_z(0.13, 0.0, 0.3, 8.0, false), &tm, e, "tailCone");
        md.graph[tc].position.z = nz.z0 + 0.05;
        let mut cone = cylinder_geometry_with(CylinderParams {
            radius_top: 0.0,
            radius_bottom: 1.0,
            height: 1.0,
            radial_segments: 12.0,
            height_segments: 1.0,
            open_ended: true,
            ..Default::default()
        });
        cone.rotate_x(PI / 2.0);
        cone.translate(0.0, 0.0, 0.5);
        let fl = md.add_group(e, "afterburner");
        md.graph[fl].position.z = HG.nozzle_exit + 0.02;
        let om = k::add_m(&mut md, "", 0xff8a3a);
        let outer = k::mesh(&mut md, cone.clone(), &om, fl, "abOuter");
        let cm = k::add_m(&mut md, "", 0x9cc2ff);
        let core = k::mesh(&mut md, cone, &cm, fl, "abCore");
        let dm = k::add_m(&mut md, "", 0xd8e8ff);
        let diamonds =
            (0..4).map(|_| k::mesh(&mut md, sphere_geometry(1.0, 8.0, 4.0), &dm, fl, "shockDiamond")).collect();
        eng.push(JetEngine { group: e, petals, base, face_m, fl, outer, core, dm, diamonds, ph: s * 1.7 });
    }
    // stabilator actuator fairings
    for s in [-1.0, 1.0] {
        let a = HG.act;
        let xo = |z: f64| {
            let t = a.xo;
            for i in 1..t.len() {
                if z <= t[i][0] {
                    return t[i - 1][1] + (t[i][1] - t[i - 1][1]) * (z - t[i - 1][0]) / (t[i][0] - t[i - 1][0]);
                }
            }
            t[t.len() - 1][1]
        };
        let poly = [
            sp(0.62, a.z0, 0.2, None),
            sp(xo(a.z0), a.z0, 0.2, None),
            sp(xo(5.6), 5.6, a.h, None),
            sp(xo(a.z1), a.z1, 0.14, None),
            sp(0.62, a.z1, 0.14, None),
        ];
        k::mesh(&mut md, airkit::slab(&poly, |a, b, w| [s * a, nz.y + w, b]), &grey, g, "actFairing");
    }

    // ---- landing gear
    let wheel = |md: &mut Model, r: f64, w: f64, parent: ObjId, x: f64, y: f64, z: f64| {
        let wg = md.add_group(parent, "");
        md.graph[wg].position = v(x, y, z);
        let mut t = cylinder_geometry(r, r, w, 16.0);
        t.rotate_z(PI / 2.0);
        k::mesh(md, t, &tyre, wg, "tyre");
        let mut h = cylinder_geometry(r * 0.55, r * 0.55, w + 0.02, 10.0);
        h.rotate_z(PI / 2.0);
        k::mesh(md, h, &gear, wg, "hub");
        wg
    };
    let np = v(0.0, -0.62, Jet0::GEAR_NOSE[2]);
    let nose = md.add_group(g, "noseGear");
    md.graph[nose].position = np;
    let steer = md.add_group(nose, "");
    let nwy = Jet0::GEAR_NOSE[1] + Jet0::WHEEL_R_NOSE - np.y;
    k::rod(&mut md, v(0.0, 0.02, 0.0), v(0.0, nwy + 0.45, 0.0), 0.13, &gear, steer, "noseStrut");
    let n_sl = md.add_group(steer, "noseOleo");
    let slm = k::m_mat(&mut md, "", 0xeef0f2, &Opts { shininess: Some(80.0), ..Opts::default() });
    k::rod(&mut md, v(0.0, nwy + 0.55, 0.0), v(0.0, nwy, 0.0), 0.09, &slm, n_sl, "noseSlider");
    k::mesh(&mut md, airkit::box_g(0.44, 0.08, 0.08, 0.0, nwy, 0.0), &gear, n_sl, "noseAxle");
    wheel(&mut md, Jet0::WHEEL_R_NOSE, 0.17, n_sl, -0.2, nwy, 0.0);
    wheel(&mut md, Jet0::WHEEL_R_NOSE, 0.17, n_sl, 0.2, nwy, 0.0);
    let lbm = k::m_mat(&mut md, "", 0x9aa0a6, &Opts::default());
    let launch_bar =
        k::rod(&mut md, v(0.0, nwy + 0.25, -0.12), v(0.0, -2.05 - np.y + 0.04, -0.85), 0.07, &lbm, n_sl, "launchBar");
    let txm = k::m_mat(&mut md, "", 0xfff6d0, &Opts { emissive: Some(0x444030), ..Opts::default() });
    k::mesh(&mut md, airkit::box_g(0.12, 0.12, 0.05, 0.0, -0.45, -0.1), &txm, steer, "taxiLight");
    let mut mains = Vec::new();
    for s in [-1.0, 1.0] {
        let p0 = v(s * 1.12, -0.72, 0.3);
        let wc = v(s * HG.main_wheel[0], Jet0::GEAR_MAIN_R[1] + Jet0::WHEEL_R_MAIN, 0.6);
        let aa = v(s * 1.34, wc.y, 0.6);
        let mg = md.add_group(g, if s < 0.0 { "mainGearL" } else { "mainGearR" });
        md.graph[mg].position = p0;
        let u = aa.sub(p0).normalize();
        k::rod(&mut md, Vector3::ZERO, u.multiply_scalar(0.62), 0.15, &gear, mg, "mainStrut");
        k::rod(&mut md, v(s * -0.3, -0.12, 0.45), u.multiply_scalar(0.45), 0.06, &gear, mg, "mainBrace");
        let sl = md.add_group(mg, "");
        let a = aa.sub(p0);
        let w = wc.sub(p0);
        let om = k::m_mat(&mut md, "", 0xeef0f2, &Opts { shininess: Some(80.0), ..Opts::default() });
        k::rod(&mut md, u.multiply_scalar(0.45), a, 0.1, &om, sl, "mainOleo");
        k::mesh(&mut md, airkit::box_g(0.22, 0.07, 0.07, (a.x + w.x) / 2.0, a.y, a.z), &gear, sl, "mainAxle");
        wheel(&mut md, Jet0::WHEEL_R_MAIN, 0.28, sl, w.x, w.y, w.z);
        let frame = |d: Vector3, ax: Vector3| {
            let a2 = ax.add_scaled_vector(d, -ax.dot(d)).normalize();
            Matrix4::make_basis(d, a2, Vector3::cross_vectors(d, a2))
        };
        let t = v(-0.5 * s, 0.12, -1.0).normalize();
        let q_up =
            Quaternion::from_rotation_matrix(&frame(t, v(s, 0.0, 0.0)).multiply(&frame(u, v(s, 0.0, 0.0)).transpose()));
        mains.push(JetMain { mg, sl, u, k: 1.0 / -u.y, q_up });
    }

    // ---- tailhook
    let hook = md.add_group(g, "tailhook");
    md.graph[hook].position = v3(HG.hook.pivot);
    let hl = HG.hook.len;
    let ham = k::m_mat(&mut md, "", 0x60666b, &Opts::default());
    k::mesh(&mut md, airkit::box_g(0.08, 0.08, hl - 0.15, 0.0, 0.0, (hl - 0.15) / 2.0), &ham, hook, "hookArm");
    let hsm = k::m_mat(&mut md, "", 0xe8e8e8, &Opts::default());
    k::mesh(&mut md, airkit::box_g(0.1, 0.12, 0.22, 0.0, -0.02, hl - 0.1), &hsm, hook, "hookShoe");
    k::mesh(&mut md, airkit::box_g(0.09, 0.09, 0.09, 0.0, 0.0, 0.0), &dark, hook, "");

    // ---- lights
    let light_g = md.add_group(g, "lights");
    let bulb = |md: &mut Model, c: u32, r: f64, p: Vector3, name: &str| {
        let bm = k::b_mat(md, "", c);
        let o = k::mesh(md, sphere_geometry(r, 6.0, 4.0), &bm, light_g, name);
        md.graph[o].position = p;
        o
    };
    let lex_e = *hgeo.lex_outline(36).iter().find(|p| p[1] > -2.4).expect("lex point");
    bulb(&mut md, 0xff2a1a, 0.05, v(-lex_e[0], Lex::Y_OUT + 0.03, lex_e[1]), "navRed");
    bulb(&mut md, 0x2aff5a, 0.05, v(lex_e[0], Lex::Y_OUT + 0.03, lex_e[1]), "navGreen");
    bulb(&mut md, 0xffffff, 0.045, v(0.0, nz.y + 0.3, nz.z0 + 0.7), "tailLight");
    let strobes = [
        bulb(&mut md, 0xffffff, 0.07, fin_tip[0].add(v(-0.03, 0.05, 0.0)), "strobeL"),
        bulb(&mut md, 0xffffff, 0.07, fin_tip[1].add(v(0.03, 0.05, 0.0)), "strobeR"),
    ];
    let beacons = [
        bulb(&mut md, 0xff3020, 0.07, v(0.0, hgeo.fuse_t(1.2) + 0.04, 1.2), "beacon"),
        bulb(&mut md, 0xff3020, 0.07, v(0.0, -0.92, -1.0), "beaconLow"),
    ];
    let form_m = k::b_mat(&mut md, "", 0x8fd060);
    let on_skin_strip = |z: f64, y: f64, s: f64| {
        let ph = fs0.y_to_phi(z, y, s);
        let p = fs0.at(z, ph);
        let n = fs0.normal(z, ph);
        (v3(p), v3(n))
    };
    for s in [-1.0, 1.0] {
        let f1 = on_skin_strip(-7.4, 0.15, s);
        let f2 = on_skin_strip(2.9, 0.1, s);
        for (p, n) in [f1, f2] {
            let o = k::mesh(&mut md, airkit::box_g(0.02, 0.05, 0.6, 0.0, 0.0, 0.0), &form_m, light_g, "formation");
            md.graph[o].position = p.add_scaled_vector(n, 0.012);
            rot(&mut md, o, |e| e.y = m::atan2(n.x, n.z) - s * PI / 2.0);
        }
        let t = k::mesh(&mut md, airkit::box_g(0.02, 0.05, 0.6, 0.0, 0.0, 0.0), &form_m, light_g, "formation");
        md.graph[t].position = v3(fin_pt(s, FIN_H - 0.45, fin_le(FIN_H - 0.45) + 0.6, 0.04));
        rot(&mut md, t, |e| e.z = -s * ft.cant);
    }

    // ---- stores: wingtip AIM-9Ls and four Mk 82s, one draw per paint per store
    let by_key = |parts: Vec<(BufferGeometry, &'static str)>| -> Vec<(BufferGeometry, &'static str)> {
        let mut keys: Vec<&'static str> = Vec::new();
        let mut groups: Vec<Vec<BufferGeometry>> = Vec::new();
        for (geo, kk) in parts {
            match keys.iter().position(|x| *x == kk) {
                Some(i) => groups[i].push(geo),
                None => {
                    keys.push(kk);
                    groups.push(vec![geo]);
                }
            }
        }
        keys.into_iter().zip(groups).map(|(kk, mut gs)| (airkit::merge(&mut gs), kk)).collect()
    };
    let aim_mat = |md: &mut Model| -> Vec<(&'static str, String)> {
        vec![
            ("body", k::m_mat(md, "", 0xd2d4d0, &Opts::default())),
            ("fin", k::m_mat(md, "", 0xd2d4d0, &Opts::default())),
            ("gcs", k::m_mat(md, "", 0x3a3d40, &Opts::default())),
            (
                "dome",
                k::m_mat(md, "", 0x2b3a44, &Opts { shininess: Some(90.0), rk: Rk::Role("lamp"), ..Opts::default() }),
            ),
            ("yellow", k::m_mat(md, "", 0xc8a040, &Opts::default())),
            ("brown", k::m_mat(md, "", 0x6e4a2c, &Opts::default())),
            ("metal", k::m_mat(md, "", 0x8a8f93, &Opts::default())),
        ]
    };
    let aim_mats = aim_mat(&mut md);
    let aim_geos = by_key(aim9l_parts());
    let mut aam = [g; 2];
    for (i, p) in Jet0::AAM.iter().enumerate() {
        let o = md.add_group(g, if i > 0 { "aim9R" } else { "aim9L" });
        md.graph[o].position = v3(*p);
        for (geo, kk) in &aim_geos {
            let mk = &aim_mats.iter().find(|x| x.0 == *kk).unwrap().1;
            k::mesh(&mut md, geo.clone(), mk, o, "aim9part");
        }
        aam[i] = o;
    }
    let bomb_mats: Vec<(&str, String)> = vec![
        ("body", k::m_mat(&mut md, "", 0x4a5032, &Opts::default())),
        ("fin", k::m_mat(&mut md, "", 0x4a5032, &Opts::default())),
        ("yellow", k::m_mat(&mut md, "", 0xc8b040, &Opts::default())),
        ("metal", k::m_mat(&mut md, "", 0x8a8f93, &Opts::default())),
    ];
    let bomb_geos = by_key(mk82_parts());
    let mut bombs = [g; 4];
    for (i, p) in Jet0::BOMB.iter().enumerate() {
        let o = md.add_group(g, &format!("mk82_{i}"));
        md.graph[o].position = v3(*p);
        for (geo, kk) in &bomb_geos {
            let mk = &bomb_mats.iter().find(|x| x.0 == *kk).unwrap().1;
            k::mesh(&mut md, geo.clone(), mk, o, "mk82part");
        }
        bombs[i] = o;
    }

    // ---- levels: the far level is the whole airframe in two draws
    {
        let mut w2 = Vec::new();
        let mut b2 = Vec::new();
        for s in [-1.0, 1.0] {
            let map = |x: f64, z: f64, h: f64| [s * x, wing_y(x) + h, z];
            let mut a = Airfoil::new(w.x0, w.tip_x, &wing_le, &wing_te, &wing_tc, &map);
            a.nu = 4;
            a.nc = 6;
            a.split = true;
            b2.push(outward(airfoil_geo(&a)));
            let tc = |_x: f64| HG.stab.tc;
            let smap = |x: f64, z: f64, h: f64| [s * x, stab_y(x) + h, z];
            let mut a = Airfoil::new(HG.stab.x0, HG.stab.tip - 0.02, &stab_le_r, &stab_te, &tc, &smap);
            a.nu = 4;
            a.nc = 6;
            w2.push(outward(airfoil_geo(&a)));
            w2.push(fin_piece(s, -0.3, FIN_H, Fb::N(0.0), Fb::N(1.0), 4));
            b2.push(airkit::slab(&lex_poly(10), |a, b, w| {
                [s * a, Lex::Y_IN + (Lex::Y_OUT - Lex::Y_IN) * m::min(1.0, m::max(0.0, (a - 0.55) / 0.85)) + w, b]
            }));
        }
        w2.push(hgeo.canopy_geo(HG.z_ws, HG.z_canopy_end, 0.0, 8, 1));
        k::mesh(&mut md, airkit::merge(&mut w2), &grey, lod[2], "farWhite");
        k::mesh(&mut md, airkit::merge(&mut b2), &blue, lod[2], "farBlue");
    }
    let mut lods = vec![lod::create_lod(&mut md, g, &[(lod[0], Some(150.0)), (lod[1], Some(700.0)), (lod[2], None)])];
    let mut skins = std::collections::HashSet::new();
    for l in lod {
        skins.extend(md.graph.subtree(l));
    }
    for o in md.graph.subtree(g) {
        if md.scene.meshes.contains_key(&o) && !skins.contains(&o) {
            md.scene.meshes.get_mut(&o).unwrap().geometry.compute_bounding_sphere();
            lods.extend(lod::detail(&mut md, o, 700.0, 0.0));
        }
    }

    let mut jet = Jet {
        model: md,
        fsd: (fsd_no, buno),
        surf: JetSurf { lef, flap, ail, rud, stab, fin_tip },
        brake,
        canopy: cg,
        windscreen: ws,
        ext,
        shell: vec![cg, ws, ext],
        nose,
        steer,
        nose_oleo: n_sl,
        launch_bar,
        mains,
        hook,
        eng,
        aam,
        bombs,
        lights: light_g,
        strobes,
        beacons,
        fuselage: fuse,
        lod,
        lods,
        canvases: canvas_list(fsd_no, buno),
        hook_a: HG.hook.up,
    };
    jet.animate(&JetLook::default(), 0.0, 0.0, false);
    jet
}

impl Jet {
    /// `animate(s = {}, dt = 0, time = 0, inside = false)`
    pub fn animate(&mut self, s: &JetLook, _dt: f64, time: f64, inside: bool) {
        let md = &mut self.model;
        let sf = &self.surf;
        let (stab, sd, ail, rud) = (s.stab, s.stab_diff, s.ail, s.rud);
        rot(md, sf.stab[1], |e| e.x = -(stab + sd));
        rot(md, sf.stab[0], |e| e.x = -(stab - sd));
        rot(md, sf.ail[1], |e| e.x = -ail);
        rot(md, sf.ail[0], |e| e.x = ail);
        rot(md, sf.rud[1], |e| e.x = rud);
        rot(md, sf.rud[0], |e| e.x = rud);
        let fp = s.flap * 0.78;
        let le = -s.lef * 0.6;
        for i in [1, 0] {
            rot(md, sf.flap[i], |e| e.x = fp);
        }
        for i in [1, 0] {
            rot(md, sf.lef[i], |e| e.x = le);
        }
        rot(md, self.brake, |e| e.x = -s.brake * 1.05);
        rot(md, self.canopy, |e| e.x = s.canopy * Jet0::CANOPY_OPEN);
        let gd = clamp(s.gear, 0.0, 1.0);
        let wow = s.wow.unwrap_or([0.0; 3]);
        let up = 1.0 - gd;
        rot(md, self.nose, |e| e.x = up * 1.7);
        rot(md, self.steer, |e| e.y = -s.steer * gd);
        md.graph[self.nose_oleo].position.y = m::min(0.3, wow[0]);
        md.graph[self.launch_bar].visible = s.launch_bar && gd > 0.98;
        for i in 0..2 {
            let mg = &self.mains[i];
            let c = m::min(0.3, wow[i + 1]) * mg.k;
            md.graph[mg.sl].position = v(-mg.u.x * c, -mg.u.y * c, -mg.u.z * c);
            md.graph[mg.mg].set_quaternion(Quaternion::slerp_quaternions(
                Quaternion::IDENTITY,
                mg.q_up,
                smoothstep(up, 0.0, 1.0),
            ));
        }
        self.hook_a = Jet0::HOOK_UP + (Jet0::hook_down() - Jet0::HOOK_UP) * clamp(s.hook, 0.0, 1.0);
        let ha = self.hook_a;
        rot(md, self.hook, |e| e.x = ha);
        for i in 0..2 {
            let e = &self.eng[i];
            let kk = HG.noz.r_exit + 0.10 * clamp(s.nozzle[i], 0.0, 1.0);
            {
                let pa = md.scene.meshes.get_mut(&e.petals).unwrap().geometry.attribute_mut("position").unwrap();
                for &(idx, x, y) in &e.base {
                    pa.set_component(idx, 0, x * kk);
                    pa.set_component(idx, 1, y * kk);
                }
            }
            let a = clamp(s.ab[i], 0.0, 1.0);
            let heat = m::pow(m::max(0.0, (s.n[i] - 0.7) / 0.35), 2.0) * 0.35 + a * 0.6;
            let col = Color { r: heat * 1.0, g: heat * 0.45, b: heat * 0.15 + a * 0.25 };
            lod::set_base(md, &e.face_m, |mm| mm.color = col);
            md.graph[e.fl].visible = a > 0.01;
            if a > 0.01 {
                let fk = 1.0 + 0.07 * m::sin(time * 41.0 + e.ph) + 0.05 * m::sin(time * 67.0 + e.ph * 3.0);
                let l = (0.6 + 4.4 * a) * fk;
                let br = if inside { 0.5 } else { 1.0 };
                md.graph[e.outer].scale = v(kk * 1.02, kk * 1.02, l);
                md.graph[e.core].scale = v(kk * 0.6, kk * 0.6, l * 0.62);
                let ok = md.scene.meshes[&e.outer].material.clone();
                md.material_mut(&ok).unwrap().opacity = (0.16 + 0.22 * a) * br;
                let ck = md.scene.meshes[&e.core].material.clone();
                md.material_mut(&ck).unwrap().opacity = (0.35 + 0.35 * a) * br;
                let op = 0.85 * a * br;
                lod::set_base(md, &e.dm, |mm| mm.opacity = op);
                for (d, &o) in e.diamonds.iter().enumerate() {
                    let d = d as f64;
                    let z = (0.45 + 0.75 * d) * (0.75 + 0.25 * a) * fk;
                    md.graph[o].visible = z < l * 0.7;
                    md.graph[o].position.z = z;
                    let r = kk * (0.62 - 0.08 * d);
                    md.graph[o].scale = v(r * 0.5, r * 0.5, 0.28 * (1.0 - 0.15 * d));
                }
            }
        }
        let lit = s.lights;
        md.graph[self.lights].visible = lit;
        if lit {
            let st = time % 1.1 < 0.07;
            md.graph[self.strobes[0]].visible = st;
            md.graph[self.strobes[1]].visible = st;
            let bc = (time + 0.55) % 1.1 < 0.12;
            md.graph[self.beacons[0]].visible = bc;
            md.graph[self.beacons[1]].visible = bc;
        }
        match s.stores {
            Some((aam, bomb)) => {
                md.graph[self.aam[0]].visible = aam[0];
                md.graph[self.aam[1]].visible = aam[1];
                for i in 0..4 {
                    md.graph[self.bombs[i]].visible = bomb[i];
                }
            }
            None => {
                for o in self.aam.iter().chain(self.bombs.iter()) {
                    md.graph[*o].visible = true;
                }
            }
        }
        for &o in &self.shell {
            md.graph[o].visible = !inside;
        }
    }

    /// `hookTip()`
    pub fn hook_tip(&self) -> Vector3 {
        let hp = HG.hook.pivot;
        v(hp[0], hp[1] - HG.hook.len * m::sin(self.hook_a), hp[2] + HG.hook.len * m::cos(self.hook_a))
    }
}
