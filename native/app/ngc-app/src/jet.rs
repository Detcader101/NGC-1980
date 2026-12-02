//! The F/A-18A in the program, flown as the game flies it: craftjet.js's HORNET (`ngc_air::craftjet::JetCraft` over
//! `ngc_air::jetplay::JetPlay`: the catapult, the flight, the trap, the weapons) on the program's world
//! (jetworld.rs: the ground, the ALBATROSS standing still). This file is the engine's side: the keys and the stick
//! into the game, the game's views out (the exterior model animated from the flight model as jetplay.js `render`
//! does, the cockpit fed `hudState`, the chase and seat cameras of jetplay.js `chaseCam` / `cockpitCam`, the HUD from
//! `hudLine` / `weapLine` / the hint, the sound's inputs, the effects).
//!
//! - **Taking her**: F6 from the landed helicopter or a stopped vehicle (drive.rs's hand-over) is the game's 5 as the
//!   commander gives it (`D.launch({ command: true })`: a fresh Hornet on cat 1, engines turning; or, with one parked
//!   on deck, `crafts.control('jet', 0, 'command')`). In her: 5 or F6 back to the catapult (stopped on deck), Y back
//!   to the UH-1H (stopped on deck or held on the cat: she parks where she is), V the seat / chase view.
//! - **Her keys** (jetplay.js / craftjet.js): W / S stick aft / forward... W forward, S aft, A / D roll, Q / E rudder,
//!   Shift / Space / PgUp throttle up, Ctrl / Z / PgDn down, Period wheel brakes, Backspace held a second ejects,
//!   G gear, H hook, L flaps, O speed brake, U canopy, N lights, I engines (shut down / the full start), R AIM-9,
//!   B Mk-82, Comma master arm, Enter pickle, Insert / Semicolon flares, Delete / Quote chaff, F / X the gun, J HOTAS
//!   on / off. The stick, throttle, pedals and toe brakes come from hotas.rs (hotas.js's bindings).
//! - Not drawn: the parachute (the ejected pilot is followed by the chase camera, not shown), the blob shadow (the
//!   sun's shadows are drawn), the vignette for g, the cockpit's switches by click (keys only), the HI's moving map.

use crate::canvas::Draw2d;
use crate::carrier::Carrier;
use crate::drive::Active;
use crate::hotas::Hotas;
use crate::huey::{Flight, Ground, Hud};
use crate::hueyworld::HueyHost;
use crate::jetauto::{AutoJet, Kind};
use crate::jetworld::{Deck, JetHost};
use crate::model::{ModelMaterial, Spawned, spawn_model, sync};
use bevy::ecs::system::SystemState;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use ngc_air::airframe::{Airframe, KT, LB, Stores};
use ngc_air::jetplay::{JetHud, JetInput, JetPlay};
use ngc_air::playkit::JetKeys;
use ngc_core::rng::Mulberry32;
use ngc_fx::{ExplodeOpts, Host};
use ngc_models_air::jetcockpit::{JetCockpit, build_jet_cockpit, jeye};
use ngc_models_air::jetmodel::{Jet, JetLook, build_jet_mesh};
use ngc_models_air::jetupdate::{
    JetAirframe, JetCarrier, JetContact, JetControls, JetEngine, JetPanel, JetSeeker, JetSurf, JetTarget, JetWpt,
};
use ngc_war::SimZone;
use std::cell::RefCell;
use std::time::Instant;

/// A one-shot sound the game asked for this frame (audio.js calls in jetplay.js).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JetSfx {
    CatShot,
    Thump(f64),
    Boom(f64),
}

/// What sound.rs feeds `sfx.jet(...)`, `sfx.seeker(...)`, `sfx.jetGun(...)` (jetplay.js `render` and `update`).
#[derive(Clone, Copy, Debug, Default)]
pub struct JetVoice {
    pub n: f64,
    pub ab: f64,
    pub tas: f64,
    pub inside: bool,
    /// the voice's volume: 1 flown, 0 after the ejection; for a parked jet heard from elsewhere craftjet.js's fade
    pub on: f64,
    pub seeker: u32,
    pub gun: bool,
    /// a jet is out (present) at all: otherwise the voice is silenced
    pub present: bool,
}

/// The HORNET in the program (main-thread state: the craft and its world, the views, the report).
pub struct JetGame {
    pub host: JetHost,
    pub auto: Option<AutoJet>,
    /// main.js `cockpitCam` for her: the seat view (V)
    pub cockpit: bool,
    /// craftjet.js `head`: yaw, pitch (rad)
    head: (f64, f64),
    /// `--head down,right` (rad): the seat view's head turned for a picture
    head_arg: [f32; 2],
    chase_q: Quat,
    chase_p: Vec3,
    snap: bool,
    /// the last thing the game said and how long it still shows
    pub said: (String, f64),
    /// the game is done with a loss: back to the helicopter (drive.rs carries it out)
    to_heli: bool,
    pub sounds: Vec<JetSfx>,
    pub voice: JetVoice,
    pub clock: f64,
    /// the HUD's lines
    line: String,
    weap: String,
    hint: String,
    /// for the report
    pub took_at: Option<f64>,
    pub frames: u64,
    pub sim_s: f64,
    pub last_event: Option<&'static str>,
    pub feed: Vec<String>,
    /// the deck's lane ahead of her bow at the start (main.js `laneClear`)
    pub lane: f64,
    /// Ctrl+E pulls within the last two seconds (`eject_tap`), and the new Hornets Backspace gave (the report)
    eject_taps: Vec<f64>,
    pub renewed: u32,
    /// the trimmer on the stick and the pedals (trim.rs), and whether the hat trims instead of looking
    pub trim: crate::trim::Trimmer,
    pub trim_hat: bool,
}

impl JetGame {
    /// F6 from the helicopter or a vehicle (drive.rs's hand-over): the commander's launch. True when the player is
    /// now in her.
    pub fn take(&mut self, zone: &mut SimZone) -> bool {
        let ok = self.host.take(zone);
        self.drain_said();
        if ok {
            self.took_at.get_or_insert(self.clock);
            self.snap = true;
            self.head = (0.0, 0.0);
        }
        ok
    }
    /// Out of her into another craft (drive.rs's hand-over): she parks where she stopped.
    pub fn leave(&mut self, zone: &mut SimZone, next: &str) {
        self.host.leave(zone, next);
        self.drain_said();
    }
    /// '' when she may be left (stopped on her deck, held on the cat, or lost).
    pub fn can_exit(&mut self, zone: &mut SimZone) -> String {
        self.host.can_exit(zone)
    }
    /// A message on her HUD (drive.rs: why she may not be left).
    pub fn say(&mut self, msg: String, secs: f64) {
        self.said = (msg, secs);
    }
    /// drive.rs asks each frame: in her, Y (back to the UH-1H) or the end of a loss (`ctx.toHeli`).
    pub fn back_to_heli(&mut self, in_jet: bool, y: bool) -> Option<Active> {
        if !in_jet {
            self.to_heli = false;
            return None;
        }
        (std::mem::take(&mut self.to_heli) || y).then_some(Active::Huey)
    }
    /// Backspace: a new Hornet where this one started, on cat 1, whatever became of this one (the Huey's Backspace for
    /// the jet): the craft replaced by a fresh one and the commander's launch, as F6 gives it. Refused while the
    /// Tomcat holds cat 1; a launch that fails puts the player back in the UH-1H.
    pub fn renew(&mut self, zone: &mut SimZone) -> bool {
        if !self.host.st.cat_busy.is_empty() {
            self.said = (format!("{}  -  NO NEW HORNET", self.host.st.cat_busy), 2.0);
            return false;
        }
        self.host.craft = ngc_air::craftjet::JetCraft::new(crate::scale::hornet());
        self.host.z = ngc_air::craft::Avatar::default();
        self.host.active = false;
        self.auto = None;
        self.last_event = None;
        self.eject_taps.clear();
        let ok = self.take(zone);
        if ok {
            self.renewed += 1;
            self.said = ("A NEW HORNET ON CAT 1  -  THROTTLE TO MIL (OR AB) TO LAUNCH".into(), 3.0);
        } else {
            self.to_heli = true;
        }
        ok
    }
    /// Ctrl+E: one of the three pulls the ejection takes (DCS's: three within two seconds). True on the third.
    fn eject_tap(&mut self) -> bool {
        let now = self.clock;
        self.eject_taps.retain(|t| now - t < 2.0);
        self.eject_taps.push(now);
        let n = self.eject_taps.len();
        if n >= 3 {
            self.eject_taps.clear();
            return true;
        }
        self.said = (format!("EJECT  -  CTRL+E {} MORE", 3 - n), 1.5);
        false
    }
    fn drain_said(&mut self) {
        let o = &mut self.host.st.out;
        let said = o.said.take().or_else(|| o.feed.last().map(|(t, _)| (t.clone(), 3.0)));
        for (t, kind) in o.feed.drain(..) {
            info!("jet: feed ({kind}): {t}");
            self.feed.push(t);
        }
        if let Some(s) = said {
            self.said = s;
        }
    }
}

/// The models: the exterior (`buildJetMesh(1)`: the next FSD jet) and the cockpit (`buildJetCockpit()`).
#[derive(Resource)]
pub struct JetVisual {
    jet: Jet,
    spawned: Spawned,
    cockpit: JetCockpit,
    cockpit_spawned: Spawned,
    cockpit_dt: f64,
    /// the cockpit's `Math.random` (the HUD's and the DDIs' flicker)
    dice: Mulberry32,
    /// canvas faces redrawn, and the time spent on them (s)
    pub redrawn: (usize, f64),
    shown: bool,
}

#[derive(Component)]
pub struct JetBody;
#[derive(Component)]
pub struct JetCockpitRoot;

/// Startup, after drive.rs's: the jet's models (hidden until a jet is out), her world on the ALBATROSS where
/// carrier.rs put her; `--jet` puts the player on cat 1 at once, `--autojet` / `--autoland` add the checks.
pub fn init(world: &mut World) {
    let args = world.resource::<crate::Args>().clone();
    if args.bare || !world.contains_resource::<Active>() {
        return;
    }
    let Some(deck) = world.get_resource::<Carrier>().map(|c| Deck::new(c.at, c.ship())) else { return };
    let t0 = Instant::now();
    let (jet, cockpit) = {
        let draw = world.resource::<Draw2d>();
        let mut jet = build_jet_mesh(1, None);
        let pictures = draw.textures(&jet.canvas_names(), |n, m| jet.draw_canvas(n, m));
        jet.model.textures.extend(pictures);
        let mut cockpit = build_jet_cockpit();
        for name in cockpit.canvas_names() {
            if let Some(tape) = cockpit.draw_canvas(&name, &draw.measure) {
                cockpit.model.textures.push(draw.texture(&name, &tape, true, false));
            }
        }
        // lit through the canopy: the interior's materials are marked for the look (look.rs INTERIOR)
        for m in &mut cockpit.model.materials {
            m.patches.push(crate::look::INTERIOR.to_string());
        }
        (jet, cockpit)
    };
    let build_ms = t0.elapsed().as_secs_f64() * 1e3;
    {
        let mut state: SystemState<(
            Commands,
            ResMut<Assets<Mesh>>,
            ResMut<Assets<ModelMaterial>>,
            ResMut<Assets<Image>>,
        )> = SystemState::new(world);
        let Ok((mut commands, mut meshes, mut materials, mut images)) = state.get_mut(world) else {
            warn!("jet: the model's resources are missing: no Hornet");
            return;
        };
        let spawned = spawn_model(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &jet.model,
            (JetBody, Transform::default()),
        );
        let cockpit_spawned = spawn_model(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &cockpit.model,
            (JetCockpitRoot, Transform::default()),
        );
        info!(
            "jet: FSD {} BuNo {}: {} objects, {} mesh parts, {} triangles; cockpit {} objects, {} canvases; built in {build_ms:.0} ms",
            jet.fsd.0,
            jet.fsd.1,
            spawned.by_obj.len(),
            spawned.meshes,
            spawned.triangles,
            cockpit_spawned.by_obj.len(),
            cockpit.canvases.len()
        );
        commands.insert_resource(JetVisual {
            jet,
            spawned,
            cockpit,
            cockpit_spawned,
            cockpit_dt: 0.0,
            dice: Mulberry32::new(0x1980_f18a),
            redrawn: (0, 0.0),
            // (hidden on the first frame: no jet is out yet)
            shown: true,
        });
        state.apply(world);
    }
    let res = world.get_non_send::<HueyHost>().map_or(crate::hueyworld::RES_START, |h| h.st.res);
    let mut game = JetGame {
        host: JetHost::new(deck, 1980, res),
        auto: None,
        cockpit: args.cockpit,
        head: (0.0, 0.0),
        head_arg: args.head,
        chase_q: Quat::IDENTITY,
        chase_p: Vec3::ZERO,
        snap: true,
        said: (String::new(), 0.0),
        to_heli: false,
        sounds: Vec::new(),
        voice: JetVoice::default(),
        clock: 0.0,
        line: String::new(),
        weap: String::new(),
        hint: String::new(),
        took_at: None,
        frames: 0,
        sim_s: 0.0,
        last_event: None,
        feed: Vec::new(),
        lane: 0.0,
        eject_taps: Vec::new(),
        renewed: 0,
        trim: crate::trim::Trimmer::default(),
        trim_hat: false,
    };
    {
        let ground = world.resource::<Ground>();
        let mut zone = ground.0.lock().expect("ground");
        game.lane = game.host.deck.lane_clear(&mut zone, game.host.deck.yaw);
        info!("jet: the ALBATROSS's lane ahead of her bow is {:.0} m (the cat waits for more than 320)", game.lane);
        if args.jet {
            let ok = game.take(&mut zone);
            info!("jet: --jet: in the Hornet on cat 1: {ok}; {}", game.said.0);
            if ok && args.autoland {
                // the approach check: 1.5 km astern on the glide slope, on speed, gear / flaps / hook from the keys
                let (x, z, yaw, y) = AutoJet::approach_start(game.host.deck.carrier(), 1500.0);
                game.host.craft.jp.place(x, 0.0, z, yaw, true, true, 38.0, y - 1.92);
                game.host.craft.jp.thr = 0.0;
                game.snap = true;
                game.auto = Some(AutoJet::new(Kind::Approach));
            } else if ok && args.autojet {
                game.auto = Some(AutoJet::new(Kind::Launch));
            }
        }
    }
    // the launch took her fuel and weapons from the fleet's stores, which the helicopter keeps (`fly` copies them
    // in each frame: without this the first frame gave her the full stores back)
    if let Some(mut h) = world.get_non_send_mut::<HueyHost>() {
        h.st.res = game.host.st.res;
    }
    if game.host.active {
        world.insert_resource(Active::Jet);
        if let Some(mut f) = world.get_resource_mut::<Flight>() {
            // the parked helicopter is seen from outside
            f.chase = true;
        }
    }
    world.insert_non_send(game);
}

/// main.js's ground as the effects ask for it (the wreck's explosion, the flashes), on the zone the frame holds.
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
    fn normal_at(&self, x: f64, z: f64) -> ngc_core::three::Vector3 {
        use ngc_core::three::Vector3 as V3;
        if self.is_water(x, z) {
            return V3::new(0.0, 1.0, 0.0);
        }
        let e = 1.5;
        V3::new(self.h(x - e, z) - self.h(x + e, z), 2.0 * e, self.h(x, z - e) - self.h(x, z + e)).normalize()
    }
}

/// The game's `fx(kind, args)` calls into fxdraw.rs's effects (the JS's numbers as it passes them).
fn apply_fx(list: &[(String, Vec<f64>)], fx: &mut ngc_fx::Fx, dice: &mut Mulberry32, zone: &mut SimZone) {
    use ngc_fx::pool::Motion;
    let g = FxGround(RefCell::new(zone));
    for (kind, a) in list {
        let at = |i: usize| a.get(i).copied().unwrap_or(0.0);
        match kind.as_str() {
            "explode" => {
                let o = ExplodeOpts {
                    fire: Some(at(4)),
                    debris: Some(at(5)),
                    color: Some(at(6) as u32),
                    oil: Some(true),
                    crater: Some(at(7)),
                    ..ExplodeOpts::default()
                };
                fx.explode(dice, &g, at(0), at(1), at(2), at(3), &o);
            }
            "flash" => fx.flash(dice, at(0), at(1), at(2), at(3)),
            "trail" => fx.trail(dice, at(0), at(1), at(2), at(3)),
            "add.spawn" | "mix.spawn" => {
                let pool = if kind == "add.spawn" { &mut fx.add } else { &mut fx.mix };
                pool.spawn(
                    dice,
                    [at(0), at(1), at(2)],
                    [at(3), at(4), at(5)],
                    at(6),
                    at(7),
                    at(8),
                    [at(9), at(10), at(11), at(12)],
                    Motion { grav: at(13), drag: at(14), wind: at(15), ..Motion::default() },
                );
            }
            _ => {}
        }
    }
}

/// One frame: the keys between frames, the HOTAS, the check's pilot, the craft's frame (`update` while the player
/// is in her, else `idle`; then `afterWar`), what the game asked (messages, effects, sounds, the view, the way back
/// to the helicopter), the camera and the HUD.
#[allow(clippy::too_many_arguments)]
pub fn fly(
    time: Res<Time>,
    ctl: Res<crate::binds::Ctl>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    ground: Res<Ground>,
    active: Option<Res<Active>>,
    game: Option<NonSendMut<JetGame>>,
    huey: Option<NonSendMut<HueyHost>>,
    carrier: Option<Res<Carrier>>,
    flight: Option<ResMut<Flight>>,
    hotas: Res<Hotas>,
    mut cam: Single<(&mut Transform, &mut Projection), crate::MainCam>,
    hud: Option<Single<&mut Text, With<Hud>>>,
    effects: Option<ResMut<crate::fxdraw::Effects>>,
    mut dice: Local<Option<Mulberry32>>,
) {
    let (Some(mut game), Some(active)) = (game, active) else { return };
    let g = &mut *game;
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    g.clock += dt;
    let in_jet = *active == Active::Jet;
    g.host.active = in_jet;
    if let Some(c) = &carrier {
        g.host.deck.refresh(c.ship());
    }
    // the fleet's stores are the helicopter's too (main.js `G.res`)
    let mut huey = huey;
    if let Some(h) = &huey {
        g.host.st.res = h.st.res;
    }
    let mut zone = ground.0.lock().expect("ground");

    // ---- the actions between frames (binds.rs): the program's own (the view, a new Hornet, the ejection, the DCS
    // functions the game has only as cycles or clicks), and the game's key codes for the rest (Y and F1 - F7 are
    // drive.rs's)
    use crate::binds::Act as A;
    let mut edges: Vec<String> = Vec::new();
    let (mut renew, mut eject) = (false, false);
    if in_jet {
        if ctl.pressed(A::View) {
            g.cockpit = !g.cockpit;
            if !g.cockpit {
                g.snap = true;
            }
        }
        renew = ctl.pressed(A::Renew);
        if ctl.pressed(A::Eject) {
            eject = g.eject_tap();
        }
        if ctl.pressed(A::HatMode) {
            g.trim_hat = !g.trim_hat;
            g.said = ((if g.trim_hat { "HAT: TRIM" } else { "HAT: LOOK" }).into(), 1.5);
        }
        edges = ctl.codes_pressed_owned();
        // steps where the game has a cycle or a toggle: its key pressed as often as it takes (AUTO > HALF > FULL)
        let j = &g.host.craft.jp.j;
        let mut press = |code: &str, n: usize| edges.extend(std::iter::repeat_n(code.to_string(), n));
        if ctl.pressed(A::FlapsDown) && j.flap_sel < 2 {
            press("KeyL", 1);
        }
        if ctl.pressed(A::FlapsUp) && j.flap_sel > 0 {
            press("KeyL", 2);
        }
        let sb = g.host.craft.jp.sb_toggle == Some(true);
        if (ctl.pressed(A::SpeedBrakeOut) && !sb) || (ctl.pressed(A::SpeedBrakeIn) && sb) {
            press("KeyO", 1);
        }
        if ctl.pressed(A::EngineCut) && j.eng.iter().any(|e| e.run || e.start > 0.0) {
            press("KeyI", 1);
        }
        if ctl.pressed(A::ThrIdle) {
            let jp = &mut g.host.craft.jp;
            (jp.thr, jp.thr_src) = (0.0, ngc_air::jetplay::ThrSrc::Kb);
        }
        if ctl.pressed(A::ParkBrake) {
            g.host.with_play(&mut zone, |jp, w| jp.cmd(w, "pbrake"));
        }
    }
    if renew {
        g.renew(&mut zone);
    }
    if eject {
        // the handle pulled: the game's click on it twice (`P.cmd('eject')`: armed, then out)
        g.host.with_play(&mut zone, |jp, w| {
            jp.cmd(w, "eject");
            jp.cmd(w, "eject");
        });
    }
    let held_ref = ctl.codes_held_ref();
    let mut input = JetInput { now: g.host.st.now_ms + dt * 1000.0, ..JetInput::default() };
    if in_jet {
        input.keys = JetKeys::from_codes(&held_ref);
        input.fire = ctl.held(A::Fire);
        // the check flies without the hardware (a lever someone moves cannot take the throttle)
        if g.auto.is_none() {
            input.hotas = ctl.st.clone();
            jet_hands(&mut input.hotas, &ctl, &mut g.trim, g.trim_hat, false, dt);
        }
    }
    if in_jet && let Some(a) = &mut g.auto {
        let ai = a.step(&g.host.craft.jp, g.host.deck.carrier(), dt);
        input.keys = ai.keys;
        input.autopilot = ai.autopilot;
        edges.extend(ai.presses.iter().map(|s| s.to_string()));
    }
    let edge_ref: Vec<&str> = edges.iter().map(String::as_str).collect();
    let st = input.hotas.clone();

    // ---- the craft's frame
    let stepped = in_jet && g.host.craft.jp.active && g.host.craft.jp.alive;
    let was_firing = g.host.craft.jp.firing;
    let t = Instant::now();
    g.host.frame(&mut zone, &edge_ref, input, dt);
    g.sim_s += t.elapsed().as_secs_f64();
    g.frames += 1;
    if let Some(h) = &mut huey {
        h.st.res = g.host.st.res;
    }

    // ---- what the game asked of the world
    g.sounds.clear();
    let jp = &g.host.craft.jp;
    if stepped {
        if let Some(a) = &mut g.auto {
            a.after(jp, dt);
        }
        // (the flight model's events of this frame's step: a lost jet's list is stale, the update returns early)
        for e in &jp.j.events {
            if e.e != "scrape" && e.e != "airborne" {
                g.last_event = Some(e.e);
                info!("jet: {} at {:.1} s{}", e.e, g.clock, e.val.map_or(String::new(), |v| format!(" ({v:.2})")));
            }
            match e.e {
                "catshot" => g.sounds.push(JetSfx::CatShot),
                "trap" => g.sounds.push(JetSfx::Thump(1.0)),
                "touchdown" => g.sounds.push(JetSfx::Thump(0.6)),
                "hardland" => g.sounds.push(JetSfx::Boom(0.4)),
                _ => {}
            }
        }
        if !jp.alive {
            // lose(): sfx.boom(1.4)
            g.sounds.push(JetSfx::Boom(1.4));
        }
    }
    let out = &mut g.host.st.out;
    if std::mem::take(&mut out.ejected) {
        // jetplay.js eject(): P.view = 'chase', sfx.boom(0.6)
        g.sounds.push(JetSfx::Boom(0.6));
        g.cockpit = false;
        g.snap = true;
    }
    if std::mem::take(&mut out.toggle_view) {
        // main.js toggleView: cockpitCam = !cockpitCam; if (!cockpitCam) JP.snapChase()
        g.cockpit = !g.cockpit;
        if !g.cockpit {
            g.snap = true;
        }
    }
    out.voices.clear();
    out.turn_asked = false;
    let fx_list = std::mem::take(&mut out.fx);
    if let Some(msg) = out.to_heli.take() {
        // main.js toHeli: here the UH-1H is where the player left her (the program's Huey cannot stand on the deck)
        info!("jet: toHeli: {msg}");
        g.to_heli = true;
        if let Some(mut f) = flight {
            f.said = ("BACK IN THE UH-1H  -  F6: A NEW HORNET ON CAT 1".into(), 3.0);
        }
    }
    g.drain_said();
    let _ = was_firing;
    if std::mem::take(&mut g.host.craft.look_reset) {
        g.head = (0.0, 0.0);
        g.snap = true;
    }
    // the effects (the catapult's steam, the touchdown's spray, the flashes, the wreck)
    if let Some(mut fx) = effects
        && !fx_list.is_empty()
    {
        let d = dice.get_or_insert_with(|| Mulberry32::new(0x1980_f18a));
        apply_fx(&fx_list, &mut fx.fx, d, &mut zone);
    }

    // ---- the sound's inputs (jetplay.js render / update, craftjet.js render for a jet not flown)
    let jp = &g.host.craft.jp;
    let j = &jp.j;
    let present = jp.active && jp.alive;
    let n = (j.eng[0].n + j.eng[1].n) / 2.0;
    g.voice = if in_jet && jp.active {
        JetVoice {
            n,
            ab: j.eng[0].ab.max(j.eng[1].ab),
            tas: j.tas,
            inside: g.cockpit && jp.ejected.is_none(),
            on: if jp.alive && jp.ejected.is_none() { 1.0 } else { 0.0 },
            seeker: seeker_mode(jp),
            gun: jp.firing,
            present,
        }
    } else {
        let c = cam.0.translation;
        let d = Vec3::new(j.pos.x as f32, j.pos.y as f32, j.pos.z as f32).distance(c) as f64;
        JetVoice {
            n,
            on: (1.0 - d / 150.0).max(0.0) * if j.eng[0].n > 0.05 { 1.0 } else { 0.0 },
            present,
            ..JetVoice::default()
        }
    };

    if !in_jet {
        return;
    }
    // ---- the camera (craftjet.js `D.camera`)
    let (tf, proj) = &mut *cam;
    let ck = g.cockpit && jp.alive && jp.ejected.is_none();
    if let Projection::Perspective(p) = &mut **proj {
        p.fov = crate::testui::fov().to_radians();
    }
    let jq = Quat::from_xyzw(j.q.x as f32, j.q.y as f32, j.q.z as f32, j.q.w as f32);
    let jpos = Vec3::new(j.pos.x as f32, j.pos.y as f32, j.pos.z as f32);
    if ck {
        // the POV hat looks round the cockpit, or the head re-centres; the right mouse button looks too (the JS's
        // pointer-locked free look)
        let (hx, hy) = if g.trim_hat { (0.0, 0.0) } else { (st.hat_x.unwrap_or(0.0), st.hat_y.unwrap_or(0.0)) };
        if hx != 0.0 || hy != 0.0 {
            g.head.0 = (g.head.0 - hx * 2.2 * dt).clamp(-2.6, 2.6);
            g.head.1 = (g.head.1 + hy * 1.6 * dt).clamp(-1.1, 0.9);
        } else if buttons.pressed(MouseButton::Right) {
            g.head.0 = (g.head.0 - motion.delta.x as f64 * 0.0025 * crate::testui::sens() as f64).clamp(-2.6, 2.6);
            g.head.1 = (g.head.1 - motion.delta.y as f64 * 0.0025 * crate::testui::sens() as f64).clamp(-1.1, 0.9);
        } else {
            let k = (-6.0 * dt).exp();
            g.head.0 *= k;
            g.head.1 *= k;
        }
        // jetplay.js cockpitCam: the eye in the airframe, g sag, buffet, the cat / trap jolt
        let sag = ((j.nz - 1.0) * 0.012).clamp(-0.03, 0.08);
        let sh = jp.shake * 0.006;
        let r = |a: f64| a * (fastrand_like(g.clock) * 2.0 - 1.0);
        let e = jeye();
        let eye = Vec3::new((e.x + r(sh)) as f32, (e.y - sag + r(sh)) as f32, (e.z + jp.kick * 0.06) as f32);
        tf.translation = jpos + jq * eye;
        let [down, right] = g.head_arg;
        let yaw = g.head.0 as f32 - right;
        let pitch = -0.1 + g.head.1 as f32 - down;
        tf.rotation = jq * Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    } else {
        // jetplay.js chaseCam: behind and above, lagging the jet's attitude a little; the pilot under his canopy
        let target = match &jp.ejected {
            Some(e) if e.t > 0.8 => Vec3::new(e.pos.x as f32, e.pos.y as f32, e.pos.z as f32),
            _ => jpos,
        };
        if g.snap {
            g.snap = false;
            g.chase_q = jq;
            g.chase_p = jq * Vec3::new(0.0, 5.5, 26.0) + jpos;
        }
        let k = if jp.ejected.is_some() { 1.0 } else { 4.0 };
        g.chase_q = g.chase_q.slerp(jq, (1.0 - (-k * dt).exp()) as f32);
        let want = g.chase_q * Vec3::new(0.0, 5.5, 26.0) + target;
        g.chase_p = g.chase_p.lerp(want, (1.0 - (-9.0 * dt).exp()) as f32);
        if g.chase_p.distance(want) > 60.0 {
            g.chase_p = want;
        }
        let mut p = g.chase_p;
        let floor = {
            let (x, z) = (p.x as f64, p.z as f64);
            let gy = zone.exact(x, z).max(0.0).max(g.host.deck.deck_y(x, z));
            gy as f32 + 2.0
        };
        p.y = p.y.max(floor);
        let up = (g.chase_q * Vec3::Y).lerp(Vec3::Y, 0.6).normalize();
        let look = g.chase_q * Vec3::new(0.0, 1.5, -8.0) + target;
        *tf.as_mut() = Transform::from_translation(p).looking_at(look, up);
    }

    // ---- the HUD (craftjet.js `D.hud`: hudLine, the hint, weapLine, the fuel)
    let src = st.source.clone().unwrap_or_default();
    let pedals = st.has_pedals;
    g.line = g.host.hud_line(&src, pedals);
    g.weap = g.host.weap_line();
    g.hint = g.host.hint(&mut zone);
    let fuel = g.host.craft.jp.j.fuel / 27.2;
    g.said.1 -= dt;
    if let Some(mut text) = hud {
        let all = format!(
            "F/A-18A  {}{}\n{}\n{}   FUEL {fuel:.0}%\n{}\n{}\n{}\n{}",
            g.host.craft.status(),
            g.last_event.map_or(String::new(), |e| format!("   [{e}]")),
            g.line,
            g.weap,
            g.hint,
            if g.said.1 > 0.0 { g.said.0.as_str() } else { "" },
            if g.trim.off == [0.0; 3] { ctl.help().to_string() } else { format!("{}   {}", ctl.help(), g.trim.line()) },
            if hotas.monitor.is_empty() {
                "no stick, throttle or pedals found: keyboard"
            } else {
                hotas.monitor.as_str()
            },
        );
        text.0 = all.replace('·', "|").replace("°C", " C").replace('°', " deg");
    }
}

/// The program's hands on the jets' HOTAS state (both jets): the trimmer on the stick and the pedals (the trim keys,
/// and the hat when it trims: `lookhat` false), the toe brakes from the left and right brake actions. `game_pitch`:
/// the game trims the pitch itself (the Tomcat's stabilizer trim, on its own keys and the hat): the trimmer leaves it.
pub fn jet_hands(
    st: &mut ngc_air::heli::HotasState,
    ctl: &crate::binds::Ctl,
    trim: &mut crate::trim::Trimmer,
    trim_hat: bool,
    game_pitch: bool,
    dt: f64,
) {
    use crate::binds::Act as A;
    let h = |a: A| ctl.held(a) as i32 as f64;
    let mut rate = [
        h(A::TrimRight) - h(A::TrimLeft),
        h(A::TrimNoseDown) - h(A::TrimNoseUp),
        h(A::TrimRudRight) - h(A::TrimRudLeft),
    ];
    if trim_hat {
        // the hat trims: right / left wing down, nose down (forward) / up (back)
        rate[0] += st.hat_x.unwrap_or(0.0);
        rate[1] -= st.hat_y.unwrap_or(0.0);
    }
    if game_pitch {
        rate[1] = 0.0;
    }
    let ti = crate::trim::TrimIn {
        set: ctl.pressed(A::Trim),
        release: ctl.held(A::TrimRelease),
        reset: ctl.pressed(A::TrimReset),
        rate,
    };
    if let Some((Some(x), Some(y))) = st.stick {
        let [tx, ty, tz] = trim.step([x, y, st.rudder.unwrap_or(0.0)], ti, dt);
        st.stick = Some((Some(tx), Some(ty)));
        st.rudder = Some(tz);
    }
    if let Some(a) = &mut st.actions {
        a.lookhat = Some(!trim_hat);
    }
    if ctl.held(A::BrakeLeft) {
        st.brake_l = Some(1.0);
    }
    if ctl.held(A::BrakeRight) {
        st.brake_r = Some(1.0);
    }
}

/// jetplay.js `update`'s seeker tone: 2 locked, 1 growl, 0 off.
fn seeker_mode(jp: &JetPlay) -> u32 {
    let aam = matches!(&jp.j.stores, Stores::Hornet { aam, .. } if aam.iter().any(|a| *a));
    if jp.mode == ngc_air::jetplay::JMode::Aa && jp.arm && aam && jp.ejected.is_none() && jp.alive {
        match &jp.tgt {
            Some(t) if t.lock => 2,
            Some(t) if t.off < 0.3 => 1,
            _ => 0,
        }
    } else {
        0
    }
}

/// A small deterministic jitter for the camera's buffet (the JS's `rnd(-sh, sh)`): not the game's dice.
fn fastrand_like(t: f64) -> f64 {
    let x = (t * 12.9898 * 1000.0).sin() * 43758.5453;
    x - x.floor()
}

/// `J`: the flight model as the cockpit reads it.
fn airframe_of(j: &Airframe) -> JetAirframe {
    let (aam, bomb) = match &j.stores {
        Stores::Hornet { aam, bomb } => (aam.clone(), bomb.clone()),
        _ => (vec![], vec![]),
    };
    let e = |k: usize| {
        let e = &j.eng[k];
        JetEngine { n: e.n, egt: e.egt, ff: e.ff, nozzle: e.nozzle, oil: e.oil, thrust: e.thrust }
    };
    JetAirframe {
        q: j.q,
        pos: j.pos,
        vel: j.vel,
        tas: j.tas,
        eas: j.eas,
        mach: j.mach,
        nz: j.nz,
        nz_max: Some(j.nz_max),
        alpha: j.alpha,
        canopy: j.canopy,
        canopy_cmd: j.canopy_cmd != 0.0,
        gear: j.gear,
        gear_cmd: j.gear_cmd != 0.0,
        hook_cmd: j.hook_cmd != 0.0,
        hook: j.hook,
        flap_sel: j.flap_sel,
        cas: j.cas,
        cas_active: j.cas_active.unwrap_or(false),
        pa: j.pa,
        limiter: j.limiter,
        on_ground: j.on_ground,
        wire: j.wire.is_some(),
        trap_wire: j.trap_wire,
        cat: j.cat.map(|c| if c.stroke { "stroke" } else { "hold" }.to_string()),
        surf: JetSurf {
            lef: j.surf.lef,
            flap: j.surf.flap,
            ail: j.surf.ail,
            rud: j.surf.rud,
            stab: j.surf.stab,
            brake: j.surf.brake,
        },
        eng: [e(0), e(1)],
        fuel: j.fuel,
        mass: j.mass(),
        aam,
        bomb,
        gun: j.gun,
        launch_bar: j.launch_bar,
    }
}

/// jetplay.js `hudState(hover)` as the cockpit takes it (findings/native-air.md, "The HUD helpers").
fn panel_of(h: &JetHud) -> JetPanel {
    JetPanel {
        power: h.power,
        batt_power: h.batt_power,
        batt: h.batt,
        apu: h.apu.to_string(),
        crank: h.crank as f64,
        caut_lights: h.caut_lights.iter().map(|s| s.to_string()).collect(),
        ddi_cautions: h.ddi_cautions.iter().map(|s| s.to_string()).collect(),
        ufc_opt: h.ufc_opt.iter().map(|s| s.to_string()).collect(),
        flicker: h.flicker,
        mode: h.mode.as_str().to_string(),
        arm: h.arm,
        agl: h.agl,
        bingo: h.bingo,
        fcs_ok: h.dmg.mods.fcs_ok,
        tgt: h.tgt.as_ref().map(|t| JetTarget {
            name: t.name.to_string(),
            pos: t.pos,
            range: t.range,
            lock: t.lock,
            shoot: Some(t.shoot),
        }),
        seeker: h.seeker.map(|s| JetSeeker { dir: s.dir, locked: s.locked }),
        pipper: h.pipper,
        ccip: h.ccip,
        carrier: h.carrier.map(|c| JetCarrier {
            pos: c.pos,
            dist: c.dist,
            brg: c.brg,
            icls: c.icls.map(|i| [i.gs, i.loc]),
        }),
        radar_range: h.radar_range,
        contacts: h
            .contacts
            .iter()
            .map(|c| JetContact { az: c.az, range: c.range, ship: c.ship, locked: c.locked, alt: c.alt.clone() })
            .collect(),
        wpt: h.wpt.as_ref().map(|w| JetWpt { name: w.name.clone(), brg: w.brg, dist: w.dist }),
        master_caution: h.master_caution,
        fire: h.fire,
        lights: h.lights,
        pbrake: h.pbrake,
        warn: h.warn.map(str::to_string),
        hover: h.hover.clone(),
        rwr: crate::war::jet_rwr(),
        cm: Some(h.cm),
        ufc: h.ufc.clone(),
    }
}

/// jetplay.js `render`: the model at the jet's pose with its moving parts (`animate(ms)`), the outer shell hidden
/// from the seat, the cockpit fed `hudState` while the player looks out of it, the redrawn faces put back.
#[allow(clippy::too_many_arguments)]
pub fn animate(
    time: Res<Time>,
    game: Option<NonSendMut<JetGame>>,
    active: Option<Res<Active>>,
    visual: Option<ResMut<JetVisual>>,
    ground: Res<Ground>,
    draw: Res<Draw2d>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut MeshMaterial3d<ModelMaterial>, &mut Visibility), With<Mesh3d>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(mut game), Some(mut visual)) = (game, visual) else { return };
    let g = &mut *game;
    let v = &mut *visual;
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    let in_jet = active.is_some_and(|a| *a == Active::Jet);
    let jp = &g.host.craft.jp;
    let j = &jp.j;
    let show = jp.active && jp.alive;
    let inside = in_jet && show && g.cockpit && jp.ejected.is_none();
    if show != v.shown {
        v.shown = show;
        for e in [v.spawned.root, v.cockpit_spawned.root] {
            if let Ok((_, mut vis)) = objects.get_mut(e) {
                *vis = if show { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
    if !show {
        return;
    }
    {
        let md = &mut v.jet.model;
        let root = md.root;
        md.graph[root].position = j.pos;
        md.graph[root].set_quaternion(j.q);
        md.graph.update_matrix_world(root, false);
    }
    let (aam, bomb) = match &j.stores {
        Stores::Hornet { aam, bomb } => (
            [aam.first().copied().unwrap_or(false), aam.get(1).copied().unwrap_or(false)],
            [0, 1, 2, 3].map(|i| bomb.get(i).copied().unwrap_or(false)),
        ),
        _ => ([false; 2], [false; 4]),
    };
    let look = JetLook {
        stab: j.surf.stab,
        stab_diff: j.surf.ail * 0.2,
        ail: j.surf.ail,
        rud: j.surf.rud,
        flap: j.surf.flap,
        lef: j.surf.lef,
        brake: j.surf.brake,
        gear: j.gear,
        hook: j.hook,
        canopy: if jp.ejected.is_some() { 1.0 } else { j.canopy },
        steer: j.steer * 0.6,
        launch_bar: j.launch_bar,
        lights: jp.lights,
        stores: Some((aam, bomb)),
        wow: Some(j.wow),
        n: [j.eng[0].n, j.eng[1].n],
        nozzle: [j.eng[0].nozzle, j.eng[1].nozzle],
        ab: [j.eng[0].ab, j.eng[1].ab],
    };
    v.jet.animate(&look, dt, g.clock, inside);
    if jp.ejected.is_some()
        && let Some(&o) = v.jet.shell.first()
    {
        // the canopy went with the seat
        v.jet.model.graph[o].visible = false;
    }
    sync(&v.jet.model, &mut v.spawned, &mut objects, &mut parts, &mut materials);

    // the cockpit: at the jet's pose, shown from inside, fed hudState()
    if let Ok((mut tf, mut vis)) = objects.get_mut(v.cockpit_spawned.root) {
        tf.translation = Vec3::new(j.pos.x as f32, j.pos.y as f32, j.pos.z as f32);
        tf.rotation = Quat::from_xyzw(j.q.x as f32, j.q.y as f32, j.q.z as f32, j.q.w as f32);
        *vis = if inside { Visibility::Inherited } else { Visibility::Hidden };
    }
    if !inside {
        return;
    }
    v.cockpit_dt += dt;
    if v.cockpit_dt < 1.0 / 60.0 {
        return;
    }
    let step = std::mem::take(&mut v.cockpit_dt);
    let mut zone = ground.0.lock().expect("ground");
    let hud = g.host.with_play(&mut zone, |jp, w| jp.hud_state(w, None));
    drop(zone);
    let jp = &g.host.craft.jp;
    let panel = panel_of(&hud);
    let ctl = JetControls {
        pitch: jp.ctl.pitch,
        roll: jp.ctl.roll,
        yaw: jp.ctl.yaw,
        throttle: Some([
            jp.ctl.throttle.first().copied().unwrap_or(0.0),
            jp.ctl.throttle.get(1).copied().unwrap_or(0.0),
        ]),
        brake_l: jp.ctl.brake_l,
        brake_r: jp.ctl.brake_r,
    };
    // jetplay.js render: cockpit.group.visible = inCockpit
    let root = v.cockpit.model.root;
    v.cockpit.model.graph[root].visible = true;
    let dice = &mut v.dice;
    v.cockpit.update(&airframe_of(&jp.j), &ctl, step, &panel, g.host.st.now_ms, &mut || dice.next_f64());
    let t = Instant::now();
    for name in v.cockpit.redraws().to_vec() {
        let Some(tape) = v.cockpit.draw_canvas(&name, &draw.measure) else { continue };
        draw.redraw(crate::canvas::owner::JET, &name, tape, true, false);
        v.redrawn.0 += 1;
    }
    // the faces a worker has finished (asked above, in this frame or an earlier one)
    for (name, image) in draw.redrawn(crate::canvas::owner::JET) {
        v.cockpit_spawned.show_image(&draw, &mut images, &mut materials, &v.cockpit.model, &name, image);
    }
    v.redrawn.1 += t.elapsed().as_secs_f64();
    sync(&v.cockpit.model, &mut v.cockpit_spawned, &mut objects, &mut parts, &mut materials);
}

/// The automatic check's lines for the report.
pub fn summary(g: &JetGame) -> String {
    let jp = &g.host.craft.jp;
    let j = &jp.j;
    let (pitch, roll, _) = j.attitude();
    let mut s = format!(
        "jet after {:.1} s: {} ({}), x {:.1} y {:.1} z {:.1}, IAS {:.0} kt (EAS; world speed {:.1} m/s), VS {:+.1} m/s, pitch {:+.1} deg, bank {:+.1} deg, AoA {:.1} deg, gear {:.2}, flaps {}, hook {:.2}, fuel {:.0} lb; fleet stores {:.1}; last event {}\n\
         jet: lane ahead of the bow {:.0} m; simulation {:.3} ms a frame over {} frames; taken at {}\n\
         jet HUD: {}\njet weapons: {}\njet hint: {}\njet said: {}\n",
        g.clock,
        g.host.craft.status(),
        if !jp.active {
            "none out"
        } else if !jp.alive {
            "LOST"
        } else if j.on_ground {
            "on deck"
        } else {
            "flying"
        },
        j.pos.x,
        j.pos.y,
        j.pos.z,
        j.eas * KT,
        j.tas,
        j.vel.y,
        pitch.to_degrees(),
        roll.to_degrees(),
        j.alpha.to_degrees(),
        j.gear,
        ["AUTO", "HALF", "FULL"][j.flap_sel.min(2)],
        j.hook,
        j.fuel * LB,
        g.host.st.res,
        g.last_event.unwrap_or("none"),
        g.lane,
        g.sim_s * 1e3 / g.frames.max(1) as f64,
        g.frames,
        g.took_at.map_or("never".into(), |t| format!("{t:.1} s")),
        g.line,
        g.weap,
        g.hint,
        g.said.0,
    );
    s.push_str(&format!(
        "jet controls: new Hornets (Backspace) {}, ejected {}\n",
        g.renewed,
        if jp.ejected.is_some() { "yes" } else { "no" }
    ));
    if let Some(a) = &g.auto {
        let e = &a.seen;
        let t = |v: Option<f64>| v.map_or("never".to_string(), |v| format!("{v:.2} s"));
        if a.kind == Kind::Launch {
            s.push_str(&format!(
            "jet check ({:?}): the stroke began {} and ended {} ({}); at the bow: cat {:.1} m/s, IAS {:.0} kt EAS, height {:.1} m; lowest after the stroke {}\n",
            a.kind,
            t(e.shot_at),
            t(e.end_at),
            match (e.shot_at, e.end_at) {
                (Some(a), Some(b)) => format!("{:.2} s", b - a),
                _ => "-".into(),
            },
            e.end_cat_v.unwrap_or(f64::NAN),
            e.end_kt.unwrap_or(f64::NAN),
            e.end_y.unwrap_or(f64::NAN),
            e.sink.map_or("-".into(), |(y, t)| format!("{y:.1} m at {t:.1} s")),
        ));
        }
        if a.kind == Kind::Approach {
            s.push_str(&format!(
                "jet approach: {}; {}\n",
                a.verdict(jp),
                a.seen.touch.as_deref().unwrap_or("no touchdown")
            ));
        }
        let evs: Vec<String> = e
            .events
            .iter()
            .filter(|(_, n, _)| !["scrape", "airborne"].contains(n))
            .map(|(t, n, v)| format!("{t:.2} {n}{}", v.map_or(String::new(), |v| format!(" {v:.1}"))))
            .collect();
        s.push_str(&format!("jet events: {}\n", evs.join(", ")));
    }
    s.push_str(&format!("jet feed: {}\n", g.feed.join("  /  ")));
    s
}
