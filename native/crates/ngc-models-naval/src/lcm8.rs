//! `game/js/units/armor/lcm8.js` `buildLCM8Mesh` (the LCM-8 "Mike boat", one model for both delivery systems) with
//! `units/wheeled/lcm8model.js` (the truck delivery's adapter over it), and `lcmDeck` (the deck the cargo rides on).
//!
//! Frame: x starboard, y up from the waterline, z aft (bow, the ramp, at -z). The coxswain and the two deckhands are
//! built in this file from boxes and spheres (not the figure kit), so they are ported as geometry.

use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, ObjId, Quaternion, Vector3};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry};
use ngc_geo::gamemats::{self, Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    BoxParams, SphereParams, box_geometry_with, cylinder_geometry, plane_geometry, sphere_geometry_with, torus_geometry,
};
use ngc_geo::{BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// `LCM8`
pub mod dims {
    pub const L: f64 = 22.43;
    pub const B: f64 = 6.42;
    pub const DRAFT: f64 = 1.5;
    pub const SPEED: f64 = 4.6;
    pub const SPEED_LIGHT: f64 = 6.2;
    /// `WELL`: half width, from the ramp hinge aft, floor height
    pub const WELL_X: f64 = 2.25;
    pub const WELL_Z0: f64 = -9.6;
    pub const WELL_Z1: f64 = 3.4;
    pub const WELL_Y: f64 = 0.4;
    pub const GUNWALE: f64 = 2.25;
    pub const STERN_DECK: f64 = 2.3;
    pub const BOW: f64 = -10.6;
    pub const STERN: f64 = 11.2;
    /// `PILOTHOUSE`
    pub const PH_Z: f64 = 6.4;
    pub const PH_W: f64 = 2.9;
    pub const PH_D: f64 = 2.5;
    pub const PH_ROOF: f64 = 1.56;
    /// `RAMP`: length, half width, angles from horizontal (rad)
    pub const RAMP_LEN: f64 = 3.7;
    pub const RAMP_HW: f64 = 2.2;
    pub const RAMP_UP: f64 = 1.42;
    pub const RAMP_DOWN: f64 = -0.42;
}
use dims::*;

/// `lcmDeck(lx, lz, ramp)`: the deck under (lx, lz), or -1e9 off the boat; `ramp` the ramp's angle (+ raised).
pub fn lcm_deck(lx: f64, lz: f64, ramp: f64) -> f64 {
    let ax = lx.abs();
    if lz > STERN || ax > B / 2.0 {
        return -1e9;
    }
    if ax < PH_W / 2.0 && (lz - PH_Z).abs() < PH_D / 2.0 {
        return STERN_DECK + PH_ROOF;
    }
    if lz >= WELL_Z0 && lz <= WELL_Z1 && ax <= WELL_X {
        return WELL_Y;
    }
    if lz > WELL_Z1 {
        return if lz < WELL_Z1 + 0.5 { STERN_DECK + 0.6 } else { STERN_DECK };
    }
    if ax > WELL_X && lz >= BOW {
        return GUNWALE;
    }
    if lz < WELL_Z0 && ax <= RAMP_HW {
        let c = m::cos(ramp);
        let s = m::sin(ramp);
        let along = WELL_Z0 - lz;
        if c < 0.2 {
            return if along < 0.35 { WELL_Y + RAMP_LEN * s } else { -1e9 };
        }
        if along > RAMP_LEN * c {
            return -1e9;
        }
        return WELL_Y + along * s / c;
    }
    if lz >= BOW && lz < WELL_Z0 {
        return GUNWALE;
    }
    -1e9
}

/// `M(c, k = 0)`: landing-craft paint (RenderKit hull role) or, with `k`, a lamp glowing at k of its colour.
fn paint(c: u32, k: f64) -> Material {
    let mut mm = gamemats::pbr(
        || unreachable!("RenderKit surface is on"),
        Some(c),
        &Opts { flat_shading: Some(true), rk: Rk::Role(if k != 0.0 { "lamp" } else { "hull" }), ..Opts::default() },
        "paint",
        None,
    );
    // `emissive: new THREE.Color(c).multiplyScalar(k)` (a Color, not a hex)
    mm.emissive = Color::from_hex(c as f64).multiply_scalar(k);
    mm
}

fn bx(w: f64, h: f64, d: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    let mut g = box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() });
    g.translate(x, y, z);
    g
}

/// The LCM-8 as built: its group and the parts `animate` moves.
pub struct Lcm8 {
    pub model: Model,
    /// the ramp (rotation.x = the angle from horizontal)
    pub ramp: ObjId,
    pub flag: ObjId,
    pub coxswain: ObjId,
    pub kedge: ObjId,
    pub hands: [ObjId; 2],
    pub wheelhouse: ObjId,
    /// the two ramp wires, re-laid every frame from the sheaves to the ramp's corner eyes
    pub cables: [ObjId; 2],
    pub sheaves: [Vector3; 2],
    /// `opts.num` (`|| "8-41"`): the hull number both bows' canvases show ([`draw_num`], [`Lcm8::draw_canvas`])
    pub num_text: String,
    /// lcm8model.js's adapter: k (0 up .. 1 down)
    pub k: f64,
}

/// What `animate(o)` reads: the ramp angle (None: raised) and whether the kedge anchor is out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LcmLook {
    pub ramp: Option<f64>,
    pub anchor_out: bool,
}

/// `buildLCM8Mesh(opts)` (`opts.num`: the hull number).
pub fn build_lcm8(num: Option<&str>) -> Lcm8 {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "LCM-8".into();
    let mut n = 0usize;
    let mut mat = |md: &mut Model, c: u32, k: f64| -> String {
        let mut mm = paint(c, k);
        mm.key = format!("m{n}");
        n += 1;
        md.add_material(mm)
    };
    let grey = mat(&mut md, 0x7d858b, 0.0);
    let dgrey = mat(&mut md, 0x5b6166, 0.0);
    let deck_m = mat(&mut md, 0x4e5458, 0.0);
    let black = mat(&mut md, 0x1e2022, 0.0);
    let boot = mat(&mut md, 0x24272a, 0.0);
    let _red = mat(&mut md, 0x7a2a22, 0.0);
    let white = mat(&mut md, 0xd8d8d0, 0.2);
    let rust = mat(&mut md, 0x6a4a34, 0.0);
    let rubber = mat(&mut md, 0x161616, 0.0);
    let glass = mat(&mut md, 0x2a3a44, 0.15);
    let canvas = mat(&mut md, 0x5d6450, 0.0);
    let add = |md: &mut Model, geo: BufferGeometry, key: &str, p: ObjId| md.add_mesh(p, "", geo, key);
    let hb = B / 2.0;
    // ---- hull: a U section extruded, the bow rake below the ramp
    {
        let wi = WELL_X + 0.12;
        let pts = [
            [-hb + 0.35, -1.3],
            [hb - 0.35, -1.3],
            [hb, -0.55],
            [hb, GUNWALE],
            [wi, GUNWALE],
            [wi, WELL_Y - 0.12],
            [-wi, WELL_Y - 0.12],
            [-wi, GUNWALE],
            [-hb, GUNWALE],
            [-hb, -0.55],
        ];
        let mut shape = Shape::new();
        shape.move_to(pts[0][0], pts[0][1]);
        for p in &pts[1..] {
            shape.line_to(p[0], p[1]);
        }
        shape.close_path();
        let mut hull = extrude_geometry(
            &[&shape],
            &ExtrudeOptions { depth: STERN - (BOW + 1.2), bevel_enabled: false, ..Default::default() },
        );
        hull.translate(0.0, 0.0, BOW + 1.2);
        add(&mut md, hull, &grey, g);
        let v = [
            -hb,
            GUNWALE,
            BOW + 1.2,
            hb,
            GUNWALE,
            BOW + 1.2,
            hb - 0.3,
            -1.3,
            BOW + 1.2,
            -hb + 0.3,
            -1.3,
            BOW + 1.2,
            -hb,
            GUNWALE * 0.3,
            BOW,
            hb,
            GUNWALE * 0.3,
            BOW,
        ];
        let mut rake = BufferGeometry::new();
        rake.set_attribute("position", BufferAttribute::from_f64(&v, 3));
        rake.set_index(vec![0, 4, 3, 3, 4, 5, 3, 5, 2, 1, 2, 5, 0, 1, 5, 0, 5, 4]);
        rake.compute_vertex_normals();
        add(&mut md, rake, &grey, g);
        md.material_mut(&grey).unwrap().side = Side::Double; // `.material.side = DoubleSide`: the shared grey
    }
    add(&mut md, bx(B + 0.02, 0.32, STERN - BOW - 1.2, 0.0, -0.05, (STERN + BOW + 1.2) / 2.0), &boot, g);
    add(
        &mut md,
        bx((WELL_X + 0.12) * 2.0, STERN_DECK - WELL_Y + 0.1, 0.12, 0.0, (STERN_DECK + WELL_Y) / 2.0, STERN - 0.06),
        &grey,
        g,
    );
    // ---- the well
    add(&mut md, bx(WELL_X * 2.0, 0.12, WELL_Z1 - WELL_Z0, 0.0, WELL_Y - 0.06, (WELL_Z0 + WELL_Z1) / 2.0), &deck_m, g);
    for s in [-1.0f64, 1.0] {
        add(
            &mut md,
            bx(
                0.12,
                GUNWALE - WELL_Y,
                WELL_Z1 - WELL_Z0 + 0.6,
                s * (WELL_X + 0.06),
                (GUNWALE + WELL_Y) / 2.0,
                (WELL_Z0 + WELL_Z1) / 2.0 - 0.3,
            ),
            &dgrey,
            g,
        );
        let mut z = WELL_Z0 + 1.0;
        while z < WELL_Z1 {
            add(
                &mut md,
                bx(0.1, GUNWALE - WELL_Y - 0.2, 0.08, s * (WELL_X - 0.01), (GUNWALE + WELL_Y) / 2.0, z),
                &grey,
                g,
            );
            let mut tg = torus_geometry(0.09, 0.02, 4.0, 8.0, PI * 2.0);
            tg.rotate_y(PI / 2.0);
            tg.translate(s * (WELL_X - 0.06), WELL_Y + 0.15, z + 0.8);
            add(&mut md, tg, &black, g);
            z += 1.6;
        }
        add(
            &mut md,
            bx(
                B / 2.0 - WELL_X - 0.12,
                0.08,
                STERN - BOW - 1.3,
                s * (WELL_X + 0.12 + (B / 2.0 - WELL_X - 0.12) / 2.0),
                GUNWALE + 0.02,
                (STERN + BOW + 1.2) / 2.0 + 0.05,
            ),
            &deck_m,
            g,
        );
        let mut z = -7.0;
        while z <= 8.0 {
            let mut tg = torus_geometry(0.32, 0.12, 6.0, 12.0, PI * 2.0);
            tg.rotate_y(PI / 2.0);
            tg.translate(s * (hb + 0.1), 1.2, z);
            add(&mut md, tg, &rubber, g);
            z += 3.5;
        }
        for z in [-9.8, 0.0, 10.4] {
            let mut cg = cylinder_geometry(0.11, 0.13, 0.35, 8.0);
            cg.translate(s * (hb - 0.35), GUNWALE + 0.2, z);
            add(&mut md, cg, &black, g);
        }
    }
    let mut z = WELL_Z0 + 0.6;
    while z < WELL_Z1 {
        add(&mut md, bx(WELL_X * 2.0 - 0.1, 0.03, 0.06, 0.0, WELL_Y + 0.015, z), &grey, g);
        z += 0.55;
    }
    // ---- stern: engine room deck, the coxswain's station, exhausts, mast
    add(&mut md, bx(B - 0.2, 0.15, STERN - WELL_Z1, 0.0, STERN_DECK, (STERN + WELL_Z1) / 2.0), &deck_m, g);
    add(
        &mut md,
        bx(WELL_X * 2.0 + 0.1, STERN_DECK + 0.6 - WELL_Y, 0.2, 0.0, (STERN_DECK + 0.6 + WELL_Y) / 2.0, WELL_Z1 + 0.1),
        &dgrey,
        g,
    );
    let wh = md.add_group(g, "");
    md.graph[wh].position = Vector3::new(0.0, STERN_DECK, PH_Z);
    add(&mut md, bx(2.8, 1.5, 2.4, 0.0, 0.75, 0.0), &grey, wh);
    add(&mut md, bx(PH_W, 0.08, PH_D, 0.0, PH_ROOF - 0.04, 0.0), &deck_m, wh);
    for x in [-0.85, 0.0, 0.85] {
        add(&mut md, bx(0.6, 0.32, 0.04, x, 1.18, -1.21), &glass, wh);
    }
    for s in [-1.0f64, 1.0] {
        add(&mut md, bx(0.04, 0.32, 0.7, s * 1.41, 1.18, -0.4), &glass, wh);
    }
    add(&mut md, bx(0.06, 1.0, 0.7, 0.9, 0.5, 1.21), &dgrey, wh);
    add(&mut md, bx(0.9, 0.55, 0.8, -0.7, 1.8, 0.4), &canvas, wh);
    {
        let mut cg = cylinder_geometry(0.22, 0.22, 0.05, 12.0);
        cg.rotate_x(PI / 2.0);
        cg.translate(0.35, 1.9, -0.05);
        add(&mut md, cg, &black, wh);
    }
    let coxswain = md.add_group(wh, "");
    md.graph[coxswain].position = Vector3::new(0.35, 1.55, 0.35);
    let c1 = mat(&mut md, 0x3c4a6a, 0.0);
    add(&mut md, bx(0.45, 0.5, 0.28, 0.0, 0.25, 0.0), &c1, coxswain);
    let c2 = mat(&mut md, 0xc9a27e, 0.0);
    let mut sg = sphere_geometry_with(SphereParams {
        radius: 0.12,
        width_segments: 8.0,
        height_segments: 6.0,
        ..Default::default()
    });
    sg.translate(0.0, 0.62, 0.0);
    add(&mut md, sg, &c2, coxswain);
    let c3 = mat(&mut md, 0x2a3a54, 0.0);
    let mut cg = cylinder_geometry(0.14, 0.15, 0.1, 10.0);
    cg.translate(0.0, 0.72, 0.0);
    add(&mut md, cg, &c3, coxswain);
    for s in [-1.0f64, 1.0] {
        let mut a = cylinder_geometry(0.13, 0.13, 1.6, 10.0);
        a.translate(s * 2.2, STERN_DECK + 0.8, 8.6);
        add(&mut md, a, &dgrey, g);
        let mut b = cylinder_geometry(0.135, 0.135, 0.3, 10.0);
        b.translate(s * 2.2, STERN_DECK + 1.5, 8.6);
        add(&mut md, b, &black, g);
    }
    {
        let mut cg = cylinder_geometry(0.05, 0.06, 3.2, 6.0);
        cg.translate(0.0, STERN_DECK + 3.1, 6.9);
        add(&mut md, cg, &dgrey, g);
    }
    add(&mut md, bx(0.6, 0.04, 0.04, 0.0, STERN_DECK + 4.2, 6.9), &dgrey, g);
    let sph = |r: f64, ws: f64, hs: f64, x: f64, y: f64, z: f64| {
        let mut s = sphere_geometry_with(SphereParams {
            radius: r,
            width_segments: ws,
            height_segments: hs,
            ..Default::default()
        });
        s.translate(x, y, z);
        s
    };
    add(&mut md, sph(0.06, 6.0, 4.0, 0.0, STERN_DECK + 4.75, 6.9), &white, g);
    let r1 = mat(&mut md, 0xc02020, 0.5);
    add(&mut md, sph(0.05, 6.0, 4.0, -0.3, STERN_DECK + 4.25, 6.9), &r1, g);
    let g1 = mat(&mut md, 0x20a040, 0.5);
    add(&mut md, sph(0.05, 6.0, 4.0, 0.3, STERN_DECK + 4.25, 6.9), &g1, g);
    {
        let mut tg = torus_geometry(0.3, 0.07, 6.0, 14.0, PI * 2.0);
        tg.translate(1.42, STERN_DECK + 0.9, 6.0);
        tg.rotate_y(0.0);
        let k = mat(&mut md, 0xd85a20, 0.0);
        add(&mut md, tg, &k, g);
    }
    let k = mat(&mut md, 0xb0b0a0, 0.0);
    add(&mut md, bx(0.5, 0.06, 0.04, 0.0, STERN_DECK + 0.05, STERN - 0.1), &k, g);
    let k = mat(&mut md, 0x2a3a7a, 0.0);
    let flag = add(&mut md, bx(0.02, 0.35, 0.55, 0.0, STERN_DECK + 2.3, STERN - 0.4), &k, g);
    // rust streaks and the hull number on both bows
    let num_text = num.unwrap_or("8-41").to_string();
    for s in [-1.0f64, 1.0] {
        for [z, h] in [[-8.0, 1.2], [-2.0, 0.9], [4.0, 1.4], [9.0, 0.8]] {
            add(&mut md, bx(0.02, h, 0.12, s * (hb + 0.005), GUNWALE - h / 2.0 - 0.1, z), &rust, g);
        }
        let key = format!("num{}", if s < 0.0 { 0 } else { 1 });
        md.add_material(Material {
            key: key.clone(),
            kind: MaterialKind::Lambert,
            map: Some(format!("lcm8.num.{}", if s < 0.0 { "port" } else { "starboard" })),
            transparent: true,
            ..Material::default()
        });
        let o = add(&mut md, plane_geometry(1.6, 0.6, 1.0, 1.0), &key, g);
        md.graph[o].position = Vector3::new(s * (hb + 0.02), 1.3, -6.5);
        md.graph[o].set_rotation(Euler::xyz(0.0, s * PI / 2.0, 0.0));
    }
    // ---- the bow ramp
    let ramp = md.add_group(g, "");
    md.graph[ramp].position = Vector3::new(0.0, WELL_Y, WELL_Z0);
    let rp = md.add_group(ramp, "");
    add(&mut md, bx(RAMP_HW * 2.0, 0.14, RAMP_LEN, 0.0, 0.07, -RAMP_LEN / 2.0), &grey, rp);
    add(&mut md, bx(RAMP_HW * 2.0, 0.04, RAMP_LEN - 0.2, 0.0, 0.16, -RAMP_LEN / 2.0), &deck_m, rp);
    let mut z = -0.3;
    while z > -RAMP_LEN {
        add(&mut md, bx(RAMP_HW * 2.0 - 0.2, 0.05, 0.05, 0.0, 0.19, z), &black, rp);
        z -= 0.32;
    }
    for s in [-1.0f64, 1.0] {
        add(&mut md, bx(0.14, 0.75, RAMP_LEN, s * (RAMP_HW - 0.07), -0.3, -RAMP_LEN / 2.0), &dgrey, rp);
    }
    add(&mut md, bx(RAMP_HW * 2.0 - 0.3, 0.5, 0.1, 0.0, -0.25, -RAMP_LEN + 0.05), &grey, rp);
    // the ramp gallows and wires
    let mut sheaves = Vec::new();
    let mut cables = Vec::new();
    for s in [-1.0f64, 1.0] {
        let px = s * (WELL_X + 0.45);
        let pz = WELL_Z0 + 0.25;
        let top = GUNWALE + 2.0;
        add(&mut md, bx(0.22, top - GUNWALE, 0.22, px, (top + GUNWALE) / 2.0, pz), &dgrey, g);
        add(&mut md, bx(0.5, 0.12, 0.14, px - s * 0.18, top - 0.1, pz), &dgrey, g);
        let mut cg = cylinder_geometry(0.16, 0.16, 0.08, 12.0);
        cg.rotate_z(PI / 2.0);
        cg.translate(px - s * 0.38, top - 0.1, pz);
        add(&mut md, cg, &black, g);
        sheaves.push(Vector3::new(px - s * 0.38, top - 0.25, pz));
        let cb = add(&mut md, cylinder_geometry(0.018, 0.018, 1.0, 5.0), &black, g);
        cables.push(cb);
    }
    {
        let mut cg = cylinder_geometry(0.28, 0.28, 0.9, 12.0);
        cg.rotate_z(PI / 2.0);
        cg.translate(0.0, STERN_DECK + 0.45, WELL_Z1 + 1.2);
        let k = mat(&mut md, 0x3a3d40, 0.0);
        add(&mut md, cg, &k, g);
    }
    // the stern (kedge) anchor and its winch
    let kedge = md.add_group(g, "");
    md.graph[kedge].position = Vector3::new(1.6, STERN_DECK + 0.2, STERN - 0.5);
    add(&mut md, bx(0.08, 0.08, 1.1, 0.0, 0.0, 0.0), &black, kedge);
    add(&mut md, bx(0.9, 0.06, 0.08, 0.0, 0.0, 0.5), &black, kedge);
    for s in [-1.0f64, 1.0] {
        let f = add(&mut md, bx(0.06, 0.05, 0.6, s * 0.3, 0.0, 0.25), &black, kedge);
        md.graph[f].set_rotation(Euler::xyz(0.0, s * 0.35, 0.0));
    }
    {
        let mut cg = cylinder_geometry(0.22, 0.22, 0.7, 12.0);
        cg.rotate_z(PI / 2.0);
        cg.translate(1.6, STERN_DECK + 0.35, STERN - 2.0);
        let k = mat(&mut md, 0x3a3d40, 0.0);
        add(&mut md, cg, &k, g);
    }
    // two deckhands on the gunwale walkways
    let mut hand = |md: &mut Model, x: f64, z: f64, ry: f64| -> ObjId {
        let d = md.add_group(g, "");
        md.graph[d].position = Vector3::new(x, GUNWALE + 0.05, z);
        md.graph[d].set_rotation(Euler::xyz(0.0, ry, 0.0));
        let k = mat(md, 0x283a5a, 0.0);
        add(md, bx(0.32, 0.8, 0.2, 0.0, 0.4, 0.0), &k, d);
        let k = mat(md, 0xd86a1a, 0.0);
        add(md, bx(0.4, 0.42, 0.3, 0.0, 1.05, 0.0), &k, d);
        let k = mat(md, 0x7f9ab8, 0.0);
        add(md, bx(0.12, 0.45, 0.12, -0.24, 1.0, 0.0), &k, d);
        let k = mat(md, 0x7f9ab8, 0.0);
        add(md, bx(0.12, 0.45, 0.12, 0.24, 1.0, 0.0), &k, d);
        let k = mat(md, 0xc19a76, 0.0);
        add(md, sph(0.1, 8.0, 6.0, 0.0, 1.38, 0.0), &k, d);
        let mut hg = sphere_geometry_with(SphereParams {
            radius: 0.13,
            width_segments: 8.0,
            height_segments: 5.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: 0.0,
            theta_length: PI / 2.0,
        });
        hg.translate(0.0, 1.42, 0.0);
        let k = mat(md, 0x5a5e48, 0.0);
        add(md, hg, &k, d);
        d
    };
    let h0 = hand(&mut md, -2.85, -7.6, 0.2);
    let h1 = hand(&mut md, 2.85, -5.8, -0.3);
    let mut l = Lcm8 {
        model: md,
        ramp: rp,
        flag,
        coxswain,
        kedge,
        hands: [h0, h1],
        wheelhouse: wh,
        cables: [cables[0], cables[1]],
        sheaves: [sheaves[0], sheaves[1]],
        num_text,
        k: 0.0,
    };
    l.animate(&LcmLook::default());
    l
}

/// The hull-number canvases' names, port (made first) then starboard.
pub const NUM_TEXTURES: [&str; 2] = ["lcm8.num.port", "lcm8.num.starboard"];

/// The hull number's canvas (256 x 96, one per bow, both alike): `fillStyle '#e8e8e0'`, `bold 72px Arial`, centred,
/// `fillText(opts.num || '8-41', 128, 74)`.
pub fn draw_num(k: &mut Ctx2d, num: &str) {
    k.set_fill_style("#e8e8e0");
    k.set_font("bold 72px Arial");
    k.set_text_align("center");
    k.fill_text(if num.is_empty() { "8-41" } else { num }, 128.0, 74.0);
}

impl Lcm8 {
    /// The canvas textures the LCM-8's materials name, in creation order: [`NUM_TEXTURES`].
    pub fn canvas_names(&self) -> Vec<String> {
        NUM_TEXTURES.iter().map(|s| s.to_string()).collect()
    }

    /// The named canvas as the JS has it (static: the hull number), or `None`.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        if !NUM_TEXTURES.contains(&name) {
            return None;
        }
        let mut k = Ctx2d::with_measure(256, 96, measure.clone());
        draw_num(&mut k, &self.num_text);
        Some(k.into_tape())
    }

    /// `api.animate(o)`: the ramp to its angle (raised by default), the wires re-laid, the kedge shown unless out.
    pub fn animate(&mut self, o: &LcmLook) {
        let g = &mut self.model.graph;
        let mut e = g[self.ramp].rotation();
        e.x = o.ramp.unwrap_or(RAMP_UP);
        g[self.ramp].set_rotation(e);
        for i in 0..2 {
            let s = if i != 0 { 1.0 } else { -1.0 };
            let a = g[self.ramp].rotation().x;
            let b = Vector3::new(
                s * (RAMP_HW - 0.1),
                WELL_Y + m::sin(a) * (RAMP_LEN - 0.2),
                WELL_Z0 - m::cos(a) * (RAMP_LEN - 0.2),
            );
            let av = self.sheaves[i];
            let d = b.sub(av);
            let l = d.length();
            let c = self.cables[i];
            g[c].position = av.add_scaled_vector(d, 0.5);
            g[c].scale = Vector3::new(1.0, l, 1.0);
            g[c].set_quaternion(Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), d.normalize()));
        }
        g[self.kedge].visible = !o.anchor_out;
    }

    /// lcm8model.js: `ramp.rotation.x = v` (0 up .. -1.32 down) mapped onto the armour model's ramp angle.
    pub fn set_ramp_rotation(&mut self, v: f64) {
        self.k = m::min(1.0, m::max(0.0, -v / 1.32));
        self.animate(&LcmLook { ramp: Some(RAMP_UP + (RAMP_DOWN - RAMP_UP) * self.k), anchor_out: false });
    }

    /// lcm8model.js: `ramp.rotation.x` read back (`-1.32 k`).
    pub fn ramp_rotation(&self) -> f64 {
        -1.32 * self.k
    }
}
