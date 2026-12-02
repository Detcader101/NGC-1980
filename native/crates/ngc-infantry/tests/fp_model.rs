#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_core::three::ObjId;
use ngc_geo::Model;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    rifleman::Rifleman,
    viewmodel::{HandSurfaces, InitialView},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
fn transform(model: &Model, id: ObjId) -> Value {
    let o = &model.graph[id];
    let e = o.rotation();
    let q = o.quaternion();
    json!({"position":[o.position.x,o.position.y,o.position.z],"quaternion":[q.x,q.y,q.z,q.w],"rotation":[e.x,e.y,e.z,e.order.as_str()],"scale":[o.scale.x,o.scale.y,o.scale.z],"visible":o.visible})
}
#[test]
fn source_fitted_fp_models_sleeves_profiles_and_morph_targets() {
    let mut surfaces = HandSurfaces::new();
    let mut tally = geometry::Tally::default();
    let mut data = Acc::new("FP fitted Model tree/materials/morph weights", Tol::DEFAULT);
    let mut morph = Acc::new("FP fitted Model absolute morph buffers", Tol::EXACT);
    for c in Golden::load("infantry/fp-model.reference.json").cases() {
        let (mut r, _) = Rifleman::simple(&json!({"loadout":"range","seed":1980}), &mut ItemAllocator::default());
        r.state["slot"] = c["input"]["slot"].clone();
        r.state["glMode"] = c["input"]["gl"].clone();
        r.soldier.state["ads"] = json!(1);
        let vm = InitialView::new(&r, &mut surfaces);
        let model = &vm.model;
        let mut rows = vec![];
        for arm in &vm.arms {
            for (part, root) in [("up", arm.upper), ("fo", arm.forearm), ("hand", arm.hand)] {
                let ids = model.graph.subtree(root);
                let mut objects = vec![];
                let want = c["output"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["side"] == arm.side && v["part"] == part)
                    .unwrap();
                assert_eq!(ids.len(), want["objects"].as_array().unwrap().len());
                for (i, id) in ids.iter().enumerate() {
                    let o = &model.graph[*id];
                    let mut row = json!({"name":o.name,"parent":o.parent().and_then(|p|ids.iter().position(|id|*id==p)).map(|i|i as i64).unwrap_or(-1),"transform":transform(model,*id)});
                    if let Some(mesh) = model.scene.meshes.get(id) {
                        let name = format!("{}/{}/{part}/{i}", c["name"].as_str().unwrap(), arm.side);
                        tally.add(geometry::check_geometry(
                            &name,
                            &mesh.geometry,
                            &want["objects"][i]["geometry"],
                            false,
                        ));
                        let m = model.material(&mesh.material).unwrap();
                        let extra = |key: &str| {
                            serde_json::from_str::<Value>(&m.extra.iter().find(|(k, _)| k == key).unwrap().1).unwrap()
                        };
                        let targets = model.morph_targets.iter().find(|(mid, _)| mid == id).map(|(_, m)| m);
                        let attrs = targets
                            .map(|t| {
                                t.attributes
                                    .iter()
                                    .map(|(k, v)| {
                                        (k.clone(), json!(v.iter().map(|a| a.array.to_f64()).collect::<Vec<_>>()))
                                    })
                                    .collect::<serde_json::Map<String, Value>>()
                            })
                            .unwrap_or_default();
                        morph.json(&Value::Object(attrs), &want["objects"][i]["morph"], &name);
                        row["relative"] = json!(targets.is_some_and(|t| t.relative));
                        row["weights"] = json!(targets.map(|t| t.influences.clone()).unwrap_or_default());
                        row["material"] = json!({"name":m.name,"side":match m.side {ngc_geo::Side::Front=>0,ngc_geo::Side::Back=>1,ngc_geo::Side::Double=>2},"roughness":m.roughness,"metalness":m.metalness,"vertexColors":m.vertex_colors,"patch":m.patches.first().unwrap(),"lpSeed":extra("lpSeed"),"lpSkin":extra("lpSkin")});
                    }
                    objects.push(row);
                }
                rows.push(json!({"side":arm.side,"part":part,"objects":objects}));
            }
        }
        let mut want = c["output"].clone();
        for row in want.as_array_mut().unwrap() {
            for o in row["objects"].as_array_mut().unwrap() {
                o.as_object_mut().unwrap().remove("geometry");
                o.as_object_mut().unwrap().remove("morph");
            }
        }
        data.json(&json!(rows), &want, c["name"].as_str().unwrap());
    }
    println!("{}", tally.summary("FP fitted sleeves/hand profile geometry"));
    assert!(data.report() & morph.report());
}
