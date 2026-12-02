//! A whole match headless: `cargo run --release -j 4 -p ngc-modes --example match -- <mode> <seed> <minutes> [--squad]`
//!
//! The war's AI on both sides (SIM MODE's war, the telemetry off), the mode attached where the war is built, stepped
//! after every war step from the step's snapshot and events, its commands applied between steps. `--squad`: a
//! scripted "player" squad of four (one of them the player) lifted from HOME ISLAND to the TASK FORCE's next zone and
//! walking into it (8 m/s over land and sea alike: a lift and a march in one; the war does not see them: men the
//! mode alone counts), its passengers delivered at each new zone. Prints the timeline (each line of the mode's feed
//! with its time), the score by event, the outcome, and the mode's step beside the war's (and the snapshot's, which
//! a threaded program gets for free).
use std::time::Instant;

use ngc_modes::intake::{How, Man, Passengers};
use ngc_modes::join::{apply_answers, attach_sim, batch_of};
use ngc_modes::{Intake, ModeDef, builtin, side_name};
use ngc_sim::snap::Snapshot;
use ngc_sim::{Player, Sim, SimOptions};

const DT: f64 = 1.0 / 60.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map_or("advance", String::as_str);
    let seed: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(4);
    let minutes: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30.0);
    let squad = args.iter().any(|a| a == "--squad");
    let trace = args.iter().any(|a| a == "--trace");
    // --trace-every <s>: the trace's interval (60 s)
    let trace_every = args
        .iter()
        .position(|a| a == "--trace-every")
        .and_then(|k| args.get(k + 1))
        .and_then(|s| s.parse::<f64>().ok())
        .map_or(3600, |s| (s / DT).round().max(1.0) as u64);
    // --def <file>: a definition of one's own (JSON) instead of the built-in one
    let def = match args.iter().position(|a| a == "--def").and_then(|k| args.get(k + 1)) {
        Some(p) => ModeDef::parse(&std::fs::read_to_string(p).expect("the definition reads")).expect("a mode"),
        None => builtin::mode(mode).unwrap_or_else(|| panic!("modes: {:?}", builtin::NAMES)),
    };

    let t = Instant::now();
    let mut sim = Sim::new(&SimOptions { seed, telemetry: false, ..SimOptions::default() });
    let build = t.elapsed().as_secs_f64();
    let (mut m, cmds) = attach_sim(def, &sim).expect("the mode fits the world");
    let (_, first_said) = apply_answers(&mut sim, &cmds);
    println!(
        "# {} seed {seed}, {minutes} min{} (the war built in {build:.1} s)",
        m.def.title,
        if squad { ", the scripted squad" } else { "" }
    );
    for z in &m.zones {
        println!("zone {}: ({:.0}, {:.0}) r {:.0}, held by {}", z.name, z.x, z.z, z.r, side_name(z.holder));
    }

    let pl = Player::none();
    let home = m.bases[0].map_or([0.0, 0.0], |b| [b.1, b.2]);
    let mut sq: Vec<[f64; 2]> = (0..4).map(|k| [home[0] + k as f64 * 2.0, home[1]]).collect();
    let mut delivered_at: Option<usize> = None;
    let (mut war_s, mut snap_s, mut mode_s, mut mode_max) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    // one step past the limit, so that a time limit equal to the run is met (60 steps of 1/60 s fall short of 1 s)
    let n = (minutes * 60.0 / DT).round() as u64 + 2;
    let mut steps = 0u64;
    let mut answers: Vec<(f64, String)> = first_said
        .into_iter()
        .map(|(c, a)| (0.0, format!("{c:?}: {}", if a.is_empty() { "(no answer)" } else { &a })))
        .collect();
    for _ in 0..n {
        let a = Instant::now();
        sim.step(DT, &pl);
        let b = Instant::now();
        let snap = Snapshot::take(&sim, DT, b, 0.0);
        let mut i = Intake::from_frame(&snap, &batch_of(&sim), None);
        if squad {
            let target = m.next_zone(1).map(|k| (k, m.zones[k].x, m.zones[k].z));
            if let Some((k, x, z)) = target {
                for (j, p) in sq.iter_mut().enumerate() {
                    let (dx, dz) = (x + j as f64 * 3.0 - p[0], z - p[1]);
                    let d = dx.hypot(dz);
                    if d > 1.0 {
                        let s = (8.0 * DT).min(d);
                        p[0] += dx / d * s;
                        p[1] += dz / d * s;
                    }
                }
                if delivered_at != Some(k) && (sq[0][0] - x).hypot(sq[0][1] - z) < m.zones[k].r {
                    delivered_at = Some(k);
                    i.passengers.push(Passengers { side: 1, delivered: 4, lost: 0, player: true });
                }
            }
            for (j, p) in sq.iter().enumerate() {
                i.men.push(Man { side: 1, pos: [p[0], 0.0, p[1]], how: How::Foot, player: j == 0 });
            }
        }
        if trace && steps.is_multiple_of(trace_every) {
            if let Some(k) = m.next_zone(1).or_else(|| m.defend_zone(1)) {
                let z = &m.zones[k];
                let n = |s: u8, r: f64| {
                    i.men
                        .iter()
                        .filter(|x| x.side == s && x.how != How::Flying && (x.pos[0] - z.x).hypot(x.pos[2] - z.z) <= r)
                        .count()
                };
                println!(
                    "trace {:.0} s: next {}: TASK FORCE within 80 / 400 m {} / {}, RUNAWAY {} / {}; all men 1: {}, 2: {}; the nearest of 1: {:.0} m",
                    m.clock(),
                    z.name,
                    n(1, 80.0),
                    n(1, 400.0),
                    n(2, 80.0),
                    n(2, 400.0),
                    i.men.iter().filter(|x| x.side == 1 && x.how != How::Flying).count(),
                    i.men.iter().filter(|x| x.side == 2 && x.how != How::Flying).count(),
                    i.men
                        .iter()
                        .filter(|x| x.side == 1 && x.how != How::Flying)
                        .map(|x| (x.pos[0] - z.x).hypot(x.pos[2] - z.z))
                        .fold(f64::INFINITY, f64::min)
                );
            }
        }
        let c = Instant::now();
        let cmds = m.step(&i);
        let d = Instant::now();
        let (ended, said) = apply_answers(&mut sim, &cmds);
        for (cmd, ans) in said {
            // the war's answer to an order, into the timeline
            answers.push((m.clock(), format!("{cmd:?}: {}", if ans.is_empty() { "(no answer)" } else { &ans })));
        }
        war_s += (b - a).as_secs_f64();
        snap_s += (c - b).as_secs_f64();
        let ms = (d - c).as_secs_f64();
        mode_s += ms;
        mode_max = mode_max.max(ms);
        steps += 1;
        if ended || (sim.over().is_some() && m.outcome.is_none()) {
            break;
        }
    }

    println!("\n## Timeline");
    for l in &m.log {
        let t = l.t.max(0.0);
        println!("{:02}:{:04.1}  {}", (t / 60.0).floor() as u64, t % 60.0, l.text);
    }
    for (t, a) in &answers {
        println!("{:02}:{:04.1}  (the war's answer to an order: {a})", (t / 60.0).floor() as u64, t % 60.0);
    }
    println!("\n## Score by event");
    println!("| side | event | count | side points | the player's |");
    for (k, v) in &m.tally {
        println!("| {} | {} | {:.1} | {:.1} | {:.1} |", &k[..1], &k[2..], v.count, v.side, v.man);
    }
    println!("\n## Outcome");
    match &m.outcome {
        Some(o) => println!(
            "{} at {:.0} s: {}",
            if o.winner == 0 { "A DRAW".into() } else { format!("{} WINS", side_name(o.winner)) },
            o.t,
            o.why
        ),
        None => println!("none at {:.0} s (the war: {:?})", m.clock(), sim.over()),
    }
    println!("{}", m.score_line());
    println!("player {:.1}", m.player);
    println!("\n## The war's kill table at the end\n{}", sim.kills().markdown());
    // the match's record (--record <file>: its bytes written there; --build <id>: the build named in it)
    let build =
        args.iter().position(|a| a == "--build").and_then(|k| args.get(k + 1)).map_or("unknown", String::as_str);
    let rec = ngc_modes::MatchRecord::of_sim(&m, &sim, build, seed);
    println!("## Record\n{} (def sha256 {}, war digest {})", rec.line(), &rec.def_sha256[..16], rec.war.digest);
    if let Some(p) = args.iter().position(|a| a == "--record").and_then(|k| args.get(k + 1)) {
        std::fs::write(p, rec.to_bytes()).expect("the record is written");
    }
    println!("\n## Cost ({steps} steps)");
    let us = |s: f64| s / steps.max(1) as f64 * 1e6;
    println!(
        "war step {:.1} us mean; snapshot + intake {:.1} us; mode step {:.2} us mean, {:.1} us worst ({:.3} % of the war's)",
        us(war_s),
        us(snap_s),
        us(mode_s),
        mode_max * 1e6,
        mode_s / war_s.max(1e-12) * 100.0
    );
}
