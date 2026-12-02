//! The two ship-borne air-defence mounts of `game/js/units/defence/models.js` that the ships carry (naval/mounts.js
//! `buildPhalanx` / `buildSeaSparrow` wrap them): `buildCIWS` (Mk 15 Phalanx Block 0) and `buildSparrow` (NATO Sea
//! Sparrow GMLS Mk 29), with the part of `units/defence/kit.js` they use: the primitive helpers, the `paint` marker
//! materials and `bake` (every painted mesh merged into its nearest `userData.part` ancestor as one vertex-coloured
//! mesh, weathered per triangle: colour jitter, mud low down, a few chips and rust streaks).
//!
//! Module state kept: `SEED` (models.js: each model's bake seed is `SEED++`, process-wide, so a mount's weathering
//! depends on how many defence models were built before it): a per-thread counter here ([`reset_seed`] for a fresh
//! module).

use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Vector3};
use ngc_geo::gamemats::{self, DETAIL_ARMOR, DetailSpec, Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    BoxParams, CylinderParams, SphereParams, box_geometry_with, cylinder_geometry_with, plane_geometry,
    sphere_geometry_with,
};
use ngc_geo::{Blending, BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};
use std::cell::Cell;
use std::f64::consts::{PI, SQRT_2};

thread_local! {
    static SEED: Cell<u32> = const { Cell::new(1) };
}

/// A fresh module: `SEED = 1`.
pub fn reset_seed() {
    SEED.with(|s| s.set(1));
}

/// `SEED++` (models.js's one counter for every defence model of the process: ngc-models-ground's builders of
/// models.js draw from it too)
pub fn next_seed() -> u32 {
    SEED.with(|s| {
        let v = s.get();
        s.set(v + 1);
        v
    })
}

/// kit.js `paint(hex, wear = 1, { mud = 1, chip = 1 })`: a marker material, never rendered, baked away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub hex: u32,
    pub wear: f64,
    pub mud: f64,
    pub chip: f64,
}

const fn paint(hex: u32, wear: f64, mud: f64, chip: f64) -> Paint {
    Paint { hex, wear, mud, chip }
}

/// models.js `P` (the paints these two mounts use).
pub mod p {
    use super::{Paint, paint};
    pub const STEEL: Paint = paint(0x55585a, 0.8, 1.0, 1.0);
    pub const GUN: Paint = paint(0x232425, 0.5, 0.0, 1.0);
    pub const BLACK: Paint = paint(0x151617, 0.3, 0.0, 1.0);
    pub const HAZE: Paint = paint(0x8a9298, 0.7, 0.2, 1.0);
    pub const WHITE: Paint = paint(0xf4f3ee, 0.5, 0.1, 1.0);
    pub const DECK_GREY: Paint = paint(0x5d646a, 0.6, 0.0, 1.0);
    pub const STENCIL: Paint = paint(0xd8d6c8, 0.2, 0.3, 0.0);
    pub const YELLOW: Paint = paint(0xb89a2a, 0.5, 1.0, 1.0);
}

/// kit.js `BAKED`: painted armour, vertex colours, flat.
pub fn baked_mat() -> Material {
    gamemats::pbr(
        || unreachable!("RenderKit surface is on"),
        None,
        &Opts {
            vertex_colors: Some(true),
            flat_shading: Some(true),
            rk: Rk::Spec { role: Some("armor"), detail: DetailSpec::Preset(DETAIL_ARMOR.dust(0.2).wear(0.06)) },
            ..Opts::default()
        },
        "paint",
        None,
    )
}

/// kit.js `lam(hex, o)`: a flat RenderKit paint.
pub fn lam(hex: u32, emissive: Option<u32>) -> Material {
    gamemats::pbr(
        || unreachable!("RenderKit surface is on"),
        Some(hex),
        &Opts { flat_shading: Some(true), emissive, ..Opts::default() },
        "paint",
        None,
    )
}

/// kit.js `basic(hex, o)`.
pub fn basic(hex: u32) -> Material {
    Material { kind: MaterialKind::Basic, color: Color::from_hex(hex as f64), ..Material::default() }
}

/// The material a helper mesh is made with: a paint (baked away) or a real material (by key).
#[derive(Clone, Copy, Debug)]
pub enum Mat<'a> {
    Paint(Paint),
    Key(&'a str),
}

/// A model under construction with the kit's helpers (meshes with a paint wait in `paints` for the bake).
pub struct DefKit {
    pub model: Model,
    paints: Vec<(ObjId, BufferGeometry, Paint)>,
    parts: Vec<ObjId>,
    /// a counter for unique material keys
    n: usize,
}

impl DefKit {
    pub fn new() -> DefKit {
        DefKit { model: Model::new(), paints: Vec::new(), parts: Vec::new(), n: 0 }
    }

    /// Registers a material under a fresh key (`<prefix><n>`).
    pub fn material(&mut self, prefix: &str, mut mm: Material) -> String {
        mm.key = format!("{prefix}{}", self.n);
        self.n += 1;
        self.model.add_material(mm)
    }

    fn mesh(&mut self, parent: ObjId, mat: Mat, geo: BufferGeometry) -> ObjId {
        match mat {
            Mat::Key(k) => self.model.add_mesh(parent, "", geo, k),
            Mat::Paint(pp) => {
                let o = self.model.add_group(parent, "");
                self.paints.push((o, geo, pp));
                o
            }
        }
    }

    /// `userData.part = true`
    pub fn part(&mut self, o: ObjId) {
        self.parts.push(o);
    }

    /// `box(p, m, w, h, d, x, y, z, rx, ry, rz)`
    #[allow(clippy::too_many_arguments)]
    pub fn bx(
        &mut self,
        p: ObjId,
        mat: Mat,
        w: f64,
        h: f64,
        d: f64,
        x: f64,
        y: f64,
        z: f64,
        rx: f64,
        ry: f64,
        rz: f64,
    ) -> ObjId {
        let o = self.mesh(p, mat, box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() }));
        self.model.graph[o].position = Vector3::new(x, y, z);
        self.model.graph[o].set_rotation(Euler::xyz(rx, ry, rz));
        o
    }

    /// `cyl(p, m, rt, rb, len, x, y, z, axis, seg = 10, open = false)` (axis 'x' | 'y' | 'z')
    #[allow(clippy::too_many_arguments)]
    pub fn cyl(
        &mut self,
        p: ObjId,
        mat: Mat,
        rt: f64,
        rb: f64,
        len: f64,
        x: f64,
        y: f64,
        z: f64,
        axis: char,
        seg: f64,
    ) -> ObjId {
        let mut g = cylinder_geometry_with(CylinderParams {
            radius_top: rt,
            radius_bottom: rb,
            height: len,
            radial_segments: seg,
            height_segments: 1.0,
            open_ended: false,
            ..Default::default()
        });
        if axis == 'x' {
            g.rotate_z(PI / 2.0);
        } else if axis == 'z' {
            g.rotate_x(PI / 2.0);
        }
        let o = self.mesh(p, mat, g);
        self.model.graph[o].position = Vector3::new(x, y, z);
        o
    }

    /// `sphere(p, m, r, x, y, z, ws = 10, hs = 6, phiLen = 2 PI, thLen = PI)`
    #[allow(clippy::too_many_arguments)]
    pub fn sphere(
        &mut self,
        p: ObjId,
        mat: Mat,
        r: f64,
        x: f64,
        y: f64,
        z: f64,
        ws: f64,
        hs: f64,
        phi_len: f64,
        th_len: f64,
    ) -> ObjId {
        let g = sphere_geometry_with(SphereParams {
            radius: r,
            width_segments: ws,
            height_segments: hs,
            phi_start: 0.0,
            phi_length: phi_len,
            theta_start: 0.0,
            theta_length: th_len,
        });
        let o = self.mesh(p, mat, g);
        self.model.graph[o].position = Vector3::new(x, y, z);
        o
    }

    /// `group(p, x, y, z)`
    pub fn group(&mut self, p: ObjId, x: f64, y: f64, z: f64) -> ObjId {
        let g = self.model.add_group(p, "");
        self.model.graph[g].position = Vector3::new(x, y, z);
        g
    }

    /// A mesh with a real material (`new THREE.Mesh(geo, m)`, added to `p`).
    pub fn add(&mut self, p: ObjId, mat: Mat, geo: BufferGeometry) -> ObjId {
        self.mesh(p, mat, geo)
    }

    /// kit.js `bake(root, { seed, ground = 0, mudH = 0.9 })` (not smooth): every paint mesh into its part, removed.
    /// The baked material is registered under `baked_key` (kit.js `BAKED`, one object for every model).
    pub fn bake(&mut self, seed: f64, ground: f64, mud_h: f64, baked_key: &str) {
        let mut s = seed * 9301.0 + 49297.0;
        let mut rnd = || {
            s = (s * 9301.0 + 49297.0) % 233280.0;
            s / 233280.0
        };
        let root = self.model.root;
        self.model.graph.update_matrix_world(root, true);
        let inv = self.model.graph[root].matrix_world.invert();
        // parts in traverse order (the root first)
        let order = self.model.graph.subtree(root);
        let parts: Vec<ObjId> = order.iter().copied().filter(|&o| o == root || self.parts.contains(&o)).collect();
        let mut acc: Vec<(Vec<f64>, Vec<f64>)> = vec![(Vec::new(), Vec::new()); parts.len()];
        let paint_of = |o: ObjId| self.paints.iter().position(|(q, _, _)| *q == o);
        let mut owners: Vec<(usize, usize)> = Vec::new(); // (paint index, part index)
        for &o in &order {
            let Some(pi) = paint_of(o) else { continue };
            let mut a = self.model.graph[o].parent();
            while let Some(aa) = a {
                if let Some(k) = parts.iter().position(|&q| q == aa) {
                    owners.push((pi, k));
                    break;
                }
                a = self.model.graph[aa].parent();
            }
        }
        let mud_c = Color::from_hex(0x4f4232 as f64);
        let rust = Color::from_hex(0x6a3a22 as f64);
        let chip = Color::from_hex(0xb8b4a8 as f64);
        for &(pi, k) in &owners {
            let (o, ref geo, ud) = self.paints[pi];
            let base = Color::from_hex(ud.hex as f64);
            let mut g = if geo.index.is_some() { geo.to_non_indexed() } else { geo.clone() };
            let a = parts[k];
            self.model.graph.update_matrix_world(a, true);
            let to_part = Matrix4::multiply_matrices(
                &self.model.graph[a].matrix_world.invert(),
                &self.model.graph[o].matrix_world,
            );
            let to_root = Matrix4::multiply_matrices(&inv, &self.model.graph[o].matrix_world);
            let mut gp = g.clone();
            g.apply_matrix4(&to_part);
            gp.apply_matrix4(&to_root);
            let q = g.position();
            let r = gp.position();
            let (pos, col) = &mut acc[k];
            let mut i = 0;
            while i < q.count() {
                let yc = (r.get_y(i) + r.get_y(i + 1) + r.get_y(i + 2)) / 3.0 - ground;
                let mut c = base.multiply_scalar(1.0 + (rnd() - 0.5) * 0.12 * ud.wear);
                let mud = m::min(1.0, m::max(0.0, (mud_h - yc) / mud_h)) * 0.55 * ud.mud * ud.wear;
                if mud > 0.0 {
                    c = c.lerp(mud_c, mud);
                }
                let roll = rnd();
                if roll < 0.05 * ud.chip * ud.wear {
                    c = c.lerp(chip, 0.18);
                } else if roll > 1.0 - 0.04 * ud.chip * ud.wear {
                    c = c.lerp(rust, 0.3);
                }
                for kk in 0..3 {
                    pos.push(q.get_x(i + kk));
                    pos.push(q.get_y(i + kk));
                    pos.push(q.get_z(i + kk));
                    col.push(c.r);
                    col.push(c.g);
                    col.push(c.b);
                }
                i += 3;
            }
            self.model.graph.remove_from_parent(o);
        }
        for (k, &a) in parts.iter().enumerate() {
            let (pos, col) = &acc[k];
            if pos.is_empty() {
                continue;
            }
            if self.model.material(baked_key).is_none() {
                let mut b = baked_mat();
                b.key = baked_key.to_string();
                self.model.add_material(b);
            }
            let mut g = BufferGeometry::new();
            g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
            g.set_attribute("color", BufferAttribute::from_f64(col, 3));
            g.compute_vertex_normals();
            g.compute_bounding_sphere();
            self.model.add_mesh(a, "baked", g, baked_key);
        }
        self.paints.clear();
    }
}

impl Default for DefKit {
    fn default() -> Self {
        DefKit::new()
    }
}

/// models.js `teamMat(side)`.
pub fn team_mat(side: u8) -> Material {
    let hex = match side {
        1 => 0x33bbff,
        2 => 0xff3322,
        _ => 0xc8c8bc,
    };
    lam(
        hex,
        Some(if side == 1 {
            0x0a2a44
        } else if side == 2 {
            0x440a06
        } else {
            0x222222
        }),
    )
}

/// A defence model as the ships use it (models.js userData): the turning group, the elevating group, the spinning
/// barrel clusters, the muzzles (pitch frame), the missile cells (cover object, launch point in the pitch frame), the
/// tell lamp, the muzzle flashes (hidden), the team material's key, the height.
pub struct DefMount {
    pub model: Model,
    pub kind: &'static str,
    pub yaw: ObjId,
    pub pitch: ObjId,
    pub spin: Vec<ObjId>,
    pub muzzles: Vec<Vector3>,
    pub cells: Vec<(ObjId, Vector3)>,
    pub lamp: ObjId,
    pub flashes: Vec<ObjId>,
    pub team: String,
    pub h: f64,
}

/// `flash(p, x, y, z, s)`: two crossed quads and a star, hidden until a round goes.
fn flash(k: &mut DefKit, p: ObjId, x: f64, y: f64, z: f64, s: f64) -> ObjId {
    let g = k.group(p, x, y, z);
    let mut sh = Shape::new();
    for i in 0..12 {
        let a = i as f64 / 12.0 * PI * 2.0;
        let r = (if i % 2 != 0 { 0.18 } else { 0.5 }) * s;
        if i == 0 {
            sh.move_to(m::cos(a) * r, m::sin(a) * r);
        } else {
            sh.line_to(m::cos(a) * r, m::sin(a) * r);
        }
    }
    let fm = k.material(
        "flash",
        Material {
            kind: MaterialKind::Basic,
            color: Color::from_hex(0xffd890 as f64),
            transparent: true,
            opacity: 0.95,
            blending: Blending::Additive,
            depth_write: false,
            side: Side::Double,
            ..Material::default()
        },
    );
    k.add(g, Mat::Key(&fm), ngc_geo::extrude::shape_geometry(&sh, 12));
    for ry in [0.0, PI / 2.0] {
        let mut geo = plane_geometry(0.5 * s, 1.6 * s, 1.0, 1.0);
        geo.rotate_x(PI / 2.0);
        geo.translate(0.0, 0.0, -0.7 * s);
        let q = k.add(g, Mat::Key(&fm), geo);
        k.model.graph[q].set_rotation(Euler::xyz(0.0, 0.0, ry));
    }
    k.model.graph[g].visible = false;
    g
}

/// `rotary(p, len, rb, rc, { clamps, housing })`: a six-barrel cluster along -z; returns the spinning group.
fn rotary(k: &mut DefKit, p: ObjId, len: f64, rb: f64, rc: f64, clamps: usize, housing: f64) -> ObjId {
    use Mat::Paint as Pt;
    let sp = k.group(p, 0.0, 0.0, 0.0);
    k.part(sp);
    for i in 0..6 {
        let a = i as f64 / 6.0 * PI * 2.0;
        k.cyl(sp, Pt(p::GUN), rb, rb * 1.15, len, m::cos(a) * rc, m::sin(a) * rc, -len / 2.0, 'z', 6.0);
    }
    for kk in 0..clamps {
        let r = rc + rb * 1.6;
        k.cyl(sp, Pt(p::STEEL), r, r, 0.06, 0.0, 0.0, -len * (kk + 1) as f64 / (clamps + 1) as f64, 'z', 10.0);
    }
    let r = rc + rb * 1.2;
    k.cyl(sp, Pt(p::GUN), r, r, 0.05, 0.0, 0.0, -len + 0.06, 'z', 10.0); // muzzle clamp
    k.cyl(p, Pt(p::GUN), housing, housing, 0.5, 0.0, 0.0, 0.2, 'z', 10.0); // the rotor housing (does not spin)
    sp
}

/// The team material: the caller's (naval/mounts.js `adopt`: `team` replaces the model's own) or `teamMat(side)`.
fn team_key(k: &mut DefKit, side: u8, team: Option<Material>) -> String {
    match team {
        Some(t) => k.material("team", t),
        None => k.material("team", team_mat(side)),
    }
}

/// `buildCIWS(side)` (+ mounts.js `adopt(team)` when `team` is given): the Mk 15 Phalanx.
pub fn build_ciws(side: u8, team: Option<Material>) -> DefMount {
    use Mat::Paint as Pt;
    let mut k = DefKit::new();
    let g = k.model.root;
    let base = k.group(g, 0.0, 0.0, 0.0);
    k.part(base);
    let team = team_key(&mut k, side, team);
    let (bb, tb, cr, rd, rh, dh) = (1.15, 0.18, 1.54, 1.04, 1.40, 0.43);
    k.bx(base, Pt(p::HAZE), 1.6, bb, 1.6, 0.0, bb / 2.0, 0.0, 0.0, 0.0, 0.0); // barbette
    for sd in [-1.0f64, 1.0] {
        k.bx(base, Pt(p::DECK_GREY), 1.64, 0.06, 0.06, 0.0, bb - 0.03, sd * 0.79, 0.0, 0.0, 0.0);
        k.bx(base, Pt(p::DECK_GREY), 0.06, 0.06, 1.64, sd * 0.79, bb - 0.03, 0.0, 0.0, 0.0, 0.0);
    }
    k.bx(base, Pt(p::HAZE), 0.9, 0.7, 0.03, 0.2, 0.55, 0.81, 0.0, 0.0, 0.0); // access panel
    k.cyl(base, Pt(p::DECK_GREY), 1.0, 1.02, tb, 0.0, bb + tb / 2.0, 0.0, 'y', 20.0); // training base
    for i in 0..16 {
        let a = i as f64 / 16.0 * PI * 2.0;
        k.cyl(base, Pt(p::STEEL), 0.03, 0.03, 0.05, m::cos(a) * 0.95, bb + tb + 0.02, m::sin(a) * 0.95, 'y', 5.0);
    }
    let yaw = k.group(g, 0.0, bb + tb, 0.0);
    k.part(yaw);
    {
        let mut geo = cylinder_geometry_with(CylinderParams {
            radius_top: 0.89 / SQRT_2,
            radius_bottom: 1.22 / SQRT_2,
            height: cr,
            radial_segments: 4.0,
            height_segments: 1.0,
            ..Default::default()
        });
        geo.rotate_y(PI / 4.0);
        let mm = k.add(yaw, Pt(p::HAZE), geo);
        k.model.graph[mm].position.y = cr / 2.0;
    }
    for [x, y, z, w, h] in [[0.3, 0.55, 0.585, 0.32, 0.32], [0.3, 1.05, 0.52, 0.3, 0.3], [-0.25, 0.75, 0.56, 0.3, 0.42]]
    {
        k.bx(yaw, Pt(p::DECK_GREY), w, h, 0.02, x, y, z, -0.11, 0.0, 0.0); // access doors (aft face)
    }
    for sd in [-1.0f64, 1.0] {
        k.bx(yaw, Pt(p::DECK_GREY), 0.02, 0.4, 0.3, sd * 0.56, 0.5, -0.1, 0.0, 0.0, sd * 0.11); // side doors
    }
    k.bx(yaw, Mat::Key(&team), 0.42, 0.14, 0.02, 0.0, 0.32, -0.6, 0.11, 0.0, 0.0); // team plate (front face)
    let pitch = k.group(yaw, 0.0, cr - 0.15, -0.05);
    k.part(pitch);
    let r0 = 0.17;
    k.cyl(pitch, Pt(p::HAZE), 0.13, 0.13, 0.95, 0.0, 0.0, 0.0, 'x', 10.0); // trunnion
    k.bx(pitch, Pt(p::HAZE), 0.86, 0.12, 0.86, 0.0, r0 - 0.06, 0.05, 0.0, 0.0, 0.0); // radome ring
    k.cyl(pitch, Pt(p::WHITE), rd / 2.0, rd / 2.0, rh, 0.0, r0 + rh / 2.0, 0.05, 'y', 20.0); // the radome
    let dome = k.sphere(pitch, Pt(p::WHITE), rd / 2.0, 0.0, r0 + rh, 0.05, 20.0, 8.0, PI * 2.0, PI / 2.0);
    k.model.graph[dome].scale = Vector3::new(1.0, dh / (rd / 2.0), 1.0);
    for kk in 0..5 {
        k.bx(
            pitch,
            Pt(p::STENCIL),
            0.08,
            0.03,
            0.03,
            rd / 2.0 * 0.98,
            r0 + 0.25 + kk as f64 * 0.26,
            0.05,
            0.0,
            0.0,
            0.0,
        );
    }
    k.bx(pitch, Pt(p::STEEL), 0.02, rh - 0.1, 0.02, 0.0, r0 + rh / 2.0, 0.05 - rd / 2.0 - 0.005, 0.0, 0.0, 0.0); // seam
    k.cyl(pitch, Pt(p::GUN), 0.22, 0.22, 0.75, 0.0, -0.12, 0.05, 'z', 12.0); // gun housing / feed
    k.cyl(pitch, Pt(p::STEEL), 0.36, 0.36, 0.9, 0.0, -0.1, 0.75, 'z', 14.0); // drum
    k.cyl(pitch, Pt(p::DECK_GREY), 0.37, 0.37, 0.04, 0.0, -0.1, 1.2, 'z', 14.0);
    let sp = k.group(pitch, 0.0, -0.12, -0.32);
    let barrels = rotary(&mut k, sp, 1.52, 0.03, 0.085, 1, 0.17);
    k.bx(pitch, Pt(p::BLACK), 0.3, 0.05, 0.02, 0.0, r0 + 0.55, 0.05 - rd / 2.0 - 0.01, 0.0, 0.0, 0.0); // antenna window
    let lm = k.material("lamp", basic(0xffaa22));
    let lamp = k.add(
        pitch,
        Mat::Key(&lm),
        sphere_geometry_with(SphereParams {
            radius: 0.05,
            width_segments: 6.0,
            height_segments: 4.0,
            ..Default::default()
        }),
    );
    k.model.graph[lamp].position = Vector3::new(0.0, r0 + rh + dh + 0.03, 0.05);
    let fl = flash(&mut k, pitch, 0.0, -0.12, -1.86, 0.7);
    k.bake(next_seed() as f64, 0.0, 0.01, "baked");
    DefMount {
        model: k.model,
        kind: "ciws",
        yaw,
        pitch,
        spin: vec![barrels],
        muzzles: vec![Vector3::new(0.0, -0.12, -1.86)],
        cells: Vec::new(),
        lamp,
        flashes: vec![fl],
        team,
        h: 4.7,
    }
}

/// `buildSparrow(side)` (+ `adopt(team)`): the GMLS Mk 29.
pub fn build_sparrow(side: u8, team: Option<Material>) -> DefMount {
    use Mat::Paint as Pt;
    let mut k = DefKit::new();
    let g = k.model.root;
    let base = k.group(g, 0.0, 0.0, 0.0);
    k.part(base);
    let team = team_key(&mut k, side, team);
    k.bx(base, Pt(p::DECK_GREY), 2.3, 0.05, 2.3, 0.0, 0.025, 0.0, 0.0, 0.0, 0.0); // deck plate
    k.cyl(base, Pt(p::HAZE), 0.62, 0.66, 0.95, 0.0, 0.5, 0.0, 'y', 16.0); // pedestal
    for sd in [-1.0f64, 1.0] {
        k.bx(base, Pt(p::DECK_GREY), 0.2, 0.28, 0.04, sd * 0.25, 0.5, 0.64, 0.0, 0.0, 0.0);
        k.bx(base, Pt(p::STEEL), 0.03, 0.12, 0.03, sd * 0.25, 0.5, 0.67, 0.0, 0.0, 0.0);
    }
    let yaw = k.group(g, 0.0, 0.98, 0.0);
    k.part(yaw);
    k.cyl(yaw, Pt(p::HAZE), 0.64, 0.64, 0.14, 0.0, 0.07, 0.0, 'y', 16.0); // trainer ring
    k.bx(yaw, Pt(p::HAZE), 0.56, 0.95, 0.9, 0.0, 0.6, 0.05, 0.0, 0.0, 0.0); // central yoke
    k.bx(yaw, Mat::Key(&team), 0.36, 0.14, 0.02, 0.0, 0.45, -0.41, 0.0, 0.0, 0.0);
    let pitch = k.group(yaw, 0.0, 1.0, 0.05);
    k.part(pitch);
    k.cyl(pitch, Pt(p::HAZE), 0.12, 0.12, 0.62, 0.0, 0.0, 0.0, 'x', 10.0); // trunnion
    let (c, l, px) = (0.38, 4.0, 0.28 + 0.38);
    let mut cells = Vec::new();
    for sd in [-1.0f64, 1.0] {
        let x0 = sd * px;
        k.bx(pitch, Pt(p::HAZE), 2.0 * c + 0.06, 2.0 * c + 0.06, l, x0, 0.0, 0.2, 0.0, 0.0, 0.0); // the pod
        for z in [-1.3, 0.0, 1.3] {
            k.bx(pitch, Pt(p::STEEL), 2.0 * c + 0.1, 2.0 * c + 0.1, 0.07, x0, 0.0, 0.2 + z, 0.0, 0.0, 0.0);
        }
        k.bx(pitch, Pt(p::HAZE), 0.08, 0.12, l * 0.9, sd * 0.28, 0.2, 0.2, 0.0, 0.0, 0.0); // the arm to the yoke
        for ry in [-1.0f64, 1.0] {
            for rx in [-1.0f64, 1.0] {
                let x = x0 + rx * c / 2.0;
                let y = ry * c / 2.0;
                k.bx(pitch, Pt(p::BLACK), c * 0.86, c * 0.86, 0.04, x, y, 0.2 - l / 2.0 - 0.005, 0.0, 0.0, 0.0);
                let cm = k.material("cover", lam(0xece8de, None));
                let cover = k.add(
                    pitch,
                    Mat::Key(&cm),
                    box_geometry_with(BoxParams { width: c * 0.8, height: c * 0.8, depth: 0.03, ..Default::default() }),
                );
                k.model.graph[cover].position = Vector3::new(x, y, 0.2 - l / 2.0 - 0.03);
                cells.push((cover, Vector3::new(x, y, 0.2 - l / 2.0 - 0.2)));
                k.bx(pitch, Pt(p::STEEL), c * 0.9, c * 0.9, 0.03, x, y, 0.2 + l / 2.0 + 0.01, 0.0, 0.0, 0.0);
                k.bx(pitch, Pt(p::BLACK), c * 0.66, c * 0.66, 0.03, x, y, 0.2 + l / 2.0 + 0.025, 0.0, 0.0, 0.0);
            }
        }
        k.bx(pitch, Pt(p::YELLOW), 2.0 * c, 0.05, 0.02, x0, c - 0.04, 0.2 + l / 2.0 + 0.03, 0.0, 0.0, 0.0);
        k.bx(pitch, Pt(p::STENCIL), 0.02, 0.1, 1.0, x0 + sd * (c + 0.035), 0.1, 0.2, 0.0, 0.0, 0.0);
        k.cyl(pitch, Pt(p::HAZE), 0.09, 0.09, 0.22, x0 - sd * 0.2, c + 0.11, -0.4, 'y', 8.0); // lifting lugs
    }
    let lm = k.material("lamp", basic(0xffaa22));
    let lamp = k.add(
        pitch,
        Mat::Key(&lm),
        sphere_geometry_with(SphereParams {
            radius: 0.05,
            width_segments: 6.0,
            height_segments: 4.0,
            ..Default::default()
        }),
    );
    k.model.graph[lamp].position = Vector3::new(0.0, 0.35, 1.2);
    k.bake(next_seed() as f64, 0.0, 0.01, "baked");
    DefMount {
        model: k.model,
        kind: "sparrow",
        yaw,
        pitch,
        spin: Vec::new(),
        muzzles: Vec::new(),
        cells,
        lamp,
        flashes: Vec::new(),
        team,
        h: 2.9,
    }
}
