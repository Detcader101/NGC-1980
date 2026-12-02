//! The Marine on foot as the war's player (sim3 goal 4): what the war reads of him and what his rifle does to the war.
//!
//! - foot.js 347-357 (`F.pl`, `F.avatar`): craft.js's `PL` for the man on foot: kind 'foot', his place at the chest
//!   (`W.y + (prone ? 0.25 : tall * 0.58)`), his velocity with the deck's or the vehicle's under him (`F.platVel`),
//!   `landed` on the ground and not swimming, `hitR` by stance, `sight` 110 m, `capTime` 12 s, `detect` by stance,
//!   sprint and a shot in the last 3 s (marine.js 803 when the rich Marine is on: its stance blend). [`Player::on_foot`].
//! - marine.js 107-112: his rounds against the ground war's own units (`GS.unitT`): [`Sim::ground_hits`].
//! - marine.js 482-494 (`warHit`): a round of his arriving: on a ground war unit `GS.hitUnit(1, ammo, u, ...)`
//!   ([`Sim::hit_ground_unit`]); on one of the war's things `W.damage` by `WAR_DMG` ([`Sim::foot_round_hit`]).
//!
//! The rest of marine.js's reading of the war is the program's: the war's rounds passing him (`W.proj`, the cracks:
//! [`crate::Sim::rounds`]), the ground war's events for his voice (`Events::ground`), the war's units and the
//! structures his rounds may meet (the views). marinecare.js (casevac with the player) is not ported here.
use ngc_war::groundwar::groundsim::{GsKind, HitRes};
use ngc_war::tick::HitT;

use crate::view::V3;
use crate::{Player, Sim};

/// The man on foot as foot.js keeps him (the soldier slot `W`: feet, velocity, stance, height, sprint; `F.firedT`).
#[derive(Clone, Debug, PartialEq)]
pub struct Foot {
    /// His feet (`W.x`, `W.y`, `W.z`) and his velocity with the platform's under him (`W.v* + F.platVel`).
    pub feet: V3,
    pub vel: V3,
    /// 'stand', 'crouch', 'prone' (the rich Marine: `S.stanceT < 1 ? S.stanceTo : S.stance`).
    pub stance: String,
    /// His height (`W.tall`, m).
    pub tall: f64,
    pub sprinting: bool,
    /// Seconds since he last fired (`F.firedT`).
    pub fired_ago: f64,
    pub on_ground: bool,
    pub swim: bool,
    /// Alive and in the world (`F.alive && F.exists`).
    pub alive: bool,
}

/// marine.js 37 `WAR_DMG`: a round's damage on the war's things.
pub fn war_dmg(round: &str) -> Option<f64> {
    match round {
        "M193" | "M196" => Some(0.22),
        "M80" | "M62" => Some(0.35),
        "M1911" => Some(0.1),
        _ => None,
    }
}

/// `clamp(v, a, b)` as foot.js's (`Math.min(Math.max(v, a), b)`).
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    ngc_core::jsmath::min(ngc_core::jsmath::max(v, a), b)
}

impl Player {
    /// foot.js `F.pl` / `F.avatar`: the man on foot as the war reads him.
    pub fn on_foot(f: &Foot) -> Player {
        let st = f.stance.as_str();
        let ch = if st == "prone" { 0.25 } else { f.tall * 0.58 };
        let hit_r = match st {
            "stand" => 0.45,
            "crouch" => 0.4,
            "prone" => 0.35,
            _ => 0.45,
        };
        let base = match st {
            "stand" => 0.45,
            "crouch" => 0.32,
            "prone" => 0.18,
            _ => f64::NAN,
        };
        let detect =
            clamp(base + if f.sprinting { 0.12 } else { 0.0 } + if f.fired_ago < 3.0 { 0.25 } else { 0.0 }, 0.1, 1.0);
        let mut p = Player::flying("foot", "foot", [f.feet[0], f.feet[1] + ch, f.feet[2]], f.vel);
        p.alive = f.alive;
        p.landed = f.on_ground && !f.swim;
        p.hit_r = Some(hit_r);
        p.sight = Some(110.0);
        p.cap_time = Some(12.0);
        p.detect = Some(detect);
        p
    }
}

impl Sim {
    /// marine.js 107-112: the ground war's units a segment of his fire (`a` to `b`) enters, with the entry `t` (0..1
    /// along it) and whether each is a Marine (flesh) or a machine (armour); the dead are skipped (a STRIDER's wreck is
    /// not), so are the Marines taken away by a casevac and those more than the segment's length plus 8 m off. The man
    /// he is carrying (`Mr.care.hold`) is the program's to leave out.
    pub fn ground_hits(&self, a: V3, b: V3) -> Vec<(u64, f64, bool)> {
        let gs = &self.ground_war().sim;
        let l = ngc_core::jsmath::hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let mut out = Vec::new();
        for (k, u) in gs.units.iter().enumerate() {
            let mar = u.kind == GsKind::Marine;
            let evac = mar && u.mar().evac;
            if (!u.alive && u.kind != GsKind::Strider)
                || evac
                || (u.x - a[0]).abs() > l + 8.0
                || (u.z - a[2]).abs() > l + 8.0
            {
                continue;
            }
            let t = gs.unit_t(k, a, b, 0.0);
            if t < 0.0 {
                continue;
            }
            out.push((u.id, t, mar));
        }
        out
    }

    /// marine.js `warHit` on a ground war unit: `GS.hitUnit(1, ammo, u, x, y, z, dir, hp)` with the M60's rounds (M80,
    /// M62) as 'm60' (70 hp), the M1911's 36, the rest 'm16' (60). `dir`: the round's direction. None: no such unit.
    /// The hit's events are the step's (`Events::ground`).
    pub fn hit_ground_unit(&mut self, id: u64, round: &str, at: V3, dir: V3) -> Option<HitRes> {
        let gw = self.host.gw.as_mut()?;
        gw.sim.ix(id)?;
        let ammo = if round == "M80" || round == "M62" { "m60" } else { "m16" };
        let hp = if round == "M1911" {
            36.0
        } else if ammo == "m60" {
            70.0
        } else {
            60.0
        };
        let r = gw.sim.hit_unit(1, ammo, id, at, dir, Some(hp), &mut self.dice);
        self.host.harvest_ground();
        Some(r)
    }

    /// marine.js `warHit` on one of the war's things (`t` from [`Sim::hit_test`] or the program's own ray): `WAR_DMG`
    /// by round; a hull takes nothing; a ship's gun mount 0.4 of it unless ours; our own and neutral units nothing; an
    /// island's AA gun 0.7, its buildings 0.08; an aircraft or a RUNAWAY unit the whole. False: nothing done.
    pub fn foot_round_hit(&mut self, t: HitT, round: &str) -> bool {
        let Some(k) = war_dmg(round) else { return false };
        let dmg = match t {
            HitT::Gun(ship, _) => match self.war.unit(ship) {
                Some(s) if s.side != 1 => k * 0.4,
                _ => return false,
            },
            HitT::Struct(isl, i) => match self.war.islands.get(isl).and_then(|isle| isle.structs.get(i)) {
                Some(s) if s.side == 1 || s.side == 0 => return false,
                Some(s) => k * if s.kind == "aa" { 0.7 } else { 0.08 },
                None => return false,
            },
            HitT::Unit(id) => match self.war.unit(id) {
                Some(u) if u.dims || u.side == 1 || u.side == 0 => return false,
                Some(_) => k,
                None => return false,
            },
            HitT::Player => return false,
        };
        self.damage(t, dmg, 1);
        true
    }
}
