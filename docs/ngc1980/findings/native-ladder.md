# Findings: ngc/native-ladder (the arena's ladder and tournaments: records, Glicko-2, pairings, standings)

### State (rewritten at every commit)
- **ladder1** (ngc/native-ladder1 from ngc/native 5f67ea02; brief `native-briefs/ladder1.md`). Crate `native/crates/ngc-ladder`.
- Done: goals 1-7 (records, Glicko-2 with Glickman's example, results into games, four formats, standings, simulated
  tournaments and the defaults they argue, the recorder's record and the runner's calls). `cargo test -j 2 -p ngc-ladder`:
  17 passed; fmt and clippy clean. Every number below is in this file (the scratchpad is not needed).
- Next (for a successor): "Improvements" 1-4 (trial games overconfident, tau, drift of learning entrants, team matches);
  the runner (a later job) builds on "Goal 7".
- Do not trip over: `Config::default()` enters new entrants at the field's median (a departure; `enter_at_median: false`
  gives the paper). The crate depends on `serde_json` only: keep it so.

## Glicko-2: the source

Mark E. Glickman, "Example of the Glicko-2 system", Boston University, dated March 22, 2022, fetched 2026-11-23 from
`https://www.glicko.net/glicko/glicko2.pdf` (the brief's `http://` address answers 301 to that one; 124,065 bytes, PDF 1.5).
The procedure (steps 1-8; step 5 is the Illinois-algorithm volatility iteration "revised as of February 22, 2012") and the
worked example, with the precision the paper prints:

| Quantity | Paper |
|---|---|
| input | r 1500, RD 200, sigma 0.06, tau 0.5; opponents 1400/30 (win), 1550/100 (loss), 1700/300 (loss) |
| mu, phi | 0, 1.1513 |
| mu_j / phi_j / g / E | -0.5756 / 0.1727 / 0.9955 / 0.639; 0.2878 / 0.5756 / 0.9531 / 0.432; 1.1513 / 1.7269 / 0.7242 / 0.303 |
| v | 1.7785 |
| Delta | -0.4834 |
| A, B start | -5.62682, -6.12682 (k = 1); fA = -0.00053567, fB = 1.999675 |
| iteration 1 | A -5.62682, B -5.62696, fA -0.00026784, fB 0.000000015238 |
| iteration 2 | A -5.62696, B -5.62696 |
| sigma' | 0.05999 |
| phi* | 1.152862 |
| phi', mu' | 0.8722, -0.2069 |
| r', RD' | **1464.06, 151.52** |

Other statements of the paper used: unrated players start at 1500 / 350 / 0.06; tau "between 0.3 and 1.2"; epsilon
0.000001; a player who does not compete in a period has only step 6: phi' = sqrt(phi^2 + sigma^2); the system "works best when
the number of games in a rating period is moderate to large, say an average of at least 10-15 games per player".

**Our unrounded values** (pinned in `tests/glicko2.rs`): r' = 1464.0506705393013, RD' = 151.51652412385727, sigma' =
0.059995984286488495; v = 1.7789770897, Delta = -0.4839332610, phi* = 1.1528546896, phi' = 0.8721991881, mu' =
-0.2069409667; step 5 converges in two iterations as in the paper (A -5.626821433520073 -> -5.626955295116755).
**Where they differ from the paper, the paper rounds, not the method**: it computes v from E to three decimals (its own
inputs, 0.9955 / 0.639 ..., give 1.7785 exactly as printed; the unrounded v is 1.77898, +0.027 %), Delta likewise (-0.4834
vs -0.48393, +0.11 %), phi* from phi = 1.1513 (1.152862 vs 1.152855), r' from mu' = -0.2069 (1464.06 vs 1464.0507), and it
prints sigma' cut, not rounded (0.0599960 -> 0.05999). The test checks both: the paper's arithmetic from its printed inputs
reproduces its printed values, and our values lie within that rounding (0.12 % relative for v, Delta, fA, fB; the rest to
the printed precision; r' to 0.01 because mu' is printed to 0.0001).

## Goal 1: the records

Three record types, each one JSON object with `"record"` and `"format": 1` (`src/record.rs`). **Canonical form**: keys
sorted, two-space indentation, final newline, numbers as serde_json prints them (shortest round trip; the workspace's
`float_roundtrip` makes reading exact). Write, read, write gives the same bytes (`tests/records.rs`). **Unknown fields are
kept** at every level (the record, `declares`, each seat, `delay`, `cost`, `outcome`) and written back. A record of a newer
format is refused (it could be misread). Optional fields are absent when empty (null reads as absent).

One of each, as written (`cargo test -p ngc-ladder --test records print_one_of_each -- --nocapture`):

```json
{
  "declares": {
    "harness": "ngc-arena-harness",
    "harness_version": "1.0.0",
    "model": "claude-haiku-5-5",
    "model_version": "2026-10",
    "settings": {
      "decisions_per_s": 2,
      "max_tokens": 256
    }
  },
  "format": 1,
  "id": "haiku-5-5-h1",
  "kind": "verified_agent",
  "name": "Claude Haiku 5.5 (arena harness 1)",
  "record": "entrant"
}
{
  "better": "higher",
  "class": "e1-delivery",
  "draw_margin": 5.0,
  "format": 1,
  "id": "e1-uh1h-delivery",
  "kind": "trial",
  "name": "E1: UH-1H delivery",
  "record": "event",
  "rules": "e1-delivery/1"
}
{
  "attempt": 1,
  "build": "5f67ea02",
  "digest": "863c0c7dd4bb8aea",
  "entrants": [
    {
      "cost": {
        "tokens_in": 51200,
        "tokens_out": 3900,
        "usd": 0.0142
      },
      "delay": {
        "actions_per_min": 88.5,
        "median_ms": 640.0,
        "p95_ms": 1210.0
      },
      "entrant": "haiku-5-5-h1",
      "parts": {
        "delivered": 500.0,
        "over_torque_s": -25.0,
        "time_penalty": -62.5
      },
      "score": 412.5,
      "side": "solo"
    }
  ],
  "event": "e1-uh1h-delivery",
  "format": 1,
  "id": "t1-e1-haiku-5-5-h1-s42-a1",
  "length_s": 287.25,
  "outcome": {
    "reason": "landed on the pad"
  },
  "period": 0,
  "record": "result",
  "replay": "replays/t1/e1-haiku-5-5-h1-s42-a1.ngcrep",
  "rules": "e1-delivery/1",
  "seed": 42,
  "status": "complete",
  "tournament": "t1"
}
```

Fields: **entrant** `id` (stable: ratings are keyed by it; a new model or harness version is a new id), `name`, `kind`
(`person` / `verified_agent` / `open_agent` / `anchor`), `declares` (`model`, `model_version`, `harness`,
`harness_version`, `settings` free key-value), `pin` (anchors only: `{rating, rd}`, the fixed place on the scale).
**event** `id`, `name`, `class` (the rating class; defaults to the id), `kind` (`trial` / `match`), `rules` (version),
`better` (`higher` / `lower`), `draw_margin`, `sides` (a match's side names). **result** `id` (unique), `event`, `rules`
(must equal the event's, or the record is rejected), `seed`, `build`, `period` (the rating period, set by the runner),
`tournament`, `pairing` + `leg` + `legs` (a match's legs), `attempt` (a trial's), `status` (`complete` / `void`: a void
record is kept and shown, never rated), `entrants` (seats: `entrant`, `side`, `score`, `parts`, `delay` {`median_ms`,
`p95_ms`, `actions_per_min`}, `cost` {`usd`, `tokens_in`, `tokens_out`}), `outcome` {`winner` (a side; absent = a draw, or
a trial), `reason`}, `length_s` (simulated seconds), `digest` (the simulation's at the end), `replay` (where).

**The ledger** (`src/ledger.rs`) is a pure function of the *set* of records: an exact duplicate counts once; two different
records under one id are a conflict and every copy is rejected (choosing one would depend on reading order); a result is
rejected for an unknown event or entrant, a rules mismatch, an entrant seated twice, a trial without exactly one seat and an
attempt, a match with fewer than two sides or a side or winner not the event's, a pairing record without `leg`/`legs`, or
legs of one pairing that disagree (seed, period, entrants, legs, a leg twice). Rejections are listed with the reason.

**Against `ngc-modes`' `MatchRecord`.** It does not exist yet: `ngc/native-modes2` (one commit past `ngc/native`, c5f3afbd)
has goal 3 `MatchRecord` as "Next"; its brief lists the fields. The mapping, for the adapter (a later job):

| MatchRecord (modes2 brief, goal 3) | ResultRecord | Note |
|---|---|---|
| the build's hash | `build` | |
| the definition's hash | `rules` | e.g. `"advance/<definition hash>"`: a changed definition is a new rules version |
| the seed | `seed` | |
| each zone's takes with their times | kept under an extra field (e.g. `"zones"`) | not read by this crate |
| the score table by side | `entrants[].score`, `entrants[].parts` | one seat per side's commander (E2); parts = the side's counts by cause |
| ... by man or squad, every event counted | an extra field (e.g. `"score_table"`) | kept, not rated |
| the outcome and why | `outcome.winner`, `outcome.reason` | |
| the match's length | `length_s` | |
| the war's digest at the end | `digest` | |
| (not in MatchRecord) | `id`, `event`, `period`, `tournament`, `pairing`/`leg`/`legs`, entrants with sides, `delay`, `cost`, `replay`, `status` | the runner adds them |

## Goal 2: ratings (Glicko-2)

`src/glicko2.rs`: steps 1-8 in the paper's order (`update`, `update_traced`), the idle step 6 (`idle`), and a `Book` per
class: `rate_period(period, games)` rates all games of a period as simultaneous (everyone against the others' ratings at
the period's start); everyone in the book who did not play has only the deviation grow; `rate_through(games, last)` walks
every period from the first through `last`, so a period with no games still grows deviations. A rating belongs to
(entrant, class): `standings::rate` keeps one book per event class and a combined one over all games. **Provisional** while
RD > `Config::provisional_rd` (110, "Defaults"). **Anchors** with a `pin` are held at it (never updated; others are rated
against the pinned value). **Determinism**: each player's sums run over its games sorted by (game key, opponent id), books
are `BTreeMap`s: the same records in any order give bit-identical ratings (`tests/glicko2.rs` with three games shuffled;
`tests/standings.rs` with the JSON's full-precision ratings over shuffled records and shuffled directory listings).

## Goal 3: from results to games, and what is published beside the rating

- **A match**: the legs of a pairing are one unit; for every two entrants on different sides each leg gives the first 1 /
  0.5 / 0 (its side won / a draw or a third side won / lost); the game's score is the mean over the legs (0, 0.25, 0.5,
  0.75, 1). A pairing is rated only when all its legs are in (pending ones are listed). A record without a pairing is a
  game by itself.
- **A trial**: per (event, period, seed), each entrant's attempts are reduced to their **median**; every two entrants are
  one game, won by the better median, a draw inside the event's `draw_margin`.
- **What that throws away**: the size of a win (a crash and a near miss lose alike; a seed won by 1 point counts as one
  won by 300). **Published beside the rating** (`ScoreStats`, per entrant and event, complete records only): attempts
  `n`, mean, median, sample SD, a 95 % interval for the mean, and per seed the attempts, median, min and max.
  **The interval**: Student's t, mean +- t(0.975, n - 1) s / sqrt(n) (table for 1-30 degrees of freedom, then linear in
  1/df through 40, 60, 120, infinity); none below two attempts. It treats attempts as independent; in a trial league every
  entrant has the same seeds, so two entrants' intervals compare like with like. Scores of different events are not on one
  scale, so the combined table has no score columns.
- **Measured cost of games from medians** (experiment B below): with one attempt a seed the Glicko-2 order from the seed
  games recovers the true order better than the sum of scores (Spearman 0.887 vs 0.701 at 8 seeds: a crash costs one game,
  not 100 points); with three attempts both are close (0.938 vs 0.904).
- **A caution measured in B**: one league gives every entrant many correlated games (12 entrants x 8 seeds = 88 games each
  from 24 runs), and Glicko-2 takes them as independent: RD after one league is 55 (8 seeds), 45 (12 seeds). The rating's
  uncertainty is understated for trials; see "Improvements".

## Goal 4: formats and pairings (`src/formats.rs`)

Head-to-head formats play **every pairing as two legs on one seed with the sides swapped**; a pair's points are the sum
over its legs (a leg 1 / 0.5 / 0), so 0 to 2. Ids: pairing `"{tournament}/r{round}/{a}~{b}"`, leg record `"<pairing>/l{leg}"`,
trial slot `"{tournament}/{entrant}/s{seed}/a{attempt}"`. Nothing is remembered between calls: every format's state is its
configuration plus the ledger, so a tournament resumes from its records.

| Format | Next round | Table and tie-breaks |
|---|---|---|
| **Trial league** (`TrialLeague`) | `schedule()`: attempt 1 on every seed before attempt 2; on one (attempt, seed) the entrants in an order seeded by (tournament seed, seed, attempt). `owed(ledger)`: the slots without a complete record (a void attempt is owed again). | `table(ledger)`: per seed the median of the attempts and their range; total = sum of the per-seed medians (with the event's direction); ties: seed points (pairwise wins of medians over the seeds), then the lot. |
| **Round robin, both legs** (`RoundRobin`) | `round(r)`: circle method over an order shuffled from the tournament seed; round r on `seeds[(r-1) % len]`; who takes the first side in leg 1 alternates with the round; an odd count sits one out a round. `rounds()` = n - 1 (n even) or n. | `table(ledger)`: points; then head-to-head (points among those tied on points), Sonneborn-Berger (sum of points taken from each opponent x that opponent's points), pairs won, score margin (sum over legs of own score - the opponent's), the lot. |
| **Swiss** (`Swiss`) | `next_round(ledger)`: the first round not finished, or None. Rounds are replayed from the records (`rounds_through`), each using only earlier results, so byes need no state. **Pairing rule (Monrad with backtracking)**: order by points, then seeding (the entrants list, strongest first, e.g. by rating); odd count: the lowest-ordered entrant without a bye sits out (worth `SWISS_BYE_POINTS` = 1, a drawn pair's worth); the first unpaired meets the next one it has not met, recursively, undoing the last choice when someone is left without an unmet opponent. **No pair twice**: a round that cannot be paired without a rematch is an error, not a rematch. Neighbours (1-2, 3-4) rather than Dutch halves (1-5, 2-6) because the purpose is a ranking, not a prize. | `table(ledger)`: points (byes included); then Buchholz (sum of opponents' points; a bye counts nothing), Sonneborn-Berger, pairs won, score margin, the lot. |
| **Standing ladder** (`Ladder`) | `next_round(book, free, counts, round, seed)`: in an order seeded per round, each unpaired entrant meets the nearest in rating among those eligible, unpaired and under the pair cap (ties: lower id); the rest sit out. **Who may play whom**: abs(r_a - r_b) <= `window` (200) + RD_a + RD_b (a new entrant, RD 350, within 900 points; two settled at RD 50, within 300). **Pair cap**: at most `pair_cap` (2) pairings a pair a period, counted by `pair_counts(ledger, period, in_flight)` from the ledger plus pairings started and not yet recorded. `anchor_round(book, entrants, anchors, round, seed)`: every non-anchor meets the anchor nearest its rating once (no window, no cap: a script plays any number of sessions at once). | The rating list (`standings`). |

The lot (`lot(tseed, entrant)`) is a fixed number per (tournament seed, entrant): the last tie-break everywhere.
`blank_leg` / `blank_slot` give the record a runner fills for a leg or a slot (ids, seed, sides, seats set).

## Goal 5: standings (`src/standings.rs`, `examples/table.rs`)

`build(ledger, cfg)` rates (`rate`) and makes one table per scope (combined, then each event) and pool (all, people,
verified, open, anchors; an empty pool is left out). A row: rank, entrant, kind, declares, rating +- RD with P
(provisional) or A (anchor, pinned), games, W-D-L (a game's score above 0.5 is a win), per event the score numbers of goal 3,
the delay profile (median of the records' medians, median of their p95s, mean actions a minute), the cost (sum and count of
records that reported one). Rows by rating, then RD, then id. Then the rejected records and the pending pairings.
`to_markdown()` and `to_json()` (canonical through `record::canonical`). **A pure function of the records**: `tests/
standings.rs` writes 100-odd records to files, rebuilds the Markdown and the JSON twice, from five shuffled file listings and
from the records shuffled in memory: the same bytes each time.

The whole table of a simulated mixed tournament (`simulate --write <dir>`: 2 people, 3 verified agents, 2 open agents, 2
pinned anchors; an E1 trial league of 4 seeds x 3 attempts in period 1 with one void attempt; an E2 Swiss of 4 rounds in
periods 2-5 among all nine, byes; one leg of a fifth-round pairing in flight; one record of an old rules version), then
`cargo run -j 2 -p ngc-ladder --example table -- <dir>`:

```text
# Standings

117 results (1 void), 1 rejected, 1 pairings pending; rating periods through 6. Glicko-2, tau 0.5; a rating is provisional (P) while its deviation is above 110; an anchor's rating is pinned (A).

## combined: all

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|
| 1 | haiku-5-5-h1 | verified_agent | claude-haiku-5-5 2026-10 / ngc-arena-harness 1.0.0 | 1748 +- 93 | 28 | 17-8-3 | 656 / 1379 | 85.0 | 0.2679 (20) |
| 2 | anchor-default | anchor | war commander doctrine DEFAULT | 1700 +- 30 A | 4 | 2-2-0 | 3 / 6 | 360.0 | - |
| 3 | jay | person | - | 1655 +- 98 | 27 | 16-5-6 | 262 / 552 | 70.0 | - |
| 4 | kim | person | - | 1618 +- 92 | 28 | 13-8-7 | 258 / 543 | 70.0 | - |
| 5 | anchor-balanced | anchor | war commander doctrine BALANCED | 1500 +- 30 A | 4 | 1-2-1 | 3 / 6 | 360.0 | - |
| 6 | small-a-h1 | verified_agent | small-model-a 2026-10 / ngc-arena-harness 1.0.0 | 1488 +- 96 | 27 | 10-7-10 | 676 / 1418 | 85.0 | 0.2442 (18) |
| 7 | open-pid-2 | open_agent | own harness: PID autopilot | 1456 +- 94 | 28 | 8-7-13 | 640 / 1344 | 85.0 | - |
| 8 | open-llm-1 | open_agent | own harness: LLM + inner loop | 1308 +- 96 | 27 | 6-5-16 | 633 / 1328 | 85.0 | - |
| 9 | small-b-h1 | verified_agent | small-model-b 2026-10 / ngc-arena-harness 1.0.0 | 1199 +- 98 | 27 | 3-4-20 | 660 / 1386 | 85.0 | 0.2432 (18) |

## combined: people

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|
| 1 | jay | person | - | 1655 +- 98 | 27 | 16-5-6 | 262 / 552 | 70.0 | - |
| 2 | kim | person | - | 1618 +- 92 | 28 | 13-8-7 | 258 / 543 | 70.0 | - |

## combined: verified

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|
| 1 | haiku-5-5-h1 | verified_agent | claude-haiku-5-5 2026-10 / ngc-arena-harness 1.0.0 | 1748 +- 93 | 28 | 17-8-3 | 656 / 1379 | 85.0 | 0.2679 (20) |
| 2 | small-a-h1 | verified_agent | small-model-a 2026-10 / ngc-arena-harness 1.0.0 | 1488 +- 96 | 27 | 10-7-10 | 676 / 1418 | 85.0 | 0.2442 (18) |
| 3 | small-b-h1 | verified_agent | small-model-b 2026-10 / ngc-arena-harness 1.0.0 | 1199 +- 98 | 27 | 3-4-20 | 660 / 1386 | 85.0 | 0.2432 (18) |

## combined: open

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|
| 1 | open-pid-2 | open_agent | own harness: PID autopilot | 1456 +- 94 | 28 | 8-7-13 | 640 / 1344 | 85.0 | - |
| 2 | open-llm-1 | open_agent | own harness: LLM + inner loop | 1308 +- 96 | 27 | 6-5-16 | 633 / 1328 | 85.0 | - |

## combined: anchors

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|
| 1 | anchor-default | anchor | war commander doctrine DEFAULT | 1700 +- 30 A | 4 | 2-2-0 | 3 / 6 | 360.0 | - |
| 2 | anchor-balanced | anchor | war commander doctrine BALANCED | 1500 +- 30 A | 4 | 1-2-1 | 3 / 6 | 360.0 | - |

## e1-delivery: all

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Score n | Mean | Median | SD | 95 % CI | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | haiku-5-5-h1 | verified_agent | claude-haiku-5-5 2026-10 / ngc-arena-harness 1.0.0 | 1758 +- 104 | 24 | 16-5-3 | 12 | 106.6 | 103.5 | 9.3 | 100.7 to 112.5 | 659 / 1384 | 85.0 | 0.1606 (12) |
| 2 | jay | person | - | 1718 +- 104 | 24 | 15-5-4 | 12 | 101.2 | 104.0 | 6.0 | 97.5 to 105.0 | 260 / 546 | 70.0 | - |
| 3 | kim | person | - | 1599 +- 104 | 24 | 11-7-6 | 12 | 99.3 | 101.0 | 7.2 | 94.8 to 103.9 | 262 / 550 | 70.0 | - |
| 4 | small-a-h1 | verified_agent | small-model-a 2026-10 / ngc-arena-harness 1.0.0 | 1500 +- 104 | 24 | 9-6-9 | 12 | 96.8 | 98.0 | 8.1 | 91.7 to 102.0 | 646 / 1356 | 85.0 | 0.1627 (12) |
| 5 | open-pid-2 | open_agent | own harness: PID autopilot | 1381 +- 104 | 24 | 7-4-13 | 12 | 98.1 | 97.5 | 8.7 | 92.6 to 103.6 | 640 / 1344 | 85.0 | - |
| 6 | open-llm-1 | open_agent | own harness: LLM + inner loop | 1341 +- 104 | 24 | 6-4-14 | 11 | 97.2 | 97.0 | 11.8 | 89.3 to 105.1 | 656 / 1378 | 85.0 | - |
| 7 | small-b-h1 | verified_agent | small-model-b 2026-10 / ngc-arena-harness 1.0.0 | 1203 +- 104 | 24 | 3-3-18 | 12 | 85.3 | 91.5 | 27.7 | 67.7 to 102.9 | 650 / 1363 | 85.0 | 0.1645 (12) |

## e1-delivery: people

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Score n | Mean | Median | SD | 95 % CI | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | jay | person | - | 1718 +- 104 | 24 | 15-5-4 | 12 | 101.2 | 104.0 | 6.0 | 97.5 to 105.0 | 260 / 546 | 70.0 | - |
| 2 | kim | person | - | 1599 +- 104 | 24 | 11-7-6 | 12 | 99.3 | 101.0 | 7.2 | 94.8 to 103.9 | 262 / 550 | 70.0 | - |

## e1-delivery: verified

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Score n | Mean | Median | SD | 95 % CI | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | haiku-5-5-h1 | verified_agent | claude-haiku-5-5 2026-10 / ngc-arena-harness 1.0.0 | 1758 +- 104 | 24 | 16-5-3 | 12 | 106.6 | 103.5 | 9.3 | 100.7 to 112.5 | 659 / 1384 | 85.0 | 0.1606 (12) |
| 2 | small-a-h1 | verified_agent | small-model-a 2026-10 / ngc-arena-harness 1.0.0 | 1500 +- 104 | 24 | 9-6-9 | 12 | 96.8 | 98.0 | 8.1 | 91.7 to 102.0 | 646 / 1356 | 85.0 | 0.1627 (12) |
| 3 | small-b-h1 | verified_agent | small-model-b 2026-10 / ngc-arena-harness 1.0.0 | 1203 +- 104 | 24 | 3-3-18 | 12 | 85.3 | 91.5 | 27.7 | 67.7 to 102.9 | 650 / 1363 | 85.0 | 0.1645 (12) |

## e1-delivery: open

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Score n | Mean | Median | SD | 95 % CI | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | open-pid-2 | open_agent | own harness: PID autopilot | 1381 +- 104 | 24 | 7-4-13 | 12 | 98.1 | 97.5 | 8.7 | 92.6 to 103.6 | 640 / 1344 | 85.0 | - |
| 2 | open-llm-1 | open_agent | own harness: LLM + inner loop | 1341 +- 104 | 24 | 6-4-14 | 11 | 97.2 | 97.0 | 11.8 | 89.3 to 105.1 | 656 / 1378 | 85.0 | - |

## e2-command: all

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Score n | Mean | Median | SD | 95 % CI | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | anchor-default | anchor | war commander doctrine DEFAULT | 1700 +- 30 A | 4 | 2-2-0 | 8 | 7.8 | 10.0 | 3.2 | 5.0 to 10.5 | 3 / 6 | 360.0 | - |
| 2 | haiku-5-5-h1 | verified_agent | claude-haiku-5-5 2026-10 / ngc-arena-harness 1.0.0 | 1658 +- 183 P | 4 | 1-3-0 | 9 | 6.6 | 10.0 | 4.2 | 3.3 to 9.8 | 635 / 1334 | 85.0 | 0.1073 (8) |
| 3 | kim | person | - | 1632 +- 180 P | 4 | 2-1-1 | 8 | 7.2 | 8.0 | 3.2 | 4.6 to 9.9 | 249 / 523 | 70.0 | - |
| 4 | open-pid-2 | open_agent | own harness: PID autopilot | 1606 +- 181 P | 4 | 1-3-0 | 8 | 7.2 | 8.0 | 3.2 | 4.6 to 9.9 | 658 / 1383 | 85.0 | - |
| 5 | anchor-balanced | anchor | war commander doctrine BALANCED | 1500 +- 30 A | 4 | 1-2-1 | 8 | 6.8 | 6.0 | 3.0 | 4.3 to 9.2 | 3 / 6 | 360.0 | - |
| 6 | small-a-h1 | verified_agent | small-model-a 2026-10 / ngc-arena-harness 1.0.0 | 1493 +- 211 P | 3 | 1-1-1 | 6 | 6.5 | 6.5 | 3.8 | 2.5 to 10.5 | 691 / 1450 | 85.0 | 0.0815 (6) |
| 7 | jay | person | - | 1388 +- 220 P | 3 | 1-0-2 | 7 | 4.6 | 3.0 | 3.9 | 1.0 to 8.1 | 276 / 578 | 70.0 | - |
| 8 | open-llm-1 | open_agent | own harness: LLM + inner loop | 1252 +- 211 P | 3 | 0-1-2 | 6 | 4.2 | 3.0 | 2.9 | 1.2 to 7.2 | 602 / 1265 | 85.0 | - |
| 9 | small-b-h1 | verified_agent | small-model-b 2026-10 / ngc-arena-harness 1.0.0 | 1212 +- 217 P | 3 | 0-1-2 | 6 | 4.2 | 3.0 | 2.9 | 1.2 to 7.2 | 662 / 1390 | 85.0 | 0.0787 (6) |

## e2-command: people

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Score n | Mean | Median | SD | 95 % CI | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | kim | person | - | 1632 +- 180 P | 4 | 2-1-1 | 8 | 7.2 | 8.0 | 3.2 | 4.6 to 9.9 | 249 / 523 | 70.0 | - |
| 2 | jay | person | - | 1388 +- 220 P | 3 | 1-0-2 | 7 | 4.6 | 3.0 | 3.9 | 1.0 to 8.1 | 276 / 578 | 70.0 | - |

## e2-command: verified

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Score n | Mean | Median | SD | 95 % CI | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | haiku-5-5-h1 | verified_agent | claude-haiku-5-5 2026-10 / ngc-arena-harness 1.0.0 | 1658 +- 183 P | 4 | 1-3-0 | 9 | 6.6 | 10.0 | 4.2 | 3.3 to 9.8 | 635 / 1334 | 85.0 | 0.1073 (8) |
| 2 | small-a-h1 | verified_agent | small-model-a 2026-10 / ngc-arena-harness 1.0.0 | 1493 +- 211 P | 3 | 1-1-1 | 6 | 6.5 | 6.5 | 3.8 | 2.5 to 10.5 | 691 / 1450 | 85.0 | 0.0815 (6) |
| 3 | small-b-h1 | verified_agent | small-model-b 2026-10 / ngc-arena-harness 1.0.0 | 1212 +- 217 P | 3 | 0-1-2 | 6 | 4.2 | 3.0 | 2.9 | 1.2 to 7.2 | 662 / 1390 | 85.0 | 0.0787 (6) |

## e2-command: open

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Score n | Mean | Median | SD | 95 % CI | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | open-pid-2 | open_agent | own harness: PID autopilot | 1606 +- 181 P | 4 | 1-3-0 | 8 | 7.2 | 8.0 | 3.2 | 4.6 to 9.9 | 658 / 1383 | 85.0 | - |
| 2 | open-llm-1 | open_agent | own harness: LLM + inner loop | 1252 +- 211 P | 3 | 0-1-2 | 6 | 4.2 | 3.0 | 2.9 | 1.2 to 7.2 | 602 / 1265 | 85.0 | - |

## e2-command: anchors

| # | Entrant | Kind | Declares | Rating | Games | W-D-L | Score n | Mean | Median | SD | 95 % CI | Delay median / p95 ms | Actions / min | Cost USD (records) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | anchor-default | anchor | war commander doctrine DEFAULT | 1700 +- 30 A | 4 | 2-2-0 | 8 | 7.8 | 10.0 | 3.2 | 5.0 to 10.5 | 3 / 6 | 360.0 | - |
| 2 | anchor-balanced | anchor | war commander doctrine BALANCED | 1500 +- 30 A | 4 | 1-2-1 | 8 | 6.8 | 6.0 | 3.0 | 4.3 to 9.2 | 3 / 6 | 360.0 | - |

## Rejected records

- result demo-old-rules: rules e2/0 but the event's are e2/1

## Pairings pending

- e2-command demo-swiss/r5/jay~haiku-5-5-h1: 1 of 2 legs in
```

## Goal 6: proof by simulated tournaments (`examples/simulate.rs`)

`nice -n 19 cargo run -j 2 -p ngc-ladder --release --example simulate -- --reps 200` (seed 20261123; 33 s on this PC, one
thread). Every tournament goes through the crate's own calls (records -> ledger -> formats -> ratings) except C and E,
which call `glicko2::update` / `Book` / `Ladder` directly. **The truth model is assumed, not measured**: a leg is won by
the first side with probability 1 / (1 + 10^(-(s_x - s_y + 50) / 400)) (50 points for the first side), 10 % of legs drawn;
a trial attempt scores 100 + 10 q + 4 (entrant x seed) - 10 (seed difficulty) + 8 (noise), all standard normal, and 5 % of
attempts crash to 0. The defaults are as good as that model.

### A. Head-to-head: 16 entrants (true strength 1500 + 200 N(0,1)), two legs a pairing, 200 tournaments

| Format | Rounds (pairings each) | Table: Spearman | Table: true best 1st | Glicko-2: Spearman | Glicko-2: true best 1st |
|---|---|---|---|---|---|
| round robin | 3 | 0.668 | 28 % | 0.673 | 28 % |
| round robin | 5 | 0.768 | 38 % | 0.769 | 40 % |
| round robin | 7 | 0.822 | 48 % | 0.820 | 48 % |
| round robin | 9 | 0.847 | 52 % | 0.848 | 58 % |
| round robin | 11 | 0.869 | 56 % | 0.866 | 60 % |
| round robin | 15 | 0.899 | 60 % | 0.896 | 60 % |
| Swiss | 3 | 0.684 | 40 % | 0.674 | 40 % |
| Swiss | 4 | 0.731 | 46 % | 0.726 | 46 % |
| Swiss | 5 | 0.776 | 50 % | 0.771 | 49 % |
| Swiss | 6 | 0.793 | 58 % | 0.798 | 56 % |
| Swiss | 7 | 0.815 | 56 % | 0.823 | 58 % |
| Swiss | 8 | 0.836 | 58 % | 0.837 | 58 % |
| Swiss | 9 | 0.852 | 58 % | 0.855 | 56 % |

Read: the table and the Glicko-2 order agree to 0.01 everywhere. Per round a Swiss is no better at the whole order than a
partial round robin; it finds the best sooner (40-58 % against 28-52 % at 3-9 rounds), and stopping it after any round
leaves a fair table, which a partial round robin does not (unequal schedules). "True best 1st" stays near 60 % even
after the full round robin because two of 16 strengths drawn at SD 200 are often within a few points.

### B. Trial league: 12 entrants, 200 leagues

| Seeds | Attempts a seed | League table (sum of medians): Spearman | best 1st | Glicko-2 from the seed games: Spearman | best 1st | Mean of all attempts: Spearman | best 1st | Glicko-2 RD after the league (mean) |
|---|---|---|---|---|---|---|---|---|
| 1 | 1 | 0.614 | 37 % | 0.608 | 36 % | 0.613 | 37 % | 143 |
| 1 | 3 | 0.747 | 51 % | 0.742 | 52 % | 0.600 | 43 % | 143 |
| 1 | 5 | 0.797 | 53 % | 0.794 | 54 % | 0.619 | 44 % | 143 |
| 2 | 1 | 0.647 | 48 % | 0.715 | 46 % | 0.647 | 48 % | 106 |
| 2 | 3 | 0.830 | 62 % | 0.831 | 60 % | 0.663 | 50 % | 106 |
| 2 | 5 | 0.875 | 66 % | 0.869 | 62 % | 0.720 | 52 % | 106 |
| 4 | 1 | 0.657 | 59 % | 0.830 | 56 % | 0.657 | 59 % | 76 |
| 4 | 3 | 0.874 | 76 % | 0.902 | 72 % | 0.757 | 61 % | 76 |
| 4 | 5 | 0.918 | 80 % | 0.921 | 77 % | 0.817 | 64 % | 76 |
| 8 | 1 | 0.701 | 57 % | 0.887 | 64 % | 0.701 | 57 % | 55 |
| 8 | 3 | 0.904 | 78 % | 0.938 | 72 % | 0.840 | 62 % | 55 |
| 8 | 5 | 0.943 | 81 % | 0.950 | 76 % | 0.878 | 69 % | 55 |
| 12 | 1 | 0.754 | 58 % | 0.917 | 71 % | 0.754 | 58 % | 45 |
| 12 | 3 | 0.921 | 80 % | 0.950 | 78 % | 0.877 | 64 % | 45 |
| 12 | 5 | 0.956 | 84 % | 0.961 | 82 % | 0.908 | 70 % | 45 |

Read: the median beats the mean everywhere (a crash moves a mean by 10 points of skill); seeds matter more than attempts
for the rating (8 x 1 = 0.887 beats 2 x 5 = 0.869 with fewer runs); attempts matter more for the table (a median of three
survives one crash).

### C. A new entrant against a settled pool (40 entrants, RD 60): games (two-leg pairings) until RD <= bound, 1000 entrants

| Games a period | RD bound | Games: median | Games: 90th pct | abs(rating - truth) then: median | 90th pct |
|---|---|---|---|---|---|
| 1 | 200 | 3 | 3 | 98 | 240 |
| 1 | 150 | 5 | 5 | 80 | 194 |
| 1 | 110 | 10 | 10 | 60 | 142 |
| 1 | 90 | 16 | 17 | 45 | 117 |
| 1 | 70 | 32 | 35 | 32 | 82 (995 of 1000 within 200 games) |
| 4 | 200 | 4 | 4 | 92 | 241 |
| 4 | 150 | 8 | 8 | 66 | 185 |
| 4 | 110 | 12 | 12 | 57 | 147 |
| 4 | 90 | 16 | 16 | 50 | 127 |
| 4 | 70 | 28 | 28 | 35 | 98 |
| 10 | 200 | 10 | 10 | 69 | 202 |
| 10 | 150 | 10 | 10 | 69 | 202 |
| 10 | 110 | 10 | 10 | 69 | 202 |
| 10 | 90 | 20 | 20 | 50 | 135 |
| 10 | 70 | 30 | 30 | 40 | 105 |

### D. Anchors and the scale's drift: 30 entrants, 6 ladder rounds a period, 100 periods, 50 runs

Each period one entrant leaves and one joins at truth 1500 + 4 t + 200 N(0,1) (newer entrants are stronger, as new model
versions will be), entering at 1500 (or at the field's median where said). Offset = mean (rating - truth) of the entrants
present with RD under 110; +- is the spread between runs (one SD). Anchors: four, true 1500 / 1800 / 2100 / 2400.

Entrants of fixed strength (an agent's version does not improve):

| Case | Offset at period 10 | 25 | 50 | 100 | Anchors' own rating - truth at 100 | Games with an anchor |
|---|---|---|---|---|---|---|
| no anchors | +1 +- 30 | -8 +- 27 | -35 +- 25 | -128 +- 21 | - | 0 % |
| anchors, rated like everyone | -33 +- 31 | -39 +- 26 | -60 +- 27 | -139 +- 22 | -153 +- 22 | 19 % |
| anchors pinned at their truth | +7 +- 24 | +1 +- 22 | -23 +- 18 | -87 +- 15 | +0 | 16 % |
| anchors pinned, an anchor round a period | +5 +- 18 | -1 +- 16 | -16 +- 12 | -61 +- 11 | +0 | 36 % |
| anchors pinned, an anchor round, newcomers entering at the median | +5 +- 18 | -0 +- 14 | -13 +- 11 | **-38 +- 10** | +0 | 36 % |

Entrants improving by 3 points a period (people learning):

| Case | Offset at period 10 | 25 | 50 | 100 | Anchors' own rating - truth at 100 | Games with an anchor |
|---|---|---|---|---|---|---|
| no anchors | -24 +- 31 | -72 +- 29 | -154 +- 26 | -329 +- 24 | - | 0 % |
| anchors, rated like everyone | -57 +- 28 | -97 +- 27 | -166 +- 25 | -318 +- 22 | -280 +- 23 | 19 % |
| anchors pinned at their truth | -18 +- 23 | -58 +- 20 | -122 +- 15 | -233 +- 15 | +0 | 16 % |
| anchors pinned, an anchor round a period | -15 +- 16 | -49 +- 15 | -92 +- 11 | -157 +- 11 | +0 | 36 % |
| anchors pinned, an anchor round, newcomers entering at the median | -16 +- 16 | -51 +- 15 | -91 +- 11 | -134 +- 10 | +0 | 36 % |

Read: **an anchor only rated like everyone does nothing for the drift** (its own rating drifts with the scale: -153 at
period 100: it measures the drift, it does not stop it). Pinned, it removes a third; played by everyone once a period it
removes half; with newcomers entering at the settled field's median instead of 1500, the drift of fixed-strength entrants
falls from -128 to -38 over 100 periods. Learning entrants still drift (-134): Glicko-2 cannot see a whole field improving
except through games against anchors, and one anchor game a period is not enough for 3 points a period.

### E. The standing ladder's pair cap: 16 entrants, 10 periods of 6 rounds, 200 runs

| Pair cap a period | Spearman at the end | True best 1st | Rated games an entrant a period | Share of games against an opponent already met that period |
|---|---|---|---|---|
| 1 | 0.964 | 80 % | 5.6 | 0 % |
| 2 | 0.967 | 81 % | 5.7 | 32 % |
| 3 | 0.967 | 86 % | 5.8 | 43 % |
| none (6 = every round) | 0.965 | 88 % | 5.8 | 57 % |

## Defaults (`ngc_ladder::defaults`, `glicko2::Config::default`)

| Default | Value | Argued by |
|---|---|---|
| `PROVISIONAL_RD` | 110 | C: reached after 10-12 two-leg games (20-24 legs) whatever the games a period; the rating is then within 57-69 points of the truth for half of the entrants, 142-202 for nine in ten. A bound of 90 costs 16-20 games for 45-50 / 117-135; 70 costs 28-32. Games are real-time matches (an E2 leg is a war), so 110: about one Swiss of six rounds plus a few ladder games. |
| `TRIAL_SEEDS` x `TRIAL_ATTEMPTS` | 8 x 3 (24 runs an entrant) | B: Glicko-2 0.938 / table 0.904; 8 x 5 (40 runs) gains 0.012 / 0.039; 12 x 3 (36 runs) 0.012 / 0.017; 4 x 5 (20 runs) 0.921 / 0.918. Three attempts so that a median survives one crash. |
| `swiss_rounds(n)` | ceil(log2 n) + 2 (6 for 16) | A: 6 rounds 0.793-0.798 and 56-58 % best first, against 0.899 / 60 % for the full 15-round round robin at 40 % of its matches. When time allows, the round robin. |
| `LADDER_PAIR_CAP` | 2 a period | E: the order recovered does not depend on the cap (0.964-0.967); cap 1 loses 0.1-0.2 games an entrant a period and starves a small field; no cap makes 57 % of games rematches. 2 halves the rematches against no cap; a cap of 3 would put the true best first 5 points more often (86 % vs 81 %): the cost of keeping two colluding entrants from trading results all period, a judgement not in the numbers. |
| `LADDER_WINDOW` | 200 + RD_a + RD_b | **not measured**: a judgement (a new entrant finds its level against anyone within 900 points; two settled entrants meet within about 300, an expected score between 0.15 and 0.85). |
| `SWISS_BYE_POINTS` | 1 (of 2) | judgement: a drawn pair's worth, so a bye neither punishes nor rewards. |
| `ENTER_AT_MEDIAN` | on | D: with pinned anchors and an anchor round, the drift of fixed-strength entrants at 100 periods falls from -61 to -38. A departure from the paper's step 1(a); `Config { enter_at_median: false, .. }` gives the paper. |
| anchors | pinned (RD 30), and an anchor round every period | D: pinned -87, with the anchor round -61 (fixed entrants). |
| `tau` | 0.5 | the paper's example; **not tuned** (the paper asks for it to be tested for predictive accuracy). |

## Goal 7: for those who follow

### The record a session's recorder must write

One JSON file per record (any name ending `.json`; one object, or an array of objects), in one directory per tournament or
ladder. Write it with `Record::to_canonical()` or by hand with these fields. **Entrants and events first** (once each);
then one **result** per trial attempt or per match leg:

| Field | Required | What |
|---|---|---|
| `record` | yes | `"result"` |
| `format` | yes | `1` |
| `id` | yes | unique; use `Pairing::record_id(leg)` / `TrialLeague::record_id(slot)` (or `blank_leg` / `blank_slot`) |
| `event`, `rules` | yes | the event's id and its rules version (a mismatch is rejected) |
| `seed` | yes | the session's seed (a pairing's two legs: the same seed) |
| `build` | yes | the build's hash |
| `period` | yes | the rating period (the runner's; all legs of a pairing in one period) |
| `tournament` | for formats | the tournament's id (the formats find their records by it) |
| `pairing`, `leg`, `legs` | a match leg | the pairing's id, 1 or 2, and 2 |
| `attempt` | a trial | 1-based |
| `status` | yes | `"complete"` or `"void"` (not counted; a void trial attempt is owed again) |
| `entrants` | yes | one seat per entrant: `entrant`, `side` (`"solo"` in a trial; a match: the event's side names), `score` (the mode's), `parts` (named numbers), `delay` (`median_ms`, `p95_ms`, `actions_per_min`) when measured, `cost` (`usd`, `tokens_in`, `tokens_out`) when reported |
| `outcome` | yes | `winner` (a side; absent for a draw and in a trial), `reason` |
| `length_s` | yes | the match's length in simulated seconds |
| `digest` | yes | the simulation's digest at the end |
| `replay` | no | where the replay is |
| anything else | no | kept as written (zone takes, the score table by man, tokens a decision...) |

### What a runner needs from this crate, in order

Every loop starts the same: `let (recs, bad) = record::load_dir(dir)?; let ledger = Ledger::from_records(recs);`
(and logs `bad` and `ledger.rejected`). Then:

- **Trial league**: `TrialLeague { tournament, event, entrants, seeds, attempts, tseed }`; `league.owed(&ledger)` -> for
  each slot: `blank_slot(&event, &league, &slot, period)`, run the session, fill `build`, `digest`, `length_s`, the seat's
  `score` / `parts` / `delay` / `cost`, `outcome.reason`, write the file; repeat until `owed` is empty. Table:
  `league.table(&ledger)`; ratings: `standings::build`.
- **Round robin**: `RoundRobin { tournament, event, entrants, seeds, tseed }`; for `r in 1..=rr.rounds()`:
  `rr.round(r)?` (rounds do not depend on results: they may all run at once); per pairing, legs 1 and 2:
  `blank_leg(&event, tournament, &p, leg, period)`, run, fill `outcome.winner` and the rest, write. Table: `rr.table(&ledger)`.
- **Swiss**: `Swiss { tournament, event, entrants (strongest first), seeds, rounds: defaults::swiss_rounds(n), tseed }`;
  loop: `match swiss.next_round(&ledger)? { None => done, Some(rd) => run every leg of `rd.pairings` not yet recorded }`
  (the bye is in `rd.bye` and needs no record), reload the ledger. Table: `swiss.table(&ledger)?`.
- **Standing ladder**: per rating period p: `let book = &standings::rate(&ledger, cfg).by_class[&event.class];`
  first `lad.anchor_round(book, &present, &anchors, round, seed)` (all at once), then whenever entrants are free:
  `let counts = lad.pair_counts(&ledger, p, &in_flight); let rd = lad.next_round(book, &free, &counts, round, seed);`
  start each pairing's two legs with period p; at the period's end, move to p + 1 (the book is rebuilt from the records).
- **The table**: `standings::build(&ledger, Config::default())` -> `to_markdown()` / `to_json()`, or
  `cargo run -j 2 -p ngc-ladder --example table -- <dir> --json <out.json>`.

### What a ladder page would read

`standings::build(..).to_json()` (canonical JSON): `format`, `results`, `void`, `last_period`, `glicko2` (tau,
provisional_rd, max_rd, initial), `rejected` [{kind, id, why}], `pending` [{event, pairing, legs_in, legs}], `tables`
[{scope: "combined" | event id, pool: "all" | people | verified | open | anchors, rows: [{rank, entrant, name, kind,
declares, rating, rd, provisional, pinned, games, wins, draws, losses, records, score? {n, mean, median, sd, ci95, per_seed
{seed: {n, median, min, max}}}, delay? {records, median_ms, p95_ms, actions_per_min}, cost? {records, usd, usd_per_record,
tokens_in, tokens_out}}]}]. Per-record links (replays) come from the result records themselves. A rating's history is not
in it (see "Improvements").

## Every public item

- `defaults`: `PROVISIONAL_RD`, `TRIAL_ATTEMPTS`, `TRIAL_SEEDS`, `LADDER_PAIR_CAP`, `LADDER_WINDOW`, `ENTER_AT_MEDIAN`,
  `swiss_rounds(n)`.
- `record`: `FORMAT_VERSION`, `RecordError`, `EntrantKind` (`ALL`, `as_str`, `parse`, `pool`), `Declared` (`summary`), `Pin`,
  `Entrant` (`new`, `from_json`, `to_json`), `EventKind`, `Better`, `Event` (`from_json`, `to_json`, `compare`), `Status`,
  `Delay`, `Cost`, `Seat` (`new`), `Outcome`, `ResultRecord` (`from_json`, `to_json`, `seat`), `Record` (`from_json`,
  `to_json`, `id`, `to_canonical`, `parse_all`), `canonical`, `BadFile`, `load_dir`, `load_files`.
- `glicko2`: `SCALE`, `Rating`, `Config` (`tau`, `epsilon`, `initial`, `max_rd`, `provisional_rd`, `enter_at_median`),
  `Trace`, `idle`, `update`, `update_traced`, `Game`, `Entry`, `Book` (`new`, `pin`, `rating`, `is_provisional`,
  `entry_rating`, `rate_period`, `rate_through`).
- `ledger`: `Rejected`, `Ledger` (`from_records`, `last_period`, `complete`, `pending`, `games`, `score_stats`), `median`,
  `SeedStats`, `ScoreStats` (`of`), `t975`.
- `formats`: `FormatError`, `Pairing` (`new`, `seats`, `record_id`), `blank_leg`, `blank_slot`, `Round`, `PairResult`,
  `pair_results`, `lot`, `TableRow`, `Slot`, `TrialLeague` (`record_id`, `schedule`, `owed`, `table`), `TrialRow`,
  `RoundRobin` (`TIE_BREAKS`, `rounds`, `round`, `table`), `SWISS_BYE_POINTS`, `Swiss` (`TIE_BREAKS`, `rounds_through`,
  `next_round`, `table`), `Ladder` (`new`, `eligible`, `anchor_round`, `pair_counts`, `next_round`).
- `standings`: `Ratings`, `rate`, `DelayAgg`, `CostAgg`, `Row`, `Table`, `Standings` (`to_markdown`, `to_json`), `POOLS`,
  `build`.
- `rng`: `Rng` (`new`, `labelled`, `next_u64`, `next_f64`, `below`, `shuffle`, `normal`), `hash_str`, `mix`.
- Examples: `table`, `simulate`. Tests: `glicko2` (3), `records` (6), `formats` (7), `standings` (1).

## Native departures (from Glickman's paper; there is no JS)

| What the paper does | What this crate does | Why | The paper's behaviour back |
|---|---|---|---|
| An unrated player starts at 1500 (step 1a) | at the median rating of the settled field (not pinned, RD <= 110, played in the period before); 1500 when there is none | D: the scale's drift halves again (-61 -> -38 at 100 periods) | `Config { enter_at_median: false, .. }` |
| The deviation grows without bound while idle | never past 350 (`max_rd`) | a long absence should not make an entrant less known than a new one | `Config { max_rd: f64::INFINITY, .. }` |
| All players are updated | a pinned anchor is never updated | anchors keep the scale still (D) | no `pin` on the entrant |

## Improvements

Done beyond the brief: records keep unknown fields at every level and are canonical; duplicates and conflicts are settled
independently of reading order; a Swiss is replayed from its records, so byes need no state and a tournament resumes after
a crash; pending pairings and rejected records are shown in the table; the anchor round and entry at the median, measured
and built in (D).

Seen and not done:
1. **Trial games are overconfident**: one league gives 88 correlated games from 24 runs and RD falls to 55. Measure the
   coverage of r +- 2 RD in the simulation (a truth scale for trials is needed), then shrink: e.g. rate a seed's pairwise
   results as one game against the field, or scale the games' weight by 1 / (entrants - 1). A day's work with B as the test.
2. **tau is not tuned**; the paper asks for it. A sweep of tau 0.3-1.2 in A, C and D with the log-likelihood of the next
   period's results as the measure: half a day.
3. **Learning entrants still drift** (-134 at 100 periods). More anchor games (an anchor round each half-period), anchors
   spaced closer, or a periodic re-centring on the anchors; each is a case in D (an hour each).
4. **Team matches (E4)**: every cross-side pair is a game, so a team of five counts 25 games a leg and Glicko-2 grows
   overconfident; a composite-opponent update (rate each entrant against the other side's mean rating, one game a leg)
   should replace it before E4 exists.
5. **The delay profile's p95** is the median of the records' p95s; records should carry a delay histogram (fixed bins) so a
   true percentile over all decisions can be taken.
6. **A rating's history** for the ladder page: `Book::rate_through` could return a snapshot per period (a small change).
7. **Records are trusted**: an open agent's runner could forge one. The match server should sign records, and the table
   could mark records whose replay has been re-run to the same digest.
8. **Score stats include the legs of pending pairings** (they are complete records); whether a page should show them before
   the pairing is finished is a decision for the page.
9. **Scale**: the ledger canonicalises every record to settle duplicates and the Swiss replays its rounds (O(rounds^2));
   fine for thousands of records, not measured beyond the simulation (33 s for 200 x all experiments).

## What I did not verify

- Glicko-2 against anything but the paper's one worked example: its other bracketing branch (Delta^2 > phi^2 + v) and k > 1
  are run by the simulations but not checked against reference values.
- The t table (1-30, 40, 60, 120, infinity) is the standard four-decimal table written from memory, not checked against a
  source in this run.
- The simulation's truth model (logistic legs, 10 % draws, 50 points for the first side, the trial score model) is an
  assumption; the defaults rest on it.
- No real session has written a record yet; `MatchRecord` does not exist (the mapping is from the modes2 brief's words).
- `LADDER_WINDOW` and `SWISS_BYE_POINTS` are judgements, not measured.
