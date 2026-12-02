//! war.js's ship side against the JS: native/golden/naval/navy.json (exporter tools/golden/naval/navy.mjs, real
//! headless wars with war.js tapped). makeShip on its dice; every recorded sailShip ONE step from the JS's state of the
//! ship and the sea, on its tapes (dice, terrain queries, checkShip, the feed); the ships' phase after the sails (the
//! shove, the deck velocity) from the recorded after-sail states; W.deckY / shipAt / surfVel / deckAt on the frame's
//! final state. `cargo test -p ngc-naval --test navy -- --nocapture`

mod common;
use common::*;
use ngc_golden::{Acc, Golden, Tol, Value, f64s};
use ngc_naval::navy::{NavalShip, Navy, NavyHost};
use ngc_naval::seaweather::SeaWeather;
use ngc_war::dice::Dice;
use ngc_war::war::{Unit, War};
use std::cell::Cell;
use std::rc::Rc;

fn golden() -> Golden {
    Golden::load("naval/navy.json")
}

/// The host on its tapes: the terrain queries (each must be the JS's, in order), the feed, checkShip.
struct Host<'a> {
    th: &'a [Value],
    k: usize,
    checks: &'a [Value],
    ck: usize,
    feed: Vec<(String, String)>,
    log: Vec<String>,
    cursor: Rc<Cell<usize>>,
}
impl NavyHost for Host<'_> {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        let Some(e) = self.th.get(self.k) else {
            self.log.push(format!("an extra terrainH({x}, {z})"));
            return 0.0;
        };
        self.k += 1;
        let a = f64s(e);
        if a[0].to_bits() != x.to_bits() || a[1].to_bits() != z.to_bits() {
            // (args downstream of sin / cos may differ in the last bit: within the standard they are the JS's query)
            if !ngc_golden::Tol::DEFAULT.ok(x, a[0]) || !ngc_golden::Tol::DEFAULT.ok(z, a[1]) {
                self.log.push(format!("terrainH({x}, {z}): the JS asked ({}, {})", a[0], a[1]));
            }
        }
        a[2]
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.feed.push((text.into(), kind.into()));
    }
    fn check_ship(&mut self, w: &mut War, id: u64, d: &mut dyn Dice) {
        let Some(c) = self.checks.get(self.ck) else {
            self.log.push(format!("an extra checkShip({id})"));
            return;
        };
        self.ck += 1;
        // the war's checkShip, replayed: its dice span (the cursor must be the JS's) and what it did to the ship
        let k = self.cursor.get();
        if k != c["d0"].as_u64().unwrap() as usize {
            self.log.push(format!("checkShip at die {k}, the JS at {}", c["d0"]));
        }
        for _ in c["d0"].as_u64().unwrap()..c["d1"].as_u64().unwrap() {
            d.random();
        }
        let u = w.unit_mut(id).unwrap();
        let a = &c["after"];
        u.hp = num(&a["hp"]);
        u.sinking = opt(&a["sinking"]);
        u.path = a["path"].as_array().unwrap().iter().map(|p| [num(&p[0]), num(&p[1])]).collect();
        u.gone = a["gone"].as_bool().unwrap();
    }
}
/// Dice replayed from a recording, with a cursor the host can read.
struct CTape<'a> {
    v: &'a [Value],
    k: Rc<Cell<usize>>,
}
impl Dice for CTape<'_> {
    fn random(&mut self) -> f64 {
        let k = self.k.get();
        self.k.set(k + 1);
        num(self.v.get(k).unwrap_or_else(|| panic!("a die past the {} the JS drew", self.v.len())))
    }
}

fn cmp_ship(acc: &mut Acc, u: &Unit, s: &NavalShip, w: &Value, at: &str) {
    let p = f64s(&w["p"]);
    let v = f64s(&w["v"]);
    for (k, g, x) in [
        ("p.x", u.p.x, p[0]),
        ("p.y", u.p.y, p[1]),
        ("p.z", u.p.z, p[2]),
        ("v.x", u.v.x, v[0]),
        ("v.y", u.v.y, v[1]),
        ("v.z", u.v.z, v[2]),
    ] {
        acc.num(g, x, || format!("{at}.{k}"));
    }
    for (k, g) in [
        ("yaw", u.yaw),
        ("hp", u.hp),
        ("hpMax", u.hp_max),
        ("w", s.w),
        ("speed", s.speed),
        ("max", s.max),
        ("wakeT", s.wake_t),
        ("launchT", s.launch_t),
    ] {
        acc.val(g, &w[k], || format!("{at}.{k}"));
    }
    acc.eq(u.sinking.is_some(), !w["sinking"].is_null(), || format!("{at}.sinking?"));
    if let Some(k) = u.sinking {
        acc.val(k, &w["sinking"], || format!("{at}.sinking"));
    }
    acc.eq(u.gone, w["gone"].as_bool().unwrap(), || format!("{at}.gone"));
    acc.eq(u.last_hit, opt(&w["lastHit"]), || format!("{at}.lastHit"));
    let path: Vec<[f64; 2]> = w["path"].as_array().unwrap().iter().map(|p| [num(&p[0]), num(&p[1])]).collect();
    acc.eq(u.path.clone(), path, || format!("{at}.path"));
    let a = &w["att"];
    for (k, g) in [
        ("heave", s.att.heave),
        ("pitch", s.att.pitch),
        ("roll", s.att.roll),
        ("vHeave", s.att.v_heave),
        ("vPitch", s.att.v_pitch),
        ("vRoll", s.att.v_roll),
    ] {
        acc.val(g, &a[k], || format!("{at}.att.{k}"));
    }
    let m = &w["mo"];
    for (k, g) in [
        ("heave", s.mo.heave),
        ("pitch", s.mo.pitch),
        ("roll", s.mo.roll),
        ("heel", s.mo.heel),
        ("trim", s.mo.trim),
        ("t", s.mo.t),
    ] {
        acc.val(g, &m[k], || format!("{at}.mo.{k}"));
    }
    for (j, (g, x)) in s.mo.ph.iter().zip(f64s(&m["ph"])).enumerate() {
        acc.num(*g, x, || format!("{at}.mo.ph[{j}]"));
    }
    match (&u.sky, sky_of(&w["sky"])) {
        (Some(g), Some(x)) => {
            for (k, a, b) in [
                ("refit", g.refit, x.refit),
                ("spin", g.spin, x.spin),
                ("telV", g.tel_v, x.tel_v),
                ("helmV", g.helm_v, x.helm_v),
                ("liftV", g.lift_v, x.lift_v),
                ("yawRate", g.yaw_rate, x.yaw_rate),
                ("vy", g.vy, x.vy),
                ("pitch", g.pitch, x.pitch),
                ("roll", g.roll, x.roll),
                ("hold", g.hold, x.hold),
                ("scrapeT", g.scrape_t, x.scrape_t),
            ] {
                acc.num(a, b, || format!("{at}.sky.{k}"));
            }
            acc.eq((g.up, g.manual, g.falling, g.fallen), (x.up, x.manual, x.falling, x.fallen), || {
                format!("{at}.sky flags")
            });
            acc.eq(g.last_v.is_some(), x.last_v.is_some(), || format!("{at}.sky.lastV?"));
            if let (Some(a), Some(b)) = (g.last_v, x.last_v) {
                acc.num(a, b, || format!("{at}.sky.lastV"));
            }
            acc.eq(g.wash_t.is_some(), x.wash_t.is_some(), || format!("{at}.sky.washT?"));
            if let (Some(a), Some(b)) = (g.wash_t, x.wash_t) {
                acc.num(a, b, || format!("{at}.sky.washT"));
            }
        }
        (None, None) => {}
        _ => acc.eq(u.sky.is_some(), !w["sky"].is_null(), || format!("{at}.sky?")),
    }
    if let Some(a) = s.parts.albatross_ref() {
        for (k, (l, x)) in a.lifts.iter().zip(w["lifts"].as_array().unwrap()).enumerate() {
            acc.val(l.y, &x["y"], || format!("{at}.lifts[{k}].y"));
        }
    }
    match (&s.dmg, w["dmg"].is_null()) {
        (Some(n), false) => {
            let x = dmg_of(&w["dmg"], s.ty);
            acc.eq(n.plants.len(), x.plants.len(), || format!("{at}.dmg.plants.len"));
            for (k, (a, b)) in n.plants.iter().zip(&x.plants).enumerate() {
                acc.num(*a, *b, || format!("{at}.dmg.plants[{k}]"));
            }
            for (k, a, b) in [
                ("speedK", n.speed_k, x.speed_k),
                ("steerK", n.steer_k, x.steer_k),
                ("jam", n.jam, x.jam),
                ("list", n.list, x.list),
                ("trim", n.trim, x.trim),
                ("settle", n.settle, x.settle),
            ] {
                acc.num(a, b, || format!("{at}.dmg.{k}"));
            }
            for (k, (a, b)) in n.comp.iter().zip(&x.comp).enumerate() {
                acc.num(a.water, b.water, || format!("{at}.dmg.comp[{k}].water"));
            }
            acc.eq(n.fires.len(), x.fires.len(), || format!("{at}.dmg.fires"));
            acc.eq(n.sunk, x.sunk, || format!("{at}.dmg.sunk"));
            acc.eq(n.events.clone(), x.events, || format!("{at}.dmg.events"));
        }
        (None, true) => {}
        _ => acc.eq(s.dmg.is_some(), !w["dmg"].is_null(), || format!("{at}.dmg?")),
    }
}

#[test]
fn make_ship() {
    let g = golden();
    let mut acc = Acc::new(
        "makeShip: the ship, its guns' units and dice, its turrets, its motion's seed (Tol::DEFAULT: atan2 of the mounts)",
        Tol::DEFAULT,
    );
    let mut n = 0;
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("make.")) {
        let at = c["name"].as_str().unwrap().to_string();
        let i = &c["input"];
        let a = i["args"].as_array().unwrap();
        let mut w = empty_war(0.0);
        for k in 0..i["nUnits"].as_u64().unwrap() {
            w.units.push(Unit { id: 1_000_000 + k, ..Default::default() });
        }
        let sea = sea_of(&i["sea"]);
        let mut navy = Navy { sea: sea.clone(), weather: SeaWeather::new(4.0, 0.0, 23.0), ships: Vec::new() };
        let draws = c["output"]["draws"].as_array().unwrap();
        let mut d = Tape { v: draws, k: 0 };
        let id = i["id"].as_u64().unwrap();
        navy.make_ship_in(
            &mut w,
            &mut d,
            id,
            a[0].as_str().unwrap(),
            a[1].as_u64().unwrap() as u8,
            num(&a[2]),
            num(&a[3]),
            num(&a[4]),
        );
        acc.eq(d.k, draws.len(), || format!("{at}: dice drawn"));
        let u = w.unit(id).unwrap().clone();
        let s = navy.ship(id).unwrap();
        let o = &c["output"]["ship"];
        cmp_ship(&mut acc, &u, s, o, &at);
        let guns = o["guns"].as_array().unwrap();
        acc.eq(s.guns.len(), guns.len(), || format!("{at}.guns.len"));
        for (k, (gun, x)) in s.guns.iter().zip(guns).enumerate() {
            for (n, a) in [("hp", gun.hp), ("max", gun.max), ("cd", gun.cd), ("range", gun.range), ("yaw", gun.yaw)] {
                acc.val(a, &x[n], || format!("{at}.guns[{k}].{n}"));
            }
            let p = f64s(&x["pos"]);
            for (j, a) in [gun.pos.x, gun.pos.y, gun.pos.z].iter().enumerate() {
                acc.num(*a, p[j], || format!("{at}.guns[{k}].pos[{j}]"));
            }
            let def = &x["def"];
            acc.eq(gun.def_ty, def["type"].as_str().unwrap(), || format!("{at}.guns[{k}].def.type"));
            let du = &w.defence.units[w.defence.units.len() - s.guns.len() + k];
            for (n, a) in [("scanT", du.scan_t), ("flakT", du.flak_t), ("mslCd", du.msl_cd), ("radarA", du.radar_a)] {
                acc.val(a, &def[n], || format!("{at}.guns[{k}].def.{n}"));
            }
        }
        let wt = o["wturrets"].as_array().unwrap();
        acc.eq(u.turrets.len(), wt.len(), || format!("{at}.turrets.len"));
        for (k, (t, x)) in u.turrets.iter().zip(wt).enumerate() {
            acc.val(t.cd, &x["cd"], || format!("{at}.turrets[{k}].cd"));
            acc.val(t.z, &x["z"], || format!("{at}.turrets[{k}].z"));
            acc.val(t.ry, &x["ry"], || format!("{at}.turrets[{k}].ry"));
        }
        n += 1;
    }
    println!("makeShip: {n} ships");
    assert!(acc.report());
}

#[test]
fn sail_ship_one_step() {
    let g = golden();
    let mut acc = Acc::new("sailShip: one step from each recorded state (Tol::DEFAULT)", Tol::DEFAULT);
    let mut tapes = Acc::new("sailShip: dice, terrain queries, checkShip, the feed in the JS's order", Tol::EXACT);
    let (mut n, mut sky) = (0, 0);
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("probe.")) {
        let name = c["name"].as_str().unwrap();
        let i = &c["input"];
        let sea = sea_of(&i["sea"]);
        for (k, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{k}");
            let b = &s["before"];
            let ship = naval_of(b, &sea);
            let mut w = empty_war(num(&i["time"]));
            w.units.push(unit_of(b, ship.parts.dims.L));
            w.carrier = i["carrier"].as_u64();
            let id = ship.id;
            let mut navy = Navy { sea: sea.clone(), weather: SeaWeather::new(4.0, 0.0, 23.0), ships: vec![ship] };
            let draws = s["draws"].as_array().unwrap();
            let cursor = Rc::new(Cell::new(0));
            let mut d = CTape { v: draws, k: cursor.clone() };
            let mut host = Host {
                th: s["th"].as_array().unwrap(),
                k: 0,
                checks: s["checks"].as_array().unwrap(),
                ck: 0,
                feed: Vec::new(),
                log: Vec::new(),
                cursor: cursor.clone(),
            };
            if b["sky"].is_object() {
                sky += 1;
            }
            navy.sail_ship(&mut w, 0, num(&i["dt"]), &mut host, &mut d);
            cmp_ship(&mut acc, w.unit(id).unwrap(), navy.ship(id).unwrap(), &s["after"], &at);
            tapes.eq(cursor.get(), draws.len(), || format!("{at}: dice drawn"));
            tapes.eq(host.k, host.th.len(), || format!("{at}: terrain queries"));
            tapes.eq(host.ck, host.checks.len(), || format!("{at}: checkShip calls"));
            let feed: Vec<(String, String)> = s["feed"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| (f[0].as_str().unwrap().into(), f[1].as_str().unwrap().into()))
                .collect();
            tapes.eq(host.feed.clone(), feed, || format!("{at}: feed"));
            tapes.eq(host.log.clone(), Vec::<String>::new(), || format!("{at}: tape log"));
            n += 1;
        }
    }
    println!("sailShip: {n} steps ({sky} with the sky carrier)");
    assert!(tapes.report() & acc.report());
}

#[test]
fn ships_phase_and_deck_queries() {
    let g = golden();
    let mut acc = Acc::new("the ships' phase after the sails: shove, deck velocity (Tol::DEFAULT)", Tol::DEFAULT);
    let mut q = Acc::new("W.deckY / shipAt / surfVel / deckAt on the frame's state (Tol::DEFAULT)", Tol::DEFAULT);
    let (mut phases, mut shoves, mut queries) = (0, 0, 0);
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("probe.") && !c["output"].is_null()) {
        let name = c["name"].as_str().unwrap();
        let i = &c["input"];
        let sea = sea_of(&i["sea"]);
        let o = &c["output"];
        let finals = o["ships"].as_array().unwrap();
        // the phase: from the after-sail states (every ship sailed in this probe, in the war's order)
        let steps = c["steps"].as_array().unwrap();
        if steps.len() == finals.len() {
            let mut w = empty_war(num(&i["time"]));
            let mut navy = Navy { sea: sea.clone(), weather: SeaWeather::new(4.0, 0.0, 23.0), ships: Vec::new() };
            for s in steps {
                let a = &s["after"];
                let ns = naval_of(a, &sea);
                w.units.push(unit_of(a, ns.parts.dims.L));
                navy.ships.push(ns);
            }
            let th = o["shoveTh"].as_array().unwrap();
            let mut host =
                Host { th, k: 0, checks: &[], ck: 0, feed: Vec::new(), log: Vec::new(), cursor: Rc::new(Cell::new(0)) };
            navy.finish_ships(&mut w, num(&i["dt"]), &mut host);
            acc.eq(host.k, th.len(), || format!("{name}: shove's terrain queries"));
            acc.eq(host.log.clone(), Vec::<String>::new(), || format!("{name}: tape log"));
            for (k, (u, x)) in w.units.iter().zip(finals).enumerate() {
                let p = f64s(&x["p"]);
                let v = f64s(&x["v"]);
                for (j, (a, b)) in
                    [u.p.x, u.p.y, u.p.z, u.v.x, u.v.y, u.v.z].iter().zip(p.iter().chain(v.iter())).enumerate()
                {
                    acc.num(*a, *b, || format!("{name}.ship[{k}][{j}]"));
                }
            }
            phases += 1;
            if !th.is_empty() {
                shoves += 1;
            }
        }
        // the deck queries on the final state
        let mut w = empty_war(num(&i["time"]));
        let mut navy = Navy { sea: sea.clone(), weather: SeaWeather::new(4.0, 0.0, 23.0), ships: Vec::new() };
        for s in finals {
            let ns = naval_of(s, &sea);
            w.units.push(unit_of(s, ns.parts.dims.L));
            navy.ships.push(ns);
        }
        for (k, x) in o["queries"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}.q{k}");
            let (px, pz) = (num(&x["x"]), num(&x["z"]));
            q.num(navy.deck_y(&w, px, pz, x["skip"].as_u64().unwrap() as u8), num(&x["deckY"]), || {
                format!("{at}.deckY")
            });
            q.eq(navy.ship_at(&w, px, pz), x["shipAt"].as_u64(), || format!("{at}.shipAt"));
            match (navy.surf_vel(&w, px, pz), x["surfVel"].is_null()) {
                (Some(sv), false) => {
                    let wv = &x["surfVel"];
                    for (n, a) in
                        [("vx", sv.vx), ("vz", sv.vz), ("w", sv.w), ("cx", sv.cx), ("cz", sv.cz), ("vy", sv.vy)]
                    {
                        q.val(a, &wv[n], || format!("{at}.surfVel.{n}"));
                    }
                }
                (None, true) => {}
                (g, _) => q.eq(g.is_some(), !x["surfVel"].is_null(), || format!("{at}.surfVel?")),
            }
            q.num(navy.deck_at(&w, x["u"].as_u64().unwrap(), px, pz).unwrap(), num(&x["deckAt"]), || {
                format!("{at}.deckAt")
            });
            queries += 1;
        }
    }
    println!("ships' phase: {phases} frames ({shoves} with a shove); {queries} deck queries");
    assert!(acc.report() & q.report());
}
