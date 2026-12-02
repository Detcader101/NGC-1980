//! game/js/damage.js: the helicopter damage model (component health 0..1, a fire, the leak, what the flight model
//! and the annunciator read, repairs). `Math.random` is an [`Rnd`]. Expression by expression.

use crate::wheeled::vehiclefm::Rnd;
use ngc_core::jsmath;

/// `PARTS`: id, name, exposure weight.
pub const PARTS: [(&str, &str, f64); 8] = [
    ("rotor", "MAIN ROTOR", 0.8),
    ("tail", "TAIL ROTOR", 1.1),
    ("engine", "ENGINE", 1.3),
    ("xmsn", "TRANSMISSION", 0.8),
    ("hyd", "HYDRAULICS", 1.0),
    ("fuel", "FUEL TANK", 1.0),
    ("avionics", "AVIONICS", 0.8),
    ("skids", "SKIDS", 0.6),
];
fn w_total() -> f64 {
    let mut s = 0.0;
    for p in PARTS {
        s += p.2;
    }
    s
}
fn idx(id: &str) -> usize {
    PARTS.iter().position(|p| p.0 == id).unwrap_or_else(|| panic!("damage.js: no part {id}"))
}

/// `mods()`: what the flight model needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mods {
    pub engine_ok: bool,
    pub power: f64,
    pub xmsn_ok: bool,
    pub lift: f64,
    pub tail: f64,
    pub hyd: f64,
    pub hyd_ok: bool,
    pub skid_tol: f64,
    pub vib: f64,
}

/// `createDamage()`.
pub struct HeliDamage {
    /// health per part, in `PARTS` order
    pub hp: [f64; 8],
    pub fire: bool,
    pub fire_t: f64,
    pub bottles: f64,
    pub engine_switch: bool,
    pub hyd_boost: bool,
    pub rnd: Rnd,
}

impl HeliDamage {
    pub fn new(rnd: Rnd) -> HeliDamage {
        let mut d = HeliDamage {
            hp: [1.0; 8],
            fire: false,
            fire_t: 0.0,
            bottles: 1.0,
            engine_switch: true,
            hyd_boost: true,
            rnd,
        };
        d.reset();
        d
    }
    fn rnd(&self) -> f64 {
        (self.rnd.borrow_mut())()
    }
    pub fn h(&self, id: &str) -> f64 {
        self.hp[idx(id)]
    }
    pub fn reset(&mut self) {
        self.hp = [1.0; 8];
        self.fire = false;
        self.fire_t = 0.0;
        self.bottles = 1.0;
        self.engine_switch = true;
        self.hyd_boost = true;
    }
    /// `hit(amount, part)`: a random part (weighted) when none is named; returns the part hit.
    pub fn hit(&mut self, amount: f64, part: Option<&str>) -> &'static str {
        let part = match part {
            Some(p) => PARTS[idx(p)].0,
            None => {
                let mut r = self.rnd() * w_total();
                let mut got = None;
                for p in PARTS {
                    r -= p.2;
                    if r <= 0.0 {
                        got = Some(p.0);
                        break;
                    }
                }
                got.unwrap_or("engine")
            }
        };
        let i = idx(part);
        let k = 0.7 + self.rnd() * 0.6;
        self.hp[i] = jsmath::max(0.0, self.hp[i] - amount * k);
        let e = self.h("engine");
        if part == "engine" && e < 0.4 && e > 0.0 && !self.fire && self.rnd() < 0.5 {
            self.fire = true;
            self.fire_t = 0.0;
        }
        part
    }
    pub fn damaged(&self) -> bool {
        self.hp.iter().any(|h| *h < 0.98) || self.fire
    }
    pub fn critical(&self) -> bool {
        let m = self.mods();
        self.fire || m.tail < 0.5 || !m.engine_ok || !m.xmsn_ok || m.lift < 0.8 || self.h("fuel") < 0.75
    }
    pub fn extinguish(&mut self) -> &'static str {
        if !self.fire {
            return if self.bottles > 0.0 { "NO FIRE" } else { "BOTTLE EMPTY" };
        }
        if self.bottles <= 0.0 {
            return "BOTTLE EMPTY";
        }
        self.bottles -= 1.0;
        self.fire = false;
        "FIRE OUT"
    }
    /// Per frame: the fire spreads, the leak drains fuel; the fuel lost this frame (%).
    pub fn update(&mut self, dt: f64) -> f64 {
        if self.fire {
            self.fire_t += dt;
            let (e, x) = (idx("engine"), idx("xmsn"));
            self.hp[e] = jsmath::max(0.0, self.hp[e] - 0.035 * dt);
            self.hp[x] = jsmath::max(0.0, self.hp[x] - 0.008 * dt);
            if self.fire_t > 40.0 {
                self.fire = false;
            }
        }
        let f = self.h("fuel");
        if f < 0.75 { (0.75 - f) * 1.6 * dt } else { 0.0 }
    }
    pub fn mods(&self) -> Mods {
        let h = |id| self.h(id);
        Mods {
            engine_ok: self.engine_switch && h("engine") > 0.05,
            power: if h("engine") > 0.05 { 0.35 + 0.65 * h("engine") } else { 0.0 },
            xmsn_ok: h("xmsn") > 0.08,
            lift: if h("rotor") > 0.02 { 0.55 + 0.45 * h("rotor") } else { 0.0 },
            tail: if h("tail") < 0.2 { 0.0 } else { jsmath::min(1.0, h("tail") * 1.25) },
            hyd: if self.hyd_boost && h("hyd") > 0.25 { 1.0 } else { 0.35 },
            hyd_ok: self.hyd_boost && h("hyd") > 0.25,
            skid_tol: 0.55 + 0.45 * h("skids"),
            vib: (1.0 - h("rotor")) * 0.6 + (if h("xmsn") < 0.5 { 0.25 } else { 0.0 }),
        }
    }
    /// The caution / warning annunciator: (text, warn).
    pub fn cautions(&self, fuel: f64, rpm: f64, landed: bool) -> Vec<(&'static str, bool)> {
        let h = |id| self.h(id);
        let m = self.mods();
        let mut out = Vec::new();
        if self.fire {
            out.push(("ENG FIRE", true));
        }
        if !m.engine_ok {
            out.push((if self.engine_switch { "ENG OUT" } else { "ENG OFF" }, self.engine_switch));
        } else if h("engine") < 0.6 {
            out.push(("ENG DMG", false));
        }
        if m.tail == 0.0 {
            out.push(("TAIL ROTOR", true));
        } else if h("tail") < 0.6 {
            out.push(("T/R DMG", false));
        }
        if !m.xmsn_ok {
            out.push(("XMSN FAIL", true));
        } else if h("xmsn") < 0.5 {
            out.push(("XMSN CHIP", false));
        }
        if !m.hyd_ok {
            out.push(("HYD PRESS", false));
        }
        if h("fuel") < 0.75 {
            out.push(("FUEL LEAK", false));
        }
        if fuel < 15.0 {
            out.push(("LOW FUEL", fuel < 5.0));
        }
        if h("rotor") < 0.6 {
            out.push(("ROTOR DMG", h("rotor") < 0.25));
        }
        if h("avionics") < 0.4 {
            out.push(("AVIONICS", false));
        }
        if h("skids") < 0.5 {
            out.push(("SKIDS", false));
        }
        if rpm < 0.88 && !landed {
            out.push(("LOW RPM", true));
        }
        out
    }
    pub fn repair(&mut self, k: f64) {
        for v in self.hp.iter_mut() {
            *v = jsmath::min(1.0, *v + k);
        }
        if k > 0.0 {
            self.fire = false;
            self.bottles = 1.0;
        }
    }
    pub fn field_repair(&mut self) {
        for v in self.hp.iter_mut() {
            *v = jsmath::max(*v, 0.6);
        }
        self.fire = false;
        self.bottles = 1.0;
    }
}
