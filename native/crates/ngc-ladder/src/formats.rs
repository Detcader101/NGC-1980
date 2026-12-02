//! Formats and pairings: each a function from a tournament's state (its configuration and the ledger) to the next
//! round, deterministic from the tournament's seed. A runner calls them, starts the sessions, writes the records, and
//! calls them again; nothing here remembers anything between calls, so a tournament can be resumed from its records.
//!
//! **Head-to-head formats play every pairing as two legs on one seed with the sides swapped** (ARENA.md: "the two sides
//! of a war are not the same"). A pair's points are the sum over its legs (a leg: 1 won, 0.5 drawn, 0 lost), so 0 to 2.
//!
//! Pairing ids are `"{tournament}/r{round}/{a}~{b}"`; a leg's record id is the pairing's id with `"/l{leg}"`; a trial
//! slot's record id is `"{tournament}/{entrant}/s{seed}/a{attempt}"`. The pairing id is what joins a result to its round.

use crate::glicko2::Book;
use crate::ledger::{Ledger, median};
use crate::record::{Better, Event, EventKind, Outcome, ResultRecord, Seat, Status};
use crate::rng::{Rng, hash_str, mix};
use serde_json::Map;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatError(pub String);

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FormatError {}

/// Two entrants to meet in two legs on one seed. Leg 1: `a` on the event's first side, `b` on the second; leg 2 swapped.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pairing {
    pub id: String,
    pub round: u32,
    pub seed: u64,
    pub a: String,
    pub b: String,
}

impl Pairing {
    pub fn new(tournament: &str, round: u32, seed: u64, a: &str, b: &str) -> Pairing {
        Pairing { id: format!("{tournament}/r{round}/{a}~{b}"), round, seed, a: a.into(), b: b.into() }
    }

    /// (on the first side, on the second side) for leg 1 or 2.
    pub fn seats(&self, leg: u64) -> (&str, &str) {
        if leg == 1 { (&self.a, &self.b) } else { (&self.b, &self.a) }
    }

    pub fn record_id(&self, leg: u64) -> String {
        format!("{}/l{leg}", self.id)
    }
}

/// The record a runner fills for one leg of a pairing: the ids, seed, sides and seats set; the scores 0, no winner, the
/// build, digest and length to be written by the session.
pub fn blank_leg(event: &Event, tournament: &str, p: &Pairing, leg: u64, period: u64) -> ResultRecord {
    let (x, y) = p.seats(leg);
    ResultRecord {
        id: p.record_id(leg),
        event: event.id.clone(),
        rules: event.rules.clone(),
        seed: p.seed,
        build: "-".into(),
        period,
        tournament: Some(tournament.into()),
        pairing: Some(p.id.clone()),
        leg: Some(leg),
        legs: Some(2),
        attempt: None,
        status: Status::Complete,
        seats: vec![Seat::new(x, &event.sides[0], 0.0), Seat::new(y, &event.sides[1], 0.0)],
        outcome: Outcome { winner: None, reason: String::new(), extra: Map::new() },
        length_s: 0.0,
        digest: "-".into(),
        replay: None,
        extra: Map::new(),
    }
}

/// The record a runner fills for one trial slot (as [`blank_leg`]).
pub fn blank_slot(event: &Event, league: &TrialLeague, s: &Slot, period: u64) -> ResultRecord {
    ResultRecord {
        id: league.record_id(s),
        event: event.id.clone(),
        rules: event.rules.clone(),
        seed: s.seed,
        build: "-".into(),
        period,
        tournament: Some(league.tournament.clone()),
        pairing: None,
        leg: None,
        legs: None,
        attempt: Some(u64::from(s.attempt)),
        status: Status::Complete,
        seats: vec![Seat::new(&s.entrant, "solo", 0.0)],
        outcome: Outcome { winner: None, reason: String::new(), extra: Map::new() },
        length_s: 0.0,
        digest: "-".into(),
        replay: None,
        extra: Map::new(),
    }
}

/// One round's work: the pairings and who sits out (a Swiss bye, or the odd one in a round robin).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Round {
    pub round: u32,
    pub pairings: Vec<Pairing>,
    pub bye: Option<String>,
}

/// A finished pairing (both legs complete) of one tournament: `a`'s points (0 to 2) and score margin over the legs.
#[derive(Clone, Debug, PartialEq)]
pub struct PairResult {
    pub pairing: String,
    pub a: String,
    pub b: String,
    pub points_a: f64,
    /// Sum over the legs of (a's score - b's score), with the event's direction (positive: a better).
    pub margin_a: f64,
}

/// Every finished two-leg pairing of `tournament` in `event`, sorted by pairing id.
pub fn pair_results(ledger: &Ledger, event: &str, tournament: &str) -> Vec<PairResult> {
    let Some(ev) = ledger.events.get(event) else { return Vec::new() };
    let mut by: BTreeMap<&str, Vec<&ResultRecord>> = BTreeMap::new();
    for r in ledger.complete() {
        if r.event == event && r.tournament.as_deref() == Some(tournament) {
            if let Some(p) = &r.pairing {
                by.entry(p).or_default().push(r);
            }
        }
    }
    let mut out = Vec::new();
    for (p, legs) in by {
        let n = legs[0].legs.unwrap_or(1);
        if legs.len() as u64 != n || legs[0].seats.len() != 2 {
            continue;
        }
        // a = the entrant on the first side in leg 1 (or the lower id when leg 1 is missing: it cannot be, all are in).
        let l1 = legs.iter().find(|r| r.leg == Some(1)).unwrap_or(&legs[0]);
        let first = ev.sides.first().map(String::as_str).unwrap_or("");
        let a = l1.seats.iter().find(|s| s.side == first).unwrap_or(&l1.seats[0]).entrant.clone();
        let b = l1.seats.iter().find(|s| s.entrant != a).unwrap().entrant.clone();
        let mut points = 0.0;
        let mut margin = 0.0;
        for r in &legs {
            let sa = r.seat(&a).unwrap();
            let sb = r.seat(&b).unwrap();
            points += match &r.outcome.winner {
                Some(w) if *w == sa.side => 1.0,
                Some(w) if *w == sb.side => 0.0,
                _ => 0.5,
            };
            margin += match ev.better {
                Better::Higher => sa.score - sb.score,
                Better::Lower => sb.score - sa.score,
            };
        }
        out.push(PairResult { pairing: p.to_string(), a, b, points_a: points, margin_a: margin });
    }
    out
}

/// A lot for the last tie-break: a fixed number per (tournament seed, entrant).
pub fn lot(tseed: u64, entrant: &str) -> u64 {
    mix(tseed, hash_str(entrant))
}

/// One row of a tournament's own table (points and tie-breaks; the rating list is the standings module's).
#[derive(Clone, Debug, PartialEq)]
pub struct TableRow {
    pub rank: u32,
    pub entrant: String,
    pub played: u32,
    pub points: f64,
    /// The tie-breaks in the order applied (named in [`RoundRobin::TIE_BREAKS`] / [`Swiss::TIE_BREAKS`]).
    pub tie_breaks: Vec<f64>,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
}

struct Tally {
    played: u32,
    points: f64,
    wins: u32,
    draws: u32,
    losses: u32,
    margin: f64,
    /// (opponent, my points against it)
    vs: Vec<(String, f64)>,
}

fn tally(entrants: &[String], results: &[PairResult], byes: &BTreeMap<String, u32>) -> BTreeMap<String, Tally> {
    let mut t: BTreeMap<String, Tally> = entrants
        .iter()
        .map(|e| {
            let b = f64::from(byes.get(e).copied().unwrap_or(0));
            (
                e.clone(),
                Tally {
                    played: 0,
                    points: b * SWISS_BYE_POINTS,
                    wins: 0,
                    draws: 0,
                    losses: 0,
                    margin: 0.0,
                    vs: vec![],
                },
            )
        })
        .collect();
    for r in results {
        for (me, op, p, m) in [(&r.a, &r.b, r.points_a, r.margin_a), (&r.b, &r.a, 2.0 - r.points_a, -r.margin_a)] {
            if let Some(x) = t.get_mut(me) {
                x.played += 1;
                x.points += p;
                x.margin += m;
                if p > 1.0 {
                    x.wins += 1;
                } else if p < 1.0 {
                    x.losses += 1;
                } else {
                    x.draws += 1;
                }
                x.vs.push((op.clone(), p));
            }
        }
    }
    t
}

fn rank_rows(mut rows: Vec<(TableRow, u64)>) -> Vec<TableRow> {
    rows.sort_by(|(x, lx), (y, ly)| {
        y.points.total_cmp(&x.points).then_with(|| {
            for (a, b) in x.tie_breaks.iter().zip(&y.tie_breaks) {
                let c = b.total_cmp(a);
                if c.is_ne() {
                    return c;
                }
            }
            lx.cmp(ly)
        })
    });
    rows.into_iter()
        .enumerate()
        .map(|(i, (mut r, _))| {
            r.rank = i as u32 + 1;
            r
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// The trial league

/// One attempt owed: an entrant on a seed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot {
    pub entrant: String,
    pub seed: u64,
    pub attempt: u32,
}

/// Every entrant gets the same seeds and the same number of attempts on each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrialLeague {
    pub tournament: String,
    pub event: String,
    pub entrants: Vec<String>,
    pub seeds: Vec<u64>,
    pub attempts: u32,
    pub tseed: u64,
}

/// One entrant's line in a trial league: per seed the median of its attempts and their range, and the total.
#[derive(Clone, Debug, PartialEq)]
pub struct TrialRow {
    pub rank: u32,
    pub entrant: String,
    /// seed -> (attempts in, median, min, max)
    pub per_seed: BTreeMap<u64, (u32, f64, f64, f64)>,
    /// The sum of the per-seed medians (only seeds with at least one attempt).
    pub total: f64,
    /// Seeds on which it beat (1), drew (0.5) or lost to each other entrant, summed: the first tie-break.
    pub seed_points: f64,
}

impl TrialLeague {
    pub fn record_id(&self, s: &Slot) -> String {
        format!("{}/{}/s{}/a{}", self.tournament, s.entrant, s.seed, s.attempt)
    }

    /// Every slot, in the order to run them: attempt 1 on every seed before attempt 2; on one (attempt, seed) the
    /// entrants in a seeded order (so no entrant always goes first).
    pub fn schedule(&self) -> Vec<Slot> {
        let mut out = Vec::new();
        for attempt in 1..=self.attempts {
            for &seed in &self.seeds {
                let mut e = self.entrants.clone();
                e.sort();
                Rng::new(mix(mix(self.tseed, seed), u64::from(attempt))).shuffle(&mut e);
                out.extend(e.into_iter().map(|entrant| Slot { entrant, seed, attempt }));
            }
        }
        out
    }

    /// The slots without a complete record yet (a void attempt is owed again), in schedule order.
    pub fn owed(&self, ledger: &Ledger) -> Vec<Slot> {
        let done: BTreeSet<(&str, u64, u64)> = ledger
            .complete()
            .filter(|r| r.event == self.event && r.tournament.as_deref() == Some(&self.tournament))
            .filter_map(|r| Some((r.seats.first()?.entrant.as_str(), r.seed, r.attempt?)))
            .collect();
        self.schedule()
            .into_iter()
            .filter(|s| !done.contains(&(s.entrant.as_str(), s.seed, u64::from(s.attempt))))
            .collect()
    }

    /// The league's table. Rank: the total (with the event's direction), then seed points, then the lot.
    pub fn table(&self, ledger: &Ledger) -> Vec<TrialRow> {
        let Some(ev) = ledger.events.get(&self.event) else { return Vec::new() };
        let mut scores: BTreeMap<(&str, u64), Vec<f64>> = BTreeMap::new();
        for r in ledger.complete() {
            if r.event == self.event && r.tournament.as_deref() == Some(&self.tournament) && ev.kind == EventKind::Trial
            {
                if r.attempt.is_some_and(|a| a <= u64::from(self.attempts)) && self.seeds.contains(&r.seed) {
                    scores.entry((&r.seats[0].entrant, r.seed)).or_default().push(r.seats[0].score);
                }
            }
        }
        let mut rows: BTreeMap<&str, TrialRow> = BTreeMap::new();
        for e in &self.entrants {
            rows.insert(
                e,
                TrialRow { rank: 0, entrant: e.clone(), per_seed: BTreeMap::new(), total: 0.0, seed_points: 0.0 },
            );
        }
        for ((e, seed), mut v) in scores {
            if let Some(row) = rows.get_mut(e) {
                let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
                let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let m = median(&mut v);
                row.per_seed.insert(seed, (v.len() as u32, m, lo, hi));
                row.total += m;
            }
        }
        let ids: Vec<&str> = rows.keys().copied().collect();
        for &seed in &self.seeds {
            for i in 0..ids.len() {
                for j in i + 1..ids.len() {
                    let (Some(a), Some(b)) = (rows[ids[i]].per_seed.get(&seed), rows[ids[j]].per_seed.get(&seed))
                    else {
                        continue;
                    };
                    let s = ev.compare(a.1, b.1);
                    rows.get_mut(ids[i]).unwrap().seed_points += s;
                    rows.get_mut(ids[j]).unwrap().seed_points += 1.0 - s;
                }
            }
        }
        let sign = if ev.better == Better::Higher { 1.0 } else { -1.0 };
        let mut v: Vec<TrialRow> = rows.into_values().collect();
        v.sort_by(|x, y| {
            (sign * y.total)
                .total_cmp(&(sign * x.total))
                .then(y.seed_points.total_cmp(&x.seed_points))
                .then(lot(self.tseed, &x.entrant).cmp(&lot(self.tseed, &y.entrant)))
        });
        for (i, r) in v.iter_mut().enumerate() {
            r.rank = i as u32 + 1;
        }
        v
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The round robin with both legs

/// Every pair meets once, as two legs on one seed. Rounds by the circle method over a seeded order of the entrants;
/// round r is played on `seeds[(r - 1) % seeds.len()]`. With an odd count one entrant sits out each round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoundRobin {
    pub tournament: String,
    pub event: String,
    pub entrants: Vec<String>,
    pub seeds: Vec<u64>,
    pub tseed: u64,
}

impl RoundRobin {
    pub const TIE_BREAKS: [&'static str; 4] = [
        "head-to-head (points among the tied only)",
        "Sonneborn-Berger (sum of points taken from each opponent x that opponent's points)",
        "pairs won",
        "score margin (sum over legs of own score - opponent's)",
    ];

    fn order(&self) -> Vec<Option<String>> {
        let mut e = self.entrants.clone();
        e.sort();
        Rng::labelled(self.tseed, "round-robin").shuffle(&mut e);
        let mut o: Vec<Option<String>> = e.into_iter().map(Some).collect();
        if o.len() % 2 == 1 {
            o.push(None);
        }
        o
    }

    pub fn rounds(&self) -> u32 {
        let n = self.entrants.len() + self.entrants.len() % 2;
        n.saturating_sub(1) as u32
    }

    /// Round `r` (1-based).
    pub fn round(&self, r: u32) -> Result<Round, FormatError> {
        if r == 0 || r > self.rounds() || self.seeds.is_empty() {
            return Err(FormatError(format!("round {r} of {} (seeds: {})", self.rounds(), self.seeds.len())));
        }
        let o = self.order();
        let n = o.len();
        // Circle: position 0 fixed, the rest rotate by r - 1.
        let rot =
            |i: usize| -> &Option<String> { if i == 0 { &o[0] } else { &o[1 + (i - 1 + (r as usize - 1)) % (n - 1)] } };
        let seed = self.seeds[(r as usize - 1) % self.seeds.len()];
        let mut out = Round { round: r, ..Round::default() };
        for i in 0..n / 2 {
            let (x, y) = (rot(i), rot(n - 1 - i));
            match (x, y) {
                (Some(x), Some(y)) => {
                    // Who takes the first side in leg 1 alternates with the round, so no one always starts there.
                    let (a, b) = if (r + i as u32).is_multiple_of(2) { (x, y) } else { (y, x) };
                    out.pairings.push(Pairing::new(&self.tournament, r, seed, a, b));
                }
                (Some(x), None) | (None, Some(x)) => out.bye = Some(x.clone()),
                (None, None) => {}
            }
        }
        Ok(out)
    }

    /// The table: points, then the tie-breaks of [`Self::TIE_BREAKS`], then the lot.
    pub fn table(&self, ledger: &Ledger) -> Vec<TableRow> {
        let res = pair_results(ledger, &self.event, &self.tournament);
        let t = tally(&self.entrants, &res, &BTreeMap::new());
        let mut rows = Vec::new();
        for (e, x) in &t {
            // Head-to-head: points against those with the same points.
            let h2h: f64 = x.vs.iter().filter(|(o, _)| t[o].points == x.points).map(|(_, p)| p).sum();
            let sb: f64 = x.vs.iter().map(|(o, p)| p * t[o].points).sum();
            rows.push((
                TableRow {
                    rank: 0,
                    entrant: e.clone(),
                    played: x.played,
                    points: x.points,
                    tie_breaks: vec![h2h, sb, f64::from(x.wins), x.margin],
                    wins: x.wins,
                    draws: x.draws,
                    losses: x.losses,
                },
                lot(self.tseed, e),
            ));
        }
        rank_rows(rows)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The Swiss system

/// A bye is worth this many points (of a pair's 2): a drawn pair's worth, so a bye neither punishes nor rewards.
pub const SWISS_BYE_POINTS: f64 = 1.0;

/// Rounds of pairings between entrants with similar points; no pair twice. Round r is played on
/// `seeds[(r - 1) % seeds.len()]`. `entrants` is the seeding order (strongest first, e.g. by rating at the start).
///
/// **The pairing rule** (Monrad's, with backtracking): order the entrants by points, then seeding; if the count is
/// odd, the lowest-ordered entrant who has not had a bye sits out (one point); then the first unpaired entrant meets the
/// next one in the order it has not met, and so on; if that leaves someone without an opponent it has not met, the
/// last choice is undone and the next candidate tried. Pairing neighbours (1-2, 3-4...) rather than the Dutch halves
/// (1-5, 2-6...) sorts a field fastest, which is the purpose here (a ranking, not a prize).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swiss {
    pub tournament: String,
    pub event: String,
    pub entrants: Vec<String>,
    pub seeds: Vec<u64>,
    pub rounds: u32,
    pub tseed: u64,
}

impl Swiss {
    pub const TIE_BREAKS: [&'static str; 4] = [
        "Buchholz (sum of the opponents' points; a bye counts nothing)",
        "Sonneborn-Berger (sum of points taken from each opponent x that opponent's points)",
        "pairs won",
        "score margin (sum over legs of own score - opponent's)",
    ];

    /// Rounds 1..=r replayed from the ledger: each round's pairing uses only the results of earlier rounds. Returns
    /// every round so far (the last is round `r`).
    pub fn rounds_through(&self, ledger: &Ledger, r: u32) -> Result<Vec<Round>, FormatError> {
        if r == 0 || r > self.rounds || self.seeds.is_empty() {
            return Err(FormatError(format!("round {r} of {} (seeds: {})", self.rounds, self.seeds.len())));
        }
        let res = pair_results(ledger, &self.event, &self.tournament);
        let mut out: Vec<Round> = Vec::new();
        for k in 1..=r {
            let ids: BTreeSet<&str> = out.iter().flat_map(|rd| rd.pairings.iter().map(|p| p.id.as_str())).collect();
            let earlier: Vec<PairResult> = res.iter().filter(|p| ids.contains(p.pairing.as_str())).cloned().collect();
            if out.iter().map(|rd| rd.pairings.len()).sum::<usize>() != earlier.len() {
                return Err(FormatError(format!("round {k} cannot be paired: round {} is not finished", k - 1)));
            }
            let mut byes: BTreeMap<String, u32> = BTreeMap::new();
            for rd in &out {
                if let Some(b) = &rd.bye {
                    *byes.entry(b.clone()).or_default() += 1;
                }
            }
            let t = tally(&self.entrants, &earlier, &byes);
            let met: BTreeSet<(String, String)> =
                earlier.iter().flat_map(|p| [(p.a.clone(), p.b.clone()), (p.b.clone(), p.a.clone())]).collect();
            let mut order: Vec<(usize, &String)> = self.entrants.iter().enumerate().collect();
            order.sort_by(|(i, x), (j, y)| t[*y].points.total_cmp(&t[*x].points).then(i.cmp(j)));
            let order: Vec<&str> = order.into_iter().map(|(_, e)| e.as_str()).collect();
            let seed = self.seeds[(k as usize - 1) % self.seeds.len()];
            let mut found = None;
            if order.len() % 2 == 1 {
                for cand in order.iter().rev().filter(|e| !byes.contains_key(**e)) {
                    let rest: Vec<&str> = order.iter().copied().filter(|e| e != cand).collect();
                    if let Some(p) = pair_up(&rest, &met) {
                        found = Some((p, Some(cand.to_string())));
                        break;
                    }
                }
            } else if let Some(p) = pair_up(&order, &met) {
                found = Some((p, None));
            }
            let Some((pairs, bye)) = found else {
                return Err(FormatError(format!("round {k}: no pairing without a rematch exists")));
            };
            out.push(Round {
                round: k,
                pairings: pairs.into_iter().map(|(a, b)| Pairing::new(&self.tournament, k, seed, a, b)).collect(),
                bye,
            });
        }
        Ok(out)
    }

    /// The next round to play: the first whose pairings are not all finished (None when the tournament is over).
    pub fn next_round(&self, ledger: &Ledger) -> Result<Option<Round>, FormatError> {
        let done: BTreeSet<String> =
            pair_results(ledger, &self.event, &self.tournament).into_iter().map(|p| p.pairing).collect();
        for k in 1..=self.rounds {
            let rounds = self.rounds_through(ledger, k)?;
            let last = rounds.last().unwrap();
            if last.pairings.iter().any(|p| !done.contains(&p.id)) {
                return Ok(Some(last.clone()));
            }
        }
        Ok(None)
    }

    /// The table: points (byes included), then [`Self::TIE_BREAKS`], then the lot.
    pub fn table(&self, ledger: &Ledger) -> Result<Vec<TableRow>, FormatError> {
        let res = pair_results(ledger, &self.event, &self.tournament);
        // Byes: replay the rounds that have started.
        // Byes: a round's bye counts once one of its pairings is finished.
        let mut byes: BTreeMap<String, u32> = BTreeMap::new();
        for k in 1..=self.rounds {
            let Ok(rs) = self.rounds_through(ledger, k) else { break };
            let last = rs.last().unwrap();
            if !last.pairings.iter().any(|p| res.iter().any(|x| x.pairing == p.id)) {
                break;
            }
            if let Some(b) = &last.bye {
                *byes.entry(b.clone()).or_default() += 1;
            }
        }
        let t = tally(&self.entrants, &res, &byes);
        let mut rows = Vec::new();
        for (e, x) in &t {
            let buch: f64 = x.vs.iter().map(|(o, _)| t[o].points).sum();
            let sb: f64 = x.vs.iter().map(|(o, p)| p * t[o].points).sum();
            rows.push((
                TableRow {
                    rank: 0,
                    entrant: e.clone(),
                    played: x.played,
                    points: x.points,
                    tie_breaks: vec![buch, sb, f64::from(x.wins), x.margin],
                    wins: x.wins,
                    draws: x.draws,
                    losses: x.losses,
                },
                lot(self.tseed, e),
            ));
        }
        Ok(rank_rows(rows))
    }
}

/// Monrad pairing with backtracking: `order[0]` meets the earliest entrant it has not met, recursively.
fn pair_up<'a>(order: &[&'a str], met: &BTreeSet<(String, String)>) -> Option<Vec<(&'a str, &'a str)>> {
    if order.is_empty() {
        return Some(Vec::new());
    }
    let x = order[0];
    for j in 1..order.len() {
        let y = order[j];
        if met.contains(&(x.to_string(), y.to_string())) {
            continue;
        }
        let rest: Vec<&str> = order[1..].iter().copied().filter(|e| *e != y).collect();
        if let Some(mut p) = pair_up(&rest, met) {
            p.insert(0, (x, y));
            return Some(p);
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------------------------
// The standing ladder

/// Matches at any time between entrants near each other in rating. Who may play whom: `|r_a - r_b| <= window + RD_a +
/// RD_b` (a new entrant, RD 350, may meet anyone within 900 points and finds its level; two settled ones, RD 50,
/// within 300). A pair is rated against each other at most `pair_cap` times a rating period (findings, "Defaults").
#[derive(Clone, Debug, PartialEq)]
pub struct Ladder {
    pub tournament: String,
    pub event: String,
    pub window: f64,
    pub pair_cap: u32,
    pub tseed: u64,
}

impl Ladder {
    pub fn new(tournament: &str, event: &str, tseed: u64) -> Ladder {
        Ladder {
            tournament: tournament.into(),
            event: event.into(),
            window: crate::defaults::LADDER_WINDOW,
            pair_cap: crate::defaults::LADDER_PAIR_CAP,
            tseed,
        }
    }

    pub fn eligible(&self, book: &Book, a: &str, b: &str) -> bool {
        let (ra, rb) = (book.rating(a), book.rating(b));
        a != b && (ra.r - rb.r).abs() <= self.window + ra.rd + rb.rd
    }

    /// The anchor round: every entrant of `entrants` that is not an anchor meets the anchor nearest its rating once
    /// (ties: the lower id). A scripted anchor can play any number of sessions at once, so this round has no cap and
    /// no window. Played once a rating period it is what keeps the scale still (findings, "Anchors": it halves the
    /// drift left by pinned anchors that are only paired like everyone). Pairing ids use round `round`.
    pub fn anchor_round(&self, book: &Book, entrants: &[String], anchors: &[String], round: u32, seed: u64) -> Round {
        let mut anc = anchors.to_vec();
        anc.sort();
        anc.dedup();
        let mut who: Vec<&String> = entrants.iter().filter(|e| !anc.contains(e)).collect();
        who.sort();
        who.dedup();
        let mut out = Round { round, ..Round::default() };
        for x in who {
            let rx = book.rating(x).r;
            let mut best: Option<(&String, f64)> = None;
            for a in &anc {
                let d = (book.rating(a).r - rx).abs();
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((a, d));
                }
            }
            if let Some((a, _)) = best {
                out.pairings.push(Pairing::new(&self.tournament, round, seed, x, a));
            }
        }
        out
    }

    /// How many pairings each pair has in `period` (records of this ladder, complete or not, counted once a pairing)
    /// plus those in `in_flight` (started, not yet recorded).
    pub fn pair_counts(&self, ledger: &Ledger, period: u64, in_flight: &[Pairing]) -> BTreeMap<(String, String), u32> {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut out: BTreeMap<(String, String), u32> = BTreeMap::new();
        let key =
            |a: &str, b: &str| if a < b { (a.to_string(), b.to_string()) } else { (b.to_string(), a.to_string()) };
        for r in &ledger.results {
            if r.event != self.event || r.tournament.as_deref() != Some(&self.tournament) || r.period != period {
                continue;
            }
            let Some(p) = &r.pairing else { continue };
            if r.seats.len() == 2 && seen.insert(p) {
                *out.entry(key(&r.seats[0].entrant, &r.seats[1].entrant)).or_default() += 1;
            }
        }
        for p in in_flight {
            if !seen.contains(p.id.as_str()) {
                *out.entry(key(&p.a, &p.b)).or_default() += 1;
            }
        }
        out
    }

    /// Pairs the entrants that are free now. In a seeded order of `available`, each unpaired entrant meets the nearest
    /// in rating among those eligible, unpaired and under the pair cap (ties: the lower id); who is left sits out.
    /// `round` numbers this call within the ladder (it is part of the pairing ids); `seed` is the session seed.
    pub fn next_round(
        &self,
        book: &Book,
        available: &[String],
        counts: &BTreeMap<(String, String), u32>,
        round: u32,
        seed: u64,
    ) -> Round {
        let mut order = available.to_vec();
        order.sort();
        order.dedup();
        Rng::new(mix(self.tseed, u64::from(round))).shuffle(&mut order);
        let mut taken: BTreeSet<String> = BTreeSet::new();
        let mut out = Round { round, ..Round::default() };
        for x in &order {
            if taken.contains(x) {
                continue;
            }
            let rx = book.rating(x).r;
            let mut best: Option<(&String, f64)> = None;
            let mut cands: Vec<&String> = order.iter().filter(|y| *y != x && !taken.contains(*y)).collect();
            cands.sort();
            for y in cands {
                let k = if x < y { (x.clone(), y.clone()) } else { (y.clone(), x.clone()) };
                if counts.get(&k).copied().unwrap_or(0) >= self.pair_cap || !self.eligible(book, x, y) {
                    continue;
                }
                let d = (book.rating(y).r - rx).abs();
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((y, d));
                }
            }
            if let Some((y, _)) = best {
                taken.insert(x.clone());
                taken.insert(y.clone());
                // Who starts on the first side: by the lot of this round.
                let (a, b) = if mix(seed, hash_str(x)) < mix(seed, hash_str(y)) { (x, y) } else { (y, x) };
                out.pairings.push(Pairing::new(&self.tournament, round, seed, a, b));
            }
        }
        out
    }
}
