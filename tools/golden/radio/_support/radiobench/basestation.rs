//! Original tools/baseradiobench.mjs predicates on actual CommandNet and native Fleet.
use ngc_radio::{
    basestation::{Aircraft, BaseHost, BaseStation},
    commandnet::{CommandHost, CommandNet, Execution, HostError, Identities, Station},
};
use ngc_war::fleet::{FLEET_TYPES, Fleet};
use serde_json::{Value, json};
#[derive(Clone)]
struct Host {
    fleet: Fleet,
    mat: f64,
    out: [bool; 2],
    defs: [bool; 2],
    calls: usize,
    locked: String,
    reject: bool,
    time: f64,
    base: BaseStation,
}
fn index(id: &str) -> usize {
    if id == "c130" { 0 } else { 1 }
}
impl Host {
    fn new() -> Self {
        Self {
            fleet: Fleet::new(FLEET_TYPES),
            mat: 1000.0,
            out: [false; 2],
            defs: [true; 2],
            calls: 0,
            locked: String::new(),
            reject: false,
            time: 0.0,
            base: BaseStation::new("WESTGATE", 1),
        }
    }
}
impl BaseHost for Host {
    fn roster_exists(&mut self, _: &str) -> bool {
        true
    }
    fn definition_exists(&mut self, id: &str) -> bool {
        self.defs[index(id)]
    }
    fn fleet_type(&mut self, id: &str) -> Option<Value> {
        self.fleet.type_of(id).map(|t| json!({"cost":t.cost}))
    }
    fn out(&mut self, id: &str) -> bool {
        self.out[index(id)]
    }
    fn gate(&mut self, _: &str) -> Value {
        json!(self.locked)
    }
    fn can(&mut self, _: &str, _: &str) -> Value {
        json!("")
    }
    fn materiel(&mut self) -> Value {
        json!(self.mat)
    }
    fn has(&mut self, id: &str) -> bool {
        self.fleet.has(id)
    }
    fn deploy(&mut self, id: &str) -> Result<Value, HostError> {
        self.calls += 1;
        if self.reject {
            return Ok(json!(false));
        }
        if !self.fleet.has(id) {
            assert_eq!(self.fleet.buy(id, &mut self.mat), "");
        }
        assert!(self.fleet.take(id));
        self.out[index(id)] = true;
        Ok(json!(true))
    }
    fn status(&mut self, id: &str) -> String {
        if self.out[index(id)] {
            "ON THE RAMP"
        } else {
            "IN THE HANGAR"
        }
        .into()
    }
}
impl CommandHost for Host {
    fn now(&mut self) -> f64 {
        self.time
    }
    fn allowed(&mut self) -> bool {
        true
    }
    fn islands(&mut self) -> Vec<Value> {
        vec![]
    }
    fn stations(&mut self, _: &[Value], _: &mut Identities) -> Vec<Station> {
        vec![self.base.clone().station(self)]
    }
    fn status(&mut self, _: &Station) -> Option<String> {
        Some(self.base.clone().status(self))
    }
    fn validate(&mut self, _: &Station, order: &Value) -> Result<Option<Value>, HostError> {
        Ok(Some(self.base.clone().validate(
            Aircraft::from_action(order["action"].as_str().unwrap()).unwrap(),
            self,
        )))
    }
    fn execute(
        &mut self,
        _: &Station,
        _: &Value,
        action: &str,
        _: &Value,
    ) -> Result<Execution, HostError> {
        self.base
            .clone()
            .execute(Aircraft::from_action(action).unwrap(), self)
    }
    fn watch(&mut self, _: &Value) -> Result<Option<Value>, HostError> {
        Ok(None)
    }
    fn feed(&mut self, _: &str, _: &str) {}
    fn speak(&mut self, _: Value) {}
}
fn send(n: &mut CommandNet, h: &mut Host, body: &str) -> Value {
    n.receive(&[json!({"transcript":format!("WESTGATE, this is Command. {body}. {}.",if body=="Disregard"{"Out"}else{"Over"}),"confidence":1})],h)
}
fn check(ok: bool, label: &str, count: &mut usize) {
    assert!(ok, "{label}");
    *count += 1;
    println!("PASS {label}");
}
#[test]
fn original_eighteen_base_radio_transactions() {
    let mut count = 0;
    for (id, label) in [("c130", "C-130"), ("sr71", "SR-71")] {
        let mut h = Host::new();
        let mut n = CommandNet::new();
        let request = format!("Request {label} sortie from WESTGATE");
        let r = send(&mut n, &mut h, &request);
        check(
            r["ok"] == true
                && r["pending"] == true
                && h.calls == 0
                && h.fleet.n_of(id) == Some(1.0)
                && h.mat == 1000.0,
            "addressed request waits for readback without spending",
            &mut count,
        );
        let r = send(&mut n, &mut h, "Say again");
        check(
            r["ok"] == true && h.calls == 0 && n.pending().len() == 1,
            "say again preserves pending request",
            &mut count,
        );
        let r = send(&mut n, &mut h, "Correct");
        check(
            r["ok"] == true
                && h.calls == 1
                && h.fleet.n_of(id) == Some(0.0)
                && h.out[index(id)]
                && n.tasks[0].data["detail"]
                    .as_str()
                    .unwrap()
                    .contains("You have control"),
            "correct uses the board adapter once",
            &mut count,
        );
        let r = send(&mut n, &mut h, "Correct");
        let s = send(&mut n, &mut h, &request);
        check(
            r["ok"] == false && s["ok"] == false && h.calls == 1 && h.mat == 1000.0,
            "duplicate confirmation/request cannot consume another reserve",
            &mut count,
        );
    }
    let request = "Request C-130 sortie from WESTGATE";
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    send(&mut n, &mut h, request);
    let r = send(&mut n, &mut h, "Disregard");
    let s = send(&mut n, &mut h, "Correct");
    check(
        r["ok"] == true
            && s["ok"] == false
            && h.calls == 0
            && n.tasks[0].data["state"] == "cancelled",
        "Disregard cancels a sortie before deployment",
        &mut count,
    );
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    send(&mut n, &mut h, request);
    h.time = 46.0;
    check(
        send(&mut n, &mut h, "Correct")["ok"] == false && h.calls == 0,
        "Readback timeout cannot deploy",
        &mut count,
    );
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    send(&mut n, &mut h, request);
    h.fleet.take("c130");
    check(
        send(&mut n, &mut h, "Correct")["ok"] == false && h.calls == 0 && h.mat == 1000.0,
        "Reserves changing after readback require a fresh request/cost",
        &mut count,
    );
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    h.fleet.take("sr71");
    let r = send(&mut n, &mut h, "Request SR-71 sortie from WESTGATE");
    let quoted = r["pending"] == true && r["reason"].as_str().unwrap().contains("400 materiel");
    check(
        quoted
            && send(&mut n, &mut h, "Correct")["ok"] == true
            && h.mat == 600.0
            && h.fleet.n_of("sr71") == Some(0.0)
            && h.calls == 1,
        "Replacement purchase cost is read back and delegated once",
        &mut count,
    );
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    h.fleet.take("sr71");
    send(&mut n, &mut h, "Request SR-71 sortie from WESTGATE");
    h.mat = 0.0;
    check(
        send(&mut n, &mut h, "Correct")["ok"] == false && h.calls == 0,
        "Funds disappearing after readback refuse before deployment",
        &mut count,
    );
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    send(&mut n, &mut h, request);
    h.locked = "Research unavailable".into();
    check(
        send(&mut n, &mut h, "Correct")["ok"] == false && h.calls == 0,
        "Research gate is revalidated at confirmation",
        &mut count,
    );
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    send(&mut n, &mut h, "Request SR-71 sortie from WESTGATE");
    h.defs[1] = false;
    check(
        send(&mut n, &mut h, "Correct")["ok"] == false && h.calls == 0,
        "Removed airframe cannot be deployed from an old readback",
        &mut count,
    );
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    send(&mut n, &mut h, request);
    h.reject = true;
    check(
        send(&mut n, &mut h, "Correct")["ok"] == false && n.tasks[0].data["state"] == "failed",
        "Rejected board dispatch is reported as unable",
        &mut count,
    );
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    let refused = [
        "Request C-130 sortie from WESTGATE",
        "WESTGATE, this is Command. Request C-130 sortie from WESTGATE. Over and out.",
    ]
    .into_iter()
    .all(|text| n.receive(&[json!({"transcript":text,"confidence":1})], &mut h)["ok"] == false);
    check(
        refused && h.calls == 0,
        "Unaddressed and over-and-out requests cannot authorize a sortie",
        &mut count,
    );
    let (mut h, mut n) = (Host::new(), CommandNet::new());
    send(&mut n, &mut h, request);
    n.reset();
    check(
        send(&mut n, &mut h, "Correct")["ok"] == false && h.calls == 0,
        "Reset removes previous sortie confirmations",
        &mut count,
    );
    assert_eq!(count, 18);
    println!("18/18 original base-radio transaction predicates passed");
}
#[test]
fn release_base_costs() {
    if cfg!(debug_assertions) {
        return;
    }
    use std::{hint::black_box, time::Instant};
    for op in [
        "station/actual-fleet-quote",
        "validate/reserve",
        "validate/replacement",
        "execute/reserve-board",
        "execute/replacement-board",
    ] {
        let mut original = Host::new();
        if op.contains("replacement") {
            original.fleet.take("sr71");
        }
        let base = original.base.clone();
        let mut times = Vec::new();
        for i in 0..4352 {
            let mut h = original.clone();
            let at = Instant::now();
            match op {
                "station/actual-fleet-quote" => {
                    black_box(base.station(black_box(&mut h)));
                }
                x if x.starts_with("validate") => {
                    black_box(base.validate(Aircraft::Sr71, black_box(&mut h)));
                }
                _ => {
                    black_box(base.execute(Aircraft::Sr71, black_box(&mut h)).unwrap());
                }
            }
            let us = at.elapsed().as_secs_f64() * 1e6;
            if i >= 256 {
                times.push(us);
            }
        }
        println!(
            "base::{op}: samples=4096 min_us={:.6} mean_us={:.6} worst_us={:.6}",
            times.iter().copied().fold(f64::INFINITY, f64::min),
            times.iter().sum::<f64>() / times.len() as f64,
            times.iter().copied().fold(0.0, f64::max)
        );
    }
}
