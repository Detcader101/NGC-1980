//! SIM MODE: the RUNAWAY commander under a doctrine. A port of `game/js/sim/redai.js` `think()`: a line-for-line copy
//! of war.js think() with the doctrine's knobs where the game has fixed numbers (at 1 a knob is the game's number).
//! `R.think` itself (the dispatch: DEFAULT runs war.js's own think between the ground and air arms' plans; any other
//! doctrine runs this copy, then the arms throttled by the mix) needs the ground war's and the air war's `think`:
//! those are other modules (units/groundwar/groundwar.js, units/air/airwar.js).

use ngc_core::jsmath::{hypot2, max, min, round};
use ngc_world::sites::fleet_start;

use crate::dice::{Dice, rnd};
use crate::doctrine::Doctrine;
use crate::think::{Builders, NavQueries};
use crate::war::{Player, Target, War};

impl War {
    /// redai.js `think(pl)` with doctrine `d` (`log` lines are the caller's: the decisions are visible in the state).
    pub fn red_think(
        &mut self,
        d: &Doctrine,
        pl: &Player,
        dice: &mut dyn Dice,
        nav: &mut dyn NavQueries,
        b: &mut dyn Builders,
    ) {
        let (a, x, f, m) = (d.aggression, d.expansion, d.defence, d.mix);
        let ec = self.enemy_carrier.filter(|&id| self.unit(id).is_some_and(|u| u.sinking.is_none()));
        let air: Vec<u64> =
            self.units.iter().filter(|u| u.side == 2 && !u.dims && !u.dead && !u.dying).map(|u| u.id).collect();
        let guns: Vec<u64> = air.iter().copied().filter(|&id| self.unit(id).unwrap().ty == "gunship").collect();
        let trans: Vec<u64> = air.iter().copied().filter(|&id| self.unit(id).unwrap().ty == "transport").collect();
        let cap = min(round(12.0 * max(m.air, 0.5)), 3.0 + (self.time / 110.0).floor());
        let mine: Vec<usize> = (0..self.islands.len()).filter(|&i| self.islands[i].owner == 2).collect();
        let mine = self.objective_first(2, mine); // (sim5, R2: the objective defended first)
        let keep = d.reserve;
        // 1. defend
        if pl.alive && !pl.in_cave && self.allow(2, "gunship") {
            let mut pts: Vec<(f64, f64)> = mine.iter().map(|&i| (self.islands[i].x, self.islands[i].z)).collect();
            if let Some(e) = ec {
                let u = self.unit(e).unwrap();
                pts.push((u.p.x, u.p.z));
            }
            let det = pl.detect.unwrap_or(1.0);
            let near = pts.iter().any(|&(px, pz)| hypot2(pl.pos.x - px, pl.pos.z - pz) < 260.0 * det);
            let hunting = guns.iter().filter(|&&g| self.unit(g).unwrap().target == Target::Player).count();
            if near
                && (hunting as f64) < round((2.0 + (self.time / 300.0).floor()) * f)
                && (guns.len() as f64) < cap
                && self.spendable(2) >= 12.0
            {
                self.e.mat -= 12.0;
                let nl = self.nearest_launch(pl.pos.x, pl.pos.z);
                let id = self.spawn_gunship(2, Some(nl), Target::None, dice, b);
                self.unit_mut(id).unwrap().target = Target::Player;
            }
        }
        // 2. expand
        let tt = self.trans_t.unwrap_or(f64::NAN) - 2.0;
        self.trans_t = Some(tt);
        if self.allow(2, "transport")
            && (trans.len() as f64) < max(1.0, round(2.0 * x))
            && self.spendable(2) >= 25.0 + keep
            && tt <= 0.0
            && let Some(ii) = self.pick_expansion(None)
        {
            self.trans_t = Some(max(18.0, 40.0 - self.time / 30.0) / max(0.25, x));
            self.e.mat -= 25.0;
            let [px, py, pz] = self.launch_point(2);
            b.make_air(self, dice, "transport", 2, px, py, pz, Target::Island(ii));
        }
        // 3. fortify
        if self.allow(2, "aa") {
            for &ii in &mine {
                let i = &self.islands[ii];
                let building = i.structs.iter().filter(|s| s.kind == "aa" && s.building > 0.0).count();
                let want = round((if i.kind == "factory" || i.kind == "hq" { 3.0 } else { 2.0 }) * f);
                if self.spendable(2) >= 30.0 + keep * 0.5 && ((self.alive_aa(ii, None) + building) as f64) < want {
                    if let Some(k) = b.build_aa(self, dice, ii, 2) {
                        self.e.mat -= 30.0;
                        self.islands[ii].structs[k].building = 14.0 * self.tech_mod(2, "aa.build");
                    }
                    break;
                }
            }
        }
        // 4. raid
        self.raid_t -= 2.0;
        if self.allow(2, "gunship")
            && self.raid_t <= 0.0
            && self.spendable(2) >= 36.0 + keep
            && (guns.len() as f64) < cap
        {
            self.raid_t = max(50.0, 110.0 - self.time / 20.0) / max(0.25, a);
            let ours: Vec<usize> = (0..self.islands.len())
                .filter(|&i| self.islands[i].owner == 1 && self.islands[i].kind != "hq")
                .collect();
            let mut tgt = Target::None;
            if !ours.is_empty() && dice.random() < 0.65 {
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
                    min(
                        max(1.0, round((2.0 + min(3.0, (self.time / 240.0).floor())) * min(2.0, a * max(0.5, m.air)))),
                        cap - guns.len() as f64,
                    ),
                    ((self.spendable(2) - keep) / 12.0).floor(),
                );
                self.e.mat -= 12.0 * n;
                let mut i = 0.0;
                while i < n {
                    self.spawn_gunship(2, None, tgt, dice, b);
                    i += 1.0;
                }
                b.feed(&self.raid_call(tgt), "bad");
            }
        }
        // 5. guards over the carrier
        if self.allow(2, "gunship")
            && let Some(e) = ec
        {
            let (ex, ez) = {
                let u = self.unit(e).unwrap();
                (u.p.x, u.p.z)
            };
            let guards = guns
                .iter()
                .filter(|&&g| {
                    let u = self.unit(g).unwrap();
                    u.target == Target::None && u.home.is_some_and(|h| hypot2(h[0] - ex, h[1] - ez) < 200.0)
                })
                .count();
            if (guards as f64) < round(2.0 * f) && self.spendable(2) >= 12.0 && (guns.len() as f64) < cap {
                self.e.mat -= 12.0;
                self.spawn_gunship(2, None, Target::None, dice, b);
            }
        }
        // 6. supply
        let ft = self.freight_t.unwrap_or(f64::NAN) - 2.0;
        self.freight_t = Some(ft);
        if ft <= 0.0 && self.allow(2, "freighter") {
            self.freight_t = Some(16.0);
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
                let (px, pz) = nav.nearest_water(self.islands[ii].x, self.islands[ii].z);
                let yaw = rnd(dice, 6.283, None);
                let fid = b.make_ship(self, dice, "freighter", 2, px, pz, yaw);
                let stock = self.islands[ii].stock;
                let u = self.unit_mut(fid).unwrap();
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
            let id =
                b.make_ship(self, dice, "battleship", 2, wx, wz, ngc_core::jsmath::atan2(-(0.0 - wx), -(0.0 - wz)));
            self.battleship = Some(id);
            b.feed("THE LEVIATHAN IS AT SEA  -  IT IS HUNTING THE ALBATROSS", "bad");
        }
        // the ships' courses (fleetStart(2) when hurt: open water by IRON BAY)
        let fs = fleet_start(2);
        self.plan_enemy_ships(
            nav,
            1.0 - d.risk,
            160.0 / max(0.25, a),
            6.0 / max(0.25, a),
            guns.len(),
            Some([fs[0], fs[1]]),
        );
    }
}
