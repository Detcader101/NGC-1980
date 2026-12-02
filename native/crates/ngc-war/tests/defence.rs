//! The air-defence brain against the JS: native/golden/war/defence.json (tools/golden/war/defence.mjs). Scenarios per
//! unit type (the bench's, the war's, the SA-2 battery's); every recorded frame is replayed ONE step from the JS's
//! state: each unit's update, then tick, on the frame's tape (the dice, the calls into the host and their answers).
mod common;

use common::Acc;
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::defence::brain::{DefenceEnv, Foe, FoeKey, Hit, PlayerView};
use ngc_war::defence::cm::FxEnv;
use ngc_war::defence::tune;
use ngc_war::dice::Dice;
use std::cell::{Cell, RefCell};

use common::defstate::*;
fn ter(kind: &str, ridge: bool, x: f64, z: f64) -> f64 {
    use ngc_core::jsmath::max;
    match kind {
        "flat" => 0.0,
        "bench" => {
            if ridge && z < -20.0 && z > -30.0 {
                100.0
            } else {
                0.0
            }
        }
        _ => {
            max(-5.0, 30.0 - (x - 200.0).abs() * 0.3 - (z + 100.0).abs() * 0.2)
                + if x > -40.0 && x < -20.0 && z > 60.0 && z < 120.0 { 25.0 } else { 0.0 }
        }
    }
}

struct TapeDice {
    draws: Vec<f64>,
    pos: usize,
}
impl Dice for TapeDice {
    fn random(&mut self) -> f64 {
        let v = *self.draws.get(self.pos).unwrap_or_else(|| panic!("more dice than the JS ({})", self.draws.len()));
        self.pos += 1;
        v
    }
}

/// The host as the JS scenario was at this frame, answering from the frame's tape.
struct Env<'a> {
    t: f64,
    terrain: &'a str,
    ridge: bool,
    fx: bool,
    has_hit: bool,
    pl: Option<PlayerView>,
    foes: &'a [Foe],
    calls: &'a [Value],
    k: Cell<usize>,
    log: RefCell<Vec<String>>,
    nums: RefCell<Vec<(f64, f64, String)>>,
}
impl Env<'_> {
    fn next(&self, k: &str) -> &Value {
        let i = self.k.get();
        let c = self.calls.get(i);
        self.k.set(i + 1);
        match c {
            Some(c) if c["k"] == k => c,
            Some(c) => {
                self.log.borrow_mut().push(format!("call {k}: the JS made {}", c["k"]));
                c
            }
            None => {
                self.log.borrow_mut().push(format!("an extra call {k}"));
                &Value::Null
            }
        }
    }
}
impl DefenceEnv for Env<'_> {
    fn time(&self) -> f64 {
        self.t
    }
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        ter(self.terrain, self.ridge, x, z)
    }
    fn player(&self) -> Option<PlayerView> {
        self.pl
    }
    fn shoot(&mut self, kind: &str, side: u8, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, life: f64) {
        let c = self.next("shoot").clone();
        if !c.is_null() && (c["a"][0] != kind || c["a"][1].as_u64() != Some(side as u64)) {
            self.log.borrow_mut().push(format!("shoot {kind} {side}: JS {}", c["a"]));
        }
        let w: Vec<f64> =
            c["a"].as_array().map(|a| a[2..].iter().map(|v| v.as_f64().unwrap()).collect()).unwrap_or_default();
        for (i, (g, w)) in [x, y, z, vx, vy, vz, life].iter().zip(&w).enumerate() {
            self.nums.borrow_mut().push((*g, *w, format!("shoot arg {i}")));
        }
    }
    fn damage(&mut self, t: Hit, dmg: f64, side: u8) {
        let c = self.next("damage").clone();
        let who = match t {
            Hit::Foe(FoeKey::Player) => Value::from("P"),
            Hit::Foe(FoeKey::Unit(id)) | Hit::Other(id) => Value::from(id),
            Hit::Foe(FoeKey::Sky) => Value::Null,
        };
        if !c.is_null() && (c["a"][0] != who || c["a"][2].as_u64() != Some(side as u64)) {
            self.log.borrow_mut().push(format!("damage {who} {side}: JS {}", c["a"]));
        }
        if let Some(w) = c["a"][1].as_f64() {
            self.nums.borrow_mut().push((dmg, w, "damage".into()));
        }
    }
    fn hurt_player(&mut self, a: f64, why: &str) {
        let c = self.next("hurtPlayer").clone();
        if !c.is_null() && c["a"][1] != why {
            self.log.borrow_mut().push(format!("hurtPlayer {why}: JS {}", c["a"]));
        }
        if let Some(w) = c["a"][0].as_f64() {
            self.nums.borrow_mut().push((a, w, "hurtPlayer".into()));
        }
    }
    fn has_hit_test(&self) -> bool {
        self.has_hit
    }
    fn hit_test(&mut self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<Hit> {
        let c = self.next("hitTest").clone();
        self.args_of(&c, &[x, y, z, side as f64, rad]);
        c["r"].as_u64().map(|id| Hit::Foe(FoeKey::Unit(id)))
    }
    fn feed(&mut self, text: &str, kind: &str) {
        let c = self.next("feed").clone();
        if !c.is_null() && (c["a"][0] != text || c["a"][1] != kind) {
            self.log.borrow_mut().push(format!("feed {text}: JS {}", c["a"]));
        }
    }
    fn fx(&self) -> Option<FxEnv> {
        if self.fx { Some(FxEnv { wind: Some((0.0, 0.0)) }) } else { None }
    }
    fn track(&self, key: FoeKey) -> Option<(Vector3, Vector3)> {
        if key == FoeKey::Player {
            return self.pl.map(|p| (p.pos, p.vel));
        }
        self.foes.iter().find(|f| f.key == key).map(|f| (f.p, f.v))
    }
    fn down(&self, key: FoeKey) -> Option<bool> {
        self.foes.iter().find(|f| f.key == key).map(|f| f.dead || f.dying || f.gone)
    }
}
impl Env<'_> {
    fn args_of(&self, c: &Value, got: &[f64]) {
        if c.is_null() {
            return;
        }
        for (i, (g, w)) in got.iter().zip(c["a"].as_array().unwrap()).enumerate() {
            self.nums.borrow_mut().push((*g, w.as_f64().unwrap(), format!("hitTest arg {i}")));
        }
    }
}

#[test]
fn tune_table_matches_the_js() {
    let g = Golden::load("war/defence.json");
    let js = g.doc["DEF"].as_object().unwrap();
    let mut acc = Acc::new("defence tune table", Tol::EXACT);
    acc.eq(js.len(), tune::DEF.len(), || "units".into());
    for d in tune::DEF {
        let name = d.key;
        let r = &js[name];
        acc.eq(Some(d.name), r["name"].as_str(), || format!("{name} name"));
        acc.eq(Some(d.side as u64), r["side"].as_u64(), || format!("{name} side"));

        for (g, key) in [
            (d.hp, "hp"),
            (d.r, "r"),
            (d.h, "h"),
            (d.yaw_rate, "yawRate"),
            (d.pitch_rate, "pitchRate"),
            (d.pitch_min, "pitchMin"),
            (d.pitch_max, "pitchMax"),
            (d.scan, "scan"),
            (d.lock, "lock"),
            (d.tol, "tol"),
        ] {
            acc.val(g, &r[key], || format!("{name} {key}"));
        }
        acc.eq(d.lock_keep, r["lockKeep"].as_f64(), || format!("{name} lockKeep"));
        acc.eq(d.min_alt, r["minAlt"].as_f64(), || format!("{name} minAlt"));
        acc.eq(d.gun.map(|g| g.range), r["gun"]["range"].as_f64(), || format!("{name} gun"));
        acc.eq(d.gun.and_then(|g| g.flak_rate), r["gun"]["flakRate"].as_f64(), || format!("{name} flak"));
        acc.eq(
            d.msl.map(|m| (m.range, m.speed, m.dmg)),
            r["msl"]
                .as_object()
                .map(|m| (m["range"].as_f64().unwrap(), m["speed"].as_f64().unwrap(), m["dmg"].as_f64().unwrap())),
            || format!("{name} msl"),
        );
        acc.eq(
            d.beam.map(|b| (b.dps, b.player_dps)),
            r["beam"].as_object().map(|b| (b["dps"].as_f64().unwrap(), b["playerDps"].as_f64().unwrap())),
            || format!("{name} beam"),
        );
    }
    assert!(acc.report());
}

#[test]
fn brain_steps_from_recorded_states() {
    let g = Golden::load("war/defence.json");
    let mut acc = Acc::new("defence (state after one frame)", Tol::DEFAULT);
    let mut log: Vec<String> = Vec::new();
    let (mut frames, mut dice, mut calls) = (0, 0, 0);
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let inp = &c["input"];
        let terrain = inp["terrain"].as_str().unwrap();
        for (fi, fr) in c["output"]["frames"].as_array().unwrap().iter().enumerate() {
            let at = |w: &str| format!("{name} frame {fi} (t {:.2}) {w}", fr["t"].as_f64().unwrap());
            let mut def = defence_of(&fr["before"]);
            let foes: Vec<Foe> = fr["foes"].as_array().unwrap().iter().map(foe_of).collect();
            let pl = fr["pl"].as_object().map(|p| PlayerView {
                pos: v3(&p["pos"]),
                vel: v3(&p["vel"]),
                alive: p["alive"].as_bool().unwrap(),
                in_cave: p["inCave"].as_bool().unwrap(),
                hit_r: p["hitR"].as_f64(),
            });
            let calls_v = fr["calls"].as_array().unwrap();
            let mut env = Env {
                t: fr["t"].as_f64().unwrap(),
                terrain,
                ridge: fr["ridge"].as_bool().unwrap(),
                fx: inp["fx"].as_bool().unwrap(),
                has_hit: inp["hitTest"].as_bool().unwrap(),
                pl,
                foes: &foes,
                calls: calls_v,
                k: Cell::new(0),
                log: RefCell::new(Vec::new()),
                nums: RefCell::new(Vec::new()),
            };
            let mut d = TapeDice { draws: f64s(&fr["draws"]), pos: 0 };
            let dt = fr["dt"].as_f64().unwrap();
            if let Some(h) = fr["hull"].as_object() {
                let (p, q) = (v3(&h["p"]), q4(&h["q"]));
                for u in &mut def.units {
                    if u.on_ship {
                        u.set_parent(p, q);
                    }
                }
            }
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                for ui in 0..def.units.len() {
                    if !def.units[ui].dead {
                        def.update(&mut env, ui, dt, &foes, &mut d);
                    }
                }
                def.tick(&mut env, dt, &mut d);
            }));
            if let Err(e) = result {
                log.push(format!("{}: panicked: {:?}", at(""), e.downcast_ref::<String>()));
                continue;
            }
            frames += 1;
            dice += d.draws.len();
            calls += calls_v.len();
            acc.eq(d.pos, d.draws.len(), || at("dice drawn"));
            acc.eq(env.k.get(), calls_v.len(), || at("calls into the host"));
            log.extend(env.log.borrow().iter().map(|l| at(l)));
            for (gv, w, k) in env.nums.borrow().iter() {
                acc.num(*gv, *w, || at(k));
            }
            compare(&mut acc, &def, &fr["after"], &at);
        }
    }
    for l in log.iter().take(12) {
        println!("    {l}");
    }
    println!("defence: {frames} frames stepped, {dice} dice and {calls} host calls on the tapes");
    assert!(log.is_empty(), "{} tape mismatches", log.len());
    assert!(acc.report());
}
