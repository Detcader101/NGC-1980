//! SIM MODE command doctrines: a port of `game/js/sim/doctrine.js`. Small parameter sets that steer a CPU commander
//! (sim/commanderai.js for the TASK FORCE, sim/redai.js for the RUNAWAY). Every knob is a plain number so a sweep can
//! turn one. The tables are generated from the JS (`BLUE`, `RED`) and checked against the golden.
//!
//! The JS doctrine is a free-form object (`tweak` can set any path); the port keeps the known knobs typed and any
//! other path in `extra`, in the order it was set.

use ngc_core::jsutil::js_num_str;

/// `mix`: the arms a side builds (relative weights).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    pub air: f64,
    pub ground: f64,
    pub naval: f64,
}

/// One entry of the static tables.
#[derive(Debug)]
pub struct DoctrineDef {
    pub key: &'static str,
    pub name: &'static str,
    pub builtin: bool,
    pub aggression: f64,
    pub expansion: f64,
    pub defence: f64,
    pub reserve: f64,
    pub mix: Mix,
    pub research_order: &'static str,
    pub research_spend: f64,
    pub risk: f64,
    pub target: &'static str,
    pub strike_every: Option<f64>,
    pub escorts: Option<f64>,
    pub sky: Option<f64>,
    pub carrier_forward: bool,
    pub desc: &'static str,
}

/// A knob's value for [`Doctrine::set`] (`tweak`).
#[derive(Clone, Debug, PartialEq)]
pub enum Knob {
    Num(f64),
    Str(String),
    Bool(bool),
}

/// A doctrine (a deep copy, as `doctrine()` hands out: changing it changes nothing else).
#[derive(Clone, Debug, PartialEq)]
pub struct Doctrine {
    pub name: String,
    pub builtin: bool,
    pub aggression: f64,
    pub expansion: f64,
    pub defence: f64,
    pub reserve: f64,
    pub mix: Mix,
    pub research_order: String,
    /// `research.spend` (absent reads as 1 where it is used: `D.research.spend ?? 1`).
    pub research_spend: Option<f64>,
    pub risk: f64,
    pub target: String,
    pub strike_every: Option<f64>,
    pub escorts: Option<f64>,
    pub sky: Option<f64>,
    pub carrier_forward: bool,
    pub desc: String,
    /// Paths `tweak` set that are not one of the knobs above.
    pub extra: Vec<(String, Knob)>,
}

impl From<&DoctrineDef> for Doctrine {
    fn from(d: &DoctrineDef) -> Doctrine {
        Doctrine {
            name: d.name.into(),
            builtin: d.builtin,
            aggression: d.aggression,
            expansion: d.expansion,
            defence: d.defence,
            reserve: d.reserve,
            mix: d.mix,
            research_order: d.research_order.into(),
            research_spend: Some(d.research_spend),
            risk: d.risk,
            target: d.target.into(),
            strike_every: d.strike_every,
            escorts: d.escorts,
            sky: d.sky,
            carrier_forward: d.carrier_forward,
            desc: d.desc.into(),
            extra: Vec::new(),
        }
    }
}

/// The JS truthiness of a knob (`!!v`).
fn truthy(k: &Knob) -> bool {
    match k {
        Knob::Num(v) => *v != 0.0 && !v.is_nan(),
        Knob::Str(s) => !s.is_empty(),
        Knob::Bool(b) => *b,
    }
}

impl Doctrine {
    /// `t[p] = v` for one path of `tweak` (numbers to the numeric knobs; anything else is kept in `extra`).
    pub fn set(&mut self, path: &str, v: Knob) {
        let num = match &v {
            Knob::Num(x) => Some(*x),
            _ => None,
        };
        match (path, num) {
            ("aggression", Some(x)) => self.aggression = x,
            ("expansion", Some(x)) => self.expansion = x,
            ("defence", Some(x)) => self.defence = x,
            ("reserve", Some(x)) => self.reserve = x,
            ("risk", Some(x)) => self.risk = x,
            ("mix.air", Some(x)) => self.mix.air = x,
            ("mix.ground", Some(x)) => self.mix.ground = x,
            ("mix.naval", Some(x)) => self.mix.naval = x,
            ("research.spend", Some(x)) => self.research_spend = Some(x),
            ("strikeEvery", Some(x)) => self.strike_every = Some(x),
            ("escorts", Some(x)) => self.escorts = Some(x),
            ("sky", Some(x)) => self.sky = Some(x),
            ("carrierForward", _) => self.carrier_forward = truthy(&v),
            ("builtin", _) => self.builtin = truthy(&v),
            ("target", _) if matches!(v, Knob::Str(_)) => {
                if let Knob::Str(s) = v {
                    self.target = s;
                }
            }
            ("research.order", _) if matches!(v, Knob::Str(_)) => {
                if let Knob::Str(s) = v {
                    self.research_order = s;
                }
            }
            ("name", _) if matches!(v, Knob::Str(_)) => {
                if let Knob::Str(s) = v {
                    self.name = s;
                }
            }
            _ => match self.extra.iter_mut().find(|e| e.0 == path) {
                Some(e) => e.1 = v,
                None => self.extra.push((path.into(), v)),
            },
        }
    }
}

/// `SIDES[side]`.
pub fn side_table(side: u8) -> &'static [DoctrineDef] {
    if side == 1 { BLUE } else { RED }
}

/// `String(name).toUpperCase().replace(/[\s_-]/g, '')`.
fn norm(s: &str) -> String {
    s.to_uppercase().chars().filter(|c| !(c.is_whitespace() || *c == '_' || *c == '-')).collect()
}

/// `doctrine(side, name)`: a copy of the named doctrine (default BALANCED / DEFAULT); case, spaces, `_` and `-` do
/// not matter. The error is the JS's message.
pub fn doctrine(side: u8, name: Option<&str>) -> Result<Doctrine, String> {
    let t = side_table(side);
    let raw = match name {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => (if side == 1 { "BALANCED" } else { "DEFAULT" }).to_string(),
    };
    let k = norm(&raw);
    let d = t.iter().find(|d| d.key == k).or_else(|| t.iter().find(|d| norm_name(d.name) == k));
    match d {
        Some(d) => Ok(Doctrine::from(d)),
        None => Err(format!(
            "no {} doctrine {} ({})",
            if side == 1 { "TASK FORCE" } else { "RUNAWAY" },
            raw,
            t.iter().map(|d| d.key).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// `v.name.replace(/[\s_-]/g, '')` (no upper-casing: the JS compares the name as written).
fn norm_name(s: &str) -> String {
    s.chars().filter(|c| !(c.is_whitespace() || *c == '_' || *c == '-')).collect()
}

/// `tweak(d, { path: value, ... })`: a copy with knobs overridden, in the order given.
pub fn tweak(d: &Doctrine, o: &[(&str, Knob)]) -> Doctrine {
    let mut r = d.clone();
    for (k, v) in o {
        r.set(k, v.clone());
    }
    r
}

/// A number as the doctrine's error message would print it (for callers that format knobs).
pub fn knob_str(v: f64) -> String {
    js_num_str(v)
}

/// `BLUE` (generated from sim/doctrine.js)
pub static BLUE: &[DoctrineDef] = &[
    DoctrineDef {
        key: "BALANCED",
        name: "BALANCED",
        builtin: false,
        aggression: 1.0,
        expansion: 1.0,
        defence: 1.0,
        reserve: 20.0,
        mix: Mix { air: 1.0, ground: 1.0, naval: 1.0 },
        research_order: "balanced",
        research_spend: 1.0,
        risk: 0.5,
        target: "value",
        strike_every: Some(70.0),
        escorts: Some(1.0),
        sky: Some(0.5),
        carrier_forward: false,
        desc: "a bit of everything: Sea Knights to the near islands, guns where it holds, a Hornet strike when the way is guarded",
    },
    DoctrineDef {
        key: "RUSH",
        name: "RUSH",
        builtin: false,
        aggression: 1.8,
        expansion: 2.0,
        defence: 0.4,
        reserve: 0.0,
        mix: Mix { air: 0.7, ground: 1.6, naval: 0.5 },
        research_order: "ground",
        research_spend: 0.4,
        risk: 0.85,
        target: "near",
        strike_every: Some(45.0),
        escorts: Some(0.0),
        sky: Some(0.0),
        carrier_forward: false,
        desc: "every point into Sea Knights and strikes, early; few guns, no research to speak of",
    },
    DoctrineDef {
        key: "TURTLE",
        name: "TURTLE",
        builtin: false,
        aggression: 0.4,
        expansion: 0.6,
        defence: 2.0,
        reserve: 40.0,
        mix: Mix { air: 1.0, ground: 0.6, naval: 1.2 },
        research_order: "econ",
        research_spend: 1.0,
        risk: 0.2,
        target: "near",
        strike_every: Some(160.0),
        escorts: Some(2.0),
        sky: Some(0.0),
        carrier_forward: false,
        desc: "guns on everything it holds, CAP over the carrier, the carrier kept back; expands slowly",
    },
    DoctrineDef {
        key: "BOOM",
        name: "BOOM",
        builtin: false,
        aggression: 0.6,
        expansion: 1.4,
        defence: 0.8,
        reserve: 60.0,
        mix: Mix { air: 0.8, ground: 1.0, naval: 1.0 },
        research_order: "econ",
        research_spend: 1.6,
        risk: 0.4,
        target: "value",
        strike_every: Some(120.0),
        escorts: Some(1.0),
        sky: Some(1.0),
        carrier_forward: false,
        desc: "factories and fuel first, research the production upgrades, build the military later",
    },
    DoctrineDef {
        key: "AIRPOWER",
        name: "AIRPOWER",
        builtin: false,
        aggression: 1.3,
        expansion: 0.9,
        defence: 0.8,
        reserve: 15.0,
        mix: Mix { air: 2.0, ground: 0.6, naval: 0.6 },
        research_order: "air",
        research_spend: 1.0,
        risk: 0.6,
        target: "weak",
        strike_every: Some(40.0),
        escorts: Some(3.0),
        sky: Some(0.3),
        carrier_forward: false,
        desc: "Hornet strikes on the guns and the KRAKEN, Tomcat CAP; Sea Knights only to take what the jets have cleared",
    },
    DoctrineDef {
        key: "AMPHIBIOUS",
        name: "AMPHIBIOUS",
        builtin: false,
        aggression: 1.2,
        expansion: 1.6,
        defence: 0.7,
        reserve: 10.0,
        mix: Mix { air: 0.6, ground: 2.0, naval: 1.4 },
        research_order: "ground",
        research_spend: 1.0,
        risk: 0.7,
        target: "value",
        strike_every: Some(90.0),
        escorts: Some(1.0),
        sky: Some(0.0),
        carrier_forward: true,
        desc: "the ALBATROSS steams up to the next island, Sea Knights in waves, Marines to reinforce",
    },
];

/// `RED` (generated from sim/doctrine.js)
pub static RED: &[DoctrineDef] = &[
    DoctrineDef {
        key: "DEFAULT",
        name: "DEFAULT",
        builtin: true,
        aggression: 1.0,
        expansion: 1.0,
        defence: 1.0,
        reserve: 0.0,
        mix: Mix { air: 1.0, ground: 1.0, naval: 1.0 },
        research_order: "balanced",
        research_spend: 1.0,
        risk: 0.65,
        target: "near",
        strike_every: None,
        escorts: None,
        sky: None,
        carrier_forward: false,
        desc: "the game's own RUNAWAY commander (war.js think, unchanged)",
    },
    DoctrineDef {
        key: "BLITZ",
        name: "BLITZ",
        builtin: false,
        aggression: 1.8,
        expansion: 1.8,
        defence: 0.5,
        reserve: 0.0,
        mix: Mix { air: 1.3, ground: 1.2, naval: 0.4 },
        research_order: "ground",
        research_spend: 0.5,
        risk: 0.9,
        target: "near",
        strike_every: None,
        escorts: None,
        sky: None,
        carrier_forward: false,
        desc: "transports and strike groups early and often, thin guns",
    },
    DoctrineDef {
        key: "FORTRESS",
        name: "FORTRESS",
        builtin: false,
        aggression: 0.5,
        expansion: 0.7,
        defence: 2.0,
        reserve: 30.0,
        mix: Mix { air: 0.8, ground: 1.0, naval: 1.0 },
        research_order: "balanced",
        research_spend: 1.0,
        risk: 0.3,
        target: "near",
        strike_every: None,
        escorts: None,
        sky: None,
        carrier_forward: false,
        desc: "guns on every island, guards over the KRAKEN, slow careful expansion",
    },
    DoctrineDef {
        key: "SWARM",
        name: "SWARM",
        builtin: false,
        aggression: 1.3,
        expansion: 1.0,
        defence: 0.8,
        reserve: 10.0,
        mix: Mix { air: 2.0, ground: 0.5, naval: 0.5 },
        research_order: "air",
        research_spend: 1.0,
        risk: 0.6,
        target: "near",
        strike_every: None,
        escorts: None,
        sky: None,
        carrier_forward: false,
        desc: "WASPs, SHRIKEs and SHAHED salvos; little armour",
    },
    DoctrineDef {
        key: "HORDE",
        name: "HORDE",
        builtin: false,
        aggression: 1.1,
        expansion: 1.3,
        defence: 0.8,
        reserve: 10.0,
        mix: Mix { air: 0.6, ground: 2.0, naval: 0.8 },
        research_order: "ground",
        research_spend: 1.0,
        risk: 0.7,
        target: "near",
        strike_every: None,
        escorts: None,
        sky: None,
        carrier_forward: false,
        desc: "hover tanks and seized MBTs early, STRIDER landings behind them",
    },
    DoctrineDef {
        key: "DREADNOUGHT",
        name: "DREADNOUGHT",
        builtin: false,
        aggression: 0.8,
        expansion: 1.0,
        defence: 1.0,
        reserve: 25.0,
        mix: Mix { air: 0.7, ground: 0.8, naval: 2.0 },
        research_order: "naval",
        research_spend: 1.3,
        risk: 0.5,
        target: "near",
        strike_every: None,
        escorts: None,
        sky: None,
        carrier_forward: false,
        desc: "economy and the LEVIATHAN programme: the railgun monitor early, then hunt the ALBATROSS",
    },
];
