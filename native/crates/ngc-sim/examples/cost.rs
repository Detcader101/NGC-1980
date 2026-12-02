//! The war's cost bench: what a step of a program's war costs, as tables to paste into the findings.
//!
//! `cargo run --release -j 6 -p ngc-sim --example cost` (a few minutes). Two sets of wars:
//! - **far**: the listener far away (SIM MODE's ear: the ground war steps each battle every 0.2 s on its light path):
//!   seeds x step rates x the lived-in world built ahead or not;
//! - **battle**: the listener (`Sim::set_ear`, the camera) kept 60 m from the busiest fight (each game second: the
//!   battle with the most men of the weaker side, its living units' centroid, 60 m south and 20 m up), as a player
//!   watching it: the ground war then runs that battle every step on its detailed path (`groundsim.js`'s `near`,
//!   560 m) and puts up to 14 men within 120 m on the rich model. Its table is over the steps with a near battle only.
//!
//! Every war is run `--repeat` times and each step's time is the lowest of its runs (the war is a function of its
//! seed and the ear rule, so step i is the same work every run: the minimum strips most of what other processes on
//! the machine add). Prints the machine's load before and after: a timing taken while something else builds can be
//! several times too high.
//!
//! Options: `--min M` (game minutes, 10 far, 20 battle), `--seeds 4,21`, `--rates 60,120`, `--ahead both|on|off`
//! (far), `--battle-seeds 4,21`, `--battle-rates 60`, `--set far|battle|both`, `--repeat N` (2). The war is a
//! program's: no telemetry, not headless, both CPU commanders and the strike wing (the heavier case).
//!
//! The columns: load (`Sim::new`), the step's mean, median, 99th and 99.9th percentile and worst (ms), the steps over
//! 2 ms and their causes (a lived-in world cell generated in the step, else the host hook or the phase that took the
//! most). The split by domain (`Sim::profile`'s phases: the ground war `war.ground`; the air `war.air` and the strike
//! wing; the ships `sea` and `war.ships`; the guns `war.guns+aa` and the rounds `proj`; the rest) and the ground war's
//! own split (ngc-war's `prof` spans, exclusive: the battle maps' bake, the level of detail, the targets, the RUNAWAY
//! squad AI, the Marines' squad AI, field care, the Marines' bodies, the rich Marines, the machines, the ground
//! rounds, the rest of groundsim's step, the rest of the ground war's update).
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;

use ngc_sim::{FAR_EAR, Player, Sim, SimOptions, WORLD_AHEAD, bake_ground};

const DOMAINS: [&str; 5] = ["ground war", "air", "ships", "guns", "the rest"];

fn domain(phase: &str) -> usize {
    match phase {
        "war.ground" => 0,
        "war.air" | "strike" => 1,
        "sea" | "war.ships" => 2,
        "war.guns+aa" | "proj" => 3,
        _ => 4,
    }
}

/// The ground war's spans (ngc-war `prof`) and their column names.
const SPANS: [(&str, &str); 20] = [
    ("gs.maps", "maps' bake"),
    ("gs.lod", "detail"),
    ("gs.targets", "targets"),
    ("gs.squad_ai", "RUNAWAY AI"),
    ("gs.marine_ai", "Marines' AI"),
    ("gs.care", "field care"),
    ("fc.prep", "care: prep"),
    ("fc.core", "care: core"),
    ("fc.flush", "care: flush"),
    ("fc.back", "care: back"),
    ("fc.prep_ai", "care: AI copy"),
    ("fc.refresh", "care: refresh"),
    ("fc.rich_in", "care: rich in"),
    ("fc.rich_out", "care: rich out"),
    ("gs.marine_body", "Marines' bodies"),
    ("gs.rich", "rich Marines"),
    ("gs.machines", "machines"),
    ("gs.rounds", "rounds"),
    ("gs.other", "groundsim rest"),
    ("gw.other", "ground war rest"),
];

#[derive(Clone, Copy)]
struct Step {
    ms: f64,
    dom: [f64; 5],
    gs: [f64; 20],
    /// a battle on its detailed path in this step
    near: bool,
}

/// One timed run of a war.
struct Pass {
    load: f64,
    /// the war's digest at the end (`check::digest`, with every step's ground units folded in) and its dice
    digest: (u64, u64),
    steps: Vec<Step>,
    /// the cause of each step over 2 ms
    causes: BTreeMap<usize, String>,
}

/// The battle ear: 60 m south and 20 m up of the busiest fight's centroid (None: no fight).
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

fn pass(seed: u32, minutes: f64, dt: f64, ahead: bool, battle: bool, grid: &Rc<Vec<f32>>) -> Pass {
    let o = SimOptions {
        seed,
        grid: Some(grid.clone()),
        telemetry: false,
        headless: false,
        world_ahead: ahead.then_some(WORLD_AHEAD),
        ..SimOptions::default()
    };
    let t0 = Instant::now();
    let mut sim = Sim::new(&o);
    let load = t0.elapsed().as_secs_f64();
    sim.profile(true);
    ngc_war::prof::enable(true);
    let pl = Player::none();
    let n = (minutes * 60.0 / dt).round() as usize;
    let mut p = Pass { load, digest: (0, 0), steps: Vec::with_capacity(n), causes: BTreeMap::new() };
    let mut cells = sim.zone().net.cells_ready();
    let mut next_look = 0.0;
    let mut gh: u64 = 1469598103934665603;
    for i in 0..n {
        if sim.over().is_some() {
            break;
        }
        if battle && sim.time() >= next_look {
            next_look = sim.time() + 1.0;
            sim.set_ear(battle_ear(&sim).unwrap_or(FAR_EAR));
        }
        ngc_war::prof::take();
        let t = Instant::now();
        sim.step(dt, &pl);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let mut s = Step { ms, dom: [0.0; 5], gs: [0.0; 20], near: false };
        for &(k, v) in sim.laps() {
            s.dom[domain(k)] += v;
        }
        for (k, v) in ngc_war::prof::take() {
            if let Some(j) = SPANS.iter().position(|x| x.0 == k) {
                s.gs[j] += v;
            }
        }
        s.near = sim.ground_war().sim.battles.iter().any(|b| b.near && !b.units.is_empty());
        p.steps.push(s);
        // (every step's ground war folded in: a cut must leave each step's men where they were)
        for u in &sim.ground_war().sim.units {
            for x in [u.x, u.y, u.z, u.yaw, u.hp, f64::from(u.alive as u8)] {
                gh ^= x.to_bits();
                gh = gh.wrapping_mul(1099511628211);
            }
        }
        let now = sim.zone().net.cells_ready();
        if ms > 2.0 {
            let cause = if now != cells {
                "a world cell".to_string()
            } else {
                let hooks = sim.hook_laps();
                let big = |v: &[(&'static str, f64)]| v.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1));
                match big(&hooks).or_else(|| big(sim.laps())) {
                    Some((k, v)) => format!("{k} {v:.1}"),
                    None => "?".to_string(),
                }
            };
            p.causes.insert(i, cause);
        }
        cells = now;
    }
    ngc_war::prof::enable(false);
    p.digest = (ngc_sim::check::digest(&sim) ^ gh.rotate_left(1), sim.dice_drawn());
    p
}

struct Row {
    name: String,
    load: f64,
    ms: Vec<f64>,
    split: [f64; 5],
    gs: [f64; 20],
    over: Vec<String>,
    /// steps in the war (a battle row counts only its near steps in `ms`)
    all: usize,
    digest: (u64, u64),
}

fn case(seed: u32, minutes: f64, rate: u32, ahead: bool, battle: bool, repeat: usize, grid: &Rc<Vec<f32>>) -> Row {
    let dt = 1.0 / rate as f64;
    let passes: Vec<Pass> = (0..repeat).map(|_| pass(seed, minutes, dt, ahead, battle, grid)).collect();
    let n = passes.iter().map(|p| p.steps.len()).min().unwrap_or(0);
    let mut ms = Vec::with_capacity(n);
    let mut split = [0.0; 5];
    let mut gs = [0.0; 20];
    let mut over = Vec::new();
    for i in 0..n {
        let (best, s) =
            passes.iter().enumerate().map(|(k, p)| (k, p.steps[i])).min_by(|a, b| a.1.ms.total_cmp(&b.1.ms)).unwrap();
        if battle && !s.near {
            continue;
        }
        ms.push(s.ms);
        for k in 0..5 {
            split[k] += s.dom[k];
        }
        for k in 0..20 {
            gs[k] += s.gs[k];
        }
        if s.ms > 2.0 {
            let cause = passes[best].causes.get(&i).cloned().unwrap_or_default();
            over.push(format!("{:.1} ms {cause} at {:.0} s", s.ms, (i + 1) as f64 * dt));
        }
    }
    let m = ms.len().max(1) as f64;
    split.iter_mut().chain(gs.iter_mut()).for_each(|s| *s /= m);
    let load = passes.iter().map(|p| p.load).fold(f64::INFINITY, f64::min);
    let name = if battle {
        format!("seed {seed}, dt 1/{rate}, ear at a battle")
    } else {
        format!("seed {seed}, dt 1/{rate}, world ahead {}", if ahead { "on" } else { "off" })
    };
    let digest = passes[0].digest;
    assert!(passes.iter().all(|p| p.digest == digest), "{name}: the runs are not the same war");
    Row { name, load, ms, split, gs, over, all: n, digest }
}

fn loadavg() -> String {
    std::fs::read_to_string("/proc/loadavg")
        .map_or("?".into(), |s| s.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
}

fn print_rows(rows: &[Row], battle: bool) {
    if rows.is_empty() {
        return;
    }
    println!();
    if battle {
        println!(
            "| run | load | near steps (of all) | mean | median | p99 | p99.9 | worst | steps over 2 ms | digest, dice |"
        );
    } else {
        println!("| run | load | steps | mean | median | p99 | p99.9 | worst | steps over 2 ms | digest, dice |");
    }
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for r in rows {
        let mut s = r.ms.clone();
        s.sort_by(f64::total_cmp);
        let n = s.len();
        if n == 0 {
            println!("| {} | {:.2} s | 0 | - | - | - | - | - | - | - |", r.name, r.load);
            continue;
        }
        let mean = s.iter().sum::<f64>() / n as f64;
        let over = if r.over.is_empty() {
            "0".to_string()
        } else {
            let mut o: Vec<String> = r.over.iter().take(if battle { 3 } else { 6 }).cloned().collect();
            if r.over.len() > o.len() {
                o.push(format!("{} more", r.over.len() - o.len()));
            }
            format!("{}: {}", r.over.len(), o.join("; "))
        };
        let steps = if battle { format!("{n} ({})", r.all) } else { n.to_string() };
        println!(
            "| {} | {:.2} s | {steps} | {mean:.3} ms | {:.3} | {:.3} | {:.3} | {:.2} ms | {over} | {:016x}, {} |",
            r.name,
            r.load,
            s[n / 2],
            s[n * 99 / 100],
            s[n * 999 / 1000],
            s[n - 1],
            r.digest.0,
            r.digest.1
        );
    }
    println!();
    println!("Where a step's time goes (mean ms a step, share of the phases' sum):");
    println!();
    println!("| run | {} |", DOMAINS.join(" | "));
    println!("|---|{}", "---|".repeat(DOMAINS.len()));
    for r in rows {
        let total: f64 = r.split.iter().sum();
        let cells: Vec<String> =
            r.split.iter().map(|v| format!("{v:.3} ({:.0} %)", v / total.max(1e-12) * 100.0)).collect();
        println!("| {} | {} |", r.name, cells.join(" | "));
    }
    println!();
    println!("The ground war's own split (mean ms a step, exclusive):");
    println!();
    let names: Vec<&str> = SPANS.iter().map(|s| s.1).collect();
    println!("| run | {} |", names.join(" | "));
    println!("|---|{}", "---|".repeat(SPANS.len()));
    for r in rows {
        let cells: Vec<String> = r.gs.iter().map(|v| format!("{v:.3}")).collect();
        println!("| {} | {} |", r.name, cells.join(" | "));
    }
}

fn main() {
    let mut minutes: Option<f64> = None;
    let mut seeds = vec![4u32, 21];
    let mut rates = vec![60u32, 120];
    let mut bseeds = vec![4u32, 21];
    let mut brates = vec![60u32];
    let mut ahead = vec![true, false];
    let mut set = (true, true);
    let mut repeat = 2usize;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list = |s: &str| -> Vec<u32> { s.split(',').map(|x| x.trim().parse().expect("a number")).collect() };
    let mut i = 0;
    while i < args.len() {
        let v = args.get(i + 1).map(String::as_str).unwrap_or("");
        match args[i].as_str() {
            "--min" => minutes = Some(v.parse().expect("--min M")),
            "--seeds" => seeds = list(v),
            "--rates" => rates = list(v),
            "--battle-seeds" => bseeds = list(v),
            "--battle-rates" => brates = list(v),
            "--repeat" => repeat = v.parse::<usize>().expect("--repeat N").max(1),
            "--set" => {
                set = match v {
                    "far" => (true, false),
                    "battle" => (false, true),
                    _ => (true, true),
                }
            }
            "--ahead" => {
                ahead = match v {
                    "on" => vec![true],
                    "off" => vec![false],
                    _ => vec![true, false],
                }
            }
            a => panic!(
                "unknown option {a} (--min, --seeds, --rates, --ahead, --battle-seeds, --battle-rates, --set, --repeat)"
            ),
        }
        i += 2;
    }
    let load0 = loadavg();
    let t0 = Instant::now();
    let grid = bake_ground();
    let bake = t0.elapsed().as_secs_f64();
    let (mut far, mut near) = (Vec::new(), Vec::new());
    if set.0 {
        for &a in &ahead {
            for &s in &seeds {
                for &r in &rates {
                    let row = case(s, minutes.unwrap_or(10.0), r, a, false, repeat, &grid);
                    eprintln!("  {} done", row.name);
                    far.push(row);
                }
            }
        }
    }
    if set.1 {
        for &s in &bseeds {
            for &r in &brates {
                let row = case(s, minutes.unwrap_or(20.0), r, true, true, repeat, &grid);
                eprintln!("  {} done", row.name);
                near.push(row);
            }
        }
    }
    let load1 = loadavg();
    println!(
        "War cost bench (ngc-sim examples/cost.rs): a program's war (no telemetry, not headless, both CPU commanders, \
         the strike wing); each step the lowest of {repeat} runs. Load average {load0} before, {load1} after; the \
         zone's table baked in {bake:.1} s; the bench took {:.0} s.",
        t0.elapsed().as_secs_f64()
    );
    if !far.is_empty() {
        println!();
        println!("**The listener far** ({} game minutes):", minutes.unwrap_or(10.0));
        print_rows(&far, false);
        let stall = far.iter().filter(|r| r.name.ends_with("ahead on")).any(|r| !r.over.is_empty());
        if ahead.contains(&true) {
            println!();
            println!(
                "No stall (world ahead on, no step over 2 ms): {}",
                if stall { "NO: see the steps over 2 ms" } else { "yes" }
            );
        }
    }
    if !near.is_empty() {
        println!();
        println!(
            "**The listener at a battle** ({} game minutes, world ahead on; the steps with a battle on its detailed \
             path):",
            minutes.unwrap_or(20.0)
        );
        print_rows(&near, true);
    }
}
