use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::soldiermodel;
use serde_json::{Value, json};
#[test]
fn source_authored_stance_pose_angles() {
    let mut a = Acc::new("source authored stance pose", Tol::DEFAULT);
    for c in Golden::load("infantry/stance-pose.reference.json").cases() {
        let p = &c["input"]["args"];
        let got = soldiermodel::stance_pose(p[0].as_str().unwrap(), &p[1], p[2].as_f64().unwrap());
        let e = Value::Object(got.e.into_iter().map(|(n, e)| (n, json!(e))).collect());
        a.json(&json!({"e":e,"pos":got.pos}), &c["output"], c["name"].as_str().unwrap());
    }
    assert!(a.report());
}
