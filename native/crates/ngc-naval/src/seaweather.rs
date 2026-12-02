//! `game/js/units/naval/seaweather.js`: the weather over a war, an optional, slowly drifting sea state.
//!
//! With drift on, every 3-7 minutes a new target within +-2 states of the chosen one is picked; the sea moves towards
//! it at most one state per 4 minutes and the main direction veers slowly (up to +-25 degrees). `step` returns the
//! state to retune the live sea to ([`crate::seamotion::retune_sea`]) and a message when the rounded state changes.

use crate::seamotion::{Lcg, SEA_STATES, clamp};
use ngc_core::jsmath;
use ngc_core::jsutil::js_num_str;

/// `WEATHER`.
pub struct WeatherTune {
    pub every: [f64; 2],
    pub span: f64,
    pub rate: f64,
    pub veer: f64,
    pub veer_rate: f64,
}
pub const WEATHER: WeatherTune =
    WeatherTune { every: [180.0, 420.0], span: 2.0, rate: 1.0 / 240.0, veer: 0.44, veer_rate: 0.0012 };
const LAST: f64 = (SEA_STATES.len() - 1) as f64;

/// The weather (`createSeaWeather`'s object) with its generator.
#[derive(Clone, Debug, PartialEq)]
pub struct SeaWeather {
    pub base: f64,
    pub cur: f64,
    pub target: f64,
    pub dir0: f64,
    pub dir: f64,
    pub dir_target: f64,
    pub t: f64,
    pub next_t: f64,
    pub drift: bool,
    pub last_shown: f64,
    pub r: Lcg,
}

/// What `W.step` returns when the sea should be retuned.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherChange {
    pub ss: f64,
    pub dir: f64,
    pub msg: Option<String>,
}

impl SeaWeather {
    /// `createSeaWeather(base = 4, dir0 = 0, seed = 7)`.
    pub fn new(base: f64, dir0: f64, seed: f64) -> SeaWeather {
        SeaWeather {
            base,
            cur: base,
            target: base,
            dir0,
            dir: dir0,
            dir_target: dir0,
            t: 0.0,
            next_t: 0.0,
            drift: false,
            last_shown: jsmath::round(base),
            r: Lcg::new(seed),
        }
    }

    fn pick(&mut self) {
        let off = (self.r.draw() + self.r.draw() + self.r.draw() - 1.5) * 1.6; // roughly normal, sd ~0.8
        self.target = clamp(self.base + clamp(off, -WEATHER.span, WEATHER.span), 0.0, LAST);
        self.dir_target = self.dir0 + (self.r.draw() * 2.0 - 1.0) * WEATHER.veer;
        self.next_t = self.t + WEATHER.every[0] + self.r.draw() * (WEATHER.every[1] - WEATHER.every[0]);
    }

    /// `W.set(ss, drift = W.drift)`: the player moved the slider (`None` keeps the drift setting).
    pub fn set(&mut self, ss: f64, drift: Option<bool>) {
        let drift = drift.unwrap_or(self.drift);
        let v = clamp(ss, 0.0, LAST);
        self.base = v;
        self.cur = v;
        self.target = v;
        self.drift = drift;
        self.last_shown = jsmath::round(self.cur);
        self.next_t = self.t + WEATHER.every[0];
    }

    /// `W.step(dt)`: `None`, or the state to retune to (and a message for the feed).
    pub fn step(&mut self, dt: f64) -> Option<WeatherChange> {
        self.t += dt;
        if !self.drift {
            return None;
        }
        if self.t >= self.next_t {
            self.pick();
        }
        let was = self.cur;
        let was_dir = self.dir;
        self.cur += clamp(self.target - self.cur, -WEATHER.rate * dt, WEATHER.rate * dt);
        self.dir += clamp(self.dir_target - self.dir, -WEATHER.veer_rate * dt, WEATHER.veer_rate * dt);
        if (self.cur - was).abs() < 1e-9 && (self.dir - was_dir).abs() < 1e-9 {
            return None;
        }
        let shown = jsmath::round(self.cur);
        let mut out = WeatherChange { ss: self.cur, dir: self.dir, msg: None };
        if shown != self.last_shown {
            out.msg = Some(format!(
                "WEATHER: THE SEA IS {}  -  SEA STATE {} {}",
                if shown > self.last_shown { "GETTING UP" } else { "EASING" },
                js_num_str(shown),
                SEA_STATES[shown as usize].name
            ));
            self.last_shown = shown;
        }
        Some(out)
    }
}
