//! A mode as data: [`ModeDef`], read from JSON (`serde_json::Value` readers: serde is not a workspace dependency).
//!
//! Every number of a mode is in its definition; the built-in modes ([`crate::builtin`]) are JSON text in this crate.
//! Sides are the war's: 1 the TASK FORCE, 2 the RUNAWAY; in a definition a side is `1`, `2`, `"attacker"` or
//! `"defender"` (the chain's), read once.
use std::collections::BTreeMap;

use serde_json::Value;

/// A side's name for the feed and the score line.
pub fn side_name(side: u8) -> &'static str {
    match side {
        1 => "TASK FORCE",
        2 => "RUNAWAY",
        _ => "NOBODY",
    }
}

/// What a definition could not be read as (the path of the field and why).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefError(pub String);
impl std::fmt::Display for DefError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "mode definition: {}", self.0)
    }
}
impl std::error::Error for DefError {}
type R<T> = Result<T, DefError>;
fn err<T>(path: &str, why: &str) -> R<T> {
    Err(DefError(format!("{path}: {why}")))
}

/// A mode: zones, spawn sets, win conditions, a score table, and how it answers back to the war.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeDef {
    /// Its key (`advance`, `hold`, ...) and its title on the screen.
    pub name: String,
    pub title: String,
    /// Zones named one by one.
    pub zones: Vec<ZoneDef>,
    /// A chain of zones derived from the world (see [`ChainDef`]); its zones come after `zones`.
    pub chain: Option<ChainDef>,
    pub spawns: Vec<SpawnDef>,
    /// The first met decides the match; none: the match never ends by itself.
    pub wins: Vec<Win>,
    /// Event name -> points for the man (the player) and for his side.
    pub score: BTreeMap<String, Points>,
    pub lives: Option<Lives>,
    /// Orders the mode gives the war's AI (only what the war already knows how to send).
    pub orders: Vec<OrderDef>,
    /// Whether a zone on an island hands the island to its holder in the war.
    pub mirror: Mirror,
    /// (modes2) Whether the attach hands each mirrored zone's island to the zone's holder in the war (true: the war's
    /// consequences follow, an AA gun for the RUNAWAY on each; false: the war's owners stay as they are until a take).
    pub hand_over: bool,
    /// The JSON it was read from (kept verbatim: a saved match carries it).
    pub source: Value,
}

/// A zone named in the definition.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneDef {
    /// Shown as it is (`""`: the place's name).
    pub name: String,
    pub place: Place,
    /// Its radius (m) round the place.
    pub radius: f64,
    pub start: Start,
    pub rule: ZoneRule,
}

/// Where a zone is.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// An island's pad (by the island's name).
    Island(String),
    /// A point of the map.
    Point { x: f64, z: f64 },
    /// A hill chosen from the terrain ([`HillRule`]).
    Hill(HillRule),
    /// (modes2) The middle island's pad: of the islands that are neither side's headquarters (and, unless `caves`,
    /// not a cave), the one whose pad's distance to the farther headquarters' pad is least (the first of equals in
    /// the war's order). A zone the war's own landings fight over (its men exist at the islands' pads, not on a hill).
    Middle { caves: bool },
}

/// The hill: on a grid of `step` m within `within` m of the midpoint of the two sides' headquarters' pads, the
/// point of land (height over `min_h` m, slope to its four neighbours `step / 2` away at most `max_slope`) with the
/// greatest `height - fair * |distance to side 1's HQ - distance to side 2's HQ|`; the first of equals in the grid's
/// order (rows of z, then x, from the lowest).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HillRule {
    pub within: f64,
    pub step: f64,
    pub min_h: f64,
    pub max_slope: f64,
    pub fair: f64,
}

/// Who holds a zone at the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Neutral,
    Side(u8),
    /// The island's owner in the war when the mode is attached (a point: neutral).
    War,
}

/// How presence turns into progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneRule {
    /// Seconds of a full take from the other side's hold to one's own (from neutral: half of it) with a margin of one.
    pub take_s: f64,
    /// Whether a larger margin takes faster (the rate times the margin, at most `max_mult`).
    pub margin_speeds: bool,
    pub max_mult: f64,
    /// What an empty zone does.
    pub empty: Empty,
    /// Seconds of a full swing when it drifts.
    pub drift_s: f64,
    /// What a man counts inside: on foot; a ground vehicle (its crew); an aircraft landed (an aircraft in flight never).
    pub foot: f64,
    pub vehicle: f64,
    pub landed: f64,
}

/// An empty zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empty {
    /// Stays where it is.
    Stay,
    /// Drifts back to its holder's end (a neutral zone: to neutral).
    Holder,
    /// Drifts to neutral (and the holder loses it there).
    Neutral,
}

/// A chain derived from the world: from the attacker's headquarters to the defender's, through the islands, the
/// path that makes the sum of its legs' squares least (stepping stones before long legs), legs of at most `max_leg`
/// m between pads; the attacker's headquarters is his base (not a zone); every other island of the path is a zone,
/// held by the defender at the start, named `names[k]` and the island's name.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainDef {
    pub attacker: u8,
    pub max_leg: f64,
    pub radius: f64,
    /// A side may push zone k toward itself only if its neighbour on its own side of the chain is its own.
    pub lock: bool,
    pub rule: ZoneRule,
    pub names: Vec<String>,
    /// (modes2) Whether the path may pass through cave islands (`hq`, `fortress`). The war's TASK FORCE never lands on
    /// one (caves are the pilot's: "STEAL THE POD FROM THE CAVE"), so a chain the war's AI is to play avoids them.
    pub caves: bool,
    /// (modes2) Whether the defender's headquarters is the chain's last zone (true) or the defender's base beyond its
    /// last zone, as the attacker's headquarters is his (false).
    pub hq_zone: bool,
}
impl ChainDef {
    pub fn defender(&self) -> u8 {
        3 - self.attacker
    }
}

/// Where one side may come into the match and come back.
#[derive(Clone, Debug, PartialEq)]
pub struct SpawnDef {
    pub side: u8,
    pub points: Vec<SpawnAt>,
    /// Seconds from a death to the next spawn.
    pub delay_s: f64,
    /// Seconds a zone must be held without a break before it is a forward spawn.
    pub open_after_s: f64,
    /// A forward spawn is shut while its zone is contested.
    pub closed_contested: bool,
    /// The player chooses among the open points (false: the first open one).
    pub choose: bool,
}

/// A spawn point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpawnAt {
    /// The side's headquarters' pad (shut while a zone on it is held by another side).
    Base,
    /// The side's carrier while she lives.
    Carrier,
    /// A named island's pad (open while the side owns it in the war).
    Island(String),
    /// Every zone the side has held for `open_after_s`.
    Forward,
}

/// A zone named by a win condition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZoneRef {
    /// The last zone (the chain's last when there is a chain).
    Last,
    Name(String),
}

/// A win condition.
#[derive(Clone, Debug, PartialEq)]
pub enum Win {
    /// `side` wins when it holds the zone.
    Zone { side: u8, zone: ZoneRef },
    /// A side's hold clock: it runs while the side holds the zone (with men in it if `presence`); when not, it keeps,
    /// falls back, or resets; the first to `limit` s wins.
    Hold { zone: ZoneRef, limit: f64, presence: bool, decay: Decay },
    /// The first side to `limit` points wins.
    Score { limit: f64 },
    /// At `limit` s of the match: `then` decides.
    Time { limit: f64, then: OnTime },
    /// A side whose lives are spent loses ([`Lives`]).
    Lives,
    /// The war's own end decides (the campaign).
    War,
}

/// A hold clock that is not running.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decay {
    Keep,
    /// Falls back at `rate` s a second.
    Fall {
        rate: f64,
    },
    Reset,
}

/// Who wins on time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnTime {
    Side(u8),
    /// The higher side score (equal: a draw).
    Score,
    /// The longer hold clock (equal: the score; equal again: a draw).
    Hold,
    Draw,
}

/// Lives: each side's at the start and what a loss costs by class (`infantry`, `vehicle`, `aircraft`, `ship`, ...).
#[derive(Clone, Debug, PartialEq)]
pub struct Lives {
    pub start: [f64; 2],
    pub cost: BTreeMap<String, f64>,
}

/// Points for the man (the player, when the event is his) and for his side.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Points {
    pub man: f64,
    pub side: f64,
}

/// An order the mode gives: the TASK FORCE's commander's orders (side 1 only: the war has orders for side 1 only), or
/// a squad put down for either side (the mode's own reinforcements).
#[derive(Clone, Debug, PartialEq)]
pub struct OrderDef {
    pub side: u8,
    pub on: OrderOn,
    pub kind: OrderKind,
    /// Given again every `every_s` s while its reason stands (0: once per reason); a squad (a wave) at most once every
    /// `every_s` whatever its zone.
    pub every_s: f64,
    /// (modes2) Given only while the side's men counted in the zone (weighted, [`ZoneRule`]) are fewer than this: a
    /// garrison kept to a strength rather than grown without end. None: always.
    pub below: Option<f64>,
}

/// When an order is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderOn {
    /// The side's next zone to take (the first in the chain it may push and does not hold; without a chain, the
    /// first zone it does not hold).
    Next,
    /// (modes2) The zone the other side goes for next, while this side holds it (the defence's reinforcements).
    Defend,
}

/// What an order is, at the zone's island (a point: the island nearest it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderKind {
    /// `Order::SendDrone` (free of the store: `Sim::order_free`): a Sea Knight with 13 Marines. Side 1 only.
    Drone,
    /// `Order::SendEscort` (free): a CAP over it. Side 1 only.
    Escort,
    /// (modes2) `Sim::add_squad`: `men` of the side put down at the zone (the war lands them on the island nearest the
    /// point that is not a cave): a defence (`on: defend`) at its centre, an attack (`on: next`) at its rim on the
    /// side's own side (three quarters of the radius toward its base). Either side.
    Squad { men: u32 },
}

/// Whether the war's islands follow the mode's zones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirror {
    /// The mode keeps its zones to itself.
    None,
    /// A zone on an island taken or lost: the island changes hands in the war.
    Push,
    /// And the war's own capture of those islands is locked off for the match (`Sim::set_owner_lock`, sim5 R1): only
    /// the mode changes their owners.
    Hold,
}

// ---------------------------------------------------------------------------------------------- reading

fn num(v: &Value, path: &str, k: &str, d: Option<f64>) -> R<f64> {
    match v.get(k) {
        Some(Value::Number(n)) => Ok(n.as_f64().unwrap_or(0.0)),
        Some(_) => err(&format!("{path}.{k}"), "not a number"),
        None => d.map_or_else(|| err(&format!("{path}.{k}"), "missing"), Ok),
    }
}
fn flag(v: &Value, path: &str, k: &str, d: bool) -> R<bool> {
    match v.get(k) {
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => err(&format!("{path}.{k}"), "not true or false"),
        None => Ok(d),
    }
}
fn text<'a>(v: &'a Value, path: &str, k: &str, d: Option<&'a str>) -> R<&'a str> {
    match v.get(k) {
        Some(Value::String(s)) => Ok(s),
        Some(_) => err(&format!("{path}.{k}"), "not text"),
        None => d.map_or_else(|| err(&format!("{path}.{k}"), "missing"), Ok),
    }
}
fn list<'a>(v: &'a Value, path: &str, k: &str) -> R<&'a [Value]> {
    match v.get(k) {
        Some(Value::Array(a)) => Ok(a),
        Some(_) => err(&format!("{path}.{k}"), "not a list"),
        None => Ok(&[]),
    }
}
fn side_of(v: &Value, path: &str, attacker: Option<u8>) -> R<u8> {
    match v {
        Value::Number(n) if n.as_u64() == Some(1) || n.as_u64() == Some(2) => Ok(n.as_u64().unwrap() as u8),
        Value::String(s) if s == "attacker" || s == "defender" => match attacker {
            Some(a) => Ok(if s == "attacker" { a } else { 3 - a }),
            None => err(path, "an attacker or defender needs a chain"),
        },
        _ => err(path, "a side is 1, 2, \"attacker\" or \"defender\""),
    }
}

fn rule(v: &Value, path: &str) -> R<ZoneRule> {
    let empty = match text(v, path, "empty", Some("holder"))? {
        "stay" => Empty::Stay,
        "holder" => Empty::Holder,
        "neutral" => Empty::Neutral,
        _ => return err(&format!("{path}.empty"), "stay, holder or neutral"),
    };
    let r = ZoneRule {
        take_s: num(v, path, "take_s", Some(30.0))?,
        margin_speeds: flag(v, path, "margin_speeds", true)?,
        max_mult: num(v, path, "max_mult", Some(3.0))?,
        empty,
        drift_s: num(v, path, "drift_s", Some(90.0))?,
        foot: num(v, path, "foot", Some(1.0))?,
        vehicle: num(v, path, "vehicle", Some(2.0))?,
        landed: num(v, path, "landed", Some(0.0))?,
    };
    if r.take_s <= 0.0 || r.drift_s <= 0.0 || r.max_mult < 1.0 {
        return err(path, "take_s and drift_s above 0, max_mult at least 1");
    }
    Ok(r)
}

fn zone_ref(v: &Value, path: &str) -> R<ZoneRef> {
    match v {
        Value::String(s) if s == "last" => Ok(ZoneRef::Last),
        Value::String(s) => Ok(ZoneRef::Name(s.clone())),
        _ => err(path, "a zone is \"last\" or a zone's name"),
    }
}

fn win(v: &Value, path: &str, attacker: Option<u8>) -> R<Win> {
    if let Some(z) = v.get("zone") {
        return Ok(Win::Zone {
            side: side_of(v.get("side").unwrap_or(&Value::Null), path, attacker)?,
            zone: zone_ref(z, path)?,
        });
    }
    if let Some(z) = v.get("hold") {
        let decay = match text(v, path, "decay", Some("fall"))? {
            "keep" => Decay::Keep,
            "reset" => Decay::Reset,
            "fall" => Decay::Fall { rate: num(v, path, "fall_rate", Some(1.0))? },
            _ => return err(&format!("{path}.decay"), "keep, fall or reset"),
        };
        return Ok(Win::Hold {
            zone: zone_ref(z, path)?,
            limit: num(v, path, "limit", None)?,
            presence: flag(v, path, "presence", true)?,
            decay,
        });
    }
    if v.get("score").is_some() {
        return Ok(Win::Score { limit: num(v, path, "score", None)? });
    }
    if v.get("time").is_some() {
        let then = match v.get("then") {
            Some(Value::String(s)) if s == "score" => OnTime::Score,
            Some(Value::String(s)) if s == "hold" => OnTime::Hold,
            Some(Value::String(s)) if s == "draw" => OnTime::Draw,
            Some(s) => OnTime::Side(side_of(s, &format!("{path}.then"), attacker)?),
            None => OnTime::Score,
        };
        return Ok(Win::Time { limit: num(v, path, "time", None)?, then });
    }
    if v.get("lives").is_some() {
        return Ok(Win::Lives);
    }
    if v.get("war").is_some() {
        return Ok(Win::War);
    }
    err(path, "a win is one of zone, hold, score, time, lives, war")
}

fn points(v: &Value, path: &str) -> R<Points> {
    match v {
        Value::Array(a) if a.len() == 2 && a.iter().all(Value::is_number) => {
            Ok(Points { man: a[0].as_f64().unwrap(), side: a[1].as_f64().unwrap() })
        }
        Value::Object(_) => Ok(Points { man: num(v, path, "man", Some(0.0))?, side: num(v, path, "side", Some(0.0))? }),
        _ => err(path, "points are [man, side] or { man, side }"),
    }
}

impl ModeDef {
    /// Reads a definition from JSON text.
    pub fn parse(s: &str) -> R<ModeDef> {
        let v: Value = serde_json::from_str(s).map_err(|e| DefError(format!("not JSON: {e}")))?;
        ModeDef::from_json(&v)
    }

    /// Reads a definition (see the built-in ones in [`crate::builtin`] for every field).
    pub fn from_json(v: &Value) -> R<ModeDef> {
        if !v.is_object() {
            return err("mode", "not an object");
        }
        let name = text(v, "mode", "name", None)?.to_string();
        let title = text(v, "mode", "title", Some(&name))?.to_string();
        let chain = match v.get("chain") {
            None | Some(Value::Null) => None,
            Some(c) => {
                let p = "chain";
                let names = list(c, p, "names")?
                    .iter()
                    .map(|n| n.as_str().map(str::to_string).ok_or(DefError("chain.names: not text".into())))
                    .collect::<R<Vec<_>>>()?;
                Some(ChainDef {
                    attacker: side_of(c.get("attacker").unwrap_or(&Value::Null), "chain.attacker", None)?,
                    max_leg: num(c, p, "max_leg", Some(1600.0))?,
                    radius: num(c, p, "radius", Some(80.0))?,
                    lock: flag(c, p, "lock", true)?,
                    rule: rule(c.get("rule").unwrap_or(&Value::Null), "chain.rule")?,
                    names,
                    caves: flag(c, p, "caves", true)?,
                    hq_zone: flag(c, p, "hq_zone", true)?,
                })
            }
        };
        let att = chain.as_ref().map(|c| c.attacker);
        let mut zones = Vec::new();
        for (i, z) in list(v, "mode", "zones")?.iter().enumerate() {
            let p = format!("zones[{i}]");
            let place = if let Some(Value::String(n)) = z.get("island") {
                Place::Island(n.clone())
            } else if let Some(h) = z.get("hill") {
                let hp = format!("{p}.hill");
                Place::Hill(HillRule {
                    within: num(h, &hp, "within", Some(500.0))?,
                    step: num(h, &hp, "step", Some(25.0))?,
                    min_h: num(h, &hp, "min_h", Some(6.0))?,
                    max_slope: num(h, &hp, "max_slope", Some(0.6))?,
                    fair: num(h, &hp, "fair", Some(0.05))?,
                })
            } else if let Some(m) = z.get("middle") {
                Place::Middle { caves: flag(m, &format!("{p}.middle"), "caves", false)? }
            } else if z.get("x").is_some() {
                Place::Point { x: num(z, &p, "x", None)?, z: num(z, &p, "z", None)? }
            } else {
                return err(&p, "a zone's place is island, hill, middle or x and z");
            };
            if matches!(&place, Place::Hill(h) if h.step <= 0.0) {
                return err(&p, "hill.step above 0");
            }
            let start = match z.get("start") {
                None => Start::War,
                Some(Value::String(s)) if s == "war" => Start::War,
                Some(Value::String(s)) if s == "neutral" => Start::Neutral,
                Some(s) => Start::Side(side_of(s, &format!("{p}.start"), att)?),
            };
            zones.push(ZoneDef {
                name: text(z, &p, "name", Some(""))?.to_string(),
                place,
                radius: num(z, &p, "radius", Some(80.0))?,
                start,
                rule: rule(z.get("rule").unwrap_or(&Value::Null), &format!("{p}.rule"))?,
            });
        }
        let mut spawns = Vec::new();
        for (i, s) in list(v, "mode", "spawns")?.iter().enumerate() {
            let p = format!("spawns[{i}]");
            let points = list(s, &p, "points")?
                .iter()
                .map(|x| match x.as_str() {
                    Some("base") => Ok(SpawnAt::Base),
                    Some("carrier") => Ok(SpawnAt::Carrier),
                    Some("forward") => Ok(SpawnAt::Forward),
                    _ => match x.get("island") {
                        Some(Value::String(n)) => Ok(SpawnAt::Island(n.clone())),
                        _ => err(&p, "a point is base, carrier, forward or { island }"),
                    },
                })
                .collect::<R<Vec<_>>>()?;
            spawns.push(SpawnDef {
                side: side_of(s.get("side").unwrap_or(&Value::Null), &format!("{p}.side"), att)?,
                points,
                delay_s: num(s, &p, "delay_s", Some(10.0))?,
                open_after_s: num(s, &p, "open_after_s", Some(15.0))?,
                closed_contested: flag(s, &p, "closed_contested", true)?,
                choose: flag(s, &p, "choose", true)?,
            });
        }
        let wins = list(v, "mode", "wins")?
            .iter()
            .enumerate()
            .map(|(i, w)| win(w, &format!("wins[{i}]"), att))
            .collect::<R<Vec<_>>>()?;
        let mut score = BTreeMap::new();
        if let Some(s) = v.get("score") {
            let Some(o) = s.as_object() else { return err("score", "not an object") };
            for (k, p) in o {
                score.insert(k.clone(), points(p, &format!("score.{k}"))?);
            }
        }
        let lives = match v.get("lives") {
            None | Some(Value::Null) => None,
            Some(l) => {
                let st = list(l, "lives", "start")?;
                if st.len() != 2 || !st.iter().all(Value::is_number) {
                    return err("lives.start", "two numbers");
                }
                let mut cost = BTreeMap::new();
                if let Some(o) = l.get("cost").and_then(Value::as_object) {
                    for (k, c) in o {
                        cost.insert(k.clone(), c.as_f64().ok_or(DefError(format!("lives.cost.{k}: not a number")))?);
                    }
                }
                Some(Lives { start: [st[0].as_f64().unwrap(), st[1].as_f64().unwrap()], cost })
            }
        };
        if wins.iter().any(|w| matches!(w, Win::Lives)) && lives.is_none() {
            return err("wins", "a lives win needs lives");
        }
        let mut orders = Vec::new();
        for (i, o) in list(v, "mode", "orders")?.iter().enumerate() {
            let p = format!("orders[{i}]");
            let side = side_of(o.get("side").unwrap_or(&Value::Null), &format!("{p}.side"), att)?;
            let on = match text(o, &p, "on", Some("next"))? {
                "next" => OrderOn::Next,
                "defend" => OrderOn::Defend,
                _ => return err(&format!("{p}.on"), "next or defend"),
            };
            let kind = match text(o, &p, "kind", None)? {
                "drone" => OrderKind::Drone,
                "escort" => OrderKind::Escort,
                "squad" => {
                    let men = num(o, &p, "men", Some(6.0))?;
                    if !(1.0..=40.0).contains(&men) || men.fract() != 0.0 {
                        return err(&format!("{p}.men"), "a whole number from 1 to 40");
                    }
                    OrderKind::Squad { men: men as u32 }
                }
                _ => return err(&format!("{p}.kind"), "drone, escort or squad"),
            };
            if side != 1 && !matches!(kind, OrderKind::Squad { .. }) {
                return err(
                    &p,
                    "the war takes orders for side 1 only (the TASK FORCE's commander); a squad for either",
                );
            }
            let below = match o.get("below") {
                None | Some(Value::Null) => None,
                Some(_) => Some(num(o, &p, "below", None)?),
            };
            orders.push(OrderDef { side, on, kind, every_s: num(o, &p, "every_s", Some(0.0))?, below });
        }
        let mirror = match text(v, "mode", "mirror", Some("none"))? {
            "none" => Mirror::None,
            "push" => Mirror::Push,
            "hold" => Mirror::Hold,
            _ => return err("mode.mirror", "none, push or hold"),
        };
        let hand_over = flag(v, "mode", "hand_over", true)?;
        Ok(ModeDef {
            name,
            title,
            zones,
            chain,
            spawns,
            wins,
            score,
            lives,
            orders,
            mirror,
            hand_over,
            source: v.clone(),
        })
    }
}
