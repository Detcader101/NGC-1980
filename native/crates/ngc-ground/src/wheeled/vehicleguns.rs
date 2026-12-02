//! game/js/units/wheeled/vehicleguns.js: the mounted machine guns on the wheeled vehicles (the M151A2's M60 on its
//! pedestal, the M35A2's M2 .50 on the ring mount) and every round they fire, swept against the ground, the decks,
//! the sea, the trees and the war's units. Expression by expression.
//!
//! `createMountedGun(spec)` is a [`MountedGun`]; `createGunRounds({ scene, war, fx, terrainH, GR, audio })` is
//! [`GunRounds`], its world (`terrainH`, `war.deckY` / `hitTest` / `damage`, `fx.impact`) a [`GunWorld`] (the war's
//! hit is the world's own type: `ngc_war::tick::HitT` in the program). `Math.random` (the dispersion) is a closure.
//! Not here (the renderer's): the tracer line segments' geometry; their end points are [`GunRounds::tracers`]. The
//! audio report (`A.shot({ weapon, dist: 0 })`) is queued in [`GunRounds::shots`] for the program's sound.

use crate::root::ground::GroundHost;
use ngc_core::jsmath;
use ngc_core::jsutil::to_fixed_num;
use std::collections::VecDeque;

/// `GUN.M60` / `GUN.M2`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunSpec {
    pub name: &'static str,
    pub rpm: f64,
    pub v0: f64,
    pub belt: f64,
    pub boxes: f64,
    pub dmg: f64,
    pub disp: f64,
    pub kind: &'static str,
    pub sound: &'static str,
    pub reload: f64,
}
pub const M60: GunSpec = GunSpec {
    name: "M60",
    rpm: 550.0,
    v0: 853.0,
    belt: 100.0,
    boxes: 6.0,
    dmg: 0.38,
    disp: 0.0035,
    kind: "rifle",
    sound: "M60",
    reload: 4.5,
};
pub const M2: GunSpec = GunSpec {
    name: "M2 .50",
    rpm: 500.0,
    v0: 890.0,
    belt: 100.0,
    boxes: 4.0,
    dmg: 1.1,
    disp: 0.0028,
    kind: "hmg",
    sound: "M2",
    reload: 6.0,
};
const G: f64 = 9.81;

/// `gauss()`: three dice.
fn gauss(rnd: &mut dyn FnMut() -> f64) -> f64 {
    let a = rnd();
    let b = rnd();
    let c = rnd();
    (a + b + c - 1.5) * 1.15
}

/// `createMountedGun(spec)`.
#[derive(Clone, Debug, PartialEq)]
pub struct MountedGun {
    pub spec: GunSpec,
    pub belt: f64,
    pub boxes: f64,
    pub cd: f64,
    pub reload_t: f64,
    pub fired: f64,
    pub heat: f64,
    pub n: f64,
    pub flash: f64,
}
impl MountedGun {
    pub fn new(spec: GunSpec) -> MountedGun {
        MountedGun {
            spec,
            belt: spec.belt,
            boxes: spec.boxes - 1.0,
            cd: 0.0,
            reload_t: 0.0,
            fired: 0.0,
            heat: 0.0,
            n: 0.0,
            flash: 0.0,
        }
    }
    /// `g.reload()`.
    pub fn reload(&mut self) -> bool {
        if self.reload_t > 0.0 || self.boxes <= 0.0 || self.belt == self.spec.belt {
            return false;
        }
        self.reload_t = self.spec.reload;
        true
    }
    /// `g.resupply()`.
    pub fn resupply(&mut self) {
        self.belt = self.spec.belt;
        self.boxes = self.spec.boxes - 1.0;
        self.reload_t = 0.0;
    }
    /// `g.update(dt, trigger, muz, dir, carrier, rounds)`: the rounds fired this frame.
    pub fn update(
        &mut self,
        dt: f64,
        trigger: bool,
        muz: &[f64; 3],
        dir: &[f64; 3],
        carrier: &[f64; 3],
        rounds: &mut GunRounds,
        rnd: &mut dyn FnMut() -> f64,
    ) -> u32 {
        let spec = self.spec;
        self.cd -= dt;
        self.flash = jsmath::max(0.0, self.flash - dt);
        self.heat = jsmath::max(0.0, self.heat - dt * 0.02);
        if self.reload_t > 0.0 {
            self.reload_t -= dt;
            if self.reload_t <= 0.0 {
                self.boxes -= 1.0;
                self.belt = spec.belt;
            }
            return 0;
        }
        if !trigger {
            self.cd = jsmath::max(self.cd, 0.0);
            return 0;
        }
        if self.belt <= 0.0 {
            if self.boxes > 0.0 {
                self.reload();
            }
            return 0;
        }
        let mut n = 0;
        while self.cd <= 0.0 && self.belt > 0.0 {
            self.cd += 60.0 / spec.rpm;
            self.belt -= 1.0;
            self.n += 1.0;
            n += 1;
            self.heat = jsmath::min(1.0, self.heat + 0.004);
            let s = spec.disp * (1.0 + self.heat * 2.0);
            let dx = dir[0] + gauss(rnd) * s;
            let dy = dir[1] + gauss(rnd) * s;
            let dz = dir[2] + gauss(rnd) * s;
            let l = jsmath::hypot3(dx, dy, dz);
            rounds.fire(
                muz,
                dx / l * spec.v0 + carrier[0],
                dy / l * spec.v0 + carrier[1],
                dz / l * spec.v0 + carrier[2],
                spec,
                self.n % 5.0 == 0.0,
            );
        }
        if n > 0 {
            self.flash = 0.06;
            rounds.report(spec, muz);
        }
        n
    }
}

/// A round in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub t: f64,
    pub spec: GunSpec,
    pub tracer: bool,
}
/// An impact in the log (`{ x, y, z, where, hit }`, positions to 0.1 m).
#[derive(Clone, Debug, PartialEq)]
pub struct Impact {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub where_: &'static str,
    pub hit: Option<String>,
}

/// What the rounds read and hit: the ground, the war (side 1's rounds), the effects.
pub trait GunWorld {
    /// The war's hit (`ngc_war::tick::HitT` in the program).
    type Hit;
    fn terrain_h(&mut self, x: f64, z: f64) -> f64;
    /// `war.deckY(x, z, side)`.
    fn deck_y(&mut self, x: f64, z: f64, side: u8) -> f64;
    /// `war.hitTest(x, y, z, side, rad)`.
    fn hit_test(&mut self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<Self::Hit>;
    /// `war.damage(hit, dmg, side)`.
    fn damage(&mut self, hit: &Self::Hit, dmg: f64, side: u8);
    /// `hit.kind || hit.type || 'unit'` (the log's name for it).
    fn hit_name(&self, hit: &Self::Hit) -> String;
    /// `fx.impact(x, y, z, where)`.
    fn impact(&mut self, _x: f64, _y: f64, _z: f64, _where: &'static str) {}
}

const MAX: usize = 160;

/// `createGunRounds(...)`: every round in flight for every vehicle gun.
#[derive(Clone, Debug, Default)]
pub struct GunRounds {
    pub rounds: Vec<Round>,
    pub hits: u64,
    pub fired: u64,
    /// the last 24 impacts (tests)
    pub log: VecDeque<Impact>,
    /// the tracers' streaks this frame (from where each tracer was 0.03 s ago to where it is)
    pub tracers: Vec<[f64; 6]>,
    /// `A.shot({ weapon: spec.sound, dist: 0 })` calls since the program last drained them
    pub shots: Vec<&'static str>,
}

impl GunRounds {
    pub fn new() -> GunRounds {
        GunRounds::default()
    }
    /// `fire(p, vx, vy, vz, spec, tracer)`.
    pub fn fire(&mut self, p: &[f64; 3], vx: f64, vy: f64, vz: f64, spec: GunSpec, tracer: bool) {
        if self.rounds.len() >= MAX {
            self.rounds.remove(0);
        }
        self.rounds.push(Round { x: p[0], y: p[1], z: p[2], vx, vy, vz, t: 0.0, spec, tracer });
        self.fired += 1;
    }
    /// `report(spec, p)`.
    pub fn report(&mut self, spec: GunSpec, _p: &[f64; 3]) {
        self.shots.push(spec.sound);
    }
    /// `clear()`.
    pub fn clear(&mut self) {
        self.rounds.clear();
        self.tracers.clear();
    }
    /// `update(dt)`: each round flies, walked in 2.5 m steps against the ground / sea / a deck, the war's units and
    /// (the first step) the tree trunks (`GR.treeHit`; `gr` none = no ground host).
    pub fn update<W: GunWorld>(&mut self, dt: f64, w: &mut W, gr: Option<&GroundHost>) {
        self.tracers.clear();
        let mut i = self.rounds.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.rounds[i];
            let (x0, y0, z0) = (b.x, b.y, b.z);
            b.vy -= G * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.z += b.vz * dt;
            b.t += dt;
            let b = *b;
            let mut done = b.t > 2.6;
            let mut hit: Option<W::Hit> = None;
            let (mut hx, mut hy, mut hz) = (b.x, b.y, b.z);
            let mut where_ = "ground";
            let l = jsmath::hypot3(b.x - x0, b.y - y0, b.z - z0);
            let n = jsmath::max(1.0, (l / 2.5).ceil());
            let mut k = 1.0;
            while k <= n && !done {
                let f = k / n;
                let x = x0 + (b.x - x0) * f;
                let y = y0 + (b.y - y0) * f;
                let z = z0 + (b.z - z0) * f;
                let t = w.terrain_h(x, z);
                let d = w.deck_y(x, z, 1);
                if y < jsmath::max(t, 0.0) || (d > -1e8 && y < d && y > d - 4.0) {
                    done = true;
                    hx = x;
                    hy = jsmath::max(jsmath::max(y, t), 0.0);
                    hz = z;
                    where_ = if t < 0.0 && d < -1e8 { "water" } else { "ground" };
                    break;
                }
                hit = w.hit_test(x, y, z, 1, 0.3);
                if hit.is_some() {
                    done = true;
                    hx = x;
                    hy = y;
                    hz = z;
                    where_ = "metal";
                    break;
                }
                let tr = match gr {
                    Some(g) if k == 1.0 => g.tree_hit(x0, y0, z0, b.x, b.y, b.z).map(|h| h.0),
                    _ => None,
                };
                if let Some(q) = tr {
                    done = true;
                    hx = x0 + (b.x - x0) * q;
                    hy = y0 + (b.y - y0) * q;
                    hz = z0 + (b.z - z0) * q;
                    where_ = "ground";
                    break;
                }
                k += 1.0;
            }
            if done {
                if b.t <= 2.6 {
                    if let Some(h) = &hit {
                        w.damage(h, b.spec.dmg, 1);
                        self.hits += 1;
                    }
                    w.impact(hx, hy, hz, where_);
                    let name = hit.as_ref().map(|h| w.hit_name(h));
                    self.log.push_back(Impact {
                        x: to_fixed_num(hx, 1),
                        y: to_fixed_num(hy, 1),
                        z: to_fixed_num(hz, 1),
                        where_,
                        hit: name,
                    });
                    if self.log.len() > 24 {
                        self.log.pop_front();
                    }
                }
                self.rounds.remove(i);
                continue;
            }
            if b.tracer && self.tracers.len() < MAX {
                self.tracers.push([b.x - b.vx * 0.03, b.y - b.vy * 0.03, b.z - b.vz * 0.03, b.x, b.y, b.z]);
            }
        }
    }
}
