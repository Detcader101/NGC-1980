//! The SR-71A cockpit's update(A, inp, dt, extra) (game/js/units/air/sr71cockpit.js) against
//! tools/golden/models/sr71cockpit-update.mjs: after each step, every object's visibility and world matrix and each
//! caption lamp's colour.

mod common;
mod sr71input;

use common::Count;
use ngc_golden::{Golden, Tol, f64s};
use ngc_models_air::sr71cockpit::build_sr71_cockpit;
use sr71input::{airframe, controls, extra};

#[test]
fn sr71_cockpit_update_against_the_js() {
    let g = Golden::load("models/sr71cockpit-update.json");
    let mut ck = build_sr71_cockpit();
    let root = ck.model.root;
    let objs = ck.model.graph.subtree(root);
    assert_eq!(objs.len() as u64, g.case("build")["output"]["objects"].as_u64().unwrap(), "objects");
    let mut c = Count::default();
    let mut k = 0;
    while let Some(case) = g.cases().find(|x| x["name"] == format!("step-{k}")) {
        let (inp, out) = (&case["input"], &case["output"]);
        ck.update(&airframe(&inp["A"]), &controls(&inp["inp"]), inp["dt"].as_f64().unwrap(), &extra(&inp["extra"]));
        ck.model.graph.update_matrix_world(root, true);
        let ow = out["objects"].as_array().unwrap();
        assert_eq!(ow.len(), objs.len(), "step-{k}: objects");
        for (i, (o, w)) in objs.iter().zip(ow).enumerate() {
            let ob = &ck.model.graph[*o];
            assert_eq!(ob.visible, w["visible"].as_bool().unwrap(), "step-{k} #{i} {}: visible", ob.name);
            for (j, (x, y)) in ob.matrix_world.to_array().iter().zip(f64s(&w["m"])).enumerate() {
                c.num(&format!("step-{k} #{i} {} m[{j}]", ob.name), *x, y, Tol::DEFAULT);
            }
        }
        for l in out["lamps"].as_array().unwrap() {
            let (i, key) = (l[0].as_u64().unwrap() as usize, l[1].as_str().unwrap());
            let (g_, o, mat) = ck.lamps.iter().find(|(g_, ..)| *g_ == key).expect("a lamp");
            assert_eq!(*o, objs[i], "lamp {g_}: object");
            let col = ck.model.material(mat).unwrap().color;
            for (x, y) in [col.r, col.g, col.b].iter().zip(f64s(&l[2])) {
                c.num(&format!("step-{k} lamp {key}"), *x, y, Tol::DEFAULT);
            }
        }
        k += 1;
    }
    assert!(k >= 7, "steps");
    println!("{k} updates: {} objects each; values {}", objs.len(), c.share());
}
