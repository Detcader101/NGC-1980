//! The commander's AI wingman against the JS: native/golden/war/wingman.json (tools/golden/war/wingman.mjs): the state
//! createWingman picks for each jet in each situation, the flight director it leaves, what createPilot writes on the
//! jet, and recall() from there.
mod common;

use common::Acc;
use common::runaway::f;
use ngc_air::airframe::{Carrier, Env};
use ngc_air::jet::create_jet_sim;
use ngc_air::tomcat::create_tomcat_sim;
use ngc_golden::{Golden, Tol, Value};
use ngc_war::wingman::{create_wingman, recall};
use serde_json::json;

#[test]
fn wingman_matches() {
    let g = Golden::load("war/wingman.json");
    let mut acc = Acc::new("createWingman / recall", Tol::EXACT);
    for c in g.cases() {
        let i = &c["input"];
        let kind = i["kind"].as_str().unwrap();
        let mut a = if kind == "HORNET" { create_jet_sim(9.0) } else { create_tomcat_sim(9.0, None, None) };
        let r = &i["reset"];
        a.reset(100.0, 2.0, -50.0, 0.4, true, r["airborne"].as_bool().unwrap(), f(&r["speed"]), f(&r["alt"]));
        a.gear_cmd = f(&i["gearCmd"]);
        a.hook_cmd = f(&i["hookCmd"]);
        if i["cat"].as_bool() == Some(true) {
            // on the ALBATROSS's catapult (the exporter's deck: x 120, z -40, yaw 0.3, 8 m)
            let ground = |_: f64, _: f64| 0.0;
            let carrier =
                || Some(Carrier { x: 120.0, z: -40.0, yaw: 0.3, deck: 8.0, deck_at: None, att: None, land_ang: None });
            let env = Env { ground_y: &ground, water: None, surf_vel: None, carrier: Some(&carrier), mods: None };
            assert!(a.attach_cat(&env), "attachCat refused");
        }
        acc.eq(a.cat.is_some(), i["onCat"].as_bool().unwrap_or(false), || format!("{} on the catapult", c["name"]));
        acc.eq(a.on_ground, i["onGround"].as_bool().unwrap(), || format!("{} onGround", c["name"]));
        acc.num(a.pos.y, f(&i["posY"]), || format!("{} pos.y", c["name"]));
        let mut p = create_wingman(&mut a, kind, &format!("{kind} 1"));
        let st = |p: &ngc_air::pilot::Pilot, a: &ngc_air::airframe::Airframe| -> Value {
            json!({ "state": p.state.as_str(), "stateT": p.state_t, "thr": p.fd.thr, "ti": p.fd.ti, "brakeCmd": a.brake_cmd,
                "landX": a.land_x, "catX": a.cat_x, "msg": null })
        };
        common::jsoncmp::cmp(&mut acc, &st(&p, &a), &c["output"]["made"], &format!("{} made", c["name"]));
        recall(&mut p, &mut a);
        common::jsoncmp::cmp(&mut acc, &st(&p, &a), &c["output"]["recalled"], &format!("{} recalled", c["name"]));
    }
    assert!(acc.report());
}
