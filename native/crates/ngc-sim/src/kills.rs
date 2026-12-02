//! (sim5, the program's request) The kill table: who lost what to what, so that two wars can be compared and the player
//! told what killed what. A native record beside the war: it reads the step's effects ([`WarFx::Hit`] with its
//! [`War::cause`], [`WarFx::Destroyed`]) and the ground war's events (`hit` with its `ammo`, `kia`, `destroyed`) and
//! changes nothing of the war (no die drawn, no result read back).
//!
//! A loss is put down to the last hit on it within [`KillTable::WINDOW`] seconds (an aircraft that falls, a ship that
//! starts to sink, a gun mount or a structure flattened, a ground unit killed); a loss with no hit that recent is
//! `"none"` (a crash, a ditching, fuel, a unit of the far ground war that fights in the abstract).
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ngc_war::runaway::sandbox::{Ev, SbEvent};
use ngc_war::tick::HitT;
use ngc_war::war::{War, WarFx};

/// One row's key: side `side` lost a `what` to `cause` of side `by` (0: not known).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KillKey {
    /// The side that lost it (1 the TASK FORCE, 2 red; 0 neutral).
    pub side: u8,
    /// What was lost: a war unit's type (`"fighter"`, `"transport"`, `"drone"`, `"carrier"`, ...; `"type/kind"` when it
    /// has a kind), `"<ship type> gun"` (a ship's gun mount), `"struct <kind>"` (an island's structure), `"ground
    /// <kind>"` (the ground war's: `"marine"`, `"strider"`, `"mbt"`, ...).
    pub what: String,
    /// What it was lost to: a round's kind (`"b"` the guns' rounds, `"ciws"`, `"jb"` the jets' cannon, `"aam"`,
    /// `"rocket"`, `"bomb"`, `"shell"`, `"flak"`), `"sam"`, `"laser"`, `"ground"` (the ground war on the war's units),
    /// `"crash"` (a falling aircraft), `"player"` (a program's [`crate::Sim::damage`] / [`crate::Sim::blast`]), the
    /// ground war's ammunition (`"ground:<ammo>"`), `"none"` (no hit within the window), `"?"` (hit, cause not named).
    pub cause: String,
    /// The side that dealt the last hit (0: none).
    pub by: u8,
}

/// The kill table ([`crate::Sim::kills`], [`crate::snap::Snapshot::kills`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KillTable {
    pub rows: BTreeMap<KillKey, u32>,
}
impl KillTable {
    /// The seconds a hit stays the cause of a loss.
    pub const WINDOW: f64 = 60.0;
    /// The losses of side `side`.
    pub fn lost(&self, side: u8) -> u32 {
        self.rows.iter().filter(|(k, _)| k.side == side).map(|(_, n)| n).sum()
    }
    /// The losses of side `side` to `cause`.
    pub fn lost_to(&self, side: u8, cause: &str) -> u32 {
        self.rows.iter().filter(|(k, _)| k.side == side && k.cause == cause).map(|(_, n)| n).sum()
    }
    /// The table as markdown rows `| side | what | cause | by | n |`.
    pub fn markdown(&self) -> String {
        let mut s = String::from("| side lost | what | to | by side | n |\n|---|---|---|---|---|\n");
        for (k, n) in &self.rows {
            s += &format!("| {} | {} | {} | {} | {} |\n", k.side, k.what, k.cause, k.by, n);
        }
        s
    }
    /// One line: the losses by side and cause (`blue: 3 aam, 1 none; red: ...`).
    pub fn line(&self) -> String {
        let mut out = Vec::new();
        for (side, name) in [(1u8, "blue"), (2, "red")] {
            let mut by: BTreeMap<&str, u32> = BTreeMap::new();
            for (k, n) in self.rows.iter().filter(|(k, _)| k.side == side) {
                *by.entry(k.cause.as_str()).or_default() += n;
            }
            let mut v: Vec<(&str, u32)> = by.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
            let parts: Vec<String> = v.iter().map(|(c, n)| format!("{n} {c}")).collect();
            out.push(format!("{name}: {}", if parts.is_empty() { "-".into() } else { parts.join(", ") }));
        }
        out.join("; ")
    }
}

/// The record the table is kept from.
#[derive(Default)]
pub(crate) struct Tally {
    pub table: std::sync::Arc<KillTable>,
    /// the last hit on a war unit (or one of its gun mounts) by id: cause, side, time
    unit: HashMap<u64, (String, u8, f64)>,
    /// the last hit on a structure
    structs: HashMap<(usize, usize), (String, u8, f64)>,
    /// the last hit on a ground war unit
    ground: HashMap<u64, (String, u8, f64)>,
    /// the ground war's units counted lost
    ground_dead: BTreeSet<u64>,
}

fn named(cause: Option<&'static str>) -> String {
    cause.unwrap_or("?").to_string()
}

impl Tally {
    fn add(&mut self, side: u8, what: String, last: Option<&(String, u8, f64)>, now: f64) -> (String, u8) {
        let (cause, by) = match last {
            Some((c, s, t)) if now - t <= KillTable::WINDOW => (c.clone(), *s),
            _ => ("none".to_string(), 0),
        };
        let key = KillKey { side, what, cause: cause.clone(), by };
        *std::sync::Arc::make_mut(&mut self.table).rows.entry(key).or_default() += 1;
        (cause, by)
    }
    /// The war's effects `fx` (in order): the hits remembered, the gun mounts and structures destroyed counted.
    pub fn note_fx(&mut self, w: &War, fx: &[WarFx]) {
        let now = w.time;
        for f in fx {
            match f {
                WarFx::Hit { target, side, cause, .. } => {
                    let rec = (named(*cause), *side, now);
                    match *target {
                        HitT::Unit(id) | HitT::Gun(id, _) => {
                            self.unit.insert(id, rec);
                        }
                        HitT::Struct(i, k) => {
                            self.structs.insert((i, k), rec);
                        }
                        HitT::Player => {}
                    }
                }
                WarFx::Destroyed { target: HitT::Gun(id, _) } => {
                    let id = *id;
                    if let Some(u) = w.unit_or_ghost(id) {
                        let last = self.unit.get(&id).cloned();
                        self.add(u.side, format!("{} gun", u.ty), last.as_ref(), now);
                    }
                }
                WarFx::Destroyed { target: HitT::Struct(i, k) } => {
                    if let Some(s) = w.islands.get(*i).and_then(|isl| isl.structs.get(*k)) {
                        let last = self.structs.get(&(*i, *k)).cloned();
                        self.add(s.side, format!("struct {}", s.kind), last.as_ref(), now);
                    }
                }
                _ => {}
            }
        }
    }
    /// A war unit lost this step: counted, and its cause answered.
    pub fn unit_lost(&mut self, u: &ngc_war::war::Unit, now: f64) -> (String, u8) {
        let what = match &u.kind {
            Some(k) if !k.is_empty() => format!("{}/{}", u.ty, k),
            _ => u.ty.clone(),
        };
        let last = self.unit.remove(&u.id);
        self.add(u.side, what, last.as_ref(), now)
    }
    /// The ground war's events of the step: its hits remembered (`hit`'s `ammo` and `side`), its losses counted
    /// (`kia`, `destroyed`; a unit once). `side_kind(id)`: a ground unit's side and kind.
    pub fn note_ground(&mut self, ev: &[SbEvent], now: f64, side_kind: impl Fn(u64) -> Option<(u8, String)>) {
        let text = |e: &SbEvent, k: &str| {
            e.f.iter()
                .find(|(a, _)| *a == k)
                .and_then(|(_, v)| if let Ev::S(s) = v { Some(s.to_string()) } else { None })
        };
        for e in ev.iter().filter(|e| e.e == "hit") {
            if let Some(id) = e.num("id") {
                let ammo = text(e, "ammo").unwrap_or_else(|| "?".into());
                let side = e.num("side").unwrap_or(0.0) as u8;
                self.ground.insert(id as u64, (format!("ground:{ammo}"), side, now));
            }
        }
        for e in ev.iter().filter(|e| e.e == "kia" || e.e == "destroyed") {
            let Some(id) = e.num("id").map(|x| x as u64) else { continue };
            if !self.ground_dead.insert(id) {
                continue;
            }
            let (side, kind) = side_kind(id)
                .unwrap_or_else(|| (e.num("side").unwrap_or(0.0) as u8, text(e, "kind").unwrap_or_else(|| "?".into())));
            let last = self.ground.remove(&id);
            self.add(side, format!("ground {kind}"), last.as_ref(), now);
        }
    }
}
