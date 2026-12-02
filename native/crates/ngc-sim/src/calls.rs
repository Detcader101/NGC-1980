//! main.js's other calls on the war for the player (sim2, goal 3): the research page's `war.research`, the sea's
//! `war.setSea` / `war.setSeaDrift`, the fog of war's `war.setVisibility`.
use std::collections::BTreeSet;

use ngc_war::techtree::Econ;

use crate::Sim;

/// The player's fog of war as war.js's `setVisibility` reads it (main.js's `fog`: the program's own grid, filled from
/// [`Sim::vision_sources`]).
pub trait Fog {
    /// Seen now.
    fn visible_at(&self, x: f64, z: f64) -> bool;
    /// Seen once.
    fn explored_at(&self, x: f64, z: f64) -> bool;
}

/// What the last [`Sim::set_visibility`] left (war.js puts it on the meshes; here the program reads it).
#[derive(Clone, Debug, Default)]
pub struct Visibility {
    /// The RUNAWAY's units out of sight: the war's (`u.mesh.visible`) and the ground war's (`u.fogVis`).
    pub hidden: BTreeSet<u64>,
    /// Each island's structures shown (`fog.exploredAt` of the island or its pad), in island order.
    pub explored: Vec<bool>,
    /// The container ships already reported (`u.spotted`).
    pub spotted: BTreeSet<u64>,
}

impl Sim {
    /// war.js `W.research(side, id)`: the side's research started, paid from its store (`T.research(id, econ)`):
    /// Err with the tree's reason ('ALREADY RESEARCHED', 'NEEDS 40 MATERIEL', ...).
    pub fn research(&mut self, side: u8, id: &str) -> Result<(), String> {
        let st = self.store(side);
        let mut e = Econ { mat: st.mat, fuel: st.fuel };
        let Some(t) = self.war.tech.get_mut(side as usize).and_then(Option::as_mut) else {
            return Err("NO SUCH SIDE".into());
        };
        t.research(id, Some(&mut e))?;
        let st = self.war.store(side);
        st.mat = e.mat;
        st.fuel = e.fuel;
        Ok(())
    }

    /// war.js `W.setSea(ss, dir = W.sea.dir)`: the weather set to sea state `ss` now and the sea retuned (main.js's
    /// sea menu, 0..7). Returns the state's name.
    pub fn set_sea(&mut self, ss: f64, dir: Option<f64>) -> &'static str {
        self.host.navy.as_mut().unwrap().set_sea(ss, dir)
    }

    /// war.js `W.setSeaDrift(on)`: the weather drifts round the set state (or holds it).
    pub fn set_sea_drift(&mut self, on: bool) {
        self.host.navy.as_mut().unwrap().set_sea_drift(on);
    }

    /// war.js `W.setVisibility(fog)` (main.js every 0.25 s): the RUNAWAY's units in sight or not, the islands'
    /// structures explored, a container ship's first sighting in the feed ("RADAR: ENEMY CONTAINER SHIP SPOTTED"),
    /// `I.seen` set to the owner of an island whose pad is in sight. Read back with [`Sim::visibility`].
    pub fn set_visibility(&mut self, fog: &dyn Fog) {
        let v = std::sync::Arc::make_mut(&mut self.host.vis);
        v.hidden.clear();
        let mut said = 0;
        for u in self.war.units.iter().filter(|u| u.side == 2) {
            if !fog.visible_at(u.p.x, u.p.z) {
                v.hidden.insert(u.id);
            } else if u.ty == "freighter" && v.spotted.insert(u.id) {
                said += 1;
            }
        }
        if let Some(gw) = self.host.gw.as_ref() {
            for u in gw.sim.units.iter().filter(|u| u.side == 2) {
                if !fog.visible_at(u.x, u.z) {
                    v.hidden.insert(u.id);
                }
            }
        }
        v.explored =
            self.war.islands.iter().map(|i| fog.explored_at(i.x, i.z) || fog.explored_at(i.pad.x, i.pad.z)).collect();
        for i in self.war.islands.iter_mut() {
            if fog.visible_at(i.pad.x, i.pad.z) {
                i.seen = i.owner as f64;
            }
        }
        for _ in 0..said {
            self.host.say("RADAR: ENEMY CONTAINER SHIP SPOTTED  -  SINK IT TO CUT THEIR SUPPLY", "info");
        }
    }

    /// What the last [`Sim::set_visibility`] left.
    pub fn visibility(&self) -> &Visibility {
        &self.host.vis
    }
}

/// A unit another of the program's modules flies or drives (war.js 692 `W.addExternal(u)`): drop.js's and airdrop.js's
/// KC-130 dropship (`type: 'dropship'`, r 11, hp 14), armordelivery.js's LCM (`'lcm'`, r 9, hp 14). The war does not
/// move it (`u.ext`: no ship's or aircraft's update), but sees it, shoots at it and gives sight from it.
#[derive(Clone, Debug, PartialEq)]
pub struct External {
    pub ty: String,
    pub side: u8,
    pub pos: crate::V3,
    pub vel: crate::V3,
    /// Its size for the war's hits (`u.r`) and its hit points (`hp`, `hpMax`).
    pub r: f64,
    pub hp: f64,
}

impl Sim {
    /// war.js `W.addExternal(u)` (drop.js 128, airdrop.js 92, armordelivery.js 92): the unit joins `W.units`; its id.
    /// Move it before each step with [`Sim::move_external`] (the JS shares the craft's own position object); read its
    /// `hp`, `state` back from [`Sim::unit`] (the dropship's damage model takes the war's hits from the drop in hp).
    pub fn add_external(&mut self, e: &External) -> u64 {
        let id = self.host.new_id();
        self.war.units.push(ngc_war::war::Unit {
            id,
            ty: e.ty.clone(),
            side: e.side,
            ext: true,
            p: ngc_core::three::Vector3::new(e.pos[0], e.pos[1], e.pos[2]),
            v: ngc_core::three::Vector3::new(e.vel[0], e.vel[1], e.vel[2]),
            r: e.r,
            hp: e.hp,
            hp_max: e.hp,
            ..Default::default()
        });
        self.standing.insert(id);
        id
    }
    /// The external unit's place and velocity now (the craft's own: `u.p = sim.pos`, `u.v = sim.vel`).
    pub fn move_external(&mut self, id: u64, pos: crate::V3, vel: crate::V3) {
        if let Some(u) = self.war.units.iter_mut().find(|u| u.id == id && u.ext) {
            u.p = ngc_core::three::Vector3::new(pos[0], pos[1], pos[2]);
            u.v = ngc_core::three::Vector3::new(vel[0], vel[1], vel[2]);
        }
    }
    /// Done with it (drop.js 103 `M.plane.u.gone = true`): the war drops it at its next step.
    pub fn remove_external(&mut self, id: u64) {
        if let Some(u) = self.war.units.iter_mut().find(|u| u.id == id && u.ext) {
            u.gone = true;
        }
    }
}
