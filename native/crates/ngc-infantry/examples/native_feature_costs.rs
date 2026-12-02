//! Actual native infantry-rule API spans with a cheap explicit vehicle/world adapter; no host physics/render.
#[path = "../tests/seat_support/mod.rs"]
mod support;
use ngc_infantry::{classes::*, inventory::Inventory, medical::Medical, seats::*};
use serde_json::{Value, json};
use std::{hint::black_box, time::Instant};
use support::{Vehicle, World, query};
fn stats(v: &[f64]) -> Value {
    json!({"samples":v.len(),"min_us":v.iter().copied().fold(f64::INFINITY,f64::min),"mean_us":v.iter().sum::<f64>()/v.len()as f64,"worst_us":v.iter().copied().fold(0.0,f64::max)})
}
fn main() {
    if cfg!(debug_assertions) {
        panic!("run --release");
    }
    let mut rows = vec![];
    let c = SeatController::new(1, SeatProfile::NativeSeatAccess);
    let mut v = Vehicle::default();
    let mut world = World::default();
    let mut out = Vec::with_capacity(3);
    let mut samples = vec![];
    for i in 0..4352 {
        let at = Instant::now();
        c.query_offers(black_box(&v), black_box(query()), &mut world, &mut out);
        black_box(&out);
        let us = at.elapsed().as_secs_f64() * 1e6;
        if i >= 256 {
            samples.push(us);
        }
    }
    assert_eq!(out.len(), 3);
    rows.push(json!({"api":"SeatController::query_offers/3visible seats","cost":stats(&samples)}));
    let mut c = SeatController::new(1, SeatProfile::NativeSeatAccess);
    c.board(&mut v, 1, query(), &mut world).unwrap();
    let mut samples = vec![];
    for i in 0..4352 {
        let at = Instant::now();
        black_box(c.attachment(black_box(&v)).unwrap());
        let us = at.elapsed().as_secs_f64() * 1e6;
        if i >= 256 {
            samples.push(us);
        }
    }
    rows.push(json!({"api":"SeatController::attachment/live seat frame+velocity","cost":stats(&samples)}));
    for class in Class::ALL {
        let mut samples = vec![];
        for i in 0..72 {
            let mut inv = Inventory::default();
            let at = Instant::now();
            let kit = build_kit(ClassProfile::NativeCombinedArms, Side::One, class, &mut inv).unwrap();
            black_box(&kit);
            let us = at.elapsed().as_secs_f64() * 1e6;
            if i >= 8 {
                samples.push(us);
            }
        }
        rows.push(json!({"api":format!("build_kit/{class:?}"),"cost":stats(&samples)}));
    }
    let mut inv = Inventory::default();
    let medic = build_kit(ClassProfile::NativeCombinedArms, Side::One, Class::Medic, &mut inv).unwrap();
    let mut template = Medical::new(&json!({}), 7);
    template.state["ko"] = json!(30);
    template.state["unconscious"] = json!(true);
    let context = CareContext {
        actor_able: true,
        actor_id: 1,
        patient_id: 2,
        patient_side: Side::One,
        distance_m: 1.0,
        patient_root: None,
    };
    let mut samples = vec![];
    for i in 0..4352 {
        let mut patient = template.clone();
        let at = Instant::now();
        black_box(start_revive(SpecialistProfile::NativeSpecialists, &medic, &mut patient, &inv, context).unwrap());
        let us = at.elapsed().as_secs_f64() * 1e6;
        if i >= 256 {
            samples.push(us);
        }
    }
    rows.push(json!({"api":"start_revive/real Medical action+inventory snapshot","cost":stats(&samples)}));
    let optic = specification(Class::Sniper).optic.unwrap();
    let mut samples = vec![];
    for i in 0..4352 {
        let at = Instant::now();
        black_box(optic.vertical_fov(black_box(1.3)));
        let us = at.elapsed().as_secs_f64() * 1e6;
        if i >= 256 {
            samples.push(us);
        }
    }
    rows.push(json!({"api":"ObservationOptic::vertical_fov","cost":stats(&samples)}));
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"CPU APIs only. Steady4096after256warmups; actual kit construction64after8warmups. Vehicle fixture3seats, entry callback returns clear, no actual collision/physics/world/renderer/audio. Inventory and patient construction/clone/drop outside event timings. Revive span starts a real source action and snapshots actual supplies; it does not time the full simulated treatment. Optic is original data/view requirement, no scope rendering claim.","rows":rows})).unwrap());
}
