//! humanfig.js flak vest, M1, ALICE webbing and sewn clothing details.
use super::*;
use crate::meshkit::PaintMode;
pub fn vest_sdf() -> SdfKit {
    let mut s = SdfKit::new();
    let c = chains();
    let ribs = |k| {
        disp(
            opt(k, material("vest"), c["torso"].clone()),
            Rc::new(|_, y, _| {
                if y > 1.2 && y < 1.47 {
                    0.0035 * (0.5 + 0.5 * m::cos((y - 1.2) * std::f64::consts::PI * 2.0 / 0.048))
                } else {
                    0.0
                }
            }),
            0.0035,
        )
    };
    s.rbox([0.0, 1.255, 0.0], [0.188, 0.205, 0.142], 0.048, None, ribs(0.02));
    s.rbox([0.0, 1.08, -0.004], [0.179, 0.1, 0.137], 0.035, None, opt(0.02, material("vest"), c["torso"].clone()));
    for sd in [-1.0, 1.0] {
        s.capsule([sd * 0.05, 1.47, 0.03], [sd * 0.18, 1.43, 0.015], 0.052, 0.05, ribs(0.05));
    }
    s.torus(
        [0.0, 1.48, 0.022],
        0.085,
        0.022,
        Some(&[-0.25, 0.0, 0.0]),
        opt(0.02, material("vest"), c["torso"].clone()),
        1.0,
        0.95,
    );
    for sd in ["L", "R"] {
        let arm = format!("upperArm{sd}");
        s.capsule(at(&arm, [0.0, 0.06, 0.0]), at(&arm, [0.0, -0.25, 0.0]), 0.072, 0.072, sub(0.02));
    }
    s.capsule([0.0, 1.3, 0.02], [0.0, 1.7, 0.0], 0.068, 0.068, sub(0.015));
    s.rbox([0.02, 1.4, -0.16], [0.03, 0.06, 0.06], 0.01, Some(&[0.3, 0.0, 0.0]), sub(0.01));
    s.rbox([0.018, 1.17, -0.142], [0.004, 0.2, 0.012], 0.003, None, sub(0.003));
    for sd in [-1.0, 1.0] {
        s.rbox(
            [sd * 0.09, 1.065, -0.135],
            [0.052, 0.045, 0.014],
            0.01,
            Some(&[0.0, sd * 0.35, 0.0]),
            opt(0.008, material("vest"), c["torso"].clone()),
        );
    }
    s
}
pub fn helmet_sdf() -> SdfKit {
    let mut s = SdfKit::new();
    let h = at("head", [0.0; 3]);
    let p = |x, y, z| [h[0] + x, h[1] + y, h[2] + z];
    s.ellip(p(0.0, 0.122, 0.008), [0.121, 0.12, 0.14], None, opt(0.01, material("cover"), "head".into()));
    s.band(
        p(0.0, 0.126, 0.008),
        0.125,
        0.144,
        0.0065,
        0.0068,
        None,
        opt(0.008, material("cover"), "head".into()),
        0.004,
    );
    s.band(p(0.0, 0.162, 0.008), 0.115, 0.133, 0.012, 0.0045, None, opt(0.003, material("band"), "head".into()), 0.003);
    s
}
pub fn helmet_paint() -> sdfmesh::Paint {
    let y0 = at("head", [0.0, 0.124, 0.0])[1];
    Rc::new(move |_, y, _, _, ny, _| if ny < -0.55 && y < y0 + 0.006 { Some(0x2f3226) } else { None })
}
pub fn strap(k: &mut Kit, a: [f64; 3], b: [f64; 3], width: f64, depth: f64, color: u32) {
    let a = Vector3::new(a[0], a[1], a[2]);
    let b = Vector3::new(b[0], b[1], b[2]);
    let d = b.sub(a);
    let p = a.add(b).multiply_scalar(0.5);
    let q = Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), d.normalize());
    k.add(
        ngc_geo::primitives::box_geometry(width, d.length(), depth),
        color,
        [p.x, p.y, p.z],
        crate::meshkit::Rotation::Quaternion(q),
        None,
        PaintMode::World,
    );
}
fn collar_leaf(k: &mut Kit, sd: f64, color: u32) {
    let front = [
        [sd * 0.023, 1.479, -0.044],
        [sd * 0.075, 1.458, -0.073],
        [sd * 0.092, 1.411, -0.119],
        [sd * 0.028, 1.429, -0.114],
    ];
    let mut points = front.to_vec();
    points.extend(front.map(|p| [p[0], p[1], p[2] + 0.005]));
    let mut idx = vec![0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6];
    for i in 0..4 {
        let j = (i + 1) % 4;
        idx.extend([i, i + 4, j + 4, i, j + 4, j]);
    }
    if sd < 0.0 {
        for i in (0..idx.len()).step_by(3) {
            idx.swap(i + 1, i + 2);
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute(
        "position",
        ngc_geo::BufferAttribute::from_f64(&points.into_iter().flatten().collect::<Vec<_>>(), 3),
    );
    g.set_index(idx);
    g.compute_vertex_normals();
    k.add(g, color, [0.0; 3], [0.0; 3].into(), None, PaintMode::World);
}
pub fn clothing(b: &mut FigBuilder, outfit: &str, vest: bool, lod: &str) {
    if data()["LODS"][lod]["hq"] != true {
        return;
    }
    let of = &data()["OUTFITS"][outfit];
    let of = if of.is_null() { &data()["OUTFITS"]["utility"] } else { of };
    let cloth = of_mat(of, "top");
    let col = cloth.col.at(0.0, 0.0, 0.0) as u32;
    let mut k = Kit::default();
    if of["collar"] == "fold" {
        for sd in [-1.0, 1.0] {
            collar_leaf(&mut k, sd, col);
        }
    }
    if !vest && !of["chest"].is_null() {
        k.rbox(0.019, 0.36, 0.008, 0.002, col, [0.006, 1.21, -0.119], [0.0; 3], 1, 1);
        for sd in [-1.0, 1.0] {
            k.rbox(0.092, 0.102, 0.012, 0.005, col, [sd * 0.083, 1.315, -0.119], [0.0, sd * 0.08, 0.0], 1, 1);
            k.rbox(0.098, 0.026, 0.016, 0.003, col, [sd * 0.083, 1.355, -0.126], [0.0, sd * 0.08, 0.0], 1, 1);
        }
    }
    b.add_kit(&k, channels(&cloth), &chains()["torso"], None);
    if vest {
        let mut v = Kit::default();
        let col = material("vest").col.at(0.0, 0.0, 0.0) as u32;
        v.rbox(0.028, 0.35, 0.012, 0.003, col, [0.013, 1.22, -0.15], [0.0; 3], 1, 1);
        for sd in [-1.0, 1.0] {
            v.rbox(0.104, 0.028, 0.021, 0.005, col, [sd * 0.09, 1.108, -0.143], [0.0, sd * 0.12, 0.0], 1, 1);
            v.rbox(0.064, 0.06, 0.012, 0.006, col, [sd * 0.072, 1.467, -0.059], [0.15, sd * -0.3, sd * 0.28], 1, 1);
        }
        b.add_kit(&v, channels(&material("vest")), &chains()["torso"], None);
    }
}
pub struct GearPart {
    pub kit: Kit,
    pub channels: Channels,
    pub skin: Skin,
    pub offset: [f64; 3],
}
fn rb(k: &mut Kit, hq: bool, size: [f64; 3], r: f64, c: u32, p: [f64; 3], rot: [f64; 3]) {
    if hq {
        k.rbox(size[0], size[1], size[2], r, c, p, rot, 1, 1);
    } else {
        k.box_(size[0], size[1], size[2], c, p, rot, 1);
    }
}
pub fn gear_kits(o: &Value, hq: bool) -> Vec<GearPart> {
    let mut out = vec![];
    let od = 0x575a3b;
    let web = 0x5a5c3c;
    let black = 0x161718;
    let (mut kp, mut ko) = (Kit::default(), Kit::default());
    rb(&mut kp, hq, [0.056, 0.036, 0.014], 0.004, 0x6a6a5a, [0.0, 0.025, -0.135], [0.0; 3]);
    for sd in [-1.0, 1.0] {
        rb(&mut kp, hq, [0.092, 0.105, 0.062], 0.014, od, [sd * 0.1, -0.005, -0.152], [0.0; 3]);
        rb(&mut kp, hq, [0.096, 0.034, 0.068], 0.012, od, [sd * 0.1, 0.045, -0.156], [-0.12, 0.0, 0.0]);
        kp.cyl(0.0048, 0.0048, 0.004, 0x2a2a20, [sd * 0.1, 0.038, -0.19], "z", 8, None, false);
        kp.cyl(0.047, 0.047, 0.15, od, [sd * 0.165, -0.045, 0.1], "y", if hq { 16 } else { 10 }, None, false);
        kp.sphere(
            0.047,
            od,
            [sd * 0.165, 0.03, 0.1],
            if hq { 16 } else { 10 },
            Some([1.0, 0.35, 1.0]),
            [0.0; 3],
            [0.0, std::f64::consts::TAU],
            [0.0, std::f64::consts::PI / 2.0],
        );
        kp.cyl(0.018, 0.02, 0.022, black, [sd * 0.165, 0.045, 0.1], "y", 10, None, false);
    }
    if o["frags"] != 0 {
        for sd in [-1.0, 1.0] {
            crate::grenademodel::m67_into(&mut ko, [sd * 0.163, -0.02, -0.152], !hq);
        }
    }
    rb(&mut kp, hq, [0.04, 0.27, 0.022], 0.008, 0x3f4430, [-0.192, -0.13, -0.05], [0.0, 0.0, 0.06]);
    rb(&mut kp, hq, [0.028, 0.11, 0.026], 0.008, 0x1c1c1a, [-0.184, 0.05, -0.05], [0.0, 0.0, 0.06]);
    rb(&mut kp, hq, [0.14, 0.21, 0.055], 0.018, od, [0.085, -0.08, 0.16], [0.0; 3]);
    kp.capsule([-0.125, -0.01, 0.15], [-0.03, -0.01, 0.15], 0.036, 0.036, od, 12, None, 3, 1);
    out.push(GearPart {
        kit: kp,
        channels: Channels { fold: 0.5, rough: 0.88, ..Default::default() },
        skin: "pelvis".into(),
        offset: [0.0, 0.98, 0.0],
    });
    out.push(GearPart {
        kit: ko,
        channels: Channels { rough: 0.6, ..Default::default() },
        skin: "pelvis".into(),
        offset: [0.0, 0.98, 0.0],
    });
    let (mut kc, mut kw) = (Kit::default(), Kit::default());
    let vz = if o["vest"] == true { 0.148 } else { 0.128 };
    for sd in [-1.0, 1.0] {
        rb(&mut kw, hq, [0.045, 0.45, 0.008], 0.003, web, [sd * 0.1, -0.04, -vz], [0.04, 0.0, 0.0]);
        rb(&mut kw, hq, [0.045, 0.45, 0.008], 0.003, web, [sd * 0.09, -0.04, vz - 0.004], [-0.04, 0.0, sd * 0.1]);
        strap(&mut kw, [sd * 0.1, 0.14, -vz], [sd * 0.1, 0.19, 0.0], 0.045, 0.005, web);
        strap(&mut kw, [sd * 0.1, 0.19, 0.0], [sd * 0.09, 0.15, vz - 0.004], 0.045, 0.005, web);
    }
    rb(&mut kc, hq, [0.07, 0.085, 0.042], 0.012, od, [-0.1, 0.1, -vz - 0.022], [0.0; 3]);
    if o["pack"] == true {
        rb(&mut kc, hq, [0.32, 0.36, 0.16], 0.05, od, [0.0, 0.05, 0.235], [0.0; 3]);
        rb(&mut kc, hq, [0.3, 0.08, 0.17], 0.03, od, [0.0, 0.25, 0.235], [0.2, 0.0, 0.0]);
        for sd in [-1.0, 1.0] {
            rb(&mut kc, hq, [0.09, 0.14, 0.06], 0.02, od, [sd * 0.11, -0.03, 0.345], [0.0; 3]);
        }
        rb(&mut kc, hq, [0.09, 0.12, 0.055], 0.02, od, [0.0, 0.0, 0.34], [0.0; 3]);
        for sd in [-1.0, 1.0] {
            rb(&mut kc, hq, [0.025, 0.4, 0.012], 0.004, web, [sd * 0.07, 0.07, 0.32], [0.0; 3]);
        }
        kc.capsule([-0.17, -0.17, 0.235], [0.17, -0.17, 0.235], 0.055, 0.055, 0x4f5236, 12, None, 3, 1);
    }
    out.push(GearPart {
        kit: kw,
        channels: Channels { fold: 0.45, rough: 0.9, ..Default::default() },
        skin: chains()["torso"].clone(),
        offset: [0.0, 1.28, 0.0],
    });
    out.push(GearPart {
        kit: kc,
        channels: Channels { fold: 0.45, rough: 0.9, ..Default::default() },
        skin: "chest".into(),
        offset: [0.0, 1.28, 0.0],
    });
    out
}
pub fn helmet_kit(hq: bool) -> Kit {
    let mut k = Kit::default();
    k.capsule(
        [0.113, 0.155, -0.058],
        [0.111, 0.2, -0.062],
        0.0105,
        0.0095,
        0xd8d6c8,
        if hq { 12 } else { 8 },
        None,
        3,
        1,
    );
    k.cyl(0.008, 0.008, 0.008, 0x2a2a2a, [0.111, 0.208, -0.062], "y", 8, None, false);
    for sd in [-1.0, 1.0] {
        strap(&mut k, [sd * 0.106, 0.12, 0.018], [sd * 0.077, 0.006, -0.022], 0.012, 0.003, 0x4a4a32);
        strap(&mut k, [sd * 0.077, 0.006, -0.022], [0.0, -0.026, -0.055], 0.012, 0.003, 0x4a4a32);
    }
    k.rbox(0.018, 0.014, 0.008, 0.002, 0x3a3a30, [0.061, -0.002, -0.034], [0.0, 0.0, 0.3], 1, 1);
    k
}
pub fn watch_kit() -> Kit {
    let mut k = Kit::default();
    let mut g = ngc_geo::primitives::torus_geometry(0.027, 0.0045, 6.0, 20.0, std::f64::consts::TAU);
    g.rotate_x(std::f64::consts::PI / 2.0);
    k.add(g, 0x3e4030, [0.0, -0.238, 0.0], [0.0; 3].into(), Some([1.0, 2.0, 0.78]), PaintMode::World);
    k.cyl(0.016, 0.017, 0.008, 0x151515, [0.0, -0.238, -0.023], "z", 16, None, false);
    k.cyl(0.0135, 0.0135, 0.002, 0xcfcbb8, [0.0, -0.238, -0.0275], "z", 16, None, false);
    k
}
