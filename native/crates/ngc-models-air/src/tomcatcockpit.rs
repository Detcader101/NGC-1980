//! `game/js/units/air/tomcatcockpit.js` `buildTomcatCockpit()`, the build: both F-14A cockpits (pilot and RIO) as
//! geometry and placement, in the Tomcat's frame (the group sits at `TCAT.COCKPIT_OFFSET`). Every object, mesh and
//! material of the JS build; the hit boxes with their ids, placards and seat; the caption lamps with their two canvases;
//! the gauges, tapes and CRTs as the discs and planes that carry their canvases.
//!
//! Not here (the renderer's, or a later pass): what the canvases show (the panel art, the dial faces, the HUD, VDI,
//! HSD, TID and DDD drawing: [`TomcatCockpit::canvases`] names every one with its size), and `update()` (the moving
//! controls, the lamps, the needles, the RIO's head poses). The crew figures (crewfig.js) are another agent's: the
//! pilot as the RIO sees him is an empty `pilotPerson` object; the RIO's head poses are built lazily by the JS (on the
//! first look from the front seat), not at build, and are not in this tree.

use crate::meshkit::{self as k, v};
use crate::tomcatgeo::{TomcatGeo, Z_BOW, Z_GLASS_END, canopy_w, sill};
use crate::tomcatmodel::Tcat;
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, ObjId, Order, Quaternion, Vector2, Vector3};
use ngc_geo::airkit;
use ngc_geo::extrude::shape_geometry;
use ngc_geo::path::{Path, Shape};
use ngc_geo::primitives::{
    box_geometry, circle_geometry, cylinder_geometry, edges_geometry, plane_geometry, ring_geometry,
};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

const TAU: f64 = PI * 2.0;

/// `TEYE`: the eyes (pilot, RIO) in the airframe's frame
pub fn teye() -> [Vector3; 2] {
    let o = v(Tcat::COCKPIT_OFFSET[0], Tcat::COCKPIT_OFFSET[1], Tcat::COCKPIT_OFFSET[2]);
    [v(0.0, 1.04, -5.45).add(o), v(0.0, 1.22, -4.22).add(o)]
}

/// `CAUTS`, `ADVS`
pub const CAUTS: [&str; 28] = [
    "L GEN",
    "R GEN",
    "L OIL PRESS",
    "R OIL PRESS",
    "L OIL HOT",
    "R OIL HOT",
    "L FUEL PRESS",
    "R FUEL PRESS",
    "L INLET",
    "R INLET",
    "HYD PRESS",
    "EMERG GEN",
    "TRANS/RECT",
    "WING SWEEP",
    "CADC",
    "AUTO PILOT",
    "PITCH STAB",
    "ROLL STAB",
    "YAW STAB",
    "FUEL LEAK",
    "FUEL LOW",
    "BINGO",
    "CANOPY",
    "HOOK",
    "START VALVE",
    "LADDER",
    "SPD BRK",
    "LAUNCH BAR",
];
pub const ADVS: [&str; 4] = ["START VALVE", "LADDER", "SPD BRK", "LAUNCH BAR"];
/// `MODES`: the HUD modes
pub const MODES: [&str; 5] = ["T.O.", "CRUISE", "A/A", "A/G", "LDG"];

/// A canvas the cockpit draws on (the renderer's): name, size.
#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    pub name: String,
    pub width: u32,
    pub height: u32,
}

/// A clickable control: the invisible box, its switch id, placard, seat (0 pilot, 1 RIO).
#[derive(Clone, Debug, PartialEq)]
pub struct HitBox {
    pub object: ObjId,
    pub id: String,
    pub label: String,
    pub seat: u32,
}

/// A caption lamp: its plane and the two canvases its material's map swaps between.
#[derive(Clone, Debug, PartialEq)]
pub struct Lamp {
    pub object: ObjId,
    pub on: String,
    pub off: String,
    /// the plane's material (its `map` is `on` or `off`: `setLamp`)
    pub material: String,
    /// lit now (`userData.on`)
    pub lit: bool,
}

/// A round instrument (`gauge(key, size, face, dyn, p, gl)`), in the JS's `gauges` order (its index is `G.i`).
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    /// the canvas key (`gauge.<key>`; the RIO's altimeter, `ralt` in the JS too, is `ralt2` here)
    pub key: &'static str,
    pub canvas: String,
    pub size: u32,
    /// `G.seat`: 0 for a gauge on the pilot's panel or in the cockpit group, 1 otherwise (the RIO's, and the flap
    /// indicator on the pilot's left vertical console: JS defect carried)
    pub seat: u32,
}

/// A rectangular instrument (`rect(key, w, h, px, x, y, dyn, p, seat)`), in the JS's `rects` order.
#[derive(Clone, Debug, PartialEq)]
pub struct Rect {
    pub key: &'static str,
    pub canvas: String,
    pub width: u32,
    pub height: u32,
}

/// What `buildTomcatCockpit()` builds.
pub struct TomcatCockpit {
    pub model: Model,
    pub canvases: Vec<Canvas>,
    pub hits: Vec<HitBox>,
    pub lamps: Vec<(String, Lamp)>,
    /// the toggles' pivots by switch id (`sw`)
    pub switches: Vec<(String, ObjId)>,
    pub pilot_fig: ObjId,
    pub rio_fig: ObjId,
    pub rio_head: ObjId,
    /// the crew figure's place (crewfig.js `crewGeometry('jetPilot', 'seated', { arms: 'controls', seed: 2, detail: 'near' })`)
    pub pilot_person: ObjId,
    pub canopy: ObjId,
    pub stick: ObjId,
    pub throttles: [ObjId; 2],
    pub pedals: [(ObjId, ObjId); 2],
    pub hover: ObjId,
    /// `gauges`, `rects` (what `update` redraws, in the JS's order)
    pub gauges: Vec<Gauge>,
    pub rects: Vec<Rect>,
    /// the handles `update` moves: the gear handle and the material of its red light, the hook and flap handles, the
    /// emergency sweep handle's guard and lever, the sweep thumb switch, the crank switch, the canopy and parking
    /// brake handles, the five HUD mode buttons (`MODES` order)
    pub gear_handle: ObjId,
    pub gear_red: String,
    pub hook_handle: ObjId,
    pub flap_handle: ObjId,
    pub emer_guard: ObjId,
    pub emer_lever: ObjId,
    pub sweep_switch: ObjId,
    pub crank_switch: ObjId,
    pub canopy_handle: ObjId,
    pub pbrake_handle: ObjId,
    pub mode_buttons: [ObjId; 5],
    /// what `update` keeps between calls, and what the redrawn canvases were last drawn from (crate::tomcatupdate)
    pub panel: crate::tomcatupdate::PanelLive,
}

struct B<'a> {
    md: Model,
    tg: &'a TomcatGeo,
    canvases: Vec<Canvas>,
    gauges: Vec<Gauge>,
    rects: Vec<Rect>,
    hits: Vec<HitBox>,
    switches: Vec<(String, ObjId)>,
    hit_m: String,
}

impl B<'_> {
    /// `M(c, o)`: Lambert with 45 % of its colour as emissive
    fn m(&mut self, c: u32, side: Side) -> String {
        let col = Color::from_hex(c as f64);
        self.md.add_material(Material {
            kind: MaterialKind::Lambert,
            color: col,
            emissive: col.multiply_scalar(0.45),
            side,
            ..Material::default()
        })
    }
    fn mm(&mut self, c: u32) -> String {
        self.m(c, Side::Front)
    }
    /// `lit(c)`
    fn lit(&mut self, c: u32) -> String {
        self.md.add_material(Material {
            kind: MaterialKind::Basic,
            color: Color::from_hex(c as f64),
            tone_mapped: false,
            ..Material::default()
        })
    }
    fn canvas(&mut self, name: &str, w: f64, h: f64) -> String {
        let n = format!("tomcatcockpit.{name}");
        self.canvases.push(Canvas { name: n.clone(), width: m::round(w) as u32, height: m::round(h) as u32 });
        n
    }
    /// a MeshBasicMaterial showing a canvas (`{ map, toneMapped: false, color }`)
    fn canvas_basic(&mut self, map: &str, color: Option<u32>, transparent: bool, depth_write: bool) -> String {
        self.md.add_material(Material {
            kind: MaterialKind::Basic,
            color: Color::from_hex(color.unwrap_or(0xffffff) as f64),
            map: Some(map.to_string()),
            tone_mapped: false,
            transparent,
            depth_write,
            ..Material::default()
        })
    }
    /// a Lambert panel face showing a canvas, glowing (`emissive white, emissiveMap, emissiveIntensity 0.55`)
    fn canvas_lambert(&mut self, map: &str) -> String {
        self.md.add_material(Material {
            kind: MaterialKind::Lambert,
            map: Some(map.to_string()),
            emissive_map: Some(map.to_string()),
            emissive: Color::from_hex(0xffffff as f64),
            emissive_intensity: 0.55,
            ..Material::default()
        })
    }
    fn mesh(&mut self, geo: BufferGeometry, mat: &str, p: ObjId, name: &str) -> ObjId {
        self.md.add_mesh(p, name, geo, mat)
    }
    fn place(&mut self, o: ObjId, x: f64, y: f64, z: f64, rx: f64, ry: f64, rz: f64) {
        self.md.graph[o].position = v(x, y, z);
        self.md.graph[o].set_rotation(Euler::new(rx, ry, rz, Order::XYZ));
    }
    #[allow(clippy::too_many_arguments)]
    fn bx(
        &mut self,
        w: f64,
        h: f64,
        d: f64,
        mat: &str,
        x: f64,
        y: f64,
        z: f64,
        p: ObjId,
        rx: f64,
        ry: f64,
        rz: f64,
    ) -> ObjId {
        let o = self.mesh(box_geometry(w, h, d), mat, p, "");
        self.place(o, x, y, z, rx, ry, rz);
        o
    }
    fn b0(&mut self, w: f64, h: f64, d: f64, mat: &str, x: f64, y: f64, z: f64, p: ObjId) -> ObjId {
        self.bx(w, h, d, mat, x, y, z, p, 0.0, 0.0, 0.0)
    }
    #[allow(clippy::too_many_arguments)]
    fn cyl(
        &mut self,
        r0: f64,
        r1: f64,
        h: f64,
        mat: &str,
        x: f64,
        y: f64,
        z: f64,
        p: ObjId,
        rx: f64,
        rz: f64,
        seg: f64,
    ) -> ObjId {
        let o = self.mesh(cylinder_geometry(r0, r1, h, seg), mat, p, "");
        self.place(o, x, y, z, rx, 0.0, rz);
        o
    }
    #[allow(clippy::too_many_arguments)]
    fn plane(&mut self, w: f64, h: f64, mat: &str, x: f64, y: f64, z: f64, p: ObjId, rx: f64, ry: f64) -> ObjId {
        let o = self.mesh(plane_geometry(w, h, 1.0, 1.0), mat, p, "");
        self.place(o, x, y, z, rx, ry, 0.0);
        o
    }
    fn limb(&mut self, a: Vector3, b: Vector3, r: f64, mat: &str, p: ObjId) -> ObjId {
        let d = b.sub(a);
        let o = self.mesh(cylinder_geometry(r, r * 0.9, d.length(), 7.0), mat, p, "");
        self.md.graph[o].position = a.add(b).multiply_scalar(0.5);
        self.md.graph[o].set_quaternion(Quaternion::from_unit_vectors(v(0.0, 1.0, 0.0), d.normalize()));
        o
    }
    fn group(&mut self, p: ObjId, name: &str, x: f64, y: f64, z: f64) -> ObjId {
        let o = self.md.add_group(p, name);
        self.md.graph[o].position = v(x, y, z);
        o
    }
    #[allow(clippy::too_many_arguments)]
    fn hit(
        &mut self,
        id: &str,
        w: f64,
        h: f64,
        d: f64,
        x: f64,
        y: f64,
        z: f64,
        p: ObjId,
        label: &str,
        seat: u32,
    ) -> ObjId {
        let hm = self.hit_m.clone();
        let o = self.mesh(box_geometry(w, h, d), &hm, p, "");
        self.md.graph[o].position = v(x, y, z);
        self.hits.push(HitBox { object: o, id: id.into(), label: label.into(), seat });
        o
    }
    #[allow(clippy::too_many_arguments)]
    fn toggle(
        &mut self,
        id: &str,
        p: ObjId,
        x: f64,
        y: f64,
        label: &str,
        seat: u32,
        hw: f64,
        metal: &str,
        bat: &str,
    ) -> ObjId {
        self.cyl(0.009, 0.009, 0.006, metal, x, y, 0.003, p, PI / 2.0, 0.0, 10.0);
        let piv = self.group(p, "", x, y, 0.005);
        self.cyl(0.0035, 0.005, 0.03, bat, 0.0, 0.0, 0.015, piv, PI / 2.0, 0.0, 10.0);
        self.hit(id, hw, 0.05, 0.05, x, y, 0.02, p, label, seat);
        self.switches.push((id.into(), piv));
        piv
    }
    #[allow(clippy::too_many_arguments)]
    fn button(
        &mut self,
        id: &str,
        p: ObjId,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        mat: &str,
        label: &str,
        seat: u32,
    ) -> ObjId {
        let b = self.b0(w, h, 0.012, mat, x, y, 0.006, p);
        self.hit(id, w + 0.012, h + 0.012, 0.04, x, y, 0.015, p, label, seat);
        b
    }
    /// `lamp(parent, w, h, x, y, z, text, on, off, ink, rx, ry)`: two canvases (off drawn first), the plane shows off
    #[allow(clippy::too_many_arguments)]
    fn lamp(&mut self, key: &str, p: ObjId, w: f64, h: f64, x: f64, y: f64, z: f64, rx: f64, ry: f64) -> Lamp {
        let (ww, hh) = (m::round(w * 2400.0), m::round(h * 2400.0));
        let off = self.canvas(&format!("lamp.{key}.off"), ww, hh);
        let on = self.canvas(&format!("lamp.{key}.on"), ww, hh);
        let mat = self.canvas_basic(&off, None, false, true);
        let o = self.plane(w, h, &mat, x, y, z, p, rx, ry);
        Lamp { object: o, on, off, material: mat, lit: false }
    }
    /// `gauge(key, size, face, dyn, p, gl)`: the face disc (36 segments) and its bezel ring
    #[allow(clippy::too_many_arguments)]
    fn gauge(&mut self, key: &'static str, size: f64, xyd: [f64; 3], p: ObjId, ring_m: &str, seat: u32) -> ObjId {
        let [x, y, d] = xyd;
        let t = self.canvas(&format!("gauge.{key}"), size, size);
        self.gauges.push(Gauge { key, canvas: t.clone(), size: size as u32, seat });
        let mat = self.canvas_basic(&t, Some(0xdedede), false, true);
        let o = self.mesh(circle_geometry(d / 2.0, 36.0, 0.0, TAU), &mat, p, "");
        self.md.graph[o].position = v(x, y, 0.004);
        let r = self.mesh(ring_geometry(d / 2.0, d / 2.0 + 0.006, 36.0, 1.0, 0.0, TAU), ring_m, p, "");
        self.md.graph[r].position = v(x, y, 0.006);
        o
    }
    /// `rect(key, w, h, px, x, y, dyn, p, seat)`
    #[allow(clippy::too_many_arguments)]
    fn rect(&mut self, key: &'static str, w: f64, h: f64, px: f64, x: f64, y: f64, p: ObjId) -> ObjId {
        let t = self.canvas(&format!("rect.{key}"), w * px, h * px);
        let cv = self.canvases.last().unwrap();
        self.rects.push(Rect { key, canvas: t.clone(), width: cv.width, height: cv.height });
        let mat = self.canvas_basic(&t, Some(0xdedede), false, true);
        self.plane(w, h, &mat, x, y, 0.004, p, 0.0, 0.0)
    }
    /// `crt(w, h, px, x, y, p)`: the bezel box and the screen plane
    #[allow(clippy::too_many_arguments)]
    fn crt(&mut self, key: &str, w: f64, h: f64, px: f64, x: f64, y: f64, p: ObjId, black: &str) -> ObjId {
        self.b0(w + 0.03, h + 0.03, 0.03, black, x, y, -0.005, p);
        let t = self.canvas(&format!("crt.{key}"), w * px, h * px);
        let mat = self.canvas_basic(&t, None, false, true);
        self.plane(w, h, &mat, x, y, 0.012, p, 0.0, 0.0)
    }
}

/// A traced panel item: (NATOPS no., legend, x, y, w, h) in panel metres.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Item {
    pub(crate) n: u32,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) w: f64,
    pub(crate) h: f64,
}

const PANEL_TRACE: [(u32, &str, f64, f64, f64, f64); 24] = [
    (25, "VERTICAL VELOCITY", 1519.0, 1107.0, 94.0, 0.0),
    (24, "AIRSPEED / MACH", 1652.0, 1092.0, 139.0, 0.0),
    (22, "ALTIMETER", 1502.0, 1240.0, 139.0, 0.0),
    (23, "RADAR ALTIMETER", 1658.0, 1237.0, 139.0, 0.0),
    (27, "ANGLE OF ATTACK", 1774.0, 1162.0, 56.0, 244.0),
    (33, "VDI", 1947.0, 1162.0, 256.0, 244.0),
    (32, "AIR COMBAT MANEUVER PANEL", 1947.0, 925.0, 378.0, 144.0),
    (43, "STANDBY ATTITUDE", 2219.0, 1103.0, 106.0, 0.0),
    (40, "WING SWEEP", 2347.0, 1076.0, 100.0, 0.0),
    (42, "ACCELEROMETER", 2386.0, 1192.0, 100.0, 0.0),
    (46, "BDHI", 2238.0, 1248.0, 144.0, 0.0),
    (45, "CLOCK", 2392.0, 1290.0, 72.0, 0.0),
    (16, "NOZZLE POSITION", 1444.0, 1405.0, 50.0, 0.0),
    (16, "NOZZLE POSITION R", 1497.0, 1405.0, 50.0, 0.0),
    (17, "OIL PRESSURE", 1444.0, 1461.0, 50.0, 0.0),
    (18, "HYDRAULIC PRESSURE", 1497.0, 1461.0, 50.0, 0.0),
    (19, "RPM", 1574.0, 1520.0, 56.0, 256.0),
    (20, "TIT", 1641.0, 1520.0, 56.0, 256.0),
    (21, "FUEL FLOW", 1708.0, 1520.0, 56.0, 256.0),
    (15, "ENGINE PRESSURE RATIO", 1461.0, 1603.0, 122.0, 100.0),
    (34, "HSD", 1947.0, 1555.0, 222.0, 272.0),
    (48, "FUEL QUANTITY", 2246.0, 1517.0, 161.0, 250.0),
    (49, "LIQUID OXYGEN", 2424.0, 1470.0, 89.0, 0.0),
    (50, "CABIN PRESSURE ALTIMETER", 2419.0, 1579.0, 94.0, 0.0),
];

const RIO_TRACE: [(u32, &str, f64, f64, f64, f64); 23] = [
    (17, "DDD PANEL", 880.0, 400.0, 980.0, 380.0),
    (17, "DDD", 882.0, 418.0, 165.0, 160.0),
    (16, "STANDBY ATTITUDE", 232.0, 690.0, 125.0, 0.0),
    (15, "UHF REMOTE", 390.0, 717.0, 160.0, 75.0),
    (15, "UHF PLACARD", 257.0, 607.0, 125.0, 35.0),
    (14, "AIRSPEED / MACH", 150.0, 865.0, 160.0, 0.0),
    (13, "ALTIMETER", 360.0, 865.0, 160.0, 0.0),
    (23, "CLOCK", 1405.0, 695.0, 125.0, 0.0),
    (22, "FUEL TOTALIZER", 1530.0, 695.0, 100.0, 95.0),
    (24, "THREAT LIGHTS", 1290.0, 785.0, 70.0, 165.0),
    (26, "BDHI", 1440.0, 850.0, 165.0, 0.0),
    (25, "CANOPY JETTISON", 1690.0, 790.0, 50.0, 220.0),
    (11, "ARMAMENT", 150.0, 1280.0, 260.0, 560.0),
    (12, "SYSTEM TEST / POWER", 420.0, 1185.0, 240.0, 370.0),
    (18, "NAV CONTROL / DATA READOUT", 885.0, 720.0, 600.0, 90.0),
    (19, "TID", 885.0, 1045.0, 470.0, 0.0),
    (19, "TID BEZEL", 887.0, 1045.0, 625.0, 710.0),
    (20, "TID CONTROL", 880.0, 1340.0, 320.0, 120.0),
    (21, "HAND CONTROL UNIT", 885.0, 1560.0, 300.0, 200.0),
    (27, "CAUTION ADVISORY", 1345.0, 1255.0, 150.0, 230.0),
    (28, "ECM DISPLAY PANEL", 1640.0, 1280.0, 320.0, 560.0),
    (28, "ECM DISPLAY", 1650.0, 1325.0, 270.0, 0.0),
    (0, "", 0.0, 0.0, 0.0, 0.0),
];

pub(crate) fn pilot_item(name: &str) -> Item {
    let (n, _, px, py, w, h) = *PANEL_TRACE.iter().find(|t| t.1 == name).expect("item");
    let pxm = 1760.0;
    Item { n, x: (px - 1947.0) / pxm, y: (1162.0 - py) / pxm + 0.13, w: w / pxm, h: h / pxm }
}
pub(crate) fn rio_item(name: &str) -> Item {
    let (n, _, px, py, w, h) = *RIO_TRACE.iter().find(|t| t.1 == name).expect("item");
    let rpx = 2016.0;
    Item { n, x: (px - 885.0) / rpx, y: (1045.0 - py) / rpx, w: w / rpx, h: h / rpx }
}

/// a hole in a traced face: a rectangle (h > 0) or a circle 2 mm inside the bezel
fn hole(it: &Item) -> Path {
    let mut p = Path::new();
    if it.h != 0.0 {
        p.move_to(it.x - it.w / 2.0, it.y - it.h / 2.0);
        p.line_to(it.x - it.w / 2.0, it.y + it.h / 2.0);
        p.line_to(it.x + it.w / 2.0, it.y + it.h / 2.0);
        p.line_to(it.x + it.w / 2.0, it.y - it.h / 2.0);
        p.close_path();
    } else {
        p.absarc(it.x, it.y, it.w / 2.0 - 0.002, 0.0, TAU, true);
    }
    p
}

fn shape(pts: &[[f64; 2]]) -> Shape {
    Shape::from_points(&pts.iter().map(|&[x, y]| Vector2::new(x, y)).collect::<Vec<_>>())
}

/// remap a face's UVs onto its art canvas (`uv.setXY(i, u / W + 0.5, (v - y0) / H + 0.5)`)
fn remap_uv(g: &mut BufferGeometry, w: f64, h: f64, y0: f64) {
    let uv = g.attribute_mut("uv").unwrap();
    for i in 0..uv.count() {
        let (u, vv) = (uv.get_x(i), uv.get_y(i));
        uv.set_xy(i, u / w + 0.5, (vv - y0) / h + 0.5);
    }
}

/// `buildTomcatCockpit()`
pub fn build_tomcat_cockpit() -> TomcatCockpit {
    let tg = TomcatGeo::new();
    let mut b = B {
        md: Model::new(),
        tg: &tg,
        canvases: Vec::new(),
        gauges: Vec::new(),
        rects: Vec::new(),
        hits: Vec::new(),
        switches: Vec::new(),
        hit_m: String::new(),
    };
    let g = b.md.root;
    b.md.graph[g].visible = false;
    b.md.graph[g].name = "tomcatCockpit".into();
    let off = Tcat::COCKPIT_OFFSET;
    b.md.graph[g].position = v(off[0], off[1], off[2]);
    let abs = b.group(g, "", off[0], off[1], off[2]);
    b.md.graph[abs].position = b.md.graph[abs].position.negate();
    let grey = b.mm(0x3e4449);
    let dark = b.mm(0x1d2023);
    let black = b.mm(0x0a0b0c);
    let tub_m = b.mm(0x4a5056);
    let suit = b.mm(0x5b6340);
    let glove = b.mm(0x3a2c22);
    let yellow = b.mm(0xd8b018);
    let red_m = b.mm(0xb81a10);
    let metal = b.mm(0x7a8086);
    let seat_m = b.mm(0x2f3336);
    let cushion = b.mm(0x3d4a35);
    let _helm_w = b.mm(0xe8eae4);
    let bat_m = b.mm(0xd6d6ce);

    // ---- tubs
    let (xw, sill_y) = (0.55, 0.74);
    for s in [-1.0, 1.0] {
        b.b0(0.03, 1.05, 3.2, &tub_m, s * (xw + 0.015), 0.23, -4.85, g);
        b.b0(0.1, 0.035, 3.2, &grey, s * (xw - 0.03), sill_y, -4.85, g);
        b.b0(0.2, 0.32, 1.45, &grey, s * 0.44, 0.27, -5.5, g);
        b.b0(0.2, 0.32, 1.25, &grey, s * 0.44, 0.31, -3.95, g);
    }
    b.b0(1.1, 0.03, 3.2, &dark, 0.0, -0.2, -4.85, g);
    b.b0(1.1, 1.0, 0.04, &tub_m, 0.0, 0.3, -3.3, g);
    b.b0(0.7, 0.5, 0.55, &dark, 0.0, 0.0, -6.42, g);
    let hood_m = b.m(0x141618, Side::Double);
    let rings = [
        airkit::arch(-6.13, 0.84, 0.5, 0.76, 13),
        airkit::arch(-6.45, 0.82, 0.54, 0.75, 13),
        airkit::arch(-6.8, 0.79, 0.55, 0.73, 13),
    ];
    b.mesh(airkit::loft(&rings, |_, _| 0, None), &hood_m, g, "");
    k::tube(&mut b.md, &airkit::arch(-6.13, 0.845, 0.5, 0.76, 9), 0.012, &black, g, "hoodLip", 12);

    // ---- windscreen, canopy
    let glass = b.md.add_material(Material {
        kind: MaterialKind::Basic,
        color: Color::from_hex(0xb8dcff as f64),
        transparent: true,
        opacity: 0.06,
        depth_write: false,
        side: Side::Double,
        ..Material::default()
    });
    let frame_m = b.mm(0x2b2f33);
    let hoop = |z: f64, o: f64, n: usize| -> Vec<[f64; 3]> {
        b.tg.canopy_hoop(z, o, n).iter().map(|p| p.to_array()).collect()
    };
    let (h1, h2) = (hoop(Z_BOW, -0.02, 16), hoop(-8.36, -0.015, 16));
    let ws = b.mesh(tg.canopy_geo(-8.40, Z_BOW, 0.0, 24, 0), &glass, abs, "");
    b.md.scene.meshes.get_mut(&ws).unwrap().render_order = 5.0;
    k::tube(&mut b.md, &h1, 0.035, &frame_m, abs, "wsBow", 24);
    k::tube(&mut b.md, &h2, 0.02, &frame_m, abs, "wsBase", 24);
    {
        let top = tg.canopy_hoop(Z_BOW + 0.04, -0.045, 16)[8];
        for x in [-0.18, 0.0, 0.18] {
            b.b0(0.11, 0.035, 0.015, &metal, x, top.y - 0.02, top.z + 0.02, abs);
        }
    }
    let hinge = Tcat::CANOPY_HINGE;
    let canopy_g = b.group(abs, "", hinge[0], hinge[1], hinge[2]);
    let cvv = b.group(canopy_g, "", hinge[0], hinge[1], hinge[2]);
    b.md.graph[cvv].position = b.md.graph[cvv].position.negate();
    let cnp = b.mesh(tg.canopy_geo(Z_BOW, Z_GLASS_END, 0.0, 28, 0), &glass, cvv, "");
    b.md.scene.meshes.get_mut(&cnp).unwrap().render_order = 5.0;
    let aft_m = b.m(0x3a3e42, Side::Double);
    b.mesh(tg.canopy_geo(Z_GLASS_END, -2.95, -0.01, 20, 0), &aft_m, cvv, "");
    let (h3, h4) = (hoop(-6.05, -0.02, 16), hoop(Z_GLASS_END, -0.02, 16));
    k::tube(&mut b.md, &h3, 0.025, &frame_m, cvv, "midBow", 24);
    k::tube(&mut b.md, &h4, 0.035, &frame_m, cvv, "aftBow", 24);
    for s in [-1.0, 1.0] {
        let pts: Vec<[f64; 3]> = (0..9)
            .map(|i| {
                let z = Z_BOW + (Z_GLASS_END - Z_BOW) * i as f64 / 8.0;
                [s * (canopy_w(z) - 0.01), sill(z) - 0.02, z]
            })
            .collect();
        k::tube(&mut b.md, &pts, 0.03, &frame_m, cvv, "sill", 16);
    }
    {
        let top = tg.canopy_hoop(-6.05, -0.06, 16)[8];
        b.b0(0.6, 0.05, 0.05, &frame_m, 0.0, top.y, top.z, cvv);
    }
    // ---- the seats
    let seat = |b: &mut B, z: f64, y0: f64| {
        let s = b.group(g, "seat", 0.0, y0, z);
        b.b0(0.5, 0.1, 0.5, &seat_m, 0.0, 0.18, -0.22, s);
        b.b0(0.44, 0.06, 0.44, &cushion, 0.0, 0.25, -0.22, s);
        b.bx(0.52, 0.76, 0.12, &seat_m, 0.0, 0.58, 0.08, s, -0.16, 0.0, 0.0);
        b.bx(0.44, 0.66, 0.04, &cushion, 0.0, 0.57, 0.0, s, -0.16, 0.0, 0.0);
        b.bx(0.38, 0.2, 0.24, &seat_m, 0.0, 0.88, 0.2, s, -0.16, 0.0, 0.0);
        for kk in [-1.0, 1.0] {
            b.bx(0.05, 0.8, 0.1, &metal, kk * 0.27, 0.55, 0.14, s, -0.16, 0.0, 0.0);
        }
        let fc = b.group(s, "", 0.0, 1.0, 0.18);
        for i in 0..7 {
            let mat = if i % 2 == 1 { black.clone() } else { yellow.clone() };
            b.b0(0.03, 0.025, 0.025, &mat, -0.09 + i as f64 * 0.03, 0.02, -0.12, fc);
        }
        for kk in [-1.0, 1.0] {
            b.b0(0.025, 0.07, 0.025, &yellow, kk * 0.1, -0.01, -0.1, fc);
        }
        let lh = b.group(s, "", 0.0, 0.24, -0.5);
        for i in 0..5 {
            let mat = if i % 2 == 1 { black.clone() } else { yellow.clone() };
            b.b0(0.03, 0.02, 0.02, &mat, -0.06 + i as f64 * 0.03, 0.02, 0.0, lh);
        }
        s
    };
    seat(&mut b, -5.15, 0.05);
    seat(&mut b, -3.9, 0.1);
    let pilot_fig = b.group(g, "", 0.0, 0.0, 0.0);
    let pilot_person = {
        let p = b.md.graph.create();
        b.md.graph[p].name = "pilotPerson".into();
        b.md.graph[p].set_rotation(Euler::new(0.0, PI, 0.0, Order::XYZ));
        b.md.graph[p].position = v(0.0, 0.25, -5.36);
        b.md.graph.add(pilot_fig, p);
        p
    };

    // ---- the HUD
    let hud_t = b.canvas("hud", 560.0, 518.0);
    let hud_m = b.canvas_basic(&hud_t, None, true, false);
    let (hz, hcy, hhw, hhh) = (-6.12, 1.05, 0.13, 0.12);
    let hud = b.mesh(plane_geometry(hhw * 2.0, hhh * 2.0, 1.0, 1.0), &hud_m, g, "");
    b.md.graph[hud].position = v(0.0, hcy, hz);
    b.md.scene.meshes.get_mut(&hud).unwrap().render_order = 6.0;
    let comb_m = b.md.add_material(Material {
        kind: MaterialKind::Basic,
        color: Color::from_hex(0x9fe8c0 as f64),
        transparent: true,
        opacity: 0.06,
        depth_write: false,
        side: Side::Double,
        ..Material::default()
    });
    let comb = b.mesh(plane_geometry(hhw * 2.0, hhh * 2.0, 1.0, 1.0), &comb_m, g, "");
    b.md.graph[comb].position = v(0.0, hcy, hz - 0.004);
    b.md.scene.meshes.get_mut(&comb).unwrap().render_order = 5.0;
    for s in [-1.0, 1.0] {
        b.b0(0.006, 0.33, 0.01, &black, s * (hhw + 0.004), 1.015, hz, g);
    }
    b.b0(0.26, 0.012, 0.012, &black, 0.0, hcy - hhh - 0.006, hz, g);
    b.b0(0.24, 0.04, 0.16, &black, 0.0, 0.83, -6.2, g);

    // ---- the main instrument panel
    let pp = b.group(g, "", 0.0, 0.5, -6.22);
    b.md.graph[pp].set_rotation(Euler::new(-0.3, 0.0, 0.0, Order::XYZ));
    let (pw, ph) = (1.1, 0.66);
    let art = b.canvas("panelArt", 1100.0, 660.0);
    let out: [[f64; 2]; 16] = [
        [-0.335, 0.03],
        [-0.30, 0.215],
        [-0.235, 0.255],
        [-0.125, 0.255],
        [-0.118, 0.33],
        [0.118, 0.33],
        [0.125, 0.255],
        [0.235, 0.255],
        [0.30, 0.215],
        [0.335, 0.03],
        [0.33, -0.215],
        [0.115, -0.215],
        [0.07, -0.25],
        [-0.07, -0.25],
        [-0.115, -0.215],
        [-0.33, -0.215],
    ];
    let mut face = shape(&out);
    for t in PANEL_TRACE.iter() {
        let it = pilot_item(t.1);
        if it.n != 32 && it.n != 15 {
            face.holes.push(hole(&it));
        }
    }
    let mut face_geo = shape_geometry(&face, 24);
    remap_uv(&mut face_geo, pw, ph, 0.0);
    let art_m = b.canvas_lambert(&art);
    b.mesh(face_geo, &art_m, pp, "");
    let back = b.mesh(shape_geometry(&shape(&out), 12), &black, pp, "");
    b.md.graph[back].position.z = -0.035;
    let gl = |name: &str| {
        let it = pilot_item(name);
        [it.x, it.y, it.w]
    };
    let ring_m = b.mm(0x26282a);
    let vl = b.group(pp, "", -0.40, -0.04, 0.035);
    b.md.graph[vl].set_rotation(Euler::new(0.0, 0.6, 0.0, Order::XYZ));
    let vr = b.group(pp, "", 0.40, -0.04, 0.035);
    b.md.graph[vr].set_rotation(Euler::new(0.0, -0.6, 0.0, Order::XYZ));
    for vv in [vl, vr] {
        b.b0(0.12, 0.26, 0.02, &dark, 0.0, 0.0, -0.012, vv);
    }
    let vdi = pilot_item("VDI");
    b.crt("vdi", vdi.w - 0.03, vdi.h - 0.03, 2400.0, vdi.x, vdi.y, pp, &black);
    let hsd = pilot_item("HSD");
    b.crt("hsd", hsd.w - 0.03, hsd.w - 0.03, 2400.0, hsd.x, hsd.y + 0.01, pp, &black);
    let mut lamps: Vec<(String, Lamp)> = Vec::new();
    for (key, p, w, h, x, y, z, rx) in [
        ("mc", pp, 0.06, 0.026, -0.19, 0.232, 0.005, 0.0),
        ("wheels", pp, 0.05, 0.024, -0.255, 0.232, 0.005, 0.0),
        ("altlo", pp, 0.04, 0.022, -0.105, 0.045, 0.005, 0.0),
        ("launch", pp, 0.05, 0.024, 0.19, 0.232, 0.005, 0.0),
        ("acm", pp, 0.04, 0.02, 0.09, 0.315, 0.005, 0.0),
        ("sweep", pp, 0.05, 0.022, 0.25, 0.232, 0.005, 0.0),
        ("hook", vr, 0.05, 0.022, 0.0, 0.1, 0.005, 0.0),
        ("fireL", g, 0.075, 0.034, -0.38, 0.875, -6.15, -0.5),
        ("fireR", g, 0.075, 0.034, 0.38, 0.875, -6.15, -0.5),
    ] {
        let l = b.lamp(key, p, w, h, x, y, z, rx, 0.0);
        lamps.push((key.into(), l));
    }
    // the AoA indexer (each: on drawn first, then off)
    for (key, y) in [("idx.hi", 0.95), ("idx.on", 0.93), ("idx.lo", 0.91)] {
        let on = b.canvas(&format!("{key}.on"), 64.0, 64.0);
        let off = b.canvas(&format!("{key}.off"), 64.0, 64.0);
        let mat = b.canvas_basic(&off, None, true, true);
        let o = b.plane(0.018, 0.018, &mat, -0.185, y, -6.128, g, 0.0, 0.0);
        lamps.push((key.into(), Lamp { object: o, on, off, material: mat, lit: false }));
    }
    b.b0(0.026, 0.066, 0.012, &black, -0.185, 0.93, -6.136, g);
    let kp = b.group(g, "", 0.525, 0.56, -5.72);
    b.md.graph[kp].set_rotation(Euler::new(0.0, -PI / 2.0 + 0.25, 0.0, Order::XYZ));
    b.b0(0.24, 0.232, 0.03, &dark, 0.0, 0.0, -0.016, kp);
    let caut = b.canvas("caut", 480.0, 462.0);
    let caut_m = b.canvas_basic(&caut, None, false, true);
    b.plane(0.22, 0.212, &caut_m, 0.0, 0.0, 0.001, kp, 0.0, 0.0);

    // ---- switches, handles and their hit boxes
    b.hit_m = b.md.add_material(Material { kind: MaterialKind::Basic, visible: false, ..Material::default() });
    let gear_h = b.group(vl, "", 0.0, -0.06, 0.02);
    b.b0(0.014, 0.1, 0.014, &metal, 0.0, 0.0, 0.0, gear_h);
    let knob = b.mm(0xe8e8e0);
    b.cyl(0.028, 0.028, 0.022, &knob, 0.0, 0.055, 0.0, gear_h, PI / 2.0, 0.0, 14.0);
    let gr_m = b.lit(0x300808);
    let gear_red_m = gr_m.clone();
    let gear_red = b.mesh(circle_geometry(0.012, 10.0, 0.0, TAU), &gr_m, gear_h, "");
    b.md.graph[gear_red].position = v(0.0, 0.055, 0.012);
    b.hit("gear", 0.07, 0.15, 0.08, 0.0, -0.04, 0.03, vl, "LANDING GEAR", 0);
    let hook_h = b.group(vr, "", 0.0, -0.04, 0.02);
    b.b0(0.014, 0.1, 0.014, &metal, 0.0, 0.0, 0.0, hook_h);
    b.b0(0.06, 0.02, 0.03, &yellow, 0.0, 0.055, 0.006, hook_h);
    b.hit("hook", 0.07, 0.15, 0.08, 0.0, -0.02, 0.03, vr, "ARRESTING HOOK", 0);
    b.toggle("arm", pp, -0.07, 0.25, "MASTER ARM", 0, 0.045, &metal, &bat_m);
    let wm = b.mm(0x50565c);
    b.button("wpn", pp, 0.0, 0.25, 0.045, 0.024, &wm, "WEAPON SELECT  SW / SP / PH / GUN", 0);
    let mut mode_buttons = [g; 5];
    for (i, md_) in MODES.iter().enumerate() {
        let bm = b.mm(0x50565c);
        mode_buttons[i] = b.button(
            &format!("hud:{md_}"),
            pp,
            -0.09 + i as f64 * 0.04,
            0.293,
            0.034,
            0.018,
            &bm,
            &format!("HUD MODE {md_}"),
            0,
        );
    }
    let hm = b.mm(0x50565c);
    b.button("hsdmode", pp, 0.088, -0.205, 0.026, 0.018, &hm, "HSD  NAV / TID REPEAT", 0);
    b.hit("mc", 0.07, 0.035, 0.03, -0.19, 0.232, 0.01, pp, "MASTER CAUTION RESET", 0);
    b.cyl(0.014, 0.014, 0.012, &red_m, 0.065, 0.25, 0.008, pp, PI / 2.0, 0.0, 12.0);
    b.hit("jett", 0.04, 0.04, 0.03, 0.065, 0.25, 0.01, pp, "ACM JETTISON (STORES)", 0);
    b.hit("fireL", 0.08, 0.05, 0.04, -0.38, 0.875, -6.15, g, "L FIRE  -  PUSH TO DISCHARGE", 0);
    b.hit("fireR", 0.08, 0.05, 0.04, 0.38, 0.875, -6.15, g, "R FIRE  -  PUSH TO DISCHARGE", 0);
    let con_l = b.canvas("consoleL", 440.0, 1520.0);
    let con_r = b.canvas("consoleR", 440.0, 1520.0);
    let lc = b.group(g, "", -0.44, 0.432, -5.5);
    b.md.graph[lc].set_rotation(Euler::new(-PI / 2.0, 0.0, 0.0, Order::XYZ));
    let rc = b.group(g, "", 0.44, 0.432, -5.5);
    b.md.graph[rc].set_rotation(Euler::new(-PI / 2.0, 0.0, 0.0, Order::XYZ));
    let clm = b.canvas_lambert(&con_l);
    b.plane(0.2, 0.69, &clm, 0.0, 0.0, 0.001, lc, 0.0, 0.0);
    let crm = b.canvas_lambert(&con_r);
    b.plane(0.2, 0.69, &crm, 0.0, 0.0, 0.001, rc, 0.0, 0.0);
    let mut throttles = [g; 2];
    for (i, x) in [-0.032, 0.026].into_iter().enumerate() {
        let t = b.group(lc, "", x, 0.0, 0.0);
        b.b0(0.012, 0.014, 0.1, &metal, 0.0, 0.0, 0.05, t);
        let gm_ = b.mm(0x24272a);
        let grip = b.b0(
            if i > 0 { 0.045 } else { 0.052 },
            0.055,
            0.11,
            &gm_,
            if i > 0 { 0.004 } else { -0.006 },
            -0.01,
            0.14,
            t,
        );
        b.md.graph[grip].set_rotation(Euler::new(0.28, 0.0, 0.0, Order::XYZ));
        let sm = if i > 0 { b.mm(0x9a9a92) } else { red_m.clone() };
        b.b0(0.02, 0.012, 0.012, &sm, if i > 0 { 0.012 } else { -0.03 }, 0.0, 0.17, t);
        throttles[i] = t;
    }
    b.b0(0.075, 0.3, 0.012, &black, 0.0, 0.0, 0.002, lc);
    b.b0(0.012, 0.006, 0.014, &yellow, -0.045, 0.092, 0.008, lc);
    b.b0(0.012, 0.006, 0.014, &yellow, 0.045, 0.092, 0.008, lc);
    let mil = b.mm(0xe0e0d8);
    b.b0(0.012, 0.006, 0.014, &mil, -0.045, 0.082, 0.008, lc);
    let ssm = b.mm(0xd0d0c8);
    let sweep_switch = b.b0(0.012, 0.016, 0.012, &ssm, -0.04, 0.0, 0.16, throttles[0]);
    b.hit("sweepFwd", 0.05, 0.035, 0.05, -0.035, 0.035, 0.15, lc, "WING SWEEP  FWD (MAN)", 0);
    b.hit("sweepAft", 0.05, 0.035, 0.05, -0.035, -0.035, 0.15, lc, "WING SWEEP  AFT (MAN)", 0);
    b.hit("sweepAuto", 0.04, 0.03, 0.04, 0.03, 0.0, 0.17, lc, "WING SWEEP  AUTO", 0);
    for (i, t) in throttles.into_iter().enumerate() {
        let fm = b.mm(0xe8e8e0);
        b.b0(0.018, 0.014, 0.012, &fm, if i > 0 { 0.014 } else { -0.014 }, -0.03, 0.03, t);
        let (id, lab) = if i > 0 { ("thrR", "RIGHT") } else { ("thrL", "LEFT") };
        b.hit(
            id,
            0.03,
            0.045,
            0.06,
            if i > 0 { 0.016 } else { -0.016 },
            -0.03,
            0.04,
            t,
            &format!("{lab} THROTTLE  OFF / IDLE  (FINGER LIFT)"),
            0,
        );
    }
    for x in [-0.045, 0.045] {
        let im = b.mm(0xb03020);
        b.b0(0.012, 0.006, 0.014, &im, x, -0.11, 0.008, lc);
    }
    let eh = b.group(g, "", -0.505, 0.6, -5.5);
    b.b0(0.03, 0.02, 0.36, &dark, 0.0, 0.0, 0.0, eh);
    let mut vq = 20.0;
    while vq <= 76.0 {
        let qm = b.mm(0xe6e2cf);
        b.b0(0.034, 0.003, 0.004, &qm, 0.0, 0.011, -0.15 + 0.3 * (m::min(vq, 75.0) - 20.0) / 55.0, eh);
        vq += 8.0;
    }
    let eh_lever = b.group(eh, "", 0.0, 0.0, 0.0);
    b.b0(0.012, 0.1, 0.012, &metal, 0.0, 0.05, 0.0, eh_lever);
    let elm = b.mm(0xe8e8e0);
    b.b0(0.06, 0.02, 0.025, &elm, 0.0, 0.1, 0.0, eh_lever);
    let eh_guard = b.group(eh, "", 0.0, 0.012, -0.19);
    b.b0(0.04, 0.008, 0.09, &red_m, 0.0, 0.0, 0.045, eh_guard);
    b.hit(
        "emer",
        0.06,
        0.06,
        0.1,
        -0.505,
        0.63,
        -5.64,
        g,
        "EMERGENCY WING SWEEP  -  GUARD (UP = EMER, DOWN = AUTO)",
        0,
    );
    b.hit("emerFwd", 0.06, 0.13, 0.11, -0.505, 0.65, -5.535, g, "EMERGENCY WING SWEEP HANDLE  -  FORWARD 5°", 0);
    b.hit("emerAft", 0.06, 0.13, 0.15, -0.505, 0.65, -5.405, g, "EMERGENCY WING SWEEP HANDLE  -  AFT 5°", 0);
    let flap_h = b.group(lc, "", -0.05, 0.27, 0.0);
    b.b0(0.01, 0.01, 0.07, &metal, 0.0, 0.0, 0.035, flap_h);
    let fhm = b.mm(0xe8e8e0);
    b.b0(0.04, 0.02, 0.02, &fhm, 0.0, 0.0, 0.075, flap_h);
    b.hit("flaps", 0.06, 0.06, 0.1, -0.05, 0.27, 0.05, lc, "FLAPS  UP / DN", 0);
    b.toggle("dump", lc, 0.05, 0.27, "FUEL DUMP", 0, 0.04, &metal, &bat_m);
    b.toggle("sasP", lc, -0.07, -0.215, "STAB AUG  PITCH", 0, 0.032, &metal, &bat_m);
    b.toggle("sasR", lc, -0.035, -0.215, "STAB AUG  ROLL", 0, 0.032, &metal, &bat_m);
    b.toggle("sasY", lc, 0.0, -0.215, "STAB AUG  YAW", 0, 0.032, &metal, &bat_m);
    b.toggle(
        "afcs",
        lc,
        -0.05,
        -0.29,
        "AUTOPILOT ENGAGE  (ATTITUDE HOLD, CONTROL STICK STEERING)",
        0,
        0.04,
        &metal,
        &bat_m,
    );
    b.toggle("alt", lc, -0.005, -0.29, "AUTOPILOT  ALTITUDE HOLD", 0, 0.04, &metal, &bat_m);
    b.toggle("genL", rc, -0.055, 0.29, "L GENERATOR  NORM / OFF", 0, 0.04, &metal, &bat_m);
    b.toggle("genR", rc, -0.015, 0.29, "R GENERATOR  NORM / OFF", 0, 0.04, &metal, &bat_m);
    b.b0(0.024, 0.03, 0.012, &red_m, 0.045, 0.29, 0.012, rc);
    b.cyl(0.011, 0.011, 0.006, &metal, -0.02, 0.165, 0.003, rc, PI / 2.0, 0.0, 10.0);
    let crank_switch = b.group(rc, "", -0.02, 0.165, 0.005);
    b.cyl(0.004, 0.006, 0.034, &bat_m, 0.0, 0.0, 0.017, crank_switch, PI / 2.0, 0.0, 10.0);
    b.hit("crankL", 0.04, 0.05, 0.05, -0.045, 0.165, 0.02, rc, "ENG CRANK  L  (HELD IN TO 50% RPM)", 0);
    b.hit("crankR", 0.04, 0.05, 0.05, 0.005, 0.165, 0.02, rc, "ENG CRANK  R  (HELD IN TO 50% RPM)", 0);
    b.b0(0.022, 0.022, 0.016, &black, 0.06, 0.165, 0.008, rc);
    b.toggle("lights", rc, -0.05, 0.04, "EXT LIGHTS  MASTER", 0, 0.045, &metal, &bat_m);
    let can_h = b.group(rc, "", 0.04, 0.02, 0.0);
    b.b0(0.008, 0.008, 0.05, &metal, 0.0, 0.0, 0.025, can_h);
    b.b0(0.05, 0.014, 0.014, &yellow, 0.0, 0.0, 0.055, can_h);
    b.hit("canopy", 0.06, 0.05, 0.08, 0.04, 0.02, 0.04, rc, "CANOPY HANDLE  OPEN / CLOSE", 0);
    let pb_h = b.group(rc, "", -0.02, -0.11, 0.0);
    b.b0(0.008, 0.008, 0.035, &metal, 0.0, 0.0, 0.018, pb_h);
    let pbm = b.mm(0xd04020);
    b.b0(0.04, 0.012, 0.012, &pbm, 0.0, 0.0, 0.04, pb_h);
    b.hit("pbrake", 0.05, 0.04, 0.07, -0.02, -0.11, 0.035, rc, "PARKING BRAKE", 0);
    b.hit("eject", 0.24, 0.1, 0.12, 0.0, 1.14, -5.05, g, "EJECT  -  FACE CURTAIN (CLICK TWICE)", 0);
    b.hit("eject", 0.16, 0.06, 0.1, 0.0, 0.3, -5.67, g, "EJECT  -  LOWER HANDLE (CLICK TWICE)", 0);

    // ---- stick, pedals, the pilot's legs and hands
    let stick = b.group(g, "", 0.0, 0.02, -5.8);
    b.cyl(0.07, 0.09, 0.06, &black, 0.0, 0.0, 0.0, stick, 0.0, 0.0, 10.0);
    b.cyl(0.015, 0.018, 0.4, &metal, 0.0, 0.21, 0.0, stick, 0.0, 0.0, 10.0);
    let grip = b.group(stick, "", 0.0, 0.45, 0.0);
    b.bx(0.045, 0.13, 0.05, &black, 0.0, 0.0, 0.0, grip, 0.15, 0.0, 0.0);
    let tm3 = b.mm(0x333333);
    b.b0(0.012, 0.03, 0.016, &tm3, 0.0, 0.02, -0.03, grip);
    b.b0(0.05, 0.03, 0.06, &black, 0.0, 0.075, -0.005, grip);
    let mut pedals = [(g, g); 2];
    for (i, x) in [-0.17, 0.17].into_iter().enumerate() {
        let p = b.group(g, "", x, -0.08, -6.35);
        let pl = b.bx(0.1, 0.2, 0.025, &metal, 0.0, 0.06, 0.0, p, -0.35, 0.0, 0.0);
        b.b0(0.02, 0.18, 0.02, &dark, 0.0, -0.04, 0.06, p);
        pedals[i] = (p, pl);
    }
    for s in [-1.0, 1.0] {
        let (hip, knee, ank) = (v(s * 0.12, 0.4, -5.27), v(s * 0.2, 0.4, -5.8), v(s * 0.19, -0.05, -6.12));
        b.limb(hip, knee, 0.072, &suit, g);
        b.limb(knee, ank, 0.056, &suit, g);
        let boot = b.b0(0.1, 0.09, 0.24, &black, s * 0.19, -0.08, -6.2, g);
        b.md.graph[boot].set_rotation(Euler::new(-0.35, 0.0, 0.0, Order::XYZ));
    }
    let hand_r = b.group(grip, "", 0.0, 0.0, 0.0);
    b.b0(0.075, 0.09, 0.075, &glove, 0.0, -0.005, 0.01, hand_r);
    b.limb(v(0.15, 0.48, -5.25), v(0.03, 0.5, -5.7), 0.042, &suit, g);
    let hand_l = b.group(throttles[0], "", 0.02, 0.0, 0.14);
    b.b0(0.07, 0.08, 0.06, &glove, 0.0, 0.0, 0.0, hand_l);
    b.limb(v(0.01, -0.02, 0.15), v(-0.03, -0.27, 0.22), 0.04, &suit, throttles[0]);

    // ---- the RIO's cockpit
    let rp = b.group(g, "", 0.0, 0.58, -4.78);
    b.md.graph[rp].set_rotation(Euler::new(-0.30, 0.0, 0.0, Order::XYZ));
    let rpx = 2016.0;
    let rout: Vec<[f64; 2]> = [
        [60.0, 480.0],
        [1740.0, 480.0],
        [1800.0, 995.0],
        [1200.0, 995.0],
        [1200.0, 1400.0],
        [575.0, 1400.0],
        [575.0, 995.0],
        [0.0, 995.0],
    ]
    .iter()
    .map(|&[px, py]| [(px - 885.0) / rpx, (1045.0 - py) / rpx])
    .collect();
    let (rpw, rph, rpy) = (0.92, 0.5, 0.05);
    let rart = b.canvas("rioArt", 1104.0, 600.0);
    let mut rface = shape(&rout);
    for kk in [
        "STANDBY ATTITUDE",
        "AIRSPEED / MACH",
        "ALTIMETER",
        "CLOCK",
        "BDHI",
        "TID",
        "UHF REMOTE",
        "FUEL TOTALIZER",
        "THREAT LIGHTS",
    ] {
        rface.holes.push(hole(&rio_item(kk)));
    }
    let mut rface_geo = shape_geometry(&rface, 24);
    remap_uv(&mut rface_geo, rpw, rph, rpy);
    let rart_m = b.canvas_lambert(&rart);
    b.mesh(rface_geo, &rart_m, rp, "");
    let bk = b.mesh(shape_geometry(&shape(&rout), 12), &black, rp, "");
    b.md.graph[bk].position.z = -0.035;
    let dddp = rio_item("DDD PANEL");
    b.bx(0.94, 0.04, 0.14, &hood_m, 0.0, dddp.y - dddp.h / 2.0 - 0.01, -0.05, rp, 0.3, 0.0, 0.0);
    {
        let bz = rio_item("TID BEZEL");
        b.b0(bz.w, bz.h, 0.03, &black, bz.x, bz.y, -0.012, rp);
    }
    let tid = rio_item("TID");
    let tid_t = b.canvas("tid", 560.0, 560.0);
    let tid_m = b.canvas_basic(&tid_t, None, false, true);
    let tid_o = b.mesh(circle_geometry(tid.w / 2.0, 48.0, 0.0, TAU), &tid_m, rp, "");
    b.md.graph[tid_o].position = v(tid.x, tid.y, 0.012);
    {
        let r = tid.w / 2.0;
        let ring = b.mesh(ring_geometry(r, r + 0.012, 48.0, 1.0, 0.0, TAU), &ring_m, rp, "");
        b.md.graph[ring].position = v(tid.x, tid.y, 0.014);
    }
    let navr = rio_item("NAV CONTROL / DATA READOUT");
    b.b0(navr.w, navr.h, 0.012, &dark, navr.x, navr.y, 0.004, rp);
    b.rect("navRead", navr.w - 0.03, navr.h - 0.012, 2400.0, navr.x, navr.y + 0.003, rp);
    for x in [-0.083, 0.077] {
        b.cyl(0.011, 0.012, 0.014, &black, x, navr.y - 0.034, 0.007, rp, PI / 2.0, 0.0, 10.0);
    }
    let tcp = rio_item("TID CONTROL");
    b.b0(tcp.w, tcp.h, 0.012, &dark, tcp.x, tcp.y, 0.004, rp);
    let tcp_x = |px: f64| (px - 885.0) / rpx;
    for px in [790.0, 832.0, 874.0, 916.0, 958.0, 1000.0] {
        b.toggle(
            &format!("rio:tc{px}"),
            rp,
            tcp_x(px),
            (1045.0 - 1330.0) / rpx,
            "TID CONTROL  (NOT SIMULATED)",
            1,
            0.02,
            &metal,
            &bat_m,
        );
    }
    let bm1 = b.mm(0x50565c);
    b.button("rio:rng-", rp, tcp_x(790.0), (1045.0 - 1400.0) / rpx, 0.026, 0.016, &bm1, "TID RANGE DOWN", 1);
    let bm2 = b.mm(0x50565c);
    b.button("rio:rng+", rp, tcp_x(975.0), (1045.0 - 1400.0) / rpx, 0.026, 0.016, &bm2, "TID RANGE UP", 1);
    let bm3 = b.mm(0x50565c);
    b.button("rio:next", rp, tcp_x(882.0), (1045.0 - 1400.0) / rpx, 0.03, 0.016, &bm3, "HOOK NEXT TRACK", 1);
    let rd = b.group(rp, "", dddp.x, dddp.y, -0.02);
    b.md.graph[rd].set_rotation(Euler::new(0.12, 0.0, 0.0, Order::XYZ));
    let ddart = b.canvas("dddArt", m::round(dddp.w * 2400.0), m::round(dddp.h * 2400.0));
    let ddm = b.canvas_lambert(&ddart);
    b.plane(dddp.w, dddp.h, &ddm, 0.0, 0.0, 0.0, rd, 0.0, 0.0);
    b.b0(dddp.w, dddp.h, 0.03, &black, 0.0, 0.0, -0.016, rd);
    b.bx(dddp.w + 0.04, 0.03, 0.16, &hood_m, 0.0, dddp.h / 2.0 + 0.01, -0.06, rd, 0.15, 0.0, 0.0);
    for s in [-1.0, 1.0] {
        b.b0(0.02, dddp.h + 0.02, 0.1, &hood_m, s * (dddp.w / 2.0 + 0.01), 0.0, -0.04, rd);
    }
    let ddw = rio_item("DDD");
    b.crt("ddd", ddw.w, ddw.h, 3000.0, ddw.x - dddp.x, ddw.y - dddp.y, rd, &black);
    let dd_x = |px: f64| (px - 880.0) / rpx;
    let dd_y = |py: f64| (400.0 - py) / rpx;
    for [px, py] in [
        [455.0, 265.0],
        [513.0, 265.0],
        [475.0, 378.0],
        [555.0, 378.0],
        [520.0, 448.0],
        [735.0, 545.0],
        [755.0, 340.0],
        [1035.0, 340.0],
        [1035.0, 465.0],
        [1025.0, 545.0],
    ] {
        b.cyl(0.009, 0.011, 0.012, &black, dd_x(px), dd_y(py), 0.006, rd, PI / 2.0, 0.0, 10.0);
    }
    for [px, py] in [[585.0, 260.0], [658.0, 260.0], [1105.0, 265.0], [1170.0, 265.0], [1140.0, 375.0]] {
        b.toggle(
            &format!("rio:dd{px}"),
            rd,
            dd_x(px),
            dd_y(py),
            "RADAR CONTROL  (NOT SIMULATED)",
            1,
            0.02,
            &metal,
            &bat_m,
        );
    }
    b.b0(0.012, 0.12, 0.008, &metal, dd_x(650.0), dd_y(415.0), 0.004, rd);
    for (key, px) in [("stt", 760.0), ("tws", 808.0), ("rws", 856.0), ("pd", 904.0), ("pulse", 952.0), ("acm", 1000.0)]
    {
        let l = b.lamp(&format!("rio.{key}"), rd, 0.022, 0.014, dd_x(px), dd_y(240.0), 0.002, 0.0, 0.0);
        lamps.push((format!("rio.{key}"), l));
    }
    {
        let u = rio_item("UHF REMOTE");
        b.rect("uhfRemote", u.w, u.h, 2400.0, u.x, u.y, rp);
    }
    {
        let f = rio_item("FUEL TOTALIZER");
        b.rect("fuelTot", f.w, f.h, 2400.0, f.x, f.y, rp);
    }
    let tl = rio_item("THREAT LIGHTS");
    for (i, t) in ["LAUNCH", "SAM", "AAA", "AI", "CW", "MSL"].iter().enumerate() {
        let l = b.lamp(
            &format!("threat.{t}"),
            rp,
            tl.w - 0.004,
            tl.h / 6.0 - 0.003,
            tl.x,
            tl.y + tl.h / 2.0 - tl.h / 12.0 - i as f64 * tl.h / 6.0,
            0.004,
            0.0,
            0.0,
        );
        lamps.push((format!("threat.{t}"), l));
    }
    {
        let cj = rio_item("CANOPY JETTISON");
        let h = b.group(rp, "", cj.x, cj.y, 0.02);
        b.b0(0.012, cj.h - 0.03, 0.012, &metal, 0.0, 0.0, 0.0, h);
        for i in 0..4 {
            let mat = if i % 2 == 1 { black.clone() } else { yellow.clone() };
            b.b0(cj.w, 0.012, 0.03, &mat, 0.0, cj.h / 2.0 - 0.02 - i as f64 * 0.012, 0.01, h);
        }
        b.hit("rio:cjett", 0.05, cj.h, 0.06, cj.x, cj.y, 0.03, rp, "CANOPY JETTISON HANDLE  (NOT SIMULATED)", 1);
    }
    let kpl = rio_item("SYSTEM TEST / POWER");
    let kpr = rio_item("CAUTION ADVISORY");
    let kp_art = b.canvas("kneeL", m::round(kpl.w * 2400.0), m::round(kpl.h * 2400.0));
    {
        let kk = b.group(rp, "", kpl.x, kpl.y, 0.01);
        b.md.graph[kk].set_rotation(Euler::new(-0.2, 0.0, 0.0, Order::XYZ));
        b.b0(kpl.w, kpl.h, 0.03, &dark, 0.0, 0.0, -0.016, kk);
        let km = b.canvas_lambert(&kp_art);
        b.plane(kpl.w, kpl.h, &km, 0.0, 0.0, 0.001, kk, 0.0, 0.0);
        b.cyl(0.02, 0.022, 0.016, &black, -0.03, 0.055, 0.008, kk, PI / 2.0, 0.0, 10.0);
        for x in [-0.035, 0.0, 0.035] {
            b.toggle(
                &format!("rio:st{}", ngc_core::jsutil::js_num_str(x)),
                kk,
                x,
                0.0,
                "SYSTEM POWER  (NOT SIMULATED)",
                1,
                0.02,
                &metal,
                &bat_m,
            );
        }
        let sw2 = b.group(kk, "", -0.03, -0.06, 0.006);
        b.b0(0.016, 0.05, 0.016, &yellow, 0.0, 0.0, 0.006, sw2);
        b.b0(0.02, 0.012, 0.02, &red_m, 0.0, 0.03, 0.01, sw2);
    }
    {
        let kk = b.group(rp, "", kpr.x, kpr.y, 0.01);
        b.md.graph[kk].set_rotation(Euler::new(-0.2, 0.0, 0.0, Order::XYZ));
        b.b0(kpr.w + 0.012, kpr.h + 0.012, 0.03, &dark, 0.0, 0.0, -0.016, kk);
        let cm2 = b.canvas_basic(&caut, None, false, true);
        b.plane(kpr.w, kpr.h - 0.028, &cm2, 0.0, -0.014, 0.001, kk, 0.0, 0.0);
        let l = b.lamp("rio.mc", kk, 0.05, 0.02, 0.0, kpr.h / 2.0 - 0.012, 0.002, 0.0, 0.0);
        lamps.push(("rio.mc".into(), l));
        b.hit("mc", 0.06, 0.028, 0.03, 0.0, kpr.h / 2.0 - 0.012, 0.01, kk, "MASTER CAUTION RESET", 1);
    }
    let arm = rio_item("ARMAMENT");
    let ecm = rio_item("ECM DISPLAY PANEL");
    let ecs = rio_item("ECM DISPLAY");
    let vlr = b.group(rp, "", arm.x + 0.03, arm.y, 0.03);
    b.md.graph[vlr].set_rotation(Euler::new(0.0, 0.35, 0.0, Order::XYZ));
    let vrr = b.group(rp, "", ecm.x - 0.035, ecm.y, 0.03);
    b.md.graph[vrr].set_rotation(Euler::new(0.0, -0.35, 0.0, Order::XYZ));
    let arm_art = b.canvas("armament", m::round(arm.w * 2400.0), m::round(arm.h * 2400.0));
    let ecm_art = b.canvas("ecm", m::round(ecm.w * 2400.0), m::round(ecm.h * 2400.0));
    b.b0(arm.w, arm.h, 0.03, &dark, 0.0, 0.0, -0.016, vlr);
    let am = b.canvas_lambert(&arm_art);
    b.plane(arm.w, arm.h, &am, 0.0, 0.0, 0.001, vlr, 0.0, 0.0);
    b.b0(ecm.w, ecm.h, 0.03, &dark, 0.0, 0.0, -0.016, vrr);
    let em = b.canvas_lambert(&ecm_art);
    b.plane(ecm.w, ecm.h, &em, 0.0, 0.0, 0.001, vrr, 0.0, 0.0);
    for (key, x) in [("ph", -0.04), ("sp", 0.0), ("sw", 0.04)] {
        let l = b.lamp(&format!("rio.{key}"), vlr, 0.03, 0.016, x, 0.09, 0.002, 0.0, 0.0);
        lamps.push((format!("rio.{key}"), l));
    }
    let bm4 = b.mm(0x50565c);
    b.button("rio:wpn", vlr, 0.0, 0.06, 0.05, 0.016, &bm4, "WEAPON TYPE  PH / SP / SW", 1);
    let bm5 = b.mm(0x50565c);
    b.button("rio:stt", vlr, -0.035, 0.01, 0.04, 0.018, &bm5, "STT LOCK / BREAK LOCK", 1);
    b.button("rio:launch", vlr, 0.035, 0.01, 0.034, 0.026, &red_m, "MISSILE LAUNCH (RIO)", 1);
    b.cyl(0.02, 0.022, 0.016, &black, -0.03, -0.05, 0.008, vlr, PI / 2.0, 0.0, 10.0);
    b.cyl(0.012, 0.014, 0.012, &black, 0.035, -0.05, 0.006, vlr, PI / 2.0, 0.0, 10.0);
    for x in [-0.04, -0.013, 0.013, 0.04] {
        b.toggle(
            &format!("rio:arm{}", ngc_core::jsutil::js_num_str(x)),
            vlr,
            x,
            -0.09,
            "ARMAMENT  (NOT SIMULATED)",
            1,
            0.02,
            &metal,
            &bat_m,
        );
    }
    let jm = b.mm(0xd0c020);
    b.b0(0.03, 0.03, 0.01, &jm, -0.035, -0.12, 0.006, vlr);
    let hcu = b.group(g, "", 0.0, 0.36, -4.42);
    b.b0(0.15, 0.1, 0.16, &grey, 0.0, 0.0, 0.0, hcu);
    b.b0(0.13, 0.012, 0.14, &black, 0.0, 0.056, 0.0, hcu);
    b.bx(0.04, 0.09, 0.05, &black, 0.0, 0.1, -0.01, hcu, 0.25, 0.0, 0.0);
    let hcm = b.mm(0x9a0f0f);
    b.bx(0.02, 0.02, 0.03, &hcm, 0.0, 0.135, -0.03, hcu, 0.25, 0.0, 0.0);
    let (rcon_w, rcon_l, rcon_px) = (0.2, 0.6, 1100.0);
    let mut rcon = Vec::new();
    for s in [-1.0, 1.0] {
        let t = b.canvas(
            if s < 0.0 { "rioConsoleL" } else { "rioConsoleR" },
            m::round(rcon_w * rcon_px),
            m::round(rcon_l * rcon_px),
        );
        let p = b.group(g, "", s * 0.44, 0.472, -3.95);
        b.md.graph[p].set_rotation(Euler::new(-PI / 2.0, 0.0, 0.0, Order::XYZ));
        let pm = b.canvas_lambert(&t);
        b.plane(rcon_w, rcon_l, &pm, 0.0, 0.0, 0.001, p, 0.0, 0.0);
        rcon.push(p);
    }
    b.toggle(
        "rio:cmd",
        rcon[0],
        -0.07,
        rcon_l / 2.0 - 0.025,
        "COMMAND EJECT SELECTOR  MCO / RIO ONLY",
        1,
        0.03,
        &metal,
        &bat_m,
    );
    {
        let lv = b.group(rcon[1], "", 0.105, rcon_l / 2.0 - 0.35 * rcon_l, 0.0);
        b.b0(0.008, 0.06, 0.008, &metal, 0.0, 0.0, 0.03, lv);
        let lm = b.mm(0xd0d0c8);
        b.b0(0.022, 0.012, 0.012, &lm, 0.0, 0.03, 0.055, lv);
    }
    b.hit("eject", 0.24, 0.1, 0.12, 0.0, 1.19, -3.8, g, "EJECT  -  FACE CURTAIN (CLICK TWICE)", 1);
    let rio_fig = b.group(g, "rioFig", 0.0, 0.0, 0.0);
    let _harn = b.mm(0x2a2c22);
    let _mask = b.mm(0x3a3d40);
    let _vis = b.md.add_material(Material {
        kind: MaterialKind::Lambert,
        color: Color::from_hex(0x1a2430 as f64),
        emissive: Color::from_hex(0x0a1018 as f64),
        ..Material::default()
    });
    let rio_head = b.group(rio_fig, "", 0.0, 1.1, -4.06);
    for s in [-1.0, 1.0] {
        let (hip, knee, ank) = (v(s * 0.12, 0.43, -3.86), v(s * 0.16, 0.5, -4.4), v(s * 0.17, -0.08, -4.62));
        b.limb(hip, knee, 0.075, &suit, g);
        b.limb(knee, ank, 0.058, &suit, g);
        let boot = b.b0(0.1, 0.09, 0.24, &black, s * 0.17, -0.12, -4.68, g);
        b.md.graph[boot].set_rotation(Euler::new(-0.35, 0.0, 0.0, Order::XYZ));
    }
    // ---- the hover marker
    let hov_m = b.md.add_material(Material {
        kind: MaterialKind::Line,
        color: Color::from_hex(0xffd040 as f64),
        depth_test: false,
        transparent: true,
        ..Material::default()
    });
    let hover = b.mesh(edges_geometry(&box_geometry(1.0, 1.0, 1.0), 1.0), &hov_m, g, "");
    {
        let part = b.md.scene.meshes.get_mut(&hover).unwrap();
        part.render_order = 9.0;
        part.eligible = false;
    }
    b.md.graph[hover].visible = false;
    b.md.graph[hover].matrix_auto_update = false;

    // ---- gauges (faces pre-rendered, dynamic parts drawn live)
    let glv_flap = [0.0, 0.075, 0.06];
    b.gauge("asi", 256.0, gl("AIRSPEED / MACH"), pp, &ring_m, 0);
    b.gauge("sweep", 256.0, gl("WING SWEEP"), pp, &ring_m, 0);
    b.gauge("gmeter", 256.0, gl("ACCELEROMETER"), pp, &ring_m, 0);
    b.gauge("flap", 192.0, glv_flap, vl, &ring_m, 1);
    b.gauge("alt", 256.0, gl("ALTIMETER"), pp, &ring_m, 0);
    b.gauge("vsi", 224.0, gl("VERTICAL VELOCITY"), pp, &ring_m, 0);
    b.gauge("adi", 224.0, gl("STANDBY ATTITUDE"), pp, &ring_m, 0);
    b.gauge("clock", 160.0, gl("CLOCK"), pp, &ring_m, 0);
    b.gauge("nozL", 192.0, gl("NOZZLE POSITION"), pp, &ring_m, 0);
    b.gauge("nozR", 192.0, gl("NOZZLE POSITION R"), pp, &ring_m, 0);
    for key in ["RPM", "TIT", "FUEL FLOW"] {
        let it = pilot_item(key);
        let k: &'static str = match key {
            "RPM" => "tapeRPM",
            "TIT" => "tapeTIT",
            _ => "tapeFUEL FLOW",
        };
        b.rect(k, it.w, it.h, 2400.0, it.x, it.y, pp);
    }
    b.gauge("hyd", 128.0, gl("HYDRAULIC PRESSURE"), pp, &ring_m, 0);
    b.gauge("lox", 128.0, gl("LIQUID OXYGEN"), pp, &ring_m, 0);
    b.gauge("cabin", 128.0, gl("CABIN PRESSURE ALTIMETER"), pp, &ring_m, 0);
    b.gauge("ralt", 224.0, gl("RADAR ALTIMETER"), pp, &ring_m, 0);
    b.gauge("bdhi", 256.0, gl("BDHI"), pp, &ring_m, 0);
    b.gauge("oil", 160.0, gl("OIL PRESSURE"), pp, &ring_m, 0);
    b.gauge("rwr", 192.0, [0.30, 0.235, 0.05], pp, &ring_m, 0);
    {
        let a = pilot_item("ANGLE OF ATTACK");
        b.rect("aoa", a.w, a.h, 2400.0, a.x, a.y, pp);
    }
    b.rect("gearInd", 0.08, 0.045, 2000.0, 0.0, -0.005, vl);
    {
        let f = pilot_item("FUEL QUANTITY");
        b.rect("fuel", f.w, f.h * 0.62, 2000.0, f.x, f.y - 0.02, pp);
    }
    // the RIO's instruments
    let rgl = |name: &str| {
        let it = rio_item(name);
        [it.x, it.y, it.w]
    };
    b.gauge("rasi", 192.0, rgl("AIRSPEED / MACH"), rp, &ring_m, 1);
    b.gauge("ralt2", 192.0, rgl("ALTIMETER"), rp, &ring_m, 1);
    b.gauge("radi", 192.0, rgl("STANDBY ATTITUDE"), rp, &ring_m, 1);
    b.gauge("rclk", 128.0, rgl("CLOCK"), rp, &ring_m, 1);
    b.gauge("rbdhi", 192.0, rgl("BDHI"), rp, &ring_m, 1);
    b.gauge("rrwr", 224.0, [ecs.x - ecm.x, ecs.y - ecm.y, ecs.w], vrr, &ring_m, 1);

    let B { md, canvases, hits, switches, gauges, rects, .. } = b;
    TomcatCockpit {
        model: md,
        canvases,
        hits,
        lamps,
        switches,
        pilot_fig,
        rio_fig,
        rio_head,
        pilot_person,
        canopy: canopy_g,
        stick,
        throttles,
        pedals,
        hover,
        gauges,
        rects,
        gear_handle: gear_h,
        gear_red: gear_red_m,
        hook_handle: hook_h,
        flap_handle: flap_h,
        emer_guard: eh_guard,
        emer_lever: eh_lever,
        sweep_switch,
        crank_switch,
        canopy_handle: can_h,
        pbrake_handle: pb_h,
        mode_buttons,
        panel: crate::tomcatupdate::PanelLive::default(),
    }
}
