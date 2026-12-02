//! wheeledworld.js against the JS: native/golden/ground/wheeledworld.json (exporter: tools/golden/ground/wheeledworld.mjs).
//! One fresh lived-in world generator (`ngc_world::net::Net`), the ground = islandH, the script replayed in order.

use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_ground::wheeled::wheeledworld::WorldObstacles;
use ngc_world::net::Net;
use serde_json::{Value, json};

#[test]
fn wheeledworld_golden() {
    let g = Golden::load("ground/wheeledworld.json");
    let case = g.case("drive");
    let mut net = Net::new();
    let mut hf = |n: &mut Net, x: f64, z: f64| n.island_h(x, z);
    let mut wo = WorldObstacles::new(Vec::new());
    let mut acc = Acc::new("wheeledworld.js: near / parkedCars along a drive", Tol::DEFAULT);
    for (k, op) in case["ops"].as_array().unwrap().iter().enumerate() {
        let a = &op["args"];
        let at = format!("#{k} {}", op["op"]);
        let got = match op["op"].as_str().unwrap() {
            "near" => {
                let (x, z, r) = (f64_of(&a[0]), f64_of(&a[1]), f64_of(&a[2]));
                net.ensure(x, z);
                let (b, c) = wo.near(&mut hf, &mut net, x, z, r);
                json!({ "boxes": b.iter().map(|b| json!([b.b.x, b.b.z, b.b.yaw, b.b.hw, b.b.hl, b.b.y0, b.b.y1, b.id])).collect::<Vec<_>>(),
                        "circles": c.iter().map(|c| json!([c.x, c.z, c.r, c.y0, c.y1, c.id])).collect::<Vec<_>>() })
            }
            "parkedCars" => {
                let cars = wo.parked_cars(&mut hf, &mut net, f64_of(&a[0]), f64_of(&a[1]), f64_of(&a[2]));
                Value::Array(cars.iter().map(|c| json!([c.key, c.x, c.z, c.y, c.yaw, c.kind, c.paint])).collect())
            }
            "count" => json!(wo.count()),
            o => panic!("op {o}"),
        };
        acc.json(&got, &op["out"], &at);
    }
    assert!(acc.report());
}
