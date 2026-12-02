//! The RUNAWAY commander of war.js (`think(pl)`, every 2 s) and `W.spawnGunship`. A port of those two functions;
//! sim/redai.js's copy with a doctrine's knobs is [`crate::redai`].
//!
//! think() builds through war.js's builders (`makeAir`: the rotary module flies what it makes; `buildAA`: the defence
//! module's gun; `makeShip`: a ship with its mounts and seaway motion). Those draw their own dice: they are
//! [`Builders`], and the order of every die think draws itself around them is kept.

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sin};

use crate::dice::{Dice, rnd, rnd2};
use crate::war::{Target, Unit, War};

/// The sea lanes as the commanders ask them (`nav.wet`, `nav.nearestWater`, `nav.path`).
pub trait NavQueries {
    fn wet(&mut self, x: f64, z: f64) -> bool;
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64);
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)>;
}

impl NavQueries for ngc_world::nav::Nav {
    fn wet(&mut self, x: f64, z: f64) -> bool {
        ngc_world::nav::Nav::wet(self, x, z)
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64) {
        ngc_world::nav::Nav::nearest_water(self, x, z)
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        ngc_world::nav::Nav::path(self, x0, z0, x1, z1)
    }
}

/// war.js's builders (`makeAir`, `buildAA`, `makeShip`): they add the unit (or the gun) to the war and draw what
/// dice they draw. Each returns the new unit's id (the gun's index in its island's structures).
pub trait Builders {
    fn make_air(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        ty: &str,
        side: u8,
        x: f64,
        y: f64,
        z: f64,
        target: Target,
    ) -> u64;
    /// `makeAir(type, side, x, y, z, { target, reinforce })` (W.sendDrone's Sea Knight): the builder is told whether
    /// the Marines go to reinforce one of our islands. By default: `make_air`, then the unit carries the flag.
    fn make_air_reinforce(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        ty: &str,
        side: u8,
        p: [f64; 3],
        target: Target,
        reinforce: bool,
    ) -> u64 {
        let id = self.make_air(w, d, ty, side, p[0], p[1], p[2], target);
        if let Some(u) = w.unit_mut(id) {
            u.reinforce = reinforce;
        }
        id
    }
    fn build_aa(&mut self, w: &mut War, d: &mut dyn Dice, isl: usize, side: u8) -> Option<usize>;
    fn make_ship(&mut self, w: &mut War, d: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64;
    /// `feed(text, kind)` (the raid's and the LEVIATHAN's radar calls; seventh pass: the port had dropped them)
    fn feed(&mut self, _text: &str, _kind: &str) {}
}

/// `(a, b)` of a unit's position.
fn pxz(u: &Unit) -> (f64, f64) {
    (u.p.x, u.p.z)
}

impl War {
    /// The raid's radar call (`tgt === W.carrier ? ... : 'RADAR: ENEMY STRIKE HEADING FOR ' + tgt.I.name`).
    pub(crate) fn raid_call(&self, tgt: Target) -> String {
        match tgt {
            Target::Struct(i, _) => format!("RADAR: ENEMY STRIKE HEADING FOR {}", self.islands[i].name),
            _ => "RADAR: ENEMY STRIKE INBOUND ON THE ALBATROSS".into(),
        }
    }
}

impl War {
    /// `W.spawnGunship(side, near, raid)`: a WASP off the launch point (or `near`), guarding there or raiding.
    pub fn spawn_gunship(
        &mut self,
        _side: u8,
        near: Option<[f64; 3]>,
        raid: Target,
        d: &mut dyn Dice,
        b: &mut dyn Builders,
    ) -> u64 {
        let [x, y, z] = near.unwrap_or_else(|| self.launch_point(2));
        let ax = x + rnd2(d, -6.0, 6.0);
        let ay = y + 6.0;
        let az = z + rnd2(d, -6.0, 6.0);
        let id = b.make_air(self, d, "gunship", 2, ax, ay, az, Target::None);
        let phase = rnd(d, 6.28, None);
        let u = self.unit_mut(id).expect("the new gunship");
        u.phase = Some(phase);
        u.home = Some([x, z]);
        u.raid = raid;
        u.target = raid;
        id
    }

    /// The RUNAWAY's ships replan: the KRAKEN's course and the LEVIATHAN's hunt (the end of think()).
    pub(crate) fn plan_enemy_ships(
        &mut self,
        nav: &mut dyn NavQueries,
        run_home: f64,
        flee_mat: f64,
        flee_guns: f64,
        guns: usize,
        pull_back: Option<[f64; 2]>,
    ) {
        let ec = self.enemy_carrier.filter(|&id| self.unit(id).is_some_and(|u| u.sinking.is_none()));
        if let Some(ecid) = ec {
            let e = self.unit(ecid).unwrap().clone();
            let plan = e.plan.unwrap_or(0.0) - 2.0;
            self.unit_mut(ecid).unwrap().plan = Some(plan);
            if plan <= 0.0 || e.path.is_empty() {
                self.unit_mut(ecid).unwrap().plan = Some(25.0);
                let (gx, gz);
                if e.hp < e.hp_max * run_home {
                    let s = pull_back.unwrap_or([self.enemy_start[0], self.enemy_start[1]]);
                    gx = s[0];
                    gz = s[1];
                } else if self.battleship.is_some() || (self.e.mat > flee_mat && guns as f64 > flee_guns) {
                    let (cx, cz) = self.carrier.and_then(|c| self.unit(c)).map(pxz).unwrap_or((0.0, 0.0));
                    let a = atan2(e.p.z - cz, e.p.x - cx);
                    gx = cx + cos(a) * 330.0;
                    gz = cz + sin(a) * 330.0;
                } else {
                    let ii = self
                        .pick_expansion(Some((e.p.x, e.p.z)))
                        .unwrap_or_else(|| self.islands.iter().position(|i| i.name == "CITADEL").unwrap());
                    let i = &self.islands[ii];
                    let a = atan2(e.p.z - i.z, e.p.x - i.x);
                    gx = i.x + cos(a) * (i.r + 90.0);
                    gz = i.z + sin(a) * (i.r + 90.0);
                }
                let (wx, wz) = if nav.wet(gx, gz) { (gx, gz) } else { nav.nearest_water(gx, gz) };
                let path = nav.path(e.p.x, e.p.z, wx, wz);
                self.unit_mut(ecid).unwrap().path = path.into_iter().map(|(a, b)| [a, b]).collect();
            }
        }
        let bs = self.battleship.filter(|&id| self.unit(id).is_some_and(|u| u.sinking.is_none()));
        if let Some(bid) = bs {
            let b = self.unit(bid).unwrap().clone();
            let plan = b.plan.unwrap_or(0.0) - 2.0;
            self.unit_mut(bid).unwrap().plan = Some(plan);
            if let Some(c) = self.carrier.and_then(|c| self.unit(c)).cloned()
                && (plan <= 0.0 || b.path.is_empty())
            {
                self.unit_mut(bid).unwrap().plan = Some(15.0);
                let a = atan2(b.p.z - c.p.z, b.p.x - c.p.x);
                let gx = c.p.x + cos(a) * 170.0;
                let gz = c.p.z + sin(a) * 170.0;
                let (wx, wz) = if nav.wet(gx, gz) { (gx, gz) } else { nav.nearest_water(gx, gz) };
                let path = nav.path(b.p.x, b.p.z, wx, wz);
                self.unit_mut(bid).unwrap().path = path.into_iter().map(|(a, b)| [a, b]).collect();
            }
        }
    }

    /// war.js `think(pl)`: the enemy commander's 2 s decision (defend, expand, fortify, raid, guard, supply, the
    /// battleship, the ships' courses). `pl`: the player.
    pub fn think(&mut self, pl: &crate::war::Player, d: &mut dyn Dice, nav: &mut dyn NavQueries, b: &mut dyn Builders) {
        let ec = self.enemy_carrier.filter(|&id| self.unit(id).is_some_and(|u| u.sinking.is_none()));
        let air: Vec<u64> =
            self.units.iter().filter(|u| u.side == 2 && !u.dims && !u.dead && !u.dying).map(|u| u.id).collect();
        let guns: Vec<u64> = air.iter().copied().filter(|&id| self.unit(id).unwrap().ty == "gunship").collect();
        let trans: Vec<u64> = air.iter().copied().filter(|&id| self.unit(id).unwrap().ty == "transport").collect();
        let cap = min(12.0, 3.0 + (self.time / 110.0).floor());
        let mine: Vec<usize> = (0..self.islands.len()).filter(|&i| self.islands[i].owner == 2).collect();
        let mine = self.objective_first(2, mine); // (sim5, R2: the objective defended first)
        // 1. defend: the player is poking at one of our islands or the carrier
        if pl.alive && !pl.in_cave {
            let mut pts: Vec<(f64, f64)> = mine.iter().map(|&i| (self.islands[i].x, self.islands[i].z)).collect();
            if let Some(e) = ec {
                pts.push(pxz(self.unit(e).unwrap()));
            }
            let det = pl.detect.unwrap_or(1.0);
            let near = pts.iter().any(|&(x, z)| hypot2(pl.pos.x - x, pl.pos.z - z) < 260.0 * det);
            let hunting = guns.iter().filter(|&&g| self.unit(g).unwrap().target == Target::Player).count();
            if near
                && (hunting as f64) < 2.0 + (self.time / 300.0).floor()
                && (guns.len() as f64) < cap
                && self.spendable(2) >= 12.0
                && self.allow(2, "gunship")
            {
                self.e.mat -= 12.0;
                let nl = self.nearest_launch(pl.pos.x, pl.pos.z);
                let id = self.spawn_gunship(2, Some(nl), Target::None, d, b);
                self.unit_mut(id).unwrap().target = Target::Player;
            }
        }
        // 2. expand: send transports at neutral (or undefended player) islands
        let tt = self.trans_t.unwrap_or(f64::NAN) - 2.0;
        self.trans_t = Some(tt);
        if trans.len() < 2
            && self.spendable(2) >= 25.0
            && tt <= 0.0
            && self.allow(2, "transport")
            && let Some(ii) = self.pick_expansion(None)
        {
            self.trans_t = Some(max(18.0, 40.0 - self.time / 30.0));
            self.e.mat -= 25.0;
            let [x, y, z] = self.launch_point(2);
            b.make_air(self, d, "transport", 2, x, y, z, Target::Island(ii));
        }
        // 3. fortify: guns on islands that have few
        for &ii in &mine {
            let i = &self.islands[ii];
            let building = i.structs.iter().filter(|s| s.kind == "aa" && s.building > 0.0).count();
            let want = if i.kind == "factory" || i.kind == "hq" { 3 } else { 2 };
            if self.spendable(2) >= 30.0 && self.allow(2, "aa") && self.alive_aa(ii, None) + building < want {
                if let Some(k) = b.build_aa(self, d, ii, 2) {
                    self.e.mat -= 30.0;
                    self.islands[ii].structs[k].building = 14.0 * self.tech_mod(2, "aa.build");
                }
                break;
            }
        }
        // 4. raid: every so often, a strike group at the player's weakest guarded island or the carrier
        self.raid_t -= 2.0;
        if self.raid_t <= 0.0 && self.spendable(2) >= 36.0 && (guns.len() as f64) < cap && self.allow(2, "gunship") {
            self.raid_t = max(50.0, 110.0 - self.time / 20.0);
            let ours: Vec<usize> = (0..self.islands.len())
                .filter(|&i| self.islands[i].owner == 1 && self.islands[i].kind != "hq")
                .collect();
            let mut tgt = Target::None;
            if !ours.is_empty() && d.random() < 0.65 {
                // ours.sort((a, b) => aliveAA(a) - aliveAA(b))[0]: a stable sort, so the first of the fewest
                let ii = *ours.iter().min_by_key(|&&i| self.alive_aa(i, None)).unwrap();
                let st = &self.islands[ii].structs;
                if let Some(k) =
                    st.iter().position(|s| s.kind == "aa" && !s.dead).or_else(|| st.iter().position(|s| !s.dead))
                {
                    tgt = Target::Struct(ii, k);
                }
            } else if let Some(c) = self.carrier
                && self.unit(c).is_some_and(|u| u.sinking.is_none())
            {
                tgt = Target::Unit(c);
            }
            if tgt != Target::None {
                let n = min(
                    min(2.0 + min(3.0, (self.time / 240.0).floor()), cap - guns.len() as f64),
                    (self.spendable(2) / 12.0).floor(),
                );
                self.e.mat -= 12.0 * n;
                let mut i = 0.0;
                while i < n {
                    self.spawn_gunship(2, None, tgt, d, b);
                    i += 1.0;
                }
                b.feed(&self.raid_call(tgt), "bad");
            }
        }
        // 5. a couple of guards over the carrier
        if let Some(e) = ec {
            let (ex, ez) = pxz(self.unit(e).unwrap());
            let guards = guns
                .iter()
                .filter(|&&g| {
                    let u = self.unit(g).unwrap();
                    u.target == Target::None && u.home.is_some_and(|h| hypot2(h[0] - ex, h[1] - ez) < 200.0)
                })
                .count();
            if guards < 2 && self.spendable(2) >= 12.0 && (guns.len() as f64) < cap && self.allow(2, "gunship") {
                self.e.mat -= 12.0;
                self.spawn_gunship(2, None, Target::None, d, b);
            }
        }
        // 6. supply: a freighter takes an island's stockpile to the KRAKEN (or IRONHOLD)
        let ft = self.freight_t.unwrap_or(f64::NAN) - 2.0;
        self.freight_t = Some(ft);
        if ft <= 0.0 && self.allow(2, "freighter") {
            self.freight_t = Some(16.0);
            // .sort((a, b) => b.stock - a.stock)[0]: the first of the largest stock
            let mut best: Option<usize> = None;
            for &ii in &mine {
                let i = &self.islands[ii];
                if i.stock >= 18.0
                    && !self.units.iter().any(|u| u.ty == "freighter" && u.from == Some(ii))
                    && best.is_none_or(|bb| i.stock > self.islands[bb].stock)
                {
                    best = Some(ii);
                }
            }
            if let Some(ii) = best {
                let (x, z) = nav.nearest_water(self.islands[ii].x, self.islands[ii].z);
                let yaw = rnd(d, 6.283, None);
                let f = b.make_ship(self, d, "freighter", 2, x, z, yaw);
                let stock = self.islands[ii].stock;
                let u = self.unit_mut(f).unwrap();
                u.cargo = Some(stock);
                u.from = Some(ii);
                u.repath = Some(0.0);
                self.islands[ii].stock = 0.0;
            }
        }
        // 7. the battleship
        if self.e.bship >= 100.0 && self.battleship.is_none() && self.allow(2, "battleship") {
            self.e.bship = 0.0;
            let ii = self.islands.iter().position(|i| i.name == "IRONHOLD").unwrap();
            let i = &self.islands[ii];
            let (yx, yz) = match i.yard {
                Some(k) => (i.structs[k].x, i.structs[k].z),
                None => (i.x, i.z),
            };
            let (wx, wz) = nav.nearest_water(yx + (0.0 - yx) * 0.2, yz + (0.0 - yz) * 0.2);
            let id = b.make_ship(self, d, "battleship", 2, wx, wz, atan2(-(0.0 - wx), -(0.0 - wz)));
            self.battleship = Some(id);
            b.feed("THE LEVIATHAN IS AT SEA  -  IT IS HUNTING THE ALBATROSS", "bad");
        }
        // the enemy carrier's course; the LEVIATHAN's hunt
        self.plan_enemy_ships(nav, 0.35, 160.0, 6.0, guns.len(), None);
    }
}
