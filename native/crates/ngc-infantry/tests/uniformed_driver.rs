use ngc_core::{
    rng::Mulberry32,
    three::{Quaternion, Vector3},
};
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{figures::FigureLibrary, humanfig::HumanFigures, vehiclefig};
use serde_json::{Value, json};
fn v(a: &Value) -> Vector3 {
    Vector3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())
}
#[test]
fn source_uniformed_factory_and_vehicle_frame() {
    let mut lib = FigureLibrary::default();
    let mut figures = HumanFigures::new();
    let mut rng = Mulberry32::new(21);
    let mut calls = 0;
    let mut f = vehiclefig::uniformed_driver(&mut lib, &mut figures, &mut || {
        calls += 1;
        rng.next_f64()
    });
    let mut matrices = Acc::new("source wheeled placeFig matrices", Tol::DEFAULT);
    let mut dice = Acc::new("source wheeled figure dice", Tol::EXACT);
    let mut before = 0;
    for c in Golden::load("infantry/uniformed-driver.reference.json").cases() {
        let a = &c["input"]["args"];
        let q = Quaternion::new(
            a[1][0].as_f64().unwrap(),
            a[1][1].as_f64().unwrap(),
            a[1][2].as_f64().unwrap(),
            a[1][3].as_f64().unwrap(),
        );
        vehiclefig::place_uniformed(
            &mut f,
            (v(&a[0]), q),
            v(&a[2]),
            a[3].as_f64().unwrap(),
            a[4].as_str().unwrap(),
            &mut figures,
            &mut || {
                calls += 1;
                rng.next_f64()
            },
        );
        f.model.update_matrix_world();
        let list = f.model.graph.subtree(f.model.root);
        let got=list.iter().map(|id|{let o=&f.model.graph[*id];json!({"name":o.name,"parent":o.parent().map(|p|list.iter().position(|id|*id==p).unwrap()as i32).unwrap_or(-1),"visible":o.visible,"world":o.matrix_world.elements})}).collect::<Vec<_>>();
        matrices.json(&json!(got), &c["output"]["objects"], c["name"].as_str().unwrap());
        dice.json(
            &json!([calls - before, rng.state()]),
            &json!([c["output"]["draws"], c["output"]["cursor"]]),
            "draws/cursor",
        );
        before = calls;
    }
    assert!(dice.report());
    assert!(matrices.report());
}
