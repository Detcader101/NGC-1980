//! The F/A-18A cockpit's update(J, ctl, dt, S) and press(id) (game/js/jetcockpit.js) against
//! tools/golden/models/jetcockpit-update.mjs: after each step of the shared script, every object's visibility and
//! world matrix, each lamp (colour or face), the gear handle's and the APU READY lights, the hover frame, the dice.

mod common;
mod jetinput;

use common::Count;
use jetinput::{airframe, controls, panel};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::jetcockpit::{JetLamp, build_jet_cockpit};

#[test]
fn jet_cockpit_update_against_the_js() {
    let g = Golden::load("models/jetcockpit-update.json");
    let mut ck = build_jet_cockpit();
    let root = ck.model.root;
    let objs = ck.model.graph.subtree(root);
    assert_eq!(objs.len() as u64, g.case("build")["output"]["objects"].as_u64().unwrap(), "objects");
    let mut c = Count::default();
    let mut lamps = 0;
    let colour = |ck: &ngc_models_air::jetcockpit::JetCockpit, key: &str| ck.model.material(key).unwrap().color;
    let mut k = 0;
    while let Some(case) = g.cases().find(|x| x["name"] == format!("step-{k}")) {
        let (inp, out) = (&case["input"], &case["output"]);
        for id in inp["press"].as_array().unwrap() {
            ck.press(id.as_str().unwrap());
        }
        let dice = f64s(&out["random"]);
        let mut n = 0;
        let mut rnd = || {
            let x = dice[n];
            n += 1;
            x
        };
        let (j, ctl, s) = (airframe(&inp["J"]), controls(&inp["ctl"]), panel(&inp["S"]));
        ck.update(&j, &ctl, inp["dt"].as_f64().unwrap(), &s, inp["now"].as_f64().unwrap(), &mut rnd);
        assert_eq!(n, dice.len(), "step-{k}: dice drawn");
        ck.model.graph.update_matrix_world(root, true);
        let ow = out["objects"].as_array().unwrap();
        assert_eq!(ow.len(), objs.len(), "step-{k}: objects");
        for (i, (o, w)) in objs.iter().zip(ow).enumerate() {
            let ob = &ck.model.graph[*o];
            assert_eq!(ob.visible, w["visible"].as_bool().unwrap(), "step-{k} #{i} {}: visible", ob.name);
            for (jj, (x, y)) in ob.matrix_world.to_array().iter().zip(f64s(&w["m"])).enumerate() {
                c.num(&format!("step-{k} #{i} {} m[{jj}]", ob.name), *x, y, Tol::DEFAULT);
            }
        }
        for l in out["lamps"].as_array().unwrap() {
            let i = l[0].as_u64().unwrap() as usize;
            let (key, lamp) = ck
                .lamps
                .iter()
                .find(|(_, x)| match x {
                    JetLamp::Colour { object, .. } | JetLamp::Caption { object, .. } => *object == objs[i],
                })
                .unwrap_or_else(|| panic!("object {i}: not a lamp"));
            match (lamp, &l[1]) {
                (JetLamp::Caption { on, off, material, lit, .. }, Value::Bool(want)) => {
                    assert_eq!(lit, want, "step-{k} lamp {key}");
                    let map = ck.model.material(material).unwrap().map.clone().unwrap();
                    assert_eq!(&map, if *want { on } else { off }, "step-{k} lamp {key}: map");
                }
                (JetLamp::Colour { material, .. }, want) => {
                    let col = colour(&ck, material);
                    for (x, y) in [col.r, col.g, col.b].iter().zip(f64s(want)) {
                        c.num(&format!("step-{k} lamp {key}"), *x, y, Tol::DEFAULT);
                    }
                }
                _ => panic!("step-{k} lamp {key}: kind"),
            }
            lamps += 1;
        }
        for (key, want) in [(&ck.gear_red, "gearRed"), (&ck.apu_ready, "apuReady")] {
            let col = colour(&ck, key);
            for (x, y) in [col.r, col.g, col.b].iter().zip(f64s(&out[want])) {
                c.num(&format!("step-{k} {want}"), *x, y, Tol::DEFAULT);
            }
        }
        let hv = &ck.model.graph[ck.hover];
        assert_eq!(hv.visible, out["hover"]["visible"].as_bool().unwrap(), "step-{k}: hover frame");
        assert_eq!(hv.matrix_auto_update, out["hover"]["auto"].as_bool().unwrap(), "step-{k}: hover auto");
        for (x, y) in hv.matrix.to_array().iter().zip(f64s(&out["hover"]["matrix"])) {
            c.num(&format!("step-{k} hover"), *x, y, Tol::DEFAULT);
        }
        k += 1;
    }
    assert!(k >= 20, "steps");
    println!("{k} updates: {} objects each, {lamps} lamps; values {}", objs.len(), c.share());
}
