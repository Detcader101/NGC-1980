#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::weaponmodels;
use serde_json::{Value, json};
fn snapshot(w: &mut weaponmodels::WeaponModel) -> Value {
    let model = &mut w.model;
    model.graph.update_matrix_world(model.root, true);
    let list = model.graph.subtree(model.root);
    let mut mats = vec![];
    let objects=list.iter().map(|id|{let o=&model.graph[*id];let raw=w.parts.visible_values.iter().find(|(obj,_)|obj==id).map(|(_,v)|v.clone()).unwrap_or_else(||Some(json!(o.visible)));let mut row=json!({"name":o.name,"parent":o.parent().map(|p|list.iter().position(|id|*id==p).unwrap()as i32).unwrap_or(-1),"visible":o.visible,"rawVisible":raw.map(|v|json!({"value":v})).unwrap_or(json!({"undefined":true})),"world":o.matrix_world.elements});if let Some(mesh)=model.scene.meshes.get(id){let i=mats.iter().position(|key|key==&mesh.material).unwrap_or_else(||{mats.push(mesh.material.clone());mats.len()-1});row["material"]=json!(i);}row}).collect::<Vec<_>>();
    let materials=mats.iter().map(|key|{let m=model.material(key).unwrap();let standard=m.kind==ngc_geo::MaterialKind::Standard;json!({"name":m.name,"type":if standard{"MeshStandardMaterial"}else{"MeshBasicMaterial"},"color":[m.color.r,m.color.g,m.color.b],"emissive":if standard{json!([m.emissive.r,m.emissive.g,m.emissive.b])}else{Value::Null},"opacity":m.opacity,"transparent":m.transparent,"depthWrite":m.depth_write,"vertexColors":m.vertex_colors,"flatShading":m.flat_shading,"roughness":if standard{json!(m.roughness)}else{Value::Null},"metalness":if standard{json!(m.metalness)}else{Value::Null},"figure":m.extra.iter().find(|(n,_)|n=="figureSurface").map(|(_,s)|serde_json::from_str::<Value>(s).unwrap()).unwrap_or(Value::Null),"patch":m.patches.contains(&"ngc-figure-surface-v1:2".into())})}).collect::<Vec<_>>();
    json!({"key":w.parts.key,"sub":w.parts.sub,"anchors":w.parts.anchors,"sight":w.parts.sight,"parts":Value::Object(w.parts.parts.iter().map(|(n,id)|(n.clone(),json!(list.iter().position(|obj|obj==id).unwrap()))).collect()),"objects":objects,"materials":materials})
}
#[test]
fn source_rifle_geometry_parts_materials_and_states() {
    let mut data = Acc::new("M16 source tree/materials/anchors/moving parts", Tol::DEFAULT);
    let mut tally = geometry::Tally::default();
    for c in Golden::load("infantry/rifle-model.reference.json").cases() {
        let a = &c["input"]["args"];
        let mut w = weaponmodels::build_m16(&json!({"detail":a[0]}));
        if c["input"]["fn"] == "state" {
            w.parts.set_state(&mut w.model, &a[1]);
        }
        let got = snapshot(&mut w);
        let mut want = c["output"].clone();
        let list = w.model.graph.subtree(w.model.root);
        for (i, id) in list.iter().enumerate() {
            if let Some(row) = want["objects"][i].as_object_mut() {
                if let Some(geo) = row.remove("geometry") {
                    let mesh = &w.model.scene.meshes[id];
                    tally.add(geometry::check_geometry(
                        &format!("{}/{}", c["name"].as_str().unwrap(), w.model.graph[*id].name),
                        &mesh.geometry,
                        &geo,
                        false,
                    ));
                }
            }
        }
        data.json(&got, &want, c["name"].as_str().unwrap());
    }
    println!("{}", tally.summary("M16 source model buffers"));
    assert!(data.report());
}
