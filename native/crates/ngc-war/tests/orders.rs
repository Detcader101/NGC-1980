//! war.js's orders and ship ticks against the JS: native/golden/war/orders.json (tools/golden/war/orders.mjs).
//! W.sendDrone, W.orderAA, W.orderCarrier, W.upgradeCarrier (the TASK FORCE commander's own calls and probes),
//! updateFreighters and updateBattleship (as W.update makes them), one call each from states recorded in real headless
//! wars, replayed on the call's tape (dice, builder calls, sea-lane queries, the casevac pool).
mod common;

use common::Acc;
use common::tape::{TapeCalls, TapeDice, TapeNav};
use common::warstate::{unit_of, war_of};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::orders::OrderHooks;
use ngc_war::war::War;
use std::cell::Cell;
use std::rc::Rc;

struct TapeHooks<'a> {
    pool: &'a [Value],
    k: usize,
    presence: Vec<[f64; 2]>,
    log: Vec<String>,
}
impl TapeHooks<'_> {
    fn next(&mut self, k: &str) -> f64 {
        let e = self.pool.get(self.k).unwrap_or_else(|| panic!("an extra casevac call {k}"));
        self.k += 1;
        if e["k"] != k {
            self.log.push(format!("pool {k}: JS {}", e["k"]));
        }
        e["r"].as_f64().unwrap()
    }
}
impl OrderHooks for TapeHooks<'_> {
    fn presence(&self, _w: &War, isl: usize, side: u8) -> f64 {
        self.presence[isl][side as usize - 1]
    }
    fn pool_credit(&mut self, _cost: f64) -> Option<f64> {
        Some(self.next("poolCredit"))
    }
    fn pool_use(&mut self) -> Option<f64> {
        Some(self.next("poolUse"))
    }
}

#[test]
fn orders_replay_on_their_tapes() {
    let g = Golden::load("war/orders.json");
    let lev = &g.doc["consts"]["LEV"];
    assert_eq!(lev["DECK"].as_f64(), Some(ngc_war::orders::BSHIP_DECK), "leviathan.js LEV.DECK");
    let mut exact = Acc::new("orders (state after, + - * / only)", Tol::EXACT);
    let mut trig = Acc::new("orders (downstream of sin / cos / atan2)", Tol::DEFAULT);
    let mut log = Vec::new();
    let mut per: Vec<(String, usize)> = Vec::new();
    let (mut draws, mut calls) = (0, 0);
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let o = &c["output"];
        let inp = &c["input"];
        let f = inp["fn"].as_str().unwrap();
        match per.iter_mut().find(|p| p.0 == f) {
            Some(p) => p.1 += 1,
            None => per.push((f.into(), 1)),
        }
        let mut w = war_of(&o["before"]);
        let pos = Rc::new(Cell::new(0));
        let mut dice = TapeDice { draws: f64s(&o["draws"]), pos: pos.clone() };
        let mut b = TapeCalls { pos: pos.clone(), calls: o["calls"].as_array().unwrap(), k: 0, log: Vec::new() };
        let mut nav = TapeNav { q: o["nav"].as_array().unwrap(), k: 0, log: Vec::new() };
        let presence = o["before"]["islands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                let p = f64s(&i["presence"]);
                [p[0], p[1]]
            })
            .collect();
        let mut h = TapeHooks { pool: o["pool"].as_array().unwrap(), k: 0, presence, log: Vec::new() };
        let isl = || inp["args"][0]["isl"].as_u64().unwrap() as usize;
        let res: Value = match f {
            "sendDrone" => w.send_drone(isl(), &mut dice, &mut b, &mut h).into(),
            "orderAA" => w.order_aa(isl(), &mut dice, &mut b).into(),
            "orderCarrier" => {
                let a = f64s(&inp["args"]);
                w.order_carrier(a[0], a[1], &mut nav).into()
            }
            "upgradeCarrier" => {
                let o = &inp["args"][0];
                w.upgrade_carrier(o["free"].as_bool() == Some(true), o["instant"].as_bool() == Some(true)).into()
            }
            "updateFreighters" => {
                w.update_freighters(inp["dt"].as_f64().unwrap(), &mut nav);
                Value::Null
            }
            "updateBattleship" => {
                w.update_battleship(inp["dt"].as_f64().unwrap(), &mut dice);
                Value::Null
            }
            _ => panic!("{name}: unknown {f}"),
        };
        draws += dice.draws.len();
        calls += b.k;
        exact.eq(&res, &o["res"], || format!("{name}: result"));
        exact.eq(pos.get(), dice.draws.len(), || format!("{name}: dice drawn"));
        exact.eq(b.k, b.calls.len(), || format!("{name}: builder calls"));
        exact.eq(nav.k, nav.q.len(), || format!("{name}: nav queries"));
        exact.eq(h.k, h.pool.len(), || format!("{name}: casevac calls"));
        log.extend(b.log.iter().chain(&nav.log).chain(&h.log).map(|l| format!("{name} {l}")));
        // the state after
        let a = &o["after"];
        exact.val(w.p.mat, &a["P"]["mat"], || format!("{name} P.mat"));
        exact.val(w.e.mat, &a["E"]["mat"], || format!("{name} E.mat"));
        for (ii, (i, wi)) in w.islands.iter().zip(a["islands"].as_array().unwrap()).enumerate() {
            let ws = wi["structs"].as_array().unwrap();
            exact.eq(i.structs.len(), ws.len(), || format!("{name} isl {ii} structs"));
            for (k, (s, x)) in i.structs.iter().zip(ws).enumerate() {
                exact.val(s.building, &x["building"], || format!("{name} isl {ii} struct {k} building"));
            }
        }
        let wu = a["units"].as_array().unwrap();
        exact.eq(w.units.len(), wu.len(), || format!("{name} units"));
        for (u, x) in w.units.iter().zip(wu) {
            let want = unit_of(x);
            let at = |k: &str| format!("{name} unit {} {} {k}", u.id, u.ty);
            exact.eq(u.id, want.id, || at("id"));
            exact.eq(u.gone, want.gone, || at("gone"));
            exact.eq(u.path.clone(), want.path.clone(), || at("path"));
            exact.eq(u.goal, want.goal, || at("goal"));
            exact.eq(u.sky.clone(), want.sky.clone(), || at("sky"));
            exact.eq(u.repath, want.repath, || at("repath"));
            exact.eq(u.target, want.target, || at("target"));
            exact.eq(u.reinforce, want.reinforce, || at("reinforce"));
            exact.eq(u.turrets.len(), want.turrets.len(), || at("turrets"));
            for (k, (t, tw)) in u.turrets.iter().zip(&want.turrets).enumerate() {
                exact.num(t.cd, tw.cd, || at(&format!("turret {k} cd")));
                trig.num(t.ry, tw.ry, || at(&format!("turret {k} ry")));
            }
        }
        let wp = o["proj"].as_array().unwrap();
        let n0 = o["before"]["proj"].as_array().map_or(0, |a| a.len());
        let new = &w.proj[n0..];
        exact.eq(new.len(), wp.len(), || format!("{name} new rounds"));
        for (k, (p, x)) in new.iter().zip(wp).enumerate() {
            let want = common::warstate::proj_of(x);
            exact.eq(p.kind.as_str(), want.kind.as_str(), || format!("{name} round {k} kind"));
            for (g, wv, what) in [(p.p, want.p, "p"), (p.v, want.v, "v")] {
                trig.num(g.x, wv.x, || format!("{name} round {k} {what}.x"));
                trig.num(g.y, wv.y, || format!("{name} round {k} {what}.y"));
                trig.num(g.z, wv.z, || format!("{name} round {k} {what}.z"));
            }
            trig.num(p.life, want.life, || format!("{name} round {k} life"));
        }
    }
    for l in log.iter().take(12) {
        println!("    {l}");
    }
    println!("orders: {per:?}; {calls} builder calls and {draws} dice on the tapes");
    assert!(log.is_empty(), "{} tape mismatches", log.len());
    let a = exact.report();
    let b = trig.report();
    assert!(a && b);
}
