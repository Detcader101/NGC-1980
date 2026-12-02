#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
mod weapon_support;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::weaponmodels;
use serde_json::json;
#[test]
fn source_weapon_models_parts_and_states() {
    let mut data = Acc::new("source weapon models hierarchy/parts/anchors/state", Tol::DEFAULT);
    let mut tally = geometry::Tally::default();
    for c in Golden::load("infantry/weapon-models.reference.json").cases() {
        let a = &c["input"]["args"];
        let mut w = if c["input"]["fn"] == "item" {
            let fit = a[0].as_str().unwrap();
            let model = weaponmodels::build_item_model(fit, &json!({"detail":"low"}));
            let group = model.root;
            weaponmodels::WeaponModel {
                model,
                parts: weaponmodels::WeaponParts {
                    group,
                    source_geometry_draws: 0,
                    parts: vec![],
                    anchors: json!({}),
                    sight: json!({}),
                    key: fit.into(),
                    sub: None,
                    visible_values: vec![],
                    mag_home: None,
                    links: vec![],
                    bipod_sides: vec![],
                    reticle_done: false,
                },
            }
        } else if c["input"]["fn"] == "reticle" {
            let mut w = weaponmodels::build_weapon_model("M72A2", &json!({"detail":a[0]}));
            w.parts.set_state(&mut w.model, &json!({"law":1,"lawSights":1}));
            for call in a[1].as_array().unwrap() {
                let lines = call["lines"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|row| [row[0].as_f64().unwrap(), row[1].as_f64().unwrap()])
                    .collect::<Vec<_>>();
                weaponmodels::set_law_reticle(&mut w.parts, &mut w.model, &lines, call["d"].as_f64().unwrap());
            }
            w
        } else {
            weaponmodels::build_weapon_model(a[0].as_str().unwrap(), &json!({"detail":a[1]}))
        };
        if c["input"]["fn"] == "state" {
            w.parts.set_state(&mut w.model, &a[2]);
        }
        let got = weapon_support::snapshot(&mut w);
        let mut want = c["output"].clone();
        let list = w.model.graph.subtree(w.model.root);
        for (i, id) in list.iter().enumerate() {
            if let Some(geo) = want["objects"][i].as_object_mut().unwrap().remove("geometry") {
                tally.add(geometry::check_geometry(
                    &format!("{}/{}", c["name"].as_str().unwrap(), w.model.graph[*id].name),
                    &w.model.scene.meshes[id].geometry,
                    &geo,
                    false,
                ));
            }
        }
        data.json(&got, &want, c["name"].as_str().unwrap());
    }
    println!("{}", tally.summary("source weapon model buffers"));
    assert!(data.report());
}
