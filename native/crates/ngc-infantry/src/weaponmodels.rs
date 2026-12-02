//! weaponmodels.js: source rigid small-arm models and their moving-part handles.
use crate::meshkit::{self, Kit, PaintMode};
use ngc_core::{
    jsmath as m,
    three::{Color, Euler, ObjId, Vector2, Vector3},
};
use ngc_geo::{
    BufferGeometry, Material, MaterialKind, Model,
    extrude::{ExtrudeOptions, extrude_geometry},
    path::{Path, Shape},
};
use serde_json::{Value, json};
mod common;
mod items;
#[path = "weaponmodels/m16.rs"]
mod m16;
mod m1911;
mod m203;
mod m60;
mod m72;
pub struct WeaponParts {
    pub source_geometry_draws: u64,
    pub group: ObjId,
    pub parts: Vec<(String, ObjId)>,
    pub anchors: Value,
    pub sight: Value,
    pub key: String,
    pub sub: Option<String>,
    pub visible_values: Vec<(ObjId, Option<Value>)>,
    pub mag_home: Option<Vector3>,
    pub links: Vec<ObjId>,
    pub bipod_sides: Vec<(ObjId, f64)>,
    pub reticle_done: bool,
}
impl WeaponParts {
    pub fn part(&self, name: &str) -> Option<ObjId> {
        self.parts.iter().find(|(n, _)| n == name).map(|(_, id)| *id).or_else(|| {
            name.strip_prefix("links/").and_then(|i| i.parse::<usize>().ok()).and_then(|i| self.links.get(i).copied())
        })
    }
    /// Scalar handles and each source array handle under its partTransforms path.
    pub fn named_parts(&self) -> Vec<(String, ObjId)> {
        let mut parts = self.parts.clone();
        parts.extend(self.links.iter().enumerate().map(|(i, id)| (format!("links/{i}"), *id)));
        parts
    }
    pub fn anchor(&self, name: &str) -> Vector3 {
        let a = &self.anchors[name];
        Vector3::new(a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0))
    }
    /// Source finish.setState for the current rifle parts. Missing fields retain the JS defaults, not prior values.
    pub fn set_state(&mut self, model: &mut Model, st: &Value) {
        let n = |k| st[k].as_f64().unwrap_or(0.0);
        if let Some(p) = self.part("charging") {
            model.graph[p].position.z = 0.09 + 0.07 * n("charge");
        }
        if let Some(p) = self.part("bolt") {
            model.graph[p].position.z = -0.048 + 0.07 * m::max(n("bolt"), n("charge"));
            let raw =
                if n("bolt") > 0.05 || n("charge") > 0.05 { Some(json!(true)) } else { st.get("dustCover").cloned() };
            model.graph[p].visible = raw != Some(json!(false));
            self.visible_values.retain(|(id, _)| *id != p);
            self.visible_values.push((p, raw));
        }
        for (name, axis, v) in [
            ("dustCover", 2, if st["dustCover"] == true { -1.9 } else { 0.0 }),
            (
                "selector",
                0,
                -(if n("selector") == 0.0 {
                    0.0
                } else if n("selector") == 1.0 {
                    1.57
                } else if n("selector") == 2.0 {
                    3.14
                } else {
                    f64::NAN
                }) * 0.5,
            ),
            ("trigger", 0, -0.25 * n("trigger")),
            ("aperture", 0, 0.0),
        ] {
            if let Some(p) = self.part(name) {
                let mut e = model.graph[p].rotation();
                match axis {
                    0 => e.x = v,
                    _ => e.z = v,
                }
                model.graph[p].set_rotation(e);
            }
        }
        if let Some(p) = self.part("fa") {
            model.graph[p].position.z = 0.086 - 0.008 * n("fa");
        }
        if let Some(p) = self.part("boltCatch") {
            model.graph[p].position.y = -0.097 + if st["locked"] == true { 0.004 } else { 0.0 };
        }
        if let Some(p) = self.part("glBarrel") {
            model.graph[p].position.z = -0.2 - 0.1 * n("glOpen");
        }
        if let Some(p) = self.part("quadArm") {
            let mut e = model.graph[p].rotation();
            e.x = -n("quad");
            model.graph[p].set_rotation(e);
            model.graph[p].visible = st["quadUp"] != false;
        }
        if let Some(p) = self.part("inner") {
            model.graph[p].position.z = 0.14 + 0.238 * n("law");
        }
        for name in ["frontCap", "rearCap"] {
            if let Some(p) = self.part(name) {
                model.graph[p].visible = n("law") < 0.05;
            }
        }
        for (name, angle) in
            [("rearSight", -1.5 * (1.0 - n("lawSights"))), ("frontSight", 1.5 * (1.0 - n("lawSights")))]
        {
            if let Some(p) = self.part(name) {
                let mut e = model.graph[p].rotation();
                e.x = angle;
                model.graph[p].set_rotation(e);
            }
        }
        if let Some(p) = self.part("armHandle") {
            model.graph[p].position.z = -0.03 - 0.02 * if st["armed"] == true { 1.0 } else { 0.0 };
        }
        if let Some(p) = self.part("slide") {
            model.graph[p].position.z = 0.055 * n("slide");
        }
        if let Some(p) = self.part("hammer") {
            let mut e = model.graph[p].rotation();
            e.x = 0.9 * st["hammer"].as_f64().unwrap_or(1.0);
            model.graph[p].set_rotation(e);
        }
        if let Some(p) = self.part("cover") {
            let mut e = model.graph[p].rotation();
            e.x = -1.2 * n("cover");
            model.graph[p].set_rotation(e);
        }
        if let Some(p) = self.part("leaf") {
            let mut e = model.graph[p].rotation();
            e.x = -1.4 * (1.0 - st["leaf"].as_f64().unwrap_or(0.0));
            model.graph[p].set_rotation(e);
            if let Some(slide) = model.graph.subtree(p).into_iter().find(|id| model.graph[*id].name == "slide") {
                model.graph[slide].position.y = 0.018 + 0.0 * n("leafSlide");
            }
        }
        if let Some(p) = self.part("cocking") {
            model.graph[p].position.z = 0.02 + 0.09 * n("charge");
        }
        if self.part("bipod").is_some() {
            let a = n("bipod");
            for (leg, side) in &self.bipod_sides {
                let mut e = model.graph[*leg].rotation();
                e.x = -1.45 * (1.0 - a) + 0.12 * a;
                model.graph[*leg].set_rotation(e);
                let mut e = model.graph[*leg].rotation();
                e.z = side * 0.25 * a;
                model.graph[*leg].set_rotation(e);
            }
        }
        if let Some(p) = self.part("handle") {
            let mut e = model.graph[p].rotation();
            e.z = -1.5 * (1.0 - st["handle"].as_f64().unwrap_or(1.0));
            model.graph[p].set_rotation(e);
        }
        if let Some(p) = self.part("glow") {
            let h = if n("heat") != 0.0 { n("heat") } else { 20.0 };
            let material = model.scene.meshes[&p].material.clone();
            let mat = model.material_mut(&material).unwrap();
            mat.opacity = m::max(0.0, m::min(0.7, (h - 420.0) / 350.0));
            mat.color = Color::from_hsl(
                0.0 + m::max(0.0, (h - 600.0) / 3000.0),
                0.95,
                0.22 + m::max(0.0, (h - 550.0) / 1200.0),
            );
        }
        if let Some(p) = self.part("barrel") {
            if let Some(a) = st["barrelOff"].as_array() {
                model.graph[p].position =
                    Vector3::new(a[0].as_f64().unwrap(), -0.075 + a[1].as_f64().unwrap(), a[2].as_f64().unwrap());
                model.graph[p].visible = st["barrelVisible"] != false;
            } else {
                model.graph[p].position = Vector3::new(0.0, -0.075, 0.0);
                model.graph[p].visible = true;
            }
        }
        if let Some(p) = self.part("belt") {
            let count = m::max(
                0.0,
                m::min(self.links.len() as f64, st["beltRounds"].as_f64().unwrap_or(self.links.len() as f64)),
            );
            for (i, link) in self.links.iter().enumerate() {
                model.graph[*link].visible = (i as f64) < count;
                let mut e = model.graph[*link].rotation();
                let swing = if n("beltSwing") != 0.0 { n("beltSwing") } else { 0.3 };
                e.x = 0.06 + 0.05 * m::sin(n("time") * 3.0 + i as f64 * 0.7) * swing;
                model.graph[*link].set_rotation(e);
            }
            model.graph[p].visible = count > 0.0;
        }
        if let Some(p) = self.part("mag") {
            let home = self.mag_home.unwrap();
            model.graph[p].visible = st["mag"] != "none";
            model.graph[p].position = if let Some(a) = st["magOffset"].as_array() {
                Vector3::new(
                    home.x + a[0].as_f64().unwrap(),
                    home.y + a[1].as_f64().unwrap(),
                    home.z + a[2].as_f64().unwrap(),
                )
            } else {
                home
            };
        }
    }
}
pub struct WeaponModel {
    pub model: Model,
    pub parts: WeaponParts,
}
fn kit_material(model: &mut Model, role: &str) -> String {
    let key = format!("KITMAT.{role}");
    if model.material(&key).is_none() {
        let mut mat = meshkit::fig_mat(
            if role == "lambert" { "fabric" } else { role },
            &json!({"emissive":match role{"steel"=>0x040405,"plastic"=>0x030303,_=>0}}),
        );
        mat.key = key.clone();
        model.add_material(mat);
    }
    key
}
fn part(model: &mut Model, k: &Kit, name: &str, parent: ObjId, pos: [f64; 3]) -> ObjId {
    let g = model.add_group(parent, name);
    model.graph[g].position = Vector3::new(pos[0], pos[1], pos[2]);
    if !k.empty() {
        let mat = kit_material(model, "steel");
        model.add_mesh(g, &format!("{name}Mesh"), k.geometry(), &mat);
    }
    g
}
fn plate(outline: &[[f64; 2]], holes: &[[f64; 3]], thick: f64) -> BufferGeometry {
    let mut s = Shape::from_points(&outline.iter().map(|p| Vector2::new(p[0], p[1])).collect::<Vec<_>>());
    for h in holes {
        let mut p = Path::new();
        p.absarc(h[0], h[1], h[2], 0.0, std::f64::consts::PI * 2.0, true);
        s.holes.push(p);
    }
    let mut g = extrude_geometry(
        &[&s],
        &ExtrudeOptions { depth: thick, bevel_enabled: false, curve_segments: 12, ..Default::default() },
    );
    g.translate(0.0, 0.0, -thick / 2.0);
    g
}
fn section_bar(outline: &[[f64; 2]], z0: f64, z1: f64, taper: f64, cy: f64) -> BufferGeometry {
    let sh = Shape::from_points(&outline.iter().map(|p| Vector2::new(p[0], p[1])).collect::<Vec<_>>());
    let mut g = extrude_geometry(
        &[&sh],
        &ExtrudeOptions { depth: (z1 - z0).abs(), bevel_enabled: false, curve_segments: 4, ..Default::default() },
    );
    let p = g.attribute_mut("position").unwrap();
    let len = (z1 - z0).abs();
    for i in 0..p.count() {
        let t = p.get_z(i) / len;
        let s = 1.0 + (taper - 1.0) * t;
        p.set_xyz(i, p.get_x(i) * s, cy + p.get_y(i) * s, z0 - p.get_z(i));
    }
    meshkit::reverse_triangle_winding(&mut g);
    meshkit::crease_normals(&mut g, 0.82);
    g
}
pub fn build_m16(o: &Value) -> WeaponModel {
    let mut model = Model::new();
    let group = model.root;
    let parts = m16::build(&mut model, group, o);
    WeaponModel { model, parts }
}
pub fn add_m16(model: &mut Model, parent: ObjId, o: &Value) -> WeaponParts {
    let group = model.add_group(parent, "");
    m16::build(model, group, o)
}

pub fn build_weapon_model(key: &str, o: &Value) -> WeaponModel {
    let mut model = Model::new();
    let group = model.root;
    let parts = build_parts(&mut model, group, key, o);
    WeaponModel { model, parts }
}
pub fn add_weapon_model(model: &mut Model, parent: ObjId, key: &str, o: &Value) -> WeaponParts {
    let group = model.add_group(parent, "");
    build_parts(model, group, key, o)
}
fn build_parts(model: &mut Model, group: ObjId, key: &str, o: &Value) -> WeaponParts {
    match key {
        "M16A1" | "M16A1/M203" => {
            let mut o = o.clone();
            if !o.is_object() {
                o = json!({});
            }
            o["m203"] = json!(key == "M16A1/M203" || o["m203"] == true);
            m16::build(model, group, &o)
        }
        "M72A2" => m72::build(model, group, o),
        "M60" => m60::build(model, group, o),
        "M1911A1" => m1911::build(model, group, o),
        _ => panic!("no model for {key}"),
    }
}

/// Default FIG loose magazine/round/barrel/case/tube model. Source ignores its detail option.
pub fn build_item_model(fit: &str, _o: &Value) -> Model {
    let mut model = Model::new();
    let root = model.root;
    items::build(&mut model, root, fit);
    model
}
pub fn add_item_model(model: &mut Model, parent: ObjId, fit: &str, _o: &Value) -> ObjId {
    let id = model.add_group(parent, "");
    items::build(model, id, fit);
    id
}
/// Same real item builder, reporting source geometry/Shape/Mesh allocations for a shared Math.random stream.
pub fn add_item_model_counted(model: &mut Model, parent: ObjId, fit: &str, _o: &Value) -> (ObjId, u64) {
    let id = model.add_group(parent, "");
    let draws = items::build(model, id, fit);
    (id, draws)
}
pub fn set_law_reticle(parts: &mut WeaponParts, model: &mut Model, lines: &[[f64; 2]], distance: f64) -> bool {
    let Some(ret) = parts.part("reticle") else {
        return false;
    };
    if parts.reticle_done {
        return false;
    }
    parts.reticle_done = true;
    let mut k = Kit::default();
    k.box_(0.03, 0.0008, 0.0008, 0x0a0a0a, [0.0; 3], [0.0; 3], 1);
    k.box_(0.0008, 0.012, 0.0008, 0x0a0a0a, [0.0; 3], [0.0; 3], 1);
    for [range, angle] in lines {
        let y = -m::tan(*angle) * distance;
        let big = range % 100.0 == 0.0;
        k.box_(if big { 0.016 } else { 0.008 }, 0.0007, 0.0007, 0x0a0a0a, [0.0, y, 0.0], [0.0; 3], 1);
        if big {
            for side in [-1.0, 1.0] {
                k.box_(0.0007, 0.003, 0.0007, 0x0a0a0a, [side * 0.008, y - 0.0015, 0.0], [0.0; 3], 1);
            }
        }
    }
    let mat = model.add_material(Material {
        key: format!("LAW.reticle/{}", ret.0),
        kind: MaterialKind::Basic,
        vertex_colors: true,
        ..Default::default()
    });
    parts.source_geometry_draws += k.source_geometry_draws();
    model.add_mesh(ret, "lines", k.geometry(), &mat);
    true
}
