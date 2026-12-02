//! The bindings and test screen (F9 over the game, in every craft): three pages, Tab between them.
//!
//! 1. **Bindings** of the craft the player is in: every action with its keys and HOTAS buttons, lit while it is held,
//!    then the JS's fourteen HOTAS slots with their buttons and what each does here. Enter (replace) or Insert (add)
//!    and then a key, a modifier with a key, a modifier alone (pressed and let go) or a HOTAS button binds it; Delete
//!    unbinds; Home gives the row its defaults; End twice gives every binding its default. Every change is saved at
//!    once to `bindings.txt` beside the program (binds.rs).
//! 2. **Axes and devices**: each axis as a bar, the device's raw reading and what the craft is handed (dead zone,
//!    curve, the trimmer, the steering wheel of steer.rs); Enter and then a movement binds an axis, I inverts it; the
//!    devices found, their buttons held and the hat.
//! 3. **Test menu**: into any craft, the Huey onto the pad, the ALBATROSS's deck or the air base, the look's switches
//!    that change while it runs, the frame time in the corner (also F11), and the entries other parts of the program
//!    add with [`entry`].
//!
//! While the screen is open the keyboard is the screen's (binds.rs `Ctl::blocked`): the craft gets no keys; the HOTAS
//! still flies it.

use crate::binds::{self, AXES, Bind, Binds, Chord, Ctl, DEFS, SLOTS};
use crate::hotas::Hotas;
use bevy::prelude::*;
use std::collections::VecDeque;

/// Rows on the screen at once.
const ROWS: usize = 36;
const PAGES: [&str; 5] = ["PAUSED", "BINDINGS", "AXES AND DEVICES", "TEST MENU", "SETTINGS"];
const MENU: [&str; 6] = ["resume", "bindings", "axes and devices", "test menu", "settings", "quit the program"];

/// The settings saved beside the program (`settings.txt`), read at start: the field of view of every seat and chase
/// view (degrees), the mouse's look sensitivity (1 = the JS's 0.0025 rad a pixel), the master volume (at once;
/// the pause ducks it), vertical sync (play; a picture run keeps it off), the look's
/// level (at the next start), and how long the key help shows after taking a craft (s; F12 held shows it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub fov: f32,
    pub sens: f32,
    pub volume: f32,
    pub vsync: bool,
    pub look: u8,
    pub help: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { fov: 60.0, sens: 1.0, volume: 1.0, vsync: true, look: 17, help: 10.0 }
    }
}
static SETTINGS: std::sync::Mutex<Option<Settings>> = std::sync::Mutex::new(None);
const SET_NAMES: [&str; 6] = ["fov", "sensitivity", "volume", "vsync", "look", "help"];

fn settings_path() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("settings.txt")))
}
/// The settings in force (read from `settings.txt` the first time).
pub fn settings() -> Settings {
    let mut g = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    *g.get_or_insert_with(|| {
        let mut st = Settings::default();
        let text = settings_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        for l in text.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "fov" => st.fov = v.parse().unwrap_or(st.fov),
                "sensitivity" => st.sens = v.parse().unwrap_or(st.sens),
                "volume" => st.volume = v.parse().unwrap_or(st.volume),
                "vsync" => st.vsync = v == "on",
                "look" => st.look = v.parse().unwrap_or(st.look),
                "help" => st.help = v.parse().unwrap_or(st.help),
                _ => {}
            }
        }
        st
    })
}
fn set_settings(st: Settings) -> String {
    *SETTINGS.lock().unwrap_or_else(|e| e.into_inner()) = Some(st);
    let text = format!(
        "# NGC-1980 native: the settings (Escape > settings in the game). Delete this file for the defaults.\n\
         fov = {}\nsensitivity = {}\nvolume = {}\nvsync = {}\nlook = {}\nhelp = {}\n",
        st.fov,
        st.sens,
        st.volume,
        if st.vsync { "on" } else { "off" },
        st.look,
        st.help
    );
    match settings_path().map(|p| std::fs::write(p, text)) {
        Some(Ok(())) => "  (saved)".into(),
        _ => "  (NOT SAVED)".into(),
    }
}
/// The field of view of every seat and chase view (degrees).
pub fn fov() -> f32 {
    settings().fov
}
/// The mouse look's sensitivity (1 = the JS's).
pub fn sens() -> f32 {
    settings().sens
}

static TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PAUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The screen is open: the keyboard and the mouse are its (for input read outside binds.rs: foot.rs). One frame late
/// at most.
pub fn taken() -> bool {
    TAKEN.load(std::sync::atomic::Ordering::Relaxed)
}
/// The game is paused (Escape), for a system that must still run while it is (foot.rs: the cursor let go).
pub fn paused() -> bool {
    PAUSED.load(std::sync::atomic::Ordering::Relaxed)
}

/// The share of the volume the pause leaves (the game's sound ducked under the menu).
const DUCK: f32 = 0.15;
static VOLUME: std::sync::Mutex<(f32, bool)> = std::sync::Mutex::new((1.0, false));

/// The sound's master volume: the settings' (or `--volume`) at once when it changes, ducked to [`DUCK`] while paused.
pub fn duck(sound: Option<ResMut<crate::sound::Sound>>, screen: Res<Screen>, mut st: Local<Option<(f32, f32, f32)>>) {
    let Some(mut s) = sound else { return };
    let set = settings().volume;
    let (base, seen, applied) = st.get_or_insert((s.volume(), set, s.volume()));
    if (set - *seen).abs() > 1e-6 {
        *seen = set;
        *base = set;
    }
    let want = if screen.paused { *base * DUCK } else { *base };
    if (want - *applied).abs() > 1e-6 {
        s.set_volume(want);
        *applied = want;
    }
    *VOLUME.lock().unwrap_or_else(|e| e.into_inner()) = (want, screen.paused);
}

/// Run condition: the game is not paused (Escape).
pub fn running(s: Option<Res<Screen>>) -> bool {
    s.is_none_or(|s| !s.paused)
}

/// An entry of the test menu: a label on a page (the menu groups entries by it) and what it does.
pub struct Entry {
    pub page: &'static str,
    pub label: String,
    pub run: fn(&mut World),
}

/// The test menu's entries.
#[derive(Resource, Default)]
pub struct Entries(pub Vec<Entry>);

/// Adds an entry to the test menu (the call other parts of the program make, e.g. the sound board, the effects'
/// cases): `testui::entry(app, "sound", "the sound board", |world| { ... })`. `run` gets the whole world; the screen
/// stays open unless it closes it ([`close`]).
pub fn entry(app: &mut App, page: &'static str, label: impl Into<String>, run: fn(&mut World)) {
    let label = label.into();
    app.world_mut().get_resource_or_insert_with(Entries::default).0.push(Entry { page, label, run });
}

/// What the next input binds.
#[derive(Clone, Debug)]
enum Capture {
    /// an action (its index in DEFS); true: added to its bindings, false: replacing them
    Act(usize, bool),
    Slot(usize),
    /// an axis, with every device's axes when the capture began
    Axis(usize, Vec<Vec<f64>>),
}

/// The screen's state.
#[derive(Resource, Default)]
pub struct Screen {
    pub open: bool,
    /// Escape: the simulation, the war and the effects stand still while the menu is open
    pub paused: bool,
    pub page: usize,
    sel: [usize; 5],
    /// the first row shown (the mouse's rows are counted from it)
    top: usize,
    capture: Option<Capture>,
    /// a modifier pressed during a capture, and whether another key came with it
    held_mod: Option<(KeyCode, bool)>,
    pub msg: String,
    pub frame_time: bool,
    confirm_all: bool,
    run: Option<usize>,
    /// the last two seconds' frame times (ms)
    ms: VecDeque<(f32, f32)>,
    /// for the report: times opened, pages shown, bindings changed
    pub opened: u32,
    pub pages_seen: [bool; 5],
    quit: bool,
    pub changed: u32,
    pub ran: Vec<String>,
}

#[derive(Component)]
pub struct Panel;
#[derive(Component)]
pub struct Line(usize);
#[derive(Component)]
pub struct FrameText;

/// Startup: the panel (hidden), its lines, the frame time's corner, the built-in entries.
pub fn init(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(6),
                top: percent(4),
                width: percent(88),
                height: percent(92),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(14)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.03, 0.96)),
            Visibility::Hidden,
            GlobalZIndex(10),
            Panel,
        ))
        .with_children(|p| {
            for i in 0..ROWS + 3 {
                p.spawn((
                    Text::new(""),
                    TextFont { font_size: FontSize::Px(if i == 0 { 19.0 } else { 15.5 }), ..default() },
                    TextColor(Color::WHITE),
                    Line(i),
                    Interaction::default(),
                ));
            }
        });
    commands.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(16.0), ..default() },
        TextColor(Color::srgb(1.0, 0.95, 0.4)),
        Node { position_type: PositionType::Absolute, top: px(10), right: px(14), ..default() },
        GlobalZIndex(11),
        FrameText,
    ));
}

/// The interface scaled with the window's height (its text was 17 pixels at any size): 1 at 1080.
pub fn scale_ui(windows: Query<&Window>, mut ui: ResMut<UiScale>) {
    let Some(w) = windows.iter().next() else { return };
    let k = (w.height() / 1080.0).clamp(0.5, 4.0);
    if (ui.0 - k).abs() > 1e-3 {
        ui.0 = k;
    }
}

/// Closes the screen (for an entry that hands the player somewhere).
pub fn close(world: &mut World) {
    world.resource_mut::<Screen>().open = false;
    TAKEN.store(false, std::sync::atomic::Ordering::Relaxed);
    world.resource_mut::<Ctl>().blocked = false;
}

fn press(world: &mut World, a: binds::Act) {
    close(world);
    world.resource_mut::<Ctl>().inject.push(Binds::index(a));
}

fn huey_to(world: &mut World, at: Option<(f64, f64, f64)>, deck: bool) {
    close(world);
    let Some(mut host) = world.remove_non_send::<crate::hueyworld::HueyHost>() else { return };
    {
        let ground = world.resource::<crate::huey::Ground>();
        let mut zone = ground.0.lock().expect("ground");
        if deck {
            if !host.put_on_deck(&mut zone) {
                host.put_at(&mut zone, None);
            }
        } else {
            host.put_at(&mut zone, at);
        }
    }
    world.insert_non_send(host);
    if world.get_resource::<crate::drive::Active>().is_some_and(|a| *a != crate::drive::Active::Huey) {
        world.resource_mut::<Ctl>().inject.push(Binds::index(binds::Act::CraftHuey));
    }
}

fn toggle_camera<C: Component + Default>(world: &mut World) {
    let mut q = world.query_filtered::<(Entity, Has<C>), crate::MainCam>();
    let list: Vec<(Entity, bool)> = q.iter(world).collect();
    for (e, has) in list {
        if has {
            world.entity_mut(e).remove::<C>();
        } else {
            world.entity_mut(e).insert(C::default());
        }
    }
}

fn toggle_sun(world: &mut World, contact: bool) {
    let mut q = world.query::<&mut DirectionalLight>();
    for mut l in q.iter_mut(world) {
        if contact {
            l.contact_shadows_enabled = !l.contact_shadows_enabled;
        } else {
            l.shadow_maps_enabled = !l.shadow_maps_enabled;
        }
    }
}

/// The built-in entries (main.rs adds them before any other part's).
pub fn builtins(app: &mut App) {
    use binds::Act as A;
    entry(app, "crafts", "into the UH-1H", |w| press(w, A::CraftHuey));
    entry(app, "crafts", "into the M151A2", |w| press(w, A::CraftM151));
    entry(app, "crafts", "into the M35A2", |w| press(w, A::CraftM35));
    entry(app, "crafts", "into the M60A3", |w| press(w, A::CraftM60));
    entry(app, "crafts", "into the M113A2", |w| press(w, A::CraftM113));
    entry(app, "crafts", "into the F/A-18A on cat 1", |w| press(w, A::CraftHornet));
    entry(app, "crafts", "into the F-14A on cat 1", |w| press(w, A::CraftTomcat));
    entry(app, "crafts", "out on foot (beside the landed UH-1H or a stopped vehicle)", |w| press(w, A::CraftFoot));
    entry(app, "crafts", "a new craft where this one started", |w| press(w, A::Renew));
    entry(app, "places", "the UH-1H on HOME ISLAND's pad", |w| huey_to(w, None, false));
    entry(app, "places", "the UH-1H on the ALBATROSS's deck", |w| huey_to(w, None, true));
    entry(app, "places", "the UH-1H on the air base's runway", |w| {
        let a = ngc_world::airbase::airbase();
        huey_to(w, Some((a.x, a.z, a.yaw)), false)
    });
    entry(app, "look", "bloom on / off", toggle_camera::<bevy::post_process::bloom::Bloom>);
    entry(app, "look", "anti-aliasing (TAA) on / off", toggle_camera::<bevy::anti_alias::taa::TemporalAntiAliasing>);
    entry(app, "look", "the sun's shadows on / off", |w| toggle_sun(w, false));
    entry(app, "look", "contact shadows on / off", |w| toggle_sun(w, true));
    entry(app, "screen", "frame time in the corner on / off (F11)", |w| {
        let mut s = w.resource_mut::<Screen>();
        s.frame_time = !s.frame_time;
    });
}

/// Runs the entry Enter chose (an exclusive system: an entry gets the whole world).
pub fn run_entry(world: &mut World) {
    let Some(i) = world.get_resource_mut::<Screen>().and_then(|mut s| s.run.take()) else { return };
    let Some((run, label)) = world.get_resource::<Entries>().and_then(|e| e.0.get(i).map(|e| (e.run, e.label.clone())))
    else {
        return;
    };
    info!("test menu: {label}");
    run(world);
    let mut s = world.resource_mut::<Screen>();
    s.msg = format!("done: {label}");
    s.ran.push(label);
}

/// What a row of the present page is.
#[derive(Clone)]
enum Row {
    Menu(usize),
    Set(usize),
    Head(String),
    Act(usize),
    Slot(usize),
    Axis(usize),
    Info(String),
    Entry(usize),
}

fn rows(page: usize, craft: u8, hotas: &Hotas, entries: &Entries) -> Vec<Row> {
    let mut out = Vec::new();
    match page {
        0 => out.extend((0..MENU.len()).map(Row::Menu)),
        4 => {
            out.push(Row::Head("SETTINGS (Left / Right change them; saved at once)".into()));
            out.extend((0..SET_NAMES.len()).map(Row::Set));
        }
        1 => {
            out.push(Row::Head(format!("ACTIONS OF THE {}", binds::craft_name(craft))));
            out.extend((0..DEFS.len()).filter(|&i| DEFS[i].crafts & craft != 0).map(Row::Act));
            out.push(Row::Head("HOTAS SLOTS (hotas.js DEF_BTN: what each does is the game's, per craft)".into()));
            out.extend((0..SLOTS.len()).map(Row::Slot));
        }
        2 => {
            out.push(Row::Head("AXES: device axis, raw reading, what the craft is handed".into()));
            out.extend((0..AXES.len()).map(Row::Axis));
            out.push(Row::Head("DEVICES".into()));
            if hotas.pads.is_empty() {
                out.push(Row::Info("none found: the keyboard flies".into()));
            }
            for (i, p) in hotas.pads.iter().enumerate() {
                let role = if Some(i) == hotas.stick {
                    "STICK"
                } else if Some(i) == hotas.pedals {
                    "PEDALS"
                } else {
                    "not used"
                };
                out.push(Row::Info(format!(
                    "{} [{:04x}:{:04x}] {role}: {} axes, {} buttons{}",
                    p.name,
                    p.vid,
                    p.pid,
                    p.axes.len(),
                    p.buttons.len(),
                    if p.reported { "" } else { "  (no report: is the window in front?)" }
                )));
                let held: Vec<String> =
                    p.buttons.iter().enumerate().filter(|(_, b)| **b).map(|(k, _)| k.to_string()).collect();
                let axes: Vec<String> = p.axes.iter().enumerate().map(|(k, v)| format!("{k}:{v:+.2}")).collect();
                out.push(Row::Info(format!(
                    "    axes {}   buttons held {}   hat {:+.0} {:+.0}",
                    axes.join(" "),
                    if held.is_empty() { "none".to_string() } else { held.join(" ") },
                    p.hat[0],
                    p.hat[1]
                )));
            }
        }
        _ => {
            let mut last = "";
            for (i, e) in entries.0.iter().enumerate() {
                if e.page != last {
                    out.push(Row::Head(e.page.to_uppercase()));
                    last = e.page;
                }
                out.push(Row::Entry(i));
            }
        }
    }
    out
}

fn selectable(r: &Row) -> bool {
    !matches!(r, Row::Head(_) | Row::Info(_))
}

/// An axis value as a bar: centred axes from -1 to 1 with the centre marked, the others from 0 to 1.
fn bar(v: f64, centred: bool) -> String {
    const W: usize = 24;
    let k = if centred { (v.clamp(-1.0, 1.0) + 1.0) / 2.0 } else { v.clamp(0.0, 1.0) };
    let n = (k * W as f64).round() as usize;
    let mut s: Vec<char> = (0..W).map(|i| if i < n { '#' } else { '-' }).collect();
    if centred {
        s[W / 2] = '|';
    }
    format!("[{}]", s.into_iter().collect::<String>())
}

/// The raw reading of an axis on its device (`None`: not there).
fn raw_axis(h: &Hotas, k: usize) -> Option<(usize, f64)> {
    let dev = if k < 4 { h.stick } else { h.pedals }?;
    let p = h.pads.get(dev)?;
    let def = [
        Some(0),
        Some(1),
        Some(2),
        (p.axes.len() > 3).then_some(if p.axes.len() < 6 { 3 } else { 5 }),
        Some(2),
        Some(1),
        Some(0),
    ];
    let n = h.axis_map[k].0.or(def[k])?;
    Some((n, *p.axes.get(n)?))
}

/// Update: F9 opens and closes; the keys work the screen while it is open; the rows are drawn; the frame time.
#[allow(clippy::too_many_arguments)]
pub fn update(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    mut ctl: ResMut<Ctl>,
    mut binds: ResMut<Binds>,
    hotas: Res<Hotas>,
    entries: Option<Res<Entries>>,
    flight: Option<Res<crate::huey::Flight>>,
    drive: Option<NonSend<crate::drive::Drive>>,
    mut panel: Single<&mut Visibility, With<Panel>>,
    mut lines: Query<(&Line, &mut Text, &mut TextColor), Without<FrameText>>,
    mut corner: Single<&mut Text, With<FrameText>>,
    (mut virt, mut exit, mut windows): (ResMut<Time<Virtual>>, MessageWriter<AppExit>, Query<&mut Window>),
    (clicks, scroll): (
        Query<(&Line, &Interaction), Changed<Interaction>>,
        Res<bevy::input::mouse::AccumulatedMouseScroll>,
    ),
) {
    let s = &mut *screen;
    // the frame time: mean and 99th percentile of the last two seconds
    let now = time.elapsed_secs();
    s.ms.push_back((now, time.delta_secs() * 1e3));
    while s.ms.front().is_some_and(|(t, _)| now - t > 2.0) {
        s.ms.pop_front();
    }
    if ctl.pressed(binds::Act::FrameTime) {
        s.frame_time = !s.frame_time;
    }
    corner.0 = if s.frame_time {
        let mut v: Vec<f32> = s.ms.iter().map(|x| x.1).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        let mean = v.iter().sum::<f32>() / v.len().max(1) as f32;
        let p99 = v.get(((v.len().max(1) - 1) as f32 * 0.99) as usize).copied().unwrap_or(0.0);
        format!("{mean:.2} ms ({:.0} fps)  p99 {p99:.2} ms", 1000.0 / mean.max(1e-3))
    } else {
        String::new()
    };

    if !s.open {
        let esc = keys.just_pressed(KeyCode::Escape) || ctl.pressed(binds::Act::Pause);
        if ctl.pressed(binds::Act::Screen) || esc {
            s.open = true;
            s.paused = esc;
            s.page = if esc { 0 } else { 1 };
            s.opened += 1;
            s.capture = None;
            s.msg.clear();
        }
    } else if s.capture.is_none() && (keys.just_pressed(KeyCode::F9) || keys.just_pressed(KeyCode::Escape)) {
        s.open = false;
    }
    if !s.open {
        s.paused = false;
    }
    if virt.is_paused() != s.paused {
        if s.paused {
            virt.pause();
        } else {
            virt.unpause();
        }
    }
    if std::mem::take(&mut s.quit) {
        exit.write(AppExit::Success);
    }
    ctl.blocked = s.open;
    TAKEN.store(s.open, std::sync::atomic::Ordering::Relaxed);
    PAUSED.store(s.paused, std::sync::atomic::Ordering::Relaxed);
    **panel = if s.open { Visibility::Inherited } else { Visibility::Hidden };
    if !s.open {
        return;
    }
    s.pages_seen[s.page] = true;
    let empty = Entries::default();
    let entries = entries.as_deref().unwrap_or(&empty);
    let craft = ctl.craft;
    let list = rows(s.page, craft, &hotas, entries);

    // ---- a capture: the next key, modifier, button or axis movement
    if let Some(cap) = s.capture.clone() {
        let mods = [
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::ShiftLeft,
            KeyCode::ShiftRight,
            KeyCode::AltLeft,
            KeyCode::AltRight,
        ];
        let mut got: Option<Bind> = None;
        if keys.just_pressed(KeyCode::Escape) {
            s.capture = None;
            s.msg = "nothing bound".into();
            return;
        }
        for k in keys.get_just_pressed() {
            if mods.contains(k) {
                s.held_mod = Some((*k, false));
            } else if binds::key_of(&binds::code(*k)).is_some() {
                let m = s.held_mod.filter(|(m, _)| keys.pressed(*m)).map(|(m, _)| m);
                if let Some(h) = &mut s.held_mod {
                    h.1 = true;
                }
                got = Some(Bind::Key(Chord { m, k: *k }));
            }
        }
        if got.is_none()
            && let Some((m, used)) = s.held_mod
            && keys.just_released(m)
        {
            s.held_mod = None;
            if !used {
                got = Some(Bind::Key(Chord { m: None, k: m }));
            }
        }
        if got.is_none()
            && let Some(b) = (0..ctl.buttons.len()).find(|&b| ctl.buttons[b] && !ctl.prev_button(b))
        {
            got = Some(Bind::Btn(b));
        }
        match (&cap, got) {
            (Capture::Act(i, add), Some(b)) => {
                if !*add {
                    binds.map[*i].clear();
                }
                if !binds.map[*i].contains(&b) {
                    binds.map[*i].push(b);
                }
                s.msg = format!("{}: {}", DEFS[*i].label, binds::keys_and_buttons(&binds, *i));
                s.capture = None;
                s.changed += 1;
            }
            (Capture::Slot(k), Some(Bind::Btn(b))) => {
                binds.slots[*k] = b;
                s.msg = format!("slot {} is button {b}", SLOTS[*k].0);
                s.capture = None;
                s.changed += 1;
            }
            (Capture::Axis(k, start), _) => {
                let moved = hotas
                    .pads
                    .iter()
                    .zip(start)
                    .find_map(|(p, st)| p.axes.iter().zip(st).position(|(a, b)| (a - b).abs() > 0.5));
                if let Some(n) = moved {
                    binds.axes[*k].0 = Some(n);
                    s.msg = format!("{} is axis {n}", AXES[*k]);
                    s.capture = None;
                    s.changed += 1;
                }
            }
            _ => {}
        }
        if s.capture.is_none() {
            s.held_mod = None;
            s.msg += &save(&binds);
        }
    } else {
        // ---- the screen's keys
        let sel = &mut s.sel[s.page];
        let n = list.len();
        let step = |sel: &mut usize, d: i32| {
            for _ in 0..n {
                *sel = (*sel as i32 + d).rem_euclid(n.max(1) as i32) as usize;
                if list.get(*sel).is_some_and(selectable) {
                    break;
                }
            }
        };
        if !list.get(*sel).is_some_and(selectable) {
            step(sel, 1);
        }
        // the mouse: a row under it is chosen, a click on it is Enter, the wheel scrolls
        let mut click = false;
        for (line, i) in &clicks {
            let r = s.top + line.0;
            if line.0 >= 1 && line.0 <= ROWS && list.get(r - 1).is_some_and(selectable) && *i != Interaction::None {
                *sel = r - 1;
                click |= *i == Interaction::Pressed;
            }
        }
        let wheel = scroll.delta.y;
        if wheel != 0.0 {
            for _ in 0..3 {
                step(sel, if wheel < 0.0 { 1 } else { -1 });
            }
        }
        if keys.just_pressed(KeyCode::ArrowDown) {
            step(sel, 1);
        }
        if keys.just_pressed(KeyCode::ArrowUp) {
            step(sel, -1);
        }
        if keys.just_pressed(KeyCode::PageDown) {
            for _ in 0..15 {
                step(sel, 1);
            }
        }
        if keys.just_pressed(KeyCode::PageUp) {
            for _ in 0..15 {
                step(sel, -1);
            }
        }
        let row = list.get(*sel).cloned();
        if keys.just_pressed(KeyCode::Tab) {
            s.page = s.page % (PAGES.len() - 1) + 1;
            s.confirm_all = false;
            return;
        }
        let enter = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) || click;
        let insert = keys.just_pressed(KeyCode::Insert);
        match row {
            Some(Row::Act(i)) if enter || insert => {
                s.capture = Some(Capture::Act(i, insert));
                s.msg =
                    format!("{}: press a key, a modifier with a key, or a HOTAS button (Escape: none)", DEFS[i].label);
            }
            Some(Row::Slot(k)) if enter => {
                s.capture = Some(Capture::Slot(k));
                s.msg = format!("slot {}: press a HOTAS button (Escape: none)", SLOTS[k].0);
            }
            Some(Row::Axis(k)) if enter => {
                let start = hotas.pads.iter().map(|p| p.axes.clone()).collect();
                s.capture = Some(Capture::Axis(k, start));
                s.msg = format!("{}: move the axis from one end to the other (Escape: none)", AXES[k]);
            }
            Some(Row::Entry(i)) if enter => s.run = Some(i),
            Some(Row::Menu(k)) if enter => match k {
                0 => s.open = false,
                5 => s.quit = true,
                k => s.page = k,
            },
            Some(Row::Set(k))
                if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowRight) || enter =>
            {
                let d = if keys.just_pressed(KeyCode::ArrowLeft) { -1.0 } else { 1.0 };
                let mut st = settings();
                match k {
                    0 => st.fov = (st.fov + 5.0 * d).clamp(40.0, 110.0),
                    1 => st.sens = ((st.sens + 0.1 * d) * 10.0).round().clamp(1.0, 50.0) / 10.0,
                    2 => st.volume = ((st.volume + 0.1 * d) * 10.0).round().clamp(0.0, 20.0) / 10.0,
                    3 => st.vsync = !st.vsync,
                    4 => st.look = (st.look as f32 + d).clamp(0.0, 17.0) as u8,
                    _ => st.help = (st.help + 5.0 * d).clamp(0.0, 60.0),
                }
                if k == 3 {
                    for mut w in &mut windows {
                        w.present_mode = if st.vsync {
                            bevy::window::PresentMode::AutoVsync
                        } else {
                            bevy::window::PresentMode::AutoNoVsync
                        };
                    }
                }
                s.msg = format!("{} changed", SET_NAMES[k]) + &set_settings(st);
            }
            _ => {}
        }
        if keys.just_pressed(KeyCode::Delete)
            && let Some(Row::Act(i)) = row
        {
            binds.map[i].clear();
            s.msg = format!("{}: unbound", DEFS[i].label) + &save(&binds);
            s.changed += 1;
        }
        // the dead zone (- / =) and the curve ([ / ]) of a centred axis
        if let Some(Row::Axis(k)) = row
            && [0, 1, 3, 4].contains(&k)
        {
            let (d, c) = binds.shape[k];
            let step = |code: KeyCode| keys.just_pressed(code) as i32 as f64;
            let nd = (d + 0.01 * (step(KeyCode::Equal) - step(KeyCode::Minus))).clamp(0.0, 0.3);
            let nc = (c + 0.1 * (step(KeyCode::BracketRight) - step(KeyCode::BracketLeft))).clamp(0.0, 1.0);
            if (nd, nc) != (d, c) {
                binds.shape[k] = ((nd * 100.0).round() / 100.0, (nc * 10.0).round() / 10.0);
                s.msg = format!("{}: dead zone {:.2}, curve {:.1}", AXES[k], binds.shape[k].0, binds.shape[k].1)
                    + &save(&binds);
                s.changed += 1;
            }
        }
        if keys.just_pressed(KeyCode::KeyI)
            && let Some(Row::Axis(k)) = row
        {
            binds.axes[k].1 = !binds.axes[k].1;
            s.msg =
                format!("{} {}", AXES[k], if binds.axes[k].1 { "inverted" } else { "not inverted" }) + &save(&binds);
            s.changed += 1;
        }
        if keys.just_pressed(KeyCode::Home) {
            let d = Binds::defaults();
            match row {
                Some(Row::Act(i)) => binds.map[i] = d.map[i].clone(),
                Some(Row::Slot(k)) => binds.slots[k] = d.slots[k],
                Some(Row::Axis(k)) => {
                    binds.axes[k] = d.axes[k];
                    binds.shape[k] = d.shape[k];
                }
                _ => {}
            }
            s.msg = "the row's defaults".to_string() + &save(&binds);
            s.changed += 1;
        }
        if keys.just_pressed(KeyCode::End) {
            if s.confirm_all {
                let file = binds.file.clone();
                *binds = Binds { file, note: "all defaults".into(), ..Binds::defaults() };
                s.msg = "every binding back to its default".to_string() + &save(&binds);
                s.confirm_all = false;
                s.changed += 1;
            } else {
                s.confirm_all = true;
                s.msg = "End again: every binding back to its default".into();
            }
        }
    }

    // ---- the lines
    let sel = s.sel[s.page];
    let top = sel.saturating_sub(ROWS / 2).min(list.len().saturating_sub(ROWS));
    s.top = top;
    let st = &ctl.st;
    let shaped = |k: usize| -> (f64, bool) {
        let (sx, sy) = st.stick.map_or((0.0, 0.0), |s| (s.0.unwrap_or(0.0), s.1.unwrap_or(0.0)));
        match k {
            0 => (sx, true),
            1 => (sy, true),
            2 => (st.throttle.unwrap_or(0.0), false),
            3 | 4 => (st.rudder.unwrap_or(0.0), true),
            5 => (st.brake_l.unwrap_or(0.0), false),
            _ => (st.brake_r.unwrap_or(0.0), false),
        }
    };
    let extra = {
        let mut v = Vec::new();
        if let Some(f) = &flight {
            v.push(format!("the Huey's {}", f.trim.line()));
        }
        if let Some(d) = &drive {
            v.push(format!(
                "steering (steer.rs): M151A2 wheel {:+.2}, M35A2 {:+.2}, M60A3 yoke {:+.2}, M113A2 laterals {:+.2}",
                d.wheels[0].u, d.wheels[1].u, d.tillers[0].u, d.tillers[1].u
            ));
        }
        v.join("     ")
    };
    for (line, mut text, mut color) in &mut lines {
        let i = line.0;
        let (t, c) = if i == 0 {
            let tabs: Vec<String> = PAGES
                .iter()
                .enumerate()
                .map(|(k, p)| if k == s.page { format!("[{}]", p) } else { p.to_string() })
                .collect();
            (format!("{}   -   {}", binds::craft_name(craft), tabs.join("   ")), Color::srgb(0.95, 0.85, 0.4))
        } else if i == ROWS + 1 {
            (
                format!("{}{}", if s.page == 2 { extra.clone() + "     " } else { String::new() }, binds.note.clone()),
                Color::srgb(0.6, 0.7, 0.75),
            )
        } else if i == ROWS + 2 {
            let help = match s.page {
                0 => "Up/Down choose  Enter",
                1 => "Up/Down choose  Enter rebind  Insert add  Delete unbind  Home row default  End x2 all defaults",
                2 => "Up/Down choose  Enter: move an axis to bind it  I invert  -/= dead zone  [/] curve  Home default",
                4 => "Up/Down choose  Left/Right change",
                _ => "Up/Down choose  Enter run",
            };
            (
                format!("{help}  Tab page  F9/Esc close      {}", s.msg),
                if s.capture.is_some() { Color::srgb(1.0, 0.6, 0.3) } else { Color::srgb(0.75, 0.75, 0.75) },
            )
        } else {
            let r = top + i - 1;
            match list.get(r) {
                None => (String::new(), Color::WHITE),
                Some(row) => {
                    let mark = if r == sel { "> " } else { "   " };
                    let base = if r == sel { Color::srgb(1.0, 0.9, 0.3) } else { Color::WHITE };
                    match row {
                        Row::Head(h) => (h.clone(), Color::srgb(0.55, 0.75, 0.9)),
                        Row::Info(t) => (t.clone(), Color::srgb(0.8, 0.8, 0.8)),
                        Row::Act(k) => {
                            let lit = ctl.held.get(*k).copied().unwrap_or(false) || ctl.raw_held(&binds, *k);
                            let col = if lit { Color::srgb(0.4, 1.0, 0.45) } else { base };
                            (
                                format!(
                                    "{mark}{}{}   {}",
                                    DEFS[*k].label,
                                    if lit { "  [ON]" } else { "" },
                                    binds::keys_and_buttons(&binds, *k)
                                ),
                                col,
                            )
                        }
                        Row::Slot(k) => {
                            let b = binds.slots[*k];
                            let lit = ctl.buttons.get(b).copied().unwrap_or(false);
                            (
                                format!(
                                    "{mark}slot {}: button {b}{}   {}",
                                    SLOTS[*k].0,
                                    if lit { "  [ON]" } else { "" },
                                    SLOTS[*k].1
                                ),
                                if lit { Color::srgb(0.4, 1.0, 0.45) } else { base },
                            )
                        }
                        Row::Axis(k) => {
                            let (v, centred) = shaped(*k);
                            let raw = raw_axis(&hotas, *k);
                            let (n, inv) = binds.axes[*k];
                            (
                                format!(
                                    "{mark}{:<11} axis {}{}{}   raw {}   handed {:+.2} {}",
                                    AXES[*k],
                                    n.map_or("auto".into(), |n| n.to_string()),
                                    if inv { " inverted" } else { "" },
                                    if [0, 1, 3, 4].contains(k) {
                                        format!(", dead zone {:.2} curve {:.1}", binds.shape[*k].0, binds.shape[*k].1)
                                    } else {
                                        String::new()
                                    },
                                    raw.map_or("--".into(), |(_, r)| format!("{r:+.2} {}", bar(r, true))),
                                    v,
                                    bar(v, centred)
                                ),
                                base,
                            )
                        }
                        Row::Entry(k) => (format!("{mark}{}", entries.0[*k].label), base),
                        Row::Menu(k) => (format!("{mark}{}", MENU[*k]), base),
                        Row::Set(k) => {
                            let st = settings();
                            let v = match k {
                                0 => format!("{:.0} deg (every seat and chase view)", st.fov),
                                1 => format!("{:.1} x (the mouse look)", st.sens),
                                2 => format!("{:.1}", st.volume),
                                3 => (if st.vsync { "on" } else { "off" }).to_string(),
                                4 => format!("{} of 17 (at the next start)", st.look),
                                _ => format!("{:.0} s after taking a craft (F12 held: always)", st.help),
                            };
                            (format!("{mark}{:<14} {v}", SET_NAMES[*k]), base)
                        }
                    }
                }
            }
        };
        text.0 = t;
        color.0 = c;
    }
}

fn save(b: &Binds) -> String {
    match b.save() {
        Ok(()) => "  (saved)".into(),
        Err(e) => format!("  (NOT SAVED: {e})"),
    }
}

/// The report's lines.
pub fn summary(s: &Screen, b: &Binds, entries: Option<&Entries>, ctl: &Ctl) -> String {
    let vol = *VOLUME.lock().unwrap_or_else(|e| e.into_inner());
    format!(
        "controls: the player in the {}{}; key help {}\ntestui: screen {} (opened {} times), pages seen: {}; bindings changed {}; {}; test menu: {} entries, ran: {}; the sound at {:.0} %{}\n",
        binds::craft_name(ctl.craft),
        if s.paused { ", PAUSED" } else { "" },
        if ctl.help().is_empty() { "hidden" } else { "shown" },
        if s.open { format!("OPEN on page {} ({})", s.page + 1, PAGES[s.page]) } else { "closed".into() },
        s.opened,
        PAGES.iter().zip(s.pages_seen).filter(|(_, v)| *v).map(|(p, _)| *p).collect::<Vec<_>>().join(", "),
        s.changed,
        b.note,
        entries.map_or(0, |e| e.0.len()),
        if s.ran.is_empty() { "none".to_string() } else { s.ran.join("; ") },
        vol.0 * 100.0,
        if vol.1 { " (ducked by the pause)" } else { "" },
    )
}
