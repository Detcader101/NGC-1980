//! Where the aircraft's damage views put their smoke and fire: units/air/c130dmgview.js, sr71dmgview.js and
//! rotary/ch46dmgview.js `update(...)`, the part that is rule and number. For a damage state each view makes calls on
//! its sim/damagefx.js emitter set: `V.emit(id, at, kind, k, dt, vel)`, `at` the part's point in the model frame. Here
//! the calls go to the caller's `emit(id, at, kind, k)`, in the JS order; the caller forwards them to
//! `ngc_war::damagefx::DamageFx::emit` with the part's world point (`at` through the model's world matrix), the dt and
//! the velocity. The lamps, the annunciator and the status board are the program's.
//!
//! Kinds are damagefx.js's names: "fire", "smoke", "oil", "fuel", "hyd".

use ngc_core::jsmath::min;

/// `emit(id, at, kind, k)`.
pub type Emit<'a> = dyn FnMut(&'static str, [f64; 3], &'static str, f64) + 'a;

/// What ch46dmgview.js reads of the CH-46's state (`P`): `dmg.fire`, `hp`, `S.eng[k].lit`, `S.rpm`, `fuel`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ch46Damage {
    pub fire: [bool; 2],
    /// `hp.eng1`, `hp.eng2`
    pub eng: [f64; 2],
    /// `S.eng[k].lit`
    pub lit: [bool; 2],
    pub fxmsn: f64,
    pub axmsn: f64,
    /// `hp.fuel` (the tanks' health)
    pub fuel_hp: f64,
    pub hyd: f64,
    /// `hp.hyd2` (absent on older saves: `?? 1`)
    pub hyd2: Option<f64>,
    /// `S.rpm`
    pub rpm: f64,
    /// `P.fuel` (fuel aboard)
    pub fuel: f64,
}

/// rotary/ch46dmgview.js: the nacelles and exhausts of the two T58s, the transmissions, the sponson tanks, the
/// hydraulics. Nothing when `dt <= 0`.
pub fn ch46(d: &Ch46Damage, dt: f64, emit: &mut Emit) {
    if dt <= 0.0 {
        return;
    }
    const NAC: [[f64; 3]; 2] = [[-0.80, 1.25, 3.9], [0.80, 1.25, 3.9]];
    const EXH: [[f64; 3]; 2] = [[-0.80, 1.2, 4.9], [0.80, 1.2, 4.9]];
    const F: [&str; 2] = ["f0", "f1"];
    const FS: [&str; 2] = ["fs0", "fs1"];
    const S: [&str; 2] = ["s0", "s1"];
    for k in 0..2 {
        let e = d.eng[k];
        if d.fire[k] {
            emit(F[k], NAC[k], "fire", 1.0);
            emit(FS[k], EXH[k], "smoke", 1.0);
        } else if e < 0.6 {
            emit(S[k], EXH[k], if d.lit[k] { "smoke" } else { "oil" }, (0.6 - e) * 1.6 + 0.15);
        }
    }
    if d.fxmsn < 0.35 && d.rpm > 0.3 {
        emit("xf", [0.0, 1.6, -5.1], "oil", 0.7);
    }
    if d.axmsn < 0.35 && d.rpm > 0.3 {
        emit("xa", [0.0, 2.1, 5.0], "oil", 0.7);
    }
    if d.fuel_hp < 0.75 && d.fuel > 0.0 {
        emit("fl", [-1.45, -0.9, 1.6], "fuel", 0.6);
        emit("fr", [1.45, -0.9, 1.6], "fuel", 0.6);
    }
    if (d.hyd < 0.3 || d.hyd2.unwrap_or(1.0) < 0.3) && d.rpm > 0.3 {
        emit("hy", [0.0, 1.7, 0.0], "hyd", 0.5);
    }
}

/// What c130dmgview.js reads (`D`, `S`).
#[derive(Clone, Copy, Debug, Default)]
pub struct C130Damage {
    pub fire: [bool; 4],
    /// `D.hp.eng1..4`
    pub eng: [f64; 4],
    /// `S.eng[k].run`
    pub run: [bool; 4],
    /// `S.eng[k].N`
    pub n: [f64; 4],
    pub oil_leak: [f64; 4],
    pub oil_q: [f64; 4],
    pub leak_l: f64,
    pub leak_r: f64,
    /// `S.fuel`
    pub fuel: f64,
    pub hyd_util: f64,
    pub hyd_boost: f64,
    /// `D.hydQ.util`, `D.hydQ.boost`
    pub hyd_q_util: f64,
    pub hyd_q_boost: f64,
}

/// c130model.js `C130M.ENG_X`, `C130M.ENG_Y` (the nacelles' centres).
pub const C130_ENG_X: [f64; 4] = [-10.18, -5.08, 5.08, 10.18];
pub const C130_ENG_Y: f64 = 1.17;

/// c130dmgview.js: the four nacelles, the wing tanks, the two hydraulic systems. Nothing when `dt <= 0` (or, in the
/// JS, before the aeroplane's group exists).
pub fn c130(d: &C130Damage, dt: f64, emit: &mut Emit) {
    if dt <= 0.0 {
        return;
    }
    let (ex, ey) = (C130_ENG_X, C130_ENG_Y);
    const FIRE: [&str; 4] = ["fire0", "fire1", "fire2", "fire3"];
    const FS: [&str; 4] = ["fs0", "fs1", "fs2", "fs3"];
    const SM: [&str; 4] = ["sm0", "sm1", "sm2", "sm3"];
    const OIL: [&str; 4] = ["oil0", "oil1", "oil2", "oil3"];
    for k in 0..4 {
        let e = d.eng[k];
        if d.fire[k] {
            emit(FIRE[k], [ex[k], ey + 0.5, 1.2], "fire", 1.0);
            emit(FS[k], [ex[k], ey + 0.6, 2.4], "smoke", 1.0);
        } else if e < 0.6 {
            emit(SM[k], [ex[k], ey + 0.55, 1.8], if d.run[k] { "smoke" } else { "oil" }, (0.6 - e) * 1.6 + 0.15);
        } else if d.oil_leak[k] > 0.0 && d.oil_q[k] > 0.0 && d.n[k] > 0.2 {
            emit(OIL[k], [ex[k], ey - 0.4, 1.6], "oil", 0.5);
        }
    }
    if d.leak_l > 0.0 && d.fuel > 0.0 {
        emit("fl", [-8.0, 1.9, 2.6], "fuel", min(1.0, d.leak_l / 2.0 + 0.3));
    }
    if d.leak_r > 0.0 && d.fuel > 0.0 {
        emit("fr", [8.0, 1.9, 2.6], "fuel", min(1.0, d.leak_r / 2.0 + 0.3));
    }
    if d.hyd_util < 0.6 && d.hyd_q_util > 0.05 {
        emit("hu", [-2.2, -2.3, 0.5], "hyd", 0.6);
    }
    if d.hyd_boost < 0.6 && d.hyd_q_boost > 0.05 {
        emit("hb", [2.2, -2.3, 0.5], "hyd", 0.6);
    }
}

/// What sr71dmgview.js reads (`D`, `A`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Sr71Damage {
    pub fire: [bool; 2],
    /// `D.hp.engL`, `engR`
    pub eng: [f64; 2],
    /// `A.eng[k].run`
    pub run: [bool; 2],
    /// `D.hp.hydA`, `hydB`
    pub hyd_ab: [f64; 2],
    /// `D.hp.hydL`, `hydR`
    pub hyd_lr: [f64; 2],
    /// `D.hydQ.A`, `B`
    pub hyd_q_ab: [f64; 2],
    /// `D.hydQ.L`, `R`
    pub hyd_q_lr: [f64; 2],
    pub leak: f64,
    /// `A.fuel`
    pub fuel: f64,
}

/// sr71model.js `SR71M.NAC` (nacelle x, y), `SR71M.EXIT_Z`; sr71geo.js `toZ(26)`, `toZ(24)`, `toZ(32.2)`, `toZ(27)`,
/// `toY(2.1)`, `toY(1.7)` (the values the JS computes; checked by the golden).
pub const SR71_NAC: [f64; 2] = [4.226, 0.24669999999999992];
pub const SR71_EXIT_Z: f64 = 8.646799999999999;
const SR71_Z26: f64 = 4.7967999999999975;
const SR71_Z24: f64 = 2.7967999999999975;
const SR71_Z322: f64 = 10.9968;
const SR71_Z27: f64 = 5.7967999999999975;
const SR71_Y21: f64 = 0.13000000000000012;
const SR71_Y17: f64 = -0.27;

/// sr71dmgview.js: the two J58s (nacelle fire, nozzle smoke), the hydraulics by system, the fuel leak at three points.
pub fn sr71(d: &Sr71Damage, dt: f64, emit: &mut Emit) {
    if dt <= 0.0 {
        return;
    }
    let (nac, ex) = (SR71_NAC, SR71_EXIT_Z);
    let nozzle = [[-nac[0], nac[1], ex + 0.4], [nac[0], nac[1], ex + 0.4]];
    let nacelle = [[-nac[0], nac[1] + 0.3, SR71_Z26], [nac[0], nac[1] + 0.3, SR71_Z26]];
    let hyd = [[-nac[0], nac[1] - 0.8, SR71_Z24], [nac[0], nac[1] - 0.8, SR71_Z24]];
    let fuel = [[0.0, SR71_Y21, SR71_Z322], [-2.6, SR71_Y17, SR71_Z27], [2.6, SR71_Y17, SR71_Z27]];
    const FIRE: [&str; 2] = ["fire0", "fire1"];
    const FIRES: [&str; 2] = ["fireS0", "fireS1"];
    const SMOKE: [&str; 2] = ["smoke0", "smoke1"];
    const HYD: [&str; 2] = ["hyd0", "hyd1"];
    const FUEL: [&str; 3] = ["fuel0", "fuel1", "fuel2"];
    for k in 0..2 {
        let e = d.eng[k];
        if d.fire[k] {
            emit(FIRE[k], nacelle[k], "fire", 1.0);
            emit(FIRES[k], nozzle[k], "smoke", 1.0);
        } else if e < 0.6 {
            emit(SMOKE[k], nozzle[k], if d.run[k] { "smoke" } else { "oil" }, (0.6 - e) * 1.8);
        }
        let hq = d.hyd_q_ab[k] + d.hyd_q_lr[k];
        if (d.hyd_ab[k] < 0.6 || d.hyd_lr[k] < 0.6) && hq > 0.1 {
            emit(HYD[k], hyd[k], "hyd", 0.6);
        }
    }
    if d.leak > 0.0 && d.fuel > 0.0 {
        for i in 0..3 {
            emit(FUEL[i], fuel[i], "fuel", min(1.0, d.leak / 4.0 + 0.3));
        }
    }
}
