mod pose_support;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{humanfig::HumanFigures, soldiermodel};
use serde_json::json;
#[test]
fn source_independent_skeleton_pose_terrain_and_low_contacts() {
    let mut figures = HumanFigures::new();
    let mut before = Acc::new("recorded skeleton transform/state restoration", Tol::EXACT);
    let mut after = Acc::new("source one-step skeleton pose/terrain/contact", Tol::DEFAULT);
    for c in Golden::load("infantry/skeleton.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        if let Some(steps) = c["steps"].as_array() {
            for (i, step) in steps.iter().enumerate() {
                let mut sk = pose_support::restore(&step["state"], &c["input"], &mut figures);
                before.json(&pose_support::read(&mut sk), &step["state"], &format!("{name}/{i}"));
                pose_support::step(&mut sk, &step["input"], &mut figures);
                after.json(&pose_support::read(&mut sk), &step["next"], &format!("{name}/{i}"));
            }
        } else if c["input"]["fn"] == "createSkeleton" {
            before.json(&pose_support::read(&mut soldiermodel::create_skeleton()), &c["output"], name);
        } else if c["input"]["fn"] == "BONES" {
            before.json(&ngc_infantry::humanfig::data()["RIG"], &c["output"], name);
        } else if c["input"]["fn"] == "LEN" {
            before.json(&json!({"upperArm":0.3,"forearm":0.27,"thigh":0.44,"shin":0.42}), &c["output"], name);
        } else if c["input"]["fn"] == "HITBOXES" {
            before.json(soldiermodel::hitboxes(), &c["output"], name);
        } else if c["input"]["fn"] == "makePose" {
            before.json(&soldiermodel::make_pose(&c["input"]["args"][0]), &c["output"], name);
        }
    }
    assert!(before.report() & after.report());
}
