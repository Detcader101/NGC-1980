use super::common::*;
use super::*;
pub(super) fn add(
    model: &mut Model,
    g: ObjId,
    parts: &mut Vec<(String, ObjId)>,
    anchors: &mut Value,
    sight: &mut Value,
    hi: bool,
) -> u64 {
    let (by, ty, a, ad, p, pd) = (-0.066, -0.122, 0x3e4145, 0x2a2c2f, 0x3c3f43, 0x26282b);
    let f = meshkit::surface_paint(0x232426, "plastic");
    let (mut k, mut kf) = (Kit::default(), Kit::default());
    let seg = if hi { 20 } else { 10 };
    let c = if hi { 2 } else { 1 };
    let r = 0.029;
    let cy = by - 0.004;
    let mut ol = vec![];
    for i in 0..=seg {
        let a = -std::f64::consts::PI / 2.0 + 0.75 + (std::f64::consts::PI * 2.0 - 1.5) * i as f64 / seg as f64;
        ol.push([m::cos(a) * r, m::sin(a) * r]);
    }
    section(&mut kf, &ol, -0.178, -0.414, 0.97, cy, f.clone());
    if hi {
        for i in 0..10 {
            let z = -0.196 - i as f64 * 0.021;
            let s = 1.0 - 0.03 * ((-0.178 - z) / 0.236);
            let mut geo = ngc_geo::primitives::cylinder_geometry_with(ngc_geo::primitives::CylinderParams {
                radius_top: r * s + 0.0016,
                radius_bottom: r * s + 0.0016,
                height: 0.007,
                radial_segments: 14.0,
                height_segments: 1.0,
                open_ended: false,
                theta_start: std::f64::consts::PI - 2.4 / 2.0,
                theta_length: 2.4,
            });
            geo.rotate_x(std::f64::consts::PI / 2.0);
            kf.add(geo, f.clone(), [0.0, cy, z], [0.0; 3].into(), None, PaintMode::World);
        }
    }
    lathe(
        &mut k,
        &[[0.001, 0.0], [0.012, 0.0], [0.024, 0.004], [0.024, 0.008], [0.0225, 0.012], [0.001, 0.012]],
        p,
        [0.0, by - 0.002, -0.424],
        "z",
        if hi { 16 } else { 8 },
    );
    rbox(&mut k, [0.016, 0.005, 0.022], 0.002, p, [0.0, cy + r + 0.0015, -0.2], [0.0; 3], 1);
    rbox(&mut k, [0.021, 0.0022, 0.05], 0.001, pd, [0.0, cy + r + 0.0045, -0.232], [0.0; 3], 1);
    if hi {
        for i in 0..4 {
            k.box_(0.012, 0.0006, 0.0012, 0x8a8c88, [0.0, cy + r + 0.0058, -0.218 - i as f64 * 0.009], [0.0; 3], 1);
        }
    }
    section(
        &mut k,
        &meshkit::round_poly(
            &[[-0.026, -0.105, 0.003], [0.026, -0.105, 0.003], [0.026, -0.09, 0.003], [-0.026, -0.09, 0.003]],
            if hi { 2 } else { 1 },
        ),
        -0.16,
        -0.405,
        1.0,
        0.0,
        a,
    );
    for sx in [-1.0, 1.0] {
        rbox(&mut k, [0.004, 0.02, 0.2], 0.0015, a, [sx * 0.0255, -0.107, -0.3], [0.0; 3], 1);
        if hi {
            k.box_(0.0008, 0.0016, 0.2, ad, [sx * 0.0262, -0.097, -0.3], [0.0; 3], 1);
            for z in [-0.23, -0.37] {
                rivet(&mut k, sx, 0.0275, -0.1, z, ad, 0.003, 10);
            }
        }
    }
    rbox(&mut k, [0.054, 0.062, 0.046], 0.004, a, [0.0, -0.121, -0.183], [0.0; 3], c);
    rbox(&mut k, [0.03, 0.014, 0.066], 0.004, a, [0.0, -0.152, -0.2], [0.0; 3], c);
    rbox(&mut k, [0.006, 0.015, 0.005], 0.002, ad, [0.0, -0.165, -0.195], [0.25, 0.0, 0.0], 1);
    for (from, to) in [
        ([0.0, -0.157, -0.229], [0.0, -0.178, -0.222]),
        ([0.0, -0.178, -0.222], [0.0, -0.18, -0.166]),
        ([0.0, -0.18, -0.166], [0.0, -0.152, -0.162]),
    ] {
        k.capsule(from, to, 0.0032, 0.0032, ad, if hi { 8 } else { 6 }, None, 2, 1);
    }
    rbox(&mut k, [0.012, 0.004, 0.008], 0.0015, ad, [0.0, -0.161, -0.214], [0.0; 3], 1);
    rbox(&mut k, [0.006, 0.012, 0.022], 0.002, ad, [-0.0285, -0.101, -0.245], [0.0; 3], 1);
    rbox(&mut k, [0.006, 0.03, 0.05], 0.002, p, [-0.019, -0.02, -0.07], [0.0; 3], 1);
    k.cyl(0.0062, 0.0062, 0.006, pd, [-0.0245, -0.03, -0.088], "x", if hi { 14 } else { 8 }, None, false);
    if hi {
        for i in 0..10 {
            let angle = i as f64 / 10.0 * std::f64::consts::PI * 2.0;
            k.box_(
                0.0062,
                0.001,
                0.001,
                p,
                [-0.0245, -0.03 + m::sin(angle) * 0.0062, -0.088 + m::cos(angle) * 0.0062],
                [angle, 0.0, 0.0],
                1,
            );
        }
    }
    let mut arc = vec![];
    let n = if hi { 10 } else { 4 };
    let pt = |r: f64, f: f64| [-0.02 - r * m::cos(f), -0.004 - r * m::sin(f)];
    for i in 0..=n {
        arc.push(pt(0.046, -0.08 + (0.72 - -0.08) * i as f64 / n as f64));
    }
    for i in (0..=n).rev() {
        arc.push(pt(0.034, -0.08 + (0.72 - -0.08) * i as f64 / n as f64));
    }
    k.prism(&arc, 0.0025, 0x2b2c2a, [-0.0265, 0.0, 0.0], "zy", [0.0; 3], if hi { 0.0006 } else { 0.0 });
    if hi {
        for i in 0..8 {
            let f = 0.0 + i as f64 * 0.085;
            let [z, y] = pt(0.0435, f);
            k.box_(
                0.0008,
                0.0006,
                if i % 2 != 0 { 0.003 } else { 0.005 },
                0xa8aaa4,
                [-0.0279, y, z],
                [-f, 0.0, 0.0],
                1,
            );
        }
    }
    mesh(model, &k, g, "m203body", "steel");
    mesh(model, &kf, g, "m203furniture", "plastic");
    let mut draws = k.source_geometry_draws() + kf.source_geometry_draws();
    let mut kt = Kit::default();
    let sg = if hi { 24 } else { 12 };
    for (points, pos, color) in [
        (vec![[0.0255, 0.0], [0.0255, 0.232]], [0.0, 0.0, -0.24], a),
        (vec![[0.0205, 0.004], [0.0215, 0.0], [0.0245, 0.0], [0.0255, 0.0025]], [0.0, 0.0, -0.24], a),
        (vec![[0.0255, 0.0], [0.0255, 0.006], [0.0205, 0.008]], [0.0, 0.0, -0.008], a),
        (vec![[0.0205, 0.244], [0.0205, 0.004]], [0.0, 0.0, -0.24], 0x17181a),
    ] {
        lathe(&mut kt, &points, color, pos, "z", sg);
    }
    kt.cyl(0.0206, 0.0206, 0.002, 0x0c0c0d, [0.0, 0.0, -0.012], "z", sg, None, false);
    rbox(&mut kt, [0.014, 0.006, 0.2], 0.002, a, [0.0, 0.0255, -0.12], [0.0; 3], 1);
    if hi {
        for i in 0..6 {
            let a = i as f64 / 6.0 * std::f64::consts::PI * 2.0;
            kt.box_(
                0.003,
                0.0012,
                0.05,
                0x101112,
                [m::cos(a) * 0.0203, m::sin(a) * 0.0203, -0.215],
                [0.0, 0.0, a + std::f64::consts::PI / 2.0],
                1,
            );
        }
    }
    draws += kt.source_geometry_draws();
    parts.push(("glBarrel".into(), part(model, &kt, "glBarrel", g, [0.0, ty, -0.2])));
    let mut kq = Kit::default();
    kq.cyl(0.0042, 0.0042, 0.005, 0x1f201e, [0.0; 3], "x", 10, None, false);
    rbox(&mut kq, [0.003, 0.005, 0.078], 0.0012, 0x1f201e, [0.0, 0.0, -0.03], [0.0; 3], 1);
    rbox(&mut kq, [0.003, 0.012, 0.003], 0.0008, 0x111111, [0.0, 0.006, -0.066], [0.0; 3], 1);
    if hi {
        rbox(&mut kq, [0.003, 0.003, 0.012], 0.001, 0x1f201e, [0.0, -0.004, 0.002], [0.0; 3], 1);
        rbox(&mut kq, [0.0026, 0.006, 0.006], 0.001, 0x1f201e, [0.0, -0.002, -0.072], [0.0; 3], 1);
    }
    draws += kq.source_geometry_draws();
    let arm = part(model, &kq, "quadArm", g, [-0.03, -0.004, -0.02]);
    let ap = aperture(model);
    let peep = model.add_mesh(
        arm,
        "",
        plate(&[[-0.006, -0.004], [0.006, -0.004], [0.006, 0.012], [-0.006, 0.012]], &[[0.0, 0.006, 0.0022]], 0.0015),
        &ap,
    );
    model.graph[peep].position = Vector3::new(0.0, 0.0, 0.006);
    draws += 8;
    parts.push(("quadArm".into(), arm));
    for (key, value) in [
        ("glFore", json!([0, -0.15, -0.25])),
        ("glTrigger", json!([0, -0.165, -0.2])),
        ("glBreech", json!([0, ty, -0.2])),
        ("glMuzzle", json!([0, ty, -0.44])),
        ("magGrip", json!([0, -0.21, -0.066])),
    ] {
        anchors[key] = value;
    }
    sight["quad"] = json!({"pivot":[-0.03,-0.004,-0.02],"rear":[-0.03,0.002,0.006],"front":[-0.03,0.002,-0.066]});
    draws
}
