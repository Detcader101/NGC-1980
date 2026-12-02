//! (eighth pass) The air war's state in a whole W.update (tools/golden/war/gen/airstate.mjs, airwar.mjs's shapes):
//! ngc-air's test loaders (the airframe, the pilot and its flight director) and the air war's own (as
//! ngc-air/tests/airwar_golden.rs reads them), for the war's [`AirState`].
#![allow(dead_code)]

#[path = "../../../ngc-air/tests/common/mod.rs"]
pub mod common;
#[path = "../../../ngc-air/tests/pilotkit/mod.rs"]
pub mod pilotkit;

use ngc_air::airwar::*;
use ngc_air::jet::create_jet_sim;
use ngc_air::pilot::{PilotOpts, PilotParams, pilots, wingman_params};
use ngc_air::rwfm::{Shahed, ShahedCtl, create_reaper_sim, create_shrike_sim};
use ngc_air::tomcat::create_tomcat_sim;
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Value, f64_of};
use ngc_war::awwar::{AirState, STRIKE_KIND};
use pilotkit::*;
use serde_json::json;

fn v3(v: &Value) -> Vector3 {
    common::vec3(v)
}
fn vj(v: Vector3) -> Value {
    json!([v.x, v.y, v.z])
}
fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
/// The air war's kind of a recorded unit (the war's strike jets: [`STRIKE_KIND`]).
pub fn kind_of(ty: &str) -> AirKind {
    if ty == "strike" { STRIKE_KIND } else { AirKind::parse(ty) }
}
fn pad_of(v: &Value) -> Pad {
    Pad { x: f64_of(&v["x"]), h: f64_of(&v["h"]), z: f64_of(&v["z"]) }
}
fn pilot_of(ty: &str, side: i32, name: &str, s: &Value) -> Pilot {
    let (a, params, nm) = match ty {
        "escort" => (create_tomcat_sim(9.0, Some(air::FUEL_X), Some(1)), None, None),
        "shrike" => (create_shrike_sim(9.0, Some(6.0)), None, None),
        "reaper" => {
            let a = create_reaper_sim(9.0, Some(3.0));
            let t = PilotParams { cap_alt: 230.0, cap_r: 260.0, ..pilots(a.p.name) };
            (a, Some(t), None)
        }
        "strike" => (create_jet_sim(9.0), Some(wingman_params("HORNET")), Some(name.to_string())),
        _ => unreachable!("a pilot for {ty}"),
    };
    let mut p = Pilot::new(a, PilotOpts { side: Some(side), params, name: nm, ..PilotOpts::default() });
    common::load(&mut p.a, &s["A"]);
    negz(&mut p.a, &s["A"]["negz"]);
    fd_load(&mut p.fd, &s["fd"]);
    pl_load(&mut p, &s["pl"]);
    p.t_.radar = f64_of(&s["radar"]);
    p
}
fn drone_of(s: &Value) -> Shahed {
    let mut d = Shahed::new(9.0);
    d.pos = v3(&s["pos"]);
    d.v = f64_of(&s["V"]);
    d.gam = f64_of(&s["gam"]);
    d.hdg = f64_of(&s["hdg"]);
    d.bank = f64_of(&s["bank"]);
    d.n = f64_of(&s["n"]);
    d.eas = f64_of(&s["eas"]);
    d.t = f64_of(&s["t"]);
    d.dead = b(&s["dead"]);
    d.thrust = f64_of(&s["thrust"]);
    d.vel = v3(&s["vel"]);
    let c = &s["ctl"];
    d.ctl = ShahedCtl { bank: f64_of(&c["bank"]), gam: f64_of(&c["gam"]), thr: f64_of(&c["thr"]) };
    d.diving = s["diving"].as_bool();
    d
}
fn anchor_of(v: &Value) -> Option<Anchor> {
    if v.is_null() {
        None
    } else if let Some(s) = v["ship"].as_u64() {
        Some(Anchor::Ship(s))
    } else {
        Some(Anchor::Fixed(Point { x: f64_of(&v["x"]), y: opt(&v["y"]), z: f64_of(&v["z"]) }))
    }
}
/// `ph`: a SHAHED's is `undefined` (null) until the war adds a frame to it ('NaN').
fn ph_of(v: &Value) -> Option<f64> {
    if v.as_str() == Some("NaN") { Some(f64::NAN) } else { opt(v) }
}
pub fn unit_of(s: &Value) -> AirUnit {
    let ty = s["type"].as_str().unwrap();
    let kind = kind_of(ty);
    let side = s["side"].as_i64().unwrap() as i32;
    let name: String = s["name"].as_str().unwrap().into();
    let cap = &s["cap"];
    let home = &s["home"];
    let tgt = &s["tgt"];
    AirUnit {
        id: s["id"].as_u64().unwrap(),
        kind,
        side,
        ai: s["ai"].is_object().then(|| pilot_of(ty, side, &name, &s["ai"])),
        drone: s["drone"].is_object().then(|| drone_of(&s["drone"])),
        yaw: f64_of(&s["yaw"]),
        hp: f64_of(&s["hp"]),
        hp_max: f64_of(&s["hpMax"]),
        r: f64_of(&s["r"]),
        cd: opt(&s["cd"]),
        ph: ph_of(&s["ph"]),
        name,
        cap: cap
            .is_object()
            .then(|| CapIsland { name: cap["name"].as_str().unwrap().into(), pad: pad_of(&cap["pad"]) }),
        decoys: opt(&s["decoys"]),
        home: home.is_object().then(|| Base {
            x: f64_of(&home["x"]),
            y: f64_of(&home["y"]),
            z: f64_of(&home["z"]),
            yaw: f64_of(&home["yaw"]),
            ship: home["ship"].as_u64(),
        }),
        tgt: (tgt.is_object() && ty != "strike").then(|| SalvoTgt {
            ship: tgt["ship"].as_u64(),
            x: f64_of(&tgt["x"]),
            y: f64_of(&tgt["y"]),
            z: f64_of(&tgt["z"]),
            island: tgt["island"].as_str().map(String::from),
        }),
        delay: opt(&s["delay"]),
        deck_e: s["deckE"].as_u64(),
        deck_what: s["deckWhat"].as_str().map(String::from),
        anchor: s["ai"].is_object().then(|| anchor_of(&s["ai"]["anchor"])).flatten(),
        cat_t: opt(&s["catT"]),
        turn_t: opt(&s["turnT"]),
        rec_t: opt(&s["recT"]),
        going_home: b(&s["goingHome"]),
        ejected: b(&s["ejected"]),
        dying: b(&s["dying"]),
        dead: b(&s["dead"]),
        gone: b(&s["gone"]),
        stowed: b(&s["stowed"]),
        told_down: b(&s["toldDown"]),
    }
}
/// The unit's own fields as the exporter writes them (the pilot and the drone compared on their own).
fn unit_json(u: &AirUnit, ty: &str) -> Value {
    let ph = match u.ph {
        Some(x) if x.is_nan() => json!("NaN"),
        x => json!(x),
    };
    json!({ "id": u.id, "type": ty, "side": u.side, "yaw": u.yaw, "hp": u.hp, "hpMax": u.hp_max, "r": u.r,
        "cd": u.cd, "ph": ph, "name": u.name,
        "cap": u.cap.as_ref().map(|c| json!({ "name": c.name, "pad": { "x": c.pad.x, "h": c.pad.h, "z": c.pad.z } })),
        "decoys": u.decoys,
        "home": u.home.map(|h| json!({ "x": h.x, "y": h.y, "z": h.z, "yaw": h.yaw, "ship": h.ship })),
        "tgt": u.tgt.as_ref().map(|t| json!({ "ship": t.ship, "x": t.x, "y": t.y, "z": t.z, "island": t.island })),
        "delay": u.delay, "deckE": u.deck_e, "deckWhat": u.deck_what, "catT": u.cat_t, "turnT": u.turn_t, "recT": u.rec_t,
        "goingHome": u.going_home, "ejected": u.ejected, "dying": u.dying, "dead": u.dead, "gone": u.gone,
        "stowed": u.stowed, "toldDown": u.told_down })
}
fn drone_json(d: &Shahed) -> Value {
    json!({ "pos": vj(d.pos), "V": d.v, "gam": d.gam, "hdg": d.hdg, "bank": d.bank, "n": d.n, "eas": d.eas, "t": d.t,
        "dead": d.dead, "thrust": d.thrust, "vel": vj(d.vel), "ctl": { "bank": d.ctl.bank, "gam": d.ctl.gam, "thr": d.ctl.thr },
        "diving": d.diving })
}
/// One unit against the JS's (airwar_golden.rs's comparison: the fields, the drone, the pilot's numbers, its FD, the
/// airframe's numbers and flags, stores, tow, radar clock, anchor, the last lines said).
pub fn unit_cmp(acc: &mut Acc, got: &AirUnit, want: &Value, at: &str) {
    let mut w = want.clone();
    let ty = w["type"].as_str().unwrap().to_string();
    let o = w.as_object_mut().unwrap();
    let ai = o.remove("ai");
    let drone = o.remove("drone");
    let mut g = unit_json(got, &ty);
    if ty == "strike" {
        // (a strike jet's target is the strike wing's, not the air war's)
        o.remove("tgt");
        g.as_object_mut().unwrap().remove("tgt");
    }
    acc.json(&g, &w, &format!("{at} unit {}", got.id));
    if let Some(d) = drone {
        acc.json(&drone_json(got.drone.as_ref().unwrap()), &d, &format!("{at} drone {}", got.id));
    }
    if let Some(ai) = ai {
        let p = got.ai.as_ref().unwrap();
        let wp = pilot_of(&ty, got.side, &got.name, &ai);
        let at = format!("{at} pilot {}", got.id);
        let (gn, gf) = pl_nums(p);
        let (wn, wf) = pl_nums(&wp);
        // (a -0 in the JS is 0 once in JSON: the anchor is a ship's live position, -0 at sea level)
        let z = |v: Vec<String>| v.into_iter().map(|x| x.replace("-0.0", "0.0")).collect::<Vec<_>>();
        acc.eq(z(gf), z(wf), || format!("{at} flags"));
        for (x, y) in gn.iter().zip(&wn) {
            acc.num(*x, *y, || format!("{at} numbers"));
        }
        for (x, y) in fd_nums(&p.fd).iter().zip(&fd_nums(&wp.fd)) {
            acc.num(*x, *y, || format!("{at} FD"));
        }
        let (ga, wa) = (common::numbers(&p.a), common::numbers(&wp.a));
        acc.eq(ga.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), wa.iter().map(|x| x.0.clone()).collect(), || {
            format!("{at} A fields")
        });
        for ((k, x), (_, y)) in ga.iter().zip(&wa) {
            acc.num(*x, *y, || format!("{at} A.{k}"));
        }
        acc.eq(format!("{:?}", flags(&p.a)), format!("{:?}", flags(&wp.a)), || format!("{at} A flags"));
        acc.eq(&p.a.stores, &wp.a.stores, || format!("{at} A.stores"));
        acc.eq(format!("{:?}", p.a.tow), format!("{:?}", wp.a.tow), || format!("{at} A.tow"));
        acc.eq(p.t_.radar, f64_of(&ai["radar"]), || format!("{at} T.radar"));
        acc.eq(got.anchor, anchor_of(&ai["anchor"]), || format!("{at} anchor"));
        let said: Vec<String> =
            p.log.iter().rev().take(4).filter(|l| !l.msg.is_empty()).map(|l| l.msg.clone()).collect();
        let want: Vec<String> =
            ai["log"].as_array().unwrap().iter().rev().take(said.len()).map(|l| l.as_str().unwrap().into()).collect();
        acc.eq(said, want, || format!("{at} said"));
    }
}
fn pl_of(v: &Value) -> PlayerView {
    PlayerView { alive: b(&v["alive"]), in_cave: b(&v["inCave"]), pos: v3(&v["pos"]), vel: v3(&v["vel"]) }
}
/// The air war's state beside the war, from the step's record.
pub fn air_state_of(s: &Value) -> AirState {
    let a = &s["aw"];
    let mut aw = AirWar::new();
    aw.pending = a["pending"].as_array().unwrap().iter().map(unit_of).collect();
    aw.queue = f64_of(&a["queue"]);
    aw.last_cat = f64_of(&a["lastCat"]);
    aw.modex = f64_of(&a["modex"]);
    aw.spot = a["spot"].is_object().then(|| (f64_of(&a["spot"]["t"]), a["spot"]["ship"].as_u64().unwrap()));
    aw.shrike_t = f64_of(&a["shrikeT"]);
    aw.reaper_t = f64_of(&a["reaperT"]);
    aw.shahed_t = f64_of(&a["shahedT"]);
    aw.lane_check = opt(&a["laneCheck"]);
    aw.pl = a["pl"].is_object().then(|| pl_of(&a["pl"]));
    AirState {
        aw,
        held: Vec::new(),
        held_aams: Vec::new(),
        held_threats: Vec::new(),
        units: s["units"].as_array().unwrap().iter().map(unit_of).collect(),
        recovery_turn: s["rt"].as_array().unwrap().iter().map(|r| (r[0].as_u64().unwrap(), f64_of(&r[1]))).collect(),
    }
}
/// The port's air state against the JS's after the step.
pub fn air_cmp(acc: &mut Acc, got: &AirState, want: &Value, at: &str) {
    let a = &want["aw"];
    let ids: Vec<u64> = got.aw.pending.iter().map(|u| u.id).collect();
    let wids: Vec<u64> = a["pending"].as_array().unwrap().iter().map(|u| u["id"].as_u64().unwrap()).collect();
    acc.eq(ids, wids, || format!("{at} AW.pending"));
    for (u, w) in got.aw.pending.iter().zip(a["pending"].as_array().unwrap()) {
        unit_cmp(acc, u, w, &format!("{at} pending"));
    }
    let g = &got.aw;
    let pl = g.pl.map(|p| json!({ "alive": p.alive, "inCave": p.in_cave, "pos": vj(p.pos), "vel": vj(p.vel) }));
    acc.json(
        &json!({ "queue": g.queue, "lastCat": g.last_cat, "modex": g.modex,
            "spot": g.spot.map(|(t, s)| json!({ "t": t, "ship": s })), "shrikeT": g.shrike_t, "reaperT": g.reaper_t,
            "shahedT": g.shahed_t, "laneCheck": g.lane_check, "pl": pl }),
        &json!({ "queue": a["queue"], "lastCat": a["lastCat"], "modex": a["modex"], "spot": a["spot"],
            "shrikeT": a["shrikeT"], "reaperT": a["reaperT"], "shahedT": a["shahedT"],
            "laneCheck": a["laneCheck"], "pl": a["pl"] }),
        &format!("{at} AW"),
    );
    for w in want["units"].as_array().unwrap() {
        let id = w["id"].as_u64().unwrap();
        match got.units.iter().find(|u| u.id == id) {
            Some(u) => unit_cmp(acc, u, w, at),
            None => acc.eq(format!("unit {id}"), "(the port's air state has none)".into(), || at.to_string()),
        }
    }
    let rt: Vec<Value> = got.recovery_turn.iter().map(|r| json!([r.0, r.1])).collect();
    acc.json(&json!(rt), &want["rt"], &format!("{at} recoveryTurn"));
}
