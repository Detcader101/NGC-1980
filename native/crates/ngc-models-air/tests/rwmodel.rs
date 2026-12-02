//! rwmodel.js (the RUNAWAY SHRIKE, REAPER and SHAHED) against tools/golden/models/rwmodel.mjs: per model the tree,
//! every mesh's geometry and material, and the animation.

mod common;

use common::{
    Count, Pairing, TexMap, check_anim_materials, check_geometries, check_paired_materials, check_tree, totals,
};
use ngc_geo::Model;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::meshkit::CanvasTex;
use ngc_models_air::rwmodel::{
    MQ9_FUS, REAPER_GEAR, RwLook, SHRIKE_GEAR, build_reaper_model, build_shahed_model, build_shrike_model,
};

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/rwmodel.json"))
}

fn look(a: &Value) -> RwLook {
    let s = a.get("surf").cloned().unwrap_or(Value::Null);
    let f = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_f64());
    RwLook {
        stab: f(&s, "stab").unwrap_or(0.0),
        ail: f(&s, "ail").unwrap_or(0.0),
        rud: f(&s, "rud").unwrap_or(0.0),
        flap: f(&s, "flap").unwrap_or(0.0),
        eng_n: a.get("eng").map(|e| e[0]["n"].as_f64().unwrap()),
        gear: f(a, "gear"),
        prop: f(a, "prop"),
    }
}

fn check_build(key: &str, model: &mut Model, canvases: &[CanvasTex]) -> Pairing {
    let g = golden();
    let b = &g.case(&format!("{key}-build"))["output"];
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree(key, model, ow, true, &[], &mut pairing, &mut c);
    let t = check_geometries(&objs, model, ow, b["geometries"].as_array().unwrap());
    let mut tex = TexMap::default();
    let mw = &g.case(&format!("{key}-materials"))["output"];
    let (np, mc) = check_paired_materials(model, &pairing, &mw["materials"], &mut tex);
    for ti in mw["textures"].as_array().unwrap() {
        let id = ti["id"].as_str().unwrap();
        let rs = canvases.iter().find(|cv| tex.js_of(&cv.key).as_deref() == Some(id)).expect("texture paired");
        assert_eq!((rs.width as f64, rs.height as f64), (ti["w"].as_f64().unwrap(), ti["h"].as_f64().unwrap()));
    }
    println!(
        "{key}: {} objects, matrices {}; {}; materials {np} paired, {}",
        ow.len(),
        c.share(),
        t.summary("geometry"),
        mc.share()
    );
    println!("{key} totals: {}", totals(model, &[]));
    pairing
}

#[test]
fn runaway_models_against_the_js() {
    let g = golden();
    let gw = &g.case("gear")["output"];
    assert_eq!(
        SHRIKE_GEAR.iter().flatten().copied().collect::<Vec<_>>(),
        gw["shrike"].as_array().unwrap().iter().flat_map(f64s).collect::<Vec<_>>()
    );
    assert_eq!(
        REAPER_GEAR.iter().flatten().copied().collect::<Vec<_>>(),
        gw["reaper"].as_array().unwrap().iter().flat_map(f64s).collect::<Vec<_>>()
    );
    assert_eq!(
        MQ9_FUS.iter().flatten().copied().collect::<Vec<_>>(),
        gw["mq9"].as_array().unwrap().iter().flat_map(f64s).collect::<Vec<_>>()
    );
    let mut k = Count::default();
    let mut mc = Count::default();
    // SHRIKE
    let mut sh = build_shrike_model();
    let canv = sh.canvases.clone();
    let mut p = check_build("shrike", &mut sh.model, &canv);
    for (x, y) in sh
        .tips
        .iter()
        .flat_map(|t| t.to_array())
        .zip(g.case("shrike-build")["output"]["tips"].as_array().unwrap().iter().flat_map(f64s))
    {
        k.num("tips", x, y, Tol::EXACT);
    }
    let mut i = 0;
    while let Some(cs) = g.cases().find(|c| c["name"].as_str() == Some(&format!("shrike-anim-{i}"))) {
        let inp = &cs["input"];
        sh.animate(&look(&inp["A"]), inp["dt"].as_f64().unwrap(), inp["time"].as_f64().unwrap());
        check_tree(
            "shrike-anim",
            &mut sh.model,
            cs["output"]["objects"].as_array().unwrap(),
            false,
            &[],
            &mut p,
            &mut k,
        );
        check_anim_materials("shrike-anim", &sh.model, &p, cs["output"]["materials"].as_array().unwrap(), &mut mc);
        i += 1;
    }
    // REAPER
    let mut re = build_reaper_model();
    let canv = re.canvases.clone();
    let mut p = check_build("reaper", &mut re.model, &canv);
    let mut i = 0;
    while let Some(cs) = g.cases().find(|c| c["name"].as_str() == Some(&format!("reaper-anim-{i}"))) {
        let inp = &cs["input"];
        re.animate(&look(&inp["A"]), inp["dt"].as_f64().unwrap(), inp["time"].as_f64().unwrap());
        check_tree(
            "reaper-anim",
            &mut re.model,
            cs["output"]["objects"].as_array().unwrap(),
            false,
            &[],
            &mut p,
            &mut k,
        );
        check_anim_materials("reaper-anim", &re.model, &p, cs["output"]["materials"].as_array().unwrap(), &mut mc);
        i += 1;
    }
    // SHAHED
    let mut sd = build_shahed_model();
    let canv = sd.canvases.clone();
    let mut p = check_build("shahed", &mut sd.model, &canv);
    let mut i = 0;
    while let Some(cs) = g.cases().find(|c| c["name"].as_str() == Some(&format!("shahed-anim-{i}"))) {
        let inp = &cs["input"];
        let thr = inp["A"].get("ctl").map(|c| c["thr"].as_f64().unwrap());
        sd.animate(thr, inp["dt"].as_f64().unwrap());
        check_tree(
            "shahed-anim",
            &mut sd.model,
            cs["output"]["objects"].as_array().unwrap(),
            false,
            &[],
            &mut p,
            &mut k,
        );
        check_anim_materials("shahed-anim", &sd.model, &p, cs["output"]["materials"].as_array().unwrap(), &mut mc);
        i += 1;
    }
    println!("animation (all three): objects {}; materials {}", k.share(), mc.share());
}
