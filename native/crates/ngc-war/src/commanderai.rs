//! SIM MODE: the TASK FORCE's CPU commander. A port of `game/js/sim/commanderai.js`: the decisions the player makes
//! from the map and the command board (which island next, Sea Knights with Marines, AA guns, Tomcat CAP, the sky
//! carrier refit, the ALBATROSS's course, Hornet strikes) through the SAME war.js orders main.js makes, so every rule,
//! cost and refusal is the game's own. The orders and the strike wing are [`TaskForceOrders`]; the commander draws no
//! dice of its own.

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, round, sin};

use crate::doctrine::Doctrine;
use crate::think::NavQueries;
use crate::war::{Target, War, cost};

/// `VALUE` (the commander's own island values).
fn value(kind: &str) -> Option<f64> {
    match kind {
        "factory" => Some(1.5),
        "fuel" => Some(1.15),
        "radar" => Some(0.8),
        "hq" => Some(2.0),
        "fortress" => Some(1.2),
        _ => None,
    }
}

/// What the commander orders and asks (war.js's public orders, the strike wing, the fleet, the ground war).
pub trait TaskForceOrders {
    /// `W.ground.presence(I, side)` (`None`: no ground war).
    fn presence(&self, w: &War, isl: usize, side: u8) -> Option<f64>;
    fn send_drone(&mut self, w: &mut War, isl: usize) -> String;
    fn order_aa(&mut self, w: &mut War, isl: usize) -> String;
    fn send_escort(&mut self, w: &mut War, isl: Option<usize>) -> String;
    fn upgrade_carrier(&mut self, w: &mut War) -> String;
    fn order_carrier(&mut self, w: &mut War, x: f64, z: f64) -> bool;
    /// `strike.out()`, `None` when there is no strike wing.
    fn strike_out(&self) -> Option<f64>;
    /// `strike.launch(target, why)`: '' or the reason.
    fn strike_launch(&mut self, w: &mut War, t: Target, why: &str) -> String;
    /// `fleet.n.jet`, `None` when there is no fleet.
    fn fleet_jets(&self) -> Option<f64>;
}

/// `C.spent`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spent {
    pub research: f64,
    pub drone: f64,
    pub aa: f64,
    pub escort: f64,
    pub sky: f64,
    pub strike: f64,
}

/// `C.plan`: the island to take next and how hot it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub isl: usize,
    pub danger: f64,
}

/// `createCommanderAI(...)`'s state.
#[derive(Clone, Debug)]
pub struct CommanderAI {
    pub doctrine: Doctrine,
    pub t: f64,
    pub think_t: f64,
    pub last: String,
    pub strike_t: f64,
    pub escort_t: f64,
    pub move_t: f64,
    pub aa_t: f64,
    pub plan: Option<Pick>,
    pub spent: Spent,
    /// `C.tech` / `strike` present (the JS's `allow` falls back to the tree; the war's gate is used when it has one).
    pub has_strike: bool,
    /// The decisions, in order: `(what, order)` (the JS hands them to `log`).
    pub notes: Vec<String>,
}

impl CommanderAI {
    pub fn new(doctrine: Doctrine, has_strike: bool) -> CommanderAI {
        CommanderAI {
            doctrine,
            t: 0.0,
            think_t: 1.0,
            last: String::new(),
            strike_t: 30.0,
            escort_t: 20.0,
            move_t: 0.0,
            aa_t: 0.0,
            plan: None,
            spent: Spent::default(),
            has_strike,
            notes: Vec::new(),
        }
    }

    fn note(&mut self, what: String) {
        self.last = what.clone();
        self.notes.push(what);
    }

    fn carrier_xz(w: &War) -> (f64, f64) {
        match w.carrier.and_then(|c| w.unit(c)).filter(|c| c.sinking.is_none()) {
            Some(c) => (c.p.x, c.p.z),
            None => (w.islands[0].x, w.islands[0].z),
        }
    }

    /// `reach(I)`: our nearest foothold to an island (the carrier or one of our islands, + 120 m).
    fn reach(w: &War, ii: usize) -> f64 {
        let (cx, cz) = Self::carrier_xz(w);
        let i = &w.islands[ii];
        let mut d = hypot2(i.x - cx, i.z - cz);
        for j in &w.islands {
            if j.owner == 1 {
                d = min(d, hypot2(i.x - j.x, i.z - j.z) + 120.0);
            }
        }
        d
    }

    /// `danger(I)`: enemy guns covering the pad, their landing parties, the KRAKEN close by.
    fn danger(w: &War, o: &dyn TaskForceOrders, ii: usize) -> f64 {
        let pad = w.islands[ii].pad;
        let mut d = 0.0;
        for j in &w.islands {
            for s in &j.structs {
                if s.kind == "aa" && !s.dead && s.side == 2 && hypot2(s.x - pad.x, s.z - pad.z) < 160.0 {
                    d += if s.building != 0.0 && !s.building.is_nan() { 0.5 } else { 1.0 };
                }
            }
        }
        if let Some(p) = o.presence(w, ii, 2) {
            d += p * 0.35;
        }
        if let Some(ec) = w.enemy_carrier.and_then(|c| w.unit(c))
            && ec.sinking.is_none()
            && hypot2(ec.p.x - pad.x, ec.p.z - pad.z) < 200.0
        {
            d += 3.0;
        }
        d
    }

    fn alive(u: &crate::war::Unit) -> bool {
        !u.dead && !u.dying && !u.gone
    }

    fn heading_for(w: &War, ii: usize) -> bool {
        w.units.iter().any(|u| u.side == 1 && u.ty == "drone" && Self::alive(u) && u.target == Target::Island(ii))
    }

    fn my_air(w: &War, ty: &str) -> f64 {
        w.units.iter().filter(|u| u.side == 1 && u.ty == ty && Self::alive(u)).count() as f64
    }

    /// `pickTarget()`: the island to take next (not caves: those are the pilot's).
    fn pick_target(&self, w: &War, o: &dyn TaskForceOrders) -> Option<Pick> {
        // (sim5, a mode's request R2) the objective first while it is not ours
        if let Some(ii) = w.objective[0]
            && ii < w.islands.len()
            && !w.islands[ii].cave
            && w.islands[ii].owner != 1
        {
            return Some(Pick { isl: ii, danger: Self::danger(w, o, ii) });
        }
        let d = &self.doctrine;
        let mut best = None;
        let mut bs = -1e9;
        for ii in 0..w.islands.len() {
            let i = &w.islands[ii];
            if i.cave || i.owner == 1 {
                continue;
            }
            let dz = Self::danger(w, o, ii);
            let r = Self::reach(w, ii);
            let mut s = value(&i.kind).unwrap_or(1.0) * 100.0
                - r * (if d.target == "near" { 0.18 } else { 0.1 })
                - dz * (if d.target == "weak" { 40.0 } else { 22.0 }) * (1.2 - d.risk);
            if i.owner == 2 {
                s += if d.target == "value" { 25.0 } else { 10.0 };
            }
            if Self::heading_for(w, ii) {
                s -= 60.0;
            }
            if w.time - i.lost_sk.unwrap_or(-1e9) < 90.0 {
                s -= 80.0;
            }
            if s > bs {
                bs = s;
                best = Some(ii);
            }
        }
        best.map(|ii| Pick { isl: ii, danger: Self::danger(w, o, ii) })
    }

    /// `C.think()`: the 2 s decision.
    pub fn think(&mut self, w: &mut War, o: &mut dyn TaskForceOrders, nav: &mut dyn NavQueries) {
        let d = self.doctrine.clone();
        let (a, x, f, m) = (d.aggression, d.expansion, d.defence, d.mix);
        let t = w.time;
        let keep = d.reserve;
        let allow = |w: &War, k: &str| w.allow(1, k);
        // 0. the ALBATROSS's course
        let lev_out = w.battleship.and_then(|b| w.unit(b)).is_some_and(|b| b.sinking.is_none());
        self.move_t -= 2.0;
        if self.move_t <= 0.0 {
            self.move_t = if lev_out { 6.0 } else { 20.0 };
            self.move_carrier(w, o, nav);
        }
        // 1. reinforce: a landing party of theirs on one of our islands (sim5, R2: the objective first)
        for ii in w.objective_first(1, (0..w.islands.len()).collect()) {
            let i = &w.islands[ii];
            if i.owner != 1 || i.cave || o.presence(w, ii, 2).is_none_or(|p| p == 0.0) || Self::heading_for(w, ii) {
                continue;
            }
            if f < 0.3 || !allow(w, "drone") {
                break;
            }
            let r = o.send_drone(w, ii);
            if r.contains("LAUNCHED") {
                self.spent.drone += cost::DRONE;
                let n = format!("SEA KNIGHT REINFORCES {}", w.islands[ii].name);
                self.note(n);
                return;
            }
            break;
        }
        // 2. expand
        let pk = self.pick_target(w, o);
        self.plan = pk;
        let max_sk = max(1.0, min(3.0, round(1.0 + x)));
        let mut save = 0.0;
        if let Some(pk) = pk
            && allow(w, "drone")
            && Self::my_air(w, "drone") < max_sk
        {
            let hot = pk.danger > (0.5 + 3.0 * d.risk) * max(0.5, m.ground);
            let need_strike = w.alive_aa(pk.isl, Some(2)) > 0 && self.has_strike && allow(w, "jet");
            if !hot && !(need_strike && d.mix.air > 1.4) {
                save = (cost::DRONE + keep) * min(1.0, x);
                if w.p.mat >= cost::DRONE + keep {
                    let r = o.send_drone(w, pk.isl);
                    if r.contains("LAUNCHED") {
                        self.spent.drone += cost::DRONE;
                        let n = format!("SEA KNIGHT TO {}", w.islands[pk.isl].name);
                        self.note(n);
                        return;
                    }
                }
            }
        }
        let spare = |w: &War| w.p.mat - save;
        let rich = spare(w) > 150.0 + keep;
        // 3. strike
        self.strike_t -= 2.0;
        if lev_out {
            self.strike_t = min(self.strike_t, 0.0);
        }
        if self.has_strike
            && allow(w, "jet")
            && self.strike_t <= 0.0
            && o.strike_out().unwrap_or(f64::NAN) < (if lev_out || rich { 2.0 } else { min(2.0, round(m.air)) })
            && o.fleet_jets().is_none_or(|n| n > 0.0 || spare(w) >= cost::JET + keep)
            && let Some((tg, why)) = self.strike_target(w, pk, rich)
        {
            let r = o.strike_launch(w, tg, &why);
            if r.is_empty() {
                self.strike_t = d.strike_every.unwrap_or(f64::NAN) / max(0.3, a);
                self.note(format!("HORNET STRIKE {why}"));
                return;
            }
        }
        // 4. fortify
        self.aa_t -= 2.0;
        if allow(w, "aa") && self.aa_t <= 0.0 && spare(w) >= cost::AA + keep * 0.6 {
            let mut best = None;
            let mut bs = -1e9;
            for (ii, i) in w.islands.iter().enumerate() {
                if i.owner != 1 {
                    continue;
                }
                let have = w.alive_aa(ii, Some(1))
                    + i.structs.iter().filter(|s| s.kind == "aa" && s.side == 1 && s.building > 0.0 && !s.dead).count();
                let base = if i.kind == "hq" {
                    2.0
                } else if i.kind == "factory" {
                    2.0
                } else if i.kind == "fuel" {
                    1.5
                } else {
                    1.0
                };
                let want = round(
                    (base + (if t - i.last_hit < 90.0 { 1.0 } else { 0.0 }) + (if rich { 1.0 } else { 0.0 })) * f,
                );
                let s = want - have as f64 + value(&i.kind).unwrap_or(1.0) * 0.1;
                if (have as f64) < want && s > bs {
                    bs = s;
                    best = Some(ii);
                }
            }
            if let Some(ii) = best {
                let r = o.order_aa(w, ii);
                if r.contains("GOING UP") {
                    self.aa_t = 8.0;
                    self.spent.aa += cost::AA;
                    let n = format!("AA GUN ON {}", w.islands[ii].name);
                    self.note(n);
                    return;
                }
            }
        }
        // 5. CAP
        self.escort_t -= 2.0;
        let foe_air = w.units.iter().filter(|u| u.side == 2 && u.air && Self::alive(u)).count() as f64
            + w.units.iter().filter(|u| u.side == 2 && u.ty == "gunship" && Self::alive(u)).count() as f64 * 0.3;
        let esc = d.escorts.unwrap_or(f64::NAN);
        let want_cap = min(3.0, round(esc * m.air * 0.6 + (if foe_air > 2.0 { 1.0 } else { 0.0 }) * min(1.0, esc)));
        if allow(w, "escort")
            && self.escort_t <= 0.0
            && Self::my_air(w, "escort") < want_cap
            && spare(w) >= cost::ESCORT + keep * 0.6
        {
            // the raided island of most value (a stable sort: the first of the highest)
            let mut raided: Option<usize> = None;
            for (ii, i) in w.islands.iter().enumerate() {
                if i.owner == 1
                    && t - i.last_hit < 40.0
                    && raided.is_none_or(|r| value(&i.kind).unwrap_or(1.0) > value(&w.islands[r].kind).unwrap_or(1.0))
                {
                    raided = Some(ii);
                }
            }
            let my_esc = Self::my_air(w, "escort");
            let r = o.send_escort(w, if raided.is_some() && my_esc > 0.0 { raided } else { None });
            if r.contains("TO THE CAT") {
                self.escort_t = 20.0;
                self.spent.escort += cost::ESCORT;
                let over = match raided {
                    Some(ii) if Self::my_air(w, "escort") > 1.0 => format!("OVER {}", w.islands[ii].name),
                    _ => "OVER THE ALBATROSS".into(),
                };
                self.note(format!("TOMCAT CAP {over}"));
                return;
            }
        }
        // 6. the sky carrier refit
        if let Some(sky) = d.sky
            && sky > 0.0
            && allow(w, "sky")
            && w.carrier.and_then(|c| w.unit(c)).is_some_and(|c| c.sky.is_none())
            && spare(w) >= cost::SKY + keep + 60.0 / sky
        {
            let r = o.upgrade_carrier(w);
            if r.contains("STARTED") || r.contains("REFIT") {
                self.spent.sky += cost::SKY;
                self.note("SKY CARRIER REFIT".into());
            }
        }
    }

    /// `strikeTarget(pk, rich)`.
    fn strike_target(&self, w: &War, pk: Option<Pick>, rich: bool) -> Option<(Target, String)> {
        let d = &self.doctrine;
        let (cx, cz) = Self::carrier_xz(w);
        let near = |x: f64, z: f64| hypot2(x - cx, z - cz);
        if let Some(b) = w.battleship.and_then(|b| w.unit(b))
            && b.sinking.is_none()
            && near(b.p.x, b.p.z) < 1400.0
        {
            return Some((Target::Unit(b.id), "ON THE LEVIATHAN".into()));
        }
        if let Some(ih) = w.islands.iter().position(|i| i.name == "IRONHOLD")
            && let Some(y) = w.islands[ih].yard
        {
            let ys = &w.islands[ih].structs[y];
            if !ys.dead
                && w.battleship.is_none()
                && w.e.bship > 100.0 * (0.55 - 0.25 * d.risk)
                && near(ys.x, ys.z) < 1400.0
            {
                return Some((Target::Struct(ih, y), "ON THE SHIPYARD".into()));
            }
        }
        if let Some(pk) = pk
            && w.alive_aa(pk.isl, Some(2)) > 0
            && let Some(k) = w.islands[pk.isl].structs.iter().position(|s| s.kind == "aa" && !s.dead && s.side == 2)
        {
            return Some((Target::Struct(pk.isl, k), format!("ON THE GUNS AT {}", w.islands[pk.isl].name)));
        }
        let fr = w.units.iter().find(|u| {
            u.ty == "freighter" && u.side == 2 && u.sinking.is_none() && !u.gone && near(u.p.x, u.p.z) < 800.0
        });
        if let Some(fr) = fr
            && d.mix.naval >= 1.0
        {
            return Some((Target::Unit(fr.id), "ON A CONTAINER SHIP".into()));
        }
        let ec = w.enemy_carrier.and_then(|c| w.unit(c)).filter(|c| c.sinking.is_none());
        if let Some(ec) = ec
            && (d.aggression > 1.2 || rich || w.e.mat < 30.0 || ec.hp < ec.hp_max * 0.6)
            && near(ec.p.x, ec.p.z) < 1300.0
        {
            return Some((Target::Unit(ec.id), "ON THE KRAKEN".into()));
        }
        let mut best = None;
        let mut bd = 1e9;
        for (ii, i) in w.islands.iter().enumerate() {
            if i.owner == 2 && !i.cave {
                for (k, s) in i.structs.iter().enumerate() {
                    if !s.dead && s.side == 2 && (s.kind == "factory" || s.kind == "aa") {
                        let dd = near(s.x, s.z) + if s.kind == "aa" { 150.0 } else { 0.0 };
                        if dd < bd {
                            bd = dd;
                            best = Some((ii, k));
                        }
                    }
                }
            }
        }
        if let Some((ii, k)) = best
            && bd < 1000.0
        {
            return Some((Target::Struct(ii, k), format!("ON {}", w.islands[ii].name)));
        }
        if let Some(ec) = ec
            && near(ec.p.x, ec.p.z) < 1100.0
        {
            return Some((Target::Unit(ec.id), "ON THE KRAKEN".into()));
        }
        None
    }

    /// `moveCarrier(pk)`: the ALBATROSS's course (run from the LEVIATHAN, pull back, close the next island, hold).
    fn move_carrier(&mut self, w: &mut War, o: &mut dyn TaskForceOrders, nav: &mut dyn NavQueries) {
        let Some(c) = w.carrier.and_then(|c| w.unit(c)).filter(|c| c.sinking.is_none()).cloned() else { return };
        let d = &self.doctrine;
        let home = w.islands.iter().find(|i| i.name == "HOME ISLAND").unwrap().clone();
        let lev = w.battleship.and_then(|b| w.unit(b)).filter(|b| b.sinking.is_none()).cloned();
        let ld = lev.as_ref().map(|l| hypot2(l.p.x - c.p.x, l.p.z - c.p.z)).unwrap_or(1e9);
        let (gx, gz, why);
        if let Some(l) = lev.as_ref().filter(|_| ld < 700.0) {
            let a = atan2(c.p.z - l.p.z, c.p.x - l.p.x);
            gx = c.p.x + cos(a) * 500.0;
            gz = c.p.z + sin(a) * 500.0;
            why = "RUNS FROM THE LEVIATHAN".to_string();
        } else if c.hp < c.hp_max * (1.0 - d.risk) {
            gx = home.x + 60.0;
            gz = home.z - 200.0;
            why = "PULLS BACK".into();
        } else if let Some(pk) = self.plan.filter(|_| d.carrier_forward || d.expansion > 1.2) {
            let i = &w.islands[pk.isl];
            let a = atan2(c.p.z - i.z, c.p.x - i.x);
            let r = i.r + 140.0 + 160.0 * (1.0 - d.risk);
            gx = i.x + cos(a) * r;
            gz = i.z + sin(a) * r;
            why = format!("CLOSES {}", i.name);
        } else {
            gx = -300.0;
            gz = 280.0;
            why = "HOLDS STATION".into();
        }
        if hypot2(gx - c.p.x, gz - c.p.z) < 90.0 {
            return;
        }
        let (wx, wz) = if nav.wet(gx, gz) { (gx, gz) } else { nav.nearest_water(gx, gz) };
        let (glx, glz) = match c.goal {
            Some(g) => (g[0], g[1]),
            None => (1e9, 1e9),
        };
        if hypot2(wx - glx, wz - glz) < 60.0 {
            return;
        }
        if o.order_carrier(w, wx, wz) {
            self.note(format!("ALBATROSS {why}"));
        }
    }
}
