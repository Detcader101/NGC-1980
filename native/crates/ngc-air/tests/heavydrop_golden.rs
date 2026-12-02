//! ngc-air's C-130 heavy drop against the JS: native/golden/air/heavydrop.json (exporter tools/golden/air/heavydrop.mjs).
//! One load-flight step from every recorded state; whole drops; the pure functions.
//! `cargo test -p ngc-air --test heavydrop_golden -- --nocapture`

use ngc_air::airlift::heavydrop::{
    DropPhase, LoadFlight, c130_check, drag_area, landing_outcome, open_frac, rigging, simulate_drop,
};
use ngc_core::jsmath as m;
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

fn phase(s: &str) -> DropPhase {
    match s {
        "ext" => DropPhase::Ext,
        "reefed" => DropPhase::Reefed,
        "disreef" => DropPhase::Disreef,
        "canopy" => DropPhase::Canopy,
        "down" => DropPhase::Down,
        o => panic!("{o}"),
    }
}
fn load(l: &mut LoadFlight, s: &Value) {
    let a = |k: &str| {
        let v = f64s(&s[k]);
        [v[0], v[1], v[2]]
    };
    l.p = a("p");
    l.v = a("v");
    l.t = f64_of(&s["t"]);
    l.g = f64_of(&s["g"]);
    l.g_max = f64_of(&s["gMax"]);
    l.phase = phase(s["phase"].as_str().unwrap());
    l.landed = s["landed"].as_bool().unwrap();
    l.vz_land = f64_of(&s["vzLand"]);
    l.swing = f64_of(&s["swing"]);
    l.swing_v = f64_of(&s["swingV"]);
}
fn nums(l: &LoadFlight) -> Vec<f64> {
    let mut v = l.p.to_vec();
    v.extend(l.v);
    v.extend([l.t, l.g, l.g_max, l.vz_land, l.swing, l.swing_v]);
    v
}

#[test]
fn every_recorded_step_and_the_pure_functions() {
    let g = Golden::load("air/heavydrop.json");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let mut n = 0;
    for case in g.cases() {
        let Some(steps) = case["steps"].as_array() else { continue };
        let inp = &case["input"];
        let r = rigging(inp["type"].as_str().unwrap()).unwrap();
        let w = f64s(&inp["wind"]);
        let hill = inp["ground"] == "hill";
        let ground = move |x: f64, z: f64| {
            if hill { 30.0 * m::exp(-((x - 40.0) * (x - 40.0) + (z + 300.0) * (z + 300.0)) / 20000.0) } else { 0.0 }
        };
        for st in steps {
            n += 1;
            let mut l = LoadFlight::new(r, [0.0; 3], [0.0; 3], [w[0], w[1]], f64_of(&inp["streamers"]));
            load(&mut l, &st["before"]);
            l.step(f64_of(&st["h"]), &ground);
            let mut wl = l.clone();
            load(&mut wl, &st["after"]);
            assert_eq!((l.phase, l.landed), (wl.phase, wl.landed));
            got.extend(nums(&l));
            want.extend(nums(&wl));
        }
    }
    let o = &g.case("pure")["output"];
    for r in o["rigging"].as_array().unwrap() {
        let rr = rigging(r[0].as_str().unwrap()).unwrap();
        got.extend([rr.rigged, rr.ext_cds, rr.main_cds]);
        want.extend([f64_of(&r[1]), f64_of(&r[2]), f64_of(&r[3])]);
    }
    for r in o["c130Check"].as_array().unwrap() {
        assert_eq!(c130_check(r[0].as_str().unwrap()), r[1].as_str().unwrap());
    }
    for r in o["openFrac"].as_array().unwrap() {
        got.push(open_frac(f64_of(&r[0])));
        want.push(f64_of(&r[1]));
    }
    for r in o["dragArea"].as_array().unwrap() {
        got.push(drag_area(&rigging(r[0].as_str().unwrap()).unwrap(), f64_of(&r[2]), f64_of(&r[1])));
        want.push(f64_of(&r[3]));
    }
    for r in o["drops"].as_array().unwrap() {
        let w = f64s(&r[1]);
        let d = simulate_drop(
            &rigging(r[0].as_str().unwrap()).unwrap(),
            [0.0, 0.0, -60.0],
            335.0,
            [w[0], w[1]],
            f64_of(&r[2]),
            1.0 / 120.0,
        );
        got.extend([d.vz, d.vz_land, d.g_max, d.t, d.land[0], d.land[1], d.drift, d.throw]);
        want.extend((3..11).map(|i| f64_of(&r[i])));
    }
    for r in o["outcome"].as_array().unwrap() {
        let out = landing_outcome(f64_of(&r[0]), f64_of(&r[1]), r[2].as_bool().unwrap(), f64_of(&r[3]));
        let w = &r[4];
        assert_eq!(
            (out.ok, out.lost, out.why),
            (w["ok"].as_bool().unwrap(), w["lost"].as_bool().unwrap(), w["why"].as_str().unwrap())
        );
        got.push(out.damage);
        want.push(f64_of(&w["damage"]));
    }
    println!("{n} load-flight steps");
    compare("heavy drop (steps, drops, pure)", &got, &want, Tol::DEFAULT).assert_ok();
}
