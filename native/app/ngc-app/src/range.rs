//! The range: a scripted check of the Huey's weapons on real rounds, without a player (`--range gun:600`,
//! `--range rockets:1500`; `NGC_ROUNDS=real`). Engine-free, so that the scratch test on Linux runs the same check
//! the program runs.
//!
//! **The target** is HOME ISLAND's pad (the zone's first pad), its centre on the ground. **The helicopter** is held in
//! a hover (her pose set before each frame of the game: no drift, no rotation, the rotor at flight rpm) at the given
//! horizontal distance from it, on the first bearing (every 15 degrees from north, the lowest height first) from
//! which the pilot's line of sight to the pad clears the ground by 3 m all the way, and at least 20 m above the ground
//! under her; her nose is pitched and turned so that the pipper of the sight, harmonised for that weapon (reticle.rs
//! `bore`), lies on the pad's centre. The rounds are fired by the game itself (the keys, as `--press` presses them)
//! and flown by shots.rs; each impact is set against the pad's centre (where the sight pointed) and against
//! `ngc_air::rounds::fly` from the muzzle along the round's own line for that distance (its time of flight and its
//! drop below that line).

use crate::shots::{Impact, Surface, Weapon};
use ngc_air::rounds::Scale;
use ngc_air::rounds::{self, Ball};
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use ngc_models_air::hueycockpit::HUEY_EYE;

/// The pilot's line of sight clears the ground by this much (m), or by half its height above the pad near it.
pub const CLEAR: f64 = 3.0;
/// Her lowest height above the ground under her (m).
pub const MIN_AGL: f64 = 20.0;

/// The check, placed.
#[derive(Clone, Debug)]
pub struct Range {
    pub weapon: Weapon,
    /// the horizontal distance from her centre to the target (m)
    pub range: f64,
    pub target: Vector3,
    /// her centre and attitude (held)
    pub at: Vector3,
    pub q: Quaternion,
    pub yaw: f64,
    pub pitch: f64,
    /// the bearing from the target to her (deg from north, clockwise) and her height above the ground under her
    pub bearing: f64,
    pub agl: f64,
    /// the sight line (her frame) and the eye (her frame)
    pub bore: Vector3,
    pub eye: Vector3,
    /// the sight line's miss of the target after the solve (mil)
    pub solve_mil: f64,
    /// the drum's setting the sight line was drawn for (m; the caller's)
    pub setting: f64,
    /// the impacts of the rounds she fired while held
    pub hits: Vec<Impact>,
    /// the velocity she is given before each frame, so that after the frame's step of her flight model (the rotor's
    /// thrust and gravity) she is at rest: the hover the sight is harmonised for
    pub bias: Vector3,
    /// held at least once
    held: bool,
    /// the most she moved and the fastest she went in a frame (the hold's quality)
    pub drift: f64,
    pub creep: f64,
}

/// Her attitude from a yaw (rad, 0 = nose to -z) and a pitch (rad, + = nose up), no roll.
pub fn attitude(yaw: f64, pitch: f64) -> Quaternion {
    Quaternion::from_euler(Euler::new(pitch, yaw, 0.0, Order::YXZ))
}

fn az_el(d: Vector3) -> (f64, f64) {
    ((-d.x).atan2(-d.z), d.y.clamp(-1.0, 1.0).asin())
}

/// An angle into (-pi, pi].
fn wrap(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    a - t * ((a + std::f64::consts::PI) / t).floor()
}

impl Range {
    /// Places the check: `bore` and `eye` in her frame (x right, y up, -z forward), `target` on the ground.
    pub fn place(
        weapon: Weapon,
        range: f64,
        bore: Vector3,
        eye: Vector3,
        target: Vector3,
        surf: &mut dyn Surface,
    ) -> Option<Range> {
        for h in [30.0, 50.0, 80.0, 120.0, 180.0, 260.0] {
            for k in 0..24 {
                let b = k as f64 * 15.0;
                let (s, c) = b.to_radians().sin_cos();
                // north = -z, east = +x
                let x = target.x + s * range;
                let z = target.z - c * range;
                let floor = surf.floor(x, z);
                let y = (target.y + h).max(floor + MIN_AGL);
                let at = Vector3::new(x, y, z);
                if !clear(at.add(eye), target, surf) {
                    continue;
                }
                let mut r = Range {
                    weapon,
                    range,
                    target,
                    at,
                    q: Quaternion::default(),
                    yaw: 0.0,
                    pitch: 0.0,
                    bearing: b,
                    agl: y - floor,
                    bore,
                    eye,
                    solve_mil: 0.0,
                    setting: 0.0,
                    hits: Vec::new(),
                    bias: Vector3::default(),
                    held: false,
                    drift: 0.0,
                    creep: 0.0,
                };
                r.solve();
                return Some(r);
            }
        }
        None
    }

    /// Turns and pitches her until the sight line from her eye passes through the target.
    fn solve(&mut self) {
        let to = self.target.sub(self.at);
        let (mut yaw, mut pitch) = az_el(to.normalize());
        for _ in 0..12 {
            let q = attitude(yaw, pitch);
            let eye_w = self.at.add(self.eye.apply_quaternion(q));
            let want = az_el(self.target.sub(eye_w).normalize());
            let have = az_el(self.bore.apply_quaternion(q).normalize());
            yaw += wrap(want.0 - have.0);
            pitch += want.1 - have.1;
        }
        let q = attitude(yaw, pitch);
        let eye_w = self.at.add(self.eye.apply_quaternion(q));
        let want = self.target.sub(eye_w).normalize();
        let have = self.bore.apply_quaternion(q).normalize();
        self.solve_mil = want.angle_to(have) / ngc_air::hueysight::MIL;
        (self.yaw, self.pitch, self.q) = (yaw, pitch, q);
    }

    /// Before a frame of the game: her pose held, her velocity set so that the frame's step ends at rest (the last
    /// frame's leftover velocity taken off what she is given).
    pub fn hold(&mut self, h: &mut ngc_air::huey::HueySim) {
        if self.held && self.bias != Vector3::default() {
            self.drift = self.drift.max(h.pos.distance_to(self.at));
            self.creep = self.creep.max(h.vel.length());
            self.bias = self.bias.sub(h.vel);
        }
        self.held = true;
        h.pos = self.at;
        h.vel = self.bias;
        h.w = Vector3::default();
        h.q = self.q;
        h.landed = false;
    }

    /// Her eye in the world.
    pub fn eye_world(&self) -> Vector3 {
        self.at.add(self.eye.apply_quaternion(self.q))
    }

    /// The check's lines for the report: the placing, then each impact against the target and against
    /// `rounds::fly`, then the means.
    pub fn report(&self) -> String {
        let eye = self.eye_world();
        let slant = self.target.distance_to(eye);
        let mut s = format!(
            "range: {} at {:.0} m, the sight's drum set for {:.0} m (slant {:.0} m from the eye) to HOME ISLAND's pad centre x {:.1} y {:.1} z {:.1}; held at bearing {:.0} deg, {:.0} m above the ground under her ({:.0} m above the pad), nose {:+.1} deg, sight on the pad within {:.2} mil; the hold: moved at most {:.3} m and {:.3} m/s in a frame\n",
            self.weapon.name(),
            self.range,
            self.setting,
            slant,
            self.target.x,
            self.target.y,
            self.target.z,
            self.bearing,
            self.agl,
            self.at.y - self.target.y,
            self.pitch.to_degrees(),
            self.solve_mil,
            self.drift,
            self.creep
        );
        if self.hits.is_empty() {
            s.push_str("range: no impact yet\n");
            return s;
        }
        // the target's frame seen from her: along the line of sight on the ground (long +), across it (right +)
        let fwd = Vector3::new(self.target.x - self.at.x, 0.0, self.target.z - self.at.z).normalize();
        let right = Vector3::new(-fwd.z, 0.0, fwd.x);
        let ball: Ball = self.weapon.ball();
        let spec = rounds::spec(ball);
        let (mut sl, mut sc, mut st, mut sm, mut sv, mut sh) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let mut fly_t = 0.0;
        let mut fly_drop = 0.0;
        let mut fly_mv = 0.0;
        let mut miss_max: f64 = 0.0;
        let n = self.hits.len() as f64;
        for (k, i) in self.hits.iter().enumerate() {
            let d = i.p.sub(self.target);
            let (long, cross) = (d.dot(fwd), d.dot(right));
            let miss = Vector3::new(d.x, 0.0, d.z).length();
            // the impact as the eye sees it against the target (mil): up +, right +
            let to_t = self.target.sub(eye).normalize();
            let to_i = i.p.sub(eye).normalize();
            let (at, et) = az_el(to_t);
            let (ai, ei) = az_el(to_i);
            let (mv, mh) = ((ei - et) / ngc_air::hueysight::MIL, -wrap(ai - at) / ngc_air::hueysight::MIL);
            // rounds::fly from the muzzle along the round's own launch line, the platform's velocity apart, to the
            // target's distance along that line
            let dir = i.v0.normalize();
            let along = self.target.sub(i.from).dot(dir);
            let reference = rounds::fly(spec, dir, Vector3::default(), along);
            if let Some((t, p)) = reference {
                fly_t += t / n;
                fly_drop += -(p.y - p.dot(dir) * dir.y) / n;
                // where rounds::fly puts it at the target's distance, seen from the eye against the target
                let (_, ef) = az_el(i.from.add(p).sub(eye).normalize());
                fly_mv += (ef - et) / ngc_air::hueysight::MIL / n;
            }
            if k < 6 {
                s.push_str(&format!(
                    "range:   round {}: {:.2} s, {:.0} m/s at the impact, {} {:.1} m, {} {:.1} m ({:.1} m from the centre; seen {:+.1} mil up, {:+.1} mil right){}{}\n",
                    i.id,
                    i.t,
                    i.speed,
                    if long >= 0.0 { "long" } else { "short" },
                    long.abs(),
                    if cross >= 0.0 { "right" } else { "left" },
                    cross.abs(),
                    miss,
                    mv,
                    mh,
                    reference.map_or(String::new(), |(t, _)| format!("; rounds::fly to {along:.0} m: {t:.2} s")),
                    if i.wet { " (in the sea)" } else { "" }
                ));
            }
            (sl, sc, st, sm, sv, sh) =
                (sl + long / n, sc + cross / n, st + i.t / n, sm + miss / n, sv + mv / n, sh + mh / n);
            miss_max = miss_max.max(miss);
        }
        s.push_str(&format!(
            "range: {} impacts: mean {:.2} s (rounds::fly {:.2} s, drop below the launch line {:.1} m, {:+.1} mil up from the target seen from the eye), mean point {} {:.1} m, {} {:.1} m, seen {:+.1} mil up, {:+.1} mil right; mean miss {:.1} m, worst {:.1} m\n",
            self.hits.len(),
            st,
            fly_t,
            fly_drop,
            fly_mv,
            if sl >= 0.0 { "long" } else { "short" },
            sl.abs(),
            if sc >= 0.0 { "right" } else { "left" },
            sc.abs(),
            sv,
            sh,
            sm,
            miss_max
        ));
        s
    }
}

/// The line from `a` down to `b` (on the ground) stays above the surface: by `CLEAR` m, or by half its own height
/// above `b` where it comes down to the target (on flat ground it is always clear).
fn clear(a: Vector3, b: Vector3, surf: &mut dyn Surface) -> bool {
    let n = (a.distance_to(b) / 5.0).ceil().max(2.0) as usize;
    (1..n).all(|k| {
        let p = Vector3::lerp_vectors(a, b, k as f64 / n as f64);
        p.y - surf.floor(p.x, p.z) > CLEAR.min(0.5 * (p.y - b.y))
    })
}

// ---- the sight's line on real rounds (reticle.rs draws it)

/// The gun's harmony range (m): half the M60D's maximum effective range (FM 1-140 A-12, E-3).
pub const GUN_HARMONY: f64 = 550.0;
/// Where the game fires the door gun from, in her own frame (hueygame.rs: `p + aim * 5`).
pub const GUN_MUZZLE: [f64; 3] = [0.0, 0.0, -5.0];

/// The elevation drum's settings for the rockets (m): the XM60's card (the decal on its bracket) is entered at 500 m
/// steps from 500 to 3,500 m; the 250 m steps below 1,500 m are where the FFAR's line bends most (its motor burns
/// out at about 520 m).
pub const ROCKET_RANGES: [f64; 9] = [500.0, 750.0, 1000.0, 1250.0, 1500.0, 2000.0, 2500.0, 3000.0, 3500.0];
/// The drum's settings for the door gun (m), out to the M60D's 1,100 m.
pub const GUN_RANGES: [f64; 7] = [300.0, 400.0, 550.0, 700.0, 850.0, 1000.0, 1100.0];

/// The weapon the drum is set for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Drum {
    #[default]
    Rockets,
    Gun,
}

impl Drum {
    pub fn label(self) -> &'static str {
        match self {
            Drum::Rockets => "ROCKETS",
            Drum::Gun => "GUN",
        }
    }
    /// The range it is harmonised at until the pilot turns the drum.
    pub fn harmony(self) -> f64 {
        match self {
            Drum::Rockets => ngc_air::hueysight::REAL_HARMONY_RANGE,
            Drum::Gun => GUN_HARMONY,
        }
    }
    /// The drum's settings.
    pub fn ranges(self) -> &'static [f64] {
        match self {
            Drum::Rockets => &ROCKET_RANGES,
            Drum::Gun => &GUN_RANGES,
        }
    }
    /// The setting nearest `r` (the pilot's estimate of the range).
    pub fn nearest(self, r: f64) -> f64 {
        self.ranges().iter().copied().min_by(|a, b| (a - r).abs().total_cmp(&(b - r).abs())).unwrap_or(self.harmony())
    }
    /// One setting longer (`+1`) or shorter (`-1`) than `r`, kept at the drum's ends.
    pub fn step(self, r: f64, dir: i32) -> f64 {
        let rs = self.ranges();
        let k = rs.iter().position(|&x| x == self.nearest(r)).unwrap_or(0) as i32;
        rs[(k + dir).clamp(0, rs.len() as i32 - 1) as usize]
    }
}

/// The design eye (hueycockpit.js `HUEY_EYE`).
pub fn eye() -> Vector3 {
    Vector3::new(HUEY_EYE[0], HUEY_EYE[1], HUEY_EYE[2])
}

/// The sight line (her frame: x right, y up, -z forward) for the drum set to `range` on real rounds: from the eye
/// through the weapon's point of impact at that range fired in a hover (the rockets: from the pods' line,
/// `SIGHT_HARMONY.launch`, as `ngc_air::hueysight::sight_line_for` does at its 1,500 m, which this returns there
/// exactly; the gun: from [`GUN_MUZZLE`]).
pub fn bore_at(drum: Drum, range: f64) -> Vector3 {
    let eye = eye();
    let (ball, m) = match drum {
        Drum::Rockets if range == ngc_air::hueysight::REAL_HARMONY_RANGE => {
            return ngc_air::hueysight::sight_line_for(eye, Scale::Real);
        }
        Drum::Rockets => (Ball::Ffar, ngc_air::hueysight::SIGHT_HARMONY.launch),
        Drum::Gun => (Ball::M80, GUN_MUZZLE),
    };
    let s = rounds::spec(ball);
    let (_, at) =
        rounds::fly(s, Vector3::new(0.0, 0.0, -1.0), Vector3::default(), range).expect("the round reaches the setting");
    Vector3::new(m[0] + at.x - eye.x, m[1] + at.y - eye.y, m[2] + at.z - eye.z).normalize()
}

/// The sight line's depression below her axis (mil), for the report and the message.
pub fn depression_mil_at(drum: Drum, range: f64) -> f64 {
    let b = bore_at(drum, range);
    (-b.y).atan2(-b.z) / ngc_air::hueysight::MIL
}
