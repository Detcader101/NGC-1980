//! throwvm.js: the native camera-frame grenade drill and its authored display models.
use crate::viewmodel::{Arm, FittedHand, solve_arm};
use ngc_core::{
    jsmath as m,
    three::{Color, Euler, ObjId, Quaternion, Vector3},
};
use ngc_geo::{Material, MaterialKind, Model, primitives};
use serde_json::Value;
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn material(model: &mut Model, color: u32, flat: bool) -> String {
    model.add_material(Material {
        kind: MaterialKind::Lambert,
        color: Color::from_hex(color as f64),
        flat_shading: flat,
        ..Default::default()
    })
}
fn point(name: &str) -> (Vector3, [f64; 3]) {
    let (p, e) = match name {
        "pouch" => ([0.17, -0.46, -0.14], [0.3, 0.0, 0.5]),
        "front" => ([0.1, -0.19, -0.36], [0.25, 0.2, 0.15]),
        "cocked" => ([0.27, 0.1, 0.06], [-0.6, 0.35, 0.6]),
        "over" => ([0.16, 0.2, -0.32], [-1.4, 0.2, 0.3]),
        "out" => ([0.05, -0.1, -0.62], [-1.9, 0.1, 0.1]),
        "follow" => ([-0.05, -0.32, -0.42], [-1.2, 0.0, -0.3]),
        "lowBack" => ([0.2, -0.42, 0.04], [0.8, 0.2, 0.3]),
        "lowOut" => ([0.05, -0.12, -0.55], [-0.5, 0.0, 0.1]),
        "ring" => ([0.06, -0.15, -0.34], [0.4, -0.3, -0.5]),
        "pulled" => ([-0.2, -0.12, -0.38], [0.2, -0.4, -0.8]),
        _ => panic!("unknown throw pose {name}"),
    };
    (Vector3::new(p[0], p[1], p[2]), e)
}
fn pose(a: (Vector3, [f64; 3]), b: (Vector3, [f64; 3]), t: f64) -> (Vector3, Quaternion) {
    (
        a.0.lerp(b.0, t),
        Quaternion::from_euler(Euler::xyz(lerp(a.1[0], b.1[0], t), lerp(a.1[1], b.1[1], t), lerp(a.1[2], b.1[2], t))),
    )
}
fn hand(i: usize, p: Vector3, q: Quaternion, model: &mut Model, arms: &[Arm; 2], hands: &[FittedHand; 2]) {
    let a = &arms[i];
    model.graph[a.hand].position = p;
    model.graph[a.hand].set_quaternion(q);
    model.graph[a.hand].update_matrix();
    let wrist = hands[i].pose.wrist.apply_matrix4(&model.graph[a.hand].matrix);
    solve_arm(model, a, wrist, false);
}
/// Retain between calls. These handles refer to the same Model as the host's fitted arms.
#[derive(Clone, Debug)]
pub struct ThrowOverlay {
    pub held: ObjId,
    pub frag: ObjId,
    pub smoke: ObjId,
    pub smoke_top: ObjId,
    pub spoon: ObjId,
    pub ring: ObjId,
    pub ring_l: ObjId,
    pub fly_spoon: ObjId,
    pub k: f64,
    pub rel: Vector3,
    pub fly_velocity: Vector3,
    pub fly_spin: f64,
    pub fly_time: Option<f64>,
}
impl ThrowOverlay {
    pub fn new(model: &mut Model, arms: &[Arm; 2]) -> Self {
        Self::new_in(model, model.root, arms)
    }
    /// Source vm.root can be a child of the retained scene root.
    pub fn new_in(model: &mut Model, root: ObjId, arms: &[Arm; 2]) -> Self {
        let olive = material(model, 0x4d5636, true);
        let steel = material(model, 0x8a8a82, true);
        let yellow = material(model, 0xc8b45a, false);
        let frag = model.add_group(root, "");
        let mut geo = primitives::sphere_geometry(0.032, 10.0, 8.0);
        geo.scale(1.0, 1.1, 1.0);
        model.add_mesh(frag, "", geo, &olive);
        let band = model.add_mesh(
            frag,
            "",
            primitives::torus_geometry(0.032, 0.0025, 4.0, 16.0, std::f64::consts::TAU),
            &yellow,
        );
        model.graph[band].set_rotation(Euler::xyz(std::f64::consts::FRAC_PI_2, 0.0, 0.0));
        model.graph[band].position.y = 0.012;
        let fuse = model.add_mesh(frag, "", primitives::cylinder_geometry(0.009, 0.011, 0.024, 8.0), &steel);
        model.graph[fuse].position.y = 0.043;
        let smoke = model.add_group(root, "");
        let smoke_mat = material(model, 0x5c6448, true);
        model.add_mesh(smoke, "", primitives::cylinder_geometry(0.03, 0.03, 0.115, 12.0), &smoke_mat);
        let top_mat = material(model, 0x6aa056, false);
        let smoke_top = model.add_mesh(smoke, "", primitives::cylinder_geometry(0.0302, 0.0302, 0.018, 12.0), &top_mat);
        model.graph[smoke_top].position.y = 0.045;
        let fuse = model.add_mesh(smoke, "", primitives::cylinder_geometry(0.009, 0.011, 0.024, 8.0), &steel);
        model.graph[fuse].position.y = 0.069;
        let spoon = model.add_mesh(frag, "", primitives::box_geometry(0.012, 0.075, 0.004), &steel);
        model.graph[spoon].position = Vector3::new(0.0, 0.02, 0.034);
        model.graph[spoon].set_rotation(Euler::xyz(0.15, 0.0, 0.0));
        let ring = model.add_mesh(
            frag,
            "",
            primitives::torus_geometry(0.013, 0.0018, 4.0, 14.0, std::f64::consts::TAU),
            &steel,
        );
        model.graph[ring].position = Vector3::new(-0.014, 0.05, 0.0);
        let held = model.add_group(arms[1].hand, "");
        model.graph.add(held, frag);
        model.graph.add(held, smoke);
        model.graph[held].position = Vector3::new(0.0, 0.0, -0.022);
        model.graph[held].visible = false;
        let ring_l = model.add_mesh(arms[0].hand, "", model.scene.meshes[&ring].geometry.clone(), &steel);
        model.graph[ring_l].position = Vector3::new(0.0, 0.06, -0.02);
        model.graph[ring_l].visible = false;
        let fly_spoon = model.add_mesh(root, "", model.scene.meshes[&spoon].geometry.clone(), &steel);
        model.graph[fly_spoon].position = model.graph[spoon].position;
        let rotation = model.graph[spoon].rotation();
        model.graph[fly_spoon].set_rotation(rotation);
        model.graph[fly_spoon].visible = false;
        Self {
            held,
            frag,
            smoke,
            smoke_top,
            spoon,
            ring,
            ring_l,
            fly_spoon,
            k: 0.0,
            rel: Vector3::ZERO,
            fly_velocity: Vector3::ZERO,
            fly_spin: 0.0,
            fly_time: None,
        }
    }
    /// Same constructor with source UUID draws for fresh materials/geometries/objects; clones share geometry.
    pub fn new_counted_in(model: &mut Model, root: ObjId, arms: &[Arm; 2], random: &mut dyn FnMut() -> f64) -> Self {
        let before = model.materials.len();
        let overlay = Self::new_in(model, root, arms);
        let nodes = model.graph.subtree(overlay.held);
        let geometries = nodes.iter().filter(|id| model.scene.meshes.contains_key(id)).count();
        // Each Mesh.clone calls new Mesh() first: a discarded default geometry/material, then the cloned object.
        let constructors = nodes.len() + 2 + 2 * 2 + geometries + model.materials.len() - before;
        for _ in 0..constructors * 4 {
            random();
        }
        overlay
    }
    /// Runs after weapon posing. `time` is the host viewmodel's presentation clock (source vm.t).
    pub fn update(
        &mut self,
        dt: f64,
        st: Option<&Value>,
        lower: bool,
        time: f64,
        model: &mut Model,
        arms: &[Arm; 2],
        hands: &[FittedHand; 2],
        weapon: Option<ObjId>,
    ) {
        let want = st.is_some_and(|v| s(v, "phase") != "recover") || lower;
        self.k = clamp(self.k + if want { dt / 0.28 } else { -dt / 0.4 }, 0.0, 1.0);
        if let Some(st) = st.filter(|v| s(v, "phase") == "recover") {
            self.k = m::min(self.k, 1.0 - n(st, "p"));
        }
        if model.graph[self.fly_spoon].visible {
            self.fly_velocity.y -= 9.8 * dt;
            model.graph[self.fly_spoon].position =
                model.graph[self.fly_spoon].position.add_scaled_vector(self.fly_velocity, dt);
            let mut e = model.graph[self.fly_spoon].rotation();
            e.z += self.fly_spin * dt;
            model.graph[self.fly_spoon].set_rotation(e);
            if let Some(t) = self.fly_time.as_mut() {
                *t -= dt;
                if *t <= 0.0 {
                    model.graph[self.fly_spoon].visible = false;
                }
            }
        }
        if st.is_none() && self.k <= 0.0 {
            model.graph[self.held].visible = false;
            model.graph[self.ring_l].visible = false;
            return;
        }
        let k = smooth(self.k);
        if let Some(g) = weapon {
            model.graph[g].update_matrix();
            let m0 = model.graph[g].matrix;
            model.graph[g].position.x -= 0.1 * k;
            model.graph[g].position.y -= 0.24 * k;
            model.graph[g].position.z += 0.06 * k;
            model.graph[g].rotate_x(-0.8 * k);
            model.graph[g].rotate_y(0.5 * k);
            model.graph[g].rotate_z(0.6 * k);
            model.graph[g].update_matrix();
            model.graph.update_matrix_world(g, true);
            let md = model.graph[g].matrix.multiply(&m0.invert());
            for i in 0..2 {
                model.graph[arms[i].hand].update_matrix();
                let mh = md.multiply(&model.graph[arms[i].hand].matrix);
                let (p, q, _) = mh.decompose();
                hand(i, p, q, model, arms, hands);
            }
        }
        let Some(st) = st else {
            model.graph[self.held].visible = false;
            model.graph[self.ring_l].visible = false;
            return;
        };
        let phase = s(st, "phase");
        let p = n(st, "p");
        let under = st["under"] == true;
        model.graph[self.frag].visible = st["kind"] == "frag";
        model.graph[self.smoke].visible = st["kind"] == "smoke";
        model.graph[self.held].visible = phase != "recover" && !(phase == "throw" && p > 0.5);
        if st["kind"] == "smoke" && st["smokeCol"].is_array() {
            let c = &st["smokeCol"];
            let key = model.scene.meshes[&self.smoke_top].material.clone();
            model.material_mut(&key).unwrap().color =
                Color::rgb(c[0].as_f64().unwrap(), c[1].as_f64().unwrap(), c[2].as_f64().unwrap());
        }
        model.graph[self.spoon].visible = phase != "cook" && !(phase == "throw" && p > 0.5 && st["cooked"] == true);
        model.graph[self.ring].visible = phase == "draw" || (phase == "pin" && p < 0.55);
        model.graph[self.ring_l].visible = (phase == "pin" && p >= 0.55) || phase == "ready" || phase == "cook";
        let (hp, hq) = match phase {
            "draw" if p < 0.5 => pose((Vector3::new(0.12, -0.2, -0.3), [0.0; 3]), point("pouch"), smooth(p / 0.5)),
            "draw" => pose(point("pouch"), point("front"), smooth((p - 0.5) / 0.5)),
            "pin" => pose(point("front"), point("front"), 0.0),
            "ready" | "cook" => {
                let (mut p, q) = pose(
                    point("front"),
                    point(if under { "lowBack" } else { "cocked" }),
                    smooth(clamp(p * 3.0, 0.0, 1.0)),
                );
                if phase == "cook" {
                    p.y += m::sin(time * 40.0) * 0.002;
                }
                (p, q)
            }
            "throw" if under => pose(point("lowBack"), point("lowOut"), smooth(p)),
            "throw" if p < 0.45 => pose(point("cocked"), point("over"), smooth(p / 0.45)),
            "throw" if p < 0.7 => pose(point("over"), point("out"), smooth((p - 0.45) / 0.25)),
            "throw" => pose(point("out"), point("follow"), smooth((p - 0.7) / 0.3)),
            _ => pose(point("follow"), point("follow"), 0.0),
        };
        hand(1, hp, hq, model, arms, hands);
        if phase == "pin" {
            let (p, q) = if p < 0.55 {
                pose((Vector3::new(-0.1, -0.25, -0.28), [0.0; 3]), point("ring"), smooth(p / 0.55))
            } else {
                pose(point("ring"), point("pulled"), smooth((p - 0.55) / 0.45))
            };
            hand(0, p, q, model, arms, hands);
        } else if matches!(phase, "ready" | "cook" | "throw") {
            let (p, q) = pose(
                point("pulled"),
                (Vector3::new(-0.12, -0.02, -0.5), [0.1, -0.2, -0.3]),
                if phase == "throw" {
                    smooth(m::min(1.0, p * 2.0)) * 0.5 + 0.5
                } else {
                    smooth(clamp(p * 2.0, 0.0, 1.0))
                },
            );
            hand(0, p, q, model, arms, hands);
        }
        self.rel = model.graph.get_world_position(self.held);
    }
    pub fn spoon(&mut self, model: &mut Model, arms: &[Arm; 2]) {
        model.graph.update_matrix_world(arms[1].hand, true);
        let p = model.graph.get_world_position(self.spoon);
        model.graph[self.fly_spoon].position = p;
        model.graph[self.fly_spoon].visible = true;
        self.fly_velocity = Vector3::new(0.6, 1.4, 0.4);
        self.fly_spin = 22.0;
        self.fly_time = Some(0.9);
    }
}
