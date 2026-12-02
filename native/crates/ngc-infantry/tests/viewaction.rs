use ngc_core::three::{Euler, ObjId, Order, Quaternion, Vector3};
use ngc_geo::Model;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    animation::Spring,
    rifleman::Rifleman,
    viewmodel::{ActionState, HandSurfaces, HeldItems, InitialView, Placement, PlacementState},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap()
}
fn spring(v: &Value, p: &str, vel: &str) -> Spring {
    Spring { position: n(v, p), velocity: n(v, vel) }
}
fn state(v: &Value) -> PlacementState {
    let (k, l, m) = (&v["kick"], &v["lag"], &v["motion"]);
    PlacementState {
        t: n(v, "t"),
        kick: [spring(k, "z", "zv"), spring(k, "p", "pv")],
        lag: [spring(l, "x", "vx"), spring(l, "y", "vy")],
        gait: spring(m, "gait", "gaitV"),
        land: spring(m, "land", "landV"),
        side: spring(m, "side", "sideV"),
        forward: spring(m, "forward", "forwardV"),
        idle: n(m, "idle"),
        flash_t: n(v, "flashT"),
        bolt_t: n(v, "boltT"),
        swap_y: n(v, "swapY"),
        last_yaw: v["lastYaw"].as_f64(),
        last_pitch: v["lastPitch"].as_f64(),
        idle_time: v["idleTime"].as_f64(),
        flash_pending: v["flashPending"].as_bool().unwrap(),
        shots: v["shots"].as_u64().unwrap(),
        landings: v["landings"].as_u64().unwrap(),
    }
}
fn read(s: &PlacementState, p: &Placement) -> Value {
    let k = &s.kick;
    let l = &s.lag;
    let mut motion = json!({"t":s.t,"kick":{"z":k[0].position,"zv":k[0].velocity,"p":k[1].position,"pv":k[1].velocity},"lag":{"x":l[0].position,"vx":l[0].velocity,"y":l[1].position,"vy":l[1].velocity},"motion":{"gait":s.gait.position,"gaitV":s.gait.velocity,"land":s.land.position,"landV":s.land.velocity,"side":s.side.position,"sideV":s.side.velocity,"forward":s.forward.position,"forwardV":s.forward.velocity,"idle":s.idle},"flashT":s.flash_t,"boltT":s.bolt_t,"swapY":s.swap_y,"lastYaw":s.last_yaw,"lastPitch":s.last_pitch,"flashPending":s.flash_pending,"shots":s.shots,"landings":s.landings});
    if let Some(t) = s.idle_time {
        motion["idleTime"] = json!(t);
    }
    json!({"motion":motion,"placement":{"values":p.values,"position":[p.position.x,p.position.y,p.position.z],"quaternion":[p.quaternion.x,p.quaternion.y,p.quaternion.z,p.quaternion.w]}})
}
fn load_placement(v: &Value) -> Placement {
    let a = &v["position"];
    let q = &v["quaternion"];
    Placement {
        values: std::array::from_fn(|i| v["values"][i].as_f64().unwrap()),
        position: Vector3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()),
        quaternion: Quaternion::new(
            q[0].as_f64().unwrap(),
            q[1].as_f64().unwrap(),
            q[2].as_f64().unwrap(),
            q[3].as_f64().unwrap(),
        ),
        brass: vec![],
    }
}

fn v3(a: &Value) -> Vector3 {
    Vector3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())
}
fn q4(a: &Value) -> Quaternion {
    Quaternion::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap(), a[3].as_f64().unwrap())
}
fn transform(m: &Model, id: ObjId) -> Value {
    let b = &m.graph[id];
    let q = b.quaternion();
    let e = b.rotation();
    json!({"position":[b.position.x,b.position.y,b.position.z],"quaternion":[q.x,q.y,q.z,q.w],"rotation":[e.x,e.y,e.z,e.order.as_str()],"scale":[b.scale.x,b.scale.y,b.scale.z],"visible":b.visible})
}
fn load_transform(m: &mut Model, id: ObjId, t: &Value) {
    let b = &mut m.graph[id];
    b.position = v3(&t["position"]);
    b.scale = v3(&t["scale"]);
    b.visible = t["visible"] != false;
    let e = &t["rotation"];
    b.restore_rotation_pair(
        Euler::new(
            e[0].as_f64().unwrap(),
            e[1].as_f64().unwrap(),
            e[2].as_f64().unwrap(),
            Order::parse(e[3].as_str().unwrap()).unwrap(),
        ),
        q4(&t["quaternion"]),
    );
}
fn token(id: &Value, ids: &BTreeMap<i64, Arc<()>>) -> Option<Arc<()>> {
    id.as_i64().map(|id| ids[&id].clone())
}
fn id(token: Option<&Arc<()>>, ids: &BTreeMap<i64, Arc<()>>) -> Value {
    token.map_or(Value::Null, |token| json!(ids.iter().find(|(_, a)| Arc::ptr_eq(a, token)).unwrap().0))
}
fn restore(vm: &mut InitialView, s: &Value, ids: &BTreeMap<i64, Arc<()>>, surfaces: &mut HandSurfaces) -> ActionState {
    for (i, side) in ["L", "R"].iter().enumerate() {
        let a = &s["arms"][side];
        for (key, obj) in [("up", vm.arms[i].upper), ("fo", vm.arms[i].forearm), ("hand", vm.arms[i].hand)] {
            load_transform(&mut vm.model, obj, &a[key]);
        }
        let p = &a["pose"];
        vm.hands[i].fit(
            &mut vm.model,
            surfaces,
            n(&p["fit"], "gripR"),
            p["fit"]["trigger"] == true,
            p["fit"]["thumb"].as_str().unwrap(),
        );
        vm.hands[i].set_pose(&mut vm.model, n(p, "open"), n(p, "index"));
        vm.hands[i].set_rail(&mut vm.model, n(p, "rail"));
    }
    load_transform(&mut vm.model, vm.weapon.group, &s["weapon"]["group"]);
    for (name, t) in s["weapon"]["parts"].as_object().unwrap() {
        let obj = vm.weapon.part(name).unwrap();
        load_transform(&mut vm.model, obj, t);
        if let Some((_, raw)) = vm.weapon.visible_values.iter_mut().find(|(oid, _)| *oid == obj) {
            *raw = t.get("visible").cloned();
        }
    }
    ActionState {
        profile: ngc_infantry::viewmodel::ActionProfile::Source,
        last_view_weapon: None,
        last_action: token(&s["last"], ids),
        transition: n(s, "transition"),
        from_pos: std::array::from_fn(|i| v3(&s["arms"][if i == 0 { "L" } else { "R" }]["fromPos"])),
        from_q: std::array::from_fn(|i| q4(&s["arms"][if i == 0 { "L" } else { "R" }]["fromQ"])),
        offset: std::array::from_fn(|i| s["offset"][i].as_f64().unwrap()),
        transitions: s["transitions"].as_u64().unwrap(),
        action: s["action"].as_str().map(str::to_owned),
        progress: n(s, "progress"),
        state: s["state"].clone(),
        mag_offset: s["magOffset"].as_array().map(|a| std::array::from_fn(|i| a[i].as_f64().unwrap())),
        barrel_offset: s["barrelOffset"].as_array().map(|a| std::array::from_fn(|i| a[i].as_f64().unwrap())),
        held: HeldItems {
            group: s["held"]["group"] == true,
            magazine: s["held"]["magazine"] == true,
            round: s["held"]["round"] == true,
        },
    }
}
fn pose(vm: &InitialView, a: &ActionState, r: &Rifleman, ids: &BTreeMap<i64, Arc<()>>) -> Value {
    let arms=["L","R"].iter().enumerate().map(|(i,side)|{let p=&vm.hands[i].pose;let q=a.from_q[i];let v=a.from_pos[i];(side.to_string(),json!({"up":transform(&vm.model,vm.arms[i].upper),"fo":transform(&vm.model,vm.arms[i].forearm),"hand":transform(&vm.model,vm.arms[i].hand),"fromPos":[v.x,v.y,v.z],"fromQ":[q.x,q.y,q.z,q.w],"pose":{"fit":{"gripR":vm.hands[i].fit_options().0,"trigger":vm.hands[i].fit_options().1,"thumb":vm.hands[i].fit_options().2},"open":p.open,"index":p.index,"rail":p.rail,"wrist":[p.wrist.x,p.wrist.y,p.wrist.z],"weights":p.weights}}))}).collect::<serde_json::Map<String,Value>>();
    let parts = vm
        .weapon
        .named_parts()
        .iter()
        .map(|(name, obj)| {
            let mut v = transform(&vm.model, *obj);
            if let Some((_, raw)) = vm.weapon.visible_values.iter().find(|(oid, _)| oid == obj) {
                if let Some(raw) = raw {
                    v["visible"] = raw.clone();
                } else {
                    v.as_object_mut().unwrap().remove("visible");
                }
            }
            (name.clone(), v)
        })
        .collect::<serde_json::Map<String, Value>>();
    json!({"offset":a.offset,"last":id(a.last_action.as_ref(),ids),"current":id(r.cur().filter(|w|w.busy()).map(|w|&w.action_identity),ids),"transition":a.transition,"transitions":a.transitions,"action":a.action,"progress":a.progress,"state":a.state,"magOffset":a.mag_offset,"barrelOffset":a.barrel_offset,"held":{"group":a.held.group,"magazine":a.held.magazine,"round":a.held.round},"arms":arms,"weapon":{"group":transform(&vm.model,vm.weapon.group),"parts":parts}})
}
#[test]
fn source_action_identity_mechanical_and_hand_loop_from_every_recorded_state() {
    let mut before = Acc::new("action raw identity/transforms/mechanical restoration", Tol::EXACT);
    let mut after = Acc::new("action independent transitions/parts/hand poses", Tol::DEFAULT);
    let mut surfaces = HandSurfaces::new();
    let mut steps = 0;
    for c in Golden::load("infantry/viewaction.reference.json").cases() {
        let init = &c["input"];
        let (mut r, _) = Rifleman::simple(init, &mut ItemAllocator::default());
        r.state["slot"] = init["slot"].clone();
        r.state["glMode"] = init["gl"].clone();
        if init["bare"] == true {
            r.slots[0].gl = None;
        }
        let mut vm = InitialView::new(&r, &mut surfaces);
        for (i, step) in c["steps"].as_array().unwrap().iter().enumerate() {
            let s = &step["state"];
            let game = &s["game"];
            r.load_snapshot(&game["rifleman"], &game["soldier"], &game["slots"]);
            let mut ids = s["registry"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| (row[0].as_i64().unwrap(), Arc::new(())))
                .collect::<BTreeMap<_, _>>();
            if let Some(t) = token(&s["pose"]["current"], &ids) {
                r.cur_mut().unwrap().action_identity = t;
            }
            let mut action = restore(&mut vm, &s["pose"], &ids, &mut surfaces);
            let mut motion = state(&s["motion"]);
            let mut placement = load_placement(&s["placement"]);
            let label = format!("{}/{i}", c["name"].as_str().unwrap());
            before.json(&pose(&vm, &action, &r, &ids), &s["pose"], &label);
            before.json(&read(&motion, &placement), &json!({"motion":s["motion"],"placement":s["placement"]}), &label);
            let cmd = &step["input"];
            if cmd["op"] == "reset" {
                motion.reset();
                action.reset();
            } else {
                for (k, v) in cmd["soldier"].as_object().into_iter().flatten() {
                    r.soldier.state[k] = v.clone();
                }
                for (k, v) in cmd["carrier"].as_object().into_iter().flatten() {
                    let slot = r.state["slot"].as_u64().unwrap() as usize;
                    r.slots[slot].state[k] = v.clone();
                }
                for (k, v) in cmd["weapon"].as_object().into_iter().flatten() {
                    r.cur_mut().unwrap().state[k] = v.clone();
                }
                if let Some(newid) = cmd.get("id") {
                    let value = if let Some(id) = newid.as_i64() {
                        let identity = ids.entry(id).or_insert_with(|| Arc::new(())).clone();
                        r.cur_mut().unwrap().action_identity = identity;
                        let mut act = s["registry"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|row| row[0] == id)
                            .map(|row| row[1].clone())
                            .unwrap_or_else(|| cmd["act"].clone());
                        if let Some(fields) = cmd["act"].as_object() {
                            for (k, v) in fields {
                                act[k] = v.clone();
                            }
                        }
                        act
                    } else {
                        Value::Null
                    };
                    r.cur_mut().unwrap().state["act"] = value;
                }
                if let Some(p) = cmd["progress"].as_f64() {
                    let w = r.cur_mut().unwrap();
                    w.state["act"]["t"] = json!(p * n(&w.state["act"], "dur"));
                }
                let cls = if r.state["glMode"] == true && r.carrier().unwrap().gl.is_some() {
                    "gl"
                } else {
                    r.carrier().unwrap().def()["cls"].as_str().unwrap()
                };
                placement = motion.step(n(cmd, "dt"), &r, cls, &vm.weapon.sight, &[]);
                action.step(
                    n(cmd, "dt"),
                    &r,
                    &placement,
                    &motion,
                    &mut vm.model,
                    &mut vm.weapon,
                    &vm.arms,
                    &mut vm.hands,
                    &mut surfaces,
                );
            }
            after.json(&pose(&vm, &action, &r, &ids), &step["next"]["pose"], &label);
            after.json(
                &read(&motion, &placement),
                &json!({"motion":step["next"]["motion"],"placement":step["next"]["placement"]}),
                &label,
            );
            steps += 1;
        }
    }
    println!("{steps} independent action/mechanical/hand steps");
    assert!(before.report() & after.report());
}
