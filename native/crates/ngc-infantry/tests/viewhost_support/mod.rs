#![allow(dead_code)]
use ngc_core::three::{Euler, ObjId, Order, Quaternion, Vector3};
use ngc_geo::Model;
use ngc_infantry::{
    animation::Spring,
    rifleman::Rifleman,
    viewmodel::{ActionState, HandSurfaces, HeldItems, Placement, PlacementState, Viewmodel},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};
pub fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap()
}
pub fn spring(v: &Value, p: &str, vel: &str) -> Spring {
    Spring { position: n(v, p), velocity: n(v, vel) }
}
pub fn state(v: &Value) -> PlacementState {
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
pub fn read(s: &PlacementState, p: &Placement) -> Value {
    let k = &s.kick;
    let l = &s.lag;
    let mut motion = json!({"t":s.t,"kick":{"z":k[0].position,"zv":k[0].velocity,"p":k[1].position,"pv":k[1].velocity},"lag":{"x":l[0].position,"vx":l[0].velocity,"y":l[1].position,"vy":l[1].velocity},"motion":{"gait":s.gait.position,"gaitV":s.gait.velocity,"land":s.land.position,"landV":s.land.velocity,"side":s.side.position,"sideV":s.side.velocity,"forward":s.forward.position,"forwardV":s.forward.velocity,"idle":s.idle},"flashT":s.flash_t,"boltT":s.bolt_t,"swapY":s.swap_y,"lastYaw":s.last_yaw,"lastPitch":s.last_pitch,"flashPending":s.flash_pending,"shots":s.shots,"landings":s.landings});
    if let Some(t) = s.idle_time {
        motion["idleTime"] = json!(t);
    }
    json!({"motion":motion,"placement":{"values":p.values,"position":[p.position.x,p.position.y,p.position.z],"quaternion":[p.quaternion.x,p.quaternion.y,p.quaternion.z,p.quaternion.w]}})
}
pub fn load_placement(v: &Value) -> Placement {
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

pub fn v3(a: &Value) -> Vector3 {
    Vector3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())
}
pub fn q4(a: &Value) -> Quaternion {
    Quaternion::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap(), a[3].as_f64().unwrap())
}
pub fn transform(m: &Model, id: ObjId) -> Value {
    let b = &m.graph[id];
    let q = b.quaternion();
    let e = b.rotation();
    json!({"position":[b.position.x,b.position.y,b.position.z],"quaternion":[q.x,q.y,q.z,q.w],"rotation":[e.x,e.y,e.z,e.order.as_str()],"scale":[b.scale.x,b.scale.y,b.scale.z],"visible":b.visible})
}
pub fn load_transform(m: &mut Model, id: ObjId, t: &Value) {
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
pub fn token(id: &Value, ids: &BTreeMap<String, Arc<()>>) -> Option<Arc<()>> {
    (!id.is_null()).then(|| ids[&id.to_string()].clone())
}
pub fn id(token: Option<&Arc<()>>, ids: &BTreeMap<String, Arc<()>>) -> Value {
    token.map_or(Value::Null, |token| {
        serde_json::from_str(ids.iter().find(|(_, a)| Arc::ptr_eq(a, token)).unwrap().0).unwrap()
    })
}
pub fn restore(
    vm: &mut Viewmodel,
    s: &Value,
    ids: &BTreeMap<String, Arc<()>>,
    surfaces: &mut HandSurfaces,
) -> ActionState {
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
    load_transform(&mut vm.model, vm.weapons[vm.active.unwrap()].1.group, &s["weapon"]["group"]);
    for (name, t) in s["weapon"]["parts"].as_object().unwrap() {
        let obj = vm.weapons[vm.active.unwrap()].1.part(name).unwrap();
        load_transform(&mut vm.model, obj, t);
        if let Some((_, raw)) = vm.weapons[vm.active.unwrap()].1.visible_values.iter_mut().find(|(oid, _)| *oid == obj)
        {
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
pub fn pose(vm: &Viewmodel, a: &ActionState, r: &Rifleman, ids: &BTreeMap<String, Arc<()>>) -> Value {
    let arms=["L","R"].iter().enumerate().map(|(i,side)|{let p=&vm.hands[i].pose;let q=a.from_q[i];let v=a.from_pos[i];(side.to_string(),json!({"up":transform(&vm.model,vm.arms[i].upper),"fo":transform(&vm.model,vm.arms[i].forearm),"hand":transform(&vm.model,vm.arms[i].hand),"fromPos":[v.x,v.y,v.z],"fromQ":[q.x,q.y,q.z,q.w],"pose":{"fit":{"gripR":vm.hands[i].fit_options().0,"trigger":vm.hands[i].fit_options().1,"thumb":vm.hands[i].fit_options().2},"open":p.open,"index":p.index,"rail":p.rail,"wrist":[p.wrist.x,p.wrist.y,p.wrist.z],"weights":p.weights}}))}).collect::<serde_json::Map<String,Value>>();
    let parts = vm.weapons[vm.active.unwrap()]
        .1
        .named_parts()
        .iter()
        .map(|(name, obj)| {
            let mut v = transform(&vm.model, *obj);
            if let Some((_, raw)) = vm.weapons[vm.active.unwrap()].1.visible_values.iter().find(|(oid, _)| oid == obj) {
                if let Some(raw) = raw {
                    v["visible"] = raw.clone();
                } else {
                    v.as_object_mut().unwrap().remove("visible");
                }
            }
            (name.clone(), v)
        })
        .collect::<serde_json::Map<String, Value>>();
    json!({"offset":a.offset,"last":id(a.last_action.as_ref(),ids),"current":id(r.cur().filter(|w|w.busy()).map(|w|&w.action_identity),ids),"transition":a.transition,"transitions":a.transitions,"action":a.action,"progress":a.progress,"state":a.state,"magOffset":a.mag_offset,"barrelOffset":a.barrel_offset,"held":{"group":a.held.group,"magazine":a.held.magazine,"round":a.held.round},"arms":arms,"weapon":{"group":transform(&vm.model,vm.weapons[vm.active.unwrap()].1.group),"parts":parts}})
}
