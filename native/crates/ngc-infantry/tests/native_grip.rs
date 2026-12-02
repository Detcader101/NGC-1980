mod pose_support;
use ngc_core::three::{Euler, Quaternion, Vector3};
use ngc_infantry::{
    handkit,
    humanfig::HumanFigures,
    soldiermodel::{self as s, PoseProfile, Skeleton},
};
use serde_json::json;
fn contact(sk: &mut Skeleton) -> (f64, f64, f64) {
    sk.update_matrices();
    let w = sk.weapon_model.as_ref().unwrap();
    let fore = sk.model.graph.local_to_world(w.group, w.anchor("fore"));
    let hand = sk.bone("handL");
    let profile = sk.person.as_ref().unwrap().grip_profiles[0].as_deref();
    let c = handkit::tp_grip_frame(profile).centre;
    let palm = sk.model.graph.local_to_world(hand, Vector3::new(c[0], c[1], c[2]));
    let wrist = sk.model.graph.get_world_position(hand);
    let mut max_flex: f64 = 0.0;
    for side in ["L", "R"] {
        let sh = sk.model.graph.get_world_position(sk.bone(&format!("upperArm{side}")));
        let elbow = sk.model.graph.get_world_position(sk.bone(&format!("forearm{side}")));
        let wrist = sk.model.graph.get_world_position(sk.bone(&format!("hand{side}")));
        let upper = elbow.sub(sh);
        let fore = wrist.sub(elbow);
        assert!((upper.length() - 0.30).abs() < 1e-12);
        assert!((fore.length() - 0.27).abs() < 1e-12);
        let flex = upper.normalize().dot(fore.normalize()).clamp(-1.0, 1.0).acos().to_degrees();
        max_flex = max_flex.max(flex);
    }
    (palm.sub(fore).length(), wrist.sub(fore).length(), max_flex)
}
#[test]
fn native_fitted_palm_contacts_unchanged_fore_with_fixed_links_and_legal_elbows() {
    let mut figures = HumanFigures::new();
    let (mut count, mut worst, mut wrist_worst, mut flex_worst) = (0, 0.0f64, 0.0f64, 0.0f64);
    for detail in ["high", "low"] {
        for seed in [1, 2, 4] {
            let mut sk = s::build_marine(&json!({"detail":detail,"seed":seed,"weapon":"M16A1"}), &mut figures);
            for root_yaw in [0.0, 1.3] {
                let root = sk.bone("root");
                sk.model.graph[root].position = Vector3::new(17.0, 8.0, -23.0);
                sk.model.graph[root].set_quaternion(Quaternion::from_euler(Euler::xyz(0.0, root_yaw, 0.0)));
                for pitch in [-0.6, 0.0, 0.6] {
                    for yaw in [-0.5, 0.0, 0.5] {
                        for ads in [0.0, 0.25, 0.5, 0.75, 1.0] {
                            for lean in [-0.5, 0.0, 0.5] {
                                let p = s::make_pose(&json!({"ads":ads,"aimPitch":pitch,"aimYaw":yaw,"lean":lean}));
                                s::pose_skeleton_with_profile(
                                    &mut sk,
                                    &p,
                                    1.0 / 60.0,
                                    Some(&mut |_, _| 8.0),
                                    &mut figures,
                                    PoseProfile::NativeStandingM16,
                                );
                                let (c, w, f) = contact(&mut sk);
                                worst = worst.max(c);
                                wrist_worst = wrist_worst.max(w);
                                flex_worst = flex_worst.max(f);
                                count += 1;
                                assert!(
                                    c <= 0.01,
                                    "{detail}/{seed}/root{root_yaw}/pitch{pitch}/yaw{yaw}/ads{ads}/lean{lean}: palm miss {c}"
                                );
                                assert!(
                                    (w - (0.075f64 * 0.075 + 0.041 * 0.041).sqrt()).abs() < 1e-10,
                                    "anatomical wrist offset {w}"
                                );
                                assert!(f <= 145.0, "{detail}/{seed}/pitch{pitch}/yaw{yaw}/ads{ads}: elbow flex {f}");
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "native fitted grip {count} poses: worst palm contact {worst:.17}m; wrist offset {wrist_worst:.17}m; worst elbow flex {flex_worst:.9}deg; upper/fore .30/.27m unchanged"
    );
}
#[test]
fn native_option_preserves_other_weapons_special_poses_and_source_anchor_values() {
    let mut figures = HumanFigures::new();
    for weapon in ["M16A1/M203", "M60", "M72A2", "M1911A1", "M16A1"] {
        for options in [
            json!({"stance":"crouch"}),
            json!({"stance":"prone"}),
            json!({"seat":true}),
            json!({"down":true}),
            json!({"swim":{"ph":0.3}}),
            json!({"sling":1}),
            json!({"hands":{"L":[0.2,1.3,-0.3]}}),
        ] {
            let o = json!({"seed":1,"detail":"low","weapon":weapon,"variation":false});
            let mut a = s::build_marine(&o, &mut figures);
            let mut b = s::build_marine(&o, &mut figures);
            let p = s::make_pose(&options);
            s::pose_skeleton(&mut a, &p, 1.0 / 60.0, None, &mut figures);
            s::pose_skeleton_with_profile(&mut b, &p, 1.0 / 60.0, None, &mut figures, PoseProfile::NativeStandingM16);
            assert_eq!(pose_support::read(&mut a), pose_support::read(&mut b), "fallback {weapon}/{options}");
        }
    }
    let mut sk = s::build_marine(&json!({"seed":1,"detail":"high","weapon":"M16A1"}), &mut figures);
    let anchors = sk.weapon_model.as_ref().unwrap().anchors.clone();
    s::pose_skeleton_with_profile(
        &mut sk,
        &s::make_pose(&json!({})),
        1.0 / 60.0,
        None,
        &mut figures,
        PoseProfile::NativeStandingM16,
    );
    assert_eq!(sk.weapon_model.as_ref().unwrap().anchors, anchors);
}
#[test]
fn native_ads_contact_and_weapon_motion_are_continuous_at_60_150_360_fps() {
    let mut figures = HumanFigures::new();
    for fps in [60, 150, 360] {
        let mut sk = s::build_marine(&json!({"seed":1,"detail":"high","weapon":"M16A1"}), &mut figures);
        let mut previous = None;
        let mut worst: f64 = 0.0;
        for frame in 0..=fps * 2 {
            let ads = if frame <= fps { frame as f64 / fps as f64 } else { 2.0 - frame as f64 / fps as f64 };
            let p = s::make_pose(&json!({"ads":ads}));
            s::pose_skeleton_with_profile(
                &mut sk,
                &p,
                1.0 / fps as f64,
                Some(&mut |_, _| 0.0),
                &mut figures,
                PoseProfile::NativeStandingM16,
            );
            let (c, _, f) = contact(&mut sk);
            assert!(c <= 0.01 && f <= 145.0);
            let g = sk.weapon_model.as_ref().unwrap().group;
            let position = sk.model.graph.get_world_position(g);
            if let Some(last) = previous {
                worst = worst.max(position.sub(last).length());
            }
            previous = Some(position);
        }
        assert!(worst < 0.025, "ADS {fps}fps position step {worst}");
        println!("native ADS {fps}fps worst weapon position step {worst:.12}m");
    }
}
