//! ground.js + platform.js against the JS: native/golden/ground/ground.json.gz (exporter:
//! tools/golden/ground/ground.mjs). Two stub worlds built here exactly as the exporter builds them; each case is a
//! script of calls replayed in order (the host keeps state: the tree grid, the streamed woods, the extra colliders,
//! clearAt's circle; the riders keep their platform state; the ships move between steps).

#[path = "common/groundworld.rs"]
mod groundworld;
use groundworld::*;

use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol, f64_of, f64s};
use ngc_ground::root::ground::*;
use ngc_ground::root::platform::Rider;
use serde_json::{Value, json};

fn sample_out(s: &Sample) -> Value {
    json!({ "h": s.h, "nx": s.nx, "ny": s.ny, "nz": s.nz, "surface": s.surface, "water": s.water, "plat": s.plat,
            "mu": s.mu, "crr": s.crr, "sink": s.sink })
}
fn spot_out(s: &Option<Spot>) -> Value {
    match s {
        Some(s) => json!({ "name": s.name, "x": s.x, "z": s.z, "y": s.y, "yaw": s.yaw, "plat": s.plat }),
        None => Value::Null,
    }
}
fn lad_out(w: &Option<LadderWorld>) -> Value {
    match w {
        Some(w) => json!({ "x": w.x, "z": w.z, "y0": w.y0, "yaw": w.yaw, "fx": w.fx, "fz": w.fz, "y1": w.y1, "w": w.w,
                           "name": w.name, "ship": w.ship, "tx": w.tx, "tz": w.tz }),
        None => Value::Null,
    }
}
fn rider_out(o: &Rider) -> Value {
    json!({ "x": o.x, "y": o.y, "z": o.z, "yaw": o.yaw, "plat": o.plat,
            "loc": o.loc.map(|l| json!({ "x": l.x, "y": l.y, "z": l.z, "wx": l.wx, "wy": l.wy, "wz": l.wz, "syaw": l.syaw, "ly": l.ly })),
            "carried": o.carried.map(|c| json!([c.dx, c.dy, c.dz, c.dyaw])) })
}
fn circ_out(n: Value, o: &Circ, moved: bool) -> Value {
    let (nx, nz) = if moved { (json!(o.nx), json!(o.nz)) } else { (Value::Null, Value::Null) };
    json!({ "n": n, "x": o.x, "z": o.z, "nx": nx, "nz": nz })
}

fn run(case: &Value, acc: &mut Acc) {
    let (mut w, mut gr, extra) = build(&case["input"]);
    let mut riders: Vec<Rider> = Vec::new();
    let name = case["name"].as_str().unwrap().to_string();
    for (k, op) in case["ops"].as_array().unwrap().iter().enumerate() {
        let a = &op["args"];
        let want = &op["out"];
        let o = op["op"].as_str().unwrap();
        let at = format!("{name} #{k} {o}");
        let got: Value = match o {
            "sample" => sample_out(&gr.sample(&mut w, f64_of(&a[0]), f64_of(&a[1]))),
            "floor" => {
                let v = f64s(a);
                fin(gr.floor(&mut w, v[0], v[1], v[2], v[3], v[4]))
            }
            "deckH" => json!(gr.deck_h(&mut w, f64_of(&a[0]), f64_of(&a[1]), opt(&a[2]))),
            "stairAt" => {
                let v = f64s(a);
                json!(gr.stair_at(&mut w, v[0], v[1], v[2]))
            }
            "platVel" => match gr.plat_vel(&mut w, f64_of(&a[0]), f64_of(&a[1])) {
                Some(v) => json!([v.vx, v.vy, v.vz, v.w, v.cx, v.cz]),
                None => Value::Null,
            },
            "collide" => {
                let mut c = Circ {
                    x: f64_of(&a["x"]),
                    z: f64_of(&a["z"]),
                    r: f64_of(&a["r"]),
                    y0: opt(&a["y0"]),
                    y1: opt(&a["y1"]),
                    nx: f64::NAN,
                    nz: f64::NAN,
                    crush: a["crush"].as_bool().unwrap(),
                };
                let skip = a["skip"].as_u64();
                let n = gr.collide(&mut w, &mut c, skip);
                let moved = !c.nx.is_nan();
                circ_out(json!(n), &c, moved)
            }
            "pushBox" | "pushCircle" => {
                let ob = &a["o"];
                let mut c = Circ {
                    x: f64_of(&ob["x"]),
                    z: f64_of(&ob["z"]),
                    r: f64_of(&ob["r"]),
                    y0: ob.get("y0").map(f64_of),
                    y1: ob.get("y1").map(f64_of),
                    nx: f64::NAN,
                    nz: f64::NAN,
                    crush: false,
                };
                let hit = if o == "pushBox" {
                    let b = &a["b"];
                    push_box(
                        &mut c,
                        &GBox {
                            x: f64_of(&b["x"]),
                            z: f64_of(&b["z"]),
                            yaw: f64_of(&b["yaw"]),
                            hl: f64_of(&b["hl"]),
                            hw: f64_of(&b["hw"]),
                            y0: f64_of(&b["y0"]),
                            y1: f64_of(&b["y1"]),
                            id: None,
                        },
                    )
                } else {
                    let b = &a["c"];
                    push_circle(&mut c, f64_of(&b["x"]), f64_of(&b["z"]), f64_of(&b["r"]))
                };
                let moved = !c.nx.is_nan();
                let mut v = circ_out(json!(hit), &c, moved);
                let m = v.as_object_mut().unwrap();
                let h = m.remove("n").unwrap();
                m.insert("hit".into(), h);
                v
            }
            "treeHit" => {
                let v = f64s(a);
                match gr.tree_hit(v[0], v[1], v[2], v[3], v[4], v[5]) {
                    Some((t, tr)) => json!({ "t": t, "x": tr.x, "z": tr.z }),
                    None => Value::Null,
                }
            }
            "ladderWorld" => {
                let id = a["ship"].as_u64().unwrap();
                let u = *w.units.iter().find(|u| u.id == id).unwrap();
                let ls = gr.ladders_of(&mut w, &u);
                let l = ls.iter().find(|l| l.name == a["name"].as_str().unwrap()).unwrap();
                lad_out(&Some(GroundHost::ladder_world(l, &u)))
            }
            "ladderAt" => {
                let v = f64s(a);
                lad_out(&gr.ladder_at(&mut w, v[0], v[1], v[2], v[3]))
            }
            "clearView" => {
                let v = f64s(&Value::Array(a.as_array().unwrap()[..6].to_vec()));
                let mut p = [v[3], v[4], v[5]];
                let hit = gr.clear_view(&mut w, v[0], v[1], v[2], &mut p, a[6].as_u64());
                json!({ "hit": hit, "p": p })
            }
            "rider" => {
                riders.push(Rider {
                    x: f64_of(&a["x"]),
                    y: f64_of(&a["y"]),
                    z: f64_of(&a["z"]),
                    yaw: f64_of(&a["yaw"]),
                    ..Default::default()
                });
                Value::Null
            }
            "carry" => {
                let r = &mut riders[a["i"].as_u64().unwrap() as usize];
                gr.carry(&mut w, r);
                rider_out(r)
            }
            "settle" => {
                let r = &mut riders[a["i"].as_u64().unwrap() as usize];
                gr.settle(&mut w, r, a["onGround"].as_bool().unwrap());
                rider_out(r)
            }
            "riderMove" => {
                let r = &mut riders[a["i"].as_u64().unwrap() as usize];
                r.x += f64_of(&a["dx"]);
                r.y += f64_of(&a["dy"]);
                r.z += f64_of(&a["dz"]);
                Value::Null
            }
            "riderLadder" => {
                riders[a["i"].as_u64().unwrap() as usize].ladder_ship = a["ship"].as_u64();
                Value::Null
            }
            "move" => {
                let id = a["id"].as_u64().unwrap();
                let u = w.units.iter_mut().find(|u| u.id == id).unwrap();
                let p = f64s(&a["p"]);
                u.frame.p = Vector3::new(p[0], p[1], p[2]);
                u.frame.yaw = f64_of(&a["yaw"]);
                if !a["att"].is_null() {
                    let t = f64s(&a["att"]);
                    u.frame.att = Some([t[0], t[1], t[2]]);
                }
                Value::Null
            }
            "lift" => {
                w.lift = f64_of(&a["y"]);
                Value::Null
            }
            "sinking" => {
                let id = a["id"].as_u64().unwrap();
                w.units.iter_mut().find(|u| u.id == id).unwrap().sinking = opt(&a["v"]);
                Value::Null
            }
            "addTrees" => {
                gr.add_trees(a["src"].as_u64().unwrap(), &f64s(&a["d"]));
                Value::Null
            }
            "removeTrees" => {
                gr.remove_trees(a["src"].as_u64().unwrap());
                Value::Null
            }
            "removeCollider" => {
                gr.remove_collider(extra[a["k"].as_u64().unwrap() as usize]);
                Value::Null
            }
            "clearAt" => {
                let v = f64s(&Value::Array(a.as_array().unwrap()[..3].to_vec()));
                json!(gr.clear_at(&mut w, v[0], v[1], v[2], a[3].as_u64()))
            }
            "deckSpot" => {
                spot_out(&gr.deck_spot(&mut w, a[0].as_u64().unwrap() as usize, a[1].as_u64(), f64_of(&a[2])))
            }
            "deckSpots" => Value::Array(gr.deck_spots(&mut w).into_iter().map(|s| spot_out(&Some(s))).collect()),
            "motorPool" | "beach" => {
                let isl = w.islands[a[0].as_u64().unwrap() as usize].clone();
                if o == "motorPool" {
                    spot_out(&gr.motor_pool(&mut w, &isl, f64_of(&a[1])))
                } else {
                    let t = if a[1].is_null() {
                        None
                    } else {
                        let t = f64s(&a[1]);
                        Some([t[0], t[1]])
                    };
                    spot_out(&gr.beach(&mut w, &isl, t))
                }
            }
            "spawns" => Value::Array(gr.spawns(&mut w).into_iter().map(|s| spot_out(&Some(s))).collect()),
            _ => panic!("op {o}"),
        };
        acc.json(&got, want, &at);
    }
}

#[test]
fn ground_golden() {
    let g = Golden::load("ground/ground.json");
    let mut acc = Acc::new("ground.js + platform.js: scripted calls on two stub worlds", Tol::DEFAULT);
    for c in g.cases() {
        run(c, &mut acc);
    }
    assert!(acc.report());
}
