//! The F/A-18A "HORNET" of 1980 on the parametric airframe: port of `game/js/jetfm.js` (`HORNET`, `HORNET_AF`,
//! `aeroCoeffs`, `createJetSim`). The numbers and their sources are in the JS file.

use crate::airframe::{
    Aero, Airframe, Cfg, Coeffs, DECKOPS, EngParams, Fcs, Kind, Params, Stores, Surfaces3, aero_coeffs,
};

pub const EMPTY: f64 = 10400.0;
pub const FUEL_MAX: f64 = 2720.0;
pub const GUN_MAX: f64 = 120.0;
pub const S: f64 = 37.16;
pub const HOOK_TIP: [f64; 3] = [0.0, -1.95, 5.89];
/// `HORNET.STORES`: kg per AAM / bomb
pub const STORE_AAM: f64 = 86.0;
pub const STORE_BOMB: f64 = 241.0;

/// `HORNET_AERO` (NASA HARV F/A-18 order of magnitude).
pub const AERO: Aero = Aero {
    CL0: 0.03,
    CLA: 3.6,
    CLMAX: 1.65,
    CLMIN: -1.05,
    DCL_FLAP: 0.52,
    DCL_LEF: 0.08,
    CLDE: -0.35,
    CD0: 0.0205,
    KIND: 0.13,
    WAVE: 0.045,
    MW0: 0.8,
    MW1: 1.08,
    CD_GEAR: 0.024,
    CD_FLAP: 0.04,
    CD_LEF: 0.004,
    CD_BRAKE: 0.055,
    CD_STORE: 0.0018,
    SEP0: 0.5,
    SEPF: 0.04,
    SEP1: 0.8,
    CMA: -0.32,
    CMQ: -6.0,
    CMDE: 0.92,
    CM0: 0.012,
    CLB: -0.09,
    CLP: -0.32,
    CLR: 0.12,
    CLDA: 0.15,
    CLDR: -0.012,
    CNB: 0.11,
    CNP: -0.04,
    CNR: -0.32,
    CNDA: -0.010,
    CNDA_A: 0.0,
    CNDR: 0.085,
    CYB: -0.85,
    CYDR: -0.16,
    LIM: Surfaces3 { stab: 0.42, ail: 0.44, rud: 0.52 },
    RATE: Surfaces3 { stab: 0.7, ail: 1.75, rud: 1.4 },
};

/// `HORNET_AF`: the full parameter set the airframe flies.
pub fn params() -> Params {
    Params {
        name: "HORNET",
        kind: Kind::Hornet,
        empty: EMPTY,
        fuel_max: FUEL_MAX,
        gun_max: GUN_MAX,
        s: S,
        b: 11.43,
        c: 3.51,
        i: [31000.0, 205000.0, 230000.0],
        tmil: 47150.0,
        tab: 71170.0,
        gear: [[0.0, -2.05, -4.913], [-1.544, -2.05, 0.6], [1.544, -2.05, 0.6]],
        k: [260000.0, 480000.0, 480000.0],
        damp: [55000.0, 95000.0, 95000.0],
        stroke: 0.42,
        hook_tip: HOOK_TIP,
        hull: vec![
            [0.0, -0.36, -10.47],
            [0.0, -0.80, -1.0],
            [0.0, -0.80, 2.4],
            [-0.38, -0.55, 6.0],
            [0.38, -0.55, 6.0],
            [-1.84, 2.65, 4.5],
            [1.84, 2.65, 4.5],
            [-5.8, -0.05, 2.35],
            [5.8, -0.05, 2.35],
            [-3.18, -0.17, 6.4],
            [3.18, -0.17, 6.4],
            [0.0, 1.31, -5.4],
        ],
        vne_gear: 130.0,
        neng: 2,
        eng_y: 0.62,
        rest_h: 1.92,
        cat_stab: 0.12,
        n_over: 9.5,
        n_break: 12.5,
        fuel_x: None,
        deck: DECKOPS,
        aero: AERO,
        eng: EngParams {
            idle: 0.68,
            span: 0.32,
            thr_mil: 0.8,
            thr_ab: 0.84,
            ab_span: 0.16,
            up_lo: 0.09,
            up_hi: 0.17,
            dn: 0.22,
            ff_idle: 0.07,
            ff_mil: 1.55,
            ff_ab: 4.2,
            ab_delay: 0.0,
            ab_rate: 0.0,
            ram_ab: 0.0,
        },
        fcs: Fcs::Ndi { nmax: 7.5, nmax_pa: 3.5, nmin: -3.0, nmin_pa: -1.0, alim: 0.47, alim_pa: 0.42, pmax: 4.2 },
    }
}

/// `initStores()`: two AAMs, four bombs.
pub fn init_stores() -> Stores {
    Stores::Hornet { aam: vec![true, true], bomb: vec![true, true, true, true] }
}
fn counts(a: &Airframe) -> (f64, f64) {
    match &a.stores {
        Stores::Hornet { aam, bomb } => {
            (aam.iter().filter(|&&x| x).count() as f64, bomb.iter().filter(|&&x| x).count() as f64)
        }
        Stores::List(_) => panic!("a Hornet with Tomcat stores"),
    }
}
/// `HORNET_AF.mass(A)`.
pub fn mass(a: &Airframe) -> f64 {
    let (aam, bomb) = counts(a);
    EMPTY + a.fuel + aam * STORE_AAM + bomb * STORE_BOMB + a.gun * 1.1
}
/// `HORNET_AF.storeDrag(A)`.
pub fn store_drag(a: &Airframe) -> f64 {
    let (aam, bomb) = counts(a);
    aam + bomb
}
/// jetfm.js `aeroCoeffs(a, b, M, cfg)`: the Hornet's coefficients.
pub fn hornet_coeffs(a: f64, b: f64, mach: f64, cfg: &Cfg) -> Coeffs {
    aero_coeffs(&AERO, a, b, mach, cfg)
}
/// `createJetSim(GRAV)` (the JS default is 9.0).
pub fn create_jet_sim(grav: f64) -> Airframe {
    Airframe::new(params(), grav)
}
