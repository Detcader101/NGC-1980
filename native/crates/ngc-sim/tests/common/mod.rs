//! A war run as tools/sim/headless.mjs runs one (SIM MODE: dt 1/30, the camera far away, both CPU commanders), with
//! the runner's own checks every 15 steps and a telemetry sample every 150, and its summary printed.
#![allow(dead_code)]
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;

use ngc_sim::check::{census, digest, runaways, sanity};
use ngc_sim::{Player, Sim, SimOptions, TechStart, WarLog};

/// What a war is run with (headless.mjs's `cfg`, the parts SIM MODE's benches turn).
#[derive(Clone, Copy)]
pub struct Cfg {
    pub seed: u32,
    pub minutes: f64,
    /// the RUNAWAY on sim/redai.js's doctrine copy (`builtin` false) instead of war.js think()
    pub red_copy: bool,
    /// `tech: 'default'` (both trees from their default start) instead of 'all'
    pub tech_default: bool,
    /// the step (s): SIM MODE's 1/30
    pub dt: f64,
    /// [`SimOptions::world_ahead`] at [`ngc_sim::WORLD_AHEAD`] (a program's war: no cell built in a step)
    pub ahead: bool,
    /// [`SimOptions::terrain`]: the natural ground (the native generator's or the JS's)
    pub terrain: ngc_sim::TerrainProfile,
}
impl Cfg {
    pub fn new(seed: u32, minutes: f64) -> Cfg {
        Cfg {
            seed,
            minutes,
            red_copy: false,
            tech_default: false,
            dt: 1.0 / 30.0,
            ahead: false,
            terrain: ngc_sim::TerrainProfile::Source,
        }
    }
}

pub struct Outcome {
    pub steps: usize,
    pub time: f64,
    pub wall: f64,
    pub start: BTreeMap<String, usize>,
    pub end: BTreeMap<String, usize>,
    pub owners: [usize; 3],
    /// the TASK FORCE's islands: at the start and the most at any sample (every 5 s)
    pub own1: (usize, usize),
    pub mat: (f64, f64),
    /// the war's state at the end, the dice drawn
    pub digest: u64,
    pub dice: u64,
    pub log: WarLog,
    pub ships: Vec<String>,
    pub ground: (usize, usize, f64, f64),
    pub over: Option<(String, String)>,
    pub anomalies: Vec<String>,
    pub bad: Option<String>,
    /// every step's wall time (ms)
    pub step_ms: Vec<f64>,
    /// the TASK FORCE commander's decisions and what it spent on Sea Knights
    pub notes: Vec<String>,
    pub spent_drone: f64,
    /// research completed (id, time) by side
    pub research: [Vec<(&'static str, f64)>; 3],
    /// the first round fired (game s)
    pub first_shot: Option<f64>,
    /// every sample's stores finite
    pub samples_finite: bool,
    /// events counted over the war: war fx, ground events, losses, feed lines
    pub events: [usize; 4],
    /// the telemetry's record (`T.finish`), the strike wing's stats, the fleet's jets lost and bought
    pub record: ngc_war::telemetry::Record,
    pub strike: Option<ngc_war::strike::StrikeStats>,
}
impl Outcome {
    pub fn worst_step_ms(&self) -> f64 {
        self.step_ms.iter().copied().fold(0.0, f64::max)
    }
}

pub fn options(c: Cfg, grid: &Rc<Vec<f32>>) -> SimOptions {
    SimOptions {
        seed: c.seed,
        tech: if c.tech_default { TechStart::Default } else { TechStart::All },
        red_copy: c.red_copy,
        grid: Some(grid.clone()),
        world_ahead: c.ahead.then_some(ngc_sim::WORLD_AHEAD),
        terrain: c.terrain,
        ..SimOptions::default()
    }
}

/// `each` sees the war after every step (a test's own checks).
pub fn run_war_with(c: Cfg, grid: &Rc<Vec<f32>>, mut each: impl FnMut(&Sim)) -> Outcome {
    let dt = c.dt;
    let mut sim = Sim::new(&options(c, grid));
    let start = census(&sim);
    let own = |s: &Sim| s.war().islands.iter().filter(|i| i.owner == 1).count();
    let own0 = own(&sim);
    let mut own_max = own0;
    let pl = Player::none();
    let n = (c.minutes * 60.0 / dt).round() as usize;
    let every_15 = (0.5 / dt).round() as usize; // (15 steps at 1/30: the checks every half second)
    let every_150 = (5.0 / dt).round() as usize;
    let t0 = Instant::now();
    let (mut anomalies, mut bad) = (Vec::new(), None);
    let (mut steps, mut first_shot, mut finite) = (0, None, true);
    let mut step_ms = Vec::with_capacity(n);
    let mut events = [0usize; 4];
    for i in 0..n {
        if sim.over().is_some() {
            break;
        }
        let ts = Instant::now();
        sim.step(dt, &pl);
        step_ms.push(ts.elapsed().as_secs_f64() * 1000.0);
        let ev = sim.events();
        events[0] += ev.war.len();
        events[1] += ev.ground.len();
        events[2] += ev.lost.len();
        events[3] += ev.feed.len();
        each(&sim);
        if first_shot.is_none() && !sim.war().proj.is_empty() {
            first_shot = Some(sim.time());
        }
        steps += 1;
        if i % every_150 == 0 {
            // a telemetry sample (every 5 s): the stores finite, the islands held
            let w = sim.war();
            finite &= (w.p.mat + w.e.mat + w.p.fuel + w.e.fuel).is_finite();
            own_max = own_max.max(own(&sim));
        }
        if i % every_15 == 0 {
            anomalies.extend(runaways(&sim));
            if let Some(b) = sanity(&sim) {
                bad = Some(b);
                break;
            }
            if anomalies.len() > 20 {
                bad = Some("too many anomalies".into());
                break;
            }
        }
    }
    let wall = t0.elapsed().as_secs_f64();
    let w = sim.war();
    let ships = w
        .units
        .iter()
        .filter(|u| u.dims)
        .map(|u| {
            format!(
                "{} side {} at ({:.0}, {:.0}) hdg {:.2} hp {:.0}{}",
                u.ty,
                u.side,
                u.p.x,
                u.p.z,
                u.yaw,
                u.hp,
                if u.dead { " SUNK" } else { "" }
            )
        })
        .collect();
    let gs = &sim.ground_war().sim;
    let marines = gs.units.iter().filter(|u| u.mar.is_some() && u.alive).count();
    let machines = gs.units.iter().filter(|u| u.rw.is_some() && u.alive).count();
    let mut owners = [0; 3];
    for i in &w.islands {
        owners[i.owner as usize] += 1;
    }
    let research = std::array::from_fn(|s| {
        w.tech[s].as_ref().map_or(Vec::new(), |t| t.log.iter().filter(|e| e.e == "done").map(|e| (e.id, e.t)).collect())
    });
    let reason = if bad.is_some() {
        "error"
    } else if w.over.is_some() {
        "over"
    } else {
        "tmax"
    };
    let record = sim.telemetry_record(reason).unwrap();
    let strike = sim.strike_wing().map(|s| s.stats);
    let cmd = sim.commander().unwrap();
    Outcome {
        steps,
        time: w.time,
        wall,
        start,
        end: census(&sim),
        owners,
        own1: (own0, own_max),
        mat: (w.p.mat, w.e.mat),
        digest: digest(&sim),
        dice: sim.dice_drawn(),
        ships,
        ground: (marines, machines, gs.stats.kia, gs.stats.wia),
        over: w.over.clone(),
        anomalies,
        bad,
        step_ms,
        log: sim.log().clone(),
        notes: cmd.notes.clone(),
        spent_drone: cmd.spent.drone,
        research,
        first_shot,
        samples_finite: finite,
        events,
        record,
        strike,
    }
}
pub fn run_war(c: Cfg, grid: &Rc<Vec<f32>>) -> Outcome {
    run_war_with(c, grid, |_| {})
}

/// The run's summary: everything printed here is the war's own state (no wall time in the block between the
/// `summary` lines but the first), so two builds that change no result print the same block.
pub fn summary(name: &str, c: Cfg, o: &Outcome) {
    println!(
        "{name}: seed {}, {} steps, {:.0} s of game time in {:.2} s wall ({:.3} ms a step, worst {:.1} ms)",
        c.seed,
        o.steps,
        o.time,
        o.wall,
        o.wall * 1000.0 / o.steps as f64,
        o.worst_step_ms(),
    );
    println!("  {} dice; digest {:016x}", o.dice, o.digest);
    println!("  units at the start (side type): {:?}", o.start);
    println!("  units at the end:               {:?}", o.end);
    println!(
        "  islands: neutral {}, TASK FORCE {} (from {}, at most {}), RUNAWAY {}; materiel {:.0} / {:.0}",
        o.owners[0], o.owners[1], o.own1.0, o.own1.1, o.owners[2], o.mat.0, o.mat.1
    );
    println!("  made: {:?}", o.log.made);
    println!(
        "  landings {}, hot LZ choices {}, escorts launched {}; ground war at the end: {} Marines and {} machines alive, {} KIA, {} WIA",
        o.log.landings, o.log.hot_lz, o.log.escorts, o.ground.0, o.ground.1, o.ground.2, o.ground.3
    );
    println!(
        "  first round fired at {:?} s; research done: TF {:?}  RW {:?}",
        o.first_shot, o.research[1], o.research[2]
    );
    println!(
        "  strike wing: {:?}; telemetry: first shot {:?}, loss {:?}, capture {:?}; built {:?}; lost {:?}",
        o.strike, o.record.first.shot, o.record.first.loss, o.record.first.capture, o.record.built.0, o.record.lost.0
    );
    println!(
        "  events: {} war fx, {} ground events, {} units lost, {} feed lines",
        o.events[0], o.events[1], o.events[2], o.events[3]
    );
    let changes: Vec<_> = o.log.owners.iter().filter(|x| x.0 > 0.0).collect();
    println!("  islands changing hands (t, island, new owner): {changes:?}");
    for s in &o.ships {
        println!("  ship: {s}");
    }
    for x in o.notes.iter().take(8) {
        println!("  TASK FORCE: {x}");
    }
    for (t, x) in o.log.orders.iter().take(10) {
        println!("  order t {t:.0}: {x}");
    }
    for (t, x, k) in o.log.feed.iter().take(16) {
        println!("  feed t {t:.0} [{k}]: {x}");
    }
    println!("  over: {:?}; anomalies {:?}; bad {:?}", o.over, o.anomalies, o.bad);
}
