//! The UH-1H's systems against the JS: native/golden/air/helisys.json (exporter tools/golden/air/helisys.mjs).
//! Every record is one frame of a flight of the real flight model; each call runs from the recorded state before it:
//! the frame's switch actions (from `pre`), `controls(dt, H, keyGrip)` (from `s0`), `update(dt, H, landed)` (from `s1`),
//! and `fuelBurnPct(H)`. All of it is + - * / min max: compared at `Tol::EXACT`.
//! `cargo test -p ngc-air --test helisys_golden -- --nocapture`

mod hueykit;

use hueykit::{load_d, load_s, queued_damage, snap_d, snap_s};
use ngc_air::helisys::{Gov, HeliSystems, SwitchPos, fuel_burn_pct};
use ngc_air::huey::HueySim;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use serde_json::json;

/// A flight model with the fields the systems read.
fn h_of(v: &Value) -> HueySim {
    let mut h = HueySim::new(9.81);
    h.n1 = f64_of(&v["n1"]);
    h.n2 = f64_of(&v["n2"]);
    h.omega = f64_of(&v["omega"]);
    h.run = v["run"].as_bool().unwrap();
    h.gas_p = f64_of(&v["gasP"]);
    h.torque = f64_of(&v["torque"]);
    h.starter = v["starter"].as_bool().unwrap();
    h.c.coll = f64_of(&v["coll"]);
    h.fuel_flow = f64_of(&v["fuelFlow"]);
    h
}

fn pos_json(p: Option<SwitchPos>) -> Value {
    match p {
        None => Value::Null,
        Some(SwitchPos::On(b)) => json!(b),
        Some(SwitchPos::Gov(g)) => json!(g.as_str()),
    }
}

#[test]
fn helisys_golden() {
    let g = Golden::load("air/helisys.json");
    let mut acc = Acc::new("helisys.js frames", Tol::EXACT);
    let mut frames = 0;
    let mut actions = 0;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let dt = f64_of(&c["input"]["dt"]);
        for (i, r) in c["calls"].as_array().unwrap().iter().enumerate() {
            frames += 1;
            let at = |k: &str| format!("{name}[{i}] t {} {k}", r["t"]);
            let (mut d, dice) = queued_damage();
            // the frame's actions, from the state before them
            let mut s = load_s(&r["pre"]);
            load_d(&mut d, &r["preD"]);
            let mut g_fuel = f64_of(&r["preG"]["fuel"]);
            let mut g_light = r["preG"]["light"].as_bool().unwrap();
            for a in r["acts"].as_array().unwrap() {
                actions += 1;
                let (m, arg, ret) = (a[0].as_str().unwrap(), &a[1], &a[2]);
                *dice.borrow_mut() = f64s(&a[3]);
                let got: Value = match m {
                    "toggle" => pos_json(s.toggle(arg.as_str().unwrap())),
                    "reset" => {
                        s.reset(&mut d, arg.as_bool().unwrap());
                        Value::Null
                    }
                    "quickStart" => {
                        s.quick_start(&mut d);
                        Value::Null
                    }
                    "cut" => {
                        s.cut();
                        Value::Null
                    }
                    "fuelSw" => {
                        d.engine_switch = arg.as_bool().unwrap();
                        Value::Null
                    }
                    "hydBoost" => {
                        d.hyd_boost = arg.as_bool().unwrap();
                        Value::Null
                    }
                    "hit" => json!(d.hit(f64_of(&arg[0]), arg[1].as_str())),
                    "fire" => {
                        d.fire = arg.as_bool().unwrap();
                        Value::Null
                    }
                    "repair" => {
                        d.repair(f64_of(arg));
                        Value::Null
                    }
                    "fuel" => {
                        g_fuel = f64_of(arg);
                        Value::Null
                    }
                    "light" => {
                        g_light = arg.as_bool().unwrap();
                        Value::Null
                    }
                    "beep" => {
                        s.beep = f64_of(arg);
                        Value::Null
                    }
                    o => panic!("action {o}"),
                };
                acc.json(&got, ret, &at(&format!("{m} answer")));
                acc.eq(dice.borrow().len(), 0, || at("dice left"));
            }
            // main.js: SY.starterKey = Home || the HOTAS starter, after the actions (the recorded s0 has it)
            s.starter_key = r["s0"]["starterKey"].as_bool().unwrap();
            acc.json(&snap_s(&s, &d), &r["s0"], &at("S after the actions"));
            acc.json(&snap_d(&d), &r["d0"], &at("D after the actions"));
            acc.num(g_fuel, f64_of(&r["g1"]["fuel"]), || at("G.fuel"));
            acc.eq(g_light, r["g1"]["light"].as_bool().unwrap(), || at("G.light"));

            // controls(dt, H, keyGrip) from s0
            let mut s = load_s(&r["s0"]);
            load_d(&mut d, &r["d0"]);
            let h0 = h_of(&r["h0"]);
            let e = s.controls(dt, &h0, &d, f64_of(&r["keyGrip"]));
            let we = &r["eng"];
            acc.num(e.throttle, f64_of(&we["throttle"]), || at("eng.throttle"));
            acc.eq(e.starter, we["starter"].as_bool().unwrap(), || at("eng.starter"));
            acc.num(e.starter_v, f64_of(&we["starterV"]), || at("eng.starterV"));
            acc.eq(e.fuel, we["fuel"].as_bool().unwrap(), || at("eng.fuel"));
            acc.eq(e.gov.as_str(), we["gov"].as_str().unwrap(), || at("eng.gov"));
            acc.num(e.beep, f64_of(&we["beep"]), || at("eng.beep"));
            acc.eq(e.quick, we["quick"].as_bool().unwrap(), || at("eng.quick"));
            acc.json(&snap_s(&s, &d), &r["s1"], &at("S after controls"));

            // update(dt, H, landed) from s1, with the flight model after its step
            let mut s = load_s(&r["s1"]);
            load_d(&mut d, &r["d1"]);
            let h1 = h_of(&r["h1"]);
            s.update(
                dt,
                &h1,
                r["landed"].as_bool().unwrap(),
                &d,
                f64_of(&r["g1"]["fuel"]),
                r["g1"]["light"].as_bool().unwrap(),
            );
            acc.json(&snap_s(&s, &d), &r["s2"], &at("S after update"));
            acc.num(fuel_burn_pct(&h1), f64_of(&r["burn"]), || at("fuelBurnPct"));
        }
    }
    println!("helisys: {frames} frames, {actions} actions");
    assert!(acc.report());
}

/// The corners of the switch logic the flights do not all reach.
#[test]
fn toggles_and_resets() {
    let (mut d, _) = queued_damage();
    let mut s = HeliSystems::new();
    assert_eq!(s.toggle("gov"), Some(SwitchPos::Gov(Gov::Emer)));
    assert_eq!(s.toggle("gov"), Some(SwitchPos::Gov(Gov::Auto)));
    assert_eq!(s.toggle("mc"), None);
    assert_eq!(s.toggle("what"), None);
    assert_eq!(s.toggle("starter"), Some(SwitchPos::On(true)));
    s.reset(&mut d, true);
    assert!(
        !s.bat && !s.generator && !s.inv && s.grip == 0.0 && s.auto.is_none() && !d.engine_switch && s.volts == 0.0
    );
    s.quick_start(&mut d);
    assert!(s.bat && s.generator && s.inv && d.engine_switch && s.quick && s.grip == 0.16);
}
