use super::host::Host;
use ngc_golden::{Acc, Golden, Tol};
use ngc_radio::operations::RadioOperations;
use serde_json::{Value, json};
struct Model {
    host: Host,
    ops: RadioOperations,
    receipt: Value,
    result: Value,
    watch: Option<Value>,
}
impl Model {
    fn new(patch: &Value) -> Self {
        Self {
            host: Host::new(patch),
            ops: RadioOperations::new([10000, 10001, 10002, 10003]),
            receipt: Value::Null,
            result: Value::Null,
            watch: None,
        }
    }
    fn dispatch(&mut self, call: &str, body: &str) {
        let order = self
            .ops
            .targets(&mut self.host)
            .into_iter()
            .find(|t| t.station.data["call"] == call)
            .unwrap()
            .orders
            .into_iter()
            .find(|o| o.data["body"] == body)
            .unwrap();
        self.receipt = json!({"call":call,"body":body,"before":self.host.read()});
        let result = self.ops.execute(&order, &mut self.host).unwrap();
        self.result = result.value;
        self.watch = result.watch;
    }
    fn read(&mut self) -> Value {
        let watch = self
            .watch
            .as_ref()
            .and_then(|w| self.ops.watch(w, &mut self.host).unwrap());
        json!({"host":self.host.read(),"receipt":self.receipt,"result":self.result,"watch":watch})
    }
    fn restore(s: &Value) -> Self {
        let mut m = Self::new(if s["receipt"].is_null() {
            &s["host"]
        } else {
            &s["receipt"]["before"]
        });
        if !s["receipt"].is_null() {
            m.dispatch(
                s["receipt"]["call"].as_str().unwrap(),
                s["receipt"]["body"].as_str().unwrap(),
            );
            m.host.apply(&s["host"]);
        }
        m.result = s["result"].clone();
        m
    }
    fn step(&mut self, c: &Value) {
        if let Some(p) = c.get("patch") {
            self.host.apply(p);
        }
        match c["op"].as_str().unwrap() {
            "dispatch" => self.dispatch(c["call"].as_str().unwrap(), c["body"].as_str().unwrap()),
            "patch" => {}
            _ => panic!("op"),
        }
    }
    fn quotes(&mut self) -> Value {
        let mut out = vec![];
        for t in self.ops.targets(&mut self.host) {
            let mut data = t.station.data.clone();
            data.as_object_mut().unwrap().remove("identity");
            data["status"] = json!(t.status(&mut self.host));
            data["orders"] = json!(
                t.orders
                    .iter()
                    .map(|o| {
                        let mut v = o.data.clone();
                        v["validation"] = json!(self.ops.validate(o, &mut self.host));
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
fn source_operations_and_real_fleet_research_single_steps() {
    let mut restore = Acc::new("radio operations exact recorded restores", Tol::EXACT);
    let mut next = Acc::new(
        "radio operations independent step and live watchers",
        Tol::DEFAULT,
    );
    let mut count = 0;
    for c in Golden::load("radio/operations.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        if let Some(steps) = c["steps"].as_array() {
            for (i, step) in steps.iter().enumerate() {
                let mut m = Model::restore(&step["state"]);
                let at = format!("{name}/{i}");
                restore.json(&m.read(), &step["state"], &at);
                m.step(&step["input"]);
                next.json(&m.read(), &step["next"], &at);
                count += 1;
            }
        } else {
            let mut m = Model::new(&json!({}));
            next.json(&m.quotes(), &c["output"], name);
        }
    }
    println!("{count} independently restored operation steps on actual native fleet and research");
    assert!(restore.report());
    assert!(next.report());
}
