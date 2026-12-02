//! NGC-1980 native: the program. It began as the engine spike of milestone M0 (the control zone's terrain as the
//! port bakes it, a sea, a sun and an atmosphere in a window on the Windows GPU, to answer whether the cross-build /
//! run / screenshot loop works from WSL and what the engine costs a frame) and is now the game: the craft, the war,
//! the look. `--shot` is still that spike's measuring run, and every picture and timing in the findings comes from it.
//!
//!   ngc1980.exe                          fly the UH-1H: W / S and A / D cyclic, Q / E pedals, Shift / Ctrl collective,
//!                                        H stability assist, V chase / cockpit view, Backspace a new Huey on the pad
//!   ngc1980.exe --free                   free camera: WASD + mouse (hold the right button), Q / E down / up, Shift fast
//!   ngc1980.exe --shot C:\path\a.png     render, measure, save a screenshot and `a.png.txt`, exit
//!     --frames N                         frames to measure after the warm-up (default 600)
//!     --cam x,y,z,tx,ty,tz               camera position and the point it looks at (metres, game axes)
//!     --vsync / --no-vsync               vertical sync: on by default in play, off by default with --shot (so that the
//!                                        frame time is the real cost)
//!     --priority high                    the process in Windows' HIGH priority class: for measuring a frame's cost
//!                                        while builds run on the PC (tools/bench/bench.sh passes it)
//!     --sound / --mute / --volume v      the sound on, off, and its master volume (1 = as the game mixes it)
//!     --soundtest name                   play one sound scenario over and over (the sound board: sound.rs, its list in
//!                                        ngc_audio::board::LIST); NGC_SOUND=js plays the JS's sound instead of the native
//!     --autofly                          with --shot: the Huey raises its own collective and the report says where it got to
//!     --chase d,deg,h                    the chase camera: distance, angle round the helicopter (90 = its right side), height
//!     --deck                             the Huey starts on the ALBATROSS's flight deck instead of the home pad
//!     --arcade-fuel                      the Huey's fuel as the JS game burns it (25 times the engine's flow: 6 minutes
//!                                        in the hover); without it she burns at the real rate
//!     --head down,right                  with --cockpit: the pilot's head turned down and to the right (degrees)
//!     --cold                             the Huey cold and dark on the pad (main.js ?cold): I starts her
//!     --autostart                        with --shot: the one-key start (I), then the --autofly lift-off once she is ready
//!   ngc1980.exe --drive [m35|m60|m113]   start in the M151A2's (or that vehicle's) driver's seat by the pad (F1 the Huey,
//!                                        F2 - F5 the M151A2, M35A2, M60A3, M113A2)
//!     --autodrive                        with --shot: the vehicle starts its engine and drives off at full throttle (the
//!                                        M60A3 then fires one round)
//!   ngc1980.exe --jet                    start in the F/A-18A on the ALBATROSS's cat 1 (F6 from the landed Huey or a
//!                                        stopped vehicle; Y back to the Huey from her deck)
//!     --autojet                          with --shot: the launch on the throttle keys, then a climbing left turn
//!     --autoland                         with --shot: a straight-in approach from 1.5 km astern to the wires
//!   ngc1980.exe --tomcat                 start in the F-14A on the ALBATROSS's cat 1 (F7 from the landed Huey or a
//!                                        stopped vehicle; Y back to the Huey from her deck)
//!     --autotomcat                       with --shot: the launch on the throttle keys, then a climbing turn in zone 5
//!                                        while the wings sweep back
//!     --tomcatland                       with --shot: a straight-in approach from 1.5 km astern to the wires
//!     --rio                              in the F-14A's back seat (the RIO's: [ or ] changes seats)
//!   ngc1980.exe --foot                   on foot by HOME ISLAND's pad, in first person, M16A1 in hand (F8 from the landed
//!                                        Huey or a stopped vehicle; F1 - F5 within 3 m of that craft; foot.rs)
//!     --autowalk                         with --shot: walk 30 m along the road, turn, crouch, prone, stand, aim, five
//!                                        rounds, reload (with --deck: on the ALBATROSS's flight deck)
//!     --autoaim <slot>[gl]               with --shot: draw the weapon in that slot (1 - 4; "1gl": then its launcher) and
//!                                        hold its aim: the picture is that weapon's sight picture
//!     --loadout rifleman|grenadier|mg    the kit he is issued: the M16A1 and a LAW; the M16A1 with the M203; the M60
//!                                        and a pistol
//!     --sens k                           the mouse's sensitivity on foot (1 = marine.js's)
//!     --sens-ads k                       its factor down the sights (1 = marine.js's), --ads-toggle: the right button
//!                                        turns the sights on and off instead of being held
//!   ngc1980.exe --press 300:F7,900:Y     keys pressed for one frame each at those frames (F1 .. F12, a letter, a digit,
//!                                        BracketLeft, BracketRight, Space, Enter, Tab, Escape, Backspace, Home, End,
//!                                        PageUp, PageDown, the arrows): what a picture run needs to change craft or seat;
//!                                        400-700:KeyW holds a key over that span of frames
//!   ngc1980.exe --act 300:sight_down     actions pressed at those frames by their names (binds.rs DEFS ids), whatever
//!                                        their keys are bound to
//!   ngc1980.exe --hotas 300-700:hat=-1/0 a virtual HOTAS 4 (the only device read in that run) with scripted inputs:
//!                                        hat=x/y, btn=n (held), axis=n/v (-1..1; 2 the throttle, +1 its rear stop),
//!                                        sweep=n/v0/v1 (swept over the span); each line of it is in the report
//!   ngc1980.exe --war [seed]             the war (ngc-sim) held and stepped round the player (seed 4 when none is named)
//!     --warp s                           the war stepped s seconds at start (a picture then finds it in progress)
//!     --war-cam battle|close|carrier|strike  the free camera 60 m (close: 14 m) from the nearest ground fight, beside the ALBATROSS, or
//!                                        behind a strike Hornet on its run (and kept there)
//!     --mode advance|hold|skirmish|campaign  a game mode over the war (modes.rs; implies --war 4 when no war is named;
//!                                        the campaign when none is named): its zones, score, forward spawns
//!     --mode-at A                        (a test hook) put at that zone once the mode is attached: on foot in it, the
//!                                        UH-1H 300 m off facing it
//!     --mode-die s                       (a test hook) the man on foot killed at s seconds of the match
//!   --rt shadows,ao,reflections          hybrid ray tracing (rt.rs): the sun's shadow, occlusion, the sea's reflections
//!                                        by rays (on = all, off = none, show = the rays' shadow tinted; NGC_RT the same)
//!   --blur s / --sharpen s               per-object motion blur at that shutter (0.5 = 180 degrees) / sharpening after
//!                                        the anti-aliasing (0 to 1); both off by default
//!   --gputime                            the GPU's time per render pass in the report (timestamp queries)
//!   --lens s                             a lens's vignette and a trace of colour fringing (0 = off, the default)
//!   --relief s                           parallax occlusion on the built world's photographed surfaces (0 = flat)
//!   --relief-ground s                    the near ground displaced as geometry round the eye (relief.rs; 0 = flat)
//!   --dof s                              on foot, the eye's depth of field down the sights (1 = a 3 mm pupil; 0 = off)
//!   ngc1980.exe --fxtest kind[:m[:age]]  the effects without a war: one kind fired on a loop m metres (30) in front of a
//!                                        free camera (fxtest.rs: explode, bomb, impact, water, muzzle, cannon, wreck,
//!                                        trail, flak, tracer, battle, all, none); with --autofly the camera flies through

#![allow(clippy::type_complexity)] // engine queries are long types by nature

use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    camera::Exposure,
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::AccumulatedMouseMotion,
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, atmosphere::ScatteringMedium,
        light_consts::lux,
    },
    pbr::AtmosphereSettings,
    post_process::bloom::Bloom,
    prelude::*,
    render::view::screenshot::{Capturing, Screenshot, save_to_disk},
    window::{PresentMode, WindowMode, WindowResolution},
};
use ground::SceneStats;
use huey::{Flight, Ground};
use ngc_world::ISLANDS;
use std::sync::Mutex;
use std::time::Instant;

mod arenaplay; // arenaview1: the arena's session drawn and flown, its feed served, replays
mod arenatext; // arenaview1: the seat's YAML on the second monitor
/// arms1: "the" camera, the one the player sees through: every query of it filters by this, so that a second camera
/// (the telescope's picture, scope.rs) does not make them fail or pick the wrong one.
pub type MainCam = (With<Camera3d>, Without<scope::ScopeCam>);

mod bake;
mod binds;
mod canvas;
mod carrier;
mod clouds;
mod clutter;
mod crew;
mod drive;
mod flightline;
mod flora;
mod foot;
mod footauto;
mod footplayer;
mod footsound;
mod footview;
mod footworld;
mod fxdecal;
mod fxdraw;
mod fxtest;
mod ground;
mod hotas;
mod huey;
mod hueyworld;
mod jet;
mod jetauto;
mod jetworld;
mod look;
mod matlib;
mod model;
mod modes; // appmodes1
mod motorpool;
mod nature;
mod people;
mod poppath;
mod range;
mod relief;
mod reticle;
mod rt;
mod scale;
mod scope; // arms1
mod shots;
mod shotsdraw;
mod showcase; // showcase
mod soldierdraw; // soldier2: the new soldier drawn
mod soldierfoot; // soldier1: the new soldier on foot (NGC_SOLDIER=new)
mod sound;
mod steer;
mod tanks;
mod testui;
mod tomcat;
mod tomcatauto;
mod tomcatworld;
mod trees;
mod trim;
mod war;
mod warair;
mod warfire;
mod warfoot;
mod warground;
mod warland;
mod warmachines;
mod warmodel;
mod warships;
mod world;

/// Frames rendered before the measurement starts (shader compilation, first uploads).
const WARMUP: u32 = 240;

#[derive(Resource, Clone)]
struct Args {
    shot: Option<String>,
    frames: u32,
    cam: Option<[f32; 6]>,
    vsync: bool,
    /// `--no-vsync`: off in play too (it is on by default without `--shot`).
    no_vsync: bool,
    /// Fly the UH-1H (the default without `--shot`); `--free` gives the free camera instead.
    fly: bool,
    /// With `--shot`: the Huey lifts off by itself, as a check that the flight model runs in the program.
    autofly: bool,
    /// A row of the geometry kit's primitives through the model adapter, by HOME ISLAND (a check of the adapter).
    model_test: bool,
    /// Start in the cockpit view (V switches in flight).
    cockpit: bool,
    /// Terrain only: no roads, houses or air base (the engine spike's measurement).
    bare: bool,
    /// The chase camera: distance, angle round the helicopter in degrees (0 = dead astern, 90 = its right side), height.
    chase: Option<[f32; 3]>,
    /// `--head down,right` (degrees): the pilot's head turned in the seat view.
    head: [f32; 2],
    /// `--deck`: the Huey starts on the ALBATROSS's flight deck (a check of landing on her).
    deck: bool,
    /// `--arcade-fuel`: the Huey's tank empties 25 times faster than her engine burns, as in the JS game (about
    /// 6 minutes in the hover). Without it she burns at the physical rate.
    arcade_fuel: bool,
    /// A 1920 x 1080 window instead of the whole primary monitor (the default since 2026-11-13: Jay Jay asked for
    /// every run full screen on the main monitor).
    windowed: bool,
    /// `--priority high`: the process in Windows' HIGH priority class. For measuring while other work runs on the
    /// PC (the agents' builds in WSL take the cores a frame needs: frame times came out two to three times too
    /// long); a frame time taken with it on a busy PC is close to one taken on a quiet PC without it.
    priority_high: bool,
    /// The look: 0 = the plain picture (sun, sky, bloom, anti-aliasing), 1 = look.rs step 1 on top, 2 = step 2
    /// too (the ground's surface), 3 = step 3 too (the sea's surface), 4 = step 4 too (the units' surface: dust,
    /// wear, panel lines, streaks), 5 = step 5 too (the built world's surface by class), 6 = step 6 too (trees), 7 = step 7 too
    /// (texture sets on the built world), 8 = step 8 too (grass, bushes and stones round the camera), 9 = step 9 too
    /// (the ground's materials from photographs), 10 = the effects too (fxdraw.rs: the rotor's dust and spray),
    /// 11 = auto exposure too, 12 = the near grass too (clutter.rs: short grass within 26 m), 13 = the clouds too
    /// (clouds.rs), 14 = their shadows on the ground too, 15 = the light the ground throws back on units and
    /// buildings too, 16 = the clouds shading themselves too, 17 = occlusion
    /// baked into the units' models too (the default).
    look: u8,
    /// `--rt shadows` (comma-separated effects; `off`, `on`): hybrid ray tracing (rt.rs). `NGC_RT` in the
    /// environment is read when the switch is not given.
    rt: String,
    /// `--relief s`: parallax occlusion on the built world's texture sets (look.rs; 0 = off, 1 = the default).
    relief: f32,
    /// `--dof s`: the depth of field down the sights on foot (look.rs `SightFocus`; 1 = the default, 0 = off).
    dof: f32,
    /// `--relief-ground s`: the near ground displaced as geometry (relief.rs; 1 = the default, 0 = off).
    relief_ground: f32,
    /// `--blur shutter`: per-object motion blur (look.rs `post_to_camera`; 0 = off).
    blur: f32,
    /// `--gputime`: the GPU's time per pass in the report (the engine's timestamp queries).
    gputime: bool,
    /// `--sharpen s`: contrast-adaptive sharpening after the anti-aliasing (0 = off).
    sharpen: f32,
    /// `--lens s`: vignette and a trace of chromatic aberration (0 = off).
    lens: f32,
    /// Sound: `--sound` / `--mute`. Unset: on when the helicopter is flown by hand, off in a `--shot` run (the
    /// pictures are taken many times a day; nobody wants a turbine each time).
    sound: Option<bool>,
    /// `--volume v`: the master volume (linear; 1 = as the game mixes it, the default; 0 = silent).
    volume: f32,
    /// `--soundtest name`: one scenario of the sound board, played over and over.
    pub soundtest: Option<String>,
    /// `--drive`: start in the M151A2's driver's seat (drive.rs); `--autodrive` (with `--shot`): it drives off by itself.
    drive: bool,
    autodrive: bool,
    /// `--cold`: the Huey cold and dark on the pad (main.js `?cold`); `--autostart` (with `--shot`): the one-key start,
    /// then the `--autofly` lift-off once she is at flight rpm.
    cold: bool,
    autostart: bool,
    /// `--drive m35 | m60 | m113`: which vehicle (the M151A2 when none is named).
    vehicle: String,
    /// `--jet`: start in the F/A-18A on cat 1 (jet.rs); `--autojet` / `--autoland` (with `--shot`): the checks.
    jet: bool,
    autojet: bool,
    autoland: bool,
    /// `--tomcat`: start in the F-14A on cat 1 (tomcat.rs); `--autotomcat` / `--tomcatland` (with `--shot`): the checks.
    tomcat: bool,
    autotomcat: bool,
    tomcatland: bool,
    /// `--rio` (with `--tomcat`): in the RIO's seat.
    rio: bool,
    /// `--war [seed]`: the war (war.rs); `--warp s`: stepped that long at start.
    war: Option<u32>,
    warp: f64,
    /// `--fxtest kind[:metres[:age]]`: the effects without a war, on a free camera (fxtest.rs).
    fxtest: Option<String>,
    /// `--war-cam battle|carrier|strike`: the free camera put where the war is (war.rs `WarCam`).
    war_cam: Option<String>,
    /// `--foot`: start on foot (foot.rs); `--autowalk` (with `--shot`): the check; `--sens k`: the mouse on foot.
    foot: bool,
    autowalk: bool,
    /// `--autoaim <slot>[gl]` (with `--shot`): draw that weapon and hold its aim (footauto.rs).
    autoaim: Option<String>,
    /// `--loadout rifleman|grenadier|mg`: the kit the man on foot is issued (footplayer.rs).
    loadout: String,
    sens: f64,
    sens_ads: f64,
    ads_toggle: bool,
    /// `--terrain source|native`: the natural ground (ngc-world's TerrainProfile). Native by default since
    /// 2026-11-17 (the eroded ground and rebuilt ranges, seen from the pad, on foot, the village, 320 m and with the
    /// war: findings/native-terrain.md); `--terrain source` is the JS's ground.
    terrain: ngc_world::TerrainProfile,
    /// `--press frame:Key,...`: keys pressed for one frame each at those frames (`press_keys`), so that a picture
    /// run can do what only a hand on the keyboard could: `--press 300:F7,900:BracketRight`; `from-to:Key` holds the key
    /// down over that span of frames (`--press 400-700:KeyW`).
    press: Vec<(u32, u32, KeyCode)>,
    /// `--range gun:600 | rockets:1500` (with `--shot`, `NGC_ROUNDS=real`): the Huey held in a hover that far from
    /// the home pad, her sight on it, firing (range.rs, shotsdraw.rs)
    pub range: Option<String>,
    /// `--hotas from[-to]:what,...`: a virtual stick, throttle and hat for the picture run (hotas.rs `Virt`).
    hotas: Vec<(u32, u32, hotas::Virt)>,
    /// `--act frame:name,...`: actions (binds.rs `DEFS` ids) pressed at those frames, whatever their keys
    acts: Vec<(u32, usize)>,
    // ---- appmodes1: `--mode name`, `--mode-at letter`, `--mode-die s` (modes.rs)
    mode: Option<String>,
    mode_at: Option<String>,
    mode_die: Option<f64>,
    // ---- end appmodes1
    /// (arenaview1) `--arena e0`, `--arena-replay FILE` and their switches (arenaplay.rs)
    arena: arenaplay::Opts,
}

/// A key by the name bevy gives it, for `--press`: `F1` .. `F12`, a letter or `KeyA`, a digit or `Digit1`, and the
/// named keys the game binds.
fn key_named(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    const F: [KeyCode; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    const LETTERS: [KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR,
        KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<usize>().ok())
        && (1..=12).contains(&n)
    {
        return Some(F[n - 1]);
    }
    let one = name.strip_prefix("Key").or(name.strip_prefix("Digit")).unwrap_or(name);
    if one.len() == 1 {
        let c = one.as_bytes()[0].to_ascii_uppercase();
        if c.is_ascii_uppercase() {
            return Some(LETTERS[(c - b'A') as usize]);
        }
        if c.is_ascii_digit() {
            return Some(DIGITS[(c - b'0') as usize]);
        }
    }
    Some(match name {
        "BracketLeft" => BracketLeft,
        "BracketRight" => BracketRight,
        "Space" => Space,
        "Enter" => Enter,
        "Tab" => Tab,
        "Escape" => Escape,
        "Backspace" => Backspace,
        "Home" => Home,
        "End" => End,
        "PageUp" => PageUp,
        "PageDown" => PageDown,
        "ArrowUp" => ArrowUp,
        "ArrowDown" => ArrowDown,
        "ArrowLeft" => ArrowLeft,
        "ArrowRight" => ArrowRight,
        "ShiftLeft" => ShiftLeft,
        "ControlLeft" => ControlLeft,
        // every other key the bindings know (Insert, Delete, Comma, Period, Minus, Equal, Backquote, Semicolon,
        // Quote, Slash, Backslash, the right-hand modifiers, the numpad)
        _ => return binds::key_of(name),
    })
}

/// `--press`: each key down at its first frame and up after its last, after the engine has read the real keyboard.
fn press_keys(args: Res<Args>, mut keys: ResMut<ButtonInput<KeyCode>>, mut frame: Local<u32>) {
    *frame += 1;
    for (from, to, key) in &args.press {
        if *from == *frame {
            keys.press(*key);
        } else if *to + 1 == *frame {
            keys.release(*key);
        }
    }
}

/// The report's lines for the scripted inputs of a picture run: what was pressed or held, and when.
fn script_lines(a: &Args) -> String {
    let mut out = String::new();
    for (from, to, key) in &a.press {
        let when = if from == to { format!("frame {from}") } else { format!("frames {from} - {to}") };
        out += &format!("scripted key: {key:?} at {when}\n");
    }
    for (from, to, v) in &a.hotas {
        out += &format!("scripted HOTAS: {} over frames {from} - {to}\n", hotas::describe(*v));
    }
    for (at, i) in &a.acts {
        out += &format!("scripted action: {} ({}) at frame {at}\n", binds::DEFS[*i].id, binds::DEFS[*i].label);
    }
    out
}

fn parse_args() -> Args {
    let mut a = Args {
        shot: None,
        frames: 600,
        cam: None,
        vsync: false,
        no_vsync: false,
        fly: true,
        autofly: false,
        model_test: false,
        cockpit: false,
        bare: false,
        chase: None,
        head: [0.0; 2],
        deck: false,
        arcade_fuel: false,
        windowed: false,
        priority_high: false,
        look: testui::settings().look,
        // (the graphics branch's switches as merged on 2026-11-17: the depth of field while aiming is on (no cost
        // measured, 6.32 against 6.41 ms); the parallax relief on the built world (--relief 1: about +0.27 ms at
        // the motor pool) and the near ground displaced as geometry (--relief-ground 1: about +0.2 ms and nothing
        // to see on grass) are off until the benchmark shows which views have the room; the rays are off by rt.rs)
        relief: 0.0,
        dof: 1.0,
        relief_ground: 0.0,
        blur: 0.0,
        gputime: false,
        sharpen: 0.0,
        lens: 0.0,
        rt: std::env::var("NGC_RT").unwrap_or_else(|_| rt::DEFAULT.into()),
        sound: None,
        volume: testui::settings().volume,
        soundtest: None,
        drive: false,
        autodrive: false,
        cold: false,
        autostart: false,
        vehicle: "m151".into(),
        jet: false,
        autojet: false,
        autoland: false,
        tomcat: false,
        autotomcat: false,
        tomcatland: false,
        rio: false,
        press: Vec::new(),
        range: None,
        hotas: Vec::new(),
        acts: Vec::new(),
        mode: None, // appmodes1
        mode_at: None,
        mode_die: None,
        war: None,
        warp: 0.0,
        fxtest: None,
        war_cam: None,
        foot: false,
        autowalk: false,
        autoaim: None,
        loadout: "rifleman".into(),
        sens: 1.0,
        sens_ads: 1.0,
        ads_toggle: false,
        terrain: ngc_world::TerrainProfile::Native,
        arena: Default::default(), // arenaview1
    };
    // what did not parse: a picture run stops on it (a misspelt option would measure the wrong thing and say nothing)
    let mut bad: Vec<String> = Vec::new();
    let mut it = std::env::args().skip(1).peekable();
    while let Some(k) = it.next() {
        match k.as_str() {
            "--shot" => a.shot = it.next(),
            "--frames" => match it.next().and_then(|v| v.parse::<usize>().ok()) {
                // (at least one: the report takes percentiles of the frames)
                Some(n) => a.frames = n.max(1) as _,
                None => bad.push("--frames needs a number".to_string()),
            },
            "--vsync" => a.vsync = true,
            "--no-vsync" => a.no_vsync = true,
            "--free" => a.fly = false,
            "--autofly" => a.autofly = true,
            "--model-test" => a.model_test = true,
            "--cockpit" => a.cockpit = true,
            "--bare" => a.bare = true,
            "--windowed" => a.windowed = true,
            "--priority" => a.priority_high = it.next().is_some_and(|v| v == "high"),
            "--sound" => a.sound = Some(true),
            "--mute" => a.sound = Some(false),
            "--soundtest" => a.soundtest = it.next(),
            "--volume" => a.volume = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.volume),
            "--drive" => {
                a.drive = true;
                if let Some(v) = it.next_if(|v| ["m151", "m35", "m60", "m113"].contains(&v.as_str())) {
                    a.vehicle = v;
                }
            }
            "--autodrive" => a.autodrive = true,
            "--jet" => a.jet = true,
            "--autojet" => (a.jet, a.autojet) = (true, true),
            "--autoland" => (a.jet, a.autoland) = (true, true),
            "--tomcat" => a.tomcat = true,
            "--autotomcat" => (a.tomcat, a.autotomcat) = (true, true),
            "--tomcatland" => (a.tomcat, a.tomcatland) = (true, true),
            "--rio" => (a.tomcat, a.rio) = (true, true),
            "--range" => a.range = it.next(),
            "--press" => {
                for part in it.next().unwrap_or_default().split(',') {
                    let key = part.split_once(':').and_then(|(f, k)| {
                        let (a, b) = match f.trim().split_once('-') {
                            Some((a, b)) => (a.parse().ok()?, b.parse().ok()?),
                            None => {
                                let a = f.trim().parse().ok()?;
                                (a, a)
                            }
                        };
                        Some((a, b, key_named(k.trim())?))
                    });
                    match key {
                        Some(k) => a.press.push(k),
                        None => eprintln!("ngc1980: --press: not a frame[-frame]:Key pair: {part}"),
                    }
                }
            }
            "--hotas" => a.hotas = hotas::parse_script(&it.next().unwrap_or_default()),
            "--act" => {
                for part in it.next().unwrap_or_default().split(',') {
                    let act = part.split_once(':').and_then(|(f, n)| {
                        Some((f.trim().parse().ok()?, binds::DEFS.iter().position(|d| d.id == n.trim())?))
                    });
                    match act {
                        Some(x) => a.acts.push(x),
                        None => eprintln!("ngc1980: --act: not a frame:action pair (binds.rs ids): {part}"),
                    }
                }
            }
            "--cold" => a.cold = true,
            "--autostart" => (a.autostart, a.autofly) = (true, true),
            "--rt" => a.rt = it.next().unwrap_or_default(),
            "--gputime" => a.gputime = true,
            "--blur" => a.blur = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.blur),
            "--lens" => a.lens = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.lens),
            "--sharpen" => a.sharpen = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.sharpen),
            "--relief" => a.relief = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.relief),
            "--relief-ground" => a.relief_ground = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.relief_ground),
            "--dof" => a.dof = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.dof),
            "--look" => a.look = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.look),
            "--war" => a.war = Some(it.next_if(|v| v.parse::<u32>().is_ok()).and_then(|v| v.parse().ok()).unwrap_or(4)),
            "--terrain" => {
                a.terrain = it.next().and_then(|v| ngc_world::TerrainProfile::parse(&v)).unwrap_or(a.terrain)
            }
            "--warp" => a.warp = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.warp),
            "--fxtest" => (a.fxtest, a.fly) = (it.next(), false),
            "--war-cam" => (a.war_cam, a.fly) = (it.next(), false),
            // ---- appmodes1
            "--mode" => {
                a.mode = it.next().filter(|v| ngc_modes::builtin::NAMES.contains(&v.as_str()));
                if a.mode.is_none() {
                    bad.push("--mode: advance, hold, skirmish or campaign".into());
                }
                a.war = a.war.or(Some(4));
            }
            "--mode-at" => a.mode_at = it.next(),
            "--mode-die" => a.mode_die = it.next().and_then(|v| v.parse().ok()),
            // ---- end appmodes1
            "--deck" => a.deck = true,
            "--foot" => a.foot = true,
            "--autowalk" => (a.foot, a.autowalk) = (true, true),
            "--autoaim" => (a.foot, a.autoaim) = (true, it.next()),
            "--loadout" => {
                a.loadout =
                    it.next().filter(|v| matches!(v.as_str(), "rifleman" | "grenadier" | "mg")).unwrap_or(a.loadout)
            }
            "--sens" => a.sens = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.sens),
            "--sens-ads" => a.sens_ads = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.sens_ads),
            "--ads-toggle" => a.ads_toggle = true,
            "--arcade-fuel" => a.arcade_fuel = true,
            "--head" => {
                let v: Vec<f32> =
                    it.next().unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if v.len() == 2 {
                    a.head = [v[0].to_radians(), v[1].to_radians()];
                }
            }
            "--chase" => {
                let v: Vec<f32> =
                    it.next().unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if v.len() == 3 {
                    a.chase = Some([v[0], v[1].to_radians(), v[2]]);
                }
            }
            "--cam" => {
                let v: Vec<f32> =
                    it.next().unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if v.len() == 6 {
                    a.cam = Some([v[0], v[1], v[2], v[3], v[4], v[5]]);
                }
            }
            s if showcase::takes(s) => drop(it.next()), // showcase
            // arenaview1
            s if arenaplay::takes(s) => {
                if let Err(e) = arenaplay::parse(&mut a.arena, s, &mut it) {
                    bad.push(e);
                }
            }
            s if scope::takes(s) => drop(it.next()), // arms1
            other => bad.push(format!("unknown argument {other}")),
        }
    }
    for b in &bad {
        eprintln!("ngc1980: {b}");
    }
    if !bad.is_empty() && a.shot.is_some() {
        eprintln!("ngc1980: a --shot run does not start with an argument it cannot read");
        std::process::exit(2);
    }
    // play runs with vertical sync (no torn frames, no GPU at full load in a menu); a measuring run without, so that
    // the frame time is the real cost. `--vsync` forces it on, `--no-vsync` off; the settings' switch (testui.rs, on
    // by default) turns it off in play.
    if a.shot.is_none() && !a.no_vsync && testui::settings().vsync {
        a.vsync = true;
    }
    // a screenshot run is the terrain measurement unless it asks for the helicopter
    if a.shot.is_some() && !a.autofly {
        a.fly = false;
    }
    // the jeep is entered from the helicopter's world (its HUD, its sound)
    if a.drive || a.autodrive || a.jet || a.tomcat || a.foot {
        a.fly = true;
    }
    // scripted keys are pressed in the game, from the Huey on her pad
    if !a.press.is_empty() || !a.hotas.is_empty() || !a.acts.is_empty() || a.range.is_some() {
        a.fly = true;
    }
    // arenaview1: the arena draws the Huey's session; a person flies it from the seat (ARENA.md F4), a replay is
    // watched from the chase camera first
    if a.arena.on() {
        a.fly = true;
        if a.arena.replay.is_none() && a.chase.is_none() {
            a.cockpit = true;
        }
    }
    a
}

/// `--priority high` (see `Args::priority_high`).
#[cfg(windows)]
fn raise_priority() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn SetPriorityClass(process: *mut core::ffi::c_void, class: u32) -> i32;
    }
    const HIGH_PRIORITY_CLASS: u32 = 0x80;
    // SAFETY: two calls of kernel32 with the process's own pseudo-handle, which is always valid.
    let ok = unsafe { SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS) };
    if ok == 0 {
        eprintln!("ngc1980: --priority high: Windows refused");
    }
}
#[cfg(not(windows))]
fn raise_priority() {}

fn main() {
    let args = parse_args();
    if args.priority_high {
        raise_priority();
    }
    // the war's ground table, baked on its own thread while the window and the world are built
    let prebake = war::prebake(&args);
    let mut app = App::new();
    testui::builtins(&mut app);
    modes::entries(&mut app); // appmodes1
    hueyworld::entries(&mut app); // the UH-1H's hover-damping options (findings native-heli-edge.md)
    app.insert_resource(ClearColor(Color::BLACK))
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(args.clone())
        .insert_resource(prebake)
        .insert_resource(Bench::default())
        .insert_resource(hotas::Hotas::scripted(args.hotas.clone()))
        .insert_resource(binds::Binds::load())
        .insert_resource(binds::Ctl::scripted(args.acts.clone()))
        .init_resource::<canvas::Draw2d>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "NGC-1980 native".into(),
                resolution: WindowResolution::new(1920, 1080),
                mode: if args.windowed {
                    WindowMode::Windowed
                } else {
                    WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
                },
                present_mode: if args.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync },
                ..default()
            }),
            ..default()
        }))
        .add_plugins(rt::RtPlugin { switch: rt::RtSwitch::parse(&args.rt), gputime: args.gputime })
        .add_plugins(look::LookPlugin {
            level: args.look,
            relief: args.relief,
            dof: args.dof,
            still: args.shot.is_some(),
        })
        .add_plugins(relief::ReliefPlugin { strength: args.relief_ground })
        .add_plugins(nature::NaturePlugin)
        .add_plugins(poppath::PathPlugin)
        .add_plugins(crew::CrewPlugin)
        .add_plugins(showcase::ShowcasePlugin) // showcase
        .add_plugins(soldierdraw::SoldierDrawPlugin) // soldier2
        .add_plugins(scope::ScopePlugin) // arms1
        .add_plugins(people::PeoplePlugin)
        .add_plugins(fxdraw::FxPlugin)
        .add_plugins(reticle::ReticlePlugin)
        .add_plugins(clouds::CloudPlugin)
        .add_plugins(canvas::FacesPlugin)
        .init_resource::<testui::Screen>()
        .add_systems(Startup, testui::init)
        .add_systems(Update, (testui::update, testui::run_entry, testui::duck).chain())
        .add_systems(
            Startup,
            (
                setup,
                huey::init.run_if(resource_exists::<Flight>),
                drive::init,
                jet::init,
                tomcat::init,
                shotsdraw::init,
                foot::init,
                people::init,
                tanks::spawn_overlay,
                clutter::init,
                fxdraw::init.run_if(|a: Res<Args>| a.look >= 10),
                war::init,
                warships::init,
                warair::init,
                warland::init,
                warfire::init,
                warground::init,
                warground::init_full,
                warmachines::init,
            )
                .chain(),
        )
        .add_systems(PreUpdate, press_keys.after(bevy::input::InputSystems).run_if(|a: Res<Args>| !a.press.is_empty()))
        .add_systems(PreUpdate, hotas::tick)
        .add_systems(PreUpdate, binds::read.after(bevy::input::InputSystems).after(press_keys).after(hotas::tick))
        .add_systems(Startup, clouds::init.run_if(|a: Res<Args>| a.look >= 13))
        .add_systems(PreUpdate, soldierfoot::read.after(binds::read)) // soldier1: the new soldier's keys
        // appmodes1: the game mode (modes.rs): named after the war is built; stepped after the man on foot's frame and
        // before the war is handed the player; drawn after it
        .add_systems(Startup, modes::init.after(warmachines::init))
        .add_systems(
            Update,
            (
                modes::frame.after(foot::frame).after(war::feed).before(war::launch).run_if(testui::running),
                modes::draw.after(modes::frame).after(foot::frame),
            ),
        )
        // arenaview1: the arena (arenaplay.rs): the session stepped and mirrored where huey::fly would run, the
        // replay's cameras after huey::follow, its lines on the screen
        .add_systems(Startup, arenaplay::init.after(huey::init))
        .add_systems(
            Update,
            (
                arenaplay::fly.before(huey::fly).run_if(drive::in_huey),
                arenaplay::camera.after(huey::follow).before(huey::animate),
                arenaplay::overlay.after(arenaplay::fly),
                arenatext::open,
                arenatext::draw.after(arenaplay::fly),
            )
                .run_if(arenaplay::on)
                .run_if(resource_exists::<Flight>),
        )
        // the pause menu stops the war's own clock (its thread steps by itself)
        .add_systems(Update, war::pause)
        // the war: after the craft and the camera have moved, before the carrier and the effects follow it (war.rs)
        .add_systems(
            Update,
            (
                war::step,
                war::cam,
                warships::draw,
                warair::draw,
                warland::draw,
                warground::draw,
                warground::full,
                warmachines::draw,
                warfire::draw,
                war::feed,
                war::rwr_cue,
                war::launch,
            )
                .chain()
                .after(huey::follow)
                .after(drive::drive)
                .after(jet::fly)
                .after(fly_camera)
                .before(carrier::tick)
                .before(fxdraw::step)
                .run_if(testui::running),
        )
        // the player's real rounds without the war (shotsdraw.rs): after the crafts fired and the camera moved
        .add_systems(
            Update,
            shotsdraw::frame
                .after(huey::follow)
                .after(drive::drive)
                .after(jet::fly)
                .after(fly_camera)
                .after(foot::frame)
                .before(fxdraw::step),
        )
        // the Huey's reflex sight on real rounds (reticle.rs): after the cockpit's animation
        .add_systems(
            Update,
            (reticle::frame.after(huey::animate), (shotsdraw::range_pose, reticle::rockets).before(huey::fly)),
        )
        // the sound's clock and the device, before every other sound system; the sound board; the war's sound (sound.rs)
        .add_systems(
            Update,
            (
                sound::tick,
                sound::board.after(sound::tick),
                sound::war.after(sound::tick).after(war::feed).before(war::launch),
                // the man on foot heard: after his frame made the calls (footsound.rs)
                sound::foot.after(sound::tick).after(foot::frame),
            )
                .run_if(resource_exists::<sound::Sound>),
        )
        .add_systems(
            Update,
            (
                fly_camera.run_if(not(resource_exists::<Flight>)),
                (
                    // (Escape pauses: the simulations stand still, testui.rs)
                    // (arenaview1: in the arena the session flies her: arenaplay::fly)
                    huey::fly.run_if(drive::in_huey).run_if(testui::running).run_if(not(arenaplay::on)),
                    huey::follow.run_if(drive::in_huey),
                    huey::animate,
                    huey::hud.run_if(drive::in_huey),
                )
                    .chain()
                    .run_if(resource_exists::<Flight>),
                (tomcat::fly.run_if(testui::running), tomcat::animate, jet::fly.run_if(testui::running), jet::animate)
                    .chain()
                    .after(drive::drive)
                    .run_if(resource_exists::<drive::Active>),
                tomcat::on_demand.before(drive::drive).run_if(resource_exists::<drive::Active>),
                (drive::drive.run_if(testui::running), drive::animate, people::riders, tanks::animate, tanks::overlay)
                    .chain()
                    .after(huey::follow)
                    .run_if(resource_exists::<drive::Active>),
                sound::huey.after(huey::fly).after(sound::tick).run_if(
                    resource_exists::<Flight>.and_then(resource_exists::<sound::Sound>).and_then(drive::in_huey),
                ),
                sound::wheeled.after(drive::drive).after(sound::tick).run_if(resource_exists::<sound::Sound>),
                sound::armor.after(drive::drive).after(sound::wheeled).run_if(resource_exists::<sound::Sound>),
                (sound::jet, sound::tomcat)
                    .chain()
                    .after(jet::fly)
                    .after(sound::armor)
                    .run_if(resource_exists::<sound::Sound>),
                // (after whichever system has put the camera where it is this frame: the helicopter's or the jeep's)
                (fxdraw::step.run_if(testui::running), fxdraw::draw)
                    .chain()
                    .after(huey::follow)
                    .after(drive::drive)
                    .after(jet::fly)
                    .run_if(resource_exists::<fxdraw::Effects>),
                clouds::follow
                    .after(huey::follow)
                    .after(drive::drive)
                    .after(jet::fly)
                    .after(fly_camera)
                    .after(foot::frame),
                // on foot: after the vehicles' frame and the war's (the deck where the war put her), before the
                // effects and the carrier follow the camera
                foot::inject.before(drive::drive),
                foot::frame
                    .after(drive::drive)
                    .after(war::feed)
                    .before(war::launch)
                    .before(fxdraw::step)
                    .before(carrier::tick),
                carrier::tick.run_if(testui::running),
                clutter::update,
                trees::frame_tail,
                // (a pair: a tuple of systems takes at most twenty)
                (hotas::report_focus, testui::scale_ui),
                model::apply_lod_ranges,
                people::animate.run_if(testui::running),
                bench,
            ),
        )
        .run();
}

/// Seven primitives of the geometry kit with materials of different kinds, 4 m apart: what the adapter has to get
/// right (winding, normals, flat shading, two-sided and transparent surfaces, roles).
fn model_test_row() -> ngc_geo::Model {
    use ngc_core::three::Color as C;
    use ngc_geo::primitives as p;
    use ngc_geo::{Material, Model, Side};
    let mut m = Model::new();
    let mat = |m: &mut Model, role: &str, hex: u32, rough: f64, metal: f64, f: &dyn Fn(&mut Material)| {
        let mut d = Material {
            role: Some(role.into()),
            color: C::from_hex(hex as f64),
            roughness: rough,
            metalness: metal,
            ..Material::default()
        };
        f(&mut d);
        m.add_material(d)
    };
    let flat = mat(&mut m, "flat", 0x4a5a3a, 0.8, 0.0, &|_| {});
    let metal = mat(&mut m, "metal", 0x8a8f94, 0.42, 0.35, &|_| {});
    let chrome = mat(&mut m, "chrome", 0xd8dadc, 0.28, 0.45, &|_| {});
    let rubber = mat(&mut m, "rubber", 0x101010, 0.94, 0.0, &|_| {});
    let faceted = mat(&mut m, "paint", 0xb03020, 0.58, 0.0, &|d| d.flat_shading = true);
    let glass = mat(&mut m, "glass", 0x9fc6d8, 0.05, 0.0, &|d| {
        d.transparent = true;
        d.opacity = 0.3;
        d.side = Side::Double;
    });
    let lamp = mat(&mut m, "lamp", 0x202020, 0.3, 0.0, &|d| {
        d.emissive = C::from_hex(0xff4020 as f64);
        d.emissive_intensity = 1.0;
    });
    let root = m.root;
    let parts: Vec<(&str, ngc_geo::BufferGeometry, &String)> = vec![
        ("box", p::box_geometry(2.0, 2.0, 2.0), &flat),
        ("cylinder", p::cylinder_geometry(0.8, 1.0, 2.4, 24.0), &metal),
        ("sphere", p::sphere_geometry(1.2, 32.0, 16.0), &chrome),
        ("torus", p::torus_geometry(1.0, 0.35, 12.0, 32.0, std::f64::consts::TAU), &rubber),
        ("cone", p::cone_geometry(1.1, 2.4, 7.0), &faceted),
        ("pane", p::plane_geometry(2.4, 2.4, 1.0, 1.0), &glass),
        ("octahedron", p::octahedron_geometry(1.1, 1), &lamp),
    ];
    for (i, (name, geo, key)) in parts.into_iter().enumerate() {
        let o = m.add_mesh(root, name, geo, key);
        m.graph[o].position = ngc_core::three::Vector3::new(i as f64 * 4.0 - 12.0, 1.6, 0.0);
        if name == "torus" {
            m.graph[o].rotate_x(0.5);
        }
    }
    m
}

#[derive(Component)]
struct FlyCamera {
    yaw: f32,
    pitch: f32,
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut models: ResMut<Assets<model::ModelMaterial>>,
    mut natures: ResMut<Assets<nature::NatureMaterial>>,
    mut crews: ResMut<Assets<crew::CrewMaterial>>,
    mut surfaces: ResMut<Assets<look::TerrainMaterial>>,
    mut seas: ResMut<Assets<look::SeaMaterial>>,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
    mut images: ResMut<Assets<Image>>,
    args: Res<Args>,
    draw: Res<canvas::Draw2d>,
) {
    // ---- the ground (ground.rs)
    let mut zone = ngc_war::SimZone::with_net(ngc_world::net::Net::with_profile(args.terrain));
    let surface = if args.look >= 2 { Some(&mut *surfaces) } else { None };
    let stats = ground::spawn_ground(&mut commands, &mut meshes, &mut materials, surface, &mut zone);
    commands.insert_resource(stats);

    // ---- roads, houses, the air base (world.rs)
    if !args.bare {
        let built = world::spawn_world(&mut commands, &mut meshes, &mut models, &mut images, &mut zone);
        flightline::spawn_flightline(&mut commands, &mut meshes, &mut models, &mut images, &draw);
        // (arenaview1: the arena's session has no carrier, so none is drawn)
        if !args.arena.on() {
            carrier::spawn_carrier(&mut commands, &mut meshes, &mut models, &mut crews, &mut images, &mut zone, &draw);
        }
        if args.look >= 6 {
            // look step 6: the zone's trees (nature.rs)
            nature::spawn_forest(
                &mut commands,
                &mut meshes,
                &mut natures,
                &mut images,
                &draw,
                &mut zone,
                &built.village_trees,
            );
            if args.look >= 8 {
                // look step 8: the ground clutter round the camera (clutter.rs builds itself from this after setup)
                commands.insert_resource(clutter::Seed { pieces: built.zone_pieces });
            }
        }
    }

    // ---- the helicopter (huey.rs)
    if args.fly {
        let mut flight = huey::new_flight(&mut zone, args.autofly);
        if let Some(c) = args.chase {
            flight.chase_at = c;
        }
        flight.chase = !args.cockpit;
        flight.head = args.head;
        commands.insert_resource(flight);
        huey::spawn_body(&mut commands, &mut meshes, &mut models, &mut images, &draw);
        // ---- its sound (sound.rs)
        if args.sound.unwrap_or(args.shot.is_none() || args.soundtest.is_some())
            && let Some(s) = sound::start(args.volume)
        {
            commands.insert_resource(s);
        }
        commands.spawn((
            Text::new(""),
            TextFont { font_size: FontSize::Px(17.0), ..default() },
            Node { position_type: PositionType::Absolute, top: px(10), left: px(12), ..default() },
            huey::Hud,
        ));
    }
    if args.model_test {
        let home = &ISLANDS[0];
        let (x, z) = (home.x + 60.0, home.z + 40.0);
        let y = zone.exact(x, z).max(0.0);
        let m = model_test_row();
        let s = model::spawn_model(
            &mut commands,
            &mut meshes,
            &mut models,
            &mut images,
            &m,
            Transform::from_xyz(x as f32, y as f32, z as f32),
        );
        info!(
            "model test: {} meshes, {} vertices, {} triangles at x {x:.0}, y {y:.1}, z {z:.0}",
            s.meshes, s.vertices, s.triangles
        );
    }
    commands.insert_resource(Ground(Mutex::new(zone)));

    // ---- the sea: one flat sheet at y = 0 (the JS ocean shader comes with the renderer port)
    let sea_sheet = Mesh3d(meshes.add(Plane3d::default().mesh().size(80_000.0, 80_000.0)));
    let water = StandardMaterial {
        base_color: Color::linear_rgb(0.004, 0.022, 0.045),
        perceptual_roughness: 0.12,
        reflectance: 0.35,
        ..default()
    };
    if args.look >= 3 {
        // look step 3: the same sheet with small waves (look.rs, sea.wgsl)
        let sea = seas.add(look::SeaMaterial { base: water, extension: look::SeaSurface::new() });
        commands.spawn((sea_sheet, MeshMaterial3d(sea)));
    } else {
        commands.spawn((sea_sheet, MeshMaterial3d(materials.add(water))));
    }

    // ---- sun and sky
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            illuminance: lux::RAW_SUNLIGHT,
            contact_shadows_enabled: args.look >= 1,
            ..default()
        },
        Transform::from_xyz(0.55, 0.42, 0.72).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            first_cascade_far_bound: 80.0,
            maximum_distance: 4000.0,
            ..default()
        }
        .build(),
    ));
    commands.spawn(Atmosphere::earth(mediums.add(ScatteringMedium::earth(256, 256))));

    // ---- the camera: by default above the sea looking at HOME ISLAND
    let home = &ISLANDS[0];
    let cam =
        args.cam.unwrap_or([home.x as f32 + 620.0, 150.0, home.z as f32 + 560.0, home.x as f32, 20.0, home.z as f32]);
    let tf = Transform::from_xyz(cam[0], cam[1], cam[2]).looking_at(Vec3::new(cam[3], cam[4], cam[5]), Vec3::Y);
    let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
    let camera = commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 60f32.to_radians(),
            near: 0.3,
            far: 120_000.0,
            ..default()
        }),
        tf,
        FlyCamera { yaw, pitch },
        AtmosphereSettings::default(),
        AtmosphereEnvironmentMapLight::default(),
        Exposure { ev100: 13.0 },
        Tonemapping::AcesFitted,
        Bloom::NATURAL,
        Msaa::Off,
        TemporalAntiAliasing::default(),
    ));
    let camera = camera.id();
    if args.look >= 1 {
        look::add_to_camera(&mut commands.entity(camera));
    }
    look::post_to_camera(&mut commands.entity(camera), args.blur, args.sharpen, args.lens);
}

fn fly_camera(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut cam: Single<(&mut Transform, &mut FlyCamera)>,
) {
    let (tf, fly) = &mut *cam;
    if buttons.pressed(MouseButton::Right) {
        fly.yaw -= motion.delta.x * 0.0025;
        fly.pitch = (fly.pitch - motion.delta.y * 0.0025).clamp(-1.54, 1.54);
        tf.rotation = Quat::from_euler(EulerRot::YXZ, fly.yaw, fly.pitch, 0.0);
    }
    let mut v = Vec3::ZERO;
    for (key, dir) in [
        (KeyCode::KeyW, *tf.forward()),
        (KeyCode::KeyS, *tf.back()),
        (KeyCode::KeyA, *tf.left()),
        (KeyCode::KeyD, *tf.right()),
        (KeyCode::KeyE, Vec3::Y),
        (KeyCode::KeyQ, Vec3::NEG_Y),
    ] {
        if keys.pressed(key) {
            v += dir;
        }
    }
    let speed = if keys.pressed(KeyCode::ShiftLeft) { 600.0 } else { 80.0 };
    tf.translation += v.normalize_or_zero() * speed * time.delta_secs();
}

/// The measurement: frame times between the warm-up and the screenshot.
#[derive(Resource, Default)]
struct Bench {
    frame: u32,
    last: Option<Instant>,
    ms: Vec<f32>,
    shot_at: Option<u32>,
}

fn bench(
    mut commands: Commands,
    mut b: ResMut<Bench>,
    args: Res<Args>,
    stats: Res<SceneStats>,
    capturing: Query<Entity, With<Capturing>>,
    gamepads: Query<(Option<&Name>, &Gamepad)>,
    flight: Option<Res<Flight>>,
    sound: Option<Res<sound::Sound>>,
    clutter: Option<NonSend<clutter::ClutterField>>,
    effects: Option<Res<fxdraw::Effects>>,
    exposure: Option<Res<look::AutoExposureLook>>,
    carrier: Option<Res<carrier::Carrier>>,
    drive: Option<NonSend<drive::Drive>>,
    (jet, tomcat): (Option<NonSend<jet::JetGame>>, Option<NonSend<tomcat::TomcatGame>>),
    // (pairs: a system takes at most sixteen parameters)
    (people, mut war, foot, screen, binds, entries, ctl, shots, reticle, modes): (
        Option<Res<people::People>>,
        Option<NonSendMut<war::WarHost>>,
        Option<NonSend<foot::FootGame>>,
        Res<testui::Screen>,
        Res<binds::Binds>,
        Option<Res<testui::Entries>>,
        Res<binds::Ctl>,
        Option<Res<shotsdraw::ShotsDraw>>,
        Option<Res<reticle::Reticle>>,
        Option<NonSend<modes::Modes>>, // appmodes1
    ),
    mut exit: MessageWriter<AppExit>,
) {
    let Some(shot) = args.shot.clone() else { return };
    let now = Instant::now();
    if let Some(last) = b.last
        && b.frame > WARMUP
        && b.shot_at.is_none()
    {
        b.ms.push((now - last).as_secs_f32() * 1e3);
    }
    b.last = Some(now);
    b.frame += 1;

    // (arenaview1: not while the arena's own pictures are still to be taken)
    if b.shot_at.is_none() && b.ms.len() as u32 >= args.frames && !arenaplay::hold_shot() {
        let mut v = b.ms.clone();
        v.sort_by(|a, c| a.total_cmp(c));
        let avg = v.iter().sum::<f32>() / v.len() as f32;
        let pct = |p: f32| v[((v.len() - 1) as f32 * p) as usize];
        let report = format!(
            "ngc1980 {}\nframes {}\nframe ms: avg {:.3}  median {:.3}  p99 {:.3}  max {:.3}\nfps (avg) {:.1}\n\
             ground: {} chunks, {} vertices, {} triangles\nzone bake {:.0} ms, islandH sampling {:.0} ms ({} roads), meshing {:.0} ms\n",
            // (the commit the program was built from: tools/win-run.sh sets NGC_COMMIT for the build)
            option_env!("NGC_COMMIT").unwrap_or("native (commit not recorded)"),
            v.len(),
            avg,
            pct(0.5),
            pct(0.99),
            v[v.len() - 1],
            1000.0 / avg,
            stats.chunks,
            stats.verts,
            stats.tris,
            stats.bake_ms,
            stats.height_ms,
            stats.roads,
            stats.mesh_ms,
        );
        let mut report = report;
        if let Some(c) = &clutter {
            report.push_str(&c.summary());
        }
        if let Some(e) = &effects {
            report.push_str(&e.summary());
        }
        if let Some(x) = &exposure {
            report.push_str(&x.summary());
        }
        report.push_str(&bake::summary());
        report.push_str(&rt::summary());
        report.push_str(&relief::summary()); // ngc-appgfx
        if let Some(line) = carrier.as_ref().and_then(|c| c.crew_summary()) {
            report.push_str(&line);
            report.push('\n');
        }
        // what the engine's input layer sees: every stick, throttle and pedal set, with its axes at this moment
        report.push_str(&script_lines(&args));
        report.push_str(&testui::summary(&screen, &binds, entries.as_deref(), &ctl));
        report.push_str(&format!("controllers: {}\n", gamepads.iter().count()));
        for (name, pad) in &gamepads {
            let mut axes: Vec<String> = pad
                .get_analog_axes()
                .filter_map(|input| pad.get_unclamped(*input).map(|v| format!("{input:?} {v:+.3}")))
                .collect();
            axes.sort();
            report.push_str(&format!(
                "  {} [{:04x}:{:04x}] {} axes: {}\n",
                name.map_or("(no name)", |n| n.as_str()),
                pad.vendor_id().unwrap_or(0),
                pad.product_id().unwrap_or(0),
                axes.len(),
                axes.join(", ")
            ));
        }
        if let Some(f) = &flight {
            report.push_str(&huey::summary(f));
        }
        if let Some(s) = &sound {
            report.push_str(&s.summary());
            // the man on foot's calls, for the lab's offline render (examples/lab.rs `foot-replay`)
            if let Some(rec) = s.foot_record()
                && let Err(e) = std::fs::write(format!("{shot}.footsound.jsonl"), rec)
            {
                eprintln!("ngc1980: cannot write {shot}.footsound.jsonl: {e}");
            }
        }
        if let Some(d) = &drive {
            report.push_str(&drive::summary(d));
        }
        if let Some(j) = &jet {
            report.push_str(&jet::summary(j));
        }
        if let Some(t) = &tomcat {
            report.push_str(&tomcat::summary(t));
        }
        if let Some(p) = &people {
            report.push_str(&people::summary(p));
        }
        if let Some(w) = war.as_mut() {
            report.push_str(&war::summary(w));
        }
        if let Some(f) = &foot {
            report.push_str(&foot::summary(f));
        }
        if let Some(m) = &modes {
            report.push_str(&modes::summary(m)); // appmodes1
        }
        if let Some(s) = &shots {
            report.push_str(&s.summary());
        }
        if let Some(r) = &reticle {
            report.push_str(&r.summary());
        }
        report.push_str(&canvas::summary());
        print!("{report}");
        if let Err(e) = std::fs::write(format!("{shot}.txt"), &report) {
            eprintln!("ngc1980: cannot write {shot}.txt: {e}");
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(shot));
        b.shot_at = Some(b.frame);
    }
    // leave once the screenshot has been written (a few frames after it was requested)
    if let Some(at) = b.shot_at
        && b.frame > at + 3
        && capturing.is_empty()
    {
        exit.write(AppExit::Success);
    }
}
