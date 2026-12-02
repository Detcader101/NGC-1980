//! Glicko-2, from Mark E. Glickman, "Example of the Glicko-2 system" (Boston University, March 22, 2022;
//! `https://www.glicko.net/glicko/glicko2.pdf`), steps 1-8 in the paper's order, with the 2012 Illinois-algorithm
//! volatility iteration. The paper's worked example is the test `tests/glicko2.rs`.
//!
//! Determinism: every sum runs over a player's games in a sorted order (by the game's key, then the opponent's id),
//! and the book is a `BTreeMap`, so the same games in any order give bit-identical ratings.
//!
//! One addition to the paper (named in the findings, "Native departures"): a deviation never grows past the initial
//! deviation ([`Config::max_rd`], 350), so a long absence never makes an entrant less known than a new one. The paper's
//! example is untouched by it.

use std::collections::BTreeMap;

/// The paper's factor between the Glicko and the Glicko-2 scale.
pub const SCALE: f64 = 173.7178;

/// A rating on the Glicko scale: rating, deviation, volatility.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rating {
    pub r: f64,
    pub rd: f64,
    pub vol: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// The system constant tau (the paper: "reasonable choices are between 0.3 and 1.2").
    pub tau: f64,
    /// The volatility iteration's tolerance (the paper: 0.000001).
    pub epsilon: f64,
    /// An unrated entrant (the paper: 1500, 350, 0.06).
    pub initial: Rating,
    /// A deviation never grows past this (the departure above).
    pub max_rd: f64,
    /// A rating is provisional while its deviation is above this (the default argued in the findings, "Defaults").
    pub provisional_rd: f64,
    /// A new entrant enters at the median rating of the settled field (entrants not pinned, deviation at most
    /// `provisional_rd`, who played in the period before) instead of `initial.r` (the paper's 1500). A native departure
    /// argued by the simulated drift (findings, "Anchors"); false gives the paper's step 1(a).
    pub enter_at_median: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            tau: 0.5,
            epsilon: 0.000001,
            initial: Rating { r: 1500.0, rd: 350.0, vol: 0.06 },
            max_rd: 350.0,
            provisional_rd: crate::defaults::PROVISIONAL_RD,
            enter_at_median: crate::defaults::ENTER_AT_MEDIAN,
        }
    }
}

fn g(phi: f64) -> f64 {
    1.0 / (1.0 + 3.0 * phi * phi / (std::f64::consts::PI * std::f64::consts::PI)).sqrt()
}

fn e(mu: f64, mu_j: f64, phi_j: f64) -> f64 {
    1.0 / (1.0 + (-g(phi_j) * (mu - mu_j)).exp())
}

/// Every intermediate quantity of one update, for the paper's example (the names are the paper's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    pub mu: f64,
    pub phi: f64,
    /// Per opponent: mu_j, phi_j, g(phi_j), E(mu, mu_j, phi_j), s_j.
    pub opponents: Vec<[f64; 5]>,
    pub v: f64,
    pub delta: f64,
    /// Per iteration of step 5 (iteration 0 = the initial values): A, B, fA, fB.
    pub iterations: Vec<[f64; 4]>,
    pub k: u32,
    pub sigma: f64,
    pub phi_star: f64,
    pub phi_new: f64,
    pub mu_new: f64,
}

/// A player who did not play in the period: only step 6 (the deviation grows by the volatility).
pub fn idle(cfg: &Config, p: Rating) -> Rating {
    let phi = p.rd / SCALE;
    let phi_star = (phi * phi + p.vol * p.vol).sqrt();
    Rating { r: p.r, rd: (phi_star * SCALE).min(cfg.max_rd), vol: p.vol }
}

/// One player's update over one rating period: `games` are (opponent's pre-period rating, score 0 / 0.5 / 1, or any
/// value between), in the order the sums are to be taken. No games: [`idle`].
pub fn update(cfg: &Config, p: Rating, games: &[(Rating, f64)]) -> Rating {
    update_traced(cfg, p, games, None)
}

/// [`update`], filling `trace` with every intermediate value.
pub fn update_traced(cfg: &Config, p: Rating, games: &[(Rating, f64)], mut trace: Option<&mut Trace>) -> Rating {
    if games.is_empty() {
        return idle(cfg, p);
    }
    // Step 2.
    let mu = (p.r - 1500.0) / SCALE;
    let phi = p.rd / SCALE;
    let sigma = p.vol;
    // Steps 3 and 4: v and the sum in Delta (also mu' 's sum).
    let mut v_inv = 0.0;
    let mut sum = 0.0;
    for &(o, s) in games {
        let mu_j = (o.r - 1500.0) / SCALE;
        let phi_j = o.rd / SCALE;
        let gj = g(phi_j);
        let ej = e(mu, mu_j, phi_j);
        v_inv += gj * gj * ej * (1.0 - ej);
        sum += gj * (s - ej);
        if let Some(t) = trace.as_deref_mut() {
            t.opponents.push([mu_j, phi_j, gj, ej, s]);
        }
    }
    let v = 1.0 / v_inv;
    let delta = v * sum;
    // Step 5: the volatility (Illinois algorithm).
    let tau = cfg.tau;
    let a = (sigma * sigma).ln();
    let phi2 = phi * phi;
    let ff = |x: f64| {
        let ex = x.exp();
        ex * (delta * delta - phi2 - v - ex) / (2.0 * (phi2 + v + ex) * (phi2 + v + ex)) - (x - a) / (tau * tau)
    };
    let mut big_a = a;
    let mut k = 0u32;
    let mut big_b = if delta * delta > phi2 + v {
        (delta * delta - phi2 - v).ln()
    } else {
        k = 1;
        while ff(a - f64::from(k) * tau) < 0.0 {
            k += 1;
            if k > 1000 {
                break; // never reached in practice (the paper: "almost always 1"); a guard against NaN input
            }
        }
        a - f64::from(k) * tau
    };
    let mut fa = ff(big_a);
    let mut fb = ff(big_b);
    if let Some(t) = trace.as_deref_mut() {
        t.iterations.push([big_a, big_b, fa, fb]);
    }
    let mut guard = 0;
    while (big_b - big_a).abs() > cfg.epsilon && guard < 1000 {
        let c = big_a + (big_a - big_b) * fa / (fb - fa);
        let fc = ff(c);
        if fc * fb <= 0.0 {
            big_a = big_b;
            fa = fb;
        } else {
            fa /= 2.0;
        }
        big_b = c;
        fb = fc;
        guard += 1;
        if let Some(t) = trace.as_deref_mut() {
            t.iterations.push([big_a, big_b, fa, fb]);
        }
    }
    let sigma_new = (big_a / 2.0).exp();
    // Step 6.
    let phi_star = (phi2 + sigma_new * sigma_new).sqrt().min(cfg.max_rd / SCALE);
    // Step 7.
    let phi_new = 1.0 / (1.0 / (phi_star * phi_star) + 1.0 / v).sqrt();
    let mu_new = mu + phi_new * phi_new * sum;
    if let Some(t) = trace {
        t.mu = mu;
        t.phi = phi;
        t.v = v;
        t.delta = delta;
        t.k = k;
        t.sigma = sigma_new;
        t.phi_star = phi_star;
        t.phi_new = phi_new;
        t.mu_new = mu_new;
    }
    // Step 8.
    Rating { r: SCALE * mu_new + 1500.0, rd: SCALE * phi_new, vol: sigma_new }
}

/// One rated game: `a` scored `score_a` against `b` (1 a win, 0.5 a draw, 0 a loss, or a fraction: a two-leg pair's
/// points over its legs). `key` orders the sums; it names the game's source records.
#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub class: String,
    pub event: String,
    pub period: u64,
    pub a: String,
    pub b: String,
    pub score_a: f64,
    pub key: String,
}

/// An entrant's rating in one class, with how it got there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub rating: Rating,
    pub games: u64,
    /// The first and the last period in which it played.
    pub first_period: u64,
    pub last_period: u64,
    pub pinned: bool,
}

/// The ratings of one class.
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub cfg: Config,
    pub entries: BTreeMap<String, Entry>,
    /// The next period to be rated.
    pub next_period: Option<u64>,
}

impl Book {
    pub fn new(cfg: Config) -> Book {
        Book { cfg, entries: BTreeMap::new(), next_period: None }
    }

    /// Holds an anchor at a fixed rating: it is never updated, and others are rated against this value.
    pub fn pin(&mut self, id: &str, r: f64, rd: f64) {
        let e = self.entries.entry(id.to_string()).or_insert(Entry {
            rating: Rating { r, rd, vol: self.cfg.initial.vol },
            games: 0,
            first_period: u64::MAX,
            last_period: 0,
            pinned: true,
        });
        e.rating = Rating { r, rd, vol: self.cfg.initial.vol };
        e.pinned = true;
    }

    /// The rating used for `id` now (the initial one if it has never played).
    pub fn rating(&self, id: &str) -> Rating {
        self.entries.get(id).map_or(self.cfg.initial, |e| e.rating)
    }

    pub fn is_provisional(&self, id: &str) -> bool {
        self.rating(id).rd > self.cfg.provisional_rd
    }

    /// The rating a new entrant enters with in `period` (see [`Config::enter_at_median`]).
    pub fn entry_rating(&self, period: u64) -> Rating {
        if !self.cfg.enter_at_median {
            return self.cfg.initial;
        }
        let mut rs: Vec<f64> = self
            .entries
            .values()
            .filter(|e| {
                !e.pinned && e.games > 0 && e.rating.rd <= self.cfg.provisional_rd && e.last_period + 1 >= period
            })
            .map(|e| e.rating.r)
            .collect();
        if rs.is_empty() {
            return self.cfg.initial;
        }
        Rating { r: crate::ledger::median(&mut rs), ..self.cfg.initial }
    }

    /// Rates one period: all of `games` are taken as simultaneous (each player is rated against the others' ratings
    /// at the start of the period); everyone already in the book who did not play has only the deviation grow.
    /// Players enter the book with their first game. Games of another period than `period` are a programming error.
    pub fn rate_period(&mut self, period: u64, games: &[&Game]) {
        let mut by_player: BTreeMap<&str, Vec<(&str, &str, f64)>> = BTreeMap::new();
        for gm in games {
            assert_eq!(gm.period, period, "Book::rate_period: a game of another period");
            by_player.entry(&gm.a).or_default().push((&gm.key, &gm.b, gm.score_a));
            by_player.entry(&gm.b).or_default().push((&gm.key, &gm.a, 1.0 - gm.score_a));
        }
        let entry_rating = self.entry_rating(period);
        let pre = |id: &str| self.entries.get(id).map_or(entry_rating, |e| e.rating);
        let mut new: BTreeMap<String, Entry> = BTreeMap::new();
        for (id, list) in by_player.iter_mut() {
            list.sort_by(|x, y| x.0.cmp(y.0).then(x.1.cmp(y.1)).then(x.2.total_cmp(&y.2)));
            let old = self.entries.get(*id).copied();
            let entry = old.unwrap_or(Entry {
                rating: entry_rating,
                games: 0,
                first_period: period,
                last_period: period,
                pinned: false,
            });
            let rating = if entry.pinned {
                entry.rating
            } else {
                let opp: Vec<(Rating, f64)> = list.iter().map(|&(_, o, s)| (pre(o), s)).collect();
                update(&self.cfg, entry.rating, &opp)
            };
            new.insert(
                id.to_string(),
                Entry {
                    rating,
                    games: entry.games + list.len() as u64,
                    first_period: entry.first_period.min(period),
                    last_period: period,
                    pinned: entry.pinned,
                },
            );
        }
        for (id, e) in self.entries.iter_mut() {
            if let Some(n) = new.remove(id) {
                *e = n;
            } else if !e.pinned && e.games > 0 {
                e.rating = idle(&self.cfg, e.rating);
            }
        }
        self.entries.append(&mut new);
        self.next_period = Some(period + 1);
    }

    /// Rates every period from the book's next one (or the first game's) through `last` (inclusive), each with its
    /// games: a period without games still grows the deviations.
    pub fn rate_through(&mut self, games: &[Game], last: u64) {
        let mut by_period: BTreeMap<u64, Vec<&Game>> = BTreeMap::new();
        for gm in games {
            by_period.entry(gm.period).or_default().push(gm);
        }
        let Some(start) = self.next_period.or_else(|| by_period.keys().next().copied()) else { return };
        for p in start..=last {
            let gs = by_period.remove(&p).unwrap_or_default();
            self.rate_period(p, &gs);
        }
    }
}
