//! F-14A TOMCAT systems the player works: port of `game/js/units/air/tomcatsys.js`. The wing sweep controls (AUTO,
//! MAN, the EMERGENCY handle, OVERSWEEP, a dead CADC), the AFCS (attitude hold with control stick steering, altitude
//! hold), the TF30 start air and the start sequence on the switches with the generators and buses. Pure state machines
//! over the airframe; the messages are the JS's strings.

use crate::airframe::{Airframe, Ctl, KT};
use crate::fd::{Fd, wrap};
use crate::tomcat::{SweepMode, cadc_sweep};
use crate::{max, min, or0};
use ngc_core::jsmath as m;

const D2R: f64 = std::f64::consts::PI / 180.0;
/// deg/s the pilot moves the emergency handle / the MAN command (game)
pub const SWEEP_RATE_HANDLE: f64 = 12.0;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}

// ------------------------------------------------------------------------------------------------ wing sweep
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwMode {
    Auto,
    Man,
    Emer,
    Over,
}
impl SwMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SwMode::Auto => "AUTO",
            SwMode::Man => "MAN",
            SwMode::Emer => "EMER",
            SwMode::Over => "OVER",
        }
    }
    pub fn parse(s: &str) -> SwMode {
        match s {
            "AUTO" => SwMode::Auto,
            "MAN" => SwMode::Man,
            "EMER" => SwMode::Emer,
            "OVER" => SwMode::Over,
            _ => panic!("sweep control mode {s}"),
        }
    }
}
/// `createSweepControl()`.
#[derive(Clone, Debug, PartialEq)]
pub struct SweepControl {
    pub mode: SwMode,
    pub cmd: f64,
    pub handle: f64,
    pub thumb: f64,
    pub frozen: Option<f64>,
    pub cmd_now: f64,
}
impl Default for SweepControl {
    fn default() -> Self {
        SweepControl { mode: SwMode::Auto, cmd: 20.0, handle: 20.0, thumb: 0.0, frozen: None, cmd_now: 20.0 }
    }
}
fn sweep(a: &Airframe) -> f64 {
    a.tc.as_ref().expect("a Tomcat").sweep
}
/// `overOk(A)`: the sim's OVERSWEEP gate.
pub fn over_ok(a: &Airframe) -> bool {
    a.on_ground && a.eas < 30.0
}
/// `sweepPress(SW, A, id)`: 'auto' | 'fwd' | 'aft' (one 5 deg click) | 'emer'. Returns a message.
pub fn sweep_press(sw: &mut SweepControl, a: &Airframe, id: &str) -> String {
    match id {
        "auto" => {
            if sw.mode == SwMode::Emer || sw.mode == SwMode::Over {
                return "STOW THE EMERGENCY HANDLE FIRST (9)".into();
            }
            sw.mode = SwMode::Auto;
            "WING SWEEP AUTO  -  CADC".into()
        }
        "fwd" | "aft" => {
            let d = if id == "aft" { 5.0 } else { -5.0 };
            if sw.mode == SwMode::Auto {
                sw.mode = SwMode::Man;
                sw.cmd = sweep(a);
            }
            if sw.mode == SwMode::Man {
                sw.cmd = clamp(sw.cmd + d, 20.0, 68.0);
            } else {
                sw.handle = clamp(sw.handle + d, 20.0, if a.on_ground { 75.0 } else { 68.0 });
            }
            String::new()
        }
        "emer" => {
            if sw.mode == SwMode::Emer || sw.mode == SwMode::Over {
                sw.mode = SwMode::Auto;
                return "EMERGENCY HANDLE STOWED  -  WING SWEEP AUTO".into();
            }
            sw.mode = SwMode::Emer;
            sw.handle = m::round(sweep(a));
            format!(
                "EMERGENCY WING SWEEP  -  HANDLE AT {}°  (- / = MOVE IT{})",
                ngc_core::jsutil::js_num_str(sw.handle),
                if a.on_ground { ", AFT PAST 68 = OVERSWEEP" } else { "" }
            )
        }
        _ => String::new(),
    }
}
/// `sweepStep(SW, A, fwd, aft, dt, cadcOk)`: every frame. Sets the sim's sweep mode / command; returns where the wings
/// are going (the indicator's command bug).
pub fn sweep_step(sw: &mut SweepControl, a: &mut Airframe, fwd: bool, aft: bool, dt: f64, cadc_ok: bool) -> f64 {
    sw.thumb = if fwd {
        1.0
    } else if aft {
        -1.0
    } else {
        0.0
    };
    let d = (if aft { 1.0 } else { 0.0 }) - (if fwd { 1.0 } else { 0.0 });
    if sw.mode == SwMode::Emer || sw.mode == SwMode::Over {
        sw.handle = clamp(sw.handle + d * SWEEP_RATE_HANDLE * dt, 20.0, if a.on_ground { 75.0 } else { 68.0 });
        sw.mode = if sw.handle > 68.5 { SwMode::Over } else { SwMode::Emer };
    } else if d != 0.0 {
        if sw.mode == SwMode::Auto {
            sw.mode = SwMode::Man;
            sw.cmd = sweep(a);
        }
        sw.cmd = clamp(sw.cmd + d * 15.0 * dt, 20.0, 68.0);
    }
    let cur = sweep(a);
    let tc = a.tc.as_mut().unwrap();
    if !cadc_ok && (sw.mode == SwMode::Auto || sw.mode == SwMode::Man) {
        if sw.frozen.is_none() {
            sw.frozen = Some(cur);
        }
        tc.sweep_mode = SweepMode::Emer;
        tc.sweep_cmd = sw.frozen.unwrap();
    } else {
        sw.frozen = None;
        tc.sweep_mode = match sw.mode {
            SwMode::Auto => SweepMode::Auto,
            SwMode::Man => SweepMode::Manual,
            SwMode::Emer => SweepMode::Emer,
            SwMode::Over => SweepMode::Over,
        };
        tc.sweep_cmd = if sw.mode == SwMode::Man { sw.cmd } else { sw.handle };
    }
    let sched = cadc_sweep(a.mach);
    let flaps = a.flap_sel > 0 || a.surf.flap > 0.05;
    sw.cmd_now = match (sw.frozen, sw.mode) {
        (Some(f), _) => f,
        (None, SwMode::Auto) => {
            if flaps {
                20.0
            } else {
                sched
            }
        }
        (None, SwMode::Man) => {
            if flaps {
                20.0
            } else {
                max(sched, sw.cmd)
            }
        }
        (None, SwMode::Over) => {
            if over_ok(a) {
                75.0
            } else {
                sched
            }
        }
        (None, SwMode::Emer) => sw.handle,
    };
    sw.cmd_now
}

// ------------------------------------------------------------------------------------------------ AFCS
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApMode {
    Off,
    Att,
    Alt,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ApRef {
    pub pitch: f64,
    pub roll: f64,
    pub hdg: f64,
    pub alt: f64,
}
/// `createAfcs()`.
#[derive(Clone, Debug, PartialEq)]
pub struct Afcs {
    pub mode: ApMode,
    pub r#ref: ApRef,
    pub css: bool,
    pub drop: f64,
    /// `AP.pi || 0`
    pub pi: Option<f64>,
}
impl Default for Afcs {
    fn default() -> Self {
        Afcs { mode: ApMode::Off, r#ref: ApRef::default(), css: false, drop: 0.0, pi: None }
    }
}
/// `afcsEngage(AP, A, mode, sasOk)`: '' when engaged / off, else why not.
pub fn afcs_engage(ap: &mut Afcs, a: &Airframe, mode: ApMode, sas_ok: bool) -> &'static str {
    if mode == ApMode::Off {
        ap.mode = ApMode::Off;
        ap.drop = 0.0;
        return "";
    }
    if !sas_ok {
        return "AUTOPILOT WILL NOT ENGAGE  -  STAB AUG OFF";
    }
    if a.on_ground || a.cat.is_some() {
        return "AUTOPILOT  -  AIRBORNE ONLY";
    }
    let att = a.attitude();
    if att.1.abs() > 1.0 || att.0.abs() > 0.6 {
        return "AUTOPILOT  -  LEVEL THE WINGS FIRST";
    }
    if ap.mode == ApMode::Off || mode == ApMode::Alt {
        ap.r#ref.alt = a.pos.y;
    }
    ap.r#ref.pitch = att.0;
    ap.r#ref.roll = if att.1.abs() < 7.0 * D2R { 0.0 } else { att.1 };
    ap.r#ref.hdg = a.heading();
    ap.mode = mode;
    ap.drop = 0.0;
    ap.css = false;
    ap.pi = Some(0.0);
    ""
}
/// `afcsStep(AP, A, FD, c, dt, sasOk)`: c is the pilot's stick, overwritten while the autopilot holds. Returns 'drop'
/// when it disengaged itself this frame.
pub fn afcs_step(ap: &mut Afcs, a: &mut Airframe, fd: &mut Fd, c: &mut Ctl, dt: f64, sas_ok: bool) -> &'static str {
    if ap.mode == ApMode::Off {
        return "";
    }
    let att = a.attitude();
    if !sas_ok || att.1.abs() > 70.0 * D2R || a.on_ground || crate::truthy(a.gear_cmd) {
        ap.mode = ApMode::Off;
        ap.drop = 5.0;
        return "drop";
    }
    if c.pitch.abs() > 0.06 || c.roll.abs() > 0.06 {
        ap.css = true;
        return "";
    }
    if ap.css {
        ap.css = false;
        ap.pi = Some(0.0);
        ap.r#ref.pitch = att.0;
        ap.r#ref.roll = if att.1.abs() < 7.0 * D2R { 0.0 } else { att.1 };
        ap.r#ref.hdg = a.heading();
        if ap.mode == ApMode::Alt && a.vel.y.abs() > 3.0 {
            ap.r#ref.alt = a.pos.y;
        }
        fd.gi = 0.0;
    }
    let mut phi = ap.r#ref.roll;
    if phi == 0.0 {
        phi = clamp(wrap(ap.r#ref.hdg - a.heading()) * 2.0, -0.35, 0.35);
    }
    let base = m::cos(att.0) / max(0.3, m::cos(att.1));
    let ep = ap.r#ref.pitch - att.0;
    let pi = clamp(or0(ap.pi) + (if ap.mode == ApMode::Att { ep * 1.5 * dt } else { 0.0 }), -0.5, 0.5);
    ap.pi = Some(pi);
    let n = if ap.mode == ApMode::Alt {
        base + 0.08 * (clamp((ap.r#ref.alt - a.pos.y) * 0.25, -12.0, 12.0) - a.vel.y)
    } else {
        base + 3.0 * ep + pi - 0.6 * a.w.y
    };
    c.pitch = fd.pitch_for(a, clamp(n, -1.0, 4.0), dt);
    c.roll = fd.roll_for(a, phi);
    ""
}

// ------------------------------------------------------------------------------------------------ TF30 start air
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartAir {
    Cart,
    Xbleed,
    Windmill,
}
impl StartAir {
    pub fn as_str(self) -> &'static str {
        match self {
            StartAir::Cart => "CART",
            StartAir::Xbleed => "XBLEED",
            StartAir::Windmill => "WINDMILL",
        }
    }
    fn rate(self) -> f64 {
        match self {
            StartAir::Cart => START_RATE_CART,
            StartAir::Xbleed => START_RATE_XBLEED,
            StartAir::Windmill => START_RATE_WINDMILL,
        }
    }
}
/// `startAir(A, ks)`: which air turns the starter for engines ks.
pub fn start_air(a: &Airframe, ks: &[usize]) -> Option<StartAir> {
    if a.on_ground {
        return Some(StartAir::Cart);
    }
    if a.eng.iter().enumerate().any(|(k, e)| !ks.contains(&k) && e.run && e.n > 0.6) {
        return Some(StartAir::Xbleed);
    }
    if a.eas * KT > 225.0 {
        return Some(StartAir::Windmill);
    }
    None
}

// ------------------------------------------------------------------------------------------------ electrics and the TF30 start
pub const START_MOTOR: f64 = 0.25;
pub const START_IGN: f64 = 0.2;
pub const START_WET: f64 = 0.15;
pub const START_CUTOUT: f64 = 0.5;
pub const START_GEN: f64 = 0.55;
pub const START_RATE_CART: f64 = 0.032;
pub const START_RATE_XBLEED: f64 = 0.045;
pub const START_RATE_WINDMILL: f64 = 0.05;

/// The ENG CRANK switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crank {
    Off,
    L,
    R,
}
fn side_of(k: usize) -> Crank {
    if k == 1 { Crank::R } else { Crank::L }
}
fn side_str(k: usize) -> &'static str {
    if k == 1 { "R" } else { "L" }
}
/// `createStart(hot)`: the switches, generators and buses.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub crank: Crank,
    pub thr_off: [bool; 2],
    /// the L / R GEN switches (`SS.gen`)
    pub gen_sw: [bool; 2],
    pub wet: [bool; 2],
    pub cn: [f64; 2],
    pub cranking: [Option<StartAir>; 2],
    pub gens: [bool; 2],
    pub ext: bool,
    pub bus: bool,
    pub emerg: bool,
    pub ess: bool,
    /// the one-key auto start: the engine it is working on
    pub auto: Option<usize>,
}
impl Start {
    pub fn new(hot: bool) -> Start {
        Start {
            crank: Crank::Off,
            thr_off: [!hot, !hot],
            gen_sw: [true, true],
            wet: [false, false],
            cn: [0.0, 0.0],
            cranking: [None, None],
            gens: [hot, hot],
            ext: false,
            bus: hot,
            emerg: false,
            ess: hot,
            auto: None,
        }
    }
}
/// `startSet(SS, hot)`.
pub fn start_set(ss: &mut Start, hot: bool) {
    *ss = Start::new(hot);
}
/// `startPress(SS, A, id)`: 'crankL' | 'crankR' | 'thrL' | 'thrR' | 'genL' | 'genR'. Returns a message.
pub fn start_press(ss: &mut Start, a: &Airframe, id: &str) -> String {
    let k = if id.ends_with('R') { 1 } else { 0 };
    let side = side_str(k);
    let e = &a.eng[k];
    match id {
        "crankL" | "crankR" => {
            if ss.crank == side_of(k) {
                ss.crank = Crank::Off;
                ss.auto = None;
                return "ENG CRANK  OFF".into();
            }
            ss.auto = None;
            if e.run {
                ss.crank = Crank::Off;
                return format!("{side} ENGINE IS RUNNING");
            }
            ss.crank = side_of(k);
            match start_air(a, &[k]) {
                Some(air) => format!(
                    "ENG CRANK {side}  -  {}  -  {side} THROTTLE TO IDLE AT 20% RPM",
                    match air {
                        StartAir::Cart => "AIR START CART",
                        StartAir::Xbleed => "CROSS-BLEED",
                        StartAir::Windmill => "WINDMILL",
                    }
                ),
                None => format!("ENG CRANK {side}  -  NO START AIR (DECK CART, THE OTHER ENGINE, OR 225 KNOTS)"),
            }
        }
        "thrL" | "thrR" => {
            ss.auto = None;
            ss.thr_off[k] = !ss.thr_off[k];
            if ss.thr_off[k] {
                ss.wet[k] = false;
                return format!("{side} THROTTLE OFF{}", if e.run { "  -  ENGINE SHUTDOWN" } else { "" });
            }
            if !e.run && e.n < START_WET && ss.cranking[k] == Some(StartAir::Cart) {
                ss.wet[k] = true;
            }
            format!(
                "{side} THROTTLE IDLE{}",
                if e.run {
                    ""
                } else if ss.wet[k] {
                    "  -  TOO EARLY: FUEL BEFORE 15% (WET START)"
                } else if e.n >= START_IGN {
                    "  -  FUEL AND IGNITION"
                } else {
                    ""
                }
            )
        }
        "genL" | "genR" => {
            ss.gen_sw[k] = !ss.gen_sw[k];
            format!("{side} GEN {}", if ss.gen_sw[k] { "NORM" } else { "OFF" })
        }
        _ => String::new(),
    }
}
/// `startAuto(SS, A)`: the one-key start (right engine, then left).
pub fn start_auto(ss: &mut Start, a: &Airframe) -> bool {
    if a.eng.iter().all(|e| e.run) {
        return false;
    }
    ss.auto = Some(if a.eng[1].run { 0 } else { 1 });
    true
}
/// `startStep(SS, A, dt, { ext, eng })`: every frame before the sim step. Returns events [(name, k)].
pub fn start_step(
    ss: &mut Start,
    a: &mut Airframe,
    dt: f64,
    ext: bool,
    eng_hp: Option<[f64; 2]>,
) -> Vec<(&'static str, usize)> {
    let mut ev = Vec::new();
    if let Some(k) = ss.auto {
        let side = side_of(k);
        let (run, n) = (a.eng[k].run, a.eng[k].n);
        if run && n > START_CUTOUT {
            let o2 = 1 - k;
            if a.eng[o2].run {
                ss.auto = None;
                ev.push(("autodone", k));
            } else {
                ss.auto = Some(o2);
            }
        } else if !run {
            if ss.crank != side {
                ss.crank = side;
                ev.push(("autocrank", k));
            }
            if ss.thr_off[k] && ss.cn[k] >= START_IGN + 0.01 {
                ss.thr_off[k] = false;
                ev.push(("autoidle", k));
            }
            if start_air(a, &[k]).is_none() {
                ss.auto = None;
                ss.crank = Crank::Off;
                ev.push(("noair", k));
            }
        }
    }
    for k in 0..2 {
        let side = side_of(k);
        let hp = eng_hp.map_or(1.0, |h| h[k]);
        if ss.thr_off[k] && (a.eng[k].run || a.eng[k].start > 0.0) {
            let e = &mut a.eng[k];
            e.run = false;
            e.start = 0.0;
            e.stalled = Some(false);
            ev.push(("shutdown", k));
        }
        let air = if ss.crank == side && !a.eng[k].run { start_air(a, &[k]) } else { None };
        ss.cranking[k] = air;
        let fuel = a.fuel;
        let e = &mut a.eng[k];
        if let Some(air) = air {
            if !ss.thr_off[k] && e.n < START_WET && air == StartAir::Cart {
                ss.wet[k] = true;
            }
            ss.cn[k] = min(START_MOTOR, max(ss.cn[k], e.n) + air.rate() * dt);
            e.start = if !ss.thr_off[k] && fuel > 0.0 && hp > 0.05 && ss.cn[k] >= START_IGN { 0.01 } else { 0.0 };
        } else {
            ss.cn[k] = e.n;
        }
        if ss.crank == side && e.run && e.n >= START_CUTOUT {
            ss.crank = Crank::Off;
            ev.push(("crankout", k));
        }
        ss.gens[k] = ss.gen_sw[k] && e.n > START_GEN && hp > 0.05;
    }
    ss.ext = ext;
    ss.bus = ss.gens[0] || ss.gens[1] || ss.ext;
    ss.emerg = !ss.bus && !a.on_ground && (a.eng.iter().any(|e| e.n > 0.3) || a.eas * KT > 120.0);
    ss.ess = ss.bus || ss.emerg;
    ev
}
/// `startPost(SS, A)`: every frame after the sim step: a cranking engine turns at the starter's speed.
pub fn start_post(ss: &Start, a: &mut Airframe) {
    for k in 0..2 {
        if ss.cranking[k].is_some() && !a.eng[k].run {
            a.eng[k].n = ss.cn[k];
        }
    }
}
