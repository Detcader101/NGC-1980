//! ngc-air's way home against the JS: native/golden/air/basehome.json (exporter tools/golden/air/basehome.mjs). One
//! `homeAutopilot` / `sr71Home` call from each recorded state on the real air base (the ground `max(rawH, 0)`), and
//! `homeEnd` / `departEnd`.
//! `cargo test -p ngc-air --test basehome_golden -- --nocapture`

use ngc_air::base::home::*;
use ngc_air::base::{BaseLayout, End};
use ngc_golden::{Acc, Golden, Tol, Value, f64_of};
use ngc_world::airbase::{airbase, raw_h};

mod c130state;
mod sr71state;

fn gy(x: f64, z: f64) -> f64 {
    ngc_core::jsmath::max(raw_h(x, z), 0.0)
}
fn idx(v: &Value) -> Option<usize> {
    let i = v.as_i64().unwrap();
    if i < 0 { None } else { Some(i as usize) }
}
fn says(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
}
fn hc(v: &Value) -> HomeState {
    HomeState {
        end: idx(&v["end"]),
        final_: v["final"].as_bool().unwrap(),
        flare: v["flare"].as_bool().unwrap(),
        rollout: v["rollout"].as_bool().unwrap(),
    }
}
fn hs(v: &Value) -> Sr71HomeState {
    Sr71HomeState {
        end: idx(&v["end"]),
        thr: if v["thr"].is_null() { None } else { Some(f64_of(&v["thr"])) },
        dumping: v["dumping"].as_bool().unwrap(),
        final_: v["final"].as_bool().unwrap(),
        flare: v["flare"].as_bool().unwrap(),
        rollout: v["rollout"].as_bool().unwrap(),
        phase: None,
    }
}

#[test]
fn the_layout_is_the_js_one() {
    let g = Golden::load("air/basehome.json");
    let l = &g.case("ends")["input"]["layout"];
    let a = airbase();
    let mut acc = Acc::new("layout", Tol::EXACT);
    for (k, x) in [("x", a.x), ("z", a.z), ("ax", a.ax), ("az", a.az), ("nx", a.nx), ("nz", a.nz), ("E", a.e)] {
        acc.val(x, &l[k], || k.to_string());
    }
    for (i, e) in a.ends.iter().enumerate() {
        let w = &l["ends"][i];
        acc.val(e.dir, &w["dir"], || format!("ends[{i}].dir"));
        acc.val(e.u, &w["u"], || format!("ends[{i}].u"));
        acc.val(e.num as f64, &w["num"], || format!("ends[{i}].num"));
        acc.val(e.obst, &w["obst"], || format!("ends[{i}].obst"));
    }
    acc.eq(a.name.as_str(), l["name"].as_str().unwrap(), || "name".into());
    assert!(acc.report() && acc.bad == 0);
}

#[test]
fn runway_ends() {
    let g = Golden::load("air/basehome.json");
    let out = &g.case("ends")["output"];
    let mut acc = Acc::new("homeEnd / departEnd", Tol::EXACT);
    for c in out["calls"].as_array().unwrap() {
        let o = ngc_golden::f64s(&c["obst"]);
        let ends =
            [End { dir: 1.0, u: -1500.0, num: 9, obst: o[0] }, End { dir: -1.0, u: 1500.0, num: 27, obst: o[1] }];
        let u = f64_of(&c["u"]);
        acc.eq(home_end(&ends, u) as i64, c["home"].as_i64().unwrap(), || format!("home {o:?} {u}"));
        acc.eq(depart_end(&ends, u) as i64, c["depart"].as_i64().unwrap(), || format!("depart {o:?} {u}"));
    }
    let ends = airbase().ends();
    for c in out["real"].as_array().unwrap() {
        let u = f64_of(&c["u"]);
        acc.eq(home_end(&ends, u) as i64, c["home"].as_i64().unwrap(), || format!("real home {u}"));
        acc.eq(depart_end(&ends, u) as i64, c["depart"].as_i64().unwrap(), || format!("real depart {u}"));
    }
    assert!(acc.report() && acc.bad == 0);
}

#[test]
fn one_call_from_every_recorded_state() {
    let g = Golden::load("air/basehome.json");
    let l = airbase();
    let mut acc = Acc::new("homeAutopilot / sr71Home", Tol::DEFAULT);
    let (mut nc, mut ns) = (0, 0);
    for case in g.cases() {
        let Some(steps) = case["steps"].as_array() else { continue };
        let name = case["name"].as_str().unwrap();
        let kind = case["input"]["kind"].as_str().unwrap();
        for (k, st) in steps.iter().enumerate() {
            let at = |f: &str| format!("{name}#{k} {f}");
            let dt = f64_of(&st["dt"]);
            let mut msgs: Vec<String> = vec![];
            let mut say = |m: &str| msgs.push(m.to_string());
            if kind == "c130" {
                nc += 1;
                let mut s = c130state::load(&st["before"]);
                let mut h = hc(&st["H"]);
                let r = home_autopilot(&mut s, &mut h, l, dt, &gy, Some(&mut say));
                let w = &st["result"];
                for (f, x) in
                    [("pitch", r.pitch), ("roll", r.roll), ("yaw", r.yaw), ("brakeL", r.brake_l), ("brakeR", r.brake_r)]
                {
                    acc.val(x, &w[f], || at(f));
                }
                if !w["trimRate"].is_null() {
                    acc.val(r.trim_rate, &w["trimRate"], || at("trimRate"));
                }
                for (f, x) in [("lever", r.lever), ("throttle", r.throttle)] {
                    acc.eq(x.is_some(), w[f].is_array(), || at(f));
                    if let Some(x) = x {
                        for i in 0..4 {
                            acc.val(x[i], &w[f][i], || at(&format!("{f}[{i}]")));
                        }
                    }
                }
                acc.eq(r.tiller.is_some(), !w["tiller"].is_null(), || at("tiller"));
                if let Some(t) = r.tiller {
                    acc.val(t, &w["tiller"], || at("tiller"));
                }
                let want = c130state::load(&st["after"]);
                let (gn, wn) = (c130state::nums(&s), c130state::nums(&want));
                acc.eq(gn.iter().map(|x| &x.0).collect::<Vec<_>>(), wn.iter().map(|x| &x.0).collect(), || at("fields"));
                for (x, y) in gn.iter().zip(&wn) {
                    acc.num(x.1, y.1, || at(&x.0));
                }
                acc.eq(c130state::flags(&s), c130state::flags(&want), || at("flags"));
                acc.eq(s.flap_sel, want.flap_sel, || at("flapSel"));
                acc.eq(s.gear_cmd, want.gear_cmd, || at("gearCmd"));
                acc.eq(h, hc(&st["Hafter"]), || at("H"));
            } else {
                ns += 1;
                let mut a = sr71state::load(&st["before"]);
                let mut h = hs(&st["H"]);
                let mut c = sr71state::ctl_of(&st["ctl"]);
                let ph = sr71_home(&mut a, &mut h, l, dt, &gy, &mut c, Some(&mut say));
                acc.eq(ph, st["phase"].as_str().unwrap(), || at("phase"));
                let w = sr71state::ctl_of(&st["ctlAfter"]);
                for (f, x, y) in [
                    ("pitch", c.pitch, w.pitch),
                    ("roll", c.roll, w.roll),
                    ("yaw", c.yaw, w.yaw),
                    ("brakeL", c.brake_l, w.brake_l),
                    ("brakeR", c.brake_r, w.brake_r),
                    ("trimRate", c.trim_rate, w.trim_rate),
                ] {
                    acc.num(x, y, || at(f));
                }
                let (tg, tw) = (c.throttle.unwrap(), w.throttle.unwrap());
                acc.num(tg[0], tw[0], || at("throttle[0]"));
                acc.num(tg[1], tw[1], || at("throttle[1]"));
                let want = sr71state::load(&st["after"]);
                let (gn, wn) = (sr71state::nums(&a), sr71state::nums(&want));
                acc.eq(gn.iter().map(|x| &x.0).collect::<Vec<_>>(), wn.iter().map(|x| &x.0).collect(), || at("fields"));
                for (x, y) in gn.iter().zip(&wn) {
                    acc.num(x.1, y.1, || at(&x.0));
                }
                acc.eq(sr71state::flags(&a), sr71state::flags(&want), || at("flags"));
                acc.eq(a.ap.on, want.ap.on, || at("ap.on"));
                acc.eq(a.ap.pitch, want.ap.pitch, || at("ap.pitch"));
                acc.eq(a.ap.roll_hdg, want.ap.roll_hdg, || at("ap.roll"));
                acc.num(a.ap.alt, want.ap.alt, || at("ap.alt"));
                acc.num(a.ap.hdg, want.ap.hdg, || at("ap.hdg"));
                acc.eq(a.chute, want.chute, || at("chute"));
                let wh = hs(&st["Hafter"]);
                acc.eq(
                    (h.end, h.dumping, h.final_, h.flare, h.rollout),
                    (wh.end, wh.dumping, wh.final_, wh.flare, wh.rollout),
                    || at("H"),
                );
                acc.num(h.thr.unwrap(), wh.thr.unwrap(), || at("H.thr"));
            }
            acc.eq(msgs, says(&st["says"]), || at("says"));
        }
    }
    println!("{nc} C-130 calls, {ns} SR-71 calls");
    assert!(acc.report() && acc.bad == 0);
}
