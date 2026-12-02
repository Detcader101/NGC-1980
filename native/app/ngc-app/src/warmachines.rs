//! The ground war's machines on screen (`--war`): `Sim::machines()`, ngc-models-ground `runaway` (stridermodel.js,
//! hovertankmodel.js, mbtmodel.js), each kind built once ([`Proto`]) and drawn as many times as the war has it.
//!
//! | `MachineView` | model | posed from |
//! |---|---|---|
//! | strider | `build_strider(Xm7)` | `MachineParts::Strider`: `Strider::pose()` (its parts are placed in world space: the unit's root stays at identity) |
//! | hovertank | `build_hover_tank` | `MachineParts::Hover`: `p`, `q`, turret, gun, the four fans |
//! | mbt | `build_mbt(M1a2)` | `MachineParts::Mbt`: place, yaw, pitch, roll, turret, gun, the tracks' travel |
//!
//! groundwar.js `renderUnits` draws a STRIDER within 700 m of the camera and a hover tank or an MBT within 1,100 m
//! (`GW_T.DRAW`): the same here. A STRIDER is always its full hierarchy (its parts are world-placed: no far level); a
//! hover tank or an MBT beyond [`MACHINE_NEAR`] is one mesh a material at rest ([`Proto::far`]). The models place
//! their own root (the hover tank's body, the MBT's ground point): that pose is moved onto the unit's root and the
//! model's root put back to identity, so that the shared model and its far meshes stay in the body's frame.
//!
//! Departures: every MBT is the M1A2 SEPv3 and every STRIDER carries the XM7 (the view does not say which: the T-90M
//! and the coil gun are built by the crate); the tags' stencils, the hover tank's separate blob shadow and the
//! glows' dimming (`setLit`, a material swap a shared model would make for every unit) are not drawn.

use crate::model::{ModelMaterial, local};
use crate::war::{Views, WarHost};
use crate::warmodel::{Inst, Proto, wants_far};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_geo::Model;
use ngc_models_ground::runaway::{
    ArmJoints, HoverLook, HoverTankModel, LegJoints, MbtLook, MbtModel, MbtType, StriderLook, StriderModel,
    StriderWeapon, build_hover_tank, build_mbt, build_strider,
};
use ngc_sim::view::MachineParts;
use std::time::Instant;

/// groundwar.js `GW_T.DRAW`: a STRIDER farther than 700 m, a hover tank or an MBT farther than 1,100 m is not drawn.
pub const STRIDER_DRAW: f32 = 700.0;
pub const TANK_DRAW: f32 = 1100.0;
/// Within this distance (m) a hover tank or an MBT is its full hierarchy, posed; beyond it one mesh a material.
pub const MACHINE_NEAR: f32 = 300.0;

const STRIDER: usize = 0;
const HOVER: usize = 1;
const MBT: usize = 2;

pub struct MachineDraw {
    strider: StriderModel,
    hover: HoverTankModel,
    mbt: MbtModel,
    protos: [Proto; 3],
    units: HashMap<u64, (usize, Inst)>,
    cost: Vec<f32>,
    build_ms: f64,
    note: u32,
}

impl MachineDraw {
    fn summary(&self) -> String {
        let mut c = self.cost.clone();
        c.sort_by(f32::total_cmp);
        let mean = if c.is_empty() { 0.0 } else { c.iter().sum::<f32>() / c.len() as f32 };
        let ents: usize = self.units.values().map(|(k, i)| self.protos[*k].entities_of(i)).sum();
        let far = self.units.values().filter(|(_, i)| i.is_far()).count();
        let n = |k: usize| self.units.values().filter(|(kk, _)| *kk == k).count();
        format!(
            "war machines: {} drawn ({} STRIDERs, {} hover tanks, {} MBTs; {far} far), {ents} entities; drawing them {mean:.3} ms a frame mean, {:.3} worst; built in {:.0} ms\n",
            self.units.len(),
            n(STRIDER),
            n(HOVER),
            n(MBT),
            c.last().copied().unwrap_or(0.0),
            self.build_ms
        )
    }
}

/// Startup, after the war: the three kinds, built once.
pub fn init(
    mut commands: Commands,
    war: Option<NonSend<WarHost>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if war.is_none() {
        return;
    }
    let t = Instant::now();
    let strider = build_strider(StriderWeapon::Xm7, None);
    let mut hover = build_hover_tank(None);
    let mut mbt = build_mbt(MbtType::M1a2, None);
    // (their roots at identity: the unit's root carries the place)
    hover.update(&HoverLook { q: [0.0, 0.0, 0.0, 1.0], alive: true, ..HoverLook::default() }, 0.0, 0.0, None);
    mbt.update(&MbtLook { alive: true, ..MbtLook::default() }, 0.0, 0.0);
    let none = HashMap::default();
    let mut protos = [
        Proto::new(&strider.model, &mut meshes, &mut materials, &mut images, &none),
        Proto::new(&hover.model, &mut meshes, &mut materials, &mut images, &none),
        Proto::new(&mbt.model, &mut meshes, &mut materials, &mut images, &none),
    ];
    for p in &mut protos {
        p.far_shadows = false;
    }
    protos[HOVER].make_far(&hover.model, 0, MACHINE_NEAR as f64, &mut meshes);
    protos[MBT].make_far(&mbt.model, 0, MACHINE_NEAR as f64, &mut meshes);
    let d = MachineDraw {
        strider,
        hover,
        mbt,
        protos,
        units: HashMap::default(),
        cost: Vec::new(),
        build_ms: t.elapsed().as_secs_f64() * 1e3,
        note: 0,
    };
    info!(
        "war machines: STRIDER {} parts, hover tank {}, MBT {}; built in {:.0} ms",
        d.protos[0].meshes, d.protos[1].meshes, d.protos[2].meshes, d.build_ms
    );
    commands.queue(move |world: &mut World| world.insert_non_send(d));
}

/// `S.pose()` and the flags as the STRIDER's model reads them.
fn strider_look(s: &ngc_war::runaway::strider::Strider) -> StriderLook {
    use ngc_war::runaway::strider::{Mode, WEAPON};
    let p = s.pose();
    StriderLook {
        ground: p.ground,
        pelvis: p.pelvis,
        basis_f: p.basis.f,
        basis_u: p.basis.u,
        torso_f: p.torso.f,
        torso_u: p.torso.u,
        head: p.head,
        legs: p.legs.map(|l| LegJoints {
            hip: l.hip,
            knee: l.knee,
            hock: l.hock,
            toe: l.toe,
            foot_f: l.foot_f,
            n: l.n,
        }),
        arms: p.arms.map(|a| ArmJoints { sh: a.sh, elbow: a.elbow, hand: a.hand }),
        gun_pos: p.gun_pos,
        gun_f: p.gun.f,
        gun_u: p.gun.u,
        up: matches!(s.mode, Mode::Stand | Mode::Walk),
        head_yaw: p.head_yaw,
        head_pitch: p.head_pitch,
        armed: s.armed,
        hp_weapon: s.hp[WEAPON],
        c: s.c,
        alive: s.alive,
        dmg_taken: s.dmg_taken,
        glitch_gyro: s.glitch.gyro,
        glitch_arms: s.glitch.arms,
        id: s.id as f64,
    }
}

/// The model's root pose moved onto the unit's root (and the model's root put back to identity).
fn lift_root(model: &mut Model) -> Transform {
    let r = model.root;
    let tf = local(model, r);
    model.graph[r].position = ngc_core::three::Vector3::new(0.0, 0.0, 0.0);
    model.graph[r].set_quaternion(ngc_core::three::Quaternion::new(0.0, 0.0, 0.0, 1.0));
    model.graph[r].scale = ngc_core::three::Vector3::new(1.0, 1.0, 1.0);
    tf
}

/// Once a frame after the war's step: every machine within its draw range placed, the near ones posed.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    war: Option<NonSendMut<WarHost>>,
    draw: Option<NonSendMut<MachineDraw>>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    cam: Single<&Transform, crate::MainCam>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
) {
    let (Some(mut war), Some(mut draw)) = (war, draw) else { return };
    if !crate::war::draw_on() {
        return;
    }
    let d = &mut *draw;
    let t0 = Instant::now();
    let eye = cam.translation;
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    let Some(sim) = war.snap() else { return };
    let wt = war.time();
    let mut seen: std::collections::HashSet<u64> = Default::default();
    for m in sim.machines() {
        let k = match m.kind {
            "strider" => STRIDER,
            "hovertank" => HOVER,
            "mbt" => MBT,
            _ => continue,
        };
        let at = Vec3::new(m.pos[0] as f32, m.pos[1] as f32, m.pos[2] as f32);
        let dist = at.distance(eye) / war.zoom;
        if dist > if k == STRIDER { STRIDER_DRAW } else { TANK_DRAW } {
            continue;
        }
        seen.insert(m.id);
        if d.units.get(&m.id).is_some_and(|(kk, _)| *kk != k)
            && let Some((_, inst)) = d.units.remove(&m.id)
        {
            inst.despawn(&mut commands);
        }
        let far = k != STRIDER && wants_far(d.units.get(&m.id).is_none_or(|(_, i)| i.is_far()), dist, MACHINE_NEAR);
        // the kind's model posed for this machine (only when near: far, its place is enough)
        let root_tf = match (k, m.parts) {
            (STRIDER, MachineParts::Strider(s)) => {
                d.strider.update(&strider_look(s), dt, wt);
                Transform::default()
            }
            (HOVER, MachineParts::Hover(h)) => {
                let look = HoverLook {
                    p: h.p,
                    q: h.q,
                    turret_yaw: h.turret_yaw,
                    gun_pitch: h.gun_pitch,
                    fan: h.fan,
                    alive: h.alive,
                    yaw: h.yaw(),
                };
                if far {
                    let q = Quat::from_xyzw(h.q[0] as f32, h.q[1] as f32, h.q[2] as f32, h.q[3] as f32).normalize();
                    Transform::from_translation(Vec3::new(h.p[0] as f32, h.p[1] as f32, h.p[2] as f32)).with_rotation(q)
                } else {
                    d.hover.update(&look, dt, wt, None);
                    lift_root(&mut d.hover.model)
                }
            }
            (MBT, MachineParts::Mbt { pos, yaw, pitch, roll, turret_yaw, gun_pitch, wheel_spin }) => {
                let look = MbtLook { p: pos, yaw, pitch, roll, wheel_spin, turret_yaw, gun_pitch, alive: m.alive };
                if far {
                    Transform::from_translation(Vec3::new(pos[0] as f32, pos[1] as f32, pos[2] as f32))
                        .with_rotation(Quat::from_rotation_y(yaw as f32))
                } else {
                    d.mbt.update(&look, dt, wt);
                    lift_root(&mut d.mbt.model)
                }
            }
            _ => continue,
        };
        let MachineDraw { units, protos, strider, hover, mbt, .. } = d;
        let model: &Model = match k {
            STRIDER => &strider.model,
            HOVER => &hover.model,
            _ => &mbt.model,
        };
        let proto = &mut protos[k];
        let fresh = !units.contains_key(&m.id);
        let (_, inst) = units.entry(m.id).or_insert_with(|| {
            let inst = if far {
                proto.spawn_far(&mut commands, root_tf, model, 0, MACHINE_NEAR as f64, &mut meshes)
            } else {
                proto.spawn(&mut commands, root_tf)
            };
            (k, inst)
        });
        if let Ok((mut t, _)) = objects.get_mut(inst.root)
            && *t != root_tf
        {
            *t = root_tf;
        }
        if fresh {
            continue;
        }
        if far {
            proto.far(inst, &mut commands, model, 0, MACHINE_NEAR as f64, &mut meshes);
            continue;
        }
        if inst.is_far() {
            proto.near(inst, &mut commands);
            continue;
        }
        proto.pose(model, inst, &mut objects);
    }
    let gone: Vec<u64> = d.units.keys().filter(|id| !seen.contains(id)).copied().collect();
    for id in gone {
        if let Some((_, inst)) = d.units.remove(&id) {
            inst.despawn(&mut commands);
        }
    }
    crate::war::keep(&mut d.cost, (t0.elapsed().as_secs_f64() * 1e3) as f32);
    d.note += 1;
    if d.note % 60 == 1 {
        war.notes.insert("machines", d.summary());
    }
}
