mod common;
use common::invbridge as support;
use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_infantry::{inventory::Inventory, medical::Medical, richmarine::RichMarine, weapons::ItemAllocator};
use serde_json::{Value, json};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn height(env: &Value, x: f64, z: f64) -> f64 {
    n(env, "slopeX") * x + n(env, "slopeZ") * z
}
fn snapshot(rm: &RichMarine, inv: &Inventory, alloc: &ItemAllocator, last: &Value) -> Value {
    let mut o = support::snapshot(&rm.rifleman, &rm.bridge, inv, alloc, last);
    o["rm"] = rm.state.clone();
    o["medical"] = rm.medical.state.clone();
    o["input"] = rm.input.clone();
    o["sharing"] = json!({"rMods":rm.sharing[0],"sMods":rm.sharing[1]});
    o
}
#[test]
fn rich_marine_complete_isolated_states() {
    let mut initial = Acc::new("richmarine constructors/isolated restores", Tol::EXACT);
    let mut replay = Acc::new("richmarine AI/rifleman/medical/rig", Tol::DEFAULT);
    let mut steps = 0;
    for c in Golden::load("infantry/richmarine.reference.json").cases() {
        let states = c["steps"].as_array().unwrap();
        let mut inv = Inventory::default();
        let mut alloc = ItemAllocator::default();
        let mut unit = c["input"]["unit"].clone();
        let body = ngc_infantry::marine::Marine::new(
            &json!({"role":unit["role"]}),
            Some(&|x, z| height(&c["input"]["env"], x, z)),
        );
        unit["body"] = body.state;
        let mut rm = RichMarine::new(&unit, &mut inv, None, &mut alloc);
        if c["input"]["noSelfAid"] == true {
            rm.state["noSelfAid"] = true.into();
        }
        rm.place(0.0, 0.0, 0.0, &unit["body"], &|x, z| height(&c["input"]["env"], x, z));
        // The inventory UID/weapon allocators are module-global in JS. Rebuild fresh on their recorded starting cursor.
        let first = &states[0]["state"];
        let start_uid = first["inventory"]["uid"].as_u64().unwrap();
        inv = Inventory { allocation: start_uid, ..Default::default() };
        let kit = ngc_infantry::richmarine::role_kit(unit["role"].as_str().unwrap()).unwrap();
        let before = alloc.next - 1;
        alloc.next = first["allocation"][1].as_u64().unwrap() - before;
        rm = RichMarine::new(&unit, &mut inv, None, &mut alloc);
        let _ = kit;
        if c["input"]["noSelfAid"] == true {
            rm.state["noSelfAid"] = true.into();
        }
        rm.place(0.0, 0.0, 0.0, &unit["body"], &|x, z| height(&c["input"]["env"], x, z));
        initial.json(&snapshot(&rm, &inv, &alloc, &Value::Null), first, &format!("{} constructor", c["name"]));
        for (i, step) in states.iter().enumerate() {
            let at = format!("{}/{i}", c["name"]);
            let state = &step["state"];
            let (r, b, newinv, newalloc) = support::restore(state);
            rm.rifleman = r;
            rm.bridge = b;
            inv = newinv;
            alloc = newalloc;
            rm.state = state["rm"].clone();
            rm.input = state["input"].clone();
            rm.sharing = [state["sharing"]["rMods"] == true, state["sharing"]["sMods"] == true];
            rm.medical = Medical::new(&json!({"massKg":state["medical"]["massKg"]}), 0);
            rm.medical.load_snapshot(state["medical"].clone(), state["rng"].as_u64().unwrap() as u32);
            let mut last = state["last"].clone();
            initial.json(&snapshot(&rm, &inv, &alloc, &last), state, &format!("{at} restored"));
            let cmd = &step["input"];
            last = match cmd["op"].as_str() {
                Some("place") => {
                    let p = &cmd["at"];
                    rm.place(f64_of(&p[0]), f64_of(&p[1]), f64_of(&p[2]), &unit["body"], &|x, z| {
                        height(&cmd["env"], x, z)
                    });
                    Value::Null
                }
                Some("medStep") => rm.med_step(f64_of(&cmd["dt"]), &mut inv),
                Some("hit") => rm.hit(&cmd["hit"], &mut inv),
                Some("medHit") => rm.med_hit(&cmd["hit"]),
                Some("patch") => {
                    if let Some(p) = cmd["medical"].as_object() {
                        for (k, v) in p {
                            rm.medical.state[k] = v.clone();
                        }
                    }
                    if let Some(p) = cmd["rm"].as_object() {
                        for (k, v) in p {
                            rm.state[k] = v.clone();
                        }
                    }
                    if let Some(p) = cmd["weapon"].as_object() {
                        for (k, v) in p {
                            rm.rifleman.slots[0].state[k] = v.clone();
                        }
                    }
                    Value::Null
                }
                Some("state") => {
                    let s = rm.state();
                    json!({"state":s,"canWalk":rm.can_walk(),"roundsLeft":rm.rounds_left(&mut inv)})
                }
                _ => rm.step(
                    f64_of(&cmd["dt"]),
                    &cmd["ai"],
                    &|x, z| height(&cmd["env"], x, z),
                    [f64_of(&cmd["steer"][0]), f64_of(&cmd["steer"][1])],
                    &cmd["want"],
                    &mut inv,
                    &mut alloc,
                ),
            };
            rm.bridge.refresh(&mut rm.rifleman, &mut inv);
            replay.json(&snapshot(&rm, &inv, &alloc, &last), &step["next"], &at);
            steps += 1;
        }
    }
    println!("{steps} isolated rich Marine steps");
    assert!(initial.report());
    assert!(replay.report());
}
