//! ngc-air's F-14A TOMCAT against the JS: native/golden/air/tomcatfm.json (exporter tools/golden/air/tomcatfm.mjs).
//! Every record is ONE frame step from a recorded JS state (compressor-stall dice included).
//! `cargo test -p ngc-air --test tomcat_golden -- --nocapture`

mod common;

use ngc_air::tomcat::{TAB, cadc_sweep, create_tomcat_sim, get_k, loadout, wing_tip};
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

#[test]
fn pure_functions_match() {
    let g = Golden::load("air/tomcatfm.json");
    let c = g.case("pure");
    let (inp, out) = (&c["input"], &c["output"]);
    let ms = f64s(&inp["mach"]);
    let got: Vec<f64> = ms.iter().map(|&m| cadc_sweep(m)).collect();
    compare("cadcSweep", &got, &f64s(&out["cadc"]), Tol::EXACT).assert_ok();
    let sws = f64s(&inp["sweeps"]);
    let (mut got, mut want) = (vec![], vec![]);
    for (i, &s) in sws.iter().enumerate() {
        got.extend(wing_tip(s, -1.0));
        want.extend(f64s(&out["tipL"][i]));
        got.extend(wing_tip(s, 1.0));
        want.extend(f64s(&out["tipR"][i]));
    }
    compare("wingTip", &got, &want, Tol::DEFAULT).assert_ok();
    // aeroAt for a sweep and vane, from a fresh cache
    let (mut got, mut want) = (vec![], vec![]);
    for k in out["aeroAt"].as_array().unwrap() {
        let mut a = create_tomcat_sim(9.0, None, None);
        let tc = a.tc.as_mut().unwrap();
        tc.sweep = f64_of(&k["sw"]);
        tc.vane = f64_of(&k["vane"]);
        let kk = ngc_air::tomcat::aero_at(&mut a);
        for (name, _) in TAB.iter() {
            got.push(get_k(&kk, name));
            want.push(f64_of(&k["K"][*name]));
        }
        for (name, v) in [("CL0", kk.CL0), ("CNDA_A", kk.CNDA_A), ("CMQ", kk.CMQ), ("CYB", kk.CYB)] {
            got.push(v);
            want.push(f64_of(&k["K"][name]));
        }
    }
    compare("aeroAt (sweep tables, spoiler lock-out, vanes)", &got, &want, Tol::EXACT).assert_ok();
    for (name, list) in out["loadouts"].as_object().unwrap() {
        let l = loadout(name);
        let w: Vec<(String, String, bool)> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|s: &Value| {
                (s["w"].as_str().unwrap().into(), s["st"].as_str().unwrap().into(), s["on"].as_bool().unwrap())
            })
            .collect();
        let gl: Vec<(String, String, bool)> = l.iter().map(|s| (s.w.to_string(), s.st.clone(), s.on)).collect();
        assert_eq!(gl, w, "loadout {name}");
    }
}

#[test]
fn one_step_from_every_recorded_state() {
    common::replay("air/tomcatfm.json", "tomcat one-step states", |g| create_tomcat_sim(g, None, None));
}
