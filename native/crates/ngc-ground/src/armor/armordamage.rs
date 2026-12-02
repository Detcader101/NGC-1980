//! game/js/units/armor/armordamage.js: the tracked vehicles' component damage, completed: every road wheel (three gone
//! on a side and the track runs off), the final drives, the M60A3's stabiliser, fuel leaks, engine oil, and the field
//! repair at a service point. `extendArmor` adds the components; `ArmorDamage::update` runs after the vehicle's step.
//! The JS takes a `rng` it never draws from.

use super::ballistics::{Armor, Comp};
use super::trackfm::{TEvent, TrackSim};
use crate::wheeled::vehiclefm::EvVal;
use ngc_core::jsmath;

/// `ARMOR_EXTRA[kind]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub wheels: Vec<f64>,
    pub wx: f64,
    pub wy: f64,
    pub final_z: f64,
    pub final_x: f64,
    /// the stabiliser box (turret frame): centre, half sizes
    pub stab: Option<([f64; 3], [f64; 3])>,
}

pub fn extra(kind: &str) -> Extra {
    if kind == "m113" {
        Extra {
            wheels: vec![-1.22, -0.61, 0.0, 0.61, 1.22],
            wx: 1.08,
            wy: 0.4,
            final_z: -2.05,
            final_x: 0.95,
            stab: None,
        }
    } else {
        Extra {
            wheels: vec![-2.0, -1.2, -0.4, 0.4, 1.2, 2.0],
            wx: 1.46,
            wy: 0.45,
            final_z: 3.0,
            final_x: 1.25,
            stab: Some(([-0.15, -0.1, -0.85], [0.2, 0.15, 0.15])),
        }
    }
}

/// `extendArmor(def, kind)`: the road wheels, final drives and (M60A3) the stabiliser added to the components.
pub fn extend_armor(comps: &mut Vec<Comp>, kind: &str) {
    let x = extra(kind);
    for (i, z) in x.wheels.iter().enumerate() {
        for (s, n) in [(-1.0, "L"), (1.0, "R")] {
            comps.push(Comp {
                id: format!("rw{n}{i}"),
                kind: "wheel",
                turret: false,
                c: [s * x.wx, x.wy, *z],
                h: [0.3, 0.33, 0.3],
                ext: true,
                hp: 1.0,
            });
        }
    }
    for (s, n) in [(-1.0, "L"), (1.0, "R")] {
        comps.push(Comp {
            id: format!("final{n}"),
            kind: "drive",
            turret: false,
            c: [s * x.final_x, 0.75, x.final_z],
            h: [0.22, 0.25, 0.25],
            ext: false,
            hp: 1.0,
        });
    }
    if let Some((c, h)) = x.stab {
        comps.push(Comp { id: "stab".into(), kind: "fc", turret: true, c, h, ext: false, hp: 1.0 });
    }
}

/// `createArmorDamage(V, kind)`: its own state (the vehicle's parts are passed to each call).
#[derive(Clone, Debug, PartialEq)]
pub struct ArmorDamage {
    pub kind: &'static str,
    pub oil: f64,
    pub leak: f64,
    pub repairing: bool,
}

/// What of the vehicle the damage model touches beyond the track sim and the armour.
pub struct VehParts<'a> {
    pub drive_k: &'a mut Option<f64>,
    /// the M60A3's gyro run-up (None for the M113)
    pub gyro: Option<&'a mut f64>,
    /// `V.fire.where` / `V.fire.halon` (the M113 has no halon: None)
    pub fire_where: &'a mut Option<String>,
    pub fire_halon: Option<&'a mut f64>,
    pub bailed: Option<&'a mut bool>,
}

impl ArmorDamage {
    pub fn new(kind: &'static str) -> ArmorDamage {
        ArmorDamage { kind, oil: 1.0, leak: 0.0, repairing: false }
    }

    /// `D.update(dt)`.
    pub fn update(&mut self, dt: f64, fm: &mut TrackSim, armor: &mut Armor, v: VehParts) -> Vec<TEvent> {
        let x = extra(self.kind);
        let mut out = Vec::new();
        for s in 0..2 {
            let mut gone = 0;
            for i in 0..x.wheels.len() {
                let h = armor.hp(&format!("rw{}{i}", if s == 1 { "R" } else { "L" }));
                if let Some(w) = fm.wheels[s].get_mut(i) {
                    w.hp = h;
                }
                if h <= 0.0 {
                    gone += 1;
                }
            }
            if gone >= 3 && !fm.dmg.thrown[s] {
                fm.dmg.thrown[s] = true;
                if let Some(t) = armor.comp_mut(if s == 1 { "trackR" } else { "trackL" }) {
                    t.hp = 0.0;
                }
                out.push(TEvent::with(
                    "thrown",
                    vec![("side", EvVal::Num(s as f64)), ("why", EvVal::Str("wheels".into()))],
                ));
            }
        }
        let fd = jsmath::min(armor.hp("finalL"), armor.hp("finalR"));
        fm.dmg.final_l = armor.hp("finalL");
        fm.dmg.final_r = armor.hp("finalR");
        *v.drive_k = Some(if fd <= 0.0 {
            0.0
        } else if fd < 0.5 {
            0.3 + fd
        } else {
            1.0
        });
        if x.stab.is_some() && armor.hp("stab") < 0.4 {
            if let Some(g) = v.gyro {
                *g = jsmath::min(*g, 0.5);
            }
        }
        let mut leak = 0.0;
        for c in armor.comps.iter().filter(|c| c.kind == "fuel") {
            leak += if c.hp < 0.6 { (0.6 - c.hp) * 0.35 } else { 0.0 };
        }
        self.leak = leak;
        if self.leak > 0.0 && fm.eng.fuel > 0.0 {
            fm.eng.fuel = jsmath::max(0.0, fm.eng.fuel - self.leak * dt);
        }
        let running = fm.eng.running;
        if let Some(ce) = armor.comp_mut("engine") {
            if ce.hp < 0.5 && ce.hp > 0.0 {
                self.oil = jsmath::max(0.0, self.oil - (0.5 - ce.hp) * 0.02 * dt);
            }
            if self.oil < 0.3 && running {
                ce.hp = jsmath::max(0.0, ce.hp - 0.006 * dt);
                if ce.hp == 0.0 {
                    out.push(TEvent::with(
                        "component",
                        vec![
                            ("id", EvVal::Str("engine".into())),
                            ("hp", EvVal::Num(0.0)),
                            ("destroyed", EvVal::Bool(true)),
                            ("cause", EvVal::Str("no oil".into())),
                        ],
                    ));
                }
            }
        }
        let _ = v.fire_where;
        out
    }

    /// `D.repair(dt)`: a crew at a service point, standing still; true while there is work.
    pub fn repair(&mut self, dt: f64, fm: &mut TrackSim, armor: &mut Armor, v: VehParts) -> bool {
        if armor.cookoff {
            return false;
        }
        let mut any = false;
        for c in armor.comps.iter_mut() {
            if c.hp < 1.0 {
                c.hp = jsmath::min(
                    1.0,
                    c.hp + (if c.kind == "crew" {
                        0.5
                    } else if c.kind == "track" {
                        0.08
                    } else {
                        0.15
                    }) * dt,
                );
                any = true;
            }
        }
        if fm.dmg.thrown[0] && armor.hp("trackL") >= 1.0 {
            fm.dmg.thrown[0] = false;
            any = true;
        }
        if fm.dmg.thrown[1] && armor.hp("trackR") >= 1.0 {
            fm.dmg.thrown[1] = false;
            any = true;
        }
        if self.oil < 1.0 {
            self.oil = jsmath::min(1.0, self.oil + 0.2 * dt);
            any = true;
        }
        if v.fire_where.is_some() {
            *v.fire_where = None;
            any = true;
        }
        if let Some(h) = v.fire_halon {
            if *h < 2.0 {
                *h = 2.0;
            }
        }
        if let Some(b) = v.bailed {
            if *b {
                *b = false;
            }
        }
        self.repairing = any;
        any
    }

    /// `D.status()`: short words for the HUD.
    pub fn status(&self, armor: &Armor) -> Vec<String> {
        let x = extra(self.kind);
        let mut w = Vec::new();
        for (n, _s) in [("L", 0), ("R", 1)] {
            let g = (0..x.wheels.len()).filter(|i| armor.hp(&format!("rw{n}{i}")) <= 0.0).count();
            if g > 0 {
                w.push(format!(
                    "{g} {} WHEEL{} OFF",
                    if n == "L" { "LEFT" } else { "RIGHT" },
                    if g > 1 { "S" } else { "" }
                ));
            }
        }
        if armor.hp("finalL") <= 0.0 || armor.hp("finalR") <= 0.0 {
            w.push("FINAL DRIVE".into());
        }
        if x.stab.is_some() && armor.hp("stab") < 0.4 {
            w.push("STAB OUT".into());
        }
        if self.leak > 0.0 {
            w.push("FUEL LEAK".into());
        }
        if self.oil < 0.3 {
            w.push("ENGINE OIL LOW".into());
        }
        w
    }
}
