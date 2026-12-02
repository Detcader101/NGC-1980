//! units/groundwar/groundwar.js: the ground war in the game, its simulation side. groundsim's battles wired into the
//! war: what the machines and the Marines see and shoot of the outside world (the player, AA sites, aircraft low over
//! an island: [`WarHooks`]), the war's rounds and blasts into the ground units ([`GroundWar::seg_hit`],
//! [`GroundWar::blast`]), landings (the transports' sticks become STRIDERs and Marines as they come off the ramp), the
//! squads' proxies in the war (capture, the gunships' targets, expansion), the enemy commander's ground plans (RW-7s
//! over the sea, seized MBTs by landing craft: [`GroundWar::think`], the LCACs), a hot LZ, casevac, and the feed.
//!
//! **Not here (the renderer's):** the views (STRIDER / RW-7 / MBT / Marine models, the LCAC, the carried man's pose),
//! sound, the grenades drawn in flight, the fog of war's visibility flags. The effects' DICE are here: the renderer's
//! particle spawns evaluate `rnd()` even headless, so [`GroundWar::effects`] draws them in the JS order.
//!
//! What it reads and writes of the war is [`GwWar`] (war.js's `W`, the rotary module's LZ choice, the sea lanes, the
//! feed); a landing's stick of figures is [`Stick`] (the rotary module's `squad.js`).

use std::fmt::Debug;

use ngc_core::jsmath::{atan2, cos, hypot2, hypot3, max, min, sin};

use super::casevac::{Casevac, CvIsland, CvPlayer, CvWorld};
use super::groundsim::{GroundSim, GsHooks, GsKind, GsProj, GsTarget, rw_hurt};
use crate::dice::Dice;
use crate::runaway::sandbox::{Ev, SbEvent};
use crate::runaway::squadai::{KnowId, OrdMap, Order, OrderType};

const PI: f64 = std::f64::consts::PI;
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
#[inline]
fn or(x: f64, d: f64) -> f64 {
    if x != 0.0 && !x.is_nan() { x } else { d }
}

/// `GW_T`
pub mod gw_t {
    pub const HOVER_AT: f64 = 240.0;
    pub const HOVER_COST: f64 = 32.0;
    pub const HOVER_GAP: f64 = 70.0;
    pub const MBT_AT: f64 = 540.0;
    pub const MBT_COST: f64 = 55.0;
    pub const MBT_GAP: f64 = 150.0;
    pub const DECK_RATE: f64 = 0.12;
    pub const STRIDERS: usize = 8;
    pub const SQUAD: usize = 4;
    pub const CAP_RW: f64 = 12.0;
    pub const CAP_MAR: f64 = 9.0;
    pub const RICH_R: f64 = 120.0;
    pub const RICH_MAX: f64 = 14.0;
}
/// `WAR_AMMO[kind]`: the war's rounds as ground-war ammunition.
pub fn war_ammo(kind: &str) -> &'static str {
    match kind {
        "ciws" | "flak" => "hmg",
        "jb" => "cannon20",
        "rocket" | "aam" | "bomb" => "ffar",
        "shell" => "mbt120",
        _ => "m60",
    }
}
/// `WAR_HP[kind] ?? 60`
pub fn war_hp(kind: &str) -> f64 {
    match kind {
        "b" => 60.0,
        "ciws" => 80.0,
        "jb" => 150.0,
        "rocket" | "aam" => 300.0,
        "bomb" | "shell" => 600.0,
        "flak" => 50.0,
        _ => 60.0,
    }
}
const SURN: [&str; 24] = [
    "RIVERA",
    "KOWALSKI",
    "JACKSON",
    "NGUYEN",
    "MURPHY",
    "GARCIA",
    "WASHINGTON",
    "OLSEN",
    "DELGADO",
    "BROOKS",
    "HARRIS",
    "SCHULTZ",
    "TAYLOR",
    "MARTINEZ",
    "COLLINS",
    "REYES",
    "MORGAN",
    "BAKER",
    "WILLIAMS",
    "NOVAK",
    "PRICE",
    "HAYES",
    "ORTIZ",
    "FLETCHER",
];
/// `nameOf(role, id)`: a rank and a name for a man.
pub fn name_of(role: &str, id: u64) -> String {
    let rank = match role {
        "sl" => "SGT",
        "tl" => "CPL",
        "ar" | "gren" | "mg" => "LCPL",
        "aar" => "PFC",
        "doc" => "HM3",
        _ => "PFC",
    };
    format!("{rank} {}", SURN[((id * 7 + 3) % 24) as usize])
}

// ------------------------------------------------------------------------------------------------- the war
/// An island's pad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GwPad {
    pub x: f64,
    pub z: f64,
    pub h: f64,
    pub r: f64,
}
/// A structure on an island (the ground war uses the AA sites and where buildings stand).
#[derive(Clone, Debug, PartialEq)]
pub struct GwStruct {
    /// the war's object (the ground war names it `'w' + n` the first time it shows it to a squad AI)
    pub token: u64,
    pub kind: String,
    pub side: u8,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dead: bool,
    pub building: bool,
}
/// An island as the ground war reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct GwIsland {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub owner: u8,
    pub cave: bool,
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub pad: GwPad,
    pub structs: Vec<GwStruct>,
}
/// A war unit the ground war sees (`W.units`: an aircraft or vehicle with a position).
#[derive(Clone, Debug, PartialEq)]
pub struct GwUnit {
    pub token: u64,
    pub side: u8,
    pub ground: bool,
    pub dims: bool,
    pub p: [f64; 3],
    pub v: [f64; 3],
    pub dead: bool,
    pub dying: bool,
    /// `u.r` (undefined: None)
    pub r: Option<f64>,
}
/// The player (`ctx.player()`).
#[derive(Clone, Debug, PartialEq)]
pub struct GwPlayer {
    pub alive: bool,
    pub in_cave: bool,
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub landed: bool,
    /// 'foot' | 'ground' | anything else (in the air)
    pub kind: String,
    /// `P.craft === 'heli'` (casevac)
    pub heli: bool,
    pub detect: Option<f64>,
    pub hit_r: Option<f64>,
}
/// The KRAKEN as the ground war's launch point reads her.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GwCarrier {
    pub p: [f64; 3],
    pub yaw: f64,
    /// `c.sinking === undefined`
    pub afloat: bool,
    /// `c.sky && c.sky.up`
    pub sky_up: bool,
}
/// A transport on its way to an island (the LZ re-pick: a CH-46 or MV-22 in transit).
#[derive(Clone, Debug, PartialEq)]
pub struct GwTransport {
    pub token: u64,
    pub side: u8,
    /// 'ch46' | 'mv22'
    pub kind: String,
    /// the island it is going to (an index)
    pub target: usize,
    pub p: [f64; 3],
    pub lz: [f64; 2],
    pub hot_checked: Option<usize>,
}
/// An LZ (`chooseLZ`'s answer).
#[derive(Clone, Debug, PartialEq)]
pub struct Lz {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub hdg: f64,
}

/// war.js's `W` (and the context's player, feed, sea lanes, the rotary module's LZ choice) as the ground war uses it.
pub trait GwWar {
    fn time(&self) -> f64;
    fn islands(&self) -> &[GwIsland];
    /// `W.units` with a position (in their order)
    fn units(&self) -> Vec<GwUnit>;
    fn player(&self) -> GwPlayer;
    fn terrain_h(&self, x: f64, z: f64) -> f64;
    /// rotary.js's `groundY`: `max(terrainH(x, z), 0, W.deckY(x, z))` (a stick's figures stand on it)
    fn ground_y(&mut self, x: f64, z: f64) -> f64 {
        ngc_core::jsmath::max(self.terrain_h(x, z), 0.0)
    }
    /// `W.E.mat`
    fn enemy_mat(&self) -> f64;
    fn set_enemy_mat(&mut self, v: f64);
    /// `W.spendable(side)` (None: the war has none: `E.mat`)
    fn spendable(&mut self, side: u8) -> Option<f64>;
    /// `!W.allow || W.allow(side, kind)`
    fn allow(&mut self, side: u8, kind: &str) -> bool;
    /// `W.aliveAA(I)`
    fn alive_aa(&mut self, isle: usize) -> f64;
    fn enemy_carrier(&self) -> Option<GwCarrier>;
    /// `nav.nearestWater(x, z)`
    fn nearest_water(&mut self, x: f64, z: f64) -> [f64; 2];
    /// `nav.path(x0, z0, x1, z1)`
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<[f64; 2]>;
    /// `W.damage(s, dmg, 2)` on an island's structure
    fn damage_struct(&mut self, isle: usize, k: usize, dmg: f64);
    /// `W.damage(u, dmg, 2)` on a war unit
    fn damage_unit(&mut self, token: u64, dmg: f64);
    /// `ctx.hurtPlayer(a, why, at, dir, kind)`
    fn hurt_player(&mut self, a: f64, why: &str, at: [f64; 3], dir: [f64; 3], kind: &str);
    /// `W.blast(x, y, z, r, dmg, side, noGround)`
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, no_ground: bool);
    fn feed(&mut self, text: String, kind: &'static str);
    fn add_score(&mut self, n: f64);
    /// `W.rotary` is there (the LZ re-pick runs)
    fn has_rotary(&self) -> bool {
        false
    }
    /// the transports in transit (`u.rot.AI.phase === 'transit'`, not deployed, not dying, with a target)
    fn transports(&mut self) -> Vec<GwTransport> {
        Vec::new()
    }
    fn set_hot_checked(&mut self, _token: u64, _n: usize) {}
    fn set_lz(&mut self, _token: u64, _lz: Lz) {}
    /// `W.rotary.chooseLZ({ pad, structs: I.structs }, FOOT[kind], offs)`
    fn choose_lz(&mut self, _pad: [f64; 3], _isle: usize, _kind: &str, _offs: &[f64]) -> Option<Lz> {
        None
    }
    /// `W.techMod(1, 'medic')`
    fn medic(&self) -> f64 {
        1.0
    }
    /// the ALBATROSS for casevac: (position, sinking)
    fn carrier(&self) -> Option<([f64; 3], bool)> {
        None
    }
    /// a transport's fate (stowed, lost)
    fn fate(&self, _token: u64) -> (bool, bool) {
        (false, false)
    }
    /// `W.units.push(P)` (makeProxy): the war's record of a new squad proxy, its id (None: the war keeps no records;
    /// the ground war numbers its proxies itself). The record follows the proxy: [`super::onwar`].
    fn add_proxy(&mut self, _side: u8, _isle: usize) -> Option<u64> {
        None
    }
}

/// A figure of a stick filing off a transport (`Q.figs[k]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Fig {
    /// 'aboard' | 'queue' | 'path' | 'run' | 'gone' | ...
    pub st: String,
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    /// `F.gw`: taken by the ground war
    pub gw: bool,
}
/// A transport's stick (the rotary module's `squad.js`).
pub trait Stick: Debug {
    /// `Q.update(dt, W.time)`
    /// (`ground`: rotary.js's `groundY`, the figures stand on it; the figures' own dice from `d`)
    fn update(&mut self, dt: f64, t: f64, ground: &mut dyn FnMut(f64, f64) -> f64, d: &mut dyn Dice);
    fn figs(&self) -> Vec<Fig>;
    /// the figure becomes a fighting unit: `F.gw = true; F.st = 'gone'` (its view is the unit's now)
    fn take(&mut self, k: usize);
    /// the Osprey's cabin: the figures past `keep` are gone
    fn trim(&mut self, keep: usize);
    /// `Q.killAll()`
    fn kill_all(&mut self);
    /// `Q.dispose()`
    fn dispose(&mut self);
}

// ------------------------------------------------------------------------------------------------- the ground war's own
/// A landed group's stand-in in the war (`type: 'squad'`): capture, the gunships' targets, expansion.
#[derive(Clone, Debug, PartialEq)]
pub struct Proxy {
    pub id: u64,
    pub side: u8,
    pub p: [f64; 3],
    pub hp: f64,
    pub hp_max: f64,
    pub r: f64,
    /// `P.target` (the island)
    pub target: usize,
    pub landed: bool,
    pub cap_time: f64,
    pub members: Vec<u64>,
    /// the squads: (battle, squad id, a Marine squad)
    pub squads: Vec<(usize, String, bool)>,
    pub wiped: bool,
    pub captured: bool,
    pub home: usize,
    pub formed: bool,
    pub holding: Option<bool>,
}
impl Proxy {
    /// `P.dead` (the war reads it)
    pub fn dead(&self) -> bool {
        self.wiped
    }
    /// `P.dead = true` (war.js stands the old troops down when the island flips): ours stay and hold
    pub fn set_dead(&mut self) {
        if !self.wiped {
            self.captured = true;
        }
    }
}
/// A transport's stick coming off onto an island.
#[derive(Debug)]
pub struct Landing {
    /// the transport (a war unit)
    pub transport: u64,
    pub stick: Box<dyn Stick>,
    pub side: u8,
    pub isle: usize,
    pub b: usize,
    pub proxy: u64,
    pub units: Vec<u64>,
    pub n: usize,
    pub trimmed: bool,
    pub formed: bool,
    /// `L.curS` (the squad being filled)
    pub cur_s: Option<String>,
}
/// A beach (`beachOf`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beach {
    pub sc: f64,
    pub a: f64,
    pub land: [f64; 2],
    pub edge: [f64; 2],
    pub sea: [f64; 2],
}
/// A landing craft with a seized MBT (`L`).
#[derive(Clone, Debug, PartialEq)]
pub struct Lcac {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub v: f64,
    pub route: Vec<[f64; 2]>,
    pub beach: Beach,
    pub isle: usize,
    pub ty: &'static str,
    /// 'run' | 'beach' | 'ramp' | 'back' | 'home'
    pub phase: &'static str,
    pub t: f64,
    pub ramp: f64,
    pub lift: f64,
    pub prop: f64,
    pub i: usize,
    pub mbt: Option<u64>,
}
/// A kill / casualty tally for the feed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub striders: f64,
    pub kia: f64,
    pub wia: f64,
    pub t: f64,
}

/// `createGroundWar(ctx)`.
#[derive(Debug)]
pub struct GroundWar {
    pub sim: GroundSim,
    pub cv: Casevac,
    pub proxies: Vec<Proxy>,
    pub landings: Vec<Landing>,
    pub lcacs: Vec<Lcac>,
    pub hover_t: f64,
    pub mbt_t: f64,
    pub player_fired_t: f64,
    pub bank: f64,
    /// `GW.kills` (island -> tally, in insertion order)
    pub kills: OrdMap<usize, Tally>,
    pub god_player: bool,
    /// `GW.lzT` (undefined until the first frame)
    pub lz_t: Option<f64>,
    /// `u.idleT` of the hover tanks
    pub idle: OrdMap<u64, f64>,
    /// `careT`, `noteT`: when each message was last said
    pub care_t: OrdMap<String, f64>,
    pub note_t: OrdMap<String, f64>,
    /// `idOf`: the war's objects named for the squad AIs ('w' + n)
    pub sid: OrdMap<u64, String>,
    pub sid_n: u64,
    pub next_proxy: u64,
    /// `ctx.ear` (the camera / listener)
    pub ear: [f64; 3],
}

/// `segPoint(a, b, p)`: (the parameter of the closest point, its distance)
fn seg_point(a: [f64; 3], b: [f64; 3], p: [f64; 3]) -> (f64, f64) {
    let (sx, sy, sz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let l2 = or(sx * sx + sy * sy + sz * sz, 1e-9);
    let k = clamp(((p[0] - a[0]) * sx + (p[1] - a[1]) * sy + (p[2] - a[2]) * sz) / l2, 0.0, 1.0);
    (k, hypot3(a[0] + sx * k - p[0], a[1] + sy * k - p[1], a[2] + sz * k - p[2]))
}

/// What a RUNAWAY round hits outside the ground war (`extSeg`'s best: its `apply`).
#[derive(Clone, Debug, PartialEq)]
enum ExtHit {
    Player { a: f64, why: &'static str, ammo: &'static str, dir: [f64; 3] },
    Struct { isle: usize, k: usize, dmg: f64 },
    Unit { token: u64, dmg: f64 },
}

/// The ground war's hooks into groundsim during a step: the war answers them (`targetsFor`, `extSeg`, `extBlast`,
/// casevac's `patients`).
pub struct WarHooks<'a> {
    pub w: &'a mut dyn GwWar,
    pub sid: &'a mut OrdMap<u64, String>,
    pub sid_n: &'a mut u64,
    pub player_fired_t: f64,
    pub god_player: bool,
    pending: Option<ExtHit>,
}
impl WarHooks<'_> {
    fn id_of(&mut self, token: u64) -> KnowId {
        if let Some(s) = self.sid.get(&token) {
            return KnowId::Snd(s.clone());
        }
        let s = format!("w{}", *self.sid_n);
        *self.sid_n += 1;
        self.sid.set(token, s.clone());
        KnowId::Snd(s)
    }
}
impl GsHooks for WarHooks<'_> {
    fn has_targets_for(&self) -> bool {
        true
    }
    fn targets_for(&mut self, isle_id: u64, side: u8) -> Vec<GsTarget> {
        let isle = self.w.islands().iter().position(|i| i.id == isle_id).unwrap();
        let i = self.w.islands()[isle].clone();
        let mut out = Vec::new();
        let tgt = |id: KnowId, side: u8, kind: &str, x: f64, y: f64, z: f64, h: f64, alive: bool| GsTarget {
            id,
            side,
            kind: kind.into(),
            x,
            y,
            z,
            vx: None,
            vz: None,
            h,
            alive,
            firing: Some(99.0),
            cover: Some(0.0),
        };
        if side == 2 {
            let p = self.w.player();
            let th = self.w.terrain_h(p.pos[0], p.pos[2]);
            if p.alive && !p.in_cave && hypot2(p.pos[0] - i.x, p.pos[2] - i.z) < i.r + 260.0 && !(p.landed && th < 0.0)
            {
                let k = if p.kind == "foot" {
                    "inf"
                } else if p.kind == "ground" {
                    "vehicle"
                } else {
                    "air"
                };
                let gy = max(th, 0.0);
                let agl = p.pos[1] - gy;
                if k != "air" || agl < 110.0 {
                    let kind = if k == "air" && agl < 4.0 && p.landed { "vehicle" } else { k };
                    out.push(GsTarget {
                        id: KnowId::Snd("player".into()),
                        side: 1,
                        kind: kind.into(),
                        x: p.pos[0],
                        y: if k == "air" { p.pos[1] - 1.5 } else { gy },
                        z: p.pos[2],
                        vx: Some(p.vel[0]),
                        vz: Some(p.vel[2]),
                        h: if k == "inf" { 1.7 } else { 3.0 },
                        alive: true,
                        firing: Some(self.player_fired_t),
                        cover: Some(if k == "inf" { 1.0 - p.detect.unwrap_or(1.0) } else { 0.0 }),
                    });
                }
            }
            for s in &i.structs {
                if s.kind == "aa" && s.side == 1 {
                    let id = self.id_of(s.token);
                    out.push(tgt(id, 1, "vehicle", s.x, s.y, s.z, 3.0, !s.dead && !s.building));
                }
            }
            for u in self.w.units() {
                if u.side != 1 || u.ground || u.dims || u.dead || u.dying {
                    continue;
                }
                if hypot2(u.p[0] - i.x, u.p[2] - i.z) > i.r + 220.0 {
                    continue;
                }
                let agl = u.p[1] - max(self.w.terrain_h(u.p[0], u.p[2]), 0.0);
                if agl > 120.0 {
                    continue;
                }
                let id = self.id_of(u.token);
                out.push(GsTarget {
                    id,
                    side: 1,
                    kind: if agl < 5.0 { "vehicle" } else { "air" }.into(),
                    x: u.p[0],
                    y: if agl < 5.0 { u.p[1] - agl } else { u.p[1] - 1.5 },
                    z: u.p[2],
                    vx: Some(u.v[0]),
                    vz: Some(u.v[2]),
                    h: 4.0,
                    alive: true,
                    firing: Some(99.0),
                    cover: Some(0.0),
                });
            }
        } else {
            for s in &i.structs {
                if s.kind == "aa" && s.side == 2 {
                    let id = self.id_of(s.token);
                    out.push(tgt(id, 2, "aa", s.x, s.y, s.z, 3.0, !s.dead && !s.building));
                }
            }
        }
        out
    }
    fn has_ext_seg(&self) -> bool {
        true
    }
    fn ext_seg(&mut self, p: &GsProj, a: [f64; 3], b: [f64; 3], isle: Option<usize>) -> Option<f64> {
        let mut best: Option<(f64, ExtHit)> = None;
        let h = rw_hurt(p.ammo).or_else(|| rw_hurt("xm7")).unwrap();
        let pl = self.w.player();
        if pl.alive && !pl.in_cave && !self.god_player {
            let (k, d) = seg_point(a, b, pl.pos);
            let r = or(pl.hit_r.unwrap_or(0.0), 2.6);
            if d < r && best.as_ref().is_none_or(|x| k < x.0) {
                let why = if p.ammo == "coil120" {
                    "COILGUN"
                } else if p.ammo.starts_with("mbt") {
                    "TANK FIRE"
                } else {
                    "STRIDER FIRE"
                };
                let a = if pl.kind == "air" { h[3] } else { h[1] };
                best = Some((k, ExtHit::Player { a, why, ammo: p.ammo, dir: [p.vx, p.vy, p.vz] }));
            }
        }
        let (mx, mz) = ((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0);
        if let Some(ii) = isle {
            let structs = self.w.islands()[ii].structs.clone();
            for (k2, s) in structs.iter().enumerate() {
                if s.kind == "aa" && s.side == 1 && !s.dead {
                    let (k, d) = seg_point(a, b, [s.x, s.y + 1.6, s.z]);
                    if d < 2.6 && best.as_ref().is_none_or(|x| k < x.0) {
                        best = Some((k, ExtHit::Struct { isle: ii, k: k2, dmg: h[1] }));
                    }
                }
            }
        }
        for u in self.w.units() {
            if u.side != 1 || u.ground || u.dims || u.dead || u.dying {
                continue;
            }
            if (u.p[0] - mx).abs() > 90.0 || (u.p[2] - mz).abs() > 90.0 {
                continue;
            }
            let (k, d) = seg_point(a, b, u.p);
            if d < or(u.r.unwrap_or(0.0), 4.0) * 0.6 && best.as_ref().is_none_or(|x| k < x.0) {
                best = Some((k, ExtHit::Unit { token: u.token, dmg: h[2] }));
            }
        }
        let (t, e) = best?;
        self.pending = Some(e);
        Some(t)
    }
    fn ext_apply(&mut self, x: f64, y: f64, z: f64) {
        match self.pending.take() {
            Some(ExtHit::Player { a, why, ammo, dir }) => self.w.hurt_player(a, why, [x, y, z], dir, ammo),
            Some(ExtHit::Struct { isle, k, dmg }) => self.w.damage_struct(isle, k, dmg),
            Some(ExtHit::Unit { token, dmg }) => self.w.damage_unit(token, dmg),
            None => {}
        }
    }
    fn has_ext_blast(&self) -> bool {
        true
    }
    fn ext_blast(&mut self, x: f64, y: f64, z: f64, r: f64, power: f64, side: u8) {
        self.w.blast(x, y, z, r, 4.0 * power, side, true);
    }
    fn has_patients(&self) -> bool {
        true
    }
    // (CV.patients(B): the player's own Marine as a patient: the infantry port's; none here)
    fn patients(&mut self, _island: u64) {}
}

/// `rnd(a, b)`: a die whose value only the renderer's particles would use.
fn rnd(dice: &mut dyn Dice) {
    dice.random();
}

impl GroundWar {
    pub fn new(sim: GroundSim, ear: [f64; 3]) -> GroundWar {
        GroundWar {
            sim,
            cv: Casevac::new(),
            proxies: Vec::new(),
            landings: Vec::new(),
            lcacs: Vec::new(),
            hover_t: gw_t::HOVER_AT,
            mbt_t: gw_t::MBT_AT,
            player_fired_t: 99.0,
            bank: 0.0,
            kills: OrdMap::default(),
            god_player: false,
            lz_t: None,
            idle: OrdMap::default(),
            care_t: OrdMap::default(),
            note_t: OrdMap::default(),
            sid: OrdMap::default(),
            sid_n: 1,
            next_proxy: 1,
            ear,
        }
    }
    fn isle_of(&self, w: &dyn GwWar, gs_isle: usize) -> usize {
        let id = self.sim.islands[gs_isle].id;
        w.islands().iter().position(|i| i.id == id).unwrap()
    }
    /// groundsim's island index of a war island
    fn gs_isle(&self, w: &dyn GwWar, isle: usize) -> usize {
        let id = w.islands()[isle].id;
        self.sim.islands.iter().position(|i| i.id == id).unwrap()
    }
    fn battle_of(&mut self, w: &dyn GwWar, isle: usize) -> usize {
        let k = self.gs_isle(w, isle);
        self.sim.battle(k)
    }
    fn near(&self, x: f64, z: f64, r: f64) -> bool {
        hypot2(x - self.ear[0], z - self.ear[2]) < r
    }
    fn unit_isle(&self, w: &dyn GwWar, b: Option<usize>) -> Option<usize> {
        b.map(|b| self.isle_of(w, self.sim.battles[b].isle))
    }

    // --------------------------------------------------------------------------------------------- feed
    /// `note(I, text, kind)`: a message once in 30 s.
    fn note(&mut self, w: &mut dyn GwWar, isle: usize, text: &str, kind: &'static str) {
        let name = w.islands()[isle].name.clone();
        let k = format!("{name}{text}");
        if self.note_t.get(&k).copied().unwrap_or(-99.0) > w.time() - 30.0 {
            return;
        }
        self.note_t.set(k, w.time());
        w.feed(format!("{name}: {text}"), kind);
    }
    /// `tally(I, what)`
    fn tally(&mut self, isle: Option<usize>, what: u8) {
        let Some(i) = isle else { return };
        let mut k = self.kills.get(&i).copied().unwrap_or_default();
        match what {
            0 => k.striders += 1.0,
            1 => k.kia += 1.0,
            _ => k.wia += 1.0,
        }
        self.kills.set(i, k);
    }
    /// `flushTallies(dt)`
    fn flush_tallies(&mut self, w: &mut dyn GwWar, dt: f64) {
        let keys: Vec<usize> = self.kills.0.iter().map(|(k, _)| *k).collect();
        for i in keys {
            let mut k = *self.kills.get(&i).unwrap();
            k.t += dt;
            self.kills.set(i, k);
            if k.t < 6.0 {
                continue;
            }
            let name = w.islands()[i].name.clone();
            if k.striders != 0.0 {
                let s = if k.striders > 1.0 { "S" } else { "" };
                w.feed(format!("{name}: {} STRIDER{s} DOWN", k.striders), "good");
            }
            if k.kia != 0.0 || k.wia != 0.0 {
                w.feed(format!("{name}: MARINES TAKING CASUALTIES  -  {} KILLED, {} WOUNDED", k.kia, k.wia), "bad");
            }
            self.kills.delete(&i);
        }
    }
    /// `careNews(evs)`: what casualty care says near the listener.
    fn care_news(&mut self, w: &mut dyn GwWar, evs: &[SbEvent]) {
        for e in evs {
            let (Some(x), Some(z)) = (e.num("x"), e.num("z")) else { continue };
            let d = hypot2(x - self.ear[0], z - self.ear[2]);
            let id = e.num("id");
            let key = format!("{}{}", e.e, id.map_or(String::new(), ngc_core::jsutil::js_num_str));
            let name_of_id = |gs: &GroundSim, id: Option<f64>| -> Option<String> {
                id.and_then(|i| gs.units.iter().find(|u| u.id as f64 == i))
                    .and_then(|u| u.mar.as_ref().and_then(|m| m.name.clone()))
            };
            let who = name_of_id(&self.sim, id).unwrap_or_else(|| "MARINE".into());
            let ext = e.f.iter().any(|(k, v)| *k == "ext" && matches!(v, Ev::B(true)));
            let s = |k: &str| {
                e.f.iter()
                    .find(|(a, _)| *a == k)
                    .and_then(|(_, v)| if let Ev::S(s) = v { Some(s.clone()) } else { None })
            };
            let (txt, r, gap, kind): (String, f64, f64, &'static str) = match e.e {
                // (the callout is heard on foot, not over a rotor: the player's Marine is the infantry port's)
                "medic" if !ext => {
                    let to = name_of_id(&self.sim, e.num("to")).unwrap_or_else(|| "A CASUALTY".into());
                    (format!("CORPSMAN MOVING TO {to}"), 90.0, 10.0, "good")
                }
                "medic" => ("\"HANG ON, I GOT YOU\"  -  THE CORPSMAN IS COMING TO YOU".into(), 1e9, 10.0, "good"),
                "treat" => {
                    let label = s("label").unwrap_or_default();
                    if ext {
                        let tm = e.f.iter().find(|(a, _)| *a == "time").map_or(String::new(), |(_, v)| match v {
                            Ev::N(x) => ngc_core::jsutil::js_num_str(*x),
                            Ev::S(s) => s.clone(),
                            _ => String::new(),
                        });
                        (format!("CORPSMAN: {label} ({tm} S)  -  STAY STILL"), 1e9, 2.0, "good")
                    } else {
                        let medic = if who == "MARINE" {
                            "CORPSMAN".to_string()
                        } else {
                            name_of_id(&self.sim, e.num("medic")).unwrap_or_else(|| "CORPSMAN".into())
                        };
                        (format!("{medic}: {label}"), 40.0, 2.0, "good")
                    }
                }
                "rtd" => (format!("{who} IS BACK ON HIS FEET"), 120.0, 10.0, "good"),
                "fragDropped" => (format!("{who}: GRENADE!  -  HE DROPPED IT LIVE"), 90.0, 3.0, "bad"),
                "drag" => {
                    let a = name_of_id(&self.sim, id).unwrap_or_else(|| "A MARINE".into());
                    let b = name_of_id(&self.sim, e.num("to")).unwrap_or_else(|| "A CASUALTY".into());
                    (format!("{a} DRAGGING {b} TO THE CCP"), 80.0, 10.0, "good")
                }
                _ => continue,
            };
            if d > r || self.care_t.get(&key).copied().unwrap_or(-99.0) > w.time() - gap {
                continue;
            }
            self.care_t.set(key, w.time());
            w.feed(txt, kind);
        }
    }

    // --------------------------------------------------------------------------------------------- squads in the war
    /// `makeProxy(side, I)`
    fn make_proxy(&mut self, w: &mut dyn GwWar, side: u8, isle: usize) -> u64 {
        // (`W.units.push(P)`: the war's record of it, and its name there; a war without records numbers them here)
        let id = w.add_proxy(side, isle).unwrap_or_else(|| {
            self.next_proxy += 1;
            self.next_proxy - 1
        });
        let i = &w.islands()[isle];
        self.proxies.push(Proxy {
            id,
            side,
            p: [i.pad.x, i.pad.h + 1.0, i.pad.z],
            hp: 1.0,
            hp_max: 1.0,
            r: 7.0,
            target: isle,
            landed: false,
            cap_time: if side == 2 { gw_t::CAP_RW } else { gw_t::CAP_MAR },
            members: Vec::new(),
            squads: Vec::new(),
            wiped: false,
            captured: false,
            home: isle,
            formed: false,
            holding: None,
        });
        id
    }
    fn proxy_mut(&mut self, id: u64) -> Option<&mut Proxy> {
        self.proxies.iter_mut().find(|p| p.id == id)
    }
    /// `contested(I, side)`: a foe able near the pad.
    fn contested(&self, w: &dyn GwWar, isle: usize, side: u8) -> bool {
        let pad = w.islands()[isle].pad;
        self.sim.units.iter().any(|u| {
            u.alive
                && u.side != side
                && (u.kind != GsKind::Marine || u.mar().able)
                && hypot2(u.x - pad.x, u.z - pad.z) < 70.0
        })
    }
    /// `GW.contested(I)`: both sides fighting on the island.
    pub fn contested_both(&self, w: &dyn GwWar, isle: usize) -> bool {
        let s1 = self.sim.units.iter().any(|u| {
            u.alive && u.side == 1 && u.mar.as_ref().is_some_and(|m| m.able) && self.unit_isle(w, u.b) == Some(isle)
        });
        let s2 = self.sim.units.iter().any(|u| u.alive && u.side == 2 && self.unit_isle(w, u.b) == Some(isle));
        s1 && s2
    }
    /// `GW.presence(I, side)`: the side's able units in the island's battle.
    pub fn presence(&self, w: &dyn GwWar, isle: usize, side: u8) -> f64 {
        self.sim
            .units
            .iter()
            .filter(|u| {
                u.alive
                    && u.side == side
                    && (u.kind != GsKind::Marine || u.mar().able)
                    && self.unit_isle(w, u.b) == Some(isle)
            })
            .count() as f64
    }
    /// `GW.presence(I, side)` by the island's id (`I.id`: war.js's islands are groundsim's).
    pub fn presence_id(&self, isle_id: u64, side: u8) -> f64 {
        self.sim
            .units
            .iter()
            .filter(|u| {
                u.alive
                    && u.side == side
                    && (u.kind != GsKind::Marine || u.mar().able)
                    && u.b.is_some_and(|b| self.sim.islands[self.sim.battles[b].isle].id == isle_id)
            })
            .count() as f64
    }
    /// `updateProxies()`
    fn update_proxies(&mut self, w: &mut dyn GwWar) {
        let mut i = self.proxies.len();
        while i > 0 {
            i -= 1;
            let isle = self.proxies[i].home;
            let up: Vec<usize> = self.proxies[i]
                .members
                .iter()
                .filter_map(|id| self.sim.ix(*id))
                .filter(|&k| {
                    let u = &self.sim.units[k];
                    u.alive && (u.kind != GsKind::Marine || u.mar().able)
                })
                .collect();
            if self.proxies[i].formed && up.is_empty() {
                let p = self.proxies.remove(i);
                if p.side == 1 {
                    self.note(w, isle, "MARINE SQUAD WIPED OUT", "bad");
                } else {
                    let name = w.islands()[isle].name.clone();
                    w.feed(format!("{name}: ENEMY LANDING PARTY DESTROYED"), "good");
                    w.add_score(300.0);
                }
                continue;
            }
            if !up.is_empty() {
                let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
                for &k in &up {
                    let u = &self.sim.units[k];
                    x += u.x;
                    y += u.y;
                    z += u.z;
                }
                let n = up.len() as f64;
                self.proxies[i].p = [x / n, y / n + 1.0, z / n];
            }
            let n = max(1.0, up.len() as f64);
            let i0 = w.islands()[isle].clone();
            let p = &self.proxies[i];
            let on_pad = up
                .iter()
                .filter(|&&k| {
                    let u = &self.sim.units[k];
                    let veh = u.rw.as_ref().is_some_and(|r| r.vehicle);
                    hypot2(u.x - i0.pad.x, u.z - i0.pad.z)
                        < i0.pad.r
                            + (if veh {
                                if p.landed { 75.0 } else { 55.0 }
                            } else if p.landed {
                                18.0
                            } else {
                                12.0
                            })
                })
                .count() as f64;
            let side = p.side;
            let landed = p.formed
                && i0.owner != side
                && on_pad >= min(2.0, up.len() as f64)
                && !self.contested(w, isle, side)
                && !(i0.kind == "hq" && side == 2)
                && !(i0.cave && side == 1);
            let p = &mut self.proxies[i];
            p.hp = n;
            p.hp_max = n;
            p.target = isle;
            p.landed = landed;
            let own = i0.owner == side;
            if Some(own) != p.holding {
                p.holding = Some(own);
                let squads = p.squads.clone();
                for (b, sq, marines) in squads {
                    let o = if own {
                        Order::at(OrderType::Defend, i0.pad.x, i0.pad.z, Some(if marines { 20.0 } else { 30.0 }))
                    } else {
                        Order::at(OrderType::Take, i0.pad.x, i0.pad.z, Some(30.0))
                    };
                    self.sim.order(b, &sq, marines, o);
                }
            }
        }
    }
    /// `attachProxy(u, I)`: armour arriving on its own joins the island's landing party, or becomes one.
    pub fn attach_proxy(&mut self, w: &mut dyn GwWar, unit: u64, isle: usize) {
        let k = self.sim.ix(unit).unwrap();
        let side = self.sim.units[k].side;
        let pid = match self.proxies.iter().find(|p| p.home == isle && p.side == side && !p.wiped) {
            Some(p) => p.id,
            None => {
                let id = self.make_proxy(w, side, isle);
                let own = w.islands()[isle].owner == side;
                let p = self.proxy_mut(id).unwrap();
                p.formed = true;
                p.holding = Some(own);
                id
            }
        };
        let sq = self.sim.units[k].squad.clone();
        let b = self.sim.units[k].b;
        let p = self.proxy_mut(pid).unwrap();
        if !p.members.contains(&unit) {
            p.members.push(unit);
        }
        if let (Some(s), Some(b)) = (sq, b)
            && !p.squads.iter().any(|x| x.1 == s)
        {
            p.squads.push((b, s, false));
        }
    }

    // --------------------------------------------------------------------------------------------- landings
    /// `GW.landing(u, U, side, I)`: a transport's stick coming off onto an island; the proxy's id. `ch46`: a Sea
    /// Knight with its AI (casevac takes the island's wounded home: [`Casevac::landing`]).
    pub fn landing(
        &mut self,
        w: &mut dyn GwWar,
        transport: u64,
        stick: Box<dyn Stick>,
        side: u8,
        isle: usize,
        ch46: bool,
    ) -> u64 {
        let p = self.make_proxy(w, side, isle);
        let b = self.battle_of(w, isle);
        self.landings.push(Landing {
            transport,
            stick,
            side,
            isle,
            b,
            proxy: p,
            units: Vec::new(),
            n: 0,
            trimmed: false,
            formed: false,
            cur_s: None,
        });
        if side == 2 {
            self.note(w, isle, "ENEMY LANDING  -  STRIDERS ON THE GROUND", "bad");
        }
        if side == 1 && ch46 {
            let name = w.islands()[isle].name.clone();
            self.cv.landing(transport, w.islands()[isle].id, &name);
        }
        p
    }
    /// `updateLandings(dt)`
    fn update_landings(&mut self, w: &mut dyn GwWar, dt: f64, dice: &mut dyn Dice) {
        let mut i = self.landings.len();
        while i > 0 {
            i -= 1;
            let t = w.time();
            self.landings[i].stick.update(dt, t, &mut |x, z| w.ground_y(x, z), dice);
            let mut pending = 0;
            if self.landings[i].side == 2 && !self.landings[i].trimmed {
                self.landings[i].trimmed = true;
                self.landings[i].stick.trim(gw_t::STRIDERS);
            }
            let figs = self.landings[i].stick.figs();
            let nfigs = figs.len();
            for (fk, f) in figs.iter().enumerate() {
                if f.st == "aboard" || f.st == "queue" || f.st == "path" {
                    pending += 1;
                    continue;
                }
                if f.st != "run" || f.gw {
                    continue;
                }
                self.landings[i].stick.take(fk);
                let k = self.landings[i].n;
                self.landings[i].n += 1;
                let (side, isle, b) = (self.landings[i].side, self.landings[i].isle, self.landings[i].b);
                let i0 = w.islands()[isle].clone();
                let unit = if side == 2 {
                    let tag = format!("R{}-{:0>3}", i0.id, ngc_core::jsutil::js_num_str(self.sim.next_id as f64));
                    self.sim.add_strider(Some(b), f.x, f.z, f.yaw, k.is_multiple_of(gw_t::SQUAD), Some(tag))
                } else {
                    // the last man off a Sea Knight is the squad's Navy corpsman
                    let role = if k >= 5 && k == nfigs - 1 {
                        "doc"
                    } else {
                        ["sl", "tl", "ar", "aar", "gren"][if k == 0 { 0 } else { 1 + ((k - 1) % 4) }]
                    };
                    let name = name_of(role, self.sim.next_id);
                    self.sim.add_marine(Some(b), role, f.x, f.z, f.yaw, Some(k as f64), Some(name))
                };
                self.landings[i].units.push(unit);
                let pid = self.landings[i].proxy;
                if let Some(p) = self.proxy_mut(pid) {
                    p.members.push(unit);
                }
                let order = if i0.owner == side {
                    Order::at(OrderType::Defend, i0.pad.x, i0.pad.z, Some(25.0))
                } else {
                    Order::at(OrderType::Take, i0.pad.x, i0.pad.z, Some(30.0))
                };
                if side == 2 {
                    if k.is_multiple_of(gw_t::SQUAD) {
                        let s = self.sim.squad_rw(b, &[unit], order);
                        self.landings[i].cur_s = Some(s.clone());
                        if let Some(p) = self.proxy_mut(pid) {
                            p.squads.push((b, s, false));
                        }
                    } else {
                        let s = self.landings[i].cur_s.clone().unwrap();
                        self.sim.battles[b].rw.add_member(&s, unit);
                        let uk = self.sim.ix(unit).unwrap();
                        self.sim.units[uk].squad = Some(s);
                    }
                } else if self.landings[i].cur_s.is_none() {
                    let s = self.sim.squad_marines(b, &[unit], order);
                    self.landings[i].cur_s = Some(s.clone());
                    if let Some(p) = self.proxy_mut(pid) {
                        p.squads.push((b, s, true));
                    }
                } else {
                    let s = self.landings[i].cur_s.clone().unwrap();
                    let GroundSim { battles, units, .. } = &mut self.sim;
                    battles[b].mar.add_member(&s, unit, units);
                    let uk = self.sim.ix(unit).unwrap();
                    self.sim.units[uk].squad = Some(s);
                }
                let own = i0.owner == side;
                if let Some(p) = self.proxy_mut(pid) {
                    p.formed = true;
                    p.holding = Some(own);
                }
            }
            let (_, lost) = w.fate(self.landings[i].transport);
            if lost && pending > 0 {
                self.landings[i].stick.kill_all();
                pending = 0;
            }
            if pending == 0 && !self.landings[i].formed {
                self.landings[i].formed = true;
                if self.landings[i].units.is_empty() {
                    let pid = self.landings[i].proxy;
                    if let Some(j) = self.proxies.iter().position(|p| p.id == pid) {
                        self.proxies[j].wiped = true;
                        self.proxies.remove(j);
                    }
                }
                self.landings[i].stick.dispose();
                self.landings.remove(i);
            }
        }
    }
    /// `GW.hotLZ(I, side, foot, chooseLZ)`: a transport going to a hot island puts down away from the fighting.
    pub fn hot_lz(&mut self, w: &mut dyn GwWar, isle: usize, side: u8, kind: &str) -> Option<Lz> {
        let i0 = w.islands()[isle].clone();
        let foes: Vec<(f64, f64)> = self
            .sim
            .units
            .iter()
            .filter(|u| {
                u.alive
                    && u.side != side
                    && (u.kind != GsKind::Marine || u.mar().able)
                    && hypot2(u.x - i0.x, u.z - i0.z) < i0.r + 60.0
            })
            .map(|u| (u.x, u.z))
            .collect();
        if foes.is_empty() {
            return None;
        }
        let (mut sx, mut sz) = (0.0, 0.0);
        for f in &foes {
            sx += f.0;
        }
        for f in &foes {
            sz += f.1;
        }
        let (ex, ez) = (sx / foes.len() as f64, sz / foes.len() as f64);
        let mut best: Option<(f64, f64, f64)> = None;
        let mut bs = -1e9;
        for k in 0..16 {
            for f in [0.3, 0.45, 0.6] {
                let a = k as f64 / 16.0 * PI * 2.0;
                let x = i0.x + cos(a) * i0.r * f;
                let z = i0.z + sin(a) * i0.r * f;
                let h = w.terrain_h(x, z);
                if h < 1.5 {
                    continue;
                }
                let mut rough: f64 = 0.0;
                for j in 0..6 {
                    let jf = j as f64;
                    rough = max(rough, (w.terrain_h(x + cos(jf) * 8.0, z + sin(jf) * 8.0) - h).abs());
                }
                if rough > 2.5 {
                    continue;
                }
                let mut d = f64::INFINITY;
                for fo in &foes {
                    d = min(d, hypot2(fo.0 - x, fo.1 - z));
                }
                let s = min(d, 160.0)
                    - rough * 8.0
                    - hypot2(x - ex, z - ez) * 0.0
                    - hypot2(x - i0.pad.x, z - i0.pad.z) * 0.15;
                if s > bs {
                    bs = s;
                    best = Some((x, z, h));
                }
            }
        }
        let (x, z, h) = best?;
        w.choose_lz([x, h, z], isle, kind, &[0.0, 5.0, 9.0, 13.0])
    }
    /// `GW.addSquad(side, I, n, x, z, { order, yaw })` (tests, debug): a squad straight onto an island; the proxy's id.
    #[allow(clippy::too_many_arguments)]
    pub fn add_squad(
        &mut self,
        w: &mut dyn GwWar,
        side: u8,
        isle: usize,
        n: usize,
        x: f64,
        z: f64,
        order: Option<Order>,
        yaw: f64,
    ) -> u64 {
        let b = self.battle_of(w, isle);
        let pid = self.make_proxy(w, side, isle);
        let i0 = w.islands()[isle].clone();
        let mut units = Vec::new();
        for k in 0..n {
            let (a, r) = (k as f64 * 2.4, 2.0 + k as f64 * 0.9);
            let (ux, uz) = (x + cos(a) * r, z + sin(a) * r);
            let role = if k >= 5 && k == n - 1 {
                "doc"
            } else {
                ["sl", "tl", "ar", "aar", "gren"][if k == 0 { 0 } else { 1 + ((k - 1) % 4) }]
            };
            units.push(if side == 2 {
                let tag = format!("R{}-{}", i0.id, self.sim.next_id);
                self.sim.add_strider(Some(b), ux, uz, yaw, k.is_multiple_of(gw_t::SQUAD), Some(tag))
            } else {
                let name = name_of(role, self.sim.next_id);
                self.sim.add_marine(Some(b), role, ux, uz, yaw, Some(k as f64), Some(name))
            });
        }
        let order = order.unwrap_or_else(|| {
            if i0.owner == side {
                Order::at(OrderType::Defend, i0.pad.x, i0.pad.z, Some(25.0))
            } else {
                Order::at(OrderType::Take, i0.pad.x, i0.pad.z, Some(30.0))
            }
        });
        let mut squads = Vec::new();
        if side == 2 {
            let mut k = 0;
            while k < units.len() {
                let end = (k + gw_t::SQUAD).min(units.len());
                squads.push((b, self.sim.squad_rw(b, &units[k..end], order.clone()), false));
                k += gw_t::SQUAD;
            }
        } else {
            squads.push((b, self.sim.squad_marines(b, &units, order), true));
        }
        let own = i0.owner == side;
        let p = self.proxy_mut(pid).unwrap();
        p.squads.extend(squads);
        p.members.extend(units);
        p.formed = true;
        p.holding = Some(own);
        pid
    }

    // --------------------------------------------------------------------------------------------- the commander's ground plans
    /// `launchPoint()`: off the KRAKEN, or the water off IRONHOLD.
    fn launch_point(&self, w: &mut dyn GwWar) -> [f64; 2] {
        if let Some(c) = w.enemy_carrier()
            && c.afloat
            && !c.sky_up
        {
            return [c.p[0] + cos(c.yaw) * 30.0, c.p[2] - sin(c.yaw) * 30.0];
        }
        let i = w.islands().iter().find(|i| i.name == "IRONHOLD").unwrap().clone();
        w.nearest_water(i.x - 160.0, i.z + 160.0)
    }
    /// `beachOf(I, fx, fz)`: a real beach on the island, on the side facing (fx, fz) if there is one.
    pub fn beach_of(w: &dyn GwWar, isle: usize, fx: f64, fz: f64) -> Option<Beach> {
        let i = &w.islands()[isle];
        let a0 = atan2(fz - i.z, fx - i.x);
        let p = |a: f64, r: f64| [i.x + cos(a) * r, i.z + sin(a) * r];
        let hh = |a: f64, r: f64| {
            let q = p(a, r);
            w.terrain_h(q[0], q[1])
        };
        let mut best: Option<Beach> = None;
        for k in 0..32 {
            let a = k as f64 / 32.0 * PI * 2.0;
            let mut shore = None;
            let mut r = i.r + 40.0;
            while r > 10.0 {
                if hh(a, r) > 0.3 {
                    shore = Some(r);
                    break;
                }
                r -= 2.0;
            }
            let Some(shore) = shore else { continue };
            let (sea1, sea2, land1, land2) =
                (hh(a, shore + 8.0), hh(a, shore + 16.0), hh(a, shore - 10.0), hh(a, shore - 20.0));
            let steep = max(0.0, -4.5 - sea1) + max(0.0, land1 - 6.0);
            let da = atan2(sin(a - a0), cos(a - a0)).abs();
            let [lx, lz] = p(a, shore - 12.0);
            let sc = (land2 - sea2) / 36.0 * 12.0
                + steep * 0.8
                + da * 1.6
                + max(0.0, land2 - 8.0) * 0.3
                + (if i.structs.iter().any(|s| hypot2(s.x - lx, s.z - lz) < 18.0) { 20.0 } else { 0.0 });
            if best.is_none_or(|b| sc < b.sc) {
                best = Some(Beach { sc, a, land: [lx, lz], edge: p(a, shore + 4.0), sea: p(a, shore + 50.0) });
            }
        }
        best
    }
    /// `seaRoute(x0, z0, I)`: the sea lanes to the beach's offing, then onto the beach.
    fn sea_route(w: &mut dyn GwWar, x0: f64, z0: f64, isle: usize) -> Option<(Vec<[f64; 2]>, Beach)> {
        let b = Self::beach_of(w, isle, x0, z0)?;
        let mut r = w.path(x0, z0, b.sea[0], b.sea[1]);
        r.push(b.sea);
        r.push(b.edge);
        r.push(b.land);
        Some((r, b))
    }
    /// `pickGroundTarget(armour)`: a fight to reinforce, a landing party short of its pad, (armour) a garrison.
    fn pick_ground_target(&self, w: &mut dyn GwWar, armour: bool) -> Option<usize> {
        let (mut best, mut bs) = (None, -1e9);
        for k in 0..w.islands().len() {
            let i = w.islands()[k].clone();
            if i.cave && i.owner != 2 {
                continue;
            }
            let rw = self.presence(w, k, 2);
            let mar = self.presence(w, k, 1);
            let mut s = -1e9;
            if rw != 0.0 && mar != 0.0 {
                s = 100.0 + mar * 3.0 - rw;
            } else if mar != 0.0 && i.owner == 2 {
                s = 80.0 + mar * 3.0;
            } else if rw != 0.0 && i.owner != 2 {
                s = 40.0 - rw;
            } else if armour && i.owner == 1 && !i.cave && mar != 0.0 && w.alive_aa(k) == 0.0 {
                s = 30.0 - mar;
            } else if armour && i.owner == 2 && !i.cave {
                let mut dmin = 1e9;
                for j in w.islands() {
                    if j.owner == 1 {
                        dmin = min(dmin, hypot2(j.x - i.x, j.z - i.z));
                    }
                }
                let held =
                    self.sim.units.iter().any(|u| {
                        u.alive && u.rw.as_ref().is_some_and(|r| r.vehicle) && self.unit_isle(w, u.b) == Some(k)
                    });
                s = 10.0 - dmin / 100.0 - (if held { 30.0 } else { 0.0 });
            }
            if s > bs {
                bs = s;
                best = Some(k);
            }
        }
        if bs > -1e8 { best } else { None }
    }
    fn hold_or_take(w: &dyn GwWar, isle: usize) -> Order {
        let i = &w.islands()[isle];
        let ty = if i.owner == 2 { OrderType::Defend } else { OrderType::Take };
        Order::at(ty, i.pad.x, i.pad.z, Some(30.0))
    }
    /// `GW.launchHover(I)`: an RW-7 over the sea to a beach of the island; the unit's id.
    pub fn launch_hover(&mut self, w: &mut dyn GwWar, isle: usize) -> Option<u64> {
        let [x0, z0] = self.launch_point(w);
        let (route, _) = Self::sea_route(w, x0, z0, isle)?;
        let tag = format!("RW7-{}", self.sim.next_id);
        let u = self.sim.add_hover(None, x0, z0, atan2(-(route[0][0] - x0), -(route[0][1] - z0)), Some(tag));
        let b = self.battle_of(w, isle);
        let o = Self::hold_or_take(w, isle);
        self.sim.transit(u, route, b, Some(o));
        Some(u)
    }
    /// `GW.launchMBT(I, type)`: a landing craft with a seized MBT.
    pub fn launch_mbt(&mut self, w: &mut dyn GwWar, isle: usize, ty: &'static str) -> bool {
        let [x0, z0] = self.launch_point(w);
        let Some((route, beach)) = Self::sea_route(w, x0, z0, isle) else { return false };
        let yaw = atan2(-(route[0][0] - x0), -(route[0][1] - z0));
        let r = route[..route.len() - 2].to_vec();
        self.lcacs.push(Lcac {
            x: x0,
            z: z0,
            yaw,
            v: 0.0,
            route: r,
            beach,
            isle,
            ty,
            phase: "run",
            t: 0.0,
            ramp: 0.0,
            lift: 1.0,
            prop: 1.0,
            i: 0,
            mbt: None,
        });
        true
    }
    /// `updateLCACs(dt)`
    fn update_lcacs(&mut self, w: &mut dyn GwWar, dt: f64, dice: &mut dyn Dice) {
        let mut i = self.lcacs.len();
        while i > 0 {
            i -= 1;
            self.lcacs[i].t += dt;
            let mut tgt: Option<[f64; 2]> = None;
            let mut want = 0.0;
            let ph = self.lcacs[i].phase;
            if ph == "run" || ph == "home" {
                let l = &mut self.lcacs[i];
                while l.i < l.route.len() - 1 && hypot2(l.route[l.i][0] - l.x, l.route[l.i][1] - l.z) < 30.0 {
                    l.i += 1;
                }
                let [tx, tz] = l.route[l.i];
                tgt = Some([tx, tz]);
                let d = hypot2(tx - l.x, tz - l.z);
                let last = l.i == l.route.len() - 1;
                want = if last { min(20.0, 3.0 + d * 0.25) } else { 20.0 };
                if l.phase == "run" && last && d < 10.0 {
                    l.phase = "beach";
                    l.t = 0.0;
                }
                if l.phase == "home" && last && d < 30.0 {
                    self.lcacs.remove(i);
                    continue;
                }
            } else if ph == "beach" {
                let l = &self.lcacs[i];
                tgt = Some(l.beach.land);
                want = 6.0;
                let (bx, bz) = (l.x - sin(l.yaw) * 12.0, l.z - cos(l.yaw) * 12.0);
                if (w.terrain_h(l.x, l.z) > -0.3 && w.terrain_h(bx, bz) > 1.0)
                    || w.terrain_h(bx, bz) > 4.0
                    || l.t > 40.0
                {
                    let l = &mut self.lcacs[i];
                    l.phase = "ramp";
                    l.t = 0.0;
                }
            } else if ph == "ramp" {
                want = 0.0;
                {
                    let l = &mut self.lcacs[i];
                    l.ramp = min(1.0, l.ramp + dt / 4.0);
                }
                if self.lcacs[i].ramp >= 1.0 && self.lcacs[i].mbt.is_none() {
                    // the MBT drives off: the model leaves the deck and becomes the unit
                    let l = self.lcacs[i].clone();
                    let (fx, fz) = (-sin(l.yaw), -cos(l.yaw));
                    let mut sd = 13.0;
                    while sd < 34.0 && w.terrain_h(l.x + fx * sd, l.z + fz * sd) < 0.6 {
                        sd += 1.0;
                    }
                    let (x, z) = (l.x + fx * (sd + 4.0), l.z + fz * (sd + 4.0));
                    let u = self.sim.add_mbt(l.ty, None, x, z, l.yaw, false, Some(String::new()));
                    let b = self.battle_of(w, l.isle);
                    let o = Self::hold_or_take(w, l.isle);
                    self.sim.join(b, u, Some(o));
                    self.lcacs[i].mbt = Some(u);
                    self.attach_proxy(w, u, l.isle);
                    let t = format!("SEIZED {} COMING ASHORE", if l.ty == "m1a2" { "M1A2" } else { "T-90M" });
                    self.note(w, l.isle, &t, "bad");
                }
                let l = &self.lcacs[i];
                if let Some(m) = l.mbt {
                    let k = self.sim.ix(m);
                    let far = k.is_some_and(|k| hypot2(self.sim.units[k].x - l.x, self.sim.units[k].z - l.z) > 30.0);
                    if l.t > 14.0 || far {
                        let l = &mut self.lcacs[i];
                        l.phase = "back";
                        l.t = 0.0;
                    }
                }
            } else if ph == "back" {
                {
                    let l = &mut self.lcacs[i];
                    l.ramp = max(0.0, l.ramp - dt / 4.0);
                }
                want = -5.0;
                if self.lcacs[i].t > 7.0 {
                    let [hx, hz] = self.launch_point(w);
                    let (x, z) = (self.lcacs[i].x, self.lcacs[i].z);
                    let r = w.path(x, z, hx, hz);
                    let l = &mut self.lcacs[i];
                    l.route = r;
                    l.i = 0;
                    l.phase = "home";
                }
            }
            // a hovercraft: heading turns toward the target, speed follows; it slides a little (no grip)
            let l = &mut self.lcacs[i];
            if let Some([tx, tz]) = tgt
                && want > 0.0
            {
                let mut da = atan2(-(tx - l.x), -(tz - l.z)) - l.yaw;
                da = atan2(sin(da), cos(da));
                l.yaw += clamp(da, -0.35 * dt, 0.35 * dt);
            }
            l.v += clamp(want - l.v, -3.0 * dt, 1.5 * dt);
            l.x += -sin(l.yaw) * l.v * dt;
            l.z += -cos(l.yaw) * l.v * dt;
            // (the hull's pose and the view: the renderer's; the spray's dice, near the listener)
            let (x, z) = (l.x, l.z);
            if self.near(x, z, 500.0) && dice.random() < 0.6 {
                for _ in 0..5 {
                    rnd(dice);
                }
            }
        }
    }
    /// `GW.think(P)`: the enemy commander's ground plans (every 2 s).
    pub fn think(&mut self, w: &mut dyn GwWar, dice: &mut dyn Dice) {
        let t = w.time();
        let hovers = self.sim.units.iter().filter(|u| u.kind == GsKind::Hovertank && u.alive).count() as f64;
        let mbts = self.sim.units.iter().filter(|u| u.kind == GsKind::Mbt && u.alive).count() as f64
            + self.lcacs.iter().filter(|l| l.mbt.is_none()).count() as f64;
        self.hover_t -= 2.0;
        self.mbt_t -= 2.0;
        let want_h = t >= gw_t::HOVER_AT && hovers < min(4.0, 1.0 + (t / 420.0).floor()) && w.allow(2, "hovertank");
        let want_m = t >= gw_t::MBT_AT && mbts < min(3.0, (t / 540.0).floor()) && w.allow(2, "mbt");
        if (want_h || want_m) && self.bank < gw_t::MBT_COST {
            let sp = match w.spendable(2) {
                Some(v) => v,
                None => w.enemy_mat(),
            };
            let take = max(0.0, min(sp - 60.0, 4.0));
            let m = w.enemy_mat();
            w.set_enemy_mat(m - take);
            self.bank += take + gw_t::DECK_RATE * 2.0;
        }
        if want_h && self.hover_t <= 0.0 && self.bank >= gw_t::HOVER_COST {
            if let Some(i) = self.pick_ground_target(w, true)
                && self.launch_hover(w, i).is_some()
            {
                self.bank -= gw_t::HOVER_COST;
                self.hover_t = gw_t::HOVER_GAP;
                let name = w.islands()[i].name.clone();
                w.feed(format!("RADAR: RW-7 HOVER TANK LEAVING THE KRAKEN  -  HEADING FOR {name}"), "bad");
            }
        }
        if want_m && self.mbt_t <= 0.0 && self.bank >= gw_t::MBT_COST {
            if let Some(i) = self.pick_ground_target(w, true) {
                let ty = if dice.random() < 0.5 { "m1a2" } else { "t90m" };
                if self.launch_mbt(w, i, ty) {
                    self.bank -= gw_t::MBT_COST;
                    self.mbt_t = gw_t::MBT_GAP;
                    let name = w.islands()[i].name.clone();
                    w.feed(format!("RADAR: ENEMY LANDING CRAFT WITH ARMOUR  -  HEADING FOR {name}"), "bad");
                }
            }
        }
        // the hover tanks are the machines' mobile reserve: one with nothing to do crosses to where there is a fight
        let ids: Vec<u64> = self.sim.units.iter().map(|u| u.id).collect();
        for id in ids {
            let Some(k) = self.sim.ix(id) else { continue };
            let u = &self.sim.units[k];
            if u.kind != GsKind::Hovertank || !u.alive || u.transit.is_some() || u.b.is_none() {
                continue;
            }
            let b = u.b.unwrap();
            let st = u
                .squad
                .as_ref()
                .and_then(|s| self.sim.battles[b].rw.squads.iter().find(|q| q.id == *s))
                .map(|q| q.state);
            if st.is_none_or(|s| s == "contact" || s == "flank" || s == "assault") {
                self.idle.set(id, 0.0);
                continue;
            }
            let it = or(self.idle.get(&id).copied().unwrap_or(0.0), 0.0) + 2.0;
            self.idle.set(id, it);
            if it < 60.0 {
                continue;
            }
            let here = self.isle_of(w, self.sim.battles[b].isle);
            let Some(i) = self.pick_ground_target(w, false) else { continue };
            if i == here {
                continue;
            }
            let (ux, uz) = (self.sim.units[k].x, self.sim.units[k].z);
            let Some((route, _)) = Self::sea_route(w, ux, uz, i) else { continue };
            self.idle.set(id, 0.0);
            if let Some(j) = self.sim.battles[b].units.iter().position(|x| *x == id) {
                self.sim.battles[b].units.remove(j);
            }
            let sq = self.sim.units[k].squad.clone().unwrap();
            if let Some(s) = self.sim.battles[b].rw.squads.iter_mut().find(|q| q.id == sq)
                && let Some(j) = s.members.iter().position(|x| *x == id)
            {
                s.members.remove(j);
            }
            // (out to sea from where it is, then round to the new beach)
            let b0 = Self::beach_of(w, here, ux, uz);
            let mut r = vec![b0.map_or([ux, uz], |b| b.sea)];
            r.extend(route);
            let nb = self.battle_of(w, i);
            let o = Self::hold_or_take(w, i);
            self.sim.transit(id, r, nb, Some(o));
        }
    }

    // --------------------------------------------------------------------------------------------- the war's rounds
    /// `GW.segHit(b, from)`: a war.js round's path this frame (`from` -> `to`) against the ground units. The answer:
    /// it hit (the war plays its own impact), `to` moved to the hit, and whether point defence took a rocket (`b.boom`).
    #[allow(clippy::too_many_arguments)]
    pub fn seg_hit(
        &mut self,
        side: u8,
        kind: &str,
        life: f64,
        heard: &mut bool,
        from: [f64; 3],
        to: &mut [f64; 3],
        dice: &mut dyn Dice,
    ) -> (bool, bool) {
        if self.sim.units.is_empty() {
            return (false, false);
        }
        // the machines hear the player's guns
        if side == 1 && !*heard {
            *heard = true;
            if kind == "b" || kind == "rocket" || kind == "jb" {
                self.sim.hear_war(
                    from[0],
                    from[1],
                    from[2],
                    1,
                    if kind == "rocket" { 500.0 } else { 380.0 },
                    KnowId::Snd("player".into()),
                );
                self.player_fired_t = 0.0;
            }
        }
        if kind == "flak" && life > 0.0 {
            return (false, false);
        }
        if side == 1 && kind == "rocket" && self.sim.pd_intercept(to[0], to[1], to[2]) {
            return (true, true);
        }
        let r = self.sim.seg_hit(
            side,
            war_ammo(kind),
            from,
            *to,
            Some(war_hp(kind)),
            if kind == "rocket" { 0.3 } else { 0.0 },
            dice,
        );
        let Some(r) = r else { return (false, false) };
        *to = [r.x, r.y, r.z];
        (true, false)
    }
    /// `GW.blast(x, y, z, r, dmg, side)`: the war's blasts on the ground units in reach.
    #[allow(clippy::too_many_arguments)]
    pub fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, dice: &mut dyn Dice) {
        if !self.sim.units.is_empty() {
            self.sim.blast(x, y, z, r * 0.9, dmg / 4.0, side, None, dice);
        }
    }

    // --------------------------------------------------------------------------------------------- effects
    /// `effects(evs)`: the dice the renderer's particles draw, the feed, the score, a proxy for armour ashore.
    fn effects(&mut self, w: &mut dyn GwWar, evs: &[SbEvent], dice: &mut dyn Dice) {
        for e in evs {
            let (x, z) = (e.num("x").unwrap_or(f64::NAN), e.num("z").unwrap_or(f64::NAN));
            let s = |k: &str| {
                e.f.iter()
                    .find(|(a, _)| *a == k)
                    .and_then(|(_, v)| if let Ev::S(s) = v { Some(s.as_str()) } else { None })
            };
            match e.e {
                "shot" => {
                    let ammo = s("ammo").unwrap_or("");
                    if !self.near(x, z, 700.0) || ammo == "m67" {
                        continue;
                    }
                    let big = ammo == "coil120" || ammo == "mbt120" || ammo == "mbt125";
                    if big || ammo == "law" {
                        for _ in 0..8 * 4 {
                            rnd(dice);
                        }
                    }
                }
                "backblast" => {
                    if self.near(x, z, 500.0) {
                        for _ in 0..10 * 6 {
                            rnd(dice);
                        }
                    }
                }
                "thud" => {
                    if self.near(x, z, 300.0) {
                        for _ in 0..6 * 6 {
                            rnd(dice);
                        }
                    }
                }
                "destroyed" => self.destroyed_fx(w, e),
                "arrived" => {
                    if let Some(iid) = e.num("I") {
                        let isle = w.islands().iter().position(|i| i.id as f64 == iid).unwrap();
                        let id = e.num("id").unwrap() as u64;
                        if self.sim.ix(id).is_some() {
                            self.attach_proxy(w, id, isle);
                        }
                        if s("kind") == Some("hovertank") {
                            self.note(w, isle, "RW-7 HOVER TANK COMING ASHORE", "bad");
                        }
                    }
                }
                _ => {}
            }
        }
    }
    /// `destroyedFx(e)`
    fn destroyed_fx(&mut self, w: &mut dyn GwWar, e: &SbEvent) {
        let s = |k: &str| {
            e.f.iter().find(|(a, _)| *a == k).and_then(|(_, v)| if let Ev::S(s) = v { Some(s.clone()) } else { None })
        };
        let kind = s("kind").unwrap_or_default();
        let vehicle = kind == "hovertank" || kind == "mbt";
        if kind == "marine" {
            return;
        }
        if e.num("side") == Some(2.0) {
            w.add_score(if kind == "strider" {
                150.0
            } else if kind == "hovertank" {
                600.0
            } else {
                800.0
            });
            let isle = e.num("I").and_then(|iid| w.islands().iter().position(|i| i.id as f64 == iid));
            if vehicle {
                let pre = isle.map_or(String::new(), |i| format!("{}: ", w.islands()[i].name));
                let what = if kind == "hovertank" {
                    "RW-7 HOVER TANK"
                } else if s("mbtType").as_deref() == Some("t90m") {
                    "SEIZED T-90M"
                } else {
                    "SEIZED M1A2"
                };
                w.feed(format!("{pre}{what} DESTROYED"), "good");
            } else {
                self.tally(isle, 0);
            }
        }
    }

    // --------------------------------------------------------------------------------------------- the frame
    /// `GW.update(dt, P, peace)` with the bake budget as rows.
    pub fn update(&mut self, w: &mut dyn GwWar, dt: f64, peace: bool, bake_rows: usize, dice: &mut dyn Dice) {
        self.player_fired_t += dt;
        if !self.landings.is_empty() {
            self.update_landings(w, dt, dice);
        }
        // transports on their way: if the island has turned hot since they took off, a new LZ away from the fighting
        let lz = or(self.lz_t.unwrap_or(0.0), 0.0) - dt;
        self.lz_t = Some(lz);
        if lz <= 0.0 && w.has_rotary() {
            self.lz_t = Some(2.0);
            for u in w.transports() {
                if hypot2(u.p[0] - u.lz[0], u.p[2] - u.lz[1]) < 260.0 || u.hot_checked == Some(self.sim.units.len()) {
                    continue;
                }
                w.set_hot_checked(u.token, self.sim.units.len());
                if let Some(hot) = self.hot_lz(w, u.target, u.side, &u.kind) {
                    w.set_lz(u.token, hot);
                }
            }
        }
        let evs: Vec<SbEvent> = {
            let mut hooks = WarHooks {
                w: &mut *w,
                sid: &mut self.sid,
                sid_n: &mut self.sid_n,
                player_fired_t: self.player_fired_t,
                god_player: self.god_player,
                pending: None,
            };
            let ear = self.ear;
            self.sim.step(dt, Some(ear), peace, bake_rows, &mut hooks, dice).to_vec()
        };
        for e in &evs {
            let isle = e.num("I").and_then(|iid| w.islands().iter().position(|i| i.id as f64 == iid));
            if e.e == "kia" {
                self.tally(isle, 1);
            } else if e.e == "wia" {
                self.tally(isle, 2);
            }
        }
        {
            let pl = w.player();
            let isl: Vec<CvIsland> = w
                .islands()
                .iter()
                .map(|i| CvIsland { name: i.name.clone(), hq: i.kind == "hq", owner: i.owner, pad: [i.pad.x, i.pad.z] })
                .collect();
            let cw = CvWorld {
                player: Some(CvPlayer { heli: pl.heli, alive: pl.alive, landed: pl.landed, pos: pl.pos }),
                carrier: w.carrier(),
                islands: &isl,
                medic: w.medic(),
            };
            let fate = |t: u64| w.fate(t);
            self.cv.update(dt, &mut self.sim, &cw, &fate);
            for (t, k) in std::mem::take(&mut self.cv.feed) {
                w.feed(t, k);
            }
        }
        self.care_news(w, &evs);
        self.update_proxies(w);
        self.update_lcacs(w, dt, dice);
        self.effects(w, &evs, dice);
        self.flush_tallies(w, dt);
    }
    /// `GW.reset()`
    pub fn reset(&mut self) {
        self.lcacs.clear();
        for l in self.landings.iter_mut() {
            l.stick.dispose();
        }
        self.landings.clear();
        self.proxies.clear();
        self.kills = OrdMap::default();
        self.sim.reset();
        self.cv.reset();
        self.hover_t = gw_t::HOVER_AT;
        self.mbt_t = gw_t::MBT_AT;
        self.bank = 0.0;
    }
}
