use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::footsim::{Walker, WalkerWorld, soldier_parameters};
use serde_json::{Value, json};
struct Tape<'a> {
    calls: &'a [Value],
    cursor: usize,
    args: &'a mut Acc,
    speeds: Value,
}
impl Tape<'_> {
    fn call(&mut self, name: &str, args: Value) -> Value {
        let c = &self.calls[self.cursor];
        assert_eq!(c["name"], name, "world call{}", self.cursor);
        self.args.json(&args, &c["args"], &format!("world/{}/{name}", self.cursor));
        self.cursor += 1;
        c.clone()
    }
}
fn float(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| match v["$number"].as_str() {
        Some("Infinity") => f64::INFINITY,
        Some("-Infinity") => f64::NEG_INFINITY,
        Some("NaN") => f64::NAN,
        _ => panic!("not a numeric callback result {v}"),
    })
}
impl WalkerWorld for Tape<'_> {
    fn floor(&mut self, x: f64, z: f64, y: f64, step: f64, tall: Option<f64>) -> f64 {
        let mut args = vec![json!(x), json!(z), json!(y), json!(step)];
        if let Some(tall) = tall {
            args.push(json!(tall));
        }
        float(&self.call("floor", json!(args))["result"])
    }
    fn sample(&mut self, x: f64, z: f64, out: &mut Value) {
        let c = self.call("sample", json!([x, z, out]));
        *out = c["after"].clone();
    }
    fn collide(&mut self, out: &mut Value) -> f64 {
        let c = self.call("collide", json!([out, Value::Null]));
        *out = c["after"].clone();
        float(&c["result"])
    }
    fn ladder_at(&mut self, x: f64, z: f64, y: f64, r: f64) -> Option<Value> {
        let v = self.call("ladderAt", json!([x, z, y, r]))["result"].clone();
        (!v.is_null()).then_some(v)
    }
    fn carry(&mut self, state: &mut Value) {
        let c = self.call("carry", json!([state]));
        *state = c["after"].clone();
    }
    fn settle(&mut self, state: &mut Value, on: bool) {
        let c = self.call("settle", json!([state, on]));
        *state = c["after"].clone();
    }
    fn surface_speed(&self, surface: &str) -> Option<f64> {
        self.speeds[surface]["speed"].as_f64()
    }
    fn stair_at(&mut self, x: f64, z: f64, y: f64) -> bool {
        self.call("stairAt", json!([x, z, y]))["result"] == true
    }
}
#[test]
fn source_walker_from_every_recorded_state_including_world_queries_and_scratch() {
    let golden = Golden::load("infantry/footsim.reference.json");
    let cases = golden.cases().collect::<Vec<_>>();
    let speeds = cases.iter().find(|c| c["input"]["fn"] == "SURF").unwrap()["output"].clone();
    let mut before = Acc::new("walker source raw state/scratch restoration", Tol::EXACT);
    let mut after = Acc::new("walker independent movement/world/event steps", Tol::DEFAULT);
    let mut args = Acc::new("walker world arguments", Tol::DEFAULT);
    let mut steps = 0;
    for c in &cases {
        if c["input"]["fn"] == "SOLDIER" {
            before.json(soldier_parameters(), &c["output"], "SOLDIER literals");
            continue;
        }
        if c["input"]["fn"] == "SURF" {
            continue;
        }
        let mut w = Walker::default();
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            w.state = s["state"]["walker"].clone();
            w.sample = s["state"]["scratch"]["sample"].clone();
            w.collision = s["state"]["scratch"]["collision"].clone();
            let label = format!("{}/{i}", c["name"].as_str().unwrap());
            before.json(
                &json!({"walker":w.state,"scratch":{"sample":w.sample,"collision":w.collision}}),
                &json!({"walker":s["state"]["walker"],"scratch":s["state"]["scratch"]}),
                &label,
            );
            let cmd = &s["input"];
            let mut world = Tape {
                calls: s["next"]["calls"].as_array().unwrap(),
                cursor: 0,
                args: &mut args,
                speeds: speeds.clone(),
            };
            if cmd["op"] == "place" {
                let a = &cmd["at"];
                w.place(float(&a[0]), float(&a[1]), float(&a[2]), float(&a[3]));
            } else {
                for (k, v) in cmd["patch"].as_object().into_iter().flatten() {
                    w.state[k] = v.clone();
                }
                w.step(float(&cmd["dt"]), &cmd["intent"], &mut world);
            }
            assert_eq!(world.cursor, world.calls.len());
            after.json(
                &json!({"walker":w.state,"scratch":{"sample":w.sample,"collision":w.collision}}),
                &json!({"walker":s["next"]["walker"],"scratch":s["next"]["scratch"]}),
                &label,
            );
            steps += 1;
        }
    }
    println!("{steps} independent walker steps");
    assert!(before.report() & after.report() & args.report());
}
