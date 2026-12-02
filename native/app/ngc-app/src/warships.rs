//! The war's ships on screen (`--war`): the ALBATROSS is carrier.rs's (this hands her the war's place and motion on
//! the sea, `jetworld::SHIP_MOTION`); the other hulls are ngc-models-naval's, each kind built once ([`Proto`]) and
//! drawn as many times as the war has it:
//!
//! | `ShipView` | model | JS |
//! |---|---|---|
//! | carrier, side 1 | ALBATROSS (carrier.rs) | ships.js `buildCarrier(1)` |
//! | carrier, side 2 | KRAKEN | `buildCarrier(2)` = kraken.js |
//! | battleship | RW-9 LEVIATHAN | `buildBattleship` = leviathan.js |
//! | freighter | the autonomous container ship | `buildFreighter` = containership.js |
//!
//! Each frame: the hull at the war's pose (`pose_pos`, 'YXZ' pitch, heading, roll), each gun mount laid where its
//! defence unit has it (`GunAim`: brain.js `ud.yaw.rotation.y = D.yaw; ud.pitch.rotation.x = D.pitch`) and hidden
//! while it is dead, the LEVIATHAN's rail turrets turned (`Turret::ry`). Not drawn: the KRAKEN's beacon, the guns'
//! own timers (`parts.tick`: material changes, which a shared model would make for every hull at once), the
//! ALBATROSS's sky refit.

use crate::canvas::Draw2d;
use crate::jetworld::{SHIP_MOTION, ShipMotion};
use crate::model::ModelMaterial;
use crate::war::{Views, WarHost};
use crate::warmodel::{Inst, Proto, wants_far};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_core::three::Graph;
use ngc_geo::Model;
use ngc_models_naval::containership::{ContainerShip, build_container_ship};
use ngc_models_naval::kraken::{Kraken, build_kraken};
use ngc_models_naval::leviathan::{Leviathan, build_leviathan};
use ngc_models_naval::mounts::Gun;
use ngc_sim::ShipView;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hull {
    Kraken,
    Leviathan,
    Freighter,
}

/// The kinds, built once, and the hulls on screen.
pub struct ShipsDraw {
    kraken: Kraken,
    leviathan: Leviathan,
    freighter: ContainerShip,
    protos: [Proto; 3],
    units: HashMap<u64, (Hull, Inst)>,
    /// hulls drawn at the last report line
    drawn: usize,
    /// what each kind cost to build (ms, its model then its meshes), for the report
    built: Vec<(&'static str, f64, f64)>,
}

impl ShipsDraw {
    fn model(&self, h: Hull) -> (&Model, &Proto, &[Gun]) {
        match h {
            Hull::Kraken => (&self.kraken.model, &self.protos[0], &self.kraken.guns),
            Hull::Leviathan => (&self.leviathan.model, &self.protos[1], &self.leviathan.guns),
            Hull::Freighter => (&self.freighter.model, &self.protos[2], &self.freighter.guns),
        }
    }
    pub fn summary(&self) -> String {
        let kinds: Vec<String> = self
            .built
            .iter()
            .zip(&self.protos)
            .map(|((n, model_ms, mesh_ms), p)| {
                format!("{n} {} parts {} triangles ({model_ms:.0} + {mesh_ms:.0} ms)", p.meshes, p.triangles)
            })
            .collect();
        let ents: usize = self.units.values().map(|(h, i)| self.model(*h).1.entities_of(i)).sum();
        let far = self.units.values().filter(|(_, i)| i.is_far()).count();
        format!(
            "war ships: {} hulls drawn ({far} far), {ents} entities; kinds built once: {}\n",
            self.units.len(),
            kinds.join(", ")
        )
    }
}

/// Within this distance of the camera (m) a hull is its full hierarchy (its guns laid, the LEVIATHAN's turrets
/// turned); beyond it (with a margin) one mesh a material ([`Proto::far`]).
pub const SHIP_NEAR: f32 = 1500.0;

/// The hull a ship of the war is drawn as (None: the ALBATROSS, carrier.rs's).
fn hull_of(s: &ShipView) -> Option<Hull> {
    match s.unit.ty {
        "carrier" if s.unit.side == 2 => Some(Hull::Kraken),
        "battleship" => Some(Hull::Leviathan),
        "freighter" => Some(Hull::Freighter),
        _ => None,
    }
}

/// Startup, after the war: the three kinds of hull, each built once.
pub fn init(
    mut commands: Commands,
    war: Option<NonSend<WarHost>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    mut images: ResMut<Assets<Image>>,
    draw: Res<Draw2d>,
) {
    if war.is_none() {
        return;
    }
    let mut built = Vec::new();
    let mut timed = |name: &'static str, model_ms: f64, model: &Model| {
        let mut p = Proto::new(model, &mut meshes, &mut materials, &mut images, &HashMap::default());
        p.far_shadows = false;
        built.push((name, model_ms, p.build_ms));
        p
    };
    // each hull with its decal sheet drawn as the JS draws it (carrier.rs does the same for the ALBATROSS)
    let t = Instant::now();
    let mut kraken = build_kraken();
    let pics = draw.textures(&kraken.canvas_names(), |n, m| kraken.draw_canvas(n, m));
    kraken.model.textures.extend(pics);
    let pk = timed("KRAKEN", t.elapsed().as_secs_f64() * 1e3, &kraken.model);
    let t = Instant::now();
    let mut leviathan = build_leviathan();
    let pics = draw.textures(&leviathan.canvas_names(), |n, m| leviathan.draw_canvas(n, m));
    leviathan.model.textures.extend(pics);
    let pl = timed("LEVIATHAN", t.elapsed().as_secs_f64() * 1e3, &leviathan.model);
    let t = Instant::now();
    let mut freighter = build_container_ship();
    let pics = draw.textures(&freighter.canvas_names(), |n, m| freighter.draw_canvas(n, m));
    freighter.model.textures.extend(pics);
    let pf = timed("freighter", t.elapsed().as_secs_f64() * 1e3, &freighter.model);
    let d = ShipsDraw {
        kraken,
        leviathan,
        freighter,
        protos: [pk, pl, pf],
        units: HashMap::default(),
        drawn: usize::MAX,
        built,
    };
    info!("{}", d.summary().trim_end());
    commands.queue(move |world: &mut World| world.insert_non_send(d));
}

/// Hands the war's ALBATROSS to carrier.rs and the decks (war.rs, every frame: her pose at the present war time,
/// `DeckMotion::at`, the fields of `ShipMotion` exactly).
pub fn publish_pose(s: &ngc_sim::snap::ShipPose) {
    let m = ShipMotion {
        x: s.x,
        y: s.y,
        z: s.z,
        yaw: s.yaw,
        heave: s.heave,
        pitch: s.pitch,
        roll: s.roll,
        v_heave: s.v_heave,
        v_pitch: s.v_pitch,
        v_roll: s.v_roll,
        vx: s.vx,
        vy: s.vy,
        vz: s.vz,
        w: s.w,
        sinking: s.sinking,
    };
    if let Ok(mut g) = SHIP_MOTION.lock() {
        *g = Some(m);
    }
}

/// Lays a mount where its defence unit has it.
fn lay(g: &mut Graph, gun: &Gun, aim: Option<ngc_sim::GunAim>, dead: bool) {
    g[gun.node].visible = !dead;
    if let Some(a) = aim {
        let mut e = g[gun.yaw].rotation();
        e.y = a.yaw;
        g[gun.yaw].set_rotation(e);
        let mut e = g[gun.pitch].rotation();
        e.x = a.pitch;
        g[gun.pitch].set_rotation(e);
    }
}

/// Once a frame after the war's step: the ALBATROSS's motion for carrier.rs and the decks, the other hulls placed.
pub fn draw(
    mut commands: Commands,
    war: Option<NonSendMut<WarHost>>,
    draw: Option<NonSendMut<ShipsDraw>>,
    mut meshes: ResMut<Assets<Mesh>>,
    cam: Single<&Transform, crate::MainCam>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
) {
    let (Some(mut war), Some(mut draw)) = (war, draw) else { return };
    let d = &mut *draw;
    let sig = d.units.len() + 1000 * d.units.values().filter(|(_, i)| i.is_far()).count();
    if sig != d.drawn {
        d.drawn = sig;
        let s = d.summary();
        war.notes.insert("ships", s);
    }
    let Some(sim) = war.snap() else { return };
    // (the ALBATROSS is war.rs's: published at the present war time, drawn by carrier.rs)
    let albatross = sim.albatross.as_ref().map(|d| d.id);
    let mut seen: std::collections::HashSet<u64> = Default::default();
    for s in sim.ships() {
        let id = s.unit.id;
        if Some(id) == albatross {
            continue;
        }
        let Some(hull) = hull_of(&s).filter(|_| crate::war::draw_on()) else { continue };
        seen.insert(id);
        // (placed between the two snapshots: war.rs)
        let (at, [yaw, pitch, roll]) = war.hull(id).unwrap_or((s.pose_pos, [s.unit.yaw, s.pitch, s.roll]));
        let rot = Quat::from_euler(EulerRot::YXZ, yaw as f32, pitch as f32, roll as f32);
        let tf = Transform::from_xyz(at[0] as f32, at[1] as f32, at[2] as f32).with_rotation(rot);
        let dist = tf.translation.distance(cam.translation) / war.zoom;
        let far = wants_far(d.units.get(&id).is_none_or(|(_, i)| i.is_far()), dist, SHIP_NEAR);
        if !d.units.contains_key(&id) {
            let ShipsDraw { kraken, leviathan, freighter, protos, units, .. } = &mut *d;
            let (model, proto) = match hull {
                Hull::Kraken => (&kraken.model, &mut protos[0]),
                Hull::Leviathan => (&leviathan.model, &mut protos[1]),
                Hull::Freighter => (&freighter.model, &mut protos[2]),
            };
            let inst = if far {
                proto.spawn_far(&mut commands, tf, model, 0, SHIP_NEAR as f64, &mut meshes)
            } else {
                proto.spawn(&mut commands, tf)
            };
            units.insert(id, (hull, inst));
            continue;
        }
        if far || d.units[&id].1.is_far() {
            let ShipsDraw { kraken, leviathan, freighter, protos, units, .. } = &mut *d;
            let (model, proto) = match hull {
                Hull::Kraken => (&kraken.model, &mut protos[0]),
                Hull::Leviathan => (&leviathan.model, &mut protos[1]),
                Hull::Freighter => (&freighter.model, &mut protos[2]),
            };
            let inst = &mut units.get_mut(&id).unwrap().1;
            if let Ok((mut t, _)) = objects.get_mut(inst.root)
                && *t != tf
            {
                *t = tf;
            }
            if far {
                proto.far(inst, &mut commands, model, 0, SHIP_NEAR as f64, &mut meshes);
            } else {
                // (its hierarchy is made this frame, at rest: posed from the next)
                proto.near(inst, &mut commands);
            }
            continue;
        }
        // the kind's model posed for this hull: its guns, its turrets
        {
            let (model, guns) = match hull {
                Hull::Kraken => (&mut d.kraken.model, &d.kraken.guns),
                Hull::Leviathan => (&mut d.leviathan.model, &d.leviathan.guns),
                Hull::Freighter => (&mut d.freighter.model, &d.freighter.guns),
            };
            for (gun, v) in guns.iter().zip(&s.guns) {
                lay(&mut model.graph, gun, v.aim, v.dead);
            }
            if hull == Hull::Leviathan {
                for (t, v) in d.leviathan.turrets.iter().zip(s.turrets) {
                    let mut e = d.leviathan.model.graph[t.node].rotation();
                    e.y = v.ry;
                    d.leviathan.model.graph[t.node].set_rotation(e);
                }
            }
        }
        let ShipsDraw { units, kraken, leviathan, freighter, protos, .. } = d;
        let (model, proto) = match hull {
            Hull::Kraken => (&kraken.model, &protos[0]),
            Hull::Leviathan => (&leviathan.model, &protos[1]),
            Hull::Freighter => (&freighter.model, &protos[2]),
        };
        let inst = &mut units.get_mut(&id).unwrap().1;
        if let Ok((mut t, _)) = objects.get_mut(inst.root) {
            *t = tf;
        }
        proto.pose(model, inst, &mut objects);
    }
    // the hulls the war has taken out
    let gone: Vec<u64> = d.units.keys().filter(|id| !seen.contains(id)).copied().collect();
    for id in gone {
        if let Some((_, inst)) = d.units.remove(&id) {
            inst.despawn(&mut commands);
        }
    }
}
