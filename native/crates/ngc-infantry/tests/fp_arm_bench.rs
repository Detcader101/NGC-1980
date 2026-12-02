//! The original infantryanimationbench fixed-length reach assertions, unchanged.
use ngc_core::three::{Euler, Quaternion, Vector3};
use ngc_infantry::{
    rifleman::Rifleman,
    viewmodel::{HandSurfaces, InitialView, solve_arm},
    weapons::ItemAllocator,
};
use serde_json::json;
#[test]
fn original_anchored_and_free_hand_reach_assertions() {
    let (mut r, _) =
        Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
    r.soldier.state["ads"] = json!(1);
    let mut vm = InitialView::new(&r, &mut HandSurfaces::new());
    let a = &vm.arms[1];
    let shoulder = a.shoulder;
    let mut count = 0;
    for constrained in [false, true] {
        for distance in [0.0, 0.02, 0.033, 0.1, 0.4, 0.587, 0.8, 2.0] {
            for direction in [Vector3::new(0.0, -1.0, 0.0), Vector3::new(0.0, 0.0, -1.0), a.pole.normalize()] {
                let target = shoulder.add_scaled_vector(direction, distance);
                let q = Quaternion::from_euler(Euler::xyz(0.3, -0.2, 0.1));
                vm.model.graph[a.hand].set_quaternion(q);
                vm.model.graph[a.hand].position = target.sub(vm.hands[1].pose.wrist.apply_quaternion(q));
                solve_arm(&mut vm.model, a, target, constrained);
                let up = &vm.model.graph[a.upper];
                let fo = &vm.model.graph[a.forearm];
                let elbow = Vector3::new(0.0, -0.31, 0.0).apply_quaternion(up.quaternion()).add(up.position);
                let cuff = Vector3::new(0.0, -0.28, 0.0).apply_quaternion(fo.quaternion()).add(fo.position);
                let up_pos = up.position;
                let fo_pos = fo.position;
                assert!(elbow.distance_to(fo_pos) < 1e-8);
                assert!((up_pos.distance_to(elbow) - 0.31).abs() < 1e-10);
                assert!((fo_pos.distance_to(cuff) - 0.28).abs() < 1e-10);
                assert_eq!(up.scale, Vector3::ONE);
                assert_eq!(fo.scale, Vector3::ONE);
                vm.model.graph[a.hand].update_matrix();
                let actual = vm.hands[1].pose.wrist.apply_matrix4(&vm.model.graph[a.hand].matrix);
                assert!(cuff.distance_to(actual) < 1e-8);
                assert_eq!(a.shoulder, shoulder);
                assert!(vm.model.graph[a.hand].quaternion().angle_to(q) < 1e-7);
                if !constrained || (0.033..=0.587).contains(&distance) {
                    assert!(actual.distance_to(target) < 1e-8);
                }
                if constrained {
                    assert_eq!(up_pos, shoulder);
                    assert!(actual.distance_to(shoulder) <= 0.587 + 1e-8);
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 48);
    println!("PASS original anchored/free-hand 48 reach fixtures and connected fixed-length sleeve checks");
}
