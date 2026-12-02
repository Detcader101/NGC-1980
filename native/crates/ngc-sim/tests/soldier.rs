//! The rich Marine in the threaded war's snapshot (sim4 goal 2): `snap::Marine::soldier` holds ngc-infantry's
//! `PoseSource`, taken on the war's thread after the step for each man on the rich branch within `snap::POSE_R` of
//! the listener, and `snap::Marine` the rest of what a program poses a Marine from (CDX-20261114-032).
//!
//! Through `WarThread` (seed 4, a program's war, the listener kept 60 m from the busiest fight): at each held step the
//! snapshot's payload equals `Sim::marine_rich(id).pose_source()` read by a call at that same step, man for man; the
//! other fields equal the ground war's own; no man beyond the gate has one; a payload crosses to another thread; and
//! with the listener moved away, nobody has one while the men keep their rich models.
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use ngc_infantry::richmarine::PoseSource;
use ngc_sim::snap::{POSE_R, Snapshot};
use ngc_sim::thread::{Pace, ThreadOptions, WarThread};
use ngc_sim::{FAR_EAR, Sim, SimOptions, WORLD_AHEAD};

fn ground() -> &'static Vec<f32> {
    static G: OnceLock<Vec<f32>> = OnceLock::new();
    G.get_or_init(|| ngc_war::SimZone::new().bake())
}

/// The busiest fight's middle, 60 m south and 20 m up (examples/cost.rs's rule).
fn battle_ear(sim: &Sim) -> Option<[f64; 3]> {
    let gs = &sim.ground_war().sim;
    let mut best: Option<((usize, usize), [f64; 3])> = None;
    for b in &gs.battles {
        let (mut n, mut c) = ([0usize; 3], [0.0; 3]);
        for id in &b.units {
            let Some(u) = gs.units.iter().find(|u| u.id == *id && u.alive) else { continue };
            n[u.side.min(2) as usize] += 1;
            c[0] += u.x;
            c[1] += u.y;
            c[2] += u.z;
        }
        let key = (n[1].min(n[2]), n[1] + n[2]);
        if key.0 == 0 {
            continue;
        }
        let k = key.1 as f64;
        if best.is_none_or(|(bk, _)| key > bk) {
            best = Some((key, [c[0] / k, c[1] / k + 20.0, c[2] / k + 60.0]));
        }
    }
    best.map(|(_, c)| c)
}

fn wait_held(war: &WarThread, steps: u64) -> Arc<Snapshot> {
    let t = Instant::now();
    loop {
        if let Some(s) = war.latest()
            && s.steps >= steps
            && s.rate == 0.0
        {
            return s;
        }
        assert!(war.failed().is_none(), "the war's thread failed: {:?}", war.failed());
        assert!(t.elapsed() < Duration::from_secs(900), "the threaded war never got there");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// What the war itself says of each Marine at the held step (read by a call on its thread).
#[derive(Debug)]
struct Truth {
    id: u64,
    at: [f64; 3],
    seed: f64,
    rich_on: bool,
    laws: f64,
    fired_t: f64,
    thr: Option<ngc_war::groundwar::groundsim::Thr>,
    cas: Option<ngc_war::groundwar::groundsim::Cas>,
    crawl: Option<ngc_war::groundwar::groundsim::Crawl>,
    pose: Option<PoseSource>,
}
fn truth(sim: &Sim) -> Vec<Truth> {
    sim.ground_war()
        .sim
        .units
        .iter()
        .filter(|u| u.mar.is_some())
        .map(|u| {
            let p = u.mar();
            Truth {
                id: u.id,
                at: [u.x, u.y, u.z],
                seed: p.seed,
                rich_on: p.rich_on,
                laws: p.laws,
                fired_t: u.fired_t,
                thr: p.thr.clone(),
                cas: p.cas.clone(),
                crawl: p.crawl,
                pose: sim.marine_rich(u.id).map(|r| r.pose_source()),
            }
        })
        .collect()
}

fn d3(a: [f64; 3], b: [f64; 3]) -> f64 {
    ngc_core::jsmath::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2])
}

#[test]
fn the_snapshot_carries_the_rich_marine() {
    let opts = SimOptions {
        seed: 4,
        headless: false,
        telemetry: false,
        world_ahead: Some(WORLD_AHEAD),
        grid: Some(Rc::new(ground().clone())),
        ..SimOptions::default()
    };
    let war = WarThread::spawn(
        &opts,
        None,
        ThreadOptions { pace: Pace::Free, hold_at: Some(60), ..ThreadOptions::default() },
    );
    let (mut checked, mut posed, mut most, mut kept_out) = (0usize, 0usize, 0usize, 0usize);
    let mut first: Option<u64> = None;
    let mut sent = false;
    let mut n = 60u64;
    // (a step at a time once the first rich man is posed, for 20 s of war; up to twenty minutes before that)
    while n < 60 * 1200 && first.is_none_or(|f| n < f + 60 * 20) {
        let s = wait_held(&war, n);
        assert_eq!(s.steps, n);
        let t = war.call(|s| truth(s)).wait().unwrap();
        assert_eq!(t.len(), s.marines.len(), "the snapshot's Marines are the ground war's");
        let mut now = 0;
        for (m, w) in s.marines.iter().zip(&t) {
            assert_eq!(m.id, w.id);
            assert_eq!((m.at, m.seed, m.rich_on, m.laws, m.fired_t), (w.at, w.seed, w.rich_on, w.laws, w.fired_t));
            assert_eq!((&m.thr, &m.cas, &m.crawl), (&w.thr, &w.cas, &w.crawl));
            let walk = m.crawl.is_some_and(|c| c.walk);
            let branch = m.rich_on && m.body.alive && (m.body.able || walk);
            let inside = d3(m.at, s.ear) < POSE_R;
            match &m.soldier {
                Some(p) => {
                    assert!(branch && inside, "Marine {} posed off the rich branch or beyond the gate", m.id);
                    assert_eq!(Some(&p.source), w.pose.as_ref(), "Marine {} at step {n}: the payload", m.id);
                    now += 1;
                    if !sent {
                        // the payload crosses to another thread and comes back the same
                        let q = p.clone();
                        let back = std::thread::spawn(move || q).join().unwrap();
                        assert_eq!(&back, p);
                        sent = true;
                    }
                }
                None => {
                    assert!(
                        !(branch && inside && w.pose.is_some()),
                        "Marine {} on the rich branch lacks his pose",
                        m.id
                    );
                    kept_out += w.pose.is_some() as usize;
                }
            }
            checked += 1;
        }
        if now > 0 && first.is_none() {
            first = Some(n);
            println!("the first rich Marines posed at {:.0} s ({now})", n as f64 / 60.0);
        }
        posed += now;
        most = most.max(now);
        if first.is_none() {
            if let Some(ear) = war.call(|s| battle_ear(s)).wait().flatten() {
                war.set_ear(ear);
            }
        }
        n += if first.is_some() { 1 } else { 300 };
        war.hold_at(Some(n));
    }
    assert!(most > 0, "no Marine was posed in twenty minutes beside the fights");
    assert!(sent);
    println!(
        "{checked} Marines checked, {posed} payloads equal to the war's own, at most {most} at once; \
         {kept_out} men with a rich model and no payload (down, or off the rich branch)"
    );
    // the listener far away: in the next step every man leaves the rich branch, none has a payload, the models stay
    war.set_ear(FAR_EAR);
    war.hold_at(Some(n + 1));
    let s = wait_held(&war, n + 1);
    let t = war.call(|s| truth(s)).wait().unwrap();
    let models = t.iter().filter(|w| w.pose.is_some()).count();
    assert!(models > 0, "the men keep their rich models");
    assert!(s.marines.iter().all(|m| m.soldier.is_none() && !m.rich_on), "a payload with the listener far");
    assert_eq!(s.ear, FAR_EAR);
    println!("the listener far: {models} men keep a rich model, no payload");
}
