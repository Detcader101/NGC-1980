//! A war with no tape (moved from ngc-war's tests/nativewar.rs, ninth war pass): built from a seed as
//! tools/sim/headless.mjs builds one (SIM MODE: the zone's baked ground, both CPU commanders, the camera far away),
//! stepped for ten minutes of game time with every domain on a ported crate through [`ngc_sim::Sim`].
//!
//! It cannot be compared value for value with the JS (there is no tape): it is checked by the invariants SIM MODE's
//! own runner checks (headless.mjs `runaways` and `sanity`), and it prints what happened. `NATIVE_WAR_MIN` (minutes,
//! default 10) and `NATIVE_WAR_SEED` (default 4) set the run.
mod common;

use common::{Cfg, run_war, run_war_with, summary};
use ngc_sim::view::GroundEvent;
use ngc_sim::{UnitClass, UnitState, bake_ground};

/// A native war (the program's war, no tape): ten minutes of seed 4, its summary, the runner's own invariants (no NaN,
/// no runaway unit, no error).
#[test]
fn native_war_ten_minutes() {
    let minutes: f64 = std::env::var("NATIVE_WAR_MIN").ok().and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let seed: u32 = std::env::var("NATIVE_WAR_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    let grid = bake_ground();
    // NATIVE_WAR_AHEAD=1: the lived-in world built at load (SimOptions::world_ahead)
    let ahead = std::env::var("NATIVE_WAR_AHEAD").is_ok_and(|s| s == "1");
    let c = Cfg { ahead, ..Cfg::new(seed, minutes) };
    let o = run_war(c, &grid);
    summary("a native war", c, &o);
    assert!(o.bad.is_none(), "the war went wrong: {:?}", o.bad);
    assert!(o.anomalies.is_empty(), "runaway units: {:?}", o.anomalies);
    assert!(o.time > 0.0 && o.steps > 0 && o.samples_finite);
}

fn finite(v: &[f64]) -> bool {
    v.iter().all(|x| x.is_finite())
}
fn unit_quat(q: [f64; 4]) -> bool {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    (n - 1.0).abs() < 1e-6
}

/// The read-back a program draws from, every step of four minutes of a war: every view is there for every record,
/// finite, with unit quaternions; the events agree with the war's state (a shot is a round in the air or one that
/// ended in the same step, a loss is a unit that stood).
#[test]
fn read_back() {
    let grid = bake_ground();
    let c = Cfg::new(21, 4.0);
    let mut seen = [0usize; 12];
    let o = run_war_with(c, &grid, |sim| {
        let w = sim.war();
        let units: Vec<_> = sim.units().collect();
        assert_eq!(units.len(), w.units.len());
        for u in &units {
            assert!(finite(&u.pos) && finite(&u.vel) && finite(&u.att), "unit {} {} not finite: {u:?}", u.id, u.ty);
            assert!(unit_quat(u.att), "unit {} {}: attitude {:?}", u.id, u.ty, u.att);
            if u.state == UnitState::OnDeck {
                seen[10] += 1;
            }
        }
        let ships: Vec<_> = sim.ships().collect();
        assert_eq!(ships.len(), w.units.iter().filter(|u| u.dims).count());
        for s in &ships {
            assert!(finite(&s.pose_pos) && finite(&[s.heave, s.pitch, s.roll, s.speed]));
            assert_eq!(s.unit.class, UnitClass::Ship);
            for g in &s.guns {
                assert!(finite(&g.pos));
            }
            seen[0] += 1;
        }
        for r in sim.rotary() {
            assert_eq!(r.unit.class, UnitClass::Rotary);
            assert!(r.rotor.is_finite() && r.ramp.is_finite() && r.fold.is_finite());
            if r.airframe == "mv22" {
                assert!(r.nacelle.is_some_and(f64::is_finite));
            }
            seen[1] += 1;
        }
        for a in sim.aircraft() {
            assert_eq!(a.unit.class, UnitClass::Air);
            assert!(finite(&a.surf) && a.gear.is_finite());
            if a.kind == "escort" {
                assert!((20.0..=75.0).contains(&a.sweep), "an F-14A's sweep {}", a.sweep);
            } else {
                assert_eq!(a.sweep, 0.0);
            }
            seen[2] += 1;
        }
        let isl: Vec<_> = sim.islands().collect();
        assert_eq!(isl.len(), w.islands.len());
        for i in &isl {
            for s in &i.structures {
                assert!(finite(&s.pos));
                if let Some(g) = s.gun {
                    assert!(g.yaw.is_finite() && g.pitch.is_finite());
                    seen[3] += 1;
                }
            }
        }
        assert_eq!(sim.rounds().count(), w.proj.len());
        for r in sim.rounds() {
            assert!(finite(&r.pos) && finite(&r.vel));
        }
        seen[4] += sim.ground_rounds().count();
        for m in sim.marines() {
            assert!(finite(&[m.body.x, m.body.y, m.body.z, m.body.yaw]));
            seen[5] += 1;
        }
        for m in sim.machines() {
            assert!(finite(&m.pos) && m.yaw.is_finite());
            seen[6] += 1;
        }
        for q in sim.squads().iter() {
            for f in q.figs {
                assert!(finite(&[f.x, f.y, f.z, f.yaw]));
            }
            seen[7] += q.figs.len();
        }
        for c in sim.deck_crews() {
            assert_eq!(c.jerseys.len(), c.poses.len());
            seen[8] += c.poses.len();
        }
        let ev = sim.events();
        for e in ev.ground {
            if let Some(p) = e.at() {
                assert!(finite(&p), "a ground event's place: {e:?}");
            }
        }
        for l in ev.lost {
            assert!(w.unit(l.id).is_none_or(|u| u.dying || u.dead || u.sinking.is_some()));
            seen[9] += 1;
        }
        seen[11] += ev.war.iter().filter(|f| matches!(f, ngc_war::war::WarFx::Shot { .. })).count();
    });
    println!(
        "read-back over {} steps: ship views {}, rotary {}, aircraft {}, island guns {}, ground rounds {}, Marines {}, \
         machines {}, squad figures {}, deck crew poses {}, losses {}, on-deck unit frames {}, shots {}",
        o.steps,
        seen[0],
        seen[1],
        seen[2],
        seen[3],
        seen[4],
        seen[5],
        seen[6],
        seen[7],
        seen[8],
        seen[9],
        seen[10],
        seen[11]
    );
    assert!(o.bad.is_none() && o.anomalies.is_empty());
    // (seed 21's first four minutes: ships, Sea Knights and WASPs flying, the first landings, a fight on an island)
    for (k, what) in [(0, "ships"), (1, "rotary"), (3, "island guns"), (5, "Marines"), (7, "squad figures")] {
        assert!(seen[k] > 0, "no {what} seen in four minutes");
    }
}

/// A program's war (`headless` off): with the listener on the ALBATROSS her deck crew walk their rounds (SIM MODE
/// never moves them), every pose finite, the two deck-ops directors standing where the deck's queue has them.
#[test]
fn program_war_deck_crew() {
    use ngc_sim::{Player, Sim, SimOptions};
    let grid = bake_ground();
    let o = SimOptions { headless: false, telemetry: false, grid: Some(grid), ..SimOptions::default() };
    let mut sim = Sim::new(&o);
    let cid = sim.war().carrier.unwrap();
    let crew = |sim: &Sim| -> Vec<[f64; 3]> {
        let s = sim.ships().find(|s| s.unit.id == cid).unwrap();
        s.albatross.unwrap().crew.as_ref().unwrap().poses.iter().map(|p| [p.x, p.z, p.yaw]).collect()
    };
    let before = crew(&sim);
    let pl = Player::none();
    for _ in 0..(60 * 30) {
        let c = sim.unit(cid).unwrap().pos;
        sim.set_ear([c[0], c[1] + 30.0, c[2]]);
        sim.step(1.0 / 30.0, &pl);
    }
    let after = crew(&sim);
    assert_eq!(before.len(), after.len());
    assert!(after.iter().all(|p| finite(p)), "a deck crew pose not finite");
    let moved = before.iter().zip(&after).filter(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() > 0.5).count();
    println!("ALBATROSS deck crew: {} people, {moved} moved in a minute with the listener aboard", after.len());
    assert!(moved >= 3, "the deck crew should walk with the listener aboard ({moved} moved)");
    // the directors (the last two) where the deck's queue has them
    let ops = sim.deck_ops();
    let s = sim.ships().find(|s| s.unit.id == cid).unwrap();
    let m = &s.albatross.unwrap().crew.as_ref().unwrap().members;
    for p in m.iter().filter(|p| p.director.is_some()) {
        let d = &ops.directors[p.director.unwrap() as usize];
        assert_eq!((p.x0, p.z0), (d.lx, d.lz), "a director's post");
    }
    // SIM MODE's crew stand still
    let mut sm = Sim::new(&SimOptions { telemetry: false, grid: o.grid.clone(), ..SimOptions::default() });
    let b0 = crew(&sm);
    for _ in 0..300 {
        sm.step(1.0 / 30.0, &pl);
    }
    assert_eq!(b0, crew(&sm), "SIM MODE's deck crew do not walk");
}
