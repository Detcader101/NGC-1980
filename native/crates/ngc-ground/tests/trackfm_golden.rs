//! trackfm.js against the JS: native/golden/ground/trackfm.json (exporter: tools/golden/ground/trackfm.mjs).
//! Every record is ONE frame step from a recorded JS state.
//! `cargo test -p ngc-ground --test trackfm_golden -- --nocapture` prints the bit-identical shares.
#![recursion_limit = "512"]

mod common;

use common::armor::{load_track, tenv_of, tevent_json, track_json};
use common::{apply_negz, compare_tree};
use ngc_golden::{Acc, Golden, Tol, Value, f64_of};

/// obsList: compared by ids (the host's objects carry fields the sim does not read, e.g. a tree's drawn height).
fn ids(v: &mut Value) {
    if let Some(a) = v["obsList"].as_array() {
        let l: Vec<Value> = a.iter().map(|o| o["id"].clone()).collect();
        v["obsList"] = Value::Array(l);
    }
}

#[test]
fn trackfm_golden() {
    let g = Golden::load("ground/trackfm.json");
    let mut acc = Acc::new("trackfm.js step (one frame from each recorded state)", Tol::DEFAULT);
    let mut evs = Acc::new("trackfm.js events", Tol::DEFAULT);
    let mut n = 0;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let veh = c["input"]["veh"].as_str().unwrap();
        let sub = f64_of(&c["input"]["substep"]);
        for (i, rec) in c["steps"].as_array().unwrap().iter().enumerate() {
            let mut r = rec.clone();
            let nz = r["negz"].clone();
            apply_negz(&mut r, &nz);
            let at = format!("{name}#{i}");
            let mut sim = load_track(veh, sub, &r["before"]);
            let mut env = tenv_of(&r["env"]);
            let got_ev: Vec<Value> = sim.step(f64_of(&r["dt"]), &mut env).iter().map(tevent_json).collect();
            let mut got = track_json(&sim);
            let mut want = r["after"].clone();
            ids(&mut got);
            ids(&mut want);
            compare_tree(&mut acc, &got, &want, &at, &[]);
            compare_tree(&mut evs, &Value::Array(got_ev), &r["events"], &format!("{at} events"), &[]);
            n += 1;
        }
    }
    println!("{n} steps");
    let ok = [acc.report(), evs.report()];
    assert!(ok.iter().all(|&b| b));
}
