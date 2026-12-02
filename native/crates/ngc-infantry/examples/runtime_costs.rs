//! Engine-free host costs on deterministic live fixtures; run with cargo run --release -j6 -p ngc-infantry --example runtime_costs.
#[path = "../tests/common/mod.rs"]
mod common;
#[path = "../tests/common/richmarine.rs"]
mod rich_state;
use ngc_core::rng::Mulberry32;
use ngc_golden::Golden;
use ngc_infantry::{
    fieldcare::{CareBattle, CareHost, CareId, CareRich, CareSquad, CareUnit, CareWorld, FieldCare},
    foot::{
        Camera, DefaultFootSlots, FootActor, FootCraft, FootServices, FootWorld, MarineCamera, MarineInput,
        MarineInputHost, MarineInputView,
    },
    footsim::{Walker, WalkerWorld},
    inventory::Inventory,
    marine::Marine,
    marineai::{CoverId, CoverScore, MarineAi, World},
    marinesim::{MarineSim, MarineWorld},
    richmarine::RichMarine,
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
use std::{cell::RefCell, hint::black_box, rc::Rc, time::Instant};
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

#[derive(Debug)]
struct Flat;
impl World for Flat {
    fn height(&mut self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn los(&mut self, _: [f64; 3], _: [f64; 3]) -> bool {
        true
    }
    fn is_water(&mut self, _: f64, _: f64) -> bool {
        false
    }
    fn cover_points(&mut self, _: f64, _: f64, _: f64) -> Vec<CoverId> {
        vec![]
    }
    fn cover_score(&mut self, _: CoverId, _: [f64; 3], _: f64, _: f64) -> CoverScore {
        unreachable!("no cover fixtures")
    }
    fn cover_point(&self, _: CoverId) -> &Value {
        unreachable!("no cover fixtures")
    }
    fn cover_point_mut(&mut self, _: CoverId) -> &mut Value {
        unreachable!("no cover fixtures")
    }
    fn raycast(&mut self, _: [f64; 3], _: [f64; 3]) -> Option<f64> {
        None
    }
    fn steer(&mut self, _: f64, _: f64, dx: f64, dz: f64, _: f64, _: f64, _: f64) -> [f64; 2] {
        [dx, dz]
    }
}
impl FootWorld for Flat {
    fn clear_view(&mut self, _: ngc_core::three::Vector3, _: &mut ngc_core::three::Vector3) {}
    fn nearest_door(&mut self, _: f64, _: f64, _: f64, _: f64) -> Option<Value> {
        None
    }
}
struct WalkingKeys;
impl MarineInputHost for WalkingKeys {
    fn control(&mut self, _: &str, _: Value, _: &mut Value, _: &mut Value) -> Value {
        Value::Null
    }
}
impl FootServices for WalkingKeys {
    fn key_down(&mut self, codes: &[&str]) -> bool {
        codes.contains(&"KeyW")
    }
    fn effect(&mut self, _: &str, _: Value) -> Value {
        Value::Null
    }
    fn say(&mut self, _: &str, _: f64) {}
    fn on_death(&mut self, _: &str) {
        unreachable!("healthy walking fixture")
    }
}
impl MarineWorld for Flat {}
impl WalkerWorld for Flat {
    fn floor(&mut self, _: f64, _: f64, _: f64, _: f64, _: Option<f64>) -> f64 {
        0.0
    }
    fn sample(&mut self, _: f64, _: f64, out: &mut Value) {
        *out = json!({"h":0,"surface":"road","water":0,"ny":1});
    }
    fn collide(&mut self, _: &mut Value) -> f64 {
        0.0
    }
    fn ladder_at(&mut self, _: f64, _: f64, _: f64, _: f64) -> Option<Value> {
        None
    }
    fn carry(&mut self, o: &mut Value) {
        o["carried"] = Value::Null;
        o["plat"] = Value::Null;
        o["loc"] = Value::Null;
    }
    fn settle(&mut self, o: &mut Value, _: bool) {
        o["plat"] = Value::Null;
        o["loc"] = Value::Null;
    }
    fn surface_speed(&self, _: &str) -> Option<f64> {
        Some(1.0)
    }
}
impl CareWorld for Flat {
    fn height(&mut self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn los(&mut self, _: [f64; 3], _: [f64; 3]) -> bool {
        true
    }
    fn is_water(&mut self, _: f64, _: f64) -> bool {
        false
    }
    fn cover_points(&mut self, _: f64, _: f64, _: f64) -> Vec<Value> {
        vec![]
    }
    fn cover_score(&mut self, _: &Value, _: [f64; 3], _: f64, _: f64) -> Value {
        unreachable!("no cover fixtures")
    }
}
struct HealthyHost;
impl<R: CareRich> CareHost<R> for HealthyHost {
    fn kill(&mut self, _: CareId, _: &str, _: &mut [CareUnit<R>]) {
        unreachable!("healthy fixture")
    }
    fn rtd(&mut self, _: CareId, _: f64, _: &mut [CareUnit<R>]) -> bool {
        unreachable!("healthy fixture")
    }
    fn drag(&mut self, _: CareId, _: f64, _: f64, _: f64, _: &mut [CareUnit<R>]) {
        unreachable!("healthy fixture")
    }
    fn carry(&mut self, _: CareId, _: Option<CareId>, _: Option<CareId>, _: &mut [CareUnit<R>]) {
        unreachable!("healthy fixture")
    }
    fn ev(&mut self, _: &'static str, _: Value) {
        unreachable!("healthy fixture")
    }
    fn kit_of(&mut self, _: CareId, _: &mut [CareUnit<R>], _: &mut Inventory) -> Option<usize> {
        unreachable!("healthy fixture")
    }
    fn patients(&mut self, _: &CareBattle, _: &mut Vec<CareUnit<R>>) -> Vec<CareId> {
        vec![]
    }
}
/// Restore/clone outside each measured interval, so wounded/treatment/firing do not decay into another scenario.
fn fixed_rich_costs() {
    let mut results = Vec::new();
    for c in Golden::load("infantry/rich-costs.reference.json").cases() {
        let step = &c["steps"][0];
        let prototype = rich_state::restore(&c["input"], &step["state"]);
        let cmd = &step["input"];
        let mut samples = Vec::with_capacity(4096);
        for i in 0..(256 + 4096) {
            let (mut rm, mut inv, mut alloc) = prototype.clone();
            let at = Instant::now();
            let last = black_box(rm.step(
                cmd["dt"].as_f64().unwrap(),
                &cmd["ai"],
                &|_, _| 0.0,
                [cmd["steer"][0].as_f64().unwrap(), cmd["steer"][1].as_f64().unwrap()],
                &cmd["want"],
                &mut inv,
                &mut alloc,
            ));
            let us = at.elapsed().as_secs_f64() * 1e6;
            if i >= 256 {
                samples.push(us);
            }
            if i == 0 {
                rm.bridge.refresh(&mut rm.rifleman, &mut inv);
                let state = rich_state::snapshot(&rm, &inv, &alloc, &last);
                let mut proof = ngc_golden::Acc::new("timed fixture source result", ngc_golden::Tol::DEFAULT);
                proof.json(&state, &step["next"], c["name"].as_str().unwrap());
                assert!(proof.report());
                results.push(json!({"name":c["name"],"state":state}));
            }
        }
        let min = samples.iter().copied().fold(f64::INFINITY, f64::min);
        let max = samples.iter().copied().fold(0.0, f64::max);
        let mean = samples.iter().sum::<f64>() / samples.len() as f64;
        println!(
            "RichMarine::step/fixed-source/{}/1-30s: samples=4096 min_us={min:.6} mean_us={mean:.6} worst_us={max:.6}",
            c["name"].as_str().unwrap()
        );
    }
    if let Ok(path) = std::env::var("NGC_RICH_COST_OUTPUT") {
        std::fs::write(path, serde_json::to_vec(&results).unwrap()).unwrap();
    }
}

fn main() {
    if cfg!(debug_assertions) {
        eprintln!("measure with --release");
        std::process::exit(1);
    }
    fixed_rich_costs();
    let mut walker = Walker::default();
    let walking = json!({"mz":1,"walk":true});
    sample("Walker::step/walking/road/flat/1-60s", || {
        black_box(walker.step(1.0 / 60.0, &walking, &mut Flat));
    });
    let mut foot = FootCraft::default();
    let mut foot_slots = DefaultFootSlots::default();
    foot.spawn_at(&[json!({"x":0,"y":0,"z":0})], false, true, &mut FootActor::Slots(&mut foot_slots), &mut Flat);
    sample("FootCraft::update/default-slots/keyboard-walk/flat/1-60s", || {
        foot.update(1.0 / 60.0, &mut json!({}), &mut FootActor::Slots(&mut foot_slots), &mut Flat, &mut WalkingKeys);
        black_box(&foot);
    });
    let mut inv = Inventory::default();
    let mut alloc = ItemAllocator::default();
    let mut marine_sim = MarineSim::new(&json!({"seed":1980}), &mut inv, None, &mut alloc);
    marine_sim.place(0.0, 0.0, 0.0, 0.0, "stand");
    let mut ms_input = json!({"move":[0,1],"look":[0,0],"walk":true,"actions":[]});
    let mut real_input = MarineInput::default();
    let mut frame_input = json!({});
    let input_view = MarineInputView::from_rifleman(&marine_sim.rifleman, false);
    sample("MarineInput::prepare_frame/keyboard-walk/no-UI/no-burden/1-60s", || {
        black_box(real_input.prepare_frame(
            1.0 / 60.0,
            &mut frame_input,
            input_view,
            &marine_sim.walker,
            &mut marine_sim.medical,
            false,
            &mut WalkingKeys,
        ));
    });
    sample("MarineSim::step/healthy/rifleman/walking/flat/1-60s", || {
        black_box(marine_sim.step(1.0 / 60.0, &mut ms_input, &mut Flat, &mut inv, &mut alloc));
    });
    let mut real_camera = MarineCamera::default();
    let mut view_camera = Camera::default();
    sample("MarineCamera::step/first/walking-body/1-60s", || {
        real_camera.step(
            &mut view_camera,
            1.0 / 60.0,
            &marine_sim.rifleman.soldier,
            &marine_sim.walker,
            "first",
            false,
            &mut Flat,
        );
        black_box(&view_camera);
    });
    let body = Marine::new(&json!({"role":"rifleman"}), Some(&|_, _| 0.0));
    let unit = json!({"id":1,"seed":1980,"role":"rifleman","body":body.state});
    let mut rich = RichMarine::new(&unit, &mut inv, None, &mut alloc);
    rich.place(0.0, 0.0, 0.0, &unit["body"], &|_, _| 0.0);
    let intent = json!({});
    let want = json!({});
    sample("RichMarine::step/healthy/rifleman/stand/flat", || {
        black_box(rich.step(1.0 / 60.0, &intent, &|_, _| 0.0, [0.0, 0.0], &want, &mut inv, &mut alloc));
    });
    sample("RichMarine::pose_source/owned-Clone-Send/standing-rifleman", || {
        black_box(rich.pose_source());
    });

    let hit_body = Marine::new(&json!({"role":"tl"}), Some(&|_, _| 0.0));
    sample("Marine::hit_volume/from-JSON-body/owned-Copy-Send", || {
        black_box(black_box(&hit_body).hit_volume());
    });
    sample("HitVolume::new/from-typed-MarBody-fields", || {
        let (pos, yaw, from, to, t, able) = black_box(([0.0, 0.0, 0.0], 0.0, "stand", "stand", 1.0, true));
        black_box(ngc_infantry::marine::HitVolume::new(pos, yaw, from, to, t, able));
    });
    println!(
        "HitVolume: {} bytes, Copy+Clone+Send, no heap allocation",
        std::mem::size_of::<ngc_infantry::marine::HitVolume>()
    );
    let volume = hit_body.hit_volume();
    sample("HitVolume::hit/standing/entry+point+part", || {
        black_box(black_box(&volume).hit(black_box([0., 1., -3.]), [0., 1., 3.], 0.02));
    });
    let prone = ngc_infantry::marine::HitVolume::new([0., 0., 0.], 0.8, "prone", "prone", 1.0, false);
    sample("HitVolume::hit/prone/entry+point+part", || {
        black_box(black_box(&prone).hit(black_box([0., 0.22, -3.]), [0., 0.22, 3.], 0.02));
    });
    let golden = Golden::load("infantry/marineai.reference.json");
    let snapshot = golden
        .cases()
        .find_map(|case| {
            case["steps"]
                .as_array()
                .and_then(|steps| steps.first())
                .map(|s| &s["state"])
                .filter(|s| s["ai"]["squads"].as_array().is_some_and(|q| !q.is_empty()))
        })
        .unwrap();
    let mut ai = MarineAi::new(1980);
    ai.load_snapshot(snapshot["ai"].clone(), snapshot["rng"].as_u64().unwrap() as u32);
    let members = ai.squad(0)["members"].as_array().unwrap().len();
    println!("MarineAi fixture: {members} squad members, no target/cover fixtures, force one think per call");
    sample("MarineAi::update/13-members/forced-think/no-targets", || {
        ai.squad_mut(0)["thinkT"] = json!(0);
        ai.update(1.0 / 60.0, &[], &mut Flat);
        black_box(ai.squad(0));
    });
    let mut units = vec![];
    for id in 0..9 {
        let role = if id == 8 { "doc" } else { "rifleman" };
        let body = Marine::new(&json!({"role":role}), Some(&|_, _| 0.0));
        let state = json!({"id":id,"seed":id+1,"role":role,"alive":true,"able":true,"x":id as f64,"y":0,"z":0,"yaw":0,"body":body.state});
        let rich = RichMarine::new(&state, &mut inv, None, &mut alloc);
        units.push(CareUnit { state, rich: Some(rich), medical: None, inventory_root: None });
    }
    let mut battle = CareBattle {
        state: json!({"I":{"pad":{"x":0,"z":0}}}),
        squads: vec![CareSquad {
            state: json!({"id":"timing","state":"hold","stateT":0,"quietT":0,"threat":null}),
            members: (0..9).collect(),
            jobs: vec![],
            care: None,
            jobs_set: false,
            care_set: false,
        }],
    };
    let mut care = FieldCare::new();
    let mut rng = Mulberry32::new(1980);
    sample("FieldCare::step/9-healthy-members/no-casualty", || {
        care.step(&mut battle, 1.0 / 60.0, &mut units, &mut inv, &mut rng, &mut Flat, &mut HealthyHost);
        black_box(&battle);
    });
    // The old host copied each actual model in and back out. Measure those real copies separately
    // from state/AI bridge work, then the same core step on shared handles. No renderer cost claim.
    for id in 9..14 {
        let body = Marine::new(&json!({"role":"rifleman"}), Some(&|_, _| 0.0));
        let state = json!({"id":id,"seed":id+1,"role":"rifleman","alive":true,"able":true,"x":id as f64,"y":0,"z":0,"yaw":0,"body":body.state});
        let rich = RichMarine::new(&state, &mut inv, None, &mut alloc);
        units.push(CareUnit { state, rich: Some(rich), medical: None, inventory_root: None });
        battle.squads[0].members.push(id);
    }
    let cores: Vec<_> = units.iter().map(|u| Rc::new(RefCell::new(u.rich.as_ref().unwrap().clone()))).collect();
    sample("CareAdapter/14-healthy/owned-model-copy-in+step+copy-out", || {
        for (u, core) in units.iter_mut().zip(&cores) {
            u.rich = Some(core.borrow().clone());
        }
        care.step(&mut battle, 1.0 / 60.0, &mut units, &mut inv, &mut rng, &mut Flat, &mut HealthyHost);
        for (u, core) in units.iter().zip(&cores) {
            *core.borrow_mut() = u.rich.as_ref().unwrap().clone();
        }
        black_box(&battle);
    });
    let mut shared: Vec<CareUnit<Rc<RefCell<RichMarine>>>> = units
        .into_iter()
        .zip(cores)
        .map(|(u, r)| CareUnit { state: u.state, rich: Some(r), medical: u.medical, inventory_root: u.inventory_root })
        .collect();
    sample("CareAdapter/14-healthy/shared-model-step/no-rich-copies", || {
        care.step(&mut battle, 1.0 / 60.0, &mut shared, &mut inv, &mut rng, &mut Flat, &mut HealthyHost);
        black_box(&battle);
    });
}
