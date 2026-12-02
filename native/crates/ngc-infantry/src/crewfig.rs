//! interiors/crewfig.js default FIG models, including fitted seated Marines and existing Huey seat attachments.
use crate::{figgeo, humanfig::HumanFigures};
use ngc_core::three::{Euler, ObjId, Vector3};
use ngc_geo::{Model, Side, merge::MeshPart};
use serde_json::{Value, json};
use std::collections::HashMap;
#[derive(Default)]
pub struct CrewFigures {
    pub seated: HashMap<String, ngc_geo::BufferGeometry>,
}
fn seated_key(o: &Value) -> String {
    serde_json::to_string(&json!([
        o["seed"].as_u64().unwrap_or(1) % 20,
        o["detail"].as_str().filter(|s| !s.is_empty()).unwrap_or("crew")
    ]))
    .unwrap()
}
fn cached_seat(c: &Value) -> bool {
    c["kind"] == "marine" && c["pose"] == "seated" && c["arms"] == "rifle"
}
impl CrewFigures {
    pub fn geometry(
        &mut self,
        kind: &str,
        pose: &str,
        o: &Value,
        figures: &mut HumanFigures,
    ) -> ngc_geo::BufferGeometry {
        if kind == "marine" && pose == "seated" && o["arms"] == "rifle" {
            return self.seated_marine(o, figures);
        }
        let mut o = o.clone();
        if !o.is_object() {
            o = json!({});
        }
        if kind == "deck" {
            let jersey = match o["jersey"].as_str().unwrap_or("") {
                "blue" => 0x2a4aa0,
                "brown" => 0x6a4a2a,
                "green" => 0x3a7a3a,
                "red" => 0xa8231b,
                "purple" => 0x6a3a8a,
                "white" => 0xe2e2dc,
                _ => 0xd8b21e,
            };
            o["jersey"] = json!(jersey);
        } else {
            o.as_object_mut().unwrap().remove("jersey");
        }
        figures.crew_person(kind, pose, &o)
    }
    pub fn seated_marine(&mut self, o: &Value, figures: &mut HumanFigures) -> ngc_geo::BufferGeometry {
        use crate::{
            figgeo::{Channels, FigBuilder},
            humanfig,
            meshkit::Kit,
            soldiermodel,
        };
        let seed = o["seed"].as_u64().unwrap_or(1) as usize;
        let lod = o["detail"].as_str().filter(|s| !s.is_empty()).unwrap_or("crew");
        let key = seated_key(o);
        if let Some(g) = self.seated.get(&key) {
            return g.clone();
        }
        let mut sk = soldiermodel::build_marine(
            &json!({"seed":seed%20,"detail":"low","variation":false,"pack":false,"weapon":"M16A1"}),
            figures,
        );
        soldiermodel::pose_initial_seat(&mut sk, figures);
        sk.update_matrices();
        let person = sk.person.as_ref().unwrap();
        let mut options = person.grip_base.clone();
        options["lod"] = json!(lod);
        options["gripProfiles"] = json!({"L":person.grip_profiles[0],"R":person.grip_profiles[1]});
        let geometry = figures.marine_geometry(&options);
        let world = sk.bones.iter().map(|(n, id)| (n.clone(), sk.model.graph[*id].matrix_world)).collect::<Vec<_>>();
        let mut body = figgeo::bake_pose(&geometry, humanfig::bind_pose(), &world);
        let material = sk.model.material(&person.material).unwrap();
        let tint: Value = serde_json::from_str(&material.extra.iter().find(|(n, _)| n == "lpSkin").unwrap().1).unwrap();
        let flags = body.attribute("aFig").unwrap().clone();
        let color = body.attribute_mut("color").unwrap();
        for i in 0..color.count() {
            let w = flags.get_z(i);
            color.set_xyz(
                i,
                color.get_x(i) * (1.0 + w * (tint[0].as_f64().unwrap() - 1.0)),
                color.get_y(i) * (1.0 + w * (tint[1].as_f64().unwrap() - 1.0)),
                color.get_z(i) * (1.0 + w * (tint[2].as_f64().unwrap() - 1.0)),
            );
        }
        let mut k = Kit::default();
        let root = sk.weapon_model.as_ref().unwrap().group;
        for id in sk.model.graph.subtree(root) {
            let Some(mesh) = sk.model.scene.meshes.get(&id) else {
                continue;
            };
            if !sk.model.graph[id].visible {
                continue;
            }
            let mut g =
                if mesh.geometry.index.is_some() { mesh.geometry.to_non_indexed() } else { mesh.geometry.clone() };
            g.apply_matrix4(&sk.model.graph[id].matrix_world);
            let p = g.position();
            let n = g.attribute("normal").unwrap();
            let c = g.attribute("color");
            let color = sk
                .model
                .material(&mesh.material)
                .map(|m| m.color)
                .unwrap_or_else(|| ngc_core::three::Color::from_hex(0x252623 as f64));
            for i in 0..p.count() {
                k.pos.extend([p.get_x(i), p.get_y(i), p.get_z(i)]);
                k.nor.as_mut().unwrap().extend([n.get_x(i), n.get_y(i), n.get_z(i)]);
                k.col.extend(c.map(|c| [c.get_x(i), c.get_y(i), c.get_z(i)]).unwrap_or([color.r, color.g, color.b]));
            }
        }
        let mut b = FigBuilder::new();
        b.add_kit(&k, Channels { rough: 0.72, metal: 0.25, ..Default::default() }, &"pelvis".into(), None);
        let mut rifle = b.geometry();
        rifle.delete_attribute("skinIndex");
        rifle.delete_attribute("skinWeight");
        let mut g = figgeo::merge_fig(&[body, rifle]);
        g.translate(0.0, -0.45, 0.0);
        g.rotate_y(std::f64::consts::PI);
        g.compute_bounding_sphere();
        self.seated.insert(key, g.clone());
        g
    }
    pub fn mesh(
        &mut self,
        list: &[Value],
        material: Option<ngc_geo::Material>,
        figures: &mut HumanFigures,
    ) -> CrewModel {
        use ngc_core::three::{Matrix4, Quaternion};
        assert!(!list.is_empty(), "source crewMesh dereferences list[0]");
        let mut gs = vec![];
        let mut keys = vec![];
        let transform = |c: &Value| {
            let n = |k| c[k].as_f64().unwrap();
            let y = n("y") + if c["pose"] == "seated" { c["seatH"].as_f64().unwrap_or(0.45) } else { 0.0 };
            Matrix4::compose(
                Vector3::new(n("x"), y, n("z")),
                Quaternion::from_axis_angle(Vector3::Y, c["yaw"].as_f64().unwrap_or(0.0)),
                Vector3::ONE,
            )
        };
        for (i, c) in list.iter().enumerate() {
            let mut options = json!({"seed":i*7+3});
            for (k, v) in c.as_object().unwrap() {
                options[k] = v.clone();
            }
            let mut g = self.geometry(
                c["kind"].as_str().unwrap_or("sailor"),
                c["pose"].as_str().unwrap_or("stand"),
                &options,
                figures,
            );
            g.apply_matrix4(&transform(c));
            let key = cached_seat(c).then(|| seated_key(&options));
            if let Some(key) = &key {
                self.seated.insert(key.clone(), g.clone());
            }
            keys.push(key);
            gs.push(g);
        }
        let mut model = Model::new();
        let mut shared_seated = vec![];
        let mat = if let Some(mat) = material {
            model.add_material(mat)
        } else {
            figgeo::material_key(&mut model, "og107", 0.0, 0xc79a77, Side::Front)
        };
        if gs.len() > 1 {
            // JS gs entries alias the same cached seated geometry, so a later transform affects earlier entries too.
            for (g, key) in gs.iter_mut().zip(&keys) {
                if let Some(key) = key {
                    *g = self.seated[key].clone();
                }
            }
            let geometry = figgeo::merge_fig(&gs);
            model
                .scene
                .meshes
                .insert(model.root, MeshPart { geometry, material: mat, render_order: 0.0, eligible: true });
        } else {
            let c = &list[0];
            let mut options = json!({"seed":3});
            for (k, v) in c.as_object().unwrap() {
                options[k] = v.clone();
            }
            options["detail"] = json!("far");
            let mut far = self.geometry(
                c["kind"].as_str().unwrap_or("sailor"),
                c["pose"].as_str().unwrap_or("stand"),
                &options,
                figures,
            );
            far.apply_matrix4(&transform(c));
            if cached_seat(c) {
                self.seated.insert(seated_key(&options), far.clone());
            }
            if let Some(key) = &keys[0] {
                gs[0] = self.seated[key].clone();
            }
            let near = model.add_mesh(model.root, "", gs.pop().unwrap(), &mat);
            let far = model.add_mesh(model.root, "", far, &mat);
            if let Some(key) = &keys[0] {
                shared_seated.push((near, key.clone()));
            }
            if cached_seat(c) {
                shared_seated.push((far, seated_key(&options)));
            }
            model.lods.push((model.root, vec![(near, 0.0), (far, 12.0)]));
        }
        CrewModel { model, render_order: 0.0, shared_seated }
    }
}
pub struct CrewModel {
    pub model: Model,
    pub render_order: f64,
    shared_seated: Vec<(ObjId, String)>,
}
impl CrewModel {
    /// Source single-person LODs retain references to cached seated geometry. Refresh after another crewMesh
    /// build to carry that source in-place-transform defect into a previously returned Model snapshot.
    pub fn refresh_shared(&mut self, crew: &CrewFigures) {
        for (id, key) in &self.shared_seated {
            self.model.scene.meshes.get_mut(id).unwrap().geometry = crew.seated[key].clone();
        }
    }
    pub fn set_render_order(&mut self, v: f64) {
        self.render_order = v;
        for part in self.model.scene.meshes.values_mut() {
            part.render_order = v;
        }
    }
}
/// Populate the existing HueyParts::crew slot, retaining its name, parent, order and transforms.
/// This early path is exactly heloPilot / seated / controls / crew detail, as hueyhifi.js requests.
pub fn attach_helo_pilot(model: &mut Model, slot: ObjId, seed: u32, figures: &mut HumanFigures) {
    let material = figgeo::material_key(model, "og107", 0.0, 0xc79a77, Side::Front);
    let geometry = figures.helo_pilot(seed as usize);
    model.scene.meshes.insert(slot, MeshPart { geometry, material, render_order: 0.0, eligible: true });
}
/// Standalone qualification of the two source cockpit seats. The native application supplies its real Huey slots.
pub fn huey_pilots(figures: &mut HumanFigures) -> Model {
    let mut model = Model::new();
    for side in [-1.0, 1.0] {
        let id = model.add_group(model.root, "pilot");
        model.graph[id].position = Vector3::new(side * 0.5, -0.62, -1.6);
        model.graph[id].set_rotation(Euler::xyz(0.0, std::f64::consts::PI, 0.0));
        attach_helo_pilot(&mut model, id, if side > 0.0 { 3 } else { 1 }, figures);
    }
    model
}
/// hueycockpit.js's shared hi-fi limbGeo (the flight-suit sleeves, unit radius and length).
pub fn huey_sleeve_geometry() -> ngc_geo::BufferGeometry {
    let mut g = crate::handkit::sleeve_geo(
        1.0,
        1.0,
        0.82,
        crate::handkit::SleeveOptions { seg: 16, rows: 10, folds: 0.8, ..Default::default() },
    );
    g.translate(0.0, 0.5, 0.0);
    g.rotate_x(std::f64::consts::PI);
    g
}
/// hueycockpit.js gloveGeo; source raw SDF surface at 3.1mm, four projection iterations.
pub fn huey_glove_geometry(side: &str, grip_r: f64, trigger: bool) -> ngc_geo::BufferGeometry {
    use ngc_geo::{Array, BufferAttribute, BufferGeometry};
    let mut sdf = crate::sdfmesh::SdfKit::new();
    let mut rec = crate::humanfig::SdfHandRecorder::new(&mut sdf, None, "handR".into(), 0.0026, None);
    crate::handkit::fp_hand_sdf(&mut rec, &serde_json::json!({"side":side,"gripR":grip_r,"trigger":trigger}));
    let s = sdf.mesh(0.0031, &crate::sdfmesh::MeshOptions { iters: 4, ..Default::default() }).unwrap();
    let mut g = BufferGeometry::new();
    for (n, a, it) in
        [("position", &s.pos, 3), ("normal", &s.nor, 3), ("color", &s.col, 3), ("aFig", &s.fig, 4), ("aRM", &s.rm, 2)]
    {
        g.set_attribute(n, BufferAttribute::from_f64(a, it));
    }
    let index = if s.verts > 65535 {
        Array::U32(s.index.iter().map(|i| *i as u32).collect())
    } else {
        Array::U16(s.index.iter().map(|i| *i as u16).collect())
    };
    g.set_index_attribute(Some(BufferAttribute::new(index, 1, false)));
    g.compute_bounding_sphere();
    g
}
/// Fill one HueyCockpit::figure_parts sleeve using its existing `material` key and object transform.
pub fn attach_huey_sleeve(model: &mut Model, slot: ObjId, material: &str) {
    assert!(model.material(material).is_some());
    model.scene.meshes.insert(
        slot,
        MeshPart { geometry: huey_sleeve_geometry(), material: material.into(), render_order: 0.0, eligible: true },
    );
}
/// Fill one HueyCockpit::figure_parts glove. Its source material is shared across both hands.
pub fn attach_huey_glove(model: &mut Model, slot: ObjId, side: &str, grip_r: f64, trigger: bool) {
    let material = figgeo::material_key(model, "og107", 2.0, 0x6e6448, Side::Front);
    model.scene.meshes.insert(
        slot,
        MeshPart { geometry: huey_glove_geometry(side, grip_r, trigger), material, render_order: 0.0, eligible: true },
    );
}
