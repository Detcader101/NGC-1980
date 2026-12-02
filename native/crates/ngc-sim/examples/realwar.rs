//! A whole war on real rounds (scale1, findings/native-scale.md): SIM MODE's war (headless.mjs's options: both CPU
//! commanders, the strike wing, the telemetry) on `Scale::Source` and on `Scale::Real` from the same seed, side by
//! side: the rounds fired and the rounds that hit by kind and side, the first hit of each side, the units lost by
//! type, how the war ended and when, and `ngc_sim::check` (`sanity` every game minute, `runaways` at the end).
//!
//! `cargo run --release -j 4 -p ngc-sim --example realwar` (`--min M`, 30 by default; `--seeds 4,21`). Prints
//! markdown.
use std::collections::BTreeMap;
use std::time::Instant;

use ngc_air::rounds::Scale;
use ngc_sim::{Player, Sim, SimOptions, bake_ground, check};
use ngc_war::war::WarFx;

#[derive(Default)]
struct Tally {
    shots: BTreeMap<String, u64>,
    hits: BTreeMap<String, u64>,
    first_hit: [Option<f64>; 3],
    lost: BTreeMap<String, u64>,
    end: Option<(String, String, f64)>,
    minutes: f64,
    bad: Vec<String>,
    ms: f64,
    owners: [usize; 3],
    /// the step's phases (`Sim::laps`), summed ms
    laps: BTreeMap<&'static str, f64>,
}

fn run(seed: u32, scale: Scale, min: f64, grid: &std::rc::Rc<Vec<f32>>) -> Tally {
    let mut sim = Sim::new(&SimOptions { seed, scale, grid: Some(grid.clone()), ..SimOptions::default() });
    sim.profile(true);
    let pl = Player::none();
    let dt = 1.0 / 60.0;
    let mut t = Tally::default();
    let mut kind_of: BTreeMap<u64, (String, u8)> = BTreeMap::new();
    let t0 = Instant::now();
    let mut next_check = 60.0;
    while sim.time() < min * 60.0 && sim.over().is_none() {
        sim.step(dt, &pl);
        for (k, ms) in sim.laps() {
            *t.laps.entry(k).or_default() += ms;
        }
        let ev = sim.events();
        for f in ev.war {
            match f {
                WarFx::Shot { id, kind, side, .. } => {
                    *t.shots.entry(format!("{side} {kind}")).or_default() += 1;
                    kind_of.insert(*id, (kind.clone(), *side));
                }
                WarFx::Impact { id, kind, side, hit: Some(_), .. } => {
                    *t.hits.entry(format!("{side} {kind}")).or_default() += 1;
                    if t.first_hit[*side as usize].is_none() {
                        t.first_hit[*side as usize] = Some(sim.time());
                    }
                    kind_of.remove(id);
                }
                WarFx::Impact { id, .. } => {
                    kind_of.remove(id);
                }
                _ => {}
            }
        }
        for l in ev.lost {
            *t.lost.entry(format!("{} {}", l.side, l.ty)).or_default() += 1;
        }
        if sim.time() >= next_check {
            next_check += 60.0;
            if let Some(s) = check::sanity(&sim) {
                t.bad.push(format!("{:.0} s: {s}", sim.time()));
            }
        }
    }
    t.ms = t0.elapsed().as_secs_f64() * 1e3;
    t.minutes = sim.time() / 60.0;
    t.end = sim.over().map(|(a, b)| (a.to_string(), b.to_string(), sim.time()));
    if let Some(s) = check::sanity(&sim) {
        t.bad.push(format!("end: {s}"));
    }
    for r in check::runaways(&sim) {
        t.bad.push(format!("runaway: {r}"));
    }
    for i in sim.islands() {
        t.owners[i.owner as usize] += 1;
    }
    t
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let min: f64 = arg("--min").map_or(30.0, |s| s.parse().unwrap());
    let seeds: Vec<u32> = arg("--seeds").map_or(vec![4, 21], |s| s.split(',').map(|x| x.parse().unwrap()).collect());
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    println!("Load average before: {}", load.split_whitespace().take(3).collect::<Vec<_>>().join(" / "));
    let grid = bake_ground();
    for seed in seeds {
        let a = run(seed, Scale::Source, min, &grid);
        let b = run(seed, Scale::Real, min, &grid);
        println!("\n### Seed {seed}, up to {min} game minutes\n");
        println!("| | Scale::Source | Scale::Real |");
        println!("|---|---|---|");
        let end = |t: &Tally| {
            t.end.as_ref().map_or(format!("running at {:.1} min", t.minutes), |(r, w, s)| {
                format!("{r} ({w}) at {:.1} min", s / 60.0)
            })
        };
        println!("| the war | {} | {} |", end(&a), end(&b));
        println!(
            "| islands blue / red / neutral at the end | {} / {} / {} | {} / {} / {} |",
            a.owners[1], a.owners[2], a.owners[0], b.owners[1], b.owners[2], b.owners[0]
        );
        let fh = |t: &Tally, s: usize| t.first_hit[s].map_or("-".into(), |x| format!("{x:.1} s"));
        println!("| first hit by blue / red | {} / {} | {} / {} |", fh(&a, 1), fh(&a, 2), fh(&b, 1), fh(&b, 2));
        println!(
            "| check (sanity each minute, runaways at the end) | {} | {} |",
            if a.bad.is_empty() { "clean".into() } else { a.bad.join("; ") },
            if b.bad.is_empty() { "clean".into() } else { b.bad.join("; ") }
        );
        println!("| wall time | {:.1} s | {:.1} s |", a.ms / 1e3, b.ms / 1e3);
        let keys: std::collections::BTreeSet<&&str> = a.laps.keys().chain(b.laps.keys()).collect();
        for k in keys {
            let per = |t: &Tally| t.laps.get(*k).copied().unwrap_or(0.0) / (t.minutes * 3600.0);
            println!("| phase {k}, ms a step | {:.3} | {:.3} |", per(&a), per(&b));
        }
        let keys: std::collections::BTreeSet<&String> = a.shots.keys().chain(b.shots.keys()).collect();
        for k in keys {
            let g = |t: &Tally| {
                let s = t.shots.get(k).copied().unwrap_or(0);
                let h = t.hits.get(k).copied().unwrap_or(0);
                format!("{s} fired, {h} hit ({:.1} %)", if s > 0 { 100.0 * h as f64 / s as f64 } else { 0.0 })
            };
            println!("| rounds side {k} | {} | {} |", g(&a), g(&b));
        }
        let keys: std::collections::BTreeSet<&String> = a.lost.keys().chain(b.lost.keys()).collect();
        for k in keys {
            println!(
                "| lost: side {k} | {} | {} |",
                a.lost.get(k).copied().unwrap_or(0),
                b.lost.get(k).copied().unwrap_or(0)
            );
        }
    }
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    println!("\nLoad average after: {}", load.split_whitespace().take(3).collect::<Vec<_>>().join(" / "));
}
