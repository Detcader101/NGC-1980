//! The UH-1H's aircraft systems: port of `game/js/heli.js` `createHeliSystems` (lines 35 to 101) with `CAPTIONS`,
//! `fuelBurnPct` and the `HELI` constants the game reads. Battery, generator, inverter, governor (AUTO / EMER), force
//! trim, the low-rpm audio switch, the starter (the key held, the latch released at 40 % N1), the throttle twist grip
//! and the beep, the one-key quick start (`crank` then `rollon`), what the engine controls do each frame
//! ([`HeliSystems::controls`], merged into the flight model's [`Ctl`]), then the electrics, the oil pressures and
//! temperatures, the caution panel with the master caution, the RPM warning light and the low-rotor horn
//! ([`HeliSystems::update`]).
//!
//! The JS takes `{ D, G, say }`: `D` is the helicopter's damage model (game/js/damage.js, ported as
//! `ngc_ground::root::damage::HeliDamage`; the engine fuel switch and the hydraulic boost live there), `G` the game
//! state the systems read (`G.fuel` %, `G.light`): here the calls take them as arguments. `say` is never called by
//! the systems. `S.fuelSw` / `S.hyd` (getters onto `D`) are [`HeliSystems::fuel_sw`] / [`HeliSystems::hyd`].

use crate::huey::{Ctl, HueySim, uh1h};
use crate::{max, min};
use ngc_ground::root::damage::HeliDamage;

/// heli.js `clamp`: `Math.min(b, Math.max(a, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}

/// heli.js `HELI` (the numbers; `EYE_PITCH` is the cockpit model's).
pub mod heli_k {
    pub const ROTOR_R: f64 = super::uh1h::R;
    pub const SKID_Y: f64 = -super::uh1h::SKID_Z;
    pub const CAVE_SCALE: f64 = 0.36;
    pub const CAVE_SKID: f64 = -0.75 * 1.6;
    pub const RATE_ROLL: f64 = 1.7;
    pub const RESP: f64 = 3.2;
    /// wider control zone: ~6 min hover / ~10 min cruise; the physical flow is unchanged
    pub const FUEL_ACCEL: f64 = 25.0;
    pub const HIT_R: f64 = 4.0;
}

/// `KG_PER_PCT = UH1H.FUEL_KG / 100`.
pub const KG_PER_PCT: f64 = uh1h::FUEL_KG / 100.0;
/// `fuelBurnPct(H)`: %/s of the game tank.
pub fn fuel_burn_pct(h: &HueySim) -> f64 {
    h.fuel_flow * heli_k::FUEL_ACCEL / KG_PER_PCT
}

/// The UH-1H caution panel captions (TM 55-1520-210-10), in panel order (5 rows x 4).
pub const CAPTIONS: [&str; 20] = [
    "ENGINE OIL PRESS",
    "ENGINE ICING",
    "ENGINE ICE DET",
    "ENGINE CHIP DET",
    "LEFT FUEL BOOST",
    "RIGHT FUEL BOOST",
    "ENG FUEL PUMP",
    "20 MINUTE FUEL",
    "FUEL FILTER",
    "GOV EMER",
    "AUX FUEL LOW",
    "XMSN OIL PRESS",
    "XMSN OIL HOT",
    "HYD PRESSURE",
    "ENGINE INLET AIR",
    "INST INVERTER",
    "DC GENERATOR",
    "EXTERNAL POWER",
    "CHIP DETECTOR",
    "IFF",
];

/// The governor switch (`S.gov`: 'AUTO' / 'EMER').
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gov {
    Auto,
    Emer,
}
impl Gov {
    pub fn as_str(self) -> &'static str {
        match self {
            Gov::Auto => "AUTO",
            Gov::Emer => "EMER",
        }
    }
}

/// `S.auto`: the quick start's sequence (`null` = `None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoSeq {
    /// the starter cranks to 42 % N1
    Crank,
    /// the throttle rolls on to full
    Rollon,
}
impl AutoSeq {
    pub fn as_str(self) -> &'static str {
        match self {
            AutoSeq::Crank => "crank",
            AutoSeq::Rollon => "rollon",
        }
    }
}

/// What `toggle(id)` answers: the switch's new position (`undefined` for 'mc' and an unknown id = `None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchPos {
    On(bool),
    Gov(Gov),
}

/// The fields `controls(dt, H, keyGrip)` returns, merged into the flight model's `ctl` (`Object.assign`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineCtl {
    pub throttle: f64,
    pub starter: bool,
    pub starter_v: f64,
    pub fuel: bool,
    pub gov: Gov,
    pub beep: f64,
    pub quick: bool,
}
impl EngineCtl {
    /// `Object.assign(ctl, SY.controls(...))` for the flight model's controls.
    pub fn merge(&self, c: &mut Ctl) {
        c.throttle = self.throttle;
        c.starter = self.starter;
        c.starter_v = self.starter_v;
        c.fuel = self.fuel;
        c.gov_emer = self.gov == Gov::Emer;
        c.beep = self.beep;
        c.quick = self.quick;
    }
}

/// `createHeliSystems(...)`: `S`.
#[derive(Clone, Debug, PartialEq)]
pub struct HeliSystems {
    pub bat: bool,
    pub generator: bool,
    pub inv: bool,
    pub gov: Gov,
    pub trim: bool,
    pub low_rpm_audio: bool,
    pub starter_key: bool,
    pub starter_latch: bool,
    /// the throttle twist grip 0 cut-off .. 1 open
    pub grip: f64,
    /// the governor's beep (nothing in the game writes it)
    pub beep: f64,
    pub auto: Option<AutoSeq>,
    pub quick: bool,
    pub volts: f64,
    pub amps: f64,
    pub ac: bool,
    /// the lit captions, in the order the rules light them, each once
    pub cautions: Vec<&'static str>,
    /// `S.mcSeen` (a Set: insertion order kept)
    pub mc_seen: Vec<&'static str>,
    pub master_caution: bool,
    pub rpm_warn: bool,
    pub horn: bool,
    pub eng_oil_p: f64,
    pub eng_oil_t: f64,
    pub xmsn_oil_p: f64,
    pub xmsn_oil_t: f64,
    /// `S.n2Prev` (never read by the game)
    pub n2_prev: f64,
}

impl Default for HeliSystems {
    fn default() -> Self {
        Self::new()
    }
}

impl HeliSystems {
    /// `createHeliSystems(...)`: the initial state (hot, as the object literal has it).
    pub fn new() -> Self {
        HeliSystems {
            bat: true,
            generator: true,
            inv: true,
            gov: Gov::Auto,
            trim: true,
            low_rpm_audio: true,
            starter_key: false,
            starter_latch: false,
            grip: 1.0,
            beep: 0.0,
            auto: None,
            quick: false,
            volts: 28.0,
            amps: 0.0,
            ac: true,
            cautions: Vec::new(),
            mc_seen: Vec::new(),
            master_caution: false,
            rpm_warn: false,
            horn: false,
            eng_oil_p: 0.0,
            eng_oil_t: 20.0,
            xmsn_oil_p: 0.0,
            xmsn_oil_t: 20.0,
            n2_prev: 0.0,
        }
    }

    /// `S.fuelSw` (the getter: `D.engineSwitch`).
    pub fn fuel_sw(d: &HeliDamage) -> bool {
        d.engine_switch
    }
    /// `S.hyd` (the getter: `D.hydBoost`).
    pub fn hyd(d: &HeliDamage) -> bool {
        d.hyd_boost
    }

    /// `reset(cold)`: hot (running at flight idle, the throttle rolls on) or cold and dark.
    pub fn reset(&mut self, d: &mut HeliDamage, cold: bool) {
        self.bat = !cold;
        self.generator = !cold;
        self.inv = !cold;
        self.gov = Gov::Auto;
        self.trim = true;
        self.starter_key = false;
        self.starter_latch = false;
        self.grip = if cold { 0.0 } else { 0.18 };
        self.beep = 0.0;
        self.quick = false;
        self.auto = if cold { None } else { Some(AutoSeq::Rollon) };
        self.volts = if cold { 0.0 } else { 28.0 };
        self.eng_oil_p = 0.0;
        self.xmsn_oil_p = 0.0;
        if cold {
            d.engine_switch = false;
        }
        self.mc_seen.clear();
        self.master_caution = false;
    }

    /// `quickStart()`: the one-key start (I with the engine stopped): battery, fuel, starter to 40 % N1, idle, throttle open.
    pub fn quick_start(&mut self, d: &mut HeliDamage) {
        self.inv = true;
        self.generator = self.inv;
        self.bat = self.generator;
        d.engine_switch = true;
        self.grip = 0.16;
        self.quick = true;
        self.auto = Some(AutoSeq::Crank);
    }

    /// `cut()`.
    pub fn cut(&mut self) {
        self.auto = None;
        self.starter_latch = false;
    }

    /// `toggle(id)`: 'bat', 'gen', 'inv', 'gov', 'trim', 'lowrpm', 'starter', 'mc' (the master caution's reset);
    /// answers the switch's new position (`None` for 'mc' and any other id).
    pub fn toggle(&mut self, id: &str) -> Option<SwitchPos> {
        match id {
            "bat" => self.bat = !self.bat,
            "gen" => self.generator = !self.generator,
            "inv" => self.inv = !self.inv,
            "gov" => self.gov = if self.gov == Gov::Auto { Gov::Emer } else { Gov::Auto },
            "trim" => self.trim = !self.trim,
            "lowrpm" => self.low_rpm_audio = !self.low_rpm_audio,
            "starter" => self.starter_latch = !self.starter_latch,
            "mc" => {
                self.master_caution = false;
                for c in self.cautions.clone() {
                    set_add(&mut self.mc_seen, c);
                }
            }
            _ => {}
        }
        match id {
            "bat" => Some(SwitchPos::On(self.bat)),
            "gen" => Some(SwitchPos::On(self.generator)),
            "inv" => Some(SwitchPos::On(self.inv)),
            "gov" => Some(SwitchPos::Gov(self.gov)),
            "trim" => Some(SwitchPos::On(self.trim)),
            "lowrpm" => Some(SwitchPos::On(self.low_rpm_audio)),
            "starter" => Some(SwitchPos::On(self.starter_latch)),
            _ => None,
        }
    }

    /// `controls(dt, H, keyGrip)`: per frame, before the flight model: what the engine controls are doing. `key_grip`
    /// is PgUp minus PgDn (-1, 0, 1).
    pub fn controls(&mut self, dt: f64, h: &HueySim, d: &HeliDamage, key_grip: f64) -> EngineCtl {
        if crate::truthy(key_grip) {
            self.grip = clamp(self.grip + key_grip * 0.45 * dt, 0.0, 1.0);
            if self.auto == Some(AutoSeq::Rollon) {
                self.auto = None;
            }
        }
        if self.auto == Some(AutoSeq::Crank) && h.n1 > 0.42 {
            self.auto = Some(AutoSeq::Rollon);
        }
        if self.auto == Some(AutoSeq::Rollon) {
            self.grip = min(1.0, self.grip + 0.4 * dt);
            if self.grip >= 1.0 {
                self.auto = None;
                self.quick = false;
            }
        }
        // the latch is a held starter: let go at 40 %
        if self.starter_latch && (h.n1 > 0.42 || !self.bat) {
            self.starter_latch = false;
        }
        let crank = (self.starter_key || self.starter_latch || self.auto == Some(AutoSeq::Crank)) && self.volts > 16.0;
        EngineCtl {
            throttle: self.grip,
            starter: crank,
            starter_v: clamp((self.volts - 14.0) / 10.0, 0.0, 1.0),
            fuel: d.engine_switch && self.volts > 12.0 || h.run,
            gov: self.gov,
            beep: self.beep,
            quick: self.quick,
        }
    }

    /// `update(dt, H, landed)`: per frame, after the flight model: electrics, oil, cautions. `g_fuel` / `g_light` are
    /// `G.fuel` (%) and `G.light`.
    pub fn update(&mut self, dt: f64, h: &HueySim, landed: bool, d: &HeliDamage, g_fuel: f64, g_light: bool) {
        let hp = |id| d.h(id);
        let gen_on = self.generator && h.n1 > 0.55 && hp("engine") > 0.05;
        let target = if gen_on {
            28.0
        } else if self.bat {
            if h.starter { 19.0 } else { 24.0 }
        } else {
            0.0
        };
        self.volts += (target - self.volts) * min(1.0, 4.0 * dt);
        self.amps = if gen_on {
            10.0 + 25.0 * (if self.inv { 1.0 } else { 0.0 }) + (if g_light { 15.0 } else { 0.0 })
        } else {
            0.0
        };
        self.ac = self.inv && self.volts > 18.0 && hp("avionics") > 0.1;
        let xh = hp("xmsn");
        let eh = hp("engine");
        let rpm = h.rpm();
        self.eng_oil_p = if h.n1 > 0.05 {
            clamp(25.0 + 70.0 * (h.n1 - 0.2) / 0.8, 0.0, 95.0) * (if eh < 0.3 { 0.4 } else { 1.0 })
        } else {
            0.0
        };
        self.xmsn_oil_p = if rpm > 0.02 {
            clamp(55.0 * min(1.0, rpm * 1.4), 0.0, 70.0) * (if xh < 0.5 { xh * 1.6 } else { 1.0 })
        } else {
            0.0
        };
        self.eng_oil_t += ((if h.run { 60.0 + 25.0 * h.gas_p / 8e5 + (1.0 - eh) * 50.0 } else { 20.0 })
            - self.eng_oil_t)
            * min(1.0, 0.05 * dt);
        self.xmsn_oil_t += ((if rpm > 0.1 {
            55.0 + 30.0 * h.torque / 50.0 + (1.0 - xh) * 70.0 + (if d.fire { 40.0 } else { 0.0 })
        } else {
            20.0
        }) - self.xmsn_oil_t)
            * min(1.0, 0.05 * dt);
        let mut c: Vec<&'static str> = Vec::new();
        let pw = self.volts > 18.0;
        if pw {
            if self.eng_oil_p < 25.0 {
                c.push("ENGINE OIL PRESS");
            }
            if eh < 0.6 {
                c.push("ENGINE CHIP DET");
            }
            if hp("fuel") < 0.75 {
                c.push("LEFT FUEL BOOST");
                c.push("FUEL FILTER");
            }
            if !d.engine_switch {
                c.push("LEFT FUEL BOOST");
                c.push("RIGHT FUEL BOOST");
            }
            if eh < 0.35 {
                c.push("ENG FUEL PUMP");
            }
            if g_fuel < 20.0 {
                c.push("20 MINUTE FUEL");
            }
            if self.gov == Gov::Emer {
                c.push("GOV EMER");
            }
            if self.xmsn_oil_p < 30.0 {
                c.push("XMSN OIL PRESS");
            }
            if self.xmsn_oil_t > 110.0 || xh < 0.35 {
                c.push("XMSN OIL HOT");
            }
            if !d.mods().hyd_ok {
                c.push("HYD PRESSURE");
            }
            if !self.inv {
                c.push("INST INVERTER");
            }
            if !gen_on {
                c.push("DC GENERATOR");
            }
            if xh < 0.5 || hp("tail") < 0.6 {
                c.push("CHIP DETECTOR");
            }
        }
        // `[...new Set(c)]`
        let mut uniq: Vec<&'static str> = Vec::with_capacity(c.len());
        for x in c {
            set_add(&mut uniq, x);
        }
        self.cautions = uniq;
        if self.cautions.iter().any(|x| !self.mc_seen.contains(x)) {
            self.master_caution = true;
            for x in self.cautions.clone() {
                set_add(&mut self.mc_seen, x);
            }
        }
        let cautions = &self.cautions;
        self.mc_seen.retain(|x| cautions.contains(x));
        // RPM warning light: rotor < 300 or > 339 rpm, or N2 < 6100 with the engine running (TM); the horn for low rotor
        let nr = rpm * 324.0;
        let n2 = h.n2 * 6600.0;
        self.rpm_warn = pw && (nr < 300.0 && nr > 30.0 || nr > 339.0 || (h.run && n2 < 6100.0 && h.n1 > 0.6));
        self.horn = pw && self.low_rpm_audio && nr < 300.0 && nr > 30.0 && !(landed && h.c.coll < 0.05);
    }
}

/// `Set.prototype.add` on an insertion-ordered list.
fn set_add(s: &mut Vec<&'static str>, x: &'static str) {
    if !s.contains(&x) {
        s.push(x);
    }
}
