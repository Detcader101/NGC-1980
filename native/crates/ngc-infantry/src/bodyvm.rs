//! bodyvm.js's FIG body overlay, operating on the host's retained fitted rig.
use crate::viewmodel::{Arm, FittedHand, solve_arm};
use ngc_core::{
    jsmath as m,
    three::{Color, Euler, ObjId, Quaternion, Vector3},
};
use ngc_geo::{Material, MaterialKind, Model, primitives::box_geometry};
use serde_json::{Value, json};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn fingers(i: usize, open: f64, weight: f64, model: &mut Model, hands: &mut [FittedHand; 2]) {
    let h = &mut hands[i];
    h.set_pose(model, lerp(h.pose.open, open, weight), lerp(h.pose.index, open, weight));
}
fn put(
    i: usize,
    p: Vector3,
    e: Euler,
    pitch: f64,
    weight: f64,
    model: &mut Model,
    arms: &mut [Arm; 2],
    hands: &[FittedHand; 2],
) {
    let turn = Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), -pitch);
    let mut p = p.apply_axis_angle(Vector3::new(1.0, 0.0, 0.0), -pitch);
    let mut q = Quaternion::from_euler(e).premultiply(turn);
    let a = &mut arms[i];
    if weight < 1.0 {
        p = model.graph[a.hand].position.lerp(p, weight);
        q = model.graph[a.hand].quaternion().slerp(q, weight);
    }
    model.graph[a.hand].position = p;
    model.graph[a.hand].set_quaternion(q);
    model.graph[a.hand].update_matrix();
    let shoulder = a.shoulder;
    let pole = a.pole;
    a.shoulder = a.shoulder.apply_axis_angle(Vector3::new(1.0, 0.0, 0.0), -pitch);
    a.shoulder = model.graph[a.upper].position.lerp(a.shoulder, weight);
    a.pole = a.pole.apply_axis_angle(Vector3::new(1.0, 0.0, 0.0), -pitch * weight);
    let wrist = hands[i].pose.wrist.apply_matrix4(&model.graph[a.hand].matrix);
    solve_arm(model, a, wrist, true);
    a.shoulder = shoulder;
    a.pole = pole;
}
/// Retain between calls; `last` carries the final body frame through the exit blend.
/// Invoke after weapon/throw posing, on the same live model/arm/hand handles.
#[derive(Clone, Debug)]
pub struct BodyOverlay {
    pub k: f64,
    pub mode: Option<String>,
    pub t: f64,
    pub swim_ph: f64,
    pub scull_ph: f64,
    pub last: Value,
    pub pad: ObjId,
}
impl BodyOverlay {
    pub fn new(model: &mut Model, right_hand: ObjId) -> Self {
        let mat = model.add_material(Material {
            kind: MaterialKind::Lambert,
            color: Color::from_hex(0x6b6a48 as f64),
            flat_shading: true,
            ..Default::default()
        });
        let pad = model.add_mesh(right_hand, "", box_geometry(0.075, 0.03, 0.1), &mat);
        model.graph[pad].position = Vector3::new(-0.02, 0.0, -0.04);
        model.graph[pad].visible = false;
        Self {
            k: 0.0,
            mode: None,
            t: 0.0,
            swim_ph: 0.0,
            scull_ph: 0.0,
            last: json!({"mode":null,"pitch":0,"climbY":0,"speed":0,"region":"legL","item":null}),
            pad,
        }
    }
    /// Source box geometry, fresh material and pad mesh consume the caller's global stream.
    pub fn new_counted(model: &mut Model, right_hand: ObjId, random: &mut dyn FnMut() -> f64) -> Self {
        let materials = model.materials.len();
        let meshes = model.scene.meshes.len();
        let overlay = Self::new(model, right_hand);
        let constructors = model.materials.len() - materials + (model.scene.meshes.len() - meshes) * 2;
        for _ in 0..constructors * 4 {
            random();
        }
        overlay
    }
    pub fn update(
        &mut self,
        dt: f64,
        st: Option<&Value>,
        model: &mut Model,
        arms: &mut [Arm; 2],
        hands: &mut [FittedHand; 2],
        weapon: Option<ObjId>,
    ) {
        self.t += dt;
        if let Some(st) = st {
            self.last["mode"] = st.get("mode").cloned().unwrap_or(Value::Null);
            for key in ["pitch", "climbY", "speed"] {
                self.last[key] = json!(n(st, key));
            }
            self.last["region"] = json!(if s(st, "region").is_empty() { "legL" } else { s(st, "region") });
            if let Some(item) = st.get("item") {
                self.last["item"] = item.clone();
            } else {
                self.last.as_object_mut().unwrap().remove("item");
            }
        }
        let pose = st.unwrap_or(&self.last);
        self.k = clamp(self.k + if st.is_some() { dt / 0.25 } else { -dt / 0.3 }, 0.0, 1.0);
        if let Some(st) = st {
            self.mode = st["mode"].as_str().map(str::to_owned);
        }
        let mode = self.mode.as_deref().unwrap_or("");
        if let Some(g) = weapon {
            model.graph[g].visible = !(self.k > 0.5 && (mode == "ladder" || mode == "swim"));
        }
        if self.k <= 0.0 {
            self.mode = None;
            model.graph[self.pad].visible = false;
            return;
        }
        for hand in hands.iter_mut() {
            hand.set_rail(model, 0.0);
        }
        let weight = smooth(self.k);
        let pitch = n(pose, "pitch");
        model.graph[self.pad].visible = false;
        if mode == "ladder" {
            let y = n(pose, "climbY");
            for (i, side, off) in [(0, -1.0, 0.0), (1, 1.0, 0.5)] {
                let u = y / 0.6 + off;
                let u = u - u.floor();
                let hy = if u < 0.6 {
                    0.08 - u * 0.6
                } else {
                    0.08 - 0.6 * 0.6 + smooth((u - 0.6) / (1.0 - 0.6)) * 0.6 * 0.6
                };
                let reach = if u < 0.6 { 0.0 } else { m::sin(std::f64::consts::PI * (u - 0.6) / (1.0 - 0.6)) };
                hands[i].set_rail(model, weight * (1.0 - reach));
                fingers(i, 0.72 * reach, weight, model, hands);
                put(
                    i,
                    Vector3::new(side * (0.17 - 0.03 * reach), hy, -0.42 + 0.06 * reach),
                    Euler::xyz(0.1, 0.0, side * 0.08),
                    pitch,
                    weight,
                    model,
                    arms,
                    hands,
                );
            }
        } else if mode == "swim" {
            let speed = n(pose, "speed");
            let rate = 0.55 + 0.5 * clamp(speed / 0.9, 0.0, 1.0);
            if st.is_some() {
                self.swim_ph = (self.swim_ph + dt * rate) % 1.0;
                self.scull_ph = (self.scull_ph + dt * rate * 1.6) % 1.0;
            }
            let ph = self.swim_ph;
            for (i, side) in [(0, -1.0), (1, 1.0)] {
                let (x, y, z);
                let mut rz = side * -1.3;
                if speed > 0.15 {
                    if ph < 0.35 {
                        let t = smooth(ph / 0.35);
                        x = side * lerp(0.08, 0.06, t);
                        y = lerp(-0.26, -0.2, t);
                        z = lerp(-0.28, -0.62, t);
                    } else if ph < 0.7 {
                        let t = smooth((ph - 0.35) / 0.35);
                        x = side * lerp(0.06, 0.42, t);
                        y = lerp(-0.2, -0.3, t);
                        z = lerp(-0.62, -0.38, t);
                        rz = side * -lerp(1.3, 0.4, t);
                    } else {
                        let t = smooth((ph - 0.7) / 0.3);
                        x = side * lerp(0.42, 0.08, t);
                        y = lerp(-0.3, -0.26, t);
                        z = lerp(-0.38, -0.28, t);
                        rz = side * -lerp(0.4, 1.3, t);
                    }
                } else {
                    let a = self.scull_ph * std::f64::consts::PI * 2.0;
                    x = side * (0.26 + 0.07 * m::cos(a));
                    y = -0.36 + 0.03 * m::sin(a * 2.0);
                    z = -0.36 + 0.06 * m::sin(a);
                }
                fingers(i, 0.88, weight, model, hands);
                put(i, Vector3::new(x, y, z), Euler::xyz(-0.2, 0.0, rz), pitch, weight, model, arms, hands);
            }
        } else if mode == "aid" {
            let region = s(pose, "region");
            let region = if region.is_empty() { "legL" } else { region };
            let work = m::sin(self.t * 5.5) * 0.012;
            let at = if region.starts_with("leg") {
                [if region == "legL" { -0.13 } else { 0.13 }, -0.5, -0.42]
            } else {
                match region {
                    "armL" => [-0.2, -0.42, -0.3],
                    "armR" => [0.22, -0.42, -0.26],
                    "head" => [0.02, -0.12, -0.22],
                    "stomach" => [0.0, -0.58, -0.22],
                    _ => [0.02, -0.38, -0.2],
                }
            };
            let pk = match region {
                "armL" => Some(1),
                "armR" => Some(0),
                _ => None,
            };
            for (i, side) in [(0, -1.0), (1, 1.0)] {
                fingers(i, if pk.is_some_and(|j| i != j) { 0.55 } else { 0.32 + work * 2.0 }, weight, model, hands);
                if pk.is_some_and(|j| i != j) {
                    put(
                        i,
                        Vector3::new(at[0] + side * 0.02, at[1] + 0.02, at[2] + 0.06),
                        Euler::xyz(0.4, 0.0, side * 0.3),
                        pitch,
                        weight,
                        model,
                        arms,
                        hands,
                    );
                    continue;
                }
                put(
                    i,
                    Vector3::new(
                        at[0] + side * if pk.is_some() { 0.0 } else { 0.07 } + work * side,
                        at[1] + 0.07 + work,
                        at[2] + 0.02,
                    ),
                    Euler::xyz(-0.55, 0.0, side * 1.5),
                    pitch,
                    weight,
                    model,
                    arms,
                    hands,
                );
            }
            model.graph[self.pad].visible = st.is_some_and(|v| matches!(s(v, "item"), "dress" | "seal" | "pack"));
        }
    }
}
