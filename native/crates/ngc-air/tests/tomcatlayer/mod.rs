//! The TOMCAT player layer's state as tools/golden/air/tomcatplay.mjs writes it (`pstate`): the loader and the JSON
//! views shared by tomcatplay_golden.rs and tomcatcraft_golden.rs.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
pub mod common;
#[path = "../play/mod.rs"]
pub mod play;

pub use ngc_air::airframe::Ctl;
pub use ngc_air::cmdisp::CmKind;
pub use ngc_air::fd::{Fd, FdOpts};
pub use ngc_air::jetplay::{KbStick, ThrSrc, View};
pub use ngc_air::tomcat::create_tomcat_sim;
pub use ngc_air::tomcatplay::*;
pub use ngc_air::tomcatsys::{Afcs, ApMode, ApRef, Crank, Start, StartAir, SwMode, SweepControl};
pub use ngc_golden::{Acc, Value, f64_of, f64s};
pub use play::{opt, optb, restore_negz, st, strs, v3};
pub use serde_json::{Map, json};

pub fn ctl_json(c: &Ctl) -> Value {
    json!({ "pitch": c.pitch, "roll": c.roll, "yaw": c.yaw, "throttle": c.throttle, "brakeL": c.brake_l, "brakeR": c.brake_r })
}
pub fn v(x: ngc_core::three::Vector3) -> Value {
    json!([x.x, x.y, x.z])
}
pub fn ap_name(m: ApMode) -> &'static str {
    match m {
        ApMode::Off => "OFF",
        ApMode::Att => "ATT",
        ApMode::Alt => "ALT",
    }
}
pub fn crank_name(c: Crank) -> &'static str {
    match c {
        Crank::Off => "OFF",
        Crank::L => "L",
        Crank::R => "R",
    }
}
pub fn ap_json(a: &Afcs) -> Value {
    let mut o = Map::new();
    o.insert("mode".into(), json!(ap_name(a.mode)));
    o.insert(
        "ref".into(),
        json!({ "pitch": a.r#ref.pitch, "roll": a.r#ref.roll, "hdg": a.r#ref.hdg, "alt": a.r#ref.alt }),
    );
    o.insert("css".into(), json!(a.css));
    o.insert("drop".into(), json!(a.drop));
    if let Some(pi) = a.pi {
        o.insert("pi".into(), json!(pi));
    }
    Value::Object(o)
}
pub fn ss_json(s: &Start) -> Value {
    json!({ "crank": crank_name(s.crank), "thrOff": s.thr_off, "gen": s.gen_sw, "wet": s.wet, "cn": s.cn,
        "cranking": s.cranking.iter().map(|c| c.map(|a| a.as_str())).collect::<Vec<_>>(), "gens": s.gens, "ext": s.ext,
        "bus": s.bus, "emerg": s.emerg, "ess": s.ess, "auto": s.auto.map(|k| json!({ "k": k })) })
}
pub fn fd_json(f: &Fd) -> Value {
    json!({ "gi": f.gi, "ti": f.ti, "thr": f.thr, "bankCmd": f.bank_cmd, "nzCmd": f.nz_cmd, "abOk": f.ab_ok, "gmax": f.gmax,
        "gmin": f.gmin, "amax": f.amax, "thrRate": f.thr_rate, "ctl": ctl_json(&f.ctl) })
}

/// The layer's state in the shape of the exporter's `pstate` (without `J`, compared on its own).
pub fn state_json(p: &TomcatPlay) -> Value {
    json!({
        "active": p.active, "alive": p.alive, "seat": p.seat, "view": match p.view { View::Cockpit => "cockpit", View::Chase => "chase" },
        "ejected": p.ejected.map(|e| json!({ "t": e.t, "done": e.done, "seats": e.seats.iter().map(|s| json!({ "pos": v(s.pos), "vel": v(s.vel), "t": s.t, "landed": s.landed, "out": s.out })).collect::<Vec<_>>() })),
        "thr": p.thr, "thrSrc": match p.thr_src { ThrSrc::Kb => "kb", ThrSrc::Hotas => "hotas" }, "lastHw": p.last_hw,
        "kb": { "pitch": p.kb.pitch, "roll": p.kb.roll, "yaw": p.kb.yaw }, "ctl": ctl_json(&p.ctl),
        "sweep": { "mode": p.sweep.mode.as_str(), "cmd": p.sweep.cmd, "handle": p.sweep.handle, "thumb": p.sweep.thumb, "frozen": p.sweep.frozen, "cmdNow": p.sweep.cmd_now },
        "ap": ap_json(&p.ap), "ss": ss_json(&p.ss), "sasCh": p.sas_ch, "dump": p.dump, "sas": p.sas,
        "hudMode": p.hud_mode, "hudAuto": p.hud_auto, "hsdMode": p.hsd_mode, "arm": p.arm, "wpn": p.wpn.as_str(), "lights": p.lights, "pbrake": p.pbrake,
        "tracks": p.tracks, "hook": p.hook, "lock": p.lock, "lockT": p.lock_t,
        "tgt": p.tgt.as_ref().map(|t| json!({ "u": t.u, "range": t.range, "lock": t.lock, "shoot": t.shoot, "name": t.name })),
        "seek": p.seek.map(|s| json!({ "u": s.u, "off": s.off, "locked": s.locked })), "seekT": p.seek_t,
        "gunCd": p.gun_cd, "firing": p.firing,
        "rwr": p.rwr.iter().map(|r| json!({ "brg": r.brg, "r": r.r, "sym": r.sym, "lock": r.lock, "launch": r.launch })).collect::<Vec<_>>(),
        "rwrLaunch": p.rwr_launch, "cautions": p.cautions, "mcSeen": p.mc_seen, "masterCaution": p.master_caution,
        "blood": p.blood, "red": p.red, "gloc": p.gloc, "shake": p.shake, "kick": p.kick, "ejectHold": p.eject_hold, "deadT": p.dead_t,
        "rio": { "hdg": p.rio.hdg, "alt": p.rio.alt, "spd": p.rio.spd }, "altLow": p.alt_low, "altTone": p.alt_tone, "wheels": p.wheels,
        "shaker": p.shaker, "stallCue": p.stall_cue, "sweepLag": p.sweep_lag, "agl": p.agl, "sbToggle": p.sb_toggle, "ejectArm": p.eject_arm,
        "bolterT": p.bolter_t, "rearmT": p.rearm_t, "serviced": p.serviced, "boomed": p.boomed,
        "lastLoss": p.last_loss.as_ref().map(|l| json!({ "why": l.why, "dead": l.dead.map_or("", |d| d.as_str()), "pos": l.pos, "vel": l.vel,
            "att": [l.att.0, l.att.1, l.att.2], "t": l.t })),
        "wasGround": p.was_ground,
        "trk": p.trk.iter().map(|t| json!({ "u": t.u, "n": t.n, "vrel": { "hdg": t.vrel_hdg, "spd": t.vrel_spd }, "range": t.range, "az": t.az,
            "el": t.el, "brg": t.brg, "ship": t.ship, "alt": t.alt, "name": t.name, "hooked": t.hooked, "locked": t.locked, "seen": t.seen })).collect::<Vec<_>>(),
        "trkN": p.trk_n, "tidRange": p.tid_range, "FD": fd_json(&p.fd),
        "D": { "hp": p.d.hp, "fire": p.d.fire, "bottles": p.d.bottles },
        "cm": { "flare": p.cm.flare, "chaff": p.cm.chaff, "queue": p.cm.queue.iter().map(|k| k.as_str()).collect::<Vec<_>>(),
            "t": p.cm.t, "port": p.cm.port, "lastT": p.cm.last_t, "last": p.cm.last.map_or("", |k| k.as_str()),
            "armed": p.cm.armed, "rearmT": p.cm.rearm_t },
    })
}

pub fn b2(v: &Value) -> [bool; 2] {
    let a = v.as_array().unwrap();
    [a[0].as_bool().unwrap(), a[1].as_bool().unwrap()]
}
pub fn air_of(v: &Value) -> Option<StartAir> {
    v.as_str().map(|s| match s {
        "CART" => StartAir::Cart,
        "XBLEED" => StartAir::Xbleed,
        "WINDMILL" => StartAir::Windmill,
        _ => panic!("air {s}"),
    })
}
pub fn sim(s: &Value) -> ngc_air::airframe::Airframe {
    let mut a = create_tomcat_sim(9.0, Some(tcfg::FUEL_X), Some(1981));
    common::load(&mut a, s);
    a
}

pub fn load(s: &Value) -> TomcatPlay {
    let mut p = TomcatPlay::new(9.0);
    let mut a = sim(&s["J"]);
    restore_negz(&mut a, &s["J"]["negz"]);
    p.a = a;
    let f = &s["FD"];
    let mut fd = Fd::new(&p.a, FdOpts { gmax: Some(5.0), ..FdOpts::default() });
    fd.gi = f64_of(&f["gi"]);
    fd.ti = f64_of(&f["ti"]);
    fd.thr = f64_of(&f["thr"]);
    fd.bank_cmd = f64_of(&f["bankCmd"]);
    fd.nz_cmd = f64_of(&f["nzCmd"]);
    fd.ab_ok = f["abOk"].as_bool().unwrap();
    fd.gmax = f64_of(&f["gmax"]);
    fd.gmin = f64_of(&f["gmin"]);
    fd.amax = f64_of(&f["amax"]);
    fd.thr_rate = f64_of(&f["thrRate"]);
    fd.ctl = common::ctl_of(&f["ctl"]);
    p.fd = fd;
    p.active = s["active"].as_bool().unwrap();
    p.alive = s["alive"].as_bool().unwrap();
    p.seat = s["seat"].as_u64().unwrap() as usize;
    p.view = if s["view"] == "chase" { View::Chase } else { View::Cockpit };
    let e = &s["ejected"];
    p.ejected = if e.is_object() {
        let seat = |x: &Value| SeatOut {
            pos: v3(&x["pos"]),
            vel: v3(&x["vel"]),
            t: f64_of(&x["t"]),
            landed: f64_of(&x["landed"]),
            out: x["out"].as_bool().unwrap(),
        };
        let ss = e["seats"].as_array().unwrap();
        Some(TEjected { t: f64_of(&e["t"]), done: e["done"].as_bool().unwrap(), seats: [seat(&ss[0]), seat(&ss[1])] })
    } else {
        None
    };
    p.thr = f64_of(&s["thr"]);
    p.thr_src = if s["thrSrc"] == "hotas" { ThrSrc::Hotas } else { ThrSrc::Kb };
    p.last_hw = opt(&s["lastHw"]);
    p.kb = KbStick { pitch: f64_of(&s["kb"]["pitch"]), roll: f64_of(&s["kb"]["roll"]), yaw: f64_of(&s["kb"]["yaw"]) };
    p.ctl = common::ctl_of(&s["ctl"]);
    let sw = &s["sweep"];
    p.sweep = SweepControl {
        mode: SwMode::parse(sw["mode"].as_str().unwrap()),
        cmd: f64_of(&sw["cmd"]),
        handle: f64_of(&sw["handle"]),
        thumb: f64_of(&sw["thumb"]),
        frozen: opt(&sw["frozen"]),
        cmd_now: f64_of(&sw["cmdNow"]),
    };
    let ap = &s["ap"];
    p.ap = Afcs {
        mode: match ap["mode"].as_str().unwrap() {
            "OFF" => ApMode::Off,
            "ATT" => ApMode::Att,
            _ => ApMode::Alt,
        },
        r#ref: ApRef {
            pitch: f64_of(&ap["ref"]["pitch"]),
            roll: f64_of(&ap["ref"]["roll"]),
            hdg: f64_of(&ap["ref"]["hdg"]),
            alt: f64_of(&ap["ref"]["alt"]),
        },
        css: ap["css"].as_bool().unwrap(),
        drop: f64_of(&ap["drop"]),
        pi: opt(&ap["pi"]),
    };
    let ss = &s["ss"];
    let cn = f64s(&ss["cn"]);
    p.ss = Start {
        crank: match ss["crank"].as_str().unwrap() {
            "OFF" => Crank::Off,
            "L" => Crank::L,
            _ => Crank::R,
        },
        thr_off: b2(&ss["thrOff"]),
        gen_sw: b2(&ss["gen"]),
        wet: b2(&ss["wet"]),
        cn: [cn[0], cn[1]],
        cranking: [air_of(&ss["cranking"][0]), air_of(&ss["cranking"][1])],
        gens: b2(&ss["gens"]),
        ext: ss["ext"].as_bool().unwrap(),
        bus: ss["bus"].as_bool().unwrap(),
        emerg: ss["emerg"].as_bool().unwrap(),
        ess: ss["ess"].as_bool().unwrap(),
        auto: ss["auto"]["k"].as_u64().map(|k| k as usize),
    };
    let sc = s["sasCh"].as_array().unwrap();
    p.sas_ch = [sc[0].as_bool().unwrap(), sc[1].as_bool().unwrap(), sc[2].as_bool().unwrap()];
    p.dump = s["dump"].as_bool().unwrap();
    p.sas = s["sas"].as_bool().unwrap();
    p.hud_mode = s["hudMode"].as_str().unwrap().into();
    p.hud_auto = s["hudAuto"].as_bool().unwrap();
    p.hsd_mode = st(&s["hsdMode"]);
    p.arm = s["arm"].as_bool().unwrap();
    p.wpn = Wpn::parse(s["wpn"].as_str().unwrap());
    p.lights = s["lights"].as_bool().unwrap();
    p.pbrake = s["pbrake"].as_bool().unwrap();
    p.tracks = s["tracks"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
    p.hook = s["hook"].as_u64();
    p.lock = s["lock"].as_bool().unwrap();
    p.lock_t = f64_of(&s["lockT"]);
    let t = &s["tgt"];
    p.tgt = if t.is_object() {
        Some(TTgt {
            u: t["u"].as_u64().unwrap(),
            range: f64_of(&t["range"]),
            lock: t["lock"].as_bool().unwrap(),
            shoot: t["shoot"].as_bool(),
            name: t["name"].as_str().unwrap_or("").into(),
        })
    } else {
        None
    };
    let k = &s["seek"];
    p.seek = if k.is_object() {
        Some(Seek { u: k["u"].as_u64().unwrap(), off: f64_of(&k["off"]), locked: k["locked"].as_bool().unwrap() })
    } else {
        None
    };
    p.seek_t = f64_of(&s["seekT"]);
    p.gun_cd = f64_of(&s["gunCd"]);
    p.firing = s["firing"].as_bool().unwrap();
    p.rwr = s["rwr"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| RwrMark {
            brg: f64_of(&r["brg"]),
            r: f64_of(&r["r"]),
            sym: r["sym"].as_str().unwrap().into(),
            lock: r["lock"].as_bool().unwrap(),
            launch: r["launch"].as_bool().unwrap(),
        })
        .collect();
    p.rwr_launch = s["rwrLaunch"].as_bool().unwrap();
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
        (&mut p.shaker, "shaker"),
        (&mut p.trk_n, "trkN"),
        (&mut p.tid_range, "tidRange"),
    ] {
        *f = f64_of(&s[k]);
    }
    p.rio = Rio { hdg: f64_of(&s["rio"]["hdg"]), alt: f64_of(&s["rio"]["alt"]), spd: f64_of(&s["rio"]["spd"]) };
    p.alt_low = s["altLow"].as_bool().unwrap();
    p.alt_tone = optb(&s["altTone"]);
    p.wheels = s["wheels"].as_bool().unwrap();
    p.stall_cue = s["stallCue"].as_str().map(|_| st(&s["stallCue"]));
    p.sweep_lag = opt(&s["sweepLag"]);
    p.agl = opt(&s["agl"]);
    p.sb_toggle = optb(&s["sbToggle"]);
    p.eject_arm = opt(&s["ejectArm"]);
    p.bolter_t = opt(&s["bolterT"]);
    p.rearm_t = opt(&s["rearmT"]);
    p.serviced = optb(&s["serviced"]);
    p.boomed = optb(&s["boomed"]);
    let l = &s["lastLoss"];
    p.last_loss = if l.is_object() {
        let a = f64s(&l["att"]);
        let p3 = |x: &Value| {
            let a = f64s(x);
            [a[0], a[1], a[2]]
        };
        Some(TLastLoss {
            why: l["why"].as_str().unwrap().into(),
            dead: match l["dead"].as_str().unwrap() {
                "water" => Some(ngc_air::airframe::Dead::Water),
                "crash" => Some(ngc_air::airframe::Dead::Crash),
                _ => None,
            },
            pos: p3(&l["pos"]),
            vel: p3(&l["vel"]),
            att: (a[0], a[1], a[2]),
            t: f64_of(&l["t"]),
        })
    } else {
        None
    };
    p.was_ground = s["wasGround"].as_bool().unwrap();
    p.trk = s["trk"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| Track {
            u: t["u"].as_u64().unwrap(),
            n: f64_of(&t["n"]),
            vrel_hdg: f64_of(&t["vrel"]["hdg"]),
            vrel_spd: f64_of(&t["vrel"]["spd"]),
            range: f64_of(&t["range"]),
            az: f64_of(&t["az"]),
            el: f64_of(&t["el"]),
            brg: f64_of(&t["brg"]),
            ship: t["ship"].as_bool().unwrap(),
            alt: t["alt"].as_str().unwrap().into(),
            name: t["name"].as_str().unwrap().into(),
            hooked: t["hooked"].as_bool().unwrap(),
            locked: t["locked"].as_bool().unwrap(),
            seen: f64_of(&t["seen"]),
        })
        .collect();
    let dd = &s["D"];
    for (i, h) in f64s(&dd["hp"]).into_iter().enumerate() {
        p.d.hp[i] = h;
    }
    p.d.fire = b2(&dd["fire"]);
    let b = f64s(&dd["bottles"]);
    p.d.bottles = [b[0], b[1]];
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

pub fn jet_cmp(acc: &mut Acc, got: &ngc_air::airframe::Airframe, want: &Value, at: &str) {
    let w = sim(want);
    let (gn, wn) = (common::numbers(got), common::numbers(&w));
    acc.eq(gn.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), wn.iter().map(|x| x.0.clone()).collect(), || {
        format!("{at} J fields")
    });
    for ((k, x), (_, y)) in gn.iter().zip(&wn) {
        acc.num(*x, *y, || format!("{at} J.{k}"));
    }
    acc.eq(format!("{:?}", common::flags(got)), format!("{:?}", common::flags(&w)), || format!("{at} J flags"));
    acc.eq(&got.stores, &w.stores, || format!("{at} J.stores"));
    acc.eq(got.tc.as_ref().map(|t| t.sweep_mode), w.tc.as_ref().map(|t| t.sweep_mode), || format!("{at} J.sweepMode"));
}
