//! SIM MODE's telemetry (sim/telemetry.js, ngc-war `telemetry`) on the native war: what it reads of the war, with
//! stable identities for what the JS marks on the objects themselves (`u._simDown`, `s._simDown`, `b._simSeen`).
//!
//! - a unit is its id; a round is its `Proj::id` (`W.shots` at `shoot`);
//! - a structure is its island, kind and place (structures do not move; the one removal, an SA-2 wreck cleared for a
//!   new battery, shifts the indices of the ones after it, so the index cannot name it). A new battery on a wreck's
//!   exact spot would share the wreck's name: the wreck was counted down once, the new one is counted again when it
//!   dies, as the JS counts them (the set's `delete` for a "rebuilt" one changes no count).
use ngc_war::telemetry::{TGround, TIsland, TShip, TStruct, TUnit, WarView};
use ngc_war::war::{Unit, War};

use crate::host::Host;

fn t_unit(u: &Unit, h: &Host) -> TUnit {
    TUnit {
        uid: u.id,
        ty: u.ty.clone(),
        side: u.side,
        dead: u.dead,
        dying: u.dying,
        gone: u.gone,
        recovered: h.recovered.contains(&u.id),
        stowed: u.stowed,
        hp: u.hp,
        p: true,
        dims: u.dims,
        sinking: u.sinking,
        ground: u.ground,
    }
}

/// A structure's identity: FNV over its island, kind and place.
fn struct_uid(isl: usize, kind: &str, x: f64, z: f64) -> u64 {
    let mut h: u64 = 1469598103934665603;
    let mut mix = |b: u64| {
        h ^= b;
        h = h.wrapping_mul(1099511628211);
    };
    mix(isl as u64);
    for c in kind.bytes() {
        mix(c as u64);
    }
    mix(x.to_bits());
    mix(z.to_bits());
    h
}

fn ship(w: &War, id: Option<u64>) -> Option<TShip> {
    let u = w.unit(id?)?;
    Some(TShip { hp: u.hp, hp_max: u.hp_max, sinking: u.sinking })
}

/// What the telemetry reads of the war now.
pub(crate) fn war_view(w: &War, h: &Host) -> WarView {
    let ground = h.gw.as_ref().map(|gw| {
        gw.sim
            .units
            .iter()
            .map(|u| TGround {
                id: u.id,
                alive: u.alive,
                side: u.side,
                kind: u.kind.name().into(),
                able: u.mar.as_ref().is_none_or(|m| m.able),
                vehicle: u.rw.as_ref().is_some_and(|r| r.vehicle),
            })
            .collect()
    });
    WarView {
        time: w.time,
        units: w.units.iter().map(|u| t_unit(u, h)).collect(),
        ground,
        islands: w
            .islands
            .iter()
            .enumerate()
            .map(|(k, i)| TIsland {
                name: i.name.clone(),
                kind: i.kind.clone(),
                owner: i.owner,
                structs: i
                    .structs
                    .iter()
                    .map(|s| TStruct {
                        uid: struct_uid(k, &s.kind, s.x, s.z),
                        kind: s.kind.clone(),
                        dead: s.dead,
                        side: s.side,
                        building: s.building,
                    })
                    .collect(),
            })
            .collect(),
        proj: w.proj.iter().map(|b| b.id).collect(),
        p_mat: w.p.mat,
        p_fuel: w.p.fuel,
        e_mat: w.e.mat,
        e_bship: w.e.bship,
        carrier: ship(w, w.carrier),
        enemy_carrier: ship(w, w.enemy_carrier),
        battleship: ship(w, w.battleship),
        over: w.over.clone(),
    }
}

/// The units that left `W.units` this step, as they last were (the JS's `known` Set still holds the objects).
pub(crate) fn gone(w: &War, h: &Host) -> Vec<TUnit> {
    w.gone.iter().map(|u| t_unit(u, h)).collect()
}

/// `T.sample()` after the step.
pub(crate) fn sample(w: &War, h: &mut Host) {
    if h.tel.is_none() {
        return;
    }
    let v = war_view(w, h);
    let g = gone(w, h);
    h.tel.as_mut().unwrap().sample(&v, &g);
}
