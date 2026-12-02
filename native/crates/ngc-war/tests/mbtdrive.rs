//! The seized MBTs' drive adapter against the JS: native/golden/war/mbtdrive.json (tools/golden/war/mbtdrive.mjs). The
//! MBT (mbt.js), the adapter's outputs, the placeholder it keeps for the lite level and trackfm's whole state are loaded
//! from each recorded frame and stepped ONCE (after the frame's operations: the level of detail, the gun, a hit).
mod common;

use common::Acc;
use common::jsoncmp::cmp;
use common::runaway::{a2, a3, f, on};
use common::track::{load_track_into, name, tenv_of, tevent_json, track_json};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_ground::armor::trackfm::TrackEnv;
use ngc_war::dice::Dice;
use ngc_war::groundwar::mbttrack::TrackDrive;
use ngc_war::runaway::hit::{HitIn, HitType};
use ngc_war::runaway::mbt::{self, Mbt, MbtHp, mbt_params};
use serde_json::json;

struct Draws(Vec<f64>, usize);
impl Dice for Draws {
    fn random(&mut self) -> f64 {
        let v = *self.0.get(self.1).expect("a die the JS did not draw");
        self.1 += 1;
        v
    }
}

fn load(t: &mut Mbt<TrackDrive>, s: &Value) {
    let m = &s["mbt"];
    t.turret_yaw = f(&m["turretYaw"]);
    t.gun_pitch = f(&m["gunPitch"]);
    t.reload = f(&m["reload"]);
    let h = &m["hp"];
    t.hp = MbtHp {
        hull: f(&h["hull"]),
        turret: f(&h["turret"]),
        engine: f(&h["engine"]),
        tracks: f(&h["tracks"]),
        gun: f(&h["gun"]),
    };
    t.alive = m["alive"].as_bool().unwrap();
    t.events.clear();
    for e in m["events"].as_array().unwrap() {
        t.events.push(match e["e"].as_str().unwrap() {
            "fire" => mbt::Event::Fire,
            "destroyed" => mbt::Event::Destroyed,
            _ => mbt::Event::Hit {
                part: e["part"].as_str().unwrap().into(),
                dmg: f(&e["dmg"]),
                pen: e["pen"].as_bool().unwrap(),
            },
        });
    }
    let d = &s["drive"];
    let dr = &mut t.drive;
    dr.p = a3(&d["p"]);
    dr.yaw = f(&d["yaw"]);
    dr.pitch = f(&d["pitch"]);
    dr.roll = f(&d["roll"]);
    dr.speed = f(&d["speed"]);
    dr.yaw_rate = f(&d["yawRate"]);
    dr.wheel_spin = a2(&d["wheelSpin"]);
    dr.engine = f(&d["engine"]);
    dr.full = d["full"].as_bool().unwrap();
    dr.rpm = f(&d["rpm"]);
    dr.gear = name(d["gear"].as_str().unwrap());
    let l = &s["lite"];
    let li = &mut dr.lite;
    li.p = a3(&l["p"]);
    li.yaw = f(&l["yaw"]);
    li.pitch = f(&l["pitch"]);
    li.roll = f(&l["roll"]);
    li.speed = f(&l["speed"]);
    li.yaw_rate = f(&l["yawRate"]);
    li.wheel_spin = a2(&l["wheelSpin"]);
    li.engine = f(&l["engine"]);
    li.slip = f(&l["slip"]);
    load_track_into(&mut dr.sim, &s["sim"]);
}
fn state(t: &Mbt<TrackDrive>) -> Value {
    let d = &t.drive;
    let l = &d.lite;
    let ev: Vec<Value> = t
        .events
        .iter()
        .map(|e| match e {
            mbt::Event::Fire => json!({ "e": "fire" }),
            mbt::Event::Destroyed => json!({ "e": "destroyed" }),
            mbt::Event::Hit { part, dmg, pen } => json!({ "e": "hit", "part": part, "dmg": dmg, "pen": pen }),
        })
        .collect();
    json!({ "mbt": { "turretYaw": t.turret_yaw, "gunPitch": t.gun_pitch, "reload": t.reload,
            "hp": { "hull": t.hp.hull, "turret": t.hp.turret, "engine": t.hp.engine, "tracks": t.hp.tracks, "gun": t.hp.gun },
            "alive": t.alive, "events": ev },
        "drive": { "p": d.p, "yaw": d.yaw, "pitch": d.pitch, "roll": d.roll, "speed": d.speed, "yawRate": d.yaw_rate, "wheelSpin": d.wheel_spin,
            "engine": d.engine, "full": d.full, "rpm": d.rpm, "gear": d.gear },
        "lite": { "p": l.p, "yaw": l.yaw, "pitch": l.pitch, "roll": l.roll, "speed": l.speed, "yawRate": l.yaw_rate, "wheelSpin": l.wheel_spin,
            "engine": l.engine, "slip": l.slip },
        "sim": track_json(&d.sim) })
}
fn hit_in(h: &Value) -> HitIn {
    HitIn {
        calibre: on(&h["calibre"]),
        mass: on(&h["mass"]),
        velocity: on(&h["velocity"]),
        energy: on(&h["energy"]),
        direction: Some(a3(&h["direction"])),
        part: h["part"].as_str().map(String::from),
        point: if h["point"].is_null() { None } else { Some(a3(&h["point"])) },
        ty: Some(HitType::parse(h["type"].as_str().unwrap())),
        pen: on(&h["pen"]),
        impulse: on(&h["impulse"]),
        side: h["side"].as_u64().map(|s| s as u8),
        weapon: h["weapon"].as_str().map(String::from),
        ..Default::default()
    }
}

#[test]
fn mbt_drive_steps_match() {
    let g = Golden::load("war/mbtdrive.json");
    let mut acc = Acc::new("the MBT's drive adapter on trackfm (one step from each recorded state)", Tol::DEFAULT);
    let mut frames = 0;
    for c in g.cases() {
        let inp = &c["input"];
        let ty = if inp["ty"] == "m1a2" { "m1a2" } else { "t90m" };
        let p = mbt_params(ty);
        let mut t = Mbt::new(p.clone(), TrackDrive::new(&p, None).unwrap(), 7);
        let mut env = tenv_of(&inp["env"]);
        for fr in c["output"]["frames"].as_array().unwrap() {
            frames += 1;
            let at = format!("{} frame {}", c["name"], fr["i"]);
            load(&mut t, &fr["pre"]);
            cmp(&mut acc, &state(&t), &fr["pre"], &format!("{at} pre (load)"));
            let mut d = Draws(f64s(&fr["draws"]), 0);
            for op in fr["ops"].as_array().unwrap() {
                match op[0].as_str().unwrap() {
                    "detail" => t.drive.set_detail(op[1].as_bool().unwrap(), &mut env as &mut dyn TrackEnv),
                    "fire" => acc.eq(t.fire(), op[1].as_bool().unwrap(), || format!("{at} fire")),
                    _ => {
                        let r = t.hit::<dyn TrackEnv>(&hit_in(&op[1]), &mut d);
                        // (a dead tank answers { dmg: 0 })
                        let got = r.map_or(json!([null, 0.0, null]), |(pt, dmg, pen)| json!([pt, dmg, pen]));
                        cmp(&mut acc, &got, &op[2], &format!("{at} hit"));
                    }
                }
            }
            let cm = &fr["cmd"];
            let mut cmd = mbt::Cmd {
                throttle: on(&cm["throttle"]).unwrap_or(0.0),
                steer: on(&cm["steer"]).unwrap_or(0.0),
                brake: on(&cm["brake"]).unwrap_or(0.0),
                v: on(&cm["vx"]).map(|vx| [vx, f(&cm["vz"])]),
                face: on(&cm["face"]),
                turret: on(&cm["turret"]),
                gun: on(&cm["gun"]),
            };
            let ev = t.step::<dyn TrackEnv>(1.0 / 30.0, &mut cmd, &mut env as &mut dyn TrackEnv);
            acc.eq(d.1, d.0.len(), || format!("{at}: dice drawn"));
            let evj: Vec<Value> = ev
                .iter()
                .map(|e| match e {
                    mbt::Event::Fire => json!({ "e": "fire" }),
                    mbt::Event::Destroyed => json!({ "e": "destroyed" }),
                    mbt::Event::Hit { part, dmg, pen } => json!({ "e": "hit", "part": part, "dmg": dmg, "pen": pen }),
                })
                .collect();
            cmp(&mut acc, &Value::Array(evj), &fr["ev"], &format!("{at} events"));
            let dev: Vec<Value> = t.drive.events.iter().map(tevent_json).collect();
            cmp(&mut acc, &Value::Array(dev), &fr["dev"], &format!("{at} drive events"));
            if !fr["brakeOut"].is_null() {
                acc.num(cmd.brake, f(&fr["brakeOut"]), || format!("{at} cmd.brake"));
            }
            cmp(&mut acc, &state(&t), &fr["post"], &format!("{at} post"));
        }
    }
    println!("mbtdrive: {frames} frames");
    assert!(acc.report());
}
