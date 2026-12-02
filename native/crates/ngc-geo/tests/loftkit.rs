//! game/js/units/air/loftkit.js against the JS: native/golden/geo/loftkit.json (exporter: tools/golden/geo/loftkit.mjs).
//! Samplers, pl, smooth01, stationList (toFixed inside), track and the keys are + - * / only: EXACT. secPt and the
//! surface (sin / cos / pow) at Tol::DEFAULT; gridArrays' Float32 buffers by hash, else value by value at Tol::F32;
//! the index identical.

mod common;

use common::{array_from_bytes, b64};
use ngc_geo::loftkit::*;
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s, sha256_hex};

fn opt_num(v: &Value, key: &str) -> Option<f64> {
    match v.get(key) {
        None | Some(Value::Null) => None,
        Some(x) => Some(f64_of(x)),
    }
}

fn cols(v: &Value, key: &str) -> Vec<(f64, Option<f64>)> {
    v.as_array().unwrap().iter().map(|c| (f64_of(&c["z"]), opt_num(c, key))).collect()
}

fn opt_vals(s: &Sampler, zq: &[f64]) -> Vec<f64> {
    zq.iter().map(|&z| s.at(z).unwrap()).collect()
}

struct Fixture {
    t: Sampler,
    b: Sampler,
    w: Sampler,
}

fn fixture(g: &Golden) -> Fixture {
    let c = &g.case("samplers")["input"];
    Fixture {
        t: sampler(&cols(&c["side"], "top"), 0.1, None),
        b: sampler(&cols(&c["side"], "bottom"), 0.1, None),
        w: sampler(&cols(&c["top"], "hw"), 0.2, None),
    }
}

fn keys_of(fx: &Fixture, zs: &[f64]) -> Vec<Vec<f64>> {
    let nt = [[-3.7, 2.5], [-2.0, 4.0], [3.0, 6.0], [8.9, 3.0]];
    let nb = [[-3.7, 2.2], [0.0, 9.0], [8.9, 3.0]];
    station_keys(zs, |z| {
        let t = fx.t.at(z).unwrap();
        let b = fx.b.at(z).unwrap();
        StationParams {
            t,
            b,
            w: fx.w.at(z).unwrap_or(0.2),
            ym: b + 0.55 * (t - b),
            n_t: pl(&nt, z),
            n_b: pl(&nb, z),
            lean: if z > -2.0 && z < 3.0 { 0.06 } else { 0.0 },
            crown: if z > 0.0 { 0.04 } else { 0.0 },
        }
    })
}

#[test]
fn samplers_and_tables_are_bit_identical() {
    let g = Golden::load("geo/loftkit.json");
    let c = g.case("samplers");
    let zq = f64s(&c["input"]["zq"]);
    let fx = fixture(&g);
    let out = &c["output"];
    compare("sampler T", &opt_vals(&fx.t, &zq), &f64s(&out["T"]), Tol::EXACT).assert_ok();
    compare("sampler B", &opt_vals(&fx.b, &zq), &f64s(&out["B"]), Tol::EXACT).assert_ok();
    compare("sampler W (median 0.2)", &opt_vals(&fx.w, &zq), &f64s(&out["W"]), Tol::EXACT).assert_ok();
    let t0 = sampler(&cols(&c["input"]["side"], "top"), 0.0, None);
    compare("sampler T, no median", &opt_vals(&t0, &zq), &f64s(&out["T0"]), Tol::EXACT).assert_ok();
    let ov = sampler(&cols(&c["input"]["top"], "hw"), 0.1, Some(Box::new(|z| if z < 0.0 { Some(-1.0) } else { None })));
    compare("sampler with override", &opt_vals(&ov, &zq), &f64s(&out["OV"]), Tol::EXACT).assert_ok();
    let empty = sampler(&cols(&c["input"]["side"], "nothing"), 0.1, None);
    let e: Vec<f64> = zq.iter().map(|&z| if empty.at(z).is_none() { 1.0 } else { 0.0 }).collect();
    compare("empty sampler", &e, &f64s(&out["EMPTY"]), Tol::EXACT).assert_ok();
    let rows: Vec<FrontRow> = c["input"]["front"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| FrontRow { y: f64_of(&r["y"]), left: opt_num(r, "left"), right: opt_num(r, "right") })
        .collect();
    let f = front_sampler(&rows, 0.15, None);
    let fv: Vec<f64> = zq.iter().map(|&z| f.at(z / 5.0).unwrap()).collect();
    compare("frontSampler", &fv, &f64s(&out["F"]), Tol::EXACT).assert_ok();

    let c = g.case("pl-smooth01");
    let pts: Vec<[f64; 2]> = ngc_golden::pairs(&c["input"]["pl"]);
    let zq = f64s(&c["input"]["zq"]);
    let v: Vec<f64> = zq.iter().map(|&z| pl(&pts, z)).collect();
    compare("pl", &v, &f64s(&c["output"]["pl"]), Tol::EXACT).assert_ok();
    let v: Vec<f64> = zq.iter().map(|&z| smooth01(-1.0, 3.0, z)).collect();
    compare("smooth01", &v, &f64s(&c["output"]["sm"]), Tol::EXACT).assert_ok();

    let c = g.case("stationList");
    let ranges: Vec<[f64; 3]> = ngc_golden::triples(&c["input"]["ranges"]);
    let zs = station_list(&ranges, &f64s(&c["input"]["extra"]));
    compare("stationList", &zs, &f64s(&c["output"]["zs"]), Tol::EXACT).assert_ok();

    let c = g.case("track");
    let keys: Vec<Vec<f64>> = c["input"]["keys"].as_array().unwrap().iter().map(f64s).collect();
    let tk = track(&keys);
    let v: Vec<f64> = f64s(&c["input"]["zq"]).iter().flat_map(|&z| tk.eval(z)).collect();
    compare("track", &v, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();

    let c = g.case("toFixed5");
    let xs = f64s(&c["input"]["x"]);
    let v: Vec<f64> = xs.iter().map(|&x| ngc_geo::jsfmt::to_fixed_num(x, 5)).collect();
    compare("toFixed(5)", &v, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
    let neg: Vec<f64> = v.iter().map(|x| if *x == 0.0 && x.is_sign_negative() { 1.0 } else { 0.0 }).collect();
    compare("toFixed(5) negative zeros", &neg, &f64s(&c["output"]["neg"]), Tol::EXACT).assert_ok();
}

#[test]
fn surface_and_grids_match() {
    let g = Golden::load("geo/loftkit.json");
    let c = g.case("secPt");
    let v: Vec<f64> = c["input"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| {
            let a = f64s(r);
            let (x, y) = sec_pt(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]);
            [x, y]
        })
        .collect();
    compare("secPt", &v, &f64s(&c["output"]["v"]), Tol::DEFAULT).assert_ok();

    let fx = fixture(&g);
    let zs = f64s(&g.case("stationList")["output"]["zs"]);
    let keys = keys_of(&fx, &zs);
    let c = g.case("bodySurface");
    let out = &c["output"];
    compare("stationKeys", &keys.concat(), &f64s(&out["keys"]), Tol::EXACT).assert_ok();
    let s = body_surface(&keys);
    assert_eq!((s.z0, s.z1), (f64_of(&out["z0"]), f64_of(&out["z1"])));
    let pq = ngc_golden::pairs(&c["input"]["zq"]);
    let at: Vec<f64> = pq.iter().flat_map(|p| s.at(p[0], p[1])).collect();
    compare("bodySurface.at", &at, &f64s(&out["at"]), Tol::DEFAULT).assert_ok();
    let nr: Vec<f64> = pq.iter().flat_map(|p| s.normal(p[0], p[1])).collect();
    compare("bodySurface.normal", &nr, &f64s(&out["normal"]), Tol::DEFAULT).assert_ok();
    let pr: Vec<f64> = pq[..40].iter().flat_map(|p| s.params(p[0])).collect();
    compare("bodySurface.params", &pr, &f64s(&out["params"]), Tol::EXACT).assert_ok();
    let y2p: Vec<f64> =
        pq[..40].iter().flat_map(|p| [s.y_to_phi(p[0], 0.5, 1.0), s.y_to_phi(p[0], 1.2, -1.0)]).collect();
    compare("bodySurface.yToPhi", &y2p, &f64s(&out["yToPhi"]), Tol::DEFAULT).assert_ok();
    let x2p: Vec<f64> = pq[..40]
        .iter()
        .flat_map(|p| {
            [s.x_to_phi(p[0], 0.4, true, 1.0), s.x_to_phi(p[0], -0.3, false, -1.0), s.x_to_phi(p[0], 0.6, true, -1.0)]
        })
        .collect();
    compare("bodySurface.xToPhi", &x2p, &f64s(&out["xToPhi"]), Tol::DEFAULT).assert_ok();

    // gridArrays
    let gz = station_list(&[[-3.7, 8.9, 0.4]], &[]);
    let phis: Vec<f64> = (0..25).map(|i| i as f64 / 24.0 * TAU).collect();
    let fn_uv = |z: f64, p: f64| [z * 0.5, ngc_core::jsmath::cos(p)];
    let keep = |i: usize, j: usize| !(i > 10 && i < 15 && j > 3 && j < 7);
    for (name, o) in [
        ("default", GridOpts::default()),
        ("arc", GridOpts { uv: GridUv::Arc, ..Default::default() }),
        ("arc-nomirror", GridOpts { uv: GridUv::Arc, mirror_left: false, ..Default::default() }),
        ("fn-uv", GridOpts { uv: GridUv::Func(&fn_uv), ..Default::default() }),
        ("keep-flip-off", GridOpts { keep: Some(&keep), flip: true, off: 0.004, ..Default::default() }),
    ] {
        let ga = grid_arrays(&s, &gz, &phis, &o);
        let w = &g.case(&format!("grid/{name}"))["output"];
        let idx: Vec<f64> = ga.index.iter().map(|&v| v as f64).collect();
        compare(&format!("grid/{name}.index"), &idx, &f64s(&w["index"]), Tol::EXACT).assert_ok();
        for (field, got) in [("position", &ga.position), ("normal", &ga.normal), ("uv", &ga.uv)] {
            let bytes = ngc_golden::f32_le_bytes(got);
            let label = format!("grid/{name}.{field}");
            if sha256_hex(&bytes) == w[field]["sha"].as_str().unwrap() {
                println!("{label}: {} values, hash equal", got.len());
                continue;
            }
            let want = array_from_bytes("Float32Array", &b64(w[field]["b64"].as_str().unwrap())).to_f64();
            let gv: Vec<f64> = got.iter().map(|&v| v as f64).collect();
            compare(&label, &gv, &want, Tol::F32).assert_ok();
        }
    }
}
