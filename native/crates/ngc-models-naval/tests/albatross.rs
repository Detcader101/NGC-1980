//! units/naval/albatross.js against the JS (native/golden/models/naval-albatross.json, exporter
//! tools/golden/models/naval-albatross.mjs): the carrier's whole tree (every object, world matrix, geometry hash and
//! material), its handles and named places, the deck as the model has it, and the animation script.

mod common;

use common::{Count, TexMap, Walk, check_walk};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_naval::albatross::{self as alb, AlbOpts, Albatross, build_albatross};
use ngc_models_naval::defence::reset_seed;

fn build() -> Albatross {
    reset_seed();
    build_albatross(1, AlbOpts::default())
}

fn num(c: &mut Count, l: &str, got: f64, want: &Value) {
    c.num(l, got, want.as_f64().unwrap(), Tol::DEFAULT);
}

#[test]
fn the_carrier_is_built_as_in_the_js() {
    let gold = Golden::load("models/naval-albatross.json");
    let mats = &gold.case("materials")["output"]["materials"];
    let out = &gold.case("build")["output"];
    let t0 = std::time::Instant::now();
    let mut a = build();
    println!("built in {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
    let mut tex = TexMap::default();
    let mut w = Walk::default();
    let list = check_walk("albatross", &mut a.model, &out["objects"], mats, &mut tex, &mut w);
    println!("{}", w.summary("albatross"));
    for d in w.diffs.iter().take(30) {
        println!("  DIFF {d}");
    }
    assert!(w.diffs.is_empty(), "{} geometry buffers differ", w.diffs.len());
    // the handles
    let at = |o| list.iter().position(|&q| q == o).map(|i| i as i64).unwrap_or(-1);
    let h = &out["handles"];
    let p = &a.parts;
    for (name, o) in [
        ("hull", p.hull),
        ("deck", p.deck),
        ("tower", p.tower),
        ("band", p.band),
        ("dish", p.dish),
        ("sps48", p.sps48),
        ("lamp", p.lamp),
        ("jbd", p.jbd),
        ("crew", p.crew.unwrap()),
    ] {
        assert_eq!(at(o), h[name].as_i64().unwrap(), "handle {name}");
    }
    for (i, g) in p.guns.iter().enumerate() {
        assert_eq!(at(g.node), h["guns"][i].as_i64().unwrap(), "gun {i}");
        assert_eq!(at(g.yaw), h["gunYaw"][i].as_i64().unwrap(), "gun {i} yaw");
        assert_eq!(at(g.pitch), h["gunPitch"][i].as_i64().unwrap(), "gun {i} pitch");
    }
    for (i, l) in a.lifts.iter().enumerate() {
        assert_eq!(at(l.grp), h["lifts"][i]["grp"].as_i64().unwrap(), "lift {i}");
        assert_eq!(at(l.lamp), h["lifts"][i]["lamp"].as_i64().unwrap(), "lift {i} lamp");
    }
}

#[test]
fn the_named_places_are_the_js_ones() {
    let gold = Golden::load("models/naval-albatross.json");
    let o = &gold.case("places")["output"];
    let a = build();
    let mut c = Count::default();
    // island boxes, elevators, ladders
    for (i, b) in alb::ISLAND_BOXES.iter().enumerate() {
        assert_eq!(b.to_vec(), f64s(&o["ISLAND_BOXES"][i]), "island box {i}");
    }
    for (i, e) in alb::ELEVATORS.iter().enumerate() {
        let w = &o["ELEVATORS"][i];
        assert_eq!([e.x0, e.x1, e.z0, e.z1], ["x0", "x1", "z0", "z1"].map(|k| &w[k]).map(|v| v.as_f64().unwrap()));
    }
    assert_eq!(alb::LIFT_UP, o["LIFT_UP"].as_f64().unwrap());
    assert_eq!(alb::LIFT_DOWN, o["LIFT_DOWN"].as_f64().unwrap());
    let ls = alb::island_ladders();
    let all = [&ls[0], &ls[1], &alb::stern_ladder()];
    for (i, l) in all.iter().enumerate() {
        let w = &o["ladders"][i];
        assert_eq!(l.name, w["name"].as_str().unwrap());
        for (k, v) in [("lx", l.lx), ("lz", l.lz), ("yaw", l.yaw), ("y0", l.y0), ("y1", l.y1), ("w", l.w)] {
            num(&mut c, &format!("ladder {i} {k}"), v, &w[k]);
        }
        assert_eq!(l.top.to_vec(), f64s(&w["top"]));
        assert_eq!(l.cage, w["cage"].as_bool().unwrap_or(false), "ladder {i} cage");
        assert_eq!(l.rope, w["rope"].as_bool().unwrap_or(false), "ladder {i} rope");
    }
    // mounts
    for (i, m) in a.mounts.iter().enumerate() {
        let w = &o["mounts"][i];
        assert_eq!(m.kind, w["kind"].as_str().unwrap());
        for (k, v) in [m.pos.x, m.pos.y, m.pos.z].iter().enumerate() {
            num(&mut c, "mount pos", *v, &w["pos"][k]);
        }
        for (k, v) in [m.dir.x, m.dir.y, m.dir.z].iter().enumerate() {
            num(&mut c, "mount dir", *v, &w["dir"][k]);
        }
        num(&mut c, "arc0", m.arc[0], &w["arc"][0]);
        num(&mut c, "arc1", m.arc[1], &w["arc"][1]);
        assert_eq!(m.gun as u64, w["gun"].as_u64().unwrap());
    }
    // crew placements
    let wc = &o["crew"];
    assert_eq!(a.crew_seed as u64, wc["seed"].as_u64().unwrap());
    let wm = wc["members"].as_array().unwrap();
    assert_eq!(a.crew.len(), wm.len(), "crew count");
    for (i, (p, w)) in a.crew.iter().zip(wm).enumerate() {
        let l = format!("crew {i}");
        if p.seated {
            let at = f64s(&w["at"]);
            for (k, v) in [p.x, p.y, p.z, p.yaw.unwrap()].iter().enumerate() {
                c.num(&l, *v, at[k], Tol::DEFAULT);
            }
        } else {
            num(&mut c, &l, p.x, &w["x"]);
            num(&mut c, &l, p.y, &w["y"]);
            num(&mut c, &l, p.z, &w["z"]);
            match p.yaw {
                Some(y) => num(&mut c, &l, y, &w["yaw"]),
                None => assert!(w.get("yaw").is_none(), "{l}: yaw"),
            }
            assert_eq!(Some(p.jersey), w["jersey"].as_str(), "{l}");
            assert_eq!(p.mode, w["mode"].as_str(), "{l}: mode");
            assert_eq!(p.hands, w["hands"].as_bool().unwrap_or(false), "{l}: hands");
            assert_eq!(p.speed, w["speed"].as_f64(), "{l}: speed");
            assert_eq!(p.director.map(|d| d as u64), w["director"].as_u64(), "{l}: director");
            if let Some(path) = &p.path {
                let wp: Vec<Vec<f64>> = w["path"].as_array().unwrap().iter().map(f64s).collect();
                assert_eq!(path.iter().map(|q| q.to_vec()).collect::<Vec<_>>(), wp, "{l}: path");
            }
        }
    }
    // lifts and their consoles
    for (i, l) in a.lifts.iter().enumerate() {
        let w = &o["lifts"][i];
        for (k, v) in [("sd", l.sd), ("cx", l.cx), ("cz", l.cz), ("y", l.y), ("target", l.target), ("v", l.v)] {
            num(&mut c, &format!("lift {i} {k}"), v, &w[k]);
        }
        num(&mut c, "con lx", l.con[0], &w["con"]["lx"]);
        num(&mut c, "con lz", l.con[1], &w["con"]["lz"]);
    }
    // the parked aircraft's footprints (the Tomcat's: the Hornet's geometry is the jets port's)
    let wp = o["parked"].as_array().unwrap();
    assert_eq!(a.parked.len(), wp.len());
    for (i, (p, w)) in a.parked.iter().zip(wp).enumerate() {
        num(&mut c, "parked x", p.x, &w["x"]);
        num(&mut c, "parked z", p.z, &w["z"]);
        num(&mut c, "parked c", p.c, &w["c"]);
        num(&mut c, "parked s", p.s, &w["s"]);
        num(&mut c, "parked base", a.lifts[p.lift].y + p.offset, &w["base"]);
        if i == 0 {
            continue; // the Hornet
        }
        let f = &w["fp"];
        assert_eq!(
            (p.fp.nx as u64, p.fp.nz as u64),
            (f["nx"].as_u64().unwrap(), f["nz"].as_u64().unwrap()),
            "footprint size"
        );
        for (k, v) in [("x0", p.fp.x0), ("z0", p.fp.z0), ("cell", p.fp.cell), ("r", p.fp.r)] {
            c.num(&format!("footprint {k}"), v, f[k].as_f64().unwrap(), Tol::EXACT);
        }
        let bytes: Vec<u8> = p.fp.h.iter().flat_map(|v| v.to_le_bytes()).collect();
        if ngc_golden::sha256_hex(&bytes) != f["sha"].as_str().unwrap() {
            let wh = f64s(&f["h"]);
            let bad: Vec<usize> = (0..wh.len()).filter(|&k| p.fp.h[k] as f64 != wh[k]).collect();
            panic!(
                "footprint {i}: {} cells differ, first {:?}",
                bad.len(),
                bad.first().map(|&k| (k, p.fp.h[k], wh[k]))
            );
        }
        // fpTop over the footprint
        for k in 0..p.fp.h.len() {
            let (ii, jj) = ((k % p.fp.nx) as f64, (k / p.fp.nx) as f64);
            let x = p.fp.x0 + (ii + 0.5) * p.fp.cell;
            let z = p.fp.z0 + (jj + 0.5) * p.fp.cell;
            assert_eq!(alb::fp_top(&p.fp, x, z), p.fp.h[k] as f64);
        }
    }
    for (k, v) in [a.funnel.x, a.funnel.y, a.funnel.z].iter().enumerate() {
        num(&mut c, "funnel", *v, &o["funnel"][k]);
    }
    for (k, v) in [a.bow.x, a.bow.y, a.bow.z].iter().enumerate() {
        num(&mut c, "bow", *v, &o["bow"][k]);
    }
    for (k, v) in [a.stern.x, a.stern.y, a.stern.z].iter().enumerate() {
        num(&mut c, "stern", *v, &o["stern"][k]);
    }
    num(&mut c, "waterline hl", a.waterline.0, &o["waterline"]["hl"]);
    num(&mut c, "waterline hw", a.waterline.1, &o["waterline"]["hw"]);
    num(&mut c, "halfW", a.half_w, &o["halfW"]);
    println!("places: {}", c.share());
}

#[test]
fn the_deck_is_the_js_deck() {
    let gold = Golden::load("models/naval-albatross.json");
    let case = gold.case("deck");
    let (i, o) = (&case["input"], &case["output"]);
    let mut c = Count::default();
    let pts = |v: &Value| -> Vec<Vec<f64>> { v.as_array().unwrap().iter().map(f64s).collect() };
    for (inset, key) in [(0.0, "outline"), (0.35, "outlineInset")] {
        let got = alb::deck_outline(inset);
        let want = pts(&o[key]);
        assert_eq!(got.len(), want.len(), "{key} length");
        for (g, w) in got.iter().zip(&want) {
            c.num(key, g[0], w[0], Tol::EXACT);
            c.num(key, g[1], w[1], Tol::EXACT);
        }
    }
    let zs = f64s(&i["zs"]);
    for (k, &z) in zs.iter().enumerate() {
        c.num("deckHalf", alb::deck_half(z), o["half"][k].as_f64().unwrap(), Tol::EXACT);
        match alb::deck_edge(z) {
            None => assert!(o["edge"][k].is_null(), "deckEdge({z})"),
            Some(e) => {
                c.num("deckEdge", e[0], o["edge"][k][0].as_f64().unwrap(), Tol::EXACT);
                c.num("deckEdge", e[1], o["edge"][k][1].as_f64().unwrap(), Tol::EXACT);
            }
        }
        c.num("waterHalf", alb::water_half(z), o["water"][k].as_f64().unwrap(), Tol::EXACT);
        let e = ngc_models_naval::cv41plan::cv41_edge(z);
        c.num("cv41Edge", e[0], o["cv41"][k][0].as_f64().unwrap(), Tol::EXACT);
        c.num("cv41Edge", e[1], o["cv41"][k][1].as_f64().unwrap(), Tol::EXACT);
        c.num("landCentreX", alb::land_centre_x(z), o["centre"][k].as_f64().unwrap(), Tol::DEFAULT);
    }
    for (k, p) in pts(&i["tgrid"]).iter().enumerate() {
        let got = alb::island_floor(p[0], p[1]);
        assert_eq!(got, o["islandFloor"][k].as_f64(), "islandFloor({p:?})");
    }
    for (k, p) in pts(&i["grid"]).iter().enumerate() {
        c.num("localDeck", alb::local_deck(p[0], p[1]), o["localDeck"][k].as_f64().unwrap(), Tol::EXACT);
    }
    for (k, p) in pts(&i["uv"]).iter().enumerate() {
        let got = alb::land_at(p[0], p[1]);
        c.num("landAt", got[0], o["landAt"][k][0].as_f64().unwrap(), Tol::DEFAULT);
        c.num("landAt", got[1], o["landAt"][k][1].as_f64().unwrap(), Tol::DEFAULT);
    }
    let rings = alb::hull_rings(&alb::deck_half);
    for (k, r) in rings.iter().enumerate() {
        let w = &o["rings"][k];
        c.num("ring z", r.z, w["z"].as_f64().unwrap(), Tol::EXACT);
        for (q, p) in r.pts.iter().enumerate() {
            c.num("ring", p[0], w["pts"][q][0].as_f64().unwrap(), Tol::EXACT);
            c.num("ring", p[1], w["pts"][q][1].as_f64().unwrap(), Tol::EXACT);
        }
    }
    println!("deck: {}", c.share());
}

#[test]
fn the_animation_moves_what_the_js_moves() {
    let gold = Golden::load("models/naval-albatross.json");
    let case = gold.case("anim");
    let mut a = build();
    let mut c = Count::default();
    let root = a.model.root;
    for (k, (st, want)) in
        case["input"]["steps"].as_array().unwrap().iter().zip(case["output"]["steps"].as_array().unwrap()).enumerate()
    {
        let s = st.as_array().unwrap();
        let mut ret: Option<&str> = None;
        match s[0].as_str().unwrap() {
            "tick" => a.tick(s[1].as_f64().unwrap(), s[2].as_f64().unwrap(), s[3].as_f64().unwrap()),
            "setJBD" => a.set_jbd(s[1].as_f64().unwrap(), s.get(2).and_then(|v| v.as_f64())),
            "lift" => ret = a.lift(s[1].as_u64().unwrap() as usize, s[2].as_str().unwrap()),
            o => panic!("step {o}"),
        }
        assert_eq!(ret, want["ret"].as_str(), "step {k}: return");
        a.model.graph.update_matrix_world(root, true);
        let list = a.model.graph.subtree(root);
        for (j, &o) in list.iter().enumerate() {
            assert_eq!(a.model.graph[o].visible, want["vis"][j].as_bool().unwrap(), "step {k}: object {j} visible");
            for (q, v) in a.model.graph[o].matrix_world.elements.iter().enumerate() {
                c.num(
                    &format!("step {k} object {j} world[{q}]"),
                    *v,
                    want["world"][j][q].as_f64().unwrap(),
                    Tol::DEFAULT,
                );
            }
        }
        for (i, l) in a.lifts.iter().enumerate() {
            let col = a.model.material(&l.lamp_mat).unwrap().color;
            let wl = f64s(&want["lamps"][i]);
            for (q, v) in [col.r, col.g, col.b].iter().enumerate() {
                c.num("lamp", *v, wl[q], Tol::DEFAULT);
            }
            let w = &want["lifts"][i];
            c.num("lift y", l.y, w[0].as_f64().unwrap(), Tol::DEFAULT);
            c.num("lift target", l.target, w[1].as_f64().unwrap(), Tol::EXACT);
            assert_eq!(l.moving, w[2].as_bool().unwrap_or(false), "step {k}: lift {i} moving");
        }
        c.num("jbdK", a.jbd_k, want["jbdK"].as_f64().unwrap(), Tol::DEFAULT);
    }
    println!("animation: {}", c.share());
}

#[test]
fn totals() {
    let a = build();
    println!("ALBATROSS totals: {}", common::totals(&a.model));
    for (o, p) in a.model.meshes() {
        let n = p.geometry.vertex_count();
        if n > 1000 {
            println!("  {} {} vertices, {} triangles, {}", a.model.graph[o].name, n, n / 3, p.material);
        }
    }
    println!("decal cells: {:?}", a.sheet.cells);
}
