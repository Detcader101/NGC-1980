use ngc_golden::{Acc, Golden, Tol};
use ngc_radio::{
    commandnet::{HostError, Identities},
    fieldstations::{self as f, Call, FieldHost, Place, Roster, Squad, State},
};
use serde_json::{Value, json};
use std::collections::HashMap;
fn id(v: &Value) -> u64 {
    v.as_u64().unwrap()
}
fn refs(v: &Value) -> Vec<u64> {
    v.as_array().unwrap().iter().map(id).collect()
}
fn key(id: u64) -> String {
    id.to_string()
}
fn row_mut<'a>(raw: &'a mut Value, field: &str, id: u64) -> &'a mut Value {
    raw[field].as_array_mut().unwrap().iter_mut().find(|r| r["identity"] == id).unwrap()
}
fn packed(raw: &Value, id: u64) -> Value {
    let mut data = raw["objects"][key(id)].clone();
    for (k, r) in raw["links"][key(id)].as_object().into_iter().flatten() {
        data[k] = packed(raw, r.as_u64().unwrap());
    }
    data
}
fn place(raw: &Value, id: u64) -> Place {
    Place {
        identity: id,
        island: raw["links"][key(id)]["island"].as_u64(),
        target: raw["links"][key(id)]["pad"].as_u64().unwrap_or(id),
        data: packed(raw, id),
    }
}
struct Host {
    raw: Value,
}
impl Host {
    fn patch(&mut self, p: &Value) {
        for (k, v) in p["objects"].as_object().into_iter().flatten() {
            for (name, value) in v.as_object().unwrap() {
                self.raw["objects"][k][name] = value.clone();
            }
        }
        for (k, v) in p["links"].as_object().into_iter().flatten() {
            if self.raw["links"].get(k).is_none() {
                self.raw["links"][k] = json!({});
            }
            for (name, value) in v.as_object().unwrap() {
                self.raw["links"][k][name] = value.clone();
            }
        }
        for (kind, pk) in [("roster", "roster"), ("squads", "squads")] {
            for (k, v) in p[pk].as_object().into_iter().flatten() {
                let row = row_mut(&mut self.raw, kind, k.parse().unwrap());
                for (name, value) in v.as_object().unwrap() {
                    row["data"][name] = value.clone();
                }
            }
        }
        for (k, v) in p["flags"].as_object().into_iter().flatten() {
            self.raw["flags"][k] = v.clone();
        }
        if let Some(v) = p.get("currentOrder") {
            let next = id(&self.raw["nextOrder"]) + 1;
            self.raw["nextOrder"] = json!(next);
            self.raw["orderTokens"][key(id(&v[0]))] = json!(next);
            row_mut(&mut self.raw, "squads", id(&v[0]))["data"]["order"] = v[1].clone();
        }
    }
    fn effect(&mut self, e: Value) {
        self.raw["effects"].as_array_mut().unwrap().push(e);
    }
}
impl FieldHost for Host {
    fn state(&mut self) -> State {
        let objects = self.raw["objects"]
            .as_object()
            .unwrap()
            .keys()
            .map(|k| {
                let id = k.parse().unwrap();
                (id, packed(&self.raw, id))
            })
            .collect::<HashMap<_, _>>();
        let roster = self.raw["roster"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| Roster {
                identity: id(&r["identity"]),
                id: r["id"].as_str().unwrap().into(),
                data: r["data"].clone(),
            })
            .collect::<Vec<_>>();
        let squads = self.raw["squads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let sid = id(&r["identity"]);
                (
                    sid,
                    Squad {
                        identity: sid,
                        island: id(&r["island"]),
                        members: refs(&r["members"]),
                        data: r["data"].clone(),
                    },
                )
            })
            .collect();
        State {
            retained_roster: roster.iter().cloned().map(|r| (r.identity, r)).collect(),
            roster,
            units: refs(&self.raw["units"]),
            pending: refs(&self.raw["pending"]),
            ground_units: refs(&self.raw["groundUnits"]),
            unit_squads: self.raw["unitSquads"].as_array().unwrap().iter().map(|p| (id(&p[0]), id(&p[1]))).collect(),
            objects,
            squads,
            places: refs(&self.raw["places"]).iter().map(|id| place(&self.raw, *id)).collect(),
            retained_places: self.raw["objects"]
                .as_object()
                .unwrap()
                .keys()
                .map(|k| {
                    let id = k.parse().unwrap();
                    (id, place(&self.raw, id))
                })
                .collect(),
            player_position: self.raw["flags"]["playerPosition"] == true,
            stand_down: self.raw["flags"]["standDown"] == true,
        }
    }
    fn call(&mut self, c: Call) -> Result<Value, HostError> {
        Ok(match c {
            Call::Recall(sid) => {
                let data = &mut row_mut(&mut self.raw, "roster", sid)["data"];
                data["recalls"] = json!(data["recalls"].as_f64().unwrap_or(0.0) + 1.0);
                if data["recallResult"].is_null() { json!("") } else { data["recallResult"].clone() }
            }
            Call::HeliHome => json!({"ok":true,"detail":"Crew flying home.","watch":"huey"}),
            Call::ForwardWatch(_) => json!({"state":self.raw["flags"]["hueyState"],"detail":"Huey recovery."}),
            Call::StandDown(sid) => {
                let data = &mut row_mut(&mut self.raw, "roster", sid)["data"];
                data["standDowns"] = json!(data["standDowns"].as_f64().unwrap_or(0.0) + 1.0);
                if data["standDownWhy"].as_str().is_some_and(|s| !s.is_empty()) {
                    data["standDownWhy"].clone()
                } else {
                    data["out"] = json!(false);
                    json!("")
                }
            }
            Call::FlightSet(unit, state, reason) => {
                self.raw["objects"][key(unit)]["ai"]["state"] = json!(state);
                self.effect(json!({"op":"flightSet","id":unit,"state":state,"reason":reason}));
                Value::Null
            }
            Call::FlightPatrol(unit, target) => {
                if self.raw["links"].get(key(unit)).is_none() {
                    self.raw["links"][key(unit)] = json!({});
                }
                self.raw["links"][key(unit)]["cap"] = json!(target);
                Value::Null
            }
            Call::GroundOrder(sid, command) => {
                let token = id(&self.raw["nextOrder"]) + 1;
                self.raw["nextOrder"] = json!(token);
                self.raw["orderTokens"][key(sid)] = json!(token);
                row_mut(&mut self.raw, "squads", sid)["data"]["order"] = command.clone();
                self.effect(json!({"op":"groundOrder","id":sid,"command":command}));
                json!(token)
            }
            Call::CurrentOrder(sid) => self.raw["orderTokens"][key(sid)].clone(),
            Call::SquadSet(sid, k, v) => {
                row_mut(&mut self.raw, "squads", sid)["data"][k] = v;
                Value::Null
            }
            Call::ClearMarineFire(unit) => {
                let ai = &mut self.raw["objects"][key(unit)]["ai"];
                ai["fire"] = Value::Null;
                ai["law"] = json!(false);
                ai["frag"] = json!(false);
                Value::Null
            }
        })
    }
    fn player_position(&mut self) -> Option<Place> {
        self.effect(json!({"op":"playerPosition"}));
        self.raw["player"].as_u64().map(|id| place(&self.raw, id))
    }
}
struct Model {
    host: Host,
    ids: Identities,
    receipt: Value,
    result: Value,
    watch: Option<Value>,
}
impl Model {
    fn new(raw: &Value) -> Self {
        Self {
            host: Host { raw: raw.clone() },
            ids: Identities::default(),
            receipt: Value::Null,
            result: Value::Null,
            watch: None,
        }
    }
    fn dispatch(&mut self, call: &str, body: &str) {
        let before = self.host.raw.clone();
        let identity_before = self.ids.snapshot();
        let t = f::targets(&mut self.host, &mut self.ids).into_iter().find(|t| t.station.data["call"] == call).unwrap();
        let o = t.orders.into_iter().find(|o| o.data["body"] == body).unwrap();
        self.receipt = json!({"before":before,"identityBefore":identity_before,"call":call,"body":body});
        let e = f::execute(&o, &mut self.host).unwrap();
        self.result = e.value;
        self.watch = e.watch;
    }
    fn read(&mut self) -> Value {
        let watch = self.watch.as_ref().and_then(|w| f::watch(w, &mut self.host).unwrap());
        json!({"host":self.host.raw,"identity":self.ids.snapshot(),"receipt":self.receipt,"result":self.result,"watch":watch})
    }
    fn restore(s: &Value) -> Self {
        let mut m = Self::new(if s["receipt"].is_null() { &s["host"] } else { &s["receipt"]["before"] });
        m.ids =
            Identities::restore(if s["receipt"].is_null() { &s["identity"] } else { &s["receipt"]["identityBefore"] });
        if !s["receipt"].is_null() {
            m.dispatch(s["receipt"]["call"].as_str().unwrap(), s["receipt"]["body"].as_str().unwrap());
        }
        m.host.raw = s["host"].clone();
        m.ids = Identities::restore(&s["identity"]);
        m.result = s["result"].clone();
        m
    }
    fn step(&mut self, c: &Value) {
        if let Some(p) = c.get("patch") {
            self.host.patch(p);
        }
        if c["op"] == "dispatch" {
            self.dispatch(c["call"].as_str().unwrap(), c["body"].as_str().unwrap());
        }
    }
    fn target_data(&mut self) -> Value {
        let mut out = vec![];
        for t in f::targets(&mut self.host, &mut self.ids) {
            let mut data = t.station.data.clone();
            data["status"] = json!(t.status(&mut self.host));
            data["orders"] = json!(
                t.orders
                    .iter()
                    .map(|o| {
                        let mut v = o.data.clone();
                        v["validation"] = json!(f::validate(o, &mut self.host));
                        v
                    })
                    .collect::<Vec<_>>()
            );
            out.push(data);
        }
        json!(out)
    }
}
#[test]
fn source_field_contacts_factories_and_independent_watch_steps() {
    let mut restores = Acc::new("field stations exact independent restores", Tol::EXACT);
    let mut next = Acc::new("field source descriptors, actions, contacts and watchers", Tol::DEFAULT);
    let mut count = 0;
    for c in Golden::load("radio/fieldstations.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        if let Some(steps) = c["steps"].as_array() {
            for (i, step) in steps.iter().enumerate() {
                let mut m = Model::restore(&step["state"]);
                let at = format!("{name}/{i}");
                restores.json(&m.read(), &step["state"], &at);
                m.step(&step["input"]);
                next.json(&m.read(), &step["next"], &at);
                count += 1;
            }
        } else {
            let input = &c["input"];
            let got = if input["fn"] == "contact" {
                json!(f::contact_report(&input["args"][0]))
            } else {
                Model::new(&input["args"][0]).target_data()
            };
            next.json(&got, &c["output"], name);
        }
    }
    println!("{count} independently restored field actions/watch steps");
    let a = restores.report();
    let b = next.report();
    assert!(a && b);
}

// Live field station composition for the original radionetbench assertions.
use ngc_radio::commandnet::{CommandHost, CommandNet};
struct NetworkHost {
    field: Host,
    time: f64,
    allowed: bool,
    islands: Vec<u64>,
    marks: HashMap<String, u64>,
    next_place: u64,
    speech: Vec<Value>,
    feeds: Vec<Value>,
}
impl NetworkHost {
    fn new(raw: Value) -> Self {
        let islands = refs(&raw["places"]);
        Self {
            field: Host { raw },
            time: 0.0,
            allowed: true,
            islands,
            marks: HashMap::new(),
            next_place: 100000,
            speech: vec![],
            feeds: vec![],
        }
    }
    fn order(&mut self, t: &ngc_radio::commandnet::Station, o: &Value) -> f::Order {
        f::targets(&mut self.field, &mut Identities::default())
            .into_iter()
            .find(|s| s.station.identity == t.identity)
            .unwrap()
            .orders
            .into_iter()
            .find(|r| r.data["body"] == o["body"])
            .unwrap()
    }
    fn mark(&mut self, n: &mut CommandNet, x: f64, z: f64, island: Option<u64>) -> Option<Value> {
        let v = n.mark(x, z, island.map(|id| packed(&self.field.raw, id)).unwrap_or(Value::Null))?;
        let id = self.next_place;
        self.next_place += 1;
        let name = v["name"].as_str().unwrap().to_owned();
        let mut data = v.clone();
        data.as_object_mut().unwrap().remove("island");
        self.field.raw["objects"][id.to_string()] = data;
        if let Some(island) = island {
            self.field.raw["links"][id.to_string()] = json!({"island":island});
        }
        self.marks.insert(name, id);
        Some(v)
    }
    fn send(&mut self, n: &mut CommandNet, call: &str, body: &str) -> Value {
        n.receive(&[json!({"transcript":format!("{call}, this is Command. {body}. Over."),"confidence":1})], self)
    }
}
impl CommandHost for NetworkHost {
    fn now(&mut self) -> f64 {
        self.time
    }
    fn allowed(&mut self) -> bool {
        self.allowed
    }
    fn islands(&mut self) -> Vec<Value> {
        self.islands.iter().map(|id| packed(&self.field.raw, *id)).collect()
    }
    fn stations(&mut self, places: &[Value], ids: &mut Identities) -> Vec<ngc_radio::commandnet::Station> {
        let refs = places
            .iter()
            .enumerate()
            .map(
                |(i, p)| if i < self.islands.len() { self.islands[i] } else { self.marks[p["name"].as_str().unwrap()] },
            )
            .collect::<Vec<_>>();
        self.field.raw["places"] = json!(refs);
        f::targets(&mut self.field, ids).into_iter().map(|t| t.station).collect()
    }
    fn status(&mut self, t: &ngc_radio::commandnet::Station) -> Option<String> {
        f::targets(&mut self.field, &mut Identities::default())
            .into_iter()
            .find(|s| s.station.identity == t.identity)
            .map(|t| t.status(&mut self.field))
    }
    fn validate(&mut self, t: &ngc_radio::commandnet::Station, o: &Value) -> Result<Option<Value>, HostError> {
        let o = self.order(t, o);
        let why = f::validate(&o, &mut self.field);
        Ok((!why.is_empty()).then(|| json!(why)))
    }
    fn execute(
        &mut self,
        t: &ngc_radio::commandnet::Station,
        o: &Value,
        _: &str,
        _: &Value,
    ) -> Result<ngc_radio::commandnet::Execution, HostError> {
        let o = self.order(t, o);
        f::execute(&o, &mut self.field)
    }
    fn watch(&mut self, w: &Value) -> Result<Option<Value>, HostError> {
        f::watch(w, &mut self.field)
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.feeds.push(json!({"text":text,"kind":kind}));
    }
    fn speak(&mut self, v: Value) {
        self.speech.push(v);
    }
}
fn original_raw() -> Value {
    Golden::load("radio/fieldstations.reference.json").cases().next().unwrap()["input"]["args"][0].clone()
}
fn check(v: bool, name: &str) {
    assert!(v, "{name}");
    println!("PASS {name}");
}
#[test]
fn original_ground_radio_and_roster_recovery_assertions() {
    let mut raw = original_raw();
    raw["units"] = json!([]);
    raw["pending"] = json!([]);
    let mut h = NetworkHost::new(raw);
    let mut n = CommandNet::new();
    check(
        h.send(&mut n, "Hotel one", "Move to Sandbar")["ok"] == true
            && h.field.raw["squads"][0]["data"]["order"]["type"] == "take",
        "move uses the real AI take objective, so arrival is recognized",
    );
    check(
        h.send(&mut n, "Hotel one", "Move to Cinder")["ok"] == false
            && h.field.raw["squads"][0]["data"]["order"]["x"].as_f64() == Some(25.0),
        "ground squad cannot walk between islands",
    );
    check(
        h.send(&mut n, "Hotel one", "Rally on me")["ok"] == true
            && h.field.raw["squads"][0]["data"]["order"]["x"].as_f64() == Some(5.0),
        "rally snapshots actual Command position",
    );
    check(
        h.send(&mut n, "Hotel one", "Formation column")["ok"] == true
            && h.field.raw["squads"][0]["data"]["formation"] == "column",
        "formation message changes squad formation",
    );
    check(
        h.send(&mut n, "Hotel one", "Cease fire")["ok"] == true
            && h.field.raw["squads"][0]["data"]["firePolicy"] == "hold",
        "cease fire persists on squad",
    );
    h.send(&mut n, "Hotel one", "Move to Sandbar");
    check(h.field.raw["squads"][0]["data"]["firePolicy"] == "hold", "new movement does not silently resume fire");
    h.send(&mut n, "Hotel one", "Resume fire");
    check(
        h.field.raw["squads"][0]["data"]["firePolicy"] == "free",
        "explicit resume returns fire decisions to squad leader",
    );
    check(
        f::contact_report(&squad_data(&mut h.field, 30)) == "No contacts reported.",
        "contact report has no access to hidden world enemies",
    );
    h.field.raw["squads"][0]["data"]["know"] =
        json!([[99,{"x":0,"z":-70,"t":0,"conf":0.6,"seen":false,"kind":"strider"}]]);
    check(
        f::contact_report(&squad_data(&mut h.field, 30)).contains("Last reported position; not in sight"),
        "stale perception is reported as last known, never current visual",
    );
    let mark = h.mark(&mut n, 15.0, 20.0, Some(1)).unwrap();
    check(
        mark["name"] == "Point Alpha"
            && h.send(&mut n, "Hotel one", "Move to Point Alpha")["ok"] == true
            && h.field.raw["squads"][0]["data"]["order"]["x"].as_f64() == Some(15.0),
        "named map point reaches actual ground controller",
    );
    check(
        h.mark(&mut n, f64::INFINITY, 0.0, None).is_none() && h.mark(&mut n, 99999.0, 0.0, None).is_none(),
        "invalid map coordinates rejected",
    );
    n.reset();
    check(
        n.pending().is_empty() && n.tasks.is_empty() && n.traffic.is_empty() && n.marks.is_empty(),
        "new war clears all orders, traffic and map points",
    );
    check(
        n.targets(&mut h).iter().find(|t| t.data["id"].as_str().unwrap().starts_with("squad:")).unwrap().data["call"]
            == "Hotel one",
        "new war resets unit callsigns",
    );
    // Same roster states as radionetbench's completion, takeover, loss and structured Huey cases.
    let mut n = CommandNet::new();
    h.send(&mut n, "Falcon one one", "Return to base");
    check(n.tasks.last().unwrap().data["state"] == "active", "roster jet recall stays active while crew flies home");
    check(
        h.send(&mut n, "Falcon one one", "Return to base")["ok"] == false
            && h.field.raw["roster"][0]["data"]["recalls"].as_f64() == Some(1.0),
        "duplicate active recall cannot create another watcher or recall execution",
    );
    h.field.raw["roster"][0]["data"]["canStandDown"] = json!(true);
    n.update(1.0, &mut h);
    check(
        n.tasks.last().unwrap().data["state"] == "complete",
        "roster jet recovery completes only when parked on deck",
    );
    h.field.raw["roster"][0]["data"]["canStandDown"] = json!(false);
    h.send(&mut n, "Falcon one one", "Return to base");
    h.field.raw["roster"][0]["data"]["active"] = json!(true);
    n.update(1.0, &mut h);
    check(n.tasks.last().unwrap().data["state"] == "cancelled", "pilot takeover cancels automated jet recovery task");
    h.field.raw["roster"][0]["data"]["active"] = json!(false);
    h.send(&mut n, "Falcon one one", "Return to base");
    h.field.raw["roster"][0]["data"]["out"] = json!(false);
    n.update(1.0, &mut h);
    check(n.tasks.last().unwrap().data["state"] == "failed", "jet lost during recovery fails the task");
    h.send(&mut n, "Huey one", "Return to base");
    check(
        n.tasks.last().unwrap().data["state"] == "active",
        "Huey structured host result retains its actual recovery watcher",
    );
    h.field.raw["flags"]["hueyState"] = json!("complete");
    n.update(1.0, &mut h);
    check(n.tasks.last().unwrap().data["state"] == "complete", "Huey recovery task follows host landing outcome");
}
#[test]
fn original_twelve_open_tasks_and_forty_history_limits() {
    let mut raw = original_raw();
    raw["units"] = json!([]);
    raw["pending"] = json!([]);
    raw["roster"] = json!([]);
    raw["squads"] = json!([]);
    raw["groundUnits"] = json!([]);
    raw["unitSquads"] = json!([]);
    for i in 0..13 {
        let member = 1000 + i;
        let squad = 2000 + i;
        raw["objects"][member.to_string()] = json!({"id":100+i,"kind":"marine","side":1,"alive":true,"able":true,"role":"sl","x":-100,"z":0,"ai":{"own":[]}});
        raw["groundUnits"].as_array_mut().unwrap().push(json!(member));
        raw["unitSquads"].as_array_mut().unwrap().push(json!([member, squad]));
        raw["squads"].as_array_mut().unwrap().push(
            json!({"identity":squad,"island":1,"members":[member],"data":{"marines":true,"state":"move","know":[]}}),
        );
    }
    let mut h = NetworkHost::new(raw);
    let mut n = CommandNet::new();
    let names = n.targets(&mut h).iter().map(|t| t.data["call"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    for name in &names[..12] {
        assert!(h.send(&mut n, name, "Move to Sandbar")["ok"] == true);
    }
    check(
        h.send(&mut n, &names[12], "Move to Sandbar")["ok"] == false
            && h.field.raw["squads"][12]["data"].get("order").is_none(),
        "thirteenth immediate movement cannot execute or allocate a watcher",
    );
    check(
        h.send(&mut n, &names[1], "Cease fire")["ok"] == true
            && h.field.raw["squads"][1]["data"]["firePolicy"] == "hold",
        "cease fire remains available with twelve open tasks",
    );
    check(
        h.send(&mut n, &names[0], "Defend Sandbar")["ok"] == true
            && n.tasks.iter().filter(|t| t.data["state"] == "active").count() == 12,
        "new movement reuses the same squad’s task slot",
    );
    check(
        h.send(&mut n, &names[0], "Hold position")["ok"] == true
            && n.tasks.iter().filter(|t| t.data["state"] == "active").count() == 11,
        "hold remains available and immediately closes superseded movement",
    );
    check(h.send(&mut n, &names[12], "Move to Sandbar")["ok"] == true, "freed movement slot accepts another squad");
    for _ in 0..100 {
        h.send(&mut n, &names[0], "Hold position");
        h.send(&mut n, &names[1], "Formation line");
    }
    check(
        n.tasks.len() <= 40 && n.tasks.iter().filter(|t| t.data["state"] == "active").count() <= 12,
        "repeated immediate orders retain bounded history and live watchers",
    );
}

fn squad_data(h: &mut Host, id: u64) -> Value {
    let st = h.state();
    let q = &st.squads[&id];
    let mut d = q.data.clone();
    d["members"] = json!(q.members.iter().map(|id| st.objects[id].clone()).collect::<Vec<_>>());
    d
}
