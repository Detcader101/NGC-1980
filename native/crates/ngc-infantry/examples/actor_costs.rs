//! Actor construction / first profile preparation / warm pose costs. No importer, renderer or world terrain.
use ngc_infantry::{
    humanfig::HumanFigures,
    soldiermodel::{self as s, PoseProfile},
};
use serde_json::{Value, json};
use std::{hint::black_box, time::Instant};
fn stats(values: &[f64]) -> Value {
    json!({"samples":values.len(),"min_us":values.iter().copied().fold(f64::INFINITY,f64::min),"mean_us":values.iter().sum::<f64>()/values.len() as f64,"worst_us":values.iter().copied().fold(0.0,f64::max)})
}
fn main() {
    if cfg!(debug_assertions) {
        panic!("measure with --release");
    }
    let mut cold = vec![];
    let mut warm = vec![];
    let mut poses = vec![];
    for detail in ["high", "low"] {
        for profile in [PoseProfile::Source, PoseProfile::NativeStandingM16] {
            let mut figures = HumanFigures::default();
            let p = s::make_pose(&json!({}));
            for seed in [1, 2, 4] {
                let options = json!({"detail":detail,"seed":seed,"weapon":"M16A1"});
                let at = Instant::now();
                let mut sk = s::build_marine(black_box(&options), &mut figures);
                let build = at.elapsed().as_secs_f64() * 1e6;
                let at = Instant::now();
                s::pose_skeleton_with_profile(&mut sk, black_box(&p), 0.0, None, &mut figures, profile);
                let prepare = at.elapsed().as_secs_f64() * 1e6;
                black_box(&sk);
                cold.push(json!({"detail":detail,"profile":format!("{profile:?}"),"seed":seed,"build_us":build,"first_pose_dt0_us":prepare}));
            }
            let mut builds = vec![];
            let mut prepares = vec![];
            for i in 0..72 {
                let options = json!({"detail":detail,"seed":([1,2,4][i%3]),"weapon":"M16A1"});
                let at = Instant::now();
                let mut sk = s::build_marine(black_box(&options), &mut figures);
                let build = at.elapsed().as_secs_f64() * 1e6;
                let at = Instant::now();
                s::pose_skeleton_with_profile(&mut sk, black_box(&p), 0.0, None, &mut figures, profile);
                let prepare = at.elapsed().as_secs_f64() * 1e6;
                black_box(&sk);
                if i >= 8 {
                    builds.push(build);
                    prepares.push(prepare);
                }
                // Drop/deallocation is outside both measured spans; this is actual construction and pose work.
            }
            warm.push(json!({"detail":detail,"profile":format!("{profile:?}"),"build":stats(&builds),"first_pose_dt0":stats(&prepares)}));
            let mut sk = s::build_marine(&json!({"detail":detail,"seed":1,"weapon":"M16A1"}), &mut figures);
            for scenario in ["idle_no_height", "aim_no_height", "walk_flat_height"] {
                let mut p = s::make_pose(&match scenario {
                    "aim_no_height" => json!({"ads":1}),
                    "walk_flat_height" => json!({"speed":1.52,"gait":"walk","moveF":1}),
                    _ => json!({}),
                });
                s::pose_skeleton_with_profile(&mut sk, &p, 0.0, None, &mut figures, profile);
                let mut samples = vec![];
                let mut callbacks = 0;
                for i in 0..4352 {
                    p["gaitPhase"] = json!(i as f64 / 150.0 * 6.0);
                    let mut height = |_: f64, _: f64| {
                        callbacks += 1;
                        0.0
                    };
                    let at = Instant::now();
                    s::pose_skeleton_with_profile(
                        &mut sk,
                        black_box(&p),
                        1.0 / 150.0,
                        if scenario == "walk_flat_height" { Some(&mut height) } else { None },
                        &mut figures,
                        profile,
                    );
                    black_box(&sk.state);
                    let us = at.elapsed().as_secs_f64() * 1e6;
                    if i >= 256 {
                        samples.push(us);
                    }
                }
                poses.push(json!({"detail":detail,"profile":format!("{profile:?}"),"scenario":scenario,"pose":stats(&samples),"height_callback_calls_including_256_warmups":callbacks}));
            }
        }
    }
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"CPU crate spans only. Cold rows are one observation per seed in a fresh HumanFigures library for each detail/profile; process-wide immutable caches may already be initialized. Native first dt0 preparation is separate from build. Warm construction:8warmups then64samples over already-prepared seed1/2/4. Warm pose:256warmups then4096samples at150fps. make_pose/input assembly, drop/deallocation, importer/renderer and actual world terrain are excluded; flat-height callback work/calls included only in that scenario. Shared PC, no frame-time/importer attribution without host measurement.","cold_library_observations":cold,"warm_library":warm,"warm_poses":poses})).unwrap());
}
