//! Earcut, ShapeUtils and the shape geometries against three.js r170 itself: native/golden/geo/shapes.json
//! (exporter: tools/golden/geo/shapes.mjs). Earcut's faces must be identical (order included); geometries without a
//! transcendental inside must hash equal; the others are compared at Tol::F32 with the bit-identical share printed.

mod common;

use common::shapes::{AnyCurve, make_curve, make_shape};
use common::{Tally, check_geometry};
use ngc_core::three::{Matrix4, Vector2};
use ngc_geo::BufferGeometry;
use ngc_geo::extrude::{
    ExtrudeOptions, capsule_geometry, extrude_geometry, shape_geometry, shape_geometry_array, tube_geometry,
};
use ngc_geo::path::{Shape, area, is_clock_wise, triangulate_shape};
use ngc_golden::{Golden, Value, f64_of, pairs};
use std::collections::BTreeMap;

fn pts(v: &Value) -> Vec<Vector2> {
    pairs(v).iter().map(|p| Vector2::new(p[0], p[1])).collect()
}

fn shapes_of(input: &Value) -> Vec<Shape> {
    if input["array"].as_bool().unwrap() {
        input["shapes"].as_array().unwrap().iter().map(make_shape).collect()
    } else {
        vec![make_shape(&input["shapes"])]
    }
}

fn apply_ops(g: &mut BufferGeometry, ops: &Value) {
    let Some(ops) = ops.as_array() else { return };
    for op in ops {
        let a = op.as_array().unwrap();
        let n = |i: usize| f64_of(&a[i]);
        match a[0].as_str().unwrap() {
            "translate" => {
                g.translate(n(1), n(2), n(3));
            }
            "rotateX" => {
                g.rotate_x(n(1));
            }
            "applyMatrix4" => {
                let e: Vec<f64> = a[1..].iter().map(f64_of).collect();
                g.apply_matrix4(&Matrix4::from_array(&e, 0));
            }
            other => panic!("unknown op {other}"),
        }
    }
}

#[test]
fn earcut_matches_three() {
    let gold = Golden::load("geo/shapes.json");
    let (mut cases, mut faces) = (0, 0);
    for c in gold.cases().filter(|c| c["input"]["kind"] == "earcut") {
        let name = c["name"].as_str().unwrap();
        let mut contour = pts(&c["input"]["contour"]);
        let mut holes: Vec<Vec<Vector2>> = c["input"]["holes"].as_array().unwrap().iter().map(pts).collect();
        let out = &c["output"];
        assert_eq!(area(&contour), f64_of(&out["area"]), "{name}: area");
        assert_eq!(is_clock_wise(&contour), out["cw"].as_bool().unwrap(), "{name}: isClockWise");
        let got: Vec<usize> = triangulate_shape(&mut contour, &mut holes).into_iter().flatten().collect();
        let want: Vec<usize> = out["faces"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
        assert_eq!(got, want, "{name}: faces");
        assert_eq!(contour.len() as u64, out["contourLen"].as_u64().unwrap(), "{name}: contour after the pop");
        let hl: Vec<u64> = holes.iter().map(|h| h.len() as u64).collect();
        let whl: Vec<u64> = out["holeLens"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
        assert_eq!(hl, whl, "{name}: holes after the pop");
        cases += 1;
        faces += got.len() / 3;
    }
    println!("Earcut (ShapeUtils.triangulateShape): {cases} polygons, {faces} triangles, all identical in order");
}

#[test]
fn shape_geometries_match_three() {
    let gold = Golden::load("geo/shapes.json");
    let mut by_kind: BTreeMap<String, Tally> = BTreeMap::new();
    for c in gold.cases().filter(|c| c["input"]["kind"] != "earcut") {
        let name = c["name"].as_str().unwrap();
        let input = &c["input"];
        let kind = input["kind"].as_str().unwrap();
        let mut g = match kind {
            "shape" => {
                let shapes = shapes_of(input);
                let segs = input["segs"].as_u64().unwrap() as usize;
                if input["array"].as_bool().unwrap() {
                    shape_geometry_array(&shapes.iter().collect::<Vec<_>>(), segs)
                } else {
                    shape_geometry(&shapes[0], segs)
                }
            }
            "extrude" => {
                let shapes = shapes_of(input);
                let o = &input["opts"];
                let path = o.get("extrudePath").map(make_curve);
                let mut opts = ExtrudeOptions::default();
                if let Some(v) = o.get("curveSegments") {
                    opts.curve_segments = v.as_u64().unwrap() as usize;
                }
                if let Some(v) = o.get("steps") {
                    opts.steps = v.as_u64().unwrap() as usize;
                }
                if let Some(v) = o.get("depth") {
                    opts.depth = f64_of(v);
                }
                if let Some(v) = o.get("bevelEnabled") {
                    opts.bevel_enabled = v.as_bool().unwrap();
                }
                if let Some(v) = o.get("bevelThickness") {
                    opts.bevel_thickness = f64_of(v);
                }
                if let Some(v) = o.get("bevelSize") {
                    opts.bevel_size = Some(f64_of(v));
                }
                if let Some(v) = o.get("bevelOffset") {
                    opts.bevel_offset = f64_of(v);
                }
                if let Some(v) = o.get("bevelSegments") {
                    opts.bevel_segments = v.as_u64().unwrap() as usize;
                }
                if let Some(AnyCurve::D3(p)) = &path {
                    opts.extrude_path = Some(p.as_ref());
                }
                extrude_geometry(&shapes.iter().collect::<Vec<_>>(), &opts)
            }
            "tube" => {
                let AnyCurve::D3(curve) = make_curve(&input["curve"]) else { panic!("2D tube path") };
                let a = input["args"].as_array().unwrap();
                tube_geometry(
                    curve.as_ref(),
                    a.first().map_or(64, |v| v.as_u64().unwrap() as usize),
                    a.get(1).map_or(1.0, f64_of),
                    a.get(2).map_or(8, |v| v.as_u64().unwrap() as usize),
                    a.get(3).and_then(|v| v.as_bool()).unwrap_or(false),
                )
            }
            "capsule" => {
                let a = input["args"].as_array().unwrap();
                capsule_geometry(
                    a.first().map_or(1.0, f64_of),
                    a.get(1).map_or(1.0, f64_of),
                    a.get(2).map_or(4, |v| v.as_u64().unwrap() as usize),
                    a.get(3).map_or(8.0, f64_of),
                )
            }
            _ => panic!("unknown kind {kind}"),
        };
        apply_ops(&mut g, &input["ops"]);
        let t = check_geometry(name, &g, &c["output"], input["exact"].as_bool().unwrap());
        let key = format!("{kind}{}", if input["exact"].as_bool().unwrap() { " (exact)" } else { "" });
        by_kind.entry(key).or_default().add(t);
    }
    for (k, t) in &by_kind {
        println!("{}", t.summary(k));
    }
}
