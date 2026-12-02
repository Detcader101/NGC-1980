//! WESTGATE's HAWK platoon's fire control against the JS: native/golden/war/hawk.json (tools/golden/war/hawk.mjs).
//! Every frame of two scenarios (a hill between the battery and a low approach with effects; flat and quiet without):
//! the battery loaded from the JS's state, the host's engagements made, ONE update, the state after, the dice (the
//! visuals' effects) and what it reported (kills) compared.
mod common;

use common::Acc;
use common::defstate::vis_of;
use common::jsoncmp::cmp;
use ngc_core::dice::Dice;
use ngc_core::jsmath::{cos, exp, sin};
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::defence::hawk::{Flight, HawkBattery, HawkEvent, Job};
use ngc_war::defence::samfx::SamVis;
use serde_json::json;

/// (eighth pass: + the probes' one target)
const TARGETS: [&str; 9] = ["fast", "low", "turn", "behind", "far", "gone", "over", "close", "probe"];
fn tid(name: &str) -> u64 {
    TARGETS.iter().position(|t| *t == name).unwrap() as u64
}
fn ground(kind: &str) -> Box<dyn Fn(f64, f64) -> f64> {
    match kind {
        "flat" => Box::new(|_, _| 12.0),
        _ => Box::new(|x, z| {
            12.0 + 140.0 * exp(-((x - 900.0) * (x - 900.0) + (z + 1400.0) * (z + 1400.0)) / (2.0 * 260.0 * 260.0))
                + 6.0 * sin(x * 0.004) * cos(z * 0.003)
        }),
    }
}
fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
fn a3(p: Vector3) -> Value {
    json!([p.x, p.y, p.z])
}
fn vis_json(v: &SamVis) -> Value {
    json!({ "kind": v.k.key, "age": v.age, "lastSet": v.last_set, "done": v.done, "dead": v.dead, "staged": v.staged,
        "smokeAcc": v.smoke_acc, "lastP": a3(v.last_p),
        "drop": v.drop.as_ref().map(|d| json!({ "p": a3(d.p), "v": a3(d.v), "t": d.t })) })
}
fn job_json(j: &Job) -> Value {
    json!({ "target": TARGETS[j.target as usize], "L": j.l, "t": j.t })
}
fn job_of(v: &Value) -> Job {
    Job {
        target: tid(v["target"].as_str().unwrap()),
        l: v["L"].as_u64().unwrap() as usize,
        t: v["t"].as_f64().unwrap(),
    }
}
/// The battery in the exporter's shape.
fn state_json(b: &HawkBattery) -> Value {
    let g = &b.g;
    json!({
        "t": b.t, "hp": { "az": b.hp.0, "el": b.hp.1 }, "par": b.par, "cwar": b.cwar, "hpir": [b.hpir.0, b.hpir.1],
        "lnch": b.lnch.iter().map(|l| json!({ "azA": l.az_a, "elA": l.el_a, "reloadT": l.reload_t, "msl": l.msl,
            "az": g[l.az].rotation().y, "el": g[l.el].rotation().x })).collect::<Vec<_>>(),
        "jobs": b.jobs.iter().map(job_json).collect::<Vec<_>>(),
        "flights": b.flights.iter().map(|f| json!({ "p": a3(f.p), "dir": a3(f.dir), "spd": f.spd, "age": f.age,
            "vis": vis_json(&f.vis), "job": job_json(&f.job) })).collect::<Vec<_>>(),
        "fading": b.fading.iter().map(vis_json).collect::<Vec<_>>(),
    })
}
/// The battery as the JS had it (its clocks, the launchers' angles and rails, the jobs, the rounds and visuals).
fn load(b: &mut HawkBattery, s: &Value) {
    b.t = s["t"].as_f64().unwrap();
    b.hp = (s["hp"]["az"].as_f64().unwrap(), s["hp"]["el"].as_f64().unwrap());
    b.par = s["par"].as_f64().unwrap();
    b.cwar = s["cwar"].as_f64().unwrap();
    b.hpir = (s["hpir"][0].as_f64().unwrap(), s["hpir"][1].as_f64().unwrap());
    for (l, v) in b.lnch.iter_mut().zip(s["lnch"].as_array().unwrap()) {
        l.az_a = v["azA"].as_f64().unwrap();
        l.el_a = v["elA"].as_f64().unwrap();
        l.reload_t = v["reloadT"].as_f64().unwrap();
        for (k, m) in v["msl"].as_array().unwrap().iter().enumerate() {
            l.msl[k] = m.as_bool().unwrap();
        }
    }
    b.pose();
    // (the handles as the JS left them: set with the angles, except before a launcher's first lay)
    for (l, v) in b.lnch.clone().iter().zip(s["lnch"].as_array().unwrap()) {
        let (az, el) = (v["az"].as_f64().unwrap(), v["el"].as_f64().unwrap());
        b.g[l.az].set_rotation(ngc_core::three::Euler::xyz(0.0, az, 0.0));
        b.g[l.el].set_rotation(ngc_core::three::Euler::xyz(el, 0.0, 0.0));
    }
    b.jobs = s["jobs"].as_array().unwrap().iter().map(job_of).collect();
    b.flights = s["flights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| Flight {
            p: v3(&f["p"]),
            dir: v3(&f["dir"]),
            spd: f["spd"].as_f64().unwrap(),
            age: f["age"].as_f64().unwrap(),
            vis: vis_of(&f["vis"]).unwrap(),
            job: job_of(&f["job"]),
        })
        .collect();
    b.fading = s["fading"].as_array().unwrap().iter().map(|v| vis_of(v).unwrap()).collect();
}

struct Draws(Vec<f64>, usize);
impl Dice for Draws {
    fn random(&mut self) -> f64 {
        let v = *self.0.get(self.1).expect("a die the JS did not draw");
        self.1 += 1;
        v
    }
}

#[test]
fn hawk_matches() {
    let g = Golden::load("war/hawk.json");
    let mut acc = Acc::new("the HAWK platoon's fire control (one step from each recorded state)", Tol::DEFAULT);
    let (mut frames, mut dice, mut fired, mut kills) = (0, 0, 0, 0);
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let i = &c["input"];
        let at = f64s(&i["at"]);
        let gr = ground(i["ground"].as_str().unwrap());
        let fx = i["fx"].as_bool().unwrap();
        let mut b = HawkBattery::new(at[0], at[1], at[2], at[3]);
        for fr in c["output"]["frames"].as_array().unwrap() {
            frames += 1;
            let w = format!("{name} frame {}", fr["i"]);
            load(&mut b, &fr["pre"]);
            cmp(&mut acc, &state_json(&b), &fr["pre"], &format!("{w} pre (load)"));
            for op in fr["ops"].as_array().unwrap() {
                let r = b.engage(tid(op[0].as_str().unwrap()));
                acc.eq(r, op[1].as_bool().unwrap(), || format!("{w} engage {}", op[0]));
            }
            let tg = &fr["targets"];
            let pos = |id: u64| -> Option<Vector3> {
                let v = &tg[TARGETS[id as usize]];
                if v.is_null() { None } else { Some(v3(v)) }
            };
            let mut d = Draws(f64s(&fr["draws"]), 0);
            let ev = b.update(fr["dt"].as_f64().unwrap(), &pos, &*gr, fx, &mut d);
            acc.eq(d.1, d.0.len(), || format!("{w}: dice drawn"));
            dice += d.1;
            let got: Vec<Value> = ev
                .iter()
                .filter_map(|e| match e {
                    HawkEvent::Kill { target, p } => {
                        kills += 1;
                        Some(json!(["kill", TARGETS[*target as usize], p.x, p.y, p.z]))
                    }
                    HawkEvent::Fired { .. } => {
                        fired += 1;
                        None
                    }
                })
                .collect();
            let want: Vec<Value> =
                fr["events"].as_array().unwrap().iter().filter(|e| e[0] == "kill").cloned().collect();
            cmp(&mut acc, &json!(got), &json!(want), &format!("{w} kills"));
            cmp(&mut acc, &state_json(&b), &fr["post"], &format!("{w} post"));
            acc.eq(
                (b.busy(), b.rounds()),
                (fr["busy"].as_u64().unwrap() as usize, fr["rounds"].as_u64().unwrap() as usize),
                || format!("{w} busy / rounds"),
            );
        }
    }
    println!("hawk: {frames} frames, {fired} rounds fired, {kills} kills, {dice} dice");
    assert!(acc.report());
}
