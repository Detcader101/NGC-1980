//! Additional person assemblies, using the same surfaces and cache as the early Huey path.
use super::*;

pub fn cranial() -> (SdfKit, Kit) {
    let mut sdf = SdfKit::new();
    let h = at("head", [0.0; 3]);
    let p = |x, y, z| [h[0] + x, h[1] + y, h[2] + z];
    let mut o = opt(0.01, material("jersey"), "head".into());
    o.disp = Some(Rc::new(|x, _, z| 0.0015 * m::sin(z * 260.0) * m::sin(x * 200.0)));
    o.disp_max = 0.0015;
    sdf.ellip(p(0.0, 0.138, 0.012), [0.085, 0.075, 0.104], None, o);
    for s in [-1.0, 1.0] {
        sdf.ellip(
            p(s * 0.084, 0.088, 0.01),
            [0.024, 0.042, 0.036],
            None,
            opt(0.004, material("gloveDark"), "head".into()),
        );
        sdf.capsule(
            p(s * 0.084, 0.12, 0.01),
            p(s * 0.06, 0.18, 0.01),
            0.008,
            0.008,
            opt(0.012, material("jersey"), "head".into()),
        );
    }
    let mut k = Kit::default();
    for s in [-1.0, 1.0] {
        k.cyl(0.02, 0.022, 0.016, 0x1a1c1e, [s * 0.03, 0.17, -0.083], "z", 14, None, false);
        k.cyl(0.017, 0.017, 0.003, 0x4a5a60, [s * 0.03, 0.17, -0.092], "z", 14, None, false);
    }
    k.rbox(0.03, 0.01, 0.012, 0.004, 0x1a1c1e, [0.0, 0.17, -0.083], [0.0; 3], 1, 1);
    (sdf, k)
}
pub fn float_sdf() -> SdfKit {
    let mut s = SdfKit::new();
    let c = chains();
    let pad = |k| {
        let mut o = opt(k, material("jersey"), c["torso"].clone());
        o.disp = Some(Rc::new(|_, y, _| 0.003 * m::max(0.0, m::cos((y - 1.0) * std::f64::consts::PI * 2.0 / 0.09))));
        o.disp_max = 0.003;
        o
    };
    s.ellip([0.0, 1.24, 0.0], [0.2, 0.235, 0.143], None, pad(0.05));
    s.ellip([0.0, 1.04, -0.002], [0.188, 0.13, 0.138], None, pad(0.06));
    for sd in [-1.0, 1.0] {
        s.capsule(
            [sd * 0.05, 1.47, 0.03],
            [sd * 0.18, 1.43, 0.015],
            0.05,
            0.048,
            opt(0.05, material("jersey"), c["torso"].clone()),
        );
    }
    s.torus(
        [0.0, 1.49, 0.02],
        0.085,
        0.024,
        Some(&[-0.25, 0.0, 0.0]),
        opt(0.02, material("jersey"), c["torso"].clone()),
        1.0,
        0.95,
    );
    for sd in ["L", "R"] {
        let arm = format!("upperArm{sd}");
        s.capsule(at(&arm, [0.0, 0.06, 0.0]), at(&arm, [0.0, -0.25, 0.0]), 0.07, 0.07, sub(0.02));
    }
    s.capsule([0.0, 1.3, 0.02], [0.0, 1.7, 0.0], 0.066, 0.066, sub(0.015));
    s.rbox([0.0, 1.42, -0.17], [0.03, 0.07, 0.06], 0.01, Some(&[0.3, 0.0, 0.0]), sub(0.01));
    s
}
#[derive(Clone)]
struct PatchVertex {
    v: [f64; 6],
    w: Vec<(String, f64)>,
}
pub(super) fn garment_patch(b: &mut FigBuilder, s: &Surface, bounds: [f64; 4], color: u32) {
    let col = Color::from_hex(color as f64);
    let mut patch = Surface::default();
    let edges =
        [(0, bounds[0], 1.0), (0, bounds[1], -1.0), (1, bounds[2], 1.0), (1, bounds[3], -1.0), (2, -0.005, -1.0)];
    for ids in s.index.as_chunks::<3>().0.iter() {
        if ids.iter().fold(0.0, |sum, j| sum + s.nor[j * 3 + 2]) > -0.45 {
            continue;
        }
        let mut poly = ids
            .iter()
            .map(|j| PatchVertex {
                v: [s.pos[j * 3], s.pos[j * 3 + 1], s.pos[j * 3 + 2], s.nor[j * 3], s.nor[j * 3 + 1], s.nor[j * 3 + 2]],
                w: s.skin_acc[*j].clone(),
            })
            .collect::<Vec<_>>();
        for (axis, limit, sign) in edges {
            let mut clipped = vec![];
            for j in 0..poly.len() {
                let a = &poly[j];
                let bb = &poly[(j + 1) % poly.len()];
                let inside = sign * (a.v[axis] - limit) >= 0.0;
                let next = sign * (bb.v[axis] - limit) >= 0.0;
                if inside {
                    clipped.push(a.clone());
                }
                if inside != next {
                    let t = (limit - a.v[axis]) / (bb.v[axis] - a.v[axis]);
                    let mut keys = vec![];
                    for (bone, _) in a.w.iter().chain(bb.w.iter()) {
                        if !keys.contains(bone) {
                            keys.push(bone.clone());
                        }
                    }
                    let w = keys
                        .into_iter()
                        .map(|bone| {
                            let av = a.w.iter().find(|(n, _)| *n == bone).map_or(0.0, |(_, w)| *w);
                            let bv = bb.w.iter().find(|(n, _)| *n == bone).map_or(0.0, |(_, w)| *w);
                            (bone, av * (1.0 - t) + bv * t)
                        })
                        .collect();
                    clipped.push(PatchVertex { v: std::array::from_fn(|n| a.v[n] + (bb.v[n] - a.v[n]) * t), w });
                }
            }
            poly = clipped;
            if poly.len() < 3 {
                break;
            }
        }
        for j in 1..poly.len().saturating_sub(1) {
            for vertex in [&poly[0], &poly[j], &poly[j + 1]] {
                let v = vertex.v;
                let length = m::hypot3(v[3], v[4], v[5]);
                let length = if length != 0.0 { length } else { 1.0 };
                let n = [v[3] / length, v[4] / length, v[5] / length];
                patch.pos.extend([v[0] + n[0] * 0.0015, v[1] + n[1] * 0.0015, v[2] + n[2] * 0.0015]);
                patch.nor.extend(n);
                patch.col.extend([col.r, col.g, col.b]);
                patch.fig.extend([0.0, 0.0, 0.0, 0.25]);
                patch.rm.extend([0.85, 0.0]);
                patch.pt.push(0.0);
                patch.skin_acc.push(vertex.w.clone());
                patch.index.push(patch.verts);
                patch.verts += 1;
            }
        }
    }
    b.add_surface(Some(&patch));
}
impl HumanFigures {
    pub fn deck_crew_person(&mut self, pose: &str, o: &Value) -> BufferGeometry {
        self.crew_person("deck", pose, o)
    }
    pub fn crew_person(&mut self, kind: &str, pose: &str, o: &Value) -> BufferGeometry {
        let role = if data()["ROLES"].get(kind).is_some() { kind } else { "sailor" };
        let older = matches!(role, "officer" | "pilot" | "jetPilot" | "heloPilot" | "sailor");
        let seed = o["seed"].as_u64().unwrap_or(1) as usize;
        let tones = [0xc79a77, 0x8a5d40, 0x5e3f2c, 0xd2a888, 0xb5835e];
        let tone = o["skin"].as_u64().map(|v| v as u32).unwrap_or(tones[seed % tones.len()]);
        let cp = crew_pose(pose, o["arms"].as_str(), o);
        let face = o["face"].as_u64().map(|v| v as usize).unwrap_or_else(|| face_for(seed, Some(tone), older));
        let lod = o["detail"].as_str().filter(|s| !s.is_empty()).unwrap_or("crew");
        let g0 =
            self.person_geometry(role, &json!({"lod":lod,"face":face,"hands":if cp.grip { "grip" } else { "open" }}));
        let mut g = baked_person(&g0, &cp.pose, Some(cp.pelvis));
        g.rotate_y(std::f64::consts::PI);
        let tc = Color::from_hex(tone as f64);
        let base = Color::from_hex(SKIN0 as f64);
        let tint = Color::from_hex(o["paint"].as_u64().or_else(|| o["jersey"].as_u64()).unwrap_or(0xffffff) as f64);
        let f = g.attribute("aFig").unwrap().clone();
        let p = g.attribute("aPaint").unwrap().clone();
        let c = g.attribute_mut("color").unwrap();
        for i in 0..c.count() {
            let sw = f.get_z(i);
            let pw = p.get_x(i);
            let (mut r, mut gg, mut b) = (c.get_x(i), c.get_y(i), c.get_z(i));
            r *= 1.0 + sw * (tc.r / base.r - 1.0);
            gg *= 1.0 + sw * (tc.g / base.g - 1.0);
            b *= 1.0 + sw * (tc.b / base.b - 1.0);
            r *= 1.0 + pw * (tint.r - 1.0);
            gg *= 1.0 + pw * (tint.g - 1.0);
            b *= 1.0 + pw * (tint.b - 1.0);
            c.set_xyz(i, r, gg, b);
        }
        if o["arms"] == "rifle" {
            let mut k = Kit::default();
            k.rbox(0.045, 0.62, 0.06, 0.012, 0x1a1a1a, [0.0, 0.35, 0.36], [0.0; 3], 1, 1);
            k.cyl(0.011, 0.011, 0.36, 0x2a2a2a, [0.0, 0.84, 0.36], "y", 8, None, false);
            k.rbox(0.03, 0.15, 0.06, 0.01, 0x1a1a1a, [0.0, 0.28, 0.4], [0.0; 3], 1, 1);
            k.rbox(0.045, 0.24, 0.07, 0.015, 0x1a1a1a, [0.0, 0.0, 0.36], [0.0; 3], 1, 1);
            let mut fb = FigBuilder::new();
            fb.add_kit(&k, Channels { rough: 0.5, ..Default::default() }, &"pelvis".into(), None);
            return figgeo::merge_fig(&[g, fb.geometry()]);
        }
        g
    }
    /// Source personGeometry('deck'): the complete float-coat/cranial path at each detail level.
    pub fn deck_person_geometry(&mut self, lod: &str, face: usize, hands: &str) -> BufferGeometry {
        let face = face % 5;
        let key = format!("person|deck|{lod}|{face}|{hands}");
        if let Some(g) = self.geometries.get(&key) {
            return g.clone();
        }
        let l = &data()["LODS"][lod];
        let hq = l["hq"] == true;
        let mut b = FigBuilder::new();
        let bk = format!("pbody|{lod}|jersey");
        let body = self
            .surfaces
            .entry(bk)
            .or_insert_with(|| {
                let s = body_sdf(&json!({"outfit":"jersey"})).mesh(n(l, "body"), &Default::default()).unwrap();
                if let Some(target) = match lod {
                    "hero" => Some(11000),
                    "near" => Some(3500),
                    "crew" => Some(2800),
                    _ => None,
                } {
                    simplify_surface(&s, target, None)
                } else {
                    s
                }
            })
            .clone();
        b.add_surface(Some(&body));
        let garment = self
            .surfaces
            .entry(format!("garm|float|{lod}"))
            .or_insert_with(|| float_sdf().mesh(n(l, "vest"), &Default::default()).unwrap())
            .clone();
        b.add_surface(Some(&garment));
        garment_patch(&mut b, &garment, [-0.011, 0.011, 1.07, 1.41], 0x30342a);
        for y in [1.11, 1.33] {
            for sd in [-1.0, 1.0] {
                garment_patch(
                    &mut b,
                    &garment,
                    [sd * 0.096 - 0.075, sd * 0.096 + 0.075, y - 0.013, y + 0.013],
                    0xb4b6a9,
                );
            }
        }
        b.add_surface(Some(&self.head_surface_for(face, lod, Some(0.15))));
        let (hg, k) = cranial();
        let cy = at("head", [0.0; 3])[1] + 0.1;
        let hg = self
            .surfaces
            .entry(format!("hg|cranial|{lod}"))
            .or_insert_with(|| {
                hg.mesh(
                    n(l, "helmet"),
                    &sdfmesh::MeshOptions { clip_fn: Some(Rc::new(move |_, y, _| cy - y)), ..Default::default() },
                )
                .unwrap()
            })
            .clone();
        b.add_surface(Some(&hg));
        b.add_kit(&k, Channels { rough: 0.6, ..Default::default() }, &"head".into(), Some(&bind("head")));
        for sd in ["L", "R"] {
            b.add_surface(Some(&self.hand_surface(sd, hands, n(l, "hand"), Some(material("gloveDark")), None)));
        }
        if hq {
            add_eyes(&mut b, face, lod == "hero");
        }
        let g = b.geometry();
        self.geometries.insert(key, g.clone());
        g
    }
}
