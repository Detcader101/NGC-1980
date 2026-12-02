//! PBR Mk II river patrol boat: **a native unit with no JS source** (dyn1; findings/native-dyn.md). Validated by
//! `cargo run --release -p ngc-naval --example pbr`.
//!
//! Why here: `ngc-naval` holds the sea and what floats on it (ships, their motion and helm); a small planing boat is
//! the same kind of thing at a smaller scale and reads the same water. Nothing of the ships' code fits a planing hull
//! (they are displacement hulls at set speeds), so the boat is its own model:
//! - **Statics** from her own lines (the roster's trace, `ngc_models_naval::pbrmodel::lines()` sampled into
//!   [`LINES`]): displacement and the centre of buoyancy against the waterline, which fixes her LCG on the drawing's
//!   level 0.61 m waterline.
//! - **Planing** by Savitsky's method (Savitsky 1964, "Hydrodynamic design of planing hulls", Marine Technology 1(1);
//!   the equations are textbook): lift, trim and wetted length from the speed coefficient, the frictional drag on the
//!   wetted bottom (ITTC 1957), the resistance `W tan(trim) + Df / cos(trim)`; below planing, the displacement hull's
//!   resistance carried down from the onset of planing with the square of the speed.
//! - **Propulsion**: two 6V-53N diesels, each driving a Jacuzzi 14YJ water jet (manual Table 1-2: 220 hp at 2800 rpm,
//!   205 hp at the pump); the pump's power with the propeller law (rpm^3); the jet's thrust by momentum; the wheel
//!   swings both nozzles together; each reverse gate turns its jet under the boat (neutral: the gate half down, the
//!   thrusts cancelling: manual 3-2).
//! - **Manoeuvring** in the horizontal plane (surge, sway, yaw) with the hull's lateral drag and yaw damping (est.).
//!
//! Frame: the boat's model frame (x right, y up from the baseline, z aft, z 0 at mid-length); the world's x / z
//! with y up; heading 0 = nose to -z.

use std::f64::consts::PI;

const G: f64 = 9.81;
const HP: f64 = 745.7;
pub const KT: f64 = 1.94384;

/// Her lines (model frame, every 0.4 m from the stem): z, keel y, chine y, chine half breadth, sheer y. Sampled from
/// `ngc_models_naval::pbrmodel::lines()` (the test `lines_are_the_models` holds them to it).
pub const LINES: [[f64; 5]; 24] = [
    [-4.8, 1.361, 1.439, 0.352, 1.555],
    [-4.4, 0.871, 0.891, 0.509, 1.571],
    [-4.0, 0.406, 0.872, 0.800, 1.591],
    [-3.6, 0.137, 0.856, 1.002, 1.602],
    [-3.2, 0.043, 0.835, 1.559, 1.609],
    [-2.8, 0.004, 0.805, 1.523, 1.616],
    [-2.4, -0.004, 0.774, 1.528, 1.626],
    [-2.0, -0.004, 0.740, 1.633, 1.634],
    [-1.6, 0.020, 0.691, 1.678, 1.634],
    [-1.2, 0.035, 0.650, 1.689, 1.642],
    [-0.8, 0.051, 0.602, 1.711, 1.642],
    [-0.4, 0.071, 0.553, 1.719, 1.650],
    [0.0, 0.087, 0.510, 1.726, 1.642],
    [0.4, 0.102, 0.465, 1.728, 1.642],
    [0.8, 0.102, 0.423, 1.704, 1.636],
    [1.2, 0.102, 0.388, 1.689, 1.628],
    [1.6, 0.110, 0.366, 1.670, 1.626],
    [2.0, 0.118, 0.351, 1.648, 1.626],
    [2.4, 0.118, 0.346, 1.625, 1.618],
    [2.8, 0.118, 0.344, 1.596, 1.618],
    [3.2, 0.126, 0.341, 1.584, 1.610],
    [3.6, 0.126, 0.341, 1.613, 1.606],
    [4.0, 0.128, 0.341, 1.581, 1.598],
    [4.4, 0.134, 0.344, 1.562, 1.803],
];

/// Her figures.
pub mod fig {
    /// manual 1-3, Table 8-1: 16,400 lb fully loaded with fuel and armament, no crew; four crew at 90 kg (est.)
    pub const MASS: f64 = 7439.0 + 4.0 * 90.0;
    /// manual Table 1-2: 220 hp at 2800 rpm each; 205 hp at the pump
    pub const PUMP_HP: f64 = 205.0;
    pub const RPM_MAX: f64 = 2800.0;
    pub const RPM_IDLE: f64 = 600.0;
    /// the 14YJ's nozzle radius: NOT in the scanned manual; the roster's drawn outlet r 0.13 m is the housing.
    /// Fitted: the commonly published top speed (28.5 kn, unverified).
    pub const NOZZLE_R: f64 = 0.0905 * NOZZLE_K;
    pub const NOZZLE_K: f64 = 0.75;
    /// pump efficiency (est.)
    pub const PUMP_ETA: f64 = 0.72;
    /// the nozzles swing +-25 deg with the wheel (est.)
    pub const STEER_MAX: f64 = 25.0;
    /// a gate fully down turns 50 % of the jet's thrust astern (est.; half down they cancel: manual 3-2)
    pub const REVERSE: f64 = 0.5;
    /// the jets: x +-0.55, y 0.50, z 4.55 (pbrmodel JET; their spacing estimated by the roster)
    pub const JET: [f64; 3] = [0.55, 0.50, 4.55];
    /// the transom (the step, z 4.43) and the planing bottom's deadrise where she runs (10 deg: 7.7 at the transom,
    /// 13.8 amidships, from LINES)
    pub const TRANSOM_Z: f64 = 4.43;
    pub const DEADRISE: f64 = 10.0;
    /// the planing beam: twice the chine half breadth aft of amidships (LINES: ~1.6)
    pub const BEAM: f64 = 3.2;
    /// the drawing's level waterline (pbrmodel WATERLINE: manual 1-3, 2 ft)
    pub const WATERLINE: f64 = 0.6096;
    /// yaw inertia: a 9.7 m x 3.5 m box of her mass, 0.75 of it (est.)
    pub const IZZ: f64 = 0.75 * MASS * (9.73 * 9.73 + 3.53 * 3.53) / 12.0;
}

/// A section's immersed area (m2) and its centroid's height above the waterline's depth, at a waterline `y`.
fn section_area(k: f64, c: f64, w: f64, y: f64) -> f64 {
    if y <= k {
        0.0
    } else if y <= c {
        let d = y - k;
        d * d * w / (c - k).max(1e-6)
    } else {
        (c - k) * w + 2.0 * w * (y - c)
    }
}
/// Displaced volume (m3) and the centre of buoyancy's z (m, model frame) at a level waterline `y` (trapezoid rule
/// over LINES, the transom closing the run at the step).
pub fn hydrostatics(y: f64) -> (f64, f64) {
    let (mut v, mut m) = (0.0, 0.0);
    for i in 0..LINES.len() - 1 {
        let (a, b) = (LINES[i], LINES[i + 1]);
        let zb = b[0].min(fig::TRANSOM_Z);
        let dz = zb - a[0];
        if dz <= 0.0 {
            continue;
        }
        let sa = section_area(a[1], a[2], a[3], y);
        let sb = section_area(b[1], b[2], b[3], y);
        v += 0.5 * (sa + sb) * dz;
        m += 0.5 * (sa * a[0] + sb * zb) * dz;
    }
    (v, if v > 0.0 { m / v } else { 0.0 })
}
/// The level waterline (m above the baseline) at which she floats with `mass` in water of density `rho`.
pub fn draft_for(mass: f64, rho: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 1.5);
    for _ in 0..50 {
        let mid = 0.5 * (lo + hi);
        if hydrostatics(mid).0 * rho < mass {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Savitsky's planing equilibrium (the thrust through the CG): trim (deg), mean wetted length / beam, resistance (N)
/// at speed `v` (m/s), weight `w` (N), beam `b`, deadrise `beta` (deg), LCG from the transom `lcg` (m), density `rho`,
/// kinematic viscosity `nu`. None below planing (Cv < 1).
pub fn savitsky(v: f64, w: f64, b: f64, beta: f64, lcg: f64, rho: f64, nu: f64) -> Option<(f64, f64, f64)> {
    let cv = v / (G * b).sqrt();
    if cv < 1.0 {
        return None;
    }
    let cl_d = w / (0.5 * rho * v * v * b * b);
    // C_Lbeta = C_L0 - 0.0065 beta C_L0^0.6: C_L0 by Newton
    let mut cl0 = cl_d;
    for _ in 0..30 {
        let f = cl0 - 0.0065 * beta * cl0.powf(0.6) - cl_d;
        let df = 1.0 - 0.0065 * beta * 0.6 * cl0.powf(-0.4);
        cl0 -= f / df;
    }
    // lambda for a trim: C_L0 = tau^1.1 (0.012 lam^0.5 + 0.0055 lam^2.5 / Cv^2)
    let lam_of = |tau: f64| {
        let (mut lo, mut hi): (f64, f64) = (0.05, 40.0);
        for _ in 0..60 {
            let l = 0.5 * (lo + hi);
            let c = tau.powf(1.1) * (0.012 * l.sqrt() + 0.0055 * l.powf(2.5) / (cv * cv));
            if c < cl0 {
                lo = l;
            } else {
                hi = l;
            }
        }
        0.5 * (lo + hi)
    };
    // the centre of pressure on the CG: lp / b = lam (0.75 - 1 / (5.21 Cv^2 / lam^2 + 2.39))
    let lp = |tau: f64| {
        let l = lam_of(tau);
        b * l * (0.75 - 1.0 / (5.21 * cv * cv / (l * l) + 2.39))
    };
    let (mut lo, mut hi) = (0.5, 15.0);
    // lp falls as trim rises (shorter wetted length)
    for _ in 0..60 {
        let t = 0.5 * (lo + hi);
        if lp(t) > lcg {
            lo = t;
        } else {
            hi = t;
        }
    }
    let tau = 0.5 * (lo + hi);
    let lam = lam_of(tau);
    let re = v * lam * b / nu;
    let cf = 0.075 / (re.log10() - 2.0).powi(2) + 0.0004;
    let df = 0.5 * rho * v * v * lam * b * b / (beta * PI / 180.0).cos() * cf;
    let t = tau * PI / 180.0;
    Some((tau, lam, w * t.tan() + df / t.cos()))
}

/// The helm and the engine room.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PbrCtl {
    /// each engine's throttle, 0 idle .. 1 full
    pub throttle: [f64; 2],
    /// the wheel, -1 hard to port (left) .. +1 hard to starboard (right)
    pub wheel: f64,
    /// each reverse gate: 0 up (ahead), 0.5 neutral, 1 down (astern)
    pub gate: [f64; 2],
    /// each engine running (either may run alone: manual 3-x)
    pub engine: [bool; 2],
}
impl PbrCtl {
    pub fn ahead(throttle: f64) -> PbrCtl {
        PbrCtl { throttle: [throttle; 2], wheel: 0.0, gate: [0.0; 2], engine: [true; 2] }
    }
}

/// The water and the bottom under the boat (the program's).
pub struct PbrEnv<'a> {
    /// the water's surface height at (x, z)
    pub water: &'a dyn Fn(f64, f64) -> f64,
    /// the bottom's height at (x, z)
    pub ground: &'a dyn Fn(f64, f64) -> f64,
    /// water density (1000 fresh, 1025 sea)
    pub rho: f64,
}

/// What `step` reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PbrEvent {
    /// the keel touched the bottom (she slows hard and stops on it)
    Grounded,
    /// off the bottom again
    Afloat,
}

/// The boat's state: position (world, the waterline at mid-length), heading, velocities in her own axes.
#[derive(Clone, Debug)]
pub struct PbrSim {
    pub pos: [f64; 3],
    /// heading (rad; 0 = nose to -z, + to the right)
    pub heading: f64,
    /// surge (+ ahead) and sway (+ to starboard), m/s; yaw rate (+ to starboard), rad/s
    pub u: f64,
    pub v: f64,
    pub r: f64,
    /// engine speeds (rpm)
    pub rpm: [f64; 2],
    /// each jet's thrust (N, along its nozzle, astern part included)
    pub thrust: [f64; 2],
    /// for a HUD and the renderer: trim (deg, bow up), draft at the transom (m), the resistance (N)
    pub trim: f64,
    pub draft: f64,
    pub resistance: f64,
    pub planing: bool,
    pub grounded: bool,
    pub mass: f64,
    /// LCG from the transom (m), from the statics at the drawing's waterline
    pub lcg: f64,
    pub events: Vec<PbrEvent>,
    k_pump: f64,
}

impl PbrSim {
    pub fn new() -> PbrSim {
        let (_, lcb) = hydrostatics(fig::WATERLINE);
        PbrSim {
            pos: [0.0; 3],
            heading: 0.0,
            u: 0.0,
            v: 0.0,
            r: 0.0,
            rpm: [fig::RPM_IDLE; 2],
            thrust: [0.0; 2],
            trim: 0.0,
            draft: fig::WATERLINE,
            resistance: 0.0,
            planing: false,
            grounded: false,
            mass: fig::MASS,
            lcg: fig::TRANSOM_Z - lcb,
            events: Vec::new(),
            k_pump: fig::PUMP_HP * HP / (fig::RPM_MAX / 9.549).powi(3),
        }
    }
    /// Place her at (x, z), heading `h`, stopped, the engines idling.
    pub fn reset(&mut self, x: f64, z: f64, h: f64) {
        self.pos = [x, 0.0, z];
        self.heading = h;
        (self.u, self.v, self.r) = (0.0, 0.0, 0.0);
        self.rpm = [fig::RPM_IDLE; 2];
        self.grounded = false;
    }
    /// Speed through the water (kn).
    pub fn knots(&self) -> f64 {
        self.u.hypot(self.v) * KT
    }
    /// The hull's resistance (N) at speed `v` (m/s): Savitsky planing, the displacement hull's below it, and the
    /// trim and draft that go with it.
    pub fn hull(&self, v: f64, rho: f64) -> (f64, f64, f64, bool) {
        let w = self.mass * G;
        let nu = 1.0e-6;
        let v1 = (G * fig::BEAM).sqrt() * 1.0001;
        let lcg = self.lcg;
        if let Some((tau, lam, r)) = savitsky(v.abs(), w, fig::BEAM, fig::DEADRISE, lcg, rho, nu) {
            let d = (lam * fig::BEAM * (tau * PI / 180.0).sin()).min(fig::WATERLINE);
            (r, tau, d, true)
        } else {
            let (tau1, _, r1) = savitsky(v1, w, fig::BEAM, fig::DEADRISE, lcg, rho, nu).unwrap_or((0.0, 0.0, 0.0));
            let k = (v / v1).powi(2);
            (r1 * k, tau1 * k, fig::WATERLINE, false)
        }
    }

    pub fn step(&mut self, dt: f64, c: &PbrCtl, env: &PbrEnv) -> &[PbrEvent] {
        self.events.clear();
        let n = (dt * 120.0).ceil().max(1.0) as usize;
        let h = dt / n as f64;
        for _ in 0..n {
            self.sub(h, c, env);
        }
        &self.events
    }

    fn sub(&mut self, h: f64, c: &PbrCtl, env: &PbrEnv) {
        let rho = env.rho;
        // engines: a governor's first-order approach to the throttle's speed (0.8 s, est.)
        for i in 0..2 {
            let tgt = if c.engine[i] {
                fig::RPM_IDLE + (fig::RPM_MAX - fig::RPM_IDLE) * c.throttle[i].clamp(0.0, 1.0)
            } else {
                0.0
            };
            self.rpm[i] += (tgt - self.rpm[i]) * (h / 0.8).min(1.0);
        }
        // the jets
        let a_j = PI * fig::NOZZLE_R * fig::NOZZLE_R;
        let vin = self.u.max(0.0);
        let steer = (c.wheel.clamp(-1.0, 1.0) * fig::STEER_MAX).to_radians();
        let (mut fx, mut fy, mut mz) = (0.0, 0.0, 0.0);
        for i in 0..2 {
            let w = self.rpm[i] / 9.549;
            let p = fig::PUMP_ETA * self.k_pump * w * w * w;
            let mut vj = (2.0 * p / (rho * a_j)).cbrt().max(vin + 0.01);
            for _ in 0..8 {
                let f = 0.5 * rho * a_j * vj * (vj * vj - vin * vin) - p;
                let df = 0.5 * rho * a_j * (3.0 * vj * vj - vin * vin);
                vj = (vj - f / df.max(1e-6)).max(vin);
            }
            // the flow through the pump, its exit turned by the gate: 0 up (ahead), 0.5 neutral (the exit's push
            // cancels: manual 3-2), 1 down (astern at REVERSE); the inlet's ram drag rho Q V acts whatever the gate
            let q = rho * a_j * vj;
            let g = c.gate[i].clamp(0.0, 1.0);
            let e = if g <= 0.5 { 1.0 - 2.0 * g } else { -(2.0 * g - 1.0) * fig::REVERSE };
            let ax = q * (vj * e * steer.cos() - self.u);
            // the nozzle swung: to starboard (+ wheel) pushes the stern to port, the bow to starboard
            let ay = -q * vj * e.abs() * steer.sin();
            self.thrust[i] = ax;
            let side = if i == 0 { -1.0 } else { 1.0 };
            fx += ax;
            fy += ay;
            // moment about the CG (z aft of it at the jets): + yaw to starboard
            let arm = fig::JET[2] - (fig::TRANSOM_Z - self.lcg);
            mz += -ay * arm - ax * side * fig::JET[0];
        }
        // the hull: resistance along, lateral drag across (a flat plate of her wetted profile, est.), yaw damping
        let (r, tau, d, planing) = self.hull(self.u, rho);
        self.resistance = r;
        self.trim = tau;
        self.draft = d;
        self.planing = planing;
        let rs = r * self.u.signum();
        let lat_area = (if planing { 0.5 } else { 1.0 }) * 8.0 * d.max(0.15);
        // cross-flow drag and the hull's lift as a low-aspect wing at speed (est.)
        let fy_h =
            -0.5 * rho * 1.0 * lat_area * self.v * self.v.abs() - 0.5 * rho * lat_area * 1.0 * self.u.abs() * self.v;
        // yaw: the hull's lateral drag at the ends (L^4/32 of a flat plate: 1 at rest) and the rudder-like lift of the
        // keel with speed (est.)
        let l: f64 = 8.0;
        let mz_h = -0.5 * rho * 1.0 * d.max(0.15) * l.powi(4) / 32.0 * self.r * self.r.abs()
            - 0.5 * rho * l.powi(3) * d.max(0.15) * 0.08 * self.u.abs() * self.r;
        let m = self.mass;
        // added mass (est.: sway 0.5, surge 0.05)
        let (mu, mv) = (m * 1.05, m * 1.5);
        let du = (fx - rs) / mu + self.v * self.r;
        let dv = (fy + fy_h) / mv - self.u * self.r;
        let dr = (mz + mz_h) / fig::IZZ;
        self.u += du * h;
        self.v += dv * h;
        self.r += dr * h;
        // the bottom: the keel against the ground under her
        let (sh, ch) = (self.heading.sin(), self.heading.cos());
        let (wx, wz) = (self.u * sh + self.v * ch, -self.u * ch + self.v * sh);
        let gnd = (env.ground)(self.pos[0], self.pos[2]);
        let wl = (env.water)(self.pos[0], self.pos[2]);
        let keel = wl - d;
        let ground_now = gnd > keel;
        if ground_now != self.grounded {
            self.grounded = ground_now;
            self.events.push(if ground_now { PbrEvent::Grounded } else { PbrEvent::Afloat });
        }
        if ground_now {
            // the bottom takes her way off in about a second
            let k = (1.0 - 2.5 * h).max(0.0);
            self.u *= k;
            self.v *= k;
            self.r *= k;
        }
        self.pos[0] += wx * h;
        self.pos[2] += wz * h;
        self.pos[1] = wl;
        self.heading += self.r * h;
    }
}
impl Default for PbrSim {
    fn default() -> Self {
        Self::new()
    }
}
