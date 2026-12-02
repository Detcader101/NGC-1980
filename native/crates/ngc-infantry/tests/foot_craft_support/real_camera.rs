use super::*;
use ngc_infantry::{foot::MarineCamera, footsim::Walker, soldier::Soldier};
fn snap(m: &MarineCamera, view: &str, dead: bool, b: &Soldier, w: &Walker, c: &Camera) -> Value {
    let mut state = m.state.clone();
    state["view"] = json!(view);
    json!({"viewState":state,"dead":dead,"soldier":b.snapshot(),"walker":walker_with_parameters(w),"camera":{"position":xyz(c.position),"quaternion":[c.quaternion.x,c.quaternion.y,c.quaternion.z,c.quaternion.w]}})
}
#[test]
fn actual_marine_camera_from_recorded_body_effort_and_heart_states() {
    let g = Golden::load("infantry/marine-camera.reference.json");
    let mut raw = Acc::new("real Marine camera restoration", Tol::EXACT);
    let mut out = Acc::new("real Marine breath/heart/ADS/third/dead camera", Tol::DEFAULT);
    let mut args = Acc::new("real Marine camera ordered world queries", Tol::DEFAULT);
    let mut steps = 0;
    for c in g.cases() {
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{}/{i}", c["name"].as_str().unwrap());
            let st = &s["state"];
            let mut b = Soldier::new(&json!({}));
            b.load_snapshot(&st["soldier"]);
            let mut w = Walker { state: st["walker"].clone(), ..Default::default() };
            w.parameters = w.state.as_object_mut().unwrap().remove("P").unwrap();
            let mut m = MarineCamera { state: st["viewState"].clone() };
            let mut view = m.state.as_object_mut().unwrap().remove("view").unwrap().as_str().unwrap().to_owned();
            let mut dead = st["dead"].as_bool().unwrap();
            let q = &st["camera"]["quaternion"];
            let mut cam = Camera {
                position: vec(&st["camera"]["position"]),
                quaternion: Quaternion::new(num(&q[0]), num(&q[1]), num(&q[2]), num(&q[3])),
            };
            let expected = |s: &Value| {
                let mut s = s.clone();
                for k in ["spec", "calls"] {
                    s.as_object_mut().unwrap().remove(k);
                }
                s
            };
            raw.json(&snap(&m, &view, dead, &b, &w, &cam), &expected(st), &at);
            let cmd = &s["input"];
            patch(&mut b.state, &cmd["body"]);
            patch(&mut w.state, &cmd["walker"]);
            if let Some(v) = cmd["view"].as_str() {
                view = v.into();
            }
            if let Some(v) = cmd["dead"].as_bool() {
                dead = v;
            }
            let t = Rc::new(RefCell::new(Tape {
                calls: s["next"]["calls"].as_array().unwrap(),
                cursor: 0,
                args: &mut args,
                spec: s["next"]["spec"].clone(),
                ship: Value::Null,
            }));
            let mut world = World(t.clone());
            m.step(&mut cam, num(&cmd["dt"]), &b, &w, &view, dead, &mut world);
            assert_eq!(t.borrow().cursor, t.borrow().calls.len());
            out.json(&snap(&m, &view, dead, &b, &w, &cam), &expected(&s["next"]), &at);
            steps += 1;
        }
    }
    println!("{steps} independently restored real Marine camera steps");
    assert!(raw.report() & out.report() & args.report());
}
