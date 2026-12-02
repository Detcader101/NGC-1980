//! The RUNAWAY commander against the JS: native/golden/war/think.json (tools/golden/war/think.mjs). war.js think()
//! and redai.js's copy under every RED doctrine, one call each from states recorded in real headless wars, replayed
//! on the call's TAPE: the dice drawn during the call (think's own must be drawn exactly where the JS drew them;
//! the builders' are skipped over as the JS's builders drew them), every builder call (arguments compared, what it
//! made put in the war), every sea-lane query (arguments compared, the answer given back).
mod common;

use common::Acc;
use common::tape::{TapeCalls, TapeDice, TapeNav, norm, tgt_json};
use common::warstate::{player, unit_of, war_of};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::doctrine::doctrine;
use ngc_war::war::{Target, War};
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn think_replays_on_its_tape() {
    let g = Golden::load("war/think.json");
    let mut acc = Acc::new("think (state after)", Tol::EXACT);
    let mut log = Vec::new();
    let (mut n, mut calls, mut draws) = (0, 0, 0);
    for c in g.cases().filter(|c| c["input"]["who"] != "blue") {
        let name = c["name"].as_str().unwrap();
        let o = &c["output"];
        let who = c["input"]["who"].as_str().unwrap();
        let mut w = war_of(&o["before"]);
        w.enemy_start = [1100.0, -2260.0, std::f64::consts::PI / 2.0]; // (the zone's: tests/zone.rs checks it)
        let pl = player(&o["pl"]);
        let pos = Rc::new(Cell::new(0));
        let mut dice = TapeDice { draws: f64s(&o["draws"]), pos: pos.clone() };
        let mut b = TapeCalls { pos: pos.clone(), calls: o["calls"].as_array().unwrap(), k: 0, log: Vec::new() };
        let mut nav = TapeNav { q: o["nav"].as_array().unwrap(), k: 0, log: Vec::new() };
        if who == "war" {
            w.think(&pl, &mut dice, &mut nav, &mut b);
        } else {
            let mut d = doctrine(2, Some(who)).unwrap();
            if who == "DEFAULT" {
                d.builtin = false;
            }
            w.red_think(&d, &pl, &mut dice, &mut nav, &mut b);
        }
        n += 1;
        calls += b.k;
        draws += dice.draws.len();
        acc.eq(pos.get(), dice.draws.len(), || format!("{name}: dice drawn"));
        acc.eq(b.k, b.calls.len(), || format!("{name}: builder calls"));
        acc.eq(nav.k, nav.q.len(), || format!("{name}: nav queries"));
        log.extend(b.log.iter().map(|l| format!("{name} {l}")));
        log.extend(nav.log.iter().map(|l| format!("{name} {l}")));
        // the state after
        let a = &o["after"];
        for (k, v) in [
            ("raidT", w.raid_t),
            ("transT", w.trans_t.unwrap_or(f64::NAN)),
            ("freightT", w.freight_t.unwrap_or(f64::NAN)),
        ] {
            acc.val(v, &a[k], || format!("{name} {k}"));
        }
        acc.val(w.e.mat, &a["E"]["mat"], || format!("{name} E.mat"));
        acc.val(w.e.bship, &a["E"]["bship"], || format!("{name} E.bship"));
        acc.eq(w.battleship, a["battleship"].as_u64(), || format!("{name} battleship"));
        for (ii, (i, wi)) in w.islands.iter().zip(a["islands"].as_array().unwrap()).enumerate() {
            acc.val(i.stock, &wi["stock"], || format!("{name} isl {ii} stock"));
            let ws = wi["structs"].as_array().unwrap();
            acc.eq(i.structs.len(), ws.len(), || format!("{name} isl {ii} structs"));
            for (k, (s, x)) in i.structs.iter().zip(ws).enumerate() {
                acc.val(s.building, &x["building"], || format!("{name} isl {ii} struct {k} building"));
            }
        }
        let wu = a["units"].as_array().unwrap();
        acc.eq(w.units.len(), wu.len(), || format!("{name} units"));
        for (u, x) in w.units.iter().zip(wu) {
            let want = unit_of(x);
            let at = |k: &str| format!("{name} unit {} {} {k}", u.id, u.ty);
            acc.eq(u.id, want.id, || at("id"));
            acc.eq(u.target, want.target, || at("target"));
            acc.eq(u.raid, want.raid, || at("raid"));
            acc.eq(u.home, want.home, || at("home"));
            acc.eq(u.phase, want.phase, || at("phase"));
            acc.eq(u.plan, want.plan, || at("plan"));
            acc.eq(u.path.clone(), want.path.clone(), || at("path"));
            acc.eq(u.cargo, want.cargo, || at("cargo"));
            acc.eq(u.from, want.from, || at("from"));
            acc.eq(u.repath, want.repath, || at("repath"));
        }
    }
    for l in log.iter().take(12) {
        println!("    {l}");
    }
    println!("think: {n} calls of think / red think, {calls} builder calls and {draws} dice on the tapes");
    assert!(log.is_empty(), "{} tape mismatches", log.len());
    assert!(acc.report());
}

/// The TASK FORCE's orders and strike wing as the JS answered them during the call.
struct TapeOrders<'a> {
    o: &'a [Value],
    k: usize,
    log: Vec<String>,
    presence: Option<Vec<[f64; 2]>>,
    strike_out: Option<f64>,
    fleet_jet: Option<f64>,
}
impl TapeOrders<'_> {
    fn next(&mut self, k: &str, a: Value) -> Value {
        let e = self.o.get(self.k).unwrap_or_else(|| panic!("an extra order {k} {a}"));
        self.k += 1;
        if e["k"] != k || norm(e["a"].clone()) != norm(a.clone()) {
            self.log.push(format!("order {k} {a}: JS {} {}", e["k"], e["a"]));
        }
        e["r"].clone()
    }
}
impl ngc_war::commanderai::TaskForceOrders for TapeOrders<'_> {
    fn presence(&self, _w: &War, isl: usize, side: u8) -> Option<f64> {
        self.presence.as_ref().map(|p| p[isl][side as usize - 1])
    }
    fn send_drone(&mut self, _w: &mut War, isl: usize) -> String {
        self.next("sendDrone", serde_json::json!([{ "isl": isl }])).as_str().unwrap_or("").into()
    }
    fn order_aa(&mut self, _w: &mut War, isl: usize) -> String {
        self.next("orderAA", serde_json::json!([{ "isl": isl }])).as_str().unwrap_or("").into()
    }
    fn send_escort(&mut self, _w: &mut War, isl: Option<usize>) -> String {
        let a = match isl {
            Some(i) => serde_json::json!([{ "isl": i }]),
            None => serde_json::json!([null]),
        };
        self.next("sendEscort", a).as_str().unwrap_or("").into()
    }
    fn upgrade_carrier(&mut self, _w: &mut War) -> String {
        self.next("upgradeCarrier", serde_json::json!([])).as_str().unwrap_or("").into()
    }
    fn order_carrier(&mut self, _w: &mut War, x: f64, z: f64) -> bool {
        self.next("orderCarrier", serde_json::json!([x, z])).as_bool().unwrap()
    }
    fn strike_out(&self) -> Option<f64> {
        self.strike_out
    }
    fn strike_launch(&mut self, _w: &mut War, t: Target, why: &str) -> String {
        self.next("strike", serde_json::json!([tgt_json(t), why])).as_str().unwrap_or("").into()
    }
    fn fleet_jets(&self) -> Option<f64> {
        self.fleet_jet
    }
}

#[test]
fn commander_replays_on_its_tape() {
    use ngc_war::commanderai::{CommanderAI, Pick, Spent};
    let g = Golden::load("war/think.json");
    let mut acc = Acc::new("TASK FORCE commander (state after)", Tol::EXACT);
    let (mut n, mut orders, mut log) = (0, 0, Vec::new());
    for c in g.cases().filter(|c| c["input"]["who"] == "blue") {
        let name = c["name"].as_str().unwrap();
        let o = &c["output"];
        let mut w = war_of(&o["before"]);
        let cb = &o["C"];
        let d = doctrine(1, c["input"]["doctrine"].as_str()).unwrap();
        let mut cm = CommanderAI::new(d, !cb["strikeOut"].is_null());
        let spent = |v: &Value| Spent {
            research: v["research"].as_f64().unwrap(),
            drone: v["drone"].as_f64().unwrap(),
            aa: v["aa"].as_f64().unwrap(),
            escort: v["escort"].as_f64().unwrap(),
            sky: v["sky"].as_f64().unwrap(),
            strike: v["strike"].as_f64().unwrap(),
        };
        let pick = |v: &Value| {
            if v.is_null() {
                None
            } else {
                Some(Pick { isl: v["isl"].as_u64().unwrap() as usize, danger: v["danger"].as_f64().unwrap() })
            }
        };
        cm.think_t = cb["thinkT"].as_f64().unwrap();
        cm.strike_t = cb["strikeT"].as_f64().unwrap();
        cm.escort_t = cb["escortT"].as_f64().unwrap();
        cm.move_t = cb["moveT"].as_f64().unwrap();
        cm.aa_t = cb["aaT"].as_f64().unwrap();
        cm.plan = pick(&cb["plan"]);
        cm.spent = spent(&cb["spent"]);
        cm.last = cb["last"].as_str().unwrap().into();
        let presence = o["before"]["islands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["presence"].as_array().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]))
            .collect::<Option<Vec<_>>>();
        let mut ord = TapeOrders {
            o: o["orders"].as_array().unwrap(),
            k: 0,
            log: Vec::new(),
            presence,
            strike_out: cb["strikeOut"].as_f64(),
            fleet_jet: cb["fleetJet"].as_f64(),
        };
        let mut nav = TapeNav { q: o["nav"].as_array().unwrap(), k: 0, log: Vec::new() };
        cm.think(&mut w, &mut ord, &mut nav);
        n += 1;
        orders += ord.k;
        acc.eq(ord.k, ord.o.len(), || format!("{name}: orders"));
        acc.eq(nav.k, nav.q.len(), || format!("{name}: nav queries"));
        assert!(
            o["draws"].as_array().unwrap().is_empty() || !o["orders"].as_array().unwrap().is_empty(),
            "{name}: the commander drew dice itself"
        );
        log.extend(ord.log.iter().map(|l| format!("{name} {l}")));
        log.extend(nav.log.iter().map(|l| format!("{name} {l}")));
        let ca = &o["Cafter"];
        for (k, v) in [("strikeT", cm.strike_t), ("escortT", cm.escort_t), ("moveT", cm.move_t), ("aaT", cm.aa_t)] {
            acc.val(v, &ca[k], || format!("{name} {k}"));
        }
        acc.eq(cm.plan, pick(&ca["plan"]), || format!("{name} plan"));
        acc.eq(cm.spent.clone(), spent(&ca["spent"]), || format!("{name} spent"));
        // (C.last after a CAP launch names the escorts aloft after the order: the tape does not add the Tomcat)
        if !cm.last.starts_with("TOMCAT CAP") {
            acc.eq(cm.last.as_str(), ca["last"].as_str().unwrap(), || format!("{name} last"));
        }
    }
    for l in log.iter().take(12) {
        println!("    {l}");
    }
    println!("commander: {n} decisions, {orders} orders on the tapes");
    assert!(log.is_empty(), "{} tape mismatches", log.len());
    assert!(acc.report());
}
