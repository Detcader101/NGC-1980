//! interior.js + cabin.js against tools/golden/models/ground-cabin.mjs: for the M151A2 and the M35A2 on their models
//! and the four cars on a bare group, the build (tree, geometry, handles, hit boxes), then the script of updates,
//! clicks and labels.

mod common;

use common::{Count, check_build_case, check_materials_case, check_state, totals};
use ngc_core::three::{ObjId, Vector3};
use ngc_geo::Model;
use ngc_golden::{Golden, Value, f64s};
use ngc_models_ground::cabin::{CabSim, Cabin, Click};
use ngc_models_ground::interior::build_interior;
use ngc_models_ground::modelkit::{Look, reset_caches};
use ngc_models_ground::{m35model, m151model};

fn idx(v: &Value) -> u64 {
    v.as_u64().unwrap()
}

fn look_of(l: &Value) -> Look {
    Look {
        wheels: vec![],
        steer: l["steer"].as_f64().unwrap(),
        throttle: l["throttle"].as_f64().unwrap(),
        brake: l["brake"].as_f64().unwrap(),
        clutch: l["clutch"].as_f64().unwrap(),
        handbrake: l["handbrake"].as_f64().unwrap(),
        gear: l["gear"].as_i64().unwrap() as i32,
        range: l["range"].as_str().unwrap().chars().next().unwrap(),
        fwd: l["fwd"].as_bool().unwrap(),
        horn: l["horn"].as_bool().unwrap(),
        ..Look::default()
    }
}

#[test]
fn interiors_and_cabs_against_the_js() {
    reset_caches();
    let g = Golden::load("models/ground-cabin.json");
    for ty in ["m151", "m35", "landrover", "hilux", "beetle", "lada"] {
        let spec = ngc_ground::wheeled::spec::by_id(ty);
        let mil = ty == "m151" || ty == "m35";
        let (mut md, screen, mut canv): (Model, Option<ObjId>, Vec<(String, u32, u32)>) = match ty {
            "m151" => {
                let a = m151model::build_m151_mesh(|_| {});
                let c = a.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
                (a.model, Some(a.screen), c)
            }
            "m35" => {
                let a = m35model::build_m35_mesh(|_| {});
                let c = a.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
                (a.model, Some(a.screen), c)
            }
            _ => (Model::new(), None, vec![]),
        };
        let int = build_interior(&spec, &mut md);
        let mut cab = Cabin::new(ty, mil);
        cab.attach(&mut md, Some(&int), screen, &spec);
        canv.push((int.canvas.key.clone(), int.canvas.width, int.canvas.height));
        canv.push(("cabin.glow".into(), 64, 64));
        let b = &g.case(&format!("{ty}-build"))["output"];
        // handles
        let iw = &b["interior"];
        let mut hs = vec![
            (idx(&iw["group"]), int.group),
            (idx(&iw["panel"]), int.panel),
            (idx(&iw["wheelPivot"]), int.wheel_pivot),
            (idx(&iw["wheelG"]), int.wheel_g),
            (idx(&iw["horn"]), int.horn_btn),
            (idx(&iw["shifter"]), int.shifter),
        ];
        for (j, o) in f64s(&iw["hands"]).iter().zip(int.hands) {
            hs.push((*j as u64, o));
        }
        for (a, o) in iw["arms"].as_array().unwrap().iter().zip(int.arms) {
            let a = f64s(a);
            hs.push((a[0] as u64, o.0));
            hs.push((a[1] as u64, o.1));
        }
        for (j, o) in f64s(&iw["pedals"]).iter().zip(&int.pedals) {
            hs.push((*j as u64, *o));
        }
        let lw = f64s(&iw["levers"]);
        assert_eq!(lw.len(), int.levers.len());
        for (j, l) in lw.iter().zip(&int.levers) {
            hs.push((*j as u64, l.piv));
        }
        match (&iw["park"], int.park_g) {
            (Value::Null, None) => {}
            (v, Some(o)) => hs.push((idx(v), o)),
            (v, o) => panic!("{ty}: park {v} vs {o:?}"),
        }
        let pd = &iw["panelDef"];
        assert_eq!(int.panel_def.w, pd["w"].as_f64().unwrap());
        assert_eq!(int.panel_def.h, pd["h"].as_f64().unwrap());
        assert_eq!(int.panel_def.at.to_vec(), f64s(&pd["at"]));
        assert_eq!(int.panel_def.tilt, pd["tilt"].as_f64().unwrap());
        assert_eq!(vec![int.panel_def.px[0] as f64, int.panel_def.px[1] as f64], f64s(&pd["px"]));
        let cw = &b["cabin"];
        let hits = cw["hits"].as_array().unwrap();
        assert_eq!(hits.len(), cab.hit_boxes.len(), "{ty}: hit boxes");
        for (h, w) in cab.hit_boxes.iter().zip(hits) {
            assert_eq!(h.id, w["id"].as_str().unwrap(), "{ty}: hit id");
            assert_eq!(h.size, w["size"].as_f64().unwrap(), "{ty}: hit size {}", h.id);
            hs.push((idx(&w["mesh"]), h.mesh));
        }
        let ww = cw["wipers"].as_array().unwrap();
        assert_eq!(ww.len(), cab.wipers.len());
        for (w, x) in cab.wipers.iter().zip(ww) {
            hs.push((idx(&x["piv"]), w.piv));
            assert_eq!((w.rest, w.s), (x["rest"].as_f64().unwrap(), x["s"].as_f64().unwrap()));
        }
        match (&cw["ext"], cab.ext_mesh) {
            (Value::Null, None) => {}
            (v, Some(o)) => hs.push((idx(v), o)),
            (v, o) => panic!("{ty}: ext {v} vs {o:?}"),
        }
        let gw = cw["glows"].as_array().unwrap();
        assert_eq!(gw.len(), cab.glows.len());
        for (gl, x) in cab.glows.iter().zip(gw) {
            hs.push((idx(&x["sp"]), gl.sp));
            assert_eq!(gl.kind, x["kind"].as_str().unwrap());
        }
        let legs = cab.legs.clone().expect("legs");
        for (l, x) in legs.legs.iter().zip(cw["legs"]["legs"].as_array().unwrap()) {
            let x = f64s(x);
            hs.extend([(x[0] as u64, l.0), (x[1] as u64, l.1), (x[2] as u64, l.2)]);
        }
        hs.push((idx(&cw["legs"]["torso"]), legs.torso));
        let (mut pairing, _) = check_build_case(&format!("{ty} build"), &mut md, b, &hs);
        println!("{ty} totals (model + interior + cab): {}", totals(&md, &[]));
        // the script
        let mut c = Count::default();
        let (mut ignition, fwd, range) = (true, false, 'H');
        for k in 0.. {
            let Some(case) = g.cases().find(|x| x["name"] == format!("{ty}-step-{k}")) else { break };
            let s = &case["input"];
            if let Some(d) = s.get("driver") {
                let on = d[0].as_bool().unwrap();
                let col = d.get(1).map(|c| (c["glove"].as_u64().unwrap() as u32, c["sleeve"].as_u64().unwrap() as u32));
                int.set_driver(&mut md, on, col);
            }
            if let Some(p) = s.get("place") {
                let p = f64s(p);
                let root = md.root;
                md.graph[root].position = Vector3::new(p[0], p[1], p[2]);
                let mut e = md.graph[root].rotation();
                e.y = p[3];
                md.graph[root].set_rotation(e);
            }
            let sim = CabSim {
                battery: s["sim"]["battery"].as_f64().unwrap(),
                running: s["sim"]["running"].as_bool().unwrap(),
                speed: s["sim"]["speed"].as_f64().unwrap(),
            };
            for id in s["clicks"].as_array().unwrap() {
                match cab.click(id.as_str().unwrap(), ignition, sim.running) {
                    Click::Ignition { on, .. } => ignition = on,
                    Click::Extinguish => {
                        cab.extinguish(false, || true);
                    }
                    _ => {}
                }
            }
            let look = look_of(&s["look"]);
            int.update(&mut md, &look);
            let dt = s["dt"].as_f64().unwrap();
            let lights = cab.update(&mut md, dt, &look, &sim, s["body"].as_bool().unwrap(), &int);
            let out = &case["output"];
            check_state(&format!("{ty} step-{k}"), &mut md, out, &mut pairing, &mut c);
            assert_eq!(lights, out["lights"].as_bool().unwrap(), "{ty} step-{k}: S.lights");
            let st = &out["state"];
            assert_eq!(cab.lights as u64, st["lights"].as_u64().unwrap());
            assert_eq!(cab.panel, st["panel"].as_bool().unwrap());
            assert_eq!(cab.wiper, st["wiper"].as_bool().unwrap());
            assert_eq!(cab.park, st["park"].as_bool().unwrap());
            assert_eq!(cab.ext as u64, st["ext"].as_u64().unwrap());
            c.num("wipeT", cab.wipe_t, st["wipeT"].as_f64().unwrap(), ngc_golden::Tol::EXACT);
            c.num("hornT", cab.horn_t, st["hornT"].as_f64().unwrap(), ngc_golden::Tol::EXACT);
            for (id, want) in out["labels"].as_object().unwrap() {
                assert_eq!(
                    cab.label_of(id, ignition, sim.running, fwd, range),
                    want.as_str().unwrap(),
                    "{ty} step-{k}: label {id}"
                );
            }
        }
        println!("{ty} script: {}", c.share());
        check_materials_case(ty, &md, &pairing, &g.case(&format!("{ty}-materials"))["output"], &canv);
    }
}
