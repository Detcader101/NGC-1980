//! The countermeasures against the JS: native/golden/war/cm.json (tools/golden/war/cm.mjs). Scripts from resetCM()
//! replayed in order on one module state (as the JS's: the ids and the stats run on across resetCM): the whole state and
//! the dice cursor after every operation.
mod common;

use common::Acc;
use ngc_core::rng::Mulberry32;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::defence::cm::{Cm, FxEnv, chaff};
use ngc_war::dice::Counted;

fn ground(x: f64, z: f64) -> f64 {
    ngc_core::jsmath::max(0.0, 5.0 - (x - 10.0).abs() * 0.1) + z * 0.001
}

#[test]
fn scripts_replay() {
    let g = Golden::load("war/cm.json");
    let mut acc = Acc::new("cm (state after each operation)", Tol::EXACT);
    let mut ops_n = 0;
    let mut d = Counted::new(Mulberry32::new(19800009 + 1));
    // one module state for every script (seq and the stats run on across resetCM, as in the JS)
    let mut cm = Cm::new();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        cm.reset();
        let states = c["output"]["states"].as_array().unwrap();
        let ops = c["input"]["ops"].as_array().unwrap();
        for (k, (op, want)) in ops.iter().zip(states).enumerate() {
            let at = |w: &str| format!("{name} op {k} {} {w}", op["op"]);
            let a = || f64s(&op["a"]);
            match op["op"].as_str().unwrap() {
                "flare" => {
                    let a = a();
                    cm.drop_flare(a[0], a[1], a[2], a[3], a[4], a[5]);
                }
                "chaff" => {
                    let a = a();
                    cm.drop_chaff(a[0], a[1], a[2], a[3], a[4], a[5]);
                }
                "smoke" => {
                    let v = &op["a"];
                    let col = f64s(&v[4]);
                    cm.add_smoke(
                        v[0].as_f64().unwrap(),
                        v[1].as_f64().unwrap(),
                        v[2].as_f64().unwrap(),
                        v[3].as_f64().unwrap(),
                        [col[0], col[1], col[2]],
                    );
                }
                "step" => {
                    let fx = match op["fx"].as_str().unwrap() {
                        "none" => None,
                        "proxy" => Some(FxEnv { wind: Some((0.0, 0.0)) }),
                        _ => Some(FxEnv { wind: Some((1.7, -0.6)) }),
                    };
                    let gf: &dyn Fn(f64, f64) -> f64 = &ground;
                    let gr = if op["ground"].as_bool().unwrap() { Some(gf) } else { None };
                    cm.step(op["dt"].as_f64().unwrap(), fx, gr, &mut d);
                }
                "opacity" => {
                    let a = a();
                    acc.val(cm.smoke_opacity(a[0], a[1], a[2], a[3], a[4], a[5]), &op["r"][0], || at("opacity"));
                    acc.eq(cm.smoke_blocks(a[0], a[1], a[2], a[3], a[4], a[5]), op["r"][1].as_bool().unwrap(), || {
                        at("blocks")
                    });
                }
                "stop" => {
                    let a = a();
                    acc.val(cm.smoke_stop(a[0], a[1], a[2], a[3], a[4], a[5], a[6]), &op["r"], || at("stop"));
                }
                "chaffAt" => {
                    let a = a();
                    let age = op["age"].as_f64().unwrap_or(chaff::LIFE);
                    acc.eq(cm.chaff_at(a[0], a[1], a[2], age), op["r"].as_u64().map(|i| i as usize), || at("r"));
                }
                "rwrAdd" => {
                    let v = &op["a"];
                    cm.rwr_add(
                        v[0].as_str().unwrap(),
                        v[1].as_f64().unwrap(),
                        v[2].as_f64().unwrap(),
                        v[3].as_f64().unwrap(),
                        v[4].as_bool().unwrap(),
                        v[5].as_bool().unwrap(),
                    );
                }
                "rwrPublish" => {
                    let a = a();
                    cm.rwr_publish(a[0], a[1], a[2]);
                }
                "rwrBegin" => cm.rwr_begin(),
                o => panic!("{o}"),
            }
            ops_n += 1;
            compare(&mut acc, &cm, want, &at);
            acc.eq(d.calls, want["dice"].as_u64().unwrap(), || at("dice"));
        }
    }
    println!("cm: {} scripts, {ops_n} operations", g.cases().count());
    assert!(acc.report());
}

fn compare(acc: &mut Acc, cm: &Cm, w: &Value, at: &dyn Fn(&str) -> String) {
    let wf = w["flares"].as_array().unwrap();
    acc.eq(cm.flares.len(), wf.len(), || at("flares"));
    for (f, x) in cm.flares.iter().zip(wf) {
        acc.eq(f.id, x["id"].as_u64().unwrap(), || at("flare id"));
        for (v, k) in [(f.x, "x"), (f.y, "y"), (f.z, "z"), (f.vx, "vx"), (f.vy, "vy"), (f.vz, "vz"), (f.age, "age")] {
            acc.val(v, &x[k], || at(&format!("flare {k}")));
        }
    }
    let wc = w["chaff"].as_array().unwrap();
    acc.eq(cm.chaff.len(), wc.len(), || at("chaff"));
    for (c, x) in cm.chaff.iter().zip(wc) {
        acc.eq(c.id, x["id"].as_u64().unwrap(), || at("chaff id"));
        acc.eq(c.bloomed, x["bloomed"].as_bool().unwrap(), || at("chaff bloomed"));
        for (v, k) in
            [(c.x, "x"), (c.y, "y"), (c.z, "z"), (c.vx, "vx"), (c.vy, "vy"), (c.vz, "vz"), (c.age, "age"), (c.r, "r")]
        {
            acc.val(v, &x[k], || at(&format!("chaff {k}")));
        }
    }
    let ws = w["smoke"].as_array().unwrap();
    acc.eq(cm.smoke.len(), ws.len(), || at("smoke"));
    for (s, x) in cm.smoke.iter().zip(ws) {
        acc.eq(s.id, x["id"].as_u64().unwrap(), || at("smoke id"));
        acc.eq(s.src, x["src"].as_bool().unwrap(), || at("smoke src"));
        let keys: &[(f64, &str)] = if s.src {
            &[(s.x, "x"), (s.y, "y"), (s.z, "z"), (s.t, "t"), (s.next, "next"), (s.puff_acc, "puffAcc")]
        } else {
            &[(s.x, "x"), (s.y, "y"), (s.z, "z"), (s.r, "r"), (s.age, "age"), (s.dens, "dens")]
        };
        for &(v, k) in keys {
            acc.val(v, &x[k], || at(&format!("smoke {k}")));
        }
    }
    let st = &w["stats"];
    acc.eq(
        [cm.stats.flares, cm.stats.chaff, cm.stats.decoyed, cm.stats.jammed],
        [
            st["flares"].as_u64().unwrap(),
            st["chaff"].as_u64().unwrap(),
            st["decoyed"].as_u64().unwrap(),
            st["jammed"].as_u64().unwrap(),
        ],
        || at("stats"),
    );
    let r = &w["rwr"];
    acc.eq(cm.rwr.n, r["n"].as_u64().unwrap() as usize, || at("rwr n"));
    acc.eq(
        [cm.rwr.launch, cm.rwr.locked, cm.rwr.laser],
        [r["launch"].as_bool().unwrap(), r["locked"].as_bool().unwrap(), r["laser"].as_bool().unwrap()],
        || at("rwr flags"),
    );
    acc.val(cm.rwr.mode, &r["mode"], || at("rwr mode"));
    acc.val(cm.rwr.p, &r["p"], || at("rwr p"));
    acc.val(cm.rwr.t, &r["t"], || at("rwr t"));
    for (t, x) in cm.threats().iter().zip(r["threats"].as_array().unwrap()) {
        acc.eq(t.kind.as_str(), x["kind"].as_str().unwrap(), || at("threat kind"));
        acc.val(t.brg, &x["brg"], || at("threat brg"));
        acc.val(t.d, &x["d"], || at("threat d"));
        acc.val(t.lock, &x["lock"], || at("threat lock"));
        acc.eq([t.locked, t.firing], [x["locked"].as_bool().unwrap(), x["firing"].as_bool().unwrap()], || {
            at("threat flags")
        });
    }
}
