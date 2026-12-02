use super::{math::*, *};
use crate::locomotion::{GaitFoot, gait_foot, step_length};
use ngc_core::{
    jsmath as m,
    three::{Quaternion, Vector3},
};
pub(super) struct Feet {
    pub targets: [Vector3; 2],
    samples: [GaitFoot; 2],
    tilts: [Quaternion; 2],
    forward: f64,
    right: f64,
}
impl Feet {
    pub fn new(p: &Value) -> Self {
        let speed = n(p, "speed");
        let stride = p["stepLength"].as_f64().unwrap_or_else(|| step_length(speed, "stand"));
        let direction = m::hypot(&[n(p, "moveF"), n(p, "moveR")]);
        let forward = if direction > 0.01 { n(p, "moveF") / direction } else { 1.0 };
        let right = if direction > 0.01 { n(p, "moveR") / direction } else { 0.0 };
        let samples =
            [gait_foot(n(p, "gaitPhase"), speed, 0.0, stride), gait_foot(n(p, "gaitPhase"), speed, 1.0, stride)];
        let mut targets = [Vector3::ZERO; 2];
        for i in 0..2 {
            let f = samples[i];
            targets[i] = Vector3::new(
                (if i == 1 { 1.0 } else { -1.0 }) * 0.095 + right * f.along,
                0.075 + f.lift + 0.18 * m::sin(f.pitch * forward).abs(),
                -forward * f.along,
            );
        }
        Self { targets, samples, tilts: [Quaternion::IDENTITY; 2], forward, right }
    }
    fn terrain(&mut self, sk: &mut Skeleton, i: usize, sample: &mut Option<&mut dyn FnMut(f64, f64) -> f64>) -> bool {
        self.tilts[i] = Quaternion::IDENTITY;
        let Some(sample) = sample.as_mut() else { return false };
        let root = sk.bone("root");
        let g = &mut sk.model.graph;
        let target = &mut self.targets[i];
        let mut terrain = false;
        let mut heights = [0.0; 5];
        for (j, height) in heights.iter_mut().enumerate() {
            let probe = Vector3::new(
                target.x
                    + if j == 1 {
                        0.06
                    } else if j == 2 {
                        -0.06
                    } else {
                        0.0
                    },
                0.0,
                target.z
                    + if j == 3 {
                        0.1
                    } else if j == 4 {
                        -0.1
                    } else {
                        0.0
                    },
            );
            let mut probe = g.local_to_world(root, probe);
            let h = sample(probe.x, probe.z);
            if !h.is_finite() {
                return false;
            }
            probe.y = h;
            let probe = g.world_to_local(root, probe);
            if probe.y.abs() > 0.32 {
                return false;
            }
            *height = probe.y;
            terrain |= probe.y.abs() >= 1e-7;
        }
        let mut gx = (heights[1] - heights[2]) / 0.12;
        let mut gz = (heights[3] - heights[4]) / 0.2;
        let slope = m::hypot(&[gx, gz]);
        if slope > 0.75 {
            gx *= 0.75 / slope;
            gz *= 0.75 / slope;
        }
        self.tilts[i] =
            Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), Vector3::new(-gx, 1.0, -gz).normalize());
        let rotation = self.tilts[i].multiply(quat([self.samples[i].pitch * self.forward, self.right * 0.18, 0.0]));
        let mut ankle_y = f64::NEG_INFINITY;
        for x in [-0.054, 0.054] {
            for z in [-0.189, 0.069] {
                let offset = Vector3::new(x, -0.071, z).apply_quaternion(rotation);
                let mut probe = g.local_to_world(root, Vector3::new(target.x + offset.x, 0.0, target.z + offset.z));
                let h = sample(probe.x, probe.z);
                if !h.is_finite() {
                    self.tilts[i] = Quaternion::IDENTITY;
                    return false;
                }
                probe.y = h;
                let probe = g.world_to_local(root, probe);
                if probe.y.abs() > 0.32 {
                    self.tilts[i] = Quaternion::IDENTITY;
                    return false;
                }
                terrain |= probe.y.abs() >= 1e-7;
                ankle_y = m::max(ankle_y, probe.y - offset.y);
            }
        }
        if !terrain {
            return false;
        }
        target.y = ankle_y + 0.004 + self.samples[i].lift;
        true
    }
    pub fn ground(
        &mut self,
        sk: &mut Skeleton,
        weight: f64,
        sample: &mut Option<&mut dyn FnMut(f64, f64) -> f64>,
    ) -> bool {
        if weight < 0.001 {
            return false;
        }
        let pelvis = sk.bone("pelvis");
        let root = sk.bone("root");
        let mut pelvis_y = sk.model.graph[pelvis].position.y;
        let mut terrain = false;
        let contacts = sample.is_some();
        if contacts && sk.state.get("footContacts").is_none() {
            sk.state["footContacts"] = json!([{}, {}]);
        }
        sk.model.graph.update_matrix_world(root, true);
        for i in 0..2 {
            let fitted = self.terrain(sk, i, sample);
            terrain |= fitted;
            if contacts {
                let c = &mut sk.state["footContacts"][i];
                c["active"] = json!(true);
                c["fitted"] = json!(fitted);
                c["support"] = json!(self.samples[i].support);
                c["lift"] = json!(self.samples[i].lift);
            }
            let thigh = sk.bone(if i == 1 { "thighR" } else { "thighL" });
            let hip = sk.model.graph.get_world_position(thigh);
            let hip = sk.model.graph.world_to_local(root, hip);
            let dx = hip.x - self.targets[i].x;
            let dz = hip.z - self.targets[i].z;
            let height = m::max(0.25, 0.854 * 0.854 - dx * dx - dz * dz).sqrt();
            pelvis_y = m::min(pelvis_y, sk.model.graph[pelvis].position.y + self.targets[i].y + height - hip.y);
        }
        sk.model.graph[pelvis].position.y += (pelvis_y - sk.model.graph[pelvis].position.y) * weight;
        sk.model.graph.update_matrix_world(root, true);
        let root_q = sk.model.graph.get_world_quaternion(root);
        for i in 0..2 {
            let side = if i == 1 { "R" } else { "L" };
            let up = sk.bone(&format!("thigh{side}"));
            let lower = sk.bone(&format!("shin{side}"));
            let foot = sk.bone(&format!("foot{side}"));
            let g = &mut sk.model.graph;
            let target = g.local_to_world(root, self.targets[i]);
            self.targets[i] = target;
            if contacts {
                let c = &mut sk.state["footContacts"][i];
                c["x"] = json!(target.x);
                c["y"] = json!(target.y);
                c["z"] = json!(target.z);
            }
            let hip = g.get_world_position(up);
            let dir = target.sub(hip);
            let length = clamp(dir.length(), 0.08, 0.44 + 0.42 - 0.002);
            let dir = dir.normalize();
            let along = (0.44 * 0.44 - 0.42 * 0.42 + length * length) / (2.0 * length);
            let height = m::max(0.0, 0.44 * 0.44 - along * along).sqrt();
            let pole = Vector3::new(if i == 1 { 0.15 } else { -0.15 }, 0.0, -1.0).apply_quaternion(root_q);
            let pole = pole.add_scaled_vector(dir, -pole.dot(dir)).normalize();
            let knee = hip.add_scaled_vector(dir, along).add_scaled_vector(pole, height);
            let before = g[up].quaternion();
            let parent = g.get_world_quaternion(g[up].parent().unwrap());
            let down = Vector3::new(0.0, -1.0, 0.0);
            g[up].set_quaternion(
                Quaternion::from_unit_vectors(down, knee.sub(hip).normalize().apply_quaternion(parent.invert()))
                    .slerp(before, 1.0 - weight),
            );
            g.update_world_matrix(up, false, false);
            let before = g[lower].quaternion();
            let parent = g.get_world_quaternion(up);
            g[lower].set_quaternion(
                Quaternion::from_unit_vectors(down, target.sub(knee).normalize().apply_quaternion(parent.invert()))
                    .slerp(before, 1.0 - weight),
            );
            g.update_world_matrix(lower, false, false);
            let before = g[foot].quaternion();
            let parent = g.get_world_quaternion(lower);
            g[foot].set_quaternion(
                parent
                    .invert()
                    .multiply(root_q)
                    .multiply(self.tilts[i])
                    .multiply(quat([self.samples[i].pitch * self.forward, self.right * 0.18, 0.0]))
                    .slerp(before, 1.0 - weight),
            );
        }
        terrain
    }
}
