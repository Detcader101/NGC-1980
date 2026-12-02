//! ngc_geo::BufferGeometry against three.js r170 itself: native/golden/geo/buffergeometry.json
//! (exporter: tools/golden/geo/buffergeometry.mjs). Each step is replayed from the JS state before it.
//! `cargo test -p ngc-geo --test buffergeometry -- --nocapture` prints the bit-identical shares.

mod common;

use common::{Tally, array_from_values, check_geometry, rebuild};
use ngc_core::three::{Matrix4, Quaternion, Vector3};
use ngc_geo::{BufferAttribute, BufferGeometry};
use ngc_golden::{Golden, Value, f64_of, f64s};

fn apply(mut g: BufferGeometry, op: &Value) -> BufferGeometry {
    let a = op.as_array().unwrap();
    let name = a[0].as_str().unwrap();
    let n = |i: usize| f64_of(&a[i]);
    let nums = || a[1..].iter().map(f64_of).collect::<Vec<f64>>();
    match name {
        "applyMatrix4" => {
            g.apply_matrix4(&Matrix4::from_array(&nums(), 0));
        }
        "applyQuaternion" => {
            g.apply_quaternion(Quaternion::from_array(&nums(), 0));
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
        "translate" => {
            g.translate(n(1), n(2), n(3));
        }
        "scale" => {
            g.scale(n(1), n(2), n(3));
        }
        "lookAt" => {
            g.look_at(Vector3::new(n(1), n(2), n(3)));
        }
        "center" => {
            g.center();
        }
        "computeVertexNormals" => g.compute_vertex_normals(),
        "normalizeNormals" => g.normalize_normals(),
        "computeBoundingBox" => g.compute_bounding_box(),
        "computeBoundingSphere" => g.compute_bounding_sphere(),
        "toNonIndexed" => g = g.to_non_indexed(),
        "clone" => g = g.clone(),
        "setIndex" => g.set_index(f64s(&a[1]).iter().map(|&v| v as u32).collect()),
        "deleteAttribute" => g.delete_attribute(a[1].as_str().unwrap()),
        "addGroup" => g.add_group(n(1) as usize, n(2) as usize, n(3) as usize),
        "clearGroups" => g.clear_groups(),
        "setFromPoints" => {
            let pts: Vec<Vector3> = a[1]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    let v = f64s(p);
                    Vector3::new(v[0], v[1], v[2])
                })
                .collect();
            g.set_from_points(&pts);
        }
        _ => panic!("unknown op {name}"),
    }
    g
}

#[test]
fn buffer_geometry_matches_three() {
    let gold = Golden::load("geo/buffergeometry.json");
    let mut exact = Tally::default();
    let mut trig = Tally::default();
    for c in gold.cases() {
        let name = c["name"].as_str().unwrap();
        // the test geometry built from its description is the JS one
        let desc = &c["input"]["geometry"];
        let mut g = BufferGeometry::new();
        for a in desc["attributes"].as_array().unwrap() {
            let arr = array_from_values(a["type"].as_str().unwrap(), &f64s(&a["values"]));
            g.set_attribute(
                a["name"].as_str().unwrap(),
                BufferAttribute::new(arr, a["itemSize"].as_u64().unwrap() as usize, a["normalized"].as_bool().unwrap()),
            );
        }
        if !desc["index"].is_null() {
            let arr = array_from_values(desc["index"]["type"].as_str().unwrap(), &f64s(&desc["index"]["values"]));
            g.set_index_attribute(Some(BufferAttribute::new(arr, 1, false)));
        }
        for gr in desc["groups"].as_array().unwrap() {
            let v = f64s(gr);
            g.add_group(v[0] as usize, v[1] as usize, v[2] as usize);
        }
        exact.add(check_geometry(&format!("{name}/start"), &g, &c["input"]["start"], true));
        let mut prev = &c["input"]["start"];
        for (k, s) in c["output"]["steps"].as_array().unwrap().iter().enumerate() {
            let op = &s["op"];
            let is_exact = s["exact"].as_bool().unwrap();
            let label = format!("{name}/{k}:{}", op[0].as_str().unwrap());
            let got = apply(rebuild(prev), op);
            let t = check_geometry(&label, &got, &s["out"], is_exact);
            if is_exact {
                exact.add(t)
            } else {
                trig.add(t)
            }
            prev = &s["out"];
        }
    }
    println!("{}", exact.summary("BufferGeometry, steps without a transcendental (must hash equal)"));
    println!("{}", trig.summary("BufferGeometry, rotateX / Y / Z (sin / cos inside)"));
}

/// three's rule for the index array type of `setIndex(array)`.
#[test]
fn index_type_rule() {
    assert!(!ngc_geo::array_needs_uint32(&[0, 1, 65534]));
    assert!(ngc_geo::array_needs_uint32(&[65535]));
    let mut g = BufferGeometry::new();
    g.set_index(vec![0, 1, 2]);
    assert_eq!(g.index.as_ref().unwrap().array.type_name(), "Uint16Array");
    g.set_index(vec![0, 1, 70000]);
    assert_eq!(g.index.as_ref().unwrap().array.type_name(), "Uint32Array");
}
