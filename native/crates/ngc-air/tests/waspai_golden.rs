//! ngc-air's WASP mind against the JS: native/golden/air/waspai.json (exporter tools/golden/air/waspai.mjs). Every
//! record is one `AI.step` from a recorded state in the recorded dev world, with the dice the JS drew; and
//! `waspTiltLimit`. `cargo test -p ngc-air --test waspai_golden -- --nocapture`

mod devworld;

use devworld::DevWorld;
use ngc_air::rotary::wasp::Wasp;
use ngc_air::rotary::waspai::{
    Hide, Me, Pass, WaspAi, WaspCmd, WaspCtx, WaspMode, WaspOpts, WaspTarget, wasp_tilt_limit,
};
use ngc_golden::{Golden, Tol, Value, compare, f64_of};

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn me(v: &Value) -> Option<Me> {
    if v.is_null() {
        return None;
    }
    let n = |k: &str| f64_of(&v[k]);
    Some(Me { x: n("x"), y: n("y"), z: n("z"), vx: n("vx"), vy: n("vy"), vz: n("vz"), yaw: n("yaw") })
}
fn opts(o: &Value) -> WaspOpts {
    WaspOpts {
        id: opt(&o["id"]),
        slot: opt(&o["slot"]),
        slots: opt(&o["slots"]),
        home: o["home"].as_array().map(|h| [f64_of(&h[0]), f64_of(&h[1])]),
    }
}
fn load(s: &Value, o: WaspOpts) -> WaspAi {
    let mut a = WaspAi::new(o);
    a.mode = WaspMode::parse(s["mode"].as_str().unwrap());
    a.t = f64_of(&s["t"]);
    let c = &s["cmd"];
    a.cmd = WaspCmd { vx: f64_of(&c["vx"]), vz: f64_of(&c["vz"]), vy: f64_of(&c["vy"]), hdg: f64_of(&c["hdg"]) };
    a.fire = s["fire"].as_bool().unwrap();
    a.aim_ok = s["aimOk"].as_bool().unwrap();
    a.sweep = f64_of(&s["sweep"]);
    a.look = opt(&s["look"]);
    a.pass = if s["pass"].is_object() {
        let p = &s["pass"];
        Some(Pass {
            side: f64_of(&p["side"]),
            off: f64_of(&p["off"]),
            start: f64_of(&p["start"]),
            done: if p["done"].is_boolean() { None } else { Some(f64_of(&p["done"])) },
            bearing: f64_of(&p["bearing"]),
        })
    } else {
        None
    };
    a.hide = if s["hide"].is_object() {
        let h = &s["hide"];
        Some(Hide { x: f64_of(&h["x"]), y: f64_of(&h["y"]), z: f64_of(&h["z"]) })
    } else {
        None
    };
    a
}
fn nums(a: &WaspAi) -> (Vec<f64>, String) {
    let mut v = vec![a.t, a.cmd.vx, a.cmd.vz, a.cmd.vy, a.cmd.hdg, a.sweep];
    v.extend(a.look);
    if let Some(p) = a.pass {
        v.extend([p.side, p.off, p.start, p.bearing]);
        v.extend(p.done);
    }
    if let Some(h) = a.hide {
        v.extend([h.x, h.y, h.z]);
    }
    let f = format!(
        "{:?} fire {} aim {} look {} pass {:?} hide {}",
        a.mode,
        a.fire,
        a.aim_ok,
        a.look.is_some(),
        a.pass.map(|p| p.done.is_some()),
        a.hide.is_some()
    );
    (v, f)
}

#[test]
fn every_recorded_step() {
    let g = Golden::load("air/waspai.json");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let (mut n, mut draws) = (0, 0);
    let mut modes = std::collections::BTreeMap::new();
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        let os: Vec<WaspOpts> = case["input"]["o"].as_array().unwrap().iter().map(opts).collect();
        for (i, s) in case["steps"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let at = format!("{name}#{i}");
            let k = s["k"].as_u64().unwrap() as usize;
            let d: Vec<[f64; 5]> = s["decks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| ["x", "z", "yaw", "sp", "w"].map(|k| f64_of(&d[k])))
                .collect();
            let world = DevWorld::with_decks([d[0], d[1]]);
            let mut ai = load(&s["before"], os[k]);
            *modes.entry(ai.mode.as_str()).or_insert(0) += 1;
            let m = me(&s["me"]).unwrap();
            let tgt = if s["tgt"].is_object() {
                let t = &s["tgt"];
                Some(WaspTarget {
                    x: f64_of(&t["x"]),
                    y: f64_of(&t["y"]),
                    z: f64_of(&t["z"]),
                    vx: opt(&t["vx"]),
                    vy: opt(&t["vy"]),
                    vz: opt(&t["vz"]),
                })
            } else {
                None
            };
            let c = &s["ctx"];
            let ctx = WaspCtx {
                reach: opt(&c["reach"]),
                ambush: c["ambush"].as_bool().unwrap_or(false),
                time: opt(&c["time"]),
                others: c["others"].as_array().map(|a| a.iter().map(me).collect()),
                me_index: c["meIndex"].as_i64().filter(|x| *x >= 0).map(|x| x as usize),
                los: c["los"].as_bool(),
            };
            let dice: Vec<f64> = s["dice"].as_array().unwrap().iter().map(f64_of).collect();
            let mut used = 0;
            let mut rnd = || {
                used += 1;
                dice[used - 1]
            };
            let cmd = ai.step(&m, tgt.as_ref(), f64_of(&s["dt"]), &world, &ctx, &mut rnd);
            assert_eq!(used, dice.len(), "{at}: dice drawn");
            draws += used;
            let w = load(&s["after"], os[k]);
            let (gv, gf) = nums(&ai);
            let (wv, wf) = nums(&w);
            assert_eq!(gf, wf, "{at}: flags");
            got.extend(gv);
            want.extend(wv);
            let wc = &s["cmd"];
            got.extend([cmd.vx, cmd.vz, cmd.vy, cmd.hdg]);
            want.extend(["vx", "vz", "vy", "hdg"].map(|k| f64_of(&wc[k])));
        }
        for r in case["tilt"].as_array().unwrap() {
            let mut s = Wasp::new(9.81);
            s.rho = f64_of(&r["rho"]);
            s.extra = opt(&r["extra"]);
            got.push(wasp_tilt_limit(&s, f64_of(&r["stVy"]), opt(&r["cmdVy"]), 9.81));
            want.push(f64_of(&r["out"]));
        }
    }
    println!("{n} WASP AI steps ({draws} dice), from modes {modes:?}");
    compare("WASP AI steps and tilt limits", &got, &want, Tol::DEFAULT).assert_ok();
}
