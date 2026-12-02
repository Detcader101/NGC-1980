//! `game/js/units/placeholder/boxcarmodel.js`: the FOUNDATION placeholder TEST CAR (an open quarter-ton box at the
//! M151's size) with steering, rolling wheels and a driver figure of its own (boxes and a half sphere); `animate`.
//! Frame: x right, y up, -z forward, origin on the ground between the axles.

use crate::{pos, rot};
use ngc_core::three::{Color, ObjId};
use ngc_geo::primitives::{
    BoxParams, CylinderParams, SphereParams, box_geometry_with, circle_geometry, cylinder_geometry_with,
    sphere_geometry_with, torus_geometry,
};
use ngc_geo::{Material, MaterialKind, Model};
use std::f64::consts::PI;

/// boxcar.js `BOXCAR`: the dimensions the model reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxcarDims {
    pub l: f64,
    pub w: f64,
    pub h: f64,
    pub wb: f64,
    pub track: f64,
    pub ride: f64,
}

/// `BOXCAR` (boxcar.js)
pub const BOXCAR: BoxcarDims = BoxcarDims { l: 3.37, w: 1.63, h: 1.8, wb: 2.16, track: 1.34, ride: 0.42 };

/// What `animate(s, dt, opts)` reads: speed, steer, sunk and the water depth (`s`), the driver in, first person.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoxcarLook {
    pub v: f64,
    pub steer: f64,
    pub sunk: bool,
    pub water: f64,
    pub driver_in: bool,
    pub first_person: bool,
}

/// What `buildBoxCarMesh` returns.
#[derive(Clone, Debug)]
pub struct Boxcar {
    pub model: Model,
    pub dims: BoxcarDims,
    pub body: ObjId,
    pub driver: ObjId,
    pub wheel: ObjId,
    /// (hub, spin, front)
    pub wheels: Vec<(ObjId, ObjId, bool)>,
    /// the wheels' roll angle (module state of the closure)
    pub roll: f64,
}

fn lm(md: &mut Model, c: u32, transparent: bool, opacity: f64) -> String {
    md.add_material(Material {
        kind: MaterialKind::Lambert,
        color: Color::from_hex(c as f64),
        flat_shading: true,
        transparent,
        opacity,
        ..Material::default()
    })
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

/// `buildBoxCarMesh(P = BOXCAR)`
pub fn build_boxcar_mesh(p: BoxcarDims) -> Boxcar {
    let mut md = Model::new();
    let g = md.root;
    let od = lm(&mut md, 0x4b5233, false, 1.0);
    let dark = lm(&mut md, 0x23251d, false, 1.0);
    let tyre = lm(&mut md, 0x1b1b1b, false, 1.0);
    let white = lm(&mut md, 0xd8d8cc, false, 1.0);
    let glass = lm(&mut md, 0x8fa7b0, true, 0.35);
    let body = md.add_group(g, "");
    let bx = |md: &mut Model, w: f64, h: f64, d: f64, key: &str, x: f64, y: f64, z: f64, parent: ObjId| {
        let o = md.add_mesh(
            parent,
            "",
            box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() }),
            key,
        );
        pos(md, o, x, y, z);
        o
    };
    let (r, base) = (0.36, p.ride);
    bx(&mut md, p.w - 0.08, 0.5, p.l - 0.3, &od, 0.0, base + 0.25, 0.05, body);
    bx(&mut md, p.w - 0.1, 0.32, 0.95, &od, 0.0, base + 0.64, -p.l / 2.0 + 0.6, body);
    bx(&mut md, p.w - 0.2, 0.36, 0.08, &dark, 0.0, base + 0.44, -p.l / 2.0 + 0.1, body);
    for s in [-1.0, 1.0] {
        bx(&mut md, 0.3, 0.06, 0.95, &od, s * (p.w / 2.0 - 0.05), base + 0.55, -p.l / 2.0 + 0.55, body);
        bx(&mut md, 0.3, 0.06, 0.7, &od, s * (p.w / 2.0 - 0.05), base + 0.52, p.l / 2.0 - 0.45, body);
        bx(&mut md, 0.14, 0.14, 0.04, &white, s * 0.5, base + 0.55, -p.l / 2.0 + 0.08, body);
    }
    bx(&mut md, p.w - 0.15, 0.48, 0.04, &glass, 0.0, base + 1.05, -p.l / 2.0 + 1.12, body);
    bx(&mut md, p.w - 0.12, 0.05, 0.06, &od, 0.0, base + 1.3, -p.l / 2.0 + 1.12, body);
    for s in [-1.0, 1.0] {
        bx(&mut md, 0.05, 0.5, 0.06, &od, s * (p.w / 2.0 - 0.08), base + 1.05, -p.l / 2.0 + 1.12, body);
    }
    for s in [-1.0, 1.0] {
        bx(&mut md, 0.5, 0.1, 0.5, &dark, s * 0.38, base + 0.62, 0.05, body);
        bx(&mut md, 0.5, 0.5, 0.08, &dark, s * 0.38, base + 0.85, 0.32, body);
    }
    bx(&mut md, p.w - 0.1, 0.1, 0.6, &dark, 0.0, base + 0.62, 0.95, body);
    let spare = md.add_mesh(body, "", cyl(r, r, 0.22, 12.0), &tyre);
    rot(&mut md, spare, |e| e.x = PI / 2.0);
    pos(&mut md, spare, 0.35, base + 0.6, p.l / 2.0 + 0.08);
    let star = md.add_mesh(body, "", circle_geometry(0.22, 5.0, 0.0, 2.0 * PI), &white);
    rot(&mut md, star, |e| e.x = -PI / 2.0);
    pos(&mut md, star, 0.0, base + 0.805, -p.l / 2.0 + 0.6);
    bx(&mut md, 0.6, 0.12, 0.01, &white, 0.0, base + 0.35, p.l / 2.0 + 0.205, body);
    let ant = md.add_mesh(body, "", cyl(0.01, 0.015, 2.4, 4.0), &dark);
    pos(&mut md, ant, -p.w / 2.0 + 0.1, base + 1.7, p.l / 2.0 - 0.2);
    let drv = md.add_group(body, "");
    pos(&mut md, drv, -0.38, base + 0.68, 0.0);
    let k = lm(&mut md, 0x59603f, false, 1.0);
    bx(&mut md, 0.36, 0.5, 0.24, &k, 0.0, 0.3, 0.0, drv);
    let k = lm(&mut md, 0xc09272, false, 1.0);
    bx(&mut md, 0.18, 0.2, 0.2, &k, 0.0, 0.65, -0.02, drv);
    let k = lm(&mut md, 0x4c5634, false, 1.0);
    let hel = md.add_mesh(
        drv,
        "",
        sphere_geometry_with(SphereParams {
            radius: 0.15,
            width_segments: 8.0,
            height_segments: 4.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: 0.0,
            theta_length: PI / 2.0,
        }),
        &k,
    );
    pos(&mut md, hel, 0.0, 0.72, -0.02);
    let sw = md.add_mesh(body, "", torus_geometry(0.17, 0.018, 4.0, 14.0, 2.0 * PI), &dark);
    pos(&mut md, sw, -0.38, base + 1.0, -0.42);
    rot(&mut md, sw, |e| e.x = -1.0);
    let corners = [
        [-p.track / 2.0, -p.wb / 2.0],
        [p.track / 2.0, -p.wb / 2.0],
        [-p.track / 2.0, p.wb / 2.0],
        [p.track / 2.0, p.wb / 2.0],
    ];
    let wheels = corners
        .iter()
        .enumerate()
        .map(|(i, &[x, z])| {
            let hub = md.add_group(g, "");
            pos(&mut md, hub, x, r, z);
            let spin = md.add_group(hub, "");
            let t = md.add_mesh(spin, "", cyl(r, r, 0.24, 14.0), &tyre);
            rot(&mut md, t, |e| e.z = PI / 2.0);
            let rim = md.add_mesh(spin, "", cyl(r * 0.55, r * 0.55, 0.25, 8.0), &od);
            rot(&mut md, rim, |e| e.z = PI / 2.0);
            (hub, spin, i < 2)
        })
        .collect();

    Boxcar { model: md, dims: p, body, driver: drv, wheel: sw, wheels, roll: 0.0 }
}

impl Boxcar {
    /// `animate(s, dt, opts)`: the wheels roll (the angle accumulated) and the front ones steer, the steering wheel
    /// turns, the driver shown when in and not in first person, the body hidden once sunk deeper than 1.4 x its height.
    pub fn animate(&mut self, s: &BoxcarLook, dt: f64) {
        let md = &mut self.model;
        self.roll += s.v * dt / 0.36;
        for &(hub, spin, front) in &self.wheels {
            let roll = self.roll;
            rot(md, spin, |e| e.x = -roll);
            rot(md, hub, |e| e.y = if front { -s.steer } else { 0.0 });
        }
        rot(md, self.wheel, |e| e.z = s.steer * 3.0);
        md.graph[self.driver].visible = s.driver_in && !s.first_person;
        md.graph[self.body].visible = !s.sunk || s.water < self.dims.h * 1.4;
    }
}
