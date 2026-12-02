//! war.js's tick, the parts that are the war's own: the rounds in flight (`updateProj`) with what they call of the
//! war: `targets`, `hitTest`, `damage`, `checkShip`, `blast`, `segD2`. What other domains answer during the tick (the
//! ground war's `GW.segHit` / `GW.blast`, the decks' heights `W.deckY` / `W.shipAt` from the naval models, a ship's
//! component damage model, the player) is [`TickHooks`].
//!
//! The JS iterates `targets(side)` as a generator: each unit's or structure's state is read when it is reached, so a
//! target knocked out earlier in the same blast is passed over; the port walks the lists the same way.

use ngc_air::gameproj::{Aam, AamTarget, Decoys, decoy_check, home_aam};
use ngc_core::dice::{Dice, rnd2};
use ngc_core::jsmath::{cos, hypot2, hypot3, max, min, pow, round, sin};
use ngc_core::three::Vector3;

use crate::islands::IslandHooks;
use crate::war::{Player, Target, War, WarFx};

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
/// `x || d` for a number.
#[inline]
fn or(x: f64, d: f64) -> f64 {
    if x == 0.0 || x.is_nan() { d } else { x }
}

/// What the other domains answer during the war's tick.
pub trait TickHooks: IslandHooks {
    /// `GW.segHit(b, from)`: the round `W.proj[i]`'s path this frame against the ground war's units; the ground war
    /// may move the round (`b.p`), mark it (`b.gwHit`, `b._gw`, `b.boom`) and draw dice.
    fn seg_hit(&mut self, w: &mut War, i: usize, from: Vector3, d: &mut dyn Dice) -> bool;
    /// `GW.blast(x, y, z, r, dmg, side)`: the troops and vehicles on the ground in reach.
    #[allow(clippy::too_many_arguments)]
    fn gw_blast(&mut self, w: &War, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, d: &mut dyn Dice);
    /// `W.deckY(x, z, skipSide)`: the deck (or superstructure) height over a ship there, else -1e9 (the naval models'
    /// deck height fields, the ships' attitude).
    fn deck_y(&mut self, w: &War, x: f64, z: f64, skip_side: u8) -> f64;
    /// `W.shipAt(x, z)`: the ship there (its outboard lifts included).
    fn ship_at(&mut self, w: &War, x: f64, z: f64) -> Option<u64>;
    /// `shipDmg(u).hit(k, null)`: the ship's component damage model (navaldamage.js; built on the first hit).
    fn ship_hit(&mut self, w: &War, id: u64, k: f64, d: &mut dyn Dice);
    /// `isWater(x, z)`.
    fn is_water(&self, x: f64, z: f64) -> bool;
    /// `ctx.hurtPlayer(amount, why, at, dir, kind)`.
    fn hurt_player(&mut self, a: f64, why: &str, at: Option<Vector3>, dir: Option<Vector3>, kind: Option<&str>);
}

/// Something a round or a blast can hit (`targets(side)`, `hitTest`'s answer): a unit, a ship's gun mount, a
/// structure, the player as an air target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitT {
    Unit(u64),
    Gun(u64, usize),
    Struct(usize, usize),
    Player,
}

/// `toLocal(u, x, z)`: a point in a ship's frame.
fn to_local(p: Vector3, yaw: f64, x: f64, z: f64) -> (f64, f64) {
    let dx = x - p.x;
    let dz = z - p.z;
    let c = cos(yaw);
    let s = sin(yaw);
    (dx * c - dz * s, dx * s + dz * c)
}

/// The game's `rnd(a, b)` for a die whose value feeds only an effect: drawn, not kept.
#[inline]
fn fx_die(d: &mut dyn Dice) {
    let _ = rnd2(d, 0.0, 1.0);
}

impl War {
    /// `targets(side)`, walked lazily: the units (`u.side !== side`, alive, not a squad proxy), then the structures of
    /// the other side. `f` sees each one as it is reached and returns true to stop.
    fn walk_targets(&mut self, side: u8, f: &mut dyn FnMut(&mut War, HitT) -> bool) {
        let n = self.units.len();
        for i in 0..n {
            let u = &self.units[i];
            if u.side != side && !u.dead && !u.dying && !u.gone && !u.no_hit {
                let id = u.id;
                if f(self, HitT::Unit(id)) {
                    return;
                }
            }
        }
        for ii in 0..self.islands.len() {
            for k in 0..self.islands[ii].structs.len() {
                let s = &self.islands[ii].structs[k];
                if !s.dead && s.side != side && s.side != 0 && f(self, HitT::Struct(ii, k)) {
                    return;
                }
            }
        }
    }

    /// `hitTest(x, y, z, side, rad)`: what of the other side is at the point (ships: guns first, the hull as an
    /// oriented box, the carrier's island; aircraft as spheres; structures as cylinders).
    pub fn hit_test(&mut self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<HitT> {
        let mut out = None;
        let v = Vector3::new(x, y, z);
        self.walk_targets(side, &mut |w, t| {
            match t {
                HitT::Unit(id) => {
                    let u = w.unit(id).unwrap();
                    if u.dims {
                        // ships: oriented box, guns first
                        if (x - u.p.x).abs() > 70.0 || (z - u.p.z).abs() > 70.0 || u.sinking.is_some() {
                            return false;
                        }
                        for (k, g) in u.guns.iter().enumerate() {
                            if !g.dead && g.pos.distance_to_squared(v) < pow(2.4 + rad, 2.0) {
                                out = Some(HitT::Gun(id, k));
                                return true;
                            }
                        }
                        let (lx, lz) = to_local(u.p, u.yaw, x, z);
                        if lx.abs() < u.dims_w / 2.0 + rad
                            && lz.abs() < u.dims_l / 2.0 + rad
                            && y < u.dims_deck + 3.0 + u.p.y + rad
                            && y > -3.0
                        {
                            out = Some(t);
                            return true;
                        }
                        if u.ty == "carrier" {
                            // (a builder's own dims have no tower: undefined, every comparison false)
                            let [tx, tz, th] = u.tower.unwrap_or([f64::NAN; 3]);
                            if (lx - tx).abs() < 3.0 + rad && (lz - tz).abs() < 9.0 + rad && y < u.dims_deck + th + rad
                            {
                                out = Some(t);
                                return true;
                            }
                        }
                        return false;
                    }
                    if u.p.distance_to_squared(v) < pow(u.r + rad, 2.0) {
                        out = Some(t);
                        return true;
                    }
                    false
                }
                HitT::Struct(ii, k) => {
                    let s = &w.islands[ii].structs[k];
                    let dx = x - s.x;
                    let dz = z - s.z;
                    if dx * dx + dz * dz > pow(s.r + rad, 2.0) {
                        return false;
                    }
                    if y > s.y - 1.0 && y < s.y + s.h * 2.0 + rad {
                        out = Some(t);
                        return true;
                    }
                    false
                }
                _ => unreachable!(),
            }
        });
        out
    }

    /// (scale1, Scale::Real) What of the other side a round's path from `a` to `b` meets first, and where: aircraft
    /// as spheres at the path's closest point to them, structures as cylinders at the closest point to their axis,
    /// ships by [`War::hit_test`]'s box walked along the path in 2.5 m steps. The same shapes as `hitTest`; only
    /// the sampling differs (the JS tests the end point of each frame, which a 900 m/s round steps over).
    pub fn seg_hit_test(&self, a: Vector3, b: Vector3, side: u8, rad: f64) -> Option<(HitT, Vector3)> {
        let s = b.sub(a);
        let l2 = s.length_sq();
        let len = l2.sqrt();
        let along = |c: Vector3| if l2 > 0.0 { clamp(c.sub(a).dot(s) / l2, 0.0, 1.0) } else { 0.0 };
        let mut best: Option<(f64, HitT, Vector3)> = None;
        let take = |k: f64, h: Option<HitT>, best: &mut Option<(f64, HitT, Vector3)>| {
            if let Some(h) = h
                && best.as_ref().is_none_or(|bb| k < bb.0)
            {
                *best = Some((k, h, Vector3::lerp_vectors(a, b, k)));
            }
        };
        // (targets(side)'s order and filter: the units, then the structures; the first one along the path wins)
        for u in &self.units {
            if u.side == side || u.dead || u.dying || u.gone || u.no_hit {
                continue;
            }
            if u.dims {
                let near = |p: Vector3| (p.x - u.p.x).abs() <= 72.5 && (p.z - u.p.z).abs() <= 72.5;
                if !(near(a) || near(b) || near(Vector3::lerp_vectors(a, b, along(u.p)))) {
                    continue;
                }
                let n = max(1.0, (len / 2.5).ceil());
                let mut k = 0.0;
                while k <= n {
                    let kk = k / n;
                    if best.as_ref().is_some_and(|bb| bb.0 <= kk) {
                        break;
                    }
                    let h = Self::hit_unit(u, Vector3::lerp_vectors(a, b, kk), rad);
                    if h.is_some() {
                        take(kk, h, &mut best);
                        break;
                    }
                    k += 1.0;
                }
            } else {
                let k = along(u.p);
                take(k, Self::hit_unit(u, Vector3::lerp_vectors(a, b, k), rad), &mut best);
            }
        }
        let sxz = s.x * s.x + s.z * s.z;
        for (ii, isl) in self.islands.iter().enumerate() {
            for (kk, st) in isl.structs.iter().enumerate() {
                if st.dead || st.side == side || st.side == 0 {
                    continue;
                }
                // closest approach to the vertical axis in the ground plane
                let k = if sxz > 0.0 { clamp(((st.x - a.x) * s.x + (st.z - a.z) * s.z) / sxz, 0.0, 1.0) } else { 0.0 };
                let q = Vector3::lerp_vectors(a, b, k);
                let (dx, dz) = (q.x - st.x, q.z - st.z);
                if dx * dx + dz * dz <= pow(st.r + rad, 2.0) && q.y > st.y - 1.0 && q.y < st.y + st.h * 2.0 + rad {
                    take(k, Some(HitT::Struct(ii, kk)), &mut best);
                }
            }
        }
        best.map(|(_, t, q)| (t, q))
    }

    /// `hitTest`'s test of one unit at a point (scale1: [`War::seg_hit_test`]): ships as boxes (their guns first, the
    /// carrier's island), aircraft as spheres.
    fn hit_unit(u: &crate::war::Unit, v: Vector3, rad: f64) -> Option<HitT> {
        let (x, y, z) = (v.x, v.y, v.z);
        let id = u.id;
        if u.dims {
            if (x - u.p.x).abs() > 70.0 || (z - u.p.z).abs() > 70.0 || u.sinking.is_some() {
                return None;
            }
            for (k, g) in u.guns.iter().enumerate() {
                if !g.dead && g.pos.distance_to_squared(v) < pow(2.4 + rad, 2.0) {
                    return Some(HitT::Gun(id, k));
                }
            }
            let (lx, lz) = to_local(u.p, u.yaw, x, z);
            if lx.abs() < u.dims_w / 2.0 + rad
                && lz.abs() < u.dims_l / 2.0 + rad
                && y < u.dims_deck + 3.0 + u.p.y + rad
                && y > -3.0
            {
                return Some(HitT::Unit(id));
            }
            if u.ty == "carrier" {
                let [tx, tz, th] = u.tower.unwrap_or([f64::NAN; 3]);
                if (lx - tx).abs() < 3.0 + rad && (lz - tz).abs() < 9.0 + rad && y < u.dims_deck + th + rad {
                    return Some(HitT::Unit(id));
                }
            }
            None
        } else if u.p.distance_to_squared(v) < pow(u.r + rad, 2.0) {
            Some(HitT::Unit(id))
        } else {
            None
        }
    }

    /// `damage(t, dmg, side)`: the player, a ship's gun mount, a hull (its component damage too), an aircraft, a
    /// structure (`killStruct` at 0).
    pub fn damage(&mut self, t: HitT, dmg: f64, side: u8, h: &mut dyn TickHooks, d: &mut dyn Dice) {
        if t != HitT::Player {
            self.fx.push(WarFx::Hit { target: t, dmg, side, cause: self.cause });
        }
        match t {
            HitT::Player => {
                // AIR: the player as an air target
                if side == 2 {
                    h.hurt_player(min(0.6, 0.06 * dmg), if dmg >= 9.0 { "MISSILE" } else { "HIT" }, None, None, None);
                }
            }
            HitT::Gun(id, k) => {
                let u = self.unit_mut(id).unwrap();
                let (ship_side, ty) = (u.side, u.ty.clone());
                let mut destroyed = false;
                let g = &mut u.guns[k];
                g.hp -= dmg;
                if g.hp <= 0.0 && !g.dead {
                    g.dead = true;
                    g.rebuild = 45.0;
                    // (the explosion, the mount hidden, the boom: the renderer's and the program's)
                    destroyed = true;
                    if ship_side == 2 {
                        h.add_score(300.0);
                        let name = if ty == "carrier" {
                            "KRAKEN"
                        } else if ty == "freighter" {
                            "CONTAINER SHIP"
                        } else {
                            "LEVIATHAN"
                        };
                        h.feed(&format!("{name} GUN DESTROYED"), "good");
                    }
                }
                if destroyed {
                    self.fx.push(WarFx::Destroyed { target: t });
                }
                self.unit_mut(id).unwrap().hp -= dmg * 0.25;
                self.check_ship(id, h, d);
            }
            HitT::Unit(id) => {
                let time = self.time;
                let u = self.unit_mut(id).unwrap();
                if u.dims {
                    u.hp -= dmg;
                    u.last_hit = Some(time);
                    let k = min(0.6, 3.0 * dmg / or(u.hp_max, 100.0));
                    h.ship_hit(self, id, k, d);
                    self.check_ship(id, h, d);
                    return;
                }
                // aircraft
                u.hp -= dmg;
                if u.hp <= 0.0 && !u.dying {
                    u.dying = true;
                    u.v.y = 3.0;
                    // (the explosion, the boom: the renderer's)
                    let (s, ty, tgt) = (u.side, u.ty.clone(), u.target);
                    self.fx.push(WarFx::Destroyed { target: t });
                    if s == 2 {
                        h.add_score(if ty == "transport" { 400.0 } else { 150.0 });
                    }
                    if ty == "transport" {
                        h.feed("ENEMY TRANSPORT SHOT DOWN", "good");
                        if let Target::Island(i) = tgt {
                            self.islands[i].lost_t = Some(time);
                        }
                    }
                    if ty == "drone" {
                        h.feed("SEA KNIGHT DOWN", "bad");
                    }
                }
            }
            HitT::Struct(ii, k) => {
                let time = self.time;
                self.islands[ii].structs[k].hp -= dmg;
                self.islands[ii].last_hit = time;
                // WORLD: the model's damaged state (`onHp`)
                let s = &mut self.islands[ii].structs[k];
                let k01 = max(0.0, s.hp / s.max);
                if let Some(l) = s.look.as_mut() {
                    l.on_hp(k01);
                }
                if self.islands[ii].structs[k].hp <= 0.0 {
                    self.kill_struct(ii, k, false, h, d);
                }
            }
        }
    }

    /// `checkShip(u)`: at 0 hp she starts to sink: the LEVIATHAN's end, a freighter's cargo salvaged, either
    /// carrier ends the war.
    pub fn check_ship(&mut self, id: u64, h: &mut dyn TickHooks, d: &mut dyn Dice) {
        let u = self.unit_mut(id).unwrap();
        if u.hp > 0.0 || u.sinking.is_some() {
            return;
        }
        u.sinking = Some(0.0);
        u.path.clear();
        self.fx.push(WarFx::Destroyed { target: HitT::Unit(id) });
        // JS DEFECT carried: six explosions along the hull are set off by setTimeout (0-2.25 s of wall time later), each
        // drawing three dice when it fires: in SIM MODE after the run, in the browser between frames. Not drawn here.
        // The fires (fx.burn: e.ox, e.oz) and the oil slicks (fx.water.add: x, z, size) draw theirs now.
        for _ in 0..4 {
            fx_die(d);
            fx_die(d);
        }
        for _ in 0..6 {
            fx_die(d);
            fx_die(d);
            fx_die(d);
        }
        let u = self.unit(id).unwrap();
        let (ty, side, cargo) = (u.ty.clone(), u.side, u.cargo);
        if ty == "battleship" {
            self.battleship = None;
            h.add_score(5000.0);
            h.feed("LEVIATHAN SUNK", "good");
        } else if ty == "freighter" {
            let salvage = round(cargo.unwrap_or(f64::NAN) * 0.5);
            self.p.mat += salvage;
            h.add_score(800.0);
            h.feed(
                &format!("ENEMY CONTAINER SHIP SUNK  -  {} MATERIEL SALVAGED", ngc_core::jsutil::js_num_str(salvage)),
                "good",
            );
        } else if side == 2 {
            h.add_score(10000.0);
            h.feed("THE KRAKEN IS SINKING", "good");
            self.end("win", "ENEMY CARRIER SUNK", h);
        } else {
            h.feed("ALBATROSS IS SINKING", "bad");
            self.end("lose", "OUR CARRIER WAS SUNK", h);
        }
    }

    /// `blast(x, y, z, r, dmg, side, noGround)`: everything of the other side in reach, the player (an enemy blast),
    /// the ground war's units (unless the ground war's own blast).
    #[allow(clippy::too_many_arguments)]
    pub fn blast(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        r: f64,
        dmg: f64,
        side: u8,
        no_ground: bool,
        pl: &Player,
        h: &mut dyn TickHooks,
        d: &mut dyn Dice,
    ) {
        self.fx.push(WarFx::Blast { p: Vector3::new(x, y, z), r, dmg, side });
        self.walk_targets(side, &mut |w, t| {
            let dist = match t {
                HitT::Unit(id) => {
                    let u = w.unit(id).unwrap();
                    if u.dims {
                        let (lx, lz) = to_local(u.p, u.yaw, x, z);
                        hypot3(
                            max(0.0, lx.abs() - u.dims_w / 2.0),
                            max(0.0, lz.abs() - u.dims_l / 2.0),
                            max(0.0, y - u.dims_deck - 3.0),
                        )
                    } else {
                        u.p.distance_to(Vector3::new(x, y, z)) - u.r
                    }
                }
                HitT::Struct(ii, k) => {
                    let s = &w.islands[ii].structs[k];
                    max(0.0, hypot2(x - s.x, z - s.z) - s.r * 0.7)
                }
                _ => unreachable!(),
            };
            if dist < r {
                w.damage(t, dmg * (1.0 - 0.6 * dist / r), side, h, d);
            }
            false
        });
        if side != 1 && pl.alive && !pl.in_cave {
            let dd = pl.pos.distance_to(Vector3::new(x, y, z));
            if dd < r {
                h.hurt_player(0.12 + 0.3 * dmg / 20.0 * (1.0 - dd / r), "BLAST", None, None, Some("blast"));
            }
        }
        if !no_ground {
            h.gw_blast(self, x, y, z, r, dmg, side, d);
        }
    }

    /// The live state of what a missile is after (`b.tgt`).
    fn aam_target(&self, t: Target, pl: &Player) -> Option<(HitT, AamTarget, Option<Decoys>)> {
        match t {
            Target::Unit(id) => {
                let u = self.unit(id)?;
                let dec = u.decoys.map(|n| Decoys { decoys: n, flares: u.flares });
                Some((HitT::Unit(id), AamTarget { p: u.p, v: u.v, dead: u.dead, dying: u.dying, gone: u.gone }, dec))
            }
            Target::Player => {
                Some((HitT::Player, AamTarget { p: pl.pos, v: pl.vel, dead: false, dying: false, gone: false }, None))
            }
            _ => None,
        }
    }

    /// `updateProj(dt, pl)`: every round in flight one frame: gravity (exact at any frame rate), a missile's decoys,
    /// homing and proximity fuse, the effects' dice, then what it hits: flak bursts at its fuse; the ground war's units
    /// first; the jet cannon walked along its path; the ground and the decks (our own decks don't stop our rounds);
    /// aircraft, ships and structures; the player. A round that ends is removed by the last one taking its place.
    pub fn update_proj(&mut self, dt: f64, pl: &Player, h: &mut dyn TickHooks, d: &mut dyn Dice) {
        self.aams_gone.clear();
        // (sim5) each round names itself as the cause of what it does ([`War::cause`])
        let cause0 = self.cause;
        let mut i = self.proj.len();
        while i > 0 {
            i -= 1;
            self.proj[i].life -= dt;
            let kind = self.proj[i].kind.clone();
            let side = self.proj[i].side;
            // (R4: a program's player's rounds are "player")
            self.cause = Some(if self.player_proj.contains(&self.proj[i].id) { "player" } else { round_cause(&kind) });
            let grav = match kind.as_str() {
                "bomb" | "shell" | "jb" => 9.0,
                "rocket" => 1.2,
                "flak" | "aam" => 0.0,
                _ => 2.2,
            };
            if kind == "aam" {
                // AIR: decoys (flares), then the homing (gameproj.js)
                let tg = self.proj[i].tgt;
                let tv = tg.and_then(|t| self.aam_target(t, pl));
                let b = &self.proj[i];
                let mut a = Aam { p: b.p, v: b.v, tgt: tg.map(|_| 0), age: b.age, spd: b.spd, dc: b.dc };
                let mut dec = tv.and_then(|t| t.2);
                if decoy_check(&mut a, tv.map(|t| t.1.p), dec.as_mut(), &mut || d.random()) {
                    // the decoy's flare (fx.add.spawn): two dice
                    fx_die(d);
                    fx_die(d);
                }
                if let (Some((HitT::Unit(id), _, _)), Some(dc)) = (tv, dec) {
                    let u = self.unit_mut(id).unwrap();
                    u.decoys = Some(dc.decoys);
                    u.flares = dc.flares;
                }
                let lost = a.tgt.is_none();
                home_aam(&mut a, if lost { None } else { tv.map(|t| t.1) }, dt);
                let b = &mut self.proj[i];
                b.p = a.p;
                b.v = a.v;
                b.age = a.age;
                b.spd = a.spd;
                b.dc = a.dc;
                if a.tgt.is_none() {
                    b.tgt = None;
                }
            }
            let pp = self.proj[i].p;
            let ball = self.proj[i].ball;
            if let Some(bl) = ball {
                // (scale1, Scale::Real) the round's own ballistics: drag, standard gravity, a rocket's motor
                let b = &mut self.proj[i];
                ngc_air::rounds::step(ngc_air::rounds::spec(bl), &mut b.p, &mut b.v, &mut b.bt, dt);
            } else {
                let b = &mut self.proj[i];
                b.v.y -= grav * dt;
                b.p = b.p.add_scaled_vector(b.v, dt);
                b.p.y += 0.5 * grav * dt * dt; // exact under gravity at any frame rate (bombs land where the CCIP says)
            }
            if kind == "aam"
                && let Some(t) = self.proj[i].tgt
                && let Some((ht, tv, _)) = self.aam_target(t, pl)
                && !tv.dead
                && !tv.dying
            {
                // proximity fuse on the closest approach along this step (fast missile, big frames)
                let b = &self.proj[i];
                let sx = b.p.x - pp.x;
                let sy = b.p.y - pp.y;
                let sz = b.p.z - pp.z;
                let l2 = or(sx * sx + sy * sy + sz * sz, 1.0);
                let k = clamp(((tv.p.x - pp.x) * sx + (tv.p.y - pp.y) * sy + (tv.p.z - pp.z) * sz) / l2, 0.0, 1.0);
                if hypot3(pp.x + sx * k - tv.p.x, pp.y + sy * k - tv.p.y, pp.z + sz * k - tv.p.z) < 7.0 {
                    let b = &mut self.proj[i];
                    b.boom = true;
                    b.p = Vector3::new(pp.x + sx * k, pp.y + sy * k, pp.z + sz * k);
                    self.damage(ht, 9.0, side, h, d);
                }
            }
            let Vector3 { x, y, z } = self.proj[i].p;
            // the effects' dice (SIM MODE's fx takes every call: the arguments are drawn); tracers draw none
            if kind == "aam" || kind == "rocket" {
                for _ in 0..4 {
                    fx_die(d);
                }
            }
            let gy = max(h.terrain_h(x, z), 0.0);
            let dy = h.deck_y(self, x, z, side); // our own decks don't stop our rounds
            let floor = max(gy, dy);
            let life = self.proj[i].life;
            let mut done = life <= 0.0;
            let mut hit = None;
            if kind == "flak" {
                if life <= 0.0 {
                    // burst
                    let bp = self.proj[i].p;
                    self.walk_targets(side, &mut |w, t| {
                        if let HitT::Unit(id) = t {
                            let u = w.unit(id).unwrap();
                            if !u.dims && u.p.distance_to(bp) < 8.0 {
                                w.damage(t, 1.2, side, h, d);
                            }
                        }
                        false
                    });
                    if side == 2
                        && pl.alive
                        && !pl.in_cave
                        && pl.pos.distance_to(bp) < 7.0 + or(pl.hit_r.unwrap_or(f64::NAN), 2.6) - 2.6
                    {
                        h.hurt_player(0.13, "FLAK", None, None, Some("flak"));
                    }
                    if side == 2
                        && let Some(cid) = self.carrier
                        && let Some(sc) = self.unit(cid)
                        && sc.sky.as_ref().is_some_and(|s| s.up)
                        && sc.p.y > 8.0
                    {
                        let (lx, lz) = to_local(sc.p, sc.yaw, x, z);
                        if lx.abs() < 34.0 && lz.abs() < 66.0 && (y - (sc.p.y + 4.0)).abs() < 10.0 {
                            self.damage(HitT::Unit(cid), 2.0, 2, h, d);
                        }
                    }
                }
            } else if !done {
                let hit_r = or(pl.hit_r.unwrap_or(f64::NAN), 2.6);
                if h.seg_hit(self, i, pp, d) {
                    done = true; // the ground war's units: this frame's path against them
                } else if ball.is_some() && kind != "jb" && !self.proj[i].boom {
                    // (scale1, Scale::Real) a real round moves 7 to 17 m a frame: its whole path this frame against the
                    // ground (2.5 m samples, as the jet cannon's) and the targets (the first one along it)
                    let bp = self.proj[i].p;
                    // (a path 40 m clear of the floor under its end cannot meet the ground within one frame's 17 m)
                    let n =
                        if min(pp.y, bp.y) > floor + 40.0 { 0.0 } else { max(1.0, (pp.distance_to(bp) / 2.5).ceil()) };
                    let mut end = bp;
                    let mut ground = false;
                    let mut k = 1.0;
                    while k <= n {
                        let js = Vector3::lerp_vectors(pp, bp, k / n);
                        let t0 = h.terrain_h(js.x, js.z);
                        let dk = h.deck_y(self, js.x, js.z, side);
                        if js.y < max(max(t0, 0.0), dk) {
                            end = js;
                            ground = true;
                            break;
                        }
                        k += 1.0;
                    }
                    let rad = if kind == "rocket" { 0.5 } else { 0.0 };
                    if let Some((t, at)) = self.seg_hit_test(pp, end, side, rad) {
                        hit = Some(t);
                        done = true;
                        self.proj[i].p = at;
                    } else if ground {
                        done = true;
                        self.proj[i].p = end;
                    } else if side == 2 && kind != "shell" && pl.alive && !pl.in_cave {
                        let (d2, cpt) = seg_d2(pp, bp, pl.pos);
                        if d2 < pow(hit_r, 2.0) {
                            let bv = self.proj[i].v;
                            h.hurt_player(0.2, "HIT", Some(cpt), Some(bv), Some(&kind));
                            done = true;
                        }
                    }
                } else if kind == "jb" {
                    // ~500 m/s: walk the segment travelled this frame so nothing is tunnelled through
                    let bp = self.proj[i].p;
                    let n = max(1.0, (pp.distance_to(bp) / 2.5).ceil());
                    let mut js = Vector3::default();
                    let mut k = 1.0;
                    while k <= n && hit.is_none() && !done {
                        js = Vector3::lerp_vectors(pp, bp, k / n);
                        let t0 = h.terrain_h(js.x, js.z);
                        let dk = h.deck_y(self, js.x, js.z, side);
                        if js.y < max(max(t0, 0.0), dk) {
                            done = true;
                            self.proj[i].p = js;
                        } else {
                            hit = self.hit_test(js.x, js.y, js.z, side, 0.4);
                        }
                        if hit.is_none()
                            && side == 2
                            && pl.alive
                            && !pl.in_cave
                            && js.distance_to_squared(pl.pos) < pow(hit_r, 2.0)
                        {
                            // AIR: SHRIKE cannon vs the player
                            let bv = self.proj[i].v;
                            h.hurt_player(0.15, "CANNON", Some(js), Some(bv), Some("jb"));
                            done = true;
                        }
                        k += 1.0;
                    }
                    if hit.is_some() {
                        done = true;
                        self.proj[i].p = js;
                    }
                } else if self.proj[i].boom {
                    done = true;
                } else if y < floor {
                    done = true;
                } else {
                    let rad = if kind == "rocket" {
                        0.5
                    } else if kind == "aam" {
                        1.5
                    } else {
                        0.0
                    };
                    hit = self.hit_test(x, y, z, side, rad);
                    if hit.is_some() {
                        done = true;
                    } else if side == 2 && kind != "shell" && pl.alive && !pl.in_cave {
                        let bp = self.proj[i].p;
                        let (d2, cpt) = seg_d2(pp, bp, pl.pos);
                        if d2 < pow(hit_r, 2.0) {
                            // swept (small targets), the hit point for body parts
                            let bv = self.proj[i].v;
                            h.hurt_player(0.2, "HIT", Some(cpt), Some(bv), Some(&kind));
                            done = true;
                        }
                    }
                }
                if done {
                    // (scale1) a real round ends where its path met the ground or the target
                    let Vector3 { x, y, z } = if ball.is_some() { self.proj[i].p } else { Vector3::new(x, y, z) };
                    // (wet: the impact's look)
                    let wet = y < floor + 0.5 && h.is_water(x, z) && dy < 0.0;
                    let id = self.proj[i].id;
                    self.fx.push(WarFx::Impact { id, kind: kind.clone(), side, p: Vector3::new(x, y, z), wet, hit });
                    // landed on a deck: a direct hit
                    let ship = if dy > gy + 0.5 && y < dy + 1.0 { h.ship_at(self, x, z) } else { None };
                    if let Some(sid) = ship {
                        let s = self.unit(sid).unwrap();
                        if s.side != side && s.sinking.is_none() {
                            let dmg = match kind.as_str() {
                                "rocket" => 5.0,
                                "bomb" => 24.0,
                                "shell" => 18.0,
                                _ => 0.0,
                            };
                            self.damage(HitT::Unit(sid), dmg, side, h, d);
                        }
                    }
                    let boom = self.proj[i].boom;
                    match kind.as_str() {
                        "b" | "ciws" | "jb" => {
                            if let Some(t) = hit {
                                let dmg = if kind == "ciws" {
                                    0.5
                                } else if kind == "jb" {
                                    1.4
                                } else {
                                    1.0
                                };
                                self.damage(t, dmg, side, h, d);
                            }
                        }
                        "aam" => {
                            if let Some(t) = hit
                                && !boom
                            {
                                self.damage(t, 6.0, side, h, d);
                            }
                            self.blast(x, y, z, 7.0, 3.0, side, false, pl, h, d);
                        }
                        "rocket" => {
                            if let Some(t) = hit {
                                self.damage(t, 4.0, side, h, d);
                            }
                            self.blast(x, y, z, 6.0, 4.0, side, false, pl, h, d);
                        }
                        "bomb" => self.blast(x, max(y, floor), z, 12.0, 20.0, side, false, pl, h, d),
                        "shell" => self.blast(x, max(y, floor), z, 10.0, 16.0, side, false, pl, h, d),
                        _ => {}
                    }
                }
            }
            if done {
                let b = self.proj.swap_remove(i);
                self.player_proj.remove(&b.id);
                if b.kind == "aam" {
                    // (sim5) as it last was, for a pilot that holds it (`War::aams_gone`)
                    self.aams_gone.push((i, b));
                }
            }
        }
        self.cause = cause0;
    }
}

/// (sim5, the kill table) A round's kind as [`War::cause`] names it.
pub fn round_cause(kind: &str) -> &'static str {
    match kind {
        "b" => "b",
        "ciws" => "ciws",
        "jb" => "jb",
        "aam" => "aam",
        "rocket" => "rocket",
        "bomb" => "bomb",
        "shell" => "shell",
        "flak" => "flak",
        _ => "round",
    }
}

/// `segD2(a, b, p)`: the squared distance from p to the segment a-b, and the closest point (`_cpt`).
pub fn seg_d2(a: Vector3, b: Vector3, p: Vector3) -> (f64, Vector3) {
    let sx = b.x - a.x;
    let sy = b.y - a.y;
    let sz = b.z - a.z;
    let l2 = or(sx * sx + sy * sy + sz * sz, 1e-9);
    let k = clamp(((p.x - a.x) * sx + (p.y - a.y) * sy + (p.z - a.z) * sz) / l2, 0.0, 1.0);
    let c = Vector3::new(a.x + sx * k, a.y + sy * k, a.z + sz * k);
    (c.distance_to_squared(p), c)
}
