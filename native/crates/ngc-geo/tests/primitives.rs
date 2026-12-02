//! The primitives against three.js r170 itself: native/golden/geo/primitives.json (exporter:
//! tools/golden/geo/primitives.mjs). Box and Plane (no transcendental) must hash equal; the others are compared
//! value by value at `Tol::F32` when a hash differs, and the bit-identical share is printed
//! (`cargo test -p ngc-geo --test primitives -- --nocapture`). Index buffers and groups must always be identical.

mod common;

use common::{Tally, check_geometry};
use ngc_core::three::{Matrix4, Vector2};
use ngc_geo::BufferGeometry;
use ngc_geo::primitives::*;
use ngc_golden::{Golden, Value, f64_of};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// The JS constructor arguments: a number, or a default where the argument is missing.
struct Args<'a>(&'a [Value]);
impl Args<'_> {
    fn n(&self, i: usize, default: f64) -> f64 {
        self.0.get(i).map_or(default, f64_of)
    }
    fn b(&self, i: usize, default: bool) -> bool {
        self.0.get(i).map_or(default, |v| v.as_bool().unwrap())
    }
}

pub fn build(kind: &str, params: &[Value]) -> BufferGeometry {
    let a = Args(params);
    match kind {
        "box" => box_geometry_with(BoxParams {
            width: a.n(0, 1.0),
            height: a.n(1, 1.0),
            depth: a.n(2, 1.0),
            width_segments: a.n(3, 1.0),
            height_segments: a.n(4, 1.0),
            depth_segments: a.n(5, 1.0),
        }),
        "cylinder" => cylinder_geometry_with(CylinderParams {
            radius_top: a.n(0, 1.0),
            radius_bottom: a.n(1, 1.0),
            height: a.n(2, 1.0),
            radial_segments: a.n(3, 32.0),
            height_segments: a.n(4, 1.0),
            open_ended: a.b(5, false),
            theta_start: a.n(6, 0.0),
            theta_length: a.n(7, 2.0 * PI),
        }),
        "cone" => cone_geometry_with(ConeParams {
            radius: a.n(0, 1.0),
            height: a.n(1, 1.0),
            radial_segments: a.n(2, 32.0),
            height_segments: a.n(3, 1.0),
            open_ended: a.b(4, false),
            theta_start: a.n(5, 0.0),
            theta_length: a.n(6, 2.0 * PI),
        }),
        "sphere" => sphere_geometry_with(SphereParams {
            radius: a.n(0, 1.0),
            width_segments: a.n(1, 32.0),
            height_segments: a.n(2, 16.0),
            phi_start: a.n(3, 0.0),
            phi_length: a.n(4, 2.0 * PI),
            theta_start: a.n(5, 0.0),
            theta_length: a.n(6, PI),
        }),
        "plane" => plane_geometry(a.n(0, 1.0), a.n(1, 1.0), a.n(2, 1.0), a.n(3, 1.0)),
        "torus" => torus_geometry(a.n(0, 1.0), a.n(1, 0.4), a.n(2, 12.0), a.n(3, 48.0), a.n(4, 2.0 * PI)),
        "circle" => circle_geometry(a.n(0, 1.0), a.n(1, 32.0), a.n(2, 0.0), a.n(3, 2.0 * PI)),
        "ring" => ring_geometry(a.n(0, 0.5), a.n(1, 1.0), a.n(2, 32.0), a.n(3, 1.0), a.n(4, 0.0), a.n(5, 2.0 * PI)),
        "tetrahedron" => tetrahedron_geometry(a.n(0, 1.0), a.n(1, 0.0) as u32),
        "octahedron" => octahedron_geometry(a.n(0, 1.0), a.n(1, 0.0) as u32),
        "icosahedron" => icosahedron_geometry(a.n(0, 1.0), a.n(1, 0.0) as u32),
        "dodecahedron" => dodecahedron_geometry(a.n(0, 1.0), a.n(1, 0.0) as u32),
        "lathe" => {
            let pts = match params.first() {
                Some(p) => ngc_golden::pairs(p).iter().map(|q| Vector2::new(q[0], q[1])).collect(),
                None => lathe_default_points(),
            };
            lathe_geometry(&pts, a.n(1, 12.0), a.n(2, 0.0), a.n(3, 2.0 * PI))
        }
        "edges" => {
            let mut src = build(params[0].as_str().unwrap(), params[1].as_array().unwrap());
            if a.b(3, false) {
                src = src.to_non_indexed();
            }
            edges_geometry(&src, a.n(2, 1.0))
        }
        _ => panic!("unknown primitive {kind}"),
    }
}

pub fn apply_ops(mut g: BufferGeometry, ops: &Value) -> BufferGeometry {
    for op in ops.as_array().unwrap() {
        let a = op.as_array().unwrap();
        let n = |i: usize| f64_of(&a[i]);
        match a[0].as_str().unwrap() {
            "translate" => {
                g.translate(n(1), n(2), n(3));
            }
            "scale" => {
                g.scale(n(1), n(2), n(3));
            }
            "rotateX" => {
                g.rotate_x(n(1));
            }
            "rotateY" => {
                g.rotate_y(n(1));
            }
            "rotateZ" => {
                g.rotate_z(n(1));
            }
            "center" => {
                g.center();
            }
            "applyMatrix4" => {
                let e: Vec<f64> = a[1..].iter().map(f64_of).collect();
                g.apply_matrix4(&Matrix4::from_array(&e, 0));
            }
            "toNonIndexed" => g = g.to_non_indexed(),
            "computeVertexNormals" => g.compute_vertex_normals(),
            "computeBoundingSphere" => g.compute_bounding_sphere(),
            "computeBoundingBox" => g.compute_bounding_box(),
            other => panic!("unknown op {other}"),
        }
    }
    g
}

#[test]
fn primitives_match_three() {
    let gold = Golden::load("geo/primitives.json");
    let mut by_kind: BTreeMap<String, Tally> = BTreeMap::new();
    for c in gold.cases() {
        let name = c["name"].as_str().unwrap();
        let input = &c["input"];
        let kind = input["kind"].as_str().unwrap();
        let g = build(kind, input["params"].as_array().unwrap());
        let g = apply_ops(g, &input["ops"]);
        let t = check_geometry(name, &g, &c["output"], input["exact"].as_bool().unwrap());
        by_kind.entry(kind.to_string()).or_default().add(t);
    }
    for (k, t) in &by_kind {
        println!("{}", t.summary(k));
    }
}

/// The checker itself: a geometry that differs in one value must fail.
#[test]
#[should_panic(expected = "bytes differ")]
fn checker_catches_a_difference() {
    let gold = Golden::load("geo/primitives.json");
    let c = gold.case("box(1,1,1)");
    let g = box_geometry(1.0, 1.0, 1.0 + f32::EPSILON as f64);
    check_geometry("box", &g, &c["output"], true);
}
