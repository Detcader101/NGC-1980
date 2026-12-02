//! tankmodel.js (with armorloft.js and mggeo.js's M85 and coax port) against tools/golden/models/ground-tankmodel.mjs:
//! the M60A3's tree, every geometry, the instanced track links, the handles and tables, the animation in sequence
//! (the belts after each state), beltAt, every material.

mod common;

use common::{Count, check_build_case, check_instances, check_materials_case, check_state, totals};
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_ground::tankmodel::{M60_RETURN, M60_SPROCKET_TEETH, TankLook, belt_at, build_m60a3_mesh, dwg, tank};

fn look_of(s: &Value) -> TankLook {
    let f = |k: &str| s.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let h = s.get("hatches").cloned().unwrap_or(Value::Null);
    let hf = |k: &str| h.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    TankLook {
        travel: s.get("travel").map(|t| [f64s(&t[0]), f64s(&t[1])]),
        track_pos: s.get("trackPos").map(|t| {
            let v = f64s(t);
            [v[0], v[1]]
        }),
        thrown: s.get("thrown").map_or([false, false], |t| [t[0].as_bool().unwrap(), t[1].as_bool().unwrap()]),
        az: f("az"),
        el: f("el"),
        recoil: f("recoil"),
        cup_az: f("cupAz"),
        mg_el: f("mgEl"),
        hatch_driver: hf("driver"),
        hatch_loader: hf("loader"),
        hatch_cupola: hf("cupola"),
        tts: s.get("tts").and_then(Value::as_f64),
        light: f("light"),
        inside: s.get("inside").and_then(Value::as_bool).unwrap_or(false),
    }
}

#[test]
fn m60a3_against_the_js() {
    let g = Golden::load("models/ground-tankmodel.json");
    let t0 = std::time::Instant::now();
    let mut api = build_m60a3_mesh(3.7, 1.0);
    println!("M60A3 built in {:?}", t0.elapsed());
    let b = &g.case("build")["output"];
    // the tables
    let tw = &b["tables"];
    let d = &tw["DWG"];
    for (k, v) in [
        ("HULL_FRONT", dwg::HULL_FRONT),
        ("HULL_REAR", dwg::HULL_REAR),
        ("BELLY", dwg::BELLY),
        ("ROOF", dwg::ROOF),
        ("DECK", dwg::DECK),
        ("DECK_REAR_TOP", dwg::DECK_REAR_TOP),
        ("NOSE_Y", dwg::NOSE_Y),
        ("GLACIS_DEG", dwg::GLACIS_DEG),
        ("SPONSON_Y", dwg::SPONSON_Y),
        ("HULL_HW", dwg::HULL_HW),
        ("LOWER_HW", dwg::LOWER_HW),
        ("FENDER_Y", dwg::FENDER_Y),
        ("FENDER_HW", dwg::FENDER_HW),
        ("BOX_TOP_F", dwg::BOX_TOP_F),
        ("BOX_TOP_R", dwg::BOX_TOP_R),
        ("DRIVER_HATCH_Z", dwg::DRIVER_HATCH_Z),
        ("IDLER_Y", dwg::IDLER_Y),
    ] {
        assert_eq!(v, d[k].as_f64().unwrap(), "DWG.{k}");
    }
    assert_eq!(dwg::HEADLIGHT.to_vec(), f64s(&d["HEADLIGHT"]));
    assert_eq!(tank::DRIVER_EYE.to_vec(), f64s(&tw["TANK"]["DRIVER_EYE"]));
    assert_eq!(tank::GUNNER_EYE_T.to_vec(), f64s(&tw["TANK"]["GUNNER_EYE_T"]));
    assert_eq!(tank::COMMANDER_EYE_T.to_vec(), f64s(&tw["TANK"]["COMMANDER_EYE_T"]));
    for (r, w) in M60_RETURN.iter().zip(tw["RETURN"].as_array().unwrap()) {
        assert_eq!([r.0, r.1], [w["z"].as_f64().unwrap(), w["y"].as_f64().unwrap()]);
    }
    assert_eq!(M60_SPROCKET_TEETH as u64, tw["TEETH"].as_u64().unwrap());
    // handles
    let h = &b["handles"];
    let ix = |v: &Value| v.as_u64().unwrap();
    let mut hs = vec![
        (ix(&h["hull"]), api.hull),
        (ix(&h["turret"]), api.turret),
        (ix(&h["gun"]), api.gun),
        (ix(&h["recoil"]), api.recoil),
        (ix(&h["cupola"]), api.cupola),
        (ix(&h["mg50"]), api.mg50),
        (ix(&h["hatches"][0]), api.hatch_driver),
        (ix(&h["hatches"][1]), api.hatch_loader),
        (ix(&h["hatches"][2]), api.hatch_cupola),
        (ix(&h["tts"][0]), api.tts[0]),
        (ix(&h["tts"][1]), api.tts[1]),
        (ix(&h["searchlight"][0]), api.searchlight),
        (ix(&h["searchlight"][1]), api.lens),
        (ix(&h["searchlight"][2]), api.sl_door),
    ];
    for (j, o) in f64s(&h["shell"]).iter().zip(&api.shell) {
        hs.push((*j as u64, *o));
    }
    for (j, o) in f64s(&h["glassIn"]).iter().zip(&api.glass_in) {
        hs.push((*j as u64, *o));
    }
    for (rg, w) in api.gear.iter().zip(h["gear"].as_array().unwrap()) {
        hs.push((ix(&w["group"]), rg.group));
        for (gw, ww) in rg.wheels.iter().zip(w["wheels"].as_array().unwrap()) {
            hs.push((ix(&ww[0]), gw.piv));
            hs.push((ix(&ww[1]), gw.spin));
        }
        let sw = &w["sphere"];
        let mut c = Count::default();
        for (a, b) in rg.belt_sphere.0.iter().zip(f64s(&sw[0])) {
            c.num("belt sphere", *a, b, Tol::EXACT);
        }
        c.num("belt sphere r", rg.belt_sphere.1, sw[1].as_f64().unwrap(), Tol::EXACT);
    }
    let (mut pairing, objs) = check_build_case("M60A3 build", &mut api.model, b, &hs);
    let mut ic = Count::default();
    check_instances("M60A3 build", &api.model, &objs, b["objects"].as_array().unwrap(), &mut ic);
    println!("M60A3 build instances: {}", ic.share());
    let hw: Vec<(u64, f64)> =
        b["heat"].as_array().unwrap().iter().map(|x| (ix(&x[0]), x[1].as_f64().unwrap())).collect();
    assert_eq!(hw.len(), api.heat.len());
    for ((j, hv), (o, v)) in hw.iter().zip(&api.heat) {
        assert_eq!((objs[*j as usize], *hv), (*o, *v), "heat");
    }
    println!("M60A3 totals: {}", totals(&api.model, &[]));
    // the animation
    let mut c = Count::default();
    let mut bc = Count::default();
    for k in 0.. {
        let Some(case) = g.cases().find(|x| x["name"] == format!("anim-{k}")) else { break };
        let s = &case["input"];
        if let Some(p) = s.get("place") {
            let p = f64s(p);
            let root = api.model.root;
            api.model.graph[root].position = Vector3::new(p[0], p[1], p[2]);
            let mut e = api.model.graph[root].rotation();
            e.y = p[3];
            api.model.graph[root].set_rotation(e);
        }
        api.animate(&look_of(s));
        let out = &case["output"];
        check_state(&format!("M60A3 anim-{k}"), &mut api.model, out, &mut pairing, &mut c);
        let objs = api.model.graph.subtree(api.model.root);
        check_instances(&format!("M60A3 anim-{k}"), &api.model, &objs, out["objects"].as_array().unwrap(), &mut ic);
        for (rg, bw) in api.gear.iter().zip(out["belts"].as_array().unwrap()) {
            bc.num("belt len", rg.path.len, bw["len"].as_f64().unwrap(), Tol::DEFAULT);
            assert_eq!(rg.path.pts.len() as u64, bw["n"].as_u64().unwrap(), "anim-{k}: belt points");
            for (a, b) in rg.path.pts.iter().flatten().zip(f64s(&bw["pts"])) {
                bc.num("belt pt", *a, b, Tol::DEFAULT);
            }
        }
    }
    let bw = &g.case("beltAt")["output"]["at"];
    let path = &api.gear[0].path;
    let ss = [-0.7, 0.0, 0.01, 3.3, path.len, path.len * 2.0 + 0.05, -path.len * 3.5, path.pts[7][2]];
    for (s, w) in ss.iter().zip(f64s(bw).chunks(4)) {
        for (a, b) in belt_at(path, *s).iter().zip(w) {
            bc.num("beltAt", *a, *b, Tol::DEFAULT);
        }
    }
    println!("M60A3 animation: {}; instances {}; belts {}", c.share(), ic.share(), bc.share());
    let canv: Vec<(String, u32, u32)> = api.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
    check_materials_case("M60A3", &api.model, &pairing, &g.case("materials")["output"], &canv);
}
