//! The RW-7 hover tank and the seized MBTs (placeholder drive) against the JS: native/golden/war/machines.json
//! (tools/golden/war/machines.mjs). Each recorded frame is ONE step from the JS's state (hits with their dice, shots,
//! kills first), compared with the state after and the events.
#![recursion_limit = "512"]
mod common;

use common::Acc;
use common::jsoncmp::cmp;
use common::runaway::{arr, f, ht_json_full, ht_of, mbt_json_full, mbt_of, on};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::dice::Dice;
use ngc_war::runaway::Ground;
use ngc_war::runaway::hit::{Hit, HitType};
use ngc_war::runaway::hovertank as ht;
use ngc_war::runaway::mbt::{self, Drive, PlaceholderDrive};
use ngc_war::runaway::rwworld::{Baked, World, sandbox_height};
use ngc_war::runaway::strider::{FlatEnv, SlopeEnv};
use serde_json::json;

struct IslandEnv {
    baked: Baked<fn(f64, f64) -> f64>,
}
impl Ground for IslandEnv {
    fn height(&self, x: f64, z: f64) -> f64 {
        self.baked.at(x, z)
    }
    fn normal(&self, x: f64, z: f64) -> Option<[f64; 3]> {
        let h = |x: f64, z: f64| self.baked.at(x, z);
        Some(World::new(&h, None, Vec::new()).normal(x, z, 0.5))
    }
}
struct FlatN(f64);
impl Ground for FlatN {
    fn height(&self, _: f64, _: f64) -> f64 {
        self.0
    }
    fn normal(&self, _: f64, _: f64) -> Option<[f64; 3]> {
        Some([0.0, 1.0, 0.0])
    }
}

struct Draws(Vec<f64>, usize);
impl Dice for Draws {
    fn random(&mut self) -> f64 {
        let v = *self.0.get(self.1).expect("a die the JS did not draw");
        self.1 += 1;
        v
    }
}

fn hit_of(h: &Value) -> Hit {
    Hit {
        calibre: f(&h["calibre"]),
        mass: f(&h["mass"]),
        velocity: f(&h["velocity"]),
        energy: f(&h["energy"]),
        direction: arr(&h["direction"]),
        part: h["part"].as_str().map(String::from),
        point: if h["point"].is_null() { None } else { Some(arr(&h["point"])) },
        ty: HitType::parse(h["type"].as_str().unwrap()),
        pen: f(&h["pen"]),
        impulse: f(&h["impulse"]),
        side: h["side"].as_u64().unwrap() as u8,
        weapon: h["weapon"].as_str().unwrap_or("").into(),
        src: None,
    }
}

fn ht_cmd(c: &Value) -> ht::Cmd {
    ht::Cmd {
        lift: on(&c["lift"]),
        fwd: on(&c["fwd"]).unwrap_or(0.0),
        strafe: on(&c["strafe"]).unwrap_or(0.0),
        yaw: on(&c["yaw"]).unwrap_or(0.0),
        v: on(&c["vx"]).map(|vx| [vx, f(&c["vz"])]),
        face: on(&c["face"]),
        aim_at: if c["aimAt"].is_null() { None } else { Some(arr(&c["aimAt"])) },
        turret: on(&c["turret"]),
        gun: on(&c["gun"]),
    }
}
fn ht_ev(e: &ht::Event) -> Value {
    match e {
        ht::Event::Fire => json!({ "e": "fire" }),
        ht::Event::Destroyed => json!({ "e": "destroyed" }),
        ht::Event::Hit { part, dmg, pen } => json!({ "e": "hit", "part": part, "dmg": dmg, "pen": pen }),
    }
}

fn mbt_cmd(c: &Value) -> mbt::Cmd {
    mbt::Cmd {
        throttle: on(&c["throttle"]).unwrap_or(0.0),
        steer: on(&c["steer"]).unwrap_or(0.0),
        brake: on(&c["brake"]).unwrap_or(0.0),
        v: on(&c["vx"]).map(|vx| [vx, f(&c["vz"])]),
        face: on(&c["face"]),
        turret: on(&c["turret"]),
        gun: on(&c["gun"]),
    }
}
fn mbt_ev(e: &mbt::Event) -> Value {
    match e {
        mbt::Event::Fire => json!({ "e": "fire" }),
        mbt::Event::Destroyed => json!({ "e": "destroyed" }),
        mbt::Event::Hit { part, dmg, pen } => json!({ "e": "hit", "part": part, "dmg": dmg, "pen": pen }),
    }
}

#[test]
fn machines_step_match() {
    let g = Golden::load("war/machines.json");
    let island = IslandEnv { baked: Baked::new(sandbox_height as fn(f64, f64) -> f64, 560.0, 1.0) };
    let mut acc = Acc::new("hover tank + MBT (one step from each recorded state)", Tol::DEFAULT);
    let mut frames = 0;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let e = &c["input"]["env"];
        let (flat, slope, flatn);
        let env: &dyn Ground = match e["k"].as_str().unwrap() {
            "flat" => {
                flat = FlatEnv(e["y"].as_f64().unwrap_or(0.0));
                &flat
            }
            "flatn" => {
                flatn = FlatN(f(&e["y"]));
                &flatn
            }
            "slope" => {
                slope = SlopeEnv::new(f(&e["deg"]), f(&e["dir"]));
                &slope
            }
            _ => &island,
        };
        let is_ht = c["input"]["kind"] == "ht";
        for fr in c["output"]["frames"].as_array().unwrap() {
            frames += 1;
            let at = format!("{name} frame {}", fr["i"]);
            if is_ht {
                let mut t = ht_of(&fr["pre"]);
                cmp(&mut acc, &ht_json_full(&t), &fr["pre"], &format!("{at} pre (load)"));
                for op in fr["ops"].as_array().unwrap() {
                    match op["k"].as_str().unwrap() {
                        "hit" => {
                            let mut d = Draws(f64s(&op["draws"]), 0);
                            let fan = op["fan"].as_u64().map(|x| x as usize);
                            let res = t.hit(&hit_of(&op["h"]).as_input(), fan, &mut d);
                            acc.eq(d.1, d.0.len(), || format!("{at} hit dice"));
                            cmp(
                                &mut acc,
                                &json!(res.map(|(p, dm, pe)| json!([p, dm, pe]))),
                                &op["res"],
                                &format!("{at} hit"),
                            );
                        }
                        "fire" => acc.eq(t.fire(), op["res"].as_bool().unwrap(), || format!("{at} fire")),
                        _ => t.kill(),
                    }
                }
                let ev = t.step(f(&fr["dt"]), &ht_cmd(&fr["cmd"]), env);
                cmp(&mut acc, &ht_json_full(&t), &fr["post"], &format!("{at} post"));
                cmp(&mut acc, &Value::Array(ev.iter().map(ht_ev).collect()), &fr["ev"], &format!("{at} events"));
            } else {
                let id = c["input"]["mbt"].as_str().unwrap();
                let mut t = mbt_of(&fr["pre"], id);
                cmp(&mut acc, &mbt_json_full(&t), &fr["pre"], &format!("{at} pre (load)"));
                for op in fr["ops"].as_array().unwrap() {
                    match op["k"].as_str().unwrap() {
                        "hit" => {
                            let mut d = Draws(f64s(&op["draws"]), 0);
                            let res = t.hit::<dyn Ground>(&hit_of(&op["h"]).as_input(), &mut d);
                            acc.eq(d.1, d.0.len(), || format!("{at} hit dice"));
                            cmp(
                                &mut acc,
                                &json!(res.map(|(p, dm, pe)| json!([p, dm, pe]))),
                                &op["res"],
                                &format!("{at} hit"),
                            );
                        }
                        "fire" => acc.eq(t.fire(), op["res"].as_bool().unwrap(), || format!("{at} fire")),
                        _ => t.kill(),
                    }
                }
                let mut cmd = mbt_cmd(&fr["cmd"]);
                let mut e = env;
                let ev = t.step(f(&fr["dt"]), &mut cmd, &mut e);
                acc.num(cmd.brake, on(&fr["cmdAfter"]["brake"]).unwrap_or(0.0), || format!("{at} cmd.brake after"));
                cmp(&mut acc, &mbt_json_full(&t), &fr["post"], &format!("{at} post"));
                cmp(&mut acc, &Value::Array(ev.iter().map(mbt_ev).collect()), &fr["ev"], &format!("{at} events"));
            }
        }
    }
    let _ = <PlaceholderDrive as Drive<dyn Ground>>::speed;
    println!("{frames} frames");
    assert!(acc.report());
}
