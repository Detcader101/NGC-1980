//! Engine-free crowd build/pose costs. Prepare native equipment before importer/display.
use ngc_infantry::{
    figures::{EquipmentProfile, FigureLibrary, GroundProfile},
    humanfig::HumanFigures,
};
use serde_json::{Value, json};
use std::{hint::black_box, time::Instant};
fn stats(v: &[f64]) -> Value {
    json!({"samples":v.len(),"min_us":v.iter().copied().fold(f64::INFINITY,f64::min),"mean_us":v.iter().sum::<f64>()/v.len()as f64,"worst_us":v.iter().copied().fold(0.0,f64::max)})
}
fn main() {
    if cfg!(debug_assertions) {
        panic!("run --release");
    }
    let mut rows = vec![];
    for profile in [EquipmentProfile::Source, EquipmentProfile::NativeFixedM16] {
        let mut lib = FigureLibrary::default();
        let mut human = HumanFigures::default();
        let at = Instant::now();
        let mut f = lib.build_marine_with_equipment(0, 1.0, &mut human, profile).unwrap();
        let cold = at.elapsed().as_secs_f64() * 1e6;
        let mut build = vec![];
        for i in 0..72 {
            let at = Instant::now();
            let actor = lib.build_marine_with_equipment(0, 1.0, &mut human, profile).unwrap();
            let us = at.elapsed().as_secs_f64() * 1e6;
            black_box(&actor);
            if i >= 8 {
                build.push(us);
            }
        }
        let meshes = f.model.scene.meshes.len();
        let vertices = f.model.scene.meshes.values().map(|m| m.geometry.position().count()).sum::<usize>();
        for state in ["stand", "walk", "kneel", "prone"] {
            let mut samples = vec![];
            for i in 0..4352 {
                let phase = i as f64 / 150.0 * 6.0;
                let at = Instant::now();
                f.pose_lite(black_box(state), black_box(phase));
                black_box(&f);
                let us = at.elapsed().as_secs_f64() * 1e6;
                if i >= 256 {
                    samples.push(us);
                }
            }
            rows.push(json!({"profile":format!("{profile:?}"),"state":state,"cold_build_observation_us":cold,"cached_build":stats(&build),"pose_lite":stats(&samples),"meshes":meshes,"vertices":vertices}));
        }
        if profile == EquipmentProfile::NativeFixedM16 {
            let at = Instant::now();
            lib.prepare_ground_contacts(&mut f, &mut human).unwrap();
            let prepare = at.elapsed().as_secs_f64() * 1e6;
            for state in ["kneel", "prone"] {
                let mut samples = vec![];
                for i in 0..4352 {
                    let at = Instant::now();
                    f.pose_lite_with_ground_profile(
                        black_box(state),
                        black_box(i as f64 / 150.0),
                        GroundProfile::NativeGroundContact,
                    )
                    .unwrap();
                    black_box(&f);
                    let us = at.elapsed().as_secs_f64() * 1e6;
                    if i >= 256 {
                        samples.push(us);
                    }
                }
                rows.push(json!({"profile":"NativeFixedM16+NativeGroundContact","state":state,"one_actor_ground_prepare_us":prepare,"pose_lite_with_ground_profile":stats(&samples)}));
            }
        }
    }
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"CPU crate only;64cached-build samples after8warmups,4096pose calls after256warmups at150fps. Actual construction, drop excluded. One cold observation, process-wide immutable caches may be warm. Cached builds reuse same scale/variant; cache retains at most16 distinct bakes. No matrices/importer/renderer/worldterrain. Source and native retain exact source lite pose rules; ground correction is a separate profile.","rows":rows})).unwrap());
}
