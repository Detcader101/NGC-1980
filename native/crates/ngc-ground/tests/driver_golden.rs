//! driver.js against the JS: native/golden/ground/driver.json (exporter: tools/golden/ground/driver.mjs).
//! One call (driver.update, aiInput, the unsticker, the follower) from each recorded state.
#![recursion_limit = "512"]

mod common;

use common::*;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_ground::wheeled::driver::{
    Driver, Follower, FollowerOpts, Input, Mode, Unstick, UnstickState, Waypoint, ai_input,
};
use ngc_ground::wheeled::spec;
use ngc_ground::wheeled::vehiclefm::{Ctl, SimOpts, VehicleSim, seeded_rnd};
use serde_json::json;
use std::rc::Rc;

fn sim_of(id: &str, v: &Value) -> VehicleSim {
    let mut s = VehicleSim::new(Rc::new(spec::by_id(id)), SimOpts::default(), seeded_rnd(1));
    let n = |k: &str| f64_of(&v[k]);
    s.speed = n("speed");
    s.eng.rpm = n("rpm");
    s.eng.running = v["running"].as_bool().unwrap();
    s.solver.w[1] = n("w1");
    s.range = range_of(&v["range"]).unwrap();
    s.mass_now = n("massNow");
    s.pitch = n("pitch");
    s.gear = n("gear") as i32;
    s.fwd = v["fwd"].as_bool().unwrap();
    s.pos = v3(&v["pos"]);
    s.fwdv = v3(&v["fwdv"]);
    s.t = n("t");
    for (i, w) in v["wheels"].as_array().unwrap().iter().enumerate() {
        s.wheels[i].contact = w["contact"].as_bool().unwrap();
        s.wheels[i].ts.kappa = f64_of(&w["kappa"]);
    }
    s
}
fn input_of(v: &Value) -> Input {
    let n = |k: &str| if v[k].is_number() { f64_of(&v[k]) } else { 0.0 };
    let ob = |k: &str| v[k].as_bool();
    Input {
        throttle: n("throttle"),
        brake: n("brake"),
        steer: n("steer"),
        steer_abs: v["steerAbs"].as_bool().unwrap_or(false),
        handbrake: n("handbrake"),
        clutch: n("clutch"),
        shift_up: v["shiftUp"].as_bool().unwrap_or(false),
        shift_down: v["shiftDown"].as_bool().unwrap_or(false),
        gear: v["gear"].as_f64(),
        range: range_of(&v["range"]),
        fwd: ob("fwd"),
        lock: ob("lock"),
        ignition: ob("ignition"),
        starter: ob("starter"),
        horn: ob("horn"),
        kit: ob("kit"),
    }
}
fn ctl_json(c: &Ctl) -> Value {
    json!({ "throttle": c.throttle, "brake": c.brake, "clutch": c.clutch, "steer": c.steer, "handbrake": c.handbrake, "gear": c.gear,
        "range": c.range.map(|r| r.name()), "fwd": c.fwd, "lock": c.lock, "ignition": c.ignition, "starter": c.starter, "horn": c.horn, "kit": c.kit })
}
fn d_json(d: &Driver) -> Value {
    json!({ "ctl": ctl_json(&d.ctl), "steer": d.steer, "shift": d.shift, "shiftTo": d.shift_to, "lastShift": d.last_shift, "reverse": d.reverse,
        "revHold": d.rev_hold, "t": d.t, "rm": d.rm, "acc": d.acc, "v0": d.v0, "le": d.le, "upT": d.up_t, "lastDown": d.last_down,
        "mode": match d.mode { Mode::Auto => "auto", Mode::Semi => "semi", Mode::Manual => "manual" } })
}
fn input_json(i: &Input) -> Value {
    json!({ "steer": i.steer, "steerAbs": i.steer_abs, "throttle": i.throttle, "brake": i.brake, "handbrake": i.handbrake })
}
fn u_of(v: &Value, wait: f64) -> Unstick {
    Unstick {
        wait,
        state: match v["state"].as_str().unwrap() {
            "back" => UnstickState::Back,
            "rush" => UnstickState::Rush,
            _ => UnstickState::Drive,
        },
        t0: f64_of(&v["t0"]),
        stuck: f64_of(&v["stuck"]),
        last: v["last"].as_f64(),
        tries: f64_of(&v["tries"]),
        ..Unstick::default()
    }
}
fn u_json(u: &Unstick) -> Value {
    json!({ "state": u.state.name(), "t0": u.t0, "stuck": u.stuck, "last": u.last, "tries": u.tries })
}

#[test]
fn driver_golden() {
    let g = Golden::load("ground/driver.json");
    let mut acc = Acc::new("driver.js update (one call from each recorded state)", Tol::DEFAULT);
    let mut ai = Acc::new("driver.js aiInput / unstick / follower", Tol::DEFAULT);
    let mut n = 0;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let steps = c["steps"].as_array().unwrap();
        if name == "aiInput" {
            for (i, r) in steps.iter().enumerate() {
                let mut s = VehicleSim::new(
                    Rc::new(spec::by_id(r["spec"].as_str().unwrap())),
                    SimOpts::default(),
                    seeded_rnd(1),
                );
                s.pos = v3(&r["pos"]);
                s.fwdv = v3(&r["fwdv"]);
                s.speed = f64_of(&r["speed"]);
                let mut out = Input::default();
                ai_input(&s, f64_of(&r["target"]["x"]), f64_of(&r["target"]["z"]), f64_of(&r["vWant"]), &mut out);
                compare_tree(&mut ai, &input_json(&out), &r["out"], &format!("aiInput#{i}"), &[]);
                n += 1;
            }
            continue;
        }
        let id = c["input"]["spec"].as_str().unwrap();
        if name == "unstick" {
            let wait = f64_of(&c["input"]["opts"]["wait"]);
            for (i, r) in steps.iter().enumerate() {
                let s = sim_of(id, &r["sim"]);
                let mut u = u_of(&r["u"], wait);
                let mut inp = input_of(&r["inp"]);
                u.update(&s, &mut inp);
                compare_tree(&mut ai, &input_json(&inp), &r["out"], &format!("unstick#{i}"), &[]);
                compare_tree(&mut ai, &u_json(&u), &r["after"], &format!("unstick#{i}"), &[]);
                n += 1;
            }
            continue;
        }
        if let Some(fl) = name.strip_prefix("follower-") {
            let inp = &c["input"];
            let path: Vec<Waypoint> = inp["path"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| Waypoint { x: f64_of(&p["x"]), z: f64_of(&p["z"]), v: p["v"].as_f64() })
                .collect();
            let o = &inp["opts"];
            let opts = FollowerOpts {
                speed: f64_of(&o["speed"]),
                loop_: o["loop"].as_bool().unwrap_or(false),
                lat_g: o["latG"].as_f64().unwrap_or(0.25),
                unstick: o["unstick"].as_bool() != Some(false),
                ..FollowerOpts::default()
            };
            let gap_at = inp["gapAt"].as_f64();
            for (i, r) in steps.iter().enumerate() {
                let s = sim_of(id, &r["sim"]);
                let mut f = Follower::new(path.clone(), opts);
                f.i = f64_of(&r["i"]) as usize;
                f.done = r["done"].as_bool().unwrap();
                f.input = input_of(&r["input"]);
                if !r["u"].is_null() {
                    f.unstick = Some(u_of(&r["u"], 2.5));
                }
                let gap = gap_at.map(|g| {
                    move |s: &VehicleSim| ngc_core::jsmath::max(0.0, g - ngc_core::jsmath::hypot2(s.pos[0], s.pos[2]))
                });
                let out = f.update(&s, gap.as_ref().map(|g| g as &dyn Fn(&VehicleSim) -> f64)).clone();
                compare_tree(&mut ai, &input_json(&out), &r["out"], &format!("follower-{fl}#{i}"), &[]);
                let after = json!({ "i": f.i, "done": f.done, "u": f.unstick.as_ref().map(u_json) });
                compare_tree(&mut ai, &after, &r["after"], &format!("follower-{fl}#{i}"), &[]);
                n += 1;
            }
            continue;
        }
        for (i, r) in steps.iter().enumerate() {
            let sim = sim_of(id, &r["sim"]);
            let dv = &r["d"];
            let mode = match dv["mode"].as_str().unwrap() {
                "semi" => Mode::Semi,
                "manual" => Mode::Manual,
                _ => Mode::Auto,
            };
            let mut d = Driver::new(sim.spec.clone(), mode);
            d.ctl = ctl_of(&dv["ctl"]);
            d.steer = f64_of(&dv["steer"]);
            d.shift = f64_of(&dv["shift"]);
            d.shift_to = f64_of(&dv["shiftTo"]);
            d.last_shift = f64_of(&dv["lastShift"]);
            d.reverse = dv["reverse"].as_bool().unwrap();
            d.rev_hold = f64_of(&dv["revHold"]);
            d.t = f64_of(&dv["t"]);
            d.rm = f64_of(&dv["rm"]);
            d.acc = f64_of(&dv["acc"]);
            d.v0 = dv["v0"].as_f64();
            d.le = f64_of(&dv["le"]);
            d.up_t = dv["upT"].as_f64().unwrap_or(0.0);
            d.last_down = dv["lastDown"].as_f64();
            let out = d.update(&sim, &input_of(&r["input"]), f64_of(&r["dt"])).clone();
            compare_tree(&mut acc, &ctl_json(&out), &r["out"], &format!("{name}#{i}.out"), &[]);
            compare_tree(&mut acc, &d_json(&d), &r["after"], &format!("{name}#{i}.after"), &[]);
            n += 1;
        }
    }
    let _ = f64s;
    println!("{n} calls");
    let ok = [acc.report(), ai.report()];
    assert!(ok.iter().all(|&b| b));
}
