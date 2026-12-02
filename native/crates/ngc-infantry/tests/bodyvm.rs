use ngc_core::three::{Euler, ObjId, Order, Quaternion, Vector3};
use ngc_geo::Model;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    bodyvm::BodyOverlay,
    rifleman::Rifleman,
    viewmodel::{HandSurfaces, InitialView},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
fn vec(v: &Value) -> Vector3 {
    Vector3::new(v[0].as_f64().unwrap(), v[1].as_f64().unwrap(), v[2].as_f64().unwrap())
}
fn transform(model: &Model, id: ObjId) -> Value {
    let o = &model.graph[id];
    let e = o.rotation();
    let q = o.quaternion();
    json!({"position":[o.position.x,o.position.y,o.position.z],"scale":[o.scale.x,o.scale.y,o.scale.z],"rotation":[e.x,e.y,e.z,e.order.as_str()],"quaternion":[q.x,q.y,q.z,q.w],"visible":o.visible})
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
fn fresh(surfaces: &mut HandSurfaces) -> (InitialView, BodyOverlay) {
    let (mut r, _) = Rifleman::simple(&json!({"loadout":"range","seed":1980}), &mut ItemAllocator::default());
    r.soldier.state["ads"] = json!(1);
    let mut vm = InitialView::new(&r, surfaces);
    let b = BodyOverlay::new(&mut vm.model, vm.arms[1].hand);
    (vm, b)
}
fn read(vm: &mut InitialView, b: &BodyOverlay) -> Value {
    vm.model.update_matrix_world();
    let arms=vm.arms.iter().enumerate().map(|(i,a)|{let h=&vm.hands[i].pose;(a.side.clone(),json!({"upper":transform(&vm.model,a.upper),"forearm":transform(&vm.model,a.forearm),"hand":transform(&vm.model,a.hand),"shoulder":[a.shoulder.x,a.shoulder.y,a.shoulder.z],"pole":[a.pole.x,a.pole.y,a.pole.z],"open":h.open,"index":h.index,"rail":h.rail,"wrist":[h.wrist.x,h.wrist.y,h.wrist.z],"weights":h.weights}))}).collect::<serde_json::Map<String,Value>>();
    json!({"overlay":{"k":b.k,"mode":b.mode,"t":b.t,"swimPh":b.swim_ph,"scullPh":b.scull_ph},"last":b.last,"weapon":transform(&vm.model,vm.weapon.group),"pad":transform(&vm.model,b.pad),"arms":arms})
}
fn load(vm: &mut InitialView, b: &mut BodyOverlay, v: &Value) {
    let p = &v["overlay"];
    b.k = p["k"].as_f64().unwrap();
    b.t = p["t"].as_f64().unwrap();
    b.mode = p["mode"].as_str().map(str::to_owned);
    b.swim_ph = p["swimPh"].as_f64().unwrap();
    b.scull_ph = p["scullPh"].as_f64().unwrap();
    b.last = v["last"].clone();
    restore(&mut vm.model, vm.weapon.group, &v["weapon"]);
    restore(&mut vm.model, b.pad, &v["pad"]);
    for i in 0..2 {
        let a = &mut vm.arms[i];
        let v = &v["arms"][&a.side];
        for (k, id) in [("upper", a.upper), ("forearm", a.forearm), ("hand", a.hand)] {
            restore(&mut vm.model, id, &v[k]);
        }
        a.shoulder = vec(&v["shoulder"]);
        a.pole = vec(&v["pole"]);
        vm.hands[i].set_pose(&mut vm.model, v["open"].as_f64().unwrap(), v["index"].as_f64().unwrap());
        vm.hands[i].set_rail(&mut vm.model, v["rail"].as_f64().unwrap());
    }
}
fn step(vm: &mut InitialView, b: &mut BodyOverlay, dt: f64, st: Option<&Value>) {
    b.update(dt, st, &mut vm.model, &mut vm.arms, &mut vm.hands, Some(vm.weapon.group));
}
#[test]
fn source_body_overlay_from_every_recorded_state() {
    let mut cache = HandSurfaces::new();
    let mut before = Acc::new("body overlay raw state/rig restoration", Tol::EXACT);
    let mut after = Acc::new("body overlay independent step/IK/morph", Tol::DEFAULT);
    let mut steps = 0;
    for c in Golden::load("infantry/bodyvm.reference.json").cases() {
        let Some(source_steps) = c["steps"].as_array() else {
            continue;
        };
        for (i, p) in source_steps.iter().enumerate() {
            let (mut vm, mut b) = fresh(&mut cache);
            load(&mut vm, &mut b, &p["state"]);
            let name = format!("{}/{i}", c["name"].as_str().unwrap());
            before.json(&read(&mut vm, &b), &p["state"], &name);
            let cmd = &p["input"];
            step(&mut vm, &mut b, cmd["dt"].as_f64().unwrap(), cmd["st"].as_object().map(|_| &cmd["st"]));
            after.json(&read(&mut vm, &b), &p["next"], &name);
            steps += 1;
        }
    }
    assert_eq!(steps, 126);
    assert!(before.report() & after.report());
}
#[test]
fn source_dressing_display_model() {
    let (vm, b) = fresh(&mut HandSurfaces::new());
    let golden = Golden::load("infantry/bodyvm.reference.json");
    let c = golden.cases().find(|c| c["input"]["fn"] == "pad").unwrap();
    let mesh = &vm.model.scene.meshes[&b.pad];
    let tally = geometry::check_geometry("body dressing", &mesh.geometry, &c["output"]["geometry"], false);
    let mat = vm.model.material(&mesh.material).unwrap();
    let got = json!({"material":{"type":"MeshLambertMaterial","color":[mat.color.r,mat.color.g,mat.color.b],"flatShading":mat.flat_shading},"transform":transform(&vm.model,b.pad)});
    let mut want = c["output"].clone();
    want.as_object_mut().unwrap().remove("geometry");
    let mut acc = Acc::new("body dressing display Model", Tol::DEFAULT);
    acc.json(&got, &want, "body/pad");
    println!("{}", tally.summary("body dressing buffers"));
    assert!(acc.report());
}
#[test]
fn original_body_scull_exit_and_dressing_assertions() {
    let (mut vm, mut b) = fresh(&mut HandSurfaces::new());
    let st = json!({"mode":"swim","speed":0});
    step(&mut vm, &mut b, 0.3, Some(&st));
    let mut last = vm.model.graph[vm.arms[0].hand].position;
    let mut max = 0.0;
    for _ in 0..1200 {
        step(&mut vm, &mut b, 1.0 / 240.0, Some(&st));
        let p = vm.model.graph[vm.arms[0].hand].position;
        max = ngc_core::jsmath::max(max, last.distance_to(p));
        last = p;
    }
    assert!(max < 0.003, "scull frame step {max}");
    for st in [
        json!({"mode":"ladder","climbY":0.53,"pitch":0.7}),
        json!({"mode":"aid","region":"head","pitch":-0.5,"item":"dress"}),
    ] {
        step(&mut vm, &mut b, 0.3, Some(&st));
        let before = vm.model.graph[vm.arms[0].hand].position;
        step(&mut vm, &mut b, 1.0 / 240.0, None);
        let d = before.distance_to(vm.model.graph[vm.arms[0].hand].position);
        assert!(d < 0.004, "exit {st}: {d}");
    }
    step(&mut vm, &mut b, 0.3, Some(&json!({"mode":"aid","region":"legL","item":"dress"})));
    let visible = vm.model.graph[b.pad].visible;
    step(&mut vm, &mut b, 1.0 / 120.0, Some(&st));
    assert!(visible && !vm.model.graph[b.pad].visible);
    println!("PASS original stationary scull<.003, two overlay exits<.004 and dressing hidden; scull {max}");
}
#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
