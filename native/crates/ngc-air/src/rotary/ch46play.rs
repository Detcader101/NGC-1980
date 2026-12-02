//! The PLAYER's CH-46E Sea Knight: port of `game/js/units/air/rotary/ch46play.js` (`createCH46Play`), the host that
//! puts a pilot's hands on the CH-46 flight model ([`super::ch46`]): the keyboard and HOTAS input ([`Ch46Play::read`]:
//! the keyboard's virtual cyclic and pedals, the collective from the keys or the throttle lever whichever moved last,
//! the HOTAS stick with force trim, rudder pedals, toe brakes, the bound buttons), the AFCS on top of the flight model's
//! SAS (attitude command / hold, the hands-off hover hold relative to a deck under the aircraft, heading hold, turn
//! coordination), the systems ([`Ch46Play::step`]: battery, APU, the engines' condition levers and starters, the one-key
//! start sequencer, generators and volts, utility hydraulics, the 20-caption panel and the master caution, fuel at the
//! game's burn rate, the ramp), the rotor strike check, and the game-level damage ([`Ch46Play::hurt`], the component
//! model of [`super::ch46damage`]). Pure in the JS too (no three.js, no DOM).
//!
//! The dice: `Math.random` is the caller's `rnd` (`P.hurt`'s part and share, a Marine hit); the damage model's own
//! generator (`P.dmg.rng`, `Math.random` unless a bench seeds it) is [`Ch46Play::dmg_rng`] when set, else `rnd` too.
//!
//! Not ported: `P.line()` and `P.hint()` (the strings under the outside views and the checklist line: UI text, as the
//! jets' `hudLine` / `hint`); `P.partName` is [`super::ch46damage::CH46_DMG_PARTS`]' `name`.

use super::ch46::{self as fm, Ch46, Ctl, Env, Mods};
use super::ch46damage::{CH46_DMG_PARTS, Ch46Damage, Ch46Hp, Ch46Sys, DmgEvent, part};
use super::pilot::state_of;
use super::rb::{V3, clamp, sstep, wrap};
use crate::heli::HotasState;
use crate::playkit::JetKeys;
use crate::{max, min};
use ngc_core::damagecore::{Components, HitZone, Part as DcPart};
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use std::f64::consts::PI;

use fm::ch46 as CH46;

/// `CH46_CAPTIONS`: the caution panel, 5 rows x 4.
pub const CH46_CAPTIONS: [&str; 20] = [
    "NO 1 ENG CHIP",
    "NO 2 ENG CHIP",
    "NO 1 FUEL PRESS",
    "NO 2 FUEL PRESS",
    "NO 1 GEN OFF",
    "NO 2 GEN OFF",
    "FWD XMSN CHIP",
    "AFT XMSN CHIP",
    "XMSN OIL PRESS",
    "XMSN OIL HOT",
    "NO 1 HYD PRESS",
    "NO 2 HYD PRESS",
    "UTIL HYD PRESS",
    "FUEL LOW",
    "APU ON",
    "ROTOR BRAKE",
    "RAMP OPEN",
    "PARK BRAKE",
    "SAS OFF",
    "AFCS OFF",
];

/// `CH46_PLAY`: the game's tuning (fuel 12x the real T58 flow, hits 0.7x the Huey's, the AFCS gains, the hover trim).
pub mod tuning {
    pub const FUEL_ACCEL: f64 = 12.0;
    /// `0.61 / 2.2046 / 745.7 / 3600`: kg/J
    pub const SFC: f64 = 0.61 / 2.2046 / 745.7 / 3600.0;
    pub const HIT_K: f64 = 0.7;
    pub const MARINES: f64 = 13.0;
    /// `AF`
    pub const TH: f64 = 0.3;
    pub const PH: f64 = 0.5;
    pub const KTH: f64 = 2.0;
    pub const KQ: f64 = 0.9;
    pub const KPH: f64 = 2.0;
    pub const KP: f64 = 0.6;
    pub const KI: f64 = 0.5;
    pub const RATE: f64 = 0.45;
    pub const KR: f64 = 1.4;
    pub const HOLD: f64 = 0.045;
    pub const HOLD_R: f64 = 0.05;
    /// `HOVER_TRIM`
    pub const TRIM_LON: f64 = 0.05;
    pub const TRIM_LAT: f64 = 0.0;
    pub const TRIM_PED: f64 = -0.03;
}
use tuning as T;

const ENG1: usize = 0;
const ENG2: usize = 1;
const FXMSN: usize = 2;
const AXMSN: usize = 3;
const ROTOR_F: usize = 5;
const ROTOR_A: usize = 6;
const HYD: usize = 7;
const HYD2: usize = 8;
const UTIL: usize = 9;
const FUEL: usize = 11;
const AVIONICS: usize = 12;
const CABIN: usize = 14;

/// A point of a disc's rim for the rotor-strike check (FRD from the CG; `front`: the forward rotor).
#[derive(Clone, Copy, Debug)]
struct Rim {
    x: f64,
    y: f64,
    z: f64,
    front: bool,
}
/// `RIM`: 8 points on each disc's rim (built once at module load in the JS, with `Math.cos` / `Math.sin`).
fn rim() -> Vec<Rim> {
    let mut out = Vec::with_capacity(16);
    for (hub, tilt) in [(CH46::HUB_F, CH46::SHAFT_F), (CH46::HUB_A, CH46::SHAFT_A)] {
        for k in 0..8 {
            let a = k as f64 / 8.0 * PI * 2.0;
            let x = m::cos(a) * CH46::R;
            let y = m::sin(a) * CH46::R;
            out.push(Rim {
                x: hub[0] + x * m::cos(tilt),
                y: hub[1] + y,
                z: hub[2] - x * m::sin(tilt),
                front: hub == CH46::HUB_F,
            });
        }
    }
    out
}
/// `ZONES = createComponents(CH46_DMG_PARTS)`: for `zoneOf` (every part has zones, so it never draws).
fn zones() -> Components {
    Components::new(
        CH46_DMG_PARTS
            .iter()
            .map(|p| DcPart {
                id: p.id.to_string(),
                w: p.w,
                zones: p.zones.iter().map(|z| HitZone { a: z.a, b: z.b, r: Some(z.r) }).collect(),
            })
            .collect(),
    )
}
/// `PW`: the parts' weights summed in table order.
fn pw() -> f64 {
    CH46_DMG_PARTS.iter().fold(0.0, |s, p| s + p.w)
}

/// `sys.apu`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apu {
    Off,
    Start,
    On,
}
impl Apu {
    pub fn as_str(self) -> &'static str {
        match self {
            Apu::Off => "off",
            Apu::Start => "start",
            Apu::On => "on",
        }
    }
    pub fn parse(s: &str) -> Apu {
        match s {
            "off" => Apu::Off,
            "start" => Apu::Start,
            "on" => Apu::On,
            _ => panic!("apu {s}"),
        }
    }
}
/// `sys.auto`: the start sequencer's step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auto {
    Apu,
    Eng1,
    Eng2,
    Fly,
}
impl Auto {
    pub fn as_str(self) -> &'static str {
        match self {
            Auto::Apu => "apu",
            Auto::Eng1 => "eng1",
            Auto::Eng2 => "eng2",
            Auto::Fly => "fly",
        }
    }
    pub fn parse(s: &str) -> Auto {
        match s {
            "apu" => Auto::Apu,
            "eng1" => Auto::Eng1,
            "eng2" => Auto::Eng2,
            "fly" => Auto::Fly,
            _ => panic!("auto {s}"),
        }
    }
}

/// `P.sys`: switches, electrics, hydraulics, the caution panel, the start sequencer.
#[derive(Clone, Debug, PartialEq)]
pub struct Sys {
    pub bat: bool,
    pub apu: Apu,
    pub apu_t: f64,
    pub gens: [bool; 2],
    /// the engine condition levers: 0 STOP, 0.5 GROUND IDLE, 1 FLY
    pub ecl: [f64; 2],
    pub start: [bool; 2],
    pub rbrake: bool,
    pub pbrake: bool,
    pub sas: bool,
    pub afcs: bool,
    pub volts: f64,
    pub util_psi: f64,
    pub cautions: Vec<&'static str>,
    /// `sys.mcSeen` (a Set: insertion order kept)
    pub mc_seen: Vec<&'static str>,
    pub master: bool,
    pub auto: Option<Auto>,
    pub auto_t: f64,
    // undefined until the first `systems()`
    pub g1: Option<bool>,
    pub g2: Option<bool>,
    pub rpm_warn: Option<bool>,
}
/// `P.raw`: the stick, pedals and collective before the AFCS.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Raw {
    pub cx: f64,
    pub cy: f64,
    pub ped: f64,
    pub coll: f64,
}
/// `P.I`: the AFCS integrators (the trim) and the held heading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AfcsI {
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
    pub th: f64,
    pub ph: f64,
    pub hdg: Option<f64>,
}
/// `P.kb`: the keyboard's virtual cyclic and pedals.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kb {
    pub x: f64,
    pub y: f64,
    pub p: f64,
}
/// `P.press`: the HOTAS buttons pressed this read (the Huey's bindings).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Press {
    pub afcs: bool,
    pub trim: bool,
    pub light: bool,
    pub view: bool,
    pub ramp: bool,
}
/// What `P.toggle(id)` answers: the switch's new state (a lever's position for the ECLs), `None` for an unknown id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toggled {
    B(bool),
    N(f64),
}
/// Where a hit lands (`P.hurt(amount, part)`): a part id, a model-frame point (`ZONES.zoneOf`), or by weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitAt<'a> {
    Part(&'a str),
    Point([f64; 3]),
    Random,
}
/// `P.reset(r)`: the wheels' ground point, heading, on the ground or in the air, cold and dark, Marines, fuel (%).
#[derive(Clone, Copy, Debug, Default)]
pub struct ResetOpts {
    pub pos: Option<V3>,
    pub yaw: f64,
    /// `r.landed !== false`
    pub landed: bool,
    pub cold: bool,
    pub marines: Option<f64>,
    pub fuel: Option<f64>,
}

/// `P.panel()`: the cockpit's read-outs.
#[derive(Clone, Debug, PartialEq)]
pub struct Ch46Panel {
    pub ias: f64,
    pub alt: f64,
    pub vsi: f64,
    pub pitch: f64,
    pub roll: f64,
    pub hdg: f64,
    pub agl: f64,
    pub landed: bool,
    pub nr: f64,
    pub n1: [f64; 2],
    pub n2: [f64; 2],
    pub tq: [f64; 2],
    pub slip: f64,
    pub turn: f64,
    pub fuel_lb: f64,
    pub fuel_pct: f64,
    pub volts: f64,
    pub util_psi: f64,
    pub cautions: Vec<&'static str>,
    pub master: bool,
    pub rpm_warn: Option<bool>,
    pub avionics: f64,
    /// bat, apu, gen1, gen2, ecl1, ecl2, start1, start2, rbrake, pbrake, sas, afcs, light, ramp
    pub sw: PanelSw,
    /// `S.c`: cx (lat), cy (lon), pedal, coll
    pub ctl: [f64; 4],
    pub vrs: f64,
    pub stall: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelSw {
    pub bat: bool,
    pub apu: Apu,
    pub gens: [bool; 2],
    pub ecl: [f64; 2],
    pub start: [bool; 2],
    pub rbrake: bool,
    pub pbrake: bool,
    pub sas: bool,
    pub afcs: bool,
    pub light: bool,
    pub ramp: bool,
}

/// `createCH46Play(o)`: the layer's state (`P`) with the flight model (`P.S`) and the damage model (`P.dmg`).
#[derive(Clone, Debug)]
pub struct Ch46Play {
    pub s: Ch46,
    pub fuel: f64,
    pub ramp: f64,
    pub ramp_cmd: f64,
    pub marines: f64,
    pub light: bool,
    pub alive: bool,
    pub dead: String,
    pub events: Vec<&'static str>,
    pub stick_used: bool,
    pub sys: Sys,
    /// `P.hp`, in [`CH46_DMG_PARTS`] order (the JS leaves it empty until `reset`; here it starts full)
    pub hp: Ch46Hp,
    /// `P.ctl`: what `read` fills and `step` flies
    pub ctl: Ctl,
    pub raw: Raw,
    pub source: String,
    pub trim_x: f64,
    pub trim_y: f64,
    pub i: AfcsI,
    pub kb: Kb,
    pub coll: f64,
    /// 'kb' (false) or 'hotas' (true)
    pub coll_hotas: bool,
    pub last_hw: Option<f64>,
    pub strike: Option<&'static str>,
    pub max_sink: f64,
    pub deck_rel: bool,
    pub afcs_pref: Option<bool>,
    pub marine_hits: Option<f64>,
    /// `P.press` (undefined until the first read)
    pub press: Option<Option<Press>>,
    pub dmg: Ch46Damage,
    pub dmg_events: Vec<DmgEvent>,
    /// `P.dmg.rng` when a bench seeded it (`seeded(n)`: mulberry32); `None`: `Math.random` (the caller's `rnd`)
    pub dmg_rng: Option<Mulberry32>,
    rim: Vec<Rim>,
    zones: Components,
    pw: f64,
}

impl Default for Ch46Play {
    fn default() -> Self {
        Self::new(9.81)
    }
}

/// The damage model's generator: the seeded one, else `Math.random`.
fn dice<'a>(own: &'a mut Option<Mulberry32>, rnd: &'a mut dyn FnMut() -> f64) -> impl FnMut() -> f64 + 'a {
    move || match own {
        Some(g) => g.next_f64(),
        None => rnd(),
    }
}

impl Ch46Play {
    /// `createCH46Play({ G })` (the JS default G is 9.81).
    pub fn new(grav: f64) -> Ch46Play {
        Ch46Play {
            s: Ch46::new(grav),
            fuel: 100.0,
            ramp: 0.0,
            ramp_cmd: 0.0,
            marines: 0.0,
            light: false,
            alive: true,
            dead: String::new(),
            events: Vec::new(),
            stick_used: false,
            sys: Sys {
                bat: true,
                apu: Apu::Off,
                apu_t: 0.0,
                gens: [true, true],
                ecl: [1.0, 1.0],
                start: [false, false],
                rbrake: false,
                pbrake: true,
                sas: true,
                afcs: true,
                volts: 28.0,
                util_psi: 3000.0,
                cautions: Vec::new(),
                mc_seen: Vec::new(),
                master: false,
                auto: None,
                auto_t: 0.0,
                g1: None,
                g2: None,
                rpm_warn: None,
            },
            hp: [1.0; 15],
            ctl: Ctl {
                coll: Some(0.0),
                lon: Some(0.0),
                lat: Some(0.0),
                ped: Some(0.0),
                sas: Some(true),
                brake: Some(1.0),
                beep: 0.0,
                ecl: [Some(1.0), Some(1.0)],
                start: [false, false],
                eng: [None, None],
                rbrake: false,
            },
            raw: Raw::default(),
            source: "KEYBOARD".into(),
            trim_x: 0.0,
            trim_y: 0.0,
            i: AfcsI { lon: 0.0, lat: 0.0, ped: 0.0, th: 0.0, ph: 0.0, hdg: None },
            kb: Kb::default(),
            coll: 0.0,
            coll_hotas: false,
            last_hw: None,
            strike: None,
            max_sink: 0.0,
            deck_rel: false,
            afcs_pref: None,
            marine_hits: None,
            press: None,
            dmg: Ch46Damage::new(),
            dmg_events: Vec::new(),
            dmg_rng: None,
            rim: rim(),
            zones: zones(),
            pw: pw(),
        }
    }

    fn dsys(&self) -> Ch46Sys {
        Ch46Sys { ecl: self.sys.ecl, afcs: self.sys.afcs, sas: self.sys.sas }
    }
    fn set_dsys(&mut self, d: Ch46Sys) {
        self.sys.ecl = d.ecl;
        self.sys.afcs = d.afcs;
        self.sys.sas = d.sas;
    }
    fn boost(&self) -> f64 {
        Ch46Damage::boost(&self.hp)
    }

    // ------------------------------------------------------------------------------------------ reset / start / stop
    /// `P.reset(r)`; `env` is `r.env` (the ground the wheels are set on).
    pub fn reset(&mut self, r: &ResetOpts, env: Option<&super::rb::Ground>) {
        let [x, y, z] = r.pos.unwrap_or([0.0, 0.0, 0.0]);
        let landed = r.landed;
        let yaw = if crate::truthy(r.yaw) { r.yaw } else { 0.0 };
        self.s.reset([x, y + (if landed { CH46::CG_H + 0.05 } else { 0.0 }), z], yaw, landed, env);
        self.hp = [1.0; 15];
        self.dmg.reset();
        self.alive = true;
        self.dead.clear();
        self.fuel = r.fuel.unwrap_or(100.0);
        self.marines = r.marines.unwrap_or(0.0);
        self.ramp = 0.0;
        self.ramp_cmd = 0.0;
        self.light = false;
        self.strike = None;
        self.max_sink = 0.0;
        let s = &mut self.sys;
        s.bat = true;
        s.apu = Apu::Off;
        s.apu_t = 0.0;
        s.gens = [true, true];
        s.ecl = [1.0, 1.0];
        s.start = [false, false];
        s.rbrake = false;
        s.pbrake = landed;
        s.sas = true;
        s.afcs = self.afcs_pref.unwrap_or(true);
        s.auto = None;
        s.auto_t = 0.0;
        s.volts = 28.0;
        s.master = false;
        s.mc_seen.clear();
        self.i = AfcsI { lon: T::TRIM_LON, lat: 0.0, ped: T::TRIM_PED, th: 0.06, ph: 0.0, hdg: None };
        self.kb = Kb::default();
        self.coll = if landed { 0.0 } else { 0.58 };
        self.trim_x = 0.0;
        self.trim_y = 0.0;
        self.s.c.coll = self.coll;
        if r.cold {
            self.s.cold_start();
            self.sys.bat = false;
            self.sys.ecl = [0.0, 0.0];
            self.sys.rbrake = true;
            self.sys.volts = 0.0;
        }
        self.mass_now();
    }
    /// `P.quickStart()` (I): battery, APU, engine 1 then 2, rotor brake off, ECLs to FLY.
    pub fn quick_start(&mut self) {
        self.sys.bat = true;
        self.sys.auto = Some(Auto::Apu);
        self.sys.auto_t = 0.0;
        if self.sys.apu == Apu::Off {
            self.sys.apu = Apu::Start;
            self.sys.apu_t = 0.0;
        }
    }
    /// `P.shutdown()`.
    pub fn shutdown(&mut self) {
        self.sys.auto = None;
        self.sys.ecl = [0.0, 0.0];
        self.sys.start = [false, false];
        self.sys.apu = Apu::Off;
    }
    /// `P.running()`: an engine lit.
    pub fn running(&self) -> bool {
        self.s.eng.iter().any(|e| e.lit)
    }
    /// `P.toggle(id)`: a switch (a cockpit click); returns its new state.
    pub fn toggle(&mut self, id: &str) -> Option<Toggled> {
        let s = &mut self.sys;
        Some(match id {
            "bat" => {
                s.bat = !s.bat;
                Toggled::B(s.bat)
            }
            "apu" => {
                s.apu = if s.apu == Apu::Off { Apu::Start } else { Apu::Off };
                s.apu_t = 0.0;
                Toggled::B(s.apu != Apu::Off)
            }
            "gen1" | "gen2" => {
                let i = if id == "gen1" { 0 } else { 1 };
                s.gens[i] = !s.gens[i];
                Toggled::B(s.gens[i])
            }
            "ecl1" | "ecl2" => {
                // STOP -> GND IDLE -> FLY -> STOP
                let i = if id == "ecl1" { 0 } else { 1 };
                s.ecl[i] = if s.ecl[i] >= 1.0 {
                    0.0
                } else if s.ecl[i] >= 0.5 {
                    1.0
                } else {
                    0.5
                };
                s.auto = None;
                Toggled::N(s.ecl[i])
            }
            "start1" | "start2" => {
                let i = if id == "start1" { 0 } else { 1 };
                s.start[i] = !s.start[i];
                Toggled::B(s.start[i])
            }
            "rbrake" => {
                s.rbrake = !s.rbrake;
                Toggled::B(s.rbrake)
            }
            "pbrake" => {
                s.pbrake = !s.pbrake;
                Toggled::B(s.pbrake)
            }
            "sas" => {
                s.sas = !s.sas;
                Toggled::B(s.sas)
            }
            "afcs" => {
                s.afcs = !s.afcs;
                self.afcs_pref = Some(self.sys.afcs);
                self.sync_afcs();
                Toggled::B(self.sys.afcs)
            }
            "light" => {
                self.light = !self.light;
                Toggled::B(self.light)
            }
            "ramp" => {
                self.ramp_cmd = if self.ramp_cmd > 0.5 { 0.0 } else { 1.0 };
                Toggled::B(self.ramp_cmd > 0.5)
            }
            "mc" => {
                s.master = false;
                for c in s.cautions.clone() {
                    set_add(&mut s.mc_seen, c);
                }
                Toggled::B(false)
            }
            "start" => {
                if self.running() {
                    self.shutdown();
                    return Some(Toggled::B(false));
                }
                self.quick_start();
                Toggled::B(true)
            }
            _ => return None,
        })
    }
    /// `syncAfcs()` (`P.sync`): take over from where the controls are, with no jump in the stick.
    pub fn sync_afcs(&mut self) {
        let s = state_of(&self.s.body);
        self.i.th = clamp(s.pitch, -0.2, 0.2);
        self.i.ph = clamp(s.roll, -0.2, 0.2);
        self.i.lon = self.s.c.lon;
        self.i.lat = self.s.c.lat;
        self.i.ped = self.s.c.ped;
        self.i.hdg = None;
    }
    /// `P.setCollective(v)`.
    pub fn set_collective(&mut self, v: f64) {
        self.coll = clamp(v, 0.0, 1.0);
        self.coll_hotas = false;
    }

    // ------------------------------------------------------------------------------------------ input
    /// `P.read(dt, { kd, hw, env })`: the keys as `kd(...)` answers them ([`JetKeys`]: the cyclic's arrows / WASD,
    /// the pedals Q / E, the collective `spd_up` (Space, Shift) and `spd_dn` (Ctrl, Z)), the HOTAS (`None`: keyboard
    /// only), the world (the AFCS's deck-relative hover). Fills and returns `P.ctl`.
    pub fn read(&mut self, dt: f64, kd: &JetKeys, hw: Option<&HotasState>, env: Option<&Env>) -> Ctl {
        let kx = (if kd.right { 1.0 } else { 0.0 }) - (if kd.left { 1.0 } else { 0.0 });
        let ky = (if kd.back { 1.0 } else { 0.0 }) - (if kd.fwd { 1.0 } else { 0.0 });
        let kp = (if kd.rud_r { 1.0 } else { 0.0 }) - (if kd.rud_l { 1.0 } else { 0.0 });
        let sticky = !self.sys.afcs; // AFCS off: the keyboard stick stays where you leave it (force trim)
        let mv = |v: f64, k: f64| {
            if k != 0.0 {
                clamp(v + k * (if sticky { 1.0 } else { 2.5 }) * dt, -1.0, 1.0)
            } else if sticky {
                v
            } else {
                v - clamp(v, -4.0 * dt, 4.0 * dt)
            }
        };
        self.kb.x = mv(self.kb.x, kx);
        self.kb.y = mv(self.kb.y, ky);
        self.kb.p = if kp != 0.0 {
            clamp(self.kb.p + kp * 3.0 * dt, -1.0, 1.0)
        } else {
            self.kb.p - clamp(self.kb.p, -4.0 * dt, 4.0 * dt)
        };
        self.raw.cx = self.kb.x;
        self.raw.cy = self.kb.y;
        self.raw.ped = self.kb.p;
        self.source = "KEYBOARD".into();
        // collective: Shift / Space up, Ctrl / Z down, or the throttle lever - whichever moved last
        let (up, dn) = (kd.spd_up, kd.spd_dn);
        if up || dn {
            self.coll_hotas = false;
            self.coll =
                clamp(self.coll + ((if up { 1.0 } else { 0.0 }) - (if dn { 1.0 } else { 0.0 })) * 0.4 * dt, 0.0, 1.0);
        }
        let mut brake_held = 0.0;
        if let Some(h) = hw {
            if let Some(th) = h.throttle {
                if self.last_hw.is_none() {
                    self.last_hw = Some(th);
                }
                if (th - self.last_hw.unwrap()).abs() > 0.03 {
                    self.coll_hotas = true;
                }
                if self.coll_hotas {
                    self.coll = th;
                    self.last_hw = Some(th);
                }
            }
            if let Some((x, y)) = h.stick {
                let sx = crate::or0(x);
                let sy = crate::or0(y);
                if sx.abs() > 0.001 || sy.abs() > 0.001 || self.stick_used {
                    self.stick_used = true;
                    self.source = match &h.source {
                        Some(s) if !s.is_empty() => s.clone(),
                        _ => "HOTAS".into(),
                    };
                    if sx.abs() > 0.001 || kx == 0.0 {
                        self.raw.cx = clamp(sx + self.trim_x, -1.0, 1.0);
                    }
                    if sy.abs() > 0.001 || ky == 0.0 {
                        self.raw.cy = clamp(sy + self.trim_y, -1.0, 1.0);
                    }
                }
            }
            if crate::or0(h.rudder).abs() > 0.001 {
                self.raw.ped = h.rudder.unwrap();
            }
            if h.has_pedals {
                self.source += " + PEDALS";
            }
            let a = h.actions.unwrap_or_default();
            let pr = h.pressed.unwrap_or_default();
            brake_held =
                m::max(m::max(if a.wheelbrake { 1.0 } else { 0.0 }, crate::or0(h.brake_l)), crate::or0(h.brake_r));
            // HOTAS buttons (the Huey's bindings): 6 AFCS (gear), 7 FORCE TRIM (flaps), 8 LANDING LIGHT (hook),
            // 9 VIEW, 11 WHEEL BRAKES held (wheelbrake), PICKLE = the ramp
            self.press =
                Some(Some(Press { afcs: pr.gear, trim: pr.flaps, light: pr.hook, view: pr.view, ramp: pr.pickle }));
            if pr.gear {
                self.toggle("afcs");
            }
            if pr.flaps {
                // force trim: the stick's spring now centres here
                self.trim_x = clamp(self.raw.cx, -1.0, 1.0);
                self.trim_y = clamp(self.raw.cy, -1.0, 1.0);
            }
            if pr.hook {
                self.toggle("light");
            }
            if pr.pickle {
                self.toggle("ramp");
            }
        } else {
            self.press = Some(None);
        }
        self.raw.coll = self.coll;
        let mut out = Ctl {
            coll: Some(self.coll),
            lon: Some(self.raw.cy),
            lat: Some(self.raw.cx),
            ped: Some(self.raw.ped),
            ..self.ctl
        };
        if self.sys.afcs && self.boost() > 0.3 {
            self.afcs(&mut out, dt, env);
        } else {
            self.i.hdg = None;
        }
        // the hydraulics: below 30 % the boost is gone - slow, heavy controls (half authority)
        if self.boost() < 0.3 {
            out.lon = Some(out.lon.unwrap() * 0.5);
            out.lat = Some(out.lat.unwrap() * 0.5);
            out.ped = Some(out.ped.unwrap() * 0.5);
        }
        out.sas = Some(self.sys.sas && self.boost() > 0.15 && self.sys.volts > 18.0);
        out.brake = Some(if self.sys.pbrake { 1.0 } else { brake_held });
        out.rbrake = self.sys.rbrake;
        out.ecl = [Some(self.sys.ecl[0]), Some(self.sys.ecl[1])];
        out.start = [self.sys.start[0] && self.power(), self.sys.start[1] && self.power()];
        out.eng = [Some(self.hp[ENG1] > 0.05), Some(self.hp[ENG2] > 0.05)];
        self.ctl = out;
        out
    }
    fn power(&self) -> bool {
        self.sys.bat && (self.sys.apu == Apu::On || self.sys.volts > 24.0)
    }

    /// `afcs(c, dt, env)`: attitude command (stick -> pitch / bank), the hands-off hover hold (relative to the
    /// surface under the aircraft), heading hold with the pedals free when slow, turn coordination at speed.
    fn afcs(&mut self, c: &mut Ctl, dt: f64, env: Option<&Env>) {
        let s = state_of(&self.s.body);
        let air = self.s.body.contacts < 2.0;
        let mut vx = s.vx;
        let mut vz = s.vz;
        self.deck_rel = false;
        if let Some(env) = env
            && let Some(sv_f) = env.ground.surf_vel
            && self.s.agl < 40.0
            && let Some(sv) = sv_f(s.x, s.z)
        {
            vx -= sv.vx + sv.w * (s.z - sv.cz);
            vz -= sv.vz - sv.w * (s.x - sv.cx);
            self.deck_rel = true;
        }
        let fx = -m::sin(s.yaw);
        let fz = -m::cos(s.yaw);
        let u = vx * fx + vz * fz;
        let v = vx * -fz + vz * fx;
        let spd = m::hypot2(vx, vz);
        let (clat, clon, cped) = (c.lat.unwrap(), c.lon.unwrap(), c.ped.unwrap());
        let hands = 1.0 - clamp(m::hypot2(clat, clon) * 6.0, 0.0, 1.0);
        let slow = 1.0 - clamp((spd - 8.0) / 6.0, 0.0, 1.0);
        let i = &mut self.i;
        // targets: + cy = stick aft = nose up; drifting forward hands-off: nose up to stop it (and the same sideways)
        let th_t = clamp(i.th + clon * T::TH + hands * slow * u * T::HOLD, -0.4, 0.35);
        let ph_t = clamp(i.ph + clat * T::PH - hands * slow * v * T::HOLD_R, -0.6, 0.6);
        if air {
            i.lon = clamp(i.lon + (th_t - s.pitch) * T::KI * dt, -0.8, 0.8);
            i.lat = clamp(i.lat + (ph_t - s.roll) * T::KI * dt, -0.8, 0.8);
            i.th = clamp(i.th + u * 0.003 * hands * slow * dt, -0.1, 0.2);
            i.ph = clamp(i.ph - v * 0.002 * hands * slow * dt, -0.05, 0.05);
        }
        c.lon = Some(clamp(i.lon + (th_t - s.pitch) * T::KTH - s.q * T::KQ, -1.0, 1.0));
        c.lat = Some(clamp(i.lat + (ph_t - s.roll) * T::KPH - s.p * T::KP, -1.0, 1.0));
        // yaw: pedals command a yaw rate; free pedals hold the heading when slow, coordinate the turn at speed
        let fast = clamp((spd - 15.0) / 20.0, 0.0, 1.0);
        let ped_in = cped;
        let mut rc = ped_in * T::RATE;
        if ped_in.abs() < 0.05 && air {
            if i.hdg.is_none() && s.r.abs() < 0.015 {
                i.hdg = Some(s.yaw);
            }
            if let Some(h) = i.hdg {
                rc = clamp(-wrap(h - s.yaw) * 0.8, -0.25, 0.25) * (1.0 - fast);
            }
        } else {
            i.hdg = None;
        }
        let coord = fast * clamp(9.81 * m::tan(s.roll) / max(15.0, spd), -0.4, 0.4);
        let beta = if spd > 3.0 { m::atan2(v, max(1.0, u)) } else { 0.0 };
        let r_t = rc * (1.0 - fast * 0.5) + coord;
        // the trim integrator only learns while the pedals are free (no wind-up through a commanded turn); the pedals
        // feed forward; at speed the slip ball is centred (sideslip right = nose right: + pedal)
        if air && ped_in.abs() < 0.05 {
            i.ped = clamp(i.ped + ((r_t - s.r) * 0.5 + beta * 0.4 * fast) * dt, -1.0, 1.0);
        }
        c.ped = Some(clamp(i.ped + ped_in * 0.5 + (r_t - s.r) * T::KR + beta * fast * 0.6, -1.0, 1.0));
        if !air {
            // on the wheels: the hover trim ready for the lift-off, no wind-up against the gear
            i.lon = T::TRIM_LON;
            i.lat = 0.0;
            i.ped = T::TRIM_PED;
            i.th = 0.06;
            i.ph = 0.0;
            i.hdg = None;
            // taxiing: the raw stick and pedals
            c.lon = Some(clamp(i.lon + self.raw.cy * 0.6, -1.0, 1.0));
            c.lat = Some(self.raw.cx * 0.6);
            c.ped = Some(clamp(i.ped + ped_in * 0.8, -1.0, 1.0));
        }
    }

    // ------------------------------------------------------------------------------------------ step
    fn mass_now(&mut self) {
        self.s.fuel_kg = CH46::FUEL_KG * self.fuel / 100.0;
        self.s.payload = self.marines * CH46::MARINE_KG;
    }
    /// `P.step(dt, env, ctl = P.ctl)`: the systems, the damage into the flight model's mods, one flight-model frame,
    /// fuel, the ramp, the rotor strike, the events into damage and losses. Returns the events (`P.events`).
    pub fn step(&mut self, dt: f64, env: &Env, ctl: Option<&Ctl>, rnd: &mut dyn FnMut() -> f64) -> Vec<&'static str> {
        self.events.clear();
        if !self.alive {
            return self.events.clone();
        }
        self.systems(dt);
        self.mass_now();
        // damage -> the flight model's mods
        let h = self.hp;
        let boost = self.boost();
        {
            let mm = self.s.mods.get_or_insert_with(Mods::default);
            mm.lift_f = Some(0.55 + 0.45 * min(1.0, h[ROTOR_F] * 1.4) * (if h[FXMSN] > 0.0 { 1.0 } else { 0.15 }));
            mm.lift_a = Some(0.55 + 0.45 * min(1.0, h[ROTOR_A] * 1.4) * (if h[AXMSN] > 0.0 { 1.0 } else { 0.15 }));
            mm.vib = Some((1.0 - h[ROTOR_F]) * 0.5 + (1.0 - h[ROTOR_A]) * 0.5);
            mm.sas_ok = Some(boost > 0.15 && self.sys.volts > 18.0);
            mm.fuel = Some(if self.fuel > 0.0 { 1.0 } else { 0.0 });
        }
        self.dmg_events.clear();
        let mut ds = self.dsys();
        let (rpm, torque) = (self.s.rpm(), self.s.torque);
        let evs = {
            let mut d = dice(&mut self.dmg_rng, rnd);
            self.dmg.update(dt, &mut self.hp, &mut ds, rpm, torque, &mut self.s.mods, &mut d)
        };
        self.set_dsys(ds);
        for e in evs {
            self.dmg_events.push(e);
            if e.e == "syncFail" {
                self.alive = false;
                self.dead = "SYNC SHAFT FAILED  -  ROTORS DESYNCHRONIZED, THE BLADES MET".into();
            }
        }
        let c = ctl.copied().unwrap_or(self.ctl);
        self.s.step(dt, &c, env);
        self.events.extend(self.s.events.iter().copied());
        // fuel: the T58s' flow at their power, game-scaled; a holed cell leaks
        let h = self.hp;
        let flow =
            self.s.eng.iter().fold(0.0, |a, e| a + (if e.lit { max(e.p, 0.06 * CH46::P_ENG) } else { 0.0 })) * T::SFC;
        self.fuel = max(
            0.0,
            self.fuel
                - (flow * T::FUEL_ACCEL + (if h[FUEL] < 0.75 { (0.75 - h[FUEL]) * 0.6 } else { 0.0 })) * dt
                    / (CH46::FUEL_KG / 100.0),
        );
        // ramp: 2.5 s travel
        self.ramp += clamp(self.ramp_cmd - self.ramp, -dt / 2.5, dt / 2.5);
        // rotor strike: a blade tip in the ground, a deck or the carrier's island (rpm up)
        if self.s.rpm() > 0.25 {
            let cone = -0.05
                + 0.11 * sstep(0.15, 0.75, self.s.rpm()) * clamp((self.s.rf.ct + self.s.ra.ct) / 2.0 / 0.006, 0.0, 1.4);
            for r in &self.rim {
                let p = self.s.body.world_point([r.x, r.y, r.z - CH46::R * m::sin(cone)]);
                if p[1] < (env.ground.ground_y)(p[0], p[2]) + 0.05 {
                    self.strike = Some(if r.front { "FORWARD" } else { "AFT" });
                    self.events.push("rotor");
                    break;
                }
            }
        }
        if self.s.body.max_sink > self.max_sink {
            self.max_sink = self.s.body.max_sink;
        }
        // events -> damage / loss
        let evs = self.events.clone();
        for e in evs {
            if e == "hardland" {
                self.hurt(0.35, HitAt::Part("gear"), rnd);
                self.hurt(0.2, HitAt::Part("axmsn"), rnd);
                self.hurt(0.2, HitAt::Part("fxmsn"), rnd);
            }
            if e == "crash" || e == "water" || e == "rotor" {
                self.alive = false;
                self.dead = if e == "water" {
                    "DITCHED".into()
                } else if e == "rotor" {
                    format!("ROTOR STRIKE ({} ROTOR)", self.strike.unwrap_or(""))
                } else if self.s.dead == Some("rollover") {
                    "ROLLED OVER".into()
                } else {
                    "CRASHED".into()
                };
            }
        }
        self.events.clone()
    }

    /// `systems(dt)`: the start sequencer, APU, electrics, hydraulics, cautions.
    fn systems(&mut self, dt: f64) {
        // APU: ~6 s to speed (INFERRED), needs the battery
        if self.sys.apu == Apu::Start {
            self.sys.apu_t += dt;
            if !self.sys.bat {
                self.sys.apu = Apu::Off;
            } else if self.sys.apu_t > 6.0 {
                self.sys.apu = Apu::On;
            }
        }
        if self.sys.apu == Apu::On && !self.sys.bat && self.sys.volts < 10.0 {
            self.sys.apu = Apu::Off;
        }
        // start switches let go at 45 % N1 (or with no electrical power)
        for i in 0..2 {
            if self.sys.start[i] && (self.s.eng[i].n1 > 0.45 || !self.power()) {
                self.sys.start[i] = false;
            }
        }
        if let Some(auto) = self.sys.auto {
            self.sys.auto_t += dt;
            let (e1, e2) = (self.s.eng[0], self.s.eng[1]);
            let s = &mut self.sys;
            if auto == Auto::Apu && s.apu == Apu::On {
                s.auto = Some(Auto::Eng1);
                s.ecl[0] = 0.5;
                s.start[0] = true;
                s.rbrake = s.rbrake || self.s.omega < 1.0;
            } else if auto == Auto::Eng1 && e1.lit && e1.n1 > 0.42 {
                s.auto = Some(Auto::Eng2);
                s.ecl[1] = 0.5;
                s.start[1] = true;
            } else if auto == Auto::Eng2 && e2.lit && e2.n1 > 0.5 && e1.n1 > 0.58 {
                s.auto = Some(Auto::Fly);
                s.rbrake = false;
                s.ecl = [1.0, 1.0];
            } else if auto == Auto::Fly && self.s.rpm() > 0.97 {
                s.auto = None;
                s.apu = Apu::Off;
            }
            if s.auto_t > 90.0 {
                s.auto = None;
            }
        }
        // electrics: each generator on its engine past ~55 % N1; the APU generator on the ground; else the battery
        let h = &self.hp;
        let g1 = self.sys.gens[0] && self.s.eng[0].n1 > 0.55 && h[ENG1] > 0.05;
        let g2 = self.sys.gens[1] && self.s.eng[1].n1 > 0.55 && h[ENG2] > 0.05;
        let s = &mut self.sys;
        let target = if g1 || g2 || s.apu == Apu::On {
            28.0
        } else if s.bat {
            if s.start[0] || s.start[1] { 20.0 } else { 24.0 }
        } else {
            0.0
        };
        s.volts += (target - s.volts) * min(1.0, 4.0 * dt);
        s.g1 = Some(g1);
        s.g2 = Some(g2);
        // (ngc/look-damage: the utility system's own health; `P.hp.util ?? 1`)
        s.util_psi =
            if s.apu == Apu::On || self.s.rpm() > 0.5 { 3000.0 * (if h[UTIL] < 0.3 { 0.3 } else { 1.0 }) } else { 0.0 };
        let rpm = self.s.rpm();
        let mut c: Vec<&'static str> = Vec::new();
        let pw = s.volts > 18.0;
        if pw {
            if h[ENG1] < 0.6 {
                c.push("NO 1 ENG CHIP");
            }
            if h[ENG2] < 0.6 {
                c.push("NO 2 ENG CHIP");
            }
            if s.ecl[0] > 0.0 && (self.fuel <= 0.0 || h[FUEL] < 0.5) {
                c.push("NO 1 FUEL PRESS");
            }
            if s.ecl[1] > 0.0 && (self.fuel <= 0.0 || h[FUEL] < 0.5) {
                c.push("NO 2 FUEL PRESS");
            }
            if !g1 {
                c.push("NO 1 GEN OFF");
            }
            if !g2 {
                c.push("NO 2 GEN OFF");
            }
            if h[FXMSN] < 0.6 {
                c.push("FWD XMSN CHIP");
            }
            if h[AXMSN] < 0.6 {
                c.push("AFT XMSN CHIP");
            }
            if rpm < 0.4 {
                c.push("XMSN OIL PRESS");
            }
            if min(h[FXMSN], h[AXMSN]) < 0.35 {
                c.push("XMSN OIL HOT");
            }
            // (ngc/look-damage: two systems; `P.hp.hyd2 ?? 1`)
            if rpm < 0.5 || h[HYD] < 0.3 {
                c.push("NO 1 HYD PRESS");
            }
            if rpm < 0.5 || h[HYD2] < 0.3 {
                c.push("NO 2 HYD PRESS");
            }
            if s.util_psi < 1500.0 {
                c.push("UTIL HYD PRESS");
            }
            if self.fuel < 20.0 {
                c.push("FUEL LOW");
            }
            if s.apu != Apu::Off {
                c.push("APU ON");
            }
            if s.rbrake {
                c.push("ROTOR BRAKE");
            }
            if self.ramp > 0.05 {
                c.push("RAMP OPEN");
            }
            if s.pbrake {
                c.push("PARK BRAKE");
            }
            if !s.sas || Ch46Damage::boost(h) < 0.15 {
                c.push("SAS OFF");
            }
            if !s.afcs {
                c.push("AFCS OFF");
            }
        }
        // advisories don't trip the master caution
        let warn: Vec<&'static str> = c
            .iter()
            .copied()
            .filter(|x| !["APU ON", "PARK BRAKE", "RAMP OPEN", "ROTOR BRAKE", "AFCS OFF"].contains(x))
            .collect();
        if warn.iter().any(|x| !s.mc_seen.contains(x)) {
            s.master = true;
            for x in &warn {
                set_add(&mut s.mc_seen, x);
            }
        }
        s.mc_seen.retain(|x| c.contains(x));
        s.cautions = c;
        let running = self.s.eng.iter().any(|e| e.lit);
        s.rpm_warn = Some(pw && running && (rpm < 0.94 && rpm > 0.3 && !self.s.landed || rpm > 1.1));
    }

    // ------------------------------------------------------------------------------------------ damage (game level)
    /// `P.hurt(amount, part)`: ~0.2 for a bullet (the war's scale); the part by id, by a model-frame hit point, or by
    /// weight (exposure). Returns the part's index in [`CH46_DMG_PARTS`].
    pub fn hurt(&mut self, amount: f64, at: HitAt, rnd: &mut dyn FnMut() -> f64) -> usize {
        let part = match at {
            HitAt::Part(id) => part(id),
            HitAt::Point(p) => {
                // every part has zones: zoneOf never draws
                let mut never = || -> f64 { unreachable!("zoneOf drew a die") };
                self.zones.zone_of(&p, &mut DiceFn(&mut never))
            }
            HitAt::Random => {
                let mut r = rnd() * self.pw;
                let mut got = None;
                for (i, p) in CH46_DMG_PARTS.iter().enumerate() {
                    r -= p.w;
                    if r <= 0.0 {
                        got = Some(i);
                        break;
                    }
                }
                got.unwrap_or(CABIN) // `part ||= 'cabin'`
            }
        };
        let k = T::HIT_K * (0.7 + rnd() * 0.6);
        self.hp[part] = max(0.0, self.hp[part] - amount * k);
        if part == CABIN && self.marines > 0.0 && rnd() < 0.35 {
            // a Marine aboard hit (the craft reports it)
            self.marines -= 1.0;
            self.marine_hits = Some(self.marine_hits.map_or(0.0, |h| if crate::truthy(h) { h } else { 0.0 }) + 1.0);
        }
        let h = self.hp;
        let mut d = dice(&mut self.dmg_rng, rnd);
        self.dmg.after(part, &h, &mut d); // (ngc/look-damage: fire)
        part
    }
    /// `P.dmg.extinguish()`: a bottle into the burning engine (its condition lever to STOP).
    pub fn extinguish(&mut self, rnd: &mut dyn FnMut() -> f64) -> String {
        let mut ds = self.dsys();
        let r = {
            let mut d = dice(&mut self.dmg_rng, rnd);
            self.dmg.extinguish(&mut ds, &mut d)
        };
        self.set_dsys(ds);
        r
    }
    /// `ZONES.zoneOf(point)`: the part whose hit zone is nearest a model-frame point (its index).
    pub fn zone_of(&self, p: [f64; 3]) -> usize {
        let mut never = || -> f64 { unreachable!("zoneOf drew a die") };
        self.zones.zone_of(&p, &mut DiceFn(&mut never))
    }
    /// `P.repair(dt)`: the ground crew: every part back at 0.2 /s; fires out, bottles refilled.
    pub fn repair(&mut self, dt: f64) -> bool {
        let mut any = false;
        for h in &mut self.hp {
            if *h < 1.0 {
                *h = min(1.0, *h + 0.2 * dt);
                any = true;
            }
        }
        if any || self.dmg.damaged() {
            self.dmg.repair();
        }
        any
    }
    /// `P.damaged()`.
    pub fn damaged(&self) -> bool {
        self.hp.iter().any(|&h| h < 0.98)
    }
    /// `P.partName(id)`.
    pub fn part_name(id: &str) -> &str {
        CH46_DMG_PARTS.iter().find(|p| p.id == id).map_or(id, |p| p.name)
    }

    // ------------------------------------------------------------------------------------------ read-outs
    /// `P.panel()`: what the cockpit's gauges, lamps and switches show.
    pub fn panel(&self) -> Ch46Panel {
        let att = self.s.attitude();
        let b = &self.s.body;
        let vb = b.body_vel();
        let s = &self.sys;
        let e = &self.s.eng;
        let rpm = self.s.rpm();
        Ch46Panel {
            ias: max(0.0, vb[0]) * fm::KT,
            alt: b.pos[1] * 3.28084,
            vsi: b.vel[1] * 196.85,
            pitch: att.pitch,
            roll: att.roll,
            hdg: -att.yaw,
            agl: self.s.agl,
            landed: self.s.landed,
            nr: rpm,
            n1: [e[0].n1, e[1].n1],
            n2: [rpm * (if e[0].lit { 1.0 } else { 0.0 }), rpm * (if e[1].lit { 1.0 } else { 0.0 })],
            tq: [e[0].q * CH46::OMEGA / (CH46::XMSN / 2.0) * 100.0, e[1].q * CH46::OMEGA / (CH46::XMSN / 2.0) * 100.0],
            slip: clamp(m::atan2(vb[1], max(3.0, vb[0].abs())) * 2.0, -1.0, 1.0),
            turn: b.w[2],
            fuel_lb: self.fuel / 100.0 * CH46::FUEL_KG * 2.2046,
            fuel_pct: self.fuel,
            volts: s.volts,
            util_psi: s.util_psi,
            cautions: s.cautions.clone(),
            master: s.master,
            rpm_warn: s.rpm_warn,
            avionics: self.hp[AVIONICS],
            sw: PanelSw {
                bat: s.bat,
                apu: s.apu,
                gens: s.gens,
                ecl: s.ecl,
                start: s.start,
                rbrake: s.rbrake,
                pbrake: s.pbrake,
                sas: s.sas,
                afcs: s.afcs,
                light: self.light,
                ramp: self.ramp_cmd > 0.5,
            },
            ctl: [self.s.c.lat, self.s.c.lon, self.s.c.ped, self.s.c.coll],
            vrs: max(self.s.rf.vrs, self.s.ra.vrs),
            stall: max(self.s.rf.stall, self.s.ra.stall),
        }
    }
    /// `P.ias()` (kt).
    pub fn ias(&self) -> f64 {
        max(0.0, self.s.body.body_vel()[0]) * fm::KT
    }
    /// `P.torquePct()`.
    pub fn torque_pct(&self) -> f64 {
        self.s.torque * 100.0
    }
}

fn set_add(set: &mut Vec<&'static str>, v: &'static str) {
    if !set.contains(&v) {
        set.push(v);
    }
}
/// A closure as damagecore's [`ngc_core::dice::Dice`].
struct DiceFn<'a>(&'a mut dyn FnMut() -> f64);
impl ngc_core::dice::Dice for DiceFn<'_> {
    fn random(&mut self) -> f64 {
        (self.0)()
    }
}
