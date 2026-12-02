//! A copy of ngc-ground's tests/common/armor.rs (the grounds tools/golden/ground/_support/armor.mjs describes as data,
//! a recorded trackfm state loaded into a track sim, the sim's state in the exporter's `full()` shape), with the loader
//! taking the sim to fill (an MBT's, on mbttrack.js's TRACK_PARAMS) instead of making one of the ground domain's specs.

pub fn v3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}
pub fn jn(x: f64) -> Value {
    if x.is_nan() { Value::Null } else { Value::from(x) }
}
use ngc_golden::{Value, f64_of, f64s};
use ngc_ground::armor::testground::TestGround;
use ngc_ground::armor::trackfm::{Obstacle, Quat, TEvent, TrackEnv, TrackSim, soil_of_name};
use ngc_ground::wheeled::vehiclefm::EvVal;
use serde_json::json;

/// A `&'static str` for a range / selector name.
pub fn name(s: &str) -> &'static str {
    match s {
        "N" => "N",
        "R" => "R",
        "L" => "L",
        "H" => "H",
        "1" => "1",
        "2" => "2",
        "3" => "3",
        "1-2" => "1-2",
        "1-3" => "1-3",
        _ => Box::leak(s.to_string().into_boxed_str()),
    }
}

pub fn obstacle_of(o: &Value) -> Obstacle {
    let n = |k: &str| o[k].as_f64().unwrap_or(0.0);
    Obstacle {
        cyl: o["kind"] == "cyl",
        x: n("x"),
        z: n("z"),
        r: n("r"),
        hx: n("hx"),
        hz: n("hz"),
        yaw: n("yaw"),
        top: n("top"),
        id: match &o["id"] {
            Value::String(s) => s.clone(),
            v => v.to_string(),
        },
        break_n: o["breakN"].as_f64(),
    }
}
pub fn obstacle_json(o: &Obstacle) -> Value {
    if o.cyl {
        json!({ "kind": "cyl", "x": o.x, "z": o.z, "r": o.r, "top": o.top, "id": o.id, "breakN": o.break_n })
    } else {
        json!({ "kind": "box", "x": o.x, "z": o.z, "hx": o.hx, "hz": o.hz, "yaw": o.yaw, "top": o.top, "id": o.id })
    }
}

/// envOf(desc).
pub enum TEnv {
    Desc { d: Value, surf: Option<usize> },
    Ground(TestGround),
}
pub fn tenv_of(d: &Value) -> TEnv {
    if d["kind"] == "testground" {
        return TEnv::Ground(TestGround::new());
    }
    let surf = match &d["surface"] {
        Value::Null => {
            if d.get("surface").is_some() {
                None
            } else {
                Some(soil_of_name("dirt"))
            }
        }
        Value::String(s) => Some(soil_of_name(s)),
        _ => None,
    };
    TEnv::Desc { d: d.clone(), surf }
}
impl TrackEnv for TEnv {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        let d = match self {
            TEnv::Ground(g) => return g.height(x, z),
            TEnv::Desc { d, .. } => d,
        };
        let n = |k: &str| f64_of(&d[k]);
        match d["kind"].as_str().unwrap() {
            "flat" => d["h"].as_f64().unwrap_or(0.0),
            "ramp" => {
                if z < n("z0") {
                    (n("z0") - z) * n("grade")
                } else {
                    0.0
                }
            }
            "sideslope" => x * n("grade"),
            "step" => {
                if z < n("z0") {
                    n("h")
                } else {
                    0.0
                }
            }
            "trench" => {
                if z < n("z0") && z > n("z0") - n("w") {
                    -n("d")
                } else {
                    0.0
                }
            }
            "ford" => {
                let dd = n("d");
                -ngc_core::jsmath::max(
                    0.0,
                    ngc_core::jsmath::min(ngc_core::jsmath::min(dd, (-10.0 - z) * 0.25), (z + 50.0) * 0.25),
                )
            }
            "lake" => {
                if z > -5.0 {
                    0.6
                } else {
                    ngc_core::jsmath::max(-4.0, 0.6 - (-5.0 - z) * 0.3)
                }
            }
            "deep" => {
                if z < -8.0 {
                    n("d")
                } else {
                    0.0
                }
            }
            k => panic!("env {k}"),
        }
    }
    fn surface(&mut self, x: f64, z: f64) -> usize {
        match self {
            TEnv::Ground(g) => g.surface(x, z),
            TEnv::Desc { surf, .. } => surf.unwrap_or(soil_of_name("dirt")),
        }
    }
    fn has_water(&self) -> bool {
        match self {
            TEnv::Ground(_) => true,
            TEnv::Desc { d, .. } => d.get("water").is_some(),
        }
    }
    fn water(&mut self, x: f64, z: f64) -> Option<f64> {
        match self {
            TEnv::Ground(g) => g.water(x, z),
            TEnv::Desc { d, .. } => match &d["water"] {
                Value::String(s) if s == "null" => None,
                Value::String(_) => Some(f64::NAN),
                v => Some(f64_of(v)),
            },
        }
    }
    fn has_obstacles(&self) -> bool {
        match self {
            TEnv::Ground(_) => true,
            TEnv::Desc { d, .. } => !d["tree"].is_null(),
        }
    }
    fn obstacles(&mut self, x: f64, z: f64, r: f64) -> Vec<Obstacle> {
        match self {
            TEnv::Ground(g) => g.obstacles(x, z, r),
            TEnv::Desc { d, .. } => vec![obstacle_of(&d["tree"])],
        }
    }
    fn has_raycast(&self) -> bool {
        matches!(self, TEnv::Ground(_))
    }
    fn raycast(&mut self, o: &[f64; 3], d: &[f64; 3], max: f64) -> Option<f64> {
        match self {
            TEnv::Ground(g) => g.raycast(o, d, max),
            TEnv::Desc { .. } => None,
        }
    }
}

fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn nan_or(v: &Value) -> f64 {
    if v.is_null() { f64::NAN } else { f64_of(v) }
}
fn pair(v: &Value) -> [f64; 2] {
    let a = f64s(v);
    [a[0], a[1]]
}

/// The recorded state loaded into a sim.
pub fn load_track_into(t: &mut TrackSim, s: &Value) {
    t.pos = v3(&s["pos"]);
    t.vel = v3(&s["vel"]);
    let q = f64s(&s["q"]);
    t.q = Quat { x: q[0], y: q[1], z: q[2], w: q[3] };
    // R as the previous step left it (step and reset end with quatToMat(q))
    t.r = ngc_ground::armor::trackfm::quat_to_mat(&t.q);
    t.w = v3(&s["w"]);
    t.i = v3(&s["I"]);
    t.mass = f64_of(&s["mass"]);
    t.t = f64_of(&s["t"]);
    t.payload = f64_of(&s["payload"]);
    let c = &s["ctl"];
    t.ctl.throttle = f64_of(&c["throttle"]);
    t.ctl.brake = f64_of(&c["brake"]);
    t.ctl.steer = f64_of(&c["steer"]);
    t.ctl.range = name(c["range"].as_str().unwrap());
    t.ctl.park = b(&c["park"]);
    t.ctl.starter = b(&c["starter"]);
    t.ctl.fuel_on = b(&c["fuelOn"]);
    let e = &s["eng"];
    t.eng.w = f64_of(&e["w"]);
    t.eng.running = b(&e["running"]);
    t.eng.crank = f64_of(&e["crank"]);
    t.eng.fuel = f64_of(&e["fuel"]);
    t.eng.inj = f64_of(&e["inj"]);
    t.eng.temp = f64_of(&e["temp"]);
    t.eng.oil_p = f64_of(&e["oilP"]);
    t.eng.flooded = b(&e["flooded"]);
    t.eng.grace = nan_or(&e["grace"]);
    t.eng.torque = f64_of(&e["torque"]);
    t.eng.power = f64_of(&e["power"]);
    t.eng.load = f64_of(&e["load"]);
    t.turb = f64_of(&s["turb"]);
    t.spr = pair(&s["spr"]);
    t.spr_ang = pair(&s["sprAng"]);
    t.track_pos = pair(&s["trackPos"]);
    t.range = name(s["range"].as_str().unwrap());
    t.shift_t = f64_of(&s["shiftT"]);
    t.auto_gear = f64_of(&s["autoGear"]);
    t.lockup = b(&s["lockup"]);
    let d = &s["dmg"];
    t.dmg.engine = f64_of(&d["engine"]);
    t.dmg.trans = f64_of(&d["trans"]);
    t.dmg.final_l = f64_of(&d["finalL"]);
    t.dmg.final_r = f64_of(&d["finalR"]);
    t.dmg.thrown = [b(&d["thrown"][0]), b(&d["thrown"][1])];
    t.dmg.steer = f64_of(&d["steer"]);
    t.dmg.brakes = f64_of(&d["brakes"]);
    let w = &s["water"];
    t.water.depth = f64_of(&w["depth"]);
    t.water.afloat = b(&w["afloat"]);
    t.water.inside = f64_of(&w["inside"]);
    t.water.pumps = b(&w["pumps"]);
    t.water.vane = b(&w["vane"]);
    t.water.ingress = f64_of(&w["ingress"]);
    t.water.sunk = b(&w["sunk"]);
    t.water.bilge = f64_of(&w["bilge"]);
    t.water.intake_t = nan_or(&w["intakeT"]);
    t.water.crew_flood = b(&w["crewFlood"]);
    t.water.sink_warn = b(&w["sinkWarn"]);
    t.water.extra_leak = f64_of(&w["extraLeak"]);
    t.sink = pair(&s["sink"]);
    t.load_f = pair(&s["loadF"]);
    t.slip_f = pair(&s["slipF"]);
    t.slip = pair(&s["slip"]);
    t.load = pair(&s["load"]);
    t.water_trq = pair(&s["waterTrq"]);
    t.hull_load = f64_of(&s["hullLoad"]);
    for side in 0..2 {
        for (i, wv) in s["wheels"][side].as_array().unwrap().iter().enumerate() {
            let wh = &mut t.wheels[side][i];
            wh.s = f64_of(&wv["s"]);
            wh.s_prev = f64_of(&wv["sPrev"]);
            wh.ds = f64_of(&wv["ds"]);
            wh.n = f64_of(&wv["N"]);
            wh.on = b(&wv["on"]);
            wh.j = v3(&wv["j"]);
            wh.a = f64_of(&wv["a"]);
            wh.hp = f64_of(&wv["hp"]);
            wh.raw = wv["raw"].as_f64();
            wh.edge = b(&wv["edge"]);
        }
        for (i, g) in s["gaps"][side].as_array().unwrap().iter().enumerate() {
            t.gaps[side][i].j = v3(&g["j"]);
            t.gaps[side][i].n = f64_of(&g["N"]);
        }
    }
    for r in s["contacts"].as_array().unwrap() {
        let r = f64s(r);
        let c = &mut t.contacts[r[0] as usize];
        c.j = [r[1], r[2], r[3]];
        c.big_n = r[4];
        c.d = r[5];
        c.on = r[6] != 0.0;
    }
    if !s["muzzle"].is_null() {
        let m = t.contacts.iter_mut().find(|c| c.name == "muzzle").unwrap();
        m.b = v3(&s["muzzle"]["b"]);
        m.n = v3(&s["muzzle"]["n"]);
    }
    let st = &s["state"];
    t.state.rolled = b(&st["rolled"]);
    t.state.bellied = b(&st["bellied"]);
    t.state.roll_t = f64_of(&st["rollT"]);
    t.state.bel_t = f64_of(&st["belT"]);
    t.state.throw_t = pair(&st["throwT"]);
    for (k, v) in s["lastEv"].as_object().unwrap() {
        t.last_ev.insert(name(k), f64_of(v));
    }
    for k in s["knocked"].as_array().unwrap() {
        t.knocked.insert(k.as_str().map(|s| s.to_string()).unwrap_or_else(|| k.to_string()));
    }
    t.obs_list = s["obsList"].as_array().unwrap().iter().map(obstacle_of).collect();
    if s["soil"].is_array() {
        t.soil = [soil_of_name(s["soil"][0].as_str().unwrap()), soil_of_name(s["soil"][1].as_str().unwrap())];
        let o = &s["out"];
        let n = |k: &str| f64_of(&o[k]);
        t.out.speed = n("speed");
        t.out.fwd = n("fwd");
        t.out.yaw_rate = n("yawRate");
        t.out.pitch = n("pitch");
        t.out.roll = n("roll");
        t.out.heading = n("heading");
        t.out.drawbar = n("drawbar");
        t.out.spr_torque = pair(&o["sprTorque"]);
        t.out.conv_sr = f64_of(&o["conv"]["sr"]);
        t.out.conv_tr = f64_of(&o["conv"]["tr"]);
        t.out.impact = n("impact");
    }
}

/// The sim's state in the exporter's `full()` shape (contacts sparse).
pub fn track_json(t: &TrackSim) -> Value {
    let e = &t.eng;
    let w = &t.water;
    let mut last_ev = serde_json::Map::new();
    for (k, v) in &t.last_ev {
        last_ev.insert((*k).into(), jn(*v));
    }
    let mut knocked: Vec<&String> = t.knocked.iter().collect();
    knocked.sort();
    let contacts: Vec<Value> = t
        .contacts
        .iter()
        .enumerate()
        .filter(|(_, c)| c.j[0] != 0.0 || c.j[1] != 0.0 || c.j[2] != 0.0 || c.big_n != 0.0 || c.d != 0.0 || c.on)
        .map(|(i, c)| json!([i, jn(c.j[0]), jn(c.j[1]), jn(c.j[2]), jn(c.big_n), jn(c.d), if c.on { 1 } else { 0 }]))
        .collect();
    let mz = t.contacts.iter().find(|c| c.name == "muzzle");
    let mut v = json!({
        "pos": t.pos, "vel": t.vel, "q": [t.q.x, t.q.y, t.q.z, t.q.w], "w": t.w, "I": t.i, "mass": t.mass, "t": t.t, "payload": t.payload,
        "ctl": { "throttle": t.ctl.throttle, "brake": t.ctl.brake, "steer": t.ctl.steer, "range": t.ctl.range, "park": t.ctl.park, "starter": t.ctl.starter, "fuelOn": t.ctl.fuel_on },
        "eng": { "w": e.w, "running": e.running, "crank": e.crank, "fuel": e.fuel, "inj": e.inj, "temp": e.temp, "oilP": e.oil_p, "flooded": e.flooded,
            "grace": jn(e.grace), "torque": e.torque, "power": e.power, "load": e.load },
        "turb": t.turb, "spr": t.spr, "sprAng": t.spr_ang, "trackPos": t.track_pos, "range": t.range, "shiftT": t.shift_t, "autoGear": t.auto_gear, "lockup": t.lockup,
        "dmg": { "engine": t.dmg.engine, "trans": t.dmg.trans, "finalL": t.dmg.final_l, "finalR": t.dmg.final_r, "thrown": t.dmg.thrown, "steer": t.dmg.steer, "brakes": t.dmg.brakes },
    });
    for x in [
        json!({
            "water": { "depth": w.depth, "afloat": w.afloat, "inside": w.inside, "pumps": w.pumps, "vane": w.vane, "ingress": w.ingress, "sunk": w.sunk, "bilge": w.bilge,
                "intakeT": jn(w.intake_t), "crewFlood": w.crew_flood, "sinkWarn": w.sink_warn, "extraLeak": w.extra_leak },
            "sink": t.sink, "loadF": t.load_f, "slipF": t.slip_f, "slip": t.slip, "load": t.load, "waterTrq": t.water_trq, "hullLoad": t.hull_load,
        }),
        json!({
            "wheels": t.wheels.iter().map(|side| side.iter().map(|w| json!({ "s": w.s, "sPrev": w.s_prev, "ds": w.ds, "N": w.n, "on": w.on, "j": w.j, "a": w.a, "hp": w.hp,
                "raw": w.raw, "edge": w.edge })).collect::<Vec<_>>()).collect::<Vec<_>>(),
        }),
        json!({
            "contacts": contacts,
            "muzzle": mz.map(|m| json!({ "b": m.b, "n": m.n })),
            "gaps": t.gaps.iter().map(|side| side.iter().map(|g| json!({ "j": g.j, "N": g.n })).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "state": { "rolled": t.state.rolled, "bellied": t.state.bellied, "rollT": t.state.roll_t, "belT": t.state.bel_t, "throwT": t.state.throw_t },
            "lastEv": Value::Object(last_ev), "knocked": knocked, "obsList": t.obs_list.iter().map(obstacle_json).collect::<Vec<_>>(),
            "soil": t.soil.map(|s| ngc_ground::armor::trackfm::soils()[s].id),
            "out": { "speed": t.out.speed, "fwd": t.out.fwd, "yawRate": t.out.yaw_rate, "pitch": t.out.pitch, "roll": t.out.roll, "heading": t.out.heading,
                "drawbar": t.out.drawbar, "sprTorque": t.out.spr_torque, "conv": { "sr": t.out.conv_sr, "tr": t.out.conv_tr }, "impact": t.out.impact },
        }),
    ] {
        v.as_object_mut().unwrap().extend(x.as_object().unwrap().clone());
    }
    v
}

pub fn tevent_json(e: &TEvent) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("type".into(), Value::from(e.ty));
    for (k, v) in &e.x {
        m.insert(
            (*k).into(),
            match v {
                EvVal::Num(n) => jn(*n),
                EvVal::Str(s) => Value::from(s.clone()),
                EvVal::Vec3(a) => json!(a),
                EvVal::Bool(b) => Value::Bool(*b),
                EvVal::Null => Value::Null,
            },
        );
    }
    Value::Object(m)
}
