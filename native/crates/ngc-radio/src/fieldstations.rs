//! voice/fieldstations.js: perceived contacts and stations over live roster, flights and Marine squads.
use crate::{
    commandnet::{Execution, HostError, Identities, Station},
    commands::{js_string, number_text, radio_number},
};
use ngc_core::jsmath as m;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
pub type Ref = u64;
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn property(v: &Value, k: &str) -> String {
    v.get(k).map(js_string).unwrap_or_else(|| "undefined".into())
}
fn same_key(a: &Value, b: &Value) -> bool {
    if a.is_number() && b.is_number() { n(a) == n(b) } else { a == b }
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
fn effective(v: &Value) -> bool {
    truth(&v["alive"]) && truth(&v["able"]) && !truth(&v["evac"])
}
/// Uses only the squad's perception maps, including newer private member observations.
pub fn contact_report(squad: &Value) -> String {
    let members = squad["members"].as_array().into_iter().flatten().filter(|m| effective(m)).collect::<Vec<_>>();
    let (mut x, mut z) = (0.0, 0.0);
    for member in &members {
        x += n(&member["x"]);
        z += n(&member["z"]);
    }
    x /= members.len() as f64;
    z /= members.len() as f64;
    let mut known: Vec<(Value, Value)> = vec![];
    for pair in squad["know"].as_array().into_iter().flatten() {
        if let Some((_, old)) = known.iter_mut().find(|(id, _)| same_key(id, &pair[0])) {
            *old = pair[1].clone();
        } else {
            known.push((pair[0].clone(), pair[1].clone()));
        }
    }
    for member in members {
        for pair in member["ai"]["own"].as_array().into_iter().flatten() {
            if let Some((_, old)) = known.iter_mut().find(|(id, _)| same_key(id, &pair[0])) {
                if n(&old["t"]) < n(&pair[1]["t"]) {
                    *old = pair[1].clone();
                }
            } else {
                known.push((pair[0].clone(), pair[1].clone()));
            }
        }
    }
    let mut contacts = known.into_iter().map(|(_, v)| v).filter(|v| n(&v["conf"]) > 0.25).collect::<Vec<_>>();
    let cmp = |a: &Value, b: &Value| {
        let d = n(&b["t"]) - n(&a["t"]);
        if d.is_nan() { 0.0 } else { d }
    };
    if contacts.len() < 64 {
        ngc_core::jsutil::v8_sort(&mut contacts, cmp);
    } else {
        contacts.sort_by(|a, b| cmp(a, b).partial_cmp(&0.0).unwrap());
    }
    let Some(k) = contacts.first() else {
        return "No contacts reported.".into();
    };
    let dx = n(&k["x"]) - x;
    let dz = n(&k["z"]) - z;
    let distance = m::round(m::hypot(&[dx, dz]) / 25.0) * 25.0;
    let angle = m::round((m::atan2(dx, -dz) + std::f64::consts::PI * 2.0) / (std::f64::consts::PI / 4.0)) % 8.0;
    let direction = if angle.is_finite() {
        ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"][angle as usize]
    } else {
        "undefined"
    };
    let what = if truth(&k["heard"]) {
        "Gunfire heard"
    } else {
        match s(k, "kind") {
            "strider" => "Machine infantry",
            "hovertank" => "Armored vehicle",
            "mbt" => "Tank",
            "air" => "Aircraft",
            "inf" => "Infantry",
            _ => "Contact",
        }
    };
    format!(
        "{what}, {direction}, approximately {} meters. {}",
        number_text(distance),
        if truth(&k["seen"]) { "Visual contact." } else { "Last reported position; not in sight." }
    )
}
#[derive(Clone, Debug)]
pub struct Place {
    pub identity: Ref,
    pub island: Option<Ref>,
    /// Actual `p.pad || p` object identity, retained if a pad is later replaced.
    pub target: Ref,
    pub data: Value,
}
#[derive(Clone, Debug)]
pub struct Roster {
    pub identity: Ref,
    pub id: String,
    pub data: Value,
}
#[derive(Clone, Debug)]
pub struct Squad {
    pub identity: Ref,
    pub island: Ref,
    pub members: Vec<Ref>,
    pub data: Value,
}
#[derive(Clone, Debug, Default)]
pub struct State {
    pub roster: Vec<Roster>,
    pub retained_roster: HashMap<Ref, Roster>,
    pub units: Vec<Ref>,
    pub pending: Vec<Ref>,
    pub ground_units: Vec<Ref>,
    pub unit_squads: HashMap<Ref, Ref>,
    pub objects: HashMap<Ref, Value>,
    pub squads: HashMap<Ref, Squad>,
    pub places: Vec<Place>,
    pub retained_places: HashMap<Ref, Place>,
    pub player_position: bool,
    pub stand_down: bool,
}
impl State {
    fn obj(&self, id: Ref) -> &Value {
        self.objects.get(&id).unwrap_or(&Value::Null)
    }
    fn roster(&self, id: Ref) -> &Roster {
        self.retained_roster.get(&id).or_else(|| self.roster.iter().find(|r| r.identity == id)).unwrap()
    }
    fn live(&self, id: Ref) -> Vec<Ref> {
        self.squads[&id].members.iter().copied().filter(|id| effective(self.obj(*id))).collect()
    }
    fn squad_record(&self, id: Ref) -> Value {
        let squad = &self.squads[&id];
        let mut data = squad.data.clone();
        data["members"] = json!(squad.members.iter().map(|id| self.obj(*id).clone()).collect::<Vec<_>>());
        data
    }
    fn place(&self, id: Ref) -> Option<&Place> {
        self.retained_places.get(&id).or_else(|| self.places.iter().find(|p| p.identity == id))
    }
}
#[derive(Clone, Debug)]
pub enum Call {
    Recall(Ref),
    HeliHome,
    StandDown(Ref),
    ForwardWatch(Value),
    FlightSet(Ref, String, String),
    FlightPatrol(Ref, Ref),
    /// Installs the actual command object and returns its stable identity, not a source simulation result.
    GroundOrder(Ref, Value),
    CurrentOrder(Ref),
    SquadSet(Ref, String, Value),
    ClearMarineFire(Ref),
}
pub trait FieldHost {
    fn state(&mut self) -> State;
    fn call(&mut self, call: Call) -> Result<Value, HostError>;
    fn player_position(&mut self) -> Option<Place>;
}
#[derive(Clone, Debug)]
pub enum Action {
    Recall(Ref, bool),
    StandDown(Ref),
    FlightRecall(Ref),
    Patrol(Ref, Place),
    Movement(Ref, String, Option<Place>),
    Contacts(Ref),
    Casualties(Ref),
    Formation(Ref, String),
    Ceasefire(Ref),
    Resume(Ref),
    Rally(Ref),
}
#[derive(Clone, Debug)]
pub struct Order {
    pub data: Value,
    pub action: Action,
}
#[derive(Clone, Debug)]
enum Status {
    Roster(Ref),
    Flight(Ref),
    Squad(Ref),
}
#[derive(Clone, Debug)]
pub struct FieldStation {
    pub station: Station,
    pub orders: Vec<Order>,
    status: Status,
}
fn order(action: Action, key: &str, body: String) -> Order {
    Order { data: json!({"action":key,"body":body,"label":body,"tracksTask":false}), action }
}
fn movement(squad: Ref, action: &str, body: String, place: Option<Place>) -> Order {
    let mut o = order(Action::Movement(squad, action.into(), place.clone()), action, body);
    o.data["label"] = json!(if action == "defend" {
        "Defend"
    } else if action == "hold" {
        "Hold position"
    } else {
        "Move to"
    });
    // Undefined place is omitted by the source's plain serializer.
    if let Some(p) = place {
        o.data["destination"] = p.data["name"].clone();
        o.data["place"] = p.data;
    }
    o.data["tracksTask"] = json!(action != "hold");
    o.data["taskGroup"] = json!("movement");
    o
}
fn failure(reason: impl Into<String>) -> Execution {
    Execution::response(json!({"ok":false,"reason":reason.into()}))
}
fn result(detail: impl Into<String>) -> Execution {
    Execution::response(json!({"ok":true,"detail":detail.into()}))
}
fn report(state: &str, detail: String) -> Value {
    json!({"state":state,"detail":detail})
}
fn digit_callsign(name: &str) -> String {
    let mut out = String::new();
    let mut digits = String::new();
    for c in name.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else {
            if !digits.is_empty() {
                out.push_str(&radio_number(&digits));
                digits.clear();
            }
            out.push(c);
        }
    }
    if !digits.is_empty() {
        out.push_str(&radio_number(&digits));
    }
    out
}
pub fn targets(h: &mut dyn FieldHost, ids: &mut Identities) -> Vec<FieldStation> {
    let st = h.state();
    let mut out = vec![];
    for (id, call) in [
        ("heli", "Huey one"),
        ("jet", "Falcon one one"),
        ("tomcat", "Victory two zero one"),
        ("ch46", "Knight one"),
        ("m60", "Tango one"),
        ("m113", "Mike one"),
    ] {
        let Some(r) = st.roster.iter().find(|r| r.id == id) else {
            continue;
        };
        if !truth(&r.data["out"]) {
            continue;
        }
        let mut orders = vec![];
        if !truth(&r.data["active"]) && (truth(&r.data["hasRecall"]) || id == "heli") {
            let mut o = order(Action::Recall(r.identity, id == "heli"), "rtb", "Return to base".into());
            o.data["tracksTask"] = json!(true);
            o.data["taskGroup"] = json!("recovery");
            orders.push(o);
        }
        if st.stand_down && truth(&r.data["hasStandDown"]) && !truth(&r.data["active"]) {
            orders.push(order(Action::StandDown(r.identity), "standdown", "Stand down".into()));
        }
        let ground = matches!(id, "m60" | "m113");
        let data = json!({"id":id,"call":call,"who":if id=="heli"{"pilot".into()}else{format!("{id}-crew")},"role":if ground{"crew"}else{"jet"},"net":"uhf","channel":if ground{"ground"}else{"air"},"label":if truth(&r.data["label"]){r.data["label"].clone()}else{json!(call)},"actions":["check","status","again"],"orders":orders.iter().map(|o|o.data.clone()).collect::<Vec<_>>()});
        out.push(FieldStation {
            station: Station { data, identity: r.identity, handle: json!({"kind":"roster","id":r.identity}) },
            orders,
            status: Status::Roster(r.identity),
        });
    }
    let mut seen = HashSet::new();
    for unit in st.units.iter().chain(&st.pending).copied().filter(|id| seen.insert(*id)) {
        let u = st.obj(unit);
        if n(&u["side"]) != 1.0
            || u["type"] != "escort"
            || truth(&u["dead"])
            || truth(&u["dying"])
            || truth(&u["stowed"])
            || !truth(&u["ai"])
        {
            continue;
        }
        let number = ids.identity(unit, "unit");
        let id = format!("flight:{number}");
        let name = if truth(&u["name"]) { js_string(&u["name"]) } else { format!("Victory {number}") };
        let call = digit_callsign(&name);
        let mut recall = order(Action::FlightRecall(unit), "rtb", "Return to base".into());
        recall.data["tracksTask"] = json!(true);
        recall.data["taskGroup"] = json!("recovery");
        let mut orders = vec![recall];
        for p in &st.places {
            if !truth(&p.data["pad"]) {
                continue;
            }
            let mut o =
                order(Action::Patrol(unit, p.clone()), "patrol", format!("Patrol over {}", property(&p.data, "name")));
            o.data["label"] = json!("Patrol over");
            o.data["destination"] = p.data["name"].clone();
            o.data["place"] = p.data.clone();
            orders.push(o);
        }
        let data = json!({"id":id,"call":call,"who":if truth(&u["name"]){u["name"].clone()}else{json!(id)},"role":"wing","net":"uhf","channel":"air","label":"F-14A patrol","actions":["check","status","again"],"orders":orders.iter().map(|o|o.data.clone()).collect::<Vec<_>>()});
        out.push(FieldStation {
            station: Station { data, identity: unit, handle: json!({"kind":"flight","id":unit}) },
            orders,
            status: Status::Flight(unit),
        });
    }
    let mut seen = HashSet::new();
    for unit in &st.ground_units {
        let u = st.obj(*unit);
        let Some(squad) = st.unit_squads.get(unit).copied() else {
            continue;
        };
        if n(&u["side"]) != 1.0
            || u["kind"] != "marine"
            || !truth(&u["alive"])
            || !truth(&u["able"])
            || !truth(&st.squads[&squad].data["marines"])
            || !seen.insert(squad)
        {
            continue;
        }
        let live = st.live(squad);
        if live.is_empty() {
            continue;
        }
        let view = &st.squads[&squad];
        let number = ids.identity(squad, "squad");
        let call = format!("Hotel {}", radio_number(&number.to_string()));
        let mut orders = vec![
            movement(squad, "hold", "Hold position".into(), None),
            order(Action::Contacts(squad), "contacts", "Report contacts".into()),
            order(Action::Casualties(squad), "casualties", "Report casualties".into()),
        ];
        for f in ["wedge", "column", "line"] {
            orders.push(order(Action::Formation(squad, f.into()), &format!("formation:{f}"), format!("Formation {f}")));
        }
        orders.push(order(Action::Ceasefire(squad), "ceasefire", "Cease fire".into()));
        orders.push(order(Action::Resume(squad), "resume", "Resume fire".into()));
        for p in &st.places {
            for a in ["move", "defend"] {
                orders.push(movement(
                    squad,
                    a,
                    format!("{} {}", if a == "move" { "Move to" } else { "Defend" }, s(&p.data, "name")),
                    Some(p.clone()),
                ));
            }
        }
        if st.player_position {
            let mut o = order(Action::Rally(squad), "rally", "Rally on me".into());
            o.data["tracksTask"] = json!(true);
            o.data["taskGroup"] = json!("movement");
            orders.push(o);
        }
        let leader = live.iter().find(|id| st.obj(**id)["role"] == "sl").unwrap_or(&live[0]);
        let data = json!({"id":format!("squad:{number}"),"call":call,"who":format!("m{}",property(st.obj(*leader),"id")),"role":"sl","net":"fm","channel":"ground","label":format!("Marine squad · {}",s(st.obj(view.island),"name")),"actions":["check","status","again"],"orders":orders.iter().map(|o|o.data.clone()).collect::<Vec<_>>()});
        out.push(FieldStation {
            station: Station { data, identity: squad, handle: json!({"kind":"squad","id":squad}) },
            orders,
            status: Status::Squad(squad),
        });
    }
    out
}
pub fn validate(o: &Order, h: &mut dyn FieldHost) -> String {
    let st = h.state();
    match &o.action {
        Action::StandDown(id) => {
            if truth(&st.roster(*id).data["canStandDown"]) {
                String::new()
            } else {
                "Unit must be parked at a friendly base.".into()
            }
        }
        Action::FlightRecall(id) | Action::Patrol(id, _) => {
            if ["climb", "cap", "patrol", "fight"].contains(&s(&st.obj(*id)["ai"], "state")) {
                String::new()
            } else {
                "Aircraft is launching or recovering; unable to accept new tasking.".into()
            }
        }
        _ => String::new(),
    }
}
pub fn execute(o: &Order, h: &mut dyn FieldHost) -> Result<Execution, HostError> {
    let st = h.state();
    match &o.action {
        Action::Recall(id, heli) => {
            let mut value = h.call(if *heli { Call::HeliHome } else { Call::Recall(*id) })?;
            if value.is_array() {
                return Ok(Execution::response(value));
            }
            if value.is_object() {
                let watch = value.as_object_mut().unwrap().remove("watch").map(|w| json!({"kind":"forward","watch":w}));
                return Ok(Execution { value, watch });
            }
            if truth(&value) {
                return Ok(Execution::response(json!({"ok":false,"reason":value})));
            }
            let mut e = result("Returning to base.");
            if !heli {
                e.watch = Some(json!({"kind":"roster","id":id}));
            }
            Ok(e)
        }
        Action::StandDown(id) => {
            let why = h.call(Call::StandDown(*id))?;
            Ok(if truth(&why) {
                Execution::response(json!({"ok":false,"reason":why}))
            } else {
                result("Stood down at base. Returned to reserve.")
            })
        }
        Action::FlightRecall(id) => {
            h.call(Call::FlightSet(*id, "rtb".into(), "RECALLED".into()))?;
            let mut e = result("Returning to mother.");
            e.watch = Some(json!({"kind":"flight","id":id}));
            Ok(e)
        }
        Action::Patrol(id, p) => {
            h.call(Call::FlightPatrol(*id, p.identity))?;
            Ok(result(format!("Patrol assigned over {}.", s(&p.data, "name"))))
        }
        Action::Movement(id, action, place) => {
            let live = st.live(*id);
            if live.is_empty() {
                return Ok(failure("Squad no longer operational."));
            }
            let mut center = json!({"x":0.0,"z":0.0});
            for key in ["x", "z"] {
                let mut sum = 0.0;
                for id in &live {
                    sum += n(&st.obj(*id)[key]);
                }
                center[key] = json!(sum / live.len() as f64);
            }
            let p = place.as_ref().map(|p| st.place(p.identity).unwrap_or(p));
            let data = p.map(|p| &p.data).unwrap_or(&center);
            if p.is_some_and(|p| p.island.unwrap_or(p.identity) != st.squads[id].island) {
                return Ok(failure("Ground squad needs transport to another island."));
            }
            let target = if let Some(p) = p {
                st.objects.get(&p.target).unwrap_or_else(|| if truth(&data["pad"]) { &data["pad"] } else { data })
            } else {
                data
            };
            let x = n(&target["x"]);
            let z = n(&target["z"]);
            if !x.is_finite() || !z.is_finite() {
                return Ok(failure("No reachable destination."));
            }
            let command = json!({"type":if action=="hold"{"hold"}else if action=="defend"{"defend"}else{"take"},"x":x,"z":z,"r":if action=="hold"{8}else{20}});
            let token = h.call(Call::GroundOrder(*id, command))?;
            let name = if truth(&data["name"]) { js_string(&data["name"]) } else { "Command position".into() };
            let mut e = result(if action == "hold" {
                "Holding position.".into()
            } else {
                format!("{} {name}.", if action == "defend" { "Defending" } else { "Moving to" })
            });
            if action != "hold" {
                e.watch = Some(
                    json!({"kind":"movement","id":id,"command":token,"target":p.map(|p|p.target),"place":p.map(|p|p.identity),"x":x,"z":z,"name":name}),
                );
            }
            Ok(e)
        }
        Action::Contacts(id) => {
            let mut e = result(contact_report(&st.squad_record(*id)));
            e.value["report"] = json!(true);
            Ok(e)
        }
        Action::Casualties(id) => {
            let members = &st.squads[id].members;
            let wounded = members
                .iter()
                .filter(|id| {
                    let m = st.obj(**id);
                    truth(&m["alive"]) && !truth(&m["able"]) && !truth(&m["evac"])
                })
                .count();
            let killed = members
                .iter()
                .filter(|id| {
                    let m = st.obj(**id);
                    !truth(&m["alive"]) && !truth(&m["evac"])
                })
                .count();
            let evac = members.iter().filter(|id| truth(&st.obj(**id)["evac"])).count();
            let mut e = result(format!("{wounded} wounded unable to fight. {killed} killed. {evac} evacuated."));
            e.value["report"] = json!(true);
            Ok(e)
        }
        Action::Formation(id, f) => {
            h.call(Call::SquadSet(*id, "formation".into(), json!(f)))?;
            Ok(result(format!("{f} formation.")))
        }
        Action::Ceasefire(id) => {
            h.call(Call::SquadSet(*id, "firePolicy".into(), json!("hold")))?;
            for member in st.live(*id) {
                if truth(&st.obj(member)["ai"]) {
                    h.call(Call::ClearMarineFire(member))?;
                }
            }
            Ok(result("Holding fire."))
        }
        Action::Resume(id) => {
            h.call(Call::SquadSet(*id, "firePolicy".into(), json!("free")))?;
            Ok(result("Fire control returned to squad leader."))
        }
        Action::Rally(id) => {
            let Some(mut p) = h.player_position().filter(|p| p.island == Some(st.squads[id].island)) else {
                return Ok(failure("Command must be on the squad’s island. Transport is required across water."));
            };
            p.data["name"] = json!("Command position");
            let m = movement(*id, "move", "Rally on me".into(), Some(p));
            let mut result = execute(&m, h)?;
            if let Some(w) = &mut result.watch {
                w["place"] = Value::Null;
                if !truth(&m.data["place"]["pad"]) {
                    w["target"] = Value::Null;
                }
            }
            Ok(result)
        }
    }
}
pub fn watch(w: &Value, h: &mut dyn FieldHost) -> Result<Option<Value>, HostError> {
    if w["kind"] == "forward" {
        return h.call(Call::ForwardWatch(w["watch"].clone())).map(Some);
    }
    let st = h.state();
    let id = w["id"].as_u64().unwrap();
    let value = match s(w, "kind") {
        "roster" => {
            let r = &st.roster(id).data;
            if !truth(&r["out"]) {
                report("failed", "Aircraft lost before recovery.".into())
            } else if truth(&r["active"]) {
                report("cancelled", "Recovery order ended; Command has the aircraft.".into())
            } else if truth(&r["canStandDown"]) {
                report("complete", "Aircraft recovered and parked on deck.".into())
            } else {
                report("active", format!("Returning to base. {}", s(r, "status")))
            }
        }
        "flight" => {
            let u = st.obj(id);
            if truth(&u["stowed"]) {
                report("complete", "Aircraft recovered aboard.".into())
            } else if truth(&u["dead"]) || truth(&u["dying"]) {
                report("failed", "Aircraft lost.".into())
            } else {
                report("active", format!("Recovery: {}", property(&u["ai"], "state")))
            }
        }
        "movement" => {
            let live = st.live(id);
            if live.is_empty() {
                report("failed", "Squad no longer operational.".into())
            } else if h.call(Call::CurrentOrder(id))? != w["command"] {
                report("cancelled", "Movement superseded by another order.".into())
            } else {
                let target = w["target"].as_u64().and_then(|r| st.objects.get(&r));
                let x = target.map(|v| n(&v["x"])).unwrap_or_else(|| n(&w["x"]));
                let z = target.map(|v| n(&v["z"])).unwrap_or_else(|| n(&w["z"]));
                let arrived = live.iter().all(|id| {
                    let m = st.obj(*id);
                    m::hypot(&[n(&m["x"]) - x, n(&m["z"]) - z]) < 35.0
                });
                let name = w["place"]
                    .as_u64()
                    .and_then(|id| st.place(id))
                    .map(|p| if truth(&p.data["name"]) { p.data["name"].clone() } else { json!("Command position") })
                    .unwrap_or_else(|| w["name"].clone());
                if arrived {
                    report("complete", format!("Squad on station at {}.", js_string(&name)))
                } else {
                    report(
                        "active",
                        format!("Moving; {} effective. {}", live.len(), contact_report(&st.squad_record(id))),
                    )
                }
            }
        }
        _ => panic!("unknown field watcher"),
    };
    Ok(Some(value))
}
impl FieldStation {
    pub fn status(&self, h: &mut dyn FieldHost) -> String {
        let st = h.state();
        match self.status {
            Status::Roster(id) => s(&st.roster(id).data, "status").into(),
            Status::Flight(id) => {
                let u = st.obj(id);
                let fuel = if truth(&u["sim"]["fuel"]) { n(&u["sim"]["fuel"]) } else { 0.0 };
                format!(
                    "{}. Fuel {} pounds. {}",
                    if u["ai"]["state"] == "cap" { "On patrol".into() } else { property(&u["ai"], "state") },
                    number_text(m::round(fuel * 2.205 / 100.0) * 100.0),
                    if truth(&u["cap"]) {
                        format!("Assigned {}.", property(&u["cap"], "name"))
                    } else {
                        "Assigned carrier patrol.".into()
                    }
                )
            }
            Status::Squad(id) => {
                let squad = &st.squads[&id];
                format!(
                    "{} Marines effective at {}. {} {}",
                    st.live(id).len(),
                    property(st.obj(squad.island), "name"),
                    if squad.data["state"] == "defend" { "Holding position." } else { "In the field." },
                    if squad.data["firePolicy"] == "hold" { "Holding fire." } else { "" }
                )
            }
        }
    }
}
