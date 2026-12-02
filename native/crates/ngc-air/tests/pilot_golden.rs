//! ngc-air's AI pilot against the JS: native/golden/air/pilot.json (exporter tools/golden/air/pilot.mjs). Every record
//! is one `PL.update` from a recorded pilot, FD and airframe state in a recorded world; the test compares the states
//! after it, the events, every shot fired, every message said, and `recoveryCourse` on 48 ships among islands.
//! `cargo test -p ngc-air --test pilot_golden -- --nocapture`

mod common;
mod pilotkit;
use pilotkit::*;

use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Env, Event, Mods};
use ngc_air::pilot::{Contact, DeckPos, Pilot, PilotEnv, PilotOpts, Point, Ship, Shot, recovery_course};
use ngc_air::rwfm::{create_reaper_sim, create_shrike_sim};
use ngc_air::tomcat::create_tomcat_sim;
use ngc_core::jsmath as m;
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};
use std::cell::RefCell;
use std::collections::HashMap;

fn opt(v: &Value) -> Option<f64> {
    common::opt(v)
}

/// The terrain stand-ins of the exporter.
#[derive(Clone)]
enum Terrain {
    Flat,
    Ridge,
    Hills(Vec<[f64; 4]>),
}
impl Terrain {
    fn of(t: &Value) -> Terrain {
        match t["kind"].as_str().unwrap() {
            "flat" => Terrain::Flat,
            "ridge" => Terrain::Ridge,
            "hills" => Terrain::Hills(
                t["hills"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|h| {
                        let a = f64s(h);
                        [a[0], a[1], a[2], a[3]]
                    })
                    .collect(),
            ),
            k => panic!("terrain {k}"),
        }
    }
    fn at(&self, x: f64, z: f64) -> f64 {
        match self {
            Terrain::Flat => 0.0,
            Terrain::Ridge => {
                let a = z + 2200.0;
                let b = x - 300.0;
                let c = z + 900.0;
                700.0 * m::exp(-(a * a) / (2.0 * 90000.0)) * (1.0 - m::min(1.0, x.abs() / 4000.0))
                    + 50.0 * m::exp(-(b * b + c * c) / 20000.0)
            }
            Terrain::Hills(hs) => {
                let mut h = -30.0;
                for &[x0, z0, hh, s] in hs {
                    h += hh * m::exp(-((x - x0) * (x - x0) + (z - z0) * (z - z0)) / s);
                }
                h
            }
        }
    }
}

/// `cv41Edge(z)[0]`: the port deck edge.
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

/// airbench's carrierWorld: the ALBATROSS' deck (with the angled deck's sponson and the island) over a terrain.
#[derive(Clone, Copy)]
struct Deck<'a> {
    cx: f64,
    cz: f64,
    co: f64,
    si: f64,
    cv: &'a Cv41,
}
impl Deck<'_> {
    fn at(&self, x: f64, z: f64) -> f64 {
        let dx = x - self.cx;
        let dz = z - self.cz;
        let lx = dx * self.co - dz * self.si;
        let lz = dx * self.si + dz * self.co;
        let mut hw = 14.0 * 0.97;
        let mut h = -1e9;
        if lz < -44.0 {
            hw *= m::max(0.0, (lz + 66.0) / 22.0);
        }
        if lx.abs() < hw && lz > -66.0 && lz < 60.0 {
            h = 8.0;
        }
        if (-25.0..=22.0).contains(&lz) && lx < 0.0 && lx > m::min(-hw, self.cv.port(lz) * 0.985) {
            h = 8.0;
        }
        if (lx - 10.5).abs() < 2.9 && (lz - 6.0).abs() < 9.0 {
            h = 8.0 + 17.0;
        }
        h
    }
}

/// The world a record names.
struct RecEnv<'a> {
    world: Value,
    terrain: Option<Terrain>,
    cv: &'a Cv41,
    mods: Option<Mods>,
    anchor: bool,
    deck_clear: Option<String>,
    want_deck: bool,
    foes: Option<Vec<Contact>>,
    missiles: Option<Vec<Contact>>,
    contacts: HashMap<usize, Contact>,
    in_flight: Option<HashMap<usize, f64>>,
    fire: bool,
    fires: RefCell<Vec<(String, i64, usize, String)>>,
    wants: usize,
}
fn contact_of(c: &Value) -> Contact {
    let mut o = Contact {
        id: c["id"].as_u64().unwrap() as usize,
        p: common::vec3(&c["p"]),
        v: common::vec3(&c["v"]),
        air: c["air"].as_bool().unwrap(),
        dead: c["dead"].as_bool().unwrap(),
        dying: c["dying"].as_bool().unwrap(),
        gone: c["gone"].as_bool().unwrap(),
        aam: c["aam"].as_bool().unwrap(),
        tgt: c["tgt"].as_u64().map(|x| x as usize),
        type_name: c["type"].as_str().map(String::from),
    };
    for z in c["negz"].as_array().into_iter().flatten() {
        match z.as_str().unwrap() {
            "p.x" => o.p.x = -0.0,
            "p.y" => o.p.y = -0.0,
            "p.z" => o.p.z = -0.0,
            "v.x" => o.v.x = -0.0,
            "v.y" => o.v.y = -0.0,
            "v.z" => o.v.z = -0.0,
            k => panic!("negz {k}"),
        }
    }
    o
}
fn mods_of(v: &Value) -> Option<Mods> {
    if v.is_null() {
        return None;
    }
    Some(Mods {
        eng: f64s(&v["eng"]),
        hyd: f64_of(&v["hyd"]),
        fcs_ok: common::b(&v["fcsOk"]),
        gear_ok: common::b(&v["gearOk"]),
        hook_ok: common::b(&v["hookOk"]),
        fire: None,
    })
}
impl<'a> RecEnv<'a> {
    fn new(d: &Value, cv: &'a Cv41) -> Self {
        let world = d["world"].clone();
        let terrain = match world["kind"].as_str().unwrap() {
            "carrier" => Some(Terrain::of(&world["terrain"])),
            "sea" if world["noTerrain"].as_bool() == Some(true) => None,
            "sea" => Some(Terrain::Flat),
            k => panic!("world {k}"),
        };
        let list = |v: &Value| v.as_array().map(|a| a.iter().map(contact_of).collect::<Vec<_>>());
        let contacts = d["contacts"]
            .as_array()
            .map(|a| a.iter().map(|c| (c["id"].as_u64().unwrap() as usize, contact_of(c))).collect())
            .unwrap_or_default();
        let in_flight = d["inFlight"]
            .as_array()
            .map(|a| a.iter().map(|p| (p[0].as_u64().unwrap() as usize, f64_of(&p[1]))).collect::<HashMap<_, _>>());
        RecEnv {
            terrain,
            cv,
            mods: mods_of(&d["mods"]),
            anchor: d["anchor"].as_bool().unwrap(),
            deck_clear: d["deckClear"].as_str().map(String::from),
            want_deck: d["wantDeck"].as_bool() == Some(true),
            foes: list(&d["foes"]),
            missiles: list(&d["missiles"]),
            contacts,
            in_flight,
            fire: d["fire"].as_bool() == Some(true),
            fires: RefCell::new(Vec::new()),
            wants: 0,
            world,
        }
    }
    fn carrier_world(&self) -> bool {
        self.world["kind"] == "carrier"
    }
    fn raw(&self, x: f64, z: f64) -> f64 {
        self.terrain.as_ref().map_or(0.0, |t| t.at(x, z))
    }
    fn deck(&self) -> Deck<'a> {
        let w = &self.world;
        Deck { cx: f64_of(&w["x"]), cz: f64_of(&w["z"]), co: f64_of(&w["co"]), si: f64_of(&w["si"]), cv: self.cv }
    }
}
impl PilotEnv for RecEnv<'_> {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        let mods = self.mods.clone();
        if !self.carrier_world() {
            f(&Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| true), surf_vel: None, carrier: None, mods });
            return;
        }
        let w = &self.world;
        let dk = self.deck();
        let n = |k: &str| f64_of(&w[k]);
        let (cx, cz, yaw, vx, vz, cw) = (n("x"), n("z"), n("yaw"), n("vx"), n("vz"), n("w"));
        let gy = |x: f64, z: f64| m::max(m::max(self.raw(x, z), 0.0), dk.at(x, z));
        let water = |x: f64, z: f64| self.raw(x, z) <= 0.0 && dk.at(x, z) < 0.0;
        let sv =
            |x: f64, z: f64| if dk.at(x, z) > 0.0 { Some(SurfVel { vx, vy: 0.0, vz, w: cw, cx, cz }) } else { None };
        let carrier = || Some(Carrier { x: cx, z: cz, yaw, deck: 8.0, deck_at: None, att: None, land_ang: None });
        f(&Env { ground_y: &gy, water: Some(&water), surf_vel: Some(&sv), carrier: Some(&carrier), mods });
    }
    fn has_terrain(&self) -> bool {
        self.terrain.is_some()
    }
    fn terrain(&self, x: f64, z: f64) -> f64 {
        if self.carrier_world() { m::max(0.0, self.raw(x, z)) } else { 0.0 }
    }
    fn foes(&self, _side: i32) -> Option<Vec<Contact>> {
        self.foes.clone()
    }
    fn missiles(&self, _side: i32) -> Option<Vec<Contact>> {
        if self.foes.is_none() { None } else { self.missiles.clone() }
    }
    fn contact(&self, id: usize) -> Contact {
        self.contacts.get(&id).cloned().unwrap_or_else(|| panic!("contact {id} not recorded"))
    }
    fn in_flight(&self, tgt: usize) -> Option<f64> {
        self.in_flight.as_ref().map(|m| m[&tgt])
    }
    fn can_fire(&self) -> bool {
        self.fire
    }
    fn fire(&mut self, kind: &'static str, _a: &Airframe, store: Option<usize>, tgt: usize, w: Shot) {
        let wn = match w {
            Shot::Missile(w) => w.w,
            Shot::Gun(_) => "gun",
        };
        self.fires.borrow_mut().push((kind.into(), store.map_or(-1, |s| s as i64), tgt, wn.into()));
    }
    fn carrier(&self) -> Option<Ship> {
        if !self.carrier_world() {
            return None;
        }
        let w = &self.world;
        let n = |k: &str| f64_of(&w[k]);
        Some(Ship {
            x: n("x"),
            z: n("z"),
            yaw: n("yaw"),
            deck: 8.0,
            vx: Some(n("vx")),
            vz: Some(n("vz")),
            speed: Some(n("speed")),
            w: Some(n("w")),
            land_ang: None,
        })
    }
    fn anchor(&self) -> Option<Point> {
        if !self.anchor {
            return None;
        }
        Some(Point { x: f64_of(&self.world["x"]), y: Some(8.0), z: f64_of(&self.world["z"]) })
    }
    fn has_want_deck(&self) -> bool {
        self.want_deck
    }
    fn want_deck(&mut self) {
        self.wants += 1;
    }
    fn deck_clear(&self) -> String {
        self.deck_clear.clone().unwrap_or_default()
    }
}

fn make(ty: &str, g: f64) -> Airframe {
    match ty {
        "TOMCAT" => create_tomcat_sim(g, None, None),
        "HORNET" => ngc_air::jet::create_jet_sim(g),
        "SHRIKE" => create_shrike_sim(g, None),
        "REAPER" => create_reaper_sim(g, None),
        t => panic!("type {t}"),
    }
}
fn pilot_for(case: &Value, s: &Value) -> Pilot {
    let inp = &case["input"];
    let mut p = Pilot::new(
        make(inp["type"].as_str().unwrap(), f64_of(&inp["G"])),
        PilotOpts {
            side: Some(inp["side"].as_i64().unwrap() as i32),
            hook_lead: opt(&inp["T"]["hookLead"]),
            hard_deck: opt(&inp["T"]["hardDeck"]),
            params: inp["wingman"].as_str().map(ngc_air::pilot::wingman_params),
            ..PilotOpts::default()
        },
    );
    common::load(&mut p.a, &s["A"]);
    negz(&mut p.a, &s["A"]["negz"]);
    fd_load(&mut p.fd, &s["fd"]);
    pl_load(&mut p, &s["pl"]);
    p
}

#[test]
fn every_recorded_update() {
    replay("air/pilot.json", "pilot updates (airframe, FD, pilot after; event values)");
}

/// The pilot on the player's jets (the HORNET's jetfm.js sim, the player's TOMCAT) with the WINGMAN table.
#[test]
fn wingman_flights() {
    replay("air/wingman.json", "wingman pilot updates (HORNET and TOMCAT, WINGMAN table)");
}

fn replay(file: &str, label: &str) {
    let g = Golden::load(file);
    let h = &g.doc["cv41"];
    let cv = Cv41 { z0: f64_of(&h["z0"]), dz: f64_of(&h["dz"]), port: f64s(&h["port"]) };
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let (mut calls, mut said, mut fires) = (0, 0, 0);
    let mut by_state: HashMap<&'static str, usize> = HashMap::new();
    for case in g.cases() {
        if case["name"] == "recoveryCourse" {
            continue;
        }
        let name = case["name"].as_str().unwrap();
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            calls += 1;
            let at = format!("{name}#{k}");
            let mut p = pilot_for(case, &c["before"]);
            *by_state.entry(p.state.as_str()).or_default() += 1;
            let mut env = RecEnv::new(&c["before"]["env"], &cv);
            let ev = p.update(f64_of(&c["dt"]), &mut env);
            // the airframe
            let w = pilot_for(case, &c["after"]);
            let (ga, wa) = (common::numbers(&p.a), common::numbers(&w.a));
            assert_eq!(
                ga.iter().map(|x| &x.0).collect::<Vec<_>>(),
                wa.iter().map(|x| &x.0).collect::<Vec<_>>(),
                "{at}: airframe fields"
            );
            got.extend(ga.iter().map(|x| x.1));
            want.extend(wa.iter().map(|x| x.1));
            assert_eq!(format!("{:?}", flags(&p.a)), format!("{:?}", flags(&w.a)), "{at}: airframe flags");
            // the FD
            got.extend(fd_nums(&p.fd));
            want.extend(fd_nums(&w.fd));
            // the pilot (the restored log is placeholders: compare its length, and the new lines below)
            let nlines = c["said"].as_array().unwrap().len();
            let (gp, gf) = pl_nums(&p);
            let (wp, wf) = pl_nums(&w);
            assert_eq!(gf, wf, "{at}: pilot flags");
            assert_eq!(gp.len(), wp.len(), "{at}: pilot numbers");
            got.extend(gp);
            want.extend(wp);
            // events, messages, shots, wantDeck
            let we: Vec<Event> = c["events"].as_array().unwrap().iter().map(event_of).collect();
            assert_eq!(ev.len(), we.len(), "{at}: events");
            for (a, b) in ev.iter().zip(&we) {
                assert_eq!((a.e, a.k, a.wire), (b.e, b.k, b.wire), "{at}: event");
                assert_eq!(a.val.is_some(), b.val.is_some(), "{at}: event value");
                if let (Some(x), Some(y)) = (a.val, b.val) {
                    got.push(x);
                    want.push(y);
                }
            }
            // the log keeps 60 lines: the lines said this call are the last ones
            let said_now: Vec<(f64, String)> = c["said"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| (f64_of(&s["t"]), s["msg"].as_str().unwrap().to_string()))
                .collect();
            let tail: Vec<(f64, String)> = p.log[p.log.len() - nlines..].iter().map(|l| (l.t, l.msg.clone())).collect();
            assert_eq!(tail, said_now, "{at}: messages");
            said += nlines;
            let wf: Vec<(String, i64, usize, String)> = c["fires"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| {
                    (
                        f["kind"].as_str().unwrap().into(),
                        f["store"].as_i64().unwrap(),
                        f["tgt"].as_u64().unwrap() as usize,
                        f["w"].as_str().unwrap().into(),
                    )
                })
                .collect();
            fires += wf.len();
            assert_eq!(*env.fires.borrow(), wf, "{at}: shots");
            assert_eq!(env.wants as u64, c["wants"].as_u64().unwrap(), "{at}: wantDeck");
        }
    }
    let mut st: Vec<_> = by_state.into_iter().collect();
    st.sort();
    println!("{calls} recorded updates ({said} messages, {fires} shots), by state {st:?}");
    compare(label, &got, &want, Tol::DEFAULT).assert_ok();
}

#[test]
fn recovery_course_among_islands() {
    let g = Golden::load("air/pilot.json");
    let case = g.case("recoveryCourse");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let mut n = 0;
    for c in case["calls"].as_array().unwrap() {
        let hs: Vec<[f64; 4]> = c["hills"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| {
                let a = f64s(h);
                [a[0], a[1], a[2], a[3]]
            })
            .collect();
        let t = Terrain::Hills(hs);
        let terrain = |x: f64, z: f64| t.at(x, z);
        let cc = &c["c"];
        let d =
            DeckPos { x: f64_of(&cc["x"]), z: f64_of(&cc["z"]), yaw: f64_of(&cc["yaw"]), deck: f64_of(&cc["deck"]) };
        let nav1 = |x: f64, _z: f64| x > -800.0;
        let nav2 = |_x: f64, z: f64| z < 600.0;
        let nav: Option<&dyn Fn(f64, f64) -> bool> = match c["nav"].as_u64().unwrap() {
            0 => None,
            1 => Some(&nav1),
            _ => Some(&nav2),
        };
        let r = recovery_course(d, &terrain, nav);
        assert_eq!(r.is_some(), !c["out"].is_null(), "recoveryCourse #{n}");
        if let Some(r) = r {
            got.push(r);
            want.push(f64_of(&c["out"]));
        }
        n += 1;
    }
    println!("recoveryCourse: {n} ships");
    compare("recoveryCourse headings", &got, &want, Tol::DEFAULT).assert_ok();
}
