//! The threaded war's clock when the war cannot keep up (src/thread.rs, "Fixed steps"): behind by a few steps it
//! steps again at once to catch up (several steps to a snapshot) and keeps to the wall clock; behind by more than
//! `ThreadOptions::catch_up` steps it lets the war run slow: the clock is moved on (`ThreadStats::slow`, `slow_s`),
//! every step is still taken and none is lengthened, and the war's time falls behind the wall clock by `slow_s`.
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ngc_sim::snap::Snapshot;
use ngc_sim::thread::{Pace, ThreadOptions, WarThread};
use ngc_sim::{SimOptions, WORLD_AHEAD};

const DT: f64 = 1.0 / 60.0;

/// One clock test at a time: the other's war at full speed would load the machine under this one's timing.
static ONE: Mutex<()> = Mutex::new(());

fn ground() -> &'static Vec<f32> {
    static G: OnceLock<Vec<f32>> = OnceLock::new();
    G.get_or_init(|| ngc_war::SimZone::new().bake())
}

fn program(seed: u32) -> SimOptions {
    SimOptions {
        seed,
        headless: false,
        telemetry: false,
        world_ahead: Some(WORLD_AHEAD),
        grid: Some(Rc::new(ground().clone())),
        ..SimOptions::default()
    }
}

/// `a - b` in seconds, negative when `a` is earlier.
fn secs(a: Instant, b: Instant) -> f64 {
    if a >= b { (a - b).as_secs_f64() } else { -(b - a).as_secs_f64() }
}

fn wait(war: &WarThread, until: impl Fn(&Snapshot) -> bool) -> Arc<Snapshot> {
    let t = Instant::now();
    loop {
        if let Some(s) = war.latest()
            && until(&s)
        {
            return s;
        }
        assert!(war.failed().is_none(), "the war's thread failed: {:?}", war.failed());
        assert!(t.elapsed() < Duration::from_secs(600), "the threaded war never got there");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A war made too slow for real time: the clock at 1000 s of war a second of wall time asks a step every 17 us,
/// which no step of the war makes. Every round of five steps ends behind, so each is followed by a slow-down; the
/// steps are all taken (the war's time is the steps times dt), and the war's time plus what the clock was moved on
/// by is the clock's own time at the last snapshot.
#[test]
fn a_war_too_slow_for_its_clock_runs_slow() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    const RATE: f64 = 1000.0;
    const N: u64 = 1800;
    let mut war = WarThread::spawn(
        &program(4),
        None,
        ThreadOptions { pace: Pace::RealTime { rate: RATE }, hold_at: Some(0), ..ThreadOptions::default() },
    );
    wait(&war, |s| s.rate == 0.0);
    let a = war.stats();
    let t0 = Instant::now();
    war.hold_at(Some(N));
    let s = wait(&war, |s| s.steps >= N && s.rate == 0.0);
    let t1 = Instant::now();
    let b = war.stats();
    let f = war.frame().unwrap();
    // the last snapshot published while the war ran (the standing one at the hold is `now`)
    let run = f.prev.clone().expect("a snapshot of the running war");
    assert_eq!(f.now.steps, N);
    assert_eq!((run.steps, run.rate), (N, RATE));
    // every step taken, none skipped or lengthened
    assert_eq!(b.steps - a.steps, N, "steps counted");
    assert!((s.time - N as f64 * DT).abs() < 1e-9, "the war's time {} is not {N} steps", s.time);
    let rounds = b.snapshots - a.snapshots - 1;
    assert!(rounds >= N / 5, "{rounds} snapshots: a round took more than the catch-up's five steps");
    // the war ran slow at almost every round (a round of the war's first, emptiest steps may keep up)
    let slow = b.slow - a.slow;
    assert!(slow as f64 >= 0.9 * rounds as f64, "{slow} slow-downs in {rounds} rounds");
    // behind the wall clock: the war's time is short of the clock's by what it was moved on by
    let wall = (t1 - t0).as_secs_f64() * RATE;
    let war_t = s.time;
    assert!(war_t + b.slow_s <= wall + 5.0 * DT + 1e-6, "{war_t} + {} over the wall clock's {wall}", b.slow_s);
    assert!(war_t < 0.5 * wall, "the war's time {war_t} kept up with the clock's {wall}");
    // exactly, against the clock's start (when the war's thread took the hold away: after t0)
    let clock = secs(run.due, t0) * RATE;
    let gap = clock - (war_t + b.slow_s);
    // (the thread may take its clock's start a few microseconds before it reads the hold's message)
    assert!(
        (-0.002 * RATE..0.05 * RATE).contains(&gap),
        "the clock's {clock} against the war's {war_t} + {}",
        b.slow_s
    );
    println!(
        "{N} steps in {:.0} ms of wall time ({wall:.0} s on a clock at {RATE}x): {rounds} rounds, {slow} slow-downs, \
         the war {war_t:.1} s, behind by {:.1} s; the clock's start {:.3} ms after the call",
        (t1 - t0).as_secs_f64() * 1e3,
        b.slow_s,
        gap / RATE * 1e3
    );
}

/// The war at the game's rate, stalled by a call on its thread: 45 ms (under three steps behind) is caught up at once,
/// several steps to a snapshot, with no slow-down and the war's time kept to the wall clock; 250 ms (15 steps) is more
/// than the catch-up's five: one slow-down, the clock moved on by the rest, and the war's time behind the wall clock
/// by that much from then on.
#[test]
fn a_stalled_war_catches_up_then_runs_slow() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let war = WarThread::spawn(&program(4), None, ThreadOptions::default());
    let s0 = wait(&war, |s| s.steps >= 30);
    let a = war.stats();
    let t_a = Instant::now();
    // a short stall: caught up (the call runs between steps, up to a step before the next is due: 45 ms leaves the
    // war 1.7 to 2.7 steps behind, so at least two steps follow at once, and 38 ms to spare before the catch-up's five)
    war.call(|_| std::thread::sleep(Duration::from_millis(45))).wait();
    let s1 = wait(&war, |s| s.steps >= s0.steps + 30);
    let b = war.stats();
    let caught = (b.steps - a.steps) - (b.snapshots - a.snapshots);
    assert_eq!(b.slow, a.slow, "a 45 ms stall let the war run slow (a loaded machine stalls it more)");
    assert!(caught >= 1, "no snapshot carried more than one step after the stall");
    assert!((s1.time - s1.steps as f64 * DT).abs() < 1e-9);
    // a long stall: one slow-down
    let t_c = Instant::now();
    war.call(|_| std::thread::sleep(Duration::from_millis(250))).wait();
    let s2 = wait(&war, |s| s.steps >= s1.steps + 60);
    let c = war.stats();
    assert!(c.slow > b.slow, "a 250 ms stall did not let the war run slow");
    let moved = c.slow_s - b.slow_s;
    // (15 steps behind, five caught up: about 10 steps, 0.167 s; one step either way for the stall's edges)
    assert!((0.10..0.26).contains(&moved), "the clock moved on by {moved} s");
    assert!((s2.time - s2.steps as f64 * DT).abs() < 1e-9, "a step skipped or lengthened");
    // the war's time against its clock: behind by exactly what the clock was moved on by (each snapshot's `due`
    // is the wall instant its war time stands for); and against the test's own wall clock within three steps
    let t_d = Instant::now();
    let s3 = war.latest().unwrap();
    let ran = s3.time - s0.time;
    let moved_all = c.slow_s - a.slow_s;
    let clock = secs(s3.due, s0.due);
    assert!(
        (clock - ran - moved_all).abs() < 1e-6,
        "{ran} s of war in {clock} s of its clock, moved on by {moved_all}"
    );
    let wall = secs(t_d, t_a);
    assert!((wall - ran - moved_all).abs() < 3.0 * DT, "{ran} s of war in {wall} s of wall time");
    println!(
        "45 ms stall: {caught} extra steps caught up, no slow-down; 250 ms stall ({:.0} ms after the first): \
         {} slow-down, the clock moved on by {moved:.3} s; {ran:.3} s of war in {wall:.3} s of wall time",
        (t_c - t_a).as_secs_f64() * 1e3,
        c.slow - b.slow
    );
    drop(war);
}
