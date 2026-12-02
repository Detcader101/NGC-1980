//! E0 in process: a session, the filter, one client's feed, the scripted pilot reading only the text, at a chosen
//! frame rate and with a chosen delay between a frame and its action (the `e0` example's grid, and the tests).

use crate::action::Action;
use crate::feed::{Feed, snapshot};
use crate::perception::Perceiver;
use crate::pilot::Pilot;
use crate::session::{Outcome, Session, SessionConfig};
use crate::yaml::tokens;
use std::collections::VecDeque;
use std::time::Instant;

/// One run's settings.
#[derive(Clone, Copy, Debug)]
pub struct RunCfg {
    pub seed: u32,
    /// frames a second (a divisor of the tick rate is exact; others are rounded to whole ticks)
    pub rate_hz: f64,
    /// from a frame to the action that answers it taking effect (ms; rounded to whole ticks)
    pub delay_ms: f64,
    /// print a line a second (the pilot's phase, where she is) to stderr
    pub trace: bool,
}

/// What a run gave.
#[derive(Clone, Debug, Default)]
pub struct RunResult {
    pub outcome: String,
    pub detail: String,
    pub score: f64,
    pub t: f64,
    pub limit_breaks: u32,
    pub ticks: u64,
    pub digest: u64,
    pub frames: [u64; 2],
    pub bytes: [u64; 2],
    /// the largest full and delta frame (bytes, estimated tokens), the mean delta (bytes, tokens)
    pub max_full: (usize, usize),
    pub max_delta: (usize, usize),
    pub mean_delta: (f64, f64),
    pub mean_full: (f64, f64),
    /// processor time (s): the session's ticks, the filter (snapshot), the writer (compose), the pilot
    pub cpu: [f64; 4],
    pub los_rays: u64,
    pub record: Option<crate::session::Record>,
    pub touchdown: Option<crate::session::Touchdown>,
    pub parts: Vec<(&'static str, String, f64)>,
    /// the ladder's result record (with the record)
    pub result: Option<serde_json::Value>,
}

/// Fly one run.
pub fn run(cfg: RunCfg, keep_record: bool) -> RunResult {
    run_with(SessionConfig::e0(cfg.seed), cfg, keep_record)
}

pub fn run_with(scfg: SessionConfig, cfg: RunCfg, keep_record: bool) -> RunResult {
    let hz = scfg.tick_hz as f64;
    let mut s = Session::new(scfg);
    let mut per = Perceiver::new(&mut s);
    let mut feed = Feed::new(3.0);
    let mut pilot = Pilot::new();
    let every = (hz / cfg.rate_hz).round().max(1.0) as u64;
    let delay = (cfg.delay_ms / 1000.0 * hz).round() as u64;
    let mut q: VecDeque<(u64, Result<Action, String>)> = VecDeque::new();
    let mut r = RunResult::default();
    let (mut sum_full, mut sum_delta) = ((0usize, 0usize), (0usize, 0usize));
    while !s.done() {
        if s.tick.is_multiple_of(every) {
            let t0 = Instant::now();
            let snap = snapshot(&mut s, &mut per);
            let t1 = Instant::now();
            let (text, full) = feed.compose(&snap);
            let t2 = Instant::now();
            let tk = tokens(&text);
            if full {
                r.max_full = r.max_full.max((text.len(), tk));
                sum_full.0 += text.len();
                sum_full.1 += tk;
            } else {
                r.max_delta = r.max_delta.max((text.len(), tk));
                sum_delta.0 += text.len();
                sum_delta.1 += tk;
            }
            let a = pilot.decide(&text);
            let t3 = Instant::now();
            r.cpu[1] += (t1 - t0).as_secs_f64();
            r.cpu[2] += (t2 - t1).as_secs_f64();
            r.cpu[3] += (t3 - t2).as_secs_f64();
            q.push_back((s.tick + delay, Action::parse(&a)));
        }
        while q.front().is_some_and(|x| x.0 <= s.tick) {
            let (_, a) = q.pop_front().unwrap();
            match a {
                Ok(a) => {
                    if a.resync {
                        feed.force_full = true;
                    }
                    feed.acknowledge(a.seq, None);
                    s.apply(&a);
                }
                Err(e) => feed.acknowledge(None, Some(e)),
            }
        }
        if cfg.trace && s.tick.is_multiple_of(hz as u64) {
            let h = &s.game.h;
            let d = ngc_core::jsmath::hypot2(h.pos.x - s.dest.x, h.pos.z - s.dest.z);
            eprintln!(
                "t {:5.1} {:?} att {:?} agl {:5.1} gs {:4.1} vy {:5.2} hdg {:4.0} coll {:.2} tq {:4.1} nr {:5.1} dest {:6.1} ctl {:?}",
                s.t(),
                pilot.phase,
                {
                    let (p, r, _) = h.attitude();
                    ((p.to_degrees() * 10.0).round() / 10.0, (-r.to_degrees() * 10.0).round() / 10.0)
                },
                h.agl,
                ngc_core::jsmath::hypot2(h.vel.x, h.vel.z),
                h.vel.y,
                (h.heading().to_degrees() + 360.0) % 360.0
                    + 1000.0 * ((h.vel.x.atan2(-h.vel.z).to_degrees() + 360.0) % 360.0).round(),
                h.coll,
                h.torque,
                h.rpm() * 100.0,
                d,
                s.ctl
            );
        }
        let t0 = Instant::now();
        s.step();
        r.cpu[0] += t0.elapsed().as_secs_f64();
    }
    let o = s.outcome.clone().unwrap();
    r.outcome = o.word().to_string();
    r.detail = match &o {
        Outcome::OutsideLimits(w) | Outcome::Lost(w) => w.clone(),
        _ => String::new(),
    };
    r.score = s.score.total();
    r.t = s.t();
    r.limit_breaks = s.score.limit_breaks();
    r.ticks = s.tick;
    r.digest = s.digest();
    r.frames = feed.sent;
    r.bytes = feed.bytes;
    let nf = feed.sent[0].max(1) as f64;
    let nd = feed.sent[1].max(1) as f64;
    r.mean_full = (sum_full.0 as f64 / nf, sum_full.1 as f64 / nf);
    r.mean_delta = (sum_delta.0 as f64 / nd, sum_delta.1 as f64 / nd);
    r.los_rays = per.cost.los_rays;
    r.touchdown = s.score.touchdowns.last().cloned();
    r.parts = s.score.parts.clone();
    if keep_record {
        r.record = Some(s.record());
        let apm = s.applied.len() as f64 / (s.t() / 60.0);
        let d = (delay as f64 / hz * 1000.0, delay as f64 / hz * 1000.0, apm);
        let info = crate::session::ResultInfo {
            entrant: "scripted-pilot-e0".into(),
            attempt: 1,
            delay: Some(d),
            ..Default::default()
        };
        r.result = Some(s.result_json(&info));
    }
    r
}
