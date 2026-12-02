//! tools/jetbench.mjs ported unchanged: the HORNET (jetfm.js on the parametric airframe) against published F/A-18C
//! figures: control signs, hands-off trim and stability, the envelope (AoA limiter, roll rate, g limit, top speeds,
//! sustained turn, approach and stall speeds), ground handling, the catapult and an arrested landing on a moving deck.
//! `cargo test -p ngc-air --test jetbench -- --nocapture`

use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Cfg, Ctl, DECKOPS, Env, KT, Stores};
use ngc_air::jet::{self, create_jet_sim, hornet_coeffs};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::cell::Cell;
use std::f64::consts::PI;

const G: f64 = 9.0;
const DT: f64 = 1.0 / 60.0;
fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}
fn cl1(v: f64) -> f64 {
    m::max(-1.0, m::min(1.0, v))
}

struct Bench {
    pass: usize,
    fail: Vec<String>,
}
impl Bench {
    fn new() -> Self {
        Bench { pass: 0, fail: vec![] }
    }
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        println!(
            "{}  {:<46} {}{}",
            if ok { "PASS" } else { "FAIL" },
            name,
            got,
            if want.is_empty() { String::new() } else { format!("   (want {want})") }
        );
        if ok { self.pass += 1 } else { self.fail.push(name.to_string()) }
    }
    fn done(self) {
        println!("\n{} passed, {} failed", self.pass, self.fail.len());
        assert!(self.fail.is_empty(), "failed: {:?}", self.fail);
    }
}

/// jetbench `sea` / `land`
fn sea() -> Env<'static> {
    Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| true), surf_vel: None, carrier: None, mods: None }
}
fn land() -> Env<'static> {
    Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| false), surf_vel: None, carrier: None, mods: None }
}

/// jetbench `carrierWorld(c)`: a 120 x 28 deck at height 8 over water, moving
#[derive(Clone, Copy)]
struct Ship {
    x: f64,
    z: f64,
    yaw: f64,
    speed: f64,
    w: f64,
}
struct World {
    c: Cell<Ship>,
}
impl World {
    fn new(c: Ship) -> Self {
        World { c: Cell::new(c) }
    }
    fn loc(&self, x: f64, z: f64) -> [f64; 2] {
        let c = self.c.get();
        let (dx, dz, co, si) = (x - c.x, z - c.z, m::cos(c.yaw), m::sin(c.yaw));
        [dx * co - dz * si, dx * si + dz * co]
    }
    fn on_deck(&self, x: f64, z: f64) -> bool {
        let [lx, lz] = self.loc(x, z);
        let mut hw = 14.0 * 0.97;
        if lz < -44.0 {
            hw *= m::max(0.0, (lz + 66.0) / 22.0);
        }
        lx.abs() < hw && lz > -66.0 && lz < 60.0
    }
    fn tick(&self, dt: f64) {
        let mut c = self.c.get();
        c.x += -m::sin(c.yaw) * c.speed * dt;
        c.z += -m::cos(c.yaw) * c.speed * dt;
        c.yaw += c.w * dt;
        self.c.set(c);
    }
}
/// Run `f` with the env of world `w`.
fn in_world<R>(w: &World, f: impl FnOnce(&Env) -> R) -> R {
    let gy = |x: f64, z: f64| if w.on_deck(x, z) { 8.0 } else { 0.0 };
    let water = |x: f64, z: f64| !w.on_deck(x, z);
    let sv = |x: f64, z: f64| {
        let c = w.c.get();
        if w.on_deck(x, z) {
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
    let carrier = || {
        let c = w.c.get();
        Some(Carrier { x: c.x, z: c.z, yaw: c.yaw, deck: 8.0, deck_at: None, att: None, land_ang: None })
    };
    f(&Env { ground_y: &gy, water: Some(&water), surf_vel: Some(&sv), carrier: Some(&carrier), mods: None })
}

#[derive(Clone, Copy, Default)]
struct C {
    pitch: f64,
    roll: f64,
    yaw: f64,
    thr: Option<f64>,
    brake_l: f64,
    brake_r: f64,
}
/// jetbench `ctl(o)`
fn ctl(o: C) -> Ctl {
    let t = o.thr.unwrap_or(0.6);
    Ctl { pitch: o.pitch, roll: o.roll, yaw: o.yaw, throttle: vec![t, t], brake_l: o.brake_l, brake_r: o.brake_r }
}
/// jetbench `air(eas, alt, o)`: a jet in level flight at `eas` m/s equivalent airspeed
fn air(eas: f64, alt: f64, clean: bool) -> Airframe {
    let mut a = create_jet_sim(G);
    a.reset(0.0, 0.0, 0.0, 0.0, true, true, 0.0, alt);
    let rho = 4.9 * m::exp(-a.pos.y / 6000.0);
    let tas = eas * (1.225 / rho).sqrt();
    a.vel = Vector3::new(0.0, 0.0, -tas);
    for e in &mut a.eng {
        e.n = 0.9;
    }
    a.fuel = 1800.0;
    if clean {
        set_bombs(&mut a, false);
    }
    a
}
fn set_bombs(a: &mut Airframe, on: bool) {
    if let Stores::Hornet { bomb, .. } = &mut a.stores {
        bomb.iter_mut().for_each(|b| *b = on);
    }
}
fn set_aam(a: &mut Airframe, on: bool) {
    if let Stores::Hornet { aam, .. } = &mut a.stores {
        aam.iter_mut().for_each(|b| *b = on);
    }
}
/// jetbench `fly(A, secs, c, env, each)`; `tick` moves the world after each step
fn fly(
    a: &mut Airframe,
    secs: f64,
    mut c: impl FnMut(&Airframe, f64) -> Ctl,
    env: &Env,
    tick: &dyn Fn(f64),
    mut each: impl FnMut(&Airframe, f64, &[ngc_air::airframe::Event]),
) {
    let mut t = 0.0;
    while t < secs {
        let k = c(a, t);
        let ev = a.step(DT, &k, env).to_vec();
        tick(DT);
        each(a, t, &ev);
        if a.dead.is_some() {
            return;
        }
        t += DT;
    }
}
fn no_tick(_: f64) {}
fn none(_: &Airframe, _: f64, _: &[ngc_air::airframe::Event]) {}
/// jetbench `holdSpeed(target)`: a PI throttle for trims
fn hold_speed(target: f64) -> impl FnMut(&Airframe, Ctl) -> Ctl {
    let mut i = 0.6;
    move |a, mut c| {
        i += (target - a.eas) * 0.02 * DT;
        i = m::max(0.0, m::min(1.0, i));
        let t = m::max(0.0, m::min(1.0, i + (target - a.eas) * 0.03));
        c.throttle = vec![t, t];
        c
    }
}

#[test]
fn control_signs_and_trim() {
    let mut b = Bench::new();
    let mut a = air(155.0, 300.0, false);
    let h0 = a.heading();
    fly(&mut a, 0.8, |_, _| ctl(C { roll: 1.0, ..C::default() }), &sea(), &no_tick, none);
    b.check("stick right rolls right", a.attitude().1 > 0.9, format!("roll {:.0}°", deg(a.attitude().1)), "");
    let mut a = air(155.0, 300.0, false);
    fly(&mut a, 1.0, |_, _| ctl(C { pitch: 0.5, ..C::default() }), &sea(), &no_tick, none);
    b.check(
        "stick aft pitches up / pulls g",
        a.attitude().0 > 0.15 && a.nz > 2.0,
        format!("pitch {:.0}° nz {:.1}", deg(a.attitude().0), a.nz),
        "",
    );
    let mut a = air(155.0, 300.0, false);
    fly(&mut a, 1.0, |_, _| ctl(C { pitch: -0.5, ..C::default() }), &sea(), &no_tick, none);
    b.check("stick forward pitches down", a.attitude().0 < -0.1, format!("pitch {:.0}°", deg(a.attitude().0)), "");
    let mut a = air(155.0, 300.0, false);
    fly(&mut a, 2.0, |_, _| ctl(C { yaw: 1.0, ..C::default() }), &sea(), &no_tick, none);
    b.check(
        "right pedal yaws nose right",
        a.heading() - h0 > 0.02 && a.beta < -0.02,
        format!("dHdg {:.1}° beta {:.1}°", deg(a.heading() - h0), deg(a.beta)),
        "",
    );

    let mut a = air(155.0, 300.0, false);
    let y0 = a.pos.y;
    let mut hs = hold_speed(155.0);
    fly(&mut a, 20.0, |a, _| hs(a, ctl(C::default())), &sea(), &no_tick, none);
    b.check(
        "level 300 kt hands-off holds altitude",
        (a.pos.y - y0).abs() < 25.0 && a.attitude().1.abs() < 0.05,
        format!(
            "dAlt {:.1} m, roll {:.1}°, alpha {:.1}°, thr {:.0}%",
            a.pos.y - y0,
            deg(a.attitude().1),
            deg(a.alpha),
            a.eng[0].n * 100.0
        ),
        "",
    );
    let mut bb = air(155.0, 300.0, false);
    bb.w = Vector3::new(0.5, 0.3, 0.2);
    let mut hs = hold_speed(155.0);
    fly(&mut bb, 6.0, |a, _| hs(a, ctl(C::default())), &sea(), &no_tick, none);
    let wsum = bb.w.x.abs() + bb.w.y.abs() + bb.w.z.abs();
    b.check("disturbed rates damp out", wsum < 0.03, format!("|w| {wsum:.3}"), "");
    let mut c = air(155.0, 300.0, false);
    fly(&mut c, 0.8, |_, _| ctl(C { roll: 0.6, ..C::default() }), &sea(), &no_tick, none);
    let r60 = c.attitude().1;
    let mut hs = hold_speed(155.0);
    fly(&mut c, 8.0, |a, _| hs(a, ctl(C::default())), &sea(), &no_tick, none);
    b.check(
        "banked hands-off: holds bank (no roll-off)",
        (c.attitude().1 - r60).abs() < 0.2,
        format!("bank {:.0}° -> {:.0}°, beta {:.1}°", deg(r60), deg(c.attitude().1), deg(c.beta)),
        "",
    );
    b.done();
}

#[test]
fn envelope() {
    let mut b = Bench::new();
    let mut a = air(110.0, 600.0, false);
    let (mut min_e, mut max_a) = (999.0f64, 0.0f64);
    fly(
        &mut a,
        25.0,
        |a, _| ctl(C { pitch: cl1((600.0 - a.pos.y) * 0.02 - a.vel.y * 0.08), thr: Some(0.0), ..C::default() }),
        &sea(),
        &no_tick,
        |a, _, _| {
            if a.vel.y.abs() < 2.0 {
                min_e = m::min(min_e, a.eas);
            }
            max_a = m::max(max_a, a.alpha);
        },
    );
    b.check(
        "1 g minimum speed clean (AoA limiter)",
        min_e * KT > 95.0 && min_e * KT < 145.0 && deg(max_a) < 31.0,
        format!("{:.0} KEAS, max AoA {:.0}°", min_e * KT, deg(max_a)),
        "~120-130 kt, AoA ~27°",
    );
    let mut r = air(180.0, 300.0, false);
    let mut pmax = 0.0f64;
    fly(
        &mut r,
        2.0,
        |_, _| ctl(C { roll: 1.0, ..C::default() }),
        &sea(),
        &no_tick,
        |r, _, _| pmax = m::max(pmax, r.w.x),
    );
    b.check(
        "max roll rate at 350 KEAS",
        deg(pmax) > 180.0 && deg(pmax) < 260.0,
        format!("{:.0}°/s", deg(pmax)),
        "~200-230°/s",
    );
    let mut p = air(205.0, 300.0, false);
    let mut nmax = 0.0f64;
    fly(
        &mut p,
        2.5,
        |_, _| ctl(C { pitch: 1.0, thr: Some(1.0), ..C::default() }),
        &sea(),
        &no_tick,
        |p, _, _| nmax = m::max(nmax, p.nz),
    );
    b.check("full aft stick at 400 KEAS: g limited to 7.5", nmax > 7.0 && nmax < 8.2, format!("{nmax:.2} g"), "7.5 g");
    for (thr, lo, hi, label) in [(0.79, 0.85, 1.0, "MIL"), (1.0, 0.97, 1.15, "MAX AB")] {
        let mut t = air(250.0, 200.0, true);
        set_aam(&mut t, false);
        fly(
            &mut t,
            120.0,
            |t, _| ctl(C { thr: Some(thr), pitch: cl1((200.0 - t.pos.y) * 0.02 - t.vel.y * 0.05), ..C::default() }),
            &sea(),
            &no_tick,
            none,
        );
        b.check(
            &format!("top speed {label} low level (clean)"),
            t.mach > lo && t.mach < hi,
            format!("M {:.2}  {:.0} KEAS  TAS {:.0} m/s", t.mach, t.eas * KT, t.tas),
            &format!("M {lo}-{hi}"),
        );
    }
    let mut s = air(180.0, 450.0, false);
    let mut gs = 0.0;
    fly(
        &mut s,
        30.0,
        |s, t| {
            let n = 1.0 + m::min(1.0, t / 3.0) * 5.5;
            let mut c = ctl(C {
                thr: Some(1.0),
                roll: cl1((m::acos(m::min(1.0, 1.0 / n)) - s.attitude().1) * 2.0),
                pitch: 0.0,
                ..C::default()
            });
            c.pitch = cl1((n - s.nz) * 0.3 + 0.5 * (n - 1.0) / 6.5 - s.vel.y * 0.03);
            c
        },
        &sea(),
        &no_tick,
        |s, _, _| gs = s.nz,
    );
    b.check(
        "sustained turn max AB 350 KEAS",
        s.eas * KT > 250.0,
        format!("{gs:.1} g, speed now {:.0} KEAS, alt {:.0} m", s.eas * KT, s.pos.y),
        "real ~6-6.5 g",
    );
    // static trims from the coefficients
    let a = 8.1 * PI / 180.0;
    let ms = 13000.0;
    let c = hornet_coeffs(
        a,
        0.0,
        0.2,
        &Cfg { flap: 1.0, lef: 0.85, gear: 1.0, brake: 0.0, stab: 0.05, rud: 0.0, stores: 2.0 },
    );
    let qs = ms * G * m::cos(3.5 * PI / 180.0) / c.cl / jet::S;
    let eas = (2.0 * qs / 1.225).sqrt();
    b.check(
        "on-speed approach (8.1° AoA, gear+flaps, 13 t)",
        eas * KT > 125.0 && eas * KT < 145.0,
        format!("{:.0} KEAS, TAS {:.1} m/s, L/D {:.1}", eas * KT, eas / 2.0, c.cl / c.cd),
        "~134-140 kt",
    );
    let c2 = hornet_coeffs(
        0.47,
        0.0,
        0.2,
        &Cfg { flap: 0.0, lef: 1.0, gear: 0.0, brake: 0.0, stab: 0.1, rud: 0.0, stores: 6.0 },
    );
    let e2 = (2.0 * 14500.0 * G / c2.cl / jet::S / 1.225).sqrt();
    b.check(
        "1 g stall speed clean at the 27° AoA limit, 14.5 t",
        e2 * KT > 105.0 && e2 * KT < 135.0,
        format!("{:.0} KEAS (CL {:.2})", e2 * KT, c2.cl),
        "~115-130 kt",
    );
    b.done();
}

#[test]
fn ground_catapult_trap() {
    let mut b = Bench::new();
    let mut a = create_jet_sim(G);
    a.reset(0.0, 0.0, 0.0, 0.0, true, false, 0.0, 0.0);
    let land = land();
    let brakes = || ctl(C { thr: Some(0.0), brake_l: 1.0, brake_r: 1.0, ..C::default() });
    fly(&mut a, 2.0, |_, _| brakes(), &land, &no_tick, none);
    let p0 = a.pos;
    fly(&mut a, 6.0, |_, _| brakes(), &land, &no_tick, none);
    b.check(
        "parked: settles on the gear, no creep",
        a.pos.distance_to(p0) < 0.02 && a.vel.length().abs() < 0.02 && a.on_ground,
        format!(
            "creep {:.3} m  h {:.2}  wow {:?}  pitch {:.1}°",
            a.pos.distance_to(p0),
            a.pos.y,
            a.wow,
            deg(a.attitude().0)
        ),
        "",
    );
    let mut turned = 0.0;
    let mut hp = a.heading();
    fly(
        &mut a,
        10.0,
        |a, _| ctl(C { thr: Some(if a.vel.length() < 5.0 { 0.18 } else { 0.0 }), yaw: 0.7, ..C::default() }),
        &land,
        &no_tick,
        |a, _, _| {
            let mut d = a.heading() - hp;
            d = (d + 3.0 * PI) % (2.0 * PI) - PI;
            turned += d;
            hp = a.heading();
        },
    );
    b.check(
        "taxi with nose wheel steering turns right",
        turned > 0.5 && a.on_ground,
        format!("turned {:.0}°  speed {:.1} m/s", deg(turned), a.vel.length()),
        "",
    );
    fly(&mut a, 6.0, |_, _| brakes(), &land, &no_tick, none);
    b.check(
        "wheel brakes stop it",
        a.vel.length() < 0.2 && a.dead.is_none(),
        format!("speed {:.2} dead {:?}", a.vel.length(), a.dead),
        "",
    );

    // catapult from a carrier steaming at 6 m/s
    let w = World::new(Ship { x: 0.0, z: 0.0, yaw: 0.0, speed: 6.0, w: 0.0 });
    let mut c = create_jet_sim(G);
    c.reset(0.0, 8.0, 0.0, 0.0, true, false, 0.0, 0.0);
    let (mut shot, mut end, mut min_y) = (0.0, None::<(f64, f64, f64)>, 1e9f64);
    in_world(&w, |env| {
        c.attach_cat(env);
        fly(
            &mut c,
            14.0,
            |_, t| ctl(C { thr: Some(if t < 0.5 { 0.3 } else { 0.8 }), pitch: 0.0, ..C::default() }),
            env,
            &|dt| w.tick(dt),
            |c, t, ev| {
                for e in ev {
                    if e.e == "catshot" {
                        shot = t;
                    }
                    if e.e == "catend" {
                        end = Some((t, e.val.unwrap(), c.eas));
                    }
                }
                if end.is_some() {
                    min_y = m::min(min_y, c.pos.y);
                }
            },
        );
    });
    b.check("cat shot after run-up to MIL", shot > 2.0 && shot < 6.0, format!("fired at {shot:.1} s"), "");
    b.check(
        "end of stroke speed",
        end.is_some_and(|e| e.2 * KT > 145.0),
        end.map_or("no shot".into(), |e| {
            format!("{:.1} m/s over deck, {:.0} KEAS, stroke {:.2} s", e.1, e.2 * KT, e.0 - shot)
        }),
        "",
    );
    b.check(
        "flies away (no settle into the sea)",
        c.dead.is_none() && min_y > 4.0 && c.vel.y > 0.0,
        format!("dead {:?}  min height {min_y:.1}  vs {:.1} m/s  alt {:.0}", c.dead, c.vel.y, c.pos.y),
        "",
    );

    // arrested landing: 450 m behind a carrier steaming at 6 m/s, 3.5° glideslope, on-speed, hook down
    let w2 = World::new(Ship { x: 0.0, z: 0.0, yaw: 0.0, speed: 6.0, w: 0.0 });
    let mut l = create_jet_sim(G);
    l.reset(0.0, 0.0, 0.0, 0.0, true, true, 0.0, 0.0);
    l.gear = 1.0;
    l.gear_cmd = 1.0;
    l.flap_sel = 2;
    l.surf.flap = 1.0;
    l.hook = 1.0;
    l.hook_cmd = 1.0;
    l.fuel = 1000.0;
    set_bombs(&mut l, false);
    let aim_z = 41.0 - jet::HOOK_TIP[2];
    let gs = 3.5 * PI / 180.0;
    let dist = 450.0;
    l.pos = Vector3::new(DECKOPS.land_x, 8.0 + 2.3 + m::tan(gs) * dist, aim_z + dist);
    l.vel = Vector3::new(0.0, -m::tan(gs) * 27.5, -33.5);
    for e in &mut l.eng {
        e.n = 0.86;
    }
    let (mut trap, mut td) = (None::<(usize, f64)>, None::<(f64, f64)>);
    let mut thr_i = 0.62;
    let cas_stick = |a: &Airframe, n: f64| {
        let c = m::cos(a.attitude().0);
        cl1(if n >= c { (n - c) / (3.5 - c) } else { (n - c) / (c + 1.0) })
    };
    let trapped = Cell::new(false);
    in_world(&w2, |env| {
        fly(
            &mut l,
            40.0,
            |l, _| {
                if trapped.get() {
                    let held0 = l.wire.is_some_and(|w| w.held == 0.0);
                    let wb = if l.wire.is_some() { 0.0 } else { 1.0 };
                    return ctl(C {
                        thr: Some(if held0 { 0.8 } else { 0.0 }),
                        brake_l: wb,
                        brake_r: wb,
                        ..C::default()
                    });
                }
                if l.on_ground {
                    return ctl(C { thr: Some(0.8), ..C::default() });
                }
                let [lx, lz] = w2.loc(l.pos.x, l.pos.z);
                let r = lz - aim_z;
                let y_des = 8.0 + 2.3 + m::tan(gs) * m::max(0.0, r);
                let vy_des = -m::tan(gs) * 27.5 + 0.25 * (y_des - l.pos.y);
                let aerr = l.alpha - 0.1414;
                thr_i = m::max(0.0, m::min(0.79, thr_i + aerr * 0.8 * DT));
                ctl(C {
                    thr: Some(m::max(0.0, m::min(1.0, thr_i + aerr * 3.0))),
                    pitch: cas_stick(l, 1.0 + 0.12 * (vy_des - l.vel.y)),
                    roll: cl1((-(lx - DECKOPS.land_x) * 0.01 - l.vel.x * 0.04 - l.attitude().1) * 1.5),
                    ..C::default()
                })
            },
            env,
            &|dt| w2.tick(dt),
            |l, t, ev| {
                for e in ev {
                    if e.e == "trap" {
                        trap = Some((e.wire.unwrap(), e.val.unwrap()));
                        trapped.set(true);
                    }
                    if e.e == "touchdown" && td.is_none() {
                        td = Some((l.vel.y, l.eas));
                        let _ = t;
                    }
                }
            },
        );
    });
    let [_, lz_end] = w2.loc(l.pos.x, l.pos.z);
    b.check(
        "touchdown sink rate (half-speed world: ~1-3 m/s)",
        td.is_some_and(|t| t.0 > -6.0 && t.0 < -0.5),
        td.map_or("none".into(), |t| format!("{:.1} m/s at {:.0} KEAS", t.0, t.1 * KT)),
        "",
    );
    b.check(
        "hook catches a wire",
        trap.is_some(),
        trap.map_or(format!("no trap, dead={:?}", l.dead), |t| format!("wire {} at {:.1} m/s over the deck", t.0, t.1)),
        "",
    );
    b.check(
        "stops on the deck, wire released at idle",
        l.dead.is_none() && trap.is_some() && lz_end > -40.0 && l.on_ground && l.wire.is_none(),
        format!("stopped at deck z {lz_end:.1} (runout {:.0} m)", 41.0 - 7.0 - lz_end),
        "",
    );
    b.done();
}
