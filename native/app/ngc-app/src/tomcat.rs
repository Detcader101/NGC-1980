//! The F-14A in the program, flown as the game flies it: crafttomcat.js's TOMCAT (`ngc_air::crafttomcat::TomcatCraft`
//! over `ngc_air::tomcatplay::TomcatPlay`: the swing wing, the TF30s, the start, the catapult, the trap, the weapons,
//! the RIO's seat) on the program's world (tomcatworld.rs: the ground, the ALBATROSS standing still, as the HORNET's).
//! This file is the engine's side, as jet.rs is for the HORNET: the keys and the stick into the game, the game's views
//! out (the exterior model animated from the flight model as tomcatplay.js `render` does, both cockpits fed
//! `hudState`, the chase and seat cameras of tomcatplay.js `chaseCam` / `cockpitCam`, the HUD from `hudLine` /
//! `weapLine` / the hint, the sound's inputs, the effects).
//!
//! - **Taking her**: F7 from the landed helicopter or a stopped vehicle (drive.rs's hand-over) is the commander's
//!   order (`D.launch({ command: true })`: a fresh Tomcat on cat 1, engines turning; or, with one parked on deck,
//!   `crafts.control('tomcat', 0, 'command')`). Refused while the HORNET is on cat 1 (main.js `catBusy`). In her: 8 or
//!   F7 back to the catapult (stopped on deck), Y back to the UH-1H (stopped on deck or held on the cat: she parks
//!   where she is), V the seat / chase view, [ / ] the pilot's or the RIO's seat.
//! - **Her keys** (tomcatplay.js / crafttomcat.js): W / S stick forward / aft, A / D roll, Q / E rudder, Shift / Space /
//!   PgUp throttles up, Ctrl / Z / PgDn down, Period wheel brakes, Backspace held a second ejects, G gear, H hook, L
//!   flaps, O speed brakes, U canopy, N lights, I engines (shut down / the auto start), = / - wing sweep forward / aft
//!   (MAN), 0 sweep AUTO, 9 the emergency sweep handle, ' / ; trim, ` the AFCS, R / Enter missile, C weapon, B next
//!   track, Comma master arm, Insert flares, Delete chaff, F / X the gun, J HOTAS on / off. The RIO's seat has its own
//!   keys (B / Q / E hook a track, L lock, R launch, - / = the TID's range, A D W S Shift Ctrl steer the pilot). The
//!   stick, throttle, pedals and toe brakes come from hotas.rs (hotas.js's bindings).
//! - Not drawn: the parachutes (the ejected crew are followed by the chase camera, not shown), the blob shadow (the
//!   sun's shadows are drawn), the crew figures (crewfig.js: another agent's; the model's crew places are empty), the
//!   vignette for g, the cockpit's switches by click (keys only).

use crate::canvas::Draw2d;
use crate::carrier::Carrier;
use crate::drive::Active;
use crate::hotas::Hotas;
use crate::huey::{Flight, Ground, Hud};
use crate::hueyworld::HueyHost;
use crate::jetworld::Deck;
use crate::model::{ModelMaterial, Spawned, spawn_model, sync};
use crate::tomcatauto::{AutoTomcat, Kind};
use crate::tomcatworld::{TomcatHost, stores_of};
use bevy::ecs::system::SystemState;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use ngc_air::airframe::{KT, LB};
use ngc_air::playkit::JetKeys;
use ngc_air::tomcatplay::{TomcatHud, TomcatInput, TomcatPlay, Wpn};
use ngc_air::tomcatsys::{ApMode, Crank};
use ngc_audio::tomcatsound::TomcatIn;
use ngc_core::rng::Mulberry32;
use ngc_fx::{ExplodeOpts, Host};
use ngc_models_air::tomcatcockpit::{TomcatCockpit, build_tomcat_cockpit, teye};
use ngc_models_air::tomcatmodel::{Tomcat, TomcatLook, build_tomcat_model};
use ngc_models_air::tomcatupdate::{
    TcAirframe, TcCarrier, TcControls, TcEngine, TcRwr, TcSeeker, TcStart, TcSweep, TcTarget, TcTrack, TcWpt,
    TomcatPanel,
};
use ngc_war::SimZone;
use std::cell::RefCell;
use std::time::Instant;

/// tomcatplay.js `buildTomcatModel(1, { modex: 200 })`
const MODEX: u32 = 200;

/// A one-shot sound the game asked for this frame (the `sfx` / `snd` calls in tomcatplay.js).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TomcatSfx {
    CatShot,
    Thump(f64),
    Boom(f64),
    /// `snd.bang(v)`: a compressor stall
    Bang(f64),
    /// `snd.lightoff()`
    Lightoff,
    /// `snd.chime()`: a new caution lit the MASTER CAUTION
    Chime,
}

/// What sound.rs feeds tomcatsound.js's `update(o)` (`render` / `renderParked`), `sfx.seeker(...)`, `sfx.jetGun(...)`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TomcatVoice {
    pub o: TomcatIn,
    pub seeker: u32,
    pub gun: bool,
    /// a Tomcat is out (present) at all: otherwise the voice is silenced
    pub present: bool,
}

/// The TOMCAT in the program (main-thread state: the craft and its world, the views, the report).
pub struct TomcatGame {
    pub host: TomcatHost,
    pub auto: Option<AutoTomcat>,
    /// main.js `cockpitCam` for her: the seat view (V)
    pub cockpit: bool,
    /// crafttomcat.js `head`: yaw, pitch (rad)
    head: (f64, f64),
    head_arg: [f32; 2],
    chase_q: Quat,
    chase_p: Vec3,
    snap: bool,
    /// the last thing the game said and how long it still shows
    pub said: (String, f64),
    to_heli: bool,
    pub sounds: Vec<TomcatSfx>,
    pub voice: TomcatVoice,
    pub clock: f64,
    line: String,
    weap: String,
    hint: String,
    /// for the report
    pub took_at: Option<f64>,
    pub frames: u64,
    pub sim_s: f64,
    pub last_event: Option<&'static str>,
    pub feed: Vec<String>,
    pub lane: f64,
    /// the MASTER CAUTION as last seen (the chime on its rising edge)
    mc: bool,
    /// a camera shake's dice (`rnd(-0.05, 0.05)`: the program's, not the game's)
    shake_dice: Mulberry32,
    /// Ctrl+E pulls within the last two seconds (`eject_tap`), and the new Tomcats Backspace gave (the report)
    eject_taps: Vec<f64>,
    pub renewed: u32,
    /// the trimmer on the stick's roll and the pedals (trim.rs: the pitch is the game's trim), and whether the hat
    /// trims instead of looking
    pub trim: crate::trim::Trimmer,
    pub trim_hat: bool,
}

impl TomcatGame {
    /// F7 from the helicopter or a vehicle (drive.rs's hand-over): the commander's launch (refused while the HORNET is
    /// on cat 1: `fly` keeps main.js `catBusy` current for both jets). True when the player is now in her.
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
    pub fn back_to_heli(&mut self, in_her: bool, y: bool) -> Option<Active> {
        if !in_her {
            self.to_heli = false;
            return None;
        }
        (std::mem::take(&mut self.to_heli) || y).then_some(Active::Huey)
    }
    /// Backspace: a new Tomcat where this one started, on cat 1, whatever became of this one (the Huey's Backspace for
    /// the jet): the craft replaced by a fresh one and the commander's launch, as F7 gives it, in the pilot's seat.
    /// Refused while the Hornet holds cat 1; a launch that fails puts the player back in the UH-1H.
    pub fn renew(&mut self, zone: &mut SimZone) -> bool {
        if !self.host.st.cat_busy.is_empty() {
            self.said = (format!("{}  -  NO NEW TOMCAT", self.host.st.cat_busy), 2.0);
            return false;
        }
        self.host.craft = ngc_air::crafttomcat::TomcatCraft::new(crate::scale::tomcat());
        self.host.z = ngc_air::craft::Avatar::default();
        self.host.active = false;
        self.auto = None;
        self.last_event = None;
        self.eject_taps.clear();
        let ok = self.take(zone);
        if ok {
            self.renewed += 1;
            self.said = ("A NEW TOMCAT ON CAT 1  -  THROTTLES TO MIL (OR ZONE 5) TO LAUNCH".into(), 3.0);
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
            info!("tomcat: feed ({kind}): {t}");
            self.feed.push(t);
        }
        if let Some(s) = said {
            self.said = s;
        }
    }
}

/// The models: the exterior (`buildTomcatModel(1, { modex: 200 })`) and both cockpits (`buildTomcatCockpit()`).
#[derive(Resource)]
pub struct TomcatVisual {
    tomcat: Tomcat,
    spawned: Spawned,
    cockpit: TomcatCockpit,
    cockpit_spawned: Spawned,
    cockpit_dt: f64,
    /// the cockpit's `Math.random` (the pedal shaker, the CRTs' flicker, the DDD's clutter)
    dice: Mulberry32,
    /// canvas faces redrawn, and the time spent on them (s)
    pub redrawn: (usize, f64),
    shown: bool,
    /// tomcatplay.js `crewMeshes`: the exterior's crew, seats, glareshield and RIO panel (hidden from the seat), with
    /// whether each is one of the four the parked jet keeps (`glareshield`, `rioPanel`, `seatBack`, `headbox`) and
    /// one of the three an ejection leaves (`glareshield`, `rioPanel`, `seatBack`)
    crew: Vec<(ngc_core::three::ObjId, bool, bool)>,
}

#[derive(Component)]
pub struct TomcatBody;
#[derive(Component)]
pub struct TomcatCockpitRoot;

/// Startup, after jet.rs's: with `--tomcat` (or one of her checks) she is built now and the player put on cat 1.
/// Otherwise nothing is built until F7 is first pressed (`on_demand`): her two models and both cockpits are several
/// thousand entities, which cost every frame 0.16 ms in the engine's transform and visibility passes while hidden.
pub fn init(world: &mut World) {
    let args = world.resource::<crate::Args>();
    if args.tomcat || args.autotomcat || args.tomcatland || args.rio {
        build(world);
    }
}

/// Update, before drive.rs reads the keys: the first F7 builds her (about half a second, once), so that the same
/// frame's hand-over finds her.
pub fn on_demand(world: &mut World) {
    if world.get_non_send::<TomcatGame>().is_some() {
        return;
    }
    // (controls: the action, whatever its key, and the test menu's entry)
    if !world.get_resource::<crate::binds::Ctl>().is_some_and(|c| c.pressed(crate::binds::Act::CraftTomcat)) {
        return;
    }
    // (not for an F7 that drive.rs is about to refuse: half a second's pause in a flying Huey for "LAND FIRST")
    let flying = world.get_resource::<Active>().is_some_and(|a| *a == Active::Huey)
        && world.get_resource::<Flight>().is_some_and(|f| !f.sim.landed);
    if !flying {
        build(world);
    }
}

/// The Tomcat's models (hidden until she is out) and her world on the ALBATROSS where carrier.rs put her;
/// `--tomcat` puts the player on cat 1 at once, `--autotomcat` / `--tomcatland` add the checks.
fn build(world: &mut World) {
    let args = world.resource::<crate::Args>().clone();
    if args.bare || !world.contains_resource::<Active>() {
        return;
    }
    let Some(deck) = world.get_resource::<Carrier>().map(|c| Deck::new(c.at, c.ship())) else { return };
    let t0 = Instant::now();
    let (tomcat, cockpit) = {
        let draw = world.resource::<Draw2d>();
        let mut tomcat = build_tomcat_model(MODEX);
        let pictures = draw.textures(&tomcat.canvas_names(), |n, m| tomcat.draw_canvas(n, m));
        tomcat.model.textures.extend(pictures);
        let mut cockpit = build_tomcat_cockpit();
        for name in cockpit.canvas_names() {
            if let Some(tape) = cockpit.draw_canvas(&name, &draw.measure) {
                cockpit.model.textures.push(draw.texture(&name, &tape, true, false));
            }
        }
        // lit through the canopy: the interior's materials are marked for the look (look.rs INTERIOR)
        for m in &mut cockpit.model.materials {
            m.patches.push(crate::look::INTERIOR.to_string());
        }
        (tomcat, cockpit)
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
            warn!("tomcat: the model's resources are missing: no Tomcat");
            return;
        };
        let crew = crew_meshes(&tomcat);
        let spawned = spawn_model(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &tomcat.model,
            (TomcatBody, Transform::default()),
        );
        let cockpit_spawned = spawn_model(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &cockpit.model,
            (TomcatCockpitRoot, Transform::default()),
        );
        info!(
            "tomcat: modex {MODEX}: {} objects, {} mesh parts, {} triangles; cockpits {} objects, {} canvases; built in {build_ms:.0} ms",
            spawned.by_obj.len(),
            spawned.meshes,
            spawned.triangles,
            cockpit_spawned.by_obj.len(),
            cockpit.canvases.len()
        );
        commands.insert_resource(TomcatVisual {
            tomcat,
            spawned,
            cockpit,
            cockpit_spawned,
            cockpit_dt: 0.0,
            dice: Mulberry32::new(0x1980_f14a),
            redrawn: (0, 0.0),
            // (hidden on the first frame: none is out yet)
            shown: true,
            crew,
        });
        state.apply(world);
    }
    let res = world.get_non_send::<HueyHost>().map_or(crate::hueyworld::RES_START, |h| h.st.res);
    let mut game = TomcatGame {
        host: TomcatHost::new(deck, 1981, res),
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
        voice: TomcatVoice::default(),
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
        mc: false,
        shake_dice: Mulberry32::new(0x0f14),
        eject_taps: Vec::new(),
        renewed: 0,
        trim: crate::trim::Trimmer::default(),
        trim_hat: false,
    };
    {
        let ground = world.resource::<Ground>();
        let mut zone = ground.0.lock().expect("ground");
        game.lane = game.host.deck.lane_clear(&mut zone, game.host.deck.yaw);
        // The HORNET may be on cat 1 already (`--jet` with `--tomcat`, or F6 before the first F7, which builds
        // her in the frame of that key press: drive.rs takes her before `fly` has read the other jet's line once):
        // main.js `catBusy` refuses her then. Found by a scripted run (`--press 300:F6,700:KeyY,1000:F7`): without
        // this the two jets stood in one another on the catapult.
        if let Some(j) = world.get_non_send::<crate::jet::JetGame>() {
            let p = &j.host.craft.park;
            game.host.st.cat_busy = crate::tomcatworld::cat_busy_line(
                "HORNET",
                j.host.present(),
                j.host.craft.jp.j.cat.is_some(),
                p.on && p.cat == Some(true),
            );
        }
        if args.tomcat {
            let ok = game.take(&mut zone);
            info!("tomcat: --tomcat: in the Tomcat on cat 1: {ok}; {}", game.said.0);
            if ok && args.rio {
                let rio = game.host.set_seat(&mut zone, 1);
                info!("tomcat: --rio: in the back seat: {rio}");
            }
            if ok && args.tomcatland {
                // the approach check: 1.5 km astern on the glide slope, on speed, gear / flaps / hook from the keys
                let (x, z, yaw, y) = AutoTomcat::approach_start(game.host.deck.carrier(), 1500.0);
                game.host.craft.tp.place(x, 0.0, z, yaw, true, true, 42.0, y - ngc_air::crafttomcat::H0);
                game.host.craft.tp.thr = 0.7;
                game.snap = true;
                game.auto = Some(AutoTomcat::new(Kind::Approach));
            } else if ok && args.autotomcat {
                game.auto = Some(AutoTomcat::new(Kind::Launch));
            }
        }
    }
    // the launch took her tanks from the fleet's stores, which the helicopter keeps (`fly` copies them in each frame)
    if let Some(mut h) = world.get_non_send_mut::<HueyHost>() {
        h.st.res = game.host.st.res;
    }
    if game.host.active {
        world.insert_resource(Active::Tomcat);
        if let Some(mut f) = world.get_resource_mut::<Flight>() {
            // the parked helicopter is seen from outside
            f.chase = true;
        }
    }
    world.insert_non_send(game);
}

/// main.js's ground as the effects ask for it (the wreck's explosion, the flashes), on the zone the frame holds (as jet.rs's).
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

/// One frame: the keys between frames, the HOTAS, the check's pilot, the craft's frame (`update` while the player is
/// in her, else `idle`; then `afterWar`), what the game asked (messages, effects, sounds, the view, the way back to the
/// helicopter), the camera and the HUD.
#[allow(clippy::too_many_arguments)]
pub fn fly(
    time: Res<Time>,
    ctl: Res<crate::binds::Ctl>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    ground: Res<Ground>,
    active: Option<Res<Active>>,
    games: (Option<NonSendMut<TomcatGame>>, Option<NonSendMut<crate::jet::JetGame>>),
    huey: Option<NonSendMut<HueyHost>>,
    carrier: Option<Res<Carrier>>,
    flight: Option<ResMut<Flight>>,
    hotas: Res<Hotas>,
    mut cam: Single<(&mut Transform, &mut Projection), crate::MainCam>,
    hud: Option<Single<&mut Text, With<Hud>>>,
    effects: Option<ResMut<crate::fxdraw::Effects>>,
    mut dice: Local<Option<Mulberry32>>,
) {
    let (game, jet) = games;
    let (Some(mut game), Some(active)) = (game, active) else { return };
    let g = &mut *game;
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    g.clock += dt;
    let in_her = *active == Active::Tomcat;
    g.host.active = in_her;
    if let Some(c) = &carrier {
        g.host.deck.refresh(c.ship());
    }
    // the fleet's stores are the helicopter's too (main.js `G.res`)
    let mut huey = huey;
    if let Some(h) = &huey {
        g.host.st.res = h.st.res;
    }
    // cat 1 is one catapult for both jets (main.js `catBusy`): each reads the other's line
    if let Some(mut j) = jet {
        g.host.st.cat_busy = {
            let jp = &j.host.craft.jp;
            let p = &j.host.craft.park;
            crate::tomcatworld::cat_busy_line(
                "HORNET",
                j.host.present(),
                jp.j.cat.is_some(),
                p.on && p.cat == Some(true),
            )
        };
        j.host.st.cat_busy = g.host.cat_line();
    }
    // none out and the player elsewhere: nothing to fly, hear or show (F7 is drive.rs's)
    if !in_her && !g.host.present() {
        g.sounds.clear();
        g.voice = TomcatVoice::default();
        return;
    }
    let mut zone = ground.0.lock().expect("ground");

    // ---- the actions between frames (binds.rs): the program's own (the view, the seat, a new Tomcat, the ejection,
    // the DCS functions the game has only as toggles or clicks), and the game's key codes for the rest (Y and F1 - F7
    // are drive.rs's)
    use crate::binds::Act as A;
    let mut edges: Vec<String> = Vec::new();
    let mut seat_to: Option<usize> = None;
    let (mut renew, mut eject) = (false, false);
    if in_her {
        if ctl.pressed(A::View) {
            g.cockpit = !g.cockpit;
            if !g.cockpit {
                g.snap = true;
            }
        }
        // main.js `crafts.cycleSeat(+-1)`: two seats, either action changes
        if ctl.pressed(A::SeatNext) || ctl.pressed(A::SeatPrev) {
            seat_to = Some(1 - g.host.craft.tp.seat.min(1));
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
        let a = &g.host.craft.tp.a;
        let mut press = |code: &str| edges.push(code.to_string());
        // the Tomcat's flaps are up or down (the game toggles)
        if (ctl.pressed(A::FlapsDown) && a.flap_sel == 0) || (ctl.pressed(A::FlapsUp) && a.flap_sel != 0) {
            press("KeyL");
        }
        let sb = g.host.craft.tp.sb_toggle == Some(true);
        if (ctl.pressed(A::SpeedBrakeOut) && !sb) || (ctl.pressed(A::SpeedBrakeIn) && sb) {
            press("KeyO");
        }
        if ctl.pressed(A::EngineCut) && a.eng.iter().any(|e| e.run || e.start > 0.0) {
            press("KeyI");
        }
        let tp = &mut g.host.craft.tp;
        if ctl.pressed(A::ThrIdle) {
            (tp.thr, tp.thr_src) = (0.0, ngc_air::jetplay::ThrSrc::Kb);
        }
        if ctl.pressed(A::TrimReset) {
            // tomcatplay.js launch(): the take-off trim
            tp.a.trim = Some(0.02);
        }
        if ctl.pressed(A::ParkBrake) {
            g.host.with_play(&mut zone, |tp, w| tp.cmd(w, "pbrake"));
        }
    }
    if renew {
        g.renew(&mut zone);
    }
    if eject {
        // the handle pulled: the game's click on it twice (`P.cmd('eject')`: armed, then out)
        g.host.with_play(&mut zone, |tp, w| {
            tp.cmd(w, "eject");
            tp.cmd(w, "eject");
        });
    }
    if let Some(i) = seat_to {
        if g.host.set_seat(&mut zone, i) {
            g.said = (format!("TOMCAT  -  {}", if i == 1 { "RIO" } else { "PILOT" }), 1.2);
            g.head = (0.0, 0.0);
        } else {
            g.drain_said();
        }
    }
    let held_ref = ctl.codes_held_ref();
    let mut input = TomcatInput { now: g.host.st.now_ms + dt * 1000.0, ..TomcatInput::default() };
    if in_her {
        input.keys = JetKeys::from_codes(&held_ref);
        input.fire = ctl.held(A::Fire);
        // the check flies without the hardware (a lever someone moves cannot take the throttles)
        if g.auto.is_none() {
            input.hotas = ctl.st.clone();
            crate::jet::jet_hands(&mut input.hotas, &ctl, &mut g.trim, g.trim_hat, true, dt);
        }
    }
    if in_her && let Some(a) = &mut g.auto {
        let ai = a.step(&g.host.craft.tp, g.host.deck.carrier(), dt);
        input.keys = ai.keys;
        input.autopilot = ai.autopilot;
        edges.extend(ai.presses.iter().map(|s| s.to_string()));
    }
    let edge_ref: Vec<&str> = edges.iter().map(String::as_str).collect();
    let st = input.hotas.clone();

    // ---- the craft's frame
    let stepped = in_her && g.host.craft.tp.active && g.host.craft.tp.alive;
    let was_alive = g.host.craft.tp.alive;
    let t = Instant::now();
    g.host.frame(&mut zone, &edge_ref, input, dt);
    g.sim_s += t.elapsed().as_secs_f64();
    g.frames += 1;
    if let Some(h) = &mut huey {
        h.st.res = g.host.st.res;
    }

    // ---- what the game asked of the world
    g.sounds.clear();
    let tp = &g.host.craft.tp;
    if stepped {
        if let Some(a) = &mut g.auto {
            a.after(tp);
        }
        // (the flight model's events of this frame's step: a lost jet's list is stale, the update returns early)
        if tp.alive {
            for e in &tp.a.events {
                if e.e != "scrape" && e.e != "airborne" {
                    g.last_event = Some(e.e);
                    info!(
                        "tomcat: {}{} at {:.1} s{}",
                        e.e,
                        e.k.map_or(String::new(), |k| format!(" (engine {k})")),
                        g.clock,
                        e.val.map_or(String::new(), |v| format!(" ({v:.2})"))
                    );
                }
                match e.e {
                    "catshot" => g.sounds.push(TomcatSfx::CatShot),
                    "trap" => g.sounds.push(TomcatSfx::Thump(1.0)),
                    "touchdown" => g.sounds.push(TomcatSfx::Thump(0.6)),
                    "hardland" => g.sounds.push(TomcatSfx::Boom(0.4)),
                    "lightoff" => g.sounds.push(TomcatSfx::Lightoff),
                    "compstall" => g.sounds.push(TomcatSfx::Bang(1.0)),
                    _ => {}
                }
            }
        }
        if was_alive && !tp.alive {
            // lose(): sfx.boom(1.5)
            g.sounds.push(TomcatSfx::Boom(1.5));
        }
        if tp.master_caution && !g.mc {
            g.sounds.push(TomcatSfx::Chime);
        }
    }
    g.mc = tp.master_caution;
    let out = &mut g.host.st.out;
    if std::mem::take(&mut out.ejected) {
        // tomcatplay.js eject(): P.view = 'chase', sfx.boom(0.6)
        g.sounds.push(TomcatSfx::Boom(0.6));
        g.cockpit = false;
        g.snap = true;
    }
    if std::mem::take(&mut out.toggle_view) {
        // crafttomcat.js toggleView: cockpitCam = !cockpitCam; if (!cockpitCam) TP.snapChase()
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
        info!("tomcat: toHeli: {msg}");
        g.to_heli = true;
        if let Some(mut f) = flight {
            f.said = ("BACK IN THE UH-1H  -  F7: A NEW TOMCAT ON CAT 1".into(), 3.0);
        }
    }
    g.drain_said();
    if std::mem::take(&mut g.host.craft.look_reset) {
        g.head = (0.0, 0.0);
        g.snap = true;
    }
    // the effects (the catapult's steam, the touchdown's dust, the vapour, the TF30s' smoke, the flashes, the wreck)
    if let Some(mut fx) = effects
        && !fx_list.is_empty()
    {
        let d = dice.get_or_insert_with(|| Mulberry32::new(0x1980_f14a));
        apply_fx(&fx_list, &mut fx.fx, d, &mut zone);
    }

    // ---- the sound's inputs (tomcatplay.js render / renderParked)
    let tp = &g.host.craft.tp;
    let a = &tp.a;
    let present = tp.active && tp.alive;
    let ab = |k: usize| a.eng[k].ab.max(0.0);
    g.voice = if in_her && tp.active {
        TomcatVoice {
            o: TomcatIn {
                n: [a.eng[0].n, a.eng[1].n],
                ab: [ab(0), ab(1)],
                tas: a.tas,
                inside: g.cockpit && tp.ejected.is_none(),
                canopy: a.canopy,
                on: if tp.alive && tp.ejected.is_none() { 1.0 } else { 0.0 },
                start: [
                    a.eng[0].start > 0.0 || tp.ss.cranking[0].is_some(),
                    a.eng[1].start > 0.0 || tp.ss.cranking[1].is_some(),
                ],
                stalled: [a.eng[0].stalled == Some(true), a.eng[1].stalled == Some(true)],
                shaker: tp.shaker,
                low_alt: tp.alt_tone == Some(true),
                fire: tp.d.fire[0] || tp.d.fire[1],
                rwr: if tp.rwr_launch {
                    2
                } else if tp.rwr.iter().any(|t| t.lock) {
                    1
                } else {
                    0
                },
                cart: tp.ss.ext && !a.eng.iter().all(|e| e.run),
            },
            seeker: seeker_mode(tp),
            gun: tp.firing,
            present,
        }
    } else {
        // crafttomcat.js render for a jet not flown: heard by distance within 160 m (320 with the wingman's crew)
        let c = cam.0.translation;
        let d = Vec3::new(a.pos.x as f32, a.pos.y as f32, a.pos.z as f32).distance(c) as f64;
        let wing = g.host.craft.wing.is_some();
        let vol = (1.0 - d / if wing { 320.0 } else { 160.0 }).max(0.0)
            * if a.eng[0].n > 0.05 || a.eng[1].n > 0.05 { 1.0 } else { 0.0 };
        TomcatVoice {
            o: TomcatIn {
                n: [a.eng[0].n, a.eng[1].n],
                ab: [ab(0), ab(1)],
                tas: if wing { a.tas } else { 0.0 },
                canopy: if wing { 0.0 } else { 1.0 },
                on: vol,
                ..TomcatIn::default()
            },
            present,
            ..TomcatVoice::default()
        }
    };

    if !in_her {
        return;
    }
    // ---- the camera (crafttomcat.js `D.camera`: tomcatplay.js cockpitCam / chaseCam)
    let (tf, proj) = &mut *cam;
    let ck = g.cockpit && tp.alive && tp.ejected.is_none();
    if let Projection::Perspective(p) = &mut **proj {
        // one field of view for every seat and chase view (the settings', testui.rs; main.js: 70 in the seat, 62 for
        // the chase camera)
        p.fov = crate::testui::fov().to_radians();
    }
    let aq = Quat::from_xyzw(a.q.x as f32, a.q.y as f32, a.q.z as f32, a.q.w as f32);
    let apos = Vec3::new(a.pos.x as f32, a.pos.y as f32, a.pos.z as f32);
    if ck {
        // the POV hat looks round the cockpit (unless the bindings say it does not), or the head re-centres; the
        // right mouse button looks too (the JS's pointer-locked free look)
        let hat = !g.trim_hat && st.actions.is_none_or(|x| x.lookhat != Some(false));
        let (hx, hy) = (st.hat_x.unwrap_or(0.0), st.hat_y.unwrap_or(0.0));
        if hat && (hx != 0.0 || hy != 0.0) {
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
        // tomcatplay.js cockpitCam: the seat's eye in the airframe, g sag, buffet, the cat / trap jolt; checking six
        // the head turns about the neck and the body leans out past the headbox
        let [down, right] = g.head_arg;
        let yaw = g.head.0 - right as f64;
        let sag = ((a.nz - 1.0) * 0.012).clamp(-0.03, 0.08);
        let sh = tp.shake * 0.006;
        let mut r = |s: f64| s * (g.shake_dice.next_f64() * 2.0 - 1.0);
        let e = teye()[tp.seat.min(1)];
        let sign = js_sign(yaw);
        let lean = ((yaw.abs() - 0.9) / 1.4).clamp(0.0, 1.0);
        let eye = Vec3::new(
            (e.x + r(sh) - sign * 0.27 * lean) as f32,
            (e.y - sag + r(sh) + 0.07 * lean) as f32,
            (e.z + tp.kick * 0.06 + 0.38 * ((yaw.abs() - 1.6) / 0.9).clamp(0.0, 1.0)) as f32,
        );
        tf.translation = apos + aq * eye;
        let pitch = if tp.seat == 1 { -0.3 } else { -0.14 } + g.head.1 - down as f64;
        let yaw = yaw + sign * 0.6 * (yaw.abs() - 1.9).max(0.0);
        tf.rotation = aq * Quat::from_euler(EulerRot::YXZ, yaw as f32, pitch as f32, 0.0);
    } else {
        // tomcatplay.js chaseCam: behind and above, lagging the jet's attitude a little; the crew under their
        // canopies after an ejection
        let target = match (&tp.ejected, tp.eject_pos()) {
            (Some(e), Some(p)) if e.t > 0.8 => Vec3::new(p.x as f32, p.y as f32, p.z as f32),
            _ => apos,
        };
        if g.snap {
            g.snap = false;
            g.chase_q = aq;
            g.chase_p = aq * Vec3::new(0.0, 6.5, 32.0) + apos;
        }
        let k = if tp.ejected.is_some() { 1.0 } else { 4.0 };
        g.chase_q = g.chase_q.slerp(aq, (1.0 - (-k * dt).exp()) as f32);
        let want = g.chase_q * Vec3::new(0.0, 6.5, 32.0) + target;
        g.chase_p = g.chase_p.lerp(want, (1.0 - (-9.0 * dt).exp()) as f32);
        if g.chase_p.distance(want) > 70.0 {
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
        let look = g.chase_q * Vec3::new(0.0, 1.5, -9.0) + target;
        *tf.as_mut() = Transform::from_translation(p).looking_at(look, up);
        if tp.shake > 0.05 {
            let s = (g.shake_dice.next_f64() * 0.1 - 0.05) as f32 * tp.shake as f32;
            tf.translation += Vec3::splat(s);
        }
    }

    // ---- the HUD (crafttomcat.js `D.hud`: hudLine, the hint, weapLine, the fuel)
    let src = st.source.clone().unwrap_or_default();
    let pedals = st.has_pedals;
    g.line = g.host.hud_line(&src, pedals);
    g.weap = g.host.weap_line();
    g.hint = g.host.hint(&mut zone);
    let fuel = g.host.craft.tp.a.fuel / ngc_air::tomcat::FUEL_MAX * 100.0;
    g.said.1 -= dt;
    if let Some(mut text) = hud {
        let all = format!(
            "F-14A  {}{}\n{}\n{}   FUEL {fuel:.0}%\n{}\n{}\n{}\n{}",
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

/// JS `Math.sign` (0 for 0).
fn js_sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// tomcatplay.js `update`'s seeker tone (`sfx.seeker(P.seek && P.seek.locked ? 2 : P.seek ? 1 : 0)` with the
/// Sidewinder selected in A/A, armed), else 0.
fn seeker_mode(tp: &TomcatPlay) -> u32 {
    if tp.hud_mode == "A/A" && tp.wpn == Wpn::Sw && tp.arm && tp.alive && tp.ejected.is_none() {
        match &tp.seek {
            Some(s) if s.locked => 2,
            Some(_) => 1,
            None => 0,
        }
    } else {
        0
    }
}

/// `A`: the airframe as the cockpit reads it.
fn airframe_of(tp: &TomcatPlay) -> TcAirframe {
    let a = &tp.a;
    let e = |k: usize| {
        let e = &a.eng[k];
        TcEngine { n: e.n, egt: e.egt, ff: e.ff, ab: e.ab, nozzle: e.nozzle, oil: e.oil }
    };
    TcAirframe {
        q: a.q,
        pos: a.pos,
        vel: a.vel,
        tas: a.tas,
        eas: a.eas,
        mach: a.mach,
        nz: a.nz,
        alpha: a.alpha,
        sweep: a.tc.as_ref().map_or(20.0, |t| t.sweep),
        flap: a.surf.flap,
        lef: a.surf.lef,
        eng: [e(0), e(1)],
        gear: a.gear,
        gear_cmd: a.gear_cmd != 0.0,
        hook_cmd: a.hook_cmd != 0.0,
        hook: a.hook,
        flap_sel: a.flap_sel != 0,
        canopy: a.canopy,
        canopy_cmd: a.canopy_cmd != 0.0,
        on_ground: a.on_ground,
        wire: a.wire.is_some(),
        trap_wire: a.trap_wire,
        cat: a.cat.map(|c| if c.stroke { "stroke" } else { "hold" }.to_string()),
        fuel: a.fuel,
    }
}

/// tomcatplay.js `hudState(hover)` as the cockpit takes it.
fn panel_of(h: &TomcatHud) -> TomcatPanel {
    TomcatPanel {
        seat: h.seat,
        power: h.power,
        ess: h.ess,
        ss: TcStart {
            thr_off: h.ss.thr_off,
            crank: match h.ss.crank {
                Crank::Off => "OFF",
                Crank::L => "L",
                Crank::R => "R",
            }
            .to_string(),
            gen_on: h.ss.gen_sw,
        },
        sas_ch: h.sas_ch,
        dump: h.dump,
        flicker: h.flicker,
        avionics: h.avionics,
        mode: h.mode.clone(),
        arm: h.arm,
        wpn: h.wpn.as_str().to_string(),
        count: h.count,
        agl: h.agl,
        bingo: h.bingo,
        tgt: h.tgt.as_ref().map(|t| TcTarget { pos: t.pos, range: t.range, lock: t.lock, shoot: t.shoot }),
        seeker: h.seeker.map(|s| TcSeeker { dir: s.dir, locked: s.locked }),
        pipper: h.pipper,
        carrier: h.carrier.map(|c| TcCarrier {
            pos: c.pos,
            dist: c.dist,
            brg: c.brg,
            icls: c.icls.map(|i| [i.gs, i.loc]),
        }),
        tracks: h
            .tracks
            .iter()
            .map(|t| TcTrack {
                n: t.n,
                brg: t.brg,
                range: t.range,
                az: t.az,
                ship: t.ship,
                vrel_hdg: t.vrel_hdg,
                vrel_spd: t.vrel_spd,
                alt: t.alt.clone(),
                name: t.name.clone(),
                hooked: t.hooked,
                locked: t.locked,
            })
            .collect(),
        lock: h.lock,
        tid_range: h.tid_range,
        wpt: h.wpt.as_ref().map(|w| TcWpt { name: w.name.clone(), brg: w.brg, dist: w.dist }),
        cautions: h.cautions.iter().map(|s| s.to_string()).collect(),
        master_caution: h.master_caution,
        fire: h.fire,
        lights: h.lights,
        pbrake: h.pbrake,
        hover: h.hover.clone(),
        sweep: TcSweep {
            mode: h.sweep.mode.to_string(),
            cmd: h.sweep.cmd,
            handle: h.sweep.handle,
            thumb: h.sweep.thumb,
        },
        afcs: match h.afcs {
            ApMode::Off => "OFF",
            ApMode::Att => "ATT",
            ApMode::Alt => "ALT",
        }
        .to_string(),
        hsd_mode: h.hsd_mode.to_string(),
        gmax: Some(h.gmax),
        gmin: Some(h.gmin),
        rwr: h
            .rwr
            .iter()
            .map(|r| TcRwr { brg: r.brg, r: r.r, sym: r.sym.clone(), lock: r.lock, launch: r.launch })
            .collect(),
        rwr_launch: h.rwr_launch,
        cm: Some([h.cm.0, h.cm.1]),
        wheels: h.wheels,
        alt_low: h.alt_low,
        shaker: h.shaker,
        stall_cue: h.stall_cue.map(str::to_string),
        stby_off: h.stby_off,
        cmd_sel: None,
    }
}

/// The wall clock both cockpit clocks show (`new Date()`): hours, minutes, seconds (UTC: the program reads no time
/// zone).
fn wall_clock() -> [f64; 3] {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) % 86_400;
    [(s / 3600) as f64, (s / 60 % 60) as f64, (s % 60) as f64]
}

/// tomcatplay.js `render` / `renderParked`: the model at the jet's pose with its moving parts (`animate(A, dt, time,
/// inside)`), the outer shell hidden from the seat, the canopy gone after an ejection, the cockpit fed `hudState`
/// while the player looks out of it, the redrawn faces put back; the wing tips for the vapour (`wingTipWorld`).
#[allow(clippy::too_many_arguments)]
pub fn animate(
    time: Res<Time>,
    game: Option<NonSendMut<TomcatGame>>,
    active: Option<Res<Active>>,
    visual: Option<ResMut<TomcatVisual>>,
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
    let in_her = active.is_some_and(|a| *a == Active::Tomcat);
    let tp = &g.host.craft.tp;
    let a = &tp.a;
    let show = tp.active && tp.alive;
    let inside = in_her && show && g.cockpit && tp.ejected.is_none();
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
        let md = &mut v.tomcat.model;
        let root = md.root;
        md.graph[root].position = a.pos;
        md.graph[root].set_quaternion(a.q);
        md.graph.update_matrix_world(root, false);
    }
    let n = |k: usize| a.eng[k];
    let look = TomcatLook {
        stab: a.surf.stab,
        ail: a.surf.ail,
        rud: a.surf.rud,
        flap: a.surf.flap,
        lef: a.surf.lef,
        brake: a.surf.brake,
        sweep: a.tc.as_ref().map_or(20.0, |t| t.sweep),
        on_ground: a.on_ground,
        wow: Some(a.wow),
        eas: a.eas,
        vane: a.tc.as_ref().map_or(0.0, |t| t.vane),
        canopy: if tp.ejected.is_some() { 1.0 } else { a.canopy },
        gear: a.gear,
        steer: a.steer,
        launch_bar: a.launch_bar,
        hook: a.hook,
        n: [n(0).n, n(1).n],
        nozzle: [n(0).nozzle, n(1).nozzle],
        ab: [n(0).ab, n(1).ab],
        lights: tp.lights,
        stores: Some(stores_of(a)),
    };
    v.tomcat.animate(&look, dt, g.clock, inside);
    if tp.ejected.is_some() {
        // the canopy went with the seats
        let c = v.tomcat.canopy;
        v.tomcat.model.graph[c].visible = false;
    }
    // the crew meshes: flown (`render`) hidden from the seat, after an ejection only the glareshield, the RIO's panel
    // and the seat backs; parked (`renderParked`) the four that stay with an empty jet, all with the wingman's crew
    let ejected = tp.ejected.is_some();
    let flown = in_her;
    let wing = g.host.craft.wing.is_some();
    for &(o, parked_keeps, eject_keeps) in &v.crew {
        v.tomcat.model.graph[o].visible =
            if flown { !inside && !(ejected && !eject_keeps) } else { wing || parked_keeps };
    }
    // `ctx.wingTipWorld(s)`: the tips where the model is drawn now (read by the next frame's vapour)
    let tip = |s: f64| v.tomcat.wing_tip_local(s).apply_quaternion(a.q).add(a.pos);
    g.host.st.tips = [tip(-1.0), tip(1.0)];
    sync(&v.tomcat.model, &mut v.spawned, &mut objects, &mut parts, &mut materials);

    // the cockpits: at the jet's pose, shown from inside, fed hudState()
    if let Ok((mut tf, mut vis)) = objects.get_mut(v.cockpit_spawned.root) {
        tf.translation = Vec3::new(a.pos.x as f32, a.pos.y as f32, a.pos.z as f32);
        tf.rotation = Quat::from_xyzw(a.q.x as f32, a.q.y as f32, a.q.z as f32, a.q.w as f32);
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
    let hud = g.host.with_play(&mut zone, |tp, w| tp.hud_state(w, None));
    drop(zone);
    let tp = &g.host.craft.tp;
    let panel = panel_of(&hud);
    let ctl = TcControls {
        pitch: tp.ctl.pitch,
        roll: tp.ctl.roll,
        yaw: tp.ctl.yaw,
        throttle: Some([
            tp.ctl.throttle.first().copied().unwrap_or(0.0),
            tp.ctl.throttle.get(1).copied().unwrap_or(0.0),
        ]),
        brake_l: tp.ctl.brake_l,
        brake_r: tp.ctl.brake_r,
    };
    // tomcatplay.js render: cockpit.group.visible = inCockpit
    let root = v.cockpit.model.root;
    v.cockpit.model.graph[root].visible = true;
    v.cockpit.panel.clock = wall_clock();
    let dice = &mut v.dice;
    v.cockpit.update(&airframe_of(tp), &ctl, step, &panel, g.host.st.now_ms, &mut || dice.next_f64());
    let t = Instant::now();
    for name in v.cockpit.redraws().to_vec() {
        let Some(tape) = v.cockpit.draw_canvas(&name, &draw.measure) else { continue };
        draw.redraw(crate::canvas::owner::TOMCAT, &name, tape, true, false);
        v.redrawn.0 += 1;
    }
    // the faces a worker has finished (asked above, in this frame or an earlier one)
    for (name, image) in draw.redrawn(crate::canvas::owner::TOMCAT) {
        v.cockpit_spawned.show_image(&draw, &mut images, &mut materials, &v.cockpit.model, &name, image);
    }
    v.redrawn.1 += t.elapsed().as_secs_f64();
    sync(&v.cockpit.model, &mut v.cockpit_spawned, &mut objects, &mut parts, &mut materials);
}

/// The automatic check's lines for the report.
pub fn summary(g: &TomcatGame) -> String {
    let tp = &g.host.craft.tp;
    let a = &tp.a;
    let (pitch, roll, _) = a.attitude();
    let mut s = format!(
        "tomcat after {:.1} s: {} ({}), seat {}, x {:.1} y {:.1} z {:.1}, IAS {:.0} kt (EAS; world speed {:.1} m/s), M{:.2}, VS {:+.1} m/s, pitch {:+.1} deg, bank {:+.1} deg, AoA {:.1} units, sweep {:.1} deg ({}), gear {:.2}, flaps {}, hook {:.2}, RPM {:.0}/{:.0}, fuel {:.0} lb; fleet stores {:.1}; last event {}\n\
         tomcat: lane ahead of the bow {:.0} m; simulation {:.3} ms a frame over {} frames; taken at {}\n\
         tomcat HUD: {}\ntomcat weapons: {}\ntomcat hint: {}\ntomcat said: {}\n",
        g.clock,
        g.host.craft.status(),
        if !tp.active {
            "none out"
        } else if !tp.alive {
            "LOST"
        } else if a.on_ground {
            "on deck"
        } else {
            "flying"
        },
        if tp.seat == 1 { "RIO" } else { "pilot" },
        a.pos.x,
        a.pos.y,
        a.pos.z,
        a.eas * KT,
        a.tas,
        a.mach,
        a.vel.y,
        pitch.to_degrees(),
        roll.to_degrees(),
        a.alpha.to_degrees() * 1.43,
        a.tc.as_ref().map_or(20.0, |t| t.sweep),
        tp.sweep.mode.as_str(),
        a.gear,
        if a.flap_sel != 0 { "DN" } else { "UP" },
        a.hook,
        a.eng[0].n * 100.0,
        a.eng[1].n * 100.0,
        a.fuel * LB,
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
        "tomcat controls: new Tomcats (Backspace) {}, ejected {}\n",
        g.renewed,
        if tp.ejected.is_some() { "yes" } else { "no" }
    ));
    if let Some(au) = &g.auto {
        let e = &au.seen;
        let t = |v: Option<f64>| v.map_or("never".to_string(), |v| format!("{v:.2} s"));
        if au.kind == Kind::Launch {
            s.push_str(&format!(
                "tomcat check ({:?}): the stroke began {} and ended {} ({}); at the bow: cat {:.1} m/s, IAS {:.0} kt EAS, height {:.1} m; lowest after the stroke {}; wing sweep in flight {}, past 40 deg {}\n",
                au.kind,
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
                e.sweep.map_or("-".into(), |(lo, hi)| format!("{lo:.1} .. {hi:.1} deg")),
                t(e.swept_at),
            ));
        }
        if au.kind == Kind::Approach {
            s.push_str(&format!(
                "tomcat approach: {}; {}\n",
                au.verdict(tp),
                au.seen.touch.as_deref().unwrap_or("no touchdown")
            ));
        }
        let evs: Vec<String> = e
            .events
            .iter()
            .filter(|(_, n, _)| !["scrape", "airborne"].contains(n))
            .map(|(t, n, v)| format!("{t:.2} {n}{}", v.map_or(String::new(), |v| format!(" {v:.1}"))))
            .collect();
        s.push_str(&format!("tomcat events: {}\n", evs.join(", ")));
    }
    s.push_str(&format!("tomcat feed: {}\n", g.feed.join("  /  ")));
    s
}

/// tomcatplay.js `crewMeshes`: every object of the model named `helmet`, `visor`, `torso`, `seatBack`, `headbox`,
/// `glareshield` or `rioPanel`, with whether a parked jet keeps it and whether an ejection leaves it.
fn crew_meshes(t: &Tomcat) -> Vec<(ngc_core::three::ObjId, bool, bool)> {
    const NAMES: [&str; 7] = ["helmet", "visor", "torso", "seatBack", "headbox", "glareshield", "rioPanel"];
    let md = &t.model;
    md.graph
        .subtree(md.root)
        .into_iter()
        .filter_map(|o| {
            let n = md.graph[o].name.as_str();
            NAMES.contains(&n).then(|| {
                (
                    o,
                    ["glareshield", "rioPanel", "seatBack", "headbox"].contains(&n),
                    ["glareshield", "rioPanel", "seatBack"].contains(&n),
                )
            })
        })
        .collect()
}
