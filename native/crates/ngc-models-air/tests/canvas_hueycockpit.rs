//! The UH-1H cockpit's drawings (game/js/hueycockpit.js, hueysight.js's two canvases, cm.js drawRwr) against
//! tools/golden/models/canvas-hueycockpit.mjs: every canvas after the build (the gauges' static faces too), then the
//! cockpit's update script: after each update, every canvas the JS drew on, call for call, and the redraw list.

use ngc_canvas::{Measure, stub_measure};
use ngc_core::three::{Euler, Vector3};
use ngc_golden::{Acc, Golden, Tol, Value, f64s};
use ngc_models_air::hueycockpit::{Controls, Dispenser, PanelState, RwrLamps, Switches, build_huey_cockpit};
use ngc_models_air::rwrscope::RwrThreat;
use std::collections::BTreeMap;
use std::sync::Arc;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/canvas-hueycockpit.json"))
}

fn stub() -> Measure {
    Arc::new(stub_measure)
}

fn panel_state(v: &Value) -> PanelState {
    let f = |k: &str| v[k].as_f64().unwrap();
    let b = |o: &Value, k: &str| o[k].as_bool().unwrap();
    let (sw, ctl) = (&v["sw"], &v["ctl"]);
    PanelState {
        ias: f("ias"),
        alt: f("alt"),
        vsi: f("vsi"),
        pitch: f("pitch"),
        roll: f("roll"),
        hdg: f("hdg"),
        slip: f("slip"),
        turn: f("turn"),
        agl: f("agl"),
        nr: f("nr"),
        n2: f("n2"),
        n1: f("n1"),
        torque: f("torque"),
        egt: f("egt"),
        eng_oil_p: f("engOilP"),
        eng_oil_t: f("engOilT"),
        xmsn_oil_p: f("xmsnOilP"),
        xmsn_oil_t: f("xmsnOilT"),
        fuel_lb: f("fuelLb"),
        volts: f("volts"),
        amps: f("amps"),
        ac: b(v, "ac"),
        throttle: f("throttle"),
        cautions: v["cautions"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect(),
        master_caution: b(v, "masterCaution"),
        rpm_warn: b(v, "rpmWarn"),
        fire: b(v, "fire"),
        hover: v["hover"].as_str().map(str::to_string),
        avionics: f("avionics"),
        rwr: (!v["rwr"].is_null()).then(|| RwrLamps {
            locked: b(&v["rwr"], "locked"),
            launch: b(&v["rwr"], "launch"),
            laser: b(&v["rwr"], "laser"),
        }),
        cm: (!v["cm"].is_null()).then(|| Dispenser {
            flare: v["cm"]["flare"].as_u64().unwrap() as u32,
            chaff: v["cm"]["chaff"].as_u64().unwrap() as u32,
            queued: v["cm"]["queue"].as_array().unwrap().len() as u32,
        }),
        sw: Switches {
            bat: b(sw, "bat"),
            main_gen: b(sw, "gen"),
            inv: b(sw, "inv"),
            engine: b(sw, "engine"),
            gov: sw["gov"].as_str().unwrap().to_string(),
            hyd: b(sw, "hyd"),
            trim: b(sw, "trim"),
            light: b(sw, "light"),
            sas: b(sw, "sas"),
            lowrpm: b(sw, "lowrpm"),
            starter: b(sw, "starter"),
        },
        ctl: Controls {
            cx: ctl["cx"].as_f64().unwrap(),
            cy: ctl["cy"].as_f64().unwrap(),
            pedal: ctl["pedal"].as_f64().unwrap(),
            coll: ctl["coll"].as_f64().unwrap(),
        },
    }
}

/// `S.rwr.threats`
fn threats(v: &Value) -> Vec<RwrThreat> {
    if v["rwr"].is_null() {
        return Vec::new();
    }
    v["rwr"]["threats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| RwrThreat {
            kind: t["kind"].as_str().unwrap().to_string(),
            brg: t["brg"].as_f64().unwrap(),
            lock: t["lock"].as_f64().unwrap(),
            locked: t["locked"].as_bool().unwrap(),
            firing: t["firing"].as_bool().unwrap(),
        })
        .collect()
}

fn ops_of(t: &Value) -> usize {
    t["ops"].as_array().unwrap().len()
}

#[test]
fn huey_cockpit_canvases_after_the_build() {
    let ck = build_huey_cockpit();
    let names: Vec<String> = golden().case("canvases")["output"]["names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap().to_string())
        .collect();
    let textures: Vec<String> = names.iter().filter(|n| !n.ends_with(".face")).cloned().collect();
    assert_eq!(ck.canvas_names(), textures, "every canvas texture, in creation order");
    let mut acc = Acc::new("hueycockpit canvases: the build", Tol::DEFAULT);
    let (mut calls, mut drawn) = (0, 0);
    for name in &names {
        let want = &golden().case(&format!("build {name}"))["output"];
        let got = if let Some(key) = name.strip_prefix("hueycockpit.gauge.").and_then(|k| k.strip_suffix(".face")) {
            let i = ck.gauges.iter().position(|g| g.key == key).expect("gauge");
            (*ck.gauge_face(i).expect("a static face")).clone()
        } else {
            ck.draw_canvas(name, &stub()).unwrap_or_else(|| panic!("{name}: no drawing"))
        };
        acc.json(&got.to_json(), want, &format!("build {name}"));
        calls += ops_of(want);
        drawn += usize::from(ops_of(want) > 0);
    }
    for (i, g) in ck.gauges.iter().enumerate() {
        let base = g.key.trim_end_matches('2');
        assert_eq!(ck.gauge_face(i).is_none(), base == "adi" || base == "rmi", "{}: face", g.key);
    }
    assert!(ck.draw_canvas("hueycockpit.nothing", &stub()).is_none());
    println!("build: {} canvases ({drawn} drawn on), {calls} calls", names.len());
    assert!(acc.report());
}

#[test]
fn huey_cockpit_canvases_through_the_update_script() {
    let mut ck = build_huey_cockpit();
    let mut acc = Acc::new("hueycockpit canvases: the updates", Tol::DEFAULT);
    let mut per: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut k = 0;
    while let Some(case) = golden().cases().find(|c| c["name"] == format!("step-{k}")) {
        let (inp, out) = (&case["input"], &case["output"]);
        let s = panel_state(&inp["S"]);
        let clock = f64s(&inp["clock"]);
        ck.clock = [clock[0], clock[1], clock[2]];
        ck.rwr_threats = threats(&inp["S"]);
        if let Some(id) = inp["press"].as_str() {
            ck.press(Box::leak(id.to_string().into_boxed_str()));
        }
        let root = ck.model.root;
        let f = if inp["frame"].is_null() { vec![0.0; 6] } else { f64s(&inp["frame"]) };
        ck.model.graph[root].position = Vector3::new(f[0], f[1], f[2]);
        ck.model.graph[root].set_rotation(Euler::xyz(f[3], f[4], f[5]));
        ck.update(inp["dt"].as_f64().unwrap(), &s, inp["now"].as_f64().unwrap());
        let mut drawn: Vec<String> = Vec::new();
        for d in out["draws"].as_array().unwrap() {
            let name = d[0].as_str().unwrap();
            let got = ck.draw_canvas(name, &stub()).unwrap_or_else(|| panic!("step-{k} {name}: no drawing"));
            acc.json(&got.to_json(), &d[1], &format!("step-{k} {name}"));
            let e = per.entry(name.to_string()).or_default();
            e.0 += 1;
            e.1 += ops_of(&d[1]);
            drawn.push(name.to_string());
        }
        let mut redraws = ck.redraws.clone();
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
