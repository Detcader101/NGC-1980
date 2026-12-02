//! tools/worldbench.mjs's assertions, ported unchanged (default arguments: centre (3600, 1800), a 9 km square):
//! generation cost per cell, the steepest road, towns and roads exist, road centrelines sit on the terrain, roadAt
//! finds a road under its own centreline, and two generators fed in opposite orders agree on the ground.

use std::time::Instant;

use ngc_world::net::{CELL, Net};

const CX: f64 = 3600.0;
const CZ: f64 = 1800.0;
const SIZE: f64 = 9000.0;

fn probe(k: u64) -> (f64, f64) {
    let half = SIZE / 2.0;
    (CX - half + ((k * 7919) % 1000) as f64 / 1000.0 * SIZE, CZ - half + ((k * 104729) % 997) as f64 / 997.0 * SIZE)
}

#[test]
fn worldbench() {
    let mut net = Net::new();
    // ---- generation cost
    let t0 = Instant::now();
    net.ensure(CX, CZ);
    let first = t0.elapsed().as_secs_f64() * 1000.0;
    let mut times = Vec::new();
    for k in 1..=6 {
        let t0 = Instant::now();
        net.ensure(CX + k as f64 * CELL, CZ);
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    println!("first cell {first:.0} ms, next cells eastward: {times:.0?} ms");
    assert!(times.iter().cloned().fold(0.0, f64::max) < 120.0, "a new cell costs < 120 ms on the main thread");

    // ---- the area
    let half = SIZE / 2.0;
    let (x0, z0) = (CX - half, CZ - half);
    let mut z = z0;
    while z <= z0 + SIZE {
        let mut x = x0;
        while x <= x0 + SIZE {
            net.ensure(x, z);
            x += CELL / 2.0;
        }
        z += CELL / 2.0;
    }
    let roads: Vec<usize> = net
        .roads
        .iter()
        .filter(|r| r.xs.iter().zip(&r.zs).any(|(&x, &z)| (x as f64 - CX).abs() < half && (z as f64 - CZ).abs() < half))
        .map(|r| r.id)
        .collect();
    let mut max_g: f64 = 0.0;
    for &id in &roads {
        let r = &net.roads[id];
        for i in 1..r.xs.len() {
            let d = ((r.xs[i] - r.xs[i - 1]) as f64).hypot((r.zs[i] - r.zs[i - 1]) as f64);
            let g = if d > 0.5 { (r.ys[i] as f64 - r.ys[i - 1] as f64).abs() / d } else { 0.0 };
            max_g = max_g.max(g);
        }
    }
    let setts =
        net.settlements.iter().filter(|s| !s.zone && (s.x - CX).abs() < half && (s.z - CZ).abs() < half).count();
    println!("{setts} settlements, {} roads in the area; steepest grade {:.1} %", roads.len(), max_g * 100.0);
    assert!(max_g < 0.16, "no road steeper than 16%");
    assert!(setts > 3 && roads.len() > 5, "there are towns and roads");

    // ---- the road bed: on a road the physics height is the road's own height
    let (mut bad, mut tot, mut worst) = (0, 0, 0.0f64);
    for &id in &roads {
        let (xs, zs, ys, br) = {
            let r = &net.roads[id];
            (r.xs.clone(), r.zs.clone(), r.ys.clone(), r.br.clone())
        };
        let mut i = 0;
        while i + 1 < xs.len() {
            if br[i] != 0 || (i > 0 && br[i - 1] != 0) {
                i += 3;
                continue;
            }
            let h = net.island_h(xs[i] as f64, zs[i] as f64);
            let e = (h - ys[i] as f64).abs();
            tot += 1;
            if e > 0.05 {
                bad += 1;
            }
            worst = worst.max(e);
            i += 3;
        }
    }
    println!("road centrelines: {bad}/{tot} samples off by > 5 cm (worst {worst:.2} m)");
    assert!((bad as f64) / (tot as f64) < 0.01, "road centrelines sit on the terrain");
    if let Some(&q) = roads.iter().find(|&&id| net.roads[id].kind == ngc_world::net::RoadKind::Link) {
        let m = net.roads[q].xs.len() / 2;
        let (x, z) = (net.roads[q].xs[m] as f64, net.roads[q].zs[m] as f64);
        let ra = net.road_at(x, z);
        assert!(ra.is_some_and(|ra| ra.road == q as i64), "roadAt finds the road under its own centreline");
    }

    // ---- determinism: a second generator does the area in the opposite order and must give the same ground
    let mut other = Net::new();
    let mut z = CZ + SIZE / 2.0;
    while z >= CZ - SIZE / 2.0 {
        let mut x = CX + SIZE / 2.0;
        while x >= CX - SIZE / 2.0 {
            other.ensure(x, z);
            x -= CELL / 2.0;
        }
        z -= CELL / 2.0;
    }
    let theirs: Vec<f64> = (0..20000)
        .map(|k| {
            let (x, z) = probe(k);
            other.island_h(x, z)
        })
        .collect();
    let mut diff: f64 = 0.0;
    for (k, &v) in theirs.iter().enumerate() {
        let (x, z) = probe(k as u64);
        diff = diff.max((net.island_h(x, z) - v).abs());
    }
    println!("two generators in opposite orders: worst {diff:.1e} m over 20000 points");
    assert!(diff < 2e-3, "two processes generating in opposite orders agree on the ground");
}
