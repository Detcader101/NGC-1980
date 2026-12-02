//! Shared by the wheeled-vehicle replay tests: the grounds the exporters describe as data
//! (tools/golden/ground/_support/wheeled.mjs `envOf`), loading a recorded JS state into a sim, the sim's state as the
//! exporter's `full()` shape, and a tree comparison with `ngc_golden::Acc`.
#![allow(dead_code)]

pub mod armor;
pub mod devground;
pub mod tank;
pub mod tankstate;

use ngc_core::jsmath;
use ngc_golden::{Acc, Value, f64_of, f64s};
use ngc_ground::wheeled::damage::{Damage, DmgState, SeatDmg, TyreDmg};
use ngc_ground::wheeled::index::TerrainEnv;
use ngc_ground::wheeled::spec;
use ngc_ground::wheeled::tyre::surf_of_name;
use ngc_ground::wheeled::vehiclefm::{CollideOut, Ctl, Env, EvVal, Event, GroundOut, Range, Rnd, SimOpts, VehicleSim};
use std::cell::RefCell;
use std::rc::Rc;

// ------------------------------------------------------------------------------------------------ grounds
/// The env a desc describes.
pub enum DescEnv {
    Simple(SimpleEnv),
    Lumpy(TerrainEnv),
    Dev(devground::DevGround),
}

pub struct SimpleEnv {
    pub d: Value,
    pub g: f64,
    pub wind: Option<[f64; 3]>,
    pub ambient: f64,
}

fn num(d: &Value, k: &str) -> Option<f64> {
    if d[k].is_null() { None } else { Some(f64_of(&d[k])) }
}

impl SimpleEnv {
    fn fill(&self, o: &mut GroundOut, h: f64, nx: f64, ny: f64, nz: f64, surf: usize) {
        o.h = h;
        o.nx = nx;
        o.ny = ny;
        o.nz = nz;
        o.surf = surf;
        o.vx = num(&self.d, "vx").unwrap_or(0.0);
        o.vy = 0.0;
        o.vz = num(&self.d, "vz").unwrap_or(0.0);
        if let Some(mu) = num(&self.d, "mu") {
            o.mu = Some(mu);
        }
    }
    fn surf(&self, k: &str) -> usize {
        f64_of(&self.d[k]) as usize
    }
}

impl Env for SimpleEnv {
    fn g(&self) -> f64 {
        self.g
    }
    fn ground(&mut self, x: f64, z: f64, o: &mut GroundOut) {
        let d = &self.d;
        match d["kind"].as_str().unwrap() {
            "flat" => self.fill(o, num(d, "h").unwrap_or(0.0), 0.0, 1.0, 0.0, self.surf("surf")),
            "grade" => {
                let g = f64_of(&d["grade"]);
                let z0 = f64_of(&d["z0"]);
                let n = jsmath::hypot2(g, 1.0);
                let up = z < z0;
                self.fill(
                    o,
                    if up { (z0 - z) * g } else { 0.0 },
                    0.0,
                    if up { 1.0 / n } else { 1.0 },
                    if up { g / n } else { 0.0 },
                    self.surf("surf"),
                )
            }
            "tilt" => {
                let th = f64_of(&d["th"]);
                self.fill(o, -x * jsmath::tan(th), jsmath::sin(th), jsmath::cos(th), 0.0, self.surf("surf"))
            }
            "pond" => {
                let depth = f64_of(&d["depth"]);
                let z0 = f64_of(&d["z0"]);
                let l = depth * 6.0;
                let n = jsmath::hypot2(1.0, 1.0 / 6.0);
                let t = z0 - z;
                let s = t > 0.0 && t < l;
                self.fill(
                    o,
                    if t <= 0.0 { 0.0 } else { -jsmath::min(depth, t / 6.0) },
                    0.0,
                    if s { 1.0 / n } else { 1.0 },
                    if s { -(1.0 / 6.0) / n } else { 0.0 },
                    self.surf("surf"),
                )
            }
            "split" => {
                let v = if d["axis"] == "x" { x } else { z };
                let s = if v > f64_of(&d["at"]) { self.surf("b") } else { self.surf("a") };
                self.fill(o, 0.0, 0.0, 1.0, 0.0, s)
            }
            "ledge" => {
                let s = x > 0.0 && z < -3.0 && z > -3.9;
                self.fill(o, if s { 0.2 } else { 0.0 }, 0.0, 1.0, 0.0, 2)
            }
            "step" => self.fill(o, if z < -3.0 { 0.457 } else { 0.0 }, 0.0, 1.0, 0.0, 0),
            "wall" => self.fill(o, 0.0, 0.0, 1.0, 0.0, self.surf("surf")),
            k => panic!("env kind {k}"),
        }
    }
    fn has_water(&self) -> bool {
        self.d["kind"] == "pond"
    }
    fn water(&mut self, _x: f64, z: f64) -> f64 {
        if z < f64_of(&self.d["z0"]) { 0.0 } else { f64::NEG_INFINITY }
    }
    fn has_collide(&self) -> bool {
        self.d["kind"] == "wall"
    }
    fn collide(&mut self, x: f64, _y: f64, _z: f64, r: f64, o: &mut CollideOut) -> bool {
        let depth = x + r - f64_of(&self.d["at"]);
        if depth <= 0.0 {
            return false;
        }
        o.depth = depth;
        o.nx = -1.0;
        o.ny = 0.0;
        o.nz = 0.0;
        o.vx = 0.0;
        o.vy = 0.0;
        o.vz = 0.0;
        o.mu = num(&self.d, "cmu");
        o.id = Some("wall".into());
        true
    }
    fn wind(&self) -> Option<[f64; 3]> {
        self.wind
    }
    fn ambient(&self) -> f64 {
        self.ambient
    }
}

/// tools/golden/ground/_support/wheeled.mjs `envOf(desc)`.
pub fn env_of(d: &Value) -> DescEnv {
    let g = num(d, "g").unwrap_or(9.81);
    match d["kind"].as_str().unwrap() {
        "lumpy" => {
            let mut t = TerrainEnv::new(Box::new(|x, z| 0.3 * jsmath::sin(x / 9.0) * jsmath::cos(z / 11.0)));
            t.surface =
                Some(Box::new(|_x, z| if z.abs() < 25.0 { surf_of_name("tarmac") } else { surf_of_name("dirt") }));
            t.g = g;
            DescEnv::Lumpy(t)
        }
        "devground" => DescEnv::Dev(devground::DevGround { g }),
        _ => DescEnv::Simple(SimpleEnv {
            d: d.clone(),
            g,
            wind: if d["wind"].is_null() {
                None
            } else {
                let w = f64s(&d["wind"]);
                Some([w[0], w[1], w[2]])
            },
            ambient: num(d, "ambient").unwrap_or(24.0),
        }),
    }
}
impl DescEnv {
    pub fn env(&mut self) -> &mut dyn Env {
        match self {
            DescEnv::Simple(e) => e,
            DescEnv::Lumpy(e) => e,
            DescEnv::Dev(e) => e,
        }
    }
}

// ------------------------------------------------------------------------------------------------ JSON helpers
/// Put back the negative zeros JSON dropped (paths like "before.q.0").
pub fn apply_negz(v: &mut Value, paths: &Value) {
    let Some(paths) = paths.as_array() else { return };
    for p in paths {
        let mut cur = &mut *v;
        for k in p.as_str().unwrap().split('.') {
            cur = if let Ok(i) = k.parse::<usize>() {
                if cur.is_array() { &mut cur[i] } else { &mut cur[k] }
            } else {
                &mut cur[k]
            };
        }
        *cur = Value::from(-0.0_f64);
    }
}
pub fn v3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}
fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn nan_or(v: &Value) -> f64 {
    if v.is_null() { f64::NAN } else { f64_of(v) }
}
pub fn range_of(v: &Value) -> Option<Range> {
    match v.as_str() {
        Some("H") => Some(Range::H),
        Some("L") => Some(Range::L),
        Some("N") => Some(Range::N),
        _ => None,
    }
}

/// A recorded `ctl` object.
pub fn ctl_of(c: &Value) -> Ctl {
    let n = |k: &str| if c[k].is_number() { f64_of(&c[k]) } else { 0.0 };
    Ctl {
        throttle: n("throttle"),
        brake: n("brake"),
        clutch: if c["clutch"].is_number() { Some(f64_of(&c["clutch"])) } else { None },
        steer: n("steer"),
        handbrake: n("handbrake"),
        gear: n("gear"),
        range: range_of(&c["range"]),
        fwd: b(&c["fwd"]),
        lock: b(&c["lock"]),
        ignition: c["ignition"] != Value::Bool(false),
        starter: b(&c["starter"]),
        horn: b(&c["horn"]),
        kit: b(&c["kit"]),
    }
}

/// An event object `{ e, ...x }` from the JSON.
pub fn event_of(v: &Value) -> Event {
    let e: &'static str = Box::leak(v["e"].as_str().unwrap().to_string().into_boxed_str());
    let mut x = Vec::new();
    for (k, val) in v.as_object().unwrap() {
        if k == "e" {
            continue;
        }
        let k: &'static str = Box::leak(k.clone().into_boxed_str());
        let ev = match val {
            Value::Number(_) => EvVal::Num(f64_of(val)),
            Value::String(s) => EvVal::Str(s.clone()),
            Value::Array(_) => EvVal::Vec3(v3(val)),
            Value::Bool(b) => EvVal::Bool(*b),
            _ => EvVal::Null,
        };
        x.push((k, ev));
    }
    Event { e, x }
}
pub fn event_json(e: &Event) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("e".into(), Value::from(e.e));
    for (k, v) in &e.x {
        m.insert(
            (*k).into(),
            match v {
                EvVal::Num(n) => jn(*n),
                EvVal::Str(s) => Value::from(s.clone()),
                EvVal::Vec3(a) => Value::Array(a.iter().map(|x| jn(*x)).collect()),
                EvVal::Bool(b) => Value::Bool(*b),
                EvVal::Null => Value::Null,
            },
        );
    }
    Value::Object(m)
}
/// A number for a snapshot: NaN (undefined in the JS) as null.
pub fn jn(x: f64) -> Value {
    if x.is_nan() { Value::Null } else { Value::from(x) }
}
fn jo(x: Option<f64>) -> Value {
    x.map_or(Value::Null, jn)
}
fn ja(a: &[f64]) -> Value {
    Value::Array(a.iter().map(|x| jn(*x)).collect())
}

// ------------------------------------------------------------------------------------------------ dice
/// Replays recorded draws; `left()` / `over()` tell whether the port drew exactly as many.
pub struct Replay {
    pub draws: Vec<f64>,
    pub i: usize,
    pub over: usize,
}
pub fn replay(draws: Vec<f64>) -> (Rnd, Rc<RefCell<Replay>>) {
    let r = Rc::new(RefCell::new(Replay { draws, i: 0, over: 0 }));
    let r2 = r.clone();
    let f: Rnd = Rc::new(RefCell::new(move || {
        let mut s = r2.borrow_mut();
        if s.i < s.draws.len() {
            s.i += 1;
            s.draws[s.i - 1]
        } else {
            s.over += 1;
            0.5
        }
    }));
    (f, r)
}

// ------------------------------------------------------------------------------------------------ state
pub fn dmg_state_of(d: &Value) -> DmgState {
    let n = |k: &str| f64_of(&d[k]);
    DmgState {
        engine: n("engine"),
        oil: n("oil"),
        coolant: n("coolant"),
        fuel_tank: n("fuelTank"),
        battery: n("battery"),
        radiator: n("radiator"),
        gearbox: n("gearbox"),
        steering: n("steering"),
        brakes: n("brakes"),
        brake_leak: n("brakeLeak"),
        pull: n("pull"),
        oil_leak: n("oilLeak"),
        cool_leak: n("coolLeak"),
        fuel_leak: n("fuelLeak"),
        fire: n("fire"),
        fire_t: n("fireT"),
        wrecked: b(&d["wrecked"]),
        cause: d["cause"].as_str().map(|s| s.to_string()),
        tyres: d["tyres"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| TyreDmg {
                pressure: f64_of(&t["pressure"]),
                leak: f64_of(&t["leak"]),
                blown: b(&t["blown"]),
                flat_ev: b(&t["flatEv"]),
            })
            .collect(),
        seats: d["seats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| SeatDmg {
                id: s["id"].as_str().unwrap().into(),
                occupied: b(&s["occupied"]),
                hp: f64_of(&s["hp"]),
                dead: b(&s["dead"]),
            })
            .collect(),
        overheat_t: n("overheatT"),
    }
}
pub fn dmg_json(d: &DmgState) -> Value {
    serde_json::json!({
        "engine": d.engine, "oil": d.oil, "coolant": d.coolant, "fuelTank": d.fuel_tank, "battery": d.battery, "radiator": d.radiator,
        "gearbox": d.gearbox, "steering": d.steering, "brakes": d.brakes, "brakeLeak": d.brake_leak, "pull": d.pull,
        "oilLeak": d.oil_leak, "coolLeak": d.cool_leak, "fuelLeak": d.fuel_leak, "fire": d.fire, "fireT": d.fire_t, "wrecked": d.wrecked,
        "cause": d.cause.clone(), "overheatT": d.overheat_t,
        "tyres": d.tyres.iter().map(|t| serde_json::json!({ "pressure": t.pressure, "leak": t.leak, "blown": t.blown, "flatEv": t.flat_ev })).collect::<Vec<_>>(),
        "seats": d.seats.iter().map(|s| serde_json::json!({ "id": s.id, "occupied": s.occupied, "hp": s.hp, "dead": s.dead })).collect::<Vec<_>>(),
    })
}

/// A fresh sim of `spec_id` with the recorded inputs (`inputs()` of the exporter) loaded.
pub fn load_sim(spec_id: &str, s: &Value, rnd: Rnd) -> VehicleSim {
    let sp = Rc::new(spec::by_id(spec_id));
    let mut sim = VehicleSim::new(sp.clone(), SimOpts::default(), rnd.clone());
    sim.pos = v3(&s["pos"]);
    let q = f64s(&s["q"]);
    sim.q = [q[0], q[1], q[2], q[3]];
    sim.vel = v3(&s["vel"]);
    sim.w = v3(&s["w"]);
    sim.l = v3(&s["L"]);
    sim.cgw = v3(&s["cgw"]);
    sim.cgb = v3(&s["cgb"]);
    sim.mass_now = f64_of(&s["massNow"]);
    sim.inertia = v3(&s["I"]);
    sim.load_kg = f64_of(&s["loadKg"]);
    sim.gear = f64_of(&s["gear"]) as i32;
    sim.range = range_of(&s["range"]).unwrap();
    sim.shift_t = f64_of(&s["shiftT"]);
    sim.speed = f64_of(&s["speed"]);
    sim.up = v3(&s["up"]);
    sim.fwdv = v3(&s["fwdv"]);
    if !s["heading"].is_null() {
        sim.heading = f64_of(&s["heading"]);
    }
    // the rest of updatePose's outputs, when the record has them (full() snapshots)
    if s["pitch"].is_number() {
        sim.pitch = f64_of(&s["pitch"]);
        sim.roll = f64_of(&s["roll"]);
        sim.yaw_rate = f64_of(&s["yawRate"]);
        sim.kmh = f64_of(&s["kmh"]);
        sim.upside_down = b(&s["upsideDown"]);
    }
    let e = &s["eng"];
    sim.eng.running = b(&e["running"]);
    sim.eng.crank = f64_of(&e["crank"]);
    sim.eng.misfire = f64_of(&e["misfire"]);
    sim.eng.wet = f64_of(&e["wet"]);
    sim.eng.seized = b(&e["seized"]);
    sim.eng.hydrolock = b(&e["hydrolock"]);
    sim.eng.boost = f64_of(&e["boost"]);
    sim.eng.temp = f64_of(&e["temp"]);
    sim.eng.run_t = nan_or(&e["runT"]);
    sim.eng.rpm = f64_of(&e["rpm"]);
    sim.fuel_l = f64_of(&s["fuelL"]);
    sim.air_psi = f64_of(&s["airPsi"]);
    sim.battery = f64_of(&s["battery"]);
    sim.horn = b(&s["horn"]);
    sim.lights = b(&s["lights"]);
    sim.odometer = f64_of(&s["odometer"]);
    sim.trip_fuel = f64_of(&s["tripFuel"]);
    sim.acc = v3(&s["acc"]);
    sim.t = f64_of(&s["t"]);
    sim.ev_cool.clear();
    for (k, v) in s["evCool"].as_object().unwrap() {
        sim.ev_cool.insert(Box::leak(k.clone().into_boxed_str()), f64_of(v));
    }
    let m = &s["mods"];
    sim.mods.power = f64_of(&m["power"]);
    sim.mods.brake = f64_of(&m["brake"]);
    sim.mods.steer = opt(&m["steer"]);
    sim.mods.pull = opt(&m["pull"]).unwrap_or(0.0);
    sim.mods.drive = opt(&m["drive"]);
    sim.last_up = f64_of(&s["lastUp"]);
    sim.last_brake = opt(&s["lastBrake"]).unwrap_or(0.0);
    sim.wet_brakes = opt(&s["wetBrakes"]).unwrap_or(0.0);
    sim.between = s["between"].as_array().unwrap().iter().map(event_of).collect();
    sim.sub_dt = f64_of(&s["sub"]);
    sim.probes = f64_of(&s["probes"]) as u32;
    sim.lam_clutch = f64_of(&s["lamClutch"]);
    sim.gout.mu = opt(&s["goutMu"]);
    sim.gout2.mu = opt(&s["gout2Mu"]);
    sim.solver.w = f64s(&s["sw"]);
    for (i, w) in s["wheels"].as_array().unwrap().iter().enumerate() {
        let wh = &mut sim.wheels[i];
        wh.s = f64_of(&w["s"]);
        wh.sv = f64_of(&w["sv"]);
        wh.pen_prev = f64_of(&w["penPrev"]);
        wh.contact = b(&w["contact"]);
        wh.fbx = f64_of(&w["Fbx"]);
        wh.spin = f64_of(&w["spin"]);
        if w["ts"].is_object() {
            // a full() snapshot (the API records): every field
            let t = &w["ts"];
            let n = |k: &str| nan_or(&t[k]);
            wh.ts.ux = n("ux");
            wh.ts.uy = n("uy");
            wh.ts.sink = n("sink");
            wh.ts.plow = n("plow");
            wh.ts.bull = n("bull");
            wh.ts.kappa = n("kappa");
            wh.ts.alpha = n("alpha");
            wh.ts.fx = n("Fx");
            wh.ts.fy = n("Fy");
            wh.ts.slide = n("slide");
            wh.ts.mu = n("mu");
            wh.ts.crr = n("crr");
            wh.ts.slip_v = n("slipV");
            wh.ts.pressure = n("pressure");
            wh.ts.flat = n("flat");
            wh.omega = nan_or(&w["omega"]);
            wh.camber = nan_or(&w["camber"]);
            wh.toe = nan_or(&w["toe"]);
            wh.vx = nan_or(&w["vx"]);
            wh.vy = nan_or(&w["vy"]);
            continue;
        }
        wh.ts.ux = f64_of(&w["ux"]);
        wh.ts.uy = f64_of(&w["uy"]);
        wh.ts.sink = f64_of(&w["sink"]);
        wh.ts.plow = f64_of(&w["plow"]);
        wh.ts.flat = f64_of(&w["flat"]);
        if !w["camber"].is_null() {
            wh.camber = f64_of(&w["camber"]);
            wh.toe = nan_or(&w["toe"]);
            wh.vx = f64_of(&w["vx"]);
            wh.vy = f64_of(&w["vy"]);
            wh.ts.bull = f64_of(&w["bull"]);
            wh.ts.kappa = f64_of(&w["kappa"]);
            wh.ts.alpha = f64_of(&w["alpha"]);
            wh.ts.mu = f64_of(&w["mu"]);
            wh.ts.crr = f64_of(&w["crr"]);
            wh.ts.slide = f64_of(&w["tslide"]);
            wh.ts.slip_v = f64_of(&w["slipV"]);
            wh.ts.pressure = f64_of(&w["pressure"]);
        }
    }
    if !s["dmg"].is_null() {
        let mut d = Damage::new(sp, rnd);
        d.state = dmg_state_of(&s["dmg"]);
        sim.dmg = Some(Box::new(d));
    }
    sim
}

/// The sim's state in the exporter's `full()` shape.
pub fn full_json(s: &VehicleSim) -> Value {
    let e = &s.eng;
    let wheels: Vec<Value> = s
        .wheels
        .iter()
        .map(|w| {
            serde_json::json!({
                "s": jn(w.s), "sv": jn(w.sv), "penPrev": jn(w.pen_prev), "N": jn(w.n), "Fz": jn(w.fz), "Fs": jn(w.fs), "Fd": jn(w.fd), "Fbx": jn(w.fbx),
                "Fjack": jn(w.fjack), "steer": jn(w.steer), "spin": jn(w.spin), "omega": jn(w.omega), "surf": w.surf, "muScale": jn(w.mu_scale), "camber": jn(w.camber),
                "cx": jn(w.cx), "cy": jn(w.cy), "cz": jn(w.cz), "vx": jn(w.vx), "vy": jn(w.vy), "rEff": jn(w.r_eff), "slide": jn(w.slide), "depthW": jn(w.depth_w),
                "brakeT": jn(w.brake_t), "Hx": jn(w.hx), "Hy": jn(w.hy), "Hz": jn(w.hz), "Cx": jn(w.wcx), "Cy": jn(w.wcy), "Cz": jn(w.wcz),
                "nx": jn(w.nx), "ny": jn(w.ny), "nz": jn(w.nz), "gvx": jn(w.gvx), "gvy": jn(w.gvy), "gvz": jn(w.gvz), "toe": jn(w.toe), "tq": jn(w.tq),
                "contact": w.contact, "wasContact": w.was_contact, "air": w.air, "pt": w.pt,
                "ts": { "ux": jn(w.ts.ux), "uy": jn(w.ts.uy), "sink": jn(w.ts.sink), "plow": jn(w.ts.plow), "bull": jn(w.ts.bull), "kappa": jn(w.ts.kappa),
                  "alpha": jn(w.ts.alpha), "Fx": jn(w.ts.fx), "Fy": jn(w.ts.fy), "slide": jn(w.ts.slide), "mu": jn(w.ts.mu), "crr": jn(w.ts.crr),
                  "slipV": jn(w.ts.slip_v), "pressure": jn(w.ts.pressure), "flat": jn(w.ts.flat) },
            })
        })
        .collect();
    let mut ev_cool = serde_json::Map::new();
    for (k, v) in &s.ev_cool {
        ev_cool.insert((*k).into(), jn(*v));
    }
    serde_json::json!({
        "pos": ja(&s.pos), "q": ja(&s.q), "vel": ja(&s.vel), "w": ja(&s.w), "L": ja(&s.l), "cgw": ja(&s.cgw), "cgb": ja(&s.cgb),
        "massNow": jn(s.mass_now), "I": ja(&s.inertia), "loadKg": jn(s.load_kg), "gear": s.gear, "range": s.range.name(), "shiftT": jn(s.shift_t),
        "speed": jn(s.speed), "up": ja(&s.up), "fwdv": ja(&s.fwdv),
        "eng": { "running": e.running, "crank": jn(e.crank), "misfire": jn(e.misfire), "wet": jn(e.wet), "seized": e.seized, "hydrolock": e.hydrolock,
          "boost": jn(e.boost), "temp": jn(e.temp), "runT": jn(e.run_t), "rpm": jn(e.rpm), "thr": jn(e.thr), "tq": jn(e.tq), "tqInd": jn(e.tq_ind),
          "power": jn(e.power), "fuelFlow": jn(e.fuel_flow), "oilP": jn(e.oil_p), "starter": e.starter, "smoke": jn(e.smoke), "load": jn(e.load),
          "governed": e.governed, "fric": jn(e.fric) },
        "fuelL": jn(s.fuel_l), "airPsi": jn(s.air_psi), "battery": jn(s.battery), "horn": s.horn, "lights": s.lights, "odometer": jn(s.odometer),
        "tripFuel": jn(s.trip_fuel), "acc": ja(&s.acc), "t": jn(s.t), "evCool": Value::Object(ev_cool),
        "mods": { "power": jn(s.mods.power), "brake": jn(s.mods.brake), "steer": jo(s.mods.steer), "pull": jn(s.mods.pull), "drive": jo(s.mods.drive) },
        "lastUp": jn(s.last_up), "lastBrake": jn(s.last_brake), "wetBrakes": jn(s.wet_brakes),
        "between": s.between.iter().map(event_json).collect::<Vec<_>>(),
        "sub": jn(s.sub_dt), "probes": s.probes, "lamClutch": jn(s.lam_clutch), "goutMu": jo(s.gout.mu), "gout2Mu": jo(s.gout2.mu), "sw": ja(&s.solver.w),
        "wheels": wheels,
        "dmg": s.dmg.as_ref().map_or(Value::Null, |d| dmg_json(&d.state)),
        "fwd": s.fwd, "lock": s.lock, "kit": s.kit, "clutchEng": jn(s.clutch_eng), "genOn": s.gen_on, "amps": jn(s.amps), "kmh": jn(s.kmh),
        "slipMax": jn(s.slip_max), "yawRate": jn(s.yaw_rate), "latG": jn(s.lat_g), "lonG": jn(s.lon_g), "roll": jn(s.roll), "pitch": jn(s.pitch),
        "heading": jn(s.heading), "inWater": jn(s.in_water), "depth": jn(s.depth), "hullContact": jn(s.hull_contact), "onGround": s.on_ground,
        "upsideDown": s.upside_down, "contactForce": jn(s.contact_force), "clutchTq": jn(s.clutch_tq), "spragTq": jo(s.sprag_tq),
        "steerC": jn(s.steer_c), "throttleCmd": jn(s.throttle_cmd),
    })
}

/// The part of a `full()` tree an API call (reset, placeOnGround, ...) sets: the body, pose, mass, engine and shaft
/// state, the wheels' travel and tyre states (the per-substep outputs are not touched by the calls).
pub fn api_subset(v: &Value) -> Value {
    const TOP: [&str; 24] = [
        "pos",
        "q",
        "vel",
        "w",
        "L",
        "cgw",
        "cgb",
        "massNow",
        "I",
        "loadKg",
        "gear",
        "range",
        "speed",
        "up",
        "fwdv",
        "heading",
        "pitch",
        "roll",
        "yawRate",
        "kmh",
        "upsideDown",
        "fuelL",
        "airPsi",
        "sw",
    ];
    const ENG: [&str; 4] = ["rpm", "running", "temp", "seized"];
    const WH: [&str; 7] = ["s", "sv", "penPrev", "contact", "omega", "Fbx", "ts"];
    let mut o = serde_json::Map::new();
    for k in TOP {
        o.insert(k.into(), v[k].clone());
    }
    let mut e = serde_json::Map::new();
    for k in ENG {
        e.insert(k.into(), v["eng"][k].clone());
    }
    o.insert("eng".into(), Value::Object(e));
    let wheels: Vec<Value> = v["wheels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            let mut m = serde_json::Map::new();
            for k in WH {
                m.insert(k.into(), w[k].clone());
            }
            Value::Object(m)
        })
        .collect();
    o.insert("wheels".into(), Value::Array(wheels));
    Value::Object(o)
}

/// Compare a computed tree with the golden one. Keys the golden lacks are not compared; a key the computed tree lacks
/// fails. `skip_null` lists keys whose golden null means "undefined in the JS" and is not compared.
pub fn compare_tree(acc: &mut Acc, got: &Value, want: &Value, at: &str, skip_null: &[&str]) {
    match want {
        Value::Object(m) => {
            for (k, w) in m {
                let p = format!("{at}.{k}");
                if w.is_null() && skip_null.contains(&k.as_str()) {
                    continue;
                }
                match got.get(k) {
                    Some(g) => compare_tree(acc, g, w, &p, skip_null),
                    None => acc.eq("present", "missing", || p.clone()),
                }
            }
        }
        Value::Array(a) => {
            let ga = got.as_array();
            match ga {
                Some(ga) if ga.len() == a.len() => {
                    for (i, w) in a.iter().enumerate() {
                        compare_tree(acc, &ga[i], w, &format!("{at}[{i}]"), skip_null)
                    }
                }
                _ => acc.eq(format!("{got}"), format!("{want}"), || format!("{at} (array)")),
            }
        }
        Value::Number(_) => {
            let g = if got.is_null() { f64::NAN } else { got.as_f64().unwrap_or(f64::NAN) };
            acc.val(g, want, || at.to_string());
        }
        Value::Null => {
            let g = if got.is_null() { f64::NAN } else { got.as_f64().unwrap_or(0.0) };
            acc.num(g, f64::NAN, || at.to_string());
        }
        _ => acc.eq(got.clone(), want.clone(), || at.to_string()),
    }
}

// ------------------------------------------------------------------------------------------------ bench grounds
type GroundFn = Box<dyn FnMut(f64, f64, &mut GroundOut)>;
type WaterFn = Box<dyn FnMut(f64, f64) -> f64>;
/// A ground written as closures (the node benches' inline envs).
pub struct FnEnv {
    pub g: f64,
    pub ground: GroundFn,
    pub water: Option<WaterFn>,
}
impl FnEnv {
    pub fn new(g: f64, ground: impl FnMut(f64, f64, &mut GroundOut) + 'static) -> FnEnv {
        FnEnv { g, ground: Box::new(ground), water: None }
    }
}
impl Env for FnEnv {
    fn g(&self) -> f64 {
        self.g
    }
    fn ground(&mut self, x: f64, z: f64, out: &mut GroundOut) {
        (self.ground)(x, z, out)
    }
    fn has_water(&self) -> bool {
        self.water.is_some()
    }
    fn water(&mut self, x: f64, z: f64) -> f64 {
        match self.water.as_mut() {
            Some(w) => w(x, z),
            None => f64::NEG_INFINITY,
        }
    }
}
/// The bench's `o.h = h; o.nx = nx; ...; o.vx = o.vy = o.vz = 0`.
pub fn put(o: &mut GroundOut, h: f64, nx: f64, ny: f64, nz: f64, surf: usize) {
    o.h = h;
    o.nx = nx;
    o.ny = ny;
    o.nz = nz;
    o.surf = surf;
    o.vx = 0.0;
    o.vy = 0.0;
    o.vz = 0.0;
}

/// A bench check: prints like the node bench and counts.
pub struct Bench {
    pub pass: usize,
    pub fail: Vec<String>,
}
impl Bench {
    pub fn new() -> Bench {
        Bench { pass: 0, fail: Vec::new() }
    }
    pub fn check(&mut self, name: &str, ok: bool, got: &str, want: &str) {
        println!(
            "{}  {:<58} {}{}",
            if ok { "PASS" } else { "FAIL" },
            name,
            got,
            if want.is_empty() { String::new() } else { format!("   (want {want})") }
        );
        if ok {
            self.pass += 1;
        } else {
            self.fail.push(name.to_string());
        }
    }
    pub fn done(&self) {
        println!("{} passed, {} failed", self.pass, self.fail.len());
        assert!(self.fail.is_empty(), "failed: {:?}", self.fail);
    }
}
pub fn fx(v: f64, d: usize) -> String {
    ngc_core::jsutil::to_fixed(v, d)
}
