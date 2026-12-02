//! Actual warm action pass at a captured transition; setup and rewind are outside each timed call.
use ngc_infantry::{
    rifleman::Rifleman,
    viewmodel::{ActionProfile, ActionState, HandSurfaces, InitialView, PlacementState},
    weapons::ItemAllocator,
};
use serde_json::json;
use std::{hint::black_box, time::Instant};
fn main() {
    if cfg!(debug_assertions) {
        panic!("measure with --release");
    }
    for profile in [ActionProfile::Source, ActionProfile::NativeHandTransitions] {
        let (mut r, _) =
            Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
        let mut surfaces = HandSurfaces::new();
        let mut vm = InitialView::new(&r, &mut surfaces);
        let mut motion = PlacementState::default();
        let p = motion.step(0.2, &r, "rifle", &vm.weapon.sight, &[]);
        let mut a = ActionState::with_profile(profile);
        a.step(0.2, &r, &p, &motion, &mut vm.model, &mut vm.weapon, &vm.arms, &mut vm.hands, &mut surfaces);
        a.from_pos = std::array::from_fn(|i| vm.model.graph[vm.arms[i].hand].position);
        a.from_q = std::array::from_fn(|i| vm.model.graph[vm.arms[i].hand].quaternion());
        r.cur_mut().unwrap().replace_action(json!({"name":"tactical","t":0.35,"dur":1,"keys":[]}));
        a.last_action = Some(r.cur().unwrap().action_identity.clone());
        let mut times = Vec::with_capacity(4096);
        for i in 0..4352 {
            a.transition = 0.04;
            let at = Instant::now();
            a.step(
                1.0 / 150.0,
                black_box(&r),
                black_box(&p),
                &motion,
                &mut vm.model,
                &mut vm.weapon,
                &vm.arms,
                &mut vm.hands,
                &mut surfaces,
            );
            black_box(&a.state);
            let us = at.elapsed().as_secs_f64() * 1e6;
            if i >= 256 {
                times.push(us);
            }
        }
        println!(
            "action/{profile:?}/captured-tactical-rotation-transition: samples=4096 min_us={:.6} mean_us={:.6} worst_us={:.6}",
            times.iter().copied().fold(f64::INFINITY, f64::min),
            times.iter().sum::<f64>() / 4096.0,
            times.iter().copied().fold(0.0, f64::max)
        );
    }
}
