//! Source bounded low-stance plane and local residual fitting. Limb lengths retain the rig's authority.
use crate::{
    humanfig::HumanFigures,
    soldiermodel::{Skeleton, math::*},
    stancepath::{floor_pole, stance_leg},
};
use ngc_core::{
    jsmath as m,
    three::{Graph, ObjId, Quaternion, Vector3},
};
use serde_json::{Value, json};
const CAP: f64 = 0.32;
const GRAD: f64 = 0.75;
const UP: Vector3 = Vector3::new(0.0, 1.0, 0.0);
const DOWN: Vector3 = Vector3::new(0.0, -1.0, 0.0);
struct Samples<'a> {
    height: &'a mut dyn FnMut(f64, f64) -> f64,
    valid: bool,
    root: ObjId,
    gx: f64,
    gz: f64,
    intercept: f64,
    max_correction: f64,
    world_normal: Vector3,
}
impl Samples<'_> {
    fn raw(&mut self, p: Vector3) -> f64 {
        let h = (self.height)(p.x, p.z);
        if !h.is_finite() {
            self.valid = false;
        }
        h
    }
    fn world(&mut self, g: &mut Graph, point: Vector3) -> f64 {
        let h = self.raw(point);
        let mut p = point;
        p.y = h;
        let p = g.world_to_local(self.root, p);
        let residual = p.y - self.gx * p.x - self.gz * p.z - self.intercept;
        if residual.abs() > CAP {
            self.valid = false;
        }
        self.max_correction = m::max(self.max_correction, residual.abs());
        h
    }
    fn local(&mut self, g: &mut Graph, x: f64, z: f64) -> f64 {
        let mut v = g.local_to_world(self.root, Vector3::new(x, 0.0, z));
        let h = self.world(g, v);
        v.y = h;
        g.world_to_local(self.root, v).y
    }
    fn support(&mut self, g: &mut Graph, p: Vector3, r: f64) -> f64 {
        let gx = -self.world_normal.x / self.world_normal.y;
        let gz = -self.world_normal.z / self.world_normal.y;
        let mut h = f64::NEG_INFINITY;
        for (x, z) in [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)] {
            let v = Vector3::new(p.x + x, p.y, p.z + z);
            h = m::max(h, self.world(g, v) - gx * x - gz * z);
        }
        h
    }
    fn plane(&self, p: Vector3, h: f64) -> f64 {
        self.world_normal.x * p.x + self.world_normal.y * h + self.world_normal.z * p.z
    }
    fn on_sphere(
        &mut self,
        g: &mut Graph,
        centre: Vector3,
        radius: f64,
        mut point: Vector3,
        pad: f64,
        root_q: Quaternion,
    ) -> Vector3 {
        for _ in 0..4 {
            let h = self.support(g, point, pad);
            let h = self.plane(point, h) + (pad + 0.005);
            let along = clamp(h - centre.dot(self.world_normal), -radius, radius);
            let delta = point.sub(centre);
            let mut delta = delta.add_scaled_vector(self.world_normal, -delta.dot(self.world_normal));
            if delta.length_sq() < 1e-8 {
                delta = Vector3::new(0.0, 0.0, 1.0).apply_quaternion(root_q);
                delta = delta.add_scaled_vector(self.world_normal, -delta.dot(self.world_normal));
            }
            delta = delta.normalize();
            point = centre
                .add_scaled_vector(self.world_normal, along)
                .add_scaled_vector(delta, m::max(0.0, radius * radius - along * along).sqrt());
        }
        point
    }
}
#[derive(Clone, Copy)]
struct Row {
    point: Vector3,
    x: f64,
    z: f64,
    h: f64,
}
struct Saved {
    quats: Vec<(ObjId, Quaternion)>,
    pelvis: Vector3,
    weapon: Option<(ObjId, Vector3, Quaternion)>,
}
impl Saved {
    fn new(sk: &Skeleton) -> Self {
        Self {
            quats: sk
                .bones
                .iter()
                .filter(|(n, _)| n != "root")
                .map(|(_, id)| (*id, sk.model.graph[*id].quaternion()))
                .collect(),
            pelvis: sk.model.graph[sk.bone("pelvis")].position,
            weapon: sk
                .weapon_model
                .as_ref()
                .map(|w| (w.group, sk.model.graph[w.group].position, sk.model.graph[w.group].quaternion())),
        }
    }
    fn rollback(&self, sk: &mut Skeleton) -> bool {
        for (id, q) in &self.quats {
            sk.model.graph[*id].set_quaternion(*q);
        }
        let pelvis = sk.bone("pelvis");
        sk.model.graph[pelvis].position = self.pelvis;
        if let Some((g, p, q)) = self.weapon {
            sk.model.graph[g].position = p;
            sk.model.graph[g].set_quaternion(q);
        }
        if let Some(cs) = sk.state.get_mut("footContacts").and_then(Value::as_array_mut) {
            for c in cs {
                c["active"] = json!(false);
            }
        }
        sk.update_matrices();
        false
    }
}
/// Every scratch value which contributes is overwritten before use, so local storage matches the source's reused scratch arena.
/// The published lowContact result is retained on failure (with active already cleared by poseSkeleton), as in JS.
pub fn fit_low_contacts(
    sk: &mut Skeleton,
    pose: &Value,
    height: &mut dyn FnMut(f64, f64) -> f64,
    figures: &mut HumanFigures,
) -> bool {
    // Source storage.result aliases state.lowContact only after the first successful publication.
    if sk.tmp["lowContactPublished"] == true {
        sk.state["lowContact"]["active"] = json!(false);
    }
    let stance = if n(pose, "stanceT") < 1.0 {
        if pose["stanceTo"] == "prone" || pose["stanceFrom"] == "prone" { "prone" } else { "crouch" }
    } else {
        pose["stance"].as_str().unwrap_or("")
    };
    if stance != "crouch" && stance != "prone" {
        return false;
    }
    let root = sk.bone("root");
    let pelvis = sk.bone("pelvis");
    let weapon = sk.weapon_model.as_ref().map(|w| w.group);
    sk.model.graph.update_matrix_world(root, true);
    let root_q = sk.model.graph.get_world_quaternion(root);
    let mut samples =
        Samples { height, valid: true, root, gx: 0.0, gz: 0.0, intercept: 0.0, max_correction: 0.0, world_normal: UP };
    let p = sk.model.graph.get_world_position(root);
    let root_height = samples.raw(p) - p.y;
    if !samples.valid || root_height.abs() > CAP {
        return false;
    }
    let mut cloud = Vec::<Row>::new();
    let mut nonflat = false;
    let mut add = |point: Vector3, g: &mut Graph, samples: &mut Samples<'_>| {
        let h = samples.raw(point);
        let mut p = point;
        p.y = h;
        let p = g.world_to_local(root, p);
        nonflat |= p.y.abs() > 1e-7;
        cloud.push(Row { point, x: p.x, z: p.z, h: p.y });
    };
    let mut feet = [Vector3::ZERO; 2];
    let mut knees = [Vector3::ZERO; 2];
    let mut foot_q = [Quaternion::IDENTITY; 2];
    let mut lifts = [0.0; 2];
    for i in 0..2 {
        let side = if i == 1 { "R" } else { "L" };
        let foot = sk.bone(&format!("foot{side}"));
        let shin = sk.bone(&format!("shin{side}"));
        let forearm = sk.bone(&format!("forearm{side}"));
        let g = &mut sk.model.graph;
        let p = g.get_world_position(foot);
        feet[i] = g.world_to_local(root, p);
        let p = g.get_world_position(shin);
        knees[i] = g.world_to_local(root, p);
        foot_q[i] = g.get_world_quaternion(foot);
        foot_q[i] = root_q.invert().multiply(foot_q[i]);
        let mut sole = f64::INFINITY;
        for x in [-0.054, 0.054] {
            for z in [-0.189, 0.069] {
                let v = g.local_to_world(foot, Vector3::new(x, -0.071, z));
                add(v, g, &mut samples);
                let v = g.world_to_local(root, v);
                sole = m::min(sole, v.y);
            }
        }
        lifts[i] = if n(pose, "speed") > 0.05 { m::max(0.0, sole) } else { 0.0 };
        let a = g.get_world_position(shin);
        let b = g.get_world_position(foot);
        add(a.add_scaled_vector(UP, -0.065), g, &mut samples);
        for t in [0.25, 0.5, 0.75] {
            add(a.lerp(b, t).add_scaled_vector(UP, -0.055), g, &mut samples);
        }
        if stance == "prone" {
            let v = g.get_world_position(forearm);
            add(v.add_scaled_vector(UP, -0.045), g, &mut samples);
        }
    }
    if stance == "prone" {
        for x in [-0.13, 0.0, 0.13] {
            let v = sk.model.graph.local_to_world(pelvis, Vector3::new(x, -0.04, -0.19));
            add(v, &mut sk.model.graph, &mut samples);
        }
    }
    if !samples.valid || !nonflat {
        return false;
    }
    let (mut mx, mut mz, mut mh) = (0.0, 0.0, 0.0);
    for r in &cloud {
        mx += r.x;
        mz += r.z;
        mh += r.h;
    }
    mx /= cloud.len() as f64;
    mz /= cloud.len() as f64;
    mh /= cloud.len() as f64;
    let (mut xx, mut xz, mut zz, mut xh, mut zh) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for r in &cloud {
        let x = r.x - mx;
        let z = r.z - mz;
        let h = r.h - mh;
        xx += x * x;
        xz += x * z;
        zz += z * z;
        xh += x * h;
        zh += z * h;
    }
    let det = xx * zz - xz * xz;
    if det < 1e-9 {
        return false;
    }
    let mut gx = (xh * zz - zh * xz) / det;
    let mut gz = (zh * xx - xh * xz) / det;
    let gradient = m::hypot(&[gx, gz]);
    if gradient > GRAD {
        gx *= GRAD / gradient;
        gz *= GRAD / gradient;
    }
    let intercept = mh - gx * mx - gz * mz;
    if intercept.abs() > CAP {
        return false;
    }
    let mut roughness = 0.0;
    for r in &cloud {
        roughness = m::max(roughness, (r.h - gx * r.x - gz * r.z - intercept).abs());
        if roughness > CAP {
            return false;
        }
    }
    let normal = Vector3::new(-gx, 1.0, -gz).normalize();
    let tilt = Quaternion::from_unit_vectors(UP, normal);
    samples.gx = gx;
    samples.gz = gz;
    samples.intercept = intercept;
    samples.max_correction = intercept.abs();
    let mut lift = 0.0;
    for row in &cloud {
        let mut v = sk.model.graph.world_to_local(root, row.point);
        v = v.apply_quaternion(tilt);
        v.y += intercept;
        v = sk.model.graph.local_to_world(root, v);
        lift = m::max(lift, samples.world(&mut sk.model.graph, v) + 0.004 - v.y);
    }
    if !samples.valid || (intercept + lift).abs() > CAP {
        return false;
    }
    let saved = Saved::new(sk);
    sk.model.graph[pelvis].position = sk.model.graph[pelvis].position.apply_quaternion(tilt);
    sk.model.graph[pelvis].position.y += intercept + lift;
    let q = tilt.multiply(sk.model.graph[pelvis].quaternion());
    sk.model.graph[pelvis].set_quaternion(q);
    if let Some(g) = weapon {
        sk.model.graph[g].position = sk.model.graph[g].position.apply_quaternion(tilt);
        sk.model.graph[g].position.y += intercept + lift;
        let q = tilt.multiply(sk.model.graph[g].quaternion());
        sk.model.graph[g].set_quaternion(q);
    }
    sk.model.graph.update_matrix_world(root, true);
    samples.max_correction = m::max(samples.max_correction, (intercept + lift).abs());
    let ny = normal.y;
    samples.world_normal = if roughness > 0.001 { UP } else { normal.apply_quaternion(root_q) };
    for i in 0..2 {
        let side = if i == 1 { "R" } else { "L" };
        let foot = sk.bone(&format!("foot{side}"));
        let shin = sk.bone(&format!("shin{side}"));
        let thigh = sk.bone(&format!("thigh{side}"));
        let a = sk.model.graph.get_world_position(foot);
        let a = sk.model.graph.world_to_local(root, a);
        feet[i] = a;
        let a_knee = sk.model.graph.get_world_position(shin);
        knees[i] = sk.model.graph.world_to_local(root, a_knee);
        let mut target = a;
        let original = a;
        let mut rotation = Quaternion::IDENTITY;
        for iteration in 0..7 {
            let cx = target.x;
            let cz = target.z;
            let hx = (samples.local(&mut sk.model.graph, cx + 0.06, cz)
                - samples.local(&mut sk.model.graph, cx - 0.06, cz))
                / 0.12;
            let hz = (samples.local(&mut sk.model.graph, cx, cz + 0.1)
                - samples.local(&mut sk.model.graph, cx, cz - 0.1))
                / 0.2;
            let mag = m::hypot(&[hx, hz]);
            let scale = if mag > GRAD { GRAD / mag } else { 1.0 };
            let normal = Vector3::new(-hx * scale, 1.0, -hz * scale).normalize();
            rotation = Quaternion::from_unit_vectors(UP, normal).multiply(foot_q[i]);
            let mut y = f64::NEG_INFINITY;
            for x in [-0.054, 0.054] {
                for z in [-0.189, 0.069] {
                    let offset = Vector3::new(x, -0.071, z).apply_quaternion(rotation);
                    y = m::max(
                        y,
                        samples.local(&mut sk.model.graph, target.x + offset.x, target.z + offset.z) - offset.y,
                    );
                }
            }
            target.y = y + 0.004 + lifts[i];
            let b = sk.model.graph.get_world_position(thigh);
            let b = sk.model.graph.world_to_local(root, b);
            let dy = b.y - target.y;
            let span = m::hypot(&[target.x - b.x, target.z - b.z]);
            let reach = m::max(0.0, 0.854 * 0.854 - dy * dy).sqrt();
            if span > reach + 1e-6 && span > 1e-7 {
                target.x = b.x + (target.x - b.x) * reach / span;
                target.z = b.z + (target.z - b.z) * reach / span;
                continue;
            }
            if stance == "crouch" && side == "R" && n(pose, "speed") < 0.1 && iteration < 6 {
                let b = sk.model.graph.get_world_position(thigh);
                let v = sk.model.graph.local_to_world(root, target);
                let d = v.sub(b);
                let length = d.length();
                let d = d.normalize();
                let along = (0.44 * 0.44 - 0.42 * 0.42 + length * length) / (2.0 * length);
                let radius = m::max(0.0, 0.44 * 0.44 - along * along).sqrt();
                let dot = d.dot(samples.world_normal);
                let minimum = b.dot(samples.world_normal) + dot * along - radius * m::max(0.0, 1.0 - dot * dot).sqrt();
                let a = samples
                    .world_normal
                    .add_scaled_vector(d, -dot)
                    .normalize()
                    .multiply_scalar(-radius)
                    .add_scaled_vector(d, along)
                    .add(b);
                let h = samples.support(&mut sk.model.graph, a, 0.065);
                let desired = samples.plane(a, h) + 0.075;
                if minimum > desired + 0.001 {
                    let offset = Vector3::new(0.0, 0.0, 0.04).apply_quaternion(tilt);
                    target.x += offset.x;
                    target.z += offset.z;
                    continue;
                }
            }
            break;
        }
        let correction = target.distance_to(original);
        if !samples.valid || correction > CAP {
            return saved.rollback(sk);
        }
        samples.max_correction = m::max(samples.max_correction, correction);
        for _ in 0..8 {
            let a = sk.model.graph.get_world_position(shin);
            let h = samples.support(&mut sk.model.graph, a, 0.065);
            let mut knee_y = samples.plane(a, h) + 0.075;
            let force = stance == "prone" || (side == "R" && n(pose, "speed") < 0.1);
            let mut world_target = target;
            stance_leg(
                sk,
                side,
                &mut world_target,
                rotation,
                Some(knees[i]),
                Some(knee_y),
                force,
                Some(samples.world_normal),
            );
            sk.model.graph.update_matrix_world(root, true);
            let a = sk.model.graph.get_world_position(shin);
            let b = sk.model.graph.get_world_position(foot);
            let mut raise = 0.0;
            for t in [0.2, 0.4, 0.6, 0.8] {
                let p = a.lerp(b, t);
                let h = samples.support(&mut sk.model.graph, p, 0.055);
                let need = samples.plane(p, h) + 0.059 - p.dot(samples.world_normal);
                raise = m::max(raise, need / (1.0 - t));
            }
            let p = sk.model.graph.get_world_position(shin);
            let h = samples.support(&mut sk.model.graph, p, 0.065);
            raise = m::max(raise, samples.plane(p, h) + 0.075 - p.dot(samples.world_normal));
            if raise < 0.0001 {
                break;
            }
            knee_y += raise;
            // Source overwrites kneeY at the top of the next iteration, carrying this ineffective raise as-is.
            let _ = knee_y;
        }
        if !samples.valid {
            return saved.rollback(sk);
        }
        if sk.state.get("footContacts").is_none() {
            sk.state["footContacts"] = json!([{}, {}]);
        }
        let a = sk.model.graph.get_world_position(foot);
        let c = &mut sk.state["footContacts"][i];
        for (k, v) in [
            ("active", json!(true)),
            ("fitted", json!(true)),
            ("support", json!(lifts[i] < 0.02)),
            ("lift", json!(lifts[i])),
            ("x", json!(a.x)),
            ("y", json!(a.y)),
            ("z", json!(a.z)),
        ] {
            c[k] = v;
        }
    }
    if stance == "prone" && n(pose, "stanceT") == 1.0 && weapon.is_some() {
        for i in 0..2 {
            let side = if i == 1 { "R" } else { "L" };
            let upper = sk.bone(&format!("upperArm{side}"));
            let lower = sk.bone(&format!("forearm{side}"));
            let hand = sk.bone(&format!("hand{side}"));
            let mut a = sk.model.graph.get_world_position(hand);
            let mut hand_q = sk.model.graph.get_world_quaternion(hand);
            if i == 0 {
                let old_hand = a;
                let elbow = sk.model.graph.get_world_position(lower);
                let shoulder = sk.model.graph.get_world_position(upper);
                let elbow = samples.on_sphere(&mut sk.model.graph, shoulder, 0.3, elbow, 0.045, root_q);
                let mut p = old_hand.sub(elbow).set_length(0.27).add(elbow);
                if p.y < samples.support(&mut sk.model.graph, p, 0.04) + 0.045 / ny {
                    p = samples.on_sphere(&mut sk.model.graph, elbow, 0.27, p, 0.04, root_q);
                }
                if p.distance_to(old_hand) <= CAP {
                    let parent = sk.model.graph.get_world_quaternion(sk.model.graph[upper].parent().unwrap());
                    sk.model.graph[upper].set_quaternion(Quaternion::from_unit_vectors(
                        DOWN,
                        elbow.sub(shoulder).normalize().apply_quaternion(parent.invert()),
                    ));
                    sk.model.graph.update_world_matrix(upper, false, false);
                    let parent = sk.model.graph.get_world_quaternion(upper);
                    sk.model.graph[lower].set_quaternion(Quaternion::from_unit_vectors(
                        DOWN,
                        p.sub(elbow).normalize().apply_quaternion(parent.invert()),
                    ));
                    sk.model.graph.update_world_matrix(lower, false, false);
                    hand_q =
                        root_q.multiply(tilt).multiply(quat([-std::f64::consts::PI / 2.0, std::f64::consts::PI, 0.0]));
                    let parent = sk.model.graph.get_world_quaternion(lower);
                    sk.model.graph[hand].set_quaternion(parent.invert().multiply(hand_q));
                    sk.model.graph.update_matrix_world(root, true);
                    continue;
                }
                let mut p = Vector3::new(-0.1, 0.0, 0.12).apply_quaternion(root_q).add(a);
                let ground = samples.support(&mut sk.model.graph, p, 0.04);
                p.y = ground + 0.045 / ny;
                let mut delta = p.sub(a);
                if delta.length() > CAP {
                    delta = delta.set_length(CAP);
                }
                a = a.add(delta);
                let floor = samples.support(&mut sk.model.graph, a, 0.04) + 0.045 / ny;
                if a.y < floor {
                    a.y = floor;
                }
                hand_q = root_q.multiply(tilt).multiply(quat([-std::f64::consts::PI / 2.0, std::f64::consts::PI, 0.0]));
            }
            let target = a;
            for _ in 0..6 {
                let b = sk.model.graph.get_world_position(lower);
                let h = samples.support(&mut sk.model.graph, b, 0.045);
                let elbow_y = samples.plane(b, h) + 0.05;
                let a = sk.model.graph.get_world_position(upper);
                let d = target.sub(a);
                let length = clamp(d.length(), 0.08, 0.568);
                let d = d.normalize();
                let along = (0.3 * 0.3 - 0.27 * 0.27 + length * length) / (2.0 * length);
                let radius = m::max(0.0, 0.3 * 0.3 - along * along).sqrt();
                let p = sk.model.graph.get_world_position(lower);
                let pole = p.sub(a).add_scaled_vector(d, -along);
                let pole = pole.add_scaled_vector(d, -pole.dot(d)).normalize();
                let pole = floor_pole(
                    d,
                    pole,
                    a.dot(samples.world_normal) + d.dot(samples.world_normal) * along,
                    radius,
                    elbow_y,
                    true,
                    Some(samples.world_normal),
                );
                let joint = a.add_scaled_vector(d, along).add_scaled_vector(pole, radius);
                let parent = sk.model.graph.get_world_quaternion(sk.model.graph[upper].parent().unwrap());
                sk.model.graph[upper].set_quaternion(Quaternion::from_unit_vectors(
                    DOWN,
                    joint.sub(a).normalize().apply_quaternion(parent.invert()),
                ));
                sk.model.graph.update_world_matrix(upper, false, false);
                let parent = sk.model.graph.get_world_quaternion(upper);
                sk.model.graph[lower].set_quaternion(Quaternion::from_unit_vectors(
                    DOWN,
                    target.sub(joint).normalize().apply_quaternion(parent.invert()),
                ));
                sk.model.graph.update_world_matrix(lower, false, false);
                let parent = sk.model.graph.get_world_quaternion(lower);
                sk.model.graph[hand].set_quaternion(parent.invert().multiply(hand_q));
                sk.model.graph.update_matrix_world(root, true);
            }
        }
        if !samples.valid {
            return saved.rollback(sk);
        }
    }
    if !samples.valid {
        return saved.rollback(sk);
    }
    if sk.state.get("posture").is_some() {
        sk.state["posture"]["pelvis"] = value_q(sk.model.graph[pelvis].quaternion());
        sk.state["posturePos"] = value_v(sk.model.graph[pelvis].position);
        for name in ["thighL", "shinL", "footL", "thighR", "shinR", "footR"] {
            sk.state["posture"][name] = value_q(sk.model.graph[sk.bone(name)].quaternion());
        }
    }
    if stance == "prone" && n(pose, "stanceT") == 1.0 && sk.person.is_some() {
        let right = sk.person.as_ref().unwrap().grip_profiles[1].clone();
        figures.set_marine_grip_profiles(sk, Some("palm"), right.as_deref());
        sk.state["tpProfileKey"] = json!(format!("palm|{}", right.as_deref().unwrap_or("")));
    }
    sk.tmp["lowContactPublished"] = json!(true);
    sk.state["lowContact"] = json!({"active":true,"rotation":value_q(tilt),"correction":intercept+lift,"maxCorrection":samples.max_correction,"gradient":m::min(GRAD,gradient)});
    sk.update_matrices();
    true
}
