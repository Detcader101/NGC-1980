//! Full retained FIG viewmodel model/item/effect host. The application owns camera and device rendering.
use super::{ActionState, Arm, EventQueue, FittedHand, HandSurfaces, PlacementState, ViewEvent};
use crate::{
    figgeo,
    humanfig::HumanFigures,
    weaponmodels::{self, WeaponParts},
};
use ngc_core::{
    jsmath as m,
    three::{Color, Euler, ObjId, Vector3},
};
use ngc_geo::{Blending, Material, MaterialKind, Model, Side, primitives::plane_geometry};
use serde_json::json;

/// Retain once per source viewmodel module lifetime, including across destroyed/recreated players.
#[derive(Default)]
pub struct ViewLibrary {
    pub surfaces: HandSurfaces,
}
#[derive(Clone, Debug)]
pub struct Brass {
    pub allocation: u64,
    pub mesh: ObjId,
    pub fit: String,
    pub velocity: Vector3,
    pub spin: f64,
    pub time: f64,
}
/// View-space transforms, actual geometries/materials and persistent caches.
/// Render only descendants of model.root; detached cached weapons/cases remain in the model's object arena.
pub struct Viewmodel {
    pub sight_profile: super::SightProfile,
    pub model: Model,
    pub root: ObjId,
    pub arms: [Arm; 2],
    pub hands: [FittedHand; 2],
    pub motion: PlacementState,
    pub action: ActionState,
    pub events: EventQueue,
    pub key: Option<String>,
    pub cls: String,
    pub hand_mag: ObjId,
    pub hand_magazine: Option<ObjId>,
    pub hand_round: Option<ObjId>,
    pub flash: ObjId,
    pub weapons: Vec<(String, WeaponParts)>,
    pub magazines: Vec<(String, ObjId)>,
    pub rounds: Vec<(String, ObjId)>,
    pub brass: Vec<Brass>,
    pub brass_pool: Vec<(String, Vec<Brass>)>,
    pub brass_allocated: u64,
    pub law_lines: Option<Vec<[f64; 2]>>,
    pub active: Option<usize>,
}
fn consume(random: &mut dyn FnMut() -> f64, n: u64) {
    for _ in 0..n {
        random();
    }
}
fn note(figures: &mut HumanFigures, key: &str) -> u64 {
    let before = figures.source_uuid_draws;
    figures.note_source_material(key);
    figures.source_uuid_draws - before
}
fn hand_material(figures: &mut HumanFigures) -> u64 {
    note(figures, &figgeo::fig_material("erdl", 1.0, 0xc69a78, Side::Front).key)
}
fn hand_draws(hands: &[FittedHand; 2], library: &ViewLibrary) -> u64 {
    library.surfaces.source_uuid_draws + hands.iter().map(|h| h.source_uuid_draws).sum::<u64>()
}
impl Viewmodel {
    pub fn new(library: &mut ViewLibrary, figures: &mut HumanFigures, random: &mut dyn FnMut() -> f64) -> Self {
        let mut model = Model::new();
        let scene = model.root;
        model.add_group(scene, "hemisphere");
        let sun = model.add_group(scene, "sun");
        model.graph[sun].position = Vector3::new(0.5, 1.0, 0.4);
        let root = model.add_group(scene, "");
        // Source Scene, PerspectiveCamera, HemisphereLight, DirectionalLight + target + shadow Camera, root Group.
        consume(random, 7 * 4);
        let mut arms = Vec::new();
        let mut hands = Vec::new();
        for side in ["L", "R"] {
            let (upper, _, draws) =
                super::fitted::add_segment_counted(&mut model, root, 0.31, 0.052, 0.045, side, false, false);
            let key = figgeo::fig_material("erdl", if side == "L" { 3.0 } else { 5.0 }, 0xc79a77, Side::Double).key;
            consume(random, draws + note(figures, &key));
            let (forearm, _, draws) =
                super::fitted::add_segment_counted(&mut model, root, 0.28, 0.045, 0.036, side, side == "L", true);
            consume(random, draws + note(figures, &key));
            let before = library.surfaces.source_uuid_draws;
            let hand = FittedHand::add(&mut model, root, side, &mut library.surfaces);
            consume(
                random,
                library.surfaces.source_uuid_draws - before + hand.source_uuid_draws + hand_material(figures),
            );
            arms.push(Arm {
                upper,
                forearm,
                hand: hand.group,
                shoulder: if side == "L" { Vector3::new(-0.19, -0.25, 0.14) } else { Vector3::new(0.19, -0.24, 0.16) },
                pole: if side == "L" { Vector3::new(-0.35, -1.0, 0.1) } else { Vector3::new(0.7, -1.0, 0.3) },
                side: side.into(),
            });
            hands.push(hand);
        }
        let hand_mag = model.add_group(arms[0].hand, "");
        consume(random, 4);
        let mat = model.add_material(Material {
            kind: MaterialKind::Basic,
            color: Color::from_hex(0xffc070 as f64),
            transparent: true,
            opacity: 0.9,
            blending: Blending::Additive,
            depth_write: false,
            side: Side::Double,
            ..Default::default()
        });
        consume(random, 4);
        let flash = model.add_group(root, "");
        consume(random, 4);
        for i in 0..3 {
            let id = model.add_mesh(flash, "", plane_geometry(0.09, 0.03, 1.0, 1.0), &mat);
            model.graph[id].set_rotation(Euler::xyz(0.0, 0.0, i as f64 * std::f64::consts::PI / 3.0));
            model.graph[id].position.z = -0.03;
            consume(random, 8);
        }
        let mut geo = plane_geometry(0.05, 0.05, 1.0, 1.0);
        geo.rotate_y(std::f64::consts::FRAC_PI_2);
        let id = model.add_mesh(flash, "", geo, &mat);
        model.graph[id].position.z = -0.04;
        consume(random, 8);
        model.graph[flash].visible = false;
        Self {
            sight_profile: super::SightProfile::Source,
            model,
            root,
            arms: arms.try_into().unwrap(),
            hands: hands.try_into().ok().unwrap(),
            motion: PlacementState::default(),
            action: ActionState::default(),
            events: EventQueue::default(),
            key: None,
            cls: "rifle".into(),
            hand_mag,
            hand_magazine: None,
            hand_round: None,
            flash,
            weapons: vec![],
            magazines: vec![],
            rounds: vec![],
            brass: vec![],
            brass_pool: vec![],
            brass_allocated: 0,
            law_lines: None,
            active: None,
        }
    }
    pub fn weapon(&self) -> Option<&WeaponParts> {
        self.active.map(|i| &self.weapons[i].1)
    }
    /// Cheap topology invalidation for an importer: includes external overlay nodes in this graph.
    /// Compare for equality; poses/visibility/materials/buffers still need their ordinary updates.
    /// Replacing the whole Model/Graph requires a separate importer reset, even if this number matches.
    #[inline]
    pub fn graph_generation(&self) -> u64 {
        self.model.graph.topology_generation()
    }
    pub fn enqueue_events(&mut self, events: &[ViewEvent]) {
        self.events.enqueue(events);
    }
    pub fn set_weapon(&mut self, key: &str, gl: bool, figures: &mut HumanFigures, random: &mut dyn FnMut() -> f64) {
        let k = format!("{key}{}", if gl { "/M203" } else { "" });
        if self.key.as_ref() == Some(&k) {
            return;
        }
        let root = self.root;
        if let Some(i) = self.active {
            self.model.graph.remove(root, self.weapons[i].1.group);
        }
        let index = if let Some(i) = self.weapons.iter().position(|(name, _)| name == &k) {
            i
        } else {
            let weapon = weaponmodels::add_weapon_model(
                &mut self.model,
                root,
                if key == "M16A1" && gl { "M16A1/M203" } else { key },
                &json!({"detail":"high"}),
            );
            let mut draws = weapon.source_geometry_draws + self.model.graph.subtree(weapon.group).len() as u64 * 4;
            let materials: &[&str] = match key {
                "M16A1" | "M60" => &["KITMAT.steel", "KITMAT.plastic", "M16.aperture"],
                "M72A2" => &["weapon.paint", "KITMAT.lambert", "KITMAT.steel", "M16.aperture"],
                "M1911A1" => &["KITMAT.steel", "KITMAT.plastic"],
                _ => unreachable!(),
            };
            for material in materials {
                draws += note(figures, material);
            }
            if key == "M60" {
                draws += 4;
            }
            consume(random, draws);
            self.weapons.push((k.clone(), weapon));
            self.weapons.len() - 1
        };
        self.active = Some(index);
        self.key = Some(k);
        self.model.graph.add(root, self.weapons[index].1.group);
        if key == "M72A2" {
            if let Some(lines) = &self.law_lines {
                let before = self.weapons[index].1.source_geometry_draws;
                if weaponmodels::set_law_reticle(&mut self.weapons[index].1, &mut self.model, lines, 0.40) {
                    consume(random, self.weapons[index].1.source_geometry_draws - before + 8);
                }
            }
        }
        let children = self.model.graph[self.hand_mag].children().to_vec();
        for id in children {
            self.model.graph.remove(self.hand_mag, id);
        }
        self.hand_round = None;
        self.hand_magazine = None;
        if let Some(fit) = crate::weapons::definition(key)["fit"]
            .as_str()
            .filter(|s| !s.is_empty() && *s != "40mm" && *s != "M60-belt")
        {
            let id = if let Some((_, id)) = self.magazines.iter().find(|(f, _)| f == fit) {
                *id
            } else {
                let (id, draws) = weaponmodels::add_item_model_counted(
                    &mut self.model,
                    self.hand_mag,
                    fit,
                    &json!({"detail":"high"}),
                );
                consume(random, draws + note(figures, "KITMAT.steel"));
                self.magazines.push((fit.into(), id));
                id
            };
            self.model.graph[id].position = Vector3::new(0.0, 0.03, 0.0);
            self.model.graph.add(self.hand_mag, id);
            self.hand_magazine = Some(id);
        }
        if gl {
            let id = if let Some((_, id)) = self.rounds.iter().find(|(f, _)| f == "40mm") {
                *id
            } else {
                let (id, draws) = weaponmodels::add_item_model_counted(
                    &mut self.model,
                    self.hand_mag,
                    "40mm",
                    &json!({"detail":"high"}),
                );
                consume(random, draws + note(figures, "KITMAT.steel"));
                self.rounds.push(("40mm".into(), id));
                id
            };
            let mut e = self.model.graph[id].rotation();
            e.x = std::f64::consts::FRAC_PI_2;
            self.model.graph[id].set_rotation(e);
            self.model.graph.add(self.hand_mag, id);
            self.hand_round = Some(id);
        }
        self.model.graph[self.hand_mag].visible = false;
    }
    /// Enqueue at every simulation tick, then call once per presentation substep with the same retained event Arcs.
    pub fn update(
        &mut self,
        dt: f64,
        r: &crate::rifleman::Rifleman,
        events: &[ViewEvent],
        library: &mut ViewLibrary,
        figures: &mut HumanFigures,
        random: &mut dyn FnMut() -> f64,
    ) {
        let dt = if dt.is_finite() { m::max(0.0, dt) } else { 0.0 };
        let Some(carrier) = r.carrier() else {
            self.motion.t += dt;
            self.model.graph[self.root].visible = false;
            self.events.clear();
            return;
        };
        self.model.graph[self.root].visible = true;
        let gl = r.state["glMode"] == true && carrier.gl.is_some();
        let key = carrier.state["key"].as_str().unwrap();
        self.set_weapon(key, carrier.gl.is_some(), figures, random);
        self.cls = if gl { "gl".into() } else { carrier.def()["cls"].as_str().unwrap().into() };
        self.events.enqueue(events);
        let queued = self.events.take();
        let i = self.active.unwrap();
        let p = self.motion.step_with_sight_profile(
            dt,
            r,
            &self.cls,
            &self.weapons[i].1.sight,
            &queued,
            self.sight_profile,
        );
        for fit in &p.brass {
            self.spawn_brass(fit, figures, random);
        }
        let before = hand_draws(&self.hands, library);
        self.action.step(
            dt,
            r,
            &p,
            &self.motion,
            &mut self.model,
            &mut self.weapons[i].1,
            &self.arms,
            &mut self.hands,
            &mut library.surfaces,
        );
        if self.sight_profile == super::SightProfile::NativeAligned && self.cls == "mg" {
            // Source setting zero folds the only modelled rear aperture even while aiming.
            // Deploy that existing leaf smoothly; leave simulation sight/zero and all other parts untouched.
            if let Some(leaf) = self.weapons[i].1.part("leaf") {
                let ads = r.soldier.state["ads"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
                let deployed = if carrier.state["sight"].as_f64().unwrap_or(0.0) > 0.0 {
                    1.0
                } else {
                    ads * ads * (3.0 - 2.0 * ads)
                };
                let mut e = self.model.graph[leaf].rotation();
                e.x = -1.4 * (1.0 - deployed);
                self.model.graph[leaf].set_rotation(e);
            }
        }
        if self.sight_profile == super::SightProfile::NativeAligned && gl {
            if let Some(arm) = self.weapons[i].1.part("quadArm") {
                let mut e = self.model.graph[arm].rotation();
                e.x -= super::sights::quadrant_correction();
                self.model.graph[arm].set_rotation(e);
            }
        }
        let draws = hand_draws(&self.hands, library) - before;
        if draws > 0 {
            consume(random, draws + hand_material(figures));
        }
        self.model.graph[self.hand_mag].visible = self.action.held.group;
        if let Some(id) = self.hand_magazine {
            self.model.graph[id].visible = self.action.held.magazine;
        }
        if let Some(id) = self.hand_round {
            self.model.graph[id].visible = self.action.held.round;
        }
        self.model.graph[self.flash].visible =
            (self.motion.flash_t > 0.0 || self.motion.flash_pending) && self.cls != "law";
        if self.model.graph[self.flash].visible {
            let w = &self.weapons[i].1;
            let q = self.model.graph[w.group].quaternion();
            let p = self.model.graph[w.group].position;
            self.model.graph[self.flash].position =
                w.anchor(if self.cls == "gl" { "glMuzzle" } else { "muzzle" }).apply_quaternion(q).add(p);
            self.model.graph[self.flash].set_quaternion(q);
            self.model.graph[self.flash].rotate_z(random() * 3.0);
            let s = if self.cls == "mg" {
                1.6
            } else if self.cls == "pistol" {
                0.8
            } else {
                1.0
            };
            self.model.graph[self.flash].scale = Vector3::new(s, s, s * (0.8 + random() * 0.5));
        }
        for bi in (0..self.brass.len()).rev() {
            let b = &mut self.brass[bi];
            b.time += dt;
            b.velocity.y -= 9.8 * dt;
            self.model.graph[b.mesh].position = self.model.graph[b.mesh].position.add_scaled_vector(b.velocity, dt);
            let mut e = self.model.graph[b.mesh].rotation();
            e.x += b.spin * dt;
            self.model.graph[b.mesh].set_rotation(e);
            let mut e = self.model.graph[b.mesh].rotation();
            e.y += b.spin * 0.7 * dt;
            self.model.graph[b.mesh].set_rotation(e);
            if b.time > 0.7 {
                self.release_brass(bi);
            }
        }
    }
    pub fn release_brass(&mut self, index: usize) {
        let b = self.brass.remove(index);
        self.model.graph.remove(self.root, b.mesh);
        if let Some((_, pool)) = self.brass_pool.iter_mut().find(|(fit, _)| fit == &b.fit) {
            pool.push(b);
        } else {
            self.brass_pool.push((b.fit.clone(), vec![b]));
        }
    }
    fn spawn_brass(&mut self, fit: &str, figures: &mut HumanFigures, random: &mut dyn FnMut() -> f64) {
        let Some(w) = self.weapon() else {
            return;
        };
        if w.anchors.get("ejection").is_none() {
            return;
        }
        if self.brass.len() >= 24 {
            self.release_brass(0);
        }
        let mut b = if let Some(b) = self.brass_pool.iter_mut().find(|(f, _)| f == fit).and_then(|(_, pool)| pool.pop())
        {
            b
        } else {
            let (mesh, draws) = weaponmodels::add_item_model_counted(&mut self.model, self.root, fit, &json!({}));
            consume(random, draws + note(figures, "KITMAT.steel"));
            self.brass_allocated += 1;
            Brass {
                allocation: self.brass_allocated,
                mesh,
                fit: fit.into(),
                velocity: Vector3::ZERO,
                spin: 0.0,
                time: 0.0,
            }
        };
        let w = self.weapon().unwrap();
        let q = self.model.graph[w.group].quaternion();
        let p = w.anchor("ejection").apply_quaternion(q).add(self.model.graph[w.group].position);
        self.model.graph[b.mesh].position = p;
        self.model.graph[b.mesh].set_quaternion(q);
        b.velocity = Vector3::new(1.6 + random() * 0.6, 1.0 + random() * 0.5, 0.3 + random() * 0.4).apply_quaternion(q);
        b.spin = 20.0 + random() * 20.0;
        b.time = 0.0;
        self.model.graph.add(self.root, b.mesh);
        self.brass.push(b);
    }
    pub fn reset_motion(&mut self) {
        self.events.clear();
        self.motion.reset();
        self.action.reset();
        self.model.graph[self.flash].visible = false;
        self.model.graph[self.hand_mag].visible = false;
        while !self.brass.is_empty() {
            self.release_brass(self.brass.len() - 1);
        }
    }
    /// Call after the renderer has consumed a frame, including every active eye; clears only the flash latch.
    pub fn rendered(&mut self) {
        self.motion.rendered();
    }
    pub fn hand_shape(&mut self, side: usize, open: bool, amount: Option<f64>) {
        let value = if open { m::min(1.0, m::max(0.0, amount.unwrap_or(1.0))) } else { 0.0 };
        self.hands[side].set_pose(&mut self.model, value, value);
    }
    pub fn rail_grip(&mut self, side: usize, amount: f64) {
        self.hands[side].set_rail(&mut self.model, amount);
    }
}
