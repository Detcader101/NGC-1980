//! The arena's ladder and tournaments (`docs/ngc1980/ARENA.md`, "The ladder and tournaments"; brief
//! `docs/ngc1980/native-briefs/ladder1.md`; findings `docs/ngc1980/findings/native-ladder.md`).
//!
//! **Not a port, and no simulation inside.** This crate knows entrants, match records, ratings, pairings and
//! standings. A tournament's table is rebuilt from its records alone, so that it can always be checked.
//!
//! - [`record`]: the records as data (entrant, event, result), canonical JSON that keeps unknown fields.
//! - [`glicko2`]: the rating (Glickman's Glicko-2), in explicit periods, per (entrant, class).
//! - [`ledger`]: records checked and sorted; results turned into games; the plain score numbers.
//! - [`formats`]: the trial league, the round robin with both legs, the Swiss system, the standing ladder.
//! - [`standings`]: the table, as Markdown and JSON, per event and combined, per pool and all together.

pub mod formats;
pub mod glicko2;
pub mod ledger;
pub mod record;
pub mod rng;
pub mod standings;

/// The defaults, each argued by the simulated tournaments (findings, "Defaults": the table behind every number).
pub mod defaults {
    /// A rating is provisional while its deviation is above this.
    pub const PROVISIONAL_RD: f64 = 110.0;
    /// Attempts an entrant gets on each seed of a trial league.
    pub const TRIAL_ATTEMPTS: u32 = 3;
    /// Seeds of a trial league.
    pub const TRIAL_SEEDS: u32 = 8;
    /// The standing ladder: a pair is rated against each other at most this many times a period.
    pub const LADDER_PAIR_CAP: u32 = 2;
    /// The standing ladder: the base of the rating window (plus both deviations).
    pub const LADDER_WINDOW: f64 = 200.0;
    /// Rounds of a Swiss tournament of `n` entrants: ceil(log2 n) + 2 (6 for 16: findings, "Defaults").
    pub fn swiss_rounds(n: usize) -> u32 {
        let mut r = 0;
        while (1usize << r) < n {
            r += 1;
        }
        r + 2
    }
    /// New entrants enter at the settled field's median rating (not 1500).
    pub const ENTER_AT_MEDIAN: bool = true;
}
