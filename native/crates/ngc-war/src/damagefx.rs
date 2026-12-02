//! sim/damagefx.js: visible damage for the units' component damage models: smoke, fire, fuel vapour, hydraulic mist,
//! oil smoke, coolant steam and sparks trailing from a damaged part. The emitters' state, the DICE (the JS draws them for
//! every particle even headless: SIM MODE's fx takes every call; a fire's flame and smoke puffs are drawn only when the
//! dice before them say so, so the count follows the values) and, with the program's effects (`ngc_fx::Fx`, seventh
//! pass), the particles themselves: `fx.add.spawn` / `fx.mix.spawn` with the JS's arguments one for one.
//!
//! The caller gives the part's WORLD point (the JS applies the root's world matrix to a model-frame point, or reads an
//! Object3D's world position: the caller's `three::Graph`). `ear`: `fx.ear` (None: no listener, every emitter emits;
//! SIM MODE's fx proxy reads as the origin). `scorch` (materials) is the renderer's.

use ngc_core::jsmath::{hypot3, max, min};
use ngc_fx::{Fx, Motion};

use crate::dice::Dice;
use crate::runaway::squadai::OrdMap;

/// m from the listener beyond which nothing is emitted
pub const FAR: f64 = 2500.0;

/// The kinds of damage that show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Smoke,
    Oil,
    Fuel,
    Hyd,
    Steam,
    Fire,
    Sparks,
}
/// A puff kind's numbers (`KIND[kind]`): the colour's range, life, start / end size, alpha, gravity, drag, wind.
#[derive(Clone, Copy, Debug)]
struct Puff {
    col: (f64, f64),
    life: (f64, f64),
    s0: f64,
    s1: f64,
    a: f64,
    grav: f64,
    drag: f64,
    wind: f64,
}
impl Kind {
    pub fn parse(s: &str) -> Kind {
        match s {
            "oil" => Kind::Oil,
            "fuel" => Kind::Fuel,
            "hyd" => Kind::Hyd,
            "steam" => Kind::Steam,
            "fire" => Kind::Fire,
            "sparks" => Kind::Sparks,
            _ => Kind::Smoke,
        }
    }
    /// particles per second at k = 1
    fn rate(self) -> f64 {
        match self {
            Kind::Fire => 34.0,
            Kind::Sparks => 20.0,
            Kind::Smoke => 16.0,
            Kind::Oil => 14.0,
            Kind::Fuel => 26.0,
            Kind::Hyd => 16.0,
            Kind::Steam => 18.0,
        }
    }
    /// `KIND[kind]` of the puffs (smoke, oil, fuel vapour, hydraulic mist, steam)
    fn puff(self) -> Puff {
        let p = |col, life, s0, s1, a, grav, drag, wind| Puff { col, life, s0, s1, a, grav, drag, wind };
        match self {
            Kind::Oil => p((0.16, 0.22), (1.4, 2.6), 0.4, 2.0, 0.42, -0.25, 1.1, 0.7),
            Kind::Fuel => p((0.82, 0.92), (1.0, 2.0), 0.35, 2.4, 0.35, 0.0, 1.4, 0.5),
            Kind::Hyd => p((0.7, 0.8), (0.8, 1.6), 0.25, 1.4, 0.3, 0.4, 1.4, 0.5),
            Kind::Steam => p((0.88, 0.96), (0.9, 1.8), 0.3, 2.0, 0.4, -0.9, 1.2, 0.9),
            _ => p((0.12, 0.24), (2.2, 4.0), 0.7, 3.2, 0.42, -0.35, 0.9, 0.8),
        }
    }
    /// `K.col()` from its die
    fn col(self, g: f64) -> [f64; 3] {
        match self {
            Kind::Oil => [g, g, g * 1.15],
            Kind::Fuel => [g, g, g * 1.02],
            Kind::Hyd => [g * 1.02, g, g * 0.85],
            _ => [g, g, g],
        }
    }
    /// `INHERIT[kind]`: how much of the vehicle's velocity a particle keeps at birth
    fn inherit(self) -> f64 {
        match self {
            Kind::Fire => 0.9,
            Kind::Sparks => 0.8,
            Kind::Fuel => 0.75,
            Kind::Hyd => 0.6,
            Kind::Smoke => 0.45,
            Kind::Oil => 0.5,
            Kind::Steam => 0.3,
        }
    }
}

/// `rnd(a, b)`
fn rnd(d: &mut dyn Dice, a: f64, b: f64) -> f64 {
    a + d.random() * (b - a)
}

/// An emitter's state: its last world point and the particles owed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emitter {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub acc: f64,
}

/// `createDamageFx(fx, root, { scale })` (with an fx: `None` fx is the JS's no-op).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DamageFx {
    pub scale: f64,
    /// the emitters by id (a JS Map: insertion order)
    pub st: OrdMap<String, Emitter>,
    /// `V.count`: particles spawned so far
    pub count: f64,
}

impl DamageFx {
    pub fn new(scale: f64) -> DamageFx {
        DamageFx { scale, st: OrdMap::default(), count: 0.0 }
    }
    /// `V.emit(id, at, kind, k, dt, vel)` at the part's world point `w`. `fx`: the program's effects (None: SIM MODE's
    /// proxy, which takes the calls and keeps nothing: the dice are drawn all the same).
    #[allow(clippy::too_many_arguments)]
    pub fn emit(
        &mut self,
        id: &str,
        w: [f64; 3],
        kind: Kind,
        k: f64,
        dt: f64,
        vel: Option<[f64; 3]>,
        ear: Option<[f64; 3]>,
        mut fx: Option<&mut Fx>,
        dice: &mut dyn Dice,
    ) {
        if k <= 0.0 || dt <= 0.0 {
            return;
        }
        if let Some(e) = ear {
            let (dx, dy, dz) = (w[0] - e[0], w[1] - e[1], w[2] - e[2]);
            if (dx * dx + dy * dy + dz * dz).sqrt() > FAR * max(1.0, self.scale) {
                self.st.delete(&id.to_string());
                return;
            }
        }
        let key = id.to_string();
        let mut s = match self.st.get(&key) {
            Some(s) => *s,
            None => {
                let s = Emitter { x: w[0], y: w[1], z: w[2], acc: 0.0 };
                self.st.set(key.clone(), s);
                s
            }
        };
        // a jump (respawn, fast-forward, teleport): no streak across the sky
        let sp = vel.map_or(0.0, |v| hypot3(v[0], v[1], v[2]));
        let seg = hypot3(w[0] - s.x, w[1] - s.y, w[2] - s.z);
        if seg > max(30.0, sp * dt * 2.5) {
            s.x = w[0];
            s.y = w[1];
            s.z = w[2];
        }
        let inh = kind.inherit();
        let (vx, vy, vz) = vel.map_or((0.0, 0.0, 0.0), |v| (v[0] * inh, v[1] * inh, v[2] * inh));
        let sc = self.scale;
        s.acc += dt * kind.rate() * min(1.0, k);
        let n = min(40.0, s.acc.floor());
        s.acc -= n;
        let mut i = 0.0;
        while i < n {
            // a particle spawned `age` s ago along the path since the last frame
            let t = (i + dice.random()) / max(1.0, n);
            let age = (1.0 - t) * dt;
            let x = s.x + (w[0] - s.x) * t + vx * age;
            let y = s.y + (w[1] - s.y) * t + vy * age;
            let z = s.z + (w[2] - s.z) * t + vz * age;
            self.count += 1.0;
            // (each spawn's arguments in the JS's order, then the pool's own die when it is full)
            match kind {
                Kind::Fire => {
                    let l = rnd(dice, 0.3, 0.7) - age;
                    if l > 0.05 {
                        let p = [
                            x + rnd(dice, -0.4, 0.4) * sc,
                            y + rnd(dice, -0.2, 0.3) * sc,
                            z + rnd(dice, -0.4, 0.4) * sc,
                        ];
                        let v = [vx + rnd(dice, -0.6, 0.6), vy + rnd(dice, 1.0, 3.0), vz + rnd(dice, -0.6, 0.6)];
                        let g = rnd(dice, 0.42, 0.66);
                        if let Some(f) = fx.as_deref_mut() {
                            let m = Motion { grav: -1.5, drag: 1.0, wind: 0.3, heat: 0.0, hd: 0.0 };
                            f.add.spawn(dice, p, v, l, 1.2 * sc, 0.35 * sc, [1.0, g, 0.12, 0.85], m);
                        }
                    }
                    if dice.random() < 0.3 {
                        let d = rnd(dice, 0.05, 0.12);
                        let v = [
                            vx * 0.5 + rnd(dice, -0.4, 0.4),
                            vy * 0.5 + rnd(dice, 2.0, 4.0),
                            vz * 0.5 + rnd(dice, -0.4, 0.4),
                        ];
                        let life = rnd(dice, 3.0, 6.0);
                        if let Some(f) = fx.as_deref_mut() {
                            let m = Motion { grav: -0.3, drag: 0.6, wind: 1.2, heat: 0.0, hd: 0.0 };
                            f.mix.spawn(dice, [x, y + 0.6 * sc, z], v, life, sc, 6.0 * sc, [d, d, d, 0.6], m);
                        }
                    }
                }
                Kind::Sparks => {
                    let v = [vx + rnd(dice, -5.0, 5.0), vy + rnd(dice, 1.0, 6.0), vz + rnd(dice, -5.0, 5.0)];
                    let life = rnd(dice, 0.15, 0.4);
                    let g = rnd(dice, 0.6, 0.85);
                    if let Some(f) = fx.as_deref_mut() {
                        let m = Motion { grav: 14.0, drag: 0.5, wind: 0.0, heat: 0.0, hd: 0.0 };
                        f.add.spawn(dice, [x, y, z], v, life, 0.22 * sc, 0.1 * sc, [1.0, g, 0.3, 1.0], m);
                    }
                }
                _ => {
                    let k0 = kind.puff();
                    let c = kind.col(rnd(dice, k0.col.0, k0.col.1));
                    let p =
                        [x + rnd(dice, -0.2, 0.2) * sc, y + rnd(dice, -0.1, 0.2) * sc, z + rnd(dice, -0.2, 0.2) * sc];
                    let v = [vx + rnd(dice, -0.3, 0.3), vy + rnd(dice, 0.1, 0.6), vz + rnd(dice, -0.3, 0.3)];
                    let life = rnd(dice, k0.life.0, k0.life.1) * (0.6 + 0.4 * k);
                    if let Some(f) = fx.as_deref_mut() {
                        let m = Motion { grav: k0.grav, drag: k0.drag, wind: k0.wind, heat: 0.0, hd: 0.0 };
                        let rgba = [c[0], c[1], c[2], k0.a * (0.5 + 0.5 * k)];
                        f.mix.spawn(dice, p, v, life, k0.s0 * sc, k0.s1 * sc * (0.6 + 0.6 * k), rgba, m);
                    }
                }
            }
            i += 1.0;
        }
        s.x = w[0];
        s.y = w[1];
        s.z = w[2];
        self.st.set(key, s);
    }
    /// `V.stop(id)`: a repaired part (the next streak starts fresh).
    pub fn stop(&mut self, id: &str) {
        self.st.delete(&id.to_string());
    }
}
