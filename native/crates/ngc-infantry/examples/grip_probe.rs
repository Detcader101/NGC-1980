//! Diagnostic native/source wrist contact and fixed-link measurements, no rendering.
use ngc_core::three::Vector3;
use ngc_infantry::{
    humanfig::HumanFigures,
    soldiermodel::{self as s, PoseProfile},
};
use serde_json::json;
fn main() {
    let mut figures = HumanFigures::default();
    for profile in [PoseProfile::Source, PoseProfile::NativeStandingM16] {
        let mut sk = s::build_marine(&json!({"seed":1,"detail":"high","weapon":"M16A1"}), &mut figures);
        for ads in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let p = s::make_pose(&json!({"ads":ads}));
            for _ in 0..120 {
                s::pose_skeleton_with_profile(&mut sk, &p, 1.0 / 60.0, Some(&mut |_, _| 0.0), &mut figures, profile);
            }
            sk.update_matrices();
            let w = sk.weapon_model.as_ref().unwrap();
            let fore = sk.model.graph.local_to_world(w.group, w.anchor("fore"));
            let wrist = sk.model.graph.get_world_position(sk.bone("handL"));
            let contact = sk.model.graph.local_to_world(sk.bone("handL"), {
                let c = ngc_infantry::handkit::tp_grip_frame(sk.person.as_ref().unwrap().grip_profiles[0].as_deref())
                    .centre;
                Vector3::new(c[0], c[1], c[2])
            });
            let shoulder = sk.model.graph.get_world_position(sk.bone("upperArmL"));
            let elbow = sk.model.graph.get_world_position(sk.bone("forearmL"));
            let eye = sk.model.graph.local_to_world(sk.bone("head"), Vector3::new(0.0, 0.09, -0.095));
            println!(
                "{}",
                json!({"profile":format!("{profile:?}"),"ads":ads,"wrist_to_fore":wrist.sub(fore).length(),"palm_to_fore":contact.sub(fore).length(),"shoulder_wrist":wrist.sub(shoulder).length(),"upper":elbow.sub(shoulder).length(),"forearm":wrist.sub(elbow).length(),"eye":[eye.x,eye.y,eye.z],"weapon_position":[sk.model.graph[w.group].position.x,sk.model.graph[w.group].position.y,sk.model.graph[w.group].position.z]})
            );
        }
    }
}
