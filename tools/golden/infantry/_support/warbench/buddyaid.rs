//! Remaining tools/buddyaidbench.mjs assertions. Source durations, seeds, populations and bounds unchanged.
use super::{
    care,
    host::{Host, Shared, n},
};
use ngc_core::{jsmath as m, rng::Mulberry32};
use ngc_infantry::{fieldcare::CareUnit, medical::Medical};
use ngc_war::{
    groundwar::groundsim::*,
    runaway::{
        rwworld::{Baked, sandbox_height, sandbox_island},
        squadai::{Order, OrderType},
    },
};
use serde_json::json;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
struct Battle {
    gs: GroundSim,
    shared: Rc<RefCell<Shared>>,
    mar: Vec<u64>,
    dice: Mulberry32,
}
fn battle(seed: u32, rich: bool, doc: bool, striders: usize, take: bool) -> Battle {
    let host = Host::default();
    let shared = host.shared.clone();
    let mut gs = GroundSim::new(
        Rc::new(sandbox_height),
        vec![GsIsland {
            id: 0,
            x: 0.0,
            z: 0.0,
            r: 215.0,
            pad: [0.0, 30.0],
            cave: false,
        }],
        seed as f64,
        Box::new(host),
        rich.then_some(RichOpt {
            r: 140.0,
            max: Some(16.0),
        }),
        true,
        false,
    );
    let b = gs.battle(0);
    let h = gs.terrain();
    gs.maps.bake_all(&*h);
    gs.maps.set_obstacles(0, sandbox_island(1980.0).0);
    let roles = ngc_infantry::marine::constants()["ROLES"]
        .as_array()
        .unwrap();
    let mut mar = vec![];
    for k in 0..13 {
        let role = if doc && k == 12 {
            "doc"
        } else {
            roles[k % roles.len()].as_str().unwrap()
        };
        mar.push(gs.add_marine(
            Some(b),
            role,
            (k % 5) as f64 * 3.0 - 6.0,
            40.0 + (k / 5) as f64 * 3.0,
            0.0,
            Some(k as f64 + 13.0 * seed as f64),
            None,
        ));
    }
    gs.squad_marines(
        b,
        &mar,
        Order::at(
            if take {
                OrderType::Take
            } else {
                OrderType::Defend
            },
            0.0,
            30.0,
            Some(if take { 30.0 } else { 25.0 }),
        ),
    );
    let mut rw = vec![];
    for k in 0..striders {
        rw.push(gs.add_strider(
            Some(b),
            -40.0 + (k % 4) as f64 * 4.0,
            -130.0 + (k / 4) as f64 * 4.0,
            std::f64::consts::PI,
            k % 4 == 0,
            None,
        ));
    }
    for ids in rw.chunks(4) {
        gs.squad_rw(b, ids, Order::at(OrderType::Take, 0.0, 30.0, Some(30.0)));
    }
    Battle {
        gs,
        shared,
        mar,
        dice: Mulberry32::new(19800023 + seed),
    }
}
fn run(
    f: &mut Battle,
    secs: f64,
    peace: bool,
    cam: [f64; 3],
    mut each: impl FnMut(&mut Battle, f64),
) -> HashMap<&'static str, usize> {
    let mut ev = HashMap::new();
    let dt = 1.0 / 30.0;
    for i in 0..(secs / dt) as usize {
        for e in
            f.gs.step(dt, Some(cam), peace, 3, &mut NoHooks, &mut f.dice)
        {
            *ev.entry(e.e).or_insert(0) += 1;
        }
        each(f, i as f64 * dt);
    }
    ev
}
fn femoral(m: &mut Medical, region: &str) {
    m.state["bleeds"].as_array_mut().unwrap().push(json!({"id":900,"region":region,"zone":"thigh","type":"arterial","rate":500,"ctl":"tq","name":"FEMORAL A.","clot":0,"ctrl":1,"t":0,"dressed":false,"packed":false,"stopped":false}));
    m.state["regions"][region]["hp"] =
        m::max(1.0, n(&m.state["regions"][region], "hp") - 40.0).into();
}
fn injure_cheap(f: &mut Battle, id: u64, leg: usize) {
    let k = f.gs.ix(id).unwrap();
    f.gs.units[k].mar_mut().body.st_mut().hp[leg] = 0.0;
    f.gs.units[k].mar_mut().body.st_mut().able = false;
    f.gs.sync(k);
}
const CAM: [f64; 3] = [0.0, 40.0, 30.0];
const FAR: [f64; 3] = [3000.0, 0.0, 3000.0];
#[test]
fn care_corpsman() {
    let mut f = battle(2, true, true, 0, false);
    let pt = f.mar[3];
    let mut hit = false;
    let ev = run(&mut f, 420.0, true, CAM, |f, t| {
        if !hit && t > 20.0 {
            let k = f.gs.ix(pt).unwrap();
            let s = f.shared.borrow_mut();
            let r = s.rich.iter().find(|(id, _)| *id == pt).unwrap().1.clone();
            femoral(&mut r.borrow_mut().medical, "legL");
            r.borrow_mut().medical.state["ko"] = 400.0.into();
            f.gs.units[k].mar_mut().rich.as_mut().unwrap().st_mut().ko = 400.0;
            drop(s);
            f.gs.rich_state(k);
            hit = true;
        }
    });
    let s = f.shared.borrow();
    let r = s.rich.iter().find(|(id, _)| *id == pt).unwrap().1.borrow();
    let stats = s.care.borrow().fc.state["stats"].clone();
    println!(
        "corpsman {stats} events {ev:?} blood {}",
        r.medical.vitals()
    );
    assert!(
        n(&stats, "treatments") >= 1.0
            && r.medical.state["regions"]["legL"]["tq"]
                .as_array()
                .unwrap()
                .len()
                >= 1
    );
    assert!(r.medical.state["dead"] != true);
    assert!(
        ev.get("medic").copied().unwrap_or(0) >= 1 && ev.get("kneel").copied().unwrap_or(0) >= 1
    );
    let c = care::casualty(&s, pt);
    let dest = care::ccp(&s);
    let k = f.gs.ix(pt).unwrap();
    let u = &f.gs.units[k];
    assert!(
        (ev.get("drag").copied().unwrap_or(0) >= 1 || ev.get("walking").copied().unwrap_or(0) >= 1)
            && c.is_object()
            && (c["atCCP"] == true || m::hypot2(u.x - n(&dest, "x"), u.z - n(&dest, "z")) < 4.0),
        "cas {c} dest {dest} pos {},{}",
        u.x,
        u.z
    );
}
#[test]
fn care_cheap_alone() {
    let mut f = battle(3, false, false, 0, false);
    let pt = f.mar[4];
    let mut hit = false;
    let mut dead = None;
    run(&mut f, 900.0, true, FAR, |f, t| {
        if !hit && t > 5.0 {
            injure_cheap(f, pt, 5);
            for u in &mut f.gs.units {
                if u.id != pt && u.mar.is_some() {
                    u.mar_mut().body.st_mut().alive = false;
                    u.alive = false;
                }
            }
            hit = true;
        }
        if hit && dead.is_none() && f.gs.ix(pt).is_none_or(|i| !f.gs.units[i].alive) {
            dead = Some(t);
        }
    });
    println!("cheap alone death {dead:?}");
    assert!(dead.is_some_and(|t| t > 240.0 - 10.0 && t < 720.0 + 10.0));
}
#[test]
fn care_cheap_buddy() {
    let mut f = battle(4, false, false, 0, false);
    let pt = f.mar[6];
    let mut hit = false;
    let ev = run(&mut f, 600.0, true, FAR, |f, t| {
        if !hit && t > 5.0 {
            injure_cheap(f, pt, 6);
            hit = true;
        }
    });
    let s = f.shared.borrow();
    let c = care::casualty(&s, pt);
    println!(
        "cheap buddy {c} stats {} events {ev:?}",
        s.care.borrow().fc.state["stats"]
    );
    assert!(f.gs.ix(pt).is_some_and(|i| f.gs.units[i].alive) && c["treated"] == true);
    assert!(ev.get("drag").copied().unwrap_or(0) >= 1 && c["atCCP"] == true);
}
#[test]
fn care_external_patient() {
    let mut f = battle(5, true, true, 0, false);
    let mut pm = Medical::new(&json!({}), 11);
    femoral(&mut pm, "armR");
    {
        let mut s = f.shared.borrow_mut();
        let root = s.inventory.loadout("rifleman");
        let h = Baked::new(sandbox_height, 560.0, 1.0).at(4.0, 48.0);
        s.external.push(CareUnit {
            state: json!({"id":"player","ext":true,"x":4,"y":h,"z":48,"moving":false}),
            medical: Some(pm),
            rich: None,
            inventory_root: Some(root),
        });
    }
    let ev = run(&mut f, 120.0, true, CAM, |f, _| {
        let mut s = f.shared.borrow_mut();
        let Shared {
            inventory,
            external,
            ..
        } = &mut *s;
        external[0].medical.as_mut().unwrap().update_with_inventory(
            1.0 / 30.0,
            &json!({}),
            inventory,
        );
    });
    let s = f.shared.borrow();
    let m = s.external[0].medical.as_ref().unwrap();
    let st = s.care.borrow().fc.state["stats"].clone();
    println!("external {st} events {ev:?}");
    assert!(
        n(&st, "playerTreated") >= 1.0
            && m.state["regions"]["armR"]["tq"].as_array().unwrap().len() >= 1
            && m.state["dead"] != true
    );
}
#[test]
fn care_fight_and_evac() {
    let mut f = battle(6, true, true, 8, false);
    let mut max = 0;
    for seed in 6..10 {
        if seed != 6 {
            f = battle(seed, true, true, 8, false);
        }
        max = 0;
        run(&mut f, 240.0, false, CAM, |f, _| {
            max = max.max(
                f.gs.units
                    .iter()
                    .filter(|u| u.mar.as_ref().is_some_and(|p| p.rich_on))
                    .count(),
            );
        });
        if f.gs.stats.wia > 0.0 {
            break;
        }
    }
    let s = f.shared.borrow();
    let cs = s.care.borrow().fc.state["stats"].clone();
    let shots = s
        .rich
        .iter()
        .map(|(_, r)| n(&r.borrow().state["stats"], "shots"))
        .sum::<f64>();
    let selfaid = s
        .rich
        .iter()
        .map(|(_, r)| n(&r.borrow().state["stats"], "selfAid"))
        .sum::<f64>();
    println!(
        "fight stats {:?}; care {cs}; max {max} shots {shots} self {selfaid} cost {}",
        f.gs.stats,
        s.cost_ms / s.cost_steps as f64
    );
    assert!(max >= 10 && shots > 0.0);
    assert!(
        f.gs.stats.kia + f.gs.stats.wia > 0.0
            && n(&cs, "treatments") + n(&cs, "treated") + selfaid > 0.0
            && n(&cs, "callouts") > 0.0
    );
    assert!(s.cost_steps > 0 && s.cost_ms / (s.cost_steps as f64) < 0.5);
    let ccp = care::ccp(&s);
    drop(s);
    let list = f.gs.casualties(n(&ccp, "x"), n(&ccp, "z"), 400.0);
    let count = list.len();
    for id in list {
        f.gs.evacuate(id);
    }
    assert!(
        f.gs.casualties(n(&ccp, "x"), n(&ccp, "z"), 400.0)
            .is_empty()
            && f.gs.stats.evac == count as f64
    );
}
#[test]
fn attacking_rich_shoot() {
    let mut f = battle(2, true, true, 0, true);
    for id in f.mar.clone() {
        let i = f.gs.ix(id).unwrap();
        let (x, z) = (f.gs.units[i].x, f.gs.units[i].z);
        f.gs.place(id, x + 60.0, z + 60.0, None, None);
    }
    let mut rw = vec![];
    for k in 0..4 {
        rw.push(f.gs.add_strider(Some(0), -6.0 + k as f64 * 4.0, 26.0, 0.0, k == 0, None));
    }
    f.gs.squad_rw(0, &rw, Order::at(OrderType::Defend, 0.0, 30.0, Some(25.0)));
    let mut at20 = 0.0;
    run(&mut f, 40.0, false, [60.0, 30.0, 100.0], |f, t| {
        if t < 20.0 {
            at20 = f.gs.stats.shots[0];
        }
    });
    println!("attacking at20 {at20} shots {:?}", f.gs.stats.shots);
    assert!(
        at20 > 20.0
            && f.gs
                .units
                .iter()
                .any(|u| u.mar.as_ref().is_some_and(|p| p.rich_on))
    );
}
#[test]
fn hit_drops_live_m67() {
    let mut f = battle(4, false, true, 0, false);
    run(&mut f, 2.0, true, CAM, |_, _| {});
    let id = f.mar[2];
    let i = f.gs.ix(id).unwrap();
    let u = &mut f.gs.units[i];
    let (x, y, z) = (u.x, u.y, u.z);
    let p = u.mar_mut();
    p.thr_t = Some(2.4);
    p.thr = Some(Thr {
        phase: "cook".into(),
        p: 0.6,
        gone: false,
    });
    p.thr_aim = Some([x, y, z - 20.0]);
    let frags = p.body.st().frags;
    p.body.st_mut().able = false;
    let mut at = None;
    let mut boom = None;
    let ev = run(&mut f, 6.0, true, CAM, |f, t| {
        if at.is_none() {
            if let Some(p) = f.gs.proj.iter().find(|p| p.frag) {
                let u = &f.gs.units[f.gs.ix(id).unwrap()];
                at = Some((p.fuse, m::hypot2(p.x - u.x, p.z - u.z)));
            }
        }
        if boom.is_none() && !f.gs.proj.iter().any(|p| p.frag) && at.is_some() {
            boom = Some(t);
        }
    });
    let p = f.gs.units[f.gs.ix(id).unwrap()].mar();
    println!("dropped at {at:?} boom {boom:?} events {ev:?}");
    assert!(
        f.gs.stats.frags_dropped == Some(1.0)
            && ev.get("fragDropped") == Some(&1)
            && at.is_some()
            && p.body.st().frags == frags - 1.0
            && p.thr_t.is_none()
    );
    assert!(boom.is_some_and(|t| t > 3.0 && t < 4.5) && ev.get("blast").copied().unwrap_or(0) >= 1);
    let mut g = battle(5, false, true, 0, false);
    run(&mut g, 1.0, true, CAM, |_, _| {});
    let i = g.gs.ix(g.mar[2]).unwrap();
    let u = &mut g.gs.units[i];
    let (x, y, z) = (u.x, u.y, u.z);
    let p = u.mar_mut();
    p.thr_t = Some(0.2);
    p.thr = Some(Thr {
        phase: "draw".into(),
        p: 0.4,
        gone: false,
    });
    p.thr_aim = Some([x, y, z - 20.0]);
    p.body.st_mut().able = false;
    run(&mut g, 1.0, true, CAM, |_, _| {});
    assert!(!g.gs.proj.iter().any(|p| p.frag) && g.gs.stats.frags_dropped.is_none_or(|n| n <= 0.0));
}
