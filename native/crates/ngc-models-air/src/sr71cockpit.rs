//! `game/js/units/air/sr71cockpit.js` `buildSR71Cockpit()`, the build: the SR-71A pilot's centre panel traced from the
//! flight manual's fig. 1-12 (every instrument a disc or plate cut from one 1024 x 1024 canvas atlas, the UVs into its
//! cells), the side panels, glare shield, consoles, throttles, stick, pedals, the SR-1 seats, the tubs and bulkhead,
//! the periscope, and the RSO's cockpit (fig. 1-17's panel, the viewsight and display, the NOSE OBC panel).
//!
//! Not here: what the canvases show (the atlas dials, the caption lamps, the viewsight, the RSO display, the OBC panel:
//! [`Sr71Cockpit::canvases`]) and `update()`. The panel-art planes' pictures (`img/sr71/<id>.png`, made by
//! tools/blueprint/sr71/panelart.mjs) are loaded by the JS asynchronously, so at build their material has no `map` yet
//! (white, alpha-tested): the port records the file in `extra` (`mapFile`), for the renderer to load.

use crate::meshkit::{self as k, v};
use crate::sr71geo::{D2R, to_y, to_z};
use crate::sr71model::Sr71M;
use crate::tomcatcockpit::Canvas;
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, ObjId, Order, Vector2};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry};
use ngc_geo::gamemats::{Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    CylinderParams, box_geometry, circle_geometry, cylinder_geometry, cylinder_geometry_with, plane_geometry,
    torus_geometry,
};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// `PANEL.pxPerM`, `PANEL.centre`, `PANEL.outline`
pub const PX_PER_M: f64 = 2821.0;
pub const CENTRE: [f64; 2] = [1103.0, 1340.0];
pub const OUTLINE: [[f64; 2]; 14] = [
    [251.0, 1904.0],
    [251.0, 975.0],
    [435.0, 876.0],
    [636.0, 876.0],
    [636.0, 843.0],
    [697.0, 613.0],
    [832.0, 572.0],
    [934.0, 489.0],
    [1211.0, 489.0],
    [1255.0, 686.0],
    [1525.0, 686.0],
    [1550.0, 861.0],
    [1956.0, 861.0],
    [1956.0, 1904.0],
];

/// One traced item of fig. 1-12: (no., centre px, diameter px or (w, h) px, key).
#[derive(Clone, Copy, Debug)]
pub struct PanelItem {
    pub n: u32,
    pub c: [f64; 2],
    pub d: f64,
    pub w: f64,
    pub h: f64,
    pub g: &'static str,
}

const fn d(n: u32, cx: f64, cy: f64, dd: f64, g: &'static str) -> PanelItem {
    PanelItem { n, c: [cx, cy], d: dd, w: 0.0, h: 0.0, g }
}
const fn r(n: u32, cx: f64, cy: f64, w: f64, h: f64, g: &'static str) -> PanelItem {
    PanelItem { n, c: [cx, cy], d: 0.0, w, h, g }
}

/// `PANEL.items` (panel-pilot.json)
pub const ITEMS: [PanelItem; 42] = [
    d(1, 336.0, 1693.0, 139.0, "spikeL"),
    d(1, 503.0, 1693.0, 139.0, "spikeR"),
    d(3, 657.0, 1693.0, 139.0, "bypL"),
    d(3, 810.0, 1693.0, 139.0, "bypR"),
    d(4, 540.0, 1277.0, 131.0, "cip"),
    d(6, 292.0, 1240.0, 146.0, "temp"),
    d(10, 533.0, 1007.0, 146.0, "cit"),
    d(11, 759.0, 1007.0, 219.0, "asi"),
    d(16, 905.0, 598.0, 160.0, "aoa"),
    d(17, 1109.0, 584.0, 175.0, "sby"),
    d(19, 1116.0, 934.0, 336.0, "adi"),
    d(22, 1408.0, 759.0, 160.0, "clock"),
    d(24, 1423.0, 978.0, 219.0, "alt"),
    d(25, 1423.0, 1255.0, 219.0, "ivsi"),
    d(27, 1656.0, 1007.0, 146.0, "rpmL"),
    d(27, 1824.0, 1007.0, 146.0, "rpmR"),
    d(29, 1656.0, 1255.0, 124.0, "egtL"),
    d(29, 1824.0, 1255.0, 124.0, "egtR"),
    d(31, 1649.0, 1430.0, 131.0, "nozL"),
    d(31, 1809.0, 1430.0, 131.0, "nozR"),
    d(34, 1649.0, 1620.0, 146.0, "ffL"),
    d(34, 1817.0, 1620.0, 146.0, "ffR"),
    d(35, 1649.0, 1802.0, 146.0, "oilL"),
    d(35, 1817.0, 1802.0, 146.0, "oilR"),
    d(37, 1459.0, 1620.0, 139.0, "hydLR"),
    d(38, 1459.0, 1802.0, 139.0, "hydAB"),
    d(42, 1102.0, 1291.0, 306.0, "hsi"),
    r(43, 781.0, 1270.0, 241.0, 248.0, "tdi"),
    d(44, 795.0, 1481.0, 110.0, "acc"),
    d(45, 824.0, 1816.0, 110.0, "trimY"),
    d(47, 693.0, 1816.0, 110.0, "trimR"),
    d(48, 554.0, 1816.0, 110.0, "trimP"),
    r(41, 1094.0, 1678.0, 394.0, 423.0, "map"),
    r(9, 540.0, 883.0, 40.0, 33.0, "lampUnstL"),
    r(26, 1656.0, 883.0, 40.0, 33.0, "lampUnstR"),
    r(21, 1335.0, 620.0, 175.0, 70.0, "lampMC"),
    r(13, 795.0, 810.0, 55.0, 44.0, "lampKEAS"),
    r(8, 394.0, 1066.0, 204.0, 44.0, "chute"),
    d(50, 314.0, 1824.0, 44.0, "swRestartL"),
    d(50, 452.0, 1824.0, 44.0, "swRestartR"),
    r(49, 419.0, 1576.0, 120.0, 40.0, "swSpike"),
    r(46, 730.0, 1576.0, 120.0, 40.0, "swByp"),
];

/// `PANEL_POSE`: 0.62 m ahead of the pilot's eye, 0.27 m below the eye line, tilted back 12 deg
pub const PANEL_DIST: f64 = 0.62;
pub const PANEL_DROP: f64 = 0.27;
pub const PANEL_TILT: f64 = 12.0 * D2R;

/// The caption lamps (`LAMPS`): key and legend.
pub const LAMPS: [(&str, &str); 4] =
    [("lampUnstL", "L UNSTART"), ("lampUnstR", "R UNSTART"), ("lampMC", "MASTER CAUTION"), ("lampKEAS", "KEAS")];

/// `ART`: the panel-art planes' sizes (m)
pub const ART: [(&str, [f64; 2]); 7] = [
    ("fwdSideL", [0.321, 0.411]),
    ("fwdSideR", [0.323, 0.471]),
    ("fwdConsoleL", [0.279, 0.695]),
    ("fwdConsoleR", [0.235, 0.574]),
    ("aftPanel", [0.561, 0.295]),
    ("aftConsoleL", [0.302, 0.534]),
    ("aftConsoleR", [0.254, 0.515]),
];

fn art(id: &str) -> [f64; 2] {
    ART.iter().find(|a| a.0 == id).unwrap().1
}
fn p2m([px, py]: [f64; 2]) -> [f64; 2] {
    [(px - CENTRE[0]) / PX_PER_M, -(py - CENTRE[1]) / PX_PER_M]
}

/// An instrument's cell in the atlas: x, y, size (px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub key: &'static str,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    /// whether the JS draws this dial: false for `trimR` (JS defect carried: the left / right regex strips its R, so
    /// `base` is 'trim', no dial matches and the roll trim face stays blank; its cell is taken all the same)
    pub drawn: bool,
}

/// What `buildSR71Cockpit()` builds.
pub struct Sr71Cockpit {
    pub model: Model,
    pub panel: ObjId,
    pub rso_panel: ObjId,
    pub canvases: Vec<Canvas>,
    /// the atlas cells of the dials, in the JS order
    pub slots: Vec<Slot>,
    /// the caption lamps' meshes and materials (their colour is the lamp state)
    pub lamps: Vec<(&'static str, ObjId, String)>,
    pub levers: [ObjId; 2],
    pub stick: ObjId,
    pub pedals: [ObjId; 2],
    /// the pedals' rest position (`pedZ0`)
    pub ped_z0: f64,
    /// what `update` keeps between calls, and what the redrawn canvases were last drawn from (crate::sr71draw)
    pub live: crate::sr71draw::Sr71Live,
}

fn mat(md: &mut Model, c: u32, o: Opts<'static>) -> String {
    k::m_mat(md, "", c, &o)
}
fn role(r: &'static str) -> Opts<'static> {
    Opts { rk: Rk::Role(r), ..Opts::default() }
}
fn basic_map(md: &mut Model, map: &str, color: u32) -> String {
    md.add_material(Material {
        kind: MaterialKind::Basic,
        map: Some(map.into()),
        color: Color::from_hex(color as f64),
        tone_mapped: false,
        ..Material::default()
    })
}
fn tr(mut g: BufferGeometry, x: f64, y: f64, z: f64) -> BufferGeometry {
    g.translate(x, y, z);
    g
}

/// `buildSR71Cockpit()`
pub fn build_sr71_cockpit() -> Sr71Cockpit {
    let mut md = Model::new();
    let group = md.root;
    md.graph[group].name = "sr71Cockpit".into();
    let mut canvases = Vec::new();
    let mut canvas = |name: &str, w: u32, h: u32| {
        let n = format!("sr71cockpit.{name}");
        canvases.push(Canvas { name: n.clone(), width: w, height: h });
        n
    };
    let atlas = canvas("atlas", 1024, 1024);
    let panel_m = mat(&mut md, 0x111214, Opts { flat_shading: Some(false), ..role("dark") });
    let bezel_m = mat(&mut md, 0x1b1c1e, role("dark"));
    let face_m = basic_map(&mut md, &atlas, 0xffffff);
    let eye = Sr71M::eye();
    let pp = md.add_group(group, "panelFwd");
    md.graph[pp].position = v(eye[0], eye[1] - PANEL_DROP, eye[2] - PANEL_DIST);
    md.graph[pp].set_rotation(Euler::new(-PANEL_TILT, 0.0, 0.0, Order::XYZ));
    {
        let sh = Shape::from_points(
            &OUTLINE
                .iter()
                .map(|p| {
                    let q = p2m(*p);
                    Vector2::new(q[0], q[1])
                })
                .collect::<Vec<_>>(),
        );
        let mut g = extrude_geometry(
            &[&sh],
            &ExtrudeOptions { depth: 0.04, bevel_enabled: false, ..ExtrudeOptions::default() },
        );
        g.translate(0.0, 0.0, -0.04);
        k::mesh(&mut md, g, &panel_m, pp, "panelFace");
    }
    let big_k = ["adi", "hsi", "map", "tdi"];
    let mut cell = 0;
    let mut slots = Vec::new();
    let mut lamps = Vec::new();
    for it in ITEMS.iter() {
        let [x, y] = p2m(it.c);
        let g = it.g;
        if let Some((_, _legend)) = LAMPS.iter().find(|l| l.0 == g) {
            let tex = canvas(&format!("lamp.{g}"), 128, 64);
            let lm = basic_map(&mut md, &tex, 0x332a10);
            md.material_mut(&lm).unwrap().tone_mapped = true;
            let o = k::mesh(
                &mut md,
                tr(plane_geometry(it.w / PX_PER_M, it.h / PX_PER_M, 1.0, 1.0), x, y, 0.002),
                &lm,
                pp,
                &format!("lamp_{g}"),
            );
            lamps.push((g, o, lm));
            continue;
        }
        if g == "chute" {
            let cm = mat(&mut md, 0xe8d43a, role("paint"));
            k::mesh(
                &mut md,
                tr(box_geometry(it.w / PX_PER_M, it.h / PX_PER_M, 0.03), x, y, 0.015),
                &cm,
                pp,
                "chuteHandle",
            );
            continue;
        }
        if g.starts_with("sw") {
            let mut c = cylinder_geometry(0.004, 0.005, 0.03, 8.0);
            c.rotate_x(PI / 2.0);
            let sm = mat(&mut md, 0xc8c8c0, Opts::default());
            k::mesh(&mut md, tr(c, x, y, 0.015), &sm, pp, "switch");
            continue;
        }
        let dd = (if it.d != 0.0 { it.d } else { m::max(it.w, it.h) }) / PX_PER_M;
        let big = big_k.contains(&g);
        let s = if big {
            let i = [0.0, 2.0, 4.0, 6.0][big_k.iter().position(|b| *b == g).unwrap()];
            Slot { key: g, x: i * 128.0, y: 0.0, w: 256.0, drawn: true }
        } else {
            let kk = cell;
            cell += 1;
            Slot {
                key: g,
                x: (kk % 8) as f64 * 128.0,
                y: 256.0 + (kk / 8) as f64 * 128.0,
                w: 128.0,
                drawn: g != "trimR",
            }
        };
        let mut geo = if it.w != 0.0 {
            plane_geometry(it.w / PX_PER_M, it.h / PX_PER_M, 1.0, 1.0)
        } else {
            circle_geometry(dd / 2.0 * 0.9, 32.0, 0.0, 2.0 * PI)
        };
        {
            let uv = geo.attribute_mut("uv").unwrap();
            for i in 0..uv.count() {
                let (u, vv) = (uv.get_x(i), uv.get_y(i));
                uv.set_xy(i, (s.x + u * s.w) / 1024.0, 1.0 - (s.y + (1.0 - vv) * s.w) / 1024.0);
            }
        }
        k::mesh(&mut md, tr(geo, x, y, 0.004), &face_m, pp, &format!("gauge_{g}"));
        if it.w == 0.0 {
            k::mesh(
                &mut md,
                tr(torus_geometry(dd / 2.0 * 0.95, dd * 0.045, 6.0, 28.0, 2.0 * PI), x, y, 0.004),
                &bezel_m,
                pp,
                "bezel",
            );
        }
        slots.push(s);
    }
    // ---- the panel-art planes
    let art_m = |md: &mut Model, id: &str| {
        md.add_material(Material {
            kind: MaterialKind::Lambert,
            color: Color::from_hex(0xffffff as f64),
            transparent: true,
            alpha_test: 0.5,
            side: Side::Double,
            extra: vec![("mapFile".into(), format!("img/sr71/{id}.png"))],
            ..Material::default()
        })
    };
    let art_plane = |md: &mut Model, id: &str, parent: ObjId, ax: f64, ay: f64| {
        let [w, h] = art(id);
        let g = tr(plane_geometry(w, h, 1.0, 1.0), w * (0.5 - ax), h * (0.5 - ay), 0.0);
        let am = art_m(md, id);
        k::mesh(md, g, &am, parent, &format!("art_{id}"))
    };
    let grey = mat(&mut md, 0x6f7479, role("paint"));
    let black = mat(&mut md, 0x141517, role("dark"));
    let side_l = md.add_group(pp, "");
    md.graph[side_l].position = v(-0.302, -0.20, -0.002);
    md.graph[side_l].set_rotation(Euler::new(0.0, 0.78, 0.0, Order::XYZ));
    art_plane(&mut md, "fwdSideL", side_l, 1.0, 0.0);
    let side_r = md.add_group(pp, "");
    md.graph[side_r].position = v(0.302, 0.211, -0.002);
    md.graph[side_r].set_rotation(Euler::new(0.0, -0.78, 0.0, Order::XYZ));
    art_plane(&mut md, "fwdSideR", side_r, 0.0, 1.0);
    for [x0, y0, x1, y1] in [[-0.24, 0.17, -0.06, 0.30], [-0.06, 0.30, 0.06, 0.30], [0.06, 0.30, 0.24, 0.17]] {
        let l = m::hypot2(x1 - x0, y1 - y0);
        let hd = k::mesh(&mut md, tr(box_geometry(l, 0.01, 0.07), 0.0, 0.0, 0.035), &black, pp, "glareshield");
        md.graph[hd].position = v((x0 + x1) / 2.0, (y0 + y1) / 2.0, 0.0);
        md.graph[hd].set_rotation(Euler::new(0.0, 0.0, m::atan2(y1 - y0, x1 - x0), Order::XYZ));
    }
    let consoles = |md: &mut Model, e: [f64; 3], id_l: &str, id_r: &str, z_f: f64| {
        for (id, s) in [(id_l, -1.0), (id_r, 1.0)] {
            let [w, h] = art(id);
            let cg = md.add_group(group, "");
            md.graph[cg].position = v(e[0] + s * (0.27 + w / 2.0), e[1] - 0.50, e[2] + z_f);
            md.graph[cg].set_rotation(Euler::new(-PI / 2.0, 0.0, 0.0, Order::XYZ));
            let top = art_plane(md, id, cg, 0.5, 1.0);
            md.graph[top].set_rotation(Euler::new(0.0, 0.0, 0.0, Order::XYZ));
            k::mesh(md, tr(box_geometry(w + 0.02, h, 0.42), 0.0, -h / 2.0, -0.215), &grey, cg, "consoleBody");
        }
    };
    consoles(&mut md, eye, "fwdConsoleL", "fwdConsoleR", -0.52);
    let thr = md.add_group(group, "throttles");
    md.graph[thr].position =
        v(eye[0] - 0.27 - 0.279 / 2.0 + 0.279 * (0.62 - 0.5), eye[1] - 0.50, eye[2] - 0.52 + 0.695 * 0.40);
    let qm = mat(&mut md, 0x2a2c2f, role("dark"));
    k::mesh(&mut md, tr(box_geometry(0.10, 0.04, 0.24), 0.0, 0.02, 0.0), &qm, thr, "throttleQuadrant");
    let mut levers = [thr; 2];
    for kk in 0..2 {
        let l = md.add_group(thr, "");
        md.graph[l].position = v((kk as f64 - 0.5) * 0.04, 0.03, 0.0);
        let lm = mat(&mut md, 0x8a8c8e, role("metal"));
        k::mesh(&mut md, tr(box_geometry(0.012, 0.14, 0.022), 0.0, 0.07, 0.0), &lm, l, "throttleLever");
        let gm_ = mat(&mut md, 0x161616, role("dark"));
        k::mesh(&mut md, tr(box_geometry(0.026, 0.04, 0.045), 0.0, 0.15, -0.01), &gm_, l, "throttleGrip");
        levers[kk] = l;
    }
    let stick = md.add_group(group, "stick");
    md.graph[stick].position = v(eye[0], eye[1] - 0.95, eye[2] - 0.36);
    let sm = mat(&mut md, 0x1c1d1f, role("dark"));
    k::mesh(&mut md, tr(cylinder_geometry(0.014, 0.02, 0.42, 32.0), 0.0, 0.21, 0.0), &sm, stick, "stickShaft");
    {
        let mut g = tr(cylinder_geometry(0.024, 0.02, 0.13, 10.0), 0.0, 0.47, 0.01);
        g.rotate_x(-0.15);
        let gm_ = mat(&mut md, 0x111111, role("dark"));
        k::mesh(&mut md, g, &gm_, stick, "stickGrip");
    }
    let tm = mat(&mut md, 0x222222, Opts::default());
    k::mesh(&mut md, tr(box_geometry(0.012, 0.025, 0.02), 0.0, 0.47, -0.035), &tm, stick, "stickTrigger");
    let mut pedals = [group; 2];
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let mut g = box_geometry(0.09, 0.14, 0.03);
        g.rotate_x(-0.5);
        let pm = mat(&mut md, 0x2a2b2c, Opts::default());
        let p = k::mesh(&mut md, g, &pm, group, "rudderPedal");
        md.graph[p].position = v(eye[0] + s * 0.14, eye[1] - 0.95, eye[2] - 0.92);
        pedals[i] = p;
    }
    let seat_at = |md: &mut Model, e: [f64; 3], name: &str| {
        let sg = md.add_group(group, name);
        md.graph[sg].position = v(e[0], e[1], e[2]);
        let seat_m = mat(md, 0x30342e, role("fabric"));
        k::mesh(md, tr(box_geometry(0.44, 0.58, 0.10), 0.0, -0.50, 0.30), &seat_m, sg, "seatBack");
        k::mesh(md, tr(box_geometry(0.30, 0.18, 0.12), 0.0, -0.08, 0.28), &seat_m, sg, "seatHeadrest");
        let bm = mat(md, 0x3a3d39, role("paint"));
        k::mesh(md, tr(box_geometry(0.48, 0.16, 0.5), 0.0, -0.84, -0.02), &bm, sg, "seatBucket");
        let mut dr = torus_geometry(0.045, 0.008, 6.0, 14.0, PI);
        dr.rotate_z(PI);
        let drm = mat(md, 0xe0c020, Opts::default());
        k::mesh(md, tr(dr, 0.0, -0.76, -0.27), &drm, sg, "seatDRing");
        for s in [-1.0, 1.0] {
            let ssm = mat(md, 0x2a2d29, role("paint"));
            k::mesh(md, tr(box_geometry(0.03, 0.3, 0.46), s * 0.25, -0.66, -0.02), &ssm, sg, "seatSide");
        }
    };
    seat_at(&mut md, eye, "seatPilot");
    let tub_m = mat(&mut md, 0x777c81, Opts { side: Some(Side::Double), ..role("paint") });
    for (e, z0, z1) in [(eye, -1.0, 0.55), (Sr71M::eye_rso(), -0.75, 0.55)] {
        k::mesh(
            &mut md,
            tr(box_geometry(0.86, 0.02, z1 - z0), e[0], e[1] - 1.02, e[2] + (z0 + z1) / 2.0),
            &tub_m,
            group,
            "tubFloor",
        );
        for s in [-1.0, 1.0] {
            k::mesh(
                &mut md,
                tr(box_geometry(0.02, 0.52, z1 - z0), e[0] + s * 0.43, e[1] - 0.76, e[2] + (z0 + z1) / 2.0),
                &tub_m,
                group,
                "tubWall",
            );
        }
    }
    let bhm = mat(&mut md, 0x2a2c2f, role("paint"));
    k::mesh(&mut md, tr(box_geometry(0.9, 1.15, 0.03), eye[0], eye[1] - 0.45, eye[2] + 0.56), &bhm, group, "bulkhead");
    let frame_m = mat(&mut md, 0x0f1012, role("dark"));
    k::mesh(
        &mut md,
        tr(cylinder_geometry(0.03, 0.03, 0.16, 32.0), 0.0, to_y(2.86), to_z(6.7)),
        &frame_m,
        group,
        "periscope",
    );
    // ---- the RSO's cockpit
    let er = Sr71M::eye_rso();
    let rp = md.add_group(group, "panelRSO");
    md.graph[rp].position = v(er[0], er[1] - 0.30, er[2] - 0.62);
    md.graph[rp].set_rotation(Euler::new(-0.18, 0.0, 0.0, Order::XYZ));
    art_plane(&mut md, "aftPanel", rp, 0.5, 0.5);
    let scr = canvas("viewsight", 256, 256);
    let scr_m = basic_map(&mut md, &scr, 0xffffff);
    let vs_c = [(747.0 - 752.0) / 2821.0 * 1.459, -(470.0 - 585.0) / 2821.0 * 1.459];
    {
        let mut h = cylinder_geometry_with(CylinderParams {
            radius_top: 0.115,
            radius_bottom: 0.12,
            height: 0.10,
            radial_segments: 32.0,
            height_segments: 1.0,
            open_ended: true,
            ..Default::default()
        });
        h.rotate_x(PI / 2.0);
        k::mesh(&mut md, tr(h, vs_c[0], vs_c[1], 0.05), &black, rp, "viewsightHood");
    }
    k::mesh(
        &mut md,
        tr(circle_geometry(0.11, 32.0, 0.0, 2.0 * PI), vs_c[0], vs_c[1], 0.004),
        &scr_m,
        rp,
        "viewsightScreen",
    );
    let scr2 = canvas("rsoDisplay", 256, 256);
    let scr2_m = basic_map(&mut md, &scr2, 0xffffff);
    k::mesh(
        &mut md,
        tr(
            plane_geometry(310.0 * 1.459 / 2821.0, 280.0 * 1.459 / 2821.0, 1.0, 1.0),
            (750.0 - 752.0) / 2821.0 * 1.459,
            -(710.0 - 585.0) / 2821.0 * 1.459,
            0.004,
        ),
        &scr2_m,
        rp,
        "rsoDisplay",
    );
    consoles(&mut md, er, "aftConsoleL", "aftConsoleR", -0.40);
    seat_at(&mut md, er, "seatRSO");
    let obc = canvas("obc", 512, 160);
    let obc_m = basic_map(&mut md, &obc, 0xffffff);
    let mut og = plane_geometry(0.235, 0.073, 1.0, 1.0);
    og.rotate_x(-PI / 2.0);
    let obc_o = k::mesh(&mut md, og, &obc_m, group, "obcPanel");
    md.graph[obc_o].position = v(er[0] + 0.27 + 0.254 / 2.0, er[1] - 0.497, er[2] - 0.40 + 0.04);
    Sr71Cockpit {
        model: md,
        panel: pp,
        rso_panel: rp,
        canvases,
        slots,
        lamps,
        levers,
        stick,
        pedals,
        ped_z0: eye[2] - 0.92,
        live: crate::sr71draw::Sr71Live::default(),
    }
}
