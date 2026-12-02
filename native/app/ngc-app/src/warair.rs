//! The war's aircraft and helicopters on screen (`--war`): `Sim::aircraft()` and `Sim::rotary()`, each kind's model
//! built once ([`Proto`]) and drawn as many times as the war has it.
//!
//! | view | model | JS |
//! |---|---|---|
//! | `escort` (F-14A) | ngc-models-air `build_tomcat_model(201)` | airwar.js `buildTomcatModel(1, { modex })` |
//! | `strike` (F/A-18A) | `build_jet_mesh(1, None)` | spectator.js `buildJetMesh(1)` |
//! | `shrike`, `reaper`, `shahed` | rwmodel.rs | airwar.js `buildShrikeModel` ... |
//! | `ch46`, `mv22`, `wasp` (rotary) | ngc-models-air `build_ch46_mesh`, `build_mv22_mesh`, `build_wasp_mesh` | ch46model.js, mv22model.js, waspmodel.js |
//!
//! **The CH-46, MV-22 and WASP models are not ported** (game/js/units/air/rotary/ch46model.js, mv22model.js,
//! waspmodel.js: 570 lines; no crate has them). Until they are, each is drawn as the classic Huey in its side's paint
//! (the TASK FORCE's Sea Knights haze grey, the RUNAWAY's machines black and red), so that what flies and shoots can be
//! seen; the request is in findings/native-app-war.md.
//!
//! Each frame every unit is placed (`pos`, `att`); a unit within [`NEAR`] of the camera is its full hierarchy, posed:
//! its kind's animation run with its own values (surfaces, gear, hook, canopy, engines; the rotor's speed) and what
//! that moved copied onto its entities. Farther out (with a margin) it is one mesh a material (`Proto::far`: gear up
//! in the air, down on the ground; parts under 0.5 m left out; no shadow). Stowed and dead units are hidden. Departures:
//! every escort carries modex 201 (the JS paints each its own number: one shared model has one); the F-14's wing
//! sweep is `AirView::sweep`; the RUNAWAY's stencils are not painted
//! (meshkit.js `drawRunawayMark` is not wired to the canvas layer here: they show as dark plates).

use crate::canvas::Draw2d;
use crate::model::ModelMaterial;
use crate::war::{Views, WarHost};
use crate::warmodel::{Inst, Proto, wants_far};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_geo::Model;
use ngc_models_air::ch46model::{Ch46, Ch46Look, Ch46Opts, build_ch46_mesh};
use ngc_models_air::jetmodel::{Jet, JetLook, build_jet_mesh};
use ngc_models_air::mv22model::{Mv22, Mv22Look, build_mv22_mesh};
use ngc_models_air::rwmodel::{
    Reaper, RwLook, Shahed, Shrike, build_reaper_model, build_shahed_model, build_shrike_model,
};
use ngc_models_air::tomcatmodel::{Tomcat, TomcatLook, build_tomcat_model};
use ngc_models_air::waspmodel::{Wasp, WaspLook, build_wasp_mesh};
use ngc_sim::UnitState;
use std::time::Instant;

/// A world transform from the war's place and rotation (`[x, y, z]`, `[x, y, z, w]`).
fn place(pos: [f64; 3], q: [f64; 4]) -> Transform {
    Transform {
        translation: Vec3::new(pos[0] as f32, pos[1] as f32, pos[2] as f32),
        rotation: Quat::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32).normalize(),
        scale: Vec3::ONE,
    }
}

/// Within this distance of the camera (m) a unit's moving parts are posed each frame; beyond it only its place.
pub const NEAR: f32 = 1200.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Kind {
    Escort,
    Strike,
    Shrike,
    Reaper,
    Shahed,
    /// the rotary module's: CH-46E (TASK FORCE), MV-22B, RW-3 WASP (RUNAWAY)
    Ch46,
    Mv22,
    Wasp,
}

impl Kind {
    const ALL: [Kind; 8] =
        [Kind::Escort, Kind::Strike, Kind::Shrike, Kind::Reaper, Kind::Shahed, Kind::Ch46, Kind::Mv22, Kind::Wasp];
    fn name(self) -> &'static str {
        match self {
            Kind::Escort => "F-14A",
            Kind::Strike => "F/A-18A",
            Kind::Shrike => "SHRIKE",
            Kind::Reaper => "REAPER",
            Kind::Shahed => "SHAHED",
            Kind::Ch46 => "CH-46E",
            Kind::Mv22 => "MV-22B",
            Kind::Wasp => "WASP",
        }
    }
}

/// The kinds' models (the one copy each kind's animation moves).
struct Models {
    tomcat: Tomcat,
    jet: Jet,
    shrike: Shrike,
    reaper: Reaper,
    shahed: Shahed,
    ch46: Ch46,
    mv22: Mv22,
    wasp: Wasp,
    /// the game's `Math.random` for the rotary models (their start phases, the WASP's saccades)
    dice: ngc_core::rng::Mulberry32,
}

impl Models {
    fn model(&self, k: Kind) -> &Model {
        match k {
            Kind::Escort => &self.tomcat.model,
            Kind::Strike => &self.jet.model,
            Kind::Shrike => &self.shrike.model,
            Kind::Reaper => &self.reaper.model,
            Kind::Shahed => &self.shahed.model,
            Kind::Ch46 => &self.ch46.model,
            Kind::Mv22 => &self.mv22.model,
            Kind::Wasp => &self.wasp.model,
        }
    }
}

struct Unit {
    kind: Kind,
    inst: Inst,
}

/// The kinds, built once, and the aircraft on screen.
pub struct AirDraw {
    models: Models,
    protos: HashMap<Kind, Proto>,
    units: HashMap<u64, Unit>,
    /// at the last frame: units placed, units posed (near), the posing's cost (ms)
    placed: usize,
    posed: usize,
    pose_ms: Vec<f32>,
    /// what building each kind cost (ms: the model, then its meshes)
    built: Vec<(Kind, f64)>,
    last_note: usize,
}

impl AirDraw {
    fn summary(&self) -> String {
        let mut c = self.pose_ms.clone();
        c.sort_by(f32::total_cmp);
        let mean = if c.is_empty() { 0.0 } else { c.iter().sum::<f32>() / c.len() as f32 };
        let kinds: Vec<String> = self
            .built
            .iter()
            .map(|(k, ms)| {
                let p = &self.protos[k];
                format!("{} {} parts {} tris ({ms:.0} + {:.0} ms)", k.name(), p.meshes, p.triangles, p.build_ms)
            })
            .collect();
        let ents: usize = self.units.values().map(|u| self.protos[&u.kind].entities_of(&u.inst)).sum();
        let far = self.units.values().filter(|u| u.inst.is_far()).count();
        let far_ms: f64 = self.protos.values().map(|p| p.far_ms).sum();
        let (ft, fall) = self.protos.values().fold((0, 0), |a, p| (a.0 + p.far_tris.0, a.1 + p.far_tris.1));
        format!(
            "war air: {} aircraft and helicopters placed, {} posed (within {NEAR} m), {far} of {} far (one mesh a material, made in {far_ms:.0} ms: {ft} of {fall} triangles kept); {ents} entities; drawing mean {mean:.3} ms a frame, worst {:.3}\n\
             war air kinds built once: {}\n",
            self.placed,
            self.posed,
            self.units.len(),
            c.last().copied().unwrap_or(0.0),
            kinds.join(", ")
        )
    }
}

/// Startup, after the war: every kind built once.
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
    let mut ms = HashMap::<Kind, f64>::default();
    let t = Instant::now();
    let mut tomcat = build_tomcat_model(201);
    tomcat.animate(&TomcatLook::default(), 0.0, 0.0, false);
    let pics = draw.textures(&tomcat.canvas_names(), |n, m| tomcat.draw_canvas(n, m));
    tomcat.model.textures.extend(pics);
    ms.insert(Kind::Escort, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let mut jet = build_jet_mesh(1, None);
    jet.animate(&JetLook::default(), 0.0, 0.0, false);
    let pics = draw.textures(&jet.canvas_names(), |n, m| jet.draw_canvas(n, m));
    jet.model.textures.extend(pics);
    ms.insert(Kind::Strike, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let shrike = build_shrike_model();
    ms.insert(Kind::Shrike, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let reaper = build_reaper_model();
    ms.insert(Kind::Reaper, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let shahed = build_shahed_model();
    ms.insert(Kind::Shahed, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let mut dice = ngc_core::rng::Mulberry32::new(0x46_22_3a);
    let ch46 = build_ch46_mesh(&Ch46Opts::default(), &mut || dice.next_f64());
    ms.insert(Kind::Ch46, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let mv22 = build_mv22_mesh(&mut || dice.next_f64());
    ms.insert(Kind::Mv22, t.elapsed().as_secs_f64() * 1e3);
    let t = Instant::now();
    let wasp = build_wasp_mesh(&mut || dice.next_f64());
    ms.insert(Kind::Wasp, t.elapsed().as_secs_f64() * 1e3);
    let models = Models { tomcat, jet, shrike, reaper, shahed, ch46, mv22, wasp, dice };
    let mut protos = HashMap::default();
    let mut built = Vec::new();
    let mut models = models;
    for k in Kind::ALL {
        let mut p = Proto::new(models.model(k), &mut meshes, &mut materials, &mut images, &HashMap::default());
        p.far_shadows = false;
        // the far meshes: 0 in the air (gear up), 1 on the ground (gear down)
        for (key, gear) in [(0u64, 0.0), (1, 1.0)] {
            rest(&mut models, k, gear);
            p.make_far(models.model(k), key, NEAR as f64, &mut meshes);
        }
        protos.insert(k, p);
        built.push((k, ms[&k]));
    }
    let d = AirDraw {
        models,
        protos,
        units: HashMap::default(),
        placed: 0,
        posed: 0,
        pose_ms: Vec::new(),
        built,
        last_note: usize::MAX,
    };
    info!("{}", d.summary().trim_end());
    commands.queue(move |world: &mut World| world.insert_non_send(d));
}

/// A kind's model at rest with its gear at `gear` (0 up, 1 down), for its far meshes.
fn rest(m: &mut Models, k: Kind, gear: f64) {
    match k {
        Kind::Escort => {
            m.tomcat.animate(&TomcatLook { gear, on_ground: gear > 0.5, ..TomcatLook::default() }, 0.0, 0.0, false)
        }
        Kind::Strike => m.jet.animate(&JetLook { gear, ..JetLook::default() }, 0.0, 0.0, false),
        Kind::Shrike | Kind::Reaper => {
            let look = RwLook { stab: 0.0, ail: 0.0, rud: 0.0, flap: 0.0, eng_n: None, gear: Some(gear), prop: None };
            if k == Kind::Shrike {
                m.shrike.animate(&look, 0.0, 0.0);
            } else {
                m.reaper.animate(&look, 0.0, 0.0);
            }
        }
        _ => {}
    }
}

/// The look of a helicopter of the rotary module from its view (findings/native-models-air.md, "Per model"): the
/// rotor's speed over the type's nominal, the ramp, the MV-22's nacelles and fold, the door guns' or the WASP's aim
/// (a world direction turned into the body's frame: the shared model stands at identity) and firing. Not in the
/// view (the models' defaults until it is): the tip-path tilts, collective, coning, the engines, the WASP's vanes,
/// legs and alert.
fn pose_rotary(m: &mut Models, k: Kind, r: &ngc_sim::RotaryView, dt: f64, time: f64) {
    let q = ngc_core::three::Quaternion::new(r.unit.att[0], r.unit.att[1], r.unit.att[2], r.unit.att[3]);
    let aim = r.gun_aim.map(|a| ngc_core::three::Vector3::new(a[0], a[1], a[2]).apply_quaternion(q.invert()));
    let alive = !matches!(r.unit.state, UnitState::Dead | UnitState::Dying);
    match k {
        Kind::Ch46 => {
            let look = Ch46Look {
                nr: Some(r.rotor / ngc_air::rotary::ch46::ch46::OMEGA),
                ramp: Some(r.ramp),
                run: alive,
                gun_aim: aim,
                gun_firing: r.gun_firing,
                ..Ch46Look::default()
            };
            m.ch46.animate(&look, dt, time);
        }
        Kind::Mv22 => {
            let look = Mv22Look {
                nr: Some(r.rotor / ngc_air::rotary::mv22::spec::OMEGA_H),
                nac: r.nacelle,
                fold: Some(r.fold),
                ramp: Some(r.ramp),
                run: Some(alive),
                ..Mv22Look::default()
            };
            m.mv22.animate(&look, dt, time);
        }
        Kind::Wasp => {
            let look = WaspLook { fan: Some(r.rotor), aim, firing: r.gun_firing, ..WaspLook::default() };
            let dice = &mut m.dice;
            m.wasp.animate(&look, dt, time, &mut || dice.next_f64());
        }
        _ => {}
    }
}

/// The look of an aircraft of the air war for its kind's animation.
fn pose_air(m: &mut Models, k: Kind, a: &ngc_sim::AirView, time: f64) {
    let s = a.surf;
    let n = [a.engines[0].0, a.engines[1].0];
    let ab = [a.engines[0].1, a.engines[1].1];
    match k {
        Kind::Escort => {
            let speed = (a.unit.vel[0].powi(2) + a.unit.vel[1].powi(2) + a.unit.vel[2].powi(2)).sqrt();
            let look = TomcatLook {
                stab: s[0],
                ail: s[1],
                rud: s[2],
                flap: s[3],
                lef: s[4],
                brake: s[5],
                on_ground: a.on_ground,
                eas: speed,
                canopy: a.canopy,
                gear: a.gear,
                launch_bar: a.on_cat,
                hook: a.hook,
                n,
                ab,
                sweep: a.sweep,
                ..TomcatLook::default()
            };
            m.tomcat.animate(&look, 0.0, time, false);
        }
        Kind::Strike => {
            let look = JetLook {
                stab: s[0],
                ail: s[1],
                rud: s[2],
                flap: s[3],
                lef: s[4],
                brake: s[5],
                canopy: a.canopy,
                gear: a.gear,
                launch_bar: a.on_cat,
                hook: a.hook,
                n,
                ab,
                ..JetLook::default()
            };
            m.jet.animate(&look, 0.0, time, false);
        }
        Kind::Shrike | Kind::Reaper => {
            let look = RwLook {
                stab: s[0],
                ail: s[1],
                rud: s[2],
                flap: s[3],
                eng_n: Some(n[0]),
                gear: Some(a.gear),
                prop: None,
            };
            if k == Kind::Shrike {
                m.shrike.animate(&look, 0.0, time);
            } else {
                m.reaper.animate(&look, 1.0 / 60.0, time);
            }
        }
        Kind::Shahed => m.shahed.animate(None, 1.0 / 60.0),
        _ => {}
    }
}

/// Once a frame after the war's step: every aircraft and helicopter placed, the near ones posed.
pub fn draw(
    mut commands: Commands,
    war: Option<NonSendMut<WarHost>>,
    draw: Option<NonSendMut<AirDraw>>,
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
    let Some(sim) = war.snap() else { return };
    let wt = war.time();
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    let mut seen: std::collections::HashSet<u64> = Default::default();
    let (mut placed, mut posed) = (0, 0);
    // (a unit, its kind, whether it is drawn, its place, and how to pose it)
    let air: Vec<_> = sim.aircraft().collect();
    let rot: Vec<_> = sim.rotary().collect();
    let mut todo: Vec<(u64, Kind, bool, Transform, Option<usize>, Option<usize>)> = Vec::new();
    for (i, a) in air.iter().enumerate() {
        let k = match a.kind {
            "escort" => Kind::Escort,
            "strike" => Kind::Strike,
            "shrike" => Kind::Shrike,
            "reaper" => Kind::Reaper,
            "shahed" => Kind::Shahed,
            _ => continue,
        };
        let shown = !matches!(a.unit.state, UnitState::Stowed | UnitState::Dead);
        let (p, q) = war.place(&a.unit);
        todo.push((a.unit.id, k, shown, place(p, q), Some(i), None));
    }
    for (i, r) in rot.iter().enumerate() {
        let k = match r.airframe {
            "ch46" => Kind::Ch46,
            "mv22" => Kind::Mv22,
            "wasp" => Kind::Wasp,
            _ => continue,
        };
        let shown = !matches!(r.unit.state, UnitState::Stowed | UnitState::Dead);
        let (p, q) = war.place(&r.unit);
        todo.push((r.unit.id, k, shown, place(p, q), None, Some(i)));
    }
    for (id, k, shown, tf, ai, ri) in todo {
        seen.insert(id);
        let dist = tf.translation.distance(eye) / war.zoom;
        // the far meshes: 1 on the ground (gear down), 0 in the air
        let fkey = u64::from(ai.is_some_and(|i| air[i].on_ground));
        let AirDraw { units, protos, models, .. } = d;
        let proto = protos.get_mut(&k).unwrap();
        let model = models.model(k);
        let unit = units.entry(id).or_insert_with(|| {
            let inst = if shown && dist < NEAR {
                proto.spawn(&mut commands, tf)
            } else {
                proto.spawn_far(&mut commands, tf, model, fkey, NEAR as f64, &mut meshes)
            };
            Unit { kind: k, inst }
        });
        if let Ok((mut t, mut v)) = objects.get_mut(unit.inst.root) {
            if *t != tf {
                *t = tf;
            }
            let want = if shown { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
        if !shown || wants_far(unit.inst.is_far(), dist, NEAR) {
            proto.far(&mut unit.inst, &mut commands, model, fkey, NEAR as f64, &mut meshes);
            placed += usize::from(shown);
            continue;
        }
        placed += 1;
        if unit.inst.is_far() {
            // (its hierarchy is made this frame, at rest: posed from the next)
            proto.near(&mut unit.inst, &mut commands);
            continue;
        }
        posed += 1;
        if let Some(i) = ai {
            pose_air(models, k, &air[i], wt);
        } else if let Some(i) = ri {
            pose_rotary(models, k, &rot[i], dt, wt);
        }
        protos[&k].pose(models.model(k), &mut unit.inst, &mut objects);
    }
    let gone: Vec<u64> = d.units.keys().filter(|id| !seen.contains(id)).copied().collect();
    for id in gone {
        if let Some(u) = d.units.remove(&id) {
            u.inst.despawn(&mut commands);
        }
    }
    d.placed = placed;
    d.posed = posed;
    crate::war::keep(&mut d.pose_ms, (t0.elapsed().as_secs_f64() * 1e3) as f32);
    if d.units.len() != d.last_note || d.pose_ms.len() % 120 == 0 {
        d.last_note = d.units.len();
        war.notes.insert("air", d.summary());
    }
}
