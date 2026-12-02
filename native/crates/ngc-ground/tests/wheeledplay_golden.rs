#![recursion_limit = "512"]
//! wheeledcraft.js (+ cabin.js's switches) against the JS: native/golden/ground/wheeledplay.json.gz (exporter:
//! tools/golden/ground/wheeledplay.mjs). Every record is ONE call from outside (a frame = `update` + `render_tick` +
//! `camera` + `hud`; idle; enter, exit, setSeat, key, click, look, spawnAt, canExit, exitSpots, aimAt, hurt, damage,
//! afterWar) from the recorded JS state of the craft (the sim, the driver, the damage model, the gun, the cab, the
//! platform rider and every field of `V`), on the ground host's stub world 'interior' with the stub WORLD
//! (common/wworld.rs) and the ALBATROSS where the record puts her. The host's calls (say, the events, the sounds, the
//! wreck, the push, the seat and get-out requests, the rounds fired) are compared in order, the dice replayed.
//!
//! `cargo test -p ngc-ground --test wheeledplay_golden -- --nocapture` prints the bit-identical shares.

mod common;
#[path = "common/groundworld.rs"]
mod groundworld;
#[path = "common/wworld.rs"]
mod wworld;

use common::*;
use groundworld::*;
use ngc_core::jsmath;
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_ground::play::wheeledplay::*;
use ngc_ground::root::platform::{Carried, Loc};
use ngc_ground::wheeled::driver::{Input, Mode};
use ngc_ground::wheeled::vehiclefm::{Event, Rnd};
use ngc_ground::wheeled::vehicleguns::GunRounds;
use ngc_ground::wheeled::wheeledenv::WorldEnv;
use ngc_ground::wheeled::wheelinput::{WheelRead, wheel_id};
use serde_json::json;
use std::cell::RefCell;

/// the craft's own id in the world (none of the stub world's crafts or vehicles)
const SELF_ID: u64 = 101;

// ------------------------------------------------------------------------------------------------ the host
#[derive(Default)]
struct Host {
    hooks: Vec<Value>,
    active: bool,
    hover: Option<String>,
}
thread_local!(static HOST: RefCell<Host> = RefCell::new(Host::default()));
fn hook(v: Value) {
    HOST.with(|h| h.borrow_mut().hooks.push(v));
}
/// the other vehicles' masses (wheeledplay.mjs OTHER_MASS)
fn other_mass(id: u64) -> f64 {
    match id {
        21 => 1150.0,
        22 => 5900.0,
        _ => panic!("bump into {id}"),
    }
}
impl WheeledHost for Stub {
    fn say(&mut self, text: &str, secs: f64) {
        hook(json!(["say", text, secs]));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        hook(json!(["feed", text, kind]));
    }
    fn is_active(&self) -> bool {
        HOST.with(|h| h.borrow().active)
    }
    fn on_event(&mut self, e: &Event) {
        hook(json!(["onEvent", e.e]));
    }
    fn crew_hit(&mut self, e: &Event) {
        hook(json!(["crewHit", event_json(e)["seat"]]));
    }
    fn thump(&mut self, v: f64) {
        hook(json!(["thump", v]));
    }
    fn boom(&mut self, v: f64) {
        hook(json!(["boom", v]));
    }
    fn wreck_fx(&mut self, p: [f64; 3], scale: f64, mil: bool) {
        hook(json!(["explode", p, scale, mil]));
    }
    fn unit_lost(&mut self, cause: &str, me: bool) {
        hook(json!(["unitLost", cause, me]));
    }
    fn on_fire(&mut self, n: u32) {
        hook(json!(["onFire", n]));
    }
    fn bump(&mut self, other: u64, at: [f64; 3], n: [f64; 3], speed: f64, my_mass: f64) {
        // wheeledcraft.js bump(e): O.wake(); O.sim.impulse(e.at, [-n0 J, -n1 J 0, -n2 J]), J = min(masses) speed / 2
        let m = jsmath::min(my_mass, other_mass(other));
        let j = m * speed * 0.5;
        hook(json!(["wake", other]));
        hook(json!(["impulse", other, at, [-n[0] * j, -n[1] * j * 0.0, -n[2] * j]]));
    }
    fn hover(&self) -> Option<String> {
        HOST.with(|h| h.borrow().hover.clone())
    }
    fn get_in_out(&mut self) {
        hook(json!(["getInOut"]));
    }
    fn cycle_seat(&mut self, d: i32) {
        hook(json!(["cycleSeat", d]));
    }
    fn key(&mut self, code: &str) -> bool {
        hook(json!(["key", code]));
        false
    }
    fn on_enter(&mut self) {
        hook(json!(["onEnter"]));
    }
    fn on_exit(&mut self) {
        hook(json!(["onExit"]));
    }
    fn ride_tick(&mut self, dt: f64) {
        hook(json!(["rideTick", dt]));
    }
}

// ------------------------------------------------------------------------------------------------ state in and out
fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn or0(v: &Value) -> f64 {
    if v.is_null() { 0.0 } else { f64_of(v) }
}
fn mode_of(v: &Value) -> Mode {
    match v.as_str().unwrap() {
        "semi" => Mode::Semi,
        "manual" => Mode::Manual,
        _ => Mode::Auto,
    }
}
fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Auto => "auto",
        Mode::Semi => "semi",
        Mode::Manual => "manual",
    }
}
fn input_of(v: &Value) -> Input {
    Input {
        throttle: f64_of(&v["throttle"]),
        brake: f64_of(&v["brake"]),
        steer: f64_of(&v["steer"]),
        steer_abs: b(&v["steerAbs"]),
        handbrake: f64_of(&v["handbrake"]),
        clutch: f64_of(&v["clutch"]),
        shift_up: b(&v["shiftUp"]),
        shift_down: b(&v["shiftDown"]),
        gear: None,
        range: range_of(&v["range"]),
        fwd: v["fwd"].as_bool(),
        lock: v["lock"].as_bool(),
        ignition: v["ignition"].as_bool(),
        starter: v["starter"].as_bool(),
        horn: v["horn"].as_bool(),
        kit: v["kit"].as_bool(),
    }
}
fn input_json(i: &Input) -> Value {
    json!({ "throttle": i.throttle, "brake": i.brake, "steer": i.steer, "steerAbs": i.steer_abs, "handbrake": i.handbrake,
        "clutch": i.clutch, "ignition": i.ignition, "starter": i.starter, "horn": i.horn, "fwd": i.fwd,
        "range": i.range.map(|r| r.name()), "lock": i.lock, "kit": i.kit, "shiftUp": i.shift_up, "shiftDown": i.shift_down })
}

/// The craft from a recorded state (wheeledplay.mjs `snap`).
fn load_play(ty: &str, s: &Value, rnd: Rnd) -> WheeledPlay {
    let mut v = WheeledPlay::new(ty, &format!("{ty}-g"), SELF_ID, rnd.clone());
    // the sim (inputs() of _support/wheeled.mjs) and the pose outputs the craft reads
    let ss = &s["sim"];
    let mut sim = load_sim(ty, ss, rnd);
    let x = &ss["x"];
    sim.kmh = f64_of(&x["kmh"]);
    sim.depth = f64_of(&x["depth"]);
    sim.in_water = f64_of(&x["inWater"]);
    sim.on_ground = b(&x["onGround"]);
    sim.heading = f64_of(&x["heading"]);
    sim.pitch = f64_of(&x["pitch"]);
    sim.roll = f64_of(&x["roll"]);
    sim.yaw_rate = f64_of(&x["yawRate"]);
    sim.upside_down = b(&x["upsideDown"]);
    sim.fwd = b(&x["fwd"]);
    sim.lock = b(&x["lock"]);
    sim.kit = b(&x["kit"]);
    sim.eng.oil_p = f64_of(&x["oilP"]);
    for (i, w) in sim.wheels.iter_mut().enumerate() {
        w.surf = x["surf"][i].as_u64().unwrap() as usize;
        w.omega = f64_of(&x["omega"][i]);
    }
    v.sim = sim;
    // the driver
    let d = &s["d"];
    let dr = &mut v.driver;
    dr.mode = mode_of(&d["mode"]);
    dr.ctl = ctl_of(&d["ctl"]);
    dr.steer = f64_of(&d["steer"]);
    dr.shift = f64_of(&d["shift"]);
    dr.shift_to = f64_of(&d["shiftTo"]);
    dr.last_shift = f64_of(&d["lastShift"]);
    dr.reverse = b(&d["reverse"]);
    dr.rev_hold = f64_of(&d["revHold"]);
    dr.t = f64_of(&d["t"]);
    dr.rm = f64_of(&d["rm"]);
    dr.acc = f64_of(&d["acc"]);
    dr.v0 = d["v0"].as_f64();
    dr.le = f64_of(&d["le"]);
    dr.up_t = d["upT"].as_f64().unwrap_or(0.0);
    dr.last_down = d["lastDown"].as_f64();
    // the craft
    v.seat = s["seat"].as_u64().unwrap() as usize;
    v.exists = b(&s["exists"]);
    v.view = if s["view"] == "chase" { "chase" } else { "first" };
    v.head = [f64_of(&s["head"][0]), f64_of(&s["head"][1])];
    v.orbit = [f64_of(&s["orbit"][0]), f64_of(&s["orbit"][1])];
    v.acc = f64_of(&s["acc"]);
    v.asleep = b(&s["asleep"]);
    v.sleep_t = f64_of(&s["sleepT"]);
    v.rest = if s["rest"].is_null() {
        None
    } else {
        let r = f64s(&s["rest"]);
        Some([r[0], r[1], r[2], r[3]])
    };
    v.wrecked = b(&s["wrecked"]);
    v.aim = [f64_of(&s["aim"][0]), f64_of(&s["aim"][1])];
    v.crank = f64_of(&s["crank"]);
    v.deck_v = v3(&s["deckV"]);
    let p = &s["P"];
    v.p.x = f64_of(&p["x"]);
    v.p.y = f64_of(&p["y"]);
    v.p.z = f64_of(&p["z"]);
    v.p.yaw = f64_of(&p["yaw"]);
    v.p.plat = p["plat"].as_u64();
    v.p.loc = if p["loc"].is_null() {
        None
    } else {
        let l = &p["loc"];
        Some(Loc {
            x: f64_of(&l[0]),
            y: f64_of(&l[1]),
            z: f64_of(&l[2]),
            wx: f64_of(&l[3]),
            wy: f64_of(&l[4]),
            wz: f64_of(&l[5]),
            syaw: f64_of(&l[6]),
            ly: l[7].as_f64(),
        })
    };
    v.p.carried = if p["carried"].is_null() {
        None
    } else {
        let c = f64s(&p["carried"]);
        Some(Carried { dx: c[0], dy: c[1], dz: c[2], dyaw: c[3] })
    };
    v.steer = f64_of(&s["steer"]);
    v.thr = f64_of(&s["thr"]);
    v.brk = f64_of(&s["brk"]);
    v.clu = or0(&s["clu"]);
    v.mode = mode_of(&s["mode"]);
    v.trigger = b(&s["trigger"]);
    v.shake = or0(&s["shake"]);
    v.hw_thr = b(&s["hwThr"]);
    v.hotas_fire = b(&s["hotasFire"]);
    v.wheel_clutch = or0(&s["wheelClutch"]);
    v.wheel_dev = s["wheelDev"].as_str().map(String::from);
    v.chase = if s["chase"].is_null() {
        None
    } else {
        let c = f64s(&s["chase"]);
        Some(Vector3::new(c[0], c[1], c[2]))
    };
    v.dt_last = if s["dt"].is_null() { 0.016 } else { f64_of(&s["dt"]) };
    v.burning = b(&s["burning"]);
    v.troops = s["troops"].as_u64().unwrap() as usize;
    v.slung = b(&s["slung"]);
    v.vw.deck_level = s["deckLevel"].as_f64();
    v.vw.on_deck = b(&s["deck"]);
    v.vw.on_bridge = s["onBridge"].as_f64();
    v.inp = input_of(&s["inp"]);
    let c = &s["cab"];
    v.cabin.lights = c["lights"].as_u64().unwrap() as usize;
    v.cabin.panel = b(&c["panel"]);
    v.cabin.wiper = b(&c["wiper"]);
    v.cabin.park = b(&c["park"]);
    v.cabin.ext = f64_of(&c["ext"]);
    v.cabin.spare = f64_of(&c["spare"]);
    v.cabin.horn_t = or0(&c["hornT"]);
    v.cabin.wheel_job = if c["wheelJob"].is_null() {
        None
    } else {
        Some((f64_of(&c["wheelJob"][0]), f64_of(&c["wheelJob"][1]) as usize))
    };
    if let Some(g) = v.gun.as_mut() {
        let a = f64s(&s["gun"]);
        (g.belt, g.boxes, g.cd, g.reload_t, g.fired, g.heat, g.n, g.flash) =
            (a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]);
    }
    v.occ = s["occ"].as_str().map(String::from);
    v.thr_last = s["thrLast"].as_f64();
    for (i, x) in s["padPrev"].as_array().unwrap().iter().enumerate().take(12) {
        v.pad_prev[i] = b(x);
    }
    v
}

/// The craft's state in the exporter's `snap` shape.
fn snap(v: &WheeledPlay) -> Value {
    let s = &v.sim;
    let mut sim = full_json(s);
    sim["wheels"] = Value::Array(
        s.wheels
            .iter()
            .map(|w| {
                json!({ "s": jn(w.s), "sv": jn(w.sv), "penPrev": jn(w.pen_prev), "contact": w.contact, "Fbx": jn(w.fbx), "spin": jn(w.spin),
                    "ux": jn(w.ts.ux), "uy": jn(w.ts.uy), "sink": jn(w.ts.sink), "plow": jn(w.ts.plow), "flat": jn(w.ts.flat),
                    "camber": jn(w.camber), "toe": jn(w.toe), "vx": jn(w.vx), "vy": jn(w.vy), "bull": jn(w.ts.bull), "kappa": jn(w.ts.kappa),
                    "alpha": jn(w.ts.alpha), "mu": jn(w.ts.mu), "crr": jn(w.ts.crr), "tslide": jn(w.ts.slide), "slipV": jn(w.ts.slip_v),
                    "pressure": jn(w.ts.pressure) })
            })
            .collect(),
    );
    sim["x"] = json!({ "kmh": s.kmh, "depth": s.depth, "inWater": s.in_water, "onGround": s.on_ground, "heading": s.heading,
        "pitch": s.pitch, "roll": s.roll, "yawRate": s.yaw_rate, "upsideDown": s.upside_down, "fwd": s.fwd, "lock": s.lock,
        "kit": s.kit, "oilP": s.eng.oil_p, "surf": s.wheels.iter().map(|w| w.surf).collect::<Vec<_>>(),
        "omega": s.wheels.iter().map(|w| jn(w.omega)).collect::<Vec<_>>() });
    let d = &v.driver;
    let c = &d.ctl;
    let p = &v.p;
    json!({
        "sim": sim,
        "d": { "ctl": { "throttle": c.throttle, "brake": c.brake, "clutch": c.clutch, "steer": c.steer, "handbrake": c.handbrake, "gear": c.gear,
                 "range": c.range.map(|r| r.name()), "fwd": c.fwd, "lock": c.lock, "ignition": c.ignition, "starter": c.starter, "horn": c.horn, "kit": c.kit },
               "steer": d.steer, "shift": d.shift, "shiftTo": d.shift_to, "lastShift": d.last_shift, "reverse": d.reverse, "revHold": d.rev_hold,
               "t": d.t, "rm": d.rm, "acc": d.acc, "v0": d.v0, "le": d.le, "upT": d.up_t, "lastDown": d.last_down, "mode": mode_name(d.mode) },
        "seat": v.seat, "exists": v.exists, "view": v.view, "head": v.head, "orbit": v.orbit, "acc": v.acc, "asleep": v.asleep, "sleepT": v.sleep_t,
        "rest": v.rest, "wrecked": v.wrecked, "aim": v.aim, "crank": v.crank, "deckV": v.deck_v,
        "P": { "x": p.x, "y": p.y, "z": p.z, "yaw": jn(p.yaw), "plat": p.plat,
               "loc": p.loc.map(|l| json!([l.x, l.y, l.z, l.wx, l.wy, l.wz, l.syaw, l.ly])),
               "carried": p.carried.map(|k| json!([k.dx, k.dy, k.dz, k.dyaw])) },
        "steer": v.steer, "thr": v.thr, "brk": v.brk, "clu": v.clu, "mode": mode_name(v.mode), "trigger": v.trigger, "shake": v.shake,
        "hwThr": v.hw_thr, "hotasFire": v.hotas_fire, "wheelClutch": v.wheel_clutch, "wheelDev": v.wheel_dev,
        "chase": v.chase.map(|c| json!([c.x, c.y, c.z])), "dt": v.dt_last, "burning": v.burning, "troops": v.troops, "slung": v.slung,
        "deckLevel": v.vw.deck_level, "deck": v.vw.on_deck, "onBridge": v.vw.on_bridge,
        "inp": input_json(&v.inp),
        "cab": { "lights": v.cabin.lights, "panel": v.cabin.panel, "wiper": v.cabin.wiper, "park": v.cabin.park, "ext": v.cabin.ext,
                 "spare": v.cabin.spare, "hornT": v.cabin.horn_t, "wheelJob": v.cabin.wheel_job.map(|(t, i)| json!([t, i])) },
        "gun": v.gun.as_ref().map(|g| json!([g.belt, g.boxes, g.cd, g.reload_t, g.fired, g.heat, g.n, g.flash])),
        "occ": v.occ, "thrLast": v.thr_last, "padPrev": v.pad_prev,
    })
}
/// `null` in the JS snapshot where the port keeps a default: `undefined || 0` reads (shake, clu, wheelClutch,
/// hornT), `V._dt || 0.016`, `D.upT || 0`, `V._deck` before the first height query, the rest of a JS undefined.
fn null_means_default(want: &mut Value, got: &Value) {
    match want {
        Value::Object(m) => {
            for (k, w) in m.iter_mut() {
                if let Some(g) = got.get(k) {
                    null_means_default(w, g);
                }
            }
        }
        Value::Null if !got.is_null() => *want = got.clone(),
        _ => {}
    }
}

// ------------------------------------------------------------------------------------------------ input
fn wheel_of(v: &Value) -> Option<WheelRead> {
    if v.is_null() {
        return None;
    }
    Some(WheelRead {
        id: v["id"].as_str().unwrap().into(),
        steer: f64_of(&v["steer"]),
        gas: f64_of(&v["gas"]),
        brake: f64_of(&v["brake"]),
        clutch: f64_of(&v["clutch"]),
        up: b(&v["up"]),
        down: b(&v["down"]),
        horn: b(&v["horn"]),
        engine: b(&v["engine"]),
        view: b(&v["view"]),
        handbrake: b(&v["handbrake"]),
        seat_next: b(&v["seatNext"]),
        seat_prev: b(&v["seatPrev"]),
    })
}
/// One frame's input as the program fills it: the held keys, the pad (not a racing wheel), the wheel's reading, the
/// HOTAS when its source is not 'NONE'.
fn frame_input(a: &Value, inn: &Value) -> WheeledInput {
    let held: Vec<&str> = inn["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
    let kb_only = b(&a["keyboardOnly"]);
    let pad = if kb_only || a["pad"].is_null() || wheel_id(a["pad"]["id"].as_str().unwrap_or("")) {
        None
    } else {
        let p = &a["pad"];
        Some(PadIn {
            axes: f64s(&p["axes"]),
            buttons: p["buttons"].as_array().unwrap().iter().map(|x| (b(&x[0]), f64_of(&x[1]))).collect(),
            xr: b(&p["xr"]),
        })
    };
    let wheel = if kb_only { None } else { wheel_of(&inn["wheel"]) };
    let st = &inn["ctl"];
    let hotas = if st.is_null() || st["source"].as_str().is_none_or(|s| s.is_empty() || s == "NONE") {
        None
    } else {
        let pr = &st["pressed"];
        Some(HotasIn {
            stick: if st["stick"].is_null() { None } else { Some([f64_of(&st["stick"][0]), f64_of(&st["stick"][1])]) },
            has_pedals: b(&st["hasPedals"]),
            rudder: f64_of(&st["rudder"]),
            throttle: st["throttle"].as_f64(),
            brake_l: f64_of(&st["brakeL"]),
            brake_r: f64_of(&st["brakeR"]),
            pickle: b(&pr["pickle"]),
            view: b(&pr["view"]),
            gear: b(&pr["gear"]),
            eject: b(&pr["eject"]),
            flaps: b(&pr["flaps"]),
            wheelbrake: b(&pr["wheelbrake"]),
            fire: b(&st["fire"]),
        })
    };
    WheeledInput { keys: WheeledKeys::from_codes(&held), pad, wheel, hotas, hw_on: true, fire: b(&a["fire"]) }
}
/// Fold one record's comparison into the totals; every mismatch line is kept (the totals keep only 12), and
/// counted by its path with the record numbers and indices taken out.
fn fold(total: &mut Acc, part: Acc, log: &mut Vec<String>, kinds: &mut std::collections::BTreeMap<String, usize>) {
    total.n += part.n;
    total.exact += part.exact;
    total.bad += part.bad;
    if part.worst > total.worst || part.worst.is_nan() {
        total.worst = part.worst;
        total.worst_at = part.worst_at;
    }
    for m in part.mismatch {
        let path = m.split(':').next().unwrap_or("");
        let key: String = path.split(' ').nth(1).unwrap_or("").split('[').next().unwrap_or("").to_string();
        *kinds.entry(key).or_insert(0) += 1;
        if total.mismatch.len() < 12 {
            total.mismatch.push(m.clone());
        }
        log.push(m);
    }
}
fn hud_json(h: &WheeledHud) -> Value {
    json!({ "line": h.line, "hint": h.hint, "weap": h.weap, "fuel": h.fuel, "fuelLabel": h.fuel_label })
}

#[test]
fn wheeledplay_golden() {
    let world = Golden::load("ground/ground.json");
    let g = Golden::load("ground/wheeledplay.json");
    let mut acc = Acc::new("wheeledcraft.js: the craft's state after one call", Tol::DEFAULT);
    let mut ret = Acc::new("wheeledcraft.js: returns (camera, HUD, keys, exit spots)", Tol::DEFAULT);
    let mut hk = Acc::new("wheeledcraft.js: host calls, rounds fired, dice", Tol::DEFAULT);
    let mut n = 0;
    let mut log = Vec::new();
    let mut kinds = std::collections::BTreeMap::new();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let ty = c["input"]["type"].as_str().unwrap();
        let (mut w, gr, _) = build(&world.case("interior")["input"]);
        let mut we = WorldEnv::new(HOLES.to_vec());
        // the craft's seats
        {
            let v = WheeledPlay::new(ty, "s", SELF_ID, ngc_ground::wheeled::vehiclefm::seeded_rnd(1));
            let got: Vec<Value> = v
                .seats
                .iter()
                .map(|s| json!({ "id": s.id, "label": s.label, "role": s.role, "eye": s.eye, "at": s.at, "face": s.face, "door": s.door, "exit": s.exit, "reach": s.reach }))
                .collect();
            acc.json(&Value::Array(got), &c["input"]["seats"], &format!("{name}.seats"));
        }
        let mut prev: Option<Value> = None;
        for (k, rec) in c["steps"].as_array().unwrap().iter().enumerate() {
            let mut r = rec.clone();
            let at = format!("{name}#{k} {}", r["fn"].as_str().unwrap());
            let before = match (&prev, r.get("before")) {
                (_, Some(bv)) => {
                    let mut bv = bv.clone();
                    apply_negz(&mut bv, &r["negzB"]);
                    bv
                }
                (Some(p), None) => p.clone(),
                (None, None) => panic!("{at}: no state to start from"),
            };
            let nz = r["negz"].clone();
            apply_negz(&mut r["after"], &nz);
            prev = Some(r["after"].clone());
            let inn = &r["in"];
            let a = &r["args"];
            // the world and the host as the call found them
            let sh = f64s(&inn["ship"]);
            w.units[0].frame.p = Vector3::new(sh[0], sh[1], sh[2]);
            w.units[0].frame.yaw = sh[3];
            HOST.with(|h| {
                let mut h = h.borrow_mut();
                h.hooks.clear();
                h.active = b(&inn["active"]);
                h.hover = inn["hover"].as_str().map(String::from);
            });
            let draws = f64s(&r["draws"]);
            let (rnd, rep) = replay(draws);
            let rr = rnd.clone();
            let mut dice = move || (rr.borrow_mut())();
            let mut v = load_play(ty, &before, rnd);
            let mut guns = GunRounds::new();
            let got_ret: Value = {
                let mut cx = PlayCtx { gr: &gr, we: &mut we, guns: &mut guns };
                match r["fn"].as_str().unwrap() {
                    "frame" => {
                        let dt = f64_of(&a["dt"]);
                        let i = frame_input(&a["input"], inn);
                        v.update(&mut cx, &mut w, dt, &i, &mut dice);
                        v.render_tick(&mut w, dt);
                        let cam = v.camera(&gr, &mut w, dt, b(&a["locked"]), &mut dice);
                        let hud = v.hud(&w);
                        json!({ "cam": { "pos": [cam.pos.x, cam.pos.y, cam.pos.z],
                                         "q": cam.quat.map(|q| json!([q.x, q.y, q.z, q.w])),
                                         "look": cam.look_at.map(|l| json!([l.x, l.y, l.z])) },
                                "hud": hud_json(&hud) })
                    }
                    "idle" => {
                        let dt = f64_of(&a["dt"]);
                        v.idle(&mut cx, &mut w, dt);
                        v.render_tick(&mut w, dt);
                        Value::Null
                    }
                    "key" => json!(v.key(&mut w, a["code"].as_str().unwrap())),
                    "click" => {
                        v.click(&mut w, a["id"].as_str().unwrap());
                        Value::Null
                    }
                    "look" => {
                        v.look(f64_of(&a["dx"]), f64_of(&a["dy"]));
                        Value::Null
                    }
                    "enter" => json!(v.enter(&mut w, a["seat"].as_u64().unwrap() as usize)),
                    "exit" => {
                        v.exit(&mut w);
                        Value::Null
                    }
                    "setSeat" => json!(v.set_seat(a["i"].as_u64().unwrap() as usize)),
                    "canExit" => json!(v.can_exit()),
                    "exitSpots" => Value::Array(
                        v.exit_spots()
                            .iter()
                            .map(|s| json!({ "x": s[0], "y": s[1], "z": s[2], "yaw": s[3] }))
                            .collect(),
                    ),
                    "aimAt" => json!(v.aim_at(f64_of(&a["x"]), f64_of(&a["y"]), f64_of(&a["z"]))),
                    "hurt" => {
                        let o3 = |x: &Value| if x.is_null() { None } else { Some(v3(x)) };
                        v.hurt(
                            &mut w,
                            f64_of(&a["amount"]),
                            a["why"].as_str().unwrap(),
                            o3(&a["at"]),
                            o3(&a["dir"]),
                            a["kind"].as_str().unwrap(),
                            &mut dice,
                        );
                        Value::Null
                    }
                    "damage" => {
                        v.damage(f64_of(&a["power"]));
                        Value::Null
                    }
                    "afterWar" => {
                        v.after_war(&mut cx, &mut w);
                        Value::Null
                    }
                    "spawnAt" => {
                        let launch = if a["launch"].is_null() {
                            None
                        } else {
                            Some((f64_of(&a["launch"][0]), f64_of(&a["launch"][1])))
                        };
                        v.spawn_at(
                            &mut cx,
                            &mut w,
                            f64_of(&a["x"]),
                            a["y"].as_f64(),
                            f64_of(&a["z"]),
                            f64_of(&a["yaw"]),
                            a["plat"].as_u64(),
                            b(&a["running"]),
                            a["fuel"].as_f64(),
                            launch,
                        );
                        Value::Null
                    }
                    f => panic!("{at}: {f}"),
                }
            };
            // the state after the call
            let got = snap(&v);
            let mut want = r["after"].clone();
            null_means_default(&mut want, &got);
            if let Some(pp) = want["padPrev"].as_array_mut() {
                pp.resize(12, Value::Bool(false));
            }
            let mut a1 = Acc::new("", Tol::DEFAULT);
            compare_tree(&mut a1, &got, &want, &at, &["pull", "lastBrake"]);
            fold(&mut acc, a1, &mut log, &mut kinds);
            // the return value
            let mut a1 = Acc::new("", Tol::DEFAULT);
            compare_tree(&mut a1, &got_ret, &r["ret"], &format!("{at}.ret"), &[]);
            fold(&mut ret, a1, &mut log, &mut kinds);
            // the host's calls (the rounds fired go to GunRounds), the dice
            let want_h: Vec<Value> = r["hooks"].as_array().unwrap().clone();
            let (want_fire, want_rest): (Vec<Value>, Vec<Value>) =
                want_h.into_iter().partition(|h| h[0] == "fire" || h[0] == "report");
            let mut got_fire: Vec<Value> = guns
                .rounds
                .iter()
                .map(|q| json!(["fire", [q.x, q.y, q.z], q.vx, q.vy, q.vz, q.spec.name, q.tracer]))
                .collect();
            got_fire.extend(guns.shots.iter().map(|s| json!(["report", if *s == "M2" { "M2 .50" } else { *s }])));
            let wf: Vec<Value> = want_fire
                .iter()
                .filter(|h| h[0] == "fire")
                .chain(want_fire.iter().filter(|h| h[0] == "report"))
                .cloned()
                .collect();
            compare_tree(&mut hk, &Value::Array(got_fire), &Value::Array(wf), &format!("{at}.rounds"), &[]);
            let got_h = HOST.with(|h| h.borrow().hooks.clone());
            compare_tree(&mut hk, &Value::Array(got_h), &Value::Array(want_rest), &format!("{at}.hooks"), &[]);
            let rp = rep.borrow();
            hk.eq((rp.i, rp.over), (rp.draws.len(), 0), || format!("{at} dice drawn"));
            n += 1;
        }
    }
    println!("{n} calls");
    if std::env::var("WP_LOG").is_ok() {
        for (k, c) in &kinds {
            println!("  {c:6} {k}");
        }
        for m in log.iter().take(std::env::var("WP_LOG").unwrap().parse().unwrap_or(60)) {
            println!("  | {m}");
        }
    }
    let ok = [acc.report(), ret.report(), hk.report()];
    assert!(ok.iter().all(|&x| x));
}
