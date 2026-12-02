//! ngc-core against the JS: native/golden/core/*.json (exporters: tools/golden/core/).
//! Run with `cargo test -p ngc-core -- --nocapture` to see the bit-identical shares.

use ngc_core::jsmath as m;
use ngc_core::rng::{Mulberry32, Sfc32, hash2, seed_of};
use ngc_golden::{Golden, Tol, Value, compare, f64s, pairs, triples};

fn seed_u32(v: &Value) -> u32 {
    m::to_uint32(v.as_f64().expect("seed"))
}

#[test]
fn generators_match_js_bit_for_bit() {
    let g = Golden::load("core/rng.json");
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let input = &c["input"];
        let out = &c["output"];
        if name.starts_with("mulberry32/") {
            let mut r = Mulberry32::new(seed_u32(&input["seed"]));
            let got: Vec<f64> = (0..f64s(&out["v"]).len()).map(|_| r.next_f64()).collect();
            compare(name, &got, &f64s(&out["v"]), Tol::EXACT).assert_ok();
        } else if name.starts_with("world.rng/") {
            let mut r = Mulberry32::world(m::to_int32(input["seed"].as_f64().unwrap()));
            let got: Vec<f64> = (0..f64s(&out["v"]).len()).map(|_| r.next_f64()).collect();
            compare(name, &got, &f64s(&out["v"]), Tol::EXACT).assert_ok();
            // then the helper calls, interleaved exactly as the exporter made them
            let (lo, hi) = (f64s(&input["range"])[0], f64s(&input["range"])[1]);
            let (ilo, ihi) = (f64s(&input["int"])[0], f64s(&input["int"])[1]);
            let len = input["pick_len"].as_u64().unwrap() as usize;
            let p = input["chance"].as_f64().unwrap();
            let (mut range, mut int, mut pick, mut chance) = (vec![], vec![], vec![], vec![]);
            for _ in 0..f64s(&out["range"]).len() {
                range.push(r.range(lo, hi));
                int.push(r.int(ilo, ihi));
                pick.push(r.pick_index(len) as f64);
                chance.push(if r.chance(p) { 1.0 } else { 0.0 });
            }
            compare(&format!("{name} range"), &range, &f64s(&out["range"]), Tol::EXACT).assert_ok();
            compare(&format!("{name} int"), &int, &f64s(&out["int"]), Tol::EXACT).assert_ok();
            compare(&format!("{name} pick"), &pick, &f64s(&out["pick"]), Tol::EXACT).assert_ok();
            compare(&format!("{name} chance"), &chance, &f64s(&out["chance"]), Tol::EXACT).assert_ok();
        } else if name == "hash2" {
            let got: Vec<f64> = triples(&input["ijs"]).iter().map(|t| hash2(t[0], t[1], t[2])).collect();
            compare(name, &got, &f64s(&out["v"]), Tol::EXACT).assert_ok();
        } else if name == "seedOf" {
            let got: Vec<f64> = triples(&input["xzs"]).iter().map(|t| seed_of(t[0], t[1], t[2]) as f64).collect();
            compare(name, &got, &f64s(&out["v"]), Tol::EXACT).assert_ok();
        } else if name.starts_with("sfc32/") {
            let mut r = Sfc32::new(seed_u32(&input["seed"]));
            let got: Vec<f64> = (0..f64s(&out["v"]).len()).map(|_| r.next_f64()).collect();
            compare(name, &got, &f64s(&out["v"]), Tol::EXACT).assert_ok();
        } else if name.starts_with("stream/") {
            let mut r = Sfc32::stream(input["seed"].as_f64().unwrap(), input["salt"].as_f64().unwrap());
            let got: Vec<f64> = (0..f64s(&out["v"]).len()).map(|_| r.next_f64()).collect();
            compare(name, &got, &f64s(&out["v"]), Tol::EXACT).assert_ok();
        } else {
            panic!("core/rng.json: no test for case {name}");
        }
    }
}

#[test]
fn exact_maths_matches_js_bit_for_bit() {
    let g = Golden::load("core/jsmath.json");
    let one = |name: &str, f: &dyn Fn(f64) -> f64| {
        let c = g.case(name);
        let got: Vec<f64> = f64s(&c["input"]["x"]).iter().map(|&x| f(x)).collect();
        compare(name, &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    };
    one("round", &m::round);
    one("toInt32", &|x| m::to_int32(x) as f64);
    one("toUint32", &|x| m::to_uint32(x) as f64);
    one("fround", &m::fround);
    let c = g.case("hypot2");
    let got: Vec<f64> = pairs(&c["input"]["xy"]).iter().map(|p| m::hypot2(p[0], p[1])).collect();
    compare("hypot2", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    let c = g.case("hypot3");
    let got: Vec<f64> = triples(&c["input"]["xyz"]).iter().map(|p| m::hypot3(p[0], p[1], p[2])).collect();
    compare("hypot3", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    for n in [1, 2, 3, 4, 5, 7] {
        let name = format!("hypot/{n}");
        let c = g.case(&name);
        let got: Vec<f64> = c["input"]["rows"].as_array().unwrap().iter().map(|r| m::hypot(&f64s(r))).collect();
        compare(&name, &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
        if n == 4 {
            let got4: Vec<f64> = c["input"]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    let a = f64s(r);
                    m::hypot4(a[0], a[1], a[2], a[3])
                })
                .collect();
            assert_eq!(got, got4);
        }
    }
    let c = g.case("imul");
    let got: Vec<f64> = pairs(&c["input"]["ab"]).iter().map(|p| m::imul(p[0] as i32, p[1] as i32) as f64).collect();
    compare("imul", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
}

#[test]
fn transcendental_maths_matches_js_within_tolerance() {
    let g = Golden::load("core/jsmath.json");
    println!("JS engine: node {} / V8 {}", g.doc["node"], g.doc["v8"]);
    let one = |name: &str, f: &dyn Fn(f64) -> f64| {
        let c = g.case(name);
        let got: Vec<f64> = f64s(&c["input"]["x"]).iter().map(|&x| f(x)).collect();
        compare(name, &got, &f64s(&c["output"]["v"]), Tol::DEFAULT).assert_ok();
    };
    one("sin", &m::sin);
    one("cos", &m::cos);
    one("tan", &m::tan);
    one("atan", &m::atan);
    one("asin", &m::asin);
    one("acos", &m::acos);
    one("exp", &m::exp);
    one("tanh", &m::tanh);
    one("cbrt", &m::cbrt);
    one("log", &m::log);
    one("log2", &m::log2);
    one("log10", &m::log10);
    one("expm1", &m::expm1);
    let c = g.case("atan2");
    let got: Vec<f64> = pairs(&c["input"]["yx"]).iter().map(|p| m::atan2(p[0], p[1])).collect();
    compare("atan2", &got, &f64s(&c["output"]["v"]), Tol::DEFAULT).assert_ok();
    let c = g.case("pow");
    let got: Vec<f64> = pairs(&c["input"]["xy"]).iter().map(|p| m::pow(p[0], p[1])).collect();
    compare("pow", &got, &f64s(&c["output"]["v"]), Tol::DEFAULT).assert_ok();
}
