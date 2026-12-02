//! war.js's ship side: `makeShip`, `sailShip` (sinking, damage control's speed / helm / list, the course, the shore
//! guard, motion in the seaway at the ship's position), the SKY CARRIER's flight (`flySky`, `skyVisuals`' dice,
//! `skyFall`, `skyRefit`, `hullFloor`), `tickParts` (SIM MODE's), `navalTick`, the ships' phase of `W.update` (sail,
//! the shove between overlapping hulls, the deck velocity), `W.deckY`, `W.shipAt`, `W.surfVel`, `W.deckAt`, and the
//! live sea's clock (`W.sea`, `W.weather`, `W.tickSea`, `W.setSea`, `W.setSeaDrift`, `W.seaY`).
//!
//! The war's own record of a ship is its `ngc_war::war::Unit` (position, velocity, heading, hp, path, sinking, sky,
//! turrets); the rest of what war.js keeps on `u` (the parts, the motion model, the attitude, speed and yaw rate, the
//! guns, the damage model) is a [`NavalShip`] here, matched by the unit's id.
//!
//! Effects (`fx.*`, `nfx`, sounds) are the renderer's: SIM MODE's fx takes every call, so every die their arguments
//! draw is drawn here in the JS order and nothing else is done. `checkShip` (the war's: sinking, the score, the end)
//! is the host's.

use crate::albatross::Mount;
use crate::navaldamage::{self, DmgEvent, ShipDamage};
use crate::seamotion::{self, Sea, ShipMotion, ship_point_vy, ship_point_y};
use crate::seaweather::SeaWeather;
use crate::ships::{CARRIER, FAN_POS, ShipParts};
use ngc_core::jsmath::{self, atan2, cos, exp, hypot2, max, min, sin};
use ngc_core::three::{Euler, Order, Vector3};
use ngc_war::dice::{Dice, rnd, rnd2};
use ngc_war::orders::ang_diff;
use ngc_war::war::{Sky, Turret, Unit, War};

/// `YAW_ACC`: ships' yaw acceleration, rad/s2.
pub const YAW_ACC: f64 = 0.015;
/// `SKY`: the SKY CARRIER's levers and limits.
pub struct SkyTune {
    pub vmax: f64,
    pub acc: f64,
    pub dec: f64,
    pub yaw: f64,
    pub yaw_acc: f64,
    pub climb: f64,
    pub v_acc: f64,
    pub ceil: f64,
    pub cruise: f64,
}
pub const SKY: SkyTune = SkyTune {
    vmax: 16.0,
    acc: 0.3,
    dec: 0.45,
    yaw: 0.06,
    yaw_acc: 0.01,
    climb: 3.2,
    v_acc: 0.32,
    ceil: 230.0,
    cruise: 70.0,
};

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
#[inline]
fn fwd_x(yaw: f64) -> f64 {
    -sin(yaw)
}
#[inline]
fn fwd_z(yaw: f64) -> f64 {
    -cos(yaw)
}
/// `lever(cur, want, rate, dt)`: a heavy lever travels slowly to where it is pushed.
#[inline]
fn lever(cur: f64, want: f64, rate: f64, dt: f64) -> f64 {
    cur + clamp(want - cur, -rate * dt, rate * dt)
}

/// `u.att`: heave (game m), pitch, roll and their rates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Att {
    pub heave: f64,
    pub pitch: f64,
    pub roll: f64,
    pub v_heave: f64,
    pub v_pitch: f64,
    pub v_roll: f64,
}

/// A ship's gun as the war keeps it (`u.guns[i]`): its defence unit is the host's.
#[derive(Clone, Debug, PartialEq)]
pub struct ShipGun {
    pub hp: f64,
    pub max: f64,
    pub dead: bool,
    pub cd: f64,
    pub range: f64,
    /// The defence unit's type (`mesh.userData.defType`) and the mount's pose on the hull.
    pub def_ty: &'static str,
    pub pos: Vector3,
    pub yaw: f64,
}

/// What war.js keeps on a ship's `u` beyond the war's record.
#[derive(Clone, Debug, PartialEq)]
pub struct NavalShip {
    pub id: u64,
    pub ty: &'static str,
    pub parts: ShipParts,
    pub mo: ShipMotion,
    pub att: Att,
    /// `u.speed`, `u.w` (yaw rate), `u.max`.
    pub speed: f64,
    pub w: f64,
    pub max: f64,
    pub guns: Vec<ShipGun>,
    pub wake_t: f64,
    pub launch_t: f64,
    /// `u.dmgN`: built on the first hit (`shipDmg`).
    pub dmg: Option<ShipDamage>,
    /// `u._frameP`: the position at the start of the frame's sail.
    pub frame_p: Option<Vector3>,
}

impl NavalShip {
    /// `placeShip(u)`: the mesh's pose (position, rotation 'YXZ' = pitch, yaw, roll).
    pub fn pose(&self, u: &Unit) -> (Vector3, Euler) {
        let a = self.att;
        (Vector3::new(u.p.x, u.p.y + a.heave, u.p.z), Euler::new(a.pitch, u.yaw, a.roll, Order::YXZ))
    }
    /// `shipDmg(u)`: the damage model, built on the first hit (carriers: the carrier spec; every other ship 'ship').
    pub fn ship_dmg(&mut self) -> &mut ShipDamage {
        let spec = if self.ty == "carrier" { navaldamage::CARRIER } else { navaldamage::SHIP };
        self.dmg.get_or_insert_with(|| ShipDamage::new(spec))
    }
}

/// `toLocal(u, x, z)`: a world point in the ship's frame (x starboard, z aft).
#[inline]
pub fn to_local(u: &Unit, x: f64, z: f64) -> [f64; 2] {
    let dx = x - u.p.x;
    let dz = z - u.p.z;
    let c = cos(u.yaw);
    let s = sin(u.yaw);
    [dx * c - dz * s, dx * s + dz * c]
}
/// `toWorld(u, lx, ly, lz)`.
#[inline]
pub fn to_world(u: &Unit, lx: f64, ly: f64, lz: f64) -> Vector3 {
    let c = cos(u.yaw);
    let s = sin(u.yaw);
    Vector3::new(u.p.x + lx * c + lz * s, u.p.y + ly, u.p.z - lx * s + lz * c)
}

/// What the ships' code asks of the rest of the game.
pub trait NavyHost {
    /// The ground under (x, z) (sea level 0; SIM MODE: the zone's baked table).
    fn terrain_h(&mut self, x: f64, z: f64) -> f64;
    /// The feed (`feed(text, kind)`).
    fn feed(&mut self, _text: &str, _kind: &str) {}
    /// war.js `checkShip(u)` (the war's: sinking starts, the score, the end, its effects' dice).
    fn check_ship(&mut self, w: &mut War, id: u64, d: &mut dyn Dice);
    /// SIM MODE (`ctx.headless`): no wakes, no deck crew, no fire effects. The port implements the headless path; a
    /// host with a renderer draws the wakes itself (navalfx.js, the renderer's).
    fn headless(&self) -> bool {
        true
    }
    /// war.js `tickParts` in the browser (`headless()` false): the listener's distance to ship `id` (the deck crew walk
    /// under 450 m) ...
    fn parts_dist(&self, _w: &War, _id: u64) -> f64 {
        1e9
    }
    /// ... whether the crew of ship `id` has someone to keep out of the way of (`avoid` not null) ...
    fn crew_avoids(&self, _w: &War, _id: u64) -> bool {
        false
    }
    /// ... `avoid(lx, lz)` in the ship's frame (the player under a helicopter or on foot, `W.deck.crewAvoid`) ...
    fn crew_avoid(&self, _w: &War, _id: u64, _lx: f64, _lz: f64) -> Option<[f64; 2]> {
        None
    }
    /// ... and `avoid.soft` (someone on foot: step aside).
    fn crew_avoid_soft(&self, _w: &War, _id: u64) -> Option<f64> {
        None
    }
}

/// What makeShip asks of the defence (`defence.refitCarrier` / `refitShip` choose the mounts, `defence.attach(g)`
/// gives each gun its unit and draws its dice).
pub trait ShipYard {
    /// `defence.attach(g)` for gun `gun` of ship `ship`: a unit of `ty` on the mount's pose; returns its hp (`T.hp`).
    fn attach_gun(
        &mut self,
        ship: u64,
        gun: usize,
        ty: &'static str,
        side: u8,
        pos: Vector3,
        yaw: f64,
        d: &mut dyn Dice,
    ) -> f64;
}

/// The guns a refit puts on a ship: (defence type, the mount's position, its yaw).
pub fn refit_guns(parts: &mut ShipParts, ty: &str, side: u8) -> Vec<(&'static str, Vector3, f64)> {
    if ty == "carrier" && side == 1 {
        // refitCarrier: the 1980 fit on the ALBATROSS's mounts (Phalanx, Sea Sparrow)
        let is = |k: &str, pats: &[&str]| pats.iter().any(|p| k.to_ascii_lowercase().contains(p));
        let list: Vec<_> = parts
            .mounts
            .iter()
            .filter(|m| {
                is(m.kind, &["ciws", "phalanx", "gun", "close", "sam", "missile", "sparrow", "launch", "bpdms"])
            })
            .map(|m| {
                let t = if is(m.kind, &["sam", "missile", "sparrow", "launch", "bpdms"]) { "sparrow" } else { "ciws" };
                (t, m.pos, atan2(-m.dir.x, -m.dir.z))
            })
            .collect();
        // (the generic-gun fallback of refitCarrier is for a carrier without mounts: never with the naval builders)
        parts.guns = list.len();
        return list;
    }
    if side != 2 {
        return Vec::new();
    }
    // refitShip: the RUNAWAY ships' TALON / LANCE mounts
    let lev = parts.motion == "leviathan";
    let bx = parts.motion == "container";
    let re = |k: &str| ["ram", "laser", "ciws", "sam"].iter().any(|p| k.contains(p));
    let mut out = Vec::new();
    let mut ms: Vec<Mount> = parts.mounts.clone();
    for m in ms.iter_mut().filter(|m| m.gun.is_some() && re(m.kind)) {
        let t = if bx {
            "talonm"
        } else if lev {
            if m.pos.z < 0.0 { "talonm" } else { "lancem" }
        } else if m.kind == "laser" {
            "lancem"
        } else {
            "talonm"
        };
        m.gun = Some(out.len());
        out.push((t, m.pos, atan2(-m.dir.x, -m.dir.z)));
    }
    if out.is_empty() {
        return out;
    }
    parts.mounts = ms;
    parts.guns = out.len();
    out
}

/// The ships and the sea (the war's `W.sea`, `W.weather` and the naval half of every ship unit).
#[derive(Clone, Debug)]
pub struct Navy {
    pub sea: Sea,
    pub weather: SeaWeather,
    pub ships: Vec<NavalShip>,
}

impl Navy {
    /// createWar's sea: `makeSea(?sea ?? 4, -1.2, 11)` and `createSeaWeather(sea.ss, sea.dir, 23)`.
    pub fn new(sea_state: f64) -> Navy {
        let sea = seamotion::make_sea(sea_state, -1.2, 11.0, 14, true);
        let weather = SeaWeather::new(sea.ss, sea.dir, 23.0);
        Navy { sea, weather, ships: Vec::new() }
    }
    pub fn ship(&self, id: u64) -> Option<&NavalShip> {
        self.ships.iter().find(|s| s.id == id)
    }
    pub fn ship_mut(&mut self, id: u64) -> Option<&mut NavalShip> {
        self.ships.iter_mut().find(|s| s.id == id)
    }

    // ------------------------------------------------------------------ the sea
    /// `W.setSea(ss, dir = W.sea.dir)`: the weather set there now; the sea retuned. Returns the state's name.
    pub fn set_sea(&mut self, ss: f64, dir: Option<f64>) -> &'static str {
        let dir = dir.unwrap_or(self.sea.dir);
        self.weather.set(ss, None);
        seamotion::retune_sea(&mut self.sea, ss, dir);
        self.sea.name
    }
    /// `W.setSeaDrift(on)`.
    pub fn set_sea_drift(&mut self, on: bool) {
        let b = self.weather.base;
        self.weather.set(b, Some(on));
        let dir = self.sea.dir;
        seamotion::retune_sea(&mut self.sea, self.weather.base, dir);
    }
    /// `W.seaY(x, z)`: the drawn surface height at a world point.
    pub fn sea_y(&self, x: f64, z: f64) -> f64 {
        seamotion::sea_elevation(&self.sea, x, z)
    }
    /// `W.tickSea(dt)`: the sea's clock and the weather (main.js calls it every frame the game is not paused).
    pub fn tick_sea(&mut self, dt: f64, host: &mut dyn NavyHost) {
        seamotion::advance_sea(&mut self.sea, dt);
        if let Some(w) = self.weather.step(dt) {
            seamotion::retune_sea(&mut self.sea, w.ss, w.dir);
            if let Some(m) = w.msg {
                host.feed(&m, "info");
            }
        }
    }

    // ------------------------------------------------------------------ makeShip
    /// `makeShip(type, side, x, z, yaw)`: the ship's builder, the defence refit and its guns' units, the war's
    /// record (`id` is the host's), the motion on the live sea (seeded by the number of units). Returns the id.
    #[allow(clippy::too_many_arguments)]
    pub fn make_ship(
        &mut self,
        w: &mut War,
        yard: &mut dyn ShipYard,
        d: &mut dyn Dice,
        id: u64,
        ty: &str,
        side: u8,
        x: f64,
        z: f64,
        yaw: f64,
    ) -> u64 {
        let mut parts = ShipParts::for_type(ty, side);
        let fit = refit_guns(&mut parts, ty, side);
        let ty: &'static str = match ty {
            "carrier" => "carrier",
            "freighter" => "freighter",
            _ => "battleship",
        };
        let (max, hp) = match ty {
            "carrier" => (6.0, 600.0),
            "freighter" => (5.0, 70.0),
            _ => (7.5, 420.0),
        };
        let range = if ty == "carrier" { 150.0 } else { 130.0 };
        // u.guns: hp 9, a cooldown each (dice in the guns' order), then each gun's defence unit
        let mut guns: Vec<ShipGun> = fit
            .iter()
            .map(|&(t, pos, yaw)| ShipGun {
                hp: 9.0,
                max: 9.0,
                dead: false,
                cd: rnd2(d, 1.0, 3.0),
                range,
                def_ty: t,
                pos,
                yaw,
            })
            .collect();
        for (i, g) in guns.iter_mut().enumerate() {
            let hp = yard.attach_gun(id, i, g.def_ty, side, g.pos, g.yaw, d);
            g.hp = hp;
            g.max = hp;
        }
        let mut turrets = Vec::new();
        if let crate::ships::Hull::Leviathan(t) = &parts.hull {
            for t in t {
                turrets.push(Turret { cd: rnd2(d, 2.0, 5.0), z: t.z, ry: t.ry });
            }
        }
        let p = seamotion::ship_params(parts.motion).expect("a ship's motion");
        let mo = ShipMotion::new(p, &self.sea, (w.units.len() as f64 + 1.0) * 31.0 + side as f64);
        let dims = parts.dims;
        w.units.push(Unit {
            id,
            ty: ty.to_string(),
            side,
            p: Vector3::new(x, 0.0, z),
            v: Vector3::default(),
            hp,
            hp_max: hp,
            dims: true,
            dims_l: dims.L,
            yaw,
            turrets,
            ..Default::default()
        });
        self.ships.push(NavalShip {
            id,
            ty,
            parts,
            mo,
            att: Att::default(),
            speed: 0.0,
            w: 0.0,
            max,
            guns,
            wake_t: 0.0,
            launch_t: 0.0,
            dmg: None,
            frame_p: None,
        });
        id
    }

    // ------------------------------------------------------------------ deck queries
    /// `W.deckY(x, z, skipSide = 0)`: the deck (and superstructure) height under (x, z) over any ship, else -1e9.
    pub fn deck_y(&self, w: &War, x: f64, z: f64, skip_side: u8) -> f64 {
        let mut best = -1e9;
        for s in &self.ships {
            let Some(u) = w.unit(s.id) else { continue };
            if u.sinking.is_some_and(|k| k > 4.0) || u.side == skip_side {
                continue;
            }
            if (x - u.p.x).abs() > 70.0 || (z - u.p.z).abs() > 70.0 {
                continue;
            }
            let [lx, lz] = to_local(u, x, z);
            let h = s.parts.local_deck(lx, lz);
            if h < -1e8 {
                continue;
            }
            let a = s.att;
            best = max(best, ship_point_y(u.p.y, a.heave, a.pitch, a.roll, lx, h, lz));
        }
        best
    }
    /// `W.shipAt(x, z)`: the first ship (in the war's order) whose reach covers (x, z).
    /// (`!(d < 70)`: a NaN distance is out of reach, as in the JS.)
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn ship_at(&self, w: &War, x: f64, z: f64) -> Option<u64> {
        for u in &w.units {
            if !u.dims {
                continue;
            }
            let Some(s) = self.ship(u.id) else { continue };
            if !((x - u.p.x).abs() < 70.0) || !((z - u.p.z).abs() < 70.0) {
                continue;
            }
            let [lx, lz] = to_local(u, x, z);
            let hw = match s.parts.half_w {
                Some(h) if h != 0.0 => h,
                _ => s.parts.dims.W / 2.0,
            };
            if lx.abs() < hw && lz.abs() < s.parts.dims.L / 2.0 + 4.0 {
                return Some(u.id);
            }
        }
        None
    }
    /// `W.surfVel(x, z)`: the deck's motion there (`vx`, `vz`, `w`, the centre, `vy` with heave, pitch and roll).
    pub fn surf_vel(&self, w: &War, x: f64, z: f64) -> Option<SurfVel> {
        let id = self.ship_at(w, x, z)?;
        let u = w.unit(id)?;
        if u.sinking.is_some_and(|k| k != 0.0 && !k.is_nan()) {
            return None; // (`u.sinking` is 0 on the frame she goes down: still a deck)
        }
        let s = self.ship(id)?;
        let a = s.att;
        let [lx, lz] = to_local(u, x, z);
        let h = max(0.0, s.parts.local_deck(lx, lz));
        Some(SurfVel {
            vx: u.v.x,
            vz: u.v.z,
            w: s.w,
            cx: u.p.x,
            cz: u.p.z,
            vy: u.v.y + ship_point_vy(a.v_heave, a.pitch, a.roll, a.v_pitch, a.v_roll, lx, h, lz),
        })
    }
    /// `W.deckAt(u, x, z)`: the deck height (dims.DECK) of ship `id` under (x, z), moving with the sea.
    pub fn deck_at(&self, w: &War, id: u64, x: f64, z: f64) -> Option<f64> {
        let u = w.unit(id)?;
        let s = self.ship(id)?;
        let [lx, lz] = to_local(u, x, z);
        let a = s.att;
        Some(ship_point_y(u.p.y, a.heave, a.pitch, a.roll, lx, s.parts.dims.DECK, lz))
    }

    // ------------------------------------------------------------------ the ships' phase of W.update
    /// `W.update`'s ships: every ship sails (`u._frameP` first), the hulls that overlap are shoved apart (never into
    /// land), then each deck's velocity is its displacement over the frame and the mesh is placed.
    pub fn update_ships(&mut self, w: &mut War, dt: f64, host: &mut dyn NavyHost, d: &mut dyn Dice) {
        let ids: Vec<u64> = w.units.iter().filter(|u| !u.ext && u.dims).map(|u| u.id).collect();
        for id in ids {
            let Some(si) = self.ships.iter().position(|s| s.id == id) else { continue };
            if w.unit(id).is_none() {
                continue;
            }
            let p = w.unit(id).unwrap().p;
            self.ships[si].frame_p = Some(p);
            self.sail_ship(w, si, dt, host, d);
        }
        self.finish_ships(w, dt, host);
    }

    /// The rest of the ships' phase after every ship has sailed: the shove, then each deck's velocity over the frame.
    pub fn finish_ships(&mut self, w: &mut War, dt: f64, host: &mut dyn NavyHost) {
        self.shove(w, dt, host);
        for u in w.units.iter_mut() {
            if u.ext || !u.dims {
                continue;
            }
            let Some(s) = self.ships.iter().find(|s| s.id == u.id) else { continue };
            let Some(fp) = s.frame_p else { continue };
            if dt > 0.0 {
                u.v = u.p.sub(fp).multiply_scalar(1.0 / dt);
            }
        }
    }

    /// Ships keep clear of each other: a gentle shove when two hulls would overlap (a hull is never shoved into land).
    pub fn shove(&mut self, w: &mut War, dt: f64, host: &mut dyn NavyHost) {
        let sh: Vec<usize> = (0..w.units.len())
            .filter(|&i| {
                let u = &w.units[i];
                u.dims && u.sinking.is_none() && !(u.sky.is_some() && u.p.y > 12.0)
            })
            .collect();
        for i in 0..sh.len() {
            for j in i + 1..sh.len() {
                let (a, b) = (&w.units[sh[i]], &w.units[sh[j]]);
                let dx = b.p.x - a.p.x;
                let dz = b.p.z - a.p.z;
                let mut dd = hypot2(dx, dz);
                if dd == 0.0 || dd.is_nan() {
                    dd = 1.0;
                }
                let la = self.ship(a.id).map_or(a.dims_l, |s| s.parts.dims.L);
                let lb = self.ship(b.id).map_or(b.dims_l, |s| s.parts.dims.L);
                let mn = (la + lb) * 0.42;
                if dd < mn {
                    let k = min(8.0, mn - dd) * dt / dd;
                    let (ax, az, bx, bz) = (a.p.x - dx * k, a.p.z - dz * k, b.p.x + dx * k, b.p.z + dz * k);
                    let a_ok = host.terrain_h(ax, az) < -3.0;
                    let b_ok = host.terrain_h(bx, bz) < -3.0;
                    if a_ok && b_ok {
                        w.units[sh[i]].p.x = ax;
                        w.units[sh[i]].p.z = az;
                        w.units[sh[j]].p.x = bx;
                        w.units[sh[j]].p.z = bz;
                    } else if a_ok {
                        w.units[sh[i]].p.x -= dx * k * 2.0;
                        w.units[sh[i]].p.z -= dz * k * 2.0;
                    } else if b_ok {
                        w.units[sh[j]].p.x += dx * k * 2.0;
                        w.units[sh[j]].p.z += dz * k * 2.0;
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ sailShip
    /// `hullFloor(u)`: the highest ground under the hull (sea 0), sampled along and across it.
    fn hull_floor(u: &Unit, host: &mut dyn NavyHost) -> f64 {
        let mut f = 0.0;
        for lz in [-55.0, -25.0, 0.0, 25.0, 55.0] {
            for lx in [-12.0, 0.0, 12.0] {
                let v = to_world(u, lx, 0.0, lz);
                f = max(f, host.terrain_h(v.x, v.z));
            }
        }
        f
    }

    /// `navalTick(u, dt)`: the damage model's frame (its dice: the war's `Math.random`), the feed for our carrier,
    /// flooding past the reserve sinks her (`checkShip`). Returns the model's state for the sail.
    fn naval_tick(&mut self, w: &mut War, si: usize, dt: f64, host: &mut dyn NavyHost, d: &mut dyn Dice) -> NavalState {
        let id = self.ships[si].id;
        let mine = w.unit(id).is_some_and(|u| u.side == 1);
        let n = self.ships[si].dmg.as_mut().unwrap();
        let ev = n.update(dt, d);
        let st = NavalState {
            speed_k: n.speed_k,
            steer_k: n.steer_k,
            jam: n.jam,
            list: n.list,
            trim: n.trim,
            settle: n.settle,
        };
        let sunk = n.sunk;
        for e in ev {
            if !mine {
                continue;
            }
            let name = "ALBATROSS"; // (u.name is never set: `u.name || 'ALBATROSS'`)
            match e {
                DmgEvent::Fire(_) => {
                    host.feed(&format!("{name}: FIRE ON BOARD  -  DAMAGE CONTROL PARTIES AWAY"), "bad")
                }
                DmgEvent::Holed(c) => host.feed(
                    &format!(
                        "{name}: HOLED {}  -  TAKING WATER",
                        if c == "fwd" {
                            "FORWARD"
                        } else if c == "aft" {
                            "AFT"
                        } else {
                            "AMIDSHIPS"
                        }
                    ),
                    "bad",
                ),
                DmgEvent::PlantOut(i) => {
                    host.feed(&format!("{name}: ENGINE ROOM {} OUT  -  SPEED REDUCED", i + 1), "bad")
                }
                DmgEvent::RudderJam(_) => host.feed(&format!("{name}: STEERING GEAR WRECKED  -  RUDDER JAMMED"), "bad"),
                DmgEvent::FireOut => host.feed(&format!("{name}: FIRE OUT"), "good"),
                DmgEvent::Sinking => {}
            }
        }
        if sunk && w.unit(id).is_some_and(|u| u.hp > 0.0) {
            w.unit_mut(id).unwrap().hp = 0.0;
            host.check_ship(w, id, d);
        }
        // (the fires' effects: not headless only; the renderer's)
        st
    }

    /// `sailShip(u, dt)` for the ship at `self.ships[si]`.
    pub fn sail_ship(&mut self, w: &mut War, si: usize, dt: f64, host: &mut dyn NavyHost, d: &mut dyn Dice) {
        let id = self.ships[si].id;
        // tickParts: SIM MODE's (the lifts and mounts move, no crowd on deck); in the browser the deck crew walk when the
        // camera is near and keep out of the player's and the taxiing jets' way
        if host.headless() {
            self.ships[si].parts.tick(dt, 1e9, None);
        } else {
            let wr: &War = w;
            let dist = host.parts_dist(wr, id);
            if host.crew_avoids(wr, id) {
                let h: &dyn NavyHost = host;
                let f = |x: f64, z: f64| h.crew_avoid(wr, id, x, z);
                let av = crate::deckcrew::Avoid { f: &f, soft: h.crew_avoid_soft(wr, id) };
                self.ships[si].parts.tick(dt, dist, Some(&av));
            } else {
                self.ships[si].parts.tick(dt, dist, None);
            }
        }
        if w.unit(id).unwrap().sky.is_some() {
            let (sinking, mut s) = {
                let u = w.unit(id).unwrap();
                (u.sinking, u.sky.clone().unwrap())
            };
            if sinking.is_some() && s.up && !s.fallen {
                s.falling = true;
                s.fallen = true;
                s.up = false; // killed in the air: it falls
            }
            w.unit_mut(id).unwrap().sky = Some(s.clone());
            if s.falling {
                self.sky_fall(w, si, dt, host, d);
                return;
            }
            if s.up && sinking.is_none() {
                self.fly_sky(w, si, dt, host, d);
                return;
            }
            if !s.up && !s.fallen && sinking.is_none() {
                self.sky_refit(w, si, dt, host, d);
            }
        }
        let deck = self.ships[si].parts.dims.DECK;
        let l = self.ships[si].parts.dims.L;
        if w.unit(id).unwrap().sinking.is_some() {
            // going down: list, settle, burn
            let ship = &mut self.ships[si];
            let u = w.unit_mut(id).unwrap();
            let k = u.sinking.unwrap() + dt;
            u.sinking = Some(k);
            ship.speed *= exp(-0.4 * dt);
            u.p.y = -k * 0.9;
            if d.random() < 0.08 {
                let lx = rnd2(d, -10.0, 10.0);
                let lz = rnd2(d, -40.0, 40.0);
                let _ = to_world(u, lx, deck, lz);
                let _size = rnd2(d, 1.2, 2.4); // fx.explode(..., rnd(1.2, 2.4), ...); boomAt
            }
            if k > 18.0 {
                u.gone = true;
            }
        }
        let mut tgt_yaw = w.unit(id).unwrap().yaw;
        let mut want = 0.0;
        let ns = if self.ships[si].dmg.is_some() && w.unit(id).unwrap().sinking.is_none() {
            Some(self.naval_tick(w, si, dt, host, d))
        } else {
            None
        };
        let ship = &mut self.ships[si];
        {
            let u = w.unit_mut(id).unwrap();
            if !u.path.is_empty() && u.sinking.is_none() {
                let [tx, tz] = u.path[0];
                let dd = hypot2(tx - u.p.x, tz - u.p.z);
                if dd < (if u.path.len() > 1 { 30.0 } else { 12.0 }) {
                    u.path.remove(0);
                } else {
                    tgt_yaw = atan2(-(tx - u.p.x), -(tz - u.p.z));
                    let last = u.path.len() == 1;
                    want = ship.max * (if last { clamp(dd / 80.0, 0.15, 1.0) } else { 1.0 });
                }
            }
            if let Some(ns) = ns {
                want *= ns.speed_k;
                if ns.jam != 0.0 {
                    tgt_yaw = u.yaw + ns.jam * 0.6; // a jammed rudder circles her
                }
            }
        }
        let u = w.unit_mut(id).unwrap();
        let turn = ang_diff(u.yaw, tgt_yaw);
        let rate = 0.09
            * clamp(ship.speed / 3.0, 0.3, 1.0)
            * ns.map_or(1.0, |ns| max(ns.steer_k, if ns.jam != 0.0 { 0.6 } else { 0.0 }));
        let w_t =
            if turn.abs() > 0.004 { jsmath::sign(turn) * min(rate, (2.0 * YAW_ACC * turn.abs()).sqrt()) } else { 0.0 };
        ship.w += clamp(w_t - ship.w, -YAW_ACC * dt, YAW_ACC * dt);
        u.yaw += ship.w * dt;
        if turn.abs() > 1.2 {
            want *= 0.35;
        }
        ship.speed += clamp(want - ship.speed, -0.6 * dt, 0.35 * dt);
        // never run aground: the bow along the heading and along the one she is turning onto; the hull never enters land
        let ahead = l / 2.0 + 6.0 + ship.speed * 5.0;
        let bx = u.p.x + fwd_x(u.yaw) * ahead;
        let bz = u.p.z + fwd_z(u.yaw) * ahead;
        let yaw_t = u.yaw + clamp(turn, -0.6, 0.6) * 0.5;
        let tx2 = u.p.x + fwd_x(yaw_t) * ahead;
        let tz2 = u.p.z + fwd_z(yaw_t) * ahead;
        if host.terrain_h(bx, bz) > -3.0 || host.terrain_h(tx2, tz2) > -3.0 {
            ship.speed = max(0.0, ship.speed - 2.0 * dt);
        }
        u.v = Vector3::new(fwd_x(u.yaw) * ship.speed, 0.0, fwd_z(u.yaw) * ship.speed);
        if ship.speed > 0.0 && host.terrain_h(u.p.x, u.p.z) < -3.0 {
            let nx = u.p.x + u.v.x * dt + fwd_x(u.yaw) * l * 0.4;
            let nz = u.p.z + u.v.z * dt + fwd_z(u.yaw) * l * 0.4;
            if host.terrain_h(nx, nz) > -3.0 {
                ship.speed = 0.0;
                u.v = Vector3::default();
            }
        }
        u.p = u.p.add_scaled_vector(u.v, dt);
        // heave, pitch and roll in the seaway at her position (and the list of a sinking ship); deckY uses the same
        ship.mo.step(&self.sea, dt, ship.speed, u.yaw, ship.w, Some((u.p.x, u.p.z)));
        let mo = &ship.mo;
        ship.att = Att {
            heave: mo.heave,
            pitch: mo.pitch,
            roll: mo.roll,
            v_heave: mo.v_heave,
            v_pitch: mo.v_pitch,
            v_roll: mo.v_roll,
        };
        if let Some(k) = u.sinking {
            ship.att.roll += min(0.35, k * 0.03) * (if u.side == 1 { 1.0 } else { -1.0 });
            ship.att.pitch -= min(0.12, k * 0.01);
        } else if let Some(ns) = ns {
            ship.att.roll += ns.list;
            ship.att.pitch += ns.trim;
            u.p.y = -ns.settle; // flooding: settled, listed, trimmed
        }
        // (placeShip; wakes: not headless; the dish and the lamp: the renderer's)
        // damage smoke: the more hurt, the more it burns
        let hurt = 1.0 - u.hp / u.hp_max;
        if hurt > 0.25 && d.random() < hurt * 0.5 && u.sinking.is_none() {
            let _ = (rnd2(d, -8.0, 8.0), rnd2(d, -40.0, 40.0)); // toWorld(u, rnd(-8, 8), DECK + 1, rnd(-40, 40)); fx.trail
        }
    }

    /// `flySky(u, dt)`: the SKY CARRIER flies like a building would.
    fn fly_sky(&mut self, w: &mut War, si: usize, dt: f64, host: &mut dyn NavyHost, d: &mut dyn Dice) {
        let id = self.ships[si].id;
        let time = w.time;
        let mut s: Sky = w.unit(id).unwrap().sky.clone().unwrap();
        s.spin = min(1.0, s.spin + dt * 0.25);
        // what the levers are asked to do: by the helmsman, or by the autopilot
        let (mut tel, mut helm, lift);
        if s.manual {
            tel = s.tel;
            helm = s.helm_in;
            lift = s.lift;
        } else {
            tel = 0.0;
            helm = 0.0;
            let (yaw, px, pz) = {
                let u = w.unit(id).unwrap();
                (u.yaw, u.p.x, u.p.z)
            };
            let hf = Self::hull_floor(w.unit(id).unwrap(), host);
            let t1 = host.terrain_h(px + fwd_x(yaw) * 120.0, pz + fwd_z(yaw) * 120.0);
            let t2 = host.terrain_h(px + fwd_x(yaw) * 220.0, pz + fwd_z(yaw) * 220.0);
            let ahead = max(max(hf, t1), t2);
            let ship = &self.ships[si];
            let u = w.unit_mut(id).unwrap();
            let alt = if !u.path.is_empty() {
                max(SKY.cruise, ahead + 40.0)
            } else {
                max(s.hold, if ahead > 0.5 { ahead + 30.0 } else { 0.0 })
            };
            if !u.path.is_empty() {
                let [tx, tz] = u.path[0];
                let dd = hypot2(tx - u.p.x, tz - u.p.z);
                if dd < 25.0 && ship.speed < 2.0 {
                    u.path.remove(0);
                    s.hold = u.p.y;
                } else {
                    let turn = ang_diff(u.yaw, atan2(-(tx - u.p.x), -(tz - u.p.z)));
                    helm = clamp(turn * 3.0, -1.0, 1.0);
                    tel = clamp(dd / 260.0, 0.0, 1.0) * (if turn.abs() > 0.8 { 0.3 } else { 1.0 });
                }
            }
            lift = clamp((alt - u.p.y) * 0.06 - s.vy * 0.25, -1.0, 1.0);
        }
        // heavy levers: they travel slowly to where they are pushed
        s.tel_v = lever(s.tel_v, tel, 0.25, dt);
        s.helm_v = lever(s.helm_v, helm, 0.4, dt);
        s.lift_v = lever(s.lift_v, lift, 0.5, dt);
        // and the ship follows them slower still
        let ship = &mut self.ships[si];
        let v_want = s.tel_v * SKY.vmax;
        ship.speed += clamp(v_want - ship.speed, -SKY.dec * dt, SKY.acc * dt);
        let accel = ship.speed - s.last_v.unwrap_or(ship.speed);
        s.last_v = Some(ship.speed);
        s.yaw_rate += clamp(
            s.helm_v * SKY.yaw * clamp(0.35 + ship.speed / 8.0, 0.35, 1.0) - s.yaw_rate,
            -SKY.yaw_acc * dt,
            SKY.yaw_acc * dt,
        );
        {
            let u = w.unit_mut(id).unwrap();
            u.yaw += s.yaw_rate * dt;
            ship.w = s.yaw_rate;
            s.vy += clamp(s.lift_v * SKY.climb - s.vy, -SKY.v_acc * dt, SKY.v_acc * dt);
            u.v = Vector3::new(fwd_x(u.yaw) * ship.speed, s.vy, fwd_z(u.yaw) * ship.speed);
            u.p.x += u.v.x * dt;
            u.p.z += u.v.z * dt;
            u.p.y += s.vy * dt;
        }
        // ground and sea: the hull bottom is 4 m under the waterline mark; over land it scrapes
        let floor = Self::hull_floor(w.unit(id).unwrap(), host);
        let min_y = if floor > 0.5 { floor + 4.5 } else { 0.0 };
        let mut check = false;
        {
            let u = w.unit_mut(id).unwrap();
            if u.p.y < min_y {
                let hit = max(-s.vy, ship.speed * 0.3);
                u.p.y = min_y;
                if s.vy < 0.0 {
                    s.vy = 0.0;
                }
                if floor > 0.5 && hit > 0.6 {
                    s.scrape_t -= dt;
                    ship.speed *= exp(-0.6 * dt);
                    if s.scrape_t <= 0.0 {
                        s.scrape_t = 0.25;
                        u.hp -= hit * 1.5;
                        u.last_hit = Some(time);
                        let _ = (rnd2(d, -12.0, 12.0), rnd2(d, -50.0, 50.0)); // toWorld(u, rnd(-12, 12), -3, rnd(-50, 50)); impact, explode, boom
                        if u.side == 1 && d.random() < 0.2 {
                            host.feed("THE ALBATROSS IS SCRAPING THE GROUND  -  MORE LIFT", "bad");
                        }
                        check = true;
                    }
                }
            }
            if u.p.y > SKY.ceil {
                u.p.y = SKY.ceil;
                s.vy = min(0.0, s.vy);
            }
        }
        if check {
            w.unit_mut(id).unwrap().sky = Some(s.clone());
            host.check_ship(w, id, d);
            s = w.unit(id).unwrap().sky.clone().unwrap();
        }
        let ship = &mut self.ships[si];
        // a little tilt: nose down when it speeds up, bank into turns, a slow heave
        s.pitch +=
            (clamp(-accel / dt * 0.05, -0.05, 0.05) + sin(time * 0.31) * 0.004 - s.pitch) * (1.0 - exp(-1.2 * dt));
        s.roll += (clamp(s.yaw_rate * ship.speed * 0.05, -0.06, 0.06) + sin(time * 0.23 + 1.0) * 0.005 - s.roll)
            * (1.0 - exp(-1.0 * dt));
        ship.att = Att { heave: 0.0, pitch: s.pitch, roll: s.roll, v_heave: 0.0, v_pitch: 0.0, v_roll: 0.0 };
        w.unit_mut(id).unwrap().sky = Some(s);
        self.sky_visuals(w, si, dt, host, d);
        let u = w.unit(id).unwrap();
        let hurt = 1.0 - u.hp / u.hp_max;
        if hurt > 0.25 && d.random() < hurt * 0.5 {
            let _ = (rnd2(d, -8.0, 8.0), rnd2(d, -40.0, 40.0)); // toWorld(u, rnd(-8, 8), DECK + 1, rnd(-40, 40)); fx.trail
        }
    }

    /// `skyVisuals(u, dt)`: the downwash spray's dice (drawn even in SIM MODE: the effects proxy takes every call), and
    /// the wake timer.
    fn sky_visuals(&mut self, w: &mut War, si: usize, dt: f64, host: &mut dyn NavyHost, d: &mut dyn Dice) {
        let id = self.ships[si].id;
        let mut s = w.unit(id).unwrap().sky.clone().unwrap();
        s.wash_t = Some(
            match s.wash_t {
                Some(v) if v != 0.0 && !v.is_nan() => v,
                _ => 0.0,
            } - dt,
        );
        let (py, speed) = (w.unit(id).unwrap().p.y, self.ships[si].speed);
        if s.wash_t.unwrap() <= 0.0 && py < 60.0 {
            s.wash_t = Some(0.08);
            let k = 1.0 - py / 60.0;
            for [sd, z] in FAN_POS {
                let v = to_world(w.unit(id).unwrap(), sd * (CARRIER.W * 0.42 + 17.0), 0.0, z);
                let gy = max(host.terrain_h(v.x, v.z), 0.0);
                let wet = gy <= 0.05;
                for _ in 0..3 {
                    if d.random() < k {
                        let _a = rnd(d, 6.283, None);
                        let _sp = rnd2(d, 10.0, 20.0) * k + 4.0;
                        if wet {
                            let _ = (rnd2(d, 0.5, 3.0), rnd2(d, 0.8, 1.5));
                        } else {
                            let _ = (rnd2(d, 0.5, 2.5), rnd2(d, 1.0, 1.8));
                        }
                    }
                }
                if wet && d.random() < 0.15 * k {
                    // fx.water.add(...)
                }
            }
        }
        w.unit_mut(id).unwrap().sky = Some(s);
        let ship = &mut self.ships[si];
        if py < 1.0 && speed > 0.8 {
            ship.wake_t -= dt;
            if ship.wake_t <= 0.0 {
                ship.wake_t = 0.3; // fx.wake
            }
        }
    }

    /// `skyFall(u, dt)`: shot down in the air, the fans die and it falls.
    fn sky_fall(&mut self, w: &mut War, si: usize, dt: f64, host: &mut dyn NavyHost, d: &mut dyn Dice) {
        let id = self.ships[si].id;
        let ship = &mut self.ships[si];
        {
            let u = w.unit_mut(id).unwrap();
            let s = u.sky.as_mut().unwrap();
            s.vy -= 9.8 * dt * 0.6;
            u.v.y = s.vy;
            u.p.y += s.vy * dt;
            u.p.x += u.v.x * dt;
            u.p.z += u.v.z * dt;
            u.v = u.v.multiply_scalar(exp(-0.3 * dt));
            s.roll += dt * 0.08;
            s.pitch += dt * 0.03;
            ship.att.heave = 0.0;
            ship.att.pitch = s.pitch;
            ship.att.roll = s.roll;
        }
        if d.random() < 0.5 {
            let _ = (rnd2(d, -12.0, 12.0), rnd2(d, -50.0, 50.0)); // toWorld(u, rnd(-12, 12), CARRIER.DECK, rnd(-50, 50)); trail, spawn
        }
        let floor = Self::hull_floor(w.unit(id).unwrap(), host);
        let u = w.unit_mut(id).unwrap();
        if u.p.y <= max(0.0, floor + 4.0) {
            u.sky.as_mut().unwrap().falling = false;
            if floor > 0.5 {
                u.gone = true; // explode, boom, scene.remove
            } else {
                u.p.y = 0.0; // splash, explode, boom
            }
        }
    }

    /// `skyRefit(u, dt)`: the 24 s refit (the outriggers fold out in the last 8 s; welding sparks).
    fn sky_refit(&mut self, w: &mut War, si: usize, dt: f64, host: &mut dyn NavyHost, d: &mut dyn Dice) {
        let id = self.ships[si].id;
        let ship = &mut self.ships[si];
        let u = w.unit_mut(id).unwrap();
        ship.speed *= exp(-0.5 * dt);
        u.path.clear();
        let s = u.sky.as_mut().unwrap();
        s.refit -= dt;
        // (the fans' fold-out: k = clamp(1 - refit / 8, 0, 1); the renderer's)
        if d.random() < 0.3 {
            let _ = (rnd2(d, -12.0, 12.0), rnd2(d, -50.0, 50.0)); // toWorld(u, rnd(-12, 12), DECK + 1, rnd(-50, 50))
            let _ = (rnd2(d, -3.0, 3.0), rnd2(d, 2.0, 5.0), rnd2(d, -3.0, 3.0)); // fx.add.spawn's velocity: welding sparks
        }
        if s.refit <= 0.0 {
            s.up = true;
            s.hold = 40.0;
            host.feed("SKY CARRIER ALBATROSS  -  LIFT FANS ONLINE  -  TAKE THE HELM FROM THE DECK (TAB)", "good");
        }
    }
}

/// What navalTick hands the sail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavalState {
    pub speed_k: f64,
    pub steer_k: f64,
    pub jam: f64,
    pub list: f64,
    pub trim: f64,
    pub settle: f64,
}

/// `W.surfVel`'s answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfVel {
    pub vx: f64,
    pub vz: f64,
    pub w: f64,
    pub cx: f64,
    pub cz: f64,
    pub vy: f64,
}

// ------------------------------------------------------------------------------------------------ the defence's half
/// A host without anything the defence asks of it: `attach` of a ship's gun reads none of it.
struct NoEnv;
impl ngc_war::defence::brain::DefenceEnv for NoEnv {
    fn time(&self) -> f64 {
        unreachable!("attach of a ship gun reads no time")
    }
    fn terrain_h(&self, _x: f64, _z: f64) -> f64 {
        unreachable!("attach of a ship gun does not seat it")
    }
    fn player(&self) -> Option<ngc_war::defence::brain::PlayerView> {
        None
    }
    fn shoot(&mut self, _: &str, _: u8, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64) {}
    fn damage(&mut self, _: ngc_war::defence::brain::Hit, _: f64, _: u8) {}
    fn hurt_player(&mut self, _: f64, _: &str) {}
    fn has_hit_test(&self) -> bool {
        false
    }
    fn hit_test(&mut self, _: f64, _: f64, _: f64, _: u8, _: f64) -> Option<ngc_war::defence::brain::Hit> {
        None
    }
    fn fx(&self) -> Option<ngc_war::defence::cm::FxEnv> {
        None
    }
    fn track(&self, _: ngc_war::defence::brain::FoeKey) -> Option<(Vector3, Vector3)> {
        None
    }
    fn down(&self, _: ngc_war::defence::brain::FoeKey) -> Option<bool> {
        None
    }
}

/// [`ShipYard`] over the war's defence (`W.defence`): each gun gets a `DefUnit` on its mount's pose (the root at the
/// mount, turned to its yaw; the hull is its parent, posed as the ship moves), ids from `next_id`.
pub struct DefenceYard<'a> {
    pub defence: &'a mut ngc_war::defence::brain::Defence,
    pub next_id: &'a mut u64,
}
impl ShipYard for DefenceYard<'_> {
    fn attach_gun(
        &mut self,
        _ship: u64,
        _gun: usize,
        ty: &'static str,
        side: u8,
        pos: Vector3,
        yaw: f64,
        d: &mut dyn Dice,
    ) -> f64 {
        use ngc_core::three::Quaternion;
        let id = *self.next_id;
        *self.next_id += 1;
        let mut u = ngc_war::defence::brain::DefUnit::new(id, ty, side);
        u.set_root(pos, Quaternion::from_euler(Euler::new(0.0, yaw, 0.0, Order::XYZ)));
        self.defence.attach(&NoEnv, u, true, true, (0.0, 0.0), None, d).0
    }
}

impl Navy {
    /// [`Navy::make_ship`] with the war's own defence (`W.defence`, unit ids from `W.next_def`).
    #[allow(clippy::too_many_arguments)]
    pub fn make_ship_in(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        id: u64,
        ty: &str,
        side: u8,
        x: f64,
        z: f64,
        yaw: f64,
    ) -> u64 {
        let mut def = std::mem::replace(&mut w.defence, ngc_war::defence::brain::Defence::new());
        let mut next = w.next_def;
        let r =
            self.make_ship(w, &mut DefenceYard { defence: &mut def, next_id: &mut next }, d, id, ty, side, x, z, yaw);
        w.defence = def;
        w.next_def = next;
        r
    }
}
