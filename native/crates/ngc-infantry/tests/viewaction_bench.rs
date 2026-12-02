//! Original infantryanimationbench predicates for the real action/hand/mechanical pass.
use ngc_core::three::Vector3;
use ngc_infantry::{
    rifleman::{RifleEnvironment, Rifleman},
    soldier::Environment,
    viewmodel::{ActionProfile, ActionState, HandSurfaces, InitialView, PlacementState},
    weapons::{ItemAllocator, SimpleInventory},
};
use serde_json::{Value, json};
use std::sync::Arc;
struct Ground;
impl Environment for Ground {
    fn ground_y(&mut self, _: f64, _: f64) -> Option<f64> {
        Some(0.0)
    }
}
impl RifleEnvironment for Ground {}
struct Fixture {
    r: Rifleman,
    inv: SimpleInventory,
    surfaces: HandSurfaces,
    vm: InitialView,
    action: ActionState,
    motion: PlacementState,
}
impl Fixture {
    fn new(slot: usize, gl: bool) -> Self {
        let (mut r, mut inv) =
            Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
        r.step(1.0 / 120.0, &json!({}), &mut Ground, &json!({}), &mut inv);
        r.state["slot"] = json!(slot);
        r.state["glMode"] = json!(gl);
        let mut surfaces = HandSurfaces::new();
        let vm = InitialView::new(&r, &mut surfaces);
        Self { r, inv, surfaces, vm, action: ActionState::default(), motion: PlacementState::default() }
    }
    fn update(&mut self, dt: f64) {
        let cls = if self.r.state["glMode"] == true && self.r.carrier().unwrap().gl.is_some() {
            "gl"
        } else {
            self.r.carrier().unwrap().def()["cls"].as_str().unwrap()
        };
        let p = self.motion.step(dt, &self.r, cls, &self.vm.weapon.sight, &[]);
        self.action.step(
            dt,
            &self.r,
            &p,
            &self.motion,
            &mut self.vm.model,
            &mut self.vm.weapon,
            &self.vm.arms,
            &mut self.vm.hands,
            &mut self.surfaces,
        );
    }
    fn positions(&self) -> [Vector3; 3] {
        [
            self.vm.model.graph[self.vm.arms[0].hand].position,
            self.vm.model.graph[self.vm.arms[1].hand].position,
            self.vm.model.graph[self.vm.weapon.group].position,
        ]
    }
    fn simulate(&mut self, dt: f64) {
        self.r.step(dt, &json!({}), &mut Ground, &json!({}), &mut self.inv);
    }
}
#[test]
fn original_sparse_action_paths_keep_hands_and_weapon_continuous() {
    let mut maximum = 0.0_f64;
    for (slot, gl, name) in [
        (0, false, "tactical"),
        (0, false, "speed"),
        (0, false, "charge"),
        (0, false, "inspect"),
        (0, true, "reload"),
        (1, false, "reload"),
        (1, false, "barrel"),
        (2, false, "extend"),
        (3, false, "tactical"),
        (3, false, "speed"),
        (3, false, "inspect"),
    ] {
        let mut f = Fixture::new(slot, gl);
        f.r.cur_mut().unwrap().replace_action(json!({"name":name,"t":0,"dur":5,"keys":[]}));
        f.update(0.2);
        let mut previous: Option<[Vector3; 3]> = None;
        for i in 0..=1000 {
            f.r.cur_mut().unwrap().state["act"]["t"] = json!(i as f64 / 1000.0 * 5.0);
            f.update(0.0);
            let points = f.positions();
            assert!(points.iter().all(|p| [p.x, p.y, p.z].iter().all(|n| n.is_finite())));
            if let Some(previous) = previous {
                for j in 0..3 {
                    maximum = maximum.max(points[j].distance_to(previous[j]));
                }
            }
            previous = Some(points);
        }
        assert!(maximum < 0.025, "{slot}/{gl}/{name}: largest0.1%-duration step{maximum}");
    }
    println!("PASS original11 sparse action paths/11011 samples; largest step{maximum}");
}
#[test]
fn original_cancel_retains_instantaneous_pose_and_returns_to_ready() {
    let mut f = Fixture::new(0, false);
    f.r.cur_mut().unwrap().replace_action(json!({"name":"inspect","t":0.4,"dur":1,"keys":[]}));
    f.update(0.2);
    let p = f.positions();
    f.r.cur_mut().unwrap().cancel();
    f.update(0.0);
    let q = f.positions();
    assert!(p[2].distance_to(q[2]) < 1e-10);
    assert!(p[0].distance_to(q[0]) < 1e-10);
    for _ in 0..180 {
        f.update(1.0 / 120.0);
    }
    assert!(f.action.action.is_none());
    let p = f.positions()[2];
    assert!([p.x, p.y, p.z].iter().all(|n| n.is_finite()));
}
#[test]
fn original_m203_held_round_keeps_carrier_magazine() {
    let mut f = Fixture::new(0, true);
    f.r.cur_mut().unwrap().replace_action(json!({"name":"reload","t":0.68,"dur":1,"keys":[]}));
    f.update(0.2);
    assert!(f.action.held.round && f.action.held.group);
    assert!(!f.action.held.magazine);
    assert_eq!(f.action.state["mag"], "in");
}
#[test]
fn real_weapon_starts_keep_source_identity_until_replaced_even_between_presentations() {
    let mut f = Fixture::new(0, false);
    assert!(f.r.cur_mut().unwrap().start("inspect", &json!({}), &mut f.inv));
    let first = f.r.cur().unwrap().action_identity.clone();
    f.update(0.03);
    assert_eq!(f.action.transitions, 1);
    f.simulate(1.0 / 120.0);
    assert!(Arc::ptr_eq(&first, &f.r.cur().unwrap().action_identity));
    f.update(0.03);
    assert_eq!(f.action.transitions, 1);
    f.r.cur_mut().unwrap().cancel();
    assert!(f.r.cur_mut().unwrap().start("inspect", &json!({}), &mut f.inv));
    assert!(!Arc::ptr_eq(&first, &f.r.cur().unwrap().action_identity));
    f.update(0.0);
    assert_eq!(f.action.transitions, 2);
    assert_eq!(f.action.transition, 0.0);
}
#[test]
fn original_m1911_locked_slide_waits_for_simulation_release() {
    for name in ["speed", "tactical"] {
        let mut f = Fixture::new(3, false);
        {
            let w = f.r.cur_mut().unwrap();
            w.state["bolt"] = json!("locked");
            w.state["chamber"] = Value::Null;
            w.state["mag"]["rounds"] = json!(0);
        }
        assert!(f.r.cur_mut().unwrap().start(name, &json!({}), &mut f.inv));
        let release = f.r.cur().unwrap().state["act"]["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k[1] == "slideRelease")
            .unwrap()[0]
            .as_f64()
            .unwrap();
        let mut held = 0;
        let mut closed = false;
        for _ in 0..1200 {
            if !f.r.cur().unwrap().busy() {
                break;
            }
            f.simulate(1.0 / 240.0);
            f.update(0.0);
            let w = f.r.cur().unwrap();
            if w.busy() && w.state["act"]["t"].as_f64().unwrap() / w.state["act"]["dur"].as_f64().unwrap() < release {
                assert_eq!(f.action.state["slide"].as_f64(), Some(1.0));
                if w.state["mag"]["rounds"].as_f64().unwrap_or(0.0) > 0.0 {
                    held += 1;
                }
            }
            if w.state["bolt"] == "fwd" {
                assert_eq!(f.action.state["slide"].as_f64(), Some(0.0));
                assert!(!w.state["chamber"].is_null());
                closed = true;
            }
        }
        assert!(held > 10 && closed);
        assert!(!f.r.cur().unwrap().busy());
    }
}
#[test]
fn original_m1911_loaded_speed_reload_keeps_slide_closed() {
    let mut f = Fixture::new(3, false);
    assert!(!f.r.cur().unwrap().state["chamber"].is_null());
    assert!(f.r.cur_mut().unwrap().start("speed", &json!({}), &mut f.inv));
    assert!(!f.r.cur().unwrap().state["act"]["keys"].as_array().unwrap().iter().any(|k| k[1] == "slideRelease"));
    for _ in 0..600 {
        if !f.r.cur().unwrap().busy() {
            break;
        }
        f.simulate(1.0 / 240.0);
        f.update(0.0);
        assert_eq!(f.action.state["slide"].as_f64(), Some(0.0));
    }
    assert!(!f.r.cur().unwrap().busy());
}

fn rotation_error(a: ngc_core::three::Quaternion, b: ngc_core::three::Quaternion) -> f64 {
    1.0 - (a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w).abs().min(1.0)
}
#[test]
fn native_transition_rotates_toward_the_actual_channel_target_without_changing_mechanics() {
    let mut samples = 0;
    let mut largest_error: f64 = 0.0;
    let mut moved = 0;
    for (slot, gl, name) in [
        (0, false, "tactical"),
        (0, false, "speed"),
        (0, false, "charge"),
        (0, false, "checkMag"),
        (0, false, "inspect"),
        (0, true, "reload"),
        (1, false, "reload"),
        (1, false, "barrel"),
        (2, false, "extend"),
        (3, false, "tactical"),
    ] {
        let mut f = Fixture::new(slot, gl);
        f.action.profile = ActionProfile::NativeHandTransitions;
        f.update(0.2);
        let from = std::array::from_fn::<_, 2, _>(|i| f.vm.model.graph[f.vm.arms[i].hand].quaternion());
        f.r.cur_mut().unwrap().replace_action(json!({"name":name,"t":0.35,"dur":1,"keys":[]}));
        let mut target = Fixture::new(slot, gl);
        for _ in 0..20 {
            target.r = f.r.clone();
            target.motion = f.motion.clone();
            target.action.last_action = Some(target.r.cur().unwrap().action_identity.clone());
            target.action.transition = 1.0;
            target.update(1.0 / 150.0);
            f.update(1.0 / 150.0);
            for (i, from) in from.iter().enumerate() {
                let q = f.vm.model.graph[f.vm.arms[i].hand].quaternion();
                let wanted = target.vm.model.graph[target.vm.arms[i].hand].quaternion();
                let expected = if f.action.transition < 1.0 {
                    from.slerp(wanted, ngc_infantry::animation::ease_pose(f.action.transition))
                } else {
                    wanted
                };
                let err = rotation_error(q, expected);
                largest_error = largest_error.max(err);
                assert!(err < 1e-12, "{slot}/{gl}/{name}/{i}:rotation error {err}");
                if f.action.transition < 1.0 && rotation_error(*from, q) > 1e-8 {
                    moved += 1;
                }
            }
            assert_eq!(f.action.state, target.action.state);
            assert_eq!(f.action.held.magazine, target.action.held.magazine);
            assert_eq!(f.action.held.round, target.action.held.round);
            samples += 1;
        }
    }
    assert!(moved > 50, "native transition must actually rotate before its endpoint");
    println!(
        "native transitions {samples} independent target comparisons;worst quaternion dot deficit {largest_error:.17};{moved} interior hand rotations;mechanics unchanged"
    );
}
#[test]
fn native_cancellation_and_identical_restart_capture_the_presented_orientation_at_zero_time() {
    let mut f = Fixture::new(0, false);
    f.action.profile = ActionProfile::NativeHandTransitions;
    f.update(0.2);
    f.r.cur_mut().unwrap().replace_action(json!({"name":"tactical","t":0.35,"dur":1,"keys":[]}));
    f.update(0.035);
    for restart in [false, true] {
        let before = std::array::from_fn::<_, 2, _>(|i| f.vm.model.graph[f.vm.arms[i].hand].quaternion());
        let positions = f.positions();
        if restart {
            f.r.cur_mut().unwrap().replace_action(json!({"name":"tactical","t":0.35,"dur":1,"keys":[]}));
        } else {
            f.r.cur_mut().unwrap().cancel();
        }
        f.update(0.0);
        for (i, q) in before.iter().enumerate() {
            assert!(rotation_error(*q, f.vm.model.graph[f.vm.arms[i].hand].quaternion()) < 1e-14);
            assert!(positions[i].distance_to(f.positions()[i]) < 1e-12);
        }
        assert_eq!(f.action.transition, 0.0);
        f.update(0.035);
    }
}
#[test]
fn retained_native_profile_captures_slot_and_launcher_changes_including_cached_models() {
    use ngc_infantry::{
        humanfig::HumanFigures,
        viewmodel::{ViewLibrary, Viewmodel},
    };
    let (mut r, _) =
        Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::new();
    let mut random = || 0.5;
    let mut vm = Viewmodel::new(&mut library, &mut figures, &mut random);
    vm.action.profile = ActionProfile::NativeHandTransitions;
    vm.update(0.2, &r, &[], &mut library, &mut figures, &mut random);
    r.slots.push(r.slots[0].clone());
    let mut transitions = 0;
    for (slot, gl) in [(1, false), (3, false), (0, false), (0, true), (0, false), (4, false)] {
        let q = std::array::from_fn::<_, 2, _>(|i| vm.model.graph[vm.arms[i].hand].quaternion());
        r.state["slot"] = json!(slot);
        r.state["glMode"] = json!(gl);
        vm.update(0.0, &r, &[], &mut library, &mut figures, &mut random);
        assert_eq!(vm.action.transition, 0.0, "slot{slot}/gl{gl}");
        assert_eq!(vm.action.profile, ActionProfile::NativeHandTransitions);
        for (i, q) in q.iter().enumerate() {
            assert!(rotation_error(*q, vm.model.graph[vm.arms[i].hand].quaternion()) < 1e-14);
        }
        for _ in 0..20 {
            vm.update(1.0 / 150.0, &r, &[], &mut library, &mut figures, &mut random);
        }
        assert_eq!(vm.action.transition, 1.0);
        transitions += 1;
    }
    println!(
        "retained native profile: {transitions} real slot/GL changes retain current hand orientation and settle; cached model reuse included"
    );
}

#[test]
fn native_rotation_replaces_the_source_end_snap_with_measured_motion_at_60_150_360_fps() {
    for fps in [60, 150, 360] {
        let mut peaks = [0.0f64; 2];
        for (index, profile) in [ActionProfile::Source, ActionProfile::NativeHandTransitions].into_iter().enumerate() {
            let mut f = Fixture::new(0, false);
            f.action.profile = profile;
            f.update(0.2);
            f.r.cur_mut().unwrap().replace_action(json!({"name":"tactical","t":0.35,"dur":1,"keys":[]}));
            let mut last = std::array::from_fn::<_, 2, _>(|i| f.vm.model.graph[f.vm.arms[i].hand].quaternion());
            for _ in 0..fps / 3 {
                f.update(1.0 / fps as f64);
                for (i, previous) in last.iter_mut().enumerate() {
                    let q = f.vm.model.graph[f.vm.arms[i].hand].quaternion();
                    let angle = 2.0 * (1.0 - rotation_error(*previous, q)).clamp(0.0, 1.0).acos();
                    peaks[index] = peaks[index].max(angle);
                    *previous = q;
                }
            }
        }
        assert!(peaks[1] < peaks[0] * 0.6, "{fps}fps source/native maximum radians {peaks:?}");
        println!("hand rotation {fps}fps source/native max radians per frame {}/{}", peaks[0], peaks[1]);
    }
}
