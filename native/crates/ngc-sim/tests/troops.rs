//! The player's helicopters landing troops (sim3 goal 3): airlift.js 345 / ch46craft.js 49 through `Sim::land_troops`
//! (the figures file off along the craft's paths and become the ground war's Marines), ch46craft.js 203 through
//! `Sim::troops_lost`, and the same through the threaded war.
use std::collections::BTreeSet;
use std::time::Duration;

use ngc_sim::thread::{Pace, ThreadOptions, WarThread};
use ngc_sim::{Player, Sim, SimOptions, TroopCraft, TroopFig, TroopLanding, bake_ground};

/// Eight figures out of a Huey standing 20 m east of the pad: out of the doors, down to the ground, a few metres out.
fn landing(sim: &Sim, isl: usize, craft: TroopCraft) -> TroopLanding {
    let i = sim.islands().nth(isl).unwrap();
    let (hx, hz) = (i.pad.x + 20.0, i.pad.z);
    let g = |x: f64, z: f64| sim.terrain_h(x, z).max(0.0);
    let figs = (0..8)
        .map(|k| {
            let s = if k % 2 == 0 { -1.0 } else { 1.0 };
            let p = |dx: f64, dz: f64, up: f64| [hx + s * dx, g(hx + s * dx, hz + dz) + up, hz + dz];
            TroopFig {
                path: vec![p(0.6, 0.0, 1.0), p(1.35, 0.0, 1.0), p(2.3, 0.1, 0.0), p(4.5, 0.6, 0.0)],
                slot: [hx + s * 6.0, hz - 3.0 + k as f64, 0.0],
                delay: 0.35 + k as f64 * 0.35,
                scale: 1.0,
                phase: k as f64,
            }
        })
        .collect();
    TroopLanding { craft, island: isl, figs }
}

fn program() -> SimOptions {
    SimOptions {
        grid: Some(bake_ground()),
        headless: false,
        telemetry: false,
        task_force_cpu: false,
        ..SimOptions::default()
    }
}

fn our_island(sim: &Sim) -> usize {
    sim.islands().find(|i| i.owner == 1 && i.kind == "hq").map(|i| i.index).expect("the TASK FORCE's HQ island")
}

#[test]
fn the_players_troops_join_the_fight() {
    let mut sim = Sim::new(&program());
    let pl = Player::none();
    for _ in 0..(30 * 30) {
        sim.step(1.0 / 30.0, &pl);
    }
    let isl = our_island(&sim);
    let before: BTreeSet<u64> = sim.marines().map(|m| m.id).collect();
    let landings = sim.log().landings;
    assert!(sim.land_troops(&TroopLanding { figs: vec![], ..landing(&sim, isl, TroopCraft::Huey) }).is_err());
    let l = sim.land_troops(&landing(&sim, isl, TroopCraft::Huey)).expect("a landing");
    let name = sim.islands().nth(isl).unwrap().name.to_string();
    assert!(sim.feed().iter().any(|f| f.text == format!("HUEY: 8 MARINES ASHORE ON {name}  -  THEY JOIN THE FIGHT")));
    assert_eq!(sim.log().landings, landings + 1);
    {
        let q = sim.squads();
        let s = q.iter().find(|s| s.id == l.squad).expect("the squad in the pool");
        assert_eq!((s.side, s.figs.len(), s.state), (1, 8, "deploying"));
    }
    let mut first_off = None;
    for k in 0..(20 * 30) {
        sim.step(1.0 / 30.0, &pl);
        let new = sim.marines().filter(|m| !before.contains(&m.id) && m.side == 1).count();
        if new > 0 && first_off.is_none() {
            first_off = Some(k as f64 / 30.0);
        }
    }
    let new: Vec<_> = sim.marines().filter(|m| !before.contains(&m.id) && m.side == 1).collect();
    let taken = sim.squads().iter().find(|s| s.id == l.squad).map(|s| s.figs.iter().filter(|f| f.gw).count());
    println!(
        "on {name}: the first man off after {:.2} s; after 20 s {} new Marines ({}), {} figures taken by the ground war",
        first_off.unwrap_or(f64::NAN),
        new.len(),
        new.iter().map(|m| m.role).collect::<Vec<_>>().join(" "),
        taken.unwrap_or(0)
    );
    assert_eq!(new.len(), 8, "every man off became a Marine of the ground war");
    assert_eq!(new[0].role, "sl", "the first man off leads the squad");
    assert!(new.iter().all(|m| m.squad.is_some() && m.squad == new[0].squad), "one squad, with orders");
}

#[test]
fn a_sea_knight_lost_takes_its_stick_with_it() {
    let mut sim = Sim::new(&program());
    let pl = Player::none();
    for _ in 0..(30 * 30) {
        sim.step(1.0 / 30.0, &pl);
    }
    let isl = our_island(&sim);
    let before: BTreeSet<u64> = sim.marines().map(|m| m.id).collect();
    let l = sim.land_troops(&landing(&sim, isl, TroopCraft::SeaKnight)).unwrap();
    let name = sim.islands().nth(isl).unwrap().name.to_string();
    assert!(sim.feed().iter().any(|f| f.text == format!("{name}: 8 MARINES OFF THE RAMP")));
    // 2.5 s: the first are off, then she goes down
    for _ in 0..75 {
        sim.step(1.0 / 30.0, &pl);
    }
    sim.troops_lost(l.squad);
    for _ in 0..(20 * 30) {
        sim.step(1.0 / 30.0, &pl);
    }
    let new = sim.marines().filter(|m| !before.contains(&m.id) && m.side == 1).count();
    println!("a Sea Knight lost 2.5 s into the landing: {new} of 8 got off");
    assert!(new > 0 && new < 8, "those off fight on; the men still aboard died with her");
}

#[test]
fn through_the_threaded_war() {
    let o = program();
    let mut war =
        WarThread::spawn(&o, None, ThreadOptions { pace: Pace::Free, hold_at: Some(900), ..Default::default() });
    let t0 = std::time::Instant::now();
    while war.latest().is_none_or(|s| s.steps < 900) {
        assert!(t0.elapsed() < Duration::from_secs(120));
        std::thread::sleep(Duration::from_millis(10));
    }
    // (the paths need the war's ground: built on its thread; a program builds them from its own ground and calls
    // `WarThread::land_troops`)
    let l = war
        .call(|s| {
            let l = landing(s, our_island(s), TroopCraft::Huey);
            s.land_troops(&l)
        })
        .wait()
        .unwrap()
        .expect("a landing");
    war.hold_at(Some(900 + 1200));
    let mut feed = Vec::new();
    while war.latest().is_none_or(|s| s.steps < 2100) {
        if let Some(f) = war.frame() {
            feed.extend(f.events.feed.iter().map(|x| x.text.clone()));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if let Some(f) = war.frame() {
        feed.extend(f.events.feed.iter().map(|x| x.text.clone()));
    }
    let snap = war.latest().unwrap();
    let q = snap.squads.iter().find(|q| q.id == l.squad).expect("the squad in the snapshot");
    println!("threaded: the squad's figures taken {}; feed {:?}", q.figs.iter().filter(|f| f.gw).count(), feed);
    assert!(feed.iter().any(|t| t.starts_with("HUEY: 8 MARINES ASHORE")), "the call's feed line reaches the program");
    assert_eq!(q.figs.iter().filter(|f| f.gw).count(), 8);
}

/// sim2 goal 4 (a), through `Sim`: a squad wiped out. The Huey's eight on HOME ISLAND, formed; then a blast on each of
/// them (the RUNAWAY's, through `Sim::blast`): groundwar.js `updateProxies` finds no man up in a formed proxy: `P.wiped`,
/// the proxy dropped, "MARINE SQUAD WIPED OUT" in the feed, and the war's record of the proxy dead (`P.dead` reads
/// `P.wiped`).
#[test]
fn a_squad_wiped_out() {
    let mut sim = Sim::new(&program());
    let pl = Player::none();
    for _ in 0..(30 * 30) {
        sim.step(1.0 / 30.0, &pl);
    }
    let isl = our_island(&sim);
    let before: BTreeSet<u64> = sim.marines().map(|m| m.id).collect();
    let l = sim.land_troops(&landing(&sim, isl, TroopCraft::Huey)).unwrap();
    for _ in 0..(20 * 30) {
        sim.step(1.0 / 30.0, &pl);
    }
    assert!(sim.ground_war().proxies.iter().any(|p| p.id == l.proxy && p.formed), "the landing's proxy is formed");
    assert!(sim.war().unit(l.proxy).is_some_and(|u| !u.dead), "the war's record of it stands");
    let men: Vec<[f64; 3]> =
        sim.marines().filter(|m| !before.contains(&m.id)).map(|m| [m.body.x, m.body.y, m.body.z]).collect();
    assert_eq!(men.len(), 8);
    let mut wiped_at = None;
    for k in 0..(10 * 30) {
        if k % 15 == 0 {
            for m in sim
                .marines()
                .filter(|m| !before.contains(&m.id) && m.alive)
                .map(|m| [m.body.x, m.body.y, m.body.z])
                .collect::<Vec<_>>()
            {
                sim.blast(m, 4.0, 4000.0, 2);
            }
        }
        sim.step(1.0 / 30.0, &pl);
        if wiped_at.is_none() && sim.feed().iter().any(|f| f.text.ends_with(": MARINE SQUAD WIPED OUT")) {
            wiped_at = Some(k as f64 / 30.0);
        }
    }
    let up = sim.marines().filter(|m| !before.contains(&m.id) && m.alive && m.able).count();
    let rec = sim.war().unit(l.proxy).map(|u| u.dead);
    println!(
        "blasted: {up} of 8 still up; the feed's wipe at {wiped_at:?} s; the war's record of the proxy: dead {rec:?}"
    );
    assert_eq!(up, 0);
    assert!(wiped_at.is_some(), "the feed says so");
    assert!(!sim.ground_war().proxies.iter().any(|p| p.id == l.proxy), "the proxy dropped");
    assert!(rec.is_none_or(|d| d), "dead for the war");
}
