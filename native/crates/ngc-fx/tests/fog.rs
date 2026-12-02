//! ngc-fx fog.rs against the JS: native/golden/fx/fog.json (exporter tools/golden/fx/fog.mjs). `+ - * /`, floor,
//! ceil, hypot2 and `f32` / `u8` stores only: exact. "small": one call from each recorded state; "game" (N 112):
//! the calls in order, hashes of the three arrays after each.

use ngc_fx::fog::{Fog, Sight};
use ngc_golden::{Acc, Golden, Tol, f32_le_bytes, sha256_hex};
use serde_json::Value;

fn hex_bytes(v: &Value) -> Vec<u8> {
    let s = v.as_str().unwrap().as_bytes();
    let nib = |c: u8| (c as char).to_digit(16).unwrap() as u8;
    s.chunks(2).map(|p| nib(p[0]) << 4 | nib(p[1])).collect()
}
fn hex_f32(v: &Value) -> Vec<f32> {
    hex_bytes(v).chunks(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn sight(s: &Value) -> Sight {
    Sight { x: n(&s["x"]), z: n(&s["z"]), r: n(&s["r"]), until: s["until"].as_f64().unwrap_or(f64::INFINITY) }
}

fn apply(fog: &mut Fog, op: &Value) {
    let now = op["now"].as_f64().unwrap_or(0.0);
    match op["f"].as_str().unwrap() {
        "update" => {
            let src: Vec<(f64, f64, f64)> =
                op["sources"].as_array().unwrap().iter().map(|s| (n(&s["x"]), n(&s["z"]), n(&s["r"]))).collect();
            fog.update(&src, now);
        }
        "intel" => fog.intel.push(sight(&op["s"])),
        "explore" => fog.explore(n(&op["x"]), n(&op["z"]), n(&op["r"]), now),
        "enabled" => fog.enabled = op["on"].as_bool().unwrap(),
        "reset" => fog.reset(),
        "init" => {}
        f => panic!("op {f}"),
    }
}

fn queries(acc: &mut Acc, fog: &Fog, q: &Value, at: &str) {
    for (i, p) in q["pts"].as_array().unwrap().iter().enumerate() {
        let (x, z) = (n(&p[0]), n(&p[1]));
        acc.eq(fog.visible_at(x, z), q["visible"][i].as_bool().unwrap(), || format!("{at} visibleAt[{i}]"));
        acc.eq(fog.explored_at(x, z), q["explored"][i].as_bool().unwrap(), || format!("{at} exploredAt[{i}]"));
    }
}

#[test]
fn fog_of_war_matches_the_js() {
    let g = Golden::load("fx/fog.json");
    let mut acc = Acc::new("fog", Tol::EXACT);
    let c = g.case("small");
    let (bound, size) = (n(&c["input"]["bound"]), c["input"]["N"].as_u64().unwrap() as usize);
    let steps = c["steps"].as_array().unwrap();
    for k in 1..steps.len() {
        let s = &steps[k - 1]["state"];
        let mut fog = Fog::new(bound, size);
        fog.enabled = s["enabled"].as_bool().unwrap();
        fog.intel = s["intel"].as_array().unwrap().iter().map(sight).collect();
        fog.vis = hex_f32(&s["vis"]);
        fog.exp = hex_f32(&s["exp"]);
        fog.data = hex_bytes(&s["data"]);
        apply(&mut fog, &steps[k]["op"]);
        let w = &steps[k]["state"];
        let at = format!("small step {k}");
        for (name, got, want) in [("vis", &fog.vis, hex_f32(&w["vis"])), ("exp", &fog.exp, hex_f32(&w["exp"]))] {
            for (i, (g, w)) in got.iter().zip(&want).enumerate() {
                acc.num(*g as f64, *w as f64, || format!("{at} {name}[{i}]"));
            }
        }
        for (i, (g, w)) in fog.data.iter().zip(hex_bytes(&w["data"])).enumerate() {
            acc.eq(*g, w, || format!("{at} data[{i}]"));
        }
        acc.eq(fog.intel.clone(), w["intel"].as_array().unwrap().iter().map(sight).collect(), || format!("{at} intel"));
        acc.eq(fog.enabled, w["enabled"].as_bool().unwrap(), || format!("{at} enabled"));
        queries(&mut acc, &fog, &steps[k]["q"], &at);
    }
    let c = g.case("game");
    let mut fog = Fog::new(n(&c["input"]["bound"]), c["input"]["N"].as_u64().unwrap() as usize);
    for (k, s) in c["steps"].as_array().unwrap().iter().enumerate() {
        apply(&mut fog, &s["op"]);
        let at = format!("game step {k}");
        acc.eq(sha256_hex(&f32_le_bytes(&fog.vis)), s["vis"].as_str().unwrap().to_string(), || format!("{at} vis"));
        acc.eq(sha256_hex(&f32_le_bytes(&fog.exp)), s["exp"].as_str().unwrap().to_string(), || format!("{at} exp"));
        acc.eq(sha256_hex(&fog.data), s["data"].as_str().unwrap().to_string(), || format!("{at} data"));
        acc.eq(fog.intel.len() as u64, s["intel"].as_u64().unwrap(), || format!("{at} intel"));
        queries(&mut acc, &fog, &s["q"], &at);
    }
    assert!(acc.report());
}
