//! SIM MODE's AI Hornet strike wing against the JS: native/golden/war/strike.json (tools/golden/war/strike.mjs). Each
//! case is ONE call into the wing (launch, update, the deck's onAirborne / onCancel, reset) from the JS's recorded
//! state: the wing, each jet's unit, the pilot's and the airframe's fields the wing reads and writes, the fleet's
//! reserve and the stub war it reads; the wing, the fleet and every call it made into the war (dropBomb, feed,
//! deckLaunch, the spawned unit) after.
mod common;

use common::Acc;
use common::jsoncmp::{cmp, n};
use ngc_air::airframe::Dead;
use ngc_air::jet::create_jet_sim;
use ngc_air::pilot::{LogLine, Pilot, PilotOpts, Point, State, wingman_params};
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Golden, Tol, Value};
use ngc_war::fleet::{FLEET_TYPES, Fleet, FleetLog};
use ngc_war::runaway::rwworld::sandbox_height;
use ngc_war::strike::{Ip, Phase, StrikeCarrier, StrikeJet, StrikeWar, StrikeWing, TgtView};
use ngc_war::war::Target;
use serde_json::json;

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("number: {v}"))
}
fn on(v: &Value) -> Option<f64> {
    v.as_f64()
}
fn a3(v: &Value) -> Vector3 {
    Vector3::new(f(&v[0]), f(&v[1]), f(&v[2]))
}
fn v3(p: Vector3) -> Value {
    json!([p.x, p.y, p.z])
}
fn terrain(x: f64, z: f64) -> f64 {
    ngc_core::jsmath::max(
        ngc_core::jsmath::max(sandbox_height(x - 1500.0, z + 1200.0), sandbox_height(x + 600.0, z + 2600.0)),
        sandbox_height(x + 2600.0, z - 1800.0),
    )
}
fn tgt_of(v: &Value) -> Option<Target> {
    if v.is_null() {
        return None;
    }
    if let Some(s) = v.get("s") {
        return Some(Target::Struct(s[0].as_u64().unwrap() as usize, s[1].as_u64().unwrap() as usize));
    }
    Some(Target::Unit(v["u"].as_u64().unwrap()))
}
fn tok(t: Option<Target>) -> Value {
    match t {
        None => Value::Null,
        Some(Target::Struct(i, j)) => json!({ "s": [i, j] }),
        Some(Target::Unit(k)) => json!({ "u": k }),
        Some(t) => panic!("strike target {t:?}"),
    }
}
fn pt_of(v: &Value) -> Option<Point> {
    if v.is_null() { None } else { Some(Point { x: f(&v["x"]), y: on(&v["y"]), z: f(&v["z"]) }) }
}
fn pt(p: Option<Point>) -> Value {
    match p {
        None => Value::Null,
        Some(p) => json!({ "x": p.x, "y": p.y, "z": p.z }),
    }
}

/// The exporter's stub war, from the recorded world; the calls the wing makes, in order.
struct Stub {
    w: Value,
    mat: f64,
    calls: Vec<Value>,
}
impl StrikeWar for Stub {
    fn carrier(&self) -> Option<StrikeCarrier> {
        let c = &self.w["carrier"];
        Some(StrikeCarrier { p: a3(&c["p"]), yaw: f(&c["yaw"]), sinking: !c["sinking"].is_null() })
    }
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        terrain(x, z)
    }
    fn target(&self, t: Target) -> Option<TgtView> {
        match t {
            Target::Struct(i, j) => {
                let s = &self.w["islands"][i][j];
                Some(TgtView {
                    ship: false,
                    x: f(&s["x"]),
                    y: f(&s["y"]),
                    z: f(&s["z"]),
                    h: f(&s["h"]),
                    v: Vector3::ZERO,
                    dead: s["dead"].as_bool().unwrap(),
                    gone: false,
                    sinking: false,
                    side: s["side"].as_u64().unwrap() as u8,
                    aa: s["kind"] == "aa",
                })
            }
            Target::Unit(k) => {
                let s = &self.w["ships"][k as usize];
                let p = a3(&s["p"]);
                Some(TgtView {
                    ship: true,
                    x: p.x,
                    y: p.y,
                    z: p.z,
                    h: 0.0,
                    v: a3(&s["v"]),
                    dead: s["dead"].as_bool().unwrap(),
                    gone: s["gone"].as_bool().unwrap(),
                    sinking: !s["sinking"].is_null(),
                    side: 2,
                    aa: false,
                })
            }
            t => panic!("strike target {t:?}"),
        }
    }
    fn island_structs(&self, isl: usize) -> Vec<TgtView> {
        (0..self.w["islands"][isl].as_array().unwrap().len())
            .map(|j| self.target(Target::Struct(isl, j)).unwrap())
            .collect()
    }
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) {
        self.calls.push(json!({ "f": "dropBomb", "a": [v3(p), v3(v)] }));
    }
    fn feed(&mut self, msg: &str) {
        self.calls.push(json!({ "f": "feed", "a": [msg, null] }));
    }
    fn store_mat(&mut self) -> &mut f64 {
        &mut self.mat
    }
    fn deck_ops(&self) -> bool {
        self.w["deck"].as_bool().unwrap()
    }
    fn deck_launch(&mut self, name: &str, what: &str, _jet: &mut StrikeJet) {
        self.calls.push(json!({ "f": "deckLaunch", "a": [name, what] }));
    }
    fn add_unit(&mut self, name: &str) {
        self.calls.push(json!({ "f": "addUnit", "a": [name] }));
    }
}

fn load_jet(j: &Value) -> StrikeJet {
    let name = j["name"].as_str().unwrap().to_string();
    let mut p = Pilot::new(
        create_jet_sim(9.0),
        PilotOpts {
            params: Some(wingman_params("HORNET")),
            side: Some(1),
            name: Some(name.clone()),
            ..Default::default()
        },
    );
    let ai = &j["ai"];
    p.state = State::parse(ai["state"].as_str().unwrap());
    p.state_t = f(&ai["stateT"]);
    p.wp = ai["wp"].as_u64().unwrap() as usize;
    p.needs_lane = ai["needsLane"].as_bool().unwrap();
    p.recovered = ai["recovered"].as_bool().unwrap();
    p.t = f(&ai["t"]);
    p.anchor = pt_of(&ai["anchor"]);
    p.strike = pt_of(&ai["strike"]);
    p.t_.radar = f(&ai["radar"]);
    // (PL.log: its length and its last line)
    let nlog = ai["log"].as_u64().unwrap() as usize;
    p.log = (0..nlog).map(|_| LogLine { t: -1.0, msg: String::new() }).collect();
    if let Some(l) = p.log.last_mut() {
        l.t = f(&ai["logT"]);
        l.msg = ai["msg"].as_str().unwrap().into();
    }
    let s = &j["sim"];
    p.a.pos = a3(&s["pos"]);
    p.a.vel = a3(&s["vel"]);
    let q = &s["q"];
    p.a.q = Quaternion::new(f(&q[0]), f(&q[1]), f(&q[2]), f(&q[3]));
    p.a.fuel = f(&s["fuel"]);
    p.a.dead = match s["dead"].as_str() {
        None => None,
        Some("water") => Some(Dead::Water),
        Some(_) => Some(Dead::Crash),
    };
    p.a.brake_cmd = f(&s["brakeCmd"]);
    let ip = &j["ip"];
    StrikeJet {
        name,
        ai: p,
        hp: f(&j["hp"]),
        hp_max: 4.0,
        r: 4.5,
        tgt: tgt_of(&j["tgt"]).unwrap(),
        why: j["why"].as_str().unwrap().into(),
        phase: Phase::parse(j["phase"].as_str().unwrap()),
        bombs: f(&j["bombs"]),
        aim: a3(&j["aim"]),
        t: f(&j["t"]),
        released: f(&j["released"]),
        ip: if ip.is_null() {
            None
        } else {
            Some(Ip { x: f(&ip["x"]), z: f(&ip["z"]), in_: ip["in"].as_bool().unwrap() })
        },
        dive_t: on(&j["diveT"]),
        off: on(&j["off"]),
        along: on(&j["along"]),
        last_tgt: tgt_of(&j["lastTgt"]),
        rel_t: on(&j["relT"]),
        counted: j["counted"].as_bool().unwrap(),
        dead: j["dead"].as_bool().unwrap(),
        dying: j["dying"].as_bool().unwrap(),
        recovered: j["recovered"].as_bool(),
    }
}
fn jet_json(u: &StrikeJet) -> Value {
    let p = &u.ai;
    let a = &p.a;
    let last = p.log.last();
    json!({
        "name": u.name, "phase": u.phase.as_str(), "tgt": tok(Some(u.tgt)), "why": u.why, "bombs": u.bombs, "aim": v3(u.aim),
        "t": u.t, "released": u.released, "hp": u.hp,
        "ip": u.ip.map(|ip| json!({ "x": ip.x, "z": ip.z, "in": ip.in_ })),
        "diveT": u.dive_t, "off": u.off, "along": u.along, "lastTgt": tok(u.last_tgt), "relT": u.rel_t,
        "counted": u.counted, "dead": u.dead, "dying": u.dying, "recovered": u.recovered,
        "ai": { "state": p.state.as_str(), "stateT": p.state_t, "wp": p.wp, "needsLane": p.needs_lane, "recovered": p.recovered,
            "t": p.t, "anchor": pt(p.anchor), "strike": pt(p.strike), "radar": p.t_.radar, "log": p.log.len(),
            "msg": last.map(|l| l.msg.clone()), "logT": last.map(|l| l.t) },
        "sim": { "pos": v3(a.pos), "vel": v3(a.vel), "q": [a.q.x, a.q.y, a.q.z, a.q.w], "fuel": a.fuel,
            "dead": a.dead.map(|d| d.as_str()), "brakeCmd": a.brake_cmd },
    })
}
fn wing_json(sw: &StrikeWing) -> Value {
    let s = &sw.stats;
    json!({
        "stats": { "sorties": s.sorties, "bombs": s.bombs, "lost": s.lost, "recovered": s.recovered,
            "kills": { "aa": s.kills_aa, "building": s.kills_building, "ship": s.kills_ship }, "dmgShip": s.dmg_ship },
        "turnT": sw.turn_t, "modex": sw.modex, "jets": sw.jets.iter().map(jet_json).collect::<Vec<_>>(),
    })
}
fn load_wing(v: &Value) -> StrikeWing {
    let s = &v["stats"];
    let mut sw = StrikeWing::new();
    sw.stats.sorties = f(&s["sorties"]);
    sw.stats.bombs = f(&s["bombs"]);
    sw.stats.lost = f(&s["lost"]);
    sw.stats.recovered = f(&s["recovered"]);
    sw.stats.kills_aa = f(&s["kills"]["aa"]);
    sw.stats.kills_building = f(&s["kills"]["building"]);
    sw.stats.kills_ship = f(&s["kills"]["ship"]);
    sw.stats.dmg_ship = f(&s["dmgShip"]);
    sw.turn_t = f(&v["turnT"]);
    sw.modex = f(&v["modex"]);
    sw.jets = v["jets"].as_array().unwrap().iter().map(load_jet).collect();
    sw
}
const JET: usize = 1;
fn load_fleet(v: &Value) -> Option<Fleet> {
    if v.is_null() {
        return None;
    }
    let mut fl = Fleet::new(FLEET_TYPES);
    assert_eq!(fl.types[JET].id, "jet");
    fl.n[JET] = f(&v["n"]);
    fl.lost[JET] = f(&v["lost"]);
    fl.bought[JET] = f(&v["bought"]);
    fl.log = (0..v["log"].as_u64().unwrap()).map(|_| FleetLog { e: "", id: String::new(), why: None }).collect();
    if let Some(l) = fl.log.last_mut() {
        l.e = match v["last"]["e"].as_str().unwrap() {
            "take" => "take",
            "give" => "give",
            "lose" => "lose",
            "buy" => "buy",
            e => panic!("fleet log {e}"),
        };
        l.id = v["last"]["id"].as_str().unwrap().into();
    }
    Some(fl)
}
fn fleet_json(fl: &Option<Fleet>) -> Value {
    match fl {
        None => Value::Null,
        Some(fl) => json!({ "n": fl.n[JET], "lost": fl.lost[JET], "bought": fl.bought[JET], "log": fl.log.len(),
            "last": fl.log.last().map(|l| json!({ "e": l.e, "id": l.id })) }),
    }
}

#[test]
fn strike_wing_matches() {
    let g = Golden::load("war/strike.json");
    let mut acc = Acc::new("strike wing: one call from each recorded state", Tol::EXACT);
    let mut ops = std::collections::BTreeMap::<String, usize>::new();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let i = &c["input"];
        let o = &c["output"];
        let op = i["op"].as_str().unwrap();
        *ops.entry(op.to_string()).or_default() += 1;
        let mut sw = load_wing(&i["wing"]);
        let mut fleet = load_fleet(&i["fleet"]);
        let mut w = Stub { w: i["world"].clone(), mat: f(&i["world"]["mat"]), calls: Vec::new() };
        let args = &i["args"];
        let ret = match op {
            "update" => {
                sw.update(f(&args[0]), &mut w, fleet.as_mut());
                Value::Null
            }
            "launch" => {
                json!(sw.launch(tgt_of(&args[0]).unwrap(), args[1].as_str().unwrap(), &mut w, fleet.as_mut()))
            }
            "airborne" => {
                sw.on_airborne(args[0].as_str().unwrap(), &mut w);
                Value::Null
            }
            "cancel" => {
                sw.on_cancel(args[0].as_str().unwrap());
                Value::Null
            }
            "reset" => {
                sw.reset();
                Value::Null
            }
            "out" => json!(sw.out()),
            _ => panic!("op {op}"),
        };
        cmp(&mut acc, &ret, &o["ret"], &format!("{name} ret"));
        cmp(&mut acc, &Value::Array(w.calls.clone()), &o["calls"], &format!("{name} calls"));
        cmp(&mut acc, &wing_json(&sw), &o["wing"], &format!("{name} wing"));
        cmp(&mut acc, &fleet_json(&fleet), &o["fleet"], &format!("{name} fleet"));
        acc.num(w.mat, f(&o["mat"]), || format!("{name} mat"));
        if let Some(full) = o.get("full") {
            let u = sw.jets.last().unwrap();
            let a = &u.ai.a;
            let got = json!({ "eng": a.eng.iter().map(|e| e.n).collect::<Vec<_>>(), "onGround": a.on_ground, "gear": a.gear,
                "flapSel": a.flap_sel, "landX": a.land_x, "catX": a.cat_x, "thr": u.ai.fd.thr, "ti": n(u.ai.fd.ti),
                "name": u.ai.name, "side": u.ai.side });
            cmp(&mut acc, &got, full, &format!("{name} the new jet"));
        }
    }
    println!("ops: {ops:?}");
    assert!(acc.report());
}
