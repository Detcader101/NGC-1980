//! The RUNAWAY machines' state as the exporters write it (tools/golden/war/gen/rwstate.mjs): loaders and serialisers.
use ngc_golden::{Value, f64s};
use ngc_war::runaway::hovertank::{self as ht, HoverTank};
use ngc_war::runaway::mbt::{self, Mbt, PlaceholderDrive, mbt_params};
use ngc_war::runaway::strider::{Foot, Mode, PART_NAMES as PARTS, Prep, Stats, Strider, Swing};
use serde_json::json;

use super::jsoncmp::n;

pub fn a2(v: &Value) -> [f64; 2] {
    let a = f64s(v);
    [a[0], a[1]]
}
pub fn a3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}
pub fn arr<const N: usize>(v: &Value) -> [f64; N] {
    let a = f64s(v);
    std::array::from_fn(|i| a[i])
}
pub fn on(v: &Value) -> Option<f64> {
    v.as_f64()
}
pub fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

pub fn strider_of(s: &Value) -> Strider {
    let mut m = Strider::new(s["id"].as_u64().unwrap());
    m.c = a3(&s["c"]);
    m.v = a3(&s["v"]);
    m.yaw = f(&s["yaw"]);
    m.aim_yaw = f(&s["aimYaw"]);
    m.aim_pitch = f(&s["aimPitch"]);
    m.head_yaw = f(&s["headYaw"]);
    m.head_pitch = f(&s["headPitch"]);
    m.lean = a2(&s["lean"]);
    m.lean_v = a2(&s["leanV"]);
    for (k, ft) in s["feet"].as_array().unwrap().iter().enumerate() {
        m.feet[k] = Foot {
            i: ft["i"].as_u64().unwrap() as usize,
            x: f(&ft["x"]),
            y: f(&ft["y"]),
            z: f(&ft["z"]),
            yaw: f(&ft["yaw"]),
            n: a3(&ft["n"]),
            stance: ft["stance"].as_bool().unwrap(),
            lift: f(&ft["lift"]),
            glitch: f(&ft["glitch"]),
            sw: if ft["sw"].is_null() {
                None
            } else {
                let w = &ft["sw"];
                Some(Swing {
                    x0: f(&w["x0"]),
                    y0: f(&w["y0"]),
                    z0: f(&w["z0"]),
                    yaw0: f(&w["yaw0"]),
                    tx: f(&w["tx"]),
                    tz: f(&w["tz"]),
                    lock: w["lock"].as_bool().unwrap(),
                })
            },
        };
    }
    m.stance = s["stance"].as_i64().unwrap() as i32;
    m.v_i = a2(&s["vI"]);
    m.t = f(&s["t"]);
    m.big_t = f(&s["T"]);
    m.v_ref = a2(&s["vRef"]);
    m.cop = a3(&s["cop"]);
    m.xi = a2(&s["xi"]);
    m.omega = f(&s["omega"]);
    m.mode = Mode::parse(s["mode"].as_str().unwrap());
    m.stumble = f(&s["stumble"]);
    m.fall = if s["fall"].is_null() {
        None
    } else {
        let x = &s["fall"];
        Some(ngc_war::runaway::strider::Fall {
            px: f(&x["px"]),
            py: f(&x["py"]),
            pz: f(&x["pz"]),
            dir: a2(&x["dir"]),
            l: f(&x["L"]),
            l0: f(&x["L0"]),
            th: f(&x["th"]),
            thd: f(&x["thd"]),
            why: x["why"].as_str().unwrap().into(),
            yaw: f(&x["yaw"]),
            settle: f(&x["settle"]),
            impact: x["impact"].as_bool().unwrap(),
            fwd_dot: f(&x["fwdDot"]),
            th0: on(&x["th0"]),
            lg: on(&x["Lg"]).unwrap_or(0.0),
        })
    };
    m.getup = f(&s["getup"]);
    m.down_t = f(&s["downT"]);
    for (k, p) in PARTS.iter().enumerate() {
        m.hp[k] = f(&s["hp"][p]);
    }
    m.dmg_taken = f(&s["dmgTaken"]);
    m.glitch.gyro = f(&s["glitch"]["gyro"]);
    m.glitch.arms = f(&s["glitch"]["arms"]);
    m.blind = s["blind"].as_bool().unwrap();
    m.armed = s["armed"].as_bool().unwrap();
    m.alive = s["alive"].as_bool().unwrap();
    m.crouch = f(&s["crouch"]);
    m.run = f(&s["run"]);
    m.speed = f(&s["speed"]);
    m.servo = f(&s["servo"]);
    m.time = f(&s["time"]);
    m.step_count = s["stepCount"].as_u64().unwrap();
    m.falls = s["falls"].as_u64().unwrap();
    m.body_h = f(&s["bodyH"]);
    m.stats = Stats {
        max_stretch: f(&s["stats"]["maxStretch"]),
        min_foot_clear: f(&s["stats"]["minFootClear"]),
        leg_stop: on(&s["stats"]["legStop"]),
    };
    m.prep = if s["prep"].is_null() {
        None
    } else {
        let p = &s["prep"];
        Some(Prep { st: p["st"].as_u64().unwrap() as usize, t: f(&p["t"]), dx: f(&p["dx"]), dz: f(&p["dz"]) })
    };
    m.plan = if s["plan"].is_null() { None } else { Some(a2(&s["plan"])) };
    m.dev = on(&s["dev"]);
    m.slope = on(&s["slope"]);
    m.step_t0 = on(&s["stepT0"]);
    m.step_c = if s["stepC"].is_null() { None } else { Some(a2(&s["stepC"])) };
    m.v_ref_step = if s["vRefStep"].is_null() { None } else { Some(a2(&s["vRefStep"])) };
    m
}

pub fn strider_json(m: &Strider) -> Value {
    let o2 = |a: Option<[f64; 2]>| a.map_or(Value::Null, |a| json!(a));
    let mut hp = serde_json::Map::new();
    for (k, p) in PARTS.iter().enumerate() {
        hp.insert(p.to_string(), json!(m.hp[k]));
    }
    let mut head = json!({
        "id": m.id, "c": m.c, "v": m.v, "yaw": m.yaw, "aimYaw": m.aim_yaw, "aimPitch": m.aim_pitch, "headYaw": m.head_yaw,
        "headPitch": m.head_pitch, "lean": m.lean, "leanV": m.lean_v,
        "feet": m.feet.iter().map(|f| json!({ "i": f.i, "x": f.x, "y": f.y, "z": f.z, "yaw": f.yaw, "n": f.n, "stance": f.stance,
            "lift": f.lift, "glitch": f.glitch,
            "sw": f.sw.map_or(Value::Null, |w| json!({ "x0": w.x0, "y0": w.y0, "z0": w.z0, "yaw0": w.yaw0, "tx": w.tx, "tz": w.tz, "lock": w.lock })) })).collect::<Vec<_>>(),
        "stance": m.stance, "vI": m.v_i, "t": m.t, "T": m.big_t, "vRef": m.v_ref, "cop": m.cop, "xi": m.xi, "omega": m.omega,
        "mode": m.mode.name(), "stumble": m.stumble,
        "fall": m.fall.as_ref().map_or(Value::Null, |x| json!({ "px": x.px, "py": x.py, "pz": x.pz, "dir": x.dir, "L": x.l, "L0": x.l0,
            "th": x.th, "thd": x.thd, "why": x.why, "yaw": x.yaw, "settle": x.settle, "impact": x.impact, "fwdDot": x.fwd_dot,
            "th0": x.th0.map_or(Value::Null, |v| json!(v)), "Lg": if x.th0.is_some() { json!(x.lg) } else { Value::Null } })),
    });
    let rest = json!({
        "getup": m.getup, "downT": m.down_t, "hp": hp, "dmgTaken": m.dmg_taken,
        "glitch": { "gyro": m.glitch.gyro, "arms": m.glitch.arms }, "blind": m.blind, "armed": m.armed, "alive": m.alive,
        "crouch": m.crouch, "run": m.run, "speed": m.speed, "servo": m.servo, "time": m.time, "stepCount": m.step_count,
        "falls": m.falls, "bodyH": m.body_h,
        "stats": { "maxStretch": m.stats.max_stretch, "minFootClear": m.stats.min_foot_clear,
            "legStop": m.stats.leg_stop.map_or(Value::Null, |v| json!(v)) },
        "prep": m.prep.map_or(Value::Null, |p| json!({ "st": p.st, "t": p.t, "dx": n(p.dx), "dz": n(p.dz) })),
        "plan": o2(m.plan), "dev": m.dev.map_or(Value::Null, |v| json!(v)), "slope": m.slope.map_or(Value::Null, |v| json!(v)),
        "stepT0": m.step_t0.map_or(Value::Null, |v| json!(v)), "stepC": o2(m.step_c), "vRefStep": o2(m.v_ref_step),
    });
    head.as_object_mut().unwrap().extend(rest.as_object().unwrap().clone());
    head
}

pub fn ht_of(s: &Value) -> HoverTank {
    let mut t = HoverTank::new(5);
    t.p = arr(&s["p"]);
    t.v = arr(&s["v"]);
    t.q = arr(&s["q"]);
    t.w = arr(&s["w"]);
    t.v_int = arr(&s["vInt"]);
    t.att_i = arr(&s["attI"]);
    t.fan = arr(&s["fan"]);
    t.fan_cmd = arr(&s["fanCmd"]);
    t.press = arr(&s["press"]);
    t.gap = arr(&s["gap"]);
    t.gap_rate = arr(&s["gapRate"]);
    t.contact = arr(&s["contact"]);
    t.turret_yaw = f(&s["turretYaw"]);
    t.gun_pitch = f(&s["gunPitch"]);
    t.turret_tgt = f(&s["turretTgt"]);
    t.gun_tgt = f(&s["gunTgt"]);
    let hp = &s["hp"];
    t.hp = ht::Hp {
        hull: f(&hp["hull"]),
        turret: f(&hp["turret"]),
        fan: f(&hp["fan"]),
        skirt: f(&hp["skirt"]),
        weapon: f(&hp["weapon"]),
        pd: f(&hp["pd"]),
    };
    t.fan_hp = arr(&s["fanHp"]);
    t.alive = s["alive"].as_bool().unwrap();
    t.time = f(&s["time"]);
    t.lift = f(&s["lift"]);
    t.speed = f(&s["speed"]);
    t.drift = f(&s["drift"]);
    t.vec = arr(&s["vec"]);
    t.recoil = f(&s["recoil"]);
    t.charge = f(&s["charge"]);
    t.pd_cool = f(&s["pdCool"]);
    t.stats = ht::Stats {
        min_gap: f(&s["stats"]["minGap"]),
        max_tilt: f(&s["stats"]["maxTilt"]),
        scrape: f(&s["stats"]["scrape"]),
    };
    t.ride_i = on(&s["rideI"]);
    t
}
pub fn ht_json_full(t: &HoverTank) -> Value {
    json!({ "p": t.p, "v": t.v, "q": t.q, "w": t.w, "vInt": t.v_int, "attI": t.att_i, "fan": t.fan, "fanCmd": t.fan_cmd,
        "press": t.press, "gap": t.gap, "gapRate": t.gap_rate, "contact": t.contact, "turretYaw": t.turret_yaw,
        "gunPitch": t.gun_pitch, "turretTgt": t.turret_tgt, "gunTgt": t.gun_tgt,
        "hp": { "hull": t.hp.hull, "turret": t.hp.turret, "fan": t.hp.fan, "skirt": t.hp.skirt, "weapon": t.hp.weapon, "pd": t.hp.pd },
        "fanHp": t.fan_hp, "alive": t.alive, "time": t.time, "lift": t.lift, "speed": t.speed, "drift": t.drift, "vec": t.vec,
        "recoil": t.recoil, "charge": t.charge, "pdCool": t.pd_cool,
        "stats": { "minGap": t.stats.min_gap, "maxTilt": t.stats.max_tilt, "scrape": t.stats.scrape },
        "rideI": t.ride_i, "yaw": t.yaw(), "tilt": t.tilt(), "muzzle": t.muzzle(), "gunDir": t.gun_dir() })
}

pub type Tank = Mbt<PlaceholderDrive>;
pub fn mbt_of(s: &Value, id: &str) -> Tank {
    let p = mbt_params(id);
    let mut d = PlaceholderDrive::new(&p);
    d.p = arr(&s["p"]);
    d.yaw = f(&s["yaw"]);
    d.pitch = f(&s["pitch"]);
    d.roll = f(&s["roll"]);
    d.speed = f(&s["speed"]);
    d.yaw_rate = f(&s["yawRate"]);
    d.wheel_spin = arr(&s["wheelSpin"]);
    d.engine = f(&s["engine"]);
    d.slip = f(&s["slip"]);
    let mut t = Mbt::new(p, d, 6);
    t.turret_yaw = f(&s["turretYaw"]);
    t.gun_pitch = f(&s["gunPitch"]);
    t.reload = f(&s["reload"]);
    let hp = &s["hp"];
    t.hp = mbt::MbtHp {
        hull: f(&hp["hull"]),
        turret: f(&hp["turret"]),
        engine: f(&hp["engine"]),
        tracks: f(&hp["tracks"]),
        gun: f(&hp["gun"]),
    };
    t.alive = s["alive"].as_bool().unwrap();
    t
}
pub fn mbt_json_full(t: &Tank) -> Value {
    let d = &t.drive;
    json!({ "p": d.p, "yaw": d.yaw, "pitch": d.pitch, "roll": d.roll, "speed": d.speed, "yawRate": d.yaw_rate,
        "wheelSpin": d.wheel_spin, "engine": d.engine, "slip": d.slip, "turretYaw": t.turret_yaw, "gunPitch": t.gun_pitch,
        "reload": t.reload, "hp": { "hull": t.hp.hull, "turret": t.hp.turret, "engine": t.hp.engine, "tracks": t.hp.tracks, "gun": t.hp.gun },
        "alive": t.alive, "muzzle": t.muzzle::<dyn ngc_war::runaway::Ground>(), "gunDir": t.gun_dir::<dyn ngc_war::runaway::Ground>() })
}

fn strip(mut v: Value, keys: &[&str]) -> Value {
    for k in keys {
        v.as_object_mut().unwrap().remove(*k);
    }
    v
}
/// The hover tank's state without the derived values.
pub fn ht_json(t: &HoverTank) -> Value {
    strip(ht_json_full(t), &["yaw", "tilt", "muzzle", "gunDir"])
}
/// The MBT's state without the derived values.
pub fn mbt_json(t: &Tank) -> Value {
    strip(mbt_json_full(t), &["muzzle", "gunDir"])
}
