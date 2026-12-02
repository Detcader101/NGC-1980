//! (modes2) A match's record ([`MatchRecord`]): what a ladder rates and what a replay is checked against
//! (`docs/ngc1980/ARENA.md`, F9). Plain JSON (`serde_json`; serde's derive is not a workspace dependency): written
//! by [`MatchRecord::to_json`] / [`MatchRecord::to_bytes`] with every key in a fixed order, read back by
//! [`MatchRecord::from_json`]. The same war seed, definition and inputs give the same bytes.
use std::collections::BTreeMap;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::def::side_name;
use crate::intake::KillRow;
use crate::state::{ModeState, Outcome};

/// The record's format (a reader refuses another).
pub const RECORD_FORMAT: u64 = 1;

/// The war at the end of the match.
#[derive(Clone, Debug, PartialEq)]
pub struct WarEnd {
    /// The war's time (s) and steps.
    pub time: f64,
    pub steps: u64,
    /// `ngc_sim::check::digest` (simbench's determinism digest) as 16 hex digits.
    pub digest: String,
    /// The war's own end, if it ended (result, why).
    pub over: Option<(String, String)>,
}
impl WarEnd {
    /// The war held as a [`ngc_sim::Sim`] (on a threaded war: `war.call(|s| WarEnd::of(s))`).
    pub fn of(sim: &ngc_sim::Sim) -> WarEnd {
        WarEnd {
            time: sim.time(),
            steps: sim.steps(),
            digest: format!("{:016x}", ngc_sim::check::digest(sim)),
            over: sim.over().map(|(a, b)| (a.to_string(), b.to_string())),
        }
    }
}

/// A take or a neutralisation of a zone.
#[derive(Clone, Debug, PartialEq)]
pub struct TakeRecord {
    /// The match's time (s).
    pub t: f64,
    pub side: u8,
    /// False: neutralised (the holder lost it).
    pub taken: bool,
}

/// A zone over the match.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneRecord {
    pub name: String,
    pub island: Option<usize>,
    /// Who held it at the end.
    pub holder: u8,
    pub takes: Vec<TakeRecord>,
}

/// An event's count and points (`count` of `event` scored `points` in all).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EventRecord {
    pub count: f64,
    pub points: f64,
}

/// A side's score and every event of the side counted (scored or not: `lost:<class>` too).
#[derive(Clone, Debug, PartialEq)]
pub struct SideRecord {
    pub side: u8,
    pub name: String,
    pub score: f64,
    pub events: BTreeMap<String, EventRecord>,
}

/// A seat's own score (today the one player: the war's AI scores by side only, because the kill table counts by
/// side; see the findings, "The commander's seat").
#[derive(Clone, Debug, PartialEq)]
pub struct ManRecord {
    pub seat: String,
    pub side: u8,
    pub score: f64,
    pub events: BTreeMap<String, EventRecord>,
}

/// A match's record.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchRecord {
    pub format: u64,
    /// The program's build (its git head: the caller says it) and this crate's version.
    pub build: String,
    pub crate_version: String,
    /// The mode's name, its definition's SHA-256 (of the definition's JSON as `serde_json` writes it) and the
    /// definition itself (a record replays without the build's built-ins).
    pub mode: String,
    pub def_sha256: String,
    pub def: Value,
    /// The war's seed.
    pub seed: u32,
    pub zones: Vec<ZoneRecord>,
    /// Side 1, then side 2.
    pub sides: Vec<SideRecord>,
    pub men: Vec<ManRecord>,
    /// The losses of the match by the war's kill table (side lost, what, to what, by side, n): what was lost before
    /// the match is not in it.
    pub kills: Vec<KillRow>,
    /// None: the match had not ended when it was recorded.
    pub outcome: Option<Outcome>,
    /// The match's length (s): to its outcome, or to the record.
    pub length_s: f64,
    pub war: WarEnd,
    /// The commands the mode gave the war.
    pub commands: u64,
}

/// The SHA-256 of a definition (hex).
pub fn def_sha256(def: &Value) -> String {
    let h = Sha256::digest(serde_json::to_string(def).unwrap_or_default().as_bytes());
    h.iter().map(|b| format!("{b:02x}")).collect()
}

fn num(x: f64) -> Value {
    if x.is_finite() { json!(x) } else { Value::Null }
}

impl MatchRecord {
    /// The record of match `m` (ended or not) on a war of seed `seed` that stands as `war` says, from a program of
    /// build `build`.
    pub fn new(m: &ModeState, build: &str, seed: u32, war: WarEnd) -> MatchRecord {
        let zones = m
            .zones
            .iter()
            .enumerate()
            .map(|(k, z)| ZoneRecord {
                name: z.name.clone(),
                island: z.island,
                holder: z.holder,
                takes: m
                    .takes
                    .iter()
                    .filter(|e| e.zone == k)
                    .map(|e| TakeRecord { t: e.t, side: e.side, taken: e.taken })
                    .collect(),
            })
            .collect();
        let mut sides: Vec<SideRecord> = [1u8, 2]
            .iter()
            .map(|&s| SideRecord {
                side: s,
                name: side_name(s).to_string(),
                score: m.scores[s as usize - 1],
                events: BTreeMap::new(),
            })
            .collect();
        let mut man = BTreeMap::new();
        for (k, t) in &m.tally {
            let (side, event) = k.split_once(' ').unwrap_or(("0", k));
            let s: u8 = side.parse().unwrap_or(0);
            if s == 1 || s == 2 {
                sides[s as usize - 1].events.insert(event.to_string(), EventRecord { count: t.count, points: t.side });
            }
            if t.mine != 0.0 || t.man != 0.0 {
                man.insert(event.to_string(), EventRecord { count: t.mine, points: t.man });
            }
        }
        let men = vec![ManRecord { seat: "player".into(), side: 1, score: m.player, events: man }];
        let mut kills = Vec::new();
        for (key, &n) in &m.kills_seen {
            let n0 = m.kills_at_start.get(key).copied().unwrap_or(0);
            if n > n0 {
                let mut p = key.splitn(4, '|');
                let side = p.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                let what = p.next().unwrap_or("").to_string();
                let cause = p.next().unwrap_or("").to_string();
                let by = p.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                kills.push(KillRow { side, what, cause, by, n: n - n0 });
            }
        }
        MatchRecord {
            format: RECORD_FORMAT,
            build: build.to_string(),
            crate_version: env!("CARGO_PKG_VERSION").to_string(),
            mode: m.def.name.clone(),
            def_sha256: def_sha256(&m.def.source),
            def: m.def.source.clone(),
            seed,
            zones,
            sides,
            men,
            kills,
            outcome: m.outcome.clone(),
            length_s: m.outcome.as_ref().map_or(m.clock(), |o| o.t),
            war,
            commands: m.commands,
        }
    }

    /// The record of match `m` on a war held as a [`ngc_sim::Sim`] of seed `seed`.
    pub fn of_sim(m: &ModeState, sim: &ngc_sim::Sim, build: &str, seed: u32) -> MatchRecord {
        MatchRecord::new(m, build, seed, WarEnd::of(sim))
    }

    /// The record as JSON (keys in a fixed order).
    pub fn to_json(&self) -> Value {
        let events = |e: &BTreeMap<String, EventRecord>| -> Value {
            Value::Object(e.iter().map(|(k, v)| (k.clone(), json!([num(v.count), num(v.points)]))).collect())
        };
        json!({
            "format": self.format,
            "build": self.build,
            "crate_version": self.crate_version,
            "mode": self.mode,
            "def_sha256": self.def_sha256,
            "def": self.def,
            "seed": self.seed,
            "zones": self.zones.iter().map(|z| json!({
                "name": z.name, "island": z.island, "holder": z.holder,
                "takes": z.takes.iter().map(|t| json!([num(t.t), t.side, t.taken])).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "sides": self.sides.iter().map(|s| json!({
                "side": s.side, "name": s.name, "score": num(s.score), "events": events(&s.events),
            })).collect::<Vec<_>>(),
            "men": self.men.iter().map(|m| json!({
                "seat": m.seat, "side": m.side, "score": num(m.score), "events": events(&m.events),
            })).collect::<Vec<_>>(),
            "kills": self.kills.iter().map(|k| json!([k.side, k.what, k.cause, k.by, k.n])).collect::<Vec<_>>(),
            "outcome": self.outcome.as_ref().map(|o| json!({ "winner": o.winner, "why": o.why, "t": num(o.t) })),
            "length_s": num(self.length_s),
            "war": {
                "time": num(self.war.time), "steps": self.war.steps, "digest": self.war.digest,
                "over": self.war.over.as_ref().map(|(r, w)| json!([r, w])),
            },
            "commands": self.commands,
        })
    }

    /// The record as one line of JSON text (the bytes a ladder stores and compares).
    pub fn to_bytes(&self) -> String {
        serde_json::to_string(&self.to_json()).unwrap_or_default()
    }

    /// A record read back from [`MatchRecord::to_json`].
    pub fn from_json(v: &Value) -> Result<MatchRecord, String> {
        let f = |x: &Value| -> Result<f64, String> {
            if x.is_null() { Ok(f64::INFINITY) } else { x.as_f64().ok_or_else(|| format!("not a number: {x}")) }
        };
        let s = |x: &Value| x.as_str().map(str::to_string).ok_or_else(|| format!("not text: {x}"));
        let u = |x: &Value| x.as_u64().ok_or_else(|| format!("not a whole number: {x}"));
        let events = |x: &Value| -> Result<BTreeMap<String, EventRecord>, String> {
            let mut out = BTreeMap::new();
            for (k, e) in x.as_object().ok_or("events")? {
                out.insert(k.clone(), EventRecord { count: f(&e[0])?, points: f(&e[1])? });
            }
            Ok(out)
        };
        if u(&v["format"])? != RECORD_FORMAT {
            return Err(format!("record format {} (this build reads {RECORD_FORMAT})", v["format"]));
        }
        let mut zones = Vec::new();
        for z in v["zones"].as_array().ok_or("zones")? {
            let mut takes = Vec::new();
            for t in z["takes"].as_array().ok_or("takes")? {
                takes.push(TakeRecord { t: f(&t[0])?, side: u(&t[1])? as u8, taken: t[2].as_bool().ok_or("taken")? });
            }
            zones.push(ZoneRecord {
                name: s(&z["name"])?,
                island: z["island"].as_u64().map(|i| i as usize),
                holder: u(&z["holder"])? as u8,
                takes,
            });
        }
        let mut sides = Vec::new();
        for x in v["sides"].as_array().ok_or("sides")? {
            sides.push(SideRecord {
                side: u(&x["side"])? as u8,
                name: s(&x["name"])?,
                score: f(&x["score"])?,
                events: events(&x["events"])?,
            });
        }
        let mut men = Vec::new();
        for x in v["men"].as_array().ok_or("men")? {
            men.push(ManRecord {
                seat: s(&x["seat"])?,
                side: u(&x["side"])? as u8,
                score: f(&x["score"])?,
                events: events(&x["events"])?,
            });
        }
        let mut kills = Vec::new();
        for k in v["kills"].as_array().ok_or("kills")? {
            kills.push(KillRow {
                side: u(&k[0])? as u8,
                what: s(&k[1])?,
                cause: s(&k[2])?,
                by: u(&k[3])? as u8,
                n: u(&k[4])? as u32,
            });
        }
        let outcome = match &v["outcome"] {
            Value::Null => None,
            o => Some(Outcome { winner: u(&o["winner"])? as u8, why: s(&o["why"])?, t: f(&o["t"])? }),
        };
        let w = &v["war"];
        Ok(MatchRecord {
            format: RECORD_FORMAT,
            build: s(&v["build"])?,
            crate_version: s(&v["crate_version"])?,
            mode: s(&v["mode"])?,
            def_sha256: s(&v["def_sha256"])?,
            def: v["def"].clone(),
            seed: u(&v["seed"])? as u32,
            zones,
            sides,
            men,
            kills,
            outcome,
            length_s: f(&v["length_s"])?,
            war: WarEnd {
                time: f(&w["time"])?,
                steps: u(&w["steps"])?,
                digest: s(&w["digest"])?,
                over: match &w["over"] {
                    Value::Null => None,
                    o => Some((s(&o[0])?, s(&o[1])?)),
                },
            },
            commands: u(&v["commands"])?,
        })
    }

    /// One line for a table: the mode, the seed, the outcome and why, the length, the scores.
    pub fn line(&self) -> String {
        let who = match &self.outcome {
            Some(o) if o.winner == 0 => format!("a draw ({})", o.why),
            Some(o) => format!("{} ({})", side_name(o.winner), o.why),
            None => "no outcome".into(),
        };
        let c = self.length_s.max(0.0);
        format!(
            "{} seed {}: {who} at {:02}:{:02}; {} {:.0} / {} {:.0}",
            self.mode,
            self.seed,
            (c / 60.0).floor() as u64,
            (c % 60.0).floor() as u64,
            side_name(1),
            self.sides.first().map_or(0.0, |s| s.score),
            side_name(2),
            self.sides.get(1).map_or(0.0, |s| s.score)
        )
    }
}
