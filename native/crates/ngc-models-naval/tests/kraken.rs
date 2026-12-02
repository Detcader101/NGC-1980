//! units/naval/kraken.js against the JS (native/golden/models/naval-kraken.json, exporter
//! tools/golden/models/naval-kraken.mjs): the whole tree, the drones' instance matrices, the handles and mounts, the
//! deck, the beacon and the lasers' beams.

mod common;

use common::{Count, TexMap, Walk, check_walk};
use ngc_golden::{Golden, Tol, f64s};
use ngc_models_naval::kraken::{build_kraken, local_deck};

#[test]
fn the_kraken_is_built_as_in_the_js() {
    let gold = Golden::load("models/naval-kraken.json");
    let mats = &gold.case("materials")["output"]["materials"];
    let out = &gold.case("build")["output"];
    let mut k = build_kraken();
    let mut w = Walk::default();
    let list = check_walk("kraken", &mut k.model, &out["objects"], mats, &mut TexMap::default(), &mut w);
    println!("{}", w.summary("kraken"));
    for d in w.diffs.iter().take(30) {
        println!("  DIFF {d}");
    }
    assert!(w.diffs.is_empty(), "{} geometry buffers differ", w.diffs.len());
    println!("KRAKEN totals: {}", common::totals(&k.model));
    let at = |o| list.iter().position(|&q| q == o).map(|i| i as i64).unwrap_or(-1);
    let h = &out["handles"];
    for (name, o) in
        [("hull", k.hull), ("deck", k.deck), ("tower", k.tower), ("band", k.band), ("dish", k.dish), ("lamp", k.lamp)]
    {
        assert_eq!(at(o), h[name].as_i64().unwrap(), "handle {name}");
    }
    for (i, g) in k.guns.iter().enumerate() {
        assert_eq!(at(g.node), h["guns"][i].as_i64().unwrap());
        assert_eq!(at(g.yaw), h["gunYaw"][i].as_i64().unwrap());
        assert_eq!(at(g.pitch), h["gunPitch"][i].as_i64().unwrap());
        assert_eq!(g.beam.map(at).unwrap_or(-1), h["beams"][i].as_i64().unwrap());
    }
    let mut c = Count::default();
    for wi in out["instances"].as_array().unwrap() {
        let o = list[wi["at"].as_u64().unwrap() as usize];
        let mats = &k.model.instances.iter().find(|(i, _)| *i == o).unwrap().1;
        let wm = f64s(&wi["m"]);
        assert_eq!(mats.len() * 16, wm.len());
        for (j, mm) in mats.iter().enumerate() {
            for q in 0..16 {
                c.num("instance", mm.elements[q] as f32 as f64, wm[j * 16 + q], Tol::EXACT);
            }
        }
    }
    for (i, m) in k.mounts.iter().enumerate() {
        let wm = &out["mounts"][i];
        assert_eq!(m.kind, wm["kind"].as_str().unwrap());
        for (q, v) in [m.pos.x, m.pos.y, m.pos.z, m.dir.x, m.dir.y, m.dir.z].iter().enumerate() {
            let want = if q < 3 { &wm["pos"][q] } else { &wm["dir"][q - 3] };
            c.num("mount", *v, want.as_f64().unwrap(), Tol::DEFAULT);
        }
    }
    println!("instances and mounts: {}", c.share());
}

#[test]
fn the_kraken_deck_and_animation() {
    let gold = Golden::load("models/naval-kraken.json");
    let d = gold.case("deck");
    for (i, p) in d["input"]["grid"].as_array().unwrap().iter().enumerate() {
        let p = f64s(p);
        assert_eq!(local_deck(p[0], p[1]), d["output"]["localDeck"][i].as_f64().unwrap(), "localDeck({p:?})");
    }
    let a = gold.case("anim");
    let mut k = build_kraken();
    let root = k.model.root;
    let mut c = Count::default();
    for (s, want) in a["input"]["steps"].as_array().unwrap().iter().zip(a["output"]["steps"].as_array().unwrap()) {
        let s = s.as_array().unwrap();
        if s[0].as_str().unwrap() == "tick" {
            k.tick(s[1].as_f64().unwrap(), s[2].as_f64().unwrap());
        } else {
            let gi = s[1].as_u64().unwrap() as usize;
            k.guns[gi].fire_beam(&mut k.model.graph, s[2].as_f64().unwrap());
        }
        k.model.graph.update_matrix_world(root, true);
        for (j, &o) in k.model.graph.subtree(root).iter().enumerate() {
            assert_eq!(k.model.graph[o].visible, want["vis"][j].as_bool().unwrap(), "object {j} visible");
            for (q, v) in k.model.graph[o].matrix_world.elements.iter().enumerate() {
                c.num("world", *v, want["world"][j][q].as_f64().unwrap(), Tol::DEFAULT);
            }
        }
        for (i, g) in k.guns.iter().enumerate() {
            if let Some(bt) = want["beamT"][i].as_f64() {
                c.num("beamT", g.beam_t, bt, Tol::DEFAULT);
            }
        }
    }
    println!("kraken animation: {}", c.share());
}
