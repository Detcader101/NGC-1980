use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::stancepath;
use serde_json::{Value, json};
fn v(a: &Value) -> Vector3 {
    Vector3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())
}
#[test]
fn source_stance_routes_and_floor_poles() {
    let mut a = Acc::new("stance path routes and constrained floor poles", Tol::EXACT);
    for c in Golden::load("infantry/stancepath.reference.json").cases() {
        let p = &c["input"]["args"];
        let got = if c["input"]["fn"] == "stanceRoute" {
            stancepath::stance_route(p[0].as_str().unwrap(), p[1].as_str().unwrap(), p[2].as_f64().unwrap())
                .map_or(Value::Null, |r| json!({"from":r.from,"to":r.to,"t":r.t,"weight":r.weight,"knee":null}))
        } else {
            let r = stancepath::floor_pole(
                v(&p[0]),
                v(&p[1]),
                p[2].as_f64().unwrap(),
                p[3].as_f64().unwrap(),
                p[4].as_f64().unwrap(),
                p[5].as_bool().unwrap(),
                (!p[6].is_null()).then(|| v(&p[6])),
            );
            json!([r.x, r.y, r.z])
        };
        a.json(&got, &c["output"], c["name"].as_str().unwrap());
    }
    assert!(a.report());
}
