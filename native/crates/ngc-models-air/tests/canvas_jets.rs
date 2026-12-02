//! The fixed-wing aircraft's markings (jetmodel.js, tomcatmodel.js, c130model.js, sr71model.js, rwmodel.js on
//! meshkit.js) against tools/golden/models/canvas-jets.mjs: every canvas each model makes, call for call; the
//! C-130's random flecks from the exporter's seeded Math.random, taken from where it stood as each canvas was made.

use ngc_canvas::{Measure, Tape, stub_measure};
use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol};
use ngc_models_air::c130model::{CREW_HEADS, build_c130_mesh};
use ngc_models_air::jetmodel::build_jet_mesh;
use ngc_models_air::rwmodel::{build_reaper_model, build_shahed_model, build_shrike_model};
use ngc_models_air::sr71model::build_sr71_model;
use ngc_models_air::tomcatmodel::build_tomcat_model;
use std::sync::Arc;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/canvas-jets.json"))
}

/// The model's names against the golden's, then each canvas's tape.
fn check(model: &str, names: Vec<String>, draw: &mut dyn FnMut(usize, &str) -> Option<Tape>, acc: &mut Acc) -> usize {
    let head = &golden().case(&format!("{model} canvases"))["output"];
    let keys: Vec<String> = head["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string()).collect();
    assert_eq!(names, keys, "{model}: canvas names in creation order");
    let mut calls = 0;
    for (i, k) in keys.iter().enumerate() {
        let want = &golden().case(&format!("{model} {k}"))["output"];
        let got = draw(i, k).unwrap_or_else(|| panic!("{model} {k}: no drawing"));
        acc.json(&got.to_json(), want, &format!("{model} {k}"));
        calls += want["ops"].as_array().map_or(0, Vec::len);
    }
    assert!(draw(0, "nothing").is_none(), "{model}: an unknown name");
    println!("{model}: {} canvases, {calls} calls", keys.len());
    calls
}

#[test]
fn jets_markings_against_the_js() {
    let stub: Measure = Arc::new(stub_measure);
    let mut acc = Acc::new("fixed-wing markings", Tol::DEFAULT);
    let mut calls = 0;
    let j = build_jet_mesh(1, Some(0));
    calls += check("hornet", j.canvas_names(), &mut |_, n| j.draw_canvas(n, &stub), &mut acc);
    let t = build_tomcat_model(201);
    calls += check("tomcat", t.canvas_names(), &mut |_, n| t.draw_canvas(n, &stub), &mut acc);
    let c = build_c130_mesh(&CREW_HEADS);
    {
        let head = &golden().case("c130 canvases");
        let seed = head["input"]["seed"].as_u64().unwrap() as u32;
        let at: Vec<u64> = head["output"]["randomAt"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
        let mut used = 0;
        calls += check(
            "c130",
            c.canvas_names(),
            &mut |i, n| {
                // Math.random as it stood when the JS made this canvas
                let mut g = Mulberry32::new(seed);
                for _ in 0..at.get(i).copied().unwrap_or(0) {
                    g.next_f64();
                }
                let mut k = 0;
                let t = c.draw_canvas_with(n, &stub, &mut || {
                    k += 1;
                    g.next_f64()
                });
                used += k;
                t
            },
            &mut acc,
        );
        println!("c130: {used} random numbers drawn by the decals");
        assert_eq!(used, 960, "40 flecks x 3 per stencil (7), 30 scuffs x 4");
        // the program's own draw: a fixed generator per canvas, the same calls but the flecks
        let a = c.draw_canvas("marines", &stub).unwrap();
        assert_eq!(a, c.draw_canvas("marines", &stub).unwrap(), "the program's flecks are the same every run");
        assert_eq!(a.ops.len(), golden().case("c130 marines")["output"]["ops"].as_array().unwrap().len());
    }
    let s = build_sr71_model("17964");
    calls += check("sr71", s.canvas_names(), &mut |_, n| s.draw_canvas(n, &stub), &mut acc);
    let sh = build_shrike_model();
    calls += check("shrike", sh.canvas_names(), &mut |_, n| sh.draw_canvas(n, &stub), &mut acc);
    let re = build_reaper_model();
    calls += check("reaper", re.canvas_names(), &mut |_, n| re.draw_canvas(n, &stub), &mut acc);
    let sa = build_shahed_model();
    calls += check("shahed", sa.canvas_names(), &mut |_, n| sa.draw_canvas(n, &stub), &mut acc);
    println!("{calls} calls in all");
    assert!(acc.report());
}
