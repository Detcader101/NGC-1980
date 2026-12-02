//! The SR-71A cockpits' drawings (game/js/units/air/sr71cockpit.js) against tools/golden/models/canvas-sr71cockpit.mjs:
//! every canvas after the build, then after each update every canvas the JS drew on, call for call, and the redraws.

mod sr71input;

use ngc_canvas::{Measure, stub_measure};
use ngc_golden::{Acc, Golden, Tol, Value, f64s};
use ngc_models_air::sr71cockpit::build_sr71_cockpit;
use sr71input::{airframe, controls, extra};
use std::sync::Arc;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/canvas-sr71cockpit.json"))
}

fn stub() -> Measure {
    Arc::new(stub_measure)
}

fn ops_of(t: &Value) -> usize {
    t["ops"].as_array().unwrap().len()
}

#[test]
fn sr71_cockpit_canvases_after_the_build_and_the_updates() {
    let mut ck = build_sr71_cockpit();
    let out = &golden().case("canvases")["output"];
    let names: Vec<String> = out["names"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect();
    assert_eq!(ck.canvas_names(), names, "every canvas texture, in creation order");
    for (n, sz) in names.iter().zip(out["sizes"].as_array().unwrap()) {
        let cv = ck.canvases.iter().find(|c| &c.name == n).unwrap();
        assert_eq!([cv.width as f64, cv.height as f64].to_vec(), f64s(sz), "{n}: size");
    }
    let mut acc = Acc::new("sr71cockpit canvases", Tol::DEFAULT);
    for name in &names {
        let want = &golden().case(&format!("build {name}"))["output"];
        acc.json(&ck.draw_canvas(name, &stub()).unwrap().to_json(), want, &format!("build {name}"));
    }
    assert!(ck.draw_canvas("sr71cockpit.nothing", &stub()).is_none());
    let (mut k, mut draws, mut calls, mut carried) = (0, 0, 0, 0);
    while let Some(case) = golden().cases().find(|c| c["name"] == format!("step-{k}")) {
        let (inp, out) = (&case["input"], &case["output"]);
        ck.update(&airframe(&inp["A"]), &controls(&inp["inp"]), inp["dt"].as_f64().unwrap(), &extra(&inp["extra"]));
        let mut drawn = Vec::new();
        for d in out["draws"].as_array().unwrap() {
            let name = d[0].as_str().unwrap();
            let mut got = ck.draw_canvas(name, &stub()).unwrap().to_json();
            // the viewsight's carried line width is one call ahead of the redraw's own: the step's calls are the tail
            if ops_of(&got) == ops_of(&d[1]) + 1 && name.ends_with(".viewsight") {
                assert_eq!(got["ops"][0], serde_json_line_width(), "step-{k}: the carried line width");
                carried += 1;
                let ops = got["ops"].as_array().unwrap()[1..].to_vec();
                got["ops"] = Value::Array(ops);
            }
            acc.json(&got, &d[1], &format!("step-{k} {name}"));
            draws += 1;
            calls += ops_of(&d[1]);
            drawn.push(name.to_string());
        }
        let mut redraws = ck.redraws().to_vec();
        redraws.sort();
        drawn.sort();
        assert_eq!(redraws, drawn, "step-{k}: the canvases redrawn");
        k += 1;
    }
    assert!(k >= 7, "steps");
    println!("{k} updates: {draws} redraws, {calls} calls; {carried} carried line widths");
    assert!(acc.report());
}

fn serde_json_line_width() -> Value {
    Value::Array(vec![Value::from("lineWidth"), Value::from(1.5)])
}
