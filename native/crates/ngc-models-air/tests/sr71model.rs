//! buildSR71Model (game/js/units/air/sr71model.js, the SR-71A) against tools/golden/models/sr71model.mjs: the tree,
//! every mesh's geometry and material, the handles, the LOD registry, sr71geo.js's helpers, and the animation.

mod common;

use common::{
    Count, Pairing, TexMap, check_anim_materials, check_geometries, check_lods, check_paired_materials, check_tree,
    totals,
};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::sr71geo::{Sr71Geo, fin_plan, fin_pt, h_lo, h_up, nac_r, nac_y};
use ngc_models_air::sr71model::{Sr71Look, Sr71M, build_sr71_model};

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/sr71model.json"))
}

#[test]
fn sr71_build_against_the_js() {
    let g = golden();
    let b = &g.case("build")["output"];
    let t0 = std::time::Instant::now();
    let mut s = build_sr71_model("17964");
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let mut pairing = Pairing::default();
    let mut k = Count::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree("build", &mut s.model, ow, true, &[], &mut pairing, &mut k);
    println!("build: {} objects, {ms:.0} ms; world matrices {}", ow.len(), k.share());
    let t = check_geometries(&objs, &s.model, ow, b["geometries"].as_array().unwrap());
    println!("{}", t.summary("geometry"));
    let mut tex = TexMap::default();
    let (np, mc) = check_paired_materials(&s.model, &pairing, &g.case("materials")["output"]["materials"], &mut tex);
    println!("materials: {np} paired, {}", mc.share());
    for ti in g.case("materials")["output"]["textures"].as_array().unwrap() {
        let id = ti["id"].as_str().unwrap();
        let rs = s.canvases.iter().find(|cv| tex.js_of(&cv.key).as_deref() == Some(id)).expect("texture paired");
        assert_eq!(
            (rs.width as f64, rs.height as f64),
            (ti["w"].as_f64().unwrap(), ti["h"].as_f64().unwrap()),
            "{}",
            rs.key
        );
    }
    let lc = check_lods(&objs, &s.lods, b["lods"].as_array().unwrap(), &[]);
    println!("LOD registry: {} entries, {}", s.lods.len(), lc.share());
    let h = &b["handles"];
    let mut hc = Count::default();
    for ((o, ax), w) in s.fins.iter().zip(h["fins"].as_array().unwrap()) {
        assert_eq!(s.model.graph[*o].name, w[0].as_str().unwrap());
        for (x, y) in ax.to_array().iter().zip(f64s(&w[1])) {
            hc.num("axis", *x, y, Tol::DEFAULT);
        }
    }
    for (l, w) in s.legs.iter().zip(h["legs"].as_array().unwrap()) {
        assert_eq!(s.model.graph[l.pv].name, w[0].as_str().unwrap());
        hc.num("len", l.len, w[1].as_f64().unwrap(), Tol::EXACT);
    }
    let sm = &b["SR71M"];
    for (got, k2) in [
        (Sr71M::eye().to_vec(), "EYE"),
        (Sr71M::eye_rso().to_vec(), "EYE_RSO"),
        (Sr71M::nose_gear().to_vec(), "NOSE_GEAR"),
        (Sr71M::main_gear().to_vec(), "MAIN_GEAR"),
        (Sr71M::nac().to_vec(), "NAC"),
        (Sr71M::chute().to_vec(), "CHUTE"),
    ] {
        for (x, y) in got.iter().zip(f64s(&sm[k2])) {
            hc.num(k2, *x, y, Tol::EXACT);
        }
    }
    hc.num("EXIT_Z", Sr71M::exit_z(), sm["EXIT_Z"].as_f64().unwrap(), Tol::EXACT);
    hc.num("SPIKE_TIP_Z", Sr71M::spike_tip_z(), sm["SPIKE_TIP_Z"].as_f64().unwrap(), Tol::EXACT);
    hc.num("L", Sr71M::L, sm["L"].as_f64().unwrap(), Tol::EXACT);
    println!("handles, SR71M: {}", hc.share());
    println!("totals: {}", totals(&s.model, &s.levels));
}

#[test]
fn sr71geo_helpers_against_the_js() {
    let c = golden().case("geo");
    let (i, o) = (&c["input"], &c["output"]);
    let sg = Sr71Geo::new();
    let mut k = Count::default();
    for (xx, w) in f64s(&i["Xs"]).iter().zip(o["sec"].as_array().unwrap()) {
        let s = sg.section(*xx);
        let mut got = vec![s.w, s.yc, s.yb, s.rb, s.h_t, s.h_b, s.t, s.b, s.up_p, s.up_h, s.lo_p, s.lo_h, s.can];
        got.extend([-1.0, -0.6, -0.2, 0.0, 0.3, 0.9].map(|f| h_up(&s, f * s.w)));
        got.extend([-1.0, -0.5, 0.0, 0.5].map(|f| h_lo(&s, f * s.w)));
        for (a, b) in got.iter().zip(f64s(w)) {
            k.num(&format!("section({xx})"), *a, b, Tol::DEFAULT);
        }
    }
    assert_eq!(Sr71Geo::body_x(), f64s(&o["bodyX"]));
    k.num("WING_TIP", sg.wing_tip, o["wingTip"].as_f64().unwrap(), Tol::EXACT);
    for (x, w) in f64s(&i["xs"]).iter().zip(o["wing"].as_array().unwrap()) {
        let mut got = vec![sg.wing_le(*x), sg.wing_te(*x), sg.wing_y(*x)];
        got.extend(sg.wing_pt(*x, 0.3, true));
        got.extend(sg.wing_pt(*x, 0.9, false));
        for (a, b) in got.iter().zip(f64s(w)) {
            k.num("wing", *a, b, Tol::DEFAULT);
        }
    }
    for (e, w) in [0.0, 0.25, 0.5, 0.75, 1.0].iter().zip(o["fin"].as_array().unwrap()) {
        for (a, b) in fin_pt(-1.0, 0.4, *e, 0.02).iter().zip(f64s(w)) {
            k.num("finPt", *a, b, Tol::DEFAULT);
        }
    }
    let fp = fin_plan();
    k.num("FIN.span", fp.span, o["FIN"]["span"].as_f64().unwrap(), Tol::DEFAULT);
    k.num("FIN.pivotX", fp.pivot_x, o["FIN"]["pivotX"].as_f64().unwrap(), Tol::DEFAULT);
    for (xx, w) in f64s(&i["Xs"]).iter().zip(o["nac"].as_array().unwrap()) {
        let w = f64s(w);
        k.num("nacR", nac_r(xx.clamp(18.3, 29.85)), w[0], Tol::EXACT);
        k.num("nacY", nac_y(*xx), w[1], Tol::EXACT);
    }
    println!("sr71geo helpers: {}", k.share());
}

fn look(a: &Value) -> Sr71Look {
    let f = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_f64());
    let sf = a.get("surf").cloned().unwrap_or(Value::Null);
    let pair = |k: &str| a.get(k).map(|v| f64s(v).try_into().unwrap()).unwrap_or([0.0, 0.0]);
    Sr71Look {
        elev_l: f(&sf, "elevL").unwrap_or(0.0),
        elev_r: f(&sf, "elevR").unwrap_or(0.0),
        rud: f(&sf, "rud").unwrap_or(0.0),
        spike: pair("spike"),
        gear: f(a, "gear").unwrap_or(1.0),
        on_ground: a.get("onGround").and_then(|v| v.as_bool()).unwrap_or(false),
        strut: a.get("strut").map(|v| f64s(v).try_into().unwrap()).unwrap_or([0.0; 3]),
        steer: f(a, "steer").unwrap_or(0.0),
        wheel_rot: f(a, "wheelRot").unwrap_or(0.0),
        canopy: f(a, "canopy").unwrap_or(0.0),
        chute: a.get("chute").and_then(|v| v.as_str()).unwrap_or("stowed").to_string(),
        eng: a.get("eng").map(|e| {
            let v: Vec<(f64, f64)> =
                e.as_array().unwrap().iter().map(|x| (f(x, "n").unwrap_or(0.0), f(x, "ab").unwrap_or(0.0))).collect();
            v.try_into().unwrap()
        }),
        sigma: f(a, "sigma").unwrap_or(1.0),
        lights: a.get("lights").and_then(|v| v.as_bool()) != Some(false),
    }
}

#[test]
fn sr71_animation_against_the_js() {
    let g = golden();
    let mut s = build_sr71_model("17964");
    let mut pairing = Pairing::default();
    let mut k = Count::default();
    check_tree(
        "build",
        &mut s.model,
        g.case("build")["output"]["objects"].as_array().unwrap(),
        true,
        &[],
        &mut pairing,
        &mut k,
    );
    let mut k = Count::default();
    let mut mc = Count::default();
    let mut i = 0;
    while let Some(case) = g.cases().find(|cs| cs["name"].as_str() == Some(&format!("anim-{i}"))) {
        let inp = &case["input"];
        s.animate(
            &look(&inp["A"]),
            inp["dt"].as_f64().unwrap(),
            inp["time"].as_f64().unwrap(),
            inp["inside"].as_bool().unwrap(),
        );
        let out = &case["output"];
        check_tree(
            &format!("anim-{i}"),
            &mut s.model,
            out["objects"].as_array().unwrap(),
            false,
            &[],
            &mut pairing,
            &mut k,
        );
        check_anim_materials(&format!("anim-{i}"), &s.model, &pairing, out["materials"].as_array().unwrap(), &mut mc);
        i += 1;
    }
    assert!(i >= 6);
    println!("animation: {i} states; objects {}; materials {}", k.share(), mc.share());
}
