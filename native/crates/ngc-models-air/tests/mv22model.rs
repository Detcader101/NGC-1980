//! mv22model.js (the RUNAWAY's MV-22B) against tools/golden/models/air-mv22model.mjs: the tree, every mesh's geometry
//! and material, the handles, then the animation in sequence and the material table after it.

mod common;

use common::{
    Count, Pairing, TexMap, check_anim_materials, check_geometries, check_paired_materials, check_tree, totals,
};
use ngc_core::rng::Mulberry32;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::mv22model::{Mv22Look, build_mv22_mesh, mv22m};

fn tilt(v: &Value) -> Option<(f64, f64)> {
    v.as_object().map(|_| (v["tx"].as_f64().unwrap(), v["ty"].as_f64().unwrap()))
}

fn look(s: &Value) -> Mv22Look {
    let f = |k: &str| s.get(k).and_then(Value::as_f64);
    Mv22Look {
        nr: f("nr"),
        nac: f("nac"),
        fold: f("fold"),
        coll: f("coll"),
        t_r: s.get("tR").and_then(tilt),
        t_l: s.get("tL").and_then(tilt),
        th75: f("th75"),
        gear: f("gear"),
        ramp: f("ramp"),
        flap: f("flap"),
        el: f("el"),
        rud: f("rud"),
        ail: f("ail"),
        run: s.get("run").and_then(Value::as_bool),
    }
}

#[test]
fn mv22_against_the_js() {
    let g = Golden::load("models/air-mv22model.json");
    let b = &g.case("build")["output"];
    let mut rng = Mulberry32::new(g.case("build")["input"]["seed"].as_u64().unwrap() as u32);
    let mut draws = 0u64;
    let mut v = build_mv22_mesh(&mut || {
        draws += 1;
        rng.next_f64()
    });
    // the JS's draws: the proprotors' two, then 600 per glyph canvas drawn (three: the renderer's here)
    assert_eq!(draws + 3 * 600, b["random"].as_u64().unwrap(), "Math.random draws");
    let mut k = Count::default();
    for (x, y) in v.nacelles.iter().map(|n| n.psi).zip(f64s(&b["psi"])) {
        k.num("psi", x, y, Tol::EXACT);
    }
    let cm = &b["MV22M"];
    for (n, x) in [
        ("GROUND", mv22m::GROUND),
        ("R", mv22m::R),
        ("MAST", mv22m::MAST),
        ("OMEGA", mv22m::OMEGA),
        ("RAMP_LEN", mv22m::RAMP_LEN),
    ] {
        k.num(n, x, cm[n].as_f64().unwrap(), Tol::EXACT);
    }
    for (x, y) in v.ramp_end.to_array().iter().zip(f64s(&b["RAMP_END"])) {
        k.num("RAMP_END", *x, y, Tol::DEFAULT);
    }
    let mut pairing = Pairing::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree("mv22", &mut v.model, ow, true, &[], &mut pairing, &mut k);
    let t = check_geometries(&objs, &v.model, ow, b["geometries"].as_array().unwrap());
    println!("mv22: {} objects, matrices {}; {}", ow.len(), k.share(), t.summary("geometry"));
    println!("mv22 totals: {}", totals(&v.model, &[]));
    let (mut kk, mut mc) = (Count::default(), Count::default());
    let mut i = 0;
    while let Some(cs) = g.cases().find(|x| x["name"].as_str() == Some(&format!("anim-{i}"))) {
        let inp = &cs["input"];
        v.animate(&look(&inp["S"]), inp["dt"].as_f64().unwrap(), inp["time"].as_f64().unwrap());
        let out = &cs["output"];
        check_tree("mv22-anim", &mut v.model, out["objects"].as_array().unwrap(), false, &[], &mut pairing, &mut kk);
        check_anim_materials("mv22-anim", &v.model, &pairing, out["materials"].as_array().unwrap(), &mut mc);
        for (x, y) in v.nacelles.iter().map(|n| n.psi).zip(f64s(&out["psi"])) {
            kk.num("psi", x, y, Tol::DEFAULT);
        }
        i += 1;
    }
    assert!(i > 0);
    let mut tex = TexMap::default();
    let mw = &g.case("materials")["output"];
    let (np, mcount) = check_paired_materials(&v.model, &pairing, &mw["materials"], &mut tex);
    for ti in mw["textures"].as_array().unwrap() {
        let id = ti["id"].as_str().unwrap();
        let rs = v.canvases.iter().find(|cv| tex.js_of(&cv.key).as_deref() == Some(id)).expect("texture paired");
        assert_eq!((rs.width as f64, rs.height as f64), (ti["w"].as_f64().unwrap(), ti["h"].as_f64().unwrap()));
    }
    println!(
        "mv22 animation ({i} states): objects {}; materials {}; table: {np} paired, {}",
        kk.share(),
        mc.share(),
        mcount.share()
    );
}
