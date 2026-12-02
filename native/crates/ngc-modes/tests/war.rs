//! A mode on the war itself, for a few seconds of war (the heavy matches are examples/match.rs): the campaign changes
//! nothing; advance resolves its chain on the war's own pads and hands the islands over; the hill on the war's own
//! terrain; a mode attached to and stepped from a threaded war.
use ngc_modes::intake::Intake;
use ngc_modes::join::{apply, attach_sim, attach_thread, intake_of_sim};
use ngc_modes::{Command, builtin};
use ngc_sim::check::digest;
use ngc_sim::thread::{Pace, ThreadOptions, WarThread};
use ngc_sim::{Player, Sim, SimOptions};

const DT: f64 = 1.0 / 60.0;
const STEPS: u64 = 300;

fn opts() -> SimOptions {
    SimOptions { seed: 4, ..SimOptions::default() }
}

#[test]
fn the_campaign_changes_nothing_and_advance_hands_the_islands_over() {
    let pl = Player::none();
    let mut bare = Sim::new(&opts());
    for _ in 0..STEPS {
        bare.step(DT, &pl);
    }
    let mut sim = Sim::new(&opts());
    let (mut m, cmds) = attach_sim(builtin::mode("campaign").unwrap(), &sim).unwrap();
    assert!(cmds.is_empty());
    let mut all = Vec::new();
    for _ in 0..STEPS {
        sim.step(DT, &pl);
        let c = m.step(&intake_of_sim(&sim, DT, None));
        apply(&mut sim, &c);
        all.extend(c);
    }
    assert!(all.is_empty(), "{all:?}");
    assert_eq!((digest(&sim), sim.dice_drawn()), (digest(&bare), bare.dice_drawn()));
    eprintln!("campaign: digest {:016x} at {} steps, the score line {}", digest(&sim), STEPS, m.score_line());

    // advance on the war's own pads (modes2: the chain without caves, IRONHOLD the RUNAWAY's base): every zone's
    // island locked (R1), none handed over (`hand_over: false`), Marines and a wave of 12 to FORGE, the RUNAWAY's 3
    // machines to defend it, each side's objective (R2)
    let (a, cmds) = attach_sim(builtin::mode("advance").unwrap(), &sim).unwrap();
    let names: Vec<&str> = a.zones.iter().map(|z| z.name.as_str()).collect();
    assert_eq!(names, ["ALPHA (FORGE)", "BRAVO (WELLSPRING)", "CHARLIE (SPIRE)", "DELTA (ANVIL)"]);
    let isl: Vec<usize> = a.zones.iter().map(|z| z.island.unwrap()).collect();
    let locks: Vec<Command> = isl.iter().map(|&i| Command::Lock { island: i, lock: true }).collect();
    assert_eq!(cmds[..4], locks[..]);
    eprintln!("advance's commands at the attach: {cmds:?}");
    assert!(cmds.contains(&Command::SendDrone { island: 9 }));
    assert!(cmds.contains(&Command::Objective { side: 1, island: Some(9) }));
    assert!(!cmds.iter().any(|c| matches!(c, Command::SetOwner { .. })));
    assert_eq!(cmds.iter().filter(|c| matches!(c, Command::AddSquad { .. })).count(), 2);
    let owners0: Vec<u8> = isl.iter().map(|&i| sim.islands().find(|x| x.index == i).unwrap().owner).collect();
    apply(&mut sim, &cmds);
    let isles: Vec<(u8, bool)> =
        isl.iter().map(|&i| sim.islands().find(|x| x.index == i).map(|x| (x.owner, x.locked)).unwrap()).collect();
    assert_eq!(isles, owners0.iter().map(|&o| (o, true)).collect::<Vec<_>>());
    for _ in 0..60 {
        sim.step(DT, &pl);
    }
    assert!(sim.over().is_none());
    // the kill table is the intake's (no stand-in): the snapshot's rows, as they are
    let i = intake_of_sim(&sim, DT, None);
    let rows = i.kill_rows.unwrap();
    assert_eq!(rows.len(), sim.kills().rows.len());
    assert!(i.losses.is_empty() && rows.iter().all(|r| r.cause != "?"));

    // (modes2) hold on the war's own pads: the middle island, not a cave
    let (h, _) = attach_sim(builtin::mode("hold").unwrap(), &sim).unwrap();
    let z = &h.zones[0];
    eprintln!("the middle: {} ({}, {})", z.name, z.x, z.z);
    assert_eq!(z.name, "WELLSPRING");
}

#[test]
fn a_mode_on_a_threaded_war() {
    let mut war =
        WarThread::spawn(&opts(), None, ThreadOptions { pace: Pace::Free, hold_at: Some(120), ..Default::default() });
    let (mut m, cmds) = attach_thread(builtin::mode("skirmish").unwrap(), &war).wait().unwrap().unwrap();
    assert!(cmds.is_empty());
    let t = std::time::Instant::now();
    let mut stepped = 0;
    while t.elapsed() < std::time::Duration::from_secs(300) {
        if let Some(f) = war.frame() {
            m.step(&Intake::from_frame(&f.now, &f.events, None));
            stepped += 1;
            if f.now.steps >= 120 {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(stepped > 0 && m.clock() > 0.0, "{stepped} {}", m.clock());
    war.stop();
}

/// (modes2) A match's record on the war: two wars of the same seed with the same definition attached, stepped the
/// same, give the same bytes (the war's digest at the end in them).
#[test]
fn a_match_record_on_the_war_is_the_same_bytes_twice() {
    use ngc_modes::MatchRecord;
    let play = || {
        let pl = Player::none();
        let mut sim = Sim::new(&opts());
        let (mut m, cmds) = attach_sim(builtin::mode("advance").unwrap(), &sim).unwrap();
        apply(&mut sim, &cmds);
        for _ in 0..STEPS {
            sim.step(DT, &pl);
            let c = m.step(&intake_of_sim(&sim, DT, None));
            apply(&mut sim, &c);
        }
        MatchRecord::of_sim(&m, &sim, "test", 4).to_bytes()
    };
    let (a, b) = (play(), play());
    assert_eq!(a, b);
    let r = MatchRecord::from_json(&serde_json::from_str(&a).unwrap()).unwrap();
    eprintln!("{} ({} bytes; the war's digest {})", r.line(), a.len(), r.war.digest);
    assert_eq!((r.seed, r.mode.as_str(), r.war.steps), (4, "advance", STEPS));
}
