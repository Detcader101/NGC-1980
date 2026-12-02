#[path = "common/figure_fixture.rs"]
mod fixtures;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{humanfig, sdfmesh::MeshOptions};
use serde_json::Value;
#[test]
fn human_bind_and_all_outfit_surfaces() {
    let mut a = Acc::new("human body/outfit surfaces", Tol::DEFAULT);
    for c in Golden::load("infantry/humanfig-leaves.reference.json").cases() {
        let args = &c["input"]["args"];
        let out = match c["input"]["fn"].as_str().unwrap() {
            "bindPose" => Value::Object(
                humanfig::bind_pose().iter().map(|(n, m)| (n.clone(), serde_json::json!(m.elements))).collect(),
            ),
            "bodySdf" => fixtures::snapshot(
                &humanfig::body_sdf(&args[0]).mesh(args[1].as_f64().unwrap(), &MeshOptions::default()).unwrap(),
            ),
            _ => unreachable!(),
        };
        a.json(&out, &c["output"], c["name"].as_str().unwrap());
    }
    assert!(a.report());
}
