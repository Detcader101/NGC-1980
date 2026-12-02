//! The islands' structures and guns on screen (`--war`): `Sim::islands()`.
//!
//! | `StructView` | model | JS |
//! |---|---|---|
//! | hq, factory, fuel, radar | ngc-models-world `build_faction_structure(kind, side)` | ships.js `buildStructure` |
//! | aa with a defence unit (`gun.ty`: vads, shilka, sa2, ...) | ngc-models-ground `build_defence(ty, side)` | defence/models.js |
//!
//! Each (kind, side) is built once ([`Proto`]: its team paint is the side's) and drawn for every structure of it.
//! **Within [`SITE_NEAR`] (a gun [`GUN_NEAR`]) of the camera** a structure is its full hierarchy: its look (`Look`:
//! 1980 or RUNAWAY style, intact / damaged / destroyed, how far a RUNAWAY site has grown, the shards of one taken back)
//! set on the kind's model (`apply()`) and its moving parts run (the flag, the antenna, the RUNAWAY core: `tick`),
//! copied onto its entities; a gun laid where its defence unit has it (brain.js `ud.yaw.rotation.y = D.yaw;
//! ud.pitch.rotation.x = D.pitch`). **Beyond** (with a margin) it is one mesh a material, the kind's model with its look
//! merged once per look (`Proto::far`, the THREE.LOD at its far level: the JS draws the classic model past 220 m
//! too), nothing of it moving: 59 sites at 900 s are ~700 entities instead of 6,847. A gun grows out of the ground
//! while it is built (war.js `scale = clamp(1 - building / 12, 0.05, 1)`) and is hidden once dead.
//!
//! The shipyard (its slipway; the hull on it at its first frame: the view has no build progress), a gun without a
//! defence unit (ships.js `buildGun`) and the rubble of a flattened structure without a ruin of its own
//! (`buildRubble(r)`, one build per half metre of radius) are ngc-models-naval `warships`. Every site of
//! a kind and side has the same build (the JS varies each by a site counter); the glow's colour does not pulse (a
//! shared material).

use crate::canvas::Draw2d;
use crate::model::ModelMaterial;
use crate::war::{Views, WarHost};
use crate::warmodel::{Inst, Proto, wants_far};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_core::three::Vector3;
use ngc_geo::Model;
use ngc_models_ground::defmodels::{DefModel, build_defence};
use ngc_models_naval::warships::{Gun as WarGun, Shipyard, build_gun, build_rubble, build_shipyard};
use ngc_models_world::structures::{FactionStructure, build_faction_structure};

/// What a structure is drawn as.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Key {
    Site(String, u8),
    Gun(&'static str, u8),
    /// ships.js `buildGun(side)`: an island gun without a defence unit
    Plain(u8),
    /// ships.js the shipyard (its slipway)
    Yard(u8),
    /// ships.js `buildRubble(r)`: a flattened structure without its own ruin (r in half metres)
    Rubble(u32),
}

enum Built {
    Site(Box<FactionStructure>),
    Gun(Box<DefModel>),
    Plain(Box<WarGun>),
    Yard(Box<Shipyard>),
    Rubble(Box<Model>),
}

impl Built {
    fn model(&self) -> &Model {
        match self {
            Built::Site(s) => &s.model,
            Built::Gun(g) => &g.model,
            Built::Plain(g) => &g.model,
            Built::Yard(y) => &y.model,
            Built::Rubble(m) => m,
        }
    }
}

struct Placed {
    key: Key,
    inst: Inst,
    /// the look last copied (a site), and the frame's pose key (a gun: yaw, pitch)
    look: Option<ngc_war::war::Look>,
}

/// The kinds built so far and the structures on screen.
pub struct LandDraw {
    kinds: HashMap<Key, (Built, Proto)>,
    placed: HashMap<(usize, usize), Placed>,
    /// what building the kinds cost (ms)
    build_ms: f64,
    note: usize,
    /// war3: every kind the islands can hold built with the first snapshot (both sides of each), not in the frame
    /// a structure is first seen (SWEEP 19: the 20 to 60 ms hitch in play); what that cost (ms)
    prebuilt: Option<f64>,
}

impl LandDraw {
    fn summary(&self) -> String {
        let ents: usize = self.placed.values().map(|p| self.kinds[&p.key].1.entities_of(&p.inst)).sum();
        let far = self.placed.values().filter(|p| p.inst.is_far()).count();
        let far_ms: f64 = self.kinds.values().map(|(_, p)| p.far_ms).sum();
        let (ft, fall) = self.kinds.values().fold((0, 0), |a, (_, p)| (a.0 + p.far_tris.0, a.1 + p.far_tris.1));
        let tris: usize = self.kinds.values().map(|(_, p)| p.triangles).sum();
        format!(
            "war islands: {} structures and guns drawn ({far} far: one mesh a material), {ents} entities; {} kinds built once ({tris} triangles) in {:.0} ms ({:.0} ms of it with the first snapshot), far meshes {far_ms:.0} ms ({ft} of {fall} triangles kept)\n",
            self.placed.len(),
            self.kinds.len(),
            self.build_ms,
            self.prebuilt.unwrap_or(0.0)
        )
    }
}

/// The key a structure is drawn by (None: not drawn).
fn key_of(s: &ngc_sim::StructView) -> Option<Key> {
    if s.dead && s.rubble {
        return Some(Key::Rubble((s.r * 2.0).round().max(1.0) as u32));
    }
    match s.kind {
        "hq" | "factory" | "fuel" | "radar" => Some(Key::Site(s.kind.to_string(), s.side)),
        "aa" => Some(s.gun.map_or(Key::Plain(s.side), |g| Key::Gun(g.ty, s.side))),
        "shipyard" => Some(Key::Yard(s.side)),
        _ => None,
    }
}

fn build(
    key: &Key,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ModelMaterial>,
    images: &mut Assets<Image>,
    draw: &Draw2d,
) -> Option<(Built, Proto)> {
    let b = match key {
        Key::Site(kind, side) => Built::Site(Box::new(build_faction_structure(kind, *side))),
        Key::Gun(ty, side) => {
            let mut g = build_defence(ty, *side)?;
            let pics = draw.textures(&g.canvas_names(), |n, m| g.draw_canvas(n, m));
            g.model.textures.extend(pics);
            Built::Gun(Box::new(g))
        }
        Key::Plain(side) => Built::Plain(Box::new(build_gun(*side, 1.0))),
        Key::Yard(side) => Built::Yard(Box::new(build_shipyard(*side))),
        Key::Rubble(r2) => {
            let mut dice = ngc_core::rng::Mulberry32::new(0x7ab_b1e + *r2);
            Built::Rubble(Box::new(build_rubble(*r2 as f64 / 2.0, &mut || dice.next_f64())))
        }
    };
    let p = Proto::new(b.model(), meshes, materials, images, &HashMap::default());
    Some((b, p))
}

/// Startup, after the war: an empty set (the kinds are built as the islands need them, the first frame most).
pub fn init(mut commands: Commands, war: Option<NonSend<WarHost>>) {
    if war.is_none() {
        return;
    }
    let d = LandDraw {
        kinds: HashMap::default(),
        placed: HashMap::default(),
        build_ms: 0.0,
        note: usize::MAX,
        prebuilt: None,
    };
    commands.queue(move |world: &mut World| world.insert_non_send(d));
}

/// Within this distance of the camera (m) a structure is its full hierarchy (its flag, antenna and core moving: the
/// JS's own LOD switch, `LOD_FAR`, 220 m; a near site is 400-500 entities, measured on the deck view), a
/// gun its mount laid on its target (war3: 250 m, was 700: a mount's traverse is not seen farther, and a near SA-2 site
/// is ~460 entities); beyond it (with a margin) one mesh a material ([`Proto::far`]).
pub const SITE_NEAR: f32 = 220.0;
pub const GUN_NEAR: f32 = 250.0;

/// A site's look onto the kind's model.
fn set_look(fs: &mut FactionStructure, l: ngc_war::war::Look) {
    fs.st.style = if l.rw { "rw" } else { "human" };
    fs.st.cond = ["intact", "damaged", "destroyed"][l.cond.min(2) as usize];
    fs.st.had_rw = l.had_rw;
    fs.st.side = l.side;
    fs.st.grow = l.grow;
    fs.apply();
    let ri = fs.r_intact;
    fs.model.graph[ri].scale = Vector3::new(1.0, l.grow.clamp(0.02, 1.0), 1.0);
}

/// The far meshes' key for a site's look (its growth in tenths).
fn look_key(l: ngc_war::war::Look) -> u64 {
    u64::from(l.rw)
        | (u64::from(l.cond.min(3)) << 1)
        | (u64::from(l.had_rw) << 3)
        | (u64::from(l.side) << 4)
        | (((l.grow.clamp(0.0, 1.0) * 10.0).round() as u64) << 12)
}

fn rot_y(m: &mut Model, o: ngc_core::three::ObjId, y: f64) {
    let mut e = m.graph[o].rotation();
    e.y = y;
    m.graph[o].set_rotation(e);
}
fn rot_x(m: &mut Model, o: ngc_core::three::ObjId, x: f64) {
    let mut e = m.graph[o].rotation();
    e.x = x;
    m.graph[o].set_rotation(e);
}

/// Once a frame after the war's step.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    war: Option<NonSendMut<WarHost>>,
    land: Option<NonSendMut<LandDraw>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    mut images: ResMut<Assets<Image>>,
    paint: Res<Draw2d>,
    cam: Single<&Transform, crate::MainCam>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
) {
    let (Some(mut war), Some(mut land)) = (war, land) else { return };
    if !crate::war::draw_on() {
        return;
    }
    let d = &mut *land;
    let eye = cam.translation;
    let t = war.time();
    let Some(sim) = war.snap() else { return };
    let mut seen: std::collections::HashSet<(usize, usize)> = Default::default();
    if d.prebuilt.is_none() {
        // every kind present, each for the other side too (a site changes hands), and every faction site and plain gun
        let t0 = std::time::Instant::now();
        let mut keys: Vec<Key> = Vec::new();
        for isl in sim.islands() {
            for s in &isl.structures {
                if let Some(k) = key_of(s) {
                    keys.push(k);
                }
            }
        }
        for side in [1, 2] {
            for kind in ["hq", "factory", "fuel", "radar"] {
                keys.push(Key::Site(kind.to_string(), side));
            }
            keys.push(Key::Plain(side));
            keys.push(Key::Yard(side));
        }
        let flipped: Vec<Key> = keys
            .iter()
            .filter_map(|k| match k {
                Key::Gun(ty, s @ (1 | 2)) => Some(Key::Gun(ty, 3 - s)),
                _ => None,
            })
            .collect();
        keys.extend(flipped);
        for k in keys {
            if !d.kinds.contains_key(&k)
                && let Some(b) = build(&k, &mut meshes, &mut materials, &mut images, &paint)
            {
                d.kinds.insert(k, b);
            }
        }
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        d.build_ms += ms;
        d.prebuilt = Some(ms);
    }
    for isl in sim.islands() {
        for (k, s) in isl.structures.iter().enumerate() {
            let Some(key) = key_of(s) else { continue };
            let id = (isl.index, k);
            seen.insert(id);
            if !d.kinds.contains_key(&key) {
                let t0 = std::time::Instant::now();
                let Some(b) = build(&key, &mut meshes, &mut materials, &mut images, &paint) else { continue };
                d.build_ms += t0.elapsed().as_secs_f64() * 1e3;
                d.kinds.insert(key.clone(), b);
            }
            // a structure that changed hands is another kind (its side's paint): put it up again
            if d.placed.get(&id).is_some_and(|p| p.key != key)
                && let Some(p) = d.placed.remove(&id)
            {
                p.inst.despawn(&mut commands);
            }
            let scale = if s.building > 0.0 { (1.0 - s.building / 12.0).clamp(0.05, 1.0) as f32 } else { 1.0 };
            let tf = Transform::from_xyz(s.pos[0] as f32, s.pos[1] as f32, s.pos[2] as f32)
                .with_rotation(Quat::from_rotation_y(s.yaw as f32))
                .with_scale(Vec3::splat(scale));
            let dist = tf.translation.distance(eye) / war.zoom;
            let (built, proto) = d.kinds.get_mut(&key).unwrap();
            let is_gun = matches!(key, Key::Gun(..) | Key::Plain(..));
            let near_at = if is_gun { GUN_NEAR } else { SITE_NEAR };
            let was_far = d.placed.get(&id).is_none_or(|p| p.inst.is_far());
            let far = wants_far(was_far, dist, near_at);
            // the far meshes: a site's by its look (made from the kind's model with that look set), a gun's one
            let fkey = s.look.map_or(0, look_key);
            if far
                && !proto.has_far(fkey)
                && let (Built::Site(fs), Some(l)) = (&mut *built, s.look)
            {
                set_look(fs, l);
            }
            let model: &Model = built.model();
            let fresh = !d.placed.contains_key(&id);
            if fresh {
                let inst = if far {
                    proto.spawn_far(&mut commands, tf, model, fkey, near_at as f64, &mut meshes)
                } else {
                    proto.spawn(&mut commands, tf)
                };
                d.placed.insert(id, Placed { key: key.clone(), inst, look: None });
            }
            let p = d.placed.get_mut(&id).unwrap();
            let dead_gun = is_gun && s.dead;
            if let Ok((mut tr, mut v)) = objects.get_mut(p.inst.root) {
                if *tr != tf {
                    *tr = tf;
                }
                let want = if dead_gun { Visibility::Hidden } else { Visibility::Inherited };
                if *v != want {
                    *v = want;
                }
            }
            if fresh {
                // (its entities are made this frame: posed from the next)
                continue;
            }
            if far {
                proto.far(&mut p.inst, &mut commands, model, fkey, near_at as f64, &mut meshes);
                p.look = s.look;
                continue;
            }
            if p.inst.is_far() {
                // (its hierarchy is made this frame, at rest: posed from the next)
                proto.near(&mut p.inst, &mut commands);
                p.look = None;
                continue;
            }
            match built {
                Built::Site(fs) => {
                    if let Some(l) = s.look {
                        set_look(fs, l);
                    }
                    let grow = fs.st.grow;
                    fs.tick(0.0, t, s.pos[0], s.pos[2]);
                    fs.st.grow = grow;
                    p.look = s.look;
                    proto.pose(&fs.model, &mut p.inst, &mut objects);
                }
                Built::Gun(g) => {
                    if dead_gun {
                        continue;
                    }
                    if let Some(a) = s.gun {
                        rot_y(&mut g.model, g.yaw, a.yaw);
                        rot_x(&mut g.model, g.pitch, a.pitch);
                        if let Some(r) = g.radar {
                            rot_y(&mut g.model, r, a.radar);
                        }
                    }
                    proto.pose(&g.model, &mut p.inst, &mut objects);
                }
                Built::Plain(g) => {
                    if dead_gun {
                        continue;
                    }
                    proto.pose(&g.model, &mut p.inst, &mut objects);
                }
                Built::Yard(y) => proto.pose(&y.model, &mut p.inst, &mut objects),
                Built::Rubble(m) => proto.pose(m, &mut p.inst, &mut objects),
            }
        }
    }
    let gone: Vec<(usize, usize)> = d.placed.keys().filter(|id| !seen.contains(id)).copied().collect();
    for id in gone {
        if let Some(p) = d.placed.remove(&id) {
            p.inst.despawn(&mut commands);
        }
    }
    if d.placed.len() != d.note {
        d.note = d.placed.len();
        war.notes.insert("land", d.summary());
    }
}
