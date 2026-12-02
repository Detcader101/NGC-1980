//! The headless runner's own checks (tools/sim/headless.mjs `runaways` and `sanity`), a census, and a digest of a
//! war's state (simbench's determinism): what SIM MODE checks a war by when there is no tape to compare it with.
use std::collections::BTreeMap;

use crate::Sim;

/// headless.mjs `runaways`: units thrown off the map, gone NaN, or far too fast.
pub fn runaways(sim: &Sim) -> Vec<String> {
    let w = sim.war();
    let mut out = Vec::new();
    for u in &w.units {
        if u.dead {
            continue;
        }
        let sp = u.v.length();
        let nan = !(u.p.x + u.p.y + u.p.z).is_finite();
        if nan || u.p.x.abs() > 20000.0 || u.p.z.abs() > 20000.0 || sp > 900.0 {
            out.push(format!(
                "t {:.0}: {} (side {}) {}",
                w.time,
                u.ty,
                u.side,
                if nan { "NaN" } else { "off the map or too fast" }
            ));
        }
    }
    out
}

/// headless.mjs `sanity`: NaN materiel, a NaN soldier.
pub fn sanity(sim: &Sim) -> Option<String> {
    let w = sim.war();
    if !w.p.mat.is_finite() || !w.e.mat.is_finite() {
        return Some("NaN materiel".into());
    }
    for u in &sim.ground_war().sim.units {
        if u.alive && !(u.x + u.z).is_finite() {
            return Some(format!("NaN ground unit {:?}", u.kind));
        }
    }
    None
}

/// The units standing, by "side type".
pub fn census(sim: &Sim) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for u in sim.war().units.iter().filter(|u| !u.dead) {
        *m.entry(format!("{} {}", u.side, u.ty)).or_default() += 1;
    }
    m
}

/// A digest of the war's state (FNV over the bits): time, stores, dice drawn, every unit's id, place and hit points,
/// the islands' owners, the ground war's units' places. Two wars with the same digest went the same way.
pub fn digest(sim: &Sim) -> u64 {
    let w = sim.war();
    let mut dig: u64 = 1469598103934665603;
    let mut mix = |x: f64| {
        dig ^= x.to_bits();
        dig = dig.wrapping_mul(1099511628211);
    };
    mix(w.time);
    mix(w.p.mat);
    mix(w.e.mat);
    mix(sim.dice_drawn() as f64);
    for u in &w.units {
        mix(u.id as f64);
        mix(u.p.x);
        mix(u.p.y);
        mix(u.p.z);
        mix(u.hp);
    }
    for i in &w.islands {
        mix(i.owner as f64);
    }
    for u in &sim.ground_war().sim.units {
        mix(u.x);
        mix(u.z);
    }
    dig
}
