use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    humanfig::HumanFigures,
    rifleman::Rifleman,
    viewmodel::{ViewLibrary, Viewmodel},
    weapons::ItemAllocator,
};
use serde_json::json;
use std::sync::Arc;
#[test]
fn source_vm_global_allocation_stream_cold_warm_weapon_item_and_brass_caches() {
    let mut figures = HumanFigures::new();
    let mut library = ViewLibrary::default();
    let mut vm = None;
    let mut r = None;
    let mut rng = Mulberry32::new(19801110);
    let mut calls = 0_u64;
    let mut acc = Acc::new("source VM global allocation draw/cursor/cache identities", Tol::EXACT);
    for c in Golden::load("infantry/viewhost-rng.reference.json").cases() {
        let before = calls;
        let mut random = || {
            calls += 1;
            rng.next_f64()
        };
        let cmd = &c["input"]["args"][0];
        match cmd["op"].as_str().unwrap() {
            "new" => {
                r = Some(Rifleman::simple(&json!({"loadout":"range","seed":1980}), &mut ItemAllocator::default()).0);
                vm = Some(Viewmodel::new(&mut library, &mut figures, &mut random));
            }
            "set" => vm.as_mut().unwrap().set_weapon(
                cmd["key"].as_str().unwrap(),
                cmd["gl"] == true,
                &mut figures,
                &mut random,
            ),
            "reset" => vm.as_mut().unwrap().reset_motion(),
            _ => {
                let r = r.as_mut().unwrap();
                r.state["slot"] = cmd["slot"].clone();
                r.state["glMode"] = json!(cmd["gl"] == true);
                let vm = vm.as_mut().unwrap();
                if cmd["op"] == "shot" {
                    let key = r.cur().unwrap().state["key"].clone();
                    let events = (0..cmd["count"].as_u64().unwrap())
                        .map(|_| Arc::new(json!({"e":"wpn","weapon":key,"ev":{"e":"shot","w":key}})))
                        .collect::<Vec<_>>();
                    vm.enqueue_events(&events);
                }
                vm.update(0.0, r, &[], &mut library, &mut figures, &mut random);
            }
        }
        let vm = vm.as_ref().unwrap();
        let got = json!({"draws":calls-before,"cursor":rng.state(),"key":vm.key,"models":vm.weapons.iter().map(|(k,_)|k).collect::<Vec<_>>(),"magazines":vm.magazines.iter().map(|(k,_)|k).collect::<Vec<_>>(),"rounds":vm.rounds.iter().map(|(k,_)|k).collect::<Vec<_>>(),"profiles":vm.hands.iter().map(|h|h.profile_keys()).collect::<Vec<_>>(),"brass":vm.brass.len(),"brassAllocated":vm.brass_allocated});
        println!("{}:draws{} want{}", c["name"], calls - before, c["output"]["draws"]);
        acc.json(&got, &c["output"], c["name"].as_str().unwrap());
    }
    assert!(acc.report());
}
