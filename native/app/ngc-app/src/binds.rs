//! The bindings: one scheme for every craft. Every function the player can call is a named action ([`Act`]) with the
//! crafts that answer it, its default keys and HOTAS buttons, and, where the game itself takes the function as a key,
//! the key code the game is handed for it. [`read`] turns each frame's keyboard and HOTAS into the actions held and
//! pressed ([`Ctl`]); the crafts read the actions, not the keys.
//!
//! - **Keys** are chords: a key, or a modifier held with a key (`ControlRight+KeyL`). While a modifier's chord is held,
//!   the plain bindings of the same key are not (Ctrl+E ejects in the jets and is not right rudder).
//! - **The game's own keys pass through.** A key that no action of the craft claims reaches the game under its own code
//!   (the tanks' many seat-by-seat keys, the vehicles' gunner's arrows); a code that an action of the craft hands the
//!   game is only ever handed by that action (rebind the gear to K and G no longer lowers it).
//! - **The HOTAS** is read once a frame here (hotas.rs `poll`); its buttons are the JS's fourteen slots (hotas.js
//!   `DEF_BTN.stick`: what each slot does is the game's, per craft), each slot's button rebindable, and any button can
//!   be bound to any action besides.
//! - **Saved** beside the program as `bindings.txt` (readable, one line per action, slot and axis), loaded at start;
//!   deleting it (or the screen's "all defaults") gives the defaults back.

use crate::drive::Active;
use crate::hotas::Hotas;
use bevy::prelude::*;
use ngc_air::heli::HotasState;

/// Which craft answers: a bit each.
pub const HUEY: u8 = 1;
pub const CAR: u8 = 2;
pub const TANK: u8 = 4;
pub const HORNET: u8 = 8;
pub const TOMCAT: u8 = 16;
pub const JETS: u8 = HORNET | TOMCAT;
pub const AIR: u8 = HUEY | JETS;
pub const GROUND: u8 = CAR | TANK;
pub const ALL: u8 = AIR | GROUND;
/// the Marine on foot (foot.rs: the program's own actions only; his keys are marine.js's, read by foot.rs)
pub const FOOT: u8 = 32;
/// every craft and on foot
pub const EVERY: u8 = ALL | FOOT;

static HELP_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// The key help is shown this frame (for a HUD drawn outside the bindings: foot.rs).
pub fn help_shown() -> bool {
    HELP_SHOWN.load(std::sync::atomic::Ordering::Relaxed)
}

/// The craft the player is in, as a bit.
pub fn craft_of(a: Active) -> u8 {
    match a {
        Active::Huey => HUEY,
        Active::M151 | Active::M35 => CAR,
        Active::M60 | Active::M113 => TANK,
        Active::Jet => HORNET,
        Active::Tomcat => TOMCAT,
        Active::Foot => FOOT,
    }
}
pub fn craft_name(c: u8) -> &'static str {
    match c {
        HUEY => "UH-1H",
        CAR => "M151A2 / M35A2",
        TANK => "M60A3 / M113A2",
        HORNET => "F/A-18A",
        TOMCAT => "F-14A",
        FOOT => "MARINE ON FOOT",
        // soldier1: the new soldier's actions beside the program's on foot
        x if x == FOOT | SOLDIER => "MARINE ON FOOT (NEW SOLDIER)",
        SOLDIER => "NEW SOLDIER ON FOOT",
        _ => "every craft",
    }
}

// ---- soldier1 BEGIN: the new soldier on foot (NGC_SOLDIER=new, soldierfoot.rs): his actions are read on foot only
// when he is on (`read` adds the bit to FOOT then); with the old path they are not read and claim no key
// (the bit above every craft's: 64 now; with app-units1's u16 crafts (COBRA 64, AMTRAC 128, BOAT 256) the type
// becomes u16 and the bit 512 by itself)
/// the new soldier on foot (soldierfoot.rs; NGC_SOLDIER=new)
pub const SOLDIER: u8 = (EVERY + 1).next_power_of_two();
// ---- soldier1 END

macro_rules! acts {
    ($($v:ident),* $(,)?) => {
        /// The actions, in the order of [`DEFS`].
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[allow(dead_code)] // (some only by index: the screen lists them all)
        pub enum Act { $($v),* }
    };
}
acts!(
    // the program
    Screen,
    Pause,
    Help,
    FrameTime,
    CraftHuey,
    CraftM151,
    CraftM35,
    CraftM60,
    CraftM113,
    CraftHornet,
    CraftTomcat,
    CraftFoot,
    // ---- soldier1 BEGIN: the new soldier on foot (SOLDIER)
    SoldierLeanLeft,
    SoldierLeanRight,
    SoldierCrouch,
    SoldierProne,
    SoldierVault,
    SoldierSprint,
    SoldierBreath,
    SoldierWalk,
    // ---- soldier1 END
    View,
    Renew,
    GetOut,
    SeatNext,
    SeatPrev,
    HatMode,
    Engine,
    // the flying controls on keys
    StickFwd,
    StickAft,
    StickLeft,
    StickRight,
    PedalLeft,
    PedalRight,
    CollUp,
    CollDown,
    ThrUp,
    ThrDown,
    ThrIdle,
    EngineCut,
    // trim
    Trim,
    TrimRelease,
    TrimReset,
    TrimNoseUp,
    TrimNoseDown,
    TrimLeft,
    TrimRight,
    TrimRudLeft,
    TrimRudRight,
    // the Huey
    Sas,
    ForceTrimSw,
    Sight,
    SightDown,
    SightUp,
    SightLamp,
    SightLampOn,
    SightLampOff,
    BrilUp,
    BrilDown,
    GripUp,
    GripDown,
    Starter,
    FireExt,
    HydBoost,
    Logistics,
    LandingLight,
    Rockets,
    Bombs,
    Winch,
    // weapons and countermeasures
    Fire,
    Flare,
    Chaff,
    Missile,
    Bomb,
    MasterArm,
    Pickle,
    Weapon,
    NextTrack,
    // the jets
    Gear,
    Hook,
    Flaps,
    FlapsUp,
    FlapsDown,
    SpeedBrake,
    SpeedBrakeIn,
    SpeedBrakeOut,
    Canopy,
    Lights,
    WheelBrakes,
    BrakeLeft,
    BrakeRight,
    ParkBrake,
    Catapult,
    HotasToggle,
    Eject,
    SweepFwd,
    SweepAft,
    SweepAuto,
    EmerSweep,
    Afcs,
    // the vehicles
    Drive,
    Brake,
    SteerLeft,
    SteerRight,
    Handbrake,
    Horn,
    Clutch,
    GearboxMode,
    GearUp,
    GearDown,
    FourByFour,
    LowRange,
    Fording,
    VehLights,
    ChangeWheel,
    Extinguisher,
    Reload,
);

/// One action: what it is called, who answers it, its default keys and buttons, and the key code each craft's game
/// is handed for it (none: the program carries it out).
pub struct Def {
    pub act: Act,
    pub id: &'static str,
    pub label: &'static str,
    pub crafts: u8,
    pub keys: &'static [&'static str],
    pub buttons: &'static [usize],
    pub js: &'static [(u8, &'static str)],
}

const fn d(
    act: Act,
    id: &'static str,
    label: &'static str,
    crafts: u8,
    keys: &'static [&'static str],
    js: &'static [(u8, &'static str)],
) -> Def {
    Def { act, id, label, crafts, keys, buttons: &[], js }
}

use Act::*;
/// Every action, its defaults and its key code for the game. The JS's keys are the defaults wherever they agree; the
/// findings (native-app-controls.md, "The binding table") list each change.
pub const DEFS: &[Def] = &[
    d(Screen, "screen", "bindings and test screen", EVERY, &["F9"], &[]),
    d(Pause, "pause", "pause and the menu (Escape always)", EVERY, &[], &[]),
    d(Help, "help", "the key help on the HUD (held)", EVERY, &["F12"], &[]),
    d(FrameTime, "frame_time", "frame time in the corner", EVERY, &["F11"], &[]),
    d(CraftHuey, "craft_huey", "into the UH-1H", EVERY, &["F1"], &[]),
    d(CraftM151, "craft_m151", "into the M151A2", EVERY, &["F2"], &[]),
    d(CraftM35, "craft_m35", "into the M35A2", EVERY, &["F3"], &[]),
    d(CraftM60, "craft_m60", "into the M60A3", EVERY, &["F4"], &[]),
    d(CraftM113, "craft_m113", "into the M113A2", EVERY, &["F5"], &[]),
    d(CraftHornet, "craft_hornet", "into the F/A-18A (cat 1)", EVERY, &["F6"], &[]),
    d(CraftTomcat, "craft_tomcat", "into the F-14A (cat 1)", EVERY, &["F7"], &[]),
    d(CraftFoot, "craft_foot", "out on foot (from the landed UH-1H or a stopped vehicle)", EVERY, &["F8"], &[]),
    d(View, "view", "seat / chase view", ALL, &["KeyV"], &[(GROUND, "KeyV")]),
    d(Renew, "renew", "a new craft where this one started", ALL, &["Backspace"], &[]),
    d(
        GetOut,
        "get_out",
        "get out on foot; on foot into the craft at hand; from a jet back to the UH-1H",
        EVERY,
        &["KeyY"],
        &[],
    ),
    d(SeatNext, "seat_next", "next seat", GROUND | TOMCAT, &["BracketRight", "Tab"], &[]),
    d(SeatPrev, "seat_prev", "previous seat", GROUND | TOMCAT, &["BracketLeft"], &[]),
    d(HatMode, "hat_mode", "the hat: look / aim (Huey) or trim (jets)", AIR, &["Backslash"], &[]),
    d(Engine, "engine", "engine start / stop", ALL, &["KeyI"], &[(GROUND | JETS, "KeyI")]),
    d(StickFwd, "stick_fwd", "stick / cyclic forward", AIR, &["KeyW", "ArrowUp"], &[(JETS, "KeyW")]),
    d(StickAft, "stick_aft", "stick / cyclic aft", AIR, &["KeyS", "ArrowDown"], &[(JETS, "KeyS")]),
    d(StickLeft, "stick_left", "stick / cyclic left", AIR, &["KeyA", "ArrowLeft"], &[(JETS, "KeyA")]),
    d(StickRight, "stick_right", "stick / cyclic right", AIR, &["KeyD", "ArrowRight"], &[(JETS, "KeyD")]),
    d(PedalLeft, "pedal_left", "left pedal / rudder", AIR, &["KeyQ"], &[(JETS, "KeyQ")]),
    d(PedalRight, "pedal_right", "right pedal / rudder", AIR, &["KeyE"], &[(JETS, "KeyE")]),
    d(CollUp, "coll_up", "collective up", HUEY, &["ShiftLeft", "ShiftRight", "Space"], &[]),
    d(CollDown, "coll_down", "collective down", HUEY, &["ControlLeft", "ControlRight", "KeyZ"], &[]),
    d(
        ThrUp,
        "thr_up",
        "throttle up",
        JETS,
        &["ShiftLeft", "ShiftRight", "Space", "PageUp", "NumpadAdd"],
        &[(JETS, "ShiftLeft")],
    ),
    d(
        ThrDown,
        "thr_down",
        "throttle down",
        JETS,
        &["ControlLeft", "ControlRight", "KeyZ", "PageDown", "NumpadSubtract"],
        &[(JETS, "ControlLeft")],
    ),
    d(ThrIdle, "thr_idle", "throttle to idle", JETS, &["End"], &[]),
    d(EngineCut, "engine_cut", "throttles off (shut down)", JETS, &["ControlRight+End"], &[]),
    d(Trim, "trim", "trim here (the stick's deflection becomes the trim)", AIR, &["KeyT"], &[]),
    d(TrimRelease, "trim_release", "trim release (held: the stick moves the trim)", AIR, &["ControlRight+KeyT"], &[]),
    d(TrimReset, "trim_reset", "trim reset (take-off trim)", AIR, &["ControlLeft+KeyT"], &[]),
    d(TrimNoseUp, "trim_nose_up", "trim nose up", AIR, &["ControlRight+Period"], &[(TOMCAT, "Quote")]),
    d(TrimNoseDown, "trim_nose_down", "trim nose down", AIR, &["ControlRight+Semicolon"], &[(TOMCAT, "Semicolon")]),
    d(TrimLeft, "trim_left", "trim left wing down", AIR, &["ControlRight+Comma"], &[]),
    d(TrimRight, "trim_right", "trim right wing down", AIR, &["ControlRight+Slash"], &[]),
    d(TrimRudLeft, "trim_rud_left", "rudder / pedal trim left", AIR, &["ControlRight+KeyZ"], &[]),
    d(TrimRudRight, "trim_rud_right", "rudder / pedal trim right", AIR, &["ControlRight+KeyX"], &[]),
    d(Sas, "sas", "stability assist", HUEY, &["KeyH"], &[]),
    d(ForceTrimSw, "force_trim_sw", "FORCE TRIM switch (the keys' stick holds)", HUEY, &["ControlRight+KeyH"], &[]),
    d(Sight, "sight", "reflex sight down / up (toggle)", HUEY, &["Backquote"], &[]),
    d(SightDown, "sight_down", "reflex sight down", HUEY, &["KeyK"], &[]),
    d(SightUp, "sight_up", "reflex sight up (stowed)", HUEY, &["KeyJ"], &[]),
    d(SightLamp, "sight_lamp", "sight reticle lamp (toggle)", HUEY, &["KeyM"], &[]),
    d(SightLampOn, "sight_lamp_on", "sight reticle lamp on", HUEY, &[], &[]),
    d(SightLampOff, "sight_lamp_off", "sight reticle lamp off", HUEY, &[], &[]),
    d(BrilUp, "bril_up", "sight reticle brighter", HUEY, &["Equal"], &[]),
    d(BrilDown, "bril_down", "sight reticle dimmer", HUEY, &["Minus"], &[]),
    d(GripUp, "grip_up", "throttle grip open", HUEY, &["PageUp"], &[]),
    d(GripDown, "grip_down", "throttle grip closed", HUEY, &["PageDown"], &[]),
    d(Starter, "starter", "starter (held)", HUEY, &["Home"], &[]),
    d(FireExt, "fire_ext", "fire extinguisher", HUEY, &["KeyO"], &[]),
    d(HydBoost, "hyd", "hydraulic boost", HUEY, &["KeyU"], &[]),
    d(Logistics, "logistics", "logistics (radio)", HUEY, &["KeyL"], &[]),
    d(LandingLight, "landing_light", "landing light", HUEY, &["KeyN"], &[]),
    d(Rockets, "rockets", "rockets", HUEY, &["KeyG"], &[]),
    d(Bombs, "bombs", "bombs", HUEY, &["KeyB"], &[]),
    d(Winch, "winch", "winch", HUEY, &["KeyR"], &[]),
    d(Fire, "fire", "fire the gun", ALL, &["KeyF", "KeyX"], &[(GROUND, "KeyF")]),
    d(Flare, "flare", "flares", AIR, &["Insert", "Semicolon"], &[(JETS, "Insert")]),
    d(Chaff, "chaff", "chaff", AIR, &["Delete", "Quote"], &[(JETS, "Delete")]),
    d(Missile, "missile", "missile (A/A select, then fire)", JETS, &["KeyR"], &[(JETS, "KeyR")]),
    d(Bomb, "bomb", "bomb (A/G select, then release)", HORNET, &["KeyB"], &[(HORNET, "KeyB")]),
    d(MasterArm, "master_arm", "master arm", JETS, &["Comma"], &[(JETS, "Comma")]),
    d(Pickle, "pickle", "pickle / launch", JETS, &["Enter"], &[(JETS, "Enter")]),
    // ---- soldier1 BEGIN: the new soldier on foot (NGC_SOLDIER=new): the Marine's own keys, so nothing moved; Space
    // vaults (the new soldier has no jump). Sprint and breath hold share Shift by default (from the hip it sprints, in
    // the sights it holds the breath): each is its own action and can be rebound apart.
    d(SoldierLeanLeft, "soldier_lean_left", "lean left (held; NGC_SOLDIER_LEAN=toggle)", SOLDIER, &["KeyQ"], &[]),
    d(SoldierLeanRight, "soldier_lean_right", "lean right (held; NGC_SOLDIER_LEAN=toggle)", SOLDIER, &["KeyE"], &[]),
    d(SoldierCrouch, "soldier_crouch", "crouch / stand", SOLDIER, &["KeyC"], &[]),
    d(SoldierProne, "soldier_prone", "prone / stand", SOLDIER, &["KeyZ"], &[]),
    d(SoldierVault, "soldier_vault", "vault (an edge up to 1.1 m)", SOLDIER, &["Space"], &[]),
    d(SoldierSprint, "soldier_sprint", "sprint (held, from the hip)", SOLDIER, &["ShiftLeft"], &[]),
    d(SoldierBreath, "soldier_breath", "hold the breath (held, in the sights)", SOLDIER, &["ShiftLeft"], &[]),
    d(SoldierWalk, "soldier_walk", "walk / run (toggle)", SOLDIER, &["ControlLeft"], &[]),
    // ---- soldier1 END
    d(Weapon, "weapon", "weapon select (the Tomcat's)", TOMCAT, &["KeyC"], &[(TOMCAT, "KeyC")]),
    d(NextTrack, "next_track", "next track (the Tomcat's)", TOMCAT, &["KeyB"], &[(TOMCAT, "KeyB")]),
    d(Gear, "gear", "landing gear", JETS, &["KeyG"], &[(JETS, "KeyG")]),
    d(Hook, "hook", "arresting hook", JETS, &["KeyH"], &[(JETS, "KeyH")]),
    d(Flaps, "flaps", "flaps (the JS's cycle)", JETS, &["KeyL"], &[(JETS, "KeyL")]),
    d(FlapsUp, "flaps_up", "flaps up a step", JETS, &["Digit1"], &[]),
    d(FlapsDown, "flaps_down", "flaps down a step", JETS, &["Digit2"], &[]),
    d(SpeedBrake, "speed_brake", "speed brake (toggle)", JETS, &["KeyO"], &[(JETS, "KeyO")]),
    d(SpeedBrakeIn, "speed_brake_in", "speed brake in", JETS, &["Digit3"], &[]),
    d(SpeedBrakeOut, "speed_brake_out", "speed brake out", JETS, &["Digit4"], &[]),
    d(Canopy, "canopy", "canopy", JETS, &["KeyU"], &[(JETS, "KeyU")]),
    d(Lights, "lights", "exterior lights", JETS, &["KeyN"], &[(JETS, "KeyN")]),
    d(WheelBrakes, "wheel_brakes", "wheel brakes (both)", JETS, &["Period"], &[(JETS, "Period")]),
    d(BrakeLeft, "brake_left", "wheel brake left", JETS, &[], &[]),
    d(BrakeRight, "brake_right", "wheel brake right", JETS, &[], &[]),
    d(ParkBrake, "park_brake", "parking brake", JETS | CAR, &["KeyP"], &[]),
    d(
        Catapult,
        "catapult",
        "back to the catapult (stopped on deck)",
        JETS,
        &["Digit5", "Digit8"],
        &[(HORNET, "Digit5"), (TOMCAT, "Digit8")],
    ),
    d(HotasToggle, "hotas_toggle", "HOTAS on / off (the game's)", JETS, &["KeyJ"], &[(JETS, "KeyJ")]),
    d(Eject, "eject", "eject (three times within two seconds)", JETS, &["ControlLeft+KeyE"], &[]),
    d(SweepFwd, "sweep_fwd", "wing sweep forward (held)", TOMCAT, &["Equal"], &[(TOMCAT, "Equal")]),
    d(SweepAft, "sweep_aft", "wing sweep aft (held)", TOMCAT, &["Minus"], &[(TOMCAT, "Minus")]),
    d(SweepAuto, "sweep_auto", "wing sweep AUTO", TOMCAT, &["Digit0"], &[(TOMCAT, "Digit0")]),
    d(EmerSweep, "emer_sweep", "emergency sweep handle", TOMCAT, &["Digit9"], &[(TOMCAT, "Digit9")]),
    d(Afcs, "afcs", "AFCS (the Tomcat's)", TOMCAT, &["Backquote"], &[(TOMCAT, "Backquote")]),
    d(Drive, "drive", "throttle (forward)", GROUND, &["KeyW"], &[(GROUND, "KeyW")]),
    d(Brake, "brake", "brake (reverse when stopped)", GROUND, &["KeyS"], &[(GROUND, "KeyS")]),
    d(SteerLeft, "steer_left", "steer left", GROUND, &["KeyA"], &[(GROUND, "KeyA")]),
    d(SteerRight, "steer_right", "steer right", GROUND, &["KeyD"], &[(GROUND, "KeyD")]),
    d(Handbrake, "handbrake", "handbrake (the tanks' brake)", GROUND, &["Space"], &[(GROUND, "Space")]),
    d(Horn, "horn", "horn", CAR, &["KeyH"], &[(CAR, "KeyH")]),
    d(Clutch, "clutch", "clutch (held)", CAR, &["KeyC"], &[(CAR, "KeyC")]),
    d(GearboxMode, "gearbox_mode", "gearbox auto / semi / manual", CAR, &["KeyN"], &[(CAR, "KeyN")]),
    d(GearUp, "gear_up", "gear up (semi / manual)", CAR, &["KeyE"], &[(CAR, "KeyE")]),
    d(GearDown, "gear_down", "gear down (semi / manual)", CAR, &["KeyQ"], &[(CAR, "KeyQ")]),
    d(FourByFour, "four_by_four", "front axle (4x4)", CAR, &["KeyU"], &[(CAR, "KeyU")]),
    d(LowRange, "low_range", "low range", CAR, &["KeyL"], &[(CAR, "KeyL")]),
    d(Fording, "fording", "fording kit", CAR, &["KeyG"], &[(CAR, "KeyG")]),
    d(VehLights, "veh_lights", "lights (the vehicles')", CAR, &["KeyO"], &[(CAR, "KeyO")]),
    d(ChangeWheel, "change_wheel", "change a wheel", CAR, &["KeyT"], &[(CAR, "KeyT")]),
    d(Extinguisher, "extinguisher", "fire extinguisher", CAR, &["KeyX"], &[(CAR, "KeyX")]),
    d(Reload, "reload", "reload (the gunner)", CAR, &["KeyR"], &[(CAR, "KeyR")]),
];

/// The JS's fourteen HOTAS slots (hotas.js `DEF_BTN.stick`, 0-based buttons) and what each does in each craft.
pub const SLOTS: [(&str, &str); 14] = [
    ("fire", "trigger: the gun (every craft); the vehicles' horn when driving"),
    ("pickle", "pickle: the jets' release; the Huey's winch; the vehicles' engine"),
    ("missile", "missile: the jets' AIM; the Huey's rockets"),
    ("airbrake", "speed brake (held); the Huey's winch"),
    ("bomb", "bomb: the Hornet's Mk-82; the Huey's bombs"),
    ("gear", "gear: the jets' gear; the Huey's stability assist; the vehicles' next seat"),
    ("flaps", "flaps: the jets' flaps; the Huey's FORCE TRIM switch; the vehicles' lights"),
    ("hook", "hook: the jets' hook; the Huey's landing light"),
    ("view", "view: seat / chase"),
    ("zoom", "zoom (not used)"),
    ("wheelbrake", "wheel brakes; the Huey's starter; the vehicles' parking brake"),
    ("eject", "eject (held a second); the vehicles' get out"),
    ("flare", "flares (the jets)"),
    ("chaff", "chaff (the jets)"),
];

/// A key with an optional modifier held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Chord {
    pub m: Option<KeyCode>,
    pub k: KeyCode,
}

/// One binding of an action.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bind {
    Key(Chord),
    /// a HOTAS button (numbered from 0)
    Btn(usize),
}

/// Every key a binding can name.
const KEYS: &[KeyCode] = {
    use KeyCode::*;
    &[
        KeyA,
        KeyB,
        KeyC,
        KeyD,
        KeyE,
        KeyF,
        KeyG,
        KeyH,
        KeyI,
        KeyJ,
        KeyK,
        KeyL,
        KeyM,
        KeyN,
        KeyO,
        KeyP,
        KeyQ,
        KeyR,
        KeyS,
        KeyT,
        KeyU,
        KeyV,
        KeyW,
        KeyX,
        KeyY,
        KeyZ,
        Digit0,
        Digit1,
        Digit2,
        Digit3,
        Digit4,
        Digit5,
        Digit6,
        Digit7,
        Digit8,
        Digit9,
        F1,
        F2,
        F3,
        F4,
        F5,
        F6,
        F7,
        F8,
        F9,
        F10,
        F11,
        F12,
        Backquote,
        Minus,
        Equal,
        BracketLeft,
        BracketRight,
        Backslash,
        Semicolon,
        Quote,
        Comma,
        Period,
        Slash,
        Space,
        Enter,
        Tab,
        Backspace,
        Escape,
        Insert,
        Delete,
        Home,
        End,
        PageUp,
        PageDown,
        ArrowUp,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        ShiftLeft,
        ShiftRight,
        ControlLeft,
        ControlRight,
        AltLeft,
        AltRight,
        CapsLock,
        Numpad0,
        Numpad1,
        Numpad2,
        Numpad3,
        Numpad4,
        Numpad5,
        Numpad6,
        Numpad7,
        Numpad8,
        Numpad9,
        NumpadAdd,
        NumpadSubtract,
        NumpadMultiply,
        NumpadDivide,
        NumpadEnter,
        NumpadDecimal,
    ]
};

/// A key's code as the JS names it (`KeyboardEvent.code`; the engine's are named after the same standard).
pub fn code(k: KeyCode) -> String {
    format!("{k:?}")
}
/// The same as a static name (made once for every key the bindings know), so that a held key costs no allocation
/// each frame; a key the table lacks has none.
pub fn code_static(k: KeyCode) -> Option<&'static str> {
    static NAMES: std::sync::OnceLock<Vec<(KeyCode, &'static str)>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| KEYS.iter().map(|k| (*k, &*Box::leak(code(*k).into_boxed_str()))).collect());
    names.iter().find(|(c, _)| *c == k).map(|(_, n)| *n)
}
pub fn key_of(name: &str) -> Option<KeyCode> {
    KEYS.iter().copied().find(|k| code(*k) == name)
}
/// A key as the screen shows it.
pub fn key_label(k: KeyCode) -> String {
    let c = code(k);
    match c.as_str() {
        "ControlLeft" => "LCtrl".into(),
        "ControlRight" => "RCtrl".into(),
        "ShiftLeft" => "LShift".into(),
        "ShiftRight" => "RShift".into(),
        "AltLeft" => "LAlt".into(),
        "AltRight" => "RAlt".into(),
        "Backquote" => "`".into(),
        "Minus" => "-".into(),
        "Equal" => "=".into(),
        "BracketLeft" => "[".into(),
        "BracketRight" => "]".into(),
        "Backslash" => "\\".into(),
        "Semicolon" => ";".into(),
        "Quote" => "'".into(),
        "Comma" => ",".into(),
        "Period" => ".".into(),
        "Slash" => "/".into(),
        "ArrowUp" => "Up".into(),
        "ArrowDown" => "Down".into(),
        "ArrowLeft" => "Left".into(),
        "ArrowRight" => "Right".into(),
        _ => c.strip_prefix("Key").or(c.strip_prefix("Digit")).unwrap_or(&c).to_string(),
    }
}
impl Chord {
    pub fn parse(s: &str) -> Option<Chord> {
        match s.split_once('+') {
            Some((m, k)) => Some(Chord { m: Some(key_of(m.trim())?), k: key_of(k.trim())? }),
            None => Some(Chord { m: None, k: key_of(s.trim())? }),
        }
    }
    pub fn label(&self) -> String {
        match self.m {
            Some(m) => format!("{}+{}", key_label(m), key_label(self.k)),
            None => key_label(self.k),
        }
    }
    fn text(&self) -> String {
        match self.m {
            Some(m) => format!("{}+{}", code(m), code(self.k)),
            None => code(self.k),
        }
    }
}
impl Bind {
    pub fn label(&self) -> String {
        match self {
            Bind::Key(c) => c.label(),
            Bind::Btn(b) => format!("button {b}"),
        }
    }
    fn text(&self) -> String {
        match self {
            Bind::Key(c) => c.text(),
            Bind::Btn(b) => format!("button {b}"),
        }
    }
    fn parse(s: &str) -> Option<Bind> {
        match s.trim().strip_prefix("button") {
            Some(n) => n.trim().parse().ok().map(Bind::Btn),
            None => Chord::parse(s).map(Bind::Key),
        }
    }
}

/// The axes hotas.rs reads: the stick's roll, pitch, throttle and twist, the pedals' rudder and toe brakes; each a
/// device axis (numbered from 0) and whether it is inverted.
pub const AXES: [&str; 7] = ["roll", "pitch", "throttle", "twist", "rudder", "brake_left", "brake_right"];

/// Each axis's dead zone and curve by default: hotas.js's (0.04 the stick, 0.06 the twist and the rudder; linear).
pub const SHAPE: [(f64, f64); 7] =
    [(0.04, 0.0), (0.04, 0.0), (0.0, 0.0), (0.06, 0.0), (0.06, 0.0), (0.0, 0.0), (0.0, 0.0)];

/// The bindings in force.
#[derive(Resource, Clone)]
pub struct Binds {
    /// per action (the index of [`DEFS`])
    pub map: Vec<Vec<Bind>>,
    /// per HOTAS slot (the index of [`SLOTS`]): its button
    pub slots: [usize; 14],
    /// per axis (the index of [`AXES`]): its device axis (`None`: the default guess, hotas.rs `twist_axis` for the
    /// twist) and whether it is inverted
    pub axes: [(Option<usize>, bool); 7],
    /// per axis: its dead zone and curve (roll, pitch, twist and rudder; [`SHAPE`] by default)
    pub shape: [(f64, f64); 7],
    /// where they were loaded from and what the load said
    pub file: Option<std::path::PathBuf>,
    pub note: String,
}

impl Binds {
    pub fn defaults() -> Binds {
        Binds {
            map: DEFS
                .iter()
                .map(|d| {
                    let mut v: Vec<Bind> = d.keys.iter().filter_map(|k| Chord::parse(k).map(Bind::Key)).collect();
                    v.extend(d.buttons.iter().map(|b| Bind::Btn(*b)));
                    v
                })
                .collect(),
            slots: std::array::from_fn(|i| i),
            axes: [
                (Some(0), false),
                (Some(1), false),
                (Some(2), false),
                (None, false),
                (Some(2), false),
                (Some(1), false),
                (Some(0), false),
            ],
            shape: SHAPE,
            file: None,
            note: String::new(),
        }
    }
    pub fn index(a: Act) -> usize {
        DEFS.iter().position(|d| d.act == a).unwrap_or(0)
    }

    /// `bindings.txt` beside the program.
    pub fn path() -> Option<std::path::PathBuf> {
        std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("bindings.txt")))
    }

    /// The defaults with the file's lines on top (a line that does not read is skipped and counted).
    pub fn load() -> Binds {
        let mut b = Binds::defaults();
        b.file = Binds::path();
        let Some(text) = b.file.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) else {
            b.note = "no bindings.txt: the defaults".into();
            return b;
        };
        let (mut read, mut bad) = (0, 0);
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let ok = (|| {
                let (head, rest) = line.split_once('=')?;
                let mut head = head.split_whitespace();
                let (kind, name) = (head.next()?, head.next()?);
                match kind {
                    "act" => {
                        let i = DEFS.iter().position(|d| d.id == name)?;
                        let v: Option<Vec<Bind>> =
                            rest.split(',').map(str::trim).filter(|s| !s.is_empty()).map(Bind::parse).collect();
                        b.map[i] = v?;
                    }
                    "slot" => {
                        let i = SLOTS.iter().position(|s| s.0 == name)?;
                        b.slots[i] = rest.trim().parse().ok()?;
                    }
                    "shape" => {
                        let i = AXES.iter().position(|s| *s == name)?;
                        let mut w = rest.split_whitespace();
                        b.shape[i] = (w.next()?.parse().ok()?, w.next()?.parse().ok()?);
                    }
                    "axis" => {
                        let i = AXES.iter().position(|s| *s == name)?;
                        let mut w = rest.split_whitespace();
                        let n = w.next()?;
                        b.axes[i].0 = if n == "auto" { None } else { Some(n.parse().ok()?) };
                        b.axes[i].1 = w.next() == Some("inverted");
                    }
                    _ => return None,
                }
                Some(())
            })();
            if ok.is_some() {
                read += 1;
            } else {
                bad += 1;
            }
        }
        b.note = format!(
            "bindings.txt: {read} lines read{}",
            if bad > 0 { format!(", {bad} not understood") } else { String::new() }
        );
        b
    }

    pub fn save(&self) -> Result<(), String> {
        let mut out = String::from(
            "# NGC-1980 native: the bindings (F9 in the game shows and changes them). One line per action:\n\
             #   act <name> = <key or Modifier+Key>, button <n>, ...   (an empty list: unbound)\n\
             #   slot <name> = <button>   (the JS's HOTAS slots)      axis <name> = <device axis | auto> [inverted]\n\
             # Delete this file for the defaults.\n",
        );
        for (d, v) in DEFS.iter().zip(&self.map) {
            let list: Vec<String> = v.iter().map(Bind::text).collect();
            out += &format!("act {} = {}\n", d.id, list.join(", "));
        }
        for (s, b) in SLOTS.iter().zip(self.slots) {
            out += &format!("slot {} = {b}\n", s.0);
        }
        for (a, (n, inv)) in AXES.iter().zip(self.axes) {
            let n = n.map_or("auto".to_string(), |n| n.to_string());
            out += &format!("axis {a} = {n}{}\n", if inv { " inverted" } else { "" });
        }
        for (a, (d, c)) in AXES.iter().zip(self.shape) {
            out += &format!("shape {a} = {d} {c}\n");
        }
        let p = self.file.clone().or_else(Binds::path).ok_or("no folder for bindings.txt")?;
        std::fs::write(&p, out).map_err(|e| format!("{}: {e}", p.display()))
    }
}

/// This frame's controls: the actions held and pressed in the craft the player is in, the key codes the craft's
/// game is handed, and the HOTAS as hotas.js reports it.
#[derive(Resource, Default)]
pub struct Ctl {
    pub craft: u8,
    pub held: Vec<bool>,
    pub pressed: Vec<bool>,
    /// the game's key codes: held, and pressed this frame (the actions' codes and the keys no action claims)
    pub codes_held: Vec<&'static str>,
    pub codes_pressed: Vec<&'static str>,
    /// hotas.js `CTL.state` (polled once a frame, here)
    pub st: HotasState,
    /// the stick's buttons now (for the screen and the bindings)
    pub buttons: Vec<bool>,
    prev_buttons: Vec<bool>,
    /// the keyboard is the bindings screen's while it is open: no action is held or pressed
    pub blocked: bool,
    /// actions scripted for a picture run (`--act frame:name`): pressed at those frames
    pub script: Vec<(u32, usize)>,
    /// the HUD's key line for the craft (from the bindings in force)
    pub keyline: String,
    /// the actions as held whether or not the screen blocks them (the screen lights its rows with them)
    pub lit: Vec<bool>,
    /// actions the test menu presses: pressed at the next read
    pub inject: Vec<usize>,
    /// seconds the key help still shows (after taking a craft; F12 held shows it too)
    help_t: f32,
    help_held: bool,
    frame: u32,
}

impl Ctl {
    pub fn scripted(script: Vec<(u32, usize)>) -> Ctl {
        Ctl { script, ..Ctl::default() }
    }
    pub fn held(&self, a: Act) -> bool {
        self.held.get(Binds::index(a)).copied().unwrap_or(false)
    }
    pub fn pressed(&self, a: Act) -> bool {
        self.pressed.get(Binds::index(a)).copied().unwrap_or(false)
    }
    /// The HUD's key help: shown for a while after taking a craft and while F12 is held (the settings say how long).
    /// The key help is on the HUD (ten seconds after taking a craft, F12 held).
    pub fn help(&self) -> &str {
        if self.help_t > 0.0 || self.help_held { &self.keyline } else { "" }
    }
    pub fn prev_button(&self, b: usize) -> bool {
        self.prev_buttons.get(b).copied().unwrap_or(false)
    }
    pub fn raw_held(&self, _b: &Binds, i: usize) -> bool {
        self.lit.get(i).copied().unwrap_or(false)
    }
    pub fn codes_held_ref(&self) -> Vec<&str> {
        self.codes_held.clone()
    }
    pub fn codes_pressed_owned(&self) -> Vec<String> {
        self.codes_pressed.iter().map(|s| s.to_string()).collect()
    }
}

/// PreUpdate, after the keyboard and the scripted keys: the HOTAS polled, and the actions of the craft the player is
/// in from the keys and the buttons.
pub fn read(
    keys: Res<ButtonInput<KeyCode>>,
    active: Option<Res<Active>>,
    binds: Res<Binds>,
    mut hotas: ResMut<Hotas>,
    mut ctl: ResMut<Ctl>,
    real: Res<Time<Real>>,
) {
    let craft = active.map_or(HUEY, |a| craft_of(*a));
    // soldier1: on foot with the new soldier on, his actions are read beside the program's
    let craft = if craft == FOOT && crate::soldierfoot::on() { FOOT | SOLDIER } else { craft };
    let active_changed = ctl.craft != craft;
    if active_changed || ctl.frame == 0 {
        ctl.help_t = crate::testui::settings().help;
    }
    ctl.help_t -= real.delta_secs();
    ctl.frame += 1;
    ctl.craft = craft;
    hotas.slots = binds.slots;
    hotas.axis_map = binds.axes;
    hotas.shape = binds.shape;
    ctl.st = hotas.poll();
    ctl.prev_buttons = std::mem::take(&mut ctl.buttons);
    ctl.buttons = hotas.stick_buttons.clone();
    let n = DEFS.len();
    let (mut held, mut pressed) = (vec![false; n], vec![false; n]);
    let mine = |i: usize| DEFS[i].crafts & craft != 0;
    // a chord with its modifier held hides the plain bindings of its key in this craft, and while its key is down
    // the modifier is the chord's and not its own plain binding (RCtrl is collective down and the trim's modifier)
    let chorded = |k: KeyCode| {
        (0..n).filter(|&i| mine(i)).any(|i| {
            binds.map[i].iter().any(|b| {
                matches!(b, Bind::Key(c) if (c.k == k && c.m.is_some_and(|m| keys.pressed(m)))
                    || (c.m == Some(k) && keys.pressed(c.k)))
            })
        })
    };
    {
        for i in (0..n).filter(|&i| mine(i)) {
            for b in &binds.map[i] {
                match *b {
                    Bind::Key(c) => {
                        let ok = match c.m {
                            Some(m) => keys.pressed(m),
                            None => !chorded(c.k),
                        };
                        held[i] |= ok && keys.pressed(c.k);
                        pressed[i] |= ok && keys.just_pressed(c.k);
                    }
                    Bind::Btn(k) => {
                        let now = ctl.buttons.get(k).copied().unwrap_or(false);
                        held[i] |= now;
                        pressed[i] |= now && !ctl.prev_buttons.get(k).copied().unwrap_or(false);
                    }
                }
            }
        }
        let f = ctl.frame;
        for &(at, i) in &ctl.script {
            if at == f && i < n {
                pressed[i] = true;
                held[i] = true;
            }
        }
    }
    ctl.lit = held.clone();
    if ctl.blocked {
        held.fill(false);
        pressed.fill(false);
        // (the screen opens itself from a scripted press: let a scripted Screen through)
        let f = ctl.frame;
        let scr = Binds::index(Act::Screen);
        if ctl.script.iter().any(|&(at, i)| at == f && i == scr) {
            pressed[scr] = true;
        }
    }
    for i in std::mem::take(&mut ctl.inject) {
        if i < n {
            pressed[i] = true;
            held[i] = true;
        }
    }
    // the game's codes: each action's own, then every key no action of the craft claims, unless its code is one an
    // action hands the game
    let (mut ch, mut cp) = (Vec::new(), Vec::new());
    if !ctl.blocked {
        let mut claimed: Vec<KeyCode> = Vec::new();
        let mut reserved: Vec<&str> = Vec::new();
        for i in (0..n).filter(|&i| mine(i)) {
            for b in &binds.map[i] {
                if let Bind::Key(c) = b {
                    claimed.push(c.k);
                }
            }
            for (who, js) in DEFS[i].js {
                if who & craft != 0 {
                    reserved.push(js);
                    if held[i] && !ch.contains(js) {
                        ch.push(*js);
                    }
                    if pressed[i] && !cp.contains(js) {
                        cp.push(*js);
                    }
                }
            }
        }
        for k in keys.get_pressed() {
            let Some(c) = code_static(*k) else { continue };
            if !claimed.contains(k) && !reserved.contains(&c) {
                if keys.just_pressed(*k) {
                    cp.push(c);
                }
                ch.push(c);
            }
        }
    }
    if ctl.keyline.is_empty() || binds.is_changed() || active_changed {
        ctl.keyline = key_line(&binds, craft);
    }
    ctl.help_held = held[Binds::index(Act::Help)] || ctl.lit.get(Binds::index(Act::Help)).copied().unwrap_or(false);
    HELP_SHOWN.store(!ctl.help().is_empty(), std::sync::atomic::Ordering::Relaxed);
    ctl.held = held;
    ctl.pressed = pressed;
    ctl.codes_held = ch;
    ctl.codes_pressed = cp;
}

/// A HUD key line from the bindings in force: the first key of each group's actions and a word for them ("K/J sight
/// down/up").
pub fn line(binds: &Binds, items: &[(&[Act], &str)]) -> String {
    let first = |a: Act| {
        binds.map[Binds::index(a)].iter().find(|b| matches!(b, Bind::Key(_))).map_or("-".to_string(), |b| b.label())
    };
    let v: Vec<String> = items
        .iter()
        .map(|(acts, w)| format!("{} {w}", acts.iter().map(|a| first(*a)).collect::<Vec<_>>().join("/")))
        .collect();
    v.join("  ")
}

/// The HUD's key line for a craft.
pub fn key_line(binds: &Binds, craft: u8) -> String {
    let common: &[(&[Act], &str)] =
        &[(&[View], "view"), (&[HatMode], "hat mode"), (&[Renew], "new craft"), (&[Screen], "bindings")];
    let own: &[(&[Act], &str)] = match craft {
        HUEY => &[
            (&[StickFwd, StickAft, StickLeft, StickRight], "cyclic"),
            (&[PedalLeft, PedalRight], "pedals"),
            (&[CollUp, CollDown], "collective"),
            (&[Sas], "assist"),
            (&[Engine], "engine"),
            (&[GripUp, GripDown], "throttle"),
            (&[Starter], "starter"),
            (&[Fire], "gun"),
            (&[Rockets], "rockets"),
            (&[Bombs], "bombs"),
            (&[Sight], "sight"),
            (&[SightDown, SightUp], "sight down/up"),
            (&[Trim, TrimReset], "trim/reset"),
            (&[GetOut], "out on foot"),
        ],
        HORNET | TOMCAT => &[
            (&[StickFwd, StickAft, StickLeft, StickRight], "stick"),
            (&[PedalLeft, PedalRight], "rudder"),
            (&[ThrUp, ThrDown, ThrIdle], "throttle/idle"),
            (&[Gear], "gear"),
            (&[Flaps, FlapsUp, FlapsDown], "flaps/up/down"),
            (&[Hook], "hook"),
            (&[SpeedBrake], "speed brake"),
            (&[WheelBrakes, ParkBrake], "brakes/park"),
            (&[Engine], "engines"),
            (&[Missile, Fire], "missile/gun"),
            (&[SweepFwd, SweepAft], "sweep"),
            (&[SeatNext], "seat"),
            (&[Trim, TrimReset], "trim/reset"),
            (&[Catapult], "cat"),
            (&[GetOut], "UH-1H"),
            (&[Eject], "x3 eject"),
        ],
        _ => &[
            (&[CraftHuey, CraftM151, CraftM35, CraftM60, CraftM113, CraftHornet, CraftTomcat, CraftFoot], "crafts"),
            (&[GetOut], "out on foot"),
            (&[SeatPrev, SeatNext], "seats"),
            (&[ParkBrake], "parking brake"),
        ],
    };
    // (the Hornet has no sweep and one seat, the Tomcat no bomb)
    let own: Vec<(&[Act], &str)> =
        own.iter().copied().filter(|(a, _)| a.iter().all(|a| DEFS[Binds::index(*a)].crafts & craft != 0)).collect();
    format!("{}  {}  hat or right mouse: look", line(binds, &own), line(binds, common))
}

/// Every binding of an action, as the screen lists them ("K, RCtrl+K, button 9" or "unbound").
pub fn keys_and_buttons(binds: &Binds, i: usize) -> String {
    let v: Vec<String> = binds.map[i].iter().map(Bind::label).collect();
    if v.is_empty() { "unbound".into() } else { v.join(", ") }
}
