//! The motor pool by HOME ISLAND's pad, drivable: the M151A2 and the M35A2 as ngc-ground's `WheeledPlay`
//! (wheeledcraft.js + cabin.js, golden-tested), the M60A3 and the M113A2 as its `ArmorPlay` (armorcraft.js: tanks.rs),
//! on the program's world; their models moved from the simulation, their cameras, HUD and sound.
//!
//! What is the game's and what is not:
//! - The vehicles (`WheeledPlay`: seats, controls, start-up, gearbox, the fixed 1/60 s steps of vehiclefm.rs on
//!   wheeledenv.rs's world, the camera's anchor, the HUD's lines) and the ground host (`GroundHost`) are the ports.
//!   This file is their host, as main.js and motorpool.js are in the JS: the terrain is `SimZone::exact` (main.js
//!   `terrainH`), the pads, islands and cave shafts are the zone's, the roads are its `net`, the buildings and walls are
//!   `ngc_world::solid` (main.js `worldSolid`: the ground host's collider source, floors and stairs) and
//!   wheeledworld.rs's `WorldObstacles` (motorpool.js `WO`), the trees are `naturehost::zone_trees` (main.js `TREES`).
//! - **The crafts' footprints** (`crafts.bounds`) are the vehicles' own `bounds()` and the parked Huey's cabin and
//!   boom, taken once at the start of each frame (the JS asks them live). As in motorpool.js, a wheeled vehicle
//!   collides with the other wheeled vehicles (`vehiclesNear`: the M151 and the M35) and not with the tanks; a tank
//!   pushes against every craft's footprint (armorworld.js `bounds`).
//! - **No war and no ships** in the program yet: no units, no carrier deck, `deckY` nothing, `shipNear` false.
//!   Nothing shoots at the vehicles; what they fire hits only the ground (the wheeled guns' rounds are counted, not
//!   drawn; the tanks' rounds fly, are drawn as tracers and land: tanks.rs).
//! - **Handing over** is F1 (the UH-1H), F2 (the M151's driver's seat), F3 (the M35's), F4 (the M60A3's), F5 (the
//!   M113A2's), from the landed helicopter or from any vehicle stopped. main.js walks the Marine from one to the other;
//!   the program hands over at once (a departure); F8 or Y gets out on foot (foot.rs), and on foot Y gets into the
//!   nearest craft within reach.
//! - The wheeled models: `build_m151_mesh` / `build_m35_mesh` (the M35 in wheeledcraft.js's variant: the ring mount,
//!   the bows without the cover, the seats down) with `animate(lookFrom(sim))` (wheel travel, steer, spin, camber,
//!   the suspension arms and springs, the axles and shafts) and the gun (the M151's M60 on its pedestal, the M35's M2
//!   on its ring) laid on the gunner's aim; the driver's place (interior.js). The pose is put on the engine's root
//!   entity, not on the model's root object, so the arms' `lookAt` (a model-frame point taken as a world point: a JS
//!   defect, findings/native-models-ground.md) aims right here. Not drawn: the driver's figure, dust, exhaust, the
//!   lamps' sprites, the far LOD.
//!
//! Keys while driving a wheeled vehicle (wheeledcraft.js): W / S throttle and brake (S held when stopped reverses),
//! A / D steer, Space handbrake, I engine, H horn, N gearbox mode (E / Q change gear in semi / manual), U 4x4, G fording
//! kit, O lights, T change a wheel, X extinguisher, V driver's / chase view, Tab or [ ] seats (the gunner: mouse or
//! arrows aim, left button or F fires, R reloads). The mouse looks while the right button is held. The tanks' keys:
//! tanks.rs.

use crate::canvas::Draw2d;
use crate::hotas::Hotas;
use crate::huey::{Flight, Ground, Hud};
use crate::model::{ModelMaterial, Spawned, spawn_model, sync};
use crate::motorpool::{ROW, STEP};
use crate::tanks::{AHost, Tanks};
use bevy::ecs::system::SystemState;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use ngc_core::three::{Euler, ObjId, Order};
use ngc_ground::armor::armorworld::ArmTree;
use ngc_ground::play::armorplay::{ArmCtx, ArmHotas, ArmSound, ArmorInput, ArmorPlayHost};
use ngc_ground::play::wheeledplay::{HotasIn, PlayCtx, WheeledHost, WheeledInput, WheeledKeys, WheeledPlay};
use ngc_ground::root::ground::{
    Collider, GBox, GrDims, GrIsland, GrIslandPad, GrPad, GrShip, GrTree, GroundHost, GroundWorld,
};
use ngc_ground::wheeled::spec;
use ngc_ground::wheeled::vehiclefm::{Range, seeded_rnd};
use ngc_ground::wheeled::vehicleguns::GunRounds;
use ngc_ground::wheeled::wheeledenv::{RoadPt, WBox, WCircle, WheeledWorld, WorldEnv};
use ngc_ground::wheeled::wheeledworld::WorldObstacles;
use ngc_models_ground::canvas as mkcanvas;
use ngc_models_ground::interior::{Interior, build_interior};
use ngc_models_ground::m35model::{M35, build_m35_mesh};
use ngc_models_ground::m151model::{M151, build_m151_mesh};
use ngc_models_ground::modelkit::{Look, WheelLook};
use ngc_war::SimZone;
use ngc_war::landinghard::on_hard;
use ngc_war::zone::exact_on;
use ngc_world::damage::Damage;
use ngc_world::layout::Item;
use ngc_world::naturehost::{KeepBase, KeepPad, NatureGround, ZoneKeep, zone_trees};
use ngc_world::net::{Net, RoadHere};
use ngc_world::solid::{SPart, Solid};
use ngc_world::{ISLANDS, in_zone};
use std::sync::Arc;
use std::time::Instant;

/// The parked craft's footprint ids (the vehicles': 101 the M151, 102 the M35, tanks.rs 103 / 104).
const HUEY_ID: u64 = 1;
/// main.js `HOLE_R`: a cave shaft's radius; the vehicles' world keeps 0.6 m more off it (motorpool.js `holes`).
pub const HOLE_R: f64 = 9.0;
/// heli.js `SKID_Y` (= -UH1H.SKID_Z): the skids under the Huey's reference point.
const SKID_Y: f64 = -1.84;
/// The program camera's field of view (the settings', testui.rs): `V.fov(ck)` narrows it for the gunner.
fn fov() -> f64 {
    crate::testui::fov() as f64
}

/// Which craft the player is in. The helicopter's systems (`huey::fly`, `follow`, `hud`, its sound) run only while it
/// is `Huey`; the parked helicopter stays where it is.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Active {
    Huey,
    M151,
    M35,
    M60,
    M113,
    /// the F/A-18A off the ALBATROSS (jet.rs: F6)
    Jet,
    /// the F-14A off the ALBATROSS (tomcat.rs: F7)
    Tomcat,
    /// the Marine on foot (foot.rs: F8)
    Foot,
}

impl Active {
    /// The wheeled vehicle's index in `Drive::cars`.
    pub fn car(self) -> Option<usize> {
        match self {
            Active::M151 => Some(0),
            Active::M35 => Some(1),
            _ => None,
        }
    }
    /// A tracked vehicle (tanks.rs).
    pub fn tank(self) -> bool {
        matches!(self, Active::M60 | Active::M113)
    }
    fn name(self) -> &'static str {
        match self {
            Active::Huey => "UH-1H",
            Active::M151 => "M151A2",
            Active::M35 => "M35A2",
            Active::M60 => "M60A3",
            Active::M113 => "M113A2",
            Active::Jet => "F/A-18A",
            Active::Tomcat => "F-14A",
            Active::Foot => "MARINE ON FOOT",
        }
    }
    /// The action that puts the player in it (binds.rs: F1 - F8 by default).
    const KEYS: [(crate::binds::Act, Active); 8] = {
        use crate::binds::Act as A;
        [
            (A::CraftHuey, Active::Huey),
            (A::CraftM151, Active::M151),
            (A::CraftM35, Active::M35),
            (A::CraftM60, Active::M60),
            (A::CraftM113, Active::M113),
            (A::CraftHornet, Active::Jet),
            (A::CraftTomcat, Active::Tomcat),
            (A::CraftFoot, Active::Foot),
        ]
    };
}

/// Run condition: the helicopter is the player's craft (or the vehicles are not in the program).
pub fn in_huey(active: Option<Res<Active>>) -> bool {
    active.is_none_or(|a| *a == Active::Huey)
}

/// A wheeled vehicle's model.
enum Body {
    M151(Box<M151>),
    M35(Box<M35>),
}
impl Body {
    fn model(&self) -> &ngc_geo::Model {
        match self {
            Body::M151(b) => &b.model,
            Body::M35(b) => &b.model,
        }
    }
    fn model_mut(&mut self) -> &mut ngc_geo::Model {
        match self {
            Body::M151(b) => &mut b.model,
            Body::M35(b) => &mut b.model,
        }
    }
    fn shell(&self) -> Vec<ObjId> {
        match self {
            Body::M151(b) => b.shell.clone(),
            Body::M35(b) => b.shell.clone(),
        }
    }
}

/// A wheeled vehicle's model and its entities.
pub struct CarVisual {
    body: Body,
    spawned: Spawned,
    /// posed since it fell asleep (a parked, sleeping vehicle does not move: wheeledcraft.js `lastLook`)
    posed_asleep: bool,
    /// the driver's place (interior.js): wheel, hands and arms, pedals, levers, the instrument panel
    interior: Interior,
    /// the panel's background (drawn once; the gauges are drawn over it at each redraw)
    panel_bg: Arc<ngc_canvas::Tape>,
    /// whether the hands and arms show
    driver_shown: bool,
}
#[derive(Resource)]
pub struct CarVisuals(Vec<CarVisual>);

/// The world as the vehicles' hosts ask it (the parts that are not the zone itself).
pub struct DriveWorld {
    solid: Solid,
    dmg: Damage,
    wo: WorldObstacles,
    pads: Vec<GrPad>,
    islands: Vec<GrIsland>,
    /// the cave bases (x, z): `holeOf`
    pub bases: Vec<[f64; 2]>,
    /// the zone's items (armorworld.js's village houses)
    pub items: Vec<Item>,
    /// this frame's footprints: the wheeled vehicles', the tanks', the parked Huey's cabin and tail boom
    pub cars: Vec<GBox>,
    pub tracks: Vec<GBox>,
    pub huey: Vec<GBox>,
}
impl DriveWorld {
    /// `crafts.bounds(skip)`: every craft's footprint but `skip`'s.
    pub fn craft_boxes(&self, skip: Option<u64>) -> Vec<GBox> {
        self.cars
            .iter()
            .chain(&self.tracks)
            .chain(&self.huey)
            .filter(|b| skip.is_none() || b.id != skip)
            .copied()
            .collect()
    }
}

/// The `--autodrive` check: the engine started, then full throttle (the M35 and the tanks first turn east, out of the
/// row; the M60A3's gunner then fires one round).
#[derive(Default)]
struct Auto {
    started: bool,
    t: f64,
    gunner: bool,
}

/// Numbers for the report.
#[derive(Default)]
struct Stats {
    /// the camera's travel from frame to frame while driving faster than 10 km/h: frames, frames it did not move
    /// (under a millimetre), the sum and the sum of squares of the speed it moved at (m/s), the last place
    cam_frames: u32,
    cam_still: u32,
    cam_v: (f64, f64),
    cam_last: Option<Vec3>,
    cam_fast: bool,
    top_kmh: f64,
    start: [f64; 3],
    driven_t: f64,
    frames: u64,
    sim_s: f64,
}

/// A wheeled vehicle.
pub struct Car {
    pub play: WheeledPlay,
    pub id: u64,
    pub kind: Active,
}

/// The vehicles and their world. On the main thread: the play structs share their specs (`Rc`) and the world solid
/// holds a ground function that is not `Send`.
pub struct Drive {
    pub cars: Vec<Car>,
    pub tanks: Tanks,
    gr: GroundHost,
    we: WorldEnv,
    guns: GunRounds,
    world: DriveWorld,
    rnd: Mulberry32,
    /// the last thing a craft said (`say(text, seconds)`) and how long it still shows
    said: (String, f64),
    auto: Option<Auto>,
    /// the vehicle `--drive` put the player in (the report's)
    start: Active,
    /// the Huey's chase / cockpit view when the player left it
    huey_chase: bool,
    /// the HOTAS buttons that the craft reads as edges and hotas.rs gives as held: eject, wheel brake
    prev_held: [bool; 2],
    stats: Stats,
    /// what the start-up cost (ms): the world solid's pieces, the trees, the vehicles
    pub init_ms: f64,
    /// the wheeled vehicle whose voice sound.rs plays (the player's)
    pub voice: usize,
    /// the new vehicles Backspace gave (the report)
    pub renewed: u32,
    /// steering with weight (steer.rs; `NGC_STEER=js` off): the wheeled vehicles' wheels and their record, the tanks'
    /// yoke and laterals, and the HOTAS lever as the game would have taken it (its last value, whether it has moved)
    steer_native: bool,
    pub wheels: [crate::steer::Wheel; 2],
    pub traces: [crate::steer::Trace; 2],
    pub tillers: [crate::steer::Tiller; 2],
    lever: [(Option<f64>, bool); 2],
    /// the wheeled vehicles' drawn pose between their last two 60 Hz steps (`NGC_LERP=off`: at the last step, as
    /// before)
    pub poses: [Pose; 2],
}

/// A wheeled vehicle's pose at its last two simulation steps and the fraction of a step the frame is past the last:
/// the model and its camera are drawn in between, so that at 150 frames a second the vehicle moves every frame and
/// not on two frames of five (WheeledPlay steps at a fixed 60 Hz). The simulation is not touched; the drawn pose is
/// one step behind it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    pub prev: (Vec3, Quat),
    pub cur: (Vec3, Quat),
    pub alpha: f32,
    pub on: bool,
    seen: bool,
}
impl Pose {
    fn note(&mut self, s: &ngc_ground::wheeled::vehiclefm::VehicleSim, acc: f64) {
        let now = (
            Vec3::new(s.pos[0] as f32, s.pos[1] as f32, s.pos[2] as f32),
            Quat::from_xyzw(s.q[0] as f32, s.q[1] as f32, s.q[2] as f32, s.q[3] as f32),
        );
        if !self.seen || now.0.distance(self.cur.0) > 5.0 {
            // the first sight, or a jump (a new vehicle): no in-between
            (self.prev, self.cur, self.seen) = (now, now, true);
        } else if now != self.cur {
            (self.prev, self.cur) = (self.cur, now);
        }
        self.alpha = (acc * 60.0).clamp(0.0, 1.0) as f32;
        self.on = std::env::var("NGC_LERP").map_or(true, |v| v != "off");
    }
    /// The pose drawn this frame.
    pub fn drawn(&self) -> (Vec3, Quat) {
        if !self.on {
            return self.cur;
        }
        (self.prev.0.lerp(self.cur.0, self.alpha), self.prev.1.slerp(self.cur.1, self.alpha))
    }
}

/// The program's world as `WheeledPlay` and the ground host see it.
struct Host<'a> {
    zone: &'a mut SimZone,
    w: &'a mut DriveWorld,
    active: bool,
    said: &'a mut (String, f64),
    /// seats to move by (Tab, [ ], the HOTAS's gear button): applied after the frame
    seat_step: i32,
}

impl Stats {
    /// The camera's travel this frame (the proof of the interpolation: a camera that moves on two frames of five
    /// stands still on the other three).
    fn travel(&mut self, at: Vec3, dt: f64) {
        if let Some(last) = self.cam_last.replace(at)
            && self.cam_fast
        {
            let d = at.distance(last) as f64;
            self.cam_frames += 1;
            if d < 1e-3 {
                self.cam_still += 1;
            }
            let v = d / dt.max(1e-4);
            self.cam_v.0 += v;
            self.cam_v.1 += v * v;
        }
    }
}

impl Host<'_> {
    /// main.js `terrainH` for the world's generators: the exact ground through the zone's own net.
    fn solid_near(&mut self, x: f64, z: f64, r: f64) -> Vec<SPart> {
        let SimZone { net, .. } = &mut *self.zone;
        self.w.solid.near(net, &self.w.dmg, &mut |n: &mut Net, x, z| n.island_h(x, z), x, z, r)
    }
}

impl GroundWorld for Host<'_> {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        self.zone.exact(x, z)
    }
    fn hole_of(&mut self, x: f64, z: f64) -> bool {
        self.w.bases.iter().any(|b| m::hypot2(x - b[0], z - b[1]) < HOLE_R)
    }
    fn in_zone(&mut self, x: f64, z: f64) -> bool {
        in_zone(x, z)
    }
    fn has_zone_ground(&self) -> bool {
        true
    }
    fn zone_ground(&mut self, x: f64, z: f64) -> &'static str {
        // main.js: SURFACE[zoneSurf(x, z)].ground (on the ground the world was built on: --terrain)
        self.zone.net.terrain_profile().surface(x, z).ground
    }
    fn pads(&self) -> &[GrPad] {
        &self.w.pads
    }
    fn islands(&self) -> &[GrIsland] {
        &self.w.islands
    }
    // no war in the program: no units, no carrier, no decks
    fn units(&self) -> &[GrShip] {
        &[]
    }
    fn carrier(&self) -> Option<GrShip> {
        None
    }
    fn deck_y(&mut self, _x: f64, _z: f64) -> f64 {
        -1e9
    }
    fn ship_at(&mut self, _x: f64, _z: f64) -> Option<u64> {
        None
    }
    fn has_crafts(&self) -> bool {
        true
    }
    fn craft_bounds(&mut self, skip: Option<u64>) -> Vec<GBox> {
        self.w.craft_boxes(skip)
    }
    // main.js: GR.addColliderSource((x, z, r) => worldSolid.near(x, z, r)); GR.addFloor(worldSolid.floor);
    // GR.addStairs(worldSolid.stairAt); GR.roadAt = world.roadAt (its addSurface is commented out in main.js)
    fn floor_providers(&mut self, x: f64, z: f64, y: f64, step: f64, f: f64) -> f64 {
        let SimZone { net, .. } = &mut *self.zone;
        match self.w.solid.floor(net, &self.w.dmg, &mut |n: &mut Net, x, z| n.island_h(x, z), x, z, y, step) {
            Some(v) if v > f => v,
            _ => f,
        }
    }
    fn collider_source_count(&self) -> usize {
        1
    }
    fn collider_source(&mut self, _k: usize, x: f64, z: f64, r: f64) -> Vec<Collider> {
        // a part is a box when it has a half-length (ground.js `c.hl ? pushBox : pushCircle`), else a circle
        self.solid_near(x, z, r)
            .into_iter()
            .map(|p| Collider {
                x: p.x,
                z: p.z,
                r: p.r.unwrap_or(0.0),
                yaw: p.yaw,
                hl: (p.hl > 0.0).then_some(p.hl),
                hw: p.hw,
                y0: Some(p.y0),
                y1: Some(p.y1),
                soft: p.soft,
                id: None,
            })
            .collect()
    }
    fn stair_sources(&mut self, x: f64, z: f64, y: f64) -> bool {
        let SimZone { net, .. } = &mut *self.zone;
        self.w.solid.stair_at(net, &self.w.dmg, &mut |n: &mut Net, x, z| n.island_h(x, z), x, z, y)
    }
    fn road_at(&mut self, x: f64, z: f64) -> Option<bool> {
        Some(self.zone.net.road_at(x, z).is_some())
    }
}

impl WheeledWorld for Host<'_> {
    fn has_world_road_at(&self) -> bool {
        true
    }
    fn world_road_at(&mut self, x: f64, z: f64) -> Option<RoadHere> {
        self.zone.net.road_at(x, z)
    }
    fn has_road_point(&self) -> bool {
        true
    }
    fn road_point(&mut self, road: i64, s: f64) -> RoadPt {
        // world.roadPoint(world.roadById(road), s, 0)
        let net = &self.zone.net;
        let Some(r) = net.roads.iter().find(|r| r.id as i64 == road) else { return RoadPt::default() };
        let p = ngc_world::net::road_point(r, s, 0.0);
        RoadPt { x: p.x, z: p.z, dx: p.dx, dz: p.dz }
    }
    fn buildings_near(&mut self, x: f64, z: f64, r: f64) -> (Vec<WBox>, Vec<WCircle>) {
        let SimZone { net, bases, pads, hards, .. } = &mut *self.zone;
        let (bases, pads, hards) = (&*bases, &*pads, &*hards);
        self.w.wo.near(&mut |n: &mut Net, x, z| exact_on(n, bases, pads, hards, x, z), net, x, z, r)
    }
    /// motorpool.js `vehiclesNear`: the other wheeled vehicles near (their footprints)
    fn vehicles_near(&mut self, me: Option<u64>, x: f64, z: f64, r: f64) -> Option<Vec<GBox>> {
        Some(
            self.w
                .cars
                .iter()
                .filter(|b| b.id != me && (b.x - x).abs() < r + 8.0 && (b.z - z).abs() < r + 8.0)
                .copied()
                .collect(),
        )
    }
    fn ship_near(&mut self, _x: f64, _z: f64, _r: f64) -> Option<bool> {
        Some(false)
    }
}

impl WheeledHost for Host<'_> {
    fn say(&mut self, text: &str, secs: f64) {
        *self.said = (text.to_string(), secs);
    }
    fn is_active(&self) -> bool {
        self.active
    }
    fn get_in_out(&mut self) {
        self.say("Y OR F8: OUT ON FOOT  ·  F1: BACK TO THE UH-1H", 2.0);
    }
    fn cycle_seat(&mut self, d: i32) {
        self.seat_step += d;
    }
    fn key(&mut self, code: &str) -> bool {
        if code == "KeyY" {
            self.get_in_out();
            return true;
        }
        false
    }
    fn hint_extra(&self) -> String {
        String::new()
    }
}

/// main.js's ground as the tree placement asks it (as nature.rs does: the same trees the forest draws).
struct TreeGround<'a> {
    zone: &'a mut SimZone,
}
impl NatureGround for TreeGround<'_> {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        self.zone.terrain_h(x, z)
    }
    fn cleared_at(&mut self, x: f64, z: f64) -> bool {
        self.zone.net.cleared_at(x, z)
    }
    fn clearing_at(&mut self, x: f64, z: f64) -> bool {
        self.zone.net.clearing_at(x, z).is_some()
    }
    fn on_hard(&mut self, x: f64, z: f64, m: f64) -> bool {
        on_hard(&self.zone.hards, x, z, m).is_some()
    }
    fn solid_near(&mut self, _x: f64, _z: f64, _r: f64) -> Vec<SPart> {
        Vec::new()
    }
}

/// The motor pool's slot `i` (motorpool.rs: the row by HOME ISLAND's pad; 0 the M151, 1 the M35, 2 the M60A3, 3 the
/// M113A2).
fn slot(i: usize) -> (f64, f64) {
    let home = &ISLANDS[0];
    (home.x + ROW[0] + STEP[0] * i as f64, home.z + ROW[1] + STEP[1] * i as f64)
}

/// A wheeled vehicle's model with its markings, its driver's place and the panel's first face.
fn build_car(draw: &Draw2d, kind: Active) -> (Body, Interior, Arc<ngc_canvas::Tape>) {
    let (mut body, sp, canvases) = match kind {
        Active::M35 => {
            // wheeledcraft.js TYPES.m35.variant: { ring: true, cover: 'bows', seats: 'down' }
            let t = build_m35_mesh(|o| {
                o.ring = true;
                o.cover = "bows".into();
                o.seats = "down".into();
            });
            let c = t.canvases.clone();
            (Body::M35(Box::new(t)), spec::m35(), c)
        }
        _ => {
            let t = build_m151_mesh(|_| {});
            let c = t.canvases.clone();
            (Body::M151(Box::new(t)), spec::m151(), c)
        }
    };
    // wheeledcraft.js ensureModel: the driver's place (interior.js) goes into the model's group
    let interior = build_interior(&sp, body.model_mut());
    // the markings (stars, stencils) as the JS draws them, and the instrument panel's first face
    let names = mkcanvas::names(&canvases);
    let marks = draw.textures(&names, |n, ms| mkcanvas::draw_seeded(&canvases, n, ms));
    body.model_mut().textures.extend(marks);
    let mut g = Mulberry32::new(1980);
    let bg = Arc::new(interior.draw_background(&draw.measure, &mut || g.next_f64()));
    let face = interior.draw_panel(&draw.measure, &bg, &interior.panel_look);
    body.model_mut().textures.push(draw.texture(&interior.canvas.key, &face, true, false));
    // the hands and arms only with a driver at the wheel, in the army's gloves and sleeves (wheeledcraft.js setDriver)
    interior.set_driver(body.model_mut(), false, Some((0x3a3626, 0x4a5232)));
    (body, interior, bg)
}

/// Builds the vehicles' models, their world and their play structs, and parks them in the motor pool. With `--drive`
/// the player starts in the chosen one's driver's seat. Runs once at start, after the zone and the world exist.
pub fn init(world: &mut World) {
    let args = world.resource::<crate::Args>().clone();
    if args.bare {
        return;
    }
    let t0 = Instant::now();
    // ---- the models
    let cars: Vec<_> = {
        let draw = world.resource::<Draw2d>();
        [Active::M151, Active::M35].map(|k| build_car(draw, k)).into_iter().collect()
    };
    {
        let mut state: SystemState<(
            Commands,
            ResMut<Assets<Mesh>>,
            ResMut<Assets<ModelMaterial>>,
            ResMut<Assets<Image>>,
        )> = SystemState::new(world);
        let Ok((mut commands, mut meshes, mut materials, mut images)) = state.get_mut(world) else {
            warn!("drive: the model's resources are missing: no vehicles");
            return;
        };
        let mut out = Vec::new();
        for (mut body, interior, panel_bg) in cars {
            let spawned = spawn_model(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                body.model(),
                Transform::default(),
            );
            // the model's root stays at the origin; the pose goes on the entity (see the module's notes)
            let md = body.model_mut();
            let root = md.root;
            md.graph.update_matrix_world(root, true);
            out.push(CarVisual { body, spawned, posed_asleep: false, interior, panel_bg, driver_shown: false });
        }
        commands.insert_resource(CarVisuals(out));
        state.apply(world);
    }
    crate::tanks::spawn_models(world);
    let model_ms = t0.elapsed().as_secs_f64() * 1e3;

    // ---- their world
    let t1 = Instant::now();
    let ground = world.resource::<Ground>();
    let mut zone = ground.0.lock().expect("ground");
    let pads: Vec<GrPad> = zone.pads.iter().map(|p| GrPad { x: p.x, z: p.z, cave: ISLANDS[p.isl].cave() }).collect();
    let islands: Vec<GrIsland> = ISLANDS
        .iter()
        .enumerate()
        .map(|(i, s)| GrIsland {
            name: s.name.into(),
            x: s.x,
            z: s.z,
            r: s.r,
            owner: s.owner as i32,
            pad: zone.pads.get(i).map(|p| GrIslandPad { x: p.x, z: p.z, r: p.r }),
            // the war's structures (buildings, AA sites) are not in the program
            structs: None,
        })
        .collect();
    let bases: Vec<[f64; 2]> = zone.bases.iter().map(|b| [b.x, b.z]).collect();
    // main.js: createWorldSolid({ hf: islandH, zone: world.zone, zoneHf: terrainH }); motorpool.js's WO on the
    // zone's items. (world.rs made the same pieces for drawing; asked again here, the net hands back its cache.)
    let pieces = {
        let SimZone { net, bases, pads, hards, .. } = &mut *zone;
        let (bases, pads, hards) = (&*bases, &*pads, &*hards);
        net.zone_items(&|n: &mut Net, x, z| exact_on(n, bases, pads, hards, x, z))
    };
    let items: Vec<Item> = pieces.iter().flat_map(|e| e.items.iter().cloned()).collect();
    let (zb, zp, zh) = (zone.bases.clone(), zone.pads.clone(), zone.hards.clone());
    let solid =
        Solid::new(Some(pieces), Some(Box::new(move |n: &mut Net, x: f64, z: f64| exact_on(n, &zb, &zp, &zh, x, z))));
    let pieces_ms = t1.elapsed().as_secs_f64() * 1e3;
    // main.js TREES: the zone's trees as the ground host's and the armour world's colliders
    let t2 = Instant::now();
    let keep = ZoneKeep {
        pads: zone.pads.iter().map(|p| KeepPad { x: p.x, z: p.z, r: p.r, cave: ISLANDS[p.isl].cave() }).collect(),
        bases: zone.bases.iter().map(|b| KeepBase { x: b.x, z: b.z }).collect(),
    };
    let zt = zone_trees(&mut TreeGround { zone: &mut zone }, &keep);
    let trees: Vec<GrTree> = zt.iter().map(|t| GrTree { x: t.x, y: t.y, z: t.z, r: t.r, src: None }).collect();
    let arm_trees: Vec<ArmTree> = zt.iter().map(|t| ArmTree { x: t.x, y: t.y, z: t.z, r: t.r }).collect();
    let trees_ms = t2.elapsed().as_secs_f64() * 1e3;
    let mut dw = DriveWorld {
        solid,
        dmg: Damage::new(),
        wo: WorldObstacles::new(items.clone()),
        pads,
        islands,
        bases: bases.clone(),
        items,
        cars: Vec::new(),
        tracks: Vec::new(),
        huey: Vec::new(),
    };
    // ships.js CARRIER (L, DECK, the tower's x and z): only its ladders are built from it, and there is no carrier
    let gr = GroundHost::new(GrDims { l: 120.0, deck: 8.0, tower_x: 10.5, tower_z: 17.0 }, &trees);
    let mut we = WorldEnv::new(bases.iter().map(|b| [b[0], b[1], HOLE_R + 0.6]).collect());
    let mut guns = GunRounds::new();

    // ---- the vehicles, parked where motorpool.rs used to stand them, facing as they did
    let t3 = Instant::now();
    let start = match args.vehicle.as_str() {
        "m35" => Active::M35,
        "m60" => Active::M60,
        "m113" => Active::M113,
        _ => Active::M151,
    };
    let drive_now = args.drive || args.autodrive;
    let mut said = (String::new(), 0.0);
    let mut cars = Vec::new();
    for (i, (kind, ty, id, seed)) in
        [(Active::M151, "m151", 101u64, 151u32), (Active::M35, "m35", 102, 35)].into_iter().enumerate()
    {
        let mut play = WheeledPlay::new(ty, &format!("{ty}-1"), id, seeded_rnd(seed));
        let (x, z) = slot(i);
        let mut host = Host { zone: &mut zone, w: &mut dw, active: false, said: &mut said, seat_step: 0 };
        let mut c = PlayCtx { gr: &gr, we: &mut we, guns: &mut guns };
        play.spawn_at(&mut c, &mut host, x, None, z, 0.0, None, false, None, None);
        cars.push(Car { play, id, kind });
    }
    dw.cars = cars.iter().filter_map(|c| c.play.bounds(c.id)).collect();
    let mut tanks = Tanks::new(&mut zone, &dw, &arm_trees, slot);
    dw.tracks = tanks.boxes().collect();
    let mut start_at = [0.0; 3];
    if let Some(i) = start.car() {
        let p = &mut cars[i].play;
        let mut host = Host { zone: &mut zone, w: &mut dw, active: drive_now, said: &mut said, seat_step: 0 };
        if drive_now {
            p.enter(&mut host, 0);
            // the program's convention: the chase view unless `--cockpit` (F2 in the game gives the driver's eye)
            if !args.cockpit {
                p.key(&mut host, "KeyV");
            }
        }
        start_at = p.sim.pos;
    } else if let Some(k) = tanks.index(start) {
        let t = &mut tanks;
        let u = &mut t.units[k];
        let mut h = AHost {
            zone: &mut zone,
            w: &dw,
            active: drive_now,
            said: &mut said,
            fx: &mut t.fx,
            log: &mut t.log,
            cam: [0.0; 3],
            idx: k,
            sounds: &mut t.sounds,
            seat_step: 0,
        };
        if drive_now {
            let seat = u.play.seats.iter().position(|s| s.role == "driver").unwrap_or(0);
            u.play.enter(&mut h, seat);
            if !args.cockpit {
                u.play.key(&mut h, "KeyV");
            }
        }
        start_at = u.play.v.fm().origin();
    }
    let play_ms = t3.elapsed().as_secs_f64() * 1e3;
    drop(zone);
    let init_ms = t0.elapsed().as_secs_f64() * 1e3;
    for c in &cars {
        info!(
            "drive: {} at x {:.1}, y {:.2}, z {:.1} (on the ground: {})",
            c.kind.name(),
            c.play.sim.pos[0],
            c.play.sim.pos[1],
            c.play.sim.pos[2],
            c.play.sim.on_ground
        );
    }
    for u in &tanks.units {
        let o = u.play.v.fm().origin();
        info!("drive: {} at x {:.1}, y {:.2}, z {:.1}", u.kind.name(), o[0], o[1], o[2]);
    }
    info!(
        "drive: models {model_ms:.0} ms, world solid and obstacles {pieces_ms:.0} ms, {} trees {trees_ms:.0} ms, \
         spawn {play_ms:.0} ms",
        trees.len()
    );
    let mut huey_chase = true;
    if drive_now && let Some(mut f) = world.get_resource_mut::<Flight>() {
        huey_chase = f.chase;
        f.chase = true;
    }
    world.insert_resource(if drive_now { start } else { Active::Huey });
    world.insert_non_send(Drive {
        cars,
        tanks,
        gr,
        we,
        guns,
        world: dw,
        rnd: Mulberry32::new(1980),
        said,
        auto: args.autodrive.then(Auto::default),
        start,
        huey_chase,
        prev_held: [false; 2],
        stats: Stats { start: start_at, ..Stats::default() },
        init_ms,
        voice: start.car().unwrap_or(0),
        renewed: 0,
        steer_native: crate::steer::native(),
        wheels: Default::default(),
        traces: Default::default(),
        tillers: Default::default(),
        lever: [(None, false); 2],
        poses: Default::default(),
    });
}

/// Which way to steer (A / D) to face (wx, wz) from facing (fx, fz), and the angle off (rad); none within `dead`.
fn steer_toward(fx: f64, fz: f64, wx: f64, wz: f64, dead: f64) -> (f64, Option<&'static str>) {
    let l = fx.hypot(fz).max(1e-9);
    let (fx, fz) = (fx / l, fz / l);
    let ang = (fx * wx + fz * wz).clamp(-1.0, 1.0).acos();
    // < 0: the point is to the right (facing -z, +x is on the right)
    let side = fz * wx - fx * wz;
    (
        ang,
        if ang < dead {
            None
        } else if side < 0.0 {
            Some("KeyD")
        } else {
            Some("KeyA")
        },
    )
}

/// Backspace in a vehicle: a new one where this one started (its motor pool slot, cold, as at the start), the player
/// in its driver's seat with the view he had: the Huey's Backspace (`HueyHost::reset`) for every vehicle.
fn renew(d: &mut Drive, zone: &mut SimZone, cur: Active, cam_at: [f64; 3]) {
    if let Some(i) = cur.car() {
        let (ty, seed) = [("m151", 151u32), ("m35", 35)][i];
        let car = &mut d.cars[i];
        let view = car.play.view;
        let mut play = WheeledPlay::new(ty, &format!("{ty}-1"), car.id, seeded_rnd(seed));
        let (x, z) = slot(i);
        let mut host = Host { zone, w: &mut d.world, active: true, said: &mut d.said, seat_step: 0 };
        let mut c = PlayCtx { gr: &d.gr, we: &mut d.we, guns: &mut d.guns };
        play.spawn_at(&mut c, &mut host, x, None, z, 0.0, None, false, None, None);
        play.enter(&mut host, 0);
        if play.view != view {
            play.key(&mut host, "KeyV");
        }
        car.play = play;
        host.say(&format!("A NEW {} WHERE IT STARTED", cur.name()), 2.0);
    } else if let Some(k) = d.tanks.index(cur) {
        let t = &mut d.tanks;
        let mut h = AHost {
            zone,
            w: &d.world,
            active: true,
            said: &mut d.said,
            fx: &mut t.fx,
            log: &mut t.log,
            cam: cam_at,
            idx: k,
            sounds: &mut t.sounds,
            seat_step: 0,
        };
        if Tanks::renew(&mut t.aw, &mut t.units, &mut h, cur, slot) {
            h.say(&format!("A NEW {} WHERE IT STARTED", cur.name()), 2.0);
        }
    }
    d.renewed += 1;
}

/// The parked Huey's cabin and tail boom (main.js heliC.bounds).
fn huey_boxes(s: &ngc_air::huey::HueySim) -> Vec<GBox> {
    let f = ngc_core::three::Vector3::new(0.0, 0.0, -1.0).apply_quaternion(s.q);
    let y = m::atan2(-f.x, -f.z);
    let (c, sn, y0) = (m::cos(y), m::sin(y), s.pos.y + SKID_Y);
    vec![
        GBox {
            x: s.pos.x + 0.3 * sn,
            z: s.pos.z + 0.3 * c,
            yaw: y,
            hl: 2.7,
            hw: 1.35,
            y0,
            y1: y0 + 3.2,
            id: Some(HUEY_ID),
        },
        GBox {
            x: s.pos.x + 6.2 * sn,
            z: s.pos.z + 6.2 * c,
            yaw: y,
            hl: 3.4,
            hw: 0.45,
            y0: y0 + 1.1,
            y1: y0 + 4.0,
            id: Some(HUEY_ID),
        },
    ]
}

/// A craft's footprint (`crafts.bounds`): where the man on foot gets out beside it, and how near he must be to get
/// in (foot.rs).
fn craft_box(d: &Drive, kind: Active) -> Option<GBox> {
    match kind {
        Active::Huey => d.world.huey.first().copied(),
        k => d.cars.iter().find(|c| c.kind == k).and_then(|c| c.play.bounds(c.id)).or_else(|| {
            let u = &d.tanks.units[d.tanks.index(k)?];
            u.play.bounds(u.id)
        }),
    }
}

impl Drive {
    /// The ground host and the program's world as it answers it for the vehicles (foot.rs: the walker's world).
    pub fn ground<R>(&mut self, zone: &mut SimZone, f: impl FnOnce(&GroundHost, &mut dyn GroundWorld) -> R) -> R {
        let mut host = Host { zone, w: &mut self.world, active: false, said: &mut self.said, seat_step: 0 };
        f(&self.gr, &mut host)
    }
}

/// One frame: F1 - F5, the controls, every vehicle's step (the player's, the others idle), the camera and the HUD.
pub fn drive(
    time: Res<Time>,
    ctl: Res<crate::binds::Ctl>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    ground: Res<Ground>,
    drive: Option<NonSendMut<Drive>>,
    mut active: ResMut<Active>,
    flight: Option<ResMut<Flight>>,
    hotas: Res<Hotas>,
    mut cam: Single<(&mut Transform, &mut Projection), crate::MainCam>,
    hud: Option<Single<&mut Text, With<Hud>>>,
    effects: Option<ResMut<crate::fxdraw::Effects>>,
    mut jet: Option<NonSendMut<crate::jet::JetGame>>,
    mut tomcat: Option<NonSendMut<crate::tomcat::TomcatGame>>,
    mut foot: Option<ResMut<crate::foot::FootLink>>,
) {
    let Some(mut drive) = drive else { return };
    let Some(mut flight) = flight else { return };
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    let d = &mut *drive;
    let cam_at = {
        let t = cam.0.translation;
        [t.x as f64, t.y as f64, t.z as f64]
    };
    d.tanks.fx.clear();
    d.tanks.sounds.clear();
    d.tanks.log.t += dt;
    let mut zone = ground.0.lock().expect("ground");

    // ---- the crafts' footprints this frame
    d.world.huey = huey_boxes(&flight.sim);
    d.world.cars = d.cars.iter().filter_map(|c| c.play.bounds(c.id)).collect();
    d.world.tracks = d.tanks.boxes().collect();

    // ---- handing over: F1 the helicopter, F2 - F5 a vehicle's driver's seat, F6 the Hornet (jet.rs); from the Hornet
    // Y and the end of a loss lead back to the helicopter
    use crate::binds::Act as A;
    let want = Active::KEYS.iter().find(|(k, _)| ctl.pressed(*k)).map(|(_, a)| *a);
    let in_jet = *active == Active::Jet;
    let want = want.or_else(|| jet.as_mut().and_then(|j| j.back_to_heli(in_jet, ctl.pressed(A::GetOut))));
    let in_tomcat = *active == Active::Tomcat;
    let want = want.or_else(|| tomcat.as_mut().and_then(|t| t.back_to_heli(in_tomcat, ctl.pressed(A::GetOut))));
    // (controls) Y, the JS's door key: out on foot from the UH-1H and the vehicles (as F8); on foot, into the nearest
    // craft he can reach (the UH-1H, a vehicle: the driver's seat), or what is wrong when there is none
    let want = want.or_else(|| {
        if !ctl.pressed(A::GetOut) {
            return None;
        }
        match *active {
            Active::Jet | Active::Tomcat => None,
            Active::Foot => {
                let l = foot.as_mut()?;
                let at = l.at?;
                let near = [Active::Huey, Active::M151, Active::M35, Active::M60, Active::M113]
                    .into_iter()
                    .filter_map(|k| craft_box(d, k).map(|b| (k, b)))
                    .filter(|(k, b)| l.reach(*k, Some(*b)).is_empty())
                    .map(|(k, b)| (k, (at[0] - b.x).hypot(at[2] - b.z)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(k, _)| k);
                if near.is_none() {
                    l.said = ("NOTHING WITHIN REACH  -  WALK UP TO THE UH-1H OR A VEHICLE".into(), 2.0);
                }
                near
            }
            _ => Some(Active::Foot),
        }
    });
    if let Some(to) = want
        && to != *active
    {
        let from = *active;
        // may the player leave what he is in?
        let why = match from {
            Active::Huey if !flight.sim.landed => format!("LAND FIRST  -  THEN F2 - F7: THE {}", to.name()),
            Active::Huey => String::new(),
            Active::Jet => jet.as_mut().map_or(String::new(), |j| j.can_exit(&mut zone)),
            Active::Tomcat => tomcat.as_mut().map_or(String::new(), |t| t.can_exit(&mut zone)),
            // on foot: within reach of the craft (foot.rs)
            Active::Foot => foot.as_ref().map_or(String::new(), |l| l.reach(to, craft_box(d, to))),
            a => match a.car() {
                Some(i) => d.cars[i].play.can_exit(),
                None => d.tanks.index(a).map_or(String::new(), |k| d.tanks.units[k].play.can_exit()),
            },
        };
        // (F8 gets out of the helicopter or a vehicle; the jets hand back to the helicopter first)
        let why = if why.is_empty() && to == Active::Foot && matches!(from, Active::Jet | Active::Tomcat) {
            "F8 GETS OUT OF THE UH-1H OR A VEHICLE  -  Y: BACK TO THE UH-1H FIRST".to_string()
        } else {
            why
        };
        if !why.is_empty() {
            if let (Active::Foot, Some(l)) = (from, foot.as_mut()) {
                l.said = (why, 2.0);
            } else if from == Active::Huey {
                flight.said = (why, 2.0);
            } else if let (Active::Jet, Some(j)) = (from, jet.as_mut()) {
                j.say(why, 2.0);
            } else if let (Active::Tomcat, Some(t)) = (from, tomcat.as_mut()) {
                t.say(why, 2.0);
            } else {
                d.said = (why, 1.5);
            }
        } else {
            // into the new one first (a wreck refuses), then out of the old
            let ok = if let Some(i) = to.car() {
                let mut host = Host { zone: &mut zone, w: &mut d.world, active: true, said: &mut d.said, seat_step: 0 };
                d.cars[i].play.enter(&mut host, 0)
            } else if let Some(k) = d.tanks.index(to) {
                let t = &mut d.tanks;
                let mut h = AHost {
                    zone: &mut zone,
                    w: &d.world,
                    active: true,
                    said: &mut d.said,
                    fx: &mut t.fx,
                    log: &mut t.log,
                    cam: cam_at,
                    idx: k,
                    sounds: &mut t.sounds,
                    seat_step: 0,
                };
                let p = &mut t.units[k].play;
                let seat = p.seats.iter().position(|s| s.role == "driver").unwrap_or(0);
                p.enter(&mut h, seat)
            } else if to == Active::Jet {
                jet.as_mut().is_some_and(|j| j.take(&mut zone))
            } else if to == Active::Tomcat {
                tomcat.as_mut().is_some_and(|t| t.take(&mut zone))
            } else if to == Active::Foot {
                // out beside the craft, on its left (foot.rs places him on the floor there)
                match (foot.as_mut(), craft_box(d, from)) {
                    (Some(l), Some(b)) => {
                        let k = b.hw + 0.9;
                        l.enter = Some(([b.x - k * m::cos(b.yaw), b.y0, b.z + k * m::sin(b.yaw)], b.yaw));
                        true
                    }
                    _ => false,
                }
            } else {
                true
            };
            if ok {
                if let Some(i) = from.car() {
                    let mut host =
                        Host { zone: &mut zone, w: &mut d.world, active: false, said: &mut d.said, seat_step: 0 };
                    d.cars[i].play.exit(&mut host);
                } else if let Some(k) = d.tanks.index(from) {
                    d.tanks.units[k].play.exit();
                } else if let (Active::Jet, Some(j)) = (from, jet.as_mut()) {
                    j.leave(&mut zone, if to == Active::Huey { "heli" } else { "car" });
                } else if let (Active::Tomcat, Some(t)) = (from, tomcat.as_mut()) {
                    t.leave(&mut zone, if to == Active::Huey { "heli" } else { "car" });
                }
                if from == Active::Huey {
                    d.huey_chase = flight.chase;
                    // the parked helicopter is seen from outside
                    flight.chase = true;
                }
                if to == Active::Huey {
                    flight.chase = d.huey_chase;
                    if let Projection::Perspective(p) = &mut *cam.1 {
                        p.fov = crate::testui::fov().to_radians();
                    }
                }
                *active = to;
            }
        }
    }
    let cur = *active;
    let my_car = cur.car();
    let my_tank = d.tanks.index(cur);
    if let Some(i) = my_car {
        d.voice = i;
    }
    // ---- Backspace: a new vehicle where this one started (the Huey's Backspace, in every craft)
    if ctl.pressed(A::Renew) && (my_car.is_some() || my_tank.is_some()) {
        renew(d, &mut zone, cur, cam_at);
    }

    // ---- the controls (only for the vehicle the player is in)
    // the game's key codes (binds.rs: the actions' and the keys no action claims) and the HOTAS read this frame
    let mut held_ref: Vec<&str> = ctl.codes_held.clone();
    let edges: Vec<&str> = ctl.codes_pressed.clone();
    let seat_step_keys = ctl.pressed(A::SeatNext) as i32 - ctl.pressed(A::SeatPrev) as i32;
    let st = if !matches!(cur, Active::Huey | Active::Jet | Active::Tomcat) { Some(ctl.st.clone()) } else { None };
    let hotas_on = st.as_ref().is_some_and(|s| s.source.as_deref().is_some_and(|s| s != "NONE"));
    // the HOTAS hat looks round from every seat as the mouse does with its right button (the jets' and the Huey's
    // look hat): as mouse motion at the jets' rates, 2.2 rad/s round and 1.6 up or down
    let hat = st.as_ref().map_or([0.0; 2], |s| [s.hat_x.unwrap_or(0.0), s.hat_y.unwrap_or(0.0)]);
    let rmb = buttons.pressed(MouseButton::Right);
    let looking = rmb || hat != [0.0; 2];
    let look_d = if rmb {
        let k = crate::testui::sens() as f64;
        (motion.delta.x as f64 * k, motion.delta.y as f64 * k)
    } else {
        (hat[0] * 2.2 * dt / 0.0025, -hat[1] * 1.6 * dt / 0.0025)
    };
    let mut seat_step = 0i32;
    // the --autodrive check's keys
    let mut auto_keys: Vec<&'static str> = Vec::new();
    let mut auto_fire = false;
    if let Some(a) = &mut d.auto
        && cur != Active::Huey
    {
        let east = (1.0, 0.0);
        if let Some(i) = my_car {
            let s = &d.cars[i].play.sim;
            if !a.started {
                a.started = true;
                auto_keys.push("KeyI");
            } else if s.eng.running {
                a.t += dt;
                auto_keys.push("KeyW");
                // the M151 straight ahead (as its first check); the M35 east, out of the row
                if cur == Active::M35
                    && let (_, Some(k)) = steer_toward(s.fwdv[0], s.fwdv[2], east.0, east.1, 0.12)
                {
                    auto_keys.push(k);
                }
            }
        } else if let Some(k) = my_tank {
            let u = &d.tanks.units[k];
            let fm = u.play.v.fm();
            if !a.started {
                a.started = true;
                auto_keys.push("KeyI");
            } else if fm.eng.running {
                a.t += dt;
                let (o, f) = (fm.to_world(&[0.0, 0.0, 0.0]), fm.to_world(&[0.0, 0.0, -1.0]));
                let (ang, k) = steer_toward(f[0] - o[0], f[2] - o[2], east.0, east.1, 0.1);
                if cur == Active::M113 && a.t < 3.0 {
                    // the M113A2 has no neutral steer (it turns moving) and the M60A3 stands 3 m off its nose:
                    // it backs out of the row first
                    auto_keys.push("KeyS");
                } else {
                    // a pivot (neutral steer) while far off and slow, then full throttle with the steering
                    if !(ang > 0.35 && fm.out.fwd.abs() < 1.5) {
                        auto_keys.push("KeyW");
                    }
                    if let Some(k) = k {
                        auto_keys.push(k);
                    }
                }
                // the M60A3: after 8 s of driving the player takes the gunner's seat and fires one round where the
                // chase camera looks (the gun is laid there)
                if cur == Active::M60 && a.t > 8.0 && d.tanks.log.fired == 0 {
                    if !a.gunner {
                        a.gunner = true;
                        seat_step = 0;
                        if let Some(g) = u.play.seats.iter().position(|s| s.role == "gunner") {
                            seat_step = g as i32 - u.play.seat as i32;
                        }
                    } else if a.t > 9.5 {
                        auto_fire = true;
                    }
                }
            }
        }
    }
    let mut car_in = WheeledInput { hw_on: d.auto.is_none(), ..Default::default() };
    let mut tank_in = ArmorInput { hw_on: d.auto.is_none(), ..Default::default() };
    if cur != Active::Huey {
        held_ref.extend(auto_keys.iter().filter(|k| **k != "KeyI"));
        let fire = buttons.pressed(MouseButton::Left);
        if let Some(st) = &st
            && hotas_on
        {
            let act = st.actions.unwrap_or_default();
            let pr = st.pressed.unwrap_or_default();
            let now = [act.eject, act.wheelbrake];
            let edge = |i: usize| now[i] && !d.prev_held[i];
            car_in.hotas = Some(HotasIn {
                stick: st.stick.map(|(x, y)| [x.unwrap_or(0.0), y.unwrap_or(0.0)]),
                has_pedals: st.has_pedals,
                rudder: st.rudder.unwrap_or(0.0),
                throttle: st.throttle,
                brake_l: st.brake_l.unwrap_or(0.0),
                brake_r: st.brake_r.unwrap_or(0.0),
                pickle: pr.pickle,
                view: pr.view,
                gear: pr.gear,
                eject: edge(0),
                flaps: pr.flaps,
                wheelbrake: edge(1),
                fire: act.fire,
            });
            tank_in.hotas = Some(ArmHotas {
                source: st.source.clone().unwrap_or_default(),
                stick: st.stick.map(|(x, y)| [x.unwrap_or(0.0), y.unwrap_or(0.0)]),
                has_pedals: st.has_pedals,
                rudder: st.rudder.unwrap_or(0.0),
                throttle: st.throttle,
                brake_l: st.brake_l.unwrap_or(0.0),
                brake_r: st.brake_r.unwrap_or(0.0),
                fire: act.fire,
                pickle: act.pickle,
                missile: pr.missile,
            });
            d.prev_held = now;
        } else {
            d.prev_held = [false; 2];
        }
        car_in.keys = WheeledKeys::from_codes(&held_ref);
        car_in.fire = fire || ctl.held(A::Fire);
        tank_in.keys = held_ref.iter().map(|s| s.to_string()).collect();
        tank_in.fire = fire;
    }

    // ---- steering with weight (steer.rs): the keys and the stick go through the driver's hands to the wheels; the
    // vehicle is handed the wheel's position as a racing wheel would hand it (`NGC_STEER=js`: the JS's steering)
    let mut car_clicks: Vec<&'static str> = Vec::new();
    if d.steer_native && cur != Active::Huey {
        let kd = |c: &str| held_ref.contains(&c);
        let key = ((kd("KeyD") || kd("ArrowRight")) as i32 - (kd("KeyA") || kd("ArrowLeft")) as i32) as f64;
        // the stick's or the pedals' steering, as the game reads it (the pedals first)
        let real = st.as_ref().filter(|_| hotas_on && d.auto.is_none());
        let stick = real.and_then(|s| {
            let r = s.rudder.unwrap_or(0.0);
            let x = s.stick.and_then(|p| p.0).unwrap_or(0.0);
            if s.has_pedals && r.abs() > 0.05 {
                Some(r)
            } else if x.abs() > 0.05 {
                Some(x)
            } else {
                None
            }
        });
        if let Some(i) = my_car
            && d.cars[i].play.is_driver()
        {
            let sim = &d.cars[i].play.sim;
            let spec = [crate::steer::M151, crate::steer::M35][i];
            let u = d.wheels[i].step(&spec, dt, sim.speed, key, stick);
            // with a wheel the game reads none of the HOTAS: its lever (once moved, as the game takes it), its toe
            // brakes and the stick's aft half, and its buttons are handed on here
            let h = car_in.hotas.take();
            let (mut gas, mut brake) = (0.0, 0.0);
            if let Some(h) = &h {
                let (last, on) = &mut d.lever[i];
                if let Some(t) = h.throttle {
                    let l = *last.get_or_insert(t);
                    if (t - l).abs() > 0.03 || *on {
                        *on = true;
                        *last = Some(t);
                        gas = t;
                    }
                }
                let sy = h.stick.map_or(0.0, |s| if s[1] > 0.5 { (s[1] - 0.5) * 2.0 } else { 0.0 });
                brake = h.brake_l.max(h.brake_r).max(sy);
                if h.eject {
                    d.said = ("Y OR F8: OUT ON FOOT  |  F1: BACK TO THE UH-1H".into(), 2.0);
                }
                if h.flaps {
                    car_clicks.push("lights");
                }
                if h.wheelbrake {
                    car_clicks.push("park");
                }
            }
            let b = h.unwrap_or_default();
            car_in.wheel = Some(ngc_ground::wheeled::wheelinput::WheelRead {
                id: "steer.rs".into(),
                steer: u,
                gas,
                brake,
                clutch: 0.0,
                up: false,
                down: false,
                horn: b.fire,
                engine: b.pickle,
                view: b.view,
                handbrake: false,
                seat_next: b.gear,
                seat_prev: false,
            });
        }
        if let Some(k) = my_tank
            && d.tanks.units[k].play.seats[d.tanks.units[k].play.seat].role == "driver"
        {
            let kmh = d.tanks.units[k].play.v.fm().out.fwd * 3.6;
            let spec = if cur == Active::M60 { crate::steer::M60 } else { crate::steer::M113 };
            let u = d.tillers[k].step(&spec, dt, kmh, key, stick);
            // the steer goes in as the stick's (an analog input: the game slews it, without its own narrowing)
            tank_in.keys.retain(|c| !["KeyA", "KeyD", "ArrowLeft", "ArrowRight"].contains(&c.as_str()));
            let mut h = tank_in.hotas.take().filter(|_| tank_in.hw_on).unwrap_or_default();
            if h.source.is_empty() || h.source == "NONE" {
                h.source = "KEYS".into();
            }
            h.stick = Some([u, h.stick.map_or(0.0, |s| s[1])]);
            (h.has_pedals, h.rudder) = (false, 0.0);
            tank_in.hotas = Some(h);
            tank_in.hw_on = true;
        }
    }

    // ---- the wheeled vehicles' step: the player's frame, or a parked vehicle's idle
    let t = Instant::now();
    for (i, car) in d.cars.iter_mut().enumerate() {
        let mine = my_car == Some(i);
        let mut host = Host { zone: &mut zone, w: &mut d.world, active: mine, said: &mut d.said, seat_step: 0 };
        if mine {
            // the seats here (main.js crafts.cycleSeat), the game's key codes to the craft
            host.seat_step += seat_step_keys;
            for k in &edges {
                car.play.key(&mut host, k);
            }
            if ctl.pressed(A::ParkBrake) {
                car.play.click(&mut host, "park");
            }
            for k in auto_keys.iter().filter(|k| **k == "KeyI") {
                car.play.key(&mut host, k);
            }
            for id in &car_clicks {
                car.play.click(&mut host, id);
            }
            if looking {
                car.play.look(look_d.0, look_d.1);
            }
        }
        let rnd = &mut d.rnd;
        let mut r = || rnd.next_f64();
        let mut c = PlayCtx { gr: &d.gr, we: &mut d.we, guns: &mut d.guns };
        if mine {
            car.play.update(&mut c, &mut host, dt, &car_in, &mut r);
        } else {
            car.play.idle(&mut c, &mut host, dt);
        }
        // (no war: nothing moves the ships between the two)
        car.play.after_war(&mut c, &mut host);
        car.play.render_tick(&mut host, dt);
        if mine && d.steer_native {
            let s = &car.play.sim;
            d.traces[i].note(dt, s.kmh, &d.wheels[i], s.roll.to_degrees(), s.lat_g, s.upside_down);
        }
        // the pose at the last two of the simulation's 60 Hz steps, and how far the frame is into the next
        d.poses[i].note(&car.play.sim, car.play.acc);
        if mine && host.seat_step != 0 {
            let n = car.play.seats.len() as i32;
            let s = (car.play.seat as i32 + host.seat_step).rem_euclid(n) as usize;
            car.play.set_seat(s);
            let l = car.play.seats[s].label.clone();
            host.say(&l, 1.0);
        }
    }

    // ---- the tanks' step (tanks.rs's host)
    {
        let t = &mut d.tanks;
        for k in 0..t.units.len() {
            let mine = my_tank == Some(k);
            let u = &mut t.units[k];
            let mut h = AHost {
                zone: &mut zone,
                w: &d.world,
                active: mine,
                said: &mut d.said,
                fx: &mut t.fx,
                log: &mut t.log,
                cam: cam_at,
                idx: k,
                sounds: &mut t.sounds,
                seat_step,
            };
            if mine {
                h.seat_step += seat_step_keys;
                for e in &edges {
                    u.play.key(&mut h, e);
                }
                for k in auto_keys.iter().filter(|k| **k == "KeyI") {
                    u.play.key(&mut h, k);
                }
                if auto_fire {
                    u.play.key(&mut h, "KeyF");
                }
                if h.seat_step != 0 {
                    let n = u.play.seats.len() as i32;
                    let s = (u.play.seat as i32 + h.seat_step).rem_euclid(n) as usize;
                    u.play.set_seat(s);
                    let l = u.play.seats[s].label.clone();
                    h.say(&l, 1.0);
                }
                if looking {
                    u.play.look(look_d.0, look_d.1);
                }
            }
            let rnd = &mut d.rnd;
            let mut r = || rnd.next_f64();
            let mut c = ArmCtx { aw: &mut t.aw };
            if mine {
                u.play.update(&mut c, &mut h, dt, &tank_in, &mut r);
            } else {
                u.play.idle(&mut c, &mut h, dt, &mut r);
            }
            u.play.after_war(&mut c, &mut h);
            u.overlay = u.play.render_tick(&mut c, &mut h, mine);
            u.inside = mine
                && u.play.view == "eye"
                && (u.play.inside_cam
                    || matches!(u.overlay, Some(ngc_ground::play::armorplay::SightOverlay::Sight { .. })));
            // the main gun's rounds, for the report; the one-shots to sound.rs
            for s in u.play.sounds.drain(..) {
                if s == ArmSound::MainGun
                    && let ngc_ground::play::armorplay::Veh::M60(v) = &u.play.v
                {
                    t.log.fired += 1;
                    if t.log.first.is_none() {
                        t.log.first = Some((t.log.t, v.muzzle(), v.gun_dir()));
                    }
                }
                t.sounds.push((k, s));
            }
        }
    }
    d.stats.sim_s += t.elapsed().as_secs_f64();
    d.stats.frames += 1;
    if cur != Active::Huey && cur != Active::Foot {
        d.stats.driven_t += dt;
        let kmh = match (my_car, my_tank) {
            (Some(i), _) => d.cars[i].play.sim.kmh,
            (_, Some(k)) => d.tanks.units[k].play.v.fm().out.fwd * 3.6,
            _ => 0.0,
        };
        d.stats.top_kmh = d.stats.top_kmh.max(kmh.abs());
        d.stats.cam_fast = my_car.is_some() && kmh.abs() > 10.0;
    }

    // ---- the camera and the HUD
    let lines: Option<(String, String, String, String)> = if let Some(i) = my_car {
        let mut host = Host { zone: &mut zone, w: &mut d.world, active: true, said: &mut d.said, seat_step: 0 };
        let p = &mut d.cars[i].play;
        let rnd = &mut d.rnd;
        let cp = p.camera(&d.gr, &mut host, dt, looking, &mut || rnd.next_f64());
        let (tf, proj) = &mut *cam;
        tf.translation = Vec3::new(cp.pos.x as f32, cp.pos.y as f32, cp.pos.z as f32);
        if let Some(q) = cp.quat {
            tf.rotation = Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32);
        } else if let Some(at) = cp.look_at {
            tf.look_at(Vec3::new(at.x as f32, at.y as f32, at.z as f32), Vec3::Y);
        }
        // the camera carried with the vehicle from its last step's pose to the drawn (interpolated) one
        let pose = &d.poses[i];
        if pose.on {
            let (cur, drawn) = (pose.cur, pose.drawn());
            let dq = drawn.1 * cur.1.inverse();
            tf.translation = drawn.0 + dq * (tf.translation - cur.0);
            tf.rotation = (dq * tf.rotation).normalize();
        }
        d.stats.travel(tf.translation, dt);
        if let Projection::Perspective(pp) = &mut **proj {
            pp.fov = (p.fov(fov()) as f32).to_radians();
        }
        let h = p.hud(&host);
        Some((h.line, h.weap, h.fuel_label, h.hint))
    } else if let Some(k) = my_tank {
        let t = &mut d.tanks;
        let u = &mut t.units[k];
        let mut h = AHost {
            zone: &mut zone,
            w: &d.world,
            active: true,
            said: &mut d.said,
            fx: &mut t.fx,
            log: &mut t.log,
            cam: cam_at,
            idx: k,
            sounds: &mut t.sounds,
            seat_step: 0,
        };
        let rnd = &mut d.rnd;
        let cp = u.play.camera(&mut ArmCtx { aw: &mut t.aw }, &mut h, dt, looking, &mut || rnd.next_f64());
        let (tf, proj) = &mut *cam;
        tf.translation = Vec3::new(cp.pos.x as f32, cp.pos.y as f32, cp.pos.z as f32);
        tf.rotation = Quat::from_xyzw(cp.quat.x as f32, cp.quat.y as f32, cp.quat.z as f32, cp.quat.w as f32);
        if let Projection::Perspective(pp) = &mut **proj {
            pp.fov = (u.play.fov(true, fov()) as f32).to_radians();
        }
        let hd = u.play.hud(&h, true);
        Some((hd.line, hd.weap, format!("{} {:.0}%", hd.fuel_label, hd.fuel), hd.hint))
    } else {
        None
    };
    if let (Some((line, weap, fuel, hint)), Some(mut text)) = (lines, hud) {
        // (the HUD's font has no middle dot or degree sign: they are drawn as boxes)
        let all = format!(
            "{line}\n{weap}{}{fuel}\n{hint}\n{}\n{}\n{}",
            if weap.is_empty() { "" } else { "   " },
            if ctl.help().is_empty() {
                String::new()
            } else {
                format!("{}  (new craft: a new {})", ctl.help(), cur.name())
            },
            if hotas.monitor.is_empty() {
                "no stick, throttle or pedals found: keyboard"
            } else {
                hotas.monitor.as_str()
            },
            if d.said.1 > 0.0 { d.said.0.as_str() } else { "" },
        );
        text.0 = all.replace('·', "|").replace("°C", " C").replace('°', " deg").replace('³', "3");
    }
    d.said.1 -= dt;
    drop(zone);
    // the tanks' effects (the main gun's flash, tracers, impacts) into the effects' simulation
    if let Some(mut e) = effects
        && !d.tanks.fx.is_empty()
    {
        let e = &mut *e;
        crate::tanks::apply_fx(&d.tanks.fx, &mut e.fx, &mut d.rnd, &ground);
    }
}

/// The wheeled models follow the simulation (wheeledcraft.js `V.render` for a near vehicle): the pose on the root
/// entity, the wheels, arms and springs from `lookFrom(sim)`, the gun on the gunner's aim, the driver's place (wheel,
/// pedals, levers, the hands with a driver at the wheel, the instrument panel redrawn 12 times a second from the
/// seat), the canvas top's bows hidden from inside.
pub fn animate(
    time: Res<Time>,
    drive: Option<NonSend<Drive>>,
    active: Option<Res<Active>>,
    visuals: Option<ResMut<CarVisuals>>,
    draw: Res<Draw2d>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut MeshMaterial3d<ModelMaterial>, &mut Visibility), With<Mesh3d>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(drive), Some(mut visuals)) = (drive, visuals) else { return };
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    for (k, v) in visuals.0.iter_mut().enumerate() {
        let Some(car) = drive.cars.get(k) else { continue };
        let play = &car.play;
        let mine = active.as_ref().is_some_and(|a| **a == car.kind);
        let inside = mine && play.view == "first";
        let s = &play.sim;
        if let Ok((mut tf, _)) = objects.get_mut(v.spawned.root) {
            // (between the last two steps for the vehicle the player is in: drive.rs `Pose`)
            match drive.poses.get(k).filter(|p| mine && p.on) {
                Some(p) => (tf.translation, tf.rotation) = p.drawn(),
                None => {
                    tf.translation = Vec3::new(s.pos[0] as f32, s.pos[1] as f32, s.pos[2] as f32);
                    tf.rotation = Quat::from_xyzw(s.q[0] as f32, s.q[1] as f32, s.q[2] as f32, s.q[3] as f32);
                }
            }
        }
        // wheeledcraft.js render: a sleeping vehicle keeps its last look
        if play.asleep && v.posed_asleep {
            continue;
        }
        v.posed_asleep = play.asleep;
        // modelkit.js lookFrom(sim, ctl): the fields the models' animate reads
        let ctl = s.last_ctl.clone().unwrap_or_default();
        let look = Look {
            wheels: s
                .wheels
                .iter()
                .enumerate()
                .map(|(i, w)| WheelLook {
                    dy: s.prep.wk[i].s0 - w.s,
                    steer: w.steer + w.toe,
                    spin: w.spin,
                    camber: w.camber,
                    flat: w.ts.flat,
                })
                .collect(),
            steer: ctl.steer,
            throttle: ctl.throttle,
            brake: ctl.brake,
            clutch: ctl.clutch.unwrap_or(0.0),
            handbrake: ctl.handbrake,
            gear: s.gear,
            range: match s.range {
                Range::H => 'H',
                Range::L => 'L',
                Range::N => 'N',
            },
            fwd: s.fwd,
            horn: s.horn,
            kmh: s.kmh,
            odo: s.odometer,
            fuel: s.fuel_l / s.spec.fuel_capacity,
            temp: s.eng.temp,
            oil: s.eng.oil_p,
            rpm: s.eng.rpm,
            air: s.air_psi,
            battery: s.battery,
            running: s.eng.running,
            generator: s.gen_on,
            lights: s.lights,
            starter: ctl.starter,
            ignition: ctl.ignition,
            fire: s.dmg.as_ref().map_or(0.0, |d| d.state.fire),
        };
        // the guns follow the gunner's aim: part.rotation.set(aim.pitch, aim.yaw, 0, 'YXZ'); the M35's M2 swings on
        // its ring (`gunPivot`)
        let aim = play.aim;
        match &mut v.body {
            Body::M151(b) => {
                b.animate(&look);
                let gun = b.gun;
                b.model.graph[gun].set_rotation(Euler::new(aim[1], aim[0], 0.0, Order::YXZ));
            }
            Body::M35(b) => {
                b.animate(&look);
                let gun = b.m2;
                b.model.graph[gun].position = play.gun_pivot();
                b.model.graph[gun].set_rotation(Euler::new(aim[1], aim[0], 0.0, Order::YXZ));
            }
        }
        // the driver's place: hands on the wheel only with you in the driver's seat, looking from it
        let drv = inside && play.is_driver();
        if v.driver_shown != drv {
            v.driver_shown = drv;
            v.interior.set_driver(v.body.model_mut(), drv, None);
        }
        if v.interior.update_live(v.body.model_mut(), &look, dt, inside) {
            let face = v.interior.draw_panel(&draw.measure, &v.panel_bg, &v.interior.panel_look);
            draw.redraw(crate::canvas::owner::CAR + k as u32, &v.interior.canvas.key, face, true, false);
        }
        // the face a worker has finished (asked above, in this frame or an earlier one)
        for (name, image) in draw.redrawn(crate::canvas::owner::CAR + k as u32) {
            v.spawned.show_image(&draw, &mut images, &mut materials, v.body.model(), &name, image);
        }
        for o in v.body.shell() {
            v.body.model_mut().graph[o].visible = !inside;
        }
        sync(v.body.model(), &mut v.spawned, &mut objects, &mut parts, &mut materials);
    }
}

/// One line for the `--shot` report: the drive (the `--autodrive` check's result) of the vehicle `--drive` chose.
pub fn summary(d: &Drive) -> String {
    let (name, kmh, gear, pos, running, rpm, on_ground, extra) = if let Some(i) = d.start.car() {
        let s = &d.cars[i].play.sim;
        (
            d.start.name(),
            s.kmh,
            s.gear.to_string(),
            s.pos,
            s.eng.running,
            s.eng.rpm,
            s.on_ground.to_string(),
            String::new(),
        )
    } else if let Some(k) = d.tanks.index(d.start) {
        let u = &d.tanks.units[k];
        let fm = u.play.v.fm();
        let o = fm.origin();
        let on = (fm.load[0] + fm.load[1] > 0.0).to_string();
        (
            d.start.name(),
            fm.out.fwd * 3.6,
            fm.range.to_string(),
            o,
            fm.eng.running,
            fm.eng.w * 9.549,
            on,
            format!("; {}", crate::tanks::summary(u, &d.tanks.log)),
        )
    } else {
        return String::new();
    };
    let moved = m::hypot2(pos[0] - d.stats.start[0], pos[2] - d.stats.start[2]);
    format!(
        "drive: {name} {} for {:.1} s{}: top speed {:.1} km/h, now {:.1} km/h in gear {gear}, {moved:.1} m from where it \
         stood (x {:.1} y {:.2} z {:.1}), engine {}, on the ground {on_ground}, {rpm:.0} rpm; simulation {:.3} ms a \
         frame over {} frames (every vehicle); start-up {:.0} ms{extra}\n",
        if d.auto.is_some() { "driven by --autodrive" } else { "driven" },
        d.stats.driven_t,
        d.auto.as_ref().map_or(String::new(), |a| format!(" ({:.1} s with the engine running)", a.t)),
        d.stats.top_kmh,
        kmh,
        pos[0],
        pos[1],
        pos[2],
        if running { "running" } else { "off" },
        d.stats.sim_s * 1e3 / d.stats.frames.max(1) as f64,
        d.stats.frames,
        d.init_ms,
    ) + &format!(
        "drive controls: new vehicles (Backspace) {}; steering {}; the tanks' {} yoke {:+.2}, {} laterals {:+.2}\n\
         drive camera above 10 km/h: {} frames, {} without travel ({:.0} %), speed {:.1} m/s mean, {:.1} m/s deviation \
         from frame to frame; drawn {}\n{}{}",
        d.renewed,
        if d.steer_native { "with weight (steer.rs)" } else { "as the JS (NGC_STEER=js)" },
        crate::steer::M60.name,
        d.tillers[0].u,
        crate::steer::M113.name,
        d.tillers[1].u,
        d.stats.cam_frames,
        d.stats.cam_still,
        d.stats.cam_still as f64 * 100.0 / d.stats.cam_frames.max(1) as f64,
        d.stats.cam_v.0 / d.stats.cam_frames.max(1) as f64,
        {
            let n = d.stats.cam_frames.max(1) as f64;
            let m = d.stats.cam_v.0 / n;
            (d.stats.cam_v.1 / n - m * m).max(0.0).sqrt()
        },
        if d.poses[0].on || d.poses[1].on {
            "between the last two 60 Hz steps"
        } else {
            "at the last step (NGC_LERP=off)"
        },
        if d.traces[0].any() { d.traces[0].lines(crate::steer::M151.name) } else { String::new() },
        if d.traces[1].any() { d.traces[1].lines(crate::steer::M35.name) } else { String::new() },
    )
}

/// What the sound needs of the player's wheeled vehicle this frame (sound.rs feeds wheeledaudio.rs from it).
pub fn sim_for_sound(d: &Drive) -> (&ngc_ground::wheeled::vehiclefm::VehicleSim, bool) {
    let c = &d.cars[d.voice.min(d.cars.len() - 1)];
    (&c.play.sim, c.play.view == "first")
}

/// main.js `hurtPlayer` for the vehicle he is in (`crafts.active.hurt(amount, why, at, dir, kind)`): the war's hits on
/// him (war.rs, `--war`): a wheeled vehicle's `V.hurt`, a tracked one's `D.hurt`.
#[allow(clippy::too_many_arguments)]
pub fn hurt_active(
    d: &mut Drive,
    zone: &mut SimZone,
    active: Active,
    cam: [f64; 3],
    amount: f64,
    why: &str,
    at: Option<[f64; 3]>,
    dir: Option<[f64; 3]>,
    kind: &str,
) {
    if let Some(i) = d.cars.iter().position(|c| c.kind == active) {
        let mut host = Host { zone, w: &mut d.world, active: true, said: &mut d.said, seat_step: 0 };
        let rnd = &mut d.rnd;
        d.cars[i].play.hurt(&mut host, amount, why, at, dir, kind, &mut || rnd.next_f64());
    } else if let Some(k) = d.tanks.units.iter().position(|t| t.kind == active) {
        let t = &mut d.tanks;
        let mut h = AHost {
            zone,
            w: &d.world,
            active: true,
            said: &mut d.said,
            fx: &mut t.fx,
            log: &mut t.log,
            cam,
            idx: k,
            sounds: &mut t.sounds,
            seat_step: 0,
        };
        let rnd = &mut d.rnd;
        t.units[k].play.hurt(&mut h, amount, why, at, dir, &mut || rnd.next_f64());
    }
}
