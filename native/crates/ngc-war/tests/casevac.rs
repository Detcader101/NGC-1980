//! Casualty evacuation against the JS: native/golden/war/casevac.json (tools/golden/war/casevac.mjs). The ground war
//! and casevac are loaded from each recorded iteration and the iteration's calls made again (the ground war's step and
//! the war's rounds on their tape of the Marines' domain, casevac's update, the Sea Knight's unload hook, the pool, the
//! queries); the state after and the feed's messages are compared.
#![recursion_limit = "512"]
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::Acc;
use common::groundsim::*;
use common::jsoncmp::cmp;
use common::runaway::{a3, f};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::groundwar::casevac::{Casevac, CvIsland, CvPlayer, CvWorld, Flight};
use ngc_war::groundwar::groundsim::*;
use ngc_war::runaway::rwworld::{sandbox_height, sandbox_island};
use serde_json::json;

fn cv_load(cv: &mut Casevac, v: &Value) {
    let h = &v["huey"];
    cv.huey.aboard = h["aboard"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
    cv.huey.load_t = f(&h["loadT"]);
    cv.huey.was_landed = h["wasLanded"].as_bool().unwrap();
    cv.flights = v["flights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| Flight {
            unit: 0,
            island: "TEST".into(),
            island_id: x["I"].as_u64().unwrap(),
            aboard: f(&x["aboard"]),
            load_t: f(&x["loadT"]),
            done: x["done"].as_bool().unwrap(),
            home: x["home"].as_bool().unwrap(),
            tick: x["tick"].as_f64(),
        })
        .collect();
    cv.sickbay = f64s(&v["sickbay"]);
    cv.ready = f(&v["ready"]);
    let s = &v["stats"];
    cv.stats.by_huey = f(&s["byHuey"]);
    cv.stats.by_ch46 = f(&s["byCH46"]);
    cv.stats.delivered = f(&s["delivered"]);
    cv.stats.lost_aboard = f(&s["lostAboard"]);
    cv.stats.returned = f(&s["returned"]);
    cv.stats.player_loaded = f(&s["playerLoaded"]);
    cv.feed.clear();
}
fn cv_json(cv: &Casevac) -> Value {
    let s = &cv.stats;
    json!({ "huey": { "aboard": cv.huey.aboard, "loadT": cv.huey.load_t, "wasLanded": cv.huey.was_landed },
        "flights": cv.flights.iter().map(|x| json!({ "I": x.island_id, "aboard": x.aboard, "loadT": x.load_t, "done": x.done,
            "home": x.home, "tick": x.tick })).collect::<Vec<_>>(),
        "sickbay": cv.sickbay, "ready": cv.ready,
        "stats": { "byHuey": s.by_huey, "byCH46": s.by_ch46, "delivered": s.delivered, "lostAboard": s.lost_aboard,
            "returned": s.returned, "playerLoaded": s.player_loaded } })
}

#[test]
fn casevac_matches() {
    let g = Golden::load("war/casevac.json");
    let consts = g.doc["consts"].clone();
    let mut acc = Acc::new("casevac over the ground war (one iteration from each recorded state)", Tol::DEFAULT);
    let islands = vec![
        CvIsland { name: "TEST".into(), hq: false, owner: 1, pad: [0.0, 30.0] },
        CvIsland { name: "HQ".into(), hq: true, owner: 1, pad: [-900.0, 700.0] },
    ];
    let (mut frames, mut calls, mut t_ai, mut t_care) = (0, 0, 0, 0);
    for c in g.cases() {
        let t: T = Rc::new(RefCell::new(Tape::default()));
        let (obs, _) = sandbox_island(1980.0);
        let isl = GsIsland { id: 0, x: 0.0, z: 0.0, r: 215.0, pad: [0.0, 30.0], cave: false };
        let mut hooks = THooks { on: false, t: t.clone() };
        let mut gs = GroundSim::new(
            Rc::new(sandbox_height),
            vec![isl],
            f(&c["input"]["seed"]),
            Box::new(THost { t: t.clone(), consts: consts.clone() }),
            Some(RichOpt { r: 70.0, max: Some(4.0) }),
            true,
            false,
        );
        let terrain = gs.terrain();
        gs.maps.bake_all(&*terrain);
        gs.maps.set_obstacles(0, obs.iter().map(fresh).collect());
        let mut cv = Casevac::new();
        for fr in c["output"]["frames"].as_array().unwrap() {
            frames += 1;
            let at = format!("{} iteration {}", c["name"], fr["i"]);
            t.borrow_mut().live = false;
            let pre = &fr["pre"];
            load(&mut gs, &pre["gs"], &t);
            cv_load(&mut cv, &pre["cv"]);
            let mut pg = pre["gs"].clone();
            strip_log(&mut pg);
            drop_taped_care(&state_json(&gs), &mut pg);
            cmp(
                &mut acc,
                &json!({ "gs": state_json(&gs), "cv": cv_json(&cv) }),
                &json!({ "gs": pg, "cv": pre["cv"] }),
                &format!("{at} pre (load)"),
            );
            let pl = &pre["pl"];
            let p = pl["pos"].clone();
            let w = CvWorld {
                player: Some(CvPlayer {
                    heli: pl["craft"] == "heli",
                    alive: pl["alive"].as_bool().unwrap(),
                    landed: pl["landed"].as_bool().unwrap(),
                    pos: [f(&p["x"]), f(&p["y"]), f(&p["z"])],
                }),
                carrier: Some(([600.0, 0.0, -400.0], false)),
                islands: &islands,
                medic: 1.25,
            };
            let ch = &pre["ch46"];
            let (stowed, lost) = (
                ch["stowed"].as_bool().unwrap(),
                ch["dying"].as_bool().unwrap() || (ch["dead"].as_bool().unwrap() && !ch["stowed"].as_bool().unwrap()),
            );
            let cp = [f(&ch["p"]["x"]), f(&ch["p"]["y"]), f(&ch["p"]["z"])];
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
                let a = &call["args"];
                let r = match call["op"].as_str().unwrap() {
                    "landing" => {
                        cv.landing(0, 0, "TEST");
                        Value::Null
                    }
                    "update" => {
                        cv.update(f(&a[0]), &mut gs, &w, &|_| (stowed, lost));
                        Value::Null
                    }
                    "unload" => {
                        let k = cv.flights.len() - 1;
                        json!(cv.unload(k, true, f(&a[0]), cp, &mut gs).0)
                    }
                    "poolCredit" => json!(cv.pool_credit(f(&a[0]))),
                    "poolUse" => json!(cv.pool_use()),
                    "casualtyNear" => json!(Casevac::casualty_near(&gs, f(&a[0]), f(&a[1]), f(&a[2]))),
                    "woundedNear" => json!(Casevac::wounded_near(&mut gs, f(&a[0]), f(&a[1]), f(&a[2]))),
                    "bodiesNear" => json!(Casevac::bodies_near(&gs, f(&a[0]), f(&a[1]), f(&a[2]))),
                    _ => run_call(&mut gs, call, &mut hooks, &mut d),
                };
                acc.eq(d.1, d.0.len(), || format!("{cat}: dice drawn"));
                cmp(&mut acc, &r, &call["r"], &format!("{cat} answer"));
                let mut tp = t.borrow_mut();
                acc.eq(tp.pos, tp.e.len(), || {
                    format!("{cat}: tape entries used (next: {:?})", tp.e.get(tp.pos).map(|e| e["f"].clone()))
                });
                acc.n += tp.n;
                tp.n = 0;
                if !tp.bad.is_empty() {
                    acc.bad += tp.bad.len();
                    acc.mismatch.append(&mut tp.bad);
                }
            }
            let mut post = fr["post"]["gs"].clone();
            strip_log(&mut post);
            drop_taped_full(&state_json(&gs), &mut post);
            drop_taped_care(&state_json(&gs), &mut post);
            let feed: Vec<Value> = cv.feed.iter().map(|(t, k)| json!([t, k])).collect();
            cmp(
                &mut acc,
                &json!({ "gs": state_json(&gs), "cv": cv_json(&cv), "feed": feed }),
                &json!({ "gs": post, "cv": fr["post"]["cv"], "feed": fr["feed"] }),
                &format!("{at} post"),
            );
            let _ = a3;
        }
        t_ai += t.borrow().ai;
        t_care += t.borrow().care;
    }
    println!(
        "casevac: {frames} iterations, {calls} calls; the Marine AI on the infantry port: {t_ai} of its calls checked; field care on the infantry port: {t_care} steps checked"
    );
    assert!(acc.report());
}
