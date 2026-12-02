//! Original infantrytransitionbench: every fixed frame, all loads/floors/ADS and all six routes.
mod pose_support;
use ngc_core::{
    jsmath as m,
    three::{Euler, Vector3},
};
use ngc_infantry::{
    humanfig::HumanFigures,
    soldier::{Environment, Soldier},
    soldiermodel,
};
use pose_support::contact::{contact, limb_error};
use serde_json::json;
struct Floor(f64);
impl Environment for Floor {
    fn ground_y(&mut self, _x: f64, _z: f64) -> Option<f64> {
        Some(self.0)
    }
}
#[test]
fn original_all_transitions_floor_body_links_continuity_and_support() {
    let mut figures = HumanFigures::new();
    let mut checks = 0;
    for load in [0, 20, 40] {
        for floor in [0.0, 8.0] {
            for ads in [0, 1] {
                for from in ["stand", "crouch", "prone"] {
                    for to in ["stand", "crouch", "prone"] {
                        if from == to {
                            continue;
                        }
                        let mut sk =
                            soldiermodel::build_marine(&json!({"weapon":"M16A1","detail":"low"}), &mut figures);
                        let mut soldier = Soldier::new(&json!({"load":load,"swayScale":0}));
                        soldier.place(2.0, floor, -3.0, 0.8, from);
                        soldier.state["ads"] = json!(ads);
                        let root = sk.bone("root");
                        sk.model.graph[root].position = Vector3::new(2.0, floor, -3.0);
                        sk.model.graph[root].set_rotation(Euler::xyz(0.0, 0.8, 0.0));
                        let mut environment = Floor(floor);
                        let mut height = |_, _| floor;
                        let (mut min_gap, mut min_hand, mut link_error, mut max_step) =
                            (f64::INFINITY, f64::INFINITY, 0.0, 0.0);
                        let mut hand_overlap = 0;
                        let mut weapon_overlap = 0;
                        let mut previous: Option<Vec<Vector3>> = None;
                        let mut frames = 0;
                        let mut support_frames = 0;
                        for n in 0..1200 {
                            if n > 0 {
                                let input =
                                    if n == 1 { json!({"stance":to,"ads":ads!=0}) } else { json!({"ads":ads!=0}) };
                                soldier.step(1.0 / 240.0, &input, &mut environment, &json!({}), None);
                            }
                            let p = soldiermodel::make_pose(&soldier.pose());
                            soldiermodel::pose_skeleton(
                                &mut sk,
                                &p,
                                if n > 0 { 1.0 / 240.0 } else { 0.0 },
                                Some(&mut height),
                                &mut figures,
                            );
                            let r = contact(&mut sk, &|_, _| floor);
                            let points = sk
                                .bones
                                .iter()
                                .map(|(_, id)| Vector3::from_matrix_position(&sk.model.graph[*id].matrix_world))
                                .collect::<Vec<_>>();
                            if let Some(previous) = previous {
                                for (i, p) in points.iter().enumerate() {
                                    max_step = m::max(max_step, p.distance_to(previous[i]));
                                }
                            }
                            previous = Some(points);
                            link_error = m::max(link_error, limb_error(&mut sk));
                            min_gap = m::min(min_gap, r.min_gap());
                            min_hand = m::min(min_hand, r.min_hand);
                            hand_overlap += r.hands_in_torso;
                            weapon_overlap += r.weapon_in_torso;
                            frames += 1;
                            let support = &sk.state["stanceSupport"];
                            if support["weight"].as_f64().unwrap_or(0.0) > 0.9
                                && support["ground"].as_f64().unwrap_or(0.0) > 0.95
                                && r.min_hand < 0.02
                            {
                                support_frames += 1;
                            }
                            if n > 1
                                && soldier.state["stanceT"].as_f64().unwrap() == 1.0
                                && soldier.state["stance"] == to
                            {
                                break;
                            }
                        }
                        let label = format!("{from}>{to} load{load} floor{floor} ADS{ads}");
                        assert!(min_gap >= -0.02 && min_gap.is_finite(), "{label} floor {min_gap}");
                        assert!(
                            hand_overlap == 0 && weapon_overlap == 0,
                            "{label} hands{hand_overlap} weapon{weapon_overlap}"
                        );
                        assert!(
                            link_error < 1e-6
                                && max_step < 0.04
                                && soldier.state["stance"] == to
                                && soldier.state["stanceT"].as_f64() == Some(1.0),
                            "{label} link{link_error} step{max_step} frames{frames}"
                        );
                        checks += 3;
                        if from == "prone" || to == "prone" {
                            assert!(support_frames > 0, "{label} supportFrames{support_frames} minHand{min_hand}");
                            checks += 1;
                        }
                        println!(
                            "PASS {label} frames{frames} minGap{min_gap} links{link_error} maxStep{max_step} support{support_frames}"
                        );
                    }
                }
            }
        }
    }
    assert_eq!(checks, 264);
    println!("PASS all{checks} original transition assertions");
}
