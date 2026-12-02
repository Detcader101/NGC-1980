//! The HORNET's damage model: port of `game/js/jetdamage.js` (`JPARTS`, `createJetDamage`). Hits break systems
//! instead of killing outright: engines (thrust falls, below 35 % a fire, one bottle per side), hydraulics, the flight
//! computer (DIRECT), fuel leaks, avionics, gear, hook, airframe. The JS draws `Math.random`: the dice are a parameter.

use crate::airframe::Mods;
use crate::max;

/// `JPARTS`: id, name, weight of a hit landing there.
pub const JPARTS: [(&str, &str, f64); 9] = [
    ("engL", "LEFT ENGINE", 1.0),
    ("engR", "RIGHT ENGINE", 1.0),
    ("hyd", "HYDRAULICS", 0.7),
    ("fcs", "FLIGHT CONTROLS", 0.5),
    ("fuel", "FUEL TANKS", 0.9),
    ("avionics", "AVIONICS", 0.7),
    ("gear", "LANDING GEAR", 0.4),
    ("hook", "TAIL HOOK", 0.3),
    ("airframe", "AIRFRAME", 1.2),
];
/// The index of a part id in [`JPARTS`].
pub fn jpart(id: &str) -> usize {
    JPARTS.iter().position(|p| p.0 == id).unwrap_or_else(|| panic!("jet part {id}"))
}
const ENG_L: usize = 0;
const ENG_R: usize = 1;
const HYD: usize = 2;
const FCS: usize = 3;
const FUEL: usize = 4;
const AVIONICS: usize = 5;
const GEAR: usize = 6;
const HOOK: usize = 7;
const AIRFRAME: usize = 8;

/// `WSUM`: the weights summed in table order.
fn wsum() -> f64 {
    let mut s = 0.0;
    for p in JPARTS {
        s += p.2;
    }
    s
}

/// `D.mods()`: what the airframe reads, and the avionics' health.
#[derive(Clone, Debug, PartialEq)]
pub struct JetMods {
    pub mods: Mods,
    pub avionics: f64,
}

/// `createJetDamage()`.
#[derive(Clone, Debug, PartialEq)]
pub struct JetDamage {
    /// health 0..1 per part, in [`JPARTS`] order
    pub hp: [f64; 9],
    pub fire: [bool; 2],
    pub bottles: [f64; 2],
}
impl Default for JetDamage {
    fn default() -> Self {
        Self::new()
    }
}
impl JetDamage {
    pub fn new() -> Self {
        JetDamage { hp: [1.0; 9], fire: [false; 2], bottles: [1.0; 2] }
    }
    pub fn reset(&mut self) {
        *self = Self::new();
    }
    /// `hit(amount, part)`: a random part by weight when none is given. Returns the part hit.
    pub fn hit(&mut self, amount: f64, part: Option<usize>, rnd: &mut dyn FnMut() -> f64) -> usize {
        let part = match part {
            Some(p) => p,
            None => {
                let mut r = rnd() * wsum();
                let mut hit = None;
                for (i, p) in JPARTS.iter().enumerate() {
                    r -= p.2;
                    if r <= 0.0 {
                        hit = Some(i);
                        break;
                    }
                }
                hit.unwrap_or(AIRFRAME)
            }
        };
        self.hp[part] = max(0.0, self.hp[part] - amount * (0.7 + rnd() * 0.6));
        let k = if part == ENG_L {
            Some(0)
        } else if part == ENG_R {
            Some(1)
        } else {
            None
        };
        if let Some(k) = k
            && self.hp[part] < 0.35
            && self.hp[part] > 0.0
            && !self.fire[k]
            && rnd() < 0.5
        {
            self.fire[k] = true;
        }
        part
    }
    /// `extinguish(k)`.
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
    /// `update(dt)`: fire spreads; returns the fuel lost this frame (kg).
    pub fn update(&mut self, dt: f64) -> f64 {
        for k in [0, 1] {
            if self.fire[k] {
                let id = if k == 1 { ENG_R } else { ENG_L };
                self.hp[id] = max(0.0, self.hp[id] - 0.03 * dt);
                self.hp[AIRFRAME] = max(0.05, self.hp[AIRFRAME] - 0.004 * dt);
                if self.hp[id] <= 0.0 {
                    self.fire[k] = false;
                }
            }
        }
        if self.hp[FUEL] < 0.75 { (0.75 - self.hp[FUEL]) * 9.0 * dt } else { 0.0 }
    }
    pub fn damaged(&self) -> bool {
        self.hp.iter().any(|&h| h < 0.98) || self.fire[0] || self.fire[1]
    }
    /// `repair(k)`.
    pub fn repair(&mut self, k: f64) {
        for h in &mut self.hp {
            *h = crate::min(1.0, *h + k);
        }
        self.fire = [false; 2];
        self.bottles = [1.0; 2];
    }
    /// `mods()`.
    pub fn mods(&self) -> JetMods {
        let h = &self.hp;
        JetMods {
            mods: Mods {
                eng: vec![h[ENG_L], h[ENG_R]],
                hyd: h[HYD],
                fcs_ok: h[FCS] > 0.3,
                gear_ok: h[GEAR] > 0.25,
                hook_ok: h[HOOK] > 0.25,
                fire: Some(self.fire.to_vec()),
            },
            avionics: h[AVIONICS],
        }
    }
    /// `cautions()`: the caption lights that are lit.
    pub fn cautions(&self) -> Vec<&'static str> {
        let h = &self.hp;
        let mut out = Vec::new();
        if h[ENG_L] < 0.5 {
            out.push("L ENG");
        }
        if h[ENG_R] < 0.5 {
            out.push("R ENG");
        }
        if self.fire[0] {
            out.push("L FIRE");
        }
        if self.fire[1] {
            out.push("R FIRE");
        }
        if h[HYD] < 0.3 {
            out.push("HYD");
        }
        if h[FCS] <= 0.3 {
            out.push("FCS");
        }
        out
    }
}
