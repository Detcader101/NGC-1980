//! The war's fire on screen (`--war`): what is in flight, and what the step did.
//!
//! **In flight** (`rounds()`, `sams()`, `ground_rounds()`): each round a streak along its velocity, from one shared
//! mesh and three shared materials (tracer orange, missile white, the ground war's smaller tracer), in a pool of
//! entities reused frame to frame (nothing spawned or freed while the count holds). A missile's motor (an `aam`, a
//! rocket, a SAM) leaves fx.js's smoke trail (`fx.trail`) every 50 ms within [`TRAIL_FAR`] of the camera.
//!
//! **The step's events** (`events()`, read only after a step that ran: `WarHost::fresh`) through fxdraw.rs's
//! `Effects` (`fx.explode` and its kin, called as war.js calls them at the same moments; fxdraw.rs then steps and
//! draws them):
//! - a round's end (`WarFx::Impact`), war.js `updateProj`: bullets `fx.impact` (metal on a hit, water or ground);
//!   `aam` `explode(1.3, debris 3)`, rocket `explode(1.1, debris 2)`, bomb `explode(2.8, debris 8, crater 3.6, fire
//!   20 on land)`, shell `explode(2.4, debris 5, crater 3)`, flak `fx.flak`;
//! - a shot (`WarFx::Shot`): a muzzle flash (`fx.flash`, 0.6) within [`FLASH_FAR`];
//! - a destruction (`WarFx::Destroyed`): an aircraft `explode(0.9, debris 3)` and a fire that follows it down
//!   (`fx.burn`, moved with the unit each frame until it is gone); a ship's gun `explode(1.4, debris 5)`; an island's
//!   structure `explode(3, fire 90 / 25 for a gun, debris 15, crater 2.4)`; a ship going down: war.js's six deck
//!   explosions at once and four fires on her deck that sail with her;
//! - a unit falling (`UnitState::Dying`, in the air): fx.js's smoke trail behind it;
//! - the ground war's events: 'shot' a small flash within 400 m, 'impact' `fx.impact`, 'blast' and 'destroyed'
//!   explosions.
//!
//! Not here: the sounds (step 7), war.js's `boomAt` (the camera's shake), the debris and scorch decals (fxdraw.rs does
//! not draw ngc-fx's decals or debris yet), the RenderKit fire slots (fxdraw.rs does not draw `fx.rk`: a fire shows
//! its smoke).

use crate::huey::Ground;
use crate::model::{ModelMaterial, model_material_of};
use crate::war::{Views, WarHost};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_fx::fx::{ExplodeOpts, Impact};
use ngc_fx::{EmitterId, Host};
use ngc_sim::view::GroundEvent;
use ngc_sim::{UnitClass, UnitState};
use ngc_war::tick::HitT;
use ngc_war::war::WarFx;

/// Muzzle flashes farther than this from the camera (m) are not made.
pub const FLASH_FAR: f64 = 2500.0;
/// Smoke trails farther than this (m) are not made.
pub const TRAIL_FAR: f64 = 4000.0;

// fx-streaks (the effects agent): main.js's ground as the effects ask for it is fxdraw.rs's public host
use crate::fxdraw::FxHost;

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Tracer,
    Missile,
    Small,
}

/// The streaks' pool, the fires that follow units, the effects' dice and the counts.
pub struct FireDraw {
    mesh: Handle<Mesh>,
    mats: [Handle<ModelMaterial>; 3],
    pool: Vec<Entity>,
    /// streaks shown at the last frame
    shown: usize,
    /// fires following a unit: (emitter, unit id, offset in the unit's frame)
    fires: Vec<(EmitterId, u64, Vec3)>,
    dice: Mulberry32,
    trail_t: f64,
    /// what was made over the run (by kind) and the most streaks at once
    made: HashMap<&'static str, usize>,
    most: usize,
    note_t: f64,
}

impl FireDraw {
    fn summary(&self) -> String {
        let mut m: Vec<String> = self.made.iter().map(|(k, n)| format!("{k} {n}")).collect();
        m.sort();
        format!(
            "war fire: {} streaks in flight now (the most {}), {} fires following units; made since the start: {}\n",
            self.shown,
            self.most,
            self.fires.len(),
            m.join(", ")
        )
    }
    fn count(&mut self, k: &'static str) {
        *self.made.entry(k).or_default() += 1;
    }
}

fn glow(rgb: u32, k: f64) -> ngc_geo::Material {
    ngc_geo::Material {
        kind: ngc_geo::MaterialKind::Basic,
        color: ngc_core::three::Color::from_hex(rgb as f64),
        emissive: ngc_core::three::Color::from_hex(rgb as f64),
        emissive_intensity: k,
        ..ngc_geo::Material::default()
    }
}

/// Startup, after the war: the streak's mesh and materials.
pub fn init(
    mut commands: Commands,
    war: Option<NonSend<WarHost>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
) {
    if war.is_none() {
        return;
    }
    let none = HashMap::default();
    // a unit streak along -z (Transform::looking_to points -z along the flight), scaled to its length
    let mesh = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let mats = [
        materials.add(model_material_of(&glow(0xffa040, 9.0), &none)),
        materials.add(model_material_of(&glow(0xf4f0e8, 4.0), &none)),
        materials.add(model_material_of(&glow(0xffc070, 5.0), &none)),
    ];
    let d = FireDraw {
        mesh,
        mats,
        pool: Vec::new(),
        shown: 0,
        fires: Vec::new(),
        dice: Mulberry32::new(0x1980_f12e),
        trail_t: 0.0,
        made: HashMap::default(),
        most: 0,
        note_t: 0.0,
    };
    commands.queue(move |world: &mut World| world.insert_non_send(d));
}

fn v(p: Vector3) -> [f64; 3] {
    [p.x, p.y, p.z]
}
fn dist(a: [f64; 3], b: Vec3) -> f64 {
    let (x, y, z) = (a[0] - b.x as f64, a[1] - b.y as f64, a[2] - b.z as f64);
    (x * x + y * y + z * z).sqrt()
}

/// Once a frame after the war's step, before fxdraw.rs steps the effects.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    war: Option<NonSendMut<WarHost>>,
    fire: Option<NonSendMut<FireDraw>>,
    effects: Option<ResMut<crate::fxdraw::Effects>>,
    ground: Res<Ground>,
    time: Res<Time>,
    cam: Single<&Transform, crate::MainCam>,
    mut streaks: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<ModelMaterial>), Without<Camera3d>>,
) {
    let (Some(mut war), Some(mut fire)) = (war, fire) else { return };
    if !crate::war::draw_on() {
        return;
    }
    let f = &mut *fire;
    let eye = cam.translation;
    let Some(sim) = war.snap() else { return };
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);

    // ---- in flight: one streak each, at the frame's shown time (a step late, as everything else: back along its
    // velocity from the newest snapshot by `tau`); its length (None: what the eye keeps of 1/30 s, 1 to 14 m)
    let tau = war.tau;
    let back = |p: [f64; 3], v: [f64; 3]| [p[0] + v[0] * tau, p[1] + v[1] * tau, p[2] + v[2] * tau];
    let mut list: Vec<([f64; 3], [f64; 3], Look, f64, Option<f64>)> = Vec::new();
    for r in sim.rounds() {
        let look = match r.kind {
            "aam" | "rocket" => Look::Missile,
            _ => Look::Tracer,
        };
        let w = match r.kind {
            "bomb" | "shell" => 0.35,
            "aam" | "rocket" => 0.3,
            _ => 0.12,
        };
        // NATIVE (NGC_ROUNDS=real, findings/native-scale.md section 5): a real tracer is a streak
        // `scale::streak(speed)` long (at 850 m/s a dot is not seen), and not drawn after its trace burns out
        // (`rounds::tracer_time`; 2 s for a ball with no figure read, as the scale agent says)
        let len = match r.ball {
            Some(b) if look == Look::Tracer && !matches!(r.kind, "bomb" | "shell") => {
                // ---- appmodes1: only the tracers of a belt's mix are seen (sim5 `Round::tracer`: the M60's and the
                // M2's four ball to one tracer); a ball round flies on unseen
                if !r.tracer {
                    continue;
                }
                // ---- end appmodes1
                let burn = ngc_air::rounds::tracer_time(b).unwrap_or(2.0);
                if r.age + tau > burn {
                    continue;
                }
                let sp = (r.vel[0] * r.vel[0] + r.vel[1] * r.vel[1] + r.vel[2] * r.vel[2]).sqrt();
                Some(crate::scale::streak(sp))
            }
            _ => None,
        };
        list.push((back(r.pos, r.vel), r.vel, look, w, len));
    }
    for m in sim.sams() {
        let v = [m.dir[0] * m.speed, m.dir[1] * m.speed, m.dir[2] * m.speed];
        list.push((back(m.pos, v), v, Look::Missile, 0.45, None));
    }
    for g in sim.ground_rounds() {
        let w = if g.big { 0.15 } else { 0.06 };
        list.push((back(g.pos, g.vel), g.vel, if g.grenade { Look::Missile } else { Look::Small }, w, None));
    }
    // fx-streaks (the effects agent): every round but a missile's body is fxdraw.rs's one round streak
    // (`Effects::push_streak`: a white-hot core in the round's glow, held `fxdraw::STREAK_PX` wide at range and a point end-on);
    // the pool below draws the missiles' bodies only
    let all = list.len();
    let mut effects = effects;
    if let Some(e) = effects.as_mut() {
        for &(p, vel, look, w, real) in list.iter().filter(|r| r.2 != Look::Missile) {
            let sp = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
            let len = real.unwrap_or((sp / 30.0).clamp(1.0, 14.0)) as f32;
            let col = if look == Look::Small { [1.0, 0.75, 0.44, 1.0] } else { [1.0, 0.63, 0.25, 1.0] };
            let at = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
            let dir = Vec3::new(vel[0] as f32, vel[1] as f32, vel[2] as f32);
            e.push_streak(at, dir, len, col, (w as f32 * 1.8).max(0.12));
        }
    }
    list.retain(|r| r.2 == Look::Missile);
    // (end fx-streaks)
    while f.pool.len() < list.len() {
        let e = commands
            .spawn((
                Mesh3d(f.mesh.clone()),
                MeshMaterial3d(f.mats[0].clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .id();
        f.pool.push(e);
    }
    for (k, &e) in f.pool.iter().enumerate() {
        let Ok((mut tf, mut vis, mut mat)) = streaks.get_mut(e) else { continue };
        let Some(&(p, vel, look, w, real)) = list.get(k) else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        let sp = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
        // a tracer's streak: what the eye keeps of 1/30 s of its flight; a missile's body 3 m
        let len = real.unwrap_or(if look == Look::Missile { 3.0 } else { (sp / 30.0).clamp(1.0, 14.0) });
        let at = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
        let dir =
            if sp > 1e-3 { Vec3::new(vel[0] as f32, vel[1] as f32, vel[2] as f32) / sp as f32 } else { Vec3::NEG_Z };
        // (the streak trails behind the round: its centre half a length back)
        *tf = Transform::from_translation(at - dir * (len as f32 * 0.5))
            .looking_to(dir, if dir.y.abs() > 0.99 { Vec3::X } else { Vec3::Y })
            .with_scale(Vec3::new(w as f32, w as f32, len as f32));
        let want = &f.mats[look as usize];
        if mat.0 != *want {
            mat.0 = want.clone();
        }
        if *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        }
    }
    f.shown = all;
    f.most = f.most.max(all);

    let Some(mut effects) = effects else { return };
    let fx = &mut effects.fx;
    let host = FxHost(&ground);
    let d = &mut f.dice;

    // ---- missiles' smoke, falling aircraft's smoke
    f.trail_t -= dt;
    if f.trail_t <= 0.0 {
        f.trail_t = 0.05;
        for &(p, _, look, ..) in &list {
            if look == Look::Missile && dist(p, eye) < TRAIL_FAR {
                fx.trail(d, p[0], p[1], p[2], 0.8);
            }
        }
        for u in sim.units() {
            if u.state == UnitState::Dying && matches!(u.class, UnitClass::Air | UnitClass::Rotary) {
                if dist(u.pos, eye) < TRAIL_FAR {
                    fx.trail(d, u.pos[0], u.pos[1], u.pos[2], 1.3);
                }
            }
        }
    }
    // ---- the fires that follow a unit (down to the sea, along a sinking ship's deck)
    f.fires.retain(|(id, unit, off)| {
        let Some(u) = sim.unit(*unit) else { return false };
        let Some(e) = fx.emitter_mut(*id) else { return false };
        let q = Quat::from_xyzw(u.att[0] as f32, u.att[1] as f32, u.att[2] as f32, u.att[3] as f32);
        let o = q * *off;
        (e.x, e.y, e.z) = (u.pos[0] + o.x as f64, u.pos[1] + o.y as f64, u.pos[2] + o.z as f64);
        true
    });

    // ---- what the steps since the last frame did
    let Some(ev) = war.events() else { return };
    let mut made: Vec<&'static str> = Vec::new();
    let mut new_fires: Vec<(EmitterId, u64, Vec3)> = Vec::new();
    for e in ev.war {
        match e {
            WarFx::Shot { p, .. } => {
                if dist(v(*p), eye) < FLASH_FAR {
                    fx.flash(d, p.x, p.y, p.z, 0.6);
                    made.push("flash");
                }
            }
            WarFx::Impact { kind, p, wet, hit, .. } => {
                let (x, y, z) = (p.x, p.y, p.z);
                let floor = host.ground_y(x, z);
                let o = |debris: f64| ExplodeOpts { debris: Some(debris), ..ExplodeOpts::default() };
                match kind.as_str() {
                    "b" | "ciws" | "jb" => {
                        let k = if hit.is_some() {
                            Impact::Metal
                        } else if *wet {
                            Impact::Water
                        } else {
                            Impact::Ground
                        };
                        fx.impact(d, &host, x, if hit.is_some() { y } else { y.max(floor) }, z, k);
                        made.push("impact");
                    }
                    "aam" => {
                        fx.explode(d, &host, x, y.max(floor), z, 1.3, &o(3.0));
                        made.push("explode");
                    }
                    "rocket" => {
                        fx.explode(d, &host, x, y.max(floor), z, 1.1, &o(2.0));
                        made.push("explode");
                    }
                    "bomb" => {
                        let opts = ExplodeOpts {
                            debris: Some(8.0),
                            crater: Some(3.6),
                            fire: Some(if *wet { 0.0 } else { 20.0 }),
                            ..ExplodeOpts::default()
                        };
                        fx.explode(d, &host, x, y.max(floor), z, 2.8, &opts);
                        made.push("explode");
                    }
                    "shell" => {
                        let opts = ExplodeOpts { debris: Some(5.0), crater: Some(3.0), ..ExplodeOpts::default() };
                        fx.explode(d, &host, x, y.max(floor), z, 2.4, &opts);
                        made.push("explode");
                    }
                    "flak" => {
                        fx.flak(d, x, y, z);
                        made.push("flak");
                    }
                    _ => {}
                }
            }
            WarFx::Destroyed { target } => match *target {
                HitT::Unit(id) => {
                    let Some(u) = sim.unit(id) else { continue };
                    let p = u.pos;
                    if u.class == UnitClass::Ship {
                        // war.js: six explosions along her deck, four fires that sail with her
                        let q = Quat::from_xyzw(u.att[0] as f32, u.att[1] as f32, u.att[2] as f32, u.att[3] as f32);
                        for i in 0..6 {
                            let o = q * Vec3::new((i as f32 - 2.5) * 3.0, 8.0, (i as f32 - 2.5) * 16.0);
                            let opts = ExplodeOpts { debris: Some(10.0), oil: Some(true), ..ExplodeOpts::default() };
                            fx.explode(d, &host, p[0] + o.x as f64, p[1] + o.y as f64, p[2] + o.z as f64, 3.2, &opts);
                        }
                        for i in 0..4 {
                            let off = Vec3::new((i as f32 - 1.5) * 5.0, 8.0, (i as f32 - 1.5) * 25.0);
                            new_fires.push((fx.burn(p[0], p[1], p[2], 60.0, 2.5, None), id, off));
                        }
                        made.push("ship lost");
                    } else {
                        let opts = ExplodeOpts { debris: Some(3.0), ..ExplodeOpts::default() };
                        fx.explode(d, &host, p[0], p[1], p[2], 0.9, &opts);
                        new_fires.push((fx.burn(p[0], p[1], p[2], 30.0, 1.2, None), id, Vec3::ZERO));
                        made.push("aircraft lost");
                    }
                }
                HitT::Gun(id, k) => {
                    let Some(s) = sim.ships().find(|s| s.unit.id == id) else { continue };
                    let Some(g) = s.guns.get(k) else { continue };
                    let opts = ExplodeOpts { debris: Some(5.0), ..ExplodeOpts::default() };
                    fx.explode(d, &host, g.pos[0], g.pos[1] + 1.0, g.pos[2], 1.4, &opts);
                    made.push("gun lost");
                }
                HitT::Struct(i, k) => {
                    let Some(isl) = sim.islands().nth(i) else { continue };
                    let Some(s) = isl.structures.get(k) else { continue };
                    let opts = ExplodeOpts {
                        fire: Some(if s.kind == "aa" { 25.0 } else { 90.0 }),
                        debris: Some(15.0),
                        color: Some(0x5a5650),
                        crater: Some(2.4),
                        ..ExplodeOpts::default()
                    };
                    fx.explode(d, &host, s.pos[0], s.pos[1] + s.h, s.pos[2], 3.0, &opts);
                    made.push("structure lost");
                }
                HitT::Player => {}
            },
            _ => {}
        }
    }
    for g in ev.ground {
        let Some(p) = g.at() else { continue };
        let near = dist(p, eye);
        match g.name() {
            "shot" if near < 400.0 => {
                fx.flash(d, p[0], p[1] + 1.4, p[2], 0.1);
                made.push("ground flash");
            }
            "impact" if near < 1500.0 => {
                let k = if host.is_water(p[0], p[2]) { Impact::Water } else { Impact::Ground };
                fx.impact(d, &host, p[0], p[1].max(host.ground_y(p[0], p[2])), p[2], k);
                made.push("ground impact");
            }
            "blast" => {
                let r = g.get("r").unwrap_or(4.0);
                let opts = ExplodeOpts { debris: Some(3.0), ..ExplodeOpts::default() };
                fx.explode(d, &host, p[0], p[1].max(host.ground_y(p[0], p[2])), p[2], (r / 4.0).clamp(0.6, 3.0), &opts);
                made.push("ground blast");
            }
            "destroyed" => {
                let opts = ExplodeOpts { debris: Some(8.0), fire: Some(40.0), ..ExplodeOpts::default() };
                fx.explode(d, &host, p[0], p[1].max(host.ground_y(p[0], p[2])) + 1.0, p[2], 2.5, &opts);
                made.push("machine lost");
            }
            _ => {}
        }
    }
    f.fires.extend(new_fires);
    for k in made {
        f.count(k);
    }
    f.note_t -= dt;
    if f.note_t <= 0.0 {
        f.note_t = 0.5;
        war.notes.insert("fire", f.summary());
    }
}
