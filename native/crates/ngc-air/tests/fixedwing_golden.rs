//! ngc-air's dropship fixed-wing model against the JS: native/golden/air/fixedwing.json (exporter
//! tools/golden/air/fixedwing.mjs). One `step` from every recorded state; every recorded autopilot call.
//! `cargo test -p ngc-air --test fixedwing_golden -- --nocapture`

use ngc_air::fixedwing::{Ap, PlaneCtl, PlaneSim};
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
fn load(s: &Value) -> PlaneSim {
    let q = f64s(&s["q"]);
    PlaneSim {
        p: v3(&s["p"]),
        v: v3(&s["v"]),
        q: Quaternion::new(q[0], q[1], q[2], q[3]),
        w: v3(&s["w"]),
        thr: f64_of(&s["thr"]),
        engines: f64_of(&s["engines"]),
        vv: f64_of(&s["V"]),
        alpha: f64_of(&s["alpha"]),
        beta: f64_of(&s["beta"]),
        stall: s["stall"].as_bool().unwrap(),
        ap: Ap { i: f64_of(&s["ap"]["I"]), it: f64_of(&s["ap"]["It"]) },
    }
}
fn nums(s: &PlaneSim) -> Vec<f64> {
    vec![
        s.p.x, s.p.y, s.p.z, s.v.x, s.v.y, s.v.z, s.q.x, s.q.y, s.q.z, s.q.w, s.w.x, s.w.y, s.w.z, s.thr, s.vv,
        s.alpha, s.beta, s.ap.i, s.ap.it,
    ]
}
fn ctl(c: &Value) -> PlaneCtl {
    PlaneCtl {
        roll: f64_of(&c["roll"]),
        pitch: f64_of(&c["pitch"]),
        yaw: f64_of(&c["yaw"]),
        thr: f64_of(&c["thr"]),
        wobble: if c["wobble"].is_null() { None } else { Some(f64_of(&c["wobble"])) },
    }
}

#[test]
fn every_recorded_step_and_autopilot_call() {
    let g = Golden::load("air/fixedwing.json");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let (mut n, mut stalls) = (0, 0);
    for case in g.cases() {
        let dt = f64_of(&case["input"]["dt"]);
        for st in case["steps"].as_array().unwrap() {
            n += 1;
            let mut s = load(&st["before"]);
            s.step(dt, &ctl(&st["ctl"]));
            let w = load(&st["after"]);
            assert_eq!(s.stall, w.stall);
            stalls += s.stall as usize;
            got.extend(nums(&s));
            want.extend(nums(&w));
        }
        for c in case["ap"].as_array().unwrap() {
            n += 1;
            let mut s = load(&c["before"]);
            let a = f64s(&c["args"]);
            let o = s.autopilot(a[0], a[1], a[2], a[3], a[4]);
            let w = ctl(&c["out"]);
            got.extend([o.roll, o.pitch, o.yaw, o.thr, s.ap.i, s.ap.it]);
            want.extend([w.roll, w.pitch, w.yaw, w.thr, f64_of(&c["ap"]["I"]), f64_of(&c["ap"]["It"])]);
        }
    }
    println!("{n} records ({stalls} stalled steps)");
    compare("fixedwing steps and autopilot", &got, &want, Tol::DEFAULT).assert_ok();
}
