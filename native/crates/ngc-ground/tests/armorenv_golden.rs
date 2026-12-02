//! armorenv.js against the JS: native/golden/ground/armorenv.json (exporter: tools/golden/ground/armorenv.mjs).

use ngc_core::jsmath;
use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_ground::armor::armorenv::ArmorEnv;
use ngc_ground::armor::trackfm::{TrackEnv, soils};

#[test]
fn armorenv_golden() {
    let g = Golden::load("ground/armorenv.json");
    let c = g.case("grid");
    let h = |x: f64, z: f64| {
        let r = jsmath::hypot2(x, z);
        75.0 * jsmath::max(-0.3, 1.0 - jsmath::pow(r / 700.0, 2.0))
            + 30.0 * jsmath::max(0.0, jsmath::sin(x * 0.01)) * (if r < 300.0 { 1.0 } else { 0.0 })
            - 8.0
            + 3.0 * jsmath::sin(z * 0.03)
    };
    let mut env = ArmorEnv::new(Box::new(h));
    env.paved = Some(Box::new(|x, z| (x - 100.0).abs() < 20.0 && z.abs() < 20.0));
    env.forest = Some(Box::new(|_x, z| z > 300.0 && z < 400.0));
    let mut acc = Acc::new("armorenv.js surface / water on a grid", Tol::DEFAULT);
    let names = soils();
    for (i, p) in c["input"]["pts"].as_array().unwrap().iter().enumerate() {
        let (x, z) = (f64_of(&p[0]), f64_of(&p[1]));
        acc.eq(names[env.surface(x, z)].id, c["output"]["surface"][i].as_str().unwrap(), || format!("surface {x} {z}"));
        let w = env.water(x, z).unwrap();
        let want = &c["output"]["water"][i];
        acc.num(
            if w == f64::NEG_INFINITY { f64::NAN } else { w },
            if want.is_null() { f64::NAN } else { f64_of(want) },
            || format!("water {x} {z}"),
        );
    }
    assert!(acc.report());
}
