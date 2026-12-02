//! `game/js/jetcockpit.js` `buildJetCockpit()`, the build: the F/A-18A cockpit (1980 FSD panel traced from NATOPS fig.
//! FO-1) as geometry and placement, built in its original frame and shifted as a block onto the drawn airframe
//! (`cockpitShift`, jetmodel.js `COCKPIT_SHIFT`). Every object, mesh and material of the JS build; the hit boxes with
//! their ids and placards; the lamps (colour lamps and caption lamps with their two canvases); the displays as the planes
//! that carry their canvases.
//!
//! Not here: what the canvases show (DDIs, HI, UFC, EFD, standby, caution, RWR, threat / advisory panels, the HUD, the
//! panel and console art: [`JetCockpit::canvases`]) and `update()` (stick, throttles, pedals, handles, switches, lamps).

use crate::jetmodel::COCKPIT_SHIFT;
use crate::meshkit::v;
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, ObjId, Order, Quaternion, Vector3};
use ngc_geo::curves::{CatmullRomCurve3, CurveType};
use ngc_geo::extrude::tube_geometry;
use ngc_geo::primitives::{box_geometry, circle_geometry, cylinder_geometry, edges_geometry, plane_geometry};
use ngc_geo::{BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// `PANEL_FO1`: the main panel's items traced from NATOPS fig. FO-1, panel-local metres
pub struct PanelFo1;
impl PanelFo1 {
    pub const DDI: [f64; 3] = [0.187, 0.067, 0.127];
    pub const DDI_BEZ: f64 = 0.166;
    pub const HI: [f64; 3] = [0.0, -0.172, 0.15];
    pub const UFC: [f64; 4] = [0.0, 0.123, 0.175, 0.118];
    pub const EFD: [f64; 4] = [-0.222, -0.142, 0.1, 0.06];
    pub const STBY: [f64; 3] = [0.165, -0.145, 0.13];
    pub const RWR: [f64; 3] = [0.272, -0.102, 0.068];
    pub const ADV: [f64; 4] = [-0.13, 0.19, 0.08, 0.047];
    pub const THR: [f64; 3] = [0.13, 0.19, 0.05];
    pub const CAUT: [f64; 4] = [0.33, -0.25, 0.08, 0.104];
    pub const GEAR: [f64; 2] = [-0.43, -0.25];
    pub const GEAR_LT: [f64; 2] = [-0.43, -0.12];
    pub const HOOK: [f64; 2] = [0.43, -0.23];
    pub const ARM: [f64; 2] = [-0.296, 0.039];
    pub const JETT: [f64; 2] = [-0.295, -0.03];
}

/// `JEYE`: the eye in the jet frame
pub fn jeye() -> Vector3 {
    v(0.0, 0.98, -4.35).add(v(COCKPIT_SHIFT[0], COCKPIT_SHIFT[1], COCKPIT_SHIFT[2]))
}

/// The DDI page buttons
pub const PAGES: [&str; 5] = ["RDR", "SMS", "FCS", "ENG", "CHK"];

/// A canvas the cockpit draws on: name, size.
pub use crate::tomcatcockpit::{Canvas, HitBox};

/// A lamp: a colour lamp (`on` / `off` colours) or a caption lamp (`on` / `off` canvases).
#[derive(Clone, Debug, PartialEq)]
pub enum JetLamp {
    /// `material`: the plane's material (its colour is `on` or `off`: `setLamp`)
    Colour { object: ObjId, on: u32, off: u32, material: String },
    /// `material`: the plane's material (its `map` is `on` or `off`); `lit`: `userData.lit`
    Caption { object: ObjId, on: String, off: String, material: String, lit: bool },
}

/// What `buildJetCockpit()` builds.
pub struct JetCockpit {
    pub model: Model,
    pub shift: ObjId,
    pub canvases: Vec<Canvas>,
    pub hits: Vec<HitBox>,
    pub lamps: Vec<(String, JetLamp)>,
    pub switches: Vec<(String, ObjId)>,
    pub stick: ObjId,
    pub throttles: [ObjId; 2],
    pub pedals: [(ObjId, ObjId); 2],
    pub canopy: ObjId,
    pub gear_handle: ObjId,
    pub hook_handle: ObjId,
    pub hover: ObjId,
    /// the ENG CRANK switch (`crankP`), the EMER JETT button (`jettB`), the materials of the gear handle's red light
    /// and of the APU READY light (`update` sets their colours)
    pub crank: ObjId,
    pub jett_button: ObjId,
    pub gear_red: String,
    pub apu_ready: String,
    /// what `update` keeps between calls, and what the redrawn canvases were last drawn from (crate::jetupdate)
    pub panel: crate::jetupdate::JetLive,
}

struct B {
    md: Model,
    g: ObjId,
    canvases: Vec<Canvas>,
    hits: Vec<HitBox>,
    switches: Vec<(String, ObjId)>,
    hit_m: String,
}

impl B {
    /// `M(c, o)`: Lambert with half its colour as emissive
    fn m(&mut self, c: u32) -> String {
        let col = Color::from_hex(c as f64);
        self.md.add_material(Material {
            kind: MaterialKind::Lambert,
            color: col,
            emissive: col.multiply_scalar(0.5),
            ..Material::default()
        })
    }
    fn basic(&mut self, c: u32, map: Option<&str>) -> String {
        self.md.add_material(Material {
            kind: MaterialKind::Basic,
            color: Color::from_hex(c as f64),
            map: map.map(str::to_string),
            tone_mapped: false,
            ..Material::default()
        })
    }
    fn canvas(&mut self, name: &str, w: f64, h: f64) -> String {
        let n = format!("jetcockpit.{name}");
        self.canvases.push(Canvas { name: n.clone(), width: m::round(w) as u32, height: m::round(h) as u32 });
        n
    }
    fn lambert_canvas(&mut self, map: &str, intensity: f64) -> String {
        self.md.add_material(Material {
            kind: MaterialKind::Lambert,
            map: Some(map.into()),
            emissive_map: Some(map.into()),
            emissive: Color::from_hex(0xffffff as f64),
            emissive_intensity: intensity,
            ..Material::default()
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn bx(&mut self, w: f64, h: f64, d: f64, mat: &str, x: f64, y: f64, z: f64, p: ObjId, rx: f64) -> ObjId {
        let o = self.md.add_mesh(p, "", box_geometry(w, h, d), mat);
        self.md.graph[o].position = v(x, y, z);
        self.md.graph[o].set_rotation(Euler::new(rx, 0.0, 0.0, Order::XYZ));
        o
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
        seg: f64,
    ) -> ObjId {
        let o = self.md.add_mesh(p, "", cylinder_geometry(r0, r1, h, seg), mat);
        self.md.graph[o].position = v(x, y, z);
        self.md.graph[o].set_rotation(Euler::new(rx, 0.0, 0.0, Order::XYZ));
        o
    }
    #[allow(clippy::too_many_arguments)]
    fn plane(&mut self, w: f64, h: f64, mat: &str, x: f64, y: f64, z: f64, p: ObjId, rx: f64) -> ObjId {
        let o = self.md.add_mesh(p, "", plane_geometry(w, h, 1.0, 1.0), mat);
        self.md.graph[o].position = v(x, y, z);
        self.md.graph[o].set_rotation(Euler::new(rx, 0.0, 0.0, Order::XYZ));
        o
    }
    fn group(&mut self, p: ObjId, x: f64, y: f64, z: f64) -> ObjId {
        let o = self.md.add_group(p, "");
        self.md.graph[o].position = v(x, y, z);
        o
    }
    #[allow(clippy::too_many_arguments)]
    fn hit(&mut self, id: &str, w: f64, h: f64, d: f64, x: f64, y: f64, z: f64, p: ObjId, label: &str) -> ObjId {
        let hm = self.hit_m.clone();
        let o = self.md.add_mesh(p, "", box_geometry(w, h, d), &hm);
        self.md.graph[o].position = v(x, y, z);
        self.hits.push(HitBox { object: o, id: id.into(), label: label.into(), seat: 0 });
        o
    }
    /// `disp(w, h, cw, ch, x, y, p, z)`: a display plane showing its canvas
    #[allow(clippy::too_many_arguments)]
    fn disp(&mut self, key: &str, w: f64, h: f64, cw: f64, ch: f64, x: f64, y: f64, p: ObjId) -> ObjId {
        let t = self.canvas(&format!("disp.{key}"), cw, ch);
        let mat = self.basic(0xffffff, Some(&t));
        self.plane(w, h, &mat, x, y, 0.006, p, 0.0)
    }
    /// `loft(rings, segs = 14)`: a half-elliptic loft along z, rings (z, half width, height, base y)
    fn loft(rings: &[[f64; 4]], segs: usize) -> BufferGeometry {
        let mut pos: Vec<f64> = Vec::new();
        let mut idx: Vec<u32> = Vec::new();
        for &[z, w, h, y0] in rings {
            for kk in 0..=segs {
                let a = PI * kk as f64 / segs as f64;
                pos.extend_from_slice(&[m::cos(a) * w, y0 + m::sin(a) * h, z]);
            }
        }
        let s1 = (segs + 1) as u32;
        for i in 0..(rings.len() - 1) as u32 {
            for kk in 0..segs as u32 {
                let a = i * s1 + kk;
                let b = a + s1;
                idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
        g.set_index(idx);
        g.compute_vertex_normals();
        g
    }
    /// `arc(z, w, h, y0, r = 0.018, p)`: a canopy frame hoop
    #[allow(clippy::too_many_arguments)]
    fn arc(&mut self, z: f64, w: f64, h: f64, y0: f64, r: f64, p: ObjId, frame: &str) -> ObjId {
        let pts: Vec<Vector3> = (0..=16)
            .map(|kk| {
                let a = PI * kk as f64 / 16.0;
                v(m::cos(a) * w, y0 + m::sin(a) * h, z)
            })
            .collect();
        let c = CatmullRomCurve3::new(pts, false, CurveType::Centripetal, 0.5);
        self.md.add_mesh(p, "", tube_geometry(&c, 24, r, 5, false), frame)
    }
    /// `toggle(id, x, y, z, p, label, flat)`
    #[allow(clippy::too_many_arguments)]
    fn toggle(&mut self, id: &str, x: f64, y: f64, z: f64, p: ObjId, label: &str, flat: bool, metal: &str) -> ObjId {
        let piv = self.group(p, x, y, z);
        let bm = self.m(0xd0d0c8);
        self.cyl(0.005, 0.007, 0.04, &bm, 0.0, 0.02, 0.0, piv, 0.0, 8.0);
        if flat {
            self.md.graph[piv].set_rotation(Euler::new(-PI / 2.0, 0.0, 0.0, Order::XYZ));
        }
        self.cyl(0.012, 0.012, 0.008, metal, 0.0, 0.0, 0.0, piv, 0.0, 8.0);
        self.hit(
            id,
            0.05,
            if flat { 0.04 } else { 0.06 },
            if flat { 0.06 } else { 0.05 },
            x,
            y + if flat { 0.015 } else { 0.0 },
            z + if flat { 0.0 } else { 0.015 },
            p,
            label,
        );
        self.switches.push((id.into(), piv));
        piv
    }
}

/// `buildJetCockpit()`
pub fn build_jet_cockpit() -> JetCockpit {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].visible = false;
    md.graph[g].name = "jetCockpit".into();
    let mut b = B { md, g, canvases: Vec::new(), hits: Vec::new(), switches: Vec::new(), hit_m: String::new() };
    let grey = b.m(0x40464c);
    let dark = b.m(0x1e2125);
    let black = b.m(0x0b0c0d);
    let tub_m = b.m(0x4c535a);
    let suit = b.m(0x5d6542);
    let glove = b.m(0x2b2723);
    let yellow = b.m(0xd8b018);
    let red_m = b.m(0xb81a10);
    let metal = b.m(0x777d82);
    let seat_m = b.m(0x2d3134);
    let cushion = b.m(0x3d4a35);
    let x0 = 0.52;
    for s in [-1.0, 1.0] {
        b.bx(0.03, 1.0, 2.75, &tub_m, s * (x0 + 0.015), 0.22, -4.35, g, 0.0);
        b.bx(0.1, 0.03, 2.75, &grey, s * (x0 - 0.03), 0.72, -4.35, g, 0.0);
        b.bx(0.2, 0.3, 1.25, &grey, s * 0.43, 0.21, -4.25, g, 0.0);
        b.bx(0.2, 0.02, 1.25, &dark, s * 0.43, 0.365, -4.25, g, 0.0);
    }
    b.bx(1.04, 0.03, 2.75, &dark, 0.0, -0.28, -4.35, g, 0.0);
    b.bx(1.04, 1.25, 0.04, &tub_m, 0.0, 0.35, -2.98, g, 0.0);
    b.bx(0.6, 0.6, 0.5, &dark, 0.0, -0.05, -5.42, g, 0.0);
    let pp = b.group(g, 0.0, 0.55, -5.14);
    b.md.graph[pp].set_rotation(Euler::new(-0.15, 0.0, 0.0, Order::XYZ));
    b.bx(0.96, 0.62, 0.05, &dark, 0.0, -0.01, -0.03, pp, 0.0);
    let art = b.canvas("panelArt", 960.0, 620.0);
    let art_m = b.lambert_canvas(&art, 0.55);
    b.plane(0.96, 0.62, &art_m, 0.0, -0.01, 0.0, pp, 0.0);
    b.bx(0.98, 0.04, 0.48, &black, 0.0, 0.845, -5.33, g, 0.0);
    b.bx(0.98, 0.03, 0.04, &black, 0.0, 0.85, -5.085, g, 0.0);
    let seat = b.group(g, 0.0, 0.0, -3.9);
    b.bx(0.46, 0.1, 0.48, &seat_m, 0.0, 0.18, -0.22, seat, 0.0);
    b.bx(0.42, 0.06, 0.42, &cushion, 0.0, 0.25, -0.22, seat, 0.0);
    b.bx(0.46, 0.95, 0.12, &seat_m, 0.0, 0.66, 0.08, seat, -0.17);
    b.bx(0.4, 0.8, 0.04, &cushion, 0.0, 0.66, 0.0, seat, -0.17);
    b.bx(0.36, 0.32, 0.22, &seat_m, 0.0, 1.24, 0.2, seat, -0.17);
    for s in [-1.0, 1.0] {
        b.bx(0.05, 1.1, 0.1, &metal, s * 0.25, 0.6, 0.12, seat, -0.17);
    }
    let eject_h = b.group(g, 0.0, 0.2, -4.42);
    for i in 0..6 {
        let mat = if i % 2 == 1 { black.clone() } else { yellow.clone() };
        b.bx(0.035, 0.02, 0.02, &mat, -0.06 + i as f64 * 0.024, 0.02, 0.0, eject_h, 0.0);
    }
    b.bx(0.02, 0.06, 0.02, &yellow, -0.07, -0.01, 0.0, eject_h, 0.0);
    b.bx(0.02, 0.06, 0.02, &yellow, 0.07, -0.01, 0.0, eject_h, 0.0);
    // ---- windscreen and canopy
    let glass = b.md.add_material(Material {
        kind: MaterialKind::Basic,
        color: Color::from_hex(0xb8dcff as f64),
        transparent: true,
        opacity: 0.07,
        depth_write: false,
        side: Side::Double,
        ..Material::default()
    });
    let frame = b.m(0x2a2e33);
    let ws = b.md.add_mesh(
        g,
        "",
        B::loft(&[[-5.72, 0.46, 0.06, 0.8], [-5.45, 0.53, 0.32, 0.76], [-5.1, 0.56, 0.6, 0.73]], 14),
        &glass,
    );
    b.md.scene.meshes.get_mut(&ws).unwrap().render_order = 5.0;
    b.arc(-5.1, 0.56, 0.6, 0.73, 0.022, g, &frame);
    for s in [-1.0, 1.0] {
        let pts = vec![v(s * 0.46, 0.8, -5.72), v(s * 0.5, 1.02, -5.45), v(s * 0.4, 1.25, -5.12)];
        let c = CatmullRomCurve3::new(pts, false, CurveType::Centripetal, 0.5);
        b.md.add_mesh(g, "", tube_geometry(&c, 8, 0.014, 4, false), &frame);
    }
    for x in [-0.16, 0.0, 0.16] {
        b.bx(0.1, 0.035, 0.015, &metal, x, 1.3, -5.08, g, 0.0);
    }
    let canopy = b.group(g, 0.0, 0.95, -2.4);
    let cg = b.group(canopy, 0.0, -0.95, 2.4);
    let cnp = b.md.add_mesh(
        cg,
        "",
        B::loft(
            &[
                [-5.1, 0.56, 0.6, 0.73],
                [-4.6, 0.58, 0.7, 0.73],
                [-4.0, 0.57, 0.72, 0.73],
                [-3.3, 0.52, 0.6, 0.73],
                [-2.7, 0.42, 0.38, 0.73],
                [-2.4, 0.3, 0.2, 0.73],
            ],
            14,
        ),
        &glass,
    );
    b.md.scene.meshes.get_mut(&cnp).unwrap().render_order = 5.0;
    b.arc(-3.35, 0.52, 0.6, 0.73, 0.016, cg, &frame);
    for s in [-1.0, 1.0] {
        b.bx(0.03, 0.04, 2.7, &frame, s * 0.55, 0.75, -3.75, cg, 0.0);
    }
    // ---- displays
    let l = PanelFo1::DDI;
    b.disp("ddiL", l[2], l[2], 360.0, 360.0, -l[0], l[1], pp);
    b.disp("ddiR", l[2], l[2], 360.0, 360.0, l[0], l[1], pp);
    let h = PanelFo1::HI;
    b.disp("hi", h[2], h[2], 380.0, 380.0, h[0], h[1], pp);
    let u = PanelFo1::UFC;
    b.disp("ufc", u[2], u[3], 400.0, 220.0, u[0], u[1], pp);
    let e = PanelFo1::EFD;
    b.disp("efd", e[2], e[3], 336.0, 192.0, e[0], e[1], pp);
    let st = PanelFo1::STBY;
    b.disp("stby", st[2], st[2], 300.0, 300.0, st[0], st[1], pp);
    let ca = PanelFo1::CAUT;
    b.disp("caut", ca[2], ca[3], 200.0, 260.0, ca[0], ca[1], pp);
    let gl = PanelFo1::GEAR_LT;
    b.disp("gearLights", 0.07, 0.052, 160.0, 120.0, gl[0], gl[1], pp);
    let r = PanelFo1::RWR;
    b.disp("rwr", r[2], r[2], 200.0, 200.0, r[0], r[1], pp);
    let t = PanelFo1::THR;
    b.disp("threat", t[2], t[2], 200.0, 200.0, t[0], t[1], pp);
    let a = PanelFo1::ADV;
    b.disp("adv", a[2], a[3], 340.0, 200.0, a[0], a[1], pp);
    // the HUD
    let (hz, hcy, hhw, hhh) = (-5.1, 1.0, 0.15, 0.135);
    let hud_t = b.canvas("hud", 600.0, 540.0);
    let hud_m = b.md.add_material(Material {
        kind: MaterialKind::Basic,
        map: Some(hud_t),
        transparent: true,
        depth_write: false,
        tone_mapped: false,
        ..Material::default()
    });
    let hud = b.md.add_mesh(g, "", plane_geometry(hhw * 2.0, hhh * 2.0, 1.0, 1.0), &hud_m);
    b.md.graph[hud].position = v(0.0, hcy, hz);
    b.md.scene.meshes.get_mut(&hud).unwrap().render_order = 6.0;
    let comb_m = b.md.add_material(Material {
        kind: MaterialKind::Basic,
        color: Color::from_hex(0x9fe8c0 as f64),
        transparent: true,
        opacity: 0.05,
        depth_write: false,
        side: Side::Double,
        ..Material::default()
    });
    let comb = b.md.add_mesh(g, "", plane_geometry(hhw * 2.0, hhh * 2.0, 1.0, 1.0), &comb_m);
    b.md.graph[comb].position = v(0.0, hcy, hz - 0.004);
    b.md.scene.meshes.get_mut(&comb).unwrap().render_order = 5.0;
    for s in [-1.0, 1.0] {
        b.bx(0.007, hhh * 2.0 + 0.02, 0.008, &frame, s * (hhw + 0.004), hcy - 0.01, hz, g, 0.0);
    }
    b.bx(0.26, 0.05, 0.12, &black, 0.0, 0.885, -5.18, g, 0.0);
    // lamps
    let mut lamps: Vec<(String, JetLamp)> = Vec::new();
    let lamp = |b: &mut B, key: &str, w: f64, hh: f64, x: f64, y: f64, z: f64, on: u32, offc: u32, p: ObjId| {
        let mat = b.basic(offc, None);
        let o = b.plane(w, hh, &mat, x, y, z, p, 0.0);
        (key.to_string(), JetLamp::Colour { object: o, on, off: offc, material: mat })
    };
    lamps.push(lamp(&mut b, "aoaHi", 0.03, 0.018, -0.165, 1.0, -5.09, 0x30ff40, 0x1a1a1a, g));
    lamps.push(lamp(&mut b, "aoaOn", 0.022, 0.022, -0.165, 0.976, -5.09, 0xffa020, 0x1a1a1a, g));
    lamps.push(lamp(&mut b, "aoaLo", 0.03, 0.018, -0.165, 0.952, -5.09, 0xff3020, 0x1a1a1a, g));
    lamps.push(lamp(&mut b, "lock", 0.04, 0.02, 0.17, 1.0, -5.09, 0x30ff40, 0x1a1a1a, g));
    lamps.push(lamp(&mut b, "shoot", 0.04, 0.02, 0.17, 0.975, -5.09, 0x30ff40, 0x1a1a1a, g));
    let cap_lamp = |b: &mut B, key: &str, w: f64, hh: f64, x: f64, y: f64, z: f64| {
        let off = b.canvas(&format!("lamp.{key}.off"), w * 2000.0, hh * 2000.0);
        let mat = b.basic(0xffffff, Some(&off));
        let o = b.plane(w, hh, &mat, x, y, z, b.g, 0.0);
        let on = b.canvas(&format!("lamp.{key}.on"), w * 2000.0, hh * 2000.0);
        (key.to_string(), JetLamp::Caption { object: o, on, off, material: mat, lit: false })
    };
    lamps.push(cap_lamp(&mut b, "fireL", 0.07, 0.035, -0.36, 0.885, -5.07));
    lamps.push(cap_lamp(&mut b, "fireR", 0.07, 0.035, 0.36, 0.885, -5.07));
    lamps.push(cap_lamp(&mut b, "mc", 0.07, 0.035, -0.282, 0.885, -5.07));
    lamps.push(cap_lamp(&mut b, "apu", 0.07, 0.035, 0.282, 0.885, -5.07));
    for s in [-1.0, 1.0] {
        b.bx(0.165, 0.048, 0.012, &black, s * 0.321, 0.885, -5.079, g, 0.0);
    }
    // ---- handles and switches
    b.hit_m = b.md.add_material(Material { kind: MaterialKind::Basic, visible: false, ..Material::default() });
    let gr = PanelFo1::GEAR;
    let gear_h = b.group(pp, gr[0], gr[1], 0.02);
    b.bx(0.012, 0.09, 0.012, &metal, 0.0, 0.0, 0.0, gear_h, 0.0);
    let km = b.m(0xe8e8e0);
    b.cyl(0.026, 0.026, 0.02, &km, 0.0, 0.05, 0.0, gear_h, PI / 2.0, 12.0);
    let grm = b.basic(0x300808, None);
    let gear_red = b.md.add_mesh(gear_h, "", circle_geometry(0.012, 10.0, 0.0, PI * 2.0), &grm);
    b.md.graph[gear_red].position = v(0.0, 0.05, 0.012);
    b.hit("gear", 0.07, 0.13, 0.08, gr[0], gr[1] + 0.02, 0.03, pp, "LANDING GEAR");
    let hk = PanelFo1::HOOK;
    let hook_h = b.group(pp, hk[0], hk[1], 0.02);
    b.bx(0.012, 0.09, 0.012, &metal, 0.0, 0.0, 0.0, hook_h, 0.0);
    b.bx(0.05, 0.016, 0.03, &yellow, 0.0, 0.05, 0.005, hook_h, 0.0);
    b.hit("hook", 0.07, 0.13, 0.08, hk[0], hk[1] + 0.02, 0.03, pp, "ARRESTING HOOK");
    lamps.push(lamp(&mut b, "hook", 0.04, 0.018, hk[0], hk[1] + 0.11, 0.006, 0xffb020, 0x1a1a1a, pp));
    let am = PanelFo1::ARM;
    b.toggle("arm", am[0], am[1], 0.012, pp, "MASTER ARM", false, &metal);
    b.hit("mc", 0.075, 0.04, 0.03, -0.282, 0.885, -5.07, g, "MASTER CAUTION RESET");
    b.hit("fireL", 0.08, 0.05, 0.04, -0.36, 0.885, -5.07, g, "L FIRE - PUSH TO EXTINGUISH");
    b.hit("fireR", 0.08, 0.05, 0.04, 0.36, 0.885, -5.07, g, "R FIRE - PUSH TO EXTINGUISH");
    let jt = PanelFo1::JETT;
    b.hit("jett", 0.05, 0.04, 0.03, jt[0], jt[1], 0.01, pp, "EMER JETT  -  JETTISON THE BOMBS");
    let jett_button = b.cyl(0.014, 0.014, 0.012, &red_m, jt[0], jt[1], 0.008, pp, PI / 2.0, 10.0);
    b.hit("eject", 0.2, 0.08, 0.08, 0.0, 0.2, -4.42, g, "EJECT (CLICK TWICE)");
    let con_l = b.canvas("consoleL", 200.0, 640.0);
    let con_r = b.canvas("consoleR", 200.0, 640.0);
    let clm = b.lambert_canvas(&con_l, 0.6);
    b.plane(0.19, 0.62, &clm, -0.43, 0.377, -4.25, g, -PI / 2.0);
    let crm = b.lambert_canvas(&con_r, 0.6);
    b.plane(0.19, 0.62, &crm, 0.43, 0.377, -4.25, g, -PI / 2.0);
    b.toggle("flaps", -0.43, 0.38, -4.48, g, "FLAPS AUTO / HALF / FULL", true, &metal);
    b.toggle("cas", 0.43, 0.38, -4.48, g, "FCS  CAS / DIRECT", true, &metal);
    b.toggle("batt", 0.39, 0.38, -4.36, g, "BATTERY  ON / OFF", true, &metal);
    b.toggle("apu", 0.47, 0.38, -4.36, g, "APU  ON / OFF (READY LIGHT WHEN IT CAN CRANK)", true, &metal);
    let arm_m = b.basic(0x0c240c, None);
    let apu_ready = b.md.add_mesh(g, "", circle_geometry(0.009, 10.0, 0.0, PI * 2.0), &arm_m);
    b.md.graph[apu_ready].set_rotation(Euler::new(-PI / 2.0, 0.0, 0.0, Order::XYZ));
    b.md.graph[apu_ready].position = v(0.497, 0.378, -4.36);
    let crank = b.group(g, 0.43, 0.38, -4.13);
    let cbm = b.m(0xd0d0c8);
    b.cyl(0.005, 0.007, 0.04, &cbm, 0.0, 0.02, 0.0, crank, 0.0, 8.0);
    b.cyl(0.012, 0.012, 0.008, &metal, 0.0, 0.0, 0.0, crank, 0.0, 8.0);
    b.hit("engL", 0.035, 0.04, 0.05, 0.41, 0.395, -4.13, g, "ENG CRANK  L");
    b.hit("engR", 0.035, 0.04, 0.05, 0.45, 0.395, -4.13, g, "ENG CRANK  R");
    b.toggle("lights", 0.47, 0.38, -4.25, g, "EXT LIGHTS", true, &metal);
    b.toggle("canopy", 0.39, 0.38, -4.25, g, "CANOPY", true, &metal);
    b.toggle("pbrake", 0.43, 0.38, -4.02, g, "PARKING BRAKE", true, &metal);
    let by = l[1] + PanelFo1::DDI_BEZ / 2.0 - 0.006;
    let hy = h[1] + h[2] / 2.0 + 0.014;
    for (d, cx) in [("L", -l[0]), ("R", l[0])] {
        for (i, pg) in PAGES.iter().enumerate() {
            let bm = b.m(0x55585c);
            b.bx(0.016, 0.012, 0.01, &bm, cx - 0.06 + i as f64 * 0.03, by, 0.004, pp, 0.0);
            b.hit(
                &format!("ddi{d}:{pg}"),
                0.026,
                0.02,
                0.03,
                cx - 0.06 + i as f64 * 0.03,
                by,
                0.01,
                pp,
                &format!("DDI {pg} PAGE"),
            );
        }
    }
    for (i, pg) in ["MAP", "MAP+", "MAP-"].iter().enumerate() {
        let bm = b.m(0x55585c);
        b.bx(0.016, 0.012, 0.01, &bm, -0.03 + i as f64 * 0.03, hy, 0.004, pp, 0.0);
        let lab = match *pg {
            "MAP" => "HI  NORTH UP / TRACK UP",
            "MAP+" => "HI  MAP SCALE IN",
            _ => "HI  MAP SCALE OUT",
        };
        b.hit(&format!("ampcd:{pg}"), 0.026, 0.02, 0.03, -0.03 + i as f64 * 0.03, hy, 0.01, pp, lab);
    }
    let hov_m = b.md.add_material(Material {
        kind: MaterialKind::Line,
        color: Color::from_hex(0xffd040 as f64),
        depth_test: false,
        transparent: true,
        ..Material::default()
    });
    let hover = b.md.add_mesh(g, "", edges_geometry(&box_geometry(1.0, 1.0, 1.0), 1.0), &hov_m);
    {
        let part = b.md.scene.meshes.get_mut(&hover).unwrap();
        part.render_order = 9.0;
        part.eligible = false;
    }
    b.md.graph[hover].visible = false;
    // ---- stick, throttles, pedals, the pilot
    let stick = b.group(g, 0.0, -0.02, -4.66);
    b.cyl(0.06, 0.08, 0.06, &black, 0.0, 0.0, 0.0, stick, 0.0, 8.0);
    b.cyl(0.014, 0.016, 0.42, &metal, 0.0, 0.22, 0.0, stick, 0.0, 8.0);
    let grip = b.group(stick, 0.0, 0.47, 0.0);
    b.bx(0.045, 0.13, 0.05, &black, 0.0, 0.0, 0.0, grip, 0.15);
    let tm = b.m(0x333333);
    b.bx(0.012, 0.03, 0.015, &tm, 0.0, 0.02, -0.03, grip, 0.0);
    b.bx(0.05, 0.03, 0.06, &black, 0.0, 0.075, -0.005, grip, 0.0);
    let mut throttles = [g; 2];
    for (i, x) in [-0.455, -0.405].into_iter().enumerate() {
        let t = b.group(g, x, 0.38, -4.2);
        b.bx(0.012, 0.11, 0.012, &metal, 0.0, 0.055, 0.0, t, 0.0);
        b.bx(0.04, 0.05, 0.07, &black, if x < -0.43 { -0.01 } else { 0.01 }, 0.12, 0.0, t, 0.0);
        throttles[i] = t;
    }
    b.bx(0.02, 0.015, 0.45, &black, -0.43, 0.374, -4.18, g, 0.0);
    let mut pedals = [(g, g); 2];
    for (i, x) in [-0.16, 0.16].into_iter().enumerate() {
        let p = b.group(g, x, -0.14, -5.12);
        let pl = b.bx(0.1, 0.2, 0.025, &metal, 0.0, 0.06, 0.0, p, -0.35);
        b.bx(0.02, 0.18, 0.02, &dark, 0.0, -0.04, 0.06, p, 0.0);
        pedals[i] = (p, pl);
    }
    let limb = |b: &mut B, a: Vector3, bb: Vector3, r: f64, mat: &str| {
        let d = bb.sub(a);
        let o = b.md.add_mesh(b.g, "", cylinder_geometry(r, r * 0.9, d.length(), 7.0), mat);
        b.md.graph[o].position = a.add(bb).multiply_scalar(0.5);
        b.md.graph[o].set_quaternion(Quaternion::from_unit_vectors(v(0.0, 1.0, 0.0), d.normalize()));
        o
    };
    for s in [-1.0, 1.0] {
        let (hip, knee, ank) = (v(s * 0.12, 0.3, -4.05), v(s * 0.15, 0.46, -4.72), v(s * 0.16, -0.06, -5.02));
        limb(&mut b, hip, knee, 0.075, &suit);
        limb(&mut b, knee, ank, 0.058, &suit);
        let boot = b.bx(0.1, 0.09, 0.24, &black, s * 0.16, -0.09, -5.08, g, 0.0);
        b.md.graph[boot].set_rotation(Euler::new(-0.35, 0.0, 0.0, Order::XYZ));
    }
    let hand_r = b.group(grip, 0.0, 0.0, 0.0);
    b.bx(0.07, 0.09, 0.07, &glove, 0.0, -0.005, 0.01, hand_r, 0.0);
    limb(&mut b, v(0.12, 0.35, -4.25), v(0.03, 0.42, -4.6), 0.04, &suit);
    let hand_l = b.group(throttles[0], 0.02, 0.12, 0.0);
    b.bx(0.08, 0.06, 0.09, &glove, 0.0, 0.02, 0.0, hand_l, 0.0);
    // the whole cockpit onto the drawn airframe's design eye
    let shift = b.md.graph.create();
    b.md.graph[shift].name = "cockpitShift".into();
    b.md.graph[shift].position = v(COCKPIT_SHIFT[0], COCKPIT_SHIFT[1], COCKPIT_SHIFT[2]);
    for c in b.md.graph[g].children().to_vec() {
        b.md.graph.add(shift, c);
    }
    b.md.graph.add(g, shift);
    let B { md, canvases, hits, switches, .. } = b;
    JetCockpit {
        model: md,
        shift,
        canvases,
        hits,
        lamps,
        switches,
        stick,
        throttles,
        pedals,
        canopy,
        gear_handle: gear_h,
        hook_handle: hook_h,
        hover,
        crank,
        jett_button,
        gear_red: grm,
        apu_ready: arm_m,
        panel: crate::jetupdate::JetLive::default(),
    }
}
