//! Every rule of a mode on synthetic intakes (no war): the contested count, the chain's lock, the hold clock's
//! fall-back, a forward spawn's delay, each score event once, determinism, save and read back.
use ngc_modes::builtin;
use ngc_modes::def::{ModeDef, Win};
use ngc_modes::intake::{Class, How, Intake, IslandAt, KillRow, Loss, Man, Passengers, Save};
use ngc_modes::resolve::{chain_path, hill};
use ngc_modes::{Command, ModeState};
use ngc_world::sites::ISLANDS;

/// The world's islands with their pads at their centres.
fn world() -> Vec<IslandAt> {
    ISLANDS
        .iter()
        .map(|s| {
            let kind = match s.kind {
                ngc_world::sites::SiteKind::Hq => "hq",
                ngc_world::sites::SiteKind::Fortress => "fortress",
                ngc_world::sites::SiteKind::Fuel => "fuel",
                ngc_world::sites::SiteKind::Factory => "factory",
                ngc_world::sites::SiteKind::Radar => "radar",
            };
            IslandAt {
                index: s.id,
                name: s.name.into(),
                kind: kind.into(),
                owner: s.owner,
                x: s.x,
                z: s.z,
                r: s.r,
                pad: [s.x, s.z],
                pad_h: 10.0,
            }
        })
        .collect()
}

/// The first pass's advance, verbatim (its chain through the caves to the defender's headquarters, its orders): the
/// rules' tests stand on its four bases; the built-in one avoids the caves since modes2 (`the_chain_from_the_islands`).
const ADVANCE1: &str = r#"{
  "name": "advance", "title": "ADVANCE",
  "chain": { "attacker": 1, "max_leg": 1600, "radius": 80, "lock": true, "names": [],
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
  "orders": [ { "side": 1, "on": "next", "kind": "drone", "every_s": 300 } ],
  "mirror": "hold"
}"#;

/// The first pass's hold, verbatim (the hill from the terrain): the rules' tests of the hill, the count and the clock
/// stand on it; the built-in one holds the middle island since modes2 (`the_middle_island`).
const HOLD1: &str = r#"{
  "name": "hold", "title": "HOLD THE HILL",
  "zones": [ { "name": "", "hill": { "within": 500, "step": 25, "min_h": 6, "max_slope": 0.6, "fair": 0.05 },
    "radius": 60, "start": "neutral",
    "rule": { "take_s": 20, "margin_speeds": true, "max_mult": 3, "empty": "stay", "drift_s": 60,
              "foot": 1, "vehicle": 2, "landed": 0 } } ],
  "spawns": [
    { "side": 1, "points": ["base", "carrier"], "delay_s": 10 },
    { "side": 2, "points": ["base", "carrier"], "delay_s": 10 } ],
  "wins": [ { "hold": "last", "limit": 300, "presence": true, "decay": "fall", "fall_rate": 0.5 },
            { "time": 1200, "then": "hold" }, { "war": true } ],
  "score": { "zone_taken": [20, 50], "zone_neutralised": [10, 20], "zone_held_s": [1, 1],
    "kill:infantry": [5, 5], "kill:vehicle": [15, 20], "kill:aircraft": [25, 30], "kill:ship": [50, 100],
    "teamkill": [-20, -10], "save": [10, 5], "passenger_delivered": [3, 2], "passenger_lost": [-5, -2] },
  "orders": [ { "side": 1, "on": "next", "kind": "drone", "every_s": 300 } ],
  "mirror": "none"
}"#;

/// The first pass's skirmish, verbatim: the score's rules are tested on it (the built-in one since modes2 also charges a
/// side for its losses: `a_loss_costs_the_loser`).
const SKIRMISH1: &str = r#"{
  "name": "skirmish", "title": "SKIRMISH",
  "spawns": [
    { "side": 1, "points": ["base", "carrier"], "delay_s": 8 },
    { "side": 2, "points": ["base", "carrier"], "delay_s": 8 } ],
  "wins": [ { "score": 250 }, { "time": 1200, "then": "score" }, { "war": true } ],
  "score": { "kill:infantry": [5, 5], "kill:vehicle": [15, 20], "kill:aircraft": [25, 30], "kill:ship": [50, 100],
    "kill:structure": [5, 5], "kill:gun": [5, 5], "teamkill": [-20, -10], "save": [10, 5],
    "passenger_delivered": [3, 2], "passenger_lost": [-5, -2] },
  "mirror": "none"
}"#;

fn flat(_: f64, _: f64) -> f64 {
    10.0
}

fn at(t: f64, men: Vec<Man>) -> Intake {
    Intake { time: t, islands: world(), men, ..Default::default() }
}

fn men(side: u8, n: usize, x: f64, z: f64) -> Vec<Man> {
    (0..n).map(|k| Man { side, pos: [x + k as f64, 5.0, z], how: How::Foot, player: false }).collect()
}

/// A match of `def` from war time 100 on the world.
fn start(def: &str) -> (ModeState, Vec<Command>) {
    ModeState::new(ModeDef::parse(def).unwrap(), &at(100.0, vec![]), &flat).unwrap()
}

/// Steps the match `secs` seconds in steps of 0.1 s from its time with the same men; the commands.
fn run(m: &mut ModeState, secs: f64, men: &[Man]) -> Vec<Command> {
    let mut out = Vec::new();
    let n = (secs * 10.0).round() as usize;
    for _ in 0..n {
        let t = m.t + 0.1;
        out.extend(m.step(&at(t, men.to_vec())));
    }
    out
}

fn island(name: &str) -> &'static ngc_world::sites::Site {
    ISLANDS.iter().find(|s| s.name == name).unwrap()
}

#[test]
fn builtins_read_and_bad_ones_say_why() {
    for n in builtin::NAMES {
        let d = builtin::mode(n).unwrap();
        assert_eq!(d.name, n);
    }
    let e = ModeDef::parse(r#"{"name":"x","wins":[{"zone":"last","side":"attacker"}]}"#).unwrap_err();
    assert!(e.0.contains("needs a chain"), "{e}");
    let e = ModeDef::parse(r#"{"name":"x","wins":[{"lives":true}]}"#).unwrap_err();
    assert!(e.0.contains("needs lives"), "{e}");
    let e = ModeDef::parse(r#"{"name":"x","zones":[{"x":0,"z":0,"rule":{"take_s":0}}]}"#).unwrap_err();
    assert!(e.0.contains("take_s"), "{e}");
    let e = ModeDef::parse(r#"{"name":"x","orders":[{"side":2,"kind":"drone"}]}"#).unwrap_err();
    assert!(e.0.contains("side 1 only"), "{e}");
}

#[test]
fn the_chain_from_the_islands() {
    let d = ModeDef::parse(ADVANCE1).unwrap();
    let c = d.chain.as_ref().unwrap();
    let w = world();
    let idx = |n: &str| w.iter().find(|i| i.name == n).unwrap().index;
    let names: Vec<&str> = chain_path(&w, c).unwrap().iter().map(|&i| w[i].name.as_str()).collect();
    assert_eq!(names, ["HOME ISLAND", "FORGE", "CITADEL", "CINDER", "IRONHOLD"]);
    // the zones: the path without the attacker's base, held by the defender, named in order
    let (m, cmds) = ModeState::new(d.clone(), &at(0.0, vec![]), &flat).unwrap();
    let z: Vec<(&str, u8, Option<usize>)> = m.zones.iter().map(|z| (z.name.as_str(), z.holder, z.chain)).collect();
    assert_eq!(
        z,
        [
            ("ALPHA (FORGE)", 2, Some(0)),
            ("BRAVO (CITADEL)", 2, Some(1)),
            ("CHARLIE (CINDER)", 2, Some(2)),
            ("DELTA (IRONHOLD)", 2, Some(3))
        ]
    );
    // (modes2) every zone's island locked to the war's own capture (R1); the war's neutral FORGE and CINDER handed
    // to the defender; the first order: Marines to FORGE; the objectives (R2): the TASK FORCE's FORGE, and FORGE for
    // the RUNAWAY too (it holds the whole chain: it defends the zone the TASK FORCE goes for)
    let lock = |n: &str| Command::Lock { island: idx(n), lock: true };
    assert_eq!(
        cmds,
        [
            lock("FORGE"),
            lock("CITADEL"),
            lock("CINDER"),
            lock("IRONHOLD"),
            Command::SetOwner { island: 9, side: 2 },
            Command::SetOwner { island: 10, side: 2 },
            Command::SendDrone { island: 9 },
            Command::Objective { side: 1, island: Some(9) },
            Command::Objective { side: 2, island: Some(9) },
        ]
    );
    // (modes2) the built-in advance: no cave in the chain (the war's TASK FORCE lands on none), and the defender's
    // headquarters his base beyond the last zone
    let b = builtin::mode("advance").unwrap();
    let (mb, _) = ModeState::new(b.clone(), &at(0.0, vec![]), &flat).unwrap();
    let cave = |i: usize| matches!(w.iter().find(|x| x.index == i).unwrap().kind.as_str(), "hq" | "fortress");
    assert!(mb.zones.len() >= 2 && mb.zones.iter().all(|z| !cave(z.island.unwrap())), "{:?}", mb.zones);
    let last = mb.zones.last().unwrap();
    let iron = island("IRONHOLD");
    assert!((last.x - iron.x).hypot(last.z - iron.z) <= 1600.0);
    let path = chain_path(&w, b.chain.as_ref().unwrap()).unwrap();
    assert_eq!(w[*path.last().unwrap()].name, "IRONHOLD");
    assert!(path[1..path.len() - 1].iter().all(|&i| !cave(w[i].index)));
    // any layout: pads moved by up to 150 m still give a chain from HQ to HQ
    for k in 0..8 {
        let mut w2 = world();
        for (j, i) in w2.iter_mut().enumerate() {
            let a = (k * 7 + j * 13) as f64;
            i.pad = [i.x + 150.0 * a.sin(), i.z + 150.0 * a.cos()];
        }
        let p = chain_path(&w2, c).unwrap();
        assert_eq!((w2[p[0]].name.as_str(), w2[*p.last().unwrap()].name.as_str()), ("HOME ISLAND", "IRONHOLD"));
        assert!(
            p.windows(2)
                .all(|l| ((w2[l[0]].pad[0] - w2[l[1]].pad[0]).hypot(w2[l[0]].pad[1] - w2[l[1]].pad[1])) <= 1600.0)
        );
    }
    let mut c2 = c.clone();
    c2.max_leg = 500.0;
    assert!(chain_path(&w, &c2).is_err());
}

#[test]
fn the_hill_from_the_terrain() {
    let d = ModeDef::parse(HOLD1).unwrap();
    let ngc_modes::def::Place::Hill(h) = d.zones[0].place else { panic!() };
    let w = world();
    // a bump 40 m high at (200, 100), 150 m round; the sea elsewhere
    let bump =
        |x: f64, z: f64| -2.0 + 42.0 * (-((x - 200.0).powi(2) + (z - 100.0).powi(2)) / (2.0 * 150.0f64.powi(2))).exp();
    // without fairness: the grid's point nearest the top (the grid runs from the HQs' midpoint (95, 25) by 25 m)
    let mut h0 = h;
    h0.fair = 0.0;
    assert_eq!(hill(&w, &h0, &bump).unwrap(), [195.0, 100.0]);
    // with it: pulled toward the line of equal distance by at most a couple of steps
    let p = hill(&w, &h, &bump).unwrap();
    assert!((p[0] - 200.0).hypot(p[1] - 100.0) <= 60.0, "{p:?}");
    // sea everywhere: no hill, and the mode does not fit the world
    assert!(hill(&w, &h, &|_, _| -3.0).is_none());
    assert!(ModeState::new(d, &at(0.0, vec![]), &|_, _| -3.0).is_err());
}

#[test]
fn the_contested_count() {
    let (mut m, _) = start(HOLD1);
    let (x, z) = (m.zones[0].x, m.zones[0].z);
    // equal numbers: still
    run(&mut m, 5.0, &[men(1, 2, x, z), men(2, 2, x, z)].concat());
    assert_eq!((m.zones[0].bal, m.zones[0].contested), (0.0, true));
    // 3 against 1: margin 2, twice the rate: 2 / 20 s * 2 a second
    run(&mut m, 1.0, &[men(1, 3, x, z), men(2, 1, x, z)].concat());
    assert!((m.zones[0].bal - 0.2).abs() < 1e-9, "{}", m.zones[0].bal);
    // a man outside the radius and one in flight count for nothing
    let far = vec![
        Man { side: 2, pos: [x + 61.0, 0.0, z], how: How::Foot, player: false },
        Man { side: 2, pos: [x, 50.0, z], how: How::Flying, player: false },
    ];
    run(&mut m, 1.0, &[men(1, 1, x, z), far].concat());
    assert!((m.zones[0].bal - 0.3).abs() < 1e-9, "{}", m.zones[0].bal);
    // a vehicle counts two (the rule's "vehicle")
    let tank = vec![Man { side: 2, pos: [x, 0.0, z], how: How::Vehicle, player: false }];
    run(&mut m, 1.0, &[men(1, 2, x, z), tank].concat());
    assert!((m.zones[0].bal - 0.3).abs() < 1e-9);
    // taken at the end: from neutral (0.3) to 1 at one man's rate (0.1 a second): 7 s
    let lines = m.log.len();
    run(&mut m, 7.5, &men(1, 1, x, z));
    assert_eq!((m.zones[0].holder, m.zones[0].bal), (1, 1.0));
    assert!(m.log[lines..].iter().any(|l| l.text == "THE HILL TAKEN BY THE TASK FORCE"));
    // a stay rule: an empty zone keeps its balance
    run(&mut m, 2.0, &men(2, 1, x, z));
    run(&mut m, 10.0, &[]);
    assert!((m.zones[0].bal - 0.8).abs() < 1e-9);
}

#[test]
fn the_chains_lock() {
    let (mut m, _) = start(ADVANCE1);
    let bravo = island("CITADEL");
    let alpha = island("FORGE");
    // the attackers on BRAVO while ALPHA is the defender's: locked, no progress
    run(&mut m, 10.0, &men(1, 4, bravo.x, bravo.z));
    assert_eq!((m.zones[1].bal, m.zones[1].locked), (-1.0, [true, false]));
    // ALPHA: no lock (the attackers' base is next to it); 30 s for a full take at a margin of one, 10 s at three
    run(&mut m, 11.0, &men(1, 3, alpha.x, alpha.z));
    assert_eq!(m.zones[0].holder, 1);
    // BRAVO unlocked now (and ALPHA open to the defenders again: BRAVO, their neighbour, is theirs)
    run(&mut m, 0.1, &men(1, 1, bravo.x, bravo.z));
    assert_eq!(m.zones[1].locked, [false, false]);
    assert!(m.zones[1].bal > -1.0);
    // the defenders' lock: DELTA (their end) is never locked to them; CHARLIE is locked to them once DELTA is lost
    assert!(!m.zones[3].locked[1]);
}

#[test]
fn the_hold_clock_falls_back_and_resets() {
    let (mut m, _) = start(HOLD1);
    let (x, z) = (m.zones[0].x, m.zones[0].z);
    run(&mut m, 10.5, &men(1, 1, x, z)); // neutral to held at 0.1 a second
    assert_eq!(m.zones[0].holder, 1);
    let h0 = m.hold[0];
    run(&mut m, 20.0, &men(1, 1, x, z));
    assert!((m.hold[0] - h0 - 20.0).abs() < 1e-6, "{}", m.hold[0]);
    // empty: still held but nobody on it (presence): falls back at half a second a second
    run(&mut m, 10.0, &[]);
    assert!((m.hold[0] - h0 - 15.0).abs() < 1e-6, "{}", m.hold[0]);
    // a reset rule
    let src = HOLD1.replace("\"decay\": \"fall\"", "\"decay\": \"reset\"");
    let (mut m, _) = start(&src);
    run(&mut m, 30.0, &men(1, 1, x, z));
    assert!(m.hold[0] > 0.0);
    run(&mut m, 0.1, &[]);
    assert_eq!(m.hold[0], 0.0);
    // the limit wins
    let src = HOLD1.replace("\"limit\": 300", "\"limit\": 30");
    let (mut m, _) = start(&src);
    let cmds = run(&mut m, 45.0, &men(1, 1, x, z));
    let o = m.outcome.clone().unwrap();
    assert_eq!(o.winner, 1);
    assert!(cmds.iter().any(|c| matches!(c, Command::End { winner: 1, .. })));
    // over: no step changes anything any more
    let before = m.clone();
    run(&mut m, 5.0, &men(2, 5, x, z));
    assert_eq!(m.zones, before.zones);
}

#[test]
fn a_forward_spawns_delay() {
    let (mut m, _) = start(ADVANCE1);
    let alpha = island("FORGE");
    // the defenders' points: every chain zone (held from the start: open at once) and their carrier (none here)
    assert_eq!(m.spawn_points(2).iter().filter(|p| p.open).count(), 4);
    run(&mut m, 11.0, &men(1, 3, alpha.x, alpha.z));
    assert_eq!(m.zones[0].holder, 1);
    let p = m.spawn_points(1);
    let fwd = p.iter().find(|p| p.name == "ALPHA (FORGE)").unwrap();
    assert!(!fwd.open && fwd.opens_in.unwrap() > 13.0);
    assert!(p.iter().any(|p| p.name == "HOME ISLAND" && p.open));
    run(&mut m, 13.0, &men(1, 1, alpha.x, alpha.z));
    assert!(!m.spawn_points(1).iter().find(|p| p.name == "ALPHA (FORGE)").unwrap().open);
    run(&mut m, 1.3, &men(1, 1, alpha.x, alpha.z)); // taken at 10.1 s (0.1 s steps of a float)
    assert!(m.spawn_points(1).iter().find(|p| p.name == "ALPHA (FORGE)").unwrap().open);
    assert!(m.log.iter().any(|l| l.text == "FORWARD SPAWN OPEN AT ALPHA (FORGE)" && l.side == 1));
    // shut while contested
    run(&mut m, 0.1, &[men(1, 2, alpha.x, alpha.z), men(2, 1, alpha.x, alpha.z)].concat());
    assert!(!m.spawn_points(1).iter().find(|p| p.name == "ALPHA (FORGE)").unwrap().open);
    assert_eq!(m.respawn_at(1, 50.0), 60.0);
}

#[test]
fn each_score_event_once() {
    let (mut m, _) = start(SKIRMISH1);
    let rows = |n: u32| {
        vec![
            KillRow { side: 2, what: "ground marine".into(), cause: "ground:m16".into(), by: 1, n },
            KillRow { side: 1, what: "ground marine".into(), cause: "player".into(), by: 1, n: 1 },
            KillRow { side: 2, what: "fighter".into(), cause: "aam".into(), by: 1, n: 1 },
        ]
    };
    let mut i = at(100.1, vec![]);
    i.classes = vec![("fighter".into(), Class::Aircraft)];
    i.kill_rows = Some(rows(2));
    m.step(&i);
    // two Marines killed (5 each), one own man by the player (-10 to the side, -20 to him), a fighter (30)
    assert_eq!(m.scores, [10.0 - 10.0 + 30.0, 0.0]);
    assert_eq!(m.player, -20.0);
    // the same table again: nothing new; one more Marine: 5
    i.time = 100.2;
    m.step(&i);
    assert_eq!(m.scores[0], 30.0);
    i.time = 100.3;
    i.kill_rows = Some(rows(3));
    m.step(&i);
    assert_eq!(m.scores[0], 35.0);
    assert_eq!(m.tally["1 kill:infantry"].count, 3.0);
    assert_eq!(m.tally["2 lost:infantry"].count, 3.0);
    // without a table: the step's losses, each once; saves and passengers
    let mut i = at(100.4, vec![]);
    i.losses = vec![Loss { side: 1, class: Class::Vehicle, cause: "?".into(), by: 2, player: false }];
    i.saves = vec![Save { side: 2, player: false }];
    i.passengers = vec![Passengers { side: 1, delivered: 13, lost: 2, player: true }];
    m.step(&i);
    assert_eq!(m.scores, [35.0 + 13.0 * 2.0 - 2.0 * 2.0, 20.0 + 5.0]);
    assert_eq!(m.player, -20.0 + 13.0 * 3.0 - 2.0 * 5.0);
    i.time = 100.5;
    i.losses.clear();
    i.saves.clear();
    i.passengers.clear();
    m.step(&i);
    assert_eq!(m.scores, [57.0, 25.0]);
}

#[test]
fn a_take_scores_once_and_the_player_inside_scores_his_part() {
    let (mut m, _) = start(ADVANCE1);
    let alpha = island("FORGE");
    let mut sq = men(1, 3, alpha.x, alpha.z);
    sq[0].player = true;
    run(&mut m, 12.0, &sq);
    assert_eq!(m.tally["1 zone_taken"].count, 1.0);
    // neutralised at the halfway mark (by the attackers' push), then taken: 25 + 100 to the side, 10 + 20 to him,
    // and his share of the time held (0.2 a second) after the take
    assert_eq!(m.tally["1 zone_neutralised"].count, 1.0);
    let held = m.tally["1 zone_held_s"];
    assert!((m.scores[0] - 125.0 - held.side).abs() < 1e-9);
    assert!((m.player - 30.0 - held.man).abs() < 1e-9 && held.man > 0.0);
}

#[test]
/// (modes2) The first pass's referee (a `SetOwner` every 2 s while the war disagreed) is replaced by the war's owner
/// lock (sim5 R1): the islands locked once at the start, a take handed over once, and nothing asked again.
fn the_war_capture_is_locked_not_refereed() {
    let (mut m, cmds) = start(ADVANCE1);
    let locks: Vec<usize> = cmds
        .iter()
        .filter_map(|c| if let Command::Lock { island, lock: true } = c { Some(*island) } else { None })
        .collect();
    let zones: Vec<usize> = m.zones.iter().filter_map(|z| z.island).collect();
    assert_eq!(locks, zones);
    let alpha = island("FORGE");
    let cmds = run(&mut m, 11.0, &men(1, 3, alpha.x, alpha.z));
    assert_eq!(cmds.iter().filter(|c| **c == Command::SetOwner { island: 9, side: 1 }).count(), 1);
    // the war still says the RUNAWAY: not asked again (the lock is the war's: it cannot disagree but by a defect)
    let mut i = at(m.t, vec![]);
    i.islands[9].owner = 2;
    let mut n = 0;
    for _ in 0..40 {
        i.time = m.t + 0.1;
        n += m.step(&i).iter().filter(|c| matches!(c, Command::SetOwner { .. } | Command::Lock { .. })).count();
    }
    assert_eq!(n, 0);
    // a mode that does not mirror its zones locks nothing
    let (_, cmds) = start(&ADVANCE1.replace("\"mirror\": \"hold\"", "\"mirror\": \"push\""));
    assert!(!cmds.iter().any(|c| matches!(c, Command::Lock { .. })));
}

#[test]
fn advance_is_won_at_the_last_base_or_lost_on_time() {
    let (mut m, _) = start(ADVANCE1);
    for name in ["FORGE", "CITADEL", "CINDER", "IRONHOLD"] {
        let s = island(name);
        run(&mut m, 11.0, &men(1, 3, s.x, s.z));
    }
    let o = m.outcome.clone().unwrap();
    assert_eq!((o.winner, o.why.as_str()), (1, "TASK FORCE HOLDS DELTA (IRONHOLD)"));
    let src = ADVANCE1.replace("\"time\": 1800", "\"time\": 60");
    let (mut m, _) = start(&src);
    run(&mut m, 61.0, &[]);
    assert_eq!(m.outcome.unwrap().winner, 2);
    let d = builtin::mode("advance").unwrap();
    assert!(matches!(d.wins[1], Win::Time { limit: 1800.0, .. }));
}

/// A match driven by a scripted sequence of intakes (men moving, losses, saves) twice gives the same state; saved
/// halfway and read back, it goes on to the same end.
#[test]
fn determinism_and_save_and_read_back() {
    let script = |k: usize| -> Intake {
        let t = 100.0 + k as f64 * 0.1;
        let a = island("FORGE");
        let b = island("CITADEL");
        let f = (k % 600) as f64 / 600.0;
        let mut men = men(1, 2 + k % 3, a.x + (b.x - a.x) * f, a.z + (b.z - a.z) * f);
        men.extend(self::men(2, k % 4, b.x, b.z));
        let mut i = at(t, men);
        if k.is_multiple_of(97) {
            i.losses.push(Loss { side: 2, class: Class::Infantry, cause: "?".into(), by: 1, player: false });
        }
        if k.is_multiple_of(131) {
            i.saves.push(Save { side: 1, player: false });
        }
        i
    };
    let play = |from: Option<serde_json::Value>, a: usize, b: usize| {
        let mut m = match from {
            Some(v) => ModeState::load(&v).unwrap(),
            None => start(ADVANCE1).0,
        };
        let mut cmds = Vec::new();
        for k in a..b {
            cmds.extend(m.step(&script(k)));
        }
        (m, cmds)
    };
    let (m1, c1) = play(None, 1, 3000);
    let (m2, c2) = play(None, 1, 3000);
    assert_eq!(m1, m2);
    assert_eq!(c1, c2);
    assert_eq!(m1.save(), m2.save());
    // halfway saved as text and read back: the same state, and the same end
    let (h, _) = play(None, 1, 1500);
    let text = serde_json::to_string(&h.save()).unwrap();
    let back = ModeState::load(&serde_json::from_str(&text).unwrap()).unwrap();
    assert_eq!(back, h);
    let (m3, _) = play(Some(serde_json::from_str(&text).unwrap()), 1500, 3000);
    assert_eq!(m3, m1);
    assert!(m1.log.len() > 3, "{:?}", m1.log);
}

#[test]
fn lives_are_spent() {
    let src = builtin::SKIRMISH.replace(
        "\"wins\": [",
        "\"lives\": { \"start\": [3, 100], \"cost\": { \"infantry\": 1, \"vehicle\": 2 } }, \"wins\": [ { \"lives\": true },",
    );
    let (mut m, _) = start(&src);
    let mut i = at(100.1, vec![]);
    i.losses = vec![
        Loss { side: 1, class: Class::Vehicle, cause: "?".into(), by: 2, player: false },
        Loss { side: 1, class: Class::Infantry, cause: "?".into(), by: 2, player: false },
    ];
    m.step(&i);
    assert_eq!(m.lives, [0.0, 100.0]);
    assert_eq!(m.outcome.unwrap().winner, 2);
}

#[test]
fn a_match_crosses_threads() {
    fn send<T: Send + 'static>() {}
    send::<ModeState>();
    send::<ModeDef>();
    send::<Intake>();
    send::<Command>();
    let (m, _) = start(HOLD1);
    let back = std::thread::spawn(move || {
        let mut m = m;
        m.step(&at(101.0, vec![]));
        m
    })
    .join()
    .unwrap();
    assert_eq!(back.clock(), 1.0);
    assert!(back.score_line().starts_with("TASK FORCE 0  RUNAWAY 0  00:01  HOLD 0 / 0"), "{}", back.score_line());
}

/// Every built-in mode ends when the war does (its last win), with the war's result.
#[test]
fn the_wars_end_ends_every_match() {
    for n in ["advance", "hold", "skirmish", "campaign"] {
        let def = builtin::mode(n).unwrap();
        let (mut m, _) = ModeState::new(def, &at(100.0, vec![]), &|_, _| 10.0).unwrap();
        let mut i = at(101.0, vec![]);
        i.war_over = Some(("lose".into(), "OUR CARRIER WAS SUNK".into()));
        let cmds = m.step(&i);
        let o = m.outcome.clone().unwrap();
        assert_eq!((o.winner, o.why.as_str()), (2, "OUR CARRIER WAS SUNK"), "{n}");
        assert!(cmds.iter().any(|c| matches!(c, Command::End { winner: 2, .. })));
    }
}

/// (modes2) A match's record: the same intakes give the same bytes twice; it reads back equal; it carries the takes
/// with their times, the scores by side and by man with every event counted, the kills of the match only, the outcome
/// and why, the length, the definition's hash.
#[test]
fn a_match_record_is_the_same_bytes_twice() {
    use ngc_modes::record::{MatchRecord, WarEnd, def_sha256};
    let play = || {
        let (mut m, _) = start(ADVANCE1);
        let war0 = vec![KillRow { side: 2, what: "fighter".into(), cause: "aam".into(), by: 1, n: 4 }];
        // the table as the match began: four fighters lost before it (not the match's)
        let mut first = at(m.t, vec![]);
        first.kill_rows = Some(war0.clone());
        m.step(&first);
        m.kills_at_start = m.kills_seen.clone();
        for name in ["FORGE", "CITADEL", "CINDER", "IRONHOLD"] {
            let s = island(name);
            let mut me = men(1, 3, s.x, s.z);
            me[0].player = true;
            for _ in 0..110 {
                let mut i = at(m.t + 0.1, me.clone());
                let mut rows = war0.clone();
                rows.push(KillRow { side: 2, what: "ground marine".into(), cause: "player".into(), by: 1, n: 1 });
                i.kill_rows = Some(rows);
                m.step(&i);
            }
        }
        let war = WarEnd { time: m.t, steps: 4242, digest: format!("{:016x}", 0x1234u64), over: None };
        MatchRecord::new(&m, "test", 4, war)
    };
    let (a, b) = (play(), play());
    assert_eq!(a.to_bytes(), b.to_bytes());
    let back = MatchRecord::from_json(&serde_json::from_str(&a.to_bytes()).unwrap()).unwrap();
    assert_eq!(back, a);
    assert_eq!(a.def_sha256, def_sha256(&ModeDef::parse(ADVANCE1).unwrap().source));
    // four zones taken in order, each neutralised first, each by the TASK FORCE
    assert_eq!(a.zones.len(), 4);
    for z in &a.zones {
        assert_eq!(z.takes.iter().map(|t| (t.side, t.taken)).collect::<Vec<_>>(), [(1, false), (1, true)], "{z:?}");
        assert_eq!(z.holder, 1);
    }
    assert!(a.zones.windows(2).all(|w| w[0].takes[1].t < w[1].takes[1].t));
    let o = a.outcome.clone().unwrap();
    assert_eq!((o.winner, o.why.as_str()), (1, "TASK FORCE HOLDS DELTA (IRONHOLD)"));
    assert_eq!(a.length_s, o.t);
    // every event of the side counted: takes, neutralisations, the time held, the player's kill
    let tf = &a.sides[0].events;
    assert_eq!((tf["zone_taken"].count, tf["zone_taken"].points), (4.0, 400.0));
    assert_eq!(tf["kill:infantry"].count, 1.0);
    assert_eq!(a.sides[1].events["lost:infantry"].count, 1.0);
    // the player's own: his kill and his share of each take
    let me = &a.men[0].events;
    assert_eq!((me["zone_taken"].count, me["kill:infantry"].count), (4.0, 1.0));
    assert!((a.men[0].score - (4.0 * 20.0 + 4.0 * 10.0 + 5.0 + me["zone_held_s"].points)).abs() < 1e-9);
    // the match's kills only (the four fighters were before it)
    assert_eq!(a.kills.len(), 1);
    assert_eq!((a.kills[0].what.as_str(), a.kills[0].cause.as_str(), a.kills[0].n), ("ground marine", "player", 1));
    eprintln!("{}", a.line());
}

/// (modes2) The middle island: of the islands that are neither headquarters nor a cave, the one whose farther
/// headquarters is nearest; the built-in hold stands on it, mirrored (its island locked to the war's capture), and
/// both sides' commanders are given it.
#[test]
fn the_middle_island() {
    use ngc_modes::resolve::{cave, hq, middle};
    let w = world();
    let m = middle(&w, false).unwrap();
    let (a, b) = (hq(&w, 1).unwrap().pad, hq(&w, 2).unwrap().pad);
    let far = |p: [f64; 2]| (p[0] - a[0]).hypot(p[1] - a[1]).max((p[0] - b[0]).hypot(p[1] - b[1]));
    assert!(!cave(m) && m.kind != "hq");
    assert!(w.iter().filter(|i| !cave(i)).all(|i| far(i.pad) >= far(m.pad)));
    eprintln!("the middle island of the world's sites: {} ({:.0} m from the farther HQ)", m.name, far(m.pad));
    let (st, cmds) = start(builtin::HOLD);
    assert_eq!((st.zones[0].island, st.zones[0].name.as_str()), (Some(m.index), m.name.as_str()));
    assert_eq!(cmds[0], Command::Lock { island: m.index, lock: true });
    assert!(cmds.contains(&Command::Objective { side: 1, island: Some(m.index) }));
    assert!(cmds.contains(&Command::Objective { side: 2, island: Some(m.index) }));
}

/// (modes2) The built-in skirmish charges a side for each loss (`lost:<class>`), credited or not: a crash costs its
/// side as a kill would, and the killer gains nothing for a loss the war's kill table cannot credit (`none`).
#[test]
fn a_loss_costs_the_loser() {
    let (mut m, _) = start(builtin::SKIRMISH);
    let mut i = at(100.1, vec![]);
    i.classes = vec![("fighter".into(), Class::Aircraft)];
    i.kill_rows = Some(vec![
        KillRow { side: 2, what: "fighter".into(), cause: "aam".into(), by: 1, n: 1 },
        KillRow { side: 1, what: "fighter".into(), cause: "none".into(), by: 0, n: 1 },
    ]);
    m.step(&i);
    // the TASK FORCE: a fighter killed (30) and one lost to nothing (-15); the RUNAWAY: one lost (-15)
    assert_eq!(m.scores, [15.0, -15.0]);
}
