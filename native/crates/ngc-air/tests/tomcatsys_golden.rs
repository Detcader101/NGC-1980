//! ngc-air's F-14A systems against the JS: native/golden/air/tomcatsys.json (exporter tools/golden/air/tomcatsys.mjs).
//! Every record is one tomcatsys call from the recorded state of everything it touches; the damage model replays
//! scripted call sequences. `cargo test -p ngc-air --test tomcatsys_golden -- --nocapture`

mod common;

use ngc_air::airframe::Airframe;
use ngc_air::fd::{Fd, FdOpts};
use ngc_air::tomcat::create_tomcat_sim;
use ngc_air::tomcatdamage::{TPARTS, TomcatDamage, wsum};
use ngc_air::tomcatsys::*;
use ngc_core::rng::Mulberry32;
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};
use std::cell::RefCell;

fn sw_load(s: &Value) -> SweepControl {
    SweepControl {
        mode: SwMode::parse(s["mode"].as_str().unwrap()),
        cmd: f64_of(&s["cmd"]),
        handle: f64_of(&s["handle"]),
        thumb: f64_of(&s["thumb"]),
        frozen: common::opt(&s["frozen"]),
        cmd_now: f64_of(&s["cmdNow"]),
    }
}
fn ap_mode(s: &str) -> ApMode {
    match s {
        "OFF" => ApMode::Off,
        "ATT" => ApMode::Att,
        "ALT" => ApMode::Alt,
        _ => panic!("AFCS mode {s}"),
    }
}
fn ap_load(s: &Value) -> Afcs {
    let r = &s["ref"];
    Afcs {
        mode: ap_mode(s["mode"].as_str().unwrap()),
        r#ref: ApRef {
            pitch: f64_of(&r["pitch"]),
            roll: f64_of(&r["roll"]),
            hdg: f64_of(&r["hdg"]),
            alt: f64_of(&r["alt"]),
        },
        css: s["css"].as_bool().unwrap(),
        drop: f64_of(&s["drop"]),
        pi: common::opt(&s["pi"]),
    }
}
fn air_of(v: &Value) -> Option<StartAir> {
    v.as_str().map(|s| match s {
        "CART" => StartAir::Cart,
        "XBLEED" => StartAir::Xbleed,
        "WINDMILL" => StartAir::Windmill,
        _ => panic!("air {s}"),
    })
}
fn b2(v: &Value) -> [bool; 2] {
    let a = v.as_array().unwrap();
    [a[0].as_bool().unwrap(), a[1].as_bool().unwrap()]
}
fn ss_load(s: &Value) -> Start {
    let cn = f64s(&s["cn"]);
    Start {
        crank: match s["crank"].as_str().unwrap() {
            "OFF" => Crank::Off,
            "L" => Crank::L,
            "R" => Crank::R,
            c => panic!("crank {c}"),
        },
        thr_off: b2(&s["thrOff"]),
        gen_sw: b2(&s["gen"]),
        wet: b2(&s["wet"]),
        cn: [cn[0], cn[1]],
        cranking: [air_of(&s["cranking"][0]), air_of(&s["cranking"][1])],
        gens: b2(&s["gens"]),
        ext: s["ext"].as_bool().unwrap(),
        bus: s["bus"].as_bool().unwrap(),
        emerg: s["emerg"].as_bool().unwrap(),
        ess: s["ess"].as_bool().unwrap(),
        auto: s["auto"]["k"].as_u64().map(|k| k as usize),
    }
}
fn fd_load(a: &Airframe, s: &Value) -> Fd {
    let mut f = Fd::new(a, FdOpts::default());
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
    f
}
fn airframe(s: &Value) -> Airframe {
    let mut a = create_tomcat_sim(9.0, None, None);
    common::load(&mut a, s);
    a
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/tomcatsys.json");
    let (mut got, mut want) = (Vec::<f64>::new(), Vec::<f64>::new());
    let mut n = 0;
    for case in g.cases() {
        let Some(fname) = case["input"]["fn"].as_str() else { continue };
        for c in case["calls"].as_array().unwrap() {
            n += 1;
            let (bf, af) = (&c["before"], &c["after"]);
            let args = c["args"].as_array().unwrap();
            let mut a = airframe(&bf["A"]);
            let want_a = airframe(&af["A"]);
            let res = &c["result"];
            let at = format!("{fname} #{n}");
            match fname {
                "sweepPress" => {
                    let mut sw = sw_load(&bf["st"]);
                    let r = sweep_press(&mut sw, &a, args[0].as_str().unwrap());
                    assert_eq!(r, res.as_str().unwrap(), "{at}");
                    assert_eq!(sw, sw_load(&af["st"]), "{at}");
                }
                "sweepStep" => {
                    let mut sw = sw_load(&bf["st"]);
                    let cadc = args.get(3).and_then(|x| x.as_bool()).unwrap_or(true);
                    let r = sweep_step(
                        &mut sw,
                        &mut a,
                        args[0].as_bool().unwrap(),
                        args[1].as_bool().unwrap(),
                        f64_of(&args[2]),
                        cadc,
                    );
                    got.push(r);
                    want.push(f64_of(res));
                    let w = sw_load(&af["st"]);
                    assert_eq!((sw.mode, sw.frozen.is_some()), (w.mode, w.frozen.is_some()), "{at}");
                    got.extend([sw.cmd, sw.handle, sw.thumb, sw.frozen.unwrap_or(0.0), sw.cmd_now]);
                    want.extend([w.cmd, w.handle, w.thumb, w.frozen.unwrap_or(0.0), w.cmd_now]);
                }
                "afcsEngage" => {
                    let mut ap = ap_load(&bf["st"]);
                    let r = afcs_engage(&mut ap, &a, ap_mode(args[0].as_str().unwrap()), args[1].as_bool().unwrap());
                    assert_eq!(r, res.as_str().unwrap(), "{at}");
                    assert_eq!(ap, ap_load(&af["st"]), "{at}");
                }
                "afcsStep" => {
                    let mut ap = ap_load(&bf["st"]);
                    let mut fd = fd_load(&a, &bf["fd"]);
                    let mut ctl = common::ctl_of(&bf["c"]);
                    let r = afcs_step(&mut ap, &mut a, &mut fd, &mut ctl, f64_of(&args[0]), args[1].as_bool().unwrap());
                    assert_eq!(r, res.as_str().unwrap(), "{at}");
                    let w = ap_load(&af["st"]);
                    assert_eq!((ap.mode, ap.css, ap.pi.is_some()), (w.mode, w.css, w.pi.is_some()), "{at}");
                    got.extend([
                        ap.r#ref.pitch,
                        ap.r#ref.roll,
                        ap.r#ref.hdg,
                        ap.r#ref.alt,
                        ap.drop,
                        ap.pi.unwrap_or(0.0),
                    ]);
                    want.extend([w.r#ref.pitch, w.r#ref.roll, w.r#ref.hdg, w.r#ref.alt, w.drop, w.pi.unwrap_or(0.0)]);
                    let wf = fd_load(&a, &af["fd"]);
                    got.extend([fd.gi, fd.ti, fd.thr]);
                    want.extend([wf.gi, wf.ti, wf.thr]);
                    let wc = common::ctl_of(&af["c"]);
                    got.extend([ctl.pitch, ctl.roll, ctl.yaw]);
                    want.extend([wc.pitch, wc.roll, wc.yaw]);
                }
                "startAir" => {
                    let ks: Vec<usize> =
                        args[0].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect();
                    assert_eq!(start_air(&a, &ks), air_of(res), "{at}");
                }
                "startPress" => {
                    let mut ss = ss_load(&bf["st"]);
                    let r = start_press(&mut ss, &a, args[0].as_str().unwrap());
                    assert_eq!(r, res.as_str().unwrap(), "{at}");
                    assert_eq!(ss, ss_load(&af["st"]), "{at}");
                }
                "startAuto" => {
                    let mut ss = ss_load(&bf["st"]);
                    assert_eq!(start_auto(&mut ss, &a), res.as_bool().unwrap(), "{at}");
                    assert_eq!(ss, ss_load(&af["st"]), "{at}");
                }
                "startStep" => {
                    let mut ss = ss_load(&bf["st"]);
                    let o = &args[1];
                    let eng = o["eng"].as_array().map(|e| [f64_of(&e[0]), f64_of(&e[1])]);
                    let ev = start_step(&mut ss, &mut a, f64_of(&args[0]), o["ext"].as_bool().unwrap_or(false), eng);
                    let wev: Vec<(String, usize)> = res
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|e| (e[0].as_str().unwrap().to_string(), e[1].as_u64().unwrap() as usize))
                        .collect();
                    let gev: Vec<(String, usize)> = ev.iter().map(|(e, k)| (e.to_string(), *k)).collect();
                    assert_eq!(gev, wev, "{at}");
                    let w = ss_load(&af["st"]);
                    got.extend(ss.cn);
                    want.extend(w.cn);
                    ss.cn = w.cn;
                    assert_eq!(ss, w, "{at}");
                }
                "startPost" => {
                    let ss = ss_load(&bf["st"]);
                    start_post(&ss, &mut a);
                }
                f => panic!("fn {f}"),
            }
            // the airframe after the call
            let (gn, wn) = (common::numbers(&a), common::numbers(&want_a));
            assert_eq!(gn.len(), wn.len(), "{at}: airframe fields");
            got.extend(gn.iter().map(|x| x.1));
            want.extend(wn.iter().map(|x| x.1));
            assert_eq!(a.tc.as_ref().unwrap().sweep_mode, want_a.tc.as_ref().unwrap().sweep_mode, "{at}: sweep mode");
            let flags = |a: &Airframe| a.eng.iter().map(|e| (e.run, e.stalled)).collect::<Vec<_>>();
            assert_eq!(flags(&a), flags(&want_a), "{at}: engines");
        }
    }
    println!("{n} recorded calls");
    compare("tomcatsys calls (results, control states, airframe after)", &got, &want, Tol::DEFAULT).assert_ok();
}

#[test]
fn damage_sequences() {
    let g = Golden::load("air/tomcatsys.json");
    assert_eq!(wsum(), f64_of(&g.doc["wsum"]));
    for case in g.cases() {
        if case["input"]["rng"].is_null() {
            continue;
        }
        let rng = RefCell::new(Mulberry32::new(7));
        let half = case["input"]["rng"] == "half";
        let mut d = TomcatDamage::new(|| if half { 0.5 } else { rng.borrow_mut().next_f64() });
        let (mut got, mut want) = (Vec::new(), Vec::new());
        for (i, s) in case["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{} #{i} {}", case["name"], s["op"]);
            let r = &s["result"];
            match s["op"].as_str().unwrap() {
                "reset" => d.reset(),
                "hit" => {
                    let part = s["part"].as_str().map(|p| TPARTS.iter().find(|x| x.0 == p).unwrap().0);
                    assert_eq!(d.hit(f64_of(&s["amount"]), part), r.as_str().unwrap(), "{at}");
                }
                "extinguish" => {
                    assert_eq!(d.extinguish(s["k"].as_u64().unwrap() as usize), r.as_str().unwrap(), "{at}")
                }
                "setFire" => d.fire[s["k"].as_u64().unwrap() as usize] = true,
                "update" => {
                    got.push(d.update(f64_of(&s["dt"])));
                    want.push(f64_of(r));
                }
                "damaged" => assert_eq!(d.damaged(), r.as_bool().unwrap(), "{at}"),
                "stallRisk" => {
                    got.push(d.stall_risk(s["k"].as_u64().unwrap() as usize));
                    want.push(f64_of(r));
                }
                "cautions" => {
                    let w: Vec<&str> = r.as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
                    assert_eq!(d.cautions(), w, "{at}");
                }
                "mods" => {
                    let m = d.mods();
                    got.extend(m.mods.eng.iter().copied().chain([m.mods.hyd, m.avionics]));
                    want.extend(f64s(&r["eng"]).into_iter().chain([f64_of(&r["hyd"]), f64_of(&r["avionics"])]));
                    let wb = |k: &str| r[k].as_bool().unwrap();
                    assert_eq!(
                        (m.mods.fcs_ok, m.mods.gear_ok, m.mods.hook_ok, m.cadc_ok, m.sas_ok),
                        (wb("fcsOk"), wb("gearOk"), wb("hookOk"), wb("cadcOk"), wb("sasOk")),
                        "{at}"
                    );
                    assert_eq!(
                        m.mods.fire.unwrap(),
                        r["fire"].as_array().unwrap().iter().map(|x| x.as_bool().unwrap()).collect::<Vec<_>>()
                    );
                }
                "repair" => d.repair(f64_of(&s["k"])),
                o => panic!("op {o}"),
            }
            got.extend(d.hp);
            want.extend(f64s(&s["after"]["hp"]));
            got.extend(d.bottles);
            want.extend(f64s(&s["after"]["bottles"]));
            assert_eq!(
                d.fire.to_vec(),
                s["after"]["fire"].as_array().unwrap().iter().map(|x| x.as_bool().unwrap()).collect::<Vec<_>>(),
                "{at}"
            );
        }
        compare(&format!("{} (hp, bottles, results)", case["name"]), &got, &want, Tol::EXACT).assert_ok();
    }
}
