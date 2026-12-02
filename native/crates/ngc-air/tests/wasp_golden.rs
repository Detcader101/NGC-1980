//! ngc-air's RW-3 WASP against the JS: native/golden/air/waspfm.json (exporter tools/golden/air/waspfm.mjs).
//! One frame step from each recorded state. `cargo test -p ngc-air --test wasp_golden -- --nocapture`

mod rotary_common;

use ngc_air::rotary::rb::Ground;
use ngc_air::rotary::wasp::{Ctl, Env, Mods, Wasp};
use ngc_golden::{Golden, Tol, Value, compare, f64_of};
use rotary_common::*;

fn mods_of(m: &Value) -> Option<Mods> {
    if m.is_null() { None } else { Some(Mods { power: opt(&m["power"]), sas_ok: m["sasOk"].as_bool() }) }
}
fn load(s: &Value) -> Wasp {
    let mut w = Wasp::new(9.81);
    let n = |k: &str| f64_of(&s[k]);
    w.thrust = n("thrust");
    w.power = n("power");
    w.vf = n("vf");
    w.lip_m = n("lipM");
    w.mom_drag = n("momDrag");
    w.agl = n("agl");
    w.landed = b(&s["landed"]);
    w.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "collision" => Some("collision"),
        "crash" => Some("crash"),
        "water" => Some("water"),
        "rollover" => Some("rollover"),
        d => panic!("dead {d}"),
    };
    w.rho = n("rho");
    w.duct_share = n("ductShare");
    w.thr_cmd = n("thrCmd");
    w.sas = b(&s["sas"]);
    w.extra = opt(&s["extra"]);
    w.mods = mods_of(&s["mods"]);
    load_body(&mut w.body, &s["body"]);
    w
}
fn nums(w: &Wasp) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = [
        ("thrust", w.thrust),
        ("power", w.power),
        ("vf", w.vf),
        ("lipM", w.lip_m),
        ("momDrag", w.mom_drag),
        ("agl", w.agl),
        ("rho", w.rho),
        ("ductShare", w.duct_share),
        ("thrCmd", w.thr_cmd),
    ]
    .iter()
    .map(|(k, x)| (k.to_string(), *x))
    .collect();
    body_nums(&w.body, &mut v);
    v
}

#[test]
fn one_step_from_every_recorded_state() {
    let g = Golden::load("air/waspfm.json");
    let (mut got, mut want, mut bad) = (vec![], vec![], vec![]);
    let mut n = 0;
    for case in g.cases() {
        let Some(steps) = case["steps"].as_array() else { continue };
        for (k, st) in steps.iter().enumerate() {
            n += 1;
            let at = format!("{}#{k}", case["name"]);
            let mut w = load(&st["before"]);
            let c = &st["ctl"];
            let ctl = Ctl { thr: opt(&c["thr"]), pitch: opt(&c["pitch"]), roll: opt(&c["roll"]), yaw: opt(&c["yaw"]) };
            let d = &st["env"];
            let ret = with_ground(d, |gr| {
                let env = Env {
                    ground: Ground { ground_y: gr.ground_y, water: gr.water, surf_vel: gr.surf_vel },
                    mods: mods_of(&d["mods"]),
                    rho: opt(&d["rho"]),
                };
                w.step(f64_of(&st["dt"]), &ctl, &env)
            });
            let want_w = load(&st["after"]);
            let (gn, wn) = (nums(&w), nums(&want_w));
            got.extend(gn.iter().map(|x| x.1));
            want.extend(wn.iter().map(|x| x.1));
            let wev: Vec<&str> = st["events"].as_array().unwrap().iter().map(|e| e.as_str().unwrap()).collect();
            let fl = |w: &Wasp| (w.landed, w.dead, body_flags(&w.body));
            if fl(&w) != fl(&want_w) || w.events != wev || ret.unwrap_or("") != st["ret"].as_str().unwrap() {
                bad.push(format!("{at}: {:?} {:?} want {:?} {wev:?}", fl(&w), w.events, fl(&want_w)));
            }
        }
    }
    for x in bad.iter().take(10) {
        println!("  BAD {x}");
    }
    println!("{n} recorded steps");
    let st = compare("WASP one-step states", &got, &want, Tol::DEFAULT);
    assert!(bad.is_empty(), "{}", st.summary());
    st.assert_ok();
}

#[test]
fn flow_for() {
    let g = Golden::load("air/waspfm.json");
    let (mut got, mut want) = (vec![], vec![]);
    for p in g.case("pure")["output"]["flow"].as_array().unwrap() {
        let (t, u) = Wasp::flow_for(f64_of(&p["P"]), f64_of(&p["rho"]), f64_of(&p["vax"]));
        got.extend([t, u]);
        want.extend([f64_of(&p["T"]), f64_of(&p["u"])]);
    }
    compare("WASP flowFor", &got, &want, Tol::DEFAULT).assert_ok();
}
