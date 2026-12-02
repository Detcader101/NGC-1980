//! E0: the UH-1H from HOME ISLAND's pad to another island's pad, flown by the scripted pilot from the YAML alone.
//!
//! ```text
//! cargo run --release -j 2 -p ngc-arena --example e0 -- --grid            # the responsiveness curve (Markdown)
//! cargo run --release -j 2 -p ngc-arena --example e0 -- --one 1 30 0 [--trace]
//! cargo run --release -j 2 -p ngc-arena --example e0 -- --frames 1        # one full and one delta frame, printed
//! cargo run --release -j 2 -p ngc-arena --example e0 -- --cost            # the cost of a tick at 360 frames a second
//! ```
//! The grid: rates 360, 120, 60, 30, 10, 5, 4, 3, 2, 1 frames a second against delays 0, 100, 200, 400, 800, 1500 ms,
//! five starts each (seeds 0..4: the five destinations of E0's rule, nearest first, from the same pad and heading).

use ngc_arena::harness::{RunCfg, run};
use ngc_arena::perception::Perceiver;
use ngc_arena::session::{Session, SessionConfig};
use ngc_arena::{Feed, snapshot};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let flag = |f: &str| a.iter().any(|x| x == f);
    let after = |f: &str, i: usize| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1 + i)).cloned();
    // policy1: `--policy W --one seed rate delay` flies the trained pilot (weights file W) instead (begin)
    if let Some(w) = after("--policy", 0) {
        let seed = after("--one", 0).and_then(|v| v.parse().ok()).unwrap_or(0);
        let rate = after("--one", 1).and_then(|v| v.parse().ok()).unwrap_or(30.0);
        let delay = after("--one", 2).and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let mut p = ngc_arena::policy::PolicyPilot::new(ngc_arena::policy::Mlp::load(&w).unwrap());
        let f = ngc_arena::policy::fly(SessionConfig::e0(seed), rate, delay, &mut |t| p.decide(t), &mut |_| {});
        println!(
            "trained pilot, seed {seed} rate {rate} delay {delay}: {} score {:.0} t {:.1} breaks {} digest {:016x}",
            f.word(),
            f.score,
            f.t,
            f.limit_breaks,
            f.digest
        );
        return;
    }
    // policy1 (end)
    if flag("--one") {
        let seed = after("--one", 0).and_then(|v| v.parse().ok()).unwrap_or(0);
        let rate = after("--one", 1).and_then(|v| v.parse().ok()).unwrap_or(30.0);
        let delay = after("--one", 2).and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let r = run(RunCfg { seed, rate_hz: rate, delay_ms: delay, trace: flag("--trace") }, false);
        println!(
            "seed {seed} rate {rate} delay {delay}: {} {} score {:.0} t {:.1} breaks {} digest {:016x} touchdown {:?}",
            r.outcome, r.detail, r.score, r.t, r.limit_breaks, r.digest, r.touchdown
        );
        println!("parts: {:?}", r.parts);
        println!(
            "frames full {} delta {}; bytes {} {}; max full {:?} max delta {:?} mean full {:.0} B {:.0} tok, delta {:.0} B {:.0} tok; los rays {}",
            r.frames[0],
            r.frames[1],
            r.bytes[0],
            r.bytes[1],
            r.max_full,
            r.max_delta,
            r.mean_full.0,
            r.mean_full.1,
            r.mean_delta.0,
            r.mean_delta.1,
            r.los_rays
        );
        let tk = r.ticks as f64;
        println!(
            "cpu per tick: session {:.1} us; per frame: filter {:.1} us, writer {:.1} us, pilot {:.1} us; sim s per cpu s {:.0}",
            r.cpu[0] / tk * 1e6,
            r.cpu[1] / (r.frames[0] + r.frames[1]) as f64 * 1e6,
            r.cpu[2] / (r.frames[0] + r.frames[1]) as f64 * 1e6,
            r.cpu[3] / (r.frames[0] + r.frames[1]) as f64 * 1e6,
            r.t / (r.cpu[0] + r.cpu[1] + r.cpu[2] + r.cpu[3])
        );
        return;
    }
    if flag("--frames") {
        // one full and one delta frame from a run at 30 frames a second, at the chosen second
        let at: f64 = after("--frames", 0).and_then(|v| v.parse().ok()).unwrap_or(40.0);
        let mut s = Session::new(SessionConfig::e0(0));
        let mut p = Perceiver::new(&mut s);
        let mut feed = Feed::new(3.0);
        let mut pilot = ngc_arena::pilot::Pilot::new();
        let mut last = String::new();
        while !s.done() && s.t() < at + 1.0 {
            if s.tick.is_multiple_of(12) {
                let snap = snapshot(&mut s, &mut p);
                if s.t() >= at {
                    feed.force_full = last.is_empty();
                }
                let (text, full) = feed.compose(&snap);
                if s.t() >= at {
                    if full && last.is_empty() {
                        println!(
                            "# full, {} bytes, {} tokens (estimated)\n{text}",
                            text.len(),
                            ngc_arena::yaml::tokens(&text)
                        );
                        last = text.clone();
                    } else if !full {
                        println!(
                            "# delta, {} bytes, {} tokens (estimated)\n{text}",
                            text.len(),
                            ngc_arena::yaml::tokens(&text)
                        );
                        let mut f2 = feed.clone();
                        f2.json = true;
                        f2.force_full = true;
                        let (j, _) = f2.compose(&snap);
                        println!("# the same moment as JSON (full), {} bytes\n{j}", j.len());
                        break;
                    }
                }
                let act = pilot.decide(&text);
                if let Ok(a) = ngc_arena::Action::parse(&act) {
                    feed.acknowledge(a.seq, None);
                    s.apply(&a);
                }
            }
            s.step();
        }
        return;
    }
    if flag("--cost") {
        // the pilot at 360 frames a second, no delay: the cost of everything for one tick
        let r = run(RunCfg { seed: 0, rate_hz: 360.0, delay_ms: 0.0, trace: false }, false);
        let n = r.ticks as f64;
        let fr = (r.frames[0] + r.frames[1]) as f64;
        println!(
            "360 frames/s, seed 0: {} in {:.1} s ({} ticks, {} frames: {} full)",
            r.outcome, r.t, r.ticks, fr, r.frames[0]
        );
        println!(
            "per tick (us): session {:.1}, filter {:.1}, writer {:.1}, all three {:.1} (budget 2778); pilot {:.1}",
            r.cpu[0] / n * 1e6,
            r.cpu[1] / fr * 1e6,
            r.cpu[2] / fr * 1e6,
            (r.cpu[0] + r.cpu[1] + r.cpu[2]) / n * 1e6,
            r.cpu[3] / fr * 1e6
        );
        println!(
            "bytes a second at 360: {:.0} (delta frames mean {:.0} B / {:.0} tok, max {:?}; full mean {:.0} B / {:.0} tok, max {:?}); line-of-sight rays {} ({:.1} a tick)",
            (r.bytes[0] + r.bytes[1]) as f64 / r.t,
            r.mean_delta.0,
            r.mean_delta.1,
            r.max_delta,
            r.mean_full.0,
            r.mean_full.1,
            r.max_full,
            r.los_rays,
            r.los_rays as f64 / n
        );
        return;
    }
    // the grid
    let rates: Vec<f64> = vec![360.0, 120.0, 60.0, 30.0, 10.0, 5.0, 4.0, 3.0, 2.0, 1.0];
    let delays: Vec<f64> = vec![0.0, 100.0, 200.0, 400.0, 800.0, 1500.0];
    let starts: u32 = after("--starts", 0).and_then(|v| v.parse().ok()).unwrap_or(5);
    let t0 = Instant::now();
    let mut sim_s = 0.0;
    let mut cpu = [0.0; 4];
    let mut ticks = 0.0;
    let mut frames = 0.0;
    println!(
        "| rate /s | delay ms | delivered | score (mean) | time s (mean of delivered) | limit breaks (sum) | outcomes |"
    );
    println!("|---|---|---|---|---|---|---|");
    for &rate in &rates {
        for &delay in &delays {
            let mut ok = 0;
            let mut score = 0.0;
            let mut tsum = 0.0;
            let mut breaks = 0;
            let mut words: Vec<String> = Vec::new();
            for seed in 0..starts {
                let r = run(RunCfg { seed, rate_hz: rate, delay_ms: delay, trace: false }, false);
                sim_s += r.t;
                ticks += r.ticks as f64;
                frames += (r.frames[0] + r.frames[1]) as f64;
                for k in 0..4 {
                    cpu[k] += r.cpu[k];
                }
                if r.outcome == "delivered" {
                    ok += 1;
                    tsum += r.t;
                }
                score += r.score;
                breaks += r.limit_breaks;
                words.push(if r.detail.is_empty() {
                    r.outcome.clone()
                } else {
                    format!("{} ({})", r.outcome, r.detail)
                });
            }
            println!(
                "| {rate} | {delay} | {ok}/{starts} | {:.0} | {} | {breaks} | {} |",
                score / starts as f64,
                if ok > 0 { format!("{:.0}", tsum / ok as f64) } else { "-".into() },
                words.join(", ")
            );
        }
    }
    println!(
        "\nsimulated {:.0} s in {:.0} s of wall time; per tick: session {:.1} us; per frame: filter {:.1} us, writer {:.1} us, pilot {:.1} us; simulated seconds per processor second (session + filter + writer + pilot) {:.0}",
        sim_s,
        t0.elapsed().as_secs_f64(),
        cpu[0] / ticks * 1e6,
        cpu[1] / frames * 1e6,
        cpu[2] / frames * 1e6,
        cpu[3] / frames * 1e6,
        sim_s / (cpu[0] + cpu[1] + cpu[2] + cpu[3])
    );
}
