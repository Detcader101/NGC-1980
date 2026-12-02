use ngc_golden::{Acc, Golden, Tol};
use ngc_radio::{
    basestation::{Aircraft, BaseHost, BaseStation},
    commandnet::{HostError, Station},
};
use serde_json::{Value, json};
struct Host {
    data: Value,
    calls: Vec<Value>,
}
impl Host {
    fn call(&mut self, name: &str, args: Value) {
        self.calls.push(json!({"fn":name,"args":args}));
    }
}
impl BaseHost for Host {
    fn roster_exists(&mut self, id: &str) -> bool {
        self.data["roster"].as_array().unwrap().iter().any(|v| v == id)
    }
    fn definition_exists(&mut self, id: &str) -> bool {
        self.data["defs"].as_array().unwrap().iter().any(|v| v == id)
    }
    fn fleet_type(&mut self, id: &str) -> Option<Value> {
        self.call("type", json!([id]));
        self.data["types"].get(id).cloned()
    }
    fn out(&mut self, id: &str) -> bool {
        self.call("out", json!([id]));
        self.data["out"][id] == true
    }
    fn gate(&mut self, id: &str) -> Value {
        self.call("gate", json!([id]));
        self.data["gate"].clone()
    }
    fn can(&mut self, id: &str, name: &str) -> Value {
        self.call("can", json!([id,{"kind":"airbase","name":name}]));
        self.data["can"][id].clone()
    }
    fn materiel(&mut self) -> Value {
        self.data["mat"].clone()
    }
    fn has(&mut self, id: &str) -> bool {
        self.call("has", json!([id]));
        self.data["has"][id] == true
    }
    fn deploy(&mut self, id: &str) -> Result<Value, HostError> {
        self.call("deploy", json!([id]));
        self.data["deployed"] = json!(self.data["deployed"].as_u64().unwrap() + 1);
        if self.data["accept"] == false {
            return Ok(json!(false));
        }
        self.data["out"][id] = json!(true);
        self.data["status"][id] = json!("ON THE RAMP");
        Ok(json!(true))
    }
    fn status(&mut self, id: &str) -> String {
        self.call("status", json!([id]));
        self.data["status"][id].as_str().unwrap().into()
    }
}
struct Model {
    host: Host,
    base: BaseStation,
    station: Station,
    result: Value,
}
impl Model {
    fn restore(v: &Value) -> Self {
        Self {
            host: Host { data: v["host"].clone(), calls: v["calls"].as_array().unwrap().clone() },
            base: BaseStation::new(v["host"]["name"].as_str().unwrap(), 1),
            station: Station { data: v["station"].clone(), identity: 1, handle: json!("control:westgate") },
            result: v["result"].clone(),
        }
    }
    fn read(&self) -> Value {
        json!({"host":self.host.data,"calls":self.host.calls,"station":self.station.data,"result":self.result})
    }
    fn step(&mut self, c: &Value) {
        self.host.calls.clear();
        for (k, v) in c["patch"].as_object().into_iter().flatten() {
            self.host.data[k] = v.clone();
        }
        let a = if c["id"] == "sr71" { Aircraft::Sr71 } else { Aircraft::C130 };
        self.result = match c["op"].as_str().unwrap() {
            "quote" => {
                self.station = self.base.station(&mut self.host);
                Value::Null
            }
            "status" => json!(self.base.status(&mut self.host)),
            "validate" => self.base.validate(a, &mut self.host),
            "execute" => self.base.execute(a, &mut self.host).unwrap().value,
            "patch" => Value::Null,
            _ => panic!("unknown operation"),
        };
    }
}
#[test]
fn base_station_live_quotes_guards_and_deployment_match_source() {
    let mut restore = Acc::new("base station complete state restore", Tol::EXACT);
    let mut next = Acc::new("base station state/result/ordered host calls", Tol::EXACT);
    let mut count = 0;
    for c in Golden::load("radio/basestation.reference.json").cases() {
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{}/{i}", c["name"]);
            let mut m = Model::restore(&s["state"]);
            restore.json(&m.read(), &s["state"], &at);
            m.step(&s["input"]);
            next.json(&m.read(), &s["next"], &at);
            count += 1;
        }
    }
    println!("{count} independent base-station operations");
    assert!(restore.report());
    assert!(next.report());
}
