//! war.js's own rules against the JS: native/golden/war/war.json (tools/golden/war/war.mjs). Each case is one call
//! from a state recorded in a real headless war (seed 4 with every unit open, seed 11 under the tech tree): the state
//! is fed in, the Rust makes the same call, and the result and the state after are compared.
mod common;

use common::Acc;
use common::warstate::{player, war_of};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::war::{War, WarHooks};

/// The recorded ground-war presence; setOwner calls recorded.
struct Tape {
    presence: Vec<[f64; 2]>,
    set_owner: Vec<(usize, u8, String)>,
}
impl WarHooks for Tape {
    fn presence(&self, isl: usize, side: u8) -> f64 {
        self.presence[isl][side as usize - 1]
    }
    fn set_owner(&mut self, _war: &mut War, isl: usize, side: u8, how: &str) {
        self.set_owner.push((isl, side, how.into()));
    }
}
fn tape(st: &Value) -> Tape {
    Tape {
        presence: st["islands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                let p = f64s(&i["presence"]);
                [p[0], p[1]]
            })
            .collect(),
        set_owner: Vec::new(),
    }
}

/// The state after a call against the JS's (what the ported rules can change).
fn compare_state(acc: &mut Acc, w: &War, st: &Value, at: &str) {
    let n = |acc: &mut Acc, got: f64, want: &Value, k: &str| acc.val(got, want, || format!("{at} {k}"));
    n(acc, w.econ_t, &st["econT"], "econT");
    n(acc, w.p.mat, &st["P"]["mat"], "P.mat");
    n(acc, w.p.fuel, &st["P"]["fuel"], "P.fuel");
    n(acc, w.e.mat, &st["E"]["mat"], "E.mat");
    n(acc, w.e.fuel, &st["E"]["fuel"], "E.fuel");
    n(acc, w.e.bship, &st["E"]["bship"], "E.bship");
    for k in 0..3 {
        n(acc, w.research_hold[k], &st["researchHold"][k], &format!("researchHold[{k}]"));
    }
    for s in 1..=2usize {
        let t = &st["tech"][s - 1];
        if let Some(tr) = &w.tech[s] {
            let done: Vec<String> = t["done"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().into()).collect();
            acc.eq(tr.done.iter().map(|x| x.to_string()).collect::<Vec<_>>(), done, || format!("{at} tech[{s}].done"));
            acc.eq(
                tr.current.as_ref().map(|c| c.id.to_string()),
                t["current"]["id"].as_str().map(String::from),
                || format!("{at} tech[{s}].current"),
            );
        }
    }
    for (ii, (i, wi)) in w.islands.iter().zip(st["islands"].as_array().unwrap()).enumerate() {
        acc.eq(i.owner as u64, wi["owner"].as_u64().unwrap(), || format!("{at} isl {ii} owner"));
        n(acc, i.stock, &wi["stock"], &format!("isl {ii} stock"));
        match (&i.cap, &wi["cap"]) {
            (None, Value::Null) => {}
            (Some(c), wc) if !wc.is_null() => {
                acc.eq(c.side as u64, wc["side"].as_u64().unwrap(), || format!("{at} isl {ii} cap.side"));
                n(acc, c.t, &wc["t"], &format!("isl {ii} cap.t"));
            }
            _ => acc.eq(format!("{:?}", i.cap), wi["cap"].to_string(), || format!("{at} isl {ii} cap")),
        }
        acc.eq(i.cap_blocked, wi["capBlocked"].as_f64(), || format!("{at} isl {ii} capBlocked"));
        for (k, (s, ws)) in i.structs.iter().zip(wi["structs"].as_array().unwrap()).enumerate() {
            acc.eq(s.dead, ws["dead"].as_bool().unwrap(), || format!("{at} isl {ii} struct {k} dead"));
            n(acc, s.hp, &ws["hp"], &format!("isl {ii} struct {k} hp"));
            n(acc, s.rebuild, &ws["rebuild"], &format!("isl {ii} struct {k} rebuild"));
        }
    }
    let wu = st["units"].as_array().unwrap();
    acc.eq(w.units.len(), wu.len(), || format!("{at} units"));
    for (u, x) in w.units.iter().zip(wu) {
        acc.eq(u.id, x["id"].as_u64().unwrap(), || format!("{at} unit id"));
        acc.eq(u.dead, x["dead"].as_bool().unwrap(), || format!("{at} unit {} dead", u.id));
        acc.val(u.hp, &x["hp"], || format!("{at} unit {} hp", u.id));
    }
}

#[test]
fn war_rules_replay() {
    let g = Golden::load("war/war.json");
    let mut acc = Acc::new("war.js rules", Tol::EXACT);
    let mut count = std::collections::BTreeMap::<String, u32>::new();
    let mut picks = 0;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let o = &c["output"];
        let f = o["fn"].as_str().unwrap();
        *count.entry(f.into()).or_default() += 1;
        let st = &o["before"];
        let mut w = war_of(st);
        match f {
            "economy" => {
                w.update_economy(o["dt"].as_f64().unwrap_or(f64::NAN));
                compare_state(&mut acc, &w, &o["after"], name);
            }
            "pickExpansion" => {
                for row in o["rows"].as_array().unwrap() {
                    let from = row["from"].as_array().map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap()));
                    let got = w.pick_expansion(from).map(|i| i as u64);
                    acc.eq(got, row["isl"].as_u64(), || format!("{name} from {from:?}"));
                }
            }
            "vision" => {
                for row in o["rows"].as_array().unwrap() {
                    let pl = player(&row["pl"]);
                    let got = w.vision_sources(&pl);
                    let want = row["out"].as_array().unwrap();
                    acc.eq(got.len(), want.len(), || format!("{name} vision n"));
                    for (gv, wv) in got.iter().zip(want) {
                        acc.val(gv.x, &wv["x"], || format!("{name} vision x"));
                        acc.val(gv.z, &wv["z"], || format!("{name} vision z"));
                        acc.val(gv.r, &wv["r"], || format!("{name} vision r"));
                    }
                }
            }
            "launch" => {
                for (s, lp) in o["lp"].as_array().unwrap().iter().enumerate() {
                    acc.eq(w.launch_point(s as u8 + 1).to_vec(), f64s(lp), || format!("{name} launchPoint {}", s + 1));
                }
                for q in o["near"].as_array().unwrap() {
                    let got = w.nearest_launch(q["x"].as_f64().unwrap(), q["z"].as_f64().unwrap());
                    acc.eq(got.to_vec(), f64s(&q["out"]), || format!("{name} nearestLaunch"));
                }
                for (ii, a) in o["aliveAA"].as_array().unwrap().iter().enumerate() {
                    let a = f64s(a);
                    acc.eq(w.alive_aa(ii, None) as f64, a[0], || format!("{name} aliveAA {ii}"));
                    acc.eq(w.alive_aa(ii, Some(1)) as f64, a[1], || format!("{name} aliveAA {ii} 1"));
                    acc.eq(w.alive_aa(ii, Some(2)) as f64, a[2], || format!("{name} aliveAA {ii} 2"));
                }
                let sp = f64s(&o["spendable"]);
                acc.num(w.spendable(1), sp[0], || format!("{name} spendable 1"));
                acc.num(w.spendable(2), sp[1], || format!("{name} spendable 2"));
            }
            "research" => {
                let t = tape(st);
                let pl = player(&o["pl"]);
                let side = o["side"].as_u64().unwrap() as u8;
                let before = w.tech[side as usize].as_ref().and_then(|t| t.current.clone());
                w.research_tick(side, Some(&pl), &t);
                if before.is_none() && w.tech[side as usize].as_ref().is_some_and(|t| t.current.is_some()) {
                    picks += 1;
                }
                compare_state(&mut acc, &w, &o["after"], name);
            }
            "capture" => {
                let mut t = tape(st);
                let pl = player(&o["pl"]);
                w.update_capture(o["dt"].as_f64().unwrap(), &pl, &mut t);
                let so: Vec<(usize, u8, String)> = o["setOwner"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| {
                        (
                            s["isl"].as_u64().unwrap() as usize,
                            s["side"].as_u64().unwrap() as u8,
                            s["how"].as_str().unwrap_or("").to_string(),
                        )
                    })
                    .collect();
                acc.eq(t.set_owner.clone(), so.clone(), || format!("{name} setOwner"));
                if so.is_empty() {
                    compare_state(&mut acc, &w, &o["after"], name);
                }
            }
            f => panic!("{f}"),
        }
    }
    println!("{count:?}; research started {picks} programmes");
    assert!(acc.report());
}
