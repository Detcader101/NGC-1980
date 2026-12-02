//! TECH TREE: a port of `game/js/techtree.js`: what each side can buy, build and launch, and the research that
//! unlocks it. Pure logic, no dice: a sim run replays exactly from the same inputs.
//!
//! The tables (`TECH`, `GATES`, `MODS`, `DOCTRINES`) are generated from the JS file and checked against the golden.
//! JS `Set` / `Map` / object-key orders are kept as insertion-ordered `Vec`s (the order a mod product is formed in and
//! the order `unlocked` lists keys in follow the order nodes were done in).
//!
//! `T.onDone(cb)` is not ported as a callback registry: [`Tech::update`] returns the id that finished, and the war
//! acts on it where the JS callbacks did.

use ngc_core::jsutil::js_num_str;

/// One node of the tree.
#[derive(Debug)]
pub struct TechNode {
    pub id: &'static str,
    /// 1 TASK FORCE, 2 RUNAWAY, 0 both.
    pub side: u8,
    pub tier: u8,
    pub name: &'static str,
    pub cost_mat: f64,
    /// `cost.fuel` (absent on most nodes).
    pub cost_fuel: Option<f64>,
    pub time: f64,
    pub requires: &'static [&'static str],
    pub units: &'static [&'static str],
    pub abilities: &'static [&'static str],
    pub mods: &'static [(&'static str, f64)],
    pub desc: &'static str,
}

impl TechNode {
    /// `n.cost.fuel || 0`.
    #[inline]
    pub fn fuel(&self) -> f64 {
        self.cost_fuel.unwrap_or(0.0)
    }
    /// `isFeature(n)`: it unlocks a unit or an ability.
    pub fn is_feature(&self) -> bool {
        !self.units.is_empty() || !self.abilities.is_empty()
    }
    /// `keysOf(n)`.
    pub fn keys(&self) -> impl Iterator<Item = &'static str> {
        self.units.iter().chain(self.abilities.iter()).copied()
    }
}

/// `GATES[key]`: the side and the game code that asks for it.
#[derive(Debug)]
pub struct Gate {
    pub key: &'static str,
    pub side: u8,
    pub r#where: &'static [&'static str],
}

/// `techNode(id)`.
pub fn tech_node(id: &str) -> Option<&'static TechNode> {
    TECH.iter().find(|n| n.id == id)
}

/// `DOCTRINES[side][name]`.
pub fn doctrine_order(side: u8, name: &str) -> Option<&'static [&'static str]> {
    DOCTRINES.iter().find(|d| d.0 == side && d.1 == name).map(|d| d.2)
}

/// `sideNodes(side)`.
pub fn side_nodes(side: u8) -> Vec<&'static TechNode> {
    TECH.iter().filter(|n| n.side == side || n.side == 0).collect()
}

/// A start set (`createTech(side, { start })`).
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    Default,
    All,
    Max,
    None,
    List(Vec<String>),
}

impl Start {
    /// The JS string for the named starts (`'default'` ...); a list is `None`.
    pub fn name(&self) -> Option<&'static str> {
        match self {
            Start::Default => Some("default"),
            Start::All => Some("all"),
            Start::Max => Some("max"),
            Start::None => Some("none"),
            Start::List(_) => None,
        }
    }
    /// A named start from its JS string (anything unknown is the default, as `startSet` reads it).
    pub fn from_name(s: &str) -> Start {
        match s {
            "all" => Start::All,
            "max" => Start::Max,
            "none" => Start::None,
            _ => Start::Default,
        }
    }
}

/// `T.mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Default,
    All,
    Max,
    None,
    List,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Default => "default",
            Mode::All => "all",
            Mode::Max => "max",
            Mode::None => "none",
            Mode::List => "list",
        }
    }
    pub fn from_name(s: &str) -> Mode {
        match s {
            "default" => Mode::Default,
            "all" => Mode::All,
            "max" => Mode::Max,
            "none" => Mode::None,
            _ => Mode::List,
        }
    }
}

fn start_set(side: u8, start: &Start) -> (Mode, Vec<&'static str>) {
    let nodes = side_nodes(side);
    match start {
        Start::List(ids) => {
            (Mode::List, ids.iter().filter_map(|id| nodes.iter().find(|n| n.id == id.as_str()).map(|n| n.id)).collect())
        }
        Start::All => (Mode::All, nodes.iter().filter(|n| n.is_feature()).map(|n| n.id).collect()),
        Start::Max => (Mode::Max, nodes.iter().map(|n| n.id).collect()),
        Start::None => (Mode::None, Vec::new()),
        Start::Default => (Mode::Default, nodes.iter().filter(|n| n.tier == 0).map(|n| n.id).collect()),
    }
}

/// A side's store as the tree reads and pays it (`econ = { mat, fuel }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Econ {
    pub mat: f64,
    pub fuel: f64,
}

impl Econ {
    /// `{ mat: Infinity, fuel: Infinity }`: `canResearch`'s default.
    pub const RICH: Econ = Econ { mat: f64::INFINITY, fuel: f64::INFINITY };
}

/// `T.current`.
#[derive(Clone, Debug, PartialEq)]
pub struct Current {
    pub id: &'static str,
    pub t: f64,
    pub time: f64,
}

/// `T.log` entries: `{ e: 'start' | 'done' | 'cancel', id, t }`.
#[derive(Clone, Debug, PartialEq)]
pub struct LogEntry {
    pub e: &'static str,
    pub id: &'static str,
    pub t: f64,
}

/// `T.snapshot()`.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub side: u8,
    pub mode: Mode,
    pub done: Vec<String>,
    pub current: Option<(String, f64, f64)>,
    pub clock: f64,
}

/// `createTech(side, { start })`.
#[derive(Clone, Debug)]
pub struct Tech {
    pub side: u8,
    /// This side's nodes, in table order.
    pub nodes: Vec<&'static TechNode>,
    /// `T.done`, in insertion order (a JS `Set`).
    pub done: Vec<&'static str>,
    pub current: Option<Current>,
    pub mode: Mode,
    pub clock: f64,
    pub log: Vec<LogEntry>,
    /// `gatedBy`: key -> the node ids that unlock it, keys in first-seen order (a JS `Map`).
    pub gated_by: Vec<(&'static str, Vec<&'static str>)>,
    start: Start,
    // modCache / unlockCache: rebuilt lazily after `dirty()`; kept as the JS keeps them (the product order follows
    // the done order)
    mod_cache: Option<Vec<(&'static str, f64)>>,
}

/// `canResearch` / `research` / `cancel`: `true` or the reason in capitals.
pub type TechResult = Result<(), String>;

impl Tech {
    pub fn new(side: u8, start: Start) -> Tech {
        let nodes = side_nodes(side);
        let mut gated_by: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
        for n in &nodes {
            for k in n.keys() {
                match gated_by.iter_mut().find(|g| g.0 == k) {
                    Some(g) => g.1.push(n.id),
                    None => gated_by.push((k, vec![n.id])),
                }
            }
        }
        let mut t = Tech {
            side,
            nodes,
            done: Vec::new(),
            current: None,
            mode: Mode::Default,
            clock: 0.0,
            log: Vec::new(),
            gated_by,
            start,
            mod_cache: None,
        };
        t.reset(None);
        t
    }

    fn own(&self, id: &str) -> Option<&'static TechNode> {
        self.nodes.iter().find(|n| n.id == id).copied()
    }

    fn dirty(&mut self) {
        self.mod_cache = None;
    }

    fn add_done(&mut self, id: &'static str) {
        if !self.done.contains(&id) {
            self.done.push(id);
        }
    }

    /// `T.reset(start?)`: back to a start set (the one it was made with when `None`).
    pub fn reset(&mut self, start: Option<&Start>) -> &mut Tech {
        let st = start.cloned().unwrap_or_else(|| self.start.clone());
        let (mode, ids) = start_set(self.side, &st);
        self.mode = mode;
        self.done.clear();
        for id in ids {
            self.add_done(id);
        }
        self.current = None;
        self.clock = 0.0;
        self.log.clear();
        self.dirty();
        self
    }

    /// `T.has(id)`.
    pub fn has(&self, id: &str) -> bool {
        self.done.contains(&id)
    }

    /// `T.node(id)`: this side's node.
    pub fn node(&self, id: &str) -> Option<&'static TechNode> {
        self.own(id)
    }

    /// `T.canResearch(id, econ)`; `None` = the JS default `{ mat: Infinity, fuel: Infinity }`.
    pub fn can_research(&self, id: &str, econ: Option<&Econ>) -> TechResult {
        let econ = econ.copied().unwrap_or(Econ::RICH);
        let Some(n) = self.own(id) else { return Err("NO SUCH RESEARCH".into()) };
        if self.has(id) {
            return Err("ALREADY RESEARCHED".into());
        }
        if let Some(c) = &self.current {
            return Err(if c.id == id {
                "UNDER WAY".into()
            } else {
                format!("BUSY  -  {}", self.own(c.id).map(|n| n.name).unwrap_or(""))
            });
        }
        let miss: Vec<&str> = n.requires.iter().filter(|r| !self.has(r)).copied().collect();
        if !miss.is_empty() {
            let names: Vec<&str> = miss.iter().map(|r| self.own(r).map(|n| n.name).unwrap_or(r)).collect();
            return Err(format!("NEEDS {}", names.join(" + ")));
        }
        let mat = n.cost_mat;
        let fuel = n.fuel();
        if econ.mat < mat {
            return Err(format!("NEEDS {} MATERIEL", js_num_str(mat)));
        }
        if econ.fuel < fuel {
            return Err(format!("NEEDS {} FUEL", js_num_str(fuel)));
        }
        Ok(())
    }

    /// `T.research(id, econ)`: pays up front (when an econ is given) and starts the clock.
    pub fn research(&mut self, id: &str, econ: Option<&mut Econ>) -> TechResult {
        self.can_research(id, econ.as_deref())?;
        let n = self.own(id).unwrap();
        if let Some(e) = econ {
            e.mat -= n.cost_mat;
            if let Some(f) = n.cost_fuel
                && f != 0.0
            {
                e.fuel -= f;
            }
        }
        self.current = Some(Current { id: n.id, t: 0.0, time: n.time });
        self.log.push(LogEntry { e: "start", id: n.id, t: self.clock });
        Ok(())
    }

    /// `T.cancel(econ)`: stops the current research and refunds it in full.
    pub fn cancel(&mut self, econ: Option<&mut Econ>) -> TechResult {
        let Some(c) = &self.current else { return Err("NOTHING UNDER WAY".into()) };
        let n = self.own(c.id).unwrap();
        if let Some(e) = econ {
            e.mat += n.cost_mat;
            if let Some(f) = n.cost_fuel
                && f != 0.0
            {
                e.fuel += f;
            }
        }
        self.log.push(LogEntry { e: "cancel", id: n.id, t: self.clock });
        self.current = None;
        Ok(())
    }

    /// `T.update(dt)` (game seconds): the id that finished, if one did.
    pub fn update(&mut self, dt: f64) -> Option<&'static str> {
        self.clock += dt;
        let c = self.current.as_mut()?;
        c.t += dt;
        if c.t < c.time {
            return None;
        }
        let id = c.id;
        self.current = None;
        self.add_done(id);
        self.dirty();
        self.log.push(LogEntry { e: "done", id, t: self.clock });
        Some(id)
    }

    /// `T.progress`: 0..1 (0 when idle).
    pub fn progress(&self) -> f64 {
        self.current.as_ref().map(|c| ngc_core::jsmath::min(1.0, c.t / c.time)).unwrap_or(0.0)
    }

    /// `T.remaining`: seconds left (0 when idle).
    pub fn remaining(&self) -> f64 {
        self.current.as_ref().map(|c| ngc_core::jsmath::max(0.0, c.time - c.t)).unwrap_or(0.0)
    }

    /// `T.unlocked('units' | 'abilities')`: the keys, in the order the done nodes give them.
    pub fn unlocked(&self, kind: &str) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for id in &self.done {
            let Some(n) = self.own(id) else { continue };
            let keys = match kind {
                "units" => n.units,
                "abilities" => n.abilities,
                _ => &[],
            };
            for k in keys {
                if !out.contains(k) {
                    out.push(k);
                }
            }
        }
        out
    }

    /// `T.allows(key)`: a key no node of this side gates is always allowed.
    pub fn allows(&self, key: &str) -> bool {
        match self.gated_by.iter().find(|g| g.0 == key) {
            None => true,
            Some(g) => g.1.iter().any(|id| self.has(id)),
        }
    }

    /// `T.needFor(key)`: the first node that would unlock a locked key.
    pub fn need_for(&self, key: &str) -> Option<&'static TechNode> {
        let g = self.gated_by.iter().find(|g| g.0 == key)?;
        if g.1.iter().any(|id| self.has(id)) {
            return None;
        }
        self.own(g.1[0])
    }

    /// `T.mod(key)`: the product of every done node's multiplier for key (1 when none).
    pub fn mod_of(&mut self, key: &str) -> f64 {
        if self.mod_cache.is_none() {
            let mut c: Vec<(&'static str, f64)> = Vec::new();
            for id in &self.done {
                let Some(n) = self.own(id) else { continue };
                for &(k, m) in n.mods {
                    match c.iter_mut().find(|e| e.0 == k) {
                        Some(e) => e.1 *= m,
                        None => c.push((k, 1.0 * m)),
                    }
                }
            }
            self.mod_cache = Some(c);
        }
        self.mod_cache.as_ref().unwrap().iter().find(|e| e.0 == key).map(|e| e.1).unwrap_or(1.0)
    }

    /// `T.mod(key)` without touching the cache (the same number).
    pub fn mod_value(&self, key: &str) -> f64 {
        if let Some(c) = &self.mod_cache {
            return c.iter().find(|e| e.0 == key).map(|e| e.1).unwrap_or(1.0);
        }
        let mut v: Option<f64> = None;
        for id in &self.done {
            let Some(n) = self.own(id) else { continue };
            for &(k, m) in n.mods {
                if k == key {
                    v = Some(v.unwrap_or(1.0) * m);
                }
            }
        }
        v.unwrap_or(1.0)
    }

    /// `T.available(econ?)`: ids that could start now (requirements met; with econ: affordable too).
    pub fn available(&self, econ: Option<&Econ>) -> Vec<&'static str> {
        self.nodes
            .iter()
            .filter(|n| {
                !self.has(n.id)
                    && n.requires.iter().all(|r| self.has(r))
                    && econ.is_none_or(|e| e.mat >= n.cost_mat && e.fuel >= n.fuel())
            })
            .map(|n| n.id)
            .collect()
    }

    /// `T.snapshot()`.
    pub fn snapshot(&self) -> Snapshot {
        let mut done: Vec<String> = self.done.iter().map(|s| s.to_string()).collect();
        done.sort(); // [...T.done].sort(): string order (UTF-16 code units; the ids are ASCII)
        Snapshot {
            side: self.side,
            mode: self.mode,
            done,
            current: self.current.as_ref().map(|c| (c.id.to_string(), c.t, c.time)),
            clock: self.clock,
        }
    }

    /// `T.restore(snap)`.
    pub fn restore(&mut self, s: &Snapshot) -> &mut Tech {
        self.mode = s.mode;
        self.done.clear();
        for id in &s.done {
            if let Some(n) = self.own(id) {
                self.add_done(n.id);
            }
        }
        self.current =
            s.current.as_ref().and_then(|(id, t, time)| self.own(id).map(|n| Current { id: n.id, t: *t, time: *time }));
        self.clock = s.clock;
        self.dirty();
        self
    }
}

/// `unitAllowed(T, key)`: no tree allows everything.
pub fn unit_allowed(t: Option<&Tech>, key: &str) -> bool {
    t.is_none_or(|t| t.allows(key))
}

/// `gateMsg(T, key)`: `''` or `'NEEDS <NODE> RESEARCH'`.
pub fn gate_msg(t: Option<&Tech>, key: &str) -> String {
    match t.and_then(|t| t.need_for(key)) {
        Some(n) => format!("NEEDS {} RESEARCH", n.name),
        None => String::new(),
    }
}

/// The situation the research policy reads (every field optional in the JS; absent counts are 0).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Situation {
    pub time: f64,
    /// Materiel to keep for units (default 25).
    pub reserve: Option<f64>,
    pub foe_air: f64,
    pub foe_armour: f64,
    pub foe_ships: f64,
    pub mine: f64,
}

/// `aiResearchPlan`'s answer: the next programme and its budget.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub id: &'static str,
    pub mat: f64,
    pub fuel: f64,
}

/// `aiResearchPlan(T, situation, doctrine)`: walk the doctrine's order (with a couple of reactions to what the other
/// side fields), then everything else by tier and cost.
pub fn ai_research_plan(t: Option<&Tech>, s: &Situation, doctrine: &str) -> Option<Plan> {
    let t = t?;
    if t.current.is_some() {
        return None;
    }
    let reserve = s.reserve.unwrap_or(25.0);
    let mut order: Vec<&'static str> =
        doctrine_order(t.side, doctrine).or_else(|| doctrine_order(t.side, "balanced")).unwrap_or(&[]).to_vec();
    if t.side == 2 {
        if s.foe_air > 0.0 {
            order.splice(0..0, ["e.reaper", "e.shrike"]); // their Tomcats are up: fighters first
        }
        if s.foe_armour > 0.0 {
            order.insert(0, "e.hover"); // armour ashore: hover tanks
        }
    } else if t.side == 1 {
        if s.foe_air > 1.0 {
            order.insert(0, "p.cap"); // SHRIKEs / WASPs about: Tomcat CAP
        }
        if s.foe_ships > 0.0 {
            order.splice(0..0, ["p.seabees", "p.damagectl"]); // the LEVIATHAN is out: damage control
        }
    }
    // the rest by tier, then cost (a consistent comparator: a stable sort)
    let mut rest: Vec<&'static TechNode> = t.nodes.iter().filter(|n| !order.contains(&n.id)).copied().collect();
    rest.sort_by(|a, b| {
        let d = a.tier as f64 - b.tier as f64;
        let d = if d != 0.0 { d } else { a.cost_mat - b.cost_mat };
        d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
    });
    for id in order.iter().copied().chain(rest.iter().map(|n| n.id)) {
        if t.has(id) {
            continue;
        }
        let Some(n) = t.node(id) else { continue };
        if !n.requires.iter().all(|r| t.has(r)) {
            continue;
        }
        return Some(Plan { id: n.id, mat: n.cost_mat + reserve, fuel: n.fuel() });
    }
    None
}

/// `aiPickResearch(T, econ, situation, doctrine)`: the plan's id when the store covers its budget.
pub fn ai_pick_research(t: Option<&Tech>, econ: &Econ, s: &Situation, doctrine: &str) -> Option<&'static str> {
    let p = ai_research_plan(t, s, doctrine)?;
    if econ.mat >= p.mat && econ.fuel >= p.fuel { Some(p.id) } else { None }
}

/// `techStartFromQuery(q, side)`: `q` is the URL's parameters in order (name, value); `None` = no query at all.
pub fn tech_start_from_query(q: Option<&[(&str, &str)]>, side: u8) -> Start {
    let Some(q) = q else { return Start::Default };
    let has = |k: &str| q.iter().any(|p| p.0 == k);
    let get = |k: &str| q.iter().find(|p| p.0 == k).map(|p| p.1).unwrap_or("");
    let v = if side == 2 && has("etech") {
        get("etech")
    } else if has("tech") {
        get("tech")
    } else if has("debug") {
        "all"
    } else {
        "default"
    };
    if let s @ ("all" | "default" | "max" | "none") = v {
        return Start::from_name(s);
    }
    let mut ids: Vec<String> =
        v.split(',').map(|s| s.trim()).filter(|s| !s.is_empty() && tech_node(s).is_some()).map(String::from).collect();
    ids.extend(side_nodes(side).iter().filter(|n| n.tier == 0).map(|n| n.id.to_string()));
    Start::List(ids)
}

// (generated from game/js/techtree.js TECH by the port; tests/techtree.rs checks it against the golden)
pub static TECH: &[TechNode] = &[
    TechNode {
        id: "p.huey",
        side: 1,
        tier: 0,
        name: "UH-1H UTILITY FLIGHT",
        cost_mat: 20.0,
        cost_fuel: None,
        time: 20.0,
        requires: &[],
        units: &["heli"],
        abilities: &[],
        mods: &[],
        desc: "HUEYS FOR THE HANGAR: COMMAND 3 AND THE BOARD BUY SPARE HELICOPTERS",
    },
    TechNode {
        id: "p.marines",
        side: 1,
        tier: 0,
        name: "MARINE RIFLE COMPANY",
        cost_mat: 20.0,
        cost_fuel: None,
        time: 20.0,
        requires: &[],
        units: &["marine"],
        abilities: &[],
        mods: &[],
        desc: "MARINE RIFLEMEN ON FOOT FROM THE BARRACKS",
    },
    TechNode {
        id: "p.airassault",
        side: 1,
        tier: 0,
        name: "MARINE AIR ASSAULT",
        cost_mat: 30.0,
        cost_fuel: None,
        time: 30.0,
        requires: &["p.huey", "p.marines"],
        units: &["drone", "ch46"],
        abilities: &[],
        mods: &[],
        desc: "CH-46 SEA KNIGHTS LIFT 13 MARINES ONTO AN ISLAND PAD (COMMAND 1)",
    },
    TechNode {
        id: "p.aaa",
        side: 1,
        tier: 0,
        name: "AIR DEFENCE BATTERIES",
        cost_mat: 30.0,
        cost_fuel: None,
        time: 30.0,
        requires: &[],
        units: &["aa"],
        abilities: &[],
        mods: &[],
        desc: "M163 VADS GUNS ON OUR ISLANDS (COMMAND 2)",
    },
    TechNode {
        id: "p.motorpool",
        side: 1,
        tier: 0,
        name: "MOTOR POOL",
        cost_mat: 20.0,
        cost_fuel: None,
        time: 20.0,
        requires: &[],
        units: &["m151", "m35"],
        abilities: &[],
        mods: &[],
        desc: "M151A2 JEEPS BY CH-46, M35A2 TRUCKS BY LCM-8 (COMMAND 7)",
    },
    TechNode {
        id: "p.airwing",
        side: 1,
        tier: 0,
        name: "CARRIER AIR WING",
        cost_mat: 40.0,
        cost_fuel: None,
        time: 30.0,
        requires: &[],
        units: &["jet"],
        abilities: &[],
        mods: &[],
        desc: "F/A-18A HORNETS OFF CAT 1 (COMMAND 5)",
    },
    TechNode {
        id: "p.amtrac",
        side: 1,
        tier: 1,
        name: "AMPHIBIOUS ARMOUR",
        cost_mat: 40.0,
        cost_fuel: None,
        time: 40.0,
        requires: &["p.motorpool"],
        units: &["m113"],
        abilities: &[],
        mods: &[],
        desc: "LCM-8 LANDING CRAFT PUT M113A2 APCS ON A FRIENDLY BEACH (COMMAND 0)",
    },
    TechNode {
        id: "p.cap",
        side: 1,
        tier: 1,
        name: "FLEET AIR DEFENCE",
        cost_mat: 50.0,
        cost_fuel: None,
        time: 45.0,
        requires: &["p.airwing"],
        units: &["escort"],
        abilities: &[],
        mods: &[],
        desc: "F-14A TOMCAT ESCORTS FLY CAP OVER THE ALBATROSS OR AN ISLAND (COMMAND 4)",
    },
    TechNode {
        id: "p.logistics",
        side: 1,
        tier: 1,
        name: "FIELD LOGISTICS",
        cost_mat: 30.0,
        cost_fuel: None,
        time: 30.0,
        requires: &["p.huey"],
        units: &[],
        abilities: &["logistics"],
        mods: &[],
        desc: "C-130H PARA-DROPS, THE FUEL TEAM FOR A DOWNED HUEY (RADIO / L) AND HEAVY DROP OF VEHICLES (BOARD: C)",
    },
    TechNode {
        id: "p.airmobile",
        side: 1,
        tier: 1,
        name: "AIRMOBILE LOGISTICS",
        cost_mat: 30.0,
        cost_fuel: None,
        time: 35.0,
        requires: &["p.huey", "p.marines"],
        units: &[],
        abilities: &["sling", "trooplift"],
        mods: &[],
        desc: "THE HUEY'S CARGO HOOK (R: SLING A JEEP OR A CAR) AND A SQUAD OF SIX LIFTED TO THE ISLANDS (. ON A PAD)",
    },
    TechNode {
        id: "p.medicine",
        side: 1,
        tier: 1,
        name: "FIELD MEDICINE",
        cost_mat: 25.0,
        cost_fuel: None,
        time: 30.0,
        requires: &["p.marines"],
        units: &[],
        abilities: &[],
        mods: &[("medic", 1.6)],
        desc: "THE SICKBAY RETURNS EVACUATED MARINES 1.6 X FASTER (CHEAPER SEA KNIGHT STICKS)",
    },
    TechNode {
        id: "p.picket",
        side: 1,
        tier: 1,
        name: "RADAR PICKET",
        cost_mat: 35.0,
        cost_fuel: None,
        time: 40.0,
        requires: &["p.aaa"],
        units: &[],
        abilities: &[],
        mods: &[("sight", 1.25)],
        desc: "PICKET RADARS: EVERY FRIENDLY SIGHT RANGE + 25%",
    },
    TechNode {
        id: "p.mbt",
        side: 1,
        tier: 2,
        name: "HEAVY ARMOUR",
        cost_mat: 70.0,
        cost_fuel: None,
        time: 60.0,
        requires: &["p.amtrac"],
        units: &["m60"],
        abilities: &[],
        mods: &[],
        desc: "M60A3 TTS MAIN BATTLE TANKS BY LCM-8 (COMMAND 9)",
    },
    TechNode {
        id: "p.tomcat",
        side: 1,
        tier: 2,
        name: "TOMCAT CONVERSION",
        cost_mat: 60.0,
        cost_fuel: None,
        time: 50.0,
        requires: &["p.cap"],
        units: &["tomcat"],
        abilities: &[],
        mods: &[],
        desc: "FLY THE F-14A YOURSELF (COMMAND 8)",
    },
    TechNode {
        id: "p.seabees",
        side: 1,
        tier: 2,
        name: "SEABEE ENGINEERS",
        cost_mat: 45.0,
        cost_fuel: None,
        time: 45.0,
        requires: &["p.aaa", "p.motorpool"],
        units: &[],
        abilities: &[],
        mods: &[("aa.build", 0.6), ("rebuild", 0.6)],
        desc: "AA GUNS GO UP AND FLATTENED BUILDINGS COME BACK IN 60% OF THE TIME",
    },
    TechNode {
        id: "p.yield",
        side: 1,
        tier: 2,
        name: "ISLAND PRODUCTION",
        cost_mat: 60.0,
        cost_fuel: None,
        time: 60.0,
        requires: &["p.logistics"],
        units: &[],
        abilities: &[],
        mods: &[("econ.mat", 1.25), ("econ.fuel", 1.25)],
        desc: "OUR ISLANDS PRODUCE 25% MORE MATERIEL AND FUEL",
    },
    TechNode {
        id: "p.helo",
        side: 1,
        tier: 2,
        name: "HELIBORNE DOCTRINE",
        cost_mat: 50.0,
        cost_fuel: None,
        time: 50.0,
        requires: &["p.airassault", "p.medicine"],
        units: &[],
        abilities: &[],
        mods: &[("cap.time", 0.75), ("hp.drone", 1.4)],
        desc: "PADS TAKEN IN 75% OF THE TIME, SEA KNIGHTS WITH ARMOUR KITS (+40% HP)",
    },
    TechNode {
        id: "p.damagectl",
        side: 1,
        tier: 3,
        name: "DAMAGE CONTROL PARTIES",
        cost_mat: 60.0,
        cost_fuel: None,
        time: 60.0,
        requires: &["p.seabees"],
        units: &[],
        abilities: &[],
        mods: &[("ship.repair", 2.0), ("aa.hp", 1.5)],
        desc: "THE ALBATROSS PATCHES ITSELF TWICE AS FAST, AA GUNS +50% HP",
    },
    TechNode {
        id: "p.sky",
        side: 1,
        tier: 3,
        name: "SKY CARRIER PROGRAMME",
        cost_mat: 120.0,
        cost_fuel: Some(40.0),
        time: 90.0,
        requires: &["p.seabees", "p.yield"],
        units: &[],
        abilities: &["sky"],
        mods: &[],
        desc: "THE LIFT-FAN REFIT FOR THE ALBATROSS (COMMAND 6, THEN 300 MATERIEL)",
    },
    TechNode {
        id: "e.mv22",
        side: 2,
        tier: 0,
        name: "MV-22B LANDING FORCE",
        cost_mat: 30.0,
        cost_fuel: None,
        time: 30.0,
        requires: &[],
        units: &["transport"],
        abilities: &[],
        mods: &[],
        desc: "OSPREYS LAND STRIDER WALKERS ON A PAD",
    },
    TechNode {
        id: "e.wasp",
        side: 2,
        tier: 0,
        name: "RW-3 WASP DRONES",
        cost_mat: 30.0,
        cost_fuel: None,
        time: 30.0,
        requires: &[],
        units: &["gunship"],
        abilities: &[],
        mods: &[],
        desc: "HOVER GUNSHIPS: GUARDS, HUNTERS AND STRIKE GROUPS",
    },
    TechNode {
        id: "e.talon",
        side: 2,
        tier: 0,
        name: "TALON AIR DEFENCE",
        cost_mat: 30.0,
        cost_fuel: None,
        time: 30.0,
        requires: &[],
        units: &["aa"],
        abilities: &[],
        mods: &[],
        desc: "SEIZED TALON AA TRUCKS ON THEIR ISLANDS",
    },
    TechNode {
        id: "e.freight",
        side: 2,
        tier: 0,
        name: "AUTONOMOUS FREIGHT",
        cost_mat: 20.0,
        cost_fuel: None,
        time: 20.0,
        requires: &[],
        units: &["freighter"],
        abilities: &[],
        mods: &[],
        desc: "UNMANNED CONTAINER SHIPS CARRY THE OUTPOSTS' OUTPUT TO THE KRAKEN",
    },
    TechNode {
        id: "e.reaper",
        side: 2,
        tier: 1,
        name: "MQ-9 REAPER SPOTTER",
        cost_mat: 30.0,
        cost_fuel: None,
        time: 50.0,
        requires: &["e.wasp"],
        units: &["reaper"],
        abilities: &[],
        mods: &[],
        desc: "A LONG-ENDURANCE DRONE THAT FINDS THE ALBATROSS",
    },
    TechNode {
        id: "e.hover",
        side: 2,
        tier: 1,
        name: "RW-7 HOVER TANKS",
        cost_mat: 45.0,
        cost_fuel: None,
        time: 80.0,
        requires: &["e.mv22"],
        units: &["hovertank"],
        abilities: &[],
        mods: &[],
        desc: "HOVER TANKS CROSS THE SEA TO THE ISLAND FIGHTS",
    },
    TechNode {
        id: "e.lance",
        side: 2,
        tier: 1,
        name: "RW-5 LANCE LASER",
        cost_mat: 40.0,
        cost_fuel: None,
        time: 60.0,
        requires: &["e.talon"],
        units: &["lance"],
        abilities: &[],
        mods: &[],
        desc: "LANCE BEAM TURRETS ON THEIR HQ AND FORTRESS ISLANDS",
    },
    TechNode {
        id: "e.fab",
        side: 2,
        tier: 1,
        name: "FABRICATOR YIELD",
        cost_mat: 50.0,
        cost_fuel: None,
        time: 60.0,
        requires: &["e.freight"],
        units: &[],
        abilities: &[],
        mods: &[("econ.mat", 1.25), ("econ.fuel", 1.25)],
        desc: "THEIR ISLANDS PRODUCE 25% MORE",
    },
    TechNode {
        id: "e.ceramic",
        side: 2,
        tier: 1,
        name: "CERAMIC SHELLS",
        cost_mat: 40.0,
        cost_fuel: None,
        time: 60.0,
        requires: &["e.wasp"],
        units: &[],
        abilities: &[],
        mods: &[("hp.gunship", 1.4), ("hp.transport", 1.25)],
        desc: "WASPS +40% HP, OSPREYS +25%",
    },
    TechNode {
        id: "e.shrike",
        side: 2,
        tier: 2,
        name: "RW-4 SHRIKE FIGHTERS",
        cost_mat: 60.0,
        cost_fuel: None,
        time: 80.0,
        requires: &["e.reaper"],
        units: &["shrike"],
        abilities: &[],
        mods: &[],
        desc: "MACHINE FIGHTERS OFF THE KRAKEN: THEY ANSWER OUR TOMCATS",
    },
    TechNode {
        id: "e.shahed",
        side: 2,
        tier: 2,
        name: "SHAHED SALVOS",
        cost_mat: 45.0,
        cost_fuel: None,
        time: 60.0,
        requires: &["e.reaper"],
        units: &["shahed"],
        abilities: &[],
        mods: &[],
        desc: "LOITERING MUNITIONS AT THE SPOTTED ALBATROSS OR OUR BUILDINGS",
    },
    TechNode {
        id: "e.mbt",
        side: 2,
        tier: 2,
        name: "SEIZED MAIN BATTLE TANKS",
        cost_mat: 70.0,
        cost_fuel: None,
        time: 90.0,
        requires: &["e.hover", "e.freight"],
        units: &["mbt"],
        abilities: &[],
        mods: &[],
        desc: "M1A2 SEPV3 AND T-90M BY LANDING CRAFT",
    },
    TechNode {
        id: "e.assault",
        side: 2,
        tier: 2,
        name: "MACHINE ASSAULT PROTOCOL",
        cost_mat: 40.0,
        cost_fuel: None,
        time: 50.0,
        requires: &["e.hover"],
        units: &[],
        abilities: &[],
        mods: &[("cap.time", 0.8)],
        desc: "THEIR LANDING PARTIES TAKE A PAD IN 80% OF THE TIME",
    },
    TechNode {
        id: "e.nanorepair",
        side: 2,
        tier: 2,
        name: "NANOREPAIR",
        cost_mat: 50.0,
        cost_fuel: None,
        time: 60.0,
        requires: &["e.fab"],
        units: &[],
        abilities: &[],
        mods: &[("ship.repair", 2.0), ("rebuild", 0.6), ("aa.build", 0.7)],
        desc: "THE KRAKEN REPAIRS TWICE AS FAST, BUILDINGS AND GUNS COME BACK SOONER",
    },
    TechNode {
        id: "e.leviathan",
        side: 2,
        tier: 3,
        name: "LEVIATHAN PROGRAMME",
        cost_mat: 100.0,
        cost_fuel: None,
        time: 90.0,
        requires: &["e.fab", "e.mbt"],
        units: &["battleship"],
        abilities: &[],
        mods: &[],
        desc: "IRONHOLD'S SHIPYARD STARTS THE RW-9 RAILGUN MONITOR",
    },
    TechNode {
        id: "e.yards",
        side: 2,
        tier: 3,
        name: "IRONHOLD YARDS",
        cost_mat: 60.0,
        cost_fuel: None,
        time: 60.0,
        requires: &["e.leviathan"],
        units: &[],
        abilities: &[],
        mods: &[("bship.rate", 1.5)],
        desc: "THE LEVIATHAN IS BUILT 50% FASTER",
    },
];

pub static GATES: &[Gate] = &[
    Gate { key: "heli", side: 1, r#where: &["game/js/main.js"] },
    Gate { key: "marine", side: 1, r#where: &["game/js/units/commander/fleet.js"] },
    Gate { key: "drone", side: 1, r#where: &["game/js/war.js"] },
    Gate { key: "aa", side: 0, r#where: &["game/js/war.js"] },
    Gate { key: "m151", side: 1, r#where: &["game/js/units/commander/fleet.js"] },
    Gate { key: "m35", side: 1, r#where: &["game/js/units/commander/fleet.js"] },
    Gate { key: "jet", side: 1, r#where: &["game/js/units/commander/fleet.js"] },
    Gate { key: "m113", side: 1, r#where: &["game/js/main.js"] },
    Gate { key: "escort", side: 1, r#where: &["game/js/units/air/airwar.js"] },
    Gate { key: "logistics", side: 1, r#where: &["game/js/main.js"] },
    Gate { key: "sling", side: 1, r#where: &["game/js/main.js"] },
    Gate { key: "trooplift", side: 1, r#where: &["game/js/main.js"] },
    Gate { key: "m60", side: 1, r#where: &["game/js/main.js"] },
    Gate { key: "tomcat", side: 1, r#where: &["game/js/units/commander/fleet.js"] },
    Gate { key: "sky", side: 1, r#where: &["game/js/war.js"] },
    Gate { key: "ch46", side: 1, r#where: &["game/js/units/commander/fleet.js"] },
    Gate { key: "transport", side: 2, r#where: &["game/js/war.js"] },
    Gate { key: "gunship", side: 2, r#where: &["game/js/war.js"] },
    Gate { key: "freighter", side: 2, r#where: &["game/js/war.js"] },
    Gate { key: "reaper", side: 2, r#where: &["game/js/units/air/airwar.js"] },
    Gate { key: "hovertank", side: 2, r#where: &["game/js/units/groundwar/groundwar.js"] },
    Gate { key: "lance", side: 2, r#where: &["game/js/units/defence/brain.js"] },
    Gate { key: "shrike", side: 2, r#where: &["game/js/units/air/airwar.js"] },
    Gate { key: "shahed", side: 2, r#where: &["game/js/units/air/airwar.js"] },
    Gate { key: "mbt", side: 2, r#where: &["game/js/units/groundwar/groundwar.js"] },
    Gate { key: "battleship", side: 2, r#where: &["game/js/war.js"] },
];

pub static MODS: &[(&str, &str)] = &[
    ("econ.mat", "materiel produced by the side's islands (war.js updateEconomy)"),
    ("econ.fuel", "fuel produced by the side's islands (war.js updateEconomy)"),
    ("cap.time", "time the side's units take to capture a pad (war.js updateCapture; < 1 is faster)"),
    ("sight", "every friendly sight radius on the fog map (war.js visionSources)"),
    ("aa.build", "time an AA gun takes to go up (war.js orderAA / think)"),
    ("aa.hp", "hit points of a new AA gun (war.js buildAA)"),
    ("rebuild", "time before a flattened building is rebuilt (war.js killStruct)"),
    ("ship.repair", "the carrier's self-repair rate (war.js updateEconomy)"),
    ("bship.rate", "the LEVIATHAN build rate (war.js updateEconomy)"),
    ("hp.drone", "CH-46 hit points (war.js makeAir)"),
    ("hp.gunship", "WASP hit points (war.js makeAir)"),
    ("hp.transport", "MV-22 hit points (war.js makeAir)"),
    ("medic", "sickbay recovery speed (units/groundwar/casevac.js)"),
];

pub static DOCTRINES: &[(u8, &str, &[&str])] = &[
    (
        1,
        "balanced",
        &[
            "p.cap",
            "p.amtrac",
            "p.logistics",
            "p.airmobile",
            "p.picket",
            "p.medicine",
            "p.yield",
            "p.helo",
            "p.mbt",
            "p.seabees",
            "p.tomcat",
            "p.damagectl",
            "p.sky",
        ],
    ),
    (1, "air", &["p.cap", "p.tomcat", "p.picket", "p.logistics", "p.yield", "p.helo", "p.seabees", "p.sky"]),
    (1, "ground", &["p.amtrac", "p.airmobile", "p.medicine", "p.mbt", "p.helo", "p.logistics", "p.yield", "p.seabees"]),
    (1, "econ", &["p.logistics", "p.yield", "p.seabees", "p.damagectl", "p.picket", "p.sky"]),
    (
        2,
        "balanced",
        &[
            "e.reaper",
            "e.hover",
            "e.fab",
            "e.shahed",
            "e.lance",
            "e.shrike",
            "e.mbt",
            "e.ceramic",
            "e.assault",
            "e.nanorepair",
            "e.leviathan",
            "e.yards",
        ],
    ),
    (2, "air", &["e.reaper", "e.ceramic", "e.shrike", "e.shahed", "e.fab", "e.lance", "e.hover"]),
    (2, "ground", &["e.hover", "e.assault", "e.fab", "e.mbt", "e.reaper", "e.lance"]),
    (2, "naval", &["e.fab", "e.hover", "e.mbt", "e.leviathan", "e.nanorepair", "e.yards", "e.reaper"]),
];
