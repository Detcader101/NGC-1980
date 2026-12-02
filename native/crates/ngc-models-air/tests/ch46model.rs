//! ch46model.js (the CH-46E Sea Knight) against tools/golden/models/air-ch46model.mjs: the tree, every mesh's geometry
//! and material, the LOD registry, the handles, then the animation in sequence (objects, mesh materials, material
//! colours / opacities, the rotors' phase) and the material table after it.

mod common;

use common::{
    Count, Pairing, TexMap, check_anim_materials, check_geometries, check_lods, check_paired_materials, check_tree,
    totals,
};
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::ch46model::{Ch46Look, Ch46Opts, build_ch46_mesh, ch46m};

fn tilt(v: &Value) -> Option<(f64, f64)> {
    v.as_object().map(|_| (v.get("tx").and_then(Value::as_f64).unwrap_or(0.0), v["ty"].as_f64().unwrap_or(0.0)))
}

fn look(s: &Value) -> Ch46Look {
    let f = |k: &str| s.get(k).and_then(Value::as_f64);
    let b = |k: &str| s.get(k).and_then(Value::as_bool).unwrap_or(false);
    Ch46Look {
        nr: f("nr"),
        cone: f("cone"),
        coll: f("coll"),
        f: s.get("F").and_then(tilt),
        a: s.get("A").and_then(tilt),
        ramp: f("ramp"),
        run: b("run"),
        light: b("light"),
        n1: f("n1"),
        gun_aim: s.get("gunAim").map(|v| {
            let a = f64s(v);
            Vector3::new(a[0], a[1], a[2])
        }),
        gun_firing: b("gunFiring"),
    }
}

#[test]
fn ch46_against_the_js() {
    let g = Golden::load("models/air-ch46model.json");
    let b = &g.case("build")["output"];
    let seed = g.case("build")["input"]["seed"].as_u64().unwrap() as u32;
    let mut rng = Mulberry32::new(seed);
    let mut draws = 0;
    let mut c = build_ch46_mesh(&Ch46Opts::default(), &mut || {
        draws += 1;
        rng.next_f64()
    });
    assert_eq!(draws as u64, b["random"].as_u64().unwrap(), "Math.random draws");
    let mut k = Count::default();
    for (x, y) in c.rotors.iter().map(|r| r.psi).zip(f64s(&b["psi"])) {
        k.num("psi", x, y, Tol::EXACT);
    }
    let cm = &b["CH46M"];
    for (name, x) in [
        ("GROUND", ch46m::GROUND),
        ("R", ch46m::R),
        ("OMEGA", ch46m::OMEGA),
        ("TILT", ch46m::TILT),
        ("TILT_F", ch46m::TILT_F),
        ("TILT_A", ch46m::TILT_A),
        ("NOSE_WHEEL", ch46m::NOSE_WHEEL),
        ("RAMP_LEN", ch46m::RAMP_LEN),
        ("RAMP_UP", ch46m::RAMP_UP),
        ("RAMP_DOWN", ch46m::RAMP_DOWN),
    ] {
        k.num(name, x, cm[name].as_f64().unwrap(), Tol::EXACT);
    }
    for (x, y) in c.ramp_end.to_array().iter().zip(f64s(&b["RAMP_END"])) {
        k.num("RAMP_END", *x, y, Tol::EXACT);
    }
    for (p, w) in c.gun_pos.iter().zip(b["GUNS"].as_array().unwrap()) {
        for (x, y) in p.to_array().iter().zip(f64s(w)) {
            k.num("GUNS", *x, y, Tol::EXACT);
        }
    }
    let mut pairing = Pairing::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree("ch46", &mut c.model, ow, true, &[], &mut pairing, &mut k);
    let t = check_geometries(&objs, &c.model, ow, b["geometries"].as_array().unwrap());
    let lc = check_lods(&objs, &c.lods, b["lods"].as_array().unwrap(), &[]);
    println!(
        "ch46: {} objects, matrices {}; {}; LODs {} ({})",
        ow.len(),
        k.share(),
        t.summary("geometry"),
        c.lods.len(),
        lc.share()
    );
    println!("ch46 totals: {}", totals(&c.model, &[c.near, c.far]));
    let mut mc = Count::default();
    let mut kk = Count::default();
    let mut i = 0;
    while let Some(cs) = g.cases().find(|x| x["name"].as_str() == Some(&format!("anim-{i}"))) {
        let inp = &cs["input"];
        c.animate(&look(&inp["S"]), inp["dt"].as_f64().unwrap(), inp["time"].as_f64().unwrap());
        let out = &cs["output"];
        check_tree("ch46-anim", &mut c.model, out["objects"].as_array().unwrap(), false, &[], &mut pairing, &mut kk);
        check_anim_materials("ch46-anim", &c.model, &pairing, out["materials"].as_array().unwrap(), &mut mc);
        for (x, y) in c.rotors.iter().map(|r| r.psi).zip(f64s(&out["psi"])) {
            kk.num("psi", x, y, Tol::DEFAULT);
        }
        i += 1;
    }
    assert!(i > 0);
    let mut tex = TexMap::default();
    let mw = &g.case("materials")["output"];
    let (np, mcount) = check_paired_materials(&c.model, &pairing, &mw["materials"], &mut tex);
    for ti in mw["textures"].as_array().unwrap() {
        let id = ti["id"].as_str().unwrap();
        let rs = c.canvases.iter().find(|cv| tex.js_of(&cv.key).as_deref() == Some(id)).expect("texture paired");
        assert_eq!((rs.width as f64, rs.height as f64), (ti["w"].as_f64().unwrap(), ti["h"].as_f64().unwrap()));
    }
    println!(
        "ch46 animation ({i} states): objects {}; materials {}; table: {np} paired, {}",
        kk.share(),
        mc.share(),
        mcount.share()
    );
}
