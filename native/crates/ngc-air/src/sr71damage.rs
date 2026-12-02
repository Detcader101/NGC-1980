//! The SR-71A component damage model: port of `game/js/units/air/sr71damage.js` on [`ngc_core::damagecore`]. Hits
//! break systems: each component has a health 0..1, the effects reach the flight model ([`crate::sr71::Sr71`])
//! through `A.dm` (thrust, unstart hazard, stuck spikes, surface rates, gear, chute, drag), its SAS channels, the
//! autopilot and the engines, and the crew station through the lamps (the annunciator, FIRE, DERICH, MASTER CAUTION
//! and WARNING).
//!
//! The hit zones come from the model's geometry (sr71geo.js `G.NAC`, `toY`, `toZ`, `nacY`, `G.CHUTE_X`): they are
//! built from [`Sr71Geo`], six numbers the host takes from the model crate (`ngc_models_air::sr71geo`).
//!
//! What the JS puts on `A.dm` beyond what the flight model reads (the recon cameras' factor, the ANS error, the buses,
//! the autopilot / ANS availability, the oil and hydraulic pressures: the cockpit's) is [`Sr71Mods`]; the flight
//! model's part is written to `A.dm` ([`crate::sr71::Dm`]).

use crate::sr71::{Dm, Sr71};
use crate::{max, min};
use ngc_core::damagecore::{Components, HitAt, HitZone, Part};
use ngc_core::dice::Dice;
use ngc_core::jsmath as m;

const K_EQ: f64 = 2.0;
const LB: f64 = 2.20462;
/// sr71damage.js `clamp`: `v < a ? a : v > b ? b : v`.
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

/// What the hit zones need of sr71geo.js: `G.NAC.bl`, `G.NAC.y`, `G.NAC.tilt` (`nacY(X) = y + tilt (X - 20)`), the
/// model frame's origin (`toZ(X) = X - X_CG`, `toY(Y) = Y - Y_CG`) and `G.CHUTE_X`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sr71Geo {
    pub nac_bl: f64,
    pub nac_y: f64,
    pub nac_tilt: f64,
    pub x_cg: f64,
    pub y_cg: f64,
    pub chute_x: f64,
}
impl Sr71Geo {
    fn to_z(self, x: f64) -> f64 {
        x - self.x_cg
    }
    fn to_y(self, y: f64) -> f64 {
        y - self.y_cg
    }
    fn nac_y(self, x: f64) -> f64 {
        self.nac_y + self.nac_tilt * (x - 20.0)
    }
}

/// `SR71_PARTS`: the components (id, weight, zones) with their names and sources.
pub fn sr71_parts(g: &Sr71Geo) -> Vec<(Part, &'static str, &'static str)> {
    let bl = g.nac_bl;
    let n_y = |x: f64| g.to_y(g.nac_y(x));
    #[allow(clippy::too_many_arguments)]
    let cap = |x: f64, y0: f64, x0: f64, x1: f64, y1: f64, xx1: f64, r: f64| HitZone {
        a: [x, y0, g.to_z(x0)],
        b: Some([x1, y1, g.to_z(xx1)]),
        r: Some(r),
    };
    let nac = |s: f64, x0: f64, x1: f64, r: f64, dy: f64| cap(s * bl, n_y(x0) + dy, x0, s * bl, n_y(x1) + dy, x1, r);
    let ty = |y: f64| g.to_y(y);
    let p = |id: &str, w: f64, zones: Vec<HitZone>| Part { id: id.into(), w, zones };
    vec![
        (
            p("engL", 1.0, vec![nac(-1.0, 20.6, 28.2, 0.8, 0.0)]),
            "LEFT J58",
            "fig. 1-12 tach / EGT / FF / oil, FIRE light 28",
        ),
        (p("engR", 1.0, vec![nac(1.0, 20.6, 28.2, 0.8, 0.0)]), "RIGHT J58", "as engL"),
        (
            p("inletL", 0.6, vec![nac(-1.0, 16.97, 20.4, 0.75, 0.0)]),
            "LEFT INLET (SPIKE / BYPASS)",
            "fig. 1-12 spike / bypass indicators 1, 3, RESTART 50",
        ),
        (p("inletR", 0.6, vec![nac(1.0, 16.97, 20.4, 0.75, 0.0)]), "RIGHT INLET (SPIKE / BYPASS)", "as inletL"),
        (
            p(
                "fuel",
                1.5,
                vec![
                    cap(0.0, ty(2.0), 9.5, 0.0, ty(2.0), 27.5, 1.2),
                    cap(-3.2, ty(1.6), 17.0, -3.2, ty(1.6), 25.0, 0.5),
                    cap(3.2, ty(1.6), 17.0, 3.2, ty(1.6), 25.0, 0.5),
                ],
            ),
            "FUEL TANKS (JP-7)",
            "fig. 1-13 fuel quantity 11, tank pressure 30, LN2 15",
        ),
        (
            p("hydA", 0.45, vec![cap(-6.5, ty(1.55), 24.0, -6.5, ty(1.55), 29.5, 0.5)]),
            "A HYDRAULICS (FLIGHT CONTROLS)",
            "fig. 1-12 A / B gauge 38",
        ),
        (
            p("hydB", 0.45, vec![cap(6.5, ty(1.55), 24.0, 6.5, ty(1.55), 29.5, 0.5)]),
            "B HYDRAULICS (FLIGHT CONTROLS)",
            "as hydA",
        ),
        (
            p("hydL", 0.4, vec![nac(-1.0, 21.5, 25.0, 0.45, -0.6)]),
            "L HYDRAULICS (INLET / GEAR / BRAKES)",
            "fig. 1-12 L / R gauge 37",
        ),
        (p("hydR", 0.4, vec![nac(1.0, 21.5, 25.0, 0.45, -0.6)]), "R HYDRAULICS (INLET / ALT BRAKES)", "as hydL"),
        (
            p(
                "elec",
                0.4,
                vec![
                    cap(-1.4, ty(1.9), 8.5, -1.4, ty(1.9), 11.0, 0.45),
                    cap(1.4, ty(1.9), 8.5, 1.4, ty(1.9), 11.0, 0.45),
                ],
            ),
            "ELECTRICS (GENERATORS / BUSES)",
            "fig. 1-13 generator 23, battery / EMER AC BUS 18-19",
        ),
        (
            p("sas", 0.35, vec![cap(0.0, ty(1.9), 11.0, 0.0, ty(1.9), 13.5, 0.5)]),
            "SAS / AUTOPILOT",
            "fig. 1-15 SAS channel lights 15, A/P OFF 1",
        ),
        (
            p("ans", 0.3, vec![cap(0.0, ty(2.6), 9.2, 0.0, ty(2.6), 10.6, 0.45)]),
            "ASTRO-INERTIAL NAV (ANS)",
            "fig. 1-12 display mode ANS / attitude ref ANS 32, 39",
        ),
        (
            p(
                "recon",
                0.5,
                vec![
                    cap(0.0, ty(1.95), 0.9, 0.0, ty(1.95), 4.5, 0.6),
                    cap(-1.6, ty(1.85), 12.0, -1.6, ty(1.85), 16.0, 0.4),
                    cap(1.6, ty(1.85), 12.0, 1.6, ty(1.85), 16.0, 0.4),
                ],
            ),
            "SENSORS (OBC / TEOC BAYS)",
            "fig. 4-29 OBC POWER ON / FAIL",
        ),
        (
            p("canopy", 0.3, vec![cap(0.0, ty(2.75), 5.3, 0.0, ty(2.8), 8.9, 0.45)]),
            "CANOPIES",
            "fig. 1-13 cabin altitude 40",
        ),
        (
            p(
                "gear",
                0.35,
                vec![
                    cap(-2.54, ty(1.3), 21.6, -2.54, ty(1.3), 23.8, 0.5),
                    cap(2.54, ty(1.3), 21.6, 2.54, ty(1.3), 23.8, 0.5),
                    cap(0.0, ty(1.3), 10.1, 0.0, ty(1.3), 11.1, 0.35),
                ],
            ),
            "LANDING GEAR",
            "fig. 1-13 gear lights 36, gear signal release 34",
        ),
        (
            p("chute", 0.2, vec![cap(0.0, ty(2.86), g.chute_x - 0.8, 0.0, ty(2.86), g.chute_x + 0.8, 0.4)]),
            "DRAG CHUTE",
            "fig. 1-12 drag chute handle 8",
        ),
        (
            p(
                "airframe",
                1.3,
                vec![
                    cap(-6.0, ty(1.58), 19.0, -6.0, ty(1.58), 23.0, 1.2),
                    cap(6.0, ty(1.58), 19.0, 6.0, ty(1.58), 23.0, 1.2),
                    cap(-3.6, ty(3.4), 27.0, -3.6, ty(4.5), 30.0, 0.5),
                    cap(3.6, ty(3.4), 27.0, 3.6, ty(4.5), 30.0, 0.5),
                ],
            ),
            "AIRFRAME",
            "structure: A.damage (overstress, overspeed)",
        ),
    ]
}

/// `SR71_ANNUNC`: the annunciator's legends, 1 = caution (amber), 2 = warning (red).
pub const SR71_ANNUNC: [(&str, u8); 25] = [
    ("L GEN OUT", 1),
    ("R GEN OUT", 1),
    ("EMER BUS", 1),
    ("L OIL PRESS", 1),
    ("R OIL PRESS", 1),
    ("A HYD", 1),
    ("B HYD", 1),
    ("L HYD", 1),
    ("R HYD", 1),
    ("FLT CONT HYD", 2),
    ("FUEL QTY LOW", 1),
    ("TANK PRESS", 1),
    ("LN2 QTY LOW", 1),
    ("PITCH SAS", 1),
    ("ROLL SAS", 1),
    ("YAW SAS", 1),
    ("ANS FAIL", 1),
    ("OBC FAIL", 1),
    ("CANOPY UNSAFE", 1),
    ("CABIN ALT", 1),
    ("GEAR", 1),
    ("CHUTE", 1),
    ("L FUEL SHUTOFF", 1),
    ("R FUEL SHUTOFF", 1),
    ("STRUCT", 2),
];

/// What the model reports.
#[derive(Clone, Debug, PartialEq)]
pub enum Sr71DmgEvent {
    Hit(String),
    Fire(usize),
    FireOut(usize),
    /// `{ e: 'flameout', k, why }`: 'shutoff' (true) or 'damage'
    Flameout(usize, bool),
    Shutoff(usize),
    ShutoffOpen(usize),
    ApOff,
    AnsFail,
}

/// `D.mods` (= the JS's `A.dm`): the flight model's part ([`Dm`]) and the cockpit's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sr71Mods {
    pub dm: Dm,
    /// the cameras' strip width factor (0 = OBC FAIL)
    pub recon_k: f64,
    /// the ANS bearing error (rad, game); `None` = no nav solution
    pub nav_err: Option<f64>,
    pub bus: bool,
    pub power: bool,
    pub ap_ok: bool,
    pub ans_ok: bool,
    pub oil: [f64; 2],
    /// A, B, L, R
    pub hyd_p: [f64; 4],
}

/// `createSR71Damage(rng)`: the state (the dice are passed to each call that draws).
#[derive(Clone, Debug)]
pub struct Sr71Damage {
    pub c: Components,
    pub fire: [bool; 2],
    pub fire_t: [f64; 2],
    pub shutoff: [bool; 2],
    /// A, B, L, R
    pub hyd_q: [f64; 4],
    pub hyd_p: [f64; 4],
    pub ln2: f64,
    pub tank_p: f64,
    pub gens: [bool; 2],
    pub batt: f64,
    pub cabin_alt: f64,
    pub oil: [f64; 2],
    pub derich: [bool; 2],
    pub events: Vec<Sr71DmgEvent>,
    pub mods: Option<Sr71Mods>,
    pub caution: bool,
    pub warning: bool,
    pub caution_ack: bool,
    pub warning_ack: bool,
    /// `D.lit` (a Set: insertion order)
    pub lit: Vec<&'static str>,
    /// `D.leak` (undefined until the first update)
    pub leak: Option<f64>,
    /// `D._key` / `D._warn`: the master lights' memory (undefined until the first update)
    pub key: Option<String>,
    pub warn_mem: Option<bool>,
}

const A_: usize = 0;
const B_: usize = 1;
const L_: usize = 2;
const R_: usize = 3;

impl Sr71Damage {
    pub fn new(g: &Sr71Geo) -> Sr71Damage {
        Sr71Damage {
            c: Components::new(sr71_parts(g).into_iter().map(|p| p.0).collect()),
            fire: [false; 2],
            fire_t: [0.0; 2],
            shutoff: [false; 2],
            hyd_q: [1.0; 4],
            hyd_p: [0.0; 4],
            ln2: 1.0,
            tank_p: 1.0,
            gens: [true; 2],
            batt: 1.0,
            cabin_alt: 26000.0,
            oil: [1.0; 2],
            derich: [false; 2],
            events: Vec::new(),
            mods: None,
            caution: false,
            warning: false,
            caution_ack: false,
            warning_ack: false,
            lit: Vec::new(),
            leak: None,
            key: None,
            warn_mem: None,
        }
    }
    pub fn hp(&self, id: &str) -> f64 {
        self.c.hp[self.i(id)]
    }
    pub fn set_hp(&mut self, id: &str, v: f64) {
        let i = self.i(id);
        self.c.hp[i] = v;
    }
    fn i(&self, id: &str) -> usize {
        self.c.index(id).unwrap_or_else(|| panic!("no part {id}"))
    }
    /// `D.reset()`.
    pub fn reset(&mut self) {
        self.c.reset();
        self.fire = [false; 2];
        self.fire_t = [0.0; 2];
        self.shutoff = [false; 2];
        self.hyd_q = [1.0; 4];
        self.ln2 = 1.0;
        self.batt = 1.0;
        self.lit.clear();
        self.caution_ack = false;
        self.warning_ack = false;
    }
    /// `D.hit(amount, part, A)`: an engine below 35 % may catch fire; a holed tank with the nitrogen gone may too;
    /// the airframe adds to `A.damage`.
    pub fn hit(&mut self, amount: f64, part: HitAt, a: Option<&mut Sr71>, rng: &mut dyn Dice) -> String {
        let i = self.c.hit(amount, part, rng);
        let id = self.c.table[i].id.clone();
        let k: i32 = if id == "engL" {
            0
        } else if id == "engR" {
            1
        } else {
            -1
        };
        if k >= 0 && self.c.hp[i] < 0.35 && self.c.hp[i] > 0.0 && !self.fire[k as usize] && rng.random() < 0.5 {
            self.ignite(k as usize);
        }
        if id == "fuel" && self.ln2 <= 0.02 && rng.random() < 0.3 {
            let k = if rng.random() < 0.5 { 0 } else { 1 };
            self.ignite(k);
        }
        if id == "airframe"
            && let Some(a) = a
        {
            a.damage = min(1.2, crate::or0(Some(a.damage)) + amount * 0.6);
        }
        self.events.push(Sr71DmgEvent::Hit(id.clone()));
        id
    }
    /// `D.burst(dir, power, A)`: an SA-2 class warhead's fragments (dir: model-frame unit vector toward the burst).
    pub fn burst(&mut self, dir: &[f64; 3], power: f64, a: Option<&mut Sr71>, rng: &mut dyn Dice) -> Vec<String> {
        let n = 3.0 + m::round(rng.random() * 4.0);
        let ids = self.c.burst(dir, 0.32 * power, n as u32, rng);
        for &i in &ids {
            let id = &self.c.table[i].id;
            let k: i32 = if id == "engL" {
                0
            } else if id == "engR" {
                1
            } else {
                -1
            };
            if k >= 0 && self.c.hp[i] < 0.35 && !self.fire[k as usize] && rng.random() < 0.5 {
                self.ignite(k as usize);
            }
        }
        if let Some(a) = a {
            let r = rng.random();
            a.damage = min(1.2, crate::or0(Some(a.damage)) + 0.12 * power * (0.6 + r * 0.8));
        }
        ids.iter().map(|&i| self.c.table[i].id.clone()).collect()
    }
    /// `D.ignite(k)`.
    pub fn ignite(&mut self, k: usize) {
        if self.fire[k] {
            return;
        }
        self.fire[k] = true;
        self.fire_t[k] = 0.0;
        self.events.push(Sr71DmgEvent::Fire(k));
    }
    /// `D.shutoffToggle(k)`: the EMERGENCY FUEL SHUTOFF (again: the valve re-opens).
    pub fn shutoff_toggle(&mut self, k: usize) -> bool {
        self.shutoff[k] = !self.shutoff[k];
        self.events.push(if self.shutoff[k] { Sr71DmgEvent::Shutoff(k) } else { Sr71DmgEvent::ShutoffOpen(k) });
        self.shutoff[k]
    }
    /// `D.damaged()`.
    pub fn damaged(&self) -> bool {
        self.c.damaged() || self.fire[0] || self.fire[1]
    }
    /// `D.repair(k)`.
    pub fn repair(&mut self, k: f64) {
        self.c.repair(k, 0.0);
        if k >= 1.0 {
            self.fire = [false; 2];
            self.shutoff = [false; 2];
            self.hyd_q = [1.0; 4];
            self.ln2 = 1.0;
            self.batt = 1.0;
            self.cabin_alt = 0.0;
        }
    }
    /// `D.update(dt, A)`: fires, leaks, nitrogen, hydraulic fluid, generators, the effects into `A.dm`, the lamps; the
    /// events since the last update.
    pub fn update(&mut self, dt: f64, a: &mut Sr71, rng: &mut dyn Dice) -> Vec<Sr71DmgEvent> {
        let mut out = std::mem::take(&mut self.events);
        let wind = a.mach > 0.5;
        let ia = self.i("airframe");
        self.c.hp[ia] = clamp(1.0 - crate::or0(Some(a.damage)), 0.0, 1.0);
        // engine fires: eat the engine, the hydraulics in that nacelle, slowly the wing; out once the fuel is shut off
        for k in 0..2 {
            if !self.fire[k] {
                continue;
            }
            self.fire_t[k] += dt;
            let eid = self.i(if k == 1 { "engR" } else { "engL" });
            let hid = self.i(if k == 1 { "hydR" } else { "hydL" });
            let fid = self.i(if k == 1 { "hydB" } else { "hydA" });
            self.c.hp[eid] = max(0.0, self.c.hp[eid] - 0.03 * dt);
            self.c.hp[hid] = max(0.0, self.c.hp[hid] - 0.012 * dt);
            self.c.hp[fid] = max(0.0, self.c.hp[fid] - 0.004 * dt);
            a.damage = crate::or0(Some(a.damage)) + (if self.fire_t[k] > 60.0 { 0.012 } else { 0.002 }) * dt;
            if (self.shutoff[k] && rng.random() < dt / 4.0)
                || (self.c.hp[eid] <= 0.0 && self.fire_t[k] > 20.0 && !a.eng[k].run && rng.random() < dt / 10.0)
            {
                self.fire[k] = false;
                out.push(Sr71DmgEvent::FireOut(k));
            }
        }
        // engines: dead = flameout; shut off = no fuel
        for k in 0..2 {
            let hv = self.hp(if k == 1 { "engR" } else { "engL" });
            let e = &mut a.eng[k];
            if e.run && (hv <= 0.04 || self.shutoff[k]) {
                e.run = false;
                out.push(Sr71DmgEvent::Flameout(k, self.shutoff[k]));
            }
            if e.start > 0.0 && (hv <= 0.04 || self.shutoff[k]) {
                e.start = 0.0;
            }
            self.oil[k] = if e.n > 0.3 { clamp(if hv < 0.5 { hv * 1.6 } else { 1.0 }, 0.0, 1.0) } else { 0.0 };
            self.derich[k] = e.run && e.egt > 860.0;
        }
        // fuel: holed tanks leak (kg/s of the world clock)
        let hf = self.hp("fuel");
        let leak = if hf < 0.85 { (0.85 - hf) * 26.0 / K_EQ } else { 0.0 };
        if leak > 0.0 && a.fuel > 0.0 {
            a.fuel = max(0.0, a.fuel - leak * dt);
        }
        self.leak = Some(leak);
        // liquid nitrogen: pressurises and inerts the tanks as they empty; a holed tank vents it
        self.ln2 = max(0.0, self.ln2 - dt / (3.0 * 3600.0) * (1.0 + 10.0 * max(0.0, 0.85 - hf)));
        self.tank_p = if self.ln2 > 0.02 { clamp(1.2 - (0.85 - min(0.85, hf)) * 1.4, 0.2, 1.0) } else { 0.1 };
        // hydraulics: the pump runs on its engine (or the windmill at speed); a damaged system leaks its fluid away
        let turn = [
            a.eng[0].n > 0.3 || (wind && self.hp("engL") > 0.05),
            a.eng[1].n > 0.3 || (wind && self.hp("engR") > 0.05),
        ];
        for (s, id, k) in [(A_, "hydA", 0), (B_, "hydB", 1), (L_, "hydL", 0), (R_, "hydR", 1)] {
            let hv = self.hp(id);
            if hv < 0.6 {
                self.hyd_q[s] = max(0.0, self.hyd_q[s] - (0.6 - hv) * 0.08 * dt);
            }
            self.hyd_p[s] = if turn[k] && self.hyd_q[s] > 0.05 && hv > 0.1 {
                3100.0 * (if hv < 0.4 { 0.75 } else { 1.0 })
            } else {
                0.0
            };
        }
        let ab = (if self.hyd_p[A_] > 1500.0 { 1 } else { 0 }) + (if self.hyd_p[B_] > 1500.0 { 1 } else { 0 });
        // electrics: one generator on each engine; damage takes the left, then both
        let elec = self.hp("elec");
        self.gens = [elec > 0.5 && a.eng[0].n > 0.5, elec > 0.25 && a.eng[1].n > 0.5];
        let bus = self.gens[0] || self.gens[1];
        if !bus {
            self.batt = max(0.0, self.batt - dt / 1800.0);
        }
        let power = bus || self.batt > 0.0;
        // SAS channels and the autopilot riding on them
        let sas = self.hp("sas");
        let (sas_pitch, sas_roll, sas_yaw) = (sas > 0.3 && power, sas > 0.15 && power, sas > 0.6 && power);
        a.sas = [sas_pitch, sas_roll, sas_yaw];
        let ap_ok = sas > 0.4 && bus;
        if a.ap.on && !ap_ok {
            a.ap.on = false;
            out.push(Sr71DmgEvent::ApOff);
        }
        let ans = self.hp("ans");
        let ans_ok = ans > 0.15 && bus;
        if a.ap.on && !ans_ok && a.ap.roll_hdg {
            a.ap.roll_hdg = false;
            a.ap.bank = 0.0;
            out.push(Sr71DmgEvent::AnsFail);
        }
        // canopy: cracked = drag and a cabin that will not hold pressure; gone = a lot of drag
        let can = self.hp("canopy");
        let cab_t = if can < 0.5 { a.alt_ft } else { 26000.0 * clamp(a.alt_ft / 80000.0, 0.1, 1.0) };
        self.cabin_alt += (cab_t - self.cabin_alt) * min(1.0, dt * (if can < 0.5 { 0.5 } else { 0.05 }));
        // gear: L hydraulics lower it (free fall is the alternate: slower); damaged = jammed
        let gear_hyd = self.hyd_p[L_] > 1500.0;
        let brakes = gear_hyd || self.hyd_p[R_] > 1500.0;
        let eng_h = [self.hp("engL"), self.hp("engR")];
        let inl = [self.hp("inletL"), self.hp("inletR")];
        let (gear, chute, airframe, recon) = (self.hp("gear"), self.hp("chute"), self.hp("airframe"), self.hp("recon"));
        let dm = Dm {
            thrust: [0, 1].map(|k| {
                let v = eng_h[k];
                (if v > 0.04 { 0.35 + 0.65 * v } else { 0.0 }) * (if self.derich[k] { 0.85 } else { 1.0 })
            }),
            egt: [0, 1].map(|k| (1.0 - eng_h[k]) * 140.0 + (if self.fire[k] { 120.0 } else { 0.0 })),
            unstart_hz: [0, 1].map(|k| if inl[k] < 0.8 { (0.8 - inl[k]) * 0.04 } else { 0.0 }),
            spike_stuck: [0, 1].map(|k| inl[k] < 0.4 || self.hyd_p[if k == 1 { R_ } else { L_ }] < 1500.0),
            no_restart: [0, 1].map(|k| inl[k] < 0.15),
            rate: if ab == 2 {
                1.0
            } else if ab == 1 {
                0.55
            } else {
                0.04
            },
            gear_rate: if gear < 0.2 {
                0.0
            } else if gear_hyd {
                1.0
            } else {
                0.45
            },
            gear_tol: 0.55 + 0.45 * gear,
            chute_bad: chute < 0.4,
            brakes: if brakes { 1.0 } else { 0.0 },
            steer: gear_hyd || self.hyd_p[R_] > 1500.0,
            drag: (if can < 0.15 {
                0.03
            } else if can < 0.5 {
                0.004
            } else {
                0.0
            }) + (1.0 - airframe) * 0.004
                + (1.0 - min(inl[0], inl[1])) * 0.002,
        };
        let recon_k = if recon < 0.2 || !bus { 0.0 } else { 0.4 + 0.6 * recon };
        let mods = Sr71Mods {
            dm,
            recon_k,
            nav_err: if ans_ok { Some((1.0 - ans) * 0.25) } else { None },
            bus,
            power,
            ap_ok,
            ans_ok,
            oil: self.oil,
            hyd_p: self.hyd_p,
        };
        self.mods = Some(mods);
        a.dm = Some(dm);
        // the lamps
        let e = &a.eng;
        let mut l: Vec<&'static str> = Vec::new();
        let add = |l: &mut Vec<&'static str>, t: &'static str| {
            if !l.contains(&t) {
                l.push(t);
            }
        };
        if !self.gens[0] {
            add(&mut l, "L GEN OUT");
        }
        if !self.gens[1] {
            add(&mut l, "R GEN OUT");
        }
        if !bus {
            add(&mut l, "EMER BUS");
        }
        if e[0].run && self.oil[0] < 0.5 {
            add(&mut l, "L OIL PRESS");
        }
        if e[1].run && self.oil[1] < 0.5 {
            add(&mut l, "R OIL PRESS");
        }
        for (s, t) in [(A_, "A HYD"), (B_, "B HYD"), (L_, "L HYD"), (R_, "R HYD")] {
            if self.hyd_p[s] < 1500.0 && (e[0].n > 0.3 || e[1].n > 0.3 || wind) {
                add(&mut l, t);
            }
        }
        if ab == 0 && !a.on_ground {
            add(&mut l, "FLT CONT HYD");
        }
        if a.fuel * LB < 18000.0 {
            add(&mut l, "FUEL QTY LOW");
        }
        if self.tank_p < 0.6 {
            add(&mut l, "TANK PRESS");
        }
        if self.ln2 < 0.15 {
            add(&mut l, "LN2 QTY LOW");
        }
        if !sas_pitch {
            add(&mut l, "PITCH SAS");
        }
        if !sas_roll {
            add(&mut l, "ROLL SAS");
        }
        if !sas_yaw {
            add(&mut l, "YAW SAS");
        }
        if !ans_ok {
            add(&mut l, "ANS FAIL");
        }
        if recon_k == 0.0 {
            add(&mut l, "OBC FAIL");
        }
        if can < 0.5 || a.canopy > 0.05 && !a.on_ground {
            add(&mut l, "CANOPY UNSAFE");
        }
        if self.cabin_alt > 30000.0 {
            add(&mut l, "CABIN ALT");
        }
        if gear < 0.5 || (a.gear_cmd != m::round(a.gear) && dm.gear_rate == 0.0) {
            add(&mut l, "GEAR");
        }
        if chute < 0.4 {
            add(&mut l, "CHUTE");
        }
        if self.shutoff[0] {
            add(&mut l, "L FUEL SHUTOFF");
        }
        if self.shutoff[1] {
            add(&mut l, "R FUEL SHUTOFF");
        }
        if airframe < 0.35 {
            add(&mut l, "STRUCT");
        }
        self.lit = l;
        // master lights: a new caution / warning lights them until pushed (ack)
        let has = |t: &str| self.lit.contains(&t);
        let warn = self.fire[0] || self.fire[1] || has("FLT CONT HYD") || has("STRUCT");
        let caut = !self.lit.is_empty() || self.derich[0] || self.derich[1];
        let key =
            self.lit.join("|") + (if self.derich[0] { "D0" } else { "" }) + (if self.derich[1] { "D1" } else { "" });
        if self.key.as_deref() != Some(key.as_str()) {
            // (the JS compares the lengths in UTF-16 units; the legends are ASCII)
            if key.len() > self.key.as_deref().unwrap_or("").len() {
                self.caution_ack = false;
            }
            self.key = Some(key);
        }
        if warn && self.warn_mem != Some(true) {
            self.warning_ack = false;
        }
        self.warn_mem = Some(warn);
        self.caution = caut && !self.caution_ack;
        self.warning = warn && !self.warning_ack;
        out
    }
    /// `D.ack()`: MASTER CAUTION / WARNING pushed.
    pub fn ack(&mut self) {
        self.caution_ack = true;
        self.warning_ack = true;
    }
    /// `D.lamp(legend)`: 0 off, 1 caution, 2 warning.
    pub fn lamp(&self, legend: &str) -> u8 {
        if self.lit.contains(&legend) { SR71_ANNUNC.iter().find(|a| a.0 == legend).map_or(1, |a| a.1) } else { 0 }
    }
    /// `D.cautions()`: the HUD's caution line.
    pub fn cautions(&self) -> Vec<&'static str> {
        let mut c = Vec::new();
        if self.fire[0] {
            c.push("L FIRE");
        }
        if self.fire[1] {
            c.push("R FIRE");
        }
        if self.derich[0] {
            c.push("L DERICH");
        }
        if self.derich[1] {
            c.push("R DERICH");
        }
        c.extend(self.lit.iter().copied());
        c
    }
}
