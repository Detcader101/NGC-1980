//! techtree.js against the JS: native/golden/war/techtree.json (tools/golden/war/techtree.mjs). The tables, 40
//! random operation scripts (the tree's whole state compared after every operation), techStartFromQuery.
mod common;

use common::Acc;
use ngc_golden::{Golden, Tol, Value};
use ngc_war::techtree::{
    DOCTRINES, Econ, GATES, MODS, Mode, Situation, Snapshot, Start, TECH, Tech, TechResult, ai_pick_research,
    ai_research_plan, gate_msg, tech_start_from_query, unit_allowed,
};

fn strs(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}

#[test]
fn tables_match_the_js() {
    let g = Golden::load("war/techtree.json");
    let o = &g.case("tables")["output"];
    let tech = o["tech"].as_array().unwrap();
    assert_eq!(tech.len(), TECH.len());
    for (n, w) in TECH.iter().zip(tech) {
        assert_eq!(n.id, w["id"].as_str().unwrap());
        assert_eq!(n.side as u64, w["side"].as_u64().unwrap(), "{}", n.id);
        assert_eq!(n.tier as u64, w["tier"].as_u64().unwrap(), "{}", n.id);
        assert_eq!(n.name, w["name"].as_str().unwrap());
        assert_eq!(n.cost_mat, w["mat"].as_f64().unwrap(), "{}", n.id);
        assert_eq!(n.cost_fuel, w["fuel"].as_f64(), "{}", n.id);
        assert_eq!(n.time, w["time"].as_f64().unwrap(), "{}", n.id);
        assert_eq!(n.requires.to_vec(), strs(&w["requires"]), "{}", n.id);
        assert_eq!(n.units.to_vec(), strs(&w["units"]), "{}", n.id);
        assert_eq!(n.abilities.to_vec(), strs(&w["abilities"]), "{}", n.id);
        let mods: Vec<(String, f64)> = w["mods"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| (m[0].as_str().unwrap().to_string(), m[1].as_f64().unwrap()))
            .collect();
        assert_eq!(n.mods.iter().map(|m| (m.0.to_string(), m.1)).collect::<Vec<_>>(), mods, "{}", n.id);
        assert_eq!(n.desc, w["desc"].as_str().unwrap());
    }
    let gates = o["gates"].as_array().unwrap();
    assert_eq!(gates.len(), GATES.len());
    for (gt, w) in GATES.iter().zip(gates) {
        assert_eq!(gt.key, w[0].as_str().unwrap());
        assert_eq!(gt.side as u64, w[1].as_u64().unwrap());
        assert_eq!(gt.r#where.to_vec(), strs(&w[2]));
    }
    let mods = o["mods"].as_array().unwrap();
    assert_eq!(mods.len(), MODS.len());
    for (m, w) in MODS.iter().zip(mods) {
        assert_eq!(m.0, w[0].as_str().unwrap());
        assert_eq!(m.1, w[1].as_str().unwrap());
    }
    let docs = o["doctrines"].as_array().unwrap();
    assert_eq!(docs.len(), DOCTRINES.len());
    for (d, w) in DOCTRINES.iter().zip(docs) {
        assert_eq!(d.0 as u64, w[0].as_u64().unwrap());
        assert_eq!(d.1, w[1].as_str().unwrap());
        assert_eq!(d.2.to_vec(), strs(&w[2]));
    }
}

fn econ_of(v: &Value) -> Option<Econ> {
    if v.is_null() {
        return None;
    }
    Some(Econ { mat: v["mat"].as_f64().unwrap(), fuel: v["fuel"].as_f64().unwrap() })
}

fn sit_of(v: &Value) -> Situation {
    let n = |k: &str| v[k].as_f64().unwrap_or(0.0);
    Situation {
        time: n("time"),
        reserve: v["reserve"].as_f64(),
        foe_air: n("foeAir"),
        foe_armour: n("foeArmour"),
        foe_ships: n("foeShips"),
        mine: 0.0,
    }
}

fn res_json(r: &TechResult) -> Value {
    match r {
        Ok(()) => Value::Bool(true),
        Err(s) => Value::String(s.clone()),
    }
}

fn start_of(v: &Value) -> Start {
    match v {
        Value::String(s) => Start::from_name(s),
        Value::Array(_) => Start::List(strs(v)),
        _ => panic!("start {v}"),
    }
}

fn snap_of(v: &Value) -> Snapshot {
    Snapshot {
        side: v["side"].as_u64().unwrap() as u8,
        mode: Mode::from_name(v["mode"].as_str().unwrap_or("list")),
        done: strs(&v["done"]),
        current: if v["current"].is_null() {
            None
        } else {
            Some((
                v["current"]["id"].as_str().unwrap().into(),
                v["current"]["t"].as_f64().unwrap(),
                v["current"]["time"].as_f64().unwrap(),
            ))
        },
        clock: v["clock"].as_f64().unwrap(),
    }
}

#[test]
fn scripts_replay() {
    let g = Golden::load("war/techtree.json");
    let mut acc = Acc::new("techtree scripts", Tol::EXACT);
    let mut ops = 0;
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("script.")) {
        let name = c["name"].as_str().unwrap();
        let side = c["input"]["side"].as_u64().unwrap() as u8;
        let mut t = Tech::new(side, start_of(&c["input"]["start"]));
        let mut snaps: Vec<Snapshot> = Vec::new();
        for (i, s) in c["output"]["steps"].as_array().unwrap().iter().enumerate() {
            ops += 1;
            let at = |k: &str| format!("{name} step {i} {} {k}", s["op"]);
            let out = &s["out"];
            match s["op"].as_str().unwrap() {
                "research" => {
                    let mut e = econ_of(&s["econ"]);
                    let r = t.research(s["id"].as_str().unwrap(), e.as_mut());
                    acc.eq(res_json(&r), out["r"].clone(), || at("r"));
                    acc.eq(e, econ_of(&out["econ"]), || at("econ"));
                }
                "cancel" => {
                    let mut e = econ_of(&s["econ"]);
                    let r = t.cancel(e.as_mut());
                    acc.eq(res_json(&r), out["r"].clone(), || at("r"));
                    acc.eq(e, econ_of(&out["econ"]), || at("econ"));
                }
                "update" => {
                    let r = t.update(s["dt"].as_f64().unwrap());
                    acc.eq(r.map(String::from), out["r"].as_str().map(String::from), || at("r"));
                }
                "can" => {
                    let e = econ_of(&s["econ"]);
                    let r = t.can_research(s["id"].as_str().unwrap(), e.as_ref());
                    acc.eq(res_json(&r), out["r"].clone(), || at("r"));
                }
                "available" => {
                    let e = econ_of(&s["econ"]);
                    acc.eq(t.available(e.as_ref()).iter().map(|s| s.to_string()).collect(), strs(&out["r"]), || {
                        at("r")
                    });
                }
                "gate" => {
                    let key = s["key"].as_str().unwrap();
                    acc.eq(t.allows(key), out["allows"].as_bool().unwrap(), || at("allows"));
                    acc.eq(unit_allowed(Some(&t), key), out["unit"].as_bool().unwrap(), || at("unit"));
                    acc.eq(gate_msg(Some(&t), key), out["msg"].as_str().unwrap().to_string(), || at("msg"));
                    acc.eq(t.need_for(key).map(|n| n.id.to_string()), out["need"].as_str().map(String::from), || {
                        at("need")
                    });
                }
                "mod" => {
                    let key = s["key"].as_str().unwrap();
                    let v = t.mod_value(key);
                    acc.num(t.mod_of(key), out["r"].as_f64().unwrap(), || at("mod"));
                    acc.num(v, out["r"].as_f64().unwrap(), || at("mod_value"));
                }
                "unlocked" => {
                    acc.eq(t.unlocked("units").iter().map(|s| s.to_string()).collect(), strs(&out["units"]), || {
                        at("u")
                    });
                    acc.eq(
                        t.unlocked("abilities").iter().map(|s| s.to_string()).collect(),
                        strs(&out["abilities"]),
                        || at("a"),
                    );
                }
                "plan" => {
                    let sit = sit_of(&s["sit"]);
                    let d = s["doctrine"].as_str().unwrap();
                    let p = ai_research_plan(Some(&t), &sit, d);
                    let w = &out["plan"];
                    acc.eq(p.as_ref().map(|p| p.id.to_string()), w["id"].as_str().map(String::from), || at("plan.id"));
                    if let Some(p) = &p {
                        acc.num(p.mat, w["mat"].as_f64().unwrap(), || at("plan.mat"));
                        acc.num(p.fuel, w["fuel"].as_f64().unwrap(), || at("plan.fuel"));
                    }
                    let e = econ_of(&s["econ"]).unwrap();
                    acc.eq(
                        ai_pick_research(Some(&t), &e, &sit, d).map(String::from),
                        out["pick"].as_str().map(String::from),
                        || at("pick"),
                    );
                }
                "snapshot" => {
                    let sn = t.snapshot();
                    acc.eq(sn.clone(), snap_of(&out["r"]), || at("snapshot"));
                    snaps.push(sn);
                }
                "restore" => {
                    let j = s["snap"].as_u64().unwrap() as usize;
                    t.restore(&snaps[j].clone());
                }
                "reset" => {
                    let st = s["start"].as_str().map(Start::from_name);
                    t.reset(st.as_ref());
                }
                "state" => {}
                o => panic!("op {o}"),
            }
            // the whole state after every operation
            let w = &s["state"];
            acc.eq(t.done.iter().map(|s| s.to_string()).collect(), strs(&w["done"]), || at("done"));
            acc.eq(t.mode.name(), w["mode"].as_str().unwrap(), || at("mode"));
            acc.num(t.clock, w["clock"].as_f64().unwrap(), || at("clock"));
            acc.num(t.progress(), w["progress"].as_f64().unwrap(), || at("progress"));
            acc.num(t.remaining(), w["remaining"].as_f64().unwrap(), || at("remaining"));
            acc.eq(t.log.len() as u64, w["log"].as_u64().unwrap(), || at("log"));
            match (&t.current, &w["current"]) {
                (None, Value::Null) => acc.eq(true, true, || at("current")),
                (Some(c), v) if !v.is_null() => {
                    acc.eq(c.id, v["id"].as_str().unwrap(), || at("current.id"));
                    acc.num(c.t, v["t"].as_f64().unwrap(), || at("current.t"));
                    acc.num(c.time, v["time"].as_f64().unwrap(), || at("current.time"));
                }
                _ => acc.eq(format!("{:?}", t.current), w["current"].to_string(), || at("current")),
            }
            if let (Some(l), v) = (t.log.last(), &w["last"])
                && !v.is_null()
            {
                acc.eq(l.e, v["e"].as_str().unwrap(), || at("last.e"));
                acc.eq(l.id, v["id"].as_str().unwrap(), || at("last.id"));
                acc.num(l.t, v["t"].as_f64().unwrap(), || at("last.t"));
            }
        }
    }
    println!("{ops} operations");
    assert!(acc.report());
}

#[test]
fn start_from_query_matches() {
    let g = Golden::load("war/techtree.json");
    for row in g.case("query")["output"]["rows"].as_array().unwrap() {
        let side = row["side"].as_u64().unwrap() as u8;
        let params: Option<Vec<(String, String)>> = row["params"].as_array().map(|a| {
            a.iter().map(|p| (p[0].as_str().unwrap().to_string(), p[1].as_str().unwrap().to_string())).collect()
        });
        let pr: Option<Vec<(&str, &str)>> =
            params.as_ref().map(|v| v.iter().map(|p| (p.0.as_str(), p.1.as_str())).collect());
        let got = tech_start_from_query(pr.as_deref(), side);
        assert_eq!(got, start_of(&row["r"]), "query {} side {side}", row["q"]);
    }
}
