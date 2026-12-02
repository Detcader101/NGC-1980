//! Repeatable engine-free call costs. Run: cargo run --release -j 6 -p ngc-infantry --example presentation_costs
use ngc_infantry::{
    figures::FigureLibrary,
    humanfig::HumanFigures,
    rifleman::Rifleman,
    soldiermodel,
    viewmodel::{
        ActionState, EventQueue, HandSurfaces, InitialView, PlacementState, ViewLibrary, Viewmodel, action_sample,
    },
    weaponmodels,
    weapons::ItemAllocator,
};
use serde_json::json;
use std::{hint::black_box, sync::Arc, time::Instant};
fn sample(name: &str, mut call: impl FnMut()) {
    for _ in 0..256 {
        call();
    }
    let mut samples = Vec::with_capacity(4096);
    for _ in 0..4096 {
        let t = Instant::now();
        call();
        samples.push(t.elapsed().as_secs_f64() * 1e6);
    }
    let min = samples.iter().copied().fold(f64::INFINITY, f64::min);
    let max = samples.iter().copied().fold(0.0, f64::max);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    println!("{name}: samples={} min_us={min:.6} mean_us={mean:.6} worst_us={max:.6}", samples.len());
}
fn main() {
    if cfg!(debug_assertions) {
        eprintln!("measure with --release");
        std::process::exit(1);
    }
    let (mut r, _) =
        Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
    let weapon = weaponmodels::build_weapon_model("M16A1/M203", &json!({"detail":"high"}));
    let mut motion = PlacementState::default();
    r.soldier.state["gait"] = json!("walk");
    r.soldier.state["speed"] = json!(1.52);
    sample("PlacementState::step/rifle/walk/no-events", || {
        r.soldier.state["gaitPhase"] = json!(motion.t * 6.0);
        black_box(motion.step(1.0 / 60.0, black_box(&r), "rifle", &weapon.parts.sight, &[]));
    });
    let mut q = EventQueue::default();
    sample("EventQueue/new-shot-enqueue-and-take", || {
        let e = Arc::new(json!({"e":"wpn","weapon":"M16A1","ev":{"e":"shot"}}));
        q.enqueue(&[e]);
        black_box(q.take());
    });
    let mut phase = 0.0;
    sample("action_sample/M16A1/tactical/L", || {
        phase = (phase + 0.001) % 1.0;
        black_box(action_sample("M16A1", "tactical", "L", phase, json!("fore")));
    });
    let mut surfaces = HandSurfaces::new();
    let mut view = InitialView::new(&r, &mut surfaces);
    let placement = motion.step(0.0, &r, "rifle", &weapon.parts.sight, &[]);
    let mut action = ActionState::default();
    r.cur_mut().unwrap().replace_action(json!({"name":"tactical","t":0,"dur":1,"keys":[]}));
    sample("ActionState::step/M16A1/tactical/warm", || {
        phase = (phase + 0.001) % 1.0;
        r.cur_mut().unwrap().state["act"]["t"] = json!(phase);
        action.step(
            1.0 / 60.0,
            &r,
            &placement,
            &motion,
            &mut view.model,
            &mut view.weapon,
            &view.arms,
            &mut view.hands,
            &mut surfaces,
        );
        black_box(&action.state);
    });
    let mut figures = HumanFigures::new();
    let mut library = ViewLibrary::default();
    let mut effects_rng = ngc_core::rng::Mulberry32::new(19801110);
    let mut retained = Viewmodel::new(&mut library, &mut figures, &mut || effects_rng.next_f64());
    r.cur_mut().unwrap().replace_action(serde_json::Value::Null);
    sample("Viewmodel::update/M16A1/walk/warm/no-events", || {
        retained.update(1.0 / 60.0, &r, &[], &mut library, &mut figures, &mut || effects_rng.next_f64());
        black_box(&retained.action.state);
    });

    let mut sk = soldiermodel::build_marine(&json!({"seed":1,"detail":"high","weapon":"M16A1"}), &mut figures);
    let pose = soldiermodel::make_pose(&json!({}));
    let mut ground = |_: f64, _: f64| 0.0;
    sample("pose_skeleton/M16A1/high/stand/flat-ground", || {
        soldiermodel::pose_skeleton(black_box(&mut sk), &pose, 1.0 / 60.0, Some(&mut ground), &mut figures);
        black_box(&sk.state);
    });
    let mut low =
        soldiermodel::build_marine(&json!({"seed":2,"detail":"low","weapon":"M16A1","camo":"erdl"}), &mut figures);
    let mut war_pose = soldiermodel::make_pose(&json!({"speed":1.4,"gait":"walk","moveF":1.4}));
    sample("pose_skeleton/groundwar/M16A1/low/walk/no-height-callback", || {
        phase += 1.0 / 60.0 * 9.5;
        war_pose["gaitPhase"] = json!(phase);
        soldiermodel::pose_skeleton(&mut low, &war_pose, 1.0 / 60.0, None, &mut figures);
        black_box(&low.state);
    });
    let mut lite = FigureLibrary::default().build_marine(1, 1.0, &mut figures);
    sample("Figure::pose_lite/groundwar/walk/6-meshes", || {
        phase += 1.0 / 60.0 * 9.5;
        lite.pose_lite("walk", phase);
        black_box(&lite.model.graph);
    });
    sample("Model::update_matrix_world/groundwar/lite/6-meshes", || {
        lite.model.update_matrix_world();
        black_box(&lite.model.graph);
    });
}
