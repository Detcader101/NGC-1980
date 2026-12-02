//! waspmodel.js (the RUNAWAY's RW-3 WASP) against tools/golden/models/air-waspmodel.mjs: the tree, every mesh's
//! geometry and material, then the animation in sequence (the saccades draw Math.random: the same generator here).

mod common;

use common::{
    Count, Pairing, TexMap, check_anim_materials, check_geometries, check_paired_materials, check_tree, totals,
};
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::waspmodel::{MUZZLE, WaspLook, build_wasp_mesh, waspm};

fn look(s: &Value) -> WaspLook {
    let f = |k: &str| s.get(k).and_then(Value::as_f64);
    WaspLook {
        fan: f("fan"),
        pitch: f("pitch"),
        roll: f("roll"),
        aim: s.get("aim").map(|v| {
            let a = f64s(v);
            Vector3::new(a[0], a[1], a[2])
        }),
        firing: s.get("firing").and_then(Value::as_bool).unwrap_or(false),
        gear: f("gear"),
        alert: f("alert"),
    }
}

#[test]
fn wasp_against_the_js() {
    let g = Golden::load("models/air-waspmodel.json");
    let b = &g.case("build")["output"];
    let mut rng = Mulberry32::new(g.case("build")["input"]["seed"].as_u64().unwrap() as u32);
    let mut draws = 0u64;
    let mut w = build_wasp_mesh(&mut || {
        draws += 1;
        rng.next_f64()
    });
    assert_eq!(draws, b["random"].as_u64().unwrap(), "Math.random draws in the build");
    let mut k = Count::default();
    for (x, y) in MUZZLE.iter().zip(f64s(&b["MUZZLE"])) {
        k.num("MUZZLE", *x, y, Tol::EXACT);
    }
    for (n, x) in [("FEET", waspm::FEET), ("R_IN", waspm::R_IN), ("R_OUT", waspm::R_OUT)] {
        k.num(n, x, b["WASPM"][n].as_f64().unwrap(), Tol::EXACT);
    }
    let mut pairing = Pairing::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree("wasp", &mut w.model, ow, true, &[], &mut pairing, &mut k);
    let t = check_geometries(&objs, &w.model, ow, b["geometries"].as_array().unwrap());
    println!("wasp: {} objects, matrices {}; {}", ow.len(), k.share(), t.summary("geometry"));
    println!("wasp totals: {}", totals(&w.model, &[]));
    let (mut kk, mut mc) = (Count::default(), Count::default());
    let mut i = 0;
    while let Some(cs) = g.cases().find(|x| x["name"].as_str() == Some(&format!("anim-{i}"))) {
        let inp = &cs["input"];
        w.animate(&look(&inp["S"]), inp["dt"].as_f64().unwrap(), inp["time"].as_f64().unwrap(), &mut || {
            draws += 1;
            rng.next_f64()
        });
        let out = &cs["output"];
        assert_eq!(draws, out["random"].as_u64().unwrap(), "anim-{i}: Math.random draws");
        check_tree("wasp-anim", &mut w.model, out["objects"].as_array().unwrap(), false, &[], &mut pairing, &mut kk);
        check_anim_materials("wasp-anim", &w.model, &pairing, out["materials"].as_array().unwrap(), &mut mc);
        i += 1;
    }
    assert!(i > 0);
    let mut tex = TexMap::default();
    let (np, mcount) =
        check_paired_materials(&w.model, &pairing, &g.case("materials")["output"]["materials"], &mut tex);
    println!(
        "wasp animation ({i} states): objects {}; materials {}; table: {np} paired, {}",
        kk.share(),
        mc.share(),
        mcount.share()
    );
}
