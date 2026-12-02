//! sim/damagecore.js against the JS: native/golden/war/damagecore.json (tools/golden/war/damagecore.mjs).
mod common;

use common::Acc;
use ngc_core::rng::Mulberry32;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::damagecore::{Components, HitAt, HitZone, Part};
use ngc_war::dice::{Counted, Dice};

fn tri(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}

fn table_of(v: &Value) -> Vec<Part> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| Part {
            id: p["id"].as_str().unwrap().into(),
            w: p["w"].as_f64().unwrap(),
            zones: p["zones"]
                .as_array()
                .unwrap()
                .iter()
                .map(|z| HitZone {
                    a: tri(&z["a"]),
                    b: if z["b"].is_null() { None } else { Some(tri(&z["b"])) },
                    r: z["r"].as_f64(),
                })
                .collect(),
        })
        .collect()
}

#[test]
fn scripts_replay() {
    let g = Golden::load("war/damagecore.json");
    let mut acc = Acc::new("damagecore", Tol::DEFAULT);
    for c in g.cases().filter(|c| c["name"] != "seeded") {
        let name = c["name"].as_str().unwrap();
        let mut comp = Components::new(table_of(&c["input"]["table"]));
        acc.num(comp.w, c["output"]["W"].as_f64().unwrap(), || format!("{name} W"));
        let mut rng = Counted::new(Mulberry32::new(c["input"]["seed"].as_u64().unwrap() as u32));
        let ids: Vec<String> = comp.table.iter().map(|p| p.id.clone()).collect();
        let id_of = |i: usize| Value::String(ids[i].clone());
        for (i, s) in c["output"]["steps"].as_array().unwrap().iter().enumerate() {
            let at = |k: &str| format!("{name} step {i} {} {k}", s["op"]);
            let out = &s["out"];
            match s["op"].as_str().unwrap() {
                "hit.id" | "hit.unknown" => {
                    let p = s["part"].as_str().unwrap();
                    let r = comp.hit(s["amount"].as_f64().unwrap(), HitAt::Id(p), &mut rng);
                    acc.eq(id_of(r), out.clone(), || at("id"));
                }
                "hit.point" => {
                    let r = comp.hit(s["amount"].as_f64().unwrap(), HitAt::Point(tri(&s["part"])), &mut rng);
                    acc.eq(id_of(r), out.clone(), || at("id"));
                }
                "hit.weight" => {
                    let r = comp.hit(s["amount"].as_f64().unwrap(), HitAt::Weight, &mut rng);
                    acc.eq(id_of(r), out.clone(), || at("id"));
                }
                "burst" => {
                    let r = comp.burst(
                        &tri(&s["dir"]),
                        s["power"].as_f64().unwrap(),
                        s["n"].as_u64().unwrap() as u32,
                        &mut rng,
                    );
                    acc.eq(Value::Array(r.into_iter().map(id_of).collect()), out.clone(), || at("ids"));
                }
                "zoneOf" => {
                    let r = comp.zone_of(&tri(&s["part"]), &mut rng);
                    acc.eq(id_of(r), out.clone(), || at("id"));
                }
                "pick" => {
                    let r = comp.pick(&mut rng);
                    acc.eq(id_of(r), out.clone(), || at("id"));
                }
                "repair" => comp.repair(s["k"].as_f64().unwrap(), s["floor"].as_f64().unwrap()),
                "reset" => comp.reset(),
                "query" => {
                    acc.eq(comp.damaged(), out[0].as_bool().unwrap(), || at("damaged"));
                    acc.eq(comp.worst().map(id_of).unwrap_or(Value::Null), out[1].clone(), || at("worst"));
                }
                o => panic!("op {o}"),
            }
            for (k, h) in f64s(&s["hp"]).iter().enumerate() {
                acc.num(comp.hp[k], *h, || at(&format!("hp[{k}]")));
            }
            acc.eq(comp.last.map(id_of).unwrap_or(Value::Null), s["last"].clone(), || at("last"));
            acc.eq(rng.calls, s["cursor"].as_u64().unwrap(), || at("cursor"));
        }
    }
    assert!(acc.report());
    // the share of the health values that are the JS bits (hypot only on the zone path: expected all)
}

#[test]
fn seeded_is_mulberry32() {
    let g = Golden::load("war/damagecore.json");
    let o = &g.case("seeded")["output"];
    let mut a = Mulberry32::new(12345);
    for v in f64s(&o["def"]) {
        assert_eq!(a.random(), v);
    }
    let mut b = Mulberry32::new(424242);
    for v in f64s(&o["s424242"]) {
        assert_eq!(b.random(), v);
    }
}
