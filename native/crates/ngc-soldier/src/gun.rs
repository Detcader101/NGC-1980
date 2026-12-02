//! The weapon in his hands, as far as this job needs it: the trigger's cadence and modes, the rounds, a reload that
//! can be cancelled with an honest magazine state, the time to the sights and its precision curve, and Siege's recoil
//! pattern. Everything is read once from the old crate's weapons data (`ngc_infantry::weapons::{definition,
//! recoil_impulse}`) into typed numbers: nothing of JSON on the tick.
//!
//! **A stand-in for job 3.** The real manipulation (malfunctions and immediate action, heat, the tactical reload's
//! stowed magazine going into the inventory, the M203, the M60's barrel) is the old crate's `Weapon` driven by these
//! inputs: job 3 (`soldier3`) replaces [`Gun`]'s handling with it and keeps [`Profile::pattern`].

use crate::data;
use ngc_infantry::weapons;

/// The precision curve by class (Siege Y9S1's designer's notes: "fast = precision gained early, medium = linear, slow
/// = precision gained late").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Fast,
    Linear,
    Slow,
}

impl Curve {
    /// Precision (0 hip .. 1 aimed) at sights' progress `p`.
    pub fn at(self, p: f64) -> f64 {
        match self {
            Curve::Fast => 1.0 - (1.0 - p) * (1.0 - p),
            Curve::Linear => p,
            Curve::Slow => p * p,
        }
    }
}

/// The weapon's class (the data's `cls`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Rifle,
    Mg,
    Pistol,
    Other,
}

/// A fire mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Safe,
    Semi,
    Auto,
}

/// The numbers of one weapon, read once.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub key: &'static str,
    pub class: Class,
    pub mass: f64,
    /// The cyclic rate's interval (s); semi-only weapons: [`data::SEMI_MIN`].
    pub interval: f64,
    pub modes: Vec<Mode>,
    /// Rounds a magazine or belt holds.
    pub cap: u32,
    pub ads_time: f64,
    pub curve: Curve,
    /// The free recoil impulse (N·s) and the data's rise and rise in yaw (rad per N·s of angular velocity).
    pub impulse: f64,
    pub rise: f64,
    pub rise_yaw: f64,
    /// The reload with an empty and with a part-full magazine: its length and, as fractions of it, when the
    /// magazine leaves, when the new one is seated and when the bolt goes home (the data's action keys).
    pub reload_empty: Reload,
    pub reload_tactical: Reload,
    /// The pattern's horizontal family (a fixed sequence per weapon, from its name).
    pub pattern_seed: u32,
    pub bipod: bool,
}

/// A reload's timing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reload {
    pub dur: f64,
    pub out: f64,
    pub seat: f64,
    pub bolt: f64,
}

fn key_frac(action: &serde_json::Value, names: &[&str], default: f64) -> f64 {
    action["keys"]
        .as_array()
        .and_then(|keys| {
            keys.iter().find(|k| k[1].as_str().is_some_and(|s| names.contains(&s))).and_then(|k| k[0].as_f64())
        })
        .unwrap_or(default)
}

fn reload_of(action: &serde_json::Value) -> Option<Reload> {
    let dur = action["dur"].as_f64()?;
    Some(Reload {
        dur,
        out: key_frac(action, &["magRelease", "coverOpen"], 0.1),
        seat: key_frac(action, &["magIn", "beltOn"], 0.75),
        bolt: key_frac(action, &["boltRelease", "slideRelease", "chargeFwd"], 0.9),
    })
}

/// FNV-1a of the name: the pattern's family seed.
fn fnv(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

impl Profile {
    /// The profile of the weapon `key` from the weapons data (`None` when the data has no such weapon).
    pub fn of(key: &'static str) -> Option<Self> {
        // arms1: the weapons this crate defines itself (the M21: not in the old crate's data; arms.rs), and the
        // profile built from a definition so that they are read the same way as the data's
        if let Some(p) = crate::arms::profile(key) {
            return Some(p);
        }
        let d = weapons::definition(key);
        if d.is_null() {
            return None;
        }
        let fit = d["fit"].as_str().unwrap_or("");
        let cap = weapons::data()["FITS"][fit]["cap"].as_f64().unwrap_or(1.0) as u32;
        Self::from_definition(key, d, cap)
    }

    /// The profile of a weapon from its definition in the weapons data's shape (arms1: `of`'s body, unchanged).
    pub fn from_definition(key: &'static str, d: &serde_json::Value, cap: u32) -> Option<Self> {
        let n = |k: &str| d[k].as_f64().unwrap_or(0.0);
        let class = match d["cls"].as_str().unwrap_or("") {
            "rifle" => Class::Rifle,
            "mg" => Class::Mg,
            "pistol" => Class::Pistol,
            _ => Class::Other,
        };
        let modes: Vec<Mode> = d["modes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|m| match m.as_str().unwrap_or("") {
                        "auto" => Mode::Auto,
                        "safe" => Mode::Safe,
                        _ => Mode::Semi,
                    })
                    .collect()
            })
            .unwrap_or_else(|| vec![Mode::Semi]);
        let rpm = n("rpm");
        let ads_time = data::ADS_TIME.iter().find(|(k, _)| *k == key).map_or(n("ads").max(0.2), |(_, t)| *t);
        let curve = match class {
            Class::Pistol => Curve::Fast,
            Class::Mg => Curve::Slow,
            _ => Curve::Linear,
        };
        let acts = &d["actions"];
        let tactical = reload_of(&acts["tactical"]).or_else(|| reload_of(&acts["reload"]));
        let empty = reload_of(&acts["speed"]).or_else(|| reload_of(&acts["reload"]));
        let fallback = Reload { dur: 3.0, out: 0.1, seat: 0.75, bolt: 0.9 };
        Some(Self {
            key,
            class,
            mass: n("mass"),
            interval: if rpm > 0.0 { 60.0 / rpm } else { data::SEMI_MIN },
            modes,
            cap,
            ads_time,
            curve,
            impulse: weapons::recoil_impulse(d, None),
            rise: n("rise"),
            rise_yaw: n("riseYaw"),
            reload_empty: empty.unwrap_or(fallback),
            reload_tactical: tactical.or(empty).unwrap_or(fallback),
            pattern_seed: fnv(key),
            bipod: d["bipod"] == true,
        })
    }

    /// The pattern's steps for shot `n` (0 = the first shot's own kick, which moves the view only after it has left):
    /// (pitch up, yaw left) as multiples of the weapon's base climb. Vertical: builds from 0.8 to 1.2 over the first
    /// five shots and stays; horizontal: a fixed sequence in [-0.6, 1.0] drifting to one side, from the weapon's name
    /// (Siege 2017: patterns "grouped in families", "perfect control over where every bullet goes").
    pub fn pattern(&self, n: u32) -> (f64, f64) {
        let v = 0.8 + 0.1 * n.min(4) as f64;
        let mut h = (self.pattern_seed ^ n.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x85eb_ca6b);
        h ^= h >> 13;
        h = h.wrapping_mul(0xc2b2_ae35);
        h ^= h >> 16;
        let u = h as f64 / u32::MAX as f64; // 0..1
        let side = if self.pattern_seed & 1 == 0 { 1.0 } else { -1.0 };
        (v, side * (u * 1.6 - 0.6))
    }
}

/// A reload in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reloading {
    pub t: f64,
    pub plan: Reload,
    pub out_done: bool,
    pub seat_done: bool,
}

/// The weapon's state.
#[derive(Clone, Debug, PartialEq)]
pub struct Gun {
    pub p: Profile,
    pub mode: usize,
    /// Rounds in the magazine in the weapon (`None`: no magazine in it) and one in the chamber.
    pub mag: Option<u32>,
    pub chambered: bool,
    /// Full magazines (or belts) left (a stand-in for the inventory: job 10).
    pub spare: u32,
    pub cooldown: f64,
    /// The trigger was let go since the last semi-automatic shot.
    pub reset: bool,
    pub reloading: Option<Reloading>,
    /// Shots in the current string (the pattern's index) and the time since the last.
    pub string: u32,
    pub since_shot: f64,
}

/// What the weapon did this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GunEvent {
    Shot { string: u32 },
    Click,
    ReloadStart { dur: f64 },
    MagOut,
    MagIn,
    ReloadDone,
    ReloadCancel { mag_in: bool },
    Mode(Mode),
}

impl Gun {
    pub fn new(p: Profile) -> Self {
        let mode = p.modes.iter().position(|m| *m != Mode::Safe).unwrap_or(0);
        let cap = p.cap;
        Self {
            p,
            mode,
            mag: Some(cap),
            chambered: true,
            spare: 6,
            cooldown: 0.0,
            reset: true,
            reloading: None,
            string: 0,
            since_shot: 1e9,
        }
    }
    pub fn mode(&self) -> Mode {
        self.p.modes[self.mode]
    }
    pub fn rounds(&self) -> u32 {
        self.mag.unwrap_or(0) + self.chambered as u32
    }
    /// The next mode (skips nothing: safe is a mode as on the real selector).
    pub fn cycle(&mut self, out: &mut Vec<GunEvent>) {
        self.mode = (self.mode + 1) % self.p.modes.len();
        out.push(GunEvent::Mode(self.mode()));
    }
    /// Starts a reload if there is one to make.
    pub fn start_reload(&mut self, out: &mut Vec<GunEvent>) -> bool {
        if self.reloading.is_some() || self.spare == 0 || self.mag == Some(self.p.cap) {
            return false;
        }
        let plan = if self.rounds() == 0 { self.p.reload_empty } else { self.p.reload_tactical };
        self.reloading = Some(Reloading { t: 0.0, plan, out_done: false, seat_done: false });
        out.push(GunEvent::ReloadStart { dur: plan.dur });
        true
    }
    /// Stops a reload where it is: the round state stays what the hands have done (a magazine out is out).
    pub fn cancel_reload(&mut self, out: &mut Vec<GunEvent>) {
        if let Some(r) = self.reloading.take() {
            out.push(GunEvent::ReloadCancel { mag_in: self.mag.is_some() || r.seat_done });
        }
    }
    /// One tick: the reload's keys, the cadence; `trigger` held and `ready` (the weapon up, nothing in the way).
    /// Returns whether a round left.
    pub fn step(&mut self, trigger: bool, ready: bool, out: &mut Vec<GunEvent>) -> bool {
        let dt = data::TICK;
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.since_shot += dt;
        if self.since_shot > data::PATTERN_RESET {
            self.string = 0;
        }
        if let Some(mut r) = self.reloading {
            r.t += dt;
            let f = r.t / r.plan.dur;
            if !r.out_done && f >= r.plan.out {
                r.out_done = true;
                self.mag = None;
                out.push(GunEvent::MagOut);
            }
            if !r.seat_done && f >= r.plan.seat {
                r.seat_done = true;
                self.spare -= 1;
                self.mag = Some(self.p.cap);
                out.push(GunEvent::MagIn);
            }
            if f >= r.plan.bolt && !self.chambered {
                if let Some(m) = self.mag.as_mut().filter(|m| **m > 0) {
                    *m -= 1;
                    self.chambered = true;
                }
            }
            if f >= 1.0 {
                self.reloading = None;
                out.push(GunEvent::ReloadDone);
            } else {
                self.reloading = Some(r);
            }
        }
        if !trigger {
            self.reset = true;
            return false;
        }
        let mode = self.mode();
        if !ready || self.reloading.is_some() || self.cooldown > 0.0 || mode == Mode::Safe {
            return false;
        }
        if mode == Mode::Semi && !self.reset {
            return false;
        }
        self.reset = false;
        if !self.chambered {
            self.cooldown = 0.25;
            out.push(GunEvent::Click);
            return false;
        }
        // the round leaves; the next comes from the magazine (closed bolt) or the bolt locks back
        self.chambered = false;
        if let Some(m) = self.mag.as_mut().filter(|m| **m > 0) {
            *m -= 1;
            self.chambered = true;
        }
        self.cooldown = if mode == Mode::Semi { self.p.interval.max(data::SEMI_MIN) } else { self.p.interval };
        out.push(GunEvent::Shot { string: self.string });
        self.string += 1;
        self.since_shot = 0.0;
        true
    }
}
