//! The AI pilot of the airframe sims: port of `game/js/units/air/pilot.js` (`createPilot`, `PILOTS`,
//! `recoveryCourse`). It flies the airframe only through the stick, pedals and throttles via the flight director
//! ([`crate::fd`]): a state machine (cat, climb, CAP, fight, RTB, final, wave-off, bolter, trapped, patrol, strike) with
//! terrain look-ahead on everything airborne.
//!
//! The JS pilot keeps its airframe (`PL.A`); here the pilot owns it ([`Pilot::a`]). The world (`env`) is the
//! [`PilotEnv`] trait, with a method exactly where the JS calls a function of `env`: the ground under the jet
//! ([`PilotEnv::with_air`], the airframe's own `Env`), the terrain, the foes and missiles (as [`Contact`] snapshots,
//! identified by the host's ids where the JS compares objects), the weapons (`fire`, `inFlight`), the carrier, the
//! anchor, `wantDeck`, `deckClear`.
//!
//! State the JS keeps between calls is kept the same way: the terrain look-ahead cache (`PL._nc`, ~0.1 s per 3 deg of
//! heading: it changes results), the orbit's floor (`PL.orbF`, looked at again every 2 s), and every field the JS adds
//! to `PL` on first use (`Option` where the JS tests it for being undefined or reads it with `||` / `??`). The
//! module's scratch vectors are written before they are read in every call, so they are locals.

use crate::airframe::{Airframe, Carrier, Cfg, DECKOPS, Env, Event, Kind, Stores, aero_coeffs, land_frame};
use crate::fd::{Fd, FdOpts, SteerOpts, wrap};
use crate::jsfmt::{to_fixed, to_fixed_num};
use crate::{max, min, truthy};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::collections::HashMap;
use std::f64::consts::PI;

/// pilot.js `clamp`: `Math.min(b, Math.max(a, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
const D2R: f64 = PI / 180.0;
/// `x || d` for a number that may be undefined.
#[inline]
fn or(x: Option<f64>, d: f64) -> f64 {
    match x {
        Some(v) if truthy(v) => v,
        _ => d,
    }
}

/// A ship as `recoveryCourse` reads it: position, heading, deck height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeckPos {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub deck: f64,
}

/// `recoveryCourse(c, terrain, navigable)`: a blocked final needs the ship to change course. The closest clear
/// heading, or `None` when already clear / no navigable turn exists.
pub fn recovery_course(
    c: DeckPos,
    terrain: &dyn Fn(f64, f64) -> f64,
    navigable: Option<&dyn Fn(f64, f64) -> bool>,
) -> Option<f64> {
    let navigable = |x: f64, z: f64| navigable.is_none_or(|f| f(x, z));
    let approach = |yaw: f64| {
        let mut d = 80.0;
        while d <= 1300.0 {
            if terrain(c.x + m::sin(yaw) * d, c.z + m::cos(yaw) * d) + 15.0 > c.deck + m::tan(3.5 * D2R) * (d - 40.0) {
                return false;
            }
            d += 40.0;
        }
        true
    };
    if approach(c.yaw) {
        return None;
    }
    for k in 1..=12 {
        for side in [1.0, -1.0] {
            let yaw = c.yaw + side * k as f64 * PI / 12.0;
            let fx = -m::sin(yaw);
            let fz = -m::cos(yaw);
            if !approach(yaw) || !navigable(c.x + fx * 600.0, c.z + fz * 600.0) {
                continue;
            }
            let mut wet = true;
            let mut d = 0.0;
            while d <= 600.0 && wet {
                for offset in [-20.0, 0.0, 20.0] {
                    if terrain(c.x + fx * d + m::cos(yaw) * offset, c.z + fz * d - m::sin(yaw) * offset) > -5.0 {
                        wet = false;
                    }
                }
                d += 20.0;
            }
            if wet {
                return Some(yaw);
            }
        }
    }
    None
}

/// A game-level weapon: its kind, the range band and nose cone it is fired in, how long the projectile lives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    pub w: &'static str,
    pub rmin: f64,
    pub rmax: f64,
    pub cone: f64,
    pub life: f64,
    pub v0: f64,
    pub every: f64,
}
/// The gun: range, firing cone, bullet speed, burst and rest times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    pub range: f64,
    pub cone: f64,
    pub speed: f64,
    pub burst: f64,
    pub rest: f64,
    /// (sim5, `Scale::Real`) The real round it fires: the lead is then the round's own fire-control solution
    /// ([`crate::rounds::aim`]: its drop and slowing, the shooter's velocity) instead of pilot.js's `r / speed` and
    /// `0.5 * 9 * tof^2`. None: the JS's lead (the source rules).
    pub ball: Option<crate::rounds::Ball>,
}

/// `PILOTS[type]` (merged with the options, `T`): per-type behaviour numbers (EAS in m/s). Fields the JS leaves
/// undefined for a type: `Option` where it reads them with `??`, NaN where it does arithmetic on them (the JS's NaN).
#[derive(Clone, Debug, PartialEq)]
pub struct PilotParams {
    pub climb_eas: f64,
    pub cap_eas: f64,
    pub corner: f64,
    pub fight_top: f64,
    /// `T.vmin ?? 80`
    pub vmin: Option<f64>,
    pub gmax: f64,
    pub gfight: f64,
    /// `T.tactic === 'energy'`
    pub tactic_energy: bool,
    /// approach AoA (rad); NaN when undefined
    pub aoa_app: f64,
    pub cap_alt: f64,
    pub cap_r: f64,
    pub radar: f64,
    pub leash: f64,
    pub bingo: f64,
    /// pattern height over the deck; NaN when undefined
    pub pat_alt: f64,
    /// glideslope (rad); NaN when undefined
    pub gs: f64,
    pub land_x: Option<f64>,
    pub cat_x: Option<f64>,
    /// `T.abFight` (undefined = false)
    pub ab_fight: bool,
    pub aggressive: bool,
    pub weapons: Vec<Weapon>,
    pub gun: Option<Gun>,
    /// `T.hookLead ?? 20`
    pub hook_lead: Option<f64>,
    /// `T.hardDeck ?? 140`
    pub hard_deck: Option<f64>,
}

/// `PILOTS[name] || PILOTS.TOMCAT`.
pub fn pilots(name: &str) -> PilotParams {
    let nan = f64::NAN;
    match name {
        "SHRIKE" => PilotParams {
            climb_eas: 160.0,
            cap_eas: 140.0,
            corner: 165.0,
            fight_top: 210.0,
            vmin: Some(78.0),
            gmax: 9.0,
            gfight: 10.0,
            tactic_energy: false,
            aoa_app: nan,
            cap_alt: 200.0,
            cap_r: 450.0,
            radar: 1400.0,
            leash: 2200.0,
            bingo: 0.0,
            pat_alt: nan,
            gs: nan,
            land_x: None,
            cat_x: None,
            ab_fight: false,
            aggressive: true,
            weapons: vec![Weapon { w: "aam", rmin: 150.0, rmax: 600.0, cone: 0.4, life: 6.0, v0: 15.0, every: 4.0 }],
            gun: Some(Gun { range: 280.0, cone: 0.04, speed: 480.0, burst: 0.4, rest: 0.8, ball: None }),
            hook_lead: None,
            hard_deck: None,
        },
        "REAPER" => PilotParams {
            climb_eas: 52.0,
            cap_eas: 50.0,
            corner: 60.0,
            fight_top: 70.0,
            vmin: None,
            gmax: 2.5,
            gfight: 2.5,
            tactic_energy: false,
            aoa_app: nan,
            cap_alt: 260.0,
            cap_r: 300.0,
            radar: 0.0,
            leash: 0.0,
            bingo: 0.0,
            pat_alt: nan,
            gs: nan,
            land_x: None,
            cat_x: None,
            ab_fight: false,
            aggressive: false,
            weapons: vec![],
            gun: None,
            hook_lead: None,
            hard_deck: None,
        },
        _ => PilotParams {
            climb_eas: 150.0,
            cap_eas: 128.0,
            corner: 170.0,
            fight_top: 200.0,
            vmin: Some(82.0),
            gmax: 6.5,
            gfight: 6.8,
            tactic_energy: true,
            aoa_app: 10.5 * D2R,
            cap_alt: 240.0,
            cap_r: 520.0,
            radar: 1700.0,
            leash: 1900.0,
            bingo: 1900.0,
            pat_alt: 110.0,
            gs: 3.5 * D2R,
            land_x: Some(-4.5),
            cat_x: Some(-2.5),
            ab_fight: true,
            aggressive: false,
            weapons: vec![
                Weapon { w: "aim54", rmin: 650.0, rmax: 1500.0, cone: 0.35, life: 10.0, v0: 25.0, every: 4.0 },
                Weapon { w: "aim7", rmin: 380.0, rmax: 1000.0, cone: 0.3, life: 8.0, v0: 20.0, every: 3.0 },
                Weapon { w: "aim9", rmin: 130.0, rmax: 520.0, cone: 0.45, life: 6.0, v0: 15.0, every: 2.0 },
            ],
            gun: Some(Gun { range: 380.0, cone: 0.06, speed: 520.0, burst: 0.45, rest: 0.5, ball: None }),
            hook_lead: None,
            hard_deck: None,
        },
    }
}

/// `createPilot(A, o)` options (`None` = the JS default). Other `T` overrides: change [`Pilot::t`] after creation
/// (the flight director's g limit is `T.gmax` at creation: `gmax` here).
#[derive(Clone, Debug, Default)]
pub struct PilotOpts {
    pub side: Option<i32>,
    pub name: Option<String>,
    pub state: Option<State>,
    pub grav: Option<f64>,
    pub hook_lead: Option<f64>,
    pub hard_deck: Option<f64>,
    pub gmax: Option<f64>,
    /// A whole parameter table spread over `PILOTS[name]` (`createPilot(A, { ...WINGMAN.HORNET, ... })`: every key of
    /// the table, `undefined` ones included, replaces the type's own); `hook_lead` / `hard_deck` / `gmax` still apply.
    pub params: Option<PilotParams>,
}

/// units/commander/wingman.js `WINGMAN[kind]`: the AI pilot of the player's jets (the TOMCAT pilot's numbers, no
/// weapons, no radar; the HORNET's own bingo, approach AoA, CAP and the deck's landing / catapult lines). Unknown
/// kinds get the TOMCAT's (`WINGMAN[kind] || WINGMAN.TOMCAT`).
pub fn wingman_params(kind: &str) -> PilotParams {
    let t = pilots("TOMCAT");
    match kind {
        "HORNET" => PilotParams {
            weapons: vec![],
            gun: None,
            radar: 0.0,
            bingo: 800.0,
            aoa_app: 8.1 * D2R,
            cap_alt: 210.0,
            cap_r: 480.0,
            land_x: None,
            cat_x: None,
            ..t
        },
        _ => PilotParams { weapons: vec![], gun: None, radar: 0.0, bingo: 1900.0, cap_alt: 240.0, cap_r: 520.0, ..t },
    }
}

/// `PL.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Cat,
    Climb,
    Cap,
    Fight,
    Rtb,
    Final,
    Waveoff,
    Bolter,
    Trapped,
    Patrol,
    Strike,
    Dead,
    /// airwar.js `AW.deckLaunch`: waiting in the deck crew's queue (spotted, under tow, in the hangar). pilot.js has no case for
    /// it: `update` only steps the airframe with the last stick (`FD.ctl`).
    Deck,
}
impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Cat => "cat",
            State::Climb => "climb",
            State::Cap => "cap",
            State::Fight => "fight",
            State::Rtb => "rtb",
            State::Final => "final",
            State::Waveoff => "waveoff",
            State::Bolter => "bolter",
            State::Trapped => "trapped",
            State::Patrol => "patrol",
            State::Strike => "strike",
            State::Dead => "dead",
            State::Deck => "deck",
        }
    }
    pub fn parse(s: &str) -> State {
        match s {
            "cat" => State::Cat,
            "climb" => State::Climb,
            "cap" => State::Cap,
            "fight" => State::Fight,
            "rtb" => State::Rtb,
            "final" => State::Final,
            "waveoff" => State::Waveoff,
            "bolter" => State::Bolter,
            "trapped" => State::Trapped,
            "patrol" => State::Patrol,
            "strike" => State::Strike,
            "dead" => State::Dead,
            "deck" => State::Deck,
            _ => panic!("pilot state {s}"),
        }
    }
}

/// `PL.mode`: the fight's pursuit mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Break,
    Intercept,
    Extend,
    Bugout,
    Lag,
    Lead,
    Pure,
}
impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Break => "break",
            Mode::Intercept => "intercept",
            Mode::Extend => "extend",
            Mode::Bugout => "bugout",
            Mode::Lag => "lag",
            Mode::Lead => "lead",
            Mode::Pure => "pure",
        }
    }
    pub fn parse(s: &str) -> Mode {
        match s {
            "break" => Mode::Break,
            "intercept" => Mode::Intercept,
            "extend" => Mode::Extend,
            "bugout" => Mode::Bugout,
            "lag" => Mode::Lag,
            "lead" => Mode::Lead,
            "pure" => Mode::Pure,
            _ => panic!("pilot mode {s}"),
        }
    }
}

/// A point (`PL.anchor`, `env.anchor()`, `PL.strike`): `y` may be undefined (`anc.y || 0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: Option<f64>,
    pub z: f64,
}

/// A foe or a missile as the pilot sees it (`env.foes(side)`, `env.missiles(side)`): the host's id stands for the JS
/// object's identity (`t !== PL.tgt`, `m.tgt === PL.unit`).
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    pub id: usize,
    pub p: Vector3,
    pub v: Vector3,
    pub air: bool,
    pub dead: bool,
    pub dying: bool,
    pub gone: bool,
    /// `kind === 'aam'`
    pub aam: bool,
    /// a missile's target (`m.tgt`)
    pub tgt: Option<usize>,
    /// `t.type`
    pub type_name: Option<String>,
}

/// A carrier as `env.carrier()` gives it to the pilot: the airframe's [`Carrier`] plus its velocity and turn rate
/// (`c.vx || 0`, `c.speed || 0`, `c.w || 0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ship {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub deck: f64,
    pub vx: Option<f64>,
    pub vz: Option<f64>,
    pub speed: Option<f64>,
    pub w: Option<f64>,
    pub land_ang: Option<f64>,
}

/// What a shot is: one of the type's missiles, or a round of the gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shot {
    Missile(Weapon),
    Gun(Gun),
}

/// The world the pilot flies in (`env`).
pub trait PilotEnv {
    /// The airframe's world (`env` as `A.step` / `A.attachCat` read it): run `f` with it.
    fn with_air(&self, f: &mut dyn FnMut(&Env));
    /// `env.terrain` exists.
    fn has_terrain(&self) -> bool {
        false
    }
    /// `env.terrain(x, z)`.
    fn terrain(&self, _x: f64, _z: f64) -> f64 {
        0.0
    }
    /// `env.foes(side)` (`None`: `env.foes` absent).
    fn foes(&self, _side: i32) -> Option<Vec<Contact>> {
        None
    }
    /// `env.missiles(side)` (`None`: absent).
    fn missiles(&self, _side: i32) -> Option<Vec<Contact>> {
        None
    }
    /// The contact `id` as it is now (the JS holds the object and reads its live `p` / `v`).
    fn contact(&self, id: usize) -> Contact;
    /// `env.inFlight(t)` (`None`: absent).
    fn in_flight(&self, _tgt: usize) -> Option<f64> {
        None
    }
    /// `env.fire` exists.
    fn can_fire(&self) -> bool {
        false
    }
    /// `env.fire(kind, A, st, t, W)`: `store` is the index of the store in `A.stores` (`None` for the gun).
    fn fire(&mut self, _kind: &'static str, _a: &Airframe, _store: Option<usize>, _tgt: usize, _w: Shot) {}
    /// `env.carrier && env.carrier()`.
    fn carrier(&self) -> Option<Ship> {
        None
    }
    /// `env.anchor && env.anchor()`.
    fn anchor(&self) -> Option<Point> {
        None
    }
    /// `env.wantDeck` exists.
    fn has_want_deck(&self) -> bool {
        false
    }
    fn want_deck(&mut self) {}
    /// `env.deckClear ? env.deckClear() : ''` (an empty string: clear).
    fn deck_clear(&self) -> String {
        String::new()
    }
}

/// A line of `PL.log`.
#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    /// `+PL.t.toFixed(1)`
    pub t: f64,
    pub msg: String,
}
/// `PL.lso`: what the LSO sees on the final.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lso {
    pub r: f64,
    pub lat_err: f64,
    pub h_err: f64,
    pub aoa: f64,
    pub eas: f64,
}
/// An entry of the terrain look-ahead cache (`PL._nc`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeedCache {
    pub t: f64,
    pub y: f64,
    pub g: f64,
}
/// `PL.orbF`: the floor under the orbit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbFloor {
    pub t: f64,
    pub x: f64,
    pub z: f64,
    pub h: f64,
}

/// The pilot (`PL`). Field names follow the JS.
#[derive(Clone, Debug)]
pub struct Pilot {
    pub a: Airframe,
    pub fd: Fd,
    pub t_: PilotParams,
    pub side: i32,
    pub name: String,
    pub state: State,
    pub t: f64,
    pub state_t: f64,
    pub tgt: Option<usize>,
    pub threat: Option<usize>,
    pub anchor: Option<Point>,
    pub wp: usize,
    pub log: Vec<LogLine>,
    pub last_fire: f64,
    pub gun_t: f64,
    pub gun_rest: f64,
    /// `PL.fired[w]`, in the order first fired
    pub fired: Vec<(&'static str, f64)>,
    pub trapped: Option<Event>,
    pub recovered: bool,
    pub waveoffs: u32,
    pub bolters: u32,
    pub kills: u32,
    pub why: String,
    pub td_t: f64,
    pub terrain_pull: f64,
    pub min_agl: f64,
    /// `PL.unit` (and `A` itself): the ids a missile aimed at this pilot carries in `tgt`
    pub unit: Option<usize>,
    pub aid: Option<usize>,
    // added by the JS on first use
    pub needs_lane: bool,
    pub lane_said: bool,
    pub pat_flip: bool,
    pub pat_side: Option<f64>,
    pub def_t: Option<f64>,
    pub think_t: Option<f64>,
    pub mode: Option<Mode>,
    pub bug_t: Option<f64>,
    pub bug_end: Option<f64>,
    pub gun_acc: Option<f64>,
    pub run_t: Option<f64>,
    pub orb_f: Option<OrbFloor>,
    pub orbit_dir: Option<f64>,
    pub strike: Option<Point>,
    pub thr_i: Option<f64>,
    pub vapp: Option<f64>,
    pub lso: Option<Lso>,
    /// `PL.td`: { vy, eas } at the first touchdown on the final
    pub td: Option<(f64, f64)>,
    pub avoid_until: Option<f64>,
    pub avoid_hdg: Option<f64>,
    /// `PL._nc` (absent until the first terrain look-ahead)
    pub nc: Option<HashMap<i64, NeedCache>>,
    /// Lines said so far (`say` calls; not in the JS: the log keeps the last 60). The air war feeds some of an escort's
    /// calls (`createPilot(A, { onSay })`): it reads the lines said during a call from this count.
    pub said: u64,
}

/// The pattern waypoints in deck coordinates (lx starboard, lz aft of the ship's centre), heights above the deck.
const PATTERN: [[f64; 3]; 3] = [[-60.0, -750.0, 1.0], [-480.0, -300.0, 1.0], [-480.0, 1250.0, 0.9]];

/// `fly()` options.
#[derive(Clone, Copy)]
struct FlyOpts {
    speed: Option<f64>,
    ab: bool,
    g: Option<f64>,
    k: f64,
    guard: bool,
    free: bool,
    push: bool,
}
impl Default for FlyOpts {
    fn default() -> Self {
        FlyOpts { speed: None, ab: false, g: None, k: 1.6, guard: true, free: false, push: true }
    }
}

#[inline]
fn deck(c: &Ship, x: f64, z: f64) -> (f64, f64) {
    let dx = x - c.x;
    let dz = z - c.z;
    let co = m::cos(c.yaw);
    let si = m::sin(c.yaw);
    (dx * co - dz * si, dx * si + dz * co)
}
#[inline]
fn world(c: &Ship, lx: f64, lz: f64) -> Vector3 {
    let co = m::cos(c.yaw);
    let si = m::sin(c.yaw);
    Vector3::new(c.x + lx * co + lz * si, 0.0, c.z - lx * si + lz * co)
}
#[inline]
fn hdg_of(v: Vector3) -> f64 {
    m::atan2(v.x, -v.z)
}
/// `landFrame(c, _lfP)` (with DECKOPS: the pilot does not pass its type's deck).
fn land_frame_ship(c: Option<Ship>) -> Option<Ship> {
    let c = c?;
    let lf = land_frame(
        Carrier { x: c.x, z: c.z, yaw: c.yaw, deck: c.deck, deck_at: None, att: None, land_ang: c.land_ang },
        &DECKOPS,
    );
    Some(Ship { x: lf.x, z: lf.z, yaw: lf.yaw, land_ang: lf.land_ang, ..c })
}

impl Pilot {
    /// `createPilot(A, o)`.
    pub fn new(mut a: Airframe, o: PilotOpts) -> Pilot {
        let mut t = match &o.params {
            Some(p) => p.clone(),
            None => pilots(a.p.name),
        };
        if o.hook_lead.is_some() {
            t.hook_lead = o.hook_lead;
        }
        if o.hard_deck.is_some() {
            t.hard_deck = o.hard_deck;
        }
        if let Some(g) = o.gmax {
            t.gmax = g;
        }
        let fd = Fd::new(&a, FdOpts { gmax: Some(t.gmax), grav: o.grav, ..FdOpts::default() });
        let dk = a.p.deck;
        a.land_x = t.land_x.unwrap_or(dk.land_x);
        a.cat_x = t.cat_x.unwrap_or(dk.cat_x);
        let name = o.name.clone().unwrap_or_else(|| a.p.name.to_string());
        Pilot {
            a,
            fd,
            t_: t,
            side: o.side.unwrap_or(1),
            name,
            state: o.state.unwrap_or(State::Cap),
            t: 0.0,
            state_t: 0.0,
            tgt: None,
            threat: None,
            anchor: None,
            wp: 0,
            log: Vec::new(),
            last_fire: -99.0,
            gun_t: 0.0,
            gun_rest: 0.0,
            fired: Vec::new(),
            trapped: None,
            recovered: false,
            waveoffs: 0,
            bolters: 0,
            kills: 0,
            why: String::new(),
            td_t: -1.0,
            terrain_pull: 0.0,
            min_agl: 1e9,
            unit: None,
            aid: None,
            needs_lane: false,
            lane_said: false,
            pat_flip: false,
            pat_side: None,
            def_t: None,
            think_t: None,
            mode: None,
            bug_t: None,
            bug_end: None,
            gun_acc: None,
            run_t: None,
            orb_f: None,
            orbit_dir: None,
            strike: None,
            thr_i: None,
            vapp: None,
            lso: None,
            td: None,
            avoid_until: None,
            avoid_hdg: None,
            nc: None,
            said: 0,
        }
    }

    fn say(&mut self, msg: String) {
        self.said += 1;
        self.log.push(LogLine { t: to_fixed_num(self.t, 1), msg });
        if self.log.len() > 60 {
            self.log.remove(0);
        }
    }
    /// `PL.set(s, why)`.
    /// `createPilot(A, o)` on an airframe someone else owns (the player's jet: [`crate::jetplay::JetPlay::j`],
    /// [`crate::tomcatplay::TomcatPlay::a`]): the pilot's set-up is written to `a` as the JS writes it (`A.landX`,
    /// `A.catX`); the pilot keeps a copy that [`Pilot::with_airframe`] swaps with the owner's airframe for each call.
    pub fn new_on(a: &mut Airframe, o: PilotOpts) -> Pilot {
        let p = Pilot::new(a.clone(), o);
        a.land_x = p.a.land_x;
        a.cat_x = p.a.cat_x;
        p
    }
    /// Run `f` with `a` as the pilot's airframe (the JS's pilot holds the very object the player's layer flies): the
    /// two are swapped in and out, nothing is copied.
    pub fn with_airframe<R>(&mut self, a: &mut Airframe, f: impl FnOnce(&mut Pilot) -> R) -> R {
        std::mem::swap(&mut self.a, a);
        let r = f(self);
        std::mem::swap(&mut self.a, a);
        r
    }
    pub fn set(&mut self, s: State, why: &str) {
        if self.state != s {
            self.state = s;
            self.state_t = 0.0;
            self.wp = 0;
            if s != State::Rtb {
                self.needs_lane = false;
            }
            self.a.brake_cmd = 0.0;
            let msg = format!(
                "{}{}",
                s.as_str().to_uppercase(),
                if !why.is_empty() { format!("  {why}") } else { String::new() }
            );
            self.say(msg);
        }
    }
    fn fired(&self, w: &str) -> Option<f64> {
        self.fired.iter().find(|x| x.0 == w).map(|x| x.1)
    }
    fn set_fired(&mut self, w: &'static str, t: f64) {
        match self.fired.iter_mut().find(|x| x.0 == w) {
            Some(x) => x.1 = t,
            None => self.fired.push((w, t)),
        }
    }
    fn hard_deck(&self) -> f64 {
        self.t_.hard_deck.unwrap_or(140.0)
    }
    fn aim_z(&self) -> f64 {
        self.a.p.deck.wires[2] - self.a.p.hook_tip[2] - self.t_.hook_lead.unwrap_or(20.0)
    }

    // ------------------------------------------------------------------ terrain look-ahead
    /// The climb angle needed along horizontal direction (dx, dz); cached ~0.1 s per 3 deg of heading.
    fn need(&mut self, env: &dyn PilotEnv, dx: f64, dz: f64, v: f64, y: f64, clear: f64) -> f64 {
        let key = m::round(m::atan2(dx, dz) * 20.0) as i64;
        let t = self.t;
        let cache = self.nc.as_mut().unwrap();
        let c = cache.get(&key).copied();
        if let Some(c) = c
            && t - c.t < 0.1
            && (c.y - y).abs() < 4.0
        {
            return c.g;
        }
        let mut g = -1.0;
        for s in [1.0, 2.0, 3.5, 5.0, 7.0, 10.0, 14.0] {
            let l = v * s;
            let f = env.terrain(self.a.pos.x + dx * l, self.a.pos.z + dz * l);
            g = max(g, m::atan2(f + clear - y, l));
        }
        cache.insert(key, NeedCache { t, y, g });
        g
    }
    /// `terrainGuard(d, env, clear)`: raise the climb angle of direction d so the path clears the ground; if no sane
    /// climb clears it, swing the heading to one that does.
    fn terrain_guard(&mut self, mut d: Vector3, env: &dyn PilotEnv, clear: f64) -> Vector3 {
        if !env.has_terrain() {
            return d;
        }
        let a = &self.a;
        let v = max(a.tas, 30.0);
        let y = a.pos.y;
        let hz = m::hypot2(d.x, d.z);
        let hz = if truthy(hz) { hz } else { 1.0 };
        let vh = m::hypot2(a.vel.x, a.vel.z);
        let vh = if truthy(vh) { vh } else { 1.0 };
        let (velx, velz) = (a.vel.x, a.vel.z);
        if self.nc.is_none() {
            self.nc = Some(HashMap::new());
        }
        let g1 = self.need(env, d.x / hz, d.z / hz, v, y, clear);
        let g2 = self.need(env, velx / vh, velz / vh, v, y, clear) - 0.1;
        let mut g_need = max(g1, g2);
        let mut hx = d.x / hz;
        let mut hzz = d.z / hz;
        let mut turned = false;
        let avoiding = self.t < or(self.avoid_until, 0.0);
        if g_need > 0.4 || avoiding {
            if !avoiding {
                let h0 = m::atan2(self.a.vel.x, -self.a.vel.z);
                let mut best = 9.0;
                let mut bh = h0;
                for k in [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.3, -2.3, PI] {
                    let h = h0 + k;
                    let g = self.need(env, m::sin(h), -m::cos(h), v, y, clear) + k.abs() * 0.03;
                    if g < best {
                        best = g;
                        bh = h;
                    }
                }
                self.avoid_hdg = Some(bh);
                self.avoid_until = Some(self.t + 4.0);
            }
            // (avoidHdg is undefined only if avoidUntil was set by the host without it: NaN, as the JS)
            let ah = self.avoid_hdg.unwrap_or(f64::NAN);
            hx = m::sin(ah);
            hzz = -m::cos(ah);
            g_need = max(self.need(env, hx, hzz, v, y, clear), 0.22);
            turned = true;
            self.terrain_pull = 1.0;
        }
        let gam = m::asin(clamp(d.y, -1.0, 1.0));
        if g_need > gam || turned {
            let g = min(max(g_need, if turned { 0.22 } else { gam }), 0.6);
            d = Vector3::new(hx * m::cos(g), m::sin(g), hzz * m::cos(g));
            self.terrain_pull = max(self.terrain_pull, 0.5);
        }
        let a = &self.a;
        let t_imp = if a.vel.y < -1.0 {
            (y - env.terrain(a.pos.x + a.vel.x * 2.0, a.pos.z + a.vel.z * 2.0) - 15.0) / -a.vel.y
        } else {
            99.0
        };
        if t_imp < 3.0 {
            d = Vector3::new(hx * 0.8, 0.6, hzz * 0.8).normalize();
            self.terrain_pull = 2.0;
        }
        d
    }

    /// `fly(d, dt, env, o)`: fly toward direction d with terrain protection; speed target in EAS.
    fn fly(&mut self, mut d: Vector3, dt: f64, env: &dyn PilotEnv, o: FlyOpts) {
        let FlyOpts { mut speed, mut ab, g, mut k, guard, free, push } = o;
        let mut g = g.unwrap_or(self.t_.gmax);
        self.terrain_pull = 0.0;
        if !free {
            let vh = m::hypot2(self.a.vel.x, self.a.vel.z);
            let dh = m::hypot2(d.x, d.z);
            if vh > 5.0 && dh > 1e-3 {
                let h0 = m::atan2(self.a.vel.x, -self.a.vel.z);
                let dw = wrap(m::atan2(d.x, -d.z) - h0);
                let lim = 1.0;
                if dw.abs() > lim {
                    let h = h0 + m::sign(dw) * lim;
                    d = Vector3::new(m::sin(h) * dh, d.y, -m::cos(h) * dh);
                }
            }
        }
        if guard {
            d = self.terrain_guard(d, env, 55.0);
        }
        if guard && env.has_terrain() && !self.a.on_ground {
            let a = &self.a;
            let agl = a.pos.y
                - max(env.terrain(a.pos.x, a.pos.z), env.terrain(a.pos.x + a.vel.x * 2.0, a.pos.z + a.vel.z * 2.0));
            let floor = self.hard_deck();
            if self.state == State::Fight && agl < floor && d.y < 0.05 {
                d.y = if agl < floor * 0.6 { 0.25 } else { max(d.y, 0.05) };
                d = d.normalize();
            }
            if a.vel.y < -2.0 {
                let v = a.tas;
                let gam = m::asin(clamp(-a.vel.y / v, 0.0, 1.0));
                let n = max(2.0, min(g, a.qbar * a.p.s * 1.1 / (a.mass() * 9.0)));
                let hpo = v * v * (1.0 - m::cos(gam)) / (9.0 * (n - 1.0)) * 1.6
                    + a.attitude().1.abs() / 2.0 * -a.vel.y * 1.5
                    + 30.0;
                if agl < hpo {
                    let vh = m::hypot2(a.vel.x, a.vel.z);
                    let vh = if truthy(vh) { vh } else { 1.0 };
                    d = Vector3::new(a.vel.x / vh * 0.7, 0.7, a.vel.z / vh * 0.7).normalize();
                    self.terrain_pull = 2.0;
                    g = max(g, self.t_.gfight);
                    k = 5.0;
                }
            }
        }
        if truthy(self.terrain_pull) {
            speed = Some(max(speed.unwrap_or(0.0), self.t_.climb_eas));
            ab = true;
            if self.terrain_pull >= 1.0 {
                g = max(g, min(self.t_.gfight, 5.0));
            }
        }
        let so = SteerOpts {
            gmax: Some(g),
            k: if truthy(self.terrain_pull) { max(k, 2.0) } else { k },
            eas: speed,
            ab,
            push,
        };
        self.fd.steer(&mut self.a, d, dt, so);
        if self.a.nz > g + 0.2 {
            self.fd.ctl.pitch = max(-1.0, self.fd.ctl.pitch - (self.a.nz - g - 0.2) * 0.5);
        }
        let a = &self.a;
        let agl = a.pos.y - (if env.has_terrain() { env.terrain(a.pos.x, a.pos.z) } else { 0.0 });
        if matches!(self.state, State::Cap | State::Fight | State::Rtb | State::Patrol) && !a.on_ground {
            self.min_agl = min(self.min_agl, agl);
        }
    }
    /// `dirTo(x, y, z, maxG)` into `_d`.
    fn dir_to(&self, x: f64, y: f64, z: f64, max_g: f64) -> Vector3 {
        self.fd.dir_to(&self.a, x, y, z, max_g)
    }

    // ------------------------------------------------------------------ launch
    /// `PL.launch(env)`: spot on the catapult and run up.
    pub fn launch(&mut self, env: &dyn PilotEnv) -> bool {
        let mut ok = false;
        let a = &mut self.a;
        env.with_air(&mut |e| ok = a.attach_cat(e));
        if !ok {
            return false;
        }
        for e in &mut self.a.eng {
            e.run = true;
            if e.n < 0.68 {
                e.n = 0.68;
            }
        }
        self.a.hook_cmd = 0.0;
        self.a.flap_sel = 1;
        self.set(State::Cat, "");
        true
    }
    /// `PL.spawnAir(state)`.
    pub fn spawn_air(&mut self, state: State) {
        self.set(state, "");
        self.fd.reset();
        self.fd.thr = 0.8;
        self.fd.ti = 0.8;
    }

    // ------------------------------------------------------------------ the combat brain
    fn pick_target(&self, env: &dyn PilotEnv) -> Option<Contact> {
        let foes = env.foes(self.side)?;
        if !truthy(self.t_.radar) {
            return None;
        }
        let anc = self.anchor;
        let mut best = None;
        let mut bs = 1e9;
        for f in foes {
            if f.dead || f.dying || f.gone {
                continue;
            }
            let d = f.p.distance_to(self.a.pos);
            if d > self.t_.radar {
                continue;
            }
            let da = match anc {
                Some(a) => m::hypot2(f.p.x - a.x, f.p.z - a.z),
                None => 0.0,
            };
            if anc.is_some() && da > self.t_.leash && d > 500.0 {
                continue;
            }
            let score = d + da * 0.5 - (if f.air { 400.0 } else { 0.0 });
            if score < bs {
                bs = score;
                best = Some(f);
            }
        }
        best
    }
    fn pick_threat(&self, env: &dyn PilotEnv) -> Option<Contact> {
        let foes = env.foes(self.side)?;
        let mut best = None;
        let mut bd = 900.0;
        for f in foes {
            if !f.air || f.dead || f.dying {
                continue;
            }
            let t = self.a.pos.sub(f.p);
            let d = t.length();
            if d > bd {
                continue;
            }
            let fv = f.v.length();
            if fv < 5.0 {
                continue;
            }
            if t.dot(f.v) / (d * fv) > m::cos(32.0 * D2R) {
                bd = d;
                best = Some(f);
            }
        }
        if let Some(ms) = env.missiles(self.side) {
            for mm in ms {
                let me = mm.tgt.is_some() && (mm.tgt == self.unit || mm.tgt == self.aid);
                if me {
                    let d = mm.p.distance_to(self.a.pos);
                    if d < 700.0 && d < bd {
                        bd = d;
                        best = Some(mm);
                    }
                }
            }
        }
        best
    }
    fn weapons(&mut self, dt: f64, env: &mut dyn PilotEnv) {
        let Some(tid) = self.tgt else { return };
        if !env.can_fire() {
            return;
        }
        let t = env.contact(tid);
        let tv = t.p.sub(self.a.pos);
        let r = tv.length();
        let f = self.a.forward();
        let ata = m::acos(clamp(f.dot(tv) / r, -1.0, 1.0));
        if self.t - self.last_fire > 1.2 {
            for wi in 0..self.t_.weapons.len() {
                let w = self.t_.weapons[wi];
                if r < w.rmin || r > w.rmax || ata > w.cone || self.t - self.fired(w.w).unwrap_or(-99.0) < w.every {
                    continue;
                }
                if env.in_flight(tid).is_some_and(|n| n > 0.0) {
                    break;
                }
                let Stores::List(stores) = &self.a.stores else { panic!("pilot.js: A.stores.find on a store list") };
                let Some(si) = stores.iter().position(|s| s.on && s.w == w.w) else { continue };
                if let Stores::List(stores) = &mut self.a.stores {
                    stores[si].on = false;
                }
                self.last_fire = self.t;
                self.set_fired(w.w, self.t);
                env.fire(w.w, &self.a, Some(si), tid, Shot::Missile(w));
                let fox = if w.w == "aim54" {
                    "THREE"
                } else if w.w == "aim7" {
                    "ONE"
                } else {
                    "TWO"
                };
                self.say(format!("FOX {fox} {}  {} m", w.w.to_uppercase(), to_fixed(r, 0)));
                break;
            }
        }
        // gun: lead the target by the bullet's time of flight, bursts while the pipper is on
        let g = self.t_.gun;
        self.gun_t -= dt;
        self.gun_rest -= dt;
        if let Some(g) = g
            && self.a.gun > 0.0
            && r < g.range
            && self.gun_rest <= 0.0
        {
            let real =
                g.ball.and_then(|b| crate::rounds::aim(crate::rounds::spec(b), self.a.pos, self.a.vel, t.p, t.v));
            let av = match real {
                // (sim5, Scale::Real) the round's own solution
                Some((dir, _)) => dir,
                None => {
                    let tof = r / g.speed;
                    let mut av = t.p.add_scaled_vector(t.v, tof).sub(self.a.pos);
                    av.y += 0.5 * 9.0 * tof * tof;
                    av
                }
            };
            let err = m::acos(clamp(f.dot(av) / av.length(), -1.0, 1.0));
            if err < g.cone || self.gun_t > 0.0 {
                if self.gun_t <= 0.0 {
                    self.gun_t = g.burst;
                }
                self.gun_acc = Some(or(self.gun_acc, 0.0) + dt);
                while self.gun_acc.unwrap() > 0.05 && self.a.gun > 0.0 {
                    self.gun_acc = Some(self.gun_acc.unwrap() - 0.05);
                    self.a.gun -= 1.0;
                    env.fire("gun", &self.a, None, tid, Shot::Gun(g));
                }
                if self.gun_t - dt <= 0.0 {
                    self.gun_rest = g.rest;
                }
            }
        }
    }
    /// `energyLimit(d)`: the slower we are, the less we may point up.
    fn energy_limit(&self, d: Vector3) -> Vector3 {
        let vmin = self.t_.vmin.unwrap_or(80.0);
        let e = clamp((self.a.eas - vmin) / (self.t_.corner - vmin), 0.0, 1.0);
        let g_max = -0.25 + 1.15 * e;
        let gam = m::asin(clamp(d.y, -1.0, 1.0));
        if gam > g_max {
            let h = m::hypot2(d.x, d.z);
            let h = if truthy(h) { h } else { 1.0 };
            let c = m::cos(g_max);
            return Vector3::new(d.x / h * c, m::sin(g_max), d.z / h * c);
        }
        d
    }
    /// `diveLimit(d, env)`: no steeper dive than one we can pull out of above the hard deck.
    fn dive_limit(&self, d: Vector3, env: &dyn PilotEnv) -> Vector3 {
        let a = &self.a;
        let agl = a.pos.y - (if env.has_terrain() { env.terrain(a.pos.x, a.pos.z) } else { 0.0 });
        let room = max(0.0, agl - self.hard_deck());
        let v = max(a.tas, 30.0);
        let g_min = -m::acos(clamp(1.0 - room * 9.0 * (min(self.t_.gfight, 6.0) - 1.0) / (v * v * 1.6), -1.0, 1.0));
        if m::asin(clamp(d.y, -1.0, 1.0)) < g_min {
            let h = m::hypot2(d.x, d.z);
            let h = if truthy(h) { h } else { 1.0 };
            let c = m::cos(g_min);
            return Vector3::new(d.x / h * c, m::sin(g_min), d.z / h * c);
        }
        d
    }
    fn vert_ok(&self, env: &dyn PilotEnv) -> bool {
        let a = &self.a;
        a.pos.y - (if env.has_terrain() { env.terrain(a.pos.x, a.pos.z) } else { 0.0 }) > self.hard_deck() + 320.0
    }
    fn fight(&mut self, dt: f64, env: &dyn PilotEnv) {
        if let Some(thid) = self.threat
            && self.def_t.is_some_and(|x| x > 0.0)
        {
            // defensive: break into the attacker (or across a missile's path) at max g, nose a little low
            let th = env.contact(thid);
            self.mode = Some(Mode::Break);
            let a = &self.a;
            let t = th.p.sub(a.pos).normalize();
            let mut d = t.add_scaled_vector(a.vel, -t.dot(a.vel) / a.vel.length_sq());
            if d.length_sq() < 1e-4 {
                d = Vector3::new(-a.vel.z, 0.0, a.vel.x);
            }
            d = d.normalize();
            let f = a.forward();
            d = d.multiply_scalar(2.0).add(f.normalize()).normalize();
            d.y = clamp(d.y, -0.2, 0.1);
            if !th.aam {
                let j = (self.t / 1.3).floor() % 3.0;
                d.y += if j == 0.0 {
                    0.45
                } else if j == 1.0 {
                    -0.3
                } else {
                    0.0
                };
            }
            let d = self.energy_limit(d.normalize());
            let d = self.dive_limit(d, env);
            let free = self.vert_ok(env);
            let o = FlyOpts {
                speed: Some(self.t_.corner),
                ab: self.t_.ab_fight,
                g: Some(self.t_.gfight),
                k: 4.0,
                free,
                push: false,
                ..FlyOpts::default()
            };
            self.fly(d, dt, env, o);
            return;
        }
        let Some(tid) = self.tgt else { return };
        let t = env.contact(tid);
        let a = &self.a;
        let tv = t.p.sub(a.pos);
        let r = tv.length();
        let los = tv.divide_scalar(r);
        let closure = -((t.v.x - a.vel.x) * los.x + (t.v.y - a.vel.y) * los.y + (t.v.z - a.vel.z) * los.z);
        let f = a.forward();
        let ata = m::acos(clamp(f.dot(los), -1.0, 1.0));
        let tt = &self.t_;
        let mode = if r > 900.0 {
            Mode::Intercept
        } else if a.eas < tt.vmin.unwrap_or(80.0) * 1.05 {
            Mode::Extend
        } else if tt.tactic_energy
            && (self.bug_t.is_some_and(|b| b > 0.0)
                || (r < 650.0 && ata > 0.8 && self.t - or(self.bug_end, -99.0) > 6.0))
        {
            Mode::Bugout
        } else if r < 260.0 && closure > 25.0 && ata > 0.6 {
            Mode::Lag
        } else if r
            < (match tt.gun {
                Some(g) => g.range * 1.3,
                None => 300.0,
            })
            && ata < 0.5
        {
            Mode::Lead
        } else {
            Mode::Pure
        };
        self.mode = Some(mode);
        let a = &self.a;
        let av = match mode {
            Mode::Intercept => {
                let tgo = r / max(40.0, closure + 30.0);
                t.p.add_scaled_vector(t.v, min(6.0, tgo) * 0.7)
            }
            Mode::Lead => {
                // (sim5, Scale::Real) fly at the round's own solution, out to the target's range
                if let Some((dir, _)) = self
                    .t_
                    .gun
                    .and_then(|g| g.ball)
                    .and_then(|b| crate::rounds::aim(crate::rounds::spec(b), a.pos, a.vel, t.p, t.v))
                {
                    a.pos.add_scaled_vector(dir, r)
                } else {
                    let tof = r
                        / (match self.t_.gun {
                            Some(g) => g.speed,
                            None => 400.0,
                        });
                    let mut v = t.p.add_scaled_vector(t.v, tof * 1.2);
                    v.y += 0.5 * 9.0 * tof * tof;
                    v
                }
            }
            Mode::Lag => {
                let mut v = t.p.add_scaled_vector(t.v, -1.0);
                v.y += 40.0;
                v
            }
            Mode::Bugout => {
                if !self.bug_t.is_some_and(|b| b > 0.0) {
                    self.bug_t = Some(7.0);
                    self.say("EXTENDING".into());
                }
                let b = self.bug_t.unwrap() - dt;
                self.bug_t = Some(b);
                if r > 1300.0 || b <= 0.0 {
                    self.bug_t = Some(0.0);
                    self.bug_end = Some(self.t);
                }
                let a = &self.a;
                let h = m::hypot2(los.x, los.z);
                let h = if truthy(h) { h } else { 1.0 };
                Vector3::new(a.pos.x - los.x / h * 400.0, a.pos.y - 25.0, a.pos.z - los.z / h * 400.0)
            }
            Mode::Extend => {
                let vh = m::hypot2(a.vel.x, a.vel.z);
                let vh = if truthy(vh) { vh } else { 1.0 };
                Vector3::new(a.pos.x + a.vel.x / vh * 300.0, a.pos.y - 60.0, a.pos.z + a.vel.z / vh * 300.0)
            }
            _ => t.p,
        };
        let d = av.sub(self.a.pos).normalize();
        let d = self.energy_limit(d);
        let d = self.dive_limit(d, env);
        let tt = &self.t_;
        let sp = if mode == Mode::Intercept { tt.fight_top } else { tt.corner };
        let ab = tt.ab_fight
            && (self.a.eas < tt.corner - 10.0 || mode == Mode::Bugout || mode == Mode::Intercept && r > 1200.0);
        let g = match mode {
            Mode::Lead => min(tt.gfight, 5.0),
            Mode::Extend => 1.0,
            Mode::Bugout => 4.0,
            _ => tt.gfight,
        };
        let o = FlyOpts {
            speed: Some(if mode == Mode::Bugout { tt.fight_top + 40.0 } else { sp }),
            ab,
            g: Some(g),
            k: if mode == Mode::Lead { 2.5 } else { 3.0 },
            free: r < 1200.0 && self.vert_ok(env),
            push: false,
            ..FlyOpts::default()
        };
        self.fly(d, dt, env, o);
    }

    // ------------------------------------------------------------------ terrain margins
    /// `legClear`: the least height over the ground along a straight leg, sampled every 40 m (land only).
    #[allow(clippy::too_many_arguments)]
    fn leg_clear(env: &dyn PilotEnv, x0: f64, z0: f64, y0: f64, x1: f64, z1: f64, y1: f64) -> f64 {
        if !env.has_terrain() {
            return 1e9;
        }
        let l = m::hypot2(x1 - x0, z1 - z0);
        let n = max(1.0, (l / 40.0).ceil());
        let mut mm = 1e9;
        let mut i = 0.0;
        while i <= n {
            let k = i / n;
            let g = env.terrain(x0 + (x1 - x0) * k, z0 + (z1 - z0) * k);
            if g > 1.0 {
                mm = min(mm, y0 + (y1 - y0) * k - g);
            }
            i += 1.0;
        }
        mm
    }
    /// `aheadClear(env, secs)`: the least height over the ground on the present path in the next `secs` seconds.
    fn ahead_clear(&self, env: &dyn PilotEnv, secs: f64) -> f64 {
        if !env.has_terrain() {
            return 1e9;
        }
        let a = &self.a;
        let mut mm = 1e9;
        let mut t = 1.0;
        while t <= secs {
            let x = a.pos.x + a.vel.x * t;
            let z = a.pos.z + a.vel.z * t;
            let y = a.pos.y + min(0.0, a.vel.y) * t;
            let g = env.terrain(x, z);
            if g > 1.0 {
                mm = min(mm, y - g);
            }
            t += 1.0;
        }
        mm
    }

    // ------------------------------------------------------------------ carrier recovery
    fn final_clear(&self, c: &Ship, env: &dyn PilotEnv, lx0: f64, lz0: f64, aim_z: f64) -> f64 {
        let r0 = lz0 - aim_z;
        let q = world(c, lx0, lz0);
        let (x0, z0) = (q.x, q.z);
        let q = world(c, self.a.land_x, aim_z + 60.0);
        let gs = self.t_.gs;
        Self::leg_clear(env, x0, z0, c.deck + m::tan(gs) * r0, q.x, q.z, c.deck + m::tan(gs) * 60.0)
    }
    fn pattern_clear(&self, c: &Ship, env: &dyn PilotEnv, side: f64, aim_z: f64) -> f64 {
        let mut mm = 1e9;
        let mut px: Option<f64> = None;
        let (mut pz, mut py) = (0.0, 0.0);
        for w in PATTERN {
            let q = world(c, w[0] * side, w[1]);
            let y = c.deck + self.t_.pat_alt * w[2];
            if let Some(px) = px {
                mm = min(mm, Self::leg_clear(env, px, pz, py, q.x, q.z, y));
            }
            px = Some(q.x);
            pz = q.z;
            py = y;
        }
        let w3 = PATTERN[2];
        min(mm, self.final_clear(c, env, w3[0] * side, w3[1], aim_z))
    }
    /// The side of the ship to fly the pattern: port unless the islands are in the way there and less so to
    /// starboard; after a wave-off for the ground, the other side.
    fn pattern_side(&mut self, c: &Ship, env: &dyn PilotEnv, aim_z: f64) -> f64 {
        if !env.has_terrain() {
            return 1.0;
        }
        let p = self.pattern_clear(c, env, 1.0, aim_z);
        let sb = self.pattern_clear(c, env, -1.0, aim_z);
        let mut side = if p >= 40.0 || p >= sb { 1.0 } else { -1.0 };
        if self.pat_flip {
            self.pat_flip = false;
            let other = -or(self.pat_side, 1.0);
            if (if other == 1.0 { p } else { sb }) > 20.0 {
                side = other;
            }
        }
        side
    }
    fn recover(&mut self, dt: f64, env: &mut dyn PilotEnv) {
        let Some(c) = land_frame_ship(env.carrier()) else {
            let anc = self.anchor.unwrap_or(Point { x: self.a.pos.x, y: Some(self.a.pos.y), z: self.a.pos.z });
            let cap_eas = self.t_.cap_eas;
            self.orbit(dt, env, anc, cap_eas);
            return;
        };
        let (lx, lz) = deck(&c, self.a.pos.x, self.a.pos.z);
        let aim_z = self.aim_z();
        let r = lz - aim_z;
        let hdg_s = -c.yaw;
        let hdg_a = hdg_of(self.a.vel);
        let herr = wrap(hdg_a - hdg_s);
        let pat_h = c.deck + self.t_.pat_alt;
        if env.has_want_deck() && m::hypot2(c.x - self.a.pos.x, c.z - self.a.pos.z) < 3200.0 {
            env.want_deck();
        }
        let foul = env.deck_clear();
        let foul = !foul.is_empty();
        let env: &dyn PilotEnv = env;
        if self.state == State::Rtb {
            // straight in when already behind the ship, roughly lined up; else round the pattern
            if r > 1300.0
                && r < 3200.0
                && (lx - self.a.land_x).abs() < r * 0.45
                && herr.abs() < 1.0
                && !foul
                && self.final_clear(&c, env, lx, lz, aim_z) > 35.0
            {
                self.set(State::Final, "STRAIGHT IN");
                return;
            }
            if self.wp == 0 {
                self.wp = if r < 600.0 { 1 } else { 3 };
                self.pat_side = Some(self.pattern_side(&c, env, aim_z));
            }
            let w = PATTERN[self.wp.min(3) - 1];
            let mut t = world(&c, w[0] * or(self.pat_side, 1.0), w[1]);
            t.y = max(
                c.deck + self.t_.pat_alt * w[2],
                if env.has_terrain() { max(0.0, env.terrain(t.x, t.z)) + 70.0 } else { 0.0 },
            );
            // the ship moves: aim where the waypoint will be
            t.x += or(c.vx, 0.0) * 8.0;
            t.z += or(c.vz, 0.0) * 8.0;
            let d = self.dir_to(t.x, t.y, t.z, 0.25);
            let o =
                FlyOpts { speed: Some(if self.wp >= 3 { 118.0 } else { 130.0 }), g: Some(3.0), ..FlyOpts::default() };
            self.fly(d, dt, env, o);
            self.a.brake_cmd = if self.a.eas > 140.0 { 1.0 } else { 0.0 };
            if m::hypot2(t.x - self.a.pos.x, t.z - self.a.pos.z) < 300.0 {
                if self.wp < 3 {
                    self.wp += 1;
                } else if foul {
                    self.wp = 1;
                    self.say("FOUL DECK  -  GOING ROUND".into());
                } else if self.final_clear(&c, env, w[0] * or(self.pat_side, 1.0), w[1], aim_z) < 15.0 {
                    self.needs_lane = true;
                    self.wp = 1;
                    self.pat_side = Some(self.pattern_side(&c, env, aim_z));
                    if !self.lane_said {
                        self.lane_said = true;
                        self.say("HOLDING  -  HIGH GROUND ON THE FINAL".into());
                    }
                } else {
                    self.needs_lane = false;
                    self.lane_said = false;
                    self.set(State::Final, "BASE");
                }
            }
            return;
        }
        // ---- final: dirty up, carrot onto the centreline, then the LSO controller
        if self.a.gear_cmd == 0.0 && self.a.eas < 140.0 {
            self.a.gear_cmd = 1.0;
            self.say("GEAR DOWN".into());
        }
        if !truthy(self.a.hook_cmd) {
            self.a.hook_cmd = 1.0;
            self.say("HOOK DOWN".into());
        }
        if self.a.flap_sel < 2 && self.a.eas < 112.0 {
            self.a.flap_sel = 2;
            self.say("FLAPS FULL".into());
        }
        let a = &self.a;
        let gs = self.t_.gs;
        let clos = max(15.0, a.tas - or(c.speed, 0.0));
        let y_gs = c.deck + a.p.rest_h + m::tan(gs) * max(0.0, r);
        let y_des = min(y_gs, pat_h + 10.0);
        let dirty = a.surf.flap > 0.85 && a.gear > 0.95;
        // lateral and vertical errors, relative velocity in deck axes
        let co = m::cos(c.yaw);
        let si = m::sin(c.yaw);
        let rvx = a.vel.x - or(c.vx, 0.0);
        let rvz = a.vel.z - or(c.vz, 0.0);
        let vlat = rvx * co - rvz * si;
        let lat_err = lx - a.land_x;
        let h_err = a.pos.y - y_gs;
        self.lso = Some(Lso { r, lat_err, h_err, aoa: a.alpha / D2R, eas: a.eas });
        // wave-off: out of parameters in close, or the deck is swinging
        if r < 320.0 && r > 15.0 {
            let tol = if r < 120.0 { 1.0 } else { 1.6 };
            if lat_err.abs() > 5.0 * tol
                || h_err.abs() > 5.0 * tol
                || or(c.w, 0.0).abs() > 0.03
                || !dirty
                || a.alpha > 15.0 * D2R
                || a.alpha < 5.0 * D2R
            {
                self.why = format!(
                    "R {} lat {} h {} aoa {} dirty {dirty}",
                    to_fixed(r, 0),
                    to_fixed(lat_err, 1),
                    to_fixed(h_err, 1),
                    to_fixed(a.alpha / D2R, 1)
                );
                self.waveoffs += 1;
                let why = self.why.clone();
                self.set(State::Waveoff, &why);
                return;
            }
        }
        if r < -10.0 && !a.on_ground {
            self.waveoffs += 1;
            self.set(State::Waveoff, "OVERFLEW THE DECK");
            return;
        }
        if r > 60.0 && !a.on_ground && self.ahead_clear(env, 6.0) < 10.0 {
            self.waveoffs += 1;
            self.why = "TERRAIN".into();
            self.pat_flip = true;
            self.set(State::Waveoff, "TERRAIN");
            return;
        }
        if r > 700.0 || lat_err.abs() > 40.0 || herr.abs() > 0.3 {
            if r < 450.0 {
                self.waveoffs += 1;
                let why = format!("NOT LINED UP  lat {} hdg {}°", to_fixed(lat_err, 0), to_fixed(herr / D2R, 0));
                self.set(State::Waveoff, &why);
                return;
            }
            // carrot: a point on the centreline ahead of us, at the glideslope height
            let l = clamp(r * 0.3, 220.0, 500.0);
            let z_c = max(aim_z, lz - l);
            let mut t = world(&c, a.land_x, z_c);
            t.x += or(c.vx, 0.0) * (l / clos);
            t.z += or(c.vz, 0.0) * (l / clos);
            let mut d = Vector3::new(t.x - a.pos.x, 0.0, t.z - a.pos.z).normalize();
            let vy = -m::tan(gs) * clos + 0.2 * (y_des - a.pos.y);
            let gam = m::asin(clamp(vy / max(a.tas, 20.0), -0.2, 0.15));
            d = d.multiply_scalar(m::cos(gam));
            d.y = m::sin(gam);
            self.fd.steer(&mut self.a, d, dt, SteerOpts { gmax: Some(2.5), k: 1.2, ..SteerOpts::default() });
            self.speed_on_final(dt, dirty);
            return;
        }
        // the last 700 m: stick flies the glideslope (vertical speed), throttle holds the AoA, bank holds the lineup
        let vy_des = -m::tan(gs) * clos + 0.25 * (y_gs - a.pos.y);
        let n = m::cos(a.attitude().0) + 0.12 * (vy_des - a.vel.y);
        self.fd.ctl.pitch = self.fd.pitch_for(&mut self.a, n, dt);
        let a = &self.a;
        let roll_cmd = clamp(-lat_err * 0.012 - vlat * 0.05, -0.35, 0.35);
        self.fd.ctl.roll = clamp((roll_cmd - a.attitude().1) * 1.5 - a.w.x * 0.2, -1.0, 1.0);
        self.fd.ctl.yaw = clamp(a.beta * 3.0 + herr * 0.0, -0.6, 0.6);
        self.speed_on_final(dt, dirty);
    }
    /// `vApproach()`: the EAS that gives the approach AoA at this weight, flaps full, gear down.
    fn v_approach(&mut self) -> f64 {
        let k = match self.a.p.kind {
            Kind::Tomcat => crate::tomcat::aero_at(&mut self.a),
            _ => self.a.p.aero,
        };
        // the module's `_cfg` scratch: every field is constant but `stores`
        let cfg = Cfg { flap: 1.0, lef: 0.85, gear: 1.0, brake: 0.0, stab: 0.0, rud: 0.0, stores: self.a.store_drag() };
        let cl = aero_coeffs(&k, self.t_.aoa_app, 0.0, 0.2, &cfg).cl;
        (2.0 * self.a.mass() * 9.0 * m::cos(self.t_.gs) / (1.225 * self.a.p.s * cl)).sqrt()
    }
    /// `speedOnFinal(dt, dirty)`: throttle for speed while configuring, then on-speed by EAS with the AoA as trim.
    fn speed_on_final(&mut self, dt: f64, dirty: bool) {
        let va = self.v_approach();
        let a = &self.a;
        let want = if dirty { va } else { max(va + 12.0, min(a.eas, 112.0) - 4.0) };
        let e = want - a.eas;
        let aerr = if dirty { a.alpha - self.t_.aoa_app } else { 0.0 };
        let ti = clamp(self.thr_i.unwrap_or(0.6) + (e * 0.02 + aerr * 0.6) * dt, 0.05, 0.79);
        self.thr_i = Some(ti);
        self.fd.thr = clamp(ti + e * 0.04 + aerr * 2.5, 0.0, 0.95);
        let thr = self.fd.thr;
        self.fd.set_throttle(&self.a, thr);
        self.vapp = Some(va);
        self.a.brake_cmd = if e < -12.0 && !dirty { 1.0 } else { 0.0 };
    }
    /// `waveoff(dt, env)`: power up, wings level, stop the sink, climb gently on AoA, then up and away.
    fn waveoff(&mut self, dt: f64, env: &dyn PilotEnv) {
        let c = land_frame_ship(env.carrier());
        self.fd.set_throttle(&self.a, 1.0);
        self.fd.thr = 1.0;
        self.thr_i = Some(0.79);
        if !self.a.on_ground && self.ahead_clear(env, 8.0) < 45.0 {
            let d = Fd::dir_hdg(hdg_of(self.a.vel), 0.3);
            self.fly(d, dt, env, FlyOpts { g: Some(4.0), k: 2.0, ab: true, ..FlyOpts::default() });
            self.fd.set_throttle(&self.a, 1.0);
        } else if self.state_t < 6.0 || self.a.eas < 105.0 {
            let a = &self.a;
            let vy_des = if self.state_t < 2.0 { 0.5 } else { 3.0 };
            let mut n = m::cos(a.attitude().0) + 0.1 * (vy_des - a.vel.y);
            if a.alpha > self.t_.aoa_app + 3.0 * D2R {
                n = min(n, a.nz - 0.15);
            }
            self.fd.ctl.roll = self.fd.roll_for(&self.a, 0.0);
            self.fd.ctl.pitch = self.fd.pitch_for(&mut self.a, clamp(n, 0.6, 1.6), dt);
            self.fd.ctl.yaw = clamp(self.a.beta * 3.0, -0.6, 0.6);
        } else {
            let d = Fd::dir_hdg(
                match c {
                    Some(c) => -c.yaw,
                    None => hdg_of(self.a.vel),
                },
                0.12,
            );
            self.fly(d, dt, env, FlyOpts { g: Some(2.5), k: 1.2, ..FlyOpts::default() });
            self.fd.set_throttle(&self.a, 1.0);
        }
        if self.state_t > 4.0 && self.a.flap_sel == 2 && self.a.vel.y > 1.0 {
            self.a.flap_sel = 1;
        }
        if self.a.eas > 100.0 && self.a.flap_sel == 1 && self.state_t > 6.0 {
            self.a.gear_cmd = 0.0;
        }
        if let Some(c) = c
            && self.a.pos.y > c.deck + 60.0
            && self.state_t > 8.0
            && self.a.eas > 105.0
        {
            self.a.flap_sel = 0;
            self.a.gear_cmd = 0.0;
            self.a.hook_cmd = 0.0;
            self.set(State::Rtb, "PATTERN");
            self.wp = 1;
            let aim_z = self.aim_z();
            self.pat_side = Some(self.pattern_side(&c, env, aim_z));
        }
    }

    // ------------------------------------------------------------------ orbit / CAP
    fn orbit(&mut self, dt: f64, env: &dyn PilotEnv, anc: Point, speed: f64) {
        let r = self.t_.cap_r;
        let alt = self.t_.cap_alt;
        let a = &self.a;
        let ang = m::atan2(a.pos.z - anc.z, a.pos.x - anc.x);
        let d = m::hypot2(a.pos.x - anc.x, a.pos.z - anc.z);
        let dir = or(self.orbit_dir, 1.0);
        let lead = if d > r * 1.6 { 0.0 } else { 0.55 };
        let tx = if d > r * 1.6 { anc.x } else { anc.x + m::cos(ang + dir * lead) * r };
        let tz = if d > r * 1.6 { anc.z } else { anc.z + m::sin(ang + dir * lead) * r };
        // the floor: the highest ground under the orbit (looked at again every 2 s; the anchor moves with the carrier)
        if env.has_terrain()
            && match self.orb_f {
                None => true,
                Some(o) => self.t > o.t + 2.0 || m::hypot2(anc.x - o.x, anc.z - o.z) > 150.0,
            }
        {
            let mut h = max(0.0, env.terrain(anc.x, anc.z));
            for k in 0..12 {
                let b = k as f64 * PI / 6.0;
                for rr in [r * 0.6, r, r * 1.3] {
                    h = max(h, env.terrain(anc.x + m::cos(b) * rr, anc.z + m::sin(b) * rr));
                }
            }
            self.orb_f = Some(OrbFloor { t: self.t, x: anc.x, z: anc.z, h });
        }
        let floor = if env.has_terrain() { self.orb_f.unwrap().h } else { 0.0 };
        let d = self.dir_to(tx, max(or(anc.y, 0.0), floor) + alt, tz, 0.3);
        self.fly(d, dt, env, FlyOpts { speed: Some(speed), g: Some(3.5), ..FlyOpts::default() });
    }

    // ------------------------------------------------------------------ per frame
    /// `PL.update(dt, env)`: think, fly, step the airframe; returns its events.
    pub fn update(&mut self, dt: f64, env: &mut dyn PilotEnv) -> Vec<Event> {
        self.t += dt;
        self.state_t += dt;
        self.def_t = Some(or(self.def_t, 0.0) - dt);
        if let Some(dead) = self.a.dead {
            if self.state != State::Dead {
                self.set(State::Dead, dead.as_str());
            }
            return self.step_airframe(0.0, env);
        }
        // think: targets, threats, fuel
        self.think_t = Some(or(self.think_t, 0.0) - dt);
        let airborne = matches!(self.state, State::Climb | State::Cap | State::Fight | State::Patrol);
        if self.think_t.unwrap() <= 0.0 {
            self.think_t = Some(0.25);
            if airborne && truthy(self.t_.radar) {
                let t = self.pick_target(env);
                let tid = t.as_ref().map(|t| t.id);
                if tid != self.tgt {
                    self.tgt = tid;
                    if let Some(t) = t {
                        let d = t.p.distance_to(self.a.pos);
                        self.say(format!("CONTACT {} {} m", t.type_name.as_deref().unwrap_or(""), to_fixed(d, 0)));
                    }
                }
                let th = self.pick_threat(env);
                if let Some(th) = &th {
                    let f = self.a.forward();
                    let t = th.p.sub(self.a.pos);
                    let behind = th.aam || (f.dot(t) / t.length() < 0.5 && t.length() < 550.0);
                    if behind {
                        let def_t = self.def_t.unwrap();
                        if def_t <= 0.0 {
                            self.say((if th.aam { "MISSILE  BREAK" } else { "BREAK" }).into());
                        }
                        self.def_t = Some(max(def_t, 1.2));
                    }
                }
                self.threat = th.map(|t| t.id);
                if (self.tgt.is_some() || self.threat.is_some()) && self.state != State::Climb {
                    self.set(State::Fight, "");
                }
                if self.tgt.is_none() && self.threat.is_none() && self.state == State::Fight {
                    self.set(State::Cap, "");
                }
            }
            let wpn_left = self.t_.weapons.is_empty()
                || match &self.a.stores {
                    Stores::List(s) => s.iter().any(|s| s.on),
                    Stores::Hornet { .. } => panic!("pilot.js: A.stores.some on a store list"),
                }
                || (self.t_.gun.is_some() && self.a.gun > 0.0);
            if truthy(self.t_.bingo) && airborne && self.a.fuel < self.t_.bingo {
                self.tgt = None;
                self.threat = None;
                let why = format!("BINGO {} kg", to_fixed(self.a.fuel, 0));
                self.set(State::Rtb, &why);
            } else if truthy(self.t_.bingo) && airborne && !wpn_left && self.state != State::Climb {
                self.tgt = None;
                self.set(State::Rtb, "WINCHESTER");
            }
        }
        let anc = match self.anchor.or_else(|| env.anchor()) {
            Some(p) => p,
            None => Point { x: self.a.pos.x, y: Some(self.a.pos.y), z: self.a.pos.z },
        };
        match self.state {
            State::Cat => {
                self.fd.ctl.pitch = 0.0;
                self.fd.ctl.roll = 0.0;
                self.fd.ctl.yaw = 0.0;
                // tensioned and waiting for the shooter: idle
                self.run_t = Some(if self.a.cat_clear == Some(false) { 0.0 } else { or(self.run_t, 0.0) + dt });
                self.fd.thr = if self.run_t.unwrap() > 0.6 { 1.0 } else { 0.3 };
                let thr = self.fd.thr;
                self.fd.set_throttle(&self.a, thr);
                if self.a.cat.is_none() {
                    self.set(State::Climb, "");
                }
            }
            State::Climb => {
                if truthy(self.a.gear_cmd) && self.a.vel.y > 1.5 && self.state_t > 1.5 {
                    self.a.gear_cmd = 0.0;
                    self.say("GEAR UP".into());
                }
                if self.a.flap_sel != 0 && self.a.eas > 95.0 && self.state_t > 3.0 {
                    self.a.flap_sel = 0;
                    self.say("FLAPS UP".into());
                }
                let a = &self.a;
                let gam = if self.state_t < 4.0 { 0.16 } else { 0.22 };
                let hdg =
                    if self.state_t < 6.0 { hdg_of(a.vel) } else { m::atan2(anc.x - a.pos.x, -(anc.z - a.pos.z)) };
                let d = Fd::dir_hdg(
                    if self.state_t < 6.0 { hdg } else { hdg_of(a.vel) + clamp(wrap(hdg - hdg_of(a.vel)), -0.6, 0.6) },
                    gam,
                );
                let o = FlyOpts {
                    speed: Some(self.t_.climb_eas),
                    ab: self.state_t < 6.0,
                    g: Some(3.0),
                    ..FlyOpts::default()
                };
                self.fly(d, dt, env, o);
                let floor = if env.has_terrain() { max(0.0, env.terrain(anc.x, anc.z)) } else { 0.0 };
                if self.a.pos.y > max(or(anc.y, 0.0), floor) + self.t_.cap_alt * 0.75 && self.state_t > 6.0 {
                    self.set(State::Cap, "");
                }
            }
            State::Cap | State::Patrol => {
                let cap_eas = self.t_.cap_eas;
                self.orbit(dt, env, anc, cap_eas);
            }
            State::Fight => {
                self.fight(dt, env);
                self.weapons(dt, env);
            }
            State::Strike => match self.strike {
                None => self.set(State::Patrol, ""),
                Some(s) => {
                    let d = self.dir_to(s.x, s.y.unwrap_or(f64::NAN), s.z, 0.8);
                    let o = FlyOpts {
                        speed: Some(self.t_.fight_top),
                        g: Some(self.t_.gmax),
                        guard: m::hypot2(s.x - self.a.pos.x, s.z - self.a.pos.z) > 400.0,
                        ..FlyOpts::default()
                    };
                    self.fly(d, dt, env, o);
                }
            },
            State::Rtb | State::Final => self.recover(dt, env),
            State::Waveoff => self.waveoff(dt, env),
            State::Bolter => {
                self.fd.set_throttle(&self.a, 1.0);
                self.fd.thr = 1.0;
                self.fd.ctl.roll = self.fd.roll_for(&self.a, 0.0);
                self.fd.ctl.pitch = if self.a.on_ground { 0.25 } else { self.fd.pitch_for(&mut self.a, 1.4, dt) };
                if !self.a.on_ground && self.state_t > 1.0 {
                    self.bolters += 1;
                    self.set(State::Waveoff, "BOLTER");
                }
            }
            State::Trapped => {
                self.fd.ctl.pitch = 0.0;
                self.fd.ctl.roll = 0.0;
                self.fd.ctl.yaw = 0.0;
                let t = if self.a.wire.is_some_and(|w| w.held == 0.0) { 0.8 } else { 0.0 };
                self.fd.set_throttle(&self.a, t);
                let b = if self.a.wire.is_some() { 0.0 } else { 1.0 };
                self.fd.ctl.brake_l = b;
                self.fd.ctl.brake_r = b;
                if self.a.wire.is_none() && self.a.on_ground && self.state_t > 1.5 && !self.recovered {
                    self.recovered = true;
                    self.say("RECOVERED".into());
                }
            }
            State::Dead | State::Deck => {}
        }
        let ev = self.step_airframe(dt, env);
        for e in &ev {
            match e.e {
                "catshot" => self.say("CAT SHOT".into()),
                "catend" => {
                    let msg = format!("AIRBORNE  {} KEAS", to_fixed(self.a.eas * 1.944, 0));
                    self.say(msg);
                }
                "trap" => {
                    self.trapped = Some(*e);
                    let why = format!("{} WIRE", e.wire.unwrap());
                    self.set(State::Trapped, &why);
                }
                "touchdown" if matches!(self.state, State::Final | State::Trapped) => {
                    self.td_t = self.t;
                    if self.td.is_none() {
                        self.td = Some((self.a.vel.y, self.a.eas));
                    }
                }
                "overstress" => self.say(format!("OVER-G {}", to_fixed(e.val.unwrap(), 1))),
                "compstall" => self.say("COMPRESSOR STALL".into()),
                _ => {}
            }
        }
        // touched down on the deck with no wire: bolter (power is already coming up)
        if self.state == State::Final
            && self.a.on_ground
            && self.td_t > 0.0
            && self.t - self.td_t > 0.35
            && self.a.wire.is_none()
        {
            self.set(State::Bolter, "");
        }
        if self.state == State::Final && self.a.on_ground {
            self.fd.set_throttle(&self.a, 0.8);
        }
        ev
    }
    /// `A.step(dt, FD.ctl, env)`.
    fn step_airframe(&mut self, dt: f64, env: &dyn PilotEnv) -> Vec<Event> {
        let ctl = self.fd.ctl.clone();
        let a = &mut self.a;
        let mut ev = Vec::new();
        env.with_air(&mut |e| ev = a.step(dt, &ctl, e).to_vec());
        ev
    }
}
