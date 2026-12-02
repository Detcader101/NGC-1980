use super::*;
use crate::meshkit::PaintColor;
fn prism(k: &mut Kit, p: &[[f64; 2]], d: f64, c: impl Into<PaintColor>, bevel: f64) {
    k.prism(p, d, c, [0.0; 3], "zy", [0.0; 3], bevel);
}
fn rbox(k: &mut Kit, size: [f64; 3], r: f64, c: impl Into<PaintColor>, p: [f64; 3], rot: [f64; 3], seg: usize) {
    k.rbox(size[0], size[1], size[2], r, c, p, rot, seg, 1);
}
fn lathe(k: &mut Kit, p: &[[f64; 2]], c: u32, pos: [f64; 3], seg: usize) {
    k.lathe(&p.iter().map(|v| Vector2::new(v[0], v[1])).collect::<Vec<_>>(), c, pos, "z", seg);
}
fn body(model: &mut Model, g: ObjId, hi: bool, gl: bool) -> u64 {
    let (mut k, mut kf) = (Kit::default(), Kit::default());
    let (p, pd, pe, hole) = (0x3c3f43u32, 0x26282b, 0x33363a, 0x070708);
    let f = meshkit::surface_paint(0x232426, "plastic");
    let fd = meshkit::surface_paint(0x151617, "plastic");
    let seg = if hi { 16 } else { 8 };
    let bv = if hi { 0.0022 } else { 0.0 };
    let by = -0.066;
    prism(
        &mut k,
        &[[0.095, -0.036], [0.095, -0.09], [-0.13, -0.09], [-0.165, -0.084], [-0.165, -0.04], [-0.12, -0.036]],
        0.032,
        p,
        bv,
    );
    prism(
        &mut k,
        &[
            [0.05, -0.036],
            [0.05, -0.013],
            [0.02, -0.011],
            [-0.17, -0.011],
            [-0.17, -0.036],
            [-0.13, -0.036],
            [-0.13, -0.022],
            [0.02, -0.022],
            [0.02, -0.036],
        ],
        0.016,
        p,
        if hi { 0.0018 } else { 0.0 },
    );
    if hi {
        prism(&mut k, &[[0.044, -0.022], [0.044, -0.013], [-0.13, -0.013], [-0.13, -0.022]], 0.0185, pd, 0.001);
    }
    rbox(&mut k, [0.03, 0.022, 0.04], 0.003, p, [0.0, -0.024, 0.022], [0.0; 3], if hi { 2 } else { 1 });
    for sx in [-1.0, 1.0] {
        k.prism(
            &[[0.022, -0.014], [0.022, 0.0], [0.012, 0.004], [-0.006, 0.004], [-0.012, -0.002], [-0.012, -0.014]],
            0.0035,
            p,
            [sx * 0.0125, 0.0, 0.0],
            "zy",
            [0.0; 3],
            if hi { 0.0008 } else { 0.0 },
        );
    }
    if hi {
        k.cyl(0.0055, 0.0055, 0.006, pd, [0.018, -0.027, 0.03], "x", 14, None, false);
        for i in 0..10 {
            let a = i as f64 / 10.0 * std::f64::consts::PI * 2.0;
            k.box_(
                0.0062,
                0.0012,
                0.0012,
                pe,
                [0.018, -0.027 + m::sin(a) * 0.0056, 0.03 + m::cos(a) * 0.0056],
                [a, 0.0, 0.0],
                1,
            );
        }
    }
    prism(
        &mut k,
        &[[0.0945, -0.09], [0.0945, -0.126], [0.03, -0.126], [-0.02, -0.124], [-0.11, -0.124], [-0.11, -0.09]],
        0.03,
        pe,
        bv,
    );
    prism(
        &mut k,
        &[[-0.022, -0.092], [-0.11, -0.092], [-0.114, -0.158], [-0.019, -0.158]],
        0.035,
        pe,
        if hi { 0.0026 } else { 0.0 },
    );
    if hi {
        for z in [0.082, -0.1] {
            for sx in [-1.0, 1.0] {
                k.cyl(0.0034, 0.0034, 0.002, pd, [sx * 0.0155, -0.095, z], "x", 10, None, false);
            }
        }
        k.capsule([0.0, -0.152, 0.04], [0.0, -0.153, -0.016], 0.0036, 0.0036, pd, 8, None, 3, 1);
        k.capsule([0.0, -0.153, -0.016], [0.0, -0.13, -0.022], 0.0036, 0.0036, pd, 8, None, 3, 1);
    } else {
        prism(
            &mut k,
            &[
                [0.04, -0.125],
                [0.012, -0.125],
                [-0.02, -0.126],
                [-0.022, -0.152],
                [0.04, -0.152],
                [0.04, -0.145],
                [-0.012, -0.146],
                [-0.012, -0.132],
                [0.04, -0.131],
            ],
            0.012,
            pd,
            0.0,
        );
    }
    prism(
        &mut kf,
        &[[0.012, -0.124], [0.045, -0.124], [0.083, -0.214], [0.072, -0.226], [0.046, -0.222], [0.02, -0.132]],
        0.028,
        f.clone(),
        if hi { 0.005 } else { 0.0 },
    );
    if hi {
        for i in 0..6 {
            kf.box_(
                0.0285,
                0.0016,
                0.0016,
                fd.clone(),
                [0.0, -0.15 - i as f64 * 0.012, 0.044 + i as f64 * 0.006],
                [0.42, 0.0, 0.0],
                1,
            );
        }
    }
    prism(
        &mut kf,
        &[
            [0.095, -0.044],
            [0.335, -0.041],
            [0.345, -0.043],
            [0.345, -0.172],
            [0.335, -0.174],
            [0.12, -0.124],
            [0.095, -0.12],
        ],
        0.04,
        f.clone(),
        if hi { 0.008 } else { 0.0 },
    );
    rbox(
        &mut kf,
        [0.044, 0.135, 0.014],
        if hi { 0.005 } else { 0.002 },
        fd.clone(),
        [0.0, -0.107, 0.35],
        [0.0; 3],
        if hi { 2 } else { 1 },
    );
    if hi {
        rbox(&mut kf, [0.03, 0.04, 0.004], 0.0015, f.clone(), [0.0, -0.08, 0.358], [0.0; 3], 2);
        k.capsule([-0.024, -0.168, 0.322], [0.024, -0.168, 0.322], 0.0035, 0.0035, p, 8, None, 3, 1);
        k.box_(0.01, 0.012, 0.012, p, [0.0, -0.162, 0.322], [0.0; 3], 1);
    }
    lathe(
        &mut k,
        &[[0.001, 0.0], [0.031, 0.0], [0.031, 0.004], [0.026, 0.006], [0.026, 0.012], [0.001, 0.012]],
        p,
        [0.0, by, -0.178],
        seg,
    );
    k.cyl(0.0075, 0.0075, 0.43, p, [0.0, by, -0.38], "z", if hi { 12 } else { 8 }, None, false);
    if !gl {
        let tri = meshkit::round_poly(
            &[[-0.03, 0.021, 0.009], [0.03, 0.021, 0.009], [0.0, -0.035, 0.012]],
            if hi { 4 } else { 2 },
        );
        kf.source_uuid_draws += 4; // sectionBar Shape.uuid
        kf.add(
            section_bar(&tri, -0.172, -0.412, 0.86, by - 0.002),
            f.clone(),
            [0.0; 3],
            [0.0; 3].into(),
            None,
            PaintMode::World,
        );
        if hi {
            kf.box_(0.0016, 0.004, 0.236, fd.clone(), [0.0, by + 0.019, -0.292], [0.0; 3], 1);
            for sx in [-1.0, 1.0] {
                for i in 0..6 {
                    let z = -0.2 - i as f64 * 0.034;
                    let t = (z + 0.172) / -0.24;
                    let sc = 1.0 - 0.14 * t;
                    rbox(
                        &mut kf,
                        [0.004, 0.009, 0.02],
                        0.002,
                        hole,
                        [sx * 0.0215 * sc, by - 0.002 + 0.008 * sc, z],
                        [0.0, 0.0, sx * -0.95],
                        1,
                    );
                }
            }
        }
        lathe(
            &mut k,
            &[[0.001, 0.0], [0.012, 0.0], [0.024, 0.004], [0.024, 0.008], [0.0225, 0.012], [0.001, 0.012]],
            p,
            [0.0, by - 0.002, -0.424],
            seg,
        );
    }
    rbox(&mut k, [0.022, 0.024, 0.04], 0.003, p, [0.0, by + 0.004, -0.49], [0.0; 3], if hi { 2 } else { 1 });
    prism(
        &mut k,
        &[[-0.474, by + 0.012], [-0.503, by + 0.012], [-0.507, -0.016], [-0.478, -0.016]],
        0.009,
        p,
        if hi { 0.0012 } else { 0.0 },
    );
    for sd in [-1.0, 1.0] {
        rbox(&mut k, [0.003, 0.016, 0.012], 0.001, p, [sd * 0.0075, -0.008, -0.5], [0.0; 3], 1);
    }
    k.box_(0.0018, 0.013, 0.0024, pd, [0.0, -0.0065, -0.5], [0.0; 3], 1);
    rbox(&mut k, [0.012, 0.016, 0.025], 0.002, p, [0.0, by - 0.02, -0.49], [0.0; 3], 1);
    if hi {
        k.capsule([-0.012, by - 0.022, -0.478], [0.012, by - 0.022, -0.478], 0.0028, 0.0028, p, 8, None, 3, 1);
    }
    lathe(
        &mut k,
        &[
            [0.001, 0.0],
            [0.0108, 0.0],
            [0.0108, 0.006],
            [0.0098, 0.008],
            [0.0098, 0.049],
            [0.0108, 0.051],
            [0.0108, 0.055],
            [0.006, 0.055],
            [0.006, 0.0],
        ],
        p,
        [0.0, by, -0.6395],
        seg,
    );
    if hi {
        for i in 0..6 {
            let a = i as f64 / 6.0 * std::f64::consts::PI * 2.0 + std::f64::consts::PI / 6.0;
            k.box_(
                0.0032,
                0.0036,
                0.034,
                hole,
                [m::cos(a) * 0.0097, by + m::sin(a) * 0.0097, -0.613],
                [0.0, 0.0, a],
                1,
            );
        }
    }
    if hi {
        k.box_(0.0018, 0.024, 0.056, 0x0a0a0a, [0.0164, -0.062, -0.048], [0.0; 3], 1);
        lathe(
            &mut k,
            &[[0.0105, 0.0], [0.0108, 0.006], [0.0098, 0.022], [0.0075, 0.03], [0.001, 0.031]],
            p,
            [0.022, -0.05, 0.05],
            14,
        );
        rbox(&mut k, [0.004, 0.012, 0.012], 0.0015, pd, [0.0162, -0.103, -0.03], [0.0; 3], 2);
        rbox(&mut k, [0.005, 0.02, 0.025], 0.002, p, [-0.0168, -0.098, -0.012], [0.0; 3], 1);
        k.cyl(0.0042, 0.0042, 0.003, pd, [-0.016, -0.106, 0.036], "x", 10, None, false);
    }
    let steel = kit_material(model, "steel");
    model.add_mesh(g, "body", k.geometry(), &steel);
    let plastic = kit_material(model, "plastic");
    model.add_mesh(g, "furniture", kf.geometry(), &plastic);
    k.source_geometry_draws() + kf.source_geometry_draws()
}
pub(super) fn magazine(k: &mut Kit, hi: bool) {
    rbox(k, [0.022, 0.15, 0.062], 0.003, 0x4a4d51, [0.0, -0.075, 0.0], [0.0; 3], if hi { 2 } else { 1 });
    rbox(k, [0.0262, 0.012, 0.066], 0.0035, 0x2a2c2f, [0.0, -0.152, 0.0], [0.0; 3], if hi { 2 } else { 1 });
    if hi {
        for sx in [-1.0, 1.0] {
            for z in [-0.016, 0.014] {
                rbox(k, [0.0028, 0.112, 0.008], 0.0013, 0x41444a, [sx * 0.0108, -0.082, z], [0.0; 3], 1);
            }
        }
        k.cyl(0.0028, 0.0028, 0.03, 0xb08d3c, [0.003, 0.004, -0.008], "z", 8, None, false);
        k.cyl(0.0012, 0.0028, 0.008, 0x9a5a33, [0.003, 0.004, -0.027], "z", 8, None, false);
        k.cyl(0.0028, 0.0028, 0.03, 0xb08d3c, [-0.003, 0.0, -0.006], "z", 8, None, false);
        for sx in [-1.0, 1.0] {
            k.box_(0.0008, 0.0015, 0.056, 0x5a5c60, [sx * 0.0108, -0.146, 0.0], [0.0; 3], 1);
        }
    }
}
pub fn build(model: &mut Model, g: ObjId, o: &Value) -> WeaponParts {
    let gl = o["m203"] == true;
    let hi = o["detail"] != "low";
    model.graph[g].name = if gl { "M16A1_M203" } else { "M16A1" }.into();
    let mut source_geometry_draws = body(model, g, hi, gl) + 8; // aperture plate Shape + ExtrudeGeometry
    let mut parts = vec![];
    let p = 0x45484cu32;
    let pd = 0x2c2e31;
    let a = model.add_group(g, "aperture");
    model.graph[a].position = Vector3::new(0.0, -0.006, 0.0);
    let outline = (0..16)
        .map(|i| {
            let a = i as f64 / 16.0 * std::f64::consts::PI * 2.0;
            [m::cos(a) * 0.0068, 0.006 + m::sin(a) * 0.0068]
        })
        .collect::<Vec<_>>();
    let ap = plate(&outline, &[[0.0, 0.006, 0.0032]], 0.0015);
    let key = "M16.aperture";
    if model.material(key).is_none() {
        model.add_material(Material {
            key: key.into(),
            kind: MaterialKind::Basic,
            color: Color::from_hex(0x0b0b0c as f64),
            transparent: true,
            opacity: 0.62,
            depth_write: false,
            ..Default::default()
        });
    }
    model.add_mesh(a, "peep", ap, key);
    parts.push(("aperture".into(), a));
    let mut kc = Kit::default();
    rbox(&mut kc, [0.012, 0.008, 0.06], 0.002, p, [0.0; 3], [0.0; 3], 1);
    rbox(&mut kc, [0.044, 0.009, 0.013], 0.0035, p, [0.0, 0.0, 0.032], [0.0; 3], if hi { 2 } else { 1 });
    if hi {
        rbox(&mut kc, [0.007, 0.009, 0.013], 0.002, pd, [-0.026, 0.0, 0.032], [0.0; 3], 1);
    }
    parts.push(("charging".into(), {
        source_geometry_draws += kc.source_geometry_draws();
        part(model, &kc, "charging", g, [0.0, -0.041, 0.09])
    }));
    let mut kb = Kit::default();
    kb.box_(0.004, 0.02, 0.05, 0x3a3b3d, [0.0; 3], [0.0; 3], 1);
    if hi {
        kb.box_(0.003, 0.006, 0.02, 0x8c8c86, [0.001, 0.004, -0.01], [0.0; 3], 1);
    }
    parts.push(("bolt".into(), {
        source_geometry_draws += kb.source_geometry_draws();
        part(model, &kb, "bolt", g, [0.0145, -0.062, -0.048])
    }));
    let mut kd = Kit::default();
    kd.box_(0.002, 0.026, 0.058, p, [0.0, -0.013, 0.0], [0.0; 3], 1);
    parts.push(("dustCover".into(), {
        source_geometry_draws += kd.source_geometry_draws();
        part(model, &kd, "dustCover", g, [0.0175, -0.049, -0.048])
    }));
    let mut kf = Kit::default();
    kf.cyl(0.006, 0.006, 0.014, pd, [0.0; 3], "z", 8, None, false);
    kf.cyl(0.0095, 0.0095, 0.004, p, [0.0, 0.0, 0.008], "z", 10, None, false);
    source_geometry_draws += kf.source_geometry_draws();
    let fa = part(model, &kf, "fa", g, [0.03, -0.05, 0.086]);
    model.graph[fa].set_rotation(Euler::xyz(0.0, 0.35, 0.0));
    parts.push(("fa".into(), fa));
    let mut ks = Kit::default();
    ks.box_(0.003, 0.004, 0.022, pd, [0.0, 0.0, -0.008], [0.0; 3], 1);
    parts.push(("selector".into(), {
        source_geometry_draws += ks.source_geometry_draws();
        part(model, &ks, "selector", g, [-0.017, -0.106, 0.036])
    }));
    let mut kt = Kit::default();
    prism(&mut kt, &[[0.0, 0.0], [0.004, -0.004], [0.006, -0.018], [0.002, -0.02], [-0.002, -0.006]], 0.006, pd, 0.0);
    parts.push(("trigger".into(), {
        source_geometry_draws += kt.source_geometry_draws();
        part(model, &kt, "trigger", g, [0.0, -0.124, 0.005])
    }));
    let mut kb = Kit::default();
    kb.box_(0.003, 0.016, 0.01, p, [0.0; 3], [0.0; 3], 1);
    parts.push(("boltCatch".into(), {
        source_geometry_draws += kb.source_geometry_draws();
        part(model, &kb, "boltCatch", g, [-0.019, -0.097, -0.012])
    }));
    let mut km = Kit::default();
    magazine(&mut km, hi);
    parts.push(("mag".into(), {
        source_geometry_draws += km.source_geometry_draws();
        part(model, &km, "mag", g, [0.0, -0.1, -0.066])
    }));
    let mut anchors = json!({"grip":[0,-0.168,0.05],"fore":[0,-0.07,-0.31],"butt":[0,-0.105,0.35],"charging":[0,-0.04,0.13],"magwell":[0,-0.158,-0.066],"magBottom":[0,-0.255,-0.07],"boltCatch":[-0.021,-0.097,-0.012],"fa":[0.036,-0.05,0.1],"ejection":[0.02,-0.062,-0.048],"muzzle":[0,-0.066,-0.64],"selector":[-0.02,-0.106,0.036],"frontSight":[0,0,-0.5],"cheek":[0,-0.03,0.2]});
    let mut sight = json!({"eyeRelief":0.075,"height":0.066});
    if gl {
        source_geometry_draws += super::m203::add(model, g, &mut parts, &mut anchors, &mut sight, hi);
    }
    let mut wm = WeaponParts {
        source_geometry_draws,
        group: g,
        parts,
        anchors,
        sight,
        key: "M16A1".into(),
        sub: gl.then(|| "M203".into()),
        visible_values: vec![],
        links: vec![],
        bipod_sides: vec![],
        reticle_done: false,
        mag_home: Some(Vector3::new(0.0, -0.1, -0.066)),
    };
    wm.set_state(model, &json!({}));
    wm
}
