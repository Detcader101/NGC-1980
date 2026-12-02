use super::*;
use ngc_infantry::{
    foot::{MarineInput, MarineInputHost, MarineInputView, ReloadTimer},
    footsim::Walker,
    medical::Medical,
    soldier::Soldier,
};
impl MarineInputHost for Services<'_> {
    fn control(&mut self, name: &str, args: Value, state: &mut Value, controller: &mut Value) -> Value {
        let c = self.0.borrow_mut().call(name, args);
        *state = c["after"]["state"].clone();
        *controller = c["after"]["controller"].clone();
        c["result"].clone()
    }
}
fn snap(m: &MarineInput, b: &Soldier, w: &Walker, med: &Medical, last: &Value, input: &Value) -> Value {
    json!({"state":m.state,"controller":m.controller,"clock":{"now":m.clock_ms,"next":m.next_timer,"timers":m.timers.iter().map(|t|json!({"id":t.id,"due_ms":t.due_ms})).collect::<Vec<_>>()},"soldier":b.snapshot(),"walker":walker_with_parameters(w),"medical":med.state,"last":last,"input":input})
}
fn expected(s: &Value) -> Value {
    let mut s = s.clone();
    for k in ["meta", "keys", "spec", "active", "locked", "holding", "calls"] {
        s.as_object_mut().unwrap().remove(k);
    }
    s
}
#[test]
fn actual_marine_keys_mouse_gamepad_reload_timers_and_frame_constraints() {
    let g = Golden::load("infantry/marine-input.reference.json");
    let mut raw = Acc::new("actual Marine input constructors/restoration", Tol::EXACT);
    let mut out = Acc::new("actual Marine input/event-loop/frame preparation", Tol::DEFAULT);
    let mut args = Acc::new("actual Marine ordered key/control/effect calls", Tol::EXACT);
    let mut steps = 0;
    for c in g.cases() {
        let first = &c["steps"][0]["state"];
        raw.json(
            &snap(
                &MarineInput::default(),
                &Soldier::new(&json!({"seed":1})),
                &Walker::default(),
                &Medical::new(&json!({"name":"INPUT"}), 9),
                &Value::Null,
                &Value::Null,
            ),
            &expected(first),
            "constructor",
        );
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{}/{i}", c["name"].as_str().unwrap());
            let st = &s["state"];
            let mut m = MarineInput {
                state: st["state"].clone(),
                controller: st["controller"].clone(),
                clock_ms: num(&st["clock"]["now"]),
                next_timer: st["clock"]["next"].as_u64().unwrap(),
                timers: st["clock"]["timers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| ReloadTimer { id: t["id"].as_u64().unwrap(), due_ms: num(&t["due_ms"]) })
                    .collect(),
            };
            let mut b = Soldier::new(&json!({}));
            b.load_snapshot(&st["soldier"]);
            let mut w = Walker { state: st["walker"].clone(), ..Default::default() };
            w.parameters = w.state.as_object_mut().unwrap().remove("P").unwrap();
            let mut med = Medical::new(&json!({"name":"INPUT"}), 9);
            med.load_snapshot(st["medical"].clone(), 9);
            let mut last = st["last"].clone();
            let mut input = st["input"].clone();
            raw.json(&snap(&m, &b, &w, &med, &last, &input), &expected(st), &at);
            let cmd = &s["input"];
            patch(&mut b.state, &cmd["body"]);
            patch(&mut w.state, &cmd["walker"]);
            patch(&mut med.state, &cmd["medical"]);
            patch(&mut m.controller, &cmd["controller"]);
            let mut meta = st["meta"].clone();
            patch(&mut meta, &cmd["meta"]);
            let view = MarineInputView {
                ads: num(&b.state["ads"]),
                stance: b.state["stance"].as_str().unwrap(),
                slot: num(&meta["slot"]),
                slots: meta["slots"].as_u64().unwrap() as usize,
                current_key: meta["currentKey"].as_str(),
                grenade_launcher: meta["grenadeLauncher"] == true,
                dead: meta["dead"] == true,
            };
            let tape = Rc::new(RefCell::new(Tape {
                calls: s["next"]["calls"].as_array().unwrap(),
                cursor: 0,
                args: &mut args,
                spec: s["next"]["spec"].clone(),
                ship: Value::Null,
            }));
            let mut services = Services(tape.clone());
            last = match cmd["op"].as_str() {
                Some("key") => {
                    let now = cmd["now"].as_f64().unwrap_or(m.clock_ms);
                    json!(m.key(
                        cmd["code"].as_str().unwrap(),
                        cmd.get("event").unwrap_or(&json!({})),
                        now,
                        view,
                        &mut services
                    ))
                }
                Some("look") => {
                    m.look_by(num(&cmd["dx"]), num(&cmd["dy"]), view.ads);
                    Value::Null
                }
                Some("down") => {
                    m.mouse_down(
                        cmd["button"].as_i64().unwrap() as i32,
                        s["next"]["active"] == true,
                        s["next"]["locked"] == true,
                    );
                    Value::Null
                }
                Some("up") => {
                    m.mouse_up(cmd["button"].as_i64().unwrap() as i32);
                    Value::Null
                }
                Some("wheel") => {
                    m.wheel(num(&cmd["delta"]), s["next"]["active"] == true, s["next"]["locked"] == true, view);
                    Value::Null
                }
                Some("advance") => {
                    m.advance_clock(num(&cmd["now"]));
                    Value::Null
                }
                Some("debug") => json!(m.debug_input(&cmd["value"])),
                Some("press") => json!(m.debug_press(cmd["actions"].as_array().unwrap())),
                Some("clear") => json!(m.clear_input()),
                Some("aim") => {
                    json!(MarineInput::aim(&mut b, &mut w, num(&cmd["yaw"]), cmd["pitch"].as_f64().unwrap_or(0.0)))
                }
                Some("prepare") => {
                    input = cmd.get("input").cloned().unwrap_or(json!({}));
                    m.prepare_frame(
                        num(&cmd["dt"]),
                        &mut input,
                        view,
                        &w,
                        &mut med,
                        s["next"]["holding"] == true,
                        &mut services,
                    )
                }
                _ => {
                    input = cmd.get("input").cloned().unwrap_or(json!({}));
                    m.build(&input, view, &mut services)
                }
            };
            assert_eq!(tape.borrow().cursor, tape.borrow().calls.len());
            out.json(&snap(&m, &b, &w, &med, &last, &input), &expected(&s["next"]), &at);
            steps += 1;
        }
    }
    println!("{steps} independently restored actual Marine input steps");
    assert!(raw.report() & out.report() & args.report());
}
