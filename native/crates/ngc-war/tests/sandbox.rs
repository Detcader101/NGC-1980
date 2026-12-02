//! The RUNAWAY sandbox fights against the JS: native/golden/war/sandbox.json (tools/golden/war/sandbox.mjs). The whole
//! sandbox (units and their sims, dummies, rounds, the squad AI with its shared contacts, the claimed cover spots, both
//! generators) is loaded from each recorded state, stepped ONCE on the step's dice, and compared with the state after,
//! the events and the AI's new log lines.
#![recursion_limit = "512"]
mod common;

use common::Acc;
use common::jsoncmp::cmp;
use common::runaway::{f, ht_json, ht_of, mbt_json, mbt_of, on, strider_json, strider_of};
use common::squad::{ai_json, ai_load, inf, j2, jinf, jo, log_json, o2, st_str, taken_json, taken_load};
use ngc_core::rng::Mulberry32;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::dice::Dice;
use ngc_war::runaway::sandbox::{Cadence, Dummy, Ev, Ground_, Isl, Proj, Sandbox, SbEvent, SbUnit, Sim, wpn};
use ngc_war::runaway::squadai::{OrdMap, TKind, UnitKind, Weapon};
use serde_json::json;

struct Draws(Vec<f64>, usize);
impl Dice for Draws {
    fn random(&mut self) -> f64 {
        let v = *self.0.get(self.1).expect("a die the JS did not draw");
        self.1 += 1;
        v
    }
}

fn unit_of(u: &Value) -> SbUnit {
    let kind = UnitKind::parse(u["kind"].as_str().unwrap());
    let mbt_type = u["mbtType"].as_str().map(st_str);
    let sim = match kind {
        UnitKind::Strider => Sim::Strider(Box::new(strider_of(&u["sim"]))),
        UnitKind::Hovertank => {
            let mut t = ht_of(&u["sim"]);
            t.id = u["id"].as_u64().unwrap();
            Sim::Hover(Box::new(t))
        }
        UnitKind::Mbt => {
            let mut t = mbt_of(&u["sim"], mbt_type.unwrap());
            t.id = u["id"].as_u64().unwrap();
            Sim::Mbt(Box::new(t))
        }
    };
    let w = &u["weapon"];
    SbUnit {
        id: u["id"].as_u64().unwrap(),
        kind,
        mbt_type,
        sim,
        eye: f(&u["eye"]),
        gun: on(&u["gun"]),
        vehicle: u["vehicle"].as_bool().unwrap(),
        weapon_name: u["weaponName"].as_str().map_or("", st_str),
        weapon: Weapon { range: f(&w["range"]), anti_armor: w["antiArmor"].as_bool().unwrap(), rpm: f(&w["rpm"]) },
        cad: Cadence { cd: f(&u["cd"]), rl: f(&u["rl"]), mag: f(&u["mag"]) },
        coax: if u["coax"].is_null() {
            None
        } else {
            Some(Cadence { cd: f(&u["coax"]["cd"]), rl: f(&u["coax"]["rl"]), mag: f(&u["coax"]["mag"]) })
        },
        h: f(&u["h"]),
        tag: u["tag"].as_str().map(String::from),
        x: f(&u["x"]),
        y: f(&u["y"]),
        z: f(&u["z"]),
        yaw: f(&u["yaw"]),
        head_yaw: on(&u["headYaw"]),
        alive: u["alive"].as_bool().unwrap(),
        up: u["up"].as_bool().unwrap(),
        blind: u["blind"].as_bool().unwrap(),
        prone: u["prone"].as_bool().unwrap(),
        hp: f(&u["hp"]),
        vx: f(&u["vx"]),
        vz: f(&u["vz"]),
        stum: u["stum"].as_bool().unwrap(),
    }
}
fn unit_json(u: &SbUnit) -> Value {
    let sim = match &u.sim {
        Sim::Strider(s) => strider_json(s),
        Sim::Hover(s) => ht_json(s),
        Sim::Mbt(s) => mbt_json(s),
    };
    json!({ "id": u.id, "kind": u.kind.name(), "mbtType": u.mbt_type, "eye": u.eye, "gun": jo(u.gun), "vehicle": u.vehicle,
        "weaponName": if u.weapon_name.is_empty() { Value::Null } else { json!(u.weapon_name) },
        "weapon": { "range": u.weapon.range, "antiArmor": u.weapon.anti_armor, "rpm": u.weapon.rpm },
        "mag": u.cad.mag, "cd": u.cad.cd, "rl": u.cad.rl,
        "coax": u.coax.map_or(Value::Null, |c| json!({ "mag": c.mag, "cd": c.cd, "rl": c.rl })), "h": u.h, "tag": u.tag,
        "x": u.x, "y": u.y, "z": u.z, "yaw": u.yaw, "headYaw": jo(u.head_yaw), "alive": u.alive, "up": u.up, "blind": u.blind,
        "prone": u.prone, "hp": u.hp, "vx": u.vx, "vz": u.vz, "stum": u.stum, "sim": sim, "pending": pending_json(u) })
}

fn dummy_of(d: &Value) -> Dummy {
    let w = &d["wpn"];
    let name = st_str(d["wpnName"].as_str().unwrap());
    let mut wp = wpn(name);
    wp.range = f(&w["range"]);
    Dummy {
        id: d["id"].as_u64().unwrap(),
        kind: TKind::parse(d["kind"].as_str().unwrap()),
        x: f(&d["x"]),
        z: f(&d["z"]),
        y: f(&d["y"]),
        h: f(&d["h"]),
        hp: f(&d["hp"]),
        alive: d["alive"].as_bool().unwrap(),
        wpn: wp,
        wpn_name: name,
        cad: Cadence { cd: f(&d["cd"]), rl: f(&d["rl"]), mag: f(&d["mag"]) },
        firing: inf(&d["firing"]),
        crouch: d["crouch"].as_bool().unwrap(),
        supp: f(&d["supp"]),
        spot: OrdMap(d["spot"].as_array().unwrap().iter().map(|e| (e[0].as_u64().unwrap(), f(&e[1]))).collect()),
        target: d["target"].as_u64(),
        yaw: f(&d["yaw"]),
        vx: f(&d["vx"]),
        vz: f(&d["vz"]),
        advance: o2(&d["advance"]),
        cover: f(&d["cover"]),
        laws: inf(&d["laws"]),
    }
}
fn dummy_json(d: &Dummy) -> Value {
    let w = &d.wpn;
    json!({ "id": d.id, "kind": d.kind.name(), "x": d.x, "z": d.z, "y": d.y, "h": d.h, "hp": d.hp, "alive": d.alive,
        "wpn": { "rpm": w.rpm, "mag": w.mag, "reload": w.reload, "spread": w.spread, "range": w.range, "ammo": w.ammo,
            "loud": w.loud, "antiArmor": if w.anti_armor { json!(true) } else { Value::Null } },
        "wpnName": d.wpn_name, "mag": d.cad.mag, "cd": d.cad.cd, "rl": d.cad.rl, "firing": jinf(d.firing), "crouch": d.crouch,
        "supp": d.supp, "spot": d.spot.0.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(), "target": d.target,
        "yaw": d.yaw, "vx": d.vx, "vz": d.vz, "advance": j2(d.advance), "cover": d.cover, "laws": jinf(d.laws) })
}

fn proj_of(p: &Value) -> Proj {
    Proj {
        side: p["side"].as_u64().unwrap() as u8,
        src: p["src"].as_u64().unwrap(),
        ammo: st_str(p["ammo"].as_str().unwrap()),
        x: f(&p["x"]),
        y: f(&p["y"]),
        z: f(&p["z"]),
        vx: f(&p["vx"]),
        vy: f(&p["vy"]),
        vz: f(&p["vz"]),
        life: f(&p["life"]),
        heat: p["heat"].as_bool().unwrap(),
        id: p["id"].as_u64().unwrap(),
        meta: p["meta"].as_str().map(st_str),
        err: on(&p["err"]),
        near: p["near"].as_array().map(|a| a.iter().map(|x| x.as_u64().unwrap()).collect()),
        dead: p["dead"].as_bool().unwrap(),
    }
}
fn proj_json(p: &Proj) -> Value {
    json!({ "side": p.side, "src": p.src, "ammo": p.ammo, "x": p.x, "y": p.y, "z": p.z, "vx": p.vx, "vy": p.vy, "vz": p.vz,
        "life": p.life, "heat": p.heat, "id": p.id, "meta": p.meta, "err": jo(p.err), "near": p.near, "dead": p.dead })
}

/// Loads the recorded state into the sandbox (the island is the case's, made once).
fn load(b: &mut Sandbox, s: &Value) {
    let st = &mut b.st;
    st.time = f(&s["time"]);
    st.next_id = s["nextId"].as_u64().unwrap();
    st.r = Mulberry32::new(s["r"].as_u64().unwrap() as u32);
    st.units = s["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let mut u = unit_of(v);
            pending_of(&mut u, &v["pending"]);
            u
        })
        .collect();
    st.dummies = s["dummies"].as_array().unwrap().iter().map(dummy_of).collect();
    st.proj = s["proj"].as_array().unwrap().iter().map(proj_of).collect();
    let sv = &s["stats"];
    st.stats.shots = [f(&sv["shots"][0]), f(&sv["shots"][1])];
    st.stats.hits = [f(&sv["hits"][0]), f(&sv["hits"][1])];
    st.stats.kills = [f(&sv["kills"][0]), f(&sv["kills"][1])];
    st.stats.falls = f(&sv["falls"]);
    st.stats.stumbles = f(&sv["stumbles"]);
    st.stats.pd = f(&sv["pd"]);
    for k in 0..2 {
        st.stats.end[k] = OrdMap(
            sv["end"][k].as_array().unwrap().iter().map(|e| (e[0].as_str().unwrap().into(), f(&e[1]))).collect(),
        );
    }
    // the claimed cover spots
    taken_load(&b.isl.prep, &s["taken"]);
    // the squad AI
    ai_load(&mut b.st.ai, &s["ai"]);
}

fn state_json(b: &Sandbox) -> Value {
    let st = &b.st;
    let sv = &st.stats;
    let end = |k: usize| sv.end[k].0.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>();
    json!({ "time": st.time, "nextId": st.next_id, "r": st.r.state(), "units": st.units.iter().map(unit_json).collect::<Vec<_>>(),
        "dummies": st.dummies.iter().map(dummy_json).collect::<Vec<_>>(), "proj": st.proj.iter().map(proj_json).collect::<Vec<_>>(),
        "ai": ai_json(&st.ai), "taken": taken_json(&b.isl.prep),
        "stats": { "shots": sv.shots, "hits": sv.hits, "kills": sv.kills, "falls": sv.falls, "stumbles": sv.stumbles, "pd": sv.pd,
            "end": [end(0), end(1)] } })
}

fn event_json(e: &SbEvent) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("e".into(), json!(e.e));
    m.insert("t".into(), json!(e.t));
    for (k, v) in &e.f {
        m.insert(
            (*k).into(),
            match v {
                Ev::N(x) => json!(x),
                Ev::B(x) => json!(x),
                Ev::S(x) => json!(x),
                Ev::A(x) => json!(x),
                Ev::Null => Value::Null,
            },
        );
    }
    Value::Object(m)
}

#[test]
fn sandbox_steps_match() {
    let g = Golden::load("war/sandbox.json");
    let mut acc = Acc::new("sandbox + squad AI (one step from each recorded state)", Tol::DEFAULT);
    let mut frames = 0;
    let mut walk_boundary: Vec<String> = Vec::new();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let seed = f(&c["input"]["seed"]);
        let mut b = if c["input"]["flat"].as_bool().unwrap() {
            Sandbox::on(
                Isl::new(Ground_::Flat(2.0), Vec::new(), Vec::new(), vec![[0.0, 0.0]], vec![[0.0, -80.0]], [0.0, 0.0]),
                seed,
                seed,
            )
        } else {
            Sandbox::new(seed)
        };
        for fr in c["output"]["frames"].as_array().unwrap() {
            frames += 1;
            let at = format!("{name} step {}", fr["i"]);
            load(&mut b, &fr["pre"]);
            let mut pre = fr["pre"].clone();
            pre["ai"].as_object_mut().unwrap().remove("logN");
            cmp(&mut acc, &state_json(&b), &pre, &format!("{at} pre (load)"));
            for op in fr["ops"].as_array().unwrap() {
                match op[0].as_str().unwrap() {
                    "nearMiss" => b.st.ai.near_miss(op[1].as_u64().unwrap(), f(&op[2])),
                    _ => {
                        let id = op[1].as_u64().unwrap();
                        let u = b.st.units.iter_mut().find(|u| u.id == id).unwrap();
                        if let Sim::Strider(s) = &mut u.sim {
                            s.kill();
                        }
                    }
                }
            }
            let mut d = Draws(f64s(&fr["draws"]), 0);
            let ev: Vec<Value> = b.step(1.0 / 30.0, &mut d).iter().map(event_json).collect();
            acc.eq(d.1, d.0.len(), || format!("{at} dice drawn"));
            let mut post = fr["post"].clone();
            post["ai"].as_object_mut().unwrap().remove("logN");
            // (per step: a value outside the tolerance is accepted only with the WALK-boundary signature, see below)
            let got = state_json(&b);
            let mut fa = Acc::new("step", Tol::DEFAULT);
            cmp(&mut fa, &got, &post, &format!("{at} post"));
            acc.n += fa.n;
            acc.exact += fa.exact;
            if fa.worst > acc.worst {
                acc.worst = fa.worst;
                acc.worst_at = fa.worst_at.clone();
            }
            if fa.bad > 0 {
                assert!(fa.mismatch.len() < 12, "{at}: too many values outside the tolerance to trace");
                for mm in &fa.mismatch {
                    // TRACED (findings/native-war.md, "Third pass notes": the STRIDER's step period at the walking
                    // speed): a walker whose reference speed sits exactly at WALK has run = 0 in one build and
                    // ~7e-17 in the other (one ulp of sin / cos: V8 uses glibc's, ngc_core::jsmath the libm crate's),
                    // and T0 takes sqrt(run): ~1e-8, carried into T, the swing target, the lift and the stumble.
                    let unit = mm
                        .split("post.units[")
                        .nth(1)
                        .and_then(|s| s.split(']').next())
                        .and_then(|s| s.parse::<usize>().ok());
                    let ok = mm.contains("].sim.")
                        && unit.is_some_and(|k| {
                            let (g, w) = (f(&got["units"][k]["sim"]["run"]), f(&post["units"][k]["sim"]["run"]));
                            (w == 0.0 && g > 0.0 && g < 1e-15) || (g == 0.0 && w > 0.0 && w < 1e-15)
                        });
                    if ok {
                        walk_boundary.push(mm.clone());
                    } else {
                        acc.bad += 1;
                        acc.mismatch.push(mm.clone());
                    }
                }
            }
            cmp(&mut acc, &Value::Array(ev), &fr["ev"], &format!("{at} events"));
            cmp(&mut acc, &log_json(&b.st.ai), &fr["log"], &format!("{at} log"));
        }
    }
    println!(
        "{frames} frames; {} values outside the tolerance with the WALK-boundary signature (traced):",
        walk_boundary.len()
    );
    for w in &walk_boundary {
        println!("    {w}");
    }
    assert!(acc.report());
}

/// The events a hit raised on a sim between steps (`S.events`).
fn pending_of(u: &mut SbUnit, v: &Value) {
    use ngc_war::runaway::{hovertank as ht, mbt, strider};
    for e in v.as_array().unwrap() {
        let name = e["e"].as_str().unwrap();
        match &mut u.sim {
            Sim::Strider(s) => s.events.push(match name {
                "fall" => strider::Event::Fall { why: e["why"].as_str().unwrap().into() },
                "blind" => strider::Event::Blind,
                "disarmed" => strider::Event::Disarmed,
                "destroyed" => strider::Event::Destroyed,
                "hit" => strider::Event::Hit {
                    part: strider::part_index(e["part"].as_str().unwrap()).unwrap(),
                    dmg: f(&e["dmg"]),
                    pen: e["pen"].as_bool().unwrap(),
                },
                o => panic!("pending strider event {o}"),
            }),
            Sim::Hover(s) => s.events.push(match name {
                "fire" => ht::Event::Fire,
                "destroyed" => ht::Event::Destroyed,
                _ => ht::Event::Hit {
                    part: e["part"].as_str().unwrap().into(),
                    dmg: f(&e["dmg"]),
                    pen: e["pen"].as_bool().unwrap(),
                },
            }),
            Sim::Mbt(s) => s.events.push(match name {
                "fire" => mbt::Event::Fire,
                "destroyed" => mbt::Event::Destroyed,
                _ => mbt::Event::Hit {
                    part: e["part"].as_str().unwrap().into(),
                    dmg: f(&e["dmg"]),
                    pen: e["pen"].as_bool().unwrap(),
                },
            }),
        }
    }
}
fn pending_json(u: &SbUnit) -> Value {
    use ngc_war::runaway::{hovertank as ht, mbt, strider};
    let hit = |part: &str, dmg: f64, pen: bool| json!({ "e": "hit", "part": part, "dmg": dmg, "pen": pen });
    Value::Array(match &u.sim {
        Sim::Strider(s) => s
            .events
            .iter()
            .map(|e| match e {
                strider::Event::Fall { why } => json!({ "e": "fall", "why": why }),
                strider::Event::Blind => json!({ "e": "blind" }),
                strider::Event::Disarmed => json!({ "e": "disarmed" }),
                strider::Event::Destroyed => json!({ "e": "destroyed" }),
                strider::Event::Hit { part, dmg, pen } => hit(strider::PART_NAMES[*part], *dmg, *pen),
                o => json!({ "e": format!("{o:?}") }),
            })
            .collect(),
        Sim::Hover(s) => s
            .events
            .iter()
            .map(|e| match e {
                ht::Event::Fire => json!({ "e": "fire" }),
                ht::Event::Destroyed => json!({ "e": "destroyed" }),
                ht::Event::Hit { part, dmg, pen } => hit(part, *dmg, *pen),
            })
            .collect(),
        Sim::Mbt(s) => s
            .events
            .iter()
            .map(|e| match e {
                mbt::Event::Fire => json!({ "e": "fire" }),
                mbt::Event::Destroyed => json!({ "e": "destroyed" }),
                mbt::Event::Hit { part, dmg, pen } => hit(part, *dmg, *pen),
            })
            .collect(),
    })
}
