//! vehicleguns.js against the JS: native/golden/ground/vehicleguns.json (exporter: tools/golden/ground/vehicleguns.mjs).
//! The ground host's stub world 'interior' (its input from ground.json), a stub war of three spheres, the dice =
//! mulberry32(seed); the frames replayed in order (the guns and the rounds in flight carry over).

#[path = "common/groundworld.rs"]
mod groundworld;
use groundworld::*;

use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, f64_of, f64s};
use ngc_ground::root::ground::GroundWorld;
use ngc_ground::wheeled::vehicleguns::*;
use serde_json::{Value, json};
use std::cell::Cell;
use std::rc::Rc;

struct War<'a> {
    w: &'a mut Stub,
    targets: Vec<([f64; 4], Option<String>)>,
    calls: Vec<Value>,
}
impl GunWorld for War<'_> {
    type Hit = usize;
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        terrain(x, z)
    }
    fn deck_y(&mut self, x: f64, z: f64, _side: u8) -> f64 {
        GroundWorld::deck_y(self.w, x, z)
    }
    fn hit_test(&mut self, x: f64, y: f64, z: f64, _side: u8, rad: f64) -> Option<usize> {
        self.targets.iter().position(|(t, _)| {
            (x - t[0]) * (x - t[0]) + (y - t[1]) * (y - t[1]) + (z - t[2]) * (z - t[2]) < (t[3] + rad) * (t[3] + rad)
        })
    }
    fn damage(&mut self, hit: &usize, dmg: f64, side: u8) {
        self.calls.push(json!(["damage", hit, dmg, side]));
    }
    fn hit_name(&self, hit: &usize) -> String {
        self.targets[*hit].1.clone().unwrap_or_else(|| "unit".into())
    }
    fn impact(&mut self, x: f64, y: f64, z: f64, where_: &'static str) {
        self.calls.push(json!(["impact", x, y, z, where_]));
    }
}

#[test]
fn vehicleguns_golden() {
    let world = Golden::load("ground/ground.json");
    let (mut stub, gr, _) = build(&world.case("interior")["input"]);
    let g = Golden::load("ground/vehicleguns.json");
    let case = g.case("bursts");
    let targets = case["input"]["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| ([f64_of(&t[0]), f64_of(&t[1]), f64_of(&t[2]), f64_of(&t[3])], t[4].as_str().map(String::from)))
        .collect();
    let mut war = War { w: &mut stub, targets, calls: Vec::new() };
    let mut rounds = GunRounds::new();
    let mut guns = [MountedGun::new(M60), MountedGun::new(M2)];
    let mut m = Mulberry32::new(g.doc["seed"].as_u64().unwrap() as u32);
    let draws = Rc::new(Cell::new(0u64));
    let dc = draws.clone();
    let mut rnd = move || {
        dc.set(dc.get() + 1);
        m.next_f64()
    };
    let mut acc = Acc::new("vehicleguns.js: guns and rounds over 600 frames", Tol::DEFAULT);
    for (k, op) in case["ops"].as_array().unwrap().iter().enumerate() {
        let a = &op["args"];
        let dt = f64_of(&a["dt"]);
        let d0 = draws.get();
        let c0 = war.calls.len();
        let mut ns = Vec::new();
        let mut gs = Vec::new();
        for (gi, ga) in a["guns"].as_array().unwrap().iter().enumerate() {
            let gun = &mut guns[gi];
            let f = f64_of(&a["f"]) as i64;
            if f % 97 == 50 {
                let r = gun.reload();
                acc.eq(r, ga["pre"]["reload"].as_bool().unwrap(), || format!("#{k} reload"));
            }
            if ga["pre"]["resupply"].as_bool().unwrap() {
                gun.resupply();
            }
            let v3 = |v: &Value| {
                let v = f64s(v);
                [v[0], v[1], v[2]]
            };
            let n = gun.update(
                dt,
                ga["trigger"].as_bool().unwrap(),
                &v3(&ga["muz"]),
                &v3(&ga["dir"]),
                &v3(&ga["carrier"]),
                &mut rounds,
                &mut rnd,
            );
            ns.push(n);
            gs.push(json!([gun.belt, gun.boxes, gun.cd, gun.reload_t, gun.heat, gun.n, gun.flash]));
        }
        rounds.update(dt, &mut war, Some(&gr));
        let want = &op["out"];
        let last = rounds.log.back().map(|l| json!({ "x": l.x, "y": l.y, "z": l.z, "where": l.where_, "hit": l.hit }));
        let got = json!({ "n": ns, "guns": gs, "dice": draws.get() - d0, "count": rounds.rounds.len(),
            "rounds": if want["rounds"].is_null() { Value::Null } else {
                Value::Array(rounds.rounds.iter().map(|b| json!([b.x, b.y, b.z, b.vx, b.vy, b.vz, b.t, b.tracer])).collect()) },
            "hits": rounds.hits, "fired": rounds.fired, "calls": war.calls[c0..].to_vec(), "log": last });
        acc.json(&got, want, &format!("#{k}"));
    }
    assert!(acc.report());
}
