//! `game/js/units/air/rwmodel.js`: the RUNAWAY aircraft, as data: the RW-4 SHRIKE fighter drone (matte ceramic, cyan
//! emissive seams, a sensor cluster for a cockpit), the seized MQ-9 REAPER (a photo fit: USAF fact sheet and dated USAF
//! photographs) with its RUNAWAY refit, and the SHAHED-style one-way delta drone. Each `animate` poses the moving parts
//! from the sim (the Reaper's and the Shahed's prop phase kept as the JS keeps it).
//!
//! No LOD registry on these (the JS gives them none).

use crate::meshkit::{self as k, CanvasTex, v};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, ObjId, Order, Vector3};
use ngc_geo::airkit::{self, SlabPt};
use ngc_geo::gamemats::{self as gm, DetailSpec, Opts, Rk};
use ngc_geo::primitives::{
    ConeParams, SphereParams, box_geometry, circle_geometry, cone_geometry_with, cylinder_geometry, plane_geometry,
    sphere_geometry, sphere_geometry_with, torus_geometry,
};
use ngc_geo::{Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// rwfm.js `SHRIKE.GEAR`, `REAPER.GEAR`: nose, left, right contact points
pub const SHRIKE_GEAR: [[f64; 3]; 3] = [[0.0, -1.55, -3.4], [-1.3, -1.55, 0.6], [1.3, -1.55, 0.6]];
pub const REAPER_GEAR: [[f64; 3]; 3] = [[0.0, -1.7, -2.93], [-1.75, -1.7, 0.2], [1.75, -1.7, 0.2]];

fn sp(a: f64, b: f64, t: f64) -> SlabPt {
    SlabPt { a, b, thick: t, below: None }
}
fn slab(p: &[[f64; 3]], map: impl Fn(f64, f64, f64) -> [f64; 3]) -> ngc_geo::BufferGeometry {
    let pts: Vec<SlabPt> = p.iter().map(|q| sp(q[0], q[1], q[2])).collect();
    airkit::slab(&pts, map)
}
fn v3(a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}
fn rot(md: &mut Model, o: ObjId, f: impl FnOnce(&mut Euler)) {
    let mut e = md.graph[o].rotation();
    f(&mut e);
    md.graph[o].set_rotation(e);
}
fn role(r: &'static str) -> Opts<'static> {
    Opts { rk: Rk::Role(r), ..Opts::default() }
}
fn basic(md: &mut Model, c: u32, transparent: bool, opacity: f64) -> String {
    md.add_material(Material {
        kind: MaterialKind::Basic,
        color: Color::from_hex(c as f64),
        transparent,
        opacity,
        depth_write: !transparent,
        side: if transparent { Side::Double } else { Side::Front },
        ..Material::default()
    })
}
fn rw_tex(text: &str) -> String {
    format!("rwmark{text}")
}
/// The canvas a RUNAWAY stencil names (`rwTex(text)`: meshkit.js `drawRunawayMark`).
pub fn rw_canvas(text: &str) -> CanvasTex {
    CanvasTex {
        key: rw_tex(text),
        width: 256,
        height: 64,
        recipe: format!(
            "meshkit.js drawRunawayMark: a cyan (#7ff6ff) IFF strip (y 0.3 h .. 0.7 h) with \"\u{25C7} {text} \u{25C7}\", bold \
             monospace at 0.3 h, #0e1418, centred"
        ),
    }
}

// ============================================================================================ RW-4 SHRIKE

/// What the SHRIKE's and REAPER's `animate(A, dt, time)` read (`A.surf || {}`, `A.eng[0].n`, `A.gear ?? 0`, `A.prop`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RwLook {
    pub stab: f64,
    pub ail: f64,
    pub rud: f64,
    pub flap: f64,
    /// `A.eng[0].n` when the sim has engines
    pub eng_n: Option<f64>,
    pub gear: Option<f64>,
    /// the REAPER's `A.prop` (`?? 0.6`)
    pub prop: Option<f64>,
}

pub struct Shrike {
    pub model: Model,
    pub elev: [ObjId; 2],
    pub rud: [ObjId; 2],
    pub glow: ObjId,
    pub glow_m: String,
    pub seam_m: String,
    pub gear: ObjId,
    pub nozzles: [Vector3; 1],
    pub tips: [Vector3; 2],
    pub canvases: Vec<CanvasTex>,
}

/// `buildShrikeModel()`
pub fn build_shrike_model() -> Shrike {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "shrike".into();
    let ceram = k::m_mat(
        &mut md,
        "ceram",
        0xd6d3cb,
        &Opts {
            shininess: Some(6.0),
            rk: Rk::Spec { role: Some("ceramic"), detail: DetailSpec::Preset(gm::DETAIL_RW) },
            ..Opts::default()
        },
    );
    let comp = k::m_mat(&mut md, "comp", 0x2a2d32, &Opts { shininess: Some(10.0), ..role("ceramic") });
    let dark = k::m_mat(&mut md, "dark", 0x111316, &role("dark"));
    let seam = k::b_mat(&mut md, "seam", 0x8ff8ff);
    let lens =
        k::m_mat(&mut md, "lens", 0x0a1418, &Opts { emissive: Some(0x0b4048), shininess: Some(90.0), ..role("lamp") });
    let p: [(f64, [[f64; 2]; 3]); 9] = [
        (-6.2, [[0.0, -0.05], [0.0, -0.05], [0.0, -0.05]]),
        (-5.4, [[0.0, 0.16], [0.42, -0.02], [0.0, -0.2]]),
        (-4.2, [[0.0, 0.36], [0.78, 0.0], [0.0, -0.36]]),
        (-2.6, [[0.0, 0.52], [1.25, 0.02], [0.0, -0.48]]),
        (-0.8, [[0.0, 0.62], [1.6, 0.03], [0.0, -0.55]]),
        (1.2, [[0.0, 0.58], [1.55, 0.03], [0.0, -0.52]]),
        (3.4, [[0.0, 0.44], [1.15, 0.02], [0.0, -0.4]]),
        (5.0, [[0.0, 0.26], [0.75, 0.0], [0.0, -0.26]]),
        (5.5, [[0.0, 0.18], [0.6, 0.0], [0.0, -0.2]]),
    ];
    let rings: Vec<Vec<[f64; 3]>> = p
        .iter()
        .map(|(z, h)| {
            let mut r: Vec<[f64; 3]> = h.iter().map(|&[x, y]| [x, y, *z]).collect();
            for &[x, y] in h[..2].iter().rev() {
                r.push([-x, y, *z]);
            }
            r.push(r[0]);
            r
        })
        .collect();
    k::mesh_multi(
        &mut md,
        airkit::loft(&rings, |_, kk| if kk == 0 || kk == 3 { 0 } else { 1 }, None),
        &[&ceram, &comp],
        g,
        "body",
    );
    for s in [-1.0, 1.0] {
        let w = slab(
            &[
                [0.9, -3.0, 0.16],
                [2.2, -0.9, 0.14],
                [4.1, 2.0, 0.08],
                [4.1, 3.0, 0.06],
                [3.2, 3.6, 0.07],
                [1.0, 3.8, 0.12],
            ],
            |a, b, w| [s * a, 0.02 + w, b],
        );
        k::mesh(&mut md, w, &ceram, g, "wing");
        let le = slab(
            &[
                [0.9, -3.0, 0.17],
                [2.2, -0.9, 0.15],
                [4.1, 2.0, 0.09],
                [3.9, 2.15, 0.09],
                [2.0, -0.75, 0.15],
                [0.85, -2.7, 0.17],
            ],
            |a, b, w| [s * a, 0.02 + w, b],
        );
        k::mesh(&mut md, le, &comp, g, "wingLE");
        k::tube(
            &mut md,
            &[
                [s * 0.3, 0.0, -5.7],
                [s * 0.78, 0.04, -4.2],
                [s * 1.25, 0.06, -2.6],
                [s * 1.6, 0.07, -0.8],
                [s * 1.55, 0.07, 1.2],
                [s * 1.15, 0.06, 3.4],
            ],
            0.022,
            &seam,
            g,
            "seam",
            16,
        );
        k::tube(
            &mut md,
            &[[s * 1.0, 0.15, -2.75], [s * 2.15, 0.13, -0.7], [s * 3.95, 0.09, 2.05]],
            0.02,
            &seam,
            g,
            "seam",
            10,
        );
        k::tube(&mut md, &[[s * 3.3, 0.1, 3.5], [s * 4.05, 0.08, 2.9]], 0.02, &seam, g, "seam", 4);
    }
    let di: Vec<Vec<[f64; 3]>> =
        [[-1.9, 0.18, 0.55], [-1.2, 0.36, 0.5], [0.6, 0.4, 0.42], [2.4, 0.28, 0.3], [3.4, 0.12, 0.18]]
            .iter()
            .map(|&[z, hgt, hw]| {
                vec![
                    [0.55 - hw, 0.5, z],
                    [0.55 - hw * 0.8, 0.5 + hgt, z],
                    [0.55 + hw * 0.8, 0.5 + hgt * 0.9, z],
                    [0.55 + hw, 0.48, z],
                ]
            })
            .collect();
    k::mesh(&mut md, airkit::loft(&di, |_, _| 0, None), &comp, g, "dorsalIntake");
    let mut im = plane_geometry(0.85, 0.17, 1.0, 1.0);
    im.rotate_y(PI);
    im.translate(0.55, 0.6, -1.92);
    let imm = k::m_mat(&mut md, "", 0x05080a, &Opts { emissive: Some(0x06363c), ..Opts::default() });
    k::mesh(&mut md, im, &imm, g, "intakeMouth");
    let sc = md.add_group(g, "");
    md.graph[sc].position = v(-0.12, 0.3, -4.1);
    let mut hump = sphere_geometry_with(SphereParams {
        radius: 0.34,
        width_segments: 10.0,
        height_segments: 6.0,
        phi_start: 0.0,
        phi_length: PI * 2.0,
        theta_start: 0.0,
        theta_length: PI / 2.0,
    });
    hump.scale(1.0, 0.6, 1.4);
    k::mesh(&mut md, hump, &comp, sc, "sensorHump");
    for [x, y, z, r] in
        [[0.0, 0.12, -0.35, 0.11], [0.17, 0.08, -0.18, 0.07], [-0.15, 0.1, -0.12, 0.06], [0.05, 0.18, 0.02, 0.05]]
    {
        let mut s = sphere_geometry(r, 8.0, 6.0);
        s.translate(x, y, z);
        k::mesh(&mut md, s, &lens, sc, "lens");
    }
    let mut lr = torus_geometry(0.16, 0.018, 4.0, 16.0, PI * 2.0);
    lr.rotate_x(PI / 2.0 - 0.3);
    lr.translate(0.0, 0.13, -0.33);
    k::mesh(&mut md, lr, &seam, sc, "lensRing");
    let mut elev = [g; 2];
    let mut rud = [g; 2];
    for (si, s) in [-1.0, 1.0].into_iter().enumerate() {
        let ss = if s < 0.0 { "L" } else { "R" };
        let cant: f64 = 0.62;
        let map = |z: f64, vv: f64, w: f64| {
            [s * (0.55 + vv * m::sin(cant) + w * m::cos(cant)), 0.3 + vv * m::cos(cant) - w * m::sin(cant), z]
        };
        k::mesh(
            &mut md,
            slab(&[[2.8, 0.0, 0.1], [4.2, 1.5, 0.06], [5.0, 1.5, 0.05], [4.9, 0.0, 0.08]], map),
            &comp,
            g,
            &format!("fin{ss}"),
        );
        let rg = slab(&[[4.9, 0.05, 0.06], [5.0, 1.45, 0.04], [5.45, 1.45, 0.03], [5.5, 0.05, 0.04]], map);
        rud[si] = k::hinged(
            &mut md,
            g,
            rg,
            &[&ceram],
            v3(map(4.9, 0.05, 0.0)),
            v3(map(5.0, 1.45, 0.0)),
            &format!("ruddervator{ss}"),
        );
        let mut sb = box_geometry(0.03, 0.03, 1.4);
        let [x, y, z] = map(4.4, 1.47, 0.05);
        sb.translate(x, y, z);
        k::mesh(&mut md, sb, &seam, g, "seam");
        let p0 = v(s * 1.05, 0.02, 3.75);
        let p1 = v(s * 3.3, 0.02, 3.55);
        let eg = slab(&[[1.05, 3.75, 0.06], [3.3, 3.55, 0.05], [3.25, 4.25, 0.03], [1.05, 4.35, 0.04]], |a, b, w| {
            [s * a, 0.02 + w, b]
        });
        let (a, b) = if s > 0.0 { (p0, p1) } else { (p1, p0) };
        elev[si] = k::hinged(&mut md, g, eg, &[&comp], a, b, &format!("elevon{ss}"));
    }
    k::mesh(&mut md, airkit::box_g(1.1, 0.34, 0.6, 0.0, 0.02, 5.6), &dark, g, "nozzle");
    let glow_m = k::add_m(&mut md, "glow", 0x7fe8ff);
    let mut gg = box_geometry(0.9, 0.16, 1.0);
    gg.translate(0.0, 0.0, 0.5);
    let glow = k::mesh(&mut md, gg, &glow_m, g, "exhaust");
    md.graph[glow].position = v(0.0, 0.02, 5.92);
    let mut nf = plane_geometry(0.95, 0.2, 1.0, 1.0);
    nf.translate(0.0, 0.02, 5.91);
    let nfm = k::m_mat(&mut md, "", 0x0c1214, &Opts { emissive: Some(0x2a8a96), ..Opts::default() });
    k::mesh(&mut md, nf, &nfm, g, "nozzleFace");
    k::mesh(&mut md, airkit::box_g(1.4, 0.02, 2.2, 0.0, -0.56, -0.4), &comp, g, "bayDoors");
    k::mesh(&mut md, airkit::box_g(0.02, 0.025, 2.2, 0.0, -0.575, -0.4), &seam, g, "bayseam");
    let tx = k::decal(&mut md, Some(&rw_tex("RW-4")), 1.4, 0.35, g, "stencil", false);
    md.graph[tx].position = v(-2.4, 0.075, 0.9);
    md.graph[tx].set_rotation(Euler::new(-PI / 2.0, 0.0, -0.35, Order::XYZ));
    let gear = md.add_group(g, "gear");
    for p in SHRIKE_GEAR {
        let rm = k::m_mat(&mut md, "", 0x8a8f95, &Opts::default());
        k::rod(&mut md, v(p[0], -0.4, p[2]), v(p[0], p[1] + 0.3, p[2]), 0.09, &rm, gear, "");
        let mut t = cylinder_geometry(0.3, 0.3, 0.18, 10.0);
        t.rotate_z(PI / 2.0);
        t.translate(p[0], p[1] + 0.3, p[2]);
        let tm = k::m_mat(&mut md, "", 0x1b1b1b, &role("rubber"));
        k::mesh(&mut md, t, &tm, gear, "tyre");
    }
    let mut sh = Shrike {
        model: md,
        elev,
        rud,
        glow,
        glow_m,
        seam_m: seam,
        gear,
        nozzles: [v(0.0, 0.02, 6.0)],
        tips: [v(-4.1, 0.05, 2.6), v(4.1, 0.05, 2.6)],
        canvases: vec![rw_canvas("RW-4")],
    };
    sh.animate(&RwLook::default(), 0.0, 0.0);
    sh
}

impl Shrike {
    /// `animate(A, dt = 0, time = 0)`
    pub fn animate(&mut self, a: &RwLook, _dt: f64, time: f64) {
        let md = &mut self.model;
        let (el, ail, rud) = (a.stab, a.ail, a.rud);
        rot(md, self.elev[1], |e| e.x = -(el + ail));
        rot(md, self.elev[0], |e| e.x = -(el - ail));
        rot(md, self.rud[1], |e| e.x = rud - el * 0.4);
        rot(md, self.rud[0], |e| e.x = rud + el * 0.4);
        let n = a.eng_n.unwrap_or(0.8);
        let kk = m::max(0.0, (n - 0.6) / 0.4);
        md.graph[self.glow].scale = v(1.0, 1.0, 0.5 + 3.0 * kk * (1.0 + 0.08 * m::sin(time * 37.0)));
        md.material_mut(&self.glow_m).unwrap().opacity = 0.08 + 0.25 * kk;
        md.material_mut(&self.seam_m).unwrap().color = Color::from_hsl(0.5, 1.0, 0.72 + 0.12 * m::sin(time * 2.2));
        md.graph[self.gear].visible = a.gear.unwrap_or(0.0) > 0.5;
    }
}

// ============================================================================================ MQ-9 REAPER

/// `MQ9_FUS`: [z, top, bottom, half width, widest line y]
pub const MQ9_FUS: [[f64; 5]; 19] = [
    [-5.45, 0.02, -0.02, 0.03, 0.0],
    [-5.3, 0.13, -0.15, 0.22, -0.02],
    [-5.02, 0.37, -0.28, 0.36, 0.0],
    [-4.78, 0.56, -0.3, 0.43, 0.05],
    [-4.55, 0.71, -0.31, 0.47, 0.08],
    [-4.32, 0.81, -0.31, 0.5, 0.1],
    [-4.09, 0.85, -0.31, 0.51, 0.12],
    [-3.86, 0.84, -0.31, 0.51, 0.12],
    [-3.39, 0.76, -0.31, 0.5, 0.12],
    [-2.93, 0.63, -0.31, 0.48, 0.12],
    [-2.47, 0.54, -0.3, 0.46, 0.12],
    [-1.83, 0.51, -0.28, 0.44, 0.12],
    [-0.67, 0.5, -0.25, 0.42, 0.13],
    [0.48, 0.49, -0.17, 0.38, 0.15],
    [1.99, 0.47, -0.15, 0.34, 0.16],
    [2.9, 0.5, -0.13, 0.33, 0.18],
    [3.96, 0.57, -0.1, 0.32, 0.24],
    [4.6, 0.6, -0.05, 0.3, 0.28],
    [4.87, 0.56, 0.0, 0.27, 0.28],
];

/// `mq9Ring(f, n = 7)`: a closed section, superellipse quarters top -> widest line -> keel, mirrored
pub fn mq9_ring(f: [f64; 5], n: usize) -> Vec<[f64; 3]> {
    let [z, top, bot, w, ym] = f;
    let q = |y0: f64, y1: f64, e: f64| -> Vec<[f64; 2]> {
        (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64 * PI / 2.0;
                let c = m::cos(t);
                let sn = m::sin(t);
                [w * m::sign(sn) * m::pow(sn.abs(), 2.0 / e), y1 + (y0 - y1) * m::sign(c) * m::pow(c.abs(), 2.0 / e)]
            })
            .collect()
    };
    let up = q(top, ym, 2.4);
    let mut lo = q(bot, ym, 2.2);
    lo.reverse();
    let mut half = up.clone();
    half.extend_from_slice(&lo[1..]);
    let mut r: Vec<[f64; 2]> = half.clone();
    for &[x, y] in half[1..half.len() - 1].iter().rev() {
        r.push([-x, y]);
    }
    let mut out: Vec<[f64; 3]> = r.into_iter().map(|[x, y]| [x, y, z]).collect();
    out.push(out[0]);
    out
}

pub struct Reaper {
    pub model: Model,
    pub ail: [ObjId; 2],
    pub flap: [ObjId; 2],
    pub rv: [ObjId; 2],
    pub prop: ObjId,
    pub disc_m: String,
    pub ball: ObjId,
    pub gear: ObjId,
    pub nozzles: [Vector3; 1],
    pub tips: [Vector3; 2],
    pub canvases: Vec<CanvasTex>,
    spin: f64,
}

/// `buildReaperModel()`
pub fn build_reaper_model() -> Reaper {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "reaper".into();
    let det = || Opts { rk: Rk::Spec { role: None, detail: DetailSpec::Base }, ..Opts::default() };
    let grey = k::m_mat(&mut md, "grey", 0x8d9398, &det());
    let light = k::m_mat(&mut md, "light", 0xa3a9ad, &det());
    let dark = k::m_mat(&mut md, "dark", 0x2a2d30, &Opts::default());
    let black = k::m_mat(&mut md, "black", 0x0f1011, &Opts::default());
    let patch = k::m_mat(&mut md, "patch", 0x6e7479, &Opts::default());
    let cyan = k::b_mat(&mut md, "cyan", 0x8ff8ff);
    let pod_m = k::m_mat(&mut md, "pod", 0x1d2023, &Opts::default());
    let rings: Vec<Vec<[f64; 3]>> = MQ9_FUS.iter().map(|f| mq9_ring(*f, 7)).collect();
    k::mesh(&mut md, airkit::loft(&rings, |_, _| 0, None), &grey, g, "fuselage");
    let mut ig = sphere_geometry_with(SphereParams {
        radius: 1.0,
        width_segments: 12.0,
        height_segments: 8.0,
        phi_start: 0.0,
        phi_length: PI * 2.0,
        theta_start: 0.0,
        theta_length: PI / 2.0,
    });
    ig.scale(0.26, 0.47, 0.62);
    ig.translate(0.0, 0.47, 2.85);
    k::mesh(&mut md, ig, &grey, g, "intake");
    let mut imc = circle_geometry(0.15, 10.0, 0.0, 2.0 * PI);
    imc.translate(0.0, 0.0, 0.0);
    imc.rotate_y(PI);
    imc.translate(0.0, 0.72, 2.27);
    k::mesh(&mut md, imc, &black, g, "intakeMouth");
    let mut ail = [g; 2];
    let mut flap = [g; 2];
    for (si, s) in [-1.0, 1.0].into_iter().enumerate() {
        let ss = if s < 0.0 { "L" } else { "R" };
        let map = |a: f64, b: f64, w: f64| [s * a, 0.18 + a * 0.012 + w, b];
        let le = |x: f64| -0.75 + x * 0.02;
        let te = |x: f64| 0.95 - x * 0.07;
        let wg = slab(
            &[
                [0.35, le(0.35), 0.2],
                [10.05, le(10.05), 0.07],
                [10.05, te(10.05), 0.05],
                [7.2, te(7.2) - 0.3, 0.07],
                [3.0, te(3.0) - 0.32, 0.12],
                [0.35, te(0.35) - 0.32, 0.16],
            ],
            map,
        );
        k::mesh(&mut md, wg, &light, g, &format!("wing{ss}"));
        let hp = |x: f64, z: f64| v3(map(x, z, 0.0));
        let pair = |a: Vector3, b: Vector3| if s > 0.0 { (a, b) } else { (b, a) };
        let ag = slab(
            &[[7.2, te(7.2) - 0.3, 0.06], [10.0, te(10.0) - 0.3, 0.04], [10.0, te(10.0), 0.03], [7.2, te(7.2), 0.04]],
            map,
        );
        let (a, b) = pair(hp(7.2, te(7.2) - 0.3), hp(10.0, te(10.0) - 0.3));
        ail[si] = k::hinged(&mut md, g, ag, &[&light], a, b, &format!("ail{ss}"));
        let fg = slab(
            &[[0.5, te(0.5) - 0.32, 0.1], [7.1, te(7.1) - 0.3, 0.07], [7.1, te(7.1), 0.05], [0.5, te(0.5), 0.06]],
            map,
        );
        let (a, b) = pair(hp(0.5, te(0.5) - 0.32), hp(7.1, te(7.1) - 0.3));
        flap[si] = k::hinged(&mut md, g, fg, &[&light], a, b, &format!("flap{ss}"));
        k::mesh(&mut md, airkit::box_g(0.7, 0.02, 0.9, s * 8.8, 0.33, -0.25), &cyan, g, "iff");
        k::mesh(&mut md, airkit::box_g(1.1, 0.012, 0.8, s * 5.2, 0.29, -0.25), &patch, g, "paintedOut");
    }
    let mut rv = [g; 2];
    for (si, s) in [-1.0, 1.0].into_iter().enumerate() {
        let ss = if s < 0.0 { "L" } else { "R" };
        let cant: f64 = 0.94;
        let map = |z: f64, vv: f64, w: f64| {
            [s * (vv * m::sin(cant) + w * m::cos(cant)), 0.4 + vv * m::cos(cant) - w * m::sin(cant), z]
        };
        k::mesh(
            &mut md,
            slab(&[[2.84, 0.1, 0.1], [3.72, 2.95, 0.05], [4.06, 2.95, 0.04], [3.85, 0.1, 0.08]], map),
            &grey,
            g,
            &format!("vtail{ss}"),
        );
        let rg = slab(&[[3.85, 0.15, 0.05], [4.06, 2.9, 0.03], [4.38, 2.9, 0.02], [4.19, 0.15, 0.03]], map);
        rv[si] = k::hinged(
            &mut md,
            g,
            rg,
            &[&grey],
            v3(map(3.85, 0.15, 0.0)),
            v3(map(4.06, 2.9, 0.0)),
            &format!("ruddervator{ss}"),
        );
        let mut b = box_geometry(0.02, 0.025, 0.4);
        let [x, y, z] = map(3.9, 2.6, 0.04);
        b.translate(x, y, z);
        k::mesh(&mut md, b, &cyan, g, "iffTail");
    }
    k::mesh(
        &mut md,
        slab(&[[2.77, 0.0, 0.1], [4.01, 0.0, 0.06], [4.01, 1.29, 0.04], [3.19, 1.29, 0.05]], |z, vv, w| {
            [w, -0.03 - vv, z]
        }),
        &grey,
        g,
        "ventralFin",
    );
    let prop = md.add_group(g, "");
    md.graph[prop].position = v(0.0, 0.28, 4.95);
    let mut spg =
        cone_geometry_with(ConeParams { radius: 0.26, height: 0.61, radial_segments: 12.0, ..Default::default() });
    spg.rotate_x(PI / 2.0);
    spg.translate(0.0, 0.0, 0.3);
    k::mesh(&mut md, spg, &dark, prop, "spinner");
    for kk in 0..3 {
        let b = k::mesh(&mut md, airkit::box_g(0.13, 1.25, 0.04, 0.0, 0.66, 0.0), &black, prop, "blade");
        rot(&mut md, b, |e| e.z = kk as f64 * PI * 2.0 / 3.0);
    }
    let disc_m = basic(&mut md, 0x222222, true, 0.0);
    k::mesh(&mut md, circle_geometry(1.3, 20.0, 0.0, 2.0 * PI), &disc_m, prop, "propDisc");
    let ball = md.add_group(g, "");
    md.graph[ball].position = v(0.0, -0.55, -4.36);
    let mut bm = airkit::cyl_z(0.16, 0.16, 0.25, 8.0, false);
    bm.rotate_x(PI / 2.0);
    bm.translate(0.0, 0.17, 0.0);
    k::mesh(&mut md, bm, &dark, ball, "ballMount");
    let bmat = k::m_mat(&mut md, "", 0x3a3f44, &Opts { shininess: Some(50.0), ..Opts::default() });
    k::mesh(&mut md, sphere_geometry(0.27, 10.0, 8.0), &bmat, ball, "ball");
    let mut ap = circle_geometry(0.11, 10.0, 0.0, 2.0 * PI);
    ap.translate(0.0, 0.0, -0.272);
    ap.rotate_y(PI);
    let apm =
        k::m_mat(&mut md, "", 0x0a1a22, &Opts { emissive: Some(0x0a3040), shininess: Some(99.0), ..role("lamp") });
    k::mesh(&mut md, ap, &apm, ball, "aperture");
    let pod = {
        let mut sp2 = sphere_geometry(0.18, 8.0, 6.0);
        sp2.translate(0.0, 0.0, -1.05);
        let mut parts = [airkit::cyl_z(0.18, 0.18, 2.1, 8.0, false), sp2];
        k::mesh(&mut md, airkit::merge(&mut parts), &pod_m, g, "rwPod")
    };
    md.graph[pod].position = v(-3.6, -0.15, -0.3);
    let mut pr = torus_geometry(0.185, 0.02, 4.0, 12.0, PI * 2.0);
    pr.translate(0.0, 0.0, -0.5);
    k::mesh(&mut md, pr, &cyan, pod, "podRing");
    k::rod(&mut md, v(-3.6, 0.12, -0.3), v(-3.6, -0.02, -0.3), 0.08, &dark, g, "podPylon");
    {
        let mut a = airkit::cyl_z(0.05, 0.05, 0.2, 8.0, false);
        a.rotate_x(PI / 2.0);
        a.translate(0.0, 0.6, -2.06);
        let mut b = sphere_geometry_with(SphereParams {
            radius: 1.0,
            width_segments: 10.0,
            height_segments: 5.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: 0.0,
            theta_length: PI / 2.0,
        });
        b.scale(0.21, 0.1, 0.21);
        b.translate(0.0, 0.7, -2.06);
        let mut c = airkit::cyl_z(0.21, 0.21, 0.04, 10.0, false);
        c.rotate_x(PI / 2.0);
        c.translate(0.0, 0.69, -2.06);
        let mut parts = [a, b, c];
        k::mesh(&mut md, airkit::merge(&mut parts), &grey, g, "satDome");
    }
    k::rod(&mut md, v(0.0, 0.48, -1.46), v(0.0, 0.96, -1.66), 0.07, &grey, g, "mast");
    k::rod(&mut md, v(0.0, 0.96, -1.68), v(0.0, 0.96, -0.99), 0.05, &grey, g, "mastBar");
    for [x, z] in [[0.0, 0.6], [0.16, 1.5]] {
        k::mesh(&mut md, airkit::box_g(0.03, 0.2, 0.14, x, 0.56, z), &dark, g, "antenna");
    }
    let st = k::decal(&mut md, Some(&rw_tex("RW-Q9")), 1.2, 0.3, g, "stencil", false);
    md.graph[st].position = v(0.455, 0.12, -1.8);
    rot(&mut md, st, |e| e.y = PI / 2.0);
    let st2 = k::decal(&mut md, Some(&rw_tex("RW-Q9")), 1.2, 0.3, g, "stencil", false);
    md.graph[st2].position = v(-0.455, 0.12, -1.8);
    rot(&mut md, st2, |e| e.y = -PI / 2.0);
    let gear = md.add_group(g, "");
    for p in REAPER_GEAR {
        let rm = k::m_mat(&mut md, "", 0x8a8f95, &Opts::default());
        let a = if p[0] != 0.0 { v(m::sign(p[0]) * 0.25, -0.12, p[2]) } else { v(0.0, -0.3, p[2] + 0.25) };
        k::rod(&mut md, a, v(p[0], p[1] + 0.22, p[2]), 0.07, &rm, gear, "");
        let mut t = cylinder_geometry(0.22, 0.22, 0.12, 10.0);
        t.rotate_z(PI / 2.0);
        t.translate(p[0], p[1] + 0.22, p[2]);
        let tm = k::m_mat(&mut md, "", 0x1b1b1b, &role("rubber"));
        k::mesh(&mut md, t, &tm, gear, "tyre");
    }
    let mut r = Reaper {
        model: md,
        ail,
        flap,
        rv,
        prop,
        disc_m,
        ball,
        gear,
        nozzles: [v(0.0, 0.28, 5.0)],
        tips: [v(-10.0, 0.3, -0.4), v(10.0, 0.3, -0.4)],
        canvases: vec![rw_canvas("RW-Q9")],
        spin: 0.0,
    };
    r.animate(&RwLook::default(), 0.0, 0.0);
    r
}

impl Reaper {
    /// `animate(A, dt = 0, time = 0)`
    pub fn animate(&mut self, a: &RwLook, dt: f64, time: f64) {
        let md = &mut self.model;
        let (ail, el, rud) = (a.ail, a.stab, a.rud);
        rot(md, self.ail[1], |e| e.x = -ail);
        rot(md, self.ail[0], |e| e.x = ail);
        let fl = a.flap * 0.5;
        rot(md, self.flap[1], |e| e.x = fl);
        rot(md, self.flap[0], |e| e.x = fl);
        rot(md, self.rv[1], |e| e.x = rud - el * 0.7);
        rot(md, self.rv[0], |e| e.x = rud + el * 0.7);
        let n = m::max(0.0, a.eng_n.unwrap_or(a.prop.unwrap_or(0.6)));
        self.spin += dt * 170.0 * n;
        let spin = self.spin;
        rot(md, self.prop, |e| e.z = spin);
        md.material_mut(&self.disc_m).unwrap().opacity = m::min(0.35, n * 0.5);
        for c in md.graph[self.prop].children().to_vec() {
            if md.graph[c].name == "blade" {
                md.graph[c].visible = n < 0.25;
            }
        }
        rot(md, self.ball, |e| e.y = m::sin(time * 0.2) * 1.2);
        md.graph[self.gear].visible = a.gear.unwrap_or(0.0) > 0.5;
    }
}

// ============================================================================================ SHAHED-style

pub struct Shahed {
    pub model: Model,
    pub prop: ObjId,
    pub disc_m: String,
    pub nozzles: [Vector3; 1],
    pub canvases: Vec<CanvasTex>,
    spin: f64,
}

/// `buildShahedModel()`
pub fn build_shahed_model() -> Shahed {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "shahed".into();
    let drab = k::m_mat(&mut md, "drab", 0x8b8a7a, &Opts::default());
    let dark = k::m_mat(&mut md, "dark", 0x3a3b36, &Opts::default());
    let black = k::m_mat(&mut md, "black", 0x121212, &Opts::default());
    let cyan = k::b_mat(&mut md, "cyan", 0x8ff8ff);
    let dg = slab(
        &[
            [0.0, -1.3, 0.1],
            [1.25, 1.05, 0.05],
            [1.25, 1.3, 0.045],
            [0.32, 1.2, 0.1],
            [-0.32, 1.2, 0.1],
            [-1.25, 1.3, 0.045],
            [-1.25, 1.05, 0.05],
        ],
        |a, b, w| [a, 0.02 + w, b],
    );
    k::mesh(&mut md, dg, &drab, g, "delta");
    {
        let mut a = airkit::cyl_z(0.2, 0.17, 2.4, 8.0, false);
        a.translate(0.0, 0.08, -0.1);
        let mut b = sphere_geometry(0.2, 8.0, 6.0);
        b.scale(1.0, 1.0, 1.4);
        b.translate(0.0, 0.08, -1.3);
        let mut parts = [a, b];
        k::mesh(&mut md, airkit::merge(&mut parts), &drab, g, "body");
    }
    for s in [-1.0, 1.0] {
        let f = slab(&[[0.75, 0.0, 0.04], [1.3, 0.0, 0.03], [1.32, 0.42, 0.03], [1.0, 0.42, 0.03]], |z, vv, w| {
            [s * 1.24 + w, vv - 0.05, z]
        });
        k::mesh(&mut md, f, &dark, g, "tipFin");
    }
    k::mesh(&mut md, airkit::box_g(0.32, 0.26, 0.4, 0.0, 0.12, 1.0), &dark, g, "engine");
    let prop = md.add_group(g, "");
    md.graph[prop].position = v(0.0, 0.12, 1.28);
    for kk in 0..2 {
        let b = k::mesh(&mut md, airkit::box_g(0.07, 0.75, 0.02, 0.0, 0.36, 0.0), &black, prop, "blade");
        rot(&mut md, b, |e| e.z = kk as f64 * PI);
    }
    let disc_m = basic(&mut md, 0x222222, true, 0.25);
    k::mesh(&mut md, circle_geometry(0.75, 14.0, 0.0, 2.0 * PI), &disc_m, prop, "propDisc");
    k::mesh(&mut md, airkit::box_g(0.012, 0.25, 0.012, 0.12, 0.33, -0.2), &black, g, "antenna");
    for s in [-1.0, 1.0] {
        k::mesh(&mut md, airkit::box_g(0.5, 0.012, 0.12, s * 0.75, 0.075, 0.75), &cyan, g, "rwStrip");
    }
    let st = k::decal(&mut md, Some(&rw_tex("RW-S")), 0.7, 0.18, g, "stencil", false);
    md.graph[st].position = v(0.0, 0.29, 0.1);
    md.graph[st].set_rotation(Euler::new(-PI / 2.0, 0.0, PI / 2.0, Order::XYZ));
    Shahed { model: md, prop, disc_m, nozzles: [v(0.0, 0.12, 1.3)], canvases: vec![rw_canvas("RW-S")], spin: 0.0 }
}

impl Shahed {
    /// `animate(D, dt = 0)`: `thr` is `D.ctl.thr` (None: no controls, full throttle)
    pub fn animate(&mut self, thr: Option<f64>, dt: f64) {
        let md = &mut self.model;
        let n = m::max(0.0, m::min(1.0, thr.unwrap_or(1.0)));
        self.spin += dt * 140.0 * n;
        let spin = self.spin;
        rot(md, self.prop, |e| e.z = spin);
        md.material_mut(&self.disc_m).unwrap().opacity = 0.25 * n;
        for c in md.graph[self.prop].children().to_vec() {
            if md.graph[c].name == "blade" {
                md.graph[c].visible = n < 0.25;
            }
        }
    }
}
