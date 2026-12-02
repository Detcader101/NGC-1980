//! wheeledenv.js against the JS: native/golden/ground/wheeledenv.json (exporter: tools/golden/ground/wheeledenv.mjs).
//! The ground host's stub world 'interior' (the same seed as ground.json's: its input builds the world here), a stub
//! WORLD written out as the exporter writes it, and the script of frames and env queries replayed in order (the
//! lattice / surface / bridge caches and the vehicle's state carry over).

#[path = "common/groundworld.rs"]
mod groundworld;
use groundworld::*;
#[path = "common/wworld.rs"]
mod wworld;

use ngc_golden::{Acc, Golden, Tol, f64_of, f64s};
use ngc_ground::root::ground::GroundHost;
use ngc_ground::wheeled::vehiclefm::{CollideOut, Env, GroundOut};
use ngc_ground::wheeled::wheeledenv::*;
use serde_json::{Value, json};

#[test]
fn wheeledenv_golden() {
    let world = Golden::load("ground/ground.json");
    let (mut w, gr, _) = build(&world.case("interior")["input"]);
    let gr: GroundHost = gr;
    let g = Golden::load("ground/wheeledenv.json");
    let case = g.case("interior");
    let mut we = WorldEnv::new(HOLES.to_vec());
    let mut acc = Acc::new("wheeledenv.js: frames and env queries on the stub world", Tol::DEFAULT);
    let mut v = VehWorld::new(None);
    let mut frames = 0;
    for (k, op) in case["ops"].as_array().unwrap().iter().enumerate() {
        let a = &op["args"];
        let at = format!("#{k} {}", op["op"]);
        let got = match op["op"].as_str().unwrap() {
            "frame" => {
                let pos = f64s(&a["pos"]);
                let vel = f64s(&a["vel"]);
                let me = a["self"].as_u64();
                // the exporter makes a fresh V for each spot and frames it three times
                if frames % 3 == 0 {
                    v = VehWorld::new(me);
                }
                frames += 1;
                we.frame(&gr, &mut w, &mut v, [pos[0], pos[1], pos[2]], [vel[0], vel[1], vel[2]], f64_of(&a["L"]));
                json!({ "near": v.near, "boxes": v.boxes.len(), "circles": v.circles.len(),
                        "others": v.others.as_ref().map(|o| o.iter().map(|b| b.id).collect::<Vec<_>>()),
                        "onBridge": v.on_bridge, "bridgeRoad": v.bridge_road.as_ref().map(|r| json!([r.y, r.s, r.hw])),
                        "shipNear": v.ship_near, "deckLevel": v.deck_level })
            }
            "query" => {
                let (x, z) = (f64_of(&a["x"]), f64_of(&a["z"]));
                let mut env = VehicleEnv { we: &mut we, gr: &gr, w: &mut w, v: &mut v, y: f64_of(&a["y"]) };
                let mut g = GroundOut::default();
                env.ground(x, z, &mut g);
                let deck = env.v.on_deck;
                let water = env.water(x, z);
                let mut c = CollideOut::default();
                let hit = env.collide(x, f64_of(&a["cy"]), z, f64_of(&a["r"]), &mut c);
                json!({ "g": [g.h, g.nx, g.ny, g.nz, g.surf, g.vx, g.vy, g.vz, g.mu], "deck": deck,
                        "water": if water == f64::NEG_INFINITY { json!("-Infinity") } else { json!(water) },
                        "c": if hit { json!({ "depth": c.depth, "n": [c.nx, c.ny, c.nz, c.vx, c.vy, c.vz], "mu": c.mu, "id": c.id }) } else { Value::Null } })
            }
            "stats" => {
                let (cells, rate) = we.stats();
                json!([cells, rate])
            }
            o => panic!("op {o}"),
        };
        acc.json(&got, &op["out"], &at);
    }
    assert!(acc.report());
}
