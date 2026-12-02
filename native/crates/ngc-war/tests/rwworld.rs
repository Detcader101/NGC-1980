//! The RUNAWAY's world query, sandbox island and hit contract against the JS: native/golden/war/rwworld.json
//! (tools/golden/war/rwworld.mjs). Query scripts replayed in order on the island (two seeds) and two synthetic worlds.
mod common;

use common::Acc;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::runaway::hit::{self, HitIn, HitType};
use ngc_war::runaway::rwworld::{Baked, ObKind, Obstacle, World, sandbox_height, sandbox_island};

fn obstacles_of(v: &Value) -> Vec<Obstacle> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|o| {
            let f = |k: &str| o[k].as_f64().unwrap_or(0.0);
            let mut x = if o["kind"] == "cyl" {
                Obstacle::cyl(f("x"), f("z"), f("r"), f("h"), "")
            } else {
                Obstacle::boxed(f("x"), f("z"), f("hx"), f("hz"), f("yaw"), f("h"), "")
            };
            x.y = Some(f("y"));
            x
        })
        .collect()
}

fn script(acc: &mut Acc, w: &World, name: &str, c: &Value) {
    let want = c["output"]["obstacles"].as_array().unwrap();
    acc.eq(w.obstacles.len(), want.len(), || format!("{name} obstacles"));
    for (k, (o, x)) in w.obstacles.iter().zip(want).enumerate() {
        acc.eq(o.kind == ObKind::Cyl, x["kind"] == "cyl", || format!("{name} ob {k} kind"));
        for (g, key) in [(o.x, "x"), (o.z, "z"), (o.h, "h"), (o.y.unwrap(), "y"), (o.big_r, "R")] {
            acc.val(g, &x[key], || format!("{name} ob {k} {key}"));
        }
        let wc = x["cover"].as_array().unwrap();
        acc.eq(o.cover.len(), wc.len(), || format!("{name} ob {k} cover"));
        for (cp, y) in o.cover.iter().zip(wc) {
            let a = f64s(&y.as_array().unwrap()[..6].to_vec().into());
            for (g, wv) in [cp.x, cp.z, cp.y, cp.h, cp.nx, cp.nz].iter().zip(&a) {
                acc.num(*g, *wv, || format!("{name} ob {k} cover spot"));
            }
        }
    }
    for (k, q) in c["output"]["queries"].as_array().unwrap().iter().enumerate() {
        let a = f64s(&q["a"]);
        let at = |w: &str| format!("{name} q {k} {} {w}", q["op"]);
        match q["op"].as_str().unwrap() {
            "normal" => {
                let n = w.normal(a[0], a[1], a[2]);
                for (g, wv) in n.iter().zip(f64s(&q["r"])) {
                    acc.num(*g, wv, || at("n"));
                }
            }
            "water" => acc.eq(w.is_water(a[0], a[1]), q["r"].as_bool().unwrap(), || at("")),
            "los" => acc.eq(w.los(a[0], a[1], a[2], a[3], a[4], a[5]), q["r"].as_bool().unwrap(), || at("")),
            "raycast" => {
                let h = w.raycast(a[0], a[1], a[2], a[3], a[4], a[5]);
                acc.eq(h.is_some(), !q["r"].is_null(), || at("hit"));
                if let Some(h) = h
                    && !q["r"].is_null()
                {
                    acc.val(h.t, &q["r"][0], || at("t"));
                    acc.eq(h.ob.map_or(-1, |o| o as i64), q["r"][1].as_i64().unwrap(), || at("what"));
                }
            }
            "cover" => {
                let got: Vec<(usize, usize)> = w.cover_points(a[0], a[1], a[2]);
                let want: Vec<(usize, usize)> = q["r"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| (p[0].as_u64().unwrap() as usize, p[1].as_u64().unwrap() as usize))
                    .collect();
                acc.eq(got, want, || at(""));
            }
            "score" => {
                let cp = w.obstacles[a[0] as usize].cover[a[1] as usize].clone();
                let s = w.cover_score(&cp, a[2], a[3], a[4], a[5], a[6]);
                acc.eq(
                    (s.hidden, s.can_fire, s.low),
                    (q["r"][0].as_bool().unwrap(), q["r"][1].as_bool().unwrap(), q["r"][2].as_bool().unwrap()),
                    || at("flags"),
                );
                acc.val(s.facing, &q["r"][3], || at("facing"));
            }
            "hull" => {
                acc.eq(w.hull_down(a[0], a[1], a[2], a[3], a[4], a[5], a[6]), q["r"].as_bool().unwrap(), || at(""))
            }
            "steer" => {
                let s = w.steer(a[0], a[1], a[2], a[3], a[4], a[5], a[6]);
                acc.val(s[0], &q["r"][0], || at("x"));
                acc.val(s[1], &q["r"][1], || at("z"));
            }
            o => panic!("{o}"),
        }
    }
}

#[test]
fn world_query_and_island_match() {
    let g = Golden::load("war/rwworld.json");
    let mut acc = Acc::new("rwworld (island, queries)", Tol::DEFAULT);
    for seed in [1980.0, 7.0] {
        let baked = Baked::new(sandbox_height, 560.0, 1.0);
        let h = |x: f64, z: f64| baked.at(x, z);
        let water = |x: f64, z: f64| baked.at(x, z) < 0.15;
        let gc = g.case(&format!("island{seed}.ground"));
        let (obs, trees) = sandbox_island(seed);
        let wt = gc["output"]["trees"].as_array().unwrap();
        acc.eq(trees.len(), wt.len(), || format!("island {seed} trees"));
        for (t, x) in trees.iter().zip(wt) {
            for (gv, wv) in [t.x, t.z, t.h, t.r].iter().zip(f64s(x)) {
                acc.num(*gv, wv, || format!("island {seed} tree"));
            }
        }
        for p in gc["output"]["pts"].as_array().unwrap() {
            let (x, z) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
            acc.val(sandbox_height(x, z), &p[2], || format!("island {seed} exact ground"));
            acc.val(baked.at(x, z), &p[3], || format!("island {seed} baked ground"));
            acc.eq(water(x, z), p[4].as_bool().unwrap(), || format!("island {seed} water"));
        }
        let w = World::new(&h, Some(&water), obs);
        script(&mut acc, &w, &format!("island{seed}"), g.case(&format!("island{seed}.query")));
    }
    let hs = |x: f64, _z: f64| if x > 150.0 { -1.0 } else { 2.0 + if x > 60.0 { (x - 60.0) * 0.05 } else { 0.0 } };
    let c = g.case("synthetic.query");
    let w = World::new(&hs, None, obstacles_of(&c["output"]["obstacles"]));
    script(&mut acc, &w, "synthetic", c);
    let wz = |_x: f64, z: f64| z > 50.0;
    let w = World::new(&hs, Some(&wz), Vec::new());
    script(&mut acc, &w, "empty", g.case("empty.query"));
    assert!(acc.report());
}

#[test]
fn hit_contract_matches() {
    let g = Golden::load("war/rwworld.json");
    let o = &g.case("hit")["output"];
    let mut acc = Acc::new("hit.js", Tol::EXACT);
    let opt3 =
        |v: &Value| v.as_array().map(|a| [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]);
    for (k, row) in o["rows"].as_array().unwrap().iter().enumerate() {
        let i = &row["o"];
        let hin = HitIn {
            calibre: i["calibre"].as_f64(),
            mass: i["mass"].as_f64(),
            velocity: i["velocity"].as_f64(),
            energy: i["energy"].as_f64(),
            direction: opt3(&i["direction"]),
            vel: opt3(&i["vel"]),
            part: i["part"].as_str().map(String::from),
            point: opt3(&i["point"]),
            ty: i["type"].as_str().map(HitType::parse),
            pen: i["pen"].as_f64(),
            impulse: i["impulse"].as_f64(),
            side: i["side"].as_u64().map(|s| s as u8),
            weapon: None,
            src: None,
        };
        let h = hit::normalize_hit(&hin);
        let w = &row["h"];
        let at = |q: &str| format!("row {k} {q}");
        for (gv, key) in [
            (h.calibre, "calibre"),
            (h.mass, "mass"),
            (h.velocity, "velocity"),
            (h.energy, "energy"),
            (h.pen, "pen"),
            (h.impulse, "impulse"),
        ] {
            acc.val(gv, &w[key], || at(key));
        }
        for (gv, wv) in h.direction.iter().zip(f64s(&w["direction"])) {
            acc.num(*gv, wv, || at("direction"));
        }
        let normal = opt3(&row["normal"]);
        let armour = row["armour"].as_f64().unwrap();
        let (res, def, t) = hit::armour_test(&h, armour, normal);
        acc.val(res, &row["at"]["residual"], || at("residual"));
        acc.eq(def, row["at"]["defeated"].as_bool().unwrap(), || at("defeated"));
        acc.val(t, &row["at"]["t"], || at("t"));
        let (dmg, pen, _, _) = hit::machine_damage(&h, armour, normal, 1.0 / 120.0);
        acc.val(dmg, &row["md"]["dmg"], || at("dmg"));
        acc.eq(pen, row["md"]["pen"].as_bool().unwrap(), || at("pen"));
        if let Some(hpj) = row["hpj"].as_f64() {
            acc.val(hit::machine_damage(&h, armour, normal, hpj).0, &row["md2"]["dmg"], || at("dmg hpj"));
        }
    }
    for p in o["parts"].as_array().unwrap() {
        let a = f64s(&Value::Array(p.as_array().unwrap()[..3].to_vec()));
        acc.eq(hit::resolve_part(a[0], a[1], a[2]), p[3].as_str().unwrap(), || "resolvePart".into());
    }
    for a in o["ammo"].as_array().unwrap() {
        let id = a["id"].as_str().unwrap();
        let w = &a["h"];
        let h = hit::hit_from_ammo(id, &HitIn::default());
        // (the rows the JS made from the table alone: hitFromAmmo(id, {}))
        if w["side"].as_u64() == Some(0) {
            acc.val(h.pen, &w["pen"], || format!("{id} pen"));
            acc.val(h.energy, &w["energy"], || format!("{id} energy"));
        }
    }
    assert!(acc.report());
}
