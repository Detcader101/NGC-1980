//! ngc_core::three's Box3, Triangle and Ray against three r170: native/golden/core/geom.json (exporter:
//! tools/golden/core/geom.mjs). Every case is one method; a miss is [0, 0, 0, 0], a hit [1, x, y, z]. All exact.

use ngc_core::three::{Box3, Ray, Triangle, Vector3};
use ngc_golden::{Golden, Tol, Value, compare, f64s};

fn v3(a: &[f64], i: usize) -> Vector3 {
    Vector3::new(a[i], a[i + 1], a[i + 2])
}
fn bx(a: &[f64], i: usize) -> Box3 {
    Box3::new(v3(a, i), v3(a, i + 3))
}
fn hit(p: Option<Vector3>) -> Vec<f64> {
    p.map_or(vec![0.0; 4], |p| vec![1.0, p.x, p.y, p.z])
}

fn run(name: &str, a: &[f64]) -> Option<Vec<f64>> {
    Some(match name {
        "box3.setFromPoints" => {
            let b = Box3::from_points(&[v3(a, 0), v3(a, 3), v3(a, 6), v3(a, 9), v3(a, 12)]);
            vec![b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z]
        }
        "box3.distanceToPoint" => vec![bx(a, 0).distance_to_point(v3(a, 6))],
        "triangle.closestPointToPoint" => {
            let p = Triangle::new(v3(a, 0), v3(a, 3), v3(a, 6)).closest_point_to_point(v3(a, 9));
            vec![p.x, p.y, p.z]
        }
        "ray.intersectBox" => hit(Ray::new(v3(a, 0), v3(a, 3)).intersect_box(&bx(a, 6))),
        "ray.intersectsBox" => vec![f64::from(u8::from(Ray::new(v3(a, 0), v3(a, 3)).intersects_box(&bx(a, 6))))],
        "ray.intersectTriangle" => {
            hit(Ray::new(v3(a, 0), v3(a, 3)).intersect_triangle(v3(a, 6), v3(a, 9), v3(a, 12), a[15] == 1.0))
        }
        _ => return None,
    })
}

fn rows(v: &Value) -> Vec<Vec<f64>> {
    v.as_array().expect("rows").iter().map(f64s).collect()
}

#[test]
fn box_triangle_ray_match_three_js() {
    let g = Golden::load("core/geom.json");
    assert_eq!(g.doc["three"].as_str(), Some("170"), "the port follows three r170");
    let (mut cases, mut values) = (0, 0);
    let mut failures = Vec::new();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        assert_eq!(c["input"]["exact"].as_bool(), Some(true), "{name}: every case of this golden is exact");
        let input = rows(&c["input"]["rows"]);
        let want: Vec<f64> = rows(&c["output"]["rows"]).concat();
        let mut got = Vec::with_capacity(want.len());
        for row in &input {
            got.extend(run(name, row).unwrap_or_else(|| panic!("core/geom.json: no Rust call for case {name}")));
        }
        assert_eq!(got.len(), want.len(), "{name}: result length");
        let st = compare(name, &got, &want, Tol::EXACT);
        cases += 1;
        values += st.n;
        if st.bad > 0 {
            failures.push(st.summary());
        }
    }
    println!("Box3 / Triangle / Ray r170: {cases} methods, {values} values, all bit-identical unless listed");
    assert!(failures.is_empty(), "methods off:\n{}", failures.join("\n"));
    // an empty box, and a point inside one
    assert_eq!(Box3::from_points(&[]), Box3::EMPTY);
    let unit = Box3::new(Vector3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 1.0, 1.0));
    assert_eq!(unit.distance_to_point(Vector3::new(0.5, 0.25, 0.75)), 0.0);
}
