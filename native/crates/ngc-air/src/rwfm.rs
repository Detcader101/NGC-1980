//! RUNAWAY aircraft: port of `game/js/units/air/rwfm.js`. The RW-4 SHRIKE (fictional fighter drone: one engine, no
//! reheat, an 11 g NDI law) and the MQ-9 REAPER (a turboprop UAV, `engineFn` in place of the turbofans) on the
//! parametric airframe, and the SHAHED-style one-way drone: a point-mass sim and its autopilot. Numbers and tags are
//! in the JS file.

use crate::airframe::{
    Aero, Airframe, Ctl, DECKOPS, EngParams, Fcs, Kind, Mods, Params, Stores, Surfaces3, atm, clamp, rho_at,
};
use crate::tomcat::Store;
use crate::{max, min};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;

// --------------------------------------------------------------------------------------------- RW-4 SHRIKE (FICTIONAL)
pub const SHRIKE_EMPTY: f64 = 4300.0;
pub const SHRIKE_STATIONS: [(&str, [f64; 3]); 3] =
    [("L", [-0.7, -0.55, -0.4]), ("R", [0.7, -0.55, -0.4]), ("gun", [0.0, -0.15, -5.6])];
pub const SHRIKE_AERO: Aero = Aero {
    CL0: 0.02,
    CLA: 4.1,
    CLMAX: 1.75,
    CLMIN: -1.1,
    DCL_FLAP: 0.3,
    DCL_LEF: 0.12,
    CLDE: -0.3,
    CD0: 0.017,
    KIND: 0.14,
    WAVE: 0.05,
    MW0: 0.86,
    MW1: 1.05,
    CD_GEAR: 0.02,
    CD_FLAP: 0.03,
    CD_LEF: 0.004,
    CD_BRAKE: 0.05,
    CD_STORE: 0.001,
    SEP0: 0.58,
    SEPF: 0.02,
    SEP1: 0.9,
    CMA: -0.22,
    CMQ: -5.0,
    CMDE: 0.9,
    CM0: 0.005,
    CLB: -0.08,
    CLP: -0.3,
    CLR: 0.1,
    CLDA: 0.32,
    CLDR: -0.01,
    CNB: 0.1,
    CNP: -0.03,
    CNR: -0.3,
    CNDA: -0.008,
    CNDA_A: 0.0,
    CNDR: 0.08,
    CYB: -0.8,
    CYDR: -0.14,
    LIM: Surfaces3 { stab: 0.45, ail: 0.45, rud: 0.5 },
    RATE: Surfaces3 { stab: 1.4, ail: 3.0, rud: 2.0 },
};
/// `SHRIKE_AF` (with `FUEL_X` when given).
pub fn shrike_params(fuel_x: Option<f64>) -> Params {
    Params {
        name: "SHRIKE",
        kind: Kind::Shrike,
        empty: SHRIKE_EMPTY,
        fuel_max: 1500.0,
        gun_max: 90.0,
        s: 24.0,
        b: 8.2,
        c: 3.6,
        i: [8500.0, 38000.0, 44000.0],
        tmil: 39000.0,
        tab: 39000.0,
        gear: [[0.0, -1.55, -3.4], [-1.3, -1.55, 0.6], [1.3, -1.55, 0.6]],
        k: [120000.0, 220000.0, 220000.0],
        damp: [26000.0, 45000.0, 45000.0],
        stroke: 0.3,
        hook_tip: [0.0, -1.4, 5.2],
        hull: vec![
            [0.0, -0.1, -6.2],
            [0.0, -0.6, 0.0],
            [0.0, -0.3, 5.2],
            [-4.1, 0.0, 2.6],
            [4.1, 0.0, 2.6],
            [-1.6, 1.4, 4.6],
            [1.6, 1.4, 4.6],
        ],
        vne_gear: 120.0,
        neng: 1,
        eng_y: 0.0,
        rest_h: 1.5,
        cat_stab: 0.1,
        n_over: 14.0,
        n_break: 18.0,
        fuel_x,
        deck: DECKOPS,
        aero: SHRIKE_AERO,
        eng: EngParams {
            idle: 0.68,
            span: 0.32,
            thr_mil: 0.8,
            thr_ab: 2.0,
            ab_span: 1.0,
            up_lo: 0.12,
            up_hi: 0.25,
            dn: 0.3,
            ff_idle: 0.05,
            ff_mil: 0.75,
            ff_ab: 0.0,
            ab_delay: 0.0,
            ab_rate: 0.0,
            ram_ab: 0.0,
        },
        fcs: Fcs::Ndi { nmax: 11.0, nmax_pa: 4.0, nmin: -4.0, nmin_pa: -1.0, alim: 0.6, alim_pa: 0.4, pmax: 6.0 },
    }
}
/// `SHRIKE_AF.initStores()`: two AAMs in the bay.
pub fn shrike_init_stores() -> Stores {
    Stores::List(vec![Store { w: "aam", st: "L".into(), on: true }, Store { w: "aam", st: "R".into(), on: true }])
}
/// `SHRIKE_AF.mass(A)`.
pub fn shrike_mass(a: &Airframe) -> f64 {
    let n = match &a.stores {
        Stores::List(l) => l.iter().filter(|s| s.on).count() as f64,
        Stores::Hornet { .. } => panic!("a SHRIKE with Hornet stores"),
    };
    SHRIKE_EMPTY + a.fuel + a.gun * 0.8 + n * 90.0
}
/// `createShrikeSim(GRAV, { fuelX })`.
pub fn create_shrike_sim(grav: f64, fuel_x: Option<f64>) -> Airframe {
    Airframe::new(shrike_params(fuel_x.filter(|&f| crate::truthy(f))), grav)
}

// --------------------------------------------------------------------------------------------- MQ-9 REAPER
pub const REAPER_EMPTY: f64 = 2223.0;
pub const REAPER_P_MAX: f64 = 671000.0;
pub const REAPER_PROP_ETA: f64 = 0.8;
pub const REAPER_T_STATIC: f64 = 9500.0;
pub const REAPER_LENGTH: f64 = 11.0;
pub const REAPER_HEIGHT: f64 = 3.8;
pub const REAPER_STATIONS: [(&str, [f64; 3]); 1] = [("ball", [0.0, -0.75, -4.1])];
pub const REAPER_AERO: Aero = Aero {
    CL0: 0.25,
    CLA: 5.2,
    CLMAX: 1.45,
    CLMIN: -0.9,
    DCL_FLAP: 0.4,
    DCL_LEF: 0.0,
    CLDE: -0.4,
    CD0: 0.03,
    KIND: 0.024,
    WAVE: 0.0,
    MW0: 0.7,
    MW1: 0.9,
    CD_GEAR: 0.02,
    CD_FLAP: 0.03,
    CD_LEF: 0.0,
    CD_BRAKE: 0.05,
    CD_STORE: 0.002,
    SEP0: 0.22,
    SEPF: 0.04,
    SEP1: 0.5,
    CMA: -0.9,
    CMQ: -14.0,
    CMDE: 1.4,
    CM0: 0.02,
    CLB: -0.08,
    CLP: -0.55,
    CLR: 0.15,
    CLDA: 0.18,
    CLDR: -0.005,
    CNB: 0.07,
    CNP: -0.05,
    CNR: -0.12,
    CNDA: -0.01,
    CNDA_A: 0.0,
    CNDR: 0.05,
    CYB: -0.5,
    CYDR: -0.1,
    LIM: Surfaces3 { stab: 0.35, ail: 0.4, rud: 0.4 },
    RATE: Surfaces3 { stab: 0.8, ail: 1.0, rud: 1.0 },
};
/// `REAPER_AF` (with `FUEL_X` when given).
pub fn reaper_params(fuel_x: Option<f64>) -> Params {
    Params {
        name: "REAPER",
        kind: Kind::Reaper,
        empty: REAPER_EMPTY,
        fuel_max: 1800.0,
        gun_max: 0.0,
        s: 24.0,
        b: 20.1,
        c: 1.25,
        i: [26000.0, 21000.0, 45000.0],
        tmil: 0.0,
        tab: 0.0,
        gear: [[0.0, -1.7, -2.93], [-1.75, -1.7, 0.2], [1.75, -1.7, 0.2]],
        k: [60000.0, 110000.0, 110000.0],
        damp: [12000.0, 22000.0, 22000.0],
        stroke: 0.25,
        hook_tip: [0.0, -1.45, 4.0],
        hull: vec![
            [0.0, -0.31, -5.3],
            [0.0, -0.3, -2.0],
            [0.0, 0.85, -4.1],
            [0.0, 0.28, 5.56],
            [-10.0, 0.3, 0.4],
            [10.0, 0.3, 0.4],
            [-2.4, 2.14, 4.2],
            [2.4, 2.14, 4.2],
            [0.0, -1.34, 3.8],
        ],
        vne_gear: 70.0,
        neng: 1,
        eng_y: 0.0,
        rest_h: 1.65,
        cat_stab: 0.05,
        n_over: 3.8,
        n_break: 5.7,
        fuel_x,
        deck: DECKOPS,
        aero: REAPER_AERO,
        eng: EngParams {
            idle: 0.15,
            span: 0.85,
            thr_mil: 1.0,
            thr_ab: 2.0,
            ab_span: 1.0,
            up_lo: 0.5,
            up_hi: 0.5,
            dn: 0.5,
            ff_idle: 0.01,
            ff_mil: 0.07,
            ff_ab: 0.0,
            ab_delay: 0.0,
            ab_rate: 0.0,
            ram_ab: 0.0,
        },
        fcs: Fcs::Ndi { nmax: 2.5, nmax_pa: 2.0, nmin: -0.5, nmin_pa: -0.5, alim: 0.2, alim_pa: 0.2, pmax: 0.7 },
    }
}
/// `REAPER_AF.mass(A)`: + the sensor turret and RUNAWAY pods.
pub fn reaper_mass(a: &Airframe) -> f64 {
    REAPER_EMPTY + a.fuel + 300.0
}
/// `createReaperSim(GRAV, { fuelX })`.
pub fn create_reaper_sim(grav: f64, fuel_x: Option<f64>) -> Airframe {
    Airframe::new(reaper_params(fuel_x.filter(|&f| crate::truthy(f))), grav)
}
/// `turboprop(A, h, ctl, M, mods)`: the REAPER's engineFn. The power lever sets gas-generator power with a lag;
/// thrust = eta P / EAS, capped by static thrust; power lapses with density.
pub fn turboprop(a: &mut Airframe, h: f64, ctl: &Ctl, mods: &Mods) {
    let thr = clamp(ctl.throttle[0], 0.0, 1.0);
    if a.eng[0].run && (a.fuel <= 0.0 || mods.eng[0] <= 0.02) {
        a.eng[0].run = false;
        a.ev_k("flameout", 0);
    }
    let (rho, eas, fuel_x) = (a.rho, a.eas, a.p.fuel_x);
    let e = &mut a.eng[0];
    let want = if e.run { 0.15 + 0.85 * thr } else { 0.0 };
    e.n += clamp((want - e.n) * 0.7, -0.5, 0.5) * h;
    let p = REAPER_P_MAX * e.n * m::pow(rho / atm::RHO0, 0.7) * max(0.25, mods.eng[0]);
    e.thrust = if e.run { min(REAPER_T_STATIC, REAPER_PROP_ETA * p / max(eas, 12.0)) } else { 0.0 };
    e.power = Some(if e.run { p } else { 0.0 });
    e.ff = if e.run { 0.012 + 0.07 * e.n } else { 0.0 };
    if let Some(fx) = fuel_x
        && crate::truthy(fx)
    {
        e.ff *= fx;
    }
    let ff = e.ff;
    a.fuel = max(0.0, a.fuel - ff * h);
    let e = &mut a.eng[0];
    let target_egt = if e.run { 400.0 + 300.0 * e.n } else { 20.0 };
    e.egt += (target_egt - e.egt) * (1.0 - m::exp(-h * (if e.run { 0.8 } else { 0.15 })));
    e.oil = 60.0 * clamp(e.n / 0.15, 0.0, 1.0);
    e.ab = 0.0;
    e.nozzle = 0.0;
}

// --------------------------------------------------------------------------------------------- SHAHED-style drone
/// `SHAHED`: the one-way drone's numbers (INFERRED / GAME).
pub mod shahed {
    pub const MASS: f64 = 200.0;
    pub const S: f64 = 2.9;
    pub const CD0: f64 = 0.06;
    pub const K: f64 = 0.2;
    pub const CLMAX: f64 = 1.0;
    pub const P: f64 = 30000.0;
    pub const ETA: f64 = 0.7;
    pub const T_STATIC: f64 = 1400.0;
    pub const NMAX: f64 = 3.0;
    pub const ROLL: f64 = 1.5;
    pub const BOOST: f64 = 2.5;
    pub const BOOST_T: f64 = 3200.0;
}
/// The drone's controls: wanted bank (rad, + right), wanted flight-path angle, throttle 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShahedCtl {
    pub bank: f64,
    pub gam: f64,
    pub thr: f64,
}
/// `createShahedSim(GRAV)`: a point mass (speed, flight-path angle, heading, bank).
#[derive(Clone, Debug, PartialEq)]
pub struct Shahed {
    pub grav: f64,
    pub pos: Vector3,
    pub v: f64,
    pub gam: f64,
    pub hdg: f64,
    pub bank: f64,
    pub n: f64,
    pub eas: f64,
    pub t: f64,
    pub dead: bool,
    pub thrust: f64,
    pub vel: Vector3,
    pub ctl: ShahedCtl,
    /// set by the autopilot once it dives (`D.diving`, undefined before)
    pub diving: Option<bool>,
}
impl Shahed {
    pub fn new(grav: f64) -> Self {
        Shahed {
            grav,
            pos: Vector3::ZERO,
            v: 30.0,
            gam: 0.0,
            hdg: 0.0,
            bank: 0.0,
            n: 1.0,
            eas: 0.0,
            t: 0.0,
            dead: false,
            thrust: 0.0,
            vel: Vector3::ZERO,
            ctl: ShahedCtl { bank: 0.0, gam: 0.0, thr: 1.0 },
            diving: None,
        }
    }
    /// `launch(x, y, z, hdg, gam)` (the JS default gam is 0.35).
    pub fn launch(&mut self, x: f64, y: f64, z: f64, hdg: f64, gam: f64) {
        self.pos.x = x;
        self.pos.y = y;
        self.pos.z = z;
        self.hdg = hdg;
        self.gam = gam;
        self.v = 18.0;
        self.t = 0.0;
        self.dead = false;
        self.bank = 0.0;
    }
    /// `step(dt)`.
    pub fn step(&mut self, dt: f64) {
        use shahed as S;
        if self.dead {
            return;
        }
        let grav = self.grav;
        self.t += dt;
        let rho = rho_at(self.pos.y);
        let q = 0.5 * rho * self.v * self.v;
        self.eas = (2.0 * q / atm::RHO_SL).sqrt();
        self.bank += clamp(self.ctl.bank - self.bank, -S::ROLL * dt, S::ROLL * dt);
        let cb = m::cos(self.bank);
        let n_want =
            (m::cos(self.gam) + clamp((self.ctl.gam - self.gam) * 2.5, -1.0, 1.5) * self.v / grav * 0.5) / max(0.3, cb);
        let n_max = min(S::NMAX, q * S::S * S::CLMAX / (S::MASS * grav));
        self.n = clamp(n_want, -1.0, n_max);
        let cl = self.n * S::MASS * grav / max(1.0, q * S::S);
        let dr = q * S::S * (S::CD0 + S::K * cl * cl);
        let p = S::P * clamp(self.ctl.thr, 0.0, 1.0) * m::pow(rho / atm::RHO0, 0.8);
        self.thrust =
            min(S::T_STATIC, S::ETA * p / max(self.eas, 10.0)) + (if self.t < S::BOOST { S::BOOST_T } else { 0.0 });
        self.v += ((self.thrust - dr) / S::MASS - grav * m::sin(self.gam)) * dt;
        self.v = max(self.v, 5.0);
        self.gam += grav / self.v * (self.n * cb - m::cos(self.gam)) * dt;
        self.hdg += grav * self.n * m::sin(self.bank) / (self.v * max(0.2, m::cos(self.gam))) * dt;
        let ch = m::cos(self.gam);
        self.vel.x = m::sin(self.hdg) * ch * self.v;
        self.vel.y = m::sin(self.gam) * self.v;
        self.vel.z = -m::cos(self.hdg) * ch * self.v;
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;
        self.pos.z += self.vel.z * dt;
    }
}
/// `shahedGuide(D, tgt, terrain, { alt, dive })`: cruise toward the target at `alt` over the ground (terrain
/// look-ahead), then dive on it (the JS defaults: alt 70, dive 380). Returns the distance to go.
pub fn shahed_guide(d: &mut Shahed, tgt: Vector3, terrain: &dyn Fn(f64, f64) -> f64, alt: f64, dive: f64) -> f64 {
    let dx = tgt.x - d.pos.x;
    let dz = tgt.z - d.pos.z;
    let dist = m::hypot2(dx, dz);
    let want = m::atan2(dx, -dz);
    let mut err = want - d.hdg;
    err = m::atan2(m::sin(err), m::cos(err));
    d.ctl.bank = clamp(err * 1.5, -0.7, 0.7);
    if dist < dive {
        d.ctl.gam = clamp(m::atan2(tgt.y - d.pos.y, dist), -0.9, 0.2);
        d.ctl.thr = 1.0;
        d.diving = Some(true);
        return dist;
    }
    let mut floor = 0.0;
    for s in [0.0, 3.0, 6.0, 10.0] {
        let l = d.v * s;
        floor = max(floor, terrain(d.pos.x + d.vel.x / d.v * l, d.pos.z + d.vel.z / d.v * l));
    }
    d.ctl.gam = clamp((floor + alt - d.pos.y) * 0.02, -0.25, 0.35);
    d.ctl.thr = 1.0;
    dist
}
