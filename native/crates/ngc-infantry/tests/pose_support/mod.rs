#![allow(dead_code)]
use ngc_core::three::{Euler, ObjId, Order, Quaternion, Vector3};
use ngc_infantry::{
    humanfig::HumanFigures,
    soldiermodel::{self, Skeleton},
};
use serde_json::{Value, json};
pub fn transform(sk: &Skeleton, id: ObjId) -> Value {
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
pub fn read(sk: &mut Skeleton) -> Value {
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
    let mut v = json!({"bones":Value::Object(bones),"state":sk.state});
    if let Some(p) = &sk.person {
        v["profiles"] = json!({"L":p.grip_profiles[0],"R":p.grip_profiles[1]});
    }
    if let Some(w) = &sk.weapon_model {
        v["weapon"] = json!({"group":transform(sk,w.group),"parts":Value::Object(w.named_parts().iter().map(|(n,id)|(n.clone(),transform(sk,*id))).collect())});
    }
    v
}
fn v(a: &Value) -> Vector3 {
    Vector3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())
}
fn restore_transform(sk: &mut Skeleton, id: ObjId, t: &Value) {
    let b = &mut sk.model.graph[id];
    b.position = v(&t["position"]);
    b.scale = v(&t["scale"]);
    b.visible = t["visible"] != false;
    let a = &t["rotation"];
    let q = &t["quaternion"];
    b.restore_rotation_pair(
        Euler::new(
            a[0].as_f64().unwrap(),
            a[1].as_f64().unwrap(),
            a[2].as_f64().unwrap(),
            Order::parse(a[3].as_str().unwrap()).unwrap(),
        ),
        Quaternion::new(q[0].as_f64().unwrap(), q[1].as_f64().unwrap(), q[2].as_f64().unwrap(), q[3].as_f64().unwrap()),
    );
}
pub fn restore(s: &Value, init: &Value, figures: &mut HumanFigures) -> Skeleton {
    let mut sk = if init["figure"] == true {
        soldiermodel::build_marine(
            &json!({"detail":init["detail"].as_str().unwrap_or("low"),"seed":2,"weapon":init["weapon"].as_str().unwrap_or("M16A1"),"variation":false}),
            figures,
        )
    } else {
        soldiermodel::create_skeleton()
    };
    if let Some(profiles) = s.get("profiles") {
        figures.set_marine_grip_profiles(&mut sk, profiles["L"].as_str(), profiles["R"].as_str());
    }
    for (n, t) in s["bones"].as_object().unwrap() {
        let id = sk.bone(n);
        restore_transform(&mut sk, id, t);
    }
    sk.state = s["state"].clone();
    if let Some(w) = s.get("weapon") {
        let group = sk.weapon_model.as_ref().unwrap().group;
        restore_transform(&mut sk, group, &w["group"]);
        for (n, t) in w["parts"].as_object().unwrap() {
            let id = sk.weapon_model.as_ref().unwrap().part(n).unwrap();
            restore_transform(&mut sk, id, t);
            if let Some((_, raw)) =
                sk.weapon_model.as_mut().unwrap().visible_values.iter_mut().find(|(id2, _)| *id2 == id)
            {
                *raw = t.get("visible").cloned();
            }
        }
    }
    sk.update_matrices();
    sk
}
pub fn step(sk: &mut Skeleton, c: &Value, figures: &mut HumanFigures) {
    let root = sk.bone("root");
    if c["root"]["position"].is_array() {
        sk.model.graph[root].position = v(&c["root"]["position"]);
    }
    if let Some(yaw) = c["root"]["yaw"].as_f64() {
        let mut e = sk.model.graph[root].rotation();
        e.y = yaw;
        sk.model.graph[root].set_rotation(e);
    }
    let p = soldiermodel::make_pose(&c["pose"]);
    let spec = &c["terrain"];
    let n = |k: &str| spec[k].as_f64().unwrap_or(0.0);
    let mut calls = 0;
    let mut sampler = |x: f64, z: f64| {
        calls += 1;
        if spec["kind"] == "nan" || spec["failAt"].as_i64().is_some_and(|limit| calls >= limit) {
            return f64::NAN;
        }
        if spec["kind"] == "infinity" {
            return f64::INFINITY;
        }
        if spec["kind"] == "unreachable" {
            return 100.0;
        }
        n("base")
            + n("x") * x
            + n("z") * z
            + if n("step") != 0.0 && (if spec["splitX"] == true { x } else { z }) < spec["at"].as_f64().unwrap_or(-0.15)
            {
                n("step")
            } else {
                0.0
            }
    };
    soldiermodel::pose_skeleton(
        sk,
        &p,
        c["dt"].as_f64().unwrap_or(0.016),
        if spec["kind"] == "none" { None } else { Some(&mut sampler) },
        figures,
    );
}

pub mod contact;
