//! The F-14A cockpits' drawings (game/js/units/air/tomcatcockpit.js, both seats) against
//! tools/golden/models/canvas-tomcatcockpit.mjs: every canvas after the build (the gauges' faces too), then the update
//! script: after each update, every canvas the JS drew on, call for call, and the redraw list.

mod tomcatinput;

use ngc_canvas::{Measure, stub_measure};
use ngc_golden::{Acc, Golden, Tol, Value, f64s};
use ngc_models_air::tomcatcockpit::build_tomcat_cockpit;
use std::collections::BTreeMap;
use std::sync::Arc;
use tomcatinput::{airframe, controls, panel};

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/canvas-tomcatcockpit.json"))
}

fn stub() -> Measure {
    Arc::new(stub_measure)
}

fn ops_of(t: &Value) -> usize {
    t["ops"].as_array().unwrap().len()
}

#[test]
fn tomcat_cockpit_canvases_after_the_build() {
    let ck = build_tomcat_cockpit();
    let out = &golden().case("canvases")["output"];
    let names: Vec<String> = out["names"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect();
    let textures: Vec<String> = names.iter().filter(|n| !n.ends_with(".face")).cloned().collect();
    assert_eq!(ck.canvas_names(), textures, "every canvas texture, in creation order");
    for (n, sz) in names.iter().zip(out["sizes"].as_array().unwrap()) {
        if let Some(cv) = ck.canvases.iter().find(|c| &c.name == n) {
            assert_eq!([cv.width as f64, cv.height as f64].to_vec(), f64s(sz), "{n}: size");
        }
    }
    let mut acc = Acc::new("tomcatcockpit canvases: the build", Tol::DEFAULT);
    let (mut calls, mut drawn) = (0, 0);
    for name in &names {
        let want = &golden().case(&format!("build {name}"))["output"];
        let got = if let Some(key) = name.strip_prefix("tomcatcockpit.gauge.").and_then(|k| k.strip_suffix(".face")) {
            let i = ck.gauges.iter().position(|g| g.key == key).expect("gauge");
            (*ck.gauge_face(i).expect("a face")).clone()
        } else {
            ck.draw_canvas(name, &stub()).unwrap_or_else(|| panic!("{name}: no drawing"))
        };
        acc.json(&got.to_json(), want, &format!("build {name}"));
        calls += ops_of(want);
        drawn += usize::from(ops_of(want) > 0);
    }
    for (i, g) in ck.gauges.iter().enumerate() {
        let faceless = matches!(g.key, "adi" | "radi" | "rwr" | "rrwr");
        assert_eq!(ck.gauge_face(i).is_none(), faceless, "{}: face", g.key);
    }
    assert!(ck.draw_canvas("tomcatcockpit.nothing", &stub()).is_none());
    println!("build: {} canvases ({drawn} drawn on), {calls} calls", names.len());
    assert!(acc.report());
}

#[test]
fn tomcat_cockpit_canvases_through_the_update_script() {
    let mut ck = build_tomcat_cockpit();
    let mut acc = Acc::new("tomcatcockpit canvases: the updates", Tol::DEFAULT);
    // the right console's CHAFF / FLARE window is drawn over its art: the step's calls are the tail
    let console_ops = ops_of(&golden().case("build tomcatcockpit.rioConsoleR")["output"]);
    let mut per: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut k = 0;
    while let Some(case) = golden().cases().find(|c| c["name"] == format!("step-{k}")) {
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
        let mut drawn: Vec<String> = Vec::new();
        for d in out["draws"].as_array().unwrap() {
            let name = d[0].as_str().unwrap();
            let mut got =
                ck.draw_canvas(name, &stub()).unwrap_or_else(|| panic!("step-{k} {name}: no drawing")).to_json();
            if name == "tomcatcockpit.rioConsoleR" {
                let ops = got["ops"].as_array().unwrap()[console_ops..].to_vec();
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
    assert!(k >= 28, "steps");
    let draws: usize = per.values().map(|e| e.0).sum();
    let calls: usize = per.values().map(|e| e.1).sum();
    println!("{k} updates: {draws} redraws of {} canvases, {calls} calls", per.len());
    for (n, (d, c)) in &per {
        println!("  {n}: {d} redraws, {c} calls");
    }
    assert!(acc.report());
}
