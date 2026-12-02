//! Original tools/infantrybench.mjs soldier assertions; same durations and thresholds.
use ngc_infantry::soldier::{self as s, EmptyEnvironment, Environment, Soldier};
use serde_json::{Value, json};
fn n(b: &Soldier, k: &str) -> f64 {
    b.state[k].as_f64().unwrap()
}
fn body(load: f64) -> Soldier {
    Soldier::new(&json!({"load":load,"seed":2}))
}
fn run(b: &mut Soldier, secs: f64, input: &Value, env: &mut dyn Environment, mods: &Value) -> Vec<Value> {
    let mut out = vec![];
    let mut t = 0.0;
    while t < secs {
        for mut e in b.step(1.0 / 60.0, input, env, mods, None).as_array().unwrap().clone() {
            e["t"] = t.into();
            out.push(e);
        }
        t += 1.0 / 60.0;
    }
    out
}
struct Hill;
impl Environment for Hill {
    fn ground_y(&mut self, _x: f64, z: f64) -> Option<f64> {
        Some(-z * 0.2)
    }
}
struct Flat;
impl Environment for Flat {
    fn ground_y(&mut self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
}
#[test]
fn infantrybench_paces_inertia_slope_fall_and_medical() {
    let mut env = EmptyEnvironment;
    let mut walk = body(20.0);
    run(&mut walk, 6.0, &json!({"move":[0,1],"walk":true}), &mut env, &json!({}));
    assert!((n(&walk, "speed") - 1.52).abs() < 0.05);
    let mut b = body(20.0);
    let evs = run(&mut b, 6.0, &json!({"move":[0,1]}), &mut env, &json!({}));
    assert!((n(&b, "speed") - 2.74).abs() < 0.08);
    let steps =
        evs.iter().filter(|e| e["e"] == "footstep" && e["t"].as_f64().unwrap() > 2.0).count() as f64 / 4.0 * 60.0;
    assert!((steps - 180.0).abs() < 15.0);
    let mut b = body(20.0);
    run(&mut b, 4.0, &json!({"move":[0,1],"sprint":true}), &mut env, &json!({}));
    assert!(n(&b, "speed") > 5.0 && n(&b, "speed") < 6.5);
    let mut b = body(20.0);
    b.place(0.0, 0.0, 0.0, 0.0, "prone");
    run(&mut b, 6.0, &json!({"move":[0,1]}), &mut env, &json!({}));
    assert!(n(&b, "speed") > 0.2 && n(&b, "speed") < 0.6);
    let mut b = body(20.0);
    let mut t = 0.0;
    let mut stop = None;
    while t < 6.0 {
        b.step(1.0 / 60.0, &json!({"move":[0,if t<3.0{1}else{0}]}), &mut env, &json!({}), None);
        if t > 3.0 && stop.is_none() && n(&b, "speed") < 0.05 {
            stop = Some(t - 3.0);
        }
        t += 1.0 / 60.0;
    }
    assert!(stop.unwrap() > 0.3 && stop.unwrap() < 0.8);
    let ours = s::metabolic_demand(&json!({"W":70,"L":20,"V":1.34,"G":0,"eta":1})) * 70.0 * 20.1 / 60.0;
    let mw = 1.5 * 70.0 + 2.0 * (70.0 + 20.0) * (20.0_f64 / 70.0).powi(2) + (70.0 + 20.0) * (1.5 * 1.34 * 1.34);
    assert!((ours - mw).abs() < 2.0);
    let mut up = body(30.0);
    up.state["walkMode"] = true.into();
    run(&mut up, 20.0, &json!({"move":[0,1]}), &mut Hill, &json!({}));
    assert!((n(&up, "speed") / 1.52 - s::tobler(0.2)).abs() < 0.05);
    assert!(
        s::metabolic_demand(&json!({"W":80,"L":30,"V":n(&up,"speed"),"G":20}))
            > s::metabolic_demand(&json!({"W":80,"L":30,"V":1.52,"G":0}))
    );
    assert!(
        s::metabolic_demand(&json!({"W":80,"L":20,"V":1.3,"eta":2.1}))
            > 1.5 * s::metabolic_demand(&json!({"W":80,"L":20,"V":1.3,"eta":1.1}))
    );
    let mut b = body(20.0);
    run(&mut b, 4.0, &json!({"move":[0,1],"sprint":true}), &mut env, &json!({"legL":0.9}));
    assert!(n(&b, "speed") <= 0.91 && b.state["sprinting"] == false);
    let mut b = body(20.0);
    b.state["pos"]["y"] = 4.into();
    b.state["onGround"] = false.into();
    let evs = run(&mut b, 2.0, &json!({}), &mut Flat, &json!({}));
    assert!(evs.iter().any(|e| e["e"] == "fallInjury"));
    for (from, to, lo, hi) in [("stand", "prone", 1.0, 2.0), ("prone", "stand", 1.5, 3.0)] {
        let mut b = body(22.0);
        b.place(0.0, 0.0, 0.0, 0.0, from);
        b.step(1.0 / 60.0, &json!({"stance":to}), &mut env, &json!({}), None);
        assert!(n(&b, "stanceDur") > lo && n(&b, "stanceDur") < hi);
    }
}
fn sprint(load: f64) -> (f64, f64, Soldier) {
    let mut b = body(load);
    let mut t = 0.0;
    while t < 120.0 {
        let ev = b.step(1.0 / 60.0, &json!({"move":[0,1],"sprint":true}), &mut EmptyEnvironment, &json!({}), None);
        if ev.as_array().unwrap().iter().any(|e| e["e"] == "blown") {
            return (t, -b.state["pos"]["z"].as_f64().unwrap(), b);
        }
        t += 1.0 / 60.0;
    }
    (120.0, -b.state["pos"]["z"].as_f64().unwrap(), b)
}
#[test]
fn infantrybench_march_double_time_sprints_recovery_and_rushes() {
    let mut env = EmptyEnvironment;
    let mut march = body(33.0);
    march.state["walkMode"] = true.into();
    run(&mut march, 7200.0, &json!({"move":[0,0.73]}), &mut env, &json!({}));
    assert!(march.stamina_frac() > 0.95 && n(&march, "fatigue") < 0.3);
    let mut dbl = body(22.0);
    run(&mut dbl, 600.0, &json!({"move":[0,1]}), &mut env, &json!({}));
    assert!(dbl.stamina_frac() > 0.5 && n(&dbl, "speed") > 2.6);
    let a = sprint(10.0);
    let mut b = sprint(22.0);
    let c = sprint(40.0);
    assert!(b.0 > 18.0 && b.0 < 40.0);
    assert!(a.0 > b.0 && b.0 > c.0 && a.1 > c.1);
    let (mut t12, mut t90) = (None, None);
    let mut t = 0.0;
    while t < 600.0 && t90.is_none() {
        b.2.step(1.0 / 60.0, &json!({}), &mut env, &json!({}), None);
        if t12.is_none() && b.2.stamina_frac() > 0.12 {
            t12 = Some(t);
        }
        if b.2.stamina_frac() > 0.9 {
            t90 = Some(t);
        }
        t += 1.0 / 60.0;
    }
    assert!(t12.unwrap() < 20.0 && t90.unwrap() > 90.0 && t90.unwrap() < 300.0);
    let mut b = body(22.0);
    let mut t = 0.0;
    while t < 40.0 && n(&b, "reserve") > 0.06 * n(&b, "maod") {
        b.step(1.0 / 60.0, &json!({"move":[0,1],"sprint":true}), &mut env, &json!({}), None);
        t += 1.0 / 60.0;
    }
    let hr0 = n(&b, "hr");
    run(&mut b, 60.0, &json!({}), &mut env, &json!({}));
    assert!(hr0 - n(&b, "hr") > 15.0 && hr0 - n(&b, "hr") < 60.0);
    let mut b = body(22.0);
    let (mut count, mut blown) = (0, false);
    while count < 40 && !blown {
        let evs = run(&mut b, 4.0, &json!({"move":[0,1],"sprint":true}), &mut env, &json!({}));
        blown = evs.iter().any(|e| e["e"] == "blown");
        b.step(1.0 / 60.0, &json!({"stance":"prone"}), &mut env, &json!({}), None);
        run(&mut b, 10.0, &json!({}), &mut env, &json!({}));
        b.step(1.0 / 60.0, &json!({"stance":"stand"}), &mut env, &json!({}), None);
        run(&mut b, 2.0, &json!({}), &mut env, &json!({}));
        count += 1;
    }
    assert!((4..=20).contains(&count));
}
