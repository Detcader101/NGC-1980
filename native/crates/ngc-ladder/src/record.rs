//! The records, as data: an entrant, an event, a result. Each is one JSON object with `"record"` (its type) and
//! `"format"` (this crate's [`FORMAT_VERSION`]). Fields this reader does not know are kept in `extra` and written back,
//! so a record read and written again by an older tool loses nothing a newer one added.
//!
//! **The written form is canonical**: keys sorted (serde_json's map without `preserve_order` is a `BTreeMap`), two-space
//! indentation, a newline at the end, numbers as serde_json prints them (shortest round-trip form; the workspace's
//! `float_roundtrip` makes reading them exact). So writing, reading and writing again gives the same bytes.

use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

/// The format of the records this crate writes. A reader refuses a record of a newer format (it could misread it).
pub const FORMAT_VERSION: u64 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordError(pub String);

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RecordError {}

fn err<T>(msg: impl Into<String>) -> Result<T, RecordError> {
    Err(RecordError(msg.into()))
}

// ---------------------------------------------------------------------------------------------------------------
// Field helpers: each takes a key out of the map (what is left is `extra`).

fn take(m: &mut Map<String, Value>, k: &str) -> Option<Value> {
    match m.remove(k) {
        Some(Value::Null) | None => None,
        Some(v) => Some(v),
    }
}

fn req_str(m: &mut Map<String, Value>, k: &str, what: &str) -> Result<String, RecordError> {
    match take(m, k) {
        Some(Value::String(s)) if !s.is_empty() => Ok(s),
        Some(_) => err(format!("{what}: \"{k}\" must be a non-empty string")),
        None => err(format!("{what}: \"{k}\" is missing")),
    }
}

fn opt_str(m: &mut Map<String, Value>, k: &str, what: &str) -> Result<Option<String>, RecordError> {
    match take(m, k) {
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => err(format!("{what}: \"{k}\" must be a string")),
        None => Ok(None),
    }
}

fn num(v: &Value, k: &str, what: &str) -> Result<f64, RecordError> {
    match v.as_f64() {
        Some(x) if x.is_finite() => Ok(x),
        _ => err(format!("{what}: \"{k}\" must be a finite number")),
    }
}

fn req_f64(m: &mut Map<String, Value>, k: &str, what: &str) -> Result<f64, RecordError> {
    match take(m, k) {
        Some(v) => num(&v, k, what),
        None => err(format!("{what}: \"{k}\" is missing")),
    }
}

fn opt_f64(m: &mut Map<String, Value>, k: &str, what: &str) -> Result<Option<f64>, RecordError> {
    match take(m, k) {
        Some(v) => num(&v, k, what).map(Some),
        None => Ok(None),
    }
}

fn req_u64(m: &mut Map<String, Value>, k: &str, what: &str) -> Result<u64, RecordError> {
    match take(m, k) {
        Some(v) => v.as_u64().map_or_else(|| err(format!("{what}: \"{k}\" must be a whole number >= 0")), Ok),
        None => err(format!("{what}: \"{k}\" is missing")),
    }
}

fn opt_u64(m: &mut Map<String, Value>, k: &str, what: &str) -> Result<Option<u64>, RecordError> {
    match take(m, k) {
        Some(v) => {
            v.as_u64().map_or_else(|| err(format!("{what}: \"{k}\" must be a whole number >= 0")), |x| Ok(Some(x)))
        }
        None => Ok(None),
    }
}

fn opt_obj(m: &mut Map<String, Value>, k: &str, what: &str) -> Result<Option<Map<String, Value>>, RecordError> {
    match take(m, k) {
        Some(Value::Object(o)) => Ok(Some(o)),
        Some(_) => err(format!("{what}: \"{k}\" must be an object")),
        None => Ok(None),
    }
}

fn f(x: f64) -> Value {
    Value::from(x)
}

/// `extra` first, then the known fields over it: a known field always wins.
fn with_extra(extra: &Map<String, Value>, known: Vec<(&str, Value)>) -> Value {
    let mut m = extra.clone();
    for (k, v) in known {
        m.insert(k.to_string(), v);
    }
    Value::Object(m)
}

fn put_opt<T: Into<Value>>(v: &mut Vec<(&'static str, Value)>, k: &'static str, x: Option<T>) {
    if let Some(x) = x {
        v.push((k, x.into()));
    }
}

fn head(m: &mut Map<String, Value>, kind: &str) -> Result<(), RecordError> {
    let what = format!("{kind} record");
    let r = req_str(m, "record", &what)?;
    if r != kind {
        return err(format!("expected a \"{kind}\" record, found \"{r}\""));
    }
    let fv = req_u64(m, "format", &what)?;
    if fv > FORMAT_VERSION {
        return err(format!("{what}: format {fv} is newer than this reader ({FORMAT_VERSION})"));
    }
    Ok(())
}

fn head_fields(kind: &str) -> Vec<(&'static str, Value)> {
    vec![("record", Value::from(kind)), ("format", Value::from(FORMAT_VERSION))]
}

// ---------------------------------------------------------------------------------------------------------------
// Entrant

/// What an entrant is. The pools of the standings follow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntrantKind {
    /// A person playing the game.
    Person,
    /// An agent run in the arena's own harness (the model the only variable).
    VerifiedAgent,
    /// An agent that brings its own harness.
    OpenAgent,
    /// A scripted player of fixed strength that only uses the public interface.
    Anchor,
}

impl EntrantKind {
    pub const ALL: [EntrantKind; 4] =
        [EntrantKind::Person, EntrantKind::VerifiedAgent, EntrantKind::OpenAgent, EntrantKind::Anchor];

    pub fn as_str(self) -> &'static str {
        match self {
            EntrantKind::Person => "person",
            EntrantKind::VerifiedAgent => "verified_agent",
            EntrantKind::OpenAgent => "open_agent",
            EntrantKind::Anchor => "anchor",
        }
    }

    pub fn parse(s: &str) -> Option<EntrantKind> {
        EntrantKind::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// The standings' pool this kind is listed in.
    pub fn pool(self) -> &'static str {
        match self {
            EntrantKind::Person => "people",
            EntrantKind::VerifiedAgent => "verified",
            EntrantKind::OpenAgent => "open",
            EntrantKind::Anchor => "anchors",
        }
    }
}

/// What an entrant declares about itself. A model's rating belongs to the exact model and harness version: a new
/// version is a new entrant (a new id).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Declared {
    pub model: Option<String>,
    pub model_version: Option<String>,
    pub harness: Option<String>,
    pub harness_version: Option<String>,
    /// Free key-value pairs (temperature, frame rate asked for, inner loop...), kept as written.
    pub settings: Map<String, Value>,
    pub extra: Map<String, Value>,
}

impl Declared {
    fn read(mut m: Map<String, Value>) -> Result<Declared, RecordError> {
        let w = "entrant.declares";
        Ok(Declared {
            model: opt_str(&mut m, "model", w)?,
            model_version: opt_str(&mut m, "model_version", w)?,
            harness: opt_str(&mut m, "harness", w)?,
            harness_version: opt_str(&mut m, "harness_version", w)?,
            settings: opt_obj(&mut m, "settings", w)?.unwrap_or_default(),
            extra: m,
        })
    }

    fn write(&self) -> Value {
        let mut k = Vec::new();
        put_opt(&mut k, "model", self.model.clone());
        put_opt(&mut k, "model_version", self.model_version.clone());
        put_opt(&mut k, "harness", self.harness.clone());
        put_opt(&mut k, "harness_version", self.harness_version.clone());
        if !self.settings.is_empty() {
            k.push(("settings", Value::Object(self.settings.clone())));
        }
        with_extra(&self.extra, k)
    }

    /// One line for a table: "model version / harness version".
    pub fn summary(&self) -> String {
        let mut s = String::new();
        if let Some(m) = &self.model {
            s.push_str(m);
            if let Some(v) = &self.model_version {
                s.push(' ');
                s.push_str(v);
            }
        }
        if let Some(h) = &self.harness {
            if !s.is_empty() {
                s.push_str(" / ");
            }
            s.push_str(h);
            if let Some(v) = &self.harness_version {
                s.push(' ');
                s.push_str(v);
            }
        }
        s
    }
}

/// A scripted anchor's fixed place on the scale: its rating is held there and never updated (that is what keeps the
/// scale from drifting: see the findings, "Anchors").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    pub rating: f64,
    pub rd: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entrant {
    /// Stable: a rating is keyed by it.
    pub id: String,
    pub name: String,
    pub kind: EntrantKind,
    pub declares: Declared,
    /// Only for an anchor: its rating is pinned here.
    pub pin: Option<Pin>,
    pub extra: Map<String, Value>,
}

impl Entrant {
    pub fn new(id: &str, name: &str, kind: EntrantKind) -> Entrant {
        Entrant { id: id.into(), name: name.into(), kind, declares: Declared::default(), pin: None, extra: Map::new() }
    }

    pub fn from_json(v: &Value) -> Result<Entrant, RecordError> {
        let Some(mut m) = v.as_object().cloned() else { return err("an entrant record must be an object") };
        head(&mut m, "entrant")?;
        let w = "entrant";
        let id = req_str(&mut m, "id", w)?;
        let name = req_str(&mut m, "name", w)?;
        let ks = req_str(&mut m, "kind", w)?;
        let Some(kind) = EntrantKind::parse(&ks) else { return err(format!("entrant {id}: unknown kind \"{ks}\"")) };
        let declares = Declared::read(opt_obj(&mut m, "declares", w)?.unwrap_or_default())?;
        let pin = match opt_obj(&mut m, "pin", w)? {
            Some(mut p) => {
                let rating = req_f64(&mut p, "rating", "entrant.pin")?;
                let rd = req_f64(&mut p, "rd", "entrant.pin")?;
                if !p.is_empty() {
                    return err(format!("entrant {id}: unknown fields in \"pin\""));
                }
                if kind != EntrantKind::Anchor {
                    return err(format!("entrant {id}: only an anchor may be pinned"));
                }
                if rd <= 0.0 {
                    return err(format!("entrant {id}: a pin's rd must be > 0"));
                }
                Some(Pin { rating, rd })
            }
            None => None,
        };
        Ok(Entrant { id, name, kind, declares, pin, extra: m })
    }

    pub fn to_json(&self) -> Value {
        let mut k = head_fields("entrant");
        k.push(("id", self.id.clone().into()));
        k.push(("name", self.name.clone().into()));
        k.push(("kind", self.kind.as_str().into()));
        k.push(("declares", self.declares.write()));
        if let Some(p) = self.pin {
            let mut pm = Map::new();
            pm.insert("rating".into(), f(p.rating));
            pm.insert("rd".into(), f(p.rd));
            k.push(("pin", Value::Object(pm)));
        }
        with_extra(&self.extra, k)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Event

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventKind {
    /// Every entrant plays alone on a seed (E0, E1): one record an attempt, one seat.
    Trial,
    /// Sides in one world (E2 onward): one record a leg, two or more sides.
    Match,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::Trial => "trial",
            EventKind::Match => "match",
        }
    }
}

/// Which way a score is better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Better {
    Higher,
    Lower,
}

impl Better {
    pub fn as_str(self) -> &'static str {
        match self {
            Better::Higher => "higher",
            Better::Lower => "lower",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub id: String,
    pub name: String,
    /// The rating class: a rating belongs to (entrant, class). Events of one class share a scale.
    pub class: String,
    pub kind: EventKind,
    /// The rules' version: a result of another version is not of this event (it is rejected).
    pub rules: String,
    pub better: Better,
    /// Two scores this close (or closer) are a draw (trials).
    pub draw_margin: f64,
    /// The sides' names for a match (e.g. `["blue", "red"]`); empty for a trial.
    pub sides: Vec<String>,
    pub extra: Map<String, Value>,
}

impl Event {
    pub fn from_json(v: &Value) -> Result<Event, RecordError> {
        let Some(mut m) = v.as_object().cloned() else { return err("an event record must be an object") };
        head(&mut m, "event")?;
        let w = "event";
        let id = req_str(&mut m, "id", w)?;
        let name = opt_str(&mut m, "name", w)?.unwrap_or_else(|| id.clone());
        let class = opt_str(&mut m, "class", w)?.unwrap_or_else(|| id.clone());
        let kind = match req_str(&mut m, "kind", w)?.as_str() {
            "trial" => EventKind::Trial,
            "match" => EventKind::Match,
            o => return err(format!("event {id}: unknown kind \"{o}\"")),
        };
        let rules = req_str(&mut m, "rules", w)?;
        let better = match req_str(&mut m, "better", w)?.as_str() {
            "higher" => Better::Higher,
            "lower" => Better::Lower,
            o => return err(format!("event {id}: \"better\" must be \"higher\" or \"lower\", found \"{o}\"")),
        };
        let draw_margin = opt_f64(&mut m, "draw_margin", w)?.unwrap_or(0.0);
        if draw_margin < 0.0 {
            return err(format!("event {id}: draw_margin < 0"));
        }
        let sides = match take(&mut m, "sides") {
            Some(Value::Array(a)) => {
                let mut s = Vec::new();
                for x in a {
                    match x {
                        Value::String(x) if !x.is_empty() && !s.contains(&x) => s.push(x),
                        _ => return err(format!("event {id}: \"sides\" must be distinct non-empty strings")),
                    }
                }
                s
            }
            Some(_) => return err(format!("event {id}: \"sides\" must be an array")),
            None => Vec::new(),
        };
        if kind == EventKind::Match && sides.len() < 2 {
            return err(format!("event {id}: a match names at least two sides"));
        }
        Ok(Event { id, name, class, kind, rules, better, draw_margin, sides, extra: m })
    }

    pub fn to_json(&self) -> Value {
        let mut k = head_fields("event");
        k.push(("id", self.id.clone().into()));
        k.push(("name", self.name.clone().into()));
        k.push(("class", self.class.clone().into()));
        k.push(("kind", self.kind.as_str().into()));
        k.push(("rules", self.rules.clone().into()));
        k.push(("better", self.better.as_str().into()));
        k.push(("draw_margin", f(self.draw_margin)));
        if !self.sides.is_empty() {
            k.push(("sides", Value::from(self.sides.clone())));
        }
        with_extra(&self.extra, k)
    }

    /// `a` is better than `b` by more than the margin: Some(1.0); worse: Some(0.0); a draw: Some(0.5).
    pub fn compare(&self, a: f64, b: f64) -> f64 {
        let d = match self.better {
            Better::Higher => a - b,
            Better::Lower => b - a,
        };
        if d.abs() <= self.draw_margin {
            0.5
        } else if d > 0.0 {
            1.0
        } else {
            0.0
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Result

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    /// Played to its end (a crash or a timeout inside the rules is complete: the mode scored it).
    Complete,
    /// Not to be counted (the server failed, a seat never connected): kept, shown, never rated.
    Void,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Complete => "complete",
            Status::Void => "void",
        }
    }
}

/// From a frame to the action that answers it, and how many actions a minute (one seat, one record).
#[derive(Clone, Debug, PartialEq)]
pub struct Delay {
    pub median_ms: f64,
    pub p95_ms: f64,
    pub actions_per_min: f64,
    pub extra: Map<String, Value>,
}

/// What a seat reported it cost (an agent's tokens and money). Absent when it did not report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cost {
    pub usd: Option<f64>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub extra: Map<String, Value>,
}

/// One entrant's seat in a result.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub entrant: String,
    /// The side it played (`"solo"` in a trial).
    pub side: String,
    /// The mode's score for this seat.
    pub score: f64,
    /// The score's named parts (kills by cause, zones taken, passengers delivered, losses...).
    pub parts: BTreeMap<String, f64>,
    pub delay: Option<Delay>,
    pub cost: Option<Cost>,
    pub extra: Map<String, Value>,
}

impl Seat {
    pub fn new(entrant: &str, side: &str, score: f64) -> Seat {
        Seat {
            entrant: entrant.into(),
            side: side.into(),
            score,
            parts: BTreeMap::new(),
            delay: None,
            cost: None,
            extra: Map::new(),
        }
    }

    fn read(v: Value) -> Result<Seat, RecordError> {
        let Value::Object(mut m) = v else { return err("result.entrants[]: must be objects") };
        let w = "result.entrants[]";
        let entrant = req_str(&mut m, "entrant", w)?;
        let side = req_str(&mut m, "side", w)?;
        let score = req_f64(&mut m, "score", w)?;
        let mut parts = BTreeMap::new();
        for (k, v) in opt_obj(&mut m, "parts", w)?.unwrap_or_default() {
            parts.insert(k.clone(), num(&v, &k, "result.entrants[].parts")?);
        }
        let delay = match opt_obj(&mut m, "delay", w)? {
            Some(mut d) => {
                let w = "result.entrants[].delay";
                Some(Delay {
                    median_ms: req_f64(&mut d, "median_ms", w)?,
                    p95_ms: req_f64(&mut d, "p95_ms", w)?,
                    actions_per_min: req_f64(&mut d, "actions_per_min", w)?,
                    extra: d,
                })
            }
            None => None,
        };
        let cost = match opt_obj(&mut m, "cost", w)? {
            Some(mut c) => {
                let w = "result.entrants[].cost";
                Some(Cost {
                    usd: opt_f64(&mut c, "usd", w)?,
                    tokens_in: opt_u64(&mut c, "tokens_in", w)?,
                    tokens_out: opt_u64(&mut c, "tokens_out", w)?,
                    extra: c,
                })
            }
            None => None,
        };
        Ok(Seat { entrant, side, score, parts, delay, cost, extra: m })
    }

    fn write(&self) -> Value {
        let mut k: Vec<(&str, Value)> = vec![
            ("entrant", self.entrant.clone().into()),
            ("side", self.side.clone().into()),
            ("score", f(self.score)),
        ];
        if !self.parts.is_empty() {
            let pm: Map<String, Value> = self.parts.iter().map(|(k, v)| (k.clone(), f(*v))).collect();
            k.push(("parts", Value::Object(pm)));
        }
        if let Some(d) = &self.delay {
            k.push((
                "delay",
                with_extra(
                    &d.extra,
                    vec![
                        ("median_ms", f(d.median_ms)),
                        ("p95_ms", f(d.p95_ms)),
                        ("actions_per_min", f(d.actions_per_min)),
                    ],
                ),
            ));
        }
        if let Some(c) = &self.cost {
            let mut ck = Vec::new();
            put_opt(&mut ck, "usd", c.usd);
            put_opt(&mut ck, "tokens_in", c.tokens_in);
            put_opt(&mut ck, "tokens_out", c.tokens_out);
            k.push(("cost", with_extra(&c.extra, ck)));
        }
        with_extra(&self.extra, k)
    }
}

/// How a result ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// A match: the winning side, or None for a draw. A trial: None (the score decides).
    pub winner: Option<String>,
    /// Why it ended, in the mode's words ("all zones held", "landed on the pad", "time", "crashed").
    pub reason: String,
    pub extra: Map<String, Value>,
}

/// One record a trial attempt, or one a match leg.
#[derive(Clone, Debug, PartialEq)]
pub struct ResultRecord {
    /// Unique and stable (a runner makes it from tournament, pairing, leg, attempt).
    pub id: String,
    pub event: String,
    /// Must equal the event's rules version.
    pub rules: String,
    pub seed: u64,
    /// The build's hash.
    pub build: String,
    /// The rating period it belongs to (set by the runner; periods are explicit).
    pub period: u64,
    pub tournament: Option<String>,
    /// A match's pairing: its legs share this id, the seed and the entrants, with the sides swapped.
    pub pairing: Option<String>,
    /// This leg (1-based) of `legs`.
    pub leg: Option<u64>,
    pub legs: Option<u64>,
    /// A trial's attempt (1-based) on its seed.
    pub attempt: Option<u64>,
    pub status: Status,
    pub seats: Vec<Seat>,
    pub outcome: Outcome,
    /// The match's length in simulated seconds.
    pub length_s: f64,
    /// The simulation's digest at the end (a re-run must reproduce it).
    pub digest: String,
    /// Where the replay is.
    pub replay: Option<String>,
    pub extra: Map<String, Value>,
}

impl ResultRecord {
    pub fn from_json(v: &Value) -> Result<ResultRecord, RecordError> {
        let Some(mut m) = v.as_object().cloned() else { return err("a result record must be an object") };
        head(&mut m, "result")?;
        let w = "result";
        let id = req_str(&mut m, "id", w)?;
        let w2 = format!("result {id}");
        let w = w2.as_str();
        let event = req_str(&mut m, "event", w)?;
        let rules = req_str(&mut m, "rules", w)?;
        let seed = req_u64(&mut m, "seed", w)?;
        let build = req_str(&mut m, "build", w)?;
        let period = req_u64(&mut m, "period", w)?;
        let tournament = opt_str(&mut m, "tournament", w)?;
        let pairing = opt_str(&mut m, "pairing", w)?;
        let leg = opt_u64(&mut m, "leg", w)?;
        let legs = opt_u64(&mut m, "legs", w)?;
        let attempt = opt_u64(&mut m, "attempt", w)?;
        let status = match req_str(&mut m, "status", w)?.as_str() {
            "complete" => Status::Complete,
            "void" => Status::Void,
            o => return err(format!("{w}: unknown status \"{o}\"")),
        };
        let seats = match take(&mut m, "entrants") {
            Some(Value::Array(a)) => a.into_iter().map(Seat::read).collect::<Result<Vec<_>, _>>()?,
            _ => return err(format!("{w}: \"entrants\" must be an array")),
        };
        let Some(mut om) = opt_obj(&mut m, "outcome", w)? else { return err(format!("{w}: \"outcome\" is missing")) };
        let outcome = Outcome {
            winner: opt_str(&mut om, "winner", "result.outcome")?,
            reason: opt_str(&mut om, "reason", "result.outcome")?.unwrap_or_default(),
            extra: om,
        };
        let length_s = req_f64(&mut m, "length_s", w)?;
        let digest = req_str(&mut m, "digest", w)?;
        let replay = opt_str(&mut m, "replay", w)?;
        Ok(ResultRecord {
            id,
            event,
            rules,
            seed,
            build,
            period,
            tournament,
            pairing,
            leg,
            legs,
            attempt,
            status,
            seats,
            outcome,
            length_s,
            digest,
            replay,
            extra: m,
        })
    }

    pub fn to_json(&self) -> Value {
        let mut k = head_fields("result");
        k.push(("id", self.id.clone().into()));
        k.push(("event", self.event.clone().into()));
        k.push(("rules", self.rules.clone().into()));
        k.push(("seed", self.seed.into()));
        k.push(("build", self.build.clone().into()));
        k.push(("period", self.period.into()));
        put_opt(&mut k, "tournament", self.tournament.clone());
        put_opt(&mut k, "pairing", self.pairing.clone());
        put_opt(&mut k, "leg", self.leg);
        put_opt(&mut k, "legs", self.legs);
        put_opt(&mut k, "attempt", self.attempt);
        k.push(("status", self.status.as_str().into()));
        k.push(("entrants", Value::Array(self.seats.iter().map(Seat::write).collect())));
        let mut ok = Vec::new();
        put_opt(&mut ok, "winner", self.outcome.winner.clone());
        ok.push(("reason", self.outcome.reason.clone().into()));
        k.push(("outcome", with_extra(&self.outcome.extra, ok)));
        k.push(("length_s", f(self.length_s)));
        k.push(("digest", self.digest.clone().into()));
        put_opt(&mut k, "replay", self.replay.clone());
        with_extra(&self.extra, k)
    }

    pub fn seat(&self, entrant: &str) -> Option<&Seat> {
        self.seats.iter().find(|s| s.entrant == entrant)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Any record

#[derive(Clone, Debug, PartialEq)]
pub enum Record {
    Entrant(Entrant),
    Event(Event),
    Result(ResultRecord),
}

impl Record {
    pub fn from_json(v: &Value) -> Result<Record, RecordError> {
        match v.get("record").and_then(Value::as_str) {
            Some("entrant") => Entrant::from_json(v).map(Record::Entrant),
            Some("event") => Event::from_json(v).map(Record::Event),
            Some("result") => ResultRecord::from_json(v).map(Record::Result),
            Some(o) => err(format!("unknown record type \"{o}\"")),
            None => err("not a record: no \"record\" field"),
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Record::Entrant(e) => e.to_json(),
            Record::Event(e) => e.to_json(),
            Record::Result(r) => r.to_json(),
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Record::Entrant(e) => &e.id,
            Record::Event(e) => &e.id,
            Record::Result(r) => &r.id,
        }
    }

    /// The canonical bytes (see the module's comment).
    pub fn to_canonical(&self) -> String {
        canonical(&self.to_json())
    }

    /// One record (an object) or several (an array of objects).
    pub fn parse_all(text: &str) -> Result<Vec<Record>, RecordError> {
        let v: Value = serde_json::from_str(text).map_err(|e| RecordError(format!("not JSON: {e}")))?;
        match v {
            Value::Array(a) => a.iter().map(Record::from_json).collect(),
            v => Record::from_json(&v).map(|r| vec![r]),
        }
    }
}

/// The canonical text of a JSON value: sorted keys, two-space indentation, a final newline.
pub fn canonical(v: &Value) -> String {
    let mut s = serde_json::to_string_pretty(v).expect("a serde_json::Value always serialises");
    s.push('\n');
    s
}

/// A file that could not be read as records, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadFile {
    pub file: String,
    pub why: String,
}

/// Every `*.json` file directly in `dir` (one record, or an array of records, a file). The order of the returned
/// records is the files' names in byte order, but nothing downstream depends on it (the ledger sorts).
pub fn load_dir(dir: &Path) -> std::io::Result<(Vec<Record>, Vec<BadFile>)> {
    let mut names: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json"))
        .collect();
    names.sort();
    load_files(&names)
}

/// The same for a given list of files, in the given order.
pub fn load_files(files: &[std::path::PathBuf]) -> std::io::Result<(Vec<Record>, Vec<BadFile>)> {
    let mut recs = Vec::new();
    let mut bad = Vec::new();
    for p in files {
        let text = std::fs::read_to_string(p)?;
        match Record::parse_all(&text) {
            Ok(mut r) => recs.append(&mut r),
            Err(e) => bad.push(BadFile { file: p.display().to_string(), why: e.0 }),
        }
    }
    Ok((recs, bad))
}
