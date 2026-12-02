mod pose_support;
use ngc_core::{
    jsmath as m,
    three::{Euler, Vector3},
};
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    humanfig::HumanFigures,
    soldiermodel::{self, Skeleton},
};
use serde_json::{Value, json};
fn ray(sk: &mut Skeleton, from: Vector3, to: Vector3) -> Option<Value> {
    let d = to.sub(from);
    let length = m::hypot(&[d.x, d.y, d.z]);
    soldiermodel::raycast_hitboxes(sk, from, d.multiply_scalar(1.0 / length), length + 1.0, None)
}
#[test]
fn source_local_shapes_coarse_gate_and_armour() {
    let mut a = Acc::new("posed hitbox rays and armour", Tol::DEFAULT);
    let mut figures = HumanFigures::new();
    for c in Golden::load("infantry/hitboxes.reference.json").cases() {
        let got = if c["input"]["fn"] == "KIT_ARMOUR" {
            soldiermodel::kit_armour()
        } else {
            let mut sk = pose_support::restore(&c["input"]["state"], &json!({}), &mut figures);
            let p = &c["input"]["args"];
            let n = |i: usize| p[i].as_f64().unwrap();
            soldiermodel::raycast_hitboxes(
                &mut sk,
                Vector3::new(n(0), n(1), n(2)),
                Vector3::new(n(3), n(4), n(5)),
                n(6),
                Some(&p[7]),
            )
            .unwrap_or(Value::Null)
        };
        a.json(&got, &c["output"], c["name"].as_str().unwrap());
    }
    assert!(a.report());
}
fn marine(options: Value, p: Value, f: &mut HumanFigures) -> Skeleton {
    let mut sk = soldiermodel::build_marine(&options, f);
    let root = sk.bone("root");
    sk.model.graph[root].position = Vector3::new(0.0, 0.0, -25.0);
    sk.model.graph[root].set_rotation(Euler::xyz(0.0, std::f64::consts::PI, 0.0));
    soldiermodel::pose_skeleton(&mut sk, &soldiermodel::make_pose(&p), 0.0, None, f);
    sk
}
#[test]
fn original_infantrybench_hitbox_assertions() {
    let mut f = HumanFigures::new();
    let mut sk = marine(json!({"seed":1,"weapon":null}), json!({}), &mut f);
    let mut hits = Vec::new();
    for (part, bone, p) in [
        ("head", "head", Vector3::new(0.0, 0.17, 0.0)),
        ("thorax", "chest", Vector3::new(0.0, 0.06, 0.0)),
        ("stomach", "spine", Vector3::new(0.0, 0.08, 0.0)),
        ("legL", "thighL", Vector3::new(0.0, -0.25, 0.0)),
        ("legR", "shinR", Vector3::new(0.0, -0.2, 0.0)),
    ] {
        let at = sk.model.graph.local_to_world(sk.bone(bone), p);
        let hit = ray(&mut sk, Vector3::new(at.x, at.y, 0.0), at).unwrap();
        assert_eq!(hit["part"], part);
        hits.push(hit);
    }
    assert_eq!(hits[0]["armour"][0]["item"], "M1 helmet");
    assert!(hits[1]["armour"][0]["item"].as_str().unwrap().contains("flak"));
    let mut ar = marine(json!({"seed":4,"weapon":"M16A1"}), json!({}), &mut f);
    let p = ar.model.graph.local_to_world(ar.bone("spine"), Vector3::new(0.0, 0.08, 0.0));
    assert_eq!(ray(&mut ar, Vector3::new(p.x, p.y, 0.0), p).unwrap()["part"], "armL");
    assert!(ray(&mut sk, Vector3::new(0.8, 1.2, 0.0), Vector3::new(0.8, 1.2, -25.0)).is_none());
    let mut pr = marine(
        json!({"seed":2,"weapon":"M16A1"}),
        json!({"stance":"prone","stanceFrom":"prone","stanceTo":"prone","ads":1}),
        &mut f,
    );
    let p = pr.model.graph.local_to_world(pr.bone("head"), Vector3::new(0.0, 0.1, 0.0));
    assert_eq!(ray(&mut pr, Vector3::new(p.x, p.y, 0.0), p).unwrap()["part"], "head");
    println!("PASS all five original infantrybench posed hitbox checks");
}
