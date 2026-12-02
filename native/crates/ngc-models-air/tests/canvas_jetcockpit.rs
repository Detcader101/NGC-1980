//! The F/A-18A cockpit's drawings (game/js/jetcockpit.js, with cm.js drawRwr's 'alr' scope) against
//! tools/golden/models/canvas-jetcockpit.mjs: every canvas after the build, then the update script: after each update,
//! every canvas the JS drew on, call for call, and the redraw list.

mod jetinput;

use jetinput::{airframe, controls, panel};
use ngc_canvas::{Measure, stub_measure};
use ngc_golden::{Acc, Golden, Tol, Value, f64s};
use ngc_models_air::jetcockpit::build_jet_cockpit;
use std::collections::BTreeMap;
use std::sync::Arc;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/canvas-jetcockpit.json"))
}

fn stub() -> Measure {
    Arc::new(stub_measure)
}

fn ops_of(t: &Value) -> usize {
    t["ops"].as_array().unwrap().len()
}

#[test]
fn jet_cockpit_canvases_after_the_build() {
    let ck = build_jet_cockpit();
    let out = &golden().case("canvases")["output"];
    let names: Vec<String> = out["names"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect();
    assert_eq!(ck.canvas_names(), names, "every canvas texture, in creation order");
    for (n, sz) in names.iter().zip(out["sizes"].as_array().unwrap()) {
        let cv = ck.canvases.iter().find(|c| &c.name == n).unwrap();
        assert_eq!([cv.width as f64, cv.height as f64].to_vec(), f64s(sz), "{n}: size");
    }
    let mut acc = Acc::new("jetcockpit canvases: the build", Tol::DEFAULT);
    let (mut calls, mut drawn) = (0, 0);
    for name in &names {
        let want = &golden().case(&format!("build {name}"))["output"];
        let got = ck.draw_canvas(name, &stub()).unwrap_or_else(|| panic!("{name}: no drawing"));
        acc.json(&got.to_json(), want, &format!("build {name}"));
        calls += ops_of(want);
        drawn += usize::from(ops_of(want) > 0);
    }
    assert!(ck.draw_canvas("jetcockpit.nothing", &stub()).is_none());
    println!("build: {} canvases ({drawn} drawn on), {calls} calls", names.len());
    assert!(acc.report());
}

#[test]
fn jet_cockpit_canvases_through_the_update_script() {
    let mut ck = build_jet_cockpit();
    let mut acc = Acc::new("jetcockpit canvases: the updates", Tol::DEFAULT);
    let mut per: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut carried = 0;
    let mut k = 0;
    while let Some(case) = golden().cases().find(|c| c["name"] == format!("step-{k}")) {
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
        let mut drawn: Vec<String> = Vec::new();
        for d in out["draws"].as_array().unwrap() {
            let name = d[0].as_str().unwrap();
            let mut got =
                ck.draw_canvas(name, &stub()).unwrap_or_else(|| panic!("step-{k} {name}: no drawing")).to_json();
            // a DDI's carried line width is one call ahead of the redraw's own: the step's calls are the tail
            let (n_got, n_want) = (ops_of(&got), ops_of(&d[1]));
            if n_got == n_want + 1 && name.contains(".disp.ddi") {
                assert_eq!(got["ops"][0][0], "lineWidth", "step-{k} {name}: the carried line width");
                carried += 1;
                let ops = got["ops"].as_array().unwrap()[1..].to_vec();
                got["ops"] = Value::Array(ops);
            }
            acc.json(&got, &d[1], &format!("step-{k} {name}"));
            let e = per.entry(name.to_string()).or_default();
            e.0 += 1;
            e.1 += ops_of(&d[1]);
            drawn.push(name.to_string());
        }
        let mut redraws = ck.redraws().to_vec();
        redraws.sort();
        drawn.sort();
        assert_eq!(redraws, drawn, "step-{k}: the canvases redrawn");
        k += 1;
    }
    assert!(k >= 20, "steps");
    let draws: usize = per.values().map(|e| e.0).sum();
    let calls: usize = per.values().map(|e| e.1).sum();
    println!("{k} updates: {draws} redraws of {} canvases, {calls} calls; {carried} carried line widths", per.len());
    for (n, (d, c)) in &per {
        println!("  {n}: {d} redraws, {c} calls");
    }
    assert!(acc.report());
}
