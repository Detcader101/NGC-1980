use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_radio::occlusion::{self, CarrierFrame, Interior, Occluder, Solid, Wall};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
fn num(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn point(v: &Value) -> Vector3 {
    Vector3::new(num(v, "x"), num(v, "y"), num(v, "z"))
}
fn wall(v: &Value) -> Wall {
    Wall {
        x: num(v, "x"),
        z: num(v, "z"),
        half_width: num(v, "hw"),
        half_length: num(v, "hl"),
        y0: num(v, "y0"),
        y1: num(v, "y1"),
        yaw: num(v, "yaw"),
    }
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
struct Host {
    data: Value,
    calls: Rc<RefCell<Vec<Value>>>,
}
impl Solid for Host {
    fn near(&mut self, x: f64, z: f64, r: f64) -> Vec<Occluder> {
        self.calls.borrow_mut().push(json!({"f":"near","a":[x,z,r]}));
        self.data["near"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Occluder {
                bounds: p.get("hw").map(|_| wall(p)),
                door: truth(&p["D"]),
                crew: truth(&p["crew"]),
                furniture: truth(&p["furn"]),
            })
            .collect()
    }
}
impl Interior for Host {
    fn frame(&self) -> CarrierFrame {
        let c = &self.data["carrier"];
        CarrierFrame { position: point(&c["p"]), yaw: num(c, "yaw"), heave: num(c, "heave") }
    }
    fn boxes(&mut self) -> Vec<[f64; 6]> {
        self.calls.borrow_mut().push(json!({"f":"boxes","a":[]}));
        self.data["carrier"]["boxes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| std::array::from_fn(|i| f64_of(&a[i])))
            .collect()
    }
}
#[test]
fn oriented_slabs_and_ordered_world_queries_match_source() {
    let mut exact = Acc::new("voice wall intersection", Tol::EXACT);
    let mut calls = Acc::new("voice wall ordered live world args", Tol::DEFAULT);
    for c in Golden::load("radio/occlusion.reference.json").cases() {
        let args = &c["input"]["args"];
        let a = point(&args[0]);
        let b = point(&args[1]);
        if c["input"]["fn"] == "crosses" {
            exact.json(
                &json!(occlusion::crosses_box(a, b, &wall(&args[2]))),
                &c["output"],
                c["name"].as_str().unwrap(),
            );
        } else {
            let log = Rc::new(RefCell::new(vec![]));
            let data = &args[2];
            let mut solid = Host { data: data.clone(), calls: log.clone() };
            let mut carrier = Host { data: data.clone(), calls: log.clone() };
            let has_solid = data.get("near").is_some();
            let has_carrier = data["carrier"].is_object();
            let result = occlusion::wall_between(
                a,
                b,
                has_solid.then_some(&mut solid as &mut dyn Solid),
                has_carrier.then_some(&mut carrier as &mut dyn Interior),
            );
            exact.json(&json!(result), &c["output"]["result"], c["name"].as_str().unwrap());
            calls.json(&json!(*log.borrow()), &c["output"]["calls"], c["name"].as_str().unwrap());
        }
    }
    assert!(exact.report());
    assert!(calls.report());
}
#[test]
fn original_voicebench_narrow_door_muffles_speech() {
    struct Door;
    impl Solid for Door {
        fn near(&mut self, _: f64, _: f64, _: f64) -> Vec<Occluder> {
            vec![Occluder {
                bounds: Some(Wall { x: 0.0, z: 0.0, y0: 0.0, y1: 2.0, half_width: 0.04, half_length: 0.4, yaw: 0.0 }),
                door: true,
                ..Default::default()
            }]
        }
    }
    assert!(
        occlusion::wall_between(Vector3::new(-1.0, 1.0, 0.0), Vector3::new(1.0, 1.0, 0.0), Some(&mut Door), None),
        "narrow door leaves muffle speech"
    );
}
