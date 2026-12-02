//! The war on a thread of its own (src/thread.rs, src/snap.rs): the same war as a loop's, every event once, smooth
//! motion at a program's frame rate from two snapshots, the ALBATROSS's deck at any frame time to a millimetre.
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use ngc_sim::check::digest;
use ngc_sim::snap::{Batch, DeckMotion, Snapshot};
use ngc_sim::thread::{Frame, Pace, ThreadOptions, WarThread};
use ngc_sim::{Order, Player, Sim, SimOptions, UnitState, V3, WORLD_AHEAD};

const DT: f64 = 1.0 / 60.0;

fn ground() -> &'static Vec<f32> {
    static G: OnceLock<Vec<f32>> = OnceLock::new();
    G.get_or_init(|| ngc_war::SimZone::new().bake())
}

/// A program's war (not SIM MODE: not headless, no telemetry, the lived-in world built ahead).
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

fn wait_held(war: &WarThread, steps: u64) -> std::sync::Arc<Snapshot> {
    let t = Instant::now();
    loop {
        if let Some(s) = war.latest()
            && s.steps >= steps
        {
            return s;
        }
        assert!(war.failed().is_none(), "the war's thread failed: {:?}", war.failed());
        assert!(t.elapsed() < Duration::from_secs(900), "the threaded war never got there");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The same seed, the same fixed dt, no player: the threaded war's digest at 600 s is the loop's (stepping as fast
/// as it can); and stepping against the wall clock (20 s of war a second) changes nothing either.
#[test]
fn threaded_war_is_the_loops_war() {
    let n = 36_000; // 600 s at 1/60
    let war = WarThread::spawn(
        &program(4),
        None,
        ThreadOptions { pace: Pace::Free, hold_at: Some(n), ..ThreadOptions::default() },
    );
    let mut sim = Sim::new(&program(4));
    let pl = Player::none();
    for _ in 0..n {
        sim.step(DT, &pl);
    }
    let want = (digest(&sim), sim.dice_drawn(), sim.time());
    let snap = wait_held(&war, n);
    let got = war.call(|s| (digest(s), s.dice_drawn(), s.time())).wait().unwrap();
    println!(
        "600 s: loop {:016x} {} dice t {}; threaded {:016x} {} dice t {}",
        want.0, want.1, want.2, got.0, got.1, got.2
    );
    assert_eq!(got, want);
    assert_eq!((snap.steps, snap.time), (n, want.2));
    let st = war.stats();
    println!(
        "threaded (free): {} steps, {} snapshots, step mean {:.3} ms, snapshot mean {:.3} ms (worst {:.3})",
        st.steps, st.snapshots, st.step_ms_mean, st.snap_ms_mean, st.snap_ms_max
    );
    war.stop();

    // against the wall clock
    let n = 1800;
    let war = WarThread::spawn(
        &program(21),
        None,
        ThreadOptions { pace: Pace::RealTime { rate: 20.0 }, hold_at: Some(n), ..ThreadOptions::default() },
    );
    let mut sim = Sim::new(&program(21));
    for _ in 0..n {
        sim.step(DT, &pl);
    }
    let t = Instant::now();
    wait_held(&war, n);
    let wall = t.elapsed().as_secs_f64();
    let got = war.call(|s| (digest(s), s.dice_drawn())).wait().unwrap();
    let st = war.stats();
    println!(
        "real time x20: 30 s of war in {wall:.2} s of wall time after the loop's; {} snapshots; let run slow {} times",
        st.snapshots, st.slow
    );
    assert_eq!(got, (digest(&sim), sim.dice_drawn()));
}

/// Every step's events, from a loop.
fn reference_events(seed: u32, n: u64) -> Batch {
    let mut sim = Sim::new(&program(seed));
    let pl = Player::none();
    let mut all = Batch::none();
    for _ in 0..n {
        sim.step(DT, &pl);
        let e = sim.events();
        all.append(Batch {
            first: sim.steps(),
            last: sim.steps(),
            war: e.war.to_vec(),
            ground: e.ground.to_vec(),
            lost: e.lost.to_vec(),
            hurt: e.hurt.to_vec(),
            feed: e.feed.to_vec(),
            deck_news: sim.deck_news().to_vec(),
        });
    }
    all
}

/// A reader reading every `every` (None: as fast as it can) until the war holds at `n`.
fn read_all(seed: u32, n: u64, every: Option<Duration>) -> (Batch, usize) {
    let mut war = WarThread::spawn(
        &program(seed),
        None,
        ThreadOptions { pace: Pace::Free, hold_at: Some(n), ..ThreadOptions::default() },
    );
    let mut all = Batch::none();
    let mut frames = 0;
    loop {
        if let Some(f) = war.frame() {
            frames += 1;
            if f.events.first <= f.events.last {
                assert!(all.first > all.last || f.events.first > all.last, "a step's events came twice");
            }
            all.append(f.events);
            if f.now.steps >= n {
                // (the last snapshot's events came with it)
                break;
            }
        }
        assert!(war.failed().is_none());
        match every {
            Some(d) => std::thread::sleep(d),
            None => std::hint::spin_loop(),
        }
    }
    (all, frames)
}

/// Each event reaches the program exactly once, however many steps pass between its frames: a slow reader (every
/// 40 ms) and a fast one (every half a millisecond) each get the loop's events, step for step, nothing twice or lost.
#[test]
fn events_once() {
    let n = 43_200; // twelve minutes
    let want = reference_events(4, n);
    let (slow, fs) = read_all(4, n, Some(Duration::from_millis(40)));
    let (fast, ff) = read_all(4, n, Some(Duration::from_micros(500)));
    println!(
        "twelve minutes: {} war effects, {} ground events, {} lost, {} feed lines; slow reader {} frames, fast {} frames",
        want.war.len(),
        want.ground.len(),
        want.lost.len(),
        want.feed.len(),
        fs,
        ff
    );
    assert!(!want.war.is_empty() && !want.feed.is_empty() && !want.lost.is_empty() && !want.ground.is_empty());
    assert!(ff > 10 * fs, "the fast reader reads far more often");
    for (name, got) in [("slow", &slow), ("fast", &fast)] {
        assert_eq!((got.first, got.last), (want.first, want.last), "{name}: the steps covered");
        assert_eq!(got.war, want.war, "{name}: the war's effects");
        assert_eq!(got.ground, want.ground, "{name}: the ground war's events");
        assert_eq!(got.lost, want.lost, "{name}: the losses");
        assert_eq!(got.feed, want.feed, "{name}: the feed");
        assert_eq!(got.hurt, want.hurt, "{name}: the player's hurts");
    }
}

/// The speed of the deck at a place (her velocity and the seaway's vertical motion of the deck there).
fn deck_speed(p: &ngc_sim::snap::ShipPose, at: V3, deck: f64) -> f64 {
    let (dx, dz) = (at[0] - p.x, at[2] - p.z);
    let (c, s) = (p.yaw.cos(), p.yaw.sin());
    let (lx, lz) = (dx * c - dz * s, dx * s + dz * c);
    let r = (lx * lx + lz * lz).sqrt();
    len([p.vx + p.w * r, p.point_vy(lx, deck, lz), p.vz + p.w * r])
}

fn len(v: V3) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// A program at 150 frames a second drawing a war that steps at 60, one step late between the last two snapshots
/// (the clock simulated: snapshot n is readable from its due time plus `lat`): no unit's place moves between two
/// frames by more than its speed allows over the frame (its speed the fastest of the snapshots it is drawn between),
/// beyond what the snapshot's lateness adds (a unit on a deck: the deck's speed counts).
#[test]
fn smooth_motion_at_150_hz() {
    let mut sim = Sim::new(&program(4));
    let pl = Player::none();
    while sim.time() < 390.0 {
        sim.step(DT, &pl);
    }
    let base = Instant::now();
    let due = |n: u64| base + Duration::from_secs_f64(n as f64 * DT);
    let mut snaps: Vec<std::sync::Arc<Snapshot>> = vec![std::sync::Arc::new(Snapshot::take(&sim, DT, due(0), 1.0))];
    for n in 1..=1200u64 {
        sim.step(DT, &pl);
        snaps.push(std::sync::Arc::new(Snapshot::take(&sim, DT, due(n), 1.0)));
    }
    for lat_ms in [0.0, 1.0, 3.0] {
        let lat = Duration::from_secs_f64(lat_ms / 1e3);
        let mut last: std::collections::HashMap<u64, (V3, f64, u64)> = Default::default();
        let (mut worst, mut worst_at, mut checked, mut fast) = (0.0f64, String::new(), 0usize, 0usize);
        let mut prev_show = f64::NEG_INFINITY;
        let mut over: std::collections::BTreeMap<String, (usize, f64, f64)> = Default::default();
        let mut max_dshow = 0.0f64;
        for k in 1..(1200 * 150 / 60 - 3) as u64 {
            let at = base + Duration::from_secs_f64(k as f64 / 150.0);
            // the newest snapshot readable then, and the one before it
            let n = (0..snaps.len()).rev().find(|&n| due(n as u64) + lat <= at).unwrap();
            if n == 0 {
                continue;
            }
            let f = Frame { now: snaps[n].clone(), prev: Some(snaps[n - 1].clone()), events: Batch::none() };
            let a = f.alpha(at);
            let show = f.prev.as_ref().unwrap().time + a * (f.now.time - f.prev.as_ref().unwrap().time);
            if prev_show.is_finite() {
                max_dshow = max_dshow.max(show - prev_show);
            }
            prev_show = show;
            for (u, p) in ngc_sim::thread::matched(&f.now.units, f.prev_units()) {
                let Some(p) = p else { continue };
                if u.state != p.state || matches!(u.state, UnitState::Dead | UnitState::Stowed) {
                    last.remove(&u.id);
                    continue;
                }
                let pos = ngc_sim::thread::lerp(p.pos, u.pos, a);
                // (a unit on a deck rides it: its own `vel` is its airframe's, the deck carries it; a Sea Knight on the
                // ALBATROSS's spot reports about half her speed)
                let deck = match (&f.now.albatross, u.state) {
                    // (the deck's motion there plus the airframe's own on its gear)
                    (Some(d), UnitState::OnDeck) => deck_speed(&d.pose, u.pos, d.deck) + len(u.vel).max(len(p.vel)),
                    _ => 0.0,
                };
                let v = len(u.vel).max(len(p.vel)).max(deck);
                if let Some((q, vq, kq)) = last.get(&u.id)
                    && *kq + 1 == k
                {
                    let step = len([pos[0] - q[0], pos[1] - q[1], pos[2] - q[2]]);
                    let allow = v.max(*vq) / 150.0;
                    if allow > 1e-6 {
                        checked += 1;
                        if v > 50.0 {
                            fast += 1;
                        }
                        let r = step / allow;
                        if r > 1.0 + lat_ms * 0.15 + 1e-6 {
                            let e = over
                                .entry(format!("{} {:?} {}", u.ty, u.state, u.id))
                                .or_insert((0usize, 0.0f64, 0.0f64));
                            e.0 += 1;
                            e.1 = e.1.max(r);
                            e.2 = v;
                        }
                        if r > worst {
                            worst = r;
                            worst_at = format!("{} {} at {:.2} s ({:.1} m/s)", u.ty, u.id, f.now.time, v);
                        }
                    }
                }
                last.insert(u.id, (pos, v, k));
            }
        }
        println!(
            "lateness {lat_ms} ms: {checked} frame-to-frame moves ({fast} of units over 50 m/s); the largest is {worst:.4} of the speed's allowance ({worst_at}); the shown time moved at most {:.3} ms a frame",
            max_dshow * 1e3
        );
        for (k, v) in &over {
            println!("  over: {k}: {} frames, worst {:.3}, speed {:.1}", v.0, v.1, v.2);
        }
        let bound = 1.0 + lat_ms * 1e-3 * 150.0 + 1e-6;
        assert!(fast > 500, "fast movers sampled");
        assert!(worst <= bound, "a jump beyond the speed: {worst} > {bound} ({worst_at})");
        assert!(max_dshow <= 1.0 / 150.0 + lat_ms * 1e-3 + 1e-9);
    }
}

/// Lagrange's cubic through four points at x.
fn cubic(xs: [f64; 4], ys: [f64; 4], x: f64) -> f64 {
    let mut s = 0.0;
    for i in 0..4 {
        let mut l = 1.0;
        for j in 0..4 {
            if i != j {
                l *= (x - xs[j]) / (xs[i] - xs[j]);
            }
        }
        s += ys[i] * l;
    }
    s
}

/// The ALBATROSS under way and turning in a state-7 sea: a point of her flight deck followed through thirty seconds at 150
/// frames a second, each frame placed from the newest snapshot by [`DeckMotion::at`], agrees with the war's own deck
/// height (`Sim::deck_at`): at the steps, carried a whole step on from the snapshot before; between them, with the
/// war's own heights through four steps round it (a cubic: its own error is micrometres).
#[test]
fn deck_to_a_millimetre() {
    // (the player commands: no CPU commander to send her elsewhere)
    let mut sim = Sim::new(&SimOptions { task_force_cpu: false, ..program(4) });
    let pl = Player::none();
    sim.set_sea(7.0, None);
    let id = sim.war().carrier.unwrap();
    while sim.time() < 40.0 {
        sim.step(DT, &pl);
    }
    // a destination behind her: she turns through the thirty seconds
    let u = sim.unit(id).unwrap();
    let (c, yaw) = (u.pos, u.yaw + 3.0);
    let said = sim.order(Order::OrderCarrier(c[0] - yaw.sin() * 1500.0, c[2] - yaw.cos() * 1500.0));
    println!("the order: '{said}', her path {:?}", sim.war().unit(id).unwrap().path.len());
    while sim.time() < 50.0 {
        sim.step(DT, &pl);
    }
    let (lx, lz) = (9.0, -40.0); // a point of the flight deck forward of the island
    let mut dm: Vec<DeckMotion> = Vec::new();
    let mut war_y: Vec<f64> = Vec::new();
    for _ in 0..=1803 {
        let d = DeckMotion::of(&sim, id).unwrap();
        let [x, z] = d.pose.to_world(lx, lz);
        war_y.push(sim.deck_at(id, x, z).unwrap());
        dm.push(d);
        sim.step(DT, &pl);
    }
    println!(
        "yaw {:.4} -> {:.4}, place ({:.0}, {:.0}) -> ({:.0}, {:.0})",
        dm[0].pose.yaw, dm[1800].pose.yaw, dm[0].pose.x, dm[0].pose.z, dm[1800].pose.x, dm[1800].pose.z
    );
    let speed = dm.iter().map(|d| d.speed).fold(0.0, f64::max);
    let turn = dm.iter().map(|d| d.pose.w.abs()).fold(0.0, f64::max);
    let heave = dm.iter().map(|d| d.pose.heave.abs()).fold(0.0, f64::max);
    let (mut at_steps, mut between, mut at0) = (0.0f64, 0.0f64, 0.0f64);
    let mut frames = 0;
    let mut worst_between = String::new();
    let mut kinks = 0;
    for k in 0..=4500u64 {
        let n = (2 * k / 5) as usize; // the newest step at or before frame k (k / 150 s against n / 60 s)
        let tau = (2 * k - 5 * n as u64) as f64 / 300.0;
        let t = dm[n].time + tau;
        let y = dm[n].deck_y(t, lx, lz);
        frames += 1;
        if tau == 0.0 {
            at0 = at0.max((y - war_y[n]).abs());
            if n > 0 {
                // the snapshot before carried a whole step on
                at_steps = at_steps.max((dm[n - 1].deck_y(dm[n].time, lx, lz) - war_y[n]).abs());
            }
        } else if n >= 1 {
            // (the war's heights through four steps make a smooth reference only where her helm's rates hold through
            // them: across a change of them (a turn's onset) the war's deck has a kink no cubic follows; those frames
            // are bounded by the whole step's check above)
            let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
            let helm = (n..=n + 2).all(|i| same(dm[i].acc_w, dm[n].acc_w) && same(dm[i].acc_speed, dm[n].acc_speed));
            if !helm {
                kinks += 1;
                continue;
            }
            let xs = [dm[n - 1].time, dm[n].time, dm[n + 1].time, dm[n + 2].time];
            let ys = [war_y[n - 1], war_y[n], war_y[n + 1], war_y[n + 2]];
            let e = (y - cubic(xs, ys, t)).abs();
            if e > between {
                between = e;
                worst_between = format!(
                    "at {:.3} s (acc_w {:.5} {:.5} {:.5} {:.5}, acc_speed {:.4} {:.4} {:.4})",
                    t,
                    dm[n - 1].acc_w,
                    dm[n].acc_w,
                    dm[n + 1].acc_w,
                    dm[n + 2].acc_w,
                    dm[n].acc_speed,
                    dm[n + 1].acc_speed,
                    dm[n + 2].acc_speed
                );
            }
        }
    }
    println!(
        "{frames} frames over 30 s (speed up to {speed:.1} m/s, turn up to {turn:.4} rad/s, heave up to {heave:.2} m): \
         the deck's height off the war's by at most {:.3e} m at the snapshot's own step, {:.3e} m a whole step on, \
         {:.3e} m between steps {worst_between} ({kinks} frames by a change of her helm left to the whole step's check)",
        at0, at_steps, between
    );
    assert!(heave > 0.2 && speed > 3.0 && turn > 0.01, "she rides a seaway under way, turning");
    assert!(at0 < 1e-9);
    assert!(at_steps < 1e-3, "a whole step on: {at_steps} m");
    assert!(between < 1e-3, "between the steps: {between} m");
}

/// The clock against the wall: paused, the war stands and calls are still answered; started again, it steps on. The
/// player's shots sent over several frames before one step all reach the war, once.
#[test]
fn calls_pause_and_the_players_shots() {
    let mut war = WarThread::spawn(&program(4), None, ThreadOptions::default());
    let t = Instant::now();
    while war.latest().is_none_or(|s| s.steps < 30) {
        assert!(t.elapsed() < Duration::from_secs(60) && war.failed().is_none());
        std::thread::sleep(Duration::from_millis(2));
    }
    war.pause(true);
    std::thread::sleep(Duration::from_millis(50));
    let a = war.latest().unwrap().steps;
    std::thread::sleep(Duration::from_millis(200));
    let id = war.call(|s| s.war().islands.len()).wait_for(Duration::from_secs(5));
    assert!(id.is_some_and(|n| n > 0), "a call is answered while paused");
    assert_eq!(war.latest().unwrap().steps, a, "paused: no step");
    assert_eq!(
        war.latest().unwrap().rate,
        0.0,
        "paused: the snapshot says the clock stands (a frame's war time is its own)"
    );
    // three frames' shots before the next step: a hovering Huey's bullets
    let c = war.latest().unwrap().units[0].pos;
    for _ in 0..3 {
        let mut p = Player::flying("air", "heli", [c[0] + 300.0, 80.0, c[2]], [0.0; 3]);
        p.fired = vec![ngc_sim::PlayerShot::Bullet { p: [c[0] + 300.0, 80.0, c[2]], v: [0.0, 0.0, -800.0] }];
        war.set_player(p);
    }
    let _ = war.frame();
    war.pause(false);
    let t = Instant::now();
    let mut shots = 0;
    while t.elapsed() < Duration::from_millis(500) {
        if let Some(f) = war.frame() {
            shots += f
                .events
                .war
                .iter()
                .filter(|e| matches!(e, ngc_war::war::WarFx::Shot { side: 1, kind, .. } if kind == "b"))
                .count();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let b = war.latest().unwrap().steps;
    println!("paused at step {a}; 0.5 s after starting again at step {b}; the player's bullets in the war: {shots}");
    assert!(b > a + 10, "started again, it steps");
    assert_eq!(shots, 3, "each frame's shot once");
}

/// (sim5, goal 2) A war that panics in a step stops and says so: the hook [`ThreadOptions::fail_at_step`] fails it
/// as it begins step 300 (in a wall-clock war running at 20x); `failed()` then gives the message, its place and the
/// step; the last snapshot stays readable (the step before); a call made before the failure and every call made
/// after it is answered (None) rather than left waiting; the other methods return; stop() joins the thread.
#[test]
fn a_failed_war_stops_and_says_so() {
    use ngc_sim::thread::FAIL_AT_STEP_MESSAGE;
    let fail = 300;
    let mut war = WarThread::spawn(
        &program(4),
        None,
        ThreadOptions { pace: Pace::RealTime { rate: 20.0 }, fail_at_step: Some(fail), ..ThreadOptions::default() },
    );
    // a call queued while the war runs; it may be served before the failure (Some) or dropped by it (None): either
    // way it is answered
    let early = war.call(|s| s.steps());
    let t = Instant::now();
    while war.failed().is_none() {
        assert!(t.elapsed() < Duration::from_secs(300), "the war never failed");
        std::thread::sleep(Duration::from_millis(5));
    }
    let msg = war.failed().unwrap();
    let f = war.failure().unwrap();
    println!("failed: {msg}");
    assert_eq!(f.message, format!("{FAIL_AT_STEP_MESSAGE} {fail}"));
    assert_eq!(f.step, fail);
    assert!(!f.in_call);
    assert!((f.time - (fail - 1) as f64 * DT).abs() < 1e-9, "the war time of the step: {}", f.time);
    assert!(f.location.as_deref().is_some_and(|l| l.contains("thread.rs")), "the place: {:?}", f.location);
    assert!(msg.starts_with(FAIL_AT_STEP_MESSAGE) && msg.contains("step 300"), "{msg}");
    // the last snapshot: readable, the war as of a step before the failure
    let fr = war.frame().expect("the last snapshot stays readable");
    assert!(fr.now.steps < fail && fr.now.steps + 6 >= fail, "the last snapshot's step {}", fr.now.steps);
    assert!(!fr.now.units.is_empty());
    assert_eq!(war.latest().unwrap().steps, fr.now.steps);
    // a second frame: the same snapshot, no events twice
    let fr2 = war.frame().unwrap();
    assert_eq!(fr2.now.steps, fr.now.steps);
    assert!(fr2.events.war.is_empty() && fr2.events.feed.is_empty());
    // calls: answered at once (None), never hung
    let t = Instant::now();
    let a = early.wait_for(Duration::from_secs(5));
    assert!(a.is_none() || a.unwrap() < fail);
    assert_eq!(war.call(|s| s.steps()).wait(), None);
    assert_eq!(war.research(1, "x").wait(), None);
    assert_eq!(war.hit([0.0, 10.0, 0.0], 1, 2.0, 10.0).wait(), None);
    war.set_player(Player::none());
    war.set_ear([0.0, 50.0, 0.0]);
    war.pause(true);
    war.hold_at(Some(10));
    war.blast([0.0, 0.0, 0.0], 5.0, 10.0, 1);
    let _ = war.stats();
    assert!(t.elapsed() < Duration::from_secs(5), "a call on the failed war waited");
    war.stop();
}

/// (sim5, goal 2) A call that panics fails the war the same way, and says it was a call.
#[test]
fn a_call_that_panics_fails_the_war() {
    let war = WarThread::spawn(
        &program(4),
        None,
        ThreadOptions { pace: Pace::Free, hold_at: Some(60), ..ThreadOptions::default() },
    );
    wait_held(&war, 60);
    assert_eq!(war.call(|_s| -> u64 { panic!("a call's own fault") }).wait(), None);
    let t = Instant::now();
    while war.failure().is_none() {
        assert!(t.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(2));
    }
    let f = war.failure().unwrap();
    println!("failed: {}", war.failed().unwrap());
    assert_eq!(f.message, "a call's own fault");
    assert!(f.in_call && f.step == 60, "{f:?}");
    assert_eq!(war.latest().unwrap().steps, 60);
    assert_eq!(war.call(|s| s.steps()).wait(), None);
}
