//! E0 behind a socket on 127.0.0.1 (the protocol: `ngc_arena::wire`).
//!
//! ```text
//! cargo run --release -j 2 -p ngc-arena --example serve -- [--clock real|stepped] [--seed N] [--port P] [--window 2] [--record FILE]
//! ```
//! The clocks (the user, 2026-11-23: "real time only"): **real** (one second a second: the ladder's only clock) and
//! **stepped** (the clock advances a frame's ticks when the client has answered that frame: a tool for tests and
//! replays, not a rated class). One client, one match. At the end it prints its measurements, writes the record and
//! re-runs it in process: the digests must agree.

use ngc_arena::feed::{Feed, Snapshot, snapshot};
use ngc_arena::perception::{Perceiver, brief};
use ngc_arena::session::{Record, Session, SessionConfig};
use ngc_arena::wire::{med_p99, read_doc, wall_us, write_doc};
use ngc_arena::yaml::to_yaml;
use ngc_arena::{Action, TICK_HZ};
use std::io::{BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// What the session's thread and the writer share.
#[derive(Default)]
struct Shared {
    /// the newest snapshot and when it was taken (unix us)
    snap: Option<(Arc<Snapshot>, u64)>,
    /// answers to actions, for the next frame
    acks: Vec<(Option<u64>, Option<String>)>,
    /// the newest `seq` the client has named
    receipt: Option<u64>,
    resync: bool,
    done: bool,
    /// the writer's measurements: compose times (us), frames and bytes written
    compose_us: Vec<f64>,
    sent: u64,
    bytes: u64,
    sent_seqs: Vec<u64>,
    /// when each recent snapshot was taken (tick, unix us), and the delays from a snapshot to the action naming it
    /// arriving (ms, wall clock)
    stamps: std::collections::VecDeque<(u64, u64)>,
    wall_delays: Vec<f64>,
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let val = |f: &str| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1)).cloned();
    let stepped = val("--clock").as_deref() == Some("stepped");
    let seed: u32 = val("--seed").and_then(|v| v.parse().ok()).unwrap_or(0);
    let port: u16 = val("--port").and_then(|v| v.parse().ok()).unwrap_or(0);
    let window: usize = val("--window").and_then(|v| v.parse().ok()).unwrap_or(2);
    let record_path = val("--record");
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("bind");
    println!("listening {}", listener.local_addr().unwrap());
    std::io::stdout().flush().ok();
    let (stream, _) = listener.accept().expect("accept");
    stream.set_nodelay(true).ok();

    let mut s = Session::new(SessionConfig::e0(seed));
    let mut per = Perceiver::new(&mut s);
    let mut w = stream.try_clone().unwrap();
    write_doc(&mut w, &to_yaml(&brief(&s)), None).expect("brief");

    let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
    // the reader: actions in, with the time they arrived
    let (tx, rx) = mpsc::channel::<Result<Action, String>>();
    {
        let shared = shared.clone();
        let stream = stream.try_clone().unwrap();
        std::thread::spawn(move || {
            let mut r = BufReader::new(stream);
            while let Ok(Some(doc)) = read_doc(&mut r) {
                let act = Action::parse(&doc);
                if let Ok(a) = &act {
                    let (m, cv) = &*shared;
                    let mut sh = m.lock().unwrap();
                    if let Some(q) = a.seq {
                        let now = wall_us();
                        if let Some(&(_, st)) = sh.stamps.iter().find(|x| x.0 == q) {
                            sh.wall_delays.push(now.saturating_sub(st) as f64 / 1000.0);
                        }
                        sh.receipt = Some(sh.receipt.map_or(q, |r| r.max(q)));
                    }
                    cv.notify_all();
                }
                if tx.send(act).is_err() {
                    break;
                }
            }
        });
    }
    // the writer: the newest snapshot, when the window allows, against what this client was last given
    let writer = {
        let shared = shared.clone();
        let mut out: TcpStream = stream.try_clone().unwrap();
        std::thread::spawn(move || {
            let mut feed = Feed::new(3.0);
            let mut last: Option<u64> = None;
            loop {
                let (snap, stamp, acks, resync, done) = {
                    let (m, cv) = &*shared;
                    let mut sh = m.lock().unwrap();
                    loop {
                        let newer = sh.snap.as_ref().is_some_and(|x| last.is_none_or(|l| x.0.tick > l));
                        let in_flight = sh.sent_seqs.iter().filter(|&&q| sh.receipt.is_none_or(|r| q > r)).count();
                        if newer && (in_flight < window || sh.done) {
                            break;
                        }
                        if sh.done && !newer {
                            return;
                        }
                        sh = cv.wait(sh).unwrap();
                    }
                    let (sn, st) = sh.snap.clone().unwrap();
                    (sn, st, std::mem::take(&mut sh.acks), std::mem::take(&mut sh.resync), sh.done)
                };
                if let Some((seq, err)) = acks.into_iter().last() {
                    feed.acknowledge(seq, err);
                }
                feed.force_full |= resync;
                let t0 = Instant::now();
                let (text, _) = feed.compose(&snap);
                let us = t0.elapsed().as_secs_f64() * 1e6;
                last = Some(snap.tick);
                if write_doc(&mut out, &text, Some(stamp)).is_err() {
                    return;
                }
                let (m, _) = &*shared;
                let mut sh = m.lock().unwrap();
                sh.compose_us.push(us);
                sh.sent += 1;
                sh.bytes += text.len() as u64;
                sh.sent_seqs.push(snap.tick);
                if sh.sent_seqs.len() > 64 {
                    sh.sent_seqs.remove(0);
                }
                if done && sh.snap.as_ref().is_some_and(|x| x.0.tick == snap.tick) {
                    return;
                }
            }
        })
    };

    let dt = 1.0 / TICK_HZ as f64;
    let mut every: u64 = (TICK_HZ / 30) as u64;
    let mut delays_ms: Vec<f64> = Vec::new();
    let (mut step_us, mut filter_us) = (Vec::new(), Vec::new());
    let mut late_ticks = 0u64;
    let start = Instant::now();
    let wall0 = wall_us();
    let apply = |s: &mut Session, act: Result<Action, String>, every: &mut u64, delays: &mut Vec<f64>| {
        let (m, cv) = &*shared;
        let mut sh = m.lock().unwrap();
        match act {
            Ok(a) => {
                if let Some(q) = a.seq {
                    delays.push((s.tick.saturating_sub(q)) as f64 * dt * 1000.0);
                }
                if let Some(r) = a.rate_hz {
                    *every = (TICK_HZ as f64 / r).round().max(1.0) as u64;
                }
                sh.resync |= a.resync;
                sh.acks.push((a.seq, None));
                s.apply(&a);
            }
            Err(e) => sh.acks.push((None, Some(e))),
        }
        cv.notify_all();
    };
    let publish = |s: &mut Session, per: &mut Perceiver, filter_us: &mut Vec<f64>| {
        let t0 = Instant::now();
        let snap = snapshot(s, per);
        filter_us.push(t0.elapsed().as_secs_f64() * 1e6);
        let (m, cv) = &*shared;
        let mut sh = m.lock().unwrap();
        let now = wall_us();
        sh.stamps.push_back((snap.tick, now));
        if sh.stamps.len() > 4096 {
            sh.stamps.pop_front();
        }
        sh.snap = Some((Arc::new(snap), now));
        cv.notify_all();
    };
    publish(&mut s, &mut per, &mut filter_us);
    let mut closed = false;
    while !s.done() && !closed {
        if stepped {
            // wait for the answer to the last frame published, then run the frame's ticks
            let want = s.tick;
            loop {
                match rx.recv_timeout(Duration::from_secs(30)) {
                    Ok(act) => {
                        let answers = act.as_ref().ok().and_then(|a| a.seq).is_some_and(|q| q >= want);
                        apply(&mut s, act, &mut every, &mut delays_ms);
                        if answers {
                            break;
                        }
                    }
                    Err(_) => {
                        closed = true;
                        break;
                    }
                }
            }
            for _ in 0..every {
                let t0 = Instant::now();
                s.step();
                step_us.push(t0.elapsed().as_secs_f64() * 1e6);
                if s.done() {
                    break;
                }
            }
            publish(&mut s, &mut per, &mut filter_us);
        } else {
            // real time: tick n at start + n / 360 s
            let due = start + Duration::from_secs_f64((s.tick + 1) as f64 * dt);
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            } else if now - due > Duration::from_secs_f64(dt) {
                late_ticks += 1;
            }
            loop {
                match rx.try_recv() {
                    Ok(act) => apply(&mut s, act, &mut every, &mut delays_ms),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        closed = true;
                        break;
                    }
                }
            }
            let t0 = Instant::now();
            s.step();
            step_us.push(t0.elapsed().as_secs_f64() * 1e6);
            if s.tick.is_multiple_of(every) || s.done() {
                publish(&mut s, &mut per, &mut filter_us);
            }
        }
    }
    let wall_s = (wall_us() - wall0) as f64 / 1e6;
    {
        let (m, cv) = &*shared;
        m.lock().unwrap().done = true;
        cv.notify_all();
    }
    writer.join().ok();
    let (sent, bytes, mut compose, mut wall_delays) = {
        let (m, _) = &*shared;
        let sh = m.lock().unwrap();
        (sh.sent, sh.bytes, sh.compose_us.clone(), sh.wall_delays.clone())
    };
    let o = s.outcome.clone();
    println!(
        "clock {} seed {seed}: {} after {:.1} s of match clock in {:.1} s of wall clock; score {:.0}; late ticks {late_ticks}",
        if stepped { "stepped" } else { "real" },
        o.as_ref().map_or("closed".to_string(), |o| format!("{o:?}")),
        s.t(),
        wall_s,
        s.score.total()
    );
    let d95 = ngc_arena::wire::quantile(&mut wall_delays, 0.95);
    let (wm, wp) = med_p99(&mut wall_delays);
    println!(
        "snapshot -> its action arriving (wall clock): median {wm:.2} ms, p95 {d95:.2} ms, p99 {wp:.2} ms ({} actions)",
        wall_delays.len()
    );
    let (dm, dp) = med_p99(&mut delays_ms);
    let (sm, sp) = med_p99(&mut step_us);
    let (fm, fp) = med_p99(&mut filter_us);
    let (cm, cp) = med_p99(&mut compose);
    println!(
        "frames written {sent} ({:.1} a second, {:.0} bytes a second); frame -> action taking effect: median {dm:.1} ms, p99 {dp:.1} ms ({} actions)",
        sent as f64 / wall_s,
        bytes as f64 / wall_s,
        delays_ms.len()
    );
    println!(
        "cost (us, median / p99): session tick {sm:.1} / {sp:.1}; filter {fm:.1} / {fp:.1}; writer {cm:.1} / {cp:.1}"
    );
    let rec = s.record();
    let text = rec.to_text();
    if let Some(p) = record_path {
        std::fs::write(&p, &text).expect("record");
        println!("record written to {p} ({} actions, {} bytes)", rec.actions.len(), text.len());
        let info = ngc_arena::session::ResultInfo {
            entrant: val("--entrant").unwrap_or_else(|| "scripted-pilot-e0".into()),
            attempt: 1,
            build: val("--build"),
            replay: Some(p.clone()),
            delay: Some((wm, d95, delays_ms.len() as f64 / (s.t() / 60.0))),
        };
        let rp = format!("{p}.result.json");
        std::fs::write(&rp, serde_json::to_string_pretty(&s.result_json(&info)).unwrap() + "\n").expect("result");
        println!("result record written to {rp}");
    }
    let back = Record::from_text(&text).and_then(|r| r.replay()).expect("replay");
    println!(
        "digest live {:016x}, replayed in process {:016x}: {}",
        rec.digest,
        back.digest(),
        if back.digest() == rec.digest { "the same" } else { "DIFFERENT" }
    );
}
