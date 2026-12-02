//! The remaining source HEADGEAR and civilian hair.
use super::*;
pub struct Headgear {
    pub sdf: SdfKit,
    pub kit: Option<Kit>,
    pub clip: f64,
    pub skull: f64,
    pub cell: Option<f64>,
    pub paint: Option<sdfmesh::Paint>,
}
pub fn build(kind: &str) -> Headgear {
    let h = at("head", [0.0; 3]);
    let p = |x, y, z| [h[0] + x, h[1] + y, h[2] + z];
    let mut s = SdfKit::new();
    let mut k = Kit::default();
    let (clip, skull, cell);
    match kind {
        "sph4" | "cvc" => {
            let (s, k) = sph4_sdf(kind == "cvc");
            return Headgear { sdf: s, kit: Some(k), clip: 0.04, skull: 0.15, cell: None, paint: None };
        }
        "cranial" => {
            let (s, k) = people::cranial();
            return Headgear { sdf: s, kit: Some(k), clip: 0.1, skull: 0.15, cell: None, paint: None };
        }
        "m1" => {
            return Headgear {
                sdf: helmet_sdf(),
                kit: None,
                clip: 0.119,
                skull: 0.165,
                cell: None,
                paint: Some(gear::helmet_paint()),
            };
        }
        "hgu33" => {
            s.ellip(p(0.0, 0.12, 0.012), [0.11, 0.12, 0.128], None, opt(0.01, material("hgu"), "head".into()));
            for sd in [-1.0, 1.0] {
                s.ellip(
                    p(sd * 0.096, 0.08, 0.016),
                    [0.03, 0.055, 0.05],
                    None,
                    opt(0.03, material("hgu"), "head".into()),
                );
            }
            s.rbox(p(0.0, 0.075, -0.135), [0.125, 0.07, 0.1], 0.03, None, sub(0.02));
            s.rbox(
                p(0.0, 0.2, -0.08),
                [0.1, 0.03, 0.04],
                0.02,
                Some(&[-0.5, 0.0, 0.0]),
                opt(0.015, material("hgu"), "head".into()),
            );
            let mut v = ngc_geo::primitives::sphere_geometry_with(ngc_geo::primitives::SphereParams {
                radius: 0.118,
                width_segments: 28.0,
                height_segments: 10.0,
                phi_start: std::f64::consts::PI + 0.55,
                phi_length: std::f64::consts::PI - 1.1,
                theta_start: std::f64::consts::PI * 0.35,
                theta_length: std::f64::consts::PI * 0.28,
            });
            v.scale(1.0, 1.05, 1.12);
            k.add(v, 0x16171c, [0.0, 0.118, 0.008], [0.0; 3].into(), None, crate::meshkit::PaintMode::World);
            k.ellip(0.036, 0.042, 0.03, 0x3c3f38, [0.0, 0.05, -0.1], [0.15, 0.0, 0.0], 14);
            k.ellip(0.016, 0.02, 0.014, 0x2a2c28, [0.0, 0.032, -0.125], [0.0; 3], 10);
            k.capsule([0.0, 0.02, -0.122], [0.01, -0.08, -0.1], 0.011, 0.011, 0x2c2e2a, 8, None, 3, 1);
            for sd in [-1.0, 1.0] {
                k.rbox(0.008, 0.06, 0.004, 0.0015, 0x2a2a24, [sd * 0.045, 0.075, -0.07], [0.0, sd * 0.6, 0.0], 1, 1);
            }
            clip = 0.035;
            skull = 0.15;
            cell = None;
        }
        "whiteHat" => {
            s.ecyl(
                p(0.0, 0.183, 0.006),
                0.081,
                0.099,
                0.03,
                0.026,
                Some(&[-0.08, 0.0, 0.0]),
                opt(0.008, material("hat"), "head".into()),
            );
            s.band(
                p(0.0, 0.162, 0.007),
                0.092,
                0.11,
                0.022,
                0.0055,
                Some(&[-0.08, 0.0, 0.0]),
                opt(0.006, material("hat"), "head".into()),
                0.004,
            );
            s.torus(
                p(0.0, 0.184, 0.007),
                0.094,
                0.006,
                Some(&[-0.08, 0.0, 0.0]),
                opt(0.004, material("hat"), "head".into()),
                1.0,
                1.17,
            );
            clip = 0.14;
            skull = 0.165;
            cell = Some(0.007);
        }
        "ballcap" => {
            s.ellip(p(0.0, 0.15, 0.012), [0.083, 0.075, 0.1], None, opt(0.01, material("cap"), "head".into()));
            s.rbox(
                p(0.0, 0.142, -0.112),
                [0.072, 0.004, 0.05],
                0.004,
                Some(&[0.18, 0.0, 0.0]),
                opt(0.012, material("cap"), "head".into()),
            );
            clip = 0.13;
            skull = 0.15;
            cell = None;
        }
        "garrison" => {
            s.rbox(
                p(0.006, 0.192, 0.004),
                [0.064, 0.034, 0.122],
                0.028,
                Some(&[0.0, 0.0, -0.1]),
                opt(0.02, material("khakiL"), "head".into()),
            );
            s.rbox(
                p(0.006, 0.226, 0.004),
                [0.008, 0.012, 0.11],
                0.006,
                Some(&[0.0, 0.0, -0.1]),
                opt(0.012, material("khakiL"), "head".into()),
            );
            clip = 0.158;
            skull = 0.172;
            cell = Some(0.008);
        }
        _ => panic!("unknown source headgear {kind}"),
    }
    Headgear { sdf: s, kit: (!k.empty()).then_some(k), clip, skull, cell, paint: None }
}
pub fn hair_sdf(face: usize) -> SdfKit {
    let mut s = SdfKit::new();
    let h = at("head", [0.0; 3]);
    let p = |x, y, z| [h[0] + x, h[1] + y, h[2] + z];
    let mat =
        Mat { col: n(&data()["FACES"][face % 5], "hair").into(), rough: 0.8.into(), fold: 0.3.into(), ..Mat::new(0) };
    let opt_ = |k| opt(k, mat.clone(), "head".into());
    s.ellip(
        p(0.0, 0.131, 0.009),
        [0.0835, 0.1005, 0.1085],
        None,
        disp(opt_(0.01), Rc::new(|x, y, z| 0.0012 * m::sin(x * 300.0 + z * 120.0) * m::sin(y * 260.0)), 0.0012),
    );
    s.ellip(p(0.012, 0.19, -0.05), [0.06, 0.035, 0.05], Some(&[0.0, 0.0, 0.2]), opt_(0.02));
    s.rbox(p(0.0, 0.06, -0.135), [0.1, 0.105, 0.1], 0.03, Some(&[0.12, 0.0, 0.0]), sub(0.025));
    for sd in [-1.0, 1.0] {
        s.ellip(p(sd * 0.088, 0.078, 0.012), [0.03, 0.03, 0.034], None, sub(0.012));
    }
    s.rbox(p(0.0, -0.0, 0.06), [0.1, 0.055, 0.1], 0.02, None, sub(0.02));
    s
}
