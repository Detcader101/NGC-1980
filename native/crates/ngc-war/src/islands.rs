//! The war's islands (game/js/war.js): `W.reset` with `buildIslands` (`addStruct`, `buildAA`, `addSam`,
//! `coastPoint`), `W.setOwner` and `killStruct`. Every gun and SA-2 battery is a unit of the ported air defence
//! ([`crate::defence::brain`]), seated and given its dice as `defence.attach` gives them.
//!
//! The structures' models (`buildStructure`: the world's faction structures, sized per site by a module-level
//! counter, and the shipyard), the ships (`makeShip`: the naval domain) and the other domains' resets are the
//! [`IslandHooks`]; the effects (the capture burst, the rubble) are the renderer's, their dice are
//! drawn here.

use ngc_core::jsmath::{atan2, cos, hypot2, max, sin};
use ngc_core::three::{Euler, Quaternion, Vector3};

use crate::defence::brain::{DefUnit, Defence, DefenceEnv, FoeKey, Hit, PlayerView};
use crate::defence::cm::FxEnv;
use crate::dice::{Dice, rnd, rnd2};
use crate::war::{Structure, War};

/// What the islands ask the rest of the game.
pub trait IslandHooks {
    /// `terrainH(x, z)` (the zone's, raw: under 0 is sea).
    fn terrain_h(&self, x: f64, z: f64) -> f64;
    /// `buildStructure(kind, side)`: the model's `userData.r`, `userData.h` and whether it shows its own ruin
    /// (`setState`).
    fn build_structure(&mut self, w: &War, d: &mut dyn Dice, kind: &str, side: u8) -> (f64, f64, bool);
    /// `structAngle(I)` (world/net.js): where the island's HQ and production stand round the pad.
    fn struct_angle(&self, isl: usize) -> f64;
    /// `ctx.onOwner(I, was)`.
    fn on_owner(&mut self, w: &War, isl: usize, was: u8);
    /// `feed(text, kind)`, `ctx.addScore(n)`, `ctx.onEnd(result, why)`.
    fn feed(&mut self, _text: &str, _kind: &str) {}
    fn add_score(&mut self, _n: f64) {}
    fn on_end(&mut self, _result: &str, _why: &str) {}
    /// Another domain's part of W.reset (`'nfx.sweep(W.units)'`, `'ROT.reset()'`, `'defence.reset()'`, `'GW.reset()'`,
    /// `'W.tech[1].reset()'`, `'W.tech[2].reset()'`, `'W.air.reset()'`, `'W.deck.reset()'`): the defence's and the
    /// trees' are done here before the hook is told.
    fn reset_domain(&mut self, w: &mut War, d: &mut dyn Dice, which: &str);
    /// `makeShip(type, side, x, z, yaw)` (the naval domain's): the new ship's id.
    #[allow(clippy::too_many_arguments)]
    fn make_ship(&mut self, w: &mut War, d: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64;
}

/// The defence's host while a unit is attached: the ground and the tech gate (nothing else is asked).
struct AttachEnv<'a> {
    h: &'a dyn IslandHooks,
    allow_lance: [bool; 3],
}
impl DefenceEnv for AttachEnv<'_> {
    fn time(&self) -> f64 {
        unreachable!()
    }
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.h.terrain_h(x, z)
    }
    fn player(&self) -> Option<PlayerView> {
        None
    }
    fn shoot(&mut self, _: &str, _: u8, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64) {
        unreachable!()
    }
    fn damage(&mut self, _: Hit, _: f64, _: u8) {
        unreachable!()
    }
    fn hurt_player(&mut self, _: f64, _: &str) {
        unreachable!()
    }
    fn has_hit_test(&self) -> bool {
        false
    }
    fn hit_test(&mut self, _: f64, _: f64, _: f64, _: u8, _: f64) -> Option<Hit> {
        None
    }
    fn fx(&self) -> Option<FxEnv> {
        None
    }
    fn allow(&self, side: u8, key: &str) -> Option<bool> {
        debug_assert_eq!(key, "lance");
        Some(self.allow_lance[side as usize])
    }
    fn track(&self, _: FoeKey) -> Option<(Vector3, Vector3)> {
        None
    }
    fn down(&self, _: FoeKey) -> Option<bool> {
        None
    }
}

/// `{ hq: 30, factory: 26, fuel: 22, radar: 16, shipyard: 40, aa: 7 }[kind]`.
fn struct_hp(kind: &str) -> f64 {
    match kind {
        "hq" => 30.0,
        "factory" => 26.0,
        "fuel" => 22.0,
        "radar" => 16.0,
        "shipyard" => 40.0,
        "aa" => 7.0,
        _ => f64::NAN,
    }
}

impl War {
    /// The defence unit of a structure.
    pub fn def_unit(&mut self, isl: usize, k: usize) -> Option<&mut DefUnit> {
        let id = self.islands[isl].structs[k].def?;
        self.defence.unit_mut(id)
    }

    /// `addStruct(I, kind, x, z, side = I.owner, yaw = rnd(6.283), type)`: a building, or a gun / battery with its
    /// defence unit. `seeding`: the starting garrisons (`buildIslands`). Returns its index in `I.structs`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_struct(
        &mut self,
        isl: usize,
        kind: &str,
        x: f64,
        z: f64,
        side: u8,
        yaw: Option<f64>,
        ty: Option<&str>,
        seeding: bool,
        h: &mut dyn IslandHooks,
        d: &mut dyn Dice,
    ) -> usize {
        let yaw = match yaw {
            Some(y) => y,
            None => rnd(d, 6.283, None),
        };
        // the model: a defence unit for this side and island, or the world's structure
        let (model, rh) = if kind == "aa" {
            let t = match ty {
                Some(t) => crate::defence::tune::def(t).key,
                None => self.pick_def(side, isl, seeding),
            };
            (Some(t), (0.0, 0.0, t == "sa2"))
        } else {
            (None, h.build_structure(self, d, kind, side))
        };
        let y = max(h.terrain_h(x, z), 0.0);
        let hp = struct_hp(kind);
        let mut s = Structure {
            kind: kind.into(),
            side,
            x,
            y,
            z,
            hp,
            max: hp,
            dead: false,
            r: if kind == "aa" { 2.8 } else { rh.0 },
            h: if kind == "aa" { 2.0 } else { rh.1 * 0.5 },
            cd: rnd2(d, 1.0, 3.0),
            rebuild: 0.0,
            yaw: if kind == "aa" { 0.0 } else { yaw },
            set_state: rh.2,
            // (WORLD: a faction structure's own look; built in the side's style, grown)
            look: if kind != "aa" && rh.2 { Some(crate::war::Look::new(side)) } else { None },
            ..Default::default()
        };
        // (ud.attach: the faction structures smoke and scorch through fx; the factory's chimneys: the renderer's)
        if kind == "aa" {
            let t = model.unwrap();
            if let Some(ty) = ty {
                s.sam = Some(ty.into());
                s.yaw = yaw;
                s.set_state = true;
            } else {
                s.set_state = false;
            }
            self.next_def += 1;
            let id = self.next_def;
            let mut u = DefUnit::new(id, t, side);
            let q = Quaternion::from_euler(Euler::xyz(0.0, s.yaw, 0.0));
            u.set_root(Vector3::new(x, y, z), q);
            let env = AttachEnv { h, allow_lance: [true, self.allow(1, "lance"), self.allow(2, "lance")] };
            let pad = self.islands[isl].pad;
            let (hp, r, hh) = self.defence.attach(&env, u, false, true, (x, z), Some((pad.x, pad.z)), d);
            s.hp = hp;
            s.max = hp;
            s.r = r;
            s.h = hh;
            s.def = Some(id);
        }
        self.islands[isl].structs.push(s);
        self.islands[isl].structs.len() - 1
    }

    /// `defence.model(side, I, initial)` -> `pick(side, I, initial)`: which unit goes there.
    fn pick_def(&self, side: u8, isl: usize, initial: bool) -> &'static str {
        let i = &self.islands[isl];
        let structs: Vec<(String, bool, bool)> = i
            .structs
            .iter()
            .map(|s| {
                let lance = s.def.and_then(|id| self.defence.unit(id)).is_some_and(|u| u.ty == "lance");
                (s.kind.clone(), s.dead, lance)
            })
            .collect();
        let env = AllowOnly([true, self.allow(1, "lance"), self.allow(2, "lance")]);
        Defence::pick(&env, side, Some((&i.name, &i.kind, &structs)), initial)
    }

    /// `aaSlots(I)`: the four gun slots round the pad.
    pub fn aa_slots(&self, isl: usize) -> [(f64, f64); 4] {
        let i = &self.islands[isl];
        let p = i.pad;
        let r = if i.cave { 15.0 } else { 22.0 };
        let pi = std::f64::consts::PI;
        std::array::from_fn(|k| {
            let a = k as f64 * pi / 2.0 + pi / 4.0;
            (p.x + cos(a) * r, p.z + sin(a) * r)
        })
    }
    /// `freeSlot(I)`: the first slot no standing gun holds.
    pub fn free_slot(&self, isl: usize) -> Option<(f64, f64)> {
        let i = &self.islands[isl];
        self.aa_slots(isl)
            .into_iter()
            .find(|&(x, z)| !i.structs.iter().any(|s| s.kind == "aa" && !s.dead && hypot2(s.x - x, s.z - z) < 3.0))
    }

    /// `buildAA(I, side)`: a gun on a free slot (going up: `building` 4), armoured by the tech tree unless seeding.
    pub fn build_aa_on(
        &mut self,
        isl: usize,
        side: u8,
        seeding: bool,
        h: &mut dyn IslandHooks,
        d: &mut dyn Dice,
    ) -> Option<usize> {
        let (x, z) = self.free_slot(isl)?;
        let k = self.add_struct(isl, "aa", x, z, side, None, None, seeding, h, d);
        self.islands[isl].structs[k].building = 4.0;
        let hm = if seeding { 1.0 } else { self.tech_mod(side, "aa.hp") };
        if hm != 1.0 {
            let s = &mut self.islands[isl].structs[k];
            s.hp *= hm;
            s.max *= hm;
        }
        Some(k)
    }

    /// `addSam(I)`: the RUNAWAY's SA-2 battery on the flattest land 45-130 m from the pad whose 34 m ring is dry, away
    /// from the island's buildings (an old wreck is cleared for it).
    pub fn add_sam(&mut self, isl: usize, h: &mut dyn IslandHooks, d: &mut dyn Dice) -> Option<usize> {
        if self.islands[isl].structs.iter().any(|s| s.sam.is_some() && !s.dead) {
            return None;
        }
        // the old wreck is cleared (its mesh leaves the scene: the defence lets its unit go at the next tick)
        let mut k = 0;
        while k < self.islands[isl].structs.len() {
            let s = &self.islands[isl].structs[k];
            if s.sam.is_some() && s.dead {
                if let Some(id) = s.def
                    && let Some(u) = self.defence.unit_mut(id)
                {
                    u.attached = false;
                }
                self.islands[isl].structs.remove(k);
                if let Some(y) = self.islands[isl].yard
                    && y > k
                {
                    self.islands[isl].yard = Some(y - 1);
                }
            } else {
                k += 1;
            }
        }
        let p = self.islands[isl].pad;
        let mut best: Option<(f64, f64)> = None;
        let mut bs = -1e9;
        for k in 0..24 {
            for r in [45.0, 60.0, 80.0, 100.0, 130.0] {
                let a = k as f64 / 24.0 * 6.283;
                let x = p.x + cos(a) * r;
                let z = p.z + sin(a) * r;
                let h0 = h.terrain_h(x, z);
                if h0 < 1.5 {
                    continue;
                }
                let (mut dry, mut slope) = (0.0, 0.0);
                for j in 0..12 {
                    let b = j as f64 / 12.0 * 6.283;
                    let hh = h.terrain_h(x + cos(b) * 32.0, z + sin(b) * 32.0);
                    if hh > 0.6 {
                        dry += 1.0;
                    }
                    slope += (hh - h0).abs();
                }
                let mut near = 0.0;
                for o in &self.islands[isl].structs {
                    if !o.dead && hypot2(o.x - x, o.z - z) < 40.0 {
                        near += 1.0;
                    }
                }
                let sc = dry * 10.0 - slope - near * 60.0 - r * 0.05;
                if dry >= 10.0 && sc > bs {
                    bs = sc;
                    best = Some((x, z));
                }
            }
        }
        let (bx, bz) = best?;
        let k = self.add_struct(isl, "aa", bx, bz, 2, Some(atan2(bx - p.x, bz - p.z)), Some("sa2"), false, h, d);
        self.islands[isl].structs[k].building = 0.0;
        Some(k)
    }

    /// `coastPoint(I, toward)`: a spot on the island's shore facing `toward`, and the bearing.
    pub fn coast_point(&self, isl: usize, toward: (f64, f64), h: &dyn IslandHooks) -> (f64, f64, f64) {
        let i = &self.islands[isl];
        let a = atan2(toward.1 - i.z, toward.0 - i.x);
        let mut r = 20.0;
        while r < i.r + 60.0 {
            let x = i.x + cos(a) * r;
            let z = i.z + sin(a) * r;
            if h.terrain_h(x, z) < 2.5 {
                return (x - cos(a) * 10.0, z - sin(a) * 10.0, a);
            }
            r += 2.0;
        }
        (i.x + cos(a) * i.r * 0.7, i.z + sin(a) * i.r * 0.7, a)
    }

    /// `buildIslands()`: every island's HQ and production, its starting guns, the RUNAWAY's batteries.
    pub fn build_islands(&mut self, h: &mut dyn IslandHooks, d: &mut dyn Dice) {
        let pi = std::f64::consts::PI;
        for ii in 0..self.islands.len() {
            {
                let i = &mut self.islands[ii];
                i.structs.clear();
                i.cap = None;
                i.owner = i.owner0; // (`I.owner0 ?? I.owner`: always set)
                i.seen = if i.owner == 1 { 1.0 } else { -1.0 };
                i.last_hit = -99.0;
            }
            let (p, owner, cave, kind, name) = {
                let i = &self.islands[ii];
                (i.pad, i.owner, i.cave, i.kind.clone(), i.name.clone())
            };
            if cave {
                // cave islands: HQ (+ a derrick on fortresses) beside the pad
                self.add_struct(ii, "hq", p.x - 17.0, p.z + 9.0, owner, Some(atan2(17.0, -9.0)), None, true, h, d);
                if kind == "fortress" {
                    self.add_struct(
                        ii,
                        "fuel",
                        p.x + 19.0,
                        p.z + 6.0,
                        owner,
                        Some(atan2(-19.0, -6.0)),
                        None,
                        true,
                        h,
                        d,
                    );
                }
                if name == "IRONHOLD" {
                    let (x, z, a) = self.coast_point(ii, (0.0, 0.0), h);
                    let k = self.add_struct(ii, "shipyard", x, z, 2, Some(-a + pi / 2.0), None, true, h, d);
                    self.islands[ii].yard = Some(k);
                }
            } else {
                let a0 = h.struct_angle(ii);
                self.add_struct(
                    ii,
                    "hq",
                    p.x + cos(a0) * 17.0,
                    p.z + sin(a0) * 17.0,
                    owner,
                    Some(atan2(-cos(a0), -sin(a0))),
                    None,
                    true,
                    h,
                    d,
                );
                self.add_struct(
                    ii,
                    &kind,
                    p.x + cos(a0 + pi) * 18.0,
                    p.z + sin(a0 + pi) * 18.0,
                    owner,
                    Some(atan2(cos(a0), sin(a0))),
                    None,
                    true,
                    h,
                    d,
                );
            }
            let guns = if owner == 0 {
                0
            } else if name == "IRONHOLD" {
                4
            } else if kind == "hq" || owner == 2 {
                2
            } else {
                1
            };
            for _ in 0..guns {
                if let Some(k) = self.build_aa_on(ii, owner, true, h, d) {
                    self.islands[ii].structs[k].building = 0.0;
                }
            }
            if owner == 2 && (name == "IRONHOLD" || kind == "radar") {
                self.add_sam(ii, h, d);
            }
        }
    }

    /// `end(result, why)`.
    pub fn end(&mut self, result: &str, why: &str, h: &mut dyn IslandHooks) {
        if self.over.is_none() {
            self.over = Some((result.into(), why.into()));
            h.on_end(result, why);
        }
    }

    /// `W.setOwner(I, side, how)`: the island changes hands; its guns of the other side are knocked out, the
    /// buildings change colours; the RUNAWAY's transports bring a gun (an SA-2 battery to a radar island).
    pub fn set_owner(&mut self, isl: usize, side: u8, how: &str, h: &mut dyn IslandHooks, d: &mut dyn Dice) {
        let was = self.islands[isl].owner;
        if was == side {
            return;
        }
        self.islands[isl].owner = side;
        self.islands[isl].cap = None;
        // a burst of the new owner's colour over the pad (the renderer's particles: their dice)
        for _ in 0..70 {
            let _a = rnd(d, 6.283, None);
            let _sp = rnd2(d, 4.0, 16.0);
            rnd2(d, 8.0, 26.0);
            rnd2(d, 1.0, 2.2);
            rnd2(d, 0.5, 1.1);
        }
        for k in 0..self.islands[isl].structs.len() {
            let s = &self.islands[isl].structs[k];
            if s.kind == "aa" {
                if !s.dead && s.side != side {
                    self.kill_struct(isl, k, true, h, d);
                }
                continue;
            }
            let s = &mut self.islands[isl].structs[k];
            s.side = side; // recolor(s): the colours are the renderer's; the look changes style (setSide)
            if let Some(l) = s.look.as_mut() {
                l.set_side(side);
            }
        }
        let i = &self.islands[isl];
        let who = if side == 1 { "WE HAVE TAKEN" } else { "ENEMY HAS TAKEN" };
        let line = format!("{who} {}{}", i.name, if how.is_empty() { String::new() } else { format!("  ({how})") });
        h.feed(&line, if side == 1 { "good" } else { "bad" });
        if side == 1 {
            h.add_score(if i.cave { 3000.0 } else { 1000.0 });
        }
        let (kind, name) = (i.kind.clone(), i.name.clone());
        if side == 2
            && kind != "radar"
            && let Some(k) = self.build_aa_on(isl, 2, false, h, d)
        {
            self.islands[isl].structs[k].building = 0.0;
        }
        if side == 2 && kind == "radar" {
            self.add_sam(isl, h, d);
        }
        h.on_owner(self, isl, was);
        if name == "IRONHOLD" && side == 1 {
            self.end("win", "IRONHOLD CAPTURED", h);
        }
    }

    /// `killStruct(s, quiet)`: knocked out (a building's ruin or rubble; the engineers' rebuild clock; the shipyard
    /// sets the LEVIATHAN back).
    pub fn kill_struct(&mut self, isl: usize, k: usize, quiet: bool, h: &mut dyn IslandHooks, d: &mut dyn Dice) {
        if self.islands[isl].structs[k].dead {
            return;
        }
        {
            let s = &mut self.islands[isl].structs[k];
            s.dead = true;
            s.hp = 0.0;
        }
        if let Some(u) = self.def_unit(isl, k) {
            u.dead = true;
        }
        // (the explosion, the fire, the boom: the renderer's and the program's)
        self.fx.push(crate::war::WarFx::Destroyed { target: crate::tick::HitT::Struct(isl, k) });
        if let Some(l) = self.islands[isl].structs[k].look.as_mut() {
            l.set_state(true); // the structure shows its own ruin
        }
        let s = &self.islands[isl].structs[k];
        if s.set_state {
            if s.sam.is_some()
                && let Some(u) = self.def_unit(isl, k)
            {
                crate::defence::sa2::set_state(u, true);
            }
        } else {
            // buildRubble(s.r * 0.9): nine blocks, sized, placed and turned by the dice
            for _ in 0..9 {
                for _ in 0..7 {
                    d.random();
                }
            }
            self.islands[isl].structs[k].rubble = true;
        }
        let s = &self.islands[isl].structs[k];
        let (kind, side, sam) = (s.kind.clone(), s.side, s.sam.is_some());
        if kind != "aa" {
            self.islands[isl].structs[k].rebuild = 60.0 * self.tech_mod(side, "rebuild");
        }
        if kind == "shipyard" {
            self.e.bship = max(0.0, self.e.bship - 30.0);
            h.feed("SHIPYARD DESTROYED  -  LEVIATHAN SET BACK", "good");
        }
        let name = self.islands[isl].name.clone();
        let what = |ours: bool| {
            if kind == "aa" {
                if sam && !ours { "SA-2 BATTERY".to_string() } else { "AA GUN".to_string() }
            } else {
                kind.to_uppercase()
            }
        };
        if !quiet && side == 2 {
            h.add_score(if kind == "aa" { if sam { 800.0 } else { 250.0 } } else { 600.0 });
            h.feed(&format!("{name}: {} DESTROYED", what(false)), "good");
        }
        if !quiet && side == 1 {
            h.feed(&format!("{name}: OUR {} DESTROYED", what(true)), "bad");
        }
    }

    /// `W.reset()`: a new war: every unit and round gone, the islands rebuilt, the stores and timers back, both
    /// carriers at their starts (`h.make_ship`), the trees reset.
    pub fn reset(&mut self, h: &mut dyn IslandHooks, d: &mut dyn Dice) {
        self.units.clear();
        h.reset_domain(self, d, "nfx.sweep(W.units)");
        h.reset_domain(self, d, "ROT.reset()");
        self.proj.clear();
        self.defence.reset();
        h.reset_domain(self, d, "defence.reset()");
        h.reset_domain(self, d, "GW.reset()");
        for i in &mut self.islands {
            i.owner = i.owner0;
            i.lost_t = Some(-1e9);
            i.stock = 0.0;
        }
        self.build_islands(h, d);
        self.research_hold = [0.0; 3];
        self.e.fuel = 200.0;
        self.e.mat = 50.0;
        self.e.bship = 0.0;
        self.time = 0.0;
        self.over = None;
        self.raid_t = 150.0;
        self.think_t = 3.0;
        self.trans_t = Some(20.0);
        self.freight_t = Some(30.0);
        self.battleship = None;
        for s in [1usize, 2] {
            if let Some(t) = self.tech[s].as_mut() {
                t.reset(None);
            }
            h.reset_domain(self, d, if s == 1 { "W.tech[1].reset()" } else { "W.tech[2].reset()" });
        }
        let [cx, cz, cy] = self.carrier_start;
        let c = h.make_ship(self, d, "carrier", 1, cx, cz, cy);
        self.carrier = Some(c);
        let [ex, ez, ey] = self.enemy_start;
        let e = h.make_ship(self, d, "carrier", 2, ex, ez, ey);
        self.enemy_carrier = Some(e);
        for ii in 0..self.islands.len() {
            let o = self.islands[ii].owner;
            h.on_owner(self, ii, o);
        }
        h.reset_domain(self, d, "W.air.reset()");
        h.reset_domain(self, d, "W.deck.reset()");
    }
}

/// A defence host that only answers the tech gate (`pick`).
struct AllowOnly([bool; 3]);
impl DefenceEnv for AllowOnly {
    fn time(&self) -> f64 {
        unreachable!()
    }
    fn terrain_h(&self, _: f64, _: f64) -> f64 {
        unreachable!()
    }
    fn player(&self) -> Option<PlayerView> {
        None
    }
    fn shoot(&mut self, _: &str, _: u8, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64) {}
    fn damage(&mut self, _: Hit, _: f64, _: u8) {}
    fn hurt_player(&mut self, _: f64, _: &str) {}
    fn has_hit_test(&self) -> bool {
        false
    }
    fn hit_test(&mut self, _: f64, _: f64, _: f64, _: u8, _: f64) -> Option<Hit> {
        None
    }
    fn fx(&self) -> Option<FxEnv> {
        None
    }
    fn allow(&self, side: u8, _key: &str) -> Option<bool> {
        Some(self.0[side as usize])
    }
    fn track(&self, _: FoeKey) -> Option<(Vector3, Vector3)> {
        None
    }
    fn down(&self, _: FoeKey) -> Option<bool> {
        None
    }
}
