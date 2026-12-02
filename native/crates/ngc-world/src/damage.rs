//! The lived-in world's buildings take damage: a port of `game/js/world/damage.js` (one registry per thread in the
//! JS; one [`Damage`] here).
//!
//! A building soaks up blasts: each explosion of size s within R = 2 + 2.4 s metres of its walls and below its roof
//! does (s - 0.5) (1 - d / R)^1.5. Past 45 % of its hp it is DAMAGED, past 100 % DESTROYED. Keys are rooms.js
//! planOf's (type:seed:x10:z10).

use std::collections::HashMap;

use ngc_core::jsmath::{cos, hypot2, max, pow, sin};

/// `HP`: hit points by building type (2 for any other type).
pub fn hp(t: &str) -> f64 {
    match t {
        "house" => 2.6,
        "cottage" => 2.0,
        "terrace" => 3.4,
        "church" => 6.0,
        "petrol" => 2.2,
        "barn" => 2.6,
        "boatshed" => 1.6,
        "school" => 3.6,
        "chapel" => 3.2,
        "vhall" => 2.4,
        "parlour" => 2.4,
        "office" => 1.0,
        "garage" => 1.2,
        _ => 2.0,
    }
}

/// A building as chunkgen.js's `dyn.bld` holds it: key, type, position, yaw, footprint, height, depth offset.
#[derive(Clone, Debug)]
pub struct Bld {
    pub k: String,
    pub t: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub w: f64,
    pub d: f64,
    pub h: f64,
    pub dz: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    Intact,
    Damaged,
    Destroyed,
}

impl Cond {
    pub fn name(self) -> &'static str {
        match self {
            Cond::Intact => "intact",
            Cond::Damaged => "damaged",
            Cond::Destroyed => "destroyed",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct St {
    pub dmg: f64,
    pub cond: Cond,
}

type Listener = Box<dyn FnMut(&Bld, Cond, Cond)>;

/// `DAMAGE`: the registry.
#[derive(Default)]
pub struct Damage {
    pub state: HashMap<String, St>,
    listeners: Vec<Listener>,
}

impl Damage {
    pub fn new() -> Damage {
        Damage::default()
    }

    pub fn cond(&self, k: &str) -> Cond {
        self.state.get(k).map_or(Cond::Intact, |s| s.cond)
    }

    pub fn dead(&self, k: &str) -> bool {
        self.state.get(k).is_some_and(|s| s.cond == Cond::Destroyed)
    }

    /// `onChange(fn)`: called with (building, new condition, old condition).
    pub fn on_change(&mut self, f: impl FnMut(&Bld, Cond, Cond) + 'static) {
        self.listeners.push(Box::new(f));
    }

    /// `dist(b, x, z)`: distance from (x, z) to the building's walls (0 inside).
    pub fn dist(b: &Bld, x: f64, z: f64) -> f64 {
        let c = cos(b.yaw);
        let s = sin(b.yaw);
        let dx = x - b.x;
        let dz = z - b.z;
        let u = c * dx - s * dz;
        let v = s * dx + c * dz - b.dz;
        hypot2(max(0.0, u.abs() - b.w / 2.0), max(0.0, v.abs() - b.d / 2.0))
    }

    /// `hit(b, x, y, z, s)`: a blast of size s; the new condition when it changed, else None.
    pub fn hit(&mut self, b: &Bld, x: f64, y: f64, z: f64, s: f64) -> Option<Cond> {
        if y > b.y + b.h + 5.0 || y < b.y - 6.0 {
            return None;
        }
        let r = 2.0 + 2.4 * s;
        let d = Damage::dist(b, x, z);
        if d >= r {
            return None;
        }
        let dmg = max(0.0, s - 0.5) * pow(1.0 - d / r, 1.5);
        if dmg < 0.02 {
            return None;
        }
        let st = self.state.entry(b.k.clone()).or_insert(St { dmg: 0.0, cond: Cond::Intact });
        if st.cond == Cond::Destroyed {
            return None;
        }
        let hp = hp(&b.t);
        let was = st.cond;
        st.dmg += dmg;
        st.cond = if st.dmg >= hp {
            Cond::Destroyed
        } else if st.dmg >= hp * 0.45 {
            Cond::Damaged
        } else {
            Cond::Intact
        };
        let now = st.cond;
        if now == was {
            return None;
        }
        for f in &mut self.listeners {
            f(b, now, was);
        }
        Some(now)
    }

    /// `set(b, cond)`: knock it straight to a condition (tests, scripted events).
    pub fn set(&mut self, b: &Bld, cond: Cond) {
        let st = self.state.entry(b.k.clone()).or_insert(St { dmg: 0.0, cond: Cond::Intact });
        let was = st.cond;
        if was == cond {
            return;
        }
        st.cond = cond;
        st.dmg = match cond {
            Cond::Destroyed => hp(&b.t),
            Cond::Damaged => hp(&b.t) * 0.5,
            Cond::Intact => 0.0,
        };
        for f in &mut self.listeners {
            f(b, cond, was);
        }
    }
}
