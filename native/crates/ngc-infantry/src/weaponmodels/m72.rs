use super::common::*;
use super::*;
pub(super) fn build(model: &mut Model, g: ObjId, o: &Value) -> WeaponParts {
    let hi = o["detail"] != "low";
    model.graph[g].name = "M72A2".into();
    let by = -0.07;
    let r = 0.039;
    let seg = if hi { 32 } else { 14 };
    let od = meshkit::surface_paint(0x575a3b, "plastic");
    let odd = meshkit::surface_paint(0x44462e, "plastic");
    let odi = meshkit::surface_paint(0x4b4e33, "plastic");
    let blk = meshkit::surface_paint(0x171717, "rubber");
    let paint = paint(model);
    let fabric = kit_material(model, "lambert");
    let mut parts = vec![];
    let mut ko = Kit::default();
    lathe(&mut ko, &[[r, 0.0], [r, 0.655]], od.clone(), [0.0, 0.0, -0.3875], "z", seg);
    lathe(&mut ko, &[[r - 0.003, 0.655], [r - 0.003, 0.004]], 0x1d1e19, [0.0, 0.0, -0.3875], "z", seg);
    lathe(
        &mut ko,
        &[
            [r - 0.003, 0.004],
            [r - 0.002, 0.0],
            [r + 0.0015, 0.0],
            [r + 0.0026, 0.004],
            [r + 0.0026, 0.018],
            [r, 0.022],
        ],
        od.clone(),
        [0.0, 0.0, -0.3875],
        "z",
        seg,
    );
    lathe(
        &mut ko,
        &[[r, 0.0], [r + 0.0012, 0.001], [r + 0.0012, 0.029], [r, 0.03]],
        0xc9a227,
        [0.0, 0.0, -0.345],
        "z",
        seg,
    );
    lathe(
        &mut ko,
        &[[r, 0.0], [r + 0.0026, 0.003], [r + 0.0026, 0.0325], [r - 0.003, 0.0325]],
        od.clone(),
        [0.0, 0.0, 0.235],
        "z",
        seg,
    );
    lathe(
        &mut ko,
        &[[0.0001, 0.0], [0.005, 0.003], [0.012, 0.012], [0.022, 0.03], [0.031, 0.06]],
        0x4f5434,
        [0.0, 0.0, -0.372],
        "z",
        if hi { 16 } else { 8 },
    );
    ko.cyl(r - 0.0031, r - 0.0031, 0.002, 0x0a0a0a, [0.0, 0.0, -0.31], "z", seg, None, false);
    rbox(
        &mut ko,
        [0.034, 0.007, 0.03],
        0.0025,
        odd.clone(),
        [0.0, r + 0.0015, -0.34],
        [0.0; 3],
        if hi { 2 } else { 1 },
    );
    rbox(&mut ko, [0.022, 0.012, 0.13], 0.004, odd.clone(), [0.0, r + 0.002, -0.065], [0.0; 3], if hi { 2 } else { 1 });
    rbox(&mut ko, [0.026, 0.01, 0.034], 0.003, odd.clone(), [0.0, r + 0.002, 0.018], [0.0; 3], if hi { 2 } else { 1 });
    if hi {
        for z in [-0.12, -0.01] {
            for sx in [-1.0, 1.0] {
                rivet(&mut ko, sx, 0.0112, r + 0.002, z, odi.clone(), 0.0022, 8);
            }
        }
        rbox(&mut ko, [0.008, 0.004, 0.008], 0.0015, odd.clone(), [-0.013, r + 0.0, -0.03], [0.0; 3], 1);
    }
    let n = if hi { 8 } else { 1 };
    let z0 = -0.375;
    let z1 = 0.255;
    let web = meshkit::surface_paint(0x5a5c3c, "webbing");
    let sag = |t: f64| -0.004 - if n > 1 { 0.012 * (1.0 - (2.0 * t - 1.0).powi(2)) } else { 0.006 };
    for i in 0..n {
        let za = z0 + (z1 - z0) * i as f64 / n as f64;
        let zb = z0 + (z1 - z0) * (i + 1) as f64 / n as f64;
        let ya = sag(i as f64 / n as f64);
        let yb = sag((i + 1) as f64 / n as f64);
        let length = m::hypot(&[zb - za, yb - ya]);
        rbox(
            &mut ko,
            [0.003, 0.018, length + 0.001],
            0.001,
            web.clone(),
            [r + 0.0035, (ya + yb) / 2.0, (za + zb) / 2.0],
            [-m::atan2(yb - ya, zb - za), 0.0, 0.0],
            1,
        );
    }
    if hi {
        for z in [z0, z1] {
            rbox(&mut ko, [0.006, 0.02, 0.008], 0.002, 0x2a2b26, [r + 0.002, -0.004, z], [0.0; 3], 1);
        }
    }
    let tube = model.add_group(g, "outer");
    model.graph[tube].position = Vector3::new(0.0, by, 0.0);
    model.add_mesh(tube, "outerMesh", ko.geometry(), &paint);
    let mut draws = ko.source_geometry_draws();
    let mut ki = Kit::default();
    lathe(&mut ki, &[[r - 0.004, 0.0], [r - 0.004, 0.233]], odi.clone(), [0.0, 0.0, -0.125], "z", seg);
    lathe(
        &mut ki,
        &[[r - 0.004, 0.0], [r - 0.0015, 0.003], [r - 0.0015, 0.019], [r - 0.004, 0.022], [r - 0.007, 0.022]],
        blk.clone(),
        [0.0, 0.0, 0.108],
        "z",
        seg,
    );
    lathe(&mut ki, &[[r - 0.007, 0.255], [r - 0.007, 0.0]], 0x1d1e19, [0.0, 0.0, -0.125], "z", seg);
    ki.cyl(r - 0.0071, r - 0.0071, 0.002, 0x0a0a0a, [0.0, 0.0, -0.04], "z", seg, None, false);
    if hi {
        lathe(&mut ki, &[[0.0001, 0.0], [0.012, 0.0], [0.016, 0.03]], 0x2a2a28, [0.0, 0.0, -0.04], "z", 12);
    }
    draws += ki.source_geometry_draws();
    let inner = part_mat(model, &ki, "inner", tube, [0.0, 0.0, 0.14], &paint);
    parts.push(("inner".into(), inner));
    let mut kc = Kit::default();
    if hi {
        lathe(
            &mut kc,
            &[[0.0001, 0.0], [r + 0.001, 0.0], [r + 0.0035, 0.003], [r + 0.0035, 0.012], [r - 0.002, 0.012]],
            blk.clone(),
            [0.0, 0.0, -0.006],
            "z",
            seg,
        );
        rbox(&mut kc, [0.012, 0.006, 0.01], 0.002, blk.clone(), [0.0, r + 0.004, -0.001], [0.0; 3], 1);
    } else {
        kc.cyl(r + 0.002, r + 0.002, 0.012, blk.clone(), [0.0; 3], "z", seg, None, false);
    }
    draws += kc.source_geometry_draws();
    parts.push(("frontCap".into(), part_mat(model, &kc, "frontCap", tube, [0.0, 0.0, -0.39], &fabric)));
    let mut kc = Kit::default();
    if hi {
        lathe(
            &mut kc,
            &[[r, 0.0], [r + 0.0025, 0.0], [r + 0.0025, 0.009], [r, 0.012], [0.0001, 0.012]],
            blk.clone(),
            [0.0, 0.0, -0.006],
            "z",
            seg,
        );
    } else {
        kc.cyl(r + 0.002, r + 0.002, 0.012, blk.clone(), [0.0; 3], "z", seg, None, false);
    }
    draws += kc.source_geometry_draws();
    parts.push(("rearCap".into(), part_mat(model, &kc, "rearCap", inner, [0.0, 0.0, 0.131], &fabric)));
    let mut kt = Kit::default();
    kt.ellip(0.0095, 0.0055, 0.019, 0x141414, [0.0, -0.001, 0.0], [0.0; 3], if hi { 12 } else { 8 });
    if hi {
        for i in 0..3 {
            kt.box_(
                0.016,
                0.0008,
                0.0012,
                0x0a0a0a,
                [0.0, 0.0042 - (i as f64 - 1.0).abs() * 0.0004, -0.007 + i as f64 * 0.007],
                [0.0; 3],
                1,
            );
        }
    }
    draws += kt.source_geometry_draws();
    parts.push(("triggerBar".into(), part_mat(model, &kt, "triggerBar", tube, [0.0, r + 0.012, -0.08], &fabric)));
    let mut ka = Kit::default();
    rbox(&mut ka, [0.008, 0.008, 0.022], 0.0025, blk.clone(), [0.0; 3], [0.0; 3], 1);
    rbox(&mut ka, [0.004, 0.012, 0.008], 0.0015, blk, [0.004, 0.004, -0.006], [0.0; 3], 1);
    draws += ka.source_geometry_draws();
    parts.push(("armHandle".into(), part(model, &ka, "armHandle", tube, [0.012, r + 0.01, -0.03])));
    let rs = model.add_group(tube, "rearSight");
    model.graph[rs].position = Vector3::new(0.0, r + 0.004, 0.0);
    let hy = -by - r - 0.004;
    let mut outline = vec![[-0.006, 0.0], [0.006, 0.0], [0.006, hy]];
    for i in 0..7 {
        let a = (i + 1) as f64 / 8.0 * std::f64::consts::PI;
        outline.push([m::cos(a) * 0.006, hy + m::sin(a) * 0.006]);
    }
    outline.push([-0.006, hy]);
    let ap = aperture(model);
    model.add_mesh(rs, "", plate(&outline, &[[0.0, hy, 0.0026]], 0.0015), &ap);
    draws += 8;
    let mut kl = Kit::default();
    rbox(&mut kl, [0.0125, hy - 0.007, 0.0022], 0.001, odd.clone(), [0.0, (hy - 0.007) / 2.0, -0.0004], [0.0; 3], 1);
    kl.cyl(0.0024, 0.0024, 0.016, meshkit::surface_paint(0x171717, "rubber"), [0.0, 0.0005, 0.0], "x", 8, None, false);
    draws += kl.source_geometry_draws();
    model.add_mesh(rs, "leafPlate", kl.geometry(), &paint);
    parts.push(("rearSight".into(), rs));
    let fs = model.add_group(tube, "frontSight");
    model.graph[fs].position = Vector3::new(0.0, r + 0.002, -0.34);
    let mut kf = Kit::default();
    let h = 0.07 - r - 0.002;
    for sx in [-1.0, 1.0] {
        rbox(
            &mut kf,
            [0.0042, h + 0.034, 0.0032],
            0.0012,
            odd.clone(),
            [sx * 0.022, (h + 0.03) / 2.0, 0.0],
            [0.0; 3],
            1,
        );
    }
    rbox(&mut kf, [0.0482, 0.0042, 0.0032], 0.0012, odd.clone(), [0.0, h + 0.03, 0.0], [0.0; 3], 1);
    rbox(&mut kf, [0.0482, 0.0045, 0.004], 0.0012, odd, [0.0, 0.003, 0.0], [0.0; 3], 1);
    kf.cyl(0.0026, 0.0026, 0.05, meshkit::surface_paint(0x171717, "rubber"), [0.0, 0.0, 0.001], "x", 8, None, false);
    draws += kf.source_geometry_draws();
    model.add_mesh(fs, "frame", kf.geometry(), &paint);
    let ret = model.add_group(fs, "reticle");
    model.graph[ret].position = Vector3::new(0.0, h, 0.0);
    parts.push(("reticle".into(), ret));
    parts.push(("frontSight".into(), fs));
    let mut parts = WeaponParts {
        source_geometry_draws: draws,
        group: g,
        parts,
        anchors: json!({"grip":[0.028,by,-0.19],"fore":[-0.028,by-0.01,-0.32],"shoulder":[0,by,0.15],"butt":[0,by,0.27],"rearCap":[0,by,0.27],"muzzle":[0,by,-0.39],"cheek":[0,-0.02,0.08]}),
        sight: json!({"eyeRelief":0.06,"height":0.07}),
        key: "M72A2".into(),
        sub: None,
        visible_values: vec![],
        links: vec![],
        bipod_sides: vec![],
        reticle_done: false,
        mag_home: None,
    };
    parts.set_state(model, &json!({}));
    parts
}
