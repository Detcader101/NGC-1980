//! ngc-air's SR-71 damage model against the JS: native/golden/air/sr71damage.json (exporter
//! tools/golden/air/sr71damage.mjs). The parts' hit zones built from sr71geo's numbers (`ngc_models_air::sr71geo`)
//! against the JS's; every recorded call of the model from its state (the sim's fields it reads and writes, the
//! generator's state), compared after. `cargo test -p ngc-air --test sr71damage_golden -- --nocapture`
#![recursion_limit = "256"]

use ngc_air::sr71::{Dm, Sr71};
use ngc_air::sr71damage::{SR71_ANNUNC, Sr71Damage, Sr71DmgEvent, Sr71Geo, Sr71Mods, sr71_parts};
use ngc_core::damagecore::HitAt;
use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_models_air::sr71geo::G;
use serde_json::json;

/// sr71geo.js's numbers, from the model crate's port.
pub fn geo() -> Sr71Geo {
    Sr71Geo {
        nac_bl: G::NAC_BL,
        nac_y: G::NAC_Y,
        nac_tilt: G::NAC_TILT,
        x_cg: G::X_CG,
        y_cg: G::Y_CG,
        chute_x: G::CHUTE_X,
    }
}
fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn b2(v: &Value) -> [bool; 2] {
    let a = v.as_array().unwrap();
    let t = |x: &Value| x.as_bool().unwrap_or_else(|| f64_of(x) != 0.0);
    [t(&a[0]), t(&a[1])]
}
fn f2(v: &Value) -> [f64; 2] {
    let a = f64s(v);
    [a[0], a[1]]
}
fn f4(v: &Value) -> [f64; 4] {
    let a = f64s(v);
    [a[0], a[1], a[2], a[3]]
}
fn ev_json(e: &Sr71DmgEvent) -> Value {
    match e {
        Sr71DmgEvent::Hit(p) => json!({ "e": "hit", "part": p }),
        Sr71DmgEvent::Fire(k) => json!({ "e": "fire", "k": k }),
        Sr71DmgEvent::FireOut(k) => json!({ "e": "fireOut", "k": k }),
        Sr71DmgEvent::Flameout(k, s) => {
            json!({ "e": "flameout", "k": k, "why": if *s { "shutoff" } else { "damage" } })
        }
        Sr71DmgEvent::Shutoff(k) => json!({ "e": "shutoff", "k": k }),
        Sr71DmgEvent::ShutoffOpen(k) => json!({ "e": "shutoffOpen", "k": k }),
        Sr71DmgEvent::ApOff => json!({ "e": "apOff" }),
        Sr71DmgEvent::AnsFail => json!({ "e": "ansFail" }),
    }
}
fn ev_of(v: &Value) -> Sr71DmgEvent {
    let k = || v["k"].as_u64().unwrap() as usize;
    match v["e"].as_str().unwrap() {
        "hit" => Sr71DmgEvent::Hit(v["part"].as_str().unwrap().into()),
        "fire" => Sr71DmgEvent::Fire(k()),
        "fireOut" => Sr71DmgEvent::FireOut(k()),
        "flameout" => Sr71DmgEvent::Flameout(k(), v["why"] == "shutoff"),
        "shutoff" => Sr71DmgEvent::Shutoff(k()),
        "shutoffOpen" => Sr71DmgEvent::ShutoffOpen(k()),
        "apOff" => Sr71DmgEvent::ApOff,
        "ansFail" => Sr71DmgEvent::AnsFail,
        e => panic!("event {e}"),
    }
}
fn dm_json(d: &Dm) -> serde_json::Map<String, Value> {
    let v = json!({ "thrust": d.thrust, "egt": d.egt, "unstartHz": d.unstart_hz, "spikeStuck": d.spike_stuck, "noRestart": d.no_restart,
        "rate": d.rate, "gearRate": d.gear_rate, "gearTol": d.gear_tol, "chuteBad": d.chute_bad, "brakes": d.brakes, "steer": d.steer, "drag": d.drag });
    v.as_object().unwrap().clone()
}
fn mods_json(m: &Sr71Mods) -> Value {
    let mut o = dm_json(&m.dm);
    for (k, v) in [
        ("reconK", json!(m.recon_k)),
        ("navErr", json!(m.nav_err)),
        ("bus", json!(m.bus)),
        ("power", json!(m.power)),
        ("apOk", json!(m.ap_ok)),
        ("ansOk", json!(m.ans_ok)),
        ("oil", json!(m.oil)),
        ("hydP", json!(m.hyd_p)),
    ] {
        o.insert(k.into(), v);
    }
    Value::Object(o)
}
fn dm_of(v: &Value) -> Dm {
    let bb = |x: &Value| b2(x);
    Dm {
        thrust: f2(&v["thrust"]),
        egt: f2(&v["egt"]),
        unstart_hz: f2(&v["unstartHz"]),
        spike_stuck: bb(&v["spikeStuck"]),
        no_restart: bb(&v["noRestart"]),
        rate: f64_of(&v["rate"]),
        gear_rate: f64_of(&v["gearRate"]),
        gear_tol: f64_of(&v["gearTol"]),
        chute_bad: v["chuteBad"].as_bool().unwrap(),
        brakes: f64_of(&v["brakes"]),
        steer: v["steer"].as_bool().unwrap(),
        drag: f64_of(&v["drag"]),
    }
}
fn d_json(d: &Sr71Damage, r: &Mulberry32) -> Value {
    json!({
        "hp": d.c.hp, "fire": d.fire.map(|f| if f { 1 } else { 0 }), "fireT": d.fire_t, "shutoff": d.shutoff, "hydQ": d.hyd_q, "hydP": d.hyd_p,
        "ln2": d.ln2, "tankP": d.tank_p, "gen": d.gens, "batt": d.batt, "cabinAlt": d.cabin_alt, "oil": d.oil, "derich": d.derich,
        "events": d.events.iter().map(ev_json).collect::<Vec<_>>(), "mods": d.mods.as_ref().map(mods_json), "caution": d.caution,
        "warning": d.warning, "cautionAck": d.caution_ack, "warningAck": d.warning_ack, "lit": d.lit, "leak": d.leak, "key": d.key,
        "warn": d.warn_mem, "last": d.c.last.map(|i| d.c.table[i].id.clone()), "rng": r.state(),
    })
}
fn s_json(a: &Sr71, d: &Sr71Damage, rec: &Value) -> Value {
    // the JS's A.dm is the model's mods object (the cockpit's fields included); before the first update the sim's own
    let dm = match (&a.dm, &d.mods) {
        (Some(x), Some(m)) if *x == m.dm => mods_json(m),
        (Some(x), _) => Value::Object(dm_json(x)),
        (None, _) => Value::Null,
    };
    let _ = rec;
    json!({
        "damage": a.damage, "mach": a.mach, "eng": a.eng.iter().map(|e| json!({ "run": e.run, "start": e.start, "n": e.n, "egt": e.egt })).collect::<Vec<_>>(),
        "fuel": a.fuel, "sas": a.sas, "ap": { "on": a.ap.on, "roll": if a.ap.roll_hdg { "hdg" } else { "att" }, "bank": a.ap.bank },
        "altFt": a.alt_ft, "onGround": a.on_ground, "canopy": a.canopy, "gearCmd": a.gear_cmd, "gear": a.gear, "dm": dm,
    })
}
fn load(s: &Value) -> (Sr71Damage, Sr71, Mulberry32) {
    let dv = &s["D"];
    let sv = &s["S"];
    let mut d = Sr71Damage::new(&geo());
    d.c.hp = f64s(&dv["hp"]);
    d.fire = b2(&dv["fire"]);
    d.fire_t = f2(&dv["fireT"]);
    d.shutoff = b2(&dv["shutoff"]);
    d.hyd_q = f4(&dv["hydQ"]);
    d.hyd_p = f4(&dv["hydP"]);
    d.ln2 = f64_of(&dv["ln2"]);
    d.tank_p = f64_of(&dv["tankP"]);
    d.gens = b2(&dv["gen"]);
    d.batt = f64_of(&dv["batt"]);
    d.cabin_alt = f64_of(&dv["cabinAlt"]);
    d.oil = f2(&dv["oil"]);
    d.derich = b2(&dv["derich"]);
    d.events = dv["events"].as_array().unwrap().iter().map(ev_of).collect();
    let m = &dv["mods"];
    d.mods = if m.is_object() {
        Some(Sr71Mods {
            dm: dm_of(m),
            recon_k: f64_of(&m["reconK"]),
            nav_err: opt(&m["navErr"]),
            bus: m["bus"].as_bool().unwrap(),
            power: m["power"].as_bool().unwrap(),
            ap_ok: m["apOk"].as_bool().unwrap(),
            ans_ok: m["ansOk"].as_bool().unwrap(),
            oil: f2(&m["oil"]),
            hyd_p: f4(&m["hydP"]),
        })
    } else {
        None
    };
    d.caution = dv["caution"].as_bool().unwrap();
    d.warning = dv["warning"].as_bool().unwrap();
    d.caution_ack = dv["cautionAck"].as_bool().unwrap();
    d.warning_ack = dv["warningAck"].as_bool().unwrap();
    d.lit = dv["lit"].as_array().unwrap().iter().map(|l| SR71_ANNUNC.iter().find(|a| a.0 == l).unwrap().0).collect();
    d.leak = opt(&dv["leak"]);
    d.key = dv["key"].as_str().map(String::from);
    d.warn_mem = dv["warn"].as_bool();
    d.c.last = dv["last"].as_str().map(|id| d.c.index(id).unwrap());
    let mut a = Sr71::new(9.80665, 1);
    a.damage = opt(&sv["damage"]).unwrap_or(0.0);
    a.mach = f64_of(&sv["mach"]);
    for (k, e) in sv["eng"].as_array().unwrap().iter().enumerate() {
        a.eng[k].run = e["run"].as_bool().unwrap();
        a.eng[k].start = f64_of(&e["start"]);
        a.eng[k].n = f64_of(&e["n"]);
        a.eng[k].egt = f64_of(&e["egt"]);
    }
    a.fuel = f64_of(&sv["fuel"]);
    let sas = sv["sas"].as_array().unwrap();
    a.sas = [sas[0].as_bool().unwrap(), sas[1].as_bool().unwrap(), sas[2].as_bool().unwrap()];
    a.ap.on = sv["ap"]["on"].as_bool().unwrap();
    a.ap.roll_hdg = sv["ap"]["roll"] == "hdg";
    a.ap.bank = f64_of(&sv["ap"]["bank"]);
    a.alt_ft = f64_of(&sv["altFt"]);
    a.on_ground = sv["onGround"].as_bool().unwrap();
    a.canopy = f64_of(&sv["canopy"]);
    a.gear_cmd = f64_of(&sv["gearCmd"]);
    a.gear = f64_of(&sv["gear"]);
    a.dm = if sv["dm"].is_object() { Some(dm_of(&sv["dm"])) } else { None };
    (d, a, Mulberry32::new(dv["rng"].as_u64().unwrap() as u32))
}

#[test]
fn parts_and_zones_from_the_geometry() {
    let g = Golden::load("air/sr71damage.json");
    let parts = sr71_parts(&geo());
    let mut acc = Acc::new("sr71damage parts (ids, weights, zones)", Tol::EXACT);
    let want = g.doc["parts"].as_array().unwrap();
    acc.eq(parts.len(), want.len(), || "parts".into());
    for (p, w) in parts.iter().zip(want) {
        acc.eq(p.0.id.as_str(), w["id"].as_str().unwrap(), || "id".into());
        acc.num(p.0.w, f64_of(&w["w"]), || format!("{} w", p.0.id));
        let wz = w["zones"].as_array().unwrap();
        acc.eq(p.0.zones.len(), wz.len(), || format!("{} zones", p.0.id));
        for (z, y) in p.0.zones.iter().zip(wz) {
            for (a, b) in z.a.iter().chain(z.b.as_ref().unwrap()).zip(f64s(&y["a"]).iter().chain(&f64s(&y["b"]))) {
                acc.num(*a, *b, || format!("{} zone", p.0.id));
            }
            acc.num(z.r.unwrap(), f64_of(&y["r"]), || format!("{} r", p.0.id));
        }
    }
    let an = g.doc["annunc"].as_array().unwrap();
    acc.eq(SR71_ANNUNC.len(), an.len(), || "annunciator".into());
    for (a, w) in SR71_ANNUNC.iter().zip(an) {
        acc.eq((a.0, a.1 as u64), (w[0].as_str().unwrap(), w[1].as_u64().unwrap()), || "legend".into());
    }
    assert!(acc.report());
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/sr71damage.json");
    let mut acc = Acc::new("sr71damage (state, sim fields, results, generator)", Tol::DEFAULT);
    let mut n = 0;
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = c["fn"].as_str().unwrap();
            let at = format!("{name}#{k} {f}");
            let (mut d, mut a, mut r) = load(&c["before"]);
            let args = c["args"].as_array().unwrap();
            let with_a = |i: usize| args.get(i).is_some_and(|x| x == "A");
            let ret = match f {
                "hit" => {
                    let part = match args.get(1) {
                        None | Some(Value::Null) => HitAt::Weight,
                        Some(Value::String(id)) => HitAt::Id(id),
                        Some(p) => {
                            let v = f64s(p);
                            HitAt::Point([v[0], v[1], v[2]])
                        }
                    };
                    let aa = if with_a(2) { Some(&mut a) } else { None };
                    json!(d.hit(f64_of(&args[0]), part, aa, &mut r))
                }
                "burst" => {
                    let v = f64s(&args[0]);
                    let aa = if with_a(2) { Some(&mut a) } else { None };
                    json!(d.burst(&[v[0], v[1], v[2]], f64_of(&args[1]), aa, &mut r))
                }
                "ignite" => {
                    d.ignite(args[0].as_u64().unwrap() as usize);
                    Value::Null
                }
                "shutoffToggle" => json!(d.shutoff_toggle(args[0].as_u64().unwrap() as usize)),
                "damaged" => json!(d.damaged()),
                "repair" => {
                    d.repair(args.first().map_or(1.0, f64_of));
                    Value::Null
                }
                "reset" => {
                    d.reset();
                    Value::Null
                }
                "update" => Value::Array(d.update(f64_of(&args[0]), &mut a, &mut r).iter().map(ev_json).collect()),
                "ack" => {
                    d.ack();
                    Value::Null
                }
                "lamp" => json!(d.lamp(args[0].as_str().unwrap())),
                "cautions" => json!(d.cautions()),
                o => panic!("fn {o}"),
            };
            acc.json(&ret, &c["ret"], &format!("{at} ret"));
            acc.json(&d_json(&d, &r), &c["after"]["D"], &format!("{at} D"));
            acc.json(&s_json(&a, &d, &c["after"]["S"]), &c["after"]["S"], &format!("{at} S"));
        }
    }
    println!("{n} recorded calls");
    assert!(acc.report(), "sr71damage differs from the JS");
}
