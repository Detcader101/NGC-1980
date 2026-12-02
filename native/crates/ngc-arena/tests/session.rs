//! ngc-arena's proofs: determinism, the record's replay, the flight against the tick, the feed's folding (a reader of
//! deltas, also one that skips, holds what a full frame says), the action's refusal in the next `ack`, the frame
//! budgets.

use ngc_arena::feed::{Feed, fold, snapshot};
use ngc_arena::harness::{RunCfg, run};
use ngc_arena::perception::Perceiver;
use ngc_arena::session::{Record, Session, SessionConfig};
use ngc_arena::yaml::{Node, parse, tokens};
use ngc_arena::{Action, Press};

/// The same seed and the same actions at the same ticks give the same digest; the record replays to it.
#[test]
fn deterministic_and_replayed() {
    let cfg = RunCfg { seed: 1, rate_hz: 10.0, delay_ms: 200.0, trace: false };
    let a = run(cfg, true);
    let b = run(cfg, false);
    assert_eq!(a.digest, b.digest, "two runs");
    assert_eq!(a.outcome, "delivered", "{} {}", a.outcome, a.detail);
    let rec = a.record.unwrap();
    let text = rec.to_text();
    let back = Record::from_text(&text).unwrap();
    assert_eq!(back, rec);
    let s = back.replay().unwrap();
    assert_eq!(s.digest(), rec.digest, "the replay");
    assert_eq!(s.outcome.as_ref().map(|o| o.word()), Some("delivered"));
    println!("record: {} actions, {} bytes, digest {:016x}", rec.actions.len(), text.len(), rec.digest);
}

/// A scripted flight by time (the lift-off of `--autofly`, a climb, a run forward, a turn), the same at every step.
fn controls_at(t: f64) -> Action {
    let coll = if t < 5.0 {
        0.0
    } else if t < 9.0 {
        (t - 5.0) / 4.0 * 0.62
    } else {
        0.5
    };
    let (cx, cy) = if t < 12.0 {
        (0.0, 0.0)
    } else if t < 25.0 {
        (0.0, -0.35)
    } else {
        (0.3, -0.25)
    };
    Action { collective: Some(coll), cyclic: Some([cx, cy]), pedal: Some(0.0), ..Action::default() }
}

fn fly(tick_hz: u32, var: Option<&[f64]>, until: f64) -> Vec<[f64; 9]> {
    let mut cfg = SessionConfig::e0(0);
    cfg.tick_hz = tick_hz;
    let mut s = Session::new(cfg);
    s.apply(&Action { press: vec![Press::SasOn], ..Action::default() });
    let marks = [10.0, 20.0, 30.0, until];
    let mut out = Vec::new();
    let mut k = 0;
    let mut i = 0;
    while s.t() < until - 1e-9 && !s.done() {
        s.apply(&controls_at(s.t()));
        match var {
            Some(v) => {
                s.step_var(v[i % v.len()]);
                i += 1;
            }
            None => s.step(),
        }
        if k < marks.len() && s.t() >= marks[k] - 1e-9 {
            let h = &s.game.h;
            let (p, r, _) = h.attitude();
            out.push([
                s.t(),
                h.pos.x,
                h.pos.y,
                h.pos.z,
                h.vel.length(),
                p.to_degrees(),
                r.to_degrees(),
                h.rpm(),
                h.torque,
            ]);
            k += 1;
        }
    }
    out
}

/// The tick does not change the flight's character: the same inputs at 360 Hz, at 60 Hz and at the program's own
/// variable frame (a display wandering between 40 and 144 Hz) fly the same path.
#[test]
fn fixed_tick_keeps_the_flight() {
    let jitter = [1.0 / 144.0, 1.0 / 60.0, 1.0 / 90.0, 1.0 / 40.0, 1.0 / 120.0, 1.0 / 75.0];
    let a = fly(360, None, 40.0);
    let b = fly(60, None, 40.0);
    let c = fly(360, Some(&jitter), 40.0);
    let gap =
        |x: &[f64; 9], y: &[f64; 9]| ((x[1] - y[1]).powi(2) + (x[2] - y[2]).powi(2) + (x[3] - y[3]).powi(2)).sqrt();
    for i in 0..a.len() {
        println!(
            "t {:5.2}: 360 Hz at ({:8.2}, {:6.2}, {:8.2}) {:5.2} m/s pitch {:5.1} roll {:5.1} NR {:.3} TQ {:4.1}; 60 Hz off by {:.2} m ({:+.3} m/s, {:+.2} deg, {:+.2} deg); variable off by {:.2} m ({:+.3} m/s)",
            a[i][0],
            a[i][1],
            a[i][2],
            a[i][3],
            a[i][4],
            a[i][5],
            a[i][6],
            a[i][7],
            a[i][8],
            gap(&a[i], &b[i]),
            b[i][4] - a[i][4],
            b[i][5] - a[i][5],
            b[i][6] - a[i][6],
            gap(&a[i], &c[i]),
            c[i][4] - a[i][4]
        );
    }
    // 40 s and some 400 m flown: the paths stay within a few metres and the speeds within a few per cent
    let (l, lb, lc) = (a.last().unwrap(), b.last().unwrap(), c.last().unwrap());
    assert!(gap(l, lb) < 10.0 && gap(l, lc) < 10.0, "{} {}", gap(l, lb), gap(l, lc));
    assert!((l[4] - lb[4]).abs() < 0.05 * l[4] && (l[4] - lc[4]).abs() < 0.05 * l[4]);
}

/// Keys sorted, at every depth (a reader's merged state keeps a key that came back at the end: order is the frames'
/// printing, not the content).
fn sorted(n: &Node) -> Node {
    match n {
        Node::Map(kv) => {
            let mut v: Vec<(String, Node)> = kv.iter().map(|(k, x)| (k.clone(), sorted(x))).collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            Node::Map(v)
        }
        Node::List(l) => {
            let mut v: Vec<Node> = l.iter().map(sorted).collect();
            v.sort_by_key(|x| x.get("id").and_then(Node::as_str).unwrap_or("").to_string());
            Node::List(v)
        }
        x => x.clone(),
    }
}

/// The content without the frame's own header.
fn body(n: &Node) -> Node {
    let mut b = n.clone();
    for k in ["v", "seq", "base", "t", "kind", "ack", "gone"] {
        b.remove(k);
    }
    // cues are per client (since its last frame): not compared
    if let Some(s) = b.get_mut("sound") {
        s.remove("cues");
    }
    sorted(&b)
}

/// A reader of deltas holds what a full frame of the same tick says; so does one whose writer skipped snapshots
/// (newest wins). Checked over a flight by the pilot.
#[test]
fn deltas_fold_to_the_full_frame() {
    let mut s = Session::new(SessionConfig::e0(2));
    let mut per = Perceiver::new(&mut s);
    let mut pilot = ngc_arena::pilot::Pilot::new();
    let mut fa = Feed::new(3.0);
    let mut fb = Feed::new(3.0);
    let (mut sa, mut sb): (Option<Node>, Option<Node>) = (None, None);
    let mut checked = 0;
    let mut skip = 0u64;
    while s.t() < 90.0 && !s.done() {
        if s.tick.is_multiple_of(12) {
            let snap = snapshot(&mut s, &mut per);
            let (ta, _) = fa.compose(&snap);
            assert!(fold(&mut sa, &parse(&ta).unwrap()), "fold a at {}", s.tick);
            // b skips snapshots in an uneven pattern
            skip = (skip * 7 + 3) % 5;
            if skip < 2 {
                let (tb, _) = fb.compose(&snap);
                assert!(fold(&mut sb, &parse(&tb).unwrap()), "fold b at {}", s.tick);
            }
            let mut full = Feed::new(3.0);
            let (tf, isfull) = full.compose(&snap);
            assert!(isfull);
            let f = body(&parse(&tf).unwrap());
            assert!(
                body(sa.as_ref().unwrap()).same(&f),
                "a at {}:\n{}\n{}",
                s.tick,
                ngc_arena::yaml::to_yaml(&body(sa.as_ref().unwrap())),
                ngc_arena::yaml::to_yaml(&f)
            );
            if skip < 2 {
                assert!(body(sb.as_ref().unwrap()).same(&f), "b at {}", s.tick);
            }
            checked += 1;
            let act = pilot.decide(&ta);
            let a = Action::parse(&act).unwrap();
            fa.acknowledge(a.seq, None);
            s.apply(&a);
        }
        s.step();
    }
    assert!(checked > 600, "{checked}");
}

/// A refused action changes nothing and the next frame says why.
#[test]
fn refused_action_is_acknowledged() {
    let mut s = Session::new(SessionConfig::e0(0));
    let mut per = Perceiver::new(&mut s);
    let mut feed = Feed::new(3.0);
    let before = s.ctl;
    match Action::parse("seq: 5\nset: {collective: 1.5, pedal: 0.2}\n") {
        Ok(_) => panic!("taken"),
        Err(e) => feed.acknowledge(None, Some(e)),
    }
    assert_eq!(s.ctl, before);
    s.step();
    let (t, _) = feed.compose(&snapshot(&mut s, &mut per));
    let n = parse(&t).unwrap();
    assert_eq!(n.path("ack.ok").and_then(Node::as_bool), Some(false));
    assert!(n.path("ack.err").and_then(Node::as_str).unwrap().contains("set.collective"), "{t}");
}

/// The frame budgets (ARENA.md: a typical full frame under about 400 tokens, a delta under about 120), measured
/// over E0's five starts at 30 frames a second; the sizes are pinned so that a change to the schema shows.
#[test]
fn frame_budgets() {
    let mut full = (0.0, 0.0, 0usize);
    let mut delta = (0.0, 0.0, 0usize);
    for seed in 0..5 {
        let r = run(RunCfg { seed, rate_hz: 30.0, delay_ms: 0.0, trace: false }, false);
        let (nf, nd) = (r.frames[0] as f64, r.frames[1] as f64);
        full.0 += r.mean_full.1 * nf;
        full.1 += nf;
        full.2 = full.2.max(r.max_full.1);
        delta.0 += r.mean_delta.1 * nd;
        delta.1 += nd;
        delta.2 = delta.2.max(r.max_delta.1);
    }
    let (mf, md) = (full.0 / full.1, delta.0 / delta.1);
    println!("tokens (cl100k pre-tokens): full mean {mf:.0} max {}, delta mean {md:.0} max {}", full.2, delta.2);
    assert!(mf < 460.0, "full frames {mf}");
    assert!(md < 120.0, "delta frames {md}");
    assert_eq!(tokens("view:\n  - {id: pad-9, brg_deg: 2.0, el_deg: -14.5, rng_m: [60, 6]}\n"), 36);
}

/// The ladder's result record (native-ladder.md "Goal 7") for an E0 attempt: the required fields, a trial's shape.
#[test]
fn result_record_for_the_ladder() {
    let r = run(RunCfg { seed: 0, rate_hz: 30.0, delay_ms: 100.0, trace: false }, true);
    let v = r.result.unwrap();
    let text = serde_json::to_string_pretty(&v).unwrap();
    println!("{text}");
    for k in [
        "record", "format", "id", "event", "rules", "seed", "attempt", "status", "entrants", "outcome", "length_s",
        "digest",
    ] {
        assert!(v.get(k).is_some(), "{k} missing");
    }
    assert_eq!(v["record"], "result");
    assert_eq!(v["status"], "complete");
    let seat = &v["entrants"][0];
    assert_eq!(seat["side"], "solo");
    let parts: f64 = seat["parts"].as_object().unwrap().values().map(|x| x.as_f64().unwrap()).sum();
    assert!((parts - seat["score"].as_f64().unwrap()).abs() < 1e-9);
    assert_eq!(seat["delay"]["median_ms"].as_f64(), Some(100.0));
    assert_eq!(v["digest"].as_str().unwrap(), format!("{:016x}", r.digest));
    // keys come out sorted (serde_json's map without preserve_order), as the ladder's canonical form has them
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
}
