//! The house pilot as a small trained network (policy1; `docs/ngc1980/findings/native-arena-policy.md`).
//!
//! An entrant like any other: its only input is the frame as text, its only output the action as text
//! (`docs/ngc1980/ARENA.md` F2 to F5). Three parts:
//! - [`Encoder`]: the frame text through the crate's own parser ([`crate::yaml::parse`], [`crate::feed::fold`]) into a
//!   fixed vector of numbers ([`ENCODING`], [`N_OBS`]). It keeps the entrant's own memory between frames: the
//!   previous frame's numbers, its own last action, its loop's timing (the frame interval from `t`, the delay from
//!   `ack`), and a navigator (a dead-reckoned position of the destination from the briefing card's bearing and
//!   distance, the HUD's heading and speed, the ground's drift, corrected at each sighting): a sense of place, which
//!   the frame does not carry and which a person keeps in his head. It is given nothing else: its only methods take
//!   `&str`.
//! - [`Mlp`]: a plain multi-layer perceptron (tanh hidden layers, a linear output), its weights read from a small
//!   file (`native/tools/arena-policy/weights/`); the forward pass is a few matrix products, no dependency.
//! - [`PolicyPilot`]: the two behind the scripted pilot's interface (`read`, `act`, `decide`), so every runner that
//!   flies [`crate::pilot::Pilot`] can fly it.
//!
//! The network decides every axis, the head and the one button the event needs (`sas_on`); the encoder only reads
//! and remembers.

use crate::feed::fold;
use crate::yaml::{Node, parse};

/// The encoding's version: part of the entrant's declaration. Change it whenever a feature changes.
pub const ENCODING: &str = "e0-obs/4";
/// Numbers per frame.
pub const NF: usize = 40;
/// Numbers of the entrant's own loop and memory.
pub const NG: usize = 6 + 2 * EMA_F.len();
/// The frame numbers it also keeps as running averages over [`EMA_S`] (vertical speed, height, distance and ground
/// speed on their fine scales, the velocity in the nose's axes, the slip ball): a recent impression ("I have been
/// hovering here for a while", "she has been sinking"), which three frames do not give.
pub const EMA_F: [usize; 7] = [39, 38, 36, 37, 19, 20, 10];
/// The averages' time constants (s).
pub const EMA_S: [f64; 2] = [3.0, 10.0];
/// The input: this frame, the frame of its previous decision, the frame of about a second ago, the loop.
pub const N_OBS: usize = 3 * NF + NG;
/// How far back the third frame is (s).
pub const LAG_S: f64 = 1.0;
/// The output: cyclic x, cyclic y, collective, pedal, head yaw / 150, head pitch / 90, the `sas_on` press (a logit).
pub const N_ACT: usize = 7;

fn f(n: &Node, p: &str) -> Option<f64> {
    n.path(p).and_then(Node::as_f64)
}

pub fn wrap180(a: f64) -> f64 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a <= -180.0 {
        a += 360.0;
    }
    a
}

/// The entrant's memory: the frame it holds, the previous frame's numbers, its last action, its loop, its navigator.
#[derive(Clone, Debug)]
pub struct Encoder {
    pub state: Option<Node>,
    last_t: Option<f64>,
    /// where it thinks it is from the start pad (m east, m north)
    pos: [f64; 2],
    /// where it thinks the destination is (m east, m north)
    pad: Option<[f64; 2]>,
    /// when it last saw the destination (match clock, s)
    seen_t: Option<f64>,
    prev: Option<[f32; NF]>,
    /// the frames of the last two seconds (t, numbers), for the one of about [`LAG_S`] ago
    ring: std::collections::VecDeque<(f64, [f32; NF])>,
    /// the running averages of [`EMA_F`] over each of [`EMA_S`]
    ema: Option<[[f64; 7]; 2]>,
    asked: Vec<(u64, f64)>,
    /// its loop's measured delay (s), from the `ack`
    pub lat: f64,
    pub decisions: u64,
    pub resyncs: u32,
}

impl Default for Encoder {
    fn default() -> Self {
        Encoder::new()
    }
}

impl Encoder {
    pub fn new() -> Encoder {
        Encoder {
            state: None,
            last_t: None,
            pos: [0.0; 2],
            pad: None,
            seen_t: None,
            prev: None,
            ring: Default::default(),
            ema: None,
            asked: Vec::new(),
            lat: 0.0,
            decisions: 0,
            resyncs: 0,
        }
    }

    /// Fold a frame in (a full one replaces, a delta merges). False: unreadable, or a delta on a frame it does not
    /// hold (ask for a resync).
    pub fn read(&mut self, frame: &str) -> bool {
        let Ok(fr) = parse(frame) else { return false };
        if !fold(&mut self.state, &fr) {
            self.resyncs += 1;
            return false;
        }
        let t = f(&fr, "t").unwrap_or(0.0);
        if let Some(a) = fr.path("ack.seq").and_then(Node::as_f64) {
            if let Some(&(_, ta)) = self.asked.iter().find(|x| x.0 == a as u64) {
                self.lat = 0.7 * self.lat + 0.3 * (t - ta);
            }
        }
        true
    }

    /// The numbers for a decision on the newest frame it holds, and that frame's `seq`. Advances the memory (call once
    /// a decision). None: no frame yet.
    pub fn encode(&mut self) -> Option<(u64, [f32; N_OBS])> {
        let st = self.state.as_ref()?;
        let seq = f(st, "seq").unwrap_or(0.0) as u64;
        let t = f(st, "t").unwrap_or(0.0);
        let dt = self.last_t.map_or(0.0, |l| (t - l).clamp(0.0, 2.0));
        let first = self.last_t.is_none();
        self.last_t = Some(t);
        self.asked.push((seq, t));
        if self.asked.len() > 64 {
            self.asked.remove(0);
        }
        let get = |p: &str, d: f64| f(st, p).unwrap_or(d);
        let spd = get("hud.spd_kt", 0.0) / 1.944;
        let agl = get("hud.agl_m", 0.0);
        let hdg = get("hud.hdg_deg", 0.0);
        let drift = (f(st, "ground.drift_fwd_kt"), f(st, "ground.drift_right_kt"));
        let (vf, vr) = match drift {
            (Some(a), Some(b)) => (a / 1.944, b / 1.944),
            _ => (spd, 0.0),
        };
        // the navigator: dead reckoning (east, north), then a sighting corrects where the destination is
        let (s, c) = hdg.to_radians().sin_cos();
        self.pos[0] += (s * vf + c * vr) * dt;
        self.pos[1] += (c * vf - s * vr) * dt;
        if self.pad.is_none() {
            let b = get("task.brg_deg", 0.0).to_radians();
            let d = get("task.dist_m", 0.0);
            self.pad = Some([b.sin() * d, b.cos() * d]);
        }
        let dest = st.path("task.dest").and_then(Node::as_str).unwrap_or("");
        let seen = st.get("view").and_then(Node::as_list).and_then(|l| {
            l.iter().find(|x| x.get("id").and_then(Node::as_str) == Some(dest)).map(|x| {
                let r = x.get("rng_m").and_then(Node::as_list);
                (
                    f(x, "brg_deg").unwrap_or(0.0),
                    f(x, "el_deg").unwrap_or(0.0),
                    r.and_then(|l| l.first()).and_then(Node::as_f64).unwrap_or(1e4),
                    r.and_then(|l| l.get(1)).and_then(Node::as_f64).unwrap_or(1e4),
                )
            })
        });
        if let Some((rel, el, r, _)) = seen {
            let dh = if el < -12.0 && agl < 80.0 {
                agl.max(0.5) / (-el).to_radians().tan()
            } else {
                r * el.to_radians().cos()
            };
            let b = (hdg + rel).to_radians();
            let p = [self.pos[0] + b.sin() * dh, self.pos[1] + b.cos() * dh];
            let w = if dh < 150.0 { 0.6 } else { 0.25 };
            let old = self.pad.unwrap();
            self.pad = Some([old[0] + (p[0] - old[0]) * w, old[1] + (p[1] - old[1]) * w]);
            self.seen_t = Some(t);
        }
        let pad = self.pad.unwrap();
        let (dx, dn) = (pad[0] - self.pos[0], pad[1] - self.pos[1]);
        let dist = dx.hypot(dn);
        let rel = wrap180(dx.atan2(dn).to_degrees() - hdg);

        let hint = st.path("hud.hint").and_then(Node::as_str).unwrap_or("");
        let state = st.path("hud.state").and_then(Node::as_str).unwrap_or("");
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        let slip = f(st, "panel.slip");
        let att = st.path("panel.att_deg").and_then(Node::as_list);
        let att_p = att.and_then(|l| l.first()).and_then(Node::as_f64);
        let att_b = att.and_then(|l| l.get(1)).and_then(Node::as_f64);
        let vs = f(st, "panel.vsi_fpm").unwrap_or(get("hud.vs_fpm", 0.0));
        let el_pad = -(agl.max(1.0)).atan2(dist.max(1.0)).to_degrees();
        let (sr, cr) = rel.to_radians().sin_cos();
        let mut x = [0.0f64; NF];
        let v = [
            (get("hud.nr_pct", 0.0) - 100.0) / 10.0,
            get("hud.tq_psi", 0.0) / 50.0,
            spd / 20.0,
            vs / 1000.0,
            (agl / 50.0).min(3.0),
            (1.0 + agl.max(0.0)).ln() / 4.0,
            b(state == "on-skids"),
            b(state == "flying"),
            b(hint.contains("ROLLING") || hint.contains("COMING UP")),
            b(st.path("hud.assist").and_then(Node::as_bool) == Some(true)),
            slip.unwrap_or(0.0),
            b(slip.is_some()),
            att_p.unwrap_or(0.0) / 20.0,
            att_b.unwrap_or(0.0) / 30.0,
            b(att_p.is_some()),
            f(st, "panel.turn_dps").unwrap_or(0.0) / 10.0,
            drift.0.unwrap_or(0.0) / 20.0,
            drift.1.unwrap_or(0.0) / 20.0,
            b(drift.0.is_some()),
            vf / 20.0,
            vr / 20.0,
            get("head.yaw_deg", 0.0) / 150.0,
            get("head.pitch_deg", 0.0) / 90.0,
            b(seen.is_some()),
            seen.map_or(0.0, |s| s.0.to_radians().sin()),
            seen.map_or(0.0, |s| s.0.to_radians().cos()),
            seen.map_or(0.0, |s| s.1 / 30.0),
            seen.map_or(0.0, |s| (1.0 + s.2).ln() / 8.0),
            seen.map_or(0.0, |s| (s.3 / s.2.max(1.0)).min(2.0)),
            (1.0 + dist).ln() / 8.0,
            (dist / 1000.0).min(3.0),
            sr,
            cr,
            rel / 180.0,
            el_pad / 90.0,
            (get("task.dist_m", 0.0) / 1000.0).min(3.0),
            // fine scales for the last metres (the hover over the destination and the let-down)
            (dist / 10.0).min(3.0),
            (vf.hypot(vr) / 2.0).min(3.0),
            (agl / 5.0).min(3.0),
            (vs / 200.0).clamp(-3.0, 3.0),
        ];
        for (i, y) in v.iter().enumerate() {
            x[i] = *y;
        }
        let mut cur = [0.0f32; NF];
        for i in 0..NF {
            cur[i] = x[i] as f32;
        }
        let prev = self.prev.unwrap_or(cur);
        self.prev = Some(cur);
        while self.ring.len() > 1 && self.ring[1].0 <= t - LAG_S {
            self.ring.pop_front();
        }
        let lag = self.ring.front().map_or(cur, |r| r.1);
        self.ring.push_back((t, cur));
        let g = (0.25 / (self.lat + dt).max(1e-3)).clamp(0.15, 1.0);
        let since = self.seen_t.map_or(3.0, |s| ((t - s) / 10.0).min(3.0));
        let mut o = [0.0f32; N_OBS];
        o[..NF].copy_from_slice(&cur);
        o[NF..2 * NF].copy_from_slice(&prev);
        o[2 * NF..3 * NF].copy_from_slice(&lag);
        let m = [dt as f32, self.lat as f32, g as f32, b(first) as f32, since as f32, ((dt * 10.0).min(2.0)) as f32];
        o[3 * NF..3 * NF + 6].copy_from_slice(&m);
        let now: [f64; 7] = std::array::from_fn(|i| cur[EMA_F[i]] as f64);
        let mut ema = self.ema.unwrap_or([now; 2]);
        for (k, tau) in EMA_S.iter().enumerate() {
            let w = 1.0 - (-dt / tau).exp();
            for i in 0..7 {
                ema[k][i] += (now[i] - ema[k][i]) * w;
                o[3 * NF + 6 + k * 7 + i] = ema[k][i] as f32;
            }
        }
        self.ema = Some(ema);
        self.decisions += 1;
        Some((seq, o))
    }
}

/// The legal action from the network's raw output: clamped to the controls' ranges (the scripted pilot's own limits:
/// cyclic 0.7, pedal 0.8, collective 0..0.9, head yaw 150 deg, pitch -80..-9 deg).
pub fn clamp_out(y: &[f32]) -> [f32; N_ACT] {
    [
        y[0].clamp(-0.7, 0.7),
        y[1].clamp(-0.7, 0.7),
        y[2].clamp(0.0, 0.9),
        y[3].clamp(-0.8, 0.8),
        y[4].clamp(-1.0, 1.0),
        y[5].clamp(-80.0 / 90.0, -9.0 / 90.0),
        y[6],
    ]
}

/// The action document for a clamped output.
pub fn action_text(seq: u64, a: &[f32; N_ACT]) -> String {
    let mut out = format!("seq: {seq}\n");
    if a[6] > 0.0 {
        out.push_str("press: [sas_on]\n");
    }
    out.push_str(&format!(
        "set: {{cyclic: [{:.3}, {:.3}], collective: {:.3}, pedal: {:.3}}}\nhead: {{yaw_deg: {:.0}, pitch_deg: {:.0}}}\n",
        a[0],
        a[1],
        a[2],
        a[3],
        a[4] * 150.0,
        a[5] * 90.0
    ));
    out
}

/// A multi-layer perceptron: inputs normalised by a mean and a spread, tanh hidden layers, a linear output. All its
/// numbers in one vector (`params`), so a trial in the simulator can perturb them.
#[derive(Clone, Debug)]
pub struct Mlp {
    pub dims: Vec<usize>,
    pub mean: Vec<f32>,
    pub inv_std: Vec<f32>,
    pub params: Vec<f32>,
    /// the header's lines as read (what it was trained on, the encoding)
    pub header: Vec<String>,
}

impl Mlp {
    /// The weight count (without the normalisation).
    pub fn weights(&self) -> usize {
        self.params.len()
    }

    /// Read the file format of `native/tools/arena-policy/export.py`: the text line `NGCPOL 1`, header lines
    /// `key value`, the line `dims a b c ...`, the line `data`, then little-endian f32: mean[a], std[a], then each
    /// layer's weights (out x in, row-major) and biases.
    pub fn from_bytes(b: &[u8]) -> Result<Mlp, String> {
        let mut at = 0;
        let mut header = Vec::new();
        let mut dims: Vec<usize> = Vec::new();
        loop {
            let end = b[at..].iter().position(|&c| c == b'\n').ok_or("no data line")? + at;
            let line = std::str::from_utf8(&b[at..end]).map_err(|e| e.to_string())?.to_string();
            at = end + 1;
            if line == "data" {
                break;
            }
            if let Some(d) = line.strip_prefix("dims ") {
                dims = d.split_whitespace().map(|x| x.parse().map_err(|_| "bad dims")).collect::<Result<_, _>>()?;
            }
            header.push(line);
        }
        if header.first().map(String::as_str) != Some("NGCPOL 1") {
            return Err("not an NGCPOL 1 file".into());
        }
        if dims.len() < 2 || dims[0] != N_OBS || *dims.last().unwrap() != N_ACT {
            return Err(format!("dims {dims:?} do not fit the encoding ({N_OBS} in, {N_ACT} out)"));
        }
        let fl: Vec<f32> = b[at..].as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        let n_in = dims[0];
        let np: usize = dims.windows(2).map(|w| w[0] * w[1] + w[1]).sum();
        if fl.len() != 2 * n_in + np {
            return Err(format!("{} numbers, expected {}", fl.len(), 2 * n_in + np));
        }
        Ok(Mlp {
            mean: fl[..n_in].to_vec(),
            inv_std: fl[n_in..2 * n_in].iter().map(|s| 1.0 / s.max(1e-6)).collect(),
            params: fl[2 * n_in..].to_vec(),
            dims,
            header,
        })
    }

    pub fn load(path: &str) -> Result<Mlp, String> {
        Mlp::from_bytes(&std::fs::read(path).map_err(|e| format!("{path}: {e}"))?)
    }

    /// The same format back (after a trial in the simulator changed `params`).
    pub fn to_bytes(&self, extra_header: &[String]) -> Vec<u8> {
        let mut out = String::new();
        for h in self.header.iter().chain(extra_header) {
            out.push_str(h);
            out.push('\n');
        }
        out.push_str("data\n");
        let mut b = out.into_bytes();
        let std: Vec<f32> = self.inv_std.iter().map(|s| 1.0 / s).collect();
        for x in self.mean.iter().chain(&std).chain(&self.params) {
            b.extend_from_slice(&x.to_le_bytes());
        }
        b
    }

    /// The forward pass.
    pub fn forward(&self, x: &[f32], out: &mut [f32]) {
        let mut a: Vec<f32> = x.iter().zip(&self.mean).zip(&self.inv_std).map(|((x, m), s)| (x - m) * s).collect();
        let mut p = 0;
        let nl = self.dims.len() - 1;
        for l in 0..nl {
            let (ni, no) = (self.dims[l], self.dims[l + 1]);
            let w = &self.params[p..p + ni * no];
            let bias = &self.params[p + ni * no..p + ni * no + no];
            p += ni * no + no;
            let mut y = vec![0.0f32; no];
            for j in 0..no {
                let row = &w[j * ni..(j + 1) * ni];
                let mut s = bias[j];
                for i in 0..ni {
                    s += row[i] * a[i];
                }
                y[j] = if l + 1 < nl { s.tanh() } else { s };
            }
            a = y;
        }
        out[..a.len()].copy_from_slice(&a);
    }
}

/// The trained pilot: frame text in, action text out (the scripted pilot's interface).
#[derive(Clone, Debug)]
pub struct PolicyPilot {
    pub enc: Encoder,
    pub net: Mlp,
    /// the last decision's input and raw output (for the tools)
    pub last_obs: [f32; N_OBS],
    pub last_out: [f32; N_ACT],
}

impl PolicyPilot {
    pub fn new(net: Mlp) -> PolicyPilot {
        PolicyPilot { enc: Encoder::new(), net, last_obs: [0.0; N_OBS], last_out: [0.0; N_ACT] }
    }

    pub fn decide(&mut self, frame: &str) -> String {
        if !self.read(frame) {
            return "resync: true\n".into();
        }
        self.act()
    }

    pub fn read(&mut self, frame: &str) -> bool {
        self.enc.read(frame)
    }

    pub fn act(&mut self) -> String {
        let Some((seq, x)) = self.enc.encode() else { return "resync: true\n".into() };
        let mut y = [0.0f32; N_ACT];
        self.net.forward(&x, &mut y);
        let a = clamp_out(&y);
        self.last_obs = x;
        self.last_out = y;
        action_text(seq, &a)
    }
}

/// What one flight gave.
#[derive(Clone, Debug, Default)]
pub struct Flight {
    pub outcome: String,
    pub detail: String,
    pub score: f64,
    pub t: f64,
    pub limit_breaks: u32,
    pub decisions: u64,
    /// processor time in the decider (s): parse, fold, encode, forward, write
    pub decide_s: f64,
    pub digest: u64,
}

impl Flight {
    pub fn delivered(&self) -> bool {
        self.outcome == "delivered"
    }

    pub fn word(&self) -> String {
        if self.detail.is_empty() { self.outcome.clone() } else { format!("{} ({})", self.outcome, self.detail) }
    }
}

/// Fly one session in process as the harness does (a frame every `round(tick_hz / rate_hz)` ticks, its answer taking
/// effect `delay_ms` later), with any decider: frame text in, action text out. `each_tick` sees the session before
/// every tick (only the training tools use it, to disturb the flight; a match passes `|_| {}`).
pub fn fly(
    scfg: crate::session::SessionConfig,
    rate_hz: f64,
    delay_ms: f64,
    decide: &mut dyn FnMut(&str) -> String,
    each_tick: &mut dyn FnMut(&mut crate::session::Session),
) -> Flight {
    fly_session(scfg, rate_hz, delay_ms, decide, each_tick).0
}

/// [`fly`], and the session as it ended (for its record and the ladder's result record).
pub fn fly_session(
    scfg: crate::session::SessionConfig,
    rate_hz: f64,
    delay_ms: f64,
    decide: &mut dyn FnMut(&str) -> String,
    each_tick: &mut dyn FnMut(&mut crate::session::Session),
) -> (Flight, crate::session::Session) {
    use crate::action::Action;
    use crate::feed::{Feed, snapshot};
    use crate::perception::Perceiver;
    use crate::session::{Outcome, Session};
    let hz = scfg.tick_hz as f64;
    let mut s = Session::new(scfg);
    let mut per = Perceiver::new(&mut s);
    let mut feed = Feed::new(3.0);
    let every = (hz / rate_hz).round().max(1.0) as u64;
    let delay = (delay_ms / 1000.0 * hz).round() as u64;
    let mut q: std::collections::VecDeque<(u64, Result<Action, String>)> = Default::default();
    let mut r = Flight::default();
    while !s.done() {
        if s.tick.is_multiple_of(every) {
            let snap = snapshot(&mut s, &mut per);
            let (text, _) = feed.compose(&snap);
            let t0 = std::time::Instant::now();
            let a = decide(&text);
            r.decide_s += t0.elapsed().as_secs_f64();
            r.decisions += 1;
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
        each_tick(&mut s);
        s.step();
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
    r.digest = s.digest();
    (r, s)
}
