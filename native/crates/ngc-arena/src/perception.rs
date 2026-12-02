//! The perception filter, first version (`docs/ngc1980/ARENA.md` F2 to F4): what the pilot's seat of the UH-1H can
//! see, read and hear at this tick, as a frame's content ([`observe`]). Its numbers are [`PerceptionRules`], with a
//! version; each says where it comes from, and the ones that are guesses say so (to be calibrated against a person).
//!
//! What it gives (the seat's contract, `docs/ngc1980/findings/native-arena.md` "The seat"):
//! - `hud`: the program's HUD lines (`hueyLine`, the state line, the hint, the message), always, as the program shows
//!   them in every view and to their printed resolution (`rules.hud`; off: a sim without the HUD).
//! - `panel`: the instruments whose dial is inside the field of view, each to its gauge's resolution.
//! - `view`: the islands and the pads inside the field of view, in line of sight over the ground, larger than the
//!   smallest thing a screen shows; each with its bearing from the nose and elevation to `ang_res_deg`, and a range
//!   that is an estimate with an error band ([`range_estimate`]). `ground`: the drift over the ground when low.
//! - `sound`: the rotor and the turbine as an ear knows them, the low rotor rpm horn, the cues since the last frame.
//! - `controls`: where the seat's stick, lever and pedals are (the hand knows).

use crate::session::Session;
use crate::yaml::Node;
use ngc_core::jsmath as m;
use ngc_core::three::{Euler, Order, Quaternion, Vector3};

/// The perception rules, versioned. A change to any number is a new version (ratings are kept per version).
#[derive(Clone, Debug, PartialEq)]
pub struct PerceptionRules {
    pub version: &'static str,
    /// The vertical field of view (deg): the program's default setting (testui.rs `fov`, 60; every seat view).
    pub fov_v_deg: f64,
    /// The screen's width over its height: 16:9, the common screen (an assumption: the program takes the window's).
    pub aspect: f64,
    /// The screen's height in pixels for the size rules: 1080 (an assumption: a common screen).
    pub screen_px: f64,
    /// The design eye's pitch (deg): hueycockpit.js `HUEY_EYE_PITCH` -0.16 rad. The head's pitch is absolute in the
    /// airframe; this is where it starts.
    pub eye_pitch_deg: f64,
    /// The eye in the airframe (m, three axes): hueycockpit.js `HUEY_EYE`.
    pub eye: [f64; 3],
    /// The head's limits (deg): huey.rs `LOOK_YAW` 2.75 rad, `LOOK_DOWN` 1.3 and `LOOK_UP` 0.85 rad from the eye's
    /// pitch.
    pub head_yaw_lim_deg: f64,
    pub head_pitch_min_deg: f64,
    pub head_pitch_max_deg: f64,
    /// How fast the head turns toward where it is told (deg/s). GUESS: a quick mouse look (the program's has no
    /// limit, its hat turns 126 deg/s); 460 deg/s is a person's quick head turn.
    pub head_rate_dps: f64,
    /// Nothing smaller than this many pixels across is reported. GUESS: 2 px.
    pub min_px: f64,
    /// A pad is told apart from the island it is on only from this many pixels across (its painted circle seen
    /// end-on). GUESS: 6 px.
    pub pad_px: f64,
    /// Haze: nothing beyond this (m). GUESS: the program draws the whole 5 km world in clear day; 9 km.
    pub vis_m: f64,
    /// Line of sight: the ground is sampled along the ray every this many metres (and the ray must clear it).
    pub los_step_m: f64,
    /// How often the set of things in line of sight is refreshed (Hz); their bearings, elevations and ranges are
    /// computed every frame. 60: a person's eye does not lose or gain a contact inside a 60 Hz display's frame.
    pub los_hz: f64,
    /// Bearings and elevations are given to this (deg). GUESS: 0.5 (a person resolves a pixel, 0.06 deg; the feed
    /// rounds to a size a reader can use).
    pub ang_res_deg: f64,
    /// Beyond this range (m) bearings and elevations are given to 1 deg (and widths always): a token budget choice,
    /// not a limit of the eye. GUESS: 1000 m.
    pub ang_res_far_m: f64,
    /// The range estimate: the relative error is `range_e_min + range_k_px / px` (px: the thing's size on the
    /// screen), raised to the next of `range_classes`. GUESS: 10 % at best; 100 % at 2 px.
    pub range_e_min: f64,
    pub range_k_px: f64,
    pub range_classes: [f64; 7],
    /// Below this height (m) the drift over the ground is seen (`ground`), to `drift_res_kt`. GUESS: 60 m, 1 kt.
    pub drift_agl_m: f64,
    pub drift_res_kt: f64,
    /// The rotor as the ear hears it: below `rotor_low_pct` low, above `rotor_high_pct` high. GUESS: 95 / 103 %
    /// (a pilot hears a few per cent of rotor droop).
    pub rotor_low_pct: f64,
    pub rotor_high_pct: f64,
    /// The program's HUD lines are on the screen in every view (huey.rs `hud`).
    pub hud: bool,
}

impl PerceptionRules {
    pub fn v0() -> PerceptionRules {
        PerceptionRules {
            version: "p0",
            fov_v_deg: 60.0,
            aspect: 16.0 / 9.0,
            screen_px: 1080.0,
            eye_pitch_deg: -0.16f64.to_degrees(),
            eye: [0.55, 0.16, -1.95],
            head_yaw_lim_deg: 2.75f64.to_degrees(),
            head_pitch_min_deg: (-0.16f64 - 1.3).to_degrees(),
            head_pitch_max_deg: (-0.16f64 + 0.85).to_degrees(),
            head_rate_dps: 460.0,
            min_px: 2.0,
            pad_px: 6.0,
            vis_m: 9000.0,
            los_step_m: 10.0,
            los_hz: 60.0,
            ang_res_deg: 0.5,
            ang_res_far_m: 1000.0,
            range_e_min: 0.08,
            range_k_px: 2.0,
            range_classes: [0.10, 0.15, 0.20, 0.30, 0.50, 0.75, 1.00],
            drift_agl_m: 60.0,
            drift_res_kt: 1.0,
            rotor_low_pct: 95.0,
            rotor_high_pct: 103.0,
            hud: true,
        }
    }
    /// The horizontal field of view (deg).
    pub fn fov_h_deg(&self) -> f64 {
        2.0 * ((self.fov_v_deg.to_radians() / 2.0).tan() * self.aspect).atan().to_degrees()
    }
    /// Radians per pixel at the centre of the screen.
    pub fn rad_per_px(&self) -> f64 {
        2.0 * (self.fov_v_deg.to_radians() / 2.0).tan() / self.screen_px
    }
}

/// A gauge of the pilot's panel: its key, where its dial is (hueycockpit.js's layout table, panel coordinates).
struct Gauge {
    key: &'static str,
    at: [f64; 2],
}

/// The pilot's instruments (hueycockpit.js's default layout; the traced panel items move some by a centimetre or two).
const GAUGES: [Gauge; 12] = [
    Gauge { key: "asi", at: [0.40, 0.14] },
    Gauge { key: "adi", at: [0.555, 0.14] },
    Gauge { key: "alt", at: [0.71, 0.14] },
    Gauge { key: "rmi", at: [0.40, 0.005] },
    Gauge { key: "ts", at: [0.555, 0.005] },
    Gauge { key: "vsi", at: [0.71, 0.005] },
    Gauge { key: "ralt", at: [0.555, -0.125] },
    Gauge { key: "egt", at: [-0.155, 0.15] },
    Gauge { key: "n1", at: [-0.03, 0.15] },
    Gauge { key: "tq", at: [0.1, 0.15] },
    Gauge { key: "tach", at: [0.235, 0.145] },
    Gauge { key: "fuel", at: [0.235, -0.09] },
];

/// A panel point in the airframe: the panel group at (0, -0.397, -2.653) tilted -0.25 rad about x (hueycockpit.js).
fn panel_point(at: [f64; 2]) -> Vector3 {
    let a: f64 = -0.25;
    Vector3::new(at[0], -0.397 + at[1] * a.cos(), -2.653 + at[1] * a.sin())
}

/// `x` rounded to a multiple of `r`.
pub fn q(x: f64, r: f64) -> f64 {
    m::round(x / r) * r
}

/// The decimals that print a multiple of `r`.
fn dec(r: f64) -> u8 {
    if r >= 1.0 {
        0
    } else if r >= 0.1 {
        1
    } else {
        2
    }
}

fn qn(x: f64, r: f64) -> Node {
    Node::num(q(x, r), dec(r))
}

/// A range as a person judges it from a thing's size on the screen: deterministic bands, not noise. The relative
/// error class `e` is the first of the rules' classes at least `e_min + k / px`; the estimate is the true range
/// rounded to the ladder `(1 + e)^n` (so a thing at a steady range reads a steady estimate, and the truth is always
/// inside estimate +- band), then to two significant figures. Bands rather than random noise: noise averages away
/// over frames (a fast reader would learn the true range by reading more often, which a person cannot), and a filter
/// without dice cannot change the simulation's state or depend on the frame rate.
pub fn range_estimate(r: f64, px: f64, rules: &PerceptionRules) -> (f64, f64) {
    let e0 = rules.range_e_min + rules.range_k_px / px.max(1e-6);
    let e = rules.range_classes.iter().copied().find(|&c| c >= e0 - 1e-12).unwrap_or(1.0);
    let k = (1.0 + e).ln();
    let est = (r.max(0.1).ln() / k).round() * k;
    let est = est.exp();
    let mag = 10f64.powf(est.log10().floor() - 1.0);
    let est = (est / mag).round() * mag;
    let band = (est * e / mag).round().max(1.0) * mag;
    (est, band)
}

/// The head's orientation in the world.
pub fn head_q(s: &Session) -> Quaternion {
    let h = &s.head;
    s.game.h.q.multiply(Quaternion::from_euler(Euler::new(h.pitch.to_radians(), -h.yaw.to_radians(), 0.0, Order::YXZ)))
}

/// The briefing: one document a client is given before its first frame (and with a resync), what does not change in
/// a match: the event, the goal, the limits, the seat, the rules' version, the clock, the field of view, and the
/// schema's units, so that the frames need not carry them.
pub fn brief(s: &Session) -> Node {
    let r = &s.cfg.rules;
    let ev = &s.cfg.event;
    Node::map(vec![
        ("v", Node::int(crate::feed::SCHEMA)),
        ("kind", Node::str("brief")),
        ("event", Node::str(ev.name)),
        (
            "seat",
            Node::map(vec![("craft", Node::str("UH-1H")), ("role", Node::str("pilot")), ("side", Node::str("blue"))]),
        ),
        (
            "goal",
            Node::str(format!(
                "land on pad-{} ({}): skids within {} m of its centre, settled {} s",
                s.dest.island, s.dest.name, ev.land.radius_m, ev.land.settle_s
            )),
        ),
        (
            "land_limits",
            Node::map(vec![
                ("sink_mps", Node::num(ev.land.sink_mps, 1)),
                ("gs_mps", Node::num(ev.land.gs_mps, 1)),
                ("tilt_deg", Node::num(ev.land.tilt_deg, 0)),
            ]),
        ),
        (
            "limits",
            Node::map(vec![
                ("tq_psi", Node::num(ev.limits.torque_psi, 0)),
                ("nr_pct", Node::List(vec![Node::num(ev.limits.nr_min_pct, 1), Node::num(ev.limits.nr_max_pct, 1)])),
                ("egt_c", Node::num(ev.limits.egt_c, 0)),
            ]),
        ),
        ("limit_s", Node::num(ev.limit_s, 0)),
        ("rules", Node::str(r.version)),
        ("tick_hz", Node::int(s.cfg.tick_hz as i64)),
        ("fov_deg", Node::List(vec![qn(r.fov_h_deg(), 1.0), qn(r.fov_v_deg, 1.0)])),
        (
            "head_limits_deg",
            Node::map(vec![
                ("yaw", qn(r.head_yaw_lim_deg, 1.0)),
                ("pitch", Node::List(vec![qn(r.head_pitch_min_deg, 1.0), qn(r.head_pitch_max_deg, 1.0)])),
            ]),
        ),
        (
            "notes",
            Node::str(
                "brg_deg: from the nose, + right; el_deg: above the horizon; rng_m: [estimate, band]; hud.spd_kt: the \
                 HUD's IAS figure, which is the ground speed; task.brg_deg / dist_m: the destination from the start \
                 pad; delta frames: changed keys only, gone: paths that left; actions: seq, set {cyclic [x+right, \
                 y+aft], collective 0..1, pedal +right}, press [sas, sas_on, sas_off, force_trim, engine, hyd_boost, \
                 fire_ext, landing_light], head {yaw_deg, pitch_deg}, resync, rate_hz",
            ),
        ),
    ])
}

/// Inside the field of view: a direction in the world, the head's orientation, the half-angles' tangents.
fn in_fov(d: Vector3, hq: Quaternion, tx: f64, ty: f64) -> bool {
    let l = d.apply_quaternion(hq.conjugate());
    l.z < 0.0 && (l.x / -l.z).abs() <= tx && (l.y / -l.z).abs() <= ty
}

/// The eye in the world.
pub fn eye_world(s: &Session) -> Vector3 {
    let e = s.cfg.rules.eye;
    Vector3::new(e[0], e[1], e[2]).apply_quaternion(s.game.h.q).add(s.game.h.pos)
}

/// Line of sight from `a` to `b` over the ground: the ground (or the sea) sampled every `step` metres along the ray,
/// the first and the last `skip` metres left out (the seat's own ground, the thing's own). Cost: one ground query a
/// sample (`SimZone::exact`).
pub fn los(s: &mut Session, a: Vector3, b: Vector3, step: f64, skip: f64) -> bool {
    let d = b.sub(a);
    let len = d.length();
    let mut t = skip;
    while t < len - skip {
        let p = a.add_scaled_vector(d, t / len);
        if m::max(s.zone.exact(p.x, p.z), 0.0) > p.y {
            return false;
        }
        t += step;
    }
    true
}

/// Counters for the costs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cost {
    /// line-of-sight rays marched, and the refreshes of the visible set
    pub los_rays: u64,
    pub los_refreshes: u64,
}

/// A thing in the world the seat may see: the islands and their pads (they do not move: their points are taken once).
#[derive(Clone, Debug)]
pub struct Thing {
    pub id: String,
    pub what: &'static str,
    pub p: Vector3,
    /// across (m)
    pub size: f64,
    /// the island it is (to leave it out while she is over it), centre and radius
    pub isl: Option<(f64, f64, f64)>,
}

/// The filter's state for one seat: the things, and which were in line of sight at the last refresh (the visible set
/// is refreshed at `rules.los_hz`, the values at every frame).
pub struct Perceiver {
    pub things: Vec<Thing>,
    pub los_ok: Vec<bool>,
    pub los_tick: Option<u64>,
    pub cost: Cost,
}

impl Perceiver {
    pub fn new(s: &mut Session) -> Perceiver {
        let mut things = Vec::new();
        for (i, isl) in ngc_world::sites::ISLANDS.iter().enumerate() {
            let pad = s.zone.pads[i];
            let top = Vector3::new(isl.x, m::max(s.zone.exact(isl.x, isl.z), 0.0) + 10.0, isl.z);
            things.push(Thing {
                id: format!("isl-{i}"),
                what: "land",
                p: top,
                size: 2.0 * isl.r,
                isl: Some((isl.x, isl.z, isl.r)),
            });
            let pad_p = Vector3::new(pad.x, m::max(s.zone.exact(pad.x, pad.z), 0.0) + 0.3, pad.z);
            things.push(Thing { id: format!("pad-{i}"), what: "pad", p: pad_p, size: 2.0 * pad.r, isl: None });
        }
        let n = things.len();
        Perceiver { things, los_ok: vec![false; n], los_tick: None, cost: Cost::default() }
    }

    /// The frame's content for the seat now.
    pub fn observe(&mut self, s: &mut Session) -> Vec<(&'static str, Node)> {
        let every = (s.cfg.tick_hz as f64 / s.cfg.rules.los_hz).round().max(1.0) as u64;
        if self.los_tick.is_none_or(|t| s.tick >= t + every) {
            self.los_tick = Some(s.tick);
            self.cost.los_refreshes += 1;
            let eye = eye_world(s);
            let r = s.cfg.rules.clone();
            for (k, th) in self.things.iter().enumerate() {
                let d = th.p.sub(eye).length();
                // only what could be big enough to show is marched (whatever the head's direction: turning the head
                // shows it at once)
                let need = if th.what == "pad" { r.pad_px } else { r.min_px };
                self.los_ok[k] = d <= r.vis_m && th.size / d / r.rad_per_px() >= need && {
                    self.cost.los_rays += 1;
                    los(s, eye, th.p, r.los_step_m, 3.0)
                };
            }
        }
        observe_with(s, &self.things, &self.los_ok)
    }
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

/// The frame's content for the seat now (everything but the frame's own header), with the line of sight of each
/// thing as last refreshed.
fn observe_with(s: &mut Session, things: &[Thing], los_ok: &[bool]) -> Vec<(&'static str, Node)> {
    let r = s.cfg.rules.clone();
    let t = s.t();
    let hq = head_q(s);
    let tx = (r.fov_h_deg().to_radians() / 2.0).tan();
    let ty = (r.fov_v_deg.to_radians() / 2.0).tan();
    let eye = eye_world(s);
    let mut out: Vec<(&'static str, Node)> = Vec::new();

    // ---- the task (the briefing card: where the destination is from the start pad)
    let (bx, bz) = (s.dest.x - s.start[0], s.dest.z - s.start[1]);
    let brief_brg = (m::atan2(bx, -bz).to_degrees() + 360.0) % 360.0;
    out.push((
        "task",
        Node::map(vec![
            ("dest", Node::str(format!("pad-{}", s.dest.island))),
            ("brg_deg", qn(brief_brg, 1.0)),
            ("dist_m", qn(m::hypot2(bx, bz), 10.0)),
            ("score", Node::num(s.running_score(), 0)),
            ("state", Node::str(s.outcome.as_ref().map_or("running", |o| o.word()))),
        ]),
    ));
    out.push(("head", Node::map(vec![("yaw_deg", qn(s.head.yaw, 1.0)), ("pitch_deg", qn(s.head.pitch, 1.0))])));

    let g = &s.game;
    let h = &g.h;
    // ---- the HUD (huey.rs `hud`: the state line, hueyLine, the hint, the message)
    if r.hud {
        let gs = m::hypot2(h.vel.x, h.vel.z) * 1.944;
        let hdg = (h.heading().to_degrees() + 360.0) % 360.0;
        let vs = m::round(h.vel.y * 196.85 / 100.0) * 100.0;
        let mut flags: Vec<Node> = Vec::new();
        for (on, f) in [
            (h.vrs > 0.4, "VORTEX_RING"),
            (g.sy.rpm_warn, "RPM"),
            (h.stall > 0.3, "BLADE_STALL"),
            (h.torque > 52.0, "OVERTORQUE"),
            (g.sy.gov == ngc_air::helisys::Gov::Emer, "GOV_EMER"),
        ] {
            if on {
                flags.push(Node::str(f));
            }
        }
        let state = match (g.z.alive, h.landed) {
            (false, _) => "lost",
            (true, true) => "on-skids",
            (true, false) => "flying",
        };
        let hint = {
            let hh = g.huey_hint();
            if !hh.is_empty() {
                hh
            } else if g.z.svc.is_some() {
                // padHint's first line (hueyworld.rs `pad_hint`) for a friendly pad
                let svc = g.z.svc.as_ref().unwrap();
                if g.g.fuel < 97.0 { format!("{}  -  REFUELLING", svc.name) } else { format!("{}  -  READY", svc.name) }
            } else {
                String::new()
            }
        };
        let mut hud = vec![
            ("state", Node::str(state)),
            ("fuel_pct", qn(g.g.fuel, 1.0)),
            ("nr_pct", qn(h.rpm() * 100.0, 1.0)),
            ("tq_psi", qn(h.torque, 1.0)),
            ("n1_pct", qn(h.n1 * 100.0, 1.0)),
            ("egt_c", qn(h.egt, 1.0)),
            ("spd_kt", qn(gs, 1.0)),
            ("vs_fpm", Node::num(vs, 0)),
            ("agl_m", qn(m::max(0.0, h.agl), 1.0)),
            ("hdg_deg", qn(hdg, 1.0)),
            ("coll_pct", qn(h.coll * 100.0, 1.0)),
            ("assist", Node::Bool(g.hi.sas)),
        ];
        if !flags.is_empty() {
            hud.push(("flags", Node::List(flags)));
        }
        if !hint.is_empty() {
            hud.push(("hint", Node::str(hint)));
        }
        if let Some(sd) = &s.said
            && t < sd.until
        {
            hud.push(("msg", Node::str(sd.text.clone())));
        }
        out.push(("hud", Node::map(hud)));
    }

    // ---- the panel: each gauge whose dial is in the field of view, to its resolution
    let mut panel: Vec<(&str, Node)> = Vec::new();
    let eye_a = Vector3::new(r.eye[0], r.eye[1], r.eye[2]);
    let (pitch, roll, _) = h.attitude();
    let volts_ok = g.sy.volts > 18.0;
    for gg in GAUGES.iter() {
        let d = panel_point(gg.at).sub(eye_a).apply_quaternion(h.q);
        if !in_fov(d, hq, tx, ty) {
            continue;
        }
        match gg.key {
            "asi" => panel.push(("ias_kt", qn(h.ias, 2.0))),
            "adi" => {
                panel.push(("att_deg", Node::List(vec![qn(pitch.to_degrees(), 1.0), qn(-roll.to_degrees(), 1.0)])))
            }
            "alt" => panel.push(("alt_ft", qn(h.pos.y * 3.28084, 10.0))),
            "ts" => {
                if volts_ok {
                    panel.push(("turn_dps", qn((-h.w.y).to_degrees(), 0.5)));
                }
                panel.push(("slip", qn(h.slip, 0.1)));
            }
            "vsi" => panel.push(("vsi_fpm", qn(h.vel.y * 196.85, 50.0))),
            "ralt" => {
                if volts_ok && g.sy.ac {
                    panel.push(("ralt_ft", qn(m::min(m::max(0.0, h.agl) * 3.28084, 9999.0), 1.0)));
                }
            }
            "tach" => {
                panel.push(("n2_rpm", qn(h.n2 * 6600.0, 20.0)));
                let mut lamps: Vec<Node> = Vec::new();
                if g.sy.rpm_warn {
                    lamps.push(Node::str("rpm"));
                }
                if g.sy.master_caution {
                    lamps.push(Node::str("master_caution"));
                }
                if g.d.fire {
                    lamps.push(Node::str("fire"));
                }
                if !lamps.is_empty() {
                    panel.push(("lamps", Node::List(lamps)));
                }
            }
            "fuel" => panel.push(("fuel_lb", qn(g.g.fuel / 100.0 * 1358.0, 20.0))),
            _ => {}
        }
    }
    if !panel.is_empty() {
        out.push(("panel", Node::map(panel)));
    }

    // ---- outside: the islands and the pads
    let hdg = h.heading().to_degrees();
    let (px, pz) = (h.pos.x, h.pos.z);
    let agl = h.agl;
    let vel = h.vel;
    let fwd = h.forward();
    let rpp = r.rad_per_px();
    let mut view: Vec<Node> = Vec::new();
    for (th, &ok) in things.iter().zip(los_ok) {
        let (id, what, p, size) = (&th.id, th.what, th.p, th.size);
        // the island: unless she is over it
        if !ok || th.isl.is_some_and(|(x, z, ir)| m::hypot2(px - x, pz - z) < ir) {
            continue;
        }
        {
            let d = p.sub(eye);
            let dist = d.length();
            if dist > r.vis_m || !in_fov(d, hq, tx, ty) {
                continue;
            }
            let px_size = size / dist / rpp;
            let need = if what == "pad" { r.pad_px } else { r.min_px };
            if px_size < need {
                continue;
            }
            let brg = m::atan2(d.x, -d.z).to_degrees();
            let rel = wrap180(brg - hdg);
            let el = m::atan2(d.y, m::hypot2(d.x, d.z)).to_degrees();
            let (est, band) = range_estimate(dist, px_size, &r);
            let mut it = vec![
                ("id", Node::str(id.clone())),
                ("brg_deg", qn(rel, if dist > r.ang_res_far_m { 1.0 } else { r.ang_res_deg })),
                ("el_deg", qn(el, if dist > r.ang_res_far_m { 1.0 } else { r.ang_res_deg })),
                ("rng_m", Node::List(vec![Node::num(est, 0), Node::num(band, 0)])),
            ];
            if what == "land" {
                it.push(("w_deg", qn((size / dist).to_degrees(), 1.0)));
            }
            view.push(Node::map(it));
        }
    }
    out.push(("view", Node::List(view)));
    if agl <= r.drift_agl_m && s.game.z.alive {
        let f = Vector3::new(fwd.x, 0.0, fwd.z).normalize();
        let right = Vector3::new(-f.z, 0.0, f.x);
        let kt = 1.944;
        out.push((
            "ground",
            Node::map(vec![
                ("drift_fwd_kt", qn(vel.dot(f) * kt, r.drift_res_kt)),
                ("drift_right_kt", qn(vel.dot(right) * kt, r.drift_res_kt)),
            ]),
        ));
    }

    // ---- sound
    let g = &s.game;
    let h = &g.h;
    let nr = h.rpm() * 100.0;
    let rotor = if nr < 5.0 {
        "off"
    } else if nr < r.rotor_low_pct {
        "low"
    } else if nr > r.rotor_high_pct {
        "high"
    } else {
        "normal"
    };
    let turbine = if !h.run {
        "off"
    } else if h.n1 < 0.6 {
        "spooling"
    } else {
        "running"
    };
    // the horn (sound.rs: in the headset below 300 rotor rpm, above 30, unless parked with the lever down)
    let nr_rpm = h.rpm() * 324.0;
    let horn = g.sy.horn || (nr_rpm < 300.0 && nr_rpm > 30.0 && !(h.landed && h.c.coll < 0.05));
    // (`cues`: the feed adds the ones since each client's last frame)
    let mut snd = vec![("rotor", Node::str(rotor)), ("turbine", Node::str(turbine))];
    if horn {
        snd.push(("horn", Node::Bool(true)));
    }
    out.push(("sound", Node::map(snd)));
    let c = s.ctl;
    out.push((
        "controls",
        Node::map(vec![
            ("cyclic", Node::List(vec![qn(c.cyclic[0], 0.01), qn(c.cyclic[1], 0.01)])),
            ("collective", qn(c.collective, 0.01)),
            ("pedal", qn(c.pedal, 0.01)),
        ]),
    ));

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_estimate_holds_the_truth_and_widens() {
        let r = PerceptionRules::v0();
        for &(dist, px) in &[(30.0, 300.0), (400.0, 20.0), (2400.0, 3.0), (2417.0, 3.0), (5000.0, 2.0)] {
            let (est, band) = range_estimate(dist, px, &r);
            assert!((est - dist).abs() <= band + 1e-9, "{dist} m at {px} px: {est} +- {band}");
        }
        let (_, near) = range_estimate(1000.0, 100.0, &r);
        let (_, far) = range_estimate(1000.0, 3.0, &r);
        assert!(far > near * 3.0, "{near} {far}");
        // steady: neighbouring ranges in one band read the same
        assert_eq!(range_estimate(2400.0, 3.0, &r), range_estimate(2410.0, 3.0, &r));
    }
}
