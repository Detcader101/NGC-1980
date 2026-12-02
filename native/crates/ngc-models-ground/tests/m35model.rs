//! m35model.js against tools/golden/models/ground-m35model.mjs: the build (tree, every geometry incl. the shared M2HB,
//! the handles, M35_DIMS), the variants and the animation in sequence (one state placed in the world: the propeller
//! shafts' lookAt defect), charModel on and off, every material.

mod common;

use common::{Count, check_build_case, check_materials_case, check_state, look_of, totals};
use ngc_golden::{Golden, f64s};
use ngc_models_ground::m35model::{build_m35_mesh, m35_dims};
use ngc_models_ground::modelkit::reset_caches;

#[test]
fn m35_against_the_js() {
    reset_caches();
    let g = Golden::load("models/ground-m35model.json");
    let mut api = build_m35_mesh(|_| {});
    let b = &g.case("build")["output"];
    let d = m35_dims();
    let dw = &b["dims"];
    for (k, v) in [
        ("ZF", d.zf),
        ("Z1", d.z1),
        ("Z2", d.z2),
        ("XT", d.xt),
        ("R", d.r),
        ("FRONT", d.front),
        ("REAR", d.rear),
        ("BED0", d.bed0),
        ("BEDY", d.bedy),
        ("CAB0", d.cab0),
        ("CAB1", d.cab1),
        ("FRAMEY", d.framey),
        ("HOODY", d.hoody),
        ("HOODF", d.hoodf),
        ("FENDY", d.fendy),
        ("COWLY", d.cowly),
        ("RAD", d.rad),
    ] {
        assert_eq!(v, dw[k].as_f64().unwrap(), "M35_DIMS.{k}");
    }
    let h = &b["handles"];
    let ix = |k: &str| h[k].as_u64().unwrap();
    let mut hs = vec![
        (ix("screen"), api.screen),
        (ix("cabTop"), api.cab_top),
        (ix("bows"), api.bows),
        (ix("cover"), api.cover),
        (ix("seats"), api.seats),
        (ix("ring"), api.ring),
        (ix("m2"), api.m2),
        (ix("spare"), api.spare),
    ];
    for (j, o) in f64s(&h["shell"]).iter().zip(&api.shell) {
        hs.push((*j as u64, *o));
    }
    for (w, ww) in api.wheels.iter().zip(h["wheels"].as_array().unwrap()) {
        for (k, o) in [("corner", w.corner), ("steer", w.steer_g), ("wm", w.wm)] {
            hs.push((ww[k].as_u64().unwrap(), o));
        }
        for (j, o) in f64s(&ww["tyres"]).iter().zip(&w.tyres) {
            hs.push((*j as u64, *o));
        }
        assert_eq!(w.side, ww["side"].as_f64().unwrap());
    }
    let (mut pairing, _) = check_build_case("m35 build", &mut api.model, b, &hs);
    println!("m35 totals: {}", totals(&api.model, &[]));
    let mut c = Count::default();
    for k in 0.. {
        let Some(case) = g.cases().find(|x| x["name"] == format!("anim-{k}")) else { break };
        let s = &case["input"];
        if let Some(v) = s.get("variant") {
            api.set_variant(|o| {
                for (key, val) in v.as_object().unwrap() {
                    match key.as_str() {
                        "cover" => o.cover = val.as_str().unwrap().into(),
                        "seats" => o.seats = val.as_str().unwrap().into(),
                        "screen" => o.screen = Some(val.as_str().unwrap().into()),
                        "ring" => o.ring = val.as_bool().unwrap(),
                        _ => panic!("variant {key}"),
                    }
                }
            });
        }
        if let Some(p) = s.get("place") {
            let p = f64s(p);
            let root = api.model.root;
            api.model.graph[root].position = ngc_core::three::Vector3::new(p[0], p[1], p[2]);
            let mut e = api.model.graph[root].rotation();
            e.y = p[3];
            api.model.graph[root].set_rotation(e);
        }
        if let Some(l) = s.get("look") {
            api.animate(&look_of(l));
        }
        if let Some(on) = s.get("char").and_then(|v| v.as_bool()) {
            api.char_model(on);
        }
        check_state(&format!("m35 anim-{k}"), &mut api.model, &case["output"], &mut pairing, &mut c);
    }
    println!("m35 animation: {}", c.share());
    let canv: Vec<(String, u32, u32)> = api.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
    check_materials_case("m35", &api.model, &pairing, &g.case("materials")["output"], &canv);
}
