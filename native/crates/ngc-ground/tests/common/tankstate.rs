//! The tracked vehicles' own state (m60a3.js / m113.js beyond the track sim) as the exporters record it
//! (tools/golden/ground/armorvehicles.mjs `vstate`, armorplay.mjs): load it into a vehicle, write it back.

use super::armor::name;
use ngc_golden::{Value, f64_of, f64s};
use ngc_ground::armor::{m60a3, m113};
use serde_json::json;

fn opt_f(v: &Value) -> Option<f64> {
    v.as_f64()
}
fn opt_s(v: &Value) -> Option<&'static str> {
    v.as_str().map(name)
}
fn b(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap() != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => false,
    }
}
fn nn(x: Option<f64>) -> Value {
    x.map_or(Value::Null, Value::from)
}

pub fn load_m60(t: &mut m60a3::M60A3, v: &Value) {
    t.time = f64_of(&v["time"]);
    t.drive_k = opt_f(&v["driveK"]);
    t.dmg_x.oil = f64_of(&v["dmgX"]["oil"]);
    t.dmg_x.leak = f64_of(&v["dmgX"]["leak"]);
    for (i, h) in f64s(&v["hp"]).iter().enumerate() {
        t.armor.comps[i].hp = *h;
    }
    t.armor.cookoff = b(&v["cookoff"]);
    t.az = f64_of(&v["az"]);
    t.el = f64_of(&v["el"]);
    t.az_rate = f64_of(&v["azRate"]);
    t.el_rate = f64_of(&v["elRate"]);
    t.los_az = f64_of(&v["losAz"]);
    t.los_el = f64_of(&v["losEl"]);
    t.stab = b(&v["stab"]);
    t.power = b(&v["power"]);
    t.hyd_p = f64_of(&v["hydP"]);
    t.sight = name(v["sight"].as_str().unwrap());
    t.tts_mag = f64_of(&v["ttsMag"]);
    t.tts_polarity = name(v["ttsPolarity"].as_str().unwrap());
    t.tts_cool = f64_of(&v["ttsCool"]);
    let l = &v["laser"];
    t.laser = m60a3::Laser {
        range: opt_f(&l["range"]),
        t: f64_of(&l["t"]),
        ready: b(&l["ready"]),
        returns: f64_of(&l["returns"]),
        fault: b(&l["fault"]),
    };
    let f = &v["fc"];
    t.fc = m60a3::Fc {
        range: f64_of(&f["range"]),
        ammo: name(f["ammo"].as_str().unwrap()),
        se: f64_of(&f["se"]),
        lead: f64_of(&f["lead"]),
        track: f64_of(&f["track"]),
        solved: b(&f["solved"]),
        battlesight: b(&f["battlesight"]),
        tof: f["tof"].as_f64().unwrap_or(f64::NAN),
    };
    let g = &v["gun"];
    t.gun = m60a3::Gun {
        state: name(g["state"].as_str().unwrap()),
        round: opt_s(&g["round"]),
        load_t: f64_of(&g["loadT"]),
        load_need: f64_of(&g["loadNeed"]),
        recoil: f64_of(&g["recoil"]),
        fired: f64_of(&g["fired"]),
        rack: opt_s(&g["rack"]),
    };
    t.next = name(v["next"].as_str().unwrap());
    for (rid, rounds) in t.racks.iter_mut() {
        for (r, n) in rounds.iter_mut() {
            *n = v["racks"][*rid][*r].as_f64().unwrap_or(0.0);
        }
    }
    let c = &v["coax"];
    t.coax = m60a3::Coax { ammo: f64_of(&c["ammo"]), t: f64_of(&c["t"]), firing: b(&c["firing"]) };
    let m = &v["mg50"];
    t.mg50 = m60a3::Mg50 {
        ammo: f64_of(&m["ammo"]),
        ready: f64_of(&m["ready"]),
        t: f64_of(&m["t"]),
        az: f64_of(&m["az"]),
        el: f64_of(&m["el"]),
        firing: b(&m["firing"]),
        reload: f64_of(&m["reload"]),
    };
    let e = &v["elec"];
    t.elec = m60a3::Elec {
        batt: f64_of(&e["batt"]),
        volts: f64_of(&e["volts"]),
        generator: b(&e["gen"]),
        master: b(&e["master"]),
    };
    let c = &v["crew"];
    if c.is_object() {
        t.crew = m60a3::Crew {
            driver: f64_of(&c["driver"]),
            gunner: f64_of(&c["gunner"]),
            commander: f64_of(&c["commander"]),
            loader: f64_of(&c["loader"]),
        };
    }
    t.gyro = f64_of(&v["gyro"]);
    let fi = &v["fire"];
    t.fire = m60a3::Fire {
        where_: fi["where"].as_str().map(|s| s.to_string()),
        t: f64_of(&fi["t"]),
        halon: f64_of(&fi["halon"]),
        halon_due: opt_f(&fi["halonDue"]),
    };
    t.bailed = b(&v["bailed"]);
    t.cmd_az = f64_of(&v["cmdAz"]);
    t.cmd_el = f64_of(&v["cmdEl"]);
    if let Some(m) = v["stabMode"].as_str() {
        t.stab_mode = name(m);
    }
}
pub fn m60_json(t: &m60a3::M60A3) -> Value {
    let mut racks = serde_json::Map::new();
    for (rid, rounds) in &t.racks {
        let mut m = serde_json::Map::new();
        for (r, n) in rounds {
            m.insert((*r).into(), Value::from(*n));
        }
        racks.insert((*rid).into(), Value::Object(m));
    }
    json!({
        "time": t.time, "driveK": nn(t.drive_k), "dmgX": { "oil": t.dmg_x.oil, "leak": t.dmg_x.leak }, "hp": t.armor.comps.iter().map(|c| c.hp).collect::<Vec<_>>(),
        "cookoff": t.armor.cookoff, "az": t.az, "el": t.el, "azRate": t.az_rate, "elRate": t.el_rate, "losAz": t.los_az, "losEl": t.los_el, "stab": t.stab,
        "power": t.power, "hydP": t.hyd_p, "sight": t.sight, "ttsMag": t.tts_mag, "ttsPolarity": t.tts_polarity, "ttsCool": t.tts_cool,
        "laser": { "range": nn(t.laser.range), "t": t.laser.t, "ready": t.laser.ready, "returns": t.laser.returns, "fault": t.laser.fault },
        "fc": { "range": t.fc.range, "ammo": t.fc.ammo, "se": t.fc.se, "lead": t.fc.lead, "track": t.fc.track, "solved": t.fc.solved, "battlesight": t.fc.battlesight,
            "tof": if t.fc.tof.is_nan() { Value::Null } else { Value::from(t.fc.tof) } },
        "gun": { "state": t.gun.state, "round": t.gun.round, "loadT": t.gun.load_t, "loadNeed": t.gun.load_need, "recoil": t.gun.recoil, "fired": t.gun.fired, "rack": t.gun.rack },
        "next": t.next, "racks": Value::Object(racks),
        "coax": { "ammo": t.coax.ammo, "t": t.coax.t, "firing": t.coax.firing },
        "mg50": { "ammo": t.mg50.ammo, "ready": t.mg50.ready, "t": t.mg50.t, "az": t.mg50.az, "el": t.mg50.el, "firing": t.mg50.firing, "reload": t.mg50.reload },
        "crew": { "driver": t.crew.driver, "gunner": t.crew.gunner, "commander": t.crew.commander, "loader": t.crew.loader },
        "elec": { "batt": t.elec.batt, "volts": t.elec.volts, "gen": t.elec.generator, "master": t.elec.master }, "gyro": t.gyro,
        "fire": { "where": t.fire.where_, "t": t.fire.t, "halon": t.fire.halon, "halonDue": nn(t.fire.halon_due) }, "bailed": t.bailed,
        "cmdAz": t.cmd_az, "cmdEl": t.cmd_el, "stabMode": t.stab_mode,
    })
}
pub fn load_m113(t: &mut m113::M113, v: &Value) {
    t.time = f64_of(&v["time"]);
    t.drive_k = opt_f(&v["driveK"]);
    t.dmg_x.oil = f64_of(&v["dmgX"]["oil"]);
    t.dmg_x.leak = f64_of(&v["dmgX"]["leak"]);
    for (i, h) in f64s(&v["hp"]).iter().enumerate() {
        t.armor.comps[i].hp = *h;
    }
    t.armor.cookoff = b(&v["cookoff"]);
    let m = &v["mg"];
    t.mg = m113::Mg {
        az: f64_of(&m["az"]),
        el: f64_of(&m["el"]),
        ammo: f64_of(&m["ammo"]),
        ready: f64_of(&m["ready"]),
        t: f64_of(&m["t"]),
        firing: b(&m["firing"]),
        reload: f64_of(&m["reload"]),
    };
    t.ramp = f64_of(&v["ramp"]);
    t.ramp_want = f64_of(&v["rampWant"]);
    t.vane = f64_of(&v["vane"]);
    t.vane_want = f64_of(&v["vaneWant"]);
    t.pump_switch = b(&v["pumpSwitch"]);
    t.seats = v["seats"].as_array().unwrap().iter().map(b).collect();
    if v["crew"].is_object() {
        t.crew_driver = f64_of(&v["crew"]["driver"]);
        t.crew_commander = f64_of(&v["crew"]["commander"]);
    }
    t.batt = f64_of(&v["elec"]["batt"]);
    t.volts = f64_of(&v["elec"]["volts"]);
    t.generator = b(&v["elec"]["gen"]);
    t.fire_where = v["fire"]["where"].as_str().map(|s| s.to_string());
}
pub fn m113_json(t: &m113::M113) -> Value {
    json!({
        "time": t.time, "driveK": nn(t.drive_k), "dmgX": { "oil": t.dmg_x.oil, "leak": t.dmg_x.leak }, "hp": t.armor.comps.iter().map(|c| c.hp).collect::<Vec<_>>(),
        "cookoff": t.armor.cookoff,
        "mg": { "az": t.mg.az, "el": t.mg.el, "ammo": t.mg.ammo, "ready": t.mg.ready, "t": t.mg.t, "firing": t.mg.firing, "reload": t.mg.reload },
        "ramp": t.ramp, "rampWant": t.ramp_want, "vane": t.vane, "vaneWant": t.vane_want, "pumpSwitch": t.pump_switch, "seats": t.seats,
        "crew": { "driver": t.crew_driver, "commander": t.crew_commander }, "elec": { "batt": t.batt, "volts": t.volts, "gen": t.generator },
        "fire": { "where": t.fire_where },
    })
}
