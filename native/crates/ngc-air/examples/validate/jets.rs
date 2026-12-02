//! F/A-18A and F-14A rows. The ported jets fly in the game's air (airframe.js ATM: 4x sea-level density, sound at
//! 170 m/s, so true speeds are half the real ones at the same equivalent airspeed) with the game's gravity 9.0;
//! `Model::Native` flies them in the real atmosphere (`AfTune::native()`) with g 9.81. Speeds are compared as
//! equivalent airspeed (KEAS ~ KCAS at these speeds); conditions given as a density ratio are flown at the height
//! where each model's air has that density.
//! Sources (native/tools/flightdata/SOURCES.md):
//! - NFM: A1-F18AC-NFM-000, NATOPS Flight Manual F/A-18A (1983 printing, F404-GE-400; Section XI data basis
//!   flight test), the sample problems printed with its charts, Fig 1-1, Section VI.
//! - 14A: NAVAIR 01-F14A-1, preliminary NATOPS Flight Manual F-14A (1 June 1972), unclassified paragraphs only
//!   (every performance sample problem in it is marked CONFIDENTIAL and is not used).
//! - TM81972: Kelley and Enevoldson, NASA TM-81972 (1982), Table I (the test F-14A's mass and inertia).
use crate::{Model, Row, Tol};
use ngc_air::airframe::{AfTune, Airframe, Ctl, Env, Stores, isa, rho_at};
use ngc_air::{jet, tomcat};
use ngc_core::three::Vector3;

const LB: f64 = 2.20462;
const KT: f64 = 1.94384;
const DT: f64 = 1.0 / 60.0;
const FT: f64 = 3.28084;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ac {
    Hornet,
    Tomcat,
}
fn grav(m: Model) -> f64 {
    if m == Model::Native { 9.81 } else { 9.0 }
}
fn rho(m: Model, h: f64) -> f64 {
    if m == Model::Native { isa(h).0 } else { rho_at(h) }
}
/// The height (m) where the model's air has density ratio `sigma` to its own sea level.
fn h_sigma(m: Model, sigma: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 15000.0);
    let r0 = rho(m, 0.0);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if rho(m, mid) / r0 > sigma { lo = mid } else { hi = mid }
    }
    0.5 * (lo + hi)
}
/// Ordinary ISA pressure altitude (ft) in the real model; the game's air at the same height.
fn h_of_ft(ft: f64) -> f64 {
    ft / FT
}
fn ctl(pitch: f64, thr: f64) -> Ctl {
    Ctl { pitch, roll: 0.0, yaw: 0.0, throttle: vec![thr, thr], brake_l: 0.0, brake_r: 0.0 }
}
fn cl1(v: f64) -> f64 {
    v.clamp(-1.0, 1.0)
}
fn sea() -> Env<'static> {
    Env { ground_y: &|_, _| -2000.0, water: Some(&|_, _| true), surf_vel: None, carrier: None, mods: None }
}
fn land(y: f64) -> Env<'static> {
    let g: &'static dyn Fn(f64, f64) -> f64 = Box::leak(Box::new(move |_, _| y));
    Env { ground_y: g, water: Some(&|_, _| false), surf_vel: None, carrier: None, mods: None }
}

/// A jet of the given type at `gw_lb` (fuel makes up the weight; Hornet: AIM-9s on, bombs off; Tomcat: no stores),
/// airborne at height `h` (m) and equivalent airspeed `keas`.
fn jet_at(m: Model, ac: Ac, gw_lb: f64, h: f64, keas: f64) -> Airframe {
    let mut a = match ac {
        Ac::Hornet => jet::create_jet_sim(grav(m)),
        Ac::Tomcat => tomcat::create_tomcat_sim(grav(m), None, None),
    };
    if m == Model::Native {
        a.tune = AfTune::native();
    }
    a.reset(0.0, 0.0, 0.0, 0.0, true, true, 0.0, h);
    match &mut a.stores {
        Stores::Hornet { bomb, .. } => bomb.iter_mut().for_each(|b| *b = false),
        Stores::List(st) => st.iter_mut().for_each(|s| s.on = false),
    }
    a.fuel = 0.0;
    a.fuel = gw_lb / LB - a.mass();
    let tas = keas / KT * (1.225 / rho(m, a.pos.y)).sqrt();
    a.vel = Vector3::new(0.0, 0.0, -tas);
    for e in &mut a.eng {
        e.n = 0.9;
    }
    a
}
fn keep_weight(a: &mut Airframe, gw_lb: f64) {
    a.fuel = 0.0;
    a.fuel = gw_lb / LB - a.mass();
}

/// Level flight at the height it started, the throttle (PI) driving `err(a)` to zero; the last `avg` s averaged.
/// Returns (KEAS, alpha deg, fuel flow lb/hr, throttle).
fn level_trim(a: &mut Airframe, gw: f64, secs: f64, mut err: impl FnMut(&Airframe) -> f64, thr_max: f64) -> [f64; 4] {
    let y0 = a.pos.y;
    let env = sea();
    let (mut i, mut t, mut n) = (0.5, 0.0, 0.0);
    let mut acc = [0.0; 4];
    while t < secs {
        let e = err(a);
        i = (i + e * 0.1 * DT).clamp(0.0, thr_max);
        let thr = (i + e * 0.15).clamp(0.0, thr_max);
        let c = ctl(cl1((y0 - a.pos.y) * 0.006 - a.vel.y * 0.04), thr);
        a.step(DT, &c, &env);
        keep_weight(a, gw);
        if a.dead.is_some() {
            return [f64::NAN; 4];
        }
        if t > secs - 8.0 {
            n += 1.0;
            let ff: f64 = a.eng.iter().map(|e| e.ff).sum();
            for (s, v) in acc.iter_mut().zip([a.eas * KT, a.alpha.to_degrees(), ff * 3600.0 * LB, thr]) {
                *s += v;
            }
        }
        t += DT;
    }
    acc.map(|s| s / n)
}

pub fn rows(m: Model, ac: Ac) -> Vec<Row> {
    match ac {
        Ac::Hornet => hornet(m),
        Ac::Tomcat => tomcat_rows(m),
    }
}

fn hornet(m: Model) -> Vec<Row> {
    use Tol::*;
    let mut v = Vec::new();
    let g = "F/A-18A: configuration";
    // NFM Fig 1-1: takeoff gross weight, operating weight + full internal fuel + ammunition + 2 AIM-7 + 2 AIM-9
    let mut a = jet_at(m, Ac::Hornet, 30000.0, 3000.0, 300.0);
    a.fuel = jet::FUEL_MAX;
    a.gun = 120.0;
    v.push(Row::new(
        "f18.togw",
        g,
        "takeoff weight, full internal fuel, gun, missiles (model: 2 AIM-9, no AIM-7)",
        37000.0,
        "lb",
        Rel(0.05),
        "NFM Fig 1-1",
        Some(a.mass() * LB),
    ));

    let g = "F/A-18A: approach and slow flight";
    // NFM Fig 11-27 sample: flaps FULL, 32,000 lb, on-speed 8.1 deg AoA -> 135 KCAS
    let mut a = jet_at(m, Ac::Hornet, 32000.0, 600.0, 140.0);
    a.gear_cmd = 1.0;
    a.gear = 1.0;
    a.flap_sel = 2;
    a.surf.flap = 1.0;
    let r = level_trim(&mut a, 32000.0, 120.0, |a| (a.alpha.to_degrees() - 8.1) * 0.3, 0.79);
    v.push(Row::new(
        "f18.app.32k",
        g,
        "approach, gear + flaps FULL, 32,000 lb, AoA 8.1 deg: speed",
        135.0,
        "KCAS",
        Rel(0.04),
        "NFM Fig 11-27 sample",
        Some(r[0]),
    ));
    // NFM Fig 11-7 sample: gear down, flaps 30 (HALF), 160 KCAS, 35,000 lb -> AoA 6.5 deg
    let mut a = jet_at(m, Ac::Hornet, 35000.0, 600.0, 160.0);
    a.gear_cmd = 1.0;
    a.gear = 1.0;
    a.flap_sel = 1;
    a.surf.flap = 0.5;
    let r = level_trim(&mut a, 35000.0, 120.0, |a| (160.0 - a.eas * KT) * 0.05, 0.79);
    v.push(Row::new(
        "f18.aoa.160",
        g,
        "gear down, flaps HALF, 160 KCAS, 35,000 lb: angle of attack",
        6.5,
        "deg",
        Abs(1.0),
        "NFM Fig 11-7 sample",
        Some(r[1]),
    ));
    // (NFM Fig 11-6's stall-speed sample, 106 kt at 35,000 lb on the MIL curve, is not flown: no stated pilot
    // technique reproduced it; see the findings.)
    let g = "F/A-18A: takeoff (max thrust, density ratio 0.90, 40,000 lb)";
    {
        // NFM Fig 11-14 sample: no-wind ground run 2400 ft, nosewheel liftoff 144 kt, takeoff 158 kt. Flown: max AB
        // from brake release, stick neutral to 144 KCAS, then full aft.
        let h = h_sigma(m, 0.90);
        let mut a = jet_at(m, Ac::Hornet, 40000.0, 0.0, 0.0);
        a.reset(0.0, h, 0.0, 0.0, true, false, 0.0, 0.0);
        a.flap_sel = 1;
        let env = land(h);
        let (mut t, mut lift, mut x_lift): (f64, f64, f64) = (0.0, f64::NAN, f64::NAN);
        let z0 = a.pos.z;
        while t < 60.0 {
            keep_weight(&mut a, 40000.0);
            let pitch =
                if a.eas * KT >= 144.0 { cl1((10.0 - a.attitude().0.to_degrees()) * 0.08 - a.w.x * 0.5) } else { 0.0 };
            a.step(DT, &ctl(pitch, 1.0), &env);
            if !a.on_ground && lift.is_nan() && a.pos.y > h + a.p.rest_h + 0.3 {
                lift = a.eas * KT;
                x_lift = (z0 - a.pos.z) * FT;
                break;
            }
            t += DT;
        }
        v.push(Row::new(
            "f18.to.roll",
            g,
            "ground run to liftoff",
            2400.0,
            "ft",
            Rel(0.12),
            "NFM Fig 11-14 sample",
            Some(x_lift),
        ));
        v.push(Row::new(
            "f18.to.speed",
            g,
            "takeoff speed",
            158.0,
            "KCAS",
            Rel(0.06),
            "NFM Fig 11-14 sample",
            Some(lift),
        ));
    }

    let g = "F/A-18A: holding (max endurance)";
    {
        // NFM Section VI: hold at 220-240 kt at 15,000-20,000 ft: total fuel flow about 3600 lb/hr. Flown at 230 KCAS,
        // 17,500 ft, 32,000 lb (the sample approach weight).
        let mut a = jet_at(m, Ac::Hornet, 32000.0, h_of_ft(17500.0), 230.0);
        let r = level_trim(&mut a, 32000.0, 120.0, |a| (230.0 - a.eas * KT) * 0.05, 0.79);
        v.push(Row::new(
            "f18.hold.ff",
            g,
            "230 KCAS, 17,500 ft, 32,000 lb: total fuel flow",
            3600.0,
            "lb/hr",
            Rel(0.15),
            "NFM Sec VI (holding)",
            Some(r[2]),
        ));
        let mut best = (0.0, f64::INFINITY);
        for kc in [180.0, 200.0, 220.0, 240.0, 260.0, 280.0, 300.0] {
            let mut a = jet_at(m, Ac::Hornet, 32000.0, h_of_ft(17500.0), kc);
            let r = level_trim(&mut a, 32000.0, 120.0, |a| (kc - a.eas * KT) * 0.05, 0.79);
            if r[2] < best.1 {
                best = (kc, r[2]);
            }
        }
        v.push(Row::new(
            "f18.hold.v",
            g,
            "speed of least fuel flow, 17,500 ft, 32,000 lb",
            230.0,
            "KCAS",
            Abs(25.0),
            "NFM Sec VI (holding: 220-240)",
            Some(best.0),
        ));
    }
    v
}

fn tomcat_rows(m: Model) -> Vec<Row> {
    use Tol::*;
    let mut v = Vec::new();
    let g = "F-14A: wing sweep program";
    // 14A Section I (U): the emergency sweep schedule the pilot follows, Mach band -> sweep
    for &(id, mach, sweep) in &[
        ("f14.sw.30", 0.3, 20.0),
        ("f14.sw.60", 0.6, 25.0),
        ("f14.sw.75", 0.75, 40.0),
        ("f14.sw.85", 0.85, 50.0),
        ("f14.sw.95", 0.95, 60.0),
        ("f14.sw.120", 1.2, 68.0),
    ] {
        v.push(Row::new(
            id,
            g,
            format!("Mach {mach}: wing sweep (the CADC's forward limit)"),
            sweep,
            "deg",
            Abs(5.0),
            "14A Sec I emergency sweep schedule (U)",
            Some(tomcat::cadc_sweep(mach)),
        ));
    }
    let g = "F-14A: mass and inertia (the NASA test aircraft, 48,531 lb, 20 deg sweep)";
    let a = jet_at(m, Ac::Tomcat, 30000.0, 3000.0, 300.0);
    let mut b = a.clone();
    b.fuel = 4000.0 / LB;
    v.push(Row::new(
        "f14.w4000",
        g,
        "weight with 4000 lb of fuel (test aircraft, instrumented)",
        48531.0,
        "lb",
        Rel(0.10),
        "TM81972 Table I",
        Some(b.mass() * LB),
    ));
    for (k, (id, what, publ)) in
        [("f14.ixx", "Ixx", 89647.0), ("f14.iyy", "Iyy", 360217.0), ("f14.izz", "Izz", 444288.0)]
            .into_iter()
            .enumerate()
    {
        v.push(Row::new(
            id,
            g,
            format!("{what} at 20 deg sweep"),
            publ,
            "kg m2",
            Rel(0.15),
            "TM81972 Table I",
            Some(a.i[k]),
        ));
    }
    v.push(Row::new("f14.span20", g, "span at 20 deg sweep", 19.55, "m", Rel(0.02), "TM81972 Table I", Some(a.p.b)));
    v.push(Row::new("f14.area", g, "wing reference area", 52.5, "m2", Rel(0.02), "TM81972 Table I", Some(a.p.s)));
    v
}
