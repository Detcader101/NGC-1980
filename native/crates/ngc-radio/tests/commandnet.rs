use ngc_golden::{Acc, Golden, Tol};
use ngc_radio::commandnet::{CommandHost, CommandNet, Execution, HostError, Identities, Station};
use serde_json::{Value, json};
struct Host {
    data: Value,
}
impl Host {
    fn new(patch: &Value) -> Self {
        let mut data = json!({"time":0,"allowed":true,"mat":100,"price":30,"epoch":0,"progress":"active","sent":0,"alive":true,"gate":"","feeds":[],"speech":[]});
        for (k, v) in patch.as_object().into_iter().flatten() {
            data[k] = v.clone();
        }
        Self { data }
    }
    fn read(&mut self, n: &mut CommandNet) -> Value {
        let mut state = n.snapshot(self);
        state["host"] = self.data.clone();
        state
    }
    fn step(&mut self, n: &mut CommandNet, c: &Value) {
        for (k, v) in c["host"].as_object().into_iter().flatten() {
            self.data[k] = v.clone();
        }
        match c["op"].as_str().unwrap() {
            "send" => {
                let text = format!(
                    "{}, this is Command. {}. {}.",
                    c["call"].as_str().unwrap_or("Transport"),
                    c["body"].as_str().unwrap(),
                    c["end"].as_str().unwrap_or("Over")
                );
                n.receive(&[json!({"transcript":text,"confidence":c["confidence"].as_f64().unwrap_or(1.0)})], self);
            }
            "update" => n.update(c["dt"].as_f64().unwrap(), self),
            "mark" => {
                n.mark(c["x"].as_f64().unwrap(), c["z"].as_f64().unwrap(), Value::Null);
            }
            "reset" => n.reset(),
            _ => panic!("unknown fixture command"),
        }
    }
}
impl CommandHost for Host {
    fn now(&mut self) -> f64 {
        self.data["time"].as_f64().unwrap()
    }
    fn allowed(&mut self) -> bool {
        self.data["allowed"] == true
    }
    fn islands(&mut self) -> Vec<Value> {
        vec![]
    }
    fn stations(&mut self, _: &[Value], _: &mut Identities) -> Vec<Station> {
        if self.data["alive"] != true {
            return vec![];
        }
        vec![Station {
            data: json!({"id":"transport","call":"Transport","who":"rto","net":"uhf","role":"command","orders":[{"action":"lift","body":"Request troop lift to SANDBAR","cost":self.data["price"],"place":{"name":"SANDBAR","x":0,"z":0,"pad":{"x":25,"z":30}},"requiresReadback":true}]}),
            identity: self.data["epoch"].as_u64().unwrap(),
            handle: json!("transport"),
        }]
    }
    fn status(&mut self, _: &Station) -> Option<String> {
        Some(self.data["progress"].as_str().unwrap().into())
    }
    fn validate(&mut self, _: &Station, _: &Value) -> Result<Option<Value>, HostError> {
        Ok(if self.data["gate"] != "" {
            Some(self.data["gate"].clone())
        } else if self.data["mat"].as_f64().unwrap() < self.data["price"].as_f64().unwrap() {
            Some(json!("Insufficient materiel."))
        } else {
            None
        })
    }
    fn execute(&mut self, _: &Station, _: &Value, _: &str, _: &Value) -> Result<Execution, HostError> {
        self.data["mat"] = json!(self.data["mat"].as_f64().unwrap() - self.data["price"].as_f64().unwrap());
        self.data["sent"] = json!(self.data["sent"].as_u64().unwrap() + 1);
        Ok(Execution { value: json!({"ok":true,"detail":"Lift dispatched."}), watch: Some(json!("transport")) })
    }
    fn watch(&mut self, _: &Value) -> Result<Option<Value>, HostError> {
        Ok(Some(
            json!({"state":self.data["progress"],"detail":if self.data["progress"]=="active"{"En route."}else{"Marines ashore."}}),
        ))
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.data["feeds"].as_array_mut().unwrap().push(json!({"text":text,"kind":kind}));
    }
    fn speak(&mut self, request: Value) {
        self.data["speech"].as_array_mut().unwrap().push(request);
    }
}
#[test]
fn source_command_net_independent_transactions() {
    let mut state = Acc::new("command net recorded state restores", Tol::EXACT);
    let mut next = Acc::new("command net independent single-step state and host effects", Tol::DEFAULT);
    let mut count = 0;
    for c in Golden::load("radio/commandnet.reference.json").cases() {
        for (i, step) in c["steps"].as_array().unwrap().iter().enumerate() {
            let mut host = Host::new(&step["state"]["host"]);
            let mut net = CommandNet::restore(&step["state"], &mut host, |_| json!("transport"));
            let label = format!("{}/{i}", c["name"].as_str().unwrap());
            state.json(&host.read(&mut net), &step["state"], &label);
            host.step(&mut net, &step["input"]);
            next.json(&host.read(&mut net), &step["next"], &label);
            count += 1;
        }
    }
    println!("{count} independently restored source transactions");
    assert!(state.report());
    assert!(next.report());
}
#[test]
fn original_readback_confirmation_revalidation_and_cancellation_assertions() {
    let mut h = Host::new(&json!({}));
    let mut n = CommandNet::new();
    fn send(h: &mut Host, n: &mut CommandNet, body: &str, end: &str) -> Value {
        n.receive(&[json!({"transcript":format!("Transport, this is Command. {body}. {end}."),"confidence":1})], h)
    }
    let request = "Request troop lift to SANDBAR";
    let r = send(&mut h, &mut n, request, "Over");
    assert!(
        r["pending"] == true && h.data["mat"].as_f64() == Some(100.0) && h.data["sent"].as_u64() == Some(0),
        "request reads back without spending or launching"
    );
    assert!(n.pending().len() == 1 && n.tasks[0].data["state"] == "awaiting", "readback appears in mission ledger");
    send(&mut h, &mut n, request, "Over");
    assert!(
        n.pending().len() == 1 && n.tasks.len() == 1,
        "duplicate request repeats same readback without multiplying tasks"
    );
    send(&mut h, &mut n, "Say again", "Over");
    assert!(
        h.data["mat"].as_f64() == Some(100.0) && h.data["sent"].as_u64() == Some(0),
        "say again never executes a pending order"
    );
    let targets = n.targets(&mut h).into_iter().map(|t| t.data).collect::<Vec<_>>();
    assert!(
        ngc_radio::commands::command_phrases(&targets, &[])
            .contains(&"Transport, this is Command. Disregard. Out.".to_owned()),
        "recognizer grammar includes exact pending cancellation procedure"
    );
    let other = n.receive(&[json!({"transcript":"Hotel one, this is Command. Correct. Over.","confidence":1})], &mut h);
    assert!(other["ok"] == false && h.data["sent"].as_u64() == Some(0), "another station cannot confirm this request");
    assert!(
        send(&mut h, &mut n, "Correct", "Out")["ok"] == false && h.data["sent"].as_u64() == Some(0),
        "wrong ending cannot confirm"
    );
    assert!(
        send(&mut h, &mut n, "Correct", "Over")["ok"] == true
            && h.data["sent"].as_u64() == Some(1)
            && h.data["mat"].as_f64() == Some(70.0),
        "correct readback executes exactly once"
    );
    assert!(
        send(&mut h, &mut n, "Correct", "Over")["ok"] == false && h.data["sent"].as_u64() == Some(1),
        "repeated confirmation cannot spend twice"
    );
    assert!(
        send(&mut h, &mut n, request, "Over")["ok"] == false && h.data["sent"].as_u64() == Some(1),
        "active duplicate task is rejected"
    );
    n.update(1.0, &mut h);
    assert!(
        n.tasks[0].data["state"] == "active" && n.tasks[0].data["detail"] == "En route.",
        "mission follows actual controller progress"
    );
    h.data["progress"] = json!("complete");
    n.update(1.0, &mut h);
    assert!(
        n.tasks[0].data["state"] == "complete" && n.traffic.last().unwrap()["kind"] == "task",
        "actual completion generates station report"
    );
    send(&mut h, &mut n, request, "Over");
    send(&mut h, &mut n, "Disregard", "Out");
    assert!(
        n.pending().is_empty()
            && h.data["mat"].as_f64() == Some(70.0)
            && n.tasks.last().unwrap().data["state"] == "cancelled",
        "disregard cancels only an unexecuted request"
    );
    send(&mut h, &mut n, request, "Over");
    h.data["price"] = json!(31);
    assert!(
        send(&mut h, &mut n, "Correct", "Over")["ok"] == false
            && h.data["mat"].as_f64() == Some(70.0)
            && h.data["sent"].as_u64() == Some(1),
        "changed price requires a fresh readback"
    );
    send(&mut h, &mut n, request, "Over");
    h.data["epoch"] = json!(1);
    assert!(
        send(&mut h, &mut n, "Correct", "Over")["ok"] == false && h.data["sent"].as_u64() == Some(1),
        "changed unit identity invalidates pending confirmation"
    );
    send(&mut h, &mut n, request, "Over");
    h.data["gate"] = json!("Research required.");
    assert!(
        send(&mut h, &mut n, "Correct", "Over")["ok"] == false && h.data["mat"].as_f64() == Some(70.0),
        "execution revalidates availability"
    );
    h.data["gate"] = json!("");
    send(&mut h, &mut n, request, "Over");
    h.data["time"] = json!(46);
    assert!(
        send(&mut h, &mut n, "Correct", "Over")["ok"] == false && h.data["sent"].as_u64() == Some(1),
        "expired readback cannot execute"
    );
    send(&mut h, &mut n, request, "Over");
    h.data["allowed"] = json!(false);
    n.update(1.0, &mut h);
    h.data["allowed"] = json!(true);
    assert!(
        send(&mut h, &mut n, "Correct", "Over")["ok"] == false && h.data["sent"].as_u64() == Some(1),
        "pause clears unconfirmed requests"
    );
    send(&mut h, &mut n, request, "Over");
    h.data["alive"] = json!(false);
    assert!(
        send(&mut h, &mut n, "Correct", "Over")["ok"] == false && h.data["sent"].as_u64() == Some(1),
        "dead station cannot receive late recognition"
    );
}
