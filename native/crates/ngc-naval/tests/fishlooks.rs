//! fishlooks.js against the JS: native/golden/naval/fishlooks.json (exporter tools/golden/naval/fishlooks.mjs). The
//! table, the atlas (SHA-256 of all of it, every 9th byte), fishPigment at 3,600 points.
//! `cargo test -p ngc-naval --test fishlooks -- --nocapture`

use ngc_golden::{Acc, Golden, Tol, f64_of, f64s, sha256_hex};
use ngc_naval::fishlooks::*;

#[test]
fn fish_looks() {
    let g = Golden::load("naval/fishlooks.json");
    let mut ex = Acc::new("fishlooks: table and atlas bytes (EXACT)", Tol::EXACT);
    let mut acc = Acc::new("fishPigment (Tol::DEFAULT: pow, sin, cos)", Tol::DEFAULT);
    let t = &g.case("table")["output"];
    let keys: Vec<String> =
        g.case("table")["input"]["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string()).collect();
    for (i, k) in keys.iter().enumerate() {
        let l = &FISH_LOOK[i];
        ex.eq(l.key, k.as_str(), || format!("FISH_LOOK[{i}].key"));
        let w = &t["FISH_LOOK"][k.as_str()];
        ex.eq(l.shape.to_vec(), f64s(&w["shape"]), || format!("{k}.shape"));
        ex.eq(l.tail.to_vec(), f64s(&w["tail"]), || format!("{k}.tail"));
        ex.eq(l.profile.to_vec(), f64s(&w["profile"]), || format!("{k}.profile"));
        ex.eq(
            [l.back, l.side, l.belly, l.fin].map(|x| x as u64).to_vec(),
            ["back", "side", "belly", "fin"].iter().map(|n| w[n].as_u64().unwrap()).collect::<Vec<_>>(),
            || format!("{k}.colours"),
        );
        ex.eq(l.pattern, w["pattern"].as_str().unwrap(), || format!("{k}.pattern"));
    }
    let kr: Vec<&str> = keys.iter().map(|s| s.as_str()).collect();
    let (data, w, h) = make_fish_pattern_atlas(&kr);
    let a = &g.case("atlas")["output"];
    ex.eq((w as u64, h as u64), (a["width"].as_u64().unwrap(), a["height"].as_u64().unwrap()), || "atlas size".into());
    ex.eq(sha256_hex(&data), a["sha"].as_str().unwrap().to_string(), || "atlas SHA-256".into());
    let every9: Vec<f64> = data.iter().step_by(9).map(|&b| b as f64).collect();
    let want = f64s(&a["every9"]);
    ex.eq(every9.len(), want.len(), || "every9.len".into());
    for (i, (g, w)) in every9.iter().zip(&want).enumerate() {
        ex.num(*g, *w, || format!("atlas byte {}", i * 9));
    }
    for (i, row) in g.case("pigment")["output"]["rows"].as_array().unwrap().iter().enumerate() {
        let c = fish_pigment(row[0].as_str().unwrap(), f64_of(&row[1]), f64_of(&row[2]));
        for (k, w) in f64s(&row[3]).iter().enumerate() {
            acc.num(c[k], *w, || format!("pigment {i}[{k}]"));
        }
    }
    assert!(ex.report() & acc.report());
}
