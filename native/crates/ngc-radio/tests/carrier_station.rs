use ngc_golden::{Acc, Golden, Tol};
use ngc_radio::{
    carrier_station::{self as c, Carrier, CarrierHost},
    commandnet::HostError,
    fieldstations::Place,
};
use serde_json::{Value, json};
struct Host {
    raw: Value,
}
impl Host {
    fn place_value(&self, p: &Place) -> Value {
        self.raw["places"][p.identity as usize].clone()
    }
    fn places(&self) -> Vec<Place> {
        self.raw["places"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, v)| Place { identity: i as u64, island: None, target: i as u64, data: v.clone() })
            .collect()
    }
    fn patch(&mut self, p: &Value) {
        for (k, v) in p["carriers"].as_object().into_iter().flatten() {
            if self.raw["carriers"].get(k).is_none() {
                self.raw["carriers"][k] = json!({"p":{"x":0,"z":0},"speed":0,"path":[],"goal":null});
                self.raw["goalTokens"][k] = json!(0);
            }
            for (name, value) in v.as_object().unwrap() {
                self.raw["carriers"][k][name] = value.clone();
            }
        }
        for k in ["current", "refuse"] {
            if let Some(v) = p.get(k) {
                self.raw[k] = v.clone();
            }
        }
        if let Some(v) = p.get("newGoal") {
            let token = self.raw["nextGoal"].as_u64().unwrap() + 1;
            self.raw["nextGoal"] = json!(token);
            self.raw["goalTokens"][v[0].as_u64().unwrap().to_string()] = json!(token);
            self.raw["carriers"][v[0].as_u64().unwrap().to_string()]["goal"] = v[1].clone();
        }
        if let Some(v) = p.get("place") {
            let row = &mut self.raw["places"][v[0].as_u64().unwrap() as usize];
            for (k, v) in v[1].as_object().unwrap() {
                row[k] = v.clone();
            }
        }
    }
}
impl CarrierHost for Host {
    fn current_carrier(&mut self) -> Option<u64> {
        self.raw["current"].as_u64().filter(|id| self.raw["carriers"].get(id.to_string()).is_some())
    }
    fn carrier(&mut self, id: u64) -> Option<Carrier> {
        self.raw["carriers"].get(id.to_string()).map(|v| Carrier {
            identity: id,
            data: v.clone(),
            goal_identity: self.raw["goalTokens"][id.to_string()].clone(),
        })
    }
    fn place(&mut self, p: &Place) -> Value {
        self.place_value(p)
    }
    fn order_carrier(&mut self, x: f64, z: f64) -> Result<bool, HostError> {
        if self.raw["refuse"] == true {
            return Ok(false);
        }
        let id = self.current_carrier().unwrap().to_string();
        let token = self.raw["nextGoal"].as_u64().unwrap() + 1;
        self.raw["nextGoal"] = json!(token);
        self.raw["goalTokens"][&id] = json!(token);
        let c = &mut self.raw["carriers"][id];
        c["goal"] = json!([x, z]);
        c["path"] = json!([[x, z]]);
        Ok(true)
    }
}
struct Model {
    host: Host,
    receipt: Value,
    result: Value,
    watch: Option<Value>,
    place: Option<Place>,
}
impl Model {
    fn new(raw: &Value) -> Self {
        Self { host: Host { raw: raw.clone() }, receipt: Value::Null, result: Value::Null, watch: None, place: None }
    }
    fn dispatch(&mut self, body: &str) {
        let before = self.host.raw.clone();
        let places = self.host.places();
        let t = c::target(&mut self.host, &places).unwrap();
        let o = t.orders.into_iter().find(|o| o.data["body"] == body).unwrap();
        self.receipt = json!({"before":before,"body":body});
        self.place = Some(o.place.clone());
        let e = c::execute(&o, &mut self.host).unwrap();
        self.result = e.value;
        self.watch = e.watch;
    }
    fn read(&mut self) -> Value {
        let watch = self.watch.as_ref().map(|w| c::watch(w, &mut self.host, self.place.as_ref().unwrap()));
        json!({"host":self.host.raw,"receipt":self.receipt,"result":self.result,"watch":watch})
    }
    fn restore(s: &Value) -> Self {
        let mut m = Self::new(if s["receipt"].is_null() { &s["host"] } else { &s["receipt"]["before"] });
        if !s["receipt"].is_null() {
            m.dispatch(s["receipt"]["body"].as_str().unwrap());
        }
        m.host.raw = s["host"].clone();
        m.result = s["result"].clone();
        m
    }
    fn step(&mut self, command: &Value) {
        if let Some(p) = command.get("patch") {
            self.host.patch(p);
        }
        if command["op"] == "dispatch" {
            self.dispatch(command["body"].as_str().unwrap());
        }
    }
    fn targets(&mut self) -> Value {
        let places = self.host.places();
        if let Some(t) = c::target(&mut self.host, &places) {
            let mut v = t.station.data.clone();
            v["status"] = json!(t.status(&mut self.host));
            json!([v])
        } else {
            json!([])
        }
    }
}
#[test]
fn source_carrier_factory_goal_identity_and_independent_watch_steps() {
    let mut restore = Acc::new("carrier exact recorded restores", Tol::EXACT);
    let mut next = Acc::new("carrier source orders and independent live watchers", Tol::DEFAULT);
    let mut count = 0;
    for case in Golden::load("radio/carrier-station.reference.json").cases() {
        let name = case["name"].as_str().unwrap();
        if let Some(steps) = case["steps"].as_array() {
            for (i, step) in steps.iter().enumerate() {
                let mut m = Model::restore(&step["state"]);
                let at = format!("{name}/{i}");
                restore.json(&m.read(), &step["state"], &at);
                m.step(&step["input"]);
                next.json(&m.read(), &step["next"], &at);
                count += 1;
            }
        } else {
            next.json(&Model::new(&case["input"]["args"][0]).targets(), &case["output"], name);
        }
    }
    println!("{count} independent carrier station steps");
    let a = restore.report();
    let b = next.report();
    assert!(a && b);
}
use ngc_radio::commandnet::{CommandHost, CommandNet, Execution, Identities, Station};
struct NetHost {
    h: Host,
}
impl CommandHost for NetHost {
    fn now(&mut self) -> f64 {
        0.0
    }
    fn allowed(&mut self) -> bool {
        true
    }
    fn islands(&mut self) -> Vec<Value> {
        self.h.raw["places"].as_array().unwrap().clone()
    }
    fn stations(&mut self, _: &[Value], _: &mut Identities) -> Vec<Station> {
        let places = self.h.places();
        c::target(&mut self.h, &places).map(|t| vec![t.station]).unwrap_or_default()
    }
    fn status(&mut self, _: &Station) -> Option<String> {
        let places = self.h.places();
        c::target(&mut self.h, &places).map(|t| t.status(&mut self.h))
    }
    fn validate(&mut self, _: &Station, _: &Value) -> Result<Option<Value>, HostError> {
        Ok(None)
    }
    fn execute(&mut self, _: &Station, o: &Value, _: &str, _: &Value) -> Result<Execution, HostError> {
        let places = self.h.places();
        let order =
            c::target(&mut self.h, &places).unwrap().orders.into_iter().find(|r| r.data["body"] == o["body"]).unwrap();
        c::execute(&order, &mut self.h)
    }
    fn watch(&mut self, w: &Value) -> Result<Option<Value>, HostError> {
        let place = self.h.places()[w["place"].as_u64().unwrap() as usize].clone();
        Ok(Some(c::watch(w, &mut self.h, &place)))
    }
    fn feed(&mut self, _: &str, _: &str) {}
    fn speak(&mut self, _: Value) {}
}
#[test]
fn original_carrier_readback_slowing_arrival_and_superseded_goal() {
    let raw = Golden::load("radio/carrier-station.reference.json").cases().next().unwrap()["input"]["args"][0].clone();
    let mut h = NetHost { h: Host { raw } };
    let mut n = CommandNet::new();
    let send = |n: &mut CommandNet, h: &mut NetHost, body: &str| {
        n.receive(&[json!({"transcript":format!("Albatross, this is Command. {body}. Over."),"confidence":1})], h)
    };
    send(&mut n, &mut h, "Proceed to Sandbar");
    send(&mut n, &mut h, "Correct");
    let goal = h.h.raw["carriers"]["1"]["goal"].clone();
    let token = h.h.raw["goalTokens"]["1"].clone();
    h.h.patch(&json!({"carriers":{"1":{"p":{"x":goal[0],"z":goal[1]},"path":[],"speed":3}}}));
    n.update(1.0, &mut h);
    assert_eq!(n.tasks.last().unwrap().data["state"], "active", "carrier must finish slowing before reporting arrival");
    h.h.patch(&json!({"carriers":{"1":{"speed":0}}}));
    n.update(1.0, &mut h);
    assert!(
        n.tasks.last().unwrap().data["state"] == "complete" && h.h.raw["goalTokens"]["1"] == token,
        "carrier arrival recognizes empty path while actual controller retains its goal"
    );
    let target = n.targets(&mut h).remove(0);
    assert_eq!(h.status(&target).unwrap(), "Standing by.", "carrier status reports stopped after route is consumed");
    send(&mut n, &mut h, "Proceed to Cinder");
    send(&mut n, &mut h, "Correct");
    let goal = h.h.raw["carriers"]["1"]["goal"].clone();
    h.h.patch(&json!({"carriers":{"1":{"p":{"x":goal[0],"z":goal[1]},"path":[]}},"newGoal":[1,[goal[0].as_f64().unwrap()+500.0,goal[1]]]}));
    n.update(1.0, &mut h);
    assert_eq!(
        n.tasks.last().unwrap().data["state"],
        "cancelled",
        "changed carrier goal cancels old task even when near its old destination"
    );
}
