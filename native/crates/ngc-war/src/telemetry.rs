//! SIM MODE: what a CPU vs CPU war records. A port of `game/js/sim/telemetry.js`: every few seconds the islands, the
//! stores, the carriers, the forces in the field; every unit that comes and goes (by type and side); the commanders'
//! decisions; at the end the fun metrics (lead changes, dead minutes, the snowball point...).
//!
//! The JS reads the live war object and marks what it has seen on the entities themselves (`u._simDown`,
//! `b._simSeen`, its `known` Set of unit objects). The port reads a [`WarView`] (what the war shows the telemetry,
//! entities named by stable ids) and keeps those marks in its own insertion-ordered sets: the order the JS iterates
//! them in (a `Set` of units) is the order events are written in.

use ngc_core::jsmath::{max, min, round};

use crate::jsfmt::to_fixed_num;

/// `VALUE`: an island's worth in the strength number.
pub fn value(kind: &str) -> Option<f64> {
    match kind {
        "hq" => Some(3.0),
        "fortress" => Some(2.0),
        "factory" => Some(2.0),
        "fuel" => Some(1.5),
        "radar" => Some(1.0),
        _ => None,
    }
}

/// A unit as the telemetry sees it (`W.units` entries).
#[derive(Clone, Debug, Default)]
pub struct TUnit {
    /// Identity (the JS object).
    pub uid: u64,
    /// `u.type` (`'squad'` proxies are not counted).
    pub ty: String,
    pub side: u8,
    pub dead: bool,
    pub dying: bool,
    pub gone: bool,
    pub recovered: bool,
    pub stowed: bool,
    pub hp: f64,
    /// `u.p` exists (it has a position: everything but a bare record).
    pub p: bool,
    /// `u.dims`: a ship.
    pub dims: bool,
    /// `u.sinking` (undefined: afloat).
    pub sinking: Option<f64>,
    /// `u.ground`.
    pub ground: bool,
}

/// A ground-war unit (`W.ground.sim.units`).
#[derive(Clone, Debug, Default)]
pub struct TGround {
    pub id: u64,
    pub alive: bool,
    pub side: u8,
    pub kind: String,
    pub able: bool,
    pub vehicle: bool,
}

/// An island structure.
#[derive(Clone, Debug, Default)]
pub struct TStruct {
    pub uid: u64,
    pub kind: String,
    pub dead: bool,
    pub side: u8,
    /// `s.building` (seconds left; 0 / absent: built).
    pub building: f64,
}

#[derive(Clone, Debug, Default)]
pub struct TIsland {
    pub name: String,
    pub kind: String,
    pub owner: u8,
    pub structs: Vec<TStruct>,
}

/// A carrier or the LEVIATHAN.
#[derive(Clone, Copy, Debug, Default)]
pub struct TShip {
    pub hp: f64,
    pub hp_max: f64,
    pub sinking: Option<f64>,
}

/// What the telemetry reads of the war (`W`).
#[derive(Clone, Debug, Default)]
pub struct WarView {
    pub time: f64,
    pub units: Vec<TUnit>,
    /// `W.ground && W.ground.sim`: the ground war's units, when there is one.
    pub ground: Option<Vec<TGround>>,
    pub islands: Vec<TIsland>,
    /// Ids of the rounds in flight (`W.proj`).
    pub proj: Vec<u64>,
    pub p_mat: f64,
    pub p_fuel: f64,
    pub e_mat: f64,
    pub e_bship: f64,
    pub carrier: Option<TShip>,
    pub enemy_carrier: Option<TShip>,
    pub battleship: Option<TShip>,
    /// `W.over`: (result, why).
    pub over: Option<(String, String)>,
}

/// `strength(W, side)`: a single number for "who is winning".
pub fn strength(w: &WarView, side: u8) -> f64 {
    let mut isl = 0.0;
    for i in &w.islands {
        if i.owner == side {
            isl += value(&i.kind).unwrap_or(1.0);
        }
    }
    let s_mat = if side == 1 { w.p_mat } else { w.e_mat };
    let c = if side == 1 { w.carrier } else { w.enemy_carrier };
    let ship = match c {
        Some(c) if c.sinking.is_none() => c.hp / c.hp_max,
        _ => 0.0,
    };
    let mut air = 0.0;
    for u in &w.units {
        if u.side == side && !u.dead && !u.dying && !u.gone && u.p && !u.dims && !u.ground {
            air += 1.0;
        }
    }
    let mut gnd = 0.0;
    if let Some(gs) = &w.ground {
        for u in gs {
            if u.alive && u.side == side && (u.kind != "marine" || u.able) {
                gnd += if u.vehicle {
                    3.0
                } else if u.kind == "marine" {
                    0.5
                } else {
                    1.0
                };
            }
        }
    }
    let mut aa = 0.0;
    for i in &w.islands {
        for s in &i.structs {
            // !s.building: 0, absent and NaN all count as built
            if s.kind == "aa" && !s.dead && s.side == side && !(s.building != 0.0 && !s.building.is_nan()) {
                aa += 1.0;
            }
        }
    }
    isl * 10.0
        + min(s_mat, 400.0) * 0.05
        + ship * 40.0
        + air * 2.0
        + gnd * 1.2
        + aa * 2.0
        + if side == 2 && w.battleship.is_some_and(|b| b.sinking.is_none()) { 15.0 } else { 0.0 }
}

/// One sample (every `every` seconds).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sample {
    pub t: f64,
    pub own: [f64; 3],
    pub s1: f64,
    pub s2: f64,
    pub m1: f64,
    pub m2: f64,
    pub f1: f64,
    pub c1: f64,
    pub c2: f64,
    pub g1: f64,
    pub g2: f64,
    pub a1: f64,
    pub a2: f64,
    pub bs: f64,
    pub bsb: f64,
}

/// A minute of the war: shots, losses, captures, buildings down.
#[derive(Clone, Debug, PartialEq)]
pub struct Minute {
    pub m: f64,
    pub shots: f64,
    pub lost: f64,
    pub caps: f64,
    pub kills: f64,
}

/// `T.events` entries.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Owner { t: f64, isl: String, kind: String, from: u8, to: u8 },
    Lost { t: f64, side: u8, ty: Option<String> },
}

/// `T.decisions` entries: `{ t, side, what, ...extra }` (extra kept as (key, value) pairs in order).
#[derive(Clone, Debug, PartialEq)]
pub struct Decision {
    pub t: f64,
    pub side: u8,
    pub what: String,
    pub extra: Vec<(String, String)>,
}

/// `T.first`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct First {
    pub shot: Option<f64>,
    pub loss: Option<f64>,
    pub capture: Option<f64>,
}

/// Counts by key, keys in first-bumped order (a JS object of string keys).
pub type Counts = Vec<(String, f64)>;

fn bump(o: &mut Counts, k: &str) {
    match o.iter_mut().find(|e| e.0 == k) {
        Some(e) => e.1 += 1.0,
        None => o.push((k.to_string(), 1.0)),
    }
}

/// Per-side counts (`{ 1: {}, 2: {} }`, other sides added when first met; JS orders integer keys ascending).
#[derive(Clone, Debug, PartialEq)]
pub struct BySide(pub Vec<(u8, Counts)>);

impl BySide {
    fn new() -> BySide {
        BySide(vec![(1, Vec::new()), (2, Vec::new())])
    }
    fn of(&mut self, side: u8) -> &mut Counts {
        if !self.0.iter().any(|e| e.0 == side) {
            self.0.push((side, Vec::new()));
            self.0.sort_by_key(|e| e.0);
        }
        &mut self.0.iter_mut().find(|e| e.0 == side).unwrap().1
    }
    pub fn get(&self, side: u8, k: &str) -> Option<f64> {
        self.0.iter().find(|e| e.0 == side).and_then(|c| c.1.iter().find(|e| e.0 == k).map(|e| e.1))
    }
}

/// An insertion-ordered set of ids (a JS `Set`).
#[derive(Clone, Debug, Default)]
pub struct IdSet(Vec<u64>);

impl IdSet {
    pub fn has(&self, id: u64) -> bool {
        self.0.contains(&id)
    }
    pub fn add(&mut self, id: u64) {
        if !self.has(id) {
            self.0.push(id);
        }
    }
    pub fn delete(&mut self, id: u64) {
        self.0.retain(|&v| v != id);
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = &u64> {
        self.0.iter()
    }
}

/// The fun metrics (`fun()`); `None` for no samples (the JS `{}`).
#[derive(Clone, Debug, PartialEq)]
pub struct Fun {
    pub lead_changes: f64,
    pub comeback: bool,
    pub max_deficit: f64,
    pub decisive_moments: f64,
    pub snowball: f64,
    pub dead_minutes: f64,
    pub longest_lull: f64,
    pub minutes_total: f64,
}

/// `T.finish(reason)`: the run's record.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub time: f64,
    pub winner: u8,
    pub decisive: bool,
    pub how: String,
    pub reason: String,
    pub fun: Option<Fun>,
    pub first: First,
    pub built: BySide,
    pub lost: BySide,
    pub owner: Vec<Event>,
    pub samples: Vec<Sample>,
    pub minutes: Vec<[f64; 4]>,
    pub decisions: Vec<Decision>,
}

/// `createTelemetry(W, { every })`.
#[derive(Clone, Debug)]
pub struct Telemetry {
    pub every: f64,
    pub samples: Vec<Sample>,
    pub events: Vec<Event>,
    pub decisions: Vec<Decision>,
    pub built: BySide,
    pub lost: BySide,
    pub first: First,
    pub next_t: f64,
    pub minute: Vec<Minute>,
    pub known: IdSet,
    pub gw_known: IdSet,
    /// `u._simDown` on war units / ground units / structures, `b._simSeen` on rounds.
    unit_down: IdSet,
    ground_down: IdSet,
    struct_down: IdSet,
    proj_seen: IdSet,
    /// The ids of the units the JS has stamped `_simT0` on, and when.
    pub t0: Vec<(u64, f64)>,
    /// The last states of the units that left `W.units` (given to `sample`).
    last: Vec<TUnit>,
}

impl Telemetry {
    pub fn new(every: Option<f64>) -> Telemetry {
        Telemetry {
            every: every.unwrap_or(5.0),
            samples: Vec::new(),
            events: Vec::new(),
            decisions: Vec::new(),
            built: BySide::new(),
            lost: BySide::new(),
            first: First::default(),
            next_t: 0.0,
            minute: Vec::new(),
            known: IdSet::default(),
            gw_known: IdSet::default(),
            unit_down: IdSet::default(),
            ground_down: IdSet::default(),
            struct_down: IdSet::default(),
            proj_seen: IdSet::default(),
            t0: Vec::new(),
            last: Vec::new(),
        }
    }

    fn cur_minute(&mut self, time: f64) -> &mut Minute {
        let m = (time / 60.0).floor();
        if self.minute.last().is_none_or(|x| x.m != m) {
            self.minute.push(Minute { m, shots: 0.0, lost: 0.0, caps: 0.0, kills: 0.0 });
        }
        self.minute.last_mut().unwrap()
    }

    /// `T.onOwner(I, was)`.
    pub fn on_owner(&mut self, time: f64, isl: &str, kind: &str, was: u8, owner: u8) {
        if time < 0.5 {
            return; // the reset's own calls
        }
        self.events.push(Event::Owner {
            t: to_fixed_num(time, 1),
            isl: isl.into(),
            kind: kind.into(),
            from: was,
            to: owner,
        });
        self.cur_minute(time).caps += 1.0;
        if self.first.capture.is_none() {
            self.first.capture = Some(time);
        }
    }

    /// `T.decision(side, what, extra)`.
    pub fn decision(&mut self, time: f64, side: u8, what: &str, extra: Vec<(String, String)>) {
        self.decisions.push(Decision { t: to_fixed_num(time, 1), side, what: what.into(), extra });
    }

    fn loss(&mut self, time: f64, u: &TUnit) {
        if self.unit_down.has(u.uid) || u.recovered || u.stowed {
            return;
        }
        self.unit_down.add(u.uid);
        let ty = type_of(u);
        bump(self.lost.of(u.side), ty.unwrap_or("undefined"));
        self.cur_minute(time).lost += 1.0;
        if self.first.loss.is_none() {
            self.first.loss = Some(time);
        }
        self.events.push(Event::Lost { t: to_fixed_num(time, 1), side: u.side, ty: ty.map(String::from) });
    }

    fn scan_units(&mut self, w: &WarView) {
        let mut seen = IdSet::default();
        for u in &w.units {
            let Some(ty) = type_of(u) else { continue };
            seen.add(u.uid);
            if !self.known.has(u.uid) {
                self.known.add(u.uid);
                bump(self.built.of(u.side), ty);
                self.t0.push((u.uid, w.time));
            }
            if u.dead || u.dying || u.hp <= 0.0 || (u.dims && u.sinking.is_some()) {
                self.loss(w.time, u);
            }
        }
        // units that left W.units since the last scan: the JS keeps the object and reads its last state; the view
        // keeps the gone units' records in `gone` (see Telemetry::sample_with)
        let known: Vec<u64> = self.known.iter().copied().collect();
        for id in known {
            if !seen.has(id) {
                self.known.delete(id);
                if let Some(u) = self.last.iter().find(|u| u.uid == id).cloned()
                    && (u.hp <= 0.0 || u.dead || u.dying)
                {
                    self.loss(w.time, &u);
                }
            }
        }
        if let Some(gs) = &w.ground {
            for u in gs {
                if !self.gw_known.has(u.id) {
                    self.gw_known.add(u.id);
                    bump(self.built.of(u.side), &format!("g.{}", u.kind));
                }
                if !u.alive && !self.ground_down.has(u.id) {
                    self.ground_down.add(u.id);
                    bump(self.lost.of(u.side), &format!("g.{}", u.kind));
                    self.cur_minute(w.time).lost += 1.0;
                    if self.first.loss.is_none() {
                        self.first.loss = Some(w.time);
                    }
                }
            }
        }
        for i in &w.islands {
            for s in &i.structs {
                if s.dead && !self.struct_down.has(s.uid) {
                    self.struct_down.add(s.uid);
                    self.cur_minute(w.time).kills += 1.0;
                    bump(self.lost.of(s.side), &format!("s.{}", s.kind));
                    if self.first.loss.is_none() {
                        self.first.loss = Some(w.time);
                    }
                } else if !s.dead && self.struct_down.has(s.uid) {
                    self.struct_down.delete(s.uid); // rebuilt
                }
            }
        }
    }
}

/// `typeOf(u)`: squads are not counted.
fn type_of(u: &TUnit) -> Option<&str> {
    if u.ty == "squad" || u.ty.is_empty() { None } else { Some(&u.ty) }
}

impl Telemetry {
    /// `T.sample()`. `gone`: the last state of units that have left `W.units` since the previous call (the JS still
    /// holds those objects in `known` and reads them).
    pub fn sample(&mut self, w: &WarView, gone: &[TUnit]) {
        self.last = gone.to_vec();
        self.scan_units(w);
        let mut shots = 0.0;
        for &b in &w.proj {
            if !self.proj_seen.has(b) {
                self.proj_seen.add(b);
                shots += 1.0;
            }
        }
        self.cur_minute(w.time).shots += shots;
        if shots != 0.0 && self.first.shot.is_none() {
            self.first.shot = Some(w.time);
        }
        if w.time < self.next_t {
            return;
        }
        self.next_t = w.time + self.every;
        let mut own = [0.0; 3];
        for i in &w.islands {
            own[i.owner as usize] += 1.0;
        }
        let s1 = strength(w, 1);
        let s2 = strength(w, 2);
        let mut g = [0.0; 3];
        if let Some(gs) = &w.ground {
            for u in gs {
                if u.alive {
                    g[u.side as usize] += 1.0;
                }
            }
        }
        let mut air = [0.0; 3];
        for u in &w.units {
            if !u.dead && !u.dying && u.p && !u.dims && !u.ground {
                air[u.side as usize] += 1.0;
            }
        }
        let afloat = |c: Option<TShip>| match c {
            Some(c) if c.sinking.is_none() => round(c.hp),
            _ => 0.0,
        };
        self.samples.push(Sample {
            t: round(w.time),
            own,
            s1: to_fixed_num(s1, 1),
            s2: to_fixed_num(s2, 1),
            m1: round(w.p_mat),
            m2: round(w.e_mat),
            f1: round(w.p_fuel),
            c1: afloat(w.carrier),
            c2: afloat(w.enemy_carrier),
            g1: g[1],
            g2: g[2],
            a1: air[1],
            a2: air[2],
            bs: if w.battleship.is_some_and(|b| b.sinking.is_none()) { 1.0 } else { 0.0 },
            bsb: round(w.e_bship),
        });
    }

    /// `T.finish(reason)`.
    pub fn finish(&self, w: &WarView, reason: &str) -> Record {
        let s = &self.samples;
        let winner = judge(s, w.over.as_ref().map(|o| o.0.as_str()));
        let how = match &w.over {
            Some(o) => o.1.clone(),
            None => "timeout".into(),
        };
        let minutes: Vec<[f64; 4]> = self.minute.iter().map(|m| [m.shots, m.lost, m.caps, m.kills]).collect();
        Record {
            time: round(w.time),
            winner,
            decisive: w.over.is_some(),
            how,
            reason: reason.into(),
            fun: fun(s, &minutes, winner),
            first: self.first.clone(),
            built: self.built.clone(),
            lost: self.lost.clone(),
            owner: self.events.iter().filter(|e| matches!(e, Event::Owner { .. })).cloned().collect(),
            samples: s.clone(),
            minutes,
            decisions: self.decisions.clone(),
        }
    }
}

/// `leads(samples)`: TASK FORCE strength minus RUNAWAY strength, from where the war started.
pub fn leads(samples: &[Sample]) -> Vec<f64> {
    let z = if samples.is_empty() { 0.0 } else { samples[0].s1 - samples[0].s2 };
    samples.iter().map(|s| s.s1 - s.s2 - z).collect()
}

/// `judge(samples, over)`: who won (0: nobody ahead by 5).
pub fn judge(samples: &[Sample], over_result: Option<&str>) -> u8 {
    if let Some(r) = over_result {
        return if r == "win" { 1 } else { 2 };
    }
    let l = leads(samples);
    let l = l.last().copied().unwrap_or(0.0);
    if l.abs() < 5.0 {
        0
    } else if l > 0.0 {
        1
    } else {
        2
    }
}

/// `fun(samples, minutes, winner)`: the fun metrics of one war.
pub fn fun(s: &[Sample], minutes: &[[f64; 4]], winner: u8) -> Option<Fun> {
    if s.is_empty() {
        return None;
    }
    let lead = leads(s);
    let h = 6.0;
    let dt = if s.len() > 1 {
        let v = (s[s.len() - 1].t - s[0].t) / (s.len() - 1) as f64;
        if v != 0.0 && !v.is_nan() { v } else { 5.0 }
    } else {
        5.0
    };
    let k = max(1.0, round(60.0 / dt)) as usize;
    let (mut sign, mut changes, mut decisive) = (0.0, 0.0, 0.0);
    let mut behind = [0.0f64; 3];
    for &l in &lead {
        let sg = if l > h {
            1.0
        } else if l < -h {
            -1.0
        } else {
            0.0
        };
        if sg != 0.0 && sign != 0.0 && sg != sign {
            changes += 1.0;
        }
        if sg != 0.0 {
            sign = sg;
        }
        if l < -h {
            behind[1] = max(behind[1], -l);
        }
        if l > h {
            behind[2] = max(behind[2], l);
        }
    }
    // decisive moments: the lead swings by 25+ points inside a minute; one swing counts once
    let mut i = k;
    while i < lead.len() {
        if (lead[i] - lead[i - k]).abs() > 25.0 {
            decisive += 1.0;
            i += k;
        }
        i += 1;
    }
    let mut snow = 1.0;
    if winner != 0 {
        let w = if winner == 1 { 1.0 } else { -1.0 };
        let mut j = lead.len();
        while j > 0 && lead[j - 1] * w > 0.0 {
            j -= 1;
        }
        snow = j as f64 / lead.len() as f64;
    }
    let comeback = winner != 0 && behind[winner as usize] > 20.0;
    let quiet = |m: &[f64; 4]| m[1] == 0.0 && m[2] == 0.0 && m[3] == 0.0 && m[0] < 20.0;
    let (mut run, mut longest) = (0.0, 0.0);
    for m in minutes {
        if quiet(m) {
            run += 1.0;
            longest = max(longest, run);
        } else {
            run = 0.0;
        }
    }
    Some(Fun {
        lead_changes: changes,
        comeback,
        max_deficit: if winner != 0 { round(behind[winner as usize]) } else { 0.0 },
        decisive_moments: decisive,
        snowball: to_fixed_num(snow, 3),
        dead_minutes: minutes.iter().filter(|m| quiet(m)).count() as f64,
        longest_lull: longest,
        minutes_total: minutes.len() as f64,
    })
}
