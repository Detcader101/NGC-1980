//! (arenaview1) The seat's YAML on the second monitor, drawn by the program itself: a second window, borderless and
//! full screen on the first monitor that is not the primary one (`--arena-text auto`, the default in arena modes;
//! `--arena-text N` the N-th other monitor; `--arena-text off`).
//!
//! It shows what the agent holding the seat holds: the program composes the seat's frames from its own snapshots
//! (60 a second) with a `Feed` of its own, reads each one back and folds it exactly as an agent's client does, and
//! draws the folded frame in block YAML, **every key on its own line, a line that changed in the last half second
//! lit** (amber, fading), keys not in this frame kept on their line dimmed as `~`, the things in view sorted by id.
//! Beside it: the action being sent (his inputs, the agent's answer, the scripted pilot's or the record's), the
//! agent's own note line and the delay of its last answer, the match and the feed.
//!
//! **Why a window of the program and not a browser page (the page stays: tools/arena-view/view.mjs):** the program has
//! the frames in its own memory (no socket, no WSL relay, nothing to start beside the game), the window is placed by
//! the engine on the monitor the system reports (no browser flags, which a running browser ignores for a new window),
//! it is captured with the program's own screenshot at the same instant as the game's picture, and it closes with the
//! game. Keys and the stick keep working whichever of the two windows has the focus (the engine's keyboard state is
//! the process's, and hotas.rs reads the devices for the process).

use crate::arenaplay::ArenaPlay;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::window::{Monitor, MonitorSelection, PrimaryMonitor, WindowMode, WindowRef};
use ngc_arena::feed::{Feed, Snapshot, fold};
use ngc_arena::yaml::{Node as Y, parse, write_flow};
use std::collections::HashMap;
use std::time::Instant;

/// What the text screen shows of the feed: the frames as an agent folds them, and when each value last changed.
pub struct TextFeed {
    feed: Feed,
    pub state: Option<Y>,
    pub header: String,
    pub frames: u64,
    pub bytes: u64,
    changed: HashMap<String, Instant>,
    leaves: HashMap<String, String>,
    top: Vec<String>,
    sub: HashMap<String, Vec<String>>,
    ids: Vec<String>,
}

const HEADER: [&str; 7] = ["v", "seq", "base", "t", "kind", "ack", "gone"];
pub const LIT_S: f32 = 0.5;

fn flow(n: &Y) -> String {
    let mut s = String::new();
    write_flow(&mut s, n);
    s
}

fn is_keyed(l: &[Y]) -> bool {
    !l.is_empty() && l.iter().all(|x| x.get("id").and_then(Y::as_str).is_some())
}

impl Default for TextFeed {
    fn default() -> Self {
        TextFeed::new()
    }
}

impl TextFeed {
    pub fn new() -> TextFeed {
        TextFeed {
            feed: Feed::new(3.0),
            state: None,
            header: String::new(),
            frames: 0,
            bytes: 0,
            changed: HashMap::new(),
            leaves: HashMap::new(),
            top: Vec::new(),
            sub: HashMap::new(),
            ids: Vec::new(),
        }
    }

    /// The seat starts over (a replay jumped, another attempt).
    pub fn reset(&mut self) {
        *self = TextFeed::new();
    }

    /// One frame: composed as the feed composes it for a client, read back, folded.
    pub fn take(&mut self, snap: &Snapshot) {
        let (text, _) = self.feed.compose(snap);
        let Ok(frame) = parse(&text) else { return };
        if !fold(&mut self.state, &frame) {
            self.feed.force_full = true;
            return;
        }
        self.frames += 1;
        self.bytes += text.len() as u64;
        let g = |k: &str| frame.get(k).map(flow).unwrap_or_default();
        self.header = format!(
            "seq {} t {} {}{} {}B",
            g("seq"),
            g("t"),
            g("kind"),
            frame.get("base").map_or(String::new(), |b| format!("/{}", flow(b))),
            text.len()
        );
        let now = Instant::now();
        let mut leaves = HashMap::new();
        if let Some(Y::Map(kv)) = &self.state {
            for (k, v) in kv.iter().filter(|(k, _)| !HEADER.contains(&k.as_str())) {
                if !self.top.contains(k) {
                    self.top.push(k.clone());
                }
                match v {
                    Y::Map(sub) => {
                        let slot = self.sub.entry(k.clone()).or_default();
                        for (sk, sv) in sub {
                            if !slot.contains(sk) {
                                slot.push(sk.clone());
                            }
                            leaves.insert(format!("{k}.{sk}"), flow(sv));
                        }
                    }
                    Y::List(l) if is_keyed(l) => {
                        for it in l {
                            let id = it.get("id").and_then(Y::as_str).unwrap_or("").to_string();
                            if !self.ids.contains(&id) {
                                self.ids.push(id.clone());
                            }
                            if let Y::Map(f) = it {
                                for (fk, fv) in f {
                                    leaves.insert(format!("{k}.{id}.{fk}"), flow(fv));
                                }
                            }
                        }
                    }
                    other => {
                        leaves.insert(k.clone(), flow(other));
                    }
                }
            }
        }
        self.ids.sort_by_key(|a| natural(a));
        for (k, v) in &leaves {
            if self.leaves.get(k) != Some(v) {
                self.changed.insert(k.clone(), now);
            }
        }
        for k in self.leaves.keys() {
            if !leaves.contains_key(k) {
                self.changed.insert(k.clone(), now);
            }
        }
        self.leaves = leaves;
    }

    fn lit(&self, prefix: &str, now: Instant) -> f32 {
        let mut best = 0.0f32;
        for (k, t) in &self.changed {
            if k == prefix || k.starts_with(prefix) && k.as_bytes().get(prefix.len()) == Some(&b'.') {
                let age = (now - *t).as_secs_f32();
                if age < LIT_S {
                    best = best.max(1.0 - age / LIT_S);
                }
            }
        }
        best
    }

    /// The folded frame as lines, by block: (section, lines). A line is its text, how lit it is (0..1) and whether
    /// it is a slot whose key this frame does not carry.
    pub fn blocks(&self) -> Vec<(String, Vec<Line>)> {
        let now = Instant::now();
        let mut out = Vec::new();
        let Some(Y::Map(kv)) = &self.state else { return out };
        let get = |k: &str| kv.iter().find(|(kk, _)| kk == k).map(|(_, v)| v);
        for k in &self.top {
            let mut lines = Vec::new();
            let v = get(k);
            if k == "view" {
                lines.push(Line::plain("view:".into()));
                let items = v.and_then(Y::as_list).unwrap_or(&[]);
                for id in &self.ids {
                    match items.iter().find(|x| x.get("id").and_then(Y::as_str) == Some(id)) {
                        Some(it) => lines.push(Line {
                            text: format!("  - {}", flow(it)),
                            lit: self.lit(&format!("view.{id}"), now),
                            dim: false,
                        }),
                        None => lines.push(Line { text: format!("  - {{id: {id}}}  ~"), lit: 0.0, dim: true }),
                    }
                }
            } else if let Some(subs) = self.sub.get(k) {
                lines.push(Line {
                    text: format!("{k}:{}", if v.is_none() { "  ~" } else { "" }),
                    lit: 0.0,
                    dim: v.is_none(),
                });
                for sk in subs {
                    match v.and_then(|m| m.get(sk)) {
                        Some(x) => lines.push(Line {
                            text: format!("  {sk}: {}", flow(x)),
                            lit: self.lit(&format!("{k}.{sk}"), now),
                            dim: false,
                        }),
                        None => lines.push(Line { text: format!("  {sk}: ~"), lit: 0.0, dim: true }),
                    }
                }
            } else {
                match v {
                    Some(x) => {
                        lines.push(Line { text: format!("{k}: {}", flow(x)), lit: self.lit(k, now), dim: false })
                    }
                    None => lines.push(Line { text: format!("{k}: ~"), lit: 0.0, dim: true }),
                }
            }
            out.push((k.clone(), lines));
        }
        out
    }
}

/// `isl-4` before `isl-10`: the letters, then the number.
fn natural(s: &str) -> (String, u64, String) {
    let p = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let e = s[p..].find(|c: char| !c.is_ascii_digit()).map_or(s.len(), |e| p + e);
    (s[..p].to_string(), s[p..e].parse().unwrap_or(0), s[e..].to_string())
}

#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub lit: f32,
    pub dim: bool,
}

impl Line {
    pub fn plain(text: String) -> Line {
        Line { text, lit: 0.0, dim: false }
    }
}

/// The second window and its lines.
#[derive(Resource)]
pub struct TextScreen {
    pub window: Entity,
    cols: [Vec<Entity>; 4],
    font: f32,
    size: Vec2,
    last: Option<Instant>,
}

const POOL: [usize; 4] = [40, 40, 30, 40];

/// Which monitor (`--arena-text`): None = off.
fn choice(a: &crate::Args) -> Option<usize> {
    match a.arena.text.as_deref() {
        Some("off") => None,
        Some(n) => n.parse().ok().or(Some(0)),
        None => Some(0),
    }
}

/// Opens the window once the monitors are known (the engine reports them after start).
pub fn open(
    mut commands: Commands,
    args: Res<crate::Args>,
    screen: Option<Res<TextScreen>>,
    monitors: Query<(Entity, &Monitor), Without<PrimaryMonitor>>,
    mut tries: Local<u32>,
) {
    if screen.is_some() || *tries > 600 {
        return;
    }
    *tries += 1;
    let Some(n) = choice(&args) else { return };
    let mut others: Vec<(Entity, &Monitor)> = monitors.iter().collect();
    if others.is_empty() {
        if *tries == 600 {
            info!(
                "arena: one monitor: the YAML is not opened on a second screen (the page: tools/arena-view/view.mjs)"
            );
        }
        return;
    }
    others.sort_by_key(|(_, m)| (m.physical_position.x, m.physical_position.y));
    let (mon, m) = others[n.min(others.len() - 1)];
    let scale = m.scale_factor as f32;
    let size = Vec2::new(m.physical_width as f32 / scale, m.physical_height as f32 / scale);
    info!(
        "arena: the YAML on monitor {} ({}x{} at {:?}, scale {})",
        m.name.clone().unwrap_or_default(),
        m.physical_width,
        m.physical_height,
        m.physical_position,
        m.scale_factor
    );
    let window = commands
        .spawn(Window {
            title: "NGC-1980 arena: the seat's YAML".into(),
            mode: WindowMode::BorderlessFullscreen(MonitorSelection::Entity(mon)),
            focused: false,
            ..default()
        })
        .id();
    let cam = commands
        .spawn((Camera2d, Camera { order: 1, ..default() }, RenderTarget::Window(WindowRef::Entity(window))))
        .id();
    let bg = Color::srgb(0.05, 0.063, 0.075);
    let panel = Color::srgb(0.082, 0.102, 0.122);
    let mut cols: [Vec<Entity>; 4] = Default::default();
    let root = commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Row,
                padding: UiRect::all(px(10)),
                column_gap: px(12),
                ..default()
            },
            BackgroundColor(bg),
            UiTargetCamera(cam),
        ))
        .id();
    let frame = commands
        .spawn((
            Node { width: percent(64), height: percent(100), flex_direction: FlexDirection::Column, ..default() },
            BackgroundColor(panel),
            ChildOf(root),
        ))
        .id();
    let top = commands
        .spawn((
            Node { width: percent(100), flex_direction: FlexDirection::Row, column_gap: px(16), ..default() },
            ChildOf(frame),
        ))
        .id();
    let a = commands
        .spawn((Node { width: percent(50), flex_direction: FlexDirection::Column, ..default() }, ChildOf(top)))
        .id();
    let b = commands
        .spawn((Node { width: percent(50), flex_direction: FlexDirection::Column, ..default() }, ChildOf(top)))
        .id();
    let view = commands
        .spawn((Node { width: percent(100), flex_direction: FlexDirection::Column, ..default() }, ChildOf(frame)))
        .id();
    let right = commands
        .spawn((
            Node { width: percent(36), height: percent(100), flex_direction: FlexDirection::Column, ..default() },
            BackgroundColor(panel),
            ChildOf(root),
        ))
        .id();
    for (i, parent) in [a, b, view, right].into_iter().enumerate() {
        for _ in 0..POOL[i] {
            let e = commands
                .spawn((
                    Text::new(""),
                    TextFont { font_size: FontSize::Px(18.0), ..default() },
                    TextColor(Color::WHITE),
                    BackgroundColor(Color::NONE),
                    Node { display: Display::None, padding: UiRect::horizontal(px(6)), ..default() },
                    ChildOf(parent),
                ))
                .id();
            cols[i].push(e);
        }
    }
    commands.insert_resource(TextScreen { window, cols, font: 18.0, size, last: None });
}

const INK: Color = Color::srgb(0.91, 0.92, 0.93);
const KEY: Color = Color::srgb(0.56, 0.70, 0.85);
const DIM: Color = Color::srgb(0.36, 0.40, 0.44);

/// Thirty times a second: the lines.
pub fn draw(
    play: Option<NonSend<ArenaPlay>>,
    screen: Option<ResMut<TextScreen>>,
    mut lines: Query<(&mut Text, &mut TextFont, &mut TextColor, &mut BackgroundColor, &mut Node)>,
) {
    let (Some(ap), Some(mut sc)) = (play, screen) else { return };
    let now = Instant::now();
    if sc.last.is_some_and(|t| (now - t).as_secs_f32() < 1.0 / 30.0) {
        return;
    }
    sc.last = Some(now);
    let Some(tf) = ap.text_feed() else { return };
    // the frame's blocks into the columns: the HUD's side, the instruments' side, the things in view
    let mut cols: [Vec<Line>; 4] = Default::default();
    cols[0].push(Line { text: tf.header.clone(), lit: 0.0, dim: true });
    for (k, l) in tf.blocks() {
        let c = match k.as_str() {
            "task" | "head" | "hud" => 0,
            "view" => 2,
            _ => 1,
        };
        cols[c].extend(l);
    }
    cols[3] = ap.text_side();
    // the type as large as the longest column and the widest line allow
    let (w, h) = (sc.size.x - 40.0, sc.size.y - 30.0);
    let rows_ab = cols[0].len().max(cols[1].len()) + cols[2].len() + 1;
    let chars = |c: &[Line]| c.iter().map(|l| l.text.chars().count()).max().unwrap_or(1).max(1) as f32;
    let by_h = (h / rows_ab as f32 / 1.22).min(h / cols[3].len().max(1) as f32 / 1.22);
    let by_w = (w * 0.32 / 0.6 / chars(&cols[0]).max(chars(&cols[1])))
        .min(w * 0.64 / 0.6 / chars(&cols[2]))
        .min(w * 0.36 / 0.6 / chars(&cols[3]));
    let font = by_h.min(by_w).clamp(10.0, 34.0).floor();
    sc.font = font;
    for (i, col) in cols.iter().enumerate() {
        for (j, &e) in sc.cols[i].iter().enumerate() {
            let Ok((mut text, mut tfont, mut color, mut bgc, mut node)) = lines.get_mut(e) else { continue };
            match col.get(j) {
                Some(l) => {
                    node.display = Display::Flex;
                    if text.0 != l.text {
                        text.0 = l.text.clone();
                    }
                    tfont.font_size = FontSize::Px(font);
                    let heading = !l.text.starts_with(' ') && l.text.ends_with(':');
                    color.0 = if l.lit > 0.3 {
                        Color::srgb(0.07, 0.07, 0.07)
                    } else if l.dim {
                        DIM
                    } else if heading {
                        KEY
                    } else {
                        INK
                    };
                    bgc.0 = if l.lit > 0.0 { Color::srgba(1.0, 0.69, 0.0, l.lit.max(0.25)) } else { Color::NONE };
                }
                None => node.display = Display::None,
            }
        }
    }
}
