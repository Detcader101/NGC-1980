//! tools/infantrybench.mjs WEAPONS section: same sample sizes and acceptance thresholds.
use ngc_infantry::weapons::{self as w, ItemAllocator, SimpleInventory, Weapon};
use serde_json::{Value, json};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn make(
    key: &str,
    fit: Option<(&str, f64)>,
    seed: u32,
    alloc: &mut ItemAllocator,
    inv: &mut SimpleInventory,
) -> Weapon {
    let mut opts = json!({"seed":seed});
    if let Some((fit, rounds)) = fit {
        opts["mag"] = alloc.make_item(fit, Some(rounds), &json!({}));
    }
    Weapon::new(key, &opts, alloc, inv)
}
fn fire_for(w: &mut Weapon, secs: f64, inv: &mut SimpleInventory, trigger: bool, ctx: &Value) -> Vec<Value> {
    let mut out = vec![];
    let mut t = 0.0;
    let mut ctx = ctx.clone();
    ctx["canFire"] = true.into();
    while t < secs {
        for mut e in w.step(1.0 / 240.0, &json!({"trigger":trigger}), &ctx, inv).as_array().unwrap().clone() {
            if e["e"] == "shot" {
                e["t"] = t.into();
                out.push(e);
            }
        }
        t += 1.0 / 240.0;
    }
    out
}
fn finish(w: &mut Weapon, inv: &mut SimpleInventory) -> Vec<Value> {
    let mut out = vec![];
    while w.busy() {
        out.extend(w.step(1.0 / 60.0, &json!({}), &json!({}), inv).as_array().unwrap().clone());
    }
    out
}
#[test]
fn infantrybench_rates_reload_and_tracers() {
    let mut ids = ItemAllocator::default();
    let mut inv = SimpleInventory::default();
    let mut m16 = make("M16A1", Some(("M16-20", 20.0)), 5, &mut ids, &mut inv);
    m16.state["mode"] = 2.into();
    m16.malf_base = Some(0.0);
    let shots = fire_for(&mut m16, 3.0, &mut inv, true, &json!({}));
    let rpm = 60.0 * (shots.len() - 1) as f64 / (n(shots.last().unwrap(), "t") - n(&shots[0], "t"));
    assert!(rpm > 700.0 && rpm < 800.0);
    assert_eq!(m16.state["bolt"], "locked");
    assert!(m16.state["chamber"].is_null());
    let mut m60 = make("M60", Some(("M60-belt", 100.0)), 2, &mut ids, &mut inv);
    let shots = fire_for(&mut m60, 3.0, &mut inv, true, &json!({}));
    let rpm = 60.0 * (shots.len() - 1) as f64 / (n(shots.last().unwrap(), "t") - n(&shots[0], "t"));
    assert!(rpm > 520.0 && rpm < 580.0);
    let tracers = shots.iter().filter(|s| s["tracer"] == true).count() as f64;
    assert!(tracers >= (shots.len() as f64 / 5.0).floor() - 1.0 && tracers <= (shots.len() as f64 / 5.0).ceil() + 1.0);
    let mut m2 = make("M16A1", Some(("M16-20", 18.0)), 9, &mut ids, &mut inv);
    let mut count = 0;
    for _ in 0..5 {
        count += fire_for(&mut m2, 0.2, &mut inv, true, &json!({})).len();
        fire_for(&mut m2, 0.2, &mut inv, false, &json!({}));
    }
    assert_eq!(count, 5);
    let mut inv2 = SimpleInventory {
        items: vec![ids.make_item("M16-20", Some(18.0), &json!({})), ids.make_item("M16-20", Some(18.0), &json!({}))],
        ..Default::default()
    };
    let mut m3 = make("M16A1", Some(("M16-20", 18.0)), 4, &mut ids, &mut inv2);
    m3.state["mode"] = 1.into();
    for _ in 0..7 {
        fire_for(&mut m3, 0.1, &mut inv2, true, &json!({}));
        fire_for(&mut m3, 0.1, &mut inv2, false, &json!({}));
    }
    let partial = n(&m3.state["mag"], "rounds");
    m3.start("tactical", &json!({}), &mut inv2);
    finish(&mut m3, &mut inv2);
    assert!(
        inv2.items.iter().any(|it| n(it, "rounds") == partial)
            && n(&m3.state["mag"], "rounds") == 18.0
            && !m3.state["chamber"].is_null()
    );
    let mut m4 = make("M16A1", Some(("M16-20", 2.0)), 4, &mut ids, &mut inv2);
    m4.state["mode"] = 2.into();
    fire_for(&mut m4, 1.0, &mut inv2, true, &json!({}));
    m4.start("speed", &json!({}), &mut inv2);
    let evs = finish(&mut m4, &mut inv2);
    let drop = evs.iter().find(|e| e["e"] == "dropItem").unwrap();
    assert_eq!(n(&drop["item"], "rounds"), 0.0);
    assert!(!m4.state["chamber"].is_null() && m4.state["bolt"] == "fwd");
}
#[test]
fn infantrybench_barrel_schedules_and_cookoff() {
    let heat = |rpm: f64, secs: f64| {
        let mut inv = SimpleInventory::default();
        let mut b = make("M60", Some(("M60-belt", 100000.0)), 1, &mut ItemAllocator::default(), &mut inv);
        b.malf_base = Some(0.0);
        let dt = 1.0 / 120.0;
        let (mut acc, mut t) = (0.0, 0.0);
        while t < secs {
            acc += dt * rpm / 60.0;
            let trig = acc >= 1.0;
            if trig {
                acc -= 1.0;
            }
            b.step(dt, &json!({"trigger":trig}), &json!({"canFire":true}), &mut inv);
            if trig {
                b.state["cyc"] = 0.into();
            }
            b.state["trig"] = false.into();
            t += dt;
        }
        n(&b.state["barrel"], "temp")
    };
    let h1 = heat(550.0, 60.0);
    let h10 = heat(100.0, 600.0);
    let h2 = heat(200.0, 120.0);
    assert!(h1 > 430.0 && h1 < 560.0);
    assert!(h10 > 430.0 && h10 < 560.0);
    assert!(h2 > 250.0 && h2 < 560.0);
    let mut ids = ItemAllocator::default();
    let mut inv = SimpleInventory { items: vec![ids.make_item("M60-barrel", None, &json!({}))], ..Default::default() };
    let mut gun = make("M60", Some(("M60-belt", 100.0)), 3, &mut ids, &mut inv);
    gun.state["barrel"]["temp"] = 520.into();
    gun.start("barrel", &json!({}), &mut inv);
    finish(&mut gun, &mut inv);
    let old = inv.items.iter().find(|it| it["fit"] == "M60-barrel").unwrap();
    assert!(n(&gun.state["barrel"], "temp") < 40.0 && n(old, "temp") > 400.0);
    let mut c = make("M16A1", Some(("M16-20", 100000.0)), 1, &mut ids, &mut inv);
    c.malf_base = Some(0.0);
    c.state["mode"] = 2.into();
    let mut t = 0.0;
    let mut n150 = None;
    let dt = 1.0 / 240.0;
    for _ in 0..8 {
        if t >= 200.0 {
            break;
        }
        for _ in 0..384 {
            c.step(dt, &json!({"trigger":true}), &json!({"canFire":true}), &mut inv);
            t += dt;
        }
        for _ in 0..2880 {
            c.step(dt, &json!({"trigger":false}), &json!({"canFire":true}), &mut inv);
            t += dt;
        }
        if n(&c.state, "roundsFired") >= 150.0 && n150.is_none() {
            n150 = Some(n(&c.state["barrel"], "temp"));
        }
    }
    assert!(n150.unwrap() > n(w::definition("M16A1"), "cookoff") * 0.9);
}
#[test]
fn infantrybench_stoppage_populations_and_sports() {
    let mrbs = |fouling: f64, dirt: f64, full: bool| {
        let mut inv = SimpleInventory::default();
        let mut gun = make("M16A1", Some(("M16-20", 1e9)), 11, &mut ItemAllocator::default(), &mut inv);
        gun.state["fouling"] = fouling.into();
        gun.state["mode"] = 2.into();
        gun.state["magLoadedFull"] = full.into();
        let mut stops = 0;
        for i in 0..20000 {
            gun.step(0.09, &json!({"trigger":true}), &json!({"canFire":true,"dirt":dirt}), &mut inv);
            if !gun.state["malf"].is_null() || gun.state["bolt"] == "oob" || gun.state["chamber"]["state"] == "dud" {
                stops += 1;
                gun.state["malf"] = Value::Null;
                gun.state["bolt"] = "fwd".into();
                gun.state["chamber"] = json!({"round":"M193","state":"live"});
            }
            if i % 20 == 0 {
                gun.state["fouling"] = fouling.into();
            }
            gun.state["barrel"]["temp"] = 21.into();
            gun.step(0.01, &json!({"trigger":false}), &json!({"canFire":true}), &mut inv);
        }
        20000.0 / f64::from(stops.max(1))
    };
    let clean = mrbs(0.0, 0.0, false);
    let full = mrbs(0.0, 0.0, true);
    let foul = mrbs(2000.0, 0.0, false);
    let sand = mrbs(0.0, 0.6, false);
    assert!(clean > 1500.0 && clean < 4000.0);
    assert!(full < clean * 0.8);
    assert!(foul < clean / 2.0 && sand < clean / 2.0);
    for malf in ["feed", "dud", "oob", "stovepipe", "extract"] {
        let mut inv = SimpleInventory::default();
        let mut gun = make("M16A1", Some(("M16-20", 10.0)), 21, &mut ItemAllocator::default(), &mut inv);
        gun.state["malf"] = malf.into();
        match malf {
            "feed" => gun.state["chamber"] = Value::Null,
            "dud" => gun.state["chamber"]["state"] = "dud".into(),
            "oob" => gun.state["bolt"] = "oob".into(),
            _ => gun.state["chamber"] = json!({"round":"M193","state":"spent"}),
        };
        gun.start("ia", &json!({}), &mut inv);
        finish(&mut gun, &mut inv);
        if malf == "extract" {
            assert!(!gun.state["malf"].is_null());
        } else {
            assert!(
                gun.state["malf"].is_null() && gun.state["chamber"]["state"] == "live" && gun.state["bolt"] == "fwd"
            );
        }
    }
}
#[test]
fn infantrybench_single_shot_law_sequence_and_free_recoil() {
    let mut ids = ItemAllocator::default();
    let mut inv = SimpleInventory::default();
    let mut gl = make("M203", None, 2, &mut ids, &mut inv);
    gl.state["mode"] = 1.into();
    let g1 = fire_for(&mut gl, 0.3, &mut inv, true, &json!({})).len();
    fire_for(&mut gl, 0.2, &mut inv, false, &json!({}));
    let g2 = fire_for(&mut gl, 0.3, &mut inv, true, &json!({})).len();
    assert_eq!((g1, g2), (1, 0));
    let mut law = make("M72A2", None, 2, &mut ids, &mut inv);
    let l0 = fire_for(&mut law, 0.2, &mut inv, true, &json!({})).len();
    law.start("extend", &json!({}), &mut inv);
    finish(&mut law, &mut inv);
    let l1 = fire_for(&mut law, 0.2, &mut inv, true, &json!({})).len();
    law.start("arm", &json!({}), &mut inv);
    finish(&mut law, &mut inv);
    fire_for(&mut law, 0.2, &mut inv, false, &json!({}));
    let l2 = fire_for(&mut law, 0.2, &mut inv, true, &json!({})).len();
    assert_eq!((l0, l1, l2), (0, 0, 1));
    assert_eq!(law.state["law"], "spent");
    for (key, mass, lo, hi) in [("M16A1", 3.2, 4.0, 6.5), ("M60", 10.8, 5.0, 9.0), ("M1911A1", 1.2, 5.0, 8.5)] {
        let recoil = w::free_recoil(w::definition(key), Some(mass));
        assert!(n(&recoil, "E") > lo && n(&recoil, "E") < hi);
    }
}
