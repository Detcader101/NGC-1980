//! civmodel.js against tools/golden/models/ground-civmodel.mjs: the four cars (tree, every geometry, handles, colours),
//! the animation and variants in sequence (the re-baked wear colours of the painted meshes), charModel, materials.

mod common;

use common::{Count, check_build_case, check_geometry, check_materials_case, check_state, look_of, totals};
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Value, f64s};
use ngc_models_ground::civmodel::{build_civ_mesh, colours, roof};
use ngc_models_ground::modelkit::reset_caches;

#[test]
fn cars_against_the_js() {
    reset_caches();
    let g = Golden::load("models/ground-civmodel.json");
    for id in ["landrover", "hilux", "beetle", "lada"] {
        let spec = ngc_ground::wheeled::spec::by_id(id);
        let mut api = build_civ_mesh(&spec, 0.0, true);
        let b = &g.case(&format!("{id}-build"))["output"];
        let cw: Vec<u32> = f64s(&b["colours"]).iter().map(|&x| x as u32).collect();
        assert_eq!(colours(id), cw.as_slice(), "{id}: colours");
        assert_eq!(roof(id).map(|x| x as f64), b["roof"].as_f64(), "{id}: roof");
        let h = &b["handles"];
        let ix = |v: &Value| v.as_u64().unwrap();
        let mut hs = vec![(ix(&h["seats"]), api.seats)];
        for (w, ww) in api.wheels.iter().zip(h["wheels"].as_array().unwrap()) {
            hs.extend([(ix(&ww["corner"]), w.corner), (ix(&ww["steer"]), w.steer_g), (ix(&ww["wm"]), w.wm)]);
            assert_eq!((w.side, w.r), (ww["side"].as_f64().unwrap(), ww["r"].as_f64().unwrap()));
        }
        match (&h["tilt"], api.tilt_g) {
            (Value::Null, None) => {}
            (v, Some(o)) => hs.push((ix(v), o)),
            (v, o) => panic!("{id}: tilt {v} {o:?}"),
        }
        match (&h["spare"], api.spare) {
            (Value::Null, None) => {}
            (v, Some(o)) => hs.push((ix(v), o)),
            (v, o) => panic!("{id}: spare {v} {o:?}"),
        }
        for (j, o) in f64s(&h["paint"]).iter().zip(&api.paint_meshes) {
            hs.push((*j as u64, *o));
        }
        assert_eq!(f64s(&h["paint"]).len(), api.paint_meshes.len());
        let (mut pairing, _) = check_build_case(&format!("{id} build"), &mut api.model, b, &hs);
        println!("{id} totals: {}", totals(&api.model, &[]));
        let mut c = Count::default();
        let (mut buffers, mut equal) = (0, 0);
        for k in 0.. {
            let Some(case) = g.cases().find(|x| x["name"] == format!("{id}-anim-{k}")) else { break };
            let s = &case["input"];
            if let Some(v) = s.get("variant") {
                api.set_variant(v.get("colour").and_then(Value::as_f64), v.get("tilt").and_then(Value::as_bool));
            }
            if let Some(p) = s.get("place") {
                let p = f64s(p);
                let root = api.model.root;
                api.model.graph[root].position = Vector3::new(p[0], p[1], p[2]);
                let mut e = api.model.graph[root].rotation();
                e.y = p[3];
                api.model.graph[root].set_rotation(e);
            }
            if let Some(l) = s.get("look") {
                api.animate(&look_of(l));
            }
            if let Some(on) = s.get("char").and_then(Value::as_bool) {
                api.char_model(on);
            }
            let out = &case["output"];
            check_state(&format!("{id} anim-{k}"), &mut api.model, out, &mut pairing, &mut c);
            if let Some(pg) = out.get("paintGeo") {
                let mut diffs = Vec::new();
                for (o, w) in api.paint_meshes.iter().zip(pg.as_array().unwrap()) {
                    let (n, e) = check_geometry(
                        &format!("{id} anim-{k} paint"),
                        &api.model.scene.meshes[o].geometry,
                        w,
                        &mut diffs,
                    );
                    buffers += n;
                    equal += e;
                }
                assert!(diffs.is_empty(), "{diffs:?}");
            }
        }
        println!("{id} animation: {}; re-baked paint buffers {equal} / {buffers} hash-equal", c.share());
        let canv: Vec<(String, u32, u32)> = api.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
        check_materials_case(id, &api.model, &pairing, &g.case(&format!("{id}-materials"))["output"], &canv);
    }
}
