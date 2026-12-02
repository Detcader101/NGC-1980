//! voice/operations.js. Resource controllers stay host-owned; receipts/watchers retain actual object handles.
use crate::{
    commandnet::{Execution, HostError, Station},
    commands::{js_string, number_text},
};
use ngc_core::jsmath as m;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
pub type Ref = u64;
#[derive(Clone, Debug, Default)]
pub struct Features {
    pub send_escort: bool,
    pub send_drone: bool,
    pub order_aa: bool,
    pub research: bool,
    pub allow: bool,
    pub gate_msg: bool,
    pub fleet: bool,
    pub airdrop: bool,
    pub logistics: bool,
    pub logistics_watch: bool,
}
/// Function-free live host view. `objects` includes objects retained by active watchers after removal from lists.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub store: Value,
    pub costs: Option<Value>,
    pub carrier: Option<Ref>,
    pub islands: Vec<Ref>,
    pub units: Vec<Ref>,
    pub pending: Vec<Ref>,
    pub runs: Vec<Ref>,
    pub objects: HashMap<Ref, Value>,
    pub structures: HashMap<Ref, Vec<Ref>>,
    pub fleet_types: Vec<Value>,
    pub tech_nodes: Vec<Value>,
    pub tech_current: Option<Ref>,
    pub tech_progress: f64,
    pub tech_remaining: f64,
    pub features: Features,
    pub base_station: Option<Station>,
}
impl State {
    pub fn object(&self, id: Ref) -> &Value {
        self.objects.get(&id).unwrap_or(&Value::Null)
    }
    fn cost(&self, key: &str) -> f64 {
        if let Some(cost) = &self.costs {
            n(&cost[key], f64::NAN)
        } else {
            match key {
                "drone" => 40.0,
                _ => 30.0,
            }
        }
    }
    fn aircraft(&self) -> Vec<Ref> {
        let mut seen = HashSet::new();
        self.units.iter().chain(&self.pending).copied().filter(|id| seen.insert(*id)).collect()
    }
}
/// These are calls to existing controllers, not radio implementations of flight, fleet or research simulation.
#[derive(Clone, Debug)]
pub enum Call {
    Allow(String),
    GateMessage(String),
    PoolCredit(f64),
    Presence(Ref, u8),
    SendEscort(Option<Ref>),
    SendDrone(Ref),
    OrderAa(Ref),
    SetMat(f64),
    FleetType(String),
    FleetHas(String),
    FleetBuy(String),
    FleetTake(String),
    FleetTotal,
    FleetCount(String),
    FleetSnapshot(String),
    FleetRollback(String, Value),
    RosterOut(String),
    RosterAirdropWhy(String),
    AirdropCan(String),
    AirdropOrder(String, Ref),
    CanResearch(String),
    Research(String),
    TechHas(String),
    LogisticsCheck,
    LogisticsRequest,
    LogisticsStatus,
    LogisticsWatch(Option<Value>),
    Homing(Ref),
    BaseStatus(Value),
    BaseValidate(Value, Value),
    BaseExecute(Value, Value),
    BaseWatch(Value),
}
pub trait OperationsHost {
    fn state(&mut self) -> State;
    fn call(&mut self, call: Call) -> Result<Value, HostError>;
}
#[derive(Clone, Debug)]
pub enum Action {
    Cap(Option<Ref>),
    Troops(Ref),
    Drop(String, Ref),
    Defense(Ref),
    Replacement(String),
    Research(String),
    Logistics,
    Base(Value),
}
#[derive(Clone, Debug)]
pub struct Order {
    pub data: Value,
    pub action: Action,
}
#[derive(Clone, Debug)]
pub struct Controller {
    pub station: Station,
    pub orders: Vec<Order>,
    kind: &'static str,
}
#[derive(Clone, Debug)]
pub struct RadioOperations {
    pub identities: [u64; 4],
    pub air_cost: f64,
}
fn n(v: &Value, default: f64) -> f64 {
    v.as_f64().unwrap_or(default)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(v) => v.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(v) => !v.is_empty(),
        _ => true,
    }
}
fn fail(reason: impl Into<String>) -> Execution {
    Execution::response(json!({"ok":false,"reason":reason.into()}))
}
fn report(state: &str, detail: String) -> Value {
    json!({"state":state,"detail":detail})
}
fn query(h: &mut dyn OperationsHost, c: Call) -> Value {
    h.call(c).expect("source controller query throws")
}
fn gate(h: &mut dyn OperationsHost, key: &str) -> String {
    let st = h.state();
    if !st.features.allow || truth(&query(h, Call::Allow(key.into()))) {
        return String::new();
    }
    let why = if st.features.gate_msg { query(h, Call::GateMessage(key.into())) } else { Value::Null };
    if truth(&why) { js_string(&why) } else { "Equipment not available.".into() }
}
fn funds(st: &State, cost: f64) -> String {
    if n(&st.store["mat"], 0.0) < cost {
        format!("Need {} materiel. {} available.", number_text(cost), number_text(n(&st.store["mat"], 0.0).floor()))
    } else {
        String::new()
    }
}
fn place_check(st: &State, id: Ref) -> String {
    if !st.islands.contains(&id) || !truth(&st.object(id)["pad"]) {
        "Destination is no longer available.".into()
    } else {
        String::new()
    }
}
fn load(kind: &str) -> &str {
    match kind {
        "m151" => "jeep",
        "m35" => "truck",
        _ => "armored personnel carrier",
    }
}
fn replacement<'a>(kind: &str, short: &'a str) -> &'a str {
    match kind {
        "heli" => "Huey",
        "jet" => "Hornet",
        "tomcat" => "Tomcat",
        "m60" => "tank",
        "m113" => "armored personnel carrier",
        "m151" => "jeep",
        "m35" => "truck",
        "marine" => "Marine",
        "ch46" => "Sea Knight",
        _ => short,
    }
}
fn alive(v: &Value) -> bool {
    !truth(&v["dead"]) && !truth(&v["dying"]) && !truth(&v["gone"])
}
fn new_order(action: Action, key: &str, label: &str, suffix: &str, place: Option<Ref>, cost: f64, st: &State) -> Order {
    let mut data = json!({"action":key,"label":label,"body":format!("{label}{}{suffix}",if suffix.is_empty(){""}else{" "}),"place":place.map(|id|st.object(id).clone()),"cost":cost,"requiresReadback":true});
    if let Some(place) = place {
        if let Some(name) = st.object(place).get("name") {
            data["destination"] = name.clone();
        }
    }
    Order { data, action }
}
impl RadioOperations {
    pub fn new(identities: [u64; 4]) -> Self {
        Self { identities, air_cost: 10.0 }
    }
    pub fn targets(&self, h: &mut dyn OperationsHost) -> Vec<Controller> {
        let st = h.state();
        let mut out = vec![];
        if let Some(base) = st.base_station.clone() {
            let orders = base.data["orders"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|data| Order { data: data.clone(), action: Action::Base(base.handle.clone()) })
                .collect();
            out.push(Controller { station: base, orders, kind: "base" });
        }
        let mut add = |index: usize,
                       kind: &'static str,
                       call: &str,
                       channel: &str,
                       role: &str,
                       label: &str,
                       orders: Vec<Order>| {
            let data = json!({"id":format!("control:{kind}"),"call":call,"channel":channel,"role":role,"label":label,"who":format!("controller:{kind}"),"net":"uhf","identity":{},"orders":orders.iter().map(|o|o.data.clone()).collect::<Vec<_>>()});
            out.push(Controller {
                station: Station { data, identity: self.identities[index], handle: json!({"controller":kind}) },
                orders,
                kind,
            });
        };
        if st.features.send_escort {
            let orders = std::iter::once(None)
                .chain(st.islands.iter().map(|id| Some(*id)))
                .map(|place| {
                    let dest = place.map(|id| s(st.object(id), "name")).unwrap_or("Albatross");
                    let mut o = new_order(
                        Action::Cap(place),
                        "cap",
                        "Request combat air patrol",
                        &format!("over {dest}"),
                        place,
                        st.cost("escort"),
                        &st,
                    );
                    o.data["destination"] = json!(dest);
                    o
                })
                .collect();
            add(0, "air", "Air Boss", "air", "boss", "Flight operations", orders);
        }
        if st.features.send_drone || st.features.airdrop {
            let mut orders = vec![];
            if st.features.send_drone {
                for id in &st.islands {
                    let price = st.cost("drone");
                    let credit = n(&query(h, Call::PoolCredit(price)), 0.0);
                    orders.push(new_order(
                        Action::Troops(*id),
                        "trooplift",
                        "Request troop lift",
                        &format!("to {}", s(st.object(*id), "name")),
                        Some(*id),
                        price - credit,
                        &st,
                    ));
                }
            }
            if st.features.airdrop && st.features.fleet {
                for kind in ["m151", "m35", "m113"] {
                    let t = query(h, Call::FleetType(kind.into()));
                    if !truth(&t) {
                        continue;
                    }
                    for id in &st.islands {
                        let has = truth(&query(h, Call::FleetHas(kind.into())));
                        let cost = self.air_cost + if has { 0.0 } else { n(&t["cost"], f64::NAN) };
                        orders.push(new_order(
                            Action::Drop(kind.into(), *id),
                            &format!("airdrop:{kind}"),
                            &format!("Request air drop {}", load(kind)),
                            &format!("at {}", s(st.object(*id), "name")),
                            Some(*id),
                            cost,
                            &st,
                        ));
                    }
                }
            }
            add(1, "transport", "Transport", "support", "command", "Troop and cargo lift", orders);
        }
        let mut supply = vec![];
        if st.features.order_aa {
            for id in &st.islands {
                supply.push(new_order(
                    Action::Defense(*id),
                    "airdefense",
                    "Request air defense",
                    &format!("at {}", s(st.object(*id), "name")),
                    Some(*id),
                    st.cost("aa"),
                    &st,
                ));
            }
        }
        if st.features.fleet {
            for t in &st.fleet_types {
                let kind = s(t, "id");
                supply.push(new_order(
                    Action::Replacement(kind.into()),
                    &format!("replacement:{kind}"),
                    &format!("Request replacement {}", replacement(kind, s(t, "short"))),
                    "",
                    None,
                    n(&t["cost"], f64::NAN),
                    &st,
                ));
            }
        }
        if st.features.logistics {
            supply.push(new_order(
                Action::Logistics,
                "fieldlogistics",
                "Request fuel and field repair",
                "",
                None,
                0.0,
                &st,
            ));
        }
        if !supply.is_empty() {
            add(2, "supply", "Supply", "support", "command", "Supply and field support", supply);
        }
        if st.features.research {
            let mut orders = vec![];
            for node in &st.tech_nodes {
                let id = s(node, "id");
                let mut o = new_order(
                    Action::Research(id.into()),
                    &format!("research:{id}"),
                    &format!("Request research {}", s(node, "name")),
                    "",
                    None,
                    n(&node["cost"]["mat"], 0.0),
                    &st,
                );
                o.data["fuelCost"] = json!(n(&node["cost"]["fuel"], 0.0));
                orders.push(o);
            }
            add(3, "operations", "Operations", "command", "command", "Task force operations", orders);
        }
        out
    }
    pub fn validate(&self, o: &Order, h: &mut dyn OperationsHost) -> String {
        let st = h.state();
        macro_rules! reject {
            ($value:expr) => {{
                let why = $value;
                if !why.is_empty() {
                    return why;
                }
            }};
        }
        match &o.action {
            Action::Cap(place) => {
                reject!(gate(h, "escort"));
                if let Some(id) = place {
                    reject!(place_check(&st, *id));
                }
                if st.carrier.is_none_or(|id| st.object(id).get("sinking").is_some()) {
                    return "Carrier flight deck unavailable.".into();
                }
                if st
                    .aircraft()
                    .iter()
                    .filter(|id| {
                        let u = st.object(**id);
                        u["type"] == "escort" && !truth(&u["dead"]) && !truth(&u["dying"])
                    })
                    .count()
                    >= 3
                {
                    return "Three Tomcats already assigned.".into();
                }
                funds(&st, st.cost("escort"))
            }
            Action::Troops(id) => {
                reject!(gate(h, "drone"));
                reject!(place_check(&st, *id));
                let island = st.object(*id);
                if truth(&island["cave"]) {
                    return "Cave objectives require a landing party on foot.".into();
                }
                if n(&island["owner"], f64::NAN) == 1.0 && !(n(&query(h, Call::Presence(*id, 2)), f64::NAN) > 0.0) {
                    return "Destination already held. No enemy landing force reported there.".into();
                }
                if st
                    .units
                    .iter()
                    .filter(|id| {
                        let u = st.object(**id);
                        u["type"] == "drone" && !truth(&u["dead"])
                    })
                    .count()
                    >= 3
                {
                    return "Three Sea Knights already assigned.".into();
                }
                let cost = st.cost("drone");
                funds(&st, cost - n(&query(h, Call::PoolCredit(cost)), 0.0))
            }
            Action::Drop(kind, id) => {
                reject!(place_check(&st, *id));
                reject!(gate(h, kind));
                reject!(gate(h, "logistics"));
                if n(&st.object(*id)["owner"], f64::NAN) != 1.0 {
                    return "Heavy drops require a friendly destination.".into();
                }
                let why = query(h, Call::RosterAirdropWhy(kind.clone()));
                if truth(&why) {
                    return js_string(&why);
                }
                let why = query(h, Call::AirdropCan(kind.clone()));
                if truth(&why) {
                    return js_string(&why);
                }
                if kind == "m113" && truth(&query(h, Call::RosterOut(kind.clone()))) {
                    return "Armored personnel carrier already in the field.".into();
                }
                if kind == "m113"
                    && st.runs.iter().any(|id| {
                        let r = st.object(*id);
                        r["type"] == *kind && r["phase"] != "gone"
                    })
                {
                    return "Armored personnel carrier already inbound.".into();
                }
                let cost = self.air_cost
                    + if truth(&query(h, Call::FleetHas(kind.clone()))) {
                        0.0
                    } else {
                        n(&query(h, Call::FleetType(kind.clone()))["cost"], f64::NAN)
                    };
                funds(&st, cost)
            }
            Action::Defense(id) => {
                reject!(gate(h, "aa"));
                reject!(place_check(&st, *id));
                if n(&st.object(*id)["owner"], f64::NAN) != 1.0 {
                    return "Air defense sites require a friendly island.".into();
                }
                funds(&st, st.cost("aa"))
            }
            Action::Replacement(kind) => {
                reject!(gate(h, kind));
                funds(&st, n(&query(h, Call::FleetType(kind.clone()))["cost"], f64::NAN))
            }
            Action::Research(id) => {
                let why = query(h, Call::CanResearch(id.clone()));
                if why == true { String::new() } else { js_string(&why) }
            }
            Action::Logistics => {
                reject!(gate(h, "logistics"));
                let why = query(h, Call::LogisticsCheck);
                if truth(&why) { js_string(&why) } else { String::new() }
            }
            Action::Base(handle) => {
                let why = query(h, Call::BaseValidate(handle.clone(), o.data.clone()));
                if truth(&why) { js_string(&why) } else { String::new() }
            }
        }
    }
    pub fn execute(&self, o: &Order, h: &mut dyn OperationsHost) -> Result<Execution, HostError> {
        if let Action::Base(handle) = &o.action {
            let mut value = h.call(Call::BaseExecute(handle.clone(), o.data.clone()))?;
            let watch = value
                .as_object_mut()
                .and_then(|v| v.remove("watch"))
                .map(|direct| json!({"kind":"base","direct":direct}));
            return Ok(Execution { value, watch });
        }
        let why = self.validate(o, h);
        if !why.is_empty() {
            return Ok(fail(why));
        }
        let st = h.state();
        match &o.action {
            Action::Cap(place) => {
                let before = st.aircraft();
                let reason = h
                    .call(Call::SendEscort(*place))
                    .unwrap_or_else(|_| json!("Controller could not finish the request."));
                let after = h.state();
                let unit = after.aircraft().into_iter().find(|id| {
                    !before.contains(id)
                        && after.object(*id)["type"] == "escort"
                        && n(&after.object(*id)["side"], f64::NAN) == 1.0
                });
                let Some(unit) = unit else {
                    return Ok(fail(if truth(&reason) { js_string(&reason) } else { "No aircraft assigned.".into() }));
                };
                let name = s(after.object(unit), "name");
                let name = if name.is_empty() { "Tomcat" } else { name };
                Ok(Execution {
                    value: json!({"ok":true,"detail":format!("{name} assigned. Launch sequence in progress.")}),
                    watch: Some(json!({"kind":"cap","unit":unit,"name":name})),
                })
            }
            Action::Troops(island) => {
                let before = st.units;
                let reason = h
                    .call(Call::SendDrone(*island))
                    .unwrap_or_else(|_| json!("Controller could not finish the request."));
                let after = h.state();
                let unit = after
                    .units
                    .iter()
                    .find(|id| {
                        !before.contains(id)
                            && after.object(**id)["type"] == "drone"
                            && n(&after.object(**id)["side"], f64::NAN) == 1.0
                    })
                    .copied();
                let Some(unit) = unit else {
                    return Ok(fail(if truth(&reason) { js_string(&reason) } else { "No transport assigned.".into() }));
                };
                Ok(Execution {
                    value: json!({"ok":true,"detail":format!("Sea Knight with Marines departing for {}.",s(after.object(*island),"name"))}),
                    watch: Some(json!({"kind":"troops","unit":unit,"island":island})),
                })
            }
            Action::Drop(kind, island) => {
                let snapshot = query(h, Call::FleetSnapshot(kind.clone()));
                let before = st.runs;
                let mut why = Value::Null;
                let outcome = (|| -> Result<(), HostError> {
                    if !truth(&query(h, Call::FleetHas(kind.clone()))) {
                        why = h.call(Call::FleetBuy(kind.clone()))?;
                        if truth(&why) {
                            return Ok(());
                        }
                    }
                    if !truth(&h.call(Call::FleetTake(kind.clone()))?) {
                        why = json!("Vehicle reserve unavailable.");
                        return Ok(());
                    }
                    why = h.call(Call::AirdropOrder(kind.clone(), *island))?;
                    Ok(())
                })();
                if outcome.is_err() {
                    why = json!("Transport could not accept the load.");
                }
                let after = h.state();
                let run = after
                    .runs
                    .iter()
                    .find(|id| {
                        !before.contains(id)
                            && after.object(**id)["type"] == *kind
                            && after.object(**id)["islandRef"] == *island
                    })
                    .copied();
                let Some(run) = run else {
                    h.call(Call::FleetRollback(kind.clone(), snapshot))?;
                    return Ok(fail(if truth(&why) {
                        js_string(&why)
                    } else {
                        "No heavy drop flight assigned.".into()
                    }));
                };
                h.call(Call::SetMat(n(&after.store["mat"], f64::NAN) - self.air_cost))?;
                let call = s(after.object(run), "call");
                let call = if call.is_empty() { "Hercules" } else { call };
                Ok(Execution {
                    value: json!({"ok":true,"detail":format!("{call} assigned {} delivery to {}.",load(kind),s(after.object(*island),"name"))}),
                    watch: Some(json!({"kind":"drop","run":run,"type":kind,"island":island})),
                })
            }
            Action::Defense(island) => {
                let before = st.structures.get(island).cloned().unwrap_or_default();
                let reason = h
                    .call(Call::OrderAa(*island))
                    .unwrap_or_else(|_| json!("Controller could not finish the request."));
                let after = h.state();
                let structure = after
                    .structures
                    .get(island)
                    .into_iter()
                    .flatten()
                    .find(|id| {
                        !before.contains(id)
                            && after.object(**id)["kind"] == "aa"
                            && n(&after.object(**id)["side"], f64::NAN) == 1.0
                    })
                    .copied();
                let Some(structure) = structure else {
                    return Ok(fail(if truth(&reason) {
                        js_string(&reason)
                    } else {
                        "Air defense construction unavailable.".into()
                    }));
                };
                Ok(Execution {
                    value: json!({"ok":true,"detail":format!("Air defense site under construction at {}.",s(after.object(*island),"name"))}),
                    watch: Some(json!({"kind":"defense","structure":structure,"island":island})),
                })
            }
            Action::Replacement(kind) => {
                let why = h.call(Call::FleetBuy(kind.clone()))?;
                if truth(&why) {
                    return Ok(fail(js_string(&why)));
                }
                let t = query(h, Call::FleetType(kind.clone()));
                let count = query(h, Call::FleetCount(kind.clone()));
                Ok(Execution::response(
                    json!({"ok":true,"detail":format!("{} added to reserve. {} available.",replacement(kind,s(&t,"short")),js_string(&count))}),
                ))
            }
            Action::Research(id) => {
                let why = h.call(Call::Research(id.clone()))?;
                if why != true {
                    return Ok(fail(if truth(&why) { js_string(&why) } else { "Research could not start.".into() }));
                }
                let st = h.state();
                let node = st.tech_nodes.iter().find(|n| n["id"] == *id).unwrap();
                Ok(Execution {
                    value: json!({"ok":true,"detail":format!("{} research started.",s(node,"name"))}),
                    watch: Some(json!({"kind":"research","id":id,"project":st.tech_current})),
                })
            }
            Action::Logistics => {
                let result = h.call(Call::LogisticsRequest)?;
                if result["ok"] == false || result.as_str().is_some_and(|s| !s.is_empty()) {
                    return Ok(fail(if truth(&result["reason"]) {
                        js_string(&result["reason"])
                    } else {
                        js_string(&result)
                    }));
                }
                let detail =
                    if truth(&result["detail"]) { result["detail"].clone() } else { query(h, Call::LogisticsStatus) };
                // Host returns a symbolic direct watcher or reports whether its fallback watch method exists.
                let watch = if truth(&result["watch"]) {
                    Some(json!({"kind":"logistics","direct":result["watch"]}))
                } else if h.state().features.logistics_watch {
                    Some(json!({"kind":"logistics"}))
                } else {
                    None
                };
                Ok(Execution { value: json!({"ok":true,"detail":detail}), watch })
            }
            Action::Base(_) => unreachable!(),
        }
    }
    pub fn watch(&self, watch: &Value, h: &mut dyn OperationsHost) -> Result<Option<Value>, HostError> {
        let st = h.state();
        let id = |k: &str| watch[k].as_u64().unwrap();
        let value = match s(watch, "kind") {
            "cap" => {
                let unit = id("unit");
                let u = st.object(unit);
                let name = s(watch, "name");
                if truth(&u["stowed"]) || truth(&u["ai"]["recovered"]) {
                    report("complete", format!("{name} recovered aboard. Patrol sortie complete."))
                } else if truth(&u["dead"])
                    || truth(&u["dying"])
                    || truth(&u["sim"]["dead"])
                    || !st.aircraft().contains(&unit)
                {
                    report("failed", format!("{name} lost before recovery."))
                } else if truth(&u["deckE"]) {
                    report(
                        "active",
                        format!(
                            "{name} waiting for launch. {}.",
                            if truth(&u["deckE"]["state"]) {
                                js_string(&u["deckE"]["state"])
                            } else {
                                "On deck".into()
                            }
                        ),
                    )
                } else {
                    let phase = s(&u["ai"], "state");
                    if ["rtb", "marshal", "approach", "groove", "bolter", "trap", "waveoff"].contains(&phase) {
                        report("active", format!("{name} returning to the carrier."))
                    } else {
                        report(
                            "active",
                            format!(
                                "{name} {} over {}.",
                                if ["cap", "patrol", "fight"].contains(&phase) { "on patrol" } else { "departing" },
                                if truth(&u["cap"]["name"]) {
                                    js_string(&u["cap"]["name"])
                                } else {
                                    "Albatross".into()
                                }
                            ),
                        )
                    }
                }
            }
            "troops" => {
                let unit = id("unit");
                let u = st.object(unit);
                let name = s(st.object(id("island")), "name");
                if truth(&u["rot"]["deployed"]) && truth(&u["squadUnit"]) {
                    report("complete", format!("Marines disembarked at {name}."))
                } else if truth(&u["stowed"]) {
                    report("failed", format!("Sea Knight returned without landing the Marines at {name}."))
                } else if truth(&u["dead"])
                    || truth(&u["dying"])
                    || truth(&u["rot"]["dead"])
                    || !st.units.contains(&unit)
                {
                    report("failed", format!("Troop lift to {name} lost before disembarkation."))
                } else if truth(&query(h, Call::Homing(unit))) {
                    report("active", "Sea Knight returning without unloading.".into())
                } else {
                    report(
                        "active",
                        if u["rot"]["AI"]["phase"] == "ground" {
                            format!("Unloading Marines at {name}.")
                        } else {
                            format!("Sea Knight en route to {name}.")
                        },
                    )
                }
            }
            "drop" => {
                let run = id("run");
                let r = st.object(run);
                let name = s(st.object(id("island")), "name");
                let kind = load(s(watch, "type"));
                if r["phase"] == "ready" {
                    if truth(&r["vehicle"]) {
                        report("complete", format!("{kind} de-rigged and ready at {name}."))
                    } else {
                        report("failed", format!("Load delivered but vehicle could not be recovered at {name}."))
                    }
                } else if r["phase"] == "lost" || truth(&r["out"]["lost"]) || !st.runs.contains(&run) {
                    report("failed", format!("{kind} air drop lost at {name}."))
                } else if r["phase"] == "down" {
                    report("active", format!("Load down at {name}. Ground crew de-rigging."))
                } else if r["phase"] == "falling" {
                    report("active", format!("Load descending over {name}."))
                } else {
                    report(
                        "active",
                        format!(
                            "{} inbound to {name}.",
                            if truth(&r["call"]) { js_string(&r["call"]) } else { "Hercules".into() }
                        ),
                    )
                }
            }
            "defense" => {
                let structure = id("structure");
                let island = id("island");
                let obj = st.object(structure);
                let name = s(st.object(island), "name");
                if truth(&obj["dead"])
                    || n(&obj["side"], f64::NAN) != 1.0
                    || n(&st.object(island)["owner"], f64::NAN) != 1.0
                    || !st.structures.get(&island).is_some_and(|ids| ids.contains(&structure))
                {
                    report("failed", format!("Air defense construction lost at {name}."))
                } else if n(&obj["building"], f64::NAN) > 0.0 {
                    report("active", format!("Air defense site under construction at {name}."))
                } else {
                    report("complete", format!("Air defense site ready at {name}."))
                }
            }
            "research" => {
                let node = st.tech_nodes.iter().find(|n| n["id"] == watch["id"]).unwrap();
                let name = s(node, "name");
                if truth(&query(h, Call::TechHas(s(watch, "id").into()))) {
                    report("complete", format!("{name} research complete."))
                } else if json!(st.tech_current) != watch["project"] {
                    report("failed", format!("{name} research discontinued."))
                } else {
                    report(
                        "active",
                        format!(
                            "{name}: {} percent. {} seconds remaining.",
                            number_text(m::round(st.tech_progress * 100.0)),
                            number_text(st.tech_remaining.ceil())
                        ),
                    )
                }
            }
            "logistics" => return h.call(Call::LogisticsWatch(watch.get("direct").cloned())).map(Some),
            "base" => return h.call(Call::BaseWatch(watch["direct"].clone())).map(Some),
            _ => panic!("unknown operation watcher"),
        };
        Ok(Some(value))
    }
}
impl Controller {
    pub fn status(&self, h: &mut dyn OperationsHost) -> String {
        let st = h.state();
        match self.kind {
            "air" => {
                let jets = st
                    .aircraft()
                    .iter()
                    .filter(|id| {
                        let u = st.object(**id);
                        u["type"] == "escort" && alive(u)
                    })
                    .copied()
                    .collect::<Vec<_>>();
                let deck = jets.iter().filter(|id| truth(&st.object(**id)["deckE"])).count();
                format!("{deck} Tomcats in the launch sequence. {} airborne.", jets.len() - deck)
            }
            "transport" => format!(
                "{} Sea Knights assigned. {} heavy drops under way.",
                st.units
                    .iter()
                    .filter(|id| {
                        let u = st.object(**id);
                        u["type"] == "drone" && alive(u)
                    })
                    .count(),
                st.runs.iter().filter(|id| !matches!(s(st.object(**id), "phase"), "ready" | "lost")).count()
            ),
            "supply" => format!(
                "{} materiel. {} fuel in stores.{}",
                number_text(n(&st.store["mat"], 0.0).floor()),
                number_text(n(&st.store["fuel"], 0.0).floor()),
                if st.features.fleet {
                    format!(" {} personnel and vehicles in reserve.", js_string(&query(h, Call::FleetTotal)))
                } else {
                    String::new()
                }
            ),
            "operations" => {
                let node = st.tech_current.and_then(|id| st.tech_nodes.iter().find(|n| n["id"] == st.object(id)["id"]));
                format!(
                    "{} friendly islands. {}",
                    st.islands.iter().filter(|id| n(&st.object(**id)["owner"], f64::NAN) == 1.0).count(),
                    node.map(|node| format!(
                        "{} research {} percent complete.",
                        s(node, "name"),
                        number_text(m::round(st.tech_progress * 100.0))
                    ))
                    .unwrap_or_else(|| "Research section standing by.".into())
                )
            }
            _ => js_string(&query(h, Call::BaseStatus(self.station.handle.clone()))),
        }
    }
}
