mod viewhost_support;
use ngc_core::{rng::Mulberry32, three::ObjId};
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    humanfig::HumanFigures,
    rifleman::Rifleman,
    viewmodel::{Brass, ViewEvent, ViewLibrary, Viewmodel},
    weaponmodels,
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};
use viewhost_support as p;
fn warmed(r: &mut Rifleman, library: &mut ViewLibrary, figures: &mut HumanFigures) -> Viewmodel {
    let mut rng = Mulberry32::new(1980);
    let mut random = || rng.next_f64();
    let mut vm = Viewmodel::new(library, figures, &mut random);
    for slot in [0, 1, 2, 3] {
        r.state["slot"] = json!(slot);
        vm.update(0.0, r, &[], library, figures, &mut random);
    }
    r.state["slot"] = json!(0);
    let gl = r.slots[0].gl.take();
    vm.update(0.0, r, &[], library, figures, &mut random);
    r.slots[0].gl = gl;
    vm.update(0.0, r, &[], library, figures, &mut random);
    vm
}
fn part_transforms(vm: &Viewmodel, i: usize) -> Value {
    let w = &vm.weapons[i].1;
    Value::Object(
        w.named_parts()
            .iter()
            .map(|(name, id)| {
                let mut v = p::transform(&vm.model, *id);
                if let Some((_, raw)) = w.visible_values.iter().find(|(obj, _)| id == obj) {
                    if let Some(raw) = raw {
                        v["visible"] = raw.clone();
                    } else {
                        v.as_object_mut().unwrap().remove("visible");
                    }
                }
                (name.clone(), v)
            })
            .collect(),
    )
}
fn body(vm: &Viewmodel, b: &Brass) -> Value {
    let v = b.velocity;
    json!({"id":b.allocation,"fit":b.fit,"mesh":p::transform(&vm.model,b.mesh),"v":[v.x,v.y,v.z],"w":b.spin,"t":b.time})
}
fn effect(vm: &Viewmodel, events: &BTreeMap<i64, ViewEvent>) -> Value {
    let eid = |event: &ViewEvent| *events.iter().find(|(_, e)| Arc::ptr_eq(event, e)).unwrap().0;
    let animation = json!({"action":vm.action.action,"progress":vm.action.progress,"shots":vm.motion.shots,"landings":vm.motion.landings,"queued":vm.events.queued(),"dropped":vm.events.dropped,"cachedWeapons":vm.weapons.len(),"brass":vm.brass.len(),"brassAllocated":vm.brass_allocated,"transitions":vm.action.transitions});
    let models = vm
        .weapons
        .iter()
        .enumerate()
        .map(|(i, (key, w))| json!([key,{"group":p::transform(&vm.model,w.group),"parts":part_transforms(vm,i)}]))
        .collect::<Vec<_>>();
    let objects = |objects: &[(String, ObjId)]| {
        objects.iter().map(|(key, id)| json!([key, p::transform(&vm.model, *id)])).collect::<Vec<_>>()
    };
    json!({"rootVisible":vm.model.graph[vm.root].visible,"key":vm.key,"cls":vm.cls,"animation":animation,"flash":p::transform(&vm.model,vm.flash),"models":models,"magazines":objects(&vm.magazines),"rounds":objects(&vm.rounds),"brass":vm.brass.iter().map(|b|body(vm,b)).collect::<Vec<_>>(),"pool":vm.brass_pool.iter().map(|(key,bs)|json!([key,bs.iter().map(|b|body(vm,b)).collect::<Vec<_>>()])).collect::<Vec<_>>(),"queue":vm.events.events().map(eid).collect::<Vec<_>>(),"seen":events.iter().filter(|(_,e)|vm.events.has_seen(e)).map(|(id,_)|id).collect::<Vec<_>>()})
}
fn load_body(vm: &mut Viewmodel, b: &Value) -> Brass {
    let mesh = weaponmodels::add_item_model(&mut vm.model, vm.root, b["fit"].as_str().unwrap(), &json!({}));
    vm.model.graph.remove(vm.root, mesh);
    p::load_transform(&mut vm.model, mesh, &b["mesh"]);
    Brass {
        allocation: b["id"].as_u64().unwrap(),
        mesh,
        fit: b["fit"].as_str().unwrap().into(),
        velocity: p::v3(&b["v"]),
        spin: p::n(b, "w"),
        time: p::n(b, "t"),
    }
}
fn effects_restore(vm: &mut Viewmodel, s: &Value, figures: &mut HumanFigures, events: &BTreeMap<i64, ViewEvent>) {
    let key = s["key"].as_str().unwrap();
    let gl = key == "M16A1/M203";
    vm.set_weapon(if gl { "M16A1" } else { key }, gl, figures, &mut || 0.5);
    vm.cls = s["cls"].as_str().unwrap().into();
    vm.model.graph[vm.root].visible = s["rootVisible"] == true;
    for (i, row) in s["models"].as_array().unwrap().iter().enumerate() {
        assert_eq!(vm.weapons[i].0, row[0]);
        let id = vm.weapons[i].1.group;
        p::load_transform(&mut vm.model, id, &row[1]["group"]);
        for (name, t) in row[1]["parts"].as_object().unwrap() {
            let obj = vm.weapons[i].1.part(name).unwrap();
            p::load_transform(&mut vm.model, obj, t);
            if let Some((_, raw)) = vm.weapons[i].1.visible_values.iter_mut().find(|(oid, _)| *oid == obj) {
                *raw = t.get("visible").cloned();
            }
        }
    }
    for (field, objects) in [("magazines", vm.magazines.clone()), ("rounds", vm.rounds.clone())] {
        for (i, row) in s[field].as_array().unwrap().iter().enumerate() {
            assert_eq!(objects[i].0, row[0]);
            p::load_transform(&mut vm.model, objects[i].1, &row[1]);
        }
    }
    p::load_transform(&mut vm.model, vm.flash, &s["flash"]);
    vm.brass.clear();
    vm.brass_pool.clear();
    for b in s["brass"].as_array().unwrap() {
        let b = load_body(vm, b);
        vm.model.graph.add(vm.root, b.mesh);
        vm.brass.push(b);
    }
    for row in s["pool"].as_array().unwrap() {
        let mut bs = vec![];
        for b in row[1].as_array().unwrap() {
            bs.push(load_body(vm, b));
        }
        vm.brass_pool.push((row[0].as_str().unwrap().into(), bs));
    }
    vm.brass_allocated = s["animation"]["brassAllocated"].as_u64().unwrap();
    let refs = |field: &str| {
        s[field].as_array().unwrap().iter().map(|id| events[&id.as_i64().unwrap()].clone()).collect::<Vec<_>>()
    };
    vm.events.restore("body", s["animation"]["dropped"].as_u64().unwrap(), &refs("queue"), &refs("seen"));
}
#[test]
fn retained_vm_effects_and_caches_from_every_recorded_source_state() {
    let mut before = Acc::new("VM full raw pose/effect/cache/stream restore", Tol::EXACT);
    let mut after = Acc::new("VM independently stepped retained host/effects", Tol::DEFAULT);
    let mut cursors = Acc::new("VM stepped global stream cursor", Tol::EXACT);
    let mut count = 0;
    for c in Golden::load("infantry/viewhost.reference.json").cases() {
        for (index, step) in c["steps"].as_array().unwrap().iter().enumerate() {
            let s = &step["state"];
            let init = &c["input"];
            let (mut r, _) = Rifleman::simple(init, &mut ItemAllocator::default());
            let mut library = ViewLibrary::default();
            let mut figures = HumanFigures::new();
            let mut vm = warmed(&mut r, &mut library, &mut figures);
            let game = &s["game"];
            r.load_snapshot(&game["rifleman"], &game["soldier"], &game["slots"]);
            let mut ids = s["registry"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| (row[0].to_string(), Arc::new(())))
                .collect::<BTreeMap<_, _>>();
            if let Some(token) = p::token(&s["pose"]["current"], &ids) {
                r.cur_mut().unwrap().action_identity = token;
            }
            let mut events = s["events"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| (row[0].as_i64().unwrap(), Arc::new(row[1].clone())))
                .collect::<BTreeMap<_, _>>();
            effects_restore(&mut vm, &s["effects"], &mut figures, &events);
            vm.action = p::restore(&mut vm, &s["pose"], &ids, &mut library.surfaces);
            vm.motion = p::state(&s["motion"]);
            let placement = p::load_placement(&s["placement"]);
            let mut rng = Mulberry32::new(s["rng"].as_u64().unwrap() as u32);
            let label = format!("{}/{index}", c["name"].as_str().unwrap());
            before.json(&p::read(&vm.motion, &placement)["motion"], &s["motion"], &label);
            before.json(&p::pose(&vm, &vm.action, &r, &ids), &s["pose"], &label);
            before.json(&effect(&vm, &events), &s["effects"], &label);
            let cmd = &step["input"];
            match cmd["op"].as_str() {
                Some("reset") => vm.reset_motion(),
                Some("render") => vm.rendered(),
                _ => {
                    if let Some(slot) = cmd.get("slot") {
                        if let Some(w) = r.cur_mut() {
                            w.state["act"] = Value::Null;
                        }
                        r.state["slot"] = slot.clone();
                        r.state["glMode"] = json!(cmd["gl"] == true);
                    }
                    for (k, v) in cmd["soldier"].as_object().into_iter().flatten() {
                        r.soldier.state[k] = v.clone();
                    }
                    if let Some(swap) = cmd.get("swap") {
                        r.state["swap"] = swap.clone();
                    }
                    if let Some(id) = cmd.get("id") {
                        if let Some(w) = r.cur_mut() {
                            if !id.is_null() {
                                w.state["act"] = s["registry"]
                                    .as_array()
                                    .unwrap()
                                    .iter()
                                    .find(|row| row[0] == *id)
                                    .map(|row| row[1].clone())
                                    .unwrap_or_else(|| cmd["act"].clone());
                                w.action_identity = ids.entry(id.to_string()).or_insert_with(|| Arc::new(())).clone();
                            } else {
                                w.state["act"] = Value::Null;
                            }
                        }
                    }
                    if let Some(progress) = cmd["progress"].as_f64() {
                        let w = r.cur_mut().unwrap();
                        w.state["act"]["t"] = json!(progress * p::n(&w.state["act"], "dur"));
                    }
                    for row in cmd["events"].as_array().into_iter().flatten() {
                        events.entry(row[0].as_i64().unwrap()).or_insert_with(|| Arc::new(row[1].clone()));
                    }
                    let refs = cmd["refs"]
                        .as_array()
                        .map(|ids| ids.iter().map(|id| events[&id.as_i64().unwrap()].clone()).collect::<Vec<_>>())
                        .unwrap_or_default();
                    if cmd["op"] == "enqueue" {
                        vm.enqueue_events(&refs);
                    } else {
                        vm.update(p::n(cmd, "dt"), &r, &refs, &mut library, &mut figures, &mut || rng.next_f64());
                    }
                }
            }
            after.json(&p::read(&vm.motion, &placement)["motion"], &step["next"]["motion"], &label);
            after.json(&p::pose(&vm, &vm.action, &r, &ids), &step["next"]["pose"], &label);
            after.json(&effect(&vm, &events), &step["next"]["effects"], &label);
            cursors.json(&json!(rng.state()), &step["next"]["rng"], &label);
            count += 1;
        }
    }
    println!("{count} independent full VM/effect steps");
    assert!(before.report() & after.report() & cursors.report());
}
