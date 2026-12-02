//! fishsim.js's tables and pure helpers against the JS: native/golden/naval/fishsim.json (exporter
//! tools/golden/naval/fishsim.mjs). `cargo test -p ngc-naval --test fishsim -- --nocapture`

use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_naval::fishsim::*;

#[test]
fn fish_tables_and_helpers() {
    let g = Golden::load("naval/fishsim.json");
    let mut ex = Acc::new("fishsim tables (EXACT)", Tol::EXACT);
    let mut acc = Acc::new("subOffset / tailBeatHz (Tol::DEFAULT)", Tol::DEFAULT);
    let t = &g.case("tables")["output"];
    let sp = t["SPECIES"].as_array().unwrap();
    ex.eq(sp.len(), SPECIES.len(), || "SPECIES.len".into());
    let str_or = |v: &Value| v.as_str().unwrap_or("").to_string();
    for (s, w) in SPECIES.iter().zip(sp) {
        let k = s.key;
        ex.eq(
            (s.key, s.name, s.draw, s.role),
            (
                w["key"].as_str().unwrap(),
                w["name"].as_str().unwrap(),
                w["draw"].as_str().unwrap(),
                w["role"].as_str().unwrap(),
            ),
            || format!("{k} names"),
        );
        for (n, a) in [("len", s.len), ("n", s.n), ("water", s.water), ("band", s.band)] {
            ex.eq(a.to_vec(), f64s(&w[n]), || format!("{k}.{n}"));
        }
        for (n, a) in [
            ("bottom", s.bottom),
            ("storm", s.storm),
            ("cruise", s.cruise),
            ("burst", s.burst),
            ("nnd", s.nnd),
            ("view", s.view),
            ("agility", s.agility),
            ("shy", s.shy),
            ("calm", s.calm),
            ("weight", s.weight),
            ("max", s.max),
        ] {
            ex.val(a, &w[n], || format!("{k}.{n}"));
        }
        for (n, a) in [("jumpy", s.jumpy), ("home", s.home), ("curious", s.curious)] {
            ex.num(a, w.get(n).map_or(0.0, f64_of), || format!("{k}.{n}"));
        }
        ex.eq(
            (s.ball, s.fad, s.scav),
            (
                w["ball"].as_bool().unwrap_or(false),
                w["fad"].as_bool().unwrap_or(false),
                w["scav"].as_bool().unwrap_or(false),
            ),
            || format!("{k} flags"),
        );
        ex.eq(s.leap.to_string(), str_or(&w["leap"]), || format!("{k}.leap"));
        let hunts: Vec<String> = w["hunts"]
            .as_array()
            .map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect())
            .unwrap_or_default();
        ex.eq(s.hunts.iter().map(|x| x.to_string()).collect::<Vec<_>>(), hunts, || format!("{k}.hunts"));
    }
    for (q, m, s) in QUALITY {
        ex.num(m, f64_of(&t["QUALITY"][q]["MAX_FISH"]), || format!("QUALITY.{q}"));
        ex.num(s, f64_of(&t["QUALITY"][q]["MAX_SCHOOLS"]), || format!("QUALITY.{q}"));
    }
    ex.eq(SUB as u64, t["SUB"].as_u64().unwrap(), || "SUB".into());
    for (k, b) in SUB_BASE.iter().enumerate() {
        ex.eq(b.to_vec(), f64s(&t["SUB_BASE"][k]), || format!("SUB_BASE[{k}]"));
    }
    let h = &g.case("helpers")["output"];
    for (i, row) in h["sub"].as_array().unwrap().iter().enumerate() {
        let o = sub_offset(f64_of(&row[0]), row[1].as_u64().unwrap() as usize);
        for (k, w) in f64s(&row[2]).iter().enumerate() {
            acc.num(o[k], *w, || format!("subOffset {i}[{k}]"));
        }
    }
    for (i, row) in h["tail"].as_array().unwrap().iter().enumerate() {
        ex.num(tail_beat_hz(f64_of(&row[0]), f64_of(&row[1])), f64_of(&row[2]), || format!("tailBeatHz {i}"));
    }
    assert!(ex.report() & acc.report());
}
