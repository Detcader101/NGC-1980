//! Loaders and snapshots shared by the UH-1H game layer's tests (helisys_golden.rs, hueygame_golden.rs): the systems
//! `S` and the damage model `D` in the shape tools/golden/air/helisys.mjs and hueygame.mjs write them.
#![allow(dead_code)]

use ngc_air::helisys::{AutoSeq, Gov, HeliSystems};
use ngc_core::rng::Mulberry32;
use ngc_golden::{Value, f64_of, f64s};
use ngc_ground::root::damage::HeliDamage;
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;

pub fn strs(v: &Value) -> Vec<&'static str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let s = s.as_str().unwrap();
            *ngc_air::helisys::CAPTIONS.iter().find(|c| **c == s).unwrap_or_else(|| panic!("caption {s}"))
        })
        .collect()
}

pub fn load_s(v: &Value) -> HeliSystems {
    let b = |k: &str| v[k].as_bool().unwrap_or_else(|| panic!("S.{k}"));
    let n = |k: &str| f64_of(&v[k]);
    HeliSystems {
        bat: b("bat"),
        generator: b("gen"),
        inv: b("inv"),
        gov: match v["gov"].as_str().unwrap() {
            "AUTO" => Gov::Auto,
            "EMER" => Gov::Emer,
            g => panic!("gov {g}"),
        },
        trim: b("trim"),
        low_rpm_audio: b("lowRpmAudio"),
        starter_key: b("starterKey"),
        starter_latch: b("starterLatch"),
        grip: n("grip"),
        beep: n("beep"),
        auto: match v["auto"].as_str() {
            None => None,
            Some("crank") => Some(AutoSeq::Crank),
            Some("rollon") => Some(AutoSeq::Rollon),
            Some(a) => panic!("auto {a}"),
        },
        quick: b("quick"),
        volts: n("volts"),
        amps: n("amps"),
        ac: b("ac"),
        cautions: strs(&v["cautions"]),
        mc_seen: strs(&v["mcSeen"]),
        master_caution: b("masterCaution"),
        rpm_warn: b("rpmWarn"),
        horn: b("horn"),
        eng_oil_p: n("engOilP"),
        eng_oil_t: n("engOilT"),
        xmsn_oil_p: n("xmsnOilP"),
        xmsn_oil_t: n("xmsnOilT"),
        n2_prev: n("n2Prev"),
    }
}

pub fn snap_s(s: &HeliSystems, d: &HeliDamage) -> Value {
    json!({
        "bat": s.bat, "gen": s.generator, "inv": s.inv, "gov": s.gov.as_str(), "trim": s.trim, "lowRpmAudio": s.low_rpm_audio,
        "starterKey": s.starter_key, "starterLatch": s.starter_latch, "grip": s.grip, "beep": s.beep,
        "auto": s.auto.map(|a| a.as_str()), "quick": s.quick, "volts": s.volts, "amps": s.amps, "ac": s.ac,
        "cautions": s.cautions, "mcSeen": s.mc_seen, "masterCaution": s.master_caution, "rpmWarn": s.rpm_warn, "horn": s.horn,
        "engOilP": s.eng_oil_p, "engOilT": s.eng_oil_t, "xmsnOilP": s.xmsn_oil_p, "xmsnOilT": s.xmsn_oil_t, "n2Prev": s.n2_prev,
        "fuelSw": HeliSystems::fuel_sw(d), "hyd": HeliSystems::hyd(d),
    })
}

/// A damage model whose dice come from a queue the test fills (each call's recorded draws).
pub fn queued_damage() -> (HeliDamage, Rc<RefCell<Vec<f64>>>) {
    let q: Rc<RefCell<Vec<f64>>> = Rc::new(RefCell::new(Vec::new()));
    let q2 = q.clone();
    (HeliDamage::new(Rc::new(RefCell::new(move || q2.borrow_mut().remove(0)))), q)
}

/// A damage model on a mulberry32 generator shared with the caller (the exporter's `seedRandom(seed)`).
pub fn seeded_damage(g: Rc<RefCell<Mulberry32>>) -> HeliDamage {
    HeliDamage::new(Rc::new(RefCell::new(move || g.borrow_mut().next_f64())))
}

pub fn load_d(d: &mut HeliDamage, v: &Value) {
    let hp = f64s(&v["hp"]);
    d.hp.copy_from_slice(&hp);
    d.fire = v["fire"].as_bool().unwrap();
    d.fire_t = f64_of(&v["fireT"]);
    d.bottles = f64_of(&v["bottles"]);
    d.engine_switch = v["engineSwitch"].as_bool().unwrap();
    d.hyd_boost = v["hydBoost"].as_bool().unwrap();
}

pub fn snap_d(d: &HeliDamage) -> Value {
    json!({ "hp": d.hp.to_vec(), "fire": d.fire, "fireT": d.fire_t, "bottles": d.bottles, "engineSwitch": d.engine_switch, "hydBoost": d.hyd_boost })
}

// ------------------------------------------------------------------------------------------------ the flight model
use ngc_air::heli::{Actions, AssistI, CollSrc, HeliInput, HotasState, Pressed};
use ngc_air::huey::{Applied, Dead, Event, EventKind, HueySim};
use ngc_core::three::{Quaternion, Vector3};

pub fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
pub fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
pub fn a3(v: Vector3) -> Value {
    json!([v.x, v.y, v.z])
}

const NUMS: [&str; 37] = [
    "omega", "n1", "n2", "egt", "gasP", "qEng", "torque", "fuelFlow", "n1i", "lit", "li", "liT", "tx", "ty", "bx",
    "by", "ct", "thrust", "qRotor", "qTail", "tailT", "mu", "stall", "vrs", "ge", "etl", "mastBump", "coll", "agl",
    "contacts", "vib", "ias", "slip", "nz", "alt", "fuelKg", "_t",
];
fn nums_mut(h: &mut HueySim) -> [&mut f64; 37] {
    [
        &mut h.omega,
        &mut h.n1,
        &mut h.n2,
        &mut h.egt,
        &mut h.gas_p,
        &mut h.q_eng,
        &mut h.torque,
        &mut h.fuel_flow,
        &mut h.n1i,
        &mut h.lit,
        &mut h.li,
        &mut h.li_t,
        &mut h.tx,
        &mut h.ty,
        &mut h.bx,
        &mut h.by,
        &mut h.ct,
        &mut h.thrust,
        &mut h.q_rotor,
        &mut h.q_tail,
        &mut h.tail_t,
        &mut h.mu,
        &mut h.stall,
        &mut h.vrs,
        &mut h.ge,
        &mut h.etl,
        &mut h.mast_bump,
        &mut h.coll,
        &mut h.agl,
        &mut h.contacts,
        &mut h.vib,
        &mut h.ias,
        &mut h.slip,
        &mut h.nz,
        &mut h.alt,
        &mut h.fuel_kg,
        &mut h.t,
    ]
}
const BOOLS: [&str; 9] = ["run", "clutch", "starter", "hung", "landed", "driven", "engine", "lowRpm", "settle"];
fn bools_mut(h: &mut HueySim) -> [&mut bool; 9] {
    [
        &mut h.run,
        &mut h.clutch,
        &mut h.starter,
        &mut h.hung,
        &mut h.landed,
        &mut h.driven,
        &mut h.engine,
        &mut h.low_rpm,
        &mut h.settle,
    ]
}
const OPT: [&str; 10] = ["lc", "aRet", "trLi", "dn2", "n2p", "hotGrip", "hotT", "qShaft", "_nsum", "extraMass"];
fn opts_mut(h: &mut HueySim) -> [&mut Option<f64>; 10] {
    [
        &mut h.lc,
        &mut h.a_ret,
        &mut h.tr_li,
        &mut h.dn2,
        &mut h.n2p,
        &mut h.hot_grip,
        &mut h.hot_t,
        &mut h.q_shaft,
        &mut h.nsum,
        &mut h.extra_mass,
    ]
}
fn ev_kind(s: &str) -> EventKind {
    use EventKind::*;
    match s {
        "water" => Water,
        "rotor" => Rotor,
        "crash" => Crash,
        "tailstrike" => Tailstrike,
        "hardland" => Hardland,
        "land" => Land,
        "flameout" => Flameout,
        "lightoff" => Lightoff,
        "overtemp" => Overtemp,
        e => panic!("event {e}"),
    }
}

/// The flight model from a recorded state (hueyfm.mjs's snapshot, with the frame's events).
pub fn load_h(s: &Value) -> HueySim {
    let mut h = HueySim::new(9.81);
    h.pos = v3(&s["pos"]);
    h.vel = v3(&s["vel"]);
    let q = f64s(&s["q"]);
    h.q = Quaternion::new(q[0], q[1], q[2], q[3]);
    h.w = v3(&s["w"]);
    for (k, r) in NUMS.iter().zip(nums_mut(&mut h)) {
        *r = f64_of(&s[*k]);
    }
    for (k, r) in BOOLS.iter().zip(bools_mut(&mut h)) {
        *r = s[*k].as_bool().unwrap();
    }
    for (k, r) in OPT.iter().zip(opts_mut(&mut h)) {
        *r = opt(&s[*k]);
    }
    h.tail_hit = s["tailHit"].as_bool();
    h.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "water" => Some(Dead::Water),
        "crash" => Some(Dead::Crash),
        "rotor" => Some(Dead::Rotor),
        d => panic!("dead {d}"),
    };
    let c = &s["c"];
    h.c = Applied { coll: f64_of(&c["coll"]), lon: f64_of(&c["lon"]), lat: f64_of(&c["lat"]), ped: f64_of(&c["ped"]) };
    for (i, p) in s["hslip"].as_array().unwrap().iter().enumerate() {
        let a = f64s(p);
        h.skid_slip[i] = [a[0], a[1]];
    }
    h.was_down = s["wasDown"].as_bool().unwrap();
    h.events = s["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| Event { e: ev_kind(e["e"].as_str().unwrap()), vy: opt(&e["vy"]), hs: opt(&e["hs"]) })
        .collect();
    h
}
pub fn snap_h(h: &HueySim) -> Value {
    let mut hh = h.clone();
    let mut o = serde_json::Map::new();
    o.insert("pos".into(), a3(h.pos));
    o.insert("vel".into(), a3(h.vel));
    o.insert("q".into(), json!([h.q.x, h.q.y, h.q.z, h.q.w]));
    o.insert("w".into(), a3(h.w));
    o.insert("c".into(), json!({ "coll": h.c.coll, "lon": h.c.lon, "lat": h.c.lat, "ped": h.c.ped }));
    for (k, r) in NUMS.iter().zip(nums_mut(&mut hh)) {
        o.insert((*k).into(), json!(*r));
    }
    for (k, r) in BOOLS.iter().zip(bools_mut(&mut hh)) {
        o.insert((*k).into(), json!(*r));
    }
    for (k, r) in OPT.iter().zip(opts_mut(&mut hh)) {
        if let Some(x) = r {
            o.insert((*k).into(), json!(*x));
        }
    }
    if let Some(t) = h.tail_hit {
        o.insert("tailHit".into(), json!(t));
    }
    o.insert("dead".into(), json!(h.dead.map(|d| d.as_str()).unwrap_or("")));
    o.insert("hslip".into(), json!(h.skid_slip.iter().map(|s| vec![s[0], s[1]]).collect::<Vec<_>>()));
    o.insert("wasDown".into(), json!(h.was_down));
    o.insert("tStep".into(), Value::Null);
    o.insert(
        "events".into(),
        json!(h.events.iter().map(|e| json!({ "e": e.e.as_str(), "vy": e.vy, "hs": e.hs })).collect::<Vec<_>>()),
    );
    Value::Object(o)
}

// ------------------------------------------------------------------------------------------------ the input layer
pub fn load_hi(s: &Value) -> HeliInput {
    let kb = &s["kb"];
    let i = &s["I"];
    HeliInput {
        sas: s["sas"].as_bool().unwrap(),
        sas_by_user: s["sasByUser"].as_bool().unwrap(),
        coll_kb: f64_of(&s["collKb"]),
        coll_src: match s["collSrc"].as_str().unwrap() {
            "kb" => CollSrc::Kb,
            "hotas" => CollSrc::Hotas,
            o => panic!("collSrc {o}"),
        },
        last_hw: opt(&s["lastHw"]),
        kb: [f64_of(&kb["x"]), f64_of(&kb["y"]), f64_of(&kb["p"])],
        i: AssistI {
            lon: f64_of(&i["lon"]),
            lat: f64_of(&i["lat"]),
            ped: f64_of(&i["ped"]),
            th: f64_of(&i["th"]),
            ph: f64_of(&i["ph"]),
        },
        stick_used: s["stickUsed"].as_bool().unwrap(),
        assist_tune: ngc_air::heli::AssistTune::SOURCE,
    }
}
pub fn snap_hi(h: &HeliInput) -> Value {
    json!({
        "sas": h.sas, "sasByUser": h.sas_by_user, "collKb": h.coll_kb, "collSrc": if h.coll_src == CollSrc::Kb { "kb" } else { "hotas" },
        "lastHw": h.last_hw, "kb": { "x": h.kb[0], "y": h.kb[1], "p": h.kb[2] },
        "I": { "lon": h.i.lon, "lat": h.i.lat, "ped": h.i.ped, "th": h.i.th, "ph": h.i.ph }, "stickUsed": h.stick_used,
    })
}
fn flag(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
/// `CTL.state` as recorded (`null`: none).
pub fn hotas_of(c: &Value) -> Option<HotasState> {
    if c.is_null() {
        return None;
    }
    let stick = if c["stick"].is_object() { Some((opt(&c["stick"]["x"]), opt(&c["stick"]["y"]))) } else { None };
    let a = &c["actions"];
    let p = &c["pressed"];
    Some(HotasState {
        throttle: opt(&c["throttle"]),
        stick,
        rudder: opt(&c["rudder"]),
        has_pedals: flag(&c["hasPedals"]),
        source: c["source"].as_str().map(String::from),
        actions: if a.is_object() {
            Some(Actions {
                fire: flag(&a["fire"]),
                pickle: flag(&a["pickle"]),
                airbrake: flag(&a["airbrake"]),
                missile: flag(&a["missile"]),
                bomb: flag(&a["bomb"]),
                wheelbrake: flag(&a["wheelbrake"]),
                ..Actions::default()
            })
        } else {
            None
        },
        hat_x: opt(&c["hatX"]),
        hat_y: opt(&c["hatY"]),
        pressed: if p.is_object() {
            Some(Pressed {
                gear: flag(&p["gear"]),
                flaps: flag(&p["flaps"]),
                hook: flag(&p["hook"]),
                view: flag(&p["view"]),
                flare: flag(&p["flare"]),
                chaff: flag(&p["chaff"]),
                ..Pressed::default()
            })
        } else {
            None
        },
        ..HotasState::default()
    })
}
