#![recursion_limit = "512"]
//! game/js/damage.js against the JS: native/golden/ground/heli_damage.json (exporter: tools/golden/ground/heli_damage.mjs).
//! The scripts are replayed whole (the state carries); the dice of each call are given to it.

mod common;

use common::compare_tree;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_ground::root::damage::HeliDamage;
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn heli_damage_golden() {
    let g = Golden::load("ground/heli_damage.json");
    let mut acc = Acc::new("damage.js scripts", Tol::DEFAULT);
    for c in g.cases() {
        let queue: Rc<RefCell<Vec<f64>>> = Rc::new(RefCell::new(Vec::new()));
        let q2 = queue.clone();
        let mut d = HeliDamage::new(Rc::new(RefCell::new(move || q2.borrow_mut().remove(0))));
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            *queue.borrow_mut() = f64s(&s["draws"]);
            let a = &s["args"];
            let ret: Value = match s["call"].as_str().unwrap() {
                "hit" => json!(d.hit(f64_of(&a["amount"]), a["part"].as_str())),
                "update" => json!(d.update(f64_of(&a["dt"]))),
                "extinguish" => json!(d.extinguish()),
                "switch" => {
                    d.engine_switch = a["e"].as_bool().unwrap();
                    d.hyd_boost = a["h"].as_bool().unwrap();
                    Value::Null
                }
                "repair" => {
                    d.repair(f64_of(&a["k"]));
                    Value::Null
                }
                "fieldRepair" => {
                    d.field_repair();
                    Value::Null
                }
                _ => {
                    d.reset();
                    Value::Null
                }
            };
            acc.eq(queue.borrow().len(), 0, || format!("#{i} dice left"));
            let m = d.mods();
            let q = &s["q"];
            let got = json!({ "ret": ret, "hp": d.hp, "fire": d.fire, "fireT": d.fire_t, "bottles": d.bottles,
                "mods": { "engineOk": m.engine_ok, "power": m.power, "xmsnOk": m.xmsn_ok, "lift": m.lift, "tail": m.tail, "hyd": m.hyd, "hydOk": m.hyd_ok, "skidTol": m.skid_tol, "vib": m.vib },
                "damaged": d.damaged(), "critical": d.critical(),
                "cautions": d.cautions(f64_of(&q["fuel"]), f64_of(&q["rpm"]), q["landed"].as_bool().unwrap()).iter().map(|(t, w)| json!({ "t": t, "warn": w })).collect::<Vec<_>>() });
            let mut want = s.clone();
            for k in ["call", "args", "draws", "q"] {
                want.as_object_mut().unwrap().remove(k);
            }
            compare_tree(&mut acc, &got, &want, &format!("{}#{i}", c["name"].as_str().unwrap()), &[]);
        }
    }
    assert!(acc.report());
}
