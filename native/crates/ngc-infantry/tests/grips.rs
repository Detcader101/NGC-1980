mod pose_support;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{humanfig::HumanFigures, soldiermodel};
use serde_json::{Value, json};
fn surfaces(sk: &soldiermodel::Skeleton) -> Value {
    let inverse = sk.model.graph[sk.weapon_model.as_ref().unwrap().group].matrix_world.invert();
    json!(
        sk.person
            .as_ref()
            .unwrap()
            .meshes
            .iter()
            .map(|(lod, id)| {
                let g = &sk.model.scene.meshes[id].geometry;
                let si = g.attribute("skinIndex").unwrap();
                let sw = g.attribute("skinWeight").unwrap();
                let hands = ["L", "R"]
                    .iter()
                    .map(|side| {
                        let bone =
                            ngc_infantry::figgeo::FIG_BONES.iter().position(|n| *n == format!("hand{side}")).unwrap();
                        let mut points = vec![];
                        for i in 0..si.count() {
                            let mut weight = 0.0;
                            for k in 0..4 {
                                if si.get_component(i, k) == bone as f64 {
                                    weight += sw.get_component(i, k);
                                }
                            }
                            if weight > 0.99 {
                                let p = pose_support::contact::vertex(&sk.model, *id, i).apply_matrix4(&inverse);
                                points.push([p.x, p.y, p.z]);
                            }
                        }
                        (side.to_string(), json!(points))
                    })
                    .collect::<serde_json::Map<String, Value>>();
                json!({"lod":lod,"hands":hands})
            })
            .collect::<Vec<_>>()
    )
}
#[test]
fn source_fitted_third_person_rigs_surfaces_and_care_regrip() {
    let mut figures = HumanFigures::new();
    let mut before = Acc::new("grip rig independent restore", Tol::EXACT);
    let mut after = Acc::new("source fitted TP rigs/skinned hands/care", Tol::DEFAULT);
    let mut fitted = 0;
    let mut steps = 0;
    for c in Golden::load("infantry/grips.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        if c["input"]["fn"] == "buildMarine+poseSkeleton" {
            let input = &c["input"];
            let mut sk = soldiermodel::build_marine(&input["options"], &mut figures);
            let mut cmd = input.clone();
            cmd["terrain"] = json!({"kind":"none"});
            pose_support::step(&mut sk, &cmd, &mut figures);
            let rig = pose_support::read(&mut sk);
            let got = json!({"rig":rig,"anchors":sk.weapon_model.as_ref().unwrap().anchors,"surfaces":surfaces(&sk)});
            after.json(&got, &c["output"], name);
            fitted += 1;
        } else if let Some(trace) = c["steps"].as_array() {
            for (i, step) in trace.iter().enumerate() {
                let mut sk = pose_support::restore(&step["state"], &c["input"], &mut figures);
                before.json(&pose_support::read(&mut sk), &step["state"], &format!("{name}/{i}"));
                pose_support::step(&mut sk, &step["input"], &mut figures);
                after.json(&pose_support::read(&mut sk), &step["next"], &format!("{name}/{i}"));
                steps += 1;
            }
        }
    }
    assert_eq!(fitted, 6);
    assert_eq!(steps, 5);
    assert!(before.report() & after.report());
}
fn transform(model: &ngc_geo::Model, id: ngc_core::three::ObjId) -> Value {
    let b = &model.graph[id];
    let q = b.quaternion();
    let e = b.rotation();
    json!({"position":[b.position.x,b.position.y,b.position.z],"quaternion":[q.x,q.y,q.z,q.w],"rotation":[e.x,e.y,e.z,e.order.as_str()],"scale":[b.scale.x,b.scale.y,b.scale.z],"visible":b.visible})
}
#[test]
fn source_frames_fp_sockets_and_articulated_hands() {
    let mut data = Acc::new("source TP frames, FP sockets and articulated hand skinning", Tol::DEFAULT);
    let mut cases = 0;
    for c in Golden::load("infantry/grips.reference.json").cases() {
        let a = &c["input"]["args"];
        let got=match c["input"]["fn"].as_str().unwrap_or(""){"tpGripFrame"=>{let f=ngc_infantry::handkit::tp_grip_frame(a[0].as_str());json!({"centre":f.centre,"axis":f.axis,"palm":f.palm,"radius":f.radius})},"handSocket"=>ngc_infantry::handposes::hand_socket(a[0].as_str().unwrap(),a[1].as_str().unwrap(),a[2].as_str().unwrap(),a[3].as_bool().unwrap()).map_or(Value::Null,|s|json!({"rotation":[s.rotation.x,s.rotation.y,s.rotation.z,s.rotation.w],"offset":s.offset,"gripR":s.grip_r,"trigger":s.trigger,"thumb":s.thumb})),"buildHand+pose"=>{let mut hand=ngc_infantry::handrig::build_hand(a[0].as_str().unwrap());hand.pose(a[1].as_f64().unwrap(),a[2].as_f64().unwrap());hand.update_matrix_world();let skin=&hand.model.skins[0];let points=(0..hand.model.scene.meshes[&hand.mesh].geometry.position().count()).map(|i|{let v=pose_support::contact::vertex(&hand.model,hand.mesh,i);[v.x,v.y,v.z]}).collect::<Vec<_>>();json!({"wrist":[hand.wrist.x,hand.wrist.y,hand.wrist.z],"meshes":[{"points":points,"bind":skin.bind_matrix.elements,"bones":hand.bones.iter().map(|id|transform(&hand.model,*id)).collect::<Vec<_>>()}]})},_=>continue};
        data.json(&got, &c["output"], c["name"].as_str().unwrap());
        cases += 1;
    }
    assert_eq!(cases, 44);
    assert!(data.report());
}
#[test]
fn source_fitted_hand_morph_weights_and_wrist() {
    use ngc_core::three::Vector3;
    let mut data = Acc::new("source fitted open/index/rail morph controller", Tol::EXACT);
    let mut count = 0;
    for c in Golden::load("infantry/handfits.reference.json").cases() {
        if c["input"]["fn"] != "attachFittedHandPose" {
            continue;
        }
        let a = &c["input"]["args"];
        let vec = |a: &Value| Vector3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap());
        let mut p =
            ngc_infantry::handrig::FittedHandPose::new(vec(&a[0]["profileWrist"]), Some(vec(&a[0]["railWrist"])));
        p.set_pose(a[1].as_f64().unwrap(), a[2].as_f64().unwrap());
        p.set_rail(a[3].as_f64().unwrap());
        data.json(
            &json!({"weights":p.weights,"wrist":[p.wrist.x,p.wrist.y,p.wrist.z]}),
            &c["output"],
            c["name"].as_str().unwrap(),
        );
        count += 1;
    }
    assert_eq!(count, 10);
    assert!(data.report());
}
