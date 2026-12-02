//! The ground war inside a real war's step (tools/golden/war/update.mjs, seventh pass): its state as the exporter's
//! `groundOf` records it (groundsim's as gen/gsstate.mjs does, groundwar.js's proxies by their id in `W.units`, the
//! islands by index), and a landing's stick (the rotary module's squad.js figures) on the Marines' tape.

use std::cell::Cell;
use std::rc::Rc;

use super::groundsim::*;
use super::runaway::{a2, a3, f, on};
use super::squad::jo;
use ngc_golden::{Value, f64s};
use ngc_war::groundwar::casevac::Flight;
use ngc_war::groundwar::groundsim::*;
use ngc_war::groundwar::groundwar::*;
use ngc_war::groundwar::onwar::struct_token;
use ngc_war::runaway::squadai::OrdMap;
use serde_json::json;

/// A landing's stick: the rotary module's figures, stepped by the ground war (`Q.update`: on the Marines' tape with
/// the figures it left and its dice); taken, trimmed and killed by the port.
#[derive(Debug)]
pub struct WStick {
    pub figs: Vec<Fig>,
    pub uid: u64,
    pub t: T,
    /// the step's dice cursor (the stick's own dice are the rotary module's: skipped)
    pub cur: Rc<Cell<usize>>,
}
pub fn figs_of(v: &Value) -> Vec<Fig> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|f0| Fig {
            st: f0["st"].as_str().unwrap().into(),
            x: f(&f0["x"]),
            z: f(&f0["z"]),
            yaw: f(&f0["yaw"]),
            gw: f0["gw"].as_bool().unwrap(),
        })
        .collect()
}
pub fn figs_json(figs: &[Fig]) -> Value {
    json!(figs.iter().map(|f| json!({ "st": f.st, "x": f.x, "z": f.z, "yaw": f.yaw, "gw": f.gw })).collect::<Vec<_>>())
}
impl Stick for WStick {
    fn update(&mut self, dt: f64, tt: f64, _g: &mut dyn FnMut(f64, f64) -> f64, _d: &mut dyn ngc_war::dice::Dice) {
        let mut t = self.t.borrow_mut();
        let e = t.next("stick.update");
        t.args(&e, json!([self.uid, dt, tt]));
        // (the figures the port took off are the ones the JS's stick shows taken)
        let gw: Vec<bool> = self.figs.iter().map(|f| f.gw).collect();
        self.figs = figs_of(&e["s"]);
        t.n += gw.len();
        if gw != self.figs.iter().map(|f| f.gw).collect::<Vec<_>>() {
            let at = t.at.clone();
            t.bad.push(format!("{at}: the stick's figures taken by the port {gw:?}, by the JS {:?}", self.figs));
        }
        let (a, b) = (e["d"][0].as_u64().unwrap() as usize, e["d"][1].as_u64().unwrap() as usize);
        if self.cur.get() != a {
            let at = t.at.clone();
            t.bad.push(format!("{at}: the stick's update at die {} (the JS at {a})", self.cur.get()));
        }
        self.cur.set(b);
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

/// groundwar.js's own state (the exporter's `groundOf(W).gw`) into the port's ground war: `units` are the war's
/// units as the step starts (a Sea Knight's flight names its unit by id).
pub fn load_ground(
    gw: &mut GroundWar,
    v: &Value,
    isles: &[(String, u64)],
    t: &T,
    cur: &Rc<Cell<usize>>,
    people: Option<&Rc<std::cell::RefCell<ngc_war::squad::SquadPool>>>,
) {
    let gs_isle = |gw: &mut GroundWar, id: u64| gw.sim.islands.iter().position(|i| i.id == id).unwrap();
    gw.proxies = v["proxies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let home = p["home"].as_u64().unwrap() as usize;
            let k = gs_isle(gw, home as u64);
            let b = gw.sim.battles.iter().position(|b| b.isle == k).unwrap_or(0);
            Proxy {
                id: p["id"].as_u64().unwrap(),
                side: p["side"].as_u64().unwrap() as u8,
                p: a3(&p["p"]),
                hp: f(&p["hp"]),
                hp_max: f(&p["hpMax"]),
                r: f(&p["r"]),
                target: p["target"].as_u64().unwrap() as usize,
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
    gw.landings = v["landings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let i = l["I"].as_u64().unwrap() as usize;
            let k = gs_isle(gw, i as u64);
            let b = gw.sim.battle(k);
            let uid = l["transport"].as_u64().unwrap();
            Landing {
                transport: uid,
                stick: match (people, l["q"].as_u64()) {
                    // (ninth pass) the rotary module's squad on the port's squad.rs, checked against the tape
                    (Some(p), Some(q)) => Box::new(CStick {
                        inner: ngc_war::squad::PoolStick { pool: p.clone(), q },
                        uid,
                        t: t.clone(),
                        cur: cur.clone(),
                    }),
                    _ => Box::new(WStick { figs: figs_of(&l["figs"]), uid, t: t.clone(), cur: cur.clone() }),
                },
                side: l["side"].as_u64().unwrap() as u8,
                isle: i,
                b,
                proxy: l["proxy"].as_u64().unwrap(),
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
                isle: l["I"].as_u64().unwrap() as usize,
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
                    k[0].as_u64().unwrap() as usize,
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
    cv.flights = c["flights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            let i = x["I"].as_u64().unwrap();
            Flight {
                unit: x["u"].as_u64().unwrap(),
                island: isles.iter().find(|(_, id)| *id == i).unwrap().0.clone(),
                island_id: i,
                aboard: f(&x["aboard"]),
                load_t: f(&x["loadT"]),
                done: x["done"].as_bool().unwrap(),
                home: x["home"].as_bool().unwrap(),
                tick: x["tick"].as_f64(),
            }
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
    cv.feed.clear();
}

/// The port's ground war in the exporter's `groundOf(W).gw` shape.
pub fn ground_json(gw: &GroundWar) -> Value {
    let proxies: Vec<Value> = gw
        .proxies
        .iter()
        .map(|p| {
            json!({ "id": p.id, "side": p.side, "p": p.p, "hp": p.hp, "hpMax": p.hp_max, "r": p.r, "target": p.target, "landed": p.landed,
                "capTime": p.cap_time, "members": p.members, "squads": p.squads.iter().map(|s| json!([s.1, s.2])).collect::<Vec<_>>(),
                "wiped": p.wiped, "captured": p.captured, "home": p.home, "formed": p.formed, "holding": p.holding })
        })
        .collect();
    let landings: Vec<Value> = gw
        .landings
        .iter()
        .map(|l| {
            json!({ "transport": l.transport, "side": l.side, "I": l.isle, "n": l.n, "trimmed": l.trimmed, "formed": l.formed,
                "curS": l.cur_s, "units": l.units, "proxy": l.proxy, "figs": figs_json(&l.stick.figs()) })
        })
        .collect();
    let lcacs: Vec<Value> = gw
        .lcacs
        .iter()
        .map(|l| {
            json!({ "x": l.x, "z": l.z, "yaw": l.yaw, "v": l.v, "route": l.route,
                "beach": { "sc": l.beach.sc, "a": l.beach.a, "land": l.beach.land, "edge": l.beach.edge, "sea": l.beach.sea },
                "I": l.isle, "type": l.ty, "phase": l.phase, "t": l.t, "ramp": l.ramp, "lift": l.lift, "prop": l.prop, "i": l.i, "mbt": l.mbt })
        })
        .collect();
    let cv = &gw.cv;
    let s = &cv.stats;
    json!({ "proxies": proxies, "landings": landings, "lcacs": lcacs, "hoverT": gw.hover_t, "mbtT": gw.mbt_t,
        "playerFiredT": gw.player_fired_t, "bank": gw.bank,
        "kills": gw.kills.0.iter().map(|(k, t)| json!([k, { "striders": t.striders, "kia": t.kia, "wia": t.wia, "t": t.t }])).collect::<Vec<_>>(),
        "godPlayer": gw.god_player, "lzT": jo(gw.lz_t),
        "idle": gw.idle.0.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "sid": gw.sid.0.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "careT": gw.care_t.0.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "noteT": gw.note_t.0.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "cv": { "huey": { "aboard": cv.huey.aboard, "loadT": cv.huey.load_t, "wasLanded": cv.huey.was_landed },
            "flights": cv.flights.iter().map(|x| json!({ "u": x.unit, "I": x.island_id, "aboard": x.aboard, "loadT": x.load_t, "done": x.done,
                "home": x.home, "tick": x.tick })).collect::<Vec<_>>(),
            "sickbay": cv.sickbay, "ready": cv.ready,
            "stats": { "byHuey": s.by_huey, "byCH46": s.by_ch46, "delivered": s.delivered, "lostAboard": s.lost_aboard,
                "returned": s.returned, "playerLoaded": s.player_loaded } } })
}

/// (a structure's token, as the exporter writes it)
pub fn stok(isle: usize, k: usize) -> u64 {
    struct_token(isle, k)
}

/// (ninth pass) A landing's stick on the port's squad.rs (the rotary module's squad by its handle, `PoolStick`),
/// checked against the Marines' tape: each `Q.update` is the next `stick.update` entry (the JS's arguments), its dice
/// drawn by the port at the JS's cursor, the figures it leaves compared with the JS's.
#[derive(Debug)]
pub struct CStick {
    pub inner: ngc_war::squad::PoolStick,
    pub uid: u64,
    pub t: T,
    pub cur: Rc<Cell<usize>>,
}
impl Stick for CStick {
    fn update(&mut self, dt: f64, tt: f64, g: &mut dyn FnMut(f64, f64) -> f64, d: &mut dyn ngc_war::dice::Dice) {
        let e = {
            let mut t = self.t.borrow_mut();
            let e = t.next("stick.update");
            t.args(&e, json!([self.uid, dt, tt]));
            e
        };
        let (a, b) = (e["d"][0].as_u64().unwrap() as usize, e["d"][1].as_u64().unwrap() as usize);
        if self.cur.get() != a {
            let mut t = self.t.borrow_mut();
            let at = t.at.clone();
            t.bad.push(format!("{at}: the stick's update at die {} (the JS at {a})", self.cur.get()));
        }
        self.inner.update(dt, tt, g, d);
        let mut t = self.t.borrow_mut();
        if self.cur.get() != b {
            let at = t.at.clone();
            t.bad.push(format!("{at}: the stick's update left the dice at {} (the JS at {b})", self.cur.get()));
        }
        t.res(&e, "s", figs_json(&self.inner.figs()));
        t.checked += 1;
    }
    fn figs(&self) -> Vec<Fig> {
        self.inner.figs()
    }
    fn take(&mut self, k: usize) {
        self.inner.take(k)
    }
    fn trim(&mut self, keep: usize) {
        self.inner.trim(keep)
    }
    fn kill_all(&mut self) {
        self.inner.kill_all()
    }
    fn dispose(&mut self) {
        self.inner.dispose()
    }
}
