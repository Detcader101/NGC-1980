use ngc_core::three::ObjId;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{humanfig::HumanFigures, soldiermodel};
use serde_json::{Value, json};
fn transform(sk: &soldiermodel::Skeleton, id: ObjId) -> Value {
    let b = &sk.model.graph[id];
    let q = b.quaternion();
    let e = b.rotation();
    let mut v = json!({"position":[b.position.x,b.position.y,b.position.z],"quaternion":[q.x,q.y,q.z,q.w],"rotation":[e.x,e.y,e.z,e.order.as_str()],"scale":[b.scale.x,b.scale.y,b.scale.z],"visible":b.visible});
    if let Some(w) = &sk.weapon_model {
        if let Some((_, raw)) = w.visible_values.iter().find(|(obj, _)| *obj == id) {
            if let Some(raw) = raw {
                v["visible"] = raw.clone();
            } else {
                v.as_object_mut().unwrap().remove("visible");
            }
        }
    }
    v
}
fn read(sk: &mut soldiermodel::Skeleton) -> Value {
    sk.update_matrices();
    let bones = sk
        .bones
        .iter()
        .map(|(n, id)| {
            let mut t = transform(sk, *id);
            t["world"] = json!(sk.model.graph[*id].matrix_world.elements);
            (n.clone(), t)
        })
        .collect();
    let mut v = json!({"bones":Value::Object(bones),"state":sk.state,"profiles":{"L":sk.person.as_ref().unwrap().grip_profiles[0],"R":sk.person.as_ref().unwrap().grip_profiles[1]},"blink":sk.person.as_ref().unwrap().meshes.iter().map(|(_,id)|sk.model.morph_targets.iter().find(|(obj,_)|obj==id).map(|(_,t)|t.influences.clone()).unwrap_or_default()).collect::<Vec<_>>()});
    if let Some(w) = &sk.weapon_model {
        v["weapon"] = json!({"group":transform(sk,w.group),"parts":Value::Object(w.parts.iter().map(|(n,id)|(n.clone(),transform(sk,*id))).collect())});
    }
    v
}
#[test]
fn source_initial_seated_pose_on_fresh_recorded_constructor_state() {
    let mut figures = HumanFigures::new();
    let mut before = Acc::new("seated constructor recorded pre-step state", Tol::EXACT);
    let mut after = Acc::new("source initial seated pose and weapon IK", Tol::DEFAULT);
    for c in Golden::load("infantry/seated-pose.reference.json").cases() {
        for step in c["steps"].as_array().unwrap() {
            // Each tape contains only this constructor-time call; reconstruct its fresh recorded initial state.
            let mut sk = soldiermodel::build_marine(&c["input"]["options"], &mut figures);
            before.json(&read(&mut sk), &step["state"], c["name"].as_str().unwrap());
            soldiermodel::pose_initial_seat(&mut sk, &mut figures);
            after.json(&read(&mut sk), &step["next"], c["name"].as_str().unwrap());
        }
    }
    assert!(before.report() & after.report());
}
