//! armordriver.js against the JS: native/golden/ground/armordriver.json (exporter: tools/golden/ground/armordriver.mjs).
//! One D.update from each recorded state.
#![recursion_limit = "512"]

mod common;

use common::armor::{name, spec_of};
use common::{compare_tree, v3};
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_ground::armor::armordriver::{DriverOpts, Jam, TrackDriver};
use ngc_ground::armor::testground::TestGround;
use ngc_ground::armor::trackfm::{Quat, TrackSim, quat_to_mat};
use serde_json::json;
use std::rc::Rc;

fn num(v: &Value) -> f64 {
    match v {
        Value::String(s) if s == "inf" => f64::INFINITY,
        Value::Null => f64::NAN,
        _ => f64_of(v),
    }
}
fn jn(x: f64) -> Value {
    if x.is_nan() {
        Value::Null
    } else if x == f64::INFINITY {
        Value::from("inf")
    } else {
        Value::from(x)
    }
}
fn d_json(d: &TrackDriver) -> Value {
    json!({
        "state": d.state, "i": d.i, "speed": d.speed, "arrive": d.arrive, "loop": d.loop_, "dist": d.dist, "err": d.err, "ve": d.ve, "stuckT": d.stuck_t,
        "backT": d.back_t, "tries": d.tries, "rev": d.rev, "off": d.off, "jams": d.jams, "halt": d.halt, "progT": d.prog_t, "best": jn(d.best), "low": d.low,
        "jamTogo": d.jam_togo, "backD": jn(d.back_d), "backSteer": jn(d.back_steer), "avoiding": d.avoiding, "avoidT": jn(d.avoid_t),
        "route": d.route, "jam": d.jam.as_ref().map(|j| json!({ "id": j.id, "x": j.x, "z": j.z, "r": j.r, "side": j.side, "t": j.t, "d": j.d })),
        "backFrom": d.back_from, "inp": { "throttle": d.inp.throttle, "brake": d.inp.brake, "steer": d.inp.steer, "range": d.inp.range, "park": d.inp.park },
    })
}

#[test]
fn armordriver_golden() {
    let g = Golden::load("ground/armordriver.json");
    let mut acc = Acc::new("armordriver.js update (one from each recorded state)", Tol::DEFAULT);
    let mut n = 0;
    for c in g.cases() {
        let cname = c["name"].as_str().unwrap();
        let veh = c["input"]["veh"].as_str().unwrap();
        let o = &c["input"]["opt"];
        for (i, r) in c["steps"].as_array().unwrap().iter().enumerate() {
            let mut fm = TrackSim::new(Rc::new(spec_of(veh)), None);
            let f = &r["before"]["fm"];
            fm.pos = v3(&f["pos"]);
            let q = f64s(&f["q"]);
            fm.q = Quat { x: q[0], y: q[1], z: q[2], w: q[3] };
            fm.r = quat_to_mat(&fm.q);
            fm.out.fwd = f64_of(&f["fwd"]);
            fm.out.pitch = f64_of(&f["pitch"]);
            fm.out.yaw_rate = f64_of(&f["yawRate"]);
            fm.out.heading = f64_of(&f["heading"]);
            fm.eng.running = f["running"].as_bool().unwrap();
            let mut d = TrackDriver::new(
                &fm,
                DriverOpts { pivot: o["pivot"].as_bool(), push: o["push"].as_f64(), ..DriverOpts::default() },
            );
            let s = &r["before"]["d"];
            d.state = name(s["state"].as_str().unwrap());
            d.i = f64_of(&s["i"]) as usize;
            d.speed = num(&s["speed"]);
            d.arrive = num(&s["arrive"]);
            d.loop_ = s["loop"].as_bool().unwrap();
            d.dist = num(&s["dist"]);
            d.err = num(&s["err"]);
            d.ve = num(&s["ve"]);
            d.stuck_t = num(&s["stuckT"]);
            d.back_t = num(&s["backT"]);
            d.tries = num(&s["tries"]);
            d.rev = num(&s["rev"]);
            d.off = num(&s["off"]);
            d.jams = num(&s["jams"]);
            d.halt = s["halt"].as_bool().unwrap();
            d.prog_t = num(&s["progT"]);
            d.best = num(&s["best"]);
            d.low = s["low"].as_bool();
            d.jam_togo = s["jamTogo"].as_f64();
            d.back_d = num(&s["backD"]);
            d.back_steer = num(&s["backSteer"]);
            d.avoiding = s["avoiding"].as_str().map(|x| x.to_string());
            d.avoid_t = num(&s["avoidT"]);
            d.route = s["route"].as_array().map(|a| a.iter().map(|p| [f64_of(&p[0]), f64_of(&p[1])]).collect());
            d.jam = if s["jam"].is_null() {
                None
            } else {
                let j = &s["jam"];
                Some(Jam {
                    id: j["id"].as_str().unwrap().into(),
                    x: num(&j["x"]),
                    z: num(&j["z"]),
                    r: num(&j["r"]),
                    side: num(&j["side"]),
                    t: num(&j["t"]),
                    d: num(&j["d"]),
                })
            };
            d.back_from = s["backFrom"].as_array().map(|a| [f64_of(&a[0]), f64_of(&a[1])]);
            if s["revFrom"].is_array() {
                d.rev_from = v3(&s["revFrom"]);
            }
            let ip = &s["inp"];
            d.inp.throttle = f64_of(&ip["throttle"]);
            d.inp.brake = f64_of(&ip["brake"]);
            d.inp.steer = f64_of(&ip["steer"]);
            d.inp.range = name(ip["range"].as_str().unwrap());
            d.inp.park = ip["park"].as_bool().unwrap();
            let mut env = TestGround::new();
            let out = d.update(&fm, Some(&mut env), 1.0 / 60.0);
            let at = format!("{cname}#{i}");
            compare_tree(
                &mut acc,
                &json!({ "throttle": out.throttle, "brake": out.brake, "steer": out.steer, "range": out.range, "park": out.park }),
                &r["out"],
                &at,
                &[],
            );
            let mut want = r["after"].clone();
            want.as_object_mut().unwrap().remove("revFrom");
            compare_tree(&mut acc, &d_json(&d), &want, &format!("{at}.after"), &[]);
            n += 1;
        }
    }
    println!("{n} updates");
    assert!(acc.report());
}
