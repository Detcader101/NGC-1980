//! ngc-air's C-130H against the JS: native/golden/air/c130fm.json (exporter tools/golden/air/c130fm.mjs). One frame
//! step from each recorded state; one autopilot call from each recorded state; the pure functions.
//! `cargo test -p ngc-air --test c130_golden -- --nocapture`

use ngc_air::c130::*;

use ngc_golden::{Golden, Tol, compare, f64_of, f64s};

mod c130state;
use c130state::*;

#[test]
fn one_step_from_every_recorded_state() {
    let g = Golden::load("air/c130fm.json");
    let (mut got, mut want, mut bad) = (vec![], vec![], vec![]);
    let mut n = 0;
    for case in g.cases() {
        let Some(steps) = case["steps"].as_array() else { continue };
        for (k, st) in steps.iter().enumerate() {
            n += 1;
            let at = format!("{}#{k}", case["name"]);
            let mut a = load(&st["before"]);
            let d = &st["env"];
            let gv = f64_of(&d["g"]);
            let wet = b(&d["water"]);
            let gy = move |_: f64, _: f64| gv;
            let wf = move |_: f64, _: f64| wet;
            let wind =
                if d["wind"].is_object() { Some((f64_of(&d["wind"]["x"]), f64_of(&d["wind"]["z"]))) } else { None };
            let env = Env { ground_y: &gy, water: Some(&wf), wind };
            let evs: Vec<_> = a
                .step(f64_of(&st["dt"]), &ctl_of(&st["ctl"]), &env)
                .iter()
                .map(|e| (e.e.to_string(), e.k, e.val, e.val2, e.i))
                .collect();
            let w = load(&st["after"]);
            let (gn, wn) = (nums(&a), nums(&w));
            if gn.iter().map(|x| &x.0).ne(wn.iter().map(|x| &x.0)) {
                bad.push(format!("{at}: fields"));
                continue;
            }
            got.extend(gn.iter().map(|x| x.1));
            want.extend(wn.iter().map(|x| x.1));
            if flags(&a) != flags(&w) {
                bad.push(format!("{at}: flags {:?} want {:?}", flags(&a), flags(&w)));
            }
            let wev: Vec<_> = st["events"].as_array().unwrap().iter().map(ev_of).collect();
            let key = |v: &Vec<Ev>| v.iter().map(|e| (e.0.clone(), e.1, e.4)).collect::<Vec<_>>();
            if key(&evs) != key(&wev) {
                bad.push(format!("{at}: events {evs:?} want {wev:?}"));
            } else {
                for (x, y) in evs.iter().zip(&wev) {
                    for (p, q) in [(x.2, y.2), (x.3, y.3)] {
                        if let (Some(p), Some(q)) = (p, q) {
                            got.push(p);
                            want.push(q);
                        }
                    }
                }
            }
        }
    }
    for x in bad.iter().take(10) {
        println!("  BAD {x}");
    }
    println!("{n} recorded steps");
    let st = compare("C-130 one-step states", &got, &want, Tol::DEFAULT);
    assert!(bad.is_empty(), "{}", st.summary());
    st.assert_ok();
}

#[test]
fn pure_and_autopilot() {
    let g = Golden::load("air/c130fm.json");
    let c = g.case("pure");
    let (inp, out) = (&c["input"], &c["output"]);
    let (mut got, mut want) = (vec![], vec![]);
    for (p, o) in inp["pts"].as_array().unwrap().iter().zip(out["aero"].as_array().unwrap()) {
        let k = &p["cfg"];
        let cfg = Cfg {
            flap: f64_of(&k["flap"]),
            gear: f64_of(&k["gear"]),
            ramp: f64_of(&k["ramp"]),
            door_l: f64_of(&k["doorL"]),
            door_r: f64_of(&k["doorR"]),
            dclp: f64_of(&k["dclp"]),
            dmg: opt(&k["dmg"]).unwrap_or(0.0),
        };
        let r = aero_coeffs(f64_of(&p["a"]), f64_of(&p["b"]), &cfg);
        got.extend([r.sep, r.att, r.cl, r.cd, r.cy]);
        want.extend(["sep", "att", "CL", "CD", "CY"].map(|x| f64_of(&o[x])));
    }
    got.extend([0.0, 0.3, 0.5, 0.7, 1.0].map(clmax_of));
    want.extend(f64s(&out["clmax"]));
    got.extend([(-0.5, 0.0), (0.4, 0.5), (1.2, 1.0)].map(|(t, f)| slip_dcl(t, f)));
    want.extend(f64s(&out["slip"]));
    got.extend([(0.0, 0.0), (0.5, 0.2), (1.0, -0.05)].map(|(f, d)| a_stall_of(f, d)));
    want.extend(f64s(&out["astall"]));
    for p in out["props"].as_array().unwrap() {
        let mut vi = [10.0; 3];
        let (t, q) = prop_forces(f64_of(&p["beta"]), f64_of(&p["Va"]), f64_of(&p["om"]), f64_of(&p["rho"]), &mut vi);
        got.extend([t, q]);
        got.extend(vi);
        want.extend([f64_of(&p["T"]), f64_of(&p["Q"])]);
        want.extend(f64s(&p["vi"]));
    }
    compare("aeroCoeffs / clmaxOf / slipDcl / aStallOf / propForces", &got, &want, Tol::DEFAULT).assert_ok();
    let (mut got, mut want) = (vec![], vec![]);
    for call in out["ap"].as_array().unwrap() {
        let mut a = load(&call["before"]);
        let cm = &call["cmd"];
        let cmd = ApCmd {
            track: f64_of(&cm["track"]),
            alt: f64_of(&cm["alt"]),
            kias: f64_of(&cm["kias"]),
            bank_max: opt(&cm["bankMax"]),
            vs_max: opt(&cm["vsMax"]),
            flc: cm["flc"].as_bool().unwrap_or(false),
        };
        let r = a.autopilot(f64_of(&call["dt"]), &cmd);
        let w = &call["result"];
        got.extend([r.pitch, r.roll, r.yaw, r.trim_rate, r.throttle.unwrap()[0]]);
        want.extend([
            f64_of(&w["pitch"]),
            f64_of(&w["roll"]),
            f64_of(&w["yaw"]),
            f64_of(&w["trimRate"]),
            f64_of(&w["throttle"][0]),
        ]);
        let s = &call["ap"];
        got.extend([
            a.ap.i,
            a.ap.it,
            a.ap.ir,
            a.ap.thr,
            a.ap.k_prev.unwrap(),
            a.ap.k_dot.unwrap(),
            a.ap.vs_f.unwrap(),
            a.ap.iq.unwrap(),
        ]);
        want.extend(["I", "It", "Ir", "thr", "kPrev", "kDot", "vsF", "Iq"].map(|k| f64_of(&s[k])));
    }
    compare("C-130 autopilot", &got, &want, Tol::DEFAULT).assert_ok();
}
