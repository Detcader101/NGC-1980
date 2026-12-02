//! ngc-air's game-level missile against the JS: native/golden/air/gameproj.json (exporter tools/golden/air/gameproj.mjs).
//! Every record is one frame (decoyCheck then homeAAM) from a recorded missile and target.
//! `cargo test -p ngc-air --test gameproj_golden -- --nocapture`

mod common;

use ngc_air::gameproj::{Aam, AamTarget, Decoys, decoy_check, home_aam};
use ngc_golden::{Golden, Tol, Value, compare, f64_of};

fn aam(b: &Value) -> Aam {
    Aam {
        p: common::vec3(&b["p"]),
        v: common::vec3(&b["v"]),
        tgt: b["tgt"].as_u64().map(|x| x as usize),
        age: f64_of(&b["age"]),
        spd: f64_of(&b["spd"]),
        dc: common::opt(&b["dc"]),
    }
}
fn nums(b: &Aam) -> Vec<f64> {
    vec![b.p.x, b.p.y, b.p.z, b.v.x, b.v.y, b.v.z, b.age, b.spd, b.dc.unwrap_or(-1.0)]
}

#[test]
fn every_recorded_frame() {
    let g = Golden::load("air/gameproj.json");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let (mut n, mut drops, mut lost) = (0, 0, 0);
    for case in g.cases() {
        for s in case["steps"].as_array().unwrap() {
            n += 1;
            let mut b = aam(&s["before"]["b"]);
            let t = &s["before"]["t"];
            let tgt = AamTarget {
                p: common::vec3(&t["p"]),
                v: common::vec3(&t["v"]),
                dead: t["dead"].as_bool().unwrap(),
                dying: t["dying"].as_bool().unwrap(),
                gone: t["gone"].as_bool().unwrap(),
            };
            let mut u = Decoys { decoys: f64_of(&t["decoys"]), flares: common::opt(&t["flares"]) };
            let dice: Vec<f64> = s["dice"].as_array().unwrap().iter().map(f64_of).collect();
            let mut k = 0;
            let mut rnd = || {
                k += 1;
                dice[k - 1]
            };
            let has = b.tgt.is_some();
            let dropped = decoy_check(
                &mut b,
                if has { Some(tgt.p) } else { None },
                if has { Some(&mut u) } else { None },
                &mut rnd,
            );
            assert_eq!(dropped, s["dropped"].as_bool().unwrap());
            assert_eq!(k, dice.len(), "dice drawn");
            drops += dropped as usize;
            let t = if b.tgt.is_some() { Some(tgt) } else { None };
            home_aam(&mut b, t, 1.0 / 60.0);
            let w = aam(&s["after"]["b"]);
            assert_eq!(b.tgt, w.tgt, "target kept / lost");
            lost += (has && b.tgt.is_none()) as usize;
            got.extend(nums(&b));
            want.extend(nums(&w));
            got.extend([u.decoys, u.flares.unwrap_or(-1.0)]);
            want.extend([f64_of(&s["after"]["decoys"]), common::opt(&s["after"]["flares"]).unwrap_or(-1.0)]);
        }
    }
    println!("{n} frames, {drops} decoys dropped, {lost} locks lost");
    compare("homeAAM / decoyCheck", &got, &want, Tol::DEFAULT).assert_ok();
}
