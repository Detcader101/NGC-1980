//! Full default-FIG procedural posture and fitted hand loop. Host terrain is a live callback.
use super::{feet::Feet, math::*, seated::ik_arm, *};
use crate::{
    humanfig::HumanFigures,
    stancepath::{stance_route, tuck_legs},
};
use ngc_core::{jsmath as m, three::Quaternion};
#[path = "grips.rs"]
mod grips;
use grips::{fitted_grips, pose_weapon};
/// Named native departures; the existing pose entry always selects Source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PoseProfile {
    #[default]
    Source,
    /// Bare M16 standing carry across the chest, with a fitted support wrist; source gameplay is unchanged.
    NativeStandingM16,
}
/// Source `poseSkeleton`; sample heights are world-space metres on the host's chosen floor layer.
pub fn pose_skeleton(
    sk: &mut Skeleton,
    p: &Value,
    dt: f64,
    sample: Option<&mut dyn FnMut(f64, f64) -> f64>,
    figures: &mut HumanFigures,
) {
    pose_skeleton_with_profile(sk, p, dt, sample, figures, PoseProfile::Source);
}
pub fn pose_skeleton_with_profile(
    sk: &mut Skeleton,
    p: &Value,
    dt: f64,
    mut sample: Option<&mut dyn FnMut(f64, f64) -> f64>,
    figures: &mut HumanFigures,
    profile: PoseProfile,
) {
    let root = sk.bone("root");
    let pelvis = sk.bone("pelvis");
    if let Some(delta) = sk.tmp["statureDelta"].as_f64() {
        let seated = if dt == 0.0 {
            if truth(&p["seat"]) { 1.0 } else { 0.0 }
        } else {
            sk.state["seatW"].as_f64().unwrap_or(if truth(&p["seat"]) { 1.0 } else { 0.0 })
        };
        let k = if n(p, "stanceT") < 1.0 { smooth(n(p, "stanceT")) } else { 1.0 };
        let upright = if n(p, "stanceT") < 1.0 {
            (if p["stanceFrom"] == "stand" { 1.0 - k } else { 0.0 }) + (if p["stanceTo"] == "stand" { k } else { 0.0 })
        } else if p["stance"] == "stand" {
            1.0
        } else {
            0.0
        };
        let chest = sk.bone("chest");
        sk.model.graph[chest].position.y =
            sk.rest.iter().find(|(name, _)| name == "chest").unwrap().1.y + delta * (1.0 - seated) * upright;
    }
    if let Some(cs) = sk.state.get_mut("footContacts").and_then(Value::as_array_mut) {
        for c in cs {
            c["active"] = json!(false);
        }
    }
    if sk.state.get("lowContact").is_some() {
        sk.state["lowContact"]["active"] = json!(false);
    }
    let t = n(&sk.state, "t") + dt;
    sk.state["t"] = json!(t);
    if let Some(person) = &sk.person {
        let phase = (t + person.seed * 0.731) % 4.7;
        let close = if truth(&p["down"]) { 1.0 } else { 0.12 + 0.88 * m::max(0.0, 1.0 - (phase - 0.12).abs() / 0.12) };
        for (_, targets) in &mut sk.model.morph_targets {
            if !targets.influences.is_empty() {
                targets.influences[0] = close;
            }
        }
    }
    let from = if n(p, "stanceT") < 1.0 { p["stanceFrom"].as_str().unwrap() } else { p["stance"].as_str().unwrap() };
    let to = if n(p, "stanceT") < 1.0 { p["stanceTo"].as_str().unwrap() } else { p["stance"].as_str().unwrap() };
    let k = if n(p, "stanceT") < 1.0 { smooth(n(p, "stanceT")) } else { 1.0 };
    let special = if truth(&p["down"]) {
        Some("down")
    } else if truth(&p["seat"]) {
        Some("sit")
    } else if !p["climb"].is_null() {
        Some("climb")
    } else if truth(&p["swim"]) {
        Some("swim")
    } else {
        None
    };
    let mut route = if special.is_none() && !truth(&p["airborne"]) && !truth(&p["hands"]) {
        stance_route(from, to, n(p, "stanceT"))
    } else {
        None
    };
    let blend = route.as_ref().map_or(k, |r| smooth(r.t));
    let a = stance_pose(special.or(route.as_ref().map(|r| r.from)).unwrap_or(from), p, t);
    let b = stance_pose(special.or(route.as_ref().map(|r| r.to)).unwrap_or(to), p, t);
    for name in POSE_BONES {
        let bone_blend = if route.as_ref().is_some_and(|r| r.to == "prone") && name == "pelvis" {
            smooth(clamp(route.as_ref().unwrap().t / 0.75, 0.0, 1.0))
        } else {
            blend
        };
        set_q(sk, name, quat(a[name]).slerp(quat(b[name]), bone_blend));
    }
    if let Some(r) = route.as_ref().filter(|r| r.to == "prone") {
        mul_q(sk, "spine", quat([-0.4 * m::pow(m::sin(std::f64::consts::PI * r.t), 2.0), 0.0, 0.0]));
    }
    sk.model.graph[pelvis].position = Vector3::new(
        a.pos[0] + (b.pos[0] - a.pos[0]) * blend,
        a.pos[1] + (b.pos[1] - a.pos[1]) * blend,
        a.pos[2] + (b.pos[2] - a.pos[2]) * blend,
    );
    let mut feet = Feet::new(p);
    if let Some(r) = route.as_mut() {
        tuck_legs(sk, r, &a, &b, feet.targets);
    }
    let stand_weight = (if to == "stand" { k } else { 0.0 }) + (if from == "stand" { 1.0 - k } else { 0.0 });
    let weight = if special.is_some() || route.is_some() || truth(&p["airborne"]) {
        0.0
    } else {
        stand_weight * (1.0 - 0.75 * clamp(n(p, "limp"), 0.0, 1.0))
    };
    let terrain_contact = feet.ground(sk, weight, &mut sample);
    let mode = special.unwrap_or("ground");
    if sk.state.get("posture").is_none() {
        sk.state["posture"] = json!({});
        sk.state["modeFrom"] = json!({});
        for name in POSE_BONES {
            sk.state["posture"][name] = value_q(Quaternion::IDENTITY);
            sk.state["modeFrom"][name] = value_q(Quaternion::IDENTITY);
        }
        sk.state["posturePos"] = value_v(Vector3::ZERO);
        sk.state["modePos"] = value_v(Vector3::ZERO);
        sk.state["mode"] = json!(mode);
        sk.state["modeT"] = json!(1);
    }
    if sk.state["mode"] != mode {
        sk.state["modeFrom"] = sk.state["posture"].clone();
        sk.state["modePos"] = sk.state["posturePos"].clone();
        sk.state["mode"] = json!(mode);
        sk.state["modeT"] = json!(if dt > 0.0 { 0 } else { 1 });
    }
    let mode_t = if dt > 0.0 { m::min(1.0, n(&sk.state, "modeT") + dt / 0.32) } else { 1.0 };
    sk.state["modeT"] = json!(mode_t);
    if mode_t < 1.0 {
        let t = smooth(mode_t);
        for name in POSE_BONES {
            let id = sk.bone(name);
            let q = sk.model.graph[id].quaternion();
            set_q(sk, name, read_q(&sk.state["modeFrom"][name]).slerp(q, t));
        }
        sk.model.graph[pelvis].position = read_v(&sk.state["modePos"]).lerp(sk.model.graph[pelvis].position, t);
    }
    if mode == "ground"
        && !terrain_contact
        && from != "prone"
        && to != "prone"
        && !truth(&p["airborne"])
        && !truth(&p["hands"])
    {
        sk.model.graph.update_matrix_world(root, true);
        let mut min = f64::INFINITY;
        for side in ["L", "R"] {
            let foot = sk.bone(&format!("foot{side}"));
            for x in [-0.054, 0.054] {
                for z in [-0.189, 0.069] {
                    let v = sk.model.graph.local_to_world(foot, Vector3::new(x, -0.07, z));
                    let v = sk.model.graph.world_to_local(root, v);
                    min = m::min(min, v.y);
                }
            }
        }
        sk.model.graph[pelvis].position.y += clamp(-min, 0.0, 0.15 * smooth(mode_t));
    }
    for name in POSE_BONES {
        sk.state["posture"][name] = value_q(sk.model.graph[sk.bone(name)].quaternion());
    }
    sk.state["posturePos"] = value_v(sk.model.graph[pelvis].position);
    let seat_target = if truth(&p["seat"]) { 1.0 } else { 0.0 };
    let seat_w = if dt == 0.0 || sk.state.get("seatW").is_none() {
        seat_target
    } else {
        n(&sk.state, "seatW") + clamp(seat_target - n(&sk.state, "seatW"), -dt * 4.0, dt * 4.0)
    };
    sk.state["seatW"] = json!(seat_w);
    if sk.state.get("care").is_none() {
        sk.state["care"] = json!({"w":0,"h":null,"sl":0});
    }
    if truth(&p["hands"]) {
        sk.state["care"]["h"] = p["hands"].clone();
        sk.state["care"]["sl"] = json!(p["sling"].as_f64().unwrap_or(1.0));
    }
    let c = &mut sk.state["care"];
    let cw = clamp(
        n(c, "w") + clamp((if truth(&p["hands"]) { 1.0 } else { 0.0 }) - n(c, "w"), -dt * 4.0, dt * 4.0),
        0.0,
        1.0,
    );
    c["w"] = json!(cw);
    if !truth(&p["hands"]) && cw <= 0.0 {
        c["h"] = Value::Null;
    }
    let hw = if truth(&c["h"]) { smooth(cw) } else { 0.0 };
    let h = if hw > 0.0 { Some(c["h"].clone()) } else { None };
    let sling = if h.is_some() { n(c, "sl") * hw } else { 0.0 };
    if let Some(h) = &h {
        for (name, key) in [("spine", "spine"), ("chest", "chest")] {
            if truth(&h[key]) {
                let e = v(&h[key]);
                mul_q(sk, name, quat([e.x * hw, e.y * hw, e.z * hw]));
            }
        }
        if truth(&h["dy"]) {
            sk.model.graph[pelvis].position.y += n(h, "dy") * hw;
        }
    }
    if truth(&p["grenade"]) && sk.grenade.is_none() {
        let mat = sk.model.add_material(crate::grenademodel::grenade_material());
        let id = sk.model.add_mesh(sk.bone("handR"), "", crate::grenademodel::m67_geometry(), &mat);
        sk.model.graph[id].position = Vector3::new(0.0, -0.08, -0.02);
        sk.grenade = Some(id);
    }
    if let Some(id) = sk.grenade {
        sk.model.graph[id].visible = truth(&p["grenade"]);
    }
    let prone = route.as_ref().map_or(
        (if to == "prone" { k } else { 0.0 }) + (if from == "prone" { 1.0 - k } else { 0.0 }),
        |r| {
            if r.to == "prone" { blend } else { 0.0 }
        },
    );
    let aim_p = clamp(n(p, "aimPitch"), -1.2, 1.2);
    let aim_y = clamp(n(p, "aimYaw"), -0.6, 0.6);
    mul_q(sk, "chest", quat([aim_p * 0.45 * (1.0 - prone), aim_y * 0.5, 0.0]));
    mul_q(sk, "neck", quat([aim_p * 0.3 + n(p, "headPitch") * 0.5 - 0.0, n(p, "headYaw") * 0.4 + aim_y * 0.2, 0.0]));
    mul_q(
        sk,
        "head",
        quat([
            aim_p * (0.25 + 0.4 * prone) + n(p, "headPitch") * 0.5 + 0.5 * prone,
            n(p, "headYaw") * 0.6 + aim_y * 0.3,
            0.0,
        ]),
    );
    if let Some(person) = sk.person.as_ref().filter(|person| {
        person.idle
            && special.is_none()
            && route.is_none()
            && to == "stand"
            && !truth(&p["hands"])
            && !truth(&p["sling"])
    }) {
        let quiet = (1.0 - clamp(n(p, "speed") / 0.5, 0.0, 1.0)) * (1.0 - clamp(n(p, "ads"), 0.0, 1.0));
        let seed = person.seed;
        mul_q(sk, "spine", quat_xyz([0.0, 0.0, quiet * 0.012 * m::sin(t * 0.67 + seed)]));
        mul_q(sk, "chest", quat_xyz([quiet * 0.005 * m::sin(t * 1.4 + seed), 0.0, 0.0]));
        mul_q(
            sk,
            "head",
            quat([quiet * 0.025 * m::sin(t * 0.37 + seed), quiet * 0.085 * m::sin(t * 0.23 + seed * 1.7), 0.0]),
        );
    }
    sk.model.graph.update_matrix_world(root, true);
    let cls = p["cls"].as_str().filter(|s| !s.is_empty()).unwrap_or("rifle");
    let native_grip = profile == PoseProfile::NativeStandingM16
        && p["stance"] == "stand"
        && n(p, "stanceT") >= 1.0
        && special.is_none()
        && !truth(&p["hands"])
        && !truth(&p["sling"])
        && sling == 0.0
        && route.is_none()
        && n(&sk.state, "seatW") == 0.0
        && sk.weapon_model.as_ref().is_some_and(|w| w.key == "M16A1" && w.sub.is_none());
    let grips = fitted_grips(sk, cls, prone, native_grip);
    let free_hands = hw >= 1.0 || truth(&p["down"]) || (n(p, "sling") > 0.0 && !truth(&p["hands"]));
    let support = route.as_ref().map_or(0.0, |r| r.weight);
    let profile_l = if free_hands {
        None
    } else if support > 0.01 {
        Some("palm")
    } else {
        grips[0].as_ref().and_then(|g| g.profile)
    };
    let profile_r = if free_hands { None } else { grips[1].as_ref().and_then(|g| g.profile) };
    let profile_key = format!("{}|{}", profile_l.unwrap_or(""), profile_r.unwrap_or(""));
    if sk.person.is_some() && profile_key != sk.state["tpProfileKey"].as_str().filter(|s| !s.is_empty()).unwrap_or("|")
    {
        figures.set_marine_grip_profiles(sk, profile_l, profile_r);
        sk.state["tpProfileKey"] = json!(profile_key);
    }
    if sk.weapon_model.is_some() {
        pose_weapon(sk, p, aim_p, aim_y, prone, support, sling, special.is_some(), grips, native_grip);
    } else {
        let s = m::sin(n(p, "gaitPhase")) * clamp(n(p, "speed") / 2.0, 0.0, 1.0);
        set_q(sk, "upperArmL", quat([-s * 0.5, 0.0, -0.08]));
        set_q(sk, "upperArmR", quat([s * 0.5, 0.0, 0.08]));
        for name in ["forearmL", "forearmR"] {
            set_q(sk, name, quat([0.3, 0.0, 0.0]));
        }
        set_q(sk, "handL", Quaternion::IDENTITY);
        set_q(sk, "handR", Quaternion::IDENTITY);
    }
    if support > 0.0 {
        let route = route.as_ref().unwrap();
        sk.model.graph.update_matrix_world(root, true);
        let hand = sk.bone("handL");
        let mut target = if let Some(knee) = route.knee {
            sk.model.graph.local_to_world(root, knee)
        } else {
            let shin = sk.bone("shinL");
            let thigh = sk.bone("thighL");
            let a = sk.model.graph.get_world_position(shin);
            let b = sk.model.graph.get_world_position(thigh);
            a.lerp(b, 0.6)
        };
        let yaw = sk.model.graph[root].rotation().y;
        target.y += 0.105;
        target.x -= 0.12 * m::cos(yaw);
        target.z += 0.12 * m::sin(yaw);
        let floor = sk.model.graph[root].position.y + 0.045;
        let ground = if route.to == "prone" { smooth(clamp(route.t / 0.55, 0.0, 1.0)) } else { 0.0 };
        let mw = sk.model.graph.local_to_world(root, Vector3::new(-0.32, 0.045, 0.02));
        target = target.lerp(mw, ground);
        let hand_p = sk.model.graph.get_world_position(hand);
        target = hand_p.lerp(target, support);
        let arc = 0.15 * m::sin(std::f64::consts::PI * support);
        target.x -= arc * m::cos(yaw);
        target.z += arc * m::sin(yaw);
        let root_q = sk.model.graph.get_world_quaternion(root);
        let pole = Vector3::new(-0.5 - prone * 0.45 - support * 0.7, (-1.0 + prone * 0.6) * (1.0 - 0.8 * support), 0.1)
            .apply_quaternion(root_q);
        let pole2 = Vector3::new(-0.75, -0.25, 0.9).apply_quaternion(root_q);
        ik_arm(sk, "L", target, pole.lerp(pole2, support));
        let parent = sk.model.graph.get_world_quaternion(sk.model.graph[hand].parent().unwrap());
        let q =
            parent.invert().multiply(root_q).multiply(quat([-std::f64::consts::PI / 2.0, std::f64::consts::PI, 0.0]));
        let q = sk.model.graph[hand].quaternion().slerp(q, support);
        sk.model.graph[hand].set_quaternion(q);
        sk.state["stanceSupport"] = json!({"weight":support,"ground":ground,"handY":floor});
    } else {
        sk.state["stanceSupport"] = Value::Null;
    }
    if let Some(h) = h {
        sk.model.graph.update_matrix_world(root, true);
        let lift = if truth(&h["stand"]) { sk.model.graph[pelvis].position.y - 0.98 } else { 0.0 };
        let root_q = sk.model.graph.get_world_quaternion(root);
        let pole_r = Vector3::new(0.6, -1.0, 0.3).apply_quaternion(root_q);
        let pole_l = Vector3::new(-0.6, -1.0, 0.3).apply_quaternion(root_q);
        for side in ["L", "R"] {
            if !truth(&h[side]) {
                continue;
            }
            let target = v(&h[side]);
            let hand = sk.bone(&format!("hand{side}"));
            let a = sk.model.graph.get_world_position(hand);
            let b = sk.model.graph.local_to_world(root, Vector3::new(target.x, target.y + lift, target.z));
            let before = sk.model.graph[hand].quaternion();
            ik_arm(sk, side, a.lerp(b, hw), if side == "L" { pole_l } else { pole_r });
            sk.model.graph[hand].set_quaternion(before.slerp(quat([-0.3, 0.0, 0.0]), hw));
        }
    }
    sk.update_matrices();
    // Bounded low-contact fitting follows the complete base/weapon/hand pose above.
    if special.is_none()
        && !truth(&p["airborne"])
        && !truth(&p["hands"])
        && hw == 0.0
        && mode_t == 1.0
        && (from != "stand" || to != "stand")
    {
        if let Some(sample) = sample.as_mut() {
            crate::lowcontact::fit_low_contacts(sk, p, *sample, figures);
        }
    }
}
