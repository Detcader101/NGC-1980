//! ch46troops.js against the JS (native/golden/air/ch46troops.json, tools/golden/air/ch46troops.mjs): every API call
//! (board, dismount, update, lost, reset) from the recorded state; the squads' calls answered from the tape (and
//! their arguments checked), the dice the JS's; the module's state and the count aboard after compared.

mod rothost;

use ngc_air::rotary::host::Pose;
use ngc_air::rotary::troops::{Ch46Troops, TroopState, TroopsCtx};
use ngc_core::three::Quaternion;
use ngc_golden::{Acc, Golden, Tol, Value};
use rothost::*;
use serde_json::json;

fn load(t: &Value) -> Ch46Troops {
    Ch46Troops {
        state: TroopState::parse(t["state"].as_str().unwrap()),
        q: t["Q"].as_u64(),
        last_squad: t["lastSquad"].as_u64(),
        own: t["own"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect(),
        n: n(&t["n"]),
        call_t: opt(&t["callT"]),
        island: t["island"].as_u64().map(|x| x as usize),
        external: t["external"].as_bool(),
    }
}
fn dump(t: &Ch46Troops) -> Value {
    json!({
        "state": t.state.as_str(), "Q": t.q, "lastSquad": t.last_squad, "own": t.own, "n": num(t.n),
        "callT": t.call_t.map_or(Value::Null, num), "island": t.island, "external": t.external,
    })
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/ch46troops.json");
    let mut acc = Acc::new("ch46troops", Tol::DEFAULT);
    let mut args = Acc::new("ch46troops (arguments to the squads and the ground)", Tol::DEFAULT);
    let mut calls = 0;
    for c in g.cases() {
        let case = c["name"].as_str().unwrap();
        for (i, r) in c["calls"].as_array().unwrap().iter().enumerate() {
            let op = r["op"].as_str().unwrap();
            let at = format!("{case} {i} {op}");
            let mut before = r["before"].clone();
            fix_negz(&mut before);
            let w = bare_world(&r["tape"], at.clone());
            let mut d = TapeDice { v: r["dice"].as_array().unwrap().iter().map(n).collect(), i: 0 };
            let mut tr = load(&before["TR"]);
            let p = &before["P"];
            let mut marines = n(&p["marines"]);
            let q = &p["pose"]["q"];
            let mut cx = TroopsCtx {
                landed: p["landed"].as_bool().unwrap(),
                contacts: n(&p["contacts"]),
                ramp: n(&p["ramp"]),
                ramp_cmd: n(&p["rampCmd"]),
                pos: a3(&p["pos"]),
                pose: Pose { p: v3(&p["pose"]["p"]), q: Quaternion::new(n(&q[0]), n(&q[1]), n(&q[2]), n(&q[3])) },
                marines: &mut marines,
            };
            let a = &r["args"];
            let ret = match op {
                "board" => Value::from(tr.board(n(&a[0]), &mut cx, &w, &mut d)),
                "dismount" => Value::from(tr.dismount(a[0].as_u64().map(|x| x as usize), &mut cx, &w, &mut d)),
                "update" => {
                    tr.update(n(&a[0]), n(&a[1]), &mut cx, &w, &mut d);
                    Value::Null
                }
                "lost" => {
                    tr.lost(cx.marines, &w, &mut d);
                    Value::Null
                }
                "reset" => {
                    tr.reset(cx.marines, &w, &mut d);
                    Value::Null
                }
                o => panic!("op {o}"),
            };
            assert_eq!(
                w.pos.get(),
                w.tape.len(),
                "{at}: the port made {} of the JS's {} calls",
                w.pos.get(),
                w.tape.len()
            );
            assert_eq!(d.i, d.v.len(), "{at}: the port drew {} of the JS's {} dice", d.i, d.v.len());
            acc.json(&ret, &r["ret"], &format!("{at} ret"));
            acc.json(&dump(&tr), &r["after"]["TR"], &format!("{at} TR"));
            acc.num(marines, n(&r["after"]["marines"]), || format!("{at} marines"));
            let wa = w.acc.into_inner();
            args.n += wa.n;
            args.exact += wa.exact;
            args.bad += wa.bad;
            args.mismatch.extend(wa.mismatch);
            calls += 1;
        }
    }
    println!("ch46troops: {calls} calls");
    let ok = acc.report() & args.report();
    assert!(ok);
}
