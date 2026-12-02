use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::footplatform::{self, Attitude, PlatformWorld, ShipFrame};
use serde_json::{Value, json};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap()
}
fn frame(v: &Value) -> ShipFrame {
    ShipFrame {
        position: Vector3::new(n(&v["p"], "x"), n(&v["p"], "y"), n(&v["p"], "z")),
        yaw: n(v, "yaw"),
        attitude: v.get("att").map(|a| Attitude { heave: n(a, "heave"), pitch: n(a, "pitch"), roll: n(a, "roll") }),
    }
}
struct Tape<'a> {
    calls: &'a [Value],
    cursor: usize,
    args: &'a mut Acc,
    ship: ShipFrame,
    lifts: bool,
}
impl Tape<'_> {
    fn call(&mut self, name: &str, args: Value) -> Value {
        let c = &self.calls[self.cursor];
        assert_eq!(c["name"], name);
        self.args.json(&args, &c["args"], name);
        self.cursor += 1;
        c["result"].clone()
    }
}
impl PlatformWorld for Tape<'_> {
    fn deck_y(&mut self, x: f64, z: f64, max_y: f64) -> f64 {
        self.call("deckY", json!([x, z, max_y])).as_f64().unwrap()
    }
    fn ship_at(&mut self, x: f64, z: f64) -> Option<Value> {
        let v = self.call("shipAt", json!([x, z]));
        (!v.is_null()).then_some(v)
    }
    fn frame(&self, u: &Value) -> ShipFrame {
        assert_eq!(u, &json!({"$ship":1}));
        self.ship
    }
    fn alive(&mut self, u: &Value) -> bool {
        self.call("alive", json!([u])).as_bool().unwrap()
    }
    fn has_sub_y(&self) -> bool {
        self.lifts
    }
    fn sub_y(&mut self, u: &Value, x: f64, z: f64) -> Option<f64> {
        self.call("subY", json!([u, x, z])).as_f64()
    }
}
#[test]
fn source_ship_transforms_and_independently_restored_carry_settle() {
    let g = Golden::load("infantry/footplatform.reference.json");
    let mut raw = Acc::new("platform restoration", Tol::EXACT);
    let mut out = Acc::new("platform transforms/carry/settle", Tol::DEFAULT);
    let mut args = Acc::new("platform world arguments", Tol::DEFAULT);
    let mut steps = 0;
    for c in g.cases() {
        if let Some(op) = c["input"]["fn"].as_str() {
            let a = &c["input"]["args"];
            let f = frame(&a[0]);
            let x = a[1].as_f64().unwrap();
            let y = a[2].as_f64().unwrap();
            let result = match op {
                "toLocal" => json!(f.to_local(x, y)),
                "toWorld" => {
                    let v = f.to_world(x, y);
                    json!({"x":v[0],"z":v[1]})
                }
                "fromShip" | "toShip" => {
                    let z = a[3].as_f64().unwrap();
                    let v = if op == "fromShip" { f.from_ship(x, y, z) } else { f.to_ship(x, y, z) };
                    json!({"x":v.x,"y":v.y,"z":v.z})
                }
                _ => panic!("unknown transform"),
            };
            out.json(&result, &c["output"], c["name"].as_str().unwrap());
            continue;
        }
        for s in c["steps"].as_array().unwrap() {
            let mut o = s["state"]["o"].clone();
            raw.json(&o, &s["state"]["o"], "raw");
            let cmd = &s["input"];
            for (k, v) in cmd["patch"].as_object().into_iter().flatten() {
                o[k] = v.clone();
            }
            let mut w = Tape {
                calls: s["next"]["calls"].as_array().unwrap(),
                cursor: 0,
                args: &mut args,
                ship: frame(&s["next"]["ship"]),
                lifts: c["input"]["lifts"] == true,
            };
            if cmd["op"] == "carry" {
                footplatform::carry(&mut o, &mut w);
            } else {
                footplatform::settle(&mut o, cmd["on"].as_bool().unwrap_or(true), &mut w);
            }
            assert_eq!(w.cursor, w.calls.len());
            out.json(&o, &s["next"]["o"], "next");
            steps += 1;
        }
    }
    println!("{steps} independently restored platform steps");
    assert!(raw.report() & out.report() & args.report());
}
