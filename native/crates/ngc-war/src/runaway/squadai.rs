//! units/runaway/squadai.js: the RUNAWAY squad AI: perception (sensor sweeps, the data link, sounds triangulated),
//! the squad brain (the link node, the force ratio, retreat / regroup, contact, assault, the right flank), and each
//! member's act (targeting on the volley clock, cover, bounds, armour stand-off and hull-down positions, suppression).
//!
//! The host keeps the members ([`Unit`]: what the AI reads of each machine, current every frame) and passes them with
//! the world query and the targets to [`SquadAi::update`]; what the AI decides for a member is [`MemberAi`]
//! (`m.ai`), read back with [`SquadAi::member`].
//!
//! What the JS keeps as shared objects is kept shared: a contact a member sees with the link up is ONE object in the
//! member's own picture and the squad's (`Rc<RefCell<Know>>`): the squad's decay writes it for both. Maps keep the
//! JS's insertion order ([`OrdMap`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, round, sin};
use ngc_core::jsutil::js_num_str;
use ngc_core::rng::Mulberry32;

use super::rwworld::{Taken, World, rng};
use crate::jsfmt::to_fixed;

const PI: f64 = std::f64::consts::PI;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
#[inline]
fn dist2(ax: f64, az: f64, bx: f64, bz: f64) -> f64 {
    hypot2(ax - bx, az - bz)
}
#[inline]
fn or(x: f64, d: f64) -> f64 {
    if x != 0.0 && !x.is_nan() { x } else { d }
}

/// A JS `Map` in insertion order (setting a key that is there keeps its place).
#[derive(Clone, Debug, PartialEq)]
pub struct OrdMap<K, V>(pub Vec<(K, V)>);
impl<K: PartialEq, V> Default for OrdMap<K, V> {
    fn default() -> Self {
        OrdMap(Vec::new())
    }
}
impl<K: PartialEq, V> OrdMap<K, V> {
    pub fn get(&self, k: &K) -> Option<&V> {
        self.0.iter().find(|(a, _)| a == k).map(|(_, v)| v)
    }
    pub fn has(&self, k: &K) -> bool {
        self.0.iter().any(|(a, _)| a == k)
    }
    pub fn set(&mut self, k: K, v: V) {
        match self.0.iter_mut().find(|(a, _)| *a == k) {
            Some(e) => e.1 = v,
            None => self.0.push((k, v)),
        }
    }
    pub fn delete(&mut self, k: &K) {
        if let Some(i) = self.0.iter().position(|(a, _)| a == k) {
            self.0.remove(i);
        }
    }
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.0.iter().map(|(_, v)| v)
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A machine's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitKind {
    Strider,
    Hovertank,
    Mbt,
}
impl UnitKind {
    pub fn name(self) -> &'static str {
        match self {
            UnitKind::Strider => "strider",
            UnitKind::Hovertank => "hovertank",
            UnitKind::Mbt => "mbt",
        }
    }
    pub fn parse(s: &str) -> UnitKind {
        match s {
            "hovertank" => UnitKind::Hovertank,
            "mbt" => UnitKind::Mbt,
            _ => UnitKind::Strider,
        }
    }
    fn sight(self) -> f64 {
        match self {
            UnitKind::Strider => 260.0,
            _ => 330.0,
        }
    }
    fn fov(self) -> f64 {
        match self {
            UnitKind::Strider => 2.2,
            UnitKind::Hovertank => 6.3,
            UnitKind::Mbt => 3.2,
        }
    }
    fn power(self) -> f64 {
        match self {
            UnitKind::Strider => 1.8,
            UnitKind::Hovertank => 5.0,
            UnitKind::Mbt => 6.0,
        }
    }
    /// `PRIO[kind][target kind]`
    fn prio(self, t: TKind) -> f64 {
        use TKind::*;
        match (self, t) {
            (UnitKind::Strider, At) => 3.2,
            (UnitKind::Strider, Mg) => 2.4,
            (UnitKind::Strider, Inf) => 1.6,
            (UnitKind::Strider, Vehicle) => 0.35,
            (UnitKind::Strider, Air) => 0.5,
            (UnitKind::Hovertank, Vehicle) => 3.5,
            (UnitKind::Hovertank, At) => 2.8,
            (UnitKind::Hovertank, Mg) => 1.6,
            (UnitKind::Hovertank, Inf) => 1.0,
            (UnitKind::Hovertank, Air) => 1.0,
            (UnitKind::Mbt, Vehicle) => 3.5,
            (UnitKind::Mbt, At) => 2.4,
            (UnitKind::Mbt, Mg) => 1.6,
            (UnitKind::Mbt, Inf) => 1.0,
            (UnitKind::Mbt, Air) => 0.6,
        }
    }
}

/// A target's kind (what can be seen and shot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TKind {
    Inf,
    Mg,
    At,
    Vehicle,
    Air,
}
impl TKind {
    pub fn name(self) -> &'static str {
        match self {
            TKind::Inf => "inf",
            TKind::Mg => "mg",
            TKind::At => "at",
            TKind::Vehicle => "vehicle",
            TKind::Air => "air",
        }
    }
    pub fn parse(s: &str) -> TKind {
        match s {
            "mg" => TKind::Mg,
            "at" => TKind::At,
            "vehicle" => TKind::Vehicle,
            "air" => TKind::Air,
            _ => TKind::Inf,
        }
    }
    fn threat(self) -> f64 {
        match self {
            TKind::Inf => 1.0,
            TKind::Mg => 1.6,
            TKind::At => 1.8,
            TKind::Vehicle => 4.0,
            TKind::Air => 2.0,
        }
    }
}

/// `AI_T`.
pub mod tune {
    pub const THINK: f64 = 0.5;
    pub const BOUND_T: f64 = 6.0;
    pub const VOLLEY_ON: f64 = 2.4;
    pub const VOLLEY_OFF: f64 = 0.9;
    pub const FLANK_ANG: f64 = 1.3;
    pub const LINK_DOWN: f64 = 8.0;
    pub const FREEZE: f64 = 1.5;
    pub const RETREAT_RATIO: f64 = 0.55;
    pub const ASSAULT_RATIO: f64 = 2.4;
}
use tune as T;

/// A member's weapon as the AI sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    pub range: f64,
    pub anti_armor: bool,
    pub rpm: f64,
}

/// What the AI reads of a member (the host's adapter, kept current every frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    pub id: u64,
    pub kind: UnitKind,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    /// `m.headYaw` (striders)
    pub head_yaw: Option<f64>,
    pub eye: f64,
    /// `m.gun` (the muzzle's height over y; `?? m.eye`)
    pub gun: Option<f64>,
    pub alive: bool,
    pub up: bool,
    pub prone: bool,
    pub blind: bool,
    /// 0..1
    pub hp: f64,
    pub weapon: Weapon,
    pub vehicle: bool,
}

/// Something that can be seen and shot (its id: a unit's number, or a host's own key such as `'player'`).
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: KnowId,
    pub side: u8,
    pub kind: TKind,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vz: f64,
    pub h: f64,
    pub alive: bool,
    /// s since its last shot (`undefined`: None)
    pub firing: Option<f64>,
    pub cover: f64,
}

/// A sound (`ai.hear`).
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub loud: f64,
    pub side: u8,
    /// 'shot' | 'blast' | ...
    pub kind: String,
    /// the shooter (a unit's number, or a host's key such as `'player'`)
    pub src: Option<KnowId>,
    pub t: f64,
}

/// A contact's key: a target's id (a number, or a string key: `'player'`, `'w12'`) or a sound's place
/// (`'snd' + x / 10 + ',' + z / 10`); every string key is `Snd`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum KnowId {
    Id(u64),
    Snd(String),
}

/// A known contact.
#[derive(Clone, Debug, PartialEq)]
pub struct Know {
    pub id: KnowId,
    pub x: f64,
    pub y: Option<f64>,
    pub z: f64,
    pub vx: f64,
    pub vz: f64,
    pub h: f64,
    pub kind: TKind,
    pub t: f64,
    pub conf: f64,
    pub err: f64,
    pub seen: bool,
    pub heard: bool,
    pub by: u64,
    pub firing: Option<f64>,
    pub px: Option<f64>,
    pub pz: Option<f64>,
}
pub type KnowRef = Rc<RefCell<Know>>;

/// The cover a member has chosen: a world spot (its obstacle and index) or a fold in the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverPick {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub h: f64,
    pub nx: f64,
    pub nz: f64,
    pub terrain: bool,
    pub spot: Option<(usize, usize)>,
}

/// `m.ai`: what the AI decided for a member, and its own state.
#[derive(Clone, Debug, PartialEq)]
pub struct MemberAi {
    pub mv: Option<[f64; 2]>,
    pub run: bool,
    pub crouch: f64,
    pub face: Option<f64>,
    pub aim: Option<[f64; 3]>,
    pub aim_id: Option<KnowId>,
    pub fire: bool,
    pub state: &'static str,
    pub note: String,
    pub supp: f64,
    pub team: usize,
    pub dest: Option<[f64; 2]>,
    pub cover: Option<CoverPick>,
    pub own: OrdMap<KnowId, KnowRef>,
    pub spot: OrdMap<KnowId, f64>,
    pub look_acc: Option<f64>,
    pub look: Option<f64>,
    pub flanker: bool,
    pub bound_i: Option<f64>,
    pub open_dest: Option<[f64; 2]>,
    pub vdest: Option<[f64; 2]>,
    pub vdest_t: Option<f64>,
    pub was_at: bool,
    pub last_fire_t: Option<f64>,
    pub ring: Option<[f64; 2]>,
    pub ring_t: Option<f64>,
    pub cover_t: Option<f64>,
    pub prev_state: Option<&'static str>,
    pub state_t0: f64,
}
impl MemberAi {
    pub fn new(team: usize) -> MemberAi {
        MemberAi {
            mv: None,
            run: false,
            crouch: 0.0,
            face: None,
            aim: None,
            aim_id: None,
            fire: false,
            state: "idle",
            note: String::new(),
            supp: 0.0,
            team,
            dest: None,
            cover: None,
            own: OrdMap::default(),
            spot: OrdMap::default(),
            look_acc: None,
            look: None,
            flanker: false,
            bound_i: None,
            open_dest: None,
            vdest: None,
            vdest_t: None,
            was_at: false,
            last_fire_t: None,
            ring: None,
            ring_t: None,
            cover_t: None,
            prev_state: None,
            // (undefined until the member first changes state: NaN)
            state_t0: f64::NAN,
        }
    }
}

/// A squad's order.
#[derive(Clone, Debug, PartialEq)]
pub enum OrderType {
    Take,
    Defend,
    Patrol,
    Hold,
    Retreat,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub ty: OrderType,
    pub x: Option<f64>,
    pub z: Option<f64>,
    pub r: Option<f64>,
    pub points: Vec<[f64; 2]>,
}
impl Order {
    pub fn hold() -> Order {
        Order { ty: OrderType::Hold, x: None, z: None, r: None, points: Vec::new() }
    }
    pub fn at(ty: OrderType, x: f64, z: f64, r: Option<f64>) -> Order {
        Order { ty, x: Some(x), z: Some(z), r, points: Vec::new() }
    }
}

/// `S.flank`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flank {
    pub x: f64,
    pub z: f64,
    pub t: f64,
}

/// A squad.
#[derive(Clone, Debug, PartialEq)]
pub struct Squad {
    pub id: String,
    pub side: u8,
    pub members: Vec<u64>,
    pub order: Order,
    pub state: &'static str,
    pub state_t: f64,
    pub know: OrdMap<KnowId, KnowRef>,
    pub think_t: f64,
    pub bound_t: f64,
    pub team: f64,
    pub link_down: f64,
    pub freeze: f64,
    pub leader: Option<u64>,
    pub volley0: f64,
    pub flank: Option<Flank>,
    pub rally: Option<[f64; 2]>,
    pub ratio: f64,
    pub contact_t: f64,
    pub last_enemy_count: f64,
    pub note: String,
    pub patrol_i: usize,
    pub hold_until: Option<f64>,
    pub leader_now: Option<u64>,
    pub cx: Option<f64>,
    pub cz: Option<f64>,
    pub threat: Option<[f64; 2]>,
    pub regroup_t: Option<f64>,
    pub fight_t: Option<f64>,
    pub scan_base: Option<f64>,
}

/// `AI.log`'s entries.
#[derive(Clone, Debug, PartialEq)]
pub struct LogEntry {
    pub t: f64,
    pub sq: String,
    pub st: String,
    pub note: String,
}

/// `createSquadAI(world, { seed })`.
#[derive(Clone, Debug)]
pub struct SquadAi {
    pub squads: Vec<Squad>,
    pub time: f64,
    pub sounds: Vec<Sound>,
    pub log: Vec<LogEntry>,
    pub r: Mulberry32,
    /// `m.ai` by member id (`byMember`)
    pub ai: HashMap<u64, MemberAi>,
}

struct Ctx<'a, 'w> {
    world: &'a World<'w>,
    units: HashMap<u64, Unit>,
}
impl Ctx<'_, '_> {
    fn u(&self, id: u64) -> &Unit {
        &self.units[&id]
    }
}

impl SquadAi {
    pub fn new(seed: f64) -> SquadAi {
        SquadAi { squads: Vec::new(), time: 0.0, sounds: Vec::new(), log: Vec::new(), r: rng(seed), ai: HashMap::new() }
    }
    fn rnd(&mut self) -> f64 {
        self.r.next_f64()
    }
    /// `m.ai`.
    pub fn member(&self, id: u64) -> &MemberAi {
        &self.ai[&id]
    }
    pub fn member_mut(&mut self, id: u64) -> &mut MemberAi {
        self.ai.get_mut(&id).unwrap()
    }
    /// The squad a member is in.
    pub fn squad_of(&self, id: u64) -> Option<&Squad> {
        self.squads.iter().find(|s| s.members.contains(&id))
    }

    /// `AI.addSquad({ id, side, members, order })`: the squad's index.
    pub fn add_squad(&mut self, id: &str, side: u8, members: &[u64], order: Option<Order>) -> usize {
        let think_t = self.rnd() * T::THINK;
        let s = Squad {
            id: id.into(),
            side,
            members: members.to_vec(),
            order: order.unwrap_or_else(Order::hold),
            state: "advance",
            state_t: 0.0,
            know: OrdMap::default(),
            think_t,
            bound_t: 0.0,
            team: 0.0,
            link_down: 0.0,
            freeze: 0.0,
            leader: members.first().copied(),
            volley0: 0.0,
            flank: None,
            rally: None,
            ratio: 1.0,
            contact_t: 0.0,
            last_enemy_count: 0.0,
            note: String::new(),
            patrol_i: 0,
            hold_until: None,
            leader_now: None,
            cx: None,
            cz: None,
            threat: None,
            regroup_t: None,
            fight_t: None,
            scan_base: None,
        };
        for (i, &m) in members.iter().enumerate() {
            self.ai.insert(m, MemberAi::new(i % 2));
        }
        self.squads.push(s);
        self.squads.len() - 1
    }
    /// `AI.order(id, order)`.
    pub fn order(&mut self, id: &str, order: Order) {
        let Some(si) = self.squads.iter().position(|s| s.id == id) else { return };
        let s = &mut self.squads[si];
        s.order = order;
        s.patrol_i = 0;
        s.hold_until = Some(0.0);
        if s.state != "retreat" {
            self.set_state(si, "advance", "");
        }
    }
    /// `AI.addMember(id, m)`: a unit joins a squad in the field.
    pub fn add_member(&mut self, id: &str, m: u64) -> Option<usize> {
        let si = self.squads.iter().position(|s| s.id == id)?;
        let team = self.squads[si].members.len() % 2;
        self.ai.insert(m, MemberAi::new(team));
        self.squads[si].members.push(m);
        Some(si)
    }
    /// `AI.removeSquad(id)`.
    pub fn remove_squad(&mut self, id: &str) {
        let Some(i) = self.squads.iter().position(|s| s.id == id) else { return };
        for m in self.squads[i].members.clone() {
            self.ai.remove(&m);
        }
        self.squads.remove(i);
    }
    /// `AI.hear(ev)`.
    pub fn hear(&mut self, mut ev: Sound) {
        ev.t = self.time;
        self.sounds.push(ev);
    }
    /// `AI.nearMiss(id, k = 0.15)`.
    pub fn near_miss(&mut self, id: u64, k: f64) {
        if let Some(a) = self.ai.get_mut(&id) {
            a.supp = clamp(a.supp + k, 0.0, 1.2);
        }
    }

    fn set_state(&mut self, si: usize, st: &'static str, note: &str) {
        let t = self.time;
        let s = &mut self.squads[si];
        if s.state != st {
            s.state = st;
            s.state_t = 0.0;
            self.log.push(LogEntry { t, sq: s.id.clone(), st: st.into(), note: note.into() });
        }
        s.note = note.into();
    }
    fn alive(&self, si: usize, c: &Ctx) -> Vec<u64> {
        self.squads[si].members.iter().copied().filter(|&m| c.u(m).alive).collect()
    }

    // --------------------------------------------------------------------------------------------- perception
    fn perceive(&mut self, si: usize, dt: f64, targets: &[Target], c: &Ctx) {
        let link = self.squads[si].link_down <= 0.0;
        let side = self.squads[si].side;
        let time = self.time;
        for m in self.squads[si].members.clone() {
            let u = *c.u(m);
            if !u.alive {
                continue;
            }
            let leader_now = self.squads[si].leader_now;
            let a = self.ai.get_mut(&m).unwrap();
            let la = a.look_acc.unwrap_or((m % 3) as f64 * 0.034) + dt;
            a.look_acc = Some(la);
            if la < 0.1 {
                continue;
            }
            let ldt = la;
            a.look_acc = Some(0.0);
            let sight = u.kind.sight() * (if u.blind { 0.0 } else { 1.0 });
            let fov = u.kind.fov() / 2.0;
            for t in targets {
                if !t.alive || t.side == side {
                    continue;
                }
                let (dx, dz) = (t.x - u.x, t.z - u.z);
                let d = hypot2(dx, dz);
                let mut sp = or(a.spot.get(&t.id).copied().unwrap_or(0.0), 0.0);
                let mut vis = false;
                if d < sight {
                    let ang = atan2(-dx, -dz);
                    let off = (((ang - u.head_yaw.unwrap_or(u.yaw)) % (2.0 * PI) + 3.0 * PI) % (2.0 * PI) - PI).abs();
                    if off < fov || d < 25.0 {
                        let w = c.world;
                        vis = w.los(u.x, u.y + u.eye, u.z, t.x, t.y + t.h * 0.92, t.z)
                            || w.los(u.x, u.y + u.eye, u.z, t.x, t.y + t.h * 0.6, t.z)
                            || w.los(u.x, u.y + u.eye, u.z, t.x, t.y + t.h * 0.3, t.z);
                    }
                }
                if vis {
                    let mv = hypot2(t.vx, t.vz);
                    let rate =
                        (1.6 + 2.5 * min(1.0, mv / 2.0) + (if t.firing.is_some_and(|f| f < 2.0) { 3.0 } else { 0.0 }))
                            * (1.0 - 0.7 * t.cover)
                            * clamp(1.4 - d / sight, 0.15, 1.4)
                            * (if t.kind == TKind::Vehicle { 2.0 } else { 1.0 });
                    sp = min(1.5, sp + rate * ldt);
                } else {
                    sp = max(0.0, sp - ldt * 0.5);
                }
                a.spot.set(t.id.clone(), sp);
                if vis && sp >= 1.0 {
                    let k = Know {
                        id: t.id.clone(),
                        x: t.x,
                        y: Some(t.y),
                        z: t.z,
                        vx: t.vx,
                        vz: t.vz,
                        h: t.h,
                        kind: t.kind,
                        t: time,
                        conf: 1.0,
                        err: 0.0,
                        seen: true,
                        heard: false,
                        by: m,
                        firing: t.firing,
                        px: None,
                        pz: None,
                    };
                    let kr = Rc::new(RefCell::new(k));
                    a.own.set(t.id.clone(), kr.clone());
                    let s = &mut self.squads[si];
                    if link || Some(m) == leader_now {
                        s.know.set(t.id.clone(), kr);
                    } else if !s.know.has(&t.id) {
                        let copy = kr.borrow().clone();
                        s.know.set(t.id.clone(), Rc::new(RefCell::new(copy)));
                    }
                }
            }
        }
        // sounds
        for ev in self.sounds.clone() {
            if ev.side == side {
                continue;
            }
            let ears: Vec<u64> = self.squads[si]
                .members
                .iter()
                .copied()
                .filter(|&m| {
                    let u = c.u(m);
                    u.alive && dist2(u.x, u.z, ev.x, ev.z) < ev.loud
                })
                .collect();
            if ears.is_empty() {
                continue;
            }
            let d = ears.iter().fold(f64::INFINITY, |acc, &m| {
                let u = c.u(m);
                min(acc, dist2(u.x, u.z, ev.x, ev.z))
            });
            let err = d * 0.12 / (if link { (ears.len() as f64).sqrt() } else { 1.0 });
            let id = match ev.src.clone() {
                Some(s) => s,
                None => {
                    KnowId::Snd(format!("snd{},{}", js_num_str(round(ev.x / 10.0)), js_num_str(round(ev.z / 10.0))))
                }
            };
            let old = self.squads[si].know.get(&id).cloned();
            if let Some(o) = &old {
                let mut ob = o.borrow_mut();
                if ob.seen && self.time - ob.t < 1.5 {
                    ob.firing = Some(0.0);
                    continue;
                }
            }
            let a = self.rnd() * 2.0 * PI;
            let e = self.rnd() * err;
            let (old_kind, old_conf) = match &old {
                Some(o) => {
                    let o = o.borrow();
                    (Some(o.kind), o.conf)
                }
                None => (None, 0.0),
            };
            let k = Know {
                id: id.clone(),
                x: ev.x + cos(a) * e,
                y: Some(ev.y),
                z: ev.z + sin(a) * e,
                vx: 0.0,
                vz: 0.0,
                h: 1.6,
                kind: old_kind.unwrap_or(if ev.kind == "blast" { TKind::At } else { TKind::Inf }),
                t: self.time,
                conf: max(or(old_conf, 0.0), 0.6),
                err,
                seen: false,
                heard: true,
                by: ears[0],
                firing: Some(0.0),
                px: None,
                pz: None,
            };
            self.squads[si].know.set(id, Rc::new(RefCell::new(k)));
        }
        // decay
        let time = self.time;
        let s = &mut self.squads[si];
        let entries: Vec<(KnowId, KnowRef)> = s.know.0.clone();
        for (id, kr) in entries {
            {
                let mut k = kr.borrow_mut();
                let age = time - k.t;
                if k.seen && age > 1.0 {
                    k.seen = false;
                }
                k.conf = max(0.0, (if k.heard && !k.seen { 0.6 } else { 1.0 }) - age / 45.0);
                if age < 4.0 {
                    k.px = Some(k.x + k.vx * age);
                    k.pz = Some(k.z + k.vz * age);
                } else {
                    k.px = Some(k.x + k.vx * 4.0);
                    k.pz = Some(k.z + k.vz * 4.0);
                }
                if k.conf <= 0.0 {
                    s.know.delete(&id);
                }
            }
            if let Some(tg) = targets.iter().find(|t| t.id == id)
                && !tg.alive
            {
                s.know.delete(&id);
            }
        }
    }
    /// `enemies(S, m)`: the contacts a member (or the squad) works from.
    fn enemies(&self, si: usize, m: Option<u64>) -> Vec<KnowRef> {
        let s = &self.squads[si];
        let link = s.link_down <= 0.0;
        let src = match m {
            Some(m) if !link => &self.ai[&m].own,
            _ => &s.know,
        };
        src.values().filter(|k| k.borrow().conf > 0.15).cloned().collect()
    }
    fn threat_of(k: &Know, x: f64, z: f64) -> f64 {
        k.kind.threat() * k.conf / (1.0 + dist2(k.px.unwrap_or(k.x), k.pz.unwrap_or(k.z), x, z) / 120.0)
            * (if k.firing.is_some_and(|f| f < 3.0) { 1.6 } else { 1.0 })
    }

    // --------------------------------------------------------------------------------------------- squad brain
    fn think(&mut self, si: usize, c: &Ctx) {
        let ms = self.alive(si, c);
        if ms.is_empty() {
            self.set_state(si, "dead", "");
            return;
        }
        let lead = ms[0];
        if let Some(ln) = self.squads[si].leader_now
            && ln != lead
        {
            let s = &mut self.squads[si];
            s.link_down = T::LINK_DOWN;
            s.freeze = T::FREEZE;
            let (t, sq) = (self.time, s.id.clone());
            self.log.push(LogEntry { t, sq, st: "LINK LOST".into(), note: format!("node {ln} down") });
        }
        self.squads[si].leader_now = Some(lead);
        let walkers: Vec<u64> = ms.iter().copied().filter(|&m| !c.u(m).vehicle).collect();
        let core = if walkers.is_empty() { ms.clone() } else { walkers };
        let cx = core.iter().fold(0.0, |s, &m| s + c.u(m).x) / core.len() as f64;
        let cz = core.iter().fold(0.0, |s, &m| s + c.u(m).z) / core.len() as f64;
        self.squads[si].cx = Some(cx);
        self.squads[si].cz = Some(cz);
        let en = self.enemies(si, None);
        let (mut own, mut theirs) = (0.0, 0.0);
        for &m in &ms {
            let u = c.u(m);
            own += u.kind.power() * (0.3 + 0.7 * u.hp) * (if u.up { 1.0 } else { 0.3 });
        }
        let side = self.squads[si].side;
        for (j, o2) in self.squads.iter().enumerate() {
            if j != si && o2.side == side {
                for &m in &o2.members {
                    let u = c.u(m);
                    if u.alive && dist2(u.x, u.z, cx, cz) < 200.0 {
                        own += 0.7 * u.kind.power() * (0.3 + 0.7 * u.hp);
                    }
                }
            }
        }
        let any_vehicle = ms.iter().any(|&m| c.u(m).vehicle);
        for kr in &en {
            let k = kr.borrow();
            if k.conf > 0.3 && dist2(k.x, k.z, cx, cz) < 350.0 {
                theirs += k.kind.threat() * (if k.kind == TKind::At && any_vehicle { 1.5 } else { 1.0 });
            }
        }
        self.squads[si].ratio = if theirs > 0.0 { own / theirs } else { 99.0 };
        let nan = f64::NAN;
        let near: Vec<KnowRef> = en
            .iter()
            .filter(|kr| {
                let k = kr.borrow();
                k.conf > 0.35 && dist2(k.px.unwrap_or(nan), k.pz.unwrap_or(nan), cx, cz) < 320.0
            })
            .cloned()
            .collect();
        let o = self.squads[si].order.clone();
        let (mut tx, mut tz, mut tw) = (0.0, 0.0, 0.0);
        for kr in &near {
            let k = kr.borrow();
            let w = Self::threat_of(&k, cx, cz);
            tx += k.px.unwrap_or(nan) * w;
            tz += k.pz.unwrap_or(nan) * w;
            tw += w;
        }
        self.squads[si].threat = if tw != 0.0 && !tw.is_nan() { Some([tx / tw, tz / tw]) } else { None };
        let time = self.time;
        // ---- retreat / regroup
        if self.squads[si].state == "retreat" {
            let s = &self.squads[si];
            let rally = s.rally.unwrap();
            if near.is_empty() || dist2(cx, cz, rally[0], rally[1]) < 15.0 || s.state_t > 40.0 {
                self.set_state(si, "regroup", "reached rally");
                let s = &mut self.squads[si];
                s.regroup_t = Some(0.0);
                s.hold_until = Some(time + 30.0);
            }
            return;
        }
        let ratio = self.squads[si].ratio;
        if o.ty == OrderType::Retreat || (!near.is_empty() && ratio < T::RETREAT_RATIO && o.ty != OrderType::Defend) {
            let threat = self.squads[si].threat;
            let ax = threat.map_or(0.0, |t| cx - t[0]);
            let az = threat.map_or(1.0, |t| cz - t[1]);
            let al = or(hypot2(ax, az), 1.0);
            let mut rally = if o.ty == OrderType::Retreat {
                [o.x.unwrap_or(nan), o.z.unwrap_or(nan)]
            } else {
                [cx + ax / al * 120.0, cz + az / al * 120.0]
            };
            let mut i = 0;
            while i < 6 && c.world.is_water(rally[0], rally[1]) {
                rally[0] = (rally[0] + cx) / 2.0;
                rally[1] = (rally[1] + cz) / 2.0;
                i += 1;
            }
            self.squads[si].rally = Some(rally);
            self.set_state(si, "retreat", &format!("outnumbered {}", to_fixed(ratio, 2)));
            self.squads[si].bound_t = 0.0;
            return;
        }
        let spread_of = |core: &[u64]| {
            core.iter().fold(f64::NEG_INFINITY, |acc, &m| {
                let u = c.u(m);
                max(acc, dist2(u.x, u.z, cx, cz))
            })
        };
        if self.squads[si].state == "regroup" {
            let spread = spread_of(&core);
            let rt = or(self.squads[si].regroup_t.unwrap_or(0.0), 0.0) + T::THINK;
            self.squads[si].regroup_t = Some(rt);
            if spread < 14.0 || rt > 12.0 {
                self.set_state(si, if near.is_empty() { "advance" } else { "contact" }, "regrouped");
            }
            return;
        }
        self.squads[si].fight_t =
            Some(if near.is_empty() { 0.0 } else { or(self.squads[si].fight_t.unwrap_or(0.0), 0.0) + T::THINK });
        if self.squads[si].state == "flank" {
            let f = {
                let s = &mut self.squads[si];
                let f = s.flank.as_mut().unwrap();
                f.t += T::THINK;
                *f
            };
            let fl: Vec<u64> = ms.iter().copied().filter(|&m| self.ai[&m].flanker && c.u(m).up).collect();
            let there = !fl.is_empty()
                && fl.iter().all(|&m| {
                    let u = c.u(m);
                    dist2(u.x, u.z, f.x, f.z) < 14.0
                });
            if fl.is_empty() {
                self.set_state(si, "contact", "flankers lost");
                self.squads[si].contact_t = -20.0;
            } else if f.t > 40.0 || (there && f.t > 12.0 && near.is_empty()) {
                self.set_state(si, if near.is_empty() { "advance" } else { "contact" }, "flank done: push on");
                self.squads[si].contact_t = -25.0;
            }
            return;
        }
        if near.is_empty() {
            let spread = spread_of(&core);
            if spread > 45.0 && self.squads[si].state != "advance" {
                self.set_state(si, "regroup", "spread out");
                let s = &mut self.squads[si];
                s.regroup_t = Some(0.0);
                s.rally = Some([cx, cz]);
                return;
            }
            let hold_on = self.squads[si].hold_until.unwrap_or(0.0) > time;
            let st = if o.ty == OrderType::Defend {
                "defend"
            } else if o.ty == OrderType::Hold || hold_on {
                "hold"
            } else {
                "advance"
            };
            self.set_state(si, st, if hold_on { "holding at the rally" } else { "" });
            self.squads[si].contact_t = 0.0;
            return;
        }
        // ---- contact
        self.squads[si].contact_t += T::THINK;
        if o.ty == OrderType::Defend {
            self.set_state(si, "defend", "engaging");
            return;
        }
        let st = self.squads[si].state;
        if st != "contact" && st != "flank" && st != "assault" {
            self.set_state(si, "contact", "contact: to cover");
            self.squads[si].bound_t = 0.0;
            self.squads[si].team = 0.0;
            for &m in &ms {
                self.ai.get_mut(&m).unwrap().cover = None;
            }
        }
        let nearest = near.iter().fold(f64::INFINITY, |acc, kr| {
            let k = kr.borrow();
            min(acc, dist2(k.px.unwrap_or(nan), k.pz.unwrap_or(nan), cx, cz))
        });
        let quiet = near.iter().all(|kr| kr.borrow().firing.unwrap_or(99.0) > 2.5);
        let s = &self.squads[si];
        if s.ratio > T::ASSAULT_RATIO && s.contact_t > 12.0 && nearest < 70.0 && quiet {
            if s.state != "assault" {
                let note = format!("ratio {}", to_fixed(s.ratio, 1));
                self.set_state(si, "assault", &note);
            }
            return;
        }
        let striders: Vec<u64> = ms.iter().copied().filter(|&m| !c.u(m).vehicle && c.u(m).up).collect();
        let s = &self.squads[si];
        if s.state == "contact"
            && s.contact_t > 10.0
            && nearest < 170.0
            && near.len() as f64 >= s.last_enemy_count
            && striders.len() >= 3
            && let Some(threat) = s.threat
        {
            let (ax, az) = (cx - threat[0], cz - threat[1]);
            let d = or(hypot2(ax, az), 1.0);
            let base = atan2(az, ax);
            let a = base - T::FLANK_ANG;
            let r = clamp(d * 0.75, 35.0, 110.0);
            let mut fx = threat[0] + cos(a) * r;
            let mut fz = threat[1] + sin(a) * r;
            if c.world.is_water(fx, fz) {
                fx = (fx + threat[0]) / 2.0;
                fz = (fz + threat[1]) / 2.0;
            }
            let leader_now = s.leader_now;
            self.squads[si].flank = Some(Flank { x: fx, z: fz, t: 0.0 });
            for &m in &ms {
                let u = c.u(m);
                let team = self.ai[&m].team;
                self.ai.get_mut(&m).unwrap().flanker = !u.vehicle && u.up && team == 1 && Some(m) != leader_now;
            }
            for &m in &striders {
                let n = ms.iter().filter(|&&q| self.ai[&q].flanker).count();
                if n < 2 && !self.ai[&m].flanker && Some(m) != leader_now {
                    self.ai.get_mut(&m).unwrap().flanker = true;
                }
            }
            self.set_state(si, "flank", "stalled: flank right");
        }
        let s = &mut self.squads[si];
        s.last_enemy_count = max(s.last_enemy_count * 0.9, near.len() as f64);
    }

    // --------------------------------------------------------------------------------------------- members
    fn at_safe(u: &Unit) -> f64 {
        if u.kind == UnitKind::Mbt { 150.0 } else { 180.0 }
    }
    /// `nearestAT(S, x, z)`: the nearest AT gunner any linked friendly squad knows of: (px, pz, d).
    fn nearest_at(&self, si: usize, x: f64, z: f64) -> Option<(f64, f64, f64)> {
        let side = self.squads[si].side;
        let mut best: Option<(f64, f64, f64)> = None;
        for (j, o2) in self.squads.iter().enumerate() {
            if o2.side == side && (j == si || o2.link_down <= 0.0) {
                for kr in o2.know.values() {
                    let k = kr.borrow();
                    if k.kind == TKind::At && k.conf > 0.2 {
                        let (px, pz) = (k.px.unwrap_or(k.x), k.pz.unwrap_or(k.z));
                        let d = dist2(px, pz, x, z);
                        if best.is_none_or(|b| d < b.2) {
                            best = Some((px, pz, d));
                        }
                    }
                }
            }
        }
        best
    }
    fn pick_target(&self, si: usize, m: u64, c: &Ctx) -> Option<KnowRef> {
        let u = c.u(m);
        let nan = f64::NAN;
        let mut best: Option<KnowRef> = None;
        let mut bs = 0.0;
        for kr in self.enemies(si, Some(m)) {
            let k = kr.borrow();
            let (kpx, kpz) = (k.px.unwrap_or(nan), k.pz.unwrap_or(nan));
            let d = dist2(kpx, kpz, u.x, u.z);
            if d > u.weapon.range * 1.15 {
                continue;
            }
            let mine_now = self.ai[&m].own.get(&k.id).is_some_and(|mi| self.time - mi.borrow().t < 1.5);
            let mut s = u.kind.prio(k.kind) * k.conf / (1.0 + d / 90.0)
                * (if k.firing.is_some_and(|f| f < 3.0) { 1.5 } else { 1.0 })
                * (if mine_now {
                    2.2
                } else if k.seen {
                    0.8
                } else {
                    0.5
                });
            if !u.weapon.anti_armor && k.kind == TKind::Vehicle {
                s *= 0.2;
            }
            if !u.vehicle && k.kind == TKind::At {
                for &v in &self.squads[si].members {
                    let vu = c.u(v);
                    if vu.alive && vu.vehicle && dist2(vu.x, vu.z, kpx, kpz) < 320.0 {
                        s *= 1.8;
                        break;
                    }
                }
            }
            if s > bs {
                bs = s;
                drop(k);
                best = Some(kr);
            }
        }
        best
    }
    fn choose_cover(&self, si: usize, m: u64, anchor_x: f64, anchor_z: f64, max_r: f64, c: &Ctx) -> Option<CoverPick> {
        let thr = self.squads[si].threat?;
        let w = c.world;
        let u = c.u(m);
        let ty = w.h(thr[0], thr[1]) + 1.5;
        let mut best: Option<(usize, usize)> = None;
        let mut bs = -1e9;
        for (ob, k) in w.cover_points(anchor_x, anchor_z, max_r) {
            let cp = &w.obstacles[ob].cover[k];
            let taken = cp.taken.get();
            if taken != Taken::None && taken != Taken::Id(m) && cp.taken_t.get().is_some_and(|t| t > self.time) {
                continue;
            }
            if w.is_water(cp.x, cp.z) {
                continue;
            }
            let sc = w.cover_score(cp, thr[0], ty, thr[1], 0.9, 1.85);
            let d_me = dist2(cp.x, cp.z, u.x, u.z);
            let d_anchor = dist2(cp.x, cp.z, anchor_x, anchor_z);
            let d_thr = dist2(cp.x, cp.z, thr[0], thr[1]);
            let s = (if sc.hidden { 3.0 } else { 0.0 }) + (if sc.can_fire { 2.2 } else { 0.0 }) + sc.facing
                - d_me / 18.0
                - d_anchor / 14.0
                + (if d_thr < 25.0 { -3.0 } else { 0.0 })
                + (if d_thr > u.weapon.range { -2.0 } else { 0.0 });
            if s > bs {
                bs = s;
                best = Some((ob, k));
            }
        }
        if best.is_none() || bs < 2.0 {
            let mut tb: Option<CoverPick> = None;
            let mut ts = -1e9;
            for i in 0..18 {
                let a = i as f64 * 2.4;
                let r = 5.0 + (i % 6) as f64 * 4.0;
                let x = anchor_x + cos(a) * r;
                let z = anchor_z + sin(a) * r;
                if w.is_water(x, z) {
                    continue;
                }
                let y = w.h(x, z);
                let hid = !w.los(thr[0], ty, thr[1], x, y + 0.75, z);
                let shoot = w.los(x, y + 1.9, z, thr[0], ty, thr[1]);
                let s = (if hid { 3.0 } else { 0.0 }) + (if shoot { 2.2 } else { 0.0 })
                    - dist2(x, z, u.x, u.z) / 18.0
                    - dist2(x, z, anchor_x, anchor_z) / 14.0;
                if s > ts {
                    ts = s;
                    let (dx, dz) = (x - thr[0], z - thr[1]);
                    let l = or(hypot2(dx, dz), 1.0);
                    tb = Some(CoverPick { x, z, y, h: 1.0, nx: dx / l, nz: dz / l, terrain: true, spot: None });
                }
            }
            if let Some(tb) = tb
                && ts > bs
                && ts >= 3.0
            {
                return Some(tb);
            }
        }
        let (ob, k) = best?;
        let cp = &w.obstacles[ob].cover[k];
        cp.taken.set(Taken::Id(m));
        cp.taken_t.set(Some(self.time + 12.0));
        Some(CoverPick {
            x: cp.x,
            z: cp.z,
            y: cp.y,
            h: cp.h,
            nx: cp.nx,
            nz: cp.nz,
            terrain: false,
            spot: Some((ob, k)),
        })
    }
    fn ring_slot(&self, si: usize, m: u64, ox: f64, oz: f64, rr: f64, c: &Ctx) -> [f64; 2] {
        let (mut i, mut n) = (0, 0);
        let s = &self.squads[si];
        for s2 in &self.squads {
            let o2 = &s2.order;
            if s2.side != s.side || o2.ty != OrderType::Defend || o2.x != s.order.x || o2.z != s.order.z {
                continue;
            }
            for &q in &s2.members {
                if !c.u(q).vehicle {
                    if q == m {
                        i = n;
                    }
                    n += 1;
                }
            }
        }
        let a = i as f64 / max(1.0, n as f64) * PI * 2.0;
        let (ca, sa) = (cos(a), sin(a));
        let w = c.world;
        for k in [0.5, 0.35, 0.65, 0.2] {
            let x = ox + ca * rr * k;
            let z = oz + sa * rr * k;
            if w.is_water(x, z)
                || w.obstacles.iter().any(|o| {
                    (o.x - x).abs() < o.big_r + 1.0
                        && (o.z - z).abs() < o.big_r + 1.0
                        && dist2(o.x, o.z, x, z) < o.big_r + 1.0
                })
            {
                continue;
            }
            return [x, z];
        }
        [ox + ca * 3.0, oz + sa * 3.0]
    }
    #[allow(clippy::too_many_arguments)]
    fn vehicle_position(
        &self,
        si: usize,
        m: u64,
        want_x: f64,
        want_z: f64,
        standoff: f64,
        rf: Option<[f64; 2]>,
        push: bool,
        c: &Ctx,
    ) -> [f64; 2] {
        let Some(thr) = self.squads[si].threat.or(rf) else { return [want_x, want_z] };
        let w = c.world;
        let u = c.u(m);
        let ty = w.h(thr[0], thr[1]) + 1.6;
        let b0 = atan2(want_z - thr[1], want_x - thr[0]);
        let mut best = [want_x, want_z];
        let mut bs = -1e9;
        for i in -6..=6 {
            for dr in [0.0, 40.0, 80.0, 130.0] {
                let a = b0 + i as f64 * 0.2;
                let r = standoff + dr;
                let x = thr[0] + cos(a) * r;
                let z = thr[1] + sin(a) * r;
                if dist2(x, z, u.x, u.z) > 90.0 {
                    continue;
                }
                if w.is_water(x, z) {
                    continue;
                }
                let n = w.normal(x, z, 0.5);
                if n[1] < cos(if u.kind == UnitKind::Hovertank { 0.3 } else { 0.38 }) {
                    continue;
                }
                let at = self.nearest_at(si, x, z);
                if !push && at.is_some_and(|a| a.2 < Self::at_safe(u)) {
                    continue;
                }
                let top =
                    w.los(x, w.h(x, z) + (if u.kind == UnitKind::Mbt { 2.4 } else { 2.1 }), z, thr[0], ty, thr[1]);
                let hd =
                    top && w.hull_down(x, z, thr[0], ty, thr[1], 1.3, if u.kind == UnitKind::Mbt { 2.5 } else { 2.2 });
                let s = (if hd { 6.0 } else { 0.0 }) + (if top { 4.0 } else { -4.0 })
                    - dist2(x, z, u.x, u.z) / 30.0
                    - (i as f64).abs() * 0.15
                    - dr / 50.0;
                if s > bs {
                    bs = s;
                    best = [x, z];
                }
            }
        }
        best
    }

    fn act(&mut self, si: usize, m: u64, dt: f64, c: &Ctx) {
        let u = *c.u(m);
        let w = c.world;
        let time = self.time;
        {
            let a = self.ai.get_mut(&m).unwrap();
            a.supp = max(0.0, a.supp - dt * 0.35);
            if !u.alive {
                a.mv = None;
                a.fire = false;
                a.state = "dead";
                return;
            }
        }
        let o = self.squads[si].order.clone();
        let ms = self.alive(si, c);
        let n = ms.iter().position(|&q| q == m).unwrap();
        let nf = n as f64;
        let cx = self.squads[si].cx.unwrap_or(u.x);
        let cz = self.squads[si].cz.unwrap_or(u.z);
        {
            let a = self.ai.get_mut(&m).unwrap();
            a.fire = false;
            a.aim = None;
            a.aim_id = None;
            a.face = None;
            a.run = false;
            a.crouch = 0.0;
        }
        // sensor scan
        {
            let s = &mut self.squads[si];
            let nn = s.members.len() as f64;
            let base = match s.threat {
                Some(t) => atan2(-(t[0] - u.x), -(t[1] - u.z)),
                None => *s.scan_base.get_or_insert(u.yaw),
            };
            let sector =
                base + (if s.threat.is_some() { (nf - (nn - 1.0) / 2.0) * 0.35 } else { nf * 2.0 * PI / max(1.0, nn) });
            let k = ((time / 0.45 + m as f64).floor() % 4.0) as usize;
            self.ai.get_mut(&m).unwrap().look = Some(sector + [-0.6, -0.2, 0.2, 0.6][k]);
        }
        // ---- targeting
        let tgt = self.pick_target(si, m, c);
        let gun_h = u.gun.unwrap_or(u.eye);
        if let Some(tr) = &tgt {
            let tk = tr.borrow().clone();
            let (tpx, tpz) = (tk.px.unwrap_or(f64::NAN), tk.pz.unwrap_or(f64::NAN));
            let ty0 = tk.y.unwrap_or_else(|| w.h(tpx, tpz));
            let mut aim = [tpx, ty0 + tk.h * 0.6, tpz];
            for k in [0.88, 0.97] {
                if !w.los(u.x, u.y + gun_h, u.z, aim[0], aim[1], aim[2]) {
                    aim[1] = ty0 + tk.h * k;
                }
            }
            let s = &self.squads[si];
            let vol = ((time - s.volley0) % (T::VOLLEY_ON + T::VOLLEY_OFF)) < T::VOLLEY_ON;
            let can_see = tk.seen || (time - tk.t < 1.2);
            let suppress = !can_see
                && tk.conf > 0.5
                && dist2(tpx, tpz, u.x, u.z) < 140.0
                && (s.state == "contact" || s.state == "flank" || s.state == "defend");
            let clear = w.los(u.x, u.y + gun_h, u.z, aim[0], aim[1], aim[2]);
            let mut ok = clear && can_see;
            if !ok && (suppress || can_see) && ((time * 2.7 + m as f64 * 0.37) % 1.0) < 0.33 {
                let rc = w.raycast(u.x, u.y + gun_h, u.z, aim[0], aim[1], aim[2]);
                match rc {
                    Some(rc) if rc.ob.is_some() => {
                        let l = dist2(u.x, u.z, aim[0], aim[2]);
                        ok = (1.0 - rc.t) * l < 3.5;
                    }
                    None => ok = true,
                    _ => {}
                }
            }
            let a = self.ai.get_mut(&m).unwrap();
            a.aim_id = Some(tk.id.clone());
            a.aim = Some(aim);
            a.fire = vol && (u.up || u.prone) && ok && dist2(tpx, tpz, u.x, u.z) < u.weapon.range;
            a.note = format!("{}{}", if ok && can_see && clear { "engage " } else { "suppress " }, tk.kind.name());
        }
        if self.squads[si].freeze > 0.0 {
            let a = self.ai.get_mut(&m).unwrap();
            a.mv = None;
            a.state = "freeze";
            a.fire = false;
            return;
        }
        // ---- movement by squad state
        let st = self.squads[si].state;
        let mut dest: Option<[f64; 2]> = None;
        let nan = f64::NAN;
        if st == "advance" || st == "hold" || st == "regroup" {
            let (mut ox, mut oz) = (cx, cz);
            if st == "advance" {
                if o.ty == OrderType::Take || o.ty == OrderType::Defend {
                    ox = o.x.unwrap_or(nan);
                    oz = o.z.unwrap_or(nan);
                } else if o.ty == OrderType::Patrol && !o.points.is_empty() {
                    let s = &mut self.squads[si];
                    let p = o.points[s.patrol_i % o.points.len()];
                    ox = p[0];
                    oz = p[1];
                    if dist2(cx, cz, ox, oz) < 12.0 {
                        s.patrol_i += 1;
                    }
                }
            }
            if st == "regroup" {
                let r = self.squads[si].rally;
                ox = r.map_or(cx, |r| r[0]);
                oz = r.map_or(cz, |r| r[1]);
            }
            let (hx, hz) = (ox - cx, oz - cz);
            let hl = or(hypot2(hx, hz), 1.0);
            let (fx, fz) = (hx / hl, hz / hl);
            let rank = (nf / 2.0).ceil();
            let side = if n % 2 == 1 { 1.0 } else { -1.0 };
            let mut sx = cx + fx * min(12.0, hl) - fx * rank * 6.0 + -fz * side * rank * 7.0;
            let mut sz = cz + fz * min(12.0, hl) - fz * rank * 6.0 + fx * side * rank * 7.0;
            if u.vehicle && ms.iter().any(|&q| !c.u(q).vehicle) {
                let vehicles: Vec<u64> = ms.iter().copied().filter(|&q| c.u(q).vehicle).collect();
                let vi = vehicles.iter().position(|&q| q == m).unwrap();
                let vs = if vi % 2 == 1 { 1.0 } else { -1.0 };
                let back = 30.0 + (vi / 2) as f64 * 16.0;
                sx = cx - fx * back + -fz * vs * 12.0;
                sz = cz - fz * back + fx * vs * 12.0;
                let at = self.nearest_at(si, sx, sz);
                let sf = Self::at_safe(&u);
                if let Some((apx, apz, d)) = at
                    && d < sf
                {
                    let (ax, az) = (sx - apx, sz - apz);
                    let al = or(hypot2(ax, az), 1.0);
                    sx = apx + ax / al * sf;
                    sz = apz + az / al * sf;
                }
            }
            if hl < 8.0 && st == "advance" {
                sx = ox + cos(nf * 2.1) * (6.0 + nf * 3.0);
                sz = oz + sin(nf * 2.1) * (6.0 + nf * 3.0);
            }
            dest = Some([sx, sz]);
            let a = self.ai.get_mut(&m).unwrap();
            a.state = if st == "regroup" {
                "regroup"
            } else if hl < 10.0 {
                "on objective"
            } else {
                "advance"
            };
            if st == "hold" {
                dest = if dist2(u.x, u.z, cx, cz) > 25.0 { Some([cx, cz]) } else { None };
                a.state = "hold";
            }
        } else if st == "retreat" {
            let s = &self.squads[si];
            let a = &self.ai[&m];
            let moving = ((s.state_t / T::BOUND_T).floor() % 2.0) as usize == a.team;
            let rally = s.rally.unwrap();
            let a = self.ai.get_mut(&m).unwrap();
            if moving || u.vehicle {
                dest = Some([rally[0] + cos(nf * 1.7) * 8.0, rally[1] + sin(nf * 1.7) * 8.0]);
                a.run = true;
                a.state = "withdraw";
                if !u.vehicle {
                    a.fire = false;
                }
            } else {
                a.state = "cover withdrawal";
                dest = a.cover.map(|cv| [cv.x, cv.z]);
            }
        } else if st == "contact" || st == "flank" || st == "defend" || st == "assault" {
            if u.vehicle {
                let thr = self.squads[si].threat.unwrap_or([o.x.unwrap_or(u.x), o.z.unwrap_or(u.z)]);
                let at_k = self.nearest_at(si, u.x, u.z);
                let at_near = at_k.filter(|a| a.2 < Self::at_safe(&u) + 15.0);
                if self.ai[&m].fire {
                    self.ai.get_mut(&m).unwrap().last_fire_t = Some(time);
                }
                let fight_t = self.squads[si].fight_t.unwrap_or(f64::NAN);
                let push = fight_t > 30.0 && time - self.ai[&m].last_fire_t.unwrap_or(-1e9) > 30.0;
                let standoff = if push {
                    100.0
                } else if at_near.is_some() {
                    Self::at_safe(&u)
                } else if st == "assault" {
                    60.0
                } else {
                    120.0
                };
                let rf = match at_near {
                    Some((px, pz, _)) => [px, pz],
                    None => thr,
                };
                let (ax, az) = (u.x - rf[0], u.z - rf[1]);
                let al = or(hypot2(ax, az), 1.0);
                let wx = rf[0] + ax / al * max(standoff, min(al, 230.0));
                let wz = rf[1] + az / al * max(standoff, min(al, 230.0));
                let a = &self.ai[&m];
                if a.vdest.is_none()
                    || time - or(a.vdest_t.unwrap_or(0.0), 0.0) > 6.0
                    || a.vdest.is_some_and(|v| dist2(v[0], v[1], wx, wz) > 40.0)
                    || (at_near.is_some() && !a.was_at)
                {
                    let vd = self.vehicle_position(
                        si,
                        m,
                        wx,
                        wz,
                        standoff,
                        if at_near.is_some() { Some(rf) } else { None },
                        push,
                        c,
                    );
                    let a = self.ai.get_mut(&m).unwrap();
                    a.vdest = Some(vd);
                    a.vdest_t = Some(time);
                }
                let a = self.ai.get_mut(&m).unwrap();
                dest = a.vdest;
                a.was_at = at_near.is_some();
                a.state = if push {
                    "push in (no shot)"
                } else if at_near.is_some() {
                    "stand-off (AT)"
                } else {
                    "overwatch"
                };
                if let Some(tr) = &tgt {
                    let k = tr.borrow();
                    a.face = Some(atan2(-(k.px.unwrap_or(nan) - u.x), -(k.pz.unwrap_or(nan) - u.z)));
                } else if let Some((px, pz, _)) = at_near
                    && u.kind == UnitKind::Mbt
                {
                    a.face = Some(atan2(-(px - u.x), -(pz - u.z)));
                }
            } else if st == "assault" {
                let k = match &tgt {
                    Some(tr) => {
                        let k = tr.borrow();
                        Some([k.px.unwrap_or(nan), k.pz.unwrap_or(nan)])
                    }
                    None => self.squads[si].threat,
                };
                dest = k.map(|k| [k[0] + (nf - 1.0) * 4.0, k[1] + (n % 2) as f64 * 4.0]);
                let a = self.ai.get_mut(&m).unwrap();
                a.run = true;
                a.state = "assault";
            } else if st == "flank" && self.ai[&m].flanker {
                let f = self.squads[si].flank.unwrap();
                let df = dist2(u.x, u.z, f.x, f.z);
                if df > 8.0 {
                    dest = Some([f.x + (n % 3) as f64 * 3.0, f.z + (n % 2) as f64 * 3.0]);
                    let a = self.ai.get_mut(&m).unwrap();
                    a.run = true;
                    a.state = "flanking";
                    if a.supp < 0.5 {
                        a.fire = false;
                    }
                } else {
                    let need = self.ai[&m].cover.is_none_or(|cv| dist2(cv.x, cv.z, u.x, u.z) > 12.0);
                    if need {
                        let cv = self.choose_cover(si, m, f.x, f.z, 18.0, c);
                        self.ai.get_mut(&m).unwrap().cover = cv;
                    }
                    let a = self.ai.get_mut(&m).unwrap();
                    dest = a.cover.map(|cv| [cv.x, cv.z]);
                    a.state = "flank: engage";
                }
            } else if st == "defend" {
                let ox = o.x.unwrap_or(cx);
                let oz = o.z.unwrap_or(cz);
                let rr = o.r.unwrap_or(30.0);
                let ang = match self.squads[si].threat {
                    Some(t) => atan2(t[1] - oz, t[0] - ox),
                    None => nf * 1.3,
                };
                let a = &self.ai[&m];
                if a.cover.is_none() || time - or(a.cover_t.unwrap_or(0.0), 0.0) > 15.0 {
                    let cv = self.choose_cover(
                        si,
                        m,
                        ox + cos(ang + (nf - 1.0) * 0.5) * rr * 0.6,
                        oz + sin(ang + (nf - 1.0) * 0.5) * rr * 0.6,
                        rr,
                        c,
                    );
                    let a = self.ai.get_mut(&m).unwrap();
                    a.cover = cv;
                    a.cover_t = Some(time);
                }
                let a = &self.ai[&m];
                if a.cover.is_none() && (a.ring.is_none() || time - or(a.ring_t.unwrap_or(0.0), 0.0) > 15.0) {
                    let ring = self.ring_slot(si, m, ox, oz, rr, c);
                    let a = self.ai.get_mut(&m).unwrap();
                    a.ring = Some(ring);
                    a.ring_t = Some(time);
                }
                let a = self.ai.get_mut(&m).unwrap();
                dest = match a.cover {
                    Some(cv) => Some([cv.x, cv.z]),
                    None => a.ring,
                };
                a.state = "defend";
            } else {
                // fire and manoeuvre
                let state_t = self.squads[si].state_t;
                let bound_i = (state_t / T::BOUND_T).floor();
                let team = self.ai[&m].team;
                let moving = (bound_i % 2.0) as usize == team && state_t > 3.0;
                let threat = self.squads[si].threat;
                let obj = |u: &Unit| {
                    let ox = if o.ty == OrderType::Take { o.x.unwrap_or(nan) } else { threat.map_or(u.x, |t| t[0]) };
                    let oz = if o.ty == OrderType::Take { o.z.unwrap_or(nan) } else { threat.map_or(u.z, |t| t[1]) };
                    (ox, oz)
                };
                if self.ai[&m].bound_i != Some(bound_i) {
                    {
                        let a = self.ai.get_mut(&m).unwrap();
                        a.bound_i = Some(bound_i);
                        a.open_dest = None;
                    }
                    if moving && self.ai[&m].supp < 0.6 {
                        let (ox, oz) = obj(&u);
                        let (dx, dz) = (ox - u.x, oz - u.z);
                        let dl = or(hypot2(dx, dz), 1.0);
                        let step = min(26.0, max(0.0, dl - 35.0));
                        let cv = self.choose_cover(si, m, u.x + dx / dl * step, u.z + dz / dl * step, 22.0, c);
                        self.ai.get_mut(&m).unwrap().cover = cv;
                    } else if self.ai[&m].cover.is_none() {
                        let cv = self.choose_cover(si, m, u.x, u.z, 30.0, c);
                        self.ai.get_mut(&m).unwrap().cover = cv;
                    }
                }
                let a = &self.ai[&m];
                if a.bound_i == Some(bound_i) && a.cover.is_none() && moving && a.open_dest.is_none() {
                    let (ox, oz) = obj(&u);
                    let (dx, dz) = (ox - u.x, oz - u.z);
                    let dl = or(hypot2(dx, dz), 1.0);
                    let step = min(22.0, max(0.0, dl - 35.0));
                    self.ai.get_mut(&m).unwrap().open_dest =
                        Some([u.x + dx / dl * step + (nf - 1.5) * 3.0, u.z + dz / dl * step]);
                }
                let a = self.ai.get_mut(&m).unwrap();
                if !moving {
                    a.open_dest = None;
                }
                dest = match a.cover {
                    Some(cv) => Some([cv.x, cv.z]),
                    None => a.open_dest,
                };
                a.run = moving;
                a.state = if moving { "bound" } else { "cover / suppress" };
                if moving && dest.is_some_and(|d| dist2(d[0], d[1], u.x, u.z) > 3.0) && a.supp < 0.5 {
                    a.fire = false;
                }
            }
        }
        // suppression
        if self.ai[&m].supp > 0.75 && !u.vehicle && st != "retreat" {
            if self.ai[&m].cover.is_none_or(|cv| dist2(cv.x, cv.z, u.x, u.z) > 10.0) {
                let cv = self.choose_cover(si, m, u.x, u.z, 14.0, c);
                self.ai.get_mut(&m).unwrap().cover = cv;
            }
            let a = self.ai.get_mut(&m).unwrap();
            if let Some(cv) = a.cover {
                dest = Some([cv.x, cv.z]);
            }
            a.run = true;
            a.state = "suppressed";
            a.crouch = 1.0;
        }
        let a = self.ai.get_mut(&m).unwrap();
        if let Some(d) = dest
            && dist2(d[0], d[1], u.x, u.z) < 1.5
        {
            dest = None;
            if let Some(cv) = a.cover
                && !u.vehicle
            {
                a.crouch = if a.fire { if cv.h > 1.6 { 0.0 } else { 0.15 } } else { 1.0 };
            }
        }
        a.mv = dest;
        a.dest = dest;
        if Some(a.state) != a.prev_state {
            a.prev_state = Some(a.state);
            a.state_t0 = time;
        }
    }

    /// `AI.update(dt, targets)`: the members as the host has them now (`units`), the world query.
    pub fn update(&mut self, dt: f64, targets: &[Target], units: &[Unit], world: &World) {
        let c = Ctx { world, units: units.iter().map(|u| (u.id, *u)).collect() };
        self.time += dt;
        for si in 0..self.squads.len() {
            {
                let s = &mut self.squads[si];
                s.state_t += dt;
                s.link_down = max(0.0, s.link_down - dt);
                s.freeze = max(0.0, s.freeze - dt);
            }
            self.perceive(si, dt, targets, &c);
            self.squads[si].think_t -= dt;
            if self.squads[si].think_t <= 0.0 {
                self.squads[si].think_t = T::THINK;
                self.think(si, &c);
            }
            for m in self.squads[si].members.clone() {
                self.act(si, m, dt, &c);
            }
        }
        self.sounds.clear();
    }

    /// `AI.steerVel(m, speed)`: the member's destination as a velocity round obstacles.
    pub fn steer_vel(&self, u: &Unit, speed: f64, world: &World) -> [f64; 2] {
        let a = &self.ai[&u.id];
        let Some(mv) = a.mv else { return [0.0, 0.0] };
        let (dx, dz) = (mv[0] - u.x, mv[1] - u.z);
        let d = hypot2(dx, dz);
        if d < (if u.vehicle { 4.0 } else { 0.6 }) {
            return [0.0, 0.0];
        }
        let [ux, uz] = world.steer(
            u.x,
            u.z,
            dx,
            dz,
            if u.vehicle { 2.5 } else { 0.6 },
            if u.vehicle { 10.0 } else { 5.0 },
            match u.kind {
                UnitKind::Hovertank => 0.32,
                UnitKind::Mbt => 0.45,
                UnitKind::Strider => 0.0,
            },
        );
        let s = speed * min(1.0, d / 3.0);
        [ux * s, uz * s]
    }
}
