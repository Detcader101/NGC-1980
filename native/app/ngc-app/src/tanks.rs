//! The M60A3 TTS and the M113A2 by HOME ISLAND's pad, drivable: ngc-ground's `ArmorPlay` (armorcraft.js, golden-tested
//! in the third ground pass) on the program's world, its models moved from the simulation, the sight's overlay, the
//! effects of the main gun's rounds and the one-shot sounds handed to sound.rs.
//!
//! What is the game's and what is not:
//! - The vehicles (`ArmorPlay`: seats at the hatches, the crew's start-up, the track simulation on armorworld.rs's
//!   ground, the gunnery, the camera per station, the HUD's lines, the sight's rules) are the ports. This file is
//!   their host, as main.js is in the JS (`createArmorWorld({...})`, `armCtx`): the terrain is `SimZone::exact`
//!   (main.js `terrainH`), the roads and bridges the zone's `net`, the paving its landing hards (`onHard`), the village
//!   houses the zone's items (`world.zone.flatMap(e => e.items)`), the trees the zone's (main.js `TREES`), the cave
//!   shafts its bases, and the other crafts' footprints (`crafts.bounds`: the M151, the M35, the other tank, the
//!   parked Huey) are drive.rs's snapshot taken at the start of the frame.
//! - **No war and no ships** (as for the M151): no units, no decks, no island structures; `hitTest` finds nothing, so
//!   a round hits only the ground or the sea (`GunneryWorld`'s ground and `isWater`); nothing hurts the tanks but their
//!   own crashes. The LCM-8 (armordelivery.js) is not in the program.
//! - **A pushed tree falls in the simulation only** (`ArmorHost::on_fell` is counted): the forest is nature.rs's,
//!   which has no felling yet, so the tree is still drawn standing.
//! - The model: `build_m60a3_mesh` / `build_m113_mesh` with `animate` (the running gear's travel and the track's
//!   position, the turret's azimuth, the gun's elevation and recoil, the cupola and its .50, the hatches, the TTS
//!   doors, the M113's .50, ramp and trim vane), posed at `fm.origin()` / `fm.q` as armorcraft.js `D.render` does, and
//!   hidden while the player looks through the gunner's sight. **Not drawn:** the interiors (tankinterior.js: the
//!   driver's compartment, the gunner's station, the cupola, the M113's troop compartment) and the stations' clickable
//!   controls, the crew figures in the hatches, the damage effects, exhaust / dust / wake, the scorched colours.
//!   Buttoned up inside, the camera is where the JS puts it but the hull's inside is not drawn: you see out through the
//!   hull's walls.
//! - The sight's overlay (armorsight.js) as simple lines and text (see [`overlay`]); the TTS's thermal picture is not
//!   made (the TTS shows the day picture with its read-outs).
//!
//! Keys (armorcraft.js): W / S drive, A / D steer (Right Shift: full lock), Space brakes, Z low range, H hatch,
//! I start-up (the driver) / turret power (the gunner), V view, Tab or [ ] seats, C binoculars (head out); the gunner:
//! arrows lay, left button or F fires, G coax, T lase, R dump, Q round, O day / TTS, N 3x / 8x, U polarity, B stab,
//! E station; the commander: E looks about, arrows aim the .50; the M113: R ramp, N vane, B pumps. The mouse looks or
//! lays while the right button is held (the JS captures the pointer; this program does not).

use crate::drive::{Active, DriveWorld};
use crate::huey::Ground;
use crate::model::{ModelMaterial, Spawned, spawn_model, sync};
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use ngc_core::jsmath as m;
use ngc_core::three::ObjId;
use ngc_ground::armor::armorgunnery::GunneryWorld;
use ngc_ground::armor::armorsight;
use ngc_ground::armor::armorworld::{ArmRoad, ArmStruct, ArmTree, ArmorHost, ArmorWorld};
use ngc_ground::play::armorplay::{ArmCtx, ArmSound, ArmorPlay, ArmorPlayHost, SightOverlay, Veh};
use ngc_ground::root::ground::GBox;
use ngc_ground::root::platform::ShipFrame;
use ngc_ground::wheeled::vehiclefm::seeded_rnd;
use ngc_models_ground::canvas as mkcanvas;
use ngc_models_ground::m113model::{Apc, ApcLook, build_m113_mesh};
use ngc_models_ground::tankinterior::{
    M113Interior, M113InteriorIn, TankInterior, TankInteriorIn, build_m113_interior, build_tank_interior,
};
use ngc_models_ground::tankmodel::{Tank, TankLook, build_m60a3_mesh};
use ngc_war::SimZone;
use ngc_war::landinghard::on_hard;
use ngc_world::layout::Item;

/// The tanks' footprint ids (`crafts.bounds`): the M151 is 101, the M35 102.
pub const M60_ID: u64 = 103;
pub const M113_ID: u64 = 104;

/// An effect a call asked for, applied to the effects (fxdraw.rs) once the frame's simulation is done.
#[derive(Clone, Copy, Debug)]
pub enum FxEv {
    /// `fx.impact(x, y, z, where)`
    Impact([f64; 3], ngc_fx::fx::Impact),
    /// `fx.explode(x, y, z, scale, { debris: 3, crater: 1.6, shake: 0.5 })`
    Explode([f64; 3], f64),
    /// `fx.splash(x, z, 0.6)`
    Splash(f64, f64),
    /// a tracer's glow: `fx.add.spawn(...)` (`big`: the main gun's)
    Tracer([f64; 3], bool),
    /// a KE dart's dust: `fx.mix.spawn(x, y + 0.3, z, vx, vy, vz, life, ...)`
    Spark([f64; 3], [f64; 3], f64),
    /// the main gun's muzzle flash: `fx.flash(x, y, z, 0.9)`
    Flash([f64; 3]),
    /// a wreck's fireball (`fx.explode(..., { fire: 90, ... })`)
    Wreck([f64; 3], bool),
}

/// What the main gun did, for the report.
#[derive(Clone, Debug, Default)]
pub struct ShotLog {
    /// main-gun rounds fired
    pub fired: u32,
    /// the first round: when (s since the program's drive began), from where, along which direction
    pub first: Option<(f64, [f64; 3], [f64; 3])>,
    /// where it came down (when, where, how: 'ground' | 'water' | 'metal' | 'explode')
    pub landed: Option<(f64, [f64; 3], &'static str)>,
    /// the highest point its tracer reached
    pub apex: f64,
    /// trees the tanks pushed over (in the simulation)
    pub felled: u32,
    /// the clock (s)
    pub t: f64,
}

/// One tank: the craft and what the frame left for drawing and sound.
pub struct TankUnit {
    pub play: ArmorPlay,
    pub id: u64,
    pub kind: Active,
    /// the sight picture over the frame (`render_tick`), for the player's tank
    pub overlay: Option<SightOverlay>,
    /// the player hears it from inside (in the hull or at a sight)
    pub inside: bool,
}

/// The tracked vehicles and their shared armour world.
pub struct Tanks {
    pub aw: ArmorWorld,
    pub units: Vec<TankUnit>,
    /// effects asked for this frame (drained by drive.rs into fxdraw.rs's effects)
    pub fx: Vec<FxEv>,
    /// one-shot sounds this frame, by tank (drained by sound.rs; dropped at the next frame when there is no sound)
    pub sounds: Vec<(usize, ArmSound)>,
    pub log: ShotLog,
}

/// The program's world as `ArmorPlay` asks it (main.js `createArmorWorld({...})` and `armCtx`).
pub struct AHost<'a> {
    pub zone: &'a mut SimZone,
    pub w: &'a DriveWorld,
    pub active: bool,
    pub said: &'a mut (String, f64),
    pub fx: &'a mut Vec<FxEv>,
    pub log: &'a mut ShotLog,
    /// the camera's position (the listener, the sleep distance)
    pub cam: [f64; 3],
    /// this tank's index and the frame's sounds
    pub idx: usize,
    pub sounds: &'a mut Vec<(usize, ArmSound)>,
    /// seats to move by (Tab, [ ]): applied after the frame
    pub seat_step: i32,
}

impl ArmorHost for AHost<'_> {
    /// main.js `terrainH`
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        self.zone.exact(x, z)
    }
    /// no war: no ships (never asked)
    fn ship_frame(&self, _id: u64) -> ShipFrame {
        ShipFrame::default()
    }
    fn has_road_at(&self) -> bool {
        true
    }
    /// `world.roadAt(x, z)`
    fn road_at(&mut self, x: f64, z: f64) -> Option<ArmRoad> {
        self.zone.net.road_at(x, z).map(|r| ArmRoad { surface: r.surface, bridge: r.bridge, y: r.y })
    }
    /// `!!onHard(HARDS, x, z)` (landinghard.js's margin defaults to 0)
    fn paved(&mut self, x: f64, z: f64) -> bool {
        on_hard(&self.zone.hards, x, z, 0.0).is_some()
    }
    /// `for (const I of ISLANDS) if (I.structs) yield* I.structs`: the war's structures are not in the program
    fn structs(&mut self) -> Option<Vec<ArmStruct>> {
        Some(Vec::new())
    }
    /// `world.zone.flatMap(e => e.items)`
    fn items(&mut self) -> Vec<Item> {
        self.w.items.clone()
    }
    /// `crafts.bounds(skip)`
    fn bounds(&mut self, skip: Option<u64>) -> Option<Vec<GBox>> {
        Some(self.w.craft_boxes(skip))
    }
    /// main.js `onFell`: lays the tree's instance down. The forest is nature.rs's and cannot fell yet: counted.
    fn on_fell(&mut self, _src: Option<u64>, _idx: usize, _dir_x: f64, _dir_z: f64) {
        self.log.felled += 1;
    }
}

impl GunneryWorld for AHost<'_> {
    // ---- war3: with `--war`, the war's things on the frame's snapshot; the damage and the blasts go to the war's
    // thread and are answered at its next step (warfoot.rs). Without the war: nothing to hit but the ground.
    type Hit = ngc_war::tick::HitT;
    fn hit_test(&mut self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<Self::Hit> {
        crate::warfoot::hit_test(x, y, z, side, rad)
    }
    fn hit_dead(&self, t: &Self::Hit) -> (bool, bool) {
        crate::warfoot::hit_dead(t)
    }
    fn damage(&mut self, t: &Self::Hit, dmg: f64, side: u8) {
        crate::warfoot::damage(t, dmg, side);
    }
    fn hit_name(&self, t: &Self::Hit) -> String {
        crate::warfoot::hit_name(t)
    }
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8) {
        crate::warfoot::blast(x, y, z, r, dmg, side);
    }
    // ---- end war3
    /// main.js `armCtx.ground`: `Math.max(terrainH(x, z), war.deckY(x, z))` (no decks)
    fn ground(&mut self, x: f64, z: f64) -> f64 {
        self.zone.exact(x, z)
    }
    /// main.js `isWater`: `terrainH(x, z) <= 0`
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        self.zone.exact(x, z) <= 0.0
    }
    fn tracer(&mut self, x: f64, y: f64, z: f64, big: bool) {
        self.fx.push(FxEv::Tracer([x, y, z], big));
        if big && self.log.landed.is_none() {
            self.log.apex = self.log.apex.max(y);
        }
    }
    fn impact(&mut self, x: f64, y: f64, z: f64, w: &'static str) {
        let kind = match w {
            "water" => ngc_fx::fx::Impact::Water,
            "metal" => ngc_fx::fx::Impact::Metal,
            _ => ngc_fx::fx::Impact::Ground,
        };
        self.fx.push(FxEv::Impact([x, y, z], kind));
        self.landed([x, y, z], w);
    }
    fn splash(&mut self, x: f64, z: f64) {
        self.fx.push(FxEv::Splash(x, z));
    }
    fn spark(&mut self, p: [f64; 3], v: [f64; 3], life: f64) {
        self.fx.push(FxEv::Spark(p, v, life));
    }
    fn explode(&mut self, x: f64, y: f64, z: f64, scale: f64) {
        self.fx.push(FxEv::Explode([x, y, z], scale));
        self.landed([x, y, z], "explode");
    }
    /// the listener (the camera)
    fn ear(&mut self) -> Option<[f64; 3]> {
        Some(self.cam)
    }
    fn audio_impact(&mut self, big: bool, dist: f64) {
        self.sounds.push((self.idx, ArmSound::Impact { big, dist }));
    }
}

impl AHost<'_> {
    /// The first landing after the first main-gun round (only the main gun fires in the `--autodrive` check).
    fn landed(&mut self, p: [f64; 3], how: &'static str) {
        if self.log.first.is_some() && self.log.landed.is_none() {
            self.log.landed = Some((self.log.t, p, how));
        }
    }
}

impl ArmorPlayHost for AHost<'_> {
    fn say(&mut self, text: &str, secs: f64) {
        *self.said = (text.to_string(), secs);
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn cam_pos(&self) -> Option<[f64; 3]> {
        Some(self.cam)
    }
    fn wreck_fx(&mut self, p: [f64; 3], big: bool) {
        self.fx.push(FxEv::Wreck(p, big));
    }
    fn flash(&mut self, p: [f64; 3]) {
        self.fx.push(FxEv::Flash(p));
    }
}

/// The parked tanks' spots: motor pool slots 2 (the M60A3) and 3 (the M113A2), facing as motorpool.rs stood them.
const SLOTS: [(Active, &str, u64, usize, u32); 2] =
    [(Active::M60, "m60", M60_ID, 2, 60), (Active::M113, "m113", M113_ID, 3, 113)];

impl Tanks {
    /// main.js: `createArmorWorld({ pads, holes, trees, ... })`, one craft per tank, parked cold in the motor pool.
    pub fn new(zone: &mut SimZone, w: &DriveWorld, trees: &[ArmTree], slot: impl Fn(usize) -> (f64, f64)) -> Tanks {
        // pads: the open islands' (r 26) then the caves' (r 20); holes: the cave shafts (HOLE_R)
        let mut pads: Vec<[f64; 3]> = Vec::new();
        for cave in [false, true] {
            for p in &zone.pads {
                if ngc_world::ISLANDS[p.isl].cave() == cave {
                    pads.push([p.x, p.z, if cave { 20.0 } else { 26.0 }]);
                }
            }
        }
        let holes: Vec<[f64; 3]> = w.bases.iter().map(|b| [b[0], b[1], crate::drive::HOLE_R]).collect();
        let mut tanks = Tanks {
            aw: ArmorWorld::new(&pads, &holes, trees, None, None),
            units: Vec::new(),
            fx: Vec::new(),
            sounds: Vec::new(),
            log: ShotLog::default(),
        };
        let Tanks { aw, units, fx, sounds, log } = &mut tanks;
        for (kind, ty, id, i, seed) in SLOTS {
            let mut play = ArmorPlay::new(ty, ty, id, seeded_rnd(seed));
            let (x, z) = slot(i);
            let mut said = (String::new(), 0.0);
            let mut h = AHost {
                zone: &mut *zone,
                w,
                active: false,
                said: &mut said,
                fx: &mut *fx,
                log: &mut *log,
                cam: [x, 0.0, z],
                idx: units.len(),
                sounds: &mut *sounds,
                seat_step: 0,
            };
            play.spawn_at(&mut ArmCtx { aw: &mut *aw }, &mut h, x, z, 0.0, false, seeded_rnd(seed + 1));
            units.push(TankUnit { play, id, kind, overlay: None, inside: false });
        }
        tanks
    }

    /// Backspace in a tank: a new one where this one started (its motor pool slot, cold, as at the start), with the
    /// player in its driver's seat and the view he had. (Not a method: the host borrows the tanks' other fields.)
    pub fn renew(
        aw: &mut ArmorWorld,
        units: &mut [TankUnit],
        h: &mut AHost,
        kind: Active,
        slot: impl Fn(usize) -> (f64, f64),
    ) -> bool {
        let Some(k) = units.iter().position(|u| u.kind == kind) else { return false };
        let Some(&(_, ty, id, i, seed)) = SLOTS.iter().find(|s| s.0 == kind) else { return false };
        let view = units[k].play.view;
        let mut play = ArmorPlay::new(ty, ty, id, seeded_rnd(seed));
        let (x, z) = slot(i);
        play.spawn_at(&mut ArmCtx { aw }, h, x, z, 0.0, false, seeded_rnd(seed + 1));
        let seat = play.seats.iter().position(|s| s.role == "driver").unwrap_or(0);
        play.enter(h, seat);
        if play.view != view {
            play.key(h, "KeyV");
        }
        units[k].play = play;
        true
    }

    pub fn index(&self, kind: Active) -> Option<usize> {
        self.units.iter().position(|u| u.kind == kind)
    }

    /// The tanks' footprints (`D.bounds()`).
    pub fn boxes(&self) -> impl Iterator<Item = GBox> + '_ {
        self.units.iter().filter_map(|u| u.play.bounds(u.id))
    }
}

/// The tanks' models and their entities.
pub struct TankVisual {
    body: Body,
    spawned: Spawned,
    /// posed since it fell asleep (armorcraft.js `D._posed`: a sleeping tank far off is left as it lies)
    posed_asleep: bool,
    /// the crew's stations (tankinterior.js) and their entities: the M60A3's driver's compartment in the hull, the
    /// gunner's station in the turret, the commander's drum in the cupola; the M113A2's driver and troop compartment
    /// in the hull, the ramp's inner face, the cargo hatch's underside
    inner: Inner,
    inner_sp: Vec<Spawned>,
}
enum Body {
    M60(Box<Tank>),
    M113(Box<Apc>),
}
enum Inner {
    M60(Box<TankInterior>),
    M113(Box<M113Interior>),
}
impl Inner {
    fn model(&self) -> &ngc_geo::Model {
        match self {
            Inner::M60(i) => &i.model,
            Inner::M113(i) => &i.model,
        }
    }
    fn model_mut(&mut self) -> &mut ngc_geo::Model {
        match self {
            Inner::M60(i) => &mut i.model,
            Inner::M113(i) => &mut i.model,
        }
    }
    fn draw_canvas(&self, name: &str, ms: &ngc_canvas::Measure) -> Option<ngc_canvas::Tape> {
        match self {
            Inner::M60(i) => i.draw_canvas(name, ms),
            Inner::M113(i) => i.draw_canvas(name, ms),
        }
    }
}
#[derive(Resource)]
pub struct TankVisuals(Vec<TankVisual>);

/// Builds the two tanks' models (with their stencils and decals drawn) and their interiors (with their gauges and
/// labels drawn) and spawns them where the craft stand; the interiors hidden.
pub fn spawn_models(world: &mut World) {
    let draw = world.resource::<crate::canvas::Draw2d>();
    let mut bodies = Vec::new();
    for (kind, ..) in SLOTS {
        // the seeds and dirt the JS's own catalogue builds them with; the M113's bumper codes likewise (motorpool.rs)
        let (model, canvases, mut inner) = match kind {
            Active::M60 => {
                let t = build_m60a3_mesh(3.7, 1.0);
                let c = t.canvases.clone();
                (Body::M60(Box::new(t)), c, Inner::M60(Box::new(build_tank_interior())))
            }
            _ => {
                let a = build_m113_mesh(8.3, 1.0, false, ("2-41IN", "C-12"));
                let c = a.canvases.clone();
                (Body::M113(Box::new(a)), c, Inner::M113(Box::new(build_m113_interior())))
            }
        };
        let names = mkcanvas::names(&canvases);
        let marks = draw.textures(&names, |n, ms| mkcanvas::draw_seeded(&canvases, n, ms));
        let mut body = model;
        body.model_mut().textures.extend(marks);
        let names = match &inner {
            Inner::M60(i) => i.canvas_names(),
            Inner::M113(i) => i.canvas_names(),
        };
        let faces = draw.textures(&names, |n, ms| inner.draw_canvas(n, ms));
        inner.model_mut().textures.extend(faces);
        // the stations are seen only from inside the vehicle they belong to
        match &mut inner {
            Inner::M60(i) => {
                for o in [i.driver, i.gunner, i.commander] {
                    i.model.graph[o].visible = false;
                }
            }
            Inner::M113(i) => {
                for o in [i.driver, i.troops] {
                    i.model.graph[o].visible = false;
                }
            }
        }
        bodies.push((body, inner));
    }
    let mut state: SystemState<(Commands, ResMut<Assets<Mesh>>, ResMut<Assets<ModelMaterial>>, ResMut<Assets<Image>>)> =
        SystemState::new(world);
    let Ok((mut commands, mut meshes, mut materials, mut images)) = state.get_mut(world) else {
        warn!("tanks: the model's resources are missing: no tanks drawn");
        return;
    };
    let mut out = Vec::new();
    for (body, mut inner) in bodies {
        let spawned =
            spawn_model(&mut commands, &mut meshes, &mut materials, &mut images, body.model(), Transform::default());
        // armorcraft.js: model.hull.add(interior.group); model.turret.add(interior.gunner); model.cupola.add(
        // interior.commander) / model.ramp.add(interior.rampIn); model.hatches.cargo.add(interior.cargoIn): each
        // piece spawned under the exterior's object (the interior model's root swapped for the piece's own root)
        let mounts: Vec<(Option<ObjId>, ObjId)> = match (&body, &inner) {
            (Body::M60(t), Inner::M60(i)) => {
                vec![(None, t.hull), (Some(i.gunner), t.turret), (Some(i.commander), t.cupola)]
            }
            (Body::M113(a), Inner::M113(i)) => {
                vec![(None, a.hull), (Some(i.ramp_in), a.ramp), (Some(i.cargo_in), a.cargo)]
            }
            _ => Vec::new(),
        };
        let mut inner_sp = Vec::new();
        let mut tris = 0;
        for (piece, parent) in mounts {
            let Some(&at) = spawned.by_obj.get(&parent) else { continue };
            let root = inner.model().root;
            if let Some(p) = piece {
                inner.model_mut().root = p;
            }
            let sp = spawn_model(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                inner.model(),
                (Transform::default(), ChildOf(at)),
            );
            inner.model_mut().root = root;
            tris += sp.triangles;
            inner_sp.push(sp);
        }
        info!("tanks: {} mesh parts, {} triangles; interior {tris} triangles", spawned.meshes, spawned.triangles);
        out.push(TankVisual { body, spawned, posed_asleep: false, inner, inner_sp });
    }
    commands.insert_resource(TankVisuals(out));
    state.apply(world);
}

impl Body {
    fn model(&self) -> &ngc_geo::Model {
        match self {
            Body::M60(t) => &t.model,
            Body::M113(a) => &a.model,
        }
    }
    fn model_mut(&mut self) -> &mut ngc_geo::Model {
        match self {
            Body::M60(t) => &mut t.model,
            Body::M113(a) => &mut a.model,
        }
    }
}

/// The models follow the simulation (armorcraft.js `D.render`): the hull at `fm.origin()` turned by `fm.q`, the
/// running gear's travel (`w.on ? w.s : Math.min(w.s, 0)`) and the tracks, the turret, gun and recoil, the cupola and
/// the .50s, the hatches, the TTS doors (open with turret power), the M113's ramp and vane; the glass of the vision
/// blocks hidden from inside; the whole tank hidden while the player looks through the gunner's sight. The interior:
/// only the station the player looks out of, its controls, lamps and gauges (two a frame) moved by `update`.
#[allow(clippy::too_many_arguments)]
pub fn animate(
    time: Res<Time>,
    drive: Option<NonSend<crate::drive::Drive>>,
    active: Option<Res<Active>>,
    visuals: Option<ResMut<TankVisuals>>,
    draw: Res<crate::canvas::Draw2d>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut MeshMaterial3d<ModelMaterial>, &mut Visibility), With<Mesh3d>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(drive), Some(mut visuals)) = (drive, visuals) else { return };
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    for (k, v) in visuals.0.iter_mut().enumerate() {
        let Some(u) = drive.tanks.units.get(k) else { continue };
        let d = &u.play;
        let mine = active.as_ref().is_some_and(|a| **a == u.kind);
        let fm = d.v.fm();
        let o = fm.origin();
        let in_sight = mine && matches!(u.overlay, Some(SightOverlay::Sight { .. }));
        if let Ok((mut tf, mut vis)) = objects.get_mut(v.spawned.root) {
            tf.translation = Vec3::new(o[0] as f32, o[1] as f32, o[2] as f32);
            tf.rotation = Quat::from_xyzw(fm.q.x as f32, fm.q.y as f32, fm.q.z as f32, fm.q.w as f32);
            let want = if d.exists && !in_sight { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != want {
                *vis = want;
            }
        }
        // a sleeping tank keeps its last look (`!active && dR > 250 && D.asleep && D._posed`: here at any distance)
        if !mine && d.asleep && v.posed_asleep {
            continue;
        }
        v.posed_asleep = d.asleep;
        let travel = [0, 1].map(|i| fm.wheels[i].iter().map(|w| if w.on { w.s } else { w.s.min(0.0) }).collect());
        let inside = mine && d.view == "eye" && d.inside_cam;
        let eye = mine && d.view == "eye";
        let role = d.seats[d.seat].role;
        let mut redrawn = Vec::new();
        match (&mut v.body, &d.v, &mut v.inner) {
            (Body::M60(t), Veh::M60(m), Inner::M60(i)) => {
                t.animate(&TankLook {
                    travel: Some(travel),
                    track_pos: Some(fm.track_pos),
                    thrown: fm.dmg.thrown,
                    az: m.az,
                    el: m.el,
                    recoil: m.gun.recoil,
                    cup_az: m.mg50.az,
                    mg_el: m.mg50.el,
                    hatch_driver: d.hatch.driver,
                    hatch_loader: d.hatch.loader,
                    hatch_cupola: d.hatch.cupola,
                    tts: Some(if m.power { 1.0 } else { 0.0 }),
                    light: 0.0,
                    inside,
                });
                // interior.group / gunner / commander .visible (armorcraft.js D.render)
                let show = [
                    eye && role == "driver" && inside,
                    eye && ((role == "gunner" && d.station) || (role == "loader" && inside)),
                    eye && role == "commander" && inside,
                ];
                for (o, s) in [i.driver, i.gunner, i.commander].into_iter().zip(show) {
                    i.model.graph[o].visible = s;
                }
                if show.iter().any(|s| *s) {
                    redrawn = i.update(
                        &TankInteriorIn {
                            steer: fm.ctl.steer,
                            throttle: fm.ctl.throttle,
                            brake: fm.ctl.brake,
                            range: fm.range.chars().next().unwrap_or(' '),
                            park: d.inp.park,
                            trav: d.inp.trav,
                            elev: d.inp.elev,
                            recoil: m.gun.recoil,
                            ready: m.gun.state == "ready",
                            oil_p: fm.eng.oil_p,
                            master: m.elec.master,
                            generator: m.elec.generator,
                            temp: fm.eng.temp,
                            fwd: fm.out.fwd,
                            w: fm.eng.w,
                            running: fm.eng.running,
                            fuel: fm.eng.fuel,
                            fuel_l: fm.p.fuel_l.unwrap_or(f64::NAN),
                            volts: m.elec.volts,
                            laser_range: m.laser.range,
                            battlesight: m.fc.battlesight,
                            sel: m.gun.round.unwrap_or(m.next),
                            solved: m.fc.solved,
                            laser_ready: m.laser.ready,
                            stab: m.stab,
                            hyd_p: m.hyd_p,
                            tts_cool: m.tts_cool,
                        },
                        dt,
                    );
                }
            }
            (Body::M113(a), Veh::M113(m), Inner::M113(i)) => {
                a.animate(&ApcLook {
                    travel: Some(travel),
                    track_pos: Some(fm.track_pos),
                    thrown: fm.dmg.thrown,
                    mg_az: m.mg.az,
                    mg_el: m.mg.el,
                    ramp: m.ramp,
                    vane: m.vane,
                    hatch_driver: d.hatch.driver,
                    hatch_cupola: d.hatch.cupola,
                    hatch_cargo: d.hatch.cargo,
                    inside,
                });
                // interior.driver / troops .visible
                let show = [
                    eye && role == "driver" && inside,
                    eye && (role == "troop" || (inside && (role == "driver" || role == "commander"))),
                ];
                for (o, s) in [i.driver, i.troops].into_iter().zip(show) {
                    i.model.graph[o].visible = s;
                }
                if show.iter().any(|s| *s) {
                    redrawn = i.update(
                        &M113InteriorIn {
                            steer: fm.ctl.steer,
                            brake: fm.ctl.brake,
                            throttle: fm.ctl.throttle,
                            range: fm.ctl.range.to_string(),
                            pumps: fm.water.pumps,
                            oil_p: fm.eng.oil_p,
                            generator: m.generator,
                            fwd: fm.out.fwd,
                            seats: m.seats.clone(),
                            w: fm.eng.w,
                            running: fm.eng.running,
                            temp: fm.eng.temp,
                            fuel: fm.eng.fuel,
                            fuel_l: fm.p.fuel_l.unwrap_or(f64::NAN),
                            volts: m.volts,
                        },
                        dt,
                    );
                }
            }
            _ => continue,
        }
        sync(v.body.model(), &mut v.spawned, &mut objects, &mut parts, &mut materials);
        // the faces drawn again (the gauges, the M21 panel) into whichever piece shows them
        // (rasterised by a worker: canvas.rs; the finished ones are put on a frame or two later)
        for name in redrawn {
            if let Some(tape) = v.inner.draw_canvas(&name, &draw.measure) {
                draw.redraw(crate::canvas::owner::TANK + k as u32, &name, tape, true, false);
            }
        }
        for (name, image) in draw.redrawn(crate::canvas::owner::TANK + k as u32) {
            let last = v.inner_sp.len().saturating_sub(1);
            let mut image = Some(image);
            for (i, sp) in v.inner_sp.iter_mut().enumerate() {
                let picture = if i == last { image.take() } else { image.clone() };
                if let Some(picture) = picture {
                    sp.show_image(&draw, &mut images, &mut materials, v.inner.model(), &name, picture);
                }
            }
        }
        for sp in &mut v.inner_sp {
            sync(v.inner.model(), sp, &mut objects, &mut parts, &mut materials);
        }
    }
}

// ------------------------------------------------------------------------------------------------ the effects
/// main.js's ground as the effects ask it (as fxdraw.rs's own host).
struct FxGround<'a>(&'a Ground);
impl FxGround<'_> {
    fn h(&self, x: f64, z: f64) -> f64 {
        self.0.0.lock().map(|mut zone| zone.exact(x, z)).unwrap_or(0.0)
    }
}
impl ngc_fx::Host for FxGround<'_> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        self.h(x, z).max(0.0)
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.h(x, z) <= 0.0
    }
    fn normal_at(&self, x: f64, z: f64) -> ngc_core::three::Vector3 {
        if self.is_water(x, z) {
            return ngc_core::three::Vector3::new(0.0, 1.0, 0.0);
        }
        let e = 1.5;
        ngc_core::three::Vector3::new(self.h(x - e, z) - self.h(x + e, z), 2.0 * e, self.h(x, z - e) - self.h(x, z + e))
            .normalize()
    }
}

/// The frame's effects into fxdraw.rs's simulation (armorgunnery.js and armorcraft.js's `fx` calls). Call with the
/// zone unlocked: the effects' host locks it.
pub fn apply_fx(evs: &[FxEv], fx: &mut ngc_fx::Fx, dice: &mut ngc_core::rng::Mulberry32, ground: &Ground) {
    use ngc_fx::fx::ExplodeOpts;
    use ngc_fx::pool::Motion;
    let host = FxGround(ground);
    for e in evs {
        match *e {
            FxEv::Impact(p, k) => fx.impact(dice, &host, p[0], p[1], p[2], k),
            FxEv::Explode(p, s) => fx.explode(
                dice,
                &host,
                p[0],
                p[1],
                p[2],
                s,
                &ExplodeOpts { debris: Some(3.0), crater: Some(1.6), shake: Some(0.5), ..ExplodeOpts::default() },
            ),
            FxEv::Splash(x, z) => fx.splash(dice, x, z, 0.6),
            // armorgunnery.js line 39: fx.add.spawn(x, y, z, 0, 0, 0, life, s0, s1, 1, g, b, 1)
            FxEv::Tracer(p, big) => fx.add.spawn(
                dice,
                p,
                [0.0; 3],
                if big { 0.05 } else { 0.035 },
                if big { 1.3 } else { 0.7 },
                if big { 0.9 } else { 0.5 },
                [1.0, if big { 0.75 } else { 0.45 }, if big { 0.4 } else { 0.25 }, 1.0],
                Motion::default(),
            ),
            // armorgunnery.js line 65: fx.mix.spawn(x, y + 0.3, z, vx, vy, vz, life, 0.8, 3.2, 0.5, 0.44, 0.34, 0.6,
            // 0.5, 1.6, 0.5)
            FxEv::Spark(p, v, life) => fx.mix.spawn(
                dice,
                p,
                v,
                life,
                0.8,
                3.2,
                [0.5, 0.44, 0.34, 0.6],
                Motion { grav: 0.5, drag: 1.6, wind: 0.5, ..Motion::default() },
            ),
            FxEv::Flash(p) => fx.flash(dice, p[0], p[1], p[2], 0.9),
            FxEv::Wreck(p, big) => fx.explode(
                dice,
                &host,
                p[0],
                p[1],
                p[2],
                if big { 2.4 } else { 1.6 },
                &ExplodeOpts { fire: Some(90.0), debris: Some(6.0), shake: Some(1.0), ..ExplodeOpts::default() },
            ),
        }
    }
}

// ------------------------------------------------------------------------------------------------ the sight's overlay
/// One piece of the overlay.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum SightUi {
    /// a line of the reticle (the pool's index)
    Line(usize),
    /// the eyepiece: a transparent circle in a black field
    Ring,
    /// the binoculars' second eyepiece
    Ring2,
    /// the read-outs
    Text,
    /// the chase view's mark where the gun is laid, and its label
    Mark,
    MarkText,
}
const LINES: usize = 40;

/// Spawns the overlay's pieces, hidden, under the HUD's text (`GlobalZIndex(-1)`).
pub fn spawn_overlay(mut commands: Commands) {
    let hidden = Visibility::Hidden;
    for i in 0..LINES {
        commands.spawn((
            Node { position_type: PositionType::Absolute, ..default() },
            BackgroundColor(Color::BLACK),
            hidden,
            GlobalZIndex(-1),
            SightUi::Line(i),
        ));
    }
    for k in [SightUi::Ring, SightUi::Ring2] {
        commands.spawn((
            Node { position_type: PositionType::Absolute, border_radius: BorderRadius::MAX, ..default() },
            BorderColor::all(Color::BLACK),
            hidden,
            GlobalZIndex(-1),
            k,
        ));
    }
    commands.spawn((
        Node { position_type: PositionType::Absolute, border_radius: BorderRadius::MAX, ..default() },
        BorderColor::all(Color::srgb(1.0, 0.85, 0.2)),
        hidden,
        GlobalZIndex(-1),
        SightUi::Mark,
    ));
    for k in [SightUi::Text, SightUi::MarkText] {
        commands.spawn((
            Text::new(""),
            TextFont { font_size: FontSize::Px(17.0), ..default() },
            TextColor(Color::srgb(1.0, 0.85, 0.2)),
            Node { position_type: PositionType::Absolute, ..default() },
            hidden,
            GlobalZIndex(-1),
            k,
        ));
    }
}

/// The overlay over the frame (armorsight.js `SG.draw`, as lines and text): the M35E1 day sight or the TTS (the
/// eyepiece, the aiming cross with its gap, the 2-mil azimuth ticks, the stadia; the read-outs above and below), the
/// binoculars (two eyepieces and a mil scale), or in the chase view a ring where the gun is laid with the round, its
/// state and the range beside it.
pub fn overlay(
    drive: Option<NonSend<crate::drive::Drive>>,
    active: Option<Res<Active>>,
    window: Single<&Window>,
    cam: Single<(&Camera, &GlobalTransform), crate::MainCam>,
    mut ui: Query<(&SightUi, &mut Node, &mut Visibility, Option<&mut Text>, Option<&mut BackgroundColor>)>,
) {
    let (w, h) = (window.width() as f64, window.height() as f64);
    let unit = drive.as_ref().and_then(|d| active.as_ref().and_then(|a| d.tanks.index(**a).map(|i| &d.tanks.units[i])));
    let ov = unit.and_then(|u| u.overlay.clone());
    // what each piece shows: (left, top, width, height, border) or hidden; texts
    let mut lines: Vec<[f64; 4]> = Vec::new();
    let mut ring: Option<([f64; 4], f64)> = None;
    let mut ring2: Option<([f64; 4], f64)> = None;
    let mut mark: Option<[f64; 4]> = None;
    let (mut text, mut mark_text) = (None::<(String, f64, f64)>, None::<(String, f64, f64)>);
    let mut line_col = Color::BLACK;
    let (cx, cy) = (w / 2.0, h / 2.0);
    // a field of black round an eyepiece: the border is as wide as the screen
    let eyepiece = |x: f64, y: f64, r: f64| {
        let b = w.max(h) * 1.5;
        ([x - r - b, y - r - b, 2.0 * (r + b), 2.0 * (r + b)], b)
    };
    match (&ov, unit) {
        (Some(SightOverlay::Sight { tts, fov, note }), Some(u)) => {
            let r = armorsight::sight_reticle(w, h, *fov);
            if *tts {
                line_col = Color::srgb(0.85, 0.95, 0.85);
            }
            let t = 2.0;
            // the aiming cross: four arms out of the central gap, to the eyepiece's edge
            lines.push([cx - r.r, cy - t / 2.0, r.r - r.gap, t]);
            lines.push([cx + r.gap, cy - t / 2.0, r.r - r.gap, t]);
            lines.push([cx - t / 2.0, cy - r.r, t, r.r - r.gap]);
            lines.push([cx - t / 2.0, cy + r.gap, t, (r.r - r.gap) * 0.25]);
            lines.push([cx - r.dot, cy - r.dot, 2.0 * r.dot, 2.0 * r.dot]);
            for (x, l) in &r.ticks {
                lines.push([x - 1.0, cy - l, 2.0, 2.0 * l]);
            }
            for y in &r.stadia {
                lines.push([cx - 14.0, y - 1.0, 28.0, 2.0]);
            }
            ring = Some(eyepiece(cx, cy, r.r));
            if let Veh::M60(v) = &u.play.v {
                let mut top = armorsight::status(v, *tts);
                if let Some(c) = armorsight::cooling(v, *tts) {
                    top = format!("{top}   {c}");
                }
                if !note.is_empty() {
                    top = format!("{top}\n{note}");
                }
                text = Some((format!("{top}\n\n{}", armorsight::readout(v)), cx - r.r * 0.6, cy + r.r * 0.62));
            }
        }
        (Some(SightOverlay::Binos { fov }), _) => {
            let (r, half, mil) = armorsight::binos(w, h, *fov);
            ring = Some(eyepiece(cx - half, cy, r));
            ring2 = Some(([cx + half - r - 3.0, cy - r - 3.0, 2.0 * r + 6.0, 2.0 * r + 6.0], 3.0));
            // the mil scale in the right eyepiece: a line with a tick every 10 mils
            let x0 = cx + half;
            lines.push([x0 - 50.0 * mil, cy, 100.0 * mil, 1.5]);
            for k in -5..=5 {
                lines.push([x0 + k as f64 * 10.0 * mil - 0.75, cy - 6.0, 1.5, 12.0]);
            }
            text = Some(("BINOCULARS 7 X 50".into(), cx - 80.0, cy + r + 8.0));
        }
        (Some(SightOverlay::Chase { point, ready, label }), _) => {
            let (camera, at) = *cam;
            if let Ok(p) = camera.world_to_viewport(at, Vec3::new(point[0] as f32, point[1] as f32, point[2] as f32)) {
                let (x, y) = (p.x as f64, p.y as f64);
                if x > -0.1 * w && x < 1.1 * w && y > -0.1 * h && y < 1.1 * h {
                    mark = Some([x - 14.0, y - 14.0, 28.0, 28.0]);
                    mark_text = Some((label.clone(), x + 20.0, y - 9.0));
                    if !ready {
                        line_col = Color::srgb(0.6, 0.6, 0.6);
                    }
                }
            }
        }
        _ => {}
    }
    for (k, mut node, mut vis, txt, bg) in &mut ui {
        let show = |node: &mut Node, r: [f64; 4]| {
            node.left = px(r[0] as f32);
            node.top = px(r[1] as f32);
            node.width = px(r[2] as f32);
            node.height = px(r[3] as f32);
        };
        let on = match *k {
            SightUi::Line(i) => match lines.get(i) {
                Some(&r) => {
                    show(&mut node, r);
                    if let Some(mut bg) = bg
                        && bg.0 != line_col
                    {
                        bg.0 = line_col;
                    }
                    true
                }
                None => false,
            },
            SightUi::Ring | SightUi::Ring2 => match if *k == SightUi::Ring { ring } else { ring2 } {
                Some((r, b)) => {
                    show(&mut node, r);
                    node.border = UiRect::all(px(b as f32));
                    true
                }
                None => false,
            },
            SightUi::Mark => match mark {
                Some(r) => {
                    show(&mut node, r);
                    node.border = UiRect::all(px(3.0));
                    true
                }
                None => false,
            },
            SightUi::Text | SightUi::MarkText => {
                match if *k == SightUi::Text { text.as_ref() } else { mark_text.as_ref() } {
                    Some((s, x, y)) => {
                        node.left = px(*x as f32);
                        node.top = px(*y as f32);
                        if let Some(mut t) = txt
                            && t.0 != *s
                        {
                            t.0 = s.clone();
                        }
                        true
                    }
                    None => false,
                }
            }
        };
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

/// The tank's numbers for the report's line.
pub fn summary(u: &TankUnit, log: &ShotLog) -> String {
    let fm = u.play.v.fm();
    let mut s = format!(
        "range {}, engine {} {:.0} rpm, turret power {}, hatches driver {:.1} / cupola {:.1}",
        fm.range,
        if fm.eng.running { "running" } else { "off" },
        fm.eng.w * 9.549,
        match &u.play.v {
            Veh::M60(v) =>
                if v.hyd_p > 0.5 {
                    "on"
                } else {
                    "off"
                },
            Veh::M113(_) => "-",
        },
        u.play.hatch.driver,
        u.play.hatch.cupola
    );
    if let Some((t, p, d)) = log.first {
        let el = m::asin(d[1].clamp(-1.0, 1.0)).to_degrees();
        s += &format!(
            "; main gun: {} round(s), the first at {t:.1} s from x {:.1} y {:.2} z {:.1} at {el:+.2} deg",
            log.fired, p[0], p[1], p[2]
        );
        match log.landed {
            Some((tl, q, how)) => {
                s += &format!(
                    ", came down ({how}) at x {:.1} y {:.2} z {:.1}, {:.0} m away after {:.2} s (tracer's highest {:.1} m)",
                    q[0],
                    q[1],
                    q[2],
                    m::hypot2(q[0] - p[0], q[2] - p[2]),
                    tl - t,
                    log.apex
                );
            }
            None => s += ", still in flight or out of sight",
        }
    }
    if log.felled > 0 {
        s += &format!("; {} tree(s) pushed over (still drawn standing)", log.felled);
    }
    s
}
