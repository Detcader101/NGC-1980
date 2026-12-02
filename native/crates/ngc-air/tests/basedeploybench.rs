//! tools/basedeploybench.mjs: the checks on the base host and the craft hand-over, ported unchanged on
//! `ngc_air::base::ops::BaseOps` + `ngc_air::craft::CraftHost` with the bench's own fixture (a helicopter flown before,
//! the C-130 and SR-71 slots as scripted aircraft, the faults it injects). The bench drives the deploy through the
//! commander's board (units/commander/board.js) and the radio (voice/basestation.js, commandnet.js); the board's
//! accounting (materiel, the fleet ledger, refunds, the radio task's state, the panel closing, feed / picked hooks) is
//! not this crate's and is left out: every check here is on what the base host and the craft host do.
//! `cargo test -p ngc-air --test basedeploybench -- --nocapture`

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ngc_air::base::ops::BaseOps;
use ngc_air::craft::*;
use serde_json::json;

mod fakecraft;
use fakecraft::*;

struct Fx {
    id: &'static str,
    host: CraftHost<()>,
    ops: BaseOps,
    layout: Layout,
    log: Log,
    states: HashMap<String, Rc<RefCell<St>>>,
    switch_fault: Rc<RefCell<bool>>,
}
impl Fx {
    fn new(id: &'static str) -> Fx {
        let log: Log = Rc::new(RefCell::new(vec![]));
        let mut host: CraftHost<()> = CraftHost::new();
        let switch_fault = Rc::new(RefCell::new(false));
        {
            let sf = switch_fault.clone();
            host.on_switch =
                Some(Box::new(move |_, _, _| if *sf.borrow() { Err("late camera HUD failed".into()) } else { Ok(()) }));
        }
        let mut states = HashMap::new();
        let (heli, st) = Fake::new(&json!({ "id": "heli", "present": true, "enter": null }), &log);
        states.insert("heli".to_string(), st);
        host.register(Box::new(heli)).unwrap();
        host.set_active("heli", 0);
        let layout = Layout { fault: RefCell::new(String::new()), log: log.clone() };
        let mut ops = BaseOps::new(false);
        for t in ["c130", "sr71"] {
            let mut base = json!({ "slot": t, "sortie": { "onBase": true } });
            if t == "sr71" {
                base["startSpot"] = json!("park");
            }
            let spec = json!({ "id": t, "label": t.to_uppercase(), "present": false, "enter": true,
                "frame": { "x": 0, "y": 0, "z": 0, "yaw": 0 }, "base": base });
            let (f, st) = Fake::new(&spec, &log);
            states.insert(t.to_string(), st);
            ops.attach(&mut (), &mut host, &layout, Box::new(f)).unwrap();
        }
        log.borrow_mut().clear(); // parkCalls = 0
        Fx { id, host, ops, layout, log, states, switch_fault }
    }
    fn fault(&self, f: &str) {
        match f {
            "missing-slot" | "missing-park" => *self.layout.fault.borrow_mut() = f.to_string(),
            "exit-throw" => self.states["heli"].borrow_mut().fault = f.to_string(),
            "switch-throw" => *self.switch_fault.borrow_mut() = true,
            "" => {
                *self.layout.fault.borrow_mut() = String::new();
                *self.switch_fault.borrow_mut() = false;
                for s in self.states.values() {
                    s.borrow_mut().fault = String::new();
                }
            }
            _ => self.states[self.id].borrow_mut().fault = f.to_string(),
        }
    }
    fn deploy(&mut self) -> String {
        self.ops.deploy(&mut (), &mut self.host, &self.layout, self.id, None)
    }
    fn count(&self, who: &str, what: &str) -> usize {
        self.log.borrow().iter().filter(|e| e[0] == who && e[1] == what).count()
    }
    fn spawn_calls(&self) -> usize {
        self.count(self.id, "spawnAt")
    }
    fn park_calls(&self) -> usize {
        self.count(self.id, "parkAt")
    }
    fn exits(&self) -> usize {
        self.count("heli", "exit")
    }
    fn present(&self) -> bool {
        self.host.get(self.id).unwrap().present(&())
    }
    fn active(&self) -> Option<&str> {
        self.host.active_id()
    }
}

#[test]
fn base_deploy_transactions() {
    let mut checks = 0;
    let mut test = |label: String, ok: bool| {
        println!("{}  {label}", if ok { "PASS" } else { "FAIL" });
        assert!(ok, "{label}");
        checks += 1;
    };
    for id in ["c130", "sr71"] {
        for fault in ["missing-slot", "control-false", "spawn-before", "spawn-after", "enter-throw", "exit-throw"] {
            let mut f = Fx::new(id);
            let s0 = f.spawn_calls();
            f.fault(fault);
            let r1 = f.deploy();
            let ok1 = !r1.is_empty() && !f.present() && f.active() == Some("heli");
            let r2 = f.deploy();
            let ok2 = !r2.is_empty() && !f.present() && f.active() == Some("heli");
            test(
                format!("{id}: {fault} leaves no extra airframe and the previous craft in control ({r1})"),
                s0 == 0 && ok1 && ok2,
            );
        }
        let mut f = Fx::new(id);
        let r = f.deploy();
        test(
            format!("{id}: a successful deploy spawns once and hands over"),
            r.is_empty()
                && f.spawn_calls() == 1
                && f.park_calls() == 0
                && f.exits() == 1
                && f.active() == Some(id)
                && f.present(),
        );
        let r2 = f.deploy();
        test(
            format!("{id}: deploying it again does not respawn"),
            r2.is_empty() && f.spawn_calls() == 1 && f.park_calls() == 0,
        );
    }
    {
        let mut f = Fx::new("c130");
        f.fault("missing-park");
        let r = f.deploy();
        test(
            format!("A missing rollback parking slot refuses before spawning ({r})"),
            !r.is_empty() && f.spawn_calls() == 0,
        );
    }
    {
        let mut f = Fx::new("sr71");
        f.fault("switch-throw");
        let r = f.deploy();
        test(
            "switch-throw after handoff preserves a successful sortie".into(),
            r.is_empty() && f.active() == Some("sr71") && f.present() && f.park_calls() == 0 && f.exits() == 1,
        );
    }
    {
        let mut f = Fx::new("sr71");
        f.deploy();
        f.host.set_active("heli", 0);
        let r = f.deploy();
        test(
            "Returning to an existing aircraft never respawns".into(),
            r.is_empty() && f.active() == Some("sr71") && f.spawn_calls() == 1 && f.park_calls() == 0,
        );
    }
    for fault in ["control-false", "enter-throw", "switch-throw"] {
        let mut f = Fx::new("sr71");
        f.deploy();
        f.host.set_active("heli", 0);
        f.fault(fault);
        let ok = f.deploy().is_empty();
        test(
            format!("Existing-aircraft {fault} keeps its frame"),
            ok == (fault == "switch-throw")
                && f.present()
                && f.park_calls() == 0
                && f.spawn_calls() == 1
                && f.active() == Some(if fault == "switch-throw" { "sr71" } else { "heli" }),
        );
    }
    {
        let mut f = Fx::new("sr71");
        f.fault("park-throw");
        let r = f.deploy();
        let ok1 = !r.is_empty() && f.present() && f.active() == Some("heli");
        f.fault("");
        let r2 = f.deploy();
        test(
            format!("Failed towing leaves the spawned aircraft live ({r}); the next deploy takes it"),
            ok1 && r2.is_empty() && f.active() == Some("sr71") && f.spawn_calls() == 1,
        );
    }
    println!("{checks}/{checks} base deploy checks passed");
}
