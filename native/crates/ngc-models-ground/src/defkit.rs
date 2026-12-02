//! `game/js/units/defence/kit.js`: the air-defence models' kit. Primitives placed in a normal hierarchy (`box`,
//! `cyl`, `prism`, `prismZ`, `sphere`, `group`, `star`), then `bake`: every mesh painted with a `paint` marker merged
//! into its nearest `userData.part` ancestor (or the root) as ONE vertex-coloured mesh, weathered per triangle from
//! the bake's own generator (colour jitter, mud low down, a few chips and rust streaks); flat (`BAKED`) or keeping each
//! part's own normals (`BAKED_SMOOTH`). Materials that stay separate (team colour, glow, lamps) are real materials.
//!
//! ngc-models-naval's `defence.rs` ported the part of this kit the ships' Phalanx and Sea Sparrow use; this is the
//! whole kit, with the same conventions: a paint mesh waits as an empty object (its geometry and paint kept here) until
//! the bake removes it; the baked material is one object for every model (`baked` / `bakedSmooth` keys).

use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Vector2, Vector3};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry};
use ngc_geo::gamemats::{self, DETAIL_ARMOR, DetailSpec, Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    BoxParams, CylinderParams, SphereParams, box_geometry_with, cylinder_geometry_with, sphere_geometry_with,
};
use ngc_geo::{BufferAttribute, BufferGeometry, Material, Model};
use std::f64::consts::PI;

pub use ngc_models_naval::defence::{Paint, basic, lam, next_seed, reset_seed, team_mat};

/// kit.js `paint(hex, wear = 1, { mud = 1, chip = 1 })`: a marker material, never rendered, baked away.
pub const fn paint(hex: u32, wear: f64, mud: f64, chip: f64) -> Paint {
    Paint { hex, wear, mud, chip }
}

/// The key of kit.js `BAKED` (one material object for every flat-baked model).
pub const BAKED: &str = "baked";
/// The key of kit.js `BAKED_SMOOTH`.
pub const BAKED_SMOOTH: &str = "bakedSmooth";

/// kit.js `BAKED` / `BAKED_SMOOTH`: painted armour with dust and chips over the baked weathering (vertex colours; flat
/// or smooth shaded).
pub fn baked_mat(smooth: bool) -> Material {
    let mut b = gamemats::pbr(
        || unreachable!("RenderKit surface is on"),
        None,
        &Opts {
            vertex_colors: Some(true),
            flat_shading: if smooth { None } else { Some(true) },
            rk: Rk::Spec { role: Some("armor"), detail: DetailSpec::Preset(DETAIL_ARMOR.dust(0.2).wear(0.06)) },
            ..Opts::default()
        },
        "paint",
        None,
    );
    b.key = (if smooth { BAKED_SMOOTH } else { BAKED }).to_string();
    b
}

/// The material a helper mesh is made with: a paint (baked away) or a real material (by key).
#[derive(Clone, Copy, Debug)]
pub enum Mat<'a> {
    Paint(Paint),
    Key(&'a str),
}

/// `bake(root, { seed = 1, ground = 0, mudH = 0.9, smooth = false })`
#[derive(Clone, Copy, Debug)]
pub struct BakeOpts {
    pub seed: f64,
    pub ground: f64,
    pub mud_h: f64,
    pub smooth: bool,
}

impl Default for BakeOpts {
    fn default() -> Self {
        BakeOpts { seed: 1.0, ground: 0.0, mud_h: 0.9, smooth: false }
    }
}

/// What `bake` leaves in `root.userData.stats`: the meshes under the root and their triangles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub tris: f64,
    pub meshes: usize,
}

/// A model under construction with the kit's helpers (meshes with a paint wait in `paints` for the bake).
pub struct DefKit {
    pub model: Model,
    paints: Vec<(ObjId, BufferGeometry, Paint)>,
    parts: Vec<ObjId>,
    n: usize,
}

impl Default for DefKit {
    fn default() -> Self {
        DefKit::new()
    }
}

impl DefKit {
    pub fn new() -> DefKit {
        DefKit { model: Model::new(), paints: Vec::new(), parts: Vec::new(), n: 0 }
    }

    /// Registers a material under a fresh key (`<prefix><n>`): a new JS material object.
    pub fn material(&mut self, prefix: &str, mut mm: Material) -> String {
        mm.key = format!("{prefix}{}", self.n);
        self.n += 1;
        self.model.add_material(mm)
    }

    /// `new THREE.Mesh(geo, m)` added to `p`.
    pub fn add(&mut self, p: ObjId, mat: Mat, geo: BufferGeometry) -> ObjId {
        match mat {
            Mat::Key(k) => self.model.add_mesh(p, "", geo, k),
            Mat::Paint(pp) => {
                let o = self.model.add_group(p, "");
                self.paints.push((o, geo, pp));
                o
            }
        }
    }

    /// `userData.part = true`
    pub fn part(&mut self, o: ObjId) {
        self.parts.push(o);
    }

    /// `o.position.set(x, y, z)`
    pub fn at(&mut self, o: ObjId, x: f64, y: f64, z: f64) {
        self.model.graph[o].position = Vector3::new(x, y, z);
    }

    /// `o.rotation.<axis> = v` (one component, the order kept)
    pub fn rot(&mut self, o: ObjId, f: impl FnOnce(&mut Euler)) {
        let mut e = self.model.graph[o].rotation();
        f(&mut e);
        self.model.graph[o].set_rotation(e);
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
        let o = self.add(p, mat, box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() }));
        self.at(o, x, y, z);
        self.model.graph[o].set_rotation(Euler::xyz(rx, ry, rz));
        o
    }

    /// `box(p, m, w, h, d, x, y, z)` without a rotation
    #[allow(clippy::too_many_arguments)]
    pub fn b(&mut self, p: ObjId, mat: Mat, w: f64, h: f64, d: f64, x: f64, y: f64, z: f64) -> ObjId {
        self.bx(p, mat, w, h, d, x, y, z, 0.0, 0.0, 0.0)
    }

    /// `cyl(p, m, rt, rb, len, x, y, z, axis = 'y', seg = 10)`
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
        let o = self.add(p, mat, g);
        self.at(o, x, y, z);
        o
    }

    /// `prism(p, m, prof, w, x0 = 0)`: a side profile [[z, y]...] extruded `w` wide along x, centred on x0.
    pub fn prism(&mut self, p: ObjId, mat: Mat, prof: &[[f64; 2]], w: f64, x0: f64) -> ObjId {
        let pts: Vec<Vector2> = prof.iter().map(|&[z, y]| Vector2::new(z, y)).collect();
        let sh = Shape::from_points(&pts);
        let mut g = extrude_geometry(&[&sh], &ExtrudeOptions { depth: w, bevel_enabled: false, ..Default::default() });
        g.rotate_y(-PI / 2.0);
        g.translate(x0 + w / 2.0, 0.0, 0.0);
        self.add(p, mat, g)
    }

    /// `prismZ(p, m, prof, d, z0 = 0)`: a front profile [[x, y]...] extruded `d` deep along z, centred on z0.
    pub fn prism_z(&mut self, p: ObjId, mat: Mat, prof: &[[f64; 2]], d: f64, z0: f64) -> ObjId {
        let pts: Vec<Vector2> = prof.iter().map(|&[x, y]| Vector2::new(x, y)).collect();
        let sh = Shape::from_points(&pts);
        let mut g = extrude_geometry(&[&sh], &ExtrudeOptions { depth: d, bevel_enabled: false, ..Default::default() });
        g.translate(0.0, 0.0, z0 - d / 2.0);
        self.add(p, mat, g)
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
        let o = self.add(p, mat, g);
        self.at(o, x, y, z);
        o
    }

    /// `group(p, x, y, z)`
    pub fn group(&mut self, p: ObjId, x: f64, y: f64, z: f64) -> ObjId {
        let g = self.model.add_group(p, "");
        self.at(g, x, y, z);
        g
    }

    /// `star(p, m, r, x, y, z, ry = 0, rx = 0)`: a five-pointed star plate (12 mm) facing +z, turned in YXZ order.
    #[allow(clippy::too_many_arguments)]
    pub fn star(&mut self, p: ObjId, mat: Mat, r: f64, x: f64, y: f64, z: f64, ry: f64, rx: f64) -> ObjId {
        let mut sh = Shape::new();
        for i in 0..10 {
            let a = PI / 2.0 + i as f64 * PI / 5.0;
            let rr = if i % 2 != 0 { r * 0.38 } else { r };
            if i == 0 {
                sh.move_to(m::cos(a) * rr, m::sin(a) * rr);
            } else {
                sh.line_to(m::cos(a) * rr, m::sin(a) * rr);
            }
        }
        let g = extrude_geometry(&[&sh], &ExtrudeOptions { depth: 0.012, bevel_enabled: false, ..Default::default() });
        let o = self.add(p, mat, g);
        self.at(o, x, y, z);
        self.model.graph[o].set_rotation(Euler::new(rx, ry, 0.0, Order::YXZ));
        o
    }

    /// kit.js `bake(root, opts)`: every paint mesh into its nearest part (or the root), removed; the baked meshes
    /// (`baked`, the shared `BAKED` / `BAKED_SMOOTH`) appended to their parts in traverse order. Returns
    /// `root.userData.stats`.
    pub fn bake(&mut self, o: BakeOpts) -> Stats {
        let mut s = o.seed * 9301.0 + 49297.0;
        let mut rnd = || {
            s = (s * 9301.0 + 49297.0) % 233280.0;
            s / 233280.0
        };
        let root = self.model.root;
        self.model.graph.update_matrix_world(root, true);
        let inv = self.model.graph[root].matrix_world.invert();
        let order = self.model.graph.subtree(root);
        let parts: Vec<ObjId> = order.iter().copied().filter(|&q| q == root || self.parts.contains(&q)).collect();
        let mut acc: Vec<(Vec<f64>, Vec<f64>, Vec<f64>)> = vec![(Vec::new(), Vec::new(), Vec::new()); parts.len()];
        let mut owners: Vec<(usize, usize)> = Vec::new(); // (paint index, part index)
        for &q in &order {
            let Some(pi) = self.paints.iter().position(|(x, _, _)| *x == q) else { continue };
            let mut a = self.model.graph[q].parent();
            while let Some(aa) = a {
                if let Some(k) = parts.iter().position(|&x| x == aa) {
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
            let (q, ref geo, ud) = self.paints[pi];
            let base = Color::from_hex(ud.hex as f64);
            let mut g = if geo.index.is_some() { geo.to_non_indexed() } else { geo.clone() };
            let a = parts[k];
            self.model.graph.update_matrix_world(a, true);
            let to_part = Matrix4::multiply_matrices(
                &self.model.graph[a].matrix_world.invert(),
                &self.model.graph[q].matrix_world,
            );
            let to_root = Matrix4::multiply_matrices(&inv, &self.model.graph[q].matrix_world);
            if o.smooth && g.attribute("normal").is_none() {
                g.compute_vertex_normals();
            }
            let mut gp = g.clone();
            g.apply_matrix4(&to_part);
            gp.apply_matrix4(&to_root);
            let qp = g.position();
            let r = gp.position();
            let nrm = if o.smooth { g.attribute("normal").cloned() } else { None };
            let (pos, col, nor) = &mut acc[k];
            let mut i = 0;
            while i < qp.count() {
                let yc = (r.get_y(i) + r.get_y(i + 1) + r.get_y(i + 2)) / 3.0 - o.ground;
                let mut c = base.multiply_scalar(1.0 + (rnd() - 0.5) * 0.12 * ud.wear);
                let mud = m::min(1.0, m::max(0.0, (o.mud_h - yc) / o.mud_h)) * 0.55 * ud.mud * ud.wear;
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
                    pos.extend([qp.get_x(i + kk), qp.get_y(i + kk), qp.get_z(i + kk)]);
                    col.extend([c.r, c.g, c.b]);
                    if let Some(n) = &nrm {
                        nor.extend([n.get_x(i + kk), n.get_y(i + kk), n.get_z(i + kk)]);
                    }
                }
                i += 3;
            }
            self.model.graph.remove_from_parent(q);
        }
        let key = if o.smooth { BAKED_SMOOTH } else { BAKED };
        for (k, &a) in parts.iter().enumerate() {
            let (pos, col, nor) = &acc[k];
            if pos.is_empty() {
                continue;
            }
            if self.model.material(key).is_none() {
                self.model.add_material(baked_mat(o.smooth));
            }
            let mut g = BufferGeometry::new();
            g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
            g.set_attribute("color", BufferAttribute::from_f64(col, 3));
            if o.smooth {
                g.set_attribute("normal", BufferAttribute::from_f64(nor, 3));
            } else {
                g.compute_vertex_normals();
            }
            g.compute_bounding_sphere();
            self.model.add_mesh(a, "baked", g, key);
        }
        self.paints.clear();
        self.parts.clear();
        self.stats()
    }

    /// Leaves the paint meshes as they are (`buildGuideline({ baked: false })`): each a mesh with its paint's marker
    /// material (a Lambert of the paint's colour; one object per paint, as `P` holds them).
    pub fn keep_paints(&mut self) {
        for (q, geo, pp) in std::mem::take(&mut self.paints) {
            let key = format!("paint:{:06x}/{}/{}/{}", pp.hex, pp.wear, pp.mud, pp.chip);
            if self.model.material(&key).is_none() {
                self.model.add_material(Material {
                    key: key.clone(),
                    kind: ngc_geo::MaterialKind::Lambert,
                    color: Color::from_hex(pp.hex as f64),
                    ..Material::default()
                });
            }
            self.model.scene.meshes.insert(
                q,
                ngc_geo::merge::MeshPart { geometry: geo, material: key, render_order: 0.0, eligible: true },
            );
        }
    }

    /// `root.userData.stats`: the meshes under the root now, and their triangles (index count / 3, or vertices / 3).
    pub fn stats(&self) -> Stats {
        let mut st = Stats::default();
        for q in self.model.graph.subtree(self.model.root) {
            if let Some(p) = self.model.scene.meshes.get(&q) {
                st.meshes += 1;
                st.tris += match &p.geometry.index {
                    Some(ix) => ix.count() as f64 / 3.0,
                    None => p.geometry.position().count() as f64 / 3.0,
                };
            }
        }
        st
    }
}
