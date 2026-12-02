//! SIM MODE's AI Hornet strike wing (sim/strike.js, ngc-war `strike`) in the war: what it reads of the war and asks of
//! it ([`StrikeEnv`]: `StrikeWar`), and how its jets are kept one object with the air war's.
//!
//! In the JS a Hornet `u` is one object: the wing's (its phase, target, bombs), the air war's (`u.ai` flown by
//! `AW.update`, the deck's queue) and the war's (`W.units`: hit, dying, removed). The port keeps three records under
//! one id: the wing's `StrikeJet` (it owns a copy of the pilot), the air war's `AirUnit` (the live pilot, which owns
//! the airframe) and the war's `Unit`. Before every call into the wing the air war's pilot and the war's flags are
//! copied into the jet ([`sync_in`]); after it the pilot goes back and a jet the wing wrote off (`u.dead`: recovered, no
//! deck) is dead in the war too ([`sync_out`]). The wing writes the pilot (`P.set`, `P.strike`, `P.anchor`,
//! `T.radar`) and reads the airframe; nothing else touches the copy between the two calls.
use std::collections::BTreeMap;

use ngc_air::airwar::{AirKind, AirUnit};
use ngc_core::dice::Dice;
use ngc_core::three::Vector3;
use ngc_war::awwar::{self, AirState};
use ngc_war::strike::{StrikeCarrier, StrikeJet, StrikeWar, StrikeWing, TgtView};
use ngc_war::war::{Target, War};

use crate::host::Host;

/// The wing's jets by name: their id in the war and the air war.
pub(crate) type JetIds = BTreeMap<String, u64>;

/// The air war's record of a new Hornet (strike.js's `u`: no cooldown, no phase of the war's, no decoys).
fn strike_unit(id: u64, jet: &StrikeJet) -> AirUnit {
    AirUnit {
        id,
        kind: AirKind::Strike,
        side: 1,
        ai: Some(jet.ai.clone()),
        drone: None,
        yaw: 0.0,
        hp: jet.hp,
        hp_max: jet.hp_max,
        r: jet.r,
        cd: None,
        ph: None,
        name: jet.name.clone(),
        cap: None,
        decoys: None,
        home: None,
        tgt: None,
        delay: None,
        deck_e: None,
        deck_what: None,
        anchor: None,
        cat_t: None,
        turn_t: None,
        rec_t: None,
        going_home: false,
        ejected: false,
        dying: false,
        dead: false,
        gone: false,
        stowed: false,
        told_down: false,
    }
}

fn air_unit(st: &mut AirState, id: u64) -> Option<&mut AirUnit> {
    st.units.iter_mut().chain(st.aw.pending.iter_mut()).find(|u| u.id == id)
}

/// The air war's pilot and the war's flags into the wing's jets (the JS's one object, read by the wing).
pub(crate) fn sync_in(wing: &mut StrikeWing, ids: &JetIds, st: &mut AirState, w: &War) {
    for j in &mut wing.jets {
        let Some(&id) = ids.get(&j.name) else { continue };
        if let Some(p) = air_unit(st, id).and_then(|u| u.ai.as_ref()) {
            j.ai = p.clone();
        }
        // (a jet taken out of W.units this step is in `gone`; one in the hangar is in neither and keeps its flags)
        if let Some(u) = w.unit(id).or_else(|| w.gone.iter().rev().find(|u| u.id == id)) {
            j.dead |= u.dead;
            j.dying = u.dying;
            j.hp = u.hp;
        } else if let Some(u) = air_unit(st, id) {
            j.dead |= u.dead;
        }
    }
}

/// The wing's pilots back into the air war; a jet the wing wrote off is dead in the war and the air war.
pub(crate) fn sync_out(wing: &StrikeWing, ids: &JetIds, st: &mut AirState, w: &mut War) {
    for j in &wing.jets {
        let Some(&id) = ids.get(&j.name) else { continue };
        if let Some(u) = air_unit(st, id) {
            u.ai = Some(j.ai.clone());
            if j.dead {
                u.dead = true;
            }
        }
        if j.dead
            && let Some(u) = w.unit_mut(id)
        {
            u.dead = true;
        }
    }
}

/// What the strike wing reads of the war and asks of it, for one call.
pub(crate) struct StrikeEnv<'a, 'b> {
    pub w: &'a mut War,
    pub h: &'a mut Host,
    pub d: &'a mut (dyn Dice + 'b),
    /// jets spawned in the air (`add_unit`): joined by the caller once the wing's call returns
    pub join: Vec<String>,
}

fn struct_view(w: &War, isl: usize, k: usize) -> Option<TgtView> {
    let s = w.islands.get(isl)?.structs.get(k)?;
    Some(TgtView {
        ship: false,
        x: s.x,
        y: s.y,
        z: s.z,
        h: s.h,
        v: Vector3::ZERO,
        dead: s.dead,
        gone: false,
        sinking: false,
        side: s.side,
        aa: s.kind == "aa",
    })
}

impl StrikeWar for StrikeEnv<'_, '_> {
    fn carrier(&self) -> Option<StrikeCarrier> {
        let c = self.w.carrier.and_then(|id| self.w.unit(id))?;
        Some(StrikeCarrier { p: c.p, yaw: c.yaw, sinking: c.sinking.is_some() })
    }
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.h.zone.borrow_mut().terrain_h(x, z)
    }
    fn target(&self, t: Target) -> Option<TgtView> {
        match t {
            // (the JS holds the structure itself; the port names it by its place in `I.structs`)
            Target::Struct(isl, k) => struct_view(self.w, isl, k),
            Target::Unit(id) => {
                // (a ship that left W.units this step is read as it last was; one gone before: `gone(t)` is true)
                let u = self.w.unit(id).or_else(|| self.w.gone.iter().rev().find(|u| u.id == id))?;
                Some(TgtView {
                    ship: u.dims,
                    x: u.p.x,
                    y: u.p.y,
                    z: u.p.z,
                    h: 0.0,
                    v: u.v,
                    dead: u.dead,
                    gone: u.gone,
                    sinking: u.sinking.is_some(),
                    side: u.side,
                    aa: false,
                })
            }
            _ => None,
        }
    }
    fn island_structs(&self, isl: usize) -> Vec<TgtView> {
        (0..self.w.islands[isl].structs.len()).filter_map(|k| struct_view(self.w, isl, k)).collect()
    }
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) {
        self.w.drop_bomb(p, v);
    }
    fn feed(&mut self, msg: &str) {
        self.h.say(msg, "info");
    }
    fn store_mat(&mut self) -> &mut f64 {
        &mut self.w.p.mat
    }
    fn deck_ops(&self) -> bool {
        self.h.air.is_some() && self.h.deck.is_some()
    }
    fn deck_launch(&mut self, name: &str, what: &str, jet: &mut StrikeJet) {
        let id = self.h.new_id();
        self.h.jet_ids.insert(name.to_string(), id);
        let u = strike_unit(id, jet);
        let mut st = self.h.air.take().unwrap();
        awwar::deck_launch_new(&mut st, self.w, self.h, u, what, self.d);
        self.h.air = Some(st);
        *self.h.log.made.entry("air strike (side 1)".into()).or_default() += 1;
    }
    fn add_unit(&mut self, name: &str) {
        self.join.push(name.to_string());
    }
}

impl StrikeEnv<'_, '_> {
    /// The jets the wing spawned in the air (`add_unit`), into the air war and `W.units`.
    pub fn join_spawned(&mut self, wing: &StrikeWing) {
        for name in std::mem::take(&mut self.join) {
            let Some(j) = wing.jets.iter().find(|j| j.name == name) else { continue };
            let id = self.h.new_id();
            self.h.jet_ids.insert(name.clone(), id);
            let u = strike_unit(id, j);
            awwar::join(self.h.air.as_mut().unwrap(), self.w, u);
            *self.h.log.made.entry("air strike (side 1)".into()).or_default() += 1;
        }
    }
}

/// The wing's deck callbacks need only the feed (`onAirborne`'s line).
pub(crate) struct FeedOnly(pub Vec<String>);
impl StrikeWar for FeedOnly {
    fn carrier(&self) -> Option<StrikeCarrier> {
        unreachable!("the deck's callbacks read only the feed")
    }
    fn terrain_h(&self, _: f64, _: f64) -> f64 {
        unreachable!()
    }
    fn target(&self, _: Target) -> Option<TgtView> {
        unreachable!()
    }
    fn island_structs(&self, _: usize) -> Vec<TgtView> {
        unreachable!()
    }
    fn drop_bomb(&mut self, _: Vector3, _: Vector3) {
        unreachable!()
    }
    fn feed(&mut self, msg: &str) {
        self.0.push(msg.into());
    }
    fn store_mat(&mut self) -> &mut f64 {
        unreachable!()
    }
    fn deck_ops(&self) -> bool {
        unreachable!()
    }
    fn deck_launch(&mut self, _: &str, _: &str, _: &mut StrikeJet) {
        unreachable!()
    }
    fn add_unit(&mut self, _: &str) {
        unreachable!()
    }
}
