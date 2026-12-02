//! Curves, paths and shapes from the JSON descriptions of tools/golden/geo/_support/shapes.mjs.

use ngc_core::three::{Vector2, Vector3};
use ngc_geo::curves::*;
use ngc_geo::path::{CurvePath, Path, Shape};
use ngc_golden::{Value, f64_of, f64s};

/// A curve of either dimension.
pub enum AnyCurve {
    D2(Box<dyn Curve<Vector2>>),
    D3(Box<dyn Curve<Vector3>>),
}

fn v2(v: &Value) -> Vector2 {
    let a = f64s(v);
    Vector2::new(a[0], a[1])
}
fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
fn list<T>(v: &Value, f: fn(&Value) -> T) -> Vec<T> {
    v.as_array().unwrap().iter().map(f).collect()
}

pub fn make_curve(c: &Value) -> AnyCurve {
    let d3 = c["d"].as_u64() == Some(3);
    let t = c["t"].as_str().unwrap();
    match t {
        "line" | "quad" | "cubic" if d3 => {
            let v = list(&c["v"], v3);
            AnyCurve::D3(match t {
                "line" => Box::new(LineCurve::new(v[0], v[1])),
                "quad" => Box::new(QuadraticBezierCurve::new(v[0], v[1], v[2])),
                _ => Box::new(CubicBezierCurve::new(v[0], v[1], v[2], v[3])),
            })
        }
        "line" | "quad" | "cubic" => {
            let v = list(&c["v"], v2);
            AnyCurve::D2(match t {
                "line" => Box::new(LineCurve::new(v[0], v[1])),
                "quad" => Box::new(QuadraticBezierCurve::new(v[0], v[1], v[2])),
                _ => Box::new(CubicBezierCurve::new(v[0], v[1], v[2], v[3])),
            })
        }
        "ellipse" => {
            let a = &c["a"];
            let n = |i: usize| f64_of(&a[i]);
            AnyCurve::D2(Box::new(EllipseCurve::new(n(0), n(1), n(2), n(3), n(4), n(5), a[6].as_bool().unwrap(), n(7))))
        }
        "arc" => {
            let a = &c["a"];
            let n = |i: usize| f64_of(&a[i]);
            AnyCurve::D2(Box::new(EllipseCurve::arc(n(0), n(1), n(2), n(3), n(4), a[5].as_bool().unwrap())))
        }
        "spline" => AnyCurve::D2(Box::new(SplineCurve::new(list(&c["v"], v2)))),
        "catmull" => {
            let ty = match c["type"].as_str().unwrap() {
                "centripetal" => CurveType::Centripetal,
                "chordal" => CurveType::Chordal,
                _ => CurveType::CatmullRom,
            };
            AnyCurve::D3(Box::new(CatmullRomCurve3::new(
                list(&c["v"], v3),
                c["closed"].as_bool().unwrap(),
                ty,
                f64_of(&c["tension"]),
            )))
        }
        "path" => {
            let mut p = Path::new();
            run_ops(&mut p, &c["ops"]);
            if c["close"].as_bool() == Some(true) {
                p.close_path();
            }
            if c["autoClose"].as_bool() == Some(true) {
                p.path.auto_close = true;
            }
            AnyCurve::D2(Box::new(p))
        }
        "curvepath" => {
            if d3 {
                let mut p: CurvePath<Vector3> = CurvePath::new();
                for k in c["curves"].as_array().unwrap() {
                    match make_curve(k) {
                        AnyCurve::D3(b) => p.add(b),
                        AnyCurve::D2(_) => panic!("2D curve in a 3D curve path"),
                    }
                }
                if c["close"].as_bool() == Some(true) {
                    p.close_path();
                }
                p.auto_close = c["autoClose"].as_bool() == Some(true);
                AnyCurve::D3(Box::new(p))
            } else {
                let mut p: CurvePath<Vector2> = CurvePath::new();
                for k in c["curves"].as_array().unwrap() {
                    match make_curve(k) {
                        AnyCurve::D2(b) => p.add(b),
                        AnyCurve::D3(_) => panic!("3D curve in a 2D curve path"),
                    }
                }
                if c["close"].as_bool() == Some(true) {
                    p.close_path();
                }
                p.auto_close = c["autoClose"].as_bool() == Some(true);
                AnyCurve::D2(Box::new(p))
            }
        }
        _ => panic!("unknown curve {t}"),
    }
}

pub fn run_ops(p: &mut Path, ops: &Value) {
    for op in ops.as_array().unwrap() {
        let a = op.as_array().unwrap();
        let n = |i: usize| f64_of(&a[i]);
        let b = |i: usize| a.get(i).and_then(|v| v.as_bool()).unwrap_or(false);
        let r = |i: usize| a.get(i).map_or(0.0, f64_of);
        match a[0].as_str().unwrap() {
            "moveTo" => {
                p.move_to(n(1), n(2));
            }
            "lineTo" => {
                p.line_to(n(1), n(2));
            }
            "quadraticCurveTo" => {
                p.quadratic_curve_to(n(1), n(2), n(3), n(4));
            }
            "bezierCurveTo" => {
                p.bezier_curve_to(n(1), n(2), n(3), n(4), n(5), n(6));
            }
            "splineThru" => {
                p.spline_thru(&list(&a[1], v2));
            }
            "setFromPoints" => {
                p.set_from_points(&list(&a[1], v2));
            }
            "arc" => {
                p.arc(n(1), n(2), n(3), n(4), n(5), b(6));
            }
            "absarc" => {
                p.absarc(n(1), n(2), n(3), n(4), n(5), b(6));
            }
            "ellipse" => {
                p.ellipse(n(1), n(2), n(3), n(4), n(5), n(6), b(7), r(8));
            }
            "absellipse" => {
                p.absellipse(n(1), n(2), n(3), n(4), n(5), n(6), b(7), r(8));
            }
            "closePath" => {
                p.close_path();
            }
            other => panic!("unknown path op {other}"),
        }
    }
}

pub fn make_shape(s: &Value) -> Shape {
    let mut sh = Shape::new();
    run_ops(&mut sh.path, &s["ops"]);
    if let Some(hs) = s.get("holes").and_then(|h| h.as_array()) {
        for h in hs {
            let mut p = Path::new();
            run_ops(&mut p, &h["ops"]);
            sh.holes.push(p);
        }
    }
    sh
}
