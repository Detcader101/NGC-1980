//! (sim5, the program's request: the vehicles' gunnery through the threaded host) war.js `hitTest` on the snapshot:
//! `Snapshot::hit_test` against the war's own `Sim::hit_test` at the same step, point for point: the ships (their gun
//! mounts, hulls and the carrier's island), the aircraft and units, the structures, both sides, the gunnery's two pads
//! (vehicleguns.js 0.3, armorgunnery.js 0.25 / 0.6).
use std::time::Instant;

use ngc_core::rng::Mulberry32;
use ngc_sim::snap::{HitBody, Snapshot};
use ngc_sim::{Player, Sim, SimOptions, WORLD_AHEAD, bake_ground};

#[test]
fn war_hit_test_on_the_snapshot() {
    let mut sim = Sim::new(&SimOptions {
        seed: 4,
        grid: Some(bake_ground()),
        headless: false,
        telemetry: false,
        world_ahead: Some(WORLD_AHEAD),
        ..SimOptions::default()
    });
    let pl = Player::none();
    let mut r = Mulberry32::new(77);
    let (mut points, mut hits, mut guns, mut ships, mut structs, mut spheres, mut snaps) = (0u64, 0u64, 0, 0, 0, 0, 0);
    // fifteen minutes (before seed 4's carrier is sunk at 16.4), a snapshot every 120 steps
    for step in 1..=54_000u64 {
        sim.step(1.0 / 60.0, &pl);
        if step % 120 != 0 {
            continue;
        }
        snaps += 1;
        let snap = Snapshot::take(&sim, 1.0 / 60.0, Instant::now(), 1.0);
        for t in &snap.targets {
            let (c, size) = match &t.body {
                HitBody::Sphere { p, r } => ([p.x, p.y, p.z], r + 1.0),
                HitBody::Ship { p, l, .. } => ([p.x, p.y + 4.0, p.z], l / 2.0 + 4.0),
                HitBody::Struct { x, y, z, r, h } => ([*x, y + h, *z], r + h + 1.0),
            };
            let mut at: Vec<[f64; 3]> = (0..16)
                .map(|_| {
                    let mut q = c;
                    for v in q.iter_mut() {
                        *v += (r.next_f64() * 2.0 - 1.0) * size;
                    }
                    q
                })
                .collect();
            if let HitBody::Ship { guns: g, .. } = &t.body {
                for (gp, _) in g {
                    at.push([gp.x + r.next_f64() - 0.5, gp.y + r.next_f64() - 0.5, gp.z + r.next_f64() - 0.5]);
                }
            }
            for q in at {
                for side in [1u8, 2] {
                    for rad in [0.25, 0.3, 0.6] {
                        let want = sim.hit_test(q[0], q[1], q[2], side, rad);
                        let got = snap.hit_test(q[0], q[1], q[2], side, rad);
                        assert_eq!(got, want, "step {step}: ({q:?}, side {side}, rad {rad})");
                        points += 1;
                        if let Some(h) = got {
                            hits += 1;
                            match h {
                                ngc_war::tick::HitT::Gun(..) => guns += 1,
                                ngc_war::tick::HitT::Struct(..) => structs += 1,
                                ngc_war::tick::HitT::Unit(id) => {
                                    if snap.ships.iter().any(|s| s.unit.id == id) {
                                        ships += 1
                                    } else {
                                        spheres += 1
                                    }
                                }
                                ngc_war::tick::HitT::Player => unreachable!(),
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "{snaps} snapshots, {points} points: {hits} hits (gun mounts {guns}, hulls {ships}, aircraft and units \
         {spheres}, structures {structs}), every answer the war's"
    );
    assert!(guns > 0 && ships > 0 && spheres > 0 && structs > 0);
}
