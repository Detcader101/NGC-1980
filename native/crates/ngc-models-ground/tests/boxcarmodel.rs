//! boxcarmodel.js against tools/golden/models/ground-boxcarmodel.mjs: the placeholder test car's build, its animation in
//! sequence, its materials.

mod common;

use common::{Count, check_build_case, check_materials_case, check_state, totals};
use ngc_golden::{Golden, Value};
use ngc_models_ground::boxcarmodel::{BOXCAR, BoxcarLook, build_boxcar_mesh};

#[test]
fn boxcar_against_the_js() {
    let g = Golden::load("models/ground-boxcarmodel.json");
    let mut api = build_boxcar_mesh(BOXCAR);
    let b = &g.case("build")["output"];
    let d = &b["BOXCAR"];
    for (k, v) in [
        ("L", BOXCAR.l),
        ("W", BOXCAR.w),
        ("H", BOXCAR.h),
        ("WB", BOXCAR.wb),
        ("TRACK", BOXCAR.track),
        ("RIDE", BOXCAR.ride),
    ] {
        assert_eq!(v, d[k].as_f64().unwrap(), "BOXCAR.{k}");
    }
    let (mut pairing, _) = check_build_case("boxcar build", &mut api.model, b, &[]);
    println!("boxcar totals: {}", totals(&api.model, &[]));
    let mut c = Count::default();
    for k in 0.. {
        let Some(case) = g.cases().find(|x| x["name"] == format!("anim-{k}")) else { break };
        let i = &case["input"];
        let s = &i["s"];
        let o = &i["opts"];
        let ob = |k: &str| o.get(k).and_then(Value::as_bool).unwrap_or(false);
        api.animate(
            &BoxcarLook {
                v: s["v"].as_f64().unwrap(),
                steer: s["steer"].as_f64().unwrap(),
                sunk: s["sunk"].as_bool().unwrap(),
                water: s["water"].as_f64().unwrap(),
                driver_in: ob("driverIn"),
                first_person: ob("firstPerson"),
            },
            i["dt"].as_f64().unwrap(),
        );
        check_state(&format!("boxcar anim-{k}"), &mut api.model, &case["output"], &mut pairing, &mut c);
    }
    println!("boxcar animation: {}", c.share());
    check_materials_case("boxcar", &api.model, &pairing, &g.case("materials")["output"], &[]);
}
