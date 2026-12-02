//! tools/seabench.mjs ported unchanged: the live sea (retuneSea / advanceSea / seaElevation, a ship stepped at its
//! position) and the weather drift. Every check as the JS states it.
//! `cargo test -p ngc-naval --test seabench -- --nocapture`

use ngc_core::jsmath;
use ngc_naval::seamotion::*;
use ngc_naval::seaweather::{SeaWeather, WEATHER};

struct Bench {
    pass: u32,
    fail: u32,
}
impl Bench {
    fn check(&mut self, ok: bool, name: &str, got: String, want: &str) {
        if ok {
            self.pass += 1
        } else {
            self.fail += 1
        }
        println!(
            "{}  {:<64} {}{}",
            if ok { "PASS" } else { "FAIL" },
            name,
            got,
            if want.is_empty() { String::new() } else { format!("   (want {want})") }
        );
    }
}
fn hs_of(sea: &Sea) -> f64 {
    4.0 * sea.comps().iter().fold(0.0, |s, c| s + c.a * c.a / 2.0).sqrt()
}

#[test]
fn seabench() {
    let mut b = Bench { pass: 0, fail: 0 };
    // 1. integer states are unchanged by the rewrite: Hs exact, 14 components; fractional states interpolate
    for ss in [3usize, 4, 5, 7] {
        let s = make_sea(ss as f64, -1.2, 11.0, 14, true);
        b.check(
            (hs_of(&s) - SEA_STATES[ss].hs).abs() < 1e-9 && s.comps().len() == 14,
            &format!("SS{ss}: discretised Hs = table"),
            format!("{:.3}", hs_of(&s)),
            "",
        );
    }
    {
        let s = make_sea(4.5, -1.2, 11.0, 14, true);
        let want = (SEA_STATES[4].hs + SEA_STATES[5].hs) / 2.0;
        b.check(
            (hs_of(&s) - want).abs() < 1e-9,
            "SS4.5: Hs halfway between SS4 and SS5",
            format!("{:.3}", hs_of(&s)),
            &format!("{want:.3}"),
        );
    }
    // 2. retuning keeps the running phases
    {
        let mut s = make_sea(4.0, -1.2, 11.0, 14, true);
        advance_sea(&mut s, 37.3);
        let ph: Vec<f64> = s.comps().iter().map(|c| c.ph).collect();
        let dir = s.dir;
        retune_sea(&mut s, 4.01, dir);
        b.check(
            s.comps().iter().enumerate().all(|(i, c)| c.ph == ph[i]),
            "retune keeps every component phase",
            "same".into(),
            "",
        );
        let e0 = sea_elevation(&s, 120.0, -80.0);
        let dir = s.dir;
        retune_sea(&mut s, 4.02, dir);
        let e1 = sea_elevation(&s, 120.0, -80.0);
        b.check(
            (e1 - e0).abs() < 0.05,
            "a small retune moves the surface only a little",
            format!("{:.4} m", (e1 - e0).abs()),
            "< 0.05",
        );
    }
    // 3. the game sea is the carrier's scale: a ship stepped AT ITS POSITION on the live sea moves exactly as the
    //    encounter-frequency integration does when both start from the same phases
    {
        let p = ALBATROSS;
        let mut sea = make_sea(5.0, 0.4, 11.0, 14, true);
        let mut a = ShipMotion::new(p, &sea, 3.0);
        let mut bm = ShipMotion::new(p, &sea, 3.0);
        let (u, yaw, dt) = (5.0, 1.1, 1.0 / 60.0);
        let (mut x, mut z, mut err, mut amp) = (30.0f64, -40.0f64, 0.0f64, 0.0f64);
        a.ph = sea.comps().iter().map(|c| c.ph - c.kg * (c.dx * x + c.dz * z)).collect();
        for _ in 0..60 * 60 {
            advance_sea(&mut sea, dt);
            x += -jsmath::sin(yaw) * u * dt;
            z += -jsmath::cos(yaw) * u * dt;
            a.step(&sea, dt, u, yaw, 0.0, None);
            bm.step(&sea, dt, u, yaw, 0.0, Some((x, z)));
            err = jsmath::max(err, jsmath::max((a.heave - bm.heave).abs(), (a.pitch - bm.pitch).abs() * 50.0));
            amp = jsmath::max(amp, bm.heave.abs());
        }
        b.check(
            err < 1e-3 && amp > 0.05,
            "ALBATROSS at 5 m/s: position phases == encounter integration (60 s)",
            format!("max diff {err:.1e} (heave amp {amp:.2} m)"),
            "< 1e-3",
        );
        b.check(
            (SEA_GAME_SCALE - p.scale).abs() < 1e-12,
            "the drawn sea uses the ALBATROSS scale",
            format!("{SEA_GAME_SCALE:.4}"),
            "",
        );
    }
    // 4. what the ship rides is what is drawn: a stationary small ship's heave tracks the surface at its position
    {
        let mut sea = make_sea(4.0, 0.0, 5.0, 14, true);
        let mut mo = ShipMotion::new(LEVIATHAN, &sea, 1.0);
        let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
        for i in 0..60 * 120 {
            advance_sea(&mut sea, 1.0 / 60.0);
            mo.step(&sea, 1.0 / 60.0, 0.0, 0.0, 0.0, Some((200.0, 300.0)));
            let e = sea_elevation(&sea, 200.0, 300.0) / SEA_GAME_SCALE;
            if i > 600 {
                sxy += e * mo.heave;
                sxx += e * e;
                syy += mo.heave * mo.heave;
            }
        }
        let r = sxy / (sxx * syy).sqrt();
        b.check(
            r > 0.5,
            "a ship at rest heaves with the surface drawn under it (correlation)",
            format!("{r:.2}"),
            "> 0.5",
        );
    }
    // 5. the weather: bounded, slow, reports changes; off = no change
    {
        let mut w = SeaWeather::new(4.0, 0.0, 9.0);
        w.set(4.0, Some(true));
        let (mut lo, mut hi, mut max_rate, mut msgs, mut prev, mut max_veer) =
            (9.0f64, -1.0f64, 0.0f64, 0, w.cur, 0.0f64);
        let mut t = 0.0;
        while t < 4.0 * 3600.0 {
            let o = w.step(0.5);
            if o.is_some_and(|o| o.msg.is_some()) {
                msgs += 1;
            }
            lo = jsmath::min(lo, w.cur);
            hi = jsmath::max(hi, w.cur);
            max_rate = jsmath::max(max_rate, (w.cur - prev).abs() / 0.5);
            prev = w.cur;
            max_veer = jsmath::max(max_veer, w.dir.abs());
            t += 0.5;
        }
        b.check(
            lo >= 2.0 - 1e-9 && hi <= 6.0 + 1e-9 && hi - lo > 1.0,
            "drift stays within 2 states of the choice and does move",
            format!("{lo:.2} .. {hi:.2}"),
            "2..6",
        );
        b.check(
            max_rate <= WEATHER.rate + 1e-9,
            "never faster than one state per 4 minutes",
            format!("{:.3} /min", max_rate * 60.0),
            "",
        );
        b.check(msgs > 2, "the feed hears about the sea getting up / easing", format!("{msgs} messages in 4 h"), "");
        b.check(
            max_veer <= WEATHER.veer + 1e-9,
            "the main direction veers at most 25 deg",
            format!("{:.1} deg", max_veer * 57.3),
            "",
        );
        let mut q = SeaWeather::new(5.0, 0.0, 9.0);
        q.set(5.0, Some(false));
        let mut moved = false;
        for _ in 0..3600 {
            if q.step(1.0).is_some() {
                moved = true;
            }
        }
        b.check(!moved && q.cur == 5.0, "drift off: the sea stays where it is set", format!("{}", q.cur), "");
    }
    println!("\n{} passed, {} failed", b.pass, b.fail);
    assert_eq!(b.fail, 0);
}
