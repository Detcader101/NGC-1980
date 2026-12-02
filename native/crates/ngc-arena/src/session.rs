//! A session for one seat: the UH-1H as the game flies it (`ngc_air::hueygame::HueyGame`: the input layer with its
//! stability assist, the engine and its systems, the flight model, the fuel, the damage model) on the war's ground,
//! stepped on a fixed tick from the seat's current controls, with the task as data ([`EventDef`]) and its score as a
//! table of named parts ([`ScoreBook`]).
//!
//! **The tick is 1/360 s** ([`TICK_HZ`]; the user, 2026-11-23: "yaml for the agents on 360 times a second if
//! possible", so one frame can be one tick). The flight model integrates in substeps of at most 1/240 s whatever
//! frame it is handed (`HueySim::step`: `n = ceil(dt * 240)`): at 1/360 it takes one substep of 1/360, finer than any
//! it takes in the program (1/240 at 60 Hz and above 240 Hz frames, smaller at higher display rates: a 360 Hz
//! display already flies it so). What runs once per frame in the game (the input layer's assist and its integrators,
//! the systems, the throttle's roll-on, the fuel, servicing) is written per `dt` and runs at 360 Hz as at a 360 Hz
//! display. `tests/session.rs` flies the same inputs at 1/360, at 1/60 and at the program's own variable frame and
//! compares the flights (`fixed_tick_keeps_the_flight`); [`SessionConfig::tick_hz`] keeps the tick a choice for
//! that comparison.
//!
//! Determinism: everything in a session is a function of the seed, the event and the actions at their ticks. The
//! ground is built once (`SimZone` with the program's default terrain profile) and frozen (`Net::freeze`) so that no
//! query can grow it; the perception filter asks the same ground and so cannot change what the flight model sees.

use crate::action::{Action, Press};
use crate::world::{ArenaWorld, WorldState};
use ngc_air::craft::Avatar;
use ngc_air::heli::HotasState;
use ngc_air::helisys::heli_k;
use ngc_air::huey::{Air, EventKind, Tune};
use ngc_air::hueygame::{HueyGame, HueyInput, Pad, Sfx, Spot};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_ground::root::damage::HeliDamage;
use ngc_ground::wheeled::vehiclefm::seeded_rnd;
use ngc_war::SimZone;
use ngc_world::TerrainProfile;
use std::cell::RefCell;

/// The session's tick rate (Hz): see the module's header for why.
pub const TICK_HZ: u32 = 360;
pub const DT: f64 = 1.0 / TICK_HZ as f64;
/// The program's start heading on the home pad (`hueyworld.rs` `SPAWN_YAW`).
pub const SPAWN_YAW: f64 = 0.6;
/// main.js `G.res` at the start.
pub const RES_START: f64 = 250.0;

/// Where the destination comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum DestRule {
    /// The pads of the other islands whose centre is `min_m..=max_m` from the start pad's, nearest first (ties by
    /// island order); the seed picks one: `seed % count`.
    ByDistance { min_m: f64, max_m: f64 },
    /// One island's pad by its index in `ngc_world::ISLANDS`.
    Island(usize),
}

/// What counts as a landing on the destination.
#[derive(Clone, Debug, PartialEq)]
pub struct LandLimits {
    /// the skids' centre within this of the pad's centre (m): the game's painted pad, `PAD_R` 8.5
    pub radius_m: f64,
    /// sink rate at touchdown (m/s): 1.5 (300 fpm), a firm normal landing; the game calls 4.5 hard
    pub sink_mps: f64,
    /// ground speed at touchdown (m/s): 3 (6 kt), a vertical landing from the hover; the game calls 9 hard
    pub gs_mps: f64,
    /// pitch or bank at touchdown (deg from level): 10; the game calls 24 hard
    pub tilt_deg: f64,
    /// on the skids, on the pad, without lifting again, for this long (s)
    pub settle_s: f64,
}

/// The engine's and the rotor's limits for the run (TM 55-1520-210-10 chapter 5's markings, as the game uses them).
#[derive(Clone, Debug, PartialEq)]
pub struct FlightLimits {
    /// torque (psi): the transmission's 50 (the game's own flag is at 52)
    pub torque_psi: f64,
    /// rotor speed in flight, % of 324 rpm: power on 294..324 rpm; above, the power-off 339 rpm
    pub nr_min_pct: f64,
    pub nr_max_pct: f64,
    /// exhaust gas temperature (C): the 30-minute limit 625 (the game's overtemp event is at 760)
    pub egt_c: f64,
}

/// The score's points.
#[derive(Clone, Debug, PartialEq)]
pub struct Points {
    pub delivered: f64,
    pub per_second: f64,
    /// at the pad's centre; none at its edge
    pub precision: f64,
    /// at zero sink; none at the limit
    pub touchdown: f64,
    /// each time a limit of [`FlightLimits`] is passed
    pub limit_break: f64,
    /// each of the game's own hard landings
    pub hard_landing: f64,
    pub lost: f64,
}

/// The task, as data.
#[derive(Clone, Debug, PartialEq)]
pub struct EventDef {
    pub name: &'static str,
    /// the island whose pad she starts on (0: HOME ISLAND)
    pub start_island: usize,
    pub dest: DestRule,
    pub limit_s: f64,
    pub land: LandLimits,
    pub limits: FlightLimits,
    pub points: Points,
}

impl EventDef {
    /// E0: lift off from HOME ISLAND's pad, fly to another island's pad 1.0 to 2.2 km away, land on it.
    pub fn e0() -> EventDef {
        EventDef {
            name: "e0-pad-to-pad",
            start_island: 0,
            dest: DestRule::ByDistance { min_m: 1000.0, max_m: 2200.0 },
            limit_s: 600.0,
            land: LandLimits { radius_m: 8.5, sink_mps: 1.5, gs_mps: 3.0, tilt_deg: 10.0, settle_s: 2.0 },
            limits: FlightLimits { torque_psi: 50.0, nr_min_pct: 90.7, nr_max_pct: 104.6, egt_c: 625.0 },
            points: Points {
                delivered: 1000.0,
                per_second: -1.0,
                precision: 200.0,
                touchdown: 100.0,
                limit_break: -100.0,
                hard_landing: -300.0,
                lost: -500.0,
            },
        }
    }
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// settled on the destination pad after a touchdown within the limits
    Delivered,
    /// settled on the destination pad, but the touchdown broke a landing limit (which one)
    OutsideLimits(String),
    /// the Huey was lost (the game's words: CRASHED, DITCHED IN THE WATER, ROTOR STRIKE...)
    Lost(String),
    TimeUp,
}

impl Outcome {
    pub fn word(&self) -> &str {
        match self {
            Outcome::Delivered => "delivered",
            Outcome::OutsideLimits(_) => "outside-limits",
            Outcome::Lost(_) => "lost",
            Outcome::TimeUp => "time-up",
        }
    }
}

/// One limit watched through the run: how many times it was passed and for how long.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Watch {
    pub over: bool,
    pub count: u32,
    pub secs: f64,
}

impl Watch {
    fn tick(&mut self, over: bool, dt: f64) {
        if over && !self.over {
            self.count += 1;
        }
        if over {
            self.secs += dt;
        }
        self.over = over;
    }
}

/// A touchdown on the destination pad, as judged.
#[derive(Clone, Debug, PartialEq)]
pub struct Touchdown {
    pub t: f64,
    pub sink_mps: f64,
    pub gs_mps: f64,
    pub tilt_deg: f64,
    pub dist_m: f64,
    /// the first limit it broke, if any
    pub broke: Option<String>,
}

/// The score as a table of named parts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScoreBook {
    pub torque: Watch,
    pub nr_low: Watch,
    pub nr_high: Watch,
    pub egt: Watch,
    pub hard_landings: u32,
    pub touchdowns: Vec<Touchdown>,
    /// (name, what, points), in a fixed order; filled at the end
    pub parts: Vec<(&'static str, String, f64)>,
}

impl ScoreBook {
    pub fn limit_breaks(&self) -> u32 {
        self.torque.count + self.nr_low.count + self.nr_high.count + self.egt.count + self.hard_landings
    }
    pub fn total(&self) -> f64 {
        self.parts.iter().map(|p| p.2).sum()
    }
}

/// The destination as the session holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Dest {
    pub island: usize,
    pub name: &'static str,
    pub x: f64,
    pub z: f64,
    /// the pad's height (m)
    pub h: f64,
    pub r: f64,
}

/// The seat's controls as it holds them: axes keep their value until set again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    /// x + right, y + aft (-1..1)
    pub cyclic: [f64; 2],
    /// 0..1
    pub collective: f64,
    /// + right (-1..1)
    pub pedal: f64,
}

impl Default for Controls {
    fn default() -> Self {
        Controls { cyclic: [0.0; 2], collective: 0.0, pedal: 0.0 }
    }
}

/// The occupant's head: yaw (+ right) and pitch (+ up) in degrees in the airframe, the target and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    pub yaw: f64,
    pub pitch: f64,
    pub target: [f64; 2],
}

/// A message on the HUD's message line (main.js `say`), and until when it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub text: String,
    pub t: f64,
    pub until: f64,
}

/// The session's configuration.
#[derive(Clone, Debug)]
pub struct SessionConfig {
    pub seed: u32,
    pub event: EventDef,
    pub rules: crate::perception::PerceptionRules,
    pub terrain: TerrainProfile,
    /// the validated native flight model (the program's default); false: as the JS computes it (`NGC_FM=js`)
    pub native_fm: bool,
    /// ticks a second: [`TICK_HZ`]; another rate only to compare the flight at another step
    pub tick_hz: u32,
}

impl SessionConfig {
    pub fn e0(seed: u32) -> SessionConfig {
        SessionConfig {
            seed,
            event: EventDef::e0(),
            rules: crate::perception::PerceptionRules::v0(),
            terrain: TerrainProfile::Native,
            native_fm: true,
            tick_hz: TICK_HZ,
        }
    }
}

/// One seat of the simulation.
pub struct Session {
    pub cfg: SessionConfig,
    pub zone: SimZone,
    pub game: HueyGame,
    pub avatar: Avatar,
    pub st: WorldState,
    pub tick: u64,
    pub ctl: Controls,
    pub head: Head,
    pub dest: Dest,
    /// where she started (the start pad's centre)
    pub start: [f64; 2],
    pub score: ScoreBook,
    pub outcome: Option<Outcome>,
    /// the message line
    pub said: Option<Said>,
    /// the cues of the last two seconds (audio.js names), by tick (the feed gives each client those since its last frame)
    pub cues: Vec<(u64, &'static str)>,
    /// the flight model's events (name, t) since the feed last took them
    pub events: Vec<(&'static str, f64)>,
    presses: Vec<Press>,
    settle_t: f64,
    fm_t: f64,
    /// the actions applied, with the tick they were applied at (the record)
    pub applied: Vec<(u64, String)>,
    dt_var: Option<f64>,
    var_clock: Option<f64>,
    /// (arenaview1) what the ticks gave a renderer since it last took it ([`Session::take_drawn`]); filled only when
    /// `drawn.on` (a renderer drawing the session sets it). Nothing in it feeds back into the simulation.
    pub drawn: Drawn,
}

/// (arenaview1) What a session's ticks ask of a renderer: the game's sounds, the Huey's own voice, the cockpit's switch
/// presses, the wreck. The session itself keeps only the cues' names (for the feed); a program drawing the session
/// takes these once a frame.
#[derive(Debug, Default)]
pub struct Drawn {
    pub on: bool,
    pub sounds: Vec<ngc_air::hueygame::Sfx>,
    pub huey: Option<ngc_air::hueygame::HueySound>,
    pub presses: Vec<String>,
    pub explode: Option<Vector3>,
}

impl Session {
    pub fn new(cfg: SessionConfig) -> Session {
        let mut net = ngc_world::net::Net::with_profile(cfg.terrain);
        // the zone's lived-in world is laid out on the first ground query; build it, then freeze the outer cells
        net.ensure(0.0, 0.0);
        let mut zone = SimZone::with_net(net);
        zone.net.freeze(true);
        let rnd = seeded_rnd(cfg.seed);
        let pads: Vec<Pad> = zone
            .pads
            .iter()
            .map(|p| {
                let isl = &ngc_world::sites::ISLANDS[p.isl];
                Pad { x: p.x, z: p.z, r: p.r, owner: isl.owner as i32, name: isl.name.to_string() }
            })
            .collect();
        let home = zone.pads[cfg.event.start_island];
        let spot = Spot { x: home.x, y: m::max(zone.exact(home.x, home.z), 0.0), z: home.z, yaw: SPAWN_YAW };
        let dest = pick_dest(&mut zone, &cfg.event, cfg.seed);
        let mut game = HueyGame::new(HeliDamage::new(rnd.clone()), true);
        let st = WorldState { rnd, res: RES_START, now_ms: 0.0, pads, spot, out: Default::default() };
        let eye_pitch = cfg.rules.eye_pitch_deg;
        let mut s = Session {
            zone,
            game: {
                game.g.fuel = 100.0;
                game
            },
            avatar: Avatar::default(),
            st,
            tick: 0,
            ctl: Controls::default(),
            head: Head { yaw: 0.0, pitch: eye_pitch, target: [0.0, eye_pitch] },
            dest,
            start: [home.x, home.z],
            score: ScoreBook::default(),
            outcome: None,
            said: None,
            cues: Vec::new(),
            events: Vec::new(),
            presses: Vec::new(),
            settle_t: 0.0,
            fm_t: 0.0,
            applied: Vec::new(),
            dt_var: None,
            var_clock: None,
            drawn: Drawn::default(),
            cfg,
        };
        {
            let (game, z, mut w) = s.split(HueyInput::default());
            game.reset_zarch(&mut w, true, None, z);
        }
        s.st.out = Default::default();
        s
    }

    fn split(&mut self, input: HueyInput) -> (&mut HueyGame, &mut Avatar, ArenaWorld<'_>) {
        let w = ArenaWorld { zone: RefCell::new(&mut self.zone), input, st: &mut self.st };
        (&mut self.game, &mut self.avatar, w)
    }

    /// The tick (s).
    pub fn dt(&self) -> f64 {
        self.dt_var.unwrap_or(1.0 / self.cfg.tick_hz as f64)
    }

    /// The match clock (s).
    pub fn t(&self) -> f64 {
        self.var_clock.unwrap_or(self.tick as f64 * self.dt())
    }

    pub fn done(&self) -> bool {
        self.outcome.is_some()
    }

    /// Take an action: the axes and the head hold what it sets; its presses go in before the next tick. Recorded with
    /// the tick it takes effect at.
    pub fn apply(&mut self, a: &Action) {
        if let Some(c) = a.cyclic {
            self.ctl.cyclic = c;
        }
        if let Some(c) = a.collective {
            self.ctl.collective = c;
        }
        if let Some(p) = a.pedal {
            self.ctl.pedal = p;
        }
        let r = &self.cfg.rules;
        if let Some(y) = a.head_yaw {
            self.head.target[0] = y.clamp(-r.head_yaw_lim_deg, r.head_yaw_lim_deg);
        }
        if let Some(p) = a.head_pitch {
            self.head.target[1] = p.clamp(r.head_pitch_min_deg, r.head_pitch_max_deg);
        }
        self.presses.extend(a.press.iter().copied());
        self.applied.push((self.tick, a.to_yaml_line()));
    }

    /// A press between ticks (main.js's keydown handler, the program's `HueyHost::key`).
    fn press(&mut self, p: Press) {
        let (game, _, mut w) = self.split(HueyInput::default());
        use ngc_air::hueygame::HueyWorld;
        match p {
            Press::Sas => game.do_switch(&mut w, "sas"),
            // the program's own pair beside the toggle: set, and a press that changes nothing still makes the choice
            // the pilot's (heli.js `sasByUser`: the stick no longer turns the assist off)
            Press::SasOn | Press::SasOff => {
                if game.hi.sas != (p == Press::SasOn) {
                    game.do_switch(&mut w, "sas");
                } else {
                    game.hi.sas_by_user = true;
                    w.say(if game.hi.sas { ngc_air::heli::SAY_SAS_ON } else { ngc_air::heli::SAY_SAS_OFF }, 1.8);
                }
            }
            Press::Trim => game.do_switch(&mut w, "trim"),
            Press::Engine => game.do_switch(&mut w, "engine"),
            Press::Hyd => game.do_switch(&mut w, "hyd"),
            Press::FireExt => game.do_switch(&mut w, "fire"),
            Press::Light => game.do_switch(&mut w, "light"),
        }
    }

    /// One step of `dt` seconds instead of the tick: only to compare the flight with the program's variable frame
    /// (`tests/session.rs`); the clock then reads the sum of the steps.
    pub fn step_var(&mut self, dt: f64) {
        self.dt_var = Some(dt);
        self.step();
        self.dt_var = None;
        self.var_clock = Some(self.var_clock.unwrap_or(0.0) + dt);
    }

    /// One tick.
    pub fn step(&mut self) {
        if self.done() {
            return;
        }
        for p in std::mem::take(&mut self.presses) {
            self.press(p);
        }
        self.st.now_ms = (self.tick + 1) as f64 * self.dt() * 1000.0;
        let before = self.game.g.fuel;
        if self.cfg.native_fm {
            // the program's HueyHost::frame: real air at her height (the validated native tune)
            let alt = self.game.h.pos.y.max(0.0);
            self.game.h.tune = Tune::native(Air::standard(alt, 0.0));
        }
        let c = self.ctl;
        let dt = self.dt();
        let input = HueyInput {
            hotas: Some(HotasState {
                throttle: Some(c.collective),
                stick: Some((Some(c.cyclic[0]), Some(c.cyclic[1]))),
                rudder: Some(c.pedal),
                has_pedals: true,
                source: Some("FEED".into()),
                ..HotasState::default()
            }),
            hw: true,
            ..HueyInput::default()
        };
        {
            let (game, z, mut w) = self.split(input);
            game.update_heli(&mut w, dt, true, z);
        }
        // the program's fuel: the engine's real flow (the JS's accelerated burn taken back), as `--arcade-fuel` off
        let burned = before - self.game.g.fuel;
        if burned > 0.0 {
            self.game.g.fuel = before - burned / heli_k::FUEL_ACCEL;
        }
        self.tick += 1;
        let t = self.t();
        // what the game said and sounded
        let out = std::mem::take(&mut self.st.out);
        let said = out.said.last().cloned().or_else(|| out.feed.last().map(|(s, _)| (s.clone(), 3.0)));
        if let Some((text, secs)) = said {
            self.said = Some(Said { text, t, until: t + secs });
        }
        let keep = (2.0 / self.dt()) as u64;
        let now = self.tick;
        self.cues.retain(|c| c.0 + keep >= now);
        self.events.retain(|e| e.1 + 2.0 >= t);
        for s in &out.sounds {
            self.cues.push((self.tick, cue_name(s)));
        }
        if self.drawn.on {
            let d = &mut self.drawn;
            d.sounds.extend(out.sounds.iter().cloned());
            d.huey = out.huey.or(d.huey);
            d.presses.extend(out.presses.iter().cloned());
            d.explode = out.explode.or(d.explode);
        }
        // the flight model's events of this tick
        if self.game.h.t != self.fm_t {
            self.fm_t = self.game.h.t;
            for e in self.game.h.events.clone() {
                self.events.push((e.e.as_str(), t));
                if matches!(e.e, EventKind::Land | EventKind::Hardland) {
                    self.touchdown(t, e.vy.unwrap_or(0.0), e.hs.unwrap_or(0.0));
                }
                if e.e == EventKind::Hardland {
                    self.score.hard_landings += 1;
                }
            }
        }
        // the head turns toward where it was told at the rules' rate
        let k = self.cfg.rules.head_rate_dps * self.dt();
        self.head.yaw += (self.head.target[0] - self.head.yaw).clamp(-k, k);
        self.head.pitch += (self.head.target[1] - self.head.pitch).clamp(-k, k);
        self.watch_limits();
        self.judge(t, out.auto_next);
    }

    fn touchdown(&mut self, t: f64, vy: f64, hs: f64) {
        let h = &self.game.h;
        let d = m::hypot2(h.pos.x - self.dest.x, h.pos.z - self.dest.z);
        if d > self.cfg.event.land.radius_m {
            return;
        }
        let (pitch, roll, _) = h.attitude();
        let tilt = m::max(pitch.abs(), roll.abs()).to_degrees();
        let l = &self.cfg.event.land;
        let broke = if -vy > l.sink_mps {
            Some(format!("sink {:.1} m/s", -vy))
        } else if hs > l.gs_mps {
            Some(format!("ground speed {:.1} m/s", hs))
        } else if tilt > l.tilt_deg {
            Some(format!("attitude {:.0} deg", tilt))
        } else {
            None
        };
        self.score.touchdowns.push(Touchdown { t, sink_mps: -vy, gs_mps: hs, tilt_deg: tilt, dist_m: d, broke });
        self.settle_t = 0.0;
    }

    fn watch_limits(&mut self) {
        let h = &self.game.h;
        let l = &self.cfg.event.limits;
        let dt = self.dt();
        let nr = h.rpm() * 100.0;
        let air = !h.landed;
        self.score.torque.tick(h.torque > l.torque_psi, dt);
        self.score.nr_low.tick(air && nr < l.nr_min_pct, dt);
        self.score.nr_high.tick(nr > l.nr_max_pct, dt);
        self.score.egt.tick(h.egt > l.egt_c, dt);
    }

    fn judge(&mut self, t: f64, auto_next: bool) {
        let h = &self.game.h;
        if !self.game.z.alive || auto_next {
            let why = self.game.z.last_death.as_ref().map_or("LOST".to_string(), |d| d.0.clone());
            return self.end(Outcome::Lost(why));
        }
        let d = m::hypot2(h.pos.x - self.dest.x, h.pos.z - self.dest.z);
        if h.landed && d <= self.cfg.event.land.radius_m && !self.score.touchdowns.is_empty() {
            self.settle_t += self.dt();
            if self.settle_t >= self.cfg.event.land.settle_s - 1e-9 {
                let last = self.score.touchdowns.last().unwrap();
                return self.end(match &last.broke {
                    None => Outcome::Delivered,
                    Some(b) => Outcome::OutsideLimits(b.clone()),
                });
            }
        } else {
            self.settle_t = 0.0;
        }
        if t >= self.cfg.event.limit_s - 1e-9 {
            self.end(Outcome::TimeUp);
        }
    }

    fn end(&mut self, o: Outcome) {
        let p = self.cfg.event.points.clone();
        let t = self.t();
        let sb = &mut self.score;
        let mut parts: Vec<(&'static str, String, f64)> = Vec::new();
        let delivered = o == Outcome::Delivered;
        parts.push(("delivered", o.word().to_string(), if delivered { p.delivered } else { 0.0 }));
        parts.push(("time", format!("{t:.1} s"), t * p.per_second));
        let (prec, td) = match (delivered, sb.touchdowns.last()) {
            (true, Some(l)) => (
                p.precision * (1.0 - l.dist_m / self.cfg.event.land.radius_m).max(0.0),
                p.touchdown * (1.0 - l.sink_mps / self.cfg.event.land.sink_mps).max(0.0),
            ),
            _ => (0.0, 0.0),
        };
        let last = sb.touchdowns.last();
        parts.push(("precision", last.map_or("-".into(), |l| format!("{:.1} m", l.dist_m)), prec));
        parts.push(("touchdown", last.map_or("-".into(), |l| format!("{:.2} m/s", l.sink_mps)), td));
        for (name, w) in
            [("overtorque", &sb.torque), ("rotor-low", &sb.nr_low), ("rotor-high", &sb.nr_high), ("egt", &sb.egt)]
        {
            parts.push((name, format!("{} x, {:.1} s", w.count, w.secs), w.count as f64 * p.limit_break));
        }
        parts.push(("hard-landing", format!("{} x", sb.hard_landings), sb.hard_landings as f64 * p.hard_landing));
        let lost = matches!(o, Outcome::Lost(_));
        parts.push((
            "lost",
            if let Outcome::Lost(w) = &o { w.clone() } else { "-".into() },
            if lost { p.lost } else { 0.0 },
        ));
        sb.parts = parts;
        self.outcome = Some(o);
    }

    /// The running score (before the end, the time and limits so far).
    pub fn running_score(&self) -> f64 {
        if self.done() {
            return self.score.total();
        }
        let p = &self.cfg.event.points;
        self.t() * p.per_second
            + self.score.limit_breaks() as f64 * p.limit_break
            + self.score.hard_landings as f64 * (p.hard_landing - p.limit_break)
    }

    /// A digest of the session's state (FNV-1a over the bits of what moves): two runs agree on it only if they agree
    /// on every one of these to the bit.
    pub fn digest(&self) -> u64 {
        let mut d = Fnv::new();
        let h = &self.game.h;
        d.u(self.tick);
        for v in [h.pos, h.vel, h.w] {
            d.v3(v);
        }
        for x in [h.q.x, h.q.y, h.q.z, h.q.w, h.omega, h.n1, h.n2, h.egt, h.torque, h.fuel_kg, h.li, h.tx, h.ty] {
            d.f(x);
        }
        for x in [h.bx, h.by, h.c.coll, h.c.lon, h.c.lat, h.c.ped, h.coll, h.t] {
            d.f(x);
        }
        let g = &self.game;
        for x in [g.g.fuel, g.hi.coll_kb, g.hi.kb[0], g.hi.kb[1], g.hi.kb[2], g.hi.i.lon, g.hi.i.lat, g.hi.i.ped] {
            d.f(x);
        }
        for x in [g.hi.i.th, g.hi.i.ph, g.sy.grip, self.head.yaw, self.head.pitch, self.running_score()] {
            d.f(x);
        }
        d.u(g.hi.sas as u64 | (h.landed as u64) << 1 | (g.z.alive as u64) << 2);
        d.u(self.outcome.as_ref().map_or(0, |o| o.word().len() as u64 + 1));
        d.0
    }

    /// The run's result as the ladder's result record (`ngc-ladder`, findings native-ladder.md "Goal 7"): one JSON
    /// object, keys sorted (`serde_json`'s map), written by hand here because this crate does not depend on
    /// `ngc-ladder`. E0 is a trial: one seat, side `solo`, the score's named parts are the `ScoreBook`'s. Left out
    /// because the session has no value for them: `period` (the runner's), `tournament`, `cost` (a model's), and
    /// `build` when the caller has none.
    pub fn result_json(&self, r: &ResultInfo) -> serde_json::Value {
        use serde_json::{Map, Value, json};
        let mut parts = Map::new();
        for (name, _, pts) in &self.score.parts {
            parts.insert(name.to_string(), json!(pts + 0.0)); // (no -0.0 in the record)
        }
        let mut seat = Map::new();
        seat.insert("entrant".into(), json!(r.entrant));
        seat.insert("side".into(), json!("solo"));
        seat.insert("score".into(), json!(self.score.total()));
        seat.insert("parts".into(), Value::Object(parts));
        if let Some((med, p95, apm)) = r.delay {
            seat.insert("delay".into(), json!({ "median_ms": med, "p95_ms": p95, "actions_per_min": apm }));
        }
        let reason = match &self.outcome {
            Some(Outcome::Delivered) => "landed on the pad".to_string(),
            Some(Outcome::OutsideLimits(w)) => format!("landed on the pad outside the limits ({w})"),
            Some(Outcome::Lost(w)) => format!("lost: {w}"),
            Some(Outcome::TimeUp) => "time up".to_string(),
            None => "not finished".to_string(),
        };
        let mut o = Map::new();
        o.insert("record".into(), json!("result"));
        o.insert("format".into(), json!(1));
        o.insert(
            "id".into(),
            json!(format!("{}-{}-s{}-a{}", self.cfg.event.name, r.entrant, self.cfg.seed, r.attempt)),
        );
        o.insert("event".into(), json!(self.cfg.event.name));
        o.insert("rules".into(), json!(format!("{}/{}", self.cfg.event.name, self.cfg.rules.version)));
        o.insert("seed".into(), json!(self.cfg.seed));
        if let Some(b) = &r.build {
            o.insert("build".into(), json!(b));
        }
        o.insert("attempt".into(), json!(r.attempt));
        o.insert("status".into(), json!(if self.outcome.is_some() { "complete" } else { "void" }));
        o.insert("entrants".into(), Value::Array(vec![Value::Object(seat)]));
        o.insert("outcome".into(), json!({ "reason": reason }));
        o.insert("length_s".into(), json!(self.t()));
        o.insert("digest".into(), json!(format!("{:016x}", self.digest())));
        if let Some(p) = &r.replay {
            o.insert("replay".into(), json!(p));
        }
        Value::Object(o)
    }

    /// (arenaview1) What the ticks since the last call asked of a renderer (see [`Drawn`]).
    pub fn take_drawn(&mut self) -> Drawn {
        let d = std::mem::take(&mut self.drawn);
        self.drawn.on = d.on;
        d
    }

    /// The record of this run so far: everything a re-run needs.
    pub fn record(&self) -> Record {
        Record {
            seed: self.cfg.seed,
            event: self.cfg.event.name.to_string(),
            rules: self.cfg.rules.version.to_string(),
            terrain: self.cfg.terrain.name().to_string(),
            native_fm: self.cfg.native_fm,
            tick_hz: self.cfg.tick_hz,
            ticks: self.tick,
            digest: self.digest(),
            actions: self.applied.clone(),
        }
    }
}

/// audio.js's name for a cue.
pub fn cue_name(s: &Sfx) -> &'static str {
    match s {
        Sfx::Ui => "click",
        Sfx::Refuel => "refuel",
        Sfx::Hit => "hit",
        Sfx::Boom(_) => "boom",
        Sfx::Shot => "shot",
        Sfx::Dock => "dock",
        Sfx::Engine(_) => "engine",
        Sfx::Blip(..) => "blip",
        Sfx::Huey(_) => "huey",
    }
}

/// The destination by the event's rule.
pub fn pick_dest(zone: &mut SimZone, ev: &EventDef, seed: u32) -> Dest {
    let s = zone.pads[ev.start_island];
    let isl = &ngc_world::sites::ISLANDS;
    let i = match ev.dest {
        DestRule::Island(i) => i,
        DestRule::ByDistance { min_m, max_m } => {
            let mut c: Vec<(f64, usize)> = zone
                .pads
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != ev.start_island)
                .map(|(i, p)| (m::hypot2(p.x - s.x, p.z - s.z), i))
                .filter(|(d, _)| *d >= min_m && *d <= max_m)
                .collect();
            c.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            assert!(!c.is_empty(), "no pad {min_m}..{max_m} m from the start");
            c[seed as usize % c.len()].1
        }
    };
    let p = zone.pads[i];
    Dest { island: i, name: isl[i].name, x: p.x, z: p.z, h: m::max(zone.exact(p.x, p.z), 0.0), r: p.r }
}

/// The record of a run: the seed, the rules, and every action with the tick it took effect at.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub seed: u32,
    pub event: String,
    pub rules: String,
    pub terrain: String,
    pub native_fm: bool,
    pub tick_hz: u32,
    pub ticks: u64,
    pub digest: u64,
    pub actions: Vec<(u64, String)>,
}

impl Record {
    /// As text: a header line, then one `tick<TAB>action` line per action.
    pub fn to_text(&self) -> String {
        let mut s = format!(
            "ngc-arena record v0 seed {} event {} rules {} terrain {} fm {} hz {} ticks {} digest {:016x}\n",
            self.seed,
            self.event,
            self.rules,
            self.terrain,
            if self.native_fm { "native" } else { "js" },
            self.tick_hz,
            self.ticks,
            self.digest
        );
        for (t, a) in &self.actions {
            s.push_str(&format!("{t}\t{a}\n"));
        }
        s
    }

    pub fn from_text(s: &str) -> Result<Record, String> {
        let mut lines = s.lines();
        let head: Vec<&str> = lines.next().ok_or("empty record")?.split(' ').collect();
        let val = |k: &str| head.iter().position(|w| *w == k).and_then(|i| head.get(i + 1)).copied();
        let num = |k: &str| val(k).and_then(|v| v.parse::<u64>().ok()).ok_or(format!("no {k}"));
        let mut r = Record {
            seed: num("seed")? as u32,
            event: val("event").ok_or("no event")?.to_string(),
            rules: val("rules").ok_or("no rules")?.to_string(),
            terrain: val("terrain").ok_or("no terrain")?.to_string(),
            native_fm: val("fm") != Some("js"),
            tick_hz: num("hz")? as u32,
            ticks: num("ticks")?,
            digest: u64::from_str_radix(val("digest").ok_or("no digest")?, 16).map_err(|e| e.to_string())?,
            actions: Vec::new(),
        };
        for l in lines {
            let (t, a) = l.split_once('\t').ok_or(format!("bad line `{l}`"))?;
            r.actions.push((t.parse().map_err(|_| format!("bad tick `{t}`"))?, a.to_string()));
        }
        Ok(r)
    }

    /// Re-run it: a fresh session from the same seed, each action applied at its tick, stepped to the recorded end.
    /// Answers the session (its digest is the re-run's).
    pub fn replay(&self) -> Result<Session, String> {
        let mut s = self.session()?;
        let mut i = 0;
        while s.tick < self.ticks && !s.done() {
            while i < self.actions.len() && self.actions[i].0 == s.tick {
                let a = Action::parse(&self.actions[i].1).map_err(|e| format!("action {i}: {e}"))?;
                s.apply(&a);
                i += 1;
            }
            s.step();
        }
        Ok(s)
    }

    /// (arenaview1) The configuration a re-run starts from (the event, the rules, the ground, the flight model and
    /// the tick of this record), or why this build cannot re-run it.
    pub fn config(&self) -> Result<SessionConfig, String> {
        let mut cfg = SessionConfig::e0(self.seed);
        if self.event != cfg.event.name {
            return Err(format!("event {} is not known", self.event));
        }
        if self.rules != cfg.rules.version {
            return Err(format!("rules {} are not this build's {}", self.rules, cfg.rules.version));
        }
        cfg.terrain = TerrainProfile::parse(&self.terrain).ok_or("terrain")?;
        cfg.native_fm = self.native_fm;
        cfg.tick_hz = self.tick_hz;
        Ok(cfg)
    }

    /// (arenaview1) A fresh session at tick 0 for a re-run that the caller steps itself (a replay drawn in real
    /// time): apply `actions` at their ticks as [`Record::replay`] does.
    pub fn session(&self) -> Result<Session, String> {
        Ok(Session::new(self.config()?))
    }
}

/// FNV-1a, 64 bits.
pub struct Fnv(pub u64);

impl Fnv {
    pub fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    pub fn u(&mut self, x: u64) {
        for b in x.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
    pub fn f(&mut self, x: f64) {
        self.u(x.to_bits());
    }
    pub fn v3(&mut self, v: Vector3) {
        self.f(v.x);
        self.f(v.y);
        self.f(v.z);
    }
}

impl Default for Fnv {
    fn default() -> Self {
        Fnv::new()
    }
}

/// What a result record needs beyond the session: who flew it, which attempt, the build, the replay's path, and the
/// seat's measured delay (median ms, 95th percentile ms, actions a minute).
#[derive(Clone, Debug, Default)]
pub struct ResultInfo {
    pub entrant: String,
    pub attempt: u32,
    pub build: Option<String>,
    pub replay: Option<String>,
    pub delay: Option<(f64, f64, f64)>,
}
