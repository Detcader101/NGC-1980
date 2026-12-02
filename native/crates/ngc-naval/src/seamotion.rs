//! `game/js/units/naval/seamotion.js`: ship motion in a seaway (heave, pitch and roll from a random sea, heel in
//! turns, trim with speed) and the ONE live sea the game draws and every ship rides.
//!
//! The sea is a Bretschneider spectrum cut into regular wave components with random phases and a cos^2 spread of
//! directions ([`make_sea`], [`retune_sea`]); its clock ([`advance_sea`]) runs every component's phase, and
//! [`sea_elevation`] is the surface height (and slope) at a world point at the game's 0.44 scale. A ship's motion
//! ([`ShipMotion`]) is the analytic steady state of a damped oscillator per degree of freedom driven at the encounter
//! frequency; with a position it reads its phases off the live surface there.
//!
//! The JS sea object is shared by reference between the war, the weather and every ship; here the [`Sea`] is a value
//! the caller owns and passes to [`ShipMotion::step`] (the JS `mo.sea`).

use ngc_core::jsmath;
use std::f64::consts::PI;

/// One row of `SEA_STATES` (WMO code 3700 heights, NATO / Bales modal periods).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaStateRow {
    pub ss: f64,
    pub hs: f64,
    pub tp: f64,
    pub name: &'static str,
}

/// `SEA_STATES`.
pub const SEA_STATES: [SeaStateRow; 8] = [
    SeaStateRow { ss: 0.0, hs: 0.0, tp: 4.0, name: "CALM (GLASSY)" },
    SeaStateRow { ss: 1.0, hs: 0.05, tp: 4.5, name: "CALM (RIPPLED)" },
    SeaStateRow { ss: 2.0, hs: 0.3, tp: 6.3, name: "SMOOTH" },
    SeaStateRow { ss: 3.0, hs: 0.88, tp: 7.5, name: "SLIGHT" },
    SeaStateRow { ss: 4.0, hs: 1.88, tp: 8.8, name: "MODERATE" },
    SeaStateRow { ss: 5.0, hs: 3.25, tp: 9.7, name: "ROUGH" },
    SeaStateRow { ss: 6.0, hs: 5.0, tp: 12.4, name: "VERY ROUGH" },
    SeaStateRow { ss: 7.0, hs: 7.5, tp: 15.0, name: "HIGH" },
];
const NSTATES: f64 = 8.0;
pub const G: f64 = 9.81;
pub const TAU: f64 = PI * 2.0;

/// A ship's hydrostatics and dynamics (`SHIPS[...]`): waterline length, beam, draft (m), natural periods (s), damping
/// ratios, the turn-heel factor (KG - T/2) / GM, and game metres per real metre (heave only).
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipParams {
    pub L: f64,
    pub B: f64,
    pub T: f64,
    pub TnH: f64,
    pub TnP: f64,
    pub TnR: f64,
    pub zH: f64,
    pub zP: f64,
    pub zR: f64,
    pub kh: f64,
    pub scale: f64,
}

/// `SHIPS.albatross`: Midway class after SCB-101.66.
pub const ALBATROSS: ShipParams = ShipParams {
    L: 274.0,
    B: 36.9,
    T: 10.8,
    TnH: 7.6,
    TnP: 7.2,
    TnR: 19.0,
    zH: 0.35,
    zP: 0.32,
    zR: 0.06,
    kh: 2.0,
    scale: 120.0 / 274.0,
};
/// `SHIPS.kraken`: Gerald R. Ford class.
pub const KRAKEN: ShipParams = ShipParams {
    L: 317.0,
    B: 41.0,
    T: 12.0,
    TnH: 8.2,
    TnP: 7.8,
    TnR: 22.0,
    zH: 0.35,
    zP: 0.32,
    zR: 0.06,
    kh: 2.0,
    scale: 120.0 / 317.0,
};
/// `SHIPS.leviathan`: the RUNAWAY railgun monitor (game size = real size).
pub const LEVIATHAN: ShipParams = ShipParams {
    L: 92.0,
    B: 16.0,
    T: 4.5,
    TnH: 4.6,
    TnP: 4.4,
    TnR: 9.5,
    zH: 0.32,
    zP: 0.3,
    zR: 0.14,
    kh: 1.6,
    scale: 1.0,
};
/// `SHIPS.container`: the autonomous feeder (Yara Birkeland).
pub const CONTAINER: ShipParams = ShipParams {
    L: 76.0,
    B: 14.8,
    T: 6.0,
    TnH: 5.0,
    TnP: 4.8,
    TnR: 11.0,
    zH: 0.3,
    zP: 0.3,
    zR: 0.07,
    kh: 1.4,
    scale: 1.0,
};

/// `SHIPS[name]`, in the JS's key order.
pub const SHIPS: [(&str, ShipParams); 4] =
    [("albatross", ALBATROSS), ("kraken", KRAKEN), ("leviathan", LEVIATHAN), ("container", CONTAINER)];
pub fn ship_params(name: &str) -> Option<ShipParams> {
    SHIPS.iter().find(|(n, _)| *n == name).map(|(_, p)| *p)
}

/// `SEA_GAME_SCALE`: the live sea is drawn at the ALBATROSS's 0.44 scale (heights and wavelengths), real periods.
pub const SEA_GAME_SCALE: f64 = 120.0 / 274.0;

#[inline]
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-4 { 1.0 - x * x / 6.0 } else { jsmath::sin(x) / x }
}
#[inline]
fn slope_avg(x: f64) -> f64 {
    if x.abs() < 0.02 {
        return 1.0 - x * x / 10.0;
    }
    3.0 * (jsmath::sin(x) - x * jsmath::cos(x)) / (x * x * x)
}
/// `clamp(v, a, b) = Math.min(b, Math.max(a, v))`.
#[inline]
pub(crate) fn clamp(v: f64, a: f64, b: f64) -> f64 {
    jsmath::min(b, jsmath::max(a, v))
}

/// The naval modules' generator (seamotion.js, seaweather.js, navkit.js `rng`): an LCG,
/// `s = (Math.imul(s, 1664525) + 1013904223) >>> 0`, returning `s / 2^32`; seeded `(seed >>> 0) || 1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lcg {
    pub s: u32,
}
impl Lcg {
    pub fn new(seed: f64) -> Lcg {
        let s = jsmath::to_uint32(seed);
        Lcg { s: if s == 0 { 1 } else { s } }
    }
    #[inline]
    pub fn draw(&mut self) -> f64 {
        // imul gives the low 32 bits of the product; adding 1013904223 as a double and taking >>> 0 is the same
        // sum modulo 2^32
        self.s = self.s.wrapping_mul(1664525).wrapping_add(1013904223);
        self.s as f64 / 4294967296.0
    }
}

/// `spectrum(w, hs, tp)`: the Bretschneider spectral density S(w).
pub fn spectrum(w: f64, hs: f64, tp: f64) -> f64 {
    let wp = TAU / tp;
    5.0 / 16.0 * hs * hs * jsmath::pow(wp, 4.0) / jsmath::pow(w, 5.0) * jsmath::exp(-1.25 * jsmath::pow(wp / w, 4.0))
}

/// A regular wave component. `u`, `th`, `ph0` are its draws (kept so a retune moves the same sea); `ph` its running
/// phase; `w` rad/s, `k` the real wavenumber, `kg` the game one, `a` the real amplitude, `dir` where it travels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Comp {
    pub i: usize,
    pub u: f64,
    pub th: f64,
    pub ph0: f64,
    pub ph: f64,
    pub w: f64,
    pub k: f64,
    pub kg: f64,
    pub a: f64,
    pub dir: f64,
    pub dx: f64,
    pub dz: f64,
}

/// The sea (`makeSea`'s object). `all` is the JS `sea._all`; `sea.comps` is `all` once retuned, or empty for a sea
/// made glassy (`live == false`: makeSea at Hs 0 drops them; the next retune brings them back).
#[derive(Clone, Debug, PartialEq)]
pub struct Sea {
    pub ss: f64,
    pub hs: f64,
    pub tp: f64,
    pub name: &'static str,
    pub dir: f64,
    pub n: usize,
    pub all: Vec<Comp>,
    pub live: bool,
    pub t: f64,
}

impl Sea {
    /// `sea.comps`.
    #[inline]
    pub fn comps(&self) -> &[Comp] {
        if self.live { &self.all } else { &[] }
    }
}

/// `seaRow(ss)`: the table row for a fractional state (Hs and Tp interpolated, the nearest state's name).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaRow {
    pub hs: f64,
    pub tp: f64,
    pub name: &'static str,
}
pub fn sea_row(ss: f64) -> SeaRow {
    let s = clamp(ss, 0.0, NSTATES - 1.0);
    let i = jsmath::min(NSTATES - 2.0, s.floor());
    let f = s - i;
    let a = SEA_STATES[i as usize];
    let b = SEA_STATES[i as usize + 1];
    SeaRow {
        hs: a.hs + (b.hs - a.hs) * f,
        tp: a.tp + (b.tp - a.tp) * f,
        name: SEA_STATES[jsmath::round(s) as usize].name,
    }
}

/// `makeSea(ss = 3, dir = 0, seed = 1, n = 14, spread = true)`.
pub fn make_sea(ss: f64, dir: f64, seed: f64, n: usize, spread: bool) -> Sea {
    let mut r = Lcg::new(seed);
    let mut comps = Vec::with_capacity(n);
    for i in 0..n {
        let u = r.draw();
        // cos^2 spreading: sample the angle with rejection
        let mut th = 0.0;
        if spread {
            loop {
                th = (r.draw() - 0.5) * PI;
                if r.draw() <= jsmath::pow(jsmath::cos(th), 2.0) {
                    break;
                }
            }
        }
        let ph0 = r.draw() * TAU;
        comps.push(Comp { i, u, th, ph0, ph: ph0, w: 0.0, k: 0.0, kg: 0.0, a: 0.0, dir: 0.0, dx: 0.0, dz: 1.0 });
    }
    let mut sea = Sea { ss: 0.0, hs: 0.0, tp: 0.0, name: "", dir, n, all: comps, live: true, t: 0.0 };
    retune_sea(&mut sea, ss, dir);
    if sea.hs <= 0.0 {
        sea.live = false; // a glassy sea: nothing to excite (the comps stay reachable for retuneSea)
    }
    sea
}

/// `retuneSea(sea, ss, dir = sea.dir)`: move a sea to another (fractional) state and main direction, keeping each
/// component's running phase. Pass `sea.dir` for the JS default.
pub fn retune_sea(sea: &mut Sea, ss: f64, dir: f64) {
    let s = sea_row(ss);
    let n = sea.all.len() as f64;
    sea.ss = clamp(ss, 0.0, NSTATES - 1.0);
    sea.hs = s.hs;
    sea.tp = s.tp;
    sea.name = s.name;
    sea.dir = dir;
    let wp = TAU / s.tp;
    let w0 = 0.45 * wp;
    let w1 = 2.6 * wp;
    let dw = (w1 - w0) / n;
    let mut m0 = 0.0;
    for c in sea.all.iter_mut() {
        c.w = w0 + (c.i as f64 + 0.3 + 0.4 * c.u) * dw;
        c.a = if s.hs > 0.0 { (2.0 * spectrum(c.w, s.hs, s.tp) * dw).sqrt() } else { 0.0 };
        c.k = c.w * c.w / G;
        c.kg = c.k / SEA_GAME_SCALE;
        c.dir = dir + c.th;
        c.dx = -jsmath::sin(c.dir);
        c.dz = -jsmath::cos(c.dir);
        m0 += c.a * c.a / 2.0;
    }
    // renormalise so the discretised sea has exactly the table's Hs (4 sqrt(m0))
    if m0 > 0.0 {
        let f = s.hs / (4.0 * m0.sqrt());
        for c in sea.all.iter_mut() {
            c.a *= f;
        }
    }
    sea.live = true;
}

/// `advanceSea(sea, dt)`: the sea's clock (every component, live or not).
pub fn advance_sea(sea: &mut Sea, dt: f64) {
    sea.t += dt;
    for c in sea.all.iter_mut() {
        c.ph += c.w * dt;
        if c.ph > 1e4 {
            c.ph -= TAU * (c.ph / TAU).floor();
        }
    }
}

/// The slope `seaElevation` writes into `out`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeaSlope {
    pub e: f64,
    pub sx: f64,
    pub sz: f64,
}

/// `seaElevation(sea, x, z)`: the surface height (game m above y = 0) at a world point.
pub fn sea_elevation(sea: &Sea, x: f64, z: f64) -> f64 {
    let mut e = 0.0;
    for c in sea.comps() {
        let ph = c.ph - c.kg * (c.dx * x + c.dz * z);
        let a = c.a * SEA_GAME_SCALE;
        e += a * jsmath::cos(ph);
    }
    e
}

/// `seaElevation(sea, x, z, out)`: the height and its slope.
pub fn sea_elevation_slope(sea: &Sea, x: f64, z: f64) -> SeaSlope {
    let (mut e, mut sx, mut sz) = (0.0, 0.0, 0.0);
    for c in sea.comps() {
        let ph = c.ph - c.kg * (c.dx * x + c.dz * z);
        let a = c.a * SEA_GAME_SCALE;
        e += a * jsmath::cos(ph);
        let s = a * jsmath::sin(ph) * c.kg;
        sx += s * c.dx;
        sz += s * c.dz;
    }
    SeaSlope { e, sx, sz }
}

/// The motion of one ship (`createShipMotion`): heave (game m), pitch (rad, bow up +), roll (rad, starboard up +),
/// their rates, the turn heel and the speed trim; `ph` the per-component encounter phases; `r` the generator
/// setSea draws from (seeded `seed * 7919 + 13`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShipMotion {
    pub p: ShipParams,
    pub heave: f64,
    pub pitch: f64,
    pub roll: f64,
    pub v_heave: f64,
    pub v_pitch: f64,
    pub v_roll: f64,
    pub heel: f64,
    pub trim: f64,
    pub t: f64,
    pub ph: Vec<f64>,
    pub r: Lcg,
}

impl ShipMotion {
    /// `createShipMotion(P, sea, seed = 1)`.
    pub fn new(p: ShipParams, sea: &Sea, seed: f64) -> ShipMotion {
        let mut mo = ShipMotion {
            p,
            heave: 0.0,
            pitch: 0.0,
            roll: 0.0,
            v_heave: 0.0,
            v_pitch: 0.0,
            v_roll: 0.0,
            heel: 0.0,
            trim: 0.0,
            t: 0.0,
            ph: Vec::new(),
            r: Lcg::new(seed * 7919.0 + 13.0),
        };
        mo.set_sea(sea);
        mo
    }

    /// `mo.setSea(s)`: new encounter phases (one draw per component of `s._all || s.comps`).
    pub fn set_sea(&mut self, sea: &Sea) {
        let r = &mut self.r;
        self.ph = sea.all.iter().map(|c| c.ph0 + r.draw() * TAU).collect();
    }

    /// `mo.step(dt, U = 0, yaw = 0, yawRate = 0, x, z)`. `at`: the ship's position on the live sea (its phases are
    /// read off the surface there); `None` integrates the encounter frequency.
    pub fn step(&mut self, sea: &Sea, dt: f64, u: f64, yaw: f64, yaw_rate: f64, at: Option<(f64, f64)>) {
        let p = self.p;
        self.t += dt;
        let l = p.L * 0.7;
        let b = p.B * 0.8;
        let smith = p.T; // effective waterplane: the ends are fine, so less cancellation than a rectangle
        let z_r = p.zR + 0.004 * u.abs() / p.scale; // roll damping grows with speed
        let (mut h, mut pp, mut ro, mut vh, mut vp, mut vr) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let wn_h = TAU / p.TnH;
        let wn_p = TAU / p.TnP;
        let wn_r = TAU / p.TnR;
        for (i, c) in sea.comps().iter().enumerate() {
            let mu = c.dir - yaw;
            let cm = jsmath::cos(mu);
            let sm = jsmath::sin(mu);
            // ship speed in REAL m/s
            let ur = u / p.scale;
            let we = c.w - c.k * ur * cm; // following seas stretch it, head seas shorten it
            match at {
                Some((x, z)) => self.ph[i] = c.ph - c.kg * (c.dx * x + c.dz * z),
                None => self.ph[i] += we * dt,
            }
            let att = jsmath::exp(-c.k * smith * 0.5); // pressure falls off with depth (Smith correction)
            let x_l = c.k * l * cm / 2.0;
            let x_b = c.k * b * sm / 2.0;
            let f_h = c.a * sinc(x_l) * sinc(x_b) * att;
            let f_p = c.k * c.a * cm * slope_avg(x_l) * sinc(x_b) * att;
            let f_r = c.k * c.a * sm * slope_avg(x_b) * sinc(x_l) * att;
            let q_h = we.abs() / wn_h;
            let re_h = 1.0 - q_h * q_h;
            let im_h = 2.0 * p.zH * q_h;
            let g_h = 1.0 / jsmath::hypot2(re_h, im_h);
            let l_h = jsmath::atan2(im_h, re_h);
            let q_p = we.abs() / wn_p;
            let re_p = 1.0 - q_p * q_p;
            let im_p = 2.0 * p.zP * q_p;
            let g_p = 1.0 / jsmath::hypot2(re_p, im_p);
            let l_p = jsmath::atan2(im_p, re_p);
            let q_r = we.abs() / wn_r;
            let re_r = 1.0 - q_r * q_r;
            let im_r = 2.0 * z_r * q_r;
            let g_r = 1.0 / jsmath::hypot2(re_r, im_r);
            let l_r = jsmath::atan2(im_r, re_r);
            let ph = self.ph[i];
            h += f_h * g_h * jsmath::cos(ph - l_h);
            vh -= f_h * g_h * we * jsmath::sin(ph - l_h);
            pp += f_p * g_p * jsmath::sin(ph - l_p);
            vp += f_p * g_p * we * jsmath::cos(ph - l_p);
            ro += f_r * g_r * jsmath::sin(ph - l_r + 0.7);
            vr += f_r * g_r * we * jsmath::cos(ph - l_r + 0.7);
        }
        // steady heel in a turn (outward), first-order lag ~ a quarter roll period; trim bow-up a little with speed
        let ur = u / p.scale;
        let heel_want = clamp(-jsmath::atan(ur * yaw_rate / G * p.kh), -0.11, 0.11);
        self.heel += (heel_want - self.heel) * (1.0 - jsmath::exp(-dt / (p.TnR * 0.25)));
        self.trim = 0.00001 * ur * ur;
        self.heave = h * p.scale;
        self.v_heave = vh * p.scale;
        self.pitch = pp + self.trim;
        self.v_pitch = vp;
        self.roll = ro + self.heel;
        self.v_roll = vr;
    }
}

/// `shipPointY(py, heave, pitch, roll, lx, ly, lz)`: world y of a point in the ship's frame (x starboard, y up from
/// the waterline, z aft) for a ship at waterline height `py`, mesh rotation 'YXZ' = (pitch, yaw, roll).
pub fn ship_point_y(py: f64, heave: f64, pitch: f64, roll: f64, lx: f64, ly: f64, lz: f64) -> f64 {
    let y1 = lx * jsmath::sin(roll) + ly * jsmath::cos(roll);
    py + heave + y1 * jsmath::cos(pitch) - lz * jsmath::sin(pitch)
}

/// `shipPointVY(...)`: its vertical velocity (what a landing gear feels on a deck).
pub fn ship_point_vy(v_heave: f64, pitch: f64, roll: f64, v_pitch: f64, v_roll: f64, lx: f64, ly: f64, lz: f64) -> f64 {
    let y1 = lx * jsmath::sin(roll) + ly * jsmath::cos(roll);
    let dy1 = (lx * jsmath::cos(roll) - ly * jsmath::sin(roll)) * v_roll;
    v_heave + dy1 * jsmath::cos(pitch) - y1 * jsmath::sin(pitch) * v_pitch - lz * jsmath::cos(pitch) * v_pitch
}
