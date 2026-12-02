//! tools/commanderbench.mjs, the jets' wingman checks unchanged (units/commander/wingman.js on the player's HORNET and
//! TOMCAT): ngc-war's `create_wingman` / `recall` over ngc-air's pilot and jets, flown in closed loop in the bench's
//! `carrierWorld` (the ALBATROSS as airbench.mjs has it: a 120 x 28 m deck 8 m up, the island to starboard, sailing
//! straight at 5 m/s), and `recoveryCourse`. No war tick is involved: the wingman flies alone with the ship.
//! `cargo test -j 6 -p ngc-war --test wingmanbench -- --nocapture`
use std::cell::RefCell;

use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Env};
use ngc_air::jet::create_jet_sim;
use ngc_air::pilot::{Contact, DeckPos, Pilot, PilotEnv, Point, Ship, recovery_course};
use ngc_air::tomcat::create_tomcat_sim;
use ngc_core::jsmath::{cos, max, min, sin};
use ngc_war::wingman::{create_wingman, recall};
use ngc_world::net::Net;

const DT: f64 = 1.0 / 60.0;

#[derive(Clone, Copy)]
struct Boat {
    x: f64,
    z: f64,
    yaw: f64,
    speed: f64,
}

/// commanderbench `carrierWorld(c, terr = () => -14)`.
struct World<'a> {
    c: Boat,
    terr: &'a dyn Fn(f64, f64) -> f64,
}
impl World<'_> {
    fn loc(&self, x: f64, z: f64) -> (f64, f64) {
        let c = &self.c;
        let dx = x - c.x;
        let dz = z - c.z;
        let co = cos(c.yaw);
        let si = sin(c.yaw);
        (dx * co - dz * si, dx * si + dz * co)
    }
    fn deck_at(&self, x: f64, z: f64) -> f64 {
        let (lx, lz) = self.loc(x, z);
        let mut hw = 14.0 * 0.97;
        let mut h = -1e9;
        if lz < -44.0 {
            hw *= max(0.0, (lz + 66.0) / 22.0);
        }
        if lx.abs() < hw && lz > -66.0 && lz < 60.0 {
            h = 8.0;
        }
        if (lx - 10.5).abs() < 2.9 && (lz - 6.0).abs() < 9.0 {
            h = 25.0;
        }
        h
    }
    /// `terrain: (x, z) => Math.max(0, terr(x, z))`
    fn terrain(&self, x: f64, z: f64) -> f64 {
        max(0.0, (self.terr)(x, z))
    }
    /// `groundY: (x, z) => Math.max(0, terr(x, z), deckAt(x, z))`
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        max(max(0.0, (self.terr)(x, z)), self.deck_at(x, z))
    }
    fn tick(&mut self, dt: f64) {
        let c = &mut self.c;
        c.x += -sin(c.yaw) * c.speed * dt;
        c.z += -cos(c.yaw) * c.speed * dt;
    }
}
impl PilotEnv for World<'_> {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        let c = self.c;
        let gy = |x: f64, z: f64| self.ground_y(x, z);
        let water = |x: f64, z: f64| self.deck_at(x, z) < 0.0 && (self.terr)(x, z) <= 0.0;
        let sv = |x: f64, z: f64| {
            if self.deck_at(x, z) > 0.0 {
                Some(SurfVel {
                    vx: -sin(c.yaw) * c.speed,
                    vy: 0.0,
                    vz: -cos(c.yaw) * c.speed,
                    w: 0.0,
                    cx: c.x,
                    cz: c.z,
                })
            } else {
                None
            }
        };
        let carrier =
            || Some(Carrier { x: c.x, z: c.z, yaw: c.yaw, deck: 8.0, deck_at: None, att: None, land_ang: None });
        f(&Env { ground_y: &gy, water: Some(&water), surf_vel: Some(&sv), carrier: Some(&carrier), mods: None });
    }
    fn has_terrain(&self) -> bool {
        true
    }
    fn terrain(&self, x: f64, z: f64) -> f64 {
        World::terrain(self, x, z)
    }
    // foes / missiles: empty generators; inFlight 0; fire does nothing
    fn foes(&self, _: i32) -> Option<Vec<Contact>> {
        Some(Vec::new())
    }
    fn missiles(&self, _: i32) -> Option<Vec<Contact>> {
        Some(Vec::new())
    }
    fn contact(&self, id: usize) -> Contact {
        panic!("no contact {id} in the bench's world")
    }
    fn in_flight(&self, _: usize) -> Option<f64> {
        Some(0.0)
    }
    fn can_fire(&self) -> bool {
        true
    }
    fn carrier(&self) -> Option<Ship> {
        let c = self.c;
        Some(Ship {
            x: c.x,
            z: c.z,
            yaw: c.yaw,
            deck: 8.0,
            vx: Some(-sin(c.yaw) * c.speed),
            vz: Some(-cos(c.yaw) * c.speed),
            speed: Some(c.speed),
            w: Some(0.0),
            land_ang: None,
        })
    }
    fn anchor(&self) -> Option<Point> {
        Some(Point { x: self.c.x, y: Some(8.0), z: self.c.z })
    }
}

fn jet(kind: &str) -> Airframe {
    if kind == "HORNET" { create_jet_sim(9.0) } else { create_tomcat_sim(9.0, None, None) }
}
fn step(p: &mut Pilot, a: &mut Airframe, w: &mut World) {
    p.with_airframe(a, |p| {
        p.update(DT, w);
    });
    w.tick(DT);
}

struct Checks {
    n: u32,
    fails: Vec<String>,
}
impl Checks {
    fn check(&mut self, name: &str, ok: bool, got: String) {
        self.n += 1;
        println!("{}  {name:<54} {got}", if ok { "PASS" } else { "FAIL" });
        if !ok {
            self.fails.push(name.to_string());
        }
    }
}

#[test]
fn commanderbench_wingman() {
    let mut ck = Checks { n: 0, fails: Vec::new() };
    let sea = |_: f64, _: f64| -14.0;
    for kind in ["HORNET", "TOMCAT"] {
        let mut w = World { c: Boat { x: 0.0, z: 0.0, yaw: 0.4, speed: 5.0 }, terr: &sea };
        let mut a = jet(kind);
        a.reset(600.0, 0.0, -500.0, 1.2, true, true, 80.0, 260.0);
        for e in &mut a.eng {
            e.n = 0.85;
        }
        a.gear_cmd = 0.0;
        a.flap_sel = 0;
        let mut p = create_wingman(&mut a, kind, kind);
        let st0 = p.state.as_str();
        let (mut t, mut recalled, mut min_y, mut seen_cap) = (0.0, false, 1e9, false);
        while t < 700.0 {
            if p.state.as_str() == "cap" {
                seen_cap = true;
            }
            if !recalled && t > 40.0 {
                recall(&mut p, &mut a);
                recalled = true;
            }
            step(&mut p, &mut a, &mut w);
            if p.state.as_str() != "final" && p.state.as_str() != "trapped" && !a.on_ground {
                min_y = min(min_y, a.pos.y);
            }
            if a.dead.is_some() || p.recovered {
                break;
            }
            t += DT;
        }
        ck.check(&format!("wingman {kind}: takes over in the air on CAP"), st0 == "cap" && seen_cap, st0.into());
        let wire = p.trapped.as_ref().and_then(|e| e.wire).map_or("?".into(), |x| x.to_string());
        ck.check(
            &format!("wingman {kind}: recalled, flies the pattern and traps"),
            p.recovered && a.dead.is_none(),
            if p.recovered {
                format!("{wire} wire at {t:.0} s, {} wave-offs", p.waveoffs)
            } else {
                format!("{:?} {} {}", a.dead, p.state.as_str(), p.why)
            },
        );
        ck.check(
            &format!("wingman {kind}: never below 60 m outside the approach"),
            min_y > 60.0,
            format!("{min_y:.0} m"),
        );
    }
    {
        // just off the cat, gear down, low: climbs out first
        let mut w = World { c: Boat { x: 0.0, z: 0.0, yaw: 0.0, speed: 5.0 }, terr: &sea };
        let mut a = create_jet_sim(9.0);
        a.reset(0.0, 0.0, -200.0, 0.0, true, true, 75.0, 40.0);
        a.gear_cmd = 1.0;
        a.flap_sel = 1;
        for e in &mut a.eng {
            e.n = 0.9;
        }
        let mut p = create_wingman(&mut a, "HORNET", "HORNET");
        let st0 = p.state.as_str();
        let mut min_y = 1e9;
        let mut t = 0.0;
        while t < 60.0 {
            step(&mut p, &mut a, &mut w);
            min_y = min(min_y, a.pos.y);
            if a.dead.is_some() {
                break;
            }
            t += DT;
        }
        ck.check(
            "wingman HORNET: low and dirty off the bow -> climbs, cleans up",
            st0 == "climb" && a.dead.is_none() && a.gear_cmd == 0.0 && a.pos.y > 150.0,
            format!("{st0} -> {}, y {:.0}, gear {}, min {min_y:.0} m", p.state.as_str(), a.pos.y, a.gear_cmd),
        );
    }
    {
        let c = DeckPos { x: 0.0, z: 0.0, yaw: 0.0, deck: 8.0 };
        let ridge = |x: f64, z: f64| if x.abs() < 120.0 && z > 180.0 && z < 500.0 { 100.0 } else { -14.0 };
        let y = recovery_course(c, &ridge, None);
        ck.check(
            "recovery: blocked final chooses a clear water course",
            y.is_some_and(|y| y.is_finite() && y.abs() > 0.2),
            format!("{y:?}"),
        );
        ck.check(
            "recovery: clear final keeps the current course",
            recovery_course(c, &sea, None).is_none(),
            "no turn".into(),
        );
        let never = |_: f64, _: f64| false;
        ck.check(
            "recovery: refuses a course the ship cannot navigate",
            recovery_course(c, &ridge, Some(&never)).is_none(),
            "no turn".into(),
        );
    }
    {
        // the whole 2560 zone: open-water spots with islands round them
        let net = RefCell::new(Net::new());
        let island_h = |x: f64, z: f64| net.borrow_mut().island_h(x, z);
        let mut spots = Vec::new();
        let mut x = -2400.0;
        while x <= 2400.0 {
            let mut z = -2400.0;
            while z <= 2400.0 {
                let mut wet = true;
                let mut a = 0.0;
                while a < 6.28 && wet {
                    for r in [0.0, 70.0, 140.0] {
                        if island_h(x + cos(a) * r, z + sin(a) * r) > -1.5 {
                            wet = false;
                        }
                    }
                    a += 0.5;
                }
                let mut near = 0;
                let mut a = 0.0;
                while a < 6.28 {
                    for r in [250.0, 400.0, 550.0] {
                        if island_h(x + cos(a) * r, z + sin(a) * r) > 8.0 {
                            near += 1;
                        }
                    }
                    a += 0.3;
                }
                if wet && near >= 3 {
                    spots.push((x, z));
                }
                z += 175.0;
            }
            x += 150.0;
        }
        let (mut runs, mut crashes, mut traps, mut min_clr) = (0usize, 0usize, 0usize, 1e9f64);
        let mut bad = Vec::new();
        for (candidate, &(x, z)) in spots.iter().enumerate() {
            if runs >= 10 {
                break;
            }
            let i = runs;
            let kind = if i % 3 == 2 { "TOMCAT" } else { "HORNET" };
            // a clear constant-speed lane for the whole 900 s (the fixture has no ship navigator)
            let yaw = (0..24)
                .map(|k| {
                    (candidate as f64 * 2.1 + k as f64 * std::f64::consts::PI / 12.0) % (2.0 * std::f64::consts::PI)
                })
                .find(|&yaw| {
                    let mut d = 0.0;
                    while d <= 4500.0 {
                        for (dx, dz) in [(0.0, 0.0), (50.0, 0.0), (-50.0, 0.0), (0.0, 50.0), (0.0, -50.0)] {
                            if island_h(x - sin(yaw) * d + dx, z - cos(yaw) * d + dz) > -5.0 {
                                return false;
                            }
                        }
                        d += 40.0;
                    }
                    true
                });
            let Some(yaw) = yaw else { continue };
            let mut w = World { c: Boat { x, z, yaw, speed: 5.0 }, terr: &island_h };
            let mut a = jet(kind);
            let fi = i as f64;
            a.reset(x + 500.0 * cos(fi), 0.0, z + 500.0 * sin(fi), fi * 0.7, true, true, 80.0, 260.0);
            for e in &mut a.eng {
                e.n = 0.85;
            }
            a.gear_cmd = 0.0;
            a.flap_sel = 0;
            let mut p = create_wingman(&mut a, kind, kind);
            let (mut t, mut recalled) = (0.0, false);
            while t < 900.0 {
                if !recalled && t > 20.0 {
                    recall(&mut p, &mut a);
                    recalled = true;
                }
                step(&mut p, &mut a, &mut w);
                if !a.on_ground && p.state.as_str() != "trapped" {
                    let h = a.pos.y - w.ground_y(a.pos.x, a.pos.z);
                    if w.terrain(a.pos.x, a.pos.z) > 0.5 {
                        min_clr = min(min_clr, h);
                    }
                }
                if a.dead.is_some() || p.recovered {
                    break;
                }
                t += DT;
            }
            runs += 1;
            if a.dead.is_some() {
                crashes += 1;
                bad.push(format!("{kind} @{x},{z} yaw {yaw:.1}: {:?} at {:?}", a.dead, a.pos));
            }
            if p.recovered {
                traps += 1;
            }
        }
        ck.check(
            "wingman over the islands: no crash into the ground",
            runs == 10 && crashes == 0,
            format!("{runs} recoveries, {crashes} crashed {}", bad.join(" | ")),
        );
        ck.check("wingman over the islands: traps aboard", traps + 1 >= runs, format!("{traps}/{runs} trapped"));
        ck.check(
            "wingman over the islands: clears the islands it overflies (> 25 m)",
            min_clr > 25.0,
            format!("{min_clr:.0} m"),
        );
    }
    println!("\n{}/{} pass", ck.n as usize - ck.fails.len(), ck.n);
    assert!(ck.fails.is_empty(), "failed: {:?}", ck.fails);
}
