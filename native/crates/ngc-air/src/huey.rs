//! Bell UH-1H "Huey" flight model: port of `game/js/hueyfm.js` (`createHueySim`, `UH1H`, `inflowTarget`, `vrsLevel`).
//!
//! Real air (ISA sea level, rho 1.225) and real speeds. Per 1/240 s substep: servos, fuel, main rotor (blade element
//! with uniform inflow, Glauert momentum inflow with a first-order lag, the vortex-ring curve, ground effect, power,
//! retreating blade stall, tip Mach), tip-path plane and stabilizer bar, tail-rotor fan, T53 drivetrain with freewheel
//! and governor, fuselage (Talbot), synchronized elevator, fin, skids, rigid-body integration, rotor strike.
//! See the JS file's header for the sources and tags of every number.
//!
//! Frames: three.js axes for the airframe (x right, y up, nose -z); the dynamics in FRD body axes. `w` is kept in three
//! body axes (w.x pitch up, w.y yaw LEFT, w.z roll LEFT) as the JS keeps it.
//!
//! State the JS keeps in its closure (the skid slip anchors `slip`, the touchdown latch `wasDown`, the frame-step
//! clock `tStep`) is kept in [`HueySim`] (`skid_slip`, `was_down`, `t_step`): `slip` and `wasDown` change results.
//! The module-level scratch vectors of the JS are all written before they are read in every function, so they are
//! plain locals here.

use crate::{SurfVel, from_f, max, min, or0, to_f, truthy};
use ngc_core::jsmath as m;
use ngc_core::three::{Euler, Order, Quaternion, Vector3};

pub const KT: f64 = 1.94384;
pub const FT: f64 = 3.28084;
pub const LB: f64 = 2.20462;
pub const FPM: f64 = 196.85;

/// `UH1H`: the airframe's numbers (game/js/hueyfm.js, with the JS file's CONFIRMED / INFERRED tags).
pub mod uh1h {
    pub const MASS_OP: f64 = 3090.0;
    pub const FUEL_KG: f64 = 616.0;
    pub const I: [f64; 3] = [3966.0, 14684.0, 12541.0];
    pub const R: f64 = 7.32;
    pub const CHORD: f64 = 0.533;
    pub const SIGMA: f64 = 0.0464;
    pub const A: f64 = 5.73;
    pub const TWIST: f64 = -0.19;
    pub const OMEGA: f64 = 33.93;
    pub const PRECONE: f64 = 0.048;
    pub const LOCK: f64 = 6.65;
    pub const SHAFT_TILT: f64 = 0.0873;
    pub const HUB: [f64; 3] = [0.12, 0.0, -2.0];
    pub const I_ROTOR: f64 = 3362.0;
    pub const I_TAIL_REF: f64 = 210.0;
    pub const I_ENG_REF: f64 = 250.0;
    pub const MAST_STOP: f64 = 0.19;
    pub const STALL_A: f64 = 0.37;
    pub const CD0: f64 = 0.0072;
    pub const COLL_MIN: f64 = 0.1501;
    pub const COLL_SPAN: f64 = 0.2735;
    pub const CYC_LON: f64 = 0.21;
    pub const CYC_LAT: f64 = 0.175;
    pub const CYC_BIAS: [f64; 2] = [0.012, -0.006];
    pub const BAR_TAU: f64 = 3.3;
    pub const BAR_K: f64 = 0.16;
    pub const TR_R: f64 = 1.295;
    pub const TR_SIGMA: f64 = 0.146;
    pub const TR_RATIO: f64 = 5.123;
    pub const TR_HUB: [f64; 3] = [-8.70, -0.39, -2.03];
    pub const TR_PITCH0: f64 = 0.072;
    pub const TR_PITCH_K: f64 = 0.245;
    pub const TR_BLOCK: f64 = 0.92;
    pub const TR_DAMP: f64 = 70.0;
    /// `FUS`: D1 D2 D3 L1 Y1 M1 N1 (Talbot eqs 42-46; N1 INFERRED, see the JS).
    pub mod fus {
        pub const D1: f64 = 1.05;
        pub const D2: f64 = 9.62;
        pub const D3: f64 = 30.92;
        pub const L1: f64 = 3.13;
        pub const Y1: f64 = 0.29;
        pub const M1: f64 = 13.95;
        pub const N1: f64 = 5.5;
    }
    pub const STAB_POS: [f64; 3] = [-5.74, 0.0, -0.19];
    pub const STAB_H1: f64 = 1.98;
    pub const FIN_POS: [f64; 3] = [-7.96, 0.0, -1.2];
    pub const FIN_K1: f64 = 1.75;
    pub const FIN_CAMBER: f64 = 0.08;
    pub const SKID_Z: f64 = 1.84;
    pub const SKIDS: [[f64; 2]; 6] =
        [[1.75, -1.3], [1.75, 1.3], [-0.3, -1.3], [-0.3, 1.3], [-2.35, -1.3], [-2.35, 1.3]];
    pub const TAIL_SKID: [f64; 3] = [-8.4, 0.0, 0.45];
    pub const NOSE: [f64; 3] = [3.75, 0.0, 0.55];
    pub const P_MAX: f64 = 1044e3;
    pub const PSI_NM: f64 = 483.5;
    pub const N1_IDLE: f64 = 0.70;
    pub const N1_MAX: f64 = 1.015;
    /// `0.353 / 3.6e6` (kg/s per W), formed at load time as the JS does.
    pub const SFC: f64 = 0.353 / 3.6e6;
}
use uh1h as U;

const RHO: f64 = 1.225;

/// The air the helicopter flies in: what the native options read (fm-audit). The exact port has none: hueyfm.js flies
/// in ISA sea-level air whatever the altitude or the day (`const RHO = 1.225`, the tip Mach at 340 m/s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// density, kg/m3
    pub rho: f64,
    /// pressure ratio p / 101325
    pub delta: f64,
    /// temperature ratio T / 288.15
    pub theta: f64,
    /// speed of sound, m/s
    pub sound: f64,
}
impl Air {
    /// The exact port's air: 1.225 kg/m3, the tip Mach at 340 m/s.
    pub const SOURCE: Air = Air { rho: RHO, delta: 1.0, theta: 1.0, sound: 340.0 };
    /// ISA pressure at `pa_ft` (pressure altitude, ft) and the free air temperature `oat_c` (deg C).
    pub fn isa(pa_ft: f64, oat_c: f64) -> Air {
        let delta = (1.0 - 6.87559e-6 * pa_ft).powf(5.25588);
        let t = oat_c + 273.15;
        let theta = t / 288.15;
        Air { rho: 1.225 * delta / theta, delta, theta, sound: (1.4 * 287.053 * t).sqrt() }
    }
    /// ISA standard day at a geometric height (m), the temperature `dt` deg C off standard.
    pub fn standard(alt_m: f64, dt: f64) -> Air {
        let ft = alt_m * FT;
        Air::isa(ft, 15.0 - 1.98 * ft / 1000.0 + dt)
    }
    /// Density ratio to sea level standard.
    pub fn sigma(&self) -> f64 {
        self.rho / RHO
    }
}

/// Native options beside the exact port (docs/ngc1980/findings/native-fm-audit.md; validated by
/// `cargo run --release -p ngc-air --example validate uh1h`). [`Tune::source`] is what hueyfm.js computes: every
/// field holds the JS's own constant or a factor of exactly 1, so the port's arithmetic is unchanged to the bit (the
/// goldens pin it). [`Tune::native`] is the validated set; its fields are separate so each cause can be switched alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tune {
    /// The air: density for the rotors, the tip Mach's speed of sound, delta / theta for the engine.
    pub air: Air,
    /// The airframe's dimensional coefficients (fuselage, stabilizer, fin; N/(m/s)^2 at sea level in the JS) scale
    /// with the density ratio. Source: false (sea level always).
    pub airframe_sigma: bool,
    /// Fuselage drag `FUS.D1` (N/(m/s)^2 at sea level). Source: Talbot's 1.05 (18.4 sq ft flat plate).
    pub d1: f64,
    /// Advancing-tip compressibility: profile drag += `mach_k * max(0, M - mach_dd)^2`. Source: 0.25, 0.89.
    pub mach_k: f64,
    pub mach_dd: f64,
    /// T53 power available: `P_MAX` x this x delta x theta^`lapse_theta` (when `lapse`). Source: 1, no lapse.
    pub power: f64,
    pub lapse: bool,
    pub lapse_theta: f64,
    /// Fuel flow from the T53-L-13 calibration referred to delta sqrt(theta) (USAAEFA Fig A, TM Fig 7-9) instead of
    /// the JS's `0.012 + gasP * SFC`. Source: false.
    pub t53_fuel: bool,
    /// heli-edge1 (the autorotation, findings/native-heli-edge.md): Talbot's fuselage vertical drag `FUS.D3` at speed,
    /// as a factor: `D3 * (wake + (1 - wake) * d3_fwd)`, `wake` the rotor wake on the fuselage (1 in the hover, 0 from
    /// 18 m/s). Source: 1 (D3 at every speed).
    pub d3_fwd: f64,
    /// The main rotor's induced-power factor in its torque, `ct * (ind_k * li + lc)`. Source: 1.12.
    pub ind_k: f64,
    /// The main rotor's profile torque, `sigma cd / 8 * (1 + prof_mu * mu^2)`. Source: 4.65.
    pub prof_mu: f64,
    /// The in-plane H-force's drag coefficient, `sigma * h_cd / 4 * mu * rho A Vt^2`. Source: 0.0087.
    pub h_cd: f64,
    /// Transmission and accessory load on the rotor, N m at 100 % rpm. Source: 300.
    pub acc_q: f64,
    /// heli-edge1 (the hover damping): the tip-path plane's rate-flapping gains on roll rate (`flap_p`) and pitch rate
    /// (`flap_q`) in the hover, fading to the source 0.62 with translational lift (`etl`). Source: 0.62 both.
    pub flap_p: f64,
    pub flap_q: f64,
    /// The fixed roll damper `-roll_damp * p` (N m s). Source: 600.
    pub roll_damp: f64,
    /// The yaw damper `-yaw_damp * r * (yaw_base + wake)`. Source: 2600, 0.4.
    pub yaw_damp: f64,
    pub yaw_base: f64,
    /// The retreating blade's angle at 0.75 R adds `ret_lam * atan2(lam, 0.75 - mu)` (lam + down). Source: +1 (hueyfm.js
    /// adds the inflow angle; blade-element theory subtracts it: the inflow reduces the angle of attack; the AH-1T's
    /// twin subtracts it, findings/native-dyn.md). -1: the textbook sign.
    pub ret_lam: f64,
}
impl Tune {
    /// What hueyfm.js computes.
    pub const fn source() -> Tune {
        Tune {
            air: Air::SOURCE,
            airframe_sigma: false,
            d1: U::fus::D1,
            mach_k: 0.25,
            mach_dd: 0.89,
            power: 1.0,
            lapse: false,
            lapse_theta: 0.0,
            t53_fuel: false,
            d3_fwd: 1.0,
            ind_k: 1.12,
            prof_mu: 4.65,
            h_cd: 0.0087,
            acc_q: 300.0,
            flap_p: 0.62,
            flap_q: 0.62,
            roll_damp: 600.0,
            yaw_damp: 2600.0,
            yaw_base: 0.4,
            ret_lam: 1.0,
        }
    }
    /// The validated native model in the given air.
    pub fn native(air: Air) -> Tune {
        Tune {
            air,
            airframe_sigma: true,
            // T53-L-13 installed, 30-minute rating: referred power at constant theta goes with delta (TM Fig 7-2 read
            // at 2,000-10,000 ft, within 0.8 psi), fitted to the chart's printed example (10,000 ft, 15 C: 36.0 psi
            // calibrated) -> 53 psi at sea level standard (the chart: above the 50 psi transmission limit); the
            // temperature lapse theta^-1.4 from the same chart's 10,000 ft line at 0 C. Held out: the hover ceiling
            // example (Fig 7-3 sheet 1: 8500 lb at 2 ft, 10,600 ft, 10 C) comes out 2.1 psi short.
            // flat plate 20 sq ft: USAAEFA (DTIC ADA125667 para 10, conclusion c) puts the production UH-1H about 1 sq ft
            // (~5 %) above the YUH-1H whose flight test the TM's charts are drawn from; Talbot's 1.05 is 18.4 sq ft
            d1: 0.5 * RHO * 20.0 / 10.7639,
            // the advancing tip's drag rise from M 0.78 (NACA 0012), fitted on the TM's sea-level cruise chart at 8000 lb
            // (Fig 7-6 sheet 13: 60-110 KTAS, rms 1.3 %); held out and passing: 9500 lb, the -30 C sheet's example at
            // 4000 and 6000 ft, USAAEFA's 123 KTAS point at -8.7 C, the -40 C hover example with its cold correction
            mach_k: 0.5,
            mach_dd: 0.78,
            power: 0.77,
            lapse: true,
            lapse_theta: -1.4,
            t53_fuel: true,
            ..Tune::source()
        }
    }
    /// heli-edge1: the autorotation fitted to TM 55-1520-210-10 Fig 9-2.1 (findings/native-heli-edge.md): no fuselage
    /// vertical drag at speed (`d3_fwd` 0: D3 stays the hover download), and the H-force's power counted once (it is
    /// applied to the airframe as a force, so the rotor torque's profile term is `1 + 2.65 mu^2`, not 4.65).
    pub fn autorotation_fit(mut self) -> Tune {
        self.d3_fwd = 0.0;
        self.prof_mu = 2.65;
        self
    }
    /// heli-edge1: a hover-damping candidate (findings/native-heli-edge.md; for the user to fly, the default unchanged).
    pub fn hover_damping(mut self, d: HoverDamping) -> Tune {
        let (fp, fq, yd) = match d {
            HoverDamping::Source => (0.62, 0.62, 2600.0),
            HoverDamping::Edge => (0.28, 0.44, 1400.0),
            HoverDamping::Heffley => (0.18, 0.33, 300.0),
        };
        self.flap_p = fp;
        self.flap_q = fq;
        self.yaw_damp = yd;
        self
    }
    /// The density factor on the airframe's coefficients.
    #[inline]
    fn fs(&self) -> f64 {
        if self.airframe_sigma { self.air.sigma() } else { 1.0 }
    }
}
impl Default for Tune {
    fn default() -> Self {
        Tune::source()
    }
}
/// The hover damping candidates (heli-edge1). Heffley's hover derivatives (NASA CR-3144 Table V-3 case 122, bar off):
/// L'p -0.572, Mq -0.190, N'r -0.709 1/s; the JS's (bar held): -1.18, -0.296, -1.04. The rate-flapping gains fade back
/// to the JS's with translational lift, so the forward-flight derivatives (which pass) do not move; the yaw damper's
/// change holds at every speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverDamping {
    /// hueyfm.js: rate flapping 0.62 / 0.62, yaw damper 2600
    Source,
    /// the least change inside Heffley's +-30 %: 0.28 / 0.44, 1400 (L'p -0.72, Mq -0.23, N'r -0.91)
    Edge,
    /// Heffley's figures: 0.18 / 0.33, 300 (L'p -0.58, Mq -0.19, N'r -0.79)
    Heffley,
}

/// `Math.PI * U.R * U.R`.
const AREA: f64 = std::f64::consts::PI * U::R * U::R;
const TR_AREA: f64 = std::f64::consts::PI * U::TR_R * U::TR_R;

/// Native fuel flow (kg/s) of the T53-L-13 at a gas power (W): the USAAEFA fit to the engine calibration
/// (DTIC ADA125667 para 18, Figure A: SFC = 0.4933 + 2791 / SHP^1.4 lb/shp/hr, 6600 rpm) on referred power
/// SHP / (delta sqrt theta), above its minimum at 250 shp; below, a line to the referred idle fuel flow of TM
/// 55-1520-210-10 Fig 7-9 (223 lb/hr at 11,000 ft, 0 C = 346 lb/hr referred). Fuel flow is referred back.
pub fn t53_fuel_flow(gas_w: f64, air: &Air) -> f64 {
    let k = air.delta * air.theta.sqrt();
    let shp = max(0.0, gas_w / 745.7) / k;
    let aefa = |p: f64| (0.4933 + 2791.0 / p.powf(1.4)) * p;
    let lbh = if shp >= 250.0 { aefa(shp) } else { 346.0 + (aefa(250.0) - 346.0) * shp / 250.0 };
    lbh * k / (3600.0 * 2.20462)
}

/// hueyfm.js `clamp`: `v < a ? a : v > b ? b : v` (NaN passes through).
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
/// hueyfm.js `sstep`.
#[inline]
fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Synchronized elevator incidence vs. longitudinal stick (DCS p.37 = Talbot's table).
const SE_X: [f64; 15] = [
    -0.1638, -0.1525, -0.127, -0.1016, -0.0762, -0.0508, -0.0254, 0.0, 0.0254, 0.0508, 0.0762, 0.1016, 0.127, 0.1525,
    0.1638,
];
const SE_Y: [f64; 15] = [
    0.0224, 0.0174, 0.0, -0.0192, -0.0384, -0.0541, -0.069, -0.082, -0.085, -0.0803, -0.0628, -0.03, 0.0035, 0.0593,
    0.0942,
];
fn lerp_table(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    if x <= xs[0] {
        return ys[0];
    }
    for i in 1..xs.len() {
        if x <= xs[i] {
            let t = (x - xs[i - 1]) / (xs[i] - xs[i - 1]);
            return ys[i - 1] + (ys[i] - ys[i - 1]) * t;
        }
    }
    ys[ys.len() - 1]
}

/// `inflowTarget(ct, lc, mu)`: induced inflow target (Glauert momentum theory, the empirical vortex-ring curve in slow
/// axial descent, the windmill brake state). Returns lambda_i (+ = down).
pub fn inflow_target(ct: f64, lc: f64, mu: f64) -> f64 {
    let s = if ct < 0.0 { -1.0 } else { 1.0 };
    let c = ct.abs();
    let lh = (c / 2.0).sqrt() + 1e-6;
    let x = s * lc / lh;
    let mm = mu / lh;
    let mut li = lh;
    for _ in 0..6 {
        let l = x * lh + li;
        let r = (mu * mu + l * l).sqrt();
        let f = li * r - lh * lh;
        let df = r + li * l / r;
        li = max(1e-6, li - f / df);
    }
    if x < 0.0 {
        let xc = max(x, -2.0);
        let emp = lh * (1.15 - 1.125 * xc - 1.372 * xc * xc - 1.718 * m::pow(xc, 3.0) - 0.655 * m::pow(xc, 4.0));
        let wbs = if x < -2.0 { lh * (-x / 2.0 - (x * x / 4.0 - 1.0).sqrt()) } else { emp };
        let w = (1.0 - sstep(0.6, 1.5, mm)) * sstep(0.0, 0.25, -x);
        li = li + (wbs - li) * w;
    }
    s * li
}

/// `vrsLevel(ct, lc, mu)`: ring-state severity 0..1.
pub fn vrs_level(ct: f64, lc: f64, mu: f64) -> f64 {
    let lh = (ct.abs() / 2.0).sqrt() + 1e-6;
    let x = -lc / lh;
    let mm = mu / lh;
    sstep(0.25, 0.6, x) * (1.0 - sstep(1.3, 2.0, x)) * (1.0 - sstep(0.5, 1.2, mm))
}

/// hueyfm.js `cross(a, b, out)`.
#[inline]
fn cross(a: Vector3, b: Vector3) -> Vector3 {
    Vector3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}
#[inline]
fn v3(a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

/// The shaft axes in FRD (the mast leans 5 deg forward): `XS`, `YS`, `ZS`.
fn shaft() -> (Vector3, Vector3, Vector3) {
    let cs = m::cos(U::SHAFT_TILT);
    let sn = m::sin(U::SHAFT_TILT);
    (Vector3::new(cs, 0.0, sn), Vector3::new(0.0, 1.0, 0.0), Vector3::new(-sn, 0.0, cs))
}

/// `env.mods`: damage and failures (`NOMODS` when absent).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mods {
    pub engine_ok: bool,
    pub power: f64,
    pub xmsn_ok: bool,
    pub lift: f64,
    pub tail: f64,
    pub hyd: f64,
    pub hyd_ok: bool,
    /// `M.skidTol ?? 1`.
    pub skid_tol: f64,
    pub vib: f64,
}
impl Mods {
    pub const NONE: Mods = Mods {
        engine_ok: true,
        power: 1.0,
        xmsn_ok: true,
        lift: 1.0,
        tail: 1.0,
        hyd: 1.0,
        hyd_ok: true,
        skid_tol: 1.0,
        vib: 0.0,
    };
}
impl Default for Mods {
    fn default() -> Self {
        Mods::NONE
    }
}

/// The pilot's controls (`ctl`). The defaults are the JS ones for an absent key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctl {
    /// collective 0..1 (`ctl.coll ?? 0`)
    pub coll: f64,
    /// cyclic, + right (`?? 0`)
    pub cx: f64,
    /// cyclic, + aft (`?? 0`)
    pub cy: f64,
    /// pedal, + right (`?? 0`)
    pub pedal: f64,
    /// throttle grip 0 cut-off .. 1 open (`?? 1`)
    pub throttle: f64,
    pub starter: bool,
    /// starter voltage factor (`?? 1`)
    pub starter_v: f64,
    /// governor: `gov === 'EMER'`
    pub gov_emer: bool,
    /// `ctl.beep || 0`
    pub beep: f64,
    /// `ctl.fuel !== false`
    pub fuel: bool,
    pub quick: bool,
}
impl Default for Ctl {
    fn default() -> Self {
        Ctl {
            coll: 0.0,
            cx: 0.0,
            cy: 0.0,
            pedal: 0.0,
            throttle: 1.0,
            starter: false,
            starter_v: 1.0,
            gov_emer: false,
            beep: 0.0,
            fuel: true,
            quick: false,
        }
    }
}

/// An external load's force hook (`env.ext(h, H, Fw, Tw)`, AIRLIFT): adds a world force and torque about the CG.
pub type ExtFn<'a> = dyn Fn(f64, &HueySim, &mut Vector3, &mut Vector3) + 'a;

/// The world under the helicopter (`env`).
pub struct Env<'a> {
    /// `env.groundY(x, z)`: sampled once per frame step (a moving deck carries on at `surf_vel` within it).
    pub ground_y: &'a dyn Fn(f64, f64) -> f64,
    /// `env.water(x, z)` (a JS boolean is a constant function here).
    pub water: &'a dyn Fn(f64, f64) -> bool,
    /// `env.surfVel(x, z)`: the deck's velocity, `None` off the deck.
    pub surf_vel: Option<&'a dyn Fn(f64, f64) -> Option<SurfVel>>,
    /// `env.mods`, `None` = `NOMODS`.
    pub mods: Option<Mods>,
    /// `env.fuel` (0..100 %), `None` = undefined (the mass is left alone).
    pub fuel: Option<f64>,
    pub ext: Option<&'a ExtFn<'a>>,
}

/// What `step` reports (`H.events[].e`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Water,
    Rotor,
    Crash,
    Tailstrike,
    Hardland,
    Land,
    Flameout,
    Lightoff,
    Overtemp,
}
impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::Water => "water",
            EventKind::Rotor => "rotor",
            EventKind::Crash => "crash",
            EventKind::Tailstrike => "tailstrike",
            EventKind::Hardland => "hardland",
            EventKind::Land => "land",
            EventKind::Flameout => "flameout",
            EventKind::Lightoff => "lightoff",
            EventKind::Overtemp => "overtemp",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub e: EventKind,
    /// touchdown sink rate and ground speed (`land` / `hardland`)
    pub vy: Option<f64>,
    pub hs: Option<f64>,
}

/// `H.dead`: why the simulation stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dead {
    Water,
    Crash,
    Rotor,
}
impl Dead {
    pub fn as_str(self) -> &'static str {
        match self {
            Dead::Water => "water",
            Dead::Crash => "crash",
            Dead::Rotor => "rotor",
        }
    }
}

/// `H.c`: the controls after the hydraulic servos.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Applied {
    pub coll: f64,
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
}

/// `createHueySim(GRAV)`: the simulation state. Field names follow the JS (`H.<name>`); the ones the JS leaves
/// undefined until first written are `Option`s where the difference can show.
#[derive(Clone, Debug)]
pub struct HueySim {
    pub grav: f64,
    pub pos: Vector3,
    pub vel: Vector3,
    pub q: Quaternion,
    pub w: Vector3,
    // rotor & engine
    pub omega: f64,
    pub n1: f64,
    pub n2: f64,
    pub run: bool,
    pub egt: f64,
    pub clutch: bool,
    pub gas_p: f64,
    pub q_eng: f64,
    pub torque: f64,
    pub fuel_flow: f64,
    pub n1i: f64,
    pub starter: bool,
    pub lit: f64,
    pub hung: bool,
    pub li: f64,
    pub li_t: f64,
    pub tx: f64,
    pub ty: f64,
    pub bx: f64,
    pub by: f64,
    pub ct: f64,
    pub thrust: f64,
    pub q_rotor: f64,
    pub q_tail: f64,
    pub tail_t: f64,
    pub mu: f64,
    pub stall: f64,
    pub vrs: f64,
    pub ge: f64,
    pub etl: f64,
    pub mast_bump: f64,
    pub c: Applied,
    pub coll: f64,
    pub landed: bool,
    pub agl: f64,
    pub contacts: f64,
    pub driven: bool,
    pub engine: bool,
    pub vib: f64,
    pub ias: f64,
    pub slip: f64,
    pub nz: f64,
    pub alt: f64,
    pub fuel_kg: f64,
    pub events: Vec<Event>,
    /// `H._t`: the model's own clock (vortex-ring roughness)
    pub t: f64,
    pub low_rpm: bool,
    pub settle: bool,
    pub dead: Option<Dead>,
    // written on the way (undefined in the JS until then)
    pub lc: Option<f64>,
    pub a_ret: Option<f64>,
    pub tr_li: Option<f64>,
    pub dn2: Option<f64>,
    pub n2p: Option<f64>,
    pub hot_grip: Option<f64>,
    pub hot_t: Option<f64>,
    pub q_shaft: Option<f64>,
    pub nsum: Option<f64>,
    pub tail_hit: Option<bool>,
    /// `H.extraMass` (AIRLIFT), `|| 0`
    pub extra_mass: Option<f64>,
    // the JS closure's own state
    /// `slip`: the skids' friction anchors (along, across)
    pub skid_slip: [[f64; 2]; 6],
    /// `wasDown`: skids on the ground at the last contact pass
    pub was_down: bool,
    /// `tStep`: time into the current frame step
    pub t_step: f64,
    /// Native options (not in the JS); `Tune::source()` by default.
    pub tune: Tune,
}

impl HueySim {
    /// `createHueySim(GRAV)` (the JS default is 9.81).
    pub fn new(grav: f64) -> Self {
        HueySim {
            grav,
            pos: Vector3::ZERO,
            vel: Vector3::ZERO,
            q: Quaternion::IDENTITY,
            w: Vector3::ZERO,
            omega: U::OMEGA,
            n1: 0.0,
            n2: 0.0,
            run: false,
            egt: 20.0,
            clutch: true,
            gas_p: 0.0,
            q_eng: 0.0,
            torque: 0.0,
            fuel_flow: 0.0,
            n1i: 0.9,
            starter: false,
            lit: 0.0,
            hung: false,
            li: 0.04,
            li_t: 0.05,
            tx: 0.0,
            ty: 0.0,
            bx: 0.0,
            by: 0.0,
            ct: 0.0,
            thrust: 0.0,
            q_rotor: 0.0,
            q_tail: 0.0,
            tail_t: 0.0,
            mu: 0.0,
            stall: 0.0,
            vrs: 0.0,
            ge: 0.0,
            etl: 0.0,
            mast_bump: 0.0,
            c: Applied::default(),
            coll: 0.0,
            landed: true,
            agl: 0.0,
            contacts: 0.0,
            driven: false,
            engine: true,
            vib: 0.0,
            ias: 0.0,
            slip: 0.0,
            nz: 1.0,
            alt: 0.0,
            fuel_kg: U::FUEL_KG,
            events: Vec::new(),
            t: 0.0,
            low_rpm: false,
            settle: false,
            dead: None,
            lc: None,
            a_ret: None,
            tr_li: None,
            dn2: None,
            n2p: None,
            hot_grip: None,
            hot_t: None,
            q_shaft: None,
            nsum: None,
            tail_hit: None,
            extra_mass: None,
            skid_slip: [[0.0; 2]; 6],
            was_down: false,
            t_step: 0.0,
            tune: Tune::source(),
        }
    }

    /// `H.mass`.
    #[inline]
    pub fn mass(&self) -> f64 {
        U::MASS_OP + self.fuel_kg + or0(self.extra_mass)
    }
    /// `H.rpm` (rotor speed / 100 %).
    #[inline]
    pub fn rpm(&self) -> f64 {
        self.omega / U::OMEGA
    }
    /// `H.rpm = v`.
    pub fn set_rpm(&mut self, v: f64) {
        self.omega = v * U::OMEGA;
        if self.clutch || v > self.n2 {
            self.n2 = v;
        }
    }
    pub fn up(&self) -> Vector3 {
        Vector3::new(0.0, 1.0, 0.0).apply_quaternion(self.q)
    }
    pub fn forward(&self) -> Vector3 {
        Vector3::new(0.0, 0.0, -1.0).apply_quaternion(self.q)
    }
    pub fn heading(&self) -> f64 {
        let f = self.forward();
        m::atan2(f.x, -f.z)
    }
    /// `{ pitch, roll, yaw }`: roll + = LEFT wing down (three z).
    pub fn attitude(&self) -> (f64, f64, f64) {
        let e = Euler::from_quaternion(self.q, Order::YXZ);
        (e.x, e.z, e.y)
    }
    /// `worldPoint(fr)`: a point in FRD body coordinates, in the world.
    pub fn world_point(&self, fr: [f64; 3]) -> Vector3 {
        from_f(v3(fr)).apply_quaternion(self.q).add(self.pos)
    }

    /// `reset(pos, yaw, landed, rpm)`. landed: put it on the ground (the first step settles the skids); rpm >= 0.9:
    /// running and governed, else at flight idle; rpm < 0: cold and dark. The JS default for rpm is `landed ? 0 : 1`.
    pub fn reset(&mut self, pos: Vector3, yaw: f64, landed: bool, rpm: f64) {
        self.pos = pos;
        self.vel = Vector3::ZERO;
        self.w = Vector3::ZERO;
        self.q = Quaternion::from_euler(Euler::new(0.0, yaw, 0.0, Order::YXZ));
        self.landed = landed;
        self.settle = landed;
        self.dead = None;
        self.events.clear();
        self.engine = true;
        self.tx = 0.0;
        self.ty = 0.0;
        self.bx = 0.0;
        self.by = 0.0;
        self.mast_bump = 0.0;
        self.stall = 0.0;
        self.vrs = 0.0;
        let hot = rpm >= 0.9;
        let cold = rpm < 0.0;
        self.run = !cold;
        self.n1 = if cold {
            0.0
        } else if hot {
            0.9
        } else {
            U::N1_IDLE
        };
        self.n1i = self.n1;
        self.starter = false;
        self.lit = 0.0;
        self.hung = false;
        self.omega = if cold {
            0.0
        } else if hot {
            U::OMEGA * min(1.0, rpm)
        } else {
            U::OMEGA * 0.62
        };
        self.n2 = self.omega / U::OMEGA;
        self.clutch = true;
        self.egt = if cold {
            20.0
        } else if hot {
            560.0
        } else {
            420.0
        };
        let or = U::OMEGA * U::R;
        let ct0 = self.mass() * self.grav / (self.tune.air.rho * AREA * (or * or));
        self.li = if landed { 0.01 } else { (ct0 / 2.0).sqrt() };
        self.li_t = 0.05;
        self.c.coll = if landed { 0.0 } else { 0.42 };
        self.c.lon = 0.0;
        self.c.lat = 0.0;
        self.c.ped = if landed { 0.0 } else { -0.25 };
    }

    fn ev(&mut self, e: EventKind) {
        self.events.push(Event { e, vy: None, hs: None });
    }

    /// `step(dt, ctl, env)`: one frame (substeps of at most 1/240 s). Returns the first event of the frame by priority:
    /// water, rotor, crash, tailstrike, hardland, land.
    pub fn step(&mut self, dt: f64, ctl: &Ctl, env: &Env) -> Option<EventKind> {
        self.events.clear();
        let n = max(1.0, (dt / (1.0 / 240.0)).ceil());
        let h = dt / n;
        self.t_step = 0.0;
        let mut i = 0.0;
        while i < n && self.dead.is_none() {
            self.sub(h, ctl, env);
            self.t_step += h;
            i += 1.0;
        }
        use EventKind::*;
        [Water, Rotor, Crash, Tailstrike, Hardland, Land].into_iter().find(|&p| self.events.iter().any(|e| e.e == p))
    }

    /// `axial(dt, ctl, env, vc, z)`: the 2D cave. No attitude or position, the rotor in axial flight at climb speed
    /// `vc` (m/s) with the rock `z` m below the rotor (infinite = none). Runs the engine and rotor speed; returns
    /// thrust / weight. (Like the JS it does not clear `events`.)
    pub fn axial(&mut self, dt: f64, ctl: &Ctl, env: &Env, vc: f64, z: f64) -> f64 {
        let n = max(1.0, (dt / (1.0 / 240.0)).ceil());
        let h = dt / n;
        let mm = env.mods.unwrap_or(Mods::NONE);
        let mut tw = 0.0;
        self.landed = false;
        self.settle = false;
        let mut i = 0.0;
        while i < n {
            self.servos(h, ctl, &mm);
            self.fuel_burn(env);
            let vb = Vector3::new(0.0, 0.0, -vc);
            let wb = Vector3::ZERO;
            self.main_rotor(h, &mm, vb, wb, z);
            self.tail_rotor(h, &mm, vb, wb);
            self.drivetrain(h, ctl, &mm, env);
            tw = self.thrust / (self.mass() * self.grav);
            i += 1.0;
        }
        self.agl = if z.is_finite() { max(0.0, z - 3.8) } else { 99.0 };
        tw
    }

    // ------------------------------------------------------------------------- controls (hydraulic servos)
    fn servos(&mut self, h: f64, ctl: &Ctl, mm: &Mods) {
        let r = if mm.hyd >= 1.0 { 6.0 } else { 0.9 };
        let k = if mm.hyd >= 1.0 { 1.0 } else { 0.75 };
        let mv = |cur: f64, t: f64| cur + clamp(t - cur, -r * h, r * h);
        let c = &mut self.c;
        c.coll = mv(c.coll, clamp(ctl.coll, 0.0, 1.0) * (if mm.hyd >= 1.0 { 1.0 } else { 0.9 }));
        c.lon = mv(c.lon, clamp(ctl.cy, -1.0, 1.0) * k);
        c.lat = mv(c.lat, clamp(ctl.cx, -1.0, 1.0) * k);
        c.ped = c.ped + clamp(clamp(ctl.pedal, -1.0, 1.0) - c.ped, -4.0 * h, 4.0 * h);
        self.coll = c.coll;
    }
    fn fuel_burn(&mut self, env: &Env) {
        self.fuel_flow = if !self.run {
            0.0
        } else if self.tune.t53_fuel {
            t53_fuel_flow(self.gas_p, &self.tune.air)
        } else {
            0.012 + self.gas_p * U::SFC
        };
        if let Some(f) = env.fuel {
            self.fuel_kg = U::FUEL_KG * clamp(f, 0.0, 100.0) / 100.0;
        }
    }

    // ------------------------------------------------------------------------- main rotor
    fn main_rotor(&mut self, h: f64, mm: &Mods, vb: Vector3, wb: Vector3, z_ground: f64) {
        let (xs, ys, zs) = shaft();
        let om = max(self.omega, 0.5);
        let vt = om * U::R;
        let wh = cross(wb, v3(U::HUB));
        let vh = vb.add(wh);
        let us = vh.dot(xs);
        let vs = vh.dot(ys);
        let ws = vh.dot(zs);
        let mx = us / vt;
        let my = vs / vt;
        let mu = m::hypot2(mx, my);
        self.mu = mu;
        let lc = -ws / vt + mx * self.tx + my * self.ty;
        let th0 = U::COLL_MIN + U::COLL_SPAN * self.c.coll;
        let th75 = th0 + 0.75 * U::TWIST;
        let lam = self.li + lc;
        self.lc = Some(lc);
        let mut ct = (U::SIGMA * U::A / 2.0)
            * (th0 * (1.0 / 3.0 + mu * mu / 2.0) + U::TWIST * (1.0 / 4.0 + mu * mu / 4.0) - lam / 2.0);
        let lon = -U::CYC_LON * self.c.lon + U::CYC_BIAS[0] + U::BAR_K * self.bx;
        let lat = U::CYC_LAT * self.c.lat + U::CYC_BIAS[1] + U::BAR_K * self.by;
        let a1 = mu * (8.0 / 3.0 * th0 + 2.0 * U::TWIST - 2.0 * lam) / (1.0 - mu * mu / 2.0);
        let a_ret = th75
            + max(0.0, lon + a1) * (if mx > 0.0 { 1.0 } else { 0.0 })
            + self.tune.ret_lam * m::atan2(lam, max(0.12, 0.75 - mu));
        let ct_max = U::SIGMA * (0.135 - 0.25 * mu * mu);
        self.a_ret = Some(a_ret);
        self.stall = max(sstep(U::STALL_A, U::STALL_A + 0.07, a_ret), sstep(ct_max * 0.9, ct_max * 1.2, ct));
        ct *= 1.0 - 0.18 * self.stall;
        // ground effect (Cheeseman-Bennett), fading with speed
        let lh = (ct.abs() / 2.0).sqrt() + 1e-4;
        let zr = max(z_ground, 0.55 * U::R);
        let ge = if z_ground.is_finite() {
            let a = U::R / (4.0 * zr);
            let b = mu / lh;
            a * a / (1.0 + b * b * 1.5)
        } else {
            0.0
        };
        self.ge = ge;
        // dynamic inflow
        self.li_t = inflow_target(ct, lc, mu) * (1.0 - ge) * 1.0;
        let tau = clamp(0.849 / (4.0 * max(0.02, lam.abs()) * om), 0.04, 0.35);
        self.li += (self.li_t - self.li) * min(1.0, h / tau);
        self.vrs = vrs_level(ct, lc, mu);
        self.etl = sstep(0.5, 1.6, mu / lh);
        if self.vrs > 0.05 {
            ct *= 1.0 - self.vrs * (0.1 + 0.12 * m::sin(self.t * 7.3) * m::sin(self.t * 2.9 + 1.0));
        }
        let ct_eff = ct * mm.lift;
        self.ct = ct_eff;
        self.thrust = ct_eff * self.tune.air.rho * AREA * vt * vt;
        // torque
        let cdm = 6.0 * ct.abs() / (U::SIGMA * U::A);
        let mtip = (vt + us.abs()) / self.tune.air.sound;
        let tip = max(0.0, mtip - self.tune.mach_dd);
        let cd = U::CD0 - 0.0216 * cdm
            + 0.4 * cdm * cdm
            + self.tune.mach_k * (tip * tip)
            + 0.02 * self.stall
            + 0.012 * (1.0 - mm.lift);
        let cq = ct * (self.tune.ind_k * self.li + lc) + U::SIGMA * cd / 8.0 * (1.0 + self.tune.prof_mu * mu * mu);
        self.q_rotor = cq * self.tune.air.rho * AREA * vt * vt * U::R;
        // tip-path plane
        let tf = 16.0 / (U::LOCK * om);
        let rt = om / U::OMEGA;
        let mut ttx = lon;
        let mut tty = lat;
        if mu > 1e-4 {
            let dx = mx / mu;
            let dy = my / mu;
            let kx = m::tan(m::atan2(mu, max(1e-4, lam.abs())) / 2.0);
            let b1 = (4.0 / 3.0 * mu * U::PRECONE + kx * self.li * 1.1) / (1.0 + mu * mu / 2.0);
            ttx += -a1 * dx - b1 * dy;
            tty += -a1 * dy + b1 * dx;
        }
        let p = wb.x;
        let q = wb.y;
        // heli-edge1: the rate-flapping gains (source 0.62 both: the expressions reduce to the JS's exactly)
        let gq = self.tune.flap_q + (0.62 - self.tune.flap_q) * self.etl;
        let gp = self.tune.flap_p + (0.62 - self.tune.flap_p) * self.etl;
        ttx += tf * q * gq - 0.55 * p / om;
        tty += -tf * p * gp - 0.55 * q / om;
        ttx -= 0.05 * self.stall;
        tty -= 0.035 * self.stall;
        let kf = min(1.0, h / max(0.02, tf));
        self.tx += (ttx - self.tx) * kf;
        self.ty += (tty - self.ty) * kf;
        let lean = m::hypot2(self.tx, self.ty);
        if lean > U::MAST_STOP {
            self.tx *= U::MAST_STOP / lean;
            self.ty *= U::MAST_STOP / lean;
            if ct.abs() < 0.0009 && rt > 0.5 {
                self.mast_bump += h;
            }
        }
        // stabilizer bar
        if rt > 0.3 {
            self.bx += (q - self.bx / U::BAR_TAU) * h;
            self.by += (-p - self.by / U::BAR_TAU) * h;
        } else {
            self.bx *= 0.98;
            self.by *= 0.98;
        }
        self.bx = clamp(self.bx, -0.35, 0.35);
        self.by = clamp(self.by, -0.35, 0.35);
    }

    // ------------------------------------------------------------------------- tail rotor (a fan)
    fn tail_rotor(&mut self, h: f64, mm: &Mods, vb: Vector3, wb: Vector3) {
        let om = max(self.omega * U::TR_RATIO, 1.0);
        let vtip = om * U::TR_R;
        let vt = cross(wb, v3(U::TR_HUB)).add(vb);
        let th = U::TR_PITCH0 - U::TR_PITCH_K * self.c.ped;
        let lc = vt.y / vtip;
        let mu = m::hypot2(vt.x, vt.z) / vtip;
        let tr_li = *self.tr_li.get_or_insert(0.05);
        let lam = tr_li + lc;
        let mut ct = (U::TR_SIGMA * U::A / 2.0) * (th * (1.0 / 3.0 + mu * mu / 2.0) - lam / 2.0);
        ct = clamp(ct, -0.018, 0.018);
        let tgt = inflow_target(ct, lc, mu);
        let tr_li = tr_li + (tgt - tr_li) * min(1.0, h / 0.03);
        self.tr_li = Some(tr_li);
        let live = if mm.tail > 0.0 { 1.0 } else { 0.0 };
        self.tail_t = (ct * self.tune.air.rho * TR_AREA * vtip * vtip * U::TR_BLOCK
            - U::TR_DAMP * vt.y * min(1.0, om / (U::OMEGA * U::TR_RATIO)))
            * mm.tail;
        let cdm = 6.0 * ct.abs() / (U::TR_SIGMA * U::A);
        let cq = ct * (1.15 * tr_li + lc) + U::TR_SIGMA * (0.009 + 0.4 * cdm * cdm) / 8.0 * (1.0 + 4.65 * mu * mu);
        self.q_tail = max(0.0, cq * self.tune.air.rho * TR_AREA * vtip * vtip * U::TR_R) * live * U::TR_RATIO;
    }

    // ------------------------------------------------------------------------- engine and drivetrain
    fn drivetrain(&mut self, h: f64, ctl: &Ctl, mm: &Mods, env: &Env) {
        let fuel_ok = env.fuel.is_none_or(|f| f > 0.0) && mm.engine_ok && ctl.fuel;
        let grip = clamp(ctl.throttle, 0.0, 1.0);
        let cutoff = grip < 0.02;
        if self.run && (!fuel_ok || cutoff) {
            self.run = false;
            self.ev(EventKind::Flameout);
        }
        self.starter = ctl.starter && self.n1 < 0.6;
        if !self.run && fuel_ok && !cutoff && self.n1 > 0.12 && (self.starter || self.n1 > 0.5) {
            self.run = true;
            self.lit = 4.0;
            self.hot_grip = Some(grip);
            self.ev(EventKind::Lightoff);
        }
        let g_idle = 0.18;
        let n1_grip = if grip <= g_idle {
            U::N1_IDLE * (0.9 + 0.1 * grip / g_idle)
        } else {
            U::N1_IDLE + (U::N1_MAX - U::N1_IDLE) * (grip - g_idle) / (1.0 - g_idle)
        };
        let n1c;
        if !self.run {
            n1c = if self.starter { 0.26 * min(1.0, ctl.starter_v) } else { 0.0 };
        } else if self.n1 < 0.4 && !self.starter {
            n1c = 0.33;
            self.hung = true;
        } else {
            self.hung = false;
            if ctl.gov_emer {
                n1c = n1_grip;
            } else {
                let e = (1.0 + (if truthy(ctl.beep) { ctl.beep } else { 0.0 })) - self.n2;
                let n2p = self.n2p.unwrap_or(self.n2);
                let dn2 = or0(self.dn2) + (((self.n2 - n2p) / h) - or0(self.dn2)) * min(1.0, h * 8.0);
                self.dn2 = Some(dn2);
                self.n2p = Some(self.n2);
                let hi = min(n1_grip, U::N1_MAX);
                let raw = self.n1i + e * 5.0 - dn2 * 1.2 + 0.04 * self.c.coll;
                n1c = clamp(raw, U::N1_IDLE, hi);
                if !((raw > hi && e > 0.0) || (raw < U::N1_IDLE && e < 0.0)) {
                    self.n1i = clamp(self.n1i + e * 2.2 * h, U::N1_IDLE, hi);
                }
            }
        }
        // gas producer
        let qk = if ctl.quick { 2.2 } else { 1.0 };
        if self.run && self.n1 >= 0.4 {
            self.n1 += clamp((n1c - self.n1) * 2.2, -0.28, 0.1) * h;
        } else if self.run {
            self.n1 += clamp((max(n1c, if self.starter { 0.45 } else { 0.33 }) - self.n1) * 0.35 * qk, -0.05, 0.05) * h;
        } else {
            self.n1 += (if n1c > 0.0 { (n1c - self.n1) * 0.22 * qk } else { -self.n1 * 0.12 }) * h;
        }
        self.n1 = max(0.0, self.n1);
        // power to the free turbine
        let gas = if self.run {
            U::P_MAX
                * (m::pow(max(0.0, (self.n1 - 0.68) / 0.32), 1.6) + 0.006 * sstep(0.12, 0.6, self.n1))
                * mm.power
                * (if ctl.gov_emer { 0.88 } else { 1.0 })
        } else {
            0.0
        };
        // native: the T53's power available falls with the air (fm-audit); source: untouched
        let gas = if self.tune.lapse {
            gas * self.tune.power * self.tune.air.delta * self.tune.air.theta.powf(self.tune.lapse_theta)
        } else {
            gas
        };
        self.gas_p = gas;
        let qe = gas / U::OMEGA * max(0.0, 2.0 - self.n2);
        // freewheel
        let q_load = self.q_rotor
            + self.q_tail
            + self.tune.acc_q * (self.omega / U::OMEGA)
            + (if mm.xmsn_ok { 0.0 } else { 9000.0 }) * m::sign(self.omega);
        let ir = U::I_ROTOR + U::I_TAIL_REF;
        let ie = U::I_ENG_REF;
        let qef = 60.0 * self.n2 + 450.0 * self.n2 * self.n2 + 400.0 * max(0.0, self.n2 - 1.08);
        let nr = self.omega / U::OMEGA;
        let engaged = self.n2 >= nr - 1e-4;
        let mut s = 0.0;
        if engaged {
            s = (ir * (qe - qef) + ie * q_load) / (ir + ie);
            if s < 0.0 {
                s = 0.0;
            }
        }
        self.clutch = engaged && s > 0.0;
        let om0 = self.omega;
        self.omega = max(0.0, self.omega + (s - q_load) / ir * h);
        if self.clutch {
            self.n2 = self.omega / U::OMEGA;
        } else {
            self.n2 = max(0.0, self.n2 + (qe - qef) / ie / U::OMEGA * h);
        }
        self.q_eng = s;
        self.torque = s / U::PSI_NM;
        self.driven = self.clutch && self.run;
        self.q_shaft = Some(self.q_rotor + U::I_ROTOR * (self.omega - om0) / h);
        // EGT
        let mut egt_t = if self.run {
            380.0 + 0.27 * gas / 1000.0 + (1.0 - mm.power) * 180.0 + (if self.hung { 380.0 } else { 0.0 })
        } else {
            20.0 + 150.0 * self.n1
        };
        if self.lit > 0.0 {
            self.lit -= h;
            egt_t = max(egt_t, 560.0 + 500.0 * max(0.0, self.hot_grip.unwrap_or(0.0) - 0.3));
        }
        self.egt += (egt_t - self.egt) * min(1.0, h * (if self.lit > 0.0 { 1.6 } else { 0.7 }));
        if self.egt > 760.0 {
            let mut hot = or0(self.hot_t) + h;
            if hot > 2.0 {
                hot = 0.0;
                self.hot_t = Some(hot);
                self.ev(EventKind::Overtemp);
            }
            self.hot_t = Some(hot);
        } else {
            self.hot_t = Some(0.0);
        }
        self.low_rpm = self.omega / U::OMEGA < 0.926 && (self.run || self.omega > 3.0);
    }

    // ------------------------------------------------------------------------- one substep
    fn sub(&mut self, h: f64, ctl: &Ctl, env: &Env) {
        let (xs, ys, zs) = shaft();
        self.t += h;
        let mm = env.mods.unwrap_or(Mods::NONE);
        let mass = self.mass();
        let [ixx, iyy, izz] = U::I;
        let g = self.grav;
        self.servos(h, ctl, &mm);
        self.fuel_burn(env);
        let iq = self.q.invert();
        let vb = to_f(self.vel.apply_quaternion(iq));
        let mut wb = to_f(self.w);
        if self.settle {
            self.settle_skids(env);
        }
        let hub_w = self.world_point(U::HUB);
        let g_hub = (env.ground_y)(hub_w.x, hub_w.z);
        let zg = hub_w.y - max(g_hub, -50.0);
        self.main_rotor(h, &mm, vb, wb, zg);
        self.tail_rotor(h, &mm, vb, wb);
        self.drivetrain(h, ctl, &mm, env);

        let mut fb = Vector3::ZERO;
        let mut mb = Vector3::ZERO;
        let hub = v3(U::HUB);
        // main rotor thrust along the tip-path-plane normal (+ in-plane H-force), applied at the hub
        let n = xs.multiply_scalar(self.tx).add_scaled_vector(ys, self.ty).add_scaled_vector(zs, -1.0).normalize();
        let mut f = n.multiply_scalar(self.thrust);
        let hv = vb.add(cross(wb, hub));
        let ip = hv.add_scaled_vector(zs, -hv.dot(zs));
        let ipl = ip.length();
        let vtm = max(self.omega, 1.0) * U::R;
        if ipl > 0.1 {
            f = f.add_scaled_vector(
                ip,
                -(U::SIGMA * self.tune.h_cd / 4.0) * self.mu * self.tune.air.rho * AREA * vtm * vtm / ipl,
            );
        }
        fb = fb.add(f);
        mb = mb.add(cross(hub, f));
        mb = mb.add_scaled_vector(zs, or0(self.q_shaft));
        // tail rotor thrust (+y pushes the tail right = nose left)
        let f = Vector3::new(0.0, self.tail_t, 0.0);
        fb = fb.add(f);
        mb = mb.add(cross(v3(U::TR_HUB), f));
        // fuselage (Talbot eqs 42-46), with rotor downwash on it at low speed
        let vlen = vb.length();
        let u = vb.x;
        let vv = vb.y;
        let vi = max(0.0, self.li) * max(self.omega, 1.0) * U::R;
        let wake = 1.0 - sstep(4.0, 18.0, m::hypot2(u, vv));
        let w = vb.z - 0.9 * vi * wake;
        let au = u.abs();
        use U::fus as F;
        let l1t = if au > 3.0 { F::L1 * w * w / au } else { 0.0 };
        let fs = self.tune.fs();
        // heli-edge1: D3 at speed (source: d3_fwd 1, D3 itself)
        let d3 = if self.tune.d3_fwd == 1.0 { F::D3 } else { F::D3 * (wake + (1.0 - wake) * self.tune.d3_fwd) };
        if fs == 1.0 {
            fb.x += u * (-self.tune.d1 * au + l1t);
            fb.y += vv * (-F::D2 * vv.abs() - F::Y1 * au);
            fb.z += w * (-d3 * w.abs() - F::L1 * au);
            mb.y += F::M1 * w * au * sstep(5.0, 15.0, au);
            mb.z += -F::N1 * vv * u * sstep(3.0, 10.0, au);
        } else {
            fb.x += u * (-self.tune.d1 * au + l1t) * fs;
            fb.y += vv * (-F::D2 * vv.abs() - F::Y1 * au) * fs;
            fb.z += w * (-d3 * w.abs() - F::L1 * au) * fs;
            mb.y += F::M1 * w * au * sstep(5.0, 15.0, au) * fs;
            mb.z += -F::N1 * vv * u * sstep(3.0, 10.0, au) * fs;
        }
        mb.z += -self.tune.yaw_damp * wb.z * (self.tune.yaw_base + wake) - 850.0 * wb.z * wb.z.abs();
        mb.x += -self.tune.roll_damp * wb.x;
        // synchronized elevator
        {
            let stab = v3(U::STAB_POS);
            let hv = vb.add(cross(wb, stab));
            let vh = m::hypot2(u, vv);
            let e = (vh - 11.0) / 6.0;
            let dw = vi * (0.9 * wake + 1.6 * m::exp(-(e * e)) + 1.4 * sstep(12.0, 30.0, vh));
            let wl = hv.z - dw;
            let ul = max(1.0, hv.x.abs());
            let inc = lerp_table(&SE_X, &SE_Y, -self.c.lon * 0.1638);
            let a = m::atan2(wl, ul) + inc;
            let v2 = ul * ul + wl * wl;
            let cl = if a.abs() < 0.3 { a } else { m::sign(a) * max(0.3 * (1.3 - a.abs()), 0.69 * m::sin(a).abs()) };
            let f = Vector3::new(0.0, 0.0, -U::STAB_H1 * v2 * cl * fs);
            fb = fb.add(f);
            mb = mb.add(cross(stab, f));
        }
        // vertical fin
        {
            let fin = v3(U::FIN_POS);
            let hv = vb.add(cross(wb, fin));
            let ul = max(1.0, hv.x.abs());
            let b = m::atan2(hv.y, ul);
            let v2 = ul * ul + hv.y * hv.y;
            let cl = (if b.abs() < 0.35 { b } else { m::sign(b) * 0.35 }) - U::FIN_CAMBER;
            let f = Vector3::new(0.0, -U::FIN_K1 * v2 * cl * sstep(2.0, 12.0, ul) * fs, 0.0);
            fb = fb.add(f);
            mb = mb.add(cross(fin, f));
        }
        self.nz = -fb.z / (mass * g);
        // ground: skids
        let mut fw = Vector3::ZERO;
        let mut tw = Vector3::ZERO;
        self.contact(h, env, &mm, mass, iq, wb, &mut fw, &mut tw);
        if let Some(ext) = env.ext {
            ext(h, self, &mut fw, &mut tw);
        }
        // integrate: translation in world, rotation in body (Euler's equations)
        let mut f = from_f(fb).apply_quaternion(self.q).add(fw);
        f.y -= mass * g;
        self.vel = self.vel.add_scaled_vector(f, h / mass);
        self.pos = self.pos.add_scaled_vector(self.vel, h);
        let r = to_f(tw.apply_quaternion(iq));
        mb = mb.add(r);
        let (p, q, r) = (wb.x, wb.y, wb.z);
        wb.x += (mb.x + (iyy - izz) * q * r) / ixx * h;
        wb.y += (mb.y + (izz - ixx) * p * r) / iyy * h;
        wb.z += (mb.z + (ixx - iyy) * p * q) / izz * h;
        self.w = from_f(wb);
        let ang = self.w.length() * h;
        if ang > 1e-9 {
            let dq = Quaternion::from_axis_angle(self.w.normalize(), ang);
            self.q = self.q.multiply(dq).normalize();
        }
        // read-outs
        self.ias = m::hypot2(vb.x, vb.y) * KT;
        self.slip = clamp(vb.y / max(5.0, vlen) * 2.5 + (-fb.y / (mass * g)) * 0.0, -1.0, 1.0);
        self.alt = self.pos.y;
        self.vib = min(
            1.0,
            0.15 * self.stall
                + 0.5 * self.vrs
                + mm.vib
                + (if self.etl > 0.2 && self.etl < 0.8 { 0.08 } else { 0.0 })
                + max(0.0, self.mu - 0.22) * 2.0,
        );
        self.rotor_strike(env);
    }

    // ------------------------------------------------------------------------- skids
    /// `groundAt`: the ground under (x, z) now (a deck that climbs has moved on since groundY was sampled).
    fn ground_at(&self, env: &Env, x: f64, z: f64) -> f64 {
        let g = (env.ground_y)(x, z);
        let Some(sv_fn) = env.surf_vel else { return g };
        if !truthy(self.t_step) {
            return g;
        }
        match sv_fn(x, z) {
            Some(sv) if truthy(sv.vy) => g + sv.vy * self.t_step,
            _ => g,
        }
    }
    fn surface_vel(env: &Env, x: f64, z: f64) -> Vector3 {
        match env.surf_vel.and_then(|f| f(x, z)) {
            Some(sv) => Vector3::new(
                sv.vx + sv.w * (z - sv.cz),
                if truthy(sv.vy) { sv.vy } else { 0.0 },
                sv.vz - sv.w * (x - sv.cx),
            ),
            None => Vector3::ZERO,
        }
    }
    fn settle_skids(&mut self, env: &Env) {
        self.settle = false;
        let mut g = -1e9;
        for [x, y] in U::SKIDS {
            let p = self.world_point([x, y, U::SKID_Z]);
            g = max(g, (env.ground_y)(p.x, p.z));
        }
        self.pos.y = g + U::SKID_Z - 0.035;
        self.vel = Self::surface_vel(env, self.pos.x, self.pos.z);
        self.landed = true;
        self.was_down = true;
        self.skid_slip = [[0.0; 2]; 6];
    }
    /// `effMass`: the mass a push along d at lever r (world) feels.
    fn eff_mass(r: Vector3, d: Vector3, mass: f64, iq: Quaternion) -> f64 {
        let emb = to_f(r.cross(d).apply_quaternion(iq));
        let [ixx, iyy, izz] = U::I;
        1.0 / (1.0 / mass + emb.x * emb.x / ixx + emb.y * emb.y / iyy + emb.z * emb.z / izz)
    }
    #[allow(clippy::too_many_arguments)]
    fn contact(
        &mut self,
        h: f64,
        env: &Env,
        mm: &Mods,
        mass: f64,
        iq: Quaternion,
        wb: Vector3,
        fw: &mut Vector3,
        tw: &mut Vector3,
    ) {
        let ow = from_f(wb).apply_quaternion(self.q);
        let k = 160000.0;
        let c = 14000.0;
        let tol = mm.skid_tol;
        let mut n = 0.0;
        let mut nsum = 0.0;
        let mut first: Option<(f64, f64)> = None;
        let mut gmin = 1e9;
        let mut fwd = self.forward();
        fwd.y = 0.0;
        if fwd.length_sq() < 1e-6 {
            fwd = Vector3::new(0.0, 0.0, -1.0);
        }
        fwd = fwd.normalize();
        let lat = Vector3::new(-fwd.z, 0.0, fwd.x);
        for i in 0..U::SKIDS.len() {
            let [sx, sy] = U::SKIDS[i];
            let r = from_f(Vector3::new(sx, sy, U::SKID_Z)).apply_quaternion(self.q);
            let p = r.add(self.pos);
            let gy = self.ground_at(env, p.x, p.z);
            let pen = gy - p.y;
            gmin = min(gmin, -pen);
            if pen <= 0.0 {
                self.skid_slip[i] = [0.0, 0.0];
                continue;
            }
            if (env.water)(p.x, p.z) {
                self.ev(EventKind::Water);
                self.dead = Some(Dead::Water);
                return;
            }
            let w = ow.cross(r).add(self.vel).sub(Self::surface_vel(env, p.x, p.z));
            if first.is_none() {
                first = Some((w.y, m::hypot2(w.x, w.z)));
            }
            let mut nf = k * min(pen, 0.25) - c * w.y * (if w.y < 0.0 { 1.0 } else { 0.3 })
                + (if pen > 0.25 { 2e6 * (pen - 0.25) } else { 0.0 });
            nf = max(0.0, nf);
            n += 1.0;
            nsum += nf;
            let vl = w.dot(fwd);
            let vs = w.dot(lat);
            let share = nf / max(max(nf, or0(self.nsum)), 1.0) * 0.5 / h;
            self.skid_slip[i][0] += vl * h;
            self.skid_slip[i][1] += vs * h;
            let fl = -(vl + self.skid_slip[i][0] * 6.0) * Self::eff_mass(r, fwd, mass, iq) * share;
            let fs = -(vs + self.skid_slip[i][1] * 6.0) * Self::eff_mass(r, lat, mass, iq) * share;
            let ml = 0.45 * nf;
            let ms = 0.7 * nf;
            if fl.abs() > ml {
                self.skid_slip[i][0] = 0.0;
            }
            if fs.abs() > ms {
                self.skid_slip[i][1] = 0.0;
            }
            let f = Vector3::new(0.0, nf, 0.0)
                .add_scaled_vector(fwd, clamp(fl, -ml, ml))
                .add_scaled_vector(lat, clamp(fs, -ms, ms));
            *fw = fw.add(f);
            *tw = tw.add(r.cross(f));
        }
        self.agl = max(0.0, gmin);
        self.contacts = n;
        self.nsum = Some(nsum);
        let up = self.up().y;
        let tilt = m::acos(clamp(up, -1.0, 1.0));
        if truthy(n) && !self.was_down {
            if let Some((vy, hs)) = first {
                if vy < -8.0 * tol || hs > 14.0 * tol || tilt > 0.7 {
                    self.ev(EventKind::Crash);
                    self.dead = Some(Dead::Crash);
                    return;
                }
                let e = if vy < -4.5 * tol || hs > 9.0 * tol || tilt > 0.42 {
                    EventKind::Hardland
                } else {
                    EventKind::Land
                };
                self.events.push(Event { e, vy: Some(vy), hs: Some(hs) });
            }
        }
        if truthy(n) && tilt > 0.75 {
            self.ev(EventKind::Crash);
            self.dead = Some(Dead::Crash);
            return;
        }
        self.was_down = n > 0.0;
        let wt = mass * self.grav;
        self.landed =
            n >= 2.0 && nsum > 0.08 * wt && self.vel.distance_to(Self::surface_vel(env, self.pos.x, self.pos.z)) < 2.5;
        // the tail stinger and the nose
        let p = self.world_point(U::TAIL_SKID);
        let g_t = self.ground_at(env, p.x, p.z);
        if p.y < g_t - 0.25 {
            let mis = self.vel.length() > 2.0 || self.attitude().0 > 0.15;
            if mis && self.tail_hit != Some(true) {
                self.tail_hit = Some(true);
                self.ev(EventKind::Tailstrike);
            }
            self.pos.y += min(0.05, g_t - 0.25 - p.y);
            if self.vel.y < 0.0 {
                self.vel.y *= 0.5;
            }
        } else if p.y > g_t {
            self.tail_hit = Some(false);
        }
        let p = self.world_point(U::NOSE);
        if p.y < self.ground_at(env, p.x, p.z) - 0.3 {
            self.ev(EventKind::Crash);
            self.dead = Some(Dead::Crash);
        }
    }
    /// The blade tips (on the tip-path plane) touching the ground.
    fn rotor_strike(&mut self, env: &Env) {
        if self.omega < 3.0 {
            return;
        }
        let (xs, ys, zs) = shaft();
        let hub = self.world_point(U::HUB);
        let n = xs.multiply_scalar(self.tx).add_scaled_vector(ys, self.ty).add_scaled_vector(zs, -1.0).normalize();
        let mut a = 0.0;
        while a < 6.28 {
            let e = Vector3::new(m::cos(a), m::sin(a), 0.0);
            let e = e.add_scaled_vector(n, -e.dot(n)).normalize();
            let w = from_f(e.multiply_scalar(U::R)).apply_quaternion(self.q).add(hub);
            if w.y < (env.ground_y)(w.x, w.z) {
                self.ev(EventKind::Rotor);
                self.dead = Some(Dead::Rotor);
                return;
            }
            a += 0.785;
        }
    }
}
