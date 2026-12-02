//! armorgunnery.js against the JS: native/golden/ground/armorgunnery.json (exporter: tools/golden/ground/armorgunnery.mjs).
//! The stub world and war written out as the exporter writes them, the dice = mulberry32(seed), the frames replayed in
//! order (the rounds in flight, the targets' health and the stats carry over).

use ngc_core::jsmath;
use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, f64_of, f64s};
use ngc_ground::armor::armorgunnery::*;
use ngc_ground::armor::ballistics::Round;
use serde_json::{Value, json};
use std::cell::Cell;
use std::rc::Rc;

fn island_h(x: f64, z: f64) -> f64 {
    let r = jsmath::hypot2(x, z);
    26.0 * jsmath::max(-0.6, 1.0 - (r / 300.0) * (r / 300.0)) + 2.0 * jsmath::sin(x * 0.02) * jsmath::cos(z * 0.017)
}

struct Tgt {
    name: String,
    ship: bool,
    p: [f64; 3],
    r: f64,
    hp: f64,
    dead: bool,
    sinking: bool,
}
struct World {
    t: Vec<Tgt>,
    calls: Vec<Value>,
    tr: (u64, u64, f64),
}
impl GunneryWorld for World {
    type Hit = usize;
    fn hit_test(&mut self, x: f64, y: f64, z: f64, _side: u8, rad: f64) -> Option<usize> {
        self.t.iter().position(|t| {
            !t.dead
                && (x - t.p[0]) * (x - t.p[0]) + (y - t.p[1]) * (y - t.p[1]) + (z - t.p[2]) * (z - t.p[2])
                    < (t.r + rad) * (t.r + rad)
        })
    }
    fn hit_dead(&self, t: &usize) -> (bool, bool) {
        (self.t[*t].dead, self.t[*t].sinking)
    }
    fn damage(&mut self, t: &usize, d: f64, side: u8) {
        self.calls.push(json!(["damage", t, d, side]));
        let g = &mut self.t[*t];
        g.hp -= d;
        if g.hp <= 0.0 {
            if g.ship {
                g.sinking = true;
            } else {
                g.dead = true;
            }
        }
    }
    fn hit_name(&self, t: &usize) -> String {
        self.t[*t].name.clone()
    }
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, d: f64, side: u8) {
        self.calls.push(json!(["blast", x, y, z, r, d, side]));
    }
    fn ground(&mut self, x: f64, z: f64) -> f64 {
        jsmath::max(island_h(x, z), 0.0)
    }
    fn solid(&mut self, x: f64, y: f64, z: f64) -> bool {
        let (hx0, hz0, yaw, hx, hz, top) = (-40.0, 120.0, 0.3, 4.0, 3.0, island_h(-40.0, 120.0) + 6.0);
        let c = jsmath::cos(yaw);
        let s = jsmath::sin(yaw);
        let dx = x - hx0;
        let dz = z - hz0;
        y < top && (dx * c - dz * s).abs() < hx && (dx * s + dz * c).abs() < hz
    }
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        island_h(x, z) < 0.0
    }
    fn on_hit(&mut self, t: &usize, r: &Round) {
        self.calls.push(json!(["onHit", t, r.id]));
    }
    fn on_miss(&mut self, r: &Round, over: bool) {
        self.calls.push(json!(["onMiss", r.id, over]));
    }
    fn tracer(&mut self, x: f64, y: f64, z: f64, big: bool) {
        self.tr.0 += 1;
        self.tr.1 += u64::from(big);
        self.tr.2 += x + y + z;
    }
    fn impact(&mut self, x: f64, y: f64, z: f64, w: &'static str) {
        self.calls.push(json!(["impact", x, y, z, w]));
    }
    fn splash(&mut self, x: f64, z: f64) {
        self.calls.push(json!(["splash", x, z]));
    }
    fn spark(&mut self, p: [f64; 3], v: [f64; 3], life: f64) {
        self.calls.push(json!(["spark", p[0], p[1], p[2], v[0], v[1], v[2], life]));
    }
    fn explode(&mut self, x: f64, y: f64, z: f64, s: f64) {
        self.calls.push(json!(["explode", x, y, z, s]));
    }
    fn ear(&mut self) -> Option<[f64; 3]> {
        Some([0.0, 30.0, 0.0])
    }
    fn audio_impact(&mut self, big: bool, d: f64) {
        self.calls.push(json!(["audio", big, d]));
    }
}

#[test]
fn armorgunnery_golden() {
    let g = Golden::load("ground/armorgunnery.json");
    let case = g.case("range");
    let t = |name: &str, ship: bool, x: f64, y: f64, z: f64, r: f64, hp: f64| Tgt {
        name: name.into(),
        ship,
        p: [x, y, z],
        r,
        hp,
        dead: false,
        sinking: false,
    };
    let mut w = World {
        t: vec![
            t("wasp", false, 120.0, island_h(120.0, 40.0) + 1.5, 40.0, 2.0, 12.0),
            t("strider", false, -80.0, island_h(-80.0, -60.0) + 3.0, -60.0, 2.5, 30.0),
            t("ship gun", true, 0.0, 4.0, 420.0, 6.0, 25.0),
            t("?", false, 60.0, island_h(60.0, -120.0) + 2.0, -120.0, 1.5, 2.0),
        ],
        calls: Vec::new(),
        tr: (0, 0, 0.0),
    };
    let mut gn = Gunnery::new();
    let mut m = Mulberry32::new(g.doc["seed"].as_u64().unwrap() as u32);
    let draws = Rc::new(Cell::new(0u64));
    let dc = draws.clone();
    let mut rnd = move || {
        dc.set(dc.get() + 1);
        m.next_f64()
    };
    let mut acc = Acc::new("armorgunnery.js: rounds, hits, effects over 500 frames", Tol::DEFAULT);
    for (k, op) in case["ops"].as_array().unwrap().iter().enumerate() {
        let a = &op["args"];
        let d0 = draws.get();
        let c0 = w.calls.len();
        w.tr = (0, 0, 0.0);
        for f in a["fired"].as_array().unwrap() {
            let e = &f["e"];
            let v3 = |v: &Value| {
                let v = f64s(v);
                [v[0], v[1], v[2]]
            };
            let ev = ShotEv {
                weapon: e["weapon"].as_str().unwrap().into(),
                round: e["round"].as_str().unwrap().into(),
                p: v3(&e["p"]),
                dir: v3(&e["dir"]),
                vel: e.get("vel").map(v3),
                aim_r: e.get("aimR").map(f64_of),
                tracer: e["tracer"].as_bool().unwrap_or(false),
            };
            gn.fire(&ev, f["side"].as_u64().unwrap() as u8, &mut rnd);
        }
        gn.update(f64_of(&a["dt"]), &mut w, &mut rnd);
        let st = &gn.stats;
        let got = json!({ "dice": draws.get() - d0,
            "shots": gn.shots.iter().map(|s| json!([s.s.p[0], s.s.p[1], s.s.p[2], s.s.v[0], s.s.v[1], s.s.v[2], s.s.t, s.tracer, s.big, s.aim_r])).collect::<Vec<_>>(),
            "calls": w.calls[c0..].to_vec(), "tracers": [w.tr.0, w.tr.1, w.tr.2],
            "stats": { "shots": st.shots, "hits": st.hits, "kills": st.kills, "last": st.last } });
        let mut want = op["out"].clone();
        if want["stats"].get("last").is_none() {
            want["stats"]["last"] = Value::Null;
        }
        acc.json(&got, &want, &format!("#{k}"));
    }
    assert!(acc.report());
}
