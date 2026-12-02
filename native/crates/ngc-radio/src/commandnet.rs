//! voice/commandnet.js transactions, stable host identities and live task watchers.
use crate::commands::{js_string, number_text, orders_for, radio_words, select_command};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Station {
    pub data: Value,
    /// Stable object identity; refreshed station descriptors retain this identity.
    pub identity: u64,
    /// Host reference retained with a task even when the current roster changes.
    pub handle: Value,
}
#[derive(Clone, Debug)]
pub struct Execution {
    pub value: Value,
    pub watch: Option<Value>,
}
impl Execution {
    pub fn response(value: Value) -> Self {
        Self { value, watch: None }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct HostError;
#[derive(Clone, Debug)]
pub struct Identities {
    pub counts: Value,
    ids: HashMap<u64, u64>,
}
impl Default for Identities {
    fn default() -> Self {
        Self { counts: json!({}), ids: HashMap::new() }
    }
}
impl Identities {
    /// Host-reference replay metadata. References are opaque identities, never unit/controller answers.
    pub fn snapshot(&self) -> Value {
        let mut ids = self.ids.iter().map(|(a, b)| (*a, *b)).collect::<Vec<_>>();
        ids.sort_by_key(|(a, _)| *a);
        json!({"counts":self.counts,"ids":ids})
    }
    pub fn restore(state: &Value) -> Self {
        Self {
            counts: state["counts"].clone(),
            ids: state["ids"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| (v[0].as_u64().unwrap(), v[1].as_u64().unwrap()))
                .collect(),
        }
    }
    pub fn identity(&mut self, object: u64, kind: &str) -> u64 {
        if let Some(id) = self.ids.get(&object) {
            return *id;
        }
        let id = self.next(kind);
        self.ids.insert(object, id);
        id
    }
    fn next(&mut self, kind: &str) -> u64 {
        let id = self.counts[kind].as_u64().unwrap_or(0) + 1;
        self.counts[kind] = json!(id);
        id
    }
}
/// The real host composes its carrier, operation and field stations. Callback references must remain live.
/// Places include this net's marks. None of these methods consumes a recorded answer.
pub trait CommandHost {
    fn now(&mut self) -> f64;
    fn allowed(&mut self) -> bool;
    fn islands(&mut self) -> Vec<Value>;
    fn stations(&mut self, places: &[Value], ids: &mut Identities) -> Vec<Station>;
    fn status(&mut self, station: &Station) -> Option<String>;
    fn validate(&mut self, station: &Station, order: &Value) -> Result<Option<Value>, HostError>;
    fn execute(
        &mut self,
        station: &Station,
        order: &Value,
        action: &str,
        place: &Value,
    ) -> Result<Execution, HostError>;
    fn watch(&mut self, watch: &Value) -> Result<Option<Value>, HostError>;
    fn feed(&mut self, text: &str, kind: &str);
    fn speak(&mut self, request: Value);
}
#[derive(Clone, Debug)]
pub struct Task {
    pub data: Value,
    pub watch: Option<Value>,
    pub target: Option<Station>,
}
#[derive(Clone, Debug)]
struct Waiting {
    target: Station,
    order: Value,
    key: String,
    signature: String,
    task: u64,
    expires: f64,
}
#[derive(Clone, Debug)]
pub struct CommandNet {
    pub last: Value,
    pub traffic: Vec<Value>,
    pub tasks: Vec<Task>,
    pub marks: Vec<Value>,
    pub identities: Identities,
    serial: u64,
    tick: f64,
    replies: Vec<(String, String)>,
    waiting: Vec<(String, Waiting)>,
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn js_json(v: &Value) -> String {
    match v {
        Value::Number(n) => number_text(n.as_f64().unwrap()),
        Value::Array(a) => format!("[{}]", a.iter().map(js_json).collect::<Vec<_>>().join(",")),
        _ => serde_json::to_string(v).unwrap(),
    }
}
fn signature(o: &Value) -> String {
    js_json(&json!([
        o["body"],
        o["cost"],
        o["fuelCost"],
        o["place"]["name"],
        o["place"]["x"],
        o["place"]["z"],
        o["place"]["pad"]["x"],
        o["place"]["pad"]["z"]
    ]))
}
fn open(t: &Task) -> bool {
    matches!(s(&t.data, "state"), "active" | "awaiting")
}
impl Default for CommandNet {
    fn default() -> Self {
        Self::new()
    }
}
impl CommandNet {
    pub fn new() -> Self {
        Self {
            last: Value::Null,
            traffic: vec![],
            tasks: vec![],
            marks: vec![],
            identities: Identities::default(),
            serial: 0,
            tick: 0.0,
            replies: vec![],
            waiting: vec![],
        }
    }
    fn places(&self, h: &mut dyn CommandHost) -> Vec<Value> {
        let mut p = h.islands();
        p.extend(self.marks.clone());
        p
    }
    pub fn targets(&mut self, h: &mut dyn CommandHost) -> Vec<Station> {
        let places = self.places(h);
        let mut targets = h.stations(&places, &mut self.identities);
        for t in &mut targets {
            let original = t.data["actions"].as_array().cloned().unwrap_or_default();
            let mut actions = vec![];
            for action in original {
                if !actions.contains(&action) {
                    actions.push(action);
                }
            }
            let mut extra = vec!["check", "status", "again"];
            if self.waiting.iter().any(|(id, _)| id == s(&t.data, "id")) {
                extra.extend(["correct", "disregard"]);
            }
            for a in extra {
                if !actions.iter().any(|v| v == a) {
                    actions.push(json!(a));
                }
            }
            t.data["actions"] = json!(actions);
        }
        targets
    }
    pub fn options(&mut self, id: &str, h: &mut dyn CommandHost) -> Vec<Value> {
        let targets = self.targets(h);
        let places = self.places(h);
        targets.iter().find(|t| s(&t.data, "id") == id).map(|t| orders_for(&t.data, &places)).unwrap_or_default()
    }
    pub fn pending(&self) -> Vec<Value> {
        self.waiting.iter().map(|(_,w)|json!({"station":w.target.data["id"],"call":w.target.data["call"],"body":w.order["body"],"expires":w.expires})).collect()
    }
    pub fn mark(&mut self, x: f64, z: f64, island: Value) -> Option<Value> {
        if !x.is_finite() || !z.is_finite() || x.abs() > 1400.0 || z.abs() > 1400.0 {
            return None;
        }
        let number = self.identities.next("mark");
        let names = ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel"];
        let suffix = if number > 8 { format!(" {}", number.div_ceil(8)) } else { String::new() };
        let p = json!({"name":format!("Point {}{suffix}",names[(number-1)as usize%8]),"x":x,"z":z,"island":island});
        self.marks.push(p.clone());
        if self.marks.len() > 8 {
            self.marks.remove(0);
        }
        Some(p)
    }
    fn log(&mut self, t: Option<&Station>, direction: &str, text: &str, ok: bool, kind: &str, h: &mut dyn CommandHost) {
        self.serial += 1;
        self.traffic.push(json!({"id":self.serial,"time":h.now(),"station":t.map(|t|s(&t.data,"id")).unwrap_or(""),"call":t.map(|t|s(&t.data,"call")).filter(|s|!s.is_empty()).unwrap_or("Command"),"direction":direction,"text":text,"ok":ok,"kind":kind}));
        if self.traffic.len() > 100 {
            self.traffic.remove(0);
        }
    }
    fn reply(&mut self, t: &Station, body: &str, ok: bool, kind: &str, h: &mut dyn CommandHost) -> String {
        let text = format!("Command, this is {}. {body}", s(&t.data, "call"));
        let id = s(&t.data, "id");
        if let Some((_, old)) = self.replies.iter_mut().find(|(i, _)| i == id) {
            *old = body.into();
        } else {
            self.replies.push((id.into(), body.into()));
        }
        self.log(Some(t), "rx", &text, ok, kind, h);
        h.feed(&text, "voice");
        let mut speech = json!({"text":text,"pri":2,"cd":0,"key":format!("reply:{id}"),"sub":false,"src":"radio-command","maxAge":20});
        for k in ["who", "role", "net"] {
            if let Some(v) = t.data.get(k) {
                speech[k] = v.clone();
            }
        }
        h.speak(speech);
        text
    }
    fn new_task(&mut self, t: &Station, o: &Value, key: &str, h: &mut dyn CommandHost) -> u64 {
        while self.tasks.len() >= 40 {
            if let Some(i) = self.tasks.iter().position(|t| !open(t)) {
                self.tasks.remove(i);
            } else {
                break;
            }
        }
        self.serial += 1;
        let created = h.now();
        let updated = h.now();
        self.tasks.push(Task {data:json!({"id":self.serial,"station":t.data["id"],"call":t.data["call"],"label":o["body"],"state":"awaiting","detail":"Awaiting readback confirmation.","created":created,"updated":updated,"key":key}),watch:None,target:None});
        self.serial
    }
    fn close(&mut self, id: u64, state: &str, detail: Value, h: &mut dyn CommandHost) {
        if let Some(t) = self.tasks.iter_mut().find(|t| t.data["id"] == id) {
            t.data["state"] = json!(state);
            if detail.is_null() {
                t.data.as_object_mut().unwrap().remove("detail");
            } else {
                t.data["detail"] = detail;
            }
            t.data["updated"] = json!(h.now());
            t.watch = None;
        }
    }
    fn superseded(&self, t: &Station, o: &Value) -> Vec<u64> {
        if !truth(&o["taskGroup"]) {
            return vec![];
        }
        self.tasks
            .iter()
            .filter(|x| {
                x.data["station"] == t.data["id"] && x.data["state"] == "active" && x.data["_group"] == o["taskGroup"]
            })
            .map(|x| x.data["id"].as_u64().unwrap())
            .collect()
    }
    fn expire(&mut self, h: &mut dyn CommandHost) {
        let mut i = 0;
        while i < self.waiting.len() {
            if h.now() >= self.waiting[i].1.expires {
                let (_, w) = self.waiting.remove(i);
                self.close(w.task, "cancelled", json!("Readback expired. Send the request again."), h);
                self.log(Some(&w.target), "rx", "Readback expired; no order sent.", false, "expired", h);
            } else {
                i += 1;
            }
        }
    }
    fn execute(
        &mut self,
        t: &Station,
        o: &Value,
        action: &str,
        place: &Value,
        key: &str,
        mut item: Option<u64>,
        h: &mut dyn CommandHost,
    ) -> Value {
        let result = match h.validate(t, o) {
            Ok(Some(why)) if truth(&why) => Ok(Execution::response(json!({"ok":false,"reason":why}))),
            Ok(_) => h.execute(t, o, action, place),
            Err(e) => Err(e),
        };
        let mut result = result
            .unwrap_or_else(|_| Execution::response(json!({"ok":false,"reason":"Unit cannot carry out that order."})));
        if let Some(reason) = result.value.as_str() {
            result.value = json!({"ok":reason.is_empty(),"reason":reason});
        }
        if !truth(&result.value) {
            result.value = json!({"ok":false,"reason":"No order response from station."});
        }
        let r = &result.value;
        if r["ok"] == false {
            if let Some(id) = item {
                self.close(id, "failed", r["reason"].clone(), h);
            }
            let why = if truth(&r["reason"]) { js_string(&r["reason"]) } else { "Order unavailable.".into() };
            return json!({"ok":false,"reason":self.reply(t,&format!("Unable. {why} Out."),false,"reply",h)});
        }
        for id in self.superseded(t, o) {
            if Some(id) != item {
                self.close(id, "cancelled", json!(format!("Superseded by {}.", s(o, "body"))), h);
            }
        }
        if item.is_none() && !truth(&r["report"]) {
            item = Some(self.new_task(t, o, key, h));
        }
        if let Some(id) = item {
            let task = self.tasks.iter_mut().find(|x| x.data["id"] == id).unwrap();
            task.data["state"] = json!(if result.watch.is_some() { "active" } else { "complete" });
            task.data["detail"] = if truth(&r["detail"]) { r["detail"].clone() } else { json!("Order acknowledged.") };
            task.data["updated"] = json!(h.now());
            task.watch = result.watch;
            task.target = Some(t.clone());
            if let Some(group) = o.get("taskGroup") {
                task.data["_group"] = group.clone();
            } else {
                task.data.as_object_mut().unwrap().remove("_group");
            }
        }
        let body = format!(
            "{}{}",
            if truth(&r["detail"]) { format!("{} ", js_string(&r["detail"])) } else { String::new() },
            if truth(&r["report"]) { "Out." } else { "Wilco. Out." }
        );
        let mut value = json!({"ok":true,"reason":self.reply(t,&body,true,"reply",h)});
        if let Some(id) = item {
            value["task"] = json!(id);
        }
        value
    }
    pub fn receive(&mut self, alternatives: &[Value], h: &mut dyn CommandHost) -> Value {
        if !h.allowed() {
            self.last = json!({"ok":false,"reason":"Command net is available during surface play."});
            return self.last.clone();
        }
        self.expire(h);
        let targets = self.targets(h);
        let places = self.places(h);
        let data = targets.iter().map(|t| t.data.clone()).collect::<Vec<_>>();
        let p = select_command(alternatives, &data, &places);
        let t = targets.iter().find(|t| t.data["id"] == p["target"]["id"]);
        let transcript =
            alternatives.first().map(|a| &a["transcript"]).filter(|v| truth(v)).map(js_string).unwrap_or_default();
        let logged = String::from_utf16_lossy(&transcript.encode_utf16().take(300).collect::<Vec<_>>());
        self.log(t, "tx", &logged, p["ok"] == true, if p["ok"] == true { "call" } else { "rejected" }, h);
        if p["ok"] != true {
            self.last = p;
            return self.last.clone();
        }
        let t = t.unwrap();
        let o = &p["order"];
        let action = s(&p, "action");
        let key = s(&p, "key");
        let id = s(&t.data, "id");
        let result = match action {
            "again" => {
                let body = self
                    .replies
                    .iter()
                    .find(|(i, _)| i == id)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(|| "Nothing to repeat. Out.".into());
                json!({"ok":true,"reason":self.reply(t,&body,true,"reply",h)})
            }
            "check" => json!({"ok":true,"reason":self.reply(t,"Roger. Out.",true,"reply",h)}),
            "status" => {
                let status = h.status(t).filter(|s| !s.is_empty()).unwrap_or_else(|| "Standing by.".into());
                json!({"ok":true,"reason":self.reply(t,&format!("{status} Out."),true,"reply",h)})
            }
            "correct" | "disregard" => {
                if let Some(i) = self.waiting.iter().position(|(i, _)| i == id) {
                    let (_, w) = self.waiting.remove(i);
                    if action == "disregard" {
                        self.close(w.task, "cancelled", json!("Request disregarded before execution."), h);
                        json!({"ok":true,"reason":self.reply(t,"Roger. Request disregarded. Out.",true,"reply",h)})
                    } else {
                        let current = orders_for(&t.data, &self.places(h))
                            .into_iter()
                            .find(|o| radio_words(s(o, "body")) == radio_words(s(&w.order, "body")));
                        if current
                            .as_ref()
                            .is_none_or(|o| w.target.identity != t.identity || signature(o) != w.signature)
                        {
                            self.close(
                                w.task,
                                "cancelled",
                                json!("Unit, destination or cost changed. Send the request again."),
                                h,
                            );
                            json!({"ok":false,"reason":self.reply(t,"Unable. Situation changed. Send the request again. Out.",false,"reply",h)})
                        } else {
                            let o = current.unwrap();
                            self.execute(t, &o, s(&o, "action"), &o["place"], &w.key, Some(w.task), h)
                        }
                    }
                } else {
                    json!({"ok":false,"reason":"No request awaiting readback."})
                }
            }
            _ => {
                if self.tasks.iter().any(|t| t.data["key"] == key && t.data["state"] == "active") {
                    json!({"ok":false,"reason":self.reply(t,"Request already in progress. Report status for an update. Out.",false,"reply",h)})
                } else if truth(&o["requiresReadback"]) {
                    let existing = self.waiting.iter().find(|(i, _)| i == id).map(|(_, w)| w.clone());
                    if existing.as_ref().is_some_and(|w| w.key != key) {
                        json!({"ok":false,"reason":"This station has a readback pending. Send CORRECT or DISREGARD first."})
                    } else {
                        let why =
                            h.validate(t, o).expect("source receive validation throws outside execute").filter(truth);
                        if let Some(why) = why {
                            json!({"ok":false,"reason":self.reply(t,&format!("Unable. {} Out.",js_string(&why)),false,"reply",h)})
                        } else if existing.is_none() && self.tasks.iter().filter(|t| open(t)).count() >= 12 {
                            json!({"ok":false,"reason":"Command desk has twelve open tasks. Wait for a task to finish."})
                        } else {
                            let item = existing.as_ref().map(|w| w.task).unwrap_or_else(|| self.new_task(t, o, key, h));
                            let w = Waiting {
                                target: t.clone(),
                                order: o.clone(),
                                key: key.into(),
                                signature: signature(o),
                                task: item,
                                expires: h.now() + 45.0,
                            };
                            if let Some((_, old)) = self.waiting.iter_mut().find(|(i, _)| i == id) {
                                *old = w;
                            } else {
                                self.waiting.push((id.into(), w));
                            }
                            let cost = if let Some(cost) = o.get("cost") {
                                let n = ngc_core::jsmath::round(cost.as_f64().unwrap() * 10.0) / 10.0;
                                format!(
                                    " {} materiel{}.",
                                    number_text(n),
                                    if truth(&o["fuelCost"]) {
                                        format!(", {} fuel", js_string(&o["fuelCost"]))
                                    } else {
                                        String::new()
                                    }
                                )
                            } else {
                                String::new()
                            };
                            json!({"ok":true,"pending":true,"reason":self.reply(t,&format!("I read back. {}.{cost} Confirm. Over.",s(o,"body")),true,"reply",h),"task":item})
                        }
                    }
                } else if o["tracksTask"] != false
                    && !matches!(action, "hold" | "ceasefire")
                    && (self.tasks.iter().filter(|t| open(t)).count() as isize - self.superseded(t, o).len() as isize)
                        >= 12
                {
                    json!({"ok":false,"reason":"Command desk has twelve open tasks. Wait for a task to finish."})
                } else {
                    self.execute(t, o, action, &p["place"], key, None, h)
                }
            }
        };
        self.last = result;
        self.last["action"] = json!(action);
        self.last["target"] = t.data["id"].clone();
        if let Some(v) = alternatives[0].get("transcript") {
            self.last["transcript"] = v.clone();
        }
        self.last.clone()
    }
    pub fn update(&mut self, dt: f64, h: &mut dyn CommandHost) {
        if !h.allowed() {
            let waits = std::mem::take(&mut self.waiting);
            for (_, w) in waits {
                self.close(w.task, "cancelled", json!("Unconfirmed request cancelled when command net closed."), h);
            }
            return;
        }
        self.expire(h);
        self.tick -= dt;
        if self.tick > 0.0 {
            return;
        }
        self.tick = 1.0;
        for i in 0..self.tasks.len() {
            if self.tasks[i].data["state"] != "active" {
                continue;
            }
            let Some(w) = self.tasks[i].watch.clone() else {
                continue;
            };
            let status = h
                .watch(&w)
                .unwrap_or_else(|_| Some(json!({"state":"failed","detail":"Station unable to report task progress."})));
            let Some(status) = status.filter(truth) else {
                continue;
            };
            if truth(&status["detail"]) {
                self.tasks[i].data["detail"] = status["detail"].clone();
            }
            self.tasks[i].data["updated"] = json!(h.now());
            if truth(&status["state"]) && status["state"] != "active" {
                let target = self.tasks[i].target.clone();
                let detail = self.tasks[i].data["detail"].clone();
                self.close(self.tasks[i].data["id"].as_u64().unwrap(), s(&status, "state"), detail.clone(), h);
                if let Some(t) = target {
                    self.reply(&t, &format!("{} Out.", js_string(&detail)), status["state"] == "complete", "task", h);
                }
            }
        }
    }
    /// Source reset retains serial, so task/traffic ids keep advancing.
    pub fn reset(&mut self) {
        self.waiting.clear();
        self.replies.clear();
        self.identities = Identities::default();
        self.traffic.clear();
        self.tasks.clear();
        self.marks.clear();
        self.last = Value::Null;
        self.tick = 0.0;
    }
    /// Function-free state inspection, matching the source replay hook.
    pub fn snapshot(&mut self, h: &mut dyn CommandHost) -> Value {
        let mut waiting = vec![];
        for (id, w) in self.waiting.clone() {
            let current = self.targets(h).into_iter().find(|t| s(&t.data, "id") == id);
            waiting.push(json!({"id":id,"target":w.target.data["id"],"identityCurrent":current.is_some_and(|t|t.identity==w.target.identity),"body":w.order["body"],"key":w.key,"signature":w.signature,"task":w.task,"expires":w.expires}));
        }
        let tasks = self
            .tasks
            .iter()
            .map(|t| {
                let mut d = t.data.clone();
                if t.watch.is_some() {
                    d["_hasWatch"] = json!(true);
                }
                if let Some(t) = &t.target {
                    d["_targetId"] = t.data["id"].clone();
                }
                d
            })
            .collect::<Vec<_>>();
        json!({"public":{"last":self.last,"traffic":self.traffic,"marks":self.marks,"tasks":tasks},"private":{"serial":self.serial,"tick":self.tick,"counts":self.identities.counts,"replies":self.replies,"waiting":waiting},"pending":self.pending()})
    }
    pub fn restore(state: &Value, h: &mut dyn CommandHost, mut watch_for: impl FnMut(&Value) -> Value) -> Self {
        let mut n = Self::new();
        let public = &state["public"];
        n.last = public["last"].clone();
        n.traffic = public["traffic"].as_array().unwrap().clone();
        n.marks = public["marks"].as_array().unwrap().clone();
        for data in public["tasks"].as_array().unwrap() {
            let mut data = data.clone();
            let target = data.get("_targetId").and_then(|id| n.targets(h).into_iter().find(|t| t.data["id"] == *id));
            let watch = truth(&data["_hasWatch"]).then(|| watch_for(&data));
            data.as_object_mut().unwrap().remove("_hasWatch");
            data.as_object_mut().unwrap().remove("_targetId");
            n.tasks.push(Task { data, watch, target });
        }
        let p = &state["private"];
        n.replies = p["replies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| (a[0].as_str().unwrap().into(), a[1].as_str().unwrap().into()))
            .collect();
        for w in p["waiting"].as_array().unwrap() {
            let mut target = n.targets(h).into_iter().find(|t| t.data["id"] == w["target"]).unwrap();
            if w["identityCurrent"] == false {
                target.identity = u64::MAX;
            }
            let order = orders_for(&target.data, &n.places(h)).into_iter().find(|o| o["body"] == w["body"]).unwrap();
            n.waiting.push((
                s(w, "id").into(),
                Waiting {
                    target,
                    order,
                    key: s(w, "key").into(),
                    signature: s(w, "signature").into(),
                    task: w["task"].as_u64().unwrap(),
                    expires: w["expires"].as_f64().unwrap(),
                },
            ));
        }
        n.serial = p["serial"].as_u64().unwrap();
        n.tick = p["tick"].as_f64().unwrap();
        n.identities.counts = p["counts"].clone();
        n
    }
}
