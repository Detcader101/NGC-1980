//! The CH-46E's component damage: port of `game/js/units/air/rotary/ch46damage.js` (`CH46_DMG_PARTS`,
//! `createCH46Damage`): engine fires and the two bottles, the transmissions running dry to a seizure, the sync shaft
//! letting go (the rotors meet), the AFCS failing, the damaged T58s' power share into the flight model (`S.mods`).
//!
//! The health table (`P.hp`) and the systems it switches (`P.sys`: the engine condition levers, AFCS, SAS) belong to
//! the player layer (ch46play.js); here they are passed in ([`Ch46Hp`], [`Ch46Sys`]). The hit zones are data for the
//! war's hit allocation (sim/damagecore.js, the war domain's). The JS's `D.rng` is a parameter.

use super::ch46::Mods;
use crate::{max, or0};

/// A zone: a capsule from `a` to `b` (or a sphere at `a`) of radius `r`, model frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub a: [f64; 3],
    pub b: Option<[f64; 3]>,
    pub r: f64,
}
/// A component: id, name, hit weight, zones, source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub id: &'static str,
    pub name: &'static str,
    pub w: f64,
    pub zones: &'static [Zone],
    pub src: &'static str,
}
const fn cap(a: [f64; 3], b: [f64; 3], r: f64) -> Zone {
    Zone { a, b: Some(b), r }
}
const fn sph(a: [f64; 3], r: f64) -> Zone {
    Zone { a, b: None, r }
}
/// `CH46_DMG_PARTS`.
pub const CH46_DMG_PARTS: [Part; 15] = [
    Part {
        id: "eng1",
        name: "NO 1 ENGINE",
        w: 0.9,
        zones: &[cap([-0.80, 1.18, 3.2], [-0.80, 1.18, 4.8], 0.4)],
        src: "T58-GE-16, left of the aft pylon (ch46model.js nacelles)",
    },
    Part {
        id: "eng2",
        name: "NO 2 ENGINE",
        w: 0.9,
        zones: &[cap([0.80, 1.18, 3.2], [0.80, 1.18, 4.8], 0.4)],
        src: "T58-GE-16, right of the aft pylon",
    },
    Part {
        id: "fxmsn",
        name: "FORWARD TRANSMISSION",
        w: 0.55,
        zones: &[cap([0.0, 1.5, -5.6], [0.0, 1.5, -4.6], 0.5)],
        src: "under the forward hub (ch46fm.js HUB_F)",
    },
    Part {
        id: "axmsn",
        name: "AFT / COMBINING TRANSMISSION",
        w: 0.6,
        zones: &[cap([0.0, 2.0, 4.5], [0.0, 2.0, 5.6], 0.55)],
        src: "under the aft hub (HUB_A); the engines feed it",
    },
    Part {
        id: "sync",
        name: "SYNC SHAFT",
        w: 0.35,
        zones: &[cap([0.0, 1.55, -4.4], [0.0, 1.75, 4.4], 0.2)],
        src: "drive shaft along the cabin roof, aft to forward transmission",
    },
    Part {
        id: "rotorF",
        name: "FORWARD ROTOR",
        w: 0.65,
        zones: &[sph([0.0, 2.3, -5.08], 0.6)],
        src: "head and blades",
    },
    Part { id: "rotorA", name: "AFT ROTOR", w: 0.65, zones: &[sph([0.0, 3.1, 5.08], 0.6)], src: "head and blades" },
    Part {
        id: "hyd",
        name: "NO 1 FLIGHT CONTROL HYDRAULICS",
        w: 0.45,
        zones: &[cap([-0.5, 1.4, -4.8], [-0.5, 1.6, 4.6], 0.25)],
        src: "No. 1 boost system",
    },
    Part {
        id: "hyd2",
        name: "NO 2 FLIGHT CONTROL HYDRAULICS",
        w: 0.45,
        zones: &[cap([0.5, 1.4, -4.8], [0.5, 1.6, 4.6], 0.25)],
        src: "No. 2 boost system",
    },
    Part {
        id: "util",
        name: "UTILITY HYDRAULICS",
        w: 0.35,
        zones: &[cap([0.0, 0.9, 3.6], [0.0, 0.9, 5.2], 0.4)],
        src: "ramp, brakes, rotor brake, APU start",
    },
    Part {
        id: "afcs",
        name: "AFCS",
        w: 0.3,
        zones: &[cap([0.0, -0.3, -5.6], [0.0, -0.3, -4.6], 0.4)],
        src: "AFCS computers / sensors under the cockpit floor (INFERRED place)",
    },
    Part {
        id: "fuel",
        name: "FUEL CELLS (SPONSONS)",
        w: 1.0,
        zones: &[
            cap([-1.45, -0.85, -0.6], [-1.45, -0.85, 1.8], 0.45),
            cap([1.45, -0.85, -0.6], [1.45, -0.85, 1.8], 0.45),
        ],
        src: "sponson fuel cells",
    },
    Part {
        id: "avionics",
        name: "AVIONICS",
        w: 0.5,
        zones: &[cap([0.0, 0.2, -7.0], [0.0, 0.2, -6.1], 0.45)],
        src: "nose / cockpit",
    },
    Part {
        id: "gear",
        name: "LANDING GEAR",
        w: 0.45,
        zones: &[
            cap([-1.5, -1.3, 0.4], [-1.5, -1.3, 1.2], 0.4),
            cap([1.5, -1.3, 0.4], [1.5, -1.3, 1.2], 0.4),
            sph([0.0, -1.4, -4.6], 0.35),
        ],
        src: "sponson mains, nose gear",
    },
    Part {
        id: "cabin",
        name: "CABIN",
        w: 1.6,
        zones: &[cap([0.0, 0.2, -4.0], [0.0, 0.2, 4.0], 0.95)],
        src: "troop cabin (a hit can wound a Marine aboard)",
    },
];
/// The index of a part id in [`CH46_DMG_PARTS`].
pub fn part(id: &str) -> usize {
    CH46_DMG_PARTS.iter().position(|p| p.id == id).unwrap_or_else(|| panic!("CH-46 part {id}"))
}
const ENG1: usize = 0;
const ENG2: usize = 1;
const FXMSN: usize = 2;
const AXMSN: usize = 3;
const SYNC: usize = 4;
const HYD: usize = 7;
const HYD2: usize = 8;
const AFCS: usize = 10;
const FUEL: usize = 11;
const CABIN: usize = 14;

/// `P.hp`: health 0..1 per part, in [`CH46_DMG_PARTS`] order.
pub type Ch46Hp = [f64; 15];
/// The systems the damage switches (`P.sys`): the engine condition levers, AFCS, SAS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ch46Sys {
    pub ecl: [f64; 2],
    pub afcs: bool,
    pub sas: bool,
}
/// An event (`{ e, k }` / `{ e, id }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DmgEvent {
    pub e: &'static str,
    pub k: Option<usize>,
    pub id: Option<&'static str>,
}
impl DmgEvent {
    fn e(e: &'static str) -> Self {
        DmgEvent { e, k: None, id: None }
    }
}

/// `createCH46Damage(P, rng)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Ch46Damage {
    pub fire: [f64; 2],
    pub fire_t: [f64; 2],
    pub bottles: f64,
    pub events: Vec<DmgEvent>,
    pub sync_gone: bool,
}
impl Default for Ch46Damage {
    fn default() -> Self {
        Self::new()
    }
}
impl Ch46Damage {
    pub fn new() -> Self {
        Ch46Damage { fire: [0.0; 2], fire_t: [0.0; 2], bottles: 2.0, events: Vec::new(), sync_gone: false }
    }
    pub fn reset(&mut self) {
        self.fire = [0.0; 2];
        self.fire_t = [0.0; 2];
        self.bottles = 2.0;
        self.sync_gone = false;
        self.events.clear();
    }
    /// `after(part)`: the follow-ups (fire) after the player layer took its share of a hit.
    pub fn after(&mut self, part: usize, h: &Ch46Hp, rng: &mut dyn FnMut() -> f64) {
        let k = if part == ENG1 {
            Some(0)
        } else if part == ENG2 {
            Some(1)
        } else {
            None
        };
        if let Some(k) = k
            && h[part] < 0.35
            && h[part] > 0.0
            && !crate::truthy(self.fire[k])
            && rng() < 0.5
        {
            self.ignite(k);
        }
        if part == FUEL && h[FUEL] < 0.3 && rng() < 0.12 {
            let k = if rng() < 0.5 { 0 } else { 1 };
            self.ignite(k);
        }
    }
    pub fn ignite(&mut self, k: usize) {
        if crate::truthy(self.fire[k]) {
            return;
        }
        self.fire[k] = 1.0;
        self.fire_t[k] = 0.0;
        self.events.push(DmgEvent { k: Some(k), ..DmgEvent::e("fire") });
    }
    /// `extinguish()`: O, a bottle into the burning engine (the left first); 85 % puts it out; the engine is shut down.
    pub fn extinguish(&mut self, sys: &mut Ch46Sys, rng: &mut dyn FnMut() -> f64) -> String {
        let k = if crate::truthy(self.fire[0]) {
            0
        } else if crate::truthy(self.fire[1]) {
            1
        } else {
            return (if self.bottles > 0.0 { "NO FIRE" } else { "BOTTLES EMPTY" }).into();
        };
        if self.bottles <= 0.0 {
            return "BOTTLES EMPTY".into();
        }
        self.bottles -= 1.0;
        sys.ecl[k] = 0.0;
        if rng() < 0.85 {
            self.fire[k] = 0.0;
            return format!("NO {} FIRE OUT  -  ENGINE SHUT DOWN", k + 1);
        }
        format!(
            "NO {} STILL BURNING  -  {}",
            k + 1,
            if crate::truthy(self.bottles) { "SECOND BOTTLE: O" } else { "NO AGENT LEFT: LAND NOW" }
        )
    }
    /// `update(dt, S)`: per step, before the flight model: fires, oil, the sync shaft, AFCS; writes `S.mods` (engK,
    /// vib) and returns the events. `rpm` and `torque` are `S.rpm` and `S.torque` (NaN: undefined), `mods` is
    /// `S.mods` (created when absent).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f64,
        h: &mut Ch46Hp,
        sys: &mut Ch46Sys,
        rpm: f64,
        torque: f64,
        mods: &mut Option<Mods>,
        rng: &mut dyn FnMut() -> f64,
    ) -> Vec<DmgEvent> {
        let mut out = std::mem::take(&mut self.events);
        let m: &mut Mods = mods.get_or_insert_with(Mods::default);
        for k in 0..2 {
            if !crate::truthy(self.fire[k]) {
                continue;
            }
            let id = if k == 1 { ENG2 } else { ENG1 };
            self.fire_t[k] += dt;
            h[id] = max(0.0, h[id] - 0.03 * dt);
            h[AXMSN] = max(0.0, h[AXMSN] - 0.004 * dt);
            if self.fire_t[k] > 60.0 {
                h[CABIN] = max(0.0, h[CABIN] - 0.01 * dt);
            }
            if h[id] <= 0.0 && sys.ecl[k] == 0.0 && rng() < dt / 15.0 {
                // burnt out, fuel off
                self.fire[k] = 0.0;
                out.push(DmgEvent { k: Some(k), ..DmgEvent::e("fireOut") });
            }
        }
        // engine power with damage (a damaged T58 gives less; dead = out)
        m.eng_k[0] = Some(if h[ENG1] > 0.05 { 0.4 + 0.6 * h[ENG1] } else { 0.0 });
        m.eng_k[1] = Some(if h[ENG2] > 0.05 { 0.4 + 0.6 * h[ENG2] } else { 0.0 });
        // transmission oil: below 35 % the gearbox runs hot and wears on to a seizure while the rotor turns
        for (id, name) in [(FXMSN, "fxmsn"), (AXMSN, "axmsn")] {
            if h[id] < 0.35 && h[id] > 0.0 && rpm > 0.3 {
                h[id] = max(0.0, h[id] - 0.004 * dt);
                if h[id] == 0.0 {
                    out.push(DmgEvent { id: Some(name), ..DmgEvent::e("seized") });
                }
            }
        }
        // the sync shaft: damaged, it can fail under torque; failed with the rotors turning = the blades meet
        let tq = if crate::truthy(torque) { torque } else { 0.5 };
        if !self.sync_gone && h[SYNC] < 0.3 && rpm > 0.3 && rng() < (0.3 - h[SYNC]) * 0.08 * max(0.3, tq) * dt {
            h[SYNC] = 0.0;
        }
        if !self.sync_gone && h[SYNC] <= 0.0 && rpm > 0.3 {
            self.sync_gone = true;
            out.push(DmgEvent::e("syncFail"));
        }
        // JS defect carried: `m.vib = (m.vib || 0) + (1 - h.sync) * 0.3` adds to the persistent S.mods every step, so a
        // damaged sync shaft's vibration grows without bound (the flight model caps S.vib at 1); meant `=`
        m.vib = Some(or0(m.vib) + (1.0 - h[SYNC]) * 0.3);
        // AFCS: damaged = off (no re-engage); badly = SAS off as well
        if h[AFCS] < 0.4 && sys.afcs {
            sys.afcs = false;
            out.push(DmgEvent::e("afcsFail"));
        }
        if h[AFCS] < 0.15 {
            sys.sas = false;
        }
        out
    }
    /// `boost()`: the better of the two flight control systems.
    pub fn boost(h: &Ch46Hp) -> f64 {
        max(h[HYD], h[HYD2])
    }
    pub fn damaged(&self) -> bool {
        crate::truthy(self.fire[0]) || crate::truthy(self.fire[1]) || self.bottles < 2.0
    }
    /// `repair()`: the ground crew: fires out, bottles refilled.
    pub fn repair(&mut self) {
        self.fire = [0.0; 2];
        self.fire_t = [0.0; 2];
        self.bottles = 2.0;
    }
}
