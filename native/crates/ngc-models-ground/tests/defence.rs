//! The air-defence models (units/defence/models.js + kit.js, sam_sa2.js, sam_hawk.js, sam_talon.js) against
//! tools/golden/models/ground-defence-*.mjs: every object, geometry and material, the userData contract (the
//! handles brain.js moves), the bake's stats, and a posed state.

mod common;

use common::{Count, Pairing, TexMap, check_build_case, check_paired_materials, check_state, totals};
use ngc_core::three::{Euler, ObjId, Vector3};
use ngc_geo::Model;
use ngc_golden::{Golden, Value, f64s};
use ngc_models_ground::defkit::{Stats, reset_seed};
use ngc_models_ground::defmodels::{DefModel, build_defence};

fn rot(md: &mut Model, o: ObjId, f: impl FnOnce(&mut Euler)) {
    let mut e = md.graph[o].rotation();
    f(&mut e);
    md.graph[o].set_rotation(e);
}

fn vecs(v: &Value) -> Vec<Vector3> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| {
            let a = f64s(x);
            Vector3::new(a[0], a[1], a[2])
        })
        .collect()
}

fn check_stats(label: &str, s: &Stats, want: &Value) {
    assert_eq!(s.meshes as u64, want["meshes"].as_u64().unwrap(), "{label}: stats.meshes");
    assert_eq!(s.tris, want["tris"].as_f64().unwrap(), "{label}: stats.tris");
}

/// The handles of the contract: each JS row index (or null) against the port's object.
fn check_ud(label: &str, d: &DefModel, objs: &[ObjId], u: &Value) {
    let at = |v: &Value| v.as_i64().map(|i| objs[i as usize]);
    assert_eq!(d.kind, u["type"].as_str().unwrap(), "{label}: type");
    assert_eq!(Some(d.yaw), at(&u["yaw"]), "{label}: yaw");
    assert_eq!(Some(d.pitch), at(&u["pitch"]), "{label}: pitch");
    assert_eq!(
        d.spin.iter().map(|&o| Some(o)).collect::<Vec<_>>(),
        u["spin"].as_array().unwrap().iter().map(at).collect::<Vec<_>>(),
        "{label}: spin"
    );
    assert_eq!(d.radar, at(&u["radar"]), "{label}: radar");
    assert_eq!(d.dish, at(&u["dish"]), "{label}: dish");
    assert_eq!(Some(d.lamp), at(&u["lamp"]), "{label}: lamp");
    assert_eq!(
        d.flashes.iter().map(|&o| Some(o)).collect::<Vec<_>>(),
        u["flashes"].as_array().unwrap().iter().map(at).collect::<Vec<_>>(),
        "{label}: flashes"
    );
    let cells = u["cells"].as_array().unwrap();
    assert_eq!(d.cells.len(), cells.len(), "{label}: cells");
    for ((o, p), c) in d.cells.iter().zip(cells) {
        assert_eq!(Some(*o), at(&c["cover"]), "{label}: cell cover");
        assert_eq!(p.to_array().to_vec(), f64s(&c["pos"]), "{label}: cell pos");
    }
    assert_eq!(d.muzzles, vecs(&u["muzzles"]), "{label}: muzzles");
    assert_eq!(
        d.lens,
        if u["lens"].is_null() { None } else { Some(vecs(&Value::Array(vec![u["lens"].clone()]))[0]) },
        "{label}: lens"
    );
    assert_eq!(d.vents, vecs(&u["vents"]), "{label}: vents");
    assert_eq!(d.h, u["h"].as_f64().unwrap(), "{label}: h");
    assert_eq!(d.carrier, at(&u["carrier"]), "{label}: carrier");
    if !u["stats"].is_null() {
        check_stats(label, &d.stats, &u["stats"]);
    }
}

/// The pose the exporter put the unit in.
fn pose(d: &mut DefModel, p: &Value) {
    let f = |k: &str| p[k].as_f64().unwrap();
    let md = &mut d.model;
    rot(md, d.yaw, |e| e.y = f("yaw"));
    rot(md, d.pitch, |e| e.x = f("pitch"));
    for &s in &d.spin {
        rot(md, s, |e| e.z = f("spin"));
    }
    if let Some(r) = d.radar {
        rot(md, r, |e| e.y = f("radar"));
    }
    if let Some(r) = d.dish {
        rot(md, r, |e| e.x = f("dish"));
    }
    md.graph[d.lamp].visible = false;
    for &fl in &d.flashes {
        md.graph[fl].visible = true;
    }
    for (c, _) in &d.cells {
        md.graph[*c].visible = false;
    }
}

#[test]
fn defence_models_against_the_js() {
    reset_seed();
    let g = Golden::load("models/ground-defence-models.json");
    let mats = &g.case("materials")["output"];
    let mut c = Count::default();
    let mut tex = TexMap::default();
    for (i, o) in g.case("materials")["input"]["order"].as_array().unwrap().iter().enumerate() {
        let (ty, side) = (o[0].as_str().unwrap(), o[1].as_u64().unwrap() as u8);
        let mut d = build_defence(ty, side).unwrap();
        let label = format!("{i} {ty}");
        let b = &g.case(&format!("{label} build"))["output"];
        let (mut pairing, objs): (Pairing, _) = check_build_case(&format!("{label} build"), &mut d.model, b, &[]);
        check_ud(&label, &d, &objs, &b["ud"]);
        if ty == "vads" {
            // the carrier's stencils (drawn as canvas-ground-m113model.json's m741a1 proves)
            assert_eq!(
                d.canvas_names(),
                [
                    "m113.stencil1:5-52ADA  A-23",
                    "m113.stencil2:5-52ADA",
                    "m113.stencil3:A-23",
                    "m113.stencil4:A23",
                    "m113.stencil5:A23"
                ]
            );
        }
        println!("{label} totals: {}", totals(&d.model, &[]));
        let ps = &g.case(&format!("{label} pose"));
        pose(&mut d, &ps["input"]);
        check_state(&format!("{label} pose"), &mut d.model, &ps["output"], &mut pairing, &mut c);
        let (np, mc) = check_paired_materials(&d.model, &pairing, &mats["materials"], &mut tex);
        println!("{label}: materials {np} paired, {}", mc.share());
    }
    println!("poses: {}", c.share());
}

fn idx(objs: &[ObjId], v: &Value) -> ObjId {
    objs[v.as_u64().unwrap() as usize]
}

#[test]
fn sa2_site_against_the_js() {
    use ngc_models_ground::sams::{build_guideline, build_sa2_site};
    let g = Golden::load("models/ground-defence-sam_sa2.json");
    let mats = &g.case("materials")["output"]["materials"];
    let mut tex = TexMap::default();
    for baked in [true, false] {
        let mut r = build_guideline(baked);
        let b = &g.case(&format!("guideline {baked}"))["output"];
        let (pairing, objs) = check_build_case(&format!("guideline {baked}"), &mut r.model, b, &[]);
        assert_eq!(r.booster, idx(&objs, &b["booster"]));
        assert_eq!(r.body, idx(&objs, &b["sustainer"]));
        if !b["stats"].is_null() {
            check_stats("guideline", &r.stats, &b["stats"]);
        }
        let (np, mc) = check_paired_materials(&r.model, &pairing, mats, &mut tex);
        println!("guideline {baked}: totals {}; materials {np} paired, {}", totals(&r.model, &[]), mc.share());
    }
    let mut s = build_sa2_site(2);
    let b = &g.case("site build")["output"];
    let (mut pairing, objs) = check_build_case("site build", &mut s.model, b, &[]);
    let st = &b["site"];
    for (l, w) in s.launchers.iter().zip(st["launchers"].as_array().unwrap()) {
        for (o, k) in
            [(l.root, "root"), (l.az, "az"), (l.el, "el"), (l.slot, "slot"), (l.lamp, "lamp"), (l.msl.unwrap(), "msl")]
        {
            assert_eq!(o, idx(&objs, &w[k]), "launcher {}: {k}", l.k);
        }
        for (v, k) in
            [(l.msl_y, "mslY"), (l.msl_z, "mslZ"), (l.z_r, "zR"), (l.z_f, "zF"), (l.k as f64, "k"), (l.az0, "az0")]
        {
            assert_eq!(v, w[k].as_f64().unwrap(), "launcher {}: {k}", l.k);
        }
    }
    assert_eq!(s.launchers.len(), 6);
    let ld = &st["loader"];
    assert_eq!(
        [s.loader.root, s.loader.slot, s.loader.msl.unwrap()],
        [idx(&objs, &ld["root"]), idx(&objs, &ld["slot"]), idx(&objs, &ld["msl"])]
    );
    assert_eq!(s.loader.rear_z, ld["rearZ"].as_f64().unwrap());
    assert_eq!(
        [s.fan.root, s.fan.az_t, s.fan.el_t],
        [idx(&objs, &st["fan"]["root"]), idx(&objs, &st["fan"]["azT"]), idx(&objs, &st["fan"]["elT"])]
    );
    assert_eq!(s.spoon_root, idx(&objs, &st["spoon"]));
    assert_eq!(s.cabins, st["cabins"].as_array().unwrap().iter().map(|v| idx(&objs, v)).collect::<Vec<_>>());
    println!("SA-2 site totals: {}", totals(&s.model, &[]));
    // the contract, then the states
    let mut c = Count::default();
    let mut d = build_sa2_site(2).into_def_model();
    let (mut pd, objs2) = check_build_case("site build (as a unit)", &mut d.model, b, &[]);
    check_ud("sa2", &d, &objs2, &b["ud"]);
    let ps = &g.case("site pose");
    pose(&mut d, &ps["input"]);
    check_state("site pose", &mut d.model, &ps["output"], &mut pd, &mut c);
    let (np, mc) = check_paired_materials(&d.model, &pd, mats, &mut tex);
    println!("site: materials {np} paired, {}", mc.share());
    // the JS site went through the pose first
    let p = &ps["input"];
    let f = |k: &str| p[k].as_f64().unwrap();
    rot(&mut s.model, s.fan.yaw, |e| e.y = f("yaw"));
    rot(&mut s.model, s.fan.pitch, |e| e.x = f("pitch"));
    rot(&mut s.model, s.radar, |e| e.y = f("radar"));
    rot(&mut s.model, s.fan.dish, |e| e.x = f("dish"));
    s.model.graph[s.fan.lamp].visible = false;
    s.set_state(true);
    check_state("site destroyed", &mut s.model, &g.case("site destroyed")["output"], &mut pairing, &mut c);
    s.set_state(false);
    check_state("site restored", &mut s.model, &g.case("site restored")["output"], &mut pairing, &mut c);
    let (np, mc) = check_paired_materials(&s.model, &pairing, mats, &mut tex);
    println!("site states: materials {np} paired, {}; states {}", mc.share(), c.share());
}

#[test]
fn hawk_and_talon_round_against_the_js() {
    use ngc_models_ground::sams::{build_hawk_battery, build_hawk_missile, build_talon_round, talon_rnd};
    let g = Golden::load("models/ground-defence-sam_hawk.json");
    let mats = &g.case("materials")["output"]["materials"];
    let mut tex = TexMap::default();
    let mut m = build_hawk_missile();
    let b = &g.case("missile")["output"];
    let (pairing, _) = check_build_case("hawk missile", &mut m.model, b, &[]);
    check_stats("hawk missile", &m.stats, &b["stats"]);
    check_paired_materials(&m.model, &pairing, mats, &mut tex);
    let mut h = build_hawk_battery();
    let b = &g.case("battery build")["output"];
    let (mut pairing, objs) = check_build_case("hawk battery", &mut h.model, b, &[]);
    for (l, w) in h.lnch.iter().zip(b["lnch"].as_array().unwrap()) {
        assert_eq!([l.root, l.az, l.el], [idx(&objs, &w["root"]), idx(&objs, &w["az"]), idx(&objs, &w["el"])]);
        assert_eq!(l.slots, w["slots"].as_array().unwrap().iter().map(|v| idx(&objs, v)).collect::<Vec<_>>());
        assert_eq!(l.msl, w["msl"].as_array().unwrap().iter().map(|v| idx(&objs, v)).collect::<Vec<_>>());
    }
    assert_eq!([h.par.0, h.par.1], [idx(&objs, &b["par"][0]), idx(&objs, &b["par"][1])]);
    assert_eq!([h.cwar.0, h.cwar.1], [idx(&objs, &b["cwar"][0]), idx(&objs, &b["cwar"][1])]);
    assert_eq!(
        [h.hpir.0, h.hpir.1, h.hpir.2],
        [idx(&objs, &b["hpir"][0]), idx(&objs, &b["hpir"][1]), idx(&objs, &b["hpir"][2])]
    );
    assert_eq!(h.pcp, idx(&objs, &b["pcp"]));
    println!("HAWK battery totals: {}", totals(&h.model, &[]));
    let ps = &g.case("battery pose");
    let p = &ps["input"];
    for (i, l) in h.lnch.iter().enumerate() {
        rot(&mut h.model, l.az, |e| e.y = p["lnchAz"][i].as_f64().unwrap());
        rot(&mut h.model, l.el, |e| e.x = p["lnchEl"][i].as_f64().unwrap());
    }
    rot(&mut h.model, h.par.1, |e| e.y = p["par"].as_f64().unwrap());
    rot(&mut h.model, h.cwar.1, |e| e.y = p["cwar"].as_f64().unwrap());
    rot(&mut h.model, h.hpir.1, |e| e.y = p["hpirAz"].as_f64().unwrap());
    rot(&mut h.model, h.hpir.2, |e| e.x = p["hpirEl"].as_f64().unwrap());
    let mut c = Count::default();
    check_state("hawk pose", &mut h.model, &ps["output"], &mut pairing, &mut c);
    let (np, mc) = check_paired_materials(&h.model, &pairing, mats, &mut tex);
    println!("HAWK: materials {np} paired, {}; pose {}", mc.share(), c.share());
    // the TALON round
    let g = Golden::load("models/ground-defence-sam_talon.json");
    let mut r = build_talon_round();
    let b = &g.case("round")["output"];
    let (pairing, objs) = check_build_case("talon round", &mut r.model, b, &[]);
    assert_eq!([r.body, r.booster], [idx(&objs, &b["dart"]), idx(&objs, &b["booster"])]);
    check_stats("talon round", &r.stats, &b["stats"]);
    let t = &b["TALON_RND"];
    for (v, k) in [
        (talon_rnd::L, "L"),
        (talon_rnd::DART_L, "DART_L"),
        (talon_rnd::DART_D, "DART_D"),
        (talon_rnd::BOOST_L, "BOOST_L"),
        (talon_rnd::BOOST_D, "BOOST_D"),
    ] {
        assert_eq!(v, t[k].as_f64().unwrap(), "TALON_RND.{k}");
    }
    let mut tex = TexMap::default();
    check_paired_materials(&r.model, &pairing, &g.case("materials")["output"]["materials"], &mut tex);
    println!("TALON round totals: {}", totals(&r.model, &[]));
}
