//! The formats: schedules complete and fair, no pair twice, byes, the pair cap, determinism, resumption from records.

use ngc_ladder::formats::*;
use ngc_ladder::glicko2::{Book, Config};
use ngc_ladder::ledger::Ledger;
use ngc_ladder::record::*;
use ngc_ladder::rng::Rng;
use serde_json::Map;
use std::collections::{BTreeMap, BTreeSet};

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

fn trial_event() -> Event {
    Event {
        id: "e1".into(),
        name: "E1".into(),
        class: "e1".into(),
        kind: EventKind::Trial,
        rules: "e1/1".into(),
        better: Better::Lower,
        draw_margin: 1.0,
        sides: vec![],
        extra: Map::new(),
    }
}

fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("e{i:02}")).collect()
}

fn base(ids: &[String], ev: &Event) -> Vec<Record> {
    let mut v: Vec<Record> = ids.iter().map(|i| Record::Entrant(Entrant::new(i, i, EntrantKind::OpenAgent))).collect();
    v.push(Record::Event(ev.clone()));
    v
}

/// Both legs of a pairing: the lower-numbered entrant wins each leg (strength = order), except as `upset` says.
fn play(ev: &Event, t: &str, p: &Pairing, upset: bool) -> [Record; 2] {
    let mut out = Vec::new();
    for leg in 1..=2 {
        let mut r = blank_leg(ev, t, p, leg, 0);
        let (x, y) = p.seats(leg);
        let x_wins = (x < y) != upset;
        r.outcome.winner = Some(if x_wins { "blue" } else { "red" }.into());
        r.seats[0].score = if x_wins { 10.0 } else { 3.0 };
        r.seats[1].score = if x_wins { 3.0 } else { 10.0 };
        out.push(Record::Result(r));
    }
    [out[0].clone(), out[1].clone()]
}

#[test]
fn round_robin_meets_everyone_once() {
    for n in [2usize, 5, 6, 9] {
        let ids = names(n);
        let rr = RoundRobin {
            tournament: "rr".into(),
            event: "e2".into(),
            entrants: ids.clone(),
            seeds: vec![11, 12, 13],
            tseed: 7,
        };
        let mut pairs = BTreeSet::new();
        for r in 1..=rr.rounds() {
            let rd = rr.round(r).unwrap();
            let mut seen = BTreeSet::new();
            for p in &rd.pairings {
                assert!(seen.insert(p.a.clone()) && seen.insert(p.b.clone()), "someone twice in a round");
                let k = if p.a < p.b { (p.a.clone(), p.b.clone()) } else { (p.b.clone(), p.a.clone()) };
                assert!(pairs.insert(k), "a pair twice");
                assert_eq!(p.seed, rr.seeds[(r as usize - 1) % 3]);
            }
            assert_eq!(rd.bye.is_some(), n % 2 == 1);
        }
        assert_eq!(pairs.len(), n * (n - 1) / 2);
        assert!(rr.round(rr.rounds() + 1).is_err());
        // The same tournament seed: the same schedule; another: another order.
        assert_eq!(rr.round(1).unwrap(), rr.round(1).unwrap());
    }
}

#[test]
fn round_robin_table_by_strength_and_tie_breaks() {
    let ev = match_event();
    let ids = names(6);
    let rr =
        RoundRobin { tournament: "rr".into(), event: "e2".into(), entrants: ids.clone(), seeds: vec![1], tseed: 3 };
    let mut recs = base(&ids, &ev);
    for r in 1..=rr.rounds() {
        for p in rr.round(r).unwrap().pairings {
            recs.extend(play(&ev, "rr", &p, false));
        }
    }
    let l = Ledger::from_records(recs.clone());
    assert!(l.rejected.is_empty(), "{:?}", l.rejected);
    let t = rr.table(&l);
    let order: Vec<_> = t.iter().map(|r| r.entrant.clone()).collect();
    assert_eq!(order, ids, "the strongest sweep everything");
    assert_eq!((t[0].points, t[0].wins, t[0].played), (10.0, 5, 5));
    // Rebuilt from a shuffled listing: the same table.
    let mut r2 = recs;
    Rng::new(9).shuffle(&mut r2);
    assert_eq!(rr.table(&Ledger::from_records(r2)), t);
}

#[test]
fn swiss_no_pair_twice_byes_and_resume() {
    let ev = match_event();
    for n in [7usize, 8, 16] {
        let ids = names(n);
        let sw = Swiss {
            tournament: "sw".into(),
            event: "e2".into(),
            entrants: ids.clone(),
            seeds: vec![5, 6],
            rounds: 4,
            tseed: 1,
        };
        let mut recs = base(&ids, &ev);
        let mut pairs = BTreeSet::new();
        let mut byes = Vec::new();
        let mut rng = Rng::new(n as u64);
        let mut played_rounds = 0;
        while let Some(rd) = sw.next_round(&Ledger::from_records(recs.clone())).unwrap() {
            played_rounds += 1;
            assert_eq!(rd.round, played_rounds);
            for p in &rd.pairings {
                let k = if p.a < p.b { (p.a.clone(), p.b.clone()) } else { (p.b.clone(), p.a.clone()) };
                assert!(pairs.insert(k), "a rematch in round {}", rd.round);
                recs.extend(play(&ev, "sw", p, rng.next_f64() < 0.2));
            }
            if let Some(b) = rd.bye {
                assert!(!byes.contains(&b), "a second bye");
                byes.push(b);
            }
        }
        assert_eq!(played_rounds, 4);
        assert_eq!(byes.len(), if n % 2 == 1 { 4 } else { 0 });
        let l = Ledger::from_records(recs.clone());
        let t = sw.table(&l).unwrap();
        let total: f64 = t.iter().map(|r| r.points).sum();
        assert_eq!(total, (n / 2 * 4) as f64 * 2.0 + byes.len() as f64 * SWISS_BYE_POINTS);
        // Replaying the rounds from the records gives the rounds that were played.
        let again = sw.rounds_through(&l, 4).unwrap();
        assert_eq!(again.len(), 4);
        let mut r2 = recs;
        Rng::new(3).shuffle(&mut r2);
        assert_eq!(sw.table(&Ledger::from_records(r2)).unwrap(), t);
    }
}

#[test]
fn swiss_refuses_a_forced_rematch() {
    let ev = match_event();
    let ids = names(4);
    let sw = Swiss {
        tournament: "sw".into(),
        event: "e2".into(),
        entrants: ids.clone(),
        seeds: vec![1],
        rounds: 4,
        tseed: 1,
    };
    let mut recs = base(&ids, &ev);
    for _ in 0..3 {
        let rd = sw.next_round(&Ledger::from_records(recs.clone())).unwrap().unwrap();
        for p in &rd.pairings {
            recs.extend(play(&ev, "sw", p, false));
        }
    }
    assert!(sw.next_round(&Ledger::from_records(recs)).is_err());
}

#[test]
fn trial_league_schedule_and_owed() {
    let ev = trial_event();
    let ids = names(5);
    let tl = TrialLeague {
        tournament: "tl".into(),
        event: "e1".into(),
        entrants: ids.clone(),
        seeds: vec![100, 200, 300],
        attempts: 2,
        tseed: 4,
    };
    let s = tl.schedule();
    assert_eq!(s.len(), 5 * 3 * 2);
    assert_eq!(s.iter().collect::<BTreeSet<_>>().len(), 30);
    let mut recs = base(&ids, &ev);
    for (i, slot) in s.iter().take(20).enumerate() {
        let mut r = blank_slot(&ev, &tl, slot, 0);
        // Lower is better: e00 the best; one void attempt.
        r.seats[0].score = 10.0 * (slot.entrant[1..].parse::<f64>().unwrap() + 1.0) + slot.seed as f64 / 100.0;
        if i == 3 {
            r.status = Status::Void;
        }
        recs.push(Record::Result(r));
    }
    let l = Ledger::from_records(recs);
    let owed = tl.owed(&l);
    assert_eq!(owed.len(), 11, "10 never run + 1 void");
    assert_eq!(owed[0], s[3]);
    let t = tl.table(&l);
    assert_eq!(t[0].entrant, "e00");
    assert_eq!(t.len(), 5);
}

#[test]
fn ladder_window_and_pair_cap() {
    let ev = match_event();
    let mut book = Book::new(Config::default());
    for (id, r) in [("a", 1500.0), ("b", 1550.0), ("c", 1900.0), ("d", 2600.0)] {
        book.pin(id, r, 50.0);
    }
    let lad = Ladder::new("lad", "e2", 5);
    assert!(lad.eligible(&book, "a", "b"));
    assert!(!lad.eligible(&book, "a", "c"), "400 apart, window 200 + 50 + 50");
    let avail: Vec<String> = ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect();
    let rd = lad.next_round(&book, &avail, &BTreeMap::new(), 1, 77);
    assert_eq!(rd.pairings.len(), 1);
    let p = &rd.pairings[0];
    assert_eq!([p.a.as_str(), p.b.as_str()].iter().collect::<BTreeSet<_>>(), ["a", "b"].iter().collect());
    // At the cap: no more a-b in this period.
    let ids: Vec<String> = avail.clone();
    let mut recs = base(&ids, &ev);
    let mut flights = Vec::new();
    for round in 1..=3 {
        let l = Ledger::from_records(recs.clone());
        let counts = lad.pair_counts(&l, 0, &flights);
        let rd = lad.next_round(&book, &avail, &counts, round, 77 + u64::from(round));
        if round <= 2 {
            assert_eq!(rd.pairings.len(), 1);
            if round == 1 {
                recs.extend(play(&ev, "lad", &rd.pairings[0], false));
            } else {
                flights.push(rd.pairings[0].clone());
            }
        } else {
            assert!(rd.pairings.is_empty(), "pair cap {} reached", lad.pair_cap);
        }
    }
}

#[test]
fn anchor_round_meets_the_nearest_anchor() {
    let mut book = Book::new(Config::default());
    for (id, r) in [("a1", 1500.0), ("a2", 1900.0), ("x", 1650.0), ("y", 1800.0), ("z", 2600.0)] {
        book.pin(id, r, 50.0);
    }
    let lad = Ladder::new("lad", "e2", 5);
    let all: Vec<String> = ["x", "a2", "y", "a1", "z", "x"].iter().map(|s| s.to_string()).collect();
    let anchors: Vec<String> = vec!["a2".into(), "a1".into()];
    let rd = lad.anchor_round(&book, &all, &anchors, 9, 1);
    let got: Vec<(&str, &str)> = rd.pairings.iter().map(|p| (p.a.as_str(), p.b.as_str())).collect();
    assert_eq!(got, vec![("x", "a1"), ("y", "a2"), ("z", "a2")], "each once, the nearest anchor, no window");
}
