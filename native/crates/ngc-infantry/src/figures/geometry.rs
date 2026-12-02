use super::*;
use crate::figgeo::FIG_BONES;
use ngc_geo::primitives::{box_geometry, cylinder_geometry};
fn paint(draws: &mut u64, parts: Vec<(BufferGeometry, u32)>) -> BufferGeometry {
    let (mut p, mut n, mut c) = (vec![], vec![], vec![]);
    *draws += 4; // merged BufferGeometry
    for (g, hex) in parts {
        *draws += 4 + if g.index.is_some() { 4 } else { 0 }; // input primitive + toNonIndexed
        let mut g = if g.index.is_some() { g.to_non_indexed() } else { g };
        g.compute_vertex_normals();
        let col = Color::from_hex(hex as f64);
        p.extend(g.position().array.to_f64());
        n.extend(g.attribute("normal").unwrap().array.to_f64());
        for _ in 0..g.position().count() {
            c.extend([col.r, col.g, col.b]);
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(&p, 3));
    g.set_attribute("normal", BufferAttribute::from_f64(&n, 3));
    g.set_attribute("color", BufferAttribute::from_f64(&c, 3));
    g
}
fn bx(w: f64, h: f64, d: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    let mut g = box_geometry(w, h, d);
    g.translate(x, y, z);
    g
}
fn sub(draws: &mut u64, posed: &BufferGeometry, list: &[usize], delta: [f64; 3], tone: Color) -> BufferGeometry {
    *draws += 4; // sub BufferGeometry
    let (mut map, mut p, mut n, mut c, mut f, mut r, mut indices) =
        (std::collections::HashMap::new(), vec![], vec![], vec![], vec![], vec![], vec![]);
    let pos = posed.position();
    let nor = posed.attribute("normal").unwrap();
    let col = posed.attribute("color").unwrap();
    let fg = posed.attribute("aFig").unwrap();
    let rm = posed.attribute("aRM").unwrap();
    for v in list {
        let id = if let Some(id) = map.get(v) {
            *id
        } else {
            let id = p.len() / 3;
            map.insert(*v, id);
            p.extend([pos.get_x(*v) + delta[0], pos.get_y(*v) + delta[1], pos.get_z(*v) + delta[2]]);
            n.extend([nor.get_x(*v), nor.get_y(*v), nor.get_z(*v)]);
            let k = fg.get_z(*v);
            c.extend([
                col.get_x(*v) * (1.0 + k * (tone.r - 1.0)),
                col.get_y(*v) * (1.0 + k * (tone.g - 1.0)),
                col.get_z(*v) * (1.0 + k * (tone.b - 1.0)),
            ]);
            f.extend([fg.get_x(*v), fg.get_y(*v), 0.0, fg.get_w(*v)]);
            r.extend([rm.get_x(*v), rm.get_y(*v)]);
            id
        };
        indices.push(id);
    }
    let mut g = BufferGeometry::new();
    for (name, a, size) in [("position", p, 3), ("normal", n, 3), ("color", c, 3), ("aFig", f, 4), ("aRM", r, 2)] {
        g.set_attribute(name, BufferAttribute::from_f64(&a, size));
    }
    g.set_index(indices.into_iter().map(|v| v as u32).collect());
    g.compute_bounding_sphere();
    g
}
pub fn marine(figures: &mut HumanFigures) -> FigureGeometry {
    let mut draws = 4; // bakedPerson -> bakePose -> geo.clone
    let g0=figures.marine_geometry(&json!({"lod":"far","face":0,"sleeves":"rolled","vest":true,"helmet":true,"pack":true,"frags":0,"hands":"grip"}));
    let si = g0.attribute("skinIndex").unwrap();
    let sw = g0.attribute("skinWeight").unwrap();
    let mut main = vec![0usize; si.count()];
    for (i, b) in main.iter_mut().enumerate() {
        let mut w = -1.0;
        for k in 0..4 {
            if sw.get_component(i, k) > w {
                w = sw.get_component(i, k);
                *b = si.get_component(i, k) as usize;
            }
        }
    }
    let mut rot = vec![];
    for (sd, el, hd) in
        [("L", [-0.22, -0.28, -0.12], [-0.06, -0.24, -0.45]), ("R", [0.24, -0.28, -0.05], [0.08, -0.22, -0.2])]
    {
        let sh = Vector3::new(if sd == "L" { -0.19 } else { 0.19 }, -0.03, 0.0);
        let e = Vector3::new(el[0], el[1], el[2]);
        let h = Vector3::new(hd[0], hd[1], hd[2]);
        let down = Vector3::new(0.0, -1.0, 0.0);
        let qa = Quaternion::from_unit_vectors(down, e.sub(sh).normalize());
        let qb = Quaternion::from_unit_vectors(down, h.sub(e).normalize());
        let a = Euler::from_quaternion(qa, ngc_core::three::Order::XYZ);
        let b = Euler::from_quaternion(qa.invert().multiply(qb), ngc_core::three::Order::XYZ);
        rot.push((format!("upperArm{sd}"), [a.x, a.y, a.z]));
        rot.push((format!("forearm{sd}"), [b.x, b.y, b.z]));
        rot.push((format!("hand{sd}"), [0.0, if sd == "L" { 0.6 } else { -0.3 }, 0.0]));
    }
    let posed = crate::humanfig::baked_person(&g0, &rot, None);
    let which = |b: usize| {
        let n = FIG_BONES[b];
        if n.contains("Arm") || n.contains("forearm") || n.contains("hand") {
            Some(3)
        } else if n == "thighL" {
            Some(1)
        } else if n == "shinL" || n == "footL" {
            Some(2)
        } else if n.ends_with('R') && (n.contains("thigh") || n.contains("shin") || n.contains("foot")) {
            None
        } else {
            Some(0)
        }
    };
    let mut groups: [Vec<usize>; 4] = Default::default();
    let index = posed.index.as_ref().unwrap();
    for j in (0..index.count()).step_by(3) {
        let ids = [index.get_x(j) as usize, index.get_x(j + 1) as usize, index.get_x(j + 2) as usize];
        if let Some(g) = which(main[ids[0]]).or_else(|| which(main[ids[1]])) {
            groups[g].extend(ids);
        }
    }
    let reference = Color::from_hex(0xc79a77 as f64);
    let heads = [0xc39a78, 0x8d6448, 0x5e4030, 0xd2a888]
        .into_iter()
        .map(|h| {
            let t = Color::from_hex(h as f64);
            sub(
                &mut draws,
                &posed,
                &groups[0],
                [0.0; 3],
                Color::rgb(t.r / reference.r, t.g / reference.g, t.b / reference.b),
            )
        })
        .collect();
    let thigh = sub(&mut draws, &posed, &groups[1], [0.095, -0.92, 0.0], Color::WHITE);
    let shin = sub(&mut draws, &posed, &groups[2], [0.095, -0.48, 0.0], Color::WHITE);
    let arms = sub(&mut draws, &posed, &groups[3], [0.0, -1.46, 0.0], Color::WHITE);
    let mut barrel = cylinder_geometry(0.012, 0.012, 0.42, 8.0);
    barrel.rotate_x(std::f64::consts::PI / 2.0);
    barrel.translate(0.02, -0.13, -0.9);
    let mut rifle = paint(
        &mut draws,
        vec![
            (bx(0.05, 0.07, 0.62, 0.02, -0.14, -0.42), 0x161616),
            (barrel, 0x2a2a2a),
            (bx(0.03, 0.13, 0.065, 0.02, -0.22, -0.4), 0x161616),
            (bx(0.045, 0.11, 0.26, 0.02, -0.17, -0.06), 0x161616),
            (bx(0.024, 0.06, 0.16, 0.02, -0.065, -0.42), 0x161616),
        ],
    );
    let count = rifle.position().count();
    rifle.set_attribute("aFig", BufferAttribute::from_f64(&vec![0.0; count * 4], 4));
    rifle.set_attribute("aRM", BufferAttribute::from_f64(&vec![0.5; count * 2], 2));
    rifle.set_index((0..count as u32).collect::<Vec<_>>());
    draws += 4; // armsAll BufferGeometry
    let mut all = BufferGeometry::new();
    for name in ["position", "normal", "color", "aFig", "aRM"] {
        let a = arms.attribute(name).unwrap();
        let b = rifle.attribute(name).unwrap();
        let mut values = a.array.to_f64();
        values.extend(b.array.to_f64());
        all.set_attribute(name, BufferAttribute::from_f64(&values, a.item_size));
    }
    let mut idx = arms.index.as_ref().unwrap().array.to_f64().iter().map(|i| *i as usize).collect::<Vec<_>>();
    idx.extend((0..count).map(|i| i + arms.position().count()));
    all.set_index(idx.into_iter().map(|v| v as u32).collect());
    all.compute_bounding_sphere();
    FigureGeometry {
        heads,
        thigh,
        shin,
        arms: all,
        hip: 0.095,
        shoulder: 1.46,
        leg_y: 0.92,
        marine: true,
        source_uuid_draws: draws,
    }
}

pub fn machine() -> FigureGeometry {
    let mut draws = 0;
    let (cer, cer2, comp, eye, blk) = (0xb9bcb8, 0x8f938f, 0x2a2d30, 0x55f0ff, 0x111214);
    let heads = vec![paint(
        &mut draws,
        vec![
            (bx(0.3, 0.24, 0.2, 0.0, 1.12, 0.0), comp),
            (bx(0.42, 0.5, 0.24, 0.0, 1.42, 0.0), cer),
            (bx(0.3, 0.3, 0.16, 0.0, 1.38, 0.18), comp),
            (bx(0.46, 0.08, 0.26, 0.0, 1.66, 0.0), cer2),
            (bx(0.08, 0.14, 0.08, 0.0, 1.75, 0.0), comp),
            (bx(0.2, 0.24, 0.26, 0.0, 1.92, 0.02), cer),
            (bx(0.16, 0.035, 0.03, 0.0, 1.94, -0.115), eye),
            (bx(0.05, 0.16, 0.05, 0.08, 2.08, 0.06), comp),
        ],
    )];
    let thigh = paint(
        &mut draws,
        vec![(bx(0.12, 0.52, 0.14, 0.0, -0.26, 0.0), cer2), (bx(0.1, 0.1, 0.1, 0.0, -0.52, 0.0), comp)],
    );
    let shin = paint(
        &mut draws,
        vec![(bx(0.1, 0.5, 0.12, 0.0, -0.25, 0.0), comp), (bx(0.12, 0.08, 0.3, 0.0, -0.52, -0.06), cer2)],
    );
    let mut a = bx(0.09, 0.34, 0.1, -0.27, -0.12, -0.08);
    a.rotate_x(0.5);
    let mut b = bx(0.09, 0.34, 0.1, 0.27, -0.12, -0.08);
    b.rotate_x(0.5);
    let arms = paint(
        &mut draws,
        vec![
            (a, cer2),
            (b, cer2),
            (bx(0.08, 0.08, 0.36, -0.15, -0.24, -0.34), comp),
            (bx(0.08, 0.08, 0.36, 0.15, -0.2, -0.3), comp),
            (bx(0.06, 0.09, 0.7, 0.02, -0.17, -0.46), blk),
            (bx(0.05, 0.05, 0.3, 0.02, -0.15, -0.95), blk),
            (bx(0.05, 0.16, 0.08, 0.02, -0.28, -0.42), blk),
            (bx(0.06, 0.05, 0.14, 0.02, -0.08, -0.55), blk),
            (bx(0.02, 0.02, 0.02, 0.02, -0.08, -0.63), eye),
        ],
    );
    FigureGeometry {
        heads,
        thigh,
        shin,
        arms,
        hip: 0.1,
        shoulder: 1.6,
        leg_y: 1.04,
        marine: false,
        source_uuid_draws: draws,
    }
}
