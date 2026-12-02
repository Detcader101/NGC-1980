//! tools/medinvbench.mjs medical assertions; source thresholds and seeded sample sizes retained.
use ngc_infantry::{
    inventory::Inventory,
    items,
    medical::{self as m, Medical},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn new(seed: u32) -> Medical {
    Medical::new(&json!({}), seed)
}
fn bleed(m: &mut Medical, r: &str, z: &str, t: &str, rate: f64, ctl: &str) {
    m.add_bleed(r, z, t, rate, ctl, "bench");
}
fn run(m: &mut Medical, secs: f64, dt: f64, ctx: Value) -> BTreeMap<String, f64> {
    let mut marks = BTreeMap::new();
    let mut t = 0.0;
    while t < secs {
        m.update(dt, &ctx);
        let cls = format!("c{}", m.cls());
        if !marks.contains_key(&cls) || marks[&cls] == 0.0 {
            marks.insert(cls, t);
        }
        if m.state["unconscious"] == true {
            marks.entry("unc".into()).or_insert(t);
        }
        if m.state["dead"] == true {
            marks.insert("dead".into(), t);
            break;
        }
        t += dt;
    }
    marks.insert("end".into(), t);
    marks
}
fn treat(m: &mut Medical, id: &str, r: Option<&str>, by: Value) -> Value {
    let mut inv = Inventory::default();
    let it = inv.new_item(id, &json!({}));
    m.start_treatment(&json!({"item":inv.snapshot(it),"region":r,"by":by}))
}
fn own() -> Value {
    json!({"self":true,"skill":"rifleman"})
}
fn buddy() -> Value {
    json!({"self":false,"skill":"rifleman"})
}
fn doc() -> Value {
    json!({"self":false,"skill":"corpsman"})
}
#[test]
fn medinv_haemorrhage_and_vitals() {
    assert_eq!(n(&new(1).state, "V0"), 5250.0);
    for (r, z, rate, ctl, c3, death) in [
        ("legL", "thigh", 500.0, "tq", [120.0, 300.0], [180.0, 600.0]),
        ("head", "neck", 800.0, "junctional", [60.0, 200.0], [90.0, 300.0]),
        ("armL", "upperArm", 250.0, "tq", [240.0, 720.0], [400.0, 1500.0]),
    ] {
        let mut m = new(1);
        bleed(&mut m, r, z, "arterial", rate, ctl);
        let marks = run(&mut m, 3600.0, 0.5, json!({}));
        assert!(marks["c3"] >= c3[0] && marks["c3"] <= c3[1]);
        assert!(marks.contains_key("unc") && (!marks.contains_key("dead") || marks["unc"] < marks["dead"]));
        assert!(marks["dead"] >= death[0] && marks["dead"] <= death[1]);
    }
    let mut m = new(1);
    bleed(&mut m, "legL", "thigh", "heavy", 120.0, "tq");
    let marks = run(&mut m, 7200.0, 0.5, json!({}));
    assert!(marks["c3"] >= 600.0 && marks["c3"] <= 1800.0);
    assert!(!marks.contains_key("dead") || marks["dead"] > 1200.0);
    let mut m = new(1);
    bleed(&mut m, "armL", "forearm", "light", 15.0, "tq");
    let marks = run(&mut m, 1800.0, 0.5, json!({}));
    assert!(!marks.contains_key("c2"));
    assert_eq!(m.state["bleeds"][0]["stopped"], true);
    let mut m = new(1);
    bleed(&mut m, "thorax", "chest", "arterial", 700.0, "internal");
    let marks = run(&mut m, 3600.0, 0.5, json!({}));
    assert!(marks["dead"] > 0.0 && marks["dead"] < 300.0);
    for (lf, hr, sbp, rr) in [
        (0.08, [60.0, 100.0], [110.0, 140.0], [14.0, 20.0]),
        (0.22, [100.0, 120.0], [105.0, 140.0], [20.0, 30.0]),
        (0.35, [120.0, 140.0], [70.0, 105.0], [30.0, 40.0]),
        (0.44, [140.0, 200.0], [40.0, 85.0], [35.0, 50.0]),
    ] {
        let mut m = new(1);
        m.state["vol"] = (5250.0 * (1.0 - lf)).into();
        m.state["rbc"] = (n(&m.state, "vol") * 0.44).into();
        let v = m.vitals();
        for (k, bounds) in [("hr", hr), ("sbp", sbp), ("rr", rr)] {
            assert!(n(&v, k) >= bounds[0] && n(&v, k) <= bounds[1], "{lf}: {k}: {v}");
        }
    }
}
#[test]
fn medinv_tourniquets() {
    for (steps, lo, hi) in [
        (vec![("tq_cat", true)], 0.95, 1.0),
        (vec![("tq_strap", true)], 0.15, 0.5),
        (vec![("tq_strap", false), ("tq_strap", false)], 0.45, 0.8),
        (vec![("cravat", true)], 0.45, 0.8),
        (vec![("cravat", true), ("tightenTQ", true)], 0.7, 0.95),
    ] {
        let mut alive = 0;
        for i in 0..300 {
            let mut m = new(300 + i);
            bleed(&mut m, "legL", "thigh", "arterial", 500.0, "tq");
            run(&mut m, 15.0, 0.5, json!({}));
            for (id, self_aid) in &steps {
                let by = if *self_aid { own() } else { buddy() };
                if *id == "tightenTQ" {
                    m.start_treatment(&json!({"item":id,"region":"legL","by":by}));
                } else {
                    treat(&mut m, id, Some("legL"), by);
                }
                run(&mut m, 125.0, 0.5, json!({}));
            }
            run(&mut m, 1800.0, 0.5, json!({}));
            if m.state["dead"] != true {
                alive += 1;
            }
        }
        let f = alive as f64 / 300.0;
        assert!(f >= lo && f <= hi, "{steps:?}: {f}");
    }
    let mut ok = 0;
    for i in 0..300 {
        let mut m = new(i);
        bleed(&mut m, "armL", "upperArm", "arterial", 250.0, "tq");
        treat(&mut m, "tq_strap", Some("armL"), buddy());
        run(&mut m, 40.0, 0.5, json!({}));
        if m.bleed_rate() < 20.0 {
            ok += 1;
        }
    }
    assert!(ok as f64 / 300.0 > 0.8);
    let mut m = new(1);
    let t = n(&treat(&mut m, "tq_cat", Some("legL"), own()), "time");
    let mut m2 = new(1);
    let t2 = n(&treat(&mut m2, "tq_strap", Some("armL"), own()), "time");
    assert!(t >= 15.0 && t <= 40.0);
    assert!(t2 >= 90.0);
    let mut m = new(1);
    treat(&mut m, "tq_cat", Some("legR"), buddy());
    let (mut isch, mut lost) = (None, None);
    let mut t = 0.0;
    while t < 7.0 * 3600.0 {
        m.update(5.0, &json!({}));
        for e in m.state["events"].as_array().unwrap() {
            if e["type"] == "tqIschaemia" && isch.is_none() {
                isch = Some(t);
            }
            if e["type"] == "limbLost" {
                lost = Some(t);
            }
        }
        if m.state["dead"] == true {
            break;
        }
        t += 5.0;
    }
    assert!((isch.unwrap() - 7200.0_f64).abs() < 60.0);
    assert!((lost.unwrap() - 21600.0_f64).abs() < 60.0);
    let mut m = new(1);
    bleed(&mut m, "legL", "thigh", "arterial", 500.0, "tq");
    treat(&mut m, "cravat", Some("legL"), buddy());
    run(&mut m, 50.0, 0.5, json!({}));
    m.state["regions"]["legL"]["tq"][0]["occl"] = 0.98.into();
    let f0 = m.bleed_rate();
    run(&mut m, 1800.0, 0.5, json!({"moving":true}));
    assert!(m.bleed_rate() > f0 * 1.3);
}
#[test]
fn medinv_treatments() {
    let mut m = new(1);
    bleed(&mut m, "armR", "forearm", "light", 20.0, "tq");
    treat(&mut m, "dressing_field", Some("armR"), own());
    run(&mut m, 60.0, 0.5, json!({}));
    assert_eq!(m.state["bleeds"][0]["stopped"], true);
    let mut m = new(1);
    bleed(&mut m, "legR", "shin", "heavy", 100.0, "tq");
    let o = treat(&mut m, "dressing_field", Some("legR"), json!({"self":false}));
    run(&mut m, n(&o, "time") + 1.0, 0.5, json!({}));
    assert!((n(&m.state["bleeds"][0], "ctrl") - 0.3).abs() < 1e-6);
    let mut ok = 0;
    for i in 0..400 {
        let mut m = new(i + 1);
        bleed(&mut m, "stomach", "pelvis", "arterial", 600.0, "junctional");
        let o = treat(&mut m, "quikclot", Some("stomach"), json!({"self":false}));
        run(&mut m, n(&o, "time") + 1.0, 1.0, json!({}));
        if m.state["bleeds"][0]["stopped"] == true {
            ok += 1;
        }
    }
    assert!(ok as f64 / 400.0 > 0.84 && (ok as f64 / 400.0) < 0.96);
    let mut m = new(1);
    bleed(&mut m, "stomach", "pelvis", "arterial", 600.0, "junctional");
    assert_eq!(m.treat_options(&json!("tq_cat"), Some("stomach"), None)["ok"], false);
    let mut m = new(1);
    bleed(&mut m, "thorax", "chest", "heavy", 120.0, "internal");
    assert_eq!(m.treat_options(&json!("dressing_field"), Some("thorax"), None)["ok"], false);
    assert_eq!(m.treat_options(&json!("quikclot"), Some("thorax"), None)["ok"], false);
    let mut m = new(1);
    m.damage("legL", 40.0, &json!({}));
    m.state["adrenaline"] = 0.into();
    run(&mut m, 20.0, 0.5, json!({}));
    let p0 = m.pain();
    treat(&mut m, "morphine", None, own());
    run(&mut m, 600.0, 0.5, json!({}));
    assert!(m.pain() < p0 * 0.5);
    assert_eq!(m.opioid_sed(), 0.0);
    let mut m = new(1);
    for _ in 0..2 {
        treat(&mut m, "morphine", None, own());
        run(&mut m, 12.0, 0.5, json!({}));
    }
    run(&mut m, 900.0, 0.5, json!({}));
    assert!(m.state["dead"] != true && m.opioid_sed() > 0.05 && m.state["unconscious"] != true);
    let mut m = new(1);
    m.state["vol"] = (5250.0 * 0.66).into();
    m.state["rbc"] = (n(&m.state, "vol") * 0.44).into();
    for _ in 0..4 {
        treat(&mut m, "morphine", None, json!({"self":false}));
        run(&mut m, 10.0, 0.5, json!({}));
    }
    run(&mut m, 1800.0, 0.5, json!({}));
    assert_eq!(m.state["dead"], true);
    let mut m = new(1);
    m.state["vol"] = (5250.0 * 0.7).into();
    m.state["rbc"] = (n(&m.state, "vol") * 0.44).into();
    let v0 = n(&m.state, "vol");
    assert_eq!(m.treat_options(&json!("iv_lr"), Some("armL"), Some(&buddy()))["reason"], "CORPSMAN ONLY");
    m.state["waterDef"] = 9999.into();
    treat(&mut m, "iv_lr", Some("armL"), doc());
    run(&mut m, 996.0, 0.5, json!({}));
    run(&mut m, 3600.0, 0.5, json!({}));
    let kept = n(&m.state, "vol") - v0;
    assert!(kept > 280.0 && kept < 480.0);
    assert!(m.hct() < 0.42);
    let mk = || {
        let mut m = new(1);
        m.state["vol"] = (5250.0 * 0.72).into();
        m.state["rbc"] = (n(&m.state, "vol") * 0.44).into();
        bleed(&mut m, "stomach", "abdomen", "heavy", 120.0, "internal");
        m
    };
    let mut a = mk();
    let mut b = mk();
    treat(&mut b, "iv_lr", Some("armL"), doc());
    run(&mut a, 720.0, 0.5, json!({}));
    run(&mut b, 720.0, 0.5, json!({}));
    assert!(b.bleed_rate() > a.bleed_rate() * 1.1);
    let chest = || {
        let mut m = new(1);
        m.state["ptx"] = json!({"open":true,"sev":0.45,"sealed":false,"vented":false,"tension":0,"decompressed":0});
        m
    };
    let mut m = chest();
    treat(&mut m, "dressing_field", Some("thorax"), own());
    let marks = run(&mut m, 3600.0, 1.0, json!({}));
    assert!(m.state["dead"] == true && marks["dead"] > 600.0 && marks["dead"] < 3000.0);
    let mut m = chest();
    treat(&mut m, "dressing_field", Some("thorax"), own());
    run(&mut m, 900.0, 1.0, json!({}));
    treat(&mut m, "needle_14g", Some("thorax"), doc());
    run(&mut m, 3600.0, 1.0, json!({}));
    assert_ne!(m.state["dead"], true);
    let mut m = chest();
    treat(&mut m, "chest_seal", Some("thorax"), own());
    run(&mut m, 3600.0, 1.0, json!({}));
    assert!(m.state["dead"] != true && n(&m.state["ptx"], "tension") < 0.05);
    let mut m = new(1);
    m.state["regions"]["legL"]["fracture"] = "FEMUR".into();
    let a = n(&m.mods(), "speedMul");
    treat(&mut m, "splint_wire", Some("legL"), json!({"self":false}));
    run(&mut m, 61.0, 0.5, json!({}));
    assert!(n(&m.mods(), "speedMul") > a + 0.1 && m.mods()["sprint"] == false);
    let mut m = new(1);
    bleed(&mut m, "legL", "thigh", "arterial", 500.0, "tq");
    m.state["regions"]["armR"]["hp"] = 0.into();
    m.state["regions"]["legL"]["fracture"] = "FEMUR".into();
    treat(&mut m, "rw_mender", None, own());
    run(&mut m, 70.0, 0.5, json!({}));
    assert!(
        m.bleed_rate() < 1.0
            && n(&m.state["regions"]["armR"], "hp") > 50.0
            && m.state["regions"]["legL"]["fracture"].is_null()
    );
}
#[test]
fn medinv_quick_slot_and_buddy_checks() {
    let mut inv = Inventory::default();
    let s = inv.loadout("rifleman");
    let dr = inv.find(s, |_, _, d| d["id"] == "dressing_field").unwrap();
    inv.bind_quick(s, 4, Some(dr));
    let mut med = new(1);
    bleed(&mut med, "armL", "forearm", "light", 20.0, "tq");
    let item = inv.snapshot(inv.quick(s, 4).unwrap());
    let tgt = med.auto_target(&item, None);
    med.start_treatment(&json!({"item":item,"region":tgt}));
    for _ in 0..120 {
        med.update_with_inventory(0.5, &json!({}), &mut inv);
    }
    inv.prune(s);
    assert_eq!(tgt.as_deref(), Some("armL"));
    assert!(inv.find(s, |o, _, _| o == dr).is_none());
    let speed = m::drag_speed(&new(1).mods(), 95.0, 25.0);
    assert!(speed >= 0.6 && speed <= 1.1);
}
fn armour(ids: &[&str]) -> Vec<Value> {
    let mut inv = Inventory::default();
    ids.iter()
        .map(|id| {
            let it = inv.new_item(id, &json!({}));
            inv.snapshot(it)
        })
        .collect()
}
fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    xs[xs.len() >> 1]
}
fn hp_stats(h: &Value, samples: u32, ids: &[&str]) -> (f64, f64) {
    let mut hp = vec![];
    let mut dead = 0;
    for i in 0..samples {
        let mut m = new(1000 + i);
        let r = m.hit(h, &mut armour(ids));
        hp.push(n(&r, "hp"));
        run(&mut m, 600.0, 1.0, json!({}));
        if m.state["dead"] == true {
            dead += 1;
        }
    }
    (median(hp), dead as f64 / samples as f64)
}
fn stop_rate(h: &Value, ids: &[&str]) -> f64 {
    let (mut s, mut cov) = (0, 0);
    for i in 0..1000 {
        let mut m = new(7 + i);
        let r = m.hit(h, &mut armour(ids));
        if r["layers"].as_array().unwrap().iter().any(|l| l["covered"] == true) {
            cov += 1;
            if r["penetrated"] == false {
                s += 1;
            }
        }
    }
    if cov > 0 { s as f64 / cov as f64 } else { 0.0 }
}
#[test]
fn medinv_damage_armour_and_fragments() {
    let mut rng = ngc_core::rng::Mulberry32::new(1);
    let a = m::normalise_hit(
        &json!({"kind":"bullet","round":"M193","velocity":900,"dmg":0.91,"dir":[0,0,1],"part":"neck","victimYaw":0}),
        &mut rng,
    );
    let mut rng = ngc_core::rng::Mulberry32::new(1);
    let b = m::normalise_hit(
        &json!({"kind":"bullet","round":"M193","velocity":900,"dmg":0.91,"dir":[0,0,1],"part":"thorax","victimYaw":std::f64::consts::PI}),
        &mut rng,
    );
    assert!(
        a["part"] == "head"
            && a["zone"] == "neck"
            && a["face"] == "front"
            && b["face"] == "back"
            && n(&a, "dmg") > 40.0
    );
    let mut rng = ngc_core::rng::Mulberry32::new(4);
    let frag = m::fragment_hits("M67", 5.0, &mut rng, false, None)
        .into_iter()
        .next()
        .unwrap_or(json!({"kind":"fragment","dmg":15,"pen":14}));
    let hits = [
        json!({"round":"M193","velocity":items::approx_velocity("M193",100.0,None)}),
        json!({"round":"M193","velocity":items::approx_velocity("M193",400.0,None)}),
        json!({"round":"M80","velocity":items::approx_velocity("M80",100.0,None)}),
        json!({"round":"M1911","velocity":items::approx_velocity("M1911",10.0,None)}),
        frag,
    ];
    let mut results = vec![];
    for mut h in hits {
        h["part"] = "thorax".into();
        h["zone"] = "chest".into();
        let th = hp_stats(&h, 300, &[]);
        h["part"] = "legL".into();
        h["zone"] = "thigh".into();
        let lg = hp_stats(&h, 300, &[]);
        results.push((th, lg));
    }
    assert!(results[0].0.0 < 85.0);
    assert!(results[2].0.0 > results[1].0.0);
    assert!(results[3].0.0 < results[0].0.0);
    assert!(hp_stats(&json!({"round":"M193","velocity":900,"part":"head","zone":"cranium"}), 200, &[]).1 > 0.97);
    let frag = json!({"kind":"fragment","dmg":14,"pen":13,"part":"thorax","zone":"chest"});
    assert!(stop_rate(&frag, &["m69_vest"]) > 0.7);
    let rifle =
        json!({"round":"M193","velocity":items::approx_velocity("M193",100.0,None),"part":"thorax","zone":"chest"});
    assert!(stop_rate(&rifle, &["m69_vest"]) < 0.1);
    let pistol = json!({"round":"M1911","velocity":250,"part":"head","zone":"cranium"});
    let rate = stop_rate(&pistol, &["m1_helmet"]);
    assert!(rate > 0.2 && rate < 0.9);
    let mut m80 = json!({"round":"M80","velocity":items::approx_velocity("M80",50.0,None),"part":"thorax","zone":"chest","dir":{"x":0,"y":0,"z":-1}});
    assert!(stop_rate(&m80, &["plate_carrier_rw"]) > 0.6);
    m80["dir"] = json!({"x":-1,"y":0,"z":0});
    assert!(stop_rate(&m80, &["plate_carrier_rw"]) < 0.1);
    m80["dir"] = json!({"x":0,"y":0,"z":-1});
    assert!(stop_rate(&m80, &["rw_carapace"]) > 0.9);
    assert!(stop_rate(&json!({"round":"RWN","part":"thorax","zone":"chest"}), &["m69_vest"]) < 0.02);
    let mut pc = armour(&["plate_carrier_rw"]);
    let p0 = m::pen_probability(n(&items::catalogue()["ROUNDS"]["M80"], "pen"), 5.0, 1.0);
    for i in 0..25 {
        new(5 + i).hit(&json!({"round":"M80","part":"thorax","zone":"chest"}), &mut pc);
    }
    let p1 = m::pen_probability(
        n(&items::catalogue()["ROUNDS"]["M80"], "pen"),
        5.0,
        n(&pc[0], "dur") / n(&items::item_def("plate_carrier_rw")["armour"], "durMax"),
    );
    assert!(p1 > p0 * 2.0);
    let mut hp = vec![];
    for i in 0..300 {
        let r = new(50 + i).hit(
            &json!({"round":"M80","velocity":820,"part":"thorax","zone":"chest"}),
            &mut armour(&["plate_carrier_rw"]),
        );
        if r["penetrated"] == false {
            hp.push(n(&r, "hp"));
        }
    }
    let hp = median(hp);
    assert!(hp > 5.0 && hp < 20.0);
    for (d, ids, lo, hi, killed) in [
        (5.0, vec![], 0.2, 0.9, true),
        (5.0, vec!["m69_vest", "m1_helmet"], 0.0, 0.6, true),
        (15.0, vec![], 0.3, 0.8, false),
    ] {
        let (mut wounded, mut dead) = (0, 0);
        for i in 0..300 {
            let mut m = new(900 + i);
            let hits = m::fragment_hits("M67", d, &mut m.rng, false, None);
            let mut kit = armour(&ids);
            for h in hits {
                m.hit(&h, &mut kit);
            }
            if m.state["regions"].as_object().unwrap().values().any(|r| n(r, "hp") < n(r, "max")) {
                wounded += 1;
            }
            run(&mut m, 600.0, 1.0, json!({}));
            if m.state["dead"] == true {
                dead += 1;
            }
        }
        let v = if killed { dead } else { wounded } as f64 / 300.0;
        assert!(v >= lo && v <= hi, "grenade/{d}/{ids:?}: {v}");
    }
}
