//! ngc_core::three against three.js r170 itself: native/golden/core/three.json (exporter: tools/golden/core/three.mjs).
//! One golden case per method. A row is the method's arguments flattened (`this` first); the result is flattened too.
//! Cases marked exact (no transcendental function inside) must give three's bits; the others are compared at the
//! port's tolerance and their bit-identical share is printed (`cargo test -p ngc-core --test three -- --nocapture`).

use ngc_core::three::math_utils as mu;
use ngc_core::three::{Color, Euler, Matrix3, Matrix4, Order, Quaternion, Vector2, Vector3, Vector4};
use ngc_golden::{Golden, Tol, Value, compare, f64s};

const ORDERS: [Order; 6] = [Order::XYZ, Order::YXZ, Order::ZXY, Order::ZYX, Order::YZX, Order::XZY];

fn v2(a: &[f64], i: usize) -> Vector2 {
    Vector2::from_array(a, i)
}
fn v3(a: &[f64], i: usize) -> Vector3 {
    Vector3::from_array(a, i)
}
fn v4(a: &[f64], i: usize) -> Vector4 {
    Vector4::from_array(a, i)
}
fn q(a: &[f64], i: usize) -> Quaternion {
    Quaternion::from_array(a, i)
}
fn ord(x: f64) -> Order {
    ORDERS[x as usize]
}
fn e(a: &[f64], i: usize) -> Euler {
    Euler::new(a[i], a[i + 1], a[i + 2], ord(a[i + 3]))
}
fn m4(a: &[f64], i: usize) -> Matrix4 {
    Matrix4::from_array(a, i)
}
fn m3(a: &[f64], i: usize) -> Matrix3 {
    Matrix3::from_array(a, i)
}
fn c(a: &[f64], i: usize) -> Color {
    Color::from_array(a, i)
}
fn eul(x: Euler) -> Vec<f64> {
    vec![x.x, x.y, x.z]
}

/// The method `name` applied to the argument row `a`; `None` for a name this test does not know.
#[rustfmt::skip]
fn run(name: &str, a: &[f64]) -> Option<Vec<f64>> {
    Some(match name {
        // ---- Vector3
        "v3.add" => v3(a, 0).add(v3(a, 3)).to_array().to_vec(),
        "v3.addScalar" => v3(a, 0).add_scalar(a[3]).to_array().to_vec(),
        "v3.addScaledVector" => v3(a, 0).add_scaled_vector(v3(a, 3), a[6]).to_array().to_vec(),
        "v3.sub" => v3(a, 0).sub(v3(a, 3)).to_array().to_vec(),
        "v3.subScalar" => v3(a, 0).sub_scalar(a[3]).to_array().to_vec(),
        "v3.multiply" => v3(a, 0).multiply(v3(a, 3)).to_array().to_vec(),
        "v3.multiplyScalar" => v3(a, 0).multiply_scalar(a[3]).to_array().to_vec(),
        "v3.divide" => v3(a, 0).divide(v3(a, 3)).to_array().to_vec(),
        "v3.divideScalar" => v3(a, 0).divide_scalar(a[3]).to_array().to_vec(),
        "v3.min" => v3(a, 0).min(v3(a, 3)).to_array().to_vec(),
        "v3.max" => v3(a, 0).max(v3(a, 3)).to_array().to_vec(),
        "v3.clamp" => v3(a, 0).clamp(v3(a, 3), v3(a, 6)).to_array().to_vec(),
        "v3.clampScalar" => v3(a, 0).clamp_scalar(a[3], a[4]).to_array().to_vec(),
        "v3.clampLength" => v3(a, 0).clamp_length(a[3], a[4]).to_array().to_vec(),
        "v3.floor" => v3(a, 0).floor().to_array().to_vec(),
        "v3.ceil" => v3(a, 0).ceil().to_array().to_vec(),
        "v3.round" => v3(a, 0).round().to_array().to_vec(),
        "v3.roundToZero" => v3(a, 0).round_to_zero().to_array().to_vec(),
        "v3.negate" => v3(a, 0).negate().to_array().to_vec(),
        "v3.dot" => vec![v3(a, 0).dot(v3(a, 3))],
        "v3.lengthSq" => vec![v3(a, 0).length_sq()],
        "v3.length" => vec![v3(a, 0).length()],
        "v3.manhattanLength" => vec![v3(a, 0).manhattan_length()],
        "v3.normalize" => v3(a, 0).normalize().to_array().to_vec(),
        "v3.setLength" => v3(a, 0).set_length(a[3]).to_array().to_vec(),
        "v3.lerp" => v3(a, 0).lerp(v3(a, 3), a[6]).to_array().to_vec(),
        "v3.lerpVectors" => Vector3::lerp_vectors(v3(a, 0), v3(a, 3), a[6]).to_array().to_vec(),
        "v3.cross" => v3(a, 0).cross(v3(a, 3)).to_array().to_vec(),
        "v3.crossVectors" => Vector3::cross_vectors(v3(a, 0), v3(a, 3)).to_array().to_vec(),
        "v3.projectOnVector" => v3(a, 0).project_on_vector(v3(a, 3)).to_array().to_vec(),
        "v3.projectOnPlane" => v3(a, 0).project_on_plane(v3(a, 3)).to_array().to_vec(),
        "v3.reflect" => v3(a, 0).reflect(v3(a, 3)).to_array().to_vec(),
        "v3.angleTo" => vec![v3(a, 0).angle_to(v3(a, 3))],
        "v3.distanceTo" => vec![v3(a, 0).distance_to(v3(a, 3))],
        "v3.distanceToSquared" => vec![v3(a, 0).distance_to_squared(v3(a, 3))],
        "v3.manhattanDistanceTo" => vec![v3(a, 0).manhattan_distance_to(v3(a, 3))],
        "v3.applyEuler" => v3(a, 0).apply_euler(e(a, 3)).to_array().to_vec(),
        "v3.applyAxisAngle" => v3(a, 0).apply_axis_angle(v3(a, 3), a[6]).to_array().to_vec(),
        "v3.applyMatrix3" => v3(a, 0).apply_matrix3(&m3(a, 3)).to_array().to_vec(),
        "v3.applyNormalMatrix" => v3(a, 0).apply_normal_matrix(&m3(a, 3)).to_array().to_vec(),
        "v3.applyMatrix4" => v3(a, 0).apply_matrix4(&m4(a, 3)).to_array().to_vec(),
        "v3.applyQuaternion" => v3(a, 0).apply_quaternion(q(a, 3)).to_array().to_vec(),
        "v3.transformDirection" => v3(a, 0).transform_direction(&m4(a, 3)).to_array().to_vec(),
        "v3.setFromSphericalCoords" => Vector3::from_spherical_coords(a[0], a[1], a[2]).to_array().to_vec(),
        "v3.setFromCylindricalCoords" => Vector3::from_cylindrical_coords(a[0], a[1], a[2]).to_array().to_vec(),
        "v3.setFromMatrixPosition" => Vector3::from_matrix_position(&m4(a, 0)).to_array().to_vec(),
        "v3.setFromMatrixScale" => Vector3::from_matrix_scale(&m4(a, 0)).to_array().to_vec(),
        "v3.setFromMatrixColumn" => Vector3::from_matrix_column(&m4(a, 0), a[16] as usize).to_array().to_vec(),
        // ---- Vector2
        "v2.add" => v2(a, 0).add(v2(a, 2)).to_array().to_vec(),
        "v2.addScaledVector" => v2(a, 0).add_scaled_vector(v2(a, 2), a[4]).to_array().to_vec(),
        "v2.sub" => v2(a, 0).sub(v2(a, 2)).to_array().to_vec(),
        "v2.multiply" => v2(a, 0).multiply(v2(a, 2)).to_array().to_vec(),
        "v2.multiplyScalar" => v2(a, 0).multiply_scalar(a[2]).to_array().to_vec(),
        "v2.divideScalar" => v2(a, 0).divide_scalar(a[2]).to_array().to_vec(),
        "v2.min" => v2(a, 0).min(v2(a, 2)).to_array().to_vec(),
        "v2.max" => v2(a, 0).max(v2(a, 2)).to_array().to_vec(),
        "v2.clampLength" => v2(a, 0).clamp_length(a[2], a[3]).to_array().to_vec(),
        "v2.round" => v2(a, 0).round().to_array().to_vec(),
        "v2.dot" => vec![v2(a, 0).dot(v2(a, 2))],
        "v2.cross" => vec![v2(a, 0).cross(v2(a, 2))],
        "v2.length" => vec![v2(a, 0).length()],
        "v2.normalize" => v2(a, 0).normalize().to_array().to_vec(),
        "v2.setLength" => v2(a, 0).set_length(a[2]).to_array().to_vec(),
        "v2.lerp" => v2(a, 0).lerp(v2(a, 2), a[4]).to_array().to_vec(),
        "v2.distanceTo" => vec![v2(a, 0).distance_to(v2(a, 2))],
        "v2.applyMatrix3" => v2(a, 0).apply_matrix3(&m3(a, 2)).to_array().to_vec(),
        "v2.angle" => vec![v2(a, 0).angle()],
        "v2.angleTo" => vec![v2(a, 0).angle_to(v2(a, 2))],
        "v2.rotateAround" => v2(a, 0).rotate_around(v2(a, 2), a[4]).to_array().to_vec(),
        // ---- Vector4
        "v4.add" => v4(a, 0).add(v4(a, 4)).to_array().to_vec(),
        "v4.multiplyScalar" => v4(a, 0).multiply_scalar(a[4]).to_array().to_vec(),
        "v4.applyMatrix4" => v4(a, 0).apply_matrix4(&m4(a, 4)).to_array().to_vec(),
        "v4.dot" => vec![v4(a, 0).dot(v4(a, 4))],
        "v4.length" => vec![v4(a, 0).length()],
        "v4.normalize" => v4(a, 0).normalize().to_array().to_vec(),
        "v4.lerp" => v4(a, 0).lerp(v4(a, 4), a[8]).to_array().to_vec(),
        // ---- Quaternion
        "q.setFromEuler" => Quaternion::from_euler(e(a, 0)).to_array().to_vec(),
        "q.setFromAxisAngle" => Quaternion::from_axis_angle(v3(a, 0), a[3]).to_array().to_vec(),
        "q.setFromRotationMatrix" => Quaternion::from_rotation_matrix(&m4(a, 0)).to_array().to_vec(),
        "q.setFromUnitVectors" => Quaternion::from_unit_vectors(v3(a, 0), v3(a, 3)).to_array().to_vec(),
        "q.angleTo" => vec![q(a, 0).angle_to(q(a, 4))],
        "q.rotateTowards" => q(a, 0).rotate_towards(q(a, 4), a[8]).to_array().to_vec(),
        "q.conjugate" => q(a, 0).conjugate().to_array().to_vec(),
        "q.invert" => q(a, 0).invert().to_array().to_vec(),
        "q.dot" => vec![q(a, 0).dot(q(a, 4))],
        "q.lengthSq" => vec![q(a, 0).length_sq()],
        "q.length" => vec![q(a, 0).length()],
        "q.normalize" => q(a, 0).normalize().to_array().to_vec(),
        "q.multiply" => q(a, 0).multiply(q(a, 4)).to_array().to_vec(),
        "q.premultiply" => q(a, 0).premultiply(q(a, 4)).to_array().to_vec(),
        "q.multiplyQuaternions" => Quaternion::multiply_quaternions(q(a, 0), q(a, 4)).to_array().to_vec(),
        "q.slerp" => q(a, 0).slerp(q(a, 4), a[8]).to_array().to_vec(),
        "q.slerpQuaternions" => Quaternion::slerp_quaternions(q(a, 0), q(a, 4), a[8]).to_array().to_vec(),
        // ---- Euler
        "e.setFromRotationMatrix" => eul(Euler::from_rotation_matrix(&m4(a, 0), ord(a[16]))),
        "e.setFromQuaternion" => eul(Euler::from_quaternion(q(a, 0), ord(a[4]))),
        "e.reorder" => eul(e(a, 0).reorder(ord(a[4]))),
        // ---- Matrix4
        "m4.set" => Matrix4::set(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11], a[12], a[13], a[14], a[15]).to_array().to_vec(),
        "m4.multiply" => m4(a, 0).multiply(&m4(a, 16)).to_array().to_vec(),
        "m4.premultiply" => m4(a, 0).premultiply(&m4(a, 16)).to_array().to_vec(),
        "m4.multiplyMatrices" => Matrix4::multiply_matrices(&m4(a, 0), &m4(a, 16)).to_array().to_vec(),
        "m4.multiplyScalar" => m4(a, 0).multiply_scalar(a[16]).to_array().to_vec(),
        "m4.determinant" => vec![m4(a, 0).determinant()],
        "m4.transpose" => m4(a, 0).transpose().to_array().to_vec(),
        "m4.invert" => m4(a, 0).invert().to_array().to_vec(),
        "m4.scale" => m4(a, 0).scale(v3(a, 16)).to_array().to_vec(),
        "m4.getMaxScaleOnAxis" => vec![m4(a, 0).get_max_scale_on_axis()],
        "m4.compose" => Matrix4::compose(v3(a, 0), q(a, 3), v3(a, 7)).to_array().to_vec(),
        "m4.decompose" => {
            let (p, r, s) = m4(a, 0).decompose();
            [&p.to_array()[..], &r.to_array()[..], &s.to_array()[..]].concat()
        }
        "m4.extractRotation" => Matrix4::extract_rotation(&m4(a, 0)).to_array().to_vec(),
        "m4.makeBasis" => Matrix4::make_basis(v3(a, 0), v3(a, 3), v3(a, 6)).to_array().to_vec(),
        "m4.extractBasis" => {
            let (x, y, z) = m4(a, 0).extract_basis();
            [x.to_array(), y.to_array(), z.to_array()].concat()
        }
        "m4.lookAt" => m4(a, 0).look_at(v3(a, 16), v3(a, 19), v3(a, 22)).to_array().to_vec(),
        "m4.setPosition" => m4(a, 0).set_position(v3(a, 16)).to_array().to_vec(),
        "m4.copyPosition" => m4(a, 0).copy_position(&m4(a, 16)).to_array().to_vec(),
        "m4.makeTranslation" => Matrix4::make_translation(a[0], a[1], a[2]).to_array().to_vec(),
        "m4.makeScale" => Matrix4::make_scale(a[0], a[1], a[2]).to_array().to_vec(),
        "m4.makeShear" => Matrix4::make_shear(a[0], a[1], a[2], a[3], a[4], a[5]).to_array().to_vec(),
        "m4.setFromMatrix3" => Matrix4::from_matrix3(&m3(a, 0)).to_array().to_vec(),
        "m4.makeRotationFromQuaternion" => Matrix4::make_rotation_from_quaternion(q(a, 0)).to_array().to_vec(),
        "m4.makeRotationFromEuler" => Matrix4::make_rotation_from_euler(e(a, 0)).to_array().to_vec(),
        "m4.makeRotationX" => Matrix4::make_rotation_x(a[0]).to_array().to_vec(),
        "m4.makeRotationY" => Matrix4::make_rotation_y(a[0]).to_array().to_vec(),
        "m4.makeRotationZ" => Matrix4::make_rotation_z(a[0]).to_array().to_vec(),
        "m4.makeRotationAxis" => Matrix4::make_rotation_axis(v3(a, 0), a[3]).to_array().to_vec(),
        "m4.makePerspective" => Matrix4::make_perspective(a[0], a[1], a[2], a[3], a[4], a[5]).to_array().to_vec(),
        "m4.makeOrthographic" => Matrix4::make_orthographic(a[0], a[1], a[2], a[3], a[4], a[5]).to_array().to_vec(),
        // ---- Matrix3
        "m3.set" => Matrix3::set(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]).to_array().to_vec(),
        "m3.setFromMatrix4" => Matrix3::from_matrix4(&m4(a, 0)).to_array().to_vec(),
        "m3.multiply" => m3(a, 0).multiply(&m3(a, 9)).to_array().to_vec(),
        "m3.premultiply" => m3(a, 0).premultiply(&m3(a, 9)).to_array().to_vec(),
        "m3.multiplyScalar" => m3(a, 0).multiply_scalar(a[9]).to_array().to_vec(),
        "m3.determinant" => vec![m3(a, 0).determinant()],
        "m3.invert" => m3(a, 0).invert().to_array().to_vec(),
        "m3.transpose" => m3(a, 0).transpose().to_array().to_vec(),
        "m3.getNormalMatrix" => Matrix3::get_normal_matrix(&m4(a, 0)).to_array().to_vec(),
        // ---- Color
        "c.setHex" => Color::from_hex(a[0]).to_array().to_vec(),
        "c.getHex" => vec![c(a, 0).get_hex() as f64],
        "c.hexRoundTrip" => vec![Color::from_hex(a[0]).get_hex() as f64],
        "c.setHSL" => Color::from_hsl(a[0], a[1], a[2]).to_array().to_vec(),
        "c.getHSL" => { let (h, s, l) = c(a, 0).get_hsl(); vec![h, s, l] }
        "c.offsetHSL" => c(a, 0).offset_hsl(a[3], a[4], a[5]).to_array().to_vec(),
        "c.convertSRGBToLinear" => c(a, 0).convert_srgb_to_linear().to_array().to_vec(),
        "c.convertLinearToSRGB" => c(a, 0).convert_linear_to_srgb().to_array().to_vec(),
        "c.add" => c(a, 0).add(c(a, 3)).to_array().to_vec(),
        "c.addScalar" => c(a, 0).add_scalar(a[3]).to_array().to_vec(),
        "c.sub" => c(a, 0).sub(c(a, 3)).to_array().to_vec(),
        "c.multiply" => c(a, 0).multiply(c(a, 3)).to_array().to_vec(),
        "c.multiplyScalar" => c(a, 0).multiply_scalar(a[3]).to_array().to_vec(),
        "c.lerp" => c(a, 0).lerp(c(a, 3), a[6]).to_array().to_vec(),
        "c.lerpColors" => Color::lerp_colors(c(a, 0), c(a, 3), a[6]).to_array().to_vec(),
        "c.lerpHSL" => c(a, 0).lerp_hsl(c(a, 3), a[6]).to_array().to_vec(),
        "c.applyMatrix3" => c(a, 0).apply_matrix3(&m3(a, 3)).to_array().to_vec(),
        // ---- MathUtils
        "mu.clamp" => vec![mu::clamp(a[0], a[1], a[2])],
        "mu.euclideanModulo" => vec![mu::euclidean_modulo(a[0], a[1])],
        "mu.mapLinear" => vec![mu::map_linear(a[0], a[1], a[2], a[3], a[4])],
        "mu.inverseLerp" => vec![mu::inverse_lerp(a[0], a[1], a[2])],
        "mu.lerp" => vec![mu::lerp(a[0], a[1], a[2])],
        "mu.damp" => vec![mu::damp(a[0], a[1], a[2], a[3])],
        "mu.pingpong" => vec![mu::pingpong(a[0], a[1])],
        "mu.smoothstep" => vec![mu::smoothstep(a[0], a[1], a[2])],
        "mu.smootherstep" => vec![mu::smootherstep(a[0], a[1], a[2])],
        "mu.degToRad" => vec![mu::deg_to_rad(a[0])],
        "mu.radToDeg" => vec![mu::rad_to_deg(a[0])],
        _ => return None,
    })
}

fn rows(v: &Value) -> Vec<Vec<f64>> {
    v.as_array().expect("rows").iter().map(f64s).collect()
}

#[test]
fn three_maths_matches_three_js() {
    let g = Golden::load("core/three.json");
    assert_eq!(g.doc["three"].as_str(), Some("170"), "the port follows three r170");
    let golden_orders: Vec<&str> = g.doc["orders"].as_array().unwrap().iter().map(|o| o.as_str().unwrap()).collect();
    let ours: Vec<&str> = ORDERS.iter().map(|o| o.as_str()).collect();
    assert_eq!(golden_orders, ours, "Euler order indices");

    let (mut exact_cases, mut tol_cases, mut exact_values, mut tol_values, mut tol_identical) = (0, 0, 0, 0, 0);
    let mut failures = Vec::new();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let exact = c["input"]["exact"].as_bool().unwrap();
        let input = rows(&c["input"]["rows"]);
        let want: Vec<f64> = rows(&c["output"]["rows"]).concat();
        let mut got = Vec::with_capacity(want.len());
        for row in &input {
            got.extend(run(name, row).unwrap_or_else(|| panic!("core/three.json: no Rust call for case {name}")));
        }
        assert_eq!(got.len(), want.len(), "{name}: result length");
        let st = compare(name, &got, &want, if exact { Tol::EXACT } else { Tol::DEFAULT });
        if exact {
            exact_cases += 1;
            exact_values += st.n;
        } else {
            tol_cases += 1;
            tol_values += st.n;
            tol_identical += st.exact;
            println!("{}", st.summary());
        }
        if st.bad > 0 {
            failures.push(st.summary());
        }
    }
    println!(
        "three r170: {exact_cases} exact methods ({exact_values} values, all bit-identical unless listed below); \
         {tol_cases} methods with sin / cos / atan2 / asin / acos inside ({tol_values} values, {tol_identical} bit-identical)"
    );
    assert!(failures.is_empty(), "methods off:\n{}", failures.join("\n"));
}
