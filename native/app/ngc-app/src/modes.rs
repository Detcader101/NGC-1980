//! A game mode on screen (`--mode advance|hold|skirmish|campaign`, with the war): `ngc-modes` attached to the
//! program's war, stepped from its frames, drawn, and the player's death answered with a spawn choice.
//! (Not a port: the JS game has one ruleset, the war itself. findings/native-app-modes.md.)
//!
//! - **Attached** the first frame the war has a snapshot (`ngc_modes::attach_thread`: resolved on the war's thread,
//!   answered a frame or two later). The campaign when no mode is named: no command ever (its zones, orders and
//!   mirror are empty), only the score and the spawn choice.
//! - **Stepped** once for each new snapshot ([`frame`]): `Intake::from_frame` with the player's side, place and how
//!   he is there (on foot, in a ground vehicle, landed, flying), the war's kill table (`Snapshot::kills`) as the
//!   score's source; `ModeState::step`; its commands applied through the war's own calls for them (sim5's R1-R3,
//!   R7: [`Modes::apply`]: free orders, the owner locks, the war's end) instead of the crate's stand-ins; the
//!   objective (R2) of each side its next zone; the mode's feed lines into the war's feed.
//! - **Drawn** ([`draw`]): each zone a ring on the ground at its radius (a band and a low curtain of light in the
//!   holder's colour), its progress an arc inside it in the colour of the side pushing it, pulsing amber while
//!   contested; its letter, name and distance above it; the HUD's row of zone marks (the next one bracketed), the
//!   score line and the clock, a capture bar while the player is inside one, the outcome as a banner.
//! - **The spawn choice**: when the man on foot dies or the UH-1H is lost, the points `ModeState::spawn_points(1)`
//!   offers (a panel on the pause menu's pattern: 1 - 9 or Up / Down and Enter), the wait from `respawn_at`, then he
//!   stands up on foot at the chosen point.
//! - **Test hooks**: `--mode-at <letter>` puts the man on foot inside that zone (the UH-1H 300 m off, facing it) once
//!   the mode is attached; `--mode-die s` kills the man on foot at s seconds of the match.
//! - **Chosen without a command line** ([`choose`]): the test menu's "mode" entries restart the war with a mode (or
//!   start one when the program was started without `--war`).

use crate::drive::Active;
use crate::huey::{Flight, Ground};
use crate::model::{ModelMaterial, model_material_of};
use crate::war::WarHost;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::RunSystemOnce;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_modes::{Command, How, Intake, ModeState, PlayerAt};
use ngc_sim::thread::{Answer, WarThread};
use std::time::Instant;

type Attach = Answer<Result<(ModeState, Vec<Command>), ngc_modes::resolve::ResolveError>>;

/// The player's side (the TASK FORCE).
const SIDE: u8 = 1;
/// A ring's segments, its band's width and lift (m), the curtain's height.
const SEGS: usize = 128;
const BAND: f32 = 2.0;
const LIFT: f32 = 0.45;
const CURTAIN: f32 = 4.5;
/// The light pillar at a zone's centre (seen from the air and from the next island): its height and radius.
const PILLAR: (f32, f32) = (60.0, 1.2);
/// The progress arc: inside the band.
const ARC_IN: f32 = 4.2;
const ARC_OUT: f32 = 1.6;

/// The player's death, and what he chose.
struct Death {
    /// war time
    t: f64,
    why: String,
    from: &'static str,
    chosen: Option<String>,
}

/// What the mode applied to the war (the report).
#[derive(Default)]
struct Applied {
    owner: u32,
    locks: u32,
    orders: u32,
    objectives: u32,
    end: Option<String>,
}

/// A zone as drawn.
struct ZoneDraw {
    band: Entity,
    curtain: Entity,
    edge: Entity,
    pillar: Entity,
    fill: Entity,
    fill_mesh: Handle<Mesh>,
    /// band, curtain, fill
    mats: [Handle<ModelMaterial>; 3],
    /// the arc's full ring of vertices (inner, outer) by segment
    arc: Vec<[[f32; 3]; 2]>,
    shown: usize,
    label: Entity,
    mark: Entity,
    /// the ground under the zone's centre
    y: f32,
}

/// The mode and its screens (a non-send resource beside the war's host).
pub struct Modes {
    pub name: String,
    pending: Option<Attach>,
    asked: bool,
    pub st: Option<ModeState>,
    err: Option<String>,
    last_steps: u64,
    objective: [Option<usize>; 2],
    applied: Applied,
    answers: Vec<(String, Answer<String>)>,
    answered: Vec<String>,
    death: Option<Death>,
    deaths: u32,
    last_hurt: Option<(f64, String)>,
    sel: usize,
    /// a deployment waiting for his feet to be read (name, the spot asked, war time)
    check: Option<(String, [f64; 3], f64)>,
    stood: Vec<String>,
    at_zone: Option<String>,
    placed: bool,
    die_at: Option<f64>,
    died_hook: bool,
    samples: Vec<String>,
    sample_t: f64,
    step_us: Vec<f32>,
    draw_us: Vec<f32>,
    attached: Option<(f64, f64)>,
    outcome_said: bool,
    zones: Vec<ZoneDraw>,
    built: bool,
    pub restarts: Vec<String>,
}

impl Modes {
    fn new(name: &str, at_zone: Option<String>, die_at: Option<f64>) -> Modes {
        Modes {
            name: name.to_string(),
            pending: None,
            asked: false,
            st: None,
            err: None,
            last_steps: 0,
            objective: [None; 2],
            applied: Applied::default(),
            answers: Vec::new(),
            answered: Vec::new(),
            death: None,
            deaths: 0,
            last_hurt: None,
            sel: 0,
            check: None,
            stood: Vec::new(),
            at_zone,
            placed: false,
            die_at,
            died_hook: false,
            samples: Vec::new(),
            sample_t: f64::NEG_INFINITY,
            step_us: Vec::new(),
            draw_us: Vec::new(),
            attached: None,
            outcome_said: false,
            zones: Vec::new(),
            built: false,
            restarts: Vec::new(),
        }
    }

    /// The commands through the war's own calls for them, applied by the crate (`ngc_modes::apply_thread_answers`,
    /// since its second pass: the owner lock R1, a side's objective R2, the war's end R3, squads R6, free orders
    /// R7); here only the counters of the summary and the feed's labels for the orders' answers.
    fn apply(&mut self, w: &WarThread, cmds: &[Command]) {
        let name = |st: &Option<ModeState>, i: usize| {
            st.as_ref()
                .and_then(|s| s.islands.iter().find(|x| x.index == i))
                .map_or(format!("#{i}"), |x| x.name.clone())
        };
        for c in cmds {
            match c {
                Command::SetOwner { .. } => self.applied.owner += 1,
                Command::Lock { .. } => self.applied.locks += 1,
                Command::Objective { side, island } => {
                    self.applied.objectives += 1;
                    if (1..=2).contains(side) {
                        self.objective[*side as usize - 1] = *island;
                    }
                }
                Command::SendDrone { .. } | Command::SendEscort { .. } | Command::AddSquad { .. } => {
                    self.applied.orders += 1;
                }
                Command::End { winner, why } => {
                    self.applied.end = Some(format!("{} ({why})", ngc_modes::join::war_result(*winner)));
                }
                // (the crate's command set may grow: it applies what it adds)
                _ => {}
            }
        }
        let (_, answers) = ngc_modes::apply_thread_answers(w, cmds);
        for (c, a) in answers {
            let what = match &c {
                Command::SendDrone { island } => format!("MARINES TO {}", name(&self.st, *island)),
                Command::SendEscort { island } => format!("CAP OVER {}", name(&self.st, *island)),
                _ => continue,
            };
            self.answers.push((what, a));
        }
    }
}

/// The colour of a side (the player's blue, the RUNAWAY's red, nobody's a pale grey).
fn side_rgb(side: u8) -> [f32; 3] {
    match side {
        1 => [0.25, 0.62, 1.0],
        2 => [1.0, 0.3, 0.22],
        _ => [0.86, 0.88, 0.84],
    }
}
const AMBER: [f32; 3] = [1.0, 0.78, 0.2];

/// A zone's letter mark and its short name ("ALPHA (FORGE)" -> "A", "FORGE"; "THE HILL" -> "HILL", "").
fn mark_of(name: &str) -> (String, String) {
    match name.split_once(" (") {
        Some((l, rest)) => {
            (l.chars().next().map_or(String::new(), |c| c.to_string()), rest.trim_end_matches(')').into())
        }
        None => (name.trim_start_matches("THE ").to_string(), String::new()),
    }
}

/// The HUD's parts.
#[derive(Component)]
pub struct ZoneRow;
#[derive(Component)]
pub struct ScoreText;
#[derive(Component)]
pub struct BarText;
#[derive(Component)]
pub struct Banner;
#[derive(Component)]
pub struct SpawnPanel;
#[derive(Component)]
pub struct SpawnText;

fn shadow() -> TextShadow {
    TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.9) }
}

/// Startup, after the war: the mode named (`--mode`; the campaign with a war and none named) and the HUD's nodes
/// (built whether or not there is a war: the test menu can start one).
pub fn init(world: &mut World) {
    let (mode, at_zone, die_at, war) = {
        let a = world.resource::<crate::Args>();
        (a.mode.clone(), a.mode_at.clone(), a.mode_die, a.war.is_some())
    };
    let name = mode.unwrap_or_else(|| "campaign".into());
    if war {
        world.insert_non_send(Modes::new(&name, at_zone, die_at));
    }
    let mut c = world.commands();
    c.spawn((Node {
        position_type: PositionType::Absolute,
        // (top right, under the frame time's corner: the crafts' own HUD lines run along the top from the left)
        top: px(34),
        right: px(14),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::FlexEnd,
        row_gap: px(2),
        ..default()
    },))
        .with_children(|p| {
            p.spawn((Node { flex_direction: FlexDirection::Row, column_gap: px(16), ..default() }, ZoneRow));
            p.spawn((
                Text::new(""),
                TextFont { font_size: FontSize::Px(18.0), ..default() },
                TextColor(Color::srgb(0.95, 0.96, 0.92)),
                shadow(),
                ScoreText,
            ));
            p.spawn((
                Text::new(""),
                TextFont { font_size: FontSize::Px(18.0), ..default() },
                TextColor(Color::WHITE),
                shadow(),
                BarText,
            ));
        });
    c.spawn((Node {
        position_type: PositionType::Absolute,
        top: percent(24),
        left: px(0),
        right: px(0),
        justify_content: JustifyContent::Center,
        ..default()
    },))
        .with_children(|p| {
            p.spawn((
                Text::new(""),
                TextFont { font_size: FontSize::Px(34.0), ..default() },
                TextLayout { justify: Justify::Center, ..default() },
                TextColor(Color::WHITE),
                shadow(),
                Banner,
            ));
        });
    c.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: percent(30),
            top: percent(30),
            width: percent(40),
            padding: UiRect::all(px(14)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.03, 0.03, 0.9)),
        Visibility::Hidden,
        GlobalZIndex(9),
        SpawnPanel,
    ))
    .with_children(|p| {
        p.spawn((
            Text::new(""),
            TextFont { font_size: FontSize::Px(17.0), ..default() },
            TextColor(Color::WHITE),
            SpawnText,
        ));
    });
}

/// The feed's kind of a mode line by whose news it is.
fn kind_of(side: u8) -> &'static str {
    match side {
        SIDE => "good",
        0 => "warn",
        _ => "bad",
    }
}

/// Once a frame, after the war's step and the man on foot's frame, before the war is handed the player: the mode
/// attached, stepped on a new snapshot, its commands applied, its feed; the player's death, the spawn choice and the
/// deployment; the test hooks.
pub fn frame(world: &mut World) {
    let Some(mut m) = world.remove_non_send::<Modes>() else { return };
    let t0 = Instant::now();
    run(world, &mut m);
    let us = t0.elapsed().as_secs_f64() * 1e6;
    if m.st.is_some() {
        crate::war::keep(&mut m.step_us, us as f32);
    }
    world.insert_non_send(m);
}

fn run(world: &mut World, m: &mut Modes) {
    // ---- the war: attach, step, apply
    let (snap, hurts) = {
        let Some(mut host) = world.get_non_send_mut::<WarHost>() else { return };
        let Some(f) = host.frame_ref() else { return };
        let snap = f.now.clone();
        let hurts: Vec<String> = f.events.hurt.iter().map(|h| h.why.clone()).collect();
        let fresh = f.events.first <= f.events.last;
        let events = fresh.then_some(&f.events);
        let player = host.player.clone();
        let Some(w) = host.thread() else { return };
        if host.has_failed() {
            return;
        }
        if m.st.is_none() && !m.asked {
            match ngc_modes::builtin::mode(&m.name) {
                Some(def) => m.pending = Some(ngc_modes::attach_thread(def, w)),
                None => m.err = Some(format!("no mode {}", m.name)),
            }
            m.asked = true;
        }
        let mut lines: Vec<(String, &'static str)> = Vec::new();
        if let Some(a) = &m.pending
            && let Some(r) = a.try_take()
        {
            m.pending = None;
            match r {
                Ok((st, cmds)) => {
                    // (the attach's first intake carries the war's kill table, so what the war lost before the match
                    // is not the match's; its commands hold the zones' island locks, R1, and the first objectives)
                    m.st = Some(st);
                    m.apply(w, &cmds);
                    m.attached = Some((snap.time, 0.0));
                    info!("modes: {} attached at {:.1} s of war", m.name, snap.time);
                }
                Err(e) => {
                    m.err = Some(e.0.clone());
                    lines.push((format!("THE MODE {} CANNOT BE PLAYED HERE: {}", m.name.to_uppercase(), e.0), "bad"));
                }
            }
        }
        if let Some(st) = m.st.as_mut()
            && snap.steps != m.last_steps
            && let Some(ev) = events
        {
            m.last_steps = snap.steps;
            let at = if !player.alive {
                None
            } else {
                match player.kind.as_str() {
                    "foot" => Some(How::Foot),
                    "ground" => Some(How::Vehicle),
                    "air" if player.landed => Some(How::Landed),
                    "air" => Some(How::Flying),
                    _ => None,
                }
            }
            .map(|how| PlayerAt { side: SIDE, pos: player.pos, how });
            // (the frame's intake carries the war's kill table; each side's objective, R2, comes back as a command)
            let i = Intake::from_frame(&snap, ev, at);
            let cmds = st.step(&i);
            for l in st.take_feed() {
                lines.push((l.text.clone(), kind_of(l.side)));
            }
            let progress: Vec<String> = st
                .zones
                .iter()
                .filter(|z| z.player_in || z.contested || z.push != 0)
                .map(|z| {
                    format!(
                        "{} bal {:+.2} holder {} men {:.0}/{:.0}{}{}",
                        mark_of(&z.name).0,
                        z.bal,
                        z.holder,
                        z.men[0],
                        z.men[1],
                        if z.player_in { " player in" } else { "" },
                        if z.contested { " CONTESTED" } else { "" }
                    )
                })
                .collect();
            let clock = st.clock();
            m.apply(w, &cmds);
            if !progress.is_empty() && clock - m.sample_t >= 2.0 && m.samples.len() < 60 {
                m.sample_t = clock;
                m.samples.push(format!("{clock:6.1} s: {}", progress.join("; ")));
            }
        }
        // the war's answers to the orders
        m.answers.retain(|(what, a)| match a.try_take() {
            None => true,
            Some(r) => {
                m.answered.push(format!("{what}: {r}"));
                if !r.is_empty() {
                    lines.push((format!("{what}: {}", r.to_uppercase()), "warn"));
                }
                false
            }
        });
        for (l, k) in lines {
            host.mode_say(l, k);
        }
        (snap, hurts)
    };
    if let Some(h) = hurts.last() {
        m.last_hurt = Some((snap.time, h.clone()));
    }
    let Some(st) = m.st.as_ref() else { return };
    let clock = st.clock();
    let active = world.get_resource::<Active>().copied();

    // ---- the test hooks: placed in a zone; killed at a time
    if !m.placed
        && let Some(letter) = m.at_zone.clone()
    {
        m.placed = true;
        let z = st.zones.iter().find(|z| mark_of(&z.name).0.eq_ignore_ascii_case(&letter) || z.name == letter);
        if let Some(z) = z {
            let (x, zz, zname) = (z.x, z.z, z.name.clone());
            if active == Some(Active::Foot) {
                // 50 m out from the pad toward the island's shore (the side away from its centre), facing outward:
                // inside the zone, its ring 30 m ahead across the view (the pad itself when that is not land)
                let isl = z.island.and_then(|i| st.islands.iter().find(|s| s.index == i));
                let (dx, dz) = isl.map_or((0.0, 1.0), |s| (x - s.x, zz - s.z));
                let l = dx.hypot(dz).max(1e-6);
                let (ux, uz) = if l < 1.0 { (0.0, 1.0) } else { (dx / l, dz / l) };
                let (fx, fz) = (x + 50.0 * ux, zz + 50.0 * uz);
                let mut zone = world.resource::<Ground>().0.lock().expect("ground");
                let (px_, pz, yaw) =
                    if zone.exact(fx, fz) > 0.5 { (fx, fz, (-ux).atan2(-uz)) } else { (x + 2.0, zz + 2.0, 0.0) };
                let y = zone.exact(px_, pz).max(0.0);
                drop(zone);
                if let Some(mut link) = world.get_resource_mut::<crate::foot::FootLink>() {
                    link.enter = Some(([px_, y, pz], yaw));
                }
                m.stood.push(format!("--mode-at {letter}: on foot at ({px_:.0}, {y:.1}, {pz:.0}) in {zname}"));
            } else if let Some(mut heli) = world.remove_non_send::<crate::hueyworld::HueyHost>() {
                // the UH-1H 300 m off on land, facing the zone (the first of sixteen bearings from the zone toward
                // the TASK FORCE's base that is land)
                let base = st.bases[0].map_or((x, zz + 1.0), |b| (b.1, b.2));
                let a0 = (base.0 - x).atan2(base.1 - zz);
                {
                    let ground = world.resource::<Ground>();
                    let mut zone = ground.0.lock().expect("ground");
                    let at = (0..16).map(|k| a0 + (k as f64) * std::f64::consts::TAU / 16.0).find_map(|a| {
                        let (hx, hz) = (x + 300.0 * a.sin(), zz + 300.0 * a.cos());
                        (zone.exact(hx, hz) > 1.0).then_some((hx, hz, a))
                    });
                    if let Some((hx, hz, a)) = at {
                        heli.put_at(&mut zone, Some((hx, hz, a)));
                        m.stood
                            .push(format!("--mode-at {letter}: the UH-1H at ({hx:.0}, {hz:.0}), 300 m from {zname}"));
                    }
                }
                world.insert_non_send(heli);
            }
        }
    }
    if let Some(at) = m.die_at
        && !m.died_hook
        && clock >= at
        && active == Some(Active::Foot)
        && let Some(mut g) = world.get_non_send_mut::<crate::foot::FootGame>()
    {
        m.died_hook = true;
        g.mode_kill("THE TEST HOOK (--mode-die)");
    }

    // ---- his feet after a deployment (the report's line)
    if let Some((name, spot, t)) = m.check.clone()
        && let Some(at) = world.get_resource::<crate::foot::FootLink>().and_then(|l| l.at)
    {
        m.check = None;
        m.stood.push(format!(
            "spawn: the player stood up at {name} at {t:.1} s of war: asked ({:.1}, {:.1}, {:.1}), his feet ({:.1}, {:.1}, {:.1})",
            spot[0], spot[1], spot[2], at[0], at[1], at[2]
        ));
    }

    // ---- his death: on foot, or the UH-1H lost
    if m.death.is_none() {
        let foot_dead = (active == Some(Active::Foot))
            .then(|| world.get_non_send::<crate::foot::FootGame>().and_then(|g| g.mode_dead()))
            .flatten();
        let heli_dead = (active == Some(Active::Huey))
            && world.get_resource::<Flight>().is_some_and(|f| !f.alive)
            && world.get_resource::<crate::Args>().is_some_and(|a| a.fly);
        let died = match (foot_dead, heli_dead) {
            (Some(why), _) => Some((why, "on foot")),
            (None, true) => Some(("THE UH-1H WAS LOST".to_string(), "the UH-1H")),
            _ => None,
        };
        if let Some((why, from)) = died {
            m.deaths += 1;
            let hit = m.last_hurt.as_ref().filter(|(t, _)| snap.time - t < 10.0).map(|(_, w)| w.clone());
            let line = match &hit {
                Some(h) if !why.contains(h.as_str()) => format!("YOU WERE KILLED  -  {why}  -  LAST HIT: {h}"),
                _ => format!("YOU WERE KILLED  -  {why}"),
            };
            m.stood.push(format!("death {} at {:.1} s of war ({from}): {line}", m.deaths, snap.time));
            if let Some(mut host) = world.get_non_send_mut::<WarHost>() {
                host.mode_say(line, "bad");
            }
            m.death = Some(Death { t: snap.time, why, from, chosen: None });
            m.sel = 0;
        }
    }

    // ---- the spawn choice and the deployment
    let Some(d) = m.death.as_mut() else { return };
    let points = st.spawn_points(SIDE);
    if points.is_empty() {
        return;
    }
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let taken = crate::testui::taken();
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    if !taken {
        if keys.just_pressed(KeyCode::ArrowDown) {
            m.sel = (m.sel + 1) % points.len();
        }
        if keys.just_pressed(KeyCode::ArrowUp) {
            m.sel = (m.sel + points.len() - 1) % points.len();
        }
        let mut pick = None;
        for (k, key) in digits.iter().enumerate() {
            if keys.just_pressed(*key) && k < points.len() {
                pick = Some(k);
            }
        }
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
            pick = Some(m.sel.min(points.len() - 1));
        }
        if let Some(k) = pick
            && points[k].open
        {
            m.sel = k;
            d.chosen = Some(points[k].name.clone());
        }
    }
    // the definition's `choose: false`: the first open point
    let choose = st.def.spawns.iter().find(|s| s.side == SIDE).is_none_or(|s| s.choose);
    if !choose && d.chosen.is_none() {
        d.chosen = points.iter().find(|p| p.open).map(|p| p.name.clone());
    }
    let ready = snap.time >= st.respawn_at(SIDE, d.t);
    let Some(name) = d.chosen.clone() else { return };
    let Some(p) = points.iter().find(|p| p.name == name && p.open) else {
        d.chosen = None;
        return;
    };
    if !ready {
        return;
    }
    // where he stands: the carrier's flight deck; the TASK FORCE's base beside the Marine by its pad (where `--foot`
    // starts); a forward zone a few metres off its pad
    let (px_, pz) = (p.x, p.z);
    let next = st.next_zone(SIDE).map(|k| (st.zones[k].x, st.zones[k].z));
    let base = st.bases[0].and_then(|b| st.islands.iter().find(|i| i.index == b.0).map(|i| i.name.clone()));
    let spot = if name == "CARRIER" {
        let carrier = world.remove_resource::<crate::carrier::Carrier>();
        let s = match (&carrier, world.get_non_send_mut::<crate::foot::FootGame>()) {
            (Some(c), Some(mut g)) => g.mode_deck_spot(c),
            _ => None,
        };
        if let Some(c) = carrier {
            world.insert_resource(c);
        }
        s
    } else if Some(&name) == base.as_ref() {
        let [mx, mz] = crate::people::MARINE_AT;
        let (x, z) = (mx + 2.5, mz + 1.0);
        let y = world.resource::<Ground>().0.lock().expect("ground").exact(x, z).max(0.0);
        Some(([x, y, z], std::f64::consts::FRAC_PI_2))
    } else {
        let (x, z) = (px_ + 3.0, pz + 3.0);
        let y = world.resource::<Ground>().0.lock().expect("ground").exact(x, z).max(0.0);
        let yaw = next.map_or(0.0, |(nx, nz)| (x - nx).atan2(z - nz));
        Some(([x, y, z], yaw))
    };
    let Some((at, yaw)) = spot else { return };
    let from = d.from;
    let waited = snap.time - d.t;
    m.death = None;
    if let Some(mut link) = world.get_resource_mut::<crate::foot::FootLink>() {
        link.enter = Some((at, yaw));
    }
    if active != Some(Active::Foot) {
        world.insert_resource(Active::Foot);
        if let Some(mut f) = world.get_resource_mut::<Flight>() {
            f.chase = true;
        }
    }
    m.check = Some((name.clone(), at, snap.time));
    m.stood.push(format!("spawn: chose {name} after {waited:.1} s ({from}); deployed at {:.1} s of war", snap.time));
    if let Some(mut host) = world.get_non_send_mut::<WarHost>() {
        host.mode_say(format!("DEPLOYED AT {name}"), "good");
    }
}

/// A ring band (inner and outer radius) on the ground round (x, z) as one mesh (world coordinates), and its vertices
/// by segment.
fn band_mesh(h: &mut dyn FnMut(f64, f64) -> f64, x: f64, z: f64, r_in: f64, r_out: f64) -> (Mesh, Vec<[[f32; 3]; 2]>) {
    let mut ring = Vec::with_capacity(SEGS + 1);
    for k in 0..=SEGS {
        let a = k as f64 / SEGS as f64 * std::f64::consts::TAU;
        let (s, c) = a.sin_cos();
        let p = |r: f64, h: &mut dyn FnMut(f64, f64) -> f64| {
            let (px, pz) = (x + r * s, z + r * c);
            [px as f32, h(px, pz).max(0.0) as f32 + LIFT, pz as f32]
        };
        ring.push([p(r_in, h), p(r_out, h)]);
    }
    (strip_mesh(&ring, SEGS), ring)
}

/// A strip of `n` quads over the ring's first `n` segments (the rest folded onto its end: the arc's fill).
fn strip_mesh(ring: &[[[f32; 3]; 2]], n: usize) -> Mesh {
    let mut pos = Vec::with_capacity(ring.len() * 2);
    let mut uv = Vec::with_capacity(ring.len() * 2);
    for k in 0..ring.len() {
        let src = &ring[k.min(n)];
        pos.push(src[0]);
        pos.push(src[1]);
        let u = k as f32 / SEGS as f32;
        uv.push([u, 0.0]);
        uv.push([u, 1.0]);
    }
    let mut idx = Vec::with_capacity(SEGS * 6);
    for k in 0..SEGS as u32 {
        let (a, b, c, d) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
        idx.extend_from_slice(&[a, b, c, b, d, c]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    let normals = vec![[0.0f32, 1.0, 0.0]; pos.len()];
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// The curtain: a low wall of light standing on the band's outer edge, from `y0` to `y1` over it (its bright top
/// edge is a second, thin one).
fn curtain_mesh(ring: &[[[f32; 3]; 2]], y0: f32, y1: f32) -> Mesh {
    let mut pos = Vec::with_capacity(ring.len() * 2);
    let mut uv = Vec::with_capacity(ring.len() * 2);
    let mut nrm = Vec::with_capacity(ring.len() * 2);
    for (k, v) in ring.iter().enumerate() {
        let p = v[1];
        pos.push([p[0], p[1] + y0, p[2]]);
        pos.push([p[0], p[1] + y1, p[2]]);
        let u = k as f32 / SEGS as f32;
        uv.push([u, 0.0]);
        uv.push([u, 1.0]);
        nrm.push([0.0, 1.0, 0.0]);
        nrm.push([0.0, 1.0, 0.0]);
    }
    let mut idx = Vec::with_capacity(SEGS * 6);
    for k in 0..SEGS as u32 {
        let (a, b, c, d) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
        idx.extend_from_slice(&[a, b, c, b, d, c]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// A self-lit, see-through, two-sided material (the war's tracers' kind: warfire.rs `glow`), drawn over the ground
/// by a depth bias.
fn zone_material(rgb: [f32; 3], opacity: f64) -> ModelMaterial {
    let c = ngc_core::three::Color { r: rgb[0] as f64, g: rgb[1] as f64, b: rgb[2] as f64 };
    let m = ngc_geo::Material {
        kind: ngc_geo::MaterialKind::Basic,
        color: c,
        emissive: c,
        emissive_intensity: 1.0,
        opacity,
        transparent: true,
        depth_write: false,
        side: ngc_geo::Side::Double,
        ..ngc_geo::Material::default()
    };
    let mut mm = model_material_of(&m, &HashMap::default());
    mm.base.depth_bias = 16.0;
    mm
}

/// Once a frame after [`frame`]: the zones' rings built once the mode is attached and coloured, the arcs' fill, the
/// labels over the zones, the HUD, the banner and the spawn panel.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    modes: Option<NonSendMut<Modes>>,
    ground: Res<Ground>,
    time: Res<Time>,
    ui_scale: Res<UiScale>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<ModelMaterial>>),
    cam: Single<(&Camera, &Transform), crate::MainCam>,
    row: Query<Entity, With<ZoneRow>>,
    mut texts: Query<
        (
            &mut Text,
            &mut TextColor,
            &mut Node,
            &mut Visibility,
            Has<ScoreText>,
            Has<BarText>,
            Has<Banner>,
            Has<SpawnText>,
        ),
        Without<Mesh3d>,
    >,
    mut panel: Query<&mut Visibility, (With<SpawnPanel>, Without<Text>, Without<Mesh3d>)>,
    mut vis3d: Query<&mut Visibility, (With<Mesh3d>, Without<Text>, Without<SpawnPanel>)>,
) {
    let Some(mut modes) = modes else { return };
    let t0 = Instant::now();
    let m = &mut *modes;
    let Some(st) = m.st.as_ref() else { return };
    let (camera, ctf) = *cam;
    let eye = ctf.translation;
    // ---- built once
    if !m.built {
        m.built = true;
        let mut zone = ground.0.lock().expect("ground");
        let mut h = |x: f64, z: f64| zone.exact(x, z);
        let row = row.iter().next();
        for z in &st.zones {
            let r = z.r;
            let (band, ring) = band_mesh(&mut h, z.x, z.z, r - BAND as f64 * 0.5, r + BAND as f64 * 0.5);
            let (_, arc) = band_mesh(&mut h, z.x, z.z, r - ARC_IN as f64, r - ARC_OUT as f64);
            let curtain = curtain_mesh(&ring, -LIFT * 0.5, CURTAIN);
            let edge = curtain_mesh(&ring, CURTAIN - 0.22, CURTAIN);
            let fill_mesh = meshes.add(strip_mesh(&arc, 0));
            let mats = [
                materials.add(zone_material(side_rgb(z.holder), 0.85)),
                materials.add(zone_material(side_rgb(z.holder), 0.3)),
                materials.add(zone_material(side_rgb(z.push), 0.75)),
            ];
            let spawn = |c: &mut Commands, mesh: Handle<Mesh>, mat: Handle<ModelMaterial>| {
                c.spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(mat),
                    Transform::default(),
                    Visibility::Inherited,
                    NotShadowCaster,
                    NotShadowReceiver,
                ))
                .id()
            };
            let band = spawn(&mut commands, meshes.add(band), mats[0].clone());
            let curtain = spawn(&mut commands, meshes.add(curtain), mats[1].clone());
            let edge = spawn(&mut commands, meshes.add(edge), mats[0].clone());
            let y0 = h(z.x, z.z).max(0.0) as f32;
            let pillar = commands
                .spawn((
                    Mesh3d(meshes.add(Cylinder::new(PILLAR.1, PILLAR.0))),
                    MeshMaterial3d(mats[1].clone()),
                    Transform::from_xyz(z.x as f32, y0 + PILLAR.0 * 0.5, z.z as f32),
                    Visibility::Inherited,
                    NotShadowCaster,
                    NotShadowReceiver,
                ))
                .id();
            let fill = spawn(&mut commands, fill_mesh.clone(), mats[2].clone());
            let label = commands
                .spawn((
                    Text::new(""),
                    TextFont { font_size: FontSize::Px(22.0), ..default() },
                    TextLayout { justify: Justify::Center, ..default() },
                    TextColor(Color::WHITE),
                    shadow(),
                    Node { position_type: PositionType::Absolute, width: px(240), ..default() },
                    Visibility::Hidden,
                ))
                .id();
            let mark = commands
                .spawn((
                    Text::new(mark_of(&z.name).0),
                    TextFont { font_size: FontSize::Px(26.0), ..default() },
                    TextColor(Color::WHITE),
                    shadow(),
                    Node::default(),
                    Visibility::Inherited,
                ))
                .id();
            if let Some(r) = row {
                commands.entity(mark).insert(ChildOf(r));
            }
            let y = h(z.x, z.z).max(0.0) as f32;
            m.zones.push(ZoneDraw {
                band,
                curtain,
                edge,
                pillar,
                fill,
                fill_mesh,
                mats,
                arc,
                shown: 0,
                label,
                mark,
                y,
            });
        }
    }
    let t = time.elapsed_secs();
    let pulse = 0.5 + 0.5 * (t * 6.0).sin();
    let next = st.next_zone(SIDE);
    let gt = GlobalTransform::from(*ctf);
    let k = ui_scale.0.max(1e-3);
    // (`NGC_MODE_DRAW=0`: the rings hidden, the other half of the cost pair)
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let off = *OFF.get_or_init(|| std::env::var("NGC_MODE_DRAW").is_ok_and(|v| v == "0"));
    let draw_on = crate::war::draw_on() && !off;
    let mut placed: Vec<Vec2> = Vec::new();
    for (i, (z, d)) in st.zones.iter().zip(m.zones.iter_mut()).enumerate() {
        // the rings' colours: the band and the curtain the holder's (grey and dim while the chain locks it for the
        // player), the arc the side pushing it (or the side its balance leans to), amber pulsing while contested
        let locked = z.locked[SIDE as usize - 1] && z.holder != SIDE;
        let hold = if locked { [0.5, 0.5, 0.5] } else { side_rgb(z.holder) };
        let lean = if z.push != 0 {
            z.push
        } else if z.bal > 0.0 {
            1
        } else {
            2
        };
        let (arc_rgb, arc_a) = if z.contested { (AMBER, 0.45 + 0.5 * pulse) } else { (side_rgb(lean), 0.8) };
        let set = |mats: &mut Assets<ModelMaterial>, h: &Handle<ModelMaterial>, rgb: [f32; 3], a: f32| {
            if let Some(mut mm) = mats.get_mut(h) {
                let want = Color::linear_rgba(rgb[0], rgb[1], rgb[2], a);
                if mm.base.base_color != want {
                    mm.base.base_color = want;
                    mm.base.emissive = LinearRgba::rgb(rgb[0], rgb[1], rgb[2]);
                }
            }
        };
        set(&mut materials, &d.mats[0], hold, if locked { 0.5 } else { 0.85 });
        set(
            &mut materials,
            &d.mats[1],
            if z.contested { AMBER } else { hold },
            if z.contested { 0.12 + 0.2 * pulse } else { 0.22 },
        );
        set(&mut materials, &d.mats[2], arc_rgb, arc_a);
        // the arc's fill: |bal| of the ring (redrawn when it moves by a segment)
        let n = ((z.bal.abs() * SEGS as f64).round() as usize).min(SEGS);
        if n != d.shown
            && let Some(mut mesh) = meshes.get_mut(&d.fill_mesh)
        {
            d.shown = n;
            *mesh = strip_mesh(&d.arc, n);
        }
        for e in [d.band, d.curtain, d.edge, d.pillar, d.fill] {
            if let Ok(mut v) = vis3d.get_mut(e) {
                let want = if draw_on { Visibility::Inherited } else { Visibility::Hidden };
                if *v != want {
                    *v = want;
                }
            }
        }
        // the label over the zone: its letter, name, distance; held / taking / contested
        let top = Vec3::new(z.x as f32, d.y + 14.0, z.z as f32);
        let dist = eye.distance(Vec3::new(z.x as f32, d.y, z.z as f32));
        let (mark, short) = mark_of(&z.name);
        if let Ok((mut text, mut colour, mut node, mut vis, ..)) = texts.get_mut(d.label) {
            match camera.world_to_viewport(&gt, top) {
                Ok(p) if dist < 6000.0 && (eye - top).dot(*ctf.forward()) < 0.0 => {
                    let state = if z.contested {
                        "CONTESTED"
                    } else if locked {
                        "LOCKED"
                    } else if z.player_in {
                        "YOU ARE IN IT"
                    } else {
                        ""
                    };
                    // (in full only for the zone he is in, the next one and those within 1.2 km: a far zone is its
                    // letter alone, so that the chain's far bases do not pile up on the horizon)
                    let full = z.player_in || Some(i) == next || dist < 1200.0;
                    let s = if full {
                        format!(
                            "{mark}\n{short}{}{:.0} M{}{state}",
                            if short.is_empty() { "" } else { "  " },
                            dist,
                            if state.is_empty() { "" } else { "  " }
                        )
                    } else {
                        mark.clone()
                    };
                    if text.0 != s {
                        text.0 = s;
                    }
                    // (kept whole on the screen: a label at its edge is pushed in, not cut)
                    let w = camera.logical_viewport_size().map_or(1920.0, |v| v.x) / k;
                    let at = Vec2::new((p.x / k - 120.0).clamp(0.0, (w - 240.0).max(0.0)), p.y / k - 30.0);
                    // (a label that would lie on one already placed this frame is left out)
                    let clash = placed.iter().any(|q: &Vec2| (q.x - at.x).abs() < 110.0 && (q.y - at.y).abs() < 44.0);
                    if !clash {
                        placed.push(at);
                    }
                    node.left = px(at.x);
                    node.top = px(at.y);
                    let c = if z.contested { AMBER } else { hold };
                    colour.0 = Color::srgb(c[0].max(0.5), c[1].max(0.5), c[2].max(0.5));
                    *vis = if clash { Visibility::Hidden } else { Visibility::Inherited };
                }
                _ => *vis = Visibility::Hidden,
            }
        }
        if let Ok((mut text, mut colour, ..)) = texts.get_mut(d.mark) {
            let s = if Some(i) == next { format!("[{mark}]") } else { mark.clone() };
            if text.0 != s {
                text.0 = s;
            }
            let c = if z.contested { if pulse > 0.5 { AMBER } else { hold } } else { hold };
            colour.0 = Color::srgb(c[0], c[1], c[2]);
        }
    }
    // ---- the HUD's lines, the banner, the spawn panel
    let inside = st.zones.iter().find(|z| z.player_in);
    let bar = inside.map(|z| {
        let n = (z.bal.abs() * 20.0).round() as usize;
        let who = if z.bal > 0.0 {
            ngc_modes::side_name(1)
        } else if z.bal < 0.0 {
            ngc_modes::side_name(2)
        } else {
            "NOBODY"
        };
        let what = if z.contested {
            "CONTESTED".to_string()
        } else if z.locked[SIDE as usize - 1] {
            "LOCKED  -  TAKE THE ONE BEFORE IT FIRST".to_string()
        } else if z.holder == SIDE && z.bal >= 1.0 {
            "HELD".to_string()
        } else if z.push == SIDE {
            "TAKING".to_string()
        } else {
            "LOSING".to_string()
        };
        (
            format!(
                "{}  [{}{}]  {:.0} % {who}  -  {what}",
                z.name,
                "#".repeat(n),
                "-".repeat(20 - n.min(20)),
                z.bal.abs() * 100.0
            ),
            if z.contested { AMBER } else { side_rgb(if z.bal > 0.0 { 1 } else { 2 }) },
        )
    });
    let outcome = st.outcome.as_ref().map(|o| {
        let who = if o.winner == 0 { "A DRAW".to_string() } else { format!("{} WINS", ngc_modes::side_name(o.winner)) };
        (format!("{}: {who}\n{}", st.def.title, o.why), side_rgb(o.winner))
    });
    let spawn = m.death.as_ref().map(|d| {
        let pts = st.spawn_points(SIDE);
        let wait = (st.respawn_at(SIDE, d.t) - st.t).max(0.0);
        let mut s =
            format!("YOU WERE KILLED  -  {}\n\nCHOOSE WHERE TO DEPLOY  (1 - 9, or Up / Down and Enter)\n\n", d.why);
        for (k, p) in pts.iter().enumerate() {
            let state = if p.open {
                "open".to_string()
            } else {
                p.opens_in.map_or("shut".into(), |t| format!("opens in {t:.0} s"))
            };
            let dist = (eye.x as f64 - p.x).hypot(eye.z as f64 - p.z);
            s += &format!(
                "{} {}  {}  ({:.1} km)  {state}{}\n",
                if k == m.sel { ">" } else { " " },
                k + 1,
                p.name,
                dist / 1000.0,
                if d.chosen.as_deref() == Some(p.name.as_str()) { "   <- CHOSEN" } else { "" }
            );
        }
        s += &match &d.chosen {
            Some(c) if wait > 0.0 => format!("\nDEPLOYING AT {c} IN {wait:.0} S"),
            Some(c) => format!("\nDEPLOYING AT {c}"),
            None if wait > 0.0 => format!("\nREADY IN {wait:.0} S"),
            None => "\nREADY: CHOOSE A POINT".to_string(),
        };
        s
    });
    for (mut text, mut colour, _, mut vis, score, barp, banner, spawnp) in &mut texts {
        let (s, c) = if score {
            (st.score_line(), [0.95, 0.96, 0.92])
        } else if barp {
            bar.clone().unwrap_or_default()
        } else if banner {
            outcome.clone().unwrap_or_default()
        } else if spawnp {
            (spawn.clone().unwrap_or_default(), [1.0, 1.0, 1.0])
        } else {
            continue;
        };
        if text.0 != s {
            text.0 = s;
        }
        let want = Color::srgb(c[0], c[1], c[2]);
        if colour.0 != want {
            colour.0 = want;
        }
        if *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        }
    }
    for mut v in &mut panel {
        let want = if spawn.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if !m.outcome_said
        && let Some(o) = &st.outcome
    {
        m.outcome_said = true;
        info!("modes: the match is over at {:.1} s: winner {} ({})", o.t, o.winner, o.why);
    }
    crate::war::keep(&mut m.draw_us, (t0.elapsed().as_secs_f64() * 1e6) as f32);
}

/// The test menu's "mode" page: the war restarted with that mode (or started, when the program has none).
pub fn choose(world: &mut World, name: &str) {
    crate::testui::close(world);
    let had_war = world.get_non_send::<WarHost>().is_some();
    if had_war {
        let ok = world.get_non_send_mut::<WarHost>().is_some_and(|mut h| h.restart());
        if !ok {
            if let Some(mut h) = world.get_non_send_mut::<WarHost>() {
                h.mode_say("THE WAR IS STILL BEING BUILT  -  CHOOSE THE MODE AGAIN IN A MOMENT".into(), "warn");
            }
            return;
        }
    } else {
        // no war at the start: the war's startup now (its ground table baked on its own thread, then its drawing)
        {
            let mut a = world.resource_mut::<crate::Args>();
            a.war = Some(4);
        }
        let args = world.resource::<crate::Args>().clone();
        let pre = crate::war::prebake(&args);
        world.insert_resource(pre);
        crate::war::init(world);
        let _ = world.run_system_once(crate::warships::init);
        let _ = world.run_system_once(crate::warair::init);
        let _ = world.run_system_once(crate::warland::init);
        let _ = world.run_system_once(crate::warfire::init);
        let _ = world.run_system_once(crate::warground::init);
        crate::warground::init_full(world);
        let _ = world.run_system_once(crate::warmachines::init);
    }
    // the old mode's drawing taken down, the new one attached at the new war's first snapshot
    let old = world.remove_non_send::<Modes>();
    let mut restarts = Vec::new();
    if let Some(o) = old {
        for d in &o.zones {
            for e in [d.band, d.curtain, d.edge, d.pillar, d.fill, d.label, d.mark] {
                if let Ok(ec) = world.get_entity_mut(e) {
                    ec.despawn();
                }
            }
        }
        restarts = o.restarts;
    }
    restarts.push(format!("{name} ({})", if had_war { "the war restarted" } else { "the war started" }));
    let mut m = Modes::new(name, None, None);
    m.restarts = restarts;
    world.insert_non_send(m);
    if let Some(mut h) = world.get_non_send_mut::<WarHost>() {
        h.mode_say(format!("NEW WAR  -  MODE: {}", name.to_uppercase()), "warn");
    }
}

/// The test menu's entries (main.rs adds them after the built-in ones).
pub fn entries(app: &mut App) {
    crate::testui::entry(app, "mode", "ADVANCE: take the chain of bases in order (restarts the war)", |w| {
        choose(w, "advance")
    });
    crate::testui::entry(app, "mode", "HOLD THE HILL: five minutes on the hill (restarts the war)", |w| {
        choose(w, "hold")
    });
    crate::testui::entry(app, "mode", "SKIRMISH: the first to 250 points (restarts the war)", |w| {
        choose(w, "skirmish")
    });
    crate::testui::entry(app, "mode", "CAMPAIGN: the war itself (restarts the war)", |w| choose(w, "campaign"));
}

/// For the report beside a picture.
pub fn summary(m: &Modes) -> String {
    let mut s = String::new();
    let stat = |v: &[f32]| {
        let mut c = v.to_vec();
        c.sort_by(f32::total_cmp);
        let mean = if c.is_empty() { 0.0 } else { c.iter().sum::<f32>() / c.len() as f32 };
        (c.len(), mean, c.last().copied().unwrap_or(0.0))
    };
    let Some(st) = &m.st else {
        s.push_str(&format!(
            "mode: {} not attached{}{}\n",
            m.name,
            if m.pending.is_some() { " (its answer awaited)" } else { "" },
            m.err.as_ref().map_or(String::new(), |e| format!(": {e}"))
        ));
        return s;
    };
    let (at, _) = m.attached.unwrap_or((st.t0, 0.0));
    s.push_str(&format!(
        "mode: {} ({}) attached at {:.1} s of war; match clock {:.1} s; {}\n",
        m.name,
        st.def.title,
        at,
        st.clock(),
        st.score_line()
    ));
    s.push_str(&format!(
        "mode applied: {} set_owner, {} owner locks (R1), {} free orders (R7), {} objectives (R2), end {} (R3); the war's answers: {}\n",
        m.applied.owner,
        m.applied.locks,
        m.applied.orders,
        m.applied.objectives,
        m.applied.end.as_deref().unwrap_or("none"),
        if m.answered.is_empty() { "none".into() } else { m.answered.join("; ") }
    ));
    for z in &st.zones {
        s.push_str(&format!(
            "mode zone {}: at ({:.0}, {:.0}) r {:.0}; bal {:+.3}, holder {}, men {:.0}/{:.0}, locked {:?}, contested {}, player in {}, open {:?}\n",
            z.name, z.x, z.z, z.r, z.bal, z.holder, z.men[0], z.men[1], z.locked, z.contested, z.player_in, z.open
        ));
    }
    for l in &m.samples {
        s.push_str(&format!("mode progress {l}\n"));
    }
    for l in &st.log {
        s.push_str(&format!("mode feed {:.1} s: {}\n", l.t, l.text));
    }
    if let Some(o) = &st.outcome {
        s.push_str(&format!("mode OUTCOME at {:.1} s: winner {} ({})\n", o.t, o.winner, o.why));
    }
    let mut tally: Vec<String> = st.tally.iter().map(|(k, t)| format!("{k} x{} = {:.0}", t.count, t.side)).collect();
    tally.truncate(24);
    s.push_str(&format!("mode tally: {}; the player's own {:.0}\n", tally.join(", "), st.player));
    let pts: Vec<String> = st
        .spawn_points(SIDE)
        .iter()
        .map(|p| {
            format!(
                "{} ({:.0}, {:.0}) {}",
                p.name,
                p.x,
                p.z,
                if p.open { "open".into() } else { format!("shut {:?}", p.opens_in) }
            )
        })
        .collect();
    s.push_str(&format!("mode spawn points (TASK FORCE): {}\n", pts.join(", ")));
    s.push_str(&format!(
        "mode player: {} deaths{}\n",
        m.deaths,
        m.death
            .as_ref()
            .map_or(String::new(), |d| format!(", dead now since {:.1} s ({}), chosen {:?}", d.t, d.why, d.chosen))
    ));
    for l in &m.stood {
        s.push_str(&format!("mode {l}\n"));
    }
    if !m.restarts.is_empty() {
        s.push_str(&format!("mode chosen from the test menu: {}\n", m.restarts.join(" -> ")));
    }
    let (n, mean, worst) = stat(&m.step_us);
    let (dn, dmean, dworst) = stat(&m.draw_us);
    s.push_str(&format!(
        "mode cost on the main thread: step and spawn {n} frames, mean {mean:.1} us, worst {worst:.1} us; drawing {dn} frames, mean {dmean:.1} us, worst {dworst:.1} us; {} zones drawn ({} entities)\n",
        m.zones.len(),
        m.zones.len() * 7
    ));
    s
}
