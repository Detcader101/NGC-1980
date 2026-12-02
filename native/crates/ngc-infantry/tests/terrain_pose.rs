//! Original infantryterrainbench acceptance predicates and thresholds.
mod pose_support;
use ngc_core::{
    jsmath as m,
    three::{Euler, Vector3},
};
use ngc_infantry::{
    humanfig::HumanFigures,
    soldier::{Environment, Soldier},
    soldiermodel::{self, Skeleton},
};
use pose_support::contact::{contact, limb_error, terrain};
use serde_json::{Value, json};
fn pose(sk: &mut Skeleton, p: Value, dt: f64, height: Option<&dyn Fn(f64, f64) -> f64>, figures: &mut HumanFigures) {
    let mut f = |x, z| height.unwrap()(x, z);
    soldiermodel::pose_skeleton(
        sk,
        &soldiermodel::make_pose(&p),
        dt,
        if height.is_some() { Some(&mut f) } else { None },
        figures,
    );
}
fn point(sk: &mut Skeleton, name: &str) -> Vector3 {
    sk.model.graph.get_world_position(sk.bone(name))
}
fn all_error(a: &Skeleton, b: &Skeleton) -> f64 {
    let mut error = 0.0;
    for (name, id) in &a.bones {
        let bid = b.bone(name);
        for j in 0..16 {
            error = m::max(
                error,
                (a.model.graph[*id].matrix_world.elements[j] - b.model.graph[bid].matrix_world.elements[j]).abs(),
            );
        }
    }
    if let (Some(wa), Some(wb)) = (&a.weapon_model, &b.weapon_model) {
        for j in 0..16 {
            error = m::max(
                error,
                (a.model.graph[wa.group].matrix_world.elements[j] - b.model.graph[wb.group].matrix_world.elements[j])
                    .abs(),
            );
        }
    }
    error
}
#[test]
fn original_standing_terrain_targets_fixed_links_and_no_slide() {
    let mut figures = HumanFigures::new();
    for name in ["cross-slope", "uphill", "downhill", "step"] {
        for yaw in [0.0, 0.8, -1.7] {
            let ground = |x: f64, z: f64| match name {
                "cross-slope" => x * 0.35,
                "uphill" => -z * 0.3,
                "downhill" => z * 0.3,
                _ => {
                    if -m::sin(yaw) * x - m::cos(yaw) * z > 0.15 {
                        0.18
                    } else {
                        0.0
                    }
                }
            };
            let mut sk = soldiermodel::create_skeleton();
            let root = sk.bone("root");
            sk.model.graph[root].set_rotation(Euler::xyz(0.0, yaw, 0.0));
            let (mut min_gap, mut link_error, mut target_error, mut max_slide) = (f64::INFINITY, 0.0, 0.0, 0.0);
            let mut finite = true;
            let mut fits = 0;
            let mut last = [None; 2];
            for n in 0..480 {
                let distance = n as f64 / 240.0 * 1.52;
                let phase = n as f64 / 240.0 * 2.0 * std::f64::consts::PI;
                let x = -m::sin(yaw) * distance;
                let z = -m::cos(yaw) * distance;
                sk.model.graph[root].position = Vector3::new(x, ground(x, z), z);
                pose(
                    &mut sk,
                    json!({"speed":1.52,"gait":"walk","gaitPhase":phase,"moveF":1.52}),
                    1.0 / 240.0,
                    Some(&ground),
                    &mut figures,
                );
                sk.update_matrices();
                for (i, side) in ["L", "R"].iter().enumerate() {
                    let c = sk.state["footContacts"][i].clone();
                    let ankle = point(&mut sk, &format!("foot{side}"));
                    let hip = point(&mut sk, &format!("thigh{side}"));
                    let knee = point(&mut sk, &format!("shin{side}"));
                    link_error = m::max(
                        link_error,
                        m::max((hip.distance_to(knee) - 0.44).abs(), (knee.distance_to(ankle) - 0.42).abs()),
                    );
                    if c["fitted"] == true {
                        fits += 1;
                        target_error = m::max(
                            target_error,
                            m::hypot(&[
                                ankle.x - c["x"].as_f64().unwrap(),
                                ankle.y - c["y"].as_f64().unwrap(),
                                ankle.z - c["z"].as_f64().unwrap(),
                            ]),
                        );
                    }
                    let foot = sk.bone(&format!("foot{side}"));
                    for x in [-0.054, 0.054] {
                        for z in [-0.189, 0.069] {
                            let p = sk.model.graph.local_to_world(foot, Vector3::new(x, -0.071, z));
                            min_gap = m::min(min_gap, p.y - ground(p.x, p.z));
                        }
                    }
                    if c["support"] == true {
                        if let Some(previous) = last[i] {
                            if name != "step" {
                                max_slide = m::max(max_slide, ankle.distance_to(previous));
                            }
                        }
                    }
                    last[i] = if c["support"] == true { Some(ankle) } else { None };
                    finite &= sk.model.graph[foot].matrix_world.elements.iter().all(|v| v.is_finite());
                }
            }
            assert!(finite && link_error < 1e-6, "{name}/{yaw} links {link_error}");
            assert!(
                fits > 0 && target_error < 1e-6 && min_gap > -0.002 && max_slide < 0.001,
                "{name}/{yaw} fits{fits} target{target_error} gap{min_gap} slide{max_slide}"
            );
            println!(
                "PASS {name}/{yaw} finite links{link_error} fits{fits} target{target_error} gap{min_gap} slide{max_slide}"
            );
        }
    }
}
#[test]
fn original_flat_invalid_special_and_low_rollback() {
    let mut figures = HumanFigures::new();
    let invalids = [0.0, f64::INFINITY, f64::NAN, 100.0];
    for h in invalids {
        let ground = |_, _| h;
        let mut a = soldiermodel::create_skeleton();
        let mut b = soldiermodel::create_skeleton();
        let mut error = 0.0;
        for n in 0..80 {
            let p = json!({"speed":2.74,"gait":"run","gaitPhase":n as f64*0.1,"moveR":2.74});
            pose(&mut a, p.clone(), 1.0 / 60.0, None, &mut figures);
            pose(&mut b, p, 1.0 / 60.0, Some(&ground), &mut figures);
            error = m::max(error, all_error(&a, &b));
        }
        assert_eq!(error, 0.0, "standing invalid {h}");
    }
    for extra in [
        json!({"seat":true}),
        json!({"climb":0.3}),
        json!({"swim":{"ph":0.4,"speed":1}}),
        json!({"down":true}),
        json!({"airborne":true}),
    ] {
        let mut sk = soldiermodel::create_skeleton();
        pose(&mut sk, json!({}), 0.0, Some(&|_, _| 0.1), &mut figures);
        let mut calls = 0;
        let mut sampler = |_, _| {
            calls += 1;
            0.1
        };
        soldiermodel::pose_skeleton(&mut sk, &soldiermodel::make_pose(&extra), 0.0, Some(&mut sampler), &mut figures);
        assert!(calls == 0 && sk.state["footContacts"].as_array().unwrap().iter().all(|c| c["active"] == false));
    }
    for stance in ["crouch", "prone"] {
        for h in invalids {
            let ground = |_, _| h;
            let mut a = soldiermodel::build_marine(&json!({"weapon":"M16A1","detail":"low"}), &mut figures);
            let mut b = soldiermodel::build_marine(&json!({"weapon":"M16A1","detail":"low"}), &mut figures);
            let mut error = 0.0;
            for n in 0..12 {
                let p = json!({"stance":stance,"stanceFrom":stance,"stanceTo":stance,"gaitPhase":n as f64*0.3});
                pose(&mut a, p.clone(), 1.0 / 60.0, None, &mut figures);
                pose(&mut b, p, 1.0 / 60.0, Some(&ground), &mut figures);
                error = m::max(error, all_error(&a, &b));
            }
            assert_eq!(error, 0.0, "{stance} invalid {h}");
        }
        for fail_at in [2, 10, 30, 70, 120] {
            let mut a = soldiermodel::build_marine(&json!({"weapon":"M16A1","detail":"low"}), &mut figures);
            let mut b = soldiermodel::build_marine(&json!({"weapon":"M16A1","detail":"low"}), &mut figures);
            let p = soldiermodel::make_pose(&json!({"stance":stance,"stanceFrom":stance,"stanceTo":stance}));
            pose(&mut a, p.clone(), 0.0, Some(&|_, _| 0.1), &mut figures);
            pose(&mut b, p.clone(), 0.0, Some(&|_, _| 0.1), &mut figures);
            let mut calls = 0;
            let mut sample = |_, _| {
                calls += 1;
                if calls >= fail_at { f64::NAN } else { 0.1 }
            };
            soldiermodel::pose_skeleton(&mut a, &p, 1.0 / 60.0, None, &mut figures);
            soldiermodel::pose_skeleton(&mut b, &p, 1.0 / 60.0, Some(&mut sample), &mut figures);
            let error = all_error(&a, &b);
            assert!(
                error == 0.0
                    && a.person.as_ref().unwrap().grip_profiles[0] == b.person.as_ref().unwrap().grip_profiles[0],
                "{stance} failAt{fail_at} calls{calls} error{error}"
            );
        }
    }
    println!("PASS27 original exact fallback/special/rollback checks");
}
#[test]
fn original_low_stance_supports_and_clearances() {
    let mut figures = HumanFigures::new();
    for stance in ["crouch", "prone"] {
        for name in ["cross-35", "cross-75", "uphill-75", "downhill-75", "split-step", "forward-step"] {
            let height = |x: f64, z: f64| match name {
                "cross-35" => x * 0.35,
                "cross-75" => x * 0.75,
                "uphill-75" => -z * 0.75,
                "downhill-75" => z * 0.75,
                "split-step" => {
                    if x > 0.0 {
                        0.18
                    } else {
                        0.0
                    }
                }
                _ => {
                    if z < -0.15 {
                        0.18
                    } else {
                        0.0
                    }
                }
            };
            let root_z = if name == "forward-step" && stance != "crouch" { -0.5 } else { 0.0 };
            for yaw in [0.0, 0.8, -1.7] {
                let mut sk = soldiermodel::build_marine(&json!({"weapon":"M16A1","detail":"low"}), &mut figures);
                let root = sk.bone("root");
                sk.model.graph[root].position = Vector3::new(0.0, height(0.0, root_z), root_z);
                sk.model.graph[root].set_rotation(Euler::xyz(0.0, yaw, 0.0));
                pose(
                    &mut sk,
                    json!({"stance":stance,"stanceFrom":stance,"stanceTo":stance}),
                    0.0,
                    Some(&height),
                    &mut figures,
                );
                let (gap, finite) = terrain(&mut sk, &height, stance);
                let full = contact(&mut sk, &height);
                let link_error = limb_error(&mut sk);
                let fit = &sk.state["lowContact"];
                assert!(finite && gap >= -0.002, "{stance}/{name}/{yaw} supports gap{gap}");
                assert!(
                    fit["active"] == true && fit["maxCorrection"].as_f64().unwrap() <= 0.320001 && link_error < 1e-6,
                    "{stance}/{name}/{yaw} fit{fit} link{link_error}"
                );
                assert!(
                    full.min_gap() >= -0.02 && full.hands_in_torso == 0 && full.weapon_in_torso == 0,
                    "{stance}/{name}/{yaw} gap{} hands{} rifle{}",
                    full.min_gap(),
                    full.hands_in_torso,
                    full.weapon_in_torso
                );
                println!("PASS {stance}/{name}/{yaw} support{gap} contact{} links{link_error}", full.min_gap());
            }
        }
    }
}
struct Floor<'a>(&'a dyn Fn(f64, f64) -> f64);
impl Environment for Floor<'_> {
    fn ground_y(&mut self, x: f64, z: f64) -> Option<f64> {
        Some((self.0)(x, z))
    }
}
#[test]
fn original_low_moving_contacts_under_load() {
    let mut figures = HumanFigures::new();
    for stance in ["crouch", "prone"] {
        for load in [0, 40] {
            for fixture in ["slope", "bound", "step"] {
                let height = |x: f64, _z: f64| match fixture {
                    "slope" => x * 0.35,
                    "bound" => x * 0.75,
                    _ => {
                        if x > 0.0 {
                            0.18
                        } else {
                            0.0
                        }
                    }
                };
                let mut sk = soldiermodel::build_marine(&json!({"weapon":"M16A1","detail":"low"}), &mut figures);
                let mut soldier = Soldier::new(&json!({"load":load,"swayScale":0}));
                soldier.place(0.0, height(0.0, 0.0), 0.0, 0.0, stance);
                let mut env = Floor(&height);
                let (mut gap, mut weapon_gap, mut max_correction) = (f64::INFINITY, f64::INFINITY, 0.0);
                let mut overlap = 0;
                let mut active = 0;
                for n in 0..240 {
                    soldier.step(1.0 / 120.0, &json!({"move":[0,1],"walk":true}), &mut env, &json!({}), None);
                    let root = sk.bone("root");
                    let p = &soldier.state["pos"];
                    sk.model.graph[root].position =
                        Vector3::new(p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap(), p["z"].as_f64().unwrap());
                    sk.model.graph[root].set_rotation(Euler::xyz(0.0, soldier.state["yaw"].as_f64().unwrap(), 0.0));
                    pose(&mut sk, soldier.pose(), 1.0 / 120.0, Some(&height), &mut figures);
                    if n % 10 == 0 {
                        let (r, _) = terrain(&mut sk, &height, stance);
                        let w = contact(&mut sk, &height);
                        gap = m::min(gap, r);
                        weapon_gap = m::min(weapon_gap, w.min_gap());
                        overlap += w.hands_in_torso + w.weapon_in_torso;
                        max_correction =
                            m::max(max_correction, sk.state["lowContact"]["maxCorrection"].as_f64().unwrap_or(0.0));
                        active += usize::from(sk.state["lowContact"]["active"] == true);
                    }
                }
                assert!(gap >= -0.002, "{stance}/{fixture}/{load} gap{gap}");
                assert!(
                    active == 24 && max_correction <= 0.320001,
                    "{stance}/{fixture}/{load} active{active} max{max_correction}"
                );
                assert!(
                    weapon_gap >= -0.02 && overlap == 0,
                    "{stance}/{fixture}/{load} weaponGap{weapon_gap} overlap{overlap}"
                );
                println!(
                    "PASS moving {stance}/{fixture}/{load} gap{gap} active{active} max{max_correction} full{weapon_gap}"
                );
            }
        }
    }
}
