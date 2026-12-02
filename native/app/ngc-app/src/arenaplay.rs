//! (arenaview1) The arena in the program (`docs/ngc1980/ARENA.md`, brief `native-briefs/arena-view1.md`): an
//! `ngc_arena::Session` of the UH-1H drawn by the program, flown by a person through exactly the actions an agent
//! would send, its seat's feed served live to a viewer on the second screen; and a recorded match played back like a
//! demo.
//!
//!   ngc1980.exe --arena e0 [--seed N] [--entrant NAME]     a person flies event E0 (the cockpit view: the seat's own)
//!     --arena-record PATH        where the record goes (default arena-runs\e0-<entrant>-s<seed>-a<n>-<unix>.rec)
//!     --arena-viewer P | off     dial the viewer listening on 127.0.0.1:P (default 7361; tools/arena-view/view.mjs)
//!     --arena-feed-port P        also listen on 127.0.0.1:P for an agent's client (serve's framing)
//!     --arena-feed-rate HZ       frames a second for a watcher that has not chosen (default 60; up to 360)
//!     --arena-pilot              the scripted pilot (ngc-arena pilot.rs) flies it from the feed's text: the check
//!   ngc1980.exe --arena-replay FILE [--arena-at S] [--arena-speed X]   a record played back in real time
//!     keys: Space pause, - / = half / double speed, Left / Right 10 s back / on, 0 - 9 a tenth of the way each,
//!     Home the start, V chase / cockpit (the entrant's own head) / free camera (right mouse + WASD, Q / E, Shift)
//!   --arena-shots 12,60,end      (with --shot) pictures at those session times; `end` 2.5 s after the end
//!
//! **What is drawn is the session's.** The session is stepped here at 360 ticks a second from its own clock (the real
//! time since its start, times the replay's speed); each frame draws the newest tick (no interpolation: a tick is
//! 2.8 ms, shorter than any display's frame, so the pose drawn is at most one tick, and less than one frame, old).
//! Its state is mirrored into the program's `Flight` (huey.rs), so the program's own Huey model, cockpit, HUD, sound,
//! cameras and rotor wash draw it; the program's `HueyHost` is built but never stepped in this mode (`huey::fly` does
//! not run). The world is the program's (the same ground profile, the same zone); the carrier is not drawn, because
//! the session has none.
//!
//! **The person's controls are actions.** Each frame his stick, throttle, pedals and keys (binds.rs) become one
//! `ngc_arena::Action` (only what changed, axes to 0.001, the head to 0.5 deg), naming as `seq` the tick he was last
//! shown; it is applied to the session at the next tick, recorded and sent to the watchers. Nothing else touches the
//! session: the keyboard's stick and collective are integrated here, at heli.js's own rates, into axis values.

use crate::binds::{Act as A, Ctl};
use crate::huey::Flight;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use ngc_arena::feed::{Feed, snapshot};
use ngc_arena::perception::{Perceiver, brief};
use ngc_arena::pilot::Pilot;
use ngc_arena::session::{Drawn, Record, ResultInfo, Session, SessionConfig};
use ngc_arena::yaml::{Node as Y, to_yaml};
use ngc_arena::{Action, Press, TICK_HZ, Watch, WatchConfig};
use ngc_core::jsmath as m;
use ngc_models_air::hueycockpit::Dispenser;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// The arena's switches (main.rs `Args::arena`).
#[derive(Clone, Debug, Default)]
pub struct Opts {
    pub event: Option<String>,
    pub seed: u32,
    pub replay: Option<String>,
    pub entrant: Option<String>,
    pub record: Option<String>,
    pub feed_port: Option<u16>,
    /// None: the default port; Some(None): off
    pub viewer: Option<Option<u16>>,
    pub rate: Option<f64>,
    pub at: f64,
    pub speed: Option<f64>,
    pub pilot: bool,
    /// session times for pictures (f64::INFINITY: the end)
    pub shots: Vec<f64>,
    /// `--arena-seat socket`: the seat is held by an agent's client on the session's socket
    pub socket: bool,
    /// `--arena-seat-port P`: listen for that client on 127.0.0.1:P (a client on Windows' side)
    pub seat_port: Option<u16>,
    /// `--arena-seat-dial P | off`: dial the WSL bridge (tools/arena-view/view.mjs `--seat-bridge`) at 127.0.0.1:P
    pub seat_dial: Option<Option<u16>>,
    /// `--arena-text auto | off | N`: the YAML on a second monitor (arenatext.rs)
    pub text: Option<String>,
    /// `--entrant-kind person | verified_agent | open_agent | anchor` for the ladder's entrant record
    pub kind: Option<String>,
}

impl Opts {
    pub fn on(&self) -> bool {
        self.event.is_some() || self.replay.is_some()
    }
}

/// Whether main.rs's argument loop should hand this flag to [`parse`].
pub fn takes(s: &str) -> bool {
    matches!(
        s,
        "--arena"
            | "--seed"
            | "--entrant"
            | "--arena-record"
            | "--arena-viewer"
            | "--arena-feed-port"
            | "--arena-feed-rate"
            | "--arena-replay"
            | "--arena-at"
            | "--arena-speed"
            | "--arena-shots"
            | "--arena-pilot"
            | "--arena-seat"
            | "--arena-seat-port"
            | "--arena-seat-dial"
            | "--arena-text"
            | "--entrant-kind"
    )
}

pub fn parse(o: &mut Opts, flag: &str, it: &mut dyn Iterator<Item = String>) -> Result<(), String> {
    if flag == "--arena-pilot" {
        o.pilot = true;
        return Ok(());
    }
    let v = it.next().ok_or(format!("{flag} needs a value"))?;
    let num = |v: &str| v.parse::<f64>().map_err(|_| format!("{flag} {v}: not a number"));
    match flag {
        "--arena" => {
            if v != "e0" {
                return Err(format!("--arena {v}: only event e0 exists"));
            }
            o.event = Some(v);
        }
        "--seed" => o.seed = num(&v)? as u32,
        "--entrant" => o.entrant = Some(v),
        "--arena-record" => o.record = Some(v),
        "--arena-viewer" => o.viewer = Some(if v == "off" { None } else { Some(num(&v)? as u16) }),
        "--arena-feed-port" => o.feed_port = Some(num(&v)? as u16),
        "--arena-feed-rate" => o.rate = Some(num(&v)?.clamp(1.0, TICK_HZ as f64)),
        "--arena-replay" => o.replay = Some(v),
        "--arena-at" => o.at = num(&v)?,
        "--arena-speed" => o.speed = Some(num(&v)?),
        "--arena-seat" => match v.as_str() {
            "human" => (o.pilot, o.socket) = (false, false),
            "pilot" => (o.pilot, o.socket) = (true, false),
            "socket" => (o.pilot, o.socket) = (false, true),
            _ => return Err(format!("--arena-seat {v}: human, socket or pilot")),
        },
        "--arena-seat-port" => o.seat_port = Some(num(&v)? as u16),
        "--arena-seat-dial" => o.seat_dial = Some(if v == "off" { None } else { Some(num(&v)? as u16) }),
        "--arena-text" => o.text = Some(v),
        "--entrant-kind" => o.kind = Some(v),
        "--arena-shots" => {
            for s in v.split(',') {
                o.shots.push(if s == "end" { f64::INFINITY } else { num(s)? });
            }
        }
        _ => return Err(format!("{flag}?")),
    }
    Ok(())
}

/// The viewer's port when none is named (tools/arena-view/view.mjs listens there).
pub const VIEWER_PORT: u16 = 7361;
/// The seat's bridge on WSL's side (view.mjs `--seat-bridge`): the program dials it; the agent connects to 7360 there.
pub const SEAT_BRIDGE_PORT: u16 = 7362;
pub const AGENT_PORT: u16 = 7360;

/// main.rs `bench` holds its picture while the arena's own are still to be taken.
static HOLD_SHOT: AtomicBool = AtomicBool::new(false);
pub fn hold_shot() -> bool {
    HOLD_SHOT.load(Ordering::Relaxed)
}

/// Whether the arena runs (a run condition).
pub fn on(a: Res<crate::Args>) -> bool {
    a.arena.on()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cam {
    Chase,
    Cockpit,
    Free,
}

struct Replay {
    rec: Record,
    path: String,
    /// the next action of the record
    i: usize,
    speed: f64,
    paused: bool,
    /// the digest the record names, and the one a re-run in process reached
    check: (u64, u64),
    /// the entrant's frame rate (its `rate_hz`; serve's 30 until it asks)
    rate: f64,
    last_action: Option<(u64, String)>,
    last_set: Option<(u64, String)>,
    /// who flew it (the ladder's result record beside it, `<record>.result.json`, when there is one)
    entrant: Option<String>,
}

/// The arena's state (a non-send resource: the session holds the damage model's dice in an `Rc`).
pub struct ArenaPlay {
    o: Opts,
    s: Session,
    per: Perceiver,
    watch: Option<Watch>,
    rp: Option<Replay>,
    /// session seconds of real time run (times the speed), and the wall clock of the last frame
    clock: f64,
    last: Option<Instant>,
    frames: u32,
    /// the tick the last frame drew (what the person was shown: his next action names it)
    shown: u64,
    sent: Action,
    sas_chosen: bool,
    kb: [f64; 3],
    coll: f64,
    last_thr: Option<f64>,
    thr_src: bool,
    delays: Vec<f64>,
    last_action: Option<(u64, String)>,
    pilot: Option<(Pilot, Feed, Option<Action>)>,
    attempt: u32,
    written: Option<String>,
    done_at: Option<Instant>,
    cam: Cam,
    free: (Vec3, f32, f32),
    shot_base: Option<String>,
    shots_left: Vec<f64>,
    refused: Option<(String, Instant)>,
    snaps: u64,
    snap_rate: (u64, Instant, f64),
    note_at: Option<Instant>,
    jump: Option<f64>,
    /// the frames as the text screen folds them (arenatext.rs)
    text: Option<crate::arenatext::TextFeed>,
    /// the newest action that set, pressed or turned something, whoever sent it: tick, its line, when
    shown_action: Option<(u64, String, Instant)>,
    /// the agent on the socket: its last note, the delay of its last answer (ms, its frame to its arrival), all of
    /// them, and whether it left
    seat_note: Option<String>,
    seat_delay: Option<f64>,
    wall_delays: Vec<f64>,
    seat_left: bool,
}

fn entrant(o: &Opts) -> String {
    o.entrant.clone().unwrap_or_else(|| {
        if o.pilot {
            "scripted-pilot-e0".into()
        } else if o.socket {
            "agent".into()
        } else {
            "person".into()
        }
    })
}

fn seat_word(o: &Opts) -> &'static str {
    if o.pilot {
        "pilot"
    } else if o.socket {
        "socket"
    } else {
        "human"
    }
}

fn new_session(o: &Opts) -> Session {
    let mut s = Session::new(SessionConfig::e0(o.seed));
    s.drawn.on = true;
    s
}

/// Startup, after huey.rs's: the session (or the record's), the watch, the overlay.
pub fn init(world: &mut World) {
    let args = world.resource::<crate::Args>().clone();
    let o = args.arena.clone();
    if !o.on() {
        return;
    }
    let t0 = Instant::now();
    let mut rp = None;
    let mut s = match &o.replay {
        Some(path) => {
            let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("arena: cannot read {path}: {e}"));
            let rec = Record::from_text(&text).unwrap_or_else(|e| panic!("arena: {path} is not a record: {e}"));
            let back = rec.replay().unwrap_or_else(|e| panic!("arena: {path} cannot be re-run: {e}"));
            info!(
                "arena: record {path}: {} ticks, {} actions; re-run to digest {:016x}, recorded {:016x} in {:.2} s",
                rec.ticks,
                rec.actions.len(),
                back.digest(),
                rec.digest,
                t0.elapsed().as_secs_f64()
            );
            let rate =
                rec.actions.iter().find_map(|(_, a)| Action::parse(a).ok().and_then(|a| a.rate_hz)).unwrap_or(30.0);
            let mut s = rec.session().expect("session");
            s.drawn.on = true;
            rp = Some(Replay {
                check: (rec.digest, back.digest()),
                rec,
                path: path.clone(),
                i: 0,
                speed: o.speed.unwrap_or(1.0),
                paused: false,
                rate,
                last_action: None,
                last_set: None,
                entrant: std::fs::read_to_string(format!("{path}.result.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                    .and_then(|v| v["entrants"][0]["entrant"].as_str().map(str::to_string)),
            });
            s
        }
        None => new_session(&o),
    };
    let per = Perceiver::new(&mut s);
    let holder = match &rp {
        Some(r) => format!("the record {}", r.path),
        None if o.socket => "the agent on the seat's socket".into(),
        None => format!("{} (in the program)", entrant(&o)),
    };
    let socket = o.socket && rp.is_none();
    let cfg = WatchConfig {
        listen: o.feed_port,
        dial: o.viewer.unwrap_or(Some(VIEWER_PORT)),
        rate_hz: rp.as_ref().map_or(o.rate.unwrap_or(60.0), |r| o.rate.unwrap_or(r.rate)),
        holder,
        seat_listen: o.seat_port.filter(|_| socket),
        seat_dial: if socket { o.seat_dial.unwrap_or(Some(SEAT_BRIDGE_PORT)) } else { None },
        ..WatchConfig::default()
    };
    let watch = match Watch::start(cfg, to_yaml(&brief(&s))) {
        Ok(w) => Some(w),
        Err(e) => {
            warn!("arena: the feed is not served: {e}");
            None
        }
    };
    info!(
        "arena: {} ready in {:.1} s; the feed {}",
        if rp.is_some() { "replay" } else { "session" },
        t0.elapsed().as_secs_f64(),
        match &watch {
            Some(w) => format!(
                "dials 127.0.0.1:{}{}",
                w.config().dial.map_or("-".into(), |p| p.to_string()),
                w.port().map_or(String::new(), |p| format!(", listens on 127.0.0.1:{p}"))
            ),
            None => "is off".into(),
        }
    );
    let shot_base = args.shot.as_ref().map(|p| p.trim_end_matches(".png").to_string());
    if shot_base.is_some() && !o.shots.is_empty() {
        HOLD_SHOT.store(true, Ordering::Relaxed);
    }
    let pilot = o.pilot.then(|| (Pilot::new(), Feed::new(3.0), None));
    let cam = if rp.is_some() || !args.cockpit && args.chase.is_some() { Cam::Chase } else { Cam::Cockpit };
    let coll = s.ctl.collective;
    let mut shots = o.shots.clone();
    shots.sort_by(|a, b| a.total_cmp(b));
    let jump = (o.at > 0.0 && rp.is_some()).then_some(o.at);
    world.insert_non_send(ArenaPlay {
        s,
        per,
        watch,
        rp,
        clock: 0.0,
        last: None,
        frames: 0,
        shown: 0,
        sent: Action::default(),
        sas_chosen: false,
        kb: [0.0; 3],
        coll,
        last_thr: None,
        thr_src: false,
        delays: Vec::new(),
        last_action: None,
        pilot,
        attempt: 1,
        written: None,
        done_at: None,
        cam,
        free: (Vec3::ZERO, 0.0, 0.0),
        shot_base,
        shots_left: shots,
        refused: None,
        snaps: 0,
        snap_rate: (0, Instant::now(), 0.0),
        note_at: None,
        jump,
        text: (o.text.as_deref() != Some("off")).then(crate::arenatext::TextFeed::new),
        shown_action: None,
        seat_note: None,
        seat_delay: None,
        wall_delays: Vec::new(),
        seat_left: false,
        o,
    });
    {
        let mut fl = world.resource_mut::<Flight>();
        fl.chase = cam == Cam::Chase;
    }
    world.spawn((
        Text::new(""),
        TextFont { font_size: FontSize::Px(18.0), ..default() },
        TextColor(Color::srgb(1.0, 0.93, 0.55)),
        // (below the HUD's lines, whose second line runs past the middle of the screen)
        Node { position_type: PositionType::Absolute, top: px(150), right: px(14), ..default() },
        ArenaText,
    ));
}

#[derive(Component)]
pub struct ArenaText;

fn q3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0 + 0.0
}

fn q_head(x: f64) -> f64 {
    (x * 2.0).round() / 2.0 + 0.0
}

impl ArenaPlay {
    /// A snapshot is due at this tick: for a watcher, or for the scripted pilot (30 a second).
    fn snap_due(&self, tick: u64) -> (bool, bool, bool) {
        let text = self.text.is_some() && tick.is_multiple_of(6);
        let pilot = self.pilot.is_some() && tick.is_multiple_of(12);
        let watch = self.watch.as_ref().is_some_and(|w| w.wants(tick));
        (watch, pilot, text)
    }

    /// The person's controls this frame as the action an agent would send (only what changed).
    fn person_action(&mut self, ctl: &Ctl, fl: &mut Flight, dt: f64) -> Option<Action> {
        let st = &ctl.st;
        let h = |a: A| ctl.held(a);
        let g = &self.s.game;
        let hw_stick = matches!(st.stick, Some((Some(_), Some(_))));
        // the keyboard's stick: heli.js `read` (the assist on: 2.5 a second out, 4 back; off with the force trim
        // holding: 1.2 out and it stays; off without: 1.2 out, 3 back); the pedals 3 out, 4 back
        let kx = h(A::StickRight) as i32 as f64 - h(A::StickLeft) as i32 as f64;
        let ky = h(A::StickAft) as i32 as f64 - h(A::StickFwd) as i32 as f64;
        let kp = h(A::PedalRight) as i32 as f64 - h(A::PedalLeft) as i32 as f64;
        let sas = g.hi.sas;
        let hold = !sas && g.sy.trim;
        let kb = &mut self.kb;
        for (i, k) in [kx, ky].into_iter().enumerate() {
            kb[i] = if k != 0.0 {
                (kb[i] + k * if sas { 2.5 } else { 1.2 } * dt).clamp(-1.0, 1.0)
            } else if hold {
                kb[i]
            } else {
                let r = if sas { 4.0 } else { 3.0 } * dt;
                kb[i] - kb[i].clamp(-r, r)
            };
        }
        kb[2] =
            if kp != 0.0 { (kb[2] + kp * 3.0 * dt).clamp(-1.0, 1.0) } else { kb[2] - kb[2].clamp(-4.0 * dt, 4.0 * dt) };
        // the force trim on a real stick (trim.rs), as huey.rs applies it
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
        let (cx, cy, mut ped) = if let Some((Some(x), Some(y))) = st.stick {
            let r = st.rudder.unwrap_or(0.0);
            let [tx, ty, tz] = fl.trim.step([x, y, r], ti, dt);
            (tx, ty, tz)
        } else {
            (kb[0], kb[1], kb[2])
        };
        if st.rudder.is_none_or(|r| r.abs() <= 0.001) && kp != 0.0 || !hw_stick && st.rudder.is_none() {
            ped = kb[2];
        }
        // the collective: the keys at 0.4 a second, or the throttle lever once it has moved (whichever moved last)
        let (up, dn) = (h(A::CollUp), h(A::CollDown));
        if up || dn {
            self.thr_src = false;
            self.coll = (self.coll + (up as i32 as f64 - dn as i32 as f64) * 0.4 * dt).clamp(0.0, 1.0);
        }
        if let Some(th) = st.throttle {
            let last = *self.last_thr.get_or_insert(th);
            if (th - last).abs() > 0.03 {
                self.thr_src = true;
            }
            if self.thr_src {
                self.coll = th;
                self.last_thr = Some(th);
            }
        }
        // the head: the seat's look (huey.rs `follow`: + left, + up, on the eye's -0.16 rad); from the chase camera
        // the seat's head looks ahead
        let (hy, hp) = if fl.chase {
            (0.0, self.s.cfg.rules.eye_pitch_deg)
        } else {
            (-(fl.head_look[0] as f64).to_degrees(), (-0.16 + fl.head_look[1] as f64).to_degrees())
        };
        let mut a = Action { seq: Some(self.shown), ..Action::default() };
        let cyc = [q3(cx), q3(cy)];
        if self.sent.cyclic != Some(cyc) {
            a.cyclic = Some(cyc);
        }
        let c = q3(self.coll);
        if self.sent.collective != Some(c) {
            a.collective = Some(c);
        }
        let p = q3(ped);
        if self.sent.pedal != Some(p) {
            a.pedal = Some(p);
        }
        let (hy, hp) = (q_head(hy), q_head(hp));
        if self.sent.head_yaw != Some(hy) || self.sent.head_pitch != Some(hp) {
            (a.head_yaw, a.head_pitch) = (Some(hy), Some(hp));
        }
        // the switches (binds.rs actions) that the arena's action set has; the others are shown as refused
        for (act, p) in [
            (A::Sas, Press::Sas),
            (A::ForceTrimSw, Press::Trim),
            (A::Engine, Press::Engine),
            (A::HydBoost, Press::Hyd),
            (A::FireExt, Press::FireExt),
            (A::LandingLight, Press::Light),
        ] {
            if ctl.pressed(act) {
                a.press.push(p);
            }
        }
        if a.press.contains(&Press::Sas) {
            self.sas_chosen = true;
        }
        for (act, name) in [
            (A::Sight, "the reflex sight"),
            (A::Flare, "flares"),
            (A::Chaff, "chaff"),
            (A::Logistics, "logistics"),
            (A::Fire, "the door gun"),
            (A::Rockets, "rockets"),
            (A::Bombs, "bombs"),
            (A::Winch, "the winch"),
            (A::Starter, "the starter"),
        ] {
            if ctl.pressed(act) {
                self.refused = Some((format!("NOT IN THE ARENA'S CONTROLS (E0): {name}"), Instant::now()));
            }
        }
        // a person on the keyboard keeps the assist, as in the program (its keys never turn it off): his first
        // action makes it his choice, as `sas_on` does for an agent
        if !hw_stick && sas && !g.hi.sas_by_user && !self.sas_chosen && a.cyclic.is_some() {
            self.sas_chosen = true;
            a.press.insert(0, Press::SasOn);
        }
        if a.cyclic.is_none()
            && a.collective.is_none()
            && a.pedal.is_none()
            && a.head_yaw.is_none()
            && a.press.is_empty()
        {
            return None;
        }
        Some(a)
    }

    fn apply(&mut self, a: &Action) {
        if let Some(c) = a.cyclic {
            self.sent.cyclic = Some(c);
        }
        if let Some(c) = a.collective {
            self.sent.collective = Some(c);
        }
        if let Some(p) = a.pedal {
            self.sent.pedal = Some(p);
        }
        if a.head_yaw.is_some() {
            (self.sent.head_yaw, self.sent.head_pitch) = (a.head_yaw, a.head_pitch);
        }
        if let Some(q) = a.seq {
            self.delays.push(self.s.tick.saturating_sub(q) as f64 * 1000.0 / TICK_HZ as f64);
        }
        self.s.apply(a);
        let line = a.to_yaml_line();
        if shows(a) {
            self.shown_action = Some((self.s.tick, line.clone(), Instant::now()));
        }
        self.last_action = Some((self.s.tick, line));
        if let Some(w) = &self.watch {
            w.action(self.s.tick, a);
        }
    }

    /// The agent's actions that arrived on the seat's socket, at this tick (as `serve` takes them).
    fn take_seat(&mut self) {
        let Some(w) = &self.watch else { return };
        for i in w.take_seat() {
            let a = i.action;
            if let Some(q) = a.seq {
                self.delays.push(self.s.tick.saturating_sub(q) as f64 * 1000.0 / TICK_HZ as f64);
            }
            if let Some(d) = i.delay_ms {
                self.wall_delays.push(d);
                self.seat_delay = Some(d);
            }
            if let Some(n) = i.notes.last() {
                self.seat_note = Some(n.clone());
            }
            self.s.apply(&a);
            let line = a.to_yaml_line();
            if shows(&a) {
                self.shown_action = Some((self.s.tick, line.clone(), Instant::now()));
            }
            self.last_action = Some((self.s.tick, line));
            w.action_noted(self.s.tick, &a, i.delay_ms, &i.notes);
        }
    }

    pub fn text_feed(&self) -> Option<&crate::arenatext::TextFeed> {
        self.text.as_ref()
    }

    /// The text screen's right-hand column: the action being sent, the agent's note and delay, the match, the feed.
    pub fn text_side(&self) -> Vec<crate::arenatext::Line> {
        use crate::arenatext::{LIT_S, Line};
        let mut l: Vec<Line> = Vec::new();
        let p = |t: String| Line::plain(t);
        let who = match (&self.rp, self.o.pilot, self.o.socket) {
            (Some(_), _, _) => "THE ENTRANT'S ACTION (RECORDED)",
            (None, true, _) => "THE SCRIPTED PILOT'S ACTION",
            (None, _, true) => "THE AGENT'S ANSWER",
            _ => "HIS INPUTS, AS THE ACTION AN AGENT SENDS",
        };
        l.push(Line { text: who.into(), lit: 0.0, dim: true });
        let c = &self.s.ctl;
        let lit = self.shown_action.as_ref().map_or(0.0, |x| (1.0 - x.2.elapsed().as_secs_f32() / LIT_S).max(0.0));
        l.push(p("set:".into()));
        l.push(Line { text: format!("  cyclic: [{:.3}, {:.3}]", c.cyclic[0], c.cyclic[1]), lit, dim: false });
        l.push(Line { text: format!("  collective: {:.3}", c.collective), lit, dim: false });
        l.push(Line { text: format!("  pedal: {:.3}", c.pedal), lit, dim: false });
        l.push(p(format!("head: {{yaw_deg: {:.0}, pitch_deg: {:.0}}}", self.s.head.target[0], self.s.head.target[1])));
        if let Some((t, line, _)) = &self.shown_action {
            for chunk in wrap(&format!("tick {t}: {line}"), 46) {
                l.push(Line { text: chunk, lit: 0.0, dim: true });
            }
            if let Some(q) = Action::parse(line).ok().and_then(|a| a.seq) {
                l.push(p(format!(
                    "answers frame {q}: {:.1} ms later",
                    t.saturating_sub(q) as f64 * 1000.0 / TICK_HZ as f64
                )));
            }
        }
        if self.o.socket && self.rp.is_none() {
            if let Some(d) = self.seat_delay {
                l.push(p(format!("its last answer: {d:.0} ms after its frame")));
            }
            if let Some(n) = &self.seat_note {
                l.push(Line { text: "its note:".into(), lit: 0.0, dim: true });
                for chunk in wrap(n, 46).into_iter().take(4) {
                    l.push(p(format!("  {chunk}")));
                }
            }
        }
        l.push(p(String::new()));
        let s = &self.s;
        l.push(Line { text: "THE MATCH".into(), lit: 0.0, dim: true });
        l.push(p(format!(
            "{}  {}  seed {}",
            if self.rp.is_some() { "REPLAY" } else { "LIVE" },
            s.cfg.event.name,
            s.cfg.seed
        )));
        match &self.rp {
            Some(r) => {
                l.push(p(format!("flown by {}", r.entrant.clone().unwrap_or_else(|| "(not named)".into()))));
                l.push(p(format!(
                    "x{}{}   check: {}",
                    r.speed,
                    if r.paused { "  PAUSED" } else { "" },
                    if r.check.0 == r.check.1 { "the same" } else { "DIFFERENT (other platform?)" }
                )));
            }
            None => l.push(p(format!("{} ({})", entrant(&self.o), seat_word(&self.o)))),
        }
        l.push(p(format!("goal pad-{} {}", s.dest.island, s.dest.name)));
        l.push(p(format!("t {:.1} s   score {:.0}", s.t(), s.running_score())));
        l.push(p(s.outcome.as_ref().map_or("running".to_string(), |o| format!("{o:?}"))));
        if self.o.socket && self.rp.is_none() {
            let st = self.watch.as_ref().map(|w| w.seat()).unwrap_or_default();
            l.push(p(if s.done() {
                "the match is over".into()
            } else if self.seat_left {
                "the agent left".into()
            } else if st.started {
                "the agent is flying".into()
            } else {
                format!("waiting for the agent (127.0.0.1:{AGENT_PORT} on WSL)")
            }));
        }
        if s.done() {
            for (n, what, pts) in &s.score.parts {
                l.push(Line { text: format!("  {n:<12} {what:<16} {:+.0}", pts + 0.0), lit: 0.0, dim: false });
            }
        }
        l.push(p(String::new()));
        if let Some(tf) = &self.text {
            l.push(Line { text: "THE FEED".into(), lit: 0.0, dim: true });
            l.push(p(format!("frames shown here: 60 a second ({} so far)", tf.frames)));
        }
        if let Some(w) = &self.watch {
            for x in w.watchers().iter().filter(|x| x.alive) {
                l.push(p(format!("{} {} at {:.0}/s", if x.holder { "seat" } else { "watcher" }, x.peer, x.rate_hz)));
            }
        }
        l
    }

    /// One tick, and the snapshot if one is due.
    fn tick(&mut self, snaps: bool) {
        if self.o.socket && self.rp.is_none() {
            self.take_seat();
        }
        // the scripted pilot's answer to the frame before (it answers at once: delay 0)
        if let Some(a) = self.pilot.as_mut().and_then(|p| p.2.take()) {
            self.apply(&a);
        }
        if let Some(rp) = self.rp.as_mut() {
            while rp.i < rp.rec.actions.len() && rp.rec.actions[rp.i].0 == self.s.tick {
                let line = rp.rec.actions[rp.i].1.clone();
                let a = Action::parse(&line).expect("a recorded action");
                if let Some(r) = a.rate_hz {
                    rp.rate = r;
                    if let (Some(w), None) = (&self.watch, self.o.rate) {
                        w.set_default_rate(r);
                    }
                }
                self.s.apply(&a);
                if let Some(w) = &self.watch {
                    w.action(self.s.tick, &a);
                }
                if shows(&a) {
                    self.shown_action = Some((self.s.tick, line.clone(), Instant::now()));
                }
                if a.cyclic.is_some() || a.collective.is_some() || a.pedal.is_some() || !a.press.is_empty() {
                    rp.last_set = Some((self.s.tick, line.clone()));
                }
                rp.last_action = Some((self.s.tick, line));
                rp.i += 1;
            }
        }
        self.s.step();
        let (w, p, t) = self.snap_due(self.s.tick);
        let end = self.s.done();
        if snaps && (w || p || t) || end {
            let snap = snapshot(&mut self.s, &mut self.per);
            self.snaps += 1;
            if (t || end)
                && let Some(tf) = self.text.as_mut()
            {
                tf.take(&snap);
            }
            if p && let Some((pilot, feed, next)) = self.pilot.as_mut() {
                let (text, _) = feed.compose(&snap);
                match Action::parse(&pilot.decide(&text)) {
                    Ok(a) => {
                        if a.resync {
                            feed.force_full = true;
                        }
                        feed.acknowledge(a.seq, None);
                        *next = Some(a);
                    }
                    Err(e) => feed.acknowledge(None, Some(e)),
                }
            }
            if let Some(watch) = &self.watch {
                if end {
                    watch.publish_end(snap);
                } else if w {
                    watch.publish(snap);
                }
            }
        }
    }

    fn status(&self, fl: &Flight) -> Y {
        let s = &self.s;
        let mut kv: Vec<(&str, Y)> = vec![
            ("mode", Y::str(if self.rp.is_some() { "replay" } else { "live" })),
            ("event", Y::str(s.cfg.event.name)),
            ("seed", Y::int(s.cfg.seed as i64)),
            ("dest", Y::str(format!("pad-{} {}", s.dest.island, s.dest.name))),
            ("t", Y::num(s.t(), 1)),
            ("tick", Y::int(s.tick as i64)),
            ("score", Y::num(s.running_score(), 0)),
            ("state", Y::str(s.outcome.as_ref().map_or("running", |o| o.word()))),
            ("camera", Y::str(format!("{:?}", self.cam).to_lowercase())),
        ];
        match &self.rp {
            Some(r) => {
                kv.push(("record", Y::str(r.path.clone())));
                if let Some(e) = &r.entrant {
                    kv.push(("entrant", Y::str(e.clone())));
                    kv.push(("kind", Y::str("from its result record")));
                }
                kv.push(("of_s", Y::num(r.rec.ticks as f64 / r.rec.tick_hz as f64, 1)));
                kv.push(("speed", Y::num(r.speed, 2)));
                kv.push(("paused", Y::Bool(r.paused)));
                kv.push(("digest", Y::str(format!("{:016x}", r.check.0))));
                kv.push(("rerun", Y::str(format!("{:016x}", r.check.1))));
                kv.push(("check", Y::str(if r.check.0 == r.check.1 { "same" } else { "DIFFERENT" })));
            }
            None => {
                kv.push(("entrant", Y::str(entrant(&self.o))));
                kv.push(("kind", Y::str(self.kind().as_str())));
                kv.push(("seat", Y::str(seat_word(&self.o))));
                if let Some(d) = self.seat_delay {
                    kv.push(("delay_ms", Y::num(d, 0)));
                }
                if let Some(n) = &self.seat_note {
                    kv.push(("note", Y::str(n.clone())));
                }
                kv.push(("of_s", Y::num(s.cfg.event.limit_s, 0)));
                kv.push(("view", Y::str(if fl.chase { "chase (not the seat's)" } else { "the seat's" })));
            }
        }
        Y::map(kv)
    }

    /// The entrant's kind for the ladder: `--entrant-kind`, else by who holds the seat.
    fn kind(&self) -> ngc_ladder::record::EntrantKind {
        use ngc_ladder::record::EntrantKind as K;
        self.o.kind.as_deref().and_then(K::parse).unwrap_or(if self.o.pilot {
            K::Anchor
        } else if self.o.socket {
            K::OpenAgent
        } else {
            K::Person
        })
    }

    fn result_note(&self) -> Y {
        let s = &self.s;
        let table: Vec<Y> = s
            .score
            .parts
            .iter()
            .map(|(n, what, p)| {
                Y::map(vec![("part", Y::str(*n)), ("what", Y::str(what.clone())), ("points", Y::num(*p, 0))])
            })
            .collect();
        Y::map(vec![
            ("outcome", Y::str(s.outcome.as_ref().map_or("not finished".into(), |o| format!("{o:?}")))),
            ("score", Y::num(s.score.total(), 0)),
            ("parts", Y::List(table)),
            ("record", Y::str(self.written.clone().unwrap_or_default())),
        ])
    }

    /// The end of a live session: the record, the ladder's result and the entrant (kind person).
    fn write_record(&mut self) {
        let who = entrant(&self.o);
        let path = self.o.record.clone().unwrap_or_else(|| {
            let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            format!("arena-runs/e0-{who}-s{}-a{}-{unix}.rec", self.s.cfg.seed, self.attempt)
        });
        if let Some(dir) = std::path::Path::new(&path).parent() {
            std::fs::create_dir_all(dir).ok();
        }
        let rec = self.s.record();
        // (an agent on the socket: its frame -> arrival delays on the wall clock, as `serve` records them)
        let mut d =
            if self.o.socket && !self.wall_delays.is_empty() { self.wall_delays.clone() } else { self.delays.clone() };
        let med = ngc_arena::wire::quantile(&mut d, 0.5);
        let p95 = ngc_arena::wire::quantile(&mut d, 0.95);
        let apm = self.s.applied.len() as f64 / (self.s.t() / 60.0).max(1e-9);
        let info = ResultInfo {
            entrant: who.clone(),
            attempt: self.attempt,
            build: option_env!("NGC_COMMIT").map(str::to_string),
            replay: Some(path.clone()),
            delay: Some((if med.is_nan() { 0.0 } else { med }, if p95.is_nan() { 0.0 } else { p95 }, apm)),
        };
        let kind = self.kind();
        let ent = ngc_ladder::record::Entrant::new(&who, &who, kind);
        let res = std::fs::write(&path, rec.to_text())
            .and_then(|_| {
                std::fs::write(
                    format!("{path}.result.json"),
                    serde_json::to_string_pretty(&self.s.result_json(&info)).unwrap_or_default() + "\n",
                )
            })
            .and_then(|_| {
                std::fs::write(format!("{path}.entrant.json"), ngc_ladder::record::canonical(&ent.to_json()) + "\n")
            });
        match res {
            Ok(()) => {
                info!(
                    "arena: record written to {path} ({} actions), with .result.json and .entrant.json",
                    rec.actions.len()
                );
                self.written = Some(path);
            }
            Err(e) => {
                warn!("arena: cannot write {path}: {e}");
                self.written = Some(format!("NOT WRITTEN ({e})"));
            }
        }
    }

    fn restart_replay(&mut self) {
        let rp = self.rp.as_mut().unwrap();
        let mut s = rp.rec.session().expect("session");
        s.drawn.on = true;
        rp.i = 0;
        rp.last_action = None;
        rp.last_set = None;
        self.per = Perceiver::new(&mut s);
        self.shown_action = None;
        if let Some(tf) = self.text.as_mut() {
            tf.reset();
        }
        self.s = s;
        if let Some(w) = &self.watch {
            w.reset(to_yaml(&brief(&self.s)));
        }
    }
}

/// The game's state as the rest of the program reads it (huey.rs `mirror`, from the session).
fn mirror(s: &Session, fl: &mut Flight, d: Drawn) {
    let g = &s.game;
    fl.sim.clone_from(&g.h);
    fl.look = Some(g.heli_look());
    fl.panel = Some(g.heli_panel(fl.hover.as_deref()));
    fl.cm = Dispenser { flare: g.cm.flare as u32, chaff: g.cm.chaff as u32, queued: g.cm.queue.len() as u32 };
    fl.sight = g.sight.as_ref().map_or((false, false, 1.0), |s| (s.deployed, s.lamp, s.bril));
    let (sas, source) = g.z.ctl.as_ref().map_or((false, String::new()), |(c, _)| (c.sas, c.source.clone()));
    let ias = m::hypot2(s.avatar.vel.x, s.avatar.vel.z) * 1.944;
    let hdg = (g.h.heading() * 180.0 / std::f64::consts::PI + 360.0) % 360.0;
    fl.line = g.huey_line(ias, hdg, m::max(0.0, g.h.agl), sas, &source);
    let hint = g.huey_hint();
    fl.hint = if !hint.is_empty() {
        hint
    } else if let Some(svc) = g.z.svc.as_ref() {
        if g.g.fuel < 97.0 { format!("{}  -  REFUELLING", svc.name) } else { format!("{}  -  READY", svc.name) }
    } else {
        String::new()
    };
    fl.alive = g.z.alive;
    fl.coll = g.hi.coll_kb;
    fl.sas = g.hi.sas;
    fl.fuel = g.g.fuel;
    fl.res = s.st.res;
    let t = s.t();
    fl.said = match &s.said {
        Some(sd) if t < sd.until => (sd.text.clone(), sd.until - t),
        _ => (String::new(), 0.0),
    };
    if d.huey.is_some() {
        fl.huey_sound = d.huey;
    }
    fl.sounds = d.sounds;
    fl.presses.extend(d.presses);
    fl.last_event = s.events.last().map(|e| e.0);
    if !g.z.alive {
        fl.sim.thrust = 0.0;
    }
}

/// One frame: the clock, the person's (or the record's) actions, the ticks due, what the frame draws.
#[allow(clippy::too_many_arguments)]
pub fn fly(
    mut commands: Commands,
    time: Res<Time>,
    ctl: Res<Ctl>,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Option<Res<crate::testui::Screen>>,
    mut flight: ResMut<Flight>,
    play: Option<NonSendMut<ArenaPlay>>,
    effects: Option<ResMut<crate::fxdraw::Effects>>,
    ground: Res<crate::huey::Ground>,
    text_screen: Option<Res<crate::arenatext::TextScreen>>,
) {
    let Some(mut play) = play else { return };
    let ap = &mut *play;
    let fl = &mut *flight;
    let now = Instant::now();
    let wall = ap.last.map_or(0.0, |l| (now - l).as_secs_f64());
    ap.last = Some(now);
    ap.frames += 1;
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    fl.clock += dt;
    let running = screen.is_none_or(|s| !s.paused);
    // the hat for huey.rs `follow` (it looks round)
    fl.hat = [ctl.st.hat_x.unwrap_or(0.0), ctl.st.hat_y.unwrap_or(0.0)];
    if ctl.pressed(A::View) {
        ap.cam = match (ap.cam, ap.rp.is_some()) {
            (Cam::Chase, _) => Cam::Cockpit,
            (Cam::Cockpit, true) => Cam::Free,
            _ => Cam::Chase,
        };
        if ap.cam == Cam::Free {
            ap.free = (Vec3::ZERO, f32::NAN, 0.0);
        }
    }
    // (the free camera sees her from outside: the shell is drawn)
    fl.chase = ap.cam != Cam::Cockpit;
    // the replay's own keys
    if let Some(rp) = ap.rp.as_mut() {
        let len = rp.rec.ticks as f64 / rp.rec.tick_hz as f64;
        if keys.just_pressed(KeyCode::Space) {
            rp.paused = !rp.paused;
        }
        const SPEEDS: [f64; 5] = [0.25, 0.5, 1.0, 2.0, 4.0];
        let k = SPEEDS.iter().position(|v| *v >= rp.speed - 1e-9).unwrap_or(2);
        if keys.just_pressed(KeyCode::Minus) {
            rp.speed = SPEEDS[k.saturating_sub(1)];
        }
        if keys.just_pressed(KeyCode::Equal) {
            rp.speed = SPEEDS[(k + 1).min(SPEEDS.len() - 1)];
        }
        let t = ap.s.t();
        let mut to = None;
        if keys.just_pressed(KeyCode::ArrowLeft) {
            to = Some(t - 10.0);
        }
        if keys.just_pressed(KeyCode::ArrowRight) {
            to = Some(t + 10.0);
        }
        if keys.just_pressed(KeyCode::Home) {
            to = Some(0.0);
        }
        for (i, kc) in [
            KeyCode::Digit0,
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ]
        .into_iter()
        .enumerate()
        {
            if keys.just_pressed(kc) {
                to = Some(len * i as f64 / 10.0);
            }
        }
        if let Some(to) = to {
            ap.jump = Some(to.clamp(0.0, len));
        }
    }
    // a jump (the replay's keys, --arena-at): back means a re-run from the start
    if let Some(to) = ap.jump.take() {
        if to < ap.s.t() {
            ap.restart_replay();
        }
        ap.clock = to;
        let target = (to * TICK_HZ as f64).round() as u64;
        let end = ap.rp.as_ref().map_or(u64::MAX, |r| r.rec.ticks);
        while ap.s.tick < target.min(end) && !ap.s.done() {
            let last = ap.s.tick + 1 >= target.min(end);
            ap.tick(last);
        }
        ap.s.take_drawn();
    }
    // the session's clock: real time from the 30th frame (the window and the shaders first), times the replay's speed;
    // at most a second a frame (a longer hitch is lost time, not a burst of ticks)
    let speed = ap.rp.as_ref().map_or(1.0, |r| if r.paused { 0.0 } else { r.speed });
    // (an agent on the socket: the match starts with its first document, as `serve`'s does with its connection)
    let seat = ap.watch.as_ref().map(|w| w.seat()).unwrap_or_default();
    let waiting = ap.o.socket && ap.rp.is_none() && !seat.started;
    if seat.gone && !ap.seat_left && !ap.s.done() {
        ap.seat_left = true;
        info!("arena: the agent left the seat at t {:.1} s", ap.s.t());
    }
    if running && ap.frames > 30 && !waiting && !ap.seat_left {
        ap.clock += wall.min(1.0) * speed;
    }
    let mut target = (ap.clock * TICK_HZ as f64).floor() as u64;
    if let Some(rp) = &ap.rp {
        target = target.min(rp.rec.ticks);
    }
    // Backspace: another attempt (live only; during the flight or after its end)
    let human = ap.rp.is_none() && ap.pilot.is_none() && !ap.o.socket;
    let renew = human && ctl.pressed(A::Renew);
    if target > ap.s.tick && !ap.s.done() && !ap.seat_left || renew {
        if human {
            if renew {
                ap.written = None;
                ap.done_at = None;
                ap.last_action = None;
                ap.s = new_session(&ap.o);
                ap.per = Perceiver::new(&mut ap.s);
                ap.attempt += 1;
                ap.clock = 0.0;
                ap.sent = Action::default();
                ap.sas_chosen = false;
                ap.kb = [0.0; 3];
                ap.coll = 0.0;
                ap.delays.clear();
                ap.shown_action = None;
                if let Some(tf) = ap.text.as_mut() {
                    tf.reset();
                }
                fl.trim = crate::trim::Trimmer { count: fl.trim.count, ..Default::default() };
                if let Some(w) = &ap.watch {
                    w.reset(to_yaml(&brief(&ap.s)));
                }
                target = 0;
            }
        }
        // the ticks of the time that passed while he looked at the last frame, with the controls he had; then his
        // answer to that frame takes effect now (so its delay is the frame's time, as an agent's is its loop's)
        while ap.s.tick < target && !ap.s.done() {
            ap.tick(true);
        }
        if human
            && !ap.s.done()
            && let Some(a) = ap.person_action(&ctl, fl, dt)
        {
            ap.apply(&a);
        }
    }
    let d = ap.s.take_drawn();
    // the wreck's fire (huey.rs does the same with the game's own `explode`)
    if let (Some(p), Some(mut fx)) = (d.explode, effects) {
        let mut zone = ground.0.lock().expect("ground");
        let gr = FxGround(std::cell::RefCell::new(&mut *zone));
        let mut dice = ngc_core::rng::Mulberry32::new(0x1980_a4e1);
        let o = ngc_fx::ExplodeOpts {
            fire: Some(45.0),
            debris: Some(16.0),
            color: Some(0x55613d),
            oil: Some(true),
            ..ngc_fx::ExplodeOpts::default()
        };
        fx.fx.explode(&mut dice, &gr, p.x, p.y, p.z, 2.4, &o);
    }
    mirror(&ap.s, fl, d);
    ap.shown = ap.s.tick;
    // the end: the record of a live session, once (also when the agent left the seat: the record then says void)
    if ap.s.done() || ap.seat_left {
        if ap.done_at.is_none() {
            ap.done_at = Some(now);
            if ap.rp.is_none() {
                ap.write_record();
            } else if let Some(rp) = &ap.rp {
                info!(
                    "arena: replay reached its end at tick {}: digest {:016x}, recorded {:016x}",
                    ap.s.tick,
                    ap.s.digest(),
                    rp.rec.digest
                );
            }
            if let Some(w) = &ap.watch {
                w.note("result", &ap.result_note());
            }
        }
    } else {
        ap.done_at = None;
    }
    if let Some(rp) = &ap.rp
        && ap.s.tick >= rp.rec.ticks
        && ap.done_at.is_none()
    {
        ap.done_at = Some(now);
    }
    // the watchers' status, four times a second
    if ap.note_at.is_none_or(|t| (now - t).as_secs_f64() >= 0.25) {
        ap.note_at = Some(now);
        let st = ap.status(fl);
        if let Some(w) = &ap.watch {
            w.note("status", &st);
        }
        let (n, t0, _) = ap.snap_rate;
        let secs = (now - t0).as_secs_f64();
        if secs >= 1.0 {
            ap.snap_rate = (ap.snaps, now, (ap.snaps - n) as f64 / secs);
        }
    }
    // the pictures at their session times (--arena-shots, with --shot)
    if let (Some(base), Some(&at)) = (ap.shot_base.clone(), ap.shots_left.first()) {
        let end = ap.done_at.is_some_and(|t| (now - t).as_secs_f64() >= 2.5);
        if at.is_finite() && ap.s.t() >= at || !at.is_finite() && end {
            ap.shots_left.remove(0);
            let name = if at.is_finite() { format!("{base}-t{at:.0}.png") } else { format!("{base}-end.png") };
            info!("arena: picture at t {:.2} s (tick {}): {name}", ap.s.t(), ap.s.tick);
            if let Some(w) = &ap.watch {
                w.note(
                    "shot",
                    &Y::map(vec![
                        ("t", Y::num(ap.s.t(), 3)),
                        ("tick", Y::int(ap.s.tick as i64)),
                        ("file", Y::str(name.clone())),
                    ]),
                );
            }
            // (and the YAML's window at the same frame)
            if let Some(ts) = &text_screen {
                let tname = name.trim_end_matches(".png").to_string() + "-text.png";
                commands.spawn(Screenshot::window(ts.window)).observe(save_to_disk(tname));
            }
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(name));
            if ap.shots_left.is_empty() {
                HOLD_SHOT.store(false, Ordering::Relaxed);
            }
        }
    }
}

/// After huey.rs `follow`: the replay's cockpit view is the entrant's own head; the free camera.
pub fn camera(
    play: Option<NonSendMut<ArenaPlay>>,
    flight: Res<Flight>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut cam: Single<&mut Transform, crate::MainCam>,
) {
    let Some(mut play) = play else { return };
    let ap = &mut *play;
    let s = &flight.sim;
    let pos = Vec3::new(s.pos.x as f32, s.pos.y as f32, s.pos.z as f32);
    let rot = Quat::from_xyzw(s.q.x as f32, s.q.y as f32, s.q.z as f32, s.q.w as f32);
    match ap.cam {
        // (and the scripted pilot's or the agent's: the head it turned, as its feed says)
        Cam::Cockpit if ap.rp.is_some() || ap.pilot.is_some() || ap.o.socket => {
            // the session's head: yaw + right, pitch + up (degrees, in the airframe), from the seat's eye
            let r = &ap.s.cfg.rules;
            let (y, p) = ((ap.s.head.yaw as f32).to_radians(), (ap.s.head.pitch as f32).to_radians());
            cam.translation = pos + rot * Vec3::new(r.eye[0] as f32, r.eye[1] as f32, r.eye[2] as f32);
            cam.rotation = rot * Quat::from_rotation_y(-y) * Quat::from_rotation_x(p);
        }
        Cam::Free => {
            let f = &mut ap.free;
            if f.1.is_nan() {
                // from where the chase camera was
                let (yaw, pitch, _) = cam.rotation.to_euler(EulerRot::YXZ);
                *f = (cam.translation, yaw, pitch);
            }
            if buttons.pressed(MouseButton::Right) {
                f.1 -= motion.delta.x * 0.0025;
                f.2 = (f.2 - motion.delta.y * 0.0025).clamp(-1.54, 1.54);
            }
            let rotq = Quat::from_euler(EulerRot::YXZ, f.1, f.2, 0.0);
            let mut v = Vec3::ZERO;
            for (k, d) in [
                (KeyCode::KeyW, rotq * Vec3::NEG_Z),
                (KeyCode::KeyS, rotq * Vec3::Z),
                (KeyCode::KeyA, rotq * Vec3::NEG_X),
                (KeyCode::KeyD, rotq * Vec3::X),
                (KeyCode::KeyE, Vec3::Y),
                (KeyCode::KeyQ, Vec3::NEG_Y),
            ] {
                if keys.pressed(k) {
                    v += d;
                }
            }
            let speed = if keys.pressed(KeyCode::ShiftLeft) { 120.0 } else { 20.0 };
            f.0 += v.normalize_or_zero() * speed * time.delta_secs();
            cam.translation = f.0;
            cam.rotation = rotq;
        }
        _ => {}
    }
}

/// The arena's lines on the screen (top right).
pub fn overlay(play: Option<NonSend<ArenaPlay>>, flight: Res<Flight>, mut text: Single<&mut Text, With<ArenaText>>) {
    let Some(ap) = play else { return };
    let s = &ap.s;
    let mut l: Vec<String> = Vec::new();
    let watch = match &ap.watch {
        Some(w) => {
            let ws: Vec<String> =
                w.watchers().iter().filter(|x| x.alive).map(|x| format!("{} at {:.0}/s", x.peer, x.rate_hz)).collect();
            if ws.is_empty() {
                format!(
                    "no watcher (the viewer: node native/tools/arena-view/view.mjs; dials {})",
                    w.config().dial.map_or("-".into(), |p| p.to_string())
                )
            } else {
                format!("{}   snapshots {:.0}/s", ws.join(", "), ap.snap_rate.2)
            }
        }
        None => "the feed is off".into(),
    };
    match &ap.rp {
        Some(rp) => {
            let len = rp.rec.ticks as f64 / rp.rec.tick_hz as f64;
            l.push(format!(
                "REPLAY  {}{}",
                rp.path.rsplit(['/', '\\']).next().unwrap_or(&rp.path),
                rp.entrant.as_ref().map_or(String::new(), |e| format!("   flown by {e}"))
            ));
            l.push(format!(
                "t {:6.1} / {:.1} s   tick {}   x{}{}   camera {}",
                s.t(),
                len,
                s.tick,
                rp.speed,
                if rp.paused { "   PAUSED" } else { "" },
                match ap.cam {
                    Cam::Chase => "chase",
                    Cam::Cockpit => "the entrant's head",
                    Cam::Free => "free",
                }
            ));
            l.push(format!(
                "CHECK  re-run digest {:016x}, recorded {:016x}: {}",
                rp.check.1,
                rp.check.0,
                if rp.check.0 == rp.check.1 { "THE SAME" } else { "DIFFERENT (made on another platform?)" }
            ));
            if let Some((t, a)) = &rp.last_set {
                l.push(format!("ACTION tick {t}: {}", clip(a, 90)));
            }
            l.push("Space pause   - / = speed   Left / Right 10 s   0-9 jump   Home start   V camera".into());
        }
        None => {
            l.push(format!(
                "ARENA  {}  seed {}   {} ({})   attempt {}",
                s.cfg.event.name,
                s.cfg.seed,
                entrant(&ap.o),
                match seat_word(&ap.o) {
                    "pilot" => "scripted pilot",
                    "socket" => "an agent on the socket",
                    _ => "person",
                },
                ap.attempt
            ));
            l.push(format!(
                "GOAL   land on pad-{} {}   {:.0} m from the start pad",
                s.dest.island,
                s.dest.name,
                m::hypot2(s.dest.x - s.start[0], s.dest.z - s.start[1])
            ));
            if ap.o.socket {
                let st = ap.watch.as_ref().map(|w| w.seat()).unwrap_or_default();
                l.push(if ap.seat_left {
                    "SEAT   the agent left: the match is over (void)".to_string()
                } else if st.started {
                    format!(
                        "SEAT   the agent is flying{}",
                        ap.seat_delay.map_or(String::new(), |d| format!("   its last answer {d:.0} ms after its frame"))
                    )
                } else {
                    format!(
                        "SEAT   waiting for the agent: it connects to 127.0.0.1:{AGENT_PORT} in WSL (view.mjs --seat-bridge){}",
                        if st.connected { "" } else { "   [no bridge yet]" }
                    )
                });
                if let Some(n) = &ap.seat_note {
                    l.push(format!("NOTE   {}", clip(n, 90)));
                }
            }
            if let Some((t, a)) = &ap.last_action {
                l.push(format!(
                    "{}tick {t}: {}",
                    if ap.o.socket {
                        "AGENT  "
                    } else if ap.o.pilot {
                        "PILOT  "
                    } else {
                        "YOU    "
                    },
                    clip(a, 90)
                ));
            }
            if flight.chase {
                l.push("VIEW   chase: not the seat's view (V: the seat)".into());
            }
        }
    }
    l.push(format!(
        "CLOCK  {:.1} s / {:.0}   score {:.0}   {}",
        s.t(),
        if ap.rp.is_some() { s.cfg.event.limit_s } else { s.cfg.event.limit_s },
        s.running_score(),
        s.outcome.as_ref().map_or("running".to_string(), |o| format!("{o:?}"))
    ));
    l.push(format!("FEED   {watch}"));
    if let Some((r, at)) = &ap.refused
        && at.elapsed().as_secs_f64() < 2.0
    {
        l.push(r.clone());
    }
    if s.done() {
        for (n, what, p) in &s.score.parts {
            l.push(format!("  {n:<13} {what:<24} {:+6.0}", p + 0.0));
        }
        l.push(format!("  {:<13} {:<24} {:+6.0}", "SCORE", "", s.score.total()));
        if let Some(w) = &ap.written {
            l.push(format!("RECORD {w}"));
        }
        if ap.rp.is_none() {
            l.push("Backspace: another attempt".into());
        }
    }
    text.0 = l.join("\n");
}

/// The ground as the effects ask for it (huey.rs's own is private to it).
struct FxGround<'a>(std::cell::RefCell<&'a mut ngc_war::SimZone>);

impl ngc_fx::Host for FxGround<'_> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        self.0.borrow_mut().exact(x, z).max(0.0)
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.0.borrow_mut().exact(x, z) <= 0.0
    }
    fn normal_at(&self, _x: f64, _z: f64) -> ngc_core::three::Vector3 {
        ngc_core::three::Vector3::new(0.0, 1.0, 0.0)
    }
}

/// An action that sets, presses or turns something (not a bare read receipt).
fn shows(a: &Action) -> bool {
    a.cyclic.is_some() || a.collective.is_some() || a.pedal.is_some() || !a.press.is_empty() || a.head_yaw.is_some()
}

/// A long line in pieces of at most `n` characters, at spaces where it can.
fn wrap(s: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in s.split(' ') {
        if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > n {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn clip(s: &str, n: usize) -> String {
    if s.len() <= n { s.to_string() } else { format!("{}...", &s[..n]) }
}
