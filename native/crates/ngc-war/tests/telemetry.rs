//! sim/telemetry.js against the JS: native/golden/war/telemetry.json (tools/golden/war/telemetry.mjs); and the first
//! half of tools/telemetrybench.mjs (the synthetic war; the second half drives the live air war: later).
mod common;

use common::Acc;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::telemetry::{
    BySide, Event, Sample, TGround, TIsland, TShip, TStruct, TUnit, Telemetry, WarView, fun, judge, leads, strength,
};

fn unit(v: &Value) -> TUnit {
    TUnit {
        uid: v["uid"].as_u64().unwrap(),
        ty: v["ty"].as_str().unwrap().into(),
        side: v["side"].as_u64().unwrap() as u8,
        dead: v["dead"].as_bool().unwrap(),
        dying: v["dying"].as_bool().unwrap(),
        gone: v["gone"].as_bool().unwrap(),
        recovered: v["recovered"].as_bool().unwrap(),
        stowed: v["stowed"].as_bool().unwrap(),
        hp: v["hp"].as_f64().unwrap(),
        p: v["p"].as_bool().unwrap(),
        dims: v["dims"].as_bool().unwrap(),
        sinking: v["sinking"].as_f64(),
        ground: v["ground"].as_bool().unwrap(),
    }
}

fn ship(v: &Value) -> Option<TShip> {
    if v.is_null() {
        return None;
    }
    Some(TShip { hp: v["hp"].as_f64().unwrap(), hp_max: v["hpMax"].as_f64().unwrap(), sinking: v["sinking"].as_f64() })
}

fn view(v: &Value) -> WarView {
    WarView {
        time: v["time"].as_f64().unwrap(),
        units: v["units"].as_array().unwrap().iter().map(unit).collect(),
        ground: v["ground"].as_array().map(|a| {
            a.iter()
                .map(|g| TGround {
                    id: g["id"].as_u64().unwrap(),
                    alive: g["alive"].as_bool().unwrap(),
                    side: g["side"].as_u64().unwrap() as u8,
                    kind: g["kind"].as_str().unwrap().into(),
                    able: g["able"].as_bool().unwrap(),
                    vehicle: g["vehicle"].as_bool().unwrap(),
                })
                .collect()
        }),
        islands: v["islands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| TIsland {
                name: i["name"].as_str().unwrap().into(),
                kind: i["kind"].as_str().unwrap().into(),
                owner: i["owner"].as_u64().unwrap() as u8,
                structs: i["structs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| TStruct {
                        uid: s["uid"].as_u64().unwrap(),
                        kind: s["kind"].as_str().unwrap().into(),
                        dead: s["dead"].as_bool().unwrap(),
                        side: s["side"].as_u64().unwrap() as u8,
                        building: s["building"].as_f64().unwrap(),
                    })
                    .collect(),
            })
            .collect(),
        proj: v["proj"].as_array().unwrap().iter().map(|p| p.as_u64().unwrap()).collect(),
        p_mat: v["pMat"].as_f64().unwrap(),
        p_fuel: v["pFuel"].as_f64().unwrap(),
        e_mat: v["eMat"].as_f64().unwrap(),
        e_bship: v["eBship"].as_f64().unwrap(),
        carrier: ship(&v["carrier"]),
        enemy_carrier: ship(&v["enemyCarrier"]),
        battleship: ship(&v["battleship"]),
        over: if v["over"].is_null() {
            None
        } else {
            Some((v["over"]["result"].as_str().unwrap().into(), v["over"]["why"].as_str().unwrap_or("").into()))
        },
    }
}

fn sample_eq(acc: &mut Acc, s: &Sample, w: &Value, at: &str) {
    let own = f64s(&w["own"]);
    for k in 0..3 {
        acc.num(s.own[k], own[k], || format!("{at} own[{k}]"));
    }
    for (k, v) in [
        ("t", s.t),
        ("s1", s.s1),
        ("s2", s.s2),
        ("m1", s.m1),
        ("m2", s.m2),
        ("f1", s.f1),
        ("c1", s.c1),
        ("c2", s.c2),
        ("g1", s.g1),
        ("g2", s.g2),
        ("a1", s.a1),
        ("a2", s.a2),
        ("bs", s.bs),
        ("bsb", s.bsb),
    ] {
        acc.val(v, &w[k], || format!("{at} {k}"));
    }
}

fn by_side_json(b: &BySide) -> Value {
    let mut o = serde_json::Map::new();
    for (side, c) in &b.0 {
        let mut m = serde_json::Map::new();
        for (k, v) in c {
            m.insert(k.clone(), serde_json::json!(v));
        }
        o.insert(side.to_string(), Value::Object(m));
    }
    Value::Object(o)
}

fn norm(v: &Value) -> Value {
    // numbers as f64 so 1 and 1.0 compare equal
    match v {
        Value::Number(n) => serde_json::json!(n.as_f64().unwrap()),
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), norm(v))).collect()),
        v => v.clone(),
    }
}

fn event_json(e: &Event) -> Value {
    match e {
        Event::Owner { t, isl, kind, from, to } => {
            serde_json::json!({ "t": t, "e": "owner", "I": isl, "kind": kind, "from": *from as f64, "to": *to as f64 })
        }
        Event::Lost { t, side, ty } => serde_json::json!({ "t": t, "e": "lost", "side": *side as f64, "type": ty }),
    }
}

#[test]
fn synthetic_wars_replay() {
    let g = Golden::load("war/telemetry.json");
    let mut acc = Acc::new("telemetry", Tol::DEFAULT);
    let mut ex = Acc::new("telemetry strength (EXACT)", Tol::EXACT);
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("war.")) {
        let name = c["name"].as_str().unwrap();
        let mut t = Telemetry::new(c["input"]["every"].as_f64());
        let mut last = WarView::default();
        for (i, s) in c["output"]["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {i}");
            for call in s["calls"].as_array().unwrap() {
                let time = call["time"].as_f64().unwrap();
                match call["c"].as_str().unwrap() {
                    "owner" => t.on_owner(
                        time,
                        call["name"].as_str().unwrap(),
                        call["kind"].as_str().unwrap(),
                        call["was"].as_u64().unwrap() as u8,
                        call["owner"].as_u64().unwrap() as u8,
                    ),
                    "decision" => {
                        let extra = call["extra"]
                            .as_object()
                            .unwrap()
                            .iter()
                            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                            .collect();
                        t.decision(time, call["side"].as_u64().unwrap() as u8, call["what"].as_str().unwrap(), extra)
                    }
                    o => panic!("{o}"),
                }
            }
            let v = view(&s["view"]);
            let gone: Vec<TUnit> = s["gone"].as_array().unwrap().iter().map(unit).collect();
            ex.num(strength(&v, 1), s["s1"].as_f64().unwrap(), || format!("{at} s1"));
            ex.num(strength(&v, 2), s["s2"].as_f64().unwrap(), || format!("{at} s2"));
            t.sample(&v, &gone);
            let w = &s["T"];
            acc.eq(t.samples.len() as u64, w["samples"].as_u64().unwrap(), || format!("{at} samples"));
            if let Some(sm) = t.samples.last() {
                sample_eq(&mut acc, sm, &w["sample"], &at);
            }
            acc.eq(Value::Array(t.events.iter().map(event_json).collect()), norm(&w["events"]), || {
                format!("{at} events")
            });
            acc.eq(norm(&by_side_json(&t.built)), norm(&w["built"]), || format!("{at} built"));
            acc.eq(norm(&by_side_json(&t.lost)), norm(&w["lost"]), || format!("{at} lost"));
            let mins: Vec<Value> = t
                .minute
                .iter()
                .map(|m| serde_json::json!({ "m": m.m, "shots": m.shots, "lost": m.lost, "caps": m.caps, "kills": m.kills }))
                .collect();
            acc.eq(Value::Array(mins), norm(&w["minute"]), || format!("{at} minute"));
            let f = &w["first"];
            acc.eq(t.first.shot, f["shot"].as_f64(), || format!("{at} first.shot"));
            acc.eq(t.first.loss, f["loss"].as_f64(), || format!("{at} first.loss"));
            acc.eq(t.first.capture, f["capture"].as_f64(), || format!("{at} first.capture"));
            acc.num(t.next_t, w["nextT"].as_f64().unwrap(), || format!("{at} nextT"));
            acc.eq(t.decisions.len() as u64, w["decisions"].as_u64().unwrap(), || format!("{at} decisions"));
            acc.eq(t.known.len() as u64, w["known"].as_u64().unwrap(), || format!("{at} known"));
            last = v;
        }
        let r = t.finish(&last, "tmax");
        let f = &c["output"]["finish"];
        acc.num(r.time, f["time"].as_f64().unwrap(), || format!("{name} finish.time"));
        acc.eq(r.winner as u64, f["winner"].as_u64().unwrap(), || format!("{name} winner"));
        acc.eq(r.decisive, f["decisive"].as_bool().unwrap(), || format!("{name} decisive"));
        acc.eq(r.how.as_str(), f["how"].as_str().unwrap(), || format!("{name} how"));
        let fu = r.fun.unwrap();
        for (k, v) in [
            ("leadChanges", fu.lead_changes),
            ("maxDeficit", fu.max_deficit),
            ("decisiveMoments", fu.decisive_moments),
            ("snowball", fu.snowball),
            ("deadMinutes", fu.dead_minutes),
            ("longestLull", fu.longest_lull),
            ("minutesTotal", fu.minutes_total),
        ] {
            acc.val(v, &f[k], || format!("{name} {k}"));
        }
        acc.eq(fu.comeback, f["comeback"].as_bool().unwrap(), || format!("{name} comeback"));
        acc.eq(r.owner.len(), f["owner"].as_array().unwrap().len(), || format!("{name} owner"));
        acc.eq(r.minutes.len(), f["minutes"].as_array().unwrap().len(), || format!("{name} minutes"));
    }
    ex.report();
    assert!(acc.report());
    assert_eq!(ex.bad, 0);
}

#[test]
fn fun_metrics_match() {
    let g = Golden::load("war/telemetry.json");
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("fun.")) {
        let s: Vec<Sample> = c["input"]["samples"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| Sample {
                t: v["t"].as_f64().unwrap(),
                s1: v["s1"].as_f64().unwrap(),
                s2: v["s2"].as_f64().unwrap(),
                ..Default::default()
            })
            .collect();
        let m: Vec<[f64; 4]> = c["input"]["minutes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                let a = f64s(v);
                [a[0], a[1], a[2], a[3]]
            })
            .collect();
        let over = c["input"]["over"]["result"].as_str();
        let o = &c["output"];
        assert_eq!(leads(&s), f64s(&o["leads"]), "{}", c["name"]);
        let w = judge(&s, over);
        assert_eq!(w as u64, o["winner"].as_u64().unwrap(), "{}", c["name"]);
        let f = fun(&s, &m, w);
        match f {
            None => assert!(o["fun"].as_object().unwrap().is_empty()),
            Some(f) => {
                let wf = &o["fun"];
                assert_eq!(f.lead_changes, wf["leadChanges"].as_f64().unwrap(), "{}", c["name"]);
                assert_eq!(f.comeback, wf["comeback"].as_bool().unwrap(), "{}", c["name"]);
                assert_eq!(f.max_deficit, wf["maxDeficit"].as_f64().unwrap(), "{}", c["name"]);
                assert_eq!(f.decisive_moments, wf["decisiveMoments"].as_f64().unwrap(), "{}", c["name"]);
                assert_eq!(f.snowball, wf["snowball"].as_f64().unwrap(), "{}", c["name"]);
                assert_eq!(f.dead_minutes, wf["deadMinutes"].as_f64().unwrap(), "{}", c["name"]);
                assert_eq!(f.longest_lull, wf["longestLull"].as_f64().unwrap(), "{}", c["name"]);
                assert_eq!(f.minutes_total, wf["minutesTotal"].as_f64().unwrap(), "{}", c["name"]);
            }
        }
    }
}

/// tools/telemetrybench.mjs, first half: aircraft can crash and be removed between samples without their HP reaching
/// zero first; immediate crashes counted once; damage counted once; recovery, stowage and ordinary removal excluded.
#[test]
fn telemetrybench_synthetic() {
    let mut w = WarView { p_mat: 0.0, e_mat: 0.0, ..Default::default() };
    let mut t = Telemetry::new(None);
    let unit = |uid| TUnit { uid, ty: "transport".into(), side: 2, hp: 12.0, p: true, ..Default::default() };
    let (crashed, shot, recovered, stowed, gone) = (unit(1), unit(2), unit(3), unit(4), unit(5));
    w.units = vec![crashed.clone(), shot.clone(), recovered.clone(), stowed.clone(), gone.clone()];
    t.sample(&w, &[]);
    assert_eq!(t.built.get(2, "transport"), Some(5.0));
    w.time = 1.0;
    let mut crashed = crashed;
    crashed.dead = true;
    crashed.dying = true;
    w.units.remove(0);
    t.sample(&w, &[crashed]);
    assert_eq!(t.lost.get(2, "transport"), Some(1.0));
    assert_eq!(t.first.loss, Some(1.0));
    assert_eq!(t.events[0], Event::Lost { t: 1.0, side: 2, ty: Some("transport".into()) });
    w.time = 2.0;
    w.units[0].dying = true; // shot
    w.units[0].hp = 0.0;
    t.sample(&w, &[]);
    assert_eq!(t.lost.get(2, "transport"), Some(2.0));
    w.time = 3.0;
    w.units[0].dead = true;
    w.units[1].dead = true; // recovered
    w.units[1].recovered = true;
    w.units[2].dead = true; // stowed
    w.units[2].stowed = true;
    t.sample(&w, &[]);
    let removed = std::mem::take(&mut w.units);
    t.sample(&w, &removed);
    assert_eq!(t.lost.get(2, "transport"), Some(2.0));
    assert_eq!(t.events.len(), 2);
    assert_eq!(t.minute.iter().fold(0.0, |n, m| n + m.lost), 2.0);
    println!(
        "PASS: immediate crashes counted once; damage counted once; recovery, stowage and ordinary removal excluded"
    );
}
