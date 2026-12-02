//! Offline eye/arm feasibility diagnostic. Does not change a production pose or calibration.
use ngc_core::three::{Euler, Matrix4, Order, Quaternion, Triangle, Vector3};
use ngc_infantry::{
    humanfig::{self, HumanFigures},
    humanhead,
    sdfmesh::{self, SdfKit},
    soldiermodel::{self as s, PoseProfile},
};
use serde_json::json;
fn a(v: Vector3) -> [f64; 3] {
    [v.x, v.y, v.z]
}
fn intervals(eye: Vector3, forward: Vector3, offsets: [Vector3; 2], shoulders: [Vector3; 2]) -> Vec<[f64; 2]> {
    let mut out = vec![[0.04f64, 0.25f64]]; // Diagnostic search domain, not asserted authentic eye relief.
    let mut inner = vec![];
    for i in 0..2 {
        let c = eye.add(offsets[i]).sub(shoulders[i]);
        let b = c.dot(forward);
        let disc = b * b - c.length_sq() + 0.55 * 0.55;
        if disc < 0.0 {
            return vec![];
        }
        let d = disc.sqrt();
        for r in &mut out {
            r[0] = r[0].max(-b - d);
            r[1] = r[1].min(-b + d);
        }
        out.retain(|r| r[0] <= r[1]);
        let disc = b * b - c.length_sq() + 0.19 * 0.19;
        if disc > 0.0 {
            let d = disc.sqrt();
            inner.push([-b - d, -b + d]);
        }
    }
    for forbidden in inner {
        let mut next = vec![];
        for r in out {
            if forbidden[1] <= r[0] || forbidden[0] >= r[1] {
                next.push(r);
                continue;
            }
            if r[0] < forbidden[0] {
                next.push([r[0], forbidden[0]]);
            }
            if forbidden[1] < r[1] {
                next.push([forbidden[1], r[1]]);
            }
        }
        out = next;
    }
    out
}
fn head_distance(sdf: &SdfKit, point: Vector3) -> f64 {
    let p = humanfig::at("head", a(point));
    let mut d = 1.0;
    let mut any = false;
    let smin = |a: f64, b: f64, k: f64| {
        if k <= 0.0 {
            return a.min(b);
        }
        let h = (k - (a - b).abs()).max(0.0) / k;
        a.min(b) - h * h * k * 0.25
    };
    for prim in &sdf.prims {
        // The builder also contains a separately skinned neck. Only named rigid head primitives
        // belong in this head-local scalar diagnostic; neck/shoulder clearance needs posed mesh data.
        if !matches!(&prim.options.skin,Some(sdfmesh::Skin::Name(name)) if name=="head") {
            continue;
        }
        let b = prim.bounds;
        let g = prim.grow;
        if !(p[0] > b[0] - g
            && p[1] > b[1] - g
            && p[2] > b[2] - g
            && p[0] < b[3] + g
            && p[1] < b[4] + g
            && p[2] < b[5] + g)
        {
            continue;
        }
        let mut di = sdfmesh::prim_dist(prim, p[0], p[1], p[2]);
        if let Some(f) = &prim.options.disp {
            di += f(p[0], p[1], p[2]);
        }
        if prim.options.sub {
            if any {
                d = -smin(-d, di, prim.options.k)
            }
        } else if any {
            d = smin(d, di, prim.options.k)
        } else {
            d = di;
            any = true;
        }
    }
    d
}
fn stock_samples(sk: &mut s::Skeleton) -> Vec<Vector3> {
    sk.update_matrices();
    let group = sk.weapon_model.as_ref().unwrap().group;
    let inv = sk.model.graph[group].matrix_world.invert();
    let mesh = sk.model.graph.subtree(group).into_iter().find(|id| sk.model.graph[*id].name == "furniture").unwrap();
    let geo = &sk.model.scene.meshes[&mesh].geometry;
    let p = geo.position();
    let vertices = (0..p.count())
        .map(|i| {
            Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i))
                .apply_matrix4(&sk.model.graph[mesh].matrix_world)
                .apply_matrix4(&inv)
        })
        .collect::<Vec<_>>();
    let indices = geo.index.as_ref();
    let index = |i: usize| indices.map_or(i, |a| a.get_x(i) as usize);
    let mut out = vec![];
    for tri in 0..indices.map_or(p.count(), |a| a.count()) / 3 {
        let a = vertices[index(tri * 3)];
        let b = vertices[index(tri * 3 + 1)];
        let c = vertices[index(tri * 3 + 2)];
        let centre = a.add(b).add(c).multiply_scalar(1.0 / 3.0);
        if centre.z < 0.09 || centre.y > -0.035 {
            continue;
        }
        let n = (a.sub(b).length().max(a.sub(c).length()).max(b.sub(c).length()) / 0.006).ceil().max(1.0) as usize;
        for i in 0..=n {
            for j in 0..=n - i {
                out.push(
                    a.add_scaled_vector(b.sub(a), i as f64 / n as f64).add_scaled_vector(c.sub(a), j as f64 / n as f64),
                );
            }
        }
    }
    assert!(!out.is_empty());
    out
}
fn head_triangles(sk: &mut s::Skeleton) -> Vec<Triangle> {
    sk.update_matrices();
    let head = sk.bone("head");
    let inv_head = sk.model.graph[head].matrix_world.invert();
    let mesh = sk.person.as_ref().unwrap().meshes[0].1;
    let geo = &sk.model.scene.meshes[&mesh].geometry;
    let skin = sk.model.skins.iter().find(|s| s.mesh == mesh).unwrap();
    let palette = skin
        .bones
        .iter()
        .zip(&skin.inverse_bind_matrices)
        .map(|(bone, inv)| sk.model.graph[*bone].matrix_world.multiply(inv))
        .collect::<Vec<_>>();
    let p = geo.position();
    let si = geo.attribute("skinIndex").unwrap();
    let sw = geo.attribute("skinWeight").unwrap();
    let mut vertices = vec![];
    for i in 0..p.count() {
        let raw = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i)).apply_matrix4(&skin.bind_matrix);
        let mut v = Vector3::ZERO;
        let mut hw = 0.0;
        for k in 0..4 {
            let w = sw.get_component(i, k);
            if w != 0.0 {
                let b = si.get_component(i, k) as usize;
                v = v.add_scaled_vector(raw.apply_matrix4(&palette[b]), w);
                if skin.bones[b] == head {
                    hw += w;
                }
            }
        }
        vertices.push((hw >= 0.999).then(|| {
            v.apply_matrix4(&skin.bind_matrix_inverse)
                .apply_matrix4(&sk.model.graph[mesh].matrix_world)
                .apply_matrix4(&inv_head)
        }));
    }
    let indices = geo.index.as_ref();
    let index = |i: usize| indices.map_or(i, |a| a.get_x(i) as usize);
    let mut triangles = vec![];
    for t in 0..indices.map_or(p.count(), |a| a.count()) / 3 {
        if let (Some(a), Some(b), Some(c)) =
            (vertices[index(t * 3)], vertices[index(t * 3 + 1)], vertices[index(t * 3 + 2)])
        {
            triangles.push(Triangle::new(a, b, c));
        }
    }
    assert!(!triangles.is_empty());
    triangles
}
fn nearest_head(tris: &[Triangle], p: Vector3) -> f64 {
    let mut best = f64::INFINITY;
    let mut signed = 0.0;
    for tri in tris {
        let closest = tri.closest_point_to_point(p);
        let delta = p.sub(closest);
        let d = delta.length_sq();
        if d < best {
            best = d;
            let normal = tri.b.sub(tri.a).cross(tri.c.sub(tri.a));
            signed = if delta.dot(normal) < 0.0 { -d.sqrt() } else { d.sqrt() };
        }
    }
    signed
}
fn search_neutral(refine: bool) {
    let mut figures = HumanFigures::default();
    let mut sk = s::build_marine(&json!({"detail":"high","seed":1,"weapon":"M16A1"}), &mut figures);
    let sdf = humanhead::head_sdf(0, false, true);
    let stock = stock_samples(&mut sk);
    let mesh = head_triangles(&mut sk);
    s::pose_skeleton_with_profile(
        &mut sk,
        &s::make_pose(&json!({"ads":1})),
        0.0,
        None,
        &mut figures,
        PoseProfile::NativeStandingM16,
    );
    let group = sk.weapon_model.as_ref().unwrap().group;
    let position = sk.model.graph.get_world_position(group);
    let q = sk.model.graph.get_world_quaternion(group);
    let forward = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(q);
    let left = sk.model.graph.get_world_position(sk.bone("handL")).sub(position);
    let legacy = sk.model.graph.get_world_position(sk.bone("handR")).sub(position);
    let base = Quaternion::from_rotation_matrix(&Matrix4::make_basis(
        Vector3::new(0.0, -1.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
    ));
    let grip = sk.weapon_model.as_ref().unwrap().anchor("grip");
    let c = ngc_infantry::handkit::tp_grip_frame(None).centre;
    let c = Vector3::new(c[0], c[1], c[2]);
    let native_socket = Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), -0.365)
        .multiply(base)
        .multiply(Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), std::f64::consts::PI / 3.0));
    let native = grip.sub(c.apply_quaternion(native_socket)).apply_quaternion(q);
    let head = sk.bone("head");
    let neck = sk.bone("neck");
    let chest = sk.bone("chest");
    let chest_q = sk.model.graph[chest].quaternion();
    let head_q = sk.model.graph[head].quaternion();
    let original_head_world = sk.model.graph.get_world_quaternion(head);
    let (mut arm_fail, mut head_fail, mut checked) = (0, 0, 0);
    let mut candidates = vec![];
    let mut rejected_candidates = vec![];
    let ys: &[f64] = if refine { &[-0.6, -0.5, -0.45] } else { &[-0.45, -0.3, -0.15, 0.0, 0.15] };
    let ps: &[f64] = if refine { &[-0.45, -0.35, -0.3] } else { &[-0.3, -0.15, 0.0, 0.15] };
    let rs: &[f64] = if refine { &[-0.6, -0.5, -0.45] } else { &[-0.45, -0.3, -0.15, 0.0] };
    for blade in [-0.35, -0.5, -0.65] {
        sk.model.graph[chest]
            .set_quaternion(chest_q.multiply(Quaternion::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), blade)));
        let parent_q = sk.model.graph.get_world_quaternion(chest);
        sk.model.graph[neck].set_quaternion(parent_q.invert().multiply(original_head_world).multiply(head_q.invert()));
        let neck_q = sk.model.graph.get_world_quaternion(neck);
        let shoulders = [
            sk.model.graph.get_world_position(sk.bone("upperArmL")),
            sk.model.graph.get_world_position(sk.bone("upperArmR")),
        ];
        for &hy in ys {
            for &hp in ps {
                for &hr in rs {
                    let desired = q.multiply(Quaternion::from_euler(Euler::new(hp, hy, hr, Order::YXZ)));
                    sk.model.graph[head].set_quaternion(neck_q.invert().multiply(desired));
                    let globe = sk.model.graph.local_to_world(head, Vector3::new(0.0324, 0.098, -0.0738));
                    let eye = globe.add_scaled_vector(forward, 0.0118 * 1.004); // Candidate requires actual globe gaze rotation.
                    for (socket, right) in [("legacy", legacy), ("rakedTwist60", native)] {
                        let valid = intervals(eye, forward, [left, right], shoulders);
                        for er in [0.1, 0.13, 0.16, 0.19, 0.22] {
                            checked += 1;
                            if !valid.iter().any(|r| r[0] <= er && er <= r[1]) {
                                arm_fail += 1;
                                continue;
                            }
                            let target = eye.add_scaled_vector(forward, er);
                            let mut best = (f64::INFINITY, Vector3::ZERO);
                            for p in stock.iter().step_by(8) {
                                let local = sk.model.graph.world_to_local(head, target.add(p.apply_quaternion(q)));
                                let d = head_distance(&sdf, local);
                                if d < best.0 {
                                    best = (d, local);
                                }
                            }
                            let row = json!({"bladeYaw":blade,"headYaw":hy,"headPitch":hp,"headRoll":hr,"eyeRelief":er,"socket":socket,"stockSamples":stock.len().div_ceil(8),"minHeadOnlySdf":best.0,"closestSampleHeadLocal":a(best.1),"headMeshSignedNearestAtSample":nearest_head(&mesh,best.1),"candidateEyeWorld":a(eye),"requiresEyeGaze":hy!=0.0||hp!=0.0});
                            if best.0 < 0.0 {
                                head_fail += 1;
                                rejected_candidates.push(row);
                                continue;
                            }
                            candidates.push(row);
                        }
                    }
                }
            }
        }
    }
    rejected_candidates
        .sort_by(|a, b| b["minHeadOnlySdf"].as_f64().unwrap().total_cmp(&a["minHeadOnlySdf"].as_f64().unwrap()));
    rejected_candidates.truncate(24);
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"Neutral seed1 exploratory search, not production or clearance qualification. Analytic arm ranges plus every8th original6mm stock sample/head-only scalar screening (coarse parameter screening; final check must resample all triangles); actual posed neck/shoulder surfaces still required. A globe-gaze rotation is assumed to centre the real right pupil when the head turns away from aim; current production body has no such native gaze option. New raked/twisted firing socket is diagnostic only, contact anchor unchanged. Rejected candidates are still rejected, sorted by their sampled scalar minimum.","checked":checked,"armInfeasible":arm_fail,"headInsideSampleFound":head_fail,"candidates":candidates,"bestRejected":rejected_candidates})).unwrap());
}
fn eyes_census() {
    let mut figures = HumanFigures::default();
    let mut rows = vec![];
    for detail in ["high", "low"] {
        let sk = s::build_marine(&json!({"detail":detail,"seed":1,"weapon":"M16A1"}), &mut figures);
        let head = sk.bone("head");
        for (lod, id) in &sk.person.as_ref().unwrap().meshes {
            let skin = sk.model.skins.iter().find(|s| s.mesh == *id).unwrap();
            let hi = skin.bones.iter().position(|b| *b == head).unwrap();
            let inv = skin.inverse_bind_matrices[hi];
            let geo = &sk.model.scene.meshes[id].geometry;
            let p = geo.position();
            let f = geo.attribute("aFig").unwrap();
            let rm = geo.attribute("aRM").unwrap();
            let si = geo.attribute("skinIndex").unwrap();
            let sw = geo.attribute("skinWeight").unwrap();
            let mut counts = [[0; 2]; 2];
            let mut near_total = 0;
            let mut rejected = 0;
            for i in 0..p.count() {
                let v = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i))
                    .apply_matrix4(&skin.bind_matrix)
                    .apply_matrix4(&inv);
                let side = if v.x < 0.0 { 0 } else { 1 };
                let centre = Vector3::new(if side == 0 { -0.0324 } else { 0.0324 }, 0.098, -0.0738);
                if v.sub(centre).length() > 0.022 {
                    continue;
                }
                near_total += 1;
                let hw = (0..4)
                    .filter(|k| si.get_component(i, *k) as usize == hi)
                    .map(|k| sw.get_component(i, k))
                    .sum::<f64>();
                if f.get_component(i, 2) != 0.0 || hw < 0.999 {
                    rejected += 1;
                    continue;
                }
                let rough = rm.get_x(i);
                if rough == 0.5 {
                    counts[side][0] += 1;
                } else if rough == 0.12f32 as f64 {
                    counts[side][1] += 1;
                } else {
                    rejected += 1;
                }
            }
            rows.push(json!({"detail":detail,"lod":lod,"vertices":p.count(),"nearGlobeVertices":near_total,"rejectedOtherSkinOrMaterial":rejected,"countsLeftRightScleraIncludingCaruncleAndCornea":counts}));
        }
    }
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"Actual built geometry census, not binding or gaze qualification. Sclera candidate includes separate caruncle; connected-component/size filtering still needed.","rows":rows})).unwrap());
}
struct MeshTree {
    lo: Vector3,
    hi: Vector3,
    tris: Vec<Triangle>,
    children: Option<Box<[MeshTree; 2]>>,
}
impl MeshTree {
    fn new(mut tris: Vec<Triangle>) -> Self {
        let mut lo = Vector3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = lo.multiply_scalar(-1.0);
        for t in &tris {
            for v in [t.a, t.b, t.c] {
                lo = Vector3::new(lo.x.min(v.x), lo.y.min(v.y), lo.z.min(v.z));
                hi = Vector3::new(hi.x.max(v.x), hi.y.max(v.y), hi.z.max(v.z));
            }
        }
        if tris.len() <= 12 {
            return Self { lo, hi, tris, children: None };
        }
        let span = hi.sub(lo);
        let axis = if span.x >= span.y && span.x >= span.z {
            0
        } else if span.y >= span.z {
            1
        } else {
            2
        };
        let coord = |v: Vector3| match axis {
            0 => v.x,
            1 => v.y,
            _ => v.z,
        };
        tris.sort_by(|a, b| coord(a.a.add(a.b).add(a.c)).total_cmp(&coord(b.a.add(b.b).add(b.c))));
        let right = tris.split_off(tris.len() / 2);
        Self { lo, hi, tris: vec![], children: Some(Box::new([Self::new(tris), Self::new(right)])) }
    }
    fn bound(&self, p: Vector3) -> f64 {
        let x = (self.lo.x - p.x).max(0.0).max(p.x - self.hi.x);
        let y = (self.lo.y - p.y).max(0.0).max(p.y - self.hi.y);
        let z = (self.lo.z - p.z).max(0.0).max(p.z - self.hi.z);
        x * x + y * y + z * z
    }
    fn nearest(&self, p: Vector3, best: &mut (f64, f64, Vector3)) {
        if self.bound(p) > best.0 {
            return;
        }
        if let Some(c) = &self.children {
            let (a, b) = if c[0].bound(p) <= c[1].bound(p) { (&c[0], &c[1]) } else { (&c[1], &c[0]) };
            a.nearest(p, best);
            b.nearest(p, best);
        } else {
            for tri in &self.tris {
                let closest = tri.closest_point_to_point(p);
                let delta = p.sub(closest);
                let d = delta.length_sq();
                if d < best.0 {
                    let n = tri.b.sub(tri.a).cross(tri.c.sub(tri.a));
                    *best = (d, if delta.dot(n) < 0.0 { -d.sqrt() } else { d.sqrt() }, closest);
                }
            }
        }
    }
}
fn upper_mesh(sk: &mut s::Skeleton) -> Vec<Triangle> {
    sk.update_matrices();
    let mesh = sk.person.as_ref().unwrap().meshes[0].1;
    let geo = &sk.model.scene.meshes[&mesh].geometry;
    let skin = sk.model.skins.iter().find(|s| s.mesh == mesh).unwrap();
    let palette = skin
        .bones
        .iter()
        .zip(&skin.inverse_bind_matrices)
        .map(|(bone, inv)| sk.model.graph[*bone].matrix_world.multiply(inv))
        .collect::<Vec<_>>();
    let p = geo.position();
    let si = geo.attribute("skinIndex").unwrap();
    let sw = geo.attribute("skinWeight").unwrap();
    let morph = sk.model.morph_targets.iter().find(|(id, _)| *id == mesh).map(|(_, m)| m);
    let mut vertices = vec![];
    for i in 0..p.count() {
        let base = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i));
        let mut raw = base;
        if let Some(m) = morph {
            if let Some((_, attrs)) = m.attributes.iter().find(|(name, _)| name == "position") {
                for (a, w) in attrs.iter().zip(&m.influences) {
                    let v = Vector3::new(a.get_x(i), a.get_y(i), a.get_z(i));
                    raw = raw.add_scaled_vector(if m.relative { v } else { v.sub(base) }, *w);
                }
            }
        }
        let raw = raw.apply_matrix4(&skin.bind_matrix);
        let mut v = Vector3::ZERO;
        for k in 0..4 {
            let w = sw.get_component(i, k);
            if w != 0.0 {
                v = v.add_scaled_vector(raw.apply_matrix4(&palette[si.get_component(i, k) as usize]), w);
            }
        }
        vertices.push(
            (base.y > 1.39)
                .then(|| v.apply_matrix4(&skin.bind_matrix_inverse).apply_matrix4(&sk.model.graph[mesh].matrix_world)),
        );
    }
    let indices = geo.index.as_ref();
    let index = |i: usize| indices.map_or(i, |a| a.get_x(i) as usize);
    let mut out = vec![];
    for t in 0..indices.map_or(p.count(), |a| a.count()) / 3 {
        if let (Some(a), Some(b), Some(c)) =
            (vertices[index(t * 3)], vertices[index(t * 3 + 1)], vertices[index(t * 3 + 2)])
        {
            if b.sub(a).cross(c.sub(a)).length_sq() > 1e-18 {
                out.push(Triangle::new(a, b, c));
            }
        }
    }
    out
}
fn arm_ik(sk: &mut s::Skeleton, side: &str, target: Vector3, pole: Vector3) {
    let upper = sk.bone(&format!("upperArm{side}"));
    let fore = sk.bone(&format!("forearm{side}"));
    let g = &mut sk.model.graph;
    let shoulder = g.get_world_position(upper);
    let d = target.sub(shoulder);
    let len = d.length().clamp(0.08, 0.568);
    let d = d.normalize();
    let x = (0.3 * 0.3 - 0.27 * 0.27 + len * len) / (2.0 * len);
    let h = (0.3 * 0.3 - x * x).max(0.0).sqrt();
    let pole = pole.add_scaled_vector(d, -pole.dot(d)).normalize();
    let elbow = shoulder.add_scaled_vector(d, x).add_scaled_vector(pole, h);
    let parent = g[upper].parent().unwrap();
    let q = g.get_world_quaternion(parent);
    g[upper].set_quaternion(Quaternion::from_unit_vectors(
        Vector3::new(0.0, -1.0, 0.0),
        elbow.sub(shoulder).normalize().apply_quaternion(q.invert()),
    ));
    g.update_world_matrix(upper, false, false);
    let q = g.get_world_quaternion(upper);
    g[fore].set_quaternion(Quaternion::from_unit_vectors(
        Vector3::new(0.0, -1.0, 0.0),
        target.sub(elbow).normalize().apply_quaternion(q.invert()),
    ));
    g.update_world_matrix(fore, false, false);
}
fn dense_neutral() {
    let mut figures = HumanFigures::default();
    let mut rows = vec![];
    for seed in [1, 2, 4] {
        let mut sk = s::build_marine(&json!({"detail":"high","seed":seed,"weapon":"M16A1"}), &mut figures);
        let stock = stock_samples(&mut sk);
        for er in [0.16, 0.19, 0.22, 0.25] {
            s::pose_skeleton_with_profile(
                &mut sk,
                &s::make_pose(&json!({"ads":1})),
                0.0,
                None,
                &mut figures,
                PoseProfile::NativeStandingM16,
            );
            let group = sk.weapon_model.as_ref().unwrap().group;
            let q = sk.model.graph.get_world_quaternion(group);
            let position = sk.model.graph.get_world_position(group);
            let forward = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(q);
            let left = sk.model.graph.get_world_position(sk.bone("handL")).sub(position);
            let left_q = q.invert().multiply(sk.model.graph.get_world_quaternion(sk.bone("handL")));
            let base = Quaternion::from_rotation_matrix(&Matrix4::make_basis(
                Vector3::new(0.0, -1.0, 0.0),
                Vector3::new(1.0, 0.0, 0.0),
                Vector3::new(0.0, 0.0, 1.0),
            ));
            let socket = Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), -0.365)
                .multiply(base)
                .multiply(Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), std::f64::consts::PI / 3.0));
            let c = Vector3::new(0.0, -0.095, -0.03);
            let right =
                sk.weapon_model.as_ref().unwrap().anchor("grip").sub(c.apply_quaternion(socket)).apply_quaternion(q);
            let head = sk.bone("head");
            let chest = sk.bone("chest");
            let neck = sk.bone("neck");
            let old_head_world = sk.model.graph.get_world_quaternion(head);
            let old_head_q = sk.model.graph[head].quaternion();
            let chest_q = sk.model.graph[chest].quaternion();
            sk.model.graph[chest]
                .set_quaternion(chest_q.multiply(Quaternion::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), -0.65)));
            let parent = sk.model.graph.get_world_quaternion(chest);
            sk.model.graph[neck].set_quaternion(parent.invert().multiply(old_head_world).multiply(old_head_q.invert()));
            let parent = sk.model.graph.get_world_quaternion(neck);
            sk.model.graph[head].set_quaternion(
                parent.invert().multiply(q).multiply(Quaternion::from_euler(Euler::new(
                    -0.46,
                    -0.5,
                    -0.52,
                    Order::YXZ,
                ))),
            );
            let globe = sk.model.graph.local_to_world(head, Vector3::new(0.0324, 0.098, -0.0738));
            let eye = globe.add_scaled_vector(forward, 0.0118 * 1.004);
            let target = eye.add_scaled_vector(forward, er);
            let shoulders = [
                sk.model.graph.get_world_position(sk.bone("upperArmL")),
                sk.model.graph.get_world_position(sk.bone("upperArmR")),
            ];
            let valid = intervals(eye, forward, [left, right], shoulders);
            if !valid.iter().any(|r| r[0] <= er && er <= r[1]) {
                rows.push(json!({"seed":seed,"eyeRelief":er,"armFeasible":false,"valid":valid}));
                continue;
            }
            arm_ik(&mut sk, "L", target.add(left), Vector3::new(-0.5, -1.0, 0.1));
            arm_ik(&mut sk, "R", target.add(right), Vector3::new(0.6, -1.0, 0.3));
            for (side, socket) in [("L", left_q), ("R", socket)] {
                let hand = sk.bone(&format!("hand{side}"));
                let parent = sk.model.graph[hand].parent().unwrap();
                let pq = sk.model.graph.get_world_quaternion(parent);
                sk.model.graph[hand].set_quaternion(pq.invert().multiply(q).multiply(socket));
            }
            let root = sk.bone("root");
            sk.model.graph[group].position = sk.model.graph.world_to_local(root, target);
            let triangles = upper_mesh(&mut sk);
            let tree = MeshTree::new(triangles.clone());
            // Independent brute-force spot check of the diagnostic acceleration structure.
            for p in stock.iter().step_by(211).take(20) {
                let world = target.add(p.apply_quaternion(q));
                let mut best = (f64::INFINITY, 0.0, Vector3::ZERO);
                tree.nearest(world, &mut best);
                let brute = nearest_head(&triangles, world).abs();
                assert!((best.0.sqrt() - brute).abs() < 1e-10);
            }
            let mut min = (f64::INFINITY, Vector3::ZERO, Vector3::ZERO);
            let mut pad = (f64::INFINITY, Vector3::ZERO, Vector3::ZERO);
            for p in &stock {
                let world = target.add(p.apply_quaternion(q));
                let mut best = (f64::INFINITY, 0.0, Vector3::ZERO);
                tree.nearest(world, &mut best);
                if best.1 < min.0 {
                    min = (best.1, world, best.2);
                }
                if p.z >= 0.34 && best.1 < pad.0 {
                    pad = (best.1, world, best.2);
                }
            }
            rows.push(json!({"seed":seed,"face":sk.person.as_ref().unwrap().grip_base["face"],"eyeRelief":er,"armFeasible":true,"shoulderWrist":[target.add(left).sub(shoulders[0]).length(),target.add(right).sub(shoulders[1]).length()],"stockSamples":stock.len(),"posedUpperTriangles":triangles.len(),"minSignedNearest":min.0,"worstStockWorld":a(min.1),"closestBodyWorld":a(min.2),"padMinSignedNearest":pad.0,"worstPadWorld":a(pad.1),"padClosestBodyWorld":a(pad.2)}));
        }
    }
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"Unqualified dense6mm triangle sampling against actually skinned upper-body/head/neck/shoulder mesh, with native candidate IK but no production changes. Source torso+mixed neck weights/morphs included. BVH distances spot-checked against brute force; nearest-face sign is diagnostic, not a watertight solid test. Head yaw-.5/pitch-.46/roll-.52,chestblade-.65,raked/twisted firing socket; independent eye gaze assumed,not yet implemented.","rows":rows})).unwrap());
}
fn main() {
    if std::env::args().any(|a| a == "--dense") {
        dense_neutral();
        return;
    }
    if std::env::args().any(|a| a == "--eyes") {
        eyes_census();
        return;
    }
    if std::env::args().any(|a| a == "--search" || a == "--refine") {
        search_neutral(std::env::args().any(|a| a == "--refine"));
        return;
    }
    let mut figures = HumanFigures::default();
    let mut rows = vec![];
    for detail in ["high", "low"] {
        for seed in [1, 2, 4] {
            let mut sk = s::build_marine(&json!({"detail":detail,"seed":seed,"weapon":"M16A1"}), &mut figures);
            let face = sk.person.as_ref().unwrap().grip_base["face"].as_u64().unwrap() as usize;
            let head_sdf = humanhead::head_sdf(face, false, true);
            let stock = stock_samples(&mut sk);
            let head_mesh = head_triangles(&mut sk);
            for pitch in [-0.6, 0.0, 0.6] {
                for yaw in [-0.5, 0.0, 0.5] {
                    for lean in [-0.5, 0.0, 0.5] {
                        let p = s::make_pose(&json!({"ads":1,"aimPitch":pitch,"aimYaw":yaw,"lean":lean}));
                        s::pose_skeleton_with_profile(
                            &mut sk,
                            &p,
                            0.0,
                            Some(&mut |_, _| 0.0),
                            &mut figures,
                            PoseProfile::NativeStandingM16,
                        );
                        sk.update_matrices();
                        let group = sk.weapon_model.as_ref().unwrap().group;
                        let position = sk.model.graph.get_world_position(group);
                        let q = sk.model.graph.get_world_quaternion(group);
                        let forward = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(q);
                        let wrists = [
                            sk.model.graph.get_world_position(sk.bone("handL")),
                            sk.model.graph.get_world_position(sk.bone("handR")),
                        ];
                        let offsets = wrists.map(|p| p.sub(position));
                        let cheek = sk.weapon_model.as_ref().unwrap().anchor("cheek").apply_quaternion(q);
                        let head = sk.bone("head");
                        let chest = sk.bone("chest");
                        let neck = sk.bone("neck");
                        let chest_q = sk.model.graph[chest].quaternion();
                        let head_world_q = sk.model.graph.get_world_quaternion(head);
                        let head_q = sk.model.graph[head].quaternion();
                        for blade_yaw in [0.0, -0.2, -0.35, -0.5, -0.65, -0.8] {
                            sk.model.graph[chest].set_quaternion(
                                chest_q.multiply(Quaternion::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), blade_yaw)),
                            );
                            let parent_q = sk.model.graph.get_world_quaternion(chest);
                            sk.model.graph[neck]
                                .set_quaternion(parent_q.invert().multiply(head_world_q).multiply(head_q.invert()));
                            let shoulders = [
                                sk.model.graph.get_world_position(sk.bone("upperArmL")),
                                sk.model.graph.get_world_position(sk.bone("upperArmR")),
                            ];
                            let neck_world_q = sk.model.graph.get_world_quaternion(neck);
                            for head_roll in [0.0, -0.15, -0.3, -0.45, -0.6] {
                                // Native candidate only: make pupil gaze follow actual aim, then roll about that gaze.
                                let desired =
                                    q.multiply(Quaternion::from_axis_angle(Vector3::new(0.0, 0.0, 1.0), head_roll));
                                sk.model.graph[head].set_quaternion(neck_world_q.invert().multiply(desired));
                                for (reference, local) in [
                                    ("sourceSocket", Vector3::new(0.0, 0.09, -0.095)),
                                    ("rightPupilPole", Vector3::new(0.0324, 0.098, -0.0738 - 0.0118 * 1.004)),
                                ] {
                                    let eye = sk.model.graph.local_to_world(head, local);
                                    let valid = intervals(eye, forward, offsets, shoulders);
                                    let chosen = valid
                                        .iter()
                                        .map(|r| 0.15f64.clamp(r[0], r[1]))
                                        .min_by(|a, b| (a - 0.15).abs().total_cmp(&(b - 0.15).abs()));
                                    let target = chosen.map(|er| eye.add_scaled_vector(forward, er));
                                    let cheek_local = target.map(|p| sk.model.graph.world_to_local(head, p.add(cheek)));
                                    let baseline = position.sub(eye);
                                    let stock_sdf_min = if pitch == 0.0 && yaw == 0.0 && lean == 0.0 {
                                        target.map(|p| {
                                            let mut best = (f64::INFINITY, Vector3::ZERO);
                                            for s in &stock {
                                                let world = p.add(s.apply_quaternion(q));
                                                let local = sk.model.graph.world_to_local(head, world);
                                                let d = head_distance(&head_sdf, local);
                                                if d < best.0 {
                                                    best = (d, local);
                                                }
                                            }
                                            (best.0, best.1, nearest_head(&head_mesh, best.1))
                                        })
                                    } else {
                                        None
                                    };
                                    rows.push(json!({"detail":detail,"seed":seed,"face":face,"pitch":pitch,"yaw":yaw,"lean":lean,"bladeYaw":blade_yaw,"headRoll":head_roll,"eyeReference":reference,"originalGunRearOffAxisAgainstCandidateEye":baseline.cross(forward).length(),"originalGunLongitudinalReliefAgainstCandidateEye":baseline.dot(forward),"validLongitudinalEyeReliefIntervals":valid,"preferredEyeRelief":0.15,"chosenEyeRelief":chosen,"candidateCheekAnchorHeadLocal":cheek_local.map(a),"candidateCheekAnchorHeadSdf":cheek_local.map(|p|head_distance(&head_sdf,p)),"stockTriangleSamples":stock.len(),"headTriangles":head_mesh.len(),"stockNeutralMinHeadSdf":stock_sdf_min.map(|v|v.0),"stockNeutralMinHeadPoint":stock_sdf_min.map(|v|a(v.1)),"stockNeutralMinHeadMeshSignedNearest":stock_sdf_min.map(|v|v.2),"candidateShoulderWrist":target.map(|p|[p.add(offsets[0]).sub(shoulders[0]).length(),p.add(offsets[1]).sub(shoulders[1]).length()])}));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!("{}",serde_json::to_string_pretty(&json!({"scope":"Unqualified diagnostic candidates, not production poses. Bladed chest, gaze-aligned head roll and longitudinal rigid fit; authored links preserved, search40..250mm with150mm preference is not asserted authentic eye relief. Neutral stock surface is sampled from actual triangles at6mm maximum barycentric step against head-only primitives of the no-hair head SDF; separately weighted neck primitives are excluded from the rigid scalar test. The winning point is independently measured against built fully-head-weighted triangles; its nearest-face sign is diagnostic. Finite samples are not continuous collision proof or a neck/shoulder-pocket solution.","rows":rows})).unwrap());
}
