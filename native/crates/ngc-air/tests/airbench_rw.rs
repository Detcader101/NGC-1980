//! tools/airbench.mjs, its RUNAWAY section (SHRIKE, REAPER, SHAHED), ported unchanged. The bench levels the jets with
//! the AI pilot's flight director (`createPilot(A).FD` = `createFD(A, { gmax })`, ngc_air::fd). "REAPER orbits its
//! spot" (the AI pilot) and the rest of airbench (sorties, recovery, terrain, combat, drones) are tests/airbench.rs.
//! `cargo test -p ngc-air --test airbench_rw -- --nocapture`

use ngc_air::airframe::{Airframe, Ctl, Env, KT};
use ngc_air::fd::{Fd, FdOpts};
use ngc_air::rwfm::{Shahed, create_reaper_sim, create_shrike_sim, shahed_guide};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;

const G: f64 = 9.0;
const DT: f64 = 1.0 / 60.0;
fn deg(r: f64) -> f64 {
    r * 180.0 / std::f64::consts::PI
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn run(secs: f64, mut each: impl FnMut(f64) -> bool) {
    let mut t = 0.0;
    while t < secs {
        if !each(t) {
            return;
        }
        t += DT;
    }
}
fn sea() -> Env<'static> {
    Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| true), surf_vel: None, carrier: None, mods: None }
}
/// airbench `level(A, alt)`
fn level(fd: &mut Fd, a: &mut Airframe, alt: f64) -> Ctl {
    let n = m::cos(a.attitude().0) + clamp((alt - a.pos.y) * 0.02 - a.vel.y * 0.1, -0.6, 0.6);
    fd.ctl.pitch = fd.pitch_for(a, n, DT);
    fd.ctl.roll = fd.roll_for(a, 0.0);
    fd.ctl.clone()
}

#[test]
fn runaway_aircraft() {
    let (mut pass, mut fail) = (0, vec![]);
    let mut check = |name: &str, ok: bool, got: String| {
        println!("{}  {name:<52} {got}", if ok { "PASS" } else { "FAIL" });
        if ok { pass += 1 } else { fail.push(name.to_string()) }
    };
    let sea = sea();
    // SHRIKE: top speed level at full power, peak g, roll rate
    let mut s = create_shrike_sim(G, None);
    s.reset(0.0, 0.0, 0.0, 0.0, true, true, 80.0, 300.0);
    for e in &mut s.eng {
        e.n = 0.9;
    }
    let mut fd = Fd::new(&s, FdOpts { gmax: Some(9.0), ..FdOpts::default() });
    run(120.0, |_| {
        let mut c = level(&mut fd, &mut s, 300.0);
        c.throttle[0] = 1.0;
        s.step(DT, &c, &sea);
        true
    });
    check(
        "SHRIKE top speed, full power, low level (FICTIONAL)",
        s.mach > 0.8 && s.mach < 1.0,
        format!("M {:.2} {:.0} KEAS", s.mach, s.eas * KT),
    );
    let mut p = create_shrike_sim(G, None);
    p.reset(0.0, 0.0, 0.0, 0.0, true, true, 85.0, 300.0);
    for e in &mut p.eng {
        e.n = 0.9;
    }
    let (mut nmax, mut pmax) = (0.0f64, 0.0f64);
    run(4.0, |t| {
        let c = Ctl {
            pitch: if t < 2.5 { 1.0 } else { 0.0 },
            roll: if t > 2.5 { 1.0 } else { 0.0 },
            yaw: 0.0,
            throttle: vec![1.0],
            brake_l: 0.0,
            brake_r: 0.0,
        };
        p.step(DT, &c, &sea);
        nmax = m::max(nmax, p.nz);
        pmax = m::max(pmax, p.w.x);
        true
    });
    check(
        "SHRIKE pulls 9+ g (11 g FCS), rolls > 250°/s (FICTIONAL)",
        nmax > 9.0 && nmax < 13.0 && deg(pmax) > 250.0,
        format!("{nmax:.1} g, {:.0}°/s", deg(pmax)),
    );
    // REAPER: cruise at 70% power, then slow flight at idle
    let mut r = create_reaper_sim(G, None);
    r.reset(0.0, 0.0, 0.0, 0.0, true, true, 30.0, 300.0);
    r.eng[0].n = 0.7;
    let mut fd = Fd::new(&r, FdOpts { gmax: Some(2.5), ..FdOpts::default() });
    run(120.0, |_| {
        let mut c = level(&mut fd, &mut r, 300.0);
        c.throttle[0] = 0.7;
        r.step(DT, &c, &sea);
        true
    });
    check(
        "REAPER cruise at 70% power",
        r.eas * KT > 130.0 && r.eas * KT < 200.0,
        format!("{:.0} KEAS (true {:.0} kt here), {:.1} kN", r.eas * KT, r.tas * KT, r.eng[0].thrust / 1000.0),
    );
    run(60.0, |_| {
        let mut c = level(&mut fd, &mut r, 300.0);
        c.throttle[0] = 0.0;
        r.step(DT, &c, &sea);
        true
    });
    let vmin = r.eas * KT;
    check(
        "REAPER slow flight at the AoA limit",
        vmin > 60.0 && vmin < 100.0 && r.dead.is_none(),
        format!("{vmin:.0} KEAS, AoA {:.1}°", deg(r.alpha)),
    );
    // SHAHED: off the rail, cruise, find a target 1.2 km away over a 40 m hill and dive on it
    let hill = |x: f64, z: f64| {
        let dz = z + 600.0;
        40.0 * m::exp(-(x * x + dz * dz) / 30000.0)
    };
    let mut d = Shahed::new(G);
    d.launch(0.0, 2.0, 0.0, 0.1, 0.35);
    let tgt = Vector3::new(120.0, 0.0, -1200.0);
    let (mut vmax, mut min_clr, mut hit) = (0.0f64, 1e9f64, None::<f64>);
    run(120.0, |t| {
        shahed_guide(&mut d, tgt, &hill, 70.0, 380.0);
        d.step(DT);
        if t > 6.0 && d.diving != Some(true) {
            vmax = m::max(vmax, d.eas);
            min_clr = m::min(min_clr, d.pos.y - hill(d.pos.x, d.pos.z));
        }
        if d.pos.y <= hill(d.pos.x, d.pos.z) {
            hit = Some(m::hypot2(d.pos.x - tgt.x, d.pos.z - tgt.z));
            return false;
        }
        true
    });
    check(
        "SHAHED: rail launch, cruise speed (GAME)",
        vmax * KT > 80.0 && vmax * KT < 130.0,
        format!("{:.0} KEAS, true {:.0} m/s", vmax * KT, d.v),
    );
    check(
        "SHAHED: clears the hill, dives onto the target",
        hit.is_some_and(|h| h < 12.0) && min_clr > 15.0,
        format!("impact {hit:.1?} m from the aim point, min clearance {min_clr:.0} m"),
    );
    println!("\n{pass} passed, {} failed", fail.len());
    assert!(fail.is_empty(), "failed: {fail:?}");
}
