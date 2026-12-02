//! The SR-71A player layer's state as the exporters write it (tools/golden/air/_support/sr71snap.mjs): the loaders
//! and the JSON views shared by sr71play_golden.rs and sr71craft_golden.rs.
#![allow(dead_code)]

#[path = "../play/mod.rs"]
pub mod play;
pub use ngc_air::sr71::*;
pub use ngc_air::sr71damage::{SR71_ANNUNC, Sr71Damage, Sr71DmgEvent, Sr71Geo, Sr71Mods};
pub use ngc_core::rng::Mulberry32;
pub use ngc_core::three::{Quaternion, Vector3};
pub use ngc_golden::{Acc, Value, f64_of, f64s};
pub use ngc_models_air::sr71geo::G;
pub use serde_json::json;

// ---------------------------------------------------------------- from sr71_golden.rs
pub fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
pub fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("expected a bool, found {v}"))
}
pub fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
pub fn arr<const N: usize>(v: &Value) -> [f64; N] {
    let a = f64s(v);
    std::array::from_fn(|i| a[i])
}
pub fn arrb(v: &Value) -> [bool; 2] {
    [b(&v[0]), b(&v[1])]
}
pub fn pitch_mode(v: &Value) -> Option<ApPitch> {
    match v.as_str()? {
        "att" => Some(ApPitch::Att),
        "keas" => Some(ApPitch::Keas),
        "mach" => Some(ApPitch::Mach),
        "alt" => Some(ApPitch::Alt),
        p => panic!("ap pitch {p}"),
    }
}
pub fn load_sim(s: &Value) -> Sr71 {
    let mut a = Sr71::new(9.80665, 0);
    a.pos = v3(&s["pos"]);
    a.vel = v3(&s["vel"]);
    let q = f64s(&s["q"]);
    a.q = Quaternion::new(q[0], q[1], q[2], q[3]);
    a.w = v3(&s["w"]);
    let n = |k: &str| f64_of(&s[k]);
    let sf = &s["surf"];
    a.surf = Surf {
        elev_l: f64_of(&sf["elevL"]),
        elev_r: f64_of(&sf["elevR"]),
        pitch: f64_of(&sf["pitch"]),
        roll: f64_of(&sf["roll"]),
        rud: f64_of(&sf["rud"]),
    };
    a.wow = arr(&s["wow"]);
    a.slip = arr(&s["slip"]);
    a.strut = arr(&s["strut"]);
    a.chute = match s["chute"].as_str().unwrap() {
        "stowed" => Chute::Stowed,
        "deployed" => Chute::Deployed,
        "failed" => Chute::Failed,
        "jettisoned" => Chute::Jettisoned,
        c => panic!("chute {c}"),
    };
    a.on_ground = b(&s["onGround"]);
    a.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "crash" => Some("crash"),
        "ditch" => Some("ditch"),
        d => panic!("dead {d}"),
    };
    a.spike_auto = s["spikeMode"].as_str().unwrap() == "auto";
    a.spike_manual = arr(&s["spikeManual"]);
    a.restart_arm = b(&s["restartArm"]);
    a.sas = [b(&s["sas"]["pitch"]), b(&s["sas"]["roll"]), b(&s["sas"]["yaw"])];
    a.limiter = b(&s["limiter"]);
    a.rand = Rand::Mulberry(Mulberry32::new(s["rng"].as_u64().unwrap() as u32));
    let ap = &s["ap"];
    a.ap = Ap {
        on: b(&ap["on"]),
        pitch: pitch_mode(&ap["pitch"]).unwrap(),
        roll_hdg: ap["roll"].as_str().unwrap() == "hdg",
        keas: f64_of(&ap["keas"]),
        mach: f64_of(&ap["mach"]),
        alt: f64_of(&ap["alt"]),
        hdg: f64_of(&ap["hdg"]),
        att: f64_of(&ap["att"]),
        bank: f64_of(&ap["bank"]),
        i: f64_of(&ap["I"]),
        last: pitch_mode(&ap["last"]),
        g: opt(&ap["g"]),
        k_prev: opt(&ap["kPrev"]),
        k_dot: opt(&ap["kDot"]),
        m_prev: opt(&ap["mPrev"]),
        m_dot: opt(&ap["mDot"]),
    };
    for (k, x) in [
        ("fuel", &mut a.fuel),
        ("trim", &mut a.trim),
        ("gear", &mut a.gear),
        ("gearCmd", &mut a.gear_cmd),
        ("canopy", &mut a.canopy),
        ("canopyCmd", &mut a.canopy_cmd),
        ("steer", &mut a.steer),
        ("alpha", &mut a.alpha),
        ("beta", &mut a.beta),
        ("tas", &mut a.tas),
        ("eas", &mut a.eas),
        ("kias", &mut a.kias),
        ("keas", &mut a.keas),
        ("mach", &mut a.mach),
        ("qbar", &mut a.qbar),
        ("nz", &mut a.nz),
        ("ny", &mut a.ny),
        ("rho", &mut a.rho),
        ("sigma", &mut a.sigma),
        ("altFt", &mut a.alt_ft),
        ("isaT", &mut a.isa_t),
        ("cit", &mut a.cit),
        ("skinT", &mut a.skin_t),
        ("burst", &mut a.burst),
        ("leak", &mut a.leak),
        ("refuel", &mut a.refuel),
        ("tSim", &mut a.t_sim),
        ("wheelRot", &mut a.wheel_rot),
        ("nzMax", &mut a.nz_max),
        ("nzMin", &mut a.nz_min),
        ("overspeedT", &mut a.overspeed_t),
        ("damage", &mut a.damage),
    ] {
        *x = n(k);
    }
    a.gear_t = opt(&s["gearT"]);
    a.hard_t = opt(&s["hardT"]);
    a.chute_infl = opt(&s["chuteInfl"]);
    a.over_g = s["overG"].as_bool();
    a.os_ev = s["osEv"].as_bool();
    a.tyre_ev = s["tyreEv"].as_bool();
    a.force_unstart = s["forceUnstart"].as_u64().map(|k| k as usize);
    if s["dm"].is_object() {
        let d = &s["dm"];
        a.dm = Some(Dm {
            thrust: arr(&d["thrust"]),
            unstart_hz: arr(&d["unstartHz"]),
            spike_stuck: arrb(&d["spikeStuck"]),
            no_restart: arrb(&d["noRestart"]),
            egt: arr(&d["egt"]),
            rate: f64_of(&d["rate"]),
            gear_rate: f64_of(&d["gearRate"]),
            steer: b(&d["steer"]),
            brakes: f64_of(&d["brakes"]),
            gear_tol: f64_of(&d["gearTol"]),
            chute_bad: b(&d["chuteBad"]),
            drag: f64_of(&d["drag"]),
        });
    }
    for (k, e) in s["eng"].as_array().unwrap().iter().enumerate() {
        let x = &mut a.eng[k];
        let n = |k: &str| f64_of(&e[k]);
        *x = Engine {
            n: n("n"),
            ab: n("ab"),
            run: b(&e["run"]),
            start: n("start"),
            thrust: n("thrust"),
            ff: n("ff"),
            egt: n("egt"),
            nozzle: n("nozzle"),
            spike: n("spike"),
            bypass: n("bypass"),
            unstart: n("unstart"),
            restart: n("restart"),
            cit: n("cit"),
            over_t: n("overT"),
            damaged: n("damaged"),
            thr: n("thr"),
            ab_fill: opt(&e["abFill"]),
            lit: e["lit"].as_bool(),
            calm: opt(&e["calm"]),
        };
    }
    a
}
pub fn nums(a: &Sr71) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = vec![];
    let mut p = |k: &str, x: f64| v.push((k.into(), x));
    for (k, x) in [("pos", a.pos), ("vel", a.vel), ("w", a.w)] {
        p(&format!("{k}.x"), x.x);
        p(&format!("{k}.y"), x.y);
        p(&format!("{k}.z"), x.z);
    }
    for (k, x) in [
        ("q.x", a.q.x),
        ("q.y", a.q.y),
        ("q.z", a.q.z),
        ("q.w", a.q.w),
        ("elevL", a.surf.elev_l),
        ("elevR", a.surf.elev_r),
        ("surf.pitch", a.surf.pitch),
        ("surf.roll", a.surf.roll),
        ("surf.rud", a.surf.rud),
        ("fuel", a.fuel),
        ("trim", a.trim),
        ("gear", a.gear),
        ("gearCmd", a.gear_cmd),
        ("canopy", a.canopy),
        ("steer", a.steer),
        ("alpha", a.alpha),
        ("beta", a.beta),
        ("tas", a.tas),
        ("eas", a.eas),
        ("kias", a.kias),
        ("keas", a.keas),
        ("mach", a.mach),
        ("qbar", a.qbar),
        ("nz", a.nz),
        ("ny", a.ny),
        ("rho", a.rho),
        ("sigma", a.sigma),
        ("altFt", a.alt_ft),
        ("isaT", a.isa_t),
        ("cit", a.cit),
        ("skinT", a.skin_t),
        ("burst", a.burst),
        ("leak", a.leak),
        ("tSim", a.t_sim),
        ("wheelRot", a.wheel_rot),
        ("nzMax", a.nz_max),
        ("nzMin", a.nz_min),
        ("overspeedT", a.overspeed_t),
        ("damage", a.damage),
        ("ap.I", a.ap.i),
    ] {
        p(k, x);
    }
    for i in 0..3 {
        p(&format!("wow{i}"), a.wow[i]);
        p(&format!("slip{i}"), a.slip[i]);
        p(&format!("strut{i}"), a.strut[i]);
    }
    for (k, x) in [
        ("gearT", a.gear_t),
        ("hardT", a.hard_t),
        ("chuteInfl", a.chute_infl),
        ("ap.g", a.ap.g),
        ("ap.kPrev", a.ap.k_prev),
        ("ap.kDot", a.ap.k_dot),
        ("ap.mPrev", a.ap.m_prev),
        ("ap.mDot", a.ap.m_dot),
    ] {
        if let Some(x) = x {
            p(k, x);
        }
    }
    for (i, e) in a.eng.iter().enumerate() {
        for (k, x) in [
            ("n", e.n),
            ("ab", e.ab),
            ("start", e.start),
            ("thrust", e.thrust),
            ("ff", e.ff),
            ("egt", e.egt),
            ("nozzle", e.nozzle),
            ("spike", e.spike),
            ("bypass", e.bypass),
            ("unstart", e.unstart),
            ("restart", e.restart),
            ("cit", e.cit),
            ("overT", e.over_t),
            ("damaged", e.damaged),
            ("thr", e.thr),
        ] {
            p(&format!("eng{i}.{k}"), x);
        }
        for (k, x) in [("abFill", e.ab_fill), ("calm", e.calm)] {
            if let Some(x) = x {
                p(&format!("eng{i}.{k}"), x);
            }
        }
    }
    v
}
pub type Flags = (
    bool,
    Option<&'static str>,
    Chute,
    Option<ApPitch>,
    [Option<bool>; 3],
    Option<usize>,
    u32,
    Vec<(bool, Option<bool>)>,
);
pub fn flags(a: &Sr71) -> Flags {
    let rng = match &a.rand {
        Rand::Mulberry(r) => r.state(),
        Rand::Const(_) => 0,
    };
    (
        a.on_ground,
        a.dead,
        a.chute,
        a.ap.last,
        [a.over_g, a.os_ev, a.tyre_ev],
        a.force_unstart,
        rng,
        a.eng.iter().map(|e| (e.run, e.lit)).collect(),
    )
}
pub fn ctl_of(c: &Value) -> Ctl {
    Ctl {
        pitch: opt(&c["pitch"]).unwrap_or(0.0),
        roll: opt(&c["roll"]).unwrap_or(0.0),
        yaw: opt(&c["yaw"]).unwrap_or(0.0),
        throttle: if c["throttle"].is_array() { Some(arr::<2>(&c["throttle"])) } else { None },
        brake_l: opt(&c["brakeL"]).unwrap_or(0.0),
        brake_r: opt(&c["brakeR"]).unwrap_or(0.0),
        trim_rate: opt(&c["trimRate"]).unwrap_or(0.0),
    }
}
/// An event as (name, engine, value, second value, third value, hull point).
pub type Ev = (String, Option<usize>, Option<f64>, Option<f64>, Option<f64>, Option<usize>);
pub fn ev_of(e: &Value) -> Ev {
    let name = e["e"].as_str().unwrap().to_string();
    let (v1, v2, v3) = match name.as_str() {
        "touchdown" => (opt(&e["vg"]), opt(&e["vy"]), opt(&e["kias"])),
        "airborne" => (None, None, opt(&e["kias"])),
        "overstress" => (opt(&e["g"]), None, None),
        "hardland" => (opt(&e["vy"]), None, None),
        _ => (None, None, None),
    };
    (name, e["k"].as_u64().map(|x| x as usize), v1, v2, v3, e["i"].as_u64().map(|x| x as usize))
}

// ---------------------------------------------------------------- from sr71damage_golden.rs
/// sr71geo.js's numbers, from the model crate's port.
pub fn geo() -> Sr71Geo {
    Sr71Geo {
        nac_bl: G::NAC_BL,
        nac_y: G::NAC_Y,
        nac_tilt: G::NAC_TILT,
        x_cg: G::X_CG,
        y_cg: G::Y_CG,
        chute_x: G::CHUTE_X,
    }
}
pub fn b2(v: &Value) -> [bool; 2] {
    let a = v.as_array().unwrap();
    let t = |x: &Value| x.as_bool().unwrap_or_else(|| f64_of(x) != 0.0);
    [t(&a[0]), t(&a[1])]
}
pub fn f2(v: &Value) -> [f64; 2] {
    let a = f64s(v);
    [a[0], a[1]]
}
pub fn f4(v: &Value) -> [f64; 4] {
    let a = f64s(v);
    [a[0], a[1], a[2], a[3]]
}
pub fn ev_json(e: &Sr71DmgEvent) -> Value {
    match e {
        Sr71DmgEvent::Hit(p) => json!({ "e": "hit", "part": p }),
        Sr71DmgEvent::Fire(k) => json!({ "e": "fire", "k": k }),
        Sr71DmgEvent::FireOut(k) => json!({ "e": "fireOut", "k": k }),
        Sr71DmgEvent::Flameout(k, s) => {
            json!({ "e": "flameout", "k": k, "why": if *s { "shutoff" } else { "damage" } })
        }
        Sr71DmgEvent::Shutoff(k) => json!({ "e": "shutoff", "k": k }),
        Sr71DmgEvent::ShutoffOpen(k) => json!({ "e": "shutoffOpen", "k": k }),
        Sr71DmgEvent::ApOff => json!({ "e": "apOff" }),
        Sr71DmgEvent::AnsFail => json!({ "e": "ansFail" }),
    }
}
pub fn dev_of(v: &Value) -> Sr71DmgEvent {
    let k = || v["k"].as_u64().unwrap() as usize;
    match v["e"].as_str().unwrap() {
        "hit" => Sr71DmgEvent::Hit(v["part"].as_str().unwrap().into()),
        "fire" => Sr71DmgEvent::Fire(k()),
        "fireOut" => Sr71DmgEvent::FireOut(k()),
        "flameout" => Sr71DmgEvent::Flameout(k(), v["why"] == "shutoff"),
        "shutoff" => Sr71DmgEvent::Shutoff(k()),
        "shutoffOpen" => Sr71DmgEvent::ShutoffOpen(k()),
        "apOff" => Sr71DmgEvent::ApOff,
        "ansFail" => Sr71DmgEvent::AnsFail,
        e => panic!("event {e}"),
    }
}
pub fn dm_json(d: &Dm) -> serde_json::Map<String, Value> {
    let v = json!({ "thrust": d.thrust, "egt": d.egt, "unstartHz": d.unstart_hz, "spikeStuck": d.spike_stuck, "noRestart": d.no_restart,
        "rate": d.rate, "gearRate": d.gear_rate, "gearTol": d.gear_tol, "chuteBad": d.chute_bad, "brakes": d.brakes, "steer": d.steer, "drag": d.drag });
    v.as_object().unwrap().clone()
}
pub fn mods_json(m: &Sr71Mods) -> Value {
    let mut o = dm_json(&m.dm);
    for (k, v) in [
        ("reconK", json!(m.recon_k)),
        ("navErr", json!(m.nav_err)),
        ("bus", json!(m.bus)),
        ("power", json!(m.power)),
        ("apOk", json!(m.ap_ok)),
        ("ansOk", json!(m.ans_ok)),
        ("oil", json!(m.oil)),
        ("hydP", json!(m.hyd_p)),
    ] {
        o.insert(k.into(), v);
    }
    Value::Object(o)
}
pub fn dm_of(v: &Value) -> Dm {
    let bb = |x: &Value| b2(x);
    Dm {
        thrust: f2(&v["thrust"]),
        egt: f2(&v["egt"]),
        unstart_hz: f2(&v["unstartHz"]),
        spike_stuck: bb(&v["spikeStuck"]),
        no_restart: bb(&v["noRestart"]),
        rate: f64_of(&v["rate"]),
        gear_rate: f64_of(&v["gearRate"]),
        gear_tol: f64_of(&v["gearTol"]),
        chute_bad: v["chuteBad"].as_bool().unwrap(),
        brakes: f64_of(&v["brakes"]),
        steer: v["steer"].as_bool().unwrap(),
        drag: f64_of(&v["drag"]),
    }
}
pub fn d_json(d: &Sr71Damage, r: &Mulberry32) -> Value {
    json!({
        "hp": d.c.hp, "fire": d.fire.map(|f| if f { 1 } else { 0 }), "fireT": d.fire_t, "shutoff": d.shutoff, "hydQ": d.hyd_q, "hydP": d.hyd_p,
        "ln2": d.ln2, "tankP": d.tank_p, "gen": d.gens, "batt": d.batt, "cabinAlt": d.cabin_alt, "oil": d.oil, "derich": d.derich,
        "events": d.events.iter().map(ev_json).collect::<Vec<_>>(), "mods": d.mods.as_ref().map(mods_json), "caution": d.caution,
        "warning": d.warning, "cautionAck": d.caution_ack, "warningAck": d.warning_ack, "lit": d.lit, "leak": d.leak, "key": d.key,
        "warn": d.warn_mem, "last": d.c.last.map(|i| d.c.table[i].id.clone()), "rng": r.state(),
    })
}
pub fn s_json(a: &Sr71, d: &Sr71Damage, rec: &Value) -> Value {
    // the JS's A.dm is the model's mods object (the cockpit's fields included); before the first update the sim's own
    let dm = match (&a.dm, &d.mods) {
        (Some(x), Some(m)) if *x == m.dm => mods_json(m),
        (Some(x), _) => Value::Object(dm_json(x)),
        (None, _) => Value::Null,
    };
    let _ = rec;
    json!({
        "damage": a.damage, "mach": a.mach, "eng": a.eng.iter().map(|e| json!({ "run": e.run, "start": e.start, "n": e.n, "egt": e.egt })).collect::<Vec<_>>(),
        "fuel": a.fuel, "sas": a.sas, "ap": { "on": a.ap.on, "roll": if a.ap.roll_hdg { "hdg" } else { "att" }, "bank": a.ap.bank },
        "altFt": a.alt_ft, "onGround": a.on_ground, "canopy": a.canopy, "gearCmd": a.gear_cmd, "gear": a.gear, "dm": dm,
    })
}
pub fn load_dmg(s: &Value) -> (Sr71Damage, Sr71, Mulberry32) {
    let dv = &s["D"];
    let sv = &s["S"];
    let mut d = Sr71Damage::new(&geo());
    d.c.hp = f64s(&dv["hp"]);
    d.fire = b2(&dv["fire"]);
    d.fire_t = f2(&dv["fireT"]);
    d.shutoff = b2(&dv["shutoff"]);
    d.hyd_q = f4(&dv["hydQ"]);
    d.hyd_p = f4(&dv["hydP"]);
    d.ln2 = f64_of(&dv["ln2"]);
    d.tank_p = f64_of(&dv["tankP"]);
    d.gens = b2(&dv["gen"]);
    d.batt = f64_of(&dv["batt"]);
    d.cabin_alt = f64_of(&dv["cabinAlt"]);
    d.oil = f2(&dv["oil"]);
    d.derich = b2(&dv["derich"]);
    d.events = dv["events"].as_array().unwrap().iter().map(dev_of).collect();
    let m = &dv["mods"];
    d.mods = if m.is_object() {
        Some(Sr71Mods {
            dm: dm_of(m),
            recon_k: f64_of(&m["reconK"]),
            nav_err: opt(&m["navErr"]),
            bus: m["bus"].as_bool().unwrap(),
            power: m["power"].as_bool().unwrap(),
            ap_ok: m["apOk"].as_bool().unwrap(),
            ans_ok: m["ansOk"].as_bool().unwrap(),
            oil: f2(&m["oil"]),
            hyd_p: f4(&m["hydP"]),
        })
    } else {
        None
    };
    d.caution = dv["caution"].as_bool().unwrap();
    d.warning = dv["warning"].as_bool().unwrap();
    d.caution_ack = dv["cautionAck"].as_bool().unwrap();
    d.warning_ack = dv["warningAck"].as_bool().unwrap();
    d.lit = dv["lit"].as_array().unwrap().iter().map(|l| SR71_ANNUNC.iter().find(|a| a.0 == l).unwrap().0).collect();
    d.leak = opt(&dv["leak"]);
    d.key = dv["key"].as_str().map(String::from);
    d.warn_mem = dv["warn"].as_bool();
    d.c.last = dv["last"].as_str().map(|id| d.c.index(id).unwrap());
    let mut a = Sr71::new(9.80665, 1);
    a.damage = opt(&sv["damage"]).unwrap_or(0.0);
    a.mach = f64_of(&sv["mach"]);
    for (k, e) in sv["eng"].as_array().unwrap().iter().enumerate() {
        a.eng[k].run = e["run"].as_bool().unwrap();
        a.eng[k].start = f64_of(&e["start"]);
        a.eng[k].n = f64_of(&e["n"]);
        a.eng[k].egt = f64_of(&e["egt"]);
    }
    a.fuel = f64_of(&sv["fuel"]);
    let sas = sv["sas"].as_array().unwrap();
    a.sas = [sas[0].as_bool().unwrap(), sas[1].as_bool().unwrap(), sas[2].as_bool().unwrap()];
    a.ap.on = sv["ap"]["on"].as_bool().unwrap();
    a.ap.roll_hdg = sv["ap"]["roll"] == "hdg";
    a.ap.bank = f64_of(&sv["ap"]["bank"]);
    a.alt_ft = f64_of(&sv["altFt"]);
    a.on_ground = sv["onGround"].as_bool().unwrap();
    a.canopy = f64_of(&sv["canopy"]);
    a.gear_cmd = f64_of(&sv["gearCmd"]);
    a.gear = f64_of(&sv["gear"]);
    a.dm = if sv["dm"].is_object() { Some(dm_of(&sv["dm"])) } else { None };
    (d, a, Mulberry32::new(dv["rng"].as_u64().unwrap() as u32))
}

/// The damage model's state (sr71damage_golden.rs's loader without the generator: here it is `Math.random`).
pub fn load_d(dv: &Value) -> Sr71Damage {
    let mut d = Sr71Damage::new(&geo());
    d.c.hp = f64s(&dv["hp"]);
    d.fire = b2(&dv["fire"]);
    d.fire_t = f2(&dv["fireT"]);
    d.shutoff = b2(&dv["shutoff"]);
    d.hyd_q = f4(&dv["hydQ"]);
    d.hyd_p = f4(&dv["hydP"]);
    d.ln2 = f64_of(&dv["ln2"]);
    d.tank_p = f64_of(&dv["tankP"]);
    d.gens = b2(&dv["gen"]);
    d.batt = f64_of(&dv["batt"]);
    d.cabin_alt = f64_of(&dv["cabinAlt"]);
    d.oil = f2(&dv["oil"]);
    d.derich = b2(&dv["derich"]);
    d.events = dv["events"].as_array().unwrap().iter().map(dev_of).collect();
    let m = &dv["mods"];
    d.mods = if m.is_object() {
        Some(Sr71Mods {
            dm: dm_of(m),
            recon_k: f64_of(&m["reconK"]),
            nav_err: opt(&m["navErr"]),
            bus: m["bus"].as_bool().unwrap(),
            power: m["power"].as_bool().unwrap(),
            ap_ok: m["apOk"].as_bool().unwrap(),
            ans_ok: m["ansOk"].as_bool().unwrap(),
            oil: f2(&m["oil"]),
            hyd_p: f4(&m["hydP"]),
        })
    } else {
        None
    };
    d.caution = dv["caution"].as_bool().unwrap();
    d.warning = dv["warning"].as_bool().unwrap();
    d.caution_ack = dv["cautionAck"].as_bool().unwrap();
    d.warning_ack = dv["warningAck"].as_bool().unwrap();
    d.lit = dv["lit"].as_array().unwrap().iter().map(|l| SR71_ANNUNC.iter().find(|a| a.0 == l).unwrap().0).collect();
    d.leak = opt(&dv["leak"]);
    d.key = dv["key"].as_str().map(String::from);
    d.warn_mem = dv["warn"].as_bool();
    d.c.last = dv["last"].as_str().map(|id| d.c.index(id).unwrap());
    d
}

// ---------------------------------------------------------------- the layer
pub use ngc_air::sr71play::*;

pub fn tgt_of(t: &Value) -> ReconTarget {
    ReconTarget {
        x: f64_of(&t["x"]),
        y: f64_of(&t["y"]),
        z: f64_of(&t["z"]),
        kind: t["kind"].as_str().unwrap().into(),
        name: t["name"].as_str().unwrap().into(),
        u: t["u"].as_u64().unwrap(),
    }
}
pub fn tgt_json(t: &ReconTarget) -> Value {
    json!({ "x": t.x, "y": t.y, "z": t.z, "kind": t.kind, "name": t.name, "u": t.u })
}
pub fn site_of(s: &Value) -> SamSite {
    SamSite {
        x: f64_of(&s["x"]),
        y: f64_of(&s["y"]),
        z: f64_of(&s["z"]),
        name: s["name"].as_str().unwrap().into(),
        id: s["id"].as_u64().unwrap(),
    }
}
pub fn site_json(s: &SamSite) -> Value {
    json!({ "x": s.x, "y": s.y, "z": s.z, "name": s.name, "id": s.id })
}
pub fn vj(v: Vector3) -> Value {
    json!([v.x, v.y, v.z])
}

pub fn load(s: &Value) -> Sr71Play {
    let mut p = Sr71Play::new(&geo(), 0, None);
    p.a = load_sim(&s["A"]);
    // the last step's events stay on the sim (a frame with no step, after a loss, leaves them)
    p.a.events = s["A"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let (n, k, val, val2, val3, i) = ev_of(e);
            Event { e: Box::leak(n.into_boxed_str()), k, val, val2, val3, i }
        })
        .collect();
    p.dmg = load_d(&s["D"]);
    let n = |k: &str| f64_of(&s[k]);
    p.seat = s["seat"].as_u64().unwrap() as usize;
    p.view_cockpit = s["view"] == "cockpit";
    p.active = b(&s["active"]);
    p.alive = b(&s["alive"]);
    p.exists = b(&s["exists"]);
    p.thr = n("thr");
    p.thr_detent = b(&s["thrDetent"]);
    p.thr_hotas = s["thrSrc"].as_str().map(|x| x == "hotas");
    p.thr_last_hw = opt(&s["thrLastHw"]);
    p.kb.pitch = f64_of(&s["kb"]["pitch"]);
    p.kb.roll = f64_of(&s["kb"]["roll"]);
    p.kb.yaw = f64_of(&s["kb"]["yaw"]);
    p.ctl = ctl_of(&s["ctl"]);
    p.time_k = s["timeK"].as_u64().unwrap() as usize;
    p.lights = b(&s["lights"]);
    p.cart = n("cart");
    p.starting = b(&s["starting"]);
    p.def = b(&s["def"]);
    let r = &s["recon"];
    p.recon = Recon {
        on: b(&r["on"]),
        film: f64_of(&r["film"]),
        frames: f64_of(&r["frames"]),
        pass: if r["pass"].is_object() {
            let q = &r["pass"];
            Some(Pass {
                t0: f64_of(&q["t0"]),
                found: q["found"].as_array().unwrap().iter().map(tgt_of).collect(),
                seen: q["seen"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect(),
                x0: f64_of(&q["x0"]),
                z0: f64_of(&q["z0"]),
            })
        } else {
            None
        },
        seen: r["seen"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect(),
        last: f64_of(&r["last"]),
        swath: f64_of(&r["swath"]),
        ok: b(&r["ok"]),
        why: r["why"].as_str().unwrap().into(),
        marks: r["marks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|mk| Mark {
                x: f64_of(&mk["x"]),
                z: f64_of(&mk["z"]),
                kind: mk["kind"].as_str().unwrap().into(),
                name: mk["name"].as_str().unwrap().into(),
                u: mk["u"].as_u64().unwrap(),
                t: f64_of(&mk["t"]),
            })
            .collect(),
        trail: r["trail"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| TrailPt { x: f64_of(&q["x"]), z: f64_of(&q["z"]), t: f64_of(&q["t"]), on: b(&q["on"]) })
            .collect(),
        strips: r["strips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| Strip {
                x0: f64_of(&q["x0"]),
                z0: f64_of(&q["z0"]),
                x1: f64_of(&q["x1"]),
                z1: f64_of(&q["z1"]),
                w: f64_of(&q["w"]),
                t: f64_of(&q["t"]),
            })
            .collect(),
        passes: f64_of(&r["passes"]),
        cur: r["cur"].as_u64().map(|i| i as usize),
    };
    p.sams = s["sams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|mm| Sam {
            p: v3(&mm["p"]),
            v: v3(&mm["v"]),
            t: f64_of(&mm["t"]),
            site: site_of(&mm["site"]),
            miss: f64_of(&mm["miss"]),
            doomed: b(&mm["doomed"]),
            hawk: false,
            hawk_t: None,
            id: 0,
        })
        .collect();
    p.rwr = n("rwr");
    p.warn = n("warn");
    p.caution = b(&s["caution"]);
    p.cautions = s["cautions"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect();
    p.wpt = if s["wpt"].is_array() { Some(arr::<2>(&s["wpt"])) } else { None };
    p.time = n("time");
    p.sam_cd = n("samCd");
    p
}
pub fn state_json(p: &Sr71Play) -> Value {
    let r = &p.recon;
    let c = &p.ctl;
    json!({
        "seat": p.seat, "view": if p.view_cockpit { "cockpit" } else { "chase" }, "active": p.active, "alive": p.alive,
        "exists": p.exists, "thr": p.thr, "thrDetent": p.thr_detent,
        "thrSrc": p.thr_hotas.map(|h| if h { "hotas" } else { "kb" }), "kb": { "pitch": p.kb.pitch, "roll": p.kb.roll, "yaw": p.kb.yaw },
        "ctl": { "pitch": c.pitch, "roll": c.roll, "yaw": c.yaw, "throttle": c.throttle, "brakeL": c.brake_l, "brakeR": c.brake_r,
            "trimRate": c.trim_rate },
        "timeK": p.time_k, "lights": p.lights, "cart": p.cart, "starting": p.starting, "def": p.def,
        "recon": { "on": r.on, "film": r.film, "frames": r.frames,
            "pass": r.pass.as_ref().map(|q| json!({ "t0": q.t0, "found": q.found.iter().map(tgt_json).collect::<Vec<_>>(), "seen": q.seen,
                "x0": q.x0, "z0": q.z0 })),
            "seen": r.seen, "last": r.last, "swath": r.swath, "ok": r.ok, "why": r.why,
            "marks": r.marks.iter().map(|mk| json!({ "x": mk.x, "z": mk.z, "kind": mk.kind, "name": mk.name, "u": mk.u, "t": mk.t })).collect::<Vec<_>>(),
            "trail": r.trail.iter().map(|q| json!({ "x": q.x, "z": q.z, "t": q.t, "on": q.on })).collect::<Vec<_>>(),
            "strips": r.strips.iter().map(|q| json!({ "x0": q.x0, "z0": q.z0, "x1": q.x1, "z1": q.z1, "w": q.w, "t": q.t })).collect::<Vec<_>>(),
            "passes": r.passes, "cur": r.cur },
        "sams": p.sams.iter().map(|mm| json!({ "p": vj(mm.p), "v": vj(mm.v), "t": mm.t, "site": site_json(&mm.site), "miss": mm.miss,
            "doomed": mm.doomed })).collect::<Vec<_>>(),
        "rwr": p.rwr, "warn": p.warn, "caution": p.caution, "cautions": p.cautions, "wpt": p.wpt, "time": p.time,
        "thrLastHw": p.thr_last_hw, "samCd": p.sam_cd,
    })
}
/// The damage model as the exporter's `dState` (no generator: `Math.random`).
pub fn dstate_json(d: &Sr71Damage) -> Value {
    let mut v = d_json(d, &Mulberry32::new(0));
    v.as_object_mut().unwrap().remove("rng");
    v
}
/// The flight model against the recorded `A`.
pub fn sim_cmp(acc: &mut Acc, got: &Sr71, want: &Value, at: &str) {
    let w = load_sim(want);
    let (gn, wn) = (nums(got), nums(&w));
    acc.eq(gn.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), wn.iter().map(|x| x.0.clone()).collect(), || {
        format!("{at} A fields")
    });
    for ((k, x), (_, y)) in gn.iter().zip(&wn) {
        acc.num(*x, *y, || format!("{at} A.{k}"));
    }
    acc.eq(format!("{:?}", flags(got)), format!("{:?}", flags(&w)), || format!("{at} A flags"));
    let gev: Vec<Ev> = got.events.iter().map(|e| (e.e.to_string(), e.k, e.val, e.val2, e.val3, e.i)).collect();
    let wev: Vec<Ev> = want["events"].as_array().unwrap().iter().map(ev_of).collect();
    acc.eq(format!("{gev:?}"), format!("{wev:?}"), || format!("{at} A events"));
}

pub fn place_opts(o: &Value) -> PlaceOpts {
    PlaceOpts {
        keep_damage: o["keepDamage"].as_bool().unwrap_or(false),
        hot: o["hot"].as_bool().unwrap_or(false),
        fuel_lb: opt(&o["fuelLb"]),
        ft: opt(&o["ft"]),
        y: opt(&o["y"]),
        mach: opt(&o["mach"]),
        keas: opt(&o["keas"]),
        thr: opt(&o["thr"]),
        pitch: opt(&o["pitch"]),
    }
}
