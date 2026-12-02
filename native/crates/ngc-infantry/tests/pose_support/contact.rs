#![allow(dead_code)]
use ngc_core::{
    jsmath as m,
    three::{Matrix4, ObjId, Vector3},
};
use ngc_geo::Model;
use ngc_infantry::soldiermodel::Skeleton;
pub fn vertex(m: &Model, id: ngc_core::three::ObjId, i: usize) -> Vector3 {
    let g = &m.scene.meshes[&id].geometry;
    let p = g.position();
    let base = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i));
    let mut v = base;
    if let Some((_, targets)) = m.morph_targets.iter().find(|(obj, _)| *obj == id) {
        for (k, target) in targets.attributes[0].1.iter().enumerate() {
            let delta = Vector3::new(target.get_x(i), target.get_y(i), target.get_z(i));
            let delta = if targets.relative { delta } else { delta.sub(base) };
            v = v.add_scaled_vector(delta, targets.influences[k]);
        }
    }
    let skin = m.skins.iter().find(|s| s.mesh == id).unwrap();
    let base = v.apply_matrix4(&skin.bind_matrix);
    let si = g.attribute("skinIndex").unwrap();
    let sw = g.attribute("skinWeight").unwrap();
    let mut result = Vector3::ZERO;
    for k in 0..4 {
        let w = sw.get_component(i, k);
        if w != 0.0 {
            let j = si.get_component(i, k) as usize;
            let matrix = m.graph[skin.bones[j]].matrix_world.multiply(&skin.inverse_bind_matrices[j]);
            result = result.add_scaled_vector(base.apply_matrix4(&matrix), w);
        }
    }
    result.apply_matrix4(&skin.bind_matrix_inverse).apply_matrix4(&m.graph[id].matrix_world)
}
pub struct Contact {
    pub min_bone: f64,
    pub min_sole: f64,
    pub min_hand: f64,
    pub min_weapon: f64,
    pub hands_in_torso: usize,
    pub weapon_in_torso: usize,
    pub finite: bool,
}
impl Contact {
    pub fn min_gap(&self) -> f64 {
        m::min(m::min(self.min_bone, self.min_sole), m::min(self.min_hand, self.min_weapon))
    }
}
fn crosses(v: Vector3, boxes: &[(Vector3, Vector3, Matrix4)]) -> bool {
    boxes.iter().any(|(c, h, inv)| {
        let q = v.apply_matrix4(inv);
        let x = (q.x - c.x).abs() - h.x;
        let y = (q.y - c.y).abs() - h.y;
        let z = (q.z - c.z).abs() - h.z;
        m::hypot(&[m::max(0.0, x), m::max(0.0, y), m::max(0.0, z)]) + m::min(0.0, m::max(x, m::max(y, z))) < -0.001
    })
}
fn visible(m: &Model, mut id: ObjId) -> bool {
    loop {
        if !m.graph[id].visible {
            return false;
        }
        if let Some(parent) = m.graph[id].parent() {
            id = parent;
        } else {
            return true;
        }
    }
}
pub fn contact(sk: &mut Skeleton, height: &dyn Fn(f64, f64) -> f64) -> Contact {
    sk.update_matrices();
    let boxes = [
        ("pelvis", [0.0, -0.02, 0.0], [0.17, 0.1, 0.11]),
        ("spine", [0.0, 0.09, 0.0], [0.16, 0.12, 0.11]),
        ("chest", [0.0, 0.07, 0.0], [0.18, 0.16, 0.12]),
    ]
    .map(|(bone, c, h)| {
        (
            Vector3::new(c[0], c[1], c[2]),
            Vector3::new(h[0], h[1], h[2]),
            sk.model.graph[sk.bone(bone)].matrix_world.invert(),
        )
    });
    let gap = |v: Vector3| v.y - height(v.x, v.z);
    let mut out = Contact {
        min_bone: f64::INFINITY,
        min_sole: f64::INFINITY,
        min_hand: f64::INFINITY,
        min_weapon: f64::INFINITY,
        hands_in_torso: 0,
        weapon_in_torso: 0,
        finite: true,
    };
    for (_, id) in &sk.bones {
        let matrix = sk.model.graph[*id].matrix_world;
        out.min_bone = m::min(out.min_bone, gap(Vector3::from_matrix_position(&matrix)));
        out.finite &= matrix.elements.iter().all(|n| n.is_finite());
    }
    for side in ["L", "R"] {
        let foot = sk.bone(&format!("foot{side}"));
        for x in [-0.054, 0.054] {
            for z in [-0.189, 0.069] {
                let p = Vector3::new(x, -0.071, z).apply_matrix4(&sk.model.graph[foot].matrix_world);
                out.min_sole = m::min(out.min_sole, gap(p));
            }
        }
    }
    if let Some(person) = &sk.person {
        let id = person.meshes[0].1;
        let g = &sk.model.scene.meshes[&id].geometry;
        let si = g.attribute("skinIndex").unwrap();
        let sw = g.attribute("skinWeight").unwrap();
        let hands =
            ["handL", "handR"].map(|name| ngc_infantry::figgeo::FIG_BONES.iter().position(|n| *n == name).unwrap());
        for i in 0..si.count() {
            for hand in hands {
                let mut weight = 0.0;
                for k in 0..4 {
                    if si.get_component(i, k) == hand as f64 {
                        weight += sw.get_component(i, k);
                    }
                }
                if weight > 0.99 {
                    let p = vertex(&sk.model, id, i);
                    out.min_hand = m::min(out.min_hand, gap(p));
                    if crosses(p, &boxes) {
                        out.hands_in_torso += 1;
                    }
                }
            }
        }
    }
    if let Some(w) = &sk.weapon_model {
        for id in sk.model.graph.subtree(w.group) {
            if !visible(&sk.model, id) {
                continue;
            }
            if let Some(mesh) = sk.model.scene.meshes.get(&id) {
                let a = mesh.geometry.position();
                for i in 0..a.count() {
                    let p = Vector3::new(a.get_x(i), a.get_y(i), a.get_z(i))
                        .apply_matrix4(&sk.model.graph[id].matrix_world);
                    out.min_weapon = m::min(out.min_weapon, gap(p));
                    if crosses(p, &boxes) {
                        out.weapon_in_torso += 1;
                    }
                }
            }
        }
    }
    out
}
fn sphere(points: &mut Vec<Vector3>, v: Vector3, radius: f64, height: &dyn Fn(f64, f64) -> f64) {
    let mut gx = (height(v.x + 0.01, v.z) - height(v.x - 0.01, v.z)) / 0.02;
    let mut gz = (height(v.x, v.z + 0.01) - height(v.x, v.z - 0.01)) / 0.02;
    let slope = m::hypot(&[gx, gz]);
    if slope > 0.75 {
        gx *= 0.75 / slope;
        gz *= 0.75 / slope;
    }
    let normal = Vector3::new(-gx, 1.0, -gz).normalize();
    points.push(v.add_scaled_vector(normal, -radius));
    for (x, z) in [(radius, 0.0), (-radius, 0.0), (0.0, radius), (0.0, -radius)] {
        points.push(Vector3::new(v.x + x, v.y - radius * 0.25, v.z + z));
    }
}
pub fn terrain(sk: &mut Skeleton, height: &dyn Fn(f64, f64) -> f64, stance: &str) -> (f64, bool) {
    sk.update_matrices();
    let mut points = vec![];
    for side in ["L", "R"] {
        let foot = sk.bone(&format!("foot{side}"));
        for x in [-0.054, 0.054] {
            for z in [-0.189, 0.069] {
                points.push(Vector3::new(x, -0.071, z).apply_matrix4(&sk.model.graph[foot].matrix_world));
            }
        }
        let a = sk.model.graph.get_world_position(sk.bone(&format!("shin{side}")));
        let b = sk.model.graph.get_world_position(foot);
        sphere(&mut points, a, 0.065, height);
        for t in [0.2, 0.4, 0.6, 0.8] {
            sphere(&mut points, a.lerp(b, t), 0.055, height);
        }
        if stance == "prone" {
            let a = sk.model.graph.get_world_position(sk.bone(&format!("forearm{side}")));
            sphere(&mut points, a, 0.045, height);
        }
    }
    if stance == "prone" {
        for x in [-0.13, 0.0, 0.13] {
            points.push(Vector3::new(x, -0.04, -0.19).apply_matrix4(&sk.model.graph[sk.bone("pelvis")].matrix_world));
        }
    }
    (
        points.into_iter().fold(f64::INFINITY, |gap, p| m::min(gap, p.y - height(p.x, p.z))),
        sk.bones.iter().all(|(_, id)| sk.model.graph[*id].matrix_world.elements.iter().all(|v| v.is_finite())),
    )
}
pub fn limb_error(sk: &mut Skeleton) -> f64 {
    let mut error = 0.0;
    for side in ["L", "R"] {
        for (a, b, len) in
            [("thigh", "shin", 0.44), ("shin", "foot", 0.42), ("upperArm", "forearm", 0.3), ("forearm", "hand", 0.27)]
        {
            let a = sk.model.graph.get_world_position(sk.bone(&format!("{a}{side}")));
            let b = sk.model.graph.get_world_position(sk.bone(&format!("{b}{side}")));
            error = m::max(error, (a.distance_to(b) - len).abs());
        }
    }
    error
}
