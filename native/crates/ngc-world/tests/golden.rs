//! ngc-world against the JS: native/golden/world/*.json (exporter: tools/golden/world/terrain.mjs).
//! Run with `cargo test -p ngc-world -- --nocapture` to see the bit-identical shares.

use ngc_golden::{Golden, Tol, compare, f32_le_bytes, f64s, pairs, sha256_hex};
use ngc_world::{ZONE_C, ZONE_E, ZONE_N, fbm, noise, ridged, wild_h, zone};

/// Noise, fbm and ridged use only `+ - * /` and `floor`: they must be the JS bits.
#[test]
fn noise_family_is_bit_identical() {
    let g = Golden::load("world/noise.json");
    let c = g.case("noise");
    let got: Vec<f64> = pairs(&c["input"]["xz"]).iter().map(|p| noise(p[0], p[1])).collect();
    compare("noise", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    for oct in [2u32, 3, 4, 5] {
        let c = g.case(&format!("fbm{oct}"));
        let got: Vec<f64> = pairs(&c["input"]["xz"]).iter().map(|p| fbm(p[0], p[1], oct)).collect();
        compare(&format!("fbm{oct}"), &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
        let c = g.case(&format!("ridged{oct}"));
        let got: Vec<f64> = pairs(&c["input"]["xz"]).iter().map(|p| ridged(p[0], p[1], oct)).collect();
        compare(&format!("ridged{oct}"), &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    }
}

/// The land outside the zone has sines and cosines in it (the rolling hills): tolerance, exact share reported.
#[test]
fn wild_land_matches() {
    let g = Golden::load("world/noise.json");
    let c = g.case("wildH");
    let got: Vec<f64> = pairs(&c["input"]["xz"]).iter().map(|p| wild_h(p[0], p[1])).collect();
    compare("wildH", &got, &f64s(&c["output"]["v"]), Tol::DEFAULT).assert_ok();
}

/// Point queries on the baked zone. The grid is stored in `f32` on both sides, so a last-bit difference in a
/// transcendental function upstream either vanishes in the rounding or moves a height by one `f32` step (about 1e-5 m
/// at 100 m): the height tolerance is `Tol::F32`.
#[test]
fn zone_queries_match() {
    let g = Golden::load("world/terrain.zone.json");
    let z = zone();
    let c = g.case("zoneH");
    let pts = pairs(&c["input"]["xz"]);
    let got: Vec<f64> = pts.iter().map(|p| z.height(p[0], p[1])).collect();
    compare("zoneH", &got, &f64s(&c["output"]["v"]), Tol::F32).assert_ok();

    let c = g.case("zoneSurfId");
    let got: Vec<f64> = pairs(&c["input"]["xz"]).iter().map(|p| z.surf_id(p[0], p[1]) as f64).collect();
    let st = compare("zoneSurfId", &got, &f64s(&c["output"]["v"]), Tol::EXACT);
    println!("{}", st.summary());
    // a surface id sits behind thresholds on the slope: allow one sample in a thousand to land on the other side
    assert!(st.bad * 1000 <= st.n, "{}", st.summary());

    let c = g.case("planAt");
    let pts = pairs(&c["input"]["xz"]);
    let plan: Vec<_> = pts.iter().map(|p| z.plan_at(p[0], p[1])).collect();
    let field = |name: &str, f: &dyn Fn(&ngc_world::PlanSample) -> f64| {
        let got: Vec<f64> = plan.iter().map(f).collect();
        compare(&format!("planAt.{name}"), &got, &f64s(&c["output"][name]), Tol::F32).assert_ok();
    };
    field("s", &|p| p.s);
    field("R", &|p| p.r);
    field("wb", &|p| p.wb);
    field("wc", &|p| p.wc);
    field("riv", &|p| p.riv); // NaN where the JS is NaN (the stale river state, carried on purpose)
}

/// The whole grid: statistics, then every 8th row and column value by value.
#[test]
fn zone_grid_matches() {
    let g = Golden::load("world/terrain.zone.json");
    let c = g.case("grid");
    assert_eq!(c["input"]["N"].as_u64().unwrap() as usize, ZONE_N);
    assert_eq!(c["input"]["C"].as_f64().unwrap(), ZONE_C);
    assert_eq!(c["input"]["E"].as_f64().unwrap(), ZONE_E);
    let (h, s) = zone().grid();
    let out = &c["output"];
    let (mut min, mut max, mut sum, mut land) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64, 0u64);
    let mut surf = [0u64; 8];
    for (k, &v) in h.iter().enumerate() {
        let v = v as f64;
        if v < min {
            min = v;
        }
        if v > max {
            max = v;
        }
        sum += v;
        if v > 0.0 {
            land += 1;
        }
        surf[s[k] as usize] += 1;
    }
    let mean = sum / h.len() as f64;
    println!("grid: min {min} max {max} mean {mean} land cells {land} surfaces {surf:?}");
    assert!(Tol::F32.ok(min, out["min"].as_f64().unwrap()), "min {min}");
    assert!(Tol::F32.ok(max, out["max"].as_f64().unwrap()), "max {max}");
    assert!(Tol::F32.ok(mean, out["mean"].as_f64().unwrap()), "mean {mean}");
    let want_land = out["land_cells"].as_u64().unwrap();
    assert!(land.abs_diff(want_land) * 100_000 <= want_land, "land cells {land}, JS {want_land}");
    let want_surf = f64s(&out["surf_cells"]);
    for (i, &n) in surf.iter().enumerate() {
        let w = want_surf[i] as u64;
        assert!(n.abs_diff(w) * 10_000 <= w.max(10_000), "surface {i}: {n} cells, JS {w}");
    }

    let g = Golden::load("world/terrain.grid.json");
    let c = g.case("coarse");
    let step = c["input"]["step"].as_u64().unwrap() as usize;
    let m = c["input"]["M"].as_u64().unwrap() as usize;
    let (mut hs, mut ss) = (Vec::with_capacity(m * m), Vec::with_capacity(m * m));
    for j in 0..m {
        for i in 0..m {
            let k = (j * step) * ZONE_N + i * step;
            hs.push(h[k] as f64);
            ss.push(s[k] as f64);
        }
    }
    compare("coarse heights", &hs, &f64s(&c["output"]["h"]), Tol::F32).assert_ok();
    let st = compare("coarse surfaces", &ss, &f64s(&c["output"]["s"]), Tol::EXACT);
    println!("{}", st.summary());
    assert!(st.bad * 1000 <= st.n, "{}", st.summary());
}

/// The strict form: the grid's bytes hash to what the JS grid's bytes hash to. This holds only if every
/// transcendental call on the way (two per rotated ellipse, the dune ridge's exp, the rivers' pow, the blend ring's
/// rolling hills) rounds as V8's does. If it fails while `zone_grid_matches` passes, the port is right to within a
/// float step and the difference is the maths library: see docs/ngc1980/findings/native.md.
#[test]
fn zone_grid_is_bit_identical() {
    let g = Golden::load("world/terrain.zone.json");
    let out = &g.case("grid")["output"];
    let (h, s) = zone().grid();
    let (hh, sh) = (sha256_hex(&f32_le_bytes(h)), sha256_hex(s));
    println!("heights sha256 {hh}\nsurface sha256 {sh}");
    assert_eq!(hh, out["h_sha256"].as_str().unwrap(), "height grid bytes differ from the JS grid");
    assert_eq!(sh, out["s_sha256"].as_str().unwrap(), "surface grid bytes differ from the JS grid");
}
