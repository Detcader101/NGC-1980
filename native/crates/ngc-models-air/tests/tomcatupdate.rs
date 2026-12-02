//! The F-14A cockpit's update(A, ctl, dt, S) and press(id) (game/js/units/air/tomcatcockpit.js) against
//! tools/golden/models/tomcatcockpit-update.mjs: after each step of the shared script, every object's visibility and
//! world matrix, each caption lamp's face, the gear handle's light, the hover frame, the RIO's head pose, the TID's
//! range, and the dice drawn.

mod common;
mod tomcatinput;

use common::Count;
use ngc_golden::{Golden, Tol, f64s};
use ngc_models_air::tomcatcockpit::build_tomcat_cockpit;
use tomcatinput::{airframe, controls, panel};

#[test]
fn tomcat_cockpit_update_against_the_js() {
    let g = Golden::load("models/tomcatcockpit-update.json");
    let mut ck = build_tomcat_cockpit();
    let root = ck.model.root;
    let objs = ck.model.graph.subtree(root);
    let b = &g.case("build")["output"];
    assert_eq!(objs.len() as u64, b["objects"].as_u64().unwrap(), "objects");
    let lamp_at = |ck: &ngc_models_air::tomcatcockpit::TomcatCockpit, i: usize| {
        ck.lamps.iter().position(|(_, l)| l.object == objs[i]).unwrap_or_else(|| panic!("object {i}: not a lamp"))
    };
    let mut c = Count::default();
    let mut lamps = 0;
    let mut k = 0;
    while let Some(case) = g.cases().find(|x| x["name"] == format!("step-{k}")) {
        let (inp, out) = (&case["input"], &case["output"]);
        if let Some(id) = inp["press"].as_str() {
            ck.press(id);
        }
        let clock = f64s(&inp["clock"]);
        ck.panel.clock = [clock[0], clock[1], clock[2]];
        let dice = f64s(&out["random"]);
        let mut n = 0;
        let mut rnd = || {
            let x = dice[n];
            n += 1;
            x
        };
        let (a, ctl, s) = (airframe(&inp["A"]), controls(&inp["ctl"]), panel(&inp["S"]));
        ck.update(&a, &ctl, inp["dt"].as_f64().unwrap(), &s, inp["now"].as_f64().unwrap(), &mut rnd);
        assert_eq!(n, dice.len(), "step-{k}: dice drawn");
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
            let (i, on) = (l[0].as_u64().unwrap() as usize, l[1].as_bool().unwrap());
            let li = lamp_at(&ck, i);
            let (key, lamp) = &ck.lamps[li];
            assert_eq!(lamp.lit, on, "step-{k} lamp {key}");
            let map = ck.model.material(&lamp.material).unwrap().map.clone().unwrap();
            assert_eq!(&map, if on { &lamp.on } else { &lamp.off }, "step-{k} lamp {key}: map");
            lamps += 1;
        }
        let col = ck.model.material(&ck.gear_red).unwrap().color;
        for (x, y) in [col.r, col.g, col.b].iter().zip(f64s(&out["gearRed"])) {
            c.num(&format!("step-{k} gearRed"), *x, y, Tol::DEFAULT);
        }
        let hv = &ck.model.graph[ck.hover];
        assert_eq!(hv.visible, out["hover"]["visible"].as_bool().unwrap(), "step-{k}: hover frame");
        for (x, y) in hv.matrix.to_array().iter().zip(f64s(&out["hover"]["matrix"])) {
            c.num(&format!("step-{k} hover"), *x, y, Tol::DEFAULT);
        }
        if out["poses"].as_u64().unwrap() > 0 {
            assert_eq!(ck.panel.rio_pose, Some(out["rioPose"].as_u64().unwrap() as usize), "step-{k}: the RIO's pose");
        } else {
            assert_eq!(ck.panel.rio_pose, None, "step-{k}: no RIO pose yet");
        }
        assert_eq!(ck.panel.tid_range, out["tidRange"].as_f64().unwrap(), "step-{k}: TID range");
        k += 1;
    }
    assert!(k >= 28, "steps");
    println!("{k} updates: {} objects each, {lamps} lamp faces; values {}", objs.len(), c.share());
}
