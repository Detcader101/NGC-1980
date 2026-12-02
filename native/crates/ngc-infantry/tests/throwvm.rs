#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_core::three::{Euler, ObjId, Order, Quaternion, Vector3};
use ngc_geo::Model;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    rifleman::Rifleman,
    throwvm::ThrowOverlay,
    viewmodel::{HandSurfaces, InitialView},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
fn vec(v: &Value) -> Vector3 {
    Vector3::new(v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap())
}
fn array(v: Vector3) -> [f64; 3] {
    [v.x, v.y, v.z]
}
fn transform(model: &Model, id: ObjId) -> Value {
    let o = &model.graph[id];
    let e = o.rotation();
    let q = o.quaternion();
    json!({"position":array(o.position),"scale":array(o.scale),"rotation":[e.x,e.y,e.z,e.order.as_str()],"quaternion":[q.x,q.y,q.z,q.w],"visible":o.visible})
}
fn restore(model: &mut Model, id: ObjId, v: &Value) {
    let e = &v["rotation"];
    let q = &v["quaternion"];
    let o = &mut model.graph[id];
    o.position = vec(&v["position"]);
    o.scale = vec(&v["scale"]);
    o.visible = v["visible"].as_bool().unwrap();
    o.restore_rotation_pair(
        Euler::new(
            e[0].as_f64().unwrap(),
            e[1].as_f64().unwrap(),
            e[2].as_f64().unwrap(),
            Order::parse(e[3].as_str().unwrap()).unwrap(),
        ),
        Quaternion::new(q[0].as_f64().unwrap(), q[1].as_f64().unwrap(), q[2].as_f64().unwrap(), q[3].as_f64().unwrap()),
    );
}
fn fresh(surfaces: &mut HandSurfaces) -> (InitialView, ThrowOverlay) {
    let (mut r, _) = Rifleman::simple(&json!({"loadout":"range","seed":1980}), &mut ItemAllocator::default());
    r.soldier.state["ads"] = json!(1);
    let mut vm = InitialView::new(&r, surfaces);
    let t = ThrowOverlay::new(&mut vm.model, &vm.arms);
    (vm, t)
}
fn list(model: &Model, t: &ThrowOverlay) -> Vec<ObjId> {
    let mut list = model.graph.subtree(t.held);
    list.extend([t.ring_l, t.fly_spoon]);
    list
}
fn read(vm: &mut InitialView, t: &ThrowOverlay, time: f64) -> Value {
    vm.model.update_matrix_world();
    let arms=vm.arms.iter().map(|a|(a.side.clone(),json!({"upper":transform(&vm.model,a.upper),"forearm":transform(&vm.model,a.forearm),"hand":transform(&vm.model,a.hand),"shoulder":array(a.shoulder),"pole":array(a.pole)}))).collect::<serde_json::Map<String,Value>>();
    let color = vm.model.material(&vm.model.scene.meshes[&t.smoke_top].material).unwrap().color;
    let mut physics = json!({"v":t.fly_spin});
    if let Some(time) = t.fly_time {
        physics["t"] = json!(time);
    }
    json!({"k":t.k,"rel":array(t.rel),"time":time,"flyVelocity":array(t.fly_velocity),"flyPhysics":physics,"weapon":transform(&vm.model,vm.weapon.group),"objects":list(&vm.model,t).iter().map(|id|transform(&vm.model,*id)).collect::<Vec<_>>(),"top":[color.r,color.g,color.b],"arms":arms})
}
fn load(vm: &mut InitialView, t: &mut ThrowOverlay, v: &Value) {
    t.k = v["k"].as_f64().unwrap();
    t.rel = vec(&v["rel"]);
    t.fly_velocity = vec(&v["flyVelocity"]);
    t.fly_spin = v["flyPhysics"]["v"].as_f64().unwrap();
    t.fly_time = v["flyPhysics"]["t"].as_f64();
    restore(&mut vm.model, vm.weapon.group, &v["weapon"]);
    for (i, id) in list(&vm.model, t).into_iter().enumerate() {
        restore(&mut vm.model, id, &v["objects"][i]);
    }
    let c = &v["top"];
    let mat = vm.model.scene.meshes[&t.smoke_top].material.clone();
    vm.model.material_mut(&mat).unwrap().color =
        ngc_core::three::Color::rgb(c[0].as_f64().unwrap(), c[1].as_f64().unwrap(), c[2].as_f64().unwrap());
    for a in &mut vm.arms {
        let v = &v["arms"][&a.side];
        for (k, id) in [("upper", a.upper), ("forearm", a.forearm), ("hand", a.hand)] {
            restore(&mut vm.model, id, &v[k]);
        }
        a.shoulder = vec(&v["shoulder"]);
        a.pole = vec(&v["pole"]);
    }
}
#[test]
fn source_grenade_drill_display_models() {
    let (mut vm, t) = fresh(&mut HandSurfaces::new());
    vm.model.update_matrix_world();
    let golden = Golden::load("infantry/throwvm.reference.json");
    let c = golden.cases().find(|c| c["input"]["fn"] == "model").unwrap();
    let ids = list(&vm.model, &t);
    let mut tally = geometry::Tally::default();
    let mut acc = Acc::new("throw display Model transforms/materials", Tol::DEFAULT);
    let mut got = vec![];
    for (i, id) in ids.iter().enumerate() {
        let o = &vm.model.graph[*id];
        let mut row = json!({"name":o.name,"parent":o.parent().and_then(|p|ids.iter().position(|id|*id==p)).map(|i|i as i64).unwrap_or(-1),"transform":transform(&vm.model,*id)});
        if let Some(mesh) = vm.model.scene.meshes.get(id) {
            tally.add(geometry::check_geometry(
                &format!("throw/{i}"),
                &mesh.geometry,
                &c["output"][i]["geometry"],
                false,
            ));
            let mat = vm.model.material(&mesh.material).unwrap();
            row["material"] = json!({"color":[mat.color.r,mat.color.g,mat.color.b],"flatShading":mat.flat_shading,"type":"MeshLambertMaterial"});
        }
        got.push(row);
    }
    let mut want = c["output"].clone();
    for row in want.as_array_mut().unwrap() {
        row.as_object_mut().unwrap().remove("geometry");
    }
    acc.json(&json!(got), &want, "throw/model");
    println!("{}", tally.summary("throw display source buffers"));
    assert!(acc.report());
}
#[test]
fn source_grenade_drill_from_every_recorded_state() {
    let mut cache = HandSurfaces::new();
    let mut before = Acc::new("throw overlay raw state/rig restoration", Tol::EXACT);
    let mut after = Acc::new("throw overlay independent drill/spoon/release step", Tol::DEFAULT);
    let mut count = 0;
    for c in Golden::load("infantry/throwvm.reference.json").cases() {
        let Some(steps) = c["steps"].as_array() else {
            continue;
        };
        for (i, p) in steps.iter().enumerate() {
            let (mut vm, mut t) = fresh(&mut cache);
            load(&mut vm, &mut t, &p["state"]);
            let mut time = p["state"]["time"].as_f64().unwrap();
            let name = format!("{}/{i}", c["name"].as_str().unwrap());
            before.json(&read(&mut vm, &t, time), &p["state"], &name);
            let cmd = &p["input"];
            if cmd["op"] == "spoon" {
                t.spoon(&mut vm.model, &vm.arms);
            } else {
                let dt = cmd["dt"].as_f64().unwrap();
                time += dt;
                t.update(
                    dt,
                    cmd["st"].as_object().map(|_| &cmd["st"]),
                    cmd["lower"] == true,
                    time,
                    &mut vm.model,
                    &vm.arms,
                    &vm.hands,
                    Some(vm.weapon.group),
                );
            }
            after.json(&read(&mut vm, &t, time), &p["next"], &name);
            count += 1;
        }
    }
    assert_eq!(count, 160);
    assert!(before.report() & after.report());
}
