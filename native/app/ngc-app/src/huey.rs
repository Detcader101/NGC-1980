//! The UH-1H in the program, flown as the game flies it: `ngc_air::hueygame::HueyGame` (main.js's `updateHeli` and
//! what it calls: the input layer, the engine and its systems, the flight model, the fuel, servicing on a friendly
//! pad, damage and loss, the weapons, the M130), on the program's world (hueyworld.rs), with the ported ground
//! (`SimZone::exact`, main.js's `terrainH`). This file is the engine's side: the keys and the stick into the game,
//! the game's views out (the exterior model's animation from `heliLook`, the cockpit from `heliPanel`, the HUD from
//! `hueyLine` / `hueyHint`, the sound's inputs, the camera).
//!
//! - The helicopter is the game's model (`buildHueyHiFi` at parity, ngc-models-air) with its own animation. What it
//!   lacks on screen is the renderer's: its baked skin textures, surface detail, glass and decal shaders, the LOD
//!   dissolve (bands switch without the dither), the crew figures.
//! - The stick, throttle and pedals come from hotas.rs (Windows.Gaming.Input, hotas.js's default bindings); the
//!   buttons are the game's (trigger the door gun, 3 rockets, 5 bombs, 6 STAB ASSIST, 7 FORCE TRIM, 8 LANDING LIGHT,
//!   9 VIEW, 11 the starter, 2 the winch).
//!
//! Keys (heli.js / main.js): W / S cyclic forward / aft, A / D cyclic left / right, Q / E pedals, Shift or Space
//! collective up, Ctrl or Z collective down, H stability assist, I engine (cut / the one-key start), PgUp / PgDn the
//! throttle grip, Home the starter, O the fire extinguisher, U hydraulic boost, N landing light, L logistics, backtick
//! the reflex sight, F / X the door gun, G rockets, B bombs, Insert / Semicolon flares, Delete / Quote chaff, R the
//! winch. This program's own: V chase / cockpit view, Backspace a new Huey on the pad.

use crate::canvas::Draw2d;
use crate::hotas::Hotas;
use crate::hueyworld::{HueyHost, Key};
use crate::model::{ModelMaterial, Spawned, spawn_model, sync};
use bevy::prelude::*;
use ngc_air::heli::Keys;
use ngc_air::huey::HueySim;
use ngc_air::hueygame::{HeliLook, HeliPanel, HueyInput, HueySound, Sfx, pick_switch, switch_cockpit};
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3 as V3;
use ngc_fx::{ExplodeOpts, Host};
use ngc_models_air::hueycockpit::{Controls, Dispenser, HueyCockpit, PanelState, Switches, build_huey_cockpit};
use ngc_models_air::hueyhifi::HueyLook;
use ngc_models_air::hueymodel::{HueyMesh, build_huey_mesh};
use ngc_models_air::raycast::{Ray, intersect_objects};
use ngc_war::SimZone;
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Instant;

/// The zone: main.js's ground (`SimZone::exact`: islandH with the pads, the cave aprons and the landing hards) and
/// the lived-in world it stands on. The world generates lazily, so it sits behind a lock.
#[derive(Resource)]
pub struct Ground(pub Mutex<SimZone>);

/// What the rest of the program reads of the helicopter, refreshed by [`fly`] after each frame of the game (the game
/// itself, [`HueyHost`], holds the damage model's dice in an `Rc` and so lives on the main thread).
#[derive(Resource)]
pub struct Flight {
    /// The game's flight model after the last frame (a copy). When the game did not ask for the rotor wash (the
    /// Huey lost), its thrust reads 0, so that fxdraw.rs, which makes the wash from it, makes none.
    pub sim: HueySim,
    /// The last thing the game said (`say(text, seconds)`) and how long it still shows.
    pub said: (String, f64),
    pub chase: bool,
    /// The chase camera: distance behind (m), angle round the helicopter from dead astern (rad), height above (m).
    pub chase_at: [f32; 3],
    /// The pilot's head in the seat view: turned down (rad, + = down) and to the right (rad), on top of the seat's
    /// own line of sight (`--head`: a picture of the collective, the pedals, the pilot's own arms).
    pub head: [f32; 2],
    /// The head as the hat and the mouse turn it in the seat view: yaw (rad, + = left) and pitch (rad, + = up), on
    /// top of `head`; it re-centres when they let go (as the jets' seat view: tomcat.rs, jet.rs).
    pub head_look: [f32; 2],
    /// The chase camera swung round her by the hat or the mouse: angle (rad, + = round to her left) and elevation
    /// (rad); it swings back astern when they let go.
    pub swing: [f32; 2],
    /// This frame's HOTAS hat (x right, y up), for `follow`.
    pub hat: [f64; 2],
    /// The hat looks (the program's default); false: it aims the weapons as the JS game's hat does (`ctl.hat_x`).
    pub look_hat: bool,
    /// the force trim on the stick and the pedals (trim.rs)
    pub trim: crate::trim::Trimmer,
    /// A scripted lift-off for the automatic check (`--autofly`): the collective is raised without a pilot once she
    /// is at flight rpm on the pad.
    pub auto: bool,
    /// `--autostart` (with `--cold`): the one-key start (I) half a second in, then the lift-off of `--autofly`.
    pub autostart: bool,
    pub clock: f64,
    /// main.js `heliLook()`, `heliPanel()` with the M130's counters and the sight's state, `hueyLine`, the hint
    pub look: Option<HeliLook>,
    pub panel: Option<HeliPanel>,
    pub cm: Dispenser,
    /// the reflex sight: deployed, lamp, brilliance
    pub sight: (bool, bool, f64),
    pub line: String,
    pub hint: String,
    pub alive: bool,
    /// the collective lever (0..1) and the input layer's assist, for the HUD
    pub coll: f64,
    pub sas: bool,
    /// this frame's sounds for sound.rs: the cues, and the Huey's own voice when the game fed it
    pub sounds: Vec<Sfx>,
    pub huey_sound: Option<HueySound>,
    /// switches the game pressed (`cockpit.press`), for the cockpit's animation
    pub presses: Vec<String>,
    pub last_event: Option<&'static str>,
    /// for the report: when I was pressed, when she was ready to lift (at flight rpm, nothing left to do), when the
    /// automatic lift-off began; N1, NR and fuel at the end; what the game did that is not shown
    pub started_at: Option<f64>,
    pub ready_at: Option<f64>,
    /// the automatic lift-off's own collective (0 to 1)
    pub auto_coll: f64,
    pub fuel: f64,
    pub res: f64,
    pub tally: crate::hueyworld::Tally,
    /// the cockpit switch under the cursor (main.js `switchHover`), its label with its state, and a click on it
    pub hover: Option<String>,
    pub hover_label: Option<String>,
    pub click: Option<String>,
}

#[derive(Component)]
pub struct HueyBody;

#[derive(Component)]
pub struct HueyCockpitRoot;

#[derive(Component)]
pub struct Hud;

/// Where the Huey starts before the game has placed her: on HOME ISLAND's pad (hueyworld.rs's spawn spot).
pub fn new_flight(zone: &mut SimZone, auto: bool) -> Flight {
    let mut sim = HueySim::new(9.81);
    let pad = zone.pads[0];
    let y = m::max(zone.exact(pad.x, pad.z), 0.0);
    sim.reset(V3::new(pad.x, y - ngc_air::helisys::heli_k::SKID_Y, pad.z), crate::hueyworld::SPAWN_YAW, true, 0.0);
    Flight {
        sim,
        said: (String::new(), 0.0),
        chase: true,
        chase_at: [19.0, 0.0, 5.5],
        head: [0.0; 2],
        head_look: [0.0; 2],
        swing: [0.0; 2],
        hat: [0.0; 2],
        look_hat: true,
        trim: crate::trim::Trimmer::default(),
        auto,
        autostart: false,
        clock: 0.0,
        look: None,
        panel: None,
        cm: Dispenser::default(),
        sight: (false, false, 1.0),
        line: String::new(),
        hint: String::new(),
        alive: true,
        coll: 0.0,
        sas: true,
        sounds: Vec::new(),
        huey_sound: None,
        presses: Vec::new(),
        last_event: None,
        started_at: None,
        ready_at: None,
        auto_coll: 0.0,
        fuel: 100.0,
        res: 0.0,
        tally: Default::default(),
        hover: None,
        hover_label: None,
        click: None,
    }
}

/// Startup, after `setup`: the game's helicopter on the home pad (hot at flight idle, or cold and dark with `--cold`).
pub fn init(world: &mut World) {
    let (cold, autostart) = {
        let a = world.resource::<crate::Args>();
        (a.cold, a.autostart)
    };
    // the ALBATROSS as a deck she can land on (the ship stands still: jetworld.rs)
    let deck = world.get_resource::<crate::carrier::Carrier>().map(|c| crate::jetworld::Deck::new(c.at, c.ship()));
    let on_deck = world.resource::<crate::Args>().deck;
    let host = {
        let ground = world.resource::<Ground>();
        let mut zone = ground.0.lock().expect("ground");
        let mut host = HueyHost::new(&mut zone, cold, 1980);
        host.st.deck = deck;
        if world.resource::<crate::Args>().arcade_fuel {
            host.st.fuel_accel = ngc_air::helisys::heli_k::FUEL_ACCEL;
        }
        if on_deck && !host.put_on_deck(&mut zone) {
            warn!("huey: --deck, and no carrier to stand on");
        }
        host
    };
    let mut flight = world.resource_mut::<Flight>();
    flight.autostart = autostart;
    mirror(&host, &mut flight);
    world.insert_non_send(host);
}

/// The game's state as the rest of the program reads it.
fn mirror(host: &HueyHost, fl: &mut Flight) {
    let g = &host.game;
    fl.sim.clone_from(&g.h);
    fl.look = Some(g.heli_look());
    fl.panel = Some(g.heli_panel(fl.hover.as_deref()));
    fl.cm = Dispenser { flare: g.cm.flare as u32, chaff: g.cm.chaff as u32, queued: g.cm.queue.len() as u32 };
    fl.sight = g.sight.as_ref().map_or((false, false, 1.0), |s| (s.deployed, s.lamp, s.bril));
    // main.js's HUD: ias = the ground speed in knots, hdg in degrees, agl (no cave's hole here), Z.ctl's sas / source
    let (sas, source) = g.z.ctl.as_ref().map_or((false, String::new()), |(c, _)| (c.sas, c.source.clone()));
    let ias = m::hypot2(host.z.vel.x, host.z.vel.z) * 1.944;
    let hdg = (g.h.heading() * 180.0 / std::f64::consts::PI + 360.0) % 360.0;
    fl.line = g.huey_line(ias, hdg, m::max(0.0, g.h.agl), sas, &source);
    let hint = g.huey_hint();
    fl.hint = if hint.is_empty() { host.pad_hint() } else { hint };
    fl.alive = g.z.alive;
    fl.coll = g.hi.coll_kb;
    fl.sas = g.hi.sas;
    fl.fuel = g.g.fuel;
    fl.res = host.st.res;
    fl.tally = host.st.tally;
}

/// The helicopter as the game builds it: `buildHueyMesh()` (the hi-fi model) from ngc-models-air, and the entities
/// it is drawn as.
#[derive(Resource)]
pub struct HueyVisual {
    mesh: HueyMesh,
    spawned: Spawned,
    /// `buildHueyCockpit()`: shown from the pilot's seat, when the outer shell is hidden (main.js).
    cockpit: HueyCockpit,
    cockpit_spawned: Spawned,
    /// time since the cockpit's last update: the JS updates it once a displayed frame (60 a second), and its
    /// gauges are redrawn a quarter per update; at 240 frames a second that would be four times the drawing
    cockpit_dt: f64,
    /// canvas faces redrawn since start, and the time spent rasterising them (s): for the report
    pub redrawn: (usize, f64),
    /// whether the body's materials are marked as seen from inside (look.rs INTERIOR)
    marked_inside: bool,
}

// ---- (approunds) the reflex sight for reticle.rs (real rounds)
impl HueyVisual {
    /// The cockpit's model and its reflex sight: reticle.rs harmonises the sight to the weapon's line.
    pub fn sight_mut(&mut self) -> (&mut ngc_geo::Model, &mut ngc_models_air::hueysight::HueySight) {
        (&mut self.cockpit.model, &mut self.cockpit.sight)
    }
    /// The combining glass's object entity (its mesh part is a child).
    pub fn glass_entity(&self) -> Option<Entity> {
        self.cockpit_spawned.by_obj.get(&self.cockpit.sight.glass).copied()
    }
}
// ---- (end approunds)

fn model_mut(mesh: &mut HueyMesh) -> &mut ngc_geo::Model {
    match mesh {
        HueyMesh::HiFi(h) => &mut h.model,
        HueyMesh::Classic(h) => &mut h.model,
    }
}

/// Builds the UH-1H model and spawns it. The model's root object carries the helicopter's pose (as the JS sets
/// `group.position` / `quaternion`), so the root entity stays at the origin.
pub fn spawn_body(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ModelMaterial>,
    images: &mut Assets<Image>,
    draw: &Draw2d,
) {
    let t = Instant::now();
    let mut mesh = build_huey_mesh(false);
    // (the native refit: a man stands in her door and sits under her ceiling at their real sizes)
    if crate::model::native_models()
        && let ngc_models_air::hueymodel::HueyMesh::HiFi(h) = &mut mesh
    {
        ngc_models_air::hueyrefit::refit_huey(h);
    }
    let build_ms = t.elapsed().as_secs_f64() * 1e3;
    // ---- her crew (ngc-infantry's figures, Sol's): the model has a place for each; a crew figure is put into
    // every place before the model's meshes are imported (hueyhifi.js asks humanfig for a helicopter pilot, seated,
    // hands on the controls, for the two pilots, the door gunner (seed 4) and the crew chief (seed 2) alike). The
    // figure's material carries the people's shader patch (`lp-person-v2`): the importer gives it the people's
    // surface (people.rs).
    let t = Instant::now();
    let mut pilots = 0;
    if let ngc_models_air::hueymodel::HueyMesh::HiFi(h) = &mut mesh {
        let mut figures = ngc_infantry::humanfig::HumanFigures::new();
        let places: Vec<_> = h.parts.crew.iter().map(|s| (s.obj, s.seed)).collect();
        for (obj, seed) in places {
            ngc_infantry::crewfig::attach_helo_pilot(&mut h.model, obj, seed, &mut figures);
            pilots += 1;
        }
    }
    info!(
        "huey crew: {pilots} figures (pilots, door gunner, crew chief) built in {:.0} ms",
        t.elapsed().as_secs_f64() * 1e3
    );
    let spawned = spawn_model(commands, meshes, materials, images, mesh.model(), (HueyBody, Transform::default()));
    info!(
        "huey model: built in {build_ms:.0} ms, {} objects, {} mesh parts, {} vertices, {} triangles (all LOD bands)",
        spawned.by_obj.len(),
        spawned.meshes,
        spawned.vertices,
        spawned.triangles
    );
    let t = Instant::now();
    let mut cockpit = build_huey_cockpit();
    let cockpit_ms = t.elapsed().as_secs_f64() * 1e3;
    // the pilot's own arms as he sees them from the seat: the flight suit's sleeves and the gloved hands on the
    // cyclic and the collective (ngc-infantry's figure parts, into the places the cockpit model keeps for them)
    let (mut sleeves, mut gloves) = (0, 0);
    for part in cockpit.figure_parts.clone() {
        match part.kind {
            "sleeve" => {
                if let Some(material) = &part.material {
                    ngc_infantry::crewfig::attach_huey_sleeve(&mut cockpit.model, part.obj, material);
                    sleeves += 1;
                }
            }
            "glove" => {
                ngc_infantry::crewfig::attach_huey_glove(
                    &mut cockpit.model,
                    part.obj,
                    part.side,
                    part.grip_r,
                    part.trigger,
                );
                gloves += 1;
            }
            _ => {}
        }
    }
    info!("huey cockpit: {sleeves} sleeves and {gloves} gloves attached");
    // its instrument and panel faces: each drawn as hueycockpit.js draws it, then rasterised. The gauges, the
    // compass and the caution panel are blank until their first redraw, as in the JS.
    // (four updates first: the JS draws a quarter of the gauges per update, so that every gauge has its face
    // from the first frame instead of showing blank for a few)
    for i in 0..4 {
        cockpit.update(1.0 / 60.0, &PanelState::default(), i as f64 * 16.7);
    }
    let t = Instant::now();
    let mut faces = 0;
    for cv in cockpit.canvases.clone() {
        if let Some(tape) = cockpit.draw_canvas(&cv.name, &draw.measure) {
            cockpit.model.textures.push(draw.texture(&cv.name, &tape, cv.srgb, cv.name.ends_with(".drum")));
            faces += 1;
        }
    }
    info!("huey cockpit: {faces} canvas faces drawn in {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    // the interior is lit through its windows: its materials are marked for the look (look.rs INTERIOR)
    for m in &mut cockpit.model.materials {
        m.patches.push(crate::look::INTERIOR.to_string());
    }
    // the JS adds the cockpit group to the helicopter's group: here its root entity is given the helicopter's pose
    let cockpit_spawned =
        spawn_model(commands, meshes, materials, images, &cockpit.model, (HueyCockpitRoot, Transform::default()));
    info!(
        "huey cockpit: built in {cockpit_ms:.0} ms, {} objects, {} mesh parts, {} triangles",
        cockpit_spawned.by_obj.len(),
        cockpit_spawned.meshes,
        cockpit_spawned.triangles
    );
    commands.insert_resource(HueyVisual {
        mesh,
        spawned,
        cockpit,
        cockpit_spawned,
        cockpit_dt: 0.0,
        redrawn: (0, 0.0),
        marked_inside: false,
    });
}

/// main.js `heliPanel()` as the cockpit model takes it (findings/native-air.md, "heliPanel -> PanelState"); the
/// APR-39's lamps are the war's (none here).
fn panel_state(p: &HeliPanel, cm: Dispenser) -> PanelState {
    PanelState {
        ias: p.ias,
        alt: p.alt,
        vsi: p.vsi,
        pitch: p.pitch,
        roll: p.roll,
        hdg: p.hdg,
        slip: p.slip,
        turn: p.turn,
        agl: p.agl,
        nr: p.nr,
        n2: p.n2,
        n1: p.n1,
        torque: p.torque,
        egt: p.egt,
        eng_oil_p: p.eng_oil_p,
        eng_oil_t: p.eng_oil_t,
        xmsn_oil_p: p.xmsn_oil_p,
        xmsn_oil_t: p.xmsn_oil_t,
        fuel_lb: p.fuel_lb,
        volts: p.volts,
        amps: p.amps,
        ac: p.ac,
        throttle: p.throttle,
        cautions: p.cautions.iter().map(|c| c.to_string()).collect(),
        master_caution: p.master_caution,
        rpm_warn: p.rpm_warn,
        fire: p.fire,
        hover: p.hover.clone(),
        avionics: p.avionics,
        rwr: crate::war::rwr_lamps(),
        cm: Some(cm),
        sw: Switches {
            bat: p.sw.bat,
            main_gen: p.sw.generator,
            inv: p.sw.inv,
            engine: p.sw.engine,
            gov: p.sw.gov.as_str().into(),
            hyd: p.sw.hyd,
            trim: p.sw.trim,
            light: p.sw.light,
            sas: p.sw.sas,
            lowrpm: p.sw.lowrpm,
            starter: p.sw.starter,
        },
        ctl: Controls { cx: p.ctl.0, cy: p.ctl.1, pedal: p.ctl.2, coll: p.ctl.3 },
    }
}

/// The model follows the simulation: its pose, then its own animation (rotor, swashplate, doors, lights, the LOD
/// bands, from main.js `heliLook()`), then the entities are brought in line; from the seat, the cockpit fed
/// `heliPanel()`.
pub fn animate(
    time: Res<Time>,
    mut flight: ResMut<Flight>,
    mut visual: ResMut<HueyVisual>,
    camera: Single<(&Transform, &Camera), crate::MainCam>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut MeshMaterial3d<ModelMaterial>, &mut Visibility), With<Mesh3d>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    mut images: ResMut<Assets<Image>>,
    draw: Res<Draw2d>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
) {
    let (cam, camera) = *camera;
    let fl = &mut *flight;
    let s = &fl.sim;
    let v = &mut *visual;
    let dt = (time.delta_secs_f64()).clamp(1e-3, 0.1);
    {
        let model = model_mut(&mut v.mesh);
        let root = model.root;
        model.graph[root].position = s.pos;
        model.graph[root].set_quaternion(s.q);
        model.graph.update_matrix_world(root, false);
    }
    // main.js heliLook(): what the exterior model animates
    let look = match &fl.look {
        Some(l) => HueyLook {
            nr: l.nr,
            tx: l.tx,
            ty: l.ty,
            coll: l.coll,
            cone: Some(l.cone),
            rotor_hp: Some(l.rotor_hp),
            tail_lost: l.tail_lost,
            ped: l.ped,
            cargo_door: None,
            aim: Some(l.aim),
            firing: l.firing,
            rockets: Some(l.rockets),
            light: l.light,
            run: l.run,
            n1: l.n1,
        },
        None => HueyLook::default(),
    };
    if let HueyMesh::HiFi(h) = &mut v.mesh {
        let c = cam.translation;
        h.probe(V3::new(c.x as f64, c.y as f64, c.z as f64));
    }
    let inside = !fl.chase;
    v.mesh.animate(&look, dt, fl.clock, inside);
    // main.js: seen from inside, the outer shell only gets in the way
    if let HueyMesh::HiFi(h) = &mut v.mesh {
        for o in h.parts.shell.clone() {
            h.model.graph[o].visible = !inside;
        }
    }
    // seen from the seat, what is left of the body (door posts, roof frame, the cabin) is part of the interior for
    // the look: its materials carry the mark while the view is from inside (sync rebuilds a changed material)
    if v.marked_inside != inside {
        v.marked_inside = inside;
        for m in &mut model_mut(&mut v.mesh).materials {
            m.patches.retain(|p| p != crate::look::INTERIOR);
            if inside {
                m.patches.push(crate::look::INTERIOR.to_string());
            }
        }
    }
    sync(v.mesh.model(), &mut v.spawned, &mut objects, &mut parts, &mut materials);

    // the switches the game pressed (main.js `cockpit.press(id)`): held 0.18 s by the cockpit's animation
    for id in fl.presses.drain(..) {
        if let Some(h) = v.cockpit.hits.iter().find(|h| h.id == id) {
            let id = h.id;
            v.cockpit.press(id);
        }
    }
    // the cockpit: at the helicopter's pose, shown from inside, fed main.js's heliPanel()
    if let Ok((mut tf, mut vis)) = objects.get_mut(v.cockpit_spawned.root) {
        tf.translation = Vec3::new(s.pos.x as f32, s.pos.y as f32, s.pos.z as f32);
        tf.rotation = Quat::from_xyzw(s.q.x as f32, s.q.y as f32, s.q.z as f32, s.q.w as f32);
        *vis = if inside { Visibility::Inherited } else { Visibility::Hidden };
    }
    if inside && let Some(p) = &fl.panel {
        let panel = panel_state(p, fl.cm);
        // the reflex sight's switches (the model animates its arm itself)
        let st = &mut v.cockpit.sight.state;
        (st.deployed, st.lamp, st.bril) = fl.sight;
        // main.js: cockpit.group.visible = inCockpit
        let root = v.cockpit.model.root;
        v.cockpit.model.graph[root].visible = true;
        v.cockpit_dt += dt;
        if v.cockpit_dt >= 1.0 / 60.0 {
            let step = std::mem::take(&mut v.cockpit_dt);
            // the panel clock: hueycockpit.js reads the local wall clock; this reads UTC (std has no time zone)
            let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            v.cockpit.clock = [((secs / 3600) % 24) as f64, ((secs / 60) % 60) as f64, (secs % 60) as f64];
            v.cockpit.update(step, &panel, fl.clock * 1000.0);
            // the faces the update drew again
            let t = Instant::now();
            for name in v.cockpit.redraws.clone() {
                let Some(tape) = v.cockpit.draw_canvas(&name, &draw.measure) else { continue };
                let srgb = v.cockpit.canvases.iter().find(|c| c.name == name).is_none_or(|c| c.srgb);
                let drum = name.ends_with(".drum");
                draw.redraw(crate::canvas::owner::HUEY, &name, tape, srgb, drum);
                v.redrawn.0 += 1;
            }
            let before = v.redrawn.0 - v.cockpit.redraws.len();
            v.redrawn.1 += t.elapsed().as_secs_f64();
            if before < 300 && v.redrawn.0 >= 300 {
                info!(
                    "huey cockpit: {} faces drawn again so far, {:.3} ms each on the main thread ({:.3} ms per cockpit \
                     update; the rasterising is a worker's: canvas.rs)",
                    v.redrawn.0,
                    v.redrawn.1 * 1e3 / v.redrawn.0 as f64,
                    v.redrawn.1 * 1e3 / v.redrawn.0 as f64 * v.cockpit.redraws.len() as f64
                );
            }
        }
        // the faces a worker has finished (asked above, in this frame or an earlier one)
        for (name, image) in draw.redrawn(crate::canvas::owner::HUEY) {
            v.cockpit_spawned.show_image(&draw, &mut images, &mut materials, &v.cockpit.model, &name, image);
        }
        sync(&v.cockpit.model, &mut v.cockpit_spawned, &mut objects, &mut parts, &mut materials);
    }

    // the switch under the cursor (main.js `pickSwitch`: the Huey's cockpit shown, the nearest hit box under the
    // ray within 2.5 m) and a left click on it (`operateSwitch`, routed to the Huey: carried out by the next `fly`)
    fl.hover = None;
    if inside
        && let Some(cursor) = windows.iter().next().and_then(|w| w.cursor_position())
        && let Ok(ray) = camera.viewport_to_world(&GlobalTransform::from(*cam), cursor)
    {
        // into the helicopter's frame, which is the cockpit model's world
        let inv = s.q.invert();
        let o = V3::new(ray.origin.x as f64, ray.origin.y as f64, ray.origin.z as f64).sub(s.pos).apply_quaternion(inv);
        let d = V3::new(ray.direction.x as f64, ray.direction.y as f64, ray.direction.z as f64).apply_quaternion(inv);
        let r = Ray { origin: o, direction: d.normalize() };
        let boxes: Vec<_> = v.cockpit.hits.iter().map(|h| h.obj).collect();
        let hits = intersect_objects(&mut v.cockpit.model, &boxes, &r, 0.0, f64::INFINITY);
        let nearest =
            hits.first().and_then(|h| v.cockpit.hits.iter().find(|b| b.obj == h.object).map(|b| (h.distance, b.id)));
        fl.hover = pick_switch(switch_cockpit(false, "heli", false, false), inside, nearest);
    }
    fl.hover_label = fl.hover.as_ref().map(|id| v.cockpit.label_of(id));
    if mouse.just_pressed(MouseButton::Left)
        && let Some(id) = &fl.hover
    {
        fl.click = Some(id.clone());
    }
}

/// main.js's ground as the effects ask for it (for the wreck's explosion and the rockets' flash), on the zone the
/// frame already holds.
struct FxGround<'a>(RefCell<&'a mut SimZone>);

impl FxGround<'_> {
    fn h(&self, x: f64, z: f64) -> f64 {
        self.0.borrow_mut().exact(x, z)
    }
}

impl Host for FxGround<'_> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        self.h(x, z).max(0.0)
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.h(x, z) <= 0.0
    }
    fn normal_at(&self, x: f64, z: f64) -> V3 {
        if self.is_water(x, z) {
            return V3::new(0.0, 1.0, 0.0);
        }
        let e = 1.5;
        V3::new(self.h(x - e, z) - self.h(x + e, z), 2.0 * e, self.h(x, z - e) - self.h(x, z + e)).normalize()
    }
}

/// One frame: the keys between frames (main.js's keydown handler), then `updateHeli` with this frame's input (the
/// held keys and hotas.js `CTL.state`), then what it asked of the world (messages, sounds, the effects) and the
/// views the rest of the program reads.
pub fn fly(
    time: Res<Time>,
    ctl: Res<crate::binds::Ctl>,
    ground: Res<Ground>,
    mut flight: ResMut<Flight>,
    mut host: NonSendMut<HueyHost>,
    cam: Single<&Transform, crate::MainCam>,
    carrier: Option<Res<crate::carrier::Carrier>>,
    effects: Option<ResMut<crate::fxdraw::Effects>>,
    mut dice: Local<Option<Mulberry32>>,
    mut stepped: Local<f64>,
) {
    let fl = &mut *flight;
    // (the ship's lifts where her model's animation has them this frame)
    if let (Some(d), Some(c)) = (host.st.deck.as_mut(), carrier.as_ref()) {
        d.refresh(c.ship());
    }
    let host = &mut *host;
    // main.js: dt = clamp(real frame time, 1 ms, 0.1 s)
    let dt = (time.delta_secs_f64()).clamp(1e-3, 0.1);
    fl.clock += dt;
    let mut zone = ground.0.lock().expect("ground");
    let zone = &mut *zone;
    host.st.cockpit_cam = !fl.chase;
    let c = cam.translation;
    host.st.cam = V3::new(c.x as f64, c.y as f64, c.z as f64);

    // the actions between frames (binds.rs: the keys and buttons bound to them)
    use crate::binds::Act as A;
    for (act, key) in [
        (A::Sas, Key::Sas),
        (A::ForceTrimSw, Key::TrimSwitch),
        (A::Sight, Key::Sight),
        // the program's own: the sight down and up as two functions, the reticle lamp, its brilliance down and up
        (A::SightDown, Key::SightDown),
        (A::SightUp, Key::SightUp),
        (A::SightLamp, Key::LampToggle),
        (A::SightLampOn, Key::LampOn),
        (A::SightLampOff, Key::LampOff),
        (A::BrilDown, Key::BrilDown),
        (A::BrilUp, Key::BrilUp),
        (A::Engine, Key::Engine),
        (A::FireExt, Key::Fire),
        (A::HydBoost, Key::Hyd),
        (A::Logistics, Key::Radio),
        (A::LandingLight, Key::Light),
        (A::Flare, Key::Flare),
        (A::Chaff, Key::Chaff),
    ] {
        if ctl.pressed(act) {
            host.key(zone, key);
        }
    }
    if let Some(id) = fl.click.take() {
        host.switch(zone, &id);
    }
    if ctl.pressed(A::View) {
        host.st.cockpit_cam = !host.st.cockpit_cam;
    }
    // (Y, get out: drive.rs hands him over to his feet, as F8)
    if ctl.pressed(A::HatMode) {
        fl.look_hat = !fl.look_hat;
        fl.said = ((if fl.look_hat { "HAT: LOOK" } else { "HAT: AIMS THE WEAPONS" }).into(), 1.5);
    }
    if ctl.pressed(A::Renew) {
        host.reset(zone);
        fl.last_event = None;
        fl.trim = crate::trim::Trimmer { count: fl.trim.count, ..Default::default() };
    }
    // the automatic checks: `--autostart` presses I half a second in; `--autofly` raises the collective to a climb
    // setting over three seconds once she is ready on the pad (the engine running at flight rpm, the throttle open)
    if fl.autostart && fl.started_at.is_none() && fl.clock >= 0.5 {
        fl.started_at = Some(fl.clock);
        host.key(zone, Key::Engine);
    }
    if fl.auto {
        let g = &host.game;
        if fl.ready_at.is_none() && g.h.run && g.sy.auto.is_none() && g.sy.grip >= 0.95 && g.h.rpm() >= 0.95 {
            fl.ready_at = Some(fl.clock);
        }
        let k = fl.ready_at.map_or(0.0, |t| ((fl.clock - t) / 3.0).clamp(0.0, 1.0));
        // The JS's engine gave whatever was pulled (71 psi at this 72 %); the native tune's gives what a T53 has,
        // and at 72 % the rotor drooped to 87 % (seen 2026-11-14). So the script pulls as a pilot does: up toward
        // the climb setting, easing off whenever the torque passes 48 psi (the transmission is cleared for 50).
        fl.auto_coll = if !crate::hueyworld::native_fm() {
            k * 0.72
        } else if g.h.torque > 48.0 {
            (fl.auto_coll - 0.08 * dt).max(0.0)
        } else {
            (fl.auto_coll + 0.24 * dt).min(k * 0.72)
        };
        host.game.hi.set_collective(fl.auto_coll);
    }

    // this frame's input: the actions held (heli.js `keyDown`), main.js's own keys, the stick, throttle and pedals;
    // the automatic check flies without them (hwOn() false), so that a lever someone moves cannot take the collective
    let h = |a: A| ctl.held(a);
    // the hat looks round (follow) unless it is set to aim as the JS's does: then the game gets it
    let mut st = ctl.st.clone();
    fl.hat = [st.hat_x.unwrap_or(0.0), st.hat_y.unwrap_or(0.0)];
    if fl.look_hat {
        (st.hat_x, st.hat_y) = (st.hat_x.map(|_| 0.0), st.hat_y.map(|_| 0.0));
    }
    // the force trim (trim.rs): on the stick and the pedals when they fly her; on the keys' stick (heli.js `kb`) when
    // the keys do and the FORCE TRIM switch holds it (no assist)
    let rate = [
        h(A::TrimRight) as i32 as f64 - h(A::TrimLeft) as i32 as f64,
        h(A::TrimNoseDown) as i32 as f64 - h(A::TrimNoseUp) as i32 as f64,
        h(A::TrimRudRight) as i32 as f64 - h(A::TrimRudLeft) as i32 as f64,
    ];
    let ti = crate::trim::TrimIn {
        set: ctl.pressed(A::Trim),
        release: h(A::TrimRelease),
        reset: ctl.pressed(A::TrimReset),
        rate,
    };
    if let Some((Some(x), Some(y))) = st.stick.filter(|_| !fl.auto) {
        let r = st.rudder.unwrap_or(0.0);
        let [tx, ty, tz] = fl.trim.step([x, y, r], ti, dt);
        st.stick = Some((Some(tx), Some(ty)));
        st.rudder = Some(tz);
    } else {
        let hi = &mut host.game.hi;
        if !hi.sas && host.game.sy.trim {
            for k in 0..3 {
                hi.kb[k] = (hi.kb[k] + rate[k] * crate::trim::RATE * dt).clamp(-1.0, 1.0);
            }
        }
        if ti.reset {
            hi.kb = [0.0; 3];
        }
    }
    let input = HueyInput {
        keys: Keys {
            right: h(A::StickRight),
            left: h(A::StickLeft),
            back: h(A::StickAft),
            fwd: h(A::StickFwd),
            ped_r: h(A::PedalRight),
            ped_l: h(A::PedalLeft),
            winch: h(A::Winch),
            coll_up: h(A::CollUp),
            coll_dn: h(A::CollDown),
        },
        home: h(A::Starter),
        page_up: h(A::GripUp),
        page_down: h(A::GripDown),
        key_g: h(A::Rockets),
        key_b: h(A::Bombs),
        helm_up: h(A::CollUp),
        helm_down: h(A::CollDown),
        hotas: Some(st),
        hw: !fl.auto,
        // main.js FIRE_KEYS
        fire: h(A::Fire),
    };
    host.frame(zone, input, dt);
    fl.chase = !host.st.cockpit_cam;

    // what the game asked of the world
    let out = std::mem::take(&mut host.st.out);
    let said = out.said.or_else(|| out.feed.last().map(|(t, _)| (t.clone(), 3.0)));
    match said {
        Some(msg) => fl.said = msg,
        None => fl.said.1 -= dt,
    }
    for (t, kind) in &out.feed {
        info!("huey: feed ({kind}): {t}");
    }
    fl.huey_sound = out.sounds.iter().rev().find_map(|s| if let Sfx::Huey(h) = s { Some(*h) } else { None });
    fl.sounds = out.sounds.into_iter().filter(|s| !matches!(s, Sfx::Huey(_))).collect();
    fl.presses.extend(out.presses);
    if let Some(mut fx) = effects
        && (out.explode.is_some() || !out.flashes.is_empty())
    {
        let d = dice.get_or_insert_with(|| Mulberry32::new(0x1980_e4e1));
        let gr = FxGround(RefCell::new(&mut *zone));
        for (p, s) in &out.flashes {
            fx.fx.flash(d, p.x, p.y, p.z, *s);
        }
        if let Some(p) = out.explode {
            let o = ExplodeOpts {
                fire: Some(45.0),
                debris: Some(16.0),
                color: Some(0x55613d),
                oil: Some(true),
                ..ExplodeOpts::default()
            };
            fx.fx.explode(d, &gr, p.x, p.y, p.z, 2.4, &o);
        }
    }
    // the flight model's events of this frame's step (none is taken while she is lost: its list is then stale)
    if host.game.h.t != *stepped {
        *stepped = host.game.h.t;
        for e in &host.game.h.events {
            fl.last_event = Some(e.e.as_str());
            info!("huey: {} at t {:.1} s", e.e.as_str(), fl.clock);
        }
    }
    mirror(host, fl);
    if !out.washed {
        // the game made no wash this frame (the Huey lost): fxdraw.rs makes the wash from this copy
        fl.sim.thrust = 0.0;
    }
}

/// How far the pilot's head turns in the UH-1H's right seat (rad): round to the cabin and the door gunner behind him
/// on either side, down through the chin bubble past his knees, up through the roof's green windows.
pub const LOOK_YAW: f32 = 2.75;
pub const LOOK_DOWN: f32 = 1.3;
pub const LOOK_UP: f32 = 0.85;

/// One frame of a look: the hat turns at a steady rate, the mouse (right button held) by its motion, and with neither
/// the look eases back to centre. Answers whether it was held.
pub fn look_step(look: &mut [f32; 2], hat: [f64; 2], mouse: Option<Vec2>, dt: f32, lim: [f32; 3], back: f32) -> bool {
    let (hx, hy) = (hat[0] as f32, hat[1] as f32);
    if hx != 0.0 || hy != 0.0 {
        look[0] = (look[0] - hx * 2.2 * dt).clamp(-lim[0], lim[0]);
        look[1] = (look[1] + hy * 1.6 * dt).clamp(-lim[1], lim[2]);
        true
    } else if let Some(d) = mouse {
        let k = 0.0025 * crate::testui::sens();
        look[0] = (look[0] - d.x * k).clamp(-lim[0], lim[0]);
        look[1] = (look[1] - d.y * k).clamp(-lim[1], lim[2]);
        true
    } else {
        let k = (-back * dt).exp();
        look[0] *= k;
        look[1] *= k;
        false
    }
}

/// The camera follows the simulation; the hat and the mouse (right button) look round from the seat, or swing the
/// chase camera round her.
pub fn follow(
    time: Res<Time>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    mut flight: ResMut<Flight>,
    mut cam: Single<(&mut Transform, &mut Projection), crate::MainCam>,
) {
    let dt = time.delta_secs().clamp(1e-3, 0.1);
    // the settings' field of view (testui.rs)
    if let Projection::Perspective(p) = &mut *cam.1 {
        p.fov = crate::testui::fov().to_radians();
    }
    let cam = &mut cam.0;
    let fl = &mut *flight;
    let s = &fl.sim;
    let pos = Vec3::new(s.pos.x as f32, s.pos.y as f32, s.pos.z as f32);
    let rot = Quat::from_xyzw(s.q.x as f32, s.q.y as f32, s.q.z as f32, s.q.w as f32);
    let hat = if fl.look_hat { fl.hat } else { [0.0; 2] };
    let mouse = buttons.pressed(MouseButton::Right).then_some(motion.delta);
    if fl.chase {
        // behind and above, turning with the heading only; the hat swings the camera all the way round her and up
        // or down (it comes back astern lazily when let go)
        if hat[0] != 0.0 || hat[1] != 0.0 || mouse.is_some() {
            look_step(&mut fl.swing, hat, mouse, dt, [f32::INFINITY, 0.25, 1.2], 0.0);
            fl.swing[0] = (fl.swing[0] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        } else {
            look_step(&mut fl.swing, [0.0; 2], None, dt, [0.0; 3], 1.5);
        }
        fl.head_look = [0.0; 2];
        let hd = s.heading() as f32;
        let [dist, round, up] = fl.chase_at;
        let a = hd - round + fl.swing[0];
        let el = (up / dist).atan() + fl.swing[1];
        let r = dist.hypot(up);
        let back = Vec3::new(-a.sin(), 0.0, a.cos());
        cam.translation = pos + back * r * el.cos() + Vec3::Y * r * el.sin();
        cam.look_at(pos + Vec3::Y * 1.2, Vec3::Y);
    } else {
        // hueycockpit.js HUEY_EYE and HUEY_EYE_PITCH: the right seat. Turned far round, the pilot leans: inboard and
        // forward to see past his seat's armoured wing into the cabin, outboard to the door.
        look_step(&mut fl.head_look, hat, mouse, dt, [LOOK_YAW, LOOK_DOWN, LOOK_UP], 6.0);
        fl.swing = [0.0; 2];
        let [yaw, pitch] = fl.head_look;
        let lean = ((yaw.abs() - 1.1) / 1.2).clamp(0.0, 1.0);
        let side = if yaw > 0.0 { -0.3 } else { 0.12 };
        let stoop = ((-pitch - 0.6) / 0.7).clamp(0.0, 1.0);
        let eye = Vec3::new(0.55 + side * lean, 0.16 + 0.05 * lean - 0.08 * stoop, -1.95 - 0.12 * lean - 0.1 * stoop);
        cam.translation = pos + rot * eye;
        let [down, right] = fl.head;
        cam.rotation = rot * Quat::from_rotation_y(yaw - right) * Quat::from_rotation_x(-0.16 + pitch - down);
    }
}

fn state_of(fl: &Flight) -> &'static str {
    match (fl.alive, fl.sim.dead, fl.sim.landed) {
        (false, _, _) => "LOST",
        (true, Some(d), _) => d.as_str(),
        (true, None, true) => "on the skids",
        (true, None, false) => "flying",
    }
}

/// The HUD's font has no degree sign or middle dot (drive.rs's finding): they are shown as " C" and "|".
fn hud_text(s: &str) -> String {
    s.replace("°C", " C").replace('°', " C").replace('·', "|")
}

/// The HUD: main.js's Huey branch (`hueyLine`, then the switch under the cursor or `hueyHint() || padHint()`), the
/// last message, the keys, and the controls found.
pub fn hud(
    flight: Res<Flight>,
    hotas: Res<Hotas>,
    ctl: Res<crate::binds::Ctl>,
    mut text: Single<&mut Text, With<Hud>>,
) {
    let fl = &*flight;
    let hint = match &fl.hover_label {
        Some(l) => format!("{l}  -  CLICK"),
        None => fl.hint.clone(),
    };
    text.0 = format!(
        "UH-1H  {}{}   FUEL {:.0} %   STORES {:.0}\n{}\n{}\n{}\n{}\n{}",
        state_of(fl),
        fl.last_event.map_or(String::new(), |e| format!("   [{e}]")),
        fl.fuel,
        fl.res,
        hud_text(&fl.line),
        hud_text(&hint),
        if fl.said.1 > 0.0 { hud_text(&fl.said.0) } else { String::new() },
        if fl.trim.off == [0.0; 3] { ctl.help().to_string() } else { format!("{}   {}", ctl.help(), fl.trim.line()) },
        if hotas.monitor.is_empty() { "no stick, throttle or pedals found: keyboard" } else { hotas.monitor.as_str() },
    );
}

/// The automatic check's lines for the report.
pub fn summary(fl: &Flight) -> String {
    let s = &fl.sim;
    let t = |v: Option<f64>| v.map_or("never".to_string(), |v| format!("{v:.1} s"));
    let k = &fl.tally;
    format!(
        "huey after {:.1} s: {} x {:.1} y {:.1} z {:.1}, AGL {:.1} m, IAS {:.1} kt, VS {:+.0} fpm, torque {:.1}, rotor {:.1} %, N1 {:.1} %, EGT {:.0} C, collective {:.0} %, last event {}\n\
         huey start: I pressed at {}, ready to lift (flight rpm, throttle open) at {}{}; fuel {:.1} %, stores {:.0}; door gun {} rounds, rockets {}, bombs {}, flares {}, chaff {}, losses {}\n\
         huey HUD: {}\nhuey hint: {}\n\
         huey look: {} view, head yaw {:+.0} deg (+ left) pitch {:+.0} deg (+ up), chase swing {:+.0} deg round {:+.0} deg up, the hat {}\n\
         huey sight: {}, reticle lamp {}, brilliance {:.0} %\n\
         huey controls: {} ({} trims set), the stick handed {:+.2} {:+.2}, pedals {:+.2}; the FORCE TRIM switch {}\n",
        fl.clock,
        state_of(fl),
        s.pos.x,
        s.pos.y,
        s.pos.z,
        s.agl,
        s.ias,
        s.vel.y / 0.00508,
        s.torque,
        s.rpm() * 100.0,
        s.n1 * 100.0,
        s.egt,
        fl.coll * 100.0,
        fl.last_event.unwrap_or("none"),
        t(fl.started_at),
        t(fl.ready_at),
        match (fl.started_at, fl.ready_at) {
            (Some(a), Some(b)) => format!(" (the start took {:.1} s)", b - a),
            _ => String::new(),
        },
        fl.fuel,
        fl.res,
        k.rounds,
        k.rockets,
        k.bombs,
        k.flares,
        k.chaff,
        k.losses,
        hud_text(&fl.line),
        hud_text(&fl.hint),
        if fl.chase { "chase" } else { "seat" },
        fl.head_look[0].to_degrees(),
        fl.head_look[1].to_degrees(),
        fl.swing[0].to_degrees(),
        fl.swing[1].to_degrees(),
        if fl.look_hat { "looks" } else { "aims (the JS's)" },
        if fl.sight.0 { "DOWN (deployed)" } else { "UP (stowed)" },
        if fl.sight.1 { "on" } else { "off" },
        fl.sight.2 * 100.0,
        fl.trim.line(),
        fl.trim.count,
        fl.panel.as_ref().map_or(0.0, |p| p.ctl.0),
        fl.panel.as_ref().map_or(0.0, |p| p.ctl.1),
        fl.panel.as_ref().map_or(0.0, |p| p.ctl.2),
        if fl.panel.as_ref().is_some_and(|p| p.sw.trim) { "on" } else { "off" },
    )
}
