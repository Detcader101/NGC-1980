//! The body's physiology on the tick: the source's rules (soldier.js, ported exactly as `ngc_infantry::soldier`),
//! re-expressed with typed state. Pandolf / ACSM metabolic demand, VO2 on-kinetics (τ 0.4 min up, 0.6 down), the
//! anaerobic reserve (MAOD) and its debt, fatigue, the heart rate (Tanaka-limited), the breath's rate, depth and phase,
//! and the breath hold. It changes sprint endurance, sway and the breath's sound, never the response to an input
//! (SOLDIER.md "Physiology").
//!
//! The rules are the source's expression for expression (with `ngc_core::jsmath`), so the old crate's bench numbers
//! hold on the tick; [`metabolic_demand`] is checked against `ngc_infantry::soldier::metabolic_demand` in the tests.

use crate::data;
use ngc_core::jsmath as m;
use std::f64::consts::{PI, TAU};

/// What the demand depends on.
#[derive(Clone, Copy, Debug)]
pub struct Effort {
    /// Body mass and load (kg).
    pub w: f64,
    pub l: f64,
    /// Speed (m/s) and grade (%).
    pub v: f64,
    pub g: f64,
    /// Terrain factor.
    pub eta: f64,
    pub crouch: bool,
    pub crawl: bool,
    pub sprint: bool,
}

/// The source's `metabolicDemand` (ml O2 / kg / min), typed (soldier.js; `ngc_infantry::soldier::metabolic_demand`).
pub fn metabolic_demand(o: &Effort) -> f64 {
    let (w, l, v, g, eta) = (o.w, o.l, o.v, o.g, o.eta);
    let to_vo2 = |watts: f64| watts / 20.1 * 60.0 / w;
    let stand = 1.5 * w + 2.0 * (w + l) * m::pow(l / w, 2.0);
    if o.crawl {
        return to_vo2(stand) + (12.0 + 60.0 * v) * (1.0 + 0.5 * l / w) * (eta / 1.1);
    }
    let walk_w = stand + eta * (w + l) * (1.5 * v * v + 0.35 * v * g);
    let walk = m::max(to_vo2(stand) * 1.1, to_vo2(walk_w));
    if v < 2.0 {
        return walk + if o.crouch && v > 0.1 { 5.0 } else { 0.0 };
    }
    let speed = v * 60.0;
    let run = (3.5 + 0.2 * speed + 0.9 * speed * m::max(0.0, g / 100.0)) * (w + l) / w
        * (0.85 + 0.15 * eta)
        * (1.0 + 0.15 * m::pow(m::max(0.0, v - 4.0), 2.0));
    if o.sprint {
        return m::max(run, 150.0 * (1.0 + 0.6 * l / w) * (0.85 + 0.15 * eta));
    }
    if v < 2.6 { run_walk_blend(walk, run, v) } else { run }
}

fn run_walk_blend(walk: f64, run: f64, v: f64) -> f64 {
    walk + (run - walk) * ((v - 2.0) / 0.6)
}

/// The physiology's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub mass: f64,
    pub load: f64,
    pub vo2max: f64,
    pub maod: f64,
    pub vo2: f64,
    pub demand: f64,
    /// The anaerobic reserve left (ml/kg), down to -5.
    pub reserve: f64,
    pub fatigue: f64,
    pub hr: f64,
    pub breath_rate: f64,
    pub breath_depth: f64,
    pub breath_phase: f64,
    pub pulse_phase: f64,
    /// The breath held (s), the hold's limit now (s), the gasp after it (s).
    pub holding: bool,
    pub hold_t: f64,
    pub hold_max: f64,
    pub gasp: f64,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            mass: data::BODY_MASS,
            load: data::LOAD,
            vo2max: data::VO2MAX,
            maod: data::MAOD,
            vo2: 8.0,
            demand: 8.0,
            reserve: data::MAOD,
            fatigue: 0.0,
            hr: data::HR_REST,
            breath_rate: 12.0,
            breath_depth: 0.3,
            breath_phase: 0.0,
            pulse_phase: 0.0,
            holding: false,
            hold_t: 0.0,
            hold_max: data::HOLD_MAX,
            gasp: 0.0,
        }
    }
}

/// The source's exact-exponential factors for one tick, computed once.
#[derive(Clone, Copy, Debug)]
pub struct Rates {
    vo2_up: f64,
    vo2_down: f64,
    hr_up: f64,
    hr_down: f64,
    breath: f64,
}

impl Default for Rates {
    fn default() -> Self {
        let dt = data::TICK;
        Self {
            vo2_up: 1.0 - m::exp(-dt / 60.0 / 0.4),
            vo2_down: 1.0 - m::exp(-dt / 60.0 / 0.6),
            hr_up: 1.0 - m::exp(-dt / 6.0),
            hr_down: 1.0 - m::exp(-dt / 18.0),
            breath: 1.0 - m::exp(-dt / 3.0),
        }
    }
}

/// Events of the body for the sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BodyEvent {
    /// A breath turns (in or out), with its depth and rate.
    Breathe {
        inhale: bool,
        depth: f64,
        rate: f64,
    },
    /// The hold starts; it ends (with a gasp when it went past its limit).
    Hold,
    Release {
        gasp: bool,
    },
}

impl Body {
    pub fn exertion(&self) -> f64 {
        ((self.hr - data::HR_REST) / (data::HR_MAX - data::HR_REST)).clamp(0.0, 1.0)
    }
    pub fn debt(&self) -> f64 {
        (1.0 - self.reserve / self.maod).clamp(0.0, 1.0)
    }
    pub fn stamina(&self) -> f64 {
        (self.reserve / self.maod).clamp(0.0, 1.0)
    }
    /// The relative oxygen uptake.
    pub fn rel(&self) -> f64 {
        self.vo2 / self.vo2max
    }

    /// A stance change's cost (the source's: lifting the body's weight, lowering it at 40 %).
    pub fn stance_cost(&mut self, dh: f64) {
        let wl = self.mass + self.load;
        let j = m::max(0.0, dh) * wl * 9.81 / 0.25 + m::max(0.0, -dh) * wl * 9.81 * 0.4;
        self.reserve -= j / 20.1 / self.mass;
    }

    /// One tick: the demand from the effort, then uptake, reserve, fatigue, heart, breath, the hold (`want_hold`:
    /// the key held and the sights up). `extra` is demand on top of the gait (holding a heavy weapon up, ml/kg/min).
    pub fn step(&mut self, r: &Rates, effort: &Effort, extra: f64, want_hold: bool, out: &mut Vec<BodyEvent>) {
        let dt = data::TICK;
        let demand = metabolic_demand(effort) + if self.holding { 1.5 } else { 0.0 } + extra;
        self.demand = demand;
        let vmax_eff = self.vo2max * (1.0 - 0.25 * self.fatigue);
        let debt_ml = self.maod - self.reserve;
        let vtarget = m::min(vmax_eff, demand + m::max(0.0, debt_ml) / 1.2);
        let k = if vtarget > self.vo2 { r.vo2_up } else { r.vo2_down };
        self.vo2 += (vtarget - self.vo2) * k;
        if demand > self.vo2 {
            self.reserve -= (demand - self.vo2) * dt / 60.0;
        } else {
            self.reserve = m::min(self.maod, self.reserve + (self.vo2 - demand) * 0.7 * dt / 60.0);
        }
        self.reserve = m::max(-5.0, self.reserve);
        let rel = self.rel();
        if rel > 0.45 {
            self.fatigue = m::min(1.0, self.fatigue + (rel - 0.45) * dt / 3600.0 * 0.9);
        } else if effort.v < 0.2 {
            self.fatigue = m::max(0.0, self.fatigue - dt / 7200.0 * (0.3 + self.fatigue));
        }
        let hr_rel = 0.55 * rel.clamp(0.0, 1.0) + 0.45 * (demand / self.vo2max).clamp(0.0, 1.0);
        let hr_t = data::HR_REST + (data::HR_MAX - data::HR_REST) * hr_rel * 0.95 + 14.0 * self.debt();
        let k = if hr_t > self.hr { r.hr_up } else { r.hr_down };
        self.hr += (m::min(data::HR_MAX + 10.0, hr_t) - self.hr) * k;
        let br_t = 12.0 + 30.0 * rel * rel + 16.0 * self.debt() + if self.gasp > 0.0 { 10.0 } else { 0.0 };
        self.breath_rate += (br_t - self.breath_rate) * r.breath;
        self.breath_depth += (0.3 + 0.7 * (rel + self.debt() * 0.6).clamp(0.0, 1.0) - self.breath_depth) * r.breath;
        self.hold_max = m::min(data::HOLD_MAX, 8.0 * (1.0 - 0.75 * self.debt()) * (1.0 - 0.5 * rel) + 1.0);
        let want = want_hold && self.gasp <= 0.0;
        if want && !self.holding {
            self.holding = true;
            self.hold_t = 0.0;
            out.push(BodyEvent::Hold);
        }
        if self.holding {
            self.hold_t += dt;
            if !want || self.hold_t > self.hold_max * 1.6 {
                self.holding = false;
                self.gasp = (self.hold_t / self.hold_max).clamp(0.3, 1.6) * 2.0;
                self.reserve -= m::max(0.0, self.hold_t - self.hold_max) * 0.8;
                out.push(BodyEvent::Release { gasp: self.hold_t > self.hold_max });
            }
        } else {
            self.gasp = m::max(0.0, self.gasp - dt);
            let before = self.breath_phase;
            self.breath_phase = (self.breath_phase + TAU * self.breath_rate / 60.0 * dt) % TAU;
            if (before / PI).floor() != (self.breath_phase / PI).floor() {
                out.push(BodyEvent::Breathe {
                    inhale: self.breath_phase < PI,
                    depth: self.breath_depth,
                    rate: self.breath_rate,
                });
            }
        }
        self.pulse_phase = (self.pulse_phase + TAU * self.hr / 60.0 * dt) % TAU;
    }

    /// Held past its limit: how far (0 below the limit).
    pub fn over_hold(&self) -> f64 {
        if self.holding && self.hold_t > self.hold_max { (self.hold_t - self.hold_max) / self.hold_max } else { 0.0 }
    }
}
