//! The player's helicopters landing troops (sim3 goal 3): units/air/airlift/airlift.js 345 (the Huey's squad out of both
//! doors: `war.ground.landing(unit, { squad: Q }, 1, I)`), units/air/rotary/ch46craft.js 49 (the player's Sea Knight's
//! stick off the ramp: `GW.landing(proxy, { squad: Q }, 1, I)`) and 92 (`war.rotary.blocked`: the AI Sea Knights keep
//! off the deck spot the player's Sea Knight stands on).
//!
//! In the JS the squad (`Q`, squad.js) is the craft's: made when the troops boarded, deployed along the craft's own
//! paths, then handed to the ground war, which walks it on (`Q.update`) and turns each figure into a Marine as it comes
//! off ("run"). Here the program hands the war the figures' paths, slots and delays; the war makes the squad in its
//! own people's pool (so it is drawn with the others: [`crate::Sim::squads`], `snap::Snapshot::squads`), deploys it
//! exactly as the craft's code does and lands it ([`ngc_war::groundwar::groundwar::GroundWar::landing`] with the
//! pool's stick). Its figures' build dice (their scale, their gait's phase) are the program's (`TroopFig::scale`,
//! `phase`): in the JS they were drawn when the squad was made at boarding, outside this call; the war draws none here.
use ngc_core::rng::Sfc32;
use ngc_war::rotwar::RotHooks;
use ngc_war::squad::{FigSt, Squad};

use crate::Sim;
use crate::view::V3;

/// The player's craft that put the troops down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TroopCraft {
    /// The UH-1 (airlift.js): "HUEY: n MARINES ASHORE ON <island>  -  THEY JOIN THE FIGHT".
    Huey,
    /// The CH-46E (ch46craft.js): "<island>: n MARINES OFF THE RAMP".
    SeaKnight,
}

/// One figure filing off: the path it walks (world points: the first where it appears, the door or the ramp; the
/// last where it steps off), the slot it runs to (`[x, z, yaw]`), its wait before it moves (s).
#[derive(Clone, Debug, PartialEq)]
pub struct TroopFig {
    pub path: Vec<V3>,
    pub slot: [f64; 3],
    pub delay: f64,
    /// The figure's size and its gait's phase (squad.js `scale`, `ph`: the program's figure's).
    pub scale: f64,
    pub phase: f64,
}

/// A squad put down on an island by the player's craft.
#[derive(Clone, Debug, PartialEq)]
pub struct TroopLanding {
    pub craft: TroopCraft,
    /// The island (`W.islands` index): it needs a pad (`I.pad`).
    pub island: usize,
    pub figs: Vec<TroopFig>,
}

/// What [`Sim::land_troops`] made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TroopsLanded {
    /// The squad in the people's pool (its figures are drawn from [`crate::Sim::squads`] until each is a Marine).
    pub squad: u64,
    /// The landing's proxy in the war (`type: 'squad'`).
    pub proxy: u64,
}

/// The landing's transport as the ground war names it: a handle that is none of the war's units (the JS's proxy is
/// the craft's own object, not in `W.units`; `fate` finds nothing, as for the Huey's `{ kind: 'huey', dead: false }`).
const TRANSPORT: u64 = 1 << 61;

impl Sim {
    /// airlift.js 345 / ch46craft.js 49: the player's craft has landed with a squad aboard and puts it out onto island
    /// `l.island`; the war's ground war takes it (the figures walk their paths, each becomes a Marine as it comes off,
    /// the landing's proxy holds or takes the island). The feed's line is the craft's. Err: no such island, or no pad
    /// on it, or no figures, or a figure without a path of two points. The program's checks before (the water, the
    /// deck, the island within 60 m: airlift.js 329-336) are its own.
    pub fn land_troops(&mut self, l: &TroopLanding) -> Result<TroopsLanded, String> {
        let name = match self.war.islands.get(l.island) {
            Some(i) if !i.name.is_empty() => i.name.clone(),
            _ => return Err("NO SUCH ISLAND".into()),
        };
        if l.figs.is_empty() {
            return Err("NO TROOPS".into());
        }
        if l.figs.iter().any(|f| f.path.len() < 2) {
            return Err("A FIGURE WITHOUT A PATH".into());
        }
        // createSquad({ side: 1, n, kind: 'marine' }) with the program's figures' builds, then Q.deploy and the craft's
        // own paths, slots and delays (airlift.js 341-342; ch46troops.js the same per figure)
        let mut q = Squad::new(1, l.figs.len() as f64, "marine", &mut Sfc32::new(0));
        q.state = "deploying".into();
        for (f, t) in q.figs.iter_mut().zip(&l.figs) {
            f.st = FigSt::Queue;
            f.path = Some(std::rc::Rc::new(t.path.clone()));
            f.wp = 0;
            f.x = t.path[0][0];
            f.y = t.path[0][1];
            f.z = t.path[0][2];
            f.delay = t.delay;
            f.slot = Some(t.slot);
            f.scale = t.scale;
            f.ph = t.phase;
        }
        let squad = {
            let mut pool = self.host.people.borrow_mut();
            pool.next += 1;
            let id = pool.next;
            pool.squads.push((id, q));
            id
        };
        self.host.time = self.war.time;
        let landed = self.host.landing(&mut self.war, TRANSPORT, squad, 1, Some(l.island), &mut self.dice);
        let n = l.figs.len();
        let line = match l.craft {
            TroopCraft::Huey => format!("HUEY: {n} MARINES ASHORE ON {name}  -  THEY JOIN THE FIGHT"),
            TroopCraft::SeaKnight => format!("{name}: {n} MARINES OFF THE RAMP"),
        };
        self.host.say(&line, "good");
        self.player_squads.push(squad);
        Ok(TroopsLanded { squad, proxy: landed.id })
    }

    /// (sim5, a mode's request R6) A squad of side `side` (1: Marines, 2: the RUNAWAY's machines, squad.js's kinds)
    /// put down at `at`, as the player's landings are ([`Sim::land_troops`]: the people's pool, then the ground war's
    /// landing on the island nearest `at` that has a pad), `men` figures (at least one) walking off a ring of 1.5 m
    /// round the point. For a mode's respawns at a forward spawn; nothing of the war calls it. Returns the squad's
    /// handle in the pool. No feed line (the mode says what it wants).
    pub fn add_squad(&mut self, side: u8, at: V3, men: u32) -> u64 {
        let n = men.max(1);
        let isl = (0..self.war.islands.len())
            .filter(|&i| !self.war.islands[i].cave)
            .min_by(|&a, &b| {
                let d = |i: usize| {
                    let p = self.war.islands[i].pad;
                    (p.x - at[0]).powi(2) + (p.z - at[2]).powi(2)
                };
                d(a).total_cmp(&d(b))
            })
            .unwrap_or(0);
        let kind = if side == 2 { "machine" } else { "marine" };
        let mut q = Squad::new(side, n as f64, kind, &mut Sfc32::new(0));
        q.state = "deploying".into();
        for (k, f) in q.figs.iter_mut().enumerate() {
            let a = k as f64 / n as f64 * std::f64::consts::TAU;
            let (x, z) = (at[0] + 1.5 * a.cos(), at[2] + 1.5 * a.sin());
            f.st = FigSt::Queue;
            f.path = Some(std::rc::Rc::new(vec![[x, at[1], z], [x + 0.5 * a.cos(), at[1], z + 0.5 * a.sin()]]));
            f.wp = 0;
            f.x = x;
            f.y = at[1];
            f.z = z;
            f.delay = 0.2 * k as f64;
            f.slot = Some([0.0, 0.0, 0.0]);
        }
        let squad = {
            let mut pool = self.host.people.borrow_mut();
            pool.next += 1;
            let id = pool.next;
            pool.squads.push((id, q));
            id
        };
        self.host.time = self.war.time;
        self.host.landing(&mut self.war, TRANSPORT, squad, side, Some(isl), &mut self.dice);
        squad
    }

    /// ch46craft.js 203 (`proxy.dying = proxy.dead = true`): the player's Sea Knight went down with figures of a squad
    /// it put out still aboard or on the ramp: they die with her (groundwar.js `updateLandings`: `Q.killAll()` when the
    /// transport is lost and figures are pending). Here at once, before the war's next step (the JS: in it, after the
    /// squad's walk that step).
    pub fn troops_lost(&mut self, squad: u64) {
        if !self.player_squads.contains(&squad) {
            return;
        }
        let mut pool = self.host.people.borrow_mut();
        if let Some((_, q)) = pool.squads.iter_mut().find(|(k, _)| *k == squad) {
            let pending = q.figs.iter().any(|f| matches!(f.st, FigSt::Aboard | FigSt::Queue | FigSt::Path));
            if pending {
                q.kill_all(true);
            }
        }
    }

    /// ch46craft.js 92 `war.rotary.blocked`: where the player's Sea Knight is while it is out (`D.present()`), None
    /// when it is not: the AI Sea Knights choose no deck spot within 16 m of it (rotary.js 48).
    pub fn set_player_sea_knight(&mut self, at: Option<[f64; 2]>) {
        self.host.pl_sea_knight = at;
    }
}
