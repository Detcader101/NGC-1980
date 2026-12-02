//! The standings are a pure function of the records: rebuilt twice, from a shuffled directory listing, and from the
//! records in a shuffled order, the Markdown and the JSON are the same bytes.

use ngc_ladder::formats::*;
use ngc_ladder::glicko2::Config;
use ngc_ladder::ledger::Ledger;
use ngc_ladder::record::*;
use ngc_ladder::rng::Rng;
use ngc_ladder::standings::build;
use serde_json::Map;

fn records() -> Vec<Record> {
    let mut rng = Rng::new(5);
    let mut recs = Vec::new();
    let kinds = [EntrantKind::Person, EntrantKind::VerifiedAgent, EntrantKind::OpenAgent, EntrantKind::Anchor];
    let ids: Vec<String> = (0..7).map(|i| format!("x{i}")).collect();
    for (i, id) in ids.iter().enumerate() {
        let mut e = Entrant::new(id, id, kinds[i % 4]);
        if e.kind == EntrantKind::Anchor {
            e.pin = Some(Pin { rating: 1500.0 + 100.0 * i as f64, rd: 30.0 });
        }
        recs.push(Record::Entrant(e));
    }
    let ev = Event {
        id: "m".into(),
        name: "m".into(),
        class: "m".into(),
        kind: EventKind::Match,
        rules: "m/1".into(),
        better: Better::Higher,
        draw_margin: 0.0,
        sides: vec!["blue".into(), "red".into()],
        extra: Map::new(),
    };
    let te = Event {
        id: "t".into(),
        name: "t".into(),
        class: "t".into(),
        kind: EventKind::Trial,
        rules: "t/1".into(),
        better: Better::Lower,
        draw_margin: 0.5,
        sides: vec![],
        extra: Map::new(),
    };
    recs.push(Record::Event(ev.clone()));
    recs.push(Record::Event(te.clone()));
    let rr =
        RoundRobin { tournament: "rr".into(), event: "m".into(), entrants: ids.clone(), seeds: vec![1, 2], tseed: 9 };
    for r in 1..=rr.rounds() {
        for p in rr.round(r).unwrap().pairings {
            for leg in 1..=2 {
                let mut x = blank_leg(&ev, "rr", &p, leg, u64::from(r));
                x.outcome.winner = match rng.below(3) {
                    0 => None,
                    1 => Some("blue".into()),
                    _ => Some("red".into()),
                };
                x.seats[0].score = rng.below(20) as f64;
                x.seats[1].delay = Some(Delay {
                    median_ms: 100.0 + rng.below(500) as f64,
                    p95_ms: 900.0,
                    actions_per_min: 60.0,
                    extra: Map::new(),
                });
                x.seats[0].cost =
                    Some(Cost { usd: Some(0.01), tokens_in: Some(10), tokens_out: Some(2), extra: Map::new() });
                recs.push(Record::Result(x));
            }
        }
    }
    let tl = TrialLeague {
        tournament: "tl".into(),
        event: "t".into(),
        entrants: ids,
        seeds: vec![3, 4],
        attempts: 2,
        tseed: 1,
    };
    for s in tl.schedule() {
        let mut x = blank_slot(&te, &tl, &s, 8);
        x.seats[0].score = rng.next_f64() * 100.0;
        recs.push(Record::Result(x));
    }
    recs
}

#[test]
fn the_table_is_a_pure_function_of_the_records() {
    let recs = records();
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("ngc-ladder-standings");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (i, r) in recs.iter().enumerate() {
        std::fs::write(dir.join(format!("{i:04}.json")), r.to_canonical()).unwrap();
    }
    let make = |recs: Vec<Record>| {
        let st = build(&Ledger::from_records(recs), Config::default());
        (st.to_markdown(), canonical(&st.to_json()))
    };
    let (recs_dir, bad) = load_dir(&dir).unwrap();
    assert!(bad.is_empty());
    let a = make(recs_dir.clone());
    let b = make(recs_dir);
    assert_eq!(a, b);
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    for s in 0..5 {
        Rng::new(s).shuffle(&mut files);
        let (r, _) = load_files(&files).unwrap();
        assert_eq!(make(r), a);
    }
    let mut r = recs;
    Rng::new(77).shuffle(&mut r);
    assert_eq!(make(r), a);
    assert!(a.0.contains("## combined: all") && a.0.contains("## t: anchors") && a.0.contains("## m: people"));
    let _ = std::fs::remove_dir_all(&dir);
}
