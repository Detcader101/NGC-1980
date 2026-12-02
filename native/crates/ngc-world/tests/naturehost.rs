//! renderkit/terrainmat.js `rkN2js` and `sstep` (the two the outcrops' host sample needs) against the JS:
//! native/golden/world/naturehost-terrainmat.json (tools/golden/world/naturehost-sample.mjs). The rest of
//! `ngc_world::naturehost` needs main.js's ground (the landing hards are ngc-war's): its golden tests are
//! `native/crates/ngc-war/tests/naturehost.rs`. `cargo test -p ngc-world --test naturehost -- --nocapture`.

use ngc_golden::{Golden, Tol, compare, f32_le_bytes, f64s, pairs, sha256_hex, triples};
use ngc_world::naturehost::{chunk_nature, rk_n2js, sstep};
use ngc_world::net::Net;

#[test]
fn rk_n2js_and_sstep_match() {
    let g = Golden::load("world/naturehost-terrainmat.json");
    let c = g.case("rkN2js");
    let xy = pairs(&c["input"]["xy"]);
    let got: Vec<f64> = xy.iter().map(|&[x, y]| rk_n2js(x, y)).collect();
    // only + - * floor and the remainder: bit for bit
    compare("rkN2js", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    let c = g.case("sstep");
    let abx = triples(&c["input"]["abx"]);
    let got: Vec<f64> = abx.iter().map(|&[a, b, x]| sstep(a, b, x)).collect();
    compare("sstep", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
}

/// Goal 5: what a streamed chunk hands the forest (forest, kinds, scrub), equal to the world worker's (chunkgen.js
/// buildChunk with nature), on one fresh generator in the exporter's order.
#[test]
fn chunk_nature_matches() {
    let g = Golden::load("world/naturehost-chunks.json");
    let mut net = Net::new();
    let mut hf = |n: &mut Net, x: f64, z: f64| n.island_h(x, z);
    let (mut trees, mut bushes) = (0, 0);
    let t0 = std::time::Instant::now();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let (ci, cj) = (c["input"]["ci"].as_i64().unwrap(), c["input"]["cj"].as_i64().unwrap());
        let n = chunk_nature(&mut net, ci, cj, &mut hf);
        let o = &c["output"];
        assert_eq!(n.forest.len() as u64 / 4, o["forestTrees"].as_u64().unwrap(), "{name} forestTrees");
        for (what, bytes, want) in
            [("forest", f32_le_bytes(&n.forest), &o["forest"]), ("scrub", f32_le_bytes(&n.scrub), &o["scrub"])]
        {
            assert_eq!(bytes.len() as u64 / 4, want["n"].as_u64().unwrap(), "{name} {what} length");
            assert_eq!(sha256_hex(&bytes), want["sha256"].as_str().unwrap(), "{name} {what} bytes");
        }
        let kinds: Vec<u8> = o["kinds"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect();
        assert_eq!(n.kinds, kinds, "{name} kinds");
        trees += n.kinds.len();
        bushes += n.scrub.len() / 4;
    }
    println!(
        "chunk_nature: {} chunks, {trees} trees and {bushes} bushes hash-equal, {:.3} s (a fresh generator)",
        g.cases().count(),
        t0.elapsed().as_secs_f64()
    );
}
