//! game/js/units/armor/armorballistics.js: GAME-LEVEL projectiles, armour and damage for the tracked vehicles (rounds
//! with a headline muzzle velocity, a drag constant and a penetration value; armour zones with a game thickness; a
//! perforation damages the components and crew behind it). Expression by expression.

use crate::wheeled::vehiclefm::EvVal;
use ngc_core::jsmath;
use ngc_core::rng::Mulberry32;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

pub const G: f64 = 9.81;
const D2R: f64 = PI / 180.0;
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RKind {
    Ke,
    Heat,
    Hep,
    Ball,
}

/// A round (`ROUNDS` entry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub id: &'static str,
    pub name: &'static str,
    pub short: &'static str,
    pub kind: RKind,
    pub cal: f64,
    pub mv: f64,
    pub drag: f64,
    pub pen: f64,
    pub pen_loss_km: Option<f64>,
    pub blast: Option<f64>,
    pub tracer: Option<f64>,
}

pub const ROUNDS: [Round; 5] = [
    Round {
        id: "M735",
        name: "M735 APFSDS-T",
        short: "SABOT",
        kind: RKind::Ke,
        cal: 105.0,
        mv: 1501.0,
        drag: 4e-5,
        pen: 330.0,
        pen_loss_km: Some(25.0),
        blast: None,
        tracer: None,
    },
    Round {
        id: "M456",
        name: "M456 HEAT-T",
        short: "HEAT",
        kind: RKind::Heat,
        cal: 105.0,
        mv: 1173.0,
        drag: 1e-4,
        pen: 340.0,
        pen_loss_km: None,
        blast: Some(1.0),
        tracer: None,
    },
    Round {
        id: "M393",
        name: "M393 HEP-T",
        short: "HEP",
        kind: RKind::Hep,
        cal: 105.0,
        mv: 732.0,
        drag: 1.8e-4,
        pen: 110.0,
        pen_loss_km: None,
        blast: Some(2.0),
        tracer: None,
    },
    Round {
        id: "M80",
        name: "7.62 mm ball",
        short: "7.62",
        kind: RKind::Ball,
        cal: 7.62,
        mv: 853.0,
        drag: 1e-3,
        pen: 6.0,
        pen_loss_km: None,
        blast: None,
        tracer: Some(5.0),
    },
    Round {
        id: "M2AP",
        name: ".50 cal AP",
        short: ".50",
        kind: RKind::Ball,
        cal: 12.7,
        mv: 887.0,
        drag: 4.5e-4,
        pen: 22.0,
        pen_loss_km: None,
        blast: None,
        tracer: Some(5.0),
    },
];
pub const GUN_ROUNDS: [&str; 3] = ["M735", "M456", "M393"];

/// `ROUNDS[id]`.
pub fn round(id: &str) -> Round {
    *ROUNDS.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("armorballistics: no round {id}"))
}

// ---------------------------------------------------------------------------------------------------- flight
/// A shot in flight (`newShot`).
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub round: Round,
    pub p: [f64; 3],
    pub v: [f64; 3],
    pub t: f64,
    pub dist: f64,
    pub prev: [f64; 3],
}

/// `newShot(round, p, dir, extraV, mvVar)`.
pub fn new_shot(r: Round, p: &[f64; 3], dir: &[f64; 3], extra_v: &[f64; 3], mv_var: f64) -> Shot {
    let v0 = r.mv * (1.0 + mv_var);
    Shot {
        round: r,
        p: *p,
        v: [dir[0] * v0 + extra_v[0], dir[1] * v0 + extra_v[1], dir[2] * v0 + extra_v[2]],
        t: 0.0,
        dist: 0.0,
        prev: *p,
    }
}

/// `stepShot(s, dt, wind)`: gravity and quadratic drag.
pub fn step_shot(s: &mut Shot, dt: f64, wind: Option<&[f64; 3]>) {
    let k = s.round.drag;
    let ax = s.v[0] - wind.map_or(0.0, |w| w[0]);
    let ay = s.v[1] - wind.map_or(0.0, |w| w[1]);
    let az = s.v[2] - wind.map_or(0.0, |w| w[2]);
    let va = jsmath::hypot3(ax, ay, az);
    s.prev = s.p;
    s.v[0] -= k * va * ax * dt;
    s.v[1] -= (k * va * ay + G) * dt;
    s.v[2] -= k * va * az * dt;
    s.p[0] += s.v[0] * dt;
    s.p[1] += s.v[1] * dt;
    s.p[2] += s.v[2] * dt;
    s.t += dt;
    s.dist += jsmath::hypot3(s.p[0] - s.prev[0], s.p[1] - s.prev[1], s.p[2] - s.prev[2]);
}

/// `shotSpeed(s)`.
pub fn shot_speed(s: &Shot) -> f64 {
    jsmath::hypot3(s.v[0], s.v[1], s.v[2])
}

/// A fire-table row: range, elevation above the line of sight, time of flight, speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableRow {
    pub r: f64,
    pub el: f64,
    pub tof: f64,
    pub v: f64,
}

/// `fireTable(id)`: the rows at 50 m steps to 5000 m and `at(range)`.
#[derive(Clone, Debug, PartialEq)]
pub struct FireTable {
    pub id: &'static str,
    pub rows: Vec<TableRow>,
}
impl FireTable {
    /// `T.at(r)`: interpolated (el, tof, v).
    pub fn at(&self, r: f64) -> TableRow {
        let r = clamp(r, 0.0, 5000.0);
        let i = jsmath::min((self.rows.len() - 2) as f64, (r / 50.0).floor()) as usize;
        let f = (r - self.rows[i].r) / 50.0;
        let (a, b) = (self.rows[i], self.rows[i + 1]);
        TableRow { r, el: a.el + (b.el - a.el) * f, tof: a.tof + (b.tof - a.tof) * f, v: a.v + (b.v - a.v) * f }
    }
}

thread_local! {
    // armorballistics.js `_tables`: a cache of a pure function (the order cannot change a result)
    static TABLES: RefCell<HashMap<&'static str, Rc<FireTable>>> = RefCell::new(HashMap::new());
}

/// `fireTable(id)` (cached).
pub fn fire_table(id: &str) -> Rc<FireTable> {
    let r0 = round(id);
    if let Some(t) = TABLES.with(|t| t.borrow().get(r0.id).cloned()) {
        return t;
    }
    let dt = 1.0 / 500.0;
    let shoot = |el: f64, r: f64| -> [f64; 3] {
        let mut s = new_shot(r0, &[0.0; 3], &[0.0, jsmath::sin(el), -jsmath::cos(el)], &[0.0; 3], 0.0);
        while -s.p[2] < r && s.t < 30.0 {
            step_shot(&mut s, dt, None);
        }
        let x0 = -s.prev[2];
        let x1 = -s.p[2];
        let f = if x1 > x0 { (r - x0) / (x1 - x0) } else { 1.0 };
        [s.prev[1] + (s.p[1] - s.prev[1]) * f, s.t - dt * (1.0 - f), shot_speed(&s)]
    };
    let mut rows = Vec::new();
    let mut r = 0.0;
    while r <= 5000.0 {
        if r == 0.0 {
            rows.push(TableRow { r, el: 0.0, tof: 0.0, v: r0.mv });
            r += 50.0;
            continue;
        }
        let (mut a, mut b) = (0.0, 0.002);
        let mut fa = shoot(a, r)[0];
        let mut fb = shoot(b, r)[0];
        let mut i = 0;
        while i < 12 && fb.abs() > 1e-4 {
            let c = b - fb * (b - a) / (fb - fa);
            a = b;
            fa = fb;
            b = c;
            fb = shoot(b, r)[0];
            i += 1;
        }
        let [_, tof, v] = shoot(b, r);
        rows.push(TableRow { r, el: b, tof, v });
        r += 50.0;
    }
    let t = Rc::new(FireTable { id: r0.id, rows });
    TABLES.with(|tb| tb.borrow_mut().insert(r0.id, t.clone()));
    t
}

/// `penAt(round, range)`.
pub fn pen_at(r: &Round, range: f64) -> f64 {
    match r.kind {
        RKind::Ke => r.pen - r.pen_loss_km.map_or(0.0, |x| if x.is_nan() { 0.0 } else { x }) * range / 1000.0,
        RKind::Ball => r.pen * clamp(1.0 - range / 1500.0, 0.2, 1.0),
        _ => r.pen,
    }
}

// ---------------------------------------------------------------------------------------------------- armour zones
/// An armour plate.
#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    pub zone: &'static str,
    /// frame 'turret' (else 'hull')
    pub turret: bool,
    pub c: [f64; 3],
    pub n: [f64; 3],
    pub u: [f64; 3],
    pub v: [f64; 3],
    pub hu: f64,
    pub hv: f64,
    pub t: f64,
    pub soft: bool,
    pub outer: bool,
    /// the outside component a heavy hit damages (`ext`; an explicit null is None too)
    pub ext: Option<&'static str>,
}

/// `plate(zone, frame, c, n, u, hu, hv, t, extra)`.
#[allow(clippy::too_many_arguments)]
pub fn plate(
    zone: &'static str,
    turret: bool,
    c: [f64; 3],
    n: [f64; 3],
    u: [f64; 3],
    hu: f64,
    hv: f64,
    t: f64,
    soft: bool,
    outer: bool,
    ext: Option<&'static str>,
) -> Plate {
    let nl = jsmath::hypot3(n[0], n[1], n[2]);
    let n = [n[0] / nl, n[1] / nl, n[2] / nl];
    let d = u[0] * n[0] + u[1] * n[1] + u[2] * n[2];
    let u = [u[0] - n[0] * d, u[1] - n[1] * d, u[2] - n[2] * d];
    let ul = jsmath::hypot3(u[0], u[1], u[2]);
    let u = [u[0] / ul, u[1] / ul, u[2] / ul];
    let v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
    Plate { zone, turret, c, n, u, v, hu, hv, t, soft, outer, ext }
}

/// A component behind the armour (crew, ammunition, engine, ...).
#[derive(Clone, Debug, PartialEq)]
pub struct Comp {
    pub id: String,
    pub kind: &'static str,
    pub turret: bool,
    pub c: [f64; 3],
    pub h: [f64; 3],
    pub ext: bool,
    pub hp: f64,
}

/// An armour definition / `makeArmor` result.
#[derive(Clone, Debug)]
pub struct Armor {
    pub ring: [f64; 3],
    pub plates: Vec<Plate>,
    pub comps: Vec<Comp>,
    pub tracks: [&'static str; 2],
    pub cookoff: bool,
    /// `armor.rand` (`rng(seed)`: mulberry32)
    pub rand: Mulberry32,
}

impl Armor {
    pub fn comp(&self, id: &str) -> Option<&Comp> {
        self.comps.iter().find(|c| c.id == id)
    }
    pub fn comp_mut(&mut self, id: &str) -> Option<&mut Comp> {
        self.comps.iter_mut().find(|c| c.id == id)
    }
    /// `hp(id)`: a component's health, 1 for one that does not exist.
    pub fn hp(&self, id: &str) -> f64 {
        self.comp(id).map_or(1.0, |c| c.hp)
    }
}

/// `makeArmor(def, seed)`: the definition with component health and its own dice.
pub fn make_armor(ring: [f64; 3], plates: Vec<Plate>, comps: Vec<Comp>, seed: u32) -> Armor {
    Armor { ring, plates, comps, tracks: ["trackL", "trackR"], cookoff: false, rand: Mulberry32::new(seed) }
}

fn to_turret(p: &[f64; 3], ring: &[f64; 3], az: f64, is_dir: bool) -> [f64; 3] {
    let x = p[0] - (if is_dir { 0.0 } else { ring[0] });
    let y = p[1] - (if is_dir { 0.0 } else { ring[1] });
    let z = p[2] - (if is_dir { 0.0 } else { ring[2] });
    let c = jsmath::cos(-az);
    let s = jsmath::sin(-az);
    [c * x + s * z, y, -s * x + c * z]
}

/// The first plate along a ray (`tracePlates`).
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub plate: usize,
    pub t: f64,
    pub cos: f64,
    pub p: [f64; 3],
}

/// `tracePlates(armor, o, d, state)`: the first plate along a ray (hull frame); `az` the turret angle (+ left).
pub fn trace_plates(armor: &Armor, o: &[f64; 3], d: &[f64; 3], az: f64) -> Option<Trace> {
    let mut best: Option<Trace> = None;
    let o_t = to_turret(o, &armor.ring, az, false);
    let d_t = to_turret(d, &armor.ring, az, true);
    for (pi, pl) in armor.plates.iter().enumerate() {
        let (oo, dd) = if pl.turret { (&o_t, &d_t) } else { (o, d) };
        let den = dd[0] * pl.n[0] + dd[1] * pl.n[1] + dd[2] * pl.n[2];
        if den >= -1e-6 {
            continue;
        }
        let t = ((pl.c[0] - oo[0]) * pl.n[0] + (pl.c[1] - oo[1]) * pl.n[1] + (pl.c[2] - oo[2]) * pl.n[2]) / den;
        if t < 0.0 || best.as_ref().is_some_and(|b| t >= b.t) {
            continue;
        }
        let q = [oo[0] + dd[0] * t - pl.c[0], oo[1] + dd[1] * t - pl.c[1], oo[2] + dd[2] * t - pl.c[2]];
        if (q[0] * pl.u[0] + q[1] * pl.u[1] + q[2] * pl.u[2]).abs() > pl.hu
            || (q[0] * pl.v[0] + q[1] * pl.v[1] + q[2] * pl.v[2]).abs() > pl.hv
        {
            continue;
        }
        best = Some(Trace { plate: pi, t, cos: -den, p: [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t] });
    }
    best
}

fn in_comp(armor: &Armor, c: &Comp, p: &[f64; 3], az: f64) -> bool {
    let q = if c.turret { to_turret(p, &armor.ring, az, false) } else { *p };
    (q[0] - c.c[0]).abs() <= c.h[0] && (q[1] - c.c[1]).abs() <= c.h[1] && (q[2] - c.c[2]).abs() <= c.h[2]
}

/// An event `{ type, ... }` of a hit.
pub type HitEvent = crate::armor::trackfm::TEvent;

/// What `resolveHit` returns.
#[derive(Clone, Debug, PartialEq)]
pub struct HitResult {
    /// 'perforated' | 'defeated' | 'ricochet' | 'scab' | 'miss'
    pub result: &'static str,
    pub zone: Option<&'static str>,
    pub p: Option<[f64; 3]>,
    pub angle: f64,
    pub eff: f64,
    pub pen: f64,
    pub round: Option<&'static str>,
    pub events: Vec<HitEvent>,
}

/// A hit: the round, the range (m), a ray from outside in the hull frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub round: Round,
    pub range: f64,
    pub o: [f64; 3],
    pub d: [f64; 3],
}

/// `resolveHit(armor, hit, state)` with the armour's own dice (`armor.rand`).
pub fn resolve_hit(armor: &mut Armor, hit: &Hit, az: f64) -> HitResult {
    let r = hit.round;
    let mut ev: Vec<HitEvent> = Vec::new();
    let heavy = r.cal >= 100.0;
    let mut o = hit.o;
    let mut pen = pen_at(&r, if hit.range != 0.0 && !hit.range.is_nan() { hit.range } else { 0.0 });
    let mut out: Option<HitResult> = None;
    let mut tr: Option<Trace> = None;
    for _layer in 0..3 {
        let Some(t) = trace_plates(armor, &o, &hit.d, az) else { break };
        tr = Some(t.clone());
        let pl = armor.plates[t.plate].clone();
        let ang = jsmath::acos(clamp(t.cos, -1.0, 1.0));
        let eff = pl.t / jsmath::max(1.0 / 3.0, t.cos);
        let mut res = HitResult {
            result: "",
            zone: Some(pl.zone),
            p: Some(t.p),
            angle: ang,
            eff,
            pen,
            round: Some(r.id),
            events: Vec::new(),
        };
        res.result = if ang > 75.0 * D2R && armor.rand.next_f64() < 0.8 {
            "ricochet"
        } else if r.kind == RKind::Hep {
            if pl.soft {
                "perforated"
            } else if pl.t <= r.pen {
                "scab"
            } else {
                "defeated"
            }
        } else if pen > eff {
            "perforated"
        } else {
            "defeated"
        };
        ev.push(HitEvent::with(
            "hit",
            vec![
                ("result", EvVal::Str(res.result.into())),
                ("zone", EvVal::Str(pl.zone.into())),
                ("round", EvVal::Str(r.id.into())),
                ("eff", EvVal::Num(jsmath::round(eff))),
                ("pen", EvVal::Num(jsmath::round(pen))),
            ],
        ));
        if heavy {
            if let Some(ext) = pl.ext {
                let amount = 0.5 + armor.rand.next_f64() * 0.6;
                damage(armor, ext, amount, &mut ev, &r);
            }
        }
        let perforated = res.result == "perforated";
        out = Some(res);
        if !perforated || !pl.outer {
            break;
        }
        pen -= eff;
        if r.kind == RKind::Hep {
            pen = 0.0;
        }
        o = [t.p[0] + hit.d[0] * 0.05, t.p[1] + hit.d[1] * 0.05, t.p[2] + hit.d[2] * 0.05];
        if pen <= 0.0 {
            out.as_mut().unwrap().result = "defeated";
            break;
        }
    }
    let Some(mut out) = out else {
        return HitResult {
            result: "miss",
            zone: None,
            p: None,
            angle: f64::NAN,
            eff: f64::NAN,
            pen: f64::NAN,
            round: None,
            events: ev,
        };
    };
    if out.result != "perforated" && out.result != "scab" {
        out.events = ev;
        return out;
    }
    let tr = tr.unwrap();
    let reach = if heavy { if out.result == "scab" { 1.0 } else { 3.0 } } else { 1.2 };
    let n = if heavy { 10 } else { 3 };
    let spread = if heavy { 0.35 } else { 0.1 };
    let mut hit_ids: Vec<String> = Vec::new();
    for i in 1..=n {
        let s = reach * i as f64 / n as f64;
        let j = spread * s;
        let px = tr.p[0] + hit.d[0] * s + (armor.rand.next_f64() - 0.5) * j;
        let py = tr.p[1] + hit.d[1] * s + (armor.rand.next_f64() - 0.5) * j;
        let pz = tr.p[2] + hit.d[2] * s + (armor.rand.next_f64() - 0.5) * j;
        let p = [px, py, pz];
        for ci in 0..armor.comps.len() {
            let c = armor.comps[ci].clone();
            if !hit_ids.contains(&c.id) && in_comp(armor, &c, &p, az) {
                hit_ids.push(c.id.clone());
                let amount = (if heavy { 0.9 } else { 0.25 }) * (0.6 + 0.8 * armor.rand.next_f64());
                damage(armor, &c.id, amount, &mut ev, &r);
            }
        }
    }
    out.events = ev;
    out
}

/// `damage(armor, C, amount, ev, R, rand)`: a component's health and what follows (wounds, cook-off, fire).
fn damage(armor: &mut Armor, id: &str, amount: f64, ev: &mut Vec<HitEvent>, r: &Round) {
    let Some(ci) = armor.comps.iter().position(|c| c.id == id) else { return };
    let before = armor.comps[ci].hp;
    armor.comps[ci].hp = jsmath::max(0.0, before - amount);
    let c = armor.comps[ci].clone();
    if c.kind == "crew" {
        if before > 0.0 {
            let wound = if c.hp <= 0.0 {
                "killed"
            } else if c.hp < 0.4 {
                "serious"
            } else {
                "light"
            };
            ev.push(HitEvent::with(
                "crew",
                vec![("who", EvVal::Str(c.id.clone())), ("wound", EvVal::Str(wound.into()))],
            ));
        }
        return;
    }
    if c.hp < before {
        ev.push(HitEvent::with(
            "component",
            vec![
                ("id", EvVal::Str(c.id.clone())),
                ("hp", EvVal::Num(ngc_core::jsutil::to_fixed_num(c.hp, 2))),
                ("destroyed", EvVal::Bool(c.hp <= 0.0 && before > 0.0)),
            ],
        ));
    }
    let x = armor.rand.next_f64();
    if c.kind == "ammo" && r.cal >= 100.0 && x < (if r.kind == RKind::Heat { 0.6 } else { 0.4 }) {
        ev.push(HitEvent::with("cookoff", vec![("rack", EvVal::Str(c.id.clone()))]));
        armor.cookoff = true;
    } else if (c.kind == "fuel" && x < 0.35) || (c.kind == "engine" && x < 0.15) || (c.kind == "hydraulic" && x < 0.08)
    {
        ev.push(HitEvent::with("fire", vec![("where", EvVal::Str(c.id.clone()))]));
    }
}

/// `killState(armor)`: M mobility, F firepower, K catastrophic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kill {
    pub m: bool,
    pub f: bool,
    pub k: bool,
    pub crew_alive: usize,
}
pub fn kill_state(armor: &Armor) -> Kill {
    let alive = armor.comps.iter().filter(|c| c.kind == "crew" && c.hp > 0.0).count();
    Kill {
        m: armor.hp("engine") <= 0.0 || armor.hp("transmission") <= 0.0,
        f: armor.hp("gun") <= 0.0 || alive == 0,
        k: armor.cookoff || alive == 0,
        crew_alive: alive,
    }
}
