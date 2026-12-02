//! A round against the snapshot (sim4 goal 4): what the snapshot carries for a program to test a segment against the
//! ground war's men and machines between steps, on its own thread, checked against the war's own test at the same
//! step. The machines: `snap::Machine::shape` (ngc-war's `HitShape`) answers as `GroundSim::unit_t` does, bit for bit;
//! the Marines: `snap::Marine::volume` (ngc-infantry's `HitVolume`) as the man's body does; and
//! `Snapshot::ground_hits` as `Sim::ground_hits` (the Marine on foot's rifle), list for list.
use std::time::Instant;

use ngc_core::rng::Mulberry32;
use ngc_sim::snap::Snapshot;
use ngc_sim::{Player, Sim, SimOptions, WORLD_AHEAD, bake_ground};

/// The busiest fight's middle, 60 m south and 20 m up (examples/cost.rs's rule).
fn battle_ear(sim: &Sim) -> Option<[f64; 3]> {
    let gs = &sim.ground_war().sim;
    let mut best: Option<((usize, usize), [f64; 3])> = None;
    for b in &gs.battles {
        let (mut n, mut c) = ([0usize; 3], [0.0; 3]);
        for id in &b.units {
            let Some(u) = gs.units.iter().find(|u| u.id == *id && u.alive) else { continue };
            n[u.side.min(2) as usize] += 1;
            c[0] += u.x;
            c[1] += u.y;
            c[2] += u.z;
        }
        let key = (n[1].min(n[2]), n[1] + n[2]);
        if key.0 == 0 {
            continue;
        }
        let k = key.1 as f64;
        if best.is_none_or(|(bk, _)| key > bk) {
            best = Some((key, [c[0] / k, c[1] / k + 20.0, c[2] / k + 60.0]));
        }
    }
    best.map(|(_, c)| c)
}

/// Segments at a place: through it at heights 0 to 3 m from round about, and near misses.
fn segments(r: &mut Mulberry32, at: [f64; 3]) -> Vec<([f64; 3], [f64; 3])> {
    (0..24)
        .map(|_| {
            let ang = r.next_f64() * std::f64::consts::TAU;
            let (dx, dz) = (ang.cos(), ang.sin());
            let off = (r.next_f64() - 0.5) * 4.0;
            let h = r.next_f64() * 3.0;
            let from = 5.0 + r.next_f64() * 80.0;
            let a = [at[0] + dx * from - dz * off, at[1] + h + r.next_f64() * 2.0, at[2] + dz * from + dx * off];
            let b = [at[0] - dx * 10.0 - dz * off, at[1] + h, at[2] - dz * 10.0 + dx * off];
            (a, b)
        })
        .collect()
}

#[test]
fn a_round_against_the_snapshot() {
    let mut sim = Sim::new(&SimOptions {
        seed: 4,
        grid: Some(bake_ground()),
        headless: false,
        telemetry: false,
        world_ahead: Some(WORLD_AHEAD),
        ..SimOptions::default()
    });
    let pl = Player::none();
    let mut r = Mulberry32::new(7);
    let (mut tests, mut hits, mut shapes) = (0usize, 0usize, [0usize; 3]);
    let (mut men, mut man_hits, mut nan, mut rays, mut ray_hits) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for step in 1..=(60 * 60 * 20) {
        if step % 60 == 0
            && let Some(ear) = battle_ear(&sim)
        {
            sim.set_ear(ear);
        }
        sim.step(1.0 / 60.0, &pl);
        if step % 30 != 0 {
            continue;
        }
        let s = Snapshot::take(&sim, 1.0 / 60.0, Instant::now(), 1.0);
        let gs = &sim.ground_war().sim;
        for m in &s.machines {
            assert_eq!(gs.units[m.order].id, m.id, "the machine's place in the ground war's list");
            shapes[match m.shape {
                ngc_war::groundwar::groundsim::HitShape::StriderUp { .. } => 0,
                ngc_war::groundwar::groundsim::HitShape::StriderDown { .. } => 1,
                ngc_war::groundwar::groundsim::HitShape::Box { .. } => 2,
            }] += 1;
            for (a, b) in segments(&mut r, m.pos) {
                for pad in [0.0, 0.05] {
                    let want = gs.unit_t(m.order, a, b, pad);
                    let got = m.shape.seg_t(a, b, pad);
                    assert_eq!(got.to_bits(), want.to_bits(), "machine {} ({}): {got} against {want}", m.id, m.kind);
                    tests += 1;
                    hits += (want >= 0.0) as usize;
                }
            }
        }
        for m in &s.marines {
            assert_eq!(gs.units[m.order].id, m.id, "the Marine's place in the ground war's list");
            nan += m.volume.stance_t.is_nan() as usize;
            for (a, b) in segments(&mut r, m.at) {
                for pad in [0.0, 0.05] {
                    let want = gs.unit_t(m.order, a, b, pad);
                    let got = m.volume.seg_hit(a, b, pad);
                    assert_eq!(got.to_bits(), want.to_bits(), "Marine {}: {got} against {want}", m.id);
                    let h = m.volume.hit(a, b, pad);
                    assert_eq!(h.map(|h| h.t.to_bits()), (want >= 0.0).then_some(want.to_bits()));
                    men += 1;
                    man_hits += (want >= 0.0) as usize;
                }
            }
        }
        // the rifle's question, from the listener through each unit and on: the snapshot's answer is the war's
        let mut targets: Vec<[f64; 3]> = s.marines.iter().map(|m| m.at).collect();
        targets.extend(s.machines.iter().map(|m| m.pos));
        for at in targets {
            let a = s.ear;
            let b = [a[0] + (at[0] - a[0]) * 1.5, a[1] + (at[1] + 1.0 - a[1]) * 1.5, a[2] + (at[2] - a[2]) * 1.5];
            let want = sim.ground_hits(a, b);
            let got = s.ground_hits(a, b);
            assert_eq!(got.len(), want.len(), "the hits along a ray at step {step}");
            for (g, w) in got.iter().zip(&want) {
                assert_eq!((g.0, g.1.to_bits(), g.2), (w.0, w.1.to_bits(), w.2));
            }
            rays += 1;
            ray_hits += want.len();
        }
    }
    println!(
        "machine hit shapes: {tests} segments ({hits} hits) bit-identical to unitT; shapes seen [strider up, down, box]: {shapes:?}"
    );
    println!(
        "Marine hit volumes: {men} segments ({man_hits} hits) bit-identical to the body's segHit ({nan} readings with \
         the stance clock NaN); Snapshot::ground_hits: {rays} rays, {ray_hits} hits, list for list Sim::ground_hits"
    );
    assert!(hits > 0 && shapes[0] > 0, "no machine was hit");
    assert!(man_hits > 0 && ray_hits > 0, "no Marine was hit");
}
