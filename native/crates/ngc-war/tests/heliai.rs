//! The Huey's AI pilot against the JS: native/golden/war/heliai.json (tools/golden/war/heliai.mjs): the
//! commanderbench's flights on the JS flight model, every 6th frame stepped ONE step from the recorded AI state with
//! what it read of the Huey, its target and its ground queries.
mod common;

use common::Acc;
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::heliai::{HeliAI, HeliCtl, HeliTarget, HeliView, Integ, Phase};
use std::cell::Cell;

fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
struct View<'a>(&'a Value);
impl HeliView for View<'_> {
    fn forward(&self) -> Vector3 {
        v3(&self.0["forward"])
    }
    fn attitude(&self) -> (f64, f64) {
        (self.0["pitch"].as_f64().unwrap(), self.0["roll"].as_f64().unwrap())
    }
    fn heading(&self) -> f64 {
        self.0["heading"].as_f64().unwrap()
    }
    fn pos(&self) -> Vector3 {
        v3(&self.0["pos"])
    }
    fn vel(&self) -> Vector3 {
        v3(&self.0["vel"])
    }
    fn w(&self) -> Vector3 {
        v3(&self.0["w"])
    }
    fn landed(&self) -> bool {
        self.0["landed"].as_bool().unwrap()
    }
    fn applied(&self) -> (f64, f64, f64, f64) {
        let c = f64s(&self.0["c"]);
        (c[0], c[1], c[2], c[3])
    }
    fn torque(&self) -> f64 {
        self.0["torque"].as_f64().unwrap()
    }
}
fn phase(s: &str) -> Phase {
    match s {
        "off" => Phase::Off,
        "transit" => Phase::Transit,
        "approach" => Phase::Approach,
        "descend" => Phase::Descend,
        _ => Phase::Landed,
    }
}
fn ai_of(v: &Value) -> HeliAI {
    let f = |o: &Value, k: &str| o[k].as_f64().unwrap();
    let i = &v["i"];
    let c = &v["ctl"];
    HeliAI {
        phase: phase(v["phase"].as_str().unwrap()),
        engaged: v["engaged"].as_bool().unwrap(),
        t: f(v, "t"),
        i: Integ { c: f(i, "c"), lon: f(i, "lon"), lat: f(i, "lat"), ped: f(i, "ped"), th: f(i, "th"), ph: f(i, "ph") },
        ctl: HeliCtl { cx: f(c, "cx"), cy: f(c, "cy"), pedal: f(c, "pedal"), coll: f(c, "coll") },
        hdg: f(v, "hdg"),
        err: f(v, "err"),
    }
}

#[test]
fn heliai_steps_from_recorded_states() {
    let g = Golden::load("war/heliai.json");
    let mut acc = Acc::new("huey AI (one step)", Tol::DEFAULT);
    let mut n = 0;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        for (k, fr) in c["output"]["frames"].as_array().unwrap().iter().enumerate() {
            let at = |w: &str| format!("{name} frame {k} {w}");
            let mut ai = ai_of(&fr["before"]);
            let t = &fr["target"];
            let tg = if t.is_null() {
                None
            } else {
                Some(HeliTarget {
                    x: t["x"].as_f64().unwrap(),
                    y: t["y"].as_f64().unwrap(),
                    z: t["z"].as_f64().unwrap(),
                    vx: t["vx"].as_f64().unwrap(),
                    vz: t["vz"].as_f64().unwrap(),
                    hdg: t["hdg"].as_f64(),
                    gentle: t["gentle"].as_bool().unwrap(),
                    hover: t["hover"].as_f64(),
                    cruise: t["cruise"].as_f64(),
                })
            };
            let q = fr["ground"].as_array().unwrap();
            let gi = Cell::new(0);
            let bad = Cell::new(false);
            let ground = |x: f64, z: f64| {
                let e = &q[gi.get()];
                gi.set(gi.get() + 1);
                if e[0].as_f64() != Some(x) || e[1].as_f64() != Some(z) {
                    bad.set(true);
                }
                e[2].as_f64().unwrap()
            };
            let ctl = ai.step(&View(&fr["h"]), 1.0 / 60.0, tg, &ground);
            n += 1;
            acc.eq(gi.get(), q.len(), || at("ground queries"));
            acc.eq(bad.get(), false, || at("ground query points"));
            acc.eq(ctl.is_some(), !fr["ctl"].is_null(), || at("controls"));
            if let Some(c) = ctl {
                for (g, k) in [(c.cx, "cx"), (c.cy, "cy"), (c.pedal, "pedal"), (c.coll, "coll")] {
                    acc.val(g, &fr["ctl"][k], || at(k));
                }
            }
            let w = ai_of(&fr["after"]);
            acc.eq(ai.phase, w.phase, || at("phase"));
            for (g, wv, k) in [
                (ai.t, w.t, "t"),
                (ai.hdg, w.hdg, "hdg"),
                (ai.err, w.err, "err"),
                (ai.i.c, w.i.c, "i.c"),
                (ai.i.lon, w.i.lon, "i.lon"),
                (ai.i.lat, w.i.lat, "i.lat"),
                (ai.i.ped, w.i.ped, "i.ped"),
                (ai.i.th, w.i.th, "i.th"),
                (ai.i.ph, w.i.ph, "i.ph"),
            ] {
                acc.num(g, wv, || at(k));
            }
        }
    }
    println!("huey AI: {n} steps");
    assert!(acc.report());
}
