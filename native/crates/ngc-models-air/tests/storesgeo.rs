//! storesgeo.js (the Hornet's AIM-9L and Mk 82) against tools/golden/models/storesgeo.mjs: every part's geometry and
//! paint key, and the constants.

mod common;

use common::{GeoTally, check_geometry_full};
use ngc_golden::{Golden, f64s};
use ngc_models_air::storesgeo::{Aim9l, Mk82, aim9l_parts, mk82_parts};

#[test]
fn stores_against_the_js() {
    let g = Golden::load("models/storesgeo.json");
    let mut t = GeoTally::default();
    for (case, parts) in [("aim9l", aim9l_parts()), ("mk82", mk82_parts())] {
        let w = g.case(case)["output"]["parts"].as_array().unwrap();
        assert_eq!(parts.len(), w.len(), "{case}: parts");
        for (i, ((geo, key), wp)) in parts.iter().zip(w).enumerate() {
            assert_eq!(*key, wp["key"].as_str().unwrap(), "{case}#{i}: key");
            check_geometry_full(&format!("{case}#{i} {key}"), geo, &wp["geo"], &mut t);
        }
    }
    let a = &g.case("aim9l")["output"]["consts"];
    assert_eq!(
        [Aim9l::L, Aim9l::R, Aim9l::SPAN, Aim9l::CANARD_SPAN].to_vec(),
        ["L", "R", "SPAN", "CANARD_SPAN"].map(|k| a[k].as_f64().unwrap()).to_vec()
    );
    let b = &g.case("mk82")["output"]["consts"];
    assert_eq!(
        [Mk82::L, Mk82::R, Mk82::FIN_SPAN].to_vec(),
        ["L", "R", "FIN_SPAN"].map(|k| b[k].as_f64().unwrap()).to_vec()
    );
    assert_eq!(Mk82::LUGS.to_vec(), f64s(&b["LUGS"]));
    println!("{}", t.summary("stores"));
}
