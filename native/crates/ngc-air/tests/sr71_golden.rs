//! ngc-air's SR-71A against the JS: native/golden/air/sr71fm.json (exporter tools/golden/air/sr71fm.mjs). One frame
//! step from each recorded state (the unstart generator restored from its recorded state); the pure functions.
//! `cargo test -p ngc-air --test sr71_golden -- --nocapture`

use ngc_air::sr71::*;
use ngc_golden::{Golden, Tol, compare, f64_of};
mod sr71state;
use sr71state::*;

#[test]
fn one_step_from_every_recorded_state() {
    let g = Golden::load("air/sr71fm.json");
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
            let env = Env { ground_y: &gy, water: Some(&wf) };
            let evs: Vec<Ev> = a
                .step(f64_of(&st["dt"]), &ctl_of(&st["ctl"]), &env)
                .iter()
                .map(|e| (e.e.to_string(), e.k, e.val, e.val2, e.val3, e.i))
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
            let key = |v: &Vec<Ev>| v.iter().map(|e| (e.0.clone(), e.1, e.5)).collect::<Vec<_>>();
            if key(&evs) != key(&wev) {
                bad.push(format!("{at}: events {evs:?} want {wev:?}"));
            } else {
                for (x, y) in evs.iter().zip(&wev) {
                    for (p, q) in [(x.2, y.2), (x.3, y.3), (x.4, y.4)] {
                        match (p, q) {
                            (Some(p), Some(q)) => {
                                got.push(p);
                                want.push(q);
                            }
                            (None, None) => {}
                            _ => bad.push(format!("{at}: event fields {x:?} want {y:?}")),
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
    let st = compare("SR-71 one-step states", &got, &want, Tol::DEFAULT);
    assert!(bad.is_empty(), "{}", st.summary());
    st.assert_ok();
}

#[test]
fn pure() {
    let g = Golden::load("air/sr71fm.json");
    let c = g.case("pure");
    let (inp, out) = (&c["input"], &c["output"]);
    let (mut got, mut want) = (vec![], vec![]);
    for (p, o) in inp["pts"].as_array().unwrap().iter().zip(out["aero"].as_array().unwrap()) {
        let k = &p["cfg"];
        let cfg = Cfg {
            gear: f64_of(&k["gear"]),
            rud: f64_of(&k["rud"]),
            extra: f64_of(&k["extra"]),
            flap_e: f64_of(&k["flapE"]),
        };
        let r = aero(f64_of(&p["a"]), f64_of(&p["b"]), f64_of(&p["M"]), &cfg);
        got.extend([r.cl, r.cd, r.cy, r.burst]);
        want.extend(["CL", "CD", "CY", "burst"].map(|x| f64_of(&o[x])));
    }
    for j in out["jets"].as_array().unwrap() {
        got.push(j58(f64_of(&j["thr"]), f64_of(&j["M"]), f64_of(&j["sig"]), f64_of(&j["kias"])));
        want.push(f64_of(&j["T"]));
    }
    for s in out["sigs"].as_array().unwrap() {
        let (d, t) = isa_from_sigma(f64_of(&s["s"]));
        got.extend([d, t]);
        want.extend([f64_of(&s["d"]), f64_of(&s["T"])]);
    }
    for f in out["fts"].as_array().unwrap() {
        let ft = f64_of(&f["ft"]);
        got.extend([sigma_of_ft(ft), world_h_of_ft(ft)]);
        want.extend([f64_of(&f["sig"]), f64_of(&f["h"])]);
    }
    for s in out["spikes"].as_array().unwrap() {
        got.push(spike_sched(f64_of(&s["M"])));
        want.push(f64_of(&s["s"]));
    }
    compare("aero / j58 / isaFromSigma / sigmaOfFt / worldHOfFt / spikeSched", &got, &want, Tol::DEFAULT).assert_ok();
}
