//! rotary/figures.js default FIG crowd models, with the lazy fitted seated Marine.
use crate::{figgeo, humanfig::HumanFigures, meshkit, soldiermodel};
use ngc_core::{
    jsmath as m,
    three::{Color, Euler, ObjId, Quaternion, Vector3},
};
use ngc_geo::{BufferAttribute, BufferGeometry, Model, Side};
use serde_json::json;
#[path = "figures/geometry.rs"]
mod geometry;
mod native_equipment;
pub use native_equipment::{CrowdEquipment, CrowdWeapon, EquipmentError, EquipmentProfile};
mod ground;
pub use ground::{GroundError, GroundPose, GroundProfile};
pub struct FigureGeometry {
    pub source_uuid_draws: u64,
    pub heads: Vec<BufferGeometry>,
    pub thigh: BufferGeometry,
    pub shin: BufferGeometry,
    pub arms: BufferGeometry,
    pub hip: f64,
    pub shoulder: f64,
    pub leg_y: f64,
    pub marine: bool,
}
#[derive(Default)]
pub struct FigureLibrary {
    pub marine: Option<FigureGeometry>,
    pub machine: Option<FigureGeometry>,
    machine_material: bool,
    native_equipment: std::collections::VecDeque<((usize, u64), native_equipment::EquipmentBake)>,
    native_rifle: Option<native_equipment::RifleBake>,
}
pub struct Figure {
    pub model: Model,
    pub body: ObjId,
    pub upper: ObjId,
    pub legs: [(ObjId, ObjId); 2],
    pub arms: ObjId,
    pub seated: Option<ObjId>,
    pub variant: usize,
    pub seated_seed: usize,
    pub marine: bool,
    /// Present only for the explicitly selected native fixed-equipment build.
    pub equipment: Option<CrowdEquipment>,
    ground: Option<[GroundPose; 2]>,
}
impl FigureLibrary {
    /// Source constructor with optional choices and the caller's shared global stream.
    /// Keep one library and HumanFigures for the lifetime of the JS module caches.
    pub fn build_counted(
        &mut self,
        marine: bool,
        variant: Option<usize>,
        scale: Option<f64>,
        figures: &mut HumanFigures,
        random: &mut dyn FnMut() -> f64,
    ) -> Figure {
        let before = figures.source_uuid_draws;
        let mut f = if marine {
            self.build_marine(variant.unwrap_or(0), 1.0, figures)
        } else {
            let cold = self.machine.is_none();
            let material = !self.machine_material;
            let f = self.build_machine(1.0);
            if cold {
                figures.source_uuid_draws += self.machine.as_ref().unwrap().source_uuid_draws;
            }
            // vcMat is called after the root Group and before the variant choice.
            consume(random, figures.source_uuid_draws - before + 4 + if material { 4 } else { 0 });
            f
        };
        if marine {
            consume(random, figures.source_uuid_draws - before + 4);
            let chosen = variant.unwrap_or_else(|| (random() * 99.0).floor() as usize);
            f.variant = chosen;
            f.seated_seed = variant.unwrap_or(1);
            f.model.scene.meshes.get_mut(&f.upper).unwrap().geometry =
                self.marine.as_ref().unwrap().heads[chosen % 4].clone();
        }
        // Every remaining source Group/Mesh consumes its UUID before the optional scale draw.
        consume(random, (f.model.graph.subtree(f.model.root).len() as u64 - 1) * 4);
        let scale = scale.unwrap_or_else(|| 0.95 + random() * 0.1);
        f.model.graph[f.model.root].scale = Vector3::splat(scale);
        f
    }
    /// Explicit variant/scale are the source opts supplied by vehicle hosts. Global draw accounting is separate.
    pub fn build_marine(&mut self, variant: usize, scale: f64, figures: &mut HumanFigures) -> Figure {
        if self.marine.is_none() {
            let g = geometry::marine(figures);
            figures.source_uuid_draws += g.source_uuid_draws;
            figures.note_source_material(&figgeo::fig_material("erdl", 2.0, 0xc79a77, Side::Front).key);
            self.marine = Some(g);
        }
        build(self.marine.as_ref().unwrap(), variant, scale)
    }
    pub fn build_machine(&mut self, scale: f64) -> Figure {
        if self.machine.is_none() {
            self.machine = Some(geometry::machine());
        }
        self.machine_material = true;
        build(self.machine.as_ref().unwrap(), 0, scale)
    }
}
fn consume(random: &mut dyn FnMut() -> f64, draws: u64) {
    for _ in 0..draws {
        random();
    }
}
fn build(g: &FigureGeometry, variant: usize, scale: f64) -> Figure {
    let mut model = Model::new();
    let material = if g.marine {
        figgeo::material_key(&mut model, "erdl", 2.0, 0xc79a77, Side::Front)
    } else {
        let mut m = meshkit::fig_mat("fabric", &json!({"roughness":0.85}));
        m.key = "figures.vcMat".into();
        model.add_material(m)
    };
    let root = model.root;
    let body = model.add_group(root, "");
    let upper = model.add_mesh(body, "", g.heads[variant % g.heads.len()].clone(), &material);
    let legs = [-1.0, 1.0].map(|s| {
        let hip = model.add_group(body, "");
        model.graph[hip].position = Vector3::new(s * g.hip, g.leg_y, 0.0);
        model.add_mesh(hip, "", g.thigh.clone(), &material);
        let knee = model.add_group(hip, "");
        model.graph[knee].position.y = -(g.leg_y / 2.0 - 0.02);
        model.add_mesh(knee, "", g.shin.clone(), &material);
        (hip, knee)
    });
    let arms = model.add_group(body, "");
    model.graph[arms].position.y = g.shoulder;
    model.add_mesh(arms, "", g.arms.clone(), &material);
    model.graph[root].scale = Vector3::splat(scale);
    let mut figure = Figure {
        model,
        body,
        upper,
        legs,
        arms,
        seated: None,
        variant,
        seated_seed: variant,
        marine: g.marine,
        equipment: None,
        ground: None,
    };
    figure.pose_lite("stand", 0.0);
    figure
}
impl Figure {
    /// First seat builds the source full rig; warm pose changes allocate nothing.
    /// Suitable for Squads::squad_seat: forward the same global Dice through this callback.
    pub fn pose_counted(
        &mut self,
        state: &str,
        phase: f64,
        figures: &mut HumanFigures,
        random: &mut dyn FnMut() -> f64,
    ) {
        let before = figures.source_uuid_draws;
        let objects = self.model.graph.subtree(self.model.root).len();
        let skins = self.model.skins.len();
        self.pose(state, phase, figures);
        consume(
            random,
            figures.source_uuid_draws - before
                + 4 * ((self.model.graph.subtree(self.model.root).len() - objects + self.model.skins.len() - skins)
                    as u64),
        );
    }
    pub fn pose_lite(&mut self, state: &str, ph: f64) {
        if let Some(poses) = &self.ground {
            for p in poses {
                self.model.graph[p.root].visible = false;
            }
            self.model.graph[self.body].visible = true;
        }
        let g = &mut self.model.graph;
        let sn = m::sin(ph);
        for id in [self.body, self.arms, self.legs[0].0, self.legs[0].1, self.legs[1].0, self.legs[1].1] {
            g[id].set_rotation(Euler::xyz(0.0, 0.0, 0.0));
        }
        g[self.body].position = Vector3::ZERO;
        let mut rot = |id: ObjId, x: f64, z: f64| {
            g[id].set_rotation(Euler::xyz(x, 0.0, z));
        };
        match state {
            "run" | "walk" => {
                let a = if state == "run" { 0.75 } else { 0.4 };
                rot(self.legs[0].0, sn * a, 0.0);
                rot(self.legs[1].0, -sn * a, 0.0);
                rot(self.legs[0].1, -m::max(0.0, -m::cos(ph)) * a * 1.4, 0.0);
                rot(self.legs[1].1, -m::max(0.0, m::cos(ph)) * a * 1.4, 0.0);
                rot(self.body, if state == "run" { -0.25 } else { -0.06 }, 0.0);
                rot(self.arms, 0.1 + sn * 0.05, 0.0);
                g[self.body].position.y = m::cos(ph).abs() * if state == "run" { 0.06 } else { 0.02 };
            }
            "kneel" | "aim" => {
                rot(self.legs[0].0, 1.45, 0.0);
                rot(self.legs[0].1, -1.45, 0.0);
                rot(self.legs[1].0, -0.15, 0.0);
                rot(self.legs[1].1, -1.5, 0.0);
                rot(self.body, 0.05, 0.0);
                rot(self.arms, if state == "aim" { 0.42 } else { 0.15 }, 0.0);
                g[self.body].position.y = -0.47;
            }
            "seated" => {
                for (hip, knee) in self.legs {
                    rot(hip, 1.5, 0.0);
                    rot(knee, -1.5, 0.0);
                }
                g[self.body].position.y = -0.45;
            }
            "prone" => {
                rot(self.body, -1.5, 0.0);
                rot(self.legs[0].0, 0.0, -0.14);
                rot(self.legs[1].0, 0.0, 0.14);
                rot(self.arms, 0.18, 0.0);
                g[self.body].position.y = 0.15;
                g[self.body].position.z = 0.68;
            }
            "fall" | "dead" => {
                let k = if state == "dead" { 1.0 } else { m::min(1.0, ph) };
                rot(self.body, k * 1.5, 0.0);
                rot(self.legs[0].0, -0.3 * k, 0.0);
                rot(self.legs[1].0, 0.2 * k, 0.0);
                rot(self.arms, -0.6 * k, 0.0);
                g[self.body].position.y = 0.12 * k;
                g[self.body].position.z = k * 0.9;
            }
            _ => {
                rot(self.arms, 0.05, 0.0);
            }
        }
    }
    pub fn pose(&mut self, state: &str, phase: f64, figures: &mut HumanFigures) {
        self.pose_lite(state, phase);
        if self.marine {
            let sitting = state == "seated";
            self.model.graph[self.body].visible = !sitting;
            if sitting && self.seated.is_none() {
                let parent = self.model.root;
                let model = std::mem::take(&mut self.model);
                let mut sk = soldiermodel::build_marine_in(
                    model,
                    Some(parent),
                    &json!({"seed":self.seated_seed,"detail":"low","variation":false,"pack":false,"weapon":"M16A1"}),
                    figures,
                );
                soldiermodel::pose_initial_seat(&mut sk, figures);
                self.seated = Some(sk.bone("root"));
                self.model = sk.model;
            }
            if let Some(root) = self.seated {
                self.model.graph[root].visible = sitting;
            }
        }
    }
}
