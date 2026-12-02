//! The ground war on the war (war.js's `W` as `createGroundWar({ W, ... })` reads it): [`OnWar`] is [`GwWar`] over
//! the port's own [`War`] and the program's [`UpdateHooks`] (the feed, the sea lanes, the rotary module's transports
//! and LZ choice, the player's hurt), and [`gw_call`] runs one of the ground war's entry points inside `W.update`
//! (`GW.update`, `GW.think`, `GW.segHit`, `GW.landing`, ...) with the squad proxies' records in `W.units` kept in step
//! with the ground war's [`Proxy`] (the JS's proxy is one object in both lists).
//!
//! The war's islands are groundsim's (`I.id` is the island's index); a structure is named to the squad AIs by its
//! place ([`struct_token`]: the JS names the object).

use std::cell::RefCell;

use ngc_core::dice::Dice;
use ngc_core::three::Vector3;

use super::groundwar::{GroundWar, GwCarrier, GwIsland, GwPad, GwPlayer, GwStruct, GwTransport, GwUnit, GwWar, Lz};
use crate::tick::HitT;
use crate::update::UpdateHooks;
use crate::war::{Player, Target, Unit, War};

/// A structure's token for the ground war (`idOf(s)`: the squad AIs' name for it): 2^48 + island * 65536 + index.
pub fn struct_token(isle: usize, k: usize) -> u64 {
    (1u64 << 48) + isle as u64 * 65536 + k as u64
}

fn island_of(k: usize, i: &crate::war::Island) -> GwIsland {
    GwIsland {
        id: k as u64,
        name: i.name.clone(),
        kind: i.kind.clone(),
        owner: i.owner,
        cave: i.cave,
        x: i.x,
        z: i.z,
        r: i.r,
        pad: GwPad { x: i.pad.x, z: i.pad.z, h: i.pad.h, r: i.pad.r },
        structs: i
            .structs
            .iter()
            .enumerate()
            .map(|(j, s)| GwStruct {
                token: struct_token(k, j),
                kind: s.kind.clone(),
                side: s.side,
                x: s.x,
                y: s.y,
                z: s.z,
                dead: s.dead,
                // (`!!s.building`)
                building: s.building != 0.0 && !s.building.is_nan(),
            })
            .collect(),
    }
}

fn v3(p: Vector3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

/// [`GwWar`] over the war and the program's hooks.
pub struct OnWar<'a, 'b> {
    pub w: &'a mut War,
    pub h: &'a mut dyn UpdateHooks,
    /// the one die source of the step (the ground war's own draws and the war's, e.g. a structure's rubble)
    pub d: &'a RefCell<&'b mut dyn Dice>,
    pub pl: &'a Player,
    islands: Vec<GwIsland>,
}
impl<'a, 'b> OnWar<'a, 'b> {
    pub fn new(w: &'a mut War, h: &'a mut dyn UpdateHooks, d: &'a RefCell<&'b mut dyn Dice>, pl: &'a Player) -> Self {
        let islands = w.islands.iter().enumerate().map(|(k, i)| island_of(k, i)).collect();
        OnWar { w, h, d, pl, islands }
    }
    /// The islands as the war now has them (after a call that may have knocked a structure out).
    fn refresh(&mut self) {
        self.islands = self.w.islands.iter().enumerate().map(|(k, i)| island_of(k, i)).collect();
    }
}

impl GwWar for OnWar<'_, '_> {
    fn time(&self) -> f64 {
        self.w.time
    }
    fn islands(&self) -> &[GwIsland] {
        &self.islands
    }
    fn units(&self) -> Vec<GwUnit> {
        self.w
            .units
            .iter()
            .map(|u| GwUnit {
                token: u.id,
                side: u.side,
                ground: u.ground,
                dims: u.dims,
                p: v3(u.p),
                v: v3(u.v),
                dead: u.dead,
                dying: u.dying,
                r: if u.r.is_nan() { None } else { Some(u.r) },
            })
            .collect()
    }
    fn player(&self) -> GwPlayer {
        let p = self.pl;
        GwPlayer {
            alive: p.alive,
            in_cave: p.in_cave,
            pos: v3(p.pos),
            vel: v3(p.vel),
            landed: p.landed,
            kind: p.kind.clone(),
            // (`P.craft === 'heli'`: main.js's; the war's player view has its kind only)
            heli: p.kind == "heli",
            detect: p.detect,
            hit_r: p.hit_r,
        }
    }
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.h.terrain_h(x, z)
    }
    fn ground_y(&mut self, x: f64, z: f64) -> f64 {
        let t = self.h.terrain_h(x, z);
        let dk = self.h.deck_y(self.w, x, z, 0);
        ngc_core::jsmath::max(ngc_core::jsmath::max(t, 0.0), dk)
    }
    fn enemy_mat(&self) -> f64 {
        self.w.e.mat
    }
    fn set_enemy_mat(&mut self, v: f64) {
        self.w.e.mat = v;
    }
    fn spendable(&mut self, side: u8) -> Option<f64> {
        Some(self.w.spendable(side))
    }
    fn allow(&mut self, side: u8, kind: &str) -> bool {
        self.w.allow(side, kind)
    }
    fn alive_aa(&mut self, isle: usize) -> f64 {
        self.w.alive_aa(isle, None) as f64
    }
    fn enemy_carrier(&self) -> Option<GwCarrier> {
        let u = self.w.enemy_carrier.and_then(|id| self.w.unit(id))?;
        Some(GwCarrier {
            p: v3(u.p),
            yaw: u.yaw,
            afloat: u.sinking.is_none(),
            sky_up: u.sky.as_ref().is_some_and(|s| s.up),
        })
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> [f64; 2] {
        let (a, b) = self.h.nearest_water(x, z);
        [a, b]
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<[f64; 2]> {
        self.h.path(x0, z0, x1, z1).into_iter().map(|(a, b)| [a, b]).collect()
    }
    fn damage_struct(&mut self, isle: usize, k: usize, dmg: f64) {
        let mut d = self.d.borrow_mut();
        self.w.cause = Some("ground"); // (sim5, the kill table)
        self.w.damage(HitT::Struct(isle, k), dmg, 2, &mut *self.h, &mut **d);
        self.w.cause = None;
        drop(d);
        self.refresh();
    }
    fn damage_unit(&mut self, token: u64, dmg: f64) {
        let mut d = self.d.borrow_mut();
        self.w.cause = Some("ground"); // (sim5, the kill table)
        self.w.damage(HitT::Unit(token), dmg, 2, &mut *self.h, &mut **d);
        self.w.cause = None;
        drop(d);
        self.refresh();
    }
    fn hurt_player(&mut self, a: f64, why: &str, at: [f64; 3], dir: [f64; 3], kind: &str) {
        self.h.hurt_player(
            a,
            why,
            Some(Vector3::new(at[0], at[1], at[2])),
            Some(Vector3::new(dir[0], dir[1], dir[2])),
            Some(kind),
        );
    }
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, no_ground: bool) {
        let mut d = self.d.borrow_mut();
        self.w.cause = Some("ground"); // (sim5, the kill table)
        self.w.blast(x, y, z, r, dmg, side, no_ground, self.pl, &mut *self.h, &mut **d);
        self.w.cause = None;
        drop(d);
        self.refresh();
    }
    fn feed(&mut self, text: String, kind: &'static str) {
        self.h.feed(&text, kind);
    }
    fn add_score(&mut self, n: f64) {
        self.h.add_score(n);
    }
    fn has_rotary(&self) -> bool {
        self.h.has_rotary()
    }
    fn transports(&mut self) -> Vec<GwTransport> {
        self.h.transports(self.w)
    }
    fn set_hot_checked(&mut self, token: u64, n: usize) {
        self.h.set_hot_checked(token, n);
    }
    fn set_lz(&mut self, token: u64, lz: Lz) {
        self.h.set_lz(token, lz);
    }
    fn choose_lz(&mut self, pad: [f64; 3], isle: usize, kind: &str, offs: &[f64]) -> Option<Lz> {
        self.h.choose_lz(self.w, pad, isle, kind, offs)
    }
    fn medic(&self) -> f64 {
        self.w.tech_mod(1, "medic")
    }
    fn carrier(&self) -> Option<([f64; 3], bool)> {
        let u = self.w.carrier.and_then(|id| self.w.unit(id))?;
        Some((v3(u.p), u.sinking.is_some()))
    }
    fn fate(&self, token: u64) -> (bool, bool) {
        // (the JS reads the transport's own object: after the war dropped it too)
        let u = self.w.unit_or_ghost(token).or_else(|| self.w.gone.iter().rev().find(|u| u.id == token));
        match u {
            Some(u) => (u.stowed, u.dying || (u.dead && !u.stowed)),
            None => (false, false),
        }
    }
    fn add_proxy(&mut self, side: u8, isle: usize) -> Option<u64> {
        let id = self.h.proxy_id(self.w);
        if self.w.unit(id).is_none() {
            self.w.units.push(Unit {
                id,
                ty: "squad".into(),
                side,
                target: Target::Island(isle),
                hp: 1.0,
                hp_max: 1.0,
                r: 7.0,
                yaw: 0.0,
                ext: true,
                no_hit: true,
                ground: true,
                ..Default::default()
            });
        }
        Some(id)
    }
}

/// The proxies' records in `W.units` before a call into the ground war: what the war did to them (`P.dead = true`
/// from capture: captured).
pub fn proxies_in(gw: &mut GroundWar, w: &War) {
    for p in gw.proxies.iter_mut() {
        if let Some(u) = w.unit(p.id) {
            // (the war's damage on the record: the JS's proxy is that object)
            p.hp = u.hp;
            p.hp_max = u.hp_max;
            if u.captured {
                p.captured = true;
            }
        }
    }
}
/// ... and after it: each proxy's record as the ground war left it; a proxy the ground war dropped (wiped out) is
/// dead for the war (`P.dead` reads `P.wiped`).
fn proxies_out(gw: &GroundWar, w: &mut War, before: &[u64]) {
    for p in &gw.proxies {
        if let Some(u) = w.unit_mut(p.id) {
            u.p = Vector3::new(p.p[0], p.p[1], p.p[2]);
            u.hp = p.hp;
            u.hp_max = p.hp_max;
            u.r = p.r;
            u.target = Target::Island(p.target);
            u.landed = p.landed;
            u.cap_time = Some(p.cap_time);
            u.dead = p.wiped;
            u.captured = p.captured;
        }
    }
    for id in before {
        if !gw.proxies.iter().any(|p| p.id == *id)
            && let Some(u) = w.unit_mut(*id)
        {
            u.dead = true;
        }
    }
}

/// One call into the ground war from inside `W.update`, on the war (`f` gets the ground war, the war as [`GwWar`] and
/// the step's dice), with the squad proxies' records kept in step.
pub fn gw_call<R>(
    gw: &mut GroundWar,
    w: &mut War,
    pl: &Player,
    h: &mut dyn UpdateHooks,
    d: &mut dyn Dice,
    f: impl FnOnce(&mut GroundWar, &mut OnWar<'_, '_>, &mut dyn Dice) -> R,
) -> R {
    proxies_in(gw, w);
    let before: Vec<u64> = gw.proxies.iter().map(|p| p.id).collect();
    let dc: RefCell<&mut dyn Dice> = RefCell::new(d);
    let r = {
        let mut ow = OnWar::new(&mut *w, h, &dc, pl);
        let mut dd = DiceOf(&dc);
        f(gw, &mut ow, &mut dd)
    };
    proxies_out(gw, w, &before);
    r
}

/// The step's dice for the ground war while the war may draw from them too.
struct DiceOf<'a, 'b>(&'a RefCell<&'b mut dyn Dice>);
impl Dice for DiceOf<'_, '_> {
    fn random(&mut self) -> f64 {
        self.0.borrow_mut().random()
    }
}
