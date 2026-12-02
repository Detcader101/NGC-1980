//! units/groundwar/casevac.js: casualty evacuation over the ground war: the player's Huey put down by the wounded loads
//! them (one every few seconds, up to six) and delivers them on the ALBATROSS or at a friendly HQ; a Sea Knight on an
//! island keeps its ramp down while the island's wounded are carried aboard; the sickbay returns them to the pool; the
//! queries the player's Marine uses.
//!
//! What it reads of the war is handed in ([`CvWorld`]: the player, the carrier, the islands, the medic tech's rate) and
//! the Sea Knights' fate by a callback; its messages to the feed are kept in [`Casevac::feed`]. The Sea Knight's
//! unload hook (`CV.landing` wraps the rotary unit's) is [`Casevac::unload`], called by the rotary side with the answer
//! of its own hook. `CV.kitOfDead` (the dead man's kit, searched item by item: the infantry's inventory) is left to the
//! infantry port; `CV.setPlayer` / `patients` take the player's Marine (marine.js, the infantry's).

use ngc_core::jsmath::{hypot2, min};

use super::groundsim::{GroundSim, GsKind};

/// `EVAC`
pub mod evac {
    pub const HUEY_CAP: f64 = 6.0;
    pub const CH46_CAP: f64 = 12.0;
    pub const LOAD_S: f64 = 5.0;
    pub const REACH: f64 = 45.0;
    pub const RECOVER: f64 = 240.0;
    pub const SEAT: f64 = 13.0;
}

/// The player as casevac reads him.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CvPlayer {
    /// `P.craft === 'heli'`
    pub heli: bool,
    pub alive: bool,
    pub landed: bool,
    pub pos: [f64; 3],
}
/// An island as casevac reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct CvIsland {
    pub name: String,
    pub hq: bool,
    pub owner: u8,
    pub pad: [f64; 2],
}
/// The war as casevac reads it.
#[derive(Clone, Debug)]
pub struct CvWorld<'a> {
    pub player: Option<CvPlayer>,
    /// the ALBATROSS: (position, sinking)
    pub carrier: Option<([f64; 3], bool)>,
    pub islands: &'a [CvIsland],
    /// `W.techMod(1, 'medic')` (1 without a tech tree)
    pub medic: f64,
}

/// The Huey's cabin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Huey {
    pub aboard: Vec<u64>,
    pub load_t: f64,
    pub was_landed: bool,
}
/// A Sea Knight loading an island's wounded (`F`).
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    /// the war unit (the CH-46)
    pub unit: u64,
    /// the island's name (its messages)
    pub island: String,
    pub island_id: u64,
    pub aboard: f64,
    pub load_t: f64,
    pub done: bool,
    pub home: bool,
    /// `F.tick` (undefined until loading begins)
    pub tick: Option<f64>,
}
/// `CV.stats`
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CvStats {
    pub by_huey: f64,
    pub by_ch46: f64,
    pub delivered: f64,
    pub lost_aboard: f64,
    pub returned: f64,
    pub player_loaded: f64,
}

/// `createCasevac({ GS, W, PL, feed })`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Casevac {
    pub huey: Huey,
    pub flights: Vec<Flight>,
    /// each man's time in the sickbay
    pub sickbay: Vec<f64>,
    pub ready: f64,
    pub stats: CvStats,
    /// the messages to the feed since it was last drained: (text, kind)
    pub feed: Vec<(String, &'static str)>,
}

/// `Math.hypot(a.x - x, a.z - z)`
fn d2(ax: f64, az: f64, x: f64, z: f64) -> f64 {
    hypot2(ax - x, az - z)
}

impl Casevac {
    pub fn new() -> Casevac {
        Casevac::default()
    }
    fn say(&mut self, text: String, kind: &'static str) {
        self.feed.push((text, kind));
    }
    /// The casualties within r of a point that nobody is holding, nearest first by the JS's (stable) sort: the first.
    fn nearest(gs: &GroundSim, list: &[u64], x: f64, z: f64) -> u64 {
        let mut best = list[0];
        let mut bd = {
            let u = &gs.units[gs.ix(best).unwrap()];
            d2(u.x, u.z, x, z)
        };
        for &id in &list[1..] {
            let u = &gs.units[gs.ix(id).unwrap()];
            let d = d2(u.x, u.z, x, z);
            if d < bd {
                bd = d;
                best = id;
            }
        }
        best
    }
    /// `hueyTick(dt)`: the player's Huey on the ground near wounded loads them.
    fn huey_tick(&mut self, dt: f64, gs: &mut GroundSim, w: &CvWorld) {
        let Some(p) = w.player.filter(|p| p.heli && p.alive) else {
            self.huey.load_t = 0.0;
            return;
        };
        if !p.landed {
            self.huey.load_t = 0.0;
            self.huey.was_landed = false;
            for u in gs.units.iter_mut() {
                if let Some(c) = u.mar.as_mut().and_then(|m| m.cas.as_mut())
                    && c.to_huey.is_some()
                {
                    c.to_huey = None;
                    c.walk_ccp = false;
                }
            }
            return;
        }
        // delivered: down on the ALBATROSS deck (or a friendly HQ pad) with wounded aboard
        if !self.huey.aboard.is_empty() {
            let on_ship = w
                .carrier
                .is_some_and(|(c, sinking)| !sinking && d2(p.pos[0], p.pos[2], c[0], c[2]) < 160.0 && p.pos[1] > 3.0);
            let hq =
                w.islands.iter().find(|i| i.hq && i.owner == 1 && d2(p.pos[0], p.pos[2], i.pad[0], i.pad[1]) < 40.0);
            if on_ship || hq.is_some() {
                let n = self.huey.aboard.len() as f64;
                let where_ =
                    if on_ship { "ALBATROSS SICKBAY".to_string() } else { format!("{} AID STATION", hq.unwrap().name) };
                self.deliver(n, &where_);
                self.stats.by_huey += n;
                self.huey.aboard.clear();
            }
        }
        let list: Vec<u64> = gs
            .casualties(p.pos[0], p.pos[2], evac::REACH)
            .into_iter()
            .filter(|id| !gs.units[gs.ix(*id).unwrap()].mar().cas.as_ref().is_some_and(|c| c.held))
            .collect();
        if list.is_empty() || self.huey.aboard.len() as f64 >= evac::HUEY_CAP {
            self.huey.load_t = 0.0;
            return;
        }
        if !self.huey.was_landed {
            self.huey.was_landed = true;
            self.say(
                format!("CASEVAC: {} WOUNDED NEAR THE HUEY  -  STAY DOWN, THEY ARE COMING ABOARD", list.len()),
                "good",
            );
        }
        for id in &list {
            let k = gs.ix(*id).unwrap();
            if let Some(c) = gs.units[k].mar_mut().cas.as_mut() {
                c.to_huey = Some([p.pos[0], p.pos[2]]);
            }
        }
        self.huey.load_t += dt;
        let near = Self::nearest(gs, &list, p.pos[0], p.pos[2]);
        let d = {
            let u = &gs.units[gs.ix(near).unwrap()];
            d2(u.x, u.z, p.pos[0], p.pos[2])
        };
        if self.huey.load_t > evac::LOAD_S + d / 3.0 || d < 4.0 {
            self.huey.load_t = 0.0;
            gs.evacuate(near);
            self.huey.aboard.push(near);
            let n = self.huey.aboard.len();
            let full = if n as f64 >= evac::HUEY_CAP { "  -  FULL" } else { "" };
            self.say(format!("CASEVAC: {n} WOUNDED ABOARD THE HUEY{full}  -  FLY THEM TO THE ALBATROSS"), "good");
        }
    }
    /// `CV.loadIntoHuey(u)`: the player on foot puts a man he carried into the cabin.
    pub fn load_into_huey(&mut self, gs: &mut GroundSim, id: u64) -> bool {
        if self.huey.aboard.len() as f64 >= evac::HUEY_CAP {
            return false;
        }
        gs.evacuate(id);
        self.huey.aboard.push(id);
        self.stats.player_loaded += 1.0;
        let n = self.huey.aboard.len();
        self.say(format!("CASEVAC: {n} WOUNDED ABOARD THE HUEY  -  FLY THEM TO THE ALBATROSS"), "good");
        true
    }
    /// `CV.landing(u, U, I)`: a Sea Knight on the ground at an island; the flight's index.
    pub fn landing(&mut self, unit: u64, island_id: u64, island: &str) -> usize {
        self.flights.push(Flight {
            unit,
            island: island.into(),
            island_id,
            aboard: 0.0,
            load_t: 0.0,
            done: false,
            home: false,
            tick: None,
        });
        self.flights.len() - 1
    }
    /// The Sea Knight's unload hook as `CV.landing` wraps it: `prev_done` is the rotary unit's own answer; (the
    /// answer, the ramp held down this frame).
    pub fn unload(&mut self, f: usize, prev_done: bool, dt: f64, p: [f64; 3], gs: &mut GroundSim) -> (bool, bool) {
        if !prev_done || self.flights[f].done {
            return (prev_done, false);
        }
        let list = gs.casualties(p[0], p[2], 70.0);
        let fl = &self.flights[f];
        if list.is_empty() || fl.aboard >= evac::CH46_CAP || fl.load_t > 90.0 {
            self.flights[f].done = true;
            let fl = &self.flights[f];
            if fl.aboard != 0.0 {
                let t = format!("{}: SEA KNIGHT LIFTING WITH {} WOUNDED", fl.island, fl.aboard);
                self.say(t, "good");
            }
            return (true, false);
        }
        for id in &list {
            let k = gs.ix(*id).unwrap();
            if let Some(c) = gs.units[k].mar_mut().cas.as_mut() {
                c.to_huey = Some([p[0], p[2]]);
            }
        }
        let fl = &mut self.flights[f];
        fl.load_t += dt;
        fl.tick = Some(fl.tick.filter(|t| *t != 0.0 && !t.is_nan()).unwrap_or(0.0) + dt);
        let near = Self::nearest(gs, &list, p[0], p[2]);
        let d = {
            let u = &gs.units[gs.ix(near).unwrap()];
            d2(u.x, u.z, p[0], p[2])
        };
        let fl = &mut self.flights[f];
        if fl.tick.unwrap() > 4.0 + d / 4.0 || d < 6.0 {
            fl.tick = Some(0.0);
            gs.evacuate(near);
            fl.aboard += 1.0;
        }
        (false, true)
    }
    /// `flightsTick()`: `fate(unit)` is (stowed, lost: dying, or dead and not stowed).
    fn flights_tick(&mut self, fate: &dyn Fn(u64) -> (bool, bool)) {
        let mut i = self.flights.len();
        while i > 0 {
            i -= 1;
            let (stowed, lost) = fate(self.flights[i].unit);
            let a = self.flights[i].aboard;
            if stowed {
                if a != 0.0 {
                    self.deliver(a, "ALBATROSS SICKBAY (SEA KNIGHT)");
                    self.stats.by_ch46 += a;
                }
                self.flights.remove(i);
            } else if lost {
                if a != 0.0 {
                    self.stats.lost_aboard += a;
                    self.say(format!("SEA KNIGHT DOWN WITH {a} WOUNDED ABOARD"), "bad");
                }
                self.flights.remove(i);
            }
        }
    }
    /// `deliver(n, where)`
    fn deliver(&mut self, n: f64, where_: &str) {
        self.stats.delivered += n;
        let mut k = 0.0;
        while k < n {
            self.sickbay.push(0.0);
            k += 1.0;
        }
        self.say(format!("{n} WOUNDED DELIVERED TO THE {where_}  -  THEY WILL BE BACK IN THE POOL"), "good");
    }
    /// `sickbayTick(dt)`
    fn sickbay_tick(&mut self, dt: f64, medic: f64) {
        let mut i = self.sickbay.len();
        while i > 0 {
            i -= 1;
            self.sickbay[i] += dt * medic;
            if self.sickbay[i] > evac::RECOVER {
                self.sickbay.remove(i);
                self.ready += 1.0;
                self.stats.returned += 1.0;
            }
        }
    }
    /// `CV.poolCredit(cost)`: a Sea Knight's materiel, less a 13th for every man back from the sickbay.
    pub fn pool_credit(&self, cost: f64) -> f64 {
        min(evac::SEAT, self.ready) / evac::SEAT * cost
    }
    /// `CV.poolUse()`
    pub fn pool_use(&mut self) -> f64 {
        let n = min(evac::SEAT, self.ready);
        self.ready -= n;
        n
    }
    /// `CV.casualtyNear(x, z, r = 2.2)`
    pub fn casualty_near(gs: &GroundSim, x: f64, z: f64, r: f64) -> Option<u64> {
        let (mut best, mut bd) = (None, r);
        for u in &gs.units {
            if u.kind == GsKind::Marine && u.alive && !u.mar().able && !u.mar().evac {
                let d = d2(u.x, u.z, x, z);
                if d < bd {
                    bd = d;
                    best = Some(u.id);
                }
            }
        }
        best
    }
    /// `CV.woundedNear(x, z, r = 2.2)`: also a man on the rich model who bleeds or hurts.
    pub fn wounded_near(gs: &mut GroundSim, x: f64, z: f64, r: f64) -> Option<u64> {
        let (mut best, mut bd) = (None, r);
        for u in gs.units.iter_mut() {
            if u.kind != GsKind::Marine || !u.alive || u.mar().evac {
                continue;
            }
            let hurt =
                !u.mar().able || u.mar_mut().rich.as_mut().is_some_and(|r| r.bleed_rate() > 1.0 || r.pain() > 30.0);
            if hurt {
                let d = d2(u.x, u.z, x, z);
                if d < bd {
                    bd = d;
                    best = Some(u.id);
                }
            }
        }
        best
    }
    /// `CV.bodiesNear(x, z, r = 2.2)`
    pub fn bodies_near(gs: &GroundSim, x: f64, z: f64, r: f64) -> Vec<u64> {
        gs.units
            .iter()
            .filter(|u| u.kind == GsKind::Marine && !u.alive && d2(u.x, u.z, x, z) < r)
            .map(|u| u.id)
            .collect()
    }
    /// `CV.update(dt)`
    pub fn update(&mut self, dt: f64, gs: &mut GroundSim, w: &CvWorld, fate: &dyn Fn(u64) -> (bool, bool)) {
        self.huey_tick(dt, gs, w);
        self.flights_tick(fate);
        self.sickbay_tick(dt, w.medic);
    }
    /// `CV.reset()`
    pub fn reset(&mut self) {
        self.huey.aboard.clear();
        self.flights.clear();
        self.sickbay.clear();
        self.ready = 0.0;
        self.stats = CvStats::default();
    }
}
