//! What the threaded war's snapshot costs: building one after a step (the war's thread pays it), and a program's read
//! of one (its frame pays it): every unit placed between the last two snapshots, every Marine and machine matched and
//! placed, every list walked.
//!
//! `cargo run --release -j 6 -p ngc-sim --example snapcost` (about two minutes). Two wars as examples/cost.rs runs
//! them (a program's war, dt 1/60, the lived-in world built ahead): seed 4 with the listener far (10 game minutes)
//! and seed 4 with the listener 60 m from the busiest fight (20 game minutes; the table over the steps with a battle
//! on its detailed path). "posed": the men whose snapshot carries the rich Marine's pose (`Marine::soldier`; the read
//! clones each, as a program does to lay its overlays on). Each step's cost is the lowest of `--repeat` runs (2). Prints markdown.
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use ngc_sim::snap::{Batch, Snapshot};
use ngc_sim::thread::{Frame, lerp, lerp_angle, matched};
use ngc_sim::{FAR_EAR, Player, Sim, SimOptions, WORLD_AHEAD, bake_ground};

/// The battle ear of examples/cost.rs: 60 m south and 20 m up of the busiest fight's centroid.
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
        let k = (n[1] + n[2]) as f64;
        if best.is_none_or(|(bk, _)| key > bk) {
            best = Some((key, [c[0] / k, c[1] / k, c[2] / k]));
        }
    }
    best.map(|(_, c)| [c[0], c[1] + 20.0, c[2] + 60.0])
}

/// A program's read of a frame: everything placed and walked; returns a checksum so nothing is optimised away.
fn read(f: &Frame, at: Instant) -> f64 {
    let a = f.alpha(at);
    let mut s = 0.0;
    for (_, p, q) in f.unit_poses(a) {
        s += p[0] + q[3];
    }
    let prev = f.prev.as_ref().unwrap();
    for (m, p) in matched(&f.now.marines, &prev.marines) {
        let b = &m.body;
        let (x, yaw) = match p {
            Some(p) => (lerp([p.body.x, p.body.y, p.body.z], [b.x, b.y, b.z], a)[0], lerp_angle(p.body.yaw, b.yaw, a)),
            None => (b.x, b.yaw),
        };
        s += x + yaw + b.stance.len() as f64;
        // a man on the rich branch: the program clones his pose to lay its overlays on (CDX-20261114-032)
        if let Some(p) = &m.soldier {
            let mut pose = p.source.pose.clone();
            pose["down"] = false.into();
            s += pose["speed"].as_f64().unwrap_or(0.0);
        }
    }
    for (m, p) in matched(&f.now.machines, &prev.machines) {
        s += p.map_or(m.pos, |p| lerp(p.pos, m.pos, a))[0];
    }
    for (r, p) in matched(&f.now.rounds, &prev.rounds) {
        s += p.map_or(r.pos, |p| lerp(p.pos, r.pos, a))[1];
    }
    s += f.now.ships.iter().map(|x| x.heave).sum::<f64>();
    s += f.now.rotary.iter().map(|x| x.rotor).sum::<f64>();
    s += f.now.aircraft.iter().map(|x| x.gear).sum::<f64>();
    s += f.now.islands.iter().map(|i| i.structures.len() as f64).sum::<f64>();
    s += f.now.sams.len() as f64 + f.now.ground_rounds.len() as f64;
    s += f.now.squads.iter().map(|q| q.figs.iter().map(|g| g.pos[0]).sum::<f64>()).sum::<f64>();
    s += f.now.deck_crews.len() as f64;
    if let Some(d) = &f.now.albatross {
        s += d.at(f.war_time(at)).heave;
    }
    s
}

struct Run {
    build: Vec<f64>,
    read: Vec<f64>,
    near: Vec<bool>,
    counts: Vec<[usize; 5]>,
}

fn pass(minutes: f64, battle: bool, grid: &Rc<Vec<f32>>) -> Run {
    let o = SimOptions {
        seed: 4,
        grid: Some(grid.clone()),
        telemetry: false,
        headless: false,
        world_ahead: Some(WORLD_AHEAD),
        ..SimOptions::default()
    };
    let mut sim = Sim::new(&o);
    let pl = Player::none();
    let dt = 1.0 / 60.0;
    let n = (minutes * 60.0 / dt).round() as usize;
    let mut r = Run { build: Vec::new(), read: Vec::new(), near: Vec::new(), counts: Vec::new() };
    let mut next_look = 0.0;
    let base = Instant::now();
    let mut prev: Option<Arc<Snapshot>> = None;
    let mut chk = 0.0;
    for i in 0..n {
        if sim.over().is_some() {
            break;
        }
        if battle && sim.time() >= next_look {
            next_look = sim.time() + 1.0;
            sim.set_ear(battle_ear(&sim).unwrap_or(FAR_EAR));
        }
        sim.step(dt, &pl);
        let due = base + std::time::Duration::from_secs_f64(i as f64 * dt);
        let t = Instant::now();
        let s = Arc::new(Snapshot::take(&sim, dt, due, 1.0));
        r.build.push(t.elapsed().as_secs_f64() * 1e3);
        let f = Frame { now: s.clone(), prev: prev.clone().or_else(|| Some(s.clone())), events: Batch::none() };
        let t = Instant::now();
        chk += read(&f, due + std::time::Duration::from_millis(5));
        r.read.push(t.elapsed().as_secs_f64() * 1e3);
        r.near.push(sim.ground_war().sim.battles.iter().any(|b| b.near && !b.units.is_empty()));
        r.counts.push([
            s.units.len(),
            s.marines.len(),
            s.rounds.len() + s.ground_rounds.len(),
            s.squads.len(),
            s.marines.iter().filter(|m| m.soldier.is_some()).count(),
        ]);
        prev = Some(s);
    }
    assert!(chk.is_finite() || chk.is_nan());
    r
}

fn stats(v: &mut [f64]) -> (f64, f64, f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    v.sort_by(f64::total_cmp);
    let p = |q: f64| v[((v.len() - 1) as f64 * q) as usize];
    (mean, p(0.5), p(0.99), v[v.len() - 1])
}

fn main() {
    let mut repeat = 2;
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--repeat") {
        repeat = args[i + 1].parse().unwrap();
    }
    let load = || {
        std::fs::read_to_string("/proc/loadavg").unwrap_or_default().split(' ').take(3).collect::<Vec<_>>().join(" ")
    };
    let l0 = load();
    let grid = bake_ground();
    println!(
        "| war | steps | units, Marines, rounds, squads, posed (mean / most) | build: mean | median | p99 | worst | read: mean | median | p99 | worst |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    for (name, minutes, battle) in [
        ("seed 4, the listener far, 10 min", 10.0, false),
        ("seed 4, the listener at a battle, 20 min (near steps)", 20.0, true),
    ] {
        let runs: Vec<Run> = (0..repeat).map(|_| pass(minutes, battle, &grid)).collect();
        let n = runs.iter().map(|r| r.build.len()).min().unwrap();
        let keep = |i: usize| !battle || runs[0].near[i];
        let idx: Vec<usize> = (0..n).filter(|&i| keep(i)).collect();
        let mut b: Vec<f64> = idx.iter().map(|&i| runs.iter().map(|r| r.build[i]).fold(f64::MAX, f64::min)).collect();
        let mut rd: Vec<f64> = idx.iter().map(|&i| runs.iter().map(|r| r.read[i]).fold(f64::MAX, f64::min)).collect();
        let c = &runs[0].counts;
        let mean_c = |k: usize| idx.iter().map(|&i| c[i][k]).sum::<usize>() as f64 / idx.len().max(1) as f64;
        let max_c = |k: usize| idx.iter().map(|&i| c[i][k]).max().unwrap_or(0);
        let (bm, bmed, b99, bw) = stats(&mut b);
        let (rm, rmed, r99, rw) = stats(&mut rd);
        println!(
            "| {name} | {} | {:.0} / {}, {:.0} / {}, {:.0} / {}, {:.0} / {}, {:.1} / {} | {bm:.4} ms | {bmed:.4} | {b99:.4} | {bw:.3} ms | {rm:.4} ms | {rmed:.4} | {r99:.4} | {rw:.3} ms |",
            idx.len(),
            mean_c(0),
            max_c(0),
            mean_c(1),
            max_c(1),
            mean_c(2),
            max_c(2),
            mean_c(3),
            max_c(3),
            mean_c(4),
            max_c(4)
        );
    }
    println!("\nLoad average {l0} before, {} after; each step the lowest of {repeat} runs.", load());
}
