//! The scripted pilot of E0: its only input is the frame as text, its only output the action as text. It parses the
//! YAML itself ([`crate::yaml::parse`] on the string, [`crate::feed::fold`] for the deltas) and keeps its own memory
//! between frames, as any reader of the feed may. It is given nothing else: not the session, not the destination's
//! coordinates, not its frame rate or its delay (it reads `t`, and measures its loop from the `ack`).
//!
//! It flies as a careful pilot with the stability assist on (an aid the person has: H, or a HOTAS button): the cyclic
//! commands an attitude (heli.js `assist`: pitch 0.33 rad and bank 0.55 rad at full deflection), the pedals a yaw
//! rate at low speed. The lift-off is the program's `--autofly` (`huey.rs`): wait for flight rpm with the throttle
//! open, then raise the collective, easing off above 48 psi. Then one law, no modes:
//! - **where the pad is**: a position it keeps by dead reckoning (the HUD's heading and speed; the ground's drift when
//!   low), set from the briefing card at the start and corrected each time it sees the pad (its bearing, and its
//!   distance from the elevation angle and the height when steep, from the range estimate when not); the head is
//!   kept on it, so it stays in view;
//! - **how fast**: toward the pad at `sqrt(2 a D)` (a = 0.35 m/s2, at most 30 m/s): it slows into the hover over the
//!   pad by itself; the velocity error sets pitch and bank (with integrators), the slip ball the pedals at speed, the
//!   bearing the pedals when slow and far;
//! - **how high**: 5 m + 8 % of the distance over the ground, at most 60 m; over the pad and slow it lets down at
//!   200 fpm, 100 fpm below 3 m; on the skids it lowers the collective.
//!
//! The gains are softened to its own loop (frame interval plus the delay it measures): a reader of a few frames a
//! second with a long delay flies gentler, as a person would. Everything else is fixed: the responsiveness curve is
//! the price of rate and delay for one law.

use crate::feed::fold;
use crate::yaml::{Node, parse};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Wait,
    Lift,
    Fly,
    Down,
}

/// The pilot's memory.
#[derive(Clone, Debug)]
pub struct Pilot {
    pub state: Option<Node>,
    pub phase: Phase,
    last_t: Option<f64>,
    coll: f64,
    /// where it thinks it is from the start pad (m east, m north)
    pos: [f64; 2],
    /// where it thinks the pad is (m east, m north); None until the briefing is read
    pad: Option<[f64; 2]>,
    started: bool,
    ball: f64,
    /// velocity integrators (pitch, bank) in cyclic units
    vi: [f64; 2],
    /// the frames it answered (seq, t) and its measured latency (s)
    asked: Vec<(u64, f64)>,
    pub lat: f64,
    pub resyncs: u32,
    pub decisions: u64,
}

impl Default for Pilot {
    fn default() -> Self {
        Pilot::new()
    }
}

fn f(n: &Node, p: &str) -> Option<f64> {
    n.path(p).and_then(Node::as_f64)
}

fn wrap180(a: f64) -> f64 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a <= -180.0 {
        a += 360.0;
    }
    a
}

impl Pilot {
    pub fn new() -> Pilot {
        Pilot {
            state: None,
            phase: Phase::Wait,
            last_t: None,
            coll: 0.0,
            pos: [0.0; 2],
            pad: None,
            started: false,
            ball: 0.0,
            vi: [0.0; 2],
            asked: Vec::new(),
            lat: 0.0,
            resyncs: 0,
            decisions: 0,
        }
    }

    /// Read a frame, answer an action (YAML).
    pub fn decide(&mut self, frame: &str) -> String {
        if !self.read(frame) {
            return "resync: true\n".into();
        }
        self.act()
    }

    /// Fold a frame in without answering it: a reader with several frames waiting folds them all (deltas build on
    /// each other) and answers only the newest. False: unreadable, or a delta on a frame it does not hold (ask for a
    /// resync).
    pub fn read(&mut self, frame: &str) -> bool {
        let Ok(fr) = parse(frame) else { return false };
        if !fold(&mut self.state, &fr) {
            self.resyncs += 1;
            return false;
        }
        // its own loop's latency, from the text: the ack names the frame its last action answered
        let t = f(&fr, "t").unwrap_or(0.0);
        if let Some(a) = fr.path("ack.seq").and_then(Node::as_f64) {
            if let Some(&(_, ta)) = self.asked.iter().find(|x| x.0 == a as u64) {
                self.lat = 0.7 * self.lat + 0.3 * (t - ta);
            }
        }
        true
    }

    /// Answer the newest frame it holds.
    pub fn act(&mut self) -> String {
        let Some(st) = self.state.clone() else { return "resync: true\n".into() };
        self.decisions += 1;
        let seq = f(&st, "seq").unwrap_or(0.0) as u64;
        let t = f(&st, "t").unwrap_or(0.0);
        let dt = self.last_t.map_or(0.0, |l| (t - l).clamp(0.0, 2.0));
        self.last_t = Some(t);
        self.asked.push((seq, t));
        if self.asked.len() > 64 {
            self.asked.remove(0);
        }
        // gains softened to the loop
        let g = (0.25 / (self.lat + dt).max(1e-3)).clamp(0.15, 1.0);
        let get = |p: &str, d: f64| f(&st, p).unwrap_or(d);
        let nr = get("hud.nr_pct", 0.0);
        let tq = get("hud.tq_psi", 0.0);
        let spd = get("hud.spd_kt", 0.0) / 1.944;
        let agl = get("hud.agl_m", 0.0);
        let hdg = get("hud.hdg_deg", 0.0);
        let vs = f(&st, "panel.vsi_fpm").unwrap_or(get("hud.vs_fpm", 0.0));
        let on_skids = st.path("hud.state").and_then(Node::as_str) == Some("on-skids");
        let hint = st.path("hud.hint").and_then(Node::as_str).unwrap_or("").to_string();
        let drift = (f(&st, "ground.drift_fwd_kt"), f(&st, "ground.drift_right_kt"));
        // velocity over the ground in the nose's axes: the ground's drift when low, else the speed along the nose
        let (vf, vr) = match drift {
            (Some(a), Some(b)) => (a / 1.944, b / 1.944),
            _ => (spd, 0.0),
        };
        // dead reckoning (east, north)
        let (s, c) = hdg.to_radians().sin_cos();
        self.pos[0] += (s * vf + c * vr) * dt;
        self.pos[1] += (c * vf - s * vr) * dt;
        if self.pad.is_none() {
            let b = get("task.brg_deg", 0.0).to_radians();
            let d = get("task.dist_m", 0.0);
            self.pad = Some([b.sin() * d, b.cos() * d]);
        }
        // a sighting corrects where the pad is
        let dest = st.path("task.dest").and_then(Node::as_str).unwrap_or("").to_string();
        let seen = st.get("view").and_then(Node::as_list).and_then(|l| {
            l.iter().find(|x| x.get("id").and_then(Node::as_str) == Some(dest.as_str())).map(|x| {
                (
                    f(x, "brg_deg").unwrap_or(0.0),
                    f(x, "el_deg").unwrap_or(0.0),
                    x.get("rng_m")
                        .and_then(Node::as_list)
                        .and_then(|l| l.first())
                        .and_then(Node::as_f64)
                        .unwrap_or(1e4),
                )
            })
        });
        if let Some((rel, el, r)) = seen {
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
        }
        let pad = self.pad.unwrap();
        let (dx, dn) = (pad[0] - self.pos[0], pad[1] - self.pos[1]);
        let dist = dx.hypot(dn);
        let rel = wrap180(dx.atan2(dn).to_degrees() - hdg);

        let mut out = format!("seq: {seq}\n");
        if !self.started {
            self.started = true;
            out.push_str("press: [sas_on]\n");
        }
        let mut cyc = [0.0, 0.0];
        let mut pedal = 0.0;
        let mut vs_t = f64::NAN;
        // the head on the pad (so it stays in view)
        let el_pad = -(agl.max(1.0)).atan2(dist.max(1.0)).to_degrees();
        let head = [rel.clamp(-150.0, 150.0), (el_pad + 3.0).clamp(-80.0, -9.0)];
        if self.phase == Phase::Wait && nr >= 97.0 && !hint.contains("ROLLING") && !hint.contains("COMING UP") {
            self.phase = Phase::Lift;
        }
        if self.phase == Phase::Lift {
            // huey.rs --autofly: up toward the climb setting, easing off above 48 psi
            if tq > 44.0 {
                self.coll -= 0.10 * dt;
            } else {
                self.coll += 0.16 * dt;
            }
            self.coll = self.coll.clamp(0.0, 0.72);
            if agl >= 3.0 {
                self.phase = Phase::Fly;
            }
        }
        if self.phase == Phase::Fly && on_skids && dist < 15.0 {
            self.phase = Phase::Down;
        }
        if self.phase == Phase::Fly {
            // how fast: toward the pad at sqrt(2 a D), slower while low after the lift-off
            let mut v = (2.0 * 0.35 * (dist - 1.0).max(0.0)).sqrt().min(30.0);
            if agl < 15.0 && dist > 60.0 {
                v = v.min(8.0);
            }
            let (s, c) = rel.to_radians().sin_cos();
            let (wf, wr) = (v * c, v * s);
            let (ef, er) = (wf - vf, wr - vr);
            self.vi[1] = (self.vi[1] - ef * 0.02 * g * dt).clamp(-0.5, 0.5);
            self.vi[0] = (self.vi[0] + er * 0.02 * g * dt).clamp(-0.5, 0.5);
            let pitch = (-ef * 0.03 * g).clamp(-0.2, 0.15);
            let bank = (er * 0.04 * g).clamp(-0.35, 0.35);
            cyc = [(bank / 0.55 + self.vi[0]).clamp(-0.7, 0.7), (pitch / 0.33 + self.vi[1]).clamp(-0.7, 0.7)];
            // pedals: the ball in the middle at speed (the assist's own slip term turns the nose away: findings), the
            // nose to the pad when slow and far
            if let Some(b) = f(&st, "panel.slip").filter(|_| spd > 18.0) {
                self.ball = (self.ball + b * 0.6 * g * dt).clamp(-0.6, 0.6);
                pedal = (b * 0.8 * g + self.ball).clamp(-0.8, 0.8);
            } else {
                self.ball *= 0.5f64.powf(dt);
                if dist > 20.0 && spd < 12.0 {
                    pedal = (rel * 0.015 * g).clamp(-0.5, 0.5);
                }
            }
            // how high
            let over = dist < 3.0 && vf.hypot(vr) < 1.0;
            let h_t = (5.0 + 0.08 * dist).min(60.0);
            vs_t =
                if over { if agl > 3.0 { -200.0 } else { -100.0 } } else { ((h_t - agl) * 40.0).clamp(-600.0, 600.0) };
            let e = vs_t - vs;
            self.coll = (self.coll + e * 0.00012 * g.sqrt() * dt).clamp(0.05, 0.85);
            if tq > 46.0 {
                self.coll -= 0.05 * dt;
            }
        }
        if self.phase == Phase::Down {
            self.coll = (self.coll - 0.3 * dt).max(0.0);
        }
        let cmd =
            if vs_t.is_nan() { self.coll } else { (self.coll + (vs_t - vs) * 0.00015 * g.sqrt()).clamp(0.0, 0.9) };
        out.push_str(&format!(
            "set: {{cyclic: [{:.3}, {:.3}], collective: {:.3}, pedal: {:.3}}}\nhead: {{yaw_deg: {:.0}, pitch_deg: {:.0}}}\n",
            cyc[0],
            cyc[1],
            cmd.clamp(0.0, 1.0),
            pedal,
            head[0],
            head[1]
        ));
        out
    }
}
