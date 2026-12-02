#![recursion_limit = "512"]
//! tools/tankbench.mjs ported whole: the M60A3 and M113A2 against published figures (weight, ground pressure, static
//! ride, road speed and acceleration, range, reverse, gradients, side slope, steps, trenches, steering, soft ground,
//! fording and swimming), the M60A3's turret and stabiliser, the gun and ammunition, the game armour table, and the
//! state-hygiene checks. Every check is the bench's own; each prints its numbers as Node does.
//!
//! `cargo test -p ngc-ground --test tankbench -- --nocapture --test-threads 4`

mod common;

use common::tank::*;
use common::{Bench, fx};
use ngc_core::jsmath;
use ngc_ground::armor::ballistics::{GUN_ROUNDS, Hit, fire_table, round};
use ngc_ground::armor::m60a3::M60A3;
use ngc_ground::armor::m113::{M113, Seat};
use ngc_ground::armor::params::{m60a3, m113a2};
use ngc_ground::armor::testground::TestGround;
use ngc_ground::armor::trackfm::{Obstacle, ResetOpts, soil_of_name};
use ngc_ground::wheeled::vehiclefm::seeded_rnd;
use std::f64::consts::PI;

const D2R: f64 = PI / 180.0;

fn mobility(veh: &str, b: &mut Bench) {
    let p = if veh == "m113" { m113a2() } else { m60a3() };
    let name = if veh == "m113" { "M113A2" } else { "M60A3" };
    let m60 = veh == "m60";
    {
        let mut t = make(veh);
        let mut e = flat("paved");
        t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
        run(&mut t, &mut e, 3.0, |_, _| park(), go);
        let fm = t.fm();
        let w = fm.mass;
        let gp = w / (2.0 * p.track.width * 100.0 * fm.contact_len * 100.0);
        if m60 {
            b.check(
                &format!("{name} combat weight"),
                (w - 52617.0).abs() < 300.0,
                &format!("{} kg", fx(w, 0)),
                "52,617",
            );
            b.check(
                &format!("{name} ground pressure"),
                (gp - 0.852).abs() < 0.06,
                &format!("{} kg/cm2", fx(gp, 3)),
                "0.852",
            );
            b.check(
                &format!("{name} track contact length"),
                (fm.contact_len - 4.235).abs() < 0.08,
                &format!("{} m", fx(fm.contact_len, 3)),
                "4.235 m",
            );
        } else {
            b.check(
                &format!("{name} weight with 11 troops"),
                (w - 12388.0).abs() < 200.0,
                &format!("{} kg", fx(w, 0)),
                "12.3 t",
            );
            b.check(
                &format!("{name} ground pressure (loaded)"),
                (gp - 0.55).abs() < 0.07,
                &format!("{} kg/cm2", fx(gp, 3)),
                "0.55",
            );
            b.check(
                &format!("{name} track contact length"),
                (fm.contact_len - 2.67).abs() < 0.08,
                &format!("{} m", fx(fm.contact_len, 3)),
                "2.67 m",
            );
        }
        let sag = -fm.origin()[1];
        b.check(
            &format!("{name} static ride: settles on its springs"),
            sag.abs() < 0.03 && fm.out.pitch.abs() < 0.02,
            &format!("sag {} cm, pitch {} deg", fx(sag * 100.0, 1), fx(fm.out.pitch / D2R, 2)),
            "",
        );
    }
    {
        let mut t = make(veh);
        let mut e = flat("paved");
        t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
        run(&mut t, &mut e, 2.0, |_, _| park(), go);
        let (mut t32, mut vmax) = (None, 0.0);
        let mut range = low(veh);
        run(
            &mut t,
            &mut e,
            90.0,
            |t, _| {
                let v = t.fm().out.fwd * KMH;
                if m60 && v > 11.0 {
                    range = "H";
                }
                if !m60 {
                    range = "1-3";
                }
                In { throttle: Some(1.0), range: Some(range), park: Some(false), ..In::default() }
            },
            |t, tt, _| {
                let v = t.fm().out.fwd * KMH;
                if t32.is_none() && v >= 32.0 {
                    t32 = Some(tt);
                }
                vmax = jsmath::max(vmax, v);
                true
            },
        );
        let top = if m60 { 48.0 } else { 64.0 };
        b.check(
            &format!("{name} top speed, road"),
            (vmax - top).abs() < top * 0.06,
            &format!("{} km/h", fx(vmax, 1)),
            &format!("{top} km/h"),
        );
        let t32 = t32.unwrap_or(f64::NAN);
        if m60 {
            b.check(
                &format!("{name} 0-32 km/h (0-20 mph)"),
                t32 > 9.0 && t32 < 20.0,
                &format!("{} s", fx(t32, 1)),
                "~15-20 s",
            );
        } else {
            b.check(
                &format!("{name} 0-32 km/h (0-20 mph)"),
                t32 > 8.5 && t32 < 13.0,
                &format!("{} s", fx(t32, 1)),
                "11.0 s",
            );
        }
        let mut t2 = make(veh);
        let mut e2 = flat("dirt");
        t2.reset(0.0, 0.0, 0.0, Some(&mut e2), &r0());
        run(&mut t2, &mut e2, 2.0, |_, _| park(), go);
        let f0 = t2.fm().eng.fuel;
        let mut dist = 0.0;
        run(&mut t2, &mut e2, 300.0, speed_hold(30.0 / KMH, veh, 0.0), |t, _, _| {
            dist += t.fm().out.fwd * DT;
            true
        });
        let per_km = (f0 - t2.fm().eng.fuel) / (dist / 1000.0);
        let range_km = p.fuel_l.unwrap() / per_km;
        let publ = if m60 { [450.0, 500.0] } else { [480.0, 480.0] };
        b.check(
            &format!("{name} road range at 30 km/h"),
            range_km > publ[0] * 0.75 && range_km < publ[1] * 1.35,
            &format!("{} km ({} L/km)", fx(range_km, 0), fx(per_km, 2)),
            "",
        );
        let mut t3 = make(veh);
        let mut e3 = flat("paved");
        t3.reset(0.0, 0.0, 0.0, Some(&mut e3), &r0());
        run(&mut t3, &mut e3, 2.0, |_, _| park(), go);
        let mut vr = 0.0;
        run(
            &mut t3,
            &mut e3,
            40.0,
            |_, _| In { throttle: Some(1.0), range: Some("R"), park: Some(false), ..In::default() },
            |t, _, _| {
                vr = jsmath::min(vr, t.fm().out.fwd * KMH);
                true
            },
        );
        if m60 {
            b.check(
                &format!("{name} top speed, reverse"),
                (-vr - 16.0).abs() < 3.0,
                &format!("{} km/h", fx(-vr, 1)),
                "16 km/h",
            );
        } else {
            b.check(
                &format!("{name} top speed, reverse"),
                -vr > 8.0 && -vr < 25.0,
                &format!("{} km/h", fx(-vr, 1)),
                "10-20",
            );
        }
    }
    {
        let climb = |grade: f64| {
            let g = grade / 100.0;
            let mut e = env(move |_, z| if z < -6.0 { (-6.0 - z) * g } else { 0.0 }, "paved");
            let mut t = make(veh);
            t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
            run(&mut t, &mut e, 2.0, |_, _| park(), go);
            let mut up = 0.0;
            run(
                &mut t,
                &mut e,
                40.0,
                |_, _| In { throttle: Some(1.0), range: Some(low(veh)), park: Some(false), ..In::default() },
                |t, _, _| {
                    up = jsmath::max(up, t.fm().origin()[1]);
                    true
                },
            );
            (up, t.fm().out.fwd * KMH)
        };
        let (g60, g75) = (climb(60.0), climb(85.0));
        b.check(
            &format!("{name} climbs a 60 % gradient (concrete)"),
            g60.0 > 6.0 && g60.1 > 0.8,
            &format!("{} m up, {} km/h", fx(g60.0, 1), fx(g60.1, 1)),
            "60 %",
        );
        b.check(
            &format!("{name} stops short of an 85 % gradient"),
            g75.0 < 4.0,
            &format!("{} m up", fx(g75.0, 1)),
            "friction limit",
        );
        let g = 0.3;
        let mut es = env(move |x, _| x * g, "dirt");
        let mut t = make(veh);
        t.reset(0.0, 0.0, 0.0, Some(&mut es), &r0());
        run(&mut t, &mut es, 2.0, |_, _| park(), go);
        let x0 = t.fm().origin()[0];
        run(&mut t, &mut es, 30.0, |_, _| park(), go);
        let slide = (t.fm().origin()[0] - x0).abs();
        b.check(
            &format!("{name} parked across a 30 % side slope"),
            slide < 0.05 && t.fm().out.roll.abs() < 0.4,
            &format!("slid {} cm, roll {} deg", fx(slide * 100.0, 1), fx(t.fm().out.roll / D2R, 1)),
            "30 %",
        );
        let z0 = t.fm().origin()[2];
        run(&mut t, &mut es, 25.0, speed_hold(10.0 / KMH, veh, 0.0), go);
        let drift = (t.fm().origin()[0] - x0).abs();
        let dz = (t.fm().origin()[2] - z0).abs();
        b.check(
            &format!("{name} drives across a 30 % side slope"),
            dz > 50.0 && drift < 6.0,
            &format!("{} m along, {} m downhill", fx(dz, 0), fx(drift, 1)),
            "",
        );
        let step = |h: f64| {
            let mut e = env(move |_, z| if z < -8.0 { h } else { 0.0 }, "dirt");
            let mut t = make(veh);
            t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
            run(&mut t, &mut e, 2.0, |_, _| park(), go);
            run(&mut t, &mut e, 40.0, speed_hold(0.9, veh, 0.0), go);
            t.fm().origin()[1] > h - 0.2 && t.fm().origin()[2] < -14.0
        };
        let (ok_h, no_h) = if m60 { (0.91, 1.2) } else { (0.61, 0.85) };
        let s1 = step(ok_h);
        b.check(&format!("{name} climbs a {ok_h} m vertical step"), s1, if s1 { "climbs" } else { "stuck" }, "");
        let s2 = step(no_h);
        b.check(&format!("{name} cannot climb {no_h} m"), !s2, if s2 { "climbs" } else { "stuck" }, "");
        let trench = |w: f64| {
            let mut e = env(move |_, z| if z < -8.0 && z > -8.0 - w { -2.5 } else { 0.0 }, "dirt");
            let mut t = make(veh);
            t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
            run(&mut t, &mut e, 2.0, |_, _| park(), go);
            run(&mut t, &mut e, 40.0, speed_hold(1.0, veh, 0.0), go);
            t.fm().origin()[2] < -10.0 - w && t.fm().origin()[1] > -0.3
        };
        let (ok_w, no_w) = if m60 { (2.59, 4.2) } else { (1.68, 3.0) };
        let c1 = trench(ok_w);
        b.check(
            &format!("{name} crosses a {ok_w} m trench at a crawl"),
            c1,
            if c1 { "crosses" } else { "stuck / falls in" },
            "",
        );
        let c2 = trench(no_w);
        b.check(&format!("{name} cannot cross {no_w} m at a crawl"), !c2, if c2 { "crosses" } else { "falls in" }, "");
    }
    {
        let mut t = make(veh);
        let mut e = flat("dirt");
        t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
        run(&mut t, &mut e, 2.0, |_, _| park(), go);
        if m60 {
            let mut yr = 0.0;
            run(
                &mut t,
                &mut e,
                12.0,
                |_, _| In {
                    throttle: Some(1.0),
                    steer: Some(1.0),
                    range: Some("N"),
                    park: Some(false),
                    ..In::default()
                },
                |t, tt, _| {
                    if tt > 6.0 {
                        yr = jsmath::max(yr, t.fm().out.yaw_rate.abs());
                    }
                    true
                },
            );
            let o = t.fm().origin();
            let drift = jsmath::hypot2(o[0], o[2]);
            b.check(
                &format!("{name} pivot turn in neutral (dirt)"),
                yr / D2R > 15.0 && yr / D2R < 60.0 && drift < 2.5,
                &format!("{} deg/s, centre drift {} m", fx(yr / D2R, 1), fx(drift, 2)),
                "",
            );
        } else {
            let (mut v, mut yr) = (0.0, 0.0);
            run(
                &mut t,
                &mut e,
                15.0,
                |_, _| In {
                    throttle: Some(0.7),
                    steer: Some(1.0),
                    range: Some("1"),
                    park: Some(false),
                    ..In::default()
                },
                |t, tt, _| {
                    if tt > 8.0 {
                        v = t.fm().out.fwd;
                        yr = t.fm().out.yaw_rate.abs();
                    }
                    true
                },
            );
            let d = 2.0 * v / yr;
            b.check(
                &format!("{name} minimum turning circle (1st, full lateral)"),
                (d - 7.9).abs() < 1.6,
                &format!("{} m diameter", fx(d, 1)),
                "7.9 m",
            );
            let mut t2 = make(veh);
            t2.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
            run(&mut t2, &mut e, 2.0, |_, _| park(), go);
            let mut yr2 = 0.0;
            run(
                &mut t2,
                &mut e,
                6.0,
                |_, _| In {
                    throttle: Some(1.0),
                    steer: Some(1.0),
                    range: Some("N"),
                    park: Some(false),
                    ..In::default()
                },
                |t, _, _| {
                    yr2 = jsmath::max(yr2, t.fm().out.yaw_rate.abs());
                    true
                },
            );
            b.check(
                &format!("{name} cannot pivot (controlled differential)"),
                yr2 / D2R < 2.0,
                &format!("{} deg/s in neutral", fx(yr2 / D2R, 2)),
                "",
            );
        }
    }
    {
        let mut t = make(veh);
        let mut e = flat("dirt");
        t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
        run(&mut t, &mut e, 2.0, |_, _| park(), go);
        let (vs, st) = if m60 { (40.0, 0.5) } else { (50.0, 0.25) };
        run(&mut t, &mut e, 40.0, speed_hold(vs / KMH, veh, 0.0), go);
        let mut thrown = false;
        let mut sh = speed_hold(vs / KMH, veh, 0.0);
        run(
            &mut t,
            &mut e,
            6.0,
            |t, tt| In { range: Some(if m60 { "H" } else { "1-3" }), steer: Some(st), ..sh(t, tt) },
            |_, _, ev| {
                if ev.iter().any(|e| e.ty == "thrown") {
                    thrown = true;
                }
                true
            },
        );
        let r = (t.fm().out.fwd / t.fm().out.yaw_rate).abs();
        b.check(
            &format!("{name} part steer ({st}) at {vs} km/h"),
            r > 15.0 && r < 200.0 && !thrown,
            &format!(
                "radius {} m at {} km/h{}",
                fx(r, 0),
                fx(t.fm().out.fwd * KMH, 0),
                if thrown { ", THREW A TRACK" } else { "" }
            ),
            "",
        );
    }
    for s in ["grass", "sand", "mud", "bog"] {
        let mut t = make(veh);
        let mut e = flat(s);
        t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
        run(&mut t, &mut e, 2.0, |_, _| park(), go);
        let mut vmax = 0.0;
        run(
            &mut t,
            &mut e,
            60.0,
            |t, _| In {
                throttle: Some(1.0),
                range: Some(if m60 { if t.fm().out.fwd * KMH > 11.0 { "H" } else { "L" } } else { "1-3" }),
                park: Some(false),
                ..In::default()
            },
            |t, _, _| {
                vmax = jsmath::max(vmax, t.fm().out.fwd * KMH);
                true
            },
        );
        let want = match s {
            "grass" => [25.0, 64.0],
            "sand" => [20.0, 64.0],
            "mud" => [5.0, 40.0],
            _ => [0.0, 3.0],
        };
        b.check(
            &format!("{name} on {s}: top speed / sinkage"),
            vmax >= want[0] && vmax <= want[1],
            &format!(
                "{} km/h, sink {} cm{}",
                fx(vmax, 1),
                fx(t.fm().sink[0] * 100.0, 0),
                if t.fm().state.bellied { ", BELLIED" } else { "" }
            ),
            &format!("{}-{} km/h", want[0], want[1]),
        );
    }
    if m60 {
        let ford = |d: f64| {
            let mut e = env(
                move |_, z| -jsmath::max(0.0, jsmath::min(jsmath::min(d, (-10.0 - z) * 0.25), (z + 50.0) * 0.25)),
                "sand",
            );
            e.water = Some(Some(0.0));
            let mut t = make(veh);
            t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
            run(&mut t, &mut e, 2.0, |_, _| park(), go);
            run(&mut t, &mut e, 70.0, speed_hold(1.5, veh, 0.0), go);
            (t.fm().origin()[2] < -52.0, t.fm().eng.flooded)
        };
        let (f12, f16) = (ford(1.2), ford(1.6));
        b.check(
            &format!("{name} fords 1.2 m unprepared"),
            f12.0 && !f12.1,
            if f12.1 {
                "engine flooded"
            } else if f12.0 {
                "through, engine dry"
            } else {
                "stuck"
            },
            "1.22 m",
        );
        b.check(&format!("{name} floods its engine at 1.6 m"), f16.1, if f16.1 { "engine flooded" } else { "dry" }, "");
    } else {
        let lake = || {
            let mut e = env(|_, z| if z > -5.0 { 0.6 } else { jsmath::max(-4.0, 0.6 - (-5.0 - z) * 0.3) }, "sand");
            e.water = Some(Some(0.0));
            e
        };
        let mut l = lake();
        let mut t = M113::new(None, None, None);
        t.reset(0.0, 0.0, 0.0, Some(&mut l), &r0(), false, true, true);
        let mut v = V::M113(Box::new(t));
        v.step(&mut l, &In { vane: Some(true), pumps: Some(true), ..In::default() });
        let (mut vs, mut afloat_t) = (0.0, 0.0);
        run(
            &mut v,
            &mut l,
            120.0,
            |t, _| {
                let af = t.fm().water.afloat;
                In {
                    throttle: Some(if af { 1.0 } else { 0.35 }),
                    range: Some(if af { "1-2" } else { "1" }),
                    park: Some(false),
                    vane: Some(true),
                    pumps: Some(true),
                    ..In::default()
                }
            },
            |t, _, _| {
                if t.fm().water.afloat {
                    afloat_t += DT;
                    if afloat_t > 40.0 {
                        vs = t.fm().out.fwd * KMH;
                    }
                }
                true
            },
        );
        let fb = 1.85 - (0.0 - v.fm().origin()[1]);
        b.check(
            &format!("{name} swims (track propulsion)"),
            (vs - 5.8).abs() < 0.8,
            &format!("{} km/h", fx(vs, 2)),
            "5.8 km/h",
        );
        b.check(
            &format!("{name} freeboard afloat"),
            fb > 0.2 && fb < 0.5 && !v.fm().eng.flooded,
            &format!("{} cm, inside {} m3", fx(fb * 100.0, 0), fx(v.fm().water.inside, 2)),
            "~0.3-0.4 m",
        );
        let mut l2 = lake();
        let mut t2 = make(veh);
        t2.reset(0.0, 0.0, 0.0, Some(&mut l2), &r0());
        let mut sank = false;
        run(
            &mut t2,
            &mut l2,
            120.0,
            |_, _| In { throttle: Some(0.35), range: Some("1"), park: Some(false), ..In::default() },
            |t, _, _| {
                if t.fm().origin()[1] < -3.0 {
                    sank = true;
                }
                true
            },
        );
        b.check(
            &format!("{name} without vane and pumps: swamps"),
            sank || t2.fm().eng.flooded,
            &format!(
                "{}{} m3 inside{}",
                if t2.fm().eng.flooded { "engine flooded, " } else { "" },
                fx(t2.fm().water.inside, 1),
                if sank { ", on the bottom" } else { "" }
            ),
            "",
        );
    }
}

#[test]
fn m60_mobility() {
    let mut b = Bench::new();
    mobility("m60", &mut b);
    b.done();
}
#[test]
fn m113_mobility() {
    let mut b = Bench::new();
    mobility("m113", &mut b);
    b.done();
}

#[test]
fn turret() {
    let mut b = Bench::new();
    let mut tg = TestGround::new();
    let mut t = make("m60");
    t.reset(0.0, 40.0, 0.0, Some(&mut tg), &r0());
    run(&mut t, &mut tg, 1.0, |_, _| park(), go);
    let los = |v: &V| if let V::M60(t) = v { (t.los_az, t.los_el, t.el) } else { unreachable!() };
    let (mut a, mut prev, mut t360) = (0.0, los(&t).0, None);
    run(
        &mut t,
        &mut tg,
        30.0,
        |_, _| In { trav: 1.0, park: Some(true), ..In::default() },
        |v, tt, _| {
            let mut d = prev - los(v).0;
            d = jsmath::atan2(jsmath::sin(d), jsmath::cos(d));
            a += d;
            prev = los(v).0;
            if a >= 2.0 * PI && t360.is_none() {
                t360 = Some(tt);
                return false;
            }
            true
        },
    );
    let t360 = t360.unwrap_or(f64::NAN);
    b.check("M60A3 360 deg traverse (hydraulic)", (t360 - 16.0).abs() < 1.2, &format!("{} s", fx(t360, 1)), "16 s");
    let el0 = los(&t).1;
    let mut t_el = None;
    run(
        &mut t,
        &mut tg,
        10.0,
        |_, _| In { elev: 1.0, park: Some(true), ..In::default() },
        |v, tt, _| {
            if los(v).1 - el0 >= 10.0 * D2R && t_el.is_none() {
                t_el = Some(tt);
                return false;
            }
            true
        },
    );
    let t_el = t_el.unwrap_or(f64::NAN);
    b.check(
        "M60A3 elevation rate",
        (10.0 / t_el - 4.0).abs() < 0.5,
        &format!("{} deg/s", fx(10.0 / t_el, 2)),
        "4 deg/s",
    );
    run(&mut t, &mut tg, 8.0, |_, _| In { elev: 1.0, park: Some(true), ..In::default() }, go);
    let el_max = los(&t).2 / D2R;
    run(&mut t, &mut tg, 12.0, |_, _| In { elev: -1.0, park: Some(true), ..In::default() }, go);
    let el_min = los(&t).2 / D2R;
    b.check(
        "M60A3 elevation limits",
        (el_max - 20.0).abs() < 0.6 && (el_min + 10.0).abs() < 0.6,
        &format!("{} / {} deg", fx(el_max, 1), fx(el_min, 1)),
        "+20 / -10",
    );
    let mut t2 = make("m60");
    t2.reset(0.0, 40.0, 0.0, Some(&mut tg), &r0());
    run(&mut t2, &mut tg, 2.0, |_, _| In { park: Some(true), power: Some(false), ..In::default() }, go);
    let a0 = los(&t2).0;
    run(&mut t2, &mut tg, 5.0, |_, _| In { trav: 1.0, park: Some(true), power: Some(false), ..In::default() }, go);
    let manual = (los(&t2).0 - a0).abs() / 5.0 / D2R;
    {
        let mut c = M60A3::new(None, None, seeded_rnd(3));
        let mut e2 = flat("paved");
        c.reset(0.0, 0.0, 0.0, Some(&mut e2), &r0(), true);
        let mut c = V::M60(Box::new(c));
        run(&mut c, &mut e2, 3.0, |_, _| In { starter: true, park: Some(true), ..In::default() }, go);
        let dead_start = !c.fm().eng.running;
        let mut t_run = None;
        run(
            &mut c,
            &mut e2,
            10.0,
            |t, _| In { master: Some(true), starter: !t.fm().eng.running, park: Some(true), ..In::default() },
            |t, tt, _| {
                if t_run.is_none() && t.fm().eng.running && t.fm().eng.w * 9.549 > 600.0 {
                    t_run = Some(tt);
                }
                true
            },
        );
        let mode = |v: &V| if let V::M60(t) = v { t.stab_mode } else { "" };
        let before = mode(&c);
        run(
            &mut c,
            &mut e2,
            5.0,
            |_, _| In { master: Some(true), power: Some(true), park: Some(true), ..In::default() },
            go,
        );
        let run_up = mode(&c);
        run(
            &mut c,
            &mut e2,
            20.0,
            |_, _| In { master: Some(true), power: Some(true), park: Some(true), ..In::default() },
            go,
        );
        let tr = t_run.unwrap_or(f64::NAN);
        b.check(
            "M60A3 start-up: MASTER, START, turret POWER, gyros",
            dead_start
                && t_run.is_some()
                && tr < 6.0
                && before == "MANUAL"
                && run_up == "STAB RUN-UP"
                && mode(&c) == "STAB",
            &format!(
                "no master: {}; runs after {} s; {before} -> {run_up} -> {}",
                if dead_start { "dead" } else { "RAN" },
                fx(tr, 1),
                mode(&c)
            ),
            "",
        );
    }
    b.check(
        "M60A3 manual traverse (handwheel)",
        manual > 1.0 && manual < 4.0,
        &format!("{} deg/s", fx(manual, 2)),
        "slow",
    );
    let wander = |stab: bool| {
        let mut tg = TestGround::new();
        let mut t = make("m60");
        t.reset(150.0, 100.0, 0.0, Some(&mut tg), &r0());
        run(&mut t, &mut tg, 2.0, |_, _| In { park: Some(true), stab: Some(stab), ..In::default() }, go);
        let (mut az, mut el) = (Vec::new(), Vec::new());
        let mut sh = speed_hold(25.0 / KMH, "m60", 0.0);
        run(
            &mut t,
            &mut tg,
            30.0,
            |t, tt| In { stab: Some(stab), ..sh(t, tt) },
            |v, tt, _| {
                if tt > 10.0 {
                    if let V::M60(t) = v {
                        let d = t.sight_dir();
                        az.push(jsmath::atan2(-d[0], -d[2]));
                        el.push(jsmath::asin(d[1]));
                    }
                }
                true
            },
        );
        let hp = |a: &[f64]| -> Vec<f64> {
            (0..a.len())
                .map(|i| {
                    let lo = i.saturating_sub(30);
                    let hi = (i + 30).min(a.len());
                    let mut s = 0.0;
                    for y in &a[lo..hi] {
                        s += y;
                    }
                    a[i] - s / ((a.len().min(i + 30) - lo) as f64)
                })
                .collect()
        };
        let rms = |a: &[f64]| {
            let mut s = 0.0;
            for x in a {
                s += x * x;
            }
            (s / a.len() as f64).sqrt()
        };
        (rms(&hp(&az)) * 1000.0, rms(&hp(&el)) * 1000.0, t.fm().out.fwd * KMH)
    };
    let (on, off) = (wander(true), wander(false));
    b.check(
        "M60A3 sight jitter on the move, stab ON",
        on.1 < 4.0 && on.0 < 2.0,
        &format!("el {} az {} mrad at {} km/h", fx(on.1, 2), fx(on.0, 2), fx(on.2, 0)),
        "< 4 mrad",
    );
    b.check(
        "M60A3 stabiliser effect (off / on)",
        off.1 / on.1 > 5.0,
        &format!("x{} (off {} mrad)", fx(off.1 / on.1, 1), fx(off.1, 1)),
        "",
    );
    b.done();
}

#[test]
fn gun() {
    let mut b = Bench::new();
    for (id, mv) in [("M735", 1501.0), ("M456", 1173.0), ("M393", 732.0)] {
        let r = round(id);
        let tab = fire_table(id);
        let (a, c) = (tab.at(1000.0), tab.at(2000.0));
        b.check(
            &format!("{} muzzle velocity", r.name),
            (r.mv - mv).abs() < 2.0,
            &format!("{} m/s; ToF {} / {} s", r.mv, fx(a.tof, 2), fx(c.tof, 2)),
            "",
        );
    }
    let _ = GUN_ROUNDS;
    let tab = fire_table("M735");
    b.check(
        "M21 table: superelevation rises with range",
        tab.at(500.0).el < tab.at(1500.0).el && tab.at(1500.0).el < tab.at(3000.0).el,
        &format!("{} mrad at 1500 m", fx(tab.at(1500.0).el * 1000.0, 2)),
        "monotonic",
    );
    let mut tg = TestGround::new();
    let mut t = M60A3::new(None, None, seeded_rnd(3));
    t.reset(0.0, 40.0, 0.0, Some(&mut tg), &r0(), false);
    let mut v = V::M60(Box::new(t));
    let mut times = Vec::new();
    let mut last: Option<f64> = None;
    run(
        &mut v,
        &mut tg,
        40.0,
        |_, _| In { fire: true, park: Some(true), ..In::default() },
        |_, tt, ev| {
            for e in ev {
                if e.ty == "shot"
                    && e.x.iter().any(|(k, val)| {
                        *k == "weapon" && *val == ngc_ground::wheeled::vehiclefm::EvVal::Str("main".into())
                    })
                {
                    if let Some(l) = last {
                        times.push(tt - l);
                    }
                    last = Some(tt);
                }
            }
            true
        },
    );
    let mut s = 0.0;
    for x in &times {
        s += x;
    }
    let mean = s / times.len() as f64;
    b.check(
        "Loader: rounds from the ready rack",
        mean > 6.0 && mean < 9.5,
        &format!("{} s per round ({} fired)", fx(mean, 1), times.len() + 1),
        "~6-8 rounds/min",
    );
    let V::M60(t) = &v else { unreachable!() };
    let in_gun = if t.gun.state != "empty" { 1.0 } else { 0.0 };
    b.check(
        "Stowage: 63 rounds",
        t.ammo_total() + t.gun.fired + in_gun == 63.0,
        &format!(
            "{} left + {} fired{}",
            t.ammo_total(),
            t.gun.fired,
            if in_gun > 0.0 { " + 1 in the gun" } else { "" }
        ),
        "63",
    );
    let zone = |o: [f64; 3], d: [f64; 3], r: &str, range: f64| {
        let mut t = M60A3::new(None, None, seeded_rnd(3));
        t.reset(0.0, 0.0, 0.0, None, &r0(), false);
        t.hit(&Hit { round: round(r), range, o, d }).0
    };
    let front = zone([0.0, 1.3, -10.0], [0.0, 0.0, 1.0], "M735", 1500.0);
    let side = zone([-6.0, 1.0, -1.2], [1.0, 0.0, 0.0], "M456", 1500.0);
    let roof = zone([0.0, 6.0, 1.8], [0.0, -1.0, 0.0], "M2AP", 300.0);
    println!(
        "      game table: M735 vs glacis {} (eff {} / pen {} mm); M456 vs side {}; .50 vs engine deck {}",
        front.result,
        fx(front.eff, 0),
        fx(front.pen, 0),
        side.result,
        roof.result
    );
    b.check(
        "Game armour table: sabot defeats the M60 glacis at 1500 m",
        front.result == "perforated",
        front.result,
        "",
    );
    b.check("Game armour table: .50 does not defeat the M60 deck", roof.result != "perforated", roof.result, "");
    let mut m = M113::new(None, None, None);
    m.reset(0.0, 0.0, 0.0, None, &r0(), false, false, false);
    let s50 = m.hit(&Hit { round: round("M2AP"), range: 100.0, o: [-5.0, 1.3, 0.0], d: [1.0, 0.0, 0.0] }).0;
    let s762 = m.hit(&Hit { round: round("M80"), range: 100.0, o: [-5.0, 1.3, 0.0], d: [1.0, 0.0, 0.0] }).0;
    b.check(
        "Game armour table: M113 side stops 7.62, not .50 AP at 100 m",
        s762.result != "perforated" && s50.result == "perforated",
        &format!("7.62 {}, .50 {}", s762.result, s50.result),
        "",
    );
    b.done();
}

#[test]
fn hygiene() {
    let mut b = Bench::new();
    {
        let mut deep = env(|_, z| if z < -8.0 { -2.0 } else { 0.0 }, "dirt");
        deep.water = Some(Some(0.0));
        let mut t = make("m60");
        t.reset(0.0, 0.0, 0.0, Some(&mut deep), &r0());
        run(&mut t, &mut deep, 25.0, speed_hold(1.5, "m60", 0.0), go);
        let flooded1 = t.fm().eng.flooded;
        let mut puddle = env(|_, z| if z < -8.0 { -0.3 } else { 0.0 }, "dirt");
        puddle.water = Some(Some(0.0));
        t.reset(0.0, 0.0, 0.0, Some(&mut puddle), &r0());
        let mut ev2 = false;
        run(&mut t, &mut puddle, 15.0, speed_hold(1.5, "m60", 0.0), |_, _, ev| {
            if ev.iter().any(|e| e.ty == "flooded") {
                ev2 = true;
            }
            true
        });
        b.check(
            "Reset after flooding: a puddle does not re-flood",
            flooded1 && !ev2 && !t.fm().eng.flooded,
            &format!(
                "first {}, then {}",
                if flooded1 { "flooded" } else { "dry" },
                if ev2 { "FLOODED again" } else { "dry" }
            ),
            "",
        );
    }
    {
        let mut e = flat("dirt");
        let mut t = make("m60");
        let mut n = 0;
        for _ in 0..2 {
            t.reset(0.0, 0.0, 0.0, Some(&mut e), &ResetOpts { drop: Some(1.5), ..r0() });
            run(
                &mut t,
                &mut e,
                2.0,
                |_, _| park(),
                |_, _, ev| {
                    n += ev.iter().filter(|e| e.ty == "impact").count();
                    true
                },
            );
        }
        b.check("Impact events after a reset", n == 2, &format!("{n} impacts from 2 drops"), "2");
    }
    {
        let mut e = flat("paved");
        let (mut a, mut c) = (make("m60"), make("m60"));
        a.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
        c.reset(20.0, 0.0, 0.0, Some(&mut e), &r0());
        run(&mut a, &mut e, 3.0, |_, _| In { trav: 1.0, park: Some(true), ..In::default() }, go);
        run(&mut c, &mut e, 0.5, |_, _| park(), go);
        let pa = a.fm().contacts.iter().find(|c| c.name == "muzzle").unwrap().b;
        let pb = c.fm().contacts.iter().find(|c| c.name == "muzzle").unwrap().b;
        b.check(
            "Two tanks: separate gun muzzle probes",
            (pa[0] - pb[0]).abs() > 1.0,
            &format!("A x {}, B x {}", fx(pa[0], 2), fx(pb[0], 2)),
            "",
        );
    }
    {
        let mut e = E { h: Box::new(|_, _| 0.0), surf: None, water: Some(None), obstacles: None };
        let mut t = make("m113");
        t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
        run(&mut t, &mut e, 1.0, |_, _| park(), go);
        let mut e2 = E { h: Box::new(|_, _| 0.0), surf: None, water: Some(Some(f64::NAN)), obstacles: None };
        let mut t2 = make("m113");
        t2.reset(0.0, 0.0, 0.0, Some(&mut e2), &r0());
        run(&mut t2, &mut e2, 1.0, |_, _| park(), go);
        b.check(
            "env.water null / undefined = dry",
            t.fm().water.depth == 0.0 && t2.fm().water.depth == 0.0 && t2.fm().pos[1].is_finite(),
            &format!("depth {} / {}", t.fm().water.depth, t2.fm().water.depth),
            "0",
        );
    }
    {
        let mut e = flat("paved");
        let mut v = make("m113");
        v.reset(0.0, 0.0, 0.0, Some(&mut e), &ResetOpts { speed: Some(10.0), range: Some("1-3"), ..r0() });
        run(
            &mut v,
            &mut e,
            1.0,
            |_, _| In { throttle: Some(0.5), range: Some("1-3"), park: Some(false), ..In::default() },
            go,
        );
        b.check(
            "M113 reset at speed in 1-3",
            v.fm().turb.is_finite() && v.fm().eng.w.is_finite() && v.fm().out.fwd > 5.0,
            &format!("v {} km/h", fx(v.fm().out.fwd * KMH, 1)),
            "no NaN",
        );
        let m0 = v.fm().mass;
        run(
            &mut v,
            &mut e,
            12.0,
            |_, _| In { ramp: Some(true), park: Some(true), throttle: Some(0.0), ..In::default() },
            go,
        );
        run(&mut v, &mut e, 0.2, |_, _| In { dismount: Some(Seat::All), park: Some(true), ..In::default() }, go);
        run(&mut v, &mut e, 0.2, |_, _| park(), go);
        b.check(
            "M113 mass follows the troops",
            m0 - v.fm().mass > 1000.0,
            &format!("{} -> {} kg", fx(m0, 0), fx(v.fm().mass, 0)),
            "",
        );
    }
    {
        let tree = Obstacle {
            cyl: true,
            x: 0.0,
            z: -12.0,
            r: 0.25,
            hx: 0.0,
            hz: 0.0,
            yaw: 0.0,
            top: 9.0,
            id: "oak".into(),
            break_n: Some(2e5),
        };
        let mut e = E {
            h: Box::new(|_, _| 0.0),
            surf: Some(soil_of_name("dirt")),
            water: None,
            obstacles: Some(Box::new(move || vec![tree.clone()])),
        };
        let mut t = make("m60");
        t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
        let mut n = 0;
        run(&mut t, &mut e, 15.0, speed_hold(2.5, "m60", 0.0), |_, _, ev| {
            n += ev.iter().filter(|e| e.ty == "knockdown").count();
            true
        });
        b.check(
            "Knockdown once (host returns copies)",
            n == 1 && t.fm().origin()[2] < -16.0,
            &format!("{n} knockdown, z {}", fx(t.fm().origin()[2], 1)),
            "1",
        );
    }
    b.done();
}
