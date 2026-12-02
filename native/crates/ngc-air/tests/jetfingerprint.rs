//! tools/jetfingerprint.mjs ported: the twelve HORNET scenarios flown free from their start, every state float hashed
//! after every frame exactly as the JS hashes them (SHA-256 of the little-endian f64s), compared with
//! tools/jetfingerprint.ref.
//!
//! The ref is the JS's own bits. The port reproduces them only where no transcendental function (sin, cos, atan2,
//! asin, exp, pow, tanh) rounds differently in libm than in V8 anywhere along a free run of thousands of steps, so a
//! scenario hash is a strict, all-or-nothing test. The parity standard (NATIVE.md) is one step from each recorded
//! state at 1e-9 (tests/jet_golden.rs). This test reports which scenarios are bit-identical over the whole free run,
//! asserts that every scenario stays finite and that the fixed set measured on 2026-11-10 stays bit-identical.
//! `cargo test -p ngc-air --test jetfingerprint -- --nocapture`

use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Ctl, DECKOPS, Env, Mods, Stores};
use ngc_air::jet::{self, create_jet_sim};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_golden::sha256_hex;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::f64::consts::PI;

const G: f64 = 9.0;
const DT: f64 = 1.0 / 60.0;

#[derive(Default)]
struct Fp {
    all: Vec<u8>,
    parts: BTreeMap<String, Vec<u8>>,
    order: Vec<String>,
    frames: usize,
}
impl Fp {
    fn absorb(&mut self, name: &str, a: &Airframe) {
        let mut f: Vec<f64> = Vec::with_capacity(64);
        for v in [a.pos, a.vel, a.w] {
            f.extend([v.x, v.y, v.z]);
        }
        f.extend([a.q.x, a.q.y, a.q.z, a.q.w]);
        f.extend([a.surf.stab, a.surf.ail, a.surf.rud, a.surf.flap, a.surf.lef, a.surf.brake]);
        for e in &a.eng {
            f.extend([e.n, e.ab, e.egt, e.thrust, e.ff, e.nozzle, if e.run { 1.0 } else { 0.0 }]);
        }
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        f.extend([
            a.fuel,
            a.gear,
            a.hook,
            a.nz,
            a.alpha,
            a.beta,
            a.wow[0],
            a.wow[1],
            a.wow[2],
            b(a.wire.is_some()),
            b(a.dead.is_some()),
            b(a.on_ground),
        ]);
        let bytes: Vec<u8> = f.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.all.extend(&bytes);
        if !self.parts.contains_key(name) {
            self.order.push(name.to_string());
        }
        self.parts.entry(name.to_string()).or_default().extend(&bytes);
        self.frames += 1;
    }
}

fn flat(g: f64, wet: bool) -> Env<'static> {
    let gy: &'static dyn Fn(f64, f64) -> f64 = if g == 0.0 { &|_, _| 0.0 } else { unreachable!() };
    Env {
        ground_y: gy,
        water: Some(if wet { &|_, _| true } else { &|_, _| false }),
        surf_vel: None,
        carrier: None,
        mods: None,
    }
}
fn ctl(pitch: f64, roll: f64, yaw: f64, thr: f64, bl: f64, br: f64) -> Ctl {
    Ctl { pitch, roll, yaw, throttle: vec![thr, thr], brake_l: bl, brake_r: br }
}
fn c0(thr: f64) -> Ctl {
    ctl(0.0, 0.0, 0.0, thr, 0.0, 0.0)
}
fn air(eas: f64, alt: f64) -> Airframe {
    let mut a = create_jet_sim(G);
    a.reset(0.0, 0.0, 0.0, 0.0, true, true, 0.0, alt);
    let rho = 4.9 * m::exp(-a.pos.y / 6000.0);
    a.vel = Vector3::new(0.0, 0.0, -eas * (1.225 / rho).sqrt());
    for e in &mut a.eng {
        e.n = 0.9;
    }
    a.fuel = 1800.0;
    a
}
fn no_bombs(a: &mut Airframe) {
    if let Stores::Hornet { bomb, .. } = &mut a.stores {
        bomb.iter_mut().for_each(|x| *x = false);
    }
}
fn fly(
    fp: &mut Fp,
    name: &str,
    a: &mut Airframe,
    secs: f64,
    mut c: impl FnMut(&Airframe, f64) -> Ctl,
    env: &Env,
    tick: &dyn Fn(f64),
) {
    let mut t = 0.0;
    while t < secs {
        let k = c(a, t);
        a.step(DT, &k, env);
        tick(DT);
        fp.absorb(name, a);
        if a.dead.is_some() {
            return;
        }
        t += DT;
    }
}
fn nt(_: f64) {}

#[derive(Clone, Copy)]
struct Ship {
    x: f64,
    z: f64,
    yaw: f64,
    speed: f64,
    w: f64,
}
struct World(Cell<Ship>);
impl World {
    fn loc(&self, x: f64, z: f64) -> [f64; 2] {
        let c = self.0.get();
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
        let mut c = self.0.get();
        c.x += -m::sin(c.yaw) * c.speed * dt;
        c.z += -m::cos(c.yaw) * c.speed * dt;
        c.yaw += c.w * dt;
        self.0.set(c);
    }
}
fn in_world<R>(w: &World, f: impl FnOnce(&Env) -> R) -> R {
    let gy = |x: f64, z: f64| if w.on_deck(x, z) { 8.0 } else { 0.0 };
    let water = |x: f64, z: f64| !w.on_deck(x, z);
    let sv = |x: f64, z: f64| {
        let c = w.0.get();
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
        let c = w.0.get();
        Some(Carrier { x: c.x, z: c.z, yaw: c.yaw, deck: 8.0, deck_at: None, att: None, land_ang: None })
    };
    f(&Env { ground_y: &gy, water: Some(&water), surf_vel: Some(&sv), carrier: Some(&carrier), mods: None })
}

fn run() -> Fp {
    let mut fp = Fp::default();
    let sea = flat(0.0, true);
    let land = flat(0.0, false);
    // 1. CAS
    fly(
        &mut fp,
        "cas",
        &mut air(155.0, 300.0),
        30.0,
        |_, t| {
            ctl(
                m::sin(t * 0.37) * 0.9,
                m::sin(t * 0.7),
                if t > 20.0 { m::sin(t * 2.0) } else { 0.0 },
                0.5 + 0.5 * m::sin(t * 0.2),
                0.0,
                0.0,
            )
        },
        &sea,
        &nt,
    );
    fly(
        &mut fp,
        "limiter",
        &mut air(110.0, 600.0),
        20.0,
        |_, t| ctl(1.0, if t > 12.0 { 0.6 } else { 0.0 }, 0.0, if t < 10.0 { 0.0 } else { 1.0 }, 0.0, 0.0),
        &sea,
        &nt,
    );
    {
        let mut a = air(250.0, 200.0);
        no_bombs(&mut a);
        fly(&mut fp, "ab", &mut a, 40.0, |_, _| ctl(0.02, 0.0, 0.0, 1.0, 0.0, 0.0), &sea, &nt);
    }
    {
        let mut a = air(120.0, 400.0);
        a.gear_cmd = 1.0;
        a.flap_sel = 2;
        a.brake_cmd = 1.0;
        a.hook_cmd = 1.0;
        fly(&mut fp, "config", &mut a, 15.0, |_, t| ctl(0.3 * m::sin(t), 0.0, 0.0, 0.7, 0.0, 0.0), &sea, &nt);
    }
    // 2. DIRECT, damage, restart, flame-out
    {
        let mut a = air(130.0, 800.0);
        a.cas = false;
        fly(
            &mut fp,
            "direct",
            &mut a,
            15.0,
            |_, t| {
                ctl(
                    if t < 4.0 { 1.0 } else { 0.0 },
                    if t > 2.0 && t < 6.0 { 1.0 } else { 0.0 },
                    if t > 3.0 { -1.0 } else { 0.0 },
                    0.9,
                    0.0,
                    0.0,
                )
            },
            &sea,
            &nt,
        );
    }
    {
        let mut a = air(150.0, 500.0);
        let env = Env {
            mods: Some(Mods {
                eng: vec![0.4, 1.0],
                hyd: 0.2,
                fcs_ok: true,
                gear_ok: true,
                hook_ok: true,
                fire: Some(vec![true, false]),
            }),
            ..flat(0.0, true)
        };
        fly(&mut fp, "mods", &mut a, 10.0, |_, _| ctl(0.0, 0.5, 0.0, 1.0, 0.0, 0.0), &env, &nt);
    }
    {
        let mut a = air(150.0, 500.0);
        a.eng[0].run = false;
        fly(&mut fp, "restart", &mut a, 4.0, |_, _| c0(0.6), &sea, &nt);
        a.eng[0].start = 0.01;
        fly(&mut fp, "restart", &mut a, 20.0, |_, _| c0(0.6), &sea, &nt);
        a.fuel = 5.0;
        fly(&mut fp, "restart", &mut a, 10.0, |_, _| c0(1.0), &sea, &nt);
    }
    // 3. ground
    {
        let mut a = create_jet_sim(G);
        a.reset(0.0, 0.0, 0.0, 0.3, true, false, 0.0, 0.0);
        fly(&mut fp, "ground", &mut a, 3.0, |_, _| ctl(0.0, 0.0, 0.0, 0.0, 1.0, 1.0), &land, &nt);
        fly(
            &mut fp,
            "ground",
            &mut a,
            10.0,
            |a, _| ctl(0.0, 0.0, 0.7, if a.vel.length() < 5.0 { 0.2 } else { 0.0 }, 0.0, 0.0),
            &land,
            &nt,
        );
        fly(&mut fp, "ground", &mut a, 5.0, |_, _| ctl(0.0, 0.0, 0.0, 0.0, 1.0, 0.3), &land, &nt);
    }
    {
        let mut a = create_jet_sim(G);
        a.reset(5.0, 0.0, 5.0, 0.0, false, false, 0.0, 0.0);
        a.eng[0].start = 0.01;
        a.eng[1].start = 0.01;
        fly(&mut fp, "cold", &mut a, 25.0, |_, _| c0(0.0), &land, &nt);
    }
    // 4. carrier: catapult, an arrested landing
    {
        let w = World(Cell::new(Ship { x: 0.0, z: 0.0, yaw: 0.2, speed: 6.0, w: 0.01 }));
        let mut c = create_jet_sim(G);
        c.reset(0.0, 8.0, 0.0, 0.0, true, false, 0.0, 0.0);
        in_world(&w, |env| {
            c.attach_cat(env);
            fly(&mut fp, "cat", &mut c, 12.0, |_, t| c0(if t < 0.5 { 0.3 } else { 0.8 }), env, &|dt| w.tick(dt));
        });
    }
    {
        let w = World(Cell::new(Ship { x: 0.0, z: 0.0, yaw: 0.0, speed: 6.0, w: 0.0 }));
        let mut l = create_jet_sim(G);
        l.reset(0.0, 0.0, 0.0, 0.0, true, true, 0.0, 0.0);
        l.gear = 1.0;
        l.gear_cmd = 1.0;
        l.flap_sel = 2;
        l.surf.flap = 1.0;
        l.hook = 1.0;
        l.hook_cmd = 1.0;
        l.fuel = 1000.0;
        no_bombs(&mut l);
        let aim_z = 41.0 - jet::HOOK_TIP[2];
        let gs = 3.5 * PI / 180.0;
        let dist = 450.0;
        l.pos = Vector3::new(DECKOPS.land_x, 8.0 + 2.3 + m::tan(gs) * dist, aim_z + dist);
        l.vel = Vector3::new(0.0, -m::tan(gs) * 27.5, -33.5);
        for e in &mut l.eng {
            e.n = 0.86;
        }
        let trap = Cell::new(false);
        let thr_i = RefCell::new(0.62f64);
        let cas_stick = |a: &Airframe, n: f64| {
            let c = m::cos(a.attitude().0);
            m::max(-1.0, m::min(1.0, if n >= c { (n - c) / (3.5 - c) } else { (n - c) / (c + 1.0) }))
        };
        in_world(&w, |env| {
            fly(
                &mut fp,
                "trap",
                &mut l,
                40.0,
                |l, _| {
                    if l.wire.is_some() {
                        trap.set(true);
                    }
                    if trap.get() {
                        let held0 = l.wire.is_some_and(|w| w.held == 0.0);
                        let wb = if l.wire.is_some() { 0.0 } else { 1.0 };
                        return ctl(0.0, 0.0, 0.0, if held0 { 0.8 } else { 0.0 }, wb, wb);
                    }
                    if l.on_ground {
                        return c0(0.8);
                    }
                    let [lx, lz] = w.loc(l.pos.x, l.pos.z);
                    let r = lz - aim_z;
                    let y_des = 8.0 + 2.3 + m::tan(gs) * m::max(0.0, r);
                    let vy_des = -m::tan(gs) * 27.5 + 0.25 * (y_des - l.pos.y);
                    let aerr = l.alpha - 0.1414;
                    let mut ti = thr_i.borrow_mut();
                    *ti = m::max(0.0, m::min(0.79, *ti + aerr * 0.8 * DT));
                    ctl(
                        cas_stick(l, 1.0 + 0.12 * (vy_des - l.vel.y)),
                        m::max(
                            -1.0,
                            m::min(1.0, (-(lx - DECKOPS.land_x) * 0.01 - l.vel.x * 0.04 - l.attitude().1) * 1.5),
                        ),
                        0.0,
                        m::max(0.0, m::min(1.0, *ti + aerr * 3.0)),
                        0.0,
                        0.0,
                    )
                },
                env,
                &|dt| w.tick(dt),
            );
        });
    }
    // 5. a crash into the sea
    fly(&mut fp, "crash", &mut air(100.0, 30.0), 10.0, |_, _| ctl(-0.6, 0.0, 0.0, 0.3, 0.0, 0.0), &sea, &nt);
    fp
}

/// Scenarios whose free run is bit-identical to the JS (measured 2026-11-10). A change that loses one is a regression.
const BIT_IDENTICAL: &[&str] = &["crash"];

#[test]
fn fingerprint_against_the_js_reference() {
    let fp = run();
    let refs =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tools/jetfingerprint.ref")).unwrap();
    let want: BTreeMap<&str, &str> = refs.lines().filter_map(|l| l.split_once(' ')).collect();
    let mut same = vec![];
    let all = sha256_hex(&fp.all);
    println!("{} all {all}", if want["all"] == all { "SAME" } else { "DIFF" });
    for name in &fp.order {
        let h = sha256_hex(&fp.parts[name]);
        let ok = want[name.as_str()] == h;
        if ok {
            same.push(name.as_str());
        }
        println!("{}  {name} {h}", if ok { "SAME" } else { "DIFF" });
    }
    println!(
        "{} frames, {} of {} scenarios bit-identical over the whole free run",
        fp.frames,
        same.len(),
        fp.order.len()
    );
    assert!(fp.all.chunks(8).all(|c| f64::from_le_bytes(c.try_into().unwrap()).is_finite()));
    for s in BIT_IDENTICAL {
        assert!(same.contains(s), "scenario {s} is no longer bit-identical to the JS");
    }
}
