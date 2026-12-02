//! The war's rounds against the JS: native/golden/war/proj.json (tools/golden/war/proj.mjs). Each case is war.js's
//! updateProj called ONCE in place in a real headless war, from the war's recorded state: the rounds, the units and
//! ships (their guns where they stand this frame), the structures, the stores. The other domains answer from the
//! TAPE in the JS's order (the ground war's segHit with what it left on the round and its dice, GW.blast, the decks'
//! deckY / shipAt, a ship's component damage model) and every die the JS drew is replayed: one the port draws out of
//! place, or a tape entry called with other arguments, fails. The ground is the zone's baked table (baked here).
#![recursion_limit = "512"]
mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::Acc;
use common::jsoncmp::{cmp, n};
use common::warstate::{player, v3, war_of};
use ngc_core::dice::Dice;
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value};
use ngc_war::SimZone;
use ngc_war::islands::IslandHooks;
use ngc_war::tick::TickHooks;
use ngc_war::war::{Target, War};
use serde_json::json;

fn a3(p: Vector3) -> Value {
    json!([p.x, p.y, p.z])
}
fn tgt_json(w: &War, t: Target) -> Value {
    match t {
        Target::None => Value::Null,
        Target::Player => json!({ "player": true }),
        Target::Island(i) => json!({ "isl": i }),
        Target::Struct(i, k) => json!({ "isl": i, "struct": k }),
        Target::Unit(id) => {
            let _ = w;
            json!({ "unit": id })
        }
    }
}
/// The war's state in the exporter's shape.
fn state_json(w: &War, pl: &Value) -> Value {
    json!({
        "time": w.time, "econT": w.econ_t, "thinkT": w.think_t, "raidT": w.raid_t, "transT": w.trans_t, "freightT": w.freight_t,
        "over": w.over.as_ref().map(|(r, y)| json!({ "result": r, "why": y })),
        "researchHold": w.research_hold, "doctrine": w.doctrine, "tech": [null, null], "policy": [null, null],
        "P": { "mat": w.p.mat, "fuel": w.p.fuel, "fuelMax": w.p.fuel_max }, "E": { "mat": w.e.mat, "fuel": w.e.fuel, "bship": w.e.bship },
        "islands": w.islands.iter().map(|i| json!({
            "name": i.name, "kind": i.kind, "owner": i.owner, "owner0": i.owner0, "cave": i.cave, "x": i.x, "z": i.z, "r": i.r,
            "pad": { "x": i.pad.x, "z": i.pad.z, "h": i.pad.h, "r": i.pad.r }, "cap": null, "capBlocked": null, "seen": i.seen,
            "lastHit": n(i.last_hit), "lostT": i.lost_t, "stock": i.stock, "yard": i.yard,
            "structs": i.structs.iter().map(|s| json!({ "kind": s.kind, "side": s.side, "x": s.x, "y": s.y, "z": s.z, "hp": s.hp, "max": s.max,
                "dead": s.dead, "r": s.r, "h": s.h, "rebuild": s.rebuild, "building": s.building, "sam": s.sam, "setState": s.set_state,
                "rubble": s.rubble })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "units": w.units.iter().map(|u| json!({
            "id": u.id, "type": u.ty, "side": u.side, "p": a3(u.p), "v": a3(u.v), "r": n(u.r), "hp": n(u.hp), "hpMax": n(u.hp_max),
            "dead": u.dead, "dying": u.dying, "gone": u.gone, "landed": u.landed, "target": tgt_json(w, u.target), "capTime": null,
            "dims": u.dims, "sinking": u.sinking, "lastHit": u.last_hit, "noHit": u.no_hit, "ext": u.ext, "yaw": n(u.yaw),
            "decoys": u.decoys, "flares": u.flares, "cargo": u.cargo,
            "path": if u.dims { json!(u.path) } else { Value::Null },
            "dimsL": if u.dims { json!(u.dims_l) } else { Value::Null }, "dimsW": if u.dims { json!(u.dims_w) } else { Value::Null },
            "dimsDeck": if u.dims { json!(u.dims_deck) } else { Value::Null }, "tower": u.tower,
            "sky": u.sky.as_ref().map(|s| json!({ "up": s.up })),
            "guns": if u.dims { json!(u.guns.iter().map(|g| json!({ "pos": a3(g.pos), "hp": g.hp, "max": g.max, "dead": g.dead,
                "rebuild": n(g.rebuild) })).collect::<Vec<_>>()) } else { Value::Null },
        })).collect::<Vec<_>>(),
        "proj": w.proj.iter().map(|b| json!({ "kind": b.kind, "side": b.side, "p": a3(b.p), "v": a3(b.v), "life": b.life,
            "tgt": b.tgt.map(|t| tgt_json(w, t)), "age": n(b.age), "spd": n(b.spd), "dc": b.dc, "boom": b.boom, "gwHit": b.gw_hit,
            "gw": b.gw })).collect::<Vec<_>>(),
        "carrier": w.carrier, "enemyCarrier": w.enemy_carrier, "battleship": w.battleship, "pl": pl,
    })
}

/// The JS's dice during the call, in order.
struct Replay {
    v: Vec<f64>,
    i: Rc<Cell<usize>>,
}
impl Dice for Replay {
    fn random(&mut self) -> f64 {
        let k = self.i.get();
        let x = *self.v.get(k).unwrap_or_else(|| panic!("a die past the {} the JS drew", self.v.len()));
        self.i.set(k + 1);
        x
    }
}

struct Tape<'a> {
    zone: &'a RefCell<SimZone>,
    tape: Vec<Value>,
    k: usize,
    bad: Vec<String>,
    name: String,
    /// the dice's cursor (shared with the Replay)
    cur: Rc<Cell<usize>>,
}
impl Tape<'_> {
    fn next(&mut self, f: &str, args: Value) -> Value {
        let Some(e) = self.tape.get(self.k).cloned() else {
            self.bad.push(format!("{}: {f}{args} past the tape's end", self.name));
            return Value::Null;
        };
        self.k += 1;
        if e["f"] != f || !same(&e["a"], &args) {
            self.bad.push(format!(
                "{}: tape #{}: the port called {f}{args}, the JS {}{}",
                self.name,
                self.k - 1,
                e["f"],
                e["a"]
            ));
        }
        e
    }
    /// A taped call that drew dice: the port's cursor must be where the JS's was; it skips what the call drew.
    fn skip(&mut self, e: &Value, _d: &mut dyn Dice) {
        let (a, b) = (e["dice"][0].as_u64().unwrap() as usize, e["dice"][1].as_u64().unwrap() as usize);
        if self.cur.get() != a {
            self.bad.push(format!("{}: {} at die {} (the JS at {a})", self.name, e["f"], self.cur.get()));
        }
        self.cur.set(b);
    }
}
/// Arguments equal: numbers within Tol::DEFAULT (a blast's reach into a hull is measured in the ship's frame: cos and
/// sin of her heading upstream).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            x == y || (x - y).abs() <= 1e-12 || (x - y).abs() <= 1e-9 * x.abs().max(y.abs())
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        _ => a == b,
    }
}
impl IslandHooks for Tape<'_> {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.zone.borrow_mut().terrain_h(x, z)
    }
    fn build_structure(&mut self, _: &War, _: &mut dyn Dice, _: &str, _: u8) -> (f64, f64, bool) {
        unreachable!()
    }
    fn struct_angle(&self, _: usize) -> f64 {
        unreachable!()
    }
    fn on_owner(&mut self, _: &War, _: usize, _: u8) {
        unreachable!()
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.next("feed", json!([text, kind]));
    }
    fn reset_domain(&mut self, _: &mut War, _: &mut dyn Dice, _: &str) {
        unreachable!()
    }
    fn make_ship(&mut self, _: &mut War, _: &mut dyn Dice, _: &str, _: u8, _: f64, _: f64, _: f64) -> u64 {
        unreachable!()
    }
}
impl TickHooks for Tape<'_> {
    fn seg_hit(&mut self, w: &mut War, i: usize, from: Vector3, d: &mut dyn Dice) -> bool {
        let e = self.next("segHit", json!([i, a3(from)]));
        if e.is_null() {
            return false;
        }
        self.skip(&e, d);
        let l = &e["left"];
        let b = &mut w.proj[i];
        b.p = v3(&l["p"]);
        b.boom = l["boom"].as_bool().unwrap();
        b.gw_hit = l["gwHit"].as_bool().unwrap();
        b.gw = l["gw"].as_bool().unwrap();
        e["r"].as_bool().unwrap()
    }
    fn gw_blast(&mut self, _: &War, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, d: &mut dyn Dice) {
        let e = self.next("gwBlast", json!([x, y, z, r, dmg, side]));
        if !e.is_null() {
            self.skip(&e, d);
        }
    }
    fn deck_y(&mut self, _: &War, x: f64, z: f64, skip: u8) -> f64 {
        self.next("deckY", json!([x, z, skip]))["r"].as_f64().unwrap_or(f64::NAN)
    }
    fn ship_at(&mut self, _: &War, x: f64, z: f64) -> Option<u64> {
        self.next("shipAt", json!([x, z]))["r"].as_u64()
    }
    fn ship_hit(&mut self, _: &War, id: u64, k: f64, d: &mut dyn Dice) {
        let e = self.next("shipHit", json!([id, k]));
        if !e.is_null() {
            self.skip(&e, d);
        }
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.zone.borrow_mut().is_water(x, z)
    }
    fn hurt_player(&mut self, _: f64, why: &str, _: Option<Vector3>, _: Option<Vector3>, _: Option<&str>) {
        self.bad.push(format!("{}: hurtPlayer({why}): the player is not in a SIM MODE war", self.name));
    }
}

#[test]
fn update_proj_matches() {
    let g = Golden::load("war/proj.json");
    let zone = RefCell::new(SimZone::new());
    {
        let mut z = zone.borrow_mut();
        let t = z.bake();
        z.use_grid(t);
    }
    let mut acc = Acc::new("updateProj: one call in place from each recorded state", Tol::DEFAULT);
    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    let mut bad = Vec::new();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap().to_string();
        let i = &c["input"];
        let o = &c["output"];
        let st = &i["state"];
        let mut w = war_of(st);
        let plv = &st["pl"];
        let mut pl = player(&json!({ "alive": plv["alive"], "inCave": plv["inCave"], "landed": false, "kind": "none",
            "pos": plv["pos"], "detect": 1 }));
        pl.hit_r = plv["hitR"].as_f64();
        for b in &w.proj {
            *kinds.entry(b.kind.clone()).or_default() += 1;
        }
        let tape: Vec<Value> = o["tape"].as_array().unwrap().clone();
        for e in &tape {
            *kinds.entry(format!("tape {}", e["f"].as_str().unwrap())).or_default() += 1;
        }
        let cur = Rc::new(Cell::new(0));
        let mut h = Tape { zone: &zone, tape, k: 0, bad: Vec::new(), name: name.clone(), cur: cur.clone() };
        let mut d = Replay { v: o["draws"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect(), i: cur };
        w.update_proj(f64_of(&i["dt"]), &pl, &mut h, &mut d);
        if h.k != h.tape.len() {
            h.bad.push(format!("{name}: {} of {} tape entries called", h.k, h.tape.len()));
        }
        if d.i.get() != d.v.len() {
            h.bad.push(format!("{name}: {} of {} dice drawn", d.i.get(), d.v.len()));
        }
        bad.extend(h.bad);
        cmp(&mut acc, &state_json(&w, plv), &o["state"], &name);
    }
    println!("rounds and tape entries: {kinds:?}");
    for b in bad.iter().take(30) {
        println!("{b}");
    }
    assert!(bad.is_empty(), "{} tape / dice failures", bad.len());
    assert!(acc.report());
}

fn f64_of(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
