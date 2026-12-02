#[path = "common/figure_fixture.rs"]
mod fixtures;
#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    crewfig,
    handkit::{self, SleeveOptions},
    humanfig::SdfHandRecorder,
    sdfmesh::{MeshOptions, SdfKit},
};
use serde_json::json;
#[test]
fn source_cockpit_sleeves_and_gloved_hands() {
    let mut tally = geometry::Tally::default();
    let mut surf = Acc::new("FP hand SDF surfaces and wrist", Tol::DEFAULT);
    for c in Golden::load("infantry/huey-cockpit-figures.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        let a = &c["input"]["args"];
        let g = match c["input"]["fn"].as_str().unwrap() {
            "gloveGeo" => crewfig::huey_glove_geometry(
                a[0]["side"].as_str().unwrap(),
                a[0]["gripR"].as_f64().unwrap(),
                a[0]["trigger"] == true,
            ),
            "limbGeo" => crewfig::huey_sleeve_geometry(),
            "sleeveGeo" => handkit::sleeve_geo(
                a[0].as_f64().unwrap(),
                a[1].as_f64().unwrap(),
                a[2].as_f64().unwrap(),
                SleeveOptions {
                    seg: a[3]["seg"].as_u64().unwrap() as usize,
                    rows: a[3]["rows"].as_u64().unwrap() as usize,
                    folds: a[3]["folds"].as_f64().unwrap(),
                    seed: a[3]["seed"].as_f64().unwrap(),
                    cuff: a[3]["cuff"] == true,
                },
            ),
            "fpHandSdf" => {
                let mut s = SdfKit::new();
                let mut rec = SdfHandRecorder::new(&mut s, None, "handR".into(), 0.0026, None);
                let w = handkit::fp_hand_sdf(&mut rec, &a[0]);
                let s = s.mesh(a[1].as_f64().unwrap(), &MeshOptions::default()).unwrap();
                surf.json(&json!({"wrist":[w.x,w.y,w.z],"surface":fixtures::snapshot(&s)}), &c["output"], name);
                continue;
            }
            _ => unreachable!(),
        };
        tally.add(geometry::check_geometry(name, &g, &c["output"], false));
    }
    println!("{}", tally.summary("cockpit sleeve/glove buffers"));
    assert!(surf.report());
}
