use ngc_golden::{Golden, Tol, Value, compare, f64_of};
use ngc_infantry::marineai::{self as m, CoverScore, MarineAi, World};
use serde_json::json;
fn tree(label: &str, got: &Value, want: &Value, numbers: &mut (Vec<f64>, Vec<f64>)) {
    match want {
        Value::Number(_) => {
            assert!(got.is_number(), "{label}: expected number, got {got}");
            numbers.0.push(f64_of(got));
            numbers.1.push(f64_of(want));
        }
        Value::Array(values) => {
            let actual = got.as_array().unwrap_or_else(|| panic!("{label}: expected array, got {got}"));
            assert_eq!(actual.len(), values.len(), "{label}: array length");
            for (i, (actual, expected)) in actual.iter().zip(values).enumerate() {
                tree(&format!("{label}/{i}"), actual, expected, numbers);
            }
        }
        Value::Object(values) => {
            let actual = got.as_object().unwrap_or_else(|| panic!("{label}: expected object, got {got}"));
            assert_eq!(actual.keys().collect::<Vec<_>>(), values.keys().collect::<Vec<_>>(), "{label}: keys");
            for (k, v) in values {
                tree(&format!("{label}/{k}"), &actual[k], v, numbers);
            }
        }
        _ => assert_eq!(got, want, "{label}"),
    }
}
fn checked(label: &str, got: Value, want: &Value, tol: Tol, total: &mut (Vec<f64>, Vec<f64>)) {
    let mut values = (Vec::new(), Vec::new());
    tree(label, &got, want, &mut values);
    compare(label, &values.0, &values.1, tol).assert_ok();
    total.0.extend(values.0);
    total.1.extend(values.1);
}
fn report(label: &str, values: &(Vec<f64>, Vec<f64>), tol: Tol) {
    let stats = compare(label, &values.0, &values.1, tol);
    println!("{}", stats.summary());
    stats.assert_ok();
}
#[derive(Debug)]
struct TapeWorld {
    covers: Vec<Value>,
    tape: Vec<Value>,
    cursor: usize,
}
impl TapeWorld {
    fn call(&mut self, name: &str, args: Value) -> Value {
        let frame = self.tape.get(self.cursor).unwrap_or_else(|| panic!("extra world call {name}({args})"));
        assert_eq!(frame["name"], name, "world call {}", self.cursor);
        let mut numbers = (vec![], vec![]);
        checked(&format!("world/{}/{name}", self.cursor), args, &frame["args"], Tol::DEFAULT, &mut numbers);
        self.cursor += 1;
        frame["out"].clone()
    }
}
impl World for TapeWorld {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        f64_of(&self.call("height", json!([x, z])))
    }
    fn los(&mut self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.call("los", json!([a[0], a[1], a[2], b[0], b[1], b[2]])).as_bool().unwrap()
    }
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        self.call("is_water", json!([x, z])).as_bool().unwrap()
    }
    fn cover_points(&mut self, x: f64, z: f64, r: f64) -> Vec<usize> {
        self.call("cover_points", json!([x, z, r]))
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as usize)
            .collect()
    }
    fn cover_score(&mut self, cp: usize, t: [f64; 3], low: f64, high: f64) -> CoverScore {
        let v = self.call("cover_score", json!([cp, self.covers[cp], t[0], t[1], t[2], low, high]));
        CoverScore {
            hidden: v["hidden"].as_bool().unwrap(),
            can_fire: v["canFire"].as_bool().unwrap(),
            facing: f64_of(&v["facing"]),
        }
    }
    fn cover_point(&self, cp: usize) -> &Value {
        &self.covers[cp]
    }
    fn cover_point_mut(&mut self, cp: usize) -> &mut Value {
        &mut self.covers[cp]
    }
    fn raycast(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<f64> {
        self.call("raycast", json!([a[0], a[1], a[2], b[0], b[1], b[2]])).as_f64()
    }
    fn steer(&mut self, x: f64, z: f64, dx: f64, dz: f64, r: f64, look: f64, ignore: f64) -> [f64; 2] {
        let v = self.call("steer", json!([x, z, dx, dz, r, look, ignore]));
        [f64_of(&v[0]), f64_of(&v[1])]
    }
}
fn snapshot(ai: &MarineAi, w: &TapeWorld, last: Value) -> Value {
    json!({"ai":ai.state,"rng":ai.rng.state(),"covers":w.covers,"last":last})
}
fn step(ai: &mut MarineAi, w: &mut TapeWorld, c: &Value) -> Value {
    match c["op"].as_str().unwrap() {
        "update" => {
            ai.update(f64_of(&c["dt"]), c["targets"].as_array().unwrap(), w);
            Value::Null
        }
        "order" => {
            ai.order(&c["id"], c["order"].clone());
            Value::Null
        }
        "hear" => {
            ai.hear(c["sound"].clone());
            Value::Null
        }
        "near_miss" => {
            ai.near_miss(&c["id"], f64_of(&c["k"]));
            Value::Null
        }
        "casualty" => {
            ai.casualty(&c["id"], c["kind"].as_str().unwrap());
            Value::Null
        }
        "add_member" => {
            ai.add_member(&c["id"], c["member"].as_u64().unwrap() as usize).map(Value::from).unwrap_or(Value::Null)
        }
        "squad_of" => ai.squad_of(&c["id"]).map(Value::from).unwrap_or(Value::Null),
        "steer" => json!(ai.steer_vel(c["member"].as_u64().unwrap() as usize, f64_of(&c["speed"]), w)),
        "patch_squad" => {
            let sq = ai.squad_mut(c["squad"].as_u64().unwrap() as usize);
            for (k, v) in c["patch"].as_object().unwrap() {
                sq[k] = v.clone();
            }
            Value::Null
        }
        "patch_member" => {
            let m = ai.member_mut(c["member"].as_u64().unwrap() as usize);
            for (k, v) in c["patch"].as_object().unwrap() {
                m[k] = v.clone();
            }
            Value::Null
        }
        "contacts" => {
            let si = c["squad"].as_u64().unwrap() as usize;
            let ms: Vec<_> =
                ai.squad(si)["members"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
            fn set(map: &mut Value, k: &Value) {
                let a = map.as_array_mut().unwrap();
                if let Some(row) = a.iter_mut().find(|r| r[0] == k["id"]) {
                    row[1] = k.clone();
                } else {
                    a.push(json!([k["id"], k]));
                }
            }
            for k in c["contacts"].as_array().unwrap() {
                set(&mut ai.squad_mut(si)["know"], k);
                for &mi in &ms {
                    set(&mut ai.member_mut(mi)["ai"]["own"], k);
                }
            }
            Value::Null
        }
        other => panic!("unknown {other}"),
    }
}
#[test]
fn marine_ai_isolated_steps_and_world_calls() {
    let mut exact = (vec![], vec![]);
    let mut numbers = (vec![], vec![]);
    let (mut steps, mut calls) = (0, 0);
    for case in Golden::load("infantry/marineai.reference.json").cases() {
        let name = case["name"].as_str().unwrap();
        let Some(frames) = case["steps"].as_array() else {
            checked("Marine AI constants", m::constants().clone(), &case["output"], Tol::EXACT, &mut exact);
            continue;
        };
        let init = &case["input"];
        let mut fresh = MarineAi::new(init["seed"].as_u64().unwrap() as u32);
        for member in init["members"].as_array().unwrap() {
            fresh.insert_member(member.clone());
        }
        for sq in init["squads"].as_array().unwrap() {
            let ms: Vec<_> = sq["members"].as_array().unwrap().iter().map(|m| m.as_u64().unwrap() as usize).collect();
            fresh.add_squad(sq["id"].clone(), sq.get("side").cloned(), &ms, sq.get("order").cloned());
        }
        checked("fresh AI construction", fresh.state.clone(), &frames[0]["state"]["ai"], Tol::EXACT, &mut exact);
        assert_eq!(fresh.rng.state() as u64, frames[0]["state"]["rng"].as_u64().unwrap());
        for (i, frame) in frames.iter().enumerate() {
            let mut ai = MarineAi::new(0);
            let state = &frame["state"];
            ai.load_snapshot(state["ai"].clone(), state["rng"].as_u64().unwrap() as u32);
            let c = &frame["input"];
            let mut world = TapeWorld {
                covers: state["covers"].as_array().unwrap().clone(),
                tape: c["tape"].as_array().unwrap().clone(),
                cursor: 0,
            };
            checked("AI restore", snapshot(&ai, &world, state["last"].clone()), state, Tol::EXACT, &mut exact);
            let got = step(&mut ai, &mut world, c);
            assert_eq!(world.cursor, world.tape.len(), "{name}/{i}: unconsumed queries");
            calls += world.cursor;
            checked(&format!("{name}/{i}"), snapshot(&ai, &world, got), &frame["next"], Tol::DEFAULT, &mut numbers);
            steps += 1;
        }
    }
    println!("Marine AI: {steps} isolated steps, {calls} world calls");
    report("Marine AI construction/restoration", &exact, Tol::EXACT);
    report("Marine AI isolated output", &numbers, Tol::DEFAULT);
}
#[derive(Debug)]
struct OpenWorld;
impl World for OpenWorld {
    fn height(&mut self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn los(&mut self, _: [f64; 3], _: [f64; 3]) -> bool {
        true
    }
    fn is_water(&mut self, _: f64, _: f64) -> bool {
        false
    }
    fn cover_points(&mut self, _: f64, _: f64, _: f64) -> Vec<usize> {
        vec![]
    }
    fn cover_score(&mut self, _: usize, _: [f64; 3], _: f64, _: f64) -> CoverScore {
        unreachable!()
    }
    fn cover_point(&self, _: usize) -> &Value {
        unreachable!()
    }
    fn cover_point_mut(&mut self, _: usize) -> &mut Value {
        unreachable!()
    }
    fn raycast(&mut self, _: [f64; 3], _: [f64; 3]) -> Option<f64> {
        None
    }
    fn steer(&mut self, _: f64, _: f64, dx: f64, dz: f64, _: f64, _: f64, _: f64) -> [f64; 2] {
        let d = ngc_core::jsmath::hypot2(dx, dz);
        [dx / d, dz / d]
    }
}
// tools/radionetbench.mjs real-AI assertions, with the original thresholds unchanged.
#[test]
fn radionetbench_marine_formations_and_cease_fire() {
    let mut world = OpenWorld;
    let mut ai = MarineAi::new(17);
    let ms:Vec<_>=(0..5).map(|i|ai.insert_member(json!({"id":i+1,"role":if i==0{"sl"}else{"tl"},"x":0,"y":0,"z":0,"yaw":0,"alive":true,"able":true,"laws":0,"frags":0,"gl":0}))).collect();
    let sq = ai.add_squad(json!("test"), None, &ms, Some(json!({"type":"take","x":0,"z":-100})));
    ai.squad_mut(sq)["formation"] = "column".into();
    ai.update(0.1, &[], &mut world);
    let span = |ai: &MarineAi, axis: usize| {
        let vs: Vec<_> = ms.iter().map(|&m| f64_of(&ai.member(m)["ai"]["move"][axis])).collect();
        vs.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b)) - vs.iter().fold(f64::INFINITY, |a, &b| a.min(b))
    };
    assert!(span(&ai, 0) < 0.01 && span(&ai, 1) > 15.0);
    ai.squad_mut(sq)["formation"] = "line".into();
    ai.update(0.1, &[], &mut world);
    assert!(span(&ai, 0) > 20.0);
    ai.order(&json!("test"), json!({"type":"hold","x":0,"z":0}));
    let enemies = [json!({"id":99,"side":2,"kind":"inf","x":0,"y":0,"z":-80,"alive":true,"h":1.8})];
    for _ in 0..150 {
        ai.update(0.1, &enemies, &mut world);
    }
    assert!(ms.iter().any(|&m| !ai.member(m)["ai"]["fire"].is_null()));
    ai.squad_mut(sq)["firePolicy"] = "hold".into();
    for _ in 0..30 {
        ai.update(0.1, &enemies, &mut world);
        assert!(ms.iter().all(|&m| {
            let a = &ai.member(m)["ai"];
            a["fire"].is_null() && a["law"] == false && a["frag"] == false
        }));
    }
    assert!(ms.iter().all(|&m| ai.member(m)["ai"]["fire"].is_null()));
    ai.squad_mut(sq)["firePolicy"] = "free".into();
    for _ in 0..20 {
        ai.update(0.1, &enemies, &mut world);
    }
    assert!(ms.iter().any(|&m| !ai.member(m)["ai"]["fire"].is_null()));
    let mut full = MarineAi::new(17);
    let ms:Vec<_>=(0..13).map(|i|full.insert_member(json!({"id":i+20,"role":if i==0{"sl"}else{"tl"},"x":0,"y":0,"z":0,"yaw":0,"alive":true,"able":true,"laws":0,"frags":0,"gl":0}))).collect();
    let sq = full.add_squad(json!("full"), None, &ms, Some(json!({"type":"take","x":0,"z":-100})));
    full.squad_mut(sq)["formation"] = "column".into();
    full.update(0.1, &[], &mut world);
    let zs: Vec<_> = ms.iter().map(|&m| f64_of(&full.member(m)["ai"]["move"][1])).collect();
    let mean = zs.iter().sum::<f64>() / zs.len() as f64;
    assert!(mean < -10.0);
    assert!(
        zs.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b)) - zs.iter().fold(f64::INFINITY, |a, &b| a.min(b)) >= 60.0
    );
}
