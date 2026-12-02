//! ngc-air's parametric airframe flying the HORNET against the JS: native/golden/air/jetfm.json
//! (exporter tools/golden/air/jetfm.mjs). Every record is ONE frame step from a recorded JS state.
//! `cargo test -p ngc-air --test jet_golden -- --nocapture`

mod common;

use ngc_air::airframe::{Carrier, Cfg, DECKOPS, land_frame, land_to_ship, rho_at, sas_gearing};
use ngc_air::jet::{create_jet_sim, hornet_coeffs};
use ngc_golden::{Golden, Tol, compare, f64_of, f64s};

#[test]
fn aero_coeffs_match() {
    let g = Golden::load("air/jetfm.json");
    let c = g.case("aeroCoeffs");
    let (mut cl, mut cd, mut cy, mut sep) = (vec![], vec![], vec![], vec![]);
    for p in c["input"]["pts"].as_array().unwrap() {
        let k = &p["cfg"];
        let cfg = Cfg {
            flap: f64_of(&k["flap"]),
            lef: f64_of(&k["lef"]),
            gear: f64_of(&k["gear"]),
            brake: f64_of(&k["brake"]),
            stab: f64_of(&k["stab"]),
            rud: f64_of(&k["rud"]),
            stores: f64_of(&k["stores"]),
        };
        let o = hornet_coeffs(f64_of(&p["a"]), f64_of(&p["b"]), f64_of(&p["M"]), &cfg);
        cl.push(o.cl);
        cd.push(o.cd);
        cy.push(o.cy);
        sep.push(o.sep);
    }
    let out = &c["output"];
    compare("aeroCoeffs CL", &cl, &f64s(&out["CL"]), Tol::DEFAULT).assert_ok();
    compare("aeroCoeffs CD", &cd, &f64s(&out["CD"]), Tol::DEFAULT).assert_ok();
    compare("aeroCoeffs CY", &cy, &f64s(&out["CY"]), Tol::EXACT).assert_ok();
    compare("aeroCoeffs sep", &sep, &f64s(&out["sep"]), Tol::EXACT).assert_ok();
}

#[test]
fn pure_functions_match() {
    let g = Golden::load("air/jetfm.json");
    let c = g.case("pure");
    let (inp, out) = (&c["input"], &c["output"]);
    let rho: Vec<f64> = f64s(&inp["h"]).into_iter().map(rho_at).collect();
    compare("rhoAt", &rho, &f64s(&out["rho"]), Tol::DEFAULT).assert_ok();
    let qbs = f64s(&inp["qb"]);
    let ge: Vec<f64> = qbs.iter().map(|&q| sas_gearing(8500.0, 0.75, 0.12, q)).collect();
    compare("sasGearing", &ge, &f64s(&out["gearing"]), Tol::DEFAULT).assert_ok();
    let ge1: Vec<f64> = qbs.iter().map(|&q| sas_gearing(8500.0, 1.0, 0.12, q)).collect();
    compare("sasGearing (gexp ?? 1)", &ge1, &f64s(&out["gearing1"]), Tol::EXACT).assert_ok();
    let (mut got, mut want) = (vec![], vec![]);
    for (cv, w) in inp["carriers"].as_array().unwrap().iter().zip(out["landFrame"].as_array().unwrap()) {
        let c = Carrier {
            x: f64_of(&cv["x"]),
            z: f64_of(&cv["z"]),
            yaw: f64_of(&cv["yaw"]),
            deck: f64_of(&cv["deck"]),
            deck_at: None,
            att: None,
            land_ang: common::opt(&cv["landAng"]),
        };
        let o = land_frame(c, &DECKOPS);
        got.extend([o.x, o.z, o.yaw]);
        want.extend(f64s(w));
    }
    for (uv, w) in inp["uv"].as_array().unwrap().iter().zip(out["landToShip"].as_array().unwrap()) {
        let uv = f64s(uv);
        got.extend(land_to_ship(uv[0], uv[1], &DECKOPS));
        want.extend(f64s(w));
    }
    compare("landFrame / landToShip", &got, &want, Tol::DEFAULT).assert_ok();
}

#[test]
fn one_step_from_every_recorded_state() {
    common::replay("air/jetfm.json", "hornet one-step states", create_jet_sim);
}
