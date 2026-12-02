#![recursion_limit = "512"]
//! tools/wheeledbench.mjs ported whole: the wheeled vehicles against published data (static ride, top speed and
//! acceleration, gradeability, braking, rollover: SSF / tilt table / J-turns / the sideways trip / lift-off, turning
//! circle, fuel economy, fording, soft ground and the drivetrain, the engine, damage, the host interfaces, the AI M35
//! on the bump course). Every check is the bench's own, unchanged; each prints its numbers as Node does (Node's are
//! in docs/ngc1980/findings/native-ground.md). The bench's `Math.random` (misfires in water, the damage model) is
//! unseeded in Node; a seeded mulberry32 here.
//!
//! `cargo test -p ngc-ground --test wheeledbench -- --nocapture --test-threads 4`
#![allow(clippy::type_complexity)]

mod common;

use common::devground;
use common::{Bench, FnEnv, fx, put};
use ngc_core::jsmath;
use ngc_ground::wheeled::damage::Damage;
use ngc_ground::wheeled::driver::{Driver, FollowerOpts, Input, Mode, Unstick, Waypoint, ai_input};
use ngc_ground::wheeled::index::{TerrainEnv, WheeledOpts, create_wheeled_sim};
use ngc_ground::wheeled::spec::{self, Driven, KMH, Spec};
use ngc_ground::wheeled::tyre::{surf, surf_of_name};
use ngc_ground::wheeled::vehiclefm::{Ctl, Env, Event, LoadItem, Lod, ResetOpts, SimOpts, VehicleSim, seeded_rnd};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::rc::Rc;

const G: f64 = 9.81;
const DT: f64 = 1.0 / 60.0;
const D2R: f64 = PI / 180.0;

struct V {
    s: VehicleSim,
    d: Driver,
    env: Box<dyn Env>,
}
enum In {
    Raw(Ctl),
    D(Input),
}
#[derive(Default)]
struct Mk {
    mode: Option<Mode>,
    pos: Option<[f64; 3]>,
    yaw: f64,
    not_running: bool,
    fwd: bool,
    load: Option<Vec<LoadItem>>,
    dmg: bool,
    env: Option<Box<dyn Env>>,
}
fn flat(s: usize) -> Box<dyn Env> {
    Box::new(FnEnv::new(G, move |_x, _z, o| put(o, 0.0, 0.0, 1.0, 0.0, s)))
}
fn grade(g: f64, s: usize, z0: f64) -> Box<dyn Env> {
    let n = jsmath::hypot2(g, 1.0);
    Box::new(FnEnv::new(G, move |_x, z, o| {
        let up = z < z0;
        put(
            o,
            if up { (z0 - z) * g } else { 0.0 },
            0.0,
            if up { 1.0 / n } else { 1.0 },
            if up { g / n } else { 0.0 },
            s,
        )
    }))
}
fn pond(depth: f64, z0: f64, bed: usize) -> Box<dyn Env> {
    let l = depth * 6.0;
    let n = jsmath::hypot2(1.0, 1.0 / 6.0);
    let mut e = FnEnv::new(G, move |_x, z, o| {
        let t = z0 - z;
        let s = t > 0.0 && t < l;
        put(
            o,
            if t <= 0.0 { 0.0 } else { -jsmath::min(depth, t / 6.0) },
            0.0,
            if s { 1.0 / n } else { 1.0 },
            if s { -(1.0 / 6.0) / n } else { 0.0 },
            bed,
        );
    });
    e.water = Some(Box::new(move |_x, z| if z < z0 { 0.0 } else { f64::NEG_INFINITY }));
    Box::new(e)
}
fn make(spec: &Rc<Spec>, o: Mk) -> V {
    let rnd = seeded_rnd(0x6a55);
    let mut s = VehicleSim::new(spec.clone(), SimOpts::default(), rnd.clone());
    let d = Driver::new(spec.clone(), o.mode.unwrap_or(Mode::Auto));
    s.reset(
        o.pos.unwrap_or([0.0; 3]),
        o.yaw,
        &ResetOpts { running: Some(!o.not_running), fwd: o.fwd, ..ResetOpts::default() },
    );
    if let Some(l) = &o.load {
        s.set_load(l);
    }
    if o.dmg {
        s.dmg = Some(Box::new(Damage::new(spec.clone(), rnd)));
    }
    let mut v = V { s, d, env: o.env.unwrap_or_else(|| flat(surf::TARMAC)) };
    v.d.reset(&v.s);
    v
}
fn run(
    v: &mut V,
    t: f64,
    mut input: impl FnMut(&VehicleSim, f64) -> In,
    mut probe: impl FnMut(&VehicleSim, f64) -> bool,
) {
    let n = jsmath::round(t / DT) as i64;
    for k in 0..n {
        let c = match input(&v.s, k as f64 * DT) {
            In::Raw(c) => c,
            In::D(i) => v.d.update(&v.s, &i, DT).clone(),
        };
        v.s.step(DT, &c, v.env.as_mut());
        if !probe(&v.s, (k + 1) as f64 * DT) {
            break;
        }
    }
}
fn go(_: &VehicleSim, _: f64) -> bool {
    true
}
fn inp(throttle: f64, brake: f64) -> Input {
    Input { throttle, brake, ..Input::default() }
}
fn settle(v: &mut V, t: f64) {
    run(v, t, |_, _| In::D(inp(0.0, 0.0)), go);
}
fn raw(throttle: f64, brake: f64, clutch: f64, gear: f64, steer: f64) -> Ctl {
    Ctl { throttle, brake, clutch: Some(clutch), gear, steer, ..Ctl::default() }
}
fn kmh(v: f64) -> String {
    format!("{} km/h", fx(v * KMH, 1))
}
fn specs() -> [Rc<Spec>; 6] {
    [spec::m151(), spec::m35(), spec::landrover(), spec::hilux(), spec::beetle(), spec::lada()].map(Rc::new)
}
fn by(id: &str) -> Rc<Spec> {
    Rc::new(spec::by_id(id))
}

// ------------------------------------------------------------------------------------------------ 1. static ride
#[test]
fn b01_static_ride() {
    let mut b = Bench::new();
    for sp in specs() {
        let mut v = make(&sp, Mk::default());
        run(&mut v, 3.0, |_, _| In::D(Input::default()), go);
        let s = &v.s;
        b.check(
            &format!("{}: at rest, ride height and level", sp.id),
            s.pos[1].abs() < 0.01 && s.pitch.abs() < 0.01 && s.speed.abs() < 0.01,
            &format!(
                "y {} mm, pitch {}°, creep {} mm/s",
                fx(s.pos[1] * 1000.0, 1),
                fx(s.pitch / D2R, 2),
                fx(s.speed * 1000.0, 1)
            ),
            "0 +- 10 mm",
        );
    }
    b.done();
}

// ------------------------------------------------------------------------------------------------ 2. top speed and acceleration
#[test]
fn b02_top_speed() {
    let mut b = Bench::new();
    let publ: [(&str, f64, Option<f64>); 6] = [
        ("m151", 106.0, None),
        ("m35", 90.0, None),
        ("landrover", 105.0, None),
        ("hilux", 145.0, None),
        ("beetle", 115.0, Some(32.0)),
        ("lada", 142.0, Some(20.0)),
    ];
    let mut perf = std::collections::HashMap::new();
    for sp in specs() {
        let mut v = make(&sp, Mk::default());
        settle(&mut v, 1.0);
        let (mut t60, mut t100, mut t, mut vmax) = (0.0, 0.0, 0.0, 0.0);
        run(
            &mut v,
            120.0,
            |_, _| In::D(inp(1.0, 0.0)),
            |s, _| {
                t += DT;
                if t60 == 0.0 && s.kmh >= 60.0 {
                    t60 = t;
                }
                if t100 == 0.0 && s.kmh >= 100.0 {
                    t100 = t;
                }
                vmax = jsmath::max(vmax, s.kmh);
                true
            },
        );
        perf.insert(sp.id, t60);
        let p = publ.iter().find(|p| p.0 == sp.id).unwrap();
        b.check(
            &format!("{}: top speed", sp.id),
            (vmax - p.1).abs() / p.1 < 0.06,
            &format!("{} km/h (rpm {}, gear {})", fx(vmax, 1), fx(v.s.eng.rpm, 0), v.s.gear),
            &format!("{} km/h", p.1),
        );
        println!(
            "      {}: 0-60 km/h {} s, 0-100 km/h {}",
            sp.id,
            fx(t60, 1),
            if t100 != 0.0 { format!("{} s", fx(t100, 1)) } else { "-".into() }
        );
        if let Some(a) = p.2 {
            b.check(
                &format!("{}: 0-100 km/h", sp.id),
                t100 > 0.0 && (t100 - a).abs() / a < 0.2,
                &format!("{} s", fx(t100, 1)),
                &format!("{a} s"),
            );
        }
    }
    let m = perf["m151"];
    b.check("m151: 0-60 km/h (jeep class: 7-11 s)", m > 6.0 && m < 12.0, &format!("{} s", fx(m, 1)), "~ 8-10 s");
    let m = perf["m35"];
    b.check("m35: 0-60 km/h empty (deuce class: 25-40 s)", m > 20.0 && m < 45.0, &format!("{} s", fx(m, 1)), "~ 30 s");
    b.done();
}

// ------------------------------------------------------------------------------------------------ 3. gradeability
fn climbs(sp: &Rc<Spec>, g: f64, load: Option<Vec<LoadItem>>, t: f64) -> (f64, f64, i32, bool, &'static str) {
    let z_f = sp.wheels.iter().fold(f64::INFINITY, |a, w| jsmath::min(a, w.z));
    let mut v = make(
        sp,
        Mk {
            env: Some(grade(g, surf::TARMAC, -1.5)),
            load,
            fwd: true,
            pos: Some([0.0, 0.0, -1.5 - z_f + 0.45]),
            ..Mk::default()
        },
    );
    settle(&mut v, 0.5);
    let mut max_up = 0.0;
    let low = sp.transfer.low.is_some();
    run(
        &mut v,
        t,
        |_, _| {
            In::D(Input {
                throttle: 1.0,
                range: Some(if low {
                    ngc_ground::wheeled::vehiclefm::Range::L
                } else {
                    ngc_ground::wheeled::vehiclefm::Range::H
                }),
                fwd: Some(true),
                ..Input::default()
            })
        },
        |s, _| {
            max_up = jsmath::max(max_up, -s.pos[2] - 1.5);
            true
        },
    );
    (max_up, v.s.speed, v.s.gear, !v.s.eng.running, v.s.range.name())
}
#[test]
fn b03_gradeability() {
    let mut b = Bench::new();
    let m35 = by("m35");
    for (sp, g, load) in [
        (by("m151"), 0.60, None),
        (
            m35.clone(),
            0.60,
            Some(vec![LoadItem {
                kg: m35.payload_xc.unwrap(),
                at: m35.cargo_at.unwrap(),
                size: Some([2.0, 0.6, 3.5]),
            }]),
        ),
        (by("landrover"), 0.45, None),
    ] {
        let loaded = load.is_some();
        let (up, spd, gear, stalled, rng) = climbs(&sp, g, load, 40.0);
        b.check(
            &format!("{}: climbs {}%{}", sp.id, jsmath::round(g * 100.0), if loaded { " loaded" } else { "" }),
            up > 12.0,
            &format!("{} m up the slope, {}, gear {gear}{rng}, stalled {stalled}", fx(up, 1), kmh(spd)),
            "",
        );
    }
    let m151 = by("m151");
    let mut max_g = 0.0;
    for g in [0.6, 0.7, 0.8, 0.9, 1.0] {
        if climbs(&m151, g, None, 25.0).0 > 12.0 {
            max_g = g;
        }
    }
    b.check(
        "m151: steepest grade (traction / power limit)",
        (0.6..=0.9).contains(&max_g),
        &format!("{}%", max_g * 100.0),
        "60% rated, ~70-80%",
    );
    b.done();
}

// ------------------------------------------------------------------------------------------------ 4. braking
fn stop_dist(sp: &Rc<Spec>, v0: f64) -> (f64, bool) {
    let mut v = make(sp, Mk::default());
    settle(&mut v, 0.5);
    let s = &mut v.s;
    s.vel[2] = -v0 / 3.6;
    for i in 0..s.wheels.len() {
        s.solver.w[4 + i] = v0 / 3.6 / s.wheels[i].r;
    }
    s.solver.w[1] = 0.0;
    s.solver.w[2] = 0.0;
    s.solver.w[3] = 0.0;
    if let Some(a0) = sp.axles.iter().find(|a| a.driven == Some(Driven::R)) {
        s.solver.w[2] = a0.final_ * v0 / 3.6 / s.wheels[a0.wheels[0]].r;
        s.solver.w[1] = s.solver.w[2] * sp.transfer.high;
    }
    if let Some(af) = sp.axles.iter().find(|a| a.driven == Some(Driven::F)) {
        s.solver.w[3] = af.final_ * v0 / 3.6 / s.wheels[af.wheels[0]].r;
    }
    let z0 = s.pos[2];
    let mut locked = false;
    run(
        &mut v,
        20.0,
        |_, _| In::Raw(raw(0.0, 1.0, 1.0, 0.0, 0.0)),
        |s, _| {
            for w in &s.wheels {
                if w.omega.abs() < 0.5 && s.speed.abs() > 2.0 {
                    locked = true;
                }
            }
            s.speed.abs() > 0.05
        },
    );
    ((v.s.pos[2] - z0).abs(), locked)
}
#[test]
fn b04_braking() {
    let mut b = Bench::new();
    for (sp, v0, lo, hi) in [
        (by("m151"), 32.0, 4.5, 7.5),
        (by("m151"), 80.0, 30.0, 48.0),
        (by("m35"), 32.0, 5.0, 10.0),
        (by("lada"), 80.0, 30.0, 45.0),
    ] {
        let (d, locked) = stop_dist(&sp, v0);
        let dec = jsmath::pow(v0 / 3.6, 2.0) / (2.0 * d) / G;
        b.check(
            &format!("{}: stop from {v0} km/h", sp.id),
            d > lo && d < hi,
            &format!("{} m ({} g){}", fx(d, 1), fx(dec, 2), if locked { ", wheels lock" } else { "" }),
            &format!("{lo}-{hi} m"),
        );
    }
    b.done();
}

// ------------------------------------------------------------------------------------------------ 5. stability
fn ssf(s: &Spec) -> f64 {
    s.dims.track / (2.0 * s.cg[1])
}
fn tilt_table(sp: &Rc<Spec>, load: Option<Vec<LoadItem>>) -> f64 {
    let th = Rc::new(Cell::new(0.0));
    let th2 = th.clone();
    let env = FnEnv::new(G, move |x, _z, o| {
        let t = th2.get();
        put(o, -x * jsmath::tan(t), jsmath::sin(t), jsmath::cos(t), 0.0, surf::DECK);
        o.mu = Some(2.0);
    });
    let mut v = make(sp, Mk { env: Some(Box::new(env)), not_running: true, load, ..Mk::default() });
    let hold = || Ctl { handbrake: 1.0, ..raw(0.0, 1.0, 0.0, 1.0, 0.0) };
    run(&mut v, 1.0, |_, _| In::Raw(hold()), go);
    let mut deg = 0.0;
    while deg <= 60.0 {
        th.set(deg * D2R);
        run(&mut v, 0.2, |_, _| In::Raw(hold()), go);
        if v.s.wheels.iter().filter(|w| sp.wheels[w.i].x < 0.0).all(|w| w.fz < 50.0) {
            return deg;
        }
        deg += 0.5;
    }
    99.0
}
struct Man {
    max_roll: f64,
    lift: bool,
    rolled: bool,
    spun: bool,
    max_lat: f64,
}
fn manoeuvre(sp: &Rc<Spec>, v0: f64, steer: &dyn Fn(f64) -> f64, s_: usize, t_end: f64) -> Man {
    let mut v = make(sp, Mk { env: Some(flat(s_)), ..Mk::default() });
    settle(&mut v, 0.5);
    let s = &mut v.s;
    let r0 = s.wheels[0].r;
    let gear = jsmath::min(sp.gearbox.ratios.len() as f64, if v0 > 60.0 { 4.0 } else { 3.0 });
    s.vel[2] = -v0 / 3.6;
    for i in 0..s.wheels.len() {
        s.solver.w[4 + i] = v0 / 3.6 / s.wheels[i].r;
    }
    let ar = sp.axles.iter().find(|a| a.driven == Some(Driven::R)).unwrap();
    s.solver.w[2] = ar.final_ * v0 / 3.6 / r0;
    s.solver.w[1] = s.solver.w[2] * sp.transfer.high;
    if let Some(af) = sp.axles.iter().find(|a| a.driven == Some(Driven::F)) {
        s.solver.w[3] = af.final_ * v0 / 3.6 / r0;
    }
    s.solver.w[0] = s.solver.w[1] * sp.gearbox.ratios[gear as usize - 1];
    s.gear = gear as i32;
    let mut m = Man { max_roll: 0.0, lift: false, rolled: false, spun: false, max_lat: 0.0 };
    run(
        &mut v,
        t_end,
        |_, tt| In::Raw(raw(if tt < 0.2 { 0.3 } else { 0.0 }, 0.0, 0.0, gear, steer(tt))),
        |s, _| {
            m.max_roll = jsmath::max(m.max_roll, s.roll.abs());
            m.max_lat = jsmath::max(m.max_lat, s.lat_g.abs());
            let right = s.wheels.iter().filter(|w| sp.wheels[w.i].x > 0.0).all(|w| !w.contact);
            let left = s.wheels.iter().filter(|w| sp.wheels[w.i].x < 0.0).all(|w| !w.contact);
            if right || left {
                m.lift = true;
            }
            if s.up[1] < 0.2 {
                m.rolled = true;
            }
            let spd = jsmath::hypot2(s.vel[0], s.vel[2]);
            if spd > 3.0 && s.speed.abs() / spd < 0.5 {
                m.spun = true;
            }
            true
        },
    );
    m
}
fn jturn(lock: f64) -> impl Fn(f64) -> f64 {
    move |t| jsmath::min(1.0, t / 0.3) * lock
}
fn fish(lock: f64) -> impl Fn(f64) -> f64 {
    move |t| {
        if t < 0.35 {
            t / 0.35 * lock
        } else if t < 0.85 {
            lock - (t - 0.35) / 0.25 * lock
        } else {
            -lock
        }
    }
}
fn sweep(sp: &Rc<Spec>, f: &dyn Fn(f64) -> f64, s_: usize, from: f64, to: f64, step: f64) -> f64 {
    let mut v0 = from;
    while v0 <= to {
        if manoeuvre(sp, v0, f, s_, 4.0).rolled {
            return v0;
        }
        v0 += step;
    }
    0.0
}
fn roll_gradient(sp: &Rc<Spec>) -> f64 {
    let mut v = make(sp, Mk::default());
    settle(&mut v, 0.5);
    let mut pts = Vec::new();
    run(
        &mut v,
        30.0,
        |s, t| {
            In::D(Input {
                throttle: if s.kmh < 10.0 + t * 1.2 { 0.5 } else { 0.2 },
                steer: 0.25,
                steer_abs: true,
                ..Input::default()
            })
        },
        |s, _| {
            if s.odometer > 20.0 && s.lat_g.abs() > 0.15 && s.lat_g.abs() < 0.5 {
                pts.push(s.roll.abs() / D2R / s.lat_g.abs());
            }
            true
        },
    );
    if pts.is_empty() { 0.0 } else { pts.iter().fold(0.0, |a, b| a + b) / pts.len() as f64 }
}
#[test]
fn b05_stability_static() {
    let mut b = Bench::new();
    let m151 = by("m151");
    b.check(
        "m151: static stability factor T / 2h",
        ssf(&m151) > 1.0 && ssf(&m151) < 1.25,
        &format!("{} (track {} m, CG {} m)", fx(ssf(&m151), 2), fx(m151.dims.track, 3), fx(m151.cg[1], 2)),
        "~1.1",
    );
    let th = tilt_table(&m151, None);
    b.check(
        "m151: tilt-table angle (uphill wheels lift)",
        th > 36.0 && th < 48.0,
        &format!("{th}° (tan = {} = tilt-table ratio vs SSF {})", fx(jsmath::tan(th * D2R), 2), fx(ssf(&m151), 2)),
        "below atan(SSF)",
    );
    let m35 = by("m35");
    let e = tilt_table(&m35, None);
    let l = tilt_table(
        &m35,
        Some(vec![LoadItem { kg: m35.payload_xc.unwrap(), at: [0.0, 2.0, 1.75], size: Some([2.0, 1.2, 3.5]) }]),
    );
    b.check(
        "m35: tilt-table angle, empty / 2.3 t on the bed",
        e > 30.0 && e < 42.0 && l < e,
        &format!("{e}° / {l}°"),
        "below atan(SSF), above 17°",
    );
    let rg = roll_gradient(&m151);
    b.check("m151: roll gradient (steady circle)", rg > 3.0 && rg < 8.0, &format!("{}°/g", fx(rg, 1)), "~4-7°/g");
    b.done();
}
#[test]
fn b05_stability_dynamic() {
    let mut b = Bench::new();
    let m151 = by("m151");
    let js: Vec<(f64, Man)> =
        [40.0, 60.0, 80.0].iter().map(|&v0| (v0, manoeuvre(&m151, v0, &jturn(1.0), surf::TARMAC, 4.0))).collect();
    let any_roll = js.iter().any(|(_, r)| r.rolled);
    b.check(
        "m151: J-turn on dry tarmac: slides / spins, peak lateral g near the tyre limit",
        !any_roll && js.iter().all(|(_, r)| r.max_lat > 0.6),
        &js.iter()
            .map(|(v0, r)| {
                format!(
                    "{v0}: {} g {}°{}{}",
                    fx(r.max_lat, 2),
                    fx(r.max_roll / D2R, 1),
                    if r.lift { " LIFT" } else { "" },
                    if r.spun { " spun" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join(", "),
        "untripped rollover needs a_y > ~SSF",
    );
    let fh = sweep(&m151, &fish(1.0), surf::TARMAC, 50.0, 100.0, 10.0);
    println!(
        "      m151 fishhook on tarmac: {}",
        if fh != 0.0 { format!("rolls at {fh} km/h") } else { "no rollover to 100 km/h".into() }
    );
    let gj = sweep(&m151, &jturn(1.0), surf::GRASS, 30.0, 90.0, 10.0);
    println!(
        "      m151 J-turn on grass: {}",
        if gj != 0.0 { format!("rolls at {gj} km/h") } else { "spins out, no rollover to 90 km/h".into() }
    );
    b.done();
}
fn side_trip(sp: &Rc<Spec>, s_: usize) -> f64 {
    let mut v0 = 10.0;
    while v0 <= 70.0 {
        let env = FnEnv::new(G, move |x, _z, o| put(o, 0.0, 0.0, 1.0, 0.0, if x > 0.5 { s_ } else { surf::TARMAC }));
        let mut v = make(sp, Mk { env: Some(Box::new(env)), pos: Some([-3.0, 0.0, 0.0]), ..Mk::default() });
        run(&mut v, 0.5, |_, _| In::Raw(raw(0.0, 0.0, 0.0, 0.0, 0.0)), go);
        v.s.vel[0] = v0 / 3.6;
        let mut rolled = false;
        run(
            &mut v,
            4.0,
            |_, _| In::Raw(raw(0.0, 0.3, 1.0, 0.0, 0.0)),
            |s, _| {
                if s.up[1] < 0.2 {
                    rolled = true;
                }
                true
            },
        );
        if rolled {
            return v0;
        }
        v0 += 5.0;
    }
    0.0
}
#[test]
fn b05_side_trip() {
    let mut b = Bench::new();
    let mut t = Vec::new();
    for sp in [by("m151"), by("landrover"), by("m35"), by("hilux"), by("beetle"), by("lada")] {
        t.push((sp.id, [side_trip(&sp, surf::GRASS), side_trip(&sp, surf::DIRT), side_trip(&sp, surf::SAND)]));
    }
    let f = |a: &[f64; 3]| {
        a.iter().map(|v| if *v != 0.0 { format!("{v}") } else { ">70".into() }).collect::<Vec<_>>().join(" / ")
    };
    println!(
        "      sideways trip speed km/h (grass / dirt / sand): {}",
        t.iter().map(|(k, a)| format!("{k} {}", f(a))).collect::<Vec<_>>().join(", ")
    );
    let get = |id: &str| t.iter().find(|(k, _)| *k == id).unwrap().1;
    let mean = |a: [f64; 3]| a.iter().fold(0.0, |s, v| s + if *v != 0.0 { *v } else { 80.0 }) / 3.0;
    let m = get("m151");
    b.check(
        "m151: trips sliding sideways onto soft ground",
        m.iter().all(|v| *v > 0.0 && *v <= 55.0),
        &format!("{} km/h", f(&m)),
        "tripped at moderate lateral speed",
    );
    let (lr, m35, lada, hx, bt) =
        (mean(get("landrover")), mean(get("m35")), mean(get("lada")), mean(get("hilux")), mean(get("beetle")));
    b.check(
        "trip order follows stability: LR, M35 < M151 < Lada",
        lr < mean(m) && m35 < mean(m) && mean(m) < lada,
        &format!(
            "means LR {}, M35 {}, M151 {}, Hilux {}, Beetle {}, Lada {}",
            fx(lr, 0),
            fx(m35, 0),
            fx(mean(m), 0),
            fx(hx, 0),
            fx(bt, 0),
            fx(lada, 0)
        ),
        "",
    );
    b.done();
}
#[test]
fn b05_lift_off() {
    let mut b = Bench::new();
    let mut v = make(&by("m151"), Mk { mode: Some(Mode::Semi), ..Mk::default() });
    settle(&mut v, 0.5);
    let mut t = 0.0;
    run(
        &mut v,
        18.0,
        |s, _| {
            t += DT;
            In::D(Input {
                throttle: if s.kmh < 35.0 { 0.8 } else { 0.3 },
                steer: if t > 4.0 { 0.3 } else { 0.0 },
                steer_abs: true,
                gear: Some(if t < 2.0 {
                    1.0
                } else if t < 5.0 {
                    2.0
                } else {
                    3.0
                }),
                ..Input::default()
            })
        },
        go,
    );
    let v1 = v.s.speed;
    let g1 = v.s.lat_g;
    let k1 = v.s.yaw_rate.abs() / jsmath::max(1.0, v1.abs());
    let mut k_max = 0.0;
    run(
        &mut v,
        2.0,
        |_, _| {
            In::D(Input {
                throttle: 0.0,
                brake: 0.25,
                steer: 0.3,
                steer_abs: true,
                gear: Some(3.0),
                ..Input::default()
            })
        },
        |s, _| {
            k_max = jsmath::max(k_max, s.yaw_rate.abs() / jsmath::max(1.0, s.speed.abs()));
            true
        },
    );
    b.check(
        "m151: lift-off + light brake in a hard turn tightens the line (tuck-in)",
        k_max > k1 * 1.1,
        &format!(
            "curvature {} /m at {} ({} g, gear {}) -> {} /m after lifting (+{}%)",
            fx(k1, 3),
            kmh(v1),
            fx(g1.abs(), 2),
            v.s.gear,
            fx(k_max, 3),
            fx((k_max / k1 - 1.0) * 100.0, 0)
        ),
        "lift-off oversteer",
    );
    b.done();
}

// ------------------------------------------------------------------------------------------------ 6. turning circle
#[test]
fn b06_turning_circle() {
    let mut b = Bench::new();
    for sp in [by("m151"), by("m35"), by("landrover")] {
        let mut v = make(&sp, Mk::default());
        settle(&mut v, 0.3);
        let fl = sp.wheels.iter().find(|w| w.id == "FL").unwrap();
        let p = [fl.x - 0.1, 0.0, fl.z];
        let (mut xmin, mut xmax) = (1e9, -1e9);
        run(
            &mut v,
            60.0,
            |s, _| {
                In::D(Input {
                    throttle: if s.kmh < 5.0 { 0.35 } else { 0.0 },
                    brake: if s.kmh > 7.0 { 0.3 } else { 0.0 },
                    steer: 1.0,
                    steer_abs: true,
                    ..Input::default()
                })
            },
            |s, _| {
                if s.odometer > 3.0 {
                    let q = s.world_point(&p);
                    xmin = jsmath::min(xmin, q[0]);
                    xmax = jsmath::max(xmax, q[0]);
                }
                true
            },
        );
        let d = xmax - xmin;
        let publ = sp.published.turn_circle.unwrap();
        b.check(
            &format!("{}: turning circle", sp.id),
            (d - publ).abs() / publ < 0.12,
            &format!("{} m", fx(d, 1)),
            &format!("{} m", fx(publ, 1)),
        );
    }
    b.done();
}

// ------------------------------------------------------------------------------------------------ 7. fuel economy
#[test]
fn b07_economy() {
    let mut b = Bench::new();
    for (sp, kph) in [(by("m151"), 55.0), (by("m35"), 50.0), (by("beetle"), 80.0), (by("lada"), 80.0)] {
        let mut v = make(&sp, Mk::default());
        settle(&mut v, 0.5);
        run(&mut v, 60.0, |s, _| In::D(inp(jsmath::max(0.0, jsmath::min(1.0, (kph - s.kmh) * 0.2 + 0.25)), 0.0)), go);
        let f0 = v.s.trip_fuel;
        let x0 = v.s.odometer;
        run(&mut v, 120.0, |s, _| In::D(inp(jsmath::max(0.0, jsmath::min(1.0, (kph - s.kmh) * 0.15 + 0.25)), 0.0)), go);
        let l = v.s.trip_fuel - f0;
        let km = (v.s.odometer - x0) / 1000.0;
        let l100 = l / km * 100.0;
        let cap = sp.fuel_capacity;
        let range = cap / l100 * 100.0;
        let target = match sp.published.range {
            Some(p) => cap / (p / 1000.0) * 100.0,
            None => {
                if sp.id == "beetle" {
                    8.0
                } else {
                    7.0
                }
            }
        };
        let ok = if sp.published.range.is_some() {
            l100 < target * 1.1 && l100 > target * 0.55
        } else {
            (l100 - target).abs() / target < 0.25
        };
        b.check(
            &format!("{}: {kph} km/h steady", sp.id),
            ok,
            &format!(
                "{} l/100 km (gear {}, {} rpm) -> range {} km",
                fx(l100, 1),
                v.s.gear,
                fx(v.s.eng.rpm, 0),
                fx(range, 0)
            ),
            &format!("{} l/100 km", fx(target, 1)),
        );
    }
    b.done();
}

// ------------------------------------------------------------------------------------------------ 8. fording
fn ford(sp: &Rc<Spec>, depth: f64, kit: bool) -> (BTreeSet<&'static str>, bool, f64, f64) {
    let mut v = make(sp, Mk { env: Some(pond(depth, -12.0, surf::DIRT)), dmg: true, ..Mk::default() });
    settle(&mut v, 0.5);
    let mut evs = BTreeSet::new();
    let mut max_d = 0.0;
    let low = sp.transfer.low.is_some();
    run(
        &mut v,
        30.0,
        |s, _| {
            In::D(Input {
                throttle: if s.kmh < 6.0 { 0.45 } else { 0.1 },
                kit: Some(kit),
                range: Some(if low {
                    ngc_ground::wheeled::vehiclefm::Range::L
                } else {
                    ngc_ground::wheeled::vehiclefm::Range::H
                }),
                fwd: Some(true),
                ..Input::default()
            })
        },
        |s, _| {
            for e in &s.events {
                evs.insert(e.e);
            }
            max_d = jsmath::max(max_d, s.depth);
            s.pos[2] > -30.0
        },
    );
    (evs, v.s.eng.running, max_d, -v.s.pos[2])
}
#[test]
fn b08_fording() {
    let mut b = Bench::new();
    let names = |e: &BTreeSet<&str>| e.iter().copied().collect::<Vec<_>>().join(" ");
    for sp in [by("m151"), by("m35")] {
        let w = sp.water.clone();
        let (evs, running, max_d, dist) = ford(&sp, w.ford, false);
        b.check(
            &format!("{}: fords {} m", sp.id, fx(w.ford, 2)),
            running && !evs.contains("hydrolock") && dist > 25.0,
            &format!(
                "ran {} m through {} m deep water, engine {}",
                fx(dist, 1),
                fx(max_d, 2),
                if running { "running" } else { "stopped" }
            ),
            "",
        );
        let (evs, running, _, _) = ford(&sp, sp.water.intake[1] + 0.15, false);
        b.check(
            &format!("{}: drowns above the air intake ({} m)", sp.id, fx(sp.water.intake[1], 2)),
            evs.contains("hydrolock") && !running,
            &format!("events: {}", names(&evs)),
            "hydrolock",
        );
        let (evs, _, _, dist) = ford(&sp, w.kit_ford * 0.95, true);
        b.check(
            &format!("{}: with the fording kit at {} m", sp.id, fx(w.kit_ford * 0.95, 2)),
            !evs.contains("hydrolock"),
            &format!(
                "events: {}, reached {} m",
                if evs.is_empty() { "none".to_string() } else { names(&evs) },
                fx(dist, 1)
            ),
            "",
        );
    }
    let (evs, running, _, _) = ford(&by("beetle"), 0.6, false);
    b.check("beetle: wet ignition stalls in 0.6 m water", !running, &format!("events: {}", names(&evs)), "");
    b.done();
}

// ------------------------------------------------------------------------------------------------ 9. soft ground and the drivetrain
#[test]
fn b09_soft_ground() {
    let mut b = Bench::new();
    let m151 = by("m151");
    let mud = |fwd: bool| {
        let mut v = make(&m151, Mk { env: Some(grade(0.12, surf::MUD, -1.5)), ..Mk::default() });
        settle(&mut v, 0.5);
        run(&mut v, 25.0, |_, _| In::D(Input { throttle: 0.8, fwd: Some(fwd), ..Input::default() }), go);
        (-v.s.pos[2] - 1.5, v.s.wheels.iter().fold(f64::NEG_INFINITY, |a, w| jsmath::max(a, w.ts.sink)))
    };
    let (a, b2) = (mud(false), mud(true));
    b.check(
        "m151: 12% muddy slope: 4WD gets up, 2WD digs in",
        b2.0 > 30.0 && a.0 < b2.0 * 0.7,
        &format!("2WD {} m (sink {} cm), 4WD {} m", fx(a.0, 1), fx(a.1 * 100.0, 0), fx(b2.0, 1)),
        "",
    );
    let m35 = by("m35");
    let env = FnEnv::new(G, |_x, z, o| put(o, 0.0, 0.0, 1.0, 0.0, if z > 0.3 { surf::MUD } else { surf::TARMAC }));
    let mut v = make(&m35, Mk { env: Some(Box::new(env)), ..Mk::default() });
    settle(&mut v, 0.5);
    let mut spr = 0.0;
    run(
        &mut v,
        3.0,
        |_, _| In::D(inp(1.0, 0.0)),
        |s, _| {
            spr = jsmath::max(spr, s.sprag_tq.map_or(0.0, |x| if x.is_nan() { 0.0 } else { x }));
            true
        },
    );
    b.check(
        "m35: sprag drives the front axle when the rear slips",
        spr > 300.0,
        &format!("sprag torque peak {} N m, {} after 3 s", fx(spr, 0), kmh(v.s.speed)),
        "",
    );
    let mut v2 = make(&m35, Mk::default());
    settle(&mut v2, 0.5);
    let mut spr2 = 0.0;
    run(&mut v2, 30.0, |s, _| In::D(inp(if s.kmh < 40.0 { 0.5 } else { 0.25 }, 0.0)), go);
    run(
        &mut v2,
        5.0,
        |s, _| In::D(inp(if s.kmh < 40.0 { 0.35 } else { 0.2 }, 0.0)),
        |s, _| {
            spr2 = jsmath::max(spr2, s.sprag_tq.map_or(0.0, |x| if x.is_nan() { 0.0 } else { x }));
            true
        },
    );
    b.check(
        "m35: sprag overruns cruising on a good surface (front not driven)",
        spr2 < 50.0,
        &format!("sprag torque {} N m at {}", fx(spr2, 0), kmh(v2.s.speed)),
        "",
    );
    let env = FnEnv::new(G, |x, _z, o| put(o, 0.0, 0.0, 1.0, 0.0, if x > 0.0 { surf::MUD } else { surf::TARMAC }));
    let mut v = make(&by("lada"), Mk { env: Some(Box::new(env)), ..Mk::default() });
    settle(&mut v, 0.5);
    run(&mut v, 3.0, |_, _| In::D(inp(1.0, 0.0)), go);
    let (l, r) = (&v.s.wheels[2], &v.s.wheels[3]);
    b.check(
        "lada: open differential on split-mu: the low-grip wheel spins",
        r.omega.abs() > l.omega.abs() * 1.4,
        &format!(
            "rear L {} km/h, R {} km/h, car {}",
            fx(l.omega * l.r * 3.6, 1),
            fx(r.omega * r.r * 3.6, 1),
            kmh(v.s.speed)
        ),
        "",
    );
    let env = FnEnv::new(G, |x, z, o| {
        let s = x > 0.0 && z < -3.0 && z > -3.9;
        put(o, if s { 0.2 } else { 0.0 }, 0.0, 1.0, 0.0, surf::DIRT)
    });
    let mut v = make(&m35, Mk { env: Some(Box::new(env)), ..Mk::default() });
    settle(&mut v, 0.5);
    let (mut sum, mut n) = (0.0, 0);
    run(
        &mut v,
        25.0,
        |s, _| {
            In::D(Input {
                throttle: if s.kmh < 4.0 { 1.0 } else { 0.3 },
                range: Some(ngc_ground::wheeled::vehiclefm::Range::L),
                ..Input::default()
            })
        },
        |s, _| {
            let (m, r) = (&s.wheels[3], &s.wheels[5]);
            let up = [m, r].iter().filter(|w| w.cy > 0.1).count();
            if up == 1 {
                sum += jsmath::min(m.fz, r.fz);
                n += 1;
            }
            s.pos[2] > -9.0
        },
    );
    let avg = if n > 0 { sum / n as f64 } else { 0.0 };
    let st = v.s.prep.wheel_load[3];
    b.check(
        "m35: walking bogie keeps both rear axles loaded over a 0.2 m ledge",
        n > 20 && avg > 0.5 * st,
        &format!(
            "lighter wheel averages {} kN while straddling (static {} kN), crossed to z {}",
            fx(avg / 1000.0, 1),
            fx(st / 1000.0, 1),
            fx(v.s.pos[2], 1)
        ),
        "",
    );
    let env2 = FnEnv::new(G, |_x, z, o| put(o, if z < -3.0 { 0.457 } else { 0.0 }, 0.0, 1.0, 0.0, surf::TARMAC));
    let mut w =
        make(&m35, Mk { env: Some(Box::new(env2)), pos: Some([0.0, 0.0, -3.0 + 1.955 + 0.6]), ..Mk::default() });
    settle(&mut w, 0.5);
    run(
        &mut w,
        40.0,
        |_, _| {
            In::D(Input { throttle: 1.0, range: Some(ngc_ground::wheeled::vehiclefm::Range::L), ..Input::default() })
        },
        |s, _| s.pos[2] > -9.0,
    );
    b.check(
        "m35: climbs an 18 in vertical step in low range",
        w.s.pos[2] < -9.0 && w.s.pos[1] > 0.4,
        &format!(
            "{}, y {} m",
            if w.s.pos[2] < -9.0 {
                "all three axles over".to_string()
            } else {
                format!("stuck at z {}", fx(w.s.pos[2], 1))
            },
            fx(w.s.pos[1], 2)
        ),
        "",
    );
    b.done();
}

// ------------------------------------------------------------------------------------------------ 10. engine
#[test]
fn b10_engine() {
    let mut b = Bench::new();
    for sp in [by("m151"), by("m35")] {
        let mut v = make(&sp, Mk { not_running: true, ..Mk::default() });
        let mut t_start = 0.0;
        run(
            &mut v,
            6.0,
            |_, _| In::Raw(Ctl { starter: true, ..raw(0.0, 0.0, 0.0, 0.0, 0.0) }),
            |s, t| {
                if s.eng.running && t_start == 0.0 {
                    t_start = t;
                    return false;
                }
                true
            },
        );
        run(&mut v, 4.0, |_, _| In::Raw(raw(0.0, 0.0, 0.0, 0.0, 0.0)), go);
        let idle_lh = v.s.eng.fuel_flow * 3600.0 / (if sp.engine.diesel { 0.84 } else { 0.74 });
        b.check(
            &format!("{}: starts and idles", sp.id),
            t_start > 0.0 && (v.s.eng.rpm - sp.engine.idle).abs() < 120.0 && idle_lh > 0.5 && idle_lh < 1.6,
            &format!(
                "catches after {} s cranking, idles {} rpm, {} l/h",
                fx(t_start, 1),
                fx(v.s.eng.rpm, 0),
                fx(idle_lh, 2)
            ),
            "",
        );
        let mut s = make(&sp, Mk { mode: Some(Mode::Manual), ..Mk::default() });
        settle(&mut s, 0.3);
        let top = sp.gearbox.ratios.len() as f64;
        run(
            &mut s,
            3.0,
            |_, t| {
                In::D(Input {
                    throttle: 0.2,
                    clutch: if t < 0.5 { 1.0 } else { 0.0 },
                    gear: Some(top),
                    ..Input::default()
                })
            },
            go,
        );
        b.check(
            &format!("{}: clutch dumped in top gear from rest stalls", sp.id),
            !s.s.eng.running,
            &format!(
                "engine {}",
                if s.s.eng.running { format!("running {}", fx(s.s.eng.rpm, 0)) } else { "stalled".into() }
            ),
            "stall",
        );
    }
    b.done();
}

// ------------------------------------------------------------------------------------------------ 11. damage
#[test]
fn b11_damage() {
    let mut b = Bench::new();
    let m151 = by("m151");
    let mut v = make(&m151, Mk { dmg: true, ..Mk::default() });
    settle(&mut v, 0.5);
    run(&mut v, 8.0, |s, _| In::D(inp(if s.kmh < 50.0 { 0.7 } else { 0.25 }, 0.0)), go);
    v.s.with_dmg(|d, s| d.puncture(s, 1, 1.0));
    let y0 = v.s.heading;
    run(&mut v, 3.0, |_, _| In::D(inp(0.25, 0.0)), go);
    let dy = (v.s.heading - y0) / D2R;
    b.check(
        "m151: right front flat pulls right",
        dy > 1.5,
        &format!("heading {}° in 3 s hands-off", fx(dy, 1)),
        "pulls towards the flat",
    );
    let mut d = make(&m151, Mk { dmg: true, ..Mk::default() });
    settle(&mut d, 0.3);
    d.s.dmg.as_mut().unwrap().state.coolant = 0.1;
    let mut evs = BTreeSet::new();
    run(
        &mut d,
        600.0,
        |s, _| In::D(inp(if s.kmh < 70.0 { 0.8 } else { 0.4 }, 0.0)),
        |s, _| {
            for e in &s.events {
                evs.insert(e.e);
            }
            true
        },
    );
    let eng = d.s.dmg.as_ref().unwrap().state.engine;
    b.check(
        "m151: radiator drained: overheats and seizes",
        evs.contains("overheat") && (evs.contains("seized") || eng < 0.5),
        &format!(
            "temp {} °C, engine {}%, events {}",
            fx(d.s.eng.temp, 0),
            fx(eng * 100.0, 0),
            evs.iter().copied().collect::<Vec<_>>().join(" ")
        ),
        "",
    );
    let mut f = make(&m151, Mk { dmg: true, ..Mk::default() });
    settle(&mut f, 0.3);
    f.s.dmg.as_mut().unwrap().set_occupant("front", true);
    let mut fe: Vec<&'static str> = Vec::new();
    let add = |fe: &mut Vec<&'static str>, list: &[Event]| {
        for e in list {
            if !fe.contains(&e.e) {
                fe.push(e.e);
            }
        }
    };
    for i in 0..6 {
        f.s.with_dmg(|d, s| d.hit(s, &[-1.2, 0.5, 0.25 + i as f64 * 0.04], &[1.0, 0.0, 0.0], "hmg"));
    }
    add(&mut fe, &f.s.events.clone());
    f.s.eng.temp = 105.0;
    run(
        &mut f,
        120.0,
        |_, _| In::D(inp(0.2, 0.0)),
        |s, _| {
            add(&mut fe, &s.events);
            !s.dmg.as_ref().unwrap().state.wrecked
        },
    );
    let st = &f.s.dmg.as_ref().unwrap().state;
    b.check(
        "m151: .50 burst through the fuel tank: leak, fire, wreck",
        fe.contains(&"fuelLeak") && fe.contains(&"fire") && st.wrecked,
        &format!(
            "events {}; fuel {} L left, crew {}",
            fe.join(" "),
            fx(f.s.fuel_l, 1),
            st.seats
                .iter()
                .filter(|s| s.occupied)
                .map(|s| format!("{} {}%", s.id, fx(s.hp * 100.0, 0)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        "",
    );
    b.done();
}

// ------------------------------------------------------------------------------------------------ 12. interfaces
fn lumpy() -> TerrainEnv {
    let mut t = TerrainEnv::new(Box::new(|x, z| 0.3 * jsmath::sin(x / 9.0) * jsmath::cos(z / 11.0)));
    t.surface = Some(Box::new(|_x, z| if z.abs() < 25.0 { surf_of_name("tarmac") } else { surf_of_name("dirt") }));
    t.g = G;
    t
}
#[test]
fn b12_interfaces() {
    let mut b = Bench::new();
    let mut env = lumpy();
    let path: Vec<Waypoint> = (0..48)
        .map(|k| {
            let a = k as f64 / 48.0 * PI * 2.0;
            Waypoint { x: 60.0 * jsmath::cos(a), z: 40.0 * jsmath::sin(a), v: None }
        })
        .collect();
    for (id, lod) in [("lada", Lod::Near), ("m35", Lod::Far), ("m151", Lod::Far), ("beetle", Lod::Mid)] {
        let mut w = create_wheeled_sim(id, &WheeledOpts { lod: Some(lod), ..WheeledOpts::default() }, seeded_rnd(7));
        w.sim.reset([60.0, 0.0, 0.0], PI, &ResetOpts { running: Some(true), ..ResetOpts::default() });
        w.sim.place_on_ground(&mut env);
        w.driver.reset(&w.sim);
        let mut f = ngc_ground::wheeled::driver::Follower::new(
            path.clone(),
            FollowerOpts { speed: 14.0, loop_: true, lat_g: 0.3, ..FollowerOpts::default() },
        );
        let (mut max_err, mut dist, mut t) = (0.0, 0.0, 0.0);
        for _ in 0..60 * 90 {
            let i = f.update(&w.sim, None).clone();
            let c = w.driver.update(&w.sim, &i, DT).clone();
            w.sim.step(DT, &c, &mut env);
            t += DT;
            let r = jsmath::hypot2(w.sim.pos[0] / 60.0, w.sim.pos[2] / 40.0);
            if t > 10.0 {
                max_err = jsmath::max(max_err, (r - 1.0).abs() * 50.0);
            }
            dist += w.sim.speed.abs() * DT;
        }
        b.check(
            &format!("{id} ({} LOD) follows a road loop", lod.name()),
            max_err < 3.0 && dist > 600.0 && w.sim.up[1] > 0.9,
            &format!("{} m in 90 s, max cross-track ~{} m, upright {}", fx(dist, 0), fx(max_err, 1), w.sim.up[1] > 0.9),
            "",
        );
    }
    let mut perf = |lod: Lod| {
        let mut w = create_wheeled_sim("m35", &WheeledOpts { lod: Some(lod), ..WheeledOpts::default() }, seeded_rnd(7));
        w.sim.reset([60.0, 0.0, 0.0], PI, &ResetOpts::default());
        w.sim.place_on_ground(&mut env);
        let t0 = std::time::Instant::now();
        for _ in 0..600 {
            let c = w.driver.update(&w.sim, &inp(0.5, 0.0), DT).clone();
            w.sim.step(DT, &c, &mut env);
        }
        t0.elapsed().as_secs_f64() * 1000.0 / 600.0
    };
    let (pn, pf) = (perf(Lod::Near), perf(Lod::Far));
    b.check(
        "far LOD costs a fraction of the near one",
        pf < pn * 0.45,
        &format!("M35 per 60 Hz frame: near {} ms, far {} ms", fx(pn, 3), fx(pf, 3)),
        "<= ~40%",
    );
    b.done();
}

// ------------------------------------------------------------------------------------------------ 13. the bump course
#[test]
fn b13_bump_course() {
    let mut b = Bench::new();
    let mut env = devground::DevGround { g: G };
    let (mut times, mut upright, mut max_kick) = (Vec::new(), true, 0.0);
    for (yaw, dx) in [(0.0, 0.0), (0.01, 0.0), (-0.01, 0.0), (0.03, -0.2), (-0.03, 0.2)] {
        let mut w = create_wheeled_sim("m35", &WheeledOpts::default(), seeded_rnd(9));
        let mut u = Unstick::default();
        let (zx, zz) = devground::BUMPS;
        w.sim.reset(
            [zx + dx, devground::height_at(zx + dx, zz).0, zz],
            yaw,
            &ResetOpts { running: Some(true), ..ResetOpts::default() },
        );
        w.sim.place_on_ground(&mut env);
        w.driver.reset(&w.sim);
        let mut t = 0.0;
        let mut hist: std::collections::VecDeque<f64> = Default::default();
        while t < 150.0 && w.sim.pos[2] > -160.0 {
            let mut i = Input::default();
            ai_input(&w.sim, -12.5, -400.0, 2.8, &mut i);
            u.update(&w.sim, &mut i);
            i.range = Some(ngc_ground::wheeled::vehiclefm::Range::L);
            let c = w.driver.update(&w.sim, &i, DT).clone();
            w.sim.step(DT, &c, &mut env);
            let sp = jsmath::hypot2(w.sim.vel[0], w.sim.vel[2]);
            hist.push_back(sp);
            if hist.len() > 6 {
                max_kick = jsmath::max(max_kick, (sp - hist.pop_front().unwrap()) / (6.0 * DT) / G);
            }
            if w.sim.up[1] < 0.5 {
                upright = false;
            }
            t += DT;
        }
        times.push(t);
    }
    b.check(
        "m35 crosses the bump course under AI from 5 starts",
        times.iter().all(|t| *t < 120.0) && upright && max_kick < 2.0,
        &format!(
            "times {} s, upright {upright}, worst speed gain {} g over 0.1 s",
            times.iter().map(|t| fx(*t, 0)).collect::<Vec<_>>().join(" "),
            fx(max_kick, 2)
        ),
        "all < 120 s, no rollover, no speed gain > 2 g in 0.1 s",
    );
    b.done();
}
