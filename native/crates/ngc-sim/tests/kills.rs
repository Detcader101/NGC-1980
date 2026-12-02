//! (sim5, the program's request) The kill table: every war unit lost is in it once, with the cause its loss event
//! carries; the causes are named (not all "none" or "?"); a program's own damage is "player"; the snapshot carries the
//! same table. (It changes nothing of the war: `War::cause` is read by nothing of the war; the goldens prove it.)
use std::collections::BTreeMap;
use std::time::Instant;

use ngc_sim::snap::Snapshot;
use ngc_sim::{Player, Sim, SimOptions, WORLD_AHEAD, bake_ground};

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

#[test]
fn the_kill_table_counts_every_loss_by_cause() {
    let mut sim = Sim::new(&program(4));
    let pl = Player::none();
    let mut lost: BTreeMap<(u8, String), u32> = BTreeMap::new();
    let mut n_lost = 0;
    for _ in 0..60 * 60 * 15 {
        sim.step(1.0 / 60.0, &pl);
        for l in sim.events().lost {
            n_lost += 1;
            *lost.entry((l.side, l.cause.clone())).or_default() += 1;
        }
        if sim.over().is_some() {
            break;
        }
    }
    let t = sim.kills();
    println!("{:.1} min: {} units lost; the table:\n{}", sim.time() / 60.0, n_lost, t.markdown());
    println!("{}", t.line());
    // every war unit lost is a row (the rows of gun mounts, structures and the ground war's are beside them)
    let war_rows: u32 = t
        .rows
        .iter()
        .filter(|(k, _)| !k.what.starts_with("struct ") && !k.what.starts_with("ground ") && !k.what.ends_with(" gun"))
        .map(|(_, n)| n)
        .sum();
    assert_eq!(war_rows, n_lost, "war units in the table vs the loss events");
    for ((side, cause), n) in &lost {
        let rows: u32 = t
            .rows
            .iter()
            .filter(|(k, _)| k.side == *side && &k.cause == cause && !k.what.starts_with("struct "))
            .filter(|(k, _)| !k.what.starts_with("ground ") && !k.what.ends_with(" gun"))
            .map(|(_, n)| n)
            .sum();
        assert_eq!(rows, *n, "side {side} lost to {cause}");
    }
    let named: u32 = t.rows.iter().filter(|(k, _)| k.cause != "none" && k.cause != "?").map(|(_, n)| n).sum();
    let unnamed: u32 = t.rows.iter().filter(|(k, _)| k.cause == "?").map(|(_, n)| n).sum();
    assert!(named > 0, "no loss put down to a cause");
    assert_eq!(unnamed, 0, "a hit with no cause named");
    let snap = Snapshot::take(&sim, 1.0 / 60.0, Instant::now(), 1.0);
    assert_eq!(*snap.kills, *t);
}

#[test]
fn a_programs_damage_is_the_players() {
    let mut sim = Sim::new(&program(4));
    let pl = Player::none();
    let air =
        |s: &Sim| s.war().units.iter().find(|u| u.side == 2 && !u.dims && !u.dead && !u.dying && !u.gone).map(|u| u.id);
    while air(&sim).is_none() && sim.time() < 600.0 {
        sim.step(1.0 / 60.0, &pl);
    }
    let red = air(&sim);
    let Some(red) = red else { panic!("no red unit to shoot") };
    let ty = sim.war().unit(red).unwrap().ty.clone();
    sim.damage(ngc_war::tick::HitT::Unit(red), 5000.0, 1);
    sim.step(1.0 / 60.0, &pl);
    let l = sim.events().lost.iter().find(|l| l.id == red).expect("the red unit lost").clone();
    assert_eq!((l.cause.as_str(), l.by), ("player", 1));
    assert!(
        sim.kills().rows.iter().any(|(k, n)| k.side == 2 && k.what.starts_with(&ty) && k.cause == "player" && *n == 1)
    );
}
