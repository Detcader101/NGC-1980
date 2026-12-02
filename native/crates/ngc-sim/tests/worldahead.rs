//! The lived-in world built ahead of need ([`SimOptions::world_ahead`]): no war step generates a cell.
//!
//! `world_ahead_builds_at_load` (runs every time): with the option the cells are built at load and no query, out to
//! the map's edge, generates another; without it (SIM MODE) the first query out there does. `world_ahead_error`
//! (`--ignored`, ~1 min in release): what the ground then answers differently, against the world as SIM MODE's
//! war builds it lazily and against the whole map generated.
use std::time::Instant;

use ngc_sim::{Sim, SimOptions, WORLD_AHEAD, bake_ground};
use ngc_war::SimZone;
use ngc_war::zone::GRID_EXT;
use ngc_world::net::CELL;

#[test]
fn world_ahead_builds_at_load() {
    let grid = bake_ground();
    let t0 = Instant::now();
    let sim = Sim::new(&SimOptions { grid: Some(grid.clone()), world_ahead: Some(WORLD_AHEAD), ..Default::default() });
    let load = t0.elapsed().as_secs_f64();
    // rings 1 to 4 round the zone's four cells: 10 x 10 less 4
    let n = sim.zone().net.cells_ready();
    assert_eq!(n, 96, "the cells out to 8 km");
    assert!(sim.zone().net.is_frozen());
    let mut x = -29_900.0;
    while x < 29_900.0 {
        for z in [-29_900.0, -7_000.0, 3_000.0, 12_345.0, 29_900.0] {
            let h = sim.terrain_h(x, z);
            assert!(h.is_finite());
            let h = sim.terrain_h(z, x);
            assert!(h.is_finite());
        }
        x += 700.0;
    }
    assert_eq!(sim.zone().net.cells_ready(), n, "a query built a cell");
    println!("world ahead: {n} cells at load; Sim::new {load:.2} s (debug build)");

    let lazy = Sim::new(&SimOptions { grid: Some(grid), ..Default::default() });
    assert_eq!(lazy.zone().net.cells_ready(), 0);
    assert!(!lazy.zone().net.is_frozen());
    lazy.terrain_h(0.0, 3000.0);
    assert_eq!(lazy.zone().net.cells_ready(), 1, "SIM MODE generates on first touch");
}

/// Compares two grounds over the cells (i, j) with `keep(i, j)`, every `step` metres: (points, points that differ,
/// worst |dh|, mean |dh| of those that differ, worst place).
fn compare(
    a: &mut SimZone,
    b: &mut SimZone,
    keep: impl Fn(i64, i64) -> bool,
    step: f64,
) -> (usize, usize, f64, f64, [f64; 2]) {
    let (mut n, mut d, mut worst, mut sum, mut at) = (0usize, 0usize, 0.0f64, 0.0f64, [0.0; 2]);
    let mut z = -30_000.0 + step / 2.0;
    while z < 30_000.0 {
        let mut x = -30_000.0 + step / 2.0;
        while x < 30_000.0 {
            // (inside the baked table the war reads the table, not this ground)
            if x.abs().max(z.abs()) >= GRID_EXT && keep((x / CELL).floor() as i64, (z / CELL).floor() as i64) {
                n += 1;
                let dh = (a.exact(x, z) - b.exact(x, z)).abs();
                if dh > 0.0 {
                    d += 1;
                    sum += dh;
                    if dh > worst {
                        worst = dh;
                        at = [x, z];
                    }
                }
            }
            x += step;
        }
        z += step;
    }
    (n, d, worst, if d > 0 { sum / d as f64 } else { 0.0 }, at)
}

fn line(what: &str, r: (usize, usize, f64, f64, [f64; 2])) {
    println!(
        "{what}: {} points, {} differ ({:.2} %), worst {:.4} m at ({:.0}, {:.0}), mean of those {:.4} m",
        r.0,
        r.1,
        r.1 as f64 / r.0 as f64 * 100.0,
        r.2,
        r.4[0],
        r.4[1],
        r.3
    );
}

#[test]
#[ignore]
fn world_ahead_error() {
    let ring = |c: i64| c.max(-1 - c);
    let t0 = Instant::now();
    // the program's world: rings to 8 km, then frozen
    let mut ahead = SimZone::new();
    ahead.net.build_ahead(WORLD_AHEAD);
    ahead.net.freeze(true);
    // the whole map, generated in the same order
    let mut full = SimZone::new();
    full.net.build_ahead(30_400.0);
    full.net.freeze(true);
    println!(
        "built: {} and {} cells in {:.1} s",
        ahead.net.cells_ready(),
        full.net.cells_ready(),
        t0.elapsed().as_secs_f64()
    );
    // 1. beyond the radius: what the frozen world gets wrong
    line(
        "beyond 8 km (frozen against the whole map), every 40 m",
        compare(&mut ahead, &mut full, |i, j| ring(i).max(ring(j)) >= 5, 40.0),
    );
    // 2. inside the radius: the whole map's later cells against the ring's own
    line(
        "inside 8 km, outside the zone (the ring against the whole map), every 10 m",
        compare(&mut ahead, &mut full, |i, j| (1..5).contains(&ring(i).max(ring(j))), 10.0),
    );
    // 3. what SIM MODE's lazy wars build: seed 4's cells (0, 1) then (-1, 1); seed 7's nine; against the ring
    for (name, cells) in [
        ("seed 4", vec![(0, 1), (-1, 1)]),
        ("seed 7", vec![(0, 1), (1, 0), (2, 0), (1, -1), (1, 1), (2, 1), (2, -1), (1, -2), (0, -2)]),
    ] {
        let mut lazy = SimZone::new();
        for &(i, j) in &cells {
            lazy.net.cell_ready(i, j);
        }
        lazy.net.freeze(true);
        line(
            &format!("{name}'s lazily built cells {cells:?} (the ring against SIM MODE's), every 10 m"),
            compare(&mut ahead, &mut lazy, |i, j| cells.contains(&(i, j)), 10.0),
        );
    }
}
