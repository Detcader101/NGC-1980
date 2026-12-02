//! tools/airbench.mjs ported unchanged, but for its RUNAWAY section (tests/airbench_rw.rs): the AI pilot
//! (ngc_air::pilot, the port of units/air/pilot.js) flying the real flight models only through stick, pedals and
//! throttles: the Tomcat sortie off the carrier (cat, climb, CAP, bingo, pattern, trap), a wave-off and a bolter, the
//! terrain look-ahead against a 700 m ridge, the REAPER's orbit, and air combat against the RW-4 SHRIKE and a SHAHED
//! salvo with the bench's game-level weapons (ngc_air::gameproj).
//!
//! The bench's worlds are rebuilt here as it builds them: the ALBATROSS' deck (the angled deck's sponson from
//! units/naval/cv41plan.js, read from the JS file: the naval domain is another agent's), its arena of projectiles with
//! the same decoy dice (the bench's LCG). The gun's dispersion is `Math.random` in the bench (unseeded: the JS bench
//! itself varies run to run there); here a seeded mulberry32. Fights are free runs: they are not expected to replay
//! the JS frame for frame (a last-bit difference of libm's sin / cos against V8's grows over thousands of frames, see
//! findings/native.md); the bench's own checks are what is asserted.
//! `cargo test -p ngc-air --test airbench -- --nocapture`

use ngc_air::airframe::{Airframe, Carrier, Env, KT, Mods, Stores};
use ngc_air::gameproj::{Aam, AamTarget, Decoys, aam, decoy_check, home_aam};
use ngc_air::pilot::{Contact, Mode, Pilot, PilotEnv, PilotOpts, Point, Ship, Shot, State};
use ngc_air::rwfm::{SHRIKE_STATIONS, Shahed, create_reaper_sim, create_shrike_sim, shahed_guide};
use ngc_air::tomcat::{create_tomcat_sim, station};
use ngc_air::{SurfVel, airframe::Event};
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use std::collections::{BTreeSet, HashMap};

const G: f64 = 9.0;
const DT: f64 = 1.0 / 60.0;
/// `run(secs, each)`: a few seconds of a sim, one frame at a time; returns the time it stopped.
fn run(secs: f64, mut each: impl FnMut(f64) -> bool) -> f64 {
    let mut t = 0.0;
    while t < secs {
        if !each(t) {
            return t;
        }
        t += DT;
    }
    secs
}

struct Checks {
    pass: usize,
    fail: Vec<String>,
}
impl Checks {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        let w = if want.is_empty() { String::new() } else { format!("   (want {want})") };
        println!("{}  {name:<52} {got}{w}", if ok { "PASS" } else { "FAIL" });
        if ok { self.pass += 1 } else { self.fail.push(name.to_string()) }
    }
    fn done(self) {
        println!("\n{} passed, {} failed", self.pass, self.fail.len());
        assert!(self.fail.is_empty(), "failed: {:?}", self.fail);
    }
}

// ------------------------------------------------------------------------------------------------- worlds
/// The deck edge of units/naval/cv41plan.js (`cv41Edge(z)[0]`), read from the JS file.
struct Cv41 {
    z0: f64,
    dz: f64,
    port: Vec<f64>,
}
impl Cv41 {
    fn load() -> Cv41 {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game/js/units/naval/cv41plan.js");
        let src = std::fs::read_to_string(path).expect("cv41plan.js");
        let num = |key: &str| -> f64 {
            let i = src.find(key).unwrap() + key.len();
            let rest = &src[i..];
            rest[..rest.find(',').unwrap()].trim().parse().unwrap()
        };
        let i = src.find("port: [").unwrap() + 7;
        let j = i + src[i..].find(']').unwrap();
        let port = src[i..j].split(',').map(|s| s.trim().parse().unwrap()).collect();
        Cv41 { z0: num("z0:"), dz: num("dz:"), port }
    }
    fn port(&self, z: f64) -> f64 {
        let p = &self.port;
        let f = (z - self.z0) / self.dz;
        let i = m::max(0.0, m::min((p.len() - 2) as f64, f.floor()));
        let t = m::max(0.0, m::min(1.0, f - i));
        let i = i as usize;
        p[i] + (p[i + 1] - p[i]) * t
    }
}

/// The ALBATROSS as war.js has it, sailing (`c`).
#[derive(Clone, Copy)]
struct Boat {
    x: f64,
    z: f64,
    yaw: f64,
    speed: f64,
    w: f64,
}
/// airbench `carrierWorld(c, terrain)` (or its `sea`: no carrier, no anchor).
struct World<'a> {
    c: Boat,
    carrier: bool,
    terrain: Box<dyn Fn(f64, f64) -> f64>,
    mods: Option<Mods>,
    cv: &'a Cv41,
}
impl<'a> World<'a> {
    fn carrier(c: Boat, terrain: Box<dyn Fn(f64, f64) -> f64>, cv: &'a Cv41) -> Self {
        World { c, carrier: true, terrain, mods: None, cv }
    }
    fn sea(cv: &'a Cv41) -> Self {
        World {
            c: Boat { x: 0.0, z: 0.0, yaw: 0.0, speed: 0.0, w: 0.0 },
            carrier: false,
            terrain: Box::new(|_, _| 0.0),
            mods: None,
            cv,
        }
    }
    fn loc(&self, x: f64, z: f64) -> (f64, f64) {
        let c = &self.c;
        let dx = x - c.x;
        let dz = z - c.z;
        let co = m::cos(c.yaw);
        let si = m::sin(c.yaw);
        (dx * co - dz * si, dx * si + dz * co)
    }
    fn deck_at(&self, x: f64, z: f64) -> f64 {
        let (lx, lz) = self.loc(x, z);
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
    /// `W.terrain`
    fn terr(&self, x: f64, z: f64) -> f64 {
        if self.carrier { m::max(0.0, (self.terrain)(x, z)) } else { 0.0 }
    }
    fn tick(&mut self, dt: f64) {
        let c = &mut self.c;
        c.x += -m::sin(c.yaw) * c.speed * dt;
        c.z += -m::cos(c.yaw) * c.speed * dt;
        c.yaw += c.w * dt;
    }
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        let mods = self.mods.clone();
        if !self.carrier {
            f(&Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| true), surf_vel: None, carrier: None, mods });
            return;
        }
        let c = self.c;
        let gy = |x: f64, z: f64| m::max(m::max((self.terrain)(x, z), 0.0), self.deck_at(x, z));
        let water = |x: f64, z: f64| (self.terrain)(x, z) <= 0.0 && self.deck_at(x, z) < 0.0;
        let sv = |x: f64, z: f64| {
            if self.deck_at(x, z) > 0.0 {
                Some(SurfVel {
                    vx: -m::sin(c.yaw) * c.speed,
                    vy: 0.0,
                    vz: -m::cos(c.yaw) * c.speed,
                    w: c.w,
                    cx: c.x,
                    cz: c.z,
                })
            } else {
                None
            }
        };
        let carrier =
            || Some(Carrier { x: c.x, z: c.z, yaw: c.yaw, deck: 8.0, deck_at: None, att: None, land_ang: None });
        f(&Env { ground_y: &gy, water: Some(&water), surf_vel: Some(&sv), carrier: Some(&carrier), mods });
    }
    fn ship(&self) -> Option<Ship> {
        if !self.carrier {
            return None;
        }
        let c = self.c;
        Some(Ship {
            x: c.x,
            z: c.z,
            yaw: c.yaw,
            deck: 8.0,
            vx: Some(-m::sin(c.yaw) * c.speed),
            vz: Some(-m::cos(c.yaw) * c.speed),
            speed: Some(c.speed),
            w: Some(c.w),
            land_ang: None,
        })
    }
    fn anchor(&self) -> Option<Point> {
        if self.carrier { Some(Point { x: self.c.x, y: Some(8.0), z: self.c.z }) } else { None }
    }
}

/// A world with nobody else in it.
struct Alone<'w, 'a>(&'w World<'a>);
impl PilotEnv for Alone<'_, '_> {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        self.0.with_air(f)
    }
    fn has_terrain(&self) -> bool {
        true
    }
    fn terrain(&self, x: f64, z: f64) -> f64 {
        self.0.terr(x, z)
    }
    fn contact(&self, id: usize) -> Contact {
        panic!("no contact {id} in an empty world")
    }
    fn carrier(&self) -> Option<Ship> {
        self.0.ship()
    }
    fn anchor(&self) -> Option<Point> {
        self.0.anchor()
    }
}

// ------------------------------------------------------------------------------------------------- game-level weapons
enum Body {
    Jet(Option<Box<Pilot>>),
    Drone(Box<Shahed>),
}
struct Unit {
    body: Body,
    side: i32,
    hp: f64,
    r: f64,
    name: &'static str,
    dec: Decoys,
    dying: bool,
    dead: bool,
    killed_by: Option<String>,
    shots: u32,
    missiles: u32,
    hit_by: u32,
    gun_hits: u32,
    delay: f64,
}
impl Unit {
    fn jet(p: Pilot, side: i32, hp: f64, r: f64, name: &'static str, decoys: f64) -> Unit {
        Unit {
            body: Body::Jet(Some(Box::new(p))),
            side,
            hp,
            r,
            name,
            dec: Decoys { decoys, flares: None },
            dying: false,
            dead: false,
            killed_by: None,
            shots: 0,
            missiles: 0,
            hit_by: 0,
            gun_hits: 0,
            delay: 0.0,
        }
    }
    fn pilot(&self) -> &Pilot {
        match &self.body {
            Body::Jet(Some(p)) => p,
            _ => panic!("{} has no pilot here", self.name),
        }
    }
    fn pilot_mut(&mut self) -> &mut Pilot {
        match &mut self.body {
            Body::Jet(Some(p)) => p,
            _ => panic!("{} has no pilot here", self.name),
        }
    }
    fn pv(&self) -> (Vector3, Vector3) {
        match &self.body {
            Body::Jet(Some(p)) => (p.a.pos, p.a.vel),
            Body::Drone(d) => (d.pos, d.vel),
            Body::Jet(None) => panic!("{} is being flown", self.name),
        }
    }
}
struct Proj {
    id: usize,
    gun: bool,
    side: i32,
    b: Aam,
    life: f64,
    w: &'static str,
}
const PROJ_ID: usize = 100_000;

/// airbench `arena(env, units, seed)`.
struct Arena {
    rs: f64,
    proj: Vec<Proj>,
    next: usize,
    gun_rng: Mulberry32,
}
impl Arena {
    fn new(seed: u32) -> Arena {
        Arena { rs: seed as f64 * 9301.0 + 49297.0, proj: Vec::new(), next: PROJ_ID, gun_rng: Mulberry32::new(seed) }
    }
    fn step(&mut self, dt: f64, units: &mut [Unit], w: &World) {
        let mut i = self.proj.len();
        while i > 0 {
            i -= 1;
            let pp = self.proj[i].b.p;
            {
                let b = &mut self.proj[i];
                b.life -= dt;
            }
            if !self.proj[i].gun {
                let tu = self.proj[i].b.tgt;
                let mut rs = self.rs;
                let mut rnd = || {
                    rs = (rs * 9301.0 + 49297.0) % 233280.0;
                    rs / 233280.0
                };
                let tp = tu.map(|t| units[t].pv().0);
                let b = &mut self.proj[i].b;
                match tu {
                    Some(t) => {
                        decoy_check(b, tp, Some(&mut units[t].dec), &mut rnd);
                    }
                    None => {
                        decoy_check(b, None, None, &mut rnd);
                    }
                }
                self.rs = rs;
                let tgt = b.tgt.map(|t| {
                    let (p, v) = units[t].pv();
                    AamTarget { p, v, dead: units[t].dead, dying: units[t].dying, gone: false }
                });
                home_aam(b, tgt, dt);
            } else {
                self.proj[i].b.v.y -= 9.0 * dt;
            }
            let b = &mut self.proj[i];
            b.b.p = b.b.p.add_scaled_vector(b.b.v, dt);
            let mut done = b.life <= 0.0 || b.b.p.y < w.terr(b.b.p.x, b.b.p.z);
            for (k, u) in units.iter_mut().enumerate() {
                if u.side == b.side || u.dying || done {
                    continue;
                }
                let up = u.pv().0;
                let (sx, sy, sz) = (b.b.p.x - pp.x, b.b.p.y - pp.y, b.b.p.z - pp.z);
                let l2 = sx * sx + sy * sy + sz * sz;
                let l2 = if l2 != 0.0 && !l2.is_nan() { l2 } else { 1.0 };
                let kk = m::max(0.0, m::min(1.0, ((up.x - pp.x) * sx + (up.y - pp.y) * sy + (up.z - pp.z) * sz) / l2));
                let d = m::hypot3(pp.x + sx * kk - up.x, pp.y + sy * kk - up.y, pp.z + sz * kk - up.z);
                let hit = |u: &mut Unit, dmg: f64, by: &str| {
                    u.hp -= dmg;
                    if u.hp <= 0.0 && !u.dying {
                        u.dying = true;
                        u.killed_by = Some(by.to_string());
                    }
                };
                if !b.gun && b.b.tgt == Some(k) && d < aam::FUSE {
                    hit(u, 9.0, b.w);
                    done = true;
                    u.hit_by += 1;
                } else if b.gun && d < u.r {
                    hit(u, 1.4, "gun");
                    done = true;
                    u.gun_hits += 1;
                }
            }
            if done {
                self.proj.remove(i);
            }
        }
    }
}

/// The world seen by unit `me` while it flies (the arena's env functions).
struct Fight<'u, 'w, 'a> {
    w: &'w World<'a>,
    units: &'u [Unit],
    me: usize,
    arena: &'u mut Arena,
    fired: Vec<(bool, &'static str)>,
}
impl Fight<'_, '_, '_> {
    fn unit_contact(&self, i: usize) -> Contact {
        let u = &self.units[i];
        let (p, v) = u.pv();
        Contact {
            id: i + 1,
            p,
            v,
            air: true,
            dead: u.dead,
            dying: u.dying,
            gone: false,
            aam: false,
            tgt: None,
            type_name: Some(u.name.to_string()),
        }
    }
    fn proj_contact(b: &Proj) -> Contact {
        Contact {
            id: b.id,
            p: b.b.p,
            v: b.b.v,
            air: false,
            dead: false,
            dying: false,
            gone: false,
            aam: !b.gun,
            tgt: b.b.tgt.map(|t| t + 1),
            type_name: None,
        }
    }
}
impl PilotEnv for Fight<'_, '_, '_> {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        self.w.with_air(f)
    }
    fn has_terrain(&self) -> bool {
        true
    }
    fn terrain(&self, x: f64, z: f64) -> f64 {
        self.w.terr(x, z)
    }
    fn foes(&self, side: i32) -> Option<Vec<Contact>> {
        Some(
            (0..self.units.len())
                .filter(|&i| i != self.me && self.units[i].side != side && !self.units[i].dead && !self.units[i].dying)
                .map(|i| self.unit_contact(i))
                .collect(),
        )
    }
    fn missiles(&self, side: i32) -> Option<Vec<Contact>> {
        Some(self.arena.proj.iter().filter(|b| !b.gun && b.side != side).map(Self::proj_contact).collect())
    }
    fn contact(&self, id: usize) -> Contact {
        if id >= PROJ_ID {
            Self::proj_contact(self.arena.proj.iter().find(|b| b.id == id).expect("projectile"))
        } else {
            self.unit_contact(id - 1)
        }
    }
    fn in_flight(&self, tgt: usize) -> Option<f64> {
        Some(self.arena.proj.iter().filter(|b| !b.gun && b.b.tgt.map(|t| t + 1) == Some(tgt)).count() as f64)
    }
    fn can_fire(&self) -> bool {
        true
    }
    fn fire(&mut self, kind: &'static str, a: &Airframe, store: Option<usize>, tgt: usize, w: Shot) {
        let side = self.units[self.me].side;
        let f = a.forward();
        let id = self.arena.next;
        self.arena.next += 1;
        match w {
            Shot::Gun(g) => {
                let r = &mut self.arena.gun_rng;
                let jit =
                    Vector3::new((r.next_f64() - 0.5) * 8.0, (r.next_f64() - 0.5) * 8.0, (r.next_f64() - 0.5) * 8.0);
                let b = Aam {
                    p: a.pos.add_scaled_vector(f, 9.0),
                    v: f.multiply_scalar(g.speed).add(a.vel).add(jit),
                    tgt: None,
                    age: 0.0,
                    spd: 0.0,
                    dc: None,
                };
                self.arena.proj.push(Proj { id, gun: true, side, b, life: 1.3, w: "gun" });
                self.fired.push((true, kind));
            }
            Shot::Missile(wp) => {
                let Stores::List(stores) = &a.stores else { panic!("stores") };
                let st = &stores[store.unwrap()].st;
                let sp = if a.p.name == "SHRIKE" {
                    SHRIKE_STATIONS.iter().find(|s| s.0 == st).map(|s| s.1)
                } else {
                    station(st)
                }
                .unwrap_or([0.0, -1.0, 0.0]);
                let p = a.world_point(sp);
                let b = Aam {
                    p,
                    v: f.multiply_scalar(wp.v0).add(a.vel),
                    tgt: Some(tgt - 1),
                    age: 0.0,
                    spd: a.vel.length() + wp.v0,
                    dc: None,
                };
                self.arena.proj.push(Proj { id, gun: false, side, b, life: wp.life, w: kind });
                self.fired.push((false, kind));
            }
        }
    }
    fn carrier(&self) -> Option<Ship> {
        self.w.ship()
    }
    fn anchor(&self) -> Option<Point> {
        self.w.anchor()
    }
}

/// Fly unit `i` one frame in the arena.
fn fly_unit(units: &mut [Unit], i: usize, w: &World, arena: &mut Arena) -> Vec<Event> {
    let Body::Jet(slot) = &mut units[i].body else { panic!("not a jet") };
    let mut p = slot.take().unwrap();
    let mut env = Fight { w, units, me: i, arena, fired: Vec::new() };
    let ev = p.update(DT, &mut env);
    let fired = std::mem::take(&mut env.fired);
    for (gun, _) in fired {
        if gun {
            units[i].shots += 1;
        } else {
            units[i].missiles += 1;
        }
    }
    let Body::Jet(slot) = &mut units[i].body else { unreachable!() };
    *slot = Some(p);
    ev
}

fn tomcat(fuel_x: Option<f64>, seed: Option<u32>) -> Airframe {
    create_tomcat_sim(G, fuel_x, seed)
}
fn print_log(p: &Pilot) {
    for l in &p.log {
        println!("   {} {}", l.t, l.msg);
    }
}

// ------------------------------------------------------------------------------------------------- 1. the sortie
fn sortie(ck: &mut Checks, cv: &Cv41) {
    println!("--- Tomcat sortie: cat, climb, CAP over the ship, bingo, pattern, trap ---");
    for (label, speed, turn) in [("ship 6 m/s straight", 6.0, 0.0), ("ship 4 m/s, turns during CAP", 4.0, 0.012)] {
        let mut w = World::carrier(Boat { x: 0.0, z: 0.0, yaw: 0.4, speed, w: 0.0 }, Box::new(|_, _| 0.0), cv);
        let mut a = tomcat(Some(10.0), None);
        a.reset(0.0, 8.0, 0.0, 0.0, true, false, 0.0, 0.0);
        a.fuel = 5200.0;
        let mut p =
            Pilot::new(a, PilotOpts { side: Some(1), name: Some("VICTORY 201".into()), ..PilotOpts::default() });
        p.launch(&Alone(&w));
        let mut t0: HashMap<State, f64> = HashMap::new();
        let (mut max_r, mut min_r, mut cap_alt, mut nz_max, mut ok) = (0.0f64, 1e9f64, Vec::new(), 0.0f64, true);
        let tt = run(900.0, |t| {
            w.c.w = if turn != 0.0 && p.state == State::Cap && t > 60.0 && t < 120.0 { turn } else { 0.0 };
            p.update(DT, &mut Alone(&w));
            w.tick(DT);
            t0.entry(p.state).or_insert(t);
            if p.state == State::Cap && p.state_t > 20.0 {
                let r = m::hypot2(p.a.pos.x - w.c.x, p.a.pos.z - w.c.z);
                max_r = m::max(max_r, r);
                min_r = m::min(min_r, r);
                cap_alt.push(p.a.pos.y);
            }
            if !p.a.on_ground {
                nz_max = m::max(nz_max, p.a.nz);
            }
            if p.a.dead.is_some() {
                ok = false;
                return false;
            }
            !p.recovered
        });
        if !p.recovered {
            print_log(&p);
        }
        let ca = if cap_alt.is_empty() { 0.0 } else { cap_alt.iter().sum::<f64>() / cap_alt.len() as f64 };
        let fmt0 = |s: State| t0.get(&s).map_or("undefined".into(), |t| format!("{t:.0}"));
        ck.check(
            &format!("[{label}] cat shot and climb-out"),
            t0.contains_key(&State::Climb) && t0.get(&State::Cap).is_some_and(|&t| t < 60.0),
            format!("cap reached at {} s", fmt0(State::Cap)),
            "< 60 s",
        );
        ck.check(
            &format!("[{label}] CAP orbit over the ship"),
            min_r > 250.0 && max_r < 900.0 && ca > 180.0 && ca < 320.0,
            format!("r {min_r:.0}-{max_r:.0} m, alt {ca:.0} m"),
            "r 250-900, alt ~240",
        );
        ck.check(
            &format!("[{label}] bingo -> RTB"),
            t0.contains_key(&State::Rtb),
            format!("rtb at {} s", fmt0(State::Rtb)),
            "",
        );
        let trap = match p.trapped {
            Some(e) => format!(
                "{} wire at {tt:.0} s, {} wave-offs, {} bolters, td {} m/s",
                e.wire.unwrap(),
                p.waveoffs,
                p.bolters,
                p.td.map_or("-".into(), |td| format!("{:.1}", td.0))
            ),
            None => format!("no trap: {} {}", p.state.as_str(), p.why),
        };
        ck.check(&format!("[{label}] trap"), p.trapped.is_some() && p.recovered && ok, trap, "");
        ck.check(
            &format!("[{label}] never over 7.5 g, never below 60 m AGL (bar the approach)"),
            nz_max < 7.5 && p.min_agl > 60.0,
            format!("{nz_max:.1} g, {:.0} m", p.min_agl),
            "",
        );
    }
}

// ------------------------------------------------------------------------------------------------- 1b. wave-off, bolter
fn recovery(ck: &mut Checks, cv: &Cv41) {
    println!("--- recovery: a wave-off (shoved off the centreline in close), a bolter (hook skips) ---");
    for kind in ["waveoff", "bolter"] {
        let mut w = World::carrier(Boat { x: 0.0, z: 0.0, yaw: -0.7, speed: 5.0, w: 0.0 }, Box::new(|_, _| 0.0), cv);
        let mut a = tomcat(Some(10.0), None);
        a.reset(0.0, 0.0, 0.0, 0.0, true, true, 70.0, 200.0);
        let (x, z) = (w.c.x + m::sin(0.7) * -900.0 + 0.0, w.c.z + m::cos(0.7) * 900.0);
        a.pos = Vector3::new(x - 600.0, 130.0, z);
        for e in &mut a.eng {
            e.n = 0.85;
        }
        a.fuel = 4500.0;
        let mut p = Pilot::new(a, PilotOpts { side: Some(1), ..PilotOpts::default() });
        p.spawn_air(State::Rtb);
        let mut shoved = false;
        let hook_bad = kind == "bolter";
        let mut mods = Mods::none(2);
        run(600.0, |_| {
            mods.hook_ok = !(hook_bad && p.bolters == 0);
            w.mods = Some(mods.clone());
            if kind == "waveoff" && !shoved && p.lso.is_some_and(|l| l.r < 250.0) && p.state == State::Final {
                shoved = true;
                p.a.pos.x += m::cos(w.c.yaw) * 14.0;
                p.a.pos.z -= m::sin(w.c.yaw) * 14.0;
            }
            p.update(DT, &mut Alone(&w));
            w.tick(DT);
            !(p.a.dead.is_some() || p.recovered)
        });
        if !p.recovered {
            print_log(&p);
        }
        let wire = p.trapped.map_or("no trap".into(), |e| format!("{} wire", e.wire.unwrap()));
        let dead = p.a.dead.map_or("false".into(), |d| d.as_str().to_string());
        if kind == "waveoff" {
            ck.check(
                "wave-off in close, round again, trap",
                p.waveoffs >= 1 && p.recovered && p.a.dead.is_none(),
                format!("{} wave-offs, {wire}, dead {dead}", p.waveoffs),
                "",
            );
        } else {
            ck.check(
                "bolter (hook skips), round again, trap",
                p.bolters >= 1 && p.recovered && p.a.dead.is_none(),
                format!("{} bolters, {} wave-offs, {wire}, dead {dead}", p.bolters, p.waveoffs),
                "",
            );
        }
    }
}

// ------------------------------------------------------------------------------------------------- 2. terrain
fn ridge(x: f64, z: f64) -> f64 {
    let a = z + 2200.0;
    let b = x - 300.0;
    let c = z + 900.0;
    700.0 * m::exp(-(a * a) / (2.0 * 90000.0)) * (1.0 - m::min(1.0, x.abs() / 4000.0))
        + 50.0 * m::exp(-(b * b + c * c) / 20000.0)
}
fn terrain(ck: &mut Checks, cv: &Cv41) {
    println!("--- terrain look-ahead: low CAP point in front of a 700 m ridge ---");
    let w = World::carrier(Boat { x: 0.0, z: 3000.0, yaw: 0.0, speed: 0.0, w: 0.0 }, Box::new(ridge), cv);
    let mut a = tomcat(None, None);
    a.reset(0.0, 0.0, 0.0, 0.0, true, true, 75.0, 150.0);
    for e in &mut a.eng {
        e.n = 0.9;
    }
    let mut p = Pilot::new(a, PilotOpts { side: Some(1), ..PilotOpts::default() });
    p.anchor = Some(Point { x: 0.0, y: Some(0.0), z: -4000.0 });
    p.spawn_air(State::Cap);
    let mut min_clr = 1e9f64;
    run(90.0, |_| {
        p.update(DT, &mut Alone(&w));
        min_clr = m::min(min_clr, p.a.pos.y - ridge(p.a.pos.x, p.a.pos.z));
        p.a.dead.is_none()
    });
    let dead = p.a.dead.map_or("false".into(), |d| d.as_str().to_string());
    ck.check(
        "flies over / round a 700 m ridge",
        p.a.dead.is_none() && min_clr > 25.0,
        format!("min clearance {min_clr:.0} m, dead {dead}"),
        "> 25 m",
    );
    let mut b = tomcat(None, None);
    b.reset(0.0, 0.0, 0.0, 0.0, true, true, 80.0, 120.0);
    for e in &mut b.eng {
        e.n = 0.9;
    }
    let mut q = Pilot::new(b, PilotOpts { side: Some(1), ..PilotOpts::default() });
    q.anchor = Some(Point { x: 0.0, y: Some(0.0), z: -2200.0 });
    q.spawn_air(State::Cap);
    q.a.vel = Vector3::new(0.0, -15.0, -80.0);
    min_clr = 1e9;
    run(60.0, |_| {
        q.update(DT, &mut Alone(&w));
        min_clr = m::min(min_clr, q.a.pos.y - ridge(q.a.pos.x, q.a.pos.z));
        q.a.dead.is_none()
    });
    ck.check(
        "CAP point on the ridge top: stays clear",
        q.a.dead.is_none() && min_clr > 20.0,
        format!("min clearance {min_clr:.0} m"),
        "",
    );
}

// ------------------------------------------------------------------------------------------------- RUNAWAY: the REAPER's orbit
fn reaper_orbit(ck: &mut Checks, cv: &Cv41) {
    println!("--- RUNAWAY aircraft: the REAPER's orbit (the rest of the section: tests/airbench_rw.rs) ---");
    let sea = World::sea(cv);
    let mut q = create_reaper_sim(G, None);
    q.reset(0.0, 0.0, 0.0, 0.0, true, true, 28.0, 260.0);
    q.eng[0].n = 0.6;
    let mut p = Pilot::new(q, PilotOpts { side: Some(2), ..PilotOpts::default() });
    p.anchor = Some(Point { x: 300.0, y: Some(0.0), z: -300.0 });
    p.spawn_air(State::Patrol);
    let (mut rmin, mut rmax) = (1e9f64, 0.0f64);
    run(240.0, |t| {
        p.update(DT, &mut Alone(&sea));
        if t > 120.0 {
            let r = m::hypot2(p.a.pos.x - 300.0, p.a.pos.z + 300.0);
            rmin = m::min(rmin, r);
            rmax = m::max(rmax, r);
        }
        true
    });
    ck.check(
        "REAPER orbits its spot",
        rmin > 150.0 && rmax < 500.0 && (p.a.pos.y - 260.0).abs() < 60.0,
        format!("r {rmin:.0}-{rmax:.0} m, alt {:.0} m, {:.0} KEAS", p.a.pos.y, p.a.eas * KT),
        "",
    );
}

// ------------------------------------------------------------------------------------------------- 3. air combat
struct FightResult {
    end: Option<&'static str>,
    modes: BTreeSet<&'static str>,
    shrike_shots: u32,
    crashed: bool,
    line: String,
}
fn fight(seed: u32, mode: &str, cv: &Cv41) -> FightResult {
    let w = World::carrier(Boat { x: 0.0, z: 0.0, yaw: 0.0, speed: 0.0, w: 0.0 }, Box::new(|_, _| 0.0), cv);
    let mut a = tomcat(None, Some(seed));
    a.reset(0.0, 0.0, 0.0, 0.0, true, true, 75.0, 250.0);
    for e in &mut a.eng {
        e.n = 0.9;
    }
    a.fuel = 5000.0;
    let mut s = create_shrike_sim(G, None);
    let sd = seed as f64;
    let ang = sd * 1.1;
    if mode == "bvr" {
        s.reset(
            m::sin(ang) * 2200.0,
            0.0,
            -1500.0 + m::cos(ang) * 1200.0,
            ang + std::f64::consts::PI * (if !seed.is_multiple_of(2) { 1.0 } else { 0.6 }),
            true,
            true,
            80.0,
            200.0 + sd * 20.0,
        );
    } else {
        s.reset(
            (sd - 3.5) * 40.0,
            0.0,
            -900.0,
            std::f64::consts::PI + (sd - 3.5) * 0.1,
            true,
            true,
            80.0,
            230.0 + sd * 10.0,
        );
        if let Stores::List(st) = &mut a.stores {
            st.retain(|s| s.w == "aim9");
        }
    }
    for e in &mut s.eng {
        e.n = 0.9;
    }
    let mut pt = Pilot::new(a, PilotOpts { side: Some(1), ..PilotOpts::default() });
    let mut ps = Pilot::new(s, PilotOpts { side: Some(2), ..PilotOpts::default() });
    pt.anchor = Some(Point { x: 0.0, y: Some(0.0), z: -500.0 });
    ps.anchor = Some(Point { x: 0.0, y: Some(0.0), z: -500.0 });
    pt.spawn_air(State::Cap);
    ps.spawn_air(State::Cap);
    pt.unit = Some(1);
    ps.unit = Some(2);
    let mut units = vec![Unit::jet(pt, 1, 4.0, 4.5, "TOMCAT", 6.0), Unit::jet(ps, 2, 2.0, 3.5, "SHRIKE", 2.0)];
    let mut ar = Arena::new(seed);
    let mut modes = BTreeSet::new();
    let mut end = None;
    let mut min_alt = 1e9f64;
    let t = run(150.0, |_| {
        for i in 0..units.len() {
            if units[i].dying {
                continue;
            }
            fly_unit(&mut units, i, &w, &mut ar);
            modes.insert(units[i].pilot().mode.map_or("undefined", Mode::as_str));
            if units[i].pilot().a.dead.is_some() {
                units[i].dying = true;
                if units[i].killed_by.is_none() {
                    units[i].killed_by = Some("ground".into());
                }
            }
        }
        min_alt = m::min(min_alt, m::min(units[0].pilot().a.pos.y, units[1].pilot().a.pos.y));
        ar.step(DT, &mut units, &w);
        if units[1].dying {
            end = Some("win");
            return false;
        }
        if units[0].dying {
            end = Some("loss");
            return false;
        }
        true
    });
    let by = match end {
        Some("win") => units[1].killed_by.clone(),
        Some(_) => units[0].killed_by.clone(),
        None => None,
    };
    let (u0, u1) = (&units[0], &units[1]);
    let line = format!(
        "   {mode} seed {seed}: {} at {t:.0} s by {}  T: {} msl {} rds {}+{} hits taken, {:.1} g | S: {} msl {} rds, {:.1} g | min alt {min_alt:.0}",
        end.unwrap_or("draw"),
        by.unwrap_or("-".into()),
        u0.missiles,
        u0.shots,
        u0.hit_by,
        u0.gun_hits,
        u0.pilot().a.nz_max,
        u1.missiles,
        u1.shots,
        u1.pilot().a.nz_max
    );
    FightResult {
        end,
        modes,
        shrike_shots: u1.shots,
        crashed: units.iter().any(|u| u.killed_by.as_deref() == Some("ground")),
        line,
    }
}
fn combat(ck: &mut Checks, cv: &Cv41) {
    println!("--- Tomcat vs RW-4 SHRIKE (game-level weapons, decoys) ---");
    for mode in ["bvr", "merge"] {
        let r: Vec<FightResult> = (1..=6).map(|s| fight(s, mode, cv)).collect();
        for x in &r {
            println!("{}", x.line);
        }
        let wins = r.iter().filter(|x| x.end == Some("win")).count();
        let losses = r.iter().filter(|x| x.end == Some("loss")).count();
        let crashed = r.iter().filter(|x| x.crashed).count();
        let modes: BTreeSet<&str> = r.iter().flat_map(|x| x.modes.iter().copied()).collect();
        let tally = format!("{wins} wins / {losses} losses / {} draws", 6 - wins - losses);
        if mode == "bvr" {
            ck.check("BVR: the Tomcat wins most fights", wins >= 4, tally, ">= 4 of 6");
        } else {
            ck.check(
                "MERGE: a real fight (guns and missiles), the Tomcat wins some",
                r.iter().any(|x| x.shrike_shots > 0) && wins >= 2,
                tally,
                "",
            );
            ck.check(
                "MERGE: pursuit modes used (lead / pure / lag / break)",
                ["lead", "pure", "lag", "break"].iter().all(|m| modes.contains(m)),
                modes.iter().copied().collect::<Vec<_>>().join(" "),
                "",
            );
        }
        ck.check(
            &format!("{}: nobody flies into the sea", mode.to_uppercase()),
            crashed == 0,
            format!("{crashed} crashed"),
            "",
        );
    }
}

// ------------------------------------------------------------------------------------------------- 4. low, slow drones
fn drones(ck: &mut Checks, cv: &Cv41) {
    println!("--- Tomcat on CAP vs a SHAHED salvo at 70 m ---");
    let (mut kills, mut crashes, mut min_alt) = (0, 0, 1e9f64);
    let mut lines = Vec::new();
    for seed in 1..=3u32 {
        let w = World::carrier(Boat { x: 0.0, z: 0.0, yaw: 0.0, speed: 0.0, w: 0.0 }, Box::new(|_, _| 0.0), cv);
        let mut a = tomcat(None, Some(seed));
        a.reset(0.0, 0.0, 400.0, 0.0, true, true, 75.0, 240.0);
        for e in &mut a.eng {
            e.n = 0.9;
        }
        a.fuel = 5000.0;
        let mut pt = Pilot::new(a, PilotOpts { side: Some(1), ..PilotOpts::default() });
        pt.anchor = Some(Point { x: 0.0, y: Some(0.0), z: 0.0 });
        pt.spawn_air(State::Cap);
        pt.unit = Some(1);
        let mut units = vec![Unit::jet(pt, 1, 4.0, 4.5, "TOMCAT", 6.0)];
        let tgt = Vector3::new(0.0, 8.0, 0.0);
        for k in 0..4 {
            let kf = k as f64;
            let mut d = Shahed::new(G);
            d.launch(1400.0 + kf * 20.0, 5.0, -1200.0 + kf * 15.0, m::atan2(-1400.0, 1200.0) + (kf - 1.5) * 0.08, 0.35);
            units.push(Unit {
                body: Body::Drone(Box::new(d)),
                side: 2,
                hp: 1.0,
                r: 2.0,
                name: "SHAHED",
                dec: Decoys { decoys: 0.0, flares: None },
                dying: false,
                dead: false,
                killed_by: None,
                shots: 0,
                missiles: 0,
                hit_by: 0,
                gun_hits: 0,
                delay: seed as f64 * 0.5 + kf * 1.3,
            });
        }
        let mut ar = Arena::new(seed);
        run(120.0, |t| {
            if !units[0].dying {
                fly_unit(&mut units, 0, &w, &mut ar);
                min_alt = m::min(min_alt, units[0].pilot().a.pos.y);
                if units[0].pilot().a.dead.is_some() {
                    units[0].dying = true;
                    crashes += 1;
                }
            }
            for u in units.iter_mut() {
                if u.dying || u.dead {
                    continue;
                }
                let delay = u.delay;
                if let Body::Drone(d) = &mut u.body {
                    if t < delay {
                        continue;
                    }
                    shahed_guide(d, tgt, &|x, z| w.terr(x, z), 70.0, 380.0);
                    d.step(DT);
                    if d.pos.y <= 0.3 {
                        u.dead = true;
                    }
                }
            }
            ar.step(DT, &mut units, &w);
            !units.iter().all(|u| !matches!(u.body, Body::Drone(_)) || u.dying || u.dead)
        });
        let k = units.iter().filter(|u| matches!(u.body, Body::Drone(_)) && u.dying).count();
        kills += k;
        lines.push(format!(
            "   seed {seed}: {k}/4 shot down, Tomcat {}, {} missiles {} rounds, min alt {min_alt:.0} m",
            if units[0].dying { "LOST" } else { "ok" },
            units[0].missiles,
            units[0].shots
        ));
        let _ = units[0].pilot_mut();
    }
    println!("{}", lines.join("\n"));
    ck.check(
        "chasing low drones: never into the sea",
        crashes == 0 && min_alt > 40.0,
        format!("{crashes} crashed, min alt {min_alt:.0} m"),
        "",
    );
    ck.check("and it shoots some down", kills >= 4, format!("{kills}/12 SHAHEDs"), "");
}

#[test]
fn airbench() {
    let cv = Cv41::load();
    let mut ck = Checks { pass: 0, fail: Vec::new() };
    sortie(&mut ck, &cv);
    recovery(&mut ck, &cv);
    terrain(&mut ck, &cv);
    reaper_orbit(&mut ck, &cv);
    combat(&mut ck, &cv);
    drones(&mut ck, &cv);
    ck.done();
}
