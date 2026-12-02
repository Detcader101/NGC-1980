//! (sim5) The game modes' requests (docs/ngc1980/findings/native-modes.md, "Requests for ngc-sim"): each a named
//! option that changes nothing unless called. R1 the owner lock, R2 a side's objective, R3 a mode's end, R4 the
//! player's rounds in the kill table, R6 a squad put down at a point, R7 an order without its cost; the war's third
//! pass's `snap::Unit::r` and `snap::Ship::tower`.
use std::time::Instant;

use ngc_sim::snap::Snapshot;
use ngc_sim::{Order, Player, PlayerShot, Sim, SimOptions, WORLD_AHEAD, bake_ground, check};
use ngc_war::war::{Target, WarFx};

fn program(seed: u32) -> SimOptions {
    SimOptions {
        seed,
        grid: Some(bake_ground()),
        headless: false,
        telemetry: false,
        strike_wing: true,
        world_ahead: Some(WORLD_AHEAD),
        ..SimOptions::default()
    }
}
const DT: f64 = 1.0 / 60.0;

fn owners(sim: &Sim) -> Vec<u8> {
    sim.islands().map(|i| i.owner).collect()
}

/// R1: with every island locked, the war's own captures hold off for twelve minutes (unlocked, the same seed's war
/// changes owners); `set_owner` still changes a locked island; the snapshot says which are locked.
#[test]
fn r1_a_locked_island_keeps_its_owner() {
    let pl = Player::none();
    let mut free = Sim::new(&program(4));
    let mut held = Sim::new(&program(4));
    let n = held.islands().count();
    for i in 0..n {
        held.set_owner_lock(i, true);
    }
    let start = owners(&held);
    let mut changed = 0;
    let mut last = owners(&free);
    for _ in 0..60 * 60 * 12 {
        free.step(DT, &pl);
        held.step(DT, &pl);
        let o = owners(&free);
        changed += o.iter().zip(&last).filter(|(a, b)| a != b).count();
        last = o;
        assert_eq!(owners(&held), start, "a locked island changed hands at {:.0} s", held.time());
    }
    println!("12 min of seed 4: {changed} changes of owner unlocked, none locked");
    assert!(changed > 0, "the free war should change an owner in twelve minutes");
    let i = (0..n).find(|&i| start[i] != 1).unwrap();
    held.set_owner(i, 1, "");
    assert_eq!(owners(&held)[i], 1, "set_owner changes a locked island");
    let snap = Snapshot::take(&held, DT, Instant::now(), 1.0);
    assert!(snap.islands.iter().all(|i| i.locked));
    held.set_owner_lock(i, false);
    assert!(!held.islands().nth(i).unwrap().locked);
}

/// R2: an objective sends each side's next landing there: the RUNAWAY's transports and the TASK FORCE's Sea Knights
/// make for the island named (one the side does not own and would not have chosen first).
#[test]
fn r2_the_objective_is_attacked_first() {
    let pl = Player::none();
    let mut a = Sim::new(&program(4));
    let mut b = Sim::new(&program(4));
    // the islands each side heads for in the first eight minutes on its own
    let mut chose: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for _ in 0..60 * 60 * 8 {
        a.step(DT, &pl);
        for u in &a.war().units {
            if let Target::Island(i) = u.target
                && ((u.side == 1 && u.ty == "drone") || (u.side == 2 && u.ty == "transport"))
                && !chose[u.side as usize - 1].contains(&i)
            {
                chose[u.side as usize - 1].push(i);
            }
        }
    }
    let n = b.islands().count();
    let pick = |side: u8, b: &Sim| {
        (0..n).find(|&i| {
            let isl = b.islands().nth(i).unwrap();
            isl.owner != side && isl.kind != "hq" && !chose[side as usize - 1].contains(&i) && !b.war().islands[i].cave
        })
    };
    let (ob, or) = (pick(1, &b).expect("an island blue did not choose"), pick(2, &b).expect("one red did not"));
    b.set_objective(1, Some(ob));
    b.set_objective(2, Some(or));
    let (mut tb, mut tr) = (None, None);
    for _ in 0..60 * 60 * 8 {
        b.step(DT, &pl);
        for u in &b.war().units {
            if u.side == 1 && u.ty == "drone" && u.target == Target::Island(ob) && tb.is_none() {
                tb = Some(b.time());
            }
            if u.side == 2 && u.ty == "transport" && u.target == Target::Island(or) && tr.is_none() {
                tr = Some(b.time());
            }
        }
    }
    println!(
        "on their own: blue made for {:?}, red for {:?}; with objectives {ob} (blue) and {or} (red): blue's first Sea \
         Knight there at {tb:?} s, red's first transport at {tr:?} s",
        chose[0], chose[1]
    );
    assert!(tb.is_some(), "blue never made for its objective");
    assert!(tr.is_some(), "red never made for its objective");
    b.set_objective(2, None);
    assert_eq!(b.war().objective, [Some(ob), None]);
}

/// R3: a mode's end: `over()` says it and the war steps no more.
#[test]
fn r3_a_modes_end() {
    let pl = Player::none();
    let mut sim = Sim::new(&program(4));
    for _ in 0..60 {
        sim.step(DT, &pl);
    }
    sim.end("win", "ZONES HELD");
    assert_eq!(sim.over(), Some(("win", "ZONES HELD")));
    let (t, d) = (sim.time(), check::digest(&sim));
    for _ in 0..60 {
        sim.step(DT, &pl);
    }
    assert_eq!((sim.time(), check::digest(&sim)), (t, d));
    sim.end("lose", "LATER");
    assert_eq!(sim.over(), Some(("win", "ZONES HELD")), "the first end stands");
}

/// R7: an order without its cost: the store is as it was, and the second order is not refused for materiel.
#[test]
fn r7_an_order_without_its_cost() {
    let pl = Player::none();
    let mut sim = Sim::new(&program(4));
    for _ in 0..60 {
        sim.step(DT, &pl);
    }
    let isl = sim.islands().find(|i| i.owner == 0).map(|i| i.index).expect("a neutral island");
    let m0 = sim.war().p.mat;
    let answers: Vec<String> = (0..6).map(|_| sim.order_free(Order::SendDrone(isl))).collect();
    println!("six free orders: {answers:?}; materiel {m0} -> {}", sim.war().p.mat);
    assert_eq!(sim.war().p.mat, m0);
    assert!(answers.iter().all(|a| !a.contains("MATERIEL")));
}

/// R4: a hit by the player's own round is "player" in the war's record (and so in the kill table).
#[test]
fn r4_the_players_rounds_are_his() {
    let mut sim = Sim::new(&SimOptions { grid: Some(bake_ground()), telemetry: false, ..SimOptions::default() });
    // a RUNAWAY gun, 60 m off and 20 m up (the door gun's round flies 75 m/s for 1.8 s)
    let g = sim
        .islands()
        .flat_map(|i| i.structures.into_iter().filter(|s| s.side == 2 && !s.dead).map(|s| s.pos).collect::<Vec<_>>())
        .next()
        .expect("a RUNAWAY structure");
    let pad = ngc_war::war::IslandPad { x: g[0], h: g[1] + 1.0, z: g[2], r: 0.0 };
    let pos = [pad.x, pad.h + 20.0, pad.z + 60.0];
    let (mut his, mut other_side1) = (0, 0);
    for i in 0..(40 * 30) {
        let mut pl = Player::flying("air", "huey", pos, [0.0; 3]);
        if i % 3 == 0 {
            let d = [pad.x - pos[0], pad.h - pos[1], pad.z - pos[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            pl.fired.push(PlayerShot::Bullet { p: pos, v: [d[0] / l * 75.0, d[1] / l * 75.0, d[2] / l * 75.0] });
        }
        sim.step(1.0 / 30.0, &pl);
        for f in sim.events().war {
            if let WarFx::Hit { side: 1, cause, .. } = f {
                if *cause == Some("player") {
                    his += 1;
                } else {
                    other_side1 += 1;
                }
            }
        }
    }
    println!("the player's hits named his: {his}; the TASK FORCE's other hits: {other_side1}");
    assert!(his > 0);
}

/// R6: a squad put down at a point is in the people's pool on its side; the war's third pass's radius and tower.
#[test]
fn r6_a_squad_at_a_point_and_the_snapshots_shapes() {
    let pl = Player::none();
    let mut sim = Sim::new(&program(4));
    for _ in 0..60 {
        sim.step(DT, &pl);
    }
    let pad = sim.islands().find(|i| i.owner == 2).map(|i| i.pad).unwrap();
    let id = sim.add_squad(1, [pad.x + 20.0, pad.h, pad.z], 6);
    {
        let squads = sim.squads();
        let q = squads.iter().find(|q| q.id == id).expect("the squad in the pool");
        assert_eq!((q.side, q.figs.len()), (1, 6));
    }
    for _ in 0..600 {
        sim.step(DT, &pl);
    }
    let snap = Snapshot::take(&sim, DT, Instant::now(), 1.0);
    assert!(snap.units.iter().filter(|u| u.ty == "fighter" || u.ty == "drone").all(|u| u.r > 0.0));
    let carrier = snap.ships.iter().find(|s| s.unit.ty == "carrier").expect("a carrier");
    assert!(carrier.tower.is_some());
    assert!(snap.ships.iter().filter(|s| s.unit.ty != "carrier").all(|s| s.tower.is_none()));
}
