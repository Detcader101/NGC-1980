//! The landing craft against the JS (native/golden/models/naval-landingcraft.json, exporter
//! tools/golden/models/naval-landingcraft.mjs): the LCM-8 (armor/lcm8.js with wheeled/lcm8model.js's adapter) and the
//! LCAC (groundwar/lcacmodel.js on runaway/rwkit.js): trees, geometry, materials, animation, the LCM-8's deck.

mod common;

use common::{Count, TexMap, Walk, check_walk};
use ngc_core::three::ObjId;
use ngc_geo::Model;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_naval::lcac::{LcacLook, build_lcac};
use ngc_models_naval::lcm8::{LcmLook, build_lcm8, lcm_deck};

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

fn walk(label: &str, md: &mut Model, objects: &Value, mats: &Value, w: &mut Walk) -> Vec<ObjId> {
    check_walk(label, md, objects, mats, &mut TexMap::default(), w)
}

#[test]
fn the_lcm8_is_built_as_in_the_js() {
    let gold = Golden::load("models/naval-landingcraft.json");
    let mats = &gold.case("materials")["output"]["materials"];
    let mut w = Walk::default();
    for (name, num) in [("lcm8/default", None), ("lcm8/8-12", Some("8-12"))] {
        let out = &gold.case(name)["output"];
        let mut l = build_lcm8(num);
        let list = walk(name, &mut l.model, &out["objects"], mats, &mut w);
        let at = |o| list.iter().position(|&q| q == o).unwrap() as i64;
        let h = &out["handles"];
        assert_eq!(at(l.ramp), h["ramp"].as_i64().unwrap());
        assert_eq!(at(l.flag), h["flag"].as_i64().unwrap());
        assert_eq!(at(l.coxswain), h["coxswain"].as_i64().unwrap());
        assert_eq!(at(l.kedge), h["kedge"].as_i64().unwrap());
        assert_eq!(
            [at(l.hands[0]), at(l.hands[1])],
            [h["hands"][0].as_i64().unwrap(), h["hands"][1].as_i64().unwrap()]
        );
        if num.is_none() {
            println!("LCM-8 totals: {}", common::totals(&l.model));
        }
    }
    println!("{}", w.summary("lcm8"));
    for d in w.diffs.iter().take(30) {
        println!("  DIFF {d}");
    }
    assert!(w.diffs.is_empty());
    // the animation and the adapter
    let a = gold.case("lcm8/anim");
    let mut l = build_lcm8(None);
    let mut c = Count::default();
    for (k, (s, want)) in
        a["input"]["steps"].as_array().unwrap().iter().zip(a["output"]["steps"].as_array().unwrap()).enumerate()
    {
        let s = s.as_array().unwrap();
        if s[0].as_str().unwrap() == "animate" {
            let o = &s[1];
            l.animate(&LcmLook { ramp: o["ramp"].as_f64(), anchor_out: o["anchorOut"].as_bool().unwrap_or(false) });
        } else {
            l.set_ramp_rotation(s[1].as_f64().unwrap());
        }
        pose_check(&format!("lcm8 step {k}"), &mut l.model, want, &mut c);
        c.num("rx", l.ramp_rotation(), want["rx"].as_f64().unwrap(), Tol::DEFAULT);
    }
    // the deck
    let d = gold.case("lcm8/deck");
    let grid: Vec<Vec<f64>> = d["input"]["grid"].as_array().unwrap().iter().map(f64s).collect();
    for (r, ramp) in f64s(&d["input"]["ramps"]).iter().enumerate() {
        for (i, p) in grid.iter().enumerate() {
            c.num("lcmDeck", lcm_deck(p[0], p[1], *ramp), d["output"]["deck"][r][i].as_f64().unwrap(), Tol::DEFAULT);
        }
    }
    println!("lcm8 animation and deck: {}", c.share());
}

#[test]
fn the_lcac_is_built_as_in_the_js() {
    let gold = Golden::load("models/naval-landingcraft.json");
    let mats = &gold.case("materials")["output"]["materials"];
    let mut w = Walk::default();
    for (name, tag) in [("lcac/tagged", Some("ᚱ⟟⋔ 04")), ("lcac/plain", None)] {
        let out = &gold.case(name)["output"];
        let mut l = build_lcac(tag);
        let list = walk(name, &mut l.model, &out["objects"], mats, &mut w);
        let at = |o| list.iter().position(|&q| q == o).unwrap() as i64;
        let h = &out["handles"];
        assert_eq!(at(l.ramp), h["ramp"].as_i64().unwrap());
        assert_eq!(at(l.shadow), h["shadow"].as_i64().unwrap());
        assert_eq!(
            [at(l.props[0]), at(l.props[1])],
            [h["props"][0].as_i64().unwrap(), h["props"][1].as_i64().unwrap()]
        );
        if tag.is_some() {
            println!("LCAC totals: {}", common::totals(&l.model));
        }
    }
    println!("{}", w.summary("lcac"));
    for d in w.diffs.iter().take(30) {
        println!("  DIFF {d}");
    }
    assert!(w.diffs.is_empty());
    let a = gold.case("lcac/anim");
    let mut l = build_lcac(None);
    let mut c = Count::default();
    for (k, (s, want)) in
        a["input"]["steps"].as_array().unwrap().iter().zip(a["output"]["steps"].as_array().unwrap()).enumerate()
    {
        let o = &s[0];
        let look = LcacLook {
            ramp: o["ramp"].as_f64().unwrap(),
            prop: o["prop"].as_f64().unwrap(),
            lift: o["lift"].as_f64().unwrap(),
        };
        l.animate(&look, s[1].as_f64().unwrap());
        pose_check(&format!("lcac step {k}"), &mut l.model, want, &mut c);
    }
    println!("lcac animation: {}", c.share());
}
