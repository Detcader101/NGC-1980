//! The player on foot: Sol's foot craft (`ngc_infantry::foot::FootCraft`, foot.js) with the real Marine behind it
//! (footplayer.rs: `MarineSim`, marine.js's `MarineInput` and `MarineCamera`), hosted as his mappings say
//! (CDX-20261114-031 for the craft, the input, the world, the step and the camera; CDX-20261114-024 for the
//! first-person viewmodel), and his first-person viewmodel drawn (footview.rs).
//!
//! - **Built once** ([`init`]): the player (inventory, allocator, `MarineSim`, `MarineInput`, `MarineCamera`), the
//!   craft, one `HumanFigures` and `ViewLibrary`, one shared random stream, `Viewmodel::new` with
//!   `landing_source = "walker"` and the LAW's reticle lines, the counted throw and body overlays in source order,
//!   his full body for the view from outside (`build_marine({seed:1, weapon:"M16A1", pack:true, detail:"high"})`).
//! - **Each frame** ([`frame`], while `drive::Active` is `Foot`): the input's clock (`advance_clock`, also while off
//!   foot), the keys and mouse through the craft (`FootCraft::key` / `look_by`, `MarineInput::mouse_down` / `up` /
//!   `wheel`), then on the program's world (footworld.rs): a spawn when he gets out (`FootCraft::spawn_at`), the
//!   catch-up with the deck the war moved since the last step (`FootCraft::after_war`: this program steps the war
//!   before the man, so the source's update -> war -> afterWar becomes afterWar -> update within a frame), the frame
//!   (`FootCraft::update`: `prepare_frame`, one `MarineSim::step`), and the camera (`FootCraft::camera`:
//!   `MarineCamera::step`). Each new event is wrapped once as an `Arc` and queued on the viewmodel; impacts become
//!   dust puffs. Then the viewmodel in steps of at most 1/60 s (`update`, the throw overlay, the body overlay), its
//!   matrices, and its objects onto the entities; or, from outside, his body posed. `Viewmodel::rendered` runs at the
//!   start of the next frame, after the frame that showed the flash has gone to the renderer.
//! - **Heard** (footsound.rs, `ngc_audio::onfoot`): after the camera, the sounds the input and the craft asked for, the
//!   step's events and the medical events made into the infantry module's calls in marine.js's order, then the body
//!   (breath, heart) once per rendered frame; sound.rs `foot` plays them. Leaving his feet, natively, the breath goes
//!   silent.
//! - **Getting out and in** (the program's own keys; the JS gets in by a door with Y): F8 from the landed Huey or a
//!   stopped vehicle puts him on foot on its left (drive.rs); F1 - F5 from on foot put him in that craft when he
//!   stands within [`REACH`] of its footprint, F6 / F7 when he is on the ALBATROSS (the jets' own take-off spot).
//!
//! OS bindings of the program's: the cursor is locked while on foot (a click locks it again; Esc and losing the
//! focus release it), the mouse looks and fires only while it is locked (marine.js: pointer lock), `--sens k` scales
//! the mouse.

use crate::drive::{Active, Drive};
use crate::footauto::{Auto, Phase, Seen};
use crate::footplayer::{Player, Services};
use crate::footsound::FootSound;
use crate::footview::{NEAR, ViewDraw};
use crate::footworld::{FootGround, Ship, Tally, WithShip};
use crate::huey::{Ground, Hud};
use crate::jetworld::{Deck, ship_motion};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::mesh::morph::MeshMorphWeights;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use ngc_audio::infantryaudio::BodyIn;
use ngc_audio::onfoot::{self, FootCall, FootFacts};
use ngc_audio::weight::Place;
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use ngc_ground::root::ground::{GBox, SurfVel};
use ngc_infantry::bodyvm::BodyOverlay;
use ngc_infantry::foot::{Camera, FootActor, FootCraft};
use ngc_infantry::humanfig::HumanFigures;
use ngc_infantry::marinesim::MarineSim;
use ngc_infantry::throwvm::ThrowOverlay;
use ngc_infantry::viewmodel::{ViewEvent, ViewLibrary, Viewmodel};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Instant;

/// The first-person field of view on foot (degrees, vertical): main.js `CK_FOV.def`, the JS's default for every
/// first-person view; from outside main.js uses 62.
const FOV: f64 = 70.0;
const FOV_THIRD: f64 = 62.0;
/// The world camera's near plane off foot (main.rs).
const NEAR_OFF: f32 = 0.3;
/// How near a craft's footprint he must stand to get in (m).
pub const REACH: f64 = 3.0;

/// What drive.rs and foot.rs tell each other: where he gets out, where he is, what to say.
#[derive(Resource, Default)]
pub struct FootLink {
    /// set by drive.rs on F8: the place beside the craft (x, y of its footprint's floor, z) and its heading
    pub enter: Option<([f64; 3], f64)>,
    /// his feet while on foot
    pub at: Option<[f64; 3]>,
    /// he stands on the ALBATROSS
    pub on_ship: bool,
    /// a line for the HUD and how long it stays
    pub said: (String, f64),
}

impl FootLink {
    /// Why he may not get into `to` from where he stands ("" = he may). `b`: its footprint.
    pub fn reach(&self, to: Active, b: Option<GBox>) -> String {
        let Some(at) = self.at else { return String::new() };
        if matches!(to, Active::Jet | Active::Tomcat) {
            return if self.on_ship { String::new() } else { "WALK ONTO THE ALBATROSS FIRST".into() };
        }
        let Some(b) = b else { return String::new() };
        // the distance to the footprint (pushBox's frame: x right, z aft)
        let (c, s) = (m::cos(b.yaw), m::sin(b.yaw));
        let (dx, dz) = (at[0] - b.x, at[2] - b.z);
        let (lx, lz) = (dx * c - dz * s, dx * s + dz * c);
        let ex = (lx.abs() - b.hw).max(0.0);
        let ez = (lz.abs() - b.hl).max(0.0);
        let d = (ex * ex + ez * ez).sqrt();
        if d <= REACH { String::new() } else { format!("WALK UP TO IT FIRST  -  {d:.0} M AWAY") }
    }
}

/// The ALBATROSS for the walker (footworld.rs), from jetworld.rs's deck.
impl Ship for Deck {
    fn deck_y(&self, x: f64, z: f64) -> f64 {
        Deck::deck_y(self, x, z)
    }
    fn ship_at(&self, x: f64, z: f64) -> bool {
        Deck::ship_at(self, x, z)
    }
    fn place(&self) -> ([f64; 3], f64, [f64; 3], Option<f64>) {
        let mo = ship_motion().unwrap_or_default();
        ([self.x, mo.y, self.z], self.yaw, [mo.heave, mo.pitch, mo.roll], mo.sinking)
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        Deck::surf_vel(self, x, z).map(|v| SurfVel { vx: v.vx, vy: v.vy, vz: v.vz, w: v.w, cx: v.cx, cz: v.cz })
    }
}

/// Numbers for the report.
#[derive(Default)]
struct Stats {
    frames: u64,
    sim_ms: f64,
    vm_ms: f64,
    sync_ms: f64,
    shots: u64,
    impacts: u64,
    puffs: u64,
    /// frames whose sync uploaded nothing, after the first 60 on foot
    steady: u64,
    steady_uploads: u64,
    on_foot_s: f64,
    /// the crafts he was in, as they changed (program time s, craft)
    crafts: Vec<(f64, Active)>,
    start: [f64; 3],
}

/// The man on foot and everything drawn of him. On the main thread (drive.rs's `Drive` is).
pub struct FootGame {
    player: Player,
    craft: FootCraft,
    /// the craft's outward calls (`FootServices`) this frame
    svc: Services,
    vm: Viewmodel,
    lib: ViewLibrary,
    figures: HumanFigures,
    rng: Mulberry32,
    throwing: ThrowOverlay,
    body: BodyOverlay,
    draw: ViewDraw,
    tally: Tally,
    deck: Option<Deck>,
    /// the cursor is locked (the mouse looks)
    locked: bool,
    sens: f64,
    /// `--sens-ads k`: the sensitivity's factor down the sights; `--ads-toggle`: the right button toggles them
    sens_ads: f64,
    ads_toggle: bool,
    /// `--chase` with `--foot`: he starts seen from outside (a picture of his body)
    start_third: bool,
    /// on foot last frame, and a frame was drawn with the viewmodel in it
    was_on: bool,
    drew: bool,
    clock: f64,
    auto: Option<Auto>,
    /// the place `--foot` starts at, when the program starts on foot
    start: Option<([f64; 3], f64)>,
    stats: Stats,
    /// his body seen from outside (third person): soldiermodel's Marine, posed by the game's own pose code
    me: Option<Me>,
    /// `NGC_FOOT_VM=0`: the viewmodel left out (the "before" of the cost pair: the same camera without it)
    vm_on: bool,
    /// `NGC_FOOT_PUSH`: stopped at the wall
    push_stopped: bool,
    /// the viewmodel's build time (ms)
    pub build_ms: f64,
    /// what he makes heard this frame (sound.rs `foot` plays it)
    pub(crate) sound: FootSound,
    // ---- soldier1 BEGIN: the new soldier (NGC_SOLDIER=new, soldierfoot.rs); None on the old path
    pub(crate) soldier: Option<crate::soldierfoot::NewFoot>,
    // ---- soldier1 END
}

/// Where he starts with `--foot`: beside the Marine by the pad, facing the pad (west); with `--autowalk`, on the
/// nearest road with 30 m of it straight on; with `--deck`, on the ALBATROSS's flight deck facing aft.
fn start_place(zone: &mut ngc_war::SimZone, deck: Option<&Deck>, args: &crate::Args) -> ([f64; 3], f64) {
    if args.deck
        && let Some(d) = deck
    {
        // the port side, forward of the island, facing the stern (her heading + 180 degrees)
        let [x, z] = d.to_world(-7.0, -24.0);
        return ([x, d.deck_y(x, z), z], d.yaw + std::f64::consts::PI);
    }
    let [mx, mz] = crate::people::MARINE_AT;
    if args.autowalk
        && let Some(p) = road_start(zone, mx, mz)
    {
        return p;
    }
    let (x, z) = (mx + 2.5, mz + 1.0);
    ([x, zone.exact(x, z).max(0.0), z], std::f64::consts::FRAC_PI_2)
}

/// The road point nearest (x, z) from which 30 m straight on stays on the road, and that heading.
fn road_start(zone: &mut ngc_war::SimZone, x0: f64, z0: f64) -> Option<([f64; 3], f64)> {
    let mut cands: Vec<(f64, f64, f64)> = Vec::new();
    let mut i = -120.0;
    while i <= 120.0 {
        let mut j = -120.0;
        while j <= 120.0 {
            let (x, z) = (x0 + i, z0 + j);
            if let Some(r) = zone.net.road_at(x, z)
                && r.dist < r.hw * 0.4
                && r.road >= 0
            {
                cands.push((i * i + j * j, x, z));
            }
            j += 4.0;
        }
        i += 4.0;
    }
    cands.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, x, z) in cands.into_iter().take(40) {
        for k in 0..72 {
            let a = k as f64 * std::f64::consts::TAU / 72.0;
            let (dx, dz) = (a.cos(), a.sin());
            let ok = (1..=11).all(|s| {
                let d = s as f64 * 3.0;
                zone.net.road_at(x + dx * d, z + dz * d).is_some_and(|r| r.dist < r.hw * 0.6)
            });
            if ok {
                return Some(([x, zone.exact(x, z).max(0.0), z], m::atan2(-dx, -dz)));
            }
        }
    }
    None
}

/// Startup, after drive.rs and the jets: the Marine and his viewmodel built once; `--foot` puts the player on foot.
pub fn init(world: &mut World) {
    let args = world.resource::<crate::Args>().clone();
    if args.bare || world.get_non_send::<Drive>().is_none() {
        return;
    }
    world.init_resource::<FootLink>();
    let t0 = Instant::now();
    let mut rng = Mulberry32::new(1980);
    let player = Player::new(&world.resource::<crate::Args>().loadout);
    // CDX-024, built once: the library, the figures, the shared random stream; the viewmodel; the walker's
    // landings; the LAW's reticle; the counted overlays in source order
    let mut lib = ViewLibrary::default();
    let mut figures = HumanFigures::new();
    let (mut vm, throwing, body) = {
        let mut random = || rng.next_f64();
        let mut vm = Viewmodel::new(&mut lib, &mut figures, &mut random);
        // native departures, set once before the first update (CDX-20261114-054 and -056)
        let (sights, hands) = view_profiles();
        vm.sight_profile = sights;
        vm.action.profile = hands;
        vm.events.landing_source = "walker".into();
        vm.law_lines = law_lines(&player.ms);
        let throwing = ThrowOverlay::new_counted_in(&mut vm.model, vm.root, &vm.arms, &mut random);
        let body = BodyOverlay::new_counted(&mut vm.model, vm.arms[1].hand, &mut random);
        (vm, throwing, body)
    };
    vm.reset_motion();
    let build_ms = t0.elapsed().as_secs_f64() * 1e3;
    let deck = world.get_resource::<crate::carrier::Carrier>().map(|c| Deck::new(c.at, c.ship()));
    let start = if args.foot {
        let ground = world.resource::<Ground>();
        let mut zone = ground.0.lock().expect("ground");
        Some(start_place(&mut zone, deck.as_ref(), &args))
    } else {
        None
    };
    let draw = {
        let mut commands = world.commands();
        ViewDraw::new(&mut commands)
    };
    world.flush();
    let me = build_me(world, &mut figures);
    info!(
        "foot: the Marine and his viewmodel built in {build_ms:.0} ms ({} objects, {} meshes so far)",
        vm.model.graph.subtree(vm.root).len(),
        vm.model.scene.meshes.len()
    );
    let game = FootGame {
        player,
        craft: FootCraft::default(),
        svc: Services::default(),
        vm,
        lib,
        figures,
        rng,
        throwing,
        body,
        draw,
        tally: Tally::default(),
        deck,
        locked: false,
        sens: if args.sens > 0.0 { args.sens } else { 1.0 },
        sens_ads: if args.sens_ads > 0.0 { args.sens_ads } else { 1.0 },
        ads_toggle: args.ads_toggle,
        start_third: args.foot && args.chase.is_some(),
        was_on: false,
        drew: false,
        clock: 0.0,
        auto: if args.foot && args.shot.is_some() {
            match &args.autoaim {
                Some(spec) => Auto::aim(spec),
                None => args.autowalk.then(Auto::default),
            }
        } else {
            None
        },
        start,
        stats: Stats::default(),
        me,
        push_stopped: false,
        vm_on: !std::env::var("NGC_FOOT_VM").is_ok_and(|v| v == "0"),
        build_ms,
        sound: FootSound { native: !crate::sound::js_sound(), ..Default::default() },
        soldier: crate::soldierfoot::on().then(crate::soldierfoot::NewFoot::default), // soldier1
    };
    world.insert_non_send(game);
    if args.foot {
        let at = start.expect("start place");
        world.resource_mut::<FootLink>().enter = Some(at);
        world.insert_resource(Active::Foot);
    }
}

/// marine.js `vm.lawLines = lawW()?.lawLines?.()`: the LAW's reticle lines from the kit.
/// The first-person view's native departures (Sol's CDX-20261114-054 and -056): the sights the eye looks
/// through really line up (the actual rear aperture and front blade on the aim ray; the M60's leaf rises as the
/// weapon is brought up; the M203's quadrant arm is corrected to its blade top), and the hands turn toward a new
/// hold over the source's 110 ms instead of freezing and jumping at its end. `NGC_SIGHTS=js` and `NGC_HANDS=js`
/// in the environment restore the source's for comparison.
fn view_profiles() -> (ngc_infantry::viewmodel::SightProfile, ngc_infantry::viewmodel::ActionProfile) {
    use ngc_infantry::viewmodel::{ActionProfile, SightProfile};
    let js = |k: &str| std::env::var(k).is_ok_and(|v| v == "js");
    (
        if js("NGC_SIGHTS") { SightProfile::Source } else { SightProfile::NativeAligned },
        if js("NGC_HANDS") { ActionProfile::Source } else { ActionProfile::NativeHandTransitions },
    )
}

fn law_lines(ms: &MarineSim) -> Option<Vec<[f64; 2]>> {
    ms.rifleman.slots.iter().find(|w| w.state["key"] == "M72A2").map(|w| w.law_lines(None))
}

/// His body from outside (marine.js `me`: `buildMarine`, posed by `poseSkeleton` with `applyRiflemanWeaponPose`).
pub struct Me {
    sk: ngc_infantry::soldiermodel::Skeleton,
    spawned: crate::model::Spawned,
    shown: bool,
    weapon: Option<String>,
    pub posed: u64,
    pub pose_ms: f64,
}

/// Builds his body and its entities (hidden until third person).
fn build_me(world: &mut World, figures: &mut HumanFigures) -> Option<Me> {
    use bevy::ecs::system::SystemState;
    let mut sk = ngc_infantry::soldiermodel::build_marine(
        &json!({"seed":1,"weapon":"M16A1","pack":true,"detail":"high"}),
        figures,
    );
    sk.update_matrices();
    let mut state: SystemState<(
        Commands,
        ResMut<Assets<Mesh>>,
        ResMut<Assets<crate::model::ModelMaterial>>,
        ResMut<Assets<Image>>,
    )> = SystemState::new(world);
    let Ok((mut commands, mut meshes, mut materials, mut images)) = state.get_mut(world) else { return None };
    let spawned = crate::model::spawn_model(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &sk.model,
        (Transform::default(), Name::new("player")),
    );
    commands.entity(spawned.root).insert(Visibility::Hidden);
    state.apply(world);
    Some(Me { sk, spawned, shown: false, weapon: Some("M16A1".into()), posed: 0, pose_ms: 0.0 })
}

/// One frame on foot (after the vehicles' frame and the war's: the deck is where the war put her this frame).
#[allow(clippy::too_many_arguments)]
pub fn frame(
    time: Res<Time>,
    (keys, buttons, motion, scroll): (
        Res<ButtonInput<KeyCode>>,
        Res<ButtonInput<MouseButton>>,
        Res<AccumulatedMouseMotion>,
        Res<AccumulatedMouseScroll>,
    ),
    ground: Res<Ground>,
    (drive, game): (Option<NonSendMut<Drive>>, Option<NonSendMut<FootGame>>),
    (active, carrier, link): (Option<Res<Active>>, Option<Res<crate::carrier::Carrier>>, Option<ResMut<FootLink>>),
    mut cam: Single<(&mut Transform, &mut Projection), crate::MainCam>,
    hud: Option<Single<&mut Text, With<Hud>>>,
    effects: Option<ResMut<crate::fxdraw::Effects>>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut commands: Commands,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<crate::model::ModelMaterial>>),
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut MeshMaterial3d<crate::model::ModelMaterial>, &mut Visibility), With<Mesh3d>>,
    mut weights: Query<&mut MeshMorphWeights>,
) {
    let (Some(mut drive), Some(mut game), Some(active), Some(mut link)) = (drive, game, active, link) else { return };
    let g = &mut *game;
    g.sound.calls.clear();
    let on = *active == Active::Foot;
    if g.stats.crafts.last().is_none_or(|(_, a)| a != &*active) {
        g.stats.crafts.push((time.elapsed_secs_f64(), *active));
    }
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    link.said.1 -= dt;
    // the input's event-loop checkpoint, on foot or not (a pending tactical reload's 300 ms timer): one clock origin
    g.player.clock_ms = time.elapsed_secs_f64() * 1e3;
    g.player.input.advance_clock(g.player.clock_ms);

    // ---- leaving: out of the craft, the viewmodel hidden, the near plane back, the cursor free
    if !on {
        if g.was_on {
            g.was_on = false;
            g.drew = false;
            // NATIVE DEPARTURE: the breath let go silent off his feet (the JS leaves it at its last level)
            if g.sound.native {
                g.sound.calls.push(FootCall::Quiet);
            }
            g.craft.exit(&mut FootActor::Marine(&mut g.player));
            g.vm.reset_motion();
            g.player.reset_vm = false;
            g.draw.sync(
                &mut commands,
                &mut meshes,
                &mut materials,
                &g.vm.model,
                g.vm.root,
                None,
                &mut objects,
                &mut parts,
                &mut weights,
            );
            if let Projection::Perspective(p) = &mut *cam.1 {
                p.near = NEAR_OFF;
            }
            for (_, mut c) in &mut windows {
                c.grab_mode = CursorGrabMode::None;
                c.visible = true;
            }
            g.locked = false;
            if let Some(me) = g.me.as_mut()
                && me.shown
            {
                me.shown = false;
                if let Ok((_, mut v)) = objects.get_mut(me.spawned.root) {
                    *v = Visibility::Hidden;
                }
            }
        }
        link.at = None;
        link.on_ship = false;
        g.svc.sounds.clear();
        g.player.svc.sounds.clear();
        return;
    }
    // the flash latch survives until the frame that showed it has gone to the renderer (CDX-024)
    if g.drew {
        g.vm.rendered();
    }
    g.clock += dt;
    if let (Some(d), Some(c)) = (g.deck.as_mut(), carrier.as_ref()) {
        d.refresh(c.ship());
    }

    // ---- the cursor: locked while on foot and focused; Esc and losing the focus release it, a click takes it back
    let mut clicked_to_lock = false;
    // (controls: the bindings screen or the pause open: the keyboard and the mouse are the screen's, the cursor free)
    let taken = crate::testui::taken() || crate::testui::paused();
    for (w, mut c) in &mut windows {
        let want = if !w.focused || keys.just_pressed(KeyCode::Escape) || taken {
            false
        } else if buttons.just_pressed(MouseButton::Left) || !g.was_on {
            clicked_to_lock = !g.locked;
            true
        } else {
            g.locked
        };
        if want != g.locked || (want && c.grab_mode != CursorGrabMode::Locked) {
            c.grab_mode = if want { CursorGrabMode::Locked } else { CursorGrabMode::None };
            c.visible = !want;
        }
        g.locked = want;
    }
    // (controls: paused, he stands still)
    if crate::testui::paused() {
        return;
    }

    // ---- the keys and the mouse, through the craft (its alive gate and aircraft-key swallowing) to marine.js's input
    g.svc.down = keys.get_pressed().filter(|_| !taken).map(|k| format!("{k:?}")).collect();
    g.player.svc.down = g.svc.down.clone();
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    // soldier1: the new soldier's keys (held) are not the old Marine's
    if crate::soldierfoot::on() {
        g.svc.down.retain(|k| !crate::soldierfoot::swallow_name(k));
        g.player.svc.down.retain(|k| !crate::soldierfoot::swallow_name(k));
    }
    for k in keys.get_just_pressed() {
        // (controls: none while the screen is open)
        if taken {
            continue;
        }
        // (the F-keys and Esc are the program's)
        if matches!(
            k,
            KeyCode::F1
                | KeyCode::F2
                | KeyCode::F3
                | KeyCode::F4
                | KeyCode::F5
                | KeyCode::F6
                | KeyCode::F7
                | KeyCode::F8
                | KeyCode::Escape
        ) {
            continue;
        }
        // soldier1: the new soldier's keys (his move, stances, lean, vault, sprint) are not handed to the old Marine
        if crate::soldierfoot::swallow(*k) {
            continue;
        }
        let event = json!({"shiftKey": shift, "preventDefault": true});
        g.craft.key(&format!("{k:?}"), &event, &mut FootActor::Marine(&mut g.player), &mut g.svc);
    }
    if taken {
        g.player.input.clear_held();
    } else {
        let dead = g.player.dead();
        let p = &mut g.player;
        // (the click that takes the cursor back is not a shot)
        for (b, i) in [(MouseButton::Left, 0), (MouseButton::Right, 2)] {
            // (NATIVE DEPARTURE `--ads-toggle`: the right button turns the sights on and off instead of being held)
            if i == 2 && g.ads_toggle {
                if buttons.just_pressed(b) {
                    if p.input.state["held"]["ads"] == true {
                        p.input.mouse_up(2);
                    } else {
                        p.input.mouse_down(2, true, g.locked);
                    }
                }
                continue;
            }
            if buttons.just_pressed(b) && !(clicked_to_lock && i == 0) {
                p.input.mouse_down(i, true, g.locked);
            }
            if buttons.just_released(b) {
                p.input.mouse_up(i);
            }
        }
        if scroll.delta.y != 0.0 {
            let v = ngc_infantry::foot::MarineInputView::from_rifleman(&p.ms.rifleman, dead);
            // (DOM wheel deltaY > 0 is a turn towards the user: the engine's negative)
            p.input.wheel(-scroll.delta.y as f64, true, g.locked, v);
        }
    }
    let mut soldier_look = [0.0f64; 2]; // soldier1
    if g.locked {
        // NATIVE DEPARTURE: a sensitivity of its own down the sights (`--sens-ads k`, blended with the sights' own
        // progress; 1 = marine.js's, whose look is already divided by 1 + 0.6 x ADS). The deltas are the device's
        // raw counts (no pointer acceleration), so the turn per count is the same at every frame rate.
        let ads = n(&g.player.ms.rifleman.soldier.state, "ads").clamp(0.0, 1.0);
        let k = g.sens * (1.0 + (g.sens_ads - 1.0) * ads);
        let (dx, dy) = (motion.delta.x as f64 * k, motion.delta.y as f64 * k);
        // soldier1: with the new soldier on, the mouse turns him (the old Marine is aimed by him)
        if g.soldier.is_some() {
            soldier_look = [dx, dy];
        } else {
            g.craft.look_by(dx, dy, &mut FootActor::Marine(&mut g.player));
        }
    }

    // ---- the --autowalk script and NGC_FOOT_PUSH: through marine.js's debug bridge (`Mr.input` / `Mr.press`)
    let push = std::env::var("NGC_FOOT_PUSH").ok().and_then(|v| v.parse::<f64>().ok()).filter(|p| g.clock < *p);
    if g.auto.is_some() || (push.is_some() && !g.push_stopped) {
        g.player.input.clear_input();
    }

    // ---- the frame on the program's world: a spawn, the deck's catch-up, the step, the camera
    let t0 = Instant::now();
    let enter = link.enter.take().or_else(|| if g.was_on { None } else { g.start.take() });
    let fresh = !g.was_on && g.stats.frames == 0;
    let mut camera = Camera::default();
    let mut zone = ground.0.lock().expect("ground");
    let mut soldier = g.soldier.take(); // soldier1 (put back after the step)
    let FootGame { player, craft, svc, tally, deck, auto, stats, push_stopped, .. } = g;
    let deck_ref: Option<&dyn Ship> = deck.as_ref().map(|d| d as &dyn Ship);
    let floor_now = drive.ground(&mut zone, |gr, gw| {
        // NGC_FOOT_PUSH: W held until he stands 0.32 m from a craft's footprint (from the start by the pad he walks
        // west into the parked Huey's side: the rifle against a wall)
        if push.is_some() && !*push_stopped {
            let (x, z) = (n(&player.ms.walker.state, "x"), n(&player.ms.walker.state, "z"));
            let near = gw
                .craft_bounds(None)
                .iter()
                .map(|b| {
                    let (c, s) = (m::cos(b.yaw), m::sin(b.yaw));
                    let (dx, dz) = (x - b.x, z - b.z);
                    let (lx, lz) = (dx * c - dz * s, dx * s + dz * c);
                    let (ex, ez) = ((lx.abs() - b.hw).max(0.0), (lz.abs() - b.hl).max(0.0));
                    (ex * ex + ez * ez).sqrt()
                })
                .fold(f64::INFINITY, f64::min);
            if near < 0.32 {
                *push_stopped = true;
                svc.said.push((format!("PUSH: STOPPED {near:.2} M FROM A CRAFT'S SIDE"), 30.0));
            } else {
                player.input.debug_input(&json!({"move":[0, 1], "walk": true}));
            }
        }
        let mut w = FootGround { gr, g: WithShip::new(gw, deck_ref), tally };
        if let Some((at, yaw)) = enter {
            let spot = json!({"x": at[0], "y": at[1], "z": at[2], "yaw": yaw});
            craft.spawn_at(&[spot], true, fresh, &mut FootActor::Marine(player), &mut w);
            stats.start =
                [n(&player.ms.walker.state, "x"), n(&player.ms.walker.state, "y"), n(&player.ms.walker.state, "z")];
        }
        if let Some(a) = auto.as_mut() {
            let mut v = a.input(dt, &seen(&player.ms, &mut w, 0));
            let actions = v.as_object_mut().and_then(|o| o.remove("actions"));
            player.input.debug_input(&v);
            if let Some(Value::Array(acts)) = actions
                && !acts.is_empty()
            {
                player.input.debug_press(&acts);
            }
        }
        craft.after_war(&mut FootActor::Marine(player), &mut w);
        // ---- soldier1 BEGIN: the new soldier steps first; the old Marine is put where he stands and aimed along his aim
        if let Some(nf) = soldier.as_mut() {
            if enter.is_some() {
                nf.spawned(player);
            }
            let aim = player.input.state["held"]["ads"] == true;
            if !player.dead() {
                nf.step(dt, soldier_look, aim, &mut w);
            }
            nf.before_old(player);
        }
        // ---- soldier1 END
        let mut frame_input = json!({});
        craft.update(dt, &mut frame_input, &mut FootActor::Marine(player), &mut w, svc);
        // soldier1: the old Marine's shots kick the new soldier's view; his state shows the new one's
        if let Some(nf) = soldier.as_mut() {
            nf.after_old(player);
        }
        let floor = floor_under(&player.ms, &mut w);
        let shot = player.events.as_array().is_some_and(|a| a.iter().any(|e| e["e"] == "shot"));
        let under = crate::footsound::floor(&player.ms, &mut w, shot);
        craft.camera(&mut camera, dt, &mut FootActor::Marine(player), &mut w);
        (floor, under)
    });
    let (floor_now, under) = floor_now;
    g.soldier = soldier; // soldier1
    // (native: the road under him for his steps' sound, footsound.rs)
    let road = {
        let w = &g.player.ms.walker.state;
        ngc_world::solid::Solid::surface(&mut zone.net, n(w, "x"), n(w, "z"))
    };
    drop(zone);
    g.stats.sim_ms += t0.elapsed().as_secs_f64() * 1e3;
    if g.start_third && enter.is_some() {
        g.player.input.controller["view"] = json!("third");
    }
    for (s, t) in g.svc.said.drain(..).chain(g.player.svc.said.drain(..)) {
        link.said = (s, t);
    }
    // the controller's presentation requests (marine.js spawned / exit)
    if std::mem::take(&mut g.player.reset_vm) {
        g.vm.reset_motion();
    }
    if std::mem::take(&mut g.player.law_lines) {
        g.vm.law_lines = law_lines(&g.player.ms);
    }
    // each new event once, as the object it is from now on (CDX-024: Arc identity is the JS object identity)
    let events: Vec<ViewEvent> =
        g.player.events.as_array().map_or(Vec::new(), |a| a.iter().cloned().map(Arc::new).collect());
    g.player.events = json!([]);
    g.vm.enqueue_events(&events);
    let mut shots = 0;
    let mut puffs: Vec<crate::tanks::FxEv> = Vec::new();
    for e in &events {
        match e["e"].as_str() {
            Some("shot") => shots += 1,
            Some("impact") => {
                g.stats.impacts += 1;
                // war3: a round of his on the war (marine.js `warHit`: warfoot.rs, war.rs hands it over)
                crate::warfoot::impact(e);
                let p = [n(e, "x"), n(e, "y"), n(e, "z")];
                let mat = e["material"].as_str().unwrap_or("");
                let kind = if mat == "water" {
                    ngc_fx::fx::Impact::Water
                } else if ["steel", "sheet", "armour"].contains(&mat) {
                    ngc_fx::fx::Impact::Metal
                } else {
                    ngc_fx::fx::Impact::Ground
                };
                puffs.push(crate::tanks::FxEv::Impact(p, kind));
            }
            _ => {}
        }
    }
    g.stats.shots += shots;
    if let Some(a) = g.auto.as_mut() {
        a.fired += shots as u32;
    }
    if let Some(mut fx) = effects
        && !puffs.is_empty()
    {
        g.stats.puffs += puffs.len() as u64;
        crate::tanks::apply_fx(&puffs, &mut fx.fx, &mut g.rng, &ground);
    }

    // ---- the camera (MarineCamera through the craft) and its field of view
    let first = g.craft.first_person(&FootActor::Marine(&mut g.player));
    let (tf, proj) = &mut *cam;
    let (p, q) = (camera.position, camera.quaternion);
    tf.translation = Vec3::new(p.x as f32, p.y as f32, p.z as f32);
    tf.rotation = Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32);
    // soldier1: in first person the camera is the new soldier's eye
    if let Some(nf) = g.soldier.as_ref().filter(|_| first) {
        (tf.translation, tf.rotation) = nf.camera();
    }
    if let Projection::Perspective(pp) = &mut **proj {
        let fov = if first { g.craft.fov(FOV, &FootActor::Marine(&mut g.player)) } else { FOV_THIRD };
        pp.fov = (fov as f32).to_radians();
        pp.near = NEAR;
    }
    let eye = **tf;
    let alive = g.craft.player_alive();

    // ---- what he makes heard (footsound.rs): the input's sounds (the swim stroke, before the step), the step's events
    // and the medical events (marine.js `handle`, `medEvent`), the craft's (its death boom); then the body, once per
    // rendered frame (`Mr.render`: `A().body(..)`)
    {
        let FootGame { player, svc, sound, .. } = g;
        let s = &player.ms.rifleman.soldier.state;
        let r = eye.right();
        let ff = FootFacts {
            eye: [n(&s["eye"], "x"), n(&s["eye"], "y"), n(&s["eye"], "z")],
            right: [r.x as f64, r.y as f64, r.z as f64],
            native: sound.native,
            plat: under.plat,
            on_ground: under.on_ground,
            y: under.y,
            terrain_h: under.terrain_h,
            place: under.place,
            road,
        };
        for (name, args) in player.svc.sounds.drain(..) {
            if !onfoot::bind_effect(&name, &args, &mut sound.calls) {
                sound.unbound(&name);
            }
        }
        for e in &events {
            onfoot::bind_event(e, &ff, &mut sound.calls);
        }
        let med = player.ms.state["medEvents"].as_array().map_or(&[][..], |a| a.as_slice());
        onfoot::bind(&[], med, &ff, &mut sound.calls);
        for (name, args) in svc.sounds.drain(..) {
            if !onfoot::bind_effect(&name, &args, &mut sound.calls) {
                sound.unbound(&name);
            }
        }
        sound.places[match under.place {
            Place::Open => 0,
            Place::Town => 1,
            Place::Deck => 2,
        }] += shots;
        sound.calls.push(FootCall::Body(BodyIn {
            phase: n(s, "breathPhase"),
            depth: n(s, "breathDepth"),
            rate: n(s, "breathRate"),
            held: s["holdBreath"] == true,
            hr: n(s, "hr"),
        }));
    }

    // ---- the viewmodel (CDX-024's update order, in steps of at most 1/60 s)
    let t1 = Instant::now();
    let first_vm = first && g.vm_on;
    if first_vm {
        let FootGame { player, vm, lib, figures, rng, throwing, body, .. } = g;
        let mut random = || rng.next_f64();
        let r = &player.ms.rifleman;
        let w = &player.ms.walker.state;
        let cam_pitch = n(&r.soldier.state, "camPitch");
        let body_state = if w["ladder"].is_object() {
            Some(json!({"mode":"ladder","pitch":cam_pitch,"climbY":n(w,"y")}))
        } else if w["swim"] == true {
            Some(json!({"mode":"swim","pitch":cam_pitch,"speed":m::hypot2(n(w,"vx"),n(w,"vz"))}))
        } else {
            None
        };
        let mut left = dt;
        while left > 1e-6 {
            let h = left.min(1.0 / 60.0);
            vm.update(h, r, &[], lib, figures, &mut random);
            let weapon = vm.weapon().map(|w| w.group);
            let t = vm.motion.t;
            throwing.update(h, None, false, t, &mut vm.model, &vm.arms, &vm.hands, weapon);
            body.update(h, body_state.as_ref(), &mut vm.model, &mut vm.arms, &mut vm.hands, weapon);
            left -= h;
        }
        vm.model.update_matrix_world();
    } else {
        // (CDX-024: out of first person the queued events are cleared)
        g.vm.events.clear();
    }
    g.stats.vm_ms += t1.elapsed().as_secs_f64() * 1e3;
    let t2 = Instant::now();
    g.draw.sync(
        &mut commands,
        &mut meshes,
        &mut materials,
        &g.vm.model,
        g.vm.root,
        first_vm.then_some(eye),
        &mut objects,
        &mut parts,
        &mut weights,
    );
    g.stats.sync_ms += t2.elapsed().as_secs_f64() * 1e3;

    // ---- his body from outside (marine.js Mr.render's third-person block: only in third person, alive)
    let show = !first && alive && g.player.ms.state["dead"] != true;
    if let Some(me) = g.me.as_mut() {
        if show {
            let t3 = Instant::now();
            let r = &g.player.ms.rifleman;
            let s = &r.soldier.state;
            let key = r.cur().map(|w| {
                let k = w.state["key"].as_str().unwrap_or("").to_string();
                if k == "M16A1" && w.gl.is_some() { "M16A1/M203".to_string() } else { k }
            });
            if me.weapon != key {
                me.sk.set_weapon(key.as_deref(), &mut g.figures);
                me.weapon = key;
            }
            let root = me.sk.bone("root");
            me.sk.model.graph[root].position =
                ngc_core::three::Vector3::new(n(&s["pos"], "x"), n(&s["pos"], "y"), n(&s["pos"], "z"));
            me.sk.model.graph[root].set_rotation(ngc_core::three::Euler::xyz(0.0, n(s, "yaw"), 0.0));
            let mut p = r.soldier.pose();
            ngc_infantry::soldiermodel::apply_rifleman_weapon_pose(&mut p, r);
            p["hands"] = Value::Null;
            p["sling"] = json!(0);
            p["grenade"] = json!(false);
            p["climb"] = Value::Null;
            p["swim"] = Value::Null;
            p["seat"] = json!(false);
            let w = &g.player.ms.walker.state;
            let grounded = w["onGround"] == true && !w["ladder"].is_object() && w["swim"] != true;
            let py = n(&s["pos"], "y");
            let mut zone = ground.0.lock().expect("ground");
            let deck_ref: Option<&dyn Ship> = g.deck.as_ref().map(|d| d as &dyn Ship);
            let (tally, figures) = (&mut g.tally, &mut g.figures);
            drive.ground(&mut zone, |gr, gw| {
                let mut wd = FootGround { gr, g: WithShip::new(gw, deck_ref), tally };
                // marine.js footFloor: GR.floor(x, z, S.pos.y, .32)
                let mut floor = |x: f64, z: f64| {
                    use ngc_infantry::footsim::WalkerWorld;
                    wd.floor(x, z, py, 0.32, None)
                };
                ngc_infantry::soldiermodel::pose_skeleton_with_profile(
                    &mut me.sk,
                    &p,
                    dt,
                    if grounded { Some(&mut floor) } else { None },
                    figures,
                    crate::people::grip_profile(),
                );
            });
            me.sk.model.update_matrix_world();
            me.pose_ms += t3.elapsed().as_secs_f64() * 1e3;
            me.posed += 1;
            crate::model::sync(&me.sk.model, &mut me.spawned, &mut objects, &mut parts, &mut materials);
            crate::model::sync_morphs(&me.sk.model, &me.spawned, &mut weights);
        }
        if show != me.shown {
            me.shown = show;
            if let Ok((_, mut v)) = objects.get_mut(me.spawned.root) {
                *v = if show { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
    g.drew = first_vm;
    g.was_on = true;
    g.stats.frames += 1;
    g.stats.on_foot_s += dt;
    if g.stats.frames > 60 {
        if g.draw.last_uploads == 0 {
            g.stats.steady += 1;
        } else {
            g.stats.steady_uploads += g.draw.last_uploads;
        }
    }
    if let Some(a) = g.auto.as_mut()
        && let Some(f) = floor_now
    {
        let w = &g.player.ms.walker.state;
        let y = n(w, "y");
        let d = (y - f).abs();
        if d > a.worst_feet {
            a.worst_feet = d;
            a.worst_feet_at = [n(w, "x"), y, n(w, "z")];
        }
    }

    // ---- where he is, for drive.rs; the HUD
    let w = &g.player.ms.walker.state;
    link.at = Some([n(w, "x"), n(w, "y"), n(w, "z")]);
    link.on_ship = w["plat"].as_u64() == Some(crate::footworld::ALB_ID);
    if let Some(mut text) = hud {
        text.0 = hud_text(g, &link);
    }
}

fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

// ---- ngc-appgfx BEGIN: the one getter look.rs's depth of field reads (findings/native-app-gfx.md)
impl FootGame {
    /// The sights' progress (0 = from the hip, 1 = aimed) while the first-person viewmodel is drawn; `None` in third
    /// person or with the viewmodel off.
    pub fn aim(&mut self) -> Option<f32> {
        let first = self.craft.first_person(&FootActor::Marine(&mut self.player));
        (first && self.vm_on).then(|| n(&self.player.ms.rifleman.soldier.state, "ads").clamp(0.0, 1.0) as f32)
    }
}
// ---- ngc-appgfx END

/// The ground under his feet when he stands on something (the report's "feet off the ground").
fn floor_under(ms: &MarineSim, w: &mut FootGround) -> Option<f64> {
    let s = &ms.walker.state;
    if s["onGround"] != true || s["ladder"].is_object() || s["swim"] == true {
        return None;
    }
    // the ground as drawn there: the zone's exact terrain or her deck (ground.js `sample`), not the walker's own floor
    // query (his feet are put on that by construction)
    let h = w.gr.sample(&mut w.g, n(s, "x"), n(s, "z")).h;
    h.is_finite().then_some(h)
}

/// What the --autowalk script reads.
fn seen(ms: &MarineSim, w: &mut FootGround, shots: u32) -> Seen {
    let s = &ms.walker.state;
    let r = &ms.rifleman;
    Seen {
        at: [n(s, "x"), n(s, "y"), n(s, "z")],
        stride: n(s, "stride"),
        floor: floor_under(ms, w),
        stance_prone: r.soldier.state["stance"] != "stand",
        rounds: r.cur().map_or(0.0, |w| w.rounds()),
        busy: r.cur().is_some_and(|w| w.busy()),
        shots,
        // war3 (`--autoaim war`)
        eye: [n(&r.soldier.state["eye"], "x"), n(&r.soldier.state["eye"], "y"), n(&r.soldier.state["eye"], "z")],
        aim: [n(&r.soldier.state, "aimYaw"), n(&r.soldier.state, "aimPitch")],
    }
}

/// The HUD's lines on foot.
fn hud_text(g: &FootGame, link: &FootLink) -> String {
    let r = &g.player.ms.rifleman;
    let s = &r.soldier.state;
    let w = &g.player.ms.walker.state;
    let weap = r.cur().map_or("NO WEAPON".to_string(), |wp| {
        format!(
            "{}  {}  ·  {} ROUNDS{}",
            wp.state["key"].as_str().unwrap_or(""),
            wp.mode_name().to_uppercase(),
            wp.rounds(),
            if wp.busy() { "  ·  BUSY" } else { "" }
        )
    });
    let speed = m::hypot2(n(w, "vx"), n(w, "vz"));
    let line = format!(
        "ON FOOT  ·  {}  ·  {:.1} M/S  ·  {}  ·  {}",
        s["stance"].as_str().unwrap_or("").to_uppercase(),
        speed,
        w["surface"].as_str().unwrap_or("").to_uppercase(),
        if link.on_ship { "ON THE ALBATROSS" } else { "" }
    );
    // (controls: shown as the crafts' key help is, binds.rs: ten seconds after taking him and while F12 is held)
    let help = if !crate::binds::help_shown() {
        ""
    } else {
        "WASD move  ·  mouse look (click: capture)  ·  Esc pause  ·  F9 bindings  ·  left fire  ·  right aim  ·  R reload  ·  B mode  ·  1-4 weapon  ·  C / Z / X stance  ·  Space jump  ·  V view\nF1 UH-1H  ·  F2 M151  ·  F3 M35  ·  F4 M60A3  ·  F5 M113A2  (within 3 m)  ·  F6 F/A-18A  ·  F7 F-14A  (on the ALBATROSS)  ·  Y the nearest"
    };
    let said = if link.said.1 > 0.0 { link.said.0.as_str() } else { "" };
    format!("{line}\n{weap}\n{help}\n{said}").replace('·', "|")
}

/// For the report beside a picture.
/// `NGC_KEYS=t:Key,t:Key...` (a check for pictures): the key pressed at program time t (s) for one frame, as if by
/// hand (the F-keys' hand-over, V). Keys: F1 - F8, V.
pub fn inject(time: Res<Time>, mut keys: ResMut<ButtonInput<KeyCode>>, mut done: Local<Vec<KeyCode>>) {
    static PLAN: std::sync::OnceLock<Vec<(f64, KeyCode)>> = std::sync::OnceLock::new();
    let plan = PLAN.get_or_init(|| {
        let v = std::env::var("NGC_KEYS").unwrap_or_default();
        v.split(',')
            .filter_map(|e| {
                let (t, k) = e.split_once(':')?;
                let key = match k.trim() {
                    "F1" => KeyCode::F1,
                    "F2" => KeyCode::F2,
                    "F3" => KeyCode::F3,
                    "F4" => KeyCode::F4,
                    "F5" => KeyCode::F5,
                    "F6" => KeyCode::F6,
                    "F7" => KeyCode::F7,
                    "F8" => KeyCode::F8,
                    "V" => KeyCode::KeyV,
                    _ => return None,
                };
                Some((t.trim().parse().ok()?, key))
            })
            .collect()
    });
    for k in done.drain(..) {
        keys.release(k);
    }
    let now = time.elapsed_secs_f64();
    let dt = time.delta_secs_f64();
    for (t, k) in plan {
        if *t <= now && *t > now - dt {
            keys.press(*k);
            done.push(*k);
        }
    }
}

pub fn summary(g: &FootGame) -> String {
    let st = &g.stats;
    let f = st.frames.max(1) as f64;
    let w = &g.player.ms.walker.state;
    let r = &g.player.ms.rifleman;
    let mut out = format!(
        "foot: the Marine and his viewmodel built in {:.0} ms; {} frames on foot ({:.1} s); at x {:.2} y {:.3} z {:.2} (started x {:.2} y {:.3} z {:.2}), stance {}, surface {}, on the ALBATROSS {}\n\
         foot: per frame: the Marine's step {:.3} ms, the viewmodel's update {:.3} ms, its sync to the entities {:.3} ms\n\
         foot: viewmodel: {} objects drawn, {} buffers and materials made in all ({} in syncs that made something), {} steady frames made nothing and {} things were made after frame 60; events dropped {}; brass live {}, pooled {}\n\
         foot: weapon {} ({}), rounds in it {}, shots {}, impacts {} (dust puffs {}), rounds' paths asked {} (hit {})\n",
        g.build_ms,
        st.frames,
        st.on_foot_s,
        n(w, "x"),
        n(w, "y"),
        n(w, "z"),
        st.start[0],
        st.start[1],
        st.start[2],
        r.soldier.state["stance"].as_str().unwrap_or(""),
        w["surface"].as_str().unwrap_or(""),
        w["plat"].as_u64() == Some(crate::footworld::ALB_ID),
        st.sim_ms / f,
        st.vm_ms / f,
        st.sync_ms / f,
        g.draw.objects,
        g.draw.uploads,
        g.draw.fills,
        st.steady,
        st.steady_uploads,
        g.vm.events.dropped,
        g.vm.brass.len(),
        g.vm.brass_pool.iter().map(|(_, p)| p.len()).sum::<usize>(),
        r.cur().map_or("none", |w| w.state["key"].as_str().unwrap_or("")),
        r.cur().map_or(String::new(), |w| w.mode_name().to_string()),
        r.cur().map_or(0.0, |w| w.rounds()),
        st.shots,
        st.impacts,
        st.puffs,
        g.tally.rays,
        g.tally.ray_hits,
    );
    // soldier1: the new soldier's numbers
    if let Some(nf) = g.soldier.as_ref() {
        out.push_str(&format!("foot: {}", nf.summary()));
    }
    out.push_str(&format!(
        "foot: first-person profiles: sights {:?} (NGC_SIGHTS=js for the source's), hands {:?} (NGC_HANDS=js); the importer walked the viewmodel's tree {} times (when its shape changed)\n",
        g.vm.sight_profile, g.vm.action.profile, g.draw.walks
    ));
    let sd = &g.sound;
    out.push_str(&format!(
        "foot: heard: {} sound; his shots' place: open {}, between buildings {}, steel deck {}; effects with no sound bound: {}\n",
        if sd.native { "native" } else { "the JS's (NGC_SOUND=js)" },
        sd.places[0],
        sd.places[1],
        sd.places[2],
        if sd.unbound.is_empty() {
            "none".to_string()
        } else {
            sd.unbound.iter().map(|(n, k)| format!("{n} {k}")).collect::<Vec<_>>().join(", ")
        }
    ));
    if st.crafts.len() > 1 {
        let l: Vec<String> = st.crafts.iter().map(|(t, a)| format!("{t:.1} s {a:?}")).collect();
        out.push_str(&format!("foot: the player's craft: {}\n", l.join(" -> ")));
    }
    if let Some(a) = &g.auto {
        let walk = ngc_infantry::footsim::soldier_parameters()["SPEED"]["walk"].as_f64().unwrap_or(1.52);
        out.push_str(&a.summary(walk));
        if a.phase != Phase::Hold {
            out.push_str("foot autowalk: NOT FINISHED (more --frames)\n");
        }
    }
    out
}

// ---- war3 (the man on foot in the war: war.rs reads him and hands him its hits)
impl FootGame {
    /// foot.js `F.pl` as ngc-sim takes it (`Player::on_foot`): his feet, his velocity with the deck's under him
    /// (`F.platVel`), the stance he is in or going to (`S.stanceT < 1 ? S.stanceTo : S.stance`), his height, sprint,
    /// the time since his last shot, alive and in the world (`F.alive && F.exists`).
    pub fn war_foot(&self) -> Option<ngc_sim::Foot> {
        let w = &self.player.ms.walker.state;
        let s = &self.player.ms.rifleman.soldier.state;
        let c = &self.craft.state;
        let stance = if n(s, "stanceT") < 1.0 { &s["stanceTo"] } else { &s["stance"] };
        Some(ngc_sim::Foot {
            feet: [n(w, "x"), n(w, "y"), n(w, "z")],
            vel: [n(w, "vx") + n(&c["platVel"], "x"), n(w, "vy"), n(w, "vz") + n(&c["platVel"], "z")],
            stance: stance.as_str().unwrap_or("stand").to_string(),
            tall: n(w, "tall"),
            sprinting: w["sprinting"] == true,
            fired_ago: self.player.fired_t,
            on_ground: w["onGround"] == true,
            swim: w["swim"] == true,
            alive: c["alive"] == true && c["exists"] == true && !self.player.dead(),
        })
    }
    /// war.js `hurtPlayer(amount, why, at, dir, kind)` -> foot.js `F.hurt` -> marine.js `Mr.hurt` (footplayer.rs).
    pub fn war_hurt(
        &mut self,
        amount: f64,
        why: &str,
        at: Option<[f64; 3]>,
        dir: Option<[f64; 3]>,
        kind: Option<&str>,
    ) {
        let v = |p: [f64; 3]| ngc_core::three::Vector3::new(p[0], p[1], p[2]);
        let kind = kind.map_or(Value::Null, |k| json!(k));
        let FootGame { craft, player, svc, .. } = self;
        craft.hurt(amount, why, at.map(v), dir.map(v), &kind, &mut FootActor::Marine(player), svc);
    }
}
// ---- end war3

// ---- appmodes1 (the game modes, modes.rs: his death read, a test hook's kill, a spot on the ALBATROSS's deck)
impl FootGame {
    /// Dead in the world (foot.js `!F.alive && F.exists`): why (the craft's `lastWhy`).
    pub fn mode_dead(&self) -> Option<String> {
        let c = &self.craft.state;
        (c["exists"] == true && c["alive"] != true).then(|| c["lastWhy"].as_str().unwrap_or("").to_string())
    }
    /// Killed now (the test hook `--mode-die`): foot.js `F.kill(why)`.
    pub fn mode_kill(&mut self, why: &str) {
        let FootGame { craft, player, svc, .. } = self;
        craft.kill(why, &mut FootActor::Marine(player), svc);
    }
    /// Where a man deployed on the ALBATROSS stands: `--foot --deck`'s place (the port side forward of the island,
    /// facing the stern), on her deck where she is now.
    pub fn mode_deck_spot(&mut self, c: &crate::carrier::Carrier) -> Option<([f64; 3], f64)> {
        let d = self.deck.as_mut()?;
        d.refresh(c.ship());
        let [x, z] = d.to_world(-7.0, -24.0);
        Some(([x, d.deck_y(x, z), z], d.yaw + std::f64::consts::PI))
    }
}
// ---- end appmodes1
