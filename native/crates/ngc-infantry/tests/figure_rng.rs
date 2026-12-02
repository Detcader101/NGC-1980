use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{figures::FigureLibrary, humanfig::HumanFigures};
use serde_json::json;
#[test]
fn source_cold_and_warm_seating_global_stream() {
    let mut figures = HumanFigures::new();
    let mut library = FigureLibrary::default();
    let mut current = None;
    let mut rng = Mulberry32::new(19801110);
    let mut calls = 0u64;
    let mut acc = Acc::new("source figure global draws and cursor", Tol::EXACT);
    for c in Golden::load("infantry/figure-rng.reference.json").cases() {
        let before = calls;
        let mut random = || {
            calls += 1;
            rng.next_f64()
        };
        let a = &c["input"]["args"];
        if c["input"]["fn"] == "build" {
            current = Some(library.build_counted(
                a[0] == "marine",
                a[1]["variant"].as_u64().map(|v| v as usize),
                a[1]["scale"].as_f64(),
                &mut figures,
                &mut random,
            ));
        } else {
            current.as_mut().unwrap().pose_counted(a[0].as_str().unwrap(), 0.0, &mut figures, &mut random);
        }
        let f = current.as_ref().unwrap();
        let got = json!({"draws":calls-before,"cursor":rng.state(),"scale":f.model.graph[f.model.root].scale.x,"upperPosition":f.model.scene.meshes[&f.upper].geometry.position().array.to_f64()[..12],"nodes":f.model.graph.subtree(f.model.root).len()});
        println!("{} draws={} want={}", c["name"], calls - before, c["output"]["draws"]);
        acc.json(&got, &c["output"], c["name"].as_str().unwrap());
    }
    assert!(acc.report());
}
