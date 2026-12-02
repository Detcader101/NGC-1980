//! buildC130Mesh (game/js/units/air/c130model.js, the KC-130R) against tools/golden/models/c130model.mjs: the tree,
//! every mesh's geometry and material, the handles, the LOD registry, the headset fits, wearAt, and the animation.

mod common;

use common::{
    Count, GeoTally, Pairing, TexMap, check_anim_materials, check_geometries, check_geometry_full, check_lods,
    check_paired_materials, check_tree, totals,
};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::c130model::{C130Look, CREW_HEADS, HeadFit, build_c130_mesh, headset_geometry, wear_at};

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/c130model.json"))
}

fn crew_rows(ow: &[Value]) -> Vec<usize> {
    ow.iter().enumerate().filter(|(_, w)| w.get("crew").is_some()).map(|(i, _)| i).collect()
}

#[test]
fn c130_build_against_the_js() {
    let g = golden();
    let b = &g.case("build")["output"];
    let t0 = std::time::Instant::now();
    let mut c = build_c130_mesh(&CREW_HEADS);
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let mut pairing = Pairing::default();
    let mut k = Count::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree("build", &mut c.model, ow, true, &c.crew.clone(), &mut pairing, &mut k);
    println!("build: {} objects, {ms:.0} ms; world matrices {}", ow.len(), k.share());
    let t = check_geometries(&objs, &c.model, ow, b["geometries"].as_array().unwrap());
    println!("{}", t.summary("geometry"));
    let mut tex = TexMap::default();
    let (np, mc) = check_paired_materials(&c.model, &pairing, &g.case("materials")["output"]["materials"], &mut tex);
    println!("materials: {np} paired, {}", mc.share());
    for ti in g.case("materials")["output"]["textures"].as_array().unwrap() {
        let id = ti["id"].as_str().unwrap();
        let rs = c.canvases.iter().find(|cv| tex.js_of(&cv.key).as_deref() == Some(id)).expect("texture paired");
        assert_eq!(
            (rs.width as f64, rs.height as f64),
            (ti["w"].as_f64().unwrap(), ti["h"].as_f64().unwrap()),
            "{}",
            rs.key
        );
    }
    let lc = check_lods(&objs, &c.lods, b["lods"].as_array().unwrap(), &crew_rows(ow));
    println!("LOD registry: {} entries, {}", c.lods.len(), lc.share());
    let h = &b["handles"];
    let n = |o| c.model.graph[o].name.clone();
    let mut hc = Count::default();
    for (p, w) in c.props.iter().zip(h["props"].as_array().unwrap()) {
        assert_eq!(n(p.p), w["P"].as_str().unwrap());
        assert_eq!(n(p.disc), w["disc"].as_str().unwrap());
        hc.num("psi", p.psi, w["psi"].as_f64().unwrap(), Tol::EXACT);
    }
    for (f, w) in
        c.flaps.iter().chain(&c.ails).zip(h["flaps"].as_array().unwrap().iter().chain(h["ails"].as_array().unwrap()))
    {
        assert_eq!(n(f.g), w["G"].as_str().unwrap());
        for (x, y) in f.axis.to_array().iter().zip(f64s(&w["axis"])) {
            hc.num("axis", *x, y, Tol::DEFAULT);
        }
    }
    for (m, w) in c.main_g.iter().zip(h["mainG"].as_array().unwrap()) {
        assert_eq!(n(m.0), w[0].as_str().unwrap());
        hc.num("y0", m.3, w[3].as_f64().unwrap(), Tol::EXACT);
    }
    assert_eq!(n(c.rudder), h["rudder"].as_str().unwrap());
    assert_eq!(n(c.ramp), h["ramp"].as_str().unwrap());
    assert_eq!(n(c.cargo_door), h["cargoDoor"].as_str().unwrap());
    println!("handles: {}", hc.share());
    println!("totals: {}", totals(&c.model, &[]));
}

#[test]
fn c130_headset_and_wear_against_the_js() {
    let g = golden();
    let mut k = Count::default();
    let mut t = GeoTally::default();
    for (i, w) in g.case("heads")["output"]["heads"].as_array().unwrap().iter().enumerate() {
        let f = &w["fit"];
        let want = HeadFit {
            top: f["top"].as_f64().unwrap(),
            hx: f["hx"].as_f64().unwrap(),
            zs: f["zs"].as_f64().unwrap(),
            n: f["n"].as_u64().unwrap() as u32,
            mz: f["mz"].as_f64().unwrap(),
        };
        assert_eq!(CREW_HEADS[i], want, "the crew figure (seed {}) changed: CREW_HEADS is stale", w["seed"]);
        check_geometry_full(&format!("headset {i}"), &headset_geometry(&CREW_HEADS[i]), &w["headset"], &mut t);
    }
    println!("{}", t.summary("headsets"));
    let c = g.case("wear");
    let pts: Vec<Vec<f64>> = c["input"]["pts"].as_array().unwrap().iter().map(f64s).collect();
    for (kind, rows) in c["input"]["kinds"].as_array().unwrap().iter().zip(c["output"]["wear"].as_array().unwrap()) {
        for (p, w) in pts.iter().zip(rows.as_array().unwrap()) {
            for (x, y) in wear_at(p[0], p[1], p[2], kind.as_str().unwrap()).iter().zip(f64s(w)) {
                k.num("wearAt", *x, y, Tol::DEFAULT);
            }
        }
    }
    println!("wearAt: {}", k.share());
}

fn look(s: &Value) -> C130Look {
    let f = |k: &str| s.get(k).and_then(|x| x.as_f64());
    C130Look {
        eng: s.get("eng").map(|e| {
            let a: Vec<(f64, Option<f64>)> =
                e.as_array().unwrap().iter().map(|x| (x["N"].as_f64().unwrap_or(0.0), x["beta"].as_f64())).collect();
            a.try_into().unwrap()
        }),
        flap: f("flap").unwrap_or(0.0),
        ail: f("ail").unwrap_or(0.0),
        ele: f("ele").unwrap_or(0.0),
        rud: f("rud").unwrap_or(0.0),
        gear: f("gear").unwrap_or(1.0),
        wow: s.get("wow").map(|v| f64s(v).try_into().unwrap()),
        steer: f("steer").unwrap_or(0.0),
        ramp: f("ramp").unwrap_or(0.0),
        door: s.get("door").map(|v| f64s(v).try_into().unwrap()),
        jump_light: match s.get("jumpLight").and_then(|v| v.as_str()) {
            Some("red") => "red",
            Some("green") => "green",
            _ => "off",
        },
    }
}

#[test]
fn c130_animation_against_the_js() {
    let g = golden();
    let mut c = build_c130_mesh(&CREW_HEADS);
    let crew = c.crew.clone();
    let mut pairing = Pairing::default();
    let mut k = Count::default();
    check_tree(
        "build",
        &mut c.model,
        g.case("build")["output"]["objects"].as_array().unwrap(),
        true,
        &crew,
        &mut pairing,
        &mut k,
    );
    let mut k = Count::default();
    let mut mc = Count::default();
    let mut i = 0;
    while let Some(case) = g.cases().find(|cs| cs["name"].as_str() == Some(&format!("anim-{i}"))) {
        let inp = &case["input"];
        c.animate(
            &look(&inp["S"]),
            inp["dt"].as_f64().unwrap(),
            inp["time"].as_f64().unwrap(),
            inp["inside"].as_bool().unwrap(),
        );
        let out = &case["output"];
        check_tree(
            &format!("anim-{i}"),
            &mut c.model,
            out["objects"].as_array().unwrap(),
            false,
            &crew,
            &mut pairing,
            &mut k,
        );
        check_anim_materials(&format!("anim-{i}"), &c.model, &pairing, out["materials"].as_array().unwrap(), &mut mc);
        for (p, w) in c.props.iter().zip(f64s(&out["psi"])) {
            k.num("psi", p.psi, w, Tol::DEFAULT);
        }
        i += 1;
    }
    assert!(i >= 6);
    println!("animation: {i} states; objects {}; materials {}", k.share(), mc.share());
}
