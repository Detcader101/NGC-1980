//! A war on the native terrain (`SimOptions::terrain = Native`, ngc-world's generator; a native departure): the
//! same war as SIM MODE's in everything but the natural ground between the sites and roads. Checked by the runner's
//! own invariants (no NaN, no runaway), and by the ground's: no Marine or machine below the ground it stands on, the
//! men and machines getting as far as on the source ground (none held up by the new slopes), the pads, bases and
//! landing hards where they were. `NATIVE_WAR_MIN` (default 10) and `NATIVE_WAR_SEED` (default 4) set the run.
mod common;

use std::collections::HashMap;

use common::{Cfg, run_war_with, summary};
use ngc_sim::{Sim, SimOptions, TerrainProfile, bake_ground_for};

#[derive(Default)]
struct Ground {
    /// the deepest any Marine or machine stood below the ground (m) and where
    below: (f64, String),
    samples: usize,
    /// per unit: (where it was 180 s ago, alive)
    trail: HashMap<String, Vec<(f64, f64, f64)>>,
}

fn sample(sim: &Sim, g: &mut Ground) {
    g.samples += 1;
    let t = sim.time();
    let mut look = |key: String, x: f64, y: f64, z: f64, what: &str| {
        let e = sim.terrain_h(x, z).max(0.0) - y;
        if e > g.below.0 {
            g.below = (e, format!("{what} at ({x:.0}, {z:.0}), t {t:.0}"));
        }
        g.trail.entry(key).or_default().push((t, x, z));
    };
    for m in sim.marines().filter(|m| m.alive) {
        look(format!("m{}", m.id), m.body.x, m.body.y, m.body.z, "a Marine");
    }
    for m in sim.machines().filter(|m| m.alive) {
        look(format!("v{}", m.id), m.pos[0], m.pos[1], m.pos[2], m.kind);
    }
}

/// How far the ground units went: (units, km walked or driven in all, units that moved over 50 m from where they
/// were first seen).
fn travel(g: &Ground) -> (usize, f64, usize) {
    let (mut km, mut went) = (0.0, 0);
    for tr in g.trail.values() {
        for w in tr.windows(2) {
            km += ((w[1].1 - w[0].1).powi(2) + (w[1].2 - w[0].2).powi(2)).sqrt() / 1000.0;
        }
        if tr.iter().any(|p| ((p.1 - tr[0].1).powi(2) + (p.2 - tr[0].2).powi(2)).sqrt() > 50.0) {
            went += 1;
        }
    }
    (g.trail.len(), km, went)
}

fn run(terrain: TerrainProfile, seed: u32, minutes: f64) -> (common::Outcome, Ground) {
    let grid = bake_ground_for(terrain);
    let c = Cfg { terrain, ..Cfg::new(seed, minutes) };
    let mut g = Ground::default();
    let mut i = 0usize;
    let o = run_war_with(c, &grid, |sim| {
        if i.is_multiple_of(30) {
            sample(sim, &mut g);
        }
        i += 1;
    });
    summary(&format!("a war on the {} ground", terrain.name()), c, &o);
    (o, g)
}

/// Ten minutes of seed 4 on both grounds: the native war ends as cleanly as the source's.
#[test]
fn a_war_on_the_native_ground() {
    let minutes: f64 = std::env::var("NATIVE_WAR_MIN").ok().and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let seed: u32 = std::env::var("NATIVE_WAR_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    let mut rows = Vec::new();
    for terrain in [TerrainProfile::Source, TerrainProfile::Native] {
        let (o, g) = run(terrain, seed, minutes);
        let (units, km, went) = travel(&g);
        println!(
            "  ground: deepest below the ground {:.2} m ({}); {units} Marines and machines went {km:.1} km in all, {went} of them over 50 m from where they started",
            g.below.0, g.below.1
        );
        assert!(o.bad.is_none(), "{}: the war went wrong: {:?}", terrain.name(), o.bad);
        assert!(o.anomalies.is_empty(), "{}: runaway units: {:?}", terrain.name(), o.anomalies);
        assert!(g.below.0 < 0.5, "{}: a unit below the ground: {:?}", terrain.name(), g.below);
        rows.push((o.digest, km, went));
    }
    // (the native war is its own war: another digest; its men and machines get about as far as on the source ground)
    assert_ne!(rows[0].0, rows[1].0);
    assert!(
        rows[1].1 > rows[0].1 * 0.8 && rows[1].2 + 5 >= rows[0].2 * 4 / 5,
        "travel: source {:?}, native {:?}",
        rows[0],
        rows[1]
    );
}

/// The war's pads and cave bases are where they were and at the same heights on the native ground.
#[test]
fn the_war_keeps_its_pads() {
    let a = Sim::new(&SimOptions { grid: Some(bake_ground_for(TerrainProfile::Source)), ..SimOptions::default() });
    let b = Sim::new(&SimOptions {
        grid: Some(bake_ground_for(TerrainProfile::Native)),
        terrain: TerrainProfile::Native,
        ..SimOptions::default()
    });
    let (za, zb) = (a.zone(), b.zone());
    for (p, q) in za.pads.iter().zip(&zb.pads) {
        assert_eq!((p.x, p.z, p.h), (q.x, q.z, q.h));
    }
    for (p, q) in za.bases.iter().zip(&zb.bases) {
        assert_eq!((p.x, p.z, p.h), (q.x, q.z, q.h));
    }
    assert_eq!(za.hards.len(), zb.hards.len(), "the landing hards");
    // the same place, direction, run-in, length and slope (the planner's score and the box differ by millimetres:
    // they read the ground beside the concrete)
    for (p, q) in za.hards.iter().zip(&zb.hards) {
        assert_eq!(
            (p.isl, p.x, p.z, p.fx, p.fz, p.g, p.u0, p.u1, p.y0, p.w, p.yaw),
            (q.isl, q.x, q.z, q.fx, q.fz, q.g, q.u0, q.u1, q.y0, q.w, q.yaw),
            "{}",
            p.name
        );
        assert!(
            (p.bx0 - q.bx0).abs() + (p.bx1 - q.bx1).abs() + (p.bz0 - q.bz0).abs() + (p.bz1 - q.bz1).abs() < 0.05,
            "{}",
            p.name
        );
    }
    assert_eq!(za.carrier_start, zb.carrier_start);
    assert_eq!(za.enemy_start, zb.enemy_start);
}
