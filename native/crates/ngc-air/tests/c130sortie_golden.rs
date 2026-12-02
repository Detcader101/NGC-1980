//! ngc-air's C-130H base craft against the JS: native/golden/air/c130sortie.json (exporter
//! tools/golden/air/c130sortie.mjs). Every recorded call of the craft's API from its recorded state: the craft's whole
//! state after it, the host calls it made in order (answered from the record), the dice it drew, what it returned.
//! `cargo test -p ngc-air --test c130sortie_golden -- --nocapture`

use ngc_air::base::c130sortie::*;
use ngc_air::base::home::HomeState;
use ngc_air::base::ops::{Mode, Sortie};
use ngc_air::base::{BaseLayout, Spot};
use ngc_air::c130::{C130, Cond, Ctl, Dm, Fire};
use ngc_air::c130damage::{C130Damage, C130DmgEvent, HydGauge, OilGauge};
use ngc_air::craft::From;
use ngc_air::heli::{Actions, HotasState};
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_world::airbase::{airbase, raw_h};
use serde_json::json;

mod c130state;

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn f4(v: &Value) -> [f64; 4] {
    let a = f64s(v);
    [a[0], a[1], a[2], a[3]]
}
fn b4(v: &Value) -> [bool; 4] {
    let a = v.as_array().unwrap();
    let t = |x: &Value| x.as_bool().unwrap_or_else(|| f64_of(x) != 0.0);
    [t(&a[0]), t(&a[1]), t(&a[2]), t(&a[3])]
}

// ------------------------------------------------------------------------------------------------ the damage model
fn ev_json(e: &C130DmgEvent) -> Value {
    match e {
        C130DmgEvent::Hit(p) => json!({ "e": "hit", "part": p }),
        C130DmgEvent::Fire(k) => json!({ "e": "fire", "k": k }),
        C130DmgEvent::FireOut(k) => json!({ "e": "fireOut", "k": k }),
        C130DmgEvent::Seized(k) => json!({ "e": "seized", "k": k }),
    }
}
fn ev_of(v: &Value) -> C130DmgEvent {
    let k = || v["k"].as_u64().unwrap() as usize;
    match v["e"].as_str().unwrap() {
        "hit" => C130DmgEvent::Hit(v["part"].as_str().unwrap().into()),
        "fire" => C130DmgEvent::Fire(k()),
        "fireOut" => C130DmgEvent::FireOut(k()),
        "seized" => C130DmgEvent::Seized(k()),
        e => panic!("event {e}"),
    }
}
fn dm_json(d: &Option<Dm>) -> Value {
    match d {
        None => Value::Null,
        Some(d) => {
            json!({ "prop": d.prop, "rate": d.rate, "auth": d.auth, "flapRate": d.flap_rate, "gearRate": d.gear_rate,
            "rampRate": d.ramp_rate, "brakes": d.brakes, "steer": d.steer, "drag": d.drag })
        }
    }
}
fn dm_of(v: &Value) -> Option<Dm> {
    if v.is_null() {
        return None;
    }
    Some(Dm {
        prop: f4(&v["prop"]),
        rate: f64_of(&v["rate"]),
        auth: f64_of(&v["auth"]),
        flap_rate: f64_of(&v["flapRate"]),
        gear_rate: f64_of(&v["gearRate"]),
        ramp_rate: f64_of(&v["rampRate"]),
        brakes: f64_of(&v["brakes"]),
        steer: v["steer"].as_bool().unwrap(),
        drag: f64_of(&v["drag"]),
    })
}
fn d_json(d: &C130Damage) -> Value {
    json!({
        "hp": d.c.hp, "fire": d.fire.map(|f| if f { 1 } else { 0 }), "fireT": d.fire_t, "bottles": d.bottles, "oilQ": d.oil_q, "oilLeak": d.oil_leak,
        "hydP": d.hyd_p, "hydQ": d.hyd_q, "gen": d.gens, "leak": d.leak, "leakL": d.leak_l, "leakR": d.leak_r, "crew": d.crew,
        "events": d.events.iter().map(ev_json).collect::<Vec<_>>(), "lit": d.lit, "mods": dm_json(&d.mods), "apOk": d.ap_ok,
        "last": d.c.last.map(|i| d.c.table[i].id.clone()),
    })
}
fn d_load(dv: &Value, d: &mut C130Damage) {
    d.c.hp = f64s(&dv["hp"]);
    d.fire = b4(&dv["fire"]);
    d.fire_t = f4(&dv["fireT"]);
    d.bottles = f64_of(&dv["bottles"]);
    d.oil_q = f4(&dv["oilQ"]);
    d.oil_leak = f4(&dv["oilLeak"]);
    let a = f64s(&dv["hydP"]);
    d.hyd_p = [a[0], a[1], a[2]];
    let a = f64s(&dv["hydQ"]);
    d.hyd_q = [a[0], a[1], a[2]];
    d.gens = b4(&dv["gen"]);
    d.leak = f64_of(&dv["leak"]);
    d.leak_l = opt(&dv["leakL"]);
    d.leak_r = opt(&dv["leakR"]);
    d.crew = f4(&dv["crew"]);
    d.events = dv["events"].as_array().unwrap().iter().map(ev_of).collect();
    d.lit = dv["lit"].as_array().unwrap().iter().map(|l| l.as_str().unwrap().to_string()).collect();
    d.mods = dm_of(&dv["mods"]);
    d.ap_ok = dv["apOk"].as_bool().unwrap();
    d.c.last = dv["last"].as_str().map(|id| d.c.index(id).unwrap());
}
fn gauges_json(d: &C130Damage) -> Value {
    Value::Array(
        (0..4)
            .map(|k| {
                let g = d.gauges[k];
                json!({ "firePulled": d.fire_pulled[k], "oilK": g.map(|g| g.oil_k), "oilHot": g.map(|g| g.oil_hot), "oilQf": g.map(|g| g.oil_qf) })
            })
            .collect(),
    )
}
fn hyd_json(d: &C130Damage) -> Value {
    d.hyd_gauge
        .map(|h| json!({ "UTILITY": h.utility, "BOOSTER": h.booster, "AUX": h.aux, "BRAKES": h.brakes, "EMER BRK": h.emer_brk, "RUDDER": h.rudder }))
        .unwrap_or(Value::Null)
}

// ------------------------------------------------------------------------------------------------ the craft
fn ctl_json(c: &Ctl) -> Value {
    json!({ "pitch": c.pitch, "roll": c.roll, "yaw": c.yaw, "lever": c.lever, "throttle": c.throttle, "brakeL": c.brake_l,
        "brakeR": c.brake_r, "tiller": c.tiller, "trimRate": c.trim_rate })
}
fn ctl_of(v: &Value) -> Ctl {
    let a4 = |x: &Value| if x.is_array() { Some(f4(x)) } else { None };
    Ctl {
        pitch: f64_of(&v["pitch"]),
        roll: f64_of(&v["roll"]),
        yaw: f64_of(&v["yaw"]),
        lever: a4(&v["lever"]),
        throttle: a4(&v["throttle"]),
        brake_l: opt(&v["brakeL"]).unwrap_or(0.0),
        brake_r: opt(&v["brakeR"]).unwrap_or(0.0),
        tiller: opt(&v["tiller"]),
        trim_rate: opt(&v["trimRate"]).unwrap_or(0.0),
    }
}
fn craft_json(c: &C130Sortie) -> Value {
    let so = c.sortie;
    json!({
        "out": c.out, "parked": c.parked, "crew": c.crew, "hp": c.hp, "lastHw": c.last_hw, "view": if c.cockpit { "cockpit" } else { "chase" },
        "sortie": { "airborne": so.airborne, "onBase": so.on_base, "stopped": so.stopped, "done": so.done, "t": so.t, "stopT": so.stop_t },
        "ap": match c.ap {
            None => Value::Null,
            Some(C130Ap::Home(h)) => json!({ "mode": "home", "end": h.end.map(|e| e as i64).unwrap_or(-1), "final": h.final_, "flare": h.flare, "rollout": h.rollout }),
            Some(C130Ap::Hold { track, alt, kias }) => json!({ "mode": "hold", "track": track, "alt": alt, "kias": kias }),
        },
        "ctl": ctl_json(&c.ctl),
        "kb": { "roll": c.kb.roll, "pitch": c.kb.pitch, "yaw": c.kb.yaw, "noInput": c.kb.no_input,
            "hold": c.kb.hold.map(|(t, a)| json!({ "track": t, "alt": a })).unwrap_or(Value::Null) },
        "parkBrake": c.park_brake,
        "crewStart": match c.crew_start { CrewStart::None => "", CrewStart::Start => "start", CrewStart::Stop => "stop" },
        "crewT": c.crew_t, "mcReset": c.mc_reset, "t": c.t, "lastC": ctl_json(&c.last_c), "deadT": c.dead_t,
    })
}
/// The JS's control objects lack fields the Rust `Ctl` always has (`trimRate` on the idle and rollout controls): the
/// golden's null there is the JS's undefined.
fn align_ctl(got: &mut Value, want: &Value) {
    for k in ["ctl", "lastC"] {
        if want[k]["trimRate"].is_null() {
            got[k]["trimRate"] = Value::Null;
        }
    }
}
fn restore_negz(s: &mut C130, negz: &Value) {
    for p in negz.as_array().unwrap() {
        let p = p.as_str().unwrap();
        match p {
            "pos.x" => s.pos.x = -0.0,
            "pos.y" => s.pos.y = -0.0,
            "pos.z" => s.pos.z = -0.0,
            "vel.x" => s.vel.x = -0.0,
            "vel.y" => s.vel.y = -0.0,
            "vel.z" => s.vel.z = -0.0,
            "w.x" => s.w.x = -0.0,
            "w.y" => s.w.y = -0.0,
            "w.z" => s.w.z = -0.0,
            "q.x" => s.q.x = -0.0,
            "q.y" => s.q.y = -0.0,
            "q.z" => s.q.z = -0.0,
            "q.w" => s.q.w = -0.0,
            o => panic!("negz {o}"),
        }
    }
}
fn load(st: &Value) -> C130Sortie {
    let mut c = C130Sortie::new(airbase());
    c.s = c130state::load(&st["S"]);
    restore_negz(&mut c.s, &st["S"]["negz"]);
    d_load(&st["dmg"], &mut c.dmg);
    for (k, g) in st["gauges"].as_array().unwrap().iter().enumerate() {
        c.dmg.fire_pulled[k] = g["firePulled"].as_bool();
        c.dmg.gauges[k] = opt(&g["oilK"]).map(|ok| OilGauge {
            oil_k: ok,
            oil_hot: f64_of(&g["oilHot"]),
            oil_qf: f64_of(&g["oilQf"]),
        });
    }
    let h = &st["hydGauge"];
    c.dmg.hyd_gauge = if h.is_object() {
        Some(HydGauge {
            utility: f64_of(&h["UTILITY"]),
            booster: f64_of(&h["BOOSTER"]),
            aux: f64_of(&h["AUX"]),
            brakes: f64_of(&h["BRAKES"]),
            emer_brk: f64_of(&h["EMER BRK"]),
            rudder: f64_of(&h["RUDDER"]),
        })
    } else {
        None
    };
    c.out = st["out"].as_bool().unwrap();
    c.parked = st["parked"].as_bool().unwrap();
    c.crew = st["crew"].as_bool().unwrap();
    c.hp = f64_of(&st["hp"]);
    c.last_hw = opt(&st["lastHw"]);
    c.cockpit = st["view"] == "cockpit";
    let so = &st["sortie"];
    c.sortie = Sortie {
        airborne: so["airborne"].as_bool().unwrap(),
        on_base: so["onBase"].as_bool().unwrap(),
        stopped: so["stopped"].as_bool().unwrap(),
        done: so["done"].as_bool().unwrap(),
        t: f64_of(&so["t"]),
        stop_t: f64_of(&so["stopT"]),
    };
    let ap = &st["ap"];
    c.ap = if ap.is_null() {
        None
    } else if ap["mode"] == "home" {
        let e = ap["end"].as_i64().unwrap();
        Some(C130Ap::Home(HomeState {
            end: if e < 0 { None } else { Some(e as usize) },
            final_: ap["final"].as_bool().unwrap(),
            flare: ap["flare"].as_bool().unwrap(),
            rollout: ap["rollout"].as_bool().unwrap(),
        }))
    } else {
        Some(C130Ap::Hold { track: f64_of(&ap["track"]), alt: f64_of(&ap["alt"]), kias: f64_of(&ap["kias"]) })
    };
    c.ctl = ctl_of(&st["ctl"]);
    let kb = &st["kb"];
    c.kb = Kb {
        roll: f64_of(&kb["roll"]),
        pitch: f64_of(&kb["pitch"]),
        yaw: f64_of(&kb["yaw"]),
        no_input: f64_of(&kb["noInput"]),
        hold: if kb["hold"].is_object() {
            Some((f64_of(&kb["hold"]["track"]), f64_of(&kb["hold"]["alt"])))
        } else {
            None
        },
    };
    c.park_brake = st["parkBrake"].as_bool().unwrap();
    c.crew_start = match st["crewStart"].as_str().unwrap() {
        "start" => CrewStart::Start,
        "stop" => CrewStart::Stop,
        _ => CrewStart::None,
    };
    c.crew_t = f64_of(&st["crewT"]);
    c.mc_reset = st["mcReset"].as_bool().unwrap();
    c.t = f64_of(&st["t"]);
    c.last_c = ctl_of(&st["lastC"]);
    c.dead_t = f64_of(&st["deadT"]);
    c
}

// ------------------------------------------------------------------------------------------------ the host
struct Rec {
    keys: C130Keys,
    hotas: Option<HotasState>,
    bench: bool,
    draws: Vec<f64>,
    di: usize,
    hooks: Vec<Value>,
}
impl C130World for Rec {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        raw_h(x, z)
    }
    fn keys(&self) -> C130Keys {
        self.keys
    }
    fn hotas(&self) -> Option<HotasState> {
        self.hotas.clone()
    }
    fn rnd(&mut self) -> f64 {
        let r = self.draws.get(self.di).copied().unwrap_or(0.5);
        self.di += 1;
        r
    }
    fn say(&mut self, text: &str, secs: f64) {
        self.hooks.push(json!(["say", text, secs]));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.hooks.push(json!(["feed", text, kind]));
    }
    fn bench(&self) -> bool {
        self.bench
    }
    fn fx(&mut self, kind: &str, args: &[f64]) {
        self.hooks.push(json!(["fx", kind, args]));
    }
    fn sfx(&mut self, kind: &str, args: &[f64]) {
        self.hooks.push(json!(["sfx", kind, args]));
    }
    fn on_unit_lost(&mut self, id: &str, why: &str, mine: bool) {
        self.hooks.push(json!(["onUnitLost", id, why, mine]));
    }
    fn on_sortie_end(&mut self, id: &str, mine: bool) {
        self.hooks.push(json!(["onSortieEnd", id, mine]));
    }
    fn auto_next(&mut self) {
        self.hooks.push(json!(["autoNext"]));
    }
}
fn hotas_of(v: &Value) -> Option<HotasState> {
    if v.is_null() {
        return None;
    }
    Some(HotasState {
        throttle: opt(&v["throttle"]),
        stick: match &v["stick"] {
            Value::Object(s) => Some((s.get("x").and_then(opt_v), s.get("y").and_then(opt_v))),
            _ => None,
        },
        rudder: opt(&v["rudder"]),
        brake_l: opt(&v["brakeL"]),
        brake_r: opt(&v["brakeR"]),
        actions: Some(Actions { wheelbrake: v["wheelbrake"].as_bool().unwrap(), ..Actions::default() }),
        ..HotasState::default()
    })
}
fn opt_v(v: &Value) -> Option<f64> {
    opt(v)
}
fn spot_of(v: &Value) -> Spot {
    Spot { x: f64_of(&v["x"]), y: f64_of(&v["y"]), z: f64_of(&v["z"]), yaw: f64_of(&v["yaw"]) }
}

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/c130sortie.json");
    let mut acc = Acc::new("C-130 base craft", Tol::DEFAULT);
    let mut n = 0;
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        for (k, call) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = call["fn"].as_str().unwrap();
            let at = |x: &str| format!("{name}#{k} {f} {x}");
            let a = call["args"].as_array().unwrap();
            let inp = &call["in"];
            let keys: Vec<&str> = inp["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
            let mut w = Rec {
                keys: C130Keys::from_codes(&keys),
                hotas: hotas_of(&inp["hotas"]),
                bench: inp["bench"].as_bool().unwrap(),
                draws: f64s(&call["draws"]),
                di: 0,
                hooks: vec![],
            };
            let mine = call["mine"].as_bool().unwrap();
            let mut c = load(&call["before"]);
            let num = |i: usize| f64_of(&a[i]);
            let ret: Value = match f {
                "update" => {
                    c.update(&mut w, mine, num(0));
                    Value::Null
                }
                "idle" => {
                    c.idle(&mut w, mine, num(0));
                    Value::Null
                }
                "key" => json!(c.key(&mut w, mine, a[0].as_str().unwrap(), a[1]["shiftKey"].as_bool().unwrap_or(false))),
                "click" => {
                    c.click(&mut w, mine, a[0].as_str().unwrap(), a.get(1).and_then(Value::as_bool).unwrap_or(false));
                    Value::Null
                }
                "hurt" => {
                    let pt = match a.get(2) {
                        Some(Value::Array(p)) => Some(Vector3::new(f64_of(&p[0]), f64_of(&p[1]), f64_of(&p[2]))),
                        Some(Value::Object(o)) => Some(Vector3::new(opt(&o["x"]).unwrap_or(f64::NAN), f64_of(&o["y"]), f64_of(&o["z"]))),
                        _ => None,
                    };
                    c.hurt(&mut w, mine, num(0), a.get(1).and_then(Value::as_str).unwrap_or(""), pt);
                    Value::Null
                }
                "spawnAt" => json!(c.spawn_at(&mut w, spot_of(&a[0]), Mode::parse(a[1].as_str().unwrap_or("hot")))),
                "parkAt" => {
                    c.park_at(spot_of(&a[0]));
                    Value::Null
                }
                "lineUp" => {
                    c.line_up(&mut w);
                    Value::Null
                }
                "enter" => json!(c.enter(&mut w, From::parse(a[1].as_str().unwrap()))),
                "exit" => {
                    c.exit(&mut w, a[0] == "self");
                    Value::Null
                }
                "handIn" => json!(c.hand_in(&mut w, mine)),
                "canExit" => json!(c.can_exit()),
                "exitSpots" => Value::Array(
                    c.exit_spots(&w).iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z, "yaw": p.yaw })).collect(),
                ),
                "bounds" => c
                    .bounds()
                    .map(|b| json!({ "x": b.x, "z": b.z, "yaw": b.yaw, "hl": b.hl, "hw": b.hw, "y0": b.y0, "y1": b.y1, "def": null }))
                    .unwrap_or(Value::Null),
                _ => panic!("{f}"),
            };
            acc.json(&ret, &call["ret"], &at("ret"));
            acc.json(&Value::Array(w.hooks.clone()), &call["hooks"], &at("hooks"));
            acc.eq(w.di, w.draws.len(), || at("draws"));
            let after = &call["after"];
            let want = c130state::load(&after["S"]);
            let (gn, wn) = (c130state::nums(&c.s), c130state::nums(&want));
            acc.eq(gn.iter().map(|x| &x.0).collect::<Vec<_>>(), wn.iter().map(|x| &x.0).collect(), || at("S fields"));
            for (x, y) in gn.iter().zip(&wn) {
                acc.num(x.1, y.1, || at(&format!("S.{}", x.0)));
            }
            acc.eq(c130state::flags(&c.s), c130state::flags(&want), || at("S flags"));
            for (x, y, f) in [
                (c.s.flap_sel, want.flap_sel, "flapSel"),
                (c.s.gear_cmd, want.gear_cmd, "gearCmd"),
                (c.s.ramp_cmd, want.ramp_cmd, "rampCmd"),
                (c.s.door_cmd[0], want.door_cmd[0], "doorCmd0"),
                (c.s.door_cmd[1], want.door_cmd[1], "doorCmd1"),
            ] {
                acc.num(x, y, || at(f));
            }
            acc.eq(
                (c.s.battery, c.s.gtc.cmd, c.s.bleed_valve, c.s.auto_feather_arm),
                (want.battery, want.gtc.cmd, want.bleed_valve, want.auto_feather_arm),
                || at("switches"),
            );
            acc.json(&d_json(&c.dmg), &after["dmg"], &at("dmg"));
            acc.json(&gauges_json(&c.dmg), &after["gauges"], &at("gauges"));
            acc.json(&hyd_json(&c.dmg), &after["hydGauge"], &at("hydGauge"));
            let mut got = craft_json(&c);
            align_ctl(&mut got, after);
            let mut want_c = after.clone();
            for k in ["S", "dmg", "gauges", "hydGauge"] {
                want_c.as_object_mut().unwrap().remove(k);
            }
            acc.json(&got, &want_c, &at("craft"));
            let _ = (Cond::Run, Fire::No, airbase().name());
        }
    }
    println!("{n} recorded calls");
    assert!(acc.report() && acc.bad == 0);
}
