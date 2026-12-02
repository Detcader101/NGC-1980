//! units/defence/samfx.js: what a surface-to-air missile looks like in flight. The visual itself (flames, smoke, the
//! burst) is the renderer's; what is ported is what it simulates and the dice it draws, which the war's sequence
//! depends on: the motor's phases, the smoke trail's spacing, the spent booster falling after staging (and the visual
//! staying alive until it lands), every die in the JS order.

use ngc_core::jsmath::{exp, max};
use ngc_core::three::Vector3;

use crate::dice::{Dice, rnd2};

/// One smoke trail kind (`S`): puff spacing (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmokeK {
    pub gap: f64,
}

/// `SAMFX[kind]`: boost / sustain end times, the sustainer's flame, the trails, the burst size, the stages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    pub key: &'static str,
    pub boost: f64,
    pub sustain: f64,
    pub stages: f64,
    pub flame_s: f64,
    pub smoke_b: SmokeK,
    pub smoke_s: SmokeK,
    pub burst: f64,
}

pub static SAMFX: &[Kind] = &[
    Kind {
        key: "sa2",
        boost: 3.0,
        sustain: 13.0,
        stages: 2.0,
        flame_s: 2.6,
        smoke_b: SmokeK { gap: 2.5 },
        smoke_s: SmokeK { gap: 3.0 },
        burst: 2.2,
    },
    Kind {
        key: "hawk",
        boost: 2.2,
        sustain: 9.0,
        stages: 1.0,
        flame_s: 1.8,
        smoke_b: SmokeK { gap: 2.4 },
        smoke_s: SmokeK { gap: 4.0 },
        burst: 1.3,
    },
    Kind {
        key: "talon",
        boost: 1.1,
        sustain: 6.5,
        stages: 2.0,
        flame_s: 0.35,
        smoke_b: SmokeK { gap: 1.2 },
        smoke_s: SmokeK { gap: 2.5 },
        burst: 0.8,
    },
];

/// `SAMFX[kind] || SAMFX.talon`.
pub fn kind(key: &str) -> &'static Kind {
    SAMFX.iter().find(|k| k.key == key).unwrap_or(&SAMFX[2])
}

/// The spent booster, falling.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub p: Vector3,
    pub v: Vector3,
    pub t: f64,
}

/// `createSamVisual(scene, fx, kind, o)`: the state of one visual.
#[derive(Clone, Debug, PartialEq)]
pub struct SamVis {
    pub k: Kind,
    pub age: f64,
    pub last_set: bool,
    pub last_p: Vector3,
    pub smoke_acc: f64,
    /// `staged`: one-stage kinds and rounds without a booster start staged.
    pub staged: bool,
    pub drop: Option<Drop>,
    pub done: bool,
    pub dead: bool,
    /// The booster's offset from the body's origin in the body's frame (staging puts it where it is in the world;
    /// every round the war flies has it at the origin).
    pub booster_at: Vector3,
}

impl SamVis {
    /// `timing`: a host's own `{ boost, sustain }` (sr71play.js); `booster`: whether the round has one to drop.
    pub fn new(kind_key: &str, booster: bool, timing: Option<(f64, f64)>) -> SamVis {
        let mut k = *kind(kind_key);
        if let Some((b, s)) = timing {
            k.boost = b;
            k.sustain = s;
        }
        SamVis {
            k,
            age: 0.0,
            last_set: false,
            last_p: Vector3::default(),
            smoke_acc: 0.0,
            staged: k.stages < 2.0 || !booster,
            drop: None,
            done: false,
            dead: false,
            booster_at: Vector3::default(),
        }
    }

    /// `launch(railTail, dir, groundY)`: the flash, the dust and the booster smoke round the rail.
    pub fn launch(&mut self, fx: bool, d: &mut dyn Dice) {
        if !fx {
            return;
        }
        let n = if self.k.key == "talon" { 10 } else { 34 };
        for _ in 0..n {
            for _ in 0..7 {
                d.random();
            }
        }
        // `for (let i = 0; i < n * 0.6; i++)`
        let mut i = 0.0;
        while i < n as f64 * 0.6 {
            for _ in 0..9 {
                d.random();
            }
            i += 1.0;
        }
    }

    /// `step(p, dir, spd, dt)`: one frame of flight. `ground`: the falling booster's ground.
    pub fn step(
        &mut self,
        p: Vector3,
        dir: Vector3,
        spd: f64,
        dt: f64,
        fx: bool,
        ground: &dyn Fn(f64, f64) -> f64,
        d: &mut dyn Dice,
    ) {
        let k = self.k;
        self.age += dt;
        if !self.last_set {
            self.last_p = p;
            self.last_set = true;
        }
        let boost = self.age < k.boost;
        let sus = !boost && self.age < k.sustain && k.flame_s > 0.0;
        if !boost && !self.staged {
            self.staged = true;
            let wp = p.add(self.booster_at);
            self.drop = Some(Drop { p: wp, v: dir.multiply_scalar(spd * 0.8), t: 0.0 });
            // the tumble (w: rnd x 3) is drawn with or without effects
            rnd2(d, -1.5, 1.5);
            rnd2(d, -0.5, 0.5);
            rnd2(d, -1.5, 1.5);
            if fx {
                for _ in 0..8 {
                    for _ in 0..4 {
                        d.random();
                    }
                }
            }
        }
        // the flames flicker
        if boost {
            d.random();
        }
        if sus {
            d.random();
        }
        if fx {
            let s = if boost {
                Some(k.smoke_b)
            } else if sus {
                Some(k.smoke_s)
            } else {
                None
            };
            if let Some(s) = s {
                let l = self.last_p.distance_to(p);
                self.smoke_acc += l;
                let mut n = 0;
                while self.smoke_acc >= s.gap && n < 30 {
                    self.smoke_acc -= s.gap;
                    n += 1;
                    let _t = 1.0 - self.smoke_acc / max(l, 1e-3);
                    for _ in 0..8 {
                        d.random();
                    }
                }
            } else {
                self.smoke_acc = 0.0;
            }
        }
        self.last_p = p;
        self.step_drop(dt, fx, ground, d);
    }

    /// `end(how, p)`: the round is gone; a falling booster keeps the visual alive.
    pub fn end(&mut self, how: &str, has_p: bool, fx: bool, d: &mut dyn Dice) {
        if fx && has_p && how != "ground" {
            let s = self.k.burst;
            let mut i = 0.0;
            while i < 14.0 * s {
                for _ in 0..7 {
                    d.random();
                }
                i += 1.0;
            }
            let mut i = 0.0;
            while i < 24.0 * s {
                for _ in 0..4 {
                    d.random();
                }
                i += 1.0;
            }
        }
        self.done = true;
        if self.drop.is_none() {
            self.dead = true;
        }
    }

    /// `tick(dt)`: after `end`, the dropped booster keeps falling; false once nothing is left.
    pub fn tick(&mut self, dt: f64, fx: bool, ground: &dyn Fn(f64, f64) -> f64, d: &mut dyn Dice) -> bool {
        self.step_drop(dt, fx, ground, d);
        self.drop.is_some()
    }

    fn step_drop(&mut self, dt: f64, fx: bool, ground: &dyn Fn(f64, f64) -> f64, d: &mut dyn Dice) {
        let Some(dr) = &mut self.drop else { return };
        dr.t += dt;
        dr.v = dr.v.multiply_scalar(exp(-0.25 * dt));
        dr.v.y -= 9.81 * dt;
        dr.p = dr.p.add_scaled_vector(dr.v, dt);
        if fx && dr.t < 2.5 && d.random() < 0.6 {
            rnd2(d, 2.0, 4.0);
        }
        let gy = ground(dr.p.x, dr.p.z);
        if dr.p.y < gy + 0.3 || dr.t > 25.0 {
            if fx && dr.p.y < gy + 2.0 {
                for _ in 0..10 {
                    for _ in 0..4 {
                        d.random();
                    }
                }
            }
            self.drop = None;
            if self.done {
                self.dead = true;
            }
        }
    }
}
