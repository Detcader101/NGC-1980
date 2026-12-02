use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    animation::Spring,
    rifleman::Rifleman,
    viewmodel::{Placement, PlacementState},
    weaponmodels,
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
use std::sync::Arc;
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
#[test]
fn source_placement_motion_recoil_landings_from_every_recorded_state() {
    let mut before = Acc::new("placement raw motion/base pose restoration", Tol::EXACT);
    let mut after = Acc::new("placement independent springs/aim/gait/recoil/land/swap", Tol::DEFAULT);
    let mut count = 0;
    for c in Golden::load("infantry/viewplacement.reference.json").cases() {
        if c["input"]["fn"] == "fov" {
            let a = &c["input"]["args"];
            before.json(
                &json!(PlacementState::fov(a[0].as_f64().unwrap(), a[1].as_f64().unwrap())),
                &c["output"],
                c["name"].as_str().unwrap(),
            );
            continue;
        }
        let (mut r, _) = Rifleman::simple(&c["input"], &mut ItemAllocator::default());
        let init = &c["input"];
        let slot = init["slot"].as_u64().unwrap() as usize;
        let key = r.slots[slot].state["key"].as_str().unwrap();
        let model = weaponmodels::build_weapon_model(
            if key == "M16A1" && r.slots[slot].gl.is_some() { "M16A1/M203" } else { key },
            &json!({"detail":"high"}),
        );
        for (i, step) in c["steps"].as_array().unwrap().iter().enumerate() {
            let v = &step["state"];
            let game = &v["game"];
            r.load_snapshot(&game["rifleman"], &game["soldier"], &game["slots"]);
            let mut s = state(&v["motion"]);
            let mut p = load_placement(&v["placement"]);
            let name = format!("{}/{i}", c["name"].as_str().unwrap());
            before.json(&read(&s, &p), &json!({"motion":v["motion"],"placement":v["placement"]}), &name);
            before.json(&model.parts.sight, &v["sight"], &format!("{name}/sight"));
            let cmd = &step["input"];
            match cmd["op"].as_str() {
                Some("reset") => s.reset(),
                Some("render") => s.rendered(),
                _ => {
                    if let Some(set) = cmd["soldier"].as_object() {
                        for (k, v) in set {
                            r.soldier.state[k] = v.clone();
                        }
                    }
                    r.state["swap"] = cmd.get("swap").cloned().unwrap_or(Value::Null);
                    r.cur_mut().unwrap().state["act"] = if cmd["active"] == true {
                        json!({"name":"inspect","t":0.2,"dur":1,"keys":[],"ctx":{}})
                    } else {
                        Value::Null
                    };
                    let events = cmd["events"]
                        .as_array()
                        .map(|a| a.iter().map(|v| Arc::new(v.clone())).collect::<Vec<_>>())
                        .unwrap_or_default();
                    let carrier = r.carrier().unwrap();
                    let cls = if r.state["glMode"] == true && carrier.gl.is_some() {
                        "gl"
                    } else {
                        carrier.def()["cls"].as_str().unwrap()
                    };
                    p = s.step(n(cmd, "dt"), &r, cls, &model.parts.sight, &events);
                }
            }
            after.json(
                &read(&s, &p),
                &json!({"motion":step["next"]["motion"],"placement":step["next"]["placement"]}),
                &name,
            );
            count += 1;
        }
    }
    assert_eq!(count, 265);
    assert!(before.report() & after.report());
}
#[test]
fn original_full_ads_and_soft_gait_lag_assertions() {
    let (mut r, _) =
        Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
    let model = weaponmodels::build_weapon_model("M16A1/M203", &json!({"detail":"high"}));
    let mut state = PlacementState::default();
    for key in ["aimYaw", "aimPitch", "camYaw", "camPitch"] {
        r.soldier.state[key] = json!(0);
    }
    r.soldier.state["ads"] = json!(1);
    let reference = state.step(0.0, &r, "rifle", &model.parts.sight, &[]);
    for i in 0..240 {
        let phase = i as f64 * 0.1;
        let s = &mut r.soldier.state;
        s["gaitPhase"] = json!(phase);
        s["gait"] = json!(if i % 3 != 0 { "run" } else { "walk" });
        s["speed"] = json!(4);
        s["vel"]["x"] = json!(ngc_core::jsmath::sin(phase) * 4.0);
        s["vel"]["z"] = json!(-4);
        s["breathPhase"] = json!(phase);
        let p = state.step(1.0 / 60.0, &r, "rifle", &model.parts.sight, &[]);
        assert!(p.position.distance_to(reference.position) < 1e-10);
        assert!(p.quaternion.angle_to(reference.quaternion) < 1e-7);
    }
    let mut state = PlacementState::default();
    r.soldier.state["ads"] = json!(0);
    r.soldier.state["gait"] = json!("idle");
    for _ in 0..60 {
        state.step(1.0 / 60.0, &r, "rifle", &model.parts.sight, &[]);
    }
    r.soldier.state["gait"] = json!("sprint");
    state.step(1.0 / 60.0, &r, "rifle", &model.parts.sight, &[]);
    assert!(state.gait.position > 0.0 && state.gait.position < 0.4);
    r.soldier.state["camYaw"] = json!(1);
    state.step(0.5, &r, "rifle", &model.parts.sight, &[]);
    assert!(state.lag[0].position.is_finite() && state.lag[0].position.abs() < 0.05);
    println!("PASS original 240-frame full ADS suppression and soft gait/long-frame lag predicates");
}
