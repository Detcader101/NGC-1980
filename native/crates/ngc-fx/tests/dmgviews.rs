//! ngc-fx dmgviews.rs against the JS: native/golden/fx/dmgviews.json (exporter tools/golden/fx/dmgviews.mjs): for each
//! damage state, the emit calls each view makes (id, model-frame point, kind, strength), in order. `+ - *` only: exact.

use ngc_fx::dmgviews::{C130Damage, Ch46Damage, Sr71Damage, c130, ch46, sr71};
use ngc_golden::{Acc, Golden, Tol};
use serde_json::Value;

fn n(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}
fn t(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| v.as_f64().is_some_and(|x| x != 0.0))
}
fn n4(v: &Value) -> [f64; 4] {
    [n(&v[0]), n(&v[1]), n(&v[2]), n(&v[3])]
}

type Call = (&'static str, [f64; 3], &'static str, f64);

fn compare(acc: &mut Acc, case: &str, step: usize, got: &[Call], want: &Value) {
    let want = want.as_array().unwrap();
    acc.eq(got.len(), want.len(), || format!("{case}[{step}] calls"));
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let at = || format!("{case}[{step}].calls[{i}]");
        acc.eq(g.0, w["id"].as_str().unwrap(), || format!("{} id", at()));
        acc.eq(g.2, w["kind"].as_str().unwrap(), || format!("{} kind", at()));
        for j in 0..3 {
            acc.num(g.1[j], n(&w["at"][j]), || format!("{} at[{j}]", at()));
        }
        acc.num(g.3, n(&w["k"]), || format!("{} k", at()));
    }
}

#[test]
fn damage_views_emit_as_the_js() {
    let g = Golden::load("fx/dmgviews.json");
    let mut acc = Acc::new("damage views", Tol::EXACT);
    for (i, s) in g.case("ch46")["steps"].as_array().unwrap().iter().enumerate() {
        let p = &s["input"];
        let (h, e) = (&p["hp"], &p["S"]["eng"]);
        let d = Ch46Damage {
            fire: [t(&p["dmg"]["fire"][0]), t(&p["dmg"]["fire"][1])],
            eng: [n(&h["eng1"]), n(&h["eng2"])],
            lit: [t(&e[0]["lit"]), t(&e[1]["lit"])],
            fxmsn: n(&h["fxmsn"]),
            axmsn: n(&h["axmsn"]),
            fuel_hp: n(&h["fuel"]),
            hyd: n(&h["hyd"]),
            hyd2: h["hyd2"].as_f64(),
            rpm: n(&p["S"]["rpm"]),
            fuel: n(&p["fuel"]),
        };
        let mut calls: Vec<Call> = Vec::new();
        ch46(&d, n(&p["dt"]), &mut |id, at, kind, k| calls.push((id, at, kind, k)));
        compare(&mut acc, "ch46", i, &calls, &s["calls"]);
    }
    for (i, s) in g.case("c130")["steps"].as_array().unwrap().iter().enumerate() {
        let (dd, ss) = (&s["input"]["D"], &s["input"]["S"]);
        let h = &dd["hp"];
        let d = C130Damage {
            fire: [0, 1, 2, 3].map(|k| t(&dd["fire"][k])),
            eng: [n(&h["eng1"]), n(&h["eng2"]), n(&h["eng3"]), n(&h["eng4"])],
            run: [0, 1, 2, 3].map(|k| t(&ss["eng"][k]["run"])),
            n: [0, 1, 2, 3].map(|k| n(&ss["eng"][k]["N"])),
            oil_leak: n4(&dd["oilLeak"]),
            oil_q: n4(&dd["oilQ"]),
            leak_l: n(&dd["leakL"]),
            leak_r: n(&dd["leakR"]),
            fuel: n(&ss["fuel"]),
            hyd_util: n(&h["hydUtil"]),
            hyd_boost: n(&h["hydBoost"]),
            hyd_q_util: n(&dd["hydQ"]["util"]),
            hyd_q_boost: n(&dd["hydQ"]["boost"]),
        };
        let mut calls: Vec<Call> = Vec::new();
        c130(&d, n(&s["input"]["dt"]), &mut |id, at, kind, k| calls.push((id, at, kind, k)));
        compare(&mut acc, "c130", i, &calls, &s["calls"]);
    }
    for (i, s) in g.case("sr71")["steps"].as_array().unwrap().iter().enumerate() {
        let (dd, a) = (&s["input"]["D"], &s["input"]["A"]);
        let (h, q) = (&dd["hp"], &dd["hydQ"]);
        let d = Sr71Damage {
            fire: [t(&dd["fire"][0]), t(&dd["fire"][1])],
            eng: [n(&h["engL"]), n(&h["engR"])],
            run: [t(&a["eng"][0]["run"]), t(&a["eng"][1]["run"])],
            hyd_ab: [n(&h["hydA"]), n(&h["hydB"])],
            hyd_lr: [n(&h["hydL"]), n(&h["hydR"])],
            hyd_q_ab: [n(&q["A"]), n(&q["B"])],
            hyd_q_lr: [n(&q["L"]), n(&q["R"])],
            leak: n(&dd["leak"]),
            fuel: n(&a["fuel"]),
        };
        let mut calls: Vec<Call> = Vec::new();
        sr71(&d, n(&s["input"]["dt"]), &mut |id, at, kind, k| calls.push((id, at, kind, k)));
        compare(&mut acc, "sr71", i, &calls, &s["calls"]);
    }
    assert!(acc.report());
}
