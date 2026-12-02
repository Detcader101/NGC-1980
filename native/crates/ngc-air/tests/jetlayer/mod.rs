//! The HORNET player layer's state as tools/golden/air/jetplay.mjs writes it (`pstate`): the loader and the JSON
//! views shared by jetplay_golden.rs and jetcraft_golden.rs.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
pub mod common;
#[path = "../play/mod.rs"]
pub mod play;

pub use ngc_air::airframe::Ctl;
pub use ngc_air::cmdisp::CmKind;
pub use ngc_air::jet::create_jet_sim;
pub use ngc_air::jetdamage::JetDamage;
pub use ngc_air::jetplay::*;
pub use ngc_golden::{Acc, Value, f64_of, f64s};
pub use play::{opt, optb, restore_negz, st, strs, v3};
pub use serde_json::json;

pub fn ctl_json(c: &Ctl) -> Value {
    json!({ "pitch": c.pitch, "roll": c.roll, "yaw": c.yaw, "throttle": c.throttle, "brakeL": c.brake_l, "brakeR": c.brake_r })
}
pub fn v(x: ngc_core::three::Vector3) -> Value {
    json!([x.x, x.y, x.z])
}

/// The layer's state in the shape of the exporter's `pstate` (without `J`, compared on its own).
pub fn state_json(p: &JetPlay) -> Value {
    json!({
        "active": p.active, "alive": p.alive, "mode": p.mode.as_str(), "arm": p.arm, "lights": p.lights, "pbrake": p.pbrake,
        "view": match p.view { View::Cockpit => "cockpit", View::Chase => "chase" },
        "ejected": p.ejected.map(|e| json!({ "pos": v(e.pos), "vel": v(e.vel), "t": e.t, "landed": e.landed, "done": e.done })),
        "thr": p.thr, "thrSrc": match p.thr_src { ThrSrc::Kb => "kb", ThrSrc::Hotas => "hotas" }, "lastHw": p.last_hw,
        "kb": { "pitch": p.kb.pitch, "roll": p.kb.roll, "yaw": p.kb.yaw }, "ctl": ctl_json(&p.ctl),
        "tgt": p.tgt.as_ref().map(|t| json!({ "u": t.u, "range": t.range, "lock": t.lock, "off": t.off, "name": t.name, "shoot": t.shoot })),
        "lockT": p.lock_t,
        "contacts": p.contacts.iter().map(|k| json!({ "u": k.u, "range": k.range, "az": k.az, "ship": k.ship, "alt": k.alt, "locked": k.locked })).collect::<Vec<_>>(),
        "gunCd": p.gun_cd, "firing": p.firing, "aamSide": p.aam_side, "cautions": p.cautions, "mcSeen": p.mc_seen,
        "masterCaution": p.master_caution, "blood": p.blood, "red": p.red, "gloc": p.gloc, "shake": p.shake, "kick": p.kick,
        "ejectHold": p.eject_hold, "deadT": p.dead_t, "batt": p.batt, "apu": p.apu.as_str(), "apuT": p.apu_t,
        "apuOffT": p.apu_off_t, "crank": p.crank, "autoStart": p.auto_start.map(|a| a.as_str()), "cautLights": p.caut_lights,
        "gens": p.gens, "sbToggle": p.sb_toggle, "ejectArm": p.eject_arm, "warn": p.warn, "gcasT": p.gcas_t, "gcas": p.gcas,
        "agl": p.agl, "bolterT": p.bolter_t, "rearmT": p.rearm_t, "serviced": p.serviced, "boomed": p.boomed,
        "lastDrop": p.last_drop.map(|d| json!({ "pred": d.pred.map(v), "bomb": d.bomb })),
        "lastLoss": p.last_loss.as_ref().map(|l| json!({ "why": l.why, "dead": l.dead.map_or("", |d| d.as_str()), "pos": l.pos,
            "ground": l.ground, "vel": l.vel, "att": [l.att.0, l.att.1, l.att.2], "t": l.t })),
        "voices": p.voices, "wasGround": p.was_ground,
        "D": { "hp": p.d.hp, "fire": p.d.fire, "bottles": p.d.bottles },
        "cm": { "flare": p.cm.flare, "chaff": p.cm.chaff, "queue": p.cm.queue.iter().map(|k| k.as_str()).collect::<Vec<_>>(),
            "t": p.cm.t, "port": p.cm.port, "lastT": p.cm.last_t, "last": p.cm.last.map_or("", |k| k.as_str()),
            "armed": p.cm.armed, "rearmT": p.cm.rearm_t },
    })
}

pub fn load(s: &Value) -> JetPlay {
    let mut p = JetPlay::new(9.0);
    let mut j = create_jet_sim(9.0);
    common::load(&mut j, &s["J"]);
    restore_negz(&mut j, &s["J"]["negz"]);
    p.j = j;
    p.active = s["active"].as_bool().unwrap();
    p.alive = s["alive"].as_bool().unwrap();
    p.mode = JMode::parse(s["mode"].as_str().unwrap());
    p.arm = s["arm"].as_bool().unwrap();
    p.lights = s["lights"].as_bool().unwrap();
    p.pbrake = s["pbrake"].as_bool().unwrap();
    p.view = if s["view"] == "chase" { View::Chase } else { View::Cockpit };
    let e = &s["ejected"];
    p.ejected = if e.is_object() {
        Some(Ejected {
            pos: v3(&e["pos"]),
            vel: v3(&e["vel"]),
            t: f64_of(&e["t"]),
            landed: f64_of(&e["landed"]),
            done: e["done"].as_bool().unwrap(),
        })
    } else {
        None
    };
    p.thr = f64_of(&s["thr"]);
    p.thr_src = if s["thrSrc"] == "hotas" { ThrSrc::Hotas } else { ThrSrc::Kb };
    p.last_hw = opt(&s["lastHw"]);
    p.kb = KbStick { pitch: f64_of(&s["kb"]["pitch"]), roll: f64_of(&s["kb"]["roll"]), yaw: f64_of(&s["kb"]["yaw"]) };
    p.ctl = common::ctl_of(&s["ctl"]);
    let t = &s["tgt"];
    p.tgt = if t.is_object() {
        Some(JTgt {
            u: t["u"].as_u64().unwrap(),
            range: f64_of(&t["range"]),
            lock: t["lock"].as_bool().unwrap(),
            off: f64_of(&t["off"]),
            name: st(&t["name"]),
            shoot: t["shoot"].as_bool().unwrap(),
        })
    } else {
        None
    };
    p.lock_t = f64_of(&s["lockT"]);
    p.contacts = s["contacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| Contact {
            u: k["u"].as_u64().unwrap(),
            range: f64_of(&k["range"]),
            az: f64_of(&k["az"]),
            ship: k["ship"].as_bool().unwrap(),
            alt: k["alt"].as_str().unwrap().into(),
            locked: k["locked"].as_bool().unwrap(),
        })
        .collect();
    p.gun_cd = f64_of(&s["gunCd"]);
    p.firing = s["firing"].as_bool().unwrap();
    p.aam_side = s["aamSide"].as_u64().unwrap() as usize;
    p.cautions = strs(&s["cautions"]);
    p.mc_seen = strs(&s["mcSeen"]);
    p.master_caution = s["masterCaution"].as_bool().unwrap();
    for (f, k) in [
        (&mut p.blood, "blood"),
        (&mut p.red, "red"),
        (&mut p.gloc, "gloc"),
        (&mut p.shake, "shake"),
        (&mut p.kick, "kick"),
        (&mut p.eject_hold, "ejectHold"),
        (&mut p.dead_t, "deadT"),
        (&mut p.apu_t, "apuT"),
        (&mut p.apu_off_t, "apuOffT"),
    ] {
        *f = f64_of(&s[k]);
    }
    p.batt = s["batt"].as_bool().unwrap();
    p.apu = Apu::parse(s["apu"].as_str().unwrap());
    p.crank = s["crank"].as_i64().unwrap() as i32;
    p.auto_start = s["autoStart"].as_str().map(AutoStart::parse);
    p.caut_lights = strs(&s["cautLights"]);
    p.gens = s["gens"].as_array().map(|g| [g[0].as_bool().unwrap(), g[1].as_bool().unwrap()]);
    p.sb_toggle = optb(&s["sbToggle"]);
    p.eject_arm = opt(&s["ejectArm"]);
    p.warn = s["warn"].as_str().map(|_| st(&s["warn"]));
    p.gcas_t = opt(&s["gcasT"]);
    p.gcas = s["gcas"].as_u64().map(|g| g as u8);
    p.agl = opt(&s["agl"]);
    p.bolter_t = opt(&s["bolterT"]);
    p.rearm_t = opt(&s["rearmT"]);
    p.serviced = optb(&s["serviced"]);
    p.boomed = optb(&s["boomed"]);
    let d = &s["lastDrop"];
    p.last_drop = if d.is_object() {
        Some(LastDrop {
            pred: if d["pred"].is_null() { None } else { Some(v3(&d["pred"])) },
            bomb: d["bomb"].as_u64().unwrap(),
        })
    } else {
        None
    };
    let l = &s["lastLoss"];
    p.last_loss = if l.is_object() {
        let a = f64s(&l["att"]);
        let p3 = |x: &Value| {
            let a = f64s(x);
            [a[0], a[1], a[2]]
        };
        Some(LastLoss {
            why: l["why"].as_str().unwrap().into(),
            dead: match l["dead"].as_str().unwrap() {
                "water" => Some(ngc_air::airframe::Dead::Water),
                "crash" => Some(ngc_air::airframe::Dead::Crash),
                _ => None,
            },
            pos: p3(&l["pos"]),
            ground: f64_of(&l["ground"]),
            vel: p3(&l["vel"]),
            att: (a[0], a[1], a[2]),
            t: f64_of(&l["t"]),
        })
    } else {
        None
    };
    p.voices = strs(&s["voices"]);
    p.was_ground = s["wasGround"].as_bool().unwrap();
    let dd = &s["D"];
    let mut dm = JetDamage::new();
    for (i, h) in f64s(&dd["hp"]).into_iter().enumerate() {
        dm.hp[i] = h;
    }
    let fire = dd["fire"].as_array().unwrap();
    dm.fire = [fire[0].as_bool().unwrap(), fire[1].as_bool().unwrap()];
    let b = f64s(&dd["bottles"]);
    dm.bottles = [b[0], b[1]];
    p.d = dm;
    let c = &s["cm"];
    p.cm.flare = f64_of(&c["flare"]);
    p.cm.chaff = f64_of(&c["chaff"]);
    p.cm.queue = c["queue"].as_array().unwrap().iter().map(|k| CmKind::parse(k.as_str().unwrap()).unwrap()).collect();
    p.cm.t = f64_of(&c["t"]);
    p.cm.port = c["port"].as_u64().unwrap() as usize;
    p.cm.last_t = f64_of(&c["lastT"]);
    p.cm.last = CmKind::parse(c["last"].as_str().unwrap());
    p.cm.armed = c["armed"].as_bool().unwrap();
    p.cm.rearm_t = f64_of(&c["rearmT"]);
    p
}

/// The flight model's numbers and flags, named.
pub fn jet_cmp(acc: &mut Acc, got: &ngc_air::airframe::Airframe, want: &Value, at: &str) {
    let mut w = create_jet_sim(9.0);
    common::load(&mut w, want);
    let (gn, wn) = (common::numbers(got), common::numbers(&w));
    acc.eq(gn.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), wn.iter().map(|x| x.0.clone()).collect(), || {
        format!("{at} J fields")
    });
    for ((k, x), (_, y)) in gn.iter().zip(&wn) {
        acc.num(*x, *y, || format!("{at} J.{k}"));
    }
    acc.eq(format!("{:?}", common::flags(got)), format!("{:?}", common::flags(&w)), || format!("{at} J flags"));
    acc.eq(&got.stores, &w.stores, || format!("{at} J.stores"));
}
