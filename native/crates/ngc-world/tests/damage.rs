//! ngc-world's building damage and distance policy against the JS: native/golden/world/damage.json and
//! visibility.json (exporters tools/golden/world/damage.mjs, visibility.mjs); and worldpolishbench's damage checks
//! that do not need the colliders.

use std::cell::RefCell;
use std::rc::Rc;

use ngc_golden::{Golden, Tol, compare, f64s};
use ngc_world::damage::{Bld, Cond, Damage, hp};
use ngc_world::visibility::{draw_distance, lod, lod_weights, smooth};

fn bld(v: &ngc_golden::Value) -> Bld {
    let f = |k: &str| v[k].as_f64().unwrap();
    Bld {
        k: v["k"].as_str().unwrap().into(),
        t: v["t"].as_str().unwrap().into(),
        x: f("x"),
        y: f("y"),
        z: f("z"),
        yaw: f("yaw"),
        w: f("w"),
        d: f("d"),
        h: f("H"),
        dz: f("dz"),
    }
}

#[test]
fn damage_matches() {
    let g = Golden::load("world/damage.json");
    for (k, v) in g.case("HP")["output"].as_object().unwrap() {
        assert_eq!(hp(k), v.as_f64().unwrap(), "HP.{k}");
    }
    let c = g.case("sequence");
    let blds: Vec<Bld> = c["input"]["blds"].as_array().unwrap().iter().map(bld).collect();
    let mut dm = Damage::new();
    let events: Rc<RefCell<Vec<(String, Cond, Cond)>>> = Rc::default();
    let ev = events.clone();
    dm.on_change(move |b, now, was| ev.borrow_mut().push((b.k.clone(), now, was)));
    let (mut num_got, mut num_want) = (Vec::new(), Vec::new());
    for (i, st) in c["output"]["steps"].as_array().unwrap().iter().enumerate() {
        let b = &blds[st["b"].as_u64().unwrap() as usize];
        if st["op"] == "set" {
            let cond = match st["c"].as_str().unwrap() {
                "intact" => Cond::Intact,
                "damaged" => Cond::Damaged,
                _ => Cond::Destroyed,
            };
            dm.set(b, cond);
        } else {
            let f = |k: &str| st[k].as_f64().unwrap();
            num_got.push(Damage::dist(b, f("x"), f("z")));
            num_want.push(f("dist"));
            let res = dm.hit(b, f("x"), f("y"), f("z"), f("s"));
            assert_eq!(res.map_or("", |c| c.name()), st["res"].as_str().unwrap(), "step {i}: hit result");
            assert_eq!(dm.dead(&b.k), st["dead"].as_u64().unwrap() == 1, "step {i}: dead");
            num_got.push(dm.state.get(&b.k).map_or(0.0, |s| s.dmg));
            num_want.push(f("dmg"));
        }
        assert_eq!(dm.cond(&b.k).name(), st["cond"].as_str().unwrap(), "step {i}: cond");
        assert_eq!(events.borrow().len() as u64, st["n"].as_u64().unwrap(), "step {i}: events so far");
    }
    compare("damage: dist and accumulated dmg", &num_got, &num_want, Tol::DEFAULT).assert_ok();
    for (e, w) in events.borrow().iter().zip(c["output"]["events"].as_array().unwrap()) {
        assert_eq!(
            (e.0.as_str(), e.1.name(), e.2.name()),
            (w[0].as_str().unwrap(), w[1].as_str().unwrap(), w[2].as_str().unwrap())
        );
    }
}

/// worldpolishbench's damage checks on a two-storey house (the rubble / collider checks need world/solid.js).
#[test]
fn worldpolishbench_damage() {
    let b = Bld {
        k: "house:1:0:0".into(),
        t: "house".into(),
        x: 0.0,
        y: 10.0,
        z: 0.0,
        yaw: 0.4,
        w: 9.0,
        d: 7.5,
        h: 6.0,
        dz: 0.0,
    };
    let mut dm = Damage::new();
    let r1 = dm.hit(&b, b.x + 3.0, b.y + 1.0, b.z, 0.9);
    assert!(r1.is_none() && dm.cond(&b.k) == Cond::Intact, "a grenade-sized blast by a house leaves it standing");
    let fv = b.d / 2.0 + 1.5;
    dm.hit(&b, b.x + b.yaw.sin() * fv, b.y + 1.0, b.z + b.yaw.cos() * fv, 2.8);
    assert_eq!(dm.cond(&b.k), Cond::Damaged, "a bomb at the front door: damaged");
    dm.hit(&b, b.x, b.y + 1.0, b.z, 2.8);
    assert_eq!(dm.cond(&b.k), Cond::Destroyed, "a second on the roof: destroyed");
    assert!(dm.hit(&b, b.x, b.y, b.z, 6.0).is_none(), "a ruin takes no more damage");
    let far = Bld { k: "x".into(), ..b.clone() };
    assert!(dm.hit(&far, b.x, b.y + b.h + 40.0, b.z, 3.0).is_none(), "an air burst 40 m over the roof does nothing");
}

#[test]
fn visibility_matches() {
    let g = Golden::load("world/visibility.json");
    let o = &g.case("LOD")["output"];
    for (k, v) in [
        ("near", lod::NEAR),
        ("blend", lod::BLEND),
        ("detail", lod::DETAIL),
        ("detailBlend", lod::DETAIL_BLEND),
        ("prefetch", lod::PREFETCH),
        ("maxDraw", lod::MAX_DRAW),
    ] {
        assert_eq!(v, o[k].as_f64().unwrap(), "LOD.{k}");
    }
    let c = g.case("lodWeights");
    let d = f64s(&c["input"]["d"]);
    compare(
        "lodWeights.near",
        &d.iter().map(|&x| lod_weights(x).near).collect::<Vec<_>>(),
        &f64s(&c["output"]["near"]),
        Tol::EXACT,
    )
    .assert_ok();
    compare(
        "lodWeights.far",
        &d.iter().map(|&x| lod_weights(x).far).collect::<Vec<_>>(),
        &f64s(&c["output"]["far"]),
        Tol::EXACT,
    )
    .assert_ok();
    compare(
        "lodWeights.detail",
        &d.iter().map(|&x| lod_weights(x).detail).collect::<Vec<_>>(),
        &f64s(&c["output"]["detail"]),
        Tol::EXACT,
    )
    .assert_ok();
    let c = g.case("drawDistance");
    let h = f64s(&c["input"]["h"]);
    compare(
        "drawDistance",
        &h.iter().map(|&x| draw_distance(x, false)).collect::<Vec<_>>(),
        &f64s(&c["output"]["prop"]),
        Tol::EXACT,
    )
    .assert_ok();
    compare(
        "drawDistance jet",
        &h.iter().map(|&x| draw_distance(x, true)).collect::<Vec<_>>(),
        &f64s(&c["output"]["jet"]),
        Tol::EXACT,
    )
    .assert_ok();
    let c = g.case("smooth");
    let got: Vec<f64> = c["input"]["abx"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| {
            let q = f64s(q);
            smooth(q[0], q[1], q[2])
        })
        .collect();
    compare("smooth", &got, &f64s(&c["output"]["v"]), Tol::EXACT).assert_ok();
}
