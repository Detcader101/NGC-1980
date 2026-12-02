//! `game/js/units/armor/armorstations.js`: the crew stations' working controls on the interiors of tankinterior.js:
//! invisible hit boxes on every switch, handle and rack a crewman works (id, roles, size, label), the switches that
//! move (MASTER, TURRET POWER, STAB, the M113's bilge pumps, ramp and vane), the M60A3's ready-rack round bases by
//! type, the plates, the crew inside the fighting compartment (gunner, commander, loader: simple figures of this file),
//! and the hover marker (a LineSegments box on the exterior model).

use crate::modelkit::CanvasTex;
use crate::rot;
use crate::tankinterior::{M113Interior, TankInterior};
use crate::tankmodel::{bx, tank};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Vector3};
use ngc_geo::primitives::{
    BoxParams, CylinderParams, SphereParams, box_geometry_with, cylinder_geometry_with, edges_geometry, plane_geometry,
    sphere_geometry_with,
};
use ngc_geo::{Material, MaterialKind, Model};
use std::f64::consts::PI;

/// armorstations.js `M(c, k = 0.5)`
fn mm(md: &mut Model, c: u32, k: f64) -> String {
    md.add_material(Material {
        kind: MaterialKind::Lambert,
        color: Color::from_hex(c as f64),
        emissive: Color::from_hex(c as f64).multiply_scalar(k),
        flat_shading: true,
        ..Material::default()
    })
}

fn yxz(md: &mut Model, o: ObjId, rx: f64, ry: f64) {
    md.graph[o].set_rotation(Euler::new(rx, ry, 0.0, Order::YXZ));
}

fn cyl(rt: f64, rb: f64, h: f64, seg: f64) -> ngc_geo::BufferGeometry {
    cylinder_geometry_with(CylinderParams {
        radius_top: rt,
        radius_bottom: rb,
        height: h,
        radial_segments: seg,
        ..Default::default()
    })
}

/// A hit box: the switch id, the roles that may click it, its box size, its label.
#[derive(Clone, Debug, PartialEq)]
pub struct StationHit {
    pub id: String,
    pub roles: Vec<&'static str>,
    pub mesh: ObjId,
    pub size: [f64; 3],
}

/// What `buildStations` returns.
#[derive(Clone, Debug)]
pub struct Stations {
    pub m60: bool,
    pub hits: Vec<StationHit>,
    /// id -> label (the last label given for an id)
    pub labels: Vec<(String, &'static str)>,
    /// switch handles that move: master, tpower, stab (M60); master, pumps, ramp, vane (M113)
    pub anim: Vec<(&'static str, ObjId)>,
    /// the ready rack's round bases by type (M735, M456, M393)
    pub rack: Vec<(&'static str, Vec<ObjId>)>,
    /// the crew inside (gunner, commander, loader) with the height each sits at
    pub figs: Vec<(&'static str, ObjId, f64)>,
    /// the hover marker on the exterior model (a LineSegments unit box, matrix set per frame)
    pub hover: ObjId,
    pub canvases: Vec<CanvasTex>,
}

/// What `update(o)` reads: the switches (`IN.master` ...), the ready rack's counts, which crewmen are in and whether
/// each rides head out ('up').
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StationsIn {
    pub master: bool,
    pub power: bool,
    pub stab: bool,
    pub pumps: bool,
    pub ramp: bool,
    pub vane: bool,
    /// `V.racks.readyAmmo` (M735, M456, M393)
    pub ready: [f64; 3],
    /// `crewIn` per figure: None (out), Some(false) (in), Some(true) ('up': head out)
    pub crew_in: [Option<bool>; 3],
}

struct B<'a> {
    md: &'a mut Model,
    st: Stations,
    hit_m: String,
    n: usize,
}

impl B<'_> {
    #[allow(clippy::too_many_arguments)]
    fn hit(&mut self, roles: &str, id: &str, w: f64, h: f64, d: f64, at: [f64; 3], parent: ObjId, label: &'static str) {
        let g = box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() });
        let o = self.md.add_mesh(parent, "", g, &self.hit_m.clone());
        self.md.graph[o].position = Vector3::new(at[0], at[1], at[2]);
        let roles: Vec<&'static str> = roles
            .split(' ')
            .map(|r| match r {
                "driver" => "driver",
                "gunner" => "gunner",
                "loader" => "loader",
                "commander" => "commander",
                _ => "troop",
            })
            .collect();
        self.st.hits.push(StationHit { id: id.to_string(), roles, mesh: o, size: [w, h, d] });
        match self.st.labels.iter_mut().find(|(k, _)| k == id) {
            Some(e) => e.1 = label,
            None => self.st.labels.push((id.to_string(), label)),
        }
    }

    /// `plate(parent, text, w, h, x, y, z, ry, rx, fg, bg)`
    #[allow(clippy::too_many_arguments)]
    fn plate(&mut self, parent: ObjId, text: &str, w: f64, h: f64, at: [f64; 3], ry: f64, rx: f64, fg: &str, bg: &str) {
        self.n += 1;
        let t = CanvasTex {
            key: format!("armorstations.{}:{text}", self.n),
            width: 256,
            height: m::max(16.0, m::round(256.0 * h / w)) as u32,
            recipe: format!("armorstations plate {text:?}: {fg} on {bg}, bold, 0.55 of the height"),
            draw: crate::canvas::Draw::StationPlate { text: text.into(), fg: fg.into(), bg: bg.into() },
        };
        let mat = self.md.add_material(Material {
            kind: MaterialKind::Basic,
            map: Some(t.key.clone()),
            ..Material::default()
        });
        self.st.canvases.push(t);
        let o = self.md.add_mesh(parent, "", plane_geometry(w, h, 1.0, 1.0), &mat);
        self.md.graph[o].position = Vector3::new(at[0], at[1], at[2]);
        yxz(self.md, o, rx, ry);
    }

    fn plate_d(&mut self, parent: ObjId, text: &str, w: f64, h: f64, at: [f64; 3]) {
        self.plate(parent, text, w, h, at, 0.0, 0.0, "#e8e4d0", "#2a2c27");
    }

    /// `toggle(parent, x, y, z, ry, rx)`: returns the bat
    fn toggle(&mut self, parent: ObjId, x: f64, y: f64, z: f64) -> ObjId {
        let g = self.md.add_group(parent, "");
        self.md.graph[g].position = Vector3::new(x, y, z);
        yxz(self.md, g, 0.0, 0.0);
        let base = mm(self.md, 0x222320, 0.3);
        self.md.add_mesh(g, "", bx(0.035, 0.035, 0.008, 0.0, 0.0, 0.004), &base);
        let bat = self.md.add_group(g, "");
        self.md.graph[bat].position.z = 0.008;
        let mut c = cyl(0.004, 0.005, 0.03, 6.0);
        c.translate(0.0, 0.015, 0.0);
        let bm = mm(self.md, 0xb8b8b0, 0.4);
        self.md.add_mesh(bat, "", c, &bm);
        bat
    }

    /// `crewInside(standing)`: added to `parent` (the call sites place it and add it at once)
    fn crew_inside(&mut self, parent: ObjId, standing: bool) -> ObjId {
        let md = &mut *self.md;
        let g = md.add_group(parent, "");
        let cloth = mm(md, 0x4d5236, 0.35);
        let dark = mm(md, 0x3d4129, 0.3);
        let skin = mm(md, 0xc19a76, 0.35);
        let cvc = mm(md, 0x585a3e, 0.3);
        let boot = mm(md, 0x161412, 0.2);
        let hip = if standing { 0.95 } else { 0.08 };
        md.add_mesh(g, "", bx(0.4, 0.55, 0.26, 0.0, hip + 0.32, 0.02), &cloth);
        let mut h = sphere_geometry_with(SphereParams {
            radius: 0.1,
            width_segments: 8.0,
            height_segments: 6.0,
            ..Default::default()
        });
        h.translate(0.0, hip + 0.73, 0.0);
        md.add_mesh(g, "", h, &skin);
        let mut c = sphere_geometry_with(SphereParams {
            radius: 0.135,
            width_segments: 8.0,
            height_segments: 6.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: 0.0,
            theta_length: PI * 0.62,
        });
        c.scale(1.0, 1.0, 1.08);
        c.translate(0.0, hip + 0.75, 0.01);
        md.add_mesh(g, "", c, &cvc);
        for s in [-1.0, 1.0] {
            if standing {
                md.add_mesh(g, "", bx(0.15, 0.9, 0.16, s * 0.1, 0.5, 0.0), &dark);
                md.add_mesh(g, "", bx(0.14, 0.1, 0.26, s * 0.1, 0.05, -0.04), &boot);
            } else {
                md.add_mesh(g, "", bx(0.15, 0.14, 0.44, s * 0.1, 0.07, -0.2), &dark);
                md.add_mesh(g, "", bx(0.14, 0.42, 0.14, s * 0.1, -0.15, -0.4), &dark);
                md.add_mesh(g, "", bx(0.13, 0.1, 0.24, s * 0.1, -0.36, -0.46), &boot);
            }
            let a = md.add_mesh(g, "", bx(0.1, 0.34, 0.11, s * 0.24, hip + 0.38, -0.06), &cloth);
            rot(md, a, |e| e.x = if standing { 0.15 } else { 0.55 });
        }
        md.graph[g].visible = false;
        g
    }
}

/// The interior a station set goes on: its model and the objects buildStations reads.
pub enum InteriorRef<'a> {
    M60(&'a mut TankInterior),
    M113(&'a mut M113Interior),
}

/// `buildStations(interior, model, type)`: everything goes into the interior's model, but the hover marker, which is
/// added to the exterior `model` (its root).
pub fn build_stations(interior: InteriorRef, exterior: &mut Model) -> Stations {
    let (md, m60, troops, panel, driver) = match interior {
        InteriorRef::M60(i) => (&mut i.model, Some((i.gunner, i.commander)), None, i.panel, i.driver),
        InteriorRef::M113(i) => (&mut i.model, None, Some(i.troops), i.panel, i.driver),
    };

    let hit_m = md.add_material(Material { kind: MaterialKind::Basic, visible: false, ..Material::default() });
    let mut b = B {
        md,
        st: Stations {
            m60: m60.is_some(),
            hits: Vec::new(),
            labels: Vec::new(),
            anim: Vec::new(),
            rack: Vec::new(),
            figs: Vec::new(),
            hover: ObjId(0),
            canvases: Vec::new(),
        },
        hit_m,
        n: 0,
    };
    let red = mm(b.md, 0xa01c12, 0.45);
    let dark = mm(b.md, 0x2c2d2a, 0.35);
    let _metal = mm(b.md, 0x8a8c86, 0.4);
    let olive = mm(b.md, 0x4c5236, 0.45);
    let (d, ip) = (driver, panel);
    let rotx = |mut c: ngc_geo::BufferGeometry, x: f64, y: f64, z: f64| {
        c.rotate_x(PI / 2.0);
        c.translate(x, y, z);
        c
    };
    if let Some((gu, cu)) = m60 {
        // ---- driver
        let bat = b.toggle(ip, 0.18, 0.075, 0.0);
        b.st.anim.push(("master", bat));
        b.md.add_mesh(ip, "", rotx(cyl(0.016, 0.016, 0.02, 10.0), 0.21, -0.005, 0.01), &red);
        b.plate_d(ip, "START", 0.05, 0.012, [0.21, -0.035, 0.004]);
        b.hit("driver", "master", 0.06, 0.07, 0.05, [0.18, 0.075, 0.015], ip, "MASTER SWITCH");
        b.hit("driver", "start", 0.05, 0.05, 0.05, [0.21, -0.005, 0.015], ip, "START  -  HOLD UNTIL IT CATCHES");
        b.hit("driver", "halon", 0.2, 0.12, 0.08, [-0.64, 1.22, -1.7], d, "FIXED FIRE EXTINGUISHER  -  PULL (ENGINE)");
        b.hit("driver", "park", 0.12, 0.38, 0.1, [-0.45, 1.0, -1.85], d, "PARKING BRAKE");
        b.hit("driver", "range", 0.12, 0.2, 0.24, [0.32, 1.12, -2.0], d, "RANGE SELECTOR  -  HIGH / LOW");
        b.hit("driver", "dhatch", 0.3, 0.08, 0.14, [0.12, 1.74, -1.86], d, "DRIVER'S HATCH");
        // ---- gunner
        let gz = 0.32;
        let tp = b.md.add_group(gu, "");
        b.md.graph[tp].position = Vector3::new(1.12, 0.74, -0.5 + gz);
        rot(b.md, tp, |e| e.y = -PI / 2.0 + 0.25);
        b.md.add_mesh(tp, "", bx(0.3, 0.14, 0.03, 0.0, 0.0, -0.015), &dark);
        b.plate(tp, "TURRET POWER", 0.12, 0.022, [-0.07, 0.045, 0.002], 0.0, 0.0, "#e8e4d0", "#1c1d1a");
        b.plate(tp, "STAB / POWER", 0.12, 0.022, [0.07, 0.045, 0.002], 0.0, 0.0, "#e8e4d0", "#1c1d1a");
        let t1 = b.toggle(tp, -0.07, -0.015, 0.0);
        let t2 = b.toggle(tp, 0.07, -0.015, 0.0);
        b.st.anim.push(("tpower", t1));
        b.st.anim.push(("stab", t2));
        b.hit("gunner", "tpower", 0.09, 0.09, 0.05, [-0.07, -0.01, 0.02], tp, "TURRET POWER");
        b.hit("gunner", "stab", 0.09, 0.09, 0.05, [0.07, -0.01, 0.02], tp, "STABILISER  -  STAB / POWER");
        let cp = b.md.add_group(gu, "");
        b.md.graph[cp].position = Vector3::new(1.12, 0.48, -0.55 + gz);
        rot(b.md, cp, |e| e.y = -PI / 2.0 + 0.25);
        let cx = |px: f64| (px / 256.0 - 0.5) * 0.4;
        let cy = |py: f64| (0.5 - py / 184.0) * 0.288;
        b.hit("gunner", "lase", 0.3, 0.07, 0.04, [0.0, cy(50.0), 0.02], cp, "RANGE  -  LASE");
        for (i, (id, label)) in [
            ("M735", "AMMUNITION SELECT  -  SABOT"),
            ("M456", "AMMUNITION SELECT  -  HEAT"),
            ("M393", "AMMUNITION SELECT  -  HEP"),
        ]
        .iter()
        .enumerate()
        {
            b.hit(
                "gunner",
                &format!("ammo:{id}"),
                0.07,
                0.06,
                0.04,
                [cx(50.0 + i as f64 * 78.0), cy(102.0), 0.02],
                cp,
                label,
            );
        }
        b.hit(
            "gunner",
            "dump",
            0.06,
            0.06,
            0.04,
            [cx(28.0), cy(152.0), 0.02],
            cp,
            "COMPUTER  -  DUMP (BATTLESIGHT 1200)",
        );
        b.hit("gunner", "tts", 0.06, 0.06, 0.04, [cx(228.0), cy(152.0), 0.02], cp, "SIGHT  -  DAY / THERMAL");
        for (id, x, t) in [("ttsmag", 0.47, "3X/8X"), ("ttspol", 0.63, "WH/BH")] {
            let km = mm(b.md, 0x111111, 0.2);
            b.md.add_mesh(gu, "", rotx(cyl(0.018, 0.018, 0.02, 10.0), x, 0.84, -0.765 + gz), &km);
            b.plate(gu, t, 0.06, 0.014, [x, 0.875, -0.768 + gz], 0.0, 0.0, "#e8e4d0", "#1c1d1a");
            let label = if id == "ttsmag" {
                "THERMAL SIGHT  -  FIELD OF VIEW 3X / 8X"
            } else {
                "THERMAL SIGHT  -  WHITE HOT / BLACK HOT"
            };
            b.hit("gunner", id, 0.06, 0.06, 0.05, [x, 0.85, -0.76 + gz], gu, label);
        }
        // ---- loader: the ready rack's round bases
        let kinds = [
            ["M735", "M735", "M735", "M735", "M456", "M456", "M456"],
            ["M735", "M735", "M735", "M456", "M456", "M393", "M393"],
        ];
        let base_m =
            [("M735", mm(b.md, 0x9aa0a4, 0.45)), ("M456", mm(b.md, 0x9c7a3a, 0.45)), ("M393", mm(b.md, 0x8a6a2a, 0.4))];
        let mut rack: Vec<(&'static str, Vec<ObjId>)> = vec![("M735", vec![]), ("M456", vec![]), ("M393", vec![])];
        for r in 0..2 {
            for k in 0..7 {
                let t = kinds[r][k];
                let mk = base_m.iter().find(|(n, _)| *n == t).unwrap().1.clone();
                let o = b.md.add_mesh(
                    gu,
                    "",
                    rotx(cyl(0.061, 0.061, 0.02, 12.0), -0.6 + k as f64 * 0.2, 0.47 + r as f64 * 0.16, 1.49),
                    &mk,
                );
                rack.iter_mut().find(|(n, _)| *n == t).unwrap().1.push(o);
            }
        }
        b.plate(gu, "SABOT", 0.3, 0.035, [-0.4, 0.73, 1.49], PI, 0.0, "#e8e4d0", "#1c1d1a");
        b.plate(gu, "HEAT", 0.2, 0.035, [0.1, 0.73, 1.49], PI, 0.0, "#e8e4d0", "#1c1d1a");
        b.plate(gu, "HEP", 0.14, 0.035, [0.5, 0.73, 1.49], PI, 0.0, "#e8e4d0", "#1c1d1a");
        for (id, x, w, y, label) in [
            ("M735", -0.3, 0.8, 0.47, "READY RACK  -  SABOT (M735)"),
            ("M735", -0.4, 0.6, 0.63, "READY RACK  -  SABOT (M735)"),
            ("M456", 0.4, 0.6, 0.47, "READY RACK  -  HEAT (M456)"),
            ("M456", 0.1, 0.4, 0.63, "READY RACK  -  HEAT (M456)"),
            ("M393", 0.5, 0.4, 0.63, "READY RACK  -  HEP (M393)"),
        ] {
            b.hit("loader", &format!("rack:{id}"), w, 0.16, 0.14, [x, y, 1.47], gu, label);
        }
        b.hit("loader", "breech", 0.5, 0.5, 0.6, [0.0, 0.38, -0.25], gu, "BREECH  -  RAM THE ROUND");
        b.hit("loader", "lhatch", 0.5, 0.08, 0.5, [-0.62, 0.93, 0.15], gu, "LOADER'S HATCH");
        b.hit("loader", "radio", 0.8, 0.24, 0.3, [0.1, 0.86, 1.78], gu, "AN/VRC-12  -  REPORT TO THE PLATOON");
        b.st.rack = rack;
        // ---- commander (cupola frame)
        b.hit("commander", "chatch", 0.6, 0.06, 0.6, [0.0, 0.4, 0.0], cu, "COMMANDER'S HATCH");
        b.hit(
            "commander",
            "override",
            0.12,
            0.1,
            0.16,
            [0.3, 0.08, -0.24],
            cu,
            "OVERRIDE  -  LAY THE MAIN GUN ON THE CUPOLA",
        );
        b.hit("commander", "can50", 0.18, 0.15, 0.22, [-0.34, 0.3, 0.06], cu, "M85  -  CHANGE THE AMMUNITION CAN");
        b.plate(cu, "OVERRIDE", 0.09, 0.02, [0.3, 0.115, -0.3], 0.0, -0.4, "#e8e4d0", "#5a1410");
        // ---- the crew in the fighting compartment
        let fg = b.crew_inside(gu, false);
        b.md.graph[fg].position = Vector3::new(0.55, -0.17, -0.3);
        let fc = b.crew_inside(gu, false);
        let ce = tank::COMMANDER_EYE_T;
        b.md.graph[fc].position = Vector3::new(ce[0], 0.42, ce[2] + 0.12);
        let fl = b.crew_inside(gu, true);
        b.md.graph[fl].position = Vector3::new(-0.62, -0.6, 0.2);
        rot(b.md, fl, |e| e.y = PI * 0.85);
        b.st.figs = vec![("gunner", fg, -0.17), ("commander", fc, 0.42), ("loader", fl, -0.6)];
    } else {
        // ---- M113 driver
        let t1 = b.toggle(ip, 0.08, -0.135, 0.0);
        let t2 = b.toggle(ip, -0.135, 0.09, 0.0);
        b.st.anim.push(("master", t1));
        b.st.anim.push(("pumps", t2));
        b.md.add_mesh(ip, "", rotx(cyl(0.013, 0.013, 0.02, 10.0), 0.16, -0.135, 0.01), &red);
        b.plate_d(ip, "MASTER", 0.05, 0.011, [0.08, -0.155, 0.004]);
        b.plate_d(ip, "START", 0.05, 0.011, [0.16, -0.155, 0.004]);
        b.plate_d(ip, "BILGE", 0.05, 0.012, [-0.135, 0.06, 0.004]);
        b.hit("driver", "master", 0.05, 0.06, 0.05, [0.08, -0.14, 0.015], ip, "MASTER SWITCH");
        b.hit("driver", "start", 0.05, 0.05, 0.05, [0.16, -0.14, 0.015], ip, "START  -  HOLD UNTIL IT CATCHES");
        b.hit("driver", "pumps", 0.06, 0.06, 0.05, [-0.135, 0.09, 0.015], ip, "BILGE PUMPS");
        let lw = b.md.add_group(d, "");
        b.md.graph[lw].position = Vector3::new(-1.17, 1.1, -1.55);
        rot(b.md, lw, |e| e.y = PI / 2.0);
        b.md.add_mesh(lw, "", bx(0.34, 0.16, 0.03, 0.0, 0.0, -0.015), &dark);
        b.plate_d(lw, "RAMP", 0.1, 0.022, [-0.08, 0.05, 0.002]);
        b.plate_d(lw, "VANE", 0.1, 0.022, [0.08, 0.05, 0.002]);
        let t3 = b.toggle(lw, -0.08, -0.02, 0.0);
        let t4 = b.toggle(lw, 0.08, -0.02, 0.0);
        b.st.anim.push(("ramp", t3));
        b.st.anim.push(("vane", t4));
        b.hit("driver", "ramp", 0.1, 0.1, 0.05, [-0.08, -0.01, 0.02], lw, "RAMP  -  RAISE / LOWER");
        b.hit("driver", "vane", 0.1, 0.1, 0.05, [0.08, -0.01, 0.02], lw, "TRIM VANE");
        b.md.add_mesh(d, "", bx(0.05, 0.08, 0.04, -1.15, 0.95, -1.25), &red);
        b.hit("driver", "halon", 0.1, 0.12, 0.1, [-1.15, 0.95, -1.25], d, "FIRE EXTINGUISHER  -  PULL");
        b.hit("driver", "range", 0.1, 0.28, 0.1, [-0.25, 1.07, -1.75], d, "RANGE SELECTOR  -  1-3 / 1-2");
        b.hit("driver", "dhatch", 0.44, 0.06, 0.44, [-0.62, 1.82, -1.35], d, "DRIVER'S HATCH");
        b.hit("driver", "park", 0.12, 0.2, 0.1, [-0.46, 1.25, -1.95], d, "PARKING BRAKE (LATERALS LATCHED)");
        // ---- the troop compartment: the commander inside, the squad
        let c = troops.unwrap();
        b.hit("commander troop", "radio", 0.5, 0.35, 0.32, [0.75, 1.55, -0.68], c, "AN/VRC-46  -  REPORT");
        b.hit("commander", "can50", 0.3, 0.22, 0.2, [-0.3, 1.6, -0.62], c, "M2  -  NEW AMMUNITION BOX");
        b.md.add_mesh(c, "", bx(0.28, 0.18, 0.12, -0.3, 1.6, -0.62), &olive);
        b.hit("commander troop", "ramp", 0.7, 0.5, 0.2, [0.3, 1.0, 2.6], c, "RAMP  -  RAISE / LOWER");
        b.hit("troop", "cargo", 1.0, 0.08, 0.9, [0.0, 1.78, 1.35], c, "CARGO HATCH");
        b.hit("commander", "chatch", 0.6, 0.06, 0.6, [0.06, 2.1, -0.95], c, "COMMANDER'S HATCH");
    }
    let mut st = b.st;

    // the hover marker on the exterior model
    let hm = exterior.add_material(Material {
        kind: MaterialKind::Line,
        color: Color::from_hex(0xffd040 as f64),
        depth_test: false,
        transparent: true,
        ..Material::default()
    });
    let e = edges_geometry(&box_geometry_with(BoxParams::default()), 1.0);
    let root = exterior.root;
    let hov = exterior.add_mesh(root, "", e, &hm);
    exterior.scene.meshes.get_mut(&hov).unwrap().render_order = 9.0;
    exterior.graph[hov].visible = false;
    exterior.graph[hov].matrix_auto_update = false;
    st.hover = hov;
    st
}

impl Stations {
    /// `labelOf(id)`
    pub fn label_of(&self, id: &str) -> String {
        match self.labels.iter().find(|(k, _)| k == id) {
            Some((_, l)) => l.to_string(),
            None => id.to_uppercase(),
        }
    }

    /// `hitsFor(role)`: the hit boxes a crewman in that role may click, in the order they were made.
    pub fn hits_for(&self, role: &str) -> Vec<&StationHit> {
        self.hits.iter().filter(|h| h.roles.contains(&role)).collect()
    }

    /// `update(o)`, without the hover marker (its matrix is the program's: the inverse of the exterior root's world
    /// matrix times the hit's world matrix times the hit's size as a scale): the switch bats (on: rotation.x -0.5,
    /// off 0.5), the ready rack's bases shown up to each count, the crew inside (shown when in, 0.55 m up when head
    /// out).
    pub fn update(&self, md: &mut Model, i: &StationsIn) {
        let set = |md: &mut Model, k: &str, on: bool| {
            if let Some((_, bat)) = self.anim.iter().find(|(n, _)| *n == k) {
                rot(md, *bat, |e| e.x = if on { -0.5 } else { 0.5 });
            }
        };
        set(md, "master", i.master);
        if self.m60 {
            set(md, "tpower", i.power);
            set(md, "stab", i.stab);
            for (k, (_, bases)) in self.rack.iter().enumerate() {
                for (j, &b) in bases.iter().enumerate() {
                    md.graph[b].visible = (j as f64) < i.ready[k];
                }
            }
        } else {
            set(md, "pumps", i.pumps);
            set(md, "ramp", i.ramp);
            set(md, "vane", i.vane);
        }
        for (k, &(_, f, y0)) in self.figs.iter().enumerate() {
            let c = i.crew_in[k];
            md.graph[f].visible = c.is_some();
            if let Some(up) = c {
                md.graph[f].position.y = y0 + if up { 0.55 } else { 0.0 };
            }
        }
    }

    /// The hover marker's matrix for a hit (`hov.matrix`): `inverse(root world) * hit world * scale(size)`.
    pub fn hover_matrix(root_world: &Matrix4, hit_world: &Matrix4, size: [f64; 3]) -> Matrix4 {
        root_world.invert().multiply(hit_world).multiply(&Matrix4::make_scale(size[0], size[1], size[2]))
    }
}
