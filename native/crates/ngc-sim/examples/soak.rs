//! The soak (sim5, goal 1): many wars on the program's options, each to its end or to a time limit, every panic caught
//! with its seed, war time, step, message and place, and `ngc_sim::check` every so many steps.
//!
//! `cargo run --release -j 4 -p ngc-sim --example soak -- <seeds> <minutes> [options]`
//! - `<seeds>`: `1-40`, `2`, `1,2,7` or `1-10,20-24`;
//! - `--scale source|real|both` (both), `--terrain source|native` (source), `--threads N` (4 at most: the war's own
//!   threads count toward the machine's budget), `--check S` (the checks every S steps: 600, ten seconds),
//!   `--ear x,y,z` (the listener: SIM MODE's far ear by default; the ground war near it fights in detail),
//!   `--sim` (SIM MODE's options instead of the program's: headless, the telemetry on, no world ahead);
//! - `SOAK_BT=1` captures a backtrace with each panic.
//!
//! The program's options (`native/app/ngc-app/src/war.rs` `build`): `headless: false, telemetry: false, strike_wing:
//! true, world_ahead: Some(WORLD_AHEAD)`, the player `Player::none()`, 60 steps a second. A panic is reproduced by
//! the same seed, scale and terrain to the same step (the war is a function of them with `Player::none()`): the
//! table's "repro" column is the command. Prints markdown.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ngc_air::rounds::Scale;
use ngc_sim::{FAR_EAR, Player, Sim, SimOptions, WORLD_AHEAD, bake_ground_for, check};
use ngc_world::TerrainProfile;

thread_local! {
    /// The last panic on this thread: message, place, backtrace.
    static LAST: RefCell<Option<(String, String, String)>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
struct Job {
    seed: u32,
    scale: Scale,
    terrain: TerrainProfile,
}

#[derive(Default)]
struct Out {
    /// "lose (OUR CARRIER WAS SUNK) at 16.4 min", "running at 30.0 min" or the panic
    end: String,
    panic: Option<String>,
    steps: u64,
    time: f64,
    wall: f64,
    /// sanity / runaways found at the checks (the first few)
    bad: Vec<String>,
    checks: u64,
    /// units lost by side (blue, red)
    lost: [u64; 2],
    /// at the end (or the last step before a panic): the islands' owners in order (`W.islands.map(I => I.owner)`) and
    /// the units standing by side (blue, red): what the JS's war is compared by (scratch jswar.mjs)
    owners: String,
    standing: [u64; 2],
    /// the dice drawn (`Sim::dice_drawn`: headless.mjs's `rngCalls` in SIM MODE)
    dice: u64,
    /// (sim5) the kill table's line (`KillTable::line`): the losses by side and cause
    kills: String,
}

struct Cfg {
    minutes: f64,
    check_every: u64,
    ear: [f64; 3],
    sim_mode: bool,
}

fn scale_name(s: Scale) -> &'static str {
    if s.real() { "real" } else { "source" }
}
fn terrain_name(t: TerrainProfile) -> &'static str {
    match t {
        TerrainProfile::Source => "source",
        TerrainProfile::Native => "native",
    }
}

fn options(job: Job, cfg: &Cfg, grid: &Arc<Vec<f32>>) -> SimOptions {
    let grid = Some(Rc::new((**grid).clone()));
    if cfg.sim_mode {
        return SimOptions {
            seed: job.seed,
            grid,
            scale: job.scale,
            terrain: job.terrain,
            ear: cfg.ear,
            ..Default::default()
        };
    }
    SimOptions {
        seed: job.seed,
        grid,
        headless: false,
        telemetry: false,
        strike_wing: true,
        world_ahead: Some(WORLD_AHEAD),
        scale: job.scale,
        terrain: job.terrain,
        ear: cfg.ear,
        ..Default::default()
    }
}

fn run(job: Job, cfg: &Cfg, grid: &Arc<Vec<f32>>) -> Out {
    let t0 = Instant::now();
    let mut out = Out::default();
    let pl = Player::none();
    let dt = 1.0 / 60.0;
    let limit = cfg.minutes * 60.0;
    // the war's progress, kept outside the unwind so that a panic leaves it readable
    let mut steps = 0u64;
    let mut time = 0.0;
    let mut bad = Vec::new();
    let mut checks = 0u64;
    let mut lost = [0u64; 2];
    let mut owners = String::new();
    let mut standing = [0u64; 2];
    let mut dice = 0u64;
    let mut kills = String::new();
    let r = catch_unwind(AssertUnwindSafe(|| {
        let mut sim = Sim::new(&options(job, cfg, grid));
        sim.set_ear(cfg.ear);
        while sim.time() < limit && sim.over().is_none() {
            sim.step(dt, &pl);
            steps = sim.steps();
            time = sim.time();
            dice = sim.dice_drawn();
            for l in sim.events().lost {
                if (1..=2).contains(&l.side) {
                    lost[l.side as usize - 1] += 1;
                }
            }
            if steps.is_multiple_of(60) {
                owners = sim.war().islands.iter().map(|i| i.owner.to_string()).collect();
                kills = sim.kills().line();
                standing = [1, 2].map(|s| sim.war().units.iter().filter(|u| !u.dead && u.side == s).count() as u64);
            }
            if steps.is_multiple_of(cfg.check_every) {
                checks += 1;
                if let Some(s) = check::sanity(&sim) {
                    bad.push(format!("{time:.0} s: {s}"));
                }
                for r in check::runaways(&sim) {
                    bad.push(format!("runaway {r}"));
                }
                bad.truncate(6);
            }
        }
        if let Some(s) = check::sanity(&sim) {
            bad.push(format!("end: {s}"));
        }
        for r in check::runaways(&sim) {
            bad.push(format!("end: runaway {r}"));
        }
        bad.truncate(8);
        owners = sim.war().islands.iter().map(|i| i.owner.to_string()).collect();
        standing = [1, 2].map(|s| sim.war().units.iter().filter(|u| !u.dead && u.side == s).count() as u64);
        kills = sim.kills().line();
        sim.over().map(|(a, b)| (a.to_string(), b.to_string()))
    }));
    out.wall = t0.elapsed().as_secs_f64();
    out.steps = steps;
    out.time = time;
    out.bad = bad;
    out.checks = checks;
    out.lost = lost;
    out.owners = owners;
    out.standing = standing;
    out.dice = dice;
    out.kills = kills;
    match r {
        Ok(Some((res, why))) => out.end = format!("{res} ({why}) at {:.1} min", time / 60.0),
        Ok(None) => out.end = format!("running at {:.1} min", time / 60.0),
        Err(_) => {
            let (msg, at, bt) = LAST.with(|l| l.borrow_mut().take()).unwrap_or_default();
            // the step that panicked is the one after the last completed
            let p = format!("PANIC at {:.2} s (step {}): {msg} @ {at}", time, steps + 1);
            if !bt.is_empty() {
                eprintln!("seed {} {}: backtrace\n{bt}", job.seed, scale_name(job.scale));
            }
            out.end = p.clone();
            out.panic = Some(p);
        }
    }
    out
}

fn parse_seeds(s: &str) -> Vec<u32> {
    let mut v = Vec::new();
    for part in s.split(',') {
        if let Some((a, b)) = part.split_once('-') {
            v.extend(a.parse::<u32>().unwrap()..=b.parse::<u32>().unwrap());
        } else {
            v.push(part.parse().unwrap());
        }
    }
    v
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pos: Vec<&String> = args.iter().skip(1).take_while(|a| !a.starts_with("--")).collect();
    let seeds = parse_seeds(pos.first().map_or("1-4", |s| s.as_str()));
    let minutes: f64 = pos.get(1).map_or(30.0, |s| s.parse().unwrap());
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let scales: Vec<Scale> = match arg("--scale").as_deref() {
        Some("source") => vec![Scale::Source],
        Some("real") => vec![Scale::Real],
        _ => vec![Scale::Source, Scale::Real],
    };
    let terrain = match arg("--terrain").as_deref() {
        Some("native") => TerrainProfile::Native,
        _ => TerrainProfile::Source,
    };
    let threads: usize = arg("--threads").map_or(4, |s| s.parse().unwrap()).clamp(1, 4);
    let ear = arg("--ear").map_or(FAR_EAR, |s| {
        let v: Vec<f64> = s.split(',').map(|x| x.parse().unwrap()).collect();
        [v[0], v[1], v[2]]
    });
    let cfg = Arc::new(Cfg {
        minutes,
        check_every: arg("--check").map_or(600, |s| s.parse().unwrap()),
        ear,
        sim_mode: args.iter().any(|a| a == "--sim"),
    });
    let bt = std::env::var("SOAK_BT").is_ok_and(|v| v != "0");
    std::panic::set_hook(Box::new(move |info| {
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".into());
        let at = info.location().map_or("?".into(), |l| format!("{}:{}", l.file(), l.line()));
        let trace = if bt { std::backtrace::Backtrace::force_capture().to_string() } else { String::new() };
        LAST.with(|l| *l.borrow_mut() = Some((msg, at, trace)));
    }));
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let load0 = load.split_whitespace().take(3).collect::<Vec<_>>().join(" / ");
    let t_all = Instant::now();
    let grid = Arc::new(Rc::try_unwrap(bake_ground_for(terrain)).unwrap());
    let mut jobs: Vec<Job> = Vec::new();
    for &scale in &scales {
        for &seed in &seeds {
            jobs.push(Job { seed, scale, terrain });
        }
    }
    let queue = Arc::new(Mutex::new(jobs.clone().into_iter().enumerate().collect::<Vec<_>>()));
    let results: Arc<Mutex<BTreeMap<usize, Out>>> = Arc::new(Mutex::new(BTreeMap::new()));
    let n = jobs.len();
    std::thread::scope(|s| {
        for _ in 0..threads.min(n) {
            let (queue, results, cfg, grid) = (queue.clone(), results.clone(), cfg.clone(), grid.clone());
            std::thread::Builder::new()
                .stack_size(64 << 20)
                .spawn_scoped(s, move || {
                    loop {
                        let next = {
                            let mut q = queue.lock().unwrap();
                            if q.is_empty() { None } else { Some(q.remove(0)) }
                        };
                        let Some((k, job)) = next else { break };
                        let o = run(job, &cfg, &grid);
                        let done = {
                            let mut r = results.lock().unwrap();
                            r.insert(k, o);
                            r.len()
                        };
                        let r = results.lock().unwrap();
                        let o = &r[&k];
                        eprintln!(
                            "[{done}/{n}] seed {} {}: {} ({:.0} s wall){}",
                            job.seed,
                            scale_name(job.scale),
                            o.end,
                            o.wall,
                            if o.bad.is_empty() { String::new() } else { format!(" CHECK: {}", o.bad.join("; ")) }
                        );
                    }
                })
                .unwrap();
        }
    });
    let results = results.lock().unwrap();
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let load1 = load.split_whitespace().take(3).collect::<Vec<_>>().join(" / ");
    println!(
        "Soak: seeds {}, {minutes} game minutes, terrain {}, {}, {threads} threads, checks every {} steps; ear {:?}; \
         load average {load0} -> {load1}; {:.0} s wall\n",
        pos.first().map_or("1-4", |s| s.as_str()),
        terrain_name(terrain),
        if cfg.sim_mode { "SIM MODE's options" } else { "the program's options" },
        cfg.check_every,
        cfg.ear,
        t_all.elapsed().as_secs_f64()
    );
    println!(
        "| seed | scale | end | steps | dice | lost blue / red | standing blue / red, owners | checks | wall s | repro |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for (k, job) in jobs.iter().enumerate() {
        let o = &results[&k];
        let repro = if o.panic.is_some() {
            format!(
                "`soak {} {:.2} --scale {} --terrain {}`",
                job.seed,
                (o.time + 1.0) / 60.0,
                scale_name(job.scale),
                terrain_name(job.terrain)
            )
        } else {
            String::new()
        };
        println!(
            "| {} | {} | {} | {} | {} | {} / {} | {} / {}, {} | {} | {:.0} | {} |",
            job.seed,
            scale_name(job.scale),
            o.end,
            o.steps,
            o.dice,
            o.lost[0],
            o.lost[1],
            o.standing[0],
            o.standing[1],
            o.owners,
            if o.bad.is_empty() { format!("{} clean", o.checks) } else { o.bad.join("; ") },
            o.wall,
            repro
        );
    }
    println!("\nLosses by cause (the kill table, `KillTable::line`):\n");
    for (k, job) in jobs.iter().enumerate() {
        println!("- seed {} {}: {}", job.seed, scale_name(job.scale), results[&k].kills);
    }
    let panics: Vec<_> = results.values().filter(|o| o.panic.is_some()).collect();
    let bad = results.values().filter(|o| !o.bad.is_empty()).count();
    println!("\n{} wars: {} panicked, {} with a check's finding.", results.len(), panics.len(), bad);
    let mut by_place: BTreeMap<String, u32> = BTreeMap::new();
    for o in &panics {
        let p = o.panic.as_ref().unwrap();
        let at = p.rsplit(" @ ").next().unwrap_or("?").to_string();
        *by_place.entry(at).or_default() += 1;
    }
    for (at, k) in by_place {
        println!("- {k} at {at}");
    }
}
