//! A match: [`ModeState`], stepped from [`Intake`]s only; what a program draws; save and read back.
use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::def::{
    Decay, Empty, Mirror, ModeDef, OnTime, OrderKind, OrderOn, SpawnAt, Win, ZoneRef, ZoneRule, side_name,
};
use crate::intake::{Class, How, Intake, IslandAt, Loss, class_of_what};
use crate::join::Command;
use crate::resolve::{self, ResolveError, Resolved};

/// The seconds between two "CONTESTED" lines of one zone.
pub const CONTEST_FEED_EVERY: f64 = 30.0;

/// A zone of a match.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneState {
    pub name: String,
    /// The island it stands on (the war's index), if any.
    pub island: Option<usize>,
    /// Centre and radius (m): the ring a program draws.
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub rule: ZoneRule,
    /// Its place in the chain (0 the attacker's first).
    pub chain: Option<usize>,
    /// The balance: +1 held by side 1, -1 by side 2, 0 neutral (a program draws `|bal|` in the colour of its sign).
    pub bal: f64,
    /// Who holds it (0 nobody).
    pub holder: u8,
    /// The men counted inside by side (weighted), the last step.
    pub men: [f64; 2],
    /// A side that may not push it now (the chain's lock).
    pub locked: [bool; 2],
    /// Both sides inside.
    pub contested: bool,
    /// The side that moved it the last step (0: none).
    pub push: u8,
    /// The war time its holder took it (or the match began with it held).
    pub held_since: f64,
    /// The player was inside the last step.
    pub player_in: bool,
    /// A forward spawn open to each side.
    pub open: [bool; 2],
    contest_fed: f64,
}

/// A spawn point as a map screen draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct SpawnPoint {
    pub name: String,
    pub x: f64,
    pub z: f64,
    pub open: bool,
    /// Seconds until a forward point opens (it is held and counting).
    pub opens_in: Option<f64>,
}

/// A line of the mode's feed ("ALPHA (FORGE) TAKEN BY THE TASK FORCE").
#[derive(Clone, Debug, PartialEq)]
pub struct ModeLine {
    /// The match's time (s from its start).
    pub t: f64,
    pub text: String,
    /// Whose news it is (0: nobody's).
    pub side: u8,
}

/// How a match ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// 0: a draw.
    pub winner: u8,
    pub why: String,
    /// The match's time.
    pub t: f64,
}

/// One event's count and points for one side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub count: f64,
    pub side: f64,
    pub man: f64,
    /// (modes2) How many of `count` were the man's own (the player's: his share of a take, his kills).
    pub mine: f64,
}

/// (modes2) A zone taken or neutralised: the match's time, the zone's index, the side, and whether taken (false:
/// neutralised, the holder lost it).
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneEvent {
    pub t: f64,
    pub zone: usize,
    pub side: u8,
    pub taken: bool,
}

/// A match.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeState {
    pub def: ModeDef,
    /// The war's time at the start and at the last step.
    pub t0: f64,
    pub t: f64,
    pub zones: Vec<ZoneState>,
    /// The side scores and the player's own.
    pub scores: [f64; 2],
    pub player: f64,
    /// Lives left (the definition's `lives`; else 0).
    pub lives: [f64; 2],
    /// The hold clocks (s) of the first `hold` win.
    pub hold: [f64; 2],
    /// `"<side> <event>"` -> count and points.
    pub tally: BTreeMap<String, Tally>,
    /// Every line of the match.
    pub log: Vec<ModeLine>,
    /// (modes2) Every take and neutralisation, in order (the match record's timeline).
    pub takes: Vec<ZoneEvent>,
    /// The lines handed out by [`ModeState::take_feed`].
    pub fed: usize,
    pub outcome: Option<Outcome>,
    /// The sides' headquarters' pads (the `base` spawns), and their carriers as of the last step.
    pub bases: [Option<(usize, f64, f64)>; 2],
    pub carriers: [Option<[f64; 3]>; 2],
    /// The islands as of the last step (an `island` spawn's owner; the war's owners for the mirror).
    pub islands: Vec<IslandAt>,
    /// The kill table's counts already scored (`"side|what|cause|by"`), and war unit types' classes seen.
    pub kills_seen: BTreeMap<String, u32>,
    /// (modes2) `kills_seen` as the match began (the war's losses before it: not the match's).
    pub kills_at_start: BTreeMap<String, u32>,
    /// The sum of `kills_seen` (the kill table's total at the last step that read it).
    kills_total: u64,
    pub ty_class: BTreeMap<String, Class>,
    /// Each order's last target (zone index) and time.
    pub orders_last: Vec<(Option<usize>, f64)>,
    /// Each side's objective as last given to the war ([`Command::Objective`]; [`ModeState::objectives`]).
    pub objective: [Option<usize>; 2],
    /// The match's commands the program has not applied yet are returned by [`ModeState::step`]; this counts them.
    pub commands: u64,
}

fn end_of(side: u8) -> f64 {
    match side {
        1 => 1.0,
        2 => -1.0,
        _ => 0.0,
    }
}
fn toward(x: f64, target: f64, by: f64) -> f64 {
    if x < target { (x + by).min(target) } else { (x - by).max(target) }
}
fn d2(ax: f64, az: f64, bx: f64, bz: f64) -> f64 {
    (ax - bx) * (ax - bx) + (az - bz) * (az - bz)
}

impl ModeState {
    /// Starts a match on the world as `first` says it is (its time is the match's zero) with the terrain's height
    /// `height` (only a hill reads it). The commands put the war in the mode's starting order (the islands of its
    /// zones to their holders when it mirrors them; the first orders).
    pub fn new(
        def: ModeDef,
        first: &Intake,
        height: &dyn Fn(f64, f64) -> f64,
    ) -> Result<(ModeState, Vec<Command>), ResolveError> {
        let zones = resolve::zones(&def, &first.islands, height)?;
        let t0 = first.time;
        let base = |s: u8| resolve::hq(&first.islands, s).map(|i| (i.index, i.pad[0], i.pad[1]));
        let lives = def.lives.as_ref().map_or([0.0; 2], |l| l.start);
        let mut st = ModeState {
            t0,
            t: t0,
            zones: zones.into_iter().map(ModeState::zone).collect(),
            scores: [0.0; 2],
            player: 0.0,
            lives,
            hold: [0.0; 2],
            tally: BTreeMap::new(),
            log: Vec::new(),
            takes: Vec::new(),
            fed: 0,
            outcome: None,
            bases: [base(1), base(2)],
            carriers: [None; 2],
            islands: first.islands.clone(),
            kills_seen: BTreeMap::new(),
            kills_at_start: BTreeMap::new(),
            kills_total: 0,
            ty_class: BTreeMap::new(),
            orders_last: vec![(None, f64::NEG_INFINITY); def.orders.len()],
            objective: [None; 2],
            commands: 0,
            def,
        };
        st.see(first);
        if let Some(rows) = &first.kill_rows {
            // what the war lost before the match is not the match's
            for r in rows {
                st.kills_seen.insert(format!("{}|{}|{}|{}", r.side, r.what, r.cause, r.by), r.n);
            }
            st.kills_total = st.kills_seen.values().map(|&n| u64::from(n)).sum();
            st.kills_at_start.clone_from(&st.kills_seen);
        }
        let mut cmds = Vec::new();
        if st.def.mirror == Mirror::Hold {
            // R1: the war's own capture of the zones' islands locked off for the match (in the zones' order)
            for z in &st.zones {
                if let Some(i) = z.island
                    && !cmds.contains(&Command::Lock { island: i, lock: true })
                {
                    cmds.push(Command::Lock { island: i, lock: true });
                }
            }
        }
        if st.def.mirror != Mirror::None && st.def.hand_over {
            for z in &st.zones {
                if let Some(i) = z.island
                    && z.holder != 0
                    && st.islands.iter().find(|x| x.index == i).is_some_and(|x| x.owner != z.holder)
                {
                    cmds.push(Command::SetOwner { island: i, side: z.holder });
                }
            }
        }
        let title = st.def.title.clone();
        st.line(0, format!("{title}: THE MATCH BEGINS"));
        st.orders(&mut cmds);
        st.objectives_step(&mut cmds);
        st.commands += cmds.len() as u64;
        Ok((st, cmds))
    }

    fn zone(z: Resolved) -> ZoneState {
        ZoneState {
            name: z.name,
            island: z.island,
            x: z.x,
            z: z.z,
            r: z.r,
            rule: z.rule,
            chain: z.chain,
            bal: end_of(z.holder),
            holder: z.holder,
            men: [0.0; 2],
            locked: [false; 2],
            contested: false,
            push: 0,
            held_since: f64::NEG_INFINITY,
            player_in: false,
            open: [false; 2],
            contest_fed: f64::NEG_INFINITY,
        }
    }

    /// The match's time (s since its start).
    pub fn clock(&self) -> f64 {
        self.t - self.t0
    }

    fn line(&mut self, side: u8, text: String) {
        self.log.push(ModeLine { t: self.clock(), text, side });
    }

    /// The feed's new lines since the last call.
    pub fn take_feed(&mut self) -> &[ModeLine] {
        let from = self.fed;
        self.fed = self.log.len();
        &self.log[from..]
    }

    fn see(&mut self, i: &Intake) {
        self.islands.clone_from(&i.islands);
        self.carriers = [None; 2];
        for &(s, p) in &i.carriers {
            if (s == 1 || s == 2) && self.carriers[s as usize - 1].is_none() {
                self.carriers[s as usize - 1] = Some(p);
            }
        }
        for (t, c) in &i.classes {
            self.ty_class.entry(t.clone()).or_insert(*c);
        }
    }

    /// Awards `count` of the first event of `keys` the score table names (none: counted under the first, no points).
    fn award(&mut self, side: u8, keys: &[String], count: f64, man: bool) {
        if !(side == 1 || side == 2) || count == 0.0 {
            return;
        }
        let hit = keys.iter().find(|k| self.def.score.contains_key(*k));
        let key = hit.unwrap_or(&keys[0]).clone();
        let p = hit.map_or_else(Default::default, |k| self.def.score[k]);
        let s = side as usize - 1;
        self.scores[s] += p.side * count;
        let m = if man { p.man * count } else { 0.0 };
        self.player += m;
        let t = self.tally.entry(format!("{side} {key}")).or_default();
        t.count += count;
        t.side += p.side * count;
        t.man += m;
        if man {
            t.mine += count;
        }
    }

    /// The zone a win names.
    pub fn zone_of(&self, r: &ZoneRef) -> Option<usize> {
        match r {
            ZoneRef::Last => (!self.zones.is_empty()).then(|| self.zones.len() - 1),
            ZoneRef::Name(n) => self.zones.iter().position(|z| z.name == *n || z.name.starts_with(&format!("{n} "))),
        }
    }

    /// The zone at chain place `k`.
    fn chain_at(&self, k: usize) -> Option<usize> {
        self.zones.iter().position(|z| z.chain == Some(k))
    }

    /// Steps the match to the intake's time. Deterministic: the same intakes give the same state. The commands are
    /// for the war ([`crate::join`]); none once the match is over.
    pub fn step(&mut self, i: &Intake) -> Vec<Command> {
        let mut cmds = Vec::new();
        if self.outcome.is_some() {
            return cmds;
        }
        let dt = (i.time - self.t).max(0.0);
        self.t = self.t.max(i.time);
        self.see(i);
        self.zones_step(i, dt, &mut cmds);
        self.hold_step(dt);
        self.spawns_step();
        self.losses(i);
        for s in &i.saves {
            self.award(s.side, &["save".into()], 1.0, s.player);
        }
        for p in &i.passengers {
            self.award(p.side, &["passenger_delivered".into()], p.delivered as f64, p.player);
            self.award(p.side, &["passenger_lost".into()], p.lost as f64, p.player);
        }
        self.orders(&mut cmds);
        self.objectives_step(&mut cmds);
        self.wins(i, &mut cmds);
        self.commands += cmds.len() as u64;
        cmds
    }

    fn zones_step(&mut self, i: &Intake, dt: f64, cmds: &mut Vec<Command>) {
        let chain_lock = self.def.chain.as_ref().is_some_and(|c| c.lock);
        let attacker = self.def.chain.as_ref().map_or(0, |c| c.attacker);
        let last = self.zones.iter().filter_map(|z| z.chain).max();
        let psides: Vec<u8> = i.men.iter().filter(|m| m.player).map(|m| m.side).collect();
        for k in 0..self.zones.len() {
            // the chain's lock, from the holders as the step begins
            let mut locked = [false; 2];
            if chain_lock && let Some(c) = self.zones[k].chain {
                for s in [1u8, 2] {
                    let own_end = if s == attacker { c == 0 } else { Some(c) == last };
                    let nb = if s == attacker { c.checked_sub(1) } else { Some(c + 1) };
                    locked[s as usize - 1] =
                        !own_end && nb.and_then(|n| self.chain_at(n)).is_none_or(|n| self.zones[n].holder != s);
                }
            }
            let z = &mut self.zones[k];
            z.locked = locked;
            let (mut men, mut player_in) = ([0.0f64; 2], false);
            let r2 = z.r * z.r;
            for m in &i.men {
                if !(m.side == 1 || m.side == 2) {
                    continue;
                }
                let w = match m.how {
                    How::Foot => z.rule.foot,
                    How::Vehicle => z.rule.vehicle,
                    How::Landed => z.rule.landed,
                    How::Flying => 0.0,
                };
                if w > 0.0 && d2(m.pos[0], m.pos[2], z.x, z.z) <= r2 {
                    men[m.side as usize - 1] += w;
                    player_in |= m.player;
                }
            }
            z.men = men;
            z.player_in = player_in;
            let was_contested = z.contested;
            z.contested = men[0] > 0.0 && men[1] > 0.0;
            z.push = 0;
            let rule = z.rule;
            if men[0] != men[1] {
                let w: u8 = if men[0] > men[1] { 1 } else { 2 };
                if !locked[w as usize - 1] {
                    let margin = (men[0] - men[1]).abs();
                    let mult = if rule.margin_speeds { margin.min(rule.max_mult) } else { 1.0 };
                    z.bal = toward(z.bal, end_of(w), 2.0 / rule.take_s * mult * dt);
                    z.push = w;
                }
            } else if men[0] == 0.0 {
                match rule.empty {
                    Empty::Stay => {}
                    Empty::Holder => z.bal = toward(z.bal, end_of(z.holder), 2.0 / rule.drift_s * dt),
                    Empty::Neutral => z.bal = toward(z.bal, 0.0, 2.0 / rule.drift_s * dt),
                }
            }
            let fresh_contest = z.contested && !was_contested && self.t - z.contest_fed >= CONTEST_FEED_EVERY;
            if fresh_contest {
                z.contest_fed = self.t;
            }
            let name = z.name.clone();
            if fresh_contest {
                let holder = z.holder;
                self.line(holder, format!("{name} CONTESTED"));
            }
            // a holder loses it at neutral; a side takes it at its end
            let z = &mut self.zones[k];
            let mut events: Vec<(u8, bool)> = Vec::new(); // (side, taken?) in order
            if (z.holder == 1 && z.bal <= 0.0) || (z.holder == 2 && z.bal >= 0.0) {
                events.push((3 - z.holder, false));
                z.holder = 0;
            }
            if z.holder == 0 && (z.bal >= 1.0 || z.bal <= -1.0) {
                let s = if z.bal >= 1.0 { 1 } else { 2 };
                z.holder = s;
                z.held_since = self.t;
                events.push((s, true));
            }
            let (pin, isl) = (z.player_in, z.island);
            for (s, taken) in events {
                let man = pin && psides.contains(&s);
                let t = self.clock();
                self.takes.push(ZoneEvent { t, zone: k, side: s, taken });
                if taken {
                    self.award(s, &["zone_taken".into()], 1.0, man);
                    self.line(s, format!("{name} TAKEN BY THE {}", side_name(s)));
                    if let Some(isl) = isl
                        && self.def.mirror != Mirror::None
                    {
                        cmds.push(Command::SetOwner { island: isl, side: s });
                    }
                } else {
                    let by_push = self.zones[k].push == s;
                    if by_push {
                        self.award(s, &["zone_neutralised".into()], 1.0, man);
                    }
                    self.line(s, format!("{name} NEUTRALISED"));
                }
            }
            // (the first pass's referee, a SetOwner every 2 s while the war disagreed, is gone: with Mirror::Hold the
            // war's own capture of the zones' islands is locked off, sim5 R1, from the attach)
            // time held with men inside
            let z = &self.zones[k];
            if z.holder != 0 && z.men[z.holder as usize - 1] > 0.0 && dt > 0.0 {
                let (h, man) = (z.holder, z.player_in && psides.contains(&z.holder));
                self.award(h, &["zone_held_s".into()], dt, man);
            }
        }
    }

    fn hold_step(&mut self, dt: f64) {
        let Some((zone, presence, decay)) = self.def.wins.iter().find_map(|w| match w {
            Win::Hold { zone, presence, decay, .. } => Some((zone.clone(), *presence, *decay)),
            _ => None,
        }) else {
            return;
        };
        let Some(k) = self.zone_of(&zone) else { return };
        for s in [1u8, 2] {
            let z = &self.zones[k];
            let si = s as usize - 1;
            if z.holder == s && (!presence || z.men[si] > 0.0) {
                self.hold[si] += dt;
            } else {
                match decay {
                    Decay::Keep => {}
                    Decay::Fall { rate } => self.hold[si] = (self.hold[si] - rate * dt).max(0.0),
                    Decay::Reset => self.hold[si] = 0.0,
                }
            }
        }
    }

    /// A side's spawn sets' forward rule (the first set of the side that has `forward`).
    fn forward_rule(&self, side: u8) -> Option<(f64, bool)> {
        self.def
            .spawns
            .iter()
            .find(|s| s.side == side && s.points.contains(&SpawnAt::Forward))
            .map(|s| (s.open_after_s, s.closed_contested))
    }

    fn forward_open(&self, k: usize, side: u8) -> (bool, Option<f64>) {
        let z = &self.zones[k];
        let Some((after, closed)) = self.forward_rule(side) else { return (false, None) };
        if z.holder != side {
            return (false, None);
        }
        let held = if z.held_since.is_finite() { self.t - z.held_since } else { f64::INFINITY };
        if held < after {
            return (false, Some(after - held));
        }
        (!(closed && z.contested), None)
    }

    fn spawns_step(&mut self) {
        for k in 0..self.zones.len() {
            for s in [1u8, 2] {
                let (open, _) = self.forward_open(k, s);
                let was = self.zones[k].open[s as usize - 1];
                self.zones[k].open[s as usize - 1] = open;
                if open && !was && self.zones[k].held_since.is_finite() {
                    let name = self.zones[k].name.clone();
                    self.line(s, format!("FORWARD SPAWN OPEN AT {name}"));
                }
            }
        }
    }

    /// The spawn points of a side, as a map screen draws them, in the definition's order.
    pub fn spawn_points(&self, side: u8) -> Vec<SpawnPoint> {
        let mut out = Vec::new();
        for set in self.def.spawns.iter().filter(|s| s.side == side) {
            for p in &set.points {
                match p {
                    SpawnAt::Base => {
                        if let Some((isl, x, z)) = self.bases[side as usize - 1] {
                            let lost = self.zones.iter().any(|zz| zz.island == Some(isl) && zz.holder != side);
                            let name =
                                self.islands.iter().find(|i| i.index == isl).map_or("BASE".into(), |i| i.name.clone());
                            out.push(SpawnPoint { name, x, z, open: !lost, opens_in: None });
                        }
                    }
                    SpawnAt::Carrier => {
                        if let Some(c) = self.carriers[side as usize - 1] {
                            out.push(SpawnPoint {
                                name: "CARRIER".into(),
                                x: c[0],
                                z: c[2],
                                open: true,
                                opens_in: None,
                            });
                        }
                    }
                    SpawnAt::Island(n) => {
                        if let Some(i) = self.islands.iter().find(|i| i.name == *n) {
                            out.push(SpawnPoint {
                                name: n.clone(),
                                x: i.pad[0],
                                z: i.pad[1],
                                open: i.owner == side,
                                opens_in: None,
                            });
                        }
                    }
                    SpawnAt::Forward => {
                        for k in 0..self.zones.len() {
                            let (open, opens_in) = self.forward_open(k, side);
                            if self.zones[k].holder == side {
                                let z = &self.zones[k];
                                out.push(SpawnPoint { name: z.name.clone(), x: z.x, z: z.z, open, opens_in });
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// When a man of `side` who died at war time `died` may come back (the side's first spawn set's delay).
    pub fn respawn_at(&self, side: u8, died: f64) -> f64 {
        died + self.def.spawns.iter().find(|s| s.side == side).map_or(0.0, |s| s.delay_s)
    }

    fn losses(&mut self, i: &Intake) {
        let mut all: Vec<(Loss, f64)> = Vec::new();
        // the table only grows: the same total of losses is the same table (a step without a loss costs one sum)
        let total = i.kill_rows.as_ref().map(|rows| rows.iter().map(|r| u64::from(r.n)).sum::<u64>());
        if let Some(rows) = &i.kill_rows
            && total != Some(self.kills_total)
        {
            self.kills_total = total.unwrap_or(0);
            for r in rows {
                let key = format!("{}|{}|{}|{}", r.side, r.what, r.cause, r.by);
                let seen = self.kills_seen.get(&key).copied().unwrap_or(0);
                if r.n <= seen {
                    continue;
                }
                self.kills_seen.insert(key, r.n);
                let tc = &self.ty_class;
                if let Some(class) = class_of_what(&r.what, |t| tc.get(t).copied()) {
                    let l = Loss { side: r.side, class, cause: r.cause.clone(), by: r.by, player: r.cause == "player" };
                    all.push((l, (r.n - seen) as f64));
                }
            }
        } else if i.kill_rows.is_none() {
            all.extend(i.losses.iter().map(|l| (l.clone(), 1.0)));
        }
        for (l, n) in all {
            let c = l.class.key();
            self.award(l.side, &[format!("lost:{c}")], n, false);
            if let Some(lv) = &self.def.lives
                && (l.side == 1 || l.side == 2)
            {
                let cost = lv.cost.get(c).copied().unwrap_or(0.0);
                self.lives[l.side as usize - 1] -= cost * n;
            }
            if l.by == l.side {
                self.award(l.by, &[format!("teamkill:{c}"), "teamkill".into()], n, l.player);
            } else if l.by == 1 || l.by == 2 {
                self.award(l.by, &[format!("kill:{c}:{}", l.cause), format!("kill:{c}"), "kill".into()], n, l.player);
            }
        }
    }

    /// The zone a side would take next (the order's target): the first zone in the chain (from its own end) it may
    /// push and does not hold; without a chain, the first zone it does not hold.
    pub fn next_zone(&self, side: u8) -> Option<usize> {
        let si = side as usize - 1;
        if let Some(c) = &self.def.chain {
            // the chain from the side's own end (its places run 0..n; no allocation: a step asks this four times)
            let n = self.zones.iter().filter(|z| z.chain.is_some()).count();
            return (0..n)
                .map(|j| if side == c.attacker { j } else { n - 1 - j })
                .filter_map(|ck| self.chain_at(ck))
                .find(|&k| self.zones[k].holder != side && !self.zones[k].locked[si]);
        }
        (0..self.zones.len()).find(|&k| self.zones[k].holder != side)
    }

    /// The island an order for zone `k` goes to: the zone's own, else the nearest to it; never a cave island (the war
    /// refuses a drone to one: "CAVE ISLANDS: STEAL THE POD FROM THE CAVE"; such a zone gets no order).
    fn order_island(&self, k: usize) -> Option<usize> {
        let cave = |i: &IslandAt| i.kind == "hq" || i.kind == "fortress";
        let z = &self.zones[k];
        if let Some(n) = z.island {
            return self.islands.iter().find(|i| i.index == n).filter(|i| !cave(i)).map(|i| i.index);
        }
        let mut best: Option<(usize, f64)> = None;
        for i in self.islands.iter().filter(|i| !cave(i)) {
            let d = d2(i.x, i.z, z.x, z.z);
            if best.is_none_or(|(_, b)| d < b) {
                best = Some((i.index, d));
            }
        }
        best.map(|b| b.0)
    }

    /// The zone a side defends: the one the other side goes for next, while this side holds it.
    pub fn defend_zone(&self, side: u8) -> Option<usize> {
        self.next_zone(3 - side).filter(|&k| self.zones[k].holder == side)
    }

    /// The island the war's commander of `side` should fight for now (sim5 R2): its next zone's, else the zone it
    /// defends; a zone off the islands (a point, a hill): the island nearest it that is not a cave. None: no zone to
    /// fight for (a mode without zones gives none, and the war's commanders choose as in the campaign).
    pub fn objectives(&self) -> [Option<usize>; 2] {
        [1u8, 2].map(|s| {
            let k = self.next_zone(s).or_else(|| self.defend_zone(s))?;
            self.zones[k].island.or_else(|| self.order_island(k))
        })
    }

    /// A [`Command::Objective`] for each side whose objective changed (a None after a Some is given too: the war's
    /// commander then chooses for itself again).
    fn objectives_step(&mut self, cmds: &mut Vec<Command>) {
        let want = self.objectives();
        for s in [1u8, 2] {
            let k = s as usize - 1;
            if want[k] != self.objective[k] {
                self.objective[k] = want[k];
                cmds.push(Command::Objective { side: s, island: want[k] });
            }
        }
    }

    fn orders(&mut self, cmds: &mut Vec<Command>) {
        for n in 0..self.def.orders.len() {
            let o = self.def.orders[n].clone();
            let target = match o.on {
                OrderOn::Next => self.next_zone(o.side),
                OrderOn::Defend => self.defend_zone(o.side),
            };
            let (last, at) = self.orders_last[n];
            let again = o.every_s > 0.0 && self.t - at >= o.every_s;
            let Some(k) = target else {
                self.orders_last[n].0 = None;
                continue;
            };
            // strong enough there already (the zone's count of the last step): not now, and not counted as given
            if o.below.is_some_and(|b| self.zones[k].men[o.side as usize - 1] >= b) {
                continue;
            }
            // a squad is a wave: at most one every `every_s` whatever its zone (a new zone does not call one at once, or
            // an attack would be put down at each next zone the moment the last falls); an order: at once for a new zone
            let wave = matches!(o.kind, OrderKind::Squad { .. });
            if (last == Some(k) || wave) && !again {
                continue;
            }
            let (cmd, text) = match o.kind {
                OrderKind::Drone | OrderKind::Escort => {
                    let Some(isl) = self.order_island(k) else { continue };
                    let name = self.islands.iter().find(|i| i.index == isl).map_or(String::new(), |i| i.name.clone());
                    if o.kind == OrderKind::Drone {
                        (Command::SendDrone { island: isl }, format!("MARINES ORDERED TO {name}"))
                    } else {
                        (Command::SendEscort { island: isl }, format!("CAP ORDERED OVER {name}"))
                    }
                }
                OrderKind::Squad { men } => {
                    let z = &self.zones[k];
                    let y = z.island.and_then(|n| self.islands.iter().find(|i| i.index == n)).map_or(0.0, |i| i.pad_h);
                    // a defence at the centre; an attack at the rim on its own side (three quarters of the radius out
                    // toward its base), so that two sides put down at one zone do not start in one heap
                    let (mut x, mut zz) = (z.x, z.z);
                    if o.on == OrderOn::Next
                        && let Some((_, bx, bz)) = self.bases[o.side as usize - 1]
                    {
                        let d = (bx - z.x).hypot(bz - z.z);
                        if d > 1.0 {
                            x += (bx - z.x) / d * 0.75 * z.r;
                            zz += (bz - z.z) / d * 0.75 * z.r;
                        }
                    }
                    let verb = if o.on == OrderOn::Defend { "REINFORCE" } else { "PUT DOWN AT" };
                    (
                        Command::AddSquad { side: o.side, at: [x, y, zz], men },
                        format!("{men} MEN OF THE {} {verb} {}", side_name(o.side), z.name),
                    )
                }
            };
            self.orders_last[n] = (Some(k), self.t);
            self.line(o.side, text);
            cmds.push(cmd);
        }
    }

    fn wins(&mut self, i: &Intake, cmds: &mut Vec<Command>) {
        let better = |a: [f64; 2]| {
            if a[0] > a[1] {
                1
            } else if a[1] > a[0] {
                2
            } else {
                0
            }
        };
        let mut out: Option<(u8, String)> = None;
        for w in &self.def.wins {
            out = match w {
                Win::Zone { side, zone } => self.zone_of(zone).and_then(|k| {
                    (self.zones[k].holder == *side)
                        .then(|| (*side, format!("{} HOLDS {}", side_name(*side), self.zones[k].name)))
                }),
                Win::Hold { zone, limit, .. } => {
                    let name = self.zone_of(zone).map_or(String::new(), |k| self.zones[k].name.clone());
                    let over = [self.hold[0] >= *limit, self.hold[1] >= *limit];
                    (over[0] || over[1]).then(|| {
                        let s = if over[0] && over[1] {
                            better(self.hold).max(1)
                        } else if over[0] {
                            1
                        } else {
                            2
                        };
                        (s, format!("{} HELD {name} FOR {:.0} S", side_name(s), limit))
                    })
                }
                Win::Score { limit } => {
                    let over = [self.scores[0] >= *limit, self.scores[1] >= *limit];
                    (over[0] || over[1]).then(|| {
                        let s = if over[0] && over[1] {
                            better(self.scores)
                        } else if over[0] {
                            1
                        } else {
                            2
                        };
                        (s, format!("SCORE LIMIT {limit:.0}"))
                    })
                }
                Win::Time { limit, then } => (self.clock() >= *limit).then(|| {
                    let s = match then {
                        OnTime::Side(s) => *s,
                        OnTime::Score => better(self.scores),
                        OnTime::Hold => match better(self.hold) {
                            0 => better(self.scores),
                            s => s,
                        },
                        OnTime::Draw => 0,
                    };
                    (s, format!("TIME LIMIT {:.0} MIN", limit / 60.0))
                }),
                Win::Lives => {
                    let spent = [self.lives[0] <= 0.0, self.lives[1] <= 0.0];
                    (spent[0] || spent[1]).then(|| {
                        let s = if spent[0] && spent[1] {
                            0
                        } else if spent[0] {
                            2
                        } else {
                            1
                        };
                        (s, "LIVES SPENT".to_string())
                    })
                }
                Win::War => i.war_over.as_ref().map(|(r, why)| {
                    let s = match r.as_str() {
                        "win" => 1,
                        "lose" => 2,
                        _ => 0,
                    };
                    (s, why.clone())
                }),
            };
            if out.is_some() {
                break;
            }
        }
        if let Some((winner, why)) = out {
            let text =
                if winner == 0 { format!("A DRAW: {why}") } else { format!("THE {} WINS: {why}", side_name(winner)) };
            self.line(winner, text);
            self.outcome = Some(Outcome { winner, why: why.clone(), t: self.clock() });
            cmds.push(Command::End { winner, why });
        }
    }

    /// One line for the screen: `TASK FORCE 120  RUNAWAY 80  12:31` (and the hold clocks in a hold match).
    pub fn score_line(&self) -> String {
        let c = self.clock().max(0.0);
        let mut s = format!(
            "{} {:.0}  {} {:.0}  {:02}:{:02}",
            side_name(1),
            self.scores[0],
            side_name(2),
            self.scores[1],
            (c / 60.0).floor() as u64,
            (c % 60.0).floor() as u64
        );
        if self.def.wins.iter().any(|w| matches!(w, Win::Hold { .. })) {
            s += &format!("  HOLD {:.0} / {:.0}", self.hold[0], self.hold[1]);
        }
        if self.def.lives.is_some() {
            s += &format!("  LIVES {:.0} / {:.0}", self.lives[0], self.lives[1]);
        }
        s
    }

    // ------------------------------------------------------------------------------------------ save, read back

    /// The match as JSON (the definition's own JSON inside; every number reads back to the bit).
    pub fn save(&self) -> Value {
        let f = |x: f64| if x.is_finite() { json!(x) } else { Value::Null };
        let zones: Vec<Value> = self
            .zones
            .iter()
            .map(|z| {
                json!({
                    "name": z.name, "island": z.island, "x": z.x, "z": z.z, "r": z.r, "chain": z.chain,
                    "bal": z.bal, "holder": z.holder, "men": z.men, "locked": z.locked, "contested": z.contested,
                    "push": z.push, "held_since": f(z.held_since), "player_in": z.player_in, "open": z.open,
                    "contest_fed": f(z.contest_fed),
                })
            })
            .collect();
        let tally: serde_json::Map<String, Value> =
            self.tally.iter().map(|(k, t)| (k.clone(), json!([t.count, t.side, t.man, t.mine]))).collect();
        let log: Vec<Value> = self.log.iter().map(|l| json!([l.t, l.text, l.side])).collect();
        let isl: Vec<Value> = self
            .islands
            .iter()
            .map(|i| json!([i.index, i.name, i.kind, i.owner, i.x, i.z, i.r, i.pad, i.pad_h]))
            .collect();
        json!({
            "def": self.def.source, "t0": self.t0, "t": self.t, "zones": zones, "scores": self.scores,
            "player": self.player, "lives": self.lives, "hold": self.hold, "tally": tally, "log": log, "fed": self.fed,
            "outcome": self.outcome.as_ref().map(|o| json!([o.winner, o.why, o.t])),
            "bases": self.bases.map(|b| b.map(|(i, x, z)| json!([i, x, z]))),
            "carriers": self.carriers, "islands": isl, "kills_seen": self.kills_seen,
            "kills_at_start": self.kills_at_start,
            "ty_class": self.ty_class.iter().map(|(k, c)| (k.clone(), json!(c.key()))).collect::<serde_json::Map<_, _>>(),
            "orders_last": self.orders_last.iter().map(|(k, t)| json!([k, f(*t)])).collect::<Vec<_>>(),
            "commands": self.commands,
            "takes": self.takes.iter().map(|e| json!([e.t, e.zone, e.side, e.taken])).collect::<Vec<_>>(),
            "objective": self.objective,
        })
    }

    /// A match read back from [`ModeState::save`].
    pub fn load(v: &Value) -> Result<ModeState, String> {
        let def = ModeDef::from_json(&v["def"]).map_err(|e| e.to_string())?;
        let num = |x: &Value| x.as_f64().ok_or_else(|| format!("not a number: {x}"));
        let numf = |x: &Value, d: f64| if x.is_null() { Ok(d) } else { num(x) };
        let pair = |x: &Value| -> Result<[f64; 2], String> { Ok([num(&x[0])?, num(&x[1])?]) };
        let pairb = |x: &Value| [x[0].as_bool().unwrap_or(false), x[1].as_bool().unwrap_or(false)];
        let side = |x: &Value| x.as_u64().unwrap_or(0) as u8;
        let ninf = f64::NEG_INFINITY;
        let mut zones = Vec::new();
        let rules: Vec<ZoneRule> = {
            // the rules are the definition's: the named zones', then the chain's
            let mut r: Vec<ZoneRule> = def.zones.iter().map(|z| z.rule).collect();
            let n = v["zones"].as_array().map_or(0, Vec::len);
            while r.len() < n {
                r.push(def.chain.as_ref().ok_or("zones beyond the definition's")?.rule);
            }
            r
        };
        for (k, z) in v["zones"].as_array().ok_or("zones")?.iter().enumerate() {
            zones.push(ZoneState {
                name: z["name"].as_str().ok_or("zone name")?.to_string(),
                island: z["island"].as_u64().map(|x| x as usize),
                x: num(&z["x"])?,
                z: num(&z["z"])?,
                r: num(&z["r"])?,
                rule: rules[k],
                chain: z["chain"].as_u64().map(|x| x as usize),
                bal: num(&z["bal"])?,
                holder: side(&z["holder"]),
                men: pair(&z["men"])?,
                locked: pairb(&z["locked"]),
                contested: z["contested"].as_bool().unwrap_or(false),
                push: side(&z["push"]),
                held_since: numf(&z["held_since"], ninf)?,
                player_in: z["player_in"].as_bool().unwrap_or(false),
                open: pairb(&z["open"]),
                contest_fed: numf(&z["contest_fed"], ninf)?,
            });
        }
        let mut tally = BTreeMap::new();
        for (k, t) in v["tally"].as_object().ok_or("tally")? {
            tally.insert(
                k.clone(),
                Tally { count: num(&t[0])?, side: num(&t[1])?, man: num(&t[2])?, mine: t[3].as_f64().unwrap_or(0.0) },
            );
        }
        let mut takes = Vec::new();
        for e in v["takes"].as_array().map_or(&[][..], Vec::as_slice) {
            takes.push(ZoneEvent {
                t: num(&e[0])?,
                zone: e[1].as_u64().ok_or("takes")? as usize,
                side: side(&e[2]),
                taken: e[3].as_bool().unwrap_or(false),
            });
        }
        let mut log = Vec::new();
        for l in v["log"].as_array().ok_or("log")? {
            log.push(ModeLine { t: num(&l[0])?, text: l[1].as_str().unwrap_or("").to_string(), side: side(&l[2]) });
        }
        let outcome = match &v["outcome"] {
            Value::Null => None,
            o => Some(Outcome { winner: side(&o[0]), why: o[1].as_str().unwrap_or("").to_string(), t: num(&o[2])? }),
        };
        let base = |b: &Value| -> Result<Option<(usize, f64, f64)>, String> {
            if b.is_null() {
                Ok(None)
            } else {
                Ok(Some((b[0].as_u64().ok_or("base")? as usize, num(&b[1])?, num(&b[2])?)))
            }
        };
        let carrier = |c: &Value| -> Result<Option<[f64; 3]>, String> {
            if c.is_null() { Ok(None) } else { Ok(Some([num(&c[0])?, num(&c[1])?, num(&c[2])?])) }
        };
        let mut islands = Vec::new();
        for i in v["islands"].as_array().ok_or("islands")? {
            islands.push(IslandAt {
                index: i[0].as_u64().ok_or("island")? as usize,
                name: i[1].as_str().unwrap_or("").to_string(),
                kind: i[2].as_str().unwrap_or("").to_string(),
                owner: side(&i[3]),
                x: num(&i[4])?,
                z: num(&i[5])?,
                r: num(&i[6])?,
                pad: pair(&i[7])?,
                pad_h: i[8].as_f64().unwrap_or(0.0),
            });
        }
        let mut kills_at_start = BTreeMap::new();
        for (k, n) in v["kills_at_start"].as_object().into_iter().flatten() {
            kills_at_start.insert(k.clone(), n.as_u64().ok_or("kills_at_start")? as u32);
        }
        let mut kills_seen = BTreeMap::new();
        for (k, n) in v["kills_seen"].as_object().ok_or("kills_seen")? {
            kills_seen.insert(k.clone(), n.as_u64().ok_or("kills_seen")? as u32);
        }
        let mut ty_class = BTreeMap::new();
        for (k, c) in v["ty_class"].as_object().ok_or("ty_class")? {
            ty_class.insert(k.clone(), Class::from_key(c.as_str().unwrap_or("")));
        }
        let mut orders_last = Vec::new();
        for o in v["orders_last"].as_array().ok_or("orders_last")? {
            orders_last.push((o[0].as_u64().map(|x| x as usize), numf(&o[1], ninf)?));
        }
        Ok(ModeState {
            t0: num(&v["t0"])?,
            t: num(&v["t"])?,
            zones,
            scores: pair(&v["scores"])?,
            player: num(&v["player"])?,
            lives: pair(&v["lives"])?,
            hold: pair(&v["hold"])?,
            tally,
            log,
            takes,
            fed: v["fed"].as_u64().unwrap_or(0) as usize,
            outcome,
            bases: [base(&v["bases"][0])?, base(&v["bases"][1])?],
            carriers: [carrier(&v["carriers"][0])?, carrier(&v["carriers"][1])?],
            islands,
            kills_total: kills_seen.values().map(|&n| u64::from(n)).sum(),
            kills_seen,
            kills_at_start,
            ty_class,
            orders_last,
            commands: v["commands"].as_u64().unwrap_or(0),
            objective: [0, 1].map(|k| v["objective"][k].as_u64().map(|x| x as usize)),
            def,
        })
    }
}
