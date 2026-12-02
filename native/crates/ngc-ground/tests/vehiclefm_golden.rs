#![recursion_limit = "512"]
//! vehiclefm.js against the JS: native/golden/ground/vehiclefm.json (exporter: tools/golden/ground/vehiclefm.mjs).
//! Every record is ONE frame step (or one API call) from a recorded JS state; the dice drawn in it are replayed.
//! `cargo test -p ngc-ground --test vehiclefm_golden -- --nocapture` prints the bit-identical shares.

mod common;

use common::*;
use ngc_golden::{Acc, Golden, Tol, f64_of, f64s};
use ngc_ground::wheeled::vehiclefm::{LoadItem, Lod, ResetOpts};

#[test]
fn vehiclefm_golden() {
    let g = Golden::load("ground/vehiclefm.json");
    let mut acc = Acc::new("vehiclefm.js step (one frame from each recorded state)", Tol::DEFAULT);
    let mut ops =
        Acc::new("vehiclefm.js API (reset, placeOnGround, setLoad, launch, impulse, transport, setLod)", Tol::DEFAULT);
    let mut evs = Acc::new("vehiclefm.js events and dice", Tol::DEFAULT);
    // the clutch and sprag rows' impulses / h: outputs of the drivetrain solve, ill-conditioned where the row is
    // redundant in the active set (see findings/native-ground.md, "vehiclefm.js": a 1-ulp tyre force from Math.sin is
    // amplified ~1e9-fold into the sprag row's impulse). Reported on their own line; the only value outside 1e-9 is
    // the one traced there.
    let mut imp = Acc::new("vehiclefm.js clutchTq / spragTq (row impulses / h)", Tol::DEFAULT);
    let (mut nsteps, mut nops) = (0, 0);
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let spec_id = c["input"]["spec"].as_str().unwrap();
        for (i, rec) in c["steps"].as_array().unwrap().iter().enumerate() {
            let mut r = rec.clone();
            let nz = r["negz"].clone();
            apply_negz(&mut r, &nz);
            let at = format!("{name}#{i}");
            let draws = if r["draws"].is_null() { vec![] } else { f64s(&r["draws"]) };
            let (rnd, rep) = replay(draws);
            let mut sim = load_sim(spec_id, &r["before"], rnd);
            if let Some(op) = r["op"].as_str() {
                let a = &r["args"];
                match op {
                    "reset" => {
                        let o = &a["o"];
                        let ro = ResetOpts {
                            running: o["running"].as_bool(),
                            gear: o["gear"].as_f64().map(|v| v as i32),
                            fuel: o["fuel"].as_f64(),
                            temp: o["temp"].as_f64(),
                            fwd: o["fwd"].as_bool().unwrap_or(false),
                        };
                        sim.reset(v3(&a["pos"]), f64_of(&a["yaw"]), &ro);
                    }
                    "placeOnGround" => {
                        let mut e = env_of(&a["env"]);
                        sim.place_on_ground(e.env());
                    }
                    "setLoad" => {
                        let items: Vec<LoadItem> = a["items"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|it| LoadItem {
                                kg: f64_of(&it["kg"]),
                                at: v3(&it["at"]),
                                size: if it["size"].is_null() { None } else { Some(v3(&it["size"])) },
                            })
                            .collect();
                        sim.set_load(&items);
                    }
                    "launch" => sim.launch(f64_of(&a["v"]), f64_of(&a["gear"])),
                    "impulse" => sim.impulse(&v3(&a["at"]), &v3(&a["J"])),
                    "transport" => {
                        let d = v3(&a["d"]);
                        sim.transport(d[0], d[1], d[2], f64_of(&a["dyaw"]));
                    }
                    "setLod" => sim.set_lod(match a["l"].as_str().unwrap() {
                        "mid" => Lod::Mid,
                        "far" => Lod::Far,
                        _ => Lod::Near,
                    }),
                    _ => panic!("op {op}"),
                }
                compare_tree(&mut ops, &full_json(&sim), &api_subset(&r["after"]), &at, &["pull", "lastBrake"]);
                nops += 1;
                continue;
            }
            let ctl = ctl_of(&r["ctl"]);
            let mut e = env_of(&r["env"]);
            let got_ev: Vec<_> = sim.step(f64_of(&r["dt"]), &ctl, e.env()).iter().map(event_json).collect();
            let mut want = r["after"].clone();
            let got = full_json(&sim);
            for k in ["spragTq", "clutchTq"] {
                let w = want.as_object_mut().unwrap().remove(k).unwrap();
                imp.val(if got[k].is_null() { f64::NAN } else { got[k].as_f64().unwrap() }, &w, || format!("{at}.{k}"));
            }
            compare_tree(&mut acc, &got, &want, &at, &["pull", "lastBrake"]);
            let want_ev = r["events"].as_array().unwrap();
            evs.eq(got_ev.len(), want_ev.len(), || {
                format!("{at} event count ({:?})", got_ev.iter().map(|e| e["e"].clone()).collect::<Vec<_>>())
            });
            if got_ev.len() == want_ev.len() {
                for (k, w) in want_ev.iter().enumerate() {
                    compare_tree(&mut evs, &got_ev[k], w, &format!("{at}.events[{k}]"), &[]);
                }
            }
            let rp = rep.borrow();
            evs.eq((rp.i, rp.over), (rp.draws.len(), 0), || format!("{at} dice drawn"));
            nsteps += 1;
        }
    }
    println!("{nsteps} steps, {nops} API calls");
    let ok = [acc.report(), ops.report(), evs.report()];
    imp.report();
    assert!(ok.iter().all(|&b| b));
    const TRACED: [&str; 1] = ["m35/side-trip-15#6.spragTq"];
    assert!(
        imp.mismatch.iter().all(|m| TRACED.iter().any(|t| m.starts_with(t))),
        "an untraced impulse mismatch: {:?}",
        imp.mismatch
    );
}
