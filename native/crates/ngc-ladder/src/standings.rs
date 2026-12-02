//! Standings: from a ledger to tables, per event and combined, per pool (people, verified, open, anchors) and all
//! together, as Markdown and as JSON. **A pure function of the records** (the ledger is; every map here is sorted).
//!
//! A row: rank, entrant, kind, what it declares, rating with deviation and a provisional mark, games, wins / draws /
//! losses, the plain score numbers (per event only: scores of different events are not on one scale), the delay
//! profile, the cost. Rows are ordered by rating, then deviation (the better known first), then id; an entrant is listed
//! in a scope when it has a complete record there.

use crate::glicko2::{Book, Config, Game};
use crate::ledger::{Ledger, Rejected, ScoreStats, median};
use crate::record::{EntrantKind, Status};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Every book: one per class, and the combined one (all games of all classes on one scale).
#[derive(Clone, Debug, PartialEq)]
pub struct Ratings {
    pub by_class: BTreeMap<String, Book>,
    pub combined: Book,
}

/// Rates every class and the combined scale through the ledger's last period, anchors pinned.
pub fn rate(ledger: &Ledger, cfg: Config) -> Ratings {
    let games = ledger.games();
    let last = ledger.last_period().unwrap_or(0);
    let fresh = || {
        let mut b = Book::new(cfg);
        for e in ledger.entrants.values() {
            if let Some(p) = e.pin {
                b.pin(&e.id, p.rating, p.rd);
            }
        }
        b
    };
    let mut by: BTreeMap<String, Vec<Game>> = BTreeMap::new();
    for g in &games {
        by.entry(g.class.clone()).or_default().push(g.clone());
    }
    let mut by_class = BTreeMap::new();
    for (c, gs) in by {
        let mut b = fresh();
        b.rate_through(&gs, last);
        by_class.insert(c, b);
    }
    let mut combined = fresh();
    combined.rate_through(&games, last);
    Ratings { by_class, combined }
}

/// The delay profile over an entrant's records in a scope: the median of the records' medians, the median of their
/// 95th percentiles (not the 95th percentile of all delays: the records do not carry the samples), the mean of the
/// actions a minute.
#[derive(Clone, Debug, PartialEq)]
pub struct DelayAgg {
    pub records: u64,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub actions_per_min: f64,
}

/// The cost over the records that reported one.
#[derive(Clone, Debug, PartialEq)]
pub struct CostAgg {
    pub records: u64,
    pub usd: f64,
    pub usd_per_record: f64,
    pub tokens_in: u64,
    pub tokens_out: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub rank: u32,
    pub entrant: String,
    pub name: String,
    pub kind: EntrantKind,
    pub declares: String,
    pub rating: f64,
    pub rd: f64,
    pub provisional: bool,
    pub pinned: bool,
    pub games: u64,
    pub wins: u64,
    pub draws: u64,
    pub losses: u64,
    pub records: u64,
    pub score: Option<ScoreStats>,
    pub delay: Option<DelayAgg>,
    pub cost: Option<CostAgg>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// An event's id, or `"combined"`.
    pub scope: String,
    /// `"all"` or a pool (people, verified, open, anchors).
    pub pool: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Standings {
    pub tables: Vec<Table>,
    pub results: u64,
    pub void: u64,
    pub rejected: Vec<Rejected>,
    /// (event, pairing, legs in, legs owed)
    pub pending: Vec<(String, String, u64, u64)>,
    pub last_period: Option<u64>,
    pub cfg: Config,
}

pub const POOLS: [&str; 4] = ["people", "verified", "open", "anchors"];

fn wdl(games: &[&Game], id: &str) -> (u64, u64, u64, u64) {
    let (mut n, mut w, mut d, mut l) = (0, 0, 0, 0);
    for g in games {
        let s = if g.a == id {
            g.score_a
        } else if g.b == id {
            1.0 - g.score_a
        } else {
            continue;
        };
        n += 1;
        if s > 0.5 {
            w += 1;
        } else if s < 0.5 {
            l += 1;
        } else {
            d += 1;
        }
    }
    (n, w, d, l)
}

/// Builds every table.
pub fn build(ledger: &Ledger, cfg: Config) -> Standings {
    let ratings = rate(ledger, cfg);
    let games = ledger.games();
    let mut tables = Vec::new();
    let mut scopes: Vec<Option<&str>> = vec![None];
    scopes.extend(ledger.events.keys().map(|k| Some(k.as_str())));
    for scope in scopes {
        let book = match scope {
            None => &ratings.combined,
            Some(ev) => match ratings.by_class.get(&ledger.events[ev].class) {
                Some(b) => b,
                None => &ratings.combined, // an event without games: no class book; ratings shown are the initial ones
            },
        };
        let sg: Vec<&Game> = games.iter().filter(|g| scope.is_none_or(|e| g.event == e)).collect();
        // Who has a complete record in scope, and their records.
        let mut recs: BTreeMap<&str, Vec<&crate::record::Seat>> = BTreeMap::new();
        for r in ledger.complete().filter(|r| scope.is_none_or(|e| r.event == e)) {
            for s in &r.seats {
                recs.entry(&s.entrant).or_default().push(s);
            }
        }
        let mut rows = Vec::new();
        for (id, seats) in &recs {
            let ent = &ledger.entrants[*id];
            let rt = book.rating(id);
            let entry = book.entries.get(*id);
            let (games_n, w, d, l) = wdl(&sg, id);
            let delays: Vec<_> = seats.iter().filter_map(|s| s.delay.as_ref()).collect();
            let delay = if delays.is_empty() {
                None
            } else {
                let mut m: Vec<f64> = delays.iter().map(|d| d.median_ms).collect();
                let mut p: Vec<f64> = delays.iter().map(|d| d.p95_ms).collect();
                let mut apm = 0.0;
                for d in &delays {
                    apm += d.actions_per_min;
                }
                Some(DelayAgg {
                    records: delays.len() as u64,
                    median_ms: median(&mut m),
                    p95_ms: median(&mut p),
                    actions_per_min: apm / delays.len() as f64,
                })
            };
            let costs: Vec<_> = seats.iter().filter_map(|s| s.cost.as_ref()).collect();
            let cost = if costs.is_empty() {
                None
            } else {
                let mut usd = 0.0;
                for c in &costs {
                    usd += c.usd.unwrap_or(0.0);
                }
                Some(CostAgg {
                    records: costs.len() as u64,
                    usd,
                    usd_per_record: usd / costs.len() as f64,
                    tokens_in: costs.iter().map(|c| c.tokens_in.unwrap_or(0)).sum(),
                    tokens_out: costs.iter().map(|c| c.tokens_out.unwrap_or(0)).sum(),
                })
            };
            rows.push(Row {
                rank: 0,
                entrant: id.to_string(),
                name: ent.name.clone(),
                kind: ent.kind,
                declares: ent.declares.summary(),
                rating: rt.r,
                rd: rt.rd,
                provisional: rt.rd > cfg.provisional_rd,
                pinned: entry.is_some_and(|e| e.pinned),
                games: games_n,
                wins: w,
                draws: d,
                losses: l,
                records: seats.len() as u64,
                score: scope.and_then(|e| ledger.score_stats(id, e)),
                delay,
                cost,
            });
        }
        rows.sort_by(|x, y| y.rating.total_cmp(&x.rating).then(x.rd.total_cmp(&y.rd)).then(x.entrant.cmp(&y.entrant)));
        let name = scope.unwrap_or("combined").to_string();
        let mut all = rows.clone();
        for (i, r) in all.iter_mut().enumerate() {
            r.rank = i as u32 + 1;
        }
        tables.push(Table { scope: name.clone(), pool: "all".into(), rows: all });
        for pool in POOLS {
            let mut v: Vec<Row> = rows.iter().filter(|r| r.kind.pool() == pool).cloned().collect();
            if v.is_empty() {
                continue;
            }
            for (i, r) in v.iter_mut().enumerate() {
                r.rank = i as u32 + 1;
            }
            tables.push(Table { scope: name.clone(), pool: pool.into(), rows: v });
        }
    }
    Standings {
        tables,
        results: ledger.results.len() as u64,
        void: ledger.results.iter().filter(|r| r.status == Status::Void).count() as u64,
        rejected: ledger.rejected.clone(),
        pending: ledger.pending(),
        last_period: ledger.last_period(),
        cfg,
    }
}

fn f1(x: f64) -> String {
    format!("{x:.1}")
}

impl Standings {
    pub fn to_markdown(&self) -> String {
        let mut s = String::new();
        s.push_str("# Standings\n\n");
        s.push_str(&format!(
            "{} results ({} void), {} rejected, {} pairings pending; rating periods through {}. Glicko-2, tau {}; a \
             rating is provisional (P) while its deviation is above {}; an anchor's rating is pinned (A).\n",
            self.results,
            self.void,
            self.rejected.len(),
            self.pending.len(),
            self.last_period.map_or("-".to_string(), |p| p.to_string()),
            self.cfg.tau,
            self.cfg.provisional_rd,
        ));
        for t in &self.tables {
            let per_event = t.scope != "combined";
            s.push_str(&format!("\n## {}: {}\n\n", t.scope, t.pool));
            s.push_str("| # | Entrant | Kind | Declares | Rating | Games | W-D-L |");
            if per_event {
                s.push_str(" Score n | Mean | Median | SD | 95 % CI |");
            }
            s.push_str(" Delay median / p95 ms | Actions / min | Cost USD (records) |\n");
            s.push_str("|---|---|---|---|---|---|---|");
            if per_event {
                s.push_str("---|---|---|---|---|");
            }
            s.push_str("---|---|---|\n");
            for r in &t.rows {
                let mark = if r.pinned {
                    " A"
                } else if r.provisional {
                    " P"
                } else {
                    ""
                };
                s.push_str(&format!(
                    "| {} | {} | {} | {} | {:.0} +- {:.0}{} | {} | {}-{}-{} |",
                    r.rank,
                    r.entrant,
                    r.kind.as_str(),
                    if r.declares.is_empty() { "-" } else { &r.declares },
                    r.rating,
                    r.rd,
                    mark,
                    r.games,
                    r.wins,
                    r.draws,
                    r.losses
                ));
                if per_event {
                    match &r.score {
                        Some(sc) => s.push_str(&format!(
                            " {} | {} | {} | {} | {} |",
                            sc.n,
                            f1(sc.mean),
                            f1(sc.median),
                            f1(sc.sd),
                            sc.ci95.map_or("-".into(), |(a, b)| format!("{} to {}", f1(a), f1(b)))
                        )),
                        None => s.push_str(" - | - | - | - | - |"),
                    }
                }
                match &r.delay {
                    Some(d) => {
                        s.push_str(&format!(" {:.0} / {:.0} | {} |", d.median_ms, d.p95_ms, f1(d.actions_per_min)))
                    }
                    None => s.push_str(" - | - |"),
                }
                match &r.cost {
                    Some(c) => s.push_str(&format!(" {:.4} ({}) |\n", c.usd, c.records)),
                    None => s.push_str(" - |\n"),
                }
            }
        }
        if !self.rejected.is_empty() {
            s.push_str("\n## Rejected records\n\n");
            for r in &self.rejected {
                s.push_str(&format!("- {} {}: {}\n", r.kind, r.id, r.why));
            }
        }
        if !self.pending.is_empty() {
            s.push_str("\n## Pairings pending\n\n");
            for (e, p, i, n) in &self.pending {
                s.push_str(&format!("- {e} {p}: {i} of {n} legs in\n"));
            }
        }
        s
    }

    pub fn to_json(&self) -> Value {
        let tables: Vec<Value> = self
            .tables
            .iter()
            .map(|t| {
                let rows: Vec<Value> = t
                    .rows
                    .iter()
                    .map(|r| {
                        let mut m = Map::new();
                        m.insert("rank".into(), r.rank.into());
                        m.insert("entrant".into(), r.entrant.clone().into());
                        m.insert("name".into(), r.name.clone().into());
                        m.insert("kind".into(), r.kind.as_str().into());
                        m.insert("declares".into(), r.declares.clone().into());
                        m.insert("rating".into(), r.rating.into());
                        m.insert("rd".into(), r.rd.into());
                        m.insert("provisional".into(), r.provisional.into());
                        m.insert("pinned".into(), r.pinned.into());
                        m.insert("games".into(), r.games.into());
                        m.insert("wins".into(), r.wins.into());
                        m.insert("draws".into(), r.draws.into());
                        m.insert("losses".into(), r.losses.into());
                        m.insert("records".into(), r.records.into());
                        if let Some(sc) = &r.score {
                            let seeds: Map<String, Value> = sc
                                .per_seed
                                .iter()
                                .map(|(k, v)| {
                                    (k.to_string(), json!({"n": v.n, "median": v.median, "min": v.min, "max": v.max}))
                                })
                                .collect();
                            m.insert(
                                "score".into(),
                                json!({"n": sc.n, "mean": sc.mean, "median": sc.median, "sd": sc.sd,
                                    "ci95": sc.ci95.map(|(a, b)| vec![a, b]), "per_seed": seeds}),
                            );
                        }
                        if let Some(d) = &r.delay {
                            m.insert(
                                "delay".into(),
                                json!({"records": d.records, "median_ms": d.median_ms, "p95_ms": d.p95_ms,
                                    "actions_per_min": d.actions_per_min}),
                            );
                        }
                        if let Some(c) = &r.cost {
                            m.insert(
                                "cost".into(),
                                json!({"records": c.records, "usd": c.usd, "usd_per_record": c.usd_per_record,
                                    "tokens_in": c.tokens_in, "tokens_out": c.tokens_out}),
                            );
                        }
                        Value::Object(m)
                    })
                    .collect();
                json!({"scope": t.scope, "pool": t.pool, "rows": rows})
            })
            .collect();
        json!({
            "format": crate::record::FORMAT_VERSION,
            "results": self.results,
            "void": self.void,
            "last_period": self.last_period,
            "glicko2": {"tau": self.cfg.tau, "provisional_rd": self.cfg.provisional_rd, "max_rd": self.cfg.max_rd,
                "initial": [self.cfg.initial.r, self.cfg.initial.rd, self.cfg.initial.vol]},
            "rejected": self.rejected.iter().map(|r| json!({"kind": r.kind, "id": r.id, "why": r.why})).collect::<Vec<_>>(),
            "pending": self.pending.iter().map(|(e, p, i, n)| json!({"event": e, "pairing": p, "legs_in": i, "legs": n})).collect::<Vec<_>>(),
            "tables": tables,
        })
    }
}
