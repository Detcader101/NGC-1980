//! game/js/world/kit.js against the JS: native/golden/geo/worldkit.json (exporter: tools/golden/geo/worldkit.mjs).
//! Positions must be bit-identical in the scripts without rotation or weathering; colours (pow inside col) and the
//! rotated / weathered scripts are compared at Tol::DEFAULT (raw doubles) and Tol::F32 (build's Float32 positions);
//! build's integer arrays (normals, colour bytes, surface / occlusion bytes) must be identical.

mod common;

use common::{array_from_bytes, b64};
use ngc_geo::worldkit::{Col, Geo, SURF, col, mixc, shade, surf};
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s, sha256_hex};

fn spec(s: &Value) -> Col {
    let a = s.as_array().unwrap();
    match a[0].as_str().unwrap() {
        "col" => col(f64_of(&a[1]) as u32, f64_of(&a[2])),
        "shade" => shade(spec(&a[1]), f64_of(&a[2])),
        "mixc" => mixc(spec(&a[1]), spec(&a[2]), f64_of(&a[3])),
        "surf" => {
            let cls = match &a[2] {
                Value::String(n) => SURF::by_name(n).unwrap(),
                v => f64_of(v) as i32,
            };
            surf(spec(&a[1]), cls)
        }
        other => panic!("colour spec {other}"),
    }
}
fn opt(s: Option<&Value>) -> Option<Col> {
    s.filter(|v| !v.is_null()).map(spec)
}
fn p3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}

fn run(ops: &Value) -> Geo {
    let mut g = Geo::new();
    for op in ops.as_array().unwrap() {
        let a = op.as_array().unwrap();
        let n = |i: usize| f64_of(&a[i]);
        let u = |i: usize| f64_of(&a[i]) as usize;
        match a[0].as_str().unwrap() {
            "push" => {
                g.push(n(1), n(2), n(3), n(4), n(5), n(6), n(7));
            }
            "pop" => {
                g.pop();
            }
            "box" => {
                g.box_(n(1), n(2), n(3), n(4), n(5), n(6), spec(&a[7]), n(8) as u32, opt(a.get(9)));
            }
            "tri" => g.tri(p3(&a[1]), p3(&a[2]), p3(&a[3]), spec(&a[4])),
            "quad" => g.quad(p3(&a[1]), p3(&a[2]), p3(&a[3]), p3(&a[4]), spec(&a[5])),
            "quadW" => g.quad_w(p3(&a[1]), p3(&a[2]), p3(&a[3]), p3(&a[4]), spec(&a[5])),
            "faceW" => g.face_w(p3(&a[1]), p3(&a[2]), p3(&a[3]), p3(&a[4]), spec(&a[5]), n(6), n(7), n(8)),
            "upW" => g.up_w(p3(&a[1]), p3(&a[2]), p3(&a[3]), p3(&a[4]), spec(&a[5])),
            "gable" => {
                g.gable(n(1), n(2), n(3), n(4), n(5), n(6), spec(&a[7]), opt(a.get(8)), n(9));
            }
            "hip" => {
                g.hip(n(1), n(2), n(3), n(4), n(5), n(6), spec(&a[7]), n(8));
            }
            "pyramid" => {
                g.pyramid(n(1), n(2), n(3), n(4), n(5), n(6), spec(&a[7]));
            }
            "cyl" => {
                g.cyl(n(1), n(2), n(3), n(4), n(5), u(6), spec(&a[7]), n(8) as u32, n(9), opt(a.get(10)));
            }
            "cylX" => {
                g.cyl_x(n(1), n(2), n(3), n(4), n(5), u(6), spec(&a[7]), opt(a.get(8)));
            }
            "blob" => {
                g.blob(n(1), n(2), n(3), n(4), n(5), n(6), spec(&a[7]), opt(a.get(8)));
            }
            "strut" => {
                g.strut(p3(&a[1]), p3(&a[2]), n(3), spec(&a[4]));
            }
            "weather" => {
                g.weather(n(1), n(2), n(3), n(4));
            }
            "unweather" => {
                g.unweather();
            }
            "weatherAll" => {
                g.weather_all(n(1), n(2), n(3), n(4));
            }
            "aoOn" => {
                g.ao_on(n(1));
            }
            other => panic!("op {other}"),
        }
    }
    g
}

fn bytes_of(v: &Value) -> Vec<u8> {
    b64(v["b64"].as_str().unwrap())
}

#[test]
fn world_kit_matches_js() {
    let gold = Golden::load("geo/worldkit.json");
    for c in gold.cases() {
        let name = c["name"].as_str().unwrap();
        let exact = c["input"]["exact"].as_bool().unwrap();
        let g = run(&c["input"]["ops"]);
        let out = &c["output"];
        assert_eq!(g.count() as u64, out["count"].as_u64().unwrap(), "{name}: count");
        assert_eq!(g.tris as u64, out["tris"].as_u64().unwrap(), "{name}: tris");
        assert_eq!(g.stack.len() as u64, out["stack"].as_u64().unwrap(), "{name}: stack");
        compare(&format!("{name}.m"), &g.m, &f64s(&out["m"]), Tol::DEFAULT).assert_ok();
        // raw arrays
        let p_want = array_from_bytes("Float64Array", &bytes_of(&out["p"])).to_f64();
        compare(&format!("{name}.p"), &g.p, &p_want, if exact { Tol::EXACT } else { Tol::DEFAULT }).assert_ok();
        let c_want = array_from_bytes("Float64Array", &bytes_of(&out["c"])).to_f64();
        compare(&format!("{name}.c (colours)"), &g.c, &c_want, Tol::DEFAULT).assert_ok();
        let sc_want = array_from_bytes("Int32Array", &bytes_of(&out["sc"])).to_f64();
        let sc: Vec<f64> = g.sc.iter().map(|&v| v as f64).collect();
        compare(&format!("{name}.sc"), &sc, &sc_want, Tol::EXACT).assert_ok();
        let ao_want = array_from_bytes("Float64Array", &bytes_of(&out["ao"])).to_f64();
        compare(&format!("{name}.ao"), &g.ao, &ao_want, Tol::EXACT).assert_ok();
        // build()
        let b = g.build();
        assert_eq!(b.tris as u64, out["btris"].as_u64().unwrap());
        let pos_bytes = ngc_golden::f32_le_bytes(&b.pos);
        if sha256_hex(&pos_bytes) != out["pos"]["sha"].as_str().unwrap() {
            assert!(!exact, "{name}: build().pos bytes differ");
            let w = array_from_bytes("Float32Array", &bytes_of(&out["pos"])).to_f64();
            let gp: Vec<f64> = b.pos.iter().map(|&v| v as f64).collect();
            compare(&format!("{name}.build.pos"), &gp, &w, Tol::F32).assert_ok();
        } else {
            println!("{name}.build.pos: {} values, hash equal", b.pos.len());
        }
        let nrm: Vec<u8> = b.nrm.iter().map(|&v| v as u8).collect();
        for (field, got) in [("nrm", &nrm), ("col", &b.col), ("srf", &b.srf)] {
            let want = bytes_of(&out[field]);
            if got != &want {
                let k = got.iter().zip(&want).position(|(a, b)| a != b).unwrap_or(0);
                let same = got.iter().zip(&want).filter(|(a, b)| a == b).count();
                panic!(
                    "{name}.build.{field}: {same} of {} bytes equal; first difference at [{k}]: got {} want {}",
                    want.len(),
                    got[k],
                    want[k]
                );
            }
            println!("{name}.build.{field}: {} bytes identical", got.len());
        }
    }
}
