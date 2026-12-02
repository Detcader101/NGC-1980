//! (arenaview1) A record replayed in real time with its seat's feed served to watchers, without the program: what the
//! viewer (`native/tools/arena-view/`) shows beside a replay in the renderer, here for a terminal or a test.
//!
//! ```text
//! cargo run --release -j 4 -p ngc-arena --example watch -- --record FILE [--listen P | --dial P] [--speed 1]
//!     [--rate HZ] [--at S] [--wait] [--fulls FILE] [--quiet]
//! ```
//! - The record is first re-run in process to its end (`Record::replay`): the digest it reaches is compared with the
//!   recorded one and the answer is sent to watchers (`# doc: status`, `check: same` or `DIFFERENT`).
//! - Then a fresh session is stepped in real time (times `--speed`), each recorded action applied at its tick and
//!   sent to watchers as `# doc: action`; a snapshot is taken at the entrant's own rate (its `rate_hz` actions), or
//!   at `--rate`, so the line of sight is refreshed at the ticks it was in the match.
//! - `--at S` starts at S seconds (the ticks before it are run at once); `--wait` waits for a watcher first.
//! - `--fulls FILE` writes, for every snapshot taken, `tick<TAB>canonical(content)`: what a full frame of that tick
//!   says, to compare with what a watcher folded (the linked claim; `tools/arena-view/check.mjs`).

use ngc_arena::feed::snapshot;
use ngc_arena::perception::{Perceiver, brief};
use ngc_arena::watch::canonical;
use ngc_arena::yaml::{Node, to_yaml};
use ngc_arena::{Action, Record, TICK_HZ, Watch, WatchConfig};
use std::io::Write;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let val = |f: &str| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1)).cloned();
    let has = |f: &str| a.iter().any(|x| x == f);
    let path = val("--record").expect("--record FILE");
    let speed: f64 = val("--speed").and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let at: f64 = val("--at").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let quiet = has("--quiet");
    let trace: Option<u64> = val("--trace").and_then(|v| v.parse::<f64>().ok()).map(|v| (v * TICK_HZ as f64) as u64);
    let rec = Record::from_text(&std::fs::read_to_string(&path).expect("read the record")).expect("a record");
    // the entrant's own rate: its first rate_hz action (30 a second, serve's default, until it asks)
    let mut rate = val("--rate").and_then(|v| v.parse().ok());
    let fixed_rate = rate.is_some();
    let t0 = Instant::now();
    let back = rec.replay().expect("re-run");
    let same = back.digest() == rec.digest;
    println!(
        "record {path}: seed {}, {} ticks, {} actions; re-run in {:.2} s: digest {:016x} recorded {:016x}: {}",
        rec.seed,
        rec.ticks,
        rec.actions.len(),
        t0.elapsed().as_secs_f64(),
        back.digest(),
        rec.digest,
        if same { "the same" } else { "DIFFERENT" }
    );
    let mut s = rec.session().expect("session");
    let mut per = Perceiver::new(&mut s);
    let cfg = WatchConfig {
        listen: val("--listen").and_then(|v| v.parse().ok()),
        dial: val("--dial").and_then(|v| v.parse().ok()),
        rate_hz: rate.unwrap_or(30.0),
        holder: format!("the record {path}"),
        ..WatchConfig::default()
    };
    let watch = Watch::start(cfg, to_yaml(&brief(&s))).expect("watch");
    if let Some(p) = watch.port() {
        println!("listening 127.0.0.1:{p}");
    }
    std::io::stdout().flush().ok();
    let status = |s: &ngc_arena::Session, speed: f64, paused: bool| {
        Node::map(vec![
            ("mode", Node::str("replay")),
            ("event", Node::str(s.cfg.event.name)),
            ("dest", Node::str(format!("pad-{} {}", s.dest.island, s.dest.name))),
            ("tick", Node::int(s.tick as i64)),
            ("score", Node::num(s.running_score(), 0)),
            ("state", Node::str(s.outcome.as_ref().map_or("running", |o| o.word()))),
            ("camera", Node::str("none (no renderer)")),
            ("record", Node::str(path.clone())),
            ("seed", Node::int(rec.seed as i64)),
            ("t", Node::num(s.t(), 1)),
            ("of_s", Node::num(rec.ticks as f64 / rec.tick_hz as f64, 1)),
            ("speed", Node::num(speed, 2)),
            ("paused", Node::Bool(paused)),
            ("digest", Node::str(format!("{:016x}", rec.digest))),
            ("rerun", Node::str(format!("{:016x}", back.digest()))),
            ("check", Node::str(if same { "same" } else { "DIFFERENT" })),
        ])
    };
    if has("--wait") {
        while !watch.watched() {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let mut fulls = val("--fulls").map(|p| std::io::BufWriter::new(std::fs::File::create(p).expect("--fulls")));
    let every = |r: f64| (TICK_HZ as f64 / r).round().max(1.0) as u64;
    let start_tick = (at * TICK_HZ as f64) as u64;
    let mut i = 0;
    let mut start = Instant::now();
    let mut last_note = Instant::now() - Duration::from_secs(1);
    let mut took = 0u64;
    while s.tick < rec.ticks && !s.done() {
        if s.tick >= start_tick {
            if s.tick == start_tick {
                start = Instant::now();
            }
            let due = start + Duration::from_secs_f64((s.tick - start_tick + 1) as f64 / TICK_HZ as f64 / speed);
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
        }
        while i < rec.actions.len() && rec.actions[i].0 == s.tick {
            let act = Action::parse(&rec.actions[i].1).expect("action");
            if let Some(r) = act.rate_hz
                && !fixed_rate
            {
                rate = Some(r);
                watch.set_default_rate(r);
            }
            s.apply(&act);
            if s.tick >= start_tick {
                watch.action(s.tick, &act);
            }
            i += 1;
        }
        s.step();
        // (--trace S: the pose every S seconds, to compare the same record re-run on two machines)
        if let Some(k) = trace
            && s.tick.is_multiple_of(k)
        {
            let h = &s.game.h;
            println!(
                "trace t {:.0} pos {:.9} {:.9} {:.9} digest {:016x}",
                s.t(),
                h.pos.x,
                h.pos.y,
                h.pos.z,
                s.digest()
            );
        }
        let e = every(rate.unwrap_or(30.0));
        if s.tick.is_multiple_of(e) || s.done() || watch.wants(s.tick) {
            let snap = snapshot(&mut s, &mut per);
            if s.tick >= start_tick {
                if let Some(f) = fulls.as_mut() {
                    writeln!(f, "{}\t{}", snap.tick, canonical(&snap.content)).ok();
                }
                took += 1;
                watch.publish(snap);
            }
        }
        if s.tick >= start_tick && last_note.elapsed() >= Duration::from_millis(250) {
            last_note = Instant::now();
            watch.note("status", &status(&s, speed, false));
            if !quiet {
                print!(
                    "\rt {:6.1} s  tick {:6}  snapshots {took}  watchers {}   ",
                    s.t(),
                    s.tick,
                    watch.watchers().len()
                );
                std::io::stdout().flush().ok();
            }
        }
    }
    watch.note("status", &status(&s, speed, false));
    let mut parts: Vec<(&str, Node)> = vec![
        ("outcome", Node::str(s.outcome.as_ref().map_or("not finished".into(), |o| format!("{o:?}")))),
        ("score", Node::num(s.score.total(), 0)),
    ];
    let table: Vec<Node> = s
        .score
        .parts
        .iter()
        .map(|(n, what, p)| {
            Node::map(vec![("part", Node::str(*n)), ("what", Node::str(what.clone())), ("points", Node::num(*p, 0))])
        })
        .collect();
    parts.push(("parts", Node::List(table)));
    watch.note("result", &Node::map(parts));
    println!(
        "\nreplayed to tick {} ({:.1} s): {}; digest {:016x}: {}",
        s.tick,
        s.t(),
        s.outcome.as_ref().map_or("not finished".into(), |o| format!("{o:?}")),
        s.digest(),
        if s.digest() == rec.digest { "the recorded one" } else { "NOT the recorded one" }
    );
    if let Some(mut f) = fulls {
        f.flush().ok();
    }
    std::thread::sleep(Duration::from_millis(500));
    watch.finish();
    std::thread::sleep(Duration::from_millis(300));
}
