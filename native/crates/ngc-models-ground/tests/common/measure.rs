//! TODO(kit): a copy of ngc-models-air/src/measure.rs (the ground crate has no dependency on the air crate, and the
//! workspace manifest is the orchestrator's): replace with `use ngc_models_air::measure` when ngc-models-ground gets
//! ngc-models-air as a dev-dependency. Changed: `png` writes stored (uncompressed) deflate blocks (no flate2 here).
//!
//! The instrument (models-audit-air brief goal 1): measure a built [`Model`] without a window. Native code, not a port:
//! it reads a model, it never builds one.
//!
//! - [`Soup::of`]: every visible triangle of the model's nearest level of detail, in world space (instanced meshes
//!   expanded, skinned meshes posed through their bones as three's `applyBoneTransform` does, morph influences applied).
//! - Bounds, slab bounds (the triangles cut by an axis range), rays (nearest hit) against the soup.
//! - [`Mask`]: an orthographic silhouette rasterised from the soup at a stated scale (side = looking from +x at the
//!   model's left, z to the right; top = from +y, z to the right; front = from -z, x to the right), written as an
//!   8-bit greyscale PNG; a reference mask from a traced profile (the station tables of `*trace.rs`); intersection over
//!   union and the largest edge gap of one mask against another.
//!
//! The axis convention is the models': x right, y up, nose along -z, metres.

use ngc_core::three::{Matrix4, ObjId, Vector3};
use ngc_geo::{MaterialKind, Model};
use std::collections::HashSet;

/// One triangle in world space and the index of the mesh object it came from ([`Soup::names`]).
#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub p: [Vector3; 3],
    pub obj: usize,
}

/// World-space triangles of a model.
#[derive(Clone, Debug, Default)]
pub struct Soup {
    pub tris: Vec<Tri>,
    /// the source object's name and the names of its ancestors joined by '/', root first, per mesh
    pub names: Vec<String>,
}

/// Axis-aligned bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vector3,
    pub max: Vector3,
}

impl Bounds {
    pub const EMPTY: Bounds = Bounds {
        min: Vector3 { x: f64::INFINITY, y: f64::INFINITY, z: f64::INFINITY },
        max: Vector3 { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY, z: f64::NEG_INFINITY },
    };
    pub fn add(&mut self, p: Vector3) {
        self.min = Vector3::new(self.min.x.min(p.x), self.min.y.min(p.y), self.min.z.min(p.z));
        self.max = Vector3::new(self.max.x.max(p.x), self.max.y.max(p.y), self.max.z.max(p.z));
    }
    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x
    }
    pub fn size(&self) -> Vector3 {
        self.max.sub(self.min)
    }
}

/// An axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

pub fn comp(v: Vector3, a: Axis) -> f64 {
    match a {
        Axis::X => v.x,
        Axis::Y => v.y,
        Axis::Z => v.z,
    }
}

fn visible(m: &Model, id: ObjId, hidden: &HashSet<ObjId>) -> bool {
    let mut at = Some(id);
    while let Some(i) = at {
        if !m.graph[i].visible || hidden.contains(&i) {
            return false;
        }
        at = m.graph[i].parent();
    }
    true
}

fn path(m: &Model, id: ObjId) -> String {
    let mut names = vec![];
    let mut at = Some(id);
    while let Some(i) = at {
        names.push(m.graph[i].name.clone());
        at = m.graph[i].parent();
    }
    names.reverse();
    names.join("/")
}

/// A skinned / morphed vertex in world space (three's `getVertexPosition` + `applyBoneTransform`, then the mesh's
/// world matrix).
fn skinned_vertex(m: &Model, id: ObjId, i: usize) -> Vector3 {
    let g = &m.scene.meshes[&id].geometry;
    let p = g.position();
    let base = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i));
    let mut v = base;
    if let Some((_, targets)) = m.morph_targets.iter().find(|(obj, _)| *obj == id) {
        if let Some((_, list)) = targets.attributes.first() {
            for (k, target) in list.iter().enumerate() {
                let delta = Vector3::new(target.get_x(i), target.get_y(i), target.get_z(i));
                let delta = if targets.relative { delta } else { delta.sub(base) };
                v = v.add_scaled_vector(delta, targets.influences[k]);
            }
        }
    }
    let Some(skin) = m.skins.iter().find(|s| s.mesh == id) else {
        return v.apply_matrix4(&m.graph[id].matrix_world);
    };
    let bound = v.apply_matrix4(&skin.bind_matrix);
    let si = g.attribute("skinIndex").unwrap();
    let sw = g.attribute("skinWeight").unwrap();
    let mut out = Vector3::ZERO;
    for k in 0..4 {
        let w = sw.get_component(i, k);
        if w != 0.0 {
            let j = si.get_component(i, k) as usize;
            let mat = m.graph[skin.bones[j]].matrix_world.multiply(&skin.inverse_bind_matrices[j]);
            out = out.add_scaled_vector(bound.apply_matrix4(&mat), w);
        }
    }
    out.apply_matrix4(&skin.bind_matrix_inverse).apply_matrix4(&m.graph[id].matrix_world)
}

impl Soup {
    /// Every visible triangle of `model` (world matrices updated first) at its nearest level of detail, keeping the
    /// meshes whose path (`root/../name`) passes `keep`. Lines, points and sprites are left out.
    pub fn of(model: &mut Model, keep: &dyn Fn(&str) -> bool) -> Soup {
        model.update_matrix_world();
        let mut hidden = HashSet::new();
        for (_, levels) in &model.lods {
            for (id, _) in levels.iter().skip(1) {
                hidden.insert(*id);
            }
        }
        let mut soup = Soup::default();
        let mut ids: Vec<ObjId> = model.scene.meshes.keys().copied().collect();
        ids.sort();
        for id in ids {
            if !visible(model, id, &hidden) {
                continue;
            }
            let part = &model.scene.meshes[&id];
            let kinds: Vec<MaterialKind> =
                model.mesh_materials(id).iter().filter_map(|k| model.material(k)).map(|mt| mt.kind).collect();
            if kinds.iter().any(|k| matches!(k, MaterialKind::Line | MaterialKind::Points | MaterialKind::Sprite)) {
                continue;
            }
            // RenderKit levels (lod.rs `rangeView`): a material drawn only from `near` metres out is a far level
            let far_level = model.mesh_materials(id).iter().filter_map(|k| model.material(k)).any(|mt| {
                mt.patches.iter().any(|p| {
                    p.strip_prefix("rklod:")
                        .and_then(|r| r.split(':').next())
                        .and_then(|n| n.parse::<f64>().ok())
                        .is_some_and(|near| near > 0.0)
                })
            });
            if far_level {
                continue;
            }
            if kinds.iter().all(|k| matches!(k, MaterialKind::Shader)) && !kinds.is_empty() {
                // shader-drawn effects (heat haze, glows) are not body
                continue;
            }
            let name = path(model, id);
            if !keep(&name) {
                continue;
            }
            let g = &part.geometry;
            let n = g.position().count();
            if n == 0 {
                continue;
            }
            let skinned = model.skins.iter().any(|s| s.mesh == id) || model.morph_targets.iter().any(|(o, _)| *o == id);
            let world: Vec<Vector3> = if skinned {
                (0..n).map(|i| skinned_vertex(model, id, i)).collect()
            } else {
                let p = g.position();
                (0..n).map(|i| Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i))).collect()
            };
            let index: Vec<usize> = match g.index_u32() {
                Some(ix) => ix.iter().map(|&i| i as usize).collect(),
                None => (0..n).collect(),
            };
            let (start, count) = g.draw_range;
            let start = start.max(0.0) as usize;
            let end = if count.is_finite() { (start + count as usize).min(index.len()) } else { index.len() };
            let mats: Vec<Matrix4> = if skinned {
                vec![Matrix4::IDENTITY]
            } else if let Some((_, inst)) = model.instances.iter().find(|(o, _)| *o == id) {
                let cnt = model.instance_counts.iter().find(|(o, _)| *o == id).map(|(_, c)| *c).unwrap_or(inst.len());
                inst.iter().take(cnt).map(|im| model.graph[id].matrix_world.multiply(im)).collect()
            } else {
                vec![model.graph[id].matrix_world]
            };
            let obj = soup.names.len();
            soup.names.push(name);
            for mw in &mats {
                let mut k = start;
                while k + 2 < end {
                    let p = [
                        world[index[k]].apply_matrix4(mw),
                        world[index[k + 1]].apply_matrix4(mw),
                        world[index[k + 2]].apply_matrix4(mw),
                    ];
                    soup.tris.push(Tri { p, obj });
                    k += 3;
                }
            }
        }
        soup
    }

    /// The triangles whose mesh path passes `keep`.
    pub fn filter(&self, keep: &dyn Fn(&str) -> bool) -> Soup {
        let ok: Vec<bool> = self.names.iter().map(|n| keep(n)).collect();
        Soup { tris: self.tris.iter().filter(|t| ok[t.obj]).copied().collect(), names: self.names.clone() }
    }

    /// The triangles `keep` passes (a geometric clip: what lies under the belly, outboard of the body...).
    pub fn retain(&self, keep: &dyn Fn(&Tri) -> bool) -> Soup {
        Soup { tris: self.tris.iter().filter(|t| keep(t)).copied().collect(), names: self.names.clone() }
    }

    /// Every triangle moved by `m` (to put a model in another's frame).
    pub fn transformed(&self, m: &Matrix4) -> Soup {
        Soup {
            tris: self
                .tris
                .iter()
                .map(|t| Tri {
                    p: [t.p[0].apply_matrix4(m), t.p[1].apply_matrix4(m), t.p[2].apply_matrix4(m)],
                    obj: t.obj,
                })
                .collect(),
            names: self.names.clone(),
        }
    }

    pub fn bounds(&self) -> Bounds {
        let mut b = Bounds::EMPTY;
        for t in &self.tris {
            for p in t.p {
                b.add(p);
            }
        }
        b
    }

    /// The bounds of the surface inside `lo <= axis <= hi`: the triangles' vertices inside the slab and the points
    /// where their edges cross its two planes.
    pub fn slab(&self, axis: Axis, lo: f64, hi: f64) -> Bounds {
        let mut b = Bounds::EMPTY;
        for t in &self.tris {
            for i in 0..3 {
                let (a, c) = (t.p[i], t.p[(i + 1) % 3]);
                let (ka, kc) = (comp(a, axis), comp(c, axis));
                if ka >= lo && ka <= hi {
                    b.add(a);
                }
                for plane in [lo, hi] {
                    if (ka - plane) * (kc - plane) < 0.0 {
                        let s = (plane - ka) / (kc - ka);
                        b.add(a.lerp(c, s));
                    }
                }
            }
        }
        b
    }

    /// The bounds inside a box (vertices inside it and edge crossings of its six planes, kept when inside).
    pub fn in_box(&self, lo: Vector3, hi: Vector3) -> Bounds {
        let inside = |p: Vector3| {
            p.x >= lo.x - 1e-9
                && p.x <= hi.x + 1e-9
                && p.y >= lo.y - 1e-9
                && p.y <= hi.y + 1e-9
                && p.z >= lo.z - 1e-9
                && p.z <= hi.z + 1e-9
        };
        let mut b = Bounds::EMPTY;
        for t in &self.tris {
            for i in 0..3 {
                let (a, c) = (t.p[i], t.p[(i + 1) % 3]);
                if inside(a) {
                    b.add(a);
                }
                for axis in [Axis::X, Axis::Y, Axis::Z] {
                    for plane in [comp(lo, axis), comp(hi, axis)] {
                        let (ka, kc) = (comp(a, axis), comp(c, axis));
                        if (ka - plane) * (kc - plane) < 0.0 {
                            let q = a.lerp(c, (plane - ka) / (kc - ka));
                            if inside(q) {
                                b.add(q);
                            }
                        }
                    }
                }
            }
        }
        b
    }

    /// The nearest hit of a ray (both faces), as (distance, point, mesh path).
    pub fn ray(&self, origin: Vector3, dir: Vector3) -> Option<(f64, Vector3, &str)> {
        let d = dir.normalize();
        let mut best: Option<(f64, usize)> = None;
        for (k, t) in self.tris.iter().enumerate() {
            let e1 = t.p[1].sub(t.p[0]);
            let e2 = t.p[2].sub(t.p[0]);
            let h = d.cross(e2);
            let a = e1.dot(h);
            if a.abs() < 1e-12 {
                continue;
            }
            let f = 1.0 / a;
            let s = origin.sub(t.p[0]);
            let u = f * s.dot(h);
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let q = s.cross(e1);
            let v = f * d.dot(q);
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let dist = f * e2.dot(q);
            if dist > 1e-9 && best.is_none_or(|(b, _)| dist < b) {
                best = Some((dist, k));
            }
        }
        best.map(|(dist, k)| (dist, origin.add_scaled_vector(d, dist), self.names[self.tris[k].obj].as_str()))
    }

    /// The distinct mesh paths that hold at least one triangle.
    pub fn paths(&self) -> Vec<&str> {
        let mut used = vec![false; self.names.len()];
        for t in &self.tris {
            used[t.obj] = true;
        }
        self.names.iter().enumerate().filter(|(i, _)| used[*i]).map(|(_, n)| n.as_str()).collect()
    }
}

/// An orthographic view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// the profile: u = z (the nose, at -z, on the left of the image), v = y up
    Side,
    /// the plan from above with the nose to the left: u = z, v = -x (the left wing up the image)
    Top,
    /// from ahead: u = x, v = y
    Front,
    /// from ahead, transposed (the front traces are per row): u = y, v = x
    FrontRows,
}

impl View {
    /// (u, v) of a point in this view.
    pub fn uv(self, p: Vector3) -> (f64, f64) {
        match self {
            View::Side => (p.z, p.y),
            View::Top => (p.z, -p.x),
            View::Front => (p.x, p.y),
            View::FrontRows => (p.y, p.x),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            View::Side => "side",
            View::Top => "top",
            View::Front | View::FrontRows => "front",
        }
    }
}

/// A binary mask on a pixel grid: pixel (i, j) covers u in [u0 + i/s, u0 + (i+1)/s), v in [v1 - (j+1)/s, v1 - j/s).
#[derive(Clone, Debug)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    /// pixels per metre
    pub s: f64,
    pub u0: f64,
    /// the top edge's v
    pub v1: f64,
    pub px: Vec<u8>,
}

impl Mask {
    pub fn new(u0: f64, u1: f64, v0: f64, v1: f64, s: f64) -> Mask {
        let w = ((u1 - u0) * s).ceil().max(1.0) as usize;
        let h = ((v1 - v0) * s).ceil().max(1.0) as usize;
        Mask { w, h, s, u0, v1, px: vec![0; w * h] }
    }
    pub fn same_grid(&self) -> Mask {
        Mask { px: vec![0; self.w * self.h], ..self.clone() }
    }
    fn to_px(&self, u: f64, v: f64) -> (f64, f64) {
        ((u - self.u0) * self.s, (self.v1 - v) * self.s)
    }
    /// The centre of pixel (i, j) in view coordinates.
    pub fn centre(&self, i: usize, j: usize) -> (f64, f64) {
        (self.u0 + (i as f64 + 0.5) / self.s, self.v1 - (j as f64 + 0.5) / self.s)
    }

    /// Fill a triangle given in view coordinates (pixel centres inside, top-left rule ignored: a mask, not a picture).
    pub fn fill_tri(&mut self, a: (f64, f64), b: (f64, f64), c: (f64, f64)) {
        let (a, b, c) = (self.to_px(a.0, a.1), self.to_px(b.0, b.1), self.to_px(c.0, c.1));
        let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if area.abs() < 1e-12 {
            return;
        }
        let x0 = a.0.min(b.0).min(c.0).floor().max(0.0) as usize;
        let x1 = (a.0.max(b.0).max(c.0).ceil() as isize).min(self.w as isize - 1);
        let y0 = a.1.min(b.1).min(c.1).floor().max(0.0) as usize;
        let y1 = (a.1.max(b.1).max(c.1).ceil() as isize).min(self.h as isize - 1);
        if x1 < 0 || y1 < 0 {
            return;
        }
        let edge = |p: (f64, f64), q: (f64, f64), x: f64, y: f64| (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0);
        for j in y0..=y1 as usize {
            for i in x0..=x1 as usize {
                let (x, y) = (i as f64 + 0.5, j as f64 + 0.5);
                let (e0, e1, e2) = (edge(a, b, x, y), edge(b, c, x, y), edge(c, a, x, y));
                if (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0) {
                    self.px[j * self.w + i] = 1;
                }
            }
        }
    }

    /// The silhouette of a soup in a view.
    pub fn draw_soup(&mut self, soup: &Soup, view: View) {
        for t in &soup.tris {
            self.fill_tri(view.uv(t.p[0]), view.uv(t.p[1]), view.uv(t.p[2]));
        }
    }

    /// Fill a traced profile: per station u, the span [lo, hi] in v (`None` samples skipped, as the tracer's masked
    /// columns are). Consecutive stations are joined as quads.
    pub fn fill_profile(&mut self, cols: &[(f64, f64, f64)]) {
        for w in cols.windows(2) {
            let (u0, lo0, hi0) = w[0];
            let (u1, lo1, hi1) = w[1];
            if u1 - u0 > 0.2 {
                continue;
            }
            self.fill_tri((u0, lo0), (u1, lo1), (u1, hi1));
            self.fill_tri((u0, lo0), (u1, hi1), (u0, hi0));
        }
    }

    pub fn count(&self) -> usize {
        self.px.iter().filter(|&&p| p != 0).count()
    }

    /// Intersection over union with another mask on the same grid, counted only over the columns `cols` allows
    /// (u of the column centre).
    pub fn iou(&self, other: &Mask, cols: &dyn Fn(f64) -> bool) -> f64 {
        let (mut inter, mut uni) = (0usize, 0usize);
        for i in 0..self.w {
            let (u, _) = self.centre(i, 0);
            if !cols(u) {
                continue;
            }
            for j in 0..self.h {
                let (a, b) = (self.px[j * self.w + i] != 0, other.px[j * self.w + i] != 0);
                if a && b {
                    inter += 1;
                }
                if a || b {
                    uni += 1;
                }
            }
        }
        if uni == 0 { 1.0 } else { inter as f64 / uni as f64 }
    }

    /// The column's filled extent in v: (top v, bottom v).
    pub fn column(&self, i: usize) -> Option<(f64, f64)> {
        let mut top = None;
        let mut bottom = None;
        for j in 0..self.h {
            if self.px[j * self.w + i] != 0 {
                if top.is_none() {
                    top = Some(j);
                }
                bottom = Some(j);
            }
        }
        match (top, bottom) {
            (Some(t), Some(b)) => Some((self.v1 - t as f64 / self.s, self.v1 - (b + 1) as f64 / self.s)),
            _ => None,
        }
    }

    /// The largest difference of the upper and lower edges, column by column, over the columns both masks fill and
    /// `cols` allows: (gap in metres, the column's u, "upper" / "lower").
    pub fn max_gap(&self, other: &Mask, cols: &dyn Fn(f64) -> bool) -> (f64, f64, &'static str) {
        let mut worst = (0.0, 0.0, "-");
        for i in 0..self.w {
            let (u, _) = self.centre(i, 0);
            if !cols(u) {
                continue;
            }
            if let (Some(a), Some(b)) = (self.column(i), other.column(i)) {
                let up = (a.0 - b.0).abs();
                let lo = (a.1 - b.1).abs();
                if up > worst.0 {
                    worst = (up, u, "upper");
                }
                if lo > worst.0 {
                    worst = (lo, u, "lower");
                }
            }
        }
        worst
    }

    /// An overlay picture: the model's mask (`self`) in blue, the reference in red, both in purple, as an RGB PNG.
    pub fn overlay_png(&self, reference: &Mask) -> Vec<u8> {
        let mut rgb = vec![255u8; self.w * self.h * 3];
        for k in 0..self.w * self.h {
            let (a, b) = (self.px[k] != 0, reference.px[k] != 0);
            let c: [u8; 3] = match (a, b) {
                (true, true) => [150, 110, 170],
                (true, false) => [40, 90, 230],
                (false, true) => [230, 40, 40],
                _ => [255, 255, 255],
            };
            rgb[k * 3..k * 3 + 3].copy_from_slice(&c);
        }
        png(self.w, self.h, 3, &rgb)
    }

    /// The mask alone, black on white (8-bit grey).
    pub fn png(&self) -> Vec<u8> {
        let grey: Vec<u8> = self.px.iter().map(|&p| if p != 0 { 0 } else { 255 }).collect();
        png(self.w, self.h, 1, &grey)
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// zlib with stored deflate blocks (the copy's replacement for flate2).
fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut z = vec![0x78, 0x01];
    let chunks: Vec<&[u8]> = if raw.is_empty() { vec![&[][..]] } else { raw.chunks(65535).collect() };
    for (i, c) in chunks.iter().enumerate() {
        z.push(if i + 1 == chunks.len() { 1 } else { 0 });
        let n = c.len() as u16;
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&(!n).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    z
}

/// A PNG (colour type grey or RGB, 8 bits), zlib-wrapped (stored blocks).
pub fn png(w: usize, h: usize, channels: usize, data: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * channels + 1) * h);
    for j in 0..h {
        raw.push(0);
        raw.extend_from_slice(&data[j * w * channels..(j + 1) * w * channels]);
    }
    let z = zlib_stored(&raw);
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut chunk = |ty: &[u8], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let mut c = ty.to_vec();
        c.extend_from_slice(body);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc32(&c).to_be_bytes());
    };
    let mut ihdr = vec![];
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, if channels == 3 { 2 } else { 0 }, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

/// The columns of a traced profile with both edges present: `(u, lo, hi)`.
pub fn profile(cols: &[(f64, Option<f64>, Option<f64>)]) -> Vec<(f64, f64, f64)> {
    cols.iter().filter_map(|&(u, a, b)| Some((u, a?.min(b?), a?.max(b?)))).collect()
}

/// A half-width profile (top view traces store the half width about the centre line): `(u, -hw, hw)` in the top
/// view's v (= -x, symmetric).
pub fn half_width(cols: &[(f64, Option<f64>)]) -> Vec<(f64, f64, f64)> {
    cols.iter().filter_map(|&(u, hw)| Some((u, -hw?, hw?))).collect()
}

/// A row of a dimension table: what, the reference figure, its source, the model's figure.
#[derive(Clone, Debug)]
pub struct Row {
    pub group: &'static str,
    pub what: String,
    pub real: f64,
    pub source: &'static str,
    pub model: f64,
}

impl Row {
    pub fn ratio(&self) -> f64 {
        self.model / self.real
    }
    pub fn off(&self) -> f64 {
        (self.ratio() - 1.0).abs()
    }
}

/// The rows as a markdown table (ratio as model / real, flagged when off by more than `flag`).
pub fn table(rows: &[Row], flag: f64) -> String {
    let mut s = String::from(
        "| Group | Item | Real (m) | Source | Model (m) | Model / real | |\n|---|---|---|---|---|---|---|\n",
    );
    for r in rows {
        s += &format!(
            "| {} | {} | {:.3} | {} | {:.3} | {:.3} | {} |\n",
            r.group,
            r.what,
            r.real,
            r.source,
            r.model,
            r.ratio(),
            if r.off() > flag { "**OFF**" } else { "" }
        );
    }
    s
}

/// One view's fit of a model mask against a traced outline, compared station by station as the tracer took the
/// drawing (fit.mjs's method): per traced station, the model's filled run through the traced span's middle (parts
/// that do not touch the body there do not count), the overlap and union of the two spans, the edge gaps.
#[derive(Clone, Debug, Default)]
pub struct Fit {
    /// stations compared
    pub n: usize,
    /// sum of overlaps / sum of unions (span lengths: the IoU of the two silhouettes over the compared stations)
    pub iou: f64,
    /// the largest edge gap (m), its station and edge
    pub max_gap: f64,
    pub at: f64,
    pub edge: &'static str,
    /// the five worst stations: (u, gap, edge)
    pub worst: Vec<(f64, f64, &'static str)>,
    /// mean absolute edge gap (m)
    pub mean_gap: f64,
}

impl Mask {
    /// The filled run of column `i` that contains v (or the nearest filled run within `reach` metres): (lo, hi).
    pub fn run_at(&self, i: usize, v: f64, reach: f64) -> Option<(f64, f64)> {
        if i >= self.w {
            return None;
        }
        let jc = ((self.v1 - v) * self.s).floor() as isize;
        let r = (reach * self.s).ceil() as isize;
        let filled = |j: isize| j >= 0 && (j as usize) < self.h && self.px[j as usize * self.w + i] != 0;
        let mut j0 = None;
        for d in 0..=r {
            if filled(jc + d) {
                j0 = Some(jc + d);
                break;
            }
            if filled(jc - d) {
                j0 = Some(jc - d);
                break;
            }
        }
        let j0 = j0?;
        let (mut a, mut b) = (j0, j0);
        while filled(a - 1) {
            a -= 1;
        }
        while filled(b + 1) {
            b += 1;
        }
        Some((self.v1 - (b + 1) as f64 / self.s, self.v1 - a as f64 / self.s))
    }

    /// The fit of this mask (the model) against traced spans `(u, lo, hi)`, over the stations `keep` allows; `runs`:
    /// the model run through the span's middle (as the tracer took the body), else the column's extreme pixels.
    pub fn fit(&self, spans: &[(f64, f64, f64)], keep: &dyn Fn(f64) -> bool, runs: bool) -> Fit {
        let (mut inter, mut uni, mut sum_gap) = (0.0, 0.0, 0.0);
        let mut all: Vec<(f64, f64, &'static str)> = vec![];
        let mut n = 0;
        for &(u, lo, hi) in spans {
            if !keep(u) || hi <= lo {
                continue;
            }
            let i = ((u - self.u0) * self.s).floor();
            if i < 0.0 {
                continue;
            }
            n += 1;
            let got = if runs {
                self.run_at(i as usize, (lo + hi) / 2.0, (hi - lo) / 2.0)
            } else {
                self.column(i as usize).map(|(t, b)| (b, t))
            };
            match got {
                Some((mlo, mhi)) => {
                    let ov = (hi.min(mhi) - lo.max(mlo)).max(0.0);
                    inter += ov;
                    uni += (hi - lo) + (mhi - mlo) - ov;
                    let (gt, gb) = ((mhi - hi).abs(), (mlo - lo).abs());
                    sum_gap += gt + gb;
                    all.push((u, gt, "upper"));
                    all.push((u, gb, "lower"));
                }
                None => {
                    uni += hi - lo;
                    sum_gap += hi - lo;
                    all.push((u, hi - lo, "missing"));
                }
            }
        }
        all.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        // the worst five, one per 0.25 m of station
        let mut worst: Vec<(f64, f64, &'static str)> = vec![];
        for w in &all {
            if worst.len() == 5 {
                break;
            }
            if worst.iter().all(|x| (x.0 - w.0).abs() > 0.25) {
                worst.push(*w);
            }
        }
        let (at, max_gap, edge) = all.first().copied().unwrap_or((0.0, 0.0, "-"));
        Fit {
            n,
            iou: if uni > 0.0 { inter / uni } else { 1.0 },
            max_gap,
            at,
            edge: if max_gap > 0.0 { edge } else { "-" },
            worst,
            mean_gap: if n > 0 { sum_gap / (2 * n) as f64 } else { 0.0 },
        }
    }

    /// An overlay picture of the model (blue), the traced spans (red outline), overlap purple: RGB PNG.
    pub fn overlay_spans_png(&self, spans: &[(f64, f64, f64)]) -> Vec<u8> {
        let mut r = self.same_grid();
        r.fill_profile(spans);
        self.overlay_png(&r)
    }
}

/// A side or top trace's columns as spans: side `(z, top, bottom)` -> `(z, bottom, top)`.
pub fn side_spans(cols: &[(f64, Option<f64>, Option<f64>)]) -> Vec<(f64, f64, f64)> {
    cols.iter().filter_map(|&(z, t, b)| Some((z, b?, t?))).collect()
}

/// A top trace's half widths as spans in the top view (v = -x): `(z, -hw, hw)`.
pub fn top_spans(cols: &[(f64, Option<f64>)]) -> Vec<(f64, f64, f64)> {
    cols.iter().filter_map(|&(z, hw)| Some((z, -hw?, hw?))).collect()
}

/// A front trace's rows `(y, left, right)` as spans in the transposed front view (u = y, v = x): `(y, -left, right)`.
pub fn front_spans(rows: &[(f64, Option<f64>, Option<f64>)]) -> Vec<(f64, f64, f64)> {
    rows.iter().filter_map(|&(y, l, r)| Some((y, -l?, r?))).collect()
}

/// The model's mask in a view over the spans' extent (plus a margin) at `s` px/m.
pub fn mask_for(soup: &Soup, view: View, spans: &[(f64, f64, f64)], s: f64, margin: f64) -> Mask {
    let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for &(u, lo, hi) in spans {
        u0 = u0.min(u);
        u1 = u1.max(u);
        v0 = v0.min(lo);
        v1 = v1.max(hi);
    }
    let mut m = Mask::new(u0 - margin, u1 + margin, v0 - margin, v1 + margin, s);
    m.draw_soup(soup, view);
    m
}
