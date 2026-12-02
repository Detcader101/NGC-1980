//! tools/navalbench.mjs ported unchanged: the ship motion model against published seakeeping numbers (sea-state table,
//! significant motions of a big-deck carrier by sea state, heading and speed, the encounter period, the turn heel,
//! the deck-height maths of war.js deckY). The JS bench draws its 200 deck-maths samples from an unseeded
//! Math.random; here they come from a seeded mulberry32 (the check is a bound, not a number).
//! `cargo test -p ngc-naval --test navalbench -- --nocapture`

use ngc_core::jsmath;
use ngc_core::rng::Mulberry32;
use ngc_naval::seamotion::*;
use std::f64::consts::PI;

struct Bench {
    pass: u32,
    fail: u32,
}
impl Bench {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str, tag: &str) {
        if ok {
            self.pass += 1
        } else {
            self.fail += 1
        }
        println!(
            "{}  {:<58} {}{}{}",
            if ok { "PASS" } else { "FAIL" },
            name,
            got,
            if want.is_empty() { String::new() } else { format!("   (want {want})") },
            if tag.is_empty() { String::new() } else { format!("  [{tag}]") }
        );
    }
}
fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}

#[derive(Clone, Copy)]
struct St {
    heave: f64,
    pitch: f64,
    roll: f64,
    vz: f64,
    tz: f64,
}
/// significant single amplitude (2 sigma) of each motion over a long run; heading mu = wave direction - ship yaw
fn stats(ship: &str, ss: f64, mu: f64, u: f64, spread: bool) -> St {
    let (t_end, dt, seed) = (1800.0, 0.1, 3.0);
    let p = ship_params(ship).unwrap();
    let sea = make_sea(ss, mu, seed, 14, spread);
    let mut mo = ShipMotion::new(p, &sea, seed);
    let mut n = 0.0;
    let (mut sh, mut sp, mut sr, mut svz) = (0.0, 0.0, 0.0, 0.0);
    let (mut zc, mut last, mut first_cross, mut last_cross) = (0, 0.0, -1.0, 0.0);
    let mut t = 0.0;
    while t < t_end {
        mo.step(&sea, dt, u * p.scale, 0.0, 0.0, None);
        let vz = ship_point_vy(mo.v_heave / p.scale, mo.pitch, mo.roll, mo.v_pitch, mo.v_roll, 0.0, 0.0, p.L * 0.48);
        sh += jsmath::pow(mo.heave / p.scale, 2.0);
        sp += jsmath::pow(mo.pitch, 2.0);
        sr += jsmath::pow(mo.roll, 2.0);
        svz += jsmath::pow(vz, 2.0);
        n += 1.0;
        let pz = mo.pitch - mo.trim;
        if last < 0.0 && pz >= 0.0 {
            zc += 1;
            if first_cross < 0.0 {
                first_cross = t;
            }
            last_cross = t;
        }
        last = pz;
        t += dt;
    }
    let sa = |v: f64| 2.0 * (v / n).sqrt();
    St {
        heave: sa(sh),
        pitch: deg(sa(sp)),
        roll: deg(sa(sr)),
        vz: sa(svz),
        tz: if zc > 1 { (last_cross - first_cross) / (zc - 1) as f64 } else { 0.0 },
    }
}
fn row(ship: &str, ss: u32, mu: f64, kn: u32, r: &St) {
    let names = ["following", "quartering", "beam", "bow", "head"];
    let k = jsmath::round(deg(mu) / 45.0) as usize;
    println!(
        "  {}  {}   {:>3}° {:<10} {:>3}   {:>6.2}  {:>5.2}  {:>5.2}   {:>6.2}       {:.1}",
        &ship[..4],
        ss,
        jsmath::round(deg(mu)),
        names.get(k).copied().unwrap_or(""),
        kn,
        r.heave,
        r.pitch,
        r.roll,
        r.vz,
        r.tz
    );
}

#[test]
fn navalbench() {
    let mut b = Bench { pass: 0, fail: 0 };
    println!("--- sea state table ---");
    {
        let s = &SEA_STATES;
        let ok = s[3].hs >= 0.5
            && s[3].hs <= 1.25
            && s[4].hs >= 1.25
            && s[4].hs <= 2.5
            && s[5].hs >= 2.5
            && s[5].hs <= 4.0
            && s[6].hs >= 4.0
            && s[6].hs <= 6.0;
        b.check(
            "Hs inside the WMO / NATO ranges for SS3..6",
            ok,
            format!("{} / {} / {} / {} m", s[3].hs, s[4].hs, s[5].hs, s[6].hs),
            "0.5-1.25 / 1.25-2.5 / 2.5-4 / 4-6",
            "CONFIRMED (WMO code 3700)",
        );
        let sea = make_sea(5.0, 0.0, 9.0, 14, true);
        let m0 = sea.comps().iter().fold(0.0, |s, c| s + c.a * c.a / 2.0);
        b.check(
            "discretised sea reproduces Hs = 4 sqrt(m0)",
            (4.0 * m0.sqrt() - 3.25).abs() < 0.01,
            format!("{:.2} m", 4.0 * m0.sqrt()),
            "3.25 m",
            "",
        );
    }
    println!("--- ALBATROSS (Midway-class, 274 m LWL) significant single amplitudes ---");
    let kn = 0.5144;
    let (head, beam, bow) = (PI, PI / 2.0, PI * 0.75);
    let mut a = [None; 7];
    for ss in [3usize, 4, 5, 6] {
        let s = stats("albatross", ss as f64, head, 15.0 * kn, true);
        row("albatross", ss as u32, head, 15, &s);
        a[ss] = Some(s);
    }
    let a = a.map(|s| s.unwrap_or(St { heave: 0.0, pitch: 0.0, roll: 0.0, vz: 0.0, tz: 0.0 }));
    let beam5 = stats("albatross", 5.0, beam, 15.0 * kn, true);
    let bow5 = stats("albatross", 5.0, bow, 15.0 * kn, true);
    let beam5s = stats("albatross", 6.0, beam, 28.0 * kn, false);
    let beam5z = stats("albatross", 6.0, beam, 0.0, false);
    let head5l = stats("albatross", 5.0, head, 15.0 * kn, false);
    let beam5l = stats("albatross", 5.0, beam, 15.0 * kn, false);
    row("albatross", 5, beam, 15, &beam5);
    row("albatross", 5, beam, 28, &beam5s);
    row("albatross", 5, beam, 0, &beam5z);
    row("albatross", 5, bow, 15, &bow5);
    b.check(
        "SS3 head seas: deck nearly still (pitch < 0.35°)",
        a[3].pitch < 0.35,
        format!("{:.2}°", a[3].pitch),
        "< 0.35°",
        "INFERRED",
    );
    b.check(
        "SS4 head seas: pitch 0.2-0.9° SA",
        a[4].pitch > 0.2 && a[4].pitch < 0.9,
        format!("{:.2}°", a[4].pitch),
        "0.2-0.9°",
        "INFERRED",
    );
    b.check(
        "SS5 head seas: pitch 0.6-1.6° SA",
        a[5].pitch > 0.6 && a[5].pitch < 1.6,
        format!("{:.2}°", a[5].pitch),
        "0.6-1.6°",
        "INFERRED",
    );
    b.check(
        "SS6 head seas: pitch 1.2-2.8° SA",
        a[6].pitch > 1.2 && a[6].pitch < 2.8,
        format!("{:.2}°", a[6].pitch),
        "1.2-2.8°",
        "INFERRED",
    );
    b.check(
        "SS5 head seas: heave 0.2-1.4 m SA",
        a[5].heave > 0.2 && a[5].heave < 1.4,
        format!("{:.2} m", a[5].heave),
        "0.2-1.4 m",
        "INFERRED",
    );
    b.check(
        "SS5 ramp vertical velocity 0.5-2.5 m/s SA",
        a[5].vz > 0.5 && a[5].vz < 2.5,
        format!("{:.2} m/s", a[5].vz),
        "0.5-2.5 m/s",
        "INFERRED (NAVAIR recovery limit ~3 m/s)",
    );
    b.check(
        "SS5 beam seas: roll 0.7-5° SA",
        beam5.roll > 0.7 && beam5.roll < 5.0,
        format!("{:.2}°", beam5.roll),
        "0.7-5°",
        "INFERRED",
    );
    b.check(
        "beam seas roll more than head seas",
        beam5.roll > 3.0 * a[5].roll,
        format!("{:.2}° vs {:.2}°", beam5.roll, a[5].roll),
        "",
        "",
    );
    b.check(
        "long-crested: head seas pitch far more than beam seas",
        head5l.pitch > 3.0 * beam5l.pitch,
        format!("{:.2}° vs {:.2}°", head5l.pitch, beam5l.pitch),
        "",
        "",
    );
    b.check(
        "motions grow monotonically with sea state",
        a[3].pitch < a[4].pitch && a[4].pitch < a[5].pitch && a[5].pitch < a[6].pitch,
        format!("{:.2} < {:.2} < {:.2} < {:.2}", a[3].pitch, a[4].pitch, a[5].pitch, a[6].pitch),
        "",
        "",
    );
    b.check(
        "roll damping grows with speed (long-crested SS6 beam: 28 kn rolls less than 0 kn)",
        beam5s.roll < beam5z.roll,
        format!("{:.2}° at 28 kn vs {:.2}° stopped", beam5s.roll, beam5z.roll),
        "",
        "CONFIRMED trend (Ikeda lift damping)",
    );
    println!("--- encounter period ---");
    {
        let h = stats("albatross", 5.0, head, 25.0 * kn, true);
        let f = stats("albatross", 5.0, 0.0, 25.0 * kn, true);
        println!("  pitch zero-crossing period at 25 kn: head {:.1} s, following {:.1} s", h.tz, f.tz);
        b.check(
            "head seas: shorter encounter period than following seas",
            h.tz < f.tz,
            format!("{:.1} s < {:.1} s", h.tz, f.tz),
            "",
            "CONFIRMED (we = w - k U cos mu)",
        );
    }
    println!("--- size: small ships move more ---");
    {
        let k = stats("kraken", 5.0, head, 15.0 * kn, true);
        let l = stats("leviathan", 5.0, head, 15.0 * kn, true);
        let c = stats("container", 5.0, beam, 10.0 * kn, true);
        let cb = stats("albatross", 5.0, beam, 10.0 * kn, true);
        row("kraken", 5, head, 15, &k);
        row("leviathan", 5, head, 15, &l);
        row("container", 5, beam, 10, &c);
        b.check(
            "Ford-class pitches less than the Midway-class",
            k.pitch < a[5].pitch,
            format!("{:.2}° < {:.2}°", k.pitch, a[5].pitch),
            "",
            "",
        );
        b.check(
            "96 m monitor: SS5 head-sea pitch 2-6° SA (frigate-size)",
            l.pitch > 2.0 && l.pitch < 6.0,
            format!("{:.2}°", l.pitch),
            "2-6°",
            "INFERRED (frigates ~3-5° SS5)",
        );
        b.check(
            "80 m feeder: SS5 beam-sea roll 4-14° SA",
            c.roll > 4.0 && c.roll < 14.0,
            format!("{:.2}°", c.roll),
            "4-14°",
            "INFERRED",
        );
        b.check(
            "feeder rolls far more than the carrier",
            c.roll > 2.0 * cb.roll,
            format!("{:.2}° vs {:.2}°", c.roll, cb.roll),
            "",
            "",
        );
    }
    println!("--- turn heel ---");
    {
        let p = ALBATROSS;
        let sea = make_sea(0.0, 0.0, 1.0, 14, true);
        let mut mo = ShipMotion::new(p, &sea, 1.0);
        let (u, r) = (30.0 * kn, 1.5 * PI / 180.0);
        let mut t = 0.0;
        while t < 60.0 {
            mo.step(&sea, 0.1, u * p.scale, 0.0, r, None);
            t += 0.1;
        }
        let want = -jsmath::atan(u * r / 9.81 * p.kh);
        println!("  30 kn, 1.5°/s turn to port: heel {:.2}° (theory {:.2}°)", deg(mo.roll), deg(want));
        b.check(
            "steady heel outward (to starboard in a port turn)",
            mo.roll < 0.0 && (mo.roll - want).abs() < 0.1 * want.abs(),
            format!("{:.2}°", deg(mo.roll)),
            &format!("{:.2}° (tan phi = V r / g (KG - T/2) / GM)", deg(want)),
            "CONFIRMED formula, INFERRED KG/GM",
        );
        b.check(
            "carrier hard-turn heel 3-8°",
            deg(mo.roll).abs() > 3.0 && deg(mo.roll).abs() < 8.0,
            format!("{:.1}°", deg(mo.roll).abs()),
            "3-8°",
            "INFERRED (CVs heel several degrees at 30 kn)",
        );
    }
    println!("--- deck height maths (war.js deckY) ---");
    {
        // compare with an explicit rotation matrix: R = Ry(yaw) Rx(pitch) Rz(roll), 'YXZ'
        let mut rnd = Mulberry32::new(19800110);
        let mut worst = 0.0f64;
        for _ in 0..200 {
            let p = (rnd.next_f64() - 0.5) * 0.2;
            let r = (rnd.next_f64() - 0.5) * 0.3;
            let lx = (rnd.next_f64() - 0.5) * 28.0;
            let ly = 8.0;
            let lz = (rnd.next_f64() - 0.5) * 120.0;
            let y1 = lx * jsmath::sin(r) + ly * jsmath::cos(r);
            let z1 = lz;
            let y2 = y1 * jsmath::cos(p) - z1 * jsmath::sin(p);
            worst = jsmath::max(worst, (y2 - ship_point_y(0.0, 0.0, p, r, lx, ly, lz)).abs());
            let dt = 1e-5;
            let vp = (rnd.next_f64() - 0.5) * 0.05;
            let vr = (rnd.next_f64() - 0.5) * 0.05;
            let fd = (ship_point_y(0.0, 0.0, p + vp * dt, r + vr * dt, lx, ly, lz)
                - ship_point_y(0.0, 0.0, p, r, lx, ly, lz))
                / dt;
            worst = jsmath::max(worst, (fd - ship_point_vy(0.0, p, r, vp, vr, lx, ly, lz)).abs());
        }
        b.check(
            "shipPointY / VY match the mesh rotation (YXZ)",
            worst < 1e-4,
            format!("max err {worst:.1e}"),
            "< 1e-4",
            "",
        );
        let p = ALBATROSS;
        let sea = make_sea(4.0, PI, 2.0, 14, true);
        let mut mo = ShipMotion::new(p, &sea, 2.0);
        let mut max_aft = 0.0f64;
        let mut t = 0.0;
        while t < 600.0 {
            mo.step(&sea, 0.1, 6.0, 0.0, 0.0, None);
            max_aft =
                jsmath::max(max_aft, (ship_point_y(0.0, mo.heave, mo.pitch, mo.roll, -2.5, 8.0, 40.0) - 8.0).abs());
            t += 0.1;
        }
        b.check(
            "SS4 (game default 3): deck at the wires stays within 1 game m",
            max_aft < 1.0,
            format!("{max_aft:.2} m peak"),
            "< 1 m",
            "gameplay",
        );
    }
    println!("\n{} passed, {} failed", b.pass, b.fail);
    assert_eq!(b.fail, 0);
}
