use ngc_golden::{Golden, Tol, Value, compare, f64_of};
use ngc_infantry::marine::{self as m, Marine};
use serde_json::json;
fn tree(label: &str, got: &Value, want: &Value, numbers: &mut (Vec<f64>, Vec<f64>)) {
    match want {
        Value::Number(_) => {
            assert!(got.is_number(), "{label}: expected number, got {got}");
            numbers.0.push(f64_of(got));
            numbers.1.push(f64_of(want));
        }
        Value::Array(values) => {
            let actual = got.as_array().unwrap_or_else(|| panic!("{label}: expected array, got {got}"));
            assert_eq!(actual.len(), values.len(), "{label}: array length");
            for (i, (actual, expected)) in actual.iter().zip(values).enumerate() {
                tree(&format!("{label}/{i}"), actual, expected, numbers);
            }
        }
        Value::Object(values) => {
            let actual = got.as_object().unwrap_or_else(|| panic!("{label}: expected object, got {got}"));
            assert_eq!(actual.keys().collect::<Vec<_>>(), values.keys().collect::<Vec<_>>(), "{label}: keys");
            for (k, v) in values {
                tree(&format!("{label}/{k}"), &actual[k], v, numbers);
            }
        }
        _ => assert_eq!(got, want, "{label}"),
    }
}
fn checked(label: &str, got: Value, want: &Value, tol: Tol, total: &mut (Vec<f64>, Vec<f64>)) {
    let mut values = (Vec::new(), Vec::new());
    tree(label, &got, want, &mut values);
    compare(label, &values.0, &values.1, tol).assert_ok();
    total.0.extend(values.0);
    total.1.extend(values.1);
}
fn report(label: &str, values: &(Vec<f64>, Vec<f64>), tol: Tol) {
    let stats = compare(label, &values.0, &values.1, tol);
    println!("{}", stats.summary());
    stats.assert_ok();
}
fn height(env: &str, x: f64, z: f64) -> f64 {
    match env {
        "slope" => 0.3 * x - 0.2 * z,
        _ => 0.0,
    }
}
fn read(b: &Marine, env: &str, last: Value) -> Value {
    let x = f64_of(&b.state["x"]);
    let y = f64_of(&b.state["y"]);
    let z = f64_of(&b.state["z"]);
    let parts = [[-0.3, 0.3, 0.0], [0.0, 0.95, 0.0], [0.25, 1.3, 0.0], [0.0, 1.7, 0.0], [0.0, 0.22, -1.0]]
        .map(|p| b.part_at([x + p[0], y + p[1], z + p[2]]));
    let segments = [
        [[0.0, 1.0, -3.0], [0.0, 1.0, 3.0]],
        [[0.0, 0.22, -3.0], [0.0, 0.22, 3.0]],
        [[0.0, 3.0, 0.0], [0.0, -1.0, 0.0]],
        [[3.0, 1.0, -3.0], [3.0, 1.0, 3.0]],
    ]
    .map(|[a, c]| b.seg_hit([a[0] + x, a[1] + y, a[2] + z], [c[0] + x, c[1] + y, c[2] + z], 0.02));
    json!({"body":b.state,"env":env,"last":last,"queries":{"height":b.height(),"parts":parts,"segments":segments}})
}
#[test]
fn marine_all_states_and_inputs() {
    let mut exact = (vec![], vec![]);
    let mut trig = (vec![], vec![]);
    let mut steps = 0;
    for case in Golden::load("infantry/marine.reference.json").cases() {
        let name = case["name"].as_str().unwrap();
        if let Some(states) = case["steps"].as_array() {
            let env = case["input"]["env"].as_str().unwrap();
            let h = |x, z| height(env, x, z);
            let w = |_: f64, z: f64| env == "shore" && z > 1.0;
            let fresh = Marine::new(&case["input"], Some(&h));
            checked("fresh body", fresh.state, &states[0]["state"]["body"], Tol::EXACT, &mut exact);
            for (idx, s) in states.iter().enumerate() {
                let mut b = Marine { state: s["state"]["body"].clone() };
                checked("restore", read(&b, env, s["state"]["last"].clone()), &s["state"], Tol::DEFAULT, &mut trig);
                let c = &s["input"];
                let last = match c["op"].as_str().unwrap() {
                    "step" => b.step(f64_of(&c["dt"]), &c["command"], &h, if env == "shore" { Some(&w) } else { None }),
                    "hit" => b.hit(&c["hit"]),
                    "place" => {
                        let a = &c["at"];
                        b.place(f64_of(&a[0]), f64_of(&a[1]), f64_of(&a[2]), &h);
                        Value::Null
                    }
                    _ => panic!(),
                };
                checked(&format!("{name}/{idx}"), read(&b, env, last), &s["next"], Tol::DEFAULT, &mut trig);
                steps += 1;
            }
        } else {
            let a = &case["input"]["args"];
            let f = case["input"]["fn"].as_str().unwrap();
            let n = |i| f64_of(&a[i]);
            let got = match f {
                "MARINE" => m::constants().clone(),
                "segCyl" => {
                    Value::from(m::seg_cyl([n(0), n(1), n(2)], [n(3), n(4), n(5)], n(6), n(7), n(8), n(9), n(10)))
                }
                "segCapsule" => Value::from(m::seg_capsule(
                    [n(0), n(1), n(2)],
                    [n(3), n(4), n(5)],
                    [n(6), n(7), n(8)],
                    [n(9), n(10), n(11)],
                    n(12),
                )),
                _ => panic!(),
            };
            checked(name, got, &case["output"], Tol::EXACT, &mut exact);
        }
    }
    assert_eq!(steps, 840);
    report("Marine constructors and arithmetic volumes", &exact, Tol::EXACT);
    report("Marine isolated states and observations", &trig, Tol::DEFAULT);
}
// tools/groundwarbench.mjs section 1, unchanged thresholds; whole-fight section 4 needs AI/rich/care.
#[test]
fn groundwarbench_marine_body() {
    let env = |_: f64, _: f64| 0.0;
    let new = |seed| Marine::new(&json!({"role":"tl","seed":seed}), Some(&env));
    let pace = |stance: &str, v: f64| {
        let mut b = new(1);
        for _ in 0..360 {
            b.step(1.0 / 60.0, &json!({"vx":0,"vz":-v,"stance":stance}), &env, None);
        }
        f64_of(&b.state["speed"])
    };
    assert!((pace("stand", 1.52) - 1.52).abs() < 0.02);
    assert!((pace("stand", 2.74) - 2.74).abs() < 0.02);
    assert!((pace("stand", 9.0) - 4.5).abs() < 0.05);
    assert!((pace("prone", 3.0) - 0.5).abs() < 0.02);
    let mut b = new(1);
    let mut t = 0.0;
    b.step(1.0 / 60.0, &json!({"stance":"prone"}), &env, None);
    while f64_of(&b.state["stanceT"]) < 1.0 && t < 5.0 {
        b.step(1.0 / 60.0, &json!({"stance":"prone"}), &env, None);
        t += 1.0 / 60.0;
    }
    assert!(t > 0.9 && t < 1.3);
    let hill = |_: f64, z: f64| -z * 0.25;
    let mut b = Marine::new(&json!({"role":"tl"}), Some(&hill));
    for _ in 0..300 {
        b.step(1.0 / 60.0, &json!({"vx":0,"vz":-1.52,"stance":"stand"}), &hill, None);
    }
    let speed = f64_of(&b.state["speed"]);
    assert!(speed < 0.8 && speed > 0.5);
    let r1 = new(3).hit(&json!({"part":"head","hp":60}));
    let mut h2 = new(3);
    h2.hit(&json!({"part":"legL","hp":60}));
    let r2 = h2.hit(&json!({"part":"legL","hp":60}));
    let mut h3 = new(3);
    let r3 = h3.hit(&json!({"part":"armL","hp":30}));
    assert!(
        r1["kia"] == true && r2["wia"] == true && r3["kia"] == false && r3["wia"] == false && h3.state["able"] == true
    );
    let (mut kia, mut wia) = (0, 0);
    for seed in 0..200 {
        let mut q = new(seed);
        q.hit(&json!({"part":"thorax","hp":60}));
        let r = q.hit(&json!({"part":"thorax","hp":60}));
        if r["kia"] == true {
            kia += 1;
        } else if q.state["able"] == false {
            wia += 1;
        }
    }
    assert!(kia > 40 && kia < 100 && wia > 100);
    let mut s = new(1);
    let stand = s.seg_hit([-5.0, 1.0, 0.0], [5.0, 1.0, 0.0], 0.0);
    for _ in 0..120 {
        s.step(1.0 / 60.0, &json!({"stance":"prone"}), &env, None);
    }
    let prone = s.seg_hit([-5.0, 1.0, 0.0], [5.0, 1.0, 0.0], 0.0);
    let low = s.seg_hit([-5.0, 0.2, 0.0], [5.0, 0.2, 0.0], 0.0);
    assert!(stand > 0.0 && prone < 0.0 && low > 0.0);
}
