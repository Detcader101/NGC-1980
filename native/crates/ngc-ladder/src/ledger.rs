//! The records, checked and put in one order; results turned into games; the plain score numbers.
//!
//! **Order independence.** A ledger is a pure function of the *set* of records: entrants and events are kept in maps,
//! results are sorted by their id, and a record that appears twice with the same bytes counts once. Two different records
//! under one id are a conflict: every copy is rejected (choosing one would depend on the order they were read in).
//!
//! **A match into games.** The legs of a pairing (same pairing id) are one unit: for every two entrants on different
//! sides, each leg gives the first 1 (its side won), 0.5 (a draw, or a third side won) or 0, and the game's score is the
//! mean over the legs. So a pair that wins one leg each is a draw, and a sweep is a win. A pairing is rated only when
//! all its legs are in (an unfinished pairing is listed as pending).
//!
//! **A trial into games.** On one seed of one event in one period, every entrant's attempts are reduced to their
//! median; every two entrants are one game, won by the better median (a draw inside the event's margin). What this
//! throws away is the size of a win (a crash and a near miss lose alike): [`ScoreStats`] publishes it beside the rating.

use crate::glicko2::Game;
use crate::record::{Entrant, Event, EventKind, Record, ResultRecord, Status};
use std::collections::{BTreeMap, BTreeSet};

/// A record not taken into the ledger, and why.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rejected {
    pub kind: &'static str,
    pub id: String,
    pub why: String,
}

#[derive(Clone, Debug, Default)]
pub struct Ledger {
    pub entrants: BTreeMap<String, Entrant>,
    pub events: BTreeMap<String, Event>,
    /// Valid results (complete and void), sorted by id.
    pub results: Vec<ResultRecord>,
    pub rejected: Vec<Rejected>,
}

fn dedupe<T: Clone, F: Fn(&T) -> String>(
    items: Vec<(String, T)>,
    canon: F,
    kind: &'static str,
    rejected: &mut Vec<Rejected>,
) -> BTreeMap<String, T> {
    let mut by: BTreeMap<String, Vec<(String, T)>> = BTreeMap::new();
    for (id, t) in items {
        let c = canon(&t);
        by.entry(id).or_default().push((c, t));
    }
    let mut out = BTreeMap::new();
    for (id, mut v) in by {
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v.dedup_by(|a, b| a.0 == b.0);
        if v.len() == 1 {
            out.insert(id, v.pop().unwrap().1);
        } else {
            rejected.push(Rejected { kind, id, why: format!("{} different records under this id", v.len()) });
        }
    }
    out
}

impl Ledger {
    pub fn from_records(records: Vec<Record>) -> Ledger {
        let mut rejected = Vec::new();
        let mut ents = Vec::new();
        let mut evs = Vec::new();
        let mut res = Vec::new();
        for r in records {
            match r {
                Record::Entrant(e) => ents.push((e.id.clone(), e)),
                Record::Event(e) => evs.push((e.id.clone(), e)),
                Record::Result(r) => res.push((r.id.clone(), r)),
            }
        }
        let entrants = dedupe(ents, |e: &Entrant| Record::Entrant(e.clone()).to_canonical(), "entrant", &mut rejected);
        let events = dedupe(evs, |e: &Event| Record::Event(e.clone()).to_canonical(), "event", &mut rejected);
        let results = dedupe(res, |r: &ResultRecord| Record::Result(r.clone()).to_canonical(), "result", &mut rejected);
        let mut l = Ledger { entrants, events, results: Vec::new(), rejected };
        let mut ok = Vec::new();
        for (_, r) in results {
            match l.check(&r) {
                Ok(()) => ok.push(r),
                Err(why) => l.rejected.push(Rejected { kind: "result", id: r.id.clone(), why }),
            }
        }
        // A pairing's legs must agree (event, seed, period, entrants, legs; distinct leg numbers).
        let mut groups: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
        for (i, r) in ok.iter().enumerate() {
            if let Some(p) = &r.pairing {
                groups.entry((r.event.clone(), p.clone())).or_default().push(i);
            }
        }
        let mut drop = BTreeSet::new();
        for ((_, p), idx) in &groups {
            let first = &ok[idx[0]];
            let who = |r: &ResultRecord| r.seats.iter().map(|s| s.entrant.clone()).collect::<BTreeSet<_>>();
            let w0 = who(first);
            let mut legs = BTreeSet::new();
            let mut bad = None;
            for &i in idx {
                let r = &ok[i];
                if r.seed != first.seed || r.period != first.period || r.legs != first.legs || who(r) != w0 {
                    bad = Some("its legs differ in seed, period, legs or entrants");
                }
                if !legs.insert(r.leg) {
                    bad = Some("two records of the same leg");
                }
            }
            if let Some(why) = bad {
                for &i in idx {
                    drop.insert(i);
                    l.rejected.push(Rejected {
                        kind: "result",
                        id: ok[i].id.clone(),
                        why: format!("pairing {p}: {why}"),
                    });
                }
            }
        }
        l.results = ok.into_iter().enumerate().filter(|(i, _)| !drop.contains(i)).map(|(_, r)| r).collect();
        l.rejected.sort();
        l
    }

    fn check(&self, r: &ResultRecord) -> Result<(), String> {
        let Some(ev) = self.events.get(&r.event) else { return Err(format!("unknown event {}", r.event)) };
        if r.rules != ev.rules {
            return Err(format!("rules {} but the event's are {}", r.rules, ev.rules));
        }
        let mut seen = BTreeSet::new();
        for s in &r.seats {
            if !self.entrants.contains_key(&s.entrant) {
                return Err(format!("unknown entrant {}", s.entrant));
            }
            if !seen.insert(&s.entrant) {
                return Err(format!("entrant {} seated twice", s.entrant));
            }
        }
        match ev.kind {
            EventKind::Trial => {
                if r.seats.len() != 1 {
                    return Err("a trial record has exactly one seat".into());
                }
                if r.attempt.is_none_or(|a| a == 0) {
                    return Err("a trial record names its attempt (1-based)".into());
                }
            }
            EventKind::Match => {
                let sides: BTreeSet<_> = r.seats.iter().map(|s| s.side.as_str()).collect();
                if sides.len() < 2 {
                    return Err("a match has at least two sides".into());
                }
                if let Some(s) = sides.iter().find(|s| !ev.sides.iter().any(|x| x == *s)) {
                    return Err(format!("side {s} is not one of the event's"));
                }
                if let Some(w) = &r.outcome.winner {
                    if !sides.contains(w.as_str()) {
                        return Err(format!("the winner {w} is not a side of this match"));
                    }
                }
                match (r.pairing.is_some(), r.leg, r.legs) {
                    (false, None, None) => {}
                    (true, Some(l), Some(n)) if l >= 1 && l <= n => {}
                    _ => return Err("a pairing's record names its leg and legs (1 <= leg <= legs)".into()),
                }
            }
        }
        Ok(())
    }

    /// The last period any result belongs to.
    pub fn last_period(&self) -> Option<u64> {
        self.results.iter().map(|r| r.period).max()
    }

    pub fn complete(&self) -> impl Iterator<Item = &ResultRecord> {
        self.results.iter().filter(|r| r.status == Status::Complete)
    }

    /// Pairings with some legs in and some missing: (event, pairing, legs in, legs owed).
    pub fn pending(&self) -> Vec<(String, String, u64, u64)> {
        let mut out = Vec::new();
        for ((ev, p), legs) in self.match_units() {
            let n = legs[0].legs.unwrap_or(1);
            if (legs.len() as u64) < n {
                out.push((ev, p, legs.len() as u64, n));
            }
        }
        out
    }

    /// Complete match records grouped into units: by pairing, or a lone record by its own id.
    fn match_units(&self) -> BTreeMap<(String, String), Vec<&ResultRecord>> {
        let mut units: BTreeMap<(String, String), Vec<&ResultRecord>> = BTreeMap::new();
        for r in self.complete() {
            if self.events[&r.event].kind != EventKind::Match {
                continue;
            }
            let key = r.pairing.clone().unwrap_or_else(|| r.id.clone());
            units.entry((r.event.clone(), key)).or_default().push(r);
        }
        units
    }

    /// Every rated game, sorted (class, period, key). See the module's comment for how results become games.
    pub fn games(&self) -> Vec<Game> {
        let mut out = Vec::new();
        for ((ev_id, key), legs) in self.match_units() {
            let ev = &self.events[&ev_id];
            let n = legs[0].legs.unwrap_or(1);
            if (legs.len() as u64) < n {
                continue;
            }
            let ids: BTreeSet<&str> = legs[0].seats.iter().map(|s| s.entrant.as_str()).collect();
            let ids: Vec<&str> = ids.into_iter().collect();
            for i in 0..ids.len() {
                for j in i + 1..ids.len() {
                    let (a, b) = (ids[i], ids[j]);
                    let mut pts = 0.0;
                    let mut counted = 0u32;
                    for r in &legs {
                        let sa = &r.seat(a).unwrap().side;
                        let sb = &r.seat(b).unwrap().side;
                        if sa == sb {
                            continue;
                        }
                        counted += 1;
                        pts += match &r.outcome.winner {
                            Some(w) if w == sa => 1.0,
                            Some(w) if w == sb => 0.0,
                            _ => 0.5,
                        };
                    }
                    if counted == 0 {
                        continue; // team-mates in every leg
                    }
                    out.push(Game {
                        class: ev.class.clone(),
                        event: ev.id.clone(),
                        period: legs[0].period,
                        a: a.into(),
                        b: b.into(),
                        score_a: pts / f64::from(counted),
                        key: format!("{ev_id}/{key}/{a}/{b}"),
                    });
                }
            }
        }
        // Trials: (event, period, seed) -> entrant -> scores.
        let mut trials: BTreeMap<(&str, u64, u64), BTreeMap<&str, Vec<f64>>> = BTreeMap::new();
        for r in self.complete() {
            if self.events[&r.event].kind != EventKind::Trial {
                continue;
            }
            let s = &r.seats[0];
            trials.entry((&r.event, r.period, r.seed)).or_default().entry(&s.entrant).or_default().push(s.score);
        }
        for ((ev_id, period, seed), by) in trials {
            let ev = &self.events[ev_id];
            let med: Vec<(&str, f64)> = by.into_iter().map(|(e, mut v)| (e, median(&mut v))).collect();
            for i in 0..med.len() {
                for j in i + 1..med.len() {
                    let (a, ma) = med[i];
                    let (b, mb) = med[j];
                    out.push(Game {
                        class: ev.class.clone(),
                        event: ev.id.clone(),
                        period,
                        a: a.into(),
                        b: b.into(),
                        score_a: ev.compare(ma, mb),
                        key: format!("{ev_id}/{period}/{seed}/{a}/{b}"),
                    });
                }
            }
        }
        out.sort_by(|x, y| x.class.cmp(&y.class).then(x.period.cmp(&y.period)).then(x.key.cmp(&y.key)));
        out
    }

    /// The plain score numbers of one entrant in one event (complete records only). None if it has none.
    pub fn score_stats(&self, entrant: &str, event: &str) -> Option<ScoreStats> {
        let mut all = Vec::new();
        let mut per_seed: BTreeMap<u64, Vec<f64>> = BTreeMap::new();
        for r in self.complete().filter(|r| r.event == event) {
            if let Some(s) = r.seat(entrant) {
                all.push(s.score);
                per_seed.entry(r.seed).or_default().push(s.score);
            }
        }
        if all.is_empty() {
            return None;
        }
        Some(ScoreStats::of(
            &all,
            per_seed
                .into_iter()
                .map(|(seed, mut v)| {
                    let n = v.len() as u64;
                    let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
                    let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    (seed, SeedStats { n, median: median(&mut v), min: lo, max: hi })
                })
                .collect(),
        ))
    }
}

/// The median (the mean of the two middle values for an even count). Sorts `v`.
pub fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 {
        return f64::NAN;
    }
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

/// One entrant on one seed: its attempts' count, median and range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeedStats {
    pub n: u64,
    pub median: f64,
    pub min: f64,
    pub max: f64,
}

/// The plain numbers published beside a rating, which keep the size of a win that the games throw away.
/// **The interval**: Student's t interval for the mean at 95 % (mean +- t(0.975, n-1) s / sqrt(n)), s the sample
/// standard deviation; None below two attempts. It treats the attempts as independent draws; on a trial league every
/// entrant has the same seeds, so the intervals of two entrants compare like with like.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoreStats {
    pub n: u64,
    pub mean: f64,
    pub median: f64,
    /// The sample standard deviation (n - 1); 0 for one attempt.
    pub sd: f64,
    pub ci95: Option<(f64, f64)>,
    pub per_seed: BTreeMap<u64, SeedStats>,
}

impl ScoreStats {
    pub fn of(scores: &[f64], per_seed: BTreeMap<u64, SeedStats>) -> ScoreStats {
        let n = scores.len();
        let mut sum = 0.0;
        for x in scores {
            sum += x;
        }
        let mean = sum / n as f64;
        let mut ss = 0.0;
        for x in scores {
            ss += (x - mean) * (x - mean);
        }
        let sd = if n > 1 { (ss / (n - 1) as f64).sqrt() } else { 0.0 };
        let ci95 = if n > 1 {
            let h = t975(n as u64 - 1) * sd / (n as f64).sqrt();
            Some((mean - h, mean + h))
        } else {
            None
        };
        let mut v = scores.to_vec();
        ScoreStats { n: n as u64, mean, median: median(&mut v), sd, ci95, per_seed }
    }
}

/// Student's t, two-sided 95 % (the 0.975 quantile), for `df` degrees of freedom: the table for 1-30, then linear in
/// 1/df between 30, 40, 60, 120 and infinity (the usual interpolation; error under 0.001).
pub fn t975(df: u64) -> f64 {
    const T: [f64; 30] = [
        12.7062, 4.3027, 3.1824, 2.7764, 2.5706, 2.4469, 2.3646, 2.3060, 2.2622, 2.2281, 2.2010, 2.1788, 2.1604,
        2.1448, 2.1314, 2.1199, 2.1098, 2.1009, 2.0930, 2.0860, 2.0796, 2.0739, 2.0687, 2.0639, 2.0595, 2.0555, 2.0518,
        2.0484, 2.0452, 2.0423,
    ];
    if df == 0 {
        return f64::NAN;
    }
    if df <= 30 {
        return T[df as usize - 1];
    }
    let knots: [(f64, f64); 4] = [(30.0, 2.0423), (40.0, 2.0211), (60.0, 2.0003), (120.0, 1.9799)];
    let inv = 1.0 / df as f64;
    for w in knots.windows(2) {
        let (d0, t0) = w[0];
        let (d1, t1) = w[1];
        if (df as f64) <= d1 {
            let u = (inv - 1.0 / d0) / (1.0 / d1 - 1.0 / d0);
            return t0 + u * (t1 - t0);
        }
    }
    let u = inv / (1.0 / 120.0);
    1.9600 + u * (1.9799 - 1.9600)
}
