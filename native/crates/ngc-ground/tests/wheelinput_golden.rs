#![recursion_limit = "512"]
//! wheelinput.js against the JS: native/golden/ground/wheelinput.json (exporter: tools/golden/ground/wheelinput.mjs).
//! The read() scripts are replayed whole (the reader's state carries); EXACT.

mod common;

use common::compare_tree;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of};
use ngc_ground::wheeled::wheelinput::{AxisMap, Pad, Store, WheelInput, parse_axes, wheel_id};
use serde_json::json;

fn axis_json(a: Option<ngc_ground::wheeled::wheelinput::Axis>) -> Value {
    a.map_or(Value::Null, |a| json!({ "i": a.i, "inv": a.inv }))
}
fn map_json(m: Option<AxisMap>) -> Value {
    m.map_or(Value::Null, |m| json!({ "steer": axis_json(m.steer), "gas": axis_json(m.gas), "brake": axis_json(m.brake), "clutch": axis_json(m.clutch) }))
}
fn nanj(x: f64) -> Value {
    if x.is_nan() { Value::Null } else { Value::from(x) }
}

#[test]
fn wheelinput_golden() {
    let g = Golden::load("ground/wheelinput.json");
    let mut acc = Acc::new("wheelinput.js (WHEEL_ID, parseAxes, read scripts)", Tol::EXACT);
    let c = g.case("WHEEL_ID");
    for (i, id) in c["input"]["ids"].as_array().unwrap().iter().enumerate() {
        let id = id.as_str().unwrap();
        acc.eq(wheel_id(id), c["output"]["test"][i].as_bool().unwrap(), || format!("WHEEL_ID {id:?}"));
    }
    let c = g.case("parseAxes");
    for (i, s) in c["input"]["s"].as_array().unwrap().iter().enumerate() {
        compare_tree(
            &mut acc,
            &map_json(parse_axes(s.as_str())),
            &c["output"]["map"][i],
            &format!("parseAxes {s}"),
            &[],
        );
    }
    let mut n = 0;
    for c in g.cases().filter(|c| c["steps"].is_array()) {
        let name = c["name"].as_str().unwrap();
        let store = c["input"]["store"].as_str().map(|s| s.to_string());
        let mut w = WheelInput::new(store.map(|s| -> Store {
            if s == "throw" { Box::new(|_| Err(())) } else { Box::new(move |_| Ok(Some(s.clone()))) }
        }));
        for (k, st) in c["steps"].as_array().unwrap().iter().enumerate() {
            let pads: Vec<Option<Pad>> = st["pads"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    if p.is_null() {
                        None
                    } else {
                        Some(Pad {
                            uid: p["uid"].as_u64().unwrap(),
                            id: p["id"].as_str().unwrap().into(),
                            connected: p["connected"].as_bool().unwrap(),
                            axes: p["axes"].as_array().unwrap().iter().map(f64_of).collect(),
                            buttons: p["buttons"].as_array().unwrap().iter().map(|b| b.as_bool().unwrap()).collect(),
                        })
                    }
                })
                .collect();
            let r = w.read(&pads);
            let got = json!({
                "out": r.map_or(Value::Null, |r| json!({ "id": r.id, "steer": nanj(r.steer), "gas": r.gas, "brake": r.brake, "clutch": r.clutch, "up": r.up, "down": r.down,
                    "horn": r.horn, "engine": r.engine, "view": r.view, "handbrake": r.handbrake, "seatNext": r.seat_next, "seatPrev": r.seat_prev })),
                "map": map_json(w.map), "rest": w.rest.iter().map(|x| nanj(*x)).collect::<Vec<_>>(), "moved": w.moved, "prevB": w.prev_b,
            });
            let mut want = st.clone();
            want.as_object_mut().unwrap().remove("pads");
            compare_tree(&mut acc, &got, &want, &format!("{name}#{k}"), &[]);
            n += 1;
        }
    }
    println!("{n} reads");
    assert!(acc.report());
}
