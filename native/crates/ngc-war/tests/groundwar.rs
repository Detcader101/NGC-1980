//! The ground war's glue into the war against the JS: native/golden/war/groundwar.json (tools/golden/war/groundwar.mjs).
//! The ground war (groundsim's state, the proxies, landings, landing craft, the commander's timers and bank, casevac, the
//! feed's throttles, the names given to the war's objects) is loaded from each recorded iteration with the stub war's
//! state, and the iteration's calls made again (the frame, think, the war's rounds and blasts, landings). The Marines'
//! domain and the stub war's calls (W.damage, W.blast, the feed, the score, the sea lanes, chooseLZ, spendable, allow,
//! aliveAA) are on the tape, in order.
#![recursion_limit = "512"]
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::Acc;
use common::groundsim::*;
use common::jsoncmp::cmp;
use common::runaway::{a2, a3, f, on};
use common::squad::jo;
use ngc_core::jsmath::max;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::groundwar::casevac::Flight;
use ngc_war::groundwar::groundsim::*;
use ngc_war::groundwar::groundwar::*;
use ngc_war::runaway::rwworld::{sandbox_height, sandbox_island};
use ngc_war::runaway::squadai::OrdMap;
use serde_json::json;

fn terrain(x: f64, z: f64) -> f64 {
    max(max(sandbox_height(x, z), sandbox_height(x - 900.0, z + 600.0)), sandbox_height(x + 900.0, z - 700.0))
}

// ------------------------------------------------------------------------------------------------- the stub war
struct TWar {
    t: T,
    w: Value,
    islands: Vec<GwIsland>,
}
impl TWar {
    fn new(t: T, w: &Value) -> TWar {
        let islands = w["islands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| GwIsland {
                id: i["id"].as_u64().unwrap(),
                name: i["name"].as_str().unwrap().into(),
                kind: i["kind"].as_str().unwrap().into(),
                owner: i["owner"].as_u64().unwrap() as u8,
                cave: i["cave"].as_bool().unwrap(),
                x: f(&i["x"]),
                z: f(&i["z"]),
                r: f(&i["r"]),
                pad: GwPad { x: f(&i["pad"]["x"]), z: f(&i["pad"]["z"]), h: f(&i["pad"]["h"]), r: f(&i["pad"]["r"]) },
                structs: i["structs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| GwStruct {
                        token: s["token"].as_u64().unwrap(),
                        kind: s["kind"].as_str().unwrap().into(),
                        side: s["side"].as_u64().unwrap() as u8,
                        x: f(&s["x"]),
                        y: f(&s["y"]),
                        z: f(&s["z"]),
                        dead: s["dead"].as_bool().unwrap(),
                        building: s["building"].as_bool().unwrap(),
                    })
                    .collect(),
            })
            .collect();
        TWar { t, w: w.clone(), islands }
    }
    fn call(&self, f: &str, a: Value) -> Value {
        let mut t = self.t.borrow_mut();
        let e = t.next(f);
        t.args(&e, a);
        e["r"].clone()
    }
    fn unit(&mut self, token: u64) -> &mut Value {
        self.w["units"].as_array_mut().unwrap().iter_mut().find(|u| u["token"].as_u64() == Some(token)).unwrap()
    }
}
impl GwWar for TWar {
    fn time(&self) -> f64 {
        f(&self.w["time"])
    }
    fn islands(&self) -> &[GwIsland] {
        &self.islands
    }
    fn units(&self) -> Vec<GwUnit> {
        self.w["units"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| GwUnit {
                token: u["token"].as_u64().unwrap(),
                side: u["side"].as_u64().unwrap() as u8,
                ground: u["ground"].as_bool().unwrap(),
                dims: u["dims"].as_bool().unwrap(),
                p: a3(&u["p"]),
                v: a3(&u["v"]),
                dead: u["dead"].as_bool().unwrap(),
                dying: u["dying"].as_bool().unwrap(),
                r: on(&u["r"]),
            })
            .collect()
    }
    fn player(&self) -> GwPlayer {
        let p = &self.w["player"];
        GwPlayer {
            alive: p["alive"].as_bool().unwrap(),
            in_cave: p["inCave"].as_bool().unwrap(),
            pos: a3(&p["pos"]),
            vel: a3(&p["vel"]),
            landed: p["landed"].as_bool().unwrap(),
            kind: p["kind"].as_str().unwrap().into(),
            heli: true,
            detect: on(&p["detect"]),
            hit_r: on(&p["hitR"]),
        }
    }
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        terrain(x, z)
    }
    fn enemy_mat(&self) -> f64 {
        f(&self.w["emat"])
    }
    fn set_enemy_mat(&mut self, v: f64) {
        self.w["emat"] = json!(v);
    }
    fn spendable(&mut self, side: u8) -> Option<f64> {
        on(&self.call("w.spendable", json!([side])))
    }
    fn allow(&mut self, side: u8, kind: &str) -> bool {
        self.call("w.allow", json!([side, kind])).as_bool().unwrap()
    }
    fn alive_aa(&mut self, isle: usize) -> f64 {
        let id = self.islands[isle].id;
        f(&self.call("w.aliveAA", json!([id])))
    }
    fn enemy_carrier(&self) -> Option<GwCarrier> {
        Some(GwCarrier { p: [1300.0, 0.0, -900.0], yaw: 0.7, afloat: true, sky_up: false })
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> [f64; 2] {
        a2(&self.call("w.nearestWater", json!([x, z])))
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<[f64; 2]> {
        self.call("w.path", json!([x0, z0, x1, z1])).as_array().unwrap().iter().map(a2).collect()
    }
    fn damage_struct(&mut self, isle: usize, k: usize, dmg: f64) {
        self.call("w.damageStruct", json!([isle, k, dmg]));
    }
    fn damage_unit(&mut self, token: u64, dmg: f64) {
        self.call("w.damageUnit", json!([token, dmg]));
    }
    fn hurt_player(&mut self, a: f64, why: &str, at: [f64; 3], dir: [f64; 3], kind: &str) {
        self.call("w.hurtPlayer", json!([a, why, at, dir, kind]));
    }
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, no_ground: bool) {
        self.call("w.blast", json!([x, y, z, r, dmg, side, no_ground]));
    }
    fn feed(&mut self, text: String, kind: &'static str) {
        self.call("w.feed", json!([text, kind]));
    }
    fn add_score(&mut self, n: f64) {
        self.call("w.addScore", json!([n]));
    }
    fn has_rotary(&self) -> bool {
        true
    }
    fn transports(&mut self) -> Vec<GwTransport> {
        self.w["units"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|u| {
                u["transit"].as_bool().unwrap()
                    && (u["kind"] == "ch46" || u["kind"] == "mv22")
                    && !u["target"].is_null()
                    && !u["dying"].as_bool().unwrap()
            })
            .map(|u| GwTransport {
                token: u["token"].as_u64().unwrap(),
                side: u["side"].as_u64().unwrap() as u8,
                kind: u["kind"].as_str().unwrap().into(),
                target: self.islands.iter().position(|i| Some(i.id) == u["target"].as_u64()).unwrap(),
                p: a3(&u["p"]),
                lz: a2(&u["lz"]),
                hot_checked: u["hotChecked"].as_u64().map(|x| x as usize),
            })
            .collect()
    }
    fn set_hot_checked(&mut self, token: u64, n: usize) {
        self.unit(token)["hotChecked"] = json!(n);
    }
    fn set_lz(&mut self, token: u64, lz: Lz) {
        self.unit(token)["lz"] = json!([lz.x, lz.z]);
    }
    fn choose_lz(&mut self, pad: [f64; 3], isle: usize, kind: &str, offs: &[f64]) -> Option<Lz> {
        let r = self.call("w.chooseLZ", json!([pad, isle, kind, offs]));
        Some(Lz { x: f(&r["x"]), y: f(&r["y"]), z: f(&r["z"]), hdg: f(&r["hdg"]) })
    }
    fn carrier(&self) -> Option<([f64; 3], bool)> {
        Some(([600.0, 0.0, -400.0], false))
    }
    fn fate(&self, token: u64) -> (bool, bool) {
        let u = self.w["units"].as_array().unwrap().iter().find(|u| u["token"].as_u64() == Some(token)).unwrap();
        let (st, dy, de) =
            (u["stowed"].as_bool().unwrap(), u["dying"].as_bool().unwrap(), u["dead"].as_bool().unwrap());
        (st, dy || (de && !st))
    }
}

/// The exporter's stick (the rotary module's squad.js stands in): figures go aboard -> queue -> run on a schedule.
#[derive(Debug)]
struct TStick {
    figs: Vec<Fig>,
    t0: f64,
}
impl Stick for TStick {
    fn update(&mut self, _dt: f64, t: f64, _g: &mut dyn FnMut(f64, f64) -> f64, _d: &mut dyn ngc_war::dice::Dice) {
        for (k, f) in self.figs.iter_mut().enumerate() {
            let k = k as f64;
            if f.st == "aboard" && t > self.t0 + k * 0.9 {
                f.st = "queue".into();
            } else if f.st == "queue" && t > self.t0 + k * 0.9 + 1.0 {
                f.st = "run".into();
            }
        }
    }
    fn figs(&self) -> Vec<Fig> {
        self.figs.clone()
    }
    fn take(&mut self, k: usize) {
        self.figs[k].gw = true;
        self.figs[k].st = "gone".into();
    }
    fn trim(&mut self, keep: usize) {
        for f in self.figs.iter_mut().skip(keep) {
            f.st = "gone".into();
            f.gw = true;
        }
    }
    fn kill_all(&mut self) {
        for f in self.figs.iter_mut() {
            if f.st != "gone" {
                f.st = "dead".into();
            }
        }
    }
    fn dispose(&mut self) {}
}

// ------------------------------------------------------------------------------------------------- the ground war's state
fn load_gw(gw: &mut GroundWar, w: &TWar, v: &Value) {
    let isle = |id: &Value| w.islands.iter().position(|i| Some(i.id) == id.as_u64()).unwrap();
    gw.proxies = v["proxies"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let home = isle(&p["home"]);
            let gs_home = gw.sim.islands.iter().position(|i| i.id == w.islands[home].id);
            let b = gs_home.and_then(|g| gw.sim.battles.iter().position(|b| b.isle == g)).unwrap_or(0);
            Proxy {
                id: k as u64 + 1,
                side: p["side"].as_u64().unwrap() as u8,
                p: a3(&p["p"]),
                hp: f(&p["hp"]),
                hp_max: f(&p["hpMax"]),
                r: f(&p["r"]),
                target: isle(&p["target"]),
                landed: p["landed"].as_bool().unwrap(),
                cap_time: f(&p["capTime"]),
                members: p["members"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect(),
                squads: p["squads"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| (b, s[0].as_str().unwrap().to_string(), s[1].as_bool().unwrap()))
                    .collect(),
                wiped: p["wiped"].as_bool().unwrap(),
                captured: p["captured"].as_bool().unwrap(),
                home,
                formed: p["formed"].as_bool().unwrap(),
                holding: p["holding"].as_bool(),
            }
        })
        .collect();
    gw.next_proxy = gw.proxies.len() as u64 + 1;
    gw.landings = v["landings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let i = isle(&l["I"]);
            let gi = gw.sim.islands.iter().position(|x| x.id == w.islands[i].id).unwrap();
            let b = gw.sim.battle(gi);
            let pidx = l["proxy"].as_i64().unwrap();
            Landing {
                transport: l["transport"].as_u64().unwrap(),
                stick: Box::new(TStick {
                    figs: l["figs"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|f0| Fig {
                            st: f0["st"].as_str().unwrap().into(),
                            x: f(&f0["x"]),
                            z: f(&f0["z"]),
                            yaw: f(&f0["yaw"]),
                            gw: f0["gw"].as_bool().unwrap(),
                        })
                        .collect(),
                    t0: f(&l["t0"]),
                }),
                side: l["side"].as_u64().unwrap() as u8,
                isle: i,
                b,
                proxy: if pidx >= 0 { pidx as u64 + 1 } else { 0 },
                units: l["units"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect(),
                n: l["n"].as_u64().unwrap() as usize,
                trimmed: l["trimmed"].as_bool().unwrap(),
                formed: l["formed"].as_bool().unwrap(),
                cur_s: l["curS"].as_str().map(String::from),
            }
        })
        .collect();
    gw.lcacs = v["lcacs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let b = &l["beach"];
            Lcac {
                x: f(&l["x"]),
                z: f(&l["z"]),
                yaw: f(&l["yaw"]),
                v: f(&l["v"]),
                route: l["route"].as_array().unwrap().iter().map(a2).collect(),
                beach: Beach {
                    sc: f(&b["sc"]),
                    a: f(&b["a"]),
                    land: a2(&b["land"]),
                    edge: a2(&b["edge"]),
                    sea: a2(&b["sea"]),
                },
                isle: isle(&l["I"]),
                ty: if l["type"] == "m1a2" { "m1a2" } else { "t90m" },
                phase: ["run", "beach", "ramp", "back", "home"].into_iter().find(|p| l["phase"] == *p).unwrap(),
                t: f(&l["t"]),
                ramp: f(&l["ramp"]),
                lift: f(&l["lift"]),
                prop: f(&l["prop"]),
                i: l["i"].as_u64().unwrap() as usize,
                mbt: l["mbt"].as_u64(),
            }
        })
        .collect();
    gw.hover_t = f(&v["hoverT"]);
    gw.mbt_t = f(&v["mbtT"]);
    gw.player_fired_t = f(&v["playerFiredT"]);
    gw.bank = f(&v["bank"]);
    gw.kills = OrdMap(
        v["kills"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| {
                let t = &k[1];
                (
                    isle(&k[0]),
                    Tally { striders: f(&t["striders"]), kia: f(&t["kia"]), wia: f(&t["wia"]), t: f(&t["t"]) },
                )
            })
            .collect(),
    );
    gw.god_player = v["godPlayer"].as_bool().unwrap();
    gw.lz_t = on(&v["lzT"]);
    gw.idle = OrdMap(v["idle"].as_array().unwrap().iter().map(|e| (e[0].as_u64().unwrap(), f(&e[1]))).collect());
    gw.sid = OrdMap(
        v["sid"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| (e[0].as_u64().unwrap(), e[1].as_str().unwrap().to_string()))
            .collect(),
    );
    gw.sid_n = gw.sid.len() as u64 + 1;
    gw.care_t =
        OrdMap(v["careT"].as_array().unwrap().iter().map(|e| (e[0].as_str().unwrap().to_string(), f(&e[1]))).collect());
    gw.note_t =
        OrdMap(v["noteT"].as_array().unwrap().iter().map(|e| (e[0].as_str().unwrap().to_string(), f(&e[1]))).collect());
    let c = &v["cv"];
    let cv = &mut gw.cv;
    cv.huey.aboard = c["huey"]["aboard"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
    cv.huey.load_t = f(&c["huey"]["loadT"]);
    cv.huey.was_landed = c["huey"]["wasLanded"].as_bool().unwrap();
    let ch46 =
        w.w["units"].as_array().unwrap().iter().find(|u| u["kind"] == "ch46").unwrap()["token"].as_u64().unwrap();
    cv.flights = c["flights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| Flight {
            unit: ch46,
            island: "TEST".into(),
            island_id: x["I"].as_u64().unwrap(),
            aboard: f(&x["aboard"]),
            load_t: f(&x["loadT"]),
            done: x["done"].as_bool().unwrap(),
            home: x["home"].as_bool().unwrap(),
            tick: x["tick"].as_f64(),
        })
        .collect();
    cv.sickbay = f64s(&c["sickbay"]);
    cv.ready = f(&c["ready"]);
    let s = &c["stats"];
    cv.stats.by_huey = f(&s["byHuey"]);
    cv.stats.by_ch46 = f(&s["byCH46"]);
    cv.stats.delivered = f(&s["delivered"]);
    cv.stats.lost_aboard = f(&s["lostAboard"]);
    cv.stats.returned = f(&s["returned"]);
    cv.stats.player_loaded = f(&s["playerLoaded"]);
    gw.ear = a3(&w.w["ear"]);
}
fn gw_json(gw: &GroundWar, w: &TWar) -> Value {
    let iid = |k: usize| w.islands[k].id;
    let proxies: Vec<Value> = gw
        .proxies
        .iter()
        .map(|p| {
            json!({ "side": p.side, "p": p.p, "hp": p.hp, "hpMax": p.hp_max, "r": p.r, "target": iid(p.target), "landed": p.landed,
                "capTime": p.cap_time, "members": p.members, "squads": p.squads.iter().map(|s| json!([s.1, s.2])).collect::<Vec<_>>(),
                "wiped": p.wiped, "captured": p.captured, "home": iid(p.home), "formed": p.formed, "holding": p.holding })
        })
        .collect();
    let landings: Vec<Value> = gw
        .landings
        .iter()
        .map(|l| {
            let pidx = gw.proxies.iter().position(|p| p.id == l.proxy).map_or(-1, |k| k as i64);
            json!({ "transport": l.transport, "side": l.side, "I": iid(l.isle), "n": l.n, "trimmed": l.trimmed, "formed": l.formed,
                "curS": l.cur_s, "units": l.units, "proxy": pidx,
                "figs": l.stick.figs().iter().map(|f| json!({ "st": f.st, "x": f.x, "z": f.z, "yaw": f.yaw, "gw": f.gw })).collect::<Vec<_>>() })
        })
        .collect();
    let lcacs: Vec<Value> = gw
        .lcacs
        .iter()
        .map(|l| {
            json!({ "x": l.x, "z": l.z, "yaw": l.yaw, "v": l.v, "route": l.route,
                "beach": { "sc": l.beach.sc, "a": l.beach.a, "land": l.beach.land, "edge": l.beach.edge, "sea": l.beach.sea },
                "I": iid(l.isle), "type": l.ty, "phase": l.phase, "t": l.t, "ramp": l.ramp, "lift": l.lift, "prop": l.prop, "i": l.i, "mbt": l.mbt })
        })
        .collect();
    let cv = &gw.cv;
    let s = &cv.stats;
    json!({ "proxies": proxies, "landings": landings, "lcacs": lcacs, "hoverT": gw.hover_t, "mbtT": gw.mbt_t,
        "playerFiredT": gw.player_fired_t, "bank": gw.bank,
        "kills": gw.kills.0.iter().map(|(k, t)| json!([iid(*k), { "striders": t.striders, "kia": t.kia, "wia": t.wia, "t": t.t }])).collect::<Vec<_>>(),
        "godPlayer": gw.god_player, "lzT": jo(gw.lz_t),
        "idle": gw.idle.0.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "sid": gw.sid.0.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "careT": gw.care_t.0.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "noteT": gw.note_t.0.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "cv": { "huey": { "aboard": cv.huey.aboard, "loadT": cv.huey.load_t, "wasLanded": cv.huey.was_landed },
            "flights": cv.flights.iter().map(|x| json!({ "I": x.island_id, "aboard": x.aboard, "loadT": x.load_t, "done": x.done,
                "home": x.home, "tick": x.tick })).collect::<Vec<_>>(),
            "sickbay": cv.sickbay, "ready": cv.ready,
            "stats": { "byHuey": s.by_huey, "byCH46": s.by_ch46, "delivered": s.delivered, "lostAboard": s.lost_aboard,
                "returned": s.returned, "playerLoaded": s.player_loaded } } })
}

/// The exporter's stick's schedule (`t0`): the test's scaffolding, not compared.
fn no_t0(v: &Value) -> Value {
    let mut v = v.clone();
    for l in v["landings"].as_array_mut().unwrap() {
        l.as_object_mut().unwrap().remove("t0");
    }
    v
}

#[test]
fn groundwar_matches() {
    let g = Golden::load("war/groundwar.json");
    let consts = g.doc["consts"].clone();
    let mut acc = Acc::new("the ground war's glue (one iteration from each recorded state)", Tol::DEFAULT);
    let (mut frames, mut calls, mut taped, mut t_ai, mut t_care) = (0, 0, 0, 0, 0);
    for c in g.cases() {
        let t: T = Rc::new(RefCell::new(Tape::default()));
        let centres = c["input"]["centres"].as_array().unwrap();
        let isles: Vec<GsIsland> = centres
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let (x, z) = (f(&p[0]), f(&p[1]));
                GsIsland { id: k as u64, x, z, r: 215.0, pad: [x, z + 30.0], cave: false }
            })
            .collect();
        let sim = GroundSim::new(
            Rc::new(terrain),
            isles,
            1980.0,
            Box::new(THost { t: t.clone(), consts: consts.clone() }),
            Some(RichOpt { r: gw_t::RICH_R, max: Some(gw_t::RICH_MAX) }),
            true,
            false,
        );

        let _ = sandbox_island;
        let mut gw = GroundWar::new(sim, [5e4, 5e4, 5e4]);
        for fr in c["output"]["frames"].as_array().unwrap() {
            frames += 1;
            let at = format!("iteration {}", fr["i"]);
            t.borrow_mut().live = false;
            let pre = &fr["pre"];
            let mut w = TWar::new(t.clone(), &pre["w"]);
            load(&mut gw.sim, &pre["gs"], &t);
            load_gw(&mut gw, &w, &pre["gw"]);
            let mut pg = pre["gs"].clone();
            strip_log(&mut pg);
            drop_taped_care(&state_json(&gw.sim), &mut pg);
            cmp(
                &mut acc,
                &json!({ "gs": state_json(&gw.sim), "gw": gw_json(&gw, &w) }),
                &json!({ "gs": pg, "gw": no_t0(&pre["gw"]) }),
                &format!("{at} pre (load)"),
            );
            for (ci, call) in fr["calls"].as_array().unwrap().iter().enumerate() {
                calls += 1;
                let cat = format!("{at} call {ci} {}", call["op"]);
                {
                    let mut tp = t.borrow_mut();
                    tp.e = call["tape"].as_array().unwrap().clone();
                    tp.pos = 0;
                    tp.at = cat.clone();
                    tp.live = true;
                }
                let mut d = Draws(f64s(&call["draws"]), 0);
                let a = &call["args"];
                let r = match call["op"].as_str().unwrap() {
                    "update" => {
                        gw.update(
                            &mut w,
                            f(&a["dt"]),
                            a["peace"].as_bool().unwrap(),
                            f(&a["bakeMs"]).floor() as usize + 1,
                            &mut d,
                        );
                        Value::Null
                    }
                    "think" => {
                        gw.think(&mut w, &mut d);
                        Value::Null
                    }
                    "segHit" => {
                        let mut heard = a["gw"].as_bool().unwrap();
                        let mut to = a3(&a["to"]);
                        let (hit, boom) = gw.seg_hit(
                            a["side"].as_u64().unwrap() as u8,
                            a["kind"].as_str().unwrap(),
                            f(&a["life"]),
                            &mut heard,
                            a3(&a["from"]),
                            &mut to,
                            &mut d,
                        );
                        json!({ "hit": hit, "to": to, "boom": boom, "gwHit": hit && !boom, "gw": heard })
                    }
                    "blast" => {
                        gw.blast(
                            f(&a[0]),
                            f(&a[1]),
                            f(&a[2]),
                            f(&a[3]),
                            f(&a[4]),
                            a[5].as_u64().unwrap() as u8,
                            &mut d,
                        );
                        Value::Null
                    }
                    "landing" => {
                        let kind = a[2].as_str().unwrap();
                        let token =
                            w.w["units"].as_array().unwrap().iter().find(|u| u["kind"] == kind).unwrap()["token"]
                                .as_u64()
                                .unwrap();
                        let (n, x0, z0) = (a[3].as_u64().unwrap() as usize, f(&a[4]), f(&a[5]));
                        let figs = (0..n)
                            .map(|k| Fig {
                                st: "aboard".into(),
                                x: x0 + (k % 4) as f64 * 2.0,
                                z: z0 + (k / 4) as f64 * 2.0,
                                yaw: 3.0,
                                gw: false,
                            })
                            .collect();
                        let isle = w.islands.iter().position(|i| Some(i.id) == a[1].as_u64()).unwrap();
                        gw.landing(
                            &mut w,
                            token,
                            Box::new(TStick { figs, t0: f(&a[6]) }),
                            a[0].as_u64().unwrap() as u8,
                            isle,
                            kind == "ch46",
                        );
                        Value::Null
                    }
                    o => panic!("op {o}"),
                };
                acc.eq(d.1, d.0.len(), || format!("{cat}: dice drawn"));
                cmp(&mut acc, &r, &call["r"], &format!("{cat} answer"));
                let mut tp = t.borrow_mut();
                acc.eq(tp.pos, tp.e.len(), || {
                    format!("{cat}: tape entries used (next: {:?})", tp.e.get(tp.pos).map(|e| e["f"].clone()))
                });
                taped += tp.e.len();
                acc.n += tp.n;
                tp.n = 0;
                if !tp.bad.is_empty() {
                    acc.bad += tp.bad.len();
                    acc.mismatch.append(&mut tp.bad);
                }
            }
            let post = &fr["post"];
            let mut pg = post["gs"].clone();
            strip_log(&mut pg);
            drop_taped_full(&state_json(&gw.sim), &mut pg);
            drop_taped_care(&state_json(&gw.sim), &mut pg);
            let wu = |w: &Value| -> Value {
                json!({ "emat": w["emat"], "units": w["units"].as_array().unwrap().iter().map(|u| json!({ "lz": u["lz"], "hotChecked": u["hotChecked"] })).collect::<Vec<_>>() })
            };
            cmp(
                &mut acc,
                &json!({ "gs": state_json(&gw.sim), "gw": gw_json(&gw, &w), "w": wu(&w.w) }),
                &json!({ "gs": pg, "gw": no_t0(&post["gw"]), "w": wu(&post["w"]) }),
                &format!("{at} post"),
            );
        }
        t_ai += t.borrow().ai;
        t_care += t.borrow().care;
    }
    println!(
        "groundwar: {frames} iterations, {calls} calls, {taped} tape entries replayed; the Marine AI on the infantry port: {t_ai} of its calls checked; field care on the infantry port: {t_care} steps checked"
    );
    assert!(acc.report());
}
