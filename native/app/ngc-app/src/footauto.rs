//! `--foot --autowalk` (with `--shot`): the man on foot proven without a hand on the keyboard (the form of
//! tomcatauto.rs and drive.rs `--autodrive`). Engine-free: the script makes the rifleman's input each frame from the
//! time and the simulation's state, and keeps the numbers the report gives.
//!
//! The script: stand 1 s; walk (quick time, `walk`) 30 m straight on, along the road where foot.rs found one; turn
//! 90 degrees right with the mouse; crouch; go prone; stand; aim down the sights; fire five rounds (one press each:
//! the M16A1 is on semi); reload (R: the tactical reload); then hold the aim. With `--deck` the same on the
//! ALBATROSS's flight deck (the walk is along her deck, bow to stern).
//!
//! `--autoaim <slot>[gl]` is the other script (for the sights, one weapon a run): stand 1 s; draw the weapon in that
//! slot (1 to 4; with `gl`, then its launcher); bring it up and hold the aim. The picture at the run's end is that
//! weapon's sight picture.

use serde_json::{Value, json};

/// The phases in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Settle,
    /// `--autoaim`: the slot drawn (and the launcher chosen), then straight to Hold
    Draw,
    Walk,
    Turn,
    Crouch,
    Prone,
    Stand,
    Aim,
    Fire,
    Reload,
    Hold,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Settle => "settle",
            Phase::Draw => "draw",
            Phase::Walk => "walk",
            Phase::Turn => "turn",
            Phase::Crouch => "crouch",
            Phase::Prone => "prone",
            Phase::Stand => "stand",
            Phase::Aim => "aim",
            Phase::Fire => "fire",
            Phase::Reload => "reload",
            Phase::Hold => "hold (done)",
        }
    }
}

/// What the script reads of the man each frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    /// the walker's feet (x, y, z), and his own steps along the ground so far (footsim `stride`: on a moving deck,
    /// his walking, not the ship's)
    pub at: [f64; 3],
    pub stride: f64,
    /// the floor under them as the world answers it, when he stands on something (not on a ladder, swimming or in
    /// the air)
    pub floor: Option<f64>,
    /// the rifleman's stance now and the weapon's rounds (magazine + chamber)
    pub stance_prone: bool,
    pub rounds: f64,
    /// the weapon is busy with an action (a reload)
    pub busy: bool,
    /// shots this frame (the `shot` events)
    pub shots: u32,
    // ---- war3: his eye and his aim (the soldier's `aimYaw`, `aimPitch`), for `--autoaim war`
    pub eye: [f64; 3],
    pub aim: [f64; 2],
    // ---- end war3
}

/// The script and its numbers.
pub struct Auto {
    pub phase: Phase,
    t: f64,
    clock: f64,
    walk_from: [f64; 3],
    stride_from: f64,
    /// the straight-line distance over the ground (world) in the walk
    pub moved: f64,
    pub walked: f64,
    pub walk_s: f64,
    pub fired: u32,
    pub rounds_before: f64,
    pub rounds_after_fire: f64,
    pub rounds_after_reload: f64,
    pub worst_feet: f64,
    pub worst_feet_at: [f64; 3],
    pub reload_began: bool,
    /// the phases' start times (s), for the report
    pub log: Vec<(Phase, f64)>,
    turn_left: f64,
    pressed: bool,
    /// `--autoaim`: the slot to draw (1 to 4) and whether its launcher is chosen after
    tour: Option<(u8, bool)>,
    gl_done: bool,
    /// war3: `--autoaim war`: he turns on the nearest enemy of the war and fires on him
    war: bool,
}

/// The walk's length (m) and the turn (rad, to the right).
pub const WALK_M: f64 = 30.0;
const TURN: f64 = std::f64::consts::FRAC_PI_2;

impl Default for Auto {
    fn default() -> Self {
        Auto {
            phase: Phase::Settle,
            t: 0.0,
            clock: 0.0,
            walk_from: [0.0; 3],
            stride_from: 0.0,
            moved: 0.0,
            walked: 0.0,
            walk_s: 0.0,
            fired: 0,
            rounds_before: 0.0,
            rounds_after_fire: 0.0,
            rounds_after_reload: 0.0,
            worst_feet: 0.0,
            worst_feet_at: [0.0; 3],
            reload_began: false,
            log: vec![(Phase::Settle, 0.0)],
            turn_left: TURN,
            pressed: false,
            tour: None,
            gl_done: false,
            war: false,
        }
    }
}

fn idle() -> Value {
    json!({"move":[0,0],"look":[0,0],"actions":[],"sprint":false,"walk":false,"ads":false,"fire":false,"lean":0})
}

impl Auto {
    /// The `--autoaim` script: `"3"` or `"1gl"` (None when it names no slot from 1 to 4).
    pub fn aim(spec: &str) -> Option<Auto> {
        if spec == "war" {
            return Some(Auto { war: true, ..Auto::default() });
        }
        let gl = spec.ends_with("gl");
        let slot: u8 = spec.trim_end_matches("gl").parse().ok().filter(|s| (1..=4).contains(s))?;
        Some(Auto { tour: Some((slot, gl)), ..Auto::default() })
    }

    fn next(&mut self, p: Phase) {
        self.phase = p;
        self.t = 0.0;
        self.log.push((p, self.clock));
    }

    /// The input for this frame (`seen`: the man after the previous frame).
    pub fn input(&mut self, dt: f64, seen: &Seen) -> Value {
        self.clock += dt;
        self.t += dt;
        self.fired += seen.shots;
        if let Some(f) = seen.floor {
            let d = (seen.at[1] - f).abs();
            if d > self.worst_feet {
                self.worst_feet = d;
                self.worst_feet_at = seen.at;
            }
        }
        let mut i = idle();
        if self.war {
            return self.war_input(dt, seen, i);
        }
        match self.phase {
            Phase::Settle => {
                if self.t > 1.0 {
                    self.walk_from = seen.at;
                    self.stride_from = seen.stride;
                    self.next(if self.tour.is_some() { Phase::Draw } else { Phase::Walk });
                }
            }
            Phase::Draw => {
                let (slot, gl) = self.tour.unwrap_or((1, false));
                if self.t == dt && slot > 1 {
                    i["actions"] = json!([format!("slot{slot}")]);
                }
                // the swap is over well inside 2.5 s; then the launcher, and a second and a half for its change
                if gl && !self.gl_done && self.t > 2.5 {
                    self.gl_done = true;
                    i["actions"] = json!(["gl"]);
                }
                if self.t > if gl { 4.0 } else { 2.5 } {
                    self.next(Phase::Hold);
                }
            }
            Phase::Walk => {
                self.moved =
                    ((seen.at[0] - self.walk_from[0]).powi(2) + (seen.at[2] - self.walk_from[2]).powi(2)).sqrt();
                let d = seen.stride - self.stride_from;
                self.walked = d;
                self.walk_s = self.t;
                if d >= WALK_M || self.t > 60.0 {
                    self.next(Phase::Turn);
                } else {
                    i["move"] = json!([0, 1]);
                    i["walk"] = json!(true);
                }
            }
            Phase::Turn => {
                // a quarter turn to the right over a second, as a mouse would
                let k = (TURN * dt).min(self.turn_left);
                self.turn_left -= k;
                i["look"] = json!([k, 0]);
                if self.turn_left <= 0.0 && self.t > 1.2 {
                    self.next(Phase::Crouch);
                }
            }
            Phase::Crouch => {
                if self.t == dt {
                    i["stance"] = json!("crouch");
                }
                if self.t > 1.5 {
                    self.next(Phase::Prone);
                }
            }
            Phase::Prone => {
                if self.t == dt {
                    i["stance"] = json!("prone");
                }
                if self.t > 3.0 {
                    self.next(Phase::Stand);
                }
            }
            Phase::Stand => {
                if self.t == dt {
                    i["stance"] = json!("stand");
                }
                if self.t > 2.5 && !seen.stance_prone {
                    self.next(Phase::Aim);
                }
            }
            Phase::Aim => {
                i["ads"] = json!(true);
                if self.t > 1.5 {
                    self.rounds_before = seen.rounds;
                    self.next(Phase::Fire);
                }
            }
            Phase::Fire => {
                i["ads"] = json!(true);
                // one press each 0.35 s: down for 0.06 s
                let ph = self.t % 0.35;
                self.pressed = ph < 0.06;
                i["fire"] = json!(self.pressed && self.fired < 5);
                if (self.fired >= 5 && self.t > 0.6) || self.t > 8.0 {
                    self.rounds_after_fire = seen.rounds;
                    self.next(Phase::Reload);
                }
            }
            Phase::Reload => {
                if self.t == dt {
                    i["actions"] = json!(["reload"]);
                }
                if seen.busy {
                    self.reload_began = true;
                }
                if (self.reload_began && !seen.busy && self.t > 0.5) || self.t > 8.0 {
                    self.rounds_after_reload = seen.rounds;
                    self.next(Phase::Hold);
                }
            }
            Phase::Hold => {
                i["ads"] = json!(true);
            }
        }
        i
    }

    /// The report's lines.
    pub fn summary(&self, walk_speed: f64) -> String {
        let log: Vec<String> = self.log.iter().map(|(p, t)| format!("{} {t:.1}", p.name())).collect();
        if let Some((slot, gl)) = self.tour {
            return format!(
                "foot autoaim: slot {slot}{}: phase {}  ·  phases (s): {}\n",
                if gl { " and its launcher" } else { "" },
                self.phase.name(),
                log.join(", ")
            );
        }
        format!(
            "foot autowalk: phase {}  ·  phases (s): {}\n\
             foot autowalk: walked {:.2} m (his steps; {:.2} m in a straight line over the ground) in {:.2} s = {:.3} m/s (the walker's own walking speed {:.2} m/s: {:+.1} %)\n\
             foot autowalk: rounds fired {} (in the weapon {} before, {} after, {} after the reload: {})\n\
             foot autowalk: the feet off the ground (terrain or deck as sampled) at worst {:.4} m (at x {:.1} y {:.2} z {:.1})\n",
            self.phase.name(),
            log.join(", "),
            self.walked,
            self.moved,
            self.walk_s,
            if self.walk_s > 0.0 { self.walked / self.walk_s } else { 0.0 },
            walk_speed,
            if self.walk_s > 0.0 { (self.walked / self.walk_s / walk_speed - 1.0) * 100.0 } else { 0.0 },
            self.fired,
            self.rounds_before,
            self.rounds_after_fire,
            self.rounds_after_reload,
            if self.rounds_after_reload > self.rounds_after_fire { "reloaded" } else { "NOT reloaded" },
            self.worst_feet,
            self.worst_feet_at[0],
            self.worst_feet_at[1],
            self.worst_feet_at[2],
        )
    }
}

// ---- war3: `--autoaim war` (with `--war` and `--war-cam battle`: a picture of the man on foot in a fight)
impl Auto {
    /// He settles a second, then turns on the nearest enemy of the war (warfoot.rs: a RUNAWAY soldier or machine
    /// within 300 m on the frame's snapshot) as the rich Marine's AI turns (richmarine.js: at most 4.5 rad/s), down
    /// the sights, and fires single shots each 0.3 s once he is on him; reloads when the magazine is out.
    fn war_input(&mut self, dt: f64, seen: &Seen, mut i: serde_json::Value) -> serde_json::Value {
        use serde_json::json;
        if self.t < 1.0 {
            return i;
        }
        if self.phase != Phase::Fire {
            self.next(Phase::Fire);
        }
        if seen.rounds <= 0.0 && !seen.busy {
            i["actions"] = json!(["reload"]);
            return i;
        }
        let Some(t) = crate::warfoot::nearest_enemy(seen.eye, 300.0) else { return i };
        i["ads"] = json!(true);
        let yaw_t = (-(t[0] - seen.eye[0])).atan2(-(t[2] - seen.eye[2]));
        let pitch_t =
            (t[1] - seen.eye[1] + 0.05).atan2(((t[0] - seen.eye[0]).powi(2) + (t[2] - seen.eye[2]).powi(2)).sqrt());
        let tau = std::f64::consts::TAU;
        let dyaw = (yaw_t - seen.aim[0] + std::f64::consts::PI).rem_euclid(tau) - std::f64::consts::PI;
        let dpitch = pitch_t - seen.aim[1];
        let max = 4.5 * dt;
        i["look"] = json!([-dyaw.clamp(-max, max), dpitch.clamp(-max, max)]);
        let on = dyaw.abs() < 0.01 && dpitch.abs() < 0.01;
        let ph = self.clock % 0.3;
        self.pressed = on && ph < 0.06;
        i["fire"] = json!(self.pressed);
        i
    }
}
// ---- end war3
