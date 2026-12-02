//! The original `poseSkeleton(sk, makePose({seat:true}), 0)` constructor call used by rotary figures and crewfig.
//! This narrow entry keeps that complete branch; general stepped pose/terrain rules follow separately.
use super::*;
use ngc_core::{
    jsmath as m,
    three::{Euler, Matrix4, Order, Quaternion},
};
fn q(e: [f64; 3], order: Order) -> Quaternion {
    Quaternion::from_euler(Euler::new(e[0], e[1], e[2], order))
}
fn value_q(q: Quaternion) -> Value {
    json!({"$math":"DQuat","value":[q.x,q.y,q.z,q.w]})
}
fn value_v(v: Vector3) -> Value {
    json!({"$math":"DVec3","value":[v.x,v.y,v.z]})
}
fn set_q(sk: &mut Skeleton, bone: &str, q: Quaternion) {
    let id = sk.bone(bone);
    sk.model.graph[id].set_quaternion(q);
}
fn mul_q(sk: &mut Skeleton, bone: &str, qq: Quaternion) {
    let id = sk.bone(bone);
    let qq = sk.model.graph[id].quaternion().multiply(qq);
    sk.model.graph[id].set_quaternion(qq);
}
fn frame(x: [f64; 3], y: [f64; 3], z: [f64; 3]) -> Quaternion {
    Quaternion::from_rotation_matrix(&Matrix4::make_basis(
        Vector3::new(x[0], x[1], x[2]),
        Vector3::new(y[0], y[1], y[2]),
        Vector3::new(z[0], z[1], z[2]),
    ))
}
pub(super) fn ik_arm(sk: &mut Skeleton, side: &str, target: Vector3, pole: Vector3) {
    let upper = sk.bone(&format!("upperArm{side}"));
    let fore = sk.bone(&format!("forearm{side}"));
    let g = &mut sk.model.graph;
    g.update_world_matrix(upper, true, false);
    let s = g.get_world_position(upper);
    let (a, b) = (0.3, 0.27);
    let d = target.sub(s);
    let len = m::min(a + b - 0.002, m::max(0.08, d.length()));
    let d = d.normalize();
    let x = (a * a - b * b + len * len) / (2.0 * len);
    let h = m::max(0.0, a * a - x * x).sqrt();
    let pp = pole.add_scaled_vector(d, -pole.dot(d)).normalize();
    let e = s.add_scaled_vector(d, x).add_scaled_vector(pp, h);
    let parent = g[upper].parent().unwrap();
    let pq = g.get_world_quaternion(parent);
    let dl = e.sub(s).normalize().apply_quaternion(pq.invert());
    g[upper].set_quaternion(Quaternion::from_unit_vectors(Vector3::new(0.0, -1.0, 0.0), dl));
    g.update_world_matrix(upper, false, false);
    let pq = g.get_world_quaternion(upper);
    let t = target.sub(e).normalize().apply_quaternion(pq.invert());
    g[fore].set_quaternion(Quaternion::from_unit_vectors(Vector3::new(0.0, -1.0, 0.0), t));
    g.update_world_matrix(fore, false, false);
}
pub fn pose_initial_seat(sk: &mut Skeleton, figures: &mut crate::humanfig::HumanFigures) {
    assert_eq!(sk.state, json!({"quats":{},"t":0}), "this entry is the source's initial seated constructor call");
    let root = sk.bone("root");
    let p = make_pose(&json!({"seat":true}));
    if sk.tmp.get("statureDelta").is_some() {
        let chest = sk.bone("chest");
        sk.model.graph[chest].position.y = sk.rest.iter().find(|(n, _)| n == "chest").unwrap().1.y;
    }
    sk.state["t"] = json!(sk.state["t"].as_f64().unwrap() + 0.0);
    if let Some(person) = &sk.person {
        let phase = (sk.state["t"].as_f64().unwrap() + person.seed * 0.731) % 4.7;
        let close = 0.12 + 0.88 * m::max(0.0, 1.0 - (phase - 0.12).abs() / 0.12);
        for (_, t) in &mut sk.model.morph_targets {
            if !t.influences.is_empty() {
                t.influences[0] = close;
            }
        }
    }
    let a = stance_pose("sit", &p, 0.0);
    let b = stance_pose("sit", &p, 0.0);
    for name in POSE_BONES {
        set_q(sk, name, q(a[name], Order::YXZ).slerp(q(b[name], Order::YXZ), 1.0));
    }
    let pelvis = sk.bone("pelvis");
    sk.model.graph[pelvis].position = Vector3::new(
        a.pos[0] + (b.pos[0] - a.pos[0]) * 1.0,
        a.pos[1] + (b.pos[1] - a.pos[1]) * 1.0,
        a.pos[2] + (b.pos[2] - a.pos[2]) * 1.0,
    );
    sk.state["posture"] = json!({});
    sk.state["modeFrom"] = json!({});
    for name in POSE_BONES {
        sk.state["posture"][name] = value_q(Quaternion::IDENTITY);
        sk.state["modeFrom"][name] = value_q(Quaternion::IDENTITY);
    }
    sk.state["posturePos"] = value_v(Vector3::ZERO);
    sk.state["modePos"] = value_v(Vector3::ZERO);
    sk.state["mode"] = json!("sit");
    sk.state["modeT"] = json!(1);
    for name in POSE_BONES {
        sk.state["posture"][name] = value_q(sk.model.graph[sk.bone(name)].quaternion());
    }
    sk.state["posturePos"] = value_v(sk.model.graph[pelvis].position);
    sk.state["seatW"] = json!(1);
    sk.state["care"] = json!({"w":0,"h":null,"sl":0});
    mul_q(sk, "chest", q([0.0, 0.0, 0.0], Order::YXZ));
    mul_q(sk, "neck", q([0.0, 0.0, 0.0], Order::YXZ));
    mul_q(sk, "head", q([0.0, 0.0, 0.0], Order::YXZ));
    sk.update_matrices();
    if sk.weapon_model.is_some() {
        figures.set_marine_grip_profiles(sk, Some("tube28"), Some("tube28"));
        sk.state["tpProfileKey"] = json!("tube28|tube28");
        let w = sk.weapon_model.as_ref().unwrap();
        assert_eq!(w.key, "M16A1");
        assert!(w.sub.is_none());
        let group = w.group;
        let butt = w.anchor("butt");
        let fore_anchor = w.anchor("fore");
        let eye_relief = w.sight["eyeRelief"].as_f64().unwrap_or(0.075);
        let head = sk.bone("head");
        let chest = sk.bone("chest");
        let g = &mut sk.model.graph;
        let eye = g.local_to_world(head, Vector3::new(0.0, 0.09, -0.095));
        let eye = g.world_to_local(root, eye);
        let aim = q([0.0, 0.0, 0.0], Order::YXZ);
        let ads = Vector3::new(0.0, 0.0, -eye_relief).apply_quaternion(aim).add(eye);
        let low = q([-0.6, 0.0, 0.0], Order::YXZ);
        let b = g.local_to_world(chest, Vector3::new(0.15, 0.13, -0.12));
        let b = g.world_to_local(root, b).sub(butt.apply_quaternion(low));
        let k2 = m::max(0.0, 0.0);
        g[group].position = b.lerp(ads, k2);
        g[group].set_quaternion(low.slerp(aim, k2));
        let seated = q([std::f64::consts::PI / 2.0 - 0.12, 0.0, 0.0], Order::XYZ);
        let rotation = g[group].quaternion().slerp(seated, 1.0);
        g[group].set_quaternion(rotation);
        let b = Vector3::new(0.0, 0.03, -0.32).sub(butt.apply_quaternion(seated));
        g[group].position = g[group].position.lerp(b, 1.0);
        g.update_matrix_world(group, true);
        let rot_l = frame([0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]);
        let rot_r = frame([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]);
        let centre = crate::handkit::tp_grip_frame(Some("tube28")).centre;
        let centre = Vector3::new(centre[0], centre[1], centre[2]);
        let right = fore_anchor.add(Vector3::new(0.0, -0.002, 0.09)).sub(centre.apply_quaternion(rot_r));
        let left = fore_anchor.add(Vector3::new(0.0, -0.002, 0.0)).sub(centre.apply_quaternion(rot_l));
        let right = g.local_to_world(group, right);
        let left = g.local_to_world(group, left);
        let rootq = g.get_world_quaternion(root);
        let pole_r = Vector3::new(0.6, -1.0, 0.3).apply_quaternion(rootq);
        let pole_l = Vector3::new(-0.5, -1.0, 0.1).apply_quaternion(rootq);
        ik_arm(sk, "R", right, pole_r);
        ik_arm(sk, "L", left, pole_l);
        for (side, rotation) in [("L", rot_l), ("R", rot_r)] {
            let hand = sk.bone(&format!("hand{side}"));
            let parent = sk.model.graph[hand].parent().unwrap();
            let parentq = sk.model.graph.get_world_quaternion(parent);
            let weaponq = sk.model.graph.get_world_quaternion(group);
            sk.model.graph[hand].set_quaternion(parentq.invert().multiply(weaponq).multiply(rotation));
        }
    } else {
        let s = 0.0;
        set_q(sk, "upperArmL", q([-s * 0.5, 0.0, -0.08], Order::XYZ));
        set_q(sk, "upperArmR", q([s * 0.5, 0.0, 0.08], Order::XYZ));
        for name in ["forearmL", "forearmR"] {
            set_q(sk, name, q([0.3, 0.0, 0.0], Order::XYZ));
        }
        set_q(sk, "handL", Quaternion::IDENTITY);
        set_q(sk, "handR", Quaternion::IDENTITY);
    }
    sk.state["stanceSupport"] = Value::Null;
    sk.update_matrices();
}
