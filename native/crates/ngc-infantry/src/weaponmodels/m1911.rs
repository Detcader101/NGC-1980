use super::common::*;
use super::*;
pub(super) fn build(model: &mut Model, g: ObjId, o: &Value) -> WeaponParts {
    let hi = o["detail"] != "low";
    model.graph[g].name = "M1911A1".into();
    let (p, pd, pe, hole) = (0x37393b, 0x232527, 0x2f3134, 0x070708);
    let gr = meshkit::surface_paint(0x3d2b1e, "plastic");
    let grd = meshkit::surface_paint(0x22170f, "plastic");
    let (mut k, mut kg) = (Kit::default(), Kit::default());
    let seg = if hi { 16 } else { 8 };
    let cz = |y: f64| 0.022 + (-0.05 - y) * 0.2236;
    let arch =
        |y: f64| if y < -0.08 { 0.0035 * m::sin(std::f64::consts::PI * m::min(1.0, (-0.08 - y) / 0.085)) } else { 0.0 };
    let fz = |y: f64| cz(y) - 0.021;
    let bz = |y: f64| cz(y) + 0.021 + arch(y);
    k.prism(
        &[
            [0.024, -0.032],
            [-0.152, -0.032],
            [-0.152, -0.0445],
            [-0.068, -0.046],
            [-0.062, -0.05],
            [0.004, -0.05],
            [0.024, -0.046],
        ],
        0.021,
        p,
        [0.0; 3],
        "zy",
        [0.0; 3],
        if hi { 0.0015 } else { 0.0 },
    );
    let mut ol = vec![[fz(-0.046), -0.046], [0.04, -0.046], [bz(-0.08) - 0.001, -0.08]];
    let n = if hi { 6 } else { 3 };
    for i in 1..=n {
        let y = -0.08 - 0.078 * i as f64 / n as f64;
        ol.push([bz(y), y]);
    }
    ol.push([fz(-0.158), -0.158]);
    k.prism(&ol, 0.025, p, [0.0; 3], "zy", [0.0; 3], if hi { 0.002 } else { 0.0 });
    if hi {
        for i in 0..11 {
            let y = -0.09 - i as f64 * 0.0062;
            k.box_(0.019, 0.0012, 0.0016, pd, [0.0, y, bz(y) + 0.0002], [0.0; 3], 1);
        }
        k.add(
            ngc_geo::primitives::torus_geometry(0.0032, 0.0011, 6.0, 12.0, std::f64::consts::TAU),
            pe,
            [0.0, -0.1615, bz(-0.158) - 0.004],
            [0.0, std::f64::consts::PI / 2.0, 0.0].into(),
            None,
            PaintMode::World,
        );
    }
    k.prism(
        &[
            [fz(-0.076) + 0.002, -0.077],
            [-0.056, -0.078],
            [-0.064, -0.074],
            [-0.069, -0.062],
            [-0.064, -0.05],
            [-0.058, -0.05],
            [-0.062, -0.061],
            [-0.058, -0.07],
            [-0.052, -0.072],
            [fz(-0.07) + 0.002, -0.071],
        ],
        0.009,
        p,
        [0.0; 3],
        "zy",
        [0.0; 3],
        if hi { 0.0015 } else { 0.0 },
    );
    k.prism(
        &[
            [0.024, -0.036],
            [0.04, -0.034],
            [0.054, -0.037],
            [0.058, -0.042],
            [0.052, -0.047],
            [0.046, -0.05],
            [bz(-0.074) + 0.0025, -0.074],
            [bz(-0.084) + 0.001, -0.084],
            [bz(-0.07) - 0.004, -0.07],
            [0.036, -0.05],
            [0.024, -0.045],
        ],
        0.018,
        pe,
        [0.0; 3],
        "zy",
        [0.0; 3],
        if hi { 0.0015 } else { 0.0 },
    );
    k.prism(
        &[[0.021, -0.039], [0.019, -0.0315], [0.006, -0.031], [-0.007, -0.0335], [-0.006, -0.037], [0.012, -0.0405]],
        0.003,
        pd,
        [-0.0122, 0.0, 0.0],
        "zy",
        [0.0; 3],
        if hi { 0.0007 } else { 0.0 },
    );
    k.cyl(0.0045, 0.0045, 0.002, pd, [-0.0115, -0.037, 0.018], "x", 12, None, false);
    k.prism(
        &[
            [-0.066, -0.041],
            [-0.06, -0.048],
            [-0.05, -0.0465],
            [-0.034, -0.042],
            [-0.027, -0.037],
            [-0.03, -0.0305],
            [-0.04, -0.032],
            [-0.057, -0.036],
        ],
        0.003,
        pd,
        [-0.0122, 0.0, 0.0],
        "zy",
        [0.0; 3],
        if hi { 0.0007 } else { 0.0 },
    );
    k.cyl(0.0042, 0.0042, 0.003, pd, [-0.0125, -0.0435, -0.061], "x", 12, None, false);
    rivet(&mut k, 1.0, 0.0105, -0.0435, -0.061, pe, 0.0028, 10);
    k.cyl(0.0046, 0.0046, 0.003, pe, [-0.0128, -0.059, fz(-0.059) - 0.006], "x", 12, None, false);
    if hi {
        for s in [-1.0, 1.0] {
            for (y, z) in [(-0.0365, 0.02), (-0.041, 0.006)] {
                rivet(&mut k, s, 0.0103, y, z, pe, 0.0022, 8);
            }
        }
    }
    let y0 = -0.058;
    let y1 = -0.148;
    let out = [
        [fz(y0) + 0.003, y0, 0.003],
        [bz(y0) - 0.003, y0, 0.003],
        [bz(y1) - 0.004, y1, 0.005],
        [fz(y1) + 0.003, y1, 0.005],
    ];
    let inner = [
        [fz(y0 - 0.005) + 0.006, y0 - 0.005],
        [bz(y0 - 0.005) - 0.0065, y0 - 0.005],
        [bz(y1 + 0.006) - 0.0075, y1 + 0.006],
        [fz(y1 + 0.006) + 0.006, y1 + 0.006],
    ];
    for sx in [-1.0, 1.0] {
        kg.prism(
            &meshkit::round_poly(&out, if hi { 3 } else { 1 }),
            0.0046,
            gr.clone(),
            [sx * 0.0147, 0.0, 0.0],
            "zy",
            [0.0; 3],
            if hi { 0.0016 } else { 0.0 },
        );
        if hi {
            for dir in [1.0, -1.0] {
                for i in -24..=24 {
                    let d = [std::f64::consts::FRAC_1_SQRT_2, dir * std::f64::consts::FRAC_1_SQRT_2];
                    let nrm = [-d[1], d[0]];
                    let o = [cz(-0.103) + nrm[0] * i as f64 * 0.0033, -0.103 + nrm[1] * i as f64 * 0.0033];
                    let Some(t) = clip_line(&inner, o, d) else { continue };
                    let length = t[1] - t[0];
                    if length < 0.003 {
                        continue;
                    }
                    let mid = (t[0] + t[1]) / 2.0;
                    kg.box_(
                        0.0008,
                        0.0009,
                        length,
                        grd.clone(),
                        [sx * 0.0169, o[1] + d[1] * mid, o[0] + d[0] * mid],
                        [-m::atan2(d[1], d[0]), 0.0, 0.0],
                        1,
                    );
                }
            }
        }
        for y in [-0.068, -0.138] {
            kg.cyl(
                0.0058,
                0.0058,
                0.0012,
                gr.clone(),
                [sx * 0.0171, y, cz(y) + 0.001],
                "x",
                if hi { 14 } else { 8 },
                None,
                false,
            );
            kg.cyl(
                0.0032,
                0.0032,
                0.0012,
                pd,
                [sx * 0.0178, y, cz(y) + 0.001],
                "x",
                if hi { 12 } else { 6 },
                None,
                false,
            );
            if hi {
                kg.box_(0.0006, 0.0006, 0.005, hole, [sx * 0.0184, y, cz(y) + 0.001], [0.0; 3], 1);
            }
        }
    }
    mesh(model, &k, g, "body", "steel");
    mesh(model, &kg, g, "grips", "plastic");
    let mut draws = k.source_geometry_draws() + kg.source_geometry_draws();
    let mut parts = vec![];
    let mut ks = Kit::default();
    section(
        &mut ks,
        &meshkit::round_poly(
            &[
                [-0.0108, -0.032, 0.0008],
                [0.0108, -0.032, 0.0008],
                [0.0108, -0.013, 0.003],
                [0.0075, -0.004, 0.003],
                [-0.0075, -0.004, 0.003],
                [-0.0108, -0.013, 0.003],
            ],
            if hi { 3 } else { 1 },
        ),
        0.011,
        -0.185,
        1.0,
        0.0,
        p,
    );
    section(
        &mut ks,
        &meshkit::round_poly(
            &[[-0.0108, -0.0445, 0.005], [0.0108, -0.0445, 0.005], [0.0108, -0.031, 0.0005], [-0.0108, -0.031, 0.0005]],
            2,
        ),
        -0.152,
        -0.185,
        1.0,
        0.0,
        p,
    );
    lathe(
        &mut ks,
        &[[0.0059, 0.0], [0.0088, 0.0], [0.0092, 0.0015], [0.0092, 0.0055]],
        pe,
        [0.0, -0.02, -0.1905],
        "z",
        seg,
    );
    lathe(&mut ks, &[[0.0001, 0.004], [0.0056, 0.004], [0.0056, 0.0]], hole, [0.0, -0.02, -0.191], "z", seg);
    lathe(&mut ks, &[[0.0056, 0.0], [0.0059, 0.0], [0.0059, 0.006]], 0x45484c, [0.0, -0.02, -0.191], "z", seg);
    lathe(
        &mut ks,
        &[[0.0001, 0.002], [0.003, 0.002], [0.003, 0.0], [0.0045, 0.0], [0.0045, 0.004]],
        pe,
        [0.0, -0.0375, -0.1875],
        "z",
        if hi { 10 } else { 6 },
    );
    if hi {
        for sx in [-1.0, 1.0] {
            for i in 0..9 {
                ks.box_(0.0012, 0.0175, 0.0013, pd, [sx * 0.0104, -0.0205, 0.0065 - i as f64 * 0.0031], [0.0; 3], 1);
            }
        }
    }
    ks.box_(0.0007, 0.0095, 0.031, hole, [0.0107, -0.0118, -0.046], [0.0; 3], 1);
    ks.box_(0.0007, 0.0052, 0.027, 0x4a4d50, [0.01095, -0.0122, -0.046], [0.0; 3], 1);
    if hi {
        rbox(&mut ks, [0.012, 0.016, 0.0012], 0.0005, pe, [0.0, -0.019, 0.0112], [0.0; 3], 1);
        ks.cyl(0.0018, 0.0018, 0.0014, pd, [0.0, -0.02, 0.0118], "z", 8, None, false);
    }
    ks.prism(
        &[[-0.168, -0.0045], [-0.178, -0.0045], [-0.1765, -0.0015], [-0.1735, 0.0], [-0.1705, -0.001]],
        0.0022,
        pd,
        [0.0; 3],
        "zy",
        [0.0; 3],
        0.0,
    );
    for s in [-1.0, 1.0] {
        rbox(&mut ks, [0.0045, 0.0052, 0.0062], 0.0008, pd, [s * 0.00475, -0.0026, 0.003], [0.0; 3], 1);
    }
    rbox(&mut ks, [0.014, 0.0018, 0.0068], 0.0006, pd, [0.0, -0.0042, 0.003], [0.0; 3], 1);
    draws += ks.source_geometry_draws();
    parts.push(("slide".into(), part(model, &ks, "slide", g, [0.0; 3])));
    let mut kh = Kit::default();
    kh.prism(
        &[
            [-0.006, -0.006],
            [0.004, -0.006],
            [0.006, 0.004],
            [0.012, 0.016],
            [0.016, 0.02],
            [0.0135, 0.0232],
            [0.008, 0.0215],
            [0.0, 0.016],
            [-0.006, 0.01],
        ],
        0.0075,
        pd,
        [0.0; 3],
        "zy",
        [0.0; 3],
        if hi { 0.0008 } else { 0.0 },
    );
    if hi {
        for i in 0..4 {
            kh.box_(
                0.0078,
                0.0007,
                0.0012,
                hole,
                [0.0, 0.0175 + i as f64 * 0.0014, 0.0145 - i as f64 * 0.0018],
                [0.6, 0.0, 0.0],
                1,
            );
        }
    }
    draws += kh.source_geometry_draws();
    parts.push(("hammer".into(), part(model, &kh, "hammer", g, [0.0, -0.026, 0.022])));
    let mut km = Kit::default();
    m1911_mag(&mut km, hi, 0.0);
    draws += km.source_geometry_draws();
    let mag = part(model, &km, "mag", g, [0.0, -0.05, 0.028]);
    model.graph[mag].set_rotation(Euler::xyz(-0.22, 0.0, 0.0));
    parts.push(("mag".into(), mag));
    let mut kt = Kit::default();
    rbox(&mut kt, [0.0072, 0.013, 0.0042], 0.0016, pd, [0.0, -0.002, 0.004], [0.0; 3], 1);
    rbox(&mut kt, [0.006, 0.003, 0.024], 0.001, pd, [0.0, 0.0055, 0.018], [0.0; 3], 1);
    draws += kt.source_geometry_draws();
    parts.push(("trigger".into(), part(model, &kt, "trigger", g, [0.0, -0.056, -0.04])));
    let mut result = WeaponParts {
        source_geometry_draws: draws,
        group: g,
        parts,
        anchors: json!({"grip":[0,-0.1,0.03],"fore":[-0.012,-0.11,0.028],"magwell":[0,-0.16,0.045],"slideRear":[0,-0.02,0],"muzzle":[0,-0.02,-0.195],"ejection":[0.014,-0.012,-0.045],"slideStop":[-0.014,-0.04,-0.04]}),
        sight: json!({"eyeRelief":0.55,"height":0.018}),
        key: "M1911A1".into(),
        sub: None,
        visible_values: vec![],
        links: vec![],
        bipod_sides: vec![],
        reticle_done: false,
        mag_home: Some(Vector3::new(0.0, -0.05, 0.028)),
    };
    result.set_state(model, &json!({}));
    result
}
