//! `game/js/units/naval/navkit.js`: the naval models' kit. A [`Kit`] gathers coloured geometry into one
//! vertex-coloured, flat-shaded buffer (one draw for a hull, its superstructure and deck gear); [`DecalSheet`] places
//! textured quads that show cells of one canvas atlas (numbers, names, rust streaks); [`bake`] turns a built
//! multi-material [`Model`] into one vertex-coloured geometry; [`merge_geos`] concatenates such geometries.
//!
//! Expression by expression in the JS order. Positions are kept as the JS doubles until `geometry()` rounds them once
//! into a `Float32Array`, exactly as the JS does. The canvas drawings ([`canvas_tex`], [`draw_streak`],
//! [`draw_text`], [`draw_glyphs`]) make the JS's calls on an `ngc_canvas::Ctx2d`; a sheet keeps each cell's drawing
//! ([`DecalSheet::cells`]) and replays them onto its canvas in the builder's order ([`DecalSheet::paint`]); the
//! materials name the texture.

use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector2, Vector3};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry};
use ngc_geo::gamemats::{self, DETAIL_SHIP, DetailSpec, Opts, Rk};
use ngc_geo::path::{Shape, triangulate_shape};
use ngc_geo::primitives::{
    BoxParams, CylinderParams, SphereParams, box_geometry_with, cylinder_geometry_with, sphere_geometry_with,
};
use ngc_geo::{BufferAttribute, BufferGeometry, Material, MaterialKind, Model};
use std::f64::consts::PI;
use std::sync::Arc;

/// `DEG`
pub const DEG: f64 = PI / 180.0;

/// `T(x, y, z, rx, ry, rz, sx, sy, sz, order)`: a matrix from a position, an Euler rotation and a scale.
#[allow(clippy::too_many_arguments)]
pub fn t_full(x: f64, y: f64, z: f64, rx: f64, ry: f64, rz: f64, sx: f64, sy: f64, sz: f64, order: Order) -> Matrix4 {
    Matrix4::compose(
        Vector3::new(x, y, z),
        Quaternion::from_euler(Euler::new(rx, ry, rz, order)),
        Vector3::new(sx, sy, sz),
    )
}

/// `T(x, y, z, rx, ry, rz)` (unit scale, XYZ).
pub fn t(x: f64, y: f64, z: f64, rx: f64, ry: f64, rz: f64) -> Matrix4 {
    t_full(x, y, z, rx, ry, rz, 1.0, 1.0, 1.0, Order::XYZ)
}

/// `T(x, y, z)`.
pub fn tp(x: f64, y: f64, z: f64) -> Matrix4 {
    t(x, y, z, 0.0, 0.0, 0.0)
}

/// `rng(seed)`: the kit's deterministic generator (a 32-bit LCG: `s = imul(s, 1664525) + 1013904223 >>> 0`).
#[derive(Clone, Copy, Debug)]
pub struct Lcg(pub u32);

impl Lcg {
    /// `rng(seed)`: `(seed >>> 0) || 1`.
    pub fn new(seed: f64) -> Lcg {
        let s = m::to_uint32(seed);
        Lcg(if s == 0 { 1 } else { s })
    }
    /// `r()`.
    #[inline]
    pub fn f(&mut self) -> f64 {
        // Math.imul(s, 1664525) is an int32; + 1013904223 in doubles; >>> 0: the same as wrapping u32 arithmetic
        let v = m::imul(self.0 as i32, 1664525) as f64 + 1013904223.0;
        self.0 = m::to_uint32(v);
        self.0 as f64 / 4294967296.0
    }
}

/// `rng(seed)`.
pub fn rng(seed: f64) -> Lcg {
    Lcg::new(seed)
}

/// A per-triangle colour rule: `grime(x, y, z, c, r)` at the triangle's centroid in the kit's frame.
pub type Grime = Box<dyn Fn(f64, f64, f64, &mut Color, &mut Lcg)>;

/// `new Kit({ wear, seed, grime })`: a bucket of coloured geometry under a matrix stack.
pub struct Kit {
    pub pos: Vec<f64>,
    pub col: Vec<f64>,
    pub wear: f64,
    pub r: Lcg,
    pub grime: Option<Grime>,
    stack: Vec<Matrix4>,
}

impl Kit {
    /// `new Kit({ wear = 0.04, seed = 7, grime = null })`
    pub fn new(wear: f64, seed: f64, grime: Option<Grime>) -> Kit {
        Kit { pos: Vec::new(), col: Vec::new(), wear, r: rng(seed), grime, stack: vec![Matrix4::IDENTITY] }
    }

    /// `new Kit({ wear })` (seed 7, no grime).
    pub fn with_wear(wear: f64) -> Kit {
        Kit::new(wear, 7.0, None)
    }

    /// `M`: the top of the stack.
    pub fn top(&self) -> Matrix4 {
        *self.stack.last().unwrap()
    }

    /// `push(m)`
    pub fn push(&mut self, mm: &Matrix4) -> &mut Self {
        let n = Matrix4::multiply_matrices(&self.top(), mm);
        self.stack.push(n);
        self
    }

    /// `pop()`
    pub fn pop(&mut self) -> &mut Self {
        self.stack.pop();
        self
    }

    /// `add(geo, color, m)`: every triangle of `geo` (made non-indexed), through `M * m`, coloured.
    pub fn add(&mut self, geo: &BufferGeometry, color: Color, mm: Option<&Matrix4>) -> &mut Self {
        let owned;
        let g = if geo.index.is_some() {
            owned = geo.to_non_indexed();
            &owned
        } else {
            geo
        };
        let mt = match mm {
            Some(mm) => Matrix4::multiply_matrices(&self.top(), mm),
            None => self.top(),
        };
        let p = g.position();
        let j = if self.wear != 0.0 { 1.0 + (self.r.f() - 0.5) * 2.0 * self.wear } else { 1.0 };
        let c = color;
        let (r0, g0, b0) = (c.r * j, c.g * j, c.b * j);
        let flip = mt.determinant() < 0.0;
        let mut tri: Vec<f64> = Vec::with_capacity(9);
        for i in 0..p.count() {
            let v = p.vec3(i).apply_matrix4(&mt);
            tri.push(v.x);
            tri.push(v.y);
            tri.push(v.z);
            if tri.len() == 9 {
                if flip {
                    for k in 0..3 {
                        tri.swap(3 + k, 6 + k);
                    }
                }
                // grime is decided per triangle (at its centroid)
                let (mut cr, mut cg, mut cb) = (r0, g0, b0);
                if let Some(gr) = &self.grime {
                    let mut cc = Color::rgb(r0, g0, b0);
                    gr(
                        (tri[0] + tri[3] + tri[6]) / 3.0,
                        (tri[1] + tri[4] + tri[7]) / 3.0,
                        (tri[2] + tri[5] + tri[8]) / 3.0,
                        &mut cc,
                        &mut self.r,
                    );
                    cr = cc.r;
                    cg = cc.g;
                    cb = cc.b;
                }
                for k in (0..9).step_by(3) {
                    self.pos.extend_from_slice(&tri[k..k + 3]);
                    self.col.push(cr);
                    self.col.push(cg);
                    self.col.push(cb);
                }
                tri.clear();
            }
        }
        self
    }

    /// `add(geo, hex, m)`.
    pub fn add_hex(&mut self, geo: &BufferGeometry, hex: u32, mm: Option<&Matrix4>) -> &mut Self {
        self.add(geo, Color::from_hex(hex as f64), mm)
    }

    /// `box(w, h, d, c, x, y, z, rx, ry, rz)`.
    #[allow(clippy::too_many_arguments)]
    pub fn box_r(
        &mut self,
        w: f64,
        h: f64,
        d: f64,
        c: u32,
        x: f64,
        y: f64,
        z: f64,
        rx: f64,
        ry: f64,
        rz: f64,
    ) -> &mut Self {
        let g = box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() });
        self.add_hex(&g, c, Some(&t(x, y, z, rx, ry, rz)))
    }

    /// `box(w, h, d, c, x, y, z)`.
    pub fn bx(&mut self, w: f64, h: f64, d: f64, c: u32, x: f64, y: f64, z: f64) -> &mut Self {
        self.box_r(w, h, d, c, x, y, z, 0.0, 0.0, 0.0)
    }

    /// `cyl(rt, rb, h, c, x, y, z, rx, ry, rz, seg = 10, open = false)`.
    #[allow(clippy::too_many_arguments)]
    pub fn cyl_full(
        &mut self,
        rt: f64,
        rb: f64,
        h: f64,
        c: u32,
        x: f64,
        y: f64,
        z: f64,
        rx: f64,
        ry: f64,
        rz: f64,
        seg: f64,
        open: bool,
    ) -> &mut Self {
        let g = cylinder_geometry_with(CylinderParams {
            radius_top: rt,
            radius_bottom: rb,
            height: h,
            radial_segments: seg,
            height_segments: 1.0,
            open_ended: open,
            ..Default::default()
        });
        self.add_hex(&g, c, Some(&t(x, y, z, rx, ry, rz)))
    }

    /// `cyl(rt, rb, h, c, x, y, z, rx, ry, rz, seg)`.
    #[allow(clippy::too_many_arguments)]
    pub fn cyl(
        &mut self,
        rt: f64,
        rb: f64,
        h: f64,
        c: u32,
        x: f64,
        y: f64,
        z: f64,
        rx: f64,
        ry: f64,
        rz: f64,
        seg: f64,
    ) -> &mut Self {
        self.cyl_full(rt, rb, h, c, x, y, z, rx, ry, rz, seg, false)
    }

    /// `rod(a, b, r, c, seg = 5)`: an open cylinder from `a` to `b`.
    pub fn rod(&mut self, a: [f64; 3], b: [f64; 3], r: f64, c: u32, seg: f64) -> &mut Self {
        let d = Vector3::new(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let l = d.length();
        if l < 1e-4 {
            return self;
        }
        let mm = Matrix4::compose(
            Vector3::new((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0),
            Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), d.normalize()),
            Vector3::new(1.0, 1.0, 1.0),
        );
        let g = cylinder_geometry_with(CylinderParams {
            radius_top: r,
            radius_bottom: r,
            height: l,
            radial_segments: seg,
            height_segments: 1.0,
            open_ended: true,
            ..Default::default()
        });
        self.add_hex(&g, c, Some(&mm))
    }

    /// `sphere(r, c, x, y, z, sx, sy, sz, ws = 10, hs = 6)`.
    #[allow(clippy::too_many_arguments)]
    pub fn sphere(
        &mut self,
        r: f64,
        c: u32,
        x: f64,
        y: f64,
        z: f64,
        sx: f64,
        sy: f64,
        sz: f64,
        ws: f64,
        hs: f64,
    ) -> &mut Self {
        let g = sphere_geometry_with(SphereParams {
            radius: r,
            width_segments: ws,
            height_segments: hs,
            ..Default::default()
        });
        self.add_hex(&g, c, Some(&t_full(x, y, z, 0.0, 0.0, 0.0, sx, sy, sz, Order::XYZ)))
    }

    /// `prism(pts, depth, c, m)`: a 2D outline (x, y) extruded along +z, then placed.
    pub fn prism(&mut self, pts: &[[f64; 2]], depth: f64, c: u32, mm: Option<&Matrix4>) -> &mut Self {
        let v: Vec<Vector2> = pts.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        let sh = Shape::from_points(&v);
        let g = extrude_geometry(&[&sh], &ExtrudeOptions { depth, bevel_enabled: false, ..Default::default() });
        self.add_hex(&g, c, mm)
    }

    /// `rail(pts, h, c, step = 1.6, r = 0.03)`: posts and a top rail along a polyline.
    pub fn rail(&mut self, pts: &[[f64; 3]], h: f64, c: u32, step: f64, r: f64) -> &mut Self {
        for i in 0..pts.len().saturating_sub(1) {
            let (a, b) = (pts[i], pts[i + 1]);
            let l = m::hypot2(b[0] - a[0], b[2] - a[2]);
            let n = m::max(1.0, m::round(l / step));
            self.rod([a[0], a[1] + h, a[2]], [b[0], b[1] + h, b[2]], r, c, 4.0);
            let mut k = 0.0;
            while k <= n {
                let tt = k / n;
                let x = a[0] + (b[0] - a[0]) * tt;
                let y = a[1] + (b[1] - a[1]) * tt;
                let z = a[2] + (b[2] - a[2]) * tt;
                self.rod([x, y, z], [x, y + h, z], r, c, 4.0);
                k += 1.0;
            }
        }
        self
    }

    /// `loft(rings, c)`: a skin through rings of points (same length), closing nothing.
    pub fn loft(&mut self, rings: &[Vec<[f64; 3]>], c: u32) -> &mut Self {
        let mut pos: Vec<f64> = Vec::new();
        for r in 0..rings.len().saturating_sub(1) {
            for k in 0..rings[r].len().saturating_sub(1) {
                let a = rings[r][k];
                let b = rings[r][k + 1];
                let cc = rings[r + 1][k + 1];
                let d = rings[r + 1][k];
                for p in [a, cc, b, a, d, cc] {
                    pos.extend_from_slice(&p);
                }
            }
        }
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
        self.add_hex(&g, c, None)
    }

    /// `floor(pts, y, c, down = false)`: a flat polygon (x, z outline) at height y facing up (or down).
    pub fn floor(&mut self, pts: &[[f64; 2]], y: f64, c: Color, down: bool) -> &mut Self {
        let mut contour: Vec<Vector2> = pts.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        let tris = triangulate_shape(&mut contour, &mut []);
        let mut pos: Vec<f64> = Vec::new();
        for [i, j, k] in tris {
            let (a, b, cc) = (pts[i], pts[j], pts[k]);
            let cross = (b[0] - a[0]) * (cc[1] - a[1]) - (b[1] - a[1]) * (cc[0] - a[0]);
            let mut tri = [a, b, cc];
            let up = cross < 0.0;
            if up == down {
                tri = [a, cc, b];
            }
            for p in tri {
                pos.push(p[0]);
                pos.push(y);
                pos.push(p[1]);
            }
        }
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
        self.add(&g, c, None)
    }

    /// `slab(pts, y0, y1, c, cBottom = c)`: a plate from a plan outline: top, bottom and edges.
    pub fn slab(&mut self, pts: &[[f64; 2]], y0: f64, y1: f64, c: u32, c_bottom: u32) -> &mut Self {
        self.floor(pts, y1, Color::from_hex(c as f64), false);
        self.floor(pts, y0, Color::from_hex(c_bottom as f64), true);
        let n = pts.len();
        let mut area = 0.0;
        for (i, p) in pts.iter().enumerate() {
            let q = pts[(i + 1) % n];
            area += p[0] * q[1] - q[0] * p[1];
        }
        let mut pos: Vec<f64> = Vec::new();
        for i in 0..n {
            let (mut a, mut b) = (pts[i], pts[(i + 1) % n]);
            if area > 0.0 {
                std::mem::swap(&mut a, &mut b);
            }
            pos.extend_from_slice(&[
                a[0], y0, a[1], a[0], y1, a[1], b[0], y1, b[1], a[0], y0, a[1], b[0], y1, b[1], b[0], y0, b[1],
            ]);
        }
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
        self.add_hex(&g, c, None)
    }

    /// `geometry()`: position and colour as Float32 attributes, normals computed (flat: the buffer is a triangle soup),
    /// bounds.
    pub fn geometry(&self) -> BufferGeometry {
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&self.pos, 3));
        g.set_attribute("color", BufferAttribute::from_f64(&self.col, 3));
        g.compute_vertex_normals();
        g.compute_bounding_sphere();
        g.compute_bounding_box();
        g
    }

    /// `triangles`
    pub fn triangles(&self) -> usize {
        self.pos.len() / 9
    }
}

/// `hullMat()`: haze-grey hull paint (RenderKit role `hull` with the ship detail preset), vertex colours, flat.
pub fn hull_mat() -> Material {
    gamemats::pbr(
        || unreachable!("RenderKit surface is on"),
        None,
        &Opts {
            vertex_colors: Some(true),
            flat_shading: Some(true),
            rk: Rk::Spec { role: Some("hull"), detail: DetailSpec::Preset(DETAIL_SHIP) },
            ..Opts::default()
        },
        "paint",
        None,
    )
}

/// `glowMat()`: unlit vertex colours.
pub fn glow_mat() -> Material {
    Material { kind: MaterialKind::Basic, vertex_colors: true, ..Material::default() }
}

/// The model's material under `key`, registered on first use (the JS's module-level singletons `_hull`, `_glow`: one
/// object shared by every mesh that asks for it).
pub fn shared(model: &mut Model, key: &str, make: impl FnOnce() -> Material) -> String {
    if model.material(key).is_none() {
        let mut mm = make();
        mm.key = key.to_string();
        model.add_material(mm);
    }
    key.to_string()
}

/// `kit.mesh(mat)` added under `parent`: the kit's geometry with the material `key` (`hullMat()` when the JS passes
/// none: register it with [`shared`]).
pub fn kit_mesh(model: &mut Model, parent: ObjId, name: &str, kit: &Kit, key: &str) -> ObjId {
    model.add_mesh(parent, name, kit.geometry(), key)
}

/// `parent.add(group)` for a model built on its own: `src`'s tree is copied under `parent` in `dst` (objects with
/// their transforms as they are, meshes, instances), and its materials registered in `dst` under the key `map(key)`
/// gives (a key already in `dst` is shared: the JS passed the same material object). Returns the ids of `src`'s
/// objects in `dst`, by `src` id.
pub fn graft(
    dst: &mut Model,
    parent: ObjId,
    src: &Model,
    map: &dyn Fn(&str) -> String,
) -> std::collections::HashMap<ObjId, ObjId> {
    let mut ids = std::collections::HashMap::new();
    for o in src.graph.subtree(src.root) {
        let n = dst.graph.insert(src.graph[o].clone());
        let p = match src.graph[o].parent() {
            Some(sp) if o != src.root => ids[&sp],
            _ => parent,
        };
        dst.graph.add(p, n);
        ids.insert(o, n);
        if let Some(part) = src.scene.meshes.get(&o) {
            let key = map(&part.material);
            if dst.material(&key).is_none() {
                let mut mm = src.material(&part.material).expect("material").clone();
                mm.key = key.clone();
                dst.add_material(mm);
            }
            let mut part = part.clone();
            part.material = key;
            dst.scene.meshes.insert(n, part);
        }
    }
    for (o, list) in &src.instances {
        if let Some(&n) = ids.get(o) {
            dst.instances.push((n, list.clone()));
        }
    }
    ids
}

// ---------------------------------------------------------------------------------------- baking a model

/// `tint(color, material, mesh)` in [`BakeOpts`].
pub type Tint = dyn Fn(&mut Color, &Material, ObjId);

/// `bake(root, { keepBasic, filter, tint })`'s options.
#[derive(Default)]
pub struct BakeOpts<'a> {
    pub keep_basic: bool,
    pub filter: Option<&'a dyn Fn(ObjId) -> bool>,
    pub tint: Option<&'a Tint>,
}

/// `bake(root, opts)`: every visible, non-instanced mesh under `root` (in root's frame) into one vertex-coloured
/// geometry. Transparent glass is baked as an opaque dark tint; MeshBasic parts are skipped unless `keep_basic`.
pub fn bake(model: &mut Model, root: ObjId, o: &BakeOpts) -> BufferGeometry {
    model.graph.update_matrix_world(root, true);
    let inv = model.graph[root].matrix_world.invert();
    let mut kit = Kit::with_wear(0.0);
    let list = model.graph.subtree(root);
    'objects: for oid in list {
        let Some(part) = model.scene.meshes.get(&oid) else { continue };
        if model.instances.iter().any(|(i, _)| *i == oid) {
            continue;
        }
        let mut p = Some(oid);
        while let Some(pp) = p {
            if !model.graph[pp].visible {
                continue 'objects;
            }
            if pp == root {
                break;
            }
            p = model.graph[pp].parent();
        }
        if let Some(f) = o.filter
            && !f(oid)
        {
            continue;
        }
        let keys: Vec<String> = model.mesh_materials(oid).into_iter().map(str::to_string).collect();
        let is_array = model.material_arrays.iter().any(|(i, _)| *i == oid);
        let mm = Matrix4::multiply_matrices(&inv, &model.graph[oid].matrix_world);
        let geo = &part.geometry;
        let pick = |key: &str| -> Option<Color> {
            let mat = model.material(key)?;
            if !mat.visible {
                return None;
            }
            if mat.kind == MaterialKind::Basic && !o.keep_basic {
                return None;
            }
            let mut c = mat.color;
            if mat.transparent && mat.opacity < 0.6 {
                if mat.opacity < 0.08 {
                    return None;
                }
                c = c.lerp(Color::from_hex(0x1d2a33 as f64), 0.75);
            }
            if let Some(t) = o.tint {
                t(&mut c, mat, oid);
            }
            Some(c)
        };
        if !geo.groups.is_empty() && is_array {
            let g = if geo.index.is_some() { geo.to_non_indexed() } else { geo.clone() };
            for gr in &g.groups {
                let Some(c) = keys.get(gr.material_index).and_then(|k| pick(k)) else { continue };
                let a = g.position().f32s();
                let mut sub = BufferGeometry::new();
                sub.set_attribute(
                    "position",
                    BufferAttribute::from_f32(a[gr.start * 3..(gr.start + gr.count) * 3].to_vec(), 3),
                );
                kit.add(&sub, c, Some(&mm));
            }
        } else if let Some(c) = pick(&keys[0]) {
            kit.add(geo, c, Some(&mm));
        }
    }
    kit.geometry()
}

/// `mergeGeos(list)`: non-indexed geometries with position (+ colour, 0.6 grey where missing) concatenated, normals
/// recomputed.
pub fn merge_geos(list: &[&BufferGeometry]) -> BufferGeometry {
    let n: usize = list.iter().map(|g| g.position().count() * 3).sum();
    let mut pos = vec![0f32; n];
    let mut col = vec![0.6f64 as f32; n];
    let mut o = 0;
    for g in list {
        let p = g.position().f32s();
        pos[o..o + p.len()].copy_from_slice(p);
        if let Some(c) = g.attribute("color") {
            let c = c.f32s();
            col[o..o + c.len()].copy_from_slice(c);
        }
        o += g.position().count() * 3;
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(pos, 3));
    g.set_attribute("color", BufferAttribute::from_f32(col, 3));
    g.compute_vertex_normals();
    g.compute_bounding_sphere();
    g.compute_bounding_box();
    g
}

// ---------------------------------------------------------------------------------------- decals

/// A rectangle of the atlas in UV units (`{ u0, v0, u1, v1 }`, v down as on the canvas).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub u0: f64,
    pub v0: f64,
    pub u1: f64,
    pub v1: f64,
}

/// A decal's drawing: `fn(x, w, h)` on the sheet's context, already clipped to the cells and translated to their
/// corner (`DecalSheet.draw`'s `fn`).
pub type DecalPaint = Arc<dyn Fn(&mut Ctx2d, f64, f64) + Send + Sync>;

/// What one `draw` put into the atlas: the first cell, the span, the recipe in words and the drawing itself.
#[derive(Clone)]
pub struct DecalCell {
    pub i0: usize,
    pub span_x: f64,
    pub span_y: f64,
    pub what: String,
    pub paint: DecalPaint,
}

impl std::fmt::Debug for DecalCell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DecalCell")
            .field("i0", &self.i0)
            .field("span_x", &self.span_x)
            .field("span_y", &self.span_y)
            .field("what", &self.what)
            .finish()
    }
}

/// `new DecalSheet(size, cols, rows)`: quads on the ship showing cells of one canvas atlas, gathered into one mesh.
/// The canvas (`this.cv`, `size` x `size`) is drawn cell by cell as the builder calls `draw`; here each draw is kept
/// ([`DecalSheet::cells`]) and [`DecalSheet::paint`] replays them in that order onto a context.
pub struct DecalSheet {
    pub size: f64,
    pub cols: f64,
    pub rows: f64,
    pub pos: Vec<f64>,
    pub uv: Vec<f64>,
    pub cells: Vec<DecalCell>,
}

impl DecalSheet {
    pub fn new(size: f64, cols: f64, rows: f64) -> DecalSheet {
        DecalSheet { size, cols, rows, pos: Vec::new(), uv: Vec::new(), cells: Vec::new() }
    }

    /// `cell(i)`: `{ x, y, w, h }` in canvas pixels.
    pub fn cell(&self, i: usize) -> (f64, f64, f64, f64) {
        let cw = self.size / self.cols;
        let ch = self.size / self.rows;
        let i = i as f64;
        (i % self.cols * cw, (i / self.cols).floor() * ch, cw, ch)
    }

    /// `draw(i0, spanX, spanY, fn)`: the cells' rectangle. The drawing `paint` is kept (with `what`, its recipe in
    /// words) and made on the canvas by [`DecalSheet::paint`].
    pub fn draw(
        &mut self,
        i0: usize,
        span_x: f64,
        span_y: f64,
        what: &str,
        paint: impl Fn(&mut Ctx2d, f64, f64) + Send + Sync + 'static,
    ) -> Rect {
        let (x, y, cw, ch) = self.cell(i0);
        let w = cw * span_x;
        let h = ch * span_y;
        self.cells.push(DecalCell { i0, span_x, span_y, what: what.to_string(), paint: Arc::new(paint) });
        Rect { u0: x / self.size, v0: y / self.size, u1: (x + w) / self.size, v1: (y + h) / self.size }
    }

    /// The sheet's canvas: `size` x `size` px.
    pub fn canvas_size(&self) -> (u32, u32) {
        (self.size as u32, self.size as u32)
    }

    /// Every `draw(...)`'s calls on the canvas, in the order the builder made them: per draw `save(); beginPath();
    /// rect(c.x, c.y, w, h); clip(); translate(c.x, c.y); fn(x, w, h); restore()`. `c` is the sheet's canvas
    /// ([`DecalSheet::canvas_size`]), fresh.
    pub fn paint(&self, c: &mut Ctx2d) {
        for d in &self.cells {
            let (cx, cy, cw, ch) = self.cell(d.i0);
            let w = cw * d.span_x;
            let h = ch * d.span_y;
            c.save();
            c.begin_path();
            c.rect(cx, cy, w, h);
            c.clip();
            c.translate(cx, cy);
            (d.paint)(c, w, h);
            c.restore();
        }
    }

    /// The sheet's canvas as the JS has it once the ship is built.
    pub fn tape(&self, measure: &Measure) -> Tape {
        let (w, h) = self.canvas_size();
        let mut c = Ctx2d::with_measure(w, h, measure.clone());
        self.paint(&mut c);
        c.into_tape()
    }

    /// `place(r, m, w, h, flipU)`: a w x h quad (in its XY plane, facing +z) through `m`.
    pub fn place(&mut self, r: Rect, mm: &Matrix4, w: f64, h: f64, flip_u: bool) {
        let pts = [[-w / 2.0, -h / 2.0], [w / 2.0, -h / 2.0], [w / 2.0, h / 2.0], [-w / 2.0, h / 2.0]];
        let mut uvs = [[r.u0, r.v1], [r.u1, r.v1], [r.u1, r.v0], [r.u0, r.v0]];
        if flip_u {
            for u in uvs.iter_mut() {
                u[0] = r.u0 + r.u1 - u[0];
            }
        }
        for k in [0, 1, 2, 0, 2, 3] {
            let v = Vector3::new(pts[k][0], pts[k][1], 0.0).apply_matrix4(mm);
            self.pos.extend_from_slice(&[v.x, v.y, v.z]);
            self.uv.push(uvs[k][0]);
            self.uv.push(1.0 - uvs[k][1]);
        }
    }

    /// `mesh()`'s geometry: position, uv, computed normals.
    pub fn geometry(&self) -> BufferGeometry {
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&self.pos, 3));
        g.set_attribute("uv", BufferAttribute::from_f64(&self.uv, 2));
        g.compute_vertex_normals();
        g
    }

    /// `mesh({ lambert: false })`: the quads with an unlit MeshBasic decal (map, transparent, no depth write, polygon
    /// offset -2 / -2), render order 1.
    pub fn mesh_basic(&self, model: &mut Model, parent: ObjId, name: &str, tex: &str, key: &str) -> ObjId {
        let mat = Material {
            key: key.to_string(),
            kind: MaterialKind::Basic,
            map: Some(tex.to_string()),
            transparent: true,
            depth_write: false,
            polygon_offset: Some((-2.0, -2.0)),
            ..Material::default()
        };
        let k = model.add_material(mat);
        let id = model.add_mesh(parent, name, self.geometry(), &k);
        model.scene.meshes.get_mut(&id).unwrap().render_order = 1.0;
        id
    }

    /// `mesh()` (lambert): the quads with RenderKit's decal material on the atlas texture `tex`, render order 1.
    pub fn mesh(&self, model: &mut Model, parent: ObjId, name: &str, tex: &str, key: &str) -> ObjId {
        let mut mat = gamemats::decal(Some(tex), &Opts::default());
        mat.key = key.to_string();
        let k = model.add_material(mat);
        let id = model.add_mesh(parent, name, self.geometry(), &k);
        model.scene.meshes.get_mut(&id).unwrap().render_order = 1.0;
        id
    }
}

// ---------------------------------------------------------------------------------------- canvas drawings

/// `canvasTex(w, h, draw)`: a `w` x `h` canvas, `draw(ctx, w, h)` on it. The texture (sRGB unless `srgb: false`,
/// anisotropy 4, `repeat` wrapping) is the renderer's; this is the canvas's drawing. `measure` is the program's
/// `measureText` (`Ctx2d::new`'s under test).
pub fn canvas_tex(w: f64, h: f64, measure: &Measure, draw: impl FnOnce(&mut Ctx2d, f64, f64)) -> Tape {
    let mut c = Ctx2d::with_measure(w as u32, h as u32, measure.clone());
    draw(&mut c, w, h);
    c.into_tape()
}

/// `drawStreak`'s options: `{ col = [120, 62, 30], a = 0.75, n = 5 }`.
#[derive(Clone, Copy, Debug)]
pub struct StreakOpts {
    pub col: [f64; 3],
    pub a: f64,
    pub n: usize,
}

impl Default for StreakOpts {
    fn default() -> StreakOpts {
        StreakOpts { col: [120.0, 62.0, 30.0], a: 0.75, n: 5 }
    }
}

fn rgba(r: f64, g: f64, b: f64, a: f64) -> String {
    format!("rgba({},{},{},{})", js_num_str(r), js_num_str(g), js_num_str(b), js_num_str(a))
}

/// `drawStreak(x, w, h, r, opts)`: a rust / grime streak drawn into a cell: `n` fading runs downwards from a source
/// blob. Draws 3 numbers from `r` per run.
pub fn draw_streak(x: &mut Ctx2d, w: f64, h: f64, r: &mut Lcg, o: &StreakOpts) {
    let col = o.col;
    let a = o.a;
    for _ in 0..o.n {
        let cx = w * (0.25 + 0.5 * r.f());
        let sw = w * (0.05 + 0.12 * r.f());
        let len = h * (0.45 + 0.55 * r.f());
        let g = x.create_linear_gradient(0.0, 0.0, 0.0, len);
        x.add_color_stop(g, 0.0, &rgba(col[0], col[1], col[2], a));
        x.add_color_stop(g, 0.25, &rgba(col[0] - 10.0, col[1] - 8.0, col[2] - 5.0, a * 0.7));
        x.add_color_stop(g, 1.0, &rgba(col[0], col[1], col[2], 0.0));
        x.set_fill_gradient(g);
        x.begin_path();
        x.move_to(cx - sw / 2.0, 0.0);
        x.line_to(cx + sw / 2.0, 0.0);
        x.line_to(cx + sw * 0.2, len);
        x.line_to(cx - sw * 0.2, len);
        x.close_path();
        x.fill();
    }
    x.set_fill_style(&rgba(col[0] - 30.0, col[1] - 20.0, col[2] - 10.0, a));
    x.begin_path();
    x.ellipse(w / 2.0, h * 0.03, w * 0.18, h * 0.03, 0.0, 0.0, 6.283);
    x.fill();
}

/// `drawText`'s options: `{ font = 'bold', color = '#e8e8e0', shadow = null, size = 0.8, align = 'center',
/// family = 'Liberation Sans, Arial, sans-serif', stretch = 1 }`.
#[derive(Clone, Copy, Debug)]
pub struct TextOpts<'a> {
    pub font: &'a str,
    pub color: &'a str,
    /// `null` (or `''`) for none
    pub shadow: Option<&'a str>,
    pub size: f64,
    pub align: &'a str,
    pub family: &'a str,
    pub stretch: f64,
}

impl Default for TextOpts<'_> {
    fn default() -> Self {
        TextOpts {
            font: "bold",
            color: "#e8e8e0",
            shadow: None,
            size: 0.8,
            align: "center",
            family: "Liberation Sans, Arial, sans-serif",
            stretch: 1.0,
        }
    }
}

/// `drawText(x, w, h, txt, opts)`: stencil text (white-on-black stencils, hull numbers with a shadow), centred on
/// the cell's middle line.
pub fn draw_text(x: &mut Ctx2d, w: f64, h: f64, txt: &str, o: &TextOpts) {
    x.save();
    x.set_font(&format!("{} {}px {}", o.font, js_num_str(m::round(h * o.size)), o.family));
    x.set_text_align(o.align);
    x.set_text_baseline("middle");
    let tx = if o.align == "center" {
        w / 2.0
    } else if o.align == "left" {
        h * 0.1
    } else {
        w - h * 0.1
    };
    x.translate(tx, h / 2.0);
    x.scale(o.stretch, 1.0);
    if let Some(shadow) = o.shadow.filter(|s| !s.is_empty()) {
        x.set_fill_style(shadow);
        x.fill_text(txt, h * 0.05, h * 0.05);
    }
    x.set_fill_style(o.color);
    x.fill_text(txt, 0.0, 0.0);
    x.restore();
}

/// `drawGlyphs`'s options: `{ color = 'rgba(150,240,255,0.9)', rows = 2 }`.
#[derive(Clone, Copy, Debug)]
pub struct GlyphOpts<'a> {
    pub color: &'a str,
    pub rows: usize,
}

impl Default for GlyphOpts<'_> {
    fn default() -> Self {
        GlyphOpts { color: "rgba(150,240,255,0.9)", rows: 2 }
    }
}

/// `drawGlyphs(x, w, h, r, opts)`: the RUNAWAY machines' glyphs, rows of angular marks (their "stencils" over old
/// markings). Draws 2 numbers from `r` per glyph.
pub fn draw_glyphs(x: &mut Ctx2d, w: f64, h: f64, r: &mut Lcg, o: &GlyphOpts) {
    x.save();
    x.set_stroke_style(o.color);
    x.set_fill_style(o.color);
    x.set_line_width(m::max(2.0, h * 0.05));
    let rows = o.rows as f64;
    let rh = h / rows;
    for j in 0..o.rows {
        let j = j as f64;
        let mut cx = w * 0.04;
        let y0 = j * rh + rh * 0.2;
        let gh = rh * 0.6;
        while cx < w * 0.94 {
            let gw = gh * (0.35 + 0.5 * r.f());
            x.begin_path();
            let k = (r.f() * 5.0).floor();
            if k == 0.0 {
                x.move_to(cx, y0);
                x.line_to(cx + gw, y0);
                x.line_to(cx + gw, y0 + gh);
            } else if k == 1.0 {
                x.move_to(cx, y0 + gh);
                x.line_to(cx + gw / 2.0, y0);
                x.line_to(cx + gw, y0 + gh);
            } else if k == 2.0 {
                x.rect(cx, y0 + gh * 0.3, gw, gh * 0.4);
            } else if k == 3.0 {
                x.move_to(cx, y0);
                x.line_to(cx, y0 + gh);
                x.move_to(cx, y0 + gh / 2.0);
                x.line_to(cx + gw, y0 + gh / 2.0);
            } else {
                x.move_to(cx + gw / 2.0, y0);
                x.line_to(cx + gw / 2.0, y0 + gh);
                x.move_to(cx, y0 + gh * 0.2);
                x.line_to(cx + gw, y0 + gh * 0.8);
            }
            x.stroke();
            cx += gw + gh * 0.25;
        }
    }
    x.restore();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lcg_matches_its_definition() {
        let mut r = rng(3.0);
        let a = r.f();
        let want = ((1664525u64 * 3 + 1013904223) & 0xffff_ffff) as f64 / 4294967296.0;
        assert_eq!(a, want);
        assert_eq!(rng(0.0).0, 1);
    }
}
