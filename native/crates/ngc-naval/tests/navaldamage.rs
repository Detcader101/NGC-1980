//! ngc-naval's ship damage against the JS: native/golden/naval/navaldamage.json (exporter
//! tools/golden/naval/navaldamage.mjs). Random scripts of hits / updates / repairs per spec, replayed in order on the
//! same seeded dice; the generator's cursor and the whole state after every operation. Only + - * / and hypot inside:
//! EXACT. `cargo test -p ngc-naval --test navaldamage -- --nocapture`

use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_naval::navaldamage::*;
use ngc_war::dice::Counted;

fn num(v: &Value) -> f64 {
    f64_of(v)
}
fn ev_eq(acc: &mut Acc, e: &DmgEvent, w: &Value, at: &str) {
    let kind = w["e"].as_str().unwrap();
    let ok = match e {
        DmgEvent::PlantOut(i) => kind == "plantOut" && w["i"].as_u64() == Some(*i as u64),
        DmgEvent::RudderJam(d) => kind == "rudderJam" && num(&w["dir"]) == *d,
        DmgEvent::Holed(c) => kind == "holed" && w["comp"].as_str() == Some(c),
        DmgEvent::Fire(at) => kind == "fire" && f64s(&w["at"]) == at.to_vec(),
        DmgEvent::Sinking => kind == "sinking",
        DmgEvent::FireOut => kind == "fireOut",
    };
    acc.eq(ok, true, || format!("{at}: {e:?} vs {w}"));
}
fn cmp_state(acc: &mut Acc, n: &ShipDamage, s: &Value, at: &str) {
    let plants = f64s(&s["plants"]);
    acc.eq(n.plants.len(), plants.len(), || format!("{at}.plants.len"));
    for (i, (g, w)) in n.plants.iter().zip(&plants).enumerate() {
        acc.num(*g, *w, || format!("{at}.plants[{i}]"));
    }
    for (k, g) in [
        ("steering", n.steering),
        ("jamDir", n.jam_dir),
        ("speedK", n.speed_k),
        ("steerK", n.steer_k),
        ("jam", n.jam),
        ("list", n.list),
        ("trim", n.trim),
        ("settle", n.settle),
    ] {
        acc.num(g, num(&s[k]), || format!("{at}.{k}"));
    }
    acc.eq(n.sunk, s["sunk"].as_bool().unwrap(), || format!("{at}.sunk"));
    for (i, (c, w)) in n.comp.iter().zip(s["comp"].as_array().unwrap()).enumerate() {
        acc.eq(c.id, w["id"].as_str().unwrap(), || format!("{at}.comp[{i}].id"));
        for (k, g) in [("z0", c.z0), ("z1", c.z1), ("water", c.water), ("hole", c.hole), ("side", c.side)] {
            acc.num(g, num(&w[k]), || format!("{at}.comp[{i}].{k}"));
        }
    }
    let fires = s["fires"].as_array().unwrap();
    acc.eq(n.fires.len(), fires.len(), || format!("{at}.fires.len"));
    for (i, (f, w)) in n.fires.iter().zip(fires).enumerate() {
        for (k, g) in [("x", f.x), ("z", f.z), ("k", f.k), ("t", f.t)] {
            acc.num(g, num(&w[k]), || format!("{at}.fires[{i}].{k}"));
        }
    }
    let ev = s["events"].as_array().unwrap();
    acc.eq(n.events.len(), ev.len(), || format!("{at}.events.len"));
    for (e, w) in n.events.iter().zip(ev) {
        ev_eq(acc, e, w, at);
    }
}

#[test]
fn navaldamage_scripts() {
    let g = Golden::load("naval/navaldamage.json");
    let mut acc =
        Acc::new("navaldamage: scripts, the whole state and the dice cursor after every operation (EXACT)", Tol::EXACT);
    let specs = &g.case("specs")["output"];
    for (name, s) in SHIP_SPECS {
        let w = &specs[name];
        for (k, v) in [
            ("L", s.L),
            ("B", s.B),
            ("reserve", s.reserve),
            ("pump", s.pump),
            ("fireK", s.fire_k),
            ("steerZ", s.steer_z),
            ("draft", s.draft),
        ] {
            acc.num(v, num(&w[k]), || format!("SHIP_SPECS.{name}.{k}"));
        }
        let pl: Vec<Vec<f64>> = w["plants"].as_array().unwrap().iter().map(f64s).collect();
        acc.eq(s.plants.iter().map(|p| p.to_vec()).collect::<Vec<_>>(), pl, || format!("SHIP_SPECS.{name}.plants"));
    }
    let mut ops = 0;
    for c in g.cases().filter(|c| c["name"] != "specs") {
        let name = c["name"].as_str().unwrap();
        let spec = ship_spec(c["input"]["spec"].as_str().unwrap()).unwrap();
        let mut d = Counted::new(Mulberry32::new(c["input"]["seed"].as_u64().unwrap() as u32));
        let mut n = ShipDamage::new(spec);
        for (i, op) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{i}");
            match op["op"].as_str().unwrap() {
                "hit" => {
                    let p = if op["at"].is_null() {
                        None
                    } else {
                        let a = f64s(&op["at"]);
                        Some([a[0], a[1], a[2]])
                    };
                    let part = n.hit(num(&op["amount"]), p, &mut d);
                    acc.eq(part, op["out"].as_str().unwrap().to_string(), || format!("{at}.part"));
                }
                "update" => {
                    let out = n.update(num(&op["dt"]), &mut d);
                    let w = op["out"].as_array().unwrap();
                    acc.eq(out.len(), w.len(), || format!("{at}.out.len"));
                    for (e, w) in out.iter().zip(w) {
                        ev_eq(&mut acc, e, w, &at);
                    }
                }
                "repair" => n.repair(),
                "damaged" => acc.eq(n.damaged(), op["out"].as_bool().unwrap(), || format!("{at}.damaged")),
                o => panic!("op {o}"),
            }
            acc.eq(d.calls, op["cursor"].as_u64().unwrap(), || format!("{at}.cursor"));
            cmp_state(&mut acc, &n, &op["state"], &at);
            ops += 1;
        }
    }
    println!("navaldamage: {ops} operations");
    assert!(acc.report());
}
