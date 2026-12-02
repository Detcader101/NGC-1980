use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_infantry::{
    rifleman::{self as r, RifleEnvironment, Rifleman},
    soldier::Environment,
    weapons::{ItemAllocator, SimpleInventory},
};
use serde_json::{Value, json};
static ORACLE_CONTEXT: std::sync::Mutex<()> = std::sync::Mutex::new(());
struct Env(Value);
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
impl Environment for Env {
    fn ground_y(&mut self, x: f64, z: f64) -> Option<f64> {
        Some(x * n(&self.0, "slopeX") + z * n(&self.0, "slopeZ") + if z < -0.15 { n(&self.0, "step") } else { 0.0 })
    }
    fn water_depth(&mut self, _x: f64, _z: f64) -> f64 {
        n(&self.0, "water")
    }
    fn surface(&mut self, _x: f64, _z: f64) -> String {
        self.0["surface"].as_str().unwrap_or("grass").into()
    }
    fn headroom(&mut self, _p: [f64; 3]) -> Option<f64> {
        Some(self.0["headroom"].as_f64().unwrap_or(3.0))
    }
}
impl RifleEnvironment for Env {
    fn dirt(&self) -> Option<f64> {
        self.0["dirt"].as_f64()
    }
    fn listener(&self) -> Option<Value> {
        self.0.get("listener").cloned()
    }
    fn atmosphere(&self) -> ngc_infantry::ballistics::Atmosphere {
        let o = &self.0["atmos"];
        if o.is_null() {
            return ngc_infantry::ballistics::std_atmos();
        }
        ngc_infantry::ballistics::atmosphere(
            o["T"].as_f64().unwrap_or(15.0),
            o["p"].as_f64().unwrap_or(1013.25),
            o["rh"].as_f64().unwrap_or(0.5),
            n(o, "alt"),
            o["wind"].as_array().map(|a| [f64_of(&a[0]), f64_of(&a[1]), f64_of(&a[2])]).unwrap_or([0.0; 3]),
            o["g"].as_f64().unwrap_or(ngc_infantry::ballistics::G0),
        )
    }

    fn raycast(&mut self, a: [f64; 3], b: [f64; 3], p: &Value) -> Option<Value> {
        let h = &self.0["hit"];
        if h.is_null() {
            return None;
        }
        let t = (n(h, "z") - a[2]) / (b[2] - a[2]);
        if !(t >= 0.0 && t <= 1.0) || p["ignore"] == "fixture-target" {
            return None;
        }
        let mut o = json!({"t":t,"x":a[0]+(b[0]-a[0])*t,"y":a[1]+(b[1]-a[1])*t,"z":h["z"],"nx":0,"ny":0,"nz":1,"material":h["material"].as_str().unwrap_or("wood"),"thickness":h["thickness"].as_f64().unwrap_or(25.0)});
        if h["body"] == true {
            o["body"] = json!({"target":"fixture-target","part":h["part"].as_str().unwrap_or("thorax"),"armour":h.get("armour").cloned().unwrap_or(json!([]))});
        }
        Some(o)
    }
}
fn snapshot(r: &Rifleman, inv: &SimpleInventory, allocation: u64) -> Value {
    json!({"rifleman":r.snapshot(),"soldier":r.soldier.snapshot(),"slots":r.slots.iter().map(|w|w.snapshot()).collect::<Vec<_>>(),"inventory":{"items":inv.items,"extraKg":inv.extra_kg},"rng":r.rng.state(),"allocation":allocation})
}
fn observed(r: &Rifleman, inv: &SimpleInventory, allocation: u64, expected: &Value) -> Value {
    let mut out = snapshot(r, inv, allocation);
    if expected.get("sightCache").is_some() {
        out["sightCache"] = json!(ngc_infantry::weapons::sight_cache_snapshot());
    }
    out
}
#[test]
fn rifleman_all_loadouts_and_isolated_hit_steps() {
    let _context = ORACLE_CONTEXT.lock().unwrap();
    ngc_infantry::weapons::restore_sight_cache(&[]);
    let mut init = Acc::new("rifleman constructors and restored states", Tol::EXACT);
    let mut a = Acc::new("rifleman isolated body/weapons/projectiles", Tol::DEFAULT);
    let mut steps = 0;
    for file in ["infantry/rifleman.reference.json", "infantry/rifleman-more.reference.json"] {
        for c in Golden::load(file).cases() {
            let states = c["steps"].as_array().unwrap();
            let state = &states[0]["state"];
            if let Some(cache) = state["sightCache"].as_array() {
                ngc_infantry::weapons::restore_sight_cache(
                    &cache.iter().map(|c| (c[0].as_str().unwrap().to_owned(), f64_of(&c[1]))).collect::<Vec<_>>(),
                );
            }
            let key = c["input"]["loadout"].as_str().unwrap();
            let l = &r::data()["LOADOUTS"][key];
            let allocated = l["items"].as_array().unwrap().len()
                + l["slots"].as_array().unwrap().iter().filter(|v| **v == "M60").count();
            let mut alloc = ItemAllocator { next: state["allocation"].as_u64().unwrap() - allocated as u64 };
            let (mut rifle, mut inv) = Rifleman::simple(&c["input"], &mut alloc);
            init.json(&observed(&rifle, &inv, alloc.next, state), state, &format!("{} constructor", c["name"]));
            for (i, step) in states.iter().enumerate() {
                let at = format!("{}/{i}", c["name"]);
                let state = &step["state"];
                if let Some(cache) = state["sightCache"].as_array() {
                    ngc_infantry::weapons::restore_sight_cache(
                        &cache.iter().map(|c| (c[0].as_str().unwrap().to_owned(), f64_of(&c[1]))).collect::<Vec<_>>(),
                    );
                }
                rifle.load_snapshot(&state["rifleman"], &state["soldier"], &state["slots"]);
                rifle.rng = Mulberry32::new(state["rng"].as_u64().unwrap() as u32);
                inv.items = state["inventory"]["items"].as_array().unwrap().clone();
                inv.extra_kg = n(&state["inventory"], "extraKg");
                let allocation = state["allocation"].as_u64().unwrap();
                init.json(&observed(&rifle, &inv, allocation, state), state, &format!("{at} restore"));
                let cmd = &step["input"];
                rifle.step(
                    f64_of(&cmd["dt"]),
                    &cmd["input"],
                    &mut Env(cmd["env"].clone()),
                    &cmd.get("mods").cloned().unwrap_or(json!({})),
                    &mut inv,
                );
                a.json(&observed(&rifle, &inv, allocation, &step["next"]), &step["next"], &at);
                steps += 1;
            }
        }
    }
    assert_eq!(steps, 1296);
    assert!(init.report());
    assert!(a.report());
}
struct Range;
impl Environment for Range {
    fn ground_y(&mut self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
}
impl RifleEnvironment for Range {
    fn raycast(&mut self, a: [f64; 3], b: [f64; 3], _p: &Value) -> Option<Value> {
        for (zc, body) in [(-100.0, true), (-200.0, false)] {
            if (a[2] - zc) * (b[2] - zc) <= 0.0 && a[2] != b[2] {
                let t = (a[2] - zc) / (a[2] - b[2]);
                let x = a[0] + (b[0] - a[0]) * t;
                let y = a[1] + (b[1] - a[1]) * t;
                if x.abs() < 0.6 && y > 0.0 && y < 1.8 {
                    let mut h = json!({"t":t,"x":x,"y":y,"z":zc,"nx":0,"ny":0,"nz":1});
                    if body {
                        h["body"] = json!({"target":"dummy","part":if y>1.55{"head"}else if y>1.1{"thorax"}else{"stomach"},"armour":if y>1.55{json!([{"material":"hadfield","thickness":1.12}])}else{json!([])}});
                    } else {
                        h["material"] = "steel".into();
                        h["thickness"] = 10.into();
                    }
                    return Some(h);
                }
            }
        }
        if b[1] < 0.0 {
            let t = a[1] / (a[1] - b[1]);
            return Some(
                json!({"t":t,"x":a[0]+(b[0]-a[0])*t,"y":0,"z":a[2]+(b[2]-a[2])*t,"nx":0,"ny":1,"nz":0,"material":"soil"}),
            );
        }
        None
    }
}
#[test]
fn infantrybench_rifleman_whole_loop_and_load() {
    let _context = ORACLE_CONTEXT.lock().unwrap();
    ngc_infantry::weapons::restore_sight_cache(&[]);
    let (mut r, mut inv) = Rifleman::simple(&json!({"loadout":"rifleman","seed":3}), &mut ItemAllocator::default());
    r.cur_mut().unwrap().malf_base = Some(0.0);
    r.soldier.place(0.0, 0.0, 0.0, 0.0, "prone");
    let mut t = 0.0;
    while t < 1.5 {
        r.step(1.0 / 60.0, &json!({"ads":true}), &mut Range, &json!({}), &mut inv);
        t += 1.0 / 60.0;
    }
    let pitch = ngc_core::jsmath::atan2(1.3 - 0.36, 100.0);
    r.soldier.state["pitch"] = pitch.into();
    r.soldier.state["wPitch"] = pitch.into();
    let mut fired = 0;
    let mut hit = false;
    let mut t = 0.0;
    while t < 1.5 {
        let ev = r.step(
            1.0 / 120.0,
            &json!({"ads":true,"fire":fired<1,"holdBreath":true}),
            &mut Range,
            &json!({}),
            &mut inv,
        );
        for e in ev.as_array().unwrap() {
            if e["e"] == "shot" {
                fired += 1;
            }
            if e["e"] == "hit" {
                hit = true;
            }
        }
        t += 1.0 / 120.0;
    }
    assert!(hit);
    let load = n(&r.soldier.state, "load");
    assert!(load > 18.0 && load < 30.0);
}
