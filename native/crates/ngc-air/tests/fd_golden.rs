//! ngc-air's flight director against the JS: native/golden/air/fd.json (exporter tools/golden/air/fd.mjs). Every
//! record is one FD method call from a recorded FD and airframe state. `cargo test -p ngc-air --test fd_golden -- --nocapture`

mod common;

use ngc_air::airframe::Airframe;
use ngc_air::fd::{Fd, FdOpts, SteerOpts};
use ngc_air::jet::create_jet_sim;
use ngc_air::tomcat::create_tomcat_sim;
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

fn fd_load(f: &mut Fd, s: &Value) {
    f.gi = f64_of(&s["gi"]);
    f.ti = f64_of(&s["ti"]);
    f.thr = f64_of(&s["thr"]);
    f.bank_cmd = f64_of(&s["bankCmd"]);
    f.nz_cmd = f64_of(&s["nzCmd"]);
    f.ab_ok = s["abOk"].as_bool().unwrap();
    f.gmax = f64_of(&s["gmax"]);
    f.gmin = f64_of(&s["gmin"]);
    f.amax = f64_of(&s["amax"]);
    f.thr_rate = f64_of(&s["thrRate"]);
    f.ctl = common::ctl_of(&s["ctl"]);
}
fn fd_nums(f: &Fd) -> Vec<f64> {
    let mut v = vec![
        f.gi,
        f.ti,
        f.thr,
        f.bank_cmd,
        f.nz_cmd,
        f.gmax,
        f.gmin,
        f.amax,
        f.thr_rate,
        f.ctl.pitch,
        f.ctl.roll,
        f.ctl.yaw,
    ];
    v.extend(&f.ctl.throttle);
    v
}
fn opts(o: &Value) -> FdOpts {
    FdOpts {
        grav: common::opt(&o["grav"]),
        gmax: common::opt(&o["gmax"]),
        gmin: common::opt(&o["gmin"]),
        amax: common::opt(&o["amax"]),
        thr_rate: common::opt(&o["thrRate"]),
    }
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/fd.json");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let mut calls = 0;
    for case in g.cases() {
        let kind = case["input"]["kind"].as_str().unwrap();
        let grav = f64_of(&case["input"]["G"]);
        let make = |gr: f64| -> Airframe {
            if kind == "tomcat" { create_tomcat_sim(gr, None, None) } else { create_jet_sim(gr) }
        };
        for c in case["calls"].as_array().unwrap() {
            calls += 1;
            let mut a = make(grav);
            common::load(&mut a, &c["before"]["A"]);
            let mut f = Fd::new(&a, opts(&case["input"]["o"]));
            fd_load(&mut f, &c["before"]["fd"]);
            let args = c["args"].as_array().unwrap();
            let num = |i: usize| f64_of(&args[i]);
            let res: Vec<f64> = match c["m"].as_str().unwrap() {
                "pitchFor" => vec![f.pitch_for(&mut a, num(0), num(1))],
                "rollFor" => vec![f.roll_for(&a, num(0))],
                "throttleFor" => {
                    let ab = args.get(2).and_then(|x| x.as_bool()).unwrap_or(true);
                    vec![f.throttle_for(&a, num(0), num(1), ab)]
                }
                "setThrottle" => {
                    f.set_throttle(&a, num(0));
                    vec![]
                }
                "wingsLevel" => {
                    f.wings_level(&mut a, num(0), num(1));
                    vec![]
                }
                "dirHdg" => Fd::dir_hdg(num(0), num(1)).to_array().to_vec(),
                "dirTo" => {
                    let mg = args.get(4).filter(|x| !x.is_null()).map_or(0.5, f64_of);
                    f.dir_to(&a, num(0), num(1), num(2), mg).to_array().to_vec()
                }
                "steer" => {
                    let d = f64s(&args[0]);
                    let o = args.get(2).cloned().unwrap_or(Value::Null);
                    let so = SteerOpts {
                        gmax: common::opt(&o["gmax"]),
                        k: common::opt(&o["k"]).unwrap_or(1.6),
                        eas: common::opt(&o["eas"]),
                        ab: o["ab"].as_bool().unwrap_or(true),
                        push: o["push"].as_bool().unwrap_or(true),
                    };
                    vec![f.steer(&mut a, Vector3::new(d[0], d[1], d[2]), num(1), so)]
                }
                m => panic!("method {m}"),
            };
            if !c["result"].is_null() {
                let w = if c["result"].is_array() { f64s(&c["result"]) } else { vec![f64_of(&c["result"])] };
                assert_eq!(res.len(), w.len(), "{} result", c["m"]);
                got.extend(res);
                want.extend(w);
            }
            let mut wf = Fd::new(&a, opts(&case["input"]["o"]));
            fd_load(&mut wf, &c["after"]["fd"]);
            got.extend(fd_nums(&f));
            want.extend(fd_nums(&wf));
            assert_eq!(f.ab_ok, wf.ab_ok);
            let mut wa = make(grav);
            common::load(&mut wa, &c["after"]["A"]);
            let (gn, wn) = (common::numbers(&a), common::numbers(&wa));
            assert_eq!(gn.len(), wn.len(), "airframe fields after {}", c["m"]);
            got.extend(gn.iter().map(|x| x.1));
            want.extend(wn.iter().map(|x| x.1));
        }
    }
    println!("{calls} recorded calls");
    compare("fd calls (results, FD state, airframe after)", &got, &want, Tol::DEFAULT).assert_ok();
}
