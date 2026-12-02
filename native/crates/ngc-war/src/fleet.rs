//! COMMANDER: the fleet ledger. A port of `game/js/units/commander/fleet.js`: one ledger of everything the ALBATROSS
//! group can still put into the war (units in reserve, written off, bought). Pure. The JS objects keyed by id (`n`,
//! `lost`, `bought`) are kept in `FLEET_TYPES` order.

use ngc_core::jsmath::max;

/// One type of the ledger.
#[derive(Debug)]
pub struct FleetType {
    pub id: &'static str,
    pub label: &'static str,
    pub short: &'static str,
    pub cost: f64,
    pub start: f64,
    pub at: &'static [&'static str],
    pub kind: &'static str,
    pub support: bool,
    pub note: &'static str,
}

/// `F.log` entries: `{ e, id, why? }` (the last 80).
#[derive(Clone, Debug, PartialEq)]
pub struct FleetLog {
    pub e: &'static str,
    pub id: String,
    pub why: Option<String>,
}

/// `F.strip()` entries.
#[derive(Clone, Debug, PartialEq)]
pub struct StripItem {
    pub id: &'static str,
    pub short: &'static str,
    pub n: f64,
    pub out: f64,
    pub lost: f64,
}

/// `createFleet(types)`.
#[derive(Clone, Debug)]
pub struct Fleet {
    pub types: &'static [FleetType],
    pub n: Vec<f64>,
    pub lost: Vec<f64>,
    pub bought: Vec<f64>,
    pub log: Vec<FleetLog>,
}

impl Fleet {
    pub fn new(types: &'static [FleetType]) -> Fleet {
        let k = types.len();
        let mut f = Fleet { types, n: vec![0.0; k], lost: vec![0.0; k], bought: vec![0.0; k], log: Vec::new() };
        f.reset();
        f
    }
    fn idx(&self, id: &str) -> Option<usize> {
        self.types.iter().position(|t| t.id == id)
    }
    fn note(&mut self, e: &'static str, id: &str, why: Option<String>) {
        self.log.push(FleetLog { e, id: id.into(), why });
        if self.log.len() > 80 {
            self.log.remove(0);
        }
    }
    /// `F.reset()`.
    pub fn reset(&mut self) {
        for (i, t) in self.types.iter().enumerate() {
            self.n[i] = t.start;
            self.lost[i] = 0.0;
            self.bought[i] = 0.0;
        }
        self.log.clear();
    }
    /// `F.type(id)`.
    pub fn type_of(&self, id: &str) -> Option<&'static FleetType> {
        self.idx(id).map(|i| &self.types[i])
    }
    /// `F.n[id]` (undefined: None).
    pub fn n_of(&self, id: &str) -> Option<f64> {
        self.idx(id).map(|i| self.n[i])
    }
    /// `F.has(id)`.
    pub fn has(&self, id: &str) -> bool {
        self.idx(id).is_some_and(|i| self.n[i] > 0.0)
    }
    /// `F.take(id)`: one out of reserve (a spawn); false when there is none.
    pub fn take(&mut self, id: &str) -> bool {
        if !self.has(id) {
            return false;
        }
        let i = self.idx(id).unwrap();
        self.n[i] -= 1.0;
        self.note("take", id, None);
        true
    }
    /// `F.give(id, k)`: back into reserve.
    pub fn give(&mut self, id: &str, k: f64) {
        let Some(i) = self.idx(id) else { return };
        self.n[i] += k;
        self.note("give", id, None);
    }
    /// `F.lose(id, why)`: written off.
    pub fn lose(&mut self, id: &str, why: &str) {
        let Some(i) = self.idx(id) else { return };
        self.lost[i] += 1.0;
        self.note("lose", id, Some(why.into()));
    }
    /// `F.buy(id, S)`: '' when bought (S.mat paid), else the reason.
    pub fn buy(&mut self, id: &str, mat: &mut f64) -> String {
        let Some(i) = self.idx(id) else { return "NO SUCH UNIT".into() };
        let t = &self.types[i];
        if *mat < t.cost {
            return format!(
                "{} COSTS {} MATERIEL  -  YOU HAVE {}",
                t.short,
                ngc_core::jsutil::js_num_str(t.cost),
                ngc_core::jsutil::js_num_str(mat.floor())
            );
        }
        *mat -= t.cost;
        self.n[i] += 1.0;
        self.bought[i] += 1.0;
        self.note("buy", id, None);
        String::new()
    }
    /// `F.total()`.
    pub fn total(&self) -> f64 {
        self.n.iter().fold(0.0, |s, &n| s + max(0.0, n))
    }
    /// `F.losses()`.
    pub fn losses(&self) -> f64 {
        self.lost.iter().fold(0.0, |s, &n| s + n)
    }
    /// `F.spent(outAlive)`: nothing in reserve and nothing alive out (support types do not keep a war going).
    pub fn spent(&self, out_alive: &dyn Fn(&str) -> bool) -> bool {
        self.types.iter().enumerate().all(|(i, t)| t.support || (self.n[i] <= 0.0 && !out_alive(t.id)))
    }
    /// `F.strip(outAlive)`: the HUD strip (`outAlive` may answer a count).
    pub fn strip(&self, out_alive: &dyn Fn(&str) -> f64) -> Vec<StripItem> {
        self.types
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let o = out_alive(t.id);
                StripItem {
                    id: t.id,
                    short: t.short,
                    n: max(0.0, self.n[i]),
                    out: if o.is_nan() { 0.0 } else { o },
                    lost: self.lost[i],
                }
            })
            .collect()
    }
}

/// `FLEET_TYPES` (generated from units/commander/fleet.js)
pub static FLEET_TYPES: &[FleetType] = &[
    FleetType {
        id: "heli",
        label: "UH-1H HUEY",
        short: "HUEY",
        cost: 60.0,
        start: 3.0,
        at: &["ship", "island"],
        kind: "air",
        support: false,
        note: "UTILITY HELICOPTER",
    },
    FleetType {
        id: "jet",
        label: "F/A-18A HORNET",
        short: "HORNET",
        cost: 80.0,
        start: 2.0,
        at: &["ship"],
        kind: "air",
        support: false,
        note: "STRIKE FIGHTER  -  CAT 1",
    },
    FleetType {
        id: "tomcat",
        label: "F-14A TOMCAT",
        short: "TOMCAT",
        cost: 100.0,
        start: 2.0,
        at: &["ship"],
        kind: "air",
        support: false,
        note: "FLEET FIGHTER  -  CAT 1",
    },
    FleetType {
        id: "m60",
        label: "M60A3 TTS",
        short: "M60",
        cost: 60.0,
        start: 1.0,
        at: &["ship", "island"],
        kind: "ground",
        support: false,
        note: "MAIN BATTLE TANK",
    },
    FleetType {
        id: "m113",
        label: "M113A2",
        short: "M113",
        cost: 30.0,
        start: 1.0,
        at: &["ship", "island"],
        kind: "ground",
        support: false,
        note: "ARMOURED PERSONNEL CARRIER",
    },
    FleetType {
        id: "m151",
        label: "M151A2 MUTT",
        short: "JEEP",
        cost: 10.0,
        start: 2.0,
        at: &["ship", "island"],
        kind: "ground",
        support: false,
        note: "JEEP  -  M60 ON A PEDESTAL",
    },
    FleetType {
        id: "m35",
        label: "M35A2",
        short: "TRUCK",
        cost: 20.0,
        start: 1.0,
        at: &["ship", "island"],
        kind: "ground",
        support: false,
        note: "TWO AND A HALF TON TRUCK",
    },
    FleetType {
        id: "marine",
        label: "MARINE RIFLEMAN",
        short: "MARINES",
        cost: 5.0,
        start: 6.0,
        at: &["ship", "island"],
        kind: "foot",
        support: false,
        note: "ON FOOT  -  M16A1, ALICE GEAR",
    },
    FleetType {
        id: "ch46",
        label: "CH-46E SEA KNIGHT",
        short: "CH-46",
        cost: 70.0,
        start: 2.0,
        at: &["ship", "island"],
        kind: "air",
        support: false,
        note: "MEDIUM ASSAULT HELICOPTER  -  13 MARINES",
    },
    FleetType {
        id: "c130",
        label: "C-130H HERCULES",
        short: "C-130",
        cost: 120.0,
        start: 1.0,
        at: &["airbase"],
        kind: "air",
        support: true,
        note: "TACTICAL AIRLIFT  -  FROM THE AIR BASE",
    },
    FleetType {
        id: "sr71",
        label: "SR-71A BLACKBIRD",
        short: "SR-71",
        cost: 400.0,
        start: 1.0,
        at: &["airbase"],
        kind: "air",
        support: true,
        note: "STRATEGIC RECONNAISSANCE  -  FROM THE AIR BASE",
    },
];
