//! The ground war's host loop against the JS: native/golden/war/groundsim.{fights,care}.json
//! (tools/golden/war/groundsim.mjs). The WHOLE ground war (units with their sims and the Marines' views, both squad
//! AIs' state, rounds, the maps' progress and cover claims, the generator) is loaded from each recorded iteration and
//! the iteration's calls are made again (the step, the war's rounds, the scripted ops) on their dice. The Marines'
//! domain (marine.js, marineai.js, richmarine.js, fieldcare.js: the infantry port) is the TAPE: every call groundsim
//! makes into it, and every call it makes back, in order, with its arguments; a call the port makes that the JS did
//! not (or with other arguments, or in another order), or one the JS made and the port did not, fails the test.
#![recursion_limit = "512"]
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::Acc;
use common::groundsim::*;
use common::jsoncmp::cmp;
use common::runaway::{f, on};
use ngc_golden::{Golden, Tol, f64s};
use ngc_war::groundwar::groundsim::*;
use ngc_war::runaway::rwworld::{sandbox_height, sandbox_island};

fn replay(file: &str) {
    let g = Golden::load(file);
    let consts = g.doc["consts"].clone();
    let mut acc = Acc::new(&format!("{file}: one iteration from each recorded state"), Tol::DEFAULT);
    let mut walk_boundary: Vec<String> = Vec::new();
    let (mut frames, mut calls, mut taped, mut checked, mut nan_clock, mut ai) = (0, 0, 0, 0, 0, 0);
    let (mut care, mut care_replayed) = (0, 0);
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let inp = &c["input"];
        let t: T = Rc::new(RefCell::new(Tape::default()));
        let (obs, _) = sandbox_island(1980.0);
        let isl = GsIsland { id: 0, x: 0.0, z: 0.0, r: 215.0, pad: [0.0, 30.0], cave: inp["cave"].as_bool().unwrap() };
        let rich = if inp["rich"].is_null() {
            None
        } else {
            Some(RichOpt { r: f(&inp["rich"]["r"]), max: on(&inp["rich"]["max"]) })
        };
        let mut hooks = THooks { on: inp["hooks"].as_bool().unwrap(), t: t.clone() };
        let mut gs = GroundSim::new(
            Rc::new(sandbox_height),
            vec![isl],
            f(&inp["seed"]),
            Box::new(THost { t: t.clone(), consts: consts.clone() }),
            rich,
            inp["care"].as_bool().unwrap(),
            inp["full"].as_bool().unwrap(),
        );
        if inp["obstacles"].as_bool().unwrap() {
            let terrain = gs.terrain();
            gs.maps.bake_all(&*terrain);
            gs.maps.set_obstacles(0, obs.iter().map(fresh).collect());
        }
        for fr in c["output"]["frames"].as_array().unwrap() {
            frames += 1;
            let at = format!("{name} iteration {}", fr["i"]);
            t.borrow_mut().live = false;
            load(&mut gs, &fr["pre"], &t);
            let mut pre = fr["pre"].clone();
            strip_log(&mut pre);
            drop_taped_care(&state_json(&gs), &mut pre);
            cmp(&mut acc, &state_json(&gs), &pre, &format!("{at} pre (load)"));
            for (ci, call) in fr["calls"].as_array().unwrap().iter().enumerate() {
                calls += 1;
                let cat = format!("{at} call {ci} {}", call["op"]);
                {
                    let mut tp = t.borrow_mut();
                    tp.e = call["tape"].as_array().unwrap().clone();
                    tp.pos = 0;
                    tp.at = cat.clone();
                    tp.live = true;
                }
                let mut d = Draws(f64s(&call["draws"]), 0);
                let r = run_call(&mut gs, call, &mut hooks, &mut d);
                acc.eq(d.1, d.0.len(), || format!("{cat}: dice drawn"));
                cmp(&mut acc, &r, &call["r"], &format!("{cat} answer"));
                let mut tp = t.borrow_mut();
                acc.eq(tp.pos, tp.e.len(), || {
                    format!(
                        "{cat}: tape entries used (next the JS made: {:?})",
                        tp.e.get(tp.pos).map(|e| e["f"].clone())
                    )
                });
                taped += tp.e.len();
                checked += tp.checked;
                nan_clock += tp.nan_clock;
                tp.checked = 0;
                tp.nan_clock = 0;
                ai += tp.ai;
                tp.ai = 0;
                care += tp.care;
                care_replayed += tp.care_replayed;
                tp.care = 0;
                tp.care_replayed = 0;
                acc.n += tp.n;
                tp.n = 0;
                if !tp.bad.is_empty() {
                    acc.bad += tp.bad.len();
                    acc.mismatch.append(&mut tp.bad);
                }
            }
            // (per iteration: a value outside the tolerance is accepted only with the WALK-boundary signature)
            let got = state_json(&gs);
            let mut post = fr["post"].clone();
            strip_log(&mut post);
            drop_taped_full(&got, &mut post);
            drop_taped_care(&got, &mut post);
            let mut fa = Acc::new("step", Tol::DEFAULT);
            cmp(&mut fa, &got, &post, &format!("{at} post"));
            acc.n += fa.n;
            acc.exact += fa.exact;
            if fa.worst > acc.worst {
                acc.worst = fa.worst;
                acc.worst_at = fa.worst_at.clone();
            }
            for mm in &fa.mismatch {
                // TRACED (findings/native-war.md, "Third pass notes": the STRIDER's step period at the walking speed)
                let unit = mm
                    .split("post.units[")
                    .nth(1)
                    .and_then(|s| s.split(']').next())
                    .and_then(|s| s.parse::<usize>().ok());
                let ok = mm.contains("].sim.")
                    && unit.is_some_and(|k| {
                        let (g, w) = (f(&got["units"][k]["sim"]["run"]), f(&post["units"][k]["sim"]["run"]));
                        (w == 0.0 && g > 0.0 && g < 1e-15) || (g == 0.0 && w > 0.0 && w < 1e-15)
                    });
                if ok {
                    walk_boundary.push(mm.clone());
                } else {
                    acc.bad += 1;
                    acc.mismatch.push(mm.clone());
                }
            }
        }
    }
    println!(
        "{file}: {frames} iterations, {calls} calls, {taped} tape entries replayed; {} values outside the tolerance with the WALK-boundary signature (traced)",
        walk_boundary.len()
    );
    println!(
        "{file}: the bodies on the infantry port: {checked} of their answers and states checked against the tape; {nan_clock} body-iterations with the JS's NaN stance clock, run on the infantry port (none left on the tape)"
    );
    println!(
        "{file}: the Marine AI on the infantry port: {ai} of its calls checked against the tape (none left on it)"
    );
    println!(
        "{file}: field care on the infantry port: {care} steps checked against the tape, {care_replayed} replayed from it (a battle with a rich Marine or an outside patient)"
    );
    for w in &walk_boundary {
        println!("    {w}");
    }
    assert!(acc.report());
}
#[test]
fn groundsim_fights() {
    replay("war/groundsim.fights.json");
}
#[test]
fn groundsim_care() {
    replay("war/groundsim.care.json");
}
#[test]
fn groundsim_wounded() {
    replay("war/groundsim.wounded.json");
}
