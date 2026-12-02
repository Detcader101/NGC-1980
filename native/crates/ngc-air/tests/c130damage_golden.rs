//! ngc-air's C-130 damage model against the JS: native/golden/air/c130damage.json (exporter
//! tools/golden/air/c130damage.mjs). Every record is one call of the model from its recorded state (and the sim's
//! fields it reads and writes, and its generator's state); the test compares the state after it, the sim's fields,
//! the result and the generator. `cargo test -p ngc-air --test c130damage_golden -- --nocapture`
#![recursion_limit = "256"]

use ngc_air::c130::{C130, Cond, Dm, Fire};
use ngc_air::c130damage::{C130Damage, C130DmgEvent, HydGauge, OilGauge};
use ngc_core::damagecore::HitAt;
use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use serde_json::json;

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn b4(v: &Value) -> [bool; 4] {
    let a = v.as_array().unwrap();
    let t = |x: &Value| x.as_bool().unwrap_or_else(|| f64_of(x) != 0.0);
    [t(&a[0]), t(&a[1]), t(&a[2]), t(&a[3])]
}
fn f4(v: &Value) -> [f64; 4] {
    let a = f64s(v);
    [a[0], a[1], a[2], a[3]]
}
fn f3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}
fn cond_name(c: Cond) -> &'static str {
    match c {
        Cond::Feather => "feather",
        Cond::Airstart => "airstart",
        Cond::Stop => "stop",
        Cond::Run => "run",
    }
}
fn fire_json(f: Fire) -> Value {
    match f {
        Fire::No => json!(false),
        Fire::Burning => json!(true),
        Fire::Out => json!("out"),
    }
}
fn ev_json(e: &C130DmgEvent) -> Value {
    match e {
        C130DmgEvent::Hit(p) => json!({ "e": "hit", "part": p }),
        C130DmgEvent::Fire(k) => json!({ "e": "fire", "k": k }),
        C130DmgEvent::FireOut(k) => json!({ "e": "fireOut", "k": k }),
        C130DmgEvent::Seized(k) => json!({ "e": "seized", "k": k }),
    }
}
fn ev_of(v: &Value) -> C130DmgEvent {
    let k = || v["k"].as_u64().unwrap() as usize;
    match v["e"].as_str().unwrap() {
        "hit" => C130DmgEvent::Hit(v["part"].as_str().unwrap().into()),
        "fire" => C130DmgEvent::Fire(k()),
        "fireOut" => C130DmgEvent::FireOut(k()),
        "seized" => C130DmgEvent::Seized(k()),
        e => panic!("event {e}"),
    }
}
fn dm_json(d: &Option<Dm>) -> Value {
    match d {
        None => Value::Null,
        Some(d) => {
            json!({ "prop": d.prop, "rate": d.rate, "auth": d.auth, "flapRate": d.flap_rate, "gearRate": d.gear_rate,
            "rampRate": d.ramp_rate, "brakes": d.brakes, "steer": d.steer, "drag": d.drag })
        }
    }
}
fn dm_of(v: &Value) -> Option<Dm> {
    if v.is_null() {
        return None;
    }
    Some(Dm {
        prop: f4(&v["prop"]),
        rate: f64_of(&v["rate"]),
        auth: f64_of(&v["auth"]),
        flap_rate: f64_of(&v["flapRate"]),
        gear_rate: f64_of(&v["gearRate"]),
        ramp_rate: f64_of(&v["rampRate"]),
        brakes: f64_of(&v["brakes"]),
        steer: v["steer"].as_bool().unwrap(),
        drag: f64_of(&v["drag"]),
    })
}

/// The model's state and the sim's fields in the exporter's shapes (`dState`, `sState`).
fn d_json(d: &C130Damage, rng: &Mulberry32) -> Value {
    json!({
        "hp": d.c.hp, "fire": d.fire.map(|f| if f { 1 } else { 0 }), "fireT": d.fire_t, "bottles": d.bottles, "oilQ": d.oil_q, "oilLeak": d.oil_leak,
        "hydP": d.hyd_p, "hydQ": d.hyd_q, "gen": d.gens, "leak": d.leak, "leakL": d.leak_l, "leakR": d.leak_r, "crew": d.crew,
        "events": d.events.iter().map(ev_json).collect::<Vec<_>>(), "lit": d.lit, "mods": dm_json(&d.mods), "apOk": d.ap_ok,
        "last": d.c.last.map(|i| d.c.table[i].id.clone()), "rng": rng.state(),
    })
}
fn s_json(s: &C130, d: &C130Damage) -> Value {
    json!({
        "eng": (0..4).map(|k| { let e = &s.eng[k]; let g = d.gauges[k];
            json!({ "cond": cond_name(e.cond), "run": e.run, "N": e.n, "fire": fire_json(e.fire), "hp": e.hp, "firePulled": d.fire_pulled[k],
                "oilK": g.map(|g| g.oil_k), "oilHot": g.map(|g| g.oil_hot), "oilQf": g.map(|g| g.oil_qf) }) }).collect::<Vec<_>>(),
        "fuel": s.fuel, "onGround": s.on_ground, "flap": s.flap, "flapSel": s.flap_sel, "gear": s.gear, "gearCmd": s.gear_cmd,
        "ramp": s.ramp, "rampCmd": s.ramp_cmd, "dm": dm_json(&s.dm),
        "hydGauge": d.hyd_gauge.map(|h| json!({ "UTILITY": h.utility, "BOOSTER": h.booster, "AUX": h.aux, "BRAKES": h.brakes, "EMER BRK": h.emer_brk, "RUDDER": h.rudder })),
    })
}

fn load(s: &Value) -> (C130Damage, C130, Mulberry32) {
    let dv = &s["D"];
    let sv = &s["S"];
    let mut d = C130Damage::new();
    d.c.hp = f64s(&dv["hp"]);
    d.fire = b4(&dv["fire"]);
    d.fire_t = f4(&dv["fireT"]);
    d.bottles = f64_of(&dv["bottles"]);
    d.oil_q = f4(&dv["oilQ"]);
    d.oil_leak = f4(&dv["oilLeak"]);
    d.hyd_p = f3(&dv["hydP"]);
    d.hyd_q = f3(&dv["hydQ"]);
    d.gens = b4(&dv["gen"]);
    d.leak = f64_of(&dv["leak"]);
    d.leak_l = opt(&dv["leakL"]);
    d.leak_r = opt(&dv["leakR"]);
    d.crew = f4(&dv["crew"]);
    d.events = dv["events"].as_array().unwrap().iter().map(ev_of).collect();
    d.lit = dv["lit"].as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect();
    d.mods = dm_of(&dv["mods"]);
    d.ap_ok = dv["apOk"].as_bool().unwrap();
    d.c.last = dv["last"].as_str().map(|id| d.c.index(id).unwrap());
    let mut a = C130::new(9.80665);
    for (k, e) in sv["eng"].as_array().unwrap().iter().enumerate() {
        let x = &mut a.eng[k];
        x.cond = Cond::parse(e["cond"].as_str().unwrap()).unwrap();
        x.run = e["run"].as_bool().unwrap();
        x.n = f64_of(&e["N"]);
        x.fire = match &e["fire"] {
            Value::Bool(false) => Fire::No,
            Value::Bool(true) => Fire::Burning,
            Value::String(s) if s == "out" => Fire::Out,
            f => panic!("fire {f}"),
        };
        x.hp = f64_of(&e["hp"]);
        d.fire_pulled[k] = e["firePulled"].as_bool();
        d.gauges[k] = opt(&e["oilK"]).map(|ok| OilGauge {
            oil_k: ok,
            oil_hot: f64_of(&e["oilHot"]),
            oil_qf: f64_of(&e["oilQf"]),
        });
    }
    a.fuel = f64_of(&sv["fuel"]);
    a.on_ground = sv["onGround"].as_bool().unwrap();
    a.flap = f64_of(&sv["flap"]);
    a.flap_sel = f64_of(&sv["flapSel"]);
    a.gear = f64_of(&sv["gear"]);
    a.gear_cmd = f64_of(&sv["gearCmd"]);
    a.ramp = f64_of(&sv["ramp"]);
    a.ramp_cmd = f64_of(&sv["rampCmd"]);
    a.dm = dm_of(&sv["dm"]);
    let h = &sv["hydGauge"];
    d.hyd_gauge = if h.is_object() {
        Some(HydGauge {
            utility: f64_of(&h["UTILITY"]),
            booster: f64_of(&h["BOOSTER"]),
            aux: f64_of(&h["AUX"]),
            brakes: f64_of(&h["BRAKES"]),
            emer_brk: f64_of(&h["EMER BRK"]),
            rudder: f64_of(&h["RUDDER"]),
        })
    } else {
        None
    };
    let rng = Mulberry32::new(dv["rng"].as_u64().unwrap() as u32);
    (d, a, rng)
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/c130damage.json");
    let mut acc = Acc::new("c130damage (state, sim fields, results, generator)", Tol::DEFAULT);
    let mut n = 0;
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = c["fn"].as_str().unwrap();
            let at = format!("{name}#{k} {f}");
            let (mut d, mut s, mut r) = load(&c["before"]);
            let a = c["args"].as_array().unwrap();
            let ret = match f {
                "hit" => {
                    let part = match a.get(1) {
                        None | Some(Value::Null) => HitAt::Weight,
                        Some(Value::String(id)) => HitAt::Id(id),
                        Some(p) => HitAt::Point(f3(p)),
                    };
                    json!(d.hit(f64_of(&a[0]), part, &mut r))
                }
                "ignite" => {
                    d.ignite(a[0].as_u64().unwrap() as usize);
                    Value::Null
                }
                "pullFire" => json!(d.pull_fire(a[0].as_u64().unwrap() as usize, &mut s, &mut r)),
                "update" => {
                    let ev = d.update(f64_of(&a[0]), &mut s, &mut r);
                    Value::Array(ev.iter().map(ev_json).collect())
                }
                "aiCrew" => {
                    let delay = a.get(2).map_or(3.0, f64_of);
                    let did = d.ai_crew(f64_of(&a[0]), &mut s, delay, &mut r);
                    Value::Array(did.iter().map(|(k, w)| json!({ "k": k, "what": w })).collect())
                }
                "repair" => {
                    d.repair(a.first().map_or(1.0, f64_of));
                    Value::Null
                }
                "reset" => {
                    d.reset();
                    Value::Null
                }
                "clearSim" => {
                    d.clear_sim(&mut s);
                    Value::Null
                }
                "damaged" => json!(d.damaged()),
                "critical" => json!(d.critical()),
                o => panic!("fn {o}"),
            };
            acc.json(&ret, &c["ret"], &format!("{at} ret"));
            acc.json(&d_json(&d, &r), &c["after"]["D"], &format!("{at} D"));
            acc.json(&s_json(&s, &d), &c["after"]["S"], &format!("{at} S"));
        }
    }
    println!("{n} recorded calls");
    assert!(acc.report(), "c130damage differs from the JS");
}
