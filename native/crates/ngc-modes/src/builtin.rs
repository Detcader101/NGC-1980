//! The built-in modes, as JSON definitions (the same format a file of one's own would be in).
//!
//! The tuning is ours, argued from what a match on these islands should feel like (findings/native-modes.md, "The
//! three modes"): a base taken by a section in half a minute, a quarter of a minute's hold before it is a spawn, half
//! an hour for a chain of four, five minutes' hold of the hill. Since modes2 the numbers of advance, hold and skirmish are
//! the ones the matches of the war's AI against itself made a contest of (findings, "Second pass", "The balance").
use crate::def::ModeDef;

/// A chain of bases from the TASK FORCE's HOME ISLAND toward the RUNAWAY's IRONHOLD (modes2: through no cave, IRONHOLD
/// the RUNAWAY's base beyond the last), taken in order; each taken base is
/// the attackers' forward spawn; the defenders win on time. The islands are not handed to the RUNAWAY at the start (no
/// AA gun on each); the attackers come as a free Sea Knight every 300 s and a wave of 12 Marines every 150 s while
/// they have fewer than 12 at their next base, the defenders as 3 machines every 120 s at the base under attack
/// (findings "advance v18": 6 / 4 over ten seeds).
pub const ADVANCE: &str = r#"{
  "name": "advance", "title": "ADVANCE",
  "chain": { "attacker": 1, "max_leg": 1600, "radius": 80, "lock": true, "names": [], "caves": false, "hq_zone": false,
    "rule": { "take_s": 30, "margin_speeds": true, "max_mult": 3, "empty": "holder", "drift_s": 120,
              "foot": 1, "vehicle": 2, "landed": 0 } },
  "spawns": [
    { "side": "attacker", "points": ["base", "carrier", "forward"], "delay_s": 10, "open_after_s": 15,
      "closed_contested": true, "choose": true },
    { "side": "defender", "points": ["forward", "carrier"], "delay_s": 10, "open_after_s": 15,
      "closed_contested": true, "choose": true } ],
  "wins": [ { "zone": "last", "side": "attacker" }, { "time": 1800, "then": "defender" }, { "war": true } ],
  "score": {
    "zone_taken": [20, 100], "zone_neutralised": [10, 25], "zone_held_s": [0.2, 0.05],
    "kill:infantry": [5, 5], "kill:vehicle": [15, 20], "kill:aircraft": [25, 30], "kill:ship": [50, 100],
    "kill:structure": [5, 5], "kill:gun": [5, 5], "teamkill": [-20, -10],
    "save": [10, 5], "passenger_delivered": [3, 2], "passenger_lost": [-5, -2] },
  "orders": [ { "side": 1, "on": "next", "kind": "drone", "every_s": 300 },
              { "side": 1, "on": "next", "kind": "squad", "men": 12, "every_s": 150, "below": 12 },
              { "side": 2, "on": "defend", "kind": "squad", "men": 3, "every_s": 120, "below": 6 } ],
  "mirror": "hold", "hand_over": false
}"#;

/// One contested zone between the two headquarters (modes2: the middle island's pad, where the war's own landings fight;
/// the first pass's hill, which no man of the war ever reached, is `Place::Hill` still); a side's clock runs only while it
/// holds it with men on it; fifteen minutes wins; the clock falls back at half speed while a side does not hold it.
/// Both sides' reinforcements are waves put down at the zone (9 Marines; 3 machines, which count two each and fight
/// harder), every 120 s while a side has fewer there (findings "hold v16": 7 / 3 over ten seeds).
pub const HOLD: &str = r#"{
  "name": "hold", "title": "HOLD THE MIDDLE",
  "zones": [ { "name": "", "middle": { "caves": false },
    "radius": 80, "start": "neutral",
    "rule": { "take_s": 20, "margin_speeds": true, "max_mult": 3, "empty": "stay", "drift_s": 60,
              "foot": 1, "vehicle": 2, "landed": 0 } } ],
  "spawns": [
    { "side": 1, "points": ["base", "carrier"], "delay_s": 10 },
    { "side": 2, "points": ["base", "carrier"], "delay_s": 10 } ],
  "wins": [ { "hold": "last", "limit": 900, "presence": true, "decay": "fall", "fall_rate": 0.5 },
            { "time": 1800, "then": "hold" }, { "war": true } ],
  "score": { "zone_taken": [20, 50], "zone_neutralised": [10, 20], "zone_held_s": [1, 1],
    "kill:infantry": [5, 5], "kill:vehicle": [15, 20], "kill:aircraft": [25, 30], "kill:ship": [50, 100],
    "teamkill": [-20, -10], "save": [10, 5], "passenger_delivered": [3, 2], "passenger_lost": [-5, -2] },
  "orders": [ { "side": 1, "on": "next", "kind": "squad", "men": 9, "every_s": 120, "below": 9 },
              { "side": 1, "on": "defend", "kind": "squad", "men": 9, "every_s": 120, "below": 9 },
              { "side": 2, "on": "next", "kind": "squad", "men": 3, "every_s": 120, "below": 6 },
              { "side": 2, "on": "defend", "kind": "squad", "men": 3, "every_s": 120, "below": 6 } ],
  "mirror": "hold"
}"#;

/// No zones: the first side to 400 points, or the higher score at twenty minutes; a loss costs the loser's side (modes2:
/// a crash or a loss the kill table cannot credit counts too; findings "skirmish v8").
pub const SKIRMISH: &str = r#"{
  "name": "skirmish", "title": "SKIRMISH",
  "spawns": [
    { "side": 1, "points": ["base", "carrier"], "delay_s": 8 },
    { "side": 2, "points": ["base", "carrier"], "delay_s": 8 } ],
  "wins": [ { "score": 400 }, { "time": 1200, "then": "score" }, { "war": true } ],
  "score": { "kill:infantry": [5, 5], "kill:vehicle": [15, 20], "kill:aircraft": [25, 30], "kill:ship": [50, 50],
    "kill:structure": [5, 5], "kill:gun": [5, 5], "teamkill": [-20, -10], "save": [10, 5],
    "passenger_delivered": [3, 2], "passenger_lost": [-5, -2],
    "lost:infantry": [0, -3], "lost:vehicle": [0, -10], "lost:aircraft": [0, -15], "lost:ship": [0, -25],
    "lost:structure": [0, -3], "lost:gun": [0, -3] },
  "mirror": "none"
}"#;

/// The war itself: no zones, no orders, no commands; the war's own end decides; the score is kept for the screen.
pub const CAMPAIGN: &str = r#"{
  "name": "campaign", "title": "CAMPAIGN",
  "spawns": [ { "side": 1, "points": ["carrier", "base"], "delay_s": 0 } ],
  "wins": [ { "war": true } ],
  "score": { "kill:infantry": [5, 5], "kill:vehicle": [15, 20], "kill:aircraft": [25, 30], "kill:ship": [50, 100],
    "kill:structure": [5, 5], "kill:gun": [5, 5], "teamkill": [-20, -10], "save": [10, 5],
    "passenger_delivered": [3, 2], "passenger_lost": [-5, -2] },
  "mirror": "none"
}"#;

/// The built-in modes' names.
pub const NAMES: [&str; 4] = ["advance", "hold", "skirmish", "campaign"];

/// A built-in mode by name.
pub fn mode(name: &str) -> Option<ModeDef> {
    let src = match name {
        "advance" => ADVANCE,
        "hold" => HOLD,
        "skirmish" => SKIRMISH,
        "campaign" => CAMPAIGN,
        _ => return None,
    };
    Some(ModeDef::parse(src).expect("a built-in mode reads"))
}
