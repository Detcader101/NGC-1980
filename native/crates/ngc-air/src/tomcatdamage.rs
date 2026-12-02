//! F-14A TOMCAT damage model: port of `game/js/units/air/tomcatdamage.js` (`TPARTS`, `createTomcatDamage`). Hits break
//! systems (engines, hydraulics, SAS, CADC, fuel, avionics, gear, hook, airframe), not the aeroplane outright.

use crate::airframe::Mods;
use crate::{max, min};

/// `TPARTS`: id, name, hit weight.
pub const TPARTS: [(&str, &str, f64); 10] = [
    ("engL", "LEFT TF30", 1.0),
    ("engR", "RIGHT TF30", 1.0),
    ("hyd", "HYDRAULICS", 0.7),
    ("sas", "STABILITY AUGMENTATION", 0.4),
    ("cadc", "AIR DATA COMPUTER", 0.35),
    ("fuel", "FUEL TANKS", 1.0),
    ("avionics", "AVIONICS / AWG-9", 0.8),
    ("gear", "LANDING GEAR", 0.4),
    ("hook", "TAIL HOOK", 0.3),
    ("airframe", "AIRFRAME", 1.4),
];
/// `WSUM`: the weights summed in order (reduce from 0).
pub fn wsum() -> f64 {
    let mut s = 0.0;
    for p in TPARTS {
        s += p.2;
    }
    s
}
fn idx(id: &str) -> usize {
    TPARTS.iter().position(|p| p.0 == id).unwrap_or_else(|| panic!("no part {id}"))
}

/// What `mods()` returns: the airframe's `env.mods` plus the Tomcat's own systems.
#[derive(Clone, Debug, PartialEq)]
pub struct TomcatMods {
    pub mods: Mods,
    pub avionics: f64,
    pub cadc_ok: bool,
    pub sas_ok: bool,
}

/// `createTomcatDamage(rng)`.
pub struct TomcatDamage<'a> {
    pub hp: [f64; 10],
    pub fire: [bool; 2],
    pub bottles: [f64; 2],
    rng: Box<dyn FnMut() -> f64 + 'a>,
}
impl<'a> TomcatDamage<'a> {
    pub fn new(rng: impl FnMut() -> f64 + 'a) -> Self {
        let mut d = TomcatDamage { hp: [1.0; 10], fire: [false; 2], bottles: [1.0; 2], rng: Box::new(rng) };
        d.reset();
        d
    }
    pub fn hp(&self, id: &str) -> f64 {
        self.hp[idx(id)]
    }
    pub fn set_hp(&mut self, id: &str, v: f64) {
        self.hp[idx(id)] = v;
    }
    pub fn reset(&mut self) {
        self.hp = [1.0; 10];
        self.fire = [false, false];
        self.bottles = [1.0, 1.0];
    }
    /// `hit(amount, part)`: returns the part hit.
    pub fn hit(&mut self, amount: f64, part: Option<&'static str>) -> &'static str {
        let mut rng = std::mem::replace(&mut self.rng, Box::new(|| 0.0));
        let r = self.hit_with(amount, part, &mut *rng);
        self.rng = rng;
        r
    }
    /// `hit(amount, part)` drawing from `rng` instead of the model's own generator: tomcatplay.js creates the damage
    /// model with the default `rng = Math.random`, the generator the whole layer draws from.
    pub fn hit_with(&mut self, amount: f64, part: Option<&'static str>, rng: &mut dyn FnMut() -> f64) -> &'static str {
        let part = match part {
            Some(p) => p,
            None => {
                let mut r = rng() * wsum();
                let mut pick = None;
                for p in TPARTS {
                    r -= p.2;
                    if r <= 0.0 {
                        pick = Some(p.0);
                        break;
                    }
                }
                pick.unwrap_or("airframe")
            }
        };
        let i = idx(part);
        let roll = rng();
        self.hp[i] = max(0.0, self.hp[i] - amount * (0.7 + roll * 0.6));
        let k: i32 = if part == "engL" {
            0
        } else if part == "engR" {
            1
        } else {
            -1
        };
        if k >= 0 {
            let k = k as usize;
            if self.hp[i] < 0.35 && self.hp[i] > 0.0 && !self.fire[k] && rng() < 0.5 {
                self.fire[k] = true;
            }
        }
        part
    }
    /// `extinguish(k)`: one bottle per side.
    pub fn extinguish(&mut self, k: usize) -> &'static str {
        if !self.fire[k] {
            return if self.bottles[k] > 0.0 { "NO FIRE" } else { "BOTTLE EMPTY" };
        }
        if self.bottles[k] <= 0.0 {
            return "BOTTLE EMPTY";
        }
        self.bottles[k] -= 1.0;
        self.fire[k] = false;
        "FIRE OUT"
    }
    /// `update(dt)`: a fire eats its engine and slowly the airframe; returns the fuel lost to leaks (kg).
    pub fn update(&mut self, dt: f64) -> f64 {
        for k in 0..2 {
            if self.fire[k] {
                let id = if k == 1 { 1 } else { 0 };
                self.hp[id] = max(0.0, self.hp[id] - 0.03 * dt);
                self.hp[9] = max(0.05, self.hp[9] - 0.004 * dt);
                if self.hp[id] <= 0.0 {
                    self.fire[k] = false;
                }
            }
        }
        let fuel = self.hp[5];
        if fuel < 0.75 { (0.75 - fuel) * 12.0 * dt } else { 0.0 }
    }
    pub fn damaged(&self) -> bool {
        self.hp.iter().any(|&h| h < 0.98) || self.fire[0] || self.fire[1]
    }
    pub fn repair(&mut self, k: f64) {
        for h in &mut self.hp {
            *h = min(1.0, *h + k);
        }
        if k >= 1.0 {
            self.fire = [false, false];
            self.bottles = [1.0, 1.0];
        }
    }
    /// `mods()`.
    pub fn mods(&self) -> TomcatMods {
        let h = |id| self.hp(id);
        TomcatMods {
            mods: Mods {
                eng: vec![h("engL"), h("engR")],
                hyd: h("hyd"),
                fcs_ok: h("sas") > 0.3,
                gear_ok: h("gear") > 0.25,
                hook_ok: h("hook") > 0.25,
                fire: Some(self.fire.to_vec()),
            },
            avionics: h("avionics"),
            cadc_ok: h("cadc") > 0.3,
            sas_ok: h("sas") > 0.3,
        }
    }
    /// `stallRisk(k)`: a damaged TF30 is easier to stall.
    pub fn stall_risk(&self, k: usize) -> f64 {
        let h = if k != 0 { self.hp("engR") } else { self.hp("engL") };
        1.0 + 3.0 * max(0.0, 0.8 - h)
    }
    /// `cautions()`: caption list from damage.
    pub fn cautions(&self) -> Vec<&'static str> {
        let h = |id| self.hp(id);
        let mut out = vec![];
        if h("engL") < 0.5 {
            out.push("L OIL HOT");
        }
        if h("engR") < 0.5 {
            out.push("R OIL HOT");
        }
        if h("engL") < 0.3 {
            out.push("L FUEL PRESS");
        }
        if h("engR") < 0.3 {
            out.push("R FUEL PRESS");
        }
        if h("hyd") < 0.3 {
            out.push("HYD PRESS");
        }
        if h("sas") <= 0.3 {
            out.extend(["PITCH STAB", "ROLL STAB", "YAW STAB"]);
        }
        if h("cadc") <= 0.3 {
            out.extend(["CADC", "WING SWEEP"]);
        }
        if h("fuel") < 0.75 {
            out.push("FUEL LEAK");
        }
        out
    }
}
