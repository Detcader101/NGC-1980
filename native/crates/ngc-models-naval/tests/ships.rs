//! units/naval/leviathan.js and containership.js against the JS (native/golden/models/naval-leviathan.json,
//! naval-containership.json; exporters tools/golden/models/naval-leviathan.mjs, naval-containership.mjs): the whole
//! tree, the handles and mounts, the containers' instances, the deck functions, the animation.

mod common;

use common::{Count, TexMap, Walk, check_walk};
use ngc_core::three::ObjId;
use ngc_geo::Model;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_naval::{containership as cs, leviathan as lv};

fn build_check(label: &str, md: &mut Model, gold: &Golden) -> Vec<ObjId> {
    let mats = &gold.case("materials")["output"]["materials"];
    let out = &gold.case("build")["output"];
    let mut w = Walk::default();
    let list = check_walk(label, md, &out["objects"], mats, &mut TexMap::default(), &mut w);
    println!("{}", w.summary(label));
    for d in w.diffs.iter().take(30) {
        println!("  DIFF {d}");
    }
    assert!(w.diffs.is_empty(), "{label}: {} geometry buffers differ", w.diffs.len());
    println!("{label} totals: {}", common::totals(md));
    list
}

fn pose_check(label: &str, md: &mut Model, want: &Value, c: &mut Count) {
    let root = md.root;
    md.graph.update_matrix_world(root, true);
    for (j, &o) in md.graph.subtree(root).iter().enumerate() {
        assert_eq!(md.graph[o].visible, want["vis"][j].as_bool().unwrap(), "{label}: object {j} visible");
        for (q, v) in md.graph[o].matrix_world.elements.iter().enumerate() {
            c.num(label, *v, want["world"][j][q].as_f64().unwrap(), Tol::DEFAULT);
        }
    }
}

#[test]
fn the_leviathan_is_built_as_in_the_js() {
    let gold = Golden::load("models/naval-leviathan.json");
    let mut l = lv::build_leviathan();
    let list = build_check("leviathan", &mut l.model, &gold);
    let at = |o| list.iter().position(|&q| q == o).map(|i| i as i64).unwrap_or(-1);
    let h = &gold.case("build")["output"]["handles"];
    assert_eq!(at(l.hull), h["hull"].as_i64().unwrap());
    for (i, t) in l.turrets.iter().enumerate() {
        assert_eq!(at(t.node), h["turrets"][i].as_i64().unwrap());
        assert_eq!(at(t.barrels), h["barrels"][i].as_i64().unwrap());
        assert_eq!(at(t.bore), h["bores"][i].as_i64().unwrap());
    }
    for (i, g) in l.guns.iter().enumerate() {
        assert_eq!(at(g.node), h["guns"][i].as_i64().unwrap());
        assert_eq!(g.beam.map(at).unwrap_or(-1), h["beams"][i].as_i64().unwrap());
    }
    let mut c = Count::default();
    for (i, m) in l.mounts.iter().enumerate() {
        let w = &gold.case("build")["output"]["mounts"][i];
        assert_eq!(m.kind, w["kind"].as_str().unwrap());
        assert_eq!(at(m.node), w["node"].as_i64().unwrap());
        assert_eq!(m.gun.map(|g| g as u64), w["gun"].as_u64());
        for (q, v) in [m.pos.x, m.pos.y, m.pos.z, m.dir.x, m.dir.y, m.dir.z].iter().enumerate() {
            let want = if q < 3 { &w["pos"][q] } else { &w["dir"][q - 3] };
            c.num("mount", *v, want.as_f64().unwrap(), Tol::DEFAULT);
        }
    }
    // the deck
    let d = gold.case("deck");
    for (i, z) in f64s(&d["input"]["zs"]).iter().enumerate() {
        c.num("deckHalf", lv::deck_half(*z), d["output"]["half"][i].as_f64().unwrap(), Tol::DEFAULT);
        c.num("waterHalf", lv::water_half(*z), d["output"]["water"][i].as_f64().unwrap(), Tol::DEFAULT);
    }
    for (i, p) in d["input"]["grid"].as_array().unwrap().iter().enumerate() {
        let p = f64s(p);
        assert_eq!(lv::local_deck(p[0], p[1]), d["output"]["localDeck"][i].as_f64().unwrap(), "localDeck({p:?})");
    }
    // the animation
    let a = gold.case("anim");
    for (k, (s, want)) in
        a["input"]["steps"].as_array().unwrap().iter().zip(a["output"]["steps"].as_array().unwrap()).enumerate()
    {
        let s = s.as_array().unwrap();
        match s[0].as_str().unwrap() {
            "tick" => l.tick(s[1].as_f64().unwrap()),
            "fire" => {
                let i = s[1].as_u64().unwrap() as usize;
                l.turrets[i].fire(&mut l.model.graph);
            }
            _ => {
                let i = s[1].as_u64().unwrap() as usize;
                l.guns[i].fire_beam(&mut l.model.graph, s[2].as_f64().unwrap());
            }
        }
        pose_check(&format!("leviathan step {k}"), &mut l.model, want, &mut c);
        for (i, t) in l.turrets.iter().enumerate() {
            c.num("heat", t.heat, want["heat"][i].as_f64().unwrap(), Tol::DEFAULT);
            let m = l.model.material(&t.bore_mat).unwrap();
            let wb = f64s(&want["bore"][i]);
            for (q, v) in [m.opacity, m.color.r, m.color.g, m.color.b].iter().enumerate() {
                c.num("bore", *v, wb[q], Tol::DEFAULT);
            }
        }
        for (i, g) in l.guns.iter().enumerate() {
            c.num("beamT", g.beam_t, want["beamT"][i].as_f64().unwrap(), Tol::DEFAULT);
        }
    }
    println!("leviathan mounts, deck, animation: {}", c.share());
}

#[test]
fn the_container_ship_is_built_as_in_the_js() {
    let gold = Golden::load("models/naval-containership.json");
    let mut s = cs::build_container_ship();
    let list = build_check("containership", &mut s.model, &gold);
    let out = &gold.case("build")["output"];
    let at = |o| list.iter().position(|&q| q == o).map(|i| i as i64).unwrap_or(-1);
    assert_eq!(at(s.hull), out["handles"]["hull"].as_i64().unwrap());
    assert_eq!(at(s.guns[0].node), out["handles"]["guns"][0].as_i64().unwrap());
    assert_eq!(s.guns[0].beam.map(at).unwrap_or(-1), out["handles"]["beams"][0].as_i64().unwrap());
    let mut c = Count::default();
    let wc = &out["containers"];
    assert_eq!(at(s.containers), wc["at"].as_i64().unwrap());
    let mats = &s.model.instances.iter().find(|(o, _)| *o == s.containers).unwrap().1;
    let cols = &s.model.instance_colors.iter().find(|(o, _)| *o == s.containers).unwrap().1;
    assert_eq!(mats.len() as u64, wc["count"].as_u64().unwrap());
    let wm = f64s(&wc["m"]);
    let wcol = f64s(&wc["c"]);
    for (j, mm) in mats.iter().enumerate() {
        for q in 0..16 {
            c.num("instance matrix", mm.elements[q] as f32 as f64, wm[j * 16 + q], Tol::EXACT);
        }
        for (q, v) in [cols[j].r, cols[j].g, cols[j].b].iter().enumerate() {
            c.num("instance colour", *v as f32 as f64, wcol[j * 3 + q], Tol::EXACT);
        }
    }
    let wmt = &out["mounts"][0];
    for (q, v) in [s.mount_pos.x, s.mount_pos.y, s.mount_pos.z].iter().enumerate() {
        c.num("mount", *v, wmt["pos"][q].as_f64().unwrap(), Tol::EXACT);
    }
    let d = gold.case("deck");
    for (i, z) in f64s(&d["input"]["zs"]).iter().enumerate() {
        c.num("deckHalf", cs::deck_half(*z), d["output"]["half"][i].as_f64().unwrap(), Tol::EXACT);
        c.num("waterHalf", cs::water_half(*z), d["output"]["water"][i].as_f64().unwrap(), Tol::EXACT);
    }
    for (i, p) in d["input"]["grid"].as_array().unwrap().iter().enumerate() {
        let p = f64s(p);
        assert_eq!(cs::local_deck(p[0], p[1]), d["output"]["localDeck"][i].as_f64().unwrap(), "localDeck({p:?})");
    }
    let a = gold.case("anim");
    for (k, (st, want)) in
        a["input"]["steps"].as_array().unwrap().iter().zip(a["output"]["steps"].as_array().unwrap()).enumerate()
    {
        let st = st.as_array().unwrap();
        if st[0].as_str().unwrap() == "tick" {
            s.tick(st[1].as_f64().unwrap());
        } else {
            s.guns[0].fire_beam(&mut s.model.graph, st[2].as_f64().unwrap());
        }
        pose_check(&format!("containership step {k}"), &mut s.model, want, &mut c);
        c.num("beamT", s.guns[0].beam_t, want["beamT"][0].as_f64().unwrap(), Tol::DEFAULT);
    }
    println!("containership instances, deck, animation: {}", c.share());
}
