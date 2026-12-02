//! The F-14A TOMCAT on the parametric airframe: port of `game/js/units/air/tomcatfm.js` (numbers, variable-sweep
//! wings with the CADC schedule, TF30-P-412A engines with compressor stalls, the SAS stick, loadouts). Sources and tags
//! are in the JS file.

use crate::airframe::{
    Aero, Airframe, DECKOPS, EngParams, Fcs, Kind, Mods, Params, Stores, Surfaces3, TomcatState, clamp,
};
use crate::{max, min, or0};
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;

const D2R: f64 = std::f64::consts::PI / 180.0;

pub const EMPTY: f64 = 18191.0;
pub const FUEL_MAX: f64 = 7348.0;
pub const GUN_MAX: f64 = 135.0;
pub const S: f64 = 52.49;
pub const B: f64 = 19.54;
pub const C: f64 = 2.99;
pub const SPAN68: f64 = 11.65;
pub const SPAN75: f64 = 10.15;
pub const LENGTH: f64 = 19.1;
pub const HEIGHT: f64 = 4.88;
pub const I20: [f64; 3] = [78000.0, 330000.0, 395000.0];
pub const I68: [f64; 3] = [52000.0, 345000.0, 375000.0];
pub const TMIL: f64 = 49400.0;
pub const TAB_THRUST: f64 = 83700.0;
pub const HOOK_TIP: [f64; 3] = [0.0, -2.35, 7.12];
pub const VNE_GEAR: f64 = 116.0;
pub const PIVOT_X: f64 = 3.2;
pub const PIVOT_Z: f64 = -0.9;
pub const PANEL: f64 = 6.99;

/// A store and its station (`{ w, st, on }`).
#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    /// 'aim54' | 'aim7' | 'aim9'
    pub w: &'static str,
    pub st: String,
    pub on: bool,
}
/// `TOMCAT.STORE[w]`: kg and drag in "store units".
pub fn store_data(w: &str) -> (f64, f64) {
    match w {
        "aim54" => (457.0, 1.6),
        "aim7" => (231.0, 0.9),
        "aim9" => (86.0, 0.5),
        _ => panic!("unknown store {w}"),
    }
}
/// `STATIONS`: 1A/8A glove shoulder rails (AIM-9), 1B/8B glove pylons, 3-6 the tunnel, the gun muzzle.
pub fn station(st: &str) -> Option<[f64; 3]> {
    Some(match st {
        "1A" => [-2.56, -0.46, -1.3],
        "8A" => [2.56, -0.46, -1.3],
        "1B" => [-2.3, -0.95, -1.2],
        "8B" => [2.3, -0.95, -1.2],
        "3" => [-0.62, -1.15, -3.2],
        "6" => [0.62, -1.15, -3.2],
        "4" => [-0.62, -1.15, 1.6],
        "5" => [0.62, -1.15, 1.6],
        "gun" => [-0.95, -0.15, -8.4],
        _ => return None,
    })
}
/// `LOADOUTS[name]` (unknown names give the CAP fit, as `loadout()` does).
pub fn loadout_table(name: &str) -> &'static [(&'static str, &'static str)] {
    match name {
        "phoenix" => &[
            ("aim9", "1A"),
            ("aim9", "8A"),
            ("aim54", "1B"),
            ("aim54", "8B"),
            ("aim54", "3"),
            ("aim54", "6"),
            ("aim54", "4"),
            ("aim54", "5"),
        ],
        "sparrow" => &[
            ("aim9", "1A"),
            ("aim9", "8A"),
            ("aim7", "1B"),
            ("aim7", "8B"),
            ("aim7", "3"),
            ("aim7", "6"),
            ("aim7", "4"),
            ("aim7", "5"),
        ],
        "clean" => &[],
        _ => &[("aim9", "1A"), ("aim9", "8A"), ("aim54", "1B"), ("aim54", "8B"), ("aim7", "3"), ("aim7", "6")],
    }
}
/// `loadout(name)`.
pub fn loadout(name: &str) -> Vec<Store> {
    loadout_table(name).iter().map(|&(w, st)| Store { w, st: st.to_string(), on: true }).collect()
}

// --------------------------------------------------------------------------------------------- aero vs wing sweep
const SW: [f64; 4] = [20.0, 35.0, 50.0, 68.0];
/// `TAB`: the coefficients that vary with sweep, at 20 / 35 / 50 / 68 deg, in the JS key order.
pub const TAB: [(&str, [f64; 4]); 14] = [
    ("CLA", [4.4, 4.0, 3.4, 2.75]),
    ("CLMAX", [1.52, 1.42, 1.25, 1.05]),
    ("SEP0", [0.44, 0.44, 0.46, 0.5]),
    ("SEP1", [0.78, 0.78, 0.8, 0.84]),
    ("KIND", [0.078, 0.1, 0.13, 0.19]),
    ("CD0", [0.0195, 0.019, 0.0185, 0.0182]),
    ("WAVE", [0.07, 0.055, 0.04, 0.032]),
    ("MW0", [0.7, 0.76, 0.82, 0.84]),
    ("MW1", [0.98, 1.0, 1.0, 1.0]),
    ("CMA", [-0.2, -0.26, -0.34, -0.44]),
    ("CLB", [-0.12, -0.1, -0.08, -0.06]),
    ("CLP", [-0.42, -0.36, -0.3, -0.22]),
    ("CLR", [0.14, 0.12, 0.1, 0.08]),
    ("CLDA", [0.31, 0.29, 0.23, 0.11]),
];
/// `AERO`: `BASE` with the swept coefficients zeroed (they are filled per sweep by `aeroAt`).
pub const AERO: Aero = Aero {
    CL0: 0.04,
    CLA: 0.0,
    CLMAX: 0.0,
    CLMIN: -1.0,
    DCL_FLAP: 0.62,
    DCL_LEF: 0.2,
    CLDE: -0.3,
    CD0: 0.0,
    KIND: 0.0,
    WAVE: 0.0,
    MW0: 0.0,
    MW1: 0.0,
    CD_GEAR: 0.028,
    CD_FLAP: 0.06,
    CD_LEF: 0.006,
    CD_BRAKE: 0.065,
    CD_STORE: 0.0018,
    SEP0: 0.0,
    SEPF: 0.03,
    SEP1: 0.0,
    CMA: 0.0,
    CMQ: -7.0,
    CMDE: 0.95,
    CM0: 0.01,
    CLB: 0.0,
    CLP: 0.0,
    CLR: 0.0,
    CLDA: 0.0,
    CLDR: -0.01,
    CNB: 0.1,
    CNP: -0.03,
    CNR: -0.28,
    CNDA: -0.012,
    CNDA_A: -0.16,
    CNDR: 0.072,
    CYB: -0.9,
    CYDR: -0.15,
    LIM: Surfaces3 { stab: 0.42, ail: 0.44, rud: 0.52 },
    RATE: Surfaces3 { stab: 0.63, ail: 1.5, rud: 1.4 },
};
/// `interp(table, sw)`.
pub fn interp(table: &[f64; 4], sw: f64) -> f64 {
    let x = clamp(sw, 20.0, 68.0);
    let mut i = 0;
    while i < 2 && x > SW[i + 1] {
        i += 1;
    }
    let t = (x - SW[i]) / (SW[i + 1] - SW[i]);
    table[i] + (table[i + 1] - table[i]) * t
}
fn set_k(k: &mut Aero, name: &str, v: f64) {
    match name {
        "CLA" => k.CLA = v,
        "CLMAX" => k.CLMAX = v,
        "SEP0" => k.SEP0 = v,
        "SEP1" => k.SEP1 = v,
        "KIND" => k.KIND = v,
        "CD0" => k.CD0 = v,
        "WAVE" => k.WAVE = v,
        "MW0" => k.MW0 = v,
        "MW1" => k.MW1 = v,
        "CMA" => k.CMA = v,
        "CLB" => k.CLB = v,
        "CLP" => k.CLP = v,
        "CLR" => k.CLR = v,
        "CLDA" => k.CLDA = v,
        _ => unreachable!(),
    }
}
/// The value of one of the swept coefficients in `k` (for the golden test of the cache).
pub fn get_k(k: &Aero, name: &str) -> f64 {
    match name {
        "CLA" => k.CLA,
        "CLMAX" => k.CLMAX,
        "SEP0" => k.SEP0,
        "SEP1" => k.SEP1,
        "KIND" => k.KIND,
        "CD0" => k.CD0,
        "WAVE" => k.WAVE,
        "MW0" => k.MW0,
        "MW1" => k.MW1,
        "CMA" => k.CMA,
        "CLB" => k.CLB,
        "CLP" => k.CLP,
        "CLR" => k.CLR,
        "CLDA" => k.CLDA,
        _ => unreachable!(),
    }
}
/// A coefficient set with the swept entries replaced (the inverse of [`get_k`], for restoring a recorded cache).
pub fn with_k(mut k: Aero, vals: &[(&str, f64)]) -> Aero {
    for &(n, v) in vals {
        set_k(&mut k, n, v);
    }
    k
}

const SCHED: [[f64; 2]; 5] = [[0.4, 20.0], [0.7, 25.0], [0.8, 50.0], [0.9, 60.0], [1.0, 68.0]];
/// `cadcSweep(M)`: the CADC's forward-most sweep for the Mach number.
pub fn cadc_sweep(mach: f64) -> f64 {
    if mach <= SCHED[0][0] {
        return 20.0;
    }
    if mach >= 1.0 {
        return 68.0;
    }
    let mut i = 0;
    while mach > SCHED[i + 1][0] {
        i += 1;
    }
    let [m0, s0] = SCHED[i];
    let [m1, s1] = SCHED[i + 1];
    s0 + (s1 - s0) * (mach - m0) / (m1 - m0)
}
/// `wingTip(sweepDeg, side)`: wingtip position for a sweep angle.
pub fn wing_tip(sweep_deg: f64, side: f64) -> [f64; 3] {
    let a = sweep_deg * D2R;
    [side * (PIVOT_X + PANEL * m::cos(a)), 0.05, PIVOT_Z + PANEL * m::sin(a) + 0.6]
}
pub const HULL0: [[f64; 3]; 12] = [
    [0.0, -0.35, -11.0],
    [0.0, -1.2, -3.0],
    [0.0, -1.2, 3.0],
    [-1.55, -0.62, 8.9],
    [1.55, -0.62, 8.9],
    [-2.05, 3.1, 8.4],
    [2.05, 3.1, 8.4],
    [-5.0, -0.1, 7.9],
    [5.0, -0.1, 7.9],
    [-1.3, -1.1, 6.0],
    [1.3, -1.1, 6.0],
    [0.0, 1.6, -5.6],
];

/// Wing sweep mode (`A.sweepMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepMode {
    Auto,
    Manual,
    Over,
    Emer,
}
impl SweepMode {
    pub fn parse(s: &str) -> SweepMode {
        match s {
            "auto" => SweepMode::Auto,
            "manual" => SweepMode::Manual,
            "over" => SweepMode::Over,
            "emer" => SweepMode::Emer,
            _ => panic!("sweep mode {s}"),
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            SweepMode::Auto => "auto",
            SweepMode::Manual => "manual",
            SweepMode::Over => "over",
            SweepMode::Emer => "emer",
        }
    }
}

/// `TOMCAT_AF` (with `FUEL_X` when given).
pub fn params(fuel_x: Option<f64>) -> Params {
    Params {
        name: "TOMCAT",
        kind: Kind::Tomcat,
        empty: EMPTY,
        fuel_max: FUEL_MAX,
        gun_max: GUN_MAX,
        s: S,
        b: B,
        c: C,
        i: I20,
        tmil: TMIL,
        tab: TAB_THRUST,
        gear: [[0.0, -2.5, -6.0], [-2.5, -2.5, 1.0], [2.5, -2.5, 1.0]],
        k: [430000.0, 820000.0, 820000.0],
        damp: [90000.0, 165000.0, 165000.0],
        stroke: 0.45,
        hook_tip: HOOK_TIP,
        hull: HULL0.to_vec(),
        vne_gear: VNE_GEAR,
        neng: 2,
        eng_y: 1.55,
        rest_h: 2.38,
        cat_stab: 0.1,
        n_over: 9.6,
        n_break: 12.8,
        fuel_x,
        deck: DECKOPS,
        aero: AERO,
        eng: EngParams {
            idle: 0.68,
            span: 0.32,
            thr_mil: 0.8,
            thr_ab: 0.84,
            ab_span: 0.16,
            up_lo: 0.05,
            up_hi: 0.055,
            dn: 0.18,
            ff_idle: 0.09,
            ff_mil: 0.98,
            ff_ab: 6.2,
            ab_delay: 1.2,
            ab_rate: 1.6,
            ram_ab: 0.75,
        },
        fcs: Fcs::Sas {
            q0: 8500.0,
            gexp: 0.75,
            gmin: 0.12,
            kq: -0.06,
            q0r: 30000.0,
            gminr: 0.45,
            kp: 0.03,
            kr: 0.9,
            kb: 0.0,
            kari: 0.18,
        },
    }
}

fn new_state(seed: u32) -> TomcatState {
    TomcatState {
        sweep: 20.0,
        sweep_mode: SweepMode::Auto,
        sweep_cmd: 20.0,
        vane: 0.0,
        rng: Mulberry32::new(seed),
        k_cache: None,
    }
}
/// `createTomcatSim(GRAV, { fuelX, seed })` (the JS defaults: 9.0, no fuel factor, seed 1980).
pub fn create_tomcat_sim(grav: f64, fuel_x: Option<f64>, seed: Option<u32>) -> Airframe {
    let fx = fuel_x.filter(|&f| crate::truthy(f));
    let mut a = Airframe::new(params(fx), grav);
    a.tc = Some(new_state(seed.unwrap_or(1980)));
    a.trim = Some(0.0);
    a
}

/// `TOMCAT_AF.mass(A)`.
pub fn mass(a: &Airframe) -> f64 {
    let mut ms = EMPTY + a.fuel + a.gun * 1.05;
    if let Stores::List(st) = &a.stores {
        for s in st {
            if s.on {
                ms += store_data(s.w).0;
            }
        }
    }
    ms
}
/// `TOMCAT_AF.storeDrag(A)`.
pub fn store_drag(a: &Airframe) -> f64 {
    let mut d = 0.0;
    if let Stores::List(st) = &a.stores {
        for s in st {
            if s.on {
                d += store_data(s.w).1;
            }
        }
    }
    d
}
/// `onReset(A)`: the generator and the wings on first use; airborne, the wings go to the program's sweep at once.
pub fn on_reset(a: &mut Airframe, _airborne: bool) {
    if a.tc.is_none() {
        a.tc = Some(new_state(1980));
    }
    if !a.on_ground {
        let mach = if crate::truthy(a.mach) { a.mach } else { 0.5 };
        a.tc.as_mut().unwrap().sweep = cadc_sweep(mach);
    }
}
/// `config(A, h, M, mods)`: wing sweep (CADC auto / manual aft of the program / oversweep on deck / emergency), glove
/// vanes, inertia with sweep.
pub fn config(a: &mut Airframe, h: f64, mach: f64, mods: &Mods) {
    let flap_sel = a.flap_sel;
    let flap = a.surf.flap;
    let on_ground = a.on_ground;
    let eas = a.eas;
    let tc = a.tc.as_mut().expect("a Tomcat without its state");
    let sched = cadc_sweep(mach);
    let mut cmd = if tc.sweep_mode == SweepMode::Manual { max(sched, clamp(tc.sweep_cmd, 20.0, 68.0)) } else { sched };
    if flap_sel > 0 || flap > 0.05 {
        cmd = 20.0;
    }
    if tc.sweep_mode == SweepMode::Over && on_ground && eas < 30.0 {
        cmd = 75.0;
    }
    if tc.sweep_mode == SweepMode::Emer {
        cmd = clamp(tc.sweep_cmd, 20.0, 68.0);
    }
    let rate = (if mods.hyd > 0.3 { 15.0 } else { 7.5 }) * h;
    tc.sweep += clamp(cmd - tc.sweep, -rate, rate);
    tc.vane += clamp((if mach > 1.4 && tc.sweep > 60.0 { 1.0 } else { 0.0 }) - tc.vane, -0.5 * h, 0.5 * h);
    let t = clamp((tc.sweep - 20.0) / 48.0, 0.0, 1.0);
    for i in 0..3 {
        a.i[i] = I20[i] + (I68[i] - I20[i]) * t;
    }
}
/// `flapLock(A)`: maneuver slats / flaps only with the wings at or forward of 50 deg.
pub fn flap_lock(a: &Airframe) -> bool {
    a.tc.as_ref().unwrap().sweep > 50.0
}
/// `aeroAt(A)`: the coefficients for the sweep, cached on the key (sweep + 1000 vane) as the JS caches them.
pub fn aero_at(a: &mut Airframe) -> Aero {
    let tc = a.tc.as_mut().unwrap();
    let key = tc.sweep + 1000.0 * tc.vane;
    let cached = tc.k_cache.map(|(k, _)| k);
    if cached != Some(key) {
        // `A._Ksw !== key`: a NaN key never matches, as in the JS
        let mut k = tc.k_cache.map(|(_, k)| k).unwrap_or(AERO);
        for (name, table) in TAB.iter() {
            set_k(&mut k, name, interp(table, tc.sweep));
        }
        if tc.sweep > 57.0 {
            k.CLDA = interp(&TAB[13].1, tc.sweep) * 0.75;
        }
        if tc.vane > 0.0 {
            k.CMA -= 0.05 * tc.vane;
        }
        tc.k_cache = Some((key, k));
    }
    tc.k_cache.unwrap().1
}
/// `hull(A)`: the fixed hull points and the two wingtips at the rounded sweep.
pub fn hull(a: &Airframe) -> Vec<[f64; 3]> {
    let sw = m::round(a.tc.as_ref().unwrap().sweep);
    let mut h = HULL0.to_vec();
    h.push(wing_tip(sw, -1.0));
    h.push(wing_tip(sw, 1.0));
    h
}

/// `tf30(A, e, k, h, thr, M)`: TF30 compressor stalls (high AoA / sideslip, throttle slams and AB light-offs slow);
/// a stall collapses the thrust and heats the engine; it clears at idle with the nose down, or flames out.
pub fn tf30(a: &mut Airframe, k: usize, h: f64, thr: f64) {
    let a_d = a.alpha / D2R;
    let b_d = a.beta.abs() / D2R;
    {
        let e = &mut a.eng[k];
        e.thr_f = Some(match e.thr_f {
            None => thr,
            Some(f) => f + (thr - f) * min(1.0, 3.0 * h),
        });
        if !e.run {
            e.stalled = Some(false);
            return;
        }
    }
    let e = a.eng[k];
    if e.stalled != Some(true) && !a.on_ground {
        let mut r = 0.0;
        if a_d > 22.0 {
            let x = (a_d - 22.0) / 10.0;
            r += x * x * 0.5;
        }
        if b_d > 7.0 {
            let x = (b_d - 7.0) / 7.0;
            r += x * x * 0.5;
        }
        if (thr - e.thr_f.unwrap()).abs() > 0.35 && a.eas < 110.0 {
            r += 0.25;
        }
        if let Some(ab_t) = e.ab_t
            && ab_t > 0.0
            && ab_t < 1.4
            && a.eas < 100.0
            && !a.on_ground
        {
            r += 0.3;
        }
        r *= if e.n > 0.8 { 1.0 } else { 0.35 };
        r *= a.stall_risk.unwrap_or(1.0);
        a.stall_p = Some(max(or0(a.stall_p), r));
        if r > 0.0 && a.tc.as_mut().unwrap().rng.next_f64() < r * h {
            let e = &mut a.eng[k];
            e.stalled = Some(true);
            e.stall_t = Some(0.0);
            e.clear_t = Some(0.0);
            a.ev_k("compstall", k);
        }
    }
    if a.eng[k].stalled == Some(true) {
        let e = &mut a.eng[k];
        let stall_t = e.stall_t.unwrap_or(f64::NAN) + h;
        e.stall_t = Some(stall_t);
        e.ab = 0.0;
        e.thrust *= 0.18;
        e.n += (0.72 - e.n) * min(1.0, 0.5 * h);
        e.egt += 140.0 * h;
        let clear_t = if thr < 0.3 && a_d < 15.0 { e.clear_t.unwrap_or(f64::NAN) + h } else { 0.0 };
        e.clear_t = Some(clear_t);
        if clear_t > 1.2 {
            e.stalled = Some(false);
            a.ev_k("stallclear", k);
        } else if stall_t > 7.0 && thr > 0.4 {
            e.stalled = Some(false);
            e.run = false;
            a.ev_k_why("flameout", k, "stall");
        }
    }
}
