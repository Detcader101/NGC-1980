//! What one step of the war says to a mode: [`Intake`], built from a snapshot and its events by
//! [`Intake::from_frame`] (or by hand: the tests build synthetic ones).
use ngc_sim::snap::{Batch, Snapshot};
use ngc_sim::{GroundEvent, UnitClass, UnitState};
use ngc_war::squad::FigSt;

/// An island as the mode reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct IslandAt {
    pub index: usize,
    pub name: String,
    /// `hq`, `fortress`, `fuel`, `factory`, `radar`.
    pub kind: String,
    /// The war's owner now (0 neutral).
    pub owner: u8,
    /// The island's centre and radius, and its pad.
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub pad: [f64; 2],
    /// The pad's height (m).
    pub pad_h: f64,
}

/// How a man is where he is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Foot,
    /// In (or as) a vehicle on the ground.
    Vehicle,
    /// In an aircraft on the ground or a deck.
    Landed,
    /// In an aircraft in flight: never counted in a zone.
    Flying,
}

/// A man (or a crewed machine) of a side somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Man {
    pub side: u8,
    pub pos: [f64; 3],
    pub how: How,
    /// The player himself.
    pub player: bool,
}

/// What was lost, for the score and the lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Infantry,
    Vehicle,
    Aircraft,
    Ship,
    Structure,
    Gun,
    Other,
}
impl Class {
    pub fn key(self) -> &'static str {
        match self {
            Class::Infantry => "infantry",
            Class::Vehicle => "vehicle",
            Class::Aircraft => "aircraft",
            Class::Ship => "ship",
            Class::Structure => "structure",
            Class::Gun => "gun",
            Class::Other => "other",
        }
    }
    pub fn from_key(s: &str) -> Class {
        match s {
            "infantry" => Class::Infantry,
            "vehicle" => Class::Vehicle,
            "aircraft" => Class::Aircraft,
            "ship" => Class::Ship,
            "structure" => Class::Structure,
            "gun" => Class::Gun,
            _ => Class::Other,
        }
    }
}

/// A loss of a step: side `side` lost a `class` to `cause`, dealt by side `by` (0: not known), by the player himself
/// when `player`.
#[derive(Clone, Debug, PartialEq)]
pub struct Loss {
    pub side: u8,
    pub class: Class,
    pub cause: String,
    pub by: u8,
    pub player: bool,
}

/// A row of a cumulative kill table (ngc/native-sim5's `KillTable`: side, what, cause, by -> n). See
/// [`Intake::kill_rows`].
#[derive(Clone, Debug, PartialEq)]
pub struct KillRow {
    pub side: u8,
    pub what: String,
    pub cause: String,
    pub by: u8,
    pub n: u32,
}

/// A wounded man back on his feet (the ground war's `rtd`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Save {
    pub side: u8,
    pub player: bool,
}

/// Passengers put down alive (`delivered`) or lost aboard (`lost`) by a craft of `side` (the player's: `player`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passengers {
    pub side: u8,
    pub delivered: u32,
    pub lost: u32,
    pub player: bool,
}

/// What one step of the war says to a mode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Intake {
    /// The war's time (s).
    pub time: f64,
    pub islands: Vec<IslandAt>,
    pub men: Vec<Man>,
    /// Losses named one by one (a hand-built intake: a test, a program's own event). [`Intake::from_frame`] never fills
    /// it: the war's kill table is the source (`kill_rows`). Ignored when `kill_rows` is given.
    pub losses: Vec<Loss>,
    /// The war's cumulative kill table (`Snapshot::kills`, filled by [`Intake::from_frame`]): the mode counts what is
    /// new in it since its last step, with its causes and killers, instead of `losses`.
    pub kill_rows: Option<Vec<KillRow>>,
    pub saves: Vec<Save>,
    pub passengers: Vec<Passengers>,
    /// Each side's carrier, while she lives.
    pub carriers: Vec<(u8, [f64; 3])>,
    /// War unit types seen now and their class (a kill row names a type, not a class).
    pub classes: Vec<(String, Class)>,
    pub war_over: Option<(String, String)>,
}

/// The player as the mode sees him (the program says where he is and how).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerAt {
    pub side: u8,
    pub pos: [f64; 3],
    pub how: How,
}

fn class_of(c: UnitClass) -> Option<Class> {
    match c {
        UnitClass::Ship => Some(Class::Ship),
        UnitClass::Rotary | UnitClass::Air => Some(Class::Aircraft),
        // their men are counted one by one (the people's pool's figures, the ground war's Marines)
        UnitClass::RotarySquad | UnitClass::GroundProxy => None,
        UnitClass::War => Some(Class::Other),
    }
}

/// A kill table's `what` as a class (`ground marine`, `ground <machine>`, `struct <kind>`, `<ship> gun`, a war unit's
/// `type[/kind]` looked up in the types seen).
pub fn class_of_what(what: &str, seen: impl Fn(&str) -> Option<Class>) -> Option<Class> {
    if let Some(k) = what.strip_prefix("ground ") {
        return Some(if k == "marine" { Class::Infantry } else { Class::Vehicle });
    }
    if what.starts_with("struct ") {
        return Some(Class::Structure);
    }
    if what.ends_with(" gun") {
        return Some(Class::Gun);
    }
    let ty = what.split('/').next().unwrap_or(what);
    if ty == "squad" {
        return None;
    }
    Some(seen(ty).unwrap_or(Class::Other))
}

impl Intake {
    /// The intake of a frame: the newest snapshot, the events since the last frame, the player.
    ///
    /// The losses are the war's kill table as it stands (`kill_rows`: every loss with its cause and the side that
    /// dealt it; the mode scores what is new in it). Saves: the ground war's `rtd`.
    pub fn from_frame(now: &Snapshot, events: &Batch, player: Option<PlayerAt>) -> Intake {
        let islands = now
            .islands
            .iter()
            .map(|i| IslandAt {
                index: i.index,
                name: i.name.clone(),
                kind: i.kind.clone(),
                owner: i.owner,
                x: i.x,
                z: i.z,
                r: i.r,
                pad: [i.pad.x, i.pad.z],
                pad_h: i.pad.h,
            })
            .collect();
        let mut men = Vec::new();
        for m in &now.marines {
            if m.alive && m.able && (m.side == 1 || m.side == 2) {
                men.push(Man { side: m.side, pos: m.at, how: How::Foot, player: false });
            }
        }
        for s in &now.squads {
            if s.side != 1 && s.side != 2 {
                continue;
            }
            for f in &s.figs {
                let afoot = matches!(f.st, FigSt::Path | FigSt::Run | FigSt::Hold | FigSt::Guard | FigSt::Queue);
                if afoot && !f.gw && f.visible {
                    // a figure of a machine squad (squad.js `machine`) counts as the machine it becomes in the ground war
                    // (a strider: `Snapshot::machines`, a vehicle); a Marine's as a man on foot
                    let how = if s.machine { How::Vehicle } else { How::Foot };
                    men.push(Man { side: s.side, pos: f.pos, how, player: false });
                }
            }
        }
        for m in &now.machines {
            if m.alive && (m.side == 1 || m.side == 2) {
                men.push(Man { side: m.side, pos: m.pos, how: How::Vehicle, player: false });
            }
        }
        let mut carriers = Vec::new();
        let mut classes: Vec<(String, Class)> = Vec::new();
        for u in &now.units {
            if let Some(c) = class_of(u.class)
                && !classes.iter().any(|(t, _)| *t == u.ty)
            {
                classes.push((u.ty.clone(), c));
            }
            let alive = !matches!(u.state, UnitState::Dying | UnitState::Dead);
            if u.ty == "carrier" && alive {
                carriers.push((u.side, u.pos));
            }
            if matches!(u.class, UnitClass::Rotary | UnitClass::Air) && (u.side == 1 || u.side == 2) && alive {
                let how = if matches!(u.state, UnitState::Landed) { How::Landed } else { How::Flying };
                men.push(Man { side: u.side, pos: u.pos, how, player: false });
            }
        }
        if let Some(p) = player {
            men.push(Man { side: p.side, pos: p.pos, how: p.how, player: true });
        }
        // the losses: the war's kill table (every loss with its cause and the side that dealt it), counted by the
        // mode as what is new in it since its last step
        let kill_rows = now
            .kills
            .rows
            .iter()
            .map(|(k, n)| KillRow { side: k.side, what: k.what.clone(), cause: k.cause.clone(), by: k.by, n: *n })
            .collect();
        let mut saves = Vec::new();
        for e in &events.ground {
            if e.name() == "rtd"
                && let Some(m) = e.get("id").map(|x| x as u64).and_then(|id| now.marines.iter().find(|m| m.id == id))
                && (m.side == 1 || m.side == 2)
            {
                saves.push(Save { side: m.side, player: false });
            }
        }
        Intake {
            time: now.time,
            islands,
            men,
            losses: Vec::new(),
            kill_rows: Some(kill_rows),
            saves,
            passengers: Vec::new(),
            carriers,
            classes,
            war_over: now.over.clone(),
        }
    }
}
