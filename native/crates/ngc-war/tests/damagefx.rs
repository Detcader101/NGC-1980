//! The units' visible damage against the JS: native/golden/war/damagefx.json (tools/golden/war/damagefx.mjs): every
//! emit / stop of a script in order on one emitter set; the dice each call draws (how many follow from their values),
//! the particle count after and (seventh pass) the particles each call spawns into the effects' pools (`ngc_fx::Fx`:
//! the JS's `fx.add.spawn` / `fx.mix.spawn` arguments, as the pools keep them).
mod common;

use common::Acc;
use common::runaway::{a3, f};
use ngc_fx::{Fx, Pool};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::damagefx::{DamageFx, Kind};
use ngc_war::dice::Dice;

struct Draws(Vec<f64>, usize);
impl Dice for Draws {
    fn random(&mut self) -> f64 {
        let v = *self.0.get(self.1).expect("a die the JS did not draw");
        self.1 += 1;
        v
    }
}

/// A pool's slot `i` as `spawn(x, y, z, vx, vy, vz, life, s0, s1, r, g, b, a, grav, drag, wind, heat, hd)` left it.
fn slot(p: &Pool, i: usize) -> Vec<f32> {
    let (i3, j) = (i * 3, i);
    vec![
        p.p[i3],
        p.p[i3 + 1],
        p.p[i3 + 2],
        p.v[i3],
        p.v[i3 + 1],
        p.v[i3 + 2],
        p.life[j],
        p.s0[j],
        p.s1[j],
        p.rgb[i3],
        p.rgb[i3 + 1],
        p.rgb[i3 + 2],
        p.a[j],
        p.grav[j],
        p.drag[j],
        p.wind[j],
        p.heat[j],
        p.hd[j],
    ]
}
/// The JS's arguments as the pool's Float32Arrays keep them (absent ones: the JS defaults, 0).
fn args(s: &Value) -> Vec<f32> {
    let a = s.as_array().unwrap();
    (1..19).map(|k| a.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32).collect()
}

#[test]
fn damagefx_matches() {
    let g = Golden::load("war/damagefx.json");
    let mut acc = Acc::new("damagefx emit / stop scripts", Tol::EXACT);
    let (mut n, mut spawned) = (0, 0);
    for c in g.cases() {
        let ear = if c["input"]["ear"].is_null() { None } else { Some(a3(&c["input"]["ear"])) };
        let mut v = DamageFx::new(f(&c["input"]["scale"]));
        // (the program's effects: none where the JS's was SIM MODE's proxy)
        let mut fx = if c["name"] == "proxy" { None } else { Some(Fx::new(true, false)) };
        for (i, s) in c["output"]["steps"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let at = format!("{} step {i}", c["name"]);
            let id = s["id"].as_str().unwrap();
            if s["op"] == "stop" {
                v.stop(id);
            } else {
                let mut d = Draws(f64s(&s["draws"]), 0);
                let vel = if s["vel"].is_null() { None } else { Some(a3(&s["vel"])) };
                let n0 = fx.as_ref().map(|x| (x.add.n, x.mix.n));
                v.emit(
                    id,
                    a3(&s["at"]),
                    Kind::parse(s["kind"].as_str().unwrap()),
                    f(&s["k"]),
                    f(&s["dt"]),
                    vel,
                    ear,
                    fx.as_mut(),
                    &mut d,
                );
                acc.eq(d.1, d.0.len(), || format!("{at}: dice drawn"));
                if let (Some(x), Some((a0, m0))) = (fx.as_ref(), n0) {
                    let want = s["spawns"].as_array().unwrap();
                    let (mut ka, mut km) = (a0, m0);
                    for (j, sp) in want.iter().enumerate() {
                        let got = if sp[0] == "add" {
                            ka += 1;
                            slot(&x.add, ka - 1)
                        } else {
                            km += 1;
                            slot(&x.mix, km - 1)
                        };
                        acc.eq(got, args(sp), || format!("{at}: spawn {j} ({})", sp[0]));
                        spawned += 1;
                    }
                    acc.eq((x.add.n, x.mix.n), (ka, km), || format!("{at}: particles spawned"));
                }
            }
            acc.num(v.count, f(&s["count"]), || format!("{at} count"));
        }
    }
    println!("damagefx: {n} calls, {spawned} particles spawned into the pools and compared");
    assert!(acc.report());
}
