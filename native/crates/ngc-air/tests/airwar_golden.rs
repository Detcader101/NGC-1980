//! ngc-air's air war (`airwar::AirWar`) against the JS: native/golden/air/airwar.json.gz (exporter
//! tools/golden/air/airwar.mjs: the real airwar.js with the real flight models and pilots in a stub war). Every record
//! is one call (AW.update, frame, think, sendEscort, or one of the deck crew's callbacks) from the recorded state: the
//! air war's, the unit's (pilot, flight director and airframe, or the drone), the war's air units and W's views. The
//! test answers and checks every call of W, H and ctx in order (the hooks), replays the dice, and compares the states
//! after the call.
//! (sim5) `a_threat_gone`: native/golden/air/airthreat.json.gz (exporter tools/golden/air/airthreat.mjs, the same stub war):
//! the calls made while a pilot holds a threat that has left the war (a missile out of W.proj, an aircraft out of
//! W.units); the record's `in.held` / `in.heldUnits` are the gone threats as the JS last had them, which the port's
//! `AirWarWorld::held_aam` / `held_unit` answer.
//! `cargo test -p ngc-air --test airwar_golden -- --nocapture`
#![recursion_limit = "512"]

mod common;
mod pilotkit;
use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Tow};
use ngc_air::airwar::*;
use ngc_air::pilot::{PilotOpts, PilotParams, pilots};
use ngc_air::rwfm::{Shahed, ShahedCtl, create_reaper_sim, create_shrike_sim};
use ngc_air::tomcat::create_tomcat_sim;
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol};
use pilotkit::*;
use serde_json::json;
use std::cell::RefCell;
use std::collections::VecDeque;

fn v3(v: &Value) -> Vector3 {
    common::vec3(v)
}
fn vj(v: Vector3) -> Value {
    json!([v.x, v.y, v.z])
}
fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}

/// `cv41Edge(z)[0]`: the port deck edge (the golden's CV41_PLAN).
struct Cv41 {
    z0: f64,
    dz: f64,
    port: Vec<f64>,
}
impl Cv41 {
    fn port(&self, z: f64) -> f64 {
        let p = &self.port;
        let f = (z - self.z0) / self.dz;
        let i = m::max(0.0, m::min((p.len() - 2) as f64, f.floor()));
        let t = m::max(0.0, m::min(1.0, f - i));
        let i = i as usize;
        p[i] + (p[i + 1] - p[i]) * t
    }
}

fn ship_of(v: &Value) -> Option<WShip> {
    if v.is_null() {
        return None;
    }
    Some(WShip {
        id: v["id"].as_u64().unwrap(),
        side: v["side"].as_i64().unwrap() as i32,
        p: v3(&v["p"]),
        yaw: f64_of(&v["yaw"]),
        v: v3(&v["v"]),
        speed: f64_of(&v["speed"]),
        w: f64_of(&v["w"]),
        att: None,
        sinking: b(&v["sinking"]),
        sky_up: b(&v["skyUp"]),
        recovery_turn: opt(&v["recoveryTurn"]),
    })
}
fn view_of(v: &Value) -> UnitView {
    UnitView {
        id: v["id"].as_u64().unwrap(),
        side: v["side"].as_i64().unwrap() as i32,
        ty: v["type"].as_str().unwrap().into(),
        p: v3(&v["p"]),
        v: v3(&v["v"]),
        dims: b(&v["dims"]),
        dead: b(&v["dead"]),
        dying: b(&v["dying"]),
        gone: b(&v["gone"]),
        air: b(&v["air"]),
        needs_lane: b(&v["needsLane"]),
    }
}
fn pad_of(v: &Value) -> Pad {
    Pad { x: f64_of(&v["x"]), h: f64_of(&v["h"]), z: f64_of(&v["z"]) }
}
fn island_of(v: &Value) -> WIsland {
    WIsland {
        name: v["name"].as_str().unwrap().into(),
        owner: v["owner"].as_i64().unwrap() as i32,
        kind: v["kind"].as_str().unwrap().into(),
        x: f64_of(&v["x"]),
        z: f64_of(&v["z"]),
        pad: pad_of(&v["pad"]),
        structs: v["structs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                (f64_of(&s["x"]), f64_of(&s["y"]), f64_of(&s["z"]), b(&s["dead"]), s["kind"].as_str().unwrap().into())
            })
            .collect(),
    }
}

// ------------------------------------------------------------------------------------------------ units
fn pilot_of(kind: AirKind, side: i32, s: &Value) -> Pilot {
    let (a, params, name) = match kind {
        AirKind::Escort => (create_tomcat_sim(9.0, Some(air::FUEL_X), Some(1)), None, None),
        AirKind::Shrike => (create_shrike_sim(9.0, Some(6.0)), None, None),
        AirKind::Reaper => {
            let a = create_reaper_sim(9.0, Some(3.0));
            let t = PilotParams { cap_alt: 230.0, cap_r: 260.0, ..pilots(a.p.name) };
            (a, Some(t), None)
        }
        AirKind::Shahed | AirKind::Strike => unreachable!(),
    };
    let _: Option<String> = name;
    let mut p = Pilot::new(a, PilotOpts { side: Some(side), params, ..PilotOpts::default() });
    common::load(&mut p.a, &s["A"]);
    negz(&mut p.a, &s["A"]["negz"]);
    fd_load(&mut p.fd, &s["fd"]);
    pl_load(&mut p, &s["pl"]);
    p.t_.radar = f64_of(&s["radar"]);
    p
}
fn drone_of(s: &Value) -> Shahed {
    let mut d = Shahed::new(9.0);
    d.pos = v3(&s["pos"]);
    d.v = f64_of(&s["V"]);
    d.gam = f64_of(&s["gam"]);
    d.hdg = f64_of(&s["hdg"]);
    d.bank = f64_of(&s["bank"]);
    d.n = f64_of(&s["n"]);
    d.eas = f64_of(&s["eas"]);
    d.t = f64_of(&s["t"]);
    d.dead = b(&s["dead"]);
    d.thrust = f64_of(&s["thrust"]);
    d.vel = v3(&s["vel"]);
    let c = &s["ctl"];
    d.ctl = ShahedCtl { bank: f64_of(&c["bank"]), gam: f64_of(&c["gam"]), thr: f64_of(&c["thr"]) };
    d.diving = s["diving"].as_bool();
    d
}
fn anchor_of(v: &Value) -> Option<Anchor> {
    if v.is_null() {
        None
    } else if let Some(s) = v["ship"].as_u64() {
        Some(Anchor::Ship(s))
    } else {
        Some(Anchor::Fixed(Point { x: f64_of(&v["x"]), y: opt(&v["y"]), z: f64_of(&v["z"]) }))
    }
}
fn unit_of(s: &Value) -> AirUnit {
    let kind = AirKind::parse(s["type"].as_str().unwrap());
    let cap = &s["cap"];
    let home = &s["home"];
    let tgt = &s["tgt"];
    AirUnit {
        id: s["id"].as_u64().unwrap(),
        kind,
        side: s["side"].as_i64().unwrap() as i32,
        ai: s["ai"].is_object().then(|| pilot_of(kind, s["side"].as_i64().unwrap() as i32, &s["ai"])),
        drone: s["drone"].is_object().then(|| drone_of(&s["drone"])),
        yaw: f64_of(&s["yaw"]),
        hp: f64_of(&s["hp"]),
        hp_max: f64_of(&s["hpMax"]),
        r: f64_of(&s["r"]),
        cd: opt(&s["cd"]),
        ph: opt(&s["ph"]),
        name: s["name"].as_str().unwrap().into(),
        cap: cap
            .is_object()
            .then(|| CapIsland { name: cap["name"].as_str().unwrap().into(), pad: pad_of(&cap["pad"]) }),
        decoys: opt(&s["decoys"]),
        home: home.is_object().then(|| Base {
            x: f64_of(&home["x"]),
            y: f64_of(&home["y"]),
            z: f64_of(&home["z"]),
            yaw: f64_of(&home["yaw"]),
            ship: home["ship"].as_u64(),
        }),
        tgt: tgt.is_object().then(|| SalvoTgt {
            ship: tgt["ship"].as_u64(),
            x: f64_of(&tgt["x"]),
            y: f64_of(&tgt["y"]),
            z: f64_of(&tgt["z"]),
            island: tgt["island"].as_str().map(String::from),
        }),
        delay: opt(&s["delay"]),
        deck_e: s["deckE"].as_u64(),
        deck_what: s["deckWhat"].as_str().map(String::from),
        anchor: s["ai"].is_object().then(|| anchor_of(&s["ai"]["anchor"])).flatten(),
        cat_t: opt(&s["catT"]),
        turn_t: opt(&s["turnT"]),
        rec_t: opt(&s["recT"]),
        going_home: b(&s["goingHome"]),
        ejected: b(&s["ejected"]),
        dying: b(&s["dying"]),
        dead: b(&s["dead"]),
        gone: b(&s["gone"]),
        stowed: b(&s["stowed"]),
        told_down: b(&s["toldDown"]),
    }
}
/// The unit's own fields as the exporter writes them (the pilot and the drone are compared on their own).
fn unit_json(u: &AirUnit) -> Value {
    json!({ "id": u.id, "type": u.kind.as_str(), "side": u.side, "yaw": u.yaw, "hp": u.hp, "hpMax": u.hp_max, "r": u.r,
        "cd": u.cd, "ph": u.ph, "name": u.name,
        "cap": u.cap.as_ref().map(|c| json!({ "name": c.name, "pad": { "x": c.pad.x, "h": c.pad.h, "z": c.pad.z } })),
        "decoys": u.decoys,
        "home": u.home.map(|h| json!({ "x": h.x, "y": h.y, "z": h.z, "yaw": h.yaw, "ship": h.ship })),
        "tgt": u.tgt.as_ref().map(|t| json!({ "ship": t.ship, "x": t.x, "y": t.y, "z": t.z, "island": t.island })),
        "delay": u.delay, "deckE": u.deck_e, "deckWhat": u.deck_what, "catT": u.cat_t, "turnT": u.turn_t, "recT": u.rec_t,
        "goingHome": u.going_home, "ejected": u.ejected, "dying": u.dying, "dead": u.dead, "gone": u.gone,
        "stowed": u.stowed, "toldDown": u.told_down })
}
fn drone_json(d: &Shahed) -> Value {
    json!({ "pos": vj(d.pos), "V": d.v, "gam": d.gam, "hdg": d.hdg, "bank": d.bank, "n": d.n, "eas": d.eas, "t": d.t,
        "dead": d.dead, "thrust": d.thrust, "vel": vj(d.vel), "ctl": { "bank": d.ctl.bank, "gam": d.ctl.gam, "thr": d.ctl.thr },
        "diving": d.diving })
}
fn unit_cmp(acc: &mut Acc, got: &AirUnit, want: &Value, at: &str) {
    let mut w = want.clone();
    let o = w.as_object_mut().unwrap();
    let ai = o.remove("ai");
    let drone = o.remove("drone");
    acc.json(&unit_json(got), &w, &format!("{at} unit {}", got.id));
    if let Some(d) = drone {
        acc.json(&drone_json(got.drone.as_ref().unwrap()), &d, &format!("{at} drone {}", got.id));
    }
    if let Some(ai) = ai {
        let p = got.ai.as_ref().unwrap();
        let wp = pilot_of(got.kind, got.side, &ai);
        let at = format!("{at} pilot {}", got.id);
        let (gn, gf) = pl_nums(p);
        let (wn, wf) = pl_nums(&wp);
        acc.eq(gf, wf, || format!("{at} flags"));
        for (x, y) in gn.iter().zip(&wn) {
            acc.num(*x, *y, || format!("{at} numbers"));
        }
        for (x, y) in fd_nums(&p.fd).iter().zip(&fd_nums(&wp.fd)) {
            acc.num(*x, *y, || format!("{at} FD"));
        }
        let (ga, wa) = (common::numbers(&p.a), common::numbers(&wp.a));
        acc.eq(ga.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), wa.iter().map(|x| x.0.clone()).collect(), || {
            format!("{at} A fields")
        });
        for ((k, x), (_, y)) in ga.iter().zip(&wa) {
            acc.num(*x, *y, || format!("{at} A.{k}"));
        }
        acc.eq(format!("{:?}", flags(&p.a)), format!("{:?}", flags(&wp.a)), || format!("{at} A flags"));
        acc.eq(&p.a.stores, &wp.a.stores, || format!("{at} A.stores"));
        acc.eq(format!("{:?}", p.a.tow), format!("{:?}", wp.a.tow), || format!("{at} A.tow"));
        acc.eq(p.t_.radar, f64_of(&ai["radar"]), || format!("{at} T.radar"));
        acc.eq(got.anchor, anchor_of(&ai["anchor"]), || format!("{at} anchor"));
        // the lines said in the call (the loaded log is placeholders)
        let said: Vec<String> =
            p.log.iter().rev().take(4).filter(|l| !l.msg.is_empty()).map(|l| l.msg.clone()).collect();
        let want: Vec<String> =
            ai["log"].as_array().unwrap().iter().rev().take(said.len()).map(|l| l.as_str().unwrap().into()).collect();
        acc.eq(said, want, || format!("{at} said"));
    }
}

fn aw_of(s: &Value) -> AirWar {
    let mut a = AirWar::new();
    a.pending = s["pending"].as_array().unwrap().iter().map(unit_of).collect();
    a.queue = f64_of(&s["queue"]);
    a.last_cat = f64_of(&s["lastCat"]);
    a.modex = f64_of(&s["modex"]);
    a.spot = s["spot"].is_object().then(|| (f64_of(&s["spot"]["t"]), s["spot"]["ship"].as_u64().unwrap()));
    a.shrike_t = f64_of(&s["shrikeT"]);
    a.reaper_t = f64_of(&s["reaperT"]);
    a.shahed_t = f64_of(&s["shahedT"]);
    a.lane_check = opt(&s["laneCheck"]);
    a.pl = s["pl"].is_object().then(|| pl_of(&s["pl"]));
    a
}
fn pl_of(v: &Value) -> PlayerView {
    PlayerView { alive: b(&v["alive"]), in_cave: b(&v["inCave"]), pos: v3(&v["pos"]), vel: v3(&v["vel"]) }
}
fn aw_cmp(acc: &mut Acc, got: &AirWar, want: &Value, at: &str) {
    let ids: Vec<u64> = got.pending.iter().map(|u| u.id).collect();
    let wids: Vec<u64> = want["pending"].as_array().unwrap().iter().map(|u| u["id"].as_u64().unwrap()).collect();
    acc.eq(ids, wids, || format!("{at} AW.pending"));
    for (u, w) in got.pending.iter().zip(want["pending"].as_array().unwrap()) {
        unit_cmp(acc, u, w, &format!("{at} pending"));
    }
    let pl = got.pl.map(|p| json!({ "alive": p.alive, "inCave": p.in_cave, "pos": vj(p.pos), "vel": vj(p.vel) }));
    acc.json(
        &json!({ "queue": got.queue, "lastCat": got.last_cat, "modex": got.modex,
            "spot": got.spot.map(|(t, s)| json!({ "t": t, "ship": s })), "shrikeT": got.shrike_t, "reaperT": got.reaper_t,
            "shahedT": got.shahed_t, "laneCheck": got.lane_check, "pl": pl }),
        &json!({ "queue": want["queue"], "lastCat": want["lastCat"], "modex": want["modex"], "spot": want["spot"],
            "shrikeT": want["shrikeT"], "reaperT": want["reaperT"], "shahedT": want["shahedT"],
            "laneCheck": want["laneCheck"], "pl": want["pl"] }),
        &format!("{at} AW"),
    );
}

// ------------------------------------------------------------------------------------------------ the world
struct Tw<'a> {
    hills: Vec<[f64; 4]>,
    cv: &'a Cv41,
    deck_h: f64,
    cost_escort: f64,
    time: f64,
    carrier: Option<WShip>,
    enemy: Option<WShip>,
    views: Vec<UnitView>,
    war: Vec<AirUnit>,
    aams: Vec<Aam>,
    /// (sim5) the threats gone from W.proj / W.units the pilots still hold (`in.held`, `in.heldUnits`)
    held: Vec<Aam>,
    held_units: Vec<UnitView>,
    islands: Vec<WIsland>,
    mat: [f64; 2],
    has_deck: bool,
    deck_foul: String,
    want_t: f64,
    next_id: u64,
    hooks: RefCell<VecDeque<Value>>,
    draws: VecDeque<f64>,
    acc: RefCell<Acc>,
    at: String,
}
impl Tw<'_> {
    fn bad(&self, what: String) {
        let at = self.at.clone();
        self.acc.borrow_mut().eq(what.as_str(), "", || at.clone());
    }
    fn next(&self, name: &str) -> Option<Value> {
        let h = self.hooks.borrow_mut().pop_front();
        let Some(h) = h else {
            self.bad(format!("the port called {name}, the JS made no more calls"));
            return None;
        };
        if h[0] != name {
            self.bad(format!("the port called {name}, the JS called {h}"));
            return None;
        }
        Some(h)
    }
    /// The next hook, its arguments after the name compared with `got`.
    fn check(&self, name: &str, got: Value) -> Option<Value> {
        let h = self.next(name)?;
        let n = got.as_array().unwrap().len();
        let want = Value::Array(h.as_array().unwrap()[1..=n].to_vec());
        let at = format!("{} {name}", self.at);
        self.acc.borrow_mut().json(&got, &want, &at);
        Some(h)
    }
    fn deck_of(&self, c: &WShip, x: f64, z: f64, pad: f64) -> f64 {
        let dx = x - c.p.x;
        let dz = z - c.p.z;
        let co = m::cos(c.yaw);
        let si = m::sin(c.yaw);
        let lx = dx * co - dz * si;
        let lz = dx * si + dz * co;
        let mut hw = 14.0 * 0.97 + pad;
        let mut h = -1e9;
        if lz < -44.0 {
            hw *= m::max(0.0, (lz + 66.0) / 22.0);
        }
        if lx.abs() < hw && lz > -66.0 - pad && lz < 60.0 + pad {
            h = self.deck_h;
        }
        if (-25.0..=22.0).contains(&lz) && lx < 0.0 && lx > m::min(-hw, self.cv.port(lz) * 0.985) {
            h = self.deck_h;
        }
        if (lx - 10.5).abs() < 2.9 && (lz - 6.0).abs() < 9.0 {
            h = self.deck_h + 17.0;
        }
        if h == -1e9 { h } else { h + c.p.y }
    }
    fn ships(&self) -> Vec<WShip> {
        self.carrier.iter().chain(self.enemy.iter()).copied().collect()
    }
}
impl AirWarWorld for Tw<'_> {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        let mut h = -30.0;
        for &[x0, z0, hh, s] in &self.hills {
            h += hh * m::exp(-((x - x0) * (x - x0) + (z - z0) * (z - z0)) / s);
        }
        h
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.terrain_h(x, z) < 0.0
    }
    fn rnd(&mut self) -> f64 {
        match self.draws.pop_front() {
            Some(r) => r,
            None => {
                self.bad("the port drew a die the JS did not".into());
                0.5
            }
        }
    }
    fn fx(&mut self, kind: &str, args: &[f64]) {
        self.check("fx", json!([kind, args]));
    }
    fn sfx(&mut self, kind: &str, args: &[f64]) {
        self.check("sfx", json!([kind, args]));
    }
    fn add_score(&mut self, n: f64) {
        self.check("addScore", json!([n]));
    }
    fn shoot(&mut self, kind: &str, side: i32, p: Vector3, v: Vector3, life: f64, aam: Option<(Option<u64>, f64)>) {
        self.check("shoot", json!([kind, side, vj(p), vj(v), life, aam.map(|(t, s)| json!([t, s]))]));
    }
    fn damage(&mut self, ship: u64, amount: f64, kind: f64) {
        self.check("damage", json!([ship, amount, kind]));
    }
    fn blast(&mut self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: f64) {
        self.check("blast", json!([x, y, z, r, dmg, side]));
    }
    fn hear(&mut self, x: f64, y: f64, z: f64, r: f64) -> f64 {
        self.check("hear", json!([x, y, z, r])).map_or(0.0, |h| f64_of(&h[5]))
    }
    fn boom_at(&mut self, x: f64, y: f64, z: f64, s: f64) {
        self.check("boomAt", json!([x, y, z, s]));
    }
    fn feed(&mut self, msg: &str, kind: &str) {
        self.check("feed", json!([msg, kind]));
    }
    fn carrier_deck(&self) -> f64 {
        self.deck_h
    }
    fn cost_escort(&self) -> f64 {
        self.cost_escort
    }
    fn time(&self) -> f64 {
        self.time
    }
    fn deck_y(&self, x: f64, z: f64, pad: Option<f64>) -> f64 {
        // `Math.max(...ships.map(deckOf))` (a ship or two)
        self.ships().iter().map(|c| self.deck_of(c, x, z, pad.unwrap_or(0.0))).fold(f64::NEG_INFINITY, m::max)
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        self.ships().iter().find(|c| self.deck_of(c, x, z, 0.0) > 0.0).map(|c| SurfVel {
            vx: c.v.x,
            vy: 0.0,
            vz: c.v.z,
            w: c.w,
            cx: c.p.x,
            cz: c.p.z,
        })
    }
    fn ship(&self, side: i32) -> Option<WShip> {
        if side == 1 { self.carrier } else { self.enemy }
    }
    fn ship_by_id(&self, id: u64) -> Option<WShip> {
        self.ships().into_iter().find(|s| s.id == id)
    }
    fn set_recovery_turn(&mut self, id: u64, t: f64) {
        if let Some(c) = self.carrier.as_mut().filter(|c| c.id == id) {
            c.recovery_turn = Some(t);
        }
    }
    fn ship_at(&self, x: f64, z: f64) -> Option<WShip> {
        let h = self.check("shipAt", json!([x, z]))?;
        h[3].as_u64().and_then(|id| self.ship_by_id(id))
    }
    fn units(&self) -> Vec<UnitView> {
        self.views.clone()
    }
    fn in_units(&self, id: u64) -> bool {
        self.views.iter().any(|v| v.id == id)
    }
    fn air_units_mut(&mut self) -> Vec<&mut AirUnit> {
        let order: Vec<u64> = self.views.iter().map(|v| v.id).collect();
        let mut out: Vec<&mut AirUnit> = self.war.iter_mut().collect();
        out.sort_by_key(|u| order.iter().position(|&i| i == u.id).unwrap_or(usize::MAX));
        out
    }
    fn aams(&self) -> Vec<Aam> {
        self.aams.clone()
    }
    fn held_aam(&self, id: u64) -> Option<Aam> {
        self.held.iter().find(|b| b.id == id).copied()
    }
    fn held_unit(&self, id: u64) -> Option<UnitView> {
        self.held_units.iter().find(|u| u.id == id).cloned()
    }
    fn activate(&mut self, u: AirUnit) {
        self.check("activate", json!([u.id]));
        self.views.push(UnitView {
            id: u.id,
            side: u.side,
            ty: u.kind.as_str().into(),
            p: u.p(),
            v: u.v(),
            dims: false,
            dead: u.dead,
            dying: u.dying,
            gone: u.gone,
            air: true,
            needs_lane: u.ai.as_ref().is_some_and(|p| p.needs_lane),
        });
        self.war.push(u);
    }
    fn deactivate(&mut self, id: u64) -> Option<AirUnit> {
        let i = self.views.iter().position(|v| v.id == id)?;
        self.check("deactivate", json!([id]));
        self.views.remove(i);
        let k = self.war.iter().position(|u| u.id == id)?;
        Some(self.war.remove(k))
    }
    fn islands(&self) -> Vec<WIsland> {
        self.islands.clone()
    }
    fn mat(&mut self, side: i32) -> &mut f64 {
        &mut self.mat[if side == 1 { 0 } else { 1 }]
    }
    fn spendable(&self, side: i32) -> f64 {
        self.check("spendable", json!([side])).map_or(0.0, |h| f64_of(&h[2]))
    }
    fn allow(&self, side: i32, key: &str) -> bool {
        self.check("allow", json!([side, key])).is_some_and(|h| h[3] == true)
    }
    fn gate_msg(&self, side: i32, key: &str) -> String {
        self.check("gateMsg", json!([side, key])).map_or(String::new(), |h| h[3].as_str().unwrap().into())
    }
    fn order_carrier(&mut self, x: f64, z: f64) {
        self.check("orderCarrier", json!([x, z]));
    }
    fn deck_recovery(&mut self) -> bool {
        self.next("recovery").is_some_and(|h| h[1] == true)
    }
    fn has_deck(&self) -> bool {
        self.has_deck
    }
    fn deck_clear(&self) -> String {
        self.deck_foul.clone()
    }
    fn want_deck(&mut self) {
        self.want_t = self.time;
    }
    fn deck_request(&mut self, name: &str, kind: &str, a: &mut Airframe) -> DeckReply {
        let Some(h) = self.check("request", json!([name, kind])) else { return DeckReply { entry: 0, spotted: false } };
        let spotted = h[4] == true;
        if spotted {
            let t = &h[5];
            a.tow = Some(Tow { lx: f64_of(&t["lx"]), lz: f64_of(&t["lz"]), hdg: opt(&t["hdg"]), v: opt(&t["v"]) });
            a.cat = None;
        }
        DeckReply { entry: h[3].as_u64().unwrap(), spotted }
    }
    fn deck_state(&self, e: u64) -> String {
        self.check("deckState", json!([e])).map_or(String::new(), |h| h[2].as_str().unwrap().into())
    }
    fn deck_place(&self, e: Option<u64>) -> f64 {
        self.check("place", json!([e])).map_or(0.0, |h| f64_of(&h[2]))
    }
    fn deck_cancel(&mut self, e: u64, why: &str, a: &mut Airframe) {
        self.check("cancel", json!([e, why]));
        a.tow = None;
    }
    fn new_unit_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

fn find<'a>(aw: &'a AirWar, w: &'a Tw, alone: &'a Option<AirUnit>, id: u64) -> Option<&'a AirUnit> {
    alone
        .as_ref()
        .filter(|u| u.id == id)
        .or_else(|| aw.pending.iter().find(|u| u.id == id))
        .or_else(|| w.war.iter().find(|u| u.id == id))
}

fn aam_of(b: &Value) -> Aam {
    Aam {
        id: b["id"].as_u64().unwrap(),
        side: b["side"].as_i64().unwrap() as i32,
        p: v3(&b["p"]),
        v: v3(&b["v"]),
        tgt: b["tgt"].as_u64(),
    }
}

#[test]
fn every_recorded_call() {
    replay("air/airwar.json", "airwar (the air war, its units, pilots, airframes, drones; host calls)");
}

/// (sim5) A pilot's threat gone from the war while he holds it: the JS reads the object; the port answers it from
/// `held_aam` / `held_unit` (before sim5 `contact` panicked: "not in W.units nor W.proj").
#[test]
fn a_threat_gone() {
    let (held, held_units) = replay("air/airthreat.json", "airthreat (a pilot's threat gone from W.proj / W.units)");
    println!("calls with a missile gone: {held}, with an aircraft gone: {held_units}");
    assert!(held >= 20 && held_units >= 20, "the record reaches both cases");
}

/// Every recorded call of a golden, replayed and compared; the calls with a gone missile / aircraft counted.
fn replay(path: &str, what: &str) -> (usize, usize) {
    let g = Golden::load(path);
    let h = &g.doc["cv41"];
    let cv = Cv41 { z0: f64_of(&h["z0"]), dz: f64_of(&h["dz"]), port: f64s(&h["port"]) };
    let mut acc = Acc::new(what, Tol::DEFAULT);
    let (mut n_held, mut n_held_units) = (0, 0);
    let (mut n, mut by_fn) = (0usize, std::collections::BTreeMap::<String, usize>::new());
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        let inp = &case["input"];
        let hills: Vec<[f64; 4]> = inp["hills"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| {
                let a = f64s(h);
                [a[0], a[1], a[2], a[3]]
            })
            .collect();
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = c["fn"].as_str().unwrap();
            let bf = &c["before"];
            let ty = bf["unit"]["type"].as_str().unwrap_or("");
            *by_fn.entry(format!("{f} {ty}")).or_default() += 1;
            let at = format!("{name}#{k} {f}");
            let i = &bf["in"];
            let mut aw = aw_of(&bf["aw"]);
            let mat = f64s(&i["mat"]);
            let mut w = Tw {
                hills: hills.clone(),
                cv: &cv,
                deck_h: f64_of(&inp["deck"]),
                cost_escort: f64_of(&inp["costEscort"]),
                time: f64_of(&i["time"]),
                carrier: ship_of(&i["carrier"]),
                enemy: ship_of(&i["enemy"]),
                views: i["units"].as_array().unwrap().iter().map(view_of).collect(),
                war: bf["war"].as_array().map(|a| a.iter().map(unit_of).collect()).unwrap_or_default(),
                aams: i["aams"].as_array().unwrap().iter().map(aam_of).collect(),
                held: i["held"].as_array().map(|a| a.iter().map(aam_of).collect()).unwrap_or_default(),
                held_units: i["heldUnits"].as_array().map(|a| a.iter().map(view_of).collect()).unwrap_or_default(),
                islands: i["islands"].as_array().unwrap().iter().map(island_of).collect(),
                mat: [mat[0], mat[1]],
                has_deck: b(&i["deck"]),
                deck_foul: i["deckFoul"].as_str().unwrap().into(),
                want_t: f64_of(&i["wantT"]),
                next_id: i["nextId"].as_u64().unwrap(),
                hooks: RefCell::new(c["hooks"].as_array().unwrap().iter().cloned().collect()),
                draws: f64s(&c["draws"]).into(),
                acc: RefCell::new(acc),
                at: at.clone(),
            };
            n_held += usize::from(!w.held.is_empty());
            n_held_units += usize::from(!w.held_units.is_empty());
            let args = c["args"].as_array().unwrap();
            let mut alone: Option<AirUnit> = bf["unit"].is_object().then(|| unit_of(&bf["unit"]));
            let uid = alone.as_ref().map(|u| u.id);
            // a deck callback's unit: the air war's (pending) or the war's
            if f.starts_with("deck.") && f != "deck.attach" {
                let u = alone.take().unwrap();
                if aw.pending.iter().all(|p| p.id != u.id) {
                    w.war.push(u);
                }
            }
            let ret: Value = match f {
                "update" => {
                    let mut u = alone.take().unwrap();
                    let r = aw.update(&mut w, &mut u, f64_of(&args[1]), pl_of(&args[2]));
                    alone = Some(u);
                    let _ = r;
                    Value::Null
                }
                "frame" => {
                    aw.frame(&mut w, f64_of(&args[0]), pl_of(&args[1]));
                    Value::Null
                }
                "think" => {
                    aw.think(&mut w);
                    Value::Null
                }
                "sendEscort" => {
                    let cap = args[0].as_str().map(|nm| {
                        let isl = w.islands.iter().find(|i| i.name == nm).unwrap();
                        CapIsland { name: isl.name.clone(), pad: isl.pad }
                    });
                    json!(aw.send_escort(&mut w, cap))
                }
                "spawnShrike" => {
                    // (airthreat.json: a SHRIKE put behind the escort; the unit is the answer, `null` in the record)
                    let b = &args[0];
                    let at = b.is_object().then(|| Base {
                        x: f64_of(&b["x"]),
                        y: f64_of(&b["y"]),
                        z: f64_of(&b["z"]),
                        yaw: f64_of(&b["yaw"]),
                        ship: None,
                    });
                    assert!(args[1].is_null(), "spawnShrike: an anchor");
                    aw.spawn_shrike(&mut w, at, None);
                    Value::Null
                }
                "deck.attach" => {
                    let mut u = alone.take().unwrap();
                    let ok = aw.deck_attach(&mut w, &mut u);
                    alone = Some(u);
                    json!(ok)
                }
                "deck.onSpot" => {
                    aw.deck_on_spot(&mut w, uid.unwrap());
                    Value::Null
                }
                "deck.onUnspot" => {
                    aw.deck_on_unspot(&mut w, uid.unwrap());
                    Value::Null
                }
                "deck.onAirborne" => {
                    aw.deck_on_airborne(&mut w, uid.unwrap());
                    Value::Null
                }
                "deck.onCancel" => {
                    aw.deck_on_cancel(&mut w, uid.unwrap(), args[1].as_str().unwrap());
                    Value::Null
                }
                o => panic!("fn {o}"),
            };
            // leftovers
            if !w.hooks.borrow().is_empty() {
                let left: Vec<String> = w.hooks.borrow().iter().map(|h| h.to_string()).collect();
                w.bad(format!(
                    "the JS made {} more calls: {}",
                    left.len(),
                    left.join(" ").chars().take(300).collect::<String>()
                ));
            }
            if !w.draws.is_empty() {
                w.bad(format!("the JS drew {} more dice", w.draws.len()));
            }
            acc = w.acc.replace(Acc::new("", Tol::DEFAULT));
            let af = &c["after"];
            acc.json(&ret, &c["ret"], &format!("{at} ret"));
            aw_cmp(&mut acc, &aw, &af["aw"], &at);
            if let Some(id) = uid {
                match find(&aw, &w, &alone, id) {
                    Some(u) => unit_cmp(&mut acc, u, &af["unit"], &at),
                    None => acc.eq("unit gone", "", || at.clone()),
                }
            }
            if let Some(want) = af["war"].as_array() {
                let mut got: Vec<&AirUnit> = w.war.iter().collect();
                let order: Vec<u64> = w.views.iter().map(|v| v.id).collect();
                got.sort_by_key(|u| order.iter().position(|&x| x == u.id).unwrap_or(usize::MAX));
                let ids: Vec<u64> = got.iter().map(|u| u.id).collect();
                let wids: Vec<u64> = want.iter().map(|u| u["id"].as_u64().unwrap()).collect();
                acc.eq(ids, wids, || format!("{at} war units"));
                for (u, wu) in got.iter().zip(want) {
                    unit_cmp(&mut acc, u, wu, &format!("{at} war"));
                }
            }
            acc.json(&json!([w.mat[0], w.mat[1]]), &af["mat"], &format!("{at} mat"));
            acc.json(&json!(w.want_t), &af["wantT"], &format!("{at} deck.wantT"));
            if let Some(cw) = af["carrier"].as_object() {
                acc.json(
                    &json!(w.carrier.and_then(|c| c.recovery_turn)),
                    &cw["recoveryTurn"],
                    &format!("{at} recoveryTurn"),
                );
            }
        }
    }
    println!("{n} recorded calls: {by_fn:?}");
    assert!(acc.report(), "the air war differs from the JS");
    (n_held, n_held_units)
}
