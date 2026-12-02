//! ngc-air's RUNAWAY aircraft against the JS: native/golden/air/rwfm.json (exporter tools/golden/air/rwfm.mjs).
//! SHRIKE / REAPER: one frame step from each recorded airframe state; SHAHED: one step / one autopilot call from each
//! recorded state. `cargo test -p ngc-air --test rwfm_golden -- --nocapture`

mod common;

use ngc_air::rwfm::{Shahed, ShahedCtl, create_reaper_sim, create_shrike_sim, shahed_guide};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

#[test]
fn shrike_and_reaper_one_step() {
    common::replay_cases("air/rwfm.json", "SHRIKE / REAPER one-step states", |name, g| {
        if name.starts_with("shrike") {
            Some(create_shrike_sim(g, None))
        } else if name.starts_with("reaper") {
            Some(create_reaper_sim(g, None))
        } else {
            None
        }
    });
}

fn load(s: &Value, grav: f64) -> Shahed {
    let mut d = Shahed::new(grav);
    d.pos = common::vec3(&s["pos"]);
    d.v = f64_of(&s["V"]);
    d.gam = f64_of(&s["gam"]);
    d.hdg = f64_of(&s["hdg"]);
    d.bank = f64_of(&s["bank"]);
    d.n = f64_of(&s["n"]);
    d.eas = f64_of(&s["eas"]);
    d.t = f64_of(&s["t"]);
    d.dead = s["dead"].as_bool().unwrap();
    d.thrust = f64_of(&s["thrust"]);
    d.vel = common::vec3(&s["vel"]);
    let c = &s["ctl"];
    d.ctl = ShahedCtl { bank: f64_of(&c["bank"]), gam: f64_of(&c["gam"]), thr: f64_of(&c["thr"]) };
    d.diving = s["diving"].as_bool();
    d
}
fn nums(d: &Shahed) -> Vec<f64> {
    vec![
        d.pos.x, d.pos.y, d.pos.z, d.v, d.gam, d.hdg, d.bank, d.n, d.eas, d.t, d.thrust, d.vel.x, d.vel.y, d.vel.z,
        d.ctl.bank, d.ctl.gam, d.ctl.thr,
    ]
}
/// airbench's hill: `40 * exp(-((x) ** 2 + (z + 600) ** 2) / 30000)`
fn hill(x: f64, z: f64) -> f64 {
    let dz = z + 600.0;
    40.0 * m::exp(-(x * x + dz * dz) / 30000.0)
}

#[test]
fn shahed_steps_and_guidance() {
    let g = Golden::load("air/rwfm.json");
    let (mut got, mut want) = (vec![], vec![]);
    let mut n = 0;
    for case in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("shahed")) {
        let grav = f64_of(&case["input"]["G"]);
        for s in case["steps"].as_array().unwrap() {
            n += 1;
            let mut d = load(&s["before"], grav);
            d.step(f64_of(&s["dt"]));
            let w = load(&s["after"], grav);
            assert_eq!((d.dead, d.diving), (w.dead, w.diving));
            got.extend(nums(&d));
            want.extend(nums(&w));
        }
        for s in case["guides"].as_array().unwrap() {
            n += 1;
            let mut d = load(&s["before"], grav);
            let t = &s["tgt"];
            let o = &s["opts"];
            let alt = if o["alt"].is_null() { 70.0 } else { f64_of(&o["alt"]) };
            let dive = if o["dive"].is_null() { 380.0 } else { f64_of(&o["dive"]) };
            let r =
                shahed_guide(&mut d, Vector3::new(f64_of(&t["x"]), f64_of(&t["y"]), f64_of(&t["z"])), &hill, alt, dive);
            got.push(r);
            want.push(f64_of(&s["result"]));
            let w = load(&s["after"], grav);
            assert_eq!(d.diving, w.diving);
            got.extend(nums(&d));
            want.extend(nums(&w));
        }
    }
    let _ = f64s;
    println!("{n} SHAHED records");
    compare("SHAHED steps and guidance", &got, &want, Tol::DEFAULT).assert_ok();
}
