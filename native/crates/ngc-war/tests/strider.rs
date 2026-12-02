//! The RW-1 STRIDER against the JS: native/golden/war/strider.json (tools/golden/war/strider.mjs). Each recorded
//! frame is ONE step from the JS's state (hits and pushes applied first, with the dice they drew), compared with the
//! state after, the events and the pose.
#![recursion_limit = "512"]
mod common;

use common::Acc;
use common::jsoncmp::cmp;
use common::runaway::{a3, f, on, strider_json as json_of, strider_of};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::dice::Dice;
use ngc_war::runaway::Ground;
use ngc_war::runaway::hit::{Hit, HitType};
use ngc_war::runaway::rwworld::{Baked, World, sandbox_height};
use ngc_war::runaway::strider::{Cmd, Event, FlatEnv, PART_NAMES as PARTS, SlopeEnv, Strider};
use serde_json::json;

pub fn event_json(e: &Event) -> Value {
    match e {
        Event::Fall { why } => json!({ "e": "fall", "why": why }),
        Event::Impact { x, y, z, v } => json!({ "e": "impact", "x": x, "y": y, "z": z, "v": v }),
        Event::Disabled => json!({ "e": "disabled" }),
        Event::Getup => json!({ "e": "getup" }),
        Event::Up => json!({ "e": "up" }),
        Event::Step { foot, x, y, z, v, run, stumble } => {
            json!({ "e": "step", "foot": foot, "x": x, "y": y, "z": z, "v": v, "run": run, "stumble": stumble })
        }
        Event::Blind => json!({ "e": "blind" }),
        Event::Disarmed => json!({ "e": "disarmed" }),
        Event::Destroyed => json!({ "e": "destroyed" }),
        Event::Hit { part, dmg, pen } => json!({ "e": "hit", "part": PARTS[*part], "dmg": dmg, "pen": pen }),
    }
}

pub fn hit_of(h: &Value) -> Hit {
    Hit {
        calibre: f(&h["calibre"]),
        mass: f(&h["mass"]),
        velocity: f(&h["velocity"]),
        energy: f(&h["energy"]),
        direction: a3(&h["direction"]),
        part: h["part"].as_str().map(String::from),
        point: if h["point"].is_null() { None } else { Some(a3(&h["point"])) },
        ty: HitType::parse(h["type"].as_str().unwrap()),
        pen: f(&h["pen"]),
        impulse: f(&h["impulse"]),
        side: h["side"].as_u64().unwrap() as u8,
        weapon: h["weapon"].as_str().unwrap_or("").into(),
        src: None,
    }
}

pub fn cmd_of(c: &Value) -> Cmd {
    Cmd {
        vx: on(&c["vx"]).unwrap_or(0.0),
        vz: on(&c["vz"]).unwrap_or(0.0),
        crouch: on(&c["crouch"]).unwrap_or(0.0),
        aim: if c["aim"].is_null() { None } else { Some(a3(&c["aim"])) },
        aim_yaw: on(&c["aimYaw"]),
        aim_pitch: on(&c["aimPitch"]).unwrap_or(0.0),
        look: on(&c["look"]),
        face: on(&c["face"]),
        run: c["run"].as_bool().unwrap_or(false),
    }
}

pub struct Draws(pub Vec<f64>, pub usize);
impl Dice for Draws {
    fn random(&mut self) -> f64 {
        let v = *self.0.get(self.1).expect("a die the JS did not draw");
        self.1 += 1;
        v
    }
}

/// The sandbox island's ground as the bench hands it to the machines: the baked height, the world query's normal.
pub struct IslandEnv {
    pub baked: Baked<fn(f64, f64) -> f64>,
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

fn pose_json(m: &Strider) -> Value {
    let p = m.pose();
    let leg = |l: &ngc_war::runaway::strider::LegPose| {
        let mut v = Vec::new();
        for a in [l.hip, l.knee, l.hock, l.toe, l.n] {
            v.extend(a);
        }
        v.push(l.stretch);
        v.extend(l.foot_f);
        v
    };
    let arm = |a: &ngc_war::runaway::strider::ArmPose| [a.sh, a.elbow, a.hand].concat();
    let gun = [p.gun_pos, p.gun.f, p.gun.u].concat();
    json!({ "ground": p.ground, "pelvis": p.pelvis, "chest": p.chest, "head": p.head, "muzzle": p.muzzle, "f": p.basis.f,
        "u": p.basis.u, "tf": p.torso.f, "legs": [leg(&p.legs[0]), leg(&p.legs[1])], "arms": [arm(&p.arms[0]), arm(&p.arms[1])],
        "gun": gun })
}

#[test]
fn strider_steps_match() {
    let g = Golden::load("war/strider.json");
    let island = IslandEnv { baked: Baked::new(sandbox_height as fn(f64, f64) -> f64, 560.0, 1.0) };
    let mut acc = Acc::new("strider (one step from each recorded state)", Tol::DEFAULT);
    let mut frames = 0;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let e = &c["input"]["env"];
        let flat;
        let slope;
        let env: &dyn Ground = match e["k"].as_str().unwrap() {
            "flat" => {
                flat = FlatEnv(e["y"].as_f64().unwrap_or(0.0));
                &flat
            }
            "slope" => {
                slope = SlopeEnv::new(f(&e["deg"]), f(&e["dir"]));
                &slope
            }
            _ => &island,
        };
        for fr in c["output"]["frames"].as_array().unwrap() {
            frames += 1;
            let at = format!("{name} frame {}", fr["i"]);
            let mut m = strider_of(&fr["pre"]);
            cmp(&mut acc, &json_of(&m), &fr["pre"], &format!("{at} pre (load)"));
            for op in fr["ops"].as_array().unwrap() {
                if op["k"] == "hit" {
                    let mut d = Draws(f64s(&op["draws"]), 0);
                    let (part, dmg, pen) = m.hit(&hit_of(&op["h"]).as_input(), &mut d);
                    acc.eq(d.1, d.0.len(), || format!("{at} hit dice"));
                    cmp(&mut acc, &json!([part.map(|p| PARTS[p]), dmg, pen]), &op["res"], &format!("{at} hit"));
                } else {
                    let j = f64s(&op["j"]);
                    m.push(j[0], j[1], j[2]);
                }
            }
            let ev = m.step(f(&fr["dt"]), &cmd_of(&fr["cmd"]), env);
            cmp(&mut acc, &json_of(&m), &fr["post"], &format!("{at} post"));
            cmp(&mut acc, &Value::Array(ev.iter().map(event_json).collect()), &fr["ev"], &format!("{at} events"));
            cmp(&mut acc, &pose_json(&m), &fr["pose"], &format!("{at} pose"));
        }
    }
    println!("{frames} frames");
    assert!(acc.report());
}
