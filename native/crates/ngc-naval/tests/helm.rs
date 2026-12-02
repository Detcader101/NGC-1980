//! helm.js against the JS: native/golden/naval/helm.json (exporter tools/golden/naval/helm.mjs). Random scripts on a
//! stand-in war: take / leave / toggle the view / canTake, the levers by keys and by a throttle, the carrier grounded
//! or shot down, the cameras on a moving, rolling hull; the levers, the messages, the status and the poses after
//! every step. The outside view's orientation is three's `lookAt` at `Helm::look` (the caller's): its position is
//! compared. `cargo test -p ngc-naval --test helm -- --nocapture`

mod common;
use common::*;
use ngc_core::three::{Euler, Order};
use ngc_golden::{Acc, Golden, Tol, Value, f64s};
use ngc_naval::helm::{Helm, HelmCtl};
use ngc_war::war::{Sky, Unit};

fn load_unit(u: &mut Unit, s: &Value) {
    u.p = v3(&s["p"]);
    u.yaw = num(&s["yaw"]);
    u.sinking = opt(&s["sinking"]);
}
fn cmp(acc: &mut Acc, u: &Unit, s: &Value, at: &str) {
    let p = f64s(&s["p"]);
    acc.num(u.p.x, p[0], || format!("{at}.p.x"));
    acc.num(u.p.y, p[1], || format!("{at}.p.y"));
    acc.eq(u.sinking, opt(&s["sinking"]), || format!("{at}.sinking"));
    let path: Vec<[f64; 2]> = s["path"].as_array().unwrap().iter().map(|p| [num(&p[0]), num(&p[1])]).collect();
    acc.eq(u.path.clone(), path, || format!("{at}.path"));
    acc.eq(u.goal.is_some(), !s["goal"].is_null(), || format!("{at}.goal"));
    let k = u.sky.as_ref().unwrap();
    let w = &s["sky"];
    for (n, g) in [
        ("tel", k.tel),
        ("helmIn", k.helm_in),
        ("lift", k.lift),
        ("telV", k.tel_v),
        ("helmV", k.helm_v),
        ("liftV", k.lift_v),
        ("hold", k.hold),
    ] {
        acc.val(g, &w[n], || format!("{at}.sky.{n}"));
    }
    acc.eq((k.manual, k.up), (w["manual"].as_bool().unwrap(), w["up"].as_bool().unwrap()), || {
        format!("{at}.sky flags")
    });
}

#[test]
fn helm_scripts() {
    let g = Golden::load("naval/helm.json");
    let mut ex = Acc::new("helm.js: levers, messages, status (EXACT)", Tol::EXACT);
    let mut acc = Acc::new("helm.js: the cameras (Tol::DEFAULT)", Tol::DEFAULT);
    let gy = |x: f64, z: f64| 20.0 * ngc_core::jsmath::sin(x * 0.01) * ngc_core::jsmath::cos(z * 0.013);
    let mut n = 0;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let i = &c["input"]["unit"];
        let s = &i["sky"];
        let mut u = Unit {
            ty: "carrier".into(),
            side: 1,
            hp: 600.0,
            hp_max: 600.0,
            dims: true,
            path: vec![[1.0, 2.0]],
            goal: Some([1.0, 2.0]),
            sky: Some(Sky {
                up: true,
                tel_v: num(&s["telV"]),
                helm_v: num(&s["helmV"]),
                lift_v: num(&s["liftV"]),
                hold: 40.0,
                ..Default::default()
            }),
            ..Default::default()
        };
        load_unit(&mut u, i);
        let speed = num(&i["speed"]);
        let interior = c["input"]["interior"].as_bool().unwrap();
        let mut h = Helm::default();
        for (k, op) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{k}");
            let mut msgs: Vec<(String, f64)> = Vec::new();
            match op["op"].as_str().unwrap() {
                "canTake" => {
                    let a = op["args"].as_array().unwrap();
                    ex.eq(
                        Helm::can_take(Some(&u), a[0].as_bool().unwrap(), a[1].as_bool().unwrap()),
                        op["out"].as_bool().unwrap(),
                        || format!("{at}.canTake"),
                    );
                }
                "take" => msgs.push((h.take(&mut u).into(), 4.0)),
                "leave" => {
                    if let Some(m) = h.leave(Some(&mut u)) {
                        msgs.push((m.into(), 2.5));
                    }
                }
                "toggleView" => msgs.push((h.toggle_view().into(), 1.0)),
                "setUp" => u.sky.as_mut().unwrap().up = op["up"].as_bool().unwrap(),
                "sink" => u.sinking = Some(0.0),
                "skipCam" => load_unit(&mut u, &op["unit"]),
                "camera" => {
                    load_unit(&mut u, &op["unit"]);
                    let mp = v3(&op["mesh"]["p"]);
                    let mr = f64s(&op["mesh"]["r"]);
                    let head = if op["head"].is_null() {
                        None
                    } else {
                        let a = f64s(&op["head"]);
                        Some((a[0], a[1]))
                    };
                    let (p, q) = h.camera(
                        &u,
                        mp,
                        Euler::new(mr[0], mr[1], mr[2], Order::YXZ),
                        interior,
                        num(&op["dt"]),
                        head,
                        &gy,
                    );
                    let w = f64s(&op["cam"]);
                    for (j, (a, b)) in [p.x, p.y, p.z].iter().zip(&w).enumerate() {
                        acc.num(*a, *b, || format!("{at}.cam[{j}]"));
                    }
                    if let Some(q) = q {
                        let w = f64s(&op["q"]);
                        for (j, (a, b)) in [q.x, q.y, q.z, q.w].iter().zip(&w).enumerate() {
                            acc.num(*a, *b, || format!("{at}.q[{j}]"));
                        }
                    }
                }
                "update" => {
                    let c = &op["ctl"];
                    let ctl = HelmCtl {
                        cx: opt(&c["cx"]),
                        cy: opt(&c["cy"]),
                        coll: opt(&c["coll"]),
                        keyboard: c["kb"].as_bool().unwrap(),
                    };
                    if let Some(m) = h.update(
                        num(&op["dt"]),
                        ctl,
                        op["keys"]["up"].as_bool().unwrap(),
                        op["keys"]["down"].as_bool().unwrap(),
                        Some(&mut u),
                    ) {
                        msgs.push((m.into(), 2.5));
                    }
                    if !op["levers"].is_null() {
                        let l = f64s(&op["levers"]);
                        let s = u.sky.as_mut().unwrap();
                        s.tel_v = l[0];
                        s.helm_v = l[1];
                        s.lift_v = l[2];
                    }
                }
                o => panic!("op {o}"),
            }
            if op["op"] != "canTake" || k > 0 {
                ex.eq(h.active, op["active"].as_bool().unwrap(), || format!("{at}.active"));
                ex.eq(h.bridge_view(), op["bridge"].as_bool().unwrap(), || format!("{at}.bridgeView"));
                ex.eq(h.status(Some(&u), speed), op["status"].as_str().unwrap().to_string(), || format!("{at}.status"));
                let w: Vec<(String, f64)> = op["msgs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|m| (m[0].as_str().unwrap().into(), num(&m[1])))
                    .collect();
                ex.eq(msgs, w, || format!("{at}.msgs"));
            }
            cmp(&mut ex, &u, &op["unit"], &at);
            n += 1;
        }
    }
    println!("helm: {n} operations");
    assert!(ex.report() & acc.report());
}
