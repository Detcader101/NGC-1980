//! The C-130H / KC-130R component damage model: port of `game/js/units/air/c130damage.js` on
//! [`ngc_core::damagecore`]. Hits break systems; the effects reach the flight model ([`crate::c130::C130`]) through
//! `A.dm` and the engine fields it has (`e.hp`, `e.fire`, `e.cond`), and the crew stations through lamps (the flight
//! engineer's panel). The AI crew's emergency procedure is [`C130Damage::ai_crew`].
//!
//! What the JS also writes onto the sim for the cockpit's gauges only (the flight model never reads them: `e.oilK`,
//! `e.oilHot`, `e.oilQf`, `e.firePulled`, `S.hydGauge`) is kept here ([`C130Damage::gauges`],
//! [`C130Damage::fire_pulled`], [`C130Damage::hyd_gauge`]): the C-130 sim struct has no such fields.
//!
//! The dice: the JS model draws from the generator it was created with (`rng`, shared with its components); every
//! call that draws takes it as `rng`.

use crate::c130::{C130, Cond, Dm, Fire};
use crate::max;
use ngc_core::damagecore::{Components, HitAt, HitZone, Part};
use ngc_core::dice::Dice;
use ngc_core::jsmath as m;

/// c130damage.js `clamp`: `v < a ? a : v > b ? b : v` (NaN passes).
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

const EX: [f64; 4] = [-9.70, -4.84, 4.84, 9.70];
const EY: f64 = 1.30;
fn cap(a: [f64; 3], b: [f64; 3], r: f64) -> HitZone {
    HitZone { a, b: Some(b), r: Some(r) }
}

/// `C130_PARTS`: id, name, weight, zones (model frame), source note.
pub fn c130_parts() -> Vec<(Part, &'static str, &'static str)> {
    let mut v = Vec::new();
    let names_e = ["NO. 1 ENGINE (T56)", "NO. 2 ENGINE (T56)", "NO. 3 ENGINE (T56)", "NO. 4 ENGINE (T56)"];
    let names_p =
        ["NO. 1 PROPELLER (54H60)", "NO. 2 PROPELLER (54H60)", "NO. 3 PROPELLER (54H60)", "NO. 4 PROPELLER (54H60)"];
    for k in 0..4 {
        v.push((
            Part { id: format!("eng{}", k + 1), w: 0.75, zones: vec![cap([EX[k], EY, -3.4], [EX[k], EY, 2.2], 0.75)] },
            names_e[k],
            "T56 power section, oil, RGB; FIRE handle",
        ));
    }
    for k in 0..4 {
        v.push((
            Part {
                id: format!("prop{}", k + 1),
                w: 0.35,
                zones: vec![cap([EX[k] - 1.6, EY, -4.6], [EX[k] + 1.6, EY, -4.6], 0.4)],
            },
            names_p[k],
            "54H60 governor / pitch lock / feather",
        ));
    }
    let p = |id: &str, w: f64, zones: Vec<HitZone>| Part { id: id.into(), w, zones };
    v.push((p("fuelL", 0.9, vec![cap([-2.4, 1.9, 0.2], [-15.0, 2.1, 0.8], 0.6)]), "LEFT WING TANKS", "main 1-2 + aux"));
    v.push((p("fuelR", 0.9, vec![cap([2.4, 1.9, 0.2], [15.0, 2.1, 0.8], 0.6)]), "RIGHT WING TANKS", "main 3-4 + aux"));
    v.push((
        p("hydUtil", 0.45, vec![cap([-2.2, -1.8, -1.0], [-2.2, -1.8, 2.0], 0.6)]),
        "UTILITY HYDRAULICS",
        "pumps on 1 and 2",
    ));
    v.push((
        p("hydBoost", 0.4, vec![cap([2.2, -1.8, -1.0], [2.2, -1.8, 2.0], 0.6)]),
        "BOOSTER HYDRAULICS",
        "pumps on 3 and 4",
    ));
    v.push((
        p("hydAux", 0.25, vec![cap([1.6, -1.6, -6.0], [1.6, -1.6, -4.0], 0.5)]),
        "AUXILIARY HYDRAULICS",
        "electric pump: ramp, emergency brakes",
    ));
    v.push((
        p(
            "flaps",
            0.45,
            vec![cap([-12.0, 1.8, 3.0], [-2.5, 1.8, 3.0], 0.4), cap([2.5, 1.8, 3.0], [12.0, 1.8, 3.0], 0.4)],
        ),
        "FLAPS",
        "Fowler flaps, utility motor",
    ));
    v.push((
        p(
            "gear",
            0.35,
            vec![
                cap([-2.18, -2.2, -0.6], [-2.18, -2.2, 1.6], 0.55),
                cap([2.18, -2.2, -0.6], [2.18, -2.2, 1.6], 0.55),
                cap([0.0, -2.2, -9.6], [0.0, -2.2, -8.9], 0.4),
            ],
        ),
        "LANDING GEAR",
        "utility; emergency extension",
    ));
    v.push((p("ramp", 0.4, vec![cap([0.0, -1.2, 8.4], [0.0, 0.6, 12.5], 1.2)]), "RAMP / CARGO DOOR", "aux hydraulics"));
    v.push((
        p("elec", 0.35, vec![cap([0.0, -1.2, -9.5], [0.0, -1.2, -8.0], 0.6)]),
        "ELECTRICS (GENERATORS)",
        "four AC generators + ATM",
    ));
    v.push((
        p("avionics", 0.3, vec![cap([0.0, -0.4, -13.5], [0.0, -0.4, -11.5], 0.7)]),
        "AUTOPILOT / NAV RADAR",
        "APN-59 radar, autopilot",
    ));
    v.push((
        p(
            "airframe",
            1.3,
            vec![
                cap([0.0, 0.4, -7.0], [0.0, 0.4, 7.0], 1.9),
                cap([0.0, 3.5, 12.0], [0.0, 8.5, 14.5], 0.9),
                cap([-19.0, 2.1, 1.0], [-12.0, 2.1, 1.0], 0.5),
                cap([12.0, 2.1, 1.0], [19.0, 2.1, 1.0], 0.5),
            ],
        ),
        "AIRFRAME",
        "fuselage, empennage, outer wings",
    ));
    v
}

/// What the model reports (`D.events` and `update`'s list).
#[derive(Clone, Debug, PartialEq)]
pub enum C130DmgEvent {
    /// `{ e: 'hit', part }`
    Hit(String),
    Fire(usize),
    FireOut(usize),
    Seized(usize),
}
/// The oil gauges of one engine (`e.oilK`, `e.oilHot`, `e.oilQf`), written by `update`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OilGauge {
    pub oil_k: f64,
    pub oil_hot: f64,
    pub oil_qf: f64,
}
/// The copilot's hydraulic panel (`S.hydGauge`: psi x 1000 by legend).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HydGauge {
    pub utility: f64,
    pub booster: f64,
    pub aux: f64,
    pub brakes: f64,
    pub emer_brk: f64,
    pub rudder: f64,
}

/// `createC130Damage(rng)`: the state.
#[derive(Clone, Debug)]
pub struct C130Damage {
    pub c: Components,
    pub fire: [bool; 4],
    pub fire_t: [f64; 4],
    pub bottles: f64,
    pub oil_q: [f64; 4],
    pub oil_leak: [f64; 4],
    /// `hydP` / `hydQ`: utility, booster, auxiliary
    pub hyd_p: [f64; 3],
    pub hyd_q: [f64; 3],
    /// `D.gen`: the four generators on line
    pub gens: [bool; 4],
    pub leak: f64,
    /// `leakL` / `leakR` (undefined until the first update)
    pub leak_l: Option<f64>,
    pub leak_r: Option<f64>,
    pub crew: [f64; 4],
    pub events: Vec<C130DmgEvent>,
    /// `D.lit` (a Set: insertion order)
    pub lit: Vec<String>,
    pub mods: Option<Dm>,
    pub ap_ok: bool,
    /// `e.firePulled` (the sim's in the JS; undefined until a handle is pulled or `clearSim`)
    pub fire_pulled: [Option<bool>; 4],
    /// `e.oilK` / `e.oilHot` / `e.oilQf` (undefined until the first update)
    pub gauges: [Option<OilGauge>; 4],
    pub hyd_gauge: Option<HydGauge>,
}

impl Default for C130Damage {
    fn default() -> Self {
        Self::new()
    }
}

const UTIL: usize = 0;
const BOOST: usize = 1;
const AUX: usize = 2;

impl C130Damage {
    pub fn new() -> C130Damage {
        C130Damage {
            c: Components::new(c130_parts().into_iter().map(|p| p.0).collect()),
            fire: [false; 4],
            fire_t: [0.0; 4],
            bottles: 2.0,
            oil_q: [1.0; 4],
            oil_leak: [0.0; 4],
            hyd_p: [0.0; 3],
            hyd_q: [1.0; 3],
            gens: [true; 4],
            leak: 0.0,
            leak_l: None,
            leak_r: None,
            crew: [0.0; 4],
            events: Vec::new(),
            lit: Vec::new(),
            mods: None,
            ap_ok: true,
            fire_pulled: [None; 4],
            gauges: [None; 4],
            hyd_gauge: None,
        }
    }
    /// `D.hp[id]`.
    pub fn hp(&self, id: &str) -> f64 {
        self.c.hp[self.c.index(id).unwrap_or_else(|| panic!("no part {id}"))]
    }
    pub fn set_hp(&mut self, id: &str, v: f64) {
        let i = self.c.index(id).unwrap_or_else(|| panic!("no part {id}"));
        self.c.hp[i] = v;
    }
    fn h(&self, id: &str) -> f64 {
        self.hp(id)
    }
    /// `D.reset()`.
    pub fn reset(&mut self) {
        self.c.reset();
        self.repair(1.0);
    }
    /// `D.hit(amount, part)`: amount ~0.2 = a 23 mm-class hit. Engines: a fire below 40 %, oil leaks.
    pub fn hit(&mut self, amount: f64, part: HitAt, rng: &mut dyn Dice) -> String {
        let i = self.c.hit(amount, part, rng);
        let id = self.c.table[i].id.clone();
        self.events.push(C130DmgEvent::Hit(id.clone()));
        let k: i32 = if let Some(n) = id.strip_prefix("eng") { n[..1].parse::<i32>().unwrap() - 1 } else { -1 };
        if k >= 0 {
            let k = k as usize;
            if rng.random() < 0.45 {
                let r = rng.random();
                self.oil_leak[k] = max(self.oil_leak[k], 0.004 + r * 0.012); // per s of the quantity
            }
            let hv = self.c.hp[i];
            if hv < 0.4 && hv > 0.0 && !self.fire[k] && rng.random() < 0.5 {
                self.ignite(k);
            }
        }
        if (id == "fuelL" || id == "fuelR") && self.c.hp[i] < 0.3 && rng.random() < 0.15 {
            let k = if id == "fuelL" {
                if rng.random() < 0.5 { 0 } else { 1 }
            } else if rng.random() < 0.5 {
                2
            } else {
                3
            };
            self.ignite(k);
        }
        id
    }
    /// `D.ignite(k)`.
    pub fn ignite(&mut self, k: usize) {
        if self.fire[k] {
            return;
        }
        self.fire[k] = true;
        self.fire_t[k] = 0.0;
        self.crew[k] = 0.0;
        self.events.push(C130DmgEvent::Fire(k));
    }
    /// `D.pullFire(k, S)`: the FIRE handle: fuel off, feather, one bottle; what happened.
    pub fn pull_fire(&mut self, k: usize, s: &mut C130, rng: &mut dyn Dice) -> &'static str {
        self.fire_pulled[k] = Some(true);
        s.set_cond(k, Cond::Feather);
        if !self.fire[k] {
            return if self.bottles > 0.0 { "HANDLE PULLED" } else { "HANDLE PULLED  -  NO AGENT LEFT" };
        }
        if self.bottles <= 0.0 {
            return "NO AGENT LEFT";
        }
        self.bottles -= 1.0;
        if rng.random() < 0.85 {
            self.fire[k] = false;
            s.eng[k].fire = Fire::Out;
            self.events.push(C130DmgEvent::FireOut(k));
            return "AGENT DISCHARGED  -  FIRE OUT";
        }
        "AGENT DISCHARGED  -  STILL BURNING"
    }
    /// `D.damaged()`.
    pub fn damaged(&self) -> bool {
        self.c.damaged() || self.fire.iter().any(|&f| f) || self.oil_leak.iter().any(|&x| x > 0.0)
    }
    /// `D.repair(k)`.
    pub fn repair(&mut self, k: f64) {
        self.c.repair(k, 0.0);
        if k >= 1.0 {
            self.fire = [false; 4];
            self.fire_t = [0.0; 4];
            self.bottles = 2.0;
            self.oil_q = [1.0; 4];
            self.oil_leak = [0.0; 4];
            self.hyd_q = [1.0; 3];
            self.crew = [0.0; 4];
        }
    }
    /// `D.clearSim(S)`: after a repair the sim's engines need their own flags cleared.
    pub fn clear_sim(&mut self, s: &mut C130) {
        for (k, e) in s.eng.iter_mut().enumerate() {
            e.hp = 1.0;
            if e.fire != Fire::No {
                e.fire = Fire::No;
            }
            self.fire_pulled[k] = Some(false);
        }
    }
    /// `D.update(dt, S)`: fires, oil, leaks, hydraulics, generators -> the sim (`e.hp`, `e.fire`, `A.dm`) and the
    /// lamps; the events since the last update.
    pub fn update(&mut self, dt: f64, s: &mut C130, rng: &mut dyn Dice) -> Vec<C130DmgEvent> {
        let mut out = std::mem::take(&mut self.events);
        let ia = self.c.index("airframe").unwrap();
        self.c.hp[ia] = max(0.0, self.c.hp[ia]);
        for k in 0..4 {
            let id = format!("eng{}", k + 1);
            let ie = self.c.index(&id).unwrap();
            if self.fire[k] {
                self.fire_t[k] += dt;
                self.c.hp[ie] = max(0.0, self.c.hp[ie] - 0.03 * dt);
                let iside = self.c.index(if k < 2 { "fuelL" } else { "fuelR" }).unwrap();
                self.c.hp[iside] = max(0.0, self.c.hp[iside] - 0.003 * dt);
                if self.fire_t[k] > 90.0 {
                    // a nacelle fire left a minute and a half: the wing goes
                    self.c.hp[ia] = max(0.0, self.c.hp[ia] - 0.012 * dt);
                }
                if s.eng[k].fire == Fire::Out {
                    self.fire[k] = false;
                } else {
                    s.eng[k].fire = Fire::Burning;
                }
                if self.fire[k]
                    && self.c.hp[ie] <= 0.0
                    && self.fire_t[k] > 40.0
                    && s.eng[k].cond == Cond::Feather
                    && rng.random() < dt / 8.0
                {
                    self.fire[k] = false;
                    s.eng[k].fire = Fire::Out;
                    out.push(C130DmgEvent::FireOut(k));
                }
            }
            let e = &mut s.eng[k];
            // oil: the leak empties the tank; low quantity = low pressure; empty with the engine turning = seized
            if self.oil_leak[k] > 0.0 {
                self.oil_q[k] = max(0.0, self.oil_q[k] - self.oil_leak[k] * dt * (if e.n > 0.1 { 1.0 } else { 0.2 }));
            }
            if self.oil_q[k] <= 0.0 && e.n > 0.3 && self.c.hp[ie] > 0.0 {
                self.c.hp[ie] = max(0.0, self.c.hp[ie] - 0.08 * dt);
                if self.c.hp[ie] <= 0.05 {
                    out.push(C130DmgEvent::Seized(k));
                }
            }
            let hpk = self.c.hp[ie];
            e.hp = hpk;
            let oil_k = if e.n > 0.05 {
                clamp(if self.oil_q[k] < 0.25 { self.oil_q[k] * 4.0 } else { 1.0 }, 0.0, 1.0)
                    * (if hpk < 0.4 { 0.7 } else { 1.0 })
            } else {
                1.0
            };
            let oil_hot = (1.0 - self.oil_q[k]) * 30.0 + (if self.fire[k] { 40.0 } else { 0.0 });
            self.gauges[k] = Some(OilGauge { oil_k, oil_hot, oil_qf: self.oil_q[k] });
        }
        // fuel: holed wing tanks (kg / s in the world clock)
        let lk = |h: f64| if h < 0.85 { (0.85 - h) * 3.2 } else { 0.0 };
        let leak_l = lk(self.h("fuelL"));
        let leak_r = lk(self.h("fuelR"));
        self.leak_l = Some(leak_l);
        self.leak_r = Some(leak_r);
        self.leak = leak_l + leak_r;
        if self.leak > 0.0 && s.fuel > 0.0 {
            s.fuel = max(0.0, s.fuel - self.leak * dt);
        }
        // hydraulics: engine-driven pumps (1-2 utility, 3-4 booster), the aux on the electric pump
        let turning = |s: &C130, k: usize| s.eng[k].n > 0.5;
        let sys = [
            (UTIL, "hydUtil", turning(s, 0) || turning(s, 1)),
            (BOOST, "hydBoost", turning(s, 2) || turning(s, 3)),
            (AUX, "hydAux", true),
        ];
        for (si, id, pump) in sys {
            let hv = self.h(id);
            if hv < 0.6 {
                self.hyd_q[si] = max(0.0, self.hyd_q[si] - (0.6 - hv) * 0.08 * dt);
            }
            self.hyd_p[si] = if pump && self.hyd_q[si] > 0.05 && hv > 0.1 { 3000.0 } else { 0.0 };
        }
        // generators: one per engine; electrics damage takes them out from no. 1 up
        let elec = self.h("elec");
        for k in 0..4 {
            self.gens[k] = turning(s, k) && elec > 0.2 * (k + 1) as f64 - 0.1;
        }
        let bus = self.gens.iter().any(|&g| g);
        self.ap_ok = bus && self.h("avionics") > 0.35;
        let util = self.hyd_p[UTIL] > 1500.0;
        let boost = self.hyd_p[BOOST] > 1500.0;
        let aux = self.hyd_p[AUX] > 1500.0;
        self.hyd_gauge = Some(HydGauge {
            utility: if util { 3.05 } else { 0.2 },
            booster: if boost { 3.05 } else { 0.2 },
            aux: if aux { 3.0 } else { 0.2 },
            brakes: if util {
                3.0
            } else if aux {
                2.9
            } else {
                0.2
            },
            emer_brk: if aux { 3.0 } else { 0.2 },
            rudder: if util || boost { 1.3 } else { 0.1 },
        });
        let nb = (if util { 1 } else { 0 }) + (if boost { 1 } else { 0 });
        let (flaps, gear, ramp, airframe) = (self.h("flaps"), self.h("gear"), self.h("ramp"), self.h("airframe"));
        let dm = Dm {
            prop: [self.h("prop1"), self.h("prop2"), self.h("prop3"), self.h("prop4")],
            rate: if nb == 2 {
                1.0
            } else if nb == 1 {
                0.75
            } else {
                0.35
            },
            auth: if nb > 0 { 1.0 } else { 0.55 }, // manual reversion: heavy and slow
            flap_rate: if flaps < 0.3 {
                0.0
            } else if util {
                1.0
            } else {
                0.0
            },
            gear_rate: if gear < 0.2 {
                0.0
            } else if util {
                1.0
            } else {
                0.12
            },
            ramp_rate: if ramp < 0.3 {
                0.0
            } else if aux || util {
                1.0
            } else {
                0.0
            },
            brakes: if util || aux { 1.0 } else { 0.0 },
            steer: util,
            drag: (1.0 - airframe) * 0.006 + (if ramp < 0.3 && s.ramp > 0.1 { 0.004 } else { 0.0 }),
        };
        self.mods = Some(dm);
        s.dm = Some(dm);
        // the lamps (FE panel and glare shield)
        let mut l: Vec<String> = Vec::new();
        let add = |l: &mut Vec<String>, t: String| {
            if !l.contains(&t) {
                l.push(t);
            }
        };
        for k in 0..4 {
            let e = &s.eng[k];
            let ok = self.gauges[k].unwrap().oil_k;
            if e.run && ok < 0.5 {
                add(&mut l, format!("OIL PRESS {}", k + 1));
            }
            if e.run && self.h(if k < 2 { "fuelL" } else { "fuelR" }) < 0.2 {
                add(&mut l, format!("FUEL PRESS {}", k + 1));
            }
            if e.n > 0.5 && !self.gens[k] {
                add(&mut l, format!("GEN OUT {}", k + 1));
            }
            if self.h(&format!("prop{}", k + 1)) < 0.45 && e.n > 0.3 {
                add(&mut l, format!("PROP {}", k + 1));
            }
        }
        let any = |s: &C130, ks: &[usize]| ks.iter().any(|&k| turning(s, k));
        if !util && any(s, &[0, 1, 2, 3]) {
            add(&mut l, "UTIL HYD".into());
        }
        if !boost && any(s, &[2, 3, 0]) {
            add(&mut l, "BOOST HYD".into());
        }
        if !aux {
            add(&mut l, "AUX HYD".into());
        }
        if !util && !boost && !s.on_ground {
            add(&mut l, "MAN REVERSION".into());
        }
        if leak_l > 0.0 {
            add(&mut l, "FUEL LEAK L".into());
        }
        if leak_r > 0.0 {
            add(&mut l, "FUEL LEAK R".into());
        }
        if dm.flap_rate == 0.0 && (s.flap_sel - s.flap).abs() > 0.02 {
            add(&mut l, "FLAP JAM".into());
        }
        if dm.gear_rate < 1.0 && s.gear_cmd != m::round(s.gear) {
            add(&mut l, "GEAR EMER".into());
        }
        if dm.ramp_rate == 0.0 && (s.ramp_cmd - s.ramp).abs() > 0.02 {
            add(&mut l, "RAMP JAM".into());
        }
        if !bus && s.eng.iter().any(|e| e.n > 0.5) {
            add(&mut l, "BATTERY ONLY".into());
        }
        if airframe < 0.35 {
            add(&mut l, "STRUCT".into());
        }
        self.lit = l;
        out
    }
    /// `D.aiCrew(dt, S, delay)`: the crew's emergency procedure (a fire: pull the handle, and the second bottle; a
    /// failed engine or a runaway prop: feather it). What they did: (engine, what).
    pub fn ai_crew(&mut self, dt: f64, s: &mut C130, delay: f64, rng: &mut dyn Dice) -> Vec<(usize, &'static str)> {
        let mut did = Vec::new();
        for k in 0..4 {
            let e = &s.eng[k];
            let bad = self.fire[k]
                || (self.h(&format!("eng{}", k + 1)) < 0.1 && e.cond != Cond::Feather)
                || (self.h(&format!("prop{}", k + 1)) < 0.45 && e.n > 1.03 && e.cond != Cond::Feather)
                || (self.oil_q[k] < 0.1 && e.run);
            if !bad {
                self.crew[k] = 0.0;
                continue;
            }
            self.crew[k] += dt;
            if self.crew[k] < delay {
                continue;
            }
            self.crew[k] = -4.0; // the next look in 4 s (a second bottle if it is still burning)
            if self.fire[k] {
                let what = self.pull_fire(k, s, rng);
                did.push((k, what));
            } else {
                s.set_cond(k, Cond::Feather);
                did.push((k, "FEATHERED"));
            }
        }
        did
    }
    /// `D.critical()`.
    pub fn critical(&self) -> bool {
        self.fire.iter().any(|&f| f) || self.h("airframe") < 0.35 || self.lit.iter().any(|l| l == "MAN REVERSION")
    }
}
