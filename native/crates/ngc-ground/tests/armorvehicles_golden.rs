//! m60a3.js / m113.js (createM60A3 / createM113) and armordamage.js against the JS:
//! native/golden/ground/armorvehicles.json (exporter: tools/golden/ground/armorvehicles.mjs).
//! One vehicle frame from each recorded state; the dice replayed.
#![recursion_limit = "512"]

mod common;

use common::armor::{load_track, name, tenv_of, tevent_json, track_json};
use common::tankstate::{load_m60, load_m113, m60_json, m113_json};
use common::{apply_negz, compare_tree, replay};
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_ground::armor::{m60a3, m113};

fn opt_f(v: &Value) -> Option<f64> {
    v.as_f64()
}
fn opt_b(v: &Value) -> Option<bool> {
    v.as_bool()
}
fn opt_s(v: &Value) -> Option<&'static str> {
    v.as_str().map(name)
}
fn f0(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
fn b(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap() != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => false,
    }
}

fn m60_input(i: &Value) -> m60a3::Input {
    m60a3::Input {
        throttle: opt_f(&i["throttle"]),
        brake: opt_f(&i["brake"]),
        steer: opt_f(&i["steer"]),
        range: opt_s(&i["range"]),
        park: opt_b(&i["park"]),
        starter: b(&i["starter"]),
        fuel_on: opt_b(&i["fuelOn"]),
        master: opt_b(&i["master"]),
        power: opt_b(&i["power"]),
        stab: opt_b(&i["stab"]),
        sight: opt_s(&i["sight"]),
        tts_mag: opt_f(&i["ttsMag"]),
        tts_polarity: opt_s(&i["ttsPolarity"]),
        ammo: opt_s(&i["ammo"]),
        trav: f0(&i["trav"]),
        elev: f0(&i["elev"]),
        lase: b(&i["lase"]),
        dump: b(&i["dump"]),
        autoload: opt_b(&i["autoload"]),
        fire: b(&i["fire"]),
        manual_fire: b(&i["manualFire"]),
        coax: b(&i["coax"]),
        cup_trav: f0(&i["cupTrav"]),
        cup_elev: f0(&i["cupElev"]),
        fire50: b(&i["fire50"]),
        extinguish: b(&i["extinguish"]),
    }
}
fn seat(v: &Value) -> Option<m113::Seat> {
    match v {
        Value::String(s) if s == "all" => Some(m113::Seat::All),
        Value::String(s) if s == "any" => Some(m113::Seat::Any),
        Value::Number(n) => Some(m113::Seat::I(n.as_f64().unwrap() as usize)),
        _ => None,
    }
}
fn m113_input(i: &Value) -> m113::Input {
    m113::Input {
        throttle: opt_f(&i["throttle"]),
        brake: opt_f(&i["brake"]),
        steer: opt_f(&i["steer"]),
        range: opt_s(&i["range"]),
        park: opt_b(&i["park"]),
        starter: b(&i["starter"]),
        fuel_on: opt_b(&i["fuelOn"]),
        mg_trav: f0(&i["mgTrav"]),
        mg_elev: f0(&i["mgElev"]),
        fire50: b(&i["fire50"]),
        ramp: opt_b(&i["ramp"]),
        vane: opt_b(&i["vane"]),
        pumps: opt_b(&i["pumps"]),
        dismount: seat(&i["dismount"]),
        mount: seat(&i["mount"]),
    }
}
#[test]
fn armorvehicles_golden() {
    let g = Golden::load("ground/armorvehicles.json");
    let mut acc = Acc::new("m60a3.js / m113.js / armordamage.js frame (one from each recorded state)", Tol::DEFAULT);
    let mut evs = Acc::new("vehicle events and dice", Tol::DEFAULT);
    let mut n = 0;
    for c in g.cases() {
        let cname = c["name"].as_str().unwrap();
        let veh = c["input"]["veh"].as_str().unwrap();
        for (i, rec) in c["steps"].as_array().unwrap().iter().enumerate() {
            let mut r = rec.clone();
            let nz = r["negz"].clone();
            apply_negz(&mut r, &nz);
            let at = format!("{cname}#{i}");
            let (rnd, rep) = replay(f64s(&r["draws"]));
            let mut env = tenv_of(&r["env"]);
            let fm = load_track(veh, 1.0 / 240.0, &r["before"]["fm"]);
            let (got_v, got_fm, got_ev): (Value, Value, Vec<Value>) = if veh == "m113" {
                let mut t = m113::M113::new(None, None, None);
                t.fm = fm;
                load_m113(&mut t, &r["before"]["v"]);
                let ev: Vec<Value> =
                    t.step(f64_of(&r["dt"]), &mut env, &m113_input(&r["input"])).iter().map(tevent_json).collect();
                (m113_json(&t), track_json(&t.fm), ev)
            } else {
                let mut t = m60a3::M60A3::new(None, None, rnd);
                t.fm = fm;
                load_m60(&mut t, &r["before"]["v"]);
                let ev: Vec<Value> =
                    t.step(f64_of(&r["dt"]), &mut env, &m60_input(&r["input"])).iter().map(tevent_json).collect();
                (m60_json(&t), track_json(&t.fm), ev)
            };
            compare_tree(&mut acc, &got_v, &r["after"]["v"], &format!("{at}.v"), &[]);
            let mut want_fm = r["after"]["fm"].clone();
            let mut got_fm = got_fm;
            for v in [&mut want_fm, &mut got_fm] {
                let ids: Vec<Value> = v["obsList"].as_array().unwrap().iter().map(|o| o["id"].clone()).collect();
                v["obsList"] = Value::Array(ids);
            }
            compare_tree(&mut acc, &got_fm, &want_fm, &format!("{at}.fm"), &[]);
            compare_tree(&mut evs, &Value::Array(got_ev), &r["events"], &format!("{at} events"), &[]);
            let rp = rep.borrow();
            evs.eq((rp.i, rp.over), (rp.draws.len(), 0), || format!("{at} dice drawn"));
            n += 1;
        }
    }
    println!("{n} frames");
    let ok = [acc.report(), evs.report()];
    assert!(ok.iter().all(|&b| b));
}
