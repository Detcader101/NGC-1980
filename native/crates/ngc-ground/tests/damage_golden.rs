//! vehicledamage.js against the JS: native/golden/ground/damage.json (exporter: tools/golden/ground/damage.mjs).
//! One call per record from a recorded state, the dice replayed. Only `+ - * /`, sqrt and pow(x, 1.5) in the blast
//! falloff, so most of it is EXACT; compared at the contract tolerance.
#![recursion_limit = "512"]

mod common;

use common::*;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_ground::wheeled::damage::Damage;
use ngc_ground::wheeled::spec;
use ngc_ground::wheeled::vehiclefm::{SimOpts, VehicleSim};
use serde_json::json;
use std::rc::Rc;

fn sim_json(s: &VehicleSim) -> Value {
    let mut ev_cool = serde_json::Map::new();
    for (k, v) in &s.ev_cool {
        ev_cool.insert((*k).into(), jn(*v));
    }
    json!({
        "eng": { "running": s.eng.running, "seized": s.eng.seized, "hydrolock": s.eng.hydrolock, "temp": s.eng.temp, "oilP": s.eng.oil_p, "rpm": s.eng.rpm },
        "fuelL": s.fuel_l, "battery": s.battery, "inWater": s.in_water, "t": s.t, "evCool": Value::Object(ev_cool),
        "mods": { "power": s.mods.power, "brake": s.mods.brake, "steer": s.mods.steer, "pull": s.mods.pull, "drive": s.mods.drive },
        "wheels": s.wheels.iter().map(|w| json!({ "omega": w.omega, "flat": w.ts.flat })).collect::<Vec<_>>(),
    })
}

#[test]
fn damage_golden() {
    let g = Golden::load("ground/damage.json");
    let mut acc = Acc::new("vehicledamage.js calls (state after each)", Tol::DEFAULT);
    let mut evs = Acc::new("vehicledamage.js events, returns and dice", Tol::DEFAULT);
    let mut n = 0;
    for c in g.cases() {
        let id = c["input"]["spec"].as_str().unwrap();
        let sp = Rc::new(spec::by_id(id));
        for (i, r) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{}#{i} {}", c["name"].as_str().unwrap(), r["call"].as_str().unwrap());
            let (rnd, rep) = replay(f64s(&r["draws"]));
            let mut sim = VehicleSim::new(sp.clone(), SimOpts::default(), rnd.clone());
            let b = &r["before"]["sim"];
            sim.eng.running = b["eng"]["running"].as_bool().unwrap();
            sim.eng.seized = b["eng"]["seized"].as_bool().unwrap();
            sim.eng.hydrolock = b["eng"]["hydrolock"].as_bool().unwrap();
            sim.eng.temp = f64_of(&b["eng"]["temp"]);
            sim.eng.oil_p = f64_of(&b["eng"]["oilP"]);
            sim.eng.rpm = f64_of(&b["eng"]["rpm"]);
            sim.fuel_l = f64_of(&b["fuelL"]);
            sim.battery = f64_of(&b["battery"]);
            sim.in_water = f64_of(&b["inWater"]);
            sim.t = f64_of(&b["t"]);
            for (k, v) in b["evCool"].as_object().unwrap() {
                sim.ev_cool.insert(Box::leak(k.clone().into_boxed_str()), f64_of(v));
            }
            let m = &b["mods"];
            sim.mods.power = f64_of(&m["power"]);
            sim.mods.brake = f64_of(&m["brake"]);
            sim.mods.steer = m["steer"].as_f64();
            sim.mods.pull = m["pull"].as_f64().unwrap_or(0.0);
            sim.mods.drive = m["drive"].as_f64();
            for (k, w) in b["wheels"].as_array().unwrap().iter().enumerate() {
                sim.wheels[k].omega = f64_of(&w["omega"]);
                sim.wheels[k].ts.flat = f64_of(&w["flat"]);
            }
            let mut d = Damage::new(sp.clone(), rnd);
            d.state = dmg_state_of(&r["before"]["dmg"]);
            sim.dmg = Some(Box::new(d));
            let a = &r["args"];
            let ret: Value = match r["call"].as_str().unwrap() {
                "hit" => {
                    let h = sim
                        .with_dmg(|d, s| d.hit(s, &v3(&a["p"]), &v3(&a["dir"]), a["kind"].as_str().unwrap()))
                        .unwrap();
                    json!(h)
                }
                "blast" => {
                    sim.with_dmg(|d, s| d.blast(s, &v3(&a["p"]), f64_of(&a["radius"]), f64_of(&a["power"])));
                    Value::Null
                }
                "puncture" => {
                    let i = f64_of(&a["i"]) as usize;
                    sim.with_dmg(|d, s| d.puncture(s, i, f64_of(&a["rate"])));
                    Value::Null
                }
                "extinguish" => json!(sim.with_dmg(|d, s| d.extinguish(s)).unwrap()),
                "repair" => {
                    sim.with_dmg(|d, s| d.repair(s, a["what"].as_str().unwrap()));
                    Value::Null
                }
                "setOccupant" => {
                    sim.dmg.as_mut().unwrap().set_occupant(a["id"].as_str().unwrap(), a["on"].as_bool().unwrap());
                    Value::Null
                }
                "onEvent" => {
                    let e: &'static str = Box::leak(a["e"].as_str().unwrap().to_string().into_boxed_str());
                    let x = if a["x"].is_null() {
                        None
                    } else {
                        let mut o = a["x"].clone();
                        o["e"] = Value::from(e);
                        Some(event_of(&o).x)
                    };
                    sim.ev(e, x, 0.0);
                    Value::Null
                }
                "update" => {
                    let mut env = FnEnv::new(9.81, |_x, _z, o| put(o, 0.0, 0.0, 1.0, 0.0, 0));
                    sim.with_dmg(|d, s| d.update(s, f64_of(&a["dt"]), &mut env));
                    Value::Null
                }
                k => panic!("call {k}"),
            };
            let got = json!({ "sim": sim_json(&sim), "dmg": dmg_json(&sim.dmg.as_ref().unwrap().state) });
            compare_tree(&mut acc, &got, &r["after"], &at, &["pull"]);
            let got_ev: Vec<Value> = sim.between.iter().map(event_json).collect();
            compare_tree(&mut evs, &Value::Array(got_ev), &r["between"], &format!("{at} events"), &[]);
            compare_tree(&mut evs, &ret, &r["ret"], &format!("{at} return"), &[]);
            let rp = rep.borrow();
            evs.eq((rp.i, rp.over), (rp.draws.len(), 0), || format!("{at} dice drawn"));
            n += 1;
        }
    }
    println!("{n} calls");
    let ok = [acc.report(), evs.report()];
    assert!(ok.iter().all(|&b| b));
}
