//! ngc-naval's ships against the JS: native/golden/naval/ships.json (exporter tools/golden/naval/ships.mjs).
//! The ALBATROSS's plan (deck, island, ladders, lifts, mounts, hull sections), heightField / fpTop, the built ship's
//! moving deck replayed in order (lifts, JBD, tug, the parked aircraft in the deck), the KRAKEN, the LEVIATHAN (and
//! its turrets), the container ship, ships.js's contract numbers.
//! `cargo test -p ngc-naval --test ships -- --nocapture`

use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s, sha256_hex};
use ngc_naval::albatross::{self as alb, Dims, Footprint, Ladder, Mount};
use ngc_naval::cv41plan::cv41_edge;
use ngc_naval::ships::{self, ShipParts};
use ngc_naval::{containership, kraken, leviathan, tables};

fn golden() -> Golden {
    Golden::load("naval/ships.json")
}
fn num(v: &Value) -> f64 {
    f64_of(v)
}
fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(num(v)) }
}
fn pairs(v: &Value) -> Vec<[f64; 2]> {
    v.as_array().unwrap().iter().map(|p| [num(&p[0]), num(&p[1])]).collect()
}
fn nums(acc: &mut Acc, got: &[f64], want: &Value, at: &str) {
    let w = f64s(want);
    acc.eq(got.len(), w.len(), || format!("{at}.len"));
    for (i, (g, w)) in got.iter().zip(&w).enumerate() {
        acc.num(*g, *w, || format!("{at}[{i}]"));
    }
}
fn cmp_dims(acc: &mut Acc, d: &Dims, w: &Value, at: &str) {
    acc.num(d.L, num(&w["L"]), || format!("{at}.L"));
    acc.num(d.W, num(&w["W"]), || format!("{at}.W"));
    acc.num(d.DECK, num(&w["DECK"]), || format!("{at}.DECK"));
    match d.tower {
        Some([x, z, h]) => {
            acc.num(x, num(&w["TOWER_X"]), || format!("{at}.TOWER_X"));
            acc.num(z, num(&w["TOWER_Z"]), || format!("{at}.TOWER_Z"));
            acc.num(h, num(&w["TOWER_H"]), || format!("{at}.TOWER_H"));
        }
        None => acc.eq(w.get("TOWER_X").is_none(), true, || format!("{at}: no tower")),
    }
}
fn cmp_ladder(acc: &mut Acc, l: &Ladder, w: &Value, at: &str) {
    acc.eq(l.ship, w["ship"].as_str().unwrap(), || format!("{at}.ship"));
    acc.eq(l.name, w["name"].as_str().unwrap(), || format!("{at}.name"));
    acc.eq(l.side.map(|s| s as u64), w["side"].as_u64(), || format!("{at}.side"));
    for (k, g) in [("lx", l.lx), ("lz", l.lz), ("yaw", l.yaw), ("y0", l.y0), ("y1", l.y1), ("w", l.w)] {
        acc.num(g, num(&w[k]), || format!("{at}.{k}"));
    }
    nums(acc, &l.top, &w["top"], &format!("{at}.top"));
    acc.eq(l.cage, w["cage"].as_bool().unwrap_or(false), || format!("{at}.cage"));
    acc.eq(l.rope, w["rope"].as_bool().unwrap_or(false), || format!("{at}.rope"));
    acc.eq(l.drawn, w["drawn"].as_bool().unwrap(), || format!("{at}.drawn"));
}
fn cmp_mounts(acc: &mut Acc, m: &[Mount], w: &Value, at: &str) {
    let w = w.as_array().unwrap();
    acc.eq(m.len(), w.len(), || format!("{at}.len"));
    for (i, (m, w)) in m.iter().zip(w).enumerate() {
        acc.eq(m.kind, w["kind"].as_str().unwrap(), || format!("{at}[{i}].kind"));
        nums(acc, &[m.pos.x, m.pos.y, m.pos.z], &w["pos"], &format!("{at}[{i}].pos"));
        nums(acc, &[m.dir.x, m.dir.y, m.dir.z], &w["dir"], &format!("{at}[{i}].dir"));
        acc.eq(m.gun.map(|g| g as u64), w["gun"].as_u64(), || format!("{at}[{i}].gun"));
        match m.arc {
            Some(a) => nums(acc, &a, &w["arc"], &format!("{at}[{i}].arc")),
            None => acc.eq(w["arc"].is_null(), true, || format!("{at}[{i}].arc")),
        }
        acc.num(m.yaw, num(&w["yaw"]), || format!("{at}[{i}].yaw"));
    }
}
fn cmp_info(acc: &mut Acc, p: &ShipParts, w: &Value, at: &str) {
    cmp_dims(acc, &p.dims, &w["dims"], &format!("{at}.dims"));
    acc.eq(p.motion, w["motion"].as_str().unwrap(), || format!("{at}.motion"));
    match p.waterline {
        Some((hl, hw)) => {
            acc.num(hl, num(&w["waterline"]["hl"]), || format!("{at}.waterline.hl"));
            acc.num(hw, num(&w["waterline"]["hw"]), || format!("{at}.waterline.hw"));
        }
        None => acc.eq(w["waterline"].is_null(), true, || format!("{at}.waterline")),
    }
    acc.eq(p.half_w, opt(&w["halfW"]), || format!("{at}.halfW"));
    acc.num(p.fx.0, num(&w["fx"]["wake"]), || format!("{at}.fx.wake"));
    acc.num(p.fx.1, num(&w["fx"]["smoke"]), || format!("{at}.fx.smoke"));
    nums(acc, &p.bow, &w["bow"], &format!("{at}.bow"));
    nums(acc, &p.stern, &w["stern"], &format!("{at}.stern"));
    acc.eq(p.guns as u64, w["guns"].as_u64().unwrap(), || format!("{at}.guns"));
    let lw = w["ladders"].as_array().unwrap();
    acc.eq(p.ladders.len(), lw.len(), || format!("{at}.ladders.len"));
    for (i, (l, w)) in p.ladders.iter().zip(lw).enumerate() {
        cmp_ladder(acc, l, w, &format!("{at}.ladders[{i}]"));
    }
    cmp_mounts(acc, &p.mounts, &w["mounts"], &format!("{at}.mounts"));
}

#[test]
fn albatross_plan() {
    let g = golden();
    let c = g.case("albatross-plan");
    let (i, o) = (&c["input"], &c["output"]);
    let mut ex = Acc::new("ALBATROSS plan: deck, edges, island, ladders, outline, hull sections (EXACT)", Tol::EXACT);
    let mut acc = Acc::new("ALBATROSS plan: the angled deck's landing frame (Tol::DEFAULT: sin / cos)", Tol::DEFAULT);
    cmp_dims(&mut ex, &alb::ALB, &o["ALB"], "ALB");
    let a = &o["ANGLED"];
    acc.num(alb::ANGLED.ang, num(&a["ang"]), || "ANGLED.ang".into());
    ex.num(alb::ANGLED.half_w, num(&a["halfW"]), || "ANGLED.halfW".into());
    nums(&mut ex, &alb::ANGLED.corner, &a["corner"], "ANGLED.corner");
    ex.num(alb::ANGLED.z0, num(&a["z0"]), || "ANGLED.z0".into());
    ex.num(alb::ANGLED.z1, num(&a["z1"]), || "ANGLED.z1".into());
    for (k, b) in alb::ISLAND_BOXES.iter().enumerate() {
        nums(&mut ex, b, &o["ISLAND_BOXES"][k], &format!("ISLAND_BOXES[{k}]"));
    }
    ex.eq(alb::ISLAND_BOXES.len(), o["ISLAND_BOXES"].as_array().unwrap().len(), || "ISLAND_BOXES.len".into());
    for (k, l) in alb::island_ladders().iter().enumerate() {
        cmp_ladder(&mut ex, l, &o["ISLAND_LADDERS"][k], &format!("ISLAND_LADDERS[{k}]"));
    }
    cmp_ladder(&mut ex, &alb::stern_ladder(), &o["STERN_LADDER"], "STERN_LADDER");
    for (k, e) in alb::ELEVATORS.iter().enumerate() {
        nums(
            &mut ex,
            &[e.x0, e.x1, e.z0, e.z1],
            &Value::Array(["x0", "x1", "z0", "z1"].iter().map(|n| o["ELEVATORS"][k][n].clone()).collect()),
            &format!("ELEVATORS[{k}]"),
        );
    }
    ex.num(alb::LIFT_UP, num(&o["LIFT_UP"]), || "LIFT_UP".into());
    ex.num(alb::LIFT_DOWN, num(&o["LIFT_DOWN"]), || "LIFT_DOWN".into());
    let zs = f64s(&i["zs"]);
    for (k, &z) in zs.iter().enumerate() {
        ex.num(alb::deck_half(z), num(&o["deckHalf"][k]), || format!("deckHalf({z})"));
        ex.num(alb::water_half(z), num(&o["waterHalf"][k]), || format!("waterHalf({z})"));
        nums(&mut ex, &cv41_edge(z), &o["cv41Edge"][k], &format!("cv41Edge({z})"));
        acc.num(alb::land_centre_x(z), num(&o["landCentreX"][k]), || format!("landCentreX({z})"));
        match alb::deck_edge(z) {
            Some(e) => nums(&mut ex, &e, &o["deckEdge"][k], &format!("deckEdge({z})")),
            None => ex.eq(o["deckEdge"][k].is_null(), true, || format!("deckEdge({z}) null")),
        }
    }
    for (k, p) in pairs(&i["pts"]).iter().enumerate() {
        ex.num(alb::local_deck(p[0], p[1]), num(&o["localDeck"][k]), || format!("localDeck{p:?}"));
    }
    for (k, p) in pairs(&i["tw"]).iter().enumerate() {
        ex.eq(alb::island_floor(p[0], p[1]), opt(&o["islandFloor"][k]), || format!("islandFloor{p:?}"));
    }
    for (k, p) in pairs(&i["land"]).iter().enumerate() {
        let w = f64s(&o["landAt"][k]);
        let gl = alb::land_at(p[0], p[1]);
        acc.num(gl[0], w[0], || format!("landAt{p:?}.x"));
        acc.num(gl[1], w[1], || format!("landAt{p:?}.z"));
    }
    for (name, inset) in [("deckOutline", 0.0), ("deckOutline35", 0.35)] {
        let got = alb::deck_outline(inset);
        let w = pairs(&o[name]);
        ex.eq(got.len(), w.len(), || format!("{name}.len"));
        for (k, (g, w)) in got.iter().zip(&w).enumerate() {
            ex.num(g[0], w[0], || format!("{name}[{k}].x"));
            ex.num(g[1], w[1], || format!("{name}[{k}].z"));
        }
    }
    for (name, rings) in
        [("hullRings", alb::hull_rings(alb::deck_half)), ("hullRingsKraken", alb::hull_rings(kraken::hull_half))]
    {
        let w = o[name].as_array().unwrap();
        ex.eq(rings.len(), w.len(), || format!("{name}.len"));
        for (k, (r, w)) in rings.iter().zip(w).enumerate() {
            ex.num(r.z, num(&w["z"]), || format!("{name}[{k}].z"));
            let flat: Vec<f64> = r.pts.iter().flatten().copied().collect();
            let wf: Vec<f64> = w["pts"].as_array().unwrap().iter().flat_map(f64s).collect();
            nums(&mut ex, &flat, &Value::from(wf), &format!("{name}[{k}].pts"));
        }
    }
    assert!(ex.report() & acc.report());
}

fn fp_from(v: &Value) -> Footprint {
    let pos: Vec<f32> = f64s(&v["input"]["pos"]).iter().map(|&x| x as f32).collect();
    let index: Option<Vec<u32>> = if v["input"]["index"].is_null() {
        None
    } else {
        Some(f64s(&v["input"]["index"]).iter().map(|&x| x as u32).collect())
    };
    alb::height_field(&pos, index.as_deref(), 0.5)
}
fn f32_bytes(h: &[f32]) -> Vec<u8> {
    h.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[test]
fn height_fields() {
    let g = golden();
    let mut ex = Acc::new(
        "heightField / fpTop on the baked Tomcat and synthetic geometry (EXACT); the footprint tables' hashes",
        Tol::EXACT,
    );
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("heightField-")) {
        let name = c["name"].as_str().unwrap();
        let fp = fp_from(c);
        let o = &c["output"];
        ex.num(fp.x0, num(&o["x0"]), || format!("{name}.x0"));
        ex.num(fp.z0, num(&o["z0"]), || format!("{name}.z0"));
        ex.eq(fp.nx as u64, o["nx"].as_u64().unwrap(), || format!("{name}.nx"));
        ex.eq(fp.nz as u64, o["nz"].as_u64().unwrap(), || format!("{name}.nz"));
        ex.num(fp.r, num(&o["r"]), || format!("{name}.r"));
        let h: Vec<f64> = fp.h.iter().map(|&v| v as f64).collect();
        nums(&mut ex, &h, &o["h"], &format!("{name}.h"));
        ex.eq(sha256_hex(&f32_bytes(&fp.h)), o["sha"].as_str().unwrap().to_string(), || format!("{name}.sha"));
        for (k, p) in o["probes"].as_array().unwrap().iter().enumerate() {
            let p = f64s(p);
            ex.num(alb::fp_top(&fp, p[0], p[1]), p[2], || format!("{name}.probe{k}"));
        }
    }
    // the generated footprint tables are the JS's (the Hornet's geometry is the model milestone's: its footprint is
    // data here, checked by hash)
    let a = alb::Albatross::new(true);
    let w = g.case("footprints")["output"].as_array().unwrap().clone();
    ex.eq(a.parked.len(), w.len(), || "parked.len".into());
    for (k, (p, w)) in a.parked.iter().zip(&w).enumerate() {
        for (n, gv) in [
            ("x", p.x),
            ("z", p.z),
            ("c", p.c),
            ("s", p.s),
            ("x0", p.fp.x0),
            ("z0", p.fp.z0),
            ("cell", p.fp.cell),
            ("r", p.fp.r),
        ] {
            ex.num(gv, num(&w[n]), || format!("parked[{k}].{n}"));
        }
        ex.eq((p.fp.nx as u64, p.fp.nz as u64), (w["nx"].as_u64().unwrap(), w["nz"].as_u64().unwrap()), || {
            format!("parked[{k}].n")
        });
        ex.eq(sha256_hex(&f32_bytes(&p.fp.h)), w["sha"].as_str().unwrap().to_string(), || format!("parked[{k}].sha"));
    }
    ex.eq(tables::CV41_PORT.len(), 253, || "CV41 length".into());
    assert!(ex.report());
}

#[test]
fn albatross_built() {
    let g = golden();
    let mut ex =
        Acc::new("the built ALBATROSS: lifts, JBD, deck with lifts and parked aircraft, rails (EXACT)", Tol::EXACT);
    let mut acc = Acc::new("the built ALBATROSS: mounts' yaw / arc, the fantail tug (Tol::DEFAULT)", Tol::DEFAULT);
    let mut queries = 0;
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("albatross-built-")) {
        let name = c["name"].as_str().unwrap();
        let mut p = ShipParts::albatross(c["input"]["buildTomcat"].as_bool().unwrap());
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{i}");
            match s["op"].as_str().unwrap() {
                "built" => {
                    cmp_info(&mut acc, &p, &s["info"], &at);
                    ex.num(p.albatross_ref().unwrap().jbd_k, num(&s["jbd"]), || format!("{at}.jbd"));
                }
                "lift" => {
                    let cmd = s["cmd"].as_str().unwrap_or("toggle");
                    let out = p.albatross_mut().unwrap().lift(s["i"].as_u64().unwrap() as usize, cmd);
                    ex.eq(out.map(String::from), s["out"].as_str().map(String::from), || format!("{at}.out"));
                }
                "tick" => p.tick(num(&s["dt"]), num(&s["dist"]), None),
                "jbd" => {
                    let a = p.albatross_mut().unwrap();
                    a.set_jbd(num(&s["k"]), opt(&s["dt"]));
                    ex.num(a.jbd_k, num(&s["out"]), || format!("{at}.jbdK"));
                    ex.num(a.jbd_rot_x(), num(&s["rotX"]), || format!("{at}.jbd.rotation.x"));
                }
                "boxes" => {
                    let b = p.albatross_ref().unwrap().boxes();
                    let w = s["out"].as_array().unwrap();
                    ex.eq(b.len(), w.len(), || format!("{at}.boxes.len"));
                    for (k, (b, w)) in b.iter().zip(w).enumerate() {
                        for (n, gv) in [
                            ("lx", b.lx),
                            ("lz", b.lz),
                            ("hw", b.hw),
                            ("hl", b.hl),
                            ("h", b.h),
                            ("y0", b.y0),
                            ("y1", b.y1),
                        ] {
                            ex.num(gv, num(&w[n]), || format!("{at}.boxes[{k}].{n}"));
                        }
                        ex.eq(b.lift as u64, w["lift"].as_u64().unwrap(), || format!("{at}.boxes[{k}].lift"));
                    }
                }
                "query" => {
                    let a = p.albatross_ref().unwrap();
                    for q in s["q"].as_array().unwrap() {
                        let (x, z) = (num(&q[0]), num(&q[1]));
                        ex.num(p.local_deck(x, z), num(&q[2]), || format!("{at}.localDeck({x}, {z})"));
                        ex.eq(a.lift_at(x, z).map(|i| i as i64).unwrap_or(-1), q[3].as_i64().unwrap(), || {
                            format!("{at}.liftAt({x}, {z})")
                        });
                        ex.eq(a.lift_y(x, z), opt(&q[4]), || format!("{at}.liftY({x}, {z})"));
                        queries += 1;
                    }
                }
                o => panic!("op {o}"),
            }
            let a = p.albatross_ref().unwrap();
            for (k, (l, w)) in a.lifts.iter().zip(s["lifts"].as_array().unwrap()).enumerate() {
                for (n, gv) in [("y", l.y), ("target", l.target), ("sd", l.sd), ("cx", l.cx), ("cz", l.cz)] {
                    ex.num(gv, num(&w[n]), || format!("{at}.lifts[{k}].{n}"));
                }
                ex.eq(l.moving, w["moving"].as_bool().unwrap(), || format!("{at}.lifts[{k}].moving"));
                nums(&mut ex, &l.con, &w["con"], &format!("{at}.lifts[{k}].con"));
            }
            let t = &a.tug;
            let w = &s["tug"];
            acc.num(t.s, num(&w["s"]), || format!("{at}.tug.s"));
            acc.num(t.yaw, num(&w["yaw"]), || format!("{at}.tug.yaw"));
            acc.num(t.x, num(&w["x"]), || format!("{at}.tug.x"));
            acc.num(t.z, num(&w["z"]), || format!("{at}.tug.z"));
            for (k, gv) in t.seat.iter().enumerate() {
                acc.num(*gv, num(&w["seat"][k]), || format!("{at}.tug.seat[{k}]"));
            }
        }
    }
    println!("built ALBATROSS: {queries} deck queries");
    assert!(ex.report() & acc.report());
}

#[test]
fn other_ships() {
    let g = golden();
    let mut ex = Acc::new("KRAKEN / LEVIATHAN / container ship: decks, waterlines, turrets (EXACT)", Tol::EXACT);
    let mut acc =
        Acc::new("KRAKEN / LEVIATHAN / container ship: pow / atan2 / normalised (Tol::DEFAULT)", Tol::DEFAULT);
    {
        let c = g.case("kraken");
        let o = &c["output"];
        cmp_dims(&mut ex, &kraken::KRK, &o["KRK"], "KRK");
        let poly = pairs(&o["DECK_POLY"]);
        ex.eq(poly, kraken::DECK_POLY.to_vec(), || "DECK_POLY".into());
        let el: Vec<Vec<f64>> = o["ELEVS"].as_array().unwrap().iter().map(f64s).collect();
        ex.eq(el, kraken::ELEVS.iter().map(|e| e.to_vec()).collect::<Vec<_>>(), || "ELEVS".into());
        let p = ShipParts::carrier(2);
        cmp_info(&mut acc, &p, &o["info"], "kraken");
        for (k, q) in pairs(&c["input"]["pts"]).iter().enumerate() {
            ex.num(kraken::local_deck(q[0], q[1]), num(&o["localDeck"][k]), || format!("kraken.localDeck{q:?}"));
            ex.num(p.local_deck(q[0], q[1]), num(&o["partsDeck"][k]), || format!("kraken.parts.localDeck{q:?}"));
        }
        for (k, z) in f64s(&o["zs"]).iter().enumerate() {
            ex.num(p.water_half(*z), num(&o["waterHalf"][k]), || format!("kraken.waterHalf({z})"));
        }
    }
    {
        let c = g.case("leviathan");
        let o = &c["output"];
        cmp_dims(&mut ex, &leviathan::LEV, &o["LEV"], "LEV");
        let p = ShipParts::battleship();
        cmp_info(&mut acc, &p, &o["info"], "leviathan");
        for (k, q) in pairs(&c["input"]["pts"]).iter().enumerate() {
            acc.num(leviathan::local_deck(q[0], q[1]), num(&o["localDeck"][k]), || format!("leviathan.localDeck{q:?}"));
        }
        for (k, z) in f64s(&c["input"]["zs"]).iter().enumerate() {
            acc.num(leviathan::deck_half(*z), num(&o["deckHalf"][k]), || format!("leviathan.deckHalf({z})"));
            acc.num(p.water_half(*z), num(&o["waterHalf"][k]), || format!("leviathan.waterHalf({z})"));
        }
        for (k, (t, w)) in leviathan::turrets().iter().zip(o["turrets"].as_array().unwrap()).enumerate() {
            for (n, gv) in [("z", t.z), ("y", t.y), ("ry", t.ry), ("heat", t.heat), ("cz", t.cradle_z)] {
                ex.num(gv, num(&w[n]), || format!("turret[{k}].{n}"));
            }
            ex.eq(t.aft, w["aft"].as_bool().unwrap(), || format!("turret[{k}].aft"));
        }
        let mut tt = leviathan::turrets();
        for (i, s) in g.case("leviathan-turrets")["steps"].as_array().unwrap().iter().enumerate() {
            match s["op"].as_str().unwrap() {
                "fire" => tt[s["i"].as_u64().unwrap() as usize].fire(),
                _ => {
                    for t in tt.iter_mut() {
                        t.tick(num(&s["dt"]));
                    }
                    for (k, (t, w)) in tt.iter().zip(s["turrets"].as_array().unwrap()).enumerate() {
                        ex.num(t.heat, num(&w["heat"]), || format!("turrets#{i}[{k}].heat"));
                        ex.num(t.cradle_z, num(&w["cz"]), || format!("turrets#{i}[{k}].cz"));
                        let (op, col) = t.bore();
                        ex.num(op, num(&w["op"]), || format!("turrets#{i}[{k}].opacity"));
                        nums(&mut ex, &col, &w["col"], &format!("turrets#{i}[{k}].colour"));
                    }
                }
            }
        }
    }
    {
        let c = g.case("container");
        let o = &c["output"];
        cmp_dims(&mut ex, &containership::BOX, &o["BOX"], "BOX");
        let p = ShipParts::freighter();
        cmp_info(&mut acc, &p, &o["info"], "container");
        for (k, q) in pairs(&c["input"]["pts"]).iter().enumerate() {
            ex.num(containership::local_deck(q[0], q[1]), num(&o["localDeck"][k]), || {
                format!("container.localDeck{q:?}")
            });
        }
        for (k, z) in f64s(&c["input"]["zs"]).iter().enumerate() {
            ex.num(containership::deck_half(*z), num(&o["deckHalf"][k]), || format!("container.deckHalf({z})"));
            ex.num(p.water_half(*z), num(&o["waterHalf"][k]), || format!("container.waterHalf({z})"));
        }
    }
    {
        let o = &g.case("ships")["output"];
        cmp_dims(&mut ex, &ships::CARRIER, &o["CARRIER"], "CARRIER");
        let fp: Vec<Vec<f64>> = o["FAN_POS"].as_array().unwrap().iter().map(f64s).collect();
        ex.eq(fp, ships::FAN_POS.iter().map(|f| f.to_vec()).collect::<Vec<_>>(), || "FAN_POS".into());
        for k in 0..3 {
            ex.eq(ships::TEAM[k] as u64, o["TEAM"][k.to_string()].as_u64().unwrap(), || format!("TEAM[{k}]"));
        }
        cmp_dims(&mut ex, &leviathan::LEV, &o["BSHIP"], "BSHIP");
        cmp_dims(&mut ex, &containership::BOX, &o["FREIGHTER"], "FREIGHTER");
    }
    assert!(ex.report() & acc.report());
}
