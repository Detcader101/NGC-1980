//! `game/js/renderkit/lod.js` as data: levels of detail that never pop (a screen-door cross-fade per fragment over
//! +-[`BAND`] of each switch distance). What a model build decides is recorded here; the dissolve shader and the
//! per-frame switching (`updateLODs`: whole levels on and off by the root's bounding sphere against each band) are the
//! renderer's.
//!
//! `rangeView(m, near, far)` draws a material only within [near, far] metres: in the JS a prototype view of the
//! material (`Object.create`: every property reads through, its own id, the program key `|rklod:<near>:<far>`), one
//! per (material, range). Here a view is a [`Material`] entry of its own, keyed `<base>@<near>:<far>`, with the patch
//! `rklod:<near>:<far>` appended and `extra` `("rkRangeOf", <base key>)`; a change the JS makes to the base later
//! reaches its views through [`set_base`].

use ngc_core::jsutil::js_num_str;
use ngc_core::three::ObjId;
use ngc_geo::{Box3, Material, Model};

/// `BAND`: the cross-fade band, +-12 % of the switch distance.
pub const BAND: f64 = 0.12;

fn num(x: f64) -> String {
    if x == f64::INFINITY { "Infinity".to_string() } else { js_num_str(x) }
}

/// The base material a view was made from (the key itself for a base).
pub fn base_of(model: &Model, key: &str) -> String {
    model
        .material(key)
        .and_then(|m| m.extra.iter().find(|(k, _)| k == "rkRangeOf").map(|(_, v)| v.clone()))
        .unwrap_or_else(|| key.to_string())
}

/// `rangeView(m, near, far)`: the view's key (created on first use; `m` itself when the range is everything).
pub fn range_view(model: &mut Model, key: &str, near: f64, far: f64) -> String {
    let positive = near > 0.0; // `!(near > 0)`: NaN counts as not positive
    if !positive && !far.is_finite() {
        return key.to_string();
    }
    let base = base_of(model, key); // never a view of a view
    let tag = format!("{}:{}", num(near), num(far));
    let vk = format!("{base}@{tag}");
    if model.material(&vk).is_some() {
        return vk;
    }
    let mut v: Material = model.material(&base).expect("base material").clone();
    v.key = vk.clone();
    v.patches.push(format!("rklod:{tag}"));
    v.extra.push(("rkRangeOf".to_string(), base));
    model.add_material(v)
}

/// The views of every material of one mesh (`o.material = rangeView(...)`, arrays element by element).
fn view_mesh(model: &mut Model, o: ObjId, near: f64, far: f64) {
    if let Some(i) = model.material_arrays.iter().position(|(id, _)| *id == o) {
        let keys = model.material_arrays[i].1.clone();
        let views: Vec<String> = keys.iter().map(|k| range_view(model, k, near, far)).collect();
        model.scene.meshes.get_mut(&o).unwrap().material = views[0].clone();
        model.material_arrays[i].1 = views;
    } else if let Some(p) = model.scene.meshes.get(&o) {
        let k = p.material.clone();
        let v = range_view(model, &k, near, far);
        model.scene.meshes.get_mut(&o).unwrap().material = v;
    }
}

/// Applies a change the JS makes to a base material (`faceM.color.setRGB(..)`, `dm.opacity = ..`) to it and to every
/// view of it (they read it through their prototype).
pub fn set_base(model: &mut Model, base: &str, f: impl Fn(&mut Material)) {
    for m in model.materials.iter_mut() {
        if m.key == base || m.extra.iter().any(|(k, v)| k == "rkRangeOf" && v == base) {
            f(m);
        }
    }
}

/// One level: drawn from `near` to `far` metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub object: ObjId,
    pub near: f64,
    pub far: f64,
}

/// An entry of the LOD registry: authored levels under a root (`createLOD`) or one dissolving mesh (`detail`).
#[derive(Clone, Debug, PartialEq)]
pub struct LodEntry {
    pub root: ObjId,
    pub levels: Vec<Level>,
    /// the radius the switching widens each band by: the root's bounding sphere (`createLOD`: the precise box of the
    /// whole root; `detail`: the mesh geometry's bounding sphere, centre `c` in the mesh's frame)
    pub r: f64,
    pub c: Option<[f64; 3]>,
    pub detail: bool,
}

/// `createLOD(root, levels)`: `levels` are (object, far) with the last far `None` (to the horizon).
pub fn create_lod(model: &mut Model, root: ObjId, levels: &[(ObjId, Option<f64>)]) -> LodEntry {
    let mut near = 0.0;
    let mut ls = Vec::new();
    for (i, &(object, far)) in levels.iter().enumerate() {
        let far = if i == levels.len() - 1 { f64::INFINITY } else { far.expect("far") };
        ls.push(Level { object, near, far });
        near = far;
    }
    for l in &ls {
        for o in model.graph.subtree(l.object) {
            if model.scene.meshes.contains_key(&o) {
                view_mesh(model, o, l.near, l.far);
            }
        }
    }
    model.graph.update_matrix_world(root, true);
    let r = radius_of(model, root);
    LodEntry { root, levels: ls, r, c: None, detail: false }
}

/// `radiusOf(object)`: `new Box3().setFromObject(object, true)` (every vertex in world space, hidden objects too) and
/// its bounding sphere's radius; 1 when empty.
pub fn radius_of(model: &Model, root: ObjId) -> f64 {
    let mut b = Box3::EMPTY;
    for o in model.graph.subtree(root) {
        if let Some(p) = model.scene.meshes.get(&o) {
            let mw = model.graph[o].matrix_world;
            let pos = p.geometry.position();
            for i in 0..pos.count() {
                b = b.expand_by_point(pos.vec3(i).apply_matrix4(&mw));
            }
        }
    }
    if b.is_empty() { 1.0 } else { b.get_bounding_sphere().radius }
}

/// `detail(mesh, far, near = 0)`: the mesh dissolves out by `far` metres.
pub fn detail(model: &mut Model, mesh: ObjId, far: f64, near: f64) -> Option<LodEntry> {
    if !model.scene.meshes.contains_key(&mesh) {
        return None;
    }
    view_mesh(model, mesh, near, far);
    let g = &mut model.scene.meshes.get_mut(&mesh).unwrap().geometry;
    if g.bounding_sphere.is_none() {
        g.compute_bounding_sphere();
    }
    let s = g.bounding_sphere.unwrap();
    Some(LodEntry {
        root: mesh,
        levels: vec![Level { object: mesh, near, far }],
        r: s.radius,
        c: Some([s.center.x, s.center.y, s.center.z]),
        detail: true,
    })
}
