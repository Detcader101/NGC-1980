//! Steering with weight: what the driver's hands do between the keys (or the stick) and the road wheels. The vehicle
//! simulation (ngc-ground's `WheeledPlay`, `ArmorPlay`) is not touched: it is handed a steering input, as a racing
//! wheel or a stick would hand it one, and does with it exactly what it does with theirs. No engine types here, so
//! that the model can be run headless (a scratch run on Linux prints its traces).
//!
//! **The wheeled vehicles** (`Wheel`): the input is the steering wheel's position as a fraction of full lock (`u`,
//! -1..1, what `WheeledPlay` multiplies by its `steer_max`).
//! - The hands turn the wheel at a rate in turns per second that depends on the box and the speed: an unassisted box
//!   is heavy at a standstill (the tyres scrub), light once rolling; a power-assisted one is light at both; at speed a
//!   driver turns slower (`hands_half`: the speed at which his hands are down to half). Turns lock to lock make that a
//!   rate in `u`.
//! - A key held asks for the lock that gives `key_lat` of lateral acceleration at this speed (the bicycle model:
//!   `atan(wheelbase * a / v^2)`), full lock at a crawl; held longer than half a second, it asks for up to twice that
//!   over the next second (a determined turn), so that a press is a lane change at 80 km/h and not a roll-over.
//! - The stick (or the pedals) is a position for the wheel: its deflection, with a gentle curve near the centre, times
//!   a lock that narrows with speed as the key's does (a quarter of the full lock at least); the hands still move it.
//! - Let go, the caster of the front wheels brings the wheel back: quick at speed, lazy at walking pace (a stopped
//!   vehicle keeps its wheel where it was left, as a real one does, apart from a slow creep), never instantly.
//!
//! **The tanks** (`Tiller`): the M60A3's steering yoke and the M113A2's two lateral levers are not wheels with caster:
//! the yoke is turned and comes back on its centring spring, the levers are pulled and spring forward when let go. A
//! key pulls at the hands' rate and the lock offered narrows with speed as the game narrows a key's
//! (`steer_floor` / `steer_kmh`, armorplay.js); the tank's own slew follows.
//!
//! `NGC_STEER=js` in the environment gives the JS's steering back (the keys straight to the game, which ramps them
//! itself; the stick straight through).

/// One wheeled vehicle's steering: its box and its driver.
#[derive(Clone, Copy, Debug)]
pub struct WheelSpec {
    pub name: &'static str,
    /// the hand wheel's turns from lock to lock
    pub turns: f64,
    /// the road wheels' full lock (rad): the simulation's `steer_max`
    pub lock: f64,
    /// metres
    pub wheelbase: f64,
    /// the hands' speed (turns of the wheel a second) standing still and rolling
    pub hands_stand: f64,
    pub hands_roll: f64,
    /// the speed (m/s) at which the hands have slowed to half
    pub hands_half: f64,
    /// the lateral acceleration (m/s^2) a held key asks for at speed
    pub key_lat: f64,
    /// the caster's return at speed (fraction of lock a second) and the speed (m/s) at which half of it is there
    pub ret: f64,
    pub ret_v: f64,
}

/// The M151A2: a manual recirculating-ball box, about 24:1 over the road wheels' +-27 deg (`steer_max` 0.47 rad):
/// 3.6 turns lock to lock; heavy dry-steering at a standstill. A light vehicle with a high centre of mass and swing-axle
/// rear: a held key asks for 0.3 g.
pub const M151: WheelSpec = WheelSpec {
    name: "M151A2",
    turns: 3.6,
    lock: 0.47,
    wheelbase: 2.159,
    hands_stand: 0.9,
    hands_roll: 1.8,
    hands_half: 14.0,
    key_lat: 0.30 * 9.81,
    ret: 1.4,
    ret_v: 5.0,
};

/// The M35A2: the power-assisted box (hydraulic assist on the Ross / Sheppard gear), about six turns lock to lock
/// over the road wheels' +-23 deg (`steer_max` 0.40 rad); assisted, so standing is not much heavier than rolling. Tall
/// and heavy: a held key asks for 0.22 g.
pub const M35: WheelSpec = WheelSpec {
    name: "M35A2",
    turns: 6.0,
    lock: 0.40,
    wheelbase: 3.912,
    hands_stand: 1.5,
    hands_roll: 1.8,
    hands_half: 11.0,
    key_lat: 0.22 * 9.81,
    ret: 1.0,
    ret_v: 6.0,
};

/// The steering wheel's state.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wheel {
    /// the wheel's position, a fraction of full lock (+ = right, as the game's `steer`)
    pub u: f64,
    /// what the hands are turning it to this frame
    pub target: f64,
    /// how long the present key has been held (s)
    pub held: f64,
    /// the key held last frame (-1, 0, 1)
    pub key: f64,
}

/// The lock (fraction of full) that gives `lat` of lateral acceleration at `v` m/s.
pub fn offer(s: &WheelSpec, v: f64, lat: f64) -> f64 {
    let v = v.abs().max(1.0);
    ((s.wheelbase * lat / (v * v)).atan() / s.lock).clamp(0.0, 1.0)
}

/// The hands' rate (fraction of lock a second) at `v` m/s.
pub fn hands(s: &WheelSpec, v: f64) -> f64 {
    let v = v.abs();
    let turns =
        (s.hands_stand + (s.hands_roll - s.hands_stand) * (v / 2.0).min(1.0)) / (1.0 + (v / s.hands_half).powi(2));
    turns / (s.turns / 2.0)
}

/// The caster's return (fraction of lock a second) at `v` m/s; a slow creep standing still.
pub fn caster(s: &WheelSpec, v: f64) -> f64 {
    let v2 = v * v;
    (s.ret * v2 / (v2 + s.ret_v * s.ret_v)).max(0.04)
}

impl Wheel {
    /// One frame: `key` -1 (left), 0, 1 (right); `stick` the stick's or the pedals' deflection when they steer.
    /// Answers the wheel's position.
    pub fn step(&mut self, s: &WheelSpec, dt: f64, v: f64, key: f64, stick: Option<f64>) -> f64 {
        if key != 0.0 && key == self.key {
            self.held += dt;
        } else {
            self.held = 0.0;
        }
        self.key = key;
        let hand = hands(s, v);
        let back = caster(s, v);
        let (target, rate) = if key != 0.0 {
            let more = 1.0 + (self.held - 0.5).clamp(0.0, 1.0);
            (key * offer(s, v, s.key_lat * more), hand)
        } else if let Some(x) = stick {
            let curved = x * (0.4 + 0.6 * x * x);
            (curved * (0.25 + 0.75 * offer(s, v, s.key_lat * 1.6)), hand)
        } else {
            (0.0, 0.0)
        };
        self.target = target;
        let d = target - self.u;
        let step = if key == 0.0 && stick.is_none() {
            // let go: the caster alone, its pull falling with the lock left (the self-aligning torque grows with the
            // slip angle), so the wheel eases in rather than snapping to the centre
            back * (self.u.abs() / 0.3 + 0.1).min(1.0) * dt
        } else if self.u * d < 0.0 {
            // towards the centre (a smaller lock, or the other way): the hands and the caster together
            (rate + back) * dt
        } else {
            rate * dt
        };
        self.u += d.clamp(-step, step);
        self.u = self.u.clamp(-1.0, 1.0);
        self.u
    }
}

/// A tank's steering control: the yoke or the laterals.
#[derive(Clone, Copy, Debug)]
pub struct TillerSpec {
    pub name: &'static str,
    /// how fast the hands move it (fraction of full a second) and how fast it springs back
    pub pull: f64,
    pub spring: f64,
    /// the game's narrowing of a key's steer with speed (armorplay.js `steerFloor`, `steerKmh`)
    pub floor: f64,
    pub kmh: f64,
}

/// The M60A3's steering yoke on the CD-850 cross-drive: half a second to full, a quarter back on its spring.
pub const M60: TillerSpec = TillerSpec { name: "M60A3", pull: 2.0, spring: 4.0, floor: 0.35, kmh: 40.0 };
/// The M113A2's lateral levers (the steering brakes of the TX-200): a third of a second to pull full, they spring
/// forward when let go.
pub const M113: TillerSpec = TillerSpec { name: "M113A2", pull: 3.0, spring: 6.0, floor: 0.22, kmh: 30.0 };

#[derive(Clone, Copy, Debug, Default)]
pub struct Tiller {
    pub u: f64,
}

impl Tiller {
    /// One frame at `kmh` (its sign ignored): `key` -1, 0, 1; `stick` an analog deflection (taken as it is, as the
    /// game takes it: the driver means it).
    pub fn step(&mut self, s: &TillerSpec, dt: f64, kmh: f64, key: f64, stick: Option<f64>) -> f64 {
        let lim = (1.0 - kmh.abs() / s.kmh).max(s.floor);
        let (target, rate) = match stick {
            Some(x) if key == 0.0 => (x, s.pull),
            _ if key != 0.0 => (key * lim, s.pull),
            _ => (0.0, s.spring),
        };
        let rate = if self.u * (target - self.u) < 0.0 { rate.max(s.spring) } else { rate };
        self.u += (target - self.u).clamp(-rate * dt, rate * dt);
        self.u
    }
}

/// Whether the native steering is on (`NGC_STEER=js` turns it off).
pub fn native() -> bool {
    std::env::var("NGC_STEER").map_or(true, |v| v != "js")
}

/// A record of the presses for the report: for each press of a steering key, the speed, how long the wheel took to
/// reach what the hands were turning it to, the most lock, and how long it took back to the centre once let go.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    pub presses: Vec<Press>,
    /// the largest roll (deg) and lateral acceleration (g) seen while steering, and whether she went over
    pub max_roll: f64,
    pub max_lat: f64,
    pub over: bool,
    t: f64,
    cur: Option<Press>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Press {
    pub kmh: f64,
    pub at: f64,
    pub to_target: Option<f64>,
    pub peak: f64,
    pub released: Option<f64>,
    pub back: Option<f64>,
}

impl Trace {
    pub fn note(&mut self, dt: f64, kmh: f64, w: &Wheel, roll_deg: f64, lat_g: f64, over: bool) {
        self.t += dt;
        let t = self.t;
        if w.u.abs() > 0.02 || w.key != 0.0 {
            self.max_roll = self.max_roll.max(roll_deg.abs());
            self.max_lat = self.max_lat.max(lat_g.abs());
            self.over |= over;
        }
        if w.key != 0.0 && self.cur.is_none_or(|p| p.released.is_some()) {
            if let Some(p) = self.cur.take() {
                self.presses.push(p);
            }
            self.cur = Some(Press { kmh, at: t, ..Press::default() });
        }
        let Some(p) = &mut self.cur else { return };
        p.peak = p.peak.max(w.u.abs());
        if p.released.is_none() {
            if p.to_target.is_none() && w.key != 0.0 && (w.u - w.target).abs() < 0.02 * w.target.abs().max(0.05) {
                p.to_target = Some(t - p.at);
            }
            if w.key == 0.0 {
                p.released = Some(t - p.at);
            }
        } else if p.back.is_none() && w.u.abs() < 0.01 {
            p.back = Some(t - p.at - p.released.unwrap_or(0.0));
            self.presses.push(*p);
            self.cur = None;
        }
    }

    /// Whether a press has been seen.
    pub fn any(&self) -> bool {
        !self.presses.is_empty() || self.cur.is_some()
    }

    /// The report's lines.
    pub fn lines(&self, name: &str) -> String {
        let f = |v: Option<f64>| v.map_or("-".to_string(), |v| format!("{v:.2} s"));
        let mut out = format!(
            "steer {name}: {} presses; while steering the most roll {:.1} deg, lateral {:.2} g{}\n",
            self.presses.len() + self.cur.is_some() as usize,
            self.max_roll,
            self.max_lat,
            if self.over { ", SHE WENT OVER" } else { ", upright" }
        );
        for p in self.presses.iter().chain(self.cur.iter()).take(12) {
            out += &format!(
                "  press at {:.1} s, {:.0} km/h: to the hands' lock {}, peak {:.0} % of full lock, held {}, back to centre {}\n",
                p.at,
                p.kmh,
                f(p.to_target),
                p.peak * 100.0,
                f(p.released),
                f(p.back)
            );
        }
        out
    }
}
