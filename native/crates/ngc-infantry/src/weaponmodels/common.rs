use super::*;
use crate::meshkit::PaintColor;
pub(super) fn rbox(
    k: &mut Kit,
    size: [f64; 3],
    r: f64,
    c: impl Into<PaintColor>,
    p: [f64; 3],
    rot: [f64; 3],
    seg: usize,
) {
    k.rbox(size[0], size[1], size[2], r, c, p, rot, seg, 1);
}
pub(super) fn lathe(k: &mut Kit, p: &[[f64; 2]], c: impl Into<PaintColor>, pos: [f64; 3], axis: &str, seg: usize) {
    k.lathe(&p.iter().map(|v| Vector2::new(v[0], v[1])).collect::<Vec<_>>(), c, pos, axis, seg);
}
pub(super) fn section(k: &mut Kit, p: &[[f64; 2]], z0: f64, z1: f64, taper: f64, cy: f64, c: impl Into<PaintColor>) {
    k.source_uuid_draws += 4; // authored Shape in sectionBar
    k.add(section_bar(p, z0, z1, taper, cy), c, [0.0; 3], [0.0; 3].into(), None, PaintMode::World);
}
pub(super) fn rivet(k: &mut Kit, sx: f64, x: f64, y: f64, z: f64, c: impl Into<PaintColor>, r: f64, seg: usize) {
    let points = [Vector2::new(r, 0.0), Vector2::new(r * 0.72, r * 0.42), Vector2::new(0.0001, r * 0.55)];
    let mut g = ngc_geo::primitives::lathe_geometry(&points, seg as f64, 0.0, std::f64::consts::TAU);
    meshkit::weld_normals(&mut g);
    k.add(g, c, [sx * x, y, z], [0.0, 0.0, -sx * std::f64::consts::PI / 2.0].into(), None, PaintMode::World);
}
pub(super) fn mesh(model: &mut Model, k: &Kit, parent: ObjId, name: &str, role: &str) {
    let material = kit_material(model, role);
    model.add_mesh(parent, name, k.geometry(), &material);
}
pub(super) fn aperture(model: &mut Model) -> String {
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
    key.into()
}
pub(super) fn paint(model: &mut Model) -> String {
    let key = "weapon.paint";
    if model.material(key).is_none() {
        let mut mat = meshkit::fig_mat("plastic", &json!({"roughness":0.74,"emissive":0x030303}));
        mat.key = key.into();
        mat.name = "RKfig/paint".into();
        model.add_material(mat);
    }
    key.into()
}
pub(super) fn part_mat(model: &mut Model, k: &Kit, name: &str, parent: ObjId, pos: [f64; 3], material: &str) -> ObjId {
    let group = model.add_group(parent, name);
    model.graph[group].position = Vector3::new(pos[0], pos[1], pos[2]);
    if !k.empty() {
        model.add_mesh(group, &format!("{name}Mesh"), k.geometry(), material);
    }
    group
}
pub(super) fn clip_line(poly: &[[f64; 2]], p: [f64; 2], d: [f64; 2]) -> Option<[f64; 2]> {
    let (mut t0, mut t1) = (-1e9, 1e9);
    let n = poly.len();
    let (mut cx, mut cy) = (0.0, 0.0);
    for q in poly {
        cx += q[0] / n as f64;
        cy += q[1] / n as f64;
    }
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let mut nx = -(b[1] - a[1]);
        let mut ny = b[0] - a[0];
        if nx * (cx - a[0]) + ny * (cy - a[1]) < 0.0 {
            nx = -nx;
            ny = -ny;
        }
        let den = nx * d[0] + ny * d[1];
        let num = nx * (p[0] - a[0]) + ny * (p[1] - a[1]);
        if den.abs() < 1e-12 {
            if num < 0.0 {
                return None;
            }
            continue;
        }
        let t = -num / den;
        if den > 0.0 {
            t0 = m::max(t0, t);
        } else {
            t1 = m::min(t1, t);
        }
    }
    (t1 > t0).then_some([t0, t1])
}
pub(super) fn m1911_mag(k: &mut Kit, hi: bool, z_offset: f64) {
    rbox(k, [0.0205, 0.112, 0.031], 0.002, 0x3a3b3c, [0.0, -0.056, -0.006 + z_offset], [0.0; 3], 1);
    rbox(
        k,
        [0.0235, 0.006, 0.036],
        0.0025,
        0x232527,
        [0.0, -0.113, -0.004 + z_offset],
        [0.0; 3],
        if hi { 2 } else { 1 },
    );
    if hi {
        k.cyl(0.0057, 0.0057, 0.02, 0xb08d3c, [0.0, 0.002, -0.012 + z_offset], "z", 10, None, false);
        for sx in [-1.0, 1.0] {
            for i in 0..6 {
                k.cyl(
                    0.0017,
                    0.0017,
                    0.0005,
                    0x161718,
                    [sx * 0.0104, -0.018 - i as f64 * 0.014, -0.005 + z_offset],
                    "x",
                    8,
                    None,
                    false,
                );
            }
        }
    }
}
pub(super) fn belt_round(k: &mut Kit, hi: bool, x: f64, y: f64, z: f64, tracer: bool) {
    let sg = if hi { 10 } else { 6 };
    let link = 0x2c2d2b;
    if hi {
        lathe(
            k,
            &[
                [0.0001, 0.0],
                [0.006, 0.0],
                [0.006, 0.0014],
                [0.0049, 0.0021],
                [0.0058, 0.0036],
                [0.0059, 0.036],
                [0.0046, 0.041],
                [0.0044, 0.051],
            ],
            0xb08d3c,
            [x - 0.026, y, z],
            "x",
            sg,
        );
        lathe(
            k,
            &[[0.0039, 0.0], [0.0039, 0.008], [0.0033, 0.014], [0.0026, 0.0165]],
            0x9a5a33,
            [x + 0.0225, y, z],
            "x",
            sg,
        );
        lathe(
            k,
            &[[0.0026, 0.0], [0.0019, 0.0025], [0.0001, 0.006]],
            if tracer { 0xb02a18 } else { 0x9a5a33 },
            [x + 0.039, y, z],
            "x",
            sg,
        );
        for dx in [-0.012, 0.007] {
            k.cyl(0.0065, 0.0065, 0.007, link, [x + dx, y, z], "x", sg, None, true);
        }
        rbox(k, [0.03, 0.0024, 0.01], 0.001, link, [x - 0.003, y + 0.0066, z], [0.0; 3], 1);
    } else {
        k.cyl(0.006, 0.006, 0.05, 0xb08d3c, [x, y, z], "x", 6, None, false);
        k.cyl(0.002, 0.0042, 0.02, if tracer { 0xb02a18 } else { 0x9a5a33 }, [x + 0.035, y, z], "x", 6, None, false);
        k.box_(0.03, 0.003, 0.012, link, [x - 0.003, y + 0.0065, z], [0.0; 3], 1);
    }
}
