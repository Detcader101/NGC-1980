//! Real scale for the rounds (findings/native-scale.md; SWEEP.md section 0, item X1): **a named native option
//! beside the exact port**, not a port. [`Scale::Source`] (the default) is what the JS computes: every round flies
//! its arcade speed, lifetime and per-kind gravity (war.js `updateProj`) and nothing here is read. [`Scale::Real`]
//! flies every round the aircraft and the war's guns fire on its published muzzle velocity, drag and standard
//! gravity, so that the whole fight runs on the same physics as the infantry's ballistics (`ngc_infantry::
//! ballistics`: its G7 / G1 drag tables, its standard atmosphere and its `G0` are called here, not copied).
//!
//! What sits beside this, and is not this: the flight models' real air (`huey::Air`, `airframe::AfTune`). This
//! module does not touch an aircraft's atmosphere; it uses the sea-level standard atmosphere for the rounds (the
//! theatre is below 1,000 m: the density there is within 10 % of sea level).
//!
//! Every figure carries its source (the keys of findings/native-scale.md, "Sources read"). Where a weapon has no open
//! figure (the AIM-9's speed is classified) or is fictional (the RUNAWAY's pulses, beams and rails), it has no
//! [`Ball`]: the war keeps its source rules for it under `Scale::Real` too.

use ngc_core::jsmath::hypot3;
use ngc_core::three::Vector3;
use ngc_infantry::ballistics as ib;
use std::sync::LazyLock;

/// Standard gravity (the infantry ballistics' `G0`).
pub const G0: f64 = ib::G0;

/// The profile a war and its craft are built with, chosen once when they are built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Scale {
    /// What the JS computes (the exact port; every golden is on it).
    #[default]
    Source,
    /// Real muzzle velocities, drag, gravity and reach (a native departure).
    Real,
}

impl Scale {
    pub fn real(self) -> bool {
        self == Scale::Real
    }
}

/// A round with real ballistics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ball {
    /// 7.62 mm M80 ball / M62 tracer from the M60D door gun (the UH-1H's).
    M80,
    /// .50 cal M33 ball from the M2 (the CH-46's door guns).
    M33,
    /// 5.56 mm M193 ball from the M16A1 (the TASK FORCE's squads).
    M193,
    /// The RUNAWAY's seized rifle round (a game figure: units/runaway/hit.js `AMMO.xm7`).
    Xm7,
    /// 20 mm M56 HEI from the M61A1 (the jets' guns, the M163 VADS).
    M56,
    /// 2.75 in FFAR, Mk 40 Mod 3 motor with the M151 10 lb HE warhead (the UH-1H's M158 pods).
    Ffar,
    /// Mk 82 500 lb general-purpose bomb (the Hornet's; the UH-1H's game bombs).
    Mk82,
}

/// How a round loses speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drag {
    /// No drag (no open figure: the Mk 82).
    Vacuum,
    /// The standard G7 projectile with this ballistic coefficient (lb/in^2), on the infantry's G7 table.
    G7(f64),
    /// A constant drag constant: a = -k |v| v at sea level (1/m).
    K(f64),
}

/// A rocket motor: the launcher exit speed, the burn time and the thrust's acceleration along the flight path
/// (its mean over the burn), and `ramp`: (sim5) how the thrust moves over the burn, `accel * (1 + ramp * (2 t / burn
/// - 1))` (0: constant; positive: rising, the thrust at burnout `1 + ramp` times the mean).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motor {
    pub exit: f64,
    pub burn: f64,
    pub accel: f64,
    pub ramp: f64,
}

/// One row of the real table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundSpec {
    pub ball: Ball,
    pub name: &'static str,
    /// Muzzle velocity (m/s; for a rocket: the speed at burnout).
    pub mv: f64,
    pub drag: Drag,
    pub motor: Option<Motor>,
    /// Maximum range (m): the path a round flies before the war drops it ([`life`]).
    pub max_range: f64,
    /// Maximum effective range (m; 0: none published).
    pub effective: f64,
    /// Tracer burnout (m along the path; None: none read).
    pub tracer: Option<f64>,
    /// The figures' sources.
    pub source: &'static str,
}

/// The real table. The drag of the rounds the infantry already flies is the infantry's (`ngc_infantry::
/// ballistics::round("M80")` etc.); the others are fitted here to one published figure each (the tests below hold
/// each fit to its figure).
pub const REAL: &[RoundSpec] = &[
    RoundSpec {
        ball: Ball::M80,
        name: "7.62 mm M80 / M62 (M60D)",
        mv: 838.2,           // 2,750 ft/s
        drag: Drag::G7(0.2), // the infantry's M80
        motor: None,
        max_range: 3725.0,
        effective: 1100.0,
        tracer: Some(900.0),
        source: "TM 43-0001-27 (M80, M62: 2,750 ft/s); FM 1-140 A-12 (max effective 1,100 m); FM 23-67 1-3 (max range 3,725 m, tracer burnout 900 m)",
    },
    RoundSpec {
        ball: Ball::M33,
        name: ".50 cal M33 (M2)",
        mv: 887.0, // 2,910 ft/s
        drag: Drag::G7(M33_BC),
        motor: None,
        max_range: 6764.0,
        effective: 1830.0,
        tracer: None,
        source: "TM 43-0001-27 (M33: 2,910 ft/s); FM 23-65 general data (max range 6,764 m, max effective 1,830 m); G7 fitted to the max range",
    },
    RoundSpec {
        ball: Ball::M193,
        name: "5.56 mm M193 (M16A1)",
        mv: 990.6,            // 3,250 ft/s
        drag: Drag::G7(0.12), // the infantry's M193
        motor: None,
        max_range: 2653.0,
        effective: 460.0,
        tracer: None,
        source: "TM 43-0001-27 (M193: 3,250 ft/s); the infantry's M193 (G7 0.12); range figures: the infantry's (FM 23-9 not read)",
    },
    RoundSpec {
        ball: Ball::Xm7,
        name: "seized rifle (RUNAWAY, game figure)",
        mv: 900.0,
        drag: Drag::G7(0.2),
        motor: None,
        max_range: 3725.0,
        effective: 600.0,
        tracer: None,
        source: "units/runaway/hit.js AMMO.xm7 (900 m/s, a game figure); drag and ranges as the M80 (no real weapon)",
    },
    RoundSpec {
        ball: Ball::M56,
        name: "20 mm M56 HEI (M61A1)",
        mv: 1030.2, // 3,380 ft/s
        drag: Drag::G7(M33_BC),
        motor: None,
        max_range: 4500.0, // (the VADS's indirect fire range, FM 44-1-2: the round's life; its ballistic maximum not read)
        effective: 1200.0,
        tracer: None,
        source: "TM 43-0001-27 (M56: 3,380 ft/s); drag: no open figure read, flown on the M33's fitted G7 (the same sectional density within a few per cent: 100 g on 20 mm, 43 g on 12.7 mm; an estimate); FM 44-1-2 (1984) Vulcan (max effective 1,200 m air defence, 4,500 m indirect)",
    },
    RoundSpec {
        ball: Ball::Ffar,
        name: "2.75 in FFAR Mk 40 Mod 3 / M151",
        mv: 599.0, // at burnout
        drag: Drag::K(FFAR_K),
        motor: Some(Motor { exit: 34.1, burn: 1.62, accel: FFAR_ACCEL, ramp: FFAR_RAMP }),
        max_range: 8080.0,
        effective: 3000.0,
        tracer: None,
        source: "TM 43-0001-30 (1981) Mk 40 Mod 3: exit 112 ft/s, burn 1.55-1.69 s, burnout 1,965 ft/s at 445 m, max range 8,080 m at 43 deg QE (the thrust, its ramp and the drag fitted to the burnout speed, the burnout distance and the max range); FM 1-140 H-3 (max effective 3,000 m)",
    },
    RoundSpec {
        ball: Ball::Mk82,
        name: "Mk 82 GP bomb",
        mv: 0.0,
        drag: Drag::Vacuum,
        motor: None,
        max_range: 20000.0,
        effective: 0.0,
        tracer: None,
        source: "standard gravity; no open drag figure read (vacuum, as the JS's CCIP)",
    },
];

/// (scale1, goal 4) The seekers' and radars' reach: the source value each weapon reads today and the real figure
/// where an open source gives one. **Data only: not read by the weapons yet** (findings/native-scale.md, 4.): the
/// missiles still fly gameproj.js's `AAM` (340 m/s at most), and the radars that would cue them (AWG-9, APG-65) have
/// no figure read, so an envelope opened to the real reach would put up a SHOOT cue for a missile that cannot get
/// there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub what: &'static str,
    /// What the port reads (m).
    pub source_m: f64,
    /// The published reach (m), None: not read.
    pub real_m: Option<f64>,
    /// The published speed (m/s), None: not read or not a number.
    pub speed: Option<f64>,
    pub source: &'static str,
    /// (sim5) The motor as the sources name it ("": a gun or a radar); its times and thrust where read.
    pub motor: &'static str,
}

pub const REACH: &[Reach] = &[
    Reach {
        what: "AIM-54 Phoenix (tomcatplay.js RNG.PH)",
        source_m: 3600.0,
        real_m: Some(184_000.0),
        speed: Some(1341.0),
        source: "US Navy Fact File, AIM-54 (1999): range in excess of 100 nm (184 km), speed in excess of 3,000 mph",
        motor: "solid-propellant rocket motor built by Hercules (US Navy Fact File, 1999); burn time and thrust not read",
    },
    Reach {
        what: "AIM-9 Sidewinder (tomcatplay.js RNG.SW, jetplay.js lock 1,150 m)",
        source_m: 1100.0,
        real_m: Some(16_000.0),
        speed: None,
        source: "US Navy Fact File, AIM-9 (1999): range 10+ miles (16 km), speed supersonic; (2009): speed and range classified",
        motor: "Mk 36 Mod 11, single-stage solid propellant (US Navy Fact File, 1999; USAF fact sheet, 2003); burn time and thrust not read",
    },
    Reach {
        what: "AIM-7 Sparrow (tomcatplay.js RNG.SP)",
        source_m: 1700.0,
        real_m: None,
        speed: None,
        source: "USAF fact sheet AIM-7 (2003): thrust, speed and range classified",
        motor: "Hercules Mk 58 solid-propellant rocket motor (USAF fact sheet, 2003); thrust classified",
    },
    Reach {
        what: "AN/AWG-9 (tomcatplay.js RADAR_R)",
        source_m: 4000.0,
        real_m: None,
        speed: None,
        source: "not read: the US Navy F-14 fact files (1997, 1999) name the radars (AWG-9; the F-14D's APG-71) and no range; no open figure found",
        motor: "",
    },
    Reach {
        what: "AN/APG-65 (jetplay.js radar)",
        source_m: 2000.0,
        real_m: None,
        speed: None,
        source: "not read: the US Navy F/A-18 fact files (1997, 2000) name no radar range",
        motor: "",
    },
    Reach {
        what: "S-75 / SA-2 (tune.js DEF.sa2 msl.range)",
        source_m: 2400.0,
        real_m: Some(40_000.0),
        speed: None,
        source: "FM 44-1-2 (1978) ch. 16: slant range approximately 40 km, maximum altitude about 27,000 m (table 16-2: 45 km); FM 44-1-2 (1984): 50 to 70 km, 28,000 to 40,000 m; FM 100-2-3 (1991): 35-50 km, to 28,000 m; speed not read",
        motor: "two stages, a solid fuel booster and a liquid fuel rocket sustainer (FM 44-1-2, 1978 and 1984); burn times not read",
    },
    Reach {
        what: "MIM-23B Improved HAWK (sam_hawk.js HAWK.SPEED 1,500 m/s for TIMEOUT 16 s: the SR-71 base's)",
        source_m: 24000.0,
        real_m: None,
        speed: None,
        source: "FM 44-1-2 (1984) ch. 2: speed supersonic, guidance semiactive homing; range not given",
        motor: "dual-phase solid propellant (FM 44-1-2, 1984); the phases' times not read",
    },
    Reach {
        what: "ZSU-23-4 SHILKA (tune.js shilka gun.range; 140 m/s rounds)",
        source_m: 150.0,
        real_m: Some(2_500.0),
        speed: None,
        source: "FM 100-2-3 (1991): effective AA range 2,500 m, 800-1,000 rounds per minute a barrel; FM 44-1-2 (1978) table 16-1: 4 x 23 mm, 4,000 rpm, 3,000 m radar / 2,500 m optical; muzzle velocity not read (FM 100-2-3's data table is lost in the OCR)",
        motor: "",
    },
    Reach {
        what: "MK 15 Phalanx CIWS (tune.js ciws gun.range; 170 m/s rounds)",
        source_m: 95.0,
        real_m: None,
        speed: None,
        source: "US Navy Fact File, Phalanx (1999, 2011): range classified, M61A1, 3,000 rounds a minute (4,500 from 1988), 20 mm APDS; muzzle velocity not given",
        motor: "",
    },
];

/// The M33's G7 coefficient, fitted to FM 23-65's maximum range (6,764 m) on the infantry's G7 table.
pub const M33_BC: f64 = 0.4350;
/// The FFAR's mean thrust acceleration (m/s^2) over the burn, fitted to the burnout speed (599 m/s). (sim5: 369.63
/// with the ramp; scale1's constant thrust: 374.18.)
pub const FFAR_ACCEL: f64 = 369.63;
/// The FFAR's drag constant (1/m), fitted to the maximum range at 43 deg (8,080 m). (scale1: 0.000_195_246.)
pub const FFAR_K: f64 = 0.000_194_888_3;
/// (sim5) The FFAR's thrust ramp ([`Motor::ramp`]), fitted to the burnout distance (TM 43-0001-30: 445 m; scale1's
/// constant thrust put it at 527 m): the thrust rises over the burn from 0.49 to 1.51 times its mean. Not a
/// published thrust curve (none was read): the one shape that meets all three of the sheet's figures (the burnout
/// speed, the burnout distance, the range). A front-loaded thrust (the brief's guess) would lengthen the burnout
/// distance, not shorten it: with the exit and burnout speeds fixed, a faster early climb raises the speed at every
/// moment of the burn.
pub const FFAR_RAMP: f64 = 0.5075;

/// The row of a ball.
pub fn spec(b: Ball) -> &'static RoundSpec {
    REAL.iter().find(|s| s.ball == b).unwrap()
}

/// The sea-level standard atmosphere the rounds fly in (`ngc_infantry::ballistics::std_atmos`).
static ATM: LazyLock<ib::Atmosphere> = LazyLock::new(ib::std_atmos);

/// The largest integration step (s): 1/120 (a 60 Hz frame in two).
pub const MAX_H: f64 = 1.0 / 120.0;

fn accel(s: &RoundSpec, v: Vector3, t: f64) -> Vector3 {
    let at = &*ATM;
    let sp = hypot3(v.x, v.y, v.z);
    let k = match s.drag {
        Drag::Vacuum => 0.0,
        // the infantry's accel(): k_g * rho * v * cd(M), k_g = pi / (8 * bc_si)
        Drag::G7(bc) => {
            std::f64::consts::PI / (8.0 * bc * ib::KGM2_PER_LBIN2) * at.rho * sp * ib::cd_std("G7", sp / at.c)
        }
        Drag::K(k) => k * at.rho / 1.225 * sp,
    };
    let mut a = Vector3::new(-k * v.x, -k * v.y - at.g, -k * v.z);
    if let Some(m) = s.motor
        && t < m.burn
        && sp > 0.0
    {
        a = a.add_scaled_vector(v, m.accel * (1.0 + m.ramp * (2.0 * t / m.burn - 1.0)) / sp);
    }
    a
}

/// One step of a round in flight: `p`, `v` and its age `t` (s since it left the muzzle) after `dt`, on Heun's
/// method in steps of at most [`MAX_H`] (the infantry's integrator).
pub fn step(s: &RoundSpec, p: &mut Vector3, v: &mut Vector3, t: &mut f64, dt: f64) {
    let n = (dt / MAX_H).ceil().max(1.0);
    let h = dt / n;
    for _ in 0..n as usize {
        let a1 = accel(s, *v, *t);
        let e = v.add_scaled_vector(a1, h);
        let a2 = accel(s, e, *t + h);
        let nv = v.add_scaled_vector(a1.add(a2), 0.5 * h);
        *p = p.add_scaled_vector(v.add(nv), 0.5 * h);
        *v = nv;
        *t += h;
    }
}

/// The velocity a round leaves with, fired along the unit `dir` from a platform moving at `vel`: the muzzle
/// velocity (a rocket: the launcher's exit speed) plus the whole platform velocity.
pub fn launch(s: &RoundSpec, dir: Vector3, vel: Vector3) -> Vector3 {
    dir.multiply_scalar(s.motor.map_or(s.mv, |m| m.exit)).add(vel)
}

/// The time a round fired flat takes to fly a path of `dist` m (None: it never does).
pub fn time_to_path(s: &RoundSpec, dist: f64) -> Option<f64> {
    let mut p = Vector3::default();
    let mut v = launch(s, Vector3::new(1.0, 0.0, 0.0), Vector3::default());
    let mut t = 0.0;
    let mut path = 0.0;
    let dt = 1.0 / 120.0;
    while t < 120.0 {
        let p0 = p;
        step(s, &mut p, &mut v, &mut t, dt);
        let l = p.distance_to(p0);
        if path + l >= dist {
            return Some(t - dt + dt * (dist - path) / l.max(1e-9));
        }
        path += l;
        if hypot3(v.x, v.y, v.z) < 1.0 {
            return None;
        }
    }
    None
}

/// The lifetime that gives a round its maximum range of path (the war drops it then); a bomb: two minutes.
pub fn life(b: Ball) -> f64 {
    static LIFE: LazyLock<Vec<(Ball, f64)>> = LazyLock::new(|| {
        REAL.iter()
            .map(|s| (s.ball, if s.ball == Ball::Mk82 { 120.0 } else { time_to_path(s, s.max_range).unwrap_or(60.0) }))
            .collect()
    });
    LIFE.iter().find(|l| l.0 == b).unwrap().1
}

/// (sim5) A belt's mix: one tracer in every `n` rounds (None: no mix read: a program draws every round, as the
/// source game draws every round as a tracer).
/// - 7.62 mm (the M60D): four ball to one tracer, FM 3-22.68 (2003) ch. 1: "When tracer rounds are fired, they are
///   mixed with ball ammunition in a ratio of four ball rounds to one tracer round".
/// - .50 cal (the M2): four to one as well, the usual linked combat mix; **not read**: FM 23-65 (2002) names the M17
///   tracer and the M33 ball but gives no mix (the brief's figure).
/// - 20 mm M56 (the M61A1): **unknown** (the jets' and the VADS's loads are not in any manual read; TM 43-0001-27's
///   20 mm links are 3 M599 HEI-T to 2 M601 API-T, a training mix of other rounds).
/// - The rifles, the rockets, the bombs: None.
pub fn tracer_every(b: Ball) -> Option<u64> {
    match b {
        Ball::M80 | Ball::M33 => Some(5),
        _ => None,
    }
}

/// (sim5) Whether round `n` of a belt of `b` is a tracer ([`tracer_every`]; true where no mix is read). The war's
/// rounds are numbered by their `Proj::id`, one count for every gun: the mix holds over a fight, not round for round
/// on one gun.
pub fn is_tracer(b: Ball, n: u64) -> bool {
    tracer_every(b).is_none_or(|k| n.is_multiple_of(k))
}

/// The time from the muzzle to tracer burnout (None: no tracer figure).
pub fn tracer_time(b: Ball) -> Option<f64> {
    let s = spec(b);
    s.tracer.and_then(|r| time_to_path(s, r))
}

/// A round fired along `dir` (unit) from a platform at `vel`, flown until its path's projection on `dir` reaches
/// `dist`: the time of flight and where it is then (relative to the muzzle). None when it falls short.
pub fn fly(s: &RoundSpec, dir: Vector3, vel: Vector3, dist: f64) -> Option<(f64, Vector3)> {
    let mut p = Vector3::default();
    let mut v = launch(s, dir, vel);
    let mut t = 0.0;
    let dt = 1.0 / 120.0;
    let tmax = 90.0;
    while t < tmax {
        let p0 = p;
        let d0 = p0.dot(dir);
        step(s, &mut p, &mut v, &mut t, dt);
        let d1 = p.dot(dir);
        if d1 >= dist {
            let k = (dist - d0) / (d1 - d0).max(1e-12);
            return Some((t - dt + dt * k, Vector3::lerp_vectors(p0, p, k)));
        }
        if d1 <= d0 {
            return None; // it stopped closing along the line
        }
    }
    None
}

/// The fire-control solution: the unit direction to fire along from `from` (a platform moving at `vel`) to meet a
/// target at `tp` moving at `tv` (constant velocity), with the drop and the round's slowing in it, and the time of
/// flight. Three corrections of the aim point (each the miss of the last); None when the round cannot reach.
pub fn aim(s: &RoundSpec, from: Vector3, vel: Vector3, tp: Vector3, tv: Vector3) -> Option<(Vector3, f64)> {
    let mut t = from.distance_to(tp) / s.mv.max(1.0);
    let mut aimp = tp.add_scaled_vector(tv, t);
    let mut dir = aimp.sub(from).normalize();
    for _ in 0..4 {
        let meet = tp.add_scaled_vector(tv, t);
        dir = aimp.sub(from).normalize();
        let along = meet.sub(from).dot(dir);
        let (tt, at) = fly(s, dir, vel, along)?;
        t = tt;
        let meet = tp.add_scaled_vector(tv, t);
        let miss = from.add(at).sub(meet);
        aimp = aimp.sub(miss);
    }
    Some((dir, t))
}

/// The point a round fired now along `dir` from `p0` (platform velocity `vel`) passes at range `r` (its path's
/// projection on `dir`): the gun pipper's and the rocket sight's question. None when it falls short.
pub fn impact_at(s: &RoundSpec, p0: Vector3, dir: Vector3, vel: Vector3, r: f64) -> Option<(Vector3, f64)> {
    fly(s, dir, vel, r).map(|(t, at)| (p0.add(at), t))
}

/// Where a round (a bomb) released at `p0` with velocity `v0` meets the ground (`ground(x, z)`), flown in 40 ms
/// steps for up to 60 s (the JS's CCIP walk, on the round's own physics).
pub fn ccip(s: &RoundSpec, p0: Vector3, v0: Vector3, ground: &dyn Fn(f64, f64) -> f64) -> Option<Vector3> {
    let mut p = p0;
    let mut v = v0;
    let mut t = 0.0;
    for _ in 0..1500 {
        let pp = p;
        step(s, &mut p, &mut v, &mut t, 0.04);
        let g = ground(p.x, p.z);
        if p.y <= g {
            let g0 = ground(pp.x, pp.z);
            let k = ((pp.y - g0) / ((pp.y - g0) - (p.y - g)).max(1e-9)).clamp(0.0, 1.0);
            return Some(Vector3::lerp_vectors(pp, p, k));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Range along the ground (y = 0 at the muzzle) of a shot at `elev` (rad).
    fn ground_range(s: &RoundSpec, elev: f64) -> f64 {
        let mut p = Vector3::default();
        let mut v = launch(s, Vector3::new(elev.cos(), elev.sin(), 0.0), Vector3::default());
        let mut t = 0.0;
        loop {
            let p0 = p;
            step(s, &mut p, &mut v, &mut t, 0.01);
            if p.y < 0.0 && t > 0.05 {
                return p0.x + (p.x - p0.x) * p0.y / (p0.y - p.y);
            }
        }
    }
    fn max_range(s: &RoundSpec) -> (f64, f64) {
        let mut best = (0.0, 0.0);
        let mut a = 0.05_f64;
        while a < 0.95 {
            let r = ground_range(s, a);
            if r > best.0 {
                best = (r, a);
            }
            a += 0.01;
        }
        best
    }
    /// The superelevation (mil) that puts a flat shot on a target at `r` m.
    fn drop_mil(s: &RoundSpec, r: f64) -> f64 {
        let (_, at) = fly(s, Vector3::new(1.0, 0.0, 0.0), Vector3::default(), r).unwrap();
        -at.y / r * 1000.0
    }

    #[test]
    fn the_belts_mix_four_ball_to_one_tracer() {
        // (sim5) FM 3-22.68: four ball to one tracer; no mix read for the 20 mm: every round drawn
        assert_eq!((0..100).filter(|&n| is_tracer(Ball::M80, n)).count(), 20);
        assert_eq!((0..100).filter(|&n| is_tracer(Ball::M33, n)).count(), 20);
        assert!((0..100).all(|n| is_tracer(Ball::M56, n)));
    }

    #[test]
    fn the_fits_hold_their_figures() {
        // M33: FM 23-65's maximum range
        let (r, _) = max_range(spec(Ball::M33));
        assert!((r - 6764.0).abs() < 70.0, "M33 max range {r}");
        // FFAR: TM 43-0001-30's burnout speed and maximum range at 43 deg QE
        let s = spec(Ball::Ffar);
        let mut p = Vector3::default();
        let mut v = launch(s, Vector3::new(1.0, 0.0, 0.0), Vector3::default());
        let mut t = 0.0;
        step(s, &mut p, &mut v, &mut t, s.motor.unwrap().burn);
        let vb = hypot3(v.x, v.y, v.z);
        assert!((vb - 599.0).abs() < 6.0, "FFAR burnout {vb}");
        // (sim5) and the burnout distance (TM 43-0001-30: 445 m)
        assert!((p.x - 445.0).abs() < 4.0, "FFAR burnout at {} m", p.x);
        let r = ground_range(s, 43f64.to_radians());
        assert!((r - 8080.0).abs() < 80.0, "FFAR range at 43 deg {r}");
    }

    #[test]
    fn the_infantry_rounds_check_against_their_manuals() {
        // TC 1-4 table 2-1 gives 7.05 mil at 1,000 m for the 7.62 mm: within 2 % of the drop in VACUUM (6.95 mil), so
        // it is not the drop of a round with drag (findings: the table is a sight correction, not used as a figure);
        // the drop with drag is about twice that
        let d = drop_mil(spec(Ball::M80), 1000.0);
        assert!(d > 7.05 && d < 25.0, "M80 drop {d}");
        // FM 23-67: max range 3,725 m (within 10 %: the infantry's coefficient, not fitted here)
        let (r, _) = max_range(spec(Ball::M80));
        println!("M80: drop at 1,000 m {d:.2} mil, max range {r:.0} m");
        assert!((r - 3725.0).abs() < 0.15 * 3725.0, "M80 max range {r}");
        // the same flight as the infantry's own trajectory() for the M80 to 800 m (time of flight)
        let ir = ib::round("M80");
        let tr = ib::trajectory(
            ir,
            &ib::TrajectoryOptions { mv: Some(838.2), x_max: 800.0, every: 800.0, ..Default::default() },
        );
        let mine = fly(spec(Ball::M80), Vector3::new(1.0, 0.0, 0.0), Vector3::default(), 800.0).unwrap().0;
        assert!((tr.last().unwrap().t - mine).abs() < 0.01, "tof {} vs {}", tr.last().unwrap().t, mine);
    }

    #[test]
    fn aim_meets_a_crossing_target() {
        let s = spec(Ball::M33);
        let from = Vector3::new(0.0, 100.0, 0.0);
        let tp = Vector3::new(800.0, 60.0, 0.0);
        let tv = Vector3::new(0.0, 0.0, 40.0);
        let (dir, t) = aim(s, from, Vector3::default(), tp, tv).unwrap();
        let (_, at) = fly(s, dir, Vector3::default(), tp.add_scaled_vector(tv, t).sub(from).dot(dir)).unwrap();
        let miss = from.add(at).distance_to(tp.add_scaled_vector(tv, t));
        assert!(miss < 0.5, "miss {miss}");
    }
}

#[cfg(test)]
mod fit {
    use super::*;
    fn with(b: Ball, drag: Drag, accel: Option<f64>) -> RoundSpec {
        let mut s = *spec(b);
        s.drag = drag;
        if let (Some(a), Some(m)) = (accel, s.motor.as_mut()) {
            m.accel = a;
        }
        s
    }
    fn gr(s: &RoundSpec, elev: f64) -> f64 {
        let mut p = Vector3::default();
        let mut v = launch(s, Vector3::new(elev.cos(), elev.sin(), 0.0), Vector3::default());
        let mut t = 0.0;
        loop {
            let p0 = p;
            step(s, &mut p, &mut v, &mut t, 0.01);
            if p.y < 0.0 && t > 0.05 {
                return p0.x + (p.x - p0.x) * p0.y / (p0.y - p.y);
            }
        }
    }
    fn mr(s: &RoundSpec) -> f64 {
        let mut best = 0.0;
        let mut a = 0.05_f64;
        while a < 0.95 {
            best = f64::max(best, gr(s, a));
            a += 0.01;
        }
        best
    }
    fn bis(mut lo: f64, mut hi: f64, f: &dyn Fn(f64) -> f64) -> f64 {
        // f increasing in x; find f(x) = 0
        for _ in 0..50 {
            let m = 0.5 * (lo + hi);
            if f(m) > 0.0 { hi = m } else { lo = m }
        }
        0.5 * (lo + hi)
    }
    #[test]
    #[ignore]
    fn print_fits() {
        let m33 = bis(0.1, 1.0, &|bc| mr(&with(Ball::M33, Drag::G7(bc), None)) - 6764.0);
        println!("M33_BC {m33:.4}");
        let burn = spec(Ball::Ffar).motor.unwrap().burn;
        // (sim5) three figures, three parameters: for a ramp, the thrust that gives the burnout speed and the drag that
        // gives the range (each fitted against the other till they settle); then the ramp that gives the burnout
        // distance (TM 43-0001-30: 445 m)
        let ffar = |k: f64, a: f64, ramp: f64| {
            let mut s = with(Ball::Ffar, Drag::K(k), Some(a));
            s.motor.as_mut().unwrap().ramp = ramp;
            s
        };
        let burnout = |s: &RoundSpec| {
            let mut p = Vector3::default();
            let mut v = launch(s, Vector3::new(1.0, 0.0, 0.0), Vector3::default());
            let mut t = 0.0;
            step(s, &mut p, &mut v, &mut t, burn);
            (p.x, hypot3(v.x, v.y, v.z))
        };
        let fit = |ramp: f64| {
            let (mut k, mut a) = (FFAR_K, FFAR_ACCEL);
            for _ in 0..4 {
                a = bis(100.0, 800.0, &|a| burnout(&ffar(k, a, ramp)).1 - 599.0);
                k = bis(1e-5, 1e-3, &|k| 8080.0 - gr(&ffar(k, a, ramp), 43f64.to_radians()));
            }
            (k, a)
        };
        let ramp = bis(-0.99, 0.99, &|r| {
            let (k, a) = fit(r);
            445.0 - burnout(&ffar(k, a, r)).0
        });
        let (k, a) = fit(ramp);
        let s = ffar(k, a, ramp);
        let (d, vb) = burnout(&s);
        println!(
            "FFAR_K {k:.6e} FFAR_ACCEL {a:.2} FFAR_RAMP {ramp:.4}: burnout {vb:.1} m/s at {d:.1} m (TM: 599 at 445 m), \
             range at 43 deg {:.0} (TM: 8,080), max range {:.0}",
            gr(&s, 43f64.to_radians()),
            mr(&s)
        );
    }
}

/// A native unit's armament as data (dyn1, findings/native-dyn.md): what each mount fires on [`Scale::Real`], how
/// fast, how much, from where (the model frame of the unit's `ngc-models-*` crate: x right, y up, z aft). On
/// [`Scale::Source`] a native unit has no arcade twin: the war gives her the rules of the craft she stands in for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mount {
    pub name: &'static str,
    pub ball: Ball,
    /// rounds a minute (None: fired singly or by ripple)
    pub rate: Option<f64>,
    /// rounds carried
    pub load: u32,
    pub at: [f64; 3],
    /// traverse (deg, + right) and elevation (deg, + up) limits; None: fixed
    pub az: Option<[f64; 2]>,
    pub el: Option<[f64; 2]>,
    pub source: &'static str,
}

/// The AH-1T's armament as she flew in 1980 (ngc_models_air::ah1tmodel::stations(): the M197 in the M97 turret, two
/// LAU-61/A inboard, two LAU-68/A outboard). The M197 fires the M50-series 20 mm the M61A1 fires: [`Ball::M56`] (its
/// muzzle velocity from the M61A1's table: the M197's own not read). The launchers fire [`Ball::Ffar`].
pub const AH1T_ARMAMENT: &[Mount] = &[
    Mount {
        name: "M197 20 mm three-barrel gun, M97 turret",
        ball: Ball::M56,
        rate: Some(650.0),
        load: 750,
        at: [0.0, -1.066, -5.17],
        az: Some([-110.0, 110.0]),
        el: Some([-50.0, 20.0]),
        source: "NAVAIR 01-H1AAB-1 sec. VIII: 'approximately 650 rounds per minute', 750 rounds, 110 deg either side, 50 deg below zero elevation, bursts limited to 16 + 4 rounds at the first detent, a 450-round burst then 6 minutes' cooling; the upward limit (20 deg) not read (est.)",
    },
    Mount {
        name: "LAU-61/A 19-tube 2.75 in launcher, left inboard",
        ball: Ball::Ffar,
        rate: None,
        load: 19,
        at: [-0.86, -0.511, -0.18],
        az: None,
        el: None,
        source: "NAVAIR 01-H1AAB-1 sec. VIII (LAU-61/A: 19 tubes, 440 lb loaded, 83.0 in long); station from ah1tmodel::stations()",
    },
    Mount {
        name: "LAU-61/A 19-tube 2.75 in launcher, right inboard",
        ball: Ball::Ffar,
        rate: None,
        load: 19,
        at: [0.86, -0.511, -0.18],
        az: None,
        el: None,
        source: "as the left",
    },
    Mount {
        name: "LAU-68/A 7-tube 2.75 in launcher, left outboard",
        ball: Ball::Ffar,
        rate: None,
        load: 7,
        at: [-1.33, -0.511, -0.18],
        az: None,
        el: None,
        source: "NAVAIR 01-H1AAB-1 sec. VIII (LAU-68/A: 7 tubes, 218 lb loaded, 10 in diameter); station from ah1tmodel::stations()",
    },
    Mount {
        name: "LAU-68/A 7-tube 2.75 in launcher, right outboard",
        ball: Ball::Ffar,
        rate: None,
        load: 7,
        at: [1.33, -0.511, -0.18],
        az: None,
        el: None,
        source: "as the left",
    },
];
