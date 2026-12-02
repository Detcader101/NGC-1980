#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{humanfig::HumanFigures, soldiermodel};
use serde_json::{Value, json};
fn snapshot(sk: &mut soldiermodel::Skeleton) -> Value {
    let m = &mut sk.model;
    m.graph.update_matrix_world(m.root, true);
    let nodes = m.graph.subtree(m.root);
    let objects=nodes.iter().map(|id|{let o=&m.graph[*id];let mut v=json!({"name":o.name,"parent":o.parent().map(|p|nodes.iter().position(|id|*id==p).unwrap()as i32).unwrap_or(-1),"world":o.matrix_world.elements,"visible":o.visible});if let Some(s)=m.skins.iter().find(|s|s.mesh==*id){v["skin"]=json!({"bones":s.bones.iter().map(|b|m.graph[*b].name.clone()).collect::<Vec<_>>(),"inverse":s.inverse_bind_matrices.iter().map(|b|b.elements).collect::<Vec<_>>(),"bind":s.bind_matrix.elements,"bindInverse":s.bind_matrix_inverse.elements,"mode":s.bind_mode,"cast":s.cast_shadow,"receive":s.receive_shadow,"sphere":[s.bounding_sphere.center.x,s.bounding_sphere.center.y,s.bounding_sphere.center.z,s.bounding_sphere.radius],"box":[s.bounding_box.min.x,s.bounding_box.min.y,s.bounding_box.min.z,s.bounding_box.max.x,s.bounding_box.max.y,s.bounding_box.max.z]});let t=m.morph_targets.iter().find(|(obj,_)|obj==id).map(|(_,t)|t);v["morphs"]=json!({"names":t.map(|t|t.names.clone()).unwrap_or_default(),"relative":t.is_some_and(|t|t.relative),"influences":t.map(|t|t.influences.clone()).unwrap_or_default(),"position":t.map(|t|t.attributes[0].1.iter().map(|a|a.array.to_f64()).collect::<Vec<_>>()).unwrap_or_default()});}v}).collect::<Vec<_>>();
    let p = sk.person.as_ref().unwrap();
    json!({"objects":objects,"levels":m.lods[0].1.iter().map(|(id,d)|json!([nodes.iter().position(|obj|obj==id).unwrap(),d])).collect::<Vec<_>>(),"person":{"base":p.grip_base,"profiles":{"L":p.grip_profiles[0],"R":p.grip_profiles[1]},"seed":p.seed,"idle":p.idle,"tris":p.tris}})
}
#[test]
fn source_skinned_lods_and_profile_replacements() {
    let mut figures = HumanFigures::new();
    let mut sk = None;
    let mut tally = geometry::Tally::default();
    let mut attrs = Acc::new("attached morph float32 arrays", Tol::F32);
    let mut data = Acc::new("attached skeleton bindings and LOD state", Tol::DEFAULT);
    for c in Golden::load("infantry/attached-figures.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        let a = &c["input"]["args"];
        let expected = if c["input"]["fn"] == "attach" {
            let mut next = soldiermodel::create_skeleton();
            figures.attach_marine(&mut next, &a[0]);
            sk = Some(next);
            &c["output"]
        } else {
            let sk = sk.as_mut().unwrap();
            for (_, t) in &mut sk.model.morph_targets {
                if !t.influences.is_empty() {
                    t.influences[0] = 0.37;
                }
            }
            let changed = figures.set_marine_grip_profiles(sk, a[1]["L"].as_str(), a[1]["R"].as_str());
            assert_eq!(changed, c["output"]["changed"].as_bool().unwrap());
            &c["output"]["snapshot"]
        };
        let sk = sk.as_mut().unwrap();
        let got = snapshot(sk);
        let mut want = expected.clone();
        let nodes = sk.model.graph.subtree(sk.model.root);
        for (i, id) in nodes.iter().enumerate() {
            if let Some(mesh) = sk.model.scene.meshes.get(id) {
                tally.add(geometry::check_geometry(name, &mesh.geometry, &want["objects"][i]["geometry"], false));
                want["objects"][i].as_object_mut().unwrap().remove("geometry");
                attrs.json(&got["objects"][i]["morphs"]["position"], &want["objects"][i]["morphs"]["position"], name);
                want["objects"][i]["morphs"]["position"] = json!([]);
            }
        }
        let mut got = got;
        for obj in got["objects"].as_array_mut().unwrap() {
            if obj.get("morphs").is_some() {
                obj["morphs"]["position"] = json!([]);
            }
        }
        data.json(&got, &want, name);
    }
    println!("{}", tally.summary("source attached and grip-profile buffers"));
    assert!(attrs.report() & data.report());
}
