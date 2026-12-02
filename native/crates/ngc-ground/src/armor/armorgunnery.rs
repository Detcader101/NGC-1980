//! game/js/units/armor/armorgunnery.js: the armour's rounds in the game. The M60A3's / M113's `shot` events (main gun,
//! coax, .50) fly on armorballistics.js's game flight model and hit the war through its hit interface (`hitTest`,
//! `damage`, `blast`), with the game's effects. Expression by expression.
//!
//! `createGunnery(o)` is [`Gunnery`]; `o` (war, fx, ground, solid, isWater, audio / ear, onHit, onMiss) is a
//! [`GunneryWorld`] whose `Hit` is the war's own type (`ngc_war::tick::HitT` in the program). `Math.random` is a
//! closure: the dispersion and the KE impact's sparks draw from it in the JS's order. The effects are calls on the
//! world (`fx.add.spawn` for a tracer, `fx.impact`, `fx.splash`, `fx.mix.spawn` for a spark, `fx.explode`).

use super::ballistics::{RKind, Round, Shot, new_shot, round, step_shot};
use super::trackfm::TEvent;
use crate::wheeled::vehiclefm::EvVal;
use ngc_core::jsmath;

/// `GAME_DMG[id]`: (hit, blast, r, fx); blast none = no blast.
pub fn game_dmg(id: &str) -> (f64, Option<f64>, f64, f64) {
    match id {
        "M735" => (10.0, Some(1.5), 3.0, 0.7),
        "M456" => (8.0, Some(5.0), 5.0, 1.0),
        "M393" => (6.0, Some(9.0), 7.0, 1.25),
        "M80" => (0.45, None, f64::NAN, f64::NAN),
        "M2AP" => (1.0, None, f64::NAN, f64::NAN),
        _ => (0.5, None, f64::NAN, f64::NAN),
    }
}
/// `SPREAD[weapon] || 0.001`.
fn spread(weapon: &str) -> f64 {
    match weapon {
        "main" => 0.00025,
        "coax" => 0.0012,
        "mg50" => 0.0015,
        _ => 0.001,
    }
}

/// A `shot` event as gunnery reads it: `{ weapon, round, p, dir, vel?, aimR?, tracer? }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ShotEv {
    pub weapon: String,
    pub round: String,
    pub p: [f64; 3],
    pub dir: [f64; 3],
    pub vel: Option<[f64; 3]>,
    pub aim_r: Option<f64>,
    pub tracer: bool,
}
impl ShotEv {
    /// From a vehicle's `shot` event (`aimR` is the host's: armorcraft.js sets it to the fire control's range).
    pub fn from_event(e: &TEvent, aim_r: Option<f64>) -> Option<ShotEv> {
        if e.ty != "shot" {
            return None;
        }
        let get = |k: &str| e.x.iter().find(|p| p.0 == k).map(|p| &p.1);
        let s = |k: &str| match get(k) {
            Some(EvVal::Str(s)) => s.clone(),
            _ => String::new(),
        };
        let v = |k: &str| match get(k) {
            Some(EvVal::Vec3(v)) => Some(*v),
            _ => None,
        };
        Some(ShotEv {
            weapon: s("weapon"),
            round: s("round"),
            p: v("p")?,
            dir: v("dir")?,
            vel: v("vel"),
            aim_r,
            tracer: matches!(get("tracer"), Some(EvVal::Bool(true))),
        })
    }
}

/// A round in flight with what gunnery adds to it.
#[derive(Clone, Debug, PartialEq)]
pub struct GShot {
    pub s: Shot,
    pub weapon: String,
    pub side: u8,
    pub origin: [f64; 3],
    pub aim_r: f64,
    pub tracer: bool,
    pub big: bool,
    pub hit_at: Option<[f64; 3]>,
}

/// `GN.stats`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GStats {
    pub shots: u64,
    pub hits: u64,
    pub kills: u64,
    pub last: Option<String>,
}

/// What gunnery is handed (`o`): the war's hit interface, the ground, the effects, the crew's calls.
pub trait GunneryWorld {
    type Hit;
    /// `war.hitTest(x, y, z, side, rad)`.
    fn hit_test(&mut self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<Self::Hit>;
    /// `t.dead || t.dying` (and `t.sinking !== undefined` for the second).
    fn hit_dead(&self, t: &Self::Hit) -> (bool, bool);
    /// `war.damage(t, dmg, side)`.
    fn damage(&mut self, t: &Self::Hit, dmg: f64, side: u8);
    /// `t.kind || t.type || (t.ship ? "ship gun" : "?")`.
    fn hit_name(&self, t: &Self::Hit) -> String;
    /// `war.blast(x, y, z, r, dmg, side)`.
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8);
    /// `o.ground(x, z)`.
    fn ground(&mut self, x: f64, z: f64) -> f64;
    /// `o.solid && o.solid(x, y, z)`.
    fn solid(&mut self, _x: f64, _y: f64, _z: f64) -> bool {
        false
    }
    /// `o.isWater(x, z)`.
    fn is_water(&mut self, x: f64, z: f64) -> bool;
    /// `o.onHit?.(t, round, s)`.
    fn on_hit(&mut self, _t: &Self::Hit, _r: &Round) {}
    /// `o.onMiss?.(round, { over })`.
    fn on_miss(&mut self, _r: &Round, _over: bool) {}
    /// A tracer's glow (`fx.add.spawn(x, y, z, ...)`; `big`: the main gun's).
    fn tracer(&mut self, _x: f64, _y: f64, _z: f64, _big: bool) {}
    /// `fx.impact(x, y, z, where)`.
    fn impact(&mut self, _x: f64, _y: f64, _z: f64, _where: &'static str) {}
    /// `fx.splash(x, z, 0.6)`.
    fn splash(&mut self, _x: f64, _z: f64) {}
    /// A KE spark (`fx.mix.spawn(x, y, z, vx, vy, vz, life, ...)`).
    fn spark(&mut self, _p: [f64; 3], _v: [f64; 3], _life: f64) {}
    /// `fx.explode(x, y, z, scale, { debris: 3, crater: 1.6, shake: 0.5 })`.
    fn explode(&mut self, _x: f64, _y: f64, _z: f64, _scale: f64) {}
    /// `o.ear()` with `o.audio()` present: the listener; then `a.impact(big, dist)`.
    fn ear(&mut self) -> Option<[f64; 3]> {
        None
    }
    fn audio_impact(&mut self, _big: bool, _dist: f64) {}
}

/// `createGunnery(o)`.
#[derive(Clone, Debug, Default)]
pub struct Gunnery {
    pub shots: Vec<GShot>,
    pub stats: GStats,
}

impl Gunnery {
    pub fn new() -> Gunnery {
        Gunnery::default()
    }
    /// `GN.fire(e, side = 1)`.
    pub fn fire(&mut self, e: &ShotEv, side: u8, rnd: &mut dyn FnMut() -> f64) -> &GShot {
        let mv_var = (rnd() - 0.5) * 0.002;
        let mut s = new_shot(round(&e.round), &e.p, &e.dir, &e.vel.unwrap_or([0.0, 0.0, 0.0]), mv_var);
        let sp = spread(&e.weapon);
        let mv = s.round.mv;
        s.v[0] += (rnd() - 0.5) * 2.0 * sp * mv;
        s.v[1] += (rnd() - 0.5) * 2.0 * sp * mv;
        s.v[2] += (rnd() - 0.5) * 2.0 * sp * mv;
        let big = s.round.cal >= 100.0;
        let aim_r = match e.aim_r {
            Some(r) if r != 0.0 && !r.is_nan() => r,
            _ => 1200.0,
        };
        self.shots.push(GShot {
            s,
            weapon: e.weapon.clone(),
            side,
            origin: e.p,
            aim_r,
            tracer: e.weapon == "main" || e.tracer,
            big,
            hit_at: None,
        });
        if e.weapon == "main" {
            self.stats.shots += 1;
        }
        self.shots.last().unwrap()
    }
    /// `fly(s, dt)`: substeps of <= 3 m; true when the round is done.
    fn fly<W: GunneryWorld>(&mut self, i: usize, dt: f64, w: &mut W, rnd: &mut dyn FnMut() -> f64) -> bool {
        let v = self.shots[i].s.v;
        let speed = jsmath::hypot3(v[0], v[1], v[2]);
        let n = jsmath::max(1.0, (speed * dt / 3.0).ceil());
        let h = dt / n;
        let mut k = 0.0;
        while k < n {
            let s = &mut self.shots[i];
            step_shot(&mut s.s, h, None);
            let (x, y, z) = (s.s.p[0], s.s.p[1], s.s.p[2]);
            let (big, side) = (s.big, s.side);
            if s.tracer && (k % 2.0 == 0.0 || big) {
                w.tracer(x, y, z, big);
            }
            if let Some(t) = w.hit_test(x, y, z, side, if big { 0.6 } else { 0.25 }) {
                self.impact(i, x, y, z, Some(&t), false, w, rnd);
                return true;
            }
            let g = w.ground(x, z);
            if y < g {
                self.impact(i, x, jsmath::max(g, y), z, None, false, w, rnd);
                return true;
            }
            if w.solid(x, y, z) {
                self.impact(i, x, y, z, None, true, w, rnd);
                return true;
            }
            let s = &self.shots[i];
            if s.s.t > (if big { 9.0 } else { 3.2 }) {
                if big {
                    w.on_miss(&s.s.round, true);
                }
                return true;
            }
            k += 1.0;
        }
        false
    }
    fn impact<W: GunneryWorld>(
        &mut self,
        i: usize,
        x: f64,
        y: f64,
        z: f64,
        t: Option<&W::Hit>,
        hard: bool,
        w: &mut W,
        rnd: &mut dyn FnMut() -> f64,
    ) {
        let s = self.shots[i].clone();
        let r = s.s.round;
        let (hit, blast, br, bfx) = game_dmg(r.id);
        let wet = t.is_none() && !hard && w.is_water(x, z) && y < 0.6;
        if let Some(t) = t {
            let (d0, _) = w.hit_dead(t);
            w.damage(t, hit, s.side);
            if s.big {
                self.stats.hits += 1;
                self.stats.last = Some(w.hit_name(t));
            }
            let (d1, sinking) = w.hit_dead(t);
            if !d0 && (d1 || sinking) {
                self.stats.kills += 1;
            }
            w.on_hit(t, &r);
        }
        if t.is_none() && s.big {
            w.on_miss(&r, jsmath::hypot2(x - s.origin[0], z - s.origin[2]) > s.aim_r * 1.05);
        }
        if let Some(b) = blast {
            w.blast(x, y, z, br, b, s.side);
        }
        let wh = if wet {
            "water"
        } else if t.is_some() || hard {
            "metal"
        } else {
            "ground"
        };
        if s.big {
            if r.kind == RKind::Ke {
                w.impact(x, y, z, wh);
                if wet {
                    w.splash(x, z);
                } else {
                    for _ in 0..6 {
                        let vx = (rnd() - 0.5) * 6.0;
                        let vy = rnd() * 4.0 + 1.0;
                        let vz = (rnd() - 0.5) * 6.0;
                        let life = 1.5 + rnd();
                        w.spark([x, y + 0.3, z], [vx, vy, vz], life);
                    }
                }
            } else {
                w.explode(x, y, z, bfx);
            }
        } else {
            w.impact(x, y, z, wh);
        }
        if let Some(ear) = w.ear() {
            w.audio_impact(s.big, jsmath::hypot3(x - ear[0], y - ear[1], z - ear[2]));
        }
        self.shots[i].hit_at = Some([x, y, z]);
    }
    /// `GN.update(dt)`.
    pub fn update<W: GunneryWorld>(&mut self, dt: f64, w: &mut W, rnd: &mut dyn FnMut() -> f64) {
        let mut i = self.shots.len();
        while i > 0 {
            i -= 1;
            if self.fly(i, dt, w, rnd) {
                self.shots.swap_remove(i);
            }
        }
    }
    /// `GN.clear()`.
    pub fn clear(&mut self) {
        self.shots.clear();
    }
}
