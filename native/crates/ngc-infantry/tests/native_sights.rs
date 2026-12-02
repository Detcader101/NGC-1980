mod native_sights_support;
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use ngc_infantry::{
    humanfig::HumanFigures,
    rifleman::Rifleman,
    viewmodel::{ActionProfile, SightProfile, ViewLibrary, Viewmodel},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
use std::sync::Arc;

fn rifleman(slot: usize, gl: bool) -> Rifleman {
    let (mut r, _) =
        Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
    r.state["slot"] = json!(slot);
    r.state["glMode"] = json!(gl);
    if slot == 2 {
        r.slots[slot].state["law"] = json!("armed");
    }
    r
}
fn gameplay(r: &Rifleman) -> Value {
    json!({"rifleman":r.snapshot(),"soldier":r.soldier.state,"slots":r.slots.iter().map(|w|json!({"state":w.state,"gl":w.gl.as_ref().map(|g|&g.state)})).collect::<Vec<_>>()})
}

#[test]
fn actual_aperture_and_blade_align_at_nominal_eye_relief_in_each_ready_weapon_and_aim_frame() {
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::default();
    let mut vm = Viewmodel::new(&mut library, &mut figures, &mut || 0.5);
    assert_eq!(vm.sight_profile, SightProfile::Source);
    vm.sight_profile = SightProfile::NativeAligned;
    let (mut count, mut worst, mut relief_error) = (0, 0.0f64, 0.0f64);
    for (slot, gl, settings) in [(0, false, 2), (0, true, 15), (1, false, 10), (2, false, 1), (3, false, 1)] {
        let mut r = rifleman(slot, gl);
        for setting in 0..settings {
            r.cur_mut().unwrap().state["sight"] = json!(setting);
            for stance in ["stand", "crouch", "prone"] {
                r.soldier.state["stance"] = json!(stance);
                r.soldier.state["stanceFrom"] = json!(stance);
                r.soldier.state["stanceTo"] = json!(stance);
                for yaw in [-0.3, 0.0, 0.3] {
                    for pitch in [-0.4, 0.0, 0.4] {
                        r.soldier.state["ads"] = json!(1);
                        r.soldier.state["aimYaw"] = json!(yaw);
                        r.soldier.state["aimPitch"] = json!(pitch);
                        r.soldier.state["camYaw"] = json!(0);
                        r.soldier.state["camPitch"] = json!(0);
                        let before = gameplay(&r);
                        vm.reset_motion();
                        vm.update(0.0, &r, &[], &mut library, &mut figures, &mut || 0.5);
                        let points = native_sights_support::measure(&mut vm, gl);
                        let aim = Quaternion::from_euler(Euler::new(pitch, yaw, 0.0, Order::YXZ));
                        let ray = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(aim);
                        let er = vm.weapon().unwrap().sight["eyeRelief"].as_f64().unwrap();
                        if gl {
                            // Aligning the sight must retain the M203's existing launch elevation.
                            let group = vm.weapon().unwrap().group;
                            let local = vm.model.graph[group].quaternion();
                            let elevated = Quaternion::from_euler(Euler::new(
                                pitch + r.cur().unwrap().sight_elevation(None),
                                yaw,
                                0.0,
                                Order::YXZ,
                            ));
                            assert!((1.0 - local.dot(elevated).abs()).abs() < 1e-12);
                        }
                        for point in points {
                            let miss = point.cross(ray).length();
                            worst = worst.max(miss);
                            assert!(
                                miss < 2e-7,
                                "slot{slot}/gl{gl}/setting{setting}/{stance}/yaw{yaw}/pitch{pitch}: {miss}"
                            );
                            assert!(point.dot(ray) > 0.005, "behind near plane");
                        }
                        let error = points[0].length() - er;
                        relief_error = relief_error.max(error.abs());
                        assert!(error.abs() < 1e-12, "rear eye relief {error}");
                        assert_eq!(gameplay(&r), before, "presentation mutated gameplay");
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(count, 783);
    println!(
        "{count} actual ready sight poses: worst aperture/blade off-axis {worst:.17}m; worst eye-relief error {relief_error:.17}m"
    );
    vm.reset_motion();
    assert_eq!(vm.sight_profile, SightProfile::NativeAligned);
}

#[test]
fn source_and_native_keep_same_events_rng_mechanical_state_and_gameplay() {
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::default();
    let mut source = Viewmodel::new(&mut library, &mut figures, &mut || 0.5);
    let mut native = Viewmodel::new(&mut library, &mut figures, &mut || 0.5);
    native.sight_profile = SightProfile::NativeAligned;
    // The policy is independent of the already-qualified hand-transition profile.
    source.action.profile = ActionProfile::NativeHandTransitions;
    native.action.profile = ActionProfile::NativeHandTransitions;
    for (slot, gl) in [(0, false), (0, true), (1, false), (2, false), (3, false)] {
        let mut r = rifleman(slot, gl);
        r.soldier.state["ads"] = json!(1);
        let key = r.cur().unwrap().state["key"].clone();
        // Prewarm both actual caches before comparing per-call source random accounting.
        source.update(0.0, &r, &[], &mut library, &mut figures, &mut || 0.5);
        native.update(0.0, &r, &[], &mut library, &mut figures, &mut || 0.5);
        let before = gameplay(&r);
        let shot = Arc::new(json!({"e":"wpn","weapon":key,"ev":{"e":"shot","w":key}}));
        for frame in 0..150 {
            let events = if frame < 2 { vec![shot.clone()] } else { vec![] };
            let (mut a, mut b) = (0, 0);
            source.update(1.0 / 150.0, &r, &events, &mut library, &mut figures, &mut || {
                a += 1;
                0.5
            });
            native.update(1.0 / 150.0, &r, &events, &mut library, &mut figures, &mut || {
                b += 1;
                0.5
            });
            assert_eq!(a, b, "random accounting {slot}/{gl}/frame{frame}");
            assert_eq!(source.motion.shots, native.motion.shots);
            assert_eq!(source.action.state, native.action.state);
            assert_eq!(source.brass.len(), native.brass.len());
            assert_eq!(source.model.graph[source.flash].visible, native.model.graph[native.flash].visible);
            assert_eq!(source.motion.kick[0].position, native.motion.kick[0].position);
            source.rendered();
            native.rendered();
        }
        assert_eq!(gameplay(&r), before);
    }
}

#[test]
fn native_ads_motion_is_continuous_at_60_150_360_fps_for_every_weapon() {
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::default();
    let mut vm = Viewmodel::new(&mut library, &mut figures, &mut || 0.5);
    vm.sight_profile = SightProfile::NativeAligned;
    for fps in [60, 150, 360] {
        let mut worst: f64 = 0.0;
        for (slot, gl) in [(0, false), (0, true), (1, false), (2, false), (3, false)] {
            let mut r = rifleman(slot, gl);
            vm.reset_motion();
            let mut previous = None;
            for frame in 0..=fps * 2 {
                let ads = if frame <= fps { frame as f64 / fps as f64 } else { 2.0 - frame as f64 / fps as f64 };
                r.soldier.state["ads"] = json!(ads);
                vm.update(1.0 / fps as f64, &r, &[], &mut library, &mut figures, &mut || 0.5);
                let p = vm.model.graph[vm.weapon().unwrap().group].position;
                if let Some(previous) = previous {
                    worst = worst.max(p.sub(previous).length());
                }
                previous = Some(p);
            }
        }
        assert!(worst < 0.025, "ADS {fps}fps step {worst}");
        println!("native sight ADS {fps}fps worst weapon step {worst:.12}m");
    }
}
