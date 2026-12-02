//! The war on a thread of its own: [`WarThread`] builds a [`Sim`] on a thread it starts, steps it at a fixed dt
//! against the wall clock, and publishes after each round of steps a [`Snapshot`] (every view a program draws from, as
//! owned data behind an `Arc`); the program sends what it knows (the [`Player`], the listener, its calls on the war)
//! and reads back a [`Frame`] each frame: the last two snapshots, and the events and the feed of every step since its
//! last frame, each exactly once.
//!
//! # Fixed steps (a departure from the JS)
//!
//! main.js steps the war once a frame with the frame's own dt (clamped to [1e-3, 0.1] s): the war it plays depends on
//! the frame rate. Here the war steps at [`ThreadOptions::dt`] (1/60 s) whatever the program's frame rate: step n is
//! due on the wall clock at the clock's start + n dt; the thread sleeps until it is due; when it falls behind it steps
//! again at once, up to [`ThreadOptions::catch_up`] steps in a row, and then lets the war run slow (its clock is moved
//! on) rather than skip or lengthen a step. The same seed, the same dt and the same player's messages give the same
//! war (with a player in it the war depends on which step his messages reach: that is the wall clock's).
//!
//! # A program's loop
//!
//! ```no_run
//! use ngc_sim::thread::{ThreadOptions, WarThread};
//! use ngc_sim::{Player, SimOptions};
//! let mut war = WarThread::spawn(
//!     &SimOptions { headless: false, telemetry: false, ..Default::default() },
//!     None,
//!     ThreadOptions::default(),
//! );
//! loop {
//!     war.set_player(Player::none()); // the player as his craft has him this frame (shots fired accumulate)
//!     war.set_ear([0.0, 50.0, 0.0]); // the camera
//!     let Some(f) = war.frame() else { continue }; // None until the war is built
//!     let at = std::time::Instant::now();
//!     let alpha = f.alpha(at); // draw the war one step late, between f.prev and f.now
//!     for (u, prev) in ngc_sim::thread::matched(&f.now.units, f.prev_units()) {
//!         let pos = ngc_sim::thread::lerp(prev.map_or(u.pos, |p| p.pos), u.pos, alpha);
//!         # let _ = pos;
//!     }
//!     let deck = f.now.albatross.as_ref().map(|d| d.at(f.war_time(at))); // her pose now, for the flight models
//!     for line in &f.events.feed { /* the ticker */ let _ = line; }
//!     # let _ = deck;
//!     # break;
//! }
//! ```
use std::panic::AssertUnwindSafe;
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::snap::{Batch, Keyed, Snapshot};
use crate::view::{Quat, V3};
use crate::{Fog, Order, Player, Sim, SimOptions, TechStart};

/// How the war's thread keeps time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// Against the wall clock: `rate` seconds of war a second (1 the game; more, a fast-forward).
    RealTime { rate: f64 },
    /// As fast as it can, publishing after every [`ThreadOptions::catch_up`] steps (tests, a warp, a bench).
    Free,
}

/// How the war's thread steps it.
#[derive(Clone, Debug)]
pub struct ThreadOptions {
    /// The fixed step (s of war; 1/60).
    pub dt: f64,
    /// The most steps run in a row to catch up with the clock before the war is let run slow (5).
    pub catch_up: u32,
    pub pace: Pace,
    /// Seconds of war stepped at once before the clock starts (main.js has none; the program's `--warp`).
    pub warp: f64,
    /// The war holds once it has taken this many steps (calls are still served): tests and tools.
    pub hold_at: Option<u64>,
    /// (a test hook, sim5) The war panics as it begins step `n` (1 the first step: the warp's steps count), with the
    /// message [`FAIL_AT_STEP_MESSAGE`] and the step: so that a program can prove what it does with a war that has
    /// failed ([`WarThread::failed`]). None (the default): never.
    pub fail_at_step: Option<u64>,
}
impl Default for ThreadOptions {
    fn default() -> Self {
        ThreadOptions {
            dt: 1.0 / 60.0,
            catch_up: 5,
            pace: Pace::RealTime { rate: 1.0 },
            warp: 0.0,
            hold_at: None,
            fail_at_step: None,
        }
    }
}

/// The message of the panic [`ThreadOptions::fail_at_step`] makes ("the test hook: the war fails at step 600").
pub const FAIL_AT_STEP_MESSAGE: &str = "the test hook: the war fails at step";

/// Why the war's thread stopped ([`WarThread::failure`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    /// The panic's message.
    pub message: String,
    /// Where it panicked (`file:line`; None when a program's own panic hook replaced the one this module chains in).
    pub location: Option<String>,
    /// The step that was being taken (1 the first; 0: building the war); in a call: the last step taken.
    pub step: u64,
    /// The war time at the start of that step (s); in a call: before the last step taken.
    pub time: f64,
    /// It panicked in a call ([`WarThread::call`]) rather than in a step.
    pub in_call: bool,
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)?;
        if let Some(l) = &self.location {
            write!(f, " at {l}")?;
        }
        write!(
            f,
            " ({} {}, war time {:.2} s)",
            if self.in_call { "a call after step" } else { "step" },
            self.step,
            self.time
        )
    }
}

std::thread_local! {
    /// The war's thread's last panic's place (the hook below writes it).
    static PANIC_AT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}
static HOOK: std::sync::Once = std::sync::Once::new();
/// Chains a panic hook (once per process) that notes a panic's place on the war's threads; the hook before it still
/// runs for every panic (the message on stderr as usual).
fn note_panics() {
    HOOK.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if std::thread::current().name() == Some(THREAD_NAME) {
                let at = info.location().map(|l| format!("{}:{}", l.file(), l.line()));
                PANIC_AT.with(|p| *p.borrow_mut() = at);
            }
            prev(info);
        }));
    });
}
const THREAD_NAME: &str = "ngc-war";

/// What the war's thread has done (for a program's report beside its frame times).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThreadStats {
    /// Steps taken, snapshots published.
    pub steps: u64,
    pub snapshots: u64,
    /// Times the war fell more than [`ThreadOptions::catch_up`] steps behind and was let run slow, and the war time
    /// (s) the clock was moved on by then.
    pub slow: u64,
    pub slow_s: f64,
    /// The last step's and the worst step's cost (ms), the mean step (ms).
    pub step_ms: f64,
    pub step_ms_max: f64,
    pub step_ms_mean: f64,
    /// The last snapshot's build (ms), the worst, the mean.
    pub snap_ms: f64,
    pub snap_ms_max: f64,
    pub snap_ms_mean: f64,
    /// Building the war (`Sim::new`, ms) and the warp (ms).
    pub build_ms: f64,
    pub warp_ms: f64,
}

type Job = Box<dyn FnOnce(&mut Sim) + Send>;

#[derive(Default)]
struct Inbox {
    player: Option<Player>,
    ear: Option<V3>,
    jobs: Vec<Job>,
    paused: bool,
    hold_at: Option<u64>,
    stop: bool,
    /// The war's thread has failed: calls are not queued (their answers come back None at once).
    dead: bool,
}

struct Outbox {
    now: Option<Arc<Snapshot>>,
    prev: Option<Arc<Snapshot>>,
    events: Batch,
    stats: ThreadStats,
    failed: Option<Failure>,
}

struct Shared {
    inbox: Mutex<Inbox>,
    wake: Condvar,
    outbox: Mutex<Outbox>,
    /// Where the war's thread is (for a failure's report): the step being taken (0 before the first), its war time's
    /// bits, and whether a call is running.
    at_step: std::sync::atomic::AtomicU64,
    at_time: std::sync::atomic::AtomicU64,
    in_call: std::sync::atomic::AtomicBool,
}
impl Shared {
    fn inbox(&self) -> MutexGuard<'_, Inbox> {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn outbox(&self) -> MutexGuard<'_, Outbox> {
        self.outbox.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// [`SimOptions`] without its `Rc` (sent to the war's thread; the ground travels as a `Vec`).
struct Spec {
    seed: u32,
    tech: TechStart,
    blue_doctrine: String,
    red_doctrine: String,
    red_copy: bool,
    task_force_cpu: bool,
    sea_state: f64,
    ear: [f64; 3],
    bake_rows: usize,
    headless: bool,
    strike_wing: bool,
    telemetry: bool,
    world_ahead: Option<f64>,
    scale: ngc_air::rounds::Scale,
    terrain: crate::TerrainProfile,
}
impl Spec {
    fn of(o: &SimOptions) -> Spec {
        let SimOptions {
            seed,
            tech,
            blue_doctrine,
            red_doctrine,
            red_copy,
            task_force_cpu,
            sea_state,
            grid: _,
            ear,
            bake_rows,
            headless,
            strike_wing,
            telemetry,
            world_ahead,
            scale,
            terrain,
        } = o.clone();
        Spec {
            seed,
            tech,
            blue_doctrine,
            red_doctrine,
            red_copy,
            task_force_cpu,
            sea_state,
            ear,
            bake_rows,
            headless,
            strike_wing,
            telemetry,
            world_ahead,
            scale,
            terrain,
        }
    }
    fn options(self, grid: Option<Vec<f32>>) -> SimOptions {
        SimOptions {
            seed: self.seed,
            tech: self.tech,
            blue_doctrine: self.blue_doctrine,
            red_doctrine: self.red_doctrine,
            red_copy: self.red_copy,
            task_force_cpu: self.task_force_cpu,
            sea_state: self.sea_state,
            grid: grid.map(std::rc::Rc::new),
            ear: self.ear,
            bake_rows: self.bake_rows,
            headless: self.headless,
            strike_wing: self.strike_wing,
            telemetry: self.telemetry,
            world_ahead: self.world_ahead,
            scale: self.scale,
            terrain: self.terrain,
        }
    }
}

/// The answer to a call on the war ([`WarThread::call`]): it arrives once the call has run (at the war's next step).
pub struct Answer<R>(mpsc::Receiver<R>);
impl<R> Answer<R> {
    /// The answer if it has arrived (once: a second take is None).
    pub fn try_take(&self) -> Option<R> {
        self.0.try_recv().ok()
    }
    /// Waits for it (None: the war's thread is gone).
    pub fn wait(self) -> Option<R> {
        self.0.recv().ok()
    }
    /// Waits for it at most `d`.
    pub fn wait_for(&self, d: Duration) -> Option<R> {
        self.0.recv_timeout(d).ok()
    }
}

/// What a program reads each frame: the war's last two snapshots and the events since its last frame.
#[derive(Clone, Debug)]
pub struct Frame {
    /// The war as of its last published step.
    pub now: Arc<Snapshot>,
    /// The snapshot before it (None: the first).
    pub prev: Option<Arc<Snapshot>>,
    /// The events and the feed of every step since the program's last [`WarThread::frame`] (each once).
    pub events: Batch,
}
impl Frame {
    /// The present war time at wall instant `at` by the war's clock: `now.time` plus the time since it was due,
    /// held between `now.time` and one step past it (a war that does not run on the wall clock: `now.time`).
    pub fn war_time(&self, at: Instant) -> f64 {
        let n = &self.now;
        if n.rate <= 0.0 {
            return n.time;
        }
        let since = at.saturating_duration_since(n.due).as_secs_f64() * n.rate;
        n.time + since.min(n.dt)
    }
    /// The war time to draw at `at` when drawing one step late (interpolation): [`Frame::war_time`] less a step.
    pub fn show_time(&self, at: Instant) -> f64 {
        self.war_time(at) - self.now.dt
    }
    /// Where [`Frame::show_time`] falls between `prev` (0) and `now` (1).
    pub fn alpha(&self, at: Instant) -> f64 {
        let Some(p) = self.prev.as_ref() else { return 1.0 };
        let span = self.now.time - p.time;
        if span.is_nan() || span <= 0.0 {
            return 1.0;
        }
        ((self.show_time(at) - p.time) / span).clamp(0.0, 1.0)
    }
    /// Seconds of war since `now` at `at` (extrapolation along the views' velocities instead: `pos + vel * tau`).
    pub fn tau(&self, at: Instant) -> f64 {
        self.war_time(at) - self.now.time
    }
    /// The previous snapshot's units (empty without one).
    pub fn prev_units(&self) -> &[crate::snap::Unit] {
        self.prev.as_ref().map_or(&[], |p| &p.units)
    }
    /// Every unit of `now` placed at `alpha` between its place in `prev` and in `now` (position lerped, attitude
    /// slerped; a unit new in `now` at its place there).
    pub fn unit_poses(&self, alpha: f64) -> Vec<(u64, V3, Quat)> {
        matched(&self.now.units, self.prev_units())
            .map(|(u, p)| match p {
                Some(p) => (u.id, lerp(p.pos, u.pos, alpha), slerp(p.att, u.att, alpha)),
                None => (u.id, u.pos, u.att),
            })
            .collect()
    }
}

/// Each record of `now` with the record of the same identity in `prev` (None: new). Both lists are in the war's
/// order, so this walks them together and searches only where they part.
pub fn matched<'a, T: Keyed>(now: &'a [T], prev: &'a [T]) -> impl Iterator<Item = (&'a T, Option<&'a T>)> {
    let mut j = 0;
    now.iter().map(move |u| {
        let k = u.key();
        let hit = if prev.get(j).is_some_and(|p| p.key() == k) {
            Some(j)
        } else if prev.get(j + 1).is_some_and(|p| p.key() == k) {
            Some(j + 1)
        } else {
            prev.iter().position(|p| p.key() == k)
        };
        match hit {
            Some(i) => {
                j = i + 1;
                Some(&prev[i])
            }
            None => None,
        }
        .map_or((u, None), |p| (u, Some(p)))
    })
}

/// `a + (b - a) t`.
pub fn lerp(a: V3, b: V3, t: f64) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// three.js `Quaternion.slerp` between two `[x, y, z, w]`.
pub fn slerp(a: Quat, b: Quat, t: f64) -> Quat {
    use ngc_core::three::Quaternion;
    let q = Quaternion::new(a[0], a[1], a[2], a[3]).slerp(Quaternion::new(b[0], b[1], b[2], b[3]), t);
    [q.x, q.y, q.z, q.w]
}
/// An angle (rad) from `a` towards `b` the short way round.
pub fn lerp_angle(a: f64, b: f64, t: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    let d = (b - a).rem_euclid(tau);
    let d = if d > std::f64::consts::PI { d - tau } else { d };
    a + d * t
}

/// The war on a thread of its own (see the module's doc). Dropping it stops the thread and waits for it.
pub struct WarThread {
    shared: Arc<Shared>,
    handle: Option<JoinHandle<()>>,
}

impl WarThread {
    /// Starts the war's thread: it builds the war from `options` (with `ground`, the zone's table baked beforehand:
    /// `SimOptions::grid` is used when `ground` is None, else the thread bakes it, ~5 s), steps the warp, publishes
    /// the first snapshot and starts the clock.
    pub fn spawn(options: &SimOptions, ground: Option<Vec<f32>>, thread: ThreadOptions) -> WarThread {
        let spec = Spec::of(options);
        let ground = ground.or_else(|| options.grid.as_ref().map(|g| g.to_vec()));
        let shared = Arc::new(Shared {
            inbox: Mutex::new(Inbox { hold_at: thread.hold_at, ..Default::default() }),
            wake: Condvar::new(),
            outbox: Mutex::new(Outbox {
                now: None,
                prev: None,
                events: Batch::none(),
                stats: ThreadStats::default(),
                failed: None,
            }),
            at_step: Default::default(),
            at_time: Default::default(),
            in_call: Default::default(),
        });
        note_panics();
        let sh = shared.clone();
        let handle = std::thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || {
                let r = std::panic::catch_unwind(AssertUnwindSafe(|| run(&sh, spec, ground, thread)));
                if let Err(e) = r {
                    let message = e
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                        .unwrap_or_else(|| "the war's thread panicked".into());
                    use std::sync::atomic::Ordering::Relaxed;
                    let failure = Failure {
                        message,
                        location: PANIC_AT.with(|p| p.borrow_mut().take()),
                        step: sh.at_step.load(Relaxed),
                        time: f64::from_bits(sh.at_time.load(Relaxed)),
                        in_call: sh.in_call.load(Relaxed),
                    };
                    // every call queued and every call made from now on is answered (None) rather than left waiting
                    let jobs = {
                        let mut ib = sh.inbox();
                        ib.dead = true;
                        std::mem::take(&mut ib.jobs)
                    };
                    drop(jobs);
                    sh.outbox().failed = Some(failure);
                }
            })
            .expect("the war's thread");
        WarThread { shared, handle: Some(handle) }
    }

    /// The frame's read: the last two snapshots and every event since the last call (None until the war is built).
    pub fn frame(&mut self) -> Option<Frame> {
        let mut ob = self.shared.outbox();
        let now = ob.now.clone()?;
        let prev = ob.prev.clone();
        let events = std::mem::replace(&mut ob.events, Batch::none());
        Some(Frame { now, prev, events })
    }
    /// The last snapshot, leaving the events where they are.
    pub fn latest(&self) -> Option<Arc<Snapshot>> {
        self.shared.outbox().now.clone()
    }
    /// The thread's counts and costs.
    pub fn stats(&self) -> ThreadStats {
        self.shared.outbox().stats
    }
    /// The war's thread panicked: why, as one line ([`Failure`]'s `Display`: the message, its place, the step and the
    /// war time). The last snapshot stays readable ([`WarThread::frame`], [`WarThread::latest`]); every call made
    /// since is answered at once with None ([`Answer::wait`]), and the other methods return at once.
    pub fn failed(&self) -> Option<String> {
        self.shared.outbox().failed.as_ref().map(|f| f.to_string())
    }
    /// [`WarThread::failed`] as its parts.
    pub fn failure(&self) -> Option<Failure> {
        self.shared.outbox().failed.clone()
    }

    /// The player as the war reads him from this frame on (craft.js `PL`). What he fired accumulates over the frames
    /// until the war's next step takes it (each shot once, in order); the rest is the latest sent.
    pub fn set_player(&self, mut p: Player) {
        let mut ib = self.shared.inbox();
        if let Some(mut old) = ib.player.take() {
            old.fired.append(&mut p.fired);
            p.fired = old.fired;
        }
        ib.player = Some(p);
    }
    /// The listener (the camera) from the next step on ([`Sim::set_ear`]).
    pub fn set_ear(&self, ear: V3) {
        self.shared.inbox().ear = Some(ear);
    }
    /// Stops the war's clock (the game paused: calls are still served at once) or starts it again.
    pub fn pause(&self, on: bool) {
        self.shared.inbox().paused = on;
        self.shared.wake.notify_all();
    }
    /// Holds the war once it has taken `steps` steps (None: never).
    pub fn hold_at(&self, steps: Option<u64>) {
        self.shared.inbox().hold_at = steps;
        self.shared.wake.notify_all();
    }

    /// Runs `f` on the war between two steps (before the next one; at once while it is paused or held), in the order
    /// the calls were made; its answer comes back on the [`Answer`]. Everything [`Sim`] offers is reachable so; the
    /// methods below are the program's usual calls.
    pub fn call<R: Send + 'static>(&self, f: impl FnOnce(&mut Sim) -> R + Send + 'static) -> Answer<R> {
        let (tx, rx) = mpsc::channel();
        {
            let mut ib = self.shared.inbox();
            // (a war that has failed runs no call: the sender is dropped here and the answer is None at once)
            if !ib.dead {
                ib.jobs.push(Box::new(move |s: &mut Sim| {
                    let _ = tx.send(f(s));
                }));
            }
        }
        self.shared.wake.notify_all();
        Answer(rx)
    }
    /// [`Sim::deck_spot`]: his jet into the launch queue ('cat', 'spot', 'bump', '').
    pub fn deck_spot(&self, jet: u64, who: &str, sweep_mode: Option<&str>) -> Answer<&'static str> {
        let (who, sweep) = (who.to_string(), sweep_mode.map(str::to_string));
        self.call(move |s| s.deck_spot(jet, &who, sweep.as_deref()))
    }
    /// [`Sim::deck_cancel`].
    pub fn deck_cancel(&self, jet: u64) {
        self.call(move |s| s.deck_cancel(jet));
    }
    /// [`Sim::set_deck_jet`] (each frame his jet is in the queue).
    pub fn set_deck_jet(&self, jet: u64, cat: Option<&str>, sweep_mode: Option<&str>) {
        let (cat, sweep) = (cat.map(str::to_string), sweep_mode.map(str::to_string));
        self.call(move |s| s.set_deck_jet(jet, cat.as_deref(), sweep.as_deref()));
    }
    /// [`Sim::research`].
    pub fn research(&self, side: u8, id: &str) -> Answer<Result<(), String>> {
        let id = id.to_string();
        self.call(move |s| s.research(side, &id))
    }
    /// [`Sim::set_sea`].
    pub fn set_sea(&self, ss: f64, dir: Option<f64>) -> Answer<&'static str> {
        self.call(move |s| s.set_sea(ss, dir))
    }
    /// [`Sim::set_sea_drift`].
    pub fn set_sea_drift(&self, on: bool) {
        self.call(move |s| s.set_sea_drift(on));
    }
    /// [`Sim::set_visibility`] with the program's fog as it stands (moved to the war's thread); the result is in the
    /// next snapshot's `visibility`.
    pub fn set_visibility<F: Fog + Send + 'static>(&self, fog: F) {
        self.call(move |s| s.set_visibility(&fog));
    }
    /// [`Sim::order`].
    pub fn order(&self, o: Order) -> Answer<String> {
        self.call(move |s| s.order(o))
    }
    /// [`Sim::set_owner`].
    pub fn set_owner(&self, isl: usize, side: u8, how: &str) {
        let how = how.to_string();
        self.call(move |s| s.set_owner(isl, side, &how));
    }
    /// (sim5, R7) [`Sim::order_free`].
    pub fn order_free(&self, o: Order) -> Answer<String> {
        self.call(move |s| s.order_free(o))
    }
    /// (sim5, R1) [`Sim::set_owner_lock`].
    pub fn set_owner_lock(&self, isl: usize, lock: bool) {
        self.call(move |s| s.set_owner_lock(isl, lock));
    }
    /// (sim5, R2) [`Sim::set_objective`].
    pub fn set_objective(&self, side: u8, isl: Option<usize>) {
        self.call(move |s| s.set_objective(side, isl));
    }
    /// (sim5, R6) [`Sim::add_squad`].
    pub fn add_squad(&self, side: u8, at: V3, men: u32) -> Answer<u64> {
        self.call(move |s| s.add_squad(side, at, men))
    }
    /// (sim5, R3) [`Sim::end`].
    pub fn end(&self, result: &str, why: &str) {
        let (r, w) = (result.to_string(), why.to_string());
        self.call(move |s| s.end(&r, &w));
    }
    /// A vehicle's round on the war's things: [`Sim::hit_test`] at `p` and, when it finds something, [`Sim::damage`]
    /// to it (what was hit is the answer).
    pub fn hit(&self, p: V3, side: u8, rad: f64, dmg: f64) -> Answer<Option<ngc_war::tick::HitT>> {
        self.call(move |s| {
            let t = s.hit_test(p[0], p[1], p[2], side, rad);
            if let Some(t) = t {
                s.damage(t, dmg, side);
            }
            t
        })
    }
    /// [`Sim::damage`].
    pub fn damage(&self, t: ngc_war::tick::HitT, dmg: f64, side: u8) {
        self.call(move |s| s.damage(t, dmg, side));
    }
    /// [`Sim::blast`].
    pub fn blast(&self, p: V3, r: f64, dmg: f64, side: u8) {
        self.call(move |s| s.blast(p, r, dmg, side));
    }
    /// [`Sim::land_troops`]: the player's craft puts its squad out.
    pub fn land_troops(&self, l: crate::TroopLanding) -> Answer<Result<crate::TroopsLanded, String>> {
        self.call(move |s| s.land_troops(&l))
    }
    /// [`Sim::add_external`] (its id is the answer).
    pub fn add_external(&self, e: crate::External) -> Answer<u64> {
        self.call(move |s| s.add_external(&e))
    }
    /// [`Sim::move_external`] (each frame).
    pub fn move_external(&self, id: u64, pos: V3, vel: V3) {
        self.call(move |s| s.move_external(id, pos, vel));
    }
    /// [`Sim::remove_external`].
    pub fn remove_external(&self, id: u64) {
        self.call(move |s| s.remove_external(id));
    }
    /// [`Sim::ground_hits`] (the Marine on foot's round against the ground war's units, answered at the next step).
    pub fn ground_hits(&self, a: V3, b: V3) -> Answer<Vec<(u64, f64, bool)>> {
        self.call(move |s| s.ground_hits(a, b))
    }
    /// [`Sim::hit_ground_unit`].
    pub fn hit_ground_unit(
        &self,
        id: u64,
        round: &str,
        at: V3,
        dir: V3,
    ) -> Answer<Option<ngc_war::groundwar::groundsim::HitRes>> {
        let round = round.to_string();
        self.call(move |s| s.hit_ground_unit(id, &round, at, dir))
    }
    /// [`Sim::foot_round_hit`].
    pub fn foot_round_hit(&self, t: ngc_war::tick::HitT, round: &str) -> Answer<bool> {
        let round = round.to_string();
        self.call(move |s| s.foot_round_hit(t, &round))
    }
    /// [`Sim::troops_lost`].
    pub fn troops_lost(&self, squad: u64) {
        self.call(move |s| s.troops_lost(squad));
    }
    /// [`Sim::set_player_sea_knight`].
    pub fn set_player_sea_knight(&self, at: Option<[f64; 2]>) {
        self.call(move |s| s.set_player_sea_knight(at));
    }
    /// `W.peace` ([`Sim::peace`]).
    pub fn set_peace(&self, on: bool) {
        self.call(move |s| s.peace = on);
    }

    /// Stops the war's thread and waits for it.
    pub fn stop(mut self) {
        self.halt();
    }
    fn halt(&mut self) {
        self.shared.inbox().stop = true;
        self.shared.wake.notify_all();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
impl Drop for WarThread {
    fn drop(&mut self) {
        self.halt();
    }
}

/// The war's side: its state between steps.
struct Runner<'a> {
    sh: &'a Shared,
    sim: Sim,
    player: Player,
    batch: Batch,
    dt: f64,
    stats: ThreadStats,
    step_sum: f64,
    snap_sum: f64,
    /// calls ran since the last snapshot
    dirty: bool,
    /// [`ThreadOptions::fail_at_step`]
    fail_at: Option<u64>,
}
impl Runner<'_> {
    /// The inbox applied (the player, the listener, the calls in order): false when the thread is to stop.
    fn apply(&mut self) -> bool {
        let (player, ear, jobs, stop) = {
            let mut ib = self.sh.inbox();
            (ib.player.take(), ib.ear.take(), std::mem::take(&mut ib.jobs), ib.stop)
        };
        if let Some(p) = player {
            self.player = p;
        }
        if let Some(e) = ear {
            self.sim.set_ear(e);
        }
        let any = !jobs.is_empty();
        if any {
            self.sh.in_call.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        for j in jobs {
            j(&mut self.sim);
        }
        if any {
            self.sh.in_call.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        if any {
            // (what the calls did: the deck's news, a blast, the feed's lines: a step would clear them)
            self.sim.take_events(&mut self.batch);
            self.dirty = true;
        }
        !stop
    }
    fn step(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        let n = self.sim.steps() + 1;
        self.sh.at_step.store(n, Relaxed);
        self.sh.at_time.store(self.sim.time().to_bits(), Relaxed);
        if self.fail_at == Some(n) {
            panic!("{FAIL_AT_STEP_MESSAGE} {n}");
        }
        let t = Instant::now();
        self.sim.step(self.dt, &self.player);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        self.player.fired.clear();
        self.sim.take_events(&mut self.batch);
        let s = &mut self.stats;
        s.steps += 1;
        s.step_ms = ms;
        s.step_ms_max = s.step_ms_max.max(ms);
        self.step_sum += ms;
        s.step_ms_mean = self.step_sum / s.steps as f64;
    }
    /// (`rate` 0: the war's clock stands, paused or held: a frame's war time is the snapshot's)
    fn publish(&mut self, due: Instant, rate: f64) {
        let t = Instant::now();
        let snap = Arc::new(Snapshot::take(&self.sim, self.dt, due, rate));
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let s = &mut self.stats;
        s.snapshots += 1;
        s.snap_ms = ms;
        s.snap_ms_max = s.snap_ms_max.max(ms);
        self.snap_sum += ms;
        s.snap_ms_mean = self.snap_sum / s.snapshots as f64;
        self.dirty = false;
        let batch = std::mem::replace(&mut self.batch, Batch::none());
        let mut ob = self.sh.outbox();
        ob.prev = ob.now.take();
        ob.now = Some(snap);
        ob.events.append(batch);
        ob.stats = self.stats;
    }
    /// Held: paused, at the hold, or the war over.
    fn held(&self) -> bool {
        let ib = self.sh.inbox();
        ib.paused || ib.hold_at.is_some_and(|h| self.sim.steps() >= h) || self.sim.over().is_some()
    }
}

fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(s.max(0.0))
}

fn run(sh: &Shared, spec: Spec, ground: Option<Vec<f32>>, o: ThreadOptions) {
    let t = Instant::now();
    let sim = Sim::new(&spec.options(ground));
    let rate = match o.pace {
        Pace::RealTime { rate } if rate > 0.0 => rate,
        _ => 0.0,
    };
    let mut r = Runner {
        sh,
        sim,
        player: Player::none(),
        batch: Batch::none(),
        dt: o.dt,
        stats: ThreadStats { build_ms: t.elapsed().as_secs_f64() * 1e3, ..Default::default() },
        step_sum: 0.0,
        snap_sum: 0.0,
        dirty: false,
        fail_at: o.fail_at_step,
    };
    let t = Instant::now();
    let warp = (o.warp / o.dt).round() as u64;
    for _ in 0..warp {
        if !r.apply() {
            return;
        }
        if r.held() {
            break;
        }
        r.step();
    }
    r.stats.warp_ms = t.elapsed().as_secs_f64() * 1e3;
    let catch_up = o.catch_up.max(1);
    // the clock: the war's step `base + n` is due at `epoch + n dt / rate`
    let mut epoch = Instant::now();
    let mut base = r.sim.steps();
    r.publish(epoch, rate);
    // (a snapshot with the clock standing has been published since the war was last held)
    let mut stood = false;
    loop {
        if !r.apply() {
            return;
        }
        if r.held() {
            // (the calls already ran in apply: publish what they changed; then wait for a message)
            if r.dirty || !stood {
                r.publish(Instant::now(), 0.0);
                stood = true;
            }
            let ib = r.sh.inbox();
            if ib.jobs.is_empty() && !ib.stop {
                drop(r.sh.wake.wait_timeout(ib, Duration::from_millis(50)));
            }
            epoch = Instant::now();
            base = r.sim.steps();
            continue;
        }
        let due_of =
            |steps: u64, epoch: Instant, base: u64| epoch + secs((steps - base) as f64 * o.dt / rate.max(1e-9));
        if rate > 0.0 {
            let due = due_of(r.sim.steps() + 1, epoch, base);
            let now = Instant::now();
            if now < due {
                let ib = r.sh.inbox();
                if !ib.stop && !ib.paused {
                    drop(r.sh.wake.wait_timeout(ib, due - now));
                }
                continue;
            }
        }
        let mut k = 0;
        loop {
            r.step();
            k += 1;
            if k >= catch_up || r.held() {
                break;
            }
            if rate > 0.0 && Instant::now() < due_of(r.sim.steps() + 1, epoch, base) {
                break;
            }
            if !r.apply() {
                return;
            }
        }
        let due = if rate > 0.0 {
            let now = Instant::now();
            let next = due_of(r.sim.steps() + 1, epoch, base);
            if k >= catch_up && now >= next {
                // behind by more than the catch-up allows: the war runs slow (its clock moved on to now)
                let late = (now - due_of(r.sim.steps(), epoch, base)).as_secs_f64() * rate;
                r.stats.slow += 1;
                r.stats.slow_s += late;
                epoch = now;
                base = r.sim.steps();
            }
            due_of(r.sim.steps(), epoch, base)
        } else {
            Instant::now()
        };
        stood = false;
        r.publish(due, rate);
    }
}
