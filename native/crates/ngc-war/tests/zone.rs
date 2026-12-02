//! sim/zone.js and units/armor/landinghard.js against the JS: native/golden/war/zone.json (tools/golden/war/zone.mjs).
//! The golden is one script on one fresh world: the lived-in world generates itself as the ground is asked, so the
//! test replays the queries in the exporter's order. `cargo test -p ngc-war --test zone -- --nocapture`.
mod common;

use common::Acc;
use ngc_core::jsmath::{hypot2, max, sin};
use ngc_golden::{Golden, Tol, f32_le_bytes, f64s, pairs, sha256_hex};
use ngc_war::SimZone;
use ngc_war::landinghard::{Hard, HardIsland, HardsGround, hards_h, on_hard, plan_hards};
use ngc_war::zone::{GRID_EXT, GRID_N, GRID_RES};
use serde_json::Value;

fn check_hard(acc: &mut Acc, h: &Hard, w: &Value, at: &str) {
    acc.eq(h.isl as i64, w["isl"].as_i64().unwrap(), || format!("{at}.isl"));
    acc.eq(h.name.as_str(), w["name"].as_str().unwrap(), || format!("{at}.name"));
    for (k, v) in [
        ("x", h.x),
        ("z", h.z),
        ("fx", h.fx),
        ("fz", h.fz),
        ("g", h.g),
        ("u0", h.u0),
        ("u1", h.u1),
        ("y0", h.y0),
        ("w", h.w),
        ("score", h.score),
        ("cost", h.cost),
        ("bx0", h.bx0),
        ("bx1", h.bx1),
        ("bz0", h.bz0),
        ("bz1", h.bz1),
        ("yaw", h.yaw),
    ] {
        acc.val(v, &w[k], || format!("{at}.{k}"));
    }
}

/// The whole script: zone, exact ground, sea lanes, the bake (hash of all 31.8 million f32), the baked ground in use.
#[test]
fn zone_script_matches() {
    let g = Golden::load("war/zone.json");
    let t0 = std::time::Instant::now();
    let mut z = SimZone::new();
    println!("createZone: {:.2} s", t0.elapsed().as_secs_f64());

    let c = g.case("grid");
    assert_eq!(c["output"]["RES"].as_f64().unwrap(), GRID_RES);
    assert_eq!(c["output"]["EXT"].as_f64().unwrap(), GRID_EXT);
    assert_eq!(c["output"]["N"].as_u64().unwrap() as usize, GRID_N);

    // ---- 1. bases, pads, hards (sines and cosines inside planHards: DEFAULT; integer heights EXACT)
    let mut acc = Acc::new("bases / pads / hards", Tol::DEFAULT);
    let bases = g.case("bases")["output"]["bases"].as_array().unwrap();
    assert_eq!(bases.len(), z.bases.len());
    for (b, w) in z.bases.iter().zip(bases) {
        acc.eq(b.kind, w["kind"].as_str().unwrap(), || format!("base {}", b.name));
        acc.eq(b.name, w["name"].as_str().unwrap(), || format!("base {}", b.name));
        acc.eq(b.tier as i64, w["tier"].as_i64().unwrap(), || format!("base {}.tier", b.name));
        acc.eq(b.isl as i64, w["isl"].as_i64().unwrap(), || format!("base {}.isl", b.name));
        for (k, v) in [("x", b.x), ("z", b.z), ("h", b.h)] {
            acc.val(v, &w[k], || format!("base {}.{k}", b.name));
        }
    }
    let pads = g.case("pads")["output"]["pads"].as_array().unwrap();
    assert_eq!(pads.len(), z.pads.len());
    for (i, (p, w)) in z.pads.iter().zip(pads).enumerate() {
        acc.eq(p.isl as i64, w["isl"].as_i64().unwrap(), || format!("pad {i}.isl"));
        for (k, v) in [("x", p.x), ("z", p.z), ("h", p.h), ("r0", p.r0), ("r1", p.r1), ("r", p.r)] {
            acc.val(v, &w[k], || format!("pad {i}.{k}"));
        }
    }
    let hards = g.case("hards")["output"]["hards"].as_array().unwrap();
    assert_eq!(hards.len(), z.hards.len(), "the same islands get a hard");
    for (i, (h, w)) in z.hards.iter().zip(hards).enumerate() {
        check_hard(&mut acc, h, w, &format!("hard {i}"));
    }
    assert!(acc.report());

    // ---- 2. the exact ground
    let c = g.case("terrainH0");
    let pts = pairs(&c["input"]["xz"]);
    let want = f64s(&c["output"]["v"]);
    let mut acc = Acc::new("terrainH0", Tol::DEFAULT);
    for (k, p) in pts.iter().enumerate() {
        acc.num(z.terrain_h0(p[0], p[1]), want[k], || format!("terrainH0 {p:?}"));
    }
    assert!(acc.report());
    let want = f64s(&g.case("exact")["output"]["v"]);
    let mut acc = Acc::new("exact", Tol::DEFAULT);
    for (k, p) in pts.iter().enumerate() {
        acc.num(z.exact(p[0], p[1]), want[k], || format!("exact {p:?}"));
    }
    assert!(acc.report());
    let c = g.case("exact.far");
    assert_eq!(z.bad.clone().unwrap_or_default(), c["output"]["bad_before"].as_str().unwrap());
    for (p, w) in pairs(&c["input"]["xz"]).iter().zip(f64s(&c["output"]["v"])) {
        assert_eq!(z.exact(p[0], p[1]), w);
    }
    assert_eq!(z.bad.as_deref().unwrap(), c["output"]["bad"].as_str().unwrap());

    // ---- 3. the sea lanes on the exact ground
    let c = &g.case("nav.exact")["output"];
    let ok: Vec<u8> = z.nav_ready().ok.clone();
    assert_eq!(ok, f64s(&c["wet"]).iter().map(|&v| v as u8).collect::<Vec<_>>(), "nav grid on the exact ground");
    assert_eq!(z.carrier_start.unwrap().to_vec(), f64s(&c["carrierStart"]));
    assert_eq!(z.enemy_start.unwrap().to_vec(), f64s(&c["enemyStart"]));

    // ---- 4. the bake: every cell, as f32 bytes
    let t1 = std::time::Instant::now();
    let t = z.bake();
    println!("bake: {} cells in {:.1} s", t.len(), t1.elapsed().as_secs_f64());
    let c = g.case("bake");
    let step = c["input"]["step"].as_u64().unwrap() as usize;
    let m = c["input"]["M"].as_u64().unwrap() as usize;
    let sub = f64s(&c["output"]["sub"]);
    let mut acc = Acc::new("bake, every 40th row and column", Tol::EXACT);
    for j in 0..m {
        for i in 0..m {
            acc.num(t[(j * step) * GRID_N + i * step] as f64, sub[j * m + i], || format!("bake ({i}, {j})"));
        }
    }
    acc.report();
    let (mut mn, mut mx, mut sum, mut wet) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64, 0u64);
    for &h in &t {
        let h = h as f64;
        if h < mn {
            mn = h;
        }
        if h > mx {
            mx = h;
        }
        sum += h;
        if h <= 0.0 {
            wet += 1;
        }
    }
    let o = &c["output"];
    println!("bake: min {mn} max {mx} mean {} wet {wet}", sum / t.len() as f64);
    assert_eq!(wet, o["wet"].as_u64().unwrap());
    assert_eq!(mn, o["min"].as_f64().unwrap());
    assert_eq!(mx, o["max"].as_f64().unwrap());
    let sha = sha256_hex(&f32_le_bytes(&t));
    assert_eq!(sha, o["sha256"].as_str().unwrap(), "the baked table's f32 bytes");
    println!("bake: SHA-256 of all {} f32 equal to the JS ({sha})", t.len());
    assert!(acc.bad == 0);

    // ---- 5. the baked ground in use
    z.use_grid(t);
    let c = g.case("terrainH.grid");
    let pts = pairs(&c["input"]["xz"]);
    let want = f64s(&c["output"]["v"]);
    let water = c["output"]["water"].as_array().unwrap();
    let mut acc = Acc::new("terrainH on the baked table", Tol::EXACT);
    for (k, p) in pts.iter().enumerate() {
        acc.num(z.terrain_h(p[0], p[1]), want[k], || format!("terrainH {p:?}"));
        acc.eq(z.is_water(p[0], p[1]), water[k].as_bool().unwrap(), || format!("isWater {p:?}"));
    }
    assert!(acc.report());
    let c = &g.case("nav.grid")["output"];
    let ok: Vec<u8> = z.nav_ready().ok.clone();
    assert_eq!(ok, f64s(&c["wet"]).iter().map(|&v| v as u8).collect::<Vec<_>>(), "nav grid on the baked ground");
    assert_eq!(z.carrier_start.unwrap().to_vec(), f64s(&c["carrierStart"]));
    assert_eq!(z.enemy_start.unwrap().to_vec(), f64s(&c["enemyStart"]));
}

/// planHards / hardsH / onHard on a synthetic archipelago (no lived-in world).
#[test]
fn synthetic_hards_match() {
    let g = Golden::load("war/zone.json");
    let c = g.case("synthetic");
    let isl: Vec<HardIsland> = c["input"]["islands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| HardIsland {
            name: i["name"].as_str().unwrap().into(),
            x: i["x"].as_f64().unwrap(),
            z: i["z"].as_f64().unwrap(),
            r: i["r"].as_f64().unwrap(),
        })
        .collect();
    struct Cones(Vec<HardIsland>);
    impl HardsGround for Cones {
        fn h(&mut self, x: f64, z: f64) -> f64 {
            let mut h = -8.0;
            for i in &self.0 {
                h = max(h, 30.0 - hypot2(x - i.x, z - i.z) * (30.0 / i.r) * 1.3 + sin(x * 0.05) * 0.4);
            }
            h
        }
    }
    let pads = [[isl[0].x + 20.0, isl[0].z]];
    let hards = plan_hards(&isl, &mut Cones(isl.clone()), &pads, &[]);
    let wh = c["output"]["hards"].as_array().unwrap();
    assert_eq!(hards.len(), wh.len());
    let mut acc = Acc::new("synthetic hards", Tol::DEFAULT);
    for (i, (h, w)) in hards.iter().zip(wh).enumerate() {
        check_hard(&mut acc, h, w, &format!("hard {i}"));
    }
    let pts = pairs(&c["input"]["xz"]);
    let hs = f64s(&c["input"]["h"]);
    let want = f64s(&c["output"]["hardsH"]);
    let on0 = f64s(&c["output"]["onHard0"]);
    let on5 = f64s(&c["output"]["onHard5"]);
    for (k, p) in pts.iter().enumerate() {
        acc.num(hards_h(&hards, p[0], p[1], hs[k]), want[k], || format!("hardsH {p:?}"));
        let idx = |o: Option<usize>| o.map(|i| i as f64).unwrap_or(-1.0);
        acc.num(idx(on_hard(&hards, p[0], p[1], 0.0)), on0[k], || format!("onHard {p:?}"));
        acc.num(idx(on_hard(&hards, p[0], p[1], 5.0)), on5[k], || format!("onHard(5) {p:?}"));
    }
    assert!(acc.report());
}
