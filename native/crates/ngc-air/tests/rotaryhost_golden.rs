//! rotary.js's host against the JS (native/golden/air/rotaryhost.json, tools/golden/air/rotaryhost.mjs): whole
//! `R.make`, `R.update` and `R.tick` calls from states recorded in headless wars. Each call starts from the recorded
//! state; the world it asks things of answers from the call's tape (and checks the arguments the port passes); the dice
//! are the JS's, every one drawn; the state after is compared with the JS's.

mod rothost;

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use ngc_air::rotary::host::*;
use ngc_golden::{Acc, Golden, Tol, Value};
use rothost::*;

fn tape_dice(v: &Value) -> TapeDice {
    TapeDice { v: v.as_array().unwrap().iter().map(n).collect(), i: 0 }
}
fn check_done(w: &TapeWorld, d: &TapeDice, at: &str) {
    w.skip_wasp_model();
    assert_eq!(w.pos.get(), w.tape.len(), "{at}: the port made {} of the JS's {} calls", w.pos.get(), w.tape.len());
    assert_eq!(d.i, d.v.len(), "{at}: the port drew {} of the JS's {} dice", d.i, d.v.len());
}

struct Run {
    acc: Acc,
    args: Acc,
    fails: Vec<String>,
    extra: BTreeSet<String>,
    n: usize,
}
impl Run {
    fn new(label: &str) -> Run {
        std::panic::set_hook(Box::new(|_| {}));
        Run {
            acc: Acc::new(label, Tol::DEFAULT),
            args: Acc::new(&format!("{label} (arguments to the world)"), Tol::DEFAULT),
            fails: Vec::new(),
            extra: BTreeSet::new(),
            n: 0,
        }
    }
    fn one(&mut self, at: String, f: impl FnOnce(&mut Acc, &mut BTreeSet<String>) -> Acc) {
        self.n += 1;
        let mut acc = Acc::new("", Tol::DEFAULT);
        let mut extra = BTreeSet::new();
        let r = catch_unwind(AssertUnwindSafe(|| f(&mut acc, &mut extra)));
        match r {
            Ok(args) => {
                merge(&mut self.acc, &acc);
                merge(&mut self.args, &args);
                self.extra.extend(extra);
            }
            Err(e) => {
                let msg =
                    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
                self.fails.push(format!("{at}: {}", msg.unwrap_or_default()));
            }
        }
    }
    fn report(&self) -> bool {
        println!("{}: {} records, {} failed", self.acc.label, self.n, self.fails.len());
        for f in self.fails.iter().take(12) {
            println!("    FAILED {f}");
        }
        let a = self.acc.report();
        let b = self.args.report();
        if !self.extra.is_empty() {
            println!(
                "    (JS-only fields not compared: {})",
                self.extra.iter().cloned().collect::<Vec<_>>().join(", ")
            );
        }
        a && b && self.fails.is_empty()
    }
}
fn merge(into: &mut Acc, a: &Acc) {
    into.n += a.n;
    into.exact += a.exact;
    into.bad += a.bad;
    if a.worst > into.worst || a.worst.is_nan() {
        into.worst = a.worst;
        into.worst_at = a.worst_at.clone();
    }
    for m in &a.mismatch {
        if into.mismatch.len() < 12 {
            into.mismatch.push(m.clone());
        }
    }
}

fn golden() -> Golden {
    let mut g = Golden::load("air/rotaryhost.json");
    for c in g.doc["cases"].as_array_mut().unwrap() {
        for k in ["make", "update", "tick"] {
            for r in c[k].as_array_mut().unwrap() {
                fix_negz(&mut r["before"]);
            }
        }
    }
    g
}

#[test]
fn every_recorded_update() {
    let g = golden();
    let mut run = Run::new("R.update");
    for c in g.cases() {
        let case = c["name"].as_str().unwrap();
        for (i, r) in c["update"].as_array().unwrap().iter().enumerate() {
            let at = format!("{case} update {i} (unit {})", r["id"]);
            run.one(at.clone(), |acc, extra| {
                let b = &r["before"];
                let w =
                    TapeWorld::new(&b["world"], Some(&b["held"]), &r["tape"], Acc::new("", Tol::DEFAULT), at.clone());
                let mut d = tape_dice(&r["dice"]);
                let (mut rec, ru) = load_unit(&b["unit"]);
                let mut host = Rotary::new();
                let sq = b["unit"]["squad"].as_u64();
                if let Some(ru) = ru {
                    host.units.push(ru);
                }
                if rec.ty == "squad" {
                    let isl = match rec.target {
                        RotTarget::Island(i) => i,
                        _ => panic!("squad target"),
                    };
                    host.squads.push(SquadRec { q: sq.unwrap(), u: rec.id, isl, side: rec.side, t: 0.0, gone: false });
                }
                let pl = player_of(&b["world"]["pl"]);
                let peace = b["world"]["peace"].as_bool().unwrap();
                let dt = n(&r["dt"]);
                host.update(&w, &mut d, &mut rec, dt, &pl, peace);
                check_done(&w, &d, &at);
                let got = unit_json(&rec, host.unit(rec.id), sq);
                cmp(acc, &got, &r["after"], &at, extra);
                w.acc.into_inner()
            });
        }
    }
    assert!(run.report());
}

#[test]
fn every_recorded_make() {
    let g = golden();
    let mut run = Run::new("R.make");
    for c in g.cases() {
        let case = c["name"].as_str().unwrap();
        for (i, r) in c["make"].as_array().unwrap().iter().enumerate() {
            let at = format!("{case} make {i} ({})", r["args"][0]);
            run.one(at.clone(), |acc, extra| {
                let b = &r["before"];
                let w = TapeWorld::new(&b["world"], None, &r["tape"], Acc::new("", Tol::DEFAULT), at.clone());
                let mut d = tape_dice(&r["dice"]);
                let a = &r["args"];
                let mut host = Rotary::new();
                let id = r["id"].as_u64().unwrap_or(0);
                let extra_args = Extra { target: target_of(&a[5]), reinforce: a[6].as_bool().unwrap() };
                let made = host.make(
                    &w,
                    &mut d,
                    id,
                    a[0].as_str().unwrap(),
                    a[1].as_u64().unwrap() as u8,
                    [n(&a[2]), n(&a[3]), n(&a[4])],
                    extra_args,
                );
                check_done(&w, &d, &at);
                match made {
                    None => assert!(r["after"].is_null(), "{at}: the port made no unit"),
                    Some(rec) => {
                        let got = unit_json(&rec, host.unit(id), None);
                        cmp(acc, &got, &r["after"], &at, extra);
                        // a transport joins the crews
                        let crews = r["rot"]["crews"].as_array().unwrap();
                        if rec.ty != "gunship" {
                            acc.eq(crews.last().and_then(|x| x.as_u64()), Some(id), || format!("{at} crews"));
                        }
                    }
                }
                w.acc.into_inner()
            });
        }
    }
    assert!(run.report());
}

#[test]
fn every_recorded_tick() {
    let g = golden();
    let mut run = Run::new("R.tick");
    for c in g.cases() {
        let case = c["name"].as_str().unwrap();
        for (i, r) in c["tick"].as_array().unwrap().iter().enumerate() {
            let at = format!("{case} tick {i}");
            run.one(at.clone(), |acc, extra| {
                let b = &r["before"];
                let w = TapeWorld::new(&b["world"], None, &r["tape"], Acc::new("", Tol::DEFAULT), at.clone());
                let mut d = tape_dice(&r["dice"]);
                let mut host = Rotary::new();
                let rot = &b["rot"];
                host.crews = b["crewUnits"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| CrewRec { u: c["id"].as_u64().unwrap(), q: c["squad"].as_u64().unwrap(), crew: None })
                    .collect();
                host.squads = rot["squads"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| SquadRec {
                        q: s["q"].as_u64().unwrap(),
                        u: s["u"].as_u64().unwrap(),
                        isl: s["I"].as_u64().unwrap() as usize,
                        side: s["side"].as_u64().unwrap() as u8,
                        t: n(&s["t"]),
                        gone: s["gone"].as_bool().unwrap(),
                    })
                    .collect();
                host.tick(&w, &mut d, n(&r["dt"]));
                check_done(&w, &d, &at);
                let after = &r["after"];
                let got = serde_json::json!({
                    "crews": host.crews.iter().map(|c| c.u).collect::<Vec<_>>(),
                    "squads": host.squads.iter().map(|s| serde_json::json!({ "q": s.q, "u": s.u, "I": s.isl, "side": s.side, "t": num(s.t), "gone": s.gone })).collect::<Vec<_>>(),
                });
                cmp(acc, &got, after, &at, extra);
                w.acc.into_inner()
            });
        }
    }
    assert!(run.report());
}
