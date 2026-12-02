//! The AI pilot's state as tools/golden/air/_support/pilotsnap.mjs writes it (`plSnapOf`, `fdState`, `snapA`): the
//! loaders and the number views shared by pilot_golden.rs, airwar_golden.rs and the wingman tests.
#![allow(dead_code)]

use super::common;

pub use ngc_air::airframe::{Airframe, Event};
pub use ngc_air::fd::Fd;
pub use ngc_air::pilot::{LogLine, Lso, Mode, NeedCache, OrbFloor, Pilot, Point, State};
pub use ngc_golden::{Value, f64_of, f64s};

pub fn opt(v: &Value) -> Option<f64> {
    common::opt(v)
}

pub fn point(v: &Value) -> Option<Point> {
    if v.is_null() {
        return None;
    }
    Some(Point { x: f64_of(&v["x"]), y: opt(&v["y"]), z: f64_of(&v["z"]) })
}
pub fn id(v: &Value) -> Option<usize> {
    v.as_u64().map(|x| x as usize)
}
pub fn event_of(e: &Value) -> Event {
    let name: &'static str = Box::leak(e["e"].as_str().unwrap().to_string().into_boxed_str());
    let val = ["g", "vy", "vg", "v"].iter().find_map(|k| opt(&e[*k]));
    Event {
        e: name,
        k: e["k"].as_u64().map(|x| x as usize),
        val,
        wire: e["wire"].as_u64().map(|x| x as usize),
        why: e["why"].as_str().map(|w| if w == "stall" { "stall" } else { panic!("event why {w}") }),
    }
}
pub fn weapon_name(w: &str) -> &'static str {
    match w {
        "aim54" => "aim54",
        "aim7" => "aim7",
        "aim9" => "aim9",
        "aam" => "aam",
        o => panic!("weapon {o}"),
    }
}
pub fn pl_load(p: &mut Pilot, s: &Value) {
    let n = |k: &str| f64_of(&s[k]);
    let o = |k: &str| opt(&s[k]);
    p.state = State::parse(s["state"].as_str().unwrap());
    p.t = n("t");
    p.state_t = n("stateT");
    p.tgt = id(&s["tgt"]);
    p.threat = id(&s["threat"]);
    p.wp = n("wp") as usize;
    p.last_fire = n("lastFire");
    p.gun_t = n("gunT");
    p.gun_rest = n("gunRest");
    p.fired =
        s["fired"].as_array().unwrap().iter().map(|e| (weapon_name(e[0].as_str().unwrap()), f64_of(&e[1]))).collect();
    p.recovered = common::b(&s["recovered"]);
    p.waveoffs = n("waveoffs") as u32;
    p.bolters = n("bolters") as u32;
    p.kills = n("kills") as u32;
    p.why = s["why"].as_str().unwrap().into();
    p.td_t = n("tdT");
    p.terrain_pull = n("terrainPull");
    p.min_agl = n("minAGL");
    p.unit = id(&s["unit"]);
    p.log = (0..s["nlog"].as_u64().unwrap()).map(|_| LogLine { t: 0.0, msg: String::new() }).collect();
    p.anchor = point(&s["anchor"]);
    p.strike = point(&s["strike"]);
    p.trapped = if s["trapped"].is_object() { Some(event_of(&s["trapped"])) } else { None };
    p.needs_lane = common::b(&s["needsLane"]);
    p.lane_said = common::b(&s["laneSaid"]);
    p.pat_flip = common::b(&s["patFlip"]);
    p.pat_side = o("patSide");
    p.def_t = o("defT");
    p.think_t = o("thinkT");
    p.bug_t = o("bugT");
    p.bug_end = o("bugEnd");
    p.gun_acc = o("gunAcc");
    p.run_t = o("runT");
    p.orbit_dir = o("orbitDir");
    p.thr_i = o("thrI");
    p.vapp = o("vapp");
    p.avoid_until = o("avoidUntil");
    p.avoid_hdg = o("avoidHdg");
    p.mode = s["mode"].as_str().map(Mode::parse);
    p.orb_f = if s["orbF"].is_object() {
        let f = &s["orbF"];
        Some(OrbFloor { t: f64_of(&f["t"]), x: f64_of(&f["x"]), z: f64_of(&f["z"]), h: f64_of(&f["h"]) })
    } else {
        None
    };
    p.lso = if s["lso"].is_object() {
        let l = &s["lso"];
        Some(Lso {
            r: f64_of(&l["R"]),
            lat_err: f64_of(&l["latErr"]),
            h_err: f64_of(&l["hErr"]),
            aoa: f64_of(&l["aoa"]),
            eas: f64_of(&l["eas"]),
        })
    } else {
        None
    };
    p.td = if s["td"].is_object() { Some((f64_of(&s["td"]["vy"]), f64_of(&s["td"]["eas"]))) } else { None };
    p.nc = s["nc"].as_array().map(|a| {
        a.iter()
            .map(|e| {
                let v = f64s(e);
                (v[0] as i64, NeedCache { t: v[1], y: v[2], g: v[3] })
            })
            .collect()
    });
}
/// The pilot's numbers and flags in a fixed order (flags as 0 / 1 / ids, compared exactly with the numbers).
pub fn pl_nums(p: &Pilot) -> (Vec<f64>, Vec<String>) {
    let mut v = vec![
        p.t,
        p.state_t,
        p.wp as f64,
        p.last_fire,
        p.gun_t,
        p.gun_rest,
        p.waveoffs as f64,
        p.bolters as f64,
        p.td_t,
        p.terrain_pull,
        p.min_agl,
    ];
    for (_, t) in &p.fired {
        v.push(*t);
    }
    for x in [
        p.pat_side,
        p.def_t,
        p.think_t,
        p.bug_t,
        p.bug_end,
        p.gun_acc,
        p.run_t,
        p.orbit_dir,
        p.thr_i,
        p.vapp,
        p.avoid_until,
        p.avoid_hdg,
    ]
    .into_iter()
    .flatten()
    {
        v.push(x);
    }
    if let Some(o) = p.orb_f {
        v.extend([o.t, o.x, o.z, o.h]);
    }
    if let Some(l) = p.lso {
        v.extend([l.r, l.lat_err, l.h_err, l.aoa, l.eas]);
    }
    if let Some((a, b)) = p.td {
        v.extend([a, b]);
    }
    if let Some(nc) = &p.nc {
        let mut keys: Vec<_> = nc.keys().copied().collect();
        keys.sort();
        for k in keys {
            let c = nc[&k];
            v.extend([k as f64, c.t, c.y, c.g]);
        }
    }
    let opts = [
        p.pat_side.is_some(),
        p.def_t.is_some(),
        p.think_t.is_some(),
        p.bug_t.is_some(),
        p.bug_end.is_some(),
        p.gun_acc.is_some(),
        p.run_t.is_some(),
        p.orbit_dir.is_some(),
        p.thr_i.is_some(),
        p.vapp.is_some(),
        p.avoid_until.is_some(),
        p.avoid_hdg.is_some(),
    ];
    let flags = vec![
        p.state.as_str().into(),
        format!("{:?} {:?} {:?}", p.tgt, p.threat, p.mode),
        format!("rec {} lane {} {} flip {}", p.recovered, p.needs_lane, p.lane_said, p.pat_flip),
        p.why.clone(),
        format!("{:?}", p.trapped.map(|e| e.wire)),
        format!("log {}", p.log.len()),
        format!("opt {opts:?}"),
        format!("fired {:?}", p.fired.iter().map(|x| x.0).collect::<Vec<_>>()),
        format!("anchor {:?} strike {:?}", p.anchor, p.strike),
    ];
    (v, flags)
}
pub fn fd_load(f: &mut Fd, s: &Value) {
    f.gi = f64_of(&s["gi"]);
    f.ti = f64_of(&s["ti"]);
    f.thr = f64_of(&s["thr"]);
    f.bank_cmd = f64_of(&s["bankCmd"]);
    f.nz_cmd = f64_of(&s["nzCmd"]);
    f.ab_ok = s["abOk"].as_bool().unwrap();
    f.gmax = f64_of(&s["gmax"]);
    f.gmin = f64_of(&s["gmin"]);
    f.amax = f64_of(&s["amax"]);
    f.thr_rate = f64_of(&s["thrRate"]);
    f.ctl = common::ctl_of(&s["ctl"]);
}
pub fn fd_nums(f: &Fd) -> Vec<f64> {
    let mut v = vec![
        f.gi,
        f.ti,
        f.thr,
        f.bank_cmd,
        f.nz_cmd,
        f.gmax,
        f.gmin,
        f.amax,
        f.thr_rate,
        f.ctl.pitch,
        f.ctl.roll,
        f.ctl.yaw,
        f.ctl.brake_l,
        f.ctl.brake_r,
    ];
    v.extend(&f.ctl.throttle);
    v
}

pub type Flags =
    (bool, bool, bool, bool, bool, Option<bool>, Option<&'static str>, bool, bool, bool, Vec<(bool, Option<bool>)>);
pub fn flags(a: &Airframe) -> Flags {
    (
        a.cas,
        a.on_ground,
        a.launch_bar,
        a.pa,
        a.limiter,
        a.cat_clear,
        a.dead.map(|d| d.as_str()),
        a.cat.is_some_and(|c| c.stroke),
        a.wire.is_some(),
        a.cat.is_some(),
        a.eng.iter().map(|e| (e.run, e.stalled)).collect(),
    )
}

/// The airframe's negative zeros (JSON cannot carry them; atan2 reads them).
pub fn negz(a: &mut Airframe, z: &Value) {
    for k in z.as_array().into_iter().flatten() {
        match k.as_str().unwrap() {
            "pos.x" => a.pos.x = -0.0,
            "pos.y" => a.pos.y = -0.0,
            "pos.z" => a.pos.z = -0.0,
            "vel.x" => a.vel.x = -0.0,
            "vel.y" => a.vel.y = -0.0,
            "vel.z" => a.vel.z = -0.0,
            "w.x" => a.w.x = -0.0,
            "w.y" => a.w.y = -0.0,
            "w.z" => a.w.z = -0.0,
            "q.x" => a.q.x = -0.0,
            "q.y" => a.q.y = -0.0,
            "q.z" => a.q.z = -0.0,
            "q.w" => a.q.w = -0.0,
            k => panic!("negz {k}"),
        }
    }
}
