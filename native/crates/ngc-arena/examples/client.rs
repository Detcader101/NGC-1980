//! The scripted pilot through the socket (`serve`'s protocol: `ngc_arena::wire`).
//!
//! ```text
//! cargo run --release -j 2 -p ngc-arena --example client -- --port P [--rate 30]
//! ```
//! It reads the brief, asks for its frame rate, then: read a frame; fold in every frame already waiting (deltas build
//! on each other); answer the newest. It measures the delay from the tick's snapshot to its read (the transport's
//! `# wall_us` stamp against its own clock: one machine, one clock) and the ticks it never saw.

use ngc_arena::pilot::Pilot;
use ngc_arena::wire::{doc_buffered, med_p99, read_doc, stamp_of, wall_us, write_doc};
use ngc_arena::yaml::{Node, parse};
use std::io::BufReader;
use std::net::TcpStream;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let val = |f: &str| a.iter().position(|x| x == f).and_then(|p| a.get(p + 1)).cloned();
    let port: u16 = val("--port").and_then(|v| v.parse().ok()).expect("--port");
    let rate: f64 = val("--rate").and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream.set_nodelay(true).ok();
    let mut w = stream.try_clone().unwrap();
    let mut r = BufReader::new(stream);
    let brief = read_doc(&mut r).unwrap().expect("brief");
    let b = parse(&brief).expect("brief yaml");
    println!("brief: {}", b.get("goal").and_then(Node::as_str).unwrap_or("?"));
    write_doc(&mut w, &format!("rate_hz: {rate}\n"), None).unwrap();
    let mut pilot = Pilot::new();
    let mut read_ms: Vec<f64> = Vec::new();
    let (mut frames, mut folded_extra, mut last_seq, mut skipped) = (0u64, 0u64, None::<u64>, 0u64);
    let t0 = wall_us();
    let mut end = String::new();
    'run: loop {
        let mut ok;
        loop {
            let Ok(Some(doc)) = read_doc(&mut r) else { break 'run };
            let now = wall_us();
            if let Some(st) = stamp_of(&doc) {
                read_ms.push((now.saturating_sub(st)) as f64 / 1000.0);
            }
            frames += 1;
            ok = pilot.read(&doc);
            if let Some(q) = parse(&doc).ok().and_then(|n| n.get("seq").and_then(Node::as_f64)) {
                if let Some(l) = last_seq {
                    skipped += (q as u64).saturating_sub(l + 1);
                }
                last_seq = Some(q as u64);
            }
            if let Some(st) = pilot.state.as_ref().and_then(|s| s.path("task.state")).and_then(Node::as_str) {
                if st != "running" {
                    end = st.to_string();
                    break 'run;
                }
            }
            if !doc_buffered(&r) {
                break;
            }
            folded_extra += 1;
        }
        let act = if ok { pilot.act() } else { "resync: true\n".to_string() };
        if write_doc(&mut w, &act, None).is_err() {
            break;
        }
    }
    let secs = (wall_us() - t0) as f64 / 1e6;
    let (m, p) = med_p99(&mut read_ms);
    println!(
        "client at {rate} a second: {end}; {frames} frames read in {secs:.1} s ({:.1} a second), {folded_extra} folded without an answer, {skipped} ticks between frames never sent; tick -> read: median {m:.2} ms, p99 {p:.2} ms; decisions {}, resyncs {}",
        frames as f64 / secs,
        pilot.decisions,
        pilot.resyncs
    );
}
