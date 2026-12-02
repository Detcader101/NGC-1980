//! sim/strike.js: SIM MODE's AI Hornet strike wing (`createStrikeWing`). With no player in the sim, a CPU pilot flies
//! the player's F/A-18A: the HORNET flight model ([`ngc_air::jet::create_jet_sim`]) under the escorts' AI pilot
//! ([`ngc_air::pilot::Pilot`] with [`wingman_params`]`("HORNET")`), launched off the ALBATROSS, a run in at height to
//! the IP, a dive steered by the CCIP solution, the stick released as war.js's `W.dropBomb`, the pull-out, round again
//! for the second stick, home. A Hornet comes from the fleet's reserve (fleet.js 'jet', bought with materiel when
//! there is none); one that comes home goes back, one that is lost is written off.
//!
//! The wing owns its jets ([`StrikeJet`]: the JS's unit `u`, its pilot `u.ai` holding the airframe `u.sim`). The air
//! war (airwar.js) flies them between the wing's calls (`AW.update` steps `u.ai`), and the war writes `u.dying` / `u.hp`
//! when they are hit; the deck's queue calls back [`StrikeWing::on_airborne`] / [`StrikeWing::on_cancel`]. Everything
//! the wing reads of the war or asks of it is [`StrikeWar`]. No dice are drawn here.

use ngc_air::airframe::Airframe;
use ngc_air::jet::create_jet_sim;
use ngc_air::pilot::{Pilot, PilotOpts, Point, State, wingman_params};
use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sin};
use ngc_core::three::Vector3;

use crate::fleet::Fleet;
use crate::war::{CARRIER_DECK, Target};

/// `STRIKE`.
pub struct StrikeTune {
    pub max: usize,
    pub bombs: f64,
    pub ip_alt: f64,
    pub dive_r: f64,
    pub release_miss: f64,
    pub hp: f64,
    pub r: f64,
    pub recover_r: f64,
    pub turn: f64,
}
pub const STRIKE: StrikeTune = StrikeTune {
    max: 2,
    bombs: 4.0,
    ip_alt: 230.0,
    dive_r: 1400.0,
    release_miss: 11.0,
    hp: 4.0,
    r: 4.5,
    recover_r: 750.0,
    turn: 25.0,
};

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
/// `x || 1` for a number.
#[inline]
fn or1(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 1.0 } else { x }
}

/// The ALBATROSS as the wing reads her (`W.carrier`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrikeCarrier {
    pub p: Vector3,
    pub yaw: f64,
    /// `c.sinking !== undefined`
    pub sinking: bool,
}

/// A target as the wing reads it: a war.js structure (`{ x, y, z, h, dead, kind, side, I }`) or a ship (`t.dims`:
/// `{ p, v, dead, gone, sinking }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TgtView {
    /// `t.dims`: a ship (x, y, z are `t.p`, `v` her velocity).
    pub ship: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// A structure's `h` (0 when it has none: `t.h || 1`).
    pub h: f64,
    pub v: Vector3,
    pub dead: bool,
    pub gone: bool,
    /// `t.sinking !== undefined`
    pub sinking: bool,
    pub side: u8,
    /// `t.kind === 'aa'`
    pub aa: bool,
}

/// What the strike wing reads of the war and asks of it.
pub trait StrikeWar {
    /// `W.carrier` (None: no ALBATROSS), sinking or not.
    fn carrier(&self) -> Option<StrikeCarrier>;
    /// `terrainH(x, z)` (the wing's ground is `max(terrainH, 0)`).
    fn terrain_h(&self, x: f64, z: f64) -> f64;
    /// The target as it is now (None: `!t`).
    fn target(&self, t: Target) -> Option<TgtView>;
    /// `I.structs` of island `isl`, in order.
    fn island_structs(&self, isl: usize) -> Vec<TgtView>;
    /// `W.dropBomb(p, v)`.
    fn drop_bomb(&mut self, p: Vector3, v: Vector3);
    /// `feed(text)`.
    fn feed(&mut self, msg: &str);
    /// `W.P.mat` (the store `fleet.buy('jet', W.P)` pays from).
    fn store_mat(&mut self) -> &mut f64;
    /// `W.air && W.air.deckLaunch && W.deck`: the deck's queue takes the jet.
    fn deck_ops(&self) -> bool;
    /// `W.air.deckLaunch(u, { what, onAirborne, onCancel })`: the jet `name` (in [`StrikeWing::jets`]) to the queue;
    /// the deck calls back [`StrikeWing::on_airborne`] / [`StrikeWing::on_cancel`].
    fn deck_launch(&mut self, name: &str, what: &str, jet: &mut StrikeJet);
    /// `scene.add(mesh); W.units.push(u)`: the jet spawned in the air joins the war.
    fn add_unit(&mut self, name: &str);
}

/// `u.phase`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Deck,
    Ingress,
    Dive,
    Reattack,
    Home,
}
impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Deck => "deck",
            Phase::Ingress => "ingress",
            Phase::Dive => "dive",
            Phase::Reattack => "reattack",
            Phase::Home => "home",
        }
    }
    pub fn parse(s: &str) -> Phase {
        match s {
            "deck" => Phase::Deck,
            "ingress" => Phase::Ingress,
            "dive" => Phase::Dive,
            "reattack" => Phase::Reattack,
            "home" => Phase::Home,
            _ => panic!("strike phase {s}"),
        }
    }
}

/// `u.ip`: the initial point, fixed for one run in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ip {
    pub x: f64,
    pub z: f64,
    pub in_: bool,
}

/// A Hornet of the wing (the JS's unit `u`; `u.sim` is `ai.a`, `u.p` / `u.v` its position and velocity).
#[derive(Clone, Debug)]
pub struct StrikeJet {
    pub name: String,
    pub ai: Pilot,
    pub hp: f64,
    pub hp_max: f64,
    pub r: f64,
    pub tgt: Target,
    pub why: String,
    pub phase: Phase,
    pub bombs: f64,
    pub aim: Vector3,
    pub t: f64,
    pub released: f64,
    pub ip: Option<Ip>,
    pub dive_t: Option<f64>,
    pub off: Option<f64>,
    pub along: Option<f64>,
    pub last_tgt: Option<Target>,
    pub rel_t: Option<f64>,
    pub counted: bool,
    pub dead: bool,
    pub dying: bool,
    /// `u.recovered`: undefined, true or false
    pub recovered: Option<bool>,
}
impl StrikeJet {
    pub fn sim(&self) -> &Airframe {
        &self.ai.a
    }
}

/// `SW.stats`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StrikeStats {
    pub sorties: f64,
    pub bombs: f64,
    pub lost: f64,
    pub recovered: f64,
    pub kills_aa: f64,
    pub kills_building: f64,
    pub kills_ship: f64,
    pub dmg_ship: f64,
}

/// The strike wing (`SW`).
#[derive(Clone, Debug)]
pub struct StrikeWing {
    pub jets: Vec<StrikeJet>,
    pub stats: StrikeStats,
    pub turn_t: f64,
    pub modex: f64,
}

impl Default for StrikeWing {
    fn default() -> Self {
        Self::new()
    }
}

/// `tpos(t, out)`: where to aim on the target.
fn tpos(t: &TgtView) -> Vector3 {
    if t.ship {
        Vector3::new(t.x, CARRIER_DECK * 0.6 + t.y, t.z)
    } else {
        Vector3::new(t.x, t.y + min(2.0, or1(t.h)), t.z)
    }
}
/// `gone(t)`.
fn gone(t: Option<TgtView>) -> bool {
    match t {
        None => true,
        Some(t) => t.dead || t.gone || (t.ship && t.sinking),
    }
}
/// `ground(x, z)`.
fn ground(w: &dyn StrikeWar, x: f64, z: f64) -> f64 {
    max(w.terrain_h(x, z), 0.0)
}
/// `env.carrier()` is not null: an ALBATROSS that is not sinking.
fn env_carrier(w: &dyn StrikeWar) -> bool {
    w.carrier().is_some_and(|c| !c.sinking)
}
/// `retarget(u)`: the target went down before we got there: anything else of theirs on that island (a gun first).
fn retarget(u: &mut StrikeJet, w: &dyn StrikeWar) -> bool {
    if let Target::Struct(isl, _) = u.tgt {
        let ss = w.island_structs(isl);
        let k = ss
            .iter()
            .position(|s| !s.dead && s.side == 2 && s.aa)
            .or_else(|| ss.iter().position(|s| !s.dead && s.side == 2));
        if let Some(k) = k {
            u.tgt = Target::Struct(isl, k);
            return true;
        }
    }
    false
}
/// `home(u, why)`.
fn home(u: &mut StrikeJet, w: &dyn StrikeWar, why: &str) {
    u.phase = Phase::Home;
    u.ai.t_.radar = 0.0;
    if env_carrier(w) {
        let c = w.carrier().unwrap();
        u.ai.anchor = Some(Point { x: c.p.x, y: Some(0.0), z: c.p.z });
    }
    u.ai.set(State::Climb, why);
}
/// `predictImpact(A, ty, out)`: the bomb's fall (war.js: gravity 9, no drag) from the jet's state now; (impact, fall).
fn predict_impact(a: &Airframe, ty: f64) -> (Vector3, f64) {
    let y0 = a.pos.y - ty;
    let vy = a.vel.y;
    let t = (vy + max(0.0, vy * vy + 18.0 * y0).sqrt()) / 9.0;
    (Vector3::new(a.pos.x + a.vel.x * t, ty, a.pos.z + a.vel.z * t), t)
}

impl StrikeWing {
    /// `createStrikeWing(...)`.
    pub fn new() -> StrikeWing {
        StrikeWing { jets: Vec::new(), stats: StrikeStats::default(), turn_t: 0.0, modex: 300.0 }
    }
    /// `SW.out()`: Hornets airborne (or on the deck for a strike).
    pub fn out(&self) -> usize {
        self.jets.len()
    }

    /// `SW.launch(target, why)`: '' or the reason.
    pub fn launch(&mut self, target: Target, why: &str, w: &mut dyn StrikeWar, fleet: Option<&mut Fleet>) -> String {
        let c = match w.carrier() {
            Some(c) if !c.sinking => c,
            _ => return "NO DECK".into(),
        };
        if self.jets.len() >= STRIKE.max {
            return "TWO HORNETS ALREADY UP".into();
        }
        if self.turn_t > 0.0 {
            return "DECK TURNING THE LAST ONE ROUND".into();
        }
        if let Some(fleet) = fleet
            && !fleet.take("jet")
        {
            let r = fleet.buy("jet", w.store_mat());
            if !r.is_empty() {
                return r;
            }
            fleet.take("jet");
        }
        self.modex += 1.0;
        let name = format!("RAIDER {}", ngc_core::jsutil::js_num_str(self.modex));
        let a = create_jet_sim(9.0);
        let mut p = Pilot::new(
            a,
            PilotOpts {
                params: Some(wingman_params("HORNET")),
                side: Some(1),
                name: Some(name.clone()),
                ..Default::default()
            },
        );
        // (ngc/bugsweep) DECK OPS: off cat 1 through the launch queue, not spawned in the air
        p.a.reset(c.p.x, CARRIER_DECK + c.p.y, c.p.z, c.yaw, true, false, 0.0, 0.0);
        p.anchor = Some(Point { x: c.p.x, y: Some(0.0), z: c.p.z });
        // (the mesh: the renderer's)
        let u = StrikeJet {
            name: name.clone(),
            ai: p,
            hp: STRIKE.hp,
            hp_max: STRIKE.hp,
            r: STRIKE.r,
            tgt: target,
            why: why.into(),
            phase: Phase::Deck,
            bombs: STRIKE.bombs,
            aim: Vector3::ZERO,
            t: 0.0,
            released: 0.0,
            ip: None,
            dive_t: None,
            off: None,
            along: None,
            last_tgt: None,
            rel_t: None,
            counted: false,
            dead: false,
            dying: false,
            recovered: None,
        };
        self.jets.push(u);
        self.stats.sorties += 1.0;
        self.turn_t = STRIKE.turn;
        let u = self.jets.last_mut().unwrap();
        if w.deck_ops() {
            w.deck_launch(&name, &format!("STRIKE {why}"), u);
        } else {
            let a = &mut u.ai.a;
            a.reset(c.p.x, CARRIER_DECK + c.p.y, c.p.z, c.yaw, true, true, 95.0, 60.0);
            for e in &mut a.eng {
                e.n = 0.95;
            }
            u.ai.spawn_air(State::Climb);
            u.phase = Phase::Ingress;
            w.add_unit(&name);
        }
        String::new()
    }

    /// The deck's `onAirborne` for the jet `name`: off the bow, on the way in.
    pub fn on_airborne(&mut self, name: &str, w: &mut dyn StrikeWar) {
        let Some(u) = self.jets.iter_mut().find(|u| u.name == name) else { return };
        u.phase = Phase::Ingress;
        u.ai.set(State::Climb, "");
        w.feed(&format!("{} OFF THE ALBATROSS  -  STRIKE {}", u.name, u.why));
    }
    /// The deck's `onCancel` for the jet `name`.
    pub fn on_cancel(&mut self, name: &str) {
        if let Some(u) = self.jets.iter_mut().find(|u| u.name == name) {
            u.dead = true;
        }
    }

    /// `SW.update(dt)`: every frame, after war.update.
    pub fn update(&mut self, dt: f64, w: &mut dyn StrikeWar, mut fleet: Option<&mut Fleet>) {
        self.turn_t -= dt;
        let mut i = self.jets.len();
        while i > 0 {
            i -= 1;
            let u = &mut self.jets[i];
            u.t += dt;
            if u.dead || u.dying || u.ai.a.dead.is_some() {
                let u = self.jets.remove(i);
                if u.recovered == Some(true) {
                    continue;
                }
                if u.ai.recovered && !u.dying && u.ai.a.dead.is_none() {
                    // (trapped by the pilot's own pattern: airwar.js stows it)
                    self.stats.recovered += 1.0;
                    if let Some(f) = fleet.as_deref_mut() {
                        f.give("jet", 1.0);
                    }
                    continue;
                }
                self.stats.lost += 1.0;
                if let Some(f) = fleet.as_deref_mut() {
                    f.lose("jet", "SHOT DOWN");
                }
                continue;
            }
            if u.phase == Phase::Deck {
                continue; // DECK OPS: still on the deck, in the queue
            }
            if u.phase != Phase::Home && gone(w.target(u.tgt)) && !retarget(u, w) {
                home(u, w, "TARGET GONE");
            }
            match u.phase {
                Phase::Ingress => {
                    // to the IP: DIVE_R short of the target on the line in, at height
                    let tv = w.target(u.tgt).unwrap();
                    let t = tpos(&tv);
                    let a = &u.ai.a;
                    let dx = a.pos.x - t.x;
                    let dz = a.pos.z - t.z;
                    let d = or1(hypot2(dx, dz));
                    let ip_y = max(ground(w, t.x, t.z), t.y) + STRIKE.ip_alt;
                    if u.ip.is_none() {
                        // fixed for this run in
                        let k = max(d, STRIKE.dive_r) / d;
                        u.ip = Some(Ip {
                            x: t.x + dx * min(k, STRIKE.dive_r / d),
                            z: t.z + dz * min(k, STRIKE.dive_r / d),
                            in_: false,
                        });
                    }
                    let ip = u.ip.as_mut().unwrap();
                    if !ip.in_ && hypot2(a.pos.x - ip.x, a.pos.z - ip.z) < 260.0 {
                        ip.in_ = true;
                    }
                    let ip = *ip;
                    // to the IP, then turn in level
                    u.ai.strike = Some(if ip.in_ {
                        Point { x: t.x, y: Some(ip_y), z: t.z }
                    } else {
                        Point { x: ip.x, y: Some(ip_y), z: ip.z }
                    });
                    if u.ai.state != State::Strike && u.ai.state_t > 4.0 {
                        u.ai.set(State::Strike, "");
                    }
                    let a = &u.ai.a;
                    let herr = atan2(
                        sin(atan2(-dx, -dz) - atan2(a.vel.x, a.vel.z)),
                        cos(atan2(-dx, -dz) - atan2(a.vel.x, a.vel.z)),
                    )
                    .abs();
                    if ip.in_
                        && d > STRIKE.dive_r * 0.5
                        && a.pos.y > ip_y - 70.0
                        && u.ai.state == State::Strike
                        && herr < 1.2
                    {
                        // the run in: the CCIP steering below lines it up
                        u.phase = Phase::Dive;
                        u.aim = t;
                        u.dive_t = Some(0.0);
                        u.off = Some(0.0);
                        u.ip = None;
                    } else if ip.in_ && d < STRIKE.dive_r * 0.5 {
                        u.ip = None; // too close to line up: out and in again
                    }
                }
                Phase::Dive => {
                    // CCIP: steer the dive so the bomb's fall ends on the target
                    let dive_t = u.dive_t.unwrap() + dt;
                    u.dive_t = Some(dive_t);
                    let tv = w.target(u.tgt).unwrap();
                    let mut t = tpos(&tv);
                    let (imp, fall) = predict_impact(&u.ai.a, t.y);
                    if tv.ship {
                        // a ship under way: where she will be when the bombs get there
                        t.x += tv.v.x * fall;
                        t.z += tv.v.z * fall;
                    }
                    // the CCIP pipper's error, along the track (+ = the bombs would fall past the target) and across it
                    let a = &u.ai.a;
                    let vh = or1(hypot2(a.vel.x, a.vel.z));
                    let ux = a.vel.x / vh;
                    let uz = a.vel.z / vh;
                    let ex = imp.x - t.x;
                    let ez = imp.z - t.z;
                    let along = ex * ux + ez * uz;
                    let cross = -ex * uz + ez * ux;
                    // fly the velocity vector at the target; a slow integral takes out what the tracking leaves
                    let off = clamp(u.off.unwrap_or(0.0) + cross * dt * 0.6, -60.0, 60.0);
                    u.off = Some(off);
                    {
                        let c = off;
                        u.aim.x = t.x + uz * c;
                        u.aim.z = t.z - ux * c;
                        u.aim.y = t.y;
                    }
                    u.ai.strike = Some(Point { x: u.aim.x, y: Some(u.aim.y), z: u.aim.z });
                    let a = &u.ai.a;
                    // (miss, slant: SW.debug's)
                    let agl = a.pos.y - ground(w, a.pos.x, a.pos.z);
                    let ahead = (t.x - a.pos.x) * a.vel.x + (t.z - a.pos.z) * a.vel.z > 0.0;
                    let crossed = u.along.is_some_and(|al| al < 0.0) && along >= 0.0;
                    u.along = Some(along);
                    if agl < 70.0
                        || (!ahead && dive_t > 2.0)
                        || (along > 0.0 && !crossed && dive_t > 0.5)
                        || dive_t > 25.0
                    {
                        u.along = None;
                        u.ai.anchor = Some(Point { x: t.x, y: Some(0.0), z: t.z });
                        u.phase = Phase::Reattack;
                        u.ai.set(State::Climb, "NO SOLUTION  -  ROUND AGAIN");
                    } else if crossed && cross.abs() < STRIKE.release_miss * 1.4 {
                        u.along = None;
                        // a stick of two on a site, all four on a ship
                        let n = if tv.ship { u.bombs } else { min(2.0, u.bombs) };
                        let mut k = 0.0;
                        while k < n {
                            let a = &u.ai.a;
                            let f = a.forward();
                            w.drop_bomb(
                                Vector3::new(a.pos.x - f.x * k * 4.0, a.pos.y - 1.2, a.pos.z - f.z * k * 4.0),
                                a.vel,
                            );
                            k += 1.0;
                        }
                        u.bombs -= n;
                        u.released += n;
                        self.stats.bombs += n;
                        u.last_tgt = Some(u.tgt);
                        u.rel_t = Some(u.t);
                        if u.bombs > 0.0 && !tv.ship {
                            u.phase = Phase::Reattack;
                            u.ai.anchor = Some(Point { x: t.x, y: Some(0.0), z: t.z });
                            u.ai.set(State::Climb, "OFF TARGET");
                        } else {
                            home(u, w, "BOMBS GONE");
                        }
                    }
                }
                Phase::Reattack => {
                    // round again for the second stick (or the next gun on the island)
                    let a = &u.ai.a;
                    if u.ai.state_t > 10.0 && a.pos.y - ground(w, a.pos.x, a.pos.z) > 150.0 {
                        if gone(w.target(u.tgt)) && !retarget(u, w) {
                            home(u, w, "TARGET GONE");
                        } else {
                            u.phase = Phase::Ingress;
                            u.ai.set(State::Cap, "");
                        }
                    }
                }
                Phase::Home => {
                    let c = match w.carrier() {
                        Some(c) if !c.sinking => c,
                        _ => {
                            if u.t - u.rel_t.unwrap_or(0.0) > 60.0 {
                                u.dead = true;
                                u.recovered = Some(false);
                            }
                            continue;
                        }
                    };
                    u.ai.anchor = Some(Point { x: c.p.x, y: Some(0.0), z: c.p.z });
                    let a = &u.ai.a;
                    if hypot2(a.pos.x - c.p.x, a.pos.z - c.p.z) < STRIKE.recover_r && u.ai.state_t > 8.0 {
                        u.dead = true;
                        u.recovered = Some(true);
                        self.stats.recovered += 1.0;
                        if let Some(f) = fleet.as_deref_mut() {
                            f.give("jet", 1.0);
                        }
                        w.feed(&format!("{} RECOVERED", u.name));
                    }
                }
                Phase::Deck => unreachable!(),
            }
            if let Some(lt) = u.last_tgt {
                let lv = w.target(lt);
                if gone(lv) && !u.counted {
                    u.counted = true;
                    match lv {
                        Some(v) if v.ship => self.stats.kills_ship += 1.0,
                        Some(v) if v.aa => self.stats.kills_aa += 1.0,
                        _ => self.stats.kills_building += 1.0,
                    }
                }
            }
            if u.ai.a.fuel < 250.0 && u.phase != Phase::Home {
                home(u, w, "BINGO");
            }
        }
    }

    /// `SW.reset()`: the modex runs on.
    pub fn reset(&mut self) {
        for u in &mut self.jets {
            u.dead = true;
        }
        self.jets.clear();
        self.turn_t = 0.0;
        self.stats = StrikeStats::default();
    }
}
