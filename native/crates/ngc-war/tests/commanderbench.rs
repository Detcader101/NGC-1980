//! tools/commanderbench.mjs, the Huey AI's checks unchanged (the fleet ledger's are in tests/fleet.rs and
//! techbench.rs): the AI flies ngc-air's UH-1H flight model (hueyfm.js at 9.81, as the game flies it) home to a pad
//! over a hill, onto the ALBATROSS's deck under way, out of a fast low descent; a landed Huey stays down; a loaded
//! departure clears rising ground. (The jets' wingman checks need units/air/pilot.js: the air domain's.)
use ngc_air::SurfVel;
use ngc_air::huey::{Ctl, Env, EventKind, HueySim, uh1h as U};
use ngc_core::jsmath::{cos, exp, hypot2, sin};
use ngc_core::three::Vector3;
use ngc_war::heliai::{HeliAI, HeliTarget, Phase};

const DT: f64 = 1.0 / 60.0;

fn huey(pos: Vector3, vel: Vector3, yaw: f64, coll: f64) -> HueySim {
    let mut h = HueySim::new(9.81);
    h.reset(pos, yaw, false, 1.0);
    h.vel = vel;
    h.fuel_kg = U::FUEL_KG * 0.7;
    h.c.coll = coll;
    h
}

struct Run {
    t: f64,
    td: Option<f64>,
    max_pitch: f64,
    min_agl: f64,
    min_y_transit: f64,
    landed: bool,
    phase: Phase,
    ev: Option<EventKind>,
    dead: bool,
}

/// `run(H, AI, env, secs)`: fly with the AI until it reports landed (and has settled) or time runs out.
fn run(
    h: &mut HueySim,
    ai: &mut HeliAI,
    env: &Env,
    ground: &dyn Fn(f64, f64) -> f64,
    target: &dyn Fn() -> HeliTarget,
    tick: &mut dyn FnMut(f64),
    secs: f64,
) -> Run {
    let mut r = Run {
        t: 0.0,
        td: None,
        max_pitch: 0.0,
        min_agl: 1e9,
        min_y_transit: 1e9,
        landed: false,
        phase: ai.phase,
        ev: None,
        dead: false,
    };
    let mut landed_t = -1.0;
    let mut t = 0.0;
    while t < secs {
        if ai.phase == Phase::Transit {
            r.min_y_transit = r.min_y_transit.min(h.pos.y);
        }
        let c = ai.step(h, DT, Some(target()), ground);
        let mut ctl = Ctl::default();
        if let Some(c) = c {
            ctl.coll = c.coll;
            ctl.cx = c.cx;
            ctl.cy = c.cy;
            ctl.pedal = c.pedal;
        }
        let e = h.step(DT, &ctl, env);
        tick(DT);
        if let Some(e) = e
            && r.ev.is_none()
            && e != EventKind::Land
        {
            r.ev = Some(e);
        }
        if e == Some(EventKind::Land) && r.td.is_none() {
            r.td = Some(h.vel.y);
        }
        if h.dead.is_some() {
            r.dead = true;
            r.t = t;
            return r;
        }
        r.max_pitch = r.max_pitch.max(h.attitude().0.abs());
        if ai.phase == Phase::Transit {
            r.min_agl = r.min_agl.min(h.pos.y - ground(h.pos.x, h.pos.z));
        }
        if ai.phase == Phase::Landed && landed_t < 0.0 {
            landed_t = t;
        }
        if landed_t >= 0.0 && t - landed_t > 3.0 {
            break;
        }
        t += DT;
    }
    r.t = t;
    r.landed = h.landed;
    r.phase = ai.phase;
    r
}

fn pt(x: f64, y: f64, z: f64) -> HeliTarget {
    HeliTarget { x, y, z, ..Default::default() }
}

#[test]
fn huey_ai_lands_on_a_pad_over_a_hill() {
    let pad = (300.0, 6.0, -290.0);
    let ground = |x: f64, z: f64| 6.0 + 40.0 * exp(-((x - 150.0).powi(2) + (z + 145.0).powi(2)) / (2.0 * 40.0 * 40.0));
    let env = Env { ground_y: &ground, water: &|_, _| false, surf_vel: None, mods: None, fuel: None, ext: None };
    let mut h = huey(Vector3::new(0.0, 60.0, 0.0), Vector3::new(0.0, 0.0, -22.0), 0.0, 0.42);
    let mut ai = HeliAI::new();
    ai.engage(&h);
    let r = run(&mut h, &mut ai, &env, &ground, &|| pt(pad.0, pad.1, pad.2), &mut |_| {}, 120.0);
    let d = hypot2(h.pos.x - pad.0, h.pos.z - pad.2);
    assert!(!r.dead && r.landed && r.phase == Phase::Landed, "huey AI: lands on a pad 420 m away over a hill");
    assert!(d < 4.0, "huey AI: on the spot (within 4 m): {d:.1}");
    assert!(r.td.is_some_and(|v| v > -1.5), "huey AI: gentle touchdown (sink < 1.5 m/s): {:?}", r.td);
    assert!(r.min_agl > 20.0, "huey AI: clears the hill en route (> 20 m): {:.0}", r.min_agl);
    assert!(r.max_pitch < 25.0 * std::f64::consts::PI / 180.0, "huey AI: no wild attitudes (pitch < 25 deg)");
    assert!(h.c.coll < 0.1, "huey AI: collective down once landed: {:.2}", h.c.coll);
    println!("PASS huey AI to a pad in {:.0} s, {d:.1} m off, touchdown {:.2} m/s", r.t, r.td.unwrap());
}

#[test]
fn huey_ai_lands_on_a_deck_under_way() {
    use std::cell::Cell;
    let (sx, sz) = (Cell::new(200.0), Cell::new(0.0));
    let (yaw, v, deck) = (std::f64::consts::PI / 2.0, 7.0, 18.0);
    let fw = || (-sin(yaw), -cos(yaw));
    let local = |x: f64, z: f64| {
        let (dx, dz, c, s) = (x - sx.get(), z - sz.get(), cos(yaw), sin(yaw));
        (dx * c - dz * s, dx * s + dz * c)
    };
    let on_deck = |x: f64, z: f64| {
        let (lx, lz) = local(x, z);
        lx.abs() < 18.0 && lz.abs() < 130.0
    };
    let ground = |x: f64, z: f64| if on_deck(x, z) { deck } else { 0.0 };
    let gy = |x: f64, z: f64| if on_deck(x, z) { deck } else { -20.0 };
    let water = |x: f64, z: f64| !on_deck(x, z);
    let sv = |x: f64, z: f64| {
        if on_deck(x, z) {
            Some(SurfVel { vx: fw().0 * v, vy: 0.0, vz: fw().1 * v, w: 0.0, cx: sx.get(), cz: sz.get() })
        } else {
            None
        }
    };
    let env = Env { ground_y: &gy, water: &water, surf_vel: Some(&sv), mods: None, fuel: None, ext: None };
    let spot = || {
        let (lx, lz, c, s) = (-2.0, 32.0, cos(yaw), sin(yaw));
        let (fx, fz) = fw();
        HeliTarget {
            x: sx.get() + lx * c + lz * s,
            y: deck,
            z: sz.get() - lx * s + lz * c,
            vx: fx * v,
            vz: fz * v,
            hdg: Some(-yaw),
            ..Default::default()
        }
    };
    let mut h =
        huey(Vector3::new(-150.0, 45.0, 120.0), Vector3::new(15.0, 0.0, 0.0), -std::f64::consts::PI / 2.0, 0.42);
    let mut ai = HeliAI::new();
    ai.engage(&h);
    let mut tick = |dt: f64| {
        let (fx, fz) = fw();
        sx.set(sx.get() + fx * v * dt);
        sz.set(sz.get() + fz * v * dt);
    };
    let r = run(&mut h, &mut ai, &env, &ground, &spot, &mut tick, 150.0);
    let s = spot();
    let d = hypot2(h.pos.x - s.x, h.pos.z - s.z);
    assert!(
        !r.dead && r.landed && r.phase == Phase::Landed && on_deck(h.pos.x, h.pos.z),
        "huey AI: lands on a deck under way (7 m/s): {:?} {:?}",
        r.phase,
        r.ev
    );
    assert!(d < 6.0, "huey AI: on the aft spot (within 6 m): {d:.1}");
    assert!(r.td.is_some_and(|v| v > -1.5), "huey AI: deck touchdown sink < 1.5 m/s: {:?}", r.td);
    let rel = hypot2(h.vel.x - fw().0 * v, h.vel.z - fw().1 * v);
    assert!(rel < 0.5, "huey AI: rides the deck after (no slide off): {rel:.2} m/s rel");
    println!("PASS huey AI onto the deck in {:.0} s, {d:.1} m off", r.t);
}

#[test]
fn huey_ai_recovers_a_fast_low_descent() {
    let ground = |_: f64, _: f64| 0.0;
    let env = Env { ground_y: &ground, water: &|_, _| false, surf_vel: None, mods: None, fuel: None, ext: None };
    let mut h = huey(Vector3::new(0.0, 25.0, 0.0), Vector3::new(0.0, -4.0, -45.0), 0.0, 0.3);
    let mut ai = HeliAI::new();
    ai.engage(&h);
    let r = run(&mut h, &mut ai, &env, &ground, &|| pt(0.0, 0.0, -900.0), &mut |_| {}, 150.0);
    assert!(!r.dead && r.min_y_transit > 8.0, "huey AI: recovers a fast low descent: lowest {:.1} m", r.min_y_transit);
    assert!(
        r.landed && ai.phase == Phase::Landed && hypot2(h.pos.x, h.pos.z + 900.0) < 4.0,
        "huey AI: and lands at the spot"
    );
}

#[test]
fn huey_ai_left_on_the_ground_stays_down() {
    let ground = |_: f64, _: f64| 0.0;
    let env = Env { ground_y: &ground, water: &|_, _| false, surf_vel: None, mods: None, fuel: None, ext: None };
    let mut h = HueySim::new(9.81);
    h.reset(Vector3::new(0.0, 1.9, 0.0), 0.0, true, 1.0);
    let mut ai = HeliAI::new();
    ai.engage(&h);
    run(&mut h, &mut ai, &env, &ground, &|| pt(50.0, 0.0, 0.0), &mut |_| {}, 5.0);
    assert!(h.landed && h.pos.y < 3.0, "huey AI: a landed Huey stays landed: y {:.2}", h.pos.y);
}

#[test]
fn huey_ai_loaded_departure_clears_rising_ground() {
    let ground = |x: f64, z: f64| 12.0 + 10.0 * exp(-((x - 35.0).powi(2) + z * z) / 300.0);
    let env = Env { ground_y: &ground, water: &|_, _| false, surf_vel: None, mods: None, fuel: None, ext: None };
    let mut h = HueySim::new(9.81);
    h.reset(Vector3::new(0.0, ground(0.0, 0.0) + 1.9, 0.0), 0.3, true, 1.0);
    h.extra_mass = Some(630.0);
    let mut ai = HeliAI::new();
    ai.engage(&h);
    ai.phase = Phase::Transit;
    let r = run(&mut h, &mut ai, &env, &ground, &|| pt(230.0, 12.0, 0.0), &mut |_| {}, 160.0);
    let d = hypot2(h.pos.x - 230.0, h.pos.z);
    assert!(!r.dead && r.landed && d < 4.0, "huey AI: troop departure clears nearby rising ground: {d:.1} m from pad");
}
