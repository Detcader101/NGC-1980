//! The ground war's battle maps against the JS: native/golden/war/gwmap.json (tools/golden/war/gwmap.mjs). Three
//! scripts of operations replayed in order on an archipelago (the sandbox island's ground and polynomial islands):
//! maps made as asked, ticks with the JS's row budget (the exporter's clock made the JS bake exactly that many rows),
//! the island index, the heights before and after a map is ready, obstacles set and the facade's queries built lazily
//! over the map's height as it then was; each grid's SHA-256 at the end.
mod common;

use common::Acc;
use ngc_core::jsmath::max;
use ngc_golden::{Golden, Tol, Value, f32_le_bytes, f64s, sha256_hex};
use ngc_war::groundwar::gwmap::{IslandMaps, Isle};
use ngc_war::runaway::rwworld::{Obstacle, sandbox_height};

fn cone(x: f64, z: f64, cx: f64, cz: f64, r: f64, top: f64) -> f64 {
    let (dx, dz) = (x - cx, z - cz);
    let d = (dx * dx + dz * dz).sqrt();
    top * (1.0 - d / r) + 0.002 * dx * dz / r - 0.0001 * dx * dx
}
fn terrain(x: f64, z: f64) -> f64 {
    if x.abs() < 300.0 && z.abs() < 300.0 {
        return sandbox_height(x, z);
    }
    let mut h = -12.0;
    for (cx, cz, r, top) in [
        (700.0, -300.0, 140.0, 22.0),
        (820.0, -250.0, 100.0, 15.0),
        (-1500.0, 900.0, 320.0, 40.0),
        (300.0, 1100.0, 60.0, 6.0),
    ] {
        h = max(h, cone(x, z, cx, cz, r, top));
    }
    h
}

fn obstacle(o: &Value) -> Obstacle {
    let f = |k: &str| o[k].as_f64().unwrap_or(0.0);
    let mut ob = if o["kind"] == "cyl" {
        Obstacle::cyl(f("x"), f("z"), f("r"), f("h"), "rock")
    } else {
        Obstacle::boxed(f("x"), f("z"), f("hx"), f("hz"), f("yaw"), f("h"), "wall")
    };
    // (a base the caller gave is dropped by setObstacles: given here so the port has to drop it too)
    ob.y = o["y"].as_f64();
    ob
}

fn state(maps: &IslandMaps) -> Value {
    Value::Array(
        maps.maps()
            .map(|m| serde_json::json!([m.isle, m.rows, m.ready, if m.inner_built() { 1 } else { 0 }, m.n]))
            .collect(),
    )
}

#[test]
fn battle_maps_match() {
    let g = Golden::load("war/gwmap.json");
    let mut acc = Acc::new("gwmap (maps, bake, heights, facade queries)", Tol::DEFAULT);
    let t: &dyn Fn(f64, f64) -> f64 = &terrain;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let opts = &c["input"]["opts"];
        let isles: Vec<Isle> = c["input"]["islands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| Isle { x: i[1].as_f64().unwrap(), z: i[2].as_f64().unwrap(), r: i[3].as_f64().unwrap() })
            .collect();
        let mut maps = IslandMaps::new(isles, opts["res"].as_f64(), opts["pad"].as_f64());
        for (k, op) in c["output"]["ops"].as_array().unwrap().iter().enumerate() {
            let a = f64s(&op["a"]);
            let at = |w: &str| format!("{name} op {k} {} {w}", op["op"]);
            match op["op"].as_str().unwrap() {
                "get" => {
                    let m = maps.get(a[0] as usize);
                    for (gv, w) in [m.x0, m.z0, m.n as f64, m.half].iter().zip(f64s(&op["r"])) {
                        acc.num(*gv, w, || at(""));
                    }
                }
                "has" => acc.eq(maps.has(a[0] as usize), op["r"].as_bool().unwrap(), || at("")),
                "tick" => {
                    let rows = a[0] as usize;
                    let done = if rows == 0 {
                        maps.bake_all(t);
                        true
                    } else {
                        maps.tick(t, rows)
                    };
                    acc.eq(done, op["r"].as_bool().unwrap(), || at(""));
                }
                "at" => {
                    for p in op["r"].as_array().unwrap() {
                        let got = maps.at(p[0].as_f64().unwrap(), p[1].as_f64().unwrap()).map_or(-1, |k| k as i64);
                        acc.eq(got, p[2].as_i64().unwrap(), || at("isle"));
                    }
                }
                "height" => {
                    let m = maps.map(a[0] as usize).unwrap();
                    for p in op["r"].as_array().unwrap() {
                        let (x, z) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
                        acc.val(m.height(t, x, z), &p[2], || at("h"));
                        acc.eq(m.inside(x, z), p[3].as_bool().unwrap(), || at("inside"));
                        acc.eq(m.water(t, x, z), p[4].as_bool().unwrap(), || at("water"));
                    }
                }
                "set" => {
                    let list = op["obs"].as_array().unwrap().iter().map(obstacle).collect();
                    acc.eq(maps.set_obstacles(a[0] as usize, list), op["r"].as_bool().unwrap(), || at(""));
                }
                "q" => {
                    let m = maps.map(a[0] as usize).unwrap();
                    m.with_world(t, |w| {
                        for (j, q) in op["r"].as_array().unwrap().iter().enumerate() {
                            let qa = f64s(&q[1]);
                            let qat = || at(&format!("{j} {}", q[0]));
                            match q[0].as_str().unwrap() {
                                "los" => acc.eq(
                                    w.los(qa[0], qa[1], qa[2], qa[3], qa[4], qa[5]),
                                    q[2].as_bool().unwrap(),
                                    qat,
                                ),
                                "ray" => {
                                    let h = w.raycast(qa[0], qa[1], qa[2], qa[3], qa[4], qa[5]);
                                    acc.eq(h.is_some(), !q[2].is_null(), qat);
                                    if let Some(h) = h
                                        && !q[2].is_null()
                                    {
                                        acc.val(h.t, &q[2][0], qat);
                                        acc.eq(h.ob.map_or(-1, |o| o as i64), q[2][1].as_i64().unwrap(), qat);
                                    }
                                }
                                "cover" => {
                                    let got = w.cover_points(qa[0], qa[1], qa[2]);
                                    let want: Vec<(usize, usize)> = q[2]
                                        .as_array()
                                        .unwrap()
                                        .iter()
                                        .map(|p| (p[0].as_u64().unwrap() as usize, p[1].as_u64().unwrap() as usize))
                                        .collect();
                                    acc.eq(got, want, qat);
                                }
                                "steer" => {
                                    let s = w.steer(qa[0], qa[1], qa[2], qa[3], qa[4], qa[5], qa[6]);
                                    for (gv, wv) in s.iter().zip(f64s(&q[2])) {
                                        acc.num(*gv, wv, qat);
                                    }
                                }
                                "normal" => {
                                    for (gv, wv) in w.normal(qa[0], qa[1], qa[2]).iter().zip(f64s(&q[2])) {
                                        acc.num(*gv, wv, qat);
                                    }
                                }
                                "score" => {
                                    let cp = w.obstacles[qa[0] as usize].cover[qa[1] as usize].clone();
                                    let s = w.cover_score(&cp, qa[2], qa[3], qa[4], 0.9, 1.85);
                                    acc.eq(
                                        (s.hidden, s.can_fire, s.low),
                                        (
                                            q[2][0].as_bool().unwrap(),
                                            q[2][1].as_bool().unwrap(),
                                            q[2][2].as_bool().unwrap(),
                                        ),
                                        qat,
                                    );
                                    acc.val(s.facing, &q[2][3], qat);
                                }
                                "hull" => acc.eq(
                                    w.hull_down(qa[0], qa[1], qa[2], qa[3], qa[4], 1.2, 2.4),
                                    q[2].as_bool().unwrap(),
                                    qat,
                                ),
                                o => panic!("query {o}"),
                            }
                        }
                        let want = op["obs"].as_array().unwrap();
                        acc.eq(w.obstacles.len(), want.len(), || at("obstacles"));
                        for (o, wo) in w.obstacles.iter().zip(want) {
                            let wv = f64s(wo);
                            acc.num(o.y.unwrap(), wv[0], || at("ob y"));
                            acc.num(o.big_r, wv[1], || at("ob R"));
                            acc.eq(o.cover.len(), wv[2] as usize, || at("ob cover"));
                            for (cp, wc) in o.cover.iter().zip(wv[3..].chunks(6)) {
                                for (gv, x) in [cp.x, cp.z, cp.y, cp.h, cp.nx, cp.nz].iter().zip(wc) {
                                    acc.num(*gv, *x, || at("cover spot"));
                                }
                            }
                        }
                        acc.eq(w.all_cover().len(), op["allCover"].as_u64().unwrap() as usize, || at("allCover"));
                    });
                }
                o => panic!("op {o}"),
            }
            acc.eq(state(&maps), op["st"].clone(), || at("maps' state"));
        }
        maps.bake_all(t);
        for gr in c["output"]["grids"].as_array().unwrap() {
            let m = maps.map(gr[0].as_u64().unwrap() as usize).unwrap();
            acc.eq(sha256_hex(&f32_le_bytes(&m.grid)), gr[1].as_str().unwrap().to_string(), || {
                format!("{name} grid {} sha", gr[0])
            });
            let every: Vec<f64> = m.grid.iter().step_by(997).map(|&v| v as f64).collect();
            for (gv, w) in every.iter().zip(f64s(&gr[2])) {
                acc.num(*gv, w, || format!("{name} grid {} sample", gr[0]));
            }
        }
        acc.eq(state(&maps), c["output"]["st"].clone(), || format!("{name} end state"));
    }
    assert!(acc.report());
}
