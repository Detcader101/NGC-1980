//! Same controller doubles as the source fixture; actual read-only native fleet/research accounting.
use ngc_radio::{
    commandnet::HostError,
    operations::{Call, Features, OperationsHost, Ref, State},
};
use ngc_war::{
    fleet::{FLEET_TYPES, Fleet, FleetLog, FleetType},
    techtree::{Econ, LogEntry, Mode, Snapshot, Start, Tech, TechNode},
};
use serde_json::{Value, json};
use std::collections::HashMap;
pub fn fleet_type(t: &FleetType) -> Value {
    json!({"id":t.id,"short":t.short,"cost":t.cost})
}
pub fn tech_node(t: &TechNode) -> Value {
    let mut cost = json!({"mat":t.cost_mat});
    if let Some(f) = t.cost_fuel {
        cost["fuel"] = json!(f);
    }
    json!({"id":t.id,"name":t.name,"cost":cost})
}
pub struct Host {
    pub opaque_history: Option<Vec<Value>>,
    pub store: Value,
    pub flags: Value,
    pub fleet: Fleet,
    pub tech: Tech,
    pub objects: HashMap<Ref, Value>,
    pub islands: Vec<Ref>,
    pub units: Vec<Ref>,
    pub pending: Vec<Ref>,
    pub runs: Vec<Ref>,
    pub structures: HashMap<Ref, Vec<Ref>>,
    pub next: Ref,
    pub project: Option<Ref>,
}
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn assign(to: &mut Value, from: &Value) {
    for (k, v) in from.as_object().into_iter().flatten() {
        to[k] = v.clone();
    }
}
fn fleet_log(v: &Value) -> FleetLog {
    FleetLog {
        e: match text(&v["e"]) {
            "buy" => "buy",
            "take" => "take",
            "give" => "give",
            "lose" => "lose",
            _ => panic!("log"),
        },
        id: text(&v["id"]).into(),
        why: v["why"].as_str().map(str::to_owned),
    }
}
impl Host {
    pub fn new(patch: &Value) -> Self {
        let mut h = Self {
            opaque_history: None,
            store: json!({"mat":500,"fuel":100}),
            flags: json!({"denied":[],"credit":0,"presence":0,"dispatch":"normal","logisticsWhy":"","logisticsPhase":"active","requests":0,"carrierLost":false}),
            fleet: Fleet::new(FLEET_TYPES),
            tech: Tech::new(1, Start::Default),
            objects: HashMap::new(),
            islands: vec![],
            units: vec![],
            pending: vec![],
            runs: vec![],
            structures: HashMap::new(),
            next: 1,
            project: None,
        };
        assert_eq!(h.alloc(json!({})), 1);
        for i in [
            json!({"name":"HOME ISLAND","owner":1,"pad":{"x":0,"z":0},"structs":[]}),
            json!({"name":"SANDBAR","owner":0,"pad":{"x":200,"z":50},"structs":[]}),
            json!({"name":"CINDER","owner":0,"cave":true,"pad":{"x":400,"z":0},"structs":[]}),
        ] {
            let id = h.alloc(i);
            h.islands.push(id);
            h.structures.insert(id, vec![]);
        }
        h.apply(patch);
        h
    }
    fn alloc(&mut self, value: Value) -> Ref {
        let id = self.next;
        self.next += 1;
        self.objects.insert(id, value);
        id
    }
    fn list(&self, key: &str) -> &Vec<Ref> {
        match key {
            "units" => &self.units,
            "pending" => &self.pending,
            "runs" => &self.runs,
            _ => panic!("list"),
        }
    }
    fn list_mut(&mut self, key: &str) -> &mut Vec<Ref> {
        match key {
            "units" => &mut self.units,
            "pending" => &mut self.pending,
            "runs" => &mut self.runs,
            _ => panic!("list"),
        }
    }
    pub fn spawn(&mut self, key: &str, value: Value) -> Ref {
        let id = self.alloc(value);
        self.list_mut(key).push(id);
        id
    }
    fn patch_list(&mut self, key: &str, values: &[Value]) {
        self.list_mut(key).truncate(values.len());
        for (i, v) in values.iter().enumerate() {
            let mut v = v.clone();
            if key == "runs" {
                let island = self
                    .islands
                    .iter()
                    .find(|id| self.objects[id]["name"] == v["island"])
                    .copied()
                    .unwrap();
                v.as_object_mut().unwrap().remove("island");
                v["islandRef"] = json!(island);
            }
            if let Some(id) = self.list(key).get(i).copied() {
                self.objects.insert(id, v);
            } else {
                self.spawn(key, v);
            }
        }
    }
    fn idx(&self, id: &str) -> usize {
        self.fleet.types.iter().position(|t| t.id == id).unwrap()
    }
    pub fn fleet_json(&self) -> Value {
        let keyed = |list: &Vec<f64>| {
            self.fleet
                .types
                .iter()
                .zip(list)
                .map(|(t, v)| (t.id.to_owned(), json!(v)))
                .collect::<serde_json::Map<_, _>>()
        };
        let log = self
            .fleet
            .log
            .iter()
            .map(|l| {
                let mut v = json!({"e":l.e,"id":l.id});
                if let Some(w) = &l.why {
                    v["why"] = json!(w);
                }
                v
            })
            .collect::<Vec<_>>();
        json!({"n":keyed(&self.fleet.n),"lost":keyed(&self.fleet.lost),"bought":keyed(&self.fleet.bought),"log":self.opaque_history.as_ref().unwrap_or(&log)})
    }
    fn patch_fleet(&mut self, v: &Value) {
        for i in 0..self.fleet.types.len() {
            let id = self.fleet.types[i].id;
            for k in ["n", "lost", "bought"] {
                if let Some(value) = v[k].get(id) {
                    let a = match k {
                        "n" => &mut self.fleet.n,
                        "lost" => &mut self.fleet.lost,
                        _ => &mut self.fleet.bought,
                    };
                    a[i] = n(value);
                }
            }
        }
        if let Some(log) = v["log"].as_array() {
            self.opaque_history = log
                .iter()
                .any(|v| v.get("e").is_none())
                .then(|| log.clone());
            self.fleet.log = log
                .iter()
                .filter(|v| v.get("e").is_some())
                .map(fleet_log)
                .collect();
        }
    }
    pub fn tech_json(&self) -> Value {
        let s = self.tech.snapshot();
        json!({"side":s.side,"mode":s.mode.name(),"done":s.done,"current":s.current.map(|(id,t,time)|json!({"id":id,"t":t,"time":time})),"clock":s.clock})
    }
    pub fn read(&self) -> Value {
        let islands = self
            .islands
            .iter()
            .map(|id| {
                let mut v = self.objects[id].clone();
                v["structs"] = json!(
                    self.structures[id]
                        .iter()
                        .map(|s| self.objects[s].clone())
                        .collect::<Vec<_>>()
                );
                v
            })
            .collect::<Vec<_>>();
        let list = |key: &str| {
            self.list(key)
                .iter()
                .map(|id| {
                    let mut v = self.objects[id].clone();
                    if key == "runs" {
                        let island = v["islandRef"].as_u64().unwrap();
                        v.as_object_mut().unwrap().remove("islandRef");
                        v["island"] = self.objects[&island]["name"].clone();
                    }
                    v
                })
                .collect::<Vec<_>>()
        };
        json!({"store":self.store,"fleet":self.fleet_json(),"tech":self.tech_json(),"techLog":self.tech.log.iter().map(|l|json!({"e":l.e,"id":l.id,"t":l.t})).collect::<Vec<_>>(),"host":self.flags,"islands":islands,"units":list("units"),"pending":list("pending"),"runs":list("runs")})
    }
    pub fn apply(&mut self, p: &Value) {
        if let Some(s) = p.get("store") {
            assign(&mut self.store, s);
        }
        if let Some(s) = p.get("host") {
            assign(&mut self.flags, s);
        }
        if self.flags["carrierLost"] == true {
            self.objects.get_mut(&1).unwrap()["sinking"] = json!(1);
        } else {
            self.objects
                .get_mut(&1)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove("sinking");
        }
        if let Some(s) = p.get("fleet") {
            self.patch_fleet(s);
        }
        if let Some(s) = p.get("tech") {
            let old = self.tech.current.as_ref().map(|c| c.id.to_owned());
            let current = (!s["current"].is_null()).then(|| {
                (
                    text(&s["current"]["id"]).into(),
                    n(&s["current"]["t"]),
                    n(&s["current"]["time"]),
                )
            });
            self.tech.restore(&Snapshot {
                side: s["side"].as_u64().unwrap() as u8,
                mode: Mode::from_name(text(&s["mode"])),
                done: s["done"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| text(v).into())
                    .collect(),
                current,
                clock: n(&s["clock"]),
            });
            let new = self.tech.current.as_ref().map(|c| c.id.to_owned());
            if old != new {
                self.project = new.map(|id| self.alloc(json!({"id":id})));
            }
        }
        if let Some(log) = p["techLog"].as_array() {
            self.tech.log = log
                .iter()
                .map(|l| LogEntry {
                    e: match text(&l["e"]) {
                        "start" => "start",
                        "research" => "research",
                        "done" => "done",
                        "cancel" => "cancel",
                        _ => panic!("tech log"),
                    },
                    id: self
                        .tech
                        .nodes
                        .iter()
                        .find(|n| n.id == text(&l["id"]))
                        .unwrap()
                        .id,
                    t: n(&l["t"]),
                })
                .collect();
        }
        if let Some(list) = p["islands"].as_array() {
            for (i, v) in list.iter().enumerate() {
                let id = self.islands[i];
                let mut rest = v.clone();
                rest.as_object_mut().unwrap().remove("structs");
                assign(self.objects.get_mut(&id).unwrap(), &rest);
                if let Some(structs) = v["structs"].as_array() {
                    let mut ids = self.structures.remove(&id).unwrap();
                    ids.truncate(structs.len());
                    for (i, s) in structs.iter().enumerate() {
                        if let Some(id) = ids.get(i) {
                            self.objects.insert(*id, s.clone());
                        } else {
                            ids.push(self.alloc(s.clone()));
                        }
                    }
                    self.structures.insert(id, ids);
                }
            }
        }
        for k in ["units", "pending", "runs"] {
            if let Some(list) = p[k].as_array() {
                self.patch_list(k, list);
            }
        }
    }
    fn note_opaque(&mut self) {
        if let Some(log) = &mut self.opaque_history {
            let l = self.fleet.log.last().unwrap();
            let mut v = json!({"e":l.e,"id":l.id});
            if let Some(why) = &l.why {
                v["why"] = json!(why);
            }
            log.push(v);
            if log.len() > 80 {
                log.remove(0);
            }
        }
    }
    fn econ(&self) -> Econ {
        Econ {
            mat: n(&self.store["mat"]),
            fuel: n(&self.store["fuel"]),
        }
    }
}
impl OperationsHost for Host {
    fn state(&mut self) -> State {
        let mut objects = self.objects.clone();
        for id in &self.islands {
            objects.get_mut(id).unwrap()["structs"] = json!(
                self.structures[id]
                    .iter()
                    .map(|id| self.objects[id].clone())
                    .collect::<Vec<_>>()
            );
        }
        State {
            store: self.store.clone(),
            costs: Some(json!({"escort":30,"drone":40,"aa":30})),
            carrier: Some(1),
            islands: self.islands.clone(),
            units: self.units.clone(),
            pending: self.pending.clone(),
            runs: self.runs.clone(),
            objects,
            structures: self.structures.clone(),
            fleet_types: self.fleet.types.iter().map(fleet_type).collect(),
            tech_nodes: self.tech.nodes.iter().map(|t| tech_node(t)).collect(),
            tech_current: if self.tech.current.is_some() {
                self.project
            } else {
                None
            },
            tech_progress: self.tech.progress(),
            tech_remaining: self.tech.remaining(),
            features: Features {
                send_escort: true,
                send_drone: true,
                order_aa: true,
                research: true,
                allow: true,
                gate_msg: true,
                fleet: true,
                airdrop: true,
                logistics: true,
                logistics_watch: true,
            },
            base_station: None,
        }
    }
    fn call(&mut self, c: Call) -> Result<Value, HostError> {
        Ok(match c {
            Call::Allow(id) => json!(
                !self.flags["denied"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| *v == id)
            ),
            Call::GateMessage(id) => json!(format!("NEEDS {id} RESEARCH")),
            Call::PoolCredit(_) => self.flags["credit"].clone(),
            Call::Presence(_, _) => self.flags["presence"].clone(),
            Call::FleetType(id) => self
                .fleet
                .type_of(&id)
                .map(fleet_type)
                .unwrap_or(Value::Null),
            Call::FleetHas(id) => json!(self.fleet.has(&id)),
            Call::FleetTake(id) => {
                let ok = self.fleet.take(&id);
                if ok {
                    self.note_opaque();
                }
                json!(ok)
            }
            Call::FleetBuy(id) => {
                let mut mat = n(&self.store["mat"]);
                let result = self.fleet.buy(&id, &mut mat);
                if result.is_empty() {
                    self.note_opaque();
                }
                self.store["mat"] = json!(mat);
                json!(result)
            }
            Call::FleetTotal => json!(self.fleet.total()),
            Call::FleetCount(id) => json!(self.fleet.n_of(&id)),
            Call::FleetSnapshot(id) => {
                let i = self.idx(&id);
                json!({"mat":self.store["mat"],"n":self.fleet.n[i],"bought":self.fleet.bought[i],"log":self.fleet_json()["log"]})
            }
            Call::FleetRollback(id, v) => {
                let i = self.idx(&id);
                self.store["mat"] = v["mat"].clone();
                self.fleet.n[i] = n(&v["n"]);
                self.fleet.bought[i] = n(&v["bought"]);
                let log = v["log"].as_array().unwrap();
                self.opaque_history = log
                    .iter()
                    .any(|v| v.get("e").is_none())
                    .then(|| log.clone());
                self.fleet.log = log
                    .iter()
                    .filter(|v| v.get("e").is_some())
                    .map(fleet_log)
                    .collect();
                Value::Null
            }
            Call::SetMat(mat) => {
                self.store["mat"] = json!(mat);
                Value::Null
            }
            Call::RosterOut(_) => json!(false),
            Call::RosterAirdropWhy(_) | Call::AirdropCan(_) => json!(""),
            Call::SendEscort(island) => {
                if self.flags["dispatch"] == "refuse" {
                    return Ok(json!("NO LAUNCH"));
                }
                self.store["mat"] = json!(n(&self.store["mat"]) - 30.0);
                let cap = island.map(|id| self.state().object(id).clone());
                self.spawn("pending",json!({"type":"escort","side":1,"name":"VICTORY 201","cap":cap,"deckE":{"state":"hangar"},"ai":{"state":"deck"},"sim":{}}));
                if self.flags["dispatch"] == "lateThrow" {
                    return Err(HostError);
                }
                json!("LAUNCH QUEUED")
            }
            Call::SendDrone(island) => {
                self.store["mat"] = json!(n(&self.store["mat"]) - 40.0 + n(&self.flags["credit"]));
                let target = self.objects[&island]["name"].clone();
                self.spawn("units",json!({"type":"drone","side":1,"target":target,"rot":{"deployed":false,"AI":{"phase":"lift"}}}));
                json!("SEA KNIGHT LAUNCHED")
            }
            Call::OrderAa(island) => {
                if self.structures[&island].len() >= 4 {
                    return Ok(json!("NO ROOM"));
                }
                self.store["mat"] = json!(n(&self.store["mat"]) - 30.0);
                let id = self.alloc(json!({"kind":"aa","side":1,"building":12}));
                self.structures.get_mut(&island).unwrap().push(id);
                json!("BUILDING")
            }
            Call::AirdropOrder(kind, island) => {
                if self.flags["dispatch"] == "throw" {
                    return Err(HostError);
                }
                if self.flags["dispatch"] == "refuse" {
                    return Ok(json!("NO FLIGHT"));
                }
                self.spawn(
                    "runs",
                    json!({"type":kind,"islandRef":island,"call":"RAIDER 22","phase":"inbound"}),
                );
                if self.flags["dispatch"] == "lateThrow" {
                    return Err(HostError);
                }
                json!("")
            }
            Call::CanResearch(id) => match self.tech.can_research(&id, Some(&self.econ())) {
                Ok(()) => json!(true),
                Err(why) => json!(why),
            },
            Call::Research(id) => {
                let mut econ = self.econ();
                let result = self.tech.research(&id, Some(&mut econ));
                self.store["mat"] = json!(econ.mat);
                self.store["fuel"] = json!(econ.fuel);
                if let Some(c) = &self.tech.current {
                    let id = c.id;
                    self.project = Some(self.alloc(json!({"id":id})));
                }
                match result {
                    Ok(()) => json!(true),
                    Err(why) => json!(why),
                }
            }
            Call::TechHas(id) => json!(self.tech.has(&id)),
            Call::LogisticsCheck => self.flags["logisticsWhy"].clone(),
            Call::LogisticsStatus => json!("Fuel and field repair dispatched."),
            Call::LogisticsRequest => {
                self.flags["requests"] = json!(n(&self.flags["requests"]) + 1.0);
                json!({"ok":true})
            }
            Call::LogisticsWatch(_) => {
                json!({"state":self.flags["logisticsPhase"],"detail":"Field support."})
            }
            Call::Homing(_) => json!(false),
            _ => panic!("unconfigured fixture callback"),
        })
    }
}
