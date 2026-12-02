//! (arenaview1) A live session hosted as the program hosts it with `--arena-seat socket`, without the window: the seat
//! held by an agent's client through the [`Watch`]'s seat (listen, or dial a bridge), watchers served beside it. What
//! the program does in `arenaplay.rs` with the same calls; here to test the seat's path (and the WSL bridge) on Linux.
//!
//! ```text
//! cargo run --release -j 4 -p ngc-arena --example host -- [--seed N] [--seat-listen P | --seat-dial P] [--dial P]
//!     [--record FILE] [--entrant NAME]
//! ```
//! The clock starts with the agent's first document; the match ends at the event's end or when the agent leaves.

use ngc_arena::feed::snapshot;
use ngc_arena::perception::{Perceiver, brief};
use ngc_arena::session::ResultInfo;
use ngc_arena::yaml::to_yaml;
use ngc_arena::{Session, SessionConfig, TICK_HZ, Watch, WatchConfig};
use std::io::Write;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let val = |f: &str| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1)).cloned();
    let num = |f: &str| val(f).and_then(|v| v.parse::<u16>().ok());
    let seed: u32 = val("--seed").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut s = Session::new(SessionConfig::e0(seed));
    let mut per = Perceiver::new(&mut s);
    let cfg = WatchConfig {
        dial: num("--dial"),
        seat_listen: num("--seat-listen"),
        seat_dial: num("--seat-dial"),
        rate_hz: 60.0,
        holder: "the agent on the seat's socket".into(),
        ..WatchConfig::default()
    };
    let watch = Watch::start(cfg, to_yaml(&brief(&s))).expect("watch");
    if let Some(p) = watch.seat_port() {
        println!("seat listening 127.0.0.1:{p}");
    }
    std::io::stdout().flush().ok();
    while !watch.seat().started {
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("the agent is in the seat: the clock starts");
    let start = Instant::now();
    let mut delays = Vec::new();
    let mut notes = 0;
    while !s.done() && !watch.seat().gone {
        let due = start + Duration::from_secs_f64((s.tick + 1) as f64 / TICK_HZ as f64);
        let now = Instant::now();
        if due > now {
            std::thread::sleep(due - now);
        }
        for i in watch.take_seat() {
            if let Some(d) = i.delay_ms {
                delays.push(d);
            }
            notes += i.notes.len();
            s.apply(&i.action);
            watch.action_noted(s.tick, &i.action, i.delay_ms, &i.notes);
        }
        s.step();
        if s.done() {
            watch.publish_end(snapshot(&mut s, &mut per));
        } else if watch.wants(s.tick) {
            watch.publish(snapshot(&mut s, &mut per));
        }
    }
    let gone = watch.seat().gone && !s.done();
    let d95 = ngc_arena::wire::quantile(&mut delays, 0.95);
    let (dm, _) = ngc_arena::wire::med_p99(&mut delays);
    println!(
        "{} at {:.1} s: score {:.0}; {} actions, {notes} note lines; its frame -> arrival median {dm:.2} ms, p95 {d95:.2} ms",
        if gone { "the agent left".to_string() } else { format!("{:?}", s.outcome.clone().unwrap()) },
        s.t(),
        s.score.total(),
        s.applied.len()
    );
    if let Some(p) = val("--record") {
        let rec = s.record();
        std::fs::write(&p, rec.to_text()).expect("record");
        let info = ResultInfo {
            entrant: val("--entrant").unwrap_or_else(|| "agent".into()),
            attempt: 1,
            replay: Some(p.clone()),
            delay: Some((dm, d95, s.applied.len() as f64 / (s.t() / 60.0))),
            ..ResultInfo::default()
        };
        std::fs::write(format!("{p}.result.json"), serde_json::to_string_pretty(&s.result_json(&info)).unwrap() + "\n")
            .expect("result");
        let back = rec.replay().expect("replay");
        println!(
            "record written to {p}; replayed in process: {}",
            if back.digest() == rec.digest { "the same digest" } else { "DIFFERENT" }
        );
    }
    std::thread::sleep(Duration::from_millis(300));
    watch.finish();
}
