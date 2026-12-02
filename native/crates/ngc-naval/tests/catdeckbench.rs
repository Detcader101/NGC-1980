//! tools/catdeckbench.mjs ported unchanged: the catapult shot on the live ALBATROSS deck (buildAlbatross's localDeck
//! with the parked aircraft and lifts, heaving, pitching and rolling in a seaway, steaming at 6 m/s and turning) for the
//! F-14A TOMCAT and the F/A-18A HORNET (ngc-air's ports), stepped the way the game steps it (the ship first, then the
//! jet), frames of 1/60, 1/30 and 0.1 s. Every check as the JS states it.
//! `cargo test -p ngc-naval --release --test catdeckbench -- --nocapture`

use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Ctl, Env};
use ngc_air::jet::create_jet_sim;
use ngc_air::tomcat::create_tomcat_sim;
use ngc_core::jsmath::{self as m, cos, max, min, sin};
use ngc_naval::seamotion::{ALBATROSS, ShipMotion, make_sea, ship_point_vy, ship_point_y};
use ngc_naval::ships::ShipParts;
use std::cell::{Cell, RefCell};

const G: f64 = 9.0;
fn deg(r: f64) -> f64 {
    r * 180.0 / std::f64::consts::PI
}

#[derive(Clone, Copy, Default)]
struct U {
    px: f64,
    pz: f64,
    vx: f64,
    vz: f64,
    yaw: f64,
    w: f64,
    sp: f64,
    t: f64,
    heave: f64,
    pitch: f64,
    roll: f64,
    v_heave: f64,
    v_pitch: f64,
    v_roll: f64,
}
/// The bench's `makeShip(ss, seed, turn)`: the ship, its motion, and war.js's env round the deck.
struct Ship {
    u: Cell<U>,
    mo: RefCell<ShipMotion>,
    sea: ngc_naval::seamotion::Sea,
    parts: ShipParts,
    turn: f64,
}
impl Ship {
    fn new(ss: f64, seed: f64, turn: f64) -> Ship {
        let sea = make_sea(ss, -1.2, 11.0 + seed, 14, true);
        let mo = ShipMotion::new(ALBATROSS, &sea, 31.0 + seed * 7.0);
        let s = Ship {
            u: Cell::new(U { yaw: 0.7, sp: 6.0, ..U::default() }),
            mo: RefCell::new(mo),
            sea,
            parts: ShipParts::albatross(false),
            turn,
        };
        let mut t = 0.0;
        while t < 30.0 {
            let u = s.u.get();
            s.mo.borrow_mut().step(&s.sea, 0.05, u.sp, u.yaw, 0.0, None); // a sea already running
            t += 0.05;
        }
        let mut t = 0.0;
        while t < 12.0 {
            s.sail(0.05); // and the ship settled into her turn
            t += 0.05;
        }
        s
    }
    /// war.js sailShip, a steady turn at the war's turn rate when asked (the heel)
    fn sail(&self, dt: f64) {
        let mut u = self.u.get();
        u.t += dt;
        let acc = 0.015;
        let w_t = self.turn * 0.09;
        u.w += max(-acc * dt, min(acc * dt, w_t - u.w));
        u.vx = -sin(u.yaw) * u.sp;
        u.vz = -cos(u.yaw) * u.sp;
        u.px += u.vx * dt;
        u.pz += u.vz * dt;
        u.yaw += u.w * dt;
        let mut mo = self.mo.borrow_mut();
        mo.step(&self.sea, dt, u.sp, u.yaw, u.w, None);
        (u.heave, u.pitch, u.roll, u.v_heave, u.v_pitch, u.v_roll) =
            (mo.heave, mo.pitch, mo.roll, mo.v_heave, mo.v_pitch, mo.v_roll);
        self.u.set(u);
    }
    fn to_local(&self, x: f64, z: f64) -> [f64; 2] {
        let u = self.u.get();
        let (dx, dz, c, s) = (x - u.px, z - u.pz, cos(u.yaw), sin(u.yaw));
        [dx * c - dz * s, dx * s + dz * c]
    }
    fn deck_y(&self, x: f64, z: f64) -> f64 {
        let [lx, lz] = self.to_local(x, z);
        let h = self.parts.local_deck(lx, lz);
        if h < -1e8 {
            return -1e9;
        }
        let u = self.u.get();
        ship_point_y(0.0, u.heave, u.pitch, u.roll, lx, h, lz)
    }
    fn on(&self, x: f64, z: f64) -> bool {
        let [lx, lz] = self.to_local(x, z);
        lx.abs() < self.parts.half_w.unwrap_or(14.0) && lz.abs() < 64.0
    }
}
/// Run `f` with the bench's env (main.js waterAt / jetGroundY, war.js deckY / deckAt / surfVel).
/// (`!(deckY > -1e8)`: a NaN deck counts as water, as the JS has it)
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn in_env<R>(s: &Ship, f: impl FnOnce(&Env) -> R) -> R {
    let gy = |x: f64, z: f64| max(0.0, s.deck_y(x, z));
    let water = |x: f64, z: f64| !(s.deck_y(x, z) > -1e8);
    let sv = |x: f64, z: f64| {
        if !s.on(x, z) {
            return None;
        }
        let u = s.u.get();
        let [lx, lz] = s.to_local(x, z);
        let h = max(0.0, s.parts.local_deck(lx, lz));
        Some(SurfVel {
            vx: u.vx,
            vz: u.vz,
            w: u.w,
            cx: u.px,
            cz: u.pz,
            vy: ship_point_vy(u.v_heave, u.pitch, u.roll, u.v_pitch, u.v_roll, lx, h, lz),
        })
    };
    let deck_at = |x: f64, z: f64| {
        let [lx, lz] = s.to_local(x, z);
        let u = s.u.get();
        ship_point_y(0.0, u.heave, u.pitch, u.roll, lx, 8.0, lz)
    };
    let carrier = || {
        let u = s.u.get();
        Some(Carrier {
            x: u.px,
            z: u.pz,
            yaw: u.yaw,
            deck: 8.0,
            deck_at: Some(&deck_at),
            att: Some((u.pitch, u.roll)),
            land_ang: None,
        })
    };
    f(&Env { ground_y: &gy, water: Some(&water), surf_vel: Some(&sv), carrier: Some(&carrier), mods: None })
}

#[derive(Default)]
struct Run {
    bad: Vec<String>,
    nz: f64,
    min_agl: f64,
    end: Option<(f64, f64, f64)>,
    max_roll: f64,
    launched: bool,
}
fn shot(kind: &str, ss: f64, seed: f64, turn: f64, dt: f64) -> Run {
    let s = Ship::new(ss, seed, turn);
    let mut a: Airframe = if kind == "tomcat" { create_tomcat_sim(G, None, None) } else { create_jet_sim(G) };
    a.reset(0.0, 0.0, 0.0, s.u.get().yaw, true, false, 0.0, 0.0);
    let thr = if kind == "tomcat" { 0.86 } else { 0.8 };
    let ctl = Ctl { pitch: 0.0, roll: 0.0, yaw: 0.0, throttle: vec![thr, thr], brake_l: 0.0, brake_r: 0.0 };
    let mut r = Run { min_agl: 99.0, ..Run::default() };
    let mut t_end: Option<f64> = None;
    in_env(&s, |env| {
        a.attach_cat(env);
        let mut t = 0.0;
        while t < 40.0 {
            s.sail(dt);
            let ev: Vec<(&str, Option<f64>)> = a.step(dt, &ctl, env).iter().map(|e| (e.e, e.val)).collect();
            for (e, v) in ev {
                if ["overstress", "breakup", "crash", "crashed", "ditch", "gearcollapse"].contains(&e)
                    || a.dead.is_some()
                {
                    r.bad.push(format!(
                        "{e}{}",
                        if e == "overstress" || e == "breakup" {
                            v.map_or(String::new(), |g| format!(" {g:.0} g"))
                        } else {
                            String::new()
                        }
                    ));
                }
                if e == "catend" {
                    t_end = Some(t);
                }
            }
            if a.dead.is_some() && r.bad.is_empty() {
                r.bad.push(format!("dead: {:?}", a.dead));
            }
            if a.dead.is_some() {
                break;
            }
            if let Some(te) = t_end {
                r.nz = m::max(r.nz, a.nz);
                r.min_agl = m::min(r.min_agl, a.pos.y);
                r.max_roll = m::max(r.max_roll, a.attitude().1.abs());
                if t - te >= 6.0 {
                    r.end = Some((a.pos.y, a.vel.y, a.eas));
                    break;
                }
            }
            t += dt;
        }
    });
    r.launched = t_end.is_some();
    r
}

#[test]
fn catdeckbench() {
    let (mut pass, mut fail) = (0, 0);
    for kind in ["tomcat", "hornet"] {
        println!(
            "--- {} off the bow cat (x -2.5), sea states 3 / 5 / 6, straight and turning, frames 1/60, 1/30, 0.1 s ---",
            if kind == "tomcat" { "F-14A TOMCAT" } else { "F/A-18A HORNET" }
        );
        for dt in [1.0 / 60.0, 1.0 / 30.0, 0.1] {
            for ss in [3.0, 5.0, 6.0] {
                let mut runs = Vec::new();
                for seed in [1.0, 2.0] {
                    for turn in [0.0, 1.0, -1.0] {
                        runs.push(shot(kind, ss, seed, turn, dt));
                    }
                }
                let bad: Vec<&Run> = runs
                    .iter()
                    .filter(|r| !r.launched || !r.bad.is_empty() || r.end.is_none_or(|e| e.0 < 25.0 || e.1 < 0.0))
                    .collect();
                let nz = runs.iter().map(|r| r.nz).fold(f64::NEG_INFINITY, m::max);
                let sink = runs.iter().map(|r| r.min_agl).fold(f64::INFINITY, m::min);
                let roll = runs.iter().map(|r| r.max_roll).fold(f64::NEG_INFINITY, m::max);
                let ok = bad.is_empty() && nz < 7.5;
                if ok {
                    pass += 1
                } else {
                    fail += 1
                }
                let bads = bad
                    .iter()
                    .map(|r| {
                        if r.bad.is_empty() {
                            if r.launched {
                                format!("y {:.0}", r.end.map_or(f64::NAN, |e| e.0))
                            } else {
                                "no shot".into()
                            }
                        } else {
                            r.bad.join(",")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                println!(
                    "{}  {:<46} {}/{} away{}, nz max {nz:.1} g, lowest {sink:.1} m above the sea, bank <= {:.1} deg   (want no overstress / crash, < 7.5 g, climbing past 25 m)",
                    if ok { "PASS" } else { "FAIL" },
                    format!(
                        "{kind} dt {} SS{ss}: the shot and the climb-out",
                        if dt < 0.02 {
                            "1/60"
                        } else if dt < 0.05 {
                            "1/30"
                        } else {
                            "0.1 "
                        }
                    ),
                    runs.len() - bad.len(),
                    runs.len(),
                    if bad.is_empty() { String::new() } else { format!(" [{bads}]") },
                    deg(roll)
                );
            }
        }
    }
    println!("\n{pass} passed, {fail} failed");
    assert_eq!(fail, 0);
}
