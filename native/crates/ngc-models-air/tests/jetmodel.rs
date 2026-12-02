//! buildJetMesh (game/js/jetmodel.js, the F/A-18A) against tools/golden/models/jetmodel.mjs: the tree, every mesh's
//! geometry and material, the handles, the LOD registry, a second jet (side 2, the FSD counter), hornetgeo.js's
//! helpers, and the animation.

mod common;

use common::{
    Count, Pairing, TexMap, check_anim_materials, check_geometries, check_lods, check_paired_materials, check_tree,
    totals,
};
use ngc_golden::{Golden, Tol, Value, f64s, sha256_hex};
use ngc_models_air::hornetgeo::{self as hg, FIN_H, FinRudder, HornetGeo};
use ngc_models_air::jetmodel::{Jet0, JetLook, build_jet_mesh};

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/jetmodel.json"))
}

#[test]
fn hornet_build_against_the_js() {
    let g = golden();
    let b = &g.case("build")["output"];
    let t0 = std::time::Instant::now();
    let mut j = build_jet_mesh(1, Some(0));
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree("build", &mut j.model, ow, true, &[], &mut pairing, &mut c);
    println!("build: {} objects, {ms:.0} ms; world matrices {}", ow.len(), c.share());
    let t = check_geometries(&objs, &j.model, ow, b["geometries"].as_array().unwrap());
    println!("{}", t.summary("geometry"));
    let mut tex = TexMap::default();
    let (np, mc) = check_paired_materials(&j.model, &pairing, &g.case("materials")["output"]["materials"], &mut tex);
    println!("materials: {np} paired, {}", mc.share());
    for ti in g.case("materials")["output"]["textures"].as_array().unwrap() {
        let id = ti["id"].as_str().unwrap();
        let rs = j.canvases.iter().find(|cv| tex.js_of(&cv.key).as_deref() == Some(id)).expect("texture paired");
        assert_eq!(
            (rs.width as f64, rs.height as f64),
            (ti["w"].as_f64().unwrap(), ti["h"].as_f64().unwrap()),
            "{}",
            rs.key
        );
        assert!(ti["srgb"].as_bool().unwrap());
    }
    let lc = check_lods(&objs, &j.lods, b["lods"].as_array().unwrap(), &[]);
    println!("LOD registry: {} entries, {}", j.lods.len(), lc.share());
    // handles
    let h = &b["handles"];
    let n = |o| j.model.graph[o].name.clone();
    let strs = |v: &Value| v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect::<Vec<_>>();
    let s = &h["surf"];
    for (k, a) in
        [("lef", j.surf.lef), ("flap", j.surf.flap), ("ail", j.surf.ail), ("rud", j.surf.rud), ("stab", j.surf.stab)]
    {
        assert_eq!(a.iter().map(|o| n(*o)).collect::<Vec<_>>(), strs(&s[k]), "{k}");
    }
    let mut hc = Count::default();
    for (p, w) in j.surf.fin_tip.iter().zip(s["finTip"].as_array().unwrap()) {
        for (x, y) in p.to_array().iter().zip(f64s(w)) {
            hc.num("finTip", *x, y, Tol::DEFAULT);
        }
    }
    for (k, o) in [
        ("brake", j.brake),
        ("canopy", j.canopy),
        ("windscreen", j.windscreen),
        ("nose", j.nose),
        ("hook", j.hook),
        ("lights", j.lights),
        ("fuselage", j.fuselage),
    ] {
        assert_eq!(n(o), h[k].as_str().unwrap(), "{k}");
    }
    for (mg, w) in j.mains.iter().zip(h["mains"].as_array().unwrap()) {
        assert_eq!(n(mg.mg), w["mg"].as_str().unwrap());
        for (x, y) in mg.u.to_array().iter().zip(f64s(&w["u"])) {
            hc.num("u", *x, y, Tol::EXACT);
        }
        hc.num("k", mg.k, w["k"].as_f64().unwrap(), Tol::EXACT);
        for (x, y) in mg.q_up.to_array().iter().zip(f64s(&w["qUp"])) {
            hc.num("qUp", *x, y, Tol::DEFAULT);
        }
    }
    for (e, w) in j.eng.iter().zip(h["eng"].as_array().unwrap()) {
        assert_eq!(n(e.petals), w["petals"].as_str().unwrap());
        assert_eq!(n(e.fl), w["fl"].as_str().unwrap());
        assert_eq!(e.base.len() as f64, w["base"].as_f64().unwrap());
        assert_eq!(e.ph, w["ph"].as_f64().unwrap());
    }
    assert_eq!(j.aam.iter().map(|o| n(*o)).collect::<Vec<_>>(), strs(&h["aam"]));
    assert_eq!(j.bombs.iter().map(|o| n(*o)).collect::<Vec<_>>(), strs(&h["bombs"]));
    assert_eq!(j.shell.iter().map(|o| n(*o)).collect::<Vec<_>>(), strs(&h["shell"]));
    assert_eq!(j.lod.iter().map(|o| n(*o)).collect::<Vec<_>>(), strs(&h["lod"]));
    let jw = &b["jet"];
    assert_eq!(Jet0::L, jw["L"].as_f64().unwrap());
    assert_eq!(Jet0::SPAN, jw["SPAN"].as_f64().unwrap());
    assert_eq!(Jet0::EYE.to_vec(), f64s(&jw["EYE"]));
    assert_eq!(Jet0::GEAR_NOSE.to_vec(), f64s(&jw["GEAR"]["nose"]));
    assert_eq!(Jet0::GEAR_MAIN_L.to_vec(), f64s(&jw["GEAR"]["mainL"]));
    assert_eq!(Jet0::HOOK_PIVOT.to_vec(), f64s(&jw["HOOK_PIVOT"]));
    hc.num("HOOK_DOWN", Jet0::hook_down(), jw["HOOK_DOWN"].as_f64().unwrap(), Tol::DEFAULT);
    assert_eq!(Jet0::SEAT.to_vec(), f64s(&jw["SEAT"]));
    assert_eq!(Jet0::CANOPY_HINGE.to_vec(), f64s(&jw["CANOPY_HINGE"]));
    assert_eq!(
        Jet0::COCKPIT.to_vec(),
        ["z0", "z1", "sill", "halfW"].map(|k| jw["COCKPIT"][k].as_f64().unwrap()).to_vec()
    );
    println!("handles, JET: {}", hc.share());
    println!("totals: {}", totals(&j.model, &j.lod));
}

#[test]
fn hornet_second_jet_against_the_js() {
    // the red side, the next FSD jet from the module's counter (the only build in this binary without an fsd)
    let w = &golden().case("build2")["output"];
    let mut j = build_jet_mesh(2, None);
    assert_eq!(j.fsd, (1, 160775));
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    let ow = w["objects"].as_array().unwrap();
    let objs = check_tree("build2", &mut j.model, ow, true, &[], &mut pairing, &mut c);
    let gw = w["geometries"].as_array().unwrap();
    let (mut n, mut eq) = (0, 0);
    for (o, wo) in objs.iter().zip(ow) {
        let Some(p) = j.model.scene.meshes.get(o) else { continue };
        let d = &gw[wo["geo"].as_u64().unwrap() as usize];
        for ((_, a), sha) in p.geometry.attributes().zip(d["attributes"].as_array().unwrap()) {
            n += 1;
            eq += (sha256_hex(&a.array.le_bytes()) == sha.as_str().unwrap()) as usize;
        }
    }
    let team = j.model.material("team").unwrap().color;
    assert_eq!(team, ngc_core::three::Color::from_hex(0xff3322 as f64));
    println!("build2: {} objects, matrices {}; {eq} / {n} attribute buffers hash-equal", ow.len(), c.share());
}

#[test]
fn hornetgeo_helpers_against_the_js() {
    let c = golden().case("geo");
    let (i, o) = (&c["input"], &c["output"]);
    let hgeo = HornetGeo::new();
    let mut k = Count::default();
    for (z, w) in f64s(&i["zs"]).iter().zip(o["fuse"].as_array().unwrap()) {
        let got = [hgeo.fuse_t(*z), hgeo.fuse_b(*z), hgeo.fuse_w(*z), hg::sill(*z), hg::canopy_w(*z)];
        for (x, y) in got.iter().zip(f64s(w)) {
            k.num("fuse", *x, y, Tol::EXACT);
        }
    }
    for (z, w) in f64s(&i["zs"]).iter().zip(o["duct"].as_array().unwrap()) {
        let d = hg::duct_at(*z);
        for (x, y) in [d.xo, d.xi, d.top, d.bot].iter().zip(f64s(w)) {
            k.num("duct", *x, y, Tol::EXACT);
        }
    }
    for (x, w) in f64s(&i["xs"]).iter().zip(o["wing"].as_array().unwrap()) {
        let got = [
            hg::wing_le(*x),
            hg::wing_te(*x),
            hg::wing_y(*x),
            hg::wing_tc(*x),
            hg::hinge_z(*x, 0.3),
            hg::stab_le_r(*x),
            hg::stab_te(*x),
            hg::stab_y(*x),
        ];
        for (a, b) in got.iter().zip(f64s(w)) {
            k.num("wing", *a, b, Tol::DEFAULT);
        }
    }
    for (vv, w) in f64s(&i["vs"]).iter().zip(o["fin"].as_array().unwrap()) {
        let p = hg::fin_pt(-1.0, *vv, 2.0, 0.03);
        let got = [hg::fin_le(*vv), hg::fin_te(*vv), FinRudder::hinge(*vv), p[0], p[1], p[2]];
        for (a, b) in got.iter().zip(f64s(w)) {
            k.num("fin", *a, b, Tol::DEFAULT);
        }
    }
    k.num("FIN_H", FIN_H, o["FIN_H"].as_f64().unwrap(), Tol::EXACT);
    k.num("rudder.v1", FinRudder::V1, o["rudder"][1].as_f64().unwrap(), Tol::EXACT);
    for (p, w) in hgeo.lex_outline(40).iter().zip(o["lex"].as_array().unwrap()) {
        for (a, b) in p.iter().zip(f64s(w)) {
            k.num("lex", *a, b, Tol::EXACT);
        }
    }
    let (s, zs) = hgeo.canopy_surface();
    assert_eq!(zs, f64s(&o["canopy"]["zs"]));
    let at = o["canopy"]["at"].as_array().unwrap();
    let mut q = 0;
    for z in f64s(&i["cz"]) {
        for p in f64s(&i["ph"]) {
            for (a, b) in s.at(z, p).iter().zip(f64s(&at[q])) {
                k.num("canopy.at", *a, b, Tol::DEFAULT);
            }
            q += 1;
        }
    }
    println!("hornetgeo helpers: {}", k.share());
}

fn look(s: &Value) -> JetLook {
    let f = |k: &str| s.get(k).and_then(|x| x.as_f64());
    let pair = |k: &str, d: [f64; 2]| s.get(k).map(|v| f64s(v).try_into().unwrap()).unwrap_or(d);
    let truthy = |v: &Value| v.as_f64().map(|x| x != 0.0).or(v.as_bool()).unwrap_or(false);
    JetLook {
        stab: f("stab").unwrap_or(0.0),
        stab_diff: f("stabDiff").unwrap_or(0.0),
        ail: f("ail").unwrap_or(0.0),
        rud: f("rud").unwrap_or(0.0),
        flap: f("flap").unwrap_or(0.0),
        lef: f("lef").unwrap_or(0.0),
        brake: f("brake").unwrap_or(0.0),
        canopy: f("canopy").unwrap_or(0.0),
        gear: f("gear").unwrap_or(1.0),
        wow: s.get("wow").map(|v| f64s(v).try_into().unwrap()),
        steer: f("steer").unwrap_or(0.0),
        launch_bar: s.get("launchBar").is_some_and(truthy),
        hook: f("hook").unwrap_or(0.0),
        n: pair("n", [0.0, 0.0]),
        nozzle: pair("nozzle", [1.0, 1.0]),
        ab: pair("ab", [0.0, 0.0]),
        lights: s.get("lights").is_some_and(truthy),
        stores: s.get("stores").map(|st| {
            let at = |k: &str, i: usize| st.get(k).and_then(|a| a.get(i)).is_some_and(truthy);
            ([at("aam", 0), at("aam", 1)], [at("bomb", 0), at("bomb", 1), at("bomb", 2), at("bomb", 3)])
        }),
    }
}

#[test]
fn hornet_animation_against_the_js() {
    let g = golden();
    let mut j = build_jet_mesh(1, Some(0));
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    check_tree(
        "build",
        &mut j.model,
        g.case("build")["output"]["objects"].as_array().unwrap(),
        true,
        &[],
        &mut pairing,
        &mut c,
    );
    let mut c = Count::default();
    let mut mc = Count::default();
    let mut k = 0;
    while let Some(case) = g.cases().find(|cs| cs["name"].as_str() == Some(&format!("anim-{k}"))) {
        let inp = &case["input"];
        j.animate(
            &look(&inp["s"]),
            inp["dt"].as_f64().unwrap(),
            inp["time"].as_f64().unwrap(),
            inp["inside"].as_bool().unwrap(),
        );
        let out = &case["output"];
        check_tree(
            &format!("anim-{k}"),
            &mut j.model,
            out["objects"].as_array().unwrap(),
            false,
            &[],
            &mut pairing,
            &mut c,
        );
        for (e, w) in j.eng.iter().zip(out["petals"].as_array().unwrap()) {
            let p = j.model.scene.meshes[&e.petals].geometry.position();
            assert_eq!(sha256_hex(&p.array.le_bytes()), w["sha"].as_str().unwrap(), "anim-{k}: petal ring");
        }
        check_anim_materials(&format!("anim-{k}"), &j.model, &pairing, out["materials"].as_array().unwrap(), &mut mc);
        for (x, y) in j.hook_tip().to_array().iter().zip(f64s(&out["hookTip"])) {
            c.num("hookTip", *x, y, Tol::DEFAULT);
        }
        k += 1;
    }
    assert!(k >= 6);
    println!("animation: {k} states; objects {}; materials {}", c.share(), mc.share());
}
