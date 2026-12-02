//! m113model.js against tools/golden/models/ground-m113model.mjs: the M113A2 and the M741A1 (tree, every geometry,
//! the instanced links, handles, APC), the M113A2's animation in sequence with its belts, every material.

mod common;

use common::{Count, check_build_case, check_instances, check_materials_case, check_state, totals};
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_ground::m113model::{ApcLook, M113_SPROCKET_TEETH, apc, build_m113_mesh};

fn look_of(s: &Value) -> ApcLook {
    let f = |k: &str| s.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let h = s.get("hatches").cloned().unwrap_or(Value::Null);
    let hf = |k: &str| h.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    ApcLook {
        travel: s.get("travel").map(|t| [f64s(&t[0]), f64s(&t[1])]),
        track_pos: s.get("trackPos").map(|t| {
            let v = f64s(t);
            [v[0], v[1]]
        }),
        thrown: s.get("thrown").map_or([false, false], |t| [t[0].as_bool().unwrap(), t[1].as_bool().unwrap()]),
        mg_az: f("mgAz"),
        mg_el: f("mgEl"),
        ramp: f("ramp"),
        vane: f("vane"),
        hatch_driver: hf("driver"),
        hatch_cupola: hf("cupola"),
        hatch_cargo: hf("cargo"),
        inside: s.get("inside").and_then(Value::as_bool).unwrap_or(false),
    }
}

#[test]
fn m113_and_m741_against_the_js() {
    let g = Golden::load("models/ground-m113model.json");
    for variant in ["m113", "m741"] {
        let mut api = build_m113_mesh(8.3, 1.0, variant == "m741", ("2-41IN", "C-12"));
        let b = &g.case(&format!("{variant}-build"))["output"];
        let a = &b["apc"];
        for (k, v) in [
            ("RAMP_LEAN", apc::RAMP_LEAN),
            ("NOSE", apc::NOSE),
            ("REAR", apc::REAR),
            ("ROOF", apc::ROOF),
            ("ROOF_FRONT", apc::ROOF_FRONT),
            ("ROOF_REAR", apc::ROOF_REAR),
            ("HW", apc::HW),
        ] {
            assert_eq!(v, a[k].as_f64().unwrap(), "APC.{k}");
        }
        for (k, v) in [
            ("DRIVER_EYE", apc::DRIVER_EYE),
            ("COMMANDER_EYE", apc::COMMANDER_EYE),
            ("TROOP_EYE", apc::TROOP_EYE),
            ("RAMP_HINGE", apc::RAMP_HINGE),
            ("VANE_HINGE", apc::VANE_HINGE),
        ] {
            assert_eq!(v.to_vec(), f64s(&a[k]), "APC.{k}");
        }
        assert_eq!(M113_SPROCKET_TEETH as u64, b["teeth"].as_u64().unwrap());
        assert_eq!(ngc_ground::armor::m113::MG_PIVOT.to_vec(), f64s(&b["pivot"]));
        let h = &b["handles"];
        let ix = |v: &Value| v.as_i64().unwrap();
        let mut hs = vec![];
        let mut push = |j: i64, o| {
            if j >= 0 {
                hs.push((j as u64, o));
            }
        };
        push(ix(&h["hull"]), api.hull);
        push(ix(&h["cupola"]), api.cupola);
        push(ix(&h["mg"]), api.mg);
        push(ix(&h["mgEl"]), api.mg_el);
        push(ix(&h["ramp"]), api.ramp);
        push(ix(&h["vane"]), api.vane);
        push(ix(&h["hatches"][0]), api.hatch_driver);
        push(ix(&h["hatches"][1]), api.hatch_cupola);
        push(ix(&h["hatches"][2]), api.cargo);
        for (j, o) in h["shell"].as_array().unwrap().iter().zip(&api.shell) {
            push(ix(j), *o);
        }
        for (j, o) in h["glassIn"].as_array().unwrap().iter().zip(&api.glass_in) {
            push(ix(j), *o);
        }
        for (rg, w) in api.gear.iter().zip(h["gear"].as_array().unwrap()) {
            push(ix(&w["group"]), rg.group);
            for (gw, ww) in rg.wheels.iter().zip(w["wheels"].as_array().unwrap()) {
                push(ix(&ww[0]), gw.piv);
                push(ix(&ww[1]), gw.spin);
            }
        }
        let label = format!("{variant} build");
        let (mut pairing, objs) = check_build_case(&label, &mut api.model, b, &hs);
        let mut ic = Count::default();
        check_instances(&label, &api.model, &objs, b["objects"].as_array().unwrap(), &mut ic);
        let hw: Vec<(i64, f64)> =
            b["heat"].as_array().unwrap().iter().map(|x| (ix(&x[0]), x[1].as_f64().unwrap())).collect();
        assert_eq!(hw.len(), api.heat.len());
        for ((j, hv), (o, v)) in hw.iter().zip(&api.heat) {
            assert_eq!((objs[*j as usize], *hv), (*o, *v), "heat");
        }
        println!("{variant} totals: {}", totals(&api.model, &[]));
        let mut c = Count::default();
        let mut bc = Count::default();
        for k in 0.. {
            let Some(case) = g.cases().find(|x| x["name"] == format!("{variant}-anim-{k}")) else { break };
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
            check_state(&format!("{variant} anim-{k}"), &mut api.model, out, &mut pairing, &mut c);
            let objs = api.model.graph.subtree(api.model.root);
            check_instances(
                &format!("{variant} anim-{k}"),
                &api.model,
                &objs,
                out["objects"].as_array().unwrap(),
                &mut ic,
            );
            for (rg, bw) in api.gear.iter().zip(out["belts"].as_array().unwrap()) {
                bc.num("belt len", rg.path.len, bw["len"].as_f64().unwrap(), Tol::DEFAULT);
                assert_eq!(rg.path.pts.len() as u64, bw["n"].as_u64().unwrap(), "anim-{k}: belt points");
                for (a, b) in rg.path.pts.iter().flatten().zip(f64s(&bw["pts"])) {
                    bc.num("belt pt", *a, b, Tol::DEFAULT);
                }
            }
        }
        println!("{variant} animation: {}; instances {}; belts {}", c.share(), ic.share(), bc.share());
        let canv: Vec<(String, u32, u32)> = api.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
        check_materials_case(variant, &api.model, &pairing, &g.case(&format!("{variant}-materials"))["output"], &canv);
    }
}
