//! heli-edge1: the behaviour harness's claims pinned (examples/edge, the same code; findings/native-heli-edge.md).
//! (1) The options' source values are the JS's, so the exact port's path is unchanged (the goldens prove the
//! arithmetic). (2) The slip fault is in the exact port and `AssistTune::NATIVE` cures it at 60 / 80 / 100 kt.
//! (3) `Tune::autorotation_fit` meets TM Fig 9-2.1 from 50 to 80 kt; (4) both hover-damping candidates sit inside
//! Heffley's +-30 %.
#[path = "../examples/edge/form.rs"]
#[allow(dead_code)]
mod form;
#[allow(unused_imports)]
mod hueypilot;
#[path = "../examples/edge/uh1h.rs"]
#[allow(dead_code)]
mod uh1h;

use ngc_air::heli::{AssistTune, HeliInput};
use ngc_air::huey::{HoverDamping, Tune};

fn rows(only: &str) -> Vec<form::Row> {
    let only = vec![only.to_string()];
    form::fly(&uh1h::cases(), Some(&only), uh1h::run, |_, _, _, _| {})
}
fn get<'a>(rows: &'a [form::Row], id: &str, opt: &str) -> &'a form::Row {
    rows.iter().find(|r| r.id == id && r.option == opt).unwrap_or_else(|| panic!("no row {id} {opt}"))
}

#[test]
fn source_values_are_the_js() {
    let t = Tune::source();
    assert_eq!((t.d3_fwd, t.ind_k, t.prof_mu, t.h_cd, t.acc_q), (1.0, 1.12, 4.65, 0.0087, 300.0));
    assert_eq!((t.flap_p, t.flap_q, t.roll_damp, t.yaw_damp, t.yaw_base), (0.62, 0.62, 600.0, 2600.0, 0.4));
    assert_eq!(t.ret_lam, 1.0);
    assert_eq!(t.hover_damping(HoverDamping::Source), t);
    let n = Tune::native(ngc_air::huey::Air::isa(0.0, 15.0));
    assert_eq!((n.d3_fwd, n.prof_mu, n.flap_p, n.yaw_damp), (1.0, 4.65, 0.62, 2600.0));
    assert_eq!(HeliInput::new().assist_tune, AssistTune::SOURCE);
    assert_eq!(AssistTune::default(), AssistTune::SOURCE);
}

#[test]
fn slip_fault_and_cure() {
    let r = rows("slip");
    for kt in ["60", "80", "100"] {
        let beta = |o| get(&r, &format!("slip.turn.{kt}.beta"), o);
        let htd = |o| get(&r, &format!("slip.turn.{kt}.htd"), o);
        // the fault: the exact port skids (60 kt 33 deg, 80 kt 13, 100 kt 7)
        assert!(beta("port").vals.iter().all(|v| *v > 5.0), "{kt}: {:?}", beta("port").vals);
        // the cure, at every rate
        assert_eq!(beta("+assist").verdict(), "met", "{kt}: {:?}", beta("+assist").vals);
        assert_eq!(htd("+assist").verdict(), "met", "{kt}: {:?}", htd("+assist").vals);
        assert_eq!(get(&r, &format!("slip.bank.{kt}.after"), "+assist").verdict(), "met");
        assert_eq!(get(&r, &format!("slip.hold.{kt}.after"), "+assist").verdict(), "met");
    }
}

#[test]
fn autorotation_fit() {
    let r = rows("auto");
    for kt in ["50", "59", "70", "80"] {
        let row = get(&r, &format!("auto.{kt}.rod"), "+auto");
        assert_eq!(row.verdict(), "met", "{kt}: {:?}", row.vals);
    }
    // not met at 94 and 100 kt (11 % and 14 % heavy): findings, "The autorotation"
    let r94 = get(&r, "auto.94.rod", "+auto").vals[0];
    assert!(r94 > 2062.0 * 1.05 && r94 < 2062.0 * 1.15, "{r94}");
    let g = get(&r, "auto.94.glide", "+auto").vals[0];
    assert!(g > 4.1 && g < 4.3, "{g}");
}

#[test]
fn hover_damping_candidates() {
    let r = rows("deriv.h");
    for d in ["Lp", "Mq", "Nr"] {
        assert_eq!(get(&r, &format!("deriv.h.{d}"), "port").verdict(), "NOT");
        assert_eq!(get(&r, &format!("deriv.h.{d}"), "+dampE").verdict(), "met");
        assert_eq!(get(&r, &format!("deriv.h.{d}"), "+dampH").verdict(), "met");
    }
}
