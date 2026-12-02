//! SIM MODE's batch report against the JS: native/golden/war/report.json (tools/golden/war/report.mjs): aggregate()'s
//! summary, renderReport()'s markdown (byte for byte) and deadBranches() on simreportbench's records and 24 random
//! batches; wilson(). Then tools/simreportbench.mjs's assertions, unchanged, on the port.
mod common;

use common::Acc;
use common::jsoncmp::cmp;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::report::{Meta, Node, RunRecord, Sample, StrikeTally, aggregate, dead_branches, render_report, wilson};

fn of(v: &Value) -> Option<f64> {
    v.as_f64()
}
fn pairs(v: &Value) -> Vec<(String, f64)> {
    v.as_array().map_or(Vec::new(), |a| {
        a.iter().map(|p| (p[0].as_str().unwrap().to_string(), p[1].as_f64().unwrap())).collect()
    })
}
fn record(v: &Value) -> RunRecord {
    let s = |k: &str| v[k].as_str().map(String::from);
    if v["failed"].as_bool() == Some(true) {
        return RunRecord { blue: s("blue").unwrap(), red: s("red").unwrap(), failed: true, ..Default::default() };
    }
    let samples = v["samples"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            let o = f64s(&x["own"]);
            Sample {
                t: x["t"].as_f64().unwrap(),
                own: [o[0], o[1], o[2]],
                m1: x["m1"].as_f64().unwrap(),
                m2: x["m2"].as_f64().unwrap(),
                s1: x["s1"].as_f64().unwrap(),
                s2: x["s2"].as_f64().unwrap(),
            }
        })
        .collect();
    let res = |k: &str| {
        v["research"][k].as_array().map_or(Vec::new(), |a| {
            a.iter().map(|p| (p[0].as_str().unwrap().to_string(), p[1].as_f64().unwrap())).collect()
        })
    };
    RunRecord {
        blue: s("blue").unwrap(),
        red: s("red").unwrap(),
        tech: s("tech"),
        etech: s("etech"),
        time: v["time"].as_f64().unwrap(),
        reason: s("reason"),
        winner: v["winner"].as_u64().unwrap() as u8,
        decisive: v["decisive"].as_bool().unwrap(),
        how: s("how").unwrap(),
        lead_changes: of(&v["leadChanges"]),
        comeback: v["comeback"].as_bool().unwrap(),
        decisive_moments: of(&v["decisiveMoments"]),
        snowball: of(&v["snowball"]),
        dead_minutes: v["deadMinutes"].as_f64().unwrap(),
        minutes_total: v["minutesTotal"].as_f64().unwrap(),
        longest_lull: of(&v["longestLull"]),
        samples,
        built: [Vec::new(), pairs(&v["built"]["1"]), pairs(&v["built"]["2"])],
        lost: [Vec::new(), pairs(&v["lost"]["1"]), pairs(&v["lost"]["2"])],
        research: [Vec::new(), res("1"), res("2")],
        first: if v["first"].is_object() {
            Some([of(&v["first"]["shot"]), of(&v["first"]["loss"]), of(&v["first"]["capture"])])
        } else {
            None
        },
        anomalies: v["anomalies"]
            .as_array()
            .map_or(Vec::new(), |a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()),
        speed: of(&v["speed"]),
        strike: v["strike"].as_object().map(|st| StrikeTally {
            sorties: st["sorties"].as_f64().unwrap(),
            bombs: st["bombs"].as_f64().unwrap(),
            lost: st["lost"].as_f64().unwrap(),
            kills: [
                st["kills"]["aa"].as_f64().unwrap(),
                st["kills"]["building"].as_f64().unwrap(),
                st["kills"]["ship"].as_f64().unwrap(),
            ],
        }),
        failed: false,
        sweep: s("sweep"),
    }
}
fn meta(m: &Value) -> Meta {
    let strs =
        |v: &Value| v.as_array().map_or(Vec::new(), |a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect());
    Meta {
        blues: strs(&m["blues"]),
        reds: strs(&m["reds"]),
        tech: m["base"]["tech"].clone(),
        etech: if m["base"]["etech"].is_null() { None } else { Some(m["base"]["etech"].clone()) },
        pilot: m["base"]["pilot"].as_str().unwrap().into(),
        patch: strs(&m["base"]["patch"]),
        tmax: m["tmax"].as_f64().unwrap(),
        wall: m["wall"].as_f64().unwrap(),
        workers: m["workers"].as_f64().unwrap(),
        sim_sec: m["simSec"].as_f64().unwrap(),
        sweep: m["sweep"]["key"].as_str().map(String::from),
    }
}
/// The golden's "NaN" strings as the port's JSON has NaN (null).
fn nan(v: &Value) -> Value {
    match v {
        Value::String(s) if s == "NaN" => Value::Null,
        Value::Array(a) => Value::Array(a.iter().map(nan).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), nan(x))).collect()),
        _ => v.clone(),
    }
}

#[test]
fn report_matches() {
    let g = Golden::load("war/report.json");
    let mut acc = Acc::new("report.mjs: aggregate's summary, deadBranches, wilson", Tol::EXACT);
    let (mut reports, mut bad) = (0, Vec::new());
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let o = &c["output"];
        if name == "wilson" {
            for w in o["wilson"].as_array().unwrap() {
                let r = wilson(w["k"].as_f64().unwrap(), w["n"].as_f64().unwrap(), w["z"].as_f64().unwrap());
                let want = f64s(&w["w"]);
                acc.num(r[0], want[0], || format!("wilson {w}"));
                acc.num(r[1], want[1], || format!("wilson {w}"));
            }
            continue;
        }
        let i = &c["input"];
        let recs: Vec<RunRecord> = i["recs"].as_array().unwrap().iter().map(record).collect();
        let m = meta(&i["meta"]);
        let tech: Vec<Node> = ngc_war::techtree::TECH
            .iter()
            .map(|n| Node { id: n.id.into(), name: n.name.into(), side: n.side, tier: n.tier })
            .collect();
        let never =
            dead_branches(&recs, i["meta"]["base"]["tech"].as_str(), i["meta"]["base"]["etech"].as_str(), &tech);
        let nj: Vec<Value> = never
            .iter()
            .map(|(s, id, nm, t)| serde_json::json!({ "side": s, "id": id, "name": nm, "tier": t }))
            .collect();
        cmp(&mut acc, &Value::Array(nj), &o["never"], &format!("{name} never"));
        let mut sm = aggregate(&recs, &m);
        if i["techNever"].as_bool() == Some(true) {
            sm.tech_never = Some(never.iter().map(|(s, id, nm, _)| (*s, id.clone(), nm.clone())).collect());
        }
        let want = nan(&o["summary"]);
        for k in ["meta", "cells", "overall", "research", "contrib", "dominant"] {
            cmp(&mut acc, &sm.json[k], &want[k], &format!("{name} {k}"));
        }
        let rep = render_report(&sm);
        reports += 1;
        if rep != o["report"].as_str().unwrap() {
            let w = o["report"].as_str().unwrap();
            let line = rep.lines().zip(w.lines()).position(|(a, b)| a != b).unwrap_or(0);
            bad.push(format!(
                "{name}: the report differs at line {line}:\n  port {:?}\n  JS   {:?}",
                rep.lines().nth(line),
                w.lines().nth(line)
            ));
        }
    }
    println!("{reports} reports compared byte for byte");
    for b in bad.iter().take(10) {
        println!("{b}");
    }
    assert!(acc.report());
    assert!(bad.is_empty());
}

/// tools/simreportbench.mjs, unchanged: reporting preserves the verdict and the event metrics measured before the
/// samples were thinned.
#[test]
fn simreportbench() {
    let g = Golden::load("war/report.json");
    let c = g.cases().find(|c| c["name"] == "bench").unwrap().clone();
    let recs: Vec<RunRecord> = c["input"]["recs"].as_array().unwrap().iter().map(record).collect();
    let before = recs.clone();
    let m = meta(&c["input"]["meta"]);
    let s = aggregate(&recs, &m);
    assert_eq!(recs, before, "aggregation does not rewrite the run");
    assert_eq!(s.json["overall"]["red"], 1.0, "the full-timeline winner survives thinning");
    assert_eq!(s.json["overall"]["fun"]["leadChanges"], 3.0);
    assert_eq!(s.json["overall"]["fun"]["comebackRate"], 1.0);
    assert_eq!(s.json["overall"]["fun"]["decisiveMoments"], 2.0);
    assert_eq!(s.json["meta"]["failed"], 2, "both simulation and worker errors are counted");
    assert_eq!(s.json["overall"]["n"], 1.0, "errors do not enter outcome rates");
    let reaper = [Node { id: "e.reaper".into(), name: "REAPER".into(), side: 2, tier: 1 }];
    let mut err = recs[0].clone();
    err.reason = Some("error".into());
    assert!(dead_branches(&[err], Some("default"), None, &reaper).is_empty());
    let report = render_report(&s);
    assert!(report.contains("timeout (runaway ahead)"));
    assert!(report.contains("does not establish balance"));
    assert!(!report.contains("none: no doctrine beats every opponent"));
    println!("11/11 simulation report checks pass");
}
