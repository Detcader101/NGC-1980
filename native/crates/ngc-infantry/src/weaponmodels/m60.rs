use super::common::*;
use super::*;
pub(super) fn build(model: &mut Model, g: ObjId, o: &Value) -> WeaponParts {
    let hi = o["detail"] != "low";
    model.graph[g].name = "M60".into();
    let by = -0.075;
    let (p, pd, pe, hole) = (0x3b3e42, 0x27292c, 0x34373b, 0x070708);
    let f = meshkit::surface_paint(0x232426, "plastic");
    let fd = meshkit::surface_paint(0x151617, "plastic");
    let (mut k, mut kf) = (Kit::default(), Kit::default());
    let seg = if hi { 16 } else { 8 };
    let c = if hi { 2 } else { 1 };
    section(
        &mut k,
        &meshkit::round_poly(
            &[
                [-0.03, -0.043, 0.003],
                [0.03, -0.043, 0.003],
                [0.03, -0.124, if hi { 0.01 } else { 0.006 }],
                [-0.03, -0.124, if hi { 0.01 } else { 0.006 }],
            ],
            if hi { 3 } else { 1 },
        ),
        0.17,
        -0.05,
        1.0,
        0.0,
        p,
    );
    for sx in [-1.0, 1.0] {
        rbox(&mut k, [0.004, 0.011, 0.2], 0.0018, pe, [sx * 0.0302, -0.108, 0.065], [0.0; 3], c);
        rbox(&mut k, [0.003, 0.006, 0.215], 0.0012, pe, [sx * 0.0302, -0.049, 0.06], [0.0; 3], 1);
        rbox(&mut k, [0.004, 0.07, 0.034], 0.0015, pd, [sx * 0.0303, -0.083, -0.03], [0.0; 3], c);
        if hi {
            for z in [-0.002, 0.034, 0.07, 0.106, 0.142] {
                rivet(&mut k, sx, 0.0318, -0.06, z, pe, 0.0024, 8);
                rivet(&mut k, sx, 0.0318, -0.12, z, pe, 0.0024, 8);
            }
            for y in [-0.062, -0.104] {
                rivet(&mut k, sx, 0.0322, y, -0.03, pe, 0.0034, 10);
            }
        }
    }
    rbox(&mut k, [0.05, 0.014, 0.042], 0.003, p, [0.0, -0.037, -0.02], [0.0; 3], c);
    for sx in [-1.0, 1.0] {
        rbox(&mut k, [0.004, 0.016, 0.014], 0.0012, p, [sx * 0.0135, -0.027, -0.01], [0.0; 3], 1);
    }
    k.cyl(0.0095, 0.0095, 0.009, pd, [-0.0345, -0.037, -0.02], "x", seg, None, false);
    k.cyl(0.0075, 0.0075, 0.008, pd, [0.0335, -0.037, -0.02], "x", seg, None, false);
    if hi {
        for (x, r) in [(-0.0345, 0.0095), (0.0335, 0.0075)] {
            for i in 0..12 {
                let a = i as f64 / 12.0 * std::f64::consts::PI * 2.0;
                k.box_(
                    0.0085,
                    0.0012,
                    0.0012,
                    pe,
                    [x, -0.037 + m::sin(a) * r, -0.02 + m::cos(a) * r],
                    [a, 0.0, 0.0],
                    1,
                );
            }
        }
    }
    rbox(&mut k, [0.072, 0.004, 0.056], 0.0012, pd, [-0.007, -0.042, 0.028], [0.0; 3], 1);
    if hi {
        for z in [0.006, 0.05] {
            rbox(&mut k, [0.062, 0.006, 0.004], 0.0012, pe, [-0.004, -0.039, z], [0.0; 3], 1);
        }
        k.box_(0.05, 0.0012, 0.014, hole, [0.0, -0.0398, 0.028], [0.0; 3], 1);
    }
    rbox(&mut k, [0.012, 0.03, 0.062], 0.003, p, [-0.037, -0.062, 0.0], [0.0; 3], c);
    k.box_(0.0016, 0.024, 0.05, hole, [0.0302, -0.072, 0.05], [0.0; 3], 1);
    rbox(&mut k, [0.008, 0.004, 0.058], 0.0015, p, [0.033, -0.058, 0.05], [0.0; 3], 1);
    k.box_(0.0016, 0.006, 0.16, hole, [0.0302, -0.094, 0.085], [0.0; 3], 1);
    rbox(&mut k, [0.005, 0.011, 0.034], 0.002, pd, [-0.0335, -0.06, -0.05], [0.0; 3], 1);
    k.cyl(0.0042, 0.0042, 0.004, pe, [-0.0325, -0.06, -0.034], "x", 10, None, false);
    rbox(&mut k, [0.036, 0.016, 0.132], 0.004, pe, [0.0, -0.128, 0.045], [0.0; 3], c);
    k.cyl(0.0036, 0.0036, 0.042, pd, [0.0, -0.13, 0.002], "x", 10, None, false);
    k.capsule(
        [0.0, -0.132, -0.03],
        [0.0, -0.159, -0.022],
        0.0042,
        0.0042,
        pd,
        if hi { 8 } else { 6 },
        None,
        if hi { 3 } else { 1 },
        1,
    );
    k.capsule(
        [0.0, -0.159, -0.022],
        [0.0, -0.161, 0.046],
        0.0042,
        0.0042,
        pd,
        if hi { 8 } else { 6 },
        None,
        if hi { 3 } else { 1 },
        1,
    );
    kf.prism(
        &[[0.04, -0.125], [0.085, -0.125], [0.115, -0.245], [0.1, -0.255], [0.075, -0.25], [0.05, -0.135]],
        0.03,
        f.clone(),
        [0.0; 3],
        "zy",
        [0.0; 3],
        if hi { 0.005 } else { 0.0 },
    );
    if hi {
        for i in 0..7 {
            kf.box_(
                0.0305,
                0.0016,
                0.0016,
                fd.clone(),
                [0.0, -0.145 - i as f64 * 0.014, 0.0898 + i as f64 * 0.0035],
                [0.25, 0.0, 0.0],
                1,
            );
        }
    }
    rbox(&mut k, [0.058, 0.086, 0.012], 0.004, pd, [0.0, -0.088, 0.174], [0.0; 3], c);
    kf.prism(
        &[[0.17, -0.05], [0.44, -0.058], [0.448, -0.065], [0.448, -0.2], [0.44, -0.205], [0.2, -0.135], [0.17, -0.13]],
        0.05,
        f.clone(),
        [0.0; 3],
        "zy",
        [0.0; 3],
        if hi { 0.008 } else { 0.0 },
    );
    rbox(&mut kf, [0.056, 0.154, 0.016], if hi { 0.006 } else { 0.003 }, fd.clone(), [0.0, -0.131, 0.455], [0.0; 3], c);
    if hi {
        for i in 0..8 {
            kf.box_(0.046, 0.0016, 0.0016, f.clone(), [0.0, -0.074 - i as f64 * 0.016, 0.4635], [0.0; 3], 1);
        }
    }
    rbox(&mut kf, [0.046, 0.007, 0.085], 0.003, fd.clone(), [0.0, -0.2, 0.402], [0.08, 0.0, 0.0], 1);
    k.cyl(0.0035, 0.0035, 0.05, pd, [0.0, -0.203, 0.446], "x", 8, None, false);
    if hi {
        k.add(
            ngc_geo::primitives::torus_geometry(0.008, 0.0017, 6.0, 14.0, std::f64::consts::TAU),
            p,
            [-0.026, -0.12, 0.33],
            [0.0, std::f64::consts::PI / 2.0, 0.0].into(),
            None,
            PaintMode::World,
        );
    }
    section(
        &mut kf,
        &meshkit::round_poly(
            &[[-0.026, -0.067, 0.005], [0.026, -0.067, 0.005], [0.024, -0.131, 0.012], [-0.024, -0.131, 0.012]],
            if hi { 3 } else { 1 },
        ),
        -0.095,
        -0.255,
        0.96,
        0.0,
        f.clone(),
    );
    if hi {
        for sx in [-1.0, 1.0] {
            for i in 0..7 {
                let z = -0.112 - i as f64 * 0.02;
                rbox(
                    &mut kf,
                    [0.003, 0.028, 0.008],
                    0.0012,
                    hole,
                    [sx * 0.0252 * (1.0 - 0.04 * (i as f64 / 7.0)), -0.098, z],
                    [0.0; 3],
                    1,
                );
            }
        }
    }
    rbox(&mut k, [0.054, 0.066, 0.008], 0.004, p, [0.0, -0.099, -0.258], [0.0; 3], c);
    mesh(model, &k, g, "body", "steel");
    mesh(model, &kf, g, "furniture", "plastic");
    let mut draws = k.source_geometry_draws() + kf.source_geometry_draws();
    let mut parts = vec![];
    let mut kc = Kit::default();
    section(
        &mut kc,
        &meshkit::round_poly(
            &[[-0.031, -0.009, 0.001], [0.031, -0.009, 0.001], [0.031, 0.003, 0.006], [-0.031, 0.003, 0.006]],
            if hi { 3 } else { 1 },
        ),
        0.162,
        0.002,
        1.0,
        0.0,
        p,
    );
    rbox(&mut kc, [0.026, 0.004, 0.13], 0.0015, pe, [0.0, 0.004, 0.085], [0.0; 3], 1);
    kc.cyl(0.0042, 0.0042, 0.05, pd, [0.0, -0.004, 0.003], "x", 10, None, false);
    rbox(&mut kc, [0.03, 0.008, 0.012], 0.003, pd, [0.0, 0.003, 0.157], [0.0; 3], 1);
    rbox(&mut kc, [0.016, 0.01, 0.006], 0.002, pd, [0.0, 0.009, 0.164], [0.0; 3], 1);
    if hi {
        rbox(&mut kc, [0.012, 0.006, 0.09], 0.002, pd, [0.004, -0.012, 0.07], [0.0; 3], 1);
        for x in [-0.016, -0.004] {
            rbox(&mut kc, [0.006, 0.006, 0.026], 0.0015, pd, [x, -0.012, 0.024], [0.0, 0.5, 0.0], 1);
        }
    }
    draws += kc.source_geometry_draws();
    parts.push(("cover".into(), part(model, &kc, "cover", g, [0.0, -0.035, 0.0])));
    let mut kl = Kit::default();
    kl.cyl(0.0035, 0.0035, 0.024, pd, [0.0; 3], "x", 10, None, false);
    for sx in [-1.0, 1.0] {
        rbox(&mut kl, [0.003, 0.036, 0.003], 0.0009, pd, [sx * 0.0075, 0.018, 0.0], [0.0; 3], 1);
    }
    rbox(&mut kl, [0.018, 0.0035, 0.003], 0.001, pd, [0.0, 0.0345, 0.0], [0.0; 3], 1);
    if hi {
        for i in 0..6 {
            kl.box_(0.002, 0.0006, 0.0008, 0x7a7c78, [0.0075, 0.008 + i as f64 * 0.0045, -0.0015], [0.0; 3], 1);
        }
    }
    draws += kl.source_geometry_draws();
    let leaf = part(model, &kl, "leaf", g, [0.0, -0.02, -0.01]);
    let ap = aperture(model);
    let slide = model.add_mesh(
        leaf,
        "slide",
        plate(&[[-0.007, -0.004], [0.007, -0.004], [0.007, 0.008], [-0.007, 0.008]], &[[0.0, 0.002, 0.0022]], 0.0015),
        &ap,
    );
    model.graph[slide].position = Vector3::new(0.0, 0.018, 0.0);
    draws += 8;
    parts.push(("leaf".into(), leaf));
    let mut kh = Kit::default();
    rbox(&mut kh, [0.022, 0.009, 0.014], 0.0025, p, [-0.006, 0.0, 0.0], [0.0; 3], 1);
    kh.capsule(
        [0.006, 0.0, -0.012],
        [0.006, 0.0, 0.016],
        0.0058,
        0.0058,
        pd,
        if hi { 10 } else { 6 },
        None,
        if hi { 3 } else { 1 },
        1,
    );
    draws += kh.source_geometry_draws();
    parts.push(("cocking".into(), part(model, &kh, "cocking", g, [0.045, -0.095, 0.02])));
    let mut kb = Kit::default();
    lathe(&mut kb, &[[0.0125, 0.0], [0.019, 0.012], [0.0235, 0.016], [0.0235, 0.06]], p, [0.0, 0.0, -0.1], "z", seg);
    kb.cyl(0.0125, 0.0125, 0.51, pd, [0.0, 0.0, -0.345], "z", if hi { 14 } else { 8 }, None, false);
    lathe(
        &mut kb,
        &[[0.0125, 0.0], [0.0165, 0.003], [0.0165, 0.021], [0.0125, 0.024]],
        p,
        [0.0, 0.0, -0.212],
        "z",
        seg,
    );
    rbox(&mut kb, [0.012, 0.012, 0.022], 0.003, p, [0.013, 0.008, -0.2], [0.0; 3], 1);
    kb.cyl(0.012, 0.012, 0.22, p, [0.0, -0.03, -0.36], "z", if hi { 14 } else { 8 }, None, false);
    rbox(&mut kb, [0.02, 0.034, 0.03], 0.004, p, [0.0, -0.016, -0.47], [0.0; 3], c);
    kb.cyl(0.0135, 0.0135, 0.012, pe, [0.0, -0.03, -0.493], "z", 6, None, false);
    lathe(
        &mut kb,
        &[[0.0001, 0.0], [0.008, 0.001], [0.0115, 0.004]],
        pe,
        [0.0, -0.03, -0.5],
        "z",
        if hi { 10 } else { 6 },
    );
    rbox(&mut kb, [0.034, 0.024, 0.026], 0.004, p, [0.0, -0.04, -0.48], [0.0; 3], c);
    lathe(
        &mut kb,
        &[[0.0125, 0.0], [0.0155, 0.003], [0.0155, 0.021], [0.0125, 0.024]],
        p,
        [0.0, 0.0, -0.562],
        "z",
        seg,
    );
    kb.prism(
        &[[-0.539, 0.012], [-0.563, 0.012], [-0.556, 0.064], [-0.546, 0.064]],
        0.008,
        p,
        [0.0; 3],
        "zy",
        [0.0; 3],
        if hi { 0.0012 } else { 0.0 },
    );
    rbox(&mut kb, [0.0025, 0.012, 0.004], 0.0006, pd, [0.0, 0.067, -0.551], [0.0; 3], 1);
    lathe(&mut kb, &[[0.006, 0.0], [0.0148, 0.0], [0.0148, 0.02], [0.0125, 0.022]], p, [0.0, 0.0, -0.622], "z", seg);
    kb.cyl(0.0058, 0.0058, 0.002, hole, [0.0, 0.0, -0.6215], "z", 8, None, false);
    for i in 0..4 {
        let a = std::f64::consts::PI / 4.0 + i as f64 * std::f64::consts::PI / 2.0;
        rbox(
            &mut kb,
            [0.0078, 0.0034, 0.04],
            0.0012,
            p,
            [m::cos(a) * 0.0122, m::sin(a) * 0.0122, -0.641],
            [0.0, 0.0, a + std::f64::consts::PI / 2.0],
            1,
        );
    }
    if hi {
        kb.add(
            ngc_geo::primitives::torus_geometry(0.007, 0.0016, 6.0, 12.0, std::f64::consts::TAU),
            p,
            [0.0, -0.048, -0.455],
            [0.0, std::f64::consts::PI / 2.0, 0.0].into(),
            None,
            PaintMode::World,
        );
    }
    draws += kb.source_geometry_draws();
    let barrel = part(model, &kb, "barrel", g, [0.0, by, 0.0]);
    let glow_material = model.add_material(Material {
        key: format!("M60.glow/{}", g.0),
        kind: MaterialKind::Basic,
        color: Color::from_hex(0xff3a10 as f64),
        transparent: true,
        opacity: 0.0,
        blending: ngc_geo::Blending::Additive,
        depth_write: false,
        ..Default::default()
    });
    let mut geometry = ngc_geo::primitives::cylinder_geometry(0.0132, 0.0132, 0.44, 10.0);
    geometry.rotate_x(std::f64::consts::PI / 2.0);
    let glow = model.add_mesh(barrel, "glow", geometry, &glow_material);
    model.graph[glow].position = Vector3::new(0.0, 0.0, -0.31);
    draws += 4;
    parts.push(("barrel".into(), barrel));
    parts.push(("glow".into(), glow));
    let (mut kh, mut khf) = (Kit::default(), Kit::default());
    kh.cyl(0.0055, 0.0055, 0.012, pd, [0.0; 3], "z", 10, None, false);
    kh.capsule([0.0; 3], [0.0, 0.048, 0.002], 0.0042, 0.0042, p, if hi { 8 } else { 6 }, None, 2, 1);
    kh.capsule([0.0, 0.048, 0.002], [0.0, 0.062, 0.016], 0.0042, 0.0042, p, if hi { 8 } else { 6 }, None, 2, 1);
    khf.capsule(
        [0.0, 0.062, 0.012],
        [0.0, 0.062, 0.104],
        0.0085,
        0.0085,
        f.clone(),
        if hi { 12 } else { 6 },
        None,
        if hi { 3 } else { 1 },
        if hi { 3 } else { 1 },
    );
    if hi {
        for i in 0..6 {
            khf.cyl(0.0088, 0.0088, 0.002, fd.clone(), [0.0, 0.062, 0.03 + i as f64 * 0.012], "z", 12, None, false);
        }
    }
    draws += kh.source_geometry_draws() + khf.source_geometry_draws();
    let handle = part(model, &kh, "handle", barrel, [0.018, 0.012, -0.2]);
    mesh(model, &khf, handle, "handleGrip", "plastic");
    parts.push(("handle".into(), handle));
    let bp = model.add_group(barrel, "bipod");
    model.graph[bp].position = Vector3::new(0.0, -0.045, -0.48);
    let mut sides = vec![];
    for side in [-1.0, 1.0] {
        let mut kl = Kit::default();
        kl.cyl(0.0055, 0.0055, 0.011, pd, [0.0; 3], "x", 10, None, false);
        kl.capsule(
            [0.0, -0.004, 0.0],
            [0.0, -0.2, 0.0],
            0.0058,
            0.0052,
            p,
            if hi { 8 } else { 6 },
            None,
            1,
            if hi { 3 } else { 1 },
        );
        kl.capsule([0.0, -0.19, 0.0], [0.0, -0.3, 0.0], 0.0042, 0.0042, pd, if hi { 8 } else { 6 }, None, 1, 1);
        if hi {
            kl.cyl(0.0068, 0.0068, 0.012, p, [0.0, -0.197, 0.0], "y", 10, None, false);
        }
        rbox(&mut kl, [0.028, 0.006, 0.02], 0.0025, pd, [0.0, -0.306, 0.0], [0.0; 3], 1);
        draws += kl.source_geometry_draws();
        let leg = part(model, &kl, if side < 0.0 { "legL" } else { "legR" }, bp, [side * 0.012, 0.0, 0.0]);
        sides.push((leg, side));
    }
    parts.push(("bipod".into(), bp));
    let belt = model.add_group(g, "belt");
    model.graph[belt].position = Vector3::new(-0.045, -0.065, 0.0);
    let count = if hi { 12 } else { 5 };
    let mut links = Vec::new();
    for i in 0..count {
        let mut kr = Kit::default();
        belt_round(&mut kr, hi, 0.0, 0.0, 0.0, i % 5 == 4);
        draws += kr.source_geometry_draws();
        let parent = if i == 0 { belt } else { links[i - 1] };
        let link = part(model, &kr, &format!("round{i}"), parent, if i == 0 { [0.0; 3] } else { [0.0, -0.013, 0.004] });
        model.graph[link].set_rotation(Euler::xyz(0.05, 0.0, 0.0));
        links.push(link);
    }
    model.graph[belt].set_rotation(Euler::xyz(0.0, std::f64::consts::PI / 2.0, 0.0));
    parts.push(("belt".into(), belt));
    let mut result = WeaponParts {
        source_geometry_draws: draws,
        group: g,
        parts,
        anchors: json!({"grip":[0,-0.185,0.085],"fore":[0,-0.135,-0.36],"stockTop":[0,-0.045,0.33],"butt":[0,-0.13,0.455],"cover":[0,-0.02,0.15],"charging":[0.06,-0.095,0.04],"barrelLatch":[-0.035,-0.06,-0.055],"handle":[0.018,-0.0,-0.17],"beltEntry":[-0.045,-0.07,0],"muzzle":[0,by,-0.66],"ejection":[0.04,-0.075,0.05],"cheek":[0,-0.04,0.25]}),
        sight: json!({"eyeRelief":0.09,"height":0.075}),
        key: "M60".into(),
        sub: None,
        visible_values: vec![],
        mag_home: None,
        links,
        bipod_sides: sides,
        reticle_done: false,
    };
    result.set_state(model, &json!({}));
    result
}
