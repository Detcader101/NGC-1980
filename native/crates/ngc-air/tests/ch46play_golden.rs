//! ngc-air's player CH-46E (`rotary::ch46play`) against the JS: native/golden/air/ch46play.json.gz (exporter
//! tools/golden/air/ch46play.mjs). Every record is one call of the layer's API from the recorded state (the layer's and
//! the flight model's with rb.js's closure), with the recorded keys, HOTAS and world: the test compares the state after
//! it, the result and the dice drawn. `cargo test -p ngc-air --test ch46play_golden -- --nocapture`
#![recursion_limit = "512"]

mod play;
mod rotary_common;

use ngc_air::rotary::ch46::{Ch46, Env, Mods};
use ngc_air::rotary::ch46play::*;
use ngc_air::rotary::rb::{Ground, Surf};
use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use rotary_common::{b, load_body, load_rotor, opt};
use serde_json::{Map, json};
use std::cell::RefCell;
use std::collections::VecDeque;

fn mods_of(m: &Value) -> Option<Mods> {
    if m.is_null() {
        return None;
    }
    Some(Mods {
        sas_ok: m["sasOk"].as_bool(),
        lift_f: opt(&m["liftF"]),
        lift_a: opt(&m["liftA"]),
        vib: opt(&m["vib"]),
        fuel: opt(&m["fuel"]),
        eng: [m["eng0"].as_bool(), m["eng1"].as_bool()],
        eng_k: [opt(&m["engK0"]), opt(&m["engK1"])],
    })
}
fn load_sim(s: &Value) -> Ch46 {
    let mut c = Ch46::new(9.81);
    let n = |k: &str| f64_of(&s[k]);
    c.payload = n("payload");
    c.fuel_kg = n("fuelKg");
    c.omega = n("omega");
    for (i, e) in s["eng"].as_array().unwrap().iter().enumerate() {
        let x = &mut c.eng[i];
        x.on = b(&e["on"]);
        x.ok = b(&e["ok"]);
        x.lit = b(&e["lit"]);
        x.n1 = f64_of(&e["n1"]);
        x.p = f64_of(&e["p"]);
        x.q = f64_of(&e["q"]);
    }
    c.c.coll = f64_of(&s["c"]["coll"]);
    c.c.lon = f64_of(&s["c"]["lon"]);
    c.c.lat = f64_of(&s["c"]["lat"]);
    c.c.ped = f64_of(&s["c"]["ped"]);
    c.sas = b(&s["sas"]);
    c.lct = n("lct");
    c.ias = n("ias");
    c.vz = n("vz");
    c.agl = n("agl");
    c.landed = b(&s["landed"]);
    c.torque = n("torque");
    c.power = n("power");
    c.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "collision" => Some("collision"),
        "crash" => Some("crash"),
        "water" => Some("water"),
        "rollover" => Some("rollover"),
        d => panic!("dead {d}"),
    };
    c.rho = n("rho");
    c.vib = n("vib");
    c.gov_i = opt(&s["govI"]);
    c.live = opt(&s["live"]);
    c.p_avail = opt(&s["pAvail"]);
    c.mods = mods_of(&s["mods"]);
    load_rotor(&mut c.rf, &s["rf"]);
    load_rotor(&mut c.ra, &s["ra"]);
    load_body(&mut c.body, &s["body"]);
    c
}
fn nums(c: &Ch46) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = vec![];
    let mut p = |k: &str, x: f64| v.push((k.into(), x));
    for (k, x) in [
        ("omega", c.omega),
        ("lct", c.lct),
        ("ias", c.ias),
        ("vz", c.vz),
        ("agl", c.agl),
        ("torque", c.torque),
        ("power", c.power),
        ("rho", c.rho),
        ("vib", c.vib),
        ("c.coll", c.c.coll),
        ("c.lon", c.c.lon),
        ("c.lat", c.c.lat),
        ("c.ped", c.c.ped),
        ("payload", c.payload),
        ("fuelKg", c.fuel_kg),
    ] {
        p(k, x);
    }
    for (k, x) in [("govI", c.gov_i), ("live", c.live), ("pAvail", c.p_avail)] {
        if let Some(x) = x {
            p(k, x);
        }
    }
    for (i, e) in c.eng.iter().enumerate() {
        p(&format!("eng{i}.n1"), e.n1);
        p(&format!("eng{i}.p"), e.p);
        p(&format!("eng{i}.q"), e.q);
    }
    for (nm, r) in [("rf", &c.rf), ("ra", &c.ra)] {
        for (k, x) in [
            ("li", r.li),
            ("tx", r.tx),
            ("ty", r.ty),
            ("T", r.t),
            ("Q", r.q),
            ("ct", r.ct),
            ("cq", r.cq),
            ("mu", r.mu),
            ("lam", r.lam),
            ("lc", r.lc),
            ("stall", r.stall),
            ("vrs", r.vrs),
            ("ge", r.ge),
            ("aRet", r.a_ret),
            ("power", r.power),
            ("vi", r.vi),
        ] {
            p(&format!("{nm}.{k}"), x);
        }
        for i in 0..3 {
            p(&format!("{nm}.F{i}"), r.f[i]);
            p(&format!("{nm}.M{i}"), r.m[i]);
        }
        if let Some(t) = r.clock {
            p(&format!("{nm}._t"), t);
        }
    }
    let bd = &c.body;
    for i in 0..3 {
        p(&format!("pos{i}"), bd.pos[i]);
        p(&format!("vel{i}"), bd.vel[i]);
        p(&format!("w{i}"), bd.w[i]);
        p(&format!("F{i}"), bd.f[i]);
        p(&format!("M{i}"), bd.m[i]);
    }
    for i in 0..4 {
        p(&format!("q{i}"), bd.q[i]);
    }
    for (k, x) in [
        ("contacts", bd.contacts),
        ("load", bd.load),
        ("agl", bd.agl),
        ("maxSink", bd.max_sink),
        ("nsumPrev", bd.nsum_prev),
    ] {
        p(&format!("body.{k}"), x);
    }
    for (i, s) in bd.slip.iter().enumerate() {
        p(&format!("slip{i}"), s[0]);
        p(&format!("slip{i}'"), s[1]);
    }
    for (i, g) in bd.gear.iter().enumerate() {
        p(&format!("gear{i}.mu"), g.mu);
        if let Some(x) = g.mu_s {
            p(&format!("gear{i}.muS"), x);
        }
    }
    v
}
/// The recorded world (`in.env`): flat ground or sea, the bench's cliff, the bench's moving, pitching deck.
fn with_env<R>(d: &Value, f: impl FnOnce(&Env) -> R) -> R {
    let num = |k: &str| f64_of(&d[k]);
    let rho = opt(&d["rho"]);
    match d["kind"].as_str().unwrap() {
        "flat" => {
            let g = num("g");
            let wet = b(&d["water"]);
            f(&Env {
                ground: Ground { ground_y: &move |_, _| g, water: Some(&move |_, _| wet), surf_vel: None },
                mods: None,
                rho,
                floats: false,
            })
        }
        "step" => {
            let (g0, g1, ze) = (num("g0"), num("g1"), num("zEdge"));
            f(&Env {
                ground: Ground {
                    ground_y: &move |_, z| if z < ze { g1 } else { g0 },
                    water: Some(&|_, _| false),
                    surf_vel: None,
                },
                mods: None,
                rho,
                floats: false,
            })
        }
        "ship" => {
            let (cx, cz, c, s) = (num("x"), num("z"), num("c"), num("s"));
            let (w, l, heave, sp, sr, vx, vz) =
                (num("W"), num("L"), num("heave"), num("sp"), num("sr"), num("vx"), num("vz"));
            let loc = move |x: f64, z: f64| {
                let dx = x - cx;
                let dz = z - cz;
                (dx * c - dz * s, dx * s + dz * c)
            };
            let on = move |x: f64, z: f64| {
                let (lx, lz) = loc(x, z);
                lx.abs() < w / 2.0 && lz.abs() < l / 2.0
            };
            let deck_y = move |x: f64, z: f64| {
                let (lx, lz) = loc(x, z);
                8.0 + heave - sp * lz + sr * lx
            };
            let gy = move |x: f64, z: f64| if on(x, z) { deck_y(x, z) } else { 0.0 };
            let wa = move |x: f64, z: f64| !on(x, z);
            let sv = move |x: f64, z: f64| if on(x, z) { Some(Surf { vx, vz, w: 0.0, cx, cz }) } else { None };
            f(&Env {
                ground: Ground { ground_y: &gy, water: Some(&wa), surf_vel: Some(&sv) },
                mods: None,
                rho,
                floats: false,
            })
        }
        k => panic!("env {k}"),
    }
}

fn bools2(v: &Value) -> [bool; 2] {
    let a = v.as_array().unwrap();
    [b(&a[0]), b(&a[1])]
}
fn nums2(v: &Value) -> [f64; 2] {
    let a = f64s(v);
    [a[0], a[1]]
}
fn st(v: &Value) -> &'static str {
    play::st(v)
}
fn dmg_event(e: &Value) -> ngc_air::rotary::ch46damage::DmgEvent {
    ngc_air::rotary::ch46damage::DmgEvent {
        e: st(&e["e"]),
        k: e["k"].as_u64().map(|k| k as usize),
        id: e["id"].as_str().map(|_| st(&e["id"])),
    }
}
fn dmg_event_json(e: &ngc_air::rotary::ch46damage::DmgEvent) -> Value {
    let mut o = Map::new();
    o.insert("e".into(), json!(e.e));
    if let Some(k) = e.k {
        o.insert("k".into(), json!(k));
    }
    if let Some(id) = e.id {
        o.insert("id".into(), json!(id));
    }
    Value::Object(o)
}
fn ctl_of(c: &Value) -> ngc_air::rotary::ch46::Ctl {
    ngc_air::rotary::ch46::Ctl {
        coll: opt(&c["coll"]),
        lon: opt(&c["lon"]),
        lat: opt(&c["lat"]),
        ped: opt(&c["ped"]),
        sas: c["sas"].as_bool(),
        brake: opt(&c["brake"]),
        beep: opt(&c["beep"]).unwrap_or(0.0),
        ecl: [opt(&c["ecl0"]), opt(&c["ecl1"])],
        start: [c["start0"].as_bool().unwrap_or(false), c["start1"].as_bool().unwrap_or(false)],
        eng: [c["eng0"].as_bool(), c["eng1"].as_bool()],
        rbrake: c["rbrake"].as_bool().unwrap_or(false),
    }
}
fn ctl_json(c: &ngc_air::rotary::ch46::Ctl) -> Value {
    let mut o = Map::new();
    for (k, v) in [
        ("coll", c.coll),
        ("lon", c.lon),
        ("lat", c.lat),
        ("ped", c.ped),
        ("brake", c.brake),
        ("ecl0", c.ecl[0]),
        ("ecl1", c.ecl[1]),
    ] {
        if let Some(v) = v {
            o.insert(k.into(), json!(v));
        }
    }
    if let Some(s) = c.sas {
        o.insert("sas".into(), json!(s));
    }
    o.insert("rbrake".into(), json!(c.rbrake));
    o.insert("start0".into(), json!(c.start[0]));
    o.insert("start1".into(), json!(c.start[1]));
    for (k, v) in [("eng0", c.eng[0]), ("eng1", c.eng[1])] {
        if let Some(v) = v {
            o.insert(k.into(), json!(v));
        }
    }
    if c.beep != 0.0 {
        o.insert("beep".into(), json!(c.beep));
    }
    Value::Object(o)
}

fn load(s: &Value) -> Ch46Play {
    let mut p = Ch46Play::new(9.81);
    let mut sim = load_sim(&s["S"]);
    sim.events = s["S"]["events"].as_array().unwrap().iter().map(st).collect();
    p.s = sim;
    let n = |k: &str| f64_of(&s[k]);
    p.fuel = n("fuel");
    p.ramp = n("ramp");
    p.ramp_cmd = n("rampCmd");
    p.marines = n("marines");
    p.light = b(&s["light"]);
    p.alive = b(&s["alive"]);
    p.dead = s["dead"].as_str().unwrap().into();
    p.events = s["events"].as_array().unwrap().iter().map(st).collect();
    p.stick_used = b(&s["stickUsed"]);
    let y = &s["sys"];
    p.sys = Sys {
        bat: b(&y["bat"]),
        apu: Apu::parse(y["apu"].as_str().unwrap()),
        apu_t: f64_of(&y["apuT"]),
        gens: bools2(&y["gen"]),
        ecl: nums2(&y["ecl"]),
        start: bools2(&y["start"]),
        rbrake: b(&y["rbrake"]),
        pbrake: b(&y["pbrake"]),
        sas: b(&y["sas"]),
        afcs: b(&y["afcs"]),
        volts: f64_of(&y["volts"]),
        util_psi: f64_of(&y["utilPsi"]),
        cautions: y["cautions"].as_array().unwrap().iter().map(st).collect(),
        mc_seen: y["mcSeen"].as_array().unwrap().iter().map(st).collect(),
        master: b(&y["master"]),
        auto: y["auto"].as_str().map(Auto::parse),
        auto_t: f64_of(&y["autoT"]),
        g1: y["g1"].as_bool(),
        g2: y["g2"].as_bool(),
        rpm_warn: y["rpmWarn"].as_bool(),
    };
    for (i, h) in f64s(&s["hp"]).into_iter().enumerate() {
        p.hp[i] = h;
    }
    p.ctl = ctl_of(&s["ctl"]);
    let r = &s["raw"];
    p.raw = Raw { cx: f64_of(&r["cx"]), cy: f64_of(&r["cy"]), ped: f64_of(&r["ped"]), coll: f64_of(&r["coll"]) };
    p.source = s["source"].as_str().unwrap().into();
    p.trim_x = n("trimX");
    p.trim_y = n("trimY");
    let i = &s["I"];
    p.i = AfcsI {
        lon: f64_of(&i["lon"]),
        lat: f64_of(&i["lat"]),
        ped: f64_of(&i["ped"]),
        th: f64_of(&i["th"]),
        ph: f64_of(&i["ph"]),
        hdg: opt(&i["hdg"]),
    };
    p.kb = Kb { x: f64_of(&s["kb"]["x"]), y: f64_of(&s["kb"]["y"]), p: f64_of(&s["kb"]["p"]) };
    p.coll = n("coll");
    p.coll_hotas = s["collSrc"] == "hotas";
    p.last_hw = opt(&s["lastHw"]);
    p.strike = s["strike"].as_str().map(|_| st(&s["strike"]));
    p.max_sink = n("maxSink");
    p.deck_rel = b(&s["deckRel"]);
    p.afcs_pref = s["afcsPref"].as_bool();
    p.marine_hits = opt(&s["marineHits"]);
    let pr = &s["press"];
    p.press = if pr == "undefined" {
        None
    } else if pr.is_null() {
        Some(None)
    } else {
        Some(Some(Press {
            afcs: b(&pr["afcs"]),
            trim: b(&pr["trim"]),
            light: b(&pr["light"]),
            view: b(&pr["view"]),
            ramp: b(&pr["ramp"]),
        }))
    };
    let d = &s["dmg"];
    p.dmg.fire = nums2(&d["fire"]);
    p.dmg.fire_t = nums2(&d["fireT"]);
    p.dmg.bottles = f64_of(&d["bottles"]);
    p.dmg.events = d["events"].as_array().unwrap().iter().map(dmg_event).collect();
    p.dmg.sync_gone = b(&d["syncGone"]);
    p.dmg_rng = d["rng"].as_u64().map(|a| Mulberry32::new(a as u32));
    p.dmg_events = s["dmgEvents"].as_array().unwrap().iter().map(dmg_event).collect();
    // the negative zeros JSON dropped
    for z in s["negz"].as_array().unwrap() {
        let z = z.as_str().unwrap();
        let (k, f) = z.split_once('.').unwrap();
        let bd = &mut p.s.body;
        match (k, f) {
            ("pos", i) => bd.pos[i.parse::<usize>().unwrap()] = -0.0,
            ("vel", i) => bd.vel[i.parse::<usize>().unwrap()] = -0.0,
            ("q", i) => bd.q[i.parse::<usize>().unwrap()] = -0.0,
            ("w", i) => bd.w[i.parse::<usize>().unwrap()] = -0.0,
            ("c", "coll") => p.s.c.coll = -0.0,
            ("c", "lon") => p.s.c.lon = -0.0,
            ("c", "lat") => p.s.c.lat = -0.0,
            ("c", "ped") => p.s.c.ped = -0.0,
            ("I", "lon") => p.i.lon = -0.0,
            ("I", "lat") => p.i.lat = -0.0,
            ("I", "ped") => p.i.ped = -0.0,
            ("I", "th") => p.i.th = -0.0,
            ("I", "ph") => p.i.ph = -0.0,
            ("I", "hdg") => p.i.hdg = Some(-0.0),
            ("kb", "x") => p.kb.x = -0.0,
            ("kb", "y") => p.kb.y = -0.0,
            ("kb", "p") => p.kb.p = -0.0,
            ("raw", "cx") => p.raw.cx = -0.0,
            ("raw", "cy") => p.raw.cy = -0.0,
            ("raw", "ped") => p.raw.ped = -0.0,
            ("raw", "coll") => p.raw.coll = -0.0,
            o => panic!("negz {o:?}"),
        }
    }
    p
}

/// The layer's state in the shape of the exporter's `pstate` (without `S` and `negz`).
fn state_json(p: &Ch46Play) -> Value {
    let y = &p.sys;
    json!({
        "fuel": p.fuel, "ramp": p.ramp, "rampCmd": p.ramp_cmd, "marines": p.marines, "light": p.light, "alive": p.alive,
        "dead": p.dead, "events": p.events, "stickUsed": p.stick_used,
        "sys": { "bat": y.bat, "apu": y.apu.as_str(), "apuT": y.apu_t, "gen": y.gens, "ecl": y.ecl, "start": y.start,
            "rbrake": y.rbrake, "pbrake": y.pbrake, "sas": y.sas, "afcs": y.afcs, "volts": y.volts, "utilPsi": y.util_psi,
            "cautions": y.cautions, "mcSeen": y.mc_seen, "master": y.master, "auto": y.auto.map(|a| a.as_str()),
            "autoT": y.auto_t, "g1": y.g1, "g2": y.g2, "rpmWarn": y.rpm_warn },
        "hp": p.hp, "ctl": ctl_json(&p.ctl),
        "raw": { "cx": p.raw.cx, "cy": p.raw.cy, "ped": p.raw.ped, "coll": p.raw.coll },
        "source": p.source, "trimX": p.trim_x, "trimY": p.trim_y,
        "I": { "lon": p.i.lon, "lat": p.i.lat, "ped": p.i.ped, "th": p.i.th, "ph": p.i.ph, "hdg": p.i.hdg },
        "kb": { "x": p.kb.x, "y": p.kb.y, "p": p.kb.p }, "coll": p.coll, "collSrc": if p.coll_hotas { "hotas" } else { "kb" },
        "lastHw": p.last_hw, "strike": p.strike, "maxSink": p.max_sink, "deckRel": p.deck_rel, "afcsPref": p.afcs_pref,
        "marineHits": p.marine_hits,
        "press": match p.press { None => json!("undefined"), Some(None) => Value::Null,
            Some(Some(x)) => json!({ "afcs": x.afcs, "trim": x.trim, "light": x.light, "view": x.view, "ramp": x.ramp }) },
        "dmg": { "fire": p.dmg.fire, "fireT": p.dmg.fire_t, "bottles": p.dmg.bottles,
            "events": p.dmg.events.iter().map(dmg_event_json).collect::<Vec<_>>(), "syncGone": p.dmg.sync_gone,
            "rng": p.dmg_rng.as_ref().map(|g| g.state()) },
        "dmgEvents": p.dmg_events.iter().map(dmg_event_json).collect::<Vec<_>>(),
    })
}
fn panel_json(q: &Ch46Panel) -> Value {
    let s = &q.sw;
    json!({ "ias": q.ias, "alt": q.alt, "vsi": q.vsi, "pitch": q.pitch, "roll": q.roll, "hdg": q.hdg, "agl": q.agl,
        "landed": q.landed, "nr": q.nr, "n1": q.n1, "n2": q.n2, "tq": q.tq, "slip": q.slip, "turn": q.turn,
        "fuelLb": q.fuel_lb, "fuelPct": q.fuel_pct, "volts": q.volts, "utilPsi": q.util_psi, "cautions": q.cautions,
        "master": q.master, "rpmWarn": q.rpm_warn, "avionics": q.avionics,
        "sw": { "bat": s.bat, "apu": s.apu.as_str(), "gen1": s.gens[0], "gen2": s.gens[1], "ecl1": s.ecl[0], "ecl2": s.ecl[1],
            "start1": s.start[0], "start2": s.start[1], "rbrake": s.rbrake, "pbrake": s.pbrake, "sas": s.sas, "afcs": s.afcs,
            "light": s.light, "ramp": s.ramp },
        "ctl": { "cx": q.ctl[0], "cy": q.ctl[1], "pedal": q.ctl[2], "coll": q.ctl[3] }, "vrs": q.vrs, "stall": q.stall })
}

/// The flight model's numbers and flags against the recorded `S`.
fn sim_cmp(acc: &mut Acc, got: &Ch46, want: &Value, at: &str) {
    let mut w = load_sim(want);
    w.events = want["events"].as_array().unwrap().iter().map(st).collect();
    let (gn, wn) = (nums(got), nums(&w));
    acc.eq(gn.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), wn.iter().map(|x| x.0.clone()).collect(), || {
        format!("{at} S fields")
    });
    for ((k, x), (_, y)) in gn.iter().zip(&wn) {
        acc.num(*x, *y, || format!("{at} S.{k}"));
    }
    let flags = |c: &Ch46| {
        format!(
            "{:?}",
            (
                c.landed,
                c.dead,
                c.eng.map(|e| (e.on, e.ok, e.lit)),
                c.sas,
                c.body.landed,
                c.body.wet,
                c.body.obstructed,
                c.body.was_down,
                c.body.touch.is_some(),
                &c.events,
                &c.mods
            )
        )
    };
    acc.eq(flags(got), flags(&w), || format!("{at} S flags"));
}

/// `Math.random` answered from the record; the port must draw exactly as many.
struct Dice {
    q: RefCell<VecDeque<f64>>,
    extra: RefCell<usize>,
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/ch46play.json");
    let mut acc = Acc::new("ch46play (state after, results, dice)", Tol::DEFAULT);
    let (mut n, mut by_fn) = (0usize, std::collections::BTreeMap::<String, usize>::new());
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = c["fn"].as_str().unwrap();
            *by_fn.entry(f.to_string()).or_default() += 1;
            let at = format!("{name}#{k} {f}");
            let mut p = load(&c["before"]);
            let args = c["args"].as_array().unwrap();
            let dice = Dice { q: RefCell::new(f64s(&c["draws"]).into()), extra: RefCell::new(0) };
            let mut rnd = || match dice.q.borrow_mut().pop_front() {
                Some(r) => r,
                None => {
                    *dice.extra.borrow_mut() += 1;
                    0.5
                }
            };
            let inp = &c["in"];
            let ret: Value = match f {
                "read" => {
                    let keys = play::keys(&inp["keys"]);
                    let hw = if inp["hw"].is_null() { None } else { Some(play::hotas(&inp["hw"])) };
                    let ctl = if inp["env"].is_null() {
                        p.read(f64_of(&args[0]), &keys, hw.as_ref(), None)
                    } else {
                        with_env(&inp["env"], |env| p.read(f64_of(&args[0]), &keys, hw.as_ref(), Some(env)))
                    };
                    ctl_json(&ctl)
                }
                "step" => {
                    let ctl = ctl_of(&args[2]);
                    let ev = with_env(&inp["env"], |env| p.step(f64_of(&args[0]), env, Some(&ctl), &mut rnd));
                    json!(ev)
                }
                "toggle" => match p.toggle(args[0].as_str().unwrap()) {
                    Some(Toggled::B(x)) => json!(x),
                    Some(Toggled::N(x)) => json!(x),
                    None => Value::Null,
                },
                "hurt" => {
                    let a = args.get(1).unwrap_or(&Value::Null);
                    let at = if a.is_string() {
                        HitAt::Part(a.as_str().unwrap())
                    } else if a.is_array() {
                        let v = f64s(a);
                        HitAt::Point([v[0], v[1], v[2]])
                    } else {
                        HitAt::Random
                    };
                    let i = p.hurt(f64_of(&args[0]), at, &mut rnd);
                    json!(ngc_air::rotary::ch46damage::CH46_DMG_PARTS[i].id)
                }
                "repair" => json!(p.repair(f64_of(&args[0]))),
                "damaged" => json!(p.damaged()),
                "panel" => panel_json(&p.panel()),
                "extinguish" => json!(p.extinguish(&mut rnd)),
                "quickStart" => {
                    p.quick_start();
                    Value::Null
                }
                "shutdown" => {
                    p.shutdown();
                    Value::Null
                }
                "setCollective" => {
                    p.set_collective(f64_of(&args[0]));
                    Value::Null
                }
                "sync" => {
                    p.sync_afcs();
                    Value::Null
                }
                o => panic!("fn {o}"),
            };
            acc.eq(dice.q.borrow().len() + *dice.extra.borrow(), 0, || format!("{at} dice left / extra"));
            acc.json(&ret, &c["ret"], &format!("{at} ret"));
            let mut want = c["after"].clone();
            let ws = want.as_object_mut().unwrap().remove("S").unwrap();
            want.as_object_mut().unwrap().remove("negz");
            acc.json(&state_json(&p), &want, &at);
            sim_cmp(&mut acc, &p.s, &ws, &at);
        }
    }
    println!("{n} recorded calls: {by_fn:?}");
    assert!(acc.report(), "ch46play differs from the JS");
}
