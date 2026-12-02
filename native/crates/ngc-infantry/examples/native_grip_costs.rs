//! Warm pose call costs; profile/mesh preparation is timed separately at startup, before display.
use ngc_infantry::{
    humanfig::HumanFigures,
    soldiermodel::{self as s, PoseProfile},
};
use serde_json::json;
use std::{hint::black_box, time::Instant};
fn sample(name: &str, mut f: impl FnMut()) {
    for _ in 0..256 {
        f();
    }
    let mut times = Vec::with_capacity(4096);
    for _ in 0..4096 {
        let at = Instant::now();
        f();
        times.push(at.elapsed().as_secs_f64() * 1e6);
    }
    println!(
        "{name}: samples=4096 min_us={:.6} mean_us={:.6} worst_us={:.6}",
        times.iter().copied().fold(f64::INFINITY, f64::min),
        times.iter().sum::<f64>() / 4096.0,
        times.iter().copied().fold(0.0, f64::max)
    );
}
fn main() {
    if cfg!(debug_assertions) {
        panic!("measure with --release");
    }
    let mut figures = HumanFigures::new();
    for profile in [PoseProfile::Source, PoseProfile::NativeStandingM16] {
        let mut sk = s::build_marine(&json!({"seed":1,"detail":"high","weapon":"M16A1"}), &mut figures);
        let at = Instant::now();
        s::pose_skeleton_with_profile(&mut sk, &s::make_pose(&json!({})), 0.0, None, &mut figures, profile);
        println!(
            "{profile:?} first dt0 pose/profile prep us={:.6} (single startup sample, shared body cache warm from construction)",
            at.elapsed().as_secs_f64() * 1e6
        );
        for ads in [0.0, 1.0] {
            let pose = s::make_pose(&json!({"ads":ads}));
            sample(&format!("pose/{profile:?}/high-M16/ads{ads}/no-ground"), || {
                s::pose_skeleton_with_profile(&mut sk, black_box(&pose), 1.0 / 60.0, None, &mut figures, profile);
                black_box(&sk.state);
            });
        }
    }
}
