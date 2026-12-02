mod foot_support;
use foot_support::World;
use ngc_core::{jsmath as m, three::Vector3};
use ngc_infantry::footsim::{Walker, soldier_parameters};
use serde_json::{Value, json};
const DT: f64 = 1. / 30.;
fn n(w: &Walker, k: &str) -> f64 {
    w.state[k].as_f64().unwrap()
}
fn on(w: &Walker, k: &str) -> bool {
    w.state[k].as_bool().unwrap()
}
fn run(w: &mut Walker, world: &mut World, secs: f64, input: Value, mut each: impl FnMut(&Walker, &mut World)) {
    let mut t = 0.;
    while t < secs {
        w.step(DT, &input, world);
        each(w, world);
        t += DT;
    }
}
fn evrun(w: &mut Walker, world: &mut World, secs: f64, input: Value) -> Vec<Value> {
    let mut ev = vec![];
    let mut t = 0.;
    while t < secs {
        ev.extend(w.step(DT, &input, world));
        t += DT;
    }
    ev
}
fn check(name: &str, ok: bool, got: impl std::fmt::Debug) {
    println!("{} {name}: {got:?}", if ok { "PASS" } else { "FAIL" });
    assert!(ok, "{name}: {got:?}");
}
fn noop(_: &Walker, _: &mut World) {}
#[test]
fn original_footbench_speeds_stance_jump_wall_slope_falls_and_sea() {
    let mut env = World::default();
    let mut w = Walker::default();
    let half = std::f64::consts::PI / 2.;
    w.place(-80., 0., 20., -half);
    run(&mut w, &mut env, 2., json!({"mz":1,"walk":true}), noop);
    let x0 = n(&w, "x");
    run(&mut w, &mut env, 4., json!({"mz":1,"walk":true}), noop);
    let v = (n(&w, "x") - x0) / 4.;
    check("walk quick time", (v - 1.52).abs() < 0.05, v);
    run(&mut w, &mut env, 2., json!({"mz":1}), noop);
    let x1 = n(&w, "x");
    run(&mut w, &mut env, 4., json!({"mz":1}), noop);
    let v = (n(&w, "x") - x1) / 4.;
    check("run double time", (v - 2.74).abs() < 0.08, v);
    w.place(-80., 0., 20., -half);
    w.state["stamina"] = json!(1);
    run(&mut w, &mut env, 1., json!({"mz":1,"sprint":true}), noop);
    let x2 = n(&w, "x");
    run(&mut w, &mut env, 3., json!({"mz":1,"sprint":true}), noop);
    let v = (n(&w, "x") - x2) / 3.;
    check("loaded sprint", (v - 5.5).abs() < 0.2, v);
    w.place(0., 0., 20., -half);
    w.state["stamina"] = json!(1);
    let mut t = 0.;
    while !on(&w, "winded") && t < 40. {
        w.step(DT, &json!({"mz":1,"sprint":true}), &mut env);
        t += DT;
    }
    check("sprint until winded", t > 10. && t < 16., t);
    w.place(0., 0., 20., -half);
    run(&mut w, &mut env, 1.5, json!({"mz":1,"stance":"prone"}), noop);
    let x3 = n(&w, "x");
    run(&mut w, &mut env, 4., json!({"mz":1,"stance":"prone"}), noop);
    let v = (n(&w, "x") - x3) / 4.;
    check("prone crawl", (v - 0.5).abs() < 0.05, v);
    check("prone eye", (n(&w, "eye") - 0.3).abs() < 0.02, n(&w, "eye"));
    w.place(0., 0., 20., -half);
    run(&mut w, &mut env, 1., json!({"mz":1}), noop);
    run(&mut w, &mut env, 1., json!({}), noop);
    let xs = n(&w, "x");
    run(&mut w, &mut env, 1., json!({}), noop);
    check("stops on release", (n(&w, "x") - xs).abs() < 0.01, n(&w, "x") - xs);
    let mut w = Walker::default();
    w.place(0., 0., 20., 0.);
    let mut peak: f64 = 0.;
    w.step(DT, &json!({"jump":true}), &mut env);
    run(&mut w, &mut env, 1.5, json!({}), |w, _| peak = m::max(peak, n(w, "y")));
    check("standing jump", (peak - 0.45).abs() < 0.03, peak);
    w.place(18., 0., 0., -half);
    run(&mut w, &mut env, 2.2, json!({"mz":1,"walk":true}), noop);
    check("0.4m step", n(&w, "y") > 0.39 && n(&w, "x") > 20.5, (n(&w, "x"), n(&w, "y")));
    w.place(28., 0., 0., -half);
    run(&mut w, &mut env, 3., json!({"mz":1}), noop);
    check("3m wall", n(&w, "x") < 30. && n(&w, "x") > 29., n(&w, "x"));
    w.place(28., 0., 0., -half);
    w.step(DT, &json!({"mz":1,"jump":true}), &mut env);
    run(&mut w, &mut env, 3., json!({"mz":1}), noop);
    check("cannot jump wall", n(&w, "x") < 30., n(&w, "x"));
    w.place(38., 0., 0., -half);
    run(&mut w, &mut env, 6., json!({"mz":1}), noop);
    check("40degree ascent rejected", n(&w, "y") < 0.6 && n(&w, "x") < 41.2, (n(&w, "x"), n(&w, "y")));
    w.place(52., 8.39, 0., half);
    run(&mut w, &mut env, 25., json!({"mz":1}), noop);
    check("40degree descent", n(&w, "y") < 0.05 && n(&w, "x") < 39., (n(&w, "x"), n(&w, "y")));
    let mut w = Walker::default();
    w.place(0., 3., 0., 0.);
    w.state["onGround"] = json!(false);
    let ev = evrun(&mut w, &mut env, 2., json!({}));
    check(
        "3m fall hurts",
        ev.iter().any(|e| e["e"] == "fall" && e["v"].as_f64().is_some_and(|v| v > 7. && v < 8.5)),
        &ev,
    );
    w.place(0., 1.5, 0., 0.);
    w.state["onGround"] = json!(false);
    let ev = evrun(&mut w, &mut env, 2., json!({}));
    check("1.5m drop harmless", !ev.iter().any(|e| e["e"] == "fall"), &ev);
    let mut w = Walker::default();
    w.place(88., 0., 30., -half);
    run(&mut w, &mut env, 1.5, json!({"mz":1}), noop);
    check("wades shallows", n(&w, "wade") > 0. && !on(&w, "swim"), (n(&w, "x"), n(&w, "wade")));
    run(&mut w, &mut env, 6., json!({"mz":1}), noop);
    check(
        "deep swimming",
        on(&w, "swim") && (n(&w, "y") + soldier_parameters()["SWIM_D"].as_f64().unwrap()).abs() < 0.15,
        (n(&w, "x"), n(&w, "y")),
    );
    let x = n(&w, "x");
    run(&mut w, &mut env, 4., json!({"mz":1}), noop);
    let v = (n(&w, "x") - x) / 4.;
    check("swim speed", (v - 0.9).abs() < 0.1, v);
    w.state["yaw"] = json!(half);
    run(&mut w, &mut env, 25., json!({"mz":1}), noop);
    check("exits beach", !on(&w, "swim") && n(&w, "y") >= -0.01 && n(&w, "x") < 90., (n(&w, "x"), n(&w, "y")));
}
#[test]
fn original_footbench_deck_motion_look_walk_jump_sea_ladders_and_flying_carrier() {
    let mut env = World::default();
    let mut w = Walker::default();
    w.place(203., 8., 10., 0.);
    w.step(DT, &json!({}), &mut env);
    let [lx0, lz0] = env.ship.to_local(n(&w, "x"), n(&w, "z"));
    let mut t = 0.;
    while t < 20. {
        env.ship.position.x += 6. * DT;
        env.ship.yaw += 0.05 * DT;
        env.ship.position.y += 1.5 * DT;
        w.step(DT, &json!({}), &mut env);
        t += DT;
    }
    let [lx1, lz1] = env.ship.to_local(n(&w, "x"), n(&w, "z"));
    let slip = m::hypot2(lx1 - lx0, lz1 - lz0);
    check(
        "moving turning rising deck",
        slip < 0.05 && (n(&w, "y") - (env.ship.position.y + 8.)).abs() < 0.05 && on(&w, "onGround"),
        slip,
    );
    check("ship heading", (n(&w, "yaw") - env.ship.yaw).abs() < 1e-6, n(&w, "yaw") - env.ship.yaw);
    w.state["yaw"] = json!(env.ship.yaw + 1.);
    env.ship.yaw += 0.02;
    w.step(DT, &json!({}), &mut env);
    check("own mouse look kept", (n(&w, "yaw") - (env.ship.yaw + 1.)).abs() < 1e-6, n(&w, "yaw") - env.ship.yaw);
    w.state["yaw"] = json!(env.ship.yaw);
    w.state["yaw"] = json!(env.ship.yaw + std::f64::consts::PI);
    run(&mut w, &mut env, 1., json!({"mz":1,"walk":true}), |_, e| e.ship.position.x += 6. * DT);
    let [a0, b0] = env.ship.to_local(n(&w, "x"), n(&w, "z"));
    run(&mut w, &mut env, 3., json!({"mz":1,"walk":true}), |_, e| e.ship.position.x += 6. * DT);
    let [a1, b1] = env.ship.to_local(n(&w, "x"), n(&w, "z"));
    let v = m::hypot2(a1 - a0, b1 - b0) / 3.;
    check("deck relative walk", (v - 1.52).abs() < 0.06, v);
    run(&mut w, &mut env, 1., json!({}), |_, e| e.ship.position.x += 6. * DT);
    let [c0, d0] = env.ship.to_local(n(&w, "x"), n(&w, "z"));
    w.step(DT, &json!({"jump":true}), &mut env);
    run(&mut w, &mut env, 1.2, json!({}), |_, e| {
        e.ship.position.x += 6. * DT;
        e.ship.yaw += 0.05 * DT;
    });
    let [c1, d1] = env.ship.to_local(n(&w, "x"), n(&w, "z"));
    let slip = m::hypot2(c1 - c0, d1 - d0);
    check("jump stays on moving deck spot", slip < 0.1 && on(&w, "onGround"), slip);
    env.ship.position = Vector3::new(200., 0., 0.);
    env.ship.yaw = 0.;
    w.place(205., 8., 0., -std::f64::consts::PI / 2.);
    w.step(DT, &json!({}), &mut env);
    let ev = evrun(&mut w, &mut env, 8., json!({"mz":1}));
    check("off deck into sea", on(&w, "swim") && ev.iter().any(|e| e["e"] == "splash"), (on(&w, "swim"), n(&w, "x")));
    let swim_d = soldier_parameters()["SWIM_D"].as_f64().unwrap();
    w.place(200., -swim_d, 33., 0.);
    w.state["swim"] = json!(true);
    w.state["onGround"] = json!(false);
    w.step(DT, &json!({}), &mut env);
    run(&mut w, &mut env, 2., json!({"mz":1}), noop);
    let on_l = !w.state["ladder"].is_null();
    run(&mut w, &mut env, 10., json!({"mz":1}), noop);
    check(
        "stern ladder sea to deck",
        on_l && on(&w, "onGround") && (n(&w, "y") - 8.).abs() < 0.05 && !w.state["plat"].is_null(),
        (on_l, n(&w, "y")),
    );
    env.ship.position = Vector3::new(200., 0., 0.);
    env.ship.yaw = 0.;
    w.place(200., -swim_d, 33., 0.);
    w.state["swim"] = json!(true);
    w.state["onGround"] = json!(false);
    w.step(DT, &json!({}), &mut env);
    let mut t = 0.;
    while t < 4. && w.state["ladder"].is_null() {
        w.step(DT, &json!({"mz":1}), &mut env);
        t += DT;
    }
    let mut t = 0.;
    while t < 12. && !(on(&w, "onGround") && n(&w, "y") > 7.) {
        env.ship.position.x += 6. * DT;
        env.ship.yaw += 0.03 * DT;
        w.step(DT, &json!({"mz":1}), &mut env);
        t += DT;
    }
    let [sl, sz] = env.ship.to_local(n(&w, "x"), n(&w, "z"));
    check(
        "moving turning stern ladder",
        on(&w, "onGround")
            && (n(&w, "y") - 8.).abs() < 0.05
            && w.state["plat"] == json!({"$ship":1})
            && sl.abs() < 0.6
            && sz < 30.,
        (n(&w, "y"), sl, sz),
    );
    env.ship.position = Vector3::new(30., 40., 300.);
    w.place(30., 0., 340., 0.);
    w.step(DT, &json!({}), &mut env);
    run(&mut w, &mut env, 30., json!({"mz":1}), noop);
    check("under flying carrier", n(&w, "z") < 265. && n(&w, "y") < 0.01, (n(&w, "z"), n(&w, "y")));
}
