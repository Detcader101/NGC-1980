//! (arenaview1) The linked claim: what a watcher of the seat holds for tick N is what the session composed for tick
//! N, and the action it is shown for tick N is the one the session applied (and recorded) at tick N. Over a real
//! localhost socket, with the watcher folding deltas as any agent's client does.

use ngc_arena::feed::{fold, snapshot};
use ngc_arena::perception::{Perceiver, brief};
use ngc_arena::watch::canonical;
use ngc_arena::wire::{read_doc, write_doc};
use ngc_arena::yaml::{Node, parse, to_yaml};
use ngc_arena::{Action, Session, SessionConfig, Watch, WatchConfig};
use std::collections::HashMap;
use std::io::BufReader;
use std::net::TcpStream;
use std::time::Duration;

struct Seen {
    /// (seq, canonical content of the folded state)
    frames: Vec<(u64, String)>,
    /// (tick, action line)
    actions: Vec<(u64, String)>,
    deltas: usize,
    refusals: Vec<String>,
    briefs: usize,
}

fn watcher(port: u16, misbehave: bool) -> Seen {
    let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut w = s.try_clone().unwrap();
    let mut r = BufReader::new(s);
    let mut state: Option<Node> = None;
    let mut seen = Seen { frames: vec![], actions: vec![], deltas: 0, refusals: vec![], briefs: 0 };
    let mut asked = false;
    while let Ok(Some(doc)) = read_doc(&mut r) {
        let kind = doc.lines().find_map(|l| l.strip_prefix("# doc: ")).map(str::to_string);
        match kind.as_deref() {
            Some("end") => break,
            Some("action") => {
                let tick: u64 = doc.lines().find_map(|l| l.strip_prefix("# tick: ")).unwrap().parse().unwrap();
                let line = doc.lines().find(|l| !l.starts_with('#')).unwrap().to_string();
                seen.actions.push((tick, line));
                continue;
            }
            Some(_) => continue,
            None => {}
        }
        let n = parse(&doc).unwrap();
        if n.get("kind").and_then(Node::as_str) == Some("brief") {
            seen.briefs += 1;
            continue;
        }
        if n.get("kind").and_then(Node::as_str) == Some("delta") {
            seen.deltas += 1;
        }
        if let Some(e) = n.get("ack").and_then(|a| a.get("err")).and_then(Node::as_str) {
            seen.refusals.push(e.to_string());
        }
        assert!(fold(&mut state, &n), "a delta whose base is not the frame held");
        let seq = n.get("seq").and_then(Node::as_f64).unwrap() as u64;
        seen.frames.push((seq, canonical(state.as_ref().unwrap())));
        let mut reply = format!("seq: {seq}\n");
        if misbehave && !asked && seen.frames.len() == 5 {
            asked = true;
            reply.push_str("set: {collective: 1}\n");
        }
        write_doc(&mut w, &reply, None).unwrap();
    }
    seen
}

#[test]
fn a_watcher_holds_what_the_session_composed_and_the_actions_it_applied() {
    let mut s = Session::new(SessionConfig::e0(1));
    let mut per = Perceiver::new(&mut s);
    let cfg = WatchConfig { listen: Some(0), rate_hz: 60.0, ..WatchConfig::default() };
    let watch = Watch::start(cfg, to_yaml(&brief(&s))).unwrap();
    let port = watch.port().unwrap();
    let good = std::thread::spawn(move || watcher(port, false));
    let bad = std::thread::spawn(move || watcher(port, true));
    while watch.watchers().iter().filter(|w| w.alive).count() < 2 {
        std::thread::sleep(Duration::from_millis(5));
    }
    // a scripted flight of 12 s: the assist chosen, the lift-off, a run forward, a turn of the head (so the panel and
    // the view change), the head back
    let script: Vec<(u64, &str)> = vec![
        (0, "{press: [sas_on], set: {collective: 0.2}}"),
        (360, "{set: {collective: 0.62}}"),
        (1800, "{set: {cyclic: [0, -0.25], collective: 0.55}}"),
        (2400, "{head: {yaw_deg: 60, pitch_deg: -30}}"),
        (2401, "{set: {pedal: 0.1}}"),
        (3000, "{head: {yaw_deg: 0, pitch_deg: -9}, set: {pedal: 0}}"),
        (3600, "{set: {cyclic: [0.1, -0.1]}}"),
    ];
    let mut composed: HashMap<u64, String> = HashMap::new();
    let mut k = 0;
    let mut last_seq = 0;
    while s.tick < 4320 {
        while k < script.len() && script[k].0 == s.tick {
            let mut a = Action::parse(script[k].1).unwrap();
            a.seq = Some(last_seq);
            s.apply(&a);
            watch.action(s.tick, &a);
            k += 1;
        }
        s.step();
        if s.tick.is_multiple_of(6) {
            let snap = snapshot(&mut s, &mut per);
            composed.insert(snap.tick, canonical(&snap.content));
            last_seq = snap.tick;
            watch.publish(snap);
            // (about a quarter of real time, so that the watchers take most frames; any they skip is skipped, newest
            // wins, and the comparison holds for those they take)
            std::thread::sleep(Duration::from_micros(4000));
        }
    }
    std::thread::sleep(Duration::from_millis(200));
    watch.note("end", &Node::map(vec![]));
    let good = good.join().unwrap();
    let bad = bad.join().unwrap();
    for seen in [&good, &bad] {
        assert_eq!(seen.briefs, 1);
        assert!(seen.frames.len() > 300, "frames taken: {}", seen.frames.len());
        assert!(seen.deltas * 2 > seen.frames.len(), "mostly deltas: {} of {}", seen.deltas, seen.frames.len());
        let mut same = 0;
        for (seq, c) in &seen.frames {
            assert_eq!(composed.get(seq), Some(c), "tick {seq}: the watcher holds something else");
            same += 1;
        }
        // the actions as applied and recorded, at their ticks, in order
        assert_eq!(seen.actions, s.applied, "the actions shown are the session's record");
        println!(
            "watcher: {same} frames ({} deltas) each the session's composition of its tick; {} actions = the record",
            seen.deltas,
            seen.actions.len()
        );
    }
    assert!(good.refusals.is_empty());
    assert_eq!(bad.refusals.len(), 1, "{:?}", bad.refusals);
    assert!(bad.refusals[0].contains("not taken"), "{}", bad.refusals[0]);
    // and the refused action touched nothing: the record holds only the script
    assert_eq!(s.applied.len(), script.len());
}

/// (the seat held through the socket) An agent's client on the seat port holds the controls: its actions are taken,
/// applied and shown to the watchers with its note and its delay; a second client on the seat port is refused.
#[test]
fn an_agent_on_the_seat_port_holds_the_controls() {
    let mut s = Session::new(SessionConfig::e0(2));
    let mut per = Perceiver::new(&mut s);
    let cfg = WatchConfig { listen: Some(0), seat_listen: Some(0), rate_hz: 60.0, ..WatchConfig::default() };
    let watch = Watch::start(cfg, to_yaml(&brief(&s))).unwrap();
    let (port, seat) = (watch.port().unwrap(), watch.seat_port().unwrap());
    let w = std::thread::spawn(move || watcher(port, false));
    let agent = std::thread::spawn(move || {
        let st = TcpStream::connect(("127.0.0.1", seat)).unwrap();
        let mut out = st.try_clone().unwrap();
        let mut r = BufReader::new(st);
        let mut sent = 0;
        while let Ok(Some(doc)) = read_doc(&mut r) {
            let n = parse(&doc).unwrap();
            if n.get("kind").and_then(Node::as_str) == Some("brief") {
                write_doc(&mut out, "rate_hz: 60\n", None).unwrap();
                continue;
            }
            let Some(seq) = n.get("seq").and_then(Node::as_f64).map(|q| q as u64) else {
                panic!("the agent was given something that is not a frame: {doc}");
            };
            let a = if sent == 0 {
                format!("# remember: lift gently\nseq: {seq}\npress: [sas_on]\nset: {{collective: 0.6}}\n")
            } else {
                format!("seq: {seq}\n")
            };
            sent += 1;
            write_doc(&mut out, &a, None).unwrap();
            if sent == 30 {
                break;
            }
        }
    });
    while watch.watchers().iter().filter(|x| x.alive).count() < 2 || !watch.seat().started {
        std::thread::sleep(Duration::from_millis(2));
    }
    // a second holder is refused
    let second = TcpStream::connect(("127.0.0.1", seat)).unwrap();
    let mut r2 = BufReader::new(second);
    let refused = read_doc(&mut r2).unwrap().unwrap_or_default();
    assert!(refused.contains("the seat is taken"), "{refused}");
    let mut taken = 0;
    while s.tick < 1440 {
        for i in watch.take_seat() {
            s.apply(&i.action);
            watch.action_noted(s.tick, &i.action, i.delay_ms, &i.notes);
            taken += 1;
        }
        s.step();
        if s.tick.is_multiple_of(6) {
            watch.publish(snapshot(&mut s, &mut per));
            std::thread::sleep(Duration::from_micros(3000));
        }
    }
    agent.join().unwrap();
    watch.note("end", &Node::map(vec![]));
    let seen = w.join().unwrap();
    assert!(taken >= 30, "taken {taken}");
    assert_eq!(s.applied.len(), taken);
    assert!(s.applied[1].1.contains("collective: 0.6"), "{:?}", &s.applied[..2]);
    assert!(s.game.h.pos.y > 0.5 || !s.game.h.landed, "the agent's collective lifted her");
    assert_eq!(seen.actions, s.applied);
    println!("agent: {taken} actions taken through the seat port, the first with its note; the watcher saw them all");
}
