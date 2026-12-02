//! The squad AI's state as the exporters write it (tools/golden/war/gen/rwstate.mjs aiSt / takenSt): contacts shared
//! between a squad's picture and its members' (each distinct object numbered), orders, cover picks, sounds, cover spots
//! claimed. Shared by the sandbox and ground-war replays.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::jsoncmp::n;
use super::runaway::{a2, a3, f, on};
use ngc_core::rng::Mulberry32;
use ngc_golden::Value;
use ngc_war::runaway::rwworld::{Prepared, Taken};
use ngc_war::runaway::squadai::{
    CoverPick, Flank, Know, KnowId, KnowRef, MemberAi, OrdMap, Order, OrderType, Sound, Squad, SquadAi, TKind,
};
use serde_json::json;

pub fn leak(s: &str) -> &'static str {
    // the sandbox keeps state names and weapon names as static strings
    Box::leak(s.to_string().into_boxed_str())
}
pub fn st_str(s: &str) -> &'static str {
    const NAMES: [&str; 32] = [
        "idle",
        "dead",
        "freeze",
        "advance",
        "hold",
        "regroup",
        "on objective",
        "withdraw",
        "cover withdrawal",
        "push in (no shot)",
        "stand-off (AT)",
        "overwatch",
        "assault",
        "flanking",
        "flank: engage",
        "defend",
        "bound",
        "cover / suppress",
        "suppressed",
        "contact",
        "flank",
        "retreat",
        "xm7",
        "coil",
        "coilgun",
        "coax",
        "mbtgun",
        "mbtmg",
        "rifle",
        "mg",
        "law",
        "tankgun",
    ];
    NAMES.iter().find(|x| **x == s).copied().unwrap_or_else(|| leak(s))
}
pub fn kid(v: &Value) -> KnowId {
    match v {
        Value::String(s) => KnowId::Snd(s.clone()),
        _ => KnowId::Id(v.as_u64().unwrap()),
    }
}
pub fn kid_json(k: &KnowId) -> Value {
    match k {
        KnowId::Id(n) => json!(n),
        KnowId::Snd(s) => json!(s),
    }
}
pub fn o2(v: &Value) -> Option<[f64; 2]> {
    if v.is_null() { None } else { Some(a2(v)) }
}
pub fn j2(v: Option<[f64; 2]>) -> Value {
    v.map_or(Value::Null, |a| json!(a))
}
pub fn jo(v: Option<f64>) -> Value {
    v.map_or(Value::Null, |a| json!(a))
}
pub fn inf(v: &Value) -> f64 {
    if v.is_null() { f64::INFINITY } else { f(v) }
}
pub fn jinf(v: f64) -> Value {
    if v == f64::INFINITY { Value::Null } else { json!(v) }
}

pub fn order_of(o: &Value) -> Order {
    Order {
        ty: match o["type"].as_str().unwrap() {
            "take" => OrderType::Take,
            "defend" => OrderType::Defend,
            "patrol" => OrderType::Patrol,
            "retreat" => OrderType::Retreat,
            _ => OrderType::Hold,
        },
        x: on(&o["x"]),
        z: on(&o["z"]),
        r: on(&o["r"]),
        points: o["points"].as_array().map_or(Vec::new(), |p| p.iter().map(a2).collect()),
    }
}
pub fn order_json(o: &Order) -> Value {
    let mut m = serde_json::Map::new();
    m.insert(
        "type".into(),
        json!(match o.ty {
            OrderType::Take => "take",
            OrderType::Defend => "defend",
            OrderType::Patrol => "patrol",
            OrderType::Retreat => "retreat",
            OrderType::Hold => "hold",
        }),
    );
    for (k, v) in [("x", o.x), ("z", o.z), ("r", o.r)] {
        if let Some(v) = v {
            m.insert(k.into(), json!(v));
        }
    }
    if !o.points.is_empty() {
        m.insert("points".into(), json!(o.points));
    }
    Value::Object(m)
}

pub fn know_of(k: &Value) -> Know {
    Know {
        id: kid(&k["id"]),
        x: f(&k["x"]),
        y: on(&k["y"]),
        z: f(&k["z"]),
        vx: f(&k["vx"]),
        vz: f(&k["vz"]),
        h: f(&k["h"]),
        kind: TKind::parse(k["kind"].as_str().unwrap()),
        t: f(&k["t"]),
        conf: f(&k["conf"]),
        err: f(&k["err"]),
        seen: k["seen"].as_bool().unwrap(),
        heard: k["heard"].as_bool().unwrap(),
        by: k["by"].as_u64().unwrap(),
        firing: on(&k["firing"]),
        px: on(&k["px"]),
        pz: on(&k["pz"]),
    }
}
pub fn know_json(k: &Know) -> Value {
    json!({ "id": kid_json(&k.id), "x": k.x, "y": jo(k.y), "z": k.z, "vx": k.vx, "vz": k.vz, "h": k.h, "kind": k.kind.name(),
        "t": k.t, "conf": k.conf, "err": k.err, "seen": k.seen, "heard": k.heard, "by": k.by, "firing": jo(k.firing),
        "px": jo(k.px), "pz": jo(k.pz) })
}

pub fn cover_of(c: &Value) -> Option<CoverPick> {
    if c.is_null() {
        return None;
    }
    Some(CoverPick {
        x: f(&c["x"]),
        z: f(&c["z"]),
        y: f(&c["y"]),
        h: f(&c["h"]),
        nx: f(&c["nx"]),
        nz: f(&c["nz"]),
        terrain: c["terrain"].as_bool().unwrap_or(false),
        spot: if c["spot"].is_null() {
            None
        } else {
            Some((c["spot"][0].as_u64().unwrap() as usize, c["spot"][1].as_u64().unwrap() as usize))
        },
    })
}
pub fn cover_json(c: &Option<CoverPick>) -> Value {
    match c {
        None => Value::Null,
        Some(c) if c.terrain => {
            json!({ "x": c.x, "z": c.z, "y": c.y, "h": c.h, "nx": c.nx, "nz": c.nz, "terrain": true })
        }
        Some(c) => {
            let s = c.spot.unwrap();
            json!({ "x": c.x, "z": c.z, "y": c.y, "h": c.h, "nx": c.nx, "nz": c.nz, "spot": [s.0, s.1] })
        }
    }
}

/// A target's / sound's id as the JSON has it (a number or a string key).
pub fn kid_opt(v: &Value) -> Option<KnowId> {
    if v.is_null() { None } else { Some(kid(v)) }
}

/// The cover spots claimed (`takenSt`: [obstacle, spot, by, until]) set on a prepared world (the others cleared).
pub fn taken_load(prep: &Prepared, list: &Value) {
    for o in prep.obstacles.iter() {
        for c in &o.cover {
            c.taken.set(Taken::None);
            c.taken_t.set(None);
        }
    }
    for t in list.as_array().unwrap() {
        let c = &prep.obstacles[t[0].as_u64().unwrap() as usize].cover[t[1].as_u64().unwrap() as usize];
        c.taken.set(match &t[2] {
            Value::String(_) => Taken::Tf,
            v => Taken::Id(v.as_u64().unwrap()),
        });
        c.taken_t.set(on(&t[3]));
    }
}
/// `takenSt(world)`.
pub fn taken_json(prep: &Prepared) -> Value {
    let mut taken = Vec::new();
    for (i, o) in prep.obstacles.iter().enumerate() {
        for (k, c) in o.cover.iter().enumerate() {
            match c.taken.get() {
                Taken::None => {}
                Taken::Tf => taken.push(json!([i, k, "tf", jo(c.taken_t.get())])),
                Taken::Id(id) => taken.push(json!([i, k, id, jo(c.taken_t.get())])),
            }
        }
    }
    Value::Array(taken)
}

/// Loads `aiSt(AI, world)` into a squad AI (its log is cleared: the replays compare the lines a step adds).
pub fn ai_load(ai: &mut SquadAi, a: &Value) {
    ai.time = f(&a["time"]);
    ai.r = Mulberry32::new(a["r"].as_u64().unwrap() as u32);
    ai.log.clear();
    ai.sounds = a["sounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| Sound {
            x: f(&x["x"]),
            y: f(&x["y"]),
            z: f(&x["z"]),
            loud: f(&x["loud"]),
            side: x["side"].as_u64().unwrap() as u8,
            kind: x["kind"].as_str().unwrap().into(),
            src: kid_opt(&x["src"]),
            t: f(&x["t"]),
        })
        .collect();
    let objs: Vec<KnowRef> = a["objs"].as_array().unwrap().iter().map(|k| Rc::new(RefCell::new(know_of(k)))).collect();
    let refmap = |v: &Value| -> OrdMap<KnowId, KnowRef> {
        OrdMap(
            v.as_array().unwrap().iter().map(|e| (kid(&e[0]), objs[e[1].as_u64().unwrap() as usize].clone())).collect(),
        )
    };
    ai.squads = a["squads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| Squad {
            id: q["id"].as_str().unwrap().into(),
            side: q["side"].as_u64().unwrap() as u8,
            members: q["members"].as_array().unwrap().iter().map(|m| m.as_u64().unwrap()).collect(),
            order: order_of(&q["order"]),
            state: st_str(q["state"].as_str().unwrap()),
            state_t: f(&q["stateT"]),
            know: refmap(&q["know"]),
            think_t: f(&q["thinkT"]),
            bound_t: f(&q["boundT"]),
            team: f(&q["team"]),
            link_down: f(&q["linkDown"]),
            freeze: f(&q["freeze"]),
            leader: q["leader"].as_u64(),
            volley0: f(&q["volley0"]),
            flank: if q["flank"].is_null() {
                None
            } else {
                Some(Flank { x: f(&q["flank"]["x"]), z: f(&q["flank"]["z"]), t: f(&q["flank"]["t"]) })
            },
            rally: o2(&q["rally"]),
            ratio: f(&q["ratio"]),
            contact_t: f(&q["contactT"]),
            last_enemy_count: f(&q["lastEnemyCount"]),
            note: q["note"].as_str().unwrap().into(),
            patrol_i: q["patrolI"].as_u64().unwrap() as usize,
            hold_until: on(&q["holdUntil"]),
            leader_now: q["leaderNow"].as_u64(),
            cx: on(&q["cx"]),
            cz: on(&q["cz"]),
            threat: o2(&q["threat"]),
            regroup_t: on(&q["regroupT"]),
            fight_t: on(&q["fightT"]),
            scan_base: on(&q["scanBase"]),
        })
        .collect();
    ai.ai = HashMap::new();
    for m in a["members"].as_array().unwrap() {
        let id = m["id"].as_u64().unwrap();
        let mut x = MemberAi::new(m["team"].as_u64().unwrap() as usize);
        x.mv = o2(&m["move"]);
        x.run = m["run"].as_bool().unwrap();
        x.crouch = f(&m["crouch"]);
        x.face = on(&m["face"]);
        x.aim = if m["aim"].is_null() { None } else { Some(a3(&m["aim"])) };
        x.aim_id = kid_opt(&m["aimId"]);
        x.fire = m["fire"].as_bool().unwrap();
        x.state = st_str(m["state"].as_str().unwrap());
        x.note = m["note"].as_str().unwrap().into();
        x.supp = f(&m["supp"]);
        x.dest = o2(&m["dest"]);
        x.cover = cover_of(&m["cover"]);
        x.own = refmap(&m["own"]);
        x.spot = OrdMap(m["spot"].as_array().unwrap().iter().map(|e| (kid(&e[0]), f(&e[1]))).collect());
        x.look_acc = on(&m["lookAcc"]);
        x.look = on(&m["look"]);
        x.flanker = m["flanker"].as_bool().unwrap();
        x.bound_i = on(&m["boundI"]);
        x.open_dest = o2(&m["openDest"]);
        x.vdest = o2(&m["vdest"]);
        x.vdest_t = on(&m["vdestT"]);
        x.was_at = m["wasAT"].as_bool().unwrap();
        x.last_fire_t = on(&m["lastFireT"]);
        x.ring = o2(&m["ring"]);
        x.ring_t = on(&m["ringT"]);
        x.cover_t = on(&m["coverT"]);
        x.prev_state = m["prevState"].as_str().map(st_str);
        x.state_t0 = on(&m["stateT0"]).unwrap_or(f64::NAN);
        ai.ai.insert(id, x);
    }
}

/// `aiSt(AI, world)` of a squad AI (without `logN`).
pub fn ai_json(ai: &SquadAi) -> Value {
    let mut ptrs: Vec<*const RefCell<Know>> = Vec::new();
    let mut objs: Vec<Value> = Vec::new();
    let mut rf = |k: &KnowRef| -> usize {
        let p = Rc::as_ptr(k);
        match ptrs.iter().position(|q| *q == p) {
            Some(i) => i,
            None => {
                ptrs.push(p);
                objs.push(know_json(&k.borrow()));
                objs.len() - 1
            }
        }
    };
    let squads: Vec<Value> = ai
        .squads
        .iter()
        .map(|s| {
            let know: Vec<Value> = s.know.0.iter().map(|(k, v)| json!([kid_json(k), rf(v)])).collect();
            json!({ "id": s.id, "side": s.side, "members": s.members, "order": order_json(&s.order), "state": s.state,
                "stateT": s.state_t, "know": know, "thinkT": s.think_t, "boundT": s.bound_t, "team": s.team,
                "linkDown": s.link_down, "freeze": s.freeze, "leader": s.leader, "volley0": s.volley0,
                "flank": s.flank.map_or(Value::Null, |f| json!({ "x": f.x, "z": f.z, "t": f.t })), "rally": j2(s.rally),
                "ratio": s.ratio, "contactT": s.contact_t, "lastEnemyCount": s.last_enemy_count, "note": s.note,
                "patrolI": s.patrol_i, "holdUntil": jo(s.hold_until), "leaderNow": s.leader_now, "cx": jo(s.cx), "cz": jo(s.cz),
                "threat": j2(s.threat), "regroupT": jo(s.regroup_t), "fightT": jo(s.fight_t), "scanBase": jo(s.scan_base) })
        })
        .collect();
    let mut members = Vec::new();
    for s in &ai.squads {
        for m in &s.members {
            let a = ai.member(*m);
            let own: Vec<Value> = a.own.0.iter().map(|(k, v)| json!([kid_json(k), rf(v)])).collect();
            members.push(json!({ "id": m, "move": j2(a.mv), "run": a.run, "crouch": a.crouch, "face": jo(a.face), "aim": a.aim,
                "aimId": a.aim_id.as_ref().map_or(Value::Null, kid_json), "fire": a.fire, "state": a.state, "note": a.note,
                "supp": a.supp, "team": a.team, "dest": j2(a.dest), "cover": cover_json(&a.cover), "own": own,
                "spot": a.spot.0.iter().map(|(k, v)| json!([kid_json(k), v])).collect::<Vec<_>>(), "lookAcc": jo(a.look_acc),
                "look": jo(a.look), "flanker": a.flanker, "boundI": jo(a.bound_i), "openDest": j2(a.open_dest),
                "vdest": j2(a.vdest), "vdestT": jo(a.vdest_t), "wasAT": a.was_at, "lastFireT": jo(a.last_fire_t),
                "ring": j2(a.ring), "ringT": jo(a.ring_t), "coverT": jo(a.cover_t), "prevState": a.prev_state,
                "stateT0": n(a.state_t0) }));
        }
    }
    let sounds: Vec<Value> = ai
        .sounds
        .iter()
        .map(|x| {
            json!({ "x": x.x, "y": x.y, "z": x.z, "loud": x.loud, "side": x.side, "kind": x.kind,
            "src": x.src.as_ref().map_or(Value::Null, kid_json), "t": x.t })
        })
        .collect();
    json!({ "time": ai.time, "r": ai.r.state(), "sounds": sounds, "squads": squads, "members": members, "objs": objs })
}
/// The AI's log lines as the exporters write them.
pub fn log_json(ai: &SquadAi) -> Value {
    Value::Array(ai.log.iter().map(|l| json!({ "t": l.t, "sq": l.sq, "st": l.st, "note": l.note })).collect())
}
