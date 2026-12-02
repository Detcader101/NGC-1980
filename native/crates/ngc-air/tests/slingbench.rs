//! tools/slingbench.mjs ported: the sling load (ngc_air::airlift::sling) on its own and under the UH-1H flight model
//! through its `env.ext` hook, flown by tools/hueypilot.mjs's autopilot (tests/hueypilot). Not ported here: the AI ferry
//! (it flies units/commander/heliai.js, another domain's). The C-130 heavy drop section flies ngc_air::airlift::heavydrop.
//! `cargo test -p ngc-air --test slingbench -- --nocapture`

mod hueypilot;

use hueypilot::*;
use ngc_air::airlift::sling::{
    CH46E_HOOK, G, LB, Load, RHO, Sling, SlingEnv, SlingHook, UH1H_HOOK, coupled_period, downwash_at, hook_check,
    hook_world, load,
};
use ngc_air::huey::{Env, HueySim, uh1h as U};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::cell::Cell;
use std::f64::consts::PI as PIF;

const H: f64 = 1.0 / 240.0;
const KT: f64 = 1.94384;

struct Table {
    pass: usize,
    fail: Vec<String>,
}
impl Table {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        let w = if want.is_empty() { String::new() } else { format!("   (want {want})") };
        println!("{}  {name:<58} {got}{w}", if ok { "PASS" } else { "FAIL" });
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
}
fn flat_env<'a>(g: &'a dyn Fn(f64, f64) -> f64) -> SlingEnv<'a> {
    SlingEnv {
        ground: g,
        water: Some(&|_, _| false),
        wind: None,
        wash: 0.0,
        hook_yaw: None,
        limit: None,
        ult: None,
        free: false,
    }
}

/// a load hanging from a hook held still, released at an angle: zero crossings give the period
fn swing_test(l: Load, deg0: f64, secs: f64) -> (f64, Vec<f64>, Sling) {
    let mut s = Sling::new(l);
    let hp = [0.0, 100.0, 0.0];
    let a = deg0 * PIF / 180.0;
    let ls = s.l * (1.0 + 0.08 * l.strop / s.l);
    s.p = [m::sin(a) * ls, 100.0 - m::cos(a) * ls, 0.0];
    let (mut xs, mut amp) = (Vec::new(), Vec::new());
    let (mut last, mut t, mut peak) = (s.p[0], 0.0, 0.0f64);
    let g = |_: f64, _: f64| -50.0;
    let env = flat_env(&g);
    while t < secs {
        s.step(H, hp, [0.0; 3], &env);
        if last < 0.0 && s.p[0] >= 0.0 {
            xs.push(t);
        }
        peak = m::max(peak, s.p[0].abs());
        if last < 0.0 && s.p[0] >= 0.0 {
            amp.push(peak);
            peak = 0.0;
        }
        last = s.p[0];
        t += H;
    }
    let tt = if xs.len() > 2 { (xs[xs.len() - 1] - xs[0]) / (xs.len() - 1) as f64 } else { 0.0 };
    (tt, amp, s)
}

fn sling_alone(tb: &mut Table) {
    println!("--- the pendant: pendulum, bounce, tension ---");
    for ty in ["m151", "m35"] {
        let l = load(ty).unwrap();
        let (tt, _, s) = swing_test(l, 5.0, 60.0);
        let t0 = 2.0 * PIF * ((s.l + 0.08 * l.strop) / G).sqrt();
        tb.check(
            &format!("{}: pendulum period (hook fixed, 5° swing)", l.label),
            (tt - t0).abs() / t0 < 0.03,
            format!("{tt:.2} s (L {:.1} m)", s.l),
            &format!("2π√(L/g) = {t0:.2} s"),
        );
    }
    {
        let mut rows = Vec::new();
        for strop in [1.5, 3.0, 4.5, 6.0, 9.0] {
            let spec = Load { strop, ..load("m151").unwrap() };
            let (tt, _, s) = swing_test(spec, 5.0, 80.0);
            let l = s.l + 0.08 * strop;
            rows.push((strop, l, tt, 2.0 * PIF * (l / G).sqrt()));
        }
        let worst = rows.iter().map(|r| (r.2 - r.3).abs() / r.3).fold(f64::MIN, f64::max);
        tb.check(
            "M151A2: swing period vs pendant length (1.5 / 3 / 4.5 / 6 / 9 m)",
            worst < 0.03,
            rows.iter().map(|r| format!("{} m: {:.2} s", r.0, r.2)).collect::<Vec<_>>().join(", "),
            "2π√(L/g) each, within 3 %",
        );
        let ratio = rows[4].2 / rows[0].2;
        let want = (rows[4].1 / rows[0].1).sqrt();
        tb.check(
            "...the period grows as √L (9 m vs 1.5 m pendant)",
            (ratio / want - 1.0).abs() < 0.03,
            format!("x{ratio:.2}"),
            &format!("x{want:.2}"),
        );
    }
    {
        let (_, amp, _) = swing_test(load("m151").unwrap(), 10.0, 70.0);
        let a0 = amp[1];
        let a10 = amp[11.min(amp.len() - 1)];
        let ratio = a10 / a0;
        tb.check(
            "M151A2: swing damping in still air (10 cycles)",
            ratio > 0.55 && ratio < 0.99,
            format!("amplitude {:.0} % after 10 cycles", ratio * 100.0),
            "lightly damped: drag only (pilots must damp it)",
        );
        let l = load("m151").unwrap();
        let mut s = Sling::new(l);
        let hp = [0.0, 50.0, 0.0];
        s.p[1] = 50.0 - s.l - 0.3;
        let g = |_: f64, _: f64| -50.0;
        let env = flat_env(&g);
        let mut t = 0.0;
        while t < 15.0 {
            s.step(H, hp, [0.0; 3], &env);
            t += H;
        }
        let stretch = (50.0 - s.p[1] - s.l) / l.strop;
        tb.check(
            "hanging still: tension 1.00 g, pendant stretch ~8 %",
            (s.tg - 1.0).abs() < 0.01 && (stretch - 0.08).abs() < 0.005,
            format!("{:.3} g, {:.1} %", s.tg, stretch * 100.0),
            "1 g; nylon 8-12 % at working load",
        );
        s.v[1] = -0.6;
        let (mut last, mut t0, mut n, mut first) = (0.0, 0.0, 0, 0.0);
        let mut t = 0.0;
        while t < 8.0 {
            s.step(H, hp, [0.0; 3], &env);
            let y = s.p[1] - (50.0 - s.l - 0.08 * 3.0);
            if last < 0.0 && y >= 0.0 {
                if n == 0 {
                    first = t;
                }
                n += 1;
                t0 = t;
            }
            last = y;
            t += H;
        }
        let f = (n - 1) as f64 / (t0 - first);
        tb.check(
            "vertical bounce mode (pendant stretch)",
            f > 0.8 && f < 1.3,
            format!("{f:.2} Hz"),
            "~1 Hz (√(g / 0.08 L) / 2π)",
        );
    }
    {
        // the coupled pendulum: a free "helicopter" (point mass M, thrust = (M + m) g straight up) and the load
        let l = load("m151").unwrap();
        let mut s = Sling::new(l);
        let bm = 3700.0;
        let (mut hp, mut hv) = ([0.0, 100.0, 0.0], [0.0; 3]);
        let a = 4.0 * PIF / 180.0;
        let ls = s.l + 0.08 * l.strop;
        s.p[0] = m::sin(a) * ls;
        s.p[1] = 100.0 - m::cos(a) * ls;
        let g = |_: f64, _: f64| -50.0;
        let env = flat_env(&g);
        let (mut last, mut xs) = (0.0, Vec::new());
        let mut t = 0.0;
        while t < 60.0 {
            let f = s.step(H, hp, hv, &env);
            hv[0] += f[0] / bm * H;
            hv[1] += (f[1] + s.m * G) / bm * H;
            hv[2] += f[2] / bm * H;
            hp[0] += hv[0] * H;
            hp[1] += hv[1] * H;
            hp[2] += hv[2] * H;
            let x = s.p[0] - hp[0];
            if last < 0.0 && x >= 0.0 {
                xs.push(t);
            }
            last = x;
            t += H;
        }
        let tt = (xs[xs.len() - 1] - xs[0]) / (xs.len() - 1) as f64;
        let t0 = coupled_period(bm, s.m, ls);
        tb.check(
            "coupled: helicopter + load swing period",
            (tt - t0).abs() / t0 < 0.03,
            format!("{tt:.2} s"),
            &format!("2π/√(g(M+m)/(ML)) = {t0:.2} s"),
        );
    }
    {
        // snatch: the hook goes up at v with the pendant just taut
        let snatch = |v: f64| {
            let mut s = Sling::new(load("m151").unwrap());
            s.place(0.0, 0.0, 0.0, 0.0);
            let mut hp = [0.0, s.l + 0.6, 0.0];
            let g = |_: f64, _: f64| 0.0;
            let env = SlingEnv { limit: Some(UH1H_HOOK.limit), ult: Some(2.5), ..flat_env(&g) };
            let mut peak = 0.0f64;
            let mut t = 0.0;
            while t < 4.0 {
                hp[1] += v * H;
                s.step(H, hp, [0.0, v, 0.0], &env);
                peak = m::max(peak, s.tg);
                if s.parted {
                    break;
                }
                t += H;
            }
            (peak, s.parted)
        };
        let (a, b) = (snatch(1.0), snatch(8.0));
        tb.check(
            "lift-off at 1 m/s with the pendant taut: no overload",
            !a.1 && a.0 < 2.5,
            format!("peak {:.2} g", a.0),
            "a smooth lift",
        );
        tb.check(
            "snatch at 8 m/s: past 2.5 x the hook rating, the load parts",
            b.1,
            format!("peak {:.2} g, {}", b.0, if b.1 { "PARTED" } else { "held" }),
            "snatch loads break slings",
        );
    }
    println!("--- hook limits ---");
    let (m151, m35, m113) = (load("m151").unwrap(), load("m35").unwrap(), load("m113").unwrap());
    tb.check(
        "UH-1H hook: 4,000 lb",
        (UH1H_HOOK.limit / LB - 4000.0).abs() < 1.0,
        format!("{} kg", m::round(UH1H_HOOK.limit)),
        "4,000 lb (TM 55-1520-210-10)",
    );
    let c = hook_check(&UH1H_HOOK, &m151);
    tb.check("UH-1H lifts the M151A2 (1,100 kg)", c.is_empty(), if c.is_empty() { "OK".into() } else { c }, "");
    let c = hook_check(&UH1H_HOOK, &m35);
    tb.check("UH-1H: the M35A2 is TOO HEAVY", c.contains("TOO HEAVY"), c, "");
    let c = hook_check(&UH1H_HOOK, &m113);
    tb.check("UH-1H: the M113A2 is TOO HEAVY", c.contains("TOO HEAVY"), format!("{}...", &c[..40]), "");
    tb.check(
        "CH-46E (10,000 lb) lifts the M151, not the M35A2",
        hook_check(&CH46E_HOOK, &m151).is_empty() && !hook_check(&CH46E_HOOK, &m35).is_empty(),
        format!("M35 {} kg vs {} kg", m::round(m35.mass), m::round(CH46E_HOOK.limit)),
        "",
    );
}

/// `hueyWith(type, { speed, fuel, alt })`: a Huey with the load (or none) on its hook, hanging still under it. The
/// sling's ground is `sl_ground` (the bench's `env.sl.ground`).
fn huey_with(ty: Option<&str>, speed: f64, alt: f64, sl_ground: f64) -> (HueySim, SlingHook<'static>) {
    let h = air_fuel(alt, speed, 50.0);
    let at = UH1H_HOOK.at.unwrap();
    let s = ty.map(|t| {
        let mut s = Sling::new(load(t).unwrap());
        let hk = hook_world(&h, at);
        s.p = [hk[0], hk[1] - s.l - 0.08 * s.strop, hk[2]];
        s.v[0] = h.vel.x;
        s.v[2] = h.vel.z;
        s
    });
    let hook = SlingHook::new(
        at,
        s,
        Box::new(move |hh: &HueySim, s: &Sling, f: &mut dyn FnMut(&SlingEnv)| {
            let wash = downwash_at(hh, U::R, s.p[0], s.p[2]);
            let g = move |_: f64, _: f64| sl_ground;
            f(&SlingEnv {
                ground: &g,
                water: Some(&|_, _| false),
                wind: None,
                wash,
                hook_yaw: Some(0.0),
                limit: Some(UH1H_HOOK.limit),
                ult: Some(2.5),
                free: false,
            })
        }),
    );
    (h, hook)
}
/// the bench's env: the sea (ground -500, water) or flat dry ground at 0, with the hook
fn env_with<'a>(ext: &'a dyn Fn(f64, &HueySim, &mut Vector3, &mut Vector3), land: bool) -> Env<'a> {
    if land {
        Env { ground_y: &|_, _| 0.0, water: &|_, _| false, surf_vel: None, mods: None, fuel: None, ext: Some(ext) }
    } else {
        Env { ground_y: &|_, _| -500.0, water: &|_, _| true, surf_vel: None, mods: None, fuel: None, ext: Some(ext) }
    }
}
fn swing_deg(hook: &SlingHook) -> f64 {
    hook.sling.borrow().as_ref().map_or(0.0, |s| s.swing_deg)
}

fn under_the_huey(tb: &mut Table) {
    println!("--- the Huey with a load on the hook ---");
    let hover_trim = |ty: Option<&str>, mass: Option<f64>| {
        let (mut h, hook) = huey_with(ty, 0.0, 300.0, -500.0);
        if mass.is_some() {
            h.extra_mass = mass;
        }
        let ext = |dt: f64, hh: &HueySim, fw: &mut Vector3, tw: &mut Vector3| hook.ext(dt, hh, fw, tw);
        let env = env_with(&ext, false);
        let mut p = pilot(PO::default());
        let r = trim_p(&mut h, &mut p, 40.0, 6.0, &env);
        let s = hook.sling.borrow().clone();
        (r, h, s)
    };
    let m151 = load("m151").unwrap();
    {
        let (clean, _, _) = hover_trim(None, None);
        let (slung, sh, ss) = hover_trim(Some("m151"), None);
        let (inside, _, _) = hover_trim(None, Some(m151.mass));
        let dl = slung.psi / inside.psi - 1.0;
        let ss = ss.unwrap();
        tb.check(
            "hover OGE with the M151 slung: more torque than clean",
            slung.psi > clean.psi * 1.15,
            format!("{:.1} -> {:.1} psi", clean.psi, slung.psi),
            "",
        );
        tb.check(
            "...the downwash on the load adds download (vs the mass inside)",
            dl > 0.0 && dl < 0.15,
            format!("+{:.1} % torque", dl * 100.0),
            "0-15 % (download ~5-10 % of the load)",
        );
        let gross = sh.mass() + m151.mass;
        tb.check(
            "...gross weight over the UH-1H max (9,500 lb) at half fuel + door gun / rockets",
            gross > UH1H_HOOK.max_gross.unwrap(),
            format!("{} lb", m::round(gross / LB)),
            "> 9,500 lb: a heavy, marginal lift",
        );
        let deg = |r: f64| r * 180.0 / PIF;
        tb.check(
            "...hover trim attitude stays close to clean",
            deg(slung.pitch - clean.pitch).abs() < 2.5 && deg(slung.roll - clean.roll).abs() < 2.5,
            format!("pitch {:.1}° (clean {:.1}°), roll {:.1}°", deg(slung.pitch), deg(clean.pitch), deg(slung.roll)),
            "hook near the CG: little trim change",
        );
        tb.check(
            "...the load hangs steady in the hover",
            ss.swing_deg < 3.0 && ss.tg > 1.03 && ss.tg < 1.2,
            format!("swing {:.1}°, tension {:.2} g (with the download)", ss.swing_deg, ss.tg),
            "< 3°, 1.03-1.2 g",
        );
    }
    {
        // a swing in the hover upsets the helicopter
        let (mut h, hook) = huey_with(Some("m151"), 0.0, 300.0, -500.0);
        let ext = |dt: f64, hh: &HueySim, fw: &mut Vector3, tw: &mut Vector3| hook.ext(dt, hh, fw, tw);
        let env = env_with(&ext, false);
        let mut p = pilot(PO::default());
        trim_p(&mut h, &mut p, 30.0, 2.0, &env);
        hook.sling.borrow_mut().as_mut().unwrap().v[0] += 2.0;
        let (max_rate, max_sw) = (Cell::new(0.0f64), Cell::new(0.0f64));
        fly(
            &mut h,
            8.0,
            |h, _| p.step(h, DT),
            &env,
            |h, _, _| {
                let s = state(h);
                max_rate.set(m::max(max_rate.get(), m::max(s.p.abs(), s.q.abs())));
                max_sw.set(m::max(max_sw.get(), swing_deg(&hook)));
            },
        );
        tb.check(
            "a swinging load rocks the helicopter (coupling through the hook)",
            max_rate.get() > 0.02 && max_sw.get() > 8.0,
            format!("swing {:.0}°, airframe rate {:.1}°/s", max_sw.get(), max_rate.get() * 180.0 / PIF),
            "the swing reaches the airframe",
        );
    }
    {
        // forward flight: the load trails back at atan(drag / weight); over its speed the swing builds
        let cruise = |kt: f64| {
            let v = kt / KT;
            let (mut h, hook) = huey_with(Some("m151"), v, 300.0, -500.0);
            hook.sling.borrow_mut().as_mut().unwrap().v[2] = -v;
            let ext = |dt: f64, hh: &HueySim, fw: &mut Vector3, tw: &mut Vector3| hook.ext(dt, hh, fw, tw);
            let env = env_with(&ext, false);
            let mut p = pilot(PO { v, ..PO::default() });
            trim_p(&mut h, &mut p, 45.0, 8.0, &env);
            let mx = Cell::new(0.0f64);
            fly(&mut h, 25.0, |h, _| p.step(h, DT), &env, |_, _, _| mx.set(m::max(mx.get(), swing_deg(&hook))));
            (swing_deg(&hook), mx.get())
        };
        let (c50, c95) = (cruise(50.0), cruise(95.0));
        let q = 0.5 * RHO * (50.0 / KT) * (50.0 / KT);
        let want = m::atan(q * m151.a[0] / (m151.mass * G)) * 180.0 / PIF;
        tb.check(
            "50 kt: the load trails back at atan(drag / weight)",
            (c50.0 - want).abs() < 2.5,
            format!("{:.1}°", c50.0),
            &format!("{want:.1}°"),
        );
        tb.check(
            "50 kt (under its 60 kt limit): it rides steadily",
            c50.1 < c50.0 + 3.0,
            format!("max {:.1}°", c50.1),
            "steady",
        );
        tb.check(
            "95 kt (over its limit): the swing builds",
            c95.1 > c50.1 + 6.0,
            format!("max {:.1}°", c95.1),
            "unstable above the load's speed",
        );
    }
    {
        // set it down: lower the hovering Huey until the load's wheels take the weight; the pendant goes slack
        let (mut h, hook) = huey_with(Some("m151"), 0.0, 20.0, 0.0);
        let ext = |dt: f64, hh: &HueySim, fw: &mut Vector3, tw: &mut Vector3| hook.ext(dt, hh, fw, tw);
        let env = env_with(&ext, true);
        let mut p = pilot(PO::default());
        trim_p(&mut h, &mut p, 20.0, 2.0, &env);
        p.vz = -0.5;
        let down = Cell::new(0.0);
        let slack = || hook.sling.borrow().as_ref().is_some_and(|s| s.ground && s.tg < 0.2);
        fly(
            &mut h,
            40.0,
            |h, _| {
                if slack() {
                    p.vz = 0.0;
                }
                p.step(h, DT)
            },
            &env,
            |_, t, _| {
                if down.get() == 0.0 && slack() {
                    down.set(t);
                }
            },
        );
        let s = hook.sling.borrow().clone().unwrap();
        tb.check(
            "set-down: the load's wheels take the weight, the pendant slackens",
            down.get() > 0.0 && s.ground && !h.landed && s.impact < 1.5,
            format!("at {:.1} s, touch {:.2} m/s, Huey {:.1} m up", down.get(), s.impact, h.pos.y - 1.84),
            "load down, helicopter still hovering",
        );
    }
    {
        // release in the hover: the load goes, she balloons with the collective held; retrimmed: the clean hover
        let (mut h, hook) = huey_with(Some("m151"), 0.0, 300.0, -500.0);
        let ext = |dt: f64, hh: &HueySim, fw: &mut Vector3, tw: &mut Vector3| hook.ext(dt, hh, fw, tw);
        let env = env_with(&ext, false);
        let mut p = pilot(PO::default());
        let before = trim_p(&mut h, &mut p, 40.0, 4.0, &env);
        let c0 = p.step(&h, DT);
        *hook.sling.borrow_mut() = None; // R: the hook opens
        let vz2 = Cell::new(0.0);
        fly(
            &mut h,
            2.0,
            |_, _| c0,
            &env,
            |h, t, _| {
                if t <= 2.0 {
                    vz2.set(h.vel.y);
                }
            },
        );
        let after = trim_p(&mut h, &mut p, 30.0, 4.0, &env);
        let (clean, _, _) = hover_trim(None, None);
        let deg = |r: f64| r * 180.0 / PIF;
        tb.check(
            "release in the hover, collective held: she balloons",
            vz2.get() > 1.0 && vz2.get() < 6.0,
            format!("+{:.1} m/s after 2 s", vz2.get()),
            "1-6 m/s up (1,100 kg off a ~4,500 kg machine)",
        );
        tb.check(
            "...retrimmed: torque back to the clean hover, attitude close",
            (after.psi - clean.psi).abs() < 1.5
                && deg(after.pitch - before.pitch).abs() < 2.0
                && deg(after.roll - before.roll).abs() < 2.0,
            format!(
                "{:.1} psi (clean {:.1}), pitch {:.1}° -> {:.1}°",
                after.psi,
                clean.psi,
                deg(before.pitch),
                deg(after.pitch)
            ),
            "clean torque, < 2° attitude change",
        );
    }
}

fn heavy_drop(tb: &mut Table) {
    use ngc_air::airlift::heavydrop::{c130_check, landing_outcome, rigging, simulate_drop};
    println!("--- C-130 heavy drop: G-11A clusters ---");
    for ty in ["m151", "m35", "m113"] {
        let r = rigging(ty).unwrap();
        let d = simulate_drop(&r, [0.0, 0.0, -60.0], 335.0, [4.0, 0.0], 0.0, 1.0 / 120.0);
        let rigged = m::round(r.rigged);
        let thousands = if rigged >= 1000.0 {
            format!("{},{:03}", (rigged / 1000.0).floor(), rigged % 1000.0)
        } else {
            format!("{rigged}")
        };
        tb.check(
            &format!("{}: {} x G-11A, rigged {thousands} kg: descent rate", r.rig.label, r.rig.chutes),
            d.vz > 6.0 && d.vz < 9.5,
            format!("{:.1} m/s ({:.0} ft/s)", d.vz, d.vz * 3.28),
            "~28 ft/s (8.5 m/s) at rated load",
        );
    }
    let r = rigging("m113").unwrap();
    let d = simulate_drop(&r, [0.0, 0.0, -60.0], 335.0, [4.0, 0.0], 0.0, 1.0 / 120.0);
    tb.check(
        "M113A2 drop: opening shock within the platform's design",
        d.g_max > 1.5 && d.g_max < 6.0,
        format!("{:.1} g", d.g_max),
        "~3-4 g reefed opening",
    );
    tb.check(
        "wind drift over the descent (4 m/s wind, 1,100 ft)",
        (d.drift - 4.0 * d.t).abs() / (4.0 * d.t) < 0.25,
        format!("{:.0} m in {:.0} s", d.drift, d.t),
        &format!("≈ wind x time = {:.0} m", 4.0 * d.t),
    );
    tb.check(
        "C-130H: the M60A3 is too heavy to drop",
        !c130_check("m60").is_empty() && c130_check("m113").is_empty(),
        c130_check("m60"),
        "C-130H max payload ~19.4 t",
    );
    let crash = landing_outcome(0.05, 0.0, true, 8.2);
    let steep = landing_outcome(0.55, 0.0, true, 8.2);
    let sea = landing_outcome(0.0, 4.0, true, 8.2);
    let stream = landing_outcome(0.05, 0.0, true, 14.0);
    tb.check(
        "landing: flat ground ok; steep slope tips it; deep water loses it; a streamer smashes it",
        crash.ok && crash.damage == 0.0 && steep.damage > 0.4 && sea.lost && stream.damage > 0.4,
        format!("{} / {} / {} / {}", crash.why, steep.why, sea.why, stream.why),
        "",
    );
}

#[test]
fn slingbench() {
    let mut tb = Table { pass: 0, fail: vec![] };
    sling_alone(&mut tb);
    under_the_huey(&mut tb);
    heavy_drop(&mut tb);
    println!("\nslingbench: {}/{} pass", tb.pass, tb.pass + tb.fail.len());
    assert!(tb.fail.is_empty(), "failed: {:?}", tb.fail);
}
