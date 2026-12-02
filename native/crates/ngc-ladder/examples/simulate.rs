//! Proof by simulated tournaments: entrants with hidden true strengths play each format to its end, many times, from
//! seeds, through the crate's own calls (records -> ledger -> formats / ratings). The numbers decide the defaults.
//!
//! `cargo run -j 2 -p ngc-ladder --example simulate -- [--reps N] [--seed S] [--only A|B|C|D|E] [--write <dir>]`
//!
//! - A: round robin and Swiss (head-to-head, two legs a pairing): order recovered against rounds.
//! - B: trial league: order recovered against seeds and attempts.
//! - C: a new entrant: games until its deviation falls under a bound, and its error then.
//! - D: anchors: the scale's drift over many periods without anchors, with unpinned and with pinned anchors.
//! - E: the standing ladder: the pair cap against order recovered and games played.
//! - `--write <dir>`: one small mixed tournament written as record files (for `--example table`).
//!
//! The truth model (stated, not measured): a leg is won by the first side with probability
//! 1 / (1 + 10^(-(s_x - s_y + 50) / 400)) (50 points for the first side), with 10 % of legs drawn; a trial attempt
//! scores 100 + 10 q + 4 (entrant x seed) - 10 (seed difficulty) + 8 (noise), all standard normal, and 5 % of attempts
//! crash to 0 (higher is better).

use ngc_ladder::formats::*;
use ngc_ladder::glicko2::{Book, Config, Game, Rating, update};
use ngc_ladder::ledger::Ledger;
use ngc_ladder::record::*;
use ngc_ladder::rng::{Rng, mix};
use ngc_ladder::standings;
use serde_json::{Map, json};
use std::collections::BTreeMap;
use std::path::PathBuf;

const SIDE_ADV: f64 = 50.0;
const DRAW: f64 = 0.10;

fn ids(n: usize, p: &str) -> Vec<String> {
    (0..n).map(|i| format!("{p}{i:02}")).collect()
}

fn match_event() -> Event {
    Event {
        id: "e2-command".into(),
        name: "E2: commander against commander".into(),
        class: "e2-command".into(),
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
        id: "e1-delivery".into(),
        name: "E1: UH-1H delivery".into(),
        class: "e1-delivery".into(),
        kind: EventKind::Trial,
        rules: "e1-delivery/1".into(),
        better: Better::Higher,
        draw_margin: 2.0,
        sides: vec![],
        extra: Map::new(),
    }
}

/// The first side's result: Some(true) won, Some(false) lost, None drawn.
fn leg(rng: &mut Rng, sx: f64, sy: f64) -> Option<bool> {
    let p = 1.0 / (1.0 + 10f64.powf(-(sx - sy + SIDE_ADV) / 400.0));
    let u = rng.next_f64();
    if u < DRAW { None } else { Some(rng.next_f64() < p) }
}

fn play_pairing(
    rng: &mut Rng,
    ev: &Event,
    t: &str,
    p: &Pairing,
    period: u64,
    st: &BTreeMap<String, f64>,
) -> Vec<Record> {
    let mut out = Vec::new();
    for l in 1..=2 {
        let mut r = blank_leg(ev, t, p, l, period);
        let (x, y) = p.seats(l);
        let res = leg(rng, st[x], st[y]);
        r.outcome.winner = res.map(|w| if w { "blue".to_string() } else { "red".to_string() });
        r.outcome.reason = if res.is_some() { "zones held" } else { "time" }.into();
        r.seats[0].score = match res {
            Some(true) => 10.0,
            Some(false) => 3.0,
            None => 6.0,
        };
        r.seats[1].score = 13.0 - r.seats[0].score - if res.is_none() { 1.0 } else { 0.0 };
        r.length_s = 1800.0;
        out.push(Record::Result(r));
    }
    out
}

fn base(ids: &[String], evs: &[Event]) -> Vec<Record> {
    let mut v: Vec<Record> = ids.iter().map(|i| Record::Entrant(Entrant::new(i, i, EntrantKind::OpenAgent))).collect();
    v.extend(evs.iter().cloned().map(Record::Event));
    v
}

/// Spearman's rank correlation between an order (best first) and the true strengths.
fn spearman(order: &[String], st: &BTreeMap<String, f64>) -> f64 {
    let mut truth: Vec<&String> = st.keys().collect();
    truth.sort_by(|a, b| st[*b].total_cmp(&st[*a]));
    let n = truth.len() as f64;
    let mut d2 = 0.0;
    for (i, e) in order.iter().enumerate() {
        let j = truth.iter().position(|t| *t == e).unwrap();
        d2 += ((i as f64) - (j as f64)).powi(2);
    }
    1.0 - 6.0 * d2 / (n * (n * n - 1.0))
}

fn best(st: &BTreeMap<String, f64>) -> String {
    st.iter().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0.clone()
}

fn rating_order(book: &Book, ids: &[String]) -> Vec<String> {
    let mut v = ids.to_vec();
    v.sort_by(|a, b| book.rating(b).r.total_cmp(&book.rating(a).r).then(a.cmp(b)));
    v
}

#[derive(Default, Clone)]
struct Acc {
    rho: f64,
    top: f64,
    n: f64,
}

impl Acc {
    fn add(&mut self, rho: f64, top: bool) {
        self.rho += rho;
        self.top += if top { 1.0 } else { 0.0 };
        self.n += 1.0;
    }
    fn show(&self) -> String {
        format!("{:.3} | {:.0} %", self.rho / self.n, 100.0 * self.top / self.n)
    }
}

fn strengths(rng: &mut Rng, ids: &[String], sd: f64) -> BTreeMap<String, f64> {
    ids.iter().map(|i| (i.clone(), 1500.0 + sd * rng.normal())).collect()
}

// ---------------------------------------------------------------------------------------------------------------

fn exp_a(reps: u32, seed: u64) {
    let n = 16;
    let swiss_rounds = 9u32;
    let ev = match_event();
    let who = ids(n, "p");
    let mut rr_tab: BTreeMap<u32, Acc> = BTreeMap::new();
    let mut rr_rat: BTreeMap<u32, Acc> = BTreeMap::new();
    let mut sw_tab: BTreeMap<u32, Acc> = BTreeMap::new();
    let mut sw_rat: BTreeMap<u32, Acc> = BTreeMap::new();
    let cfg = Config::default();
    for rep in 0..reps {
        let mut rng = Rng::new(mix(seed, u64::from(rep)));
        let st = strengths(&mut rng, &who, 200.0);
        let top = best(&st);
        // Round robin.
        let rr = RoundRobin {
            tournament: "rr".into(),
            event: ev.id.clone(),
            entrants: who.clone(),
            seeds: (1..=15).collect(),
            tseed: rng.next_u64(),
        };
        let mut recs = base(&who, std::slice::from_ref(&ev));
        for r in 1..=rr.rounds() {
            for p in rr.round(r).unwrap().pairings {
                recs.extend(play_pairing(&mut rng, &ev, "rr", &p, u64::from(r), &st));
            }
            if [3, 5, 7, 9, 11, 15].contains(&r) {
                let l = Ledger::from_records(recs.clone());
                let t: Vec<String> = rr.table(&l).into_iter().map(|r| r.entrant).collect();
                rr_tab.entry(r).or_default().add(spearman(&t, &st), t[0] == top);
                let ro = rating_order(&standings::rate(&l, cfg).combined, &who);
                rr_rat.entry(r).or_default().add(spearman(&ro, &st), ro[0] == top);
            }
        }
        // Swiss, seeded in a random order (no ratings before the first tournament).
        let mut seeding = who.clone();
        rng.shuffle(&mut seeding);
        let sw = Swiss {
            tournament: "sw".into(),
            event: ev.id.clone(),
            entrants: seeding,
            seeds: (1..=swiss_rounds as u64).collect(),
            rounds: swiss_rounds,
            tseed: rng.next_u64(),
        };
        let mut recs = base(&who, std::slice::from_ref(&ev));
        loop {
            let l = Ledger::from_records(recs.clone());
            let Some(rd) = sw.next_round(&l).unwrap() else { break };
            for p in &rd.pairings {
                recs.extend(play_pairing(&mut rng, &ev, "sw", p, u64::from(rd.round), &st));
            }
            if rd.round >= 3 {
                let l = Ledger::from_records(recs.clone());
                let t: Vec<String> = sw.table(&l).unwrap().into_iter().map(|r| r.entrant).collect();
                sw_tab.entry(rd.round).or_default().add(spearman(&t, &st), t[0] == top);
                let ro = rating_order(&standings::rate(&l, cfg).combined, &who);
                sw_rat.entry(rd.round).or_default().add(spearman(&ro, &st), ro[0] == top);
            }
        }
    }
    println!(
        "\n### A. Head-to-head: {n} entrants (true strength 1500 + 200 N(0,1)), two legs a pairing, {reps} tournaments\n"
    );
    println!(
        "| Format | Rounds (pairings each) | Table: Spearman | Table: true best 1st | Glicko-2: Spearman | Glicko-2: true best 1st |"
    );
    println!("|---|---|---|---|---|---|");
    for (r, a) in &rr_tab {
        println!("| round robin | {r} | {} | {} |", a.show(), rr_rat[r].show());
    }
    for (r, a) in &sw_tab {
        println!("| Swiss | {r} | {} | {} |", a.show(), sw_rat[r].show());
    }
}

// ---------------------------------------------------------------------------------------------------------------

fn exp_b(reps: u32, seed: u64) {
    let n = 12;
    let ev = trial_event();
    let who = ids(n, "t");
    let grid_seeds = [1usize, 2, 4, 8, 12];
    let grid_att = [1u32, 3, 5];
    let mut tab: BTreeMap<(usize, u32), Acc> = BTreeMap::new();
    let mut rat: BTreeMap<(usize, u32), Acc> = BTreeMap::new();
    let mut mean_ord: BTreeMap<(usize, u32), Acc> = BTreeMap::new();
    let mut rd_sum: BTreeMap<(usize, u32), f64> = BTreeMap::new();
    let cfg = Config::default();
    for rep in 0..reps {
        let mut rng = Rng::new(mix(seed ^ 0xB, u64::from(rep)));
        let q: BTreeMap<String, f64> = who.iter().map(|i| (i.clone(), rng.normal())).collect();
        let st: BTreeMap<String, f64> = q.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let top = best(&st);
        let seeds: Vec<u64> = (1..=12).collect();
        let diff: Vec<f64> = seeds.iter().map(|_| rng.normal()).collect();
        let league = TrialLeague {
            tournament: "tl".into(),
            event: ev.id.clone(),
            entrants: who.clone(),
            seeds: seeds.clone(),
            attempts: 5,
            tseed: rng.next_u64(),
        };
        let mut all = Vec::new();
        let mut inter: BTreeMap<(String, u64), f64> = BTreeMap::new();
        for s in league.schedule() {
            let ix = *inter.entry((s.entrant.clone(), s.seed)).or_insert_with(|| rng.normal());
            let mut r = blank_slot(&ev, &league, &s, 0);
            let crash = rng.next_f64() < 0.05;
            r.seats[0].score = if crash {
                0.0
            } else {
                100.0 + 10.0 * q[&s.entrant] + 4.0 * ix - 10.0 * diff[s.seed as usize - 1] + 8.0 * rng.normal()
            };
            r.outcome.reason = if crash { "crashed" } else { "landed" }.into();
            all.push(r);
        }
        for &ns in &grid_seeds {
            for &na in &grid_att {
                let mut recs = base(&who, std::slice::from_ref(&ev));
                recs.extend(
                    all.iter()
                        .filter(|r| r.seed <= ns as u64 && r.attempt.unwrap() <= u64::from(na))
                        .cloned()
                        .map(Record::Result),
                );
                let l = Ledger::from_records(recs);
                let sub = TrialLeague { seeds: seeds[..ns].to_vec(), attempts: na, ..league.clone() };
                let t: Vec<String> = sub.table(&l).into_iter().map(|r| r.entrant).collect();
                tab.entry((ns, na)).or_default().add(spearman(&t, &st), t[0] == top);
                let bk = standings::rate(&l, cfg).combined;
                *rd_sum.entry((ns, na)).or_default() += who.iter().map(|w| bk.rating(w).rd).sum::<f64>() / n as f64;
                let ro = rating_order(&bk, &who);
                rat.entry((ns, na)).or_default().add(spearman(&ro, &st), ro[0] == top);
                let mut mo = who.clone();
                let m: BTreeMap<&String, f64> =
                    who.iter().map(|w| (w, l.score_stats(w, &ev.id).unwrap().mean)).collect();
                mo.sort_by(|a, b| m[b].total_cmp(&m[a]));
                mean_ord.entry((ns, na)).or_default().add(spearman(&mo, &st), mo[0] == top);
            }
        }
    }
    println!("\n### B. Trial league: {n} entrants, {reps} leagues (truth model in the example's header)\n");
    println!(
        "| Seeds | Attempts a seed | League table (sum of medians): Spearman | best 1st | Glicko-2 from the seed games: Spearman | best 1st | Mean of all attempts: Spearman | best 1st | Glicko-2 RD after the league (mean) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for (k, a) in &tab {
        println!(
            "| {} | {} | {} | {} | {} | {:.0} |",
            k.0,
            k.1,
            a.show(),
            rat[k].show(),
            mean_ord[k].show(),
            rd_sum[k] / f64::from(reps)
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * p).round() as usize]
}

fn exp_c(reps: u32, seed: u64) {
    let cfg = Config::default();
    let bounds = [200.0, 150.0, 110.0, 90.0, 70.0];
    println!(
        "\n### C. A new entrant against a settled pool (40 entrants, RD 60): games (two-leg pairings) until RD <= bound\n"
    );
    println!(
        "| Games a period | RD bound | Games: median | Games: 90th pct | abs(rating - truth) then: median | 90th pct |"
    );
    println!("|---|---|---|---|---|---|");
    for per in [1u32, 4, 10] {
        let mut games_at: Vec<Vec<f64>> = vec![Vec::new(); bounds.len()];
        let mut err_at: Vec<Vec<f64>> = vec![Vec::new(); bounds.len()];
        for rep in 0..reps {
            let mut rng = Rng::new(mix(seed ^ 0xC, u64::from(rep) * 31 + u64::from(per)));
            let pool: Vec<(f64, Rating)> = (0..40)
                .map(|_| {
                    let s = 1500.0 + 200.0 * rng.normal();
                    (s, Rating { r: s + 25.0 * rng.normal(), rd: 60.0, vol: 0.06 })
                })
                .collect();
            let truth = 1500.0 + 250.0 * rng.normal();
            let mut me = cfg.initial;
            let mut played = 0u32;
            let mut hit = vec![false; bounds.len()];
            while played < 200 && hit.iter().any(|h| !h) {
                let mut gs = Vec::new();
                for _ in 0..per {
                    // The five nearest in rating; one at random (a ladder's choice).
                    let mut near: Vec<&(f64, Rating)> = pool.iter().collect();
                    near.sort_by(|a, b| (a.1.r - me.r).abs().total_cmp(&(b.1.r - me.r).abs()));
                    let o = near[rng.below(5) as usize];
                    let mut pts = 0.0;
                    for side in [SIDE_ADV, -SIDE_ADV] {
                        let p = 1.0 / (1.0 + 10f64.powf(-(truth - o.0 + side) / 400.0));
                        pts += if rng.next_f64() < DRAW {
                            0.5
                        } else if rng.next_f64() < p {
                            1.0
                        } else {
                            0.0
                        };
                    }
                    gs.push((o.1, pts / 2.0));
                }
                me = update(&cfg, me, &gs);
                played += per;
                for (k, b) in bounds.iter().enumerate() {
                    if !hit[k] && me.rd <= *b {
                        hit[k] = true;
                        games_at[k].push(f64::from(played));
                        err_at[k].push((me.r - truth).abs());
                    }
                }
            }
        }
        for (k, b) in bounds.iter().enumerate() {
            let n = games_at[k].len();
            println!(
                "| {per} | {b} | {:.0} | {:.0} | {:.0} | {:.0} |{}",
                pct(&mut games_at[k], 0.5),
                pct(&mut games_at[k], 0.9),
                pct(&mut err_at[k], 0.5),
                pct(&mut err_at[k], 0.9),
                if n < reps as usize { format!(" ({n} of {reps} reached it in 200 games)") } else { String::new() }
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------

/// One ladder period: `rounds` rounds of pairings among all present, each pairing two legs (one rated game). With
/// `anchor_round`, first every non-anchor plays the anchor nearest its rating once (a scripted anchor can play any
/// number of sessions at once). Returns (games, anchor games, pair counts).
fn ladder_period(
    rng: &mut Rng,
    lad: &Ladder,
    book: &mut Book,
    present: &[String],
    st: &BTreeMap<String, f64>,
    period: u64,
    rounds: u32,
    anchor_round: bool,
) -> (u64, u64, BTreeMap<(String, String), u32>) {
    let mut counts: BTreeMap<(String, String), u32> = BTreeMap::new();
    let mut games = Vec::new();
    let two_legs = |rng: &mut Rng, p: &Pairing| {
        let mut pts = 0.0;
        for l in 1..=2 {
            let (x, y) = p.seats(l);
            let res = leg(rng, st[x], st[y]);
            let a_won = if x == p.a { res } else { res.map(|w| !w) };
            pts += match a_won {
                Some(true) => 1.0,
                Some(false) => 0.0,
                None => 0.5,
            };
        }
        Game {
            class: "c".into(),
            event: "e".into(),
            period,
            a: p.a.clone(),
            b: p.b.clone(),
            score_a: pts / 2.0,
            key: p.id.clone(),
        }
    };
    if anchor_round {
        let anchors: Vec<String> = present.iter().filter(|i| i.starts_with("anchor")).cloned().collect();
        for p in lad.anchor_round(book, present, &anchors, (period * 100) as u32 + 99, 0).pairings {
            games.push(two_legs(rng, &p));
        }
    }
    for r in 0..rounds {
        let rd = lad.next_round(book, present, &counts, (period * 100) as u32 + r, rng.next_u64());
        for p in rd.pairings {
            let k = if p.a < p.b { (p.a.clone(), p.b.clone()) } else { (p.b.clone(), p.a.clone()) };
            *counts.entry(k).or_default() += 1;
            games.push(two_legs(rng, &p));
        }
    }
    let n = games.len() as u64;
    let na = games.iter().filter(|g| g.a.starts_with("anchor") || g.b.starts_with("anchor")).count() as u64;
    book.rate_period(period, &games.iter().collect::<Vec<_>>());
    (n, na, counts)
}

fn exp_d(reps: u32, seed: u64, improve: f64) {
    let base_cfg = Config::default();
    let checkpoints = [10u64, 25, 50, 100];
    let anchors = [("anchor-1500", 1500.0), ("anchor-1800", 1800.0), ("anchor-2100", 2100.0), ("anchor-2400", 2400.0)];
    println!(
        "\n### D. Anchors and the scale's drift: 30 entrants, 6 ladder rounds a period, the field's truth rising\n"
    );
    println!(
        "Every entrant improves by {improve} points a period; each period one leaves and one joins at truth 1500 + 4 t +"
    );
    println!("200 N(0,1) (newer entrants are stronger), entering at 1500 +- 350. Offset = mean(rating - truth) of the");
    println!("entrants present with RD under 110 ({reps} runs; +- the spread between runs, one SD).\n");
    println!(
        "| Case | Offset at period 10 | 25 | 50 | 100 | Anchors' own rating - truth at 100 (mean) | Games with an anchor |"
    );
    println!("|---|---|---|---|---|---|---|");
    for case in [
        "no anchors",
        "anchors, rated like everyone",
        "anchors pinned at their truth",
        "anchors pinned, an anchor round a period",
        "anchors pinned, an anchor round, newcomers entering at the median",
    ] {
        let mut share: Vec<f64> = Vec::new();
        let mut off: BTreeMap<u64, Vec<f64>> = BTreeMap::new();
        let mut anchor_off = Vec::new();
        for rep in 0..reps {
            let mut rng = Rng::new(mix(seed ^ 0xD, u64::from(rep)));
            let cfg = Config { enter_at_median: case.contains("median"), ..base_cfg };
            let mut book = Book::new(cfg);
            let mut st: BTreeMap<String, f64> = BTreeMap::new();
            let mut present: Vec<String> = Vec::new();
            let mut next_id = 0;
            for _ in 0..30 {
                let id = format!("m{next_id:04}");
                next_id += 1;
                st.insert(id.clone(), 1500.0 + 200.0 * rng.normal());
                present.push(id);
            }
            if case != "no anchors" {
                for (a, s) in anchors {
                    st.insert(a.into(), s);
                    present.push(a.into());
                    if case.contains("pinned") {
                        book.pin(a, s, 30.0);
                    }
                }
            }
            let lad = Ladder::new("lad", "e", rng.next_u64());
            for t in 1..=100u64 {
                let (n, na, _) = ladder_period(&mut rng, &lad, &mut book, &present, &st, t, 6, case.contains("round"));
                share.push(na as f64 / n as f64);
                if checkpoints.contains(&t) {
                    let mut s = 0.0;
                    let mut k = 0.0;
                    for id in present.iter().filter(|i| !i.starts_with("anchor")) {
                        let r = book.rating(id);
                        if r.rd < 110.0 {
                            s += r.r - st[id];
                            k += 1.0;
                        }
                    }
                    off.entry(t).or_default().push(s / k);
                    if t == 100 && case != "no anchors" {
                        let m: f64 = anchors.iter().map(|(a, s)| book.rating(a).r - s).sum::<f64>() / 4.0;
                        anchor_off.push(m);
                    }
                }
                // Improve, turn over.
                for id in &present {
                    if !id.starts_with("anchor") {
                        *st.get_mut(id).unwrap() += improve;
                    }
                }
                let movers: Vec<usize> =
                    present.iter().enumerate().filter(|(_, i)| !i.starts_with("anchor")).map(|(k, _)| k).collect();
                let out = movers[rng.below(movers.len() as u64) as usize];
                present.remove(out);
                let id = format!("m{next_id:04}");
                next_id += 1;
                st.insert(id.clone(), 1500.0 + 4.0 * t as f64 + 200.0 * rng.normal());
                present.push(id);
            }
        }
        let ms = |v: &Vec<f64>| {
            let m = v.iter().sum::<f64>() / v.len() as f64;
            let sd = (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (v.len() as f64 - 1.0).max(1.0)).sqrt();
            format!("{m:+.0} +- {sd:.0}")
        };
        println!(
            "| {case} | {} | {} | {} | {} | {} | {:.0} % |",
            ms(&off[&10]),
            ms(&off[&25]),
            ms(&off[&50]),
            ms(&off[&100]),
            if anchor_off.is_empty() { "-".into() } else { ms(&anchor_off) },
            100.0 * share.iter().sum::<f64>() / share.len() as f64
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------

fn exp_e(reps: u32, seed: u64) {
    let cfg = Config::default();
    println!("\n### E. The standing ladder's pair cap: 16 entrants, 10 periods of 6 rounds, {reps} runs\n");
    println!(
        "| Pair cap a period | Spearman at the end | True best 1st | Rated games an entrant a period | Share of games against the same opponent as an earlier game that period |"
    );
    println!("|---|---|---|---|---|");
    for cap in [1u32, 2, 3, 6] {
        let mut acc = Acc::default();
        let mut games = 0.0;
        let mut repeats = 0.0;
        let mut total = 0.0;
        for rep in 0..reps {
            let mut rng = Rng::new(mix(seed ^ 0xE, u64::from(rep)));
            let who = ids(16, "l");
            let st = strengths(&mut rng, &who, 200.0);
            let mut book = Book::new(cfg);
            let mut lad = Ladder::new("lad", "e", rng.next_u64());
            lad.pair_cap = cap;
            for t in 1..=10 {
                let (n, _, counts) = ladder_period(&mut rng, &lad, &mut book, &who, &st, t, 6, false);
                games += 2.0 * n as f64 / 16.0;
                total += n as f64;
                repeats += counts.values().map(|c| f64::from(c.saturating_sub(1))).sum::<f64>();
            }
            let ro = rating_order(&book, &who);
            acc.add(spearman(&ro, &st), ro[0] == best(&st));
        }
        println!(
            "| {} | {} | {:.1} | {:.0} % |",
            if cap >= 6 { "none (6 = every round)".to_string() } else { cap.to_string() },
            acc.show(),
            games / (reps as f64 * 10.0),
            100.0 * repeats / total
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------

fn write_demo(dir: &PathBuf, seed: u64) {
    std::fs::create_dir_all(dir).unwrap();
    let mut rng = Rng::new(seed);
    let mut recs: Vec<Record> = Vec::new();
    let mut st: BTreeMap<String, f64> = BTreeMap::new();
    let people = [("jay", "Jay"), ("kim", "Kim")];
    let verified = [
        ("haiku-5-5-h1", "claude-haiku-5-5", 1620.0),
        ("small-a-h1", "small-model-a", 1450.0),
        ("small-b-h1", "small-model-b", 1380.0),
    ];
    let open = [("open-pid-2", "own harness: PID autopilot"), ("open-llm-1", "own harness: LLM + inner loop")];
    for (id, name) in people {
        recs.push(Record::Entrant(Entrant::new(id, name, EntrantKind::Person)));
        st.insert(id.into(), 1500.0 + 150.0 * rng.normal());
    }
    for (id, model, s) in verified {
        let mut e = Entrant::new(id, model, EntrantKind::VerifiedAgent);
        e.declares.model = Some(model.into());
        e.declares.model_version = Some("2026-10".into());
        e.declares.harness = Some("ngc-arena-harness".into());
        e.declares.harness_version = Some("1.0.0".into());
        e.declares.settings.insert("decisions_per_s".into(), json!(2));
        recs.push(Record::Entrant(e));
        st.insert(id.into(), s);
    }
    for (id, h) in open {
        let mut e = Entrant::new(id, id, EntrantKind::OpenAgent);
        e.declares.harness = Some(h.into());
        recs.push(Record::Entrant(e));
        st.insert(id.into(), 1500.0 + 150.0 * rng.normal());
    }
    for (id, s) in [("anchor-balanced", 1500.0), ("anchor-default", 1700.0)] {
        let mut e = Entrant::new(id, id, EntrantKind::Anchor);
        e.declares.harness =
            Some(format!("war commander doctrine {}", id.trim_start_matches("anchor-").to_uppercase()));
        e.pin = Some(Pin { rating: s, rd: 30.0 });
        recs.push(Record::Entrant(e));
        st.insert(id.into(), s);
    }
    let te = trial_event();
    let me = match_event();
    recs.push(Record::Event(te.clone()));
    recs.push(Record::Event(me.clone()));
    let who: Vec<String> = st.keys().cloned().collect();
    let agent = |id: &str| verified.iter().any(|v| v.0 == id) || open.iter().any(|o| o.0 == id);
    let profile = |rng: &mut Rng, id: &str, seat: &mut Seat| {
        let person = people.iter().any(|p| p.0 == id);
        let (m, apm) = if person {
            (260.0, 70.0)
        } else if id.starts_with("anchor") {
            (2.8, 360.0)
        } else {
            (650.0, 85.0)
        };
        let med = m * (1.0 + 0.1 * rng.normal()).abs();
        seat.delay = Some(Delay {
            median_ms: med.round(),
            p95_ms: (med * 2.1).round(),
            actions_per_min: apm,
            extra: Map::new(),
        });
        if verified.iter().any(|v| v.0 == id) {
            seat.cost = Some(Cost {
                usd: Some(((0.012 + 0.003 * rng.next_f64()) * 10000.0).round() / 10000.0),
                tokens_in: Some(48000 + rng.below(8000)),
                tokens_out: Some(3500 + rng.below(800)),
                extra: Map::new(),
            });
        }
    };
    // The trial league (agents and people; not the anchors of E2): 4 seeds x 3 attempts, period 1.
    let tl_who: Vec<String> = who.iter().filter(|w| !w.starts_with("anchor")).cloned().collect();
    let league = TrialLeague {
        tournament: "demo-league".into(),
        event: te.id.clone(),
        entrants: tl_who,
        seeds: vec![4, 7, 13, 42],
        attempts: 3,
        tseed: 11,
    };
    for s in league.schedule() {
        let mut r = blank_slot(&te, &league, &s, 1);
        r.build = "5f67ea02".into();
        let crash = rng.next_f64() < 0.05;
        let sc = if crash { 0.0 } else { (100.0 + (st[&s.entrant] - 1500.0) / 15.0 + 8.0 * rng.normal()).round() };
        r.seats[0].score = sc;
        r.seats[0].parts.insert("delivered".into(), if crash { 0.0 } else { 120.0 });
        r.seats[0].parts.insert("time".into(), sc - if crash { 0.0 } else { 120.0 });
        profile(&mut rng, &s.entrant, &mut r.seats[0]);
        r.outcome.reason = if crash { "crashed" } else { "landed on the pad" }.into();
        r.length_s = (240.0 + 30.0 * rng.normal()).round();
        r.digest = format!("{:016x}", rng.next_u64());
        r.replay = Some(format!("replays/{}.ngcrep", r.id.replace('/', "_")));
        if agent(&s.entrant) && s.seed == 42 && s.attempt == 3 && s.entrant == "open-llm-1" {
            r.status = Status::Void;
            r.outcome.reason = "the agent never connected".into();
        }
        recs.push(Record::Result(r));
    }
    // A Swiss of 4 rounds on E2 among all nine (odd: a bye a round), periods 2-5.
    let sw = Swiss {
        tournament: "demo-swiss".into(),
        event: me.id.clone(),
        entrants: who.clone(),
        seeds: vec![101, 102, 103, 104],
        rounds: 4,
        tseed: 12,
    };
    loop {
        let l = Ledger::from_records(recs.clone());
        let Some(rd) = sw.next_round(&l).unwrap() else { break };
        for p in &rd.pairings {
            for mut r in play_pairing(&mut rng, &me, "demo-swiss", p, 1 + u64::from(rd.round), &st) {
                if let Record::Result(x) = &mut r {
                    x.build = "5f67ea02".into();
                    x.digest = format!("{:016x}", rng.next_u64());
                    for s in x.seats.iter_mut() {
                        let id = s.entrant.clone();
                        profile(&mut rng, &id, s);
                    }
                }
                recs.push(r);
            }
        }
    }
    // One leg of a pairing still being played (pending) and one record of an old rules version (rejected).
    let p = Pairing::new("demo-swiss", 5, 105, "jay", "haiku-5-5-h1");
    let mut r = blank_leg(&me, "demo-swiss", &p, 1, 6);
    r.outcome.winner = Some("red".into());
    r.digest = "0".into();
    recs.push(Record::Result(r.clone()));
    r.id = "demo-old-rules".into();
    r.pairing = None;
    r.leg = None;
    r.legs = None;
    r.rules = "e2/0".into();
    recs.push(Record::Result(r));
    for rec in &recs {
        let name = rec.id().replace(['/', '~'], "_");
        let kind = match rec {
            Record::Entrant(_) => "entrant",
            Record::Event(_) => "event",
            Record::Result(_) => "result",
        };
        std::fs::write(dir.join(format!("{kind}-{name}.json")), rec.to_canonical()).unwrap();
    }
    eprintln!("wrote {} records to {}", recs.len(), dir.display());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut reps = 200u32;
    let mut seed = 20261123u64;
    let mut only: Option<String> = None;
    let mut write: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        let v = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--reps" => reps = v.parse().expect("--reps N"),
            "--seed" => seed = v.parse().expect("--seed S"),
            "--only" => only = Some(v),
            "--write" => write = Some(PathBuf::from(v)),
            a => panic!("unknown argument {a}"),
        }
        i += 2;
    }
    if let Some(d) = write {
        write_demo(&d, seed);
        return;
    }
    let run = |k: &str| only.as_deref().is_none_or(|o| o.contains(k));
    println!("Simulated tournaments, seed {seed}, {reps} repetitions an experiment (C: {} new entrants).", reps * 5);
    if run("A") {
        exp_a(reps, seed);
    }
    if run("B") {
        exp_b(reps, seed);
    }
    if run("C") {
        exp_c(reps * 5, seed);
    }
    if run("D") {
        exp_d((reps / 4).max(2), seed, 0.0);
        exp_d((reps / 4).max(2), seed, 3.0);
    }
    if run("E") {
        exp_e(reps, seed);
    }
}
