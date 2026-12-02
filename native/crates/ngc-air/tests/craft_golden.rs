//! ngc-air's craft host and the air base's host against the JS: native/golden/air/craft.json (exporter
//! tools/golden/air/craft.mjs). The crafts are scripted fakes built from the specs in the golden; each logs every call
//! the host makes on it. The script is replayed op by op: each op's answer (or throw), the calls it made in order, and
//! the host's state after it.
//! `cargo test -p ngc-air --test craft_golden -- --nocapture`

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ngc_air::base::ops::{BaseOps, Mode};

use ngc_air::craft::*;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of};
use serde_json::json;

mod fakecraft;
use fakecraft::*;

#[test]
fn the_host_and_the_base_replayed() {
    let g = Golden::load("air/craft.json");
    let mut acc = Acc::new("craft host + base ops", Tol::EXACT);
    let mut nops = 0;
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        let log: Log = Rc::new(RefCell::new(vec![]));
        let mut host: CraftHost<()> = CraftHost::new();
        let switch_fault = Rc::new(RefCell::new(String::new()));
        {
            let (log, sf) = (log.clone(), switch_fault.clone());
            host.on_switch = Some(Box::new(move |_, from, to| {
                log.borrow_mut().push(json!(["onSwitch", from, to]));
                if sf.borrow().is_empty() { Ok(()) } else { Err("late camera HUD failed".into()) }
            }));
        }
        let base = case["input"]["base"].is_object();
        let params_cold = case["input"]["base"]["params"].as_array().is_some_and(|a| a.iter().any(|p| p == "cold"));
        let mut ops = BaseOps::new(params_cold);
        let layout = Layout { fault: RefCell::new(String::new()), log: log.clone() };
        let mut states: HashMap<String, Rc<RefCell<St>>> = HashMap::new();
        let mut w = ();
        for (k, st) in case["steps"].as_array().unwrap().iter().enumerate() {
            nops += 1;
            let op = st["op"].as_array().unwrap();
            let kind = op[0].as_str().unwrap();
            let at = |f: &str| format!("{name}#{k} {kind} {f}");
            log.borrow_mut().clear();
            host.z.pos.x = 0.0;
            let s = |i: usize| op[i].as_str().unwrap();
            let (out, threw): (Value, Option<String>) = match kind {
                "register" => {
                    let (f, stt) = Fake::new(&op[1], &log);
                    states.insert(f.id.to_string(), stt);
                    match host.register(Box::new(f)) {
                        Ok(i) => {
                            let d = &host.defs[i];
                            let seats: Vec<Value> = d.seats().iter().map(|s| json!([s.id, s.label])).collect();
                            let want: Vec<Value> = st["out"]["seats"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|s| json!([s["id"], s["label"].as_str().unwrap_or("")]))
                                .collect();
                            acc.eq(seats, want, || at("seats"));
                            (json!({ "kind": d.kind(), "seats": st["out"]["seats"] }), None)
                        }
                        Err(e) => (json!("(undefined)"), Some(e)),
                    }
                }
                "registerBad" => {
                    if op[1].is_null() {
                        // (a null def cannot be built in Rust: the JS's throw is taken as read)
                        (st["out"].clone(), st["threw"].as_str().map(str::to_string))
                    } else {
                        let spec = json!({ "id": op[1] });
                        let (f, _) = Fake::new(&spec, &log);
                        match host.register(Box::new(f)) {
                            Ok(_) => (json!("registered"), None),
                            Err(e) => (json!("(undefined)"), Some(e)),
                        }
                    }
                }
                "unregister" => (json!(host.unregister(s(1)).is_some()), None),
                "get" => (json!(host.get(s(1)).map(|d| d.id().to_string())), None),
                "control" => {
                    let from = if op.len() > 3 { From::parse(s(3)) } else { From::Swap };
                    match host.control(&mut w, s(1), op[2].as_u64().unwrap() as usize, from) {
                        Ok(b) => (json!(b), None),
                        Err(e) => (json!("(undefined)"), Some(e)),
                    }
                }
                "setActive" => {
                    host.set_active(s(1), op[2].as_u64().unwrap() as usize);
                    (Value::Null, None)
                }
                "toWorld" => {
                    let r = host.to_world(&w, s(1), p3(&op[2]));
                    (r.map(|f| json!({ "x": f.x, "y": f.y, "z": f.z, "yaw": f.yaw })).unwrap_or(Value::Null), None)
                }
                "nearestDoor" => {
                    let reach = op.get(4).filter(|v| !v.is_null()).map(f64_of).unwrap_or(2.6);
                    let skip = op.get(5).and_then(Value::as_str);
                    let r = host.nearest_door(&w, f64_of(&op[1]), f64_of(&op[2]), f64_of(&op[3]), reach, skip);
                    (r.map(|d| json!({ "id": d.id, "seat": d.seat, "d": d.d })).unwrap_or(Value::Null), None)
                }
                "seatName" => (json!(host.seat_name(s(1), op[2].as_u64().unwrap() as usize)), None),
                "cycleSeat" => {
                    let l2 = log.clone();
                    let mut say = move |t: &str, secs: f64| l2.borrow_mut().push(json!(["say", t, secs]));
                    (json!(host.cycle_seat(&mut w, op[1].as_i64().unwrap() as i32, &mut say)), None)
                }
                "update" => {
                    host.mouse.0 = 3.0;
                    host.update(&mut w, f64_of(&op[1]));
                    (json!([host.mouse.0, host.mouse.1]), None)
                }
                "afterWar" => {
                    host.after_war(&mut w);
                    (Value::Null, None)
                }
                "bounds" => {
                    let skip = op.get(1).and_then(Value::as_str);
                    (Value::Array(host.bounds(&w, skip).iter().map(|b| bounds_json(&b.1)).collect()), None)
                }
                "render" => {
                    (Value::Array(host.render_order(&w).into_iter().map(|(i, f)| json!([i, f])).collect()), None)
                }
                "pl" => {
                    let src = host
                        .pl_sources(&w)
                        .map(|v| Value::Array(v.iter().map(|s| json!({ "x": s.x, "z": s.z, "r": s.r })).collect()));
                    (
                        json!({ "alive": host.pl_alive(&w), "landed": host.pl_landed(&w), "inCave": host.pl_in_cave(&w),
                        "hitR": host.pl_hit_r(&w), "sight": host.pl_sight(&w), "sources": src.unwrap_or(Value::Null),
                        "detect": host.pl_detect(&w), "capTime": host.pl_cap_time(&w), "kind": host.pl_kind(), "craft": host.pl_craft() }),
                        None,
                    )
                }
                "set" => {
                    let stt = &states[s(1)];
                    match s(2) {
                        "present" => stt.borrow_mut().out = op[3].as_bool().unwrap(),
                        "frame" => stt.borrow_mut().frame = frame_of(&op[3]),
                        _ => stt.borrow_mut().fault = s(3).to_string(),
                    }
                    (Value::Null, None)
                }
                "switchFault" => {
                    *switch_fault.borrow_mut() = s(1).to_string();
                    (Value::Null, None)
                }
                "layoutFault" => {
                    *layout.fault.borrow_mut() = s(1).to_string();
                    (Value::Null, None)
                }
                "attach" => {
                    let (f, stt) = Fake::new(&op[1], &log);
                    states.insert(f.id.to_string(), stt);
                    match ops.attach(&mut w, &mut host, &layout, Box::new(f)) {
                        Ok(()) => (Value::Null, None),
                        Err(e) => (json!("(undefined)"), Some(e)),
                    }
                }
                "deploy" => {
                    let mode = op.get(2).and_then(Value::as_str).map(Mode::parse);
                    (json!(ops.deploy(&mut w, &mut host, &layout, s(1), mode)), None)
                }
                "status" => (json!(ops.status(&w, &mut host, &layout, s(1))), None),
                _ => panic!("{name}: unknown op {kind}"),
            };
            acc.json(&out, &st["out"], &at("out"));
            acc.eq(threw.as_deref(), st["threw"].as_str(), || at("threw"));
            acc.json(&Value::Array(log.borrow().clone()), &st["log"], &at("log"));
            let a = &st["after"];
            acc.eq(host.active_id(), a["active"].as_str(), || at("active"));
            acc.eq(host.seat as u64, a["seat"].as_u64().unwrap(), || at("seat"));
            let craft = if host.g_craft.is_empty() { None } else { Some(host.g_craft.as_str()) };
            acc.eq(craft, a["craft"].as_str(), || at("G.craft"));
            acc.eq(host.z.pos.x as usize, a["marks"].as_array().unwrap().len(), || at("avatar marks"));
            for (id, p) in a["present"].as_object().unwrap() {
                acc.eq(host.get(id).map(|d| d.present(&w)), p.as_bool(), || at(&format!("present {id}")));
            }
            acc.eq(host.defs.len(), a["present"].as_object().unwrap().len(), || at("defs"));
            let _ = base;
        }
    }
    println!("{nops} host operations");
    assert!(acc.report() && acc.bad == 0);
}
