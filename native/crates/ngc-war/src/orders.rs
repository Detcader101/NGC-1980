//! war.js's public orders and its two ship ticks that are the war's own: `W.sendDrone` (a Sea Knight with Marines),
//! `W.orderAA` (a gun on one of our islands), `W.orderCarrier` (the ALBATROSS's course), `W.upgradeCarrier` (the sky
//! carrier refit), `updateFreighters` (the RUNAWAY's container ships deliver their cargo) and `updateBattleship` (the
//! LEVIATHAN's railguns). Each is checked one call from states recorded in real headless wars, on its tape
//! (`tests/orders.rs`).
//!
//! The feed lines and sounds these orders make are the program's (not ported here); `addLiftFans` (the refit's mesh),
//! the turret's barrels and the muzzle effects are the renderer's: what of them draws dice is drawn here.

use ngc_core::jsmath::{atan2, cos, hypot2, min, sin};
use ngc_core::jsutil::js_num_str;

use crate::dice::{Dice, rnd, rnd2};
use crate::think::{Builders, NavQueries};
use crate::war::{Proj, Sky, Target, War, truthy};
use ngc_air::rounds::{self, Ball};
use ngc_core::three::Vector3;

/// leviathan.js `LEV` (`BSHIP` in war.js): the LEVIATHAN's dimensions.
pub const BSHIP_DECK: f64 = 5.0;

/// What war.js's orders ask the ground war (`GW.presence`, the casevac pool `GW.CV`).
pub trait OrderHooks {
    /// `GW.presence(I, side)`.
    fn presence(&self, w: &War, isl: usize, side: u8) -> f64;
    /// `GW.CV.poolCredit(cost)`: materiel the Marines back from the sickbay save (`None`: no casevac).
    fn pool_credit(&mut self, cost: f64) -> Option<f64>;
    /// `GW.CV.poolUse()`: how many of them board (`None`: no casevac).
    fn pool_use(&mut self) -> Option<f64>;
}

/// `angDiff(a, b)` (war.js): the signed difference b - a folded into -pi..pi with JS `%`.
pub fn ang_diff(a: f64, b: f64) -> f64 {
    let pi = std::f64::consts::PI;
    let mut d = (b - a) % (2.0 * pi);
    if d > pi {
        d -= 2.0 * pi;
    }
    if d < -pi {
        d += 2.0 * pi;
    }
    d
}

/// `fwdX(yaw)`, `fwdZ(yaw)`: a ship's forward vector (-z at yaw 0).
pub fn fwd_x(yaw: f64) -> f64 {
    -sin(yaw)
}
pub fn fwd_z(yaw: f64) -> f64 {
    -cos(yaw)
}

/// `toWorld(u, lx, ly, lz)`: a point on a ship (its yaw only; heave, pitch and roll are not in it).
pub fn to_world(p: Vector3, yaw: f64, lx: f64, ly: f64, lz: f64) -> Vector3 {
    let c = cos(yaw);
    let s = sin(yaw);
    Vector3::new(p.x + lx * c + lz * s, p.y + ly, p.z - lx * s + lz * c)
}

impl War {
    /// Whether a ship id names a ship still afloat (`u && u.sinking === undefined`; a ship gone from `W.units` sank).
    pub fn afloat(&self, id: Option<u64>) -> bool {
        id.and_then(|i| self.unit(i)).is_some_and(|u| u.sinking.is_none())
    }

    /// `shoot(kind, side, x, y, z, vx, vy, vz, life)`: a round into `W.proj` (its muzzle flash is the renderer's).
    #[allow(clippy::too_many_arguments)]
    pub fn shoot(&mut self, kind: &str, side: u8, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, life: f64) {
        self.shots += 1;
        self.fx.push(crate::war::WarFx::Shot {
            id: self.shots,
            kind: kind.into(),
            side,
            p: Vector3::new(x, y, z),
            v: Vector3::new(vx, vy, vz),
        });
        self.proj.push(Proj {
            id: self.shots,
            kind: kind.into(),
            side,
            p: Vector3::new(x, y, z),
            v: Vector3::new(vx, vy, vz),
            life,
            age: f64::NAN, // (a missile's motor: undefined for the rest)
            spd: f64::NAN,
            ..Default::default()
        });
    }

    /// (scale1) A round on real ballistics (`Scale::Real`): `shoot` with the lifetime that gives the ball its
    /// published maximum range of path, the round tagged with its ball (flown by `ngc_air::rounds` in `updateProj`).
    #[allow(clippy::too_many_arguments)]
    pub fn shoot_ball(&mut self, kind: &str, side: u8, p: Vector3, v: Vector3, ball: Ball) {
        self.shoot(kind, side, p.x, p.y, p.z, v.x, v.y, v.z, rounds::life(ball));
        let b = self.proj.last_mut().unwrap();
        b.ball = Some(ball);
        b.bt = 0.0;
    }

    /// `W.fireBullet(p, v)`: a round of the player's guns ('b', life 1.8 s). On `Scale::Real`: the M60D's M80
    /// (the velocity is the shooter's: `hueygame` gives it 838 m/s on that scale).
    pub fn fire_bullet(&mut self, p: Vector3, v: Vector3) {
        if self.tun.scale.real() {
            return self.shoot_ball("b", 1, p, v, Ball::M80);
        }
        self.shoot("b", 1, p.x, p.y, p.z, v.x, v.y, v.z, 1.8);
    }
    /// `W.fireRocket(p, v)`: the player's rocket (life 3 s; its sound: the program's). On `Scale::Real`: the
    /// FFAR, leaving the launcher at `v` and accelerated by its motor for 1.62 s.
    pub fn fire_rocket(&mut self, p: Vector3, v: Vector3) {
        if self.tun.scale.real() {
            return self.shoot_ball("rocket", 1, p, v, Ball::Ffar);
        }
        self.shoot("rocket", 1, p.x, p.y, p.z, v.x, v.y, v.z, 3.0);
    }
    /// `W.dropBomb(p, v)`: a Mk-82 of the TASK FORCE (the player's Hornet, the strike wing's), life 12 s (the bomb's
    /// whistle: the program's). On `Scale::Real`: standard gravity, and it lives until it lands.
    pub fn drop_bomb(&mut self, p: Vector3, v: Vector3) {
        if self.tun.scale.real() {
            return self.shoot_ball("bomb", 1, p, v, Ball::Mk82);
        }
        self.shoot("bomb", 1, p.x, p.y, p.z, v.x, v.y, v.z, 12.0);
    }
    /// `W.fireJetGun(p, v)`: a cannon round of the player's jet, life 1.3 s. On `Scale::Real`: the M61A1's M56.
    pub fn fire_jet_gun(&mut self, p: Vector3, v: Vector3) {
        if self.tun.scale.real() {
            return self.shoot_ball("jb", 1, p, v, Ball::M56);
        }
        self.shoot("jb", 1, p.x, p.y, p.z, v.x, v.y, v.z, 1.3);
    }
    /// `W.fireMissile(p, v, tgt)`: the player's air-to-air missile (`shoot('aam', ..., 7, { tgt, age: 0, spd })`).
    pub fn fire_missile(&mut self, p: Vector3, v: Vector3, tgt: Option<Target>) {
        self.shoot("aam", 1, p.x, p.y, p.z, v.x, v.y, v.z, 7.0);
        let b = self.proj.last_mut().unwrap();
        b.tgt = tgt;
        b.age = 0.0;
        b.spd = v.length();
    }

    /// `W.sendDrone(I)`: a CH-46 Sea Knight with 13 Marines from the ALBATROSS to take (or reinforce) an island.
    pub fn send_drone(&mut self, isl: usize, d: &mut dyn Dice, b: &mut dyn Builders, h: &mut dyn OrderHooks) -> String {
        if !self.allow(1, "drone") {
            return self.gate_msg(1, "drone");
        }
        let c = self.tun.cost("drone");
        let cost = c - h.pool_credit(c).unwrap_or(0.0);
        if self.p.mat < cost {
            return "NOT ENOUGH MATERIEL".into();
        }
        let (owner, cave) = (self.islands[isl].owner, self.islands[isl].cave);
        let reinforce = owner == 1 && !cave && h.presence(self, isl, 2) > 0.0;
        if owner == 1 && !reinforce {
            return format!("{} IS ALREADY OURS", self.islands[isl].name);
        }
        if cave {
            return "CAVE ISLANDS: STEAL THE POD FROM THE CAVE".into();
        }
        if self.units.iter().filter(|u| u.ty == "drone" && !u.dead).count() >= 3 {
            return "THREE SEA KNIGHTS ALREADY OUT".into();
        }
        self.p.mat -= cost;
        let lp = self.launch_point(1);
        b.make_air_reinforce(self, d, "drone", 1, lp, Target::Island(isl), reinforce);
        let back = h.pool_use().unwrap_or(0.0);
        format!(
            "SEA KNIGHT LAUNCHED  -  13 MARINES{} {} {}",
            if truthy(back) { format!(" ({} BACK FROM THE SICKBAY)", js_num_str(back)) } else { String::new() },
            if reinforce { "TO REINFORCE" } else { "FOR" },
            self.islands[isl].name
        )
    }

    /// `W.orderAA(I)`: a gun (an M163) on one of our islands.
    pub fn order_aa(&mut self, isl: usize, d: &mut dyn Dice, b: &mut dyn Builders) -> String {
        if !self.allow(1, "aa") {
            return self.gate_msg(1, "aa");
        }
        if self.islands[isl].owner != 1 {
            return "GUNS CAN ONLY GO ON OUR ISLANDS".into();
        }
        if self.p.mat < self.tun.cost("aa") {
            return "NOT ENOUGH MATERIEL".into();
        }
        let Some(k) = b.build_aa(self, d, isl, 1) else {
            return format!("{}: NO ROOM FOR MORE GUNS", self.islands[isl].name);
        };
        self.p.mat -= self.tun.cost("aa");
        self.islands[isl].structs[k].building = 12.0 * self.tech_mod(1, "aa.build");
        format!("AA GUN GOING UP ON {}", self.islands[isl].name)
    }

    /// `W.orderCarrier(x, z)`: the ALBATROSS sails (or, refitted and up, flies straight) there.
    pub fn order_carrier(&mut self, x: f64, z: f64, nav: &mut dyn NavQueries) -> bool {
        let Some(id) = self.carrier else { return false };
        let Some(u) = self.unit(id) else { return false };
        // `!u || u.sinking`: a carrier that has just begun to sink (sinking 0) still takes orders
        if u.sinking.is_some_and(truthy) {
            return false;
        }
        if u.sky.as_ref().is_some_and(|s| s.up) {
            let u = self.unit_mut(id).unwrap();
            u.path = vec![[x, z]];
            u.goal = Some([x, z]);
            u.sky.as_mut().unwrap().manual = false;
            return true;
        }
        let (px, pz) = (u.p.x, u.p.z);
        let (wx, wz) = if nav.wet(x, z) { (x, z) } else { nav.nearest_water(x, z) };
        let path = nav.path(px, pz, wx, wz);
        let u = self.unit_mut(id).unwrap();
        u.path = path.into_iter().map(|(a, b)| [a, b]).collect();
        u.goal = Some([wx, wz]);
        true
    }

    /// `W.upgradeCarrier({ free, instant })`: the sky carrier refit (four lift fans on the ALBATROSS, 24 s).
    pub fn upgrade_carrier(&mut self, free: bool, instant: bool) -> String {
        let Some(id) = self.carrier else { return "NO CARRIER TO REFIT".into() };
        let Some(u) = self.unit(id) else { return "NO CARRIER TO REFIT".into() };
        if u.sinking.is_some() {
            return "NO CARRIER TO REFIT".into();
        }
        if let Some(s) = &u.sky {
            if !s.up && instant {
                self.unit_mut(id).unwrap().sky.as_mut().unwrap().refit = 0.01;
                return "SKY CARRIER  -  LIFT FANS COMING ONLINE".into();
            }
            return if s.up {
                "THE ALBATROSS ALREADY FLIES".into()
            } else {
                format!("REFIT UNDER WAY  -  {}s", js_num_str(s.refit.ceil()))
            };
        }
        if !free && !self.allow(1, "sky") {
            return self.gate_msg(1, "sky");
        }
        let sky = self.tun.cost("sky");
        if !free && self.p.mat < sky {
            return format!("SKY CARRIER REFIT NEEDS {} MATERIEL", js_num_str(sky));
        }
        if !free {
            self.p.mat -= sky;
        }
        let u = self.unit_mut(id).unwrap();
        u.path = Vec::new();
        u.goal = None;
        // (addLiftFans(u.parts): the renderer's)
        u.sky = Some(Sky { refit: if instant { 0.01 } else { 24.0 }, ..Default::default() });
        if instant {
            return "SKY CARRIER  -  LIFT FANS COMING ONLINE  -  TAB AT THE HELM".into();
        }
        "SKY CARRIER REFIT  -  STAND CLEAR OF THE OUTRIGGERS".into()
    }

    /// `freightDest()`: where the container ships take their cargo (the KRAKEN, or the water off IRONHOLD).
    fn freight_dest(&self, nav: &mut dyn NavQueries) -> (f64, f64) {
        if self.afloat(self.enemy_carrier) {
            let ec = self.unit(self.enemy_carrier.unwrap()).unwrap();
            return (ec.p.x, ec.p.z);
        }
        let i = self.islands.iter().find(|i| i.name == "IRONHOLD").expect("IRONHOLD");
        nav.nearest_water(i.x - 150.0, i.z + 150.0)
    }

    /// `updateFreighters(dt)`: the RUNAWAY's container ships sail to the KRAKEN and deliver.
    pub fn update_freighters(&mut self, dt: f64, nav: &mut dyn NavQueries) {
        for k in 0..self.units.len() {
            let u = &self.units[k];
            if u.ty != "freighter" || u.sinking.is_some() || u.gone {
                continue;
            }
            let (dx, dz) = self.freight_dest(nav);
            let u = &self.units[k];
            let d = hypot2(dx - u.p.x, dz - u.p.z);
            // delivered at the hull separation's hold-off from the KRAKEN (+ 12 m)
            let arrive = if self.afloat(self.enemy_carrier) {
                let ec = self.unit(self.enemy_carrier.unwrap()).unwrap();
                (u.dims_l + ec.dims_l) * 0.42 + 12.0
            } else {
                75.0
            };
            if d < arrive {
                self.e.mat += u.cargo.unwrap_or(f64::NAN);
                self.units[k].gone = true;
                continue;
            }
            let u = &mut self.units[k];
            let rp = u.repath.unwrap_or(f64::NAN) - dt;
            u.repath = Some(rp);
            if rp <= 0.0 || u.path.is_empty() {
                u.repath = Some(12.0);
                let (px, pz) = (u.p.x, u.p.z);
                let path = nav.path(px, pz, dx, dz);
                self.units[k].path = path.into_iter().map(|(a, b)| [a, b]).collect();
            }
        }
    }

    /// `updateBattleship(dt)`: the LEVIATHAN's railguns train on the ALBATROSS (inside 320 m) or a building of ours
    /// (inside 260 m) and fire a high-arc shell every 6-9 s.
    pub fn update_battleship(&mut self, dt: f64, d: &mut dyn Dice) {
        let Some(bid) = self.battleship else { return };
        let Some(b) = self.unit(bid) else { return };
        if b.sinking.is_some() || b.turrets.is_empty() {
            return;
        }
        let (bp, byaw) = (b.p, b.yaw);
        for ti in 0..b.turrets.len() {
            let bu = self.unit_mut(bid).unwrap();
            bu.turrets[ti].cd -= dt;
            let t = bu.turrets[ti];
            let mut tgt: Option<Vector3> = None;
            if let Some(c) = self.carrier.and_then(|c| self.unit(c))
                && c.sinking.is_none()
                && c.p.distance_to(bp) < 320.0
            {
                tgt = Some(c.p);
            }
            if tgt.is_none() {
                // JS: the `break` leaves only the inner loop, so the LAST island of ours with a building in reach
                // (its first such building) is the target (the shared vector is overwritten island by island)
                for i in &self.islands {
                    if i.owner == 1 {
                        for s in &i.structs {
                            if !s.dead && hypot2(s.x - bp.x, s.z - bp.z) < 260.0 {
                                tgt = Some(Vector3::new(s.x, s.y, s.z));
                                break;
                            }
                        }
                    }
                }
            }
            let Some(tgt) = tgt else { continue };
            let v = to_world(bp, byaw, 0.0, BSHIP_DECK + 2.0, t.z);
            let yaw = atan2(-(tgt.x - v.x), -(tgt.z - v.z)) - byaw;
            let ry = t.ry + ang_diff(t.ry, yaw) * min(1.0, 2.0 * dt);
            self.unit_mut(bid).unwrap().turrets[ti].ry = ry;
            if t.cd <= 0.0 {
                self.unit_mut(bid).unwrap().turrets[ti].cd = 6.0 + rnd(d, 3.0, None);
                let dx = tgt.x - v.x + rnd2(d, -14.0, 14.0);
                let dz = tgt.z - v.z + rnd2(d, -14.0, 14.0);
                let dd = hypot2(dx, dz);
                let tt = 2.0 + dd / 70.0;
                let vy0 = (tgt.y + 6.0 - v.y) / tt + 0.5 * 9.0 * tt;
                self.shoot("shell", 2, v.x, v.y, v.z, dx / tt, vy0, dz / tt, tt + 2.0);
                // the muzzle's cyan sparks (fx.add.spawn): the renderer's, but their dice are drawn here
                for _ in 0..8 {
                    rnd2(d, -4.0, 4.0);
                    rnd2(d, -1.0, 4.0);
                    rnd2(d, -4.0, 4.0);
                    rnd2(d, 0.15, 0.35);
                }
            }
        }
    }
}
