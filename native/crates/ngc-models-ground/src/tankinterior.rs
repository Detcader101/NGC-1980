//! `game/js/units/armor/tankinterior.js`: the crew stations in 3D. The M60A3's driver's compartment (`tankInterior`:
//! periscope wall, glacis, seat, hull rack, instrument panel with gauges and lamps, T-bar, pedals, range selector,
//! parking brake), the gunner's station (`gunnerStation`, turret frame: breech, sights, power control handle,
//! handwheels, the M21 computer panel) and the commander's cupola drum (`commanderStation`); the M113A2's driver
//! (`driverStation`) and troop compartment (`troopCompartment` with eleven seated infantrymen), the ramp's inner face
//! and the cargo hatch's underside. `update` moves the controls and lights the lamps.
//!
//! Canvas faces (the gauges, the labels, the M21 panel) are named, with their size and recipe: the renderer draws
//! them; the needle angle of a gauge is [`GaugeDef::angle`].

use crate::canvas::Draw;
use crate::modelkit::CanvasTex;
use crate::rot;
use crate::tankmodel::bx;
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector3};
use ngc_geo::attribute::BufferAttribute;
use ngc_geo::extrude::shape_geometry;
use ngc_geo::path::{Path, Shape};
use ngc_geo::primitives::{
    CylinderParams, SphereParams, circle_geometry, cylinder_geometry_with, plane_geometry, sphere_geometry_with,
    torus_geometry,
};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

const TAU: f64 = PI * 2.0;

/// `M(c, k = 0.55)`: self-lit flat Lambert (emissive = the colour times k); a new material per call.
fn mm(md: &mut Model, c: u32, k: f64) -> String {
    md.add_material(Material {
        kind: MaterialKind::Lambert,
        color: Color::from_hex(c as f64),
        emissive: Color::from_hex(c as f64).multiply_scalar(k),
        flat_shading: true,
        ..Material::default()
    })
}

fn basic(md: &mut Model, color: Color, map: Option<&str>, transparent: bool) -> String {
    md.add_material(Material {
        kind: MaterialKind::Basic,
        color,
        map: map.map(str::to_string),
        transparent,
        ..Material::default()
    })
}

fn cyl(rt: f64, rb: f64, h: f64, seg: f64) -> BufferGeometry {
    cylinder_geometry_with(CylinderParams {
        radius_top: rt,
        radius_bottom: rb,
        height: h,
        radial_segments: seg,
        ..Default::default()
    })
}

fn set_yxz(md: &mut Model, o: ObjId, rx: f64, ry: f64) {
    md.graph[o].set_rotation(Euler::new(rx, ry, 0.0, Order::YXZ));
}

/// `rodGeo(a, b, w, h = w)` (tankmodel.js): a box between two points.
pub fn rod_geo(a: Vector3, b: Vector3, w: f64, h: f64) -> BufferGeometry {
    let d = b.sub(a);
    let mut g = bx(w, h, d.length(), 0.0, 0.0, 0.0);
    // (BoxGeometry(w, h, len) untranslated)
    g.apply_matrix4(&Matrix4::compose(
        a.add(b).multiply_scalar(0.5),
        Quaternion::from_unit_vectors(Vector3::new(0.0, 0.0, 1.0), d.normalize()),
        Vector3::new(1.0, 1.0, 1.0),
    ));
    g
}

/// A round gauge's face (`dial`'s options): range, sweep (degrees clockwise from 12), ticks, labels, bands, title.
#[derive(Clone, Debug, PartialEq)]
pub struct GaugeDef {
    pub v0: f64,
    pub v1: f64,
    pub a0: f64,
    pub a1: f64,
    pub major: f64,
    pub minor: f64,
    pub labels: Vec<(f64, &'static str)>,
    pub bands: Vec<(f64, f64, &'static str)>,
    pub title: &'static str,
    pub unit: Option<&'static str>,
}

impl GaugeDef {
    /// The needle angle for a value (`dial`'s `map`): degrees clockwise from 12, clamped a little past the ends.
    pub fn angle(&self, v: f64) -> f64 {
        let t = (v - self.v0) / (self.v1 - self.v0);
        self.a0 + m::min(1.03, m::max(-0.02, t)) * (self.a1 - self.a0)
    }
}

/// A built gauge: its face (a circle carrying `canvas`), the bezel, its definition.
#[derive(Clone, Debug)]
pub struct Gauge {
    pub face: ObjId,
    pub def: GaugeDef,
    pub canvas: CanvasTex,
    /// what the face was last drawn with (`None`: never drawn, a blank canvas)
    pub shown: Option<GaugeShown>,
}

/// A warning lamp: the lens and its material (`off`: the colour at a quarter, `on`: the colour).
#[derive(Clone, Debug)]
pub struct Lamp {
    pub mesh: ObjId,
    pub mat: String,
    pub on: Color,
    pub off: Color,
}

impl Lamp {
    pub fn set(&self, md: &mut Model, v: bool) {
        md.material_mut(&self.mat).unwrap().color = if v { self.on } else { self.off };
    }
}

struct Ctx {
    canvases: Vec<CanvasTex>,
    n: usize,
}

impl Ctx {
    /// `canvasTex(w, h)`
    fn canvas(&mut self, what: &str, w: u32, h: u32, draw: Draw) -> CanvasTex {
        self.n += 1;
        let t = CanvasTex {
            key: format!("tankinterior.{}:{what}", self.n),
            width: w,
            height: h,
            recipe: format!("tankinterior.js {what}"),
            draw,
        };
        self.canvases.push(t.clone());
        t
    }

    /// `gauge(parent, size, o, x, y, z, rx, ry)`
    fn gauge(&mut self, md: &mut Model, parent: ObjId, size: f64, o: GaugeDef, x: f64, y: f64, z: f64) -> Gauge {
        let t = self.canvas(&format!("gauge {}", o.title), 128, 128, Draw::Live);
        let mat = basic(md, Color::WHITE, Some(&t.key), false);
        let face = md.add_mesh(parent, "", circle_geometry(size / 2.0, 24.0, 0.0, TAU), &mat);
        md.graph[face].position = Vector3::new(x, y, z);
        set_yxz(md, face, 0.0, 0.0);
        let mut bz = cyl(size / 2.0 + 0.008, size / 2.0 + 0.008, 0.02, 20.0);
        bz.rotate_x(PI / 2.0);
        bz.translate(0.0, 0.0, -0.011);
        let bm = mm(md, 0x202120, 0.2);
        md.add_mesh(face, "", bz, &bm);
        Gauge { face, def: o, canvas: t, shown: None }
    }

    /// `label(parent, text, w, h, x, y, z, rx, ry, col, bg, px)`
    #[allow(clippy::too_many_arguments)]
    fn label(
        &mut self,
        md: &mut Model,
        parent: ObjId,
        text: &str,
        w: f64,
        h: f64,
        at: [f64; 3],
        rx: f64,
        ry: f64,
        col: &str,
        bg: Option<&str>,
        px: u32,
    ) -> ObjId {
        let t = self.canvas(
            &format!("label {text:?} {col} on {} {px}px", bg.unwrap_or("transparent")),
            256,
            m::round(256.0 * h / w) as u32,
            Draw::Label { text: text.into(), col: col.into(), bg: bg.map(str::to_string), px: px as f64 },
        );
        let mat = basic(md, Color::WHITE, Some(&t.key), bg.is_none());
        let o = md.add_mesh(parent, "", plane_geometry(w, h, 1.0, 1.0), &mat);
        md.graph[o].position = Vector3::new(at[0], at[1], at[2]);
        set_yxz(md, o, rx, ry);
        o
    }
}

/// `lamp(parent, col, x, y, z, rx, ry, r)`
fn lamp(md: &mut Model, parent: ObjId, col: u32, x: f64, y: f64, z: f64) -> Lamp {
    let on = Color::from_hex(col as f64);
    let off = on.multiply_scalar(0.25);
    let mat = basic(md, off, None, false);
    let mut g = cyl(0.012, 0.012, 0.012, 10.0);
    g.rotate_x(PI / 2.0);
    let o = md.add_mesh(parent, "", g, &mat);
    md.graph[o].position = Vector3::new(x, y, z);
    set_yxz(md, o, 0.0, 0.0);
    Lamp { mesh: o, mat, on, off }
}

/// `plateWithHoles(w, h, holes, mat)`: a plate (ShapeGeometry) with rectangular windows [cx, cy, hw, hh].
fn plate_with_holes(md: &mut Model, parent: ObjId, w: f64, h: f64, holes: &[[f64; 4]], mat: &str) -> ObjId {
    let mut s = Shape::new();
    s.move_to(-w / 2.0, -h / 2.0);
    s.line_to(w / 2.0, -h / 2.0);
    s.line_to(w / 2.0, h / 2.0);
    s.line_to(-w / 2.0, h / 2.0);
    s.line_to(-w / 2.0, -h / 2.0);
    for &[cx, cy, hw, hh] in holes {
        let mut p = Path::new();
        p.move_to(cx - hw, cy - hh);
        p.line_to(cx - hw, cy + hh);
        p.line_to(cx + hw, cy + hh);
        p.line_to(cx + hw, cy - hh);
        p.line_to(cx - hw, cy - hh);
        s.holes.push(p);
    }
    md.add_mesh(parent, "", shape_geometry(&s, 12), mat)
}

/// `windowFrame(parent, cx, cy, hw, hh, d, mat, plane)`: four bars round a window.
fn window_frame(md: &mut Model, plane: ObjId, cx: f64, cy: f64, hw: f64, hh: f64, d: f64, mat: &str) {
    for g in [
        bx(hw * 2.0 + 0.03, 0.015, d, cx, cy + hh + 0.007, -d / 2.0),
        bx(hw * 2.0 + 0.03, 0.015, d, cx, cy - hh - 0.007, -d / 2.0),
        bx(0.015, hh * 2.0, d, cx - hw - 0.007, cy, -d / 2.0),
        bx(0.015, hh * 2.0, d, cx + hw + 0.007, cy, -d / 2.0),
    ] {
        md.add_mesh(plane, "", g, mat);
    }
}

fn gd(
    v0: f64,
    v1: f64,
    a0: f64,
    a1: f64,
    major: f64,
    minor: f64,
    labels: &[(f64, &'static str)],
    title: &'static str,
    unit: Option<&'static str>,
    bands: &[(f64, f64, &'static str)],
) -> GaugeDef {
    GaugeDef { v0, v1, a0, a1, major, minor, labels: labels.to_vec(), bands: bands.to_vec(), title, unit }
}

/// The non-indexed soup a `quad` list makes, with computed normals.
fn soup(pos: &[f64]) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    g.compute_vertex_normals();
    g
}

/// What `buildTankInterior` returns: the driver's compartment under `group` (the model's root), the gunner's station
/// and the commander's drum as their own roots in the same graph (armorcraft.js puts them in the turret and the
/// cupola), the moving parts and the lamps.
#[derive(Clone, Debug)]
pub struct TankInterior {
    pub model: Model,
    pub driver: ObjId,
    pub gunner: ObjId,
    pub commander: ObjId,
    pub panel: ObjId,
    pub gauges: Vec<Gauge>,
    /// oil, gen, park, master, hot
    pub lamps: Vec<Lamp>,
    pub tbar: ObjId,
    pub accel: ObjId,
    pub brake: ObjId,
    pub lever: ObjId,
    pub park: ObjId,
    pub pch: ObjId,
    pub breech: ObjId,
    pub round_base: ObjId,
    /// the M21 computer panel's face (canvas `cp`)
    pub cp_face: ObjId,
    pub cp: CanvasTex,
    pub canvases: Vec<CanvasTex>,
    pub odo: f64,
    /// the round-robin counter (`k`: two gauges a frame)
    pub k: usize,
    /// what the M21 panel was last drawn from (`None`: never drawn)
    pub cp_in: Option<TankInteriorIn>,
}

/// What the M60A3 interior's `update(V, IN, dt)` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TankInteriorIn {
    pub steer: f64,
    pub throttle: f64,
    pub brake: f64,
    /// `fm.range`: 'R' | 'N' | 'L' | 'H' (anything else: 0)
    pub range: char,
    pub park: bool,
    pub trav: f64,
    pub elev: f64,
    pub recoil: f64,
    /// `V.gun.state === 'ready'`
    pub ready: bool,
    pub oil_p: f64,
    pub master: bool,
    /// the generator charging (`gen`: a reserved word in Rust 2024)
    pub generator: bool,
    pub temp: f64,
    /// `fm.out.fwd` (m/s) for the odometer
    pub fwd: f64,
    // ---- the gauges (two a frame) and the M21 panel:
    /// `fm.eng.w` (rad/s)
    pub w: f64,
    /// `fm.eng.running`
    pub running: bool,
    /// `fm.eng.fuel` (l) and `fm.P.FUEL_L`
    pub fuel: f64,
    pub fuel_l: f64,
    /// `V.elec.volts`
    pub volts: f64,
    /// `V.laser.range` (`None`: null)
    pub laser_range: Option<f64>,
    /// `V.fc.battlesight`
    pub battlesight: bool,
    /// `V.gun.round || V.next`: 'M735' | 'M456' | 'M393' (anything else lights none)
    pub sel: &'static str,
    /// `V.fc.solved`, `V.laser.ready`
    pub solved: bool,
    pub laser_ready: bool,
    /// `V.stab`, `V.hydP`, `V.ttsCool`
    pub stab: bool,
    pub hyd_p: f64,
    pub tts_cool: f64,
}

/// `buildTankInterior()`
pub fn build_tank_interior() -> TankInterior {
    let mut md = Model::new();
    let mut cx = Ctx { canvases: Vec::new(), n: 0 };
    let white = mm(&mut md, 0xd9d6c8, 0.5);
    let grey = mm(&mut md, 0x6c6e66, 0.45);
    let dark = mm(&mut md, 0x2c2d2a, 0.35);
    let olive = mm(&mut md, 0x4c5236, 0.45);
    let black = mm(&mut md, 0x141414, 0.2);
    let red = mm(&mut md, 0xa01c12, 0.4);
    let brass = mm(&mut md, 0x9c7a3a, 0.45);
    let seat_m = mm(&mut md, 0x3b3e30, 0.4);
    let metal = mm(&mut md, 0x8a8c86, 0.4);
    let peri_m = mm(&mut md, 0x5a5f48, 0.45);
    let g = md.root;
    md.graph[g].name = "tankInterior".into();
    md.graph[g].visible = false;
    // ---- driver's compartment
    let d = md.add_group(g, "driverStation");
    let (fl, rf, zw, zb, xw) = (0.56, 1.80, -2.30, -1.35, 0.8);
    let (win_y, win_h, win_w) = (1.635, 0.05, 0.08);
    let pw = plate_with_holes(
        &mut md,
        d,
        1.6,
        0.36,
        &[[-0.27, win_y - 1.62, win_w, win_h], [0.0, win_y - 1.62, win_w, win_h], [0.27, win_y - 1.62, win_w, win_h]],
        &white,
    );
    md.graph[pw].position = Vector3::new(0.0, 1.62, zw);
    for x in [-0.27, 0.0, 0.27] {
        let fr = md.add_group(d, "");
        md.graph[fr].position = Vector3::new(x, win_y, zw + 0.001);
        window_frame(&mut md, fr, 0.0, 0.0, win_w, win_h, 0.06, &black);
        md.add_mesh(d, "", bx(0.19, 0.028, 0.06, x, win_y + 0.066, zw + 0.03), &peri_m);
        md.add_mesh(d, "", bx(0.19, 0.022, 0.06, x, win_y - 0.063, zw + 0.03), &peri_m);
        md.add_mesh(d, "", bx(0.15, 0.022, 0.035, x, win_y + 0.093, zw + 0.065), &black);
    }
    md.add_mesh(d, "", rod_geo(Vector3::new(0.0, 1.44, zw), Vector3::new(0.0, 0.62, -3.1), 1.6, 0.04), &white);
    md.add_mesh(d, "", bx(1.6, 0.04, 1.0, 0.0, rf, (zw + zb) / 2.0), &white);
    md.add_mesh(d, "", bx(1.6, 0.04, 1.6, 0.0, fl, -2.1), &olive);
    md.add_mesh(d, "", bx(0.04, rf - fl, 1.8, -xw, (rf + fl) / 2.0, -2.2), &white);
    md.add_mesh(d, "", bx(0.04, rf - fl, 1.8, xw, (rf + fl) / 2.0, -2.2), &white);
    md.add_mesh(d, "", bx(1.6, rf - fl, 0.04, 0.0, (rf + fl) / 2.0, zb), &grey);
    let hid = md.add_mesh(d, "", bx(1.6, 0.36, 0.04, 0.0, 1.62, zw - 0.0), &white);
    md.graph[hid].visible = false;
    {
        let mut t = torus_geometry(0.3, 0.025, 6.0, 20.0, TAU);
        t.rotate_x(PI / 2.0);
        t.translate(0.0, rf - 0.03, -2.0);
        md.add_mesh(d, "", t, &metal);
    }
    md.add_mesh(d, "", bx(0.22, 0.03, 0.04, 0.12, rf - 0.06, -1.86), &red);
    md.add_mesh(d, "", bx(0.48, 0.09, 0.46, 0.0, 1.0, -1.72), &seat_m);
    md.add_mesh(d, "", bx(0.48, 0.5, 0.08, 0.0, 1.28, -1.48), &seat_m);
    md.add_mesh(d, "", bx(0.08, 0.42, 0.08, 0.0, 0.78, -1.72), &metal);
    for r in 0..4 {
        for k in 0..4 {
            let kf = k as f64;
            let mut c = cyl(0.06, 0.06, 0.02, 12.0);
            c.rotate_x(PI / 2.0);
            c.translate(0.48 + kf * 0.0, 0.75 + r as f64 * 0.14, -1.95 - kf * 0.0 + (kf - 1.5) * 0.14);
            md.add_mesh(d, "", c, &brass);
        }
    }
    md.add_mesh(d, "", bx(0.06, 0.62, 0.6, 0.42, 0.95, -1.95), &grey);
    md.add_mesh(d, "", bx(0.36, 0.62, 0.62, 0.62, 0.95, -1.96), &dark);
    // instrument panel
    let ip = md.add_group(d, "");
    md.graph[ip].position = Vector3::new(-0.5, 1.33, -2.12);
    set_yxz(&mut md, ip, -0.35, 0.62);
    md.add_mesh(ip, "", bx(0.5, 0.36, 0.03, 0.0, 0.0, -0.016), &dark);
    let num = |v: &[(f64, &'static str)]| v.to_vec();
    let gauges = vec![
        cx.gauge(
            &mut md,
            ip,
            0.105,
            gd(
                0.0,
                50.0,
                -135.0,
                135.0,
                10.0,
                5.0,
                &num(&[(0.0, "0"), (10.0, "10"), (20.0, "20"), (30.0, "30"), (40.0, "40"), (50.0, "50")]),
                "SPEED",
                Some("MPH"),
                &[(30.0, 50.0, "#c8a020")],
            ),
            -0.12,
            0.07,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.105,
            gd(
                0.0,
                30.0,
                -135.0,
                135.0,
                5.0,
                1.0,
                &[(0.0, "0"), (5.0, "5"), (10.0, "10"), (15.0, "15"), (20.0, "20"), (25.0, "25"), (30.0, "30")],
                "RPM x100",
                None,
                &[(24.0, 30.0, "#c02818")],
            ),
            0.06,
            0.07,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.07,
            gd(
                0.0,
                100.0,
                -120.0,
                120.0,
                20.0,
                10.0,
                &[(0.0, "0"), (50.0, "50"), (100.0, "100")],
                "OIL PSI",
                None,
                &[(0.0, 15.0, "#c02818")],
            ),
            -0.17,
            -0.09,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.07,
            gd(
                100.0,
                350.0,
                -120.0,
                120.0,
                50.0,
                25.0,
                &[(100.0, "100"), (200.0, "200"), (300.0, "300")],
                "OIL TEMP",
                None,
                &[(290.0, 350.0, "#c02818")],
            ),
            -0.07,
            -0.09,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.07,
            gd(0.0, 1.0, -90.0, 90.0, 0.25, 0.125, &[(0.0, "E"), (0.5, "1/2"), (1.0, "F")], "FUEL", None, &[]),
            0.03,
            -0.09,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.07,
            gd(
                16.0,
                32.0,
                -90.0,
                90.0,
                4.0,
                2.0,
                &[(16.0, "16"), (24.0, "24"), (32.0, "32")],
                "VOLTS",
                None,
                &[(16.0, 22.0, "#c02818"), (22.0, 26.0, "#c8a020"), (26.0, 30.0, "#2a9a3a")],
            ),
            0.13,
            -0.09,
            0.002,
        ),
    ];
    let lamps = vec![
        lamp(&mut md, ip, 0xff3020, -0.2, 0.15, 0.004),
        lamp(&mut md, ip, 0xffa020, -0.15, 0.15, 0.004),
        lamp(&mut md, ip, 0xff3020, -0.1, 0.15, 0.004),
        lamp(&mut md, ip, 0x30ff40, 0.18, 0.15, 0.004),
        lamp(&mut md, ip, 0xff3020, -0.05, 0.15, 0.004),
    ];
    for (t, x) in [("OIL", -0.2), ("GEN", -0.15), ("PARK", -0.1), ("TEMP", -0.05), ("MASTER", 0.18)] {
        cx.label(&mut md, ip, t, 0.06, 0.016, [x, 0.128, 0.003], 0.0, 0.0, "#d8d6c8", None, 60);
    }
    for x in [-0.6, -0.68] {
        md.add_mesh(d, "", bx(0.05, 0.07, 0.03, x, 1.2, -1.7), &red);
    }
    cx.label(&mut md, d, "FIRE", 0.1, 0.03, [-0.64, 1.27, -1.69], 0.0, 0.0, "#f0e8d0", Some("#a01c12"), 30);
    {
        let mut c = cyl(0.03, 0.035, 0.6, 8.0);
        c.rotate_x(0.55);
        c.translate(0.0, 1.0, -2.28);
        md.add_mesh(d, "", c, &metal);
    }
    let tbar = md.add_group(d, "");
    md.graph[tbar].position = Vector3::new(0.0, 1.25, -2.12);
    md.add_mesh(tbar, "", bx(0.56, 0.035, 0.035, 0.0, 0.0, 0.0), &dark);
    for s in [-1.0, 1.0] {
        md.add_mesh(tbar, "", bx(0.05, 0.12, 0.05, s * 0.28, 0.0, 0.0), &black);
    }
    let accel = md.add_group(d, "");
    md.graph[accel].position = Vector3::new(0.16, 0.66, -2.45);
    md.add_mesh(accel, "", bx(0.09, 0.02, 0.2, 0.0, 0.0, -0.08), &metal);
    let brake = md.add_group(d, "");
    md.graph[brake].position = Vector3::new(-0.16, 0.68, -2.45);
    md.add_mesh(brake, "", bx(0.13, 0.025, 0.12, 0.0, 0.0, -0.06), &metal);
    let qd = md.add_group(d, "");
    md.graph[qd].position = Vector3::new(0.32, 1.08, -2.0);
    rot(&mut md, qd, |e| e.x = -0.4);
    md.add_mesh(qd, "", bx(0.08, 0.02, 0.2, 0.0, 0.0, 0.0), &dark);
    cx.label(&mut md, qd, "R  N  L  H", 0.18, 0.03, [0.0, 0.012, 0.0], -PI / 2.0, PI / 2.0, "#e8e4d0", None, 34);
    let lever = md.add_group(d, "");
    md.graph[lever].position = Vector3::new(0.32, 1.08, -2.0);
    {
        let mut c = cyl(0.008, 0.01, 0.16, 6.0);
        c.translate(0.0, 0.08, 0.0);
        md.add_mesh(lever, "", c, &metal);
        let mut s = sphere_geometry_with(SphereParams {
            radius: 0.022,
            width_segments: 8.0,
            height_segments: 6.0,
            ..Default::default()
        });
        s.translate(0.0, 0.17, 0.0);
        md.add_mesh(lever, "", s, &black);
    }
    let park = md.add_group(d, "");
    md.graph[park].position = Vector3::new(-0.45, 0.85, -1.85);
    md.add_mesh(park, "", bx(0.03, 0.3, 0.03, 0.0, 0.15, 0.0), &metal);
    md.add_mesh(park, "", bx(0.08, 0.03, 0.03, 0.0, 0.3, 0.0), &red);
    // ---- gunner's station (turret frame; its own root)
    let gu = md.graph.create();
    md.graph[gu].name = "gunnerStation".into();
    md.graph[gu].visible = false;
    md.add_mesh(gu, "", bx(2.4, 0.04, 3.4, 0.0, 0.97, 0.3), &white);
    md.add_mesh(gu, "", bx(0.04, 1.6, 3.2, 1.2, 0.2, 0.4), &white);
    md.add_mesh(gu, "", bx(0.04, 1.6, 3.2, -1.2, 0.2, 0.4), &white);
    let fw = md.add_mesh(gu, "", bx(1.3, 1.6, 0.04, 0.6, 0.2, -1.22), &white);
    rot(&mut md, fw, |e| e.y = -0.35);
    let fw = md.add_mesh(gu, "", bx(1.3, 1.6, 0.04, -0.6, 0.2, -1.22), &white);
    rot(&mut md, fw, |e| e.y = 0.35);
    md.add_mesh(gu, "", bx(0.9, 1.6, 0.04, 0.0, 0.2, -1.0), &grey);
    md.add_mesh(gu, "", bx(2.4, 1.6, 0.04, 0.0, 0.2, 1.98), &white);
    md.add_mesh(gu, "", bx(2.4, 0.04, 2.0, 0.0, -0.62, -0.3), &olive);
    md.add_mesh(gu, "", bx(2.4, 0.04, 0.9, 0.0, 0.3, 1.55), &grey);
    md.add_mesh(gu, "", bx(1.6, 0.4, 0.42, 0.0, 0.55, 1.73), &dark);
    md.add_mesh(gu, "", bx(0.8, 0.22, 0.25, 0.1, 0.86, 1.8), &olive);
    cx.label(&mut md, gu, "AN/VRC-12", 0.3, 0.05, [0.1, 0.86, 1.67], 0.0, PI, "#d8d6c8", None, 40);
    md.add_mesh(gu, "", bx(0.36, 0.06, 0.36, -0.65, -0.15, 0.1), &seat_m);
    let breech = md.add_group(gu, "");
    md.graph[breech].position = Vector3::new(0.0, 0.38, -0.25);
    md.add_mesh(breech, "", bx(0.44, 0.44, 0.52, 0.0, 0.0, 0.0), &metal);
    md.add_mesh(breech, "", bx(0.46, 0.14, 0.2, 0.0, 0.22, 0.12), &dark);
    md.add_mesh(breech, "", bx(0.08, 0.3, 0.08, -0.26, 0.0, 0.1), &dark);
    {
        let mut c = cyl(0.06, 0.06, 0.02, 14.0);
        c.rotate_x(PI / 2.0);
        c.translate(0.0, 0.0, 0.27);
        md.add_mesh(breech, "", c, &black);
    }
    let round_base = {
        let mut c = cyl(0.058, 0.058, 0.01, 14.0);
        c.rotate_x(PI / 2.0);
        c.translate(0.0, 0.0, 0.281);
        md.add_mesh(breech, "", c, &brass)
    };
    md.add_mesh(gu, "", bx(0.05, 0.5, 0.9, 0.3, 0.3, 0.15), &metal);
    md.add_mesh(gu, "", bx(0.1, 0.12, 0.6, 0.38, 0.4, -0.78), &dark);
    md.add_mesh(gu, "", bx(0.16, 0.16, 0.24, 0.42, 0.32, -0.45), &olive);
    let gz = 0.32;
    md.add_mesh(gu, "", bx(0.3, 0.26, 0.36, 0.55, 0.78, -0.95 + gz), &dark);
    let rotx = |mut c: BufferGeometry, x: f64, y: f64, z: f64| {
        c.rotate_x(PI / 2.0);
        c.translate(x, y, z);
        c
    };
    md.add_mesh(gu, "", rotx(cyl(0.05, 0.06, 0.12, 12.0), 0.52, 0.58, -0.8 + gz), &black);
    md.add_mesh(gu, "", rotx(cyl(0.035, 0.035, 0.6, 10.0), 0.28, 0.5, -0.95), &dark);
    md.add_mesh(gu, "", rotx(cyl(0.03, 0.04, 0.08, 10.0), 0.28, 0.5, -0.62), &black);
    md.add_mesh(gu, "", bx(0.14, 0.24, 0.12, 0.52, 0.7, -0.85 + gz), &dark);
    {
        let mut c = cyl(0.035, 0.05, 0.4, 8.0);
        c.translate(0.52, 0.0, -0.68 + gz);
        md.add_mesh(gu, "", c, &metal);
    }
    let pch = md.add_group(gu, "");
    md.graph[pch].position = Vector3::new(0.52, 0.22, -0.66 + gz);
    md.add_mesh(pch, "", bx(0.34, 0.05, 0.06, 0.0, 0.0, 0.0), &dark);
    for s in [-1.0, 1.0] {
        md.add_mesh(pch, "", bx(0.05, 0.15, 0.06, s * 0.17, 0.06, 0.0), &black);
        md.add_mesh(pch, "", bx(0.02, 0.04, 0.03, s * 0.17, 0.06, -0.045), &red);
    }
    {
        let mut t = torus_geometry(0.1, 0.012, 6.0, 16.0, TAU);
        t.rotate_x(PI / 2.0);
        t.translate(0.9, -0.15, -0.6 + gz);
        md.add_mesh(gu, "", t, &metal);
        let mut t = torus_geometry(0.09, 0.012, 6.0, 16.0, TAU);
        t.rotate_y(PI / 2.0);
        t.translate(0.27, 0.0, -0.55 + gz);
        md.add_mesh(gu, "", t, &metal);
    }
    let cpg = md.add_group(gu, "");
    md.graph[cpg].position = Vector3::new(1.12, 0.48, -0.55 + gz);
    rot(&mut md, cpg, |e| e.y = -PI / 2.0 + 0.25);
    md.add_mesh(cpg, "", bx(0.42, 0.3, 0.04, 0.0, 0.0, -0.02), &dark);
    let cp = cx.canvas(
        "M21 computer panel: range readout, SABOT / HEAT / HEP, COMP / LASER / READY / STAB / TTS lamps",
        256,
        184,
        Draw::Live,
    );
    let cpm = basic(&mut md, Color::WHITE, Some(&cp.key), false);
    let cp_face = md.add_mesh(cpg, "", plane_geometry(0.4, 0.288, 1.0, 1.0), &cpm);
    md.graph[cp_face].position.z = 0.001;
    md.add_mesh(gu, "", bx(0.36, 0.06, 0.36, 0.55, -0.2, -0.3 + gz), &seat_m);
    md.add_mesh(gu, "", bx(0.36, 0.36, 0.06, 0.55, 0.0, -0.1 + gz), &seat_m);
    // ---- commander's cupola drum (its own root)
    let cu = md.graph.create();
    md.graph[cu].name = "commanderStation".into();
    md.graph[cu].visible = false;
    {
        let (r, y0, y1, wy0, wy1, half) = (0.44, -0.35, 0.42, 0.13, 0.21, 0.13);
        let mut pos: Vec<f64> = Vec::new();
        let mut quad = |a0: f64, a1: f64, ya: f64, yb: f64| {
            let p = |a: f64, y: f64| [m::sin(a) * r, y, -m::cos(a) * r];
            let (a, b, c, d2) = (p(a0, ya), p(a1, ya), p(a1, yb), p(a0, yb));
            for q in [a, c, b, a, d2, c] {
                pos.extend(q);
            }
        };
        let mut frames = Vec::new();
        for k in 0..8 {
            let a = k as f64 / 8.0 * TAU + PI / 8.0;
            let (n0, n1) = (a + half, a + TAU / 8.0 - half);
            quad(a - half, a + half, y0, wy0);
            quad(a - half, a + half, wy1, y1);
            for s in 0..3 {
                quad(n0 + (n1 - n0) * s as f64 / 3.0, n0 + (n1 - n0) * (s + 1) as f64 / 3.0, y0, y1);
            }
            frames.push(a);
        }
        for a in frames {
            // (the JS adds each frame inside the loop, before the drum mesh: the order of CU's children is kept)
            let mut fg = bx(0.001, 0.001, 0.001, 0.0, 0.0, 0.0);
            fg.kind = "BufferGeometry";
            let fr = md.add_mesh(cu, "", fg, &black);
            md.graph[fr].position = Vector3::new(m::sin(a) * (r - 0.02), (wy0 + wy1) / 2.0, -m::cos(a) * (r - 0.02));
            rot(&mut md, fr, |e| e.y = -a);
            for b in [
                bx(0.17, 0.02, 0.07, 0.0, 0.05, 0.0),
                bx(0.17, 0.02, 0.07, 0.0, -0.05, 0.0),
                bx(0.02, 0.1, 0.07, 0.085, 0.0, 0.0),
                bx(0.02, 0.1, 0.07, -0.085, 0.0, 0.0),
            ] {
                md.add_mesh(fr, "", b, &black);
            }
        }
        let drum_m = md.add_material(Material {
            kind: MaterialKind::Lambert,
            color: Color::from_hex(0xd9d6c8 as f64),
            emissive: Color::from_hex(0x6c6b64 as f64),
            side: Side::Double,
            flat_shading: true,
            ..Material::default()
        });
        md.add_mesh(cu, "", soup(&pos), &drum_m);
        let mut c = circle_geometry(r, 24.0, 0.0, TAU);
        c.rotate_x(PI / 2.0);
        c.translate(0.0, y1, 0.0);
        md.add_mesh(cu, "", c, &white);
        let mut c = circle_geometry(r, 24.0, 0.0, TAU);
        c.rotate_x(-PI / 2.0);
        c.translate(0.0, y0, 0.0);
        md.add_mesh(cu, "", c, &dark);
        md.add_mesh(cu, "", bx(0.14, 0.11, 0.18, -0.34, 0.3, 0.06), &olive);
        md.add_mesh(cu, "", bx(0.1, 0.08, 0.08, 0.22, 0.31, -0.33), &dark);
        md.add_mesh(cu, "", bx(0.04, 0.04, 0.1, 0.3, 0.08, -0.24), &red);
    }
    TankInterior {
        model: md,
        driver: d,
        gunner: gu,
        commander: cu,
        panel: ip,
        gauges,
        lamps,
        tbar,
        accel,
        brake,
        lever,
        park,
        pch,
        breech,
        round_base,
        cp_face,
        cp,
        canvases: cx.canvases,
        odo: 0.0,
        k: 0,
        cp_in: None,
    }
}

impl TankInterior {
    /// `update(V, IN, dt)`: the odometer, the lamps, the T-bar, pedals, range lever, parking brake, the power control
    /// handle, the breech's recoil and the round in the chamber. (The gauge faces, two a frame, and the M21 panel are
    /// the renderer's: [`GaugeDef::angle`] gives the needles.)
    pub fn update(&mut self, i: &TankInteriorIn, dt: f64) -> Vec<String> {
        let mut redrawn = Vec::new();
        self.odo += i.fwd.abs() * dt / 1609.34;
        let odo = 1824.0 + self.odo;
        // draw two gauges per frame (round-robin)
        for _ in 0..2 {
            let gi = self.k % self.gauges.len();
            self.k += 1;
            let e = i.w * 9.549;
            let (value, flag) = match gi {
                0 => (i.fwd.abs() * 2.237, false),
                1 => (i.w * 9.549 / 100.0, false),
                2 => (if i.running { 30.0 + 45.0 * m::min(1.0, e / 2400.0) } else { 0.0 }, false),
                3 => (140.0 + (i.temp - 30.0) * 2.4, false),
                4 => (i.fuel / i.fuel_l, !i.master),
                _ => (i.volts, false),
            };
            let g = &mut self.gauges[gi];
            g.shown = Some(GaugeShown { value, flag, odo: if gi == 0 { Some(odo) } else { None } });
            redrawn.push(g.canvas.key.clone());
        }
        let md = &mut self.model;
        let l = &self.lamps;
        l[0].set(md, i.oil_p < 0.3 && i.master);
        l[1].set(md, !i.generator && i.master);
        l[2].set(md, i.park);
        l[3].set(md, i.master);
        l[4].set(md, i.temp > 110.0);
        rot(md, self.tbar, |e| e.z = -i.steer * 0.45);
        rot(md, self.accel, |e| e.x = i.throttle * 0.35);
        rot(md, self.brake, |e| e.x = i.brake * 0.4);
        let lv = match i.range {
            'R' => -0.45,
            'N' => -0.15,
            'L' => 0.15,
            'H' => 0.45,
            _ => 0.0,
        };
        rot(md, self.lever, |e| e.x = lv);
        rot(md, self.park, |e| e.x = if i.park { -0.5 } else { 0.0 });
        rot(md, self.pch, |e| e.y = -i.trav * 0.35);
        rot(md, self.pch, |e| e.x = -i.elev * 0.3);
        md.graph[self.breech].position.z = -0.25 + i.recoil;
        md.graph[self.round_base].visible = i.ready;
        // the computer panel (every third frame, while the gunner's station shows)
        if md.graph[self.gunner].visible && self.k.is_multiple_of(3) {
            self.cp_in = Some(*i);
            redrawn.push(self.cp.key.clone());
        }
        redrawn
    }
}

// ------------------------------------------------------------------------------------------------ shared

/// A window in a drum wall: its angle, half-width (rad) and its sill and head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrumWindow {
    pub a: f64,
    pub half: f64,
    pub y0: f64,
    pub y1: f64,
}

/// `drumWall(cx, cz, R, y0, y1, aStart, aEnd, windows, mat, frameMat)`: an inward-facing drum round a vertical axis
/// with window gaps, a frame of four bars round each; the wall's material a double-sided copy of `mat`. Added to
/// `parent` (the call site adds it at once).
#[allow(clippy::too_many_arguments)]
fn drum_wall(
    md: &mut Model,
    parent: ObjId,
    c: [f64; 2],
    r: f64,
    y0: f64,
    y1: f64,
    a_start: f64,
    a_end: f64,
    windows: &[DrumWindow],
    mat: &str,
    frame_mat: &str,
) -> ObjId {
    let g = md.add_group(parent, "");
    let p = |a: f64, y: f64| [c[0] + m::sin(a) * r, y, c[1] - m::cos(a) * r];
    let mut pos: Vec<f64> = Vec::new();
    let quad = |pos: &mut Vec<f64>, a0: f64, a1: f64, ya: f64, yb: f64| {
        let (a, b, cc, d) = (p(a0, ya), p(a1, ya), p(a1, yb), p(a0, yb));
        for q in [a, cc, b, a, d, cc] {
            pos.extend(q);
        }
    };
    let span = |pos: &mut Vec<f64>, a0: f64, a1: f64| {
        let n = m::max(1.0, ((a1 - a0) / 0.2).ceil()) as usize;
        for i in 0..n {
            quad(pos, a0 + (a1 - a0) * i as f64 / n as f64, a0 + (a1 - a0) * (i + 1) as f64 / n as f64, y0, y1);
        }
    };
    let mut cuts = windows.to_vec();
    cuts.sort_by(|u, v| u.a.partial_cmp(&v.a).unwrap());
    let mut a = a_start;
    for w in &cuts {
        if w.a - w.half > a {
            span(&mut pos, a, w.a - w.half);
        }
        quad(&mut pos, w.a - w.half, w.a + w.half, y0, w.y0);
        quad(&mut pos, w.a - w.half, w.a + w.half, w.y1, y1);
        let fr = md.add_group(g, "");
        let cc = p(w.a, (w.y0 + w.y1) / 2.0);
        md.graph[fr].position = Vector3::new(cc[0], cc[1], cc[2]);
        rot(md, fr, |e| e.y = -w.a);
        let (hw, hh) = (m::sin(w.half) * r, (w.y1 - w.y0) / 2.0);
        for b in [
            bx(hw * 2.0 + 0.03, 0.02, 0.07, 0.0, hh + 0.01, -0.03),
            bx(hw * 2.0 + 0.03, 0.02, 0.07, 0.0, -hh - 0.01, -0.03),
            bx(0.02, hh * 2.0, 0.07, hw + 0.01, 0.0, -0.03),
            bx(0.02, hh * 2.0, 0.07, -hw - 0.01, 0.0, -0.03),
        ] {
            md.add_mesh(fr, "", b, frame_mat);
        }
        a = w.a + w.half;
    }
    if a_end > a {
        span(&mut pos, a, a_end);
    }
    let mut mmat = md.material(mat).unwrap().clone();
    mmat.key = String::new();
    mmat.side = Side::Double;
    let k = md.add_material(mmat);
    md.add_mesh(g, "", soup(&pos), &k);
    g
}

/// `soldierGeo(seed)`: a seated 1980 infantryman (OG-107, M1 helmet, LBE, M16A1 between the knees), vertex-coloured,
/// facing +z, seat at y = 0.
pub fn soldier_geo(seed: usize) -> BufferGeometry {
    let mut parts: Vec<(Vec<f32>, Vec<f32>)> = Vec::new();
    let mut col = |g: BufferGeometry, c: u32| {
        let g = if g.index.is_some() { g.to_non_indexed() } else { g };
        let n = g.position().count();
        let cc = Color::from_hex(c as f64);
        let mut a = vec![0f32; n * 3];
        for i in 0..n {
            a[i * 3] = cc.r as f32;
            a[i * 3 + 1] = cc.g as f32;
            a[i * 3 + 2] = cc.b as f32;
        }
        parts.push((g.position().f32s().to_vec(), a));
    };
    let (og, og_d, helm, boot, web) = (0x5b5f40, 0x4c5034, 0x4a5032, 0x161412, 0x5a5838);
    let skin = [0xc89a78, 0x8a5a3c, 0xd8b090, 0x6a4430][seed % 4];
    col(bx(0.36, 0.5, 0.22, 0.0, 0.42, -0.04), og);
    col(bx(0.38, 0.1, 0.24, 0.0, 0.22, -0.04), web);
    col(bx(0.12, 0.42, 0.06, -0.12, 0.42, 0.08), web);
    col(bx(0.12, 0.42, 0.06, 0.12, 0.42, 0.08), web);
    {
        let mut s = sphere_geometry_with(SphereParams {
            radius: 0.1,
            width_segments: 8.0,
            height_segments: 6.0,
            ..Default::default()
        });
        s.translate(0.0, 0.79, 0.0);
        col(s, skin);
        let mut h = sphere_geometry_with(SphereParams {
            radius: 0.135,
            width_segments: 10.0,
            height_segments: 5.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: 0.0,
            theta_length: PI / 2.0,
        });
        h.scale(1.0, 0.85, 1.05);
        h.translate(0.0, 0.81, -0.01);
        col(h, helm);
    }
    for s in [-1.0, 1.0] {
        col(bx(0.14, 0.13, 0.42, s * 0.1, 0.05, 0.19), og_d);
        col(bx(0.13, 0.34, 0.13, s * 0.1, -0.16, 0.38), og_d);
        col(bx(0.12, 0.1, 0.24, s * 0.1, -0.33, 0.43), boot);
        col(bx(0.09, 0.32, 0.1, s * 0.22, 0.48, 0.02), og);
        col(bx(0.08, 0.08, 0.28, s * 0.17, 0.3, 0.16), og);
    }
    col(bx(0.028, 0.74, 0.045, 0.0, 0.2, 0.36), 0x202020);
    col(bx(0.026, 0.14, 0.05, 0.0, 0.02, 0.41), 0x202020);
    col(bx(0.03, 0.03, 0.03, 0.0, 0.58, 0.36), 0x2a2a2a);
    col(bx(0.04, 0.16, 0.07, 0.0, -0.22, 0.36), 0x202020);
    let (mut pp, mut cc) = (Vec::new(), Vec::new());
    for (p, c) in parts {
        pp.extend(p);
        cc.extend(c);
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(pp, 3));
    g.set_attribute("color", BufferAttribute::from_f32(cc, 3));
    g.compute_vertex_normals();
    g
}

// ------------------------------------------------------------------------------------------------ the M113A2

/// `M113_EYES`
pub const M113_EYE_DRIVER: [f64; 3] = [-0.62, 1.6, -1.19];
pub const M113_EYE_TROOPS: [f64; 3] = [0.0, 1.3, 2.05];
pub const M113_EYE_COMMANDER: [f64; 3] = [0.06, 1.95, -0.95];

/// What `buildM113Interior` returns: `m113Interior` (the model's root: the driver and the troop compartment), the
/// ramp's inner face and the cargo hatch's underside as their own roots (armorcraft.js adds them to the ramp and the
/// hatch), the moving parts, the lamps, the seated infantrymen and the dome lights.
#[derive(Clone, Debug)]
pub struct M113Interior {
    pub model: Model,
    pub driver: ObjId,
    pub troops: ObjId,
    pub ramp_in: ObjId,
    pub cargo_in: ObjId,
    pub panel: ObjId,
    pub gauges: Vec<Gauge>,
    /// bilge 1, bilge 2, oil, gen
    pub lamps: Vec<Lamp>,
    pub laterals: [ObjId; 2],
    pub sel: ObjId,
    pub acc: ObjId,
    pub soldiers: Vec<ObjId>,
    pub dome: Vec<String>,
    pub canvases: Vec<CanvasTex>,
    pub odo: f64,
    /// the round-robin counter (`k`: two gauges a frame while the driver's station shows)
    pub k: usize,
}

/// What the M113A2 interior's `update(V, IN, dt)` reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct M113InteriorIn {
    pub steer: f64,
    pub brake: f64,
    pub throttle: f64,
    /// `fm.ctl.range`: 'R' | 'N' | '1' | '1-2' | '1-3'
    pub range: String,
    pub pumps: bool,
    pub oil_p: f64,
    /// the generator charging (`gen`: a reserved word in Rust 2024)
    pub generator: bool,
    pub fwd: f64,
    /// `V.seats[i]` taken, the first 11
    pub seats: Vec<bool>,
    // ---- the gauges (two a frame while the driver's station shows): `fm.eng.w`, `.running`, `.temp`, `.fuel`,
    // `fm.P.FUEL_L`, `V.elec.volts`
    pub w: f64,
    pub running: bool,
    pub temp: f64,
    pub fuel: f64,
    pub fuel_l: f64,
    pub volts: f64,
}

/// `buildM113Interior()`
pub fn build_m113_interior() -> M113Interior {
    let mut md = Model::new();
    let mut cx = Ctx { canvases: Vec::new(), n: 0 };
    let white = mm(&mut md, 0xd4d4c4, 0.5);
    let grey = mm(&mut md, 0x6c6e66, 0.45);
    let dark = mm(&mut md, 0x2c2d2a, 0.35);
    let olive = mm(&mut md, 0x4c5236, 0.45);
    let black = mm(&mut md, 0x141414, 0.2);
    let red = mm(&mut md, 0xa01c12, 0.4);
    let metal = mm(&mut md, 0x8a8c86, 0.4);
    let canvas_m = mm(&mut md, 0x5a5a3c, 0.45);
    let g = md.root;
    md.graph[g].name = "m113Interior".into();
    // ---- driver
    let d = md.add_group(g, "driverStation");
    md.graph[d].visible = false;
    md.graph[d].position.z = 0.23;
    let hc = [-0.62, -1.35];
    let wins: Vec<DrumWindow> =
        [-0.9, -0.3, 0.3, 0.9].iter().map(|&a| DrumWindow { a, half: 0.2, y0: 1.6, y1: 1.67 }).collect();
    drum_wall(&mut md, d, hc, 0.31, 1.5, 1.84, -1.6, 1.6, &wins, &white, &black);
    {
        let mut c = circle_geometry(0.31, 20.0, 0.0, TAU);
        c.rotate_x(PI / 2.0);
        c.translate(hc[0], 1.84, hc[1]);
        md.add_mesh(d, "", c, &white);
    }
    md.add_mesh(d, "", rod_geo(Vector3::new(-0.62, 1.5, -1.62), Vector3::new(-0.62, 0.7, -2.35), 1.1, 0.04), &white);
    md.add_mesh(d, "", bx(1.1, 0.04, 0.6, -0.62, 1.82, -1.1), &white);
    md.add_mesh(d, "", bx(0.04, 1.3, 1.4, -1.2, 1.2, -1.6), &white);
    md.add_mesh(d, "", bx(0.04, 1.3, 1.4, -0.06, 1.2, -1.6), &grey);
    md.add_mesh(d, "", bx(1.15, 0.04, 1.4, -0.62, 0.58, -1.6), &olive);
    md.add_mesh(d, "", bx(1.15, 1.3, 0.04, -0.62, 1.2, -0.9), &grey);
    let laterals = [-0.78, -0.46].map(|x| {
        let l = md.add_group(d, "");
        md.graph[l].position = Vector3::new(x, 0.62, -1.95);
        md.add_mesh(l, "", bx(0.03, 0.72, 0.03, 0.0, 0.36, 0.0), &metal);
        md.add_mesh(l, "", bx(0.05, 0.12, 0.05, 0.0, 0.74, 0.0), &black);
        l
    });
    let sel = md.add_group(d, "");
    md.graph[sel].position = Vector3::new(-0.25, 0.95, -1.75);
    md.add_mesh(sel, "", bx(0.02, 0.22, 0.02, 0.0, 0.11, 0.0), &metal);
    {
        let mut s = sphere_geometry_with(SphereParams {
            radius: 0.025,
            width_segments: 8.0,
            height_segments: 6.0,
            ..Default::default()
        });
        s.translate(0.0, 0.23, 0.0);
        md.add_mesh(sel, "", s, &black);
    }
    cx.label(
        &mut md,
        d,
        "R N 1 1-2 1-3",
        0.2,
        0.03,
        [-0.25, 0.94, -1.75],
        -PI / 2.0,
        0.0,
        "#e8e4d0",
        Some("#2c2d2a"),
        30,
    );
    let acc = md.add_group(d, "");
    md.graph[acc].position = Vector3::new(-0.48, 0.66, -2.1);
    md.add_mesh(acc, "", bx(0.08, 0.02, 0.18, 0.0, 0.0, -0.07), &metal);
    let ip = md.add_group(d, "");
    md.graph[ip].position = Vector3::new(-1.05, 1.32, -1.78);
    set_yxz(&mut md, ip, -0.25, 1.0);
    md.add_mesh(ip, "", bx(0.44, 0.32, 0.03, 0.0, 0.0, -0.016), &dark);
    let gauges = vec![
        cx.gauge(
            &mut md,
            ip,
            0.095,
            gd(
                0.0,
                50.0,
                -135.0,
                135.0,
                10.0,
                5.0,
                &[(0.0, "0"), (10.0, "10"), (20.0, "20"), (30.0, "30"), (40.0, "40"), (50.0, "50")],
                "SPEED",
                Some("MPH"),
                &[],
            ),
            -0.1,
            0.06,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.095,
            gd(
                0.0,
                35.0,
                -135.0,
                135.0,
                5.0,
                1.0,
                &[(0.0, "0"), (10.0, "10"), (20.0, "20"), (30.0, "30")],
                "RPM x100",
                None,
                &[(28.0, 35.0, "#c02818")],
            ),
            0.08,
            0.06,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.065,
            gd(0.0, 80.0, -120.0, 120.0, 20.0, 10.0, &[(0.0, "0"), (40.0, "40"), (80.0, "80")], "OIL PSI", None, &[]),
            -0.14,
            -0.09,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.065,
            gd(
                100.0,
                250.0,
                -120.0,
                120.0,
                50.0,
                25.0,
                &[(100.0, "100"), (175.0, "175"), (250.0, "250")],
                "WATER",
                None,
                &[(215.0, 250.0, "#c02818")],
            ),
            -0.05,
            -0.09,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.065,
            gd(0.0, 1.0, -90.0, 90.0, 0.25, 0.125, &[(0.0, "E"), (1.0, "F")], "FUEL", None, &[]),
            0.04,
            -0.09,
            0.002,
        ),
        cx.gauge(
            &mut md,
            ip,
            0.065,
            gd(
                16.0,
                32.0,
                -90.0,
                90.0,
                4.0,
                2.0,
                &[(16.0, "16"), (24.0, "24"), (32.0, "32")],
                "VOLTS",
                None,
                &[(16.0, 22.0, "#c02818"), (26.0, 30.0, "#2a9a3a")],
            ),
            0.13,
            -0.09,
            0.002,
        ),
    ];
    let lamps = vec![
        lamp(&mut md, ip, 0x30ff40, -0.16, 0.14, 0.004),
        lamp(&mut md, ip, 0x30ff40, -0.11, 0.14, 0.004),
        lamp(&mut md, ip, 0xff3020, 0.1, 0.14, 0.004),
        lamp(&mut md, ip, 0xffa020, 0.15, 0.14, 0.004),
    ];
    for (t, x) in [("BILGE 1", -0.16), ("BILGE 2", -0.11), ("OIL", 0.1), ("GEN", 0.15)] {
        cx.label(&mut md, ip, t, 0.06, 0.016, [x, 0.118, 0.003], 0.0, 0.0, "#d8d6c8", None, 52);
    }
    // ---- troop compartment
    let c = md.add_group(g, "troopCompartment");
    md.graph[c].visible = false;
    md.add_mesh(c, "", bx(2.36, 0.04, 1.75, 0.0, 1.8, -0.15), &white);
    md.add_mesh(c, "", bx(0.04, 1.34, 3.3, -1.2, 1.14, 0.75), &white);
    md.add_mesh(c, "", bx(0.04, 1.34, 3.3, 1.2, 1.14, 0.75), &white);
    let floor = mm(&mut md, 0x3a3c34, 0.4);
    md.add_mesh(c, "", bx(2.36, 0.04, 3.3, 0.0, 0.48, 0.75), &floor);
    md.add_mesh(c, "", bx(2.36, 1.26, 0.04, 0.0, 1.19, -0.9), &grey);
    let sol_geo: Vec<BufferGeometry> = (0..4).map(soldier_geo).collect();
    let sol_mat = md.add_material(Material {
        kind: MaterialKind::Lambert,
        vertex_colors: true,
        flat_shading: true,
        emissive: Color::from_hex(0x2a2a20 as f64),
        ..Material::default()
    });
    let mut soldiers = Vec::new();
    for s in [-1.0, 1.0] {
        md.add_mesh(c, "", bx(0.4, 0.06, 2.5, s * 0.97, 0.81, 0.95), &canvas_m);
        md.add_mesh(c, "", bx(0.04, 0.45, 2.5, s * 1.16, 1.12, 0.95), &canvas_m);
        for k in 0..5 {
            md.add_mesh(c, "", bx(0.03, 0.3, 0.03, s * 0.8, 0.64, -0.15 + k as f64 * 0.55), &metal);
        }
        for k in 0..5 {
            let gi = (k + if s > 0.0 { 2 } else { 0 }) % 4;
            let o = md.add_mesh(c, "", sol_geo[gi].clone(), &sol_mat);
            md.graph[o].position = Vector3::new(s * 0.98, 0.84, -0.05 + k as f64 * 0.5);
            rot(&mut md, o, |e| e.y = if s > 0.0 { -PI / 2.0 } else { PI / 2.0 });
            soldiers.push(o);
        }
    }
    {
        let o = md.add_mesh(c, "", sol_geo[1].clone(), &sol_mat);
        md.graph[o].position = Vector3::new(-0.5, 0.84, -0.55);
        rot(&mut md, o, |e| e.y = PI);
        soldiers.push(o);
        md.add_mesh(c, "", bx(0.42, 0.06, 0.4, -0.5, 0.81, -0.5), &canvas_m);
    }
    let dome: Vec<String> = [-0.4, 1.0]
        .iter()
        .map(|&z| {
            let k = basic(&mut md, Color::from_hex(0xfff4d8 as f64), None, false);
            md.add_mesh(c, "", bx(0.12, 0.04, 0.12, 0.0, 1.77, z), &k);
            k
        })
        .collect();
    md.add_mesh(c, "", bx(0.5, 0.35, 0.3, 0.75, 1.55, -0.68), &dark);
    cx.label(&mut md, c, "AN/VRC-46", 0.2, 0.04, [0.75, 1.55, -0.52], 0.0, 0.0, "#d8d6c8", None, 40);
    md.add_mesh(c, "", bx(0.25, 0.25, 0.4, 1.0, 1.65, 2.0), &olive);
    {
        let mut cy = cyl(0.07, 0.07, 0.4, 10.0);
        cy.translate(-1.08, 1.45, -0.6);
        md.add_mesh(c, "", cy, &red);
    }
    for k in 0..4 {
        let mk = mm(&mut md, 0x4a4a30, 0.45);
        md.add_mesh(c, "", bx(0.1, 0.18, 0.28, -0.5 + k as f64 * 0.13, 0.66, 2.1), &mk);
    }
    let ramp_in = md.graph.create();
    md.add_mesh(ramp_in, "", bx(1.86, 1.3, 0.04, 0.0, 0.65, -0.05), &white);
    md.add_mesh(ramp_in, "", bx(0.6, 1.0, 0.03, 0.42, 0.72, -0.08), &grey);
    md.add_mesh(ramp_in, "", bx(0.05, 0.12, 0.04, 0.18, 0.75, -0.1), &red);
    let cargo_in = md.graph.create();
    md.add_mesh(cargo_in, "", bx(1.6, 0.04, 1.45, 0.0, -0.04, -0.72), &white);
    md.add_mesh(c, "", bx(2.36, 0.04, 0.45, 0.0, 1.8, 2.15), &white);
    M113Interior {
        model: md,
        driver: d,
        troops: c,
        ramp_in,
        cargo_in,
        panel: ip,
        gauges,
        lamps,
        laterals,
        sel,
        acc,
        soldiers,
        dome,
        canvases: cx.canvases,
        odo: 0.0,
        k: 0,
    }
}

impl M113Interior {
    /// `update(V, IN, dt)`: the odometer, the lamps (bilge pumps, oil, generator), the steering laterals (pull one to
    /// steer that way, both to brake), the range selector, the accelerator, the infantrymen in the taken seats, the
    /// dome lights.
    pub fn update(&mut self, i: &M113InteriorIn, dt: f64) -> Vec<String> {
        let mut redrawn = Vec::new();
        self.odo += i.fwd.abs() * dt / 1609.34;
        let odo = 4416.0 + self.odo;
        if self.model.graph[self.driver].visible {
            for _ in 0..2 {
                let gi = self.k % self.gauges.len();
                self.k += 1;
                let e = i.w * 9.549;
                let value = match gi {
                    0 => i.fwd.abs() * 2.237,
                    1 => i.w * 9.549 / 100.0,
                    2 => {
                        if i.running {
                            20.0 + 35.0 * m::min(1.0, e / 2800.0)
                        } else {
                            0.0
                        }
                    }
                    3 => 120.0 + (i.temp - 30.0) * 1.6,
                    4 => i.fuel / i.fuel_l,
                    _ => i.volts,
                };
                let g = &mut self.gauges[gi];
                g.shown = Some(GaugeShown { value, flag: false, odo: if gi == 0 { Some(odo) } else { None } });
                redrawn.push(g.canvas.key.clone());
            }
        }
        let md = &mut self.model;
        let l = &self.lamps;
        l[0].set(md, i.pumps);
        l[1].set(md, i.pumps);
        l[2].set(md, i.oil_p < 0.3);
        l[3].set(md, !i.generator);
        let (st, br) = (i.steer, i.brake);
        rot(md, self.laterals[0], |e| e.x = m::max(br, -st) * 0.5);
        rot(md, self.laterals[1], |e| e.x = m::max(br, st) * 0.5);
        let sv = match i.range.as_str() {
            "R" => -0.5,
            "N" => -0.25,
            "1" => 0.0,
            "1-2" => 0.25,
            "1-3" => 0.5,
            _ => 0.0,
        };
        rot(md, self.sel, |e| e.x = sv);
        rot(md, self.acc, |e| e.x = i.throttle * 0.35);
        for k in 0..11 {
            md.graph[self.soldiers[k]].visible = i.seats.get(k).copied().unwrap_or(false);
        }
        for d in &self.dome {
            md.material_mut(d).unwrap().color = Color::from_hex(0xfff4d8 as f64);
        }
        redrawn
    }
}

// ------------------------------------------------------------------------------------------------ canvases

/// What a gauge face was last drawn with (`G.draw(v, flag)`): the value, the OFF flag (the fuel gauge without the
/// master switch), the odometer (`o.odo`: the speedometer's, set every frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GaugeShown {
    pub value: f64,
    pub flag: bool,
    pub odo: Option<f64>,
}

/// tankinterior.js `dial(c, W, o, value, flag)`: the face, bands, ticks, labels, title, unit, the odometer, then the
/// OFF flag or the needle.
pub fn draw_dial(c: &mut ngc_canvas::Ctx2d, w: f64, o: &GaugeDef, s: &GaugeShown) {
    use crate::canvas::txt;
    let r = w / 2.0;
    let d2r = PI / 180.0;
    let p2 = |rr: f64, a: f64| (r + m::sin(a * d2r) * rr, r - m::cos(a * d2r) * rr);
    c.clear_rect(0.0, 0.0, w, w);
    c.set_fill_style("#0d0e0e");
    c.begin_path();
    c.arc(r, r, r, 0.0, TAU);
    c.fill();
    c.set_stroke_style("#3a3b38");
    c.set_line_width(r * 0.06);
    c.begin_path();
    c.arc(r, r, r * 0.97, 0.0, TAU);
    c.stroke();
    for &(a, b, col) in &o.bands {
        c.set_stroke_style(col);
        c.set_line_width(r * 0.09);
        c.begin_path();
        c.arc(r, r, r * 0.8, (o.angle(a) - 90.0) * d2r, (o.angle(b) - 90.0) * d2r);
        c.stroke();
    }
    let mut v = o.v0;
    while v <= o.v1 + 1e-6 {
        let maj = (v / o.major - m::round(v / o.major)).abs() < 1e-4;
        let (x0, y0) = p2(r * (if maj { 0.68 } else { 0.76 }), o.angle(v));
        let (x1, y1) = p2(r * 0.88, o.angle(v));
        c.set_stroke_style("#e8e6da");
        c.set_line_width(if maj { r * 0.045 } else { r * 0.022 });
        c.begin_path();
        c.move_to(x0, y0);
        c.line_to(x1, y1);
        c.stroke();
        v += o.minor;
    }
    for &(v, t) in &o.labels {
        let (x, y) = p2(r * 0.5, o.angle(v));
        txt(c, t, x, y, "#e8e6da", r * 0.19, "center", true);
    }
    if !o.title.is_empty() {
        txt(c, o.title, r, r * 1.42, "#cfcdbf", r * 0.13, "center", true);
    }
    if let Some(u) = o.unit.filter(|u| !u.is_empty()) {
        txt(c, u, r, r * 0.66, "#cfcdbf", r * 0.11, "center", true);
    }
    if let Some(odo) = s.odo {
        c.set_fill_style("#000");
        c.fill_rect(r * 0.62, r * 1.2, r * 0.76, r * 0.22);
        txt(c, &pad_start(&js_num_str(odo.floor()), 5), r, r * 1.31, "#e8e6da", r * 0.17, "center", false);
    }
    if s.flag {
        txt(c, "OFF", r, r * 1.15, "#d03020", r * 0.2, "center", true);
        return;
    }
    let a = o.angle(s.value);
    c.save();
    c.translate(r, r);
    c.rotate(a * d2r);
    c.set_fill_style("#f2f0e4");
    c.begin_path();
    c.move_to(-r * 0.035, r * 0.15);
    c.line_to(-r * 0.02, -r * 0.78);
    c.line_to(0.0, -r * 0.86);
    c.line_to(r * 0.02, -r * 0.78);
    c.line_to(r * 0.035, r * 0.15);
    c.close_path();
    c.fill();
    c.restore();
    c.set_fill_style("#2a2b2c");
    c.begin_path();
    c.arc(r, r, r * 0.09, 0.0, TAU);
    c.fill();
}

/// `String.prototype.padStart(n, '0')` (UTF-16 units; the strings here are ASCII)
fn pad_start(s: &str, n: usize) -> String {
    let k = s.encode_utf16().count();
    if k >= n { s.to_string() } else { "0".repeat(n - k) + s }
}

/// tankinterior.js `drawCP(V)`: the M21 computer panel (256 x 184).
pub fn draw_cp(c: &mut ngc_canvas::Ctx2d, v: &TankInteriorIn) {
    use crate::canvas::txt;
    let (w, h) = (256.0, 184.0);
    c.set_fill_style("#2a2c27");
    c.fill_rect(0.0, 0.0, w, h);
    txt(c, "COMPUTER  M21", w / 2.0, 14.0, "#d8d6c6", 12.0, "center", true);
    c.set_fill_style("#080808");
    c.fill_rect(30.0, 26.0, 196.0, 46.0);
    let r = match v.laser_range {
        Some(x) => pad_start(&js_num_str(x), 4),
        None => (if v.battlesight { "1200" } else { "----" }).to_string(),
    };
    txt(c, &r, w / 2.0, 50.0, "#ff3a1a", 38.0, "center", false);
    for (i, id) in ["M735", "M456", "M393"].iter().enumerate() {
        let x = 50.0 + i as f64 * 78.0;
        c.set_fill_style(if v.sel == *id { "#ffd040" } else { "#3c3c30" });
        c.begin_path();
        c.arc(x, 96.0, 9.0, 0.0, TAU);
        c.fill();
        txt(c, ["SABOT", "HEAT", "HEP"][i], x, 116.0, "#d8d6c6", 12.0, "center", true);
    }
    let lamps = [
        ("COMP", if v.solved { "#40ff40" } else { "#204020" }),
        ("LASER", if v.laser_ready { "#40ff40" } else { "#204020" }),
        ("READY", if v.ready { "#ffb030" } else { "#403010" }),
        ("STAB", if v.stab && v.hyd_p > 0.5 { "#40ff40" } else { "#204020" }),
        (
            "TTS",
            if v.tts_cool > 0.95 {
                "#40ff40"
            } else if v.tts_cool > 0.0 {
                "#c0c020"
            } else {
                "#204020"
            },
        ),
    ];
    for (i, (t, col)) in lamps.iter().enumerate() {
        let x = 28.0 + i as f64 * 50.0;
        c.set_fill_style(col);
        c.begin_path();
        c.arc(x, 148.0, 8.0, 0.0, TAU);
        c.fill();
        txt(c, t, x, 168.0, "#d8d6c6", 11.0, "center", true);
    }
}

/// A gauge's canvas as it is now (a blank canvas before its first drawing).
fn gauge_tape(g: &Gauge, measure: &ngc_canvas::Measure) -> ngc_canvas::Tape {
    let mut x = ngc_canvas::Ctx2d::with_measure(g.canvas.width, g.canvas.height, measure.clone());
    if let Some(s) = &g.shown {
        draw_dial(&mut x, g.canvas.width as f64, &g.def, s);
    }
    x.into_tape()
}

impl TankInterior {
    /// Every canvas texture (the gauges, the labels, the M21 panel), in creation order.
    pub fn canvas_names(&self) -> Vec<String> {
        crate::canvas::names(&self.canvases)
    }

    /// The named canvas as it is now: a gauge with the value of its last drawing (the JS draws two a frame,
    /// round-robin: [`TankInterior::update`] returns the names it redrew), the M21 panel from the inputs of its last
    /// drawing, a label (static). A face never drawn is a blank canvas, as in the JS.
    pub fn draw_canvas(&self, name: &str, measure: &ngc_canvas::Measure) -> Option<ngc_canvas::Tape> {
        if let Some(g) = self.gauges.iter().find(|g| g.canvas.key == name) {
            return Some(gauge_tape(g, measure));
        }
        if name == self.cp.key {
            let mut x = ngc_canvas::Ctx2d::with_measure(self.cp.width, self.cp.height, measure.clone());
            if let Some(v) = &self.cp_in {
                draw_cp(&mut x, v);
            }
            return Some(x.into_tape());
        }
        crate::canvas::draw_seeded(&self.canvases, name, measure)
    }
}

impl M113Interior {
    /// Every canvas texture (the gauges, the labels), in creation order.
    pub fn canvas_names(&self) -> Vec<String> {
        crate::canvas::names(&self.canvases)
    }

    /// The named canvas as it is now (see [`TankInterior::draw_canvas`]).
    pub fn draw_canvas(&self, name: &str, measure: &ngc_canvas::Measure) -> Option<ngc_canvas::Tape> {
        if let Some(g) = self.gauges.iter().find(|g| g.canvas.key == name) {
            return Some(gauge_tape(g, measure));
        }
        crate::canvas::draw_seeded(&self.canvases, name, measure)
    }
}
