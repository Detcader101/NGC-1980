//! The player's own rounds in flight when no war takes them (`NGC_ROUNDS=real` only: a native departure, findings
//! native-app-rounds.md). Engine-free (no engine type in this file), so that a scratch test on Linux can fly the same
//! rounds the program draws.
//!
//! The JS game hands every round the player fires to war.js (`W.proj`); the program does the same with `--war`
//! (war.rs: `Player::fired`). Without the war the crafts' shots went nowhere: the Huey's door gun, rockets and bombs
//! were counted and not drawn, the jets' guns left a spark. On `Scale::Real` this flies them instead, on
//! `ngc_air::rounds` (the published muzzle velocity, drag, the FFAR's motor, standard gravity: the same physics the
//! war flies them on), and ends each where its path this frame meets the ground, the sea or the ALBATROSS's deck:
//! - **the belt**: the M60D's is four ball to one tracer (the brief's figure for the M60 and the M2), so one round in
//!   five is drawn (`Shot::tracer`); ball rounds fly and strike as tracers do, they are only not drawn. The M61A1's
//!   mix is not read; the game fires it as 20 projectiles a second each standing for five rounds (jetplay.js: "20
//!   bursts/s, each 5 rounds"), so each projectile is drawn as the one tracer among its five;
//! - **a tracer burns out** at `rounds::tracer_time` (the M62: 1.82 s, 900 m); a ball with no figure read burns 2 s;
//! - **the rocket** leaves the pod at 34 m/s and its motor burns 1.62 s; then it coasts as a dark body;
//! - **the impact** is where the path met the surface (the segment of each frame walked in 2.5 m samples and the
//!   crossing bisected), with its time of flight and the distance from the muzzle, for the effects, the sound and the
//!   range check.

use ngc_air::rounds::{self, Ball, RoundSpec};
use ngc_core::three::Vector3;

/// Which of the player's weapons fired it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weapon {
    /// The UH-1H's M60D (M80 ball, M62 tracer).
    DoorGun,
    /// The UH-1H's 2.75 in FFAR from the M158 pods.
    Rocket,
    /// A Mk 82 (the Hornet's; the Huey's game bombs).
    Bomb,
    /// The Hornet's or the Tomcat's M61A1 (M56 HEI).
    M61,
}

impl Weapon {
    pub fn ball(self) -> Ball {
        match self {
            Weapon::DoorGun => Ball::M80,
            Weapon::Rocket => Ball::Ffar,
            Weapon::Bomb => Ball::Mk82,
            Weapon::M61 => Ball::M56,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Weapon::DoorGun => "M60D",
            Weapon::Rocket => "FFAR",
            Weapon::Bomb => "Mk 82",
            Weapon::M61 => "M61A1",
        }
    }
    /// One round in this many is a tracer (the belt); 1 for a weapon whose every round is seen (a rocket's motor, a
    /// bomb's body).
    pub fn belt(self) -> u64 {
        match self {
            // the M60D's belt: four ball to one tracer
            Weapon::DoorGun => 5,
            // one M61 projectile stands for five rounds (jetplay.js): the tracer among them
            Weapon::M61 | Weapon::Rocket | Weapon::Bomb => 1,
        }
    }
}

/// How long a tracer burns (s): its figure (`rounds::tracer_time`), or 2 s for a round with none read (the scale
/// findings' rule).
pub fn burn_time(b: Ball) -> f64 {
    rounds::tracer_time(b).unwrap_or(2.0)
}

/// One of the player's rounds in flight.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub id: u64,
    pub weapon: Weapon,
    pub p: Vector3,
    pub v: Vector3,
    /// time since the muzzle (s)
    pub t: f64,
    /// a tracer (drawn), or ball (only flown)
    pub tracer: bool,
    /// where it left the muzzle (or the pod, or the rack)
    pub from: Vector3,
    /// its velocity there
    pub v0: Vector3,
}

impl Shot {
    pub fn spec(&self) -> &'static RoundSpec {
        rounds::spec(self.weapon.ball())
    }
    /// Its motor still burns (a rocket).
    pub fn burning(&self) -> bool {
        self.spec().motor.is_some_and(|m| self.t < m.burn)
    }
    /// It is drawn as a light: a tracer that has not burned out, a rocket under thrust.
    pub fn lit(&self) -> bool {
        match self.weapon {
            Weapon::DoorGun | Weapon::M61 => self.tracer && self.t < burn_time(self.weapon.ball()),
            Weapon::Rocket => self.burning(),
            Weapon::Bomb => false,
        }
    }
}

/// Where a round ended.
#[allow(dead_code)] // (id, tracer, v0: for the range check)
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub id: u64,
    pub weapon: Weapon,
    pub p: Vector3,
    /// its time of flight (s), its speed there (m/s)
    pub t: f64,
    pub speed: f64,
    /// on the sea
    pub wet: bool,
    pub tracer: bool,
    pub from: Vector3,
    pub v0: Vector3,
}

/// What a round can strike: the ground, the sea and the ship's deck under a point.
pub trait Surface {
    /// the highest of the ground, the sea (0) and her deck under (x, z) (main.js `groundY` with `war.deckY`)
    fn floor(&mut self, x: f64, z: f64) -> f64;
    /// the sea there (not her deck)
    fn wet(&mut self, x: f64, z: f64) -> bool;
}

/// The samples along a frame's path (m): what the war walks the jet cannon in (war.js `updateProj`).
pub const SAMPLE: f64 = 2.5;

/// The player's rounds in flight and what they did.
#[derive(Default)]
pub struct Fire {
    pub shots: Vec<Shot>,
    next: u64,
    /// rounds fired by each weapon (the belt's count): door gun, rockets, bombs, M61
    pub fired: [u64; 4],
    /// tracers among them
    pub tracers: [u64; 4],
    /// impacts by weapon, on the sea among them
    pub struck: [u64; 4],
    pub wet: [u64; 4],
    /// rounds that flew their whole life without striking (beyond the map's ground: the open sea is a floor, so these
    /// are only rounds still climbing at the end of their life)
    pub spent: u64,
    /// the frame's impacts (the caller takes them)
    pub impacts: Vec<Impact>,
    /// the most in flight at once
    pub most: usize,
    /// the surface samples asked over the run (the cost)
    pub samples: u64,
}

fn slot(w: Weapon) -> usize {
    match w {
        Weapon::DoorGun => 0,
        Weapon::Rocket => 1,
        Weapon::Bomb => 2,
        Weapon::M61 => 3,
    }
}

impl Fire {
    /// A round leaves the muzzle at `p` with `v` (the craft's own: `rounds::launch` with the platform's velocity).
    pub fn shoot(&mut self, weapon: Weapon, p: Vector3, v: Vector3) -> u64 {
        let k = slot(weapon);
        let n = self.fired[k];
        self.fired[k] += 1;
        // the belt: the first round of each weapon is a tracer, then one in `belt`
        let tracer = n.is_multiple_of(weapon.belt());
        if tracer {
            self.tracers[k] += 1;
        }
        self.next += 1;
        self.shots.push(Shot { id: self.next, weapon, p, v, t: 0.0, tracer, from: p, v0: v });
        self.most = self.most.max(self.shots.len());
        self.next
    }

    /// One frame: every round flown `dt` on its real ballistics; a round whose path this frame met the surface ends
    /// there (into `impacts`); a round past its life (`rounds::life`) is dropped.
    pub fn step(&mut self, dt: f64, surf: &mut dyn Surface) {
        let mut samples = 0u64;
        let mut spent = 0u64;
        let mut impacts = std::mem::take(&mut self.impacts);
        let start = impacts.len();
        self.shots.retain_mut(|s| {
            let spec = rounds::spec(s.weapon.ball());
            let p0 = s.p;
            rounds::step(spec, &mut s.p, &mut s.v, &mut s.t, dt);
            if let Some((at, k)) = strike(p0, s.p, surf, &mut samples) {
                // the time and speed at the crossing, between the frame's ends
                let t = s.t - dt * (1.0 - k);
                let speed = s.v.length();
                impacts.push(Impact {
                    id: s.id,
                    weapon: s.weapon,
                    p: at,
                    t,
                    speed,
                    wet: surf.wet(at.x, at.z),
                    tracer: s.tracer,
                    from: s.from,
                    v0: s.v0,
                });
                return false;
            }
            let alive = s.t < rounds::life(s.weapon.ball());
            if !alive {
                spent += 1;
            }
            alive
        });
        for i in &impacts[start..] {
            let k = slot(i.weapon);
            self.struck[k] += 1;
            if i.wet {
                self.wet[k] += 1;
            }
        }
        self.impacts = impacts;
        self.samples += samples;
        self.spent += spent;
    }

    /// For the report.
    pub fn summary(&self) -> String {
        let w = [Weapon::DoorGun, Weapon::Rocket, Weapon::Bomb, Weapon::M61];
        let mut s = String::from("player rounds (real, no war): ");
        let parts: Vec<String> = w
            .iter()
            .enumerate()
            .filter(|(k, _)| self.fired[*k] > 0)
            .map(|(k, w)| {
                format!(
                    "{} {} fired ({} tracers), {} struck ({} on the sea)",
                    w.name(),
                    self.fired[k],
                    self.tracers[k],
                    self.struck[k],
                    self.wet[k]
                )
            })
            .collect();
        if parts.is_empty() {
            s.push_str("none fired");
        } else {
            s.push_str(&parts.join("; "));
        }
        s.push_str(&format!(
            "; {} in flight now (the most {}), {} spent in the air; {} surface samples\n",
            self.shots.len(),
            self.most,
            self.spent,
            self.samples
        ));
        s
    }
}

/// Where the straight path `a` -> `b` first goes under the surface: the point and its fraction along the path. The
/// path is walked in [`SAMPLE`] steps and the crossing bisected (eight halvings: 1 cm on a 2.5 m step); a path that
/// stays further above the surface at both ends than twice its own length is not walked (no slope here is steeper).
pub fn strike(a: Vector3, b: Vector3, surf: &mut dyn Surface, samples: &mut u64) -> Option<(Vector3, f64)> {
    let len = a.distance_to(b);
    let (fa, fb) = (surf.floor(a.x, a.z), surf.floor(b.x, b.z));
    *samples += 2;
    if a.y - fa > 2.0 * len + 2.0 && b.y - fb > 2.0 * len + 2.0 {
        return None;
    }
    let at = |k: f64| Vector3::lerp_vectors(a, b, k);
    let under = |k: f64, surf: &mut dyn Surface, n: &mut u64| {
        let p = at(k);
        *n += 1;
        p.y < surf.floor(p.x, p.z)
    };
    if a.y < fa {
        // it started under (fired from below a deck's edge, or the frame before ended a hair under): strikes here
        return Some((a, 0.0));
    }
    let n = (len / SAMPLE).ceil().max(1.0) as usize;
    let mut prev = 0.0;
    for i in 1..=n {
        let k = i as f64 / n as f64;
        if under(k, surf, samples) {
            let (mut lo, mut hi) = (prev, k);
            for _ in 0..8 {
                let mid = 0.5 * (lo + hi);
                if under(mid, surf, samples) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let p = at(hi);
            // on the surface there (the bisection leaves it at most 1 cm under)
            let f = surf.floor(p.x, p.z);
            return Some((Vector3::new(p.x, f, p.z), hi));
        }
        prev = k;
    }
    None
}
