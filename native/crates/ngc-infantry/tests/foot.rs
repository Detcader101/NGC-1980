mod foot_craft_support;
use foot_craft_support::*;
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::foot::{Camera, DefaultFootSlots, FootActor, FootCraft, HP_PER_WAR_UNIT, body_parts, hit_zone};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
#[test]
fn source_foot_craft_rules_from_every_recorded_state() {
    let g = Golden::load("infantry/foot.reference.json");
    let mut raw = Acc::new("foot raw restoration/authored literals", Tol::EXACT);
    let mut out = Acc::new("foot isolated controller/camera/damage steps", Tol::DEFAULT);
    let mut args = Acc::new("foot ordered world/input/effect calls", Tol::DEFAULT);
    let mut steps = 0;
    for case in g.cases() {
        if let Some(op) = case["input"]["fn"].as_str() {
            match op {
                "BODY_PARTS" => raw.json(body_parts(), &case["output"], "BODY_PARTS"),
                "HP_PER_WAR_UNIT" => raw.val(HP_PER_WAR_UNIT, &case["output"], || "HP_PER_WAR_UNIT".into()),
                "hitZone" => {
                    let a = &case["input"]["args"];
                    let at = (!a[0].is_null()).then(|| vec(&a[0]));
                    let p = Vector3::new(num(&a[1]), num(&a[2]), num(&a[3]));
                    let v = hit_zone(at, p, num(&a[4]), a[5].as_str().unwrap(), num(&a[6]));
                    assert_eq!(json!(v), case["output"], "{}", case["name"]);
                }
                _ => panic!("unknown {op}"),
            }
            continue;
        }
        for (i, s) in case["steps"].as_array().unwrap().iter().enumerate() {
            let label = format!("{}/{i}", case["name"].as_str().unwrap());
            let state = &s["state"];
            let mut f = FootCraft::default();
            let mut slots = DefaultFootSlots::default();
            let mut cam = Camera::default();
            f.state = state["craft"].clone();
            f.intent = state["scratch"]["intent"].clone();
            f.jump_was = state["scratch"]["jumpWas"].as_bool().unwrap();
            f.fire_was = state["scratch"]["fireWas"].as_bool().unwrap();
            f.bob = num(&state["scratch"]["bob"]);
            slots.walker.state = state["walker"].clone();
            slots.walker.sample = state["walkerScratch"]["sample"].clone();
            slots.walker.collision = state["walkerScratch"]["collision"].clone();
            slots.weapon.state = state["weapon"].clone();
            slots.medical.hp = state["medical"].clone();
            cam.position = vec(&state["camera"]["position"]);
            let q = &state["camera"]["quaternion"];
            cam.quaternion = Quaternion::new(num(&q[0]), num(&q[1]), num(&q[2]), num(&q[3]));
            let mut last = state["last"].clone();
            raw.json(&snapshot(&f, &slots, &cam, &last), &expected(state), &label);
            let cmd = &s["input"];
            patch(&mut f.state, &cmd["patch"]);
            patch(&mut slots.walker.state, &cmd["walker"]);
            let tape = Rc::new(RefCell::new(Tape {
                calls: s["next"]["calls"].as_array().unwrap(),
                cursor: 0,
                args: &mut args,
                spec: s["next"]["spec"].clone(),
                ship: s["next"]["ship"].clone(),
            }));
            let mut world = World(tape.clone());
            let mut services = Services(tape.clone());
            let mut actor = FootActor::Slots(&mut slots);
            last = match cmd["op"].as_str() {
                Some("spawn") => {
                    let spots = if cmd["spots"].is_array() {
                        cmd["spots"].as_array().unwrap().clone()
                    } else {
                        vec![cmd["spots"].clone()]
                    };
                    json!(f.spawn_at(
                        &spots,
                        cmd["opts"]["force"] == true,
                        cmd["opts"]["fresh"] == true,
                        &mut actor,
                        &mut world
                    ))
                }
                Some("key") => json!(f.key(cmd["code"].as_str().unwrap(), &cmd["event"], &mut actor, &mut services)),
                Some("look") => {
                    f.look_by(num(&cmd["dx"]), num(&cmd["dy"]), &mut actor);
                    Value::Null
                }
                Some("afterWar") => {
                    f.after_war(&mut actor, &mut world);
                    Value::Null
                }
                Some("hurt") => {
                    f.hurt(
                        num(&cmd["amount"]),
                        cmd["why"].as_str().unwrap(),
                        cmd.get("at").filter(|v| !v.is_null()).map(vec),
                        cmd.get("dir").filter(|v| !v.is_null()).map(vec),
                        &cmd["kind"],
                        &mut actor,
                        &mut services,
                    );
                    Value::Null
                }
                Some("kill") => {
                    f.kill(cmd["why"].as_str().unwrap(), &mut actor, &mut services);
                    Value::Null
                }
                Some("exit") => {
                    f.exit(&mut actor);
                    Value::Null
                }
                Some("camera") => {
                    f.camera(&mut cam, num(&cmd["dt"]), &mut actor, &mut world);
                    Value::Null
                }
                Some("hud") => f.hud(&mut actor, &mut world),
                Some("projection") => {
                    json!({"present":f.present(),"enter":f.enter(),"frame":f.frame(&actor),"canExit":f.can_exit(),"firstPerson":f.first_person(&actor),"fov":f.fov(75.0,&actor),"alive":f.player_alive(),"landed":f.landed(&actor),"hitR":f.hit_radius(&actor),"detect":f.detect(&actor),"avatar":f.avatar(&actor)})
                }
                Some("render") => {
                    f.render(
                        num(&cmd["dt"]),
                        cmd["time"].as_f64().unwrap_or(0.0),
                        cmd["fp"] == true,
                        &mut actor,
                        &mut world,
                        &cam,
                    );
                    Value::Null
                }
                _ => {
                    let mut frame_input = cmd.get("input").cloned().unwrap_or(json!({}));
                    f.update(num(&cmd["dt"]), &mut frame_input, &mut actor, &mut world, &mut services);
                    Value::Null
                }
            };
            assert_eq!(tape.borrow().cursor, tape.borrow().calls.len());
            out.json(&snapshot(&f, &slots, &cam, &last), &expected(&s["next"]), &label);
            steps += 1;
        }
    }
    println!("{steps} independently restored foot craft steps");
    assert!(raw.report() & out.report() & args.report());
}
#[path = "foot_craft_support/leaves.rs"]
mod leaves;
#[path = "foot_craft_support/marine.rs"]
mod marine;
#[path = "foot_craft_support/real_camera.rs"]
mod real_camera;
#[path = "foot_craft_support/real_input.rs"]
mod real_input;
