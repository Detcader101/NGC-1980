//! deckops.js against the JS: native/golden/naval/deckops.json (exporter tools/golden/naval/deckops.mjs). Random
//! scripts on the launch queue with stand-in aircraft (the catapult going from tension to the stroke to airborne
//! between frames), the callers' callbacks replayed with their answers and checked in order, obstacles, recoveries,
//! the deck lost; the queue's whole state after every operation. Only + - * / and atan2 / sin / cos of headings.
//! `cargo test -p ngc-naval --test deckops -- --nocapture`

mod common;
use common::*;
use ngc_golden::{Acc, Golden, Tol, Value, f64s};
use ngc_naval::deckops::*;

/// The callers' callbacks: attach answers from the recording, every call logged as the exporter logs it.
struct Hooks<'a> {
    want: &'a [Value],
    log: Vec<Value>,
    now: f64,
}
impl DeckHooks for Hooks<'_> {
    fn attach(&mut self, e: &mut Entry) -> bool {
        let k = self.log.len();
        let ok = self
            .want
            .get(k)
            .filter(|c| c[0] == "attach" && c[1].as_u64() == Some(e.id))
            .and_then(|c| c[2].as_bool())
            .unwrap_or(false);
        self.log.push(serde_json::json!(["attach", e.id, ok]));
        if ok {
            e.a.cat = Some("tension".into());
        }
        ok
    }
    fn on_airborne(&mut self, e: &Entry) {
        self.log.push(serde_json::json!(["onAirborne", e.id]));
    }
    fn on_cancel(&mut self, e: &Entry, why: &str) {
        self.log.push(serde_json::json!(["onCancel", e.id, why]));
    }
    fn on_spot(&mut self, e: &Entry) {
        self.log.push(serde_json::json!(["onSpot", e.id]));
    }
    fn on_unspot(&mut self, e: &Entry) {
        self.log.push(serde_json::json!(["onUnspot", e.id]));
    }
    fn feed(&mut self, msg: &str) {
        self.log.push(serde_json::json!(["feed", msg]));
    }
    fn now(&self) -> f64 {
        self.now
    }
}

fn cmp_state(acc: &mut Acc, d: &DeckOps, w: &Value, at: &str) {
    let es = w["entries"].as_array().unwrap();
    acc.eq(
        d.entries.iter().map(|e| e.id).collect::<Vec<_>>(),
        es.iter().map(|e| e["id"].as_u64().unwrap()).collect::<Vec<_>>(),
        || format!("{at}.entries"),
    );
    for (e, x) in d.entries.iter().zip(es) {
        let at = format!("{at}.e{}", e.id);
        acc.eq(e.state.name(), x["state"].as_str().unwrap(), || format!("{at}.state"));
        for (k, g) in [("seq", e.seq), ("prio", e.prio), ("t", e.t), ("s", e.s), ("asked", e.asked)] {
            acc.val(g, &x[k], || format!("{at}.{k}"));
        }
        acc.eq(e.spot_i as i64, x["spotI"].as_i64().unwrap(), || format!("{at}.spotI"));
        acc.eq(e.k as u64, x["k"].as_u64().unwrap(), || format!("{at}.k"));
        let path: Vec<[f64; 2]> = x["path"].as_array().unwrap().iter().map(|p| [num(&p[0]), num(&p[1])]).collect();
        acc.eq(e.path.clone(), path, || format!("{at}.path"));
        if !x["hdgEnd"].is_null() {
            acc.val(e.hdg_end, &x["hdgEnd"], || format!("{at}.hdgEnd"));
        }
        acc.eq(e.why.as_str(), x["why"].as_str().unwrap(), || format!("{at}.why"));
        acc.eq(e.skip, x["skip"].as_bool().unwrap(), || format!("{at}.skip"));
        let a = &x["A"];
        acc.eq(e.a.cat.clone(), a["cat"].as_str().map(String::from), || format!("{at}.A.cat"));
        acc.eq(e.a.sweep_mode.clone(), a["sweepMode"].as_str().map(String::from), || format!("{at}.A.sweepMode"));
        acc.eq(e.a.tow.is_some(), !a["tow"].is_null(), || format!("{at}.A.tow?"));
        if let Some(t) = e.a.tow {
            for (k, g) in [("lx", t.lx), ("lz", t.lz), ("hdg", t.hdg), ("v", t.v)] {
                acc.val(g, &a["tow"][k], || format!("{at}.A.tow.{k}"));
            }
        }
    }
    let log = w["log"].as_array().unwrap();
    acc.eq(d.log.len(), log.len(), || format!("{at}.log.len"));
    for (l, x) in d.log.iter().zip(log) {
        acc.eq(l.name.as_str(), x["name"].as_str().unwrap(), || format!("{at}.log.name"));
        acc.val(l.t, &x["t"], || format!("{at}.log.t"));
        acc.val(l.wait, &x["wait"], || format!("{at}.log.wait"));
    }
    for (k, g) in [("jbd", d.jbd), ("catGap", d.cat_gap), ("seq", d.seq)] {
        acc.val(g, &w[k], || format!("{at}.{k}"));
    }
    acc.eq(d.why.as_str(), w["why"].as_str().unwrap(), || format!("{at}.why"));
    acc.eq(d.landing, w["landing"].as_bool().unwrap(), || format!("{at}.landing"));
    let s = &w["stats"];
    acc.eq(
        (d.stats.launched as u64, d.stats.cancelled as u64),
        (s["launched"].as_u64().unwrap(), s["cancelled"].as_u64().unwrap()),
        || format!("{at}.stats"),
    );
    acc.val(d.stats.max_wait, &s["maxWait"], || format!("{at}.stats.maxWait"));
    for (i, (p, x)) in d.directors.iter().zip(w["directors"].as_array().unwrap()).enumerate() {
        for (k, g) in [("lx", p.lx), ("lz", p.lz), ("yaw", p.yaw)] {
            acc.val(g, &x[k], || format!("{at}.dir{i}.{k}"));
        }
        acc.eq(
            (p.mode, p.on, p.walking),
            (x["mode"].as_str().unwrap(), x["on"].as_bool().unwrap(), x["walking"].as_bool()),
            || format!("{at}.dir{i}.flags"),
        );
    }
    acc.eq(d.cat_free_now(), w["catFreeNow"].as_bool().unwrap(), || format!("{at}.catFreeNow"));
    acc.eq(d.deck_clear(), w["deckClear"].as_str().unwrap().to_string(), || format!("{at}.deckClear"));
}

#[test]
fn deckops_scripts() {
    let g = Golden::load("naval/deckops.json");
    let t = &g.case("tune")["output"];
    let mut acc = Acc::new(
        "deckops: the queue's whole state after every operation, the callbacks in order (Tol::DEFAULT)",
        Tol::DEFAULT,
    );
    acc.val(DECK_OPS.taxi_v, &t["TAXI_V"], || "TAXI_V".into());
    acc.val(DECK_OPS.jet_r, &t["JET_R"], || "JET_R".into());
    acc.val(DECK_OPS.hold.hdg, &t["HOLD"]["hdg"], || "HOLD.hdg".into());
    acc.val(DECK_OPS.cat_lane.z0, &t["CAT_LANE"]["z0"], || "CAT_LANE.z0".into());
    let mut ops = 0;
    for c in g.cases().filter(|c| c["name"] != "tune") {
        let name = c["name"].as_str().unwrap();
        let mut d = DeckOps::new();
        let mut now = 0.0;
        for (i, op) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{i}");
            let calls = op["calls"].as_array().unwrap();
            let mut h = Hooks { want: calls, log: Vec::new(), now };
            match op["op"].as_str().unwrap() {
                "request" => {
                    let r = Request {
                        id: op["id"].as_u64().unwrap(),
                        name: op["name"].as_str().unwrap().into(),
                        player: op["player"].as_bool().unwrap(),
                        kind: op["kind"].as_str().unwrap().into(),
                        prio: opt(&op["prio"]),
                        a: DeckAircraft {
                            tow: None,
                            cat: None,
                            sweep_mode: if op["sweep"].as_bool().unwrap() { Some("auto".into()) } else { None },
                        },
                    };
                    d.request(r, &mut h);
                }
                "quick" => acc.eq(d.quick(op["id"].as_u64().unwrap(), &mut h), op["out"].as_bool().unwrap(), || {
                    format!("{at}.quick")
                }),
                "bump" => acc.eq(d.bump(op["id"].as_u64().unwrap(), &mut h), op["out"].as_bool().unwrap(), || {
                    format!("{at}.bump")
                }),
                "cancel" => d.cancel(op["id"].as_u64().unwrap(), op["why"].as_str().unwrap_or(""), &mut h),
                "reset" => d.reset(),
                "query" => {
                    for q in op["q"].as_array().unwrap() {
                        let (lx, lz) = (num(&q[0]), num(&q[1]));
                        let ca = d.crew_avoid(lx, lz);
                        acc.eq(ca.is_some(), !q[2].is_null(), || format!("{at}.crewAvoid({lx}, {lz})?"));
                        if let Some(v) = ca {
                            let w = f64s(&q[2]);
                            acc.num(v[0], w[0], || format!("{at}.crewAvoid.x"));
                            acc.num(v[1], w[1], || format!("{at}.crewAvoid.z"));
                        }
                        acc.eq(d.is_director(lx, lz), q[3].as_bool().unwrap(), || {
                            format!("{at}.isDirector({lx}, {lz})")
                        });
                    }
                    for s in op["status"].as_array().unwrap() {
                        let id = s[0].as_u64().unwrap();
                        acc.eq(d.status(id), s[1].as_str().unwrap().to_string(), || format!("{at}.status({id})"));
                        acc.eq(d.place(id) as u64, s[2].as_u64().unwrap(), || format!("{at}.place({id})"));
                    }
                }
                "update" => {
                    for cc in op["cats"].as_array().unwrap() {
                        let id = cc[0].as_u64().unwrap();
                        let e = d.entries.iter_mut().find(|e| e.id == id).unwrap();
                        e.a.cat = cc[1].as_str().map(String::from);
                    }
                    now = num(&op["now"]);
                    h.now = now;
                    let obs: Vec<Obstacle> = op["obstacles"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|o| Obstacle {
                            lx: num(&o["lx"]),
                            lz: num(&o["lz"]),
                            r: num(&o["r"]),
                            why: o["why"].as_str().map(String::from),
                        })
                        .collect();
                    d.update(num(&op["dt"]), op["ship"].as_bool(), &obs, op["landing"].as_bool().unwrap(), &mut h);
                }
                o => panic!("op {o}"),
            }
            acc.eq(h.log.clone(), calls.clone(), || format!("{at}.calls"));
            cmp_state(&mut acc, &d, &op["state"], &at);
            ops += 1;
        }
    }
    println!("deckops: {ops} operations");
    assert!(acc.report());
}
