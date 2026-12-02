//! armorballistics.js against the JS: native/golden/ground/armorballistics.json
//! (exporter: tools/golden/ground/armorballistics.mjs). Hit scripts are replayed whole (the armour's dice carry).
#![recursion_limit = "512"]

mod common;

use common::armor::tevent_json;
use common::{compare_tree, v3};
use ngc_golden::{Acc, Golden, Tol, Value, f64_of};
use ngc_ground::armor::armordamage::extend_armor;
use ngc_ground::armor::ballistics::{
    Armor, Hit, fire_table, kill_state, make_armor, new_shot, pen_at, resolve_hit, round, step_shot, trace_plates,
};
use ngc_ground::armor::{m60a3, m113};
use serde_json::json;

fn armour(k: &str) -> Armor {
    if k == "m113" {
        let (p, mut c) = m113::m113_armor();
        extend_armor(&mut c, "m113");
        make_armor([0.0; 3], p, c, 11)
    } else {
        let (p, mut c) = m60a3::m60a3_armor();
        extend_armor(&mut c, "m60");
        make_armor(m60a3::turret().ring, p, c, 7)
    }
}

#[test]
fn armorballistics_golden() {
    let g = Golden::load("ground/armorballistics.json");
    let mut acc = Acc::new("armorballistics.js (tables, flights, plates, traces)", Tol::DEFAULT);
    let mut hits = Acc::new("armorballistics.js resolveHit scripts (state carried)", Tol::DEFAULT);
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let out = &c["output"];
        if name == "fireTable" {
            for id in c["input"]["ids"].as_array().unwrap() {
                let id = id.as_str().unwrap();
                let rows: Vec<Value> = fire_table(id)
                    .rows
                    .iter()
                    .map(|r| json!({ "r": r.r, "el": r.el, "tof": r.tof, "v": r.v }))
                    .collect();
                compare_tree(&mut acc, &Value::Array(rows), &out[id], &format!("fireTable {id}"), &[]);
            }
        } else if name == "fireTable.at" {
            for (i, a) in out["at"].as_array().unwrap().iter().enumerate() {
                let t = fire_table(a["id"].as_str().unwrap()).at(f64_of(&a["r"]));
                compare_tree(
                    &mut acc,
                    &json!({ "el": t.el, "tof": t.tof, "v": t.v }),
                    &a["out"],
                    &format!("at#{i}"),
                    &[],
                );
            }
        } else if name == "penAt" {
            for a in out["pen"].as_array().unwrap() {
                acc.val(pen_at(&round(a["id"].as_str().unwrap()), f64_of(&a["r"])), &a["pen"], || format!("penAt {a}"));
            }
        } else if name == "flights" {
            for (i, f) in out["flights"].as_array().unwrap().iter().enumerate() {
                let mut s = new_shot(round(f["id"].as_str().unwrap()), &[0.0; 3], &[0.0; 3], &[0.0; 3], 0.0);
                s.p = v3(&f["init"]["p"]);
                s.prev = s.p;
                s.v = v3(&f["init"]["v"]);
                let wind = if f["wind"].is_null() { None } else { Some(v3(&f["wind"])) };
                let pts = f["pts"].as_array().unwrap();
                for k in 0..200 {
                    step_shot(&mut s, 1.0 / 120.0, wind.as_ref());
                    if k % 20 == 19 {
                        compare_tree(
                            &mut acc,
                            &json!({ "p": s.p, "v": s.v, "t": s.t, "dist": s.dist }),
                            &pts[k / 20],
                            &format!("flight#{i}"),
                            &[],
                        );
                    }
                }
            }
        } else if let Some(k) = name.strip_prefix("def/") {
            let a = armour(k);
            let plates: Vec<Value> = a
                .plates
                .iter()
                .map(|p| {
                    json!({ "zone": p.zone, "frame": if p.turret { "turret" } else { "hull" }, "c": p.c, "n": p.n, "u": p.u, "v": p.v, "hu": p.hu, "hv": p.hv,
                    "t": p.t, "soft": p.soft, "outer": p.outer, "ext": p.ext })
                })
                .collect();
            let comps: Vec<Value> = a
                .comps
                .iter()
                .map(|c| json!({ "id": c.id, "kind": c.kind, "frame": if c.turret { "turret" } else { "hull" }, "c": c.c, "h": c.h, "ext": c.ext, "hp": c.hp }))
                .collect();
            compare_tree(&mut acc, &json!({ "ring": a.ring, "plates": plates, "comps": comps }), out, name, &[]);
        } else if let Some(k) = name.strip_prefix("trace/") {
            let a = armour(k);
            for (i, t) in out["traces"].as_array().unwrap().iter().enumerate() {
                let r = trace_plates(&a, &v3(&t["o"]), &v3(&t["d"]), f64_of(&t["az"]));
                let got = r.map_or(
                    Value::Null,
                    |r| json!({ "zone": a.plates[r.plate].zone, "t": r.t, "cos": r.cos, "p": r.p }),
                );
                compare_tree(&mut acc, &got, &t["out"], &format!("{name}#{i}"), &[]);
            }
        } else if name.starts_with("hits/") {
            let mut a = armour(c["input"]["armour"].as_str().unwrap());
            for (i, h) in out["hits"].as_array().unwrap().iter().enumerate() {
                let hit = Hit {
                    round: round(h["round"].as_str().unwrap()),
                    range: f64_of(&h["range"]),
                    o: v3(&h["o"]),
                    d: v3(&h["d"]),
                };
                let r = resolve_hit(&mut a, &hit, f64_of(&h["az"]));
                let nn = |x: f64| if x.is_nan() { Value::Null } else { Value::from(x) };
                let got = json!({ "result": r.result, "zone": r.zone, "p": r.p, "angle": nn(r.angle), "eff": nn(r.eff), "pen": nn(r.pen),
                    "events": r.events.iter().map(tevent_json).collect::<Vec<_>>() });
                compare_tree(&mut hits, &got, &h["out"], &format!("{name}#{i}"), &[]);
                let k = kill_state(&a);
                compare_tree(
                    &mut hits,
                    &json!({ "hp": a.comps.iter().map(|c| c.hp).collect::<Vec<_>>(), "cookoff": a.cookoff, "kill": { "M": k.m, "F": k.f, "K": k.k, "crewAlive": k.crew_alive } }),
                    &json!({ "hp": h["hp"], "cookoff": h["cookoff"], "kill": h["kill"] }),
                    &format!("{name}#{i} state"),
                    &[],
                );
            }
        }
    }
    let ok = [acc.report(), hits.report()];
    assert!(ok.iter().all(|&b| b));
}
