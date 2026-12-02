#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_core::three::Vector2;
use ngc_geo::primitives;
use ngc_golden::{Acc, Golden, Tol, f64s};
use ngc_infantry::meshkit::*;
use serde_json::Value;
use std::rc::Rc;
fn f(a: &Value, i: usize) -> f64 {
    a[i].as_f64().unwrap()
}
fn u(a: &Value, i: usize) -> usize {
    f(a, i) as usize
}
fn p(a: &Value, i: usize) -> [f64; 3] {
    f64s(&a[i]).try_into().unwrap()
}
fn p2(v: &Value) -> [f64; 2] {
    f64s(v).try_into().unwrap()
}
fn kit(smooth: bool, name: &str, a: &Value) -> Kit {
    let mut k = Kit::new(smooth);
    let col = |i| a[i].as_u64().unwrap() as u32;
    match name {
        "box" => {
            k.box_(f(a, 0), f(a, 1), f(a, 2), col(3), p(a, 4), p(a, 5), u(a, 6));
        }
        "cyl" => {
            k.cyl(
                f(a, 0),
                f(a, 1),
                f(a, 2),
                col(3),
                p(a, 4),
                a[5].as_str().unwrap(),
                u(a, 6),
                Some(p(a, 7)),
                a[8].as_bool().unwrap(),
            );
        }
        "sphere" => {
            k.sphere(f(a, 0), col(1), p(a, 2), u(a, 3), Some(p(a, 4)), p(a, 5), p2(&a[7]), p2(&a[8]));
        }
        "ellip" => {
            k.ellip(f(a, 0), f(a, 1), f(a, 2), col(3), p(a, 4), p(a, 5), u(a, 6));
        }
        "rbox" => {
            k.rbox(f(a, 0), f(a, 1), f(a, 2), f(a, 3), col(4), p(a, 5), p(a, 6), u(a, 7), u(a, 9));
        }
        "rod" => {
            k.rod(p(a, 0), p(a, 1), f(a, 2), col(3), a[4].as_bool().unwrap(), u(a, 5));
        }
        "capsule" => {
            k.capsule(p(a, 0), p(a, 1), f(a, 2), f(a, 3), col(4), u(a, 5), Some(p2(&a[7])), u(a, 8), u(a, 9));
        }
        "lathe" => {
            let points = a[0]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| Vector2::new(p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
                .collect::<Vec<_>>();
            k.lathe(&points, col(1), p(a, 2), a[3].as_str().unwrap(), u(a, 4));
        }
        "prism" => {
            let profile = a[0].as_array().unwrap().iter().map(p2).collect::<Vec<_>>();
            k.prism(&profile, f(a, 1), col(2), p(a, 3), a[4].as_str().unwrap(), p(a, 5), f(a, 6));
        }
        "rslab" => {
            k.rslab(f(a, 0), f(a, 1), f(a, 2), f(a, 3), col(4), p(a, 5), p(a, 6));
        }
        _ => panic!("unknown kit {name}"),
    };
    k
}
#[test]
fn meshkit_source_geometry_digests() {
    let mut tally = geometry::Tally::default();
    let mut nums = Acc::new("meshkit capsule frames", Tol::DEFAULT);
    for c in Golden::load("infantry/meshkit.reference.json").cases() {
        let n = c["name"].as_str().unwrap();
        let a = &c["input"]["args"];
        let got = match c["input"]["fn"].as_str().unwrap() {
            "roundedBox" => rounded_box(f(a, 0), f(a, 1), f(a, 2), f(a, 3), u(a, 4), u(a, 5)),
            "capsuleGeo" => {
                let (g, q, mid, len) = capsule_geo(
                    p(a, 0),
                    p(a, 1),
                    f(a, 2),
                    f(a, 3),
                    u(a, 4),
                    u(a, 5),
                    if a[6].is_null() { None } else { Some(p2(&a[6])) },
                    u(a, 7),
                );
                nums.json(
                    &serde_json::json!({"q":[q.x,q.y,q.z,q.w],"mid":mid,"L":len}),
                    &serde_json::json!({"q":c["output"]["q"],"mid":c["output"]["mid"],"L":c["output"]["L"]}),
                    n,
                );
                tally.add(geometry::check_geometry(n, &g, &c["output"]["geo"], false));
                continue;
            }
            "kit" => kit(a[0].as_bool().unwrap(), a[1].as_str().unwrap(), &a[2]).geometry(),
            "paint" => {
                let paint = match a[0].as_str().unwrap() {
                    "world" => PaintMode::World,
                    "local" => PaintMode::Local,
                    _ => PaintMode::Vertex,
                };
                let mut k = Kit::default();
                let c = PaintColor::Function {
                    f: Rc::new(|x, y, z| if x + y + z > 0.2 { 0x887766 } else { 0x334455 }),
                    surface: Some([2.0, 0.2, 3.0, 4.0]),
                };
                k.add(
                    primitives::box_geometry(0.2, 0.1, 0.15),
                    c,
                    [0.1, 0.1, 0.0],
                    [0.2, 0.3, 0.1].into(),
                    Some([1.0, 0.8, 1.2]),
                    paint,
                );
                k.geometry()
            }
            _ => unreachable!(),
        };
        tally.add(geometry::check_geometry(n, &got, &c["output"], false));
    }
    println!("{}", tally.summary("meshkit buffers"));
    assert!(nums.report());
}
