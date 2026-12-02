//! The ground war's people on screen (`--war`): every Marine of the ground war (`Sim::marines()`) and every figure of
//! the people's pool (`Sim::squads()`: the troops on a transport's ramp, walking off, holding an island) as the
//! rotary module's figure (ngc-infantry `figures.rs`: figures.js `buildMarine`, the "lite" six-mesh man the JS's
//! marinefigure.js draws a Marine with until he is near, and `buildMachine` for the RUNAWAY's crews), one model per
//! kind shared by all ([`Proto`], wearing people.rs's person material).
//!
//! Each frame every man is placed at his body (`MarBody`: place, heading) and, within [`POSE_NEAR`] of the camera,
//! posed (figures.js `pose(state, phase)`: marinefigure.js `poseFull`'s mapping of the body to the figure's states:
//! dead, prone, kneel / aim when crouched, run above 2 m/s, walk above 0.3, stand). Beyond it (with a margin) he is
//! one mesh a material in his state's first frame ([`Proto::far`]); a ground war Marine beyond [`MARINE_DRAW`]
//! (groundwar.js `GW_T.DRAW.marine`) is not drawn. An evacuated Marine is not drawn; a figure of the pool that has
//! become a ground war Marine (`gw`) is drawn as that Marine.
//!
//! **The full soldier** ([`full`]): the nearest TASK FORCE Marines within [`FULL_NEAR`] (at most [`FULL_MAX`]) are
//! soldiermodel.js's skinned Marine with his M16A1 (marinefigure.js `setDetail('full')` at its 'low' detail),
//! posed by `pose_skeleton` from his body as groundwar.js `renderUnits` poses him; their lite figures are hidden.
//!
//! **Not drawn**: the machines (`machines()`: the STRIDER, the hover tank, the MBT: their models are another agent's
//! port, `ngc/native-models-war`); the lite figures' weapons; the full soldier's weapon changes (the LAW, the M203).

use crate::model::{ModelMaterial, Spawned, spawn_model};
use crate::war::{Views, WarHost};
use crate::warmodel::{Inst, Proto, wants_far};
use bevy::ecs::system::SystemState;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_core::three::{Euler, Vector3};
use ngc_infantry::figures::{EquipmentProfile, Figure, FigureLibrary, GroundProfile};
use ngc_infantry::humanfig::HumanFigures;
use ngc_infantry::soldiermodel::{self, Skeleton};
use std::time::Instant;

/// groundwar.js `GW_T.DRAW.marine`: a ground war Marine farther than this from the camera (m) is not drawn.
pub const MARINE_DRAW: f32 = 520.0;

/// Within this distance of the camera (m) a man is posed each frame.
pub const POSE_NEAR: f32 = 250.0;

/// The figure's states (figures.js `pose`), in the order their far meshes are keyed.
const STATES: [&str; 9] = ["stand", "walk", "run", "kneel", "aim", "prone", "dead", "seated", "hold"];

/// Who is drawn: a ground war Marine (by id) or a figure of the pool (squad id, index).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Who {
    Marine(u64),
    Fig(u64, usize),
}

pub struct GroundDraw {
    /// the TASK FORCE's Marine and the RUNAWAY's machine crewman
    figs: [Figure; 2],
    protos: [Proto; 2],
    humans: HumanFigures,
    /// the Marine was built on the native crowd profiles and his ground poses are prepared ([`native_crowd`])
    ground: bool,
    men: HashMap<Who, (usize, Inst)>,
    placed: usize,
    posed: usize,
    cost: Vec<f32>,
    build_ms: f64,
    note: u32,
}

impl GroundDraw {
    fn summary(&self) -> String {
        let mut c = self.cost.clone();
        c.sort_by(f32::total_cmp);
        let mean = if c.is_empty() { 0.0 } else { c.iter().sum::<f32>() / c.len() as f32 };
        let ents: usize = self.men.values().map(|(k, i)| self.protos[*k].entities_of(i)).sum();
        let far = self.men.values().filter(|(_, i)| i.is_far()).count();
        format!(
            "war people: {} men drawn ({} posed within {POSE_NEAR} m, {far} far: one mesh a material in the state's first frame), {ents} entities; drawing them {mean:.3} ms a frame mean, {:.3} worst; figures built in {:.0} ms\n",
            self.placed,
            self.posed,
            c.last().copied().unwrap_or(0.0),
            self.build_ms
        )
    }
}

/// Startup (exclusive), after the war: the two figures, their person materials, their shared meshes.
/// Whether the war's lite Marine is built on the native crowd profiles: the M16 at its real 0.9995 m (the JS's crowd
/// rifle is 1.180 m) with the hands fitted to it, and kneeling and prone poses that lie on the ground (the JS's sink
/// 0.125 m and 0.857 m into it). `NGC_CROWD=js` restores the source's.
pub fn native_crowd() -> bool {
    static N: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *N.get_or_init(|| !std::env::var("NGC_CROWD").is_ok_and(|v| v == "js"))
}

/// One figure posed for a man: the figure's own pose, and for the Marine on the native ground profile his prepared
/// kneeling and prone poses in place of the source's (the call only switches which baked part is shown).
fn pose_fig(fig: &mut Figure, kind: usize, st: &str, ph: f64, humans: &mut HumanFigures, ground: bool) {
    fig.pose(st, ph, humans);
    if kind == 0 && ground && matches!(st, "kneel" | "aim" | "prone") {
        let _ = fig.pose_lite_with_ground_profile(st, ph, GroundProfile::NativeGroundContact);
    }
}

pub fn init(world: &mut World) {
    if world.get_non_send::<WarHost>().is_none() {
        return;
    }
    let t = Instant::now();
    let mut humans = HumanFigures::new();
    let mut lib = FigureLibrary::default();
    // (native departures, Sol's CDX-20261117-063: the crowd's rifle at its real length with fitted hands, and
    // kneeling and prone poses that lie on the ground; both prepared here, before the model is imported)
    let (marine, ground) = if native_crowd() {
        match lib.build_marine_with_equipment(0, 1.0, &mut humans, EquipmentProfile::NativeFixedM16) {
            Ok(mut f) => {
                let ground = lib.prepare_ground_contacts(&mut f, &mut humans);
                if let Err(e) = ground {
                    warn!("war people: the ground-contact poses were not prepared ({e:?}): the source's are used");
                }
                (f, ground.is_ok())
            }
            Err(e) => {
                warn!("war people: the native crowd equipment was refused ({e:?}): the source's Marine is used");
                (lib.build_marine(0, 1.0, &mut humans), false)
            }
        }
    } else {
        (lib.build_marine(0, 1.0, &mut humans), false)
    };
    let machine = lib.build_machine(1.0);
    let mut person = HashMap::default();
    for f in [&marine, &machine] {
        for m in &f.model.materials {
            if crate::people::owns(m) && !person.contains_key(&m.key) {
                person.insert(m.key.clone(), crate::people::material(world, m));
            }
        }
    }
    let mut state: SystemState<(ResMut<Assets<Mesh>>, ResMut<Assets<ModelMaterial>>, ResMut<Assets<Image>>)> =
        SystemState::new(world);
    let Ok((mut meshes, mut materials, mut images)) = state.get_mut(world) else { return };
    let protos = [
        Proto::new(&marine.model, &mut meshes, &mut materials, &mut images, &person),
        Proto::new(&machine.model, &mut meshes, &mut materials, &mut images, &person),
    ];
    let mut protos = protos;
    for p in &mut protos {
        p.far_shadows = false;
    }
    let build_ms = t.elapsed().as_secs_f64() * 1e3;
    info!(
        "war people: the lite Marine ({} parts) and the machine crewman ({} parts) built in {build_ms:.0} ms; the Marine's rifle and low poses: {}",
        protos[0].meshes,
        protos[1].meshes,
        if ground { "native (NGC_CROWD=js for the source's)" } else { "the source's" }
    );
    world.insert_non_send(GroundDraw {
        figs: [marine, machine],
        protos,
        humans,
        ground,
        men: HashMap::default(),
        placed: 0,
        posed: 0,
        cost: Vec::new(),
        build_ms,
        note: 0,
    });
}

/// marinefigure.js `poseFull`'s states for a Marine's body.
fn state_of(b: &ngc_war::groundwar::groundsim::MarBody, firing: bool) -> &'static str {
    if !b.alive {
        "dead"
    } else if b.stance == "prone" {
        "prone"
    } else if b.stance == "crouch" {
        if firing { "aim" } else { "kneel" }
    } else if b.speed > 2.0 {
        "run"
    } else if b.speed > 0.3 {
        "walk"
    } else {
        "stand"
    }
}

/// Once a frame after the war's step.
pub fn draw(
    mut commands: Commands,
    war: Option<NonSendMut<WarHost>>,
    draw: Option<NonSendMut<GroundDraw>>,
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
    let Some(sim) = war.snap() else { return };
    // (who, kind, place, heading, the figure's state and phase)
    let mut list: Vec<(Who, usize, Vec3, f32, &'static str, f64)> = Vec::new();
    for m in sim.marines() {
        if m.evac {
            continue;
        }
        let b = m.body;
        let firing = m.ai.is_some_and(|a| a.fire.is_some());
        // (placed between the two snapshots: war.rs)
        let (p, yaw) = war.man(m.id).unwrap_or(([b.x, b.y, b.z], b.yaw));
        let at = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
        // groundwar.js `renderUnits`: a Marine farther than `GW_T.DRAW.marine` from the camera is not drawn
        if at.distance(eye) / war.zoom > MARINE_DRAW {
            continue;
        }
        list.push((Who::Marine(m.id), usize::from(m.side == 2), at, yaw as f32, state_of(b, firing), b.gait));
    }
    {
        for q in &sim.squads {
            for (k, f) in q.figs.iter().enumerate() {
                if !f.visible || f.gw {
                    continue;
                }
                let st = match f.st {
                    ngc_war::squad::FigSt::Run | ngc_war::squad::FigSt::Path => "run",
                    ngc_war::squad::FigSt::Hold | ngc_war::squad::FigSt::Guard => "kneel",
                    ngc_war::squad::FigSt::Aboard => "seated",
                    _ => "walk",
                };
                let at = Vec3::new(f.pos[0] as f32, f.pos[1] as f32, f.pos[2] as f32);
                list.push((Who::Fig(q.id, k), usize::from(q.machine), at, f.yaw as f32, st, f.pose.1));
            }
        }
    }
    let (mut placed, mut posed) = (0, 0);
    let mut seen: std::collections::HashSet<Who> = Default::default();
    for (who, kind, at, yaw, st, ph) in list {
        seen.insert(who);
        let tf = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
        let GroundDraw { men, protos, figs, humans, ground, .. } = d;
        if men.get(&who).is_some_and(|(k, _)| *k != kind)
            && let Some((_, inst)) = men.remove(&who)
        {
            inst.despawn(&mut commands);
        }
        let dist = at.distance(eye) / war.zoom;
        let far = wants_far(men.get(&who).is_none_or(|(_, i)| i.is_far()), dist, POSE_NEAR);
        // the far meshes: the figure in this state (its first frame), one set a state
        let skey = STATES.iter().position(|s| *s == st).unwrap_or(0) as u64;
        if far && !protos[kind].has_far(skey) {
            pose_fig(&mut figs[kind], kind, st, 0.0, humans, *ground);
        }
        let (_, inst) = men.entry(who).or_insert_with(|| {
            let inst = if far {
                protos[kind].spawn_far(&mut commands, tf, &figs[kind].model, skey, POSE_NEAR as f64, &mut meshes)
            } else {
                protos[kind].spawn(&mut commands, tf)
            };
            (kind, inst)
        });
        if let Ok((mut t, _)) = objects.get_mut(inst.root)
            && *t != tf
        {
            *t = tf;
        }
        placed += 1;
        if far {
            protos[kind].far(inst, &mut commands, &figs[kind].model, skey, POSE_NEAR as f64, &mut meshes);
            continue;
        }
        if inst.is_far() {
            // (his hierarchy is made this frame, at rest: posed from the next)
            protos[kind].near(inst, &mut commands);
            continue;
        }
        posed += 1;
        pose_fig(&mut figs[kind], kind, st, ph, humans, *ground);
        protos[kind].pose(&figs[kind].model, inst, &mut objects);
    }
    let gone: Vec<Who> = d.men.keys().filter(|w| !seen.contains(w)).copied().collect();
    for w in gone {
        if let Some((_, inst)) = d.men.remove(&w) {
            inst.despawn(&mut commands);
        }
    }
    d.placed = placed;
    d.posed = posed;
    crate::war::keep(&mut d.cost, (t0.elapsed().as_secs_f64() * 1e3) as f32);
    d.note += 1;
    if d.note % 60 == 1 {
        war.notes.insert("people", d.summary());
    }
}

/// Within this distance of the camera (m) a TASK FORCE Marine is the full soldier (the brief's line; the JS's
/// `GW_T.DRAW.marineFull` is 140 m), at most [`FULL_MAX`] at once, the nearest first.
pub const FULL_NEAR: f32 = 40.0;
pub const FULL_MAX: usize = 12;

/// One full soldier of the pool (marinefigure.js `setDetail('full')`: soldiermodel.js's Marine at its 'low' detail
/// with his M16A1, skinned on the rig), and whom he shows.
struct Full {
    sk: Skeleton,
    spawned: Spawned,
    who: Option<u64>,
    /// the dead lie still (posed once: groundwar.js `posedDead`)
    dead_posed: bool,
    shown: bool,
    /// the weapon his skeleton carries now (the draw key)
    weapon: Option<String>,
}

/// The full soldiers, built at load (war3: the whole pool, so that no frame in play pays the 60 to 90 ms of building
/// one), reused man to man.
pub struct FullPool {
    men: Vec<Full>,
    figures: HumanFigures,
    cost: Vec<f32>,
    build_ms: f64,
    most: usize,
    note: u32,
    /// frames posed (the nearest [`FULL_EVERY`] each frame, the rest on alternate frames), and men posed from the
    /// war's rich model (`snap::Marine::soldier`) against the cheap pose from his body
    frame: u64,
    rich: u64,
    cheap: u64,
}

/// The nearest this many full soldiers are posed every frame; the others every other frame (war3).
pub const FULL_EVERY: usize = 4;

impl FullPool {
    fn summary(&self) -> String {
        let mut c = self.cost.clone();
        c.sort_by(f32::total_cmp);
        let mean = if c.is_empty() { 0.0 } else { c.iter().sum::<f32>() / c.len() as f32 };
        format!(
            "war full soldiers: {} built at load ({:.0} ms), {} shown now, the most at once {}; posing them {mean:.3} ms a frame mean, {:.3} worst (the nearest {FULL_EVERY} each frame, the rest every other); poses from the war's rich model {}, from the body {}\n",
            self.men.len(),
            self.build_ms,
            self.men.iter().filter(|f| f.who.is_some()).count(),
            self.most,
            c.last().copied().unwrap_or(0.0),
            self.rich,
            self.cheap
        )
    }
}

/// Startup, after the war: the pool, every one of its [`FULL_MAX`] soldiers built (and hidden) now.
pub fn init_full(world: &mut World) {
    if world.get_non_send::<WarHost>().is_none() {
        return;
    }
    let t = Instant::now();
    let mut figures = HumanFigures::new();
    let mut men = Vec::new();
    let mut state: SystemState<(Commands, ResMut<Assets<Mesh>>, ResMut<Assets<ModelMaterial>>, ResMut<Assets<Image>>)> =
        SystemState::new(world);
    {
        let Ok((mut commands, mut meshes, mut materials, mut images)) = state.get_mut(world) else { return };
        for seed in 0..FULL_MAX as u64 {
            let o = serde_json::json!({ "camo": if seed % 5 == 4 { "og107" } else { "erdl" }, "seed": seed + 1, "weapon": "M16A1", "detail": "low" });
            let sk = soldiermodel::build_marine(&o, &mut figures);
            let spawned = spawn_model(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &sk.model,
                (Transform::default(), Name::new("war marine")),
            );
            // (spawn_model gives the root its own Visibility: hidden after it, as people.rs does)
            commands.entity(spawned.root).insert(Visibility::Hidden);
            men.push(Full { sk, spawned, who: None, dead_posed: false, shown: false, weapon: Some("M16A1".into()) });
        }
    }
    state.apply(world);
    let build_ms = t.elapsed().as_secs_f64() * 1e3;
    info!("war people: {FULL_MAX} full soldiers built at load in {build_ms:.0} ms");
    world.insert_non_send(FullPool {
        men,
        figures,
        cost: Vec::new(),
        build_ms,
        most: 0,
        note: 0,
        frame: 0,
        rich: 0,
        cheap: 0,
    });
}

/// Once a frame after [`draw`]: the nearest TASK FORCE Marines within [`FULL_NEAR`] as full soldiers, their lite
/// figures hidden. A man on the war's rich branch (`snap::Marine::soldier`: ngc-infantry's `PoseSource`, CDX-032
/// item 3) is posed from it: its pose, not down, the LAW drawn when his AI fires one and he has one, else the source's
/// weapon; the others as groundwar.js `renderUnits` poses them from the body (`poseFull`: stance and its blend, speed,
/// gait phase, down when not able, down the sights while his AI fires or within 1.5 s of his last shot, `firedT`, the
/// aim's pitch). The standing grip is the program's (`people::grip_profile()`).
#[allow(clippy::too_many_arguments)]
pub fn full(
    mut war: Option<NonSendMut<WarHost>>,
    draw: Option<NonSendMut<GroundDraw>>,
    pool: Option<NonSendMut<FullPool>>,
    time: Res<Time>,
    ground: Res<crate::huey::Ground>,
    cam: Single<&Transform, crate::MainCam>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut MeshMaterial3d<ModelMaterial>, &mut Visibility), With<Mesh3d>>,
) {
    let (Some(w), Some(draw), Some(mut pool)) = (war.as_mut(), draw, pool) else { return };
    if !crate::war::draw_on() {
        return;
    }
    let t0 = Instant::now();
    let eye = cam.translation;
    let p = &mut *pool;
    p.frame += 1;
    // the nearest, nearest first
    let Some(sim) = w.snap() else { return };
    let mut near: Vec<(u64, f32)> = sim
        .marines
        .iter()
        .filter(|m| m.side == 1 && !m.evac)
        .map(|m| {
            let (bp, _) = w.man(m.id).unwrap_or(([m.body.x, m.body.y, m.body.z], m.body.yaw));
            (m.id, Vec3::new(bp[0] as f32, bp[1] as f32, bp[2] as f32).distance(eye))
        })
        .filter(|(_, d)| *d < FULL_NEAR)
        .collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    near.truncate(FULL_MAX);
    let want: Vec<u64> = near.iter().map(|(id, _)| *id).collect();
    for f in &mut p.men {
        if f.who.is_some_and(|id| !want.contains(&id)) {
            f.who = None;
        }
    }
    for id in &want {
        if p.men.iter().any(|f| f.who == Some(*id)) {
            continue;
        }
        if let Some(f) = p.men.iter_mut().find(|f| f.who.is_none()) {
            f.who = Some(*id);
            f.dead_posed = false;
        }
    }
    let dt = time.delta_secs_f64().clamp(1e-3, 0.05);
    let mut zone = ground.0.lock().expect("ground");
    let mut shown = 0;
    let FullPool { men, figures, frame, rich, cheap, .. } = p;
    for (k, f) in men.iter_mut().enumerate() {
        let m = f.who.and_then(|id| sim.marines.iter().find(|m| m.id == id));
        let vis = m.is_some();
        if vis != f.shown {
            f.shown = vis;
            if let Ok((_, mut v)) = objects.get_mut(f.spawned.root) {
                *v = if vis { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        let Some(m) = m else { continue };
        shown += 1;
        let b = &m.body;
        let (bp, byaw) = w.man(m.id).unwrap_or(([b.x, b.y, b.z], b.yaw));
        if !b.alive && f.dead_posed {
            continue;
        }
        // the nearest FULL_EVERY each frame, the rest every other frame (their place still every frame)
        let rank = want.iter().position(|id| Some(*id) == f.who).unwrap_or(k);
        let root = f.sk.bone("root");
        f.sk.model.graph[root].position = Vector3::new(bp[0], bp[1], bp[2]);
        f.sk.model.graph[root].set_rotation(Euler::xyz(0.0, byaw, 0.0));
        if rank >= FULL_EVERY && (*frame + k as u64) % 2 == 1 && b.alive {
            crate::model::sync(&f.sk.model, &mut f.spawned, &mut objects, &mut parts, &mut materials);
            continue;
        }
        let ai = m.ai.as_ref();
        let (pose, key) = match (&m.soldier, b.alive) {
            (Some(s), true) => {
                *rich += 1;
                let mut pose = s.source.pose.clone();
                pose["down"] = serde_json::json!(false);
                let law = ai.is_some_and(|a| a.fire.as_deref() == Some("law")) && m.laws > 0.0;
                let key = if law { Some("M72A2".to_string()) } else { s.source.weapon.clone() };
                if law && s.source.weapon.as_deref() != Some("M72A2") {
                    pose["cls"] = serde_json::json!("law");
                }
                (pose, key)
            }
            _ => {
                *cheap += 1;
                let firing = ai.is_some_and(|a| a.fire.is_some()) || m.fired_t < 1.5;
                let pitch = ai.and_then(|a| a.aim).map_or(0.0, |a| {
                    (a[1] - (b.y + 1.5)).atan2(((a[0] - b.x).powi(2) + (a[2] - b.z).powi(2)).sqrt()).clamp(-0.6, 0.6)
                });
                let st = if b.stance_t.is_nan() { 1.0 } else { b.stance_t };
                let pose = soldiermodel::make_pose(&serde_json::json!({
                    "stance": b.stance, "stanceFrom": b.stance_from, "stanceTo": b.stance_to, "stanceT": st,
                    "speed": b.speed, "gaitPhase": b.gait, "down": !b.able,
                    "gait": if b.speed > 3.5 { "sprint" } else if b.speed > 2.0 { "run" } else { "walk" },
                    "cls": "rifle", "ads": if firing { 1 } else { 0 }, "aimPitch": pitch,
                }));
                (pose, f.weapon.clone())
            }
        };
        if key != f.weapon {
            f.sk.set_weapon(key.as_deref(), figures);
            f.weapon = key;
        }
        let mut sample = |sx: f64, sz: f64| zone.exact(sx, sz).max(0.0);
        soldiermodel::pose_skeleton_with_profile(
            &mut f.sk,
            &pose,
            dt,
            Some(&mut sample),
            figures,
            crate::people::grip_profile(),
        );
        f.dead_posed = !b.alive;
        crate::model::sync(&f.sk.model, &mut f.spawned, &mut objects, &mut parts, &mut materials);
    }
    drop(zone);
    // the lite figures of the men shown full are hidden
    let full: Vec<u64> = p.men.iter().filter_map(|f| f.who).collect();
    for (who, (_, inst)) in draw.men.iter() {
        let Who::Marine(id) = who else { continue };
        let want = if full.contains(id) { Visibility::Hidden } else { Visibility::Inherited };
        if let Ok((_, mut v)) = objects.get_mut(inst.root)
            && *v != want
        {
            *v = want;
        }
    }
    p.most = p.most.max(shown);
    crate::war::keep(&mut p.cost, (t0.elapsed().as_secs_f64() * 1e3) as f32);
    p.note += 1;
    if p.note % 60 == 1 {
        let s = p.summary();
        w.notes.insert("people full", s);
    }
}
