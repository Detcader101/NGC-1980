//! The records: canonical bytes, round trips, unknown fields kept, the ledger's checks and its order independence.

use ngc_ladder::ledger::Ledger;
use ngc_ladder::record::*;
use ngc_ladder::rng::Rng;
use serde_json::{Map, Value, json};

pub fn sample_entrant() -> Entrant {
    let mut e = Entrant::new("haiku-5-5-h1", "Claude Haiku 5.5 (arena harness 1)", EntrantKind::VerifiedAgent);
    e.declares.model = Some("claude-haiku-5-5".into());
    e.declares.model_version = Some("2026-10".into());
    e.declares.harness = Some("ngc-arena-harness".into());
    e.declares.harness_version = Some("1.0.0".into());
    e.declares.settings.insert("decisions_per_s".into(), json!(2));
    e.declares.settings.insert("max_tokens".into(), json!(256));
    e
}

pub fn sample_event() -> Event {
    Event {
        id: "e1-uh1h-delivery".into(),
        name: "E1: UH-1H delivery".into(),
        class: "e1-delivery".into(),
        kind: EventKind::Trial,
        rules: "e1-delivery/1".into(),
        better: Better::Higher,
        draw_margin: 5.0,
        sides: vec![],
        extra: Map::new(),
    }
}

pub fn sample_result() -> ResultRecord {
    let mut seat = Seat::new("haiku-5-5-h1", "solo", 412.5);
    seat.parts.insert("delivered".into(), 500.0);
    seat.parts.insert("time_penalty".into(), -62.5);
    seat.parts.insert("over_torque_s".into(), -25.0);
    seat.delay = Some(Delay { median_ms: 640.0, p95_ms: 1210.0, actions_per_min: 88.5, extra: Map::new() });
    seat.cost = Some(Cost { usd: Some(0.0142), tokens_in: Some(51200), tokens_out: Some(3900), extra: Map::new() });
    ResultRecord {
        id: "t1-e1-haiku-5-5-h1-s42-a1".into(),
        event: "e1-uh1h-delivery".into(),
        rules: "e1-delivery/1".into(),
        seed: 42,
        build: "5f67ea02".into(),
        period: 0,
        tournament: Some("t1".into()),
        pairing: None,
        leg: None,
        legs: None,
        attempt: Some(1),
        status: Status::Complete,
        seats: vec![seat],
        outcome: Outcome { winner: None, reason: "landed on the pad".into(), extra: Map::new() },
        length_s: 287.25,
        digest: "863c0c7dd4bb8aea".into(),
        replay: Some("replays/t1/e1-haiku-5-5-h1-s42-a1.ngcrep".into()),
        extra: Map::new(),
    }
}

#[test]
fn print_one_of_each() {
    for r in [Record::Entrant(sample_entrant()), Record::Event(sample_event()), Record::Result(sample_result())] {
        print!("{}", r.to_canonical());
    }
}

#[test]
fn write_read_write_is_the_same_bytes() {
    for r in [Record::Entrant(sample_entrant()), Record::Event(sample_event()), Record::Result(sample_result())] {
        let a = r.to_canonical();
        let back = Record::parse_all(&a).unwrap();
        assert_eq!(back, vec![r.clone()]);
        assert_eq!(back[0].to_canonical(), a);
    }
}

#[test]
fn unknown_fields_are_kept() {
    let mut v = Record::Result(sample_result()).to_json();
    v["added_by_a_later_job"] = json!({"x": [1, 2.5, "y"]});
    v["entrants"][0]["tokens_per_decision"] = json!(140.25);
    v["entrants"][0]["delay"]["p99_ms"] = json!(1800);
    v["entrants"][0]["cost"]["cache_read"] = json!(40000);
    v["outcome"]["final_tick"] = json!(103410);
    let text = canonical(&v);
    let r = Record::parse_all(&text).unwrap();
    assert_eq!(r[0].to_canonical(), text);
    let mut e = Record::Entrant(sample_entrant()).to_json();
    e["declares"]["inner_loop"] = json!("pid-hover 2");
    e["contact"] = json!("x");
    let text = canonical(&e);
    assert_eq!(Record::parse_all(&text).unwrap()[0].to_canonical(), text);
}

#[test]
fn bad_records_are_refused() {
    let mut v = Record::Result(sample_result()).to_json();
    v["format"] = json!(FORMAT_VERSION + 1);
    assert!(Record::from_json(&v).unwrap_err().0.contains("newer"));
    let mut v = Record::Result(sample_result()).to_json();
    v["entrants"][0]["score"] = json!("12");
    assert!(Record::from_json(&v).is_err());
    let mut v = Record::Entrant(sample_entrant()).to_json();
    v["pin"] = json!({"rating": 1500.0, "rd": 30.0});
    assert!(Record::from_json(&v).unwrap_err().0.contains("only an anchor"));
    assert!(Record::from_json(&json!({"record": "nope"})).is_err());
}

fn match_event() -> Event {
    Event {
        id: "e2".into(),
        name: "E2".into(),
        class: "e2".into(),
        kind: EventKind::Match,
        rules: "e2/1".into(),
        better: Better::Higher,
        draw_margin: 0.0,
        sides: vec!["blue".into(), "red".into()],
        extra: Map::new(),
    }
}

fn leg(p: &str, leg: u64, blue: &str, red: &str, winner: Option<&str>) -> ResultRecord {
    let mut r = sample_result();
    r.id = format!("{p}-l{leg}");
    r.event = "e2".into();
    r.rules = "e2/1".into();
    r.pairing = Some(p.into());
    r.leg = Some(leg);
    r.legs = Some(2);
    r.attempt = None;
    r.seats = vec![Seat::new(blue, "blue", 1.0), Seat::new(red, "red", 0.0)];
    r.outcome.winner = winner.map(String::from);
    r
}

#[test]
fn ledger_checks_and_turns_legs_into_games() {
    let a = Entrant::new("a", "A", EntrantKind::Person);
    let b = Entrant::new("b", "B", EntrantKind::OpenAgent);
    let mut recs = vec![Record::Entrant(a), Record::Entrant(b), Record::Event(match_event())];
    // a wins as blue, b wins as blue: the pair is a draw.
    recs.push(Record::Result(leg("p1", 1, "a", "b", Some("blue"))));
    recs.push(Record::Result(leg("p1", 2, "b", "a", Some("blue"))));
    // a sweeps.
    recs.push(Record::Result(leg("p2", 1, "a", "b", Some("blue"))));
    recs.push(Record::Result(leg("p2", 2, "b", "a", Some("red"))));
    // only one leg in: pending.
    recs.push(Record::Result(leg("p3", 1, "a", "b", None)));
    // wrong rules version: rejected.
    let mut bad = leg("p4", 1, "a", "b", None);
    bad.rules = "e2/0".into();
    recs.push(Record::Result(bad));
    // an exact duplicate counts once; a conflicting one under the same id rejects both.
    recs.push(Record::Result(leg("p2", 1, "a", "b", Some("blue"))));
    let mut c1 = leg("p5", 1, "a", "b", Some("red"));
    c1.id = "dup".into();
    let mut c2 = c1.clone();
    c2.outcome.winner = Some("blue".into());
    recs.push(Record::Result(c1));
    recs.push(Record::Result(c2));
    let l = Ledger::from_records(recs.clone());
    let games = l.games();
    assert_eq!(games.len(), 2);
    assert_eq!((games[0].a.as_str(), games[0].b.as_str(), games[0].score_a), ("a", "b", 0.5));
    assert_eq!(games[1].score_a, 1.0);
    assert_eq!(l.pending(), vec![("e2".to_string(), "p3".to_string(), 1, 2)]);
    assert_eq!(l.rejected.len(), 2, "{:?}", l.rejected);
    // Any order of the same records: the same ledger.
    for s in 0..10 {
        let mut r2 = recs.clone();
        Rng::new(s).shuffle(&mut r2);
        let l2 = Ledger::from_records(r2);
        assert_eq!(l2.games(), games);
        assert_eq!(l2.rejected, l.rejected);
        assert_eq!(l2.results, l.results);
    }
}

#[test]
fn trials_become_games_by_the_median() {
    let ev = sample_event(); // higher is better, margin 5
    let mut recs = vec![Record::Event(ev)];
    for id in ["x", "y", "z"] {
        recs.push(Record::Entrant(Entrant::new(id, id, EntrantKind::OpenAgent)));
    }
    // seed 1: x median 100, y median 103 (draw, inside 5), z median 50.
    for (id, scores) in [("x", [100.0, 0.0, 120.0]), ("y", [103.0, 103.0, 900.0]), ("z", [50.0, 40.0, 60.0])] {
        for (i, s) in scores.iter().enumerate() {
            let mut r = sample_result();
            r.id = format!("{id}-{i}");
            r.seed = 1;
            r.attempt = Some(i as u64 + 1);
            r.seats = vec![Seat::new(id, "solo", *s)];
            recs.push(Record::Result(r));
        }
    }
    let l = Ledger::from_records(recs);
    let g: Vec<_> = l.games().into_iter().map(|g| (g.a, g.b, g.score_a)).collect();
    assert_eq!(g, vec![("x".into(), "y".into(), 0.5), ("x".into(), "z".into(), 1.0), ("y".into(), "z".into(), 1.0)]);
    let s = l.score_stats("y", "e1-uh1h-delivery").unwrap();
    assert_eq!((s.n, s.median), (3, 103.0));
    assert!((s.mean - 368.6666666666667).abs() < 1e-12);
    let (lo, hi) = s.ci95.unwrap();
    assert!(lo < s.mean && s.mean < hi);
    let _ = Value::Null;
}
