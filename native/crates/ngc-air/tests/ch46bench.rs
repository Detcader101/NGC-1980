//! tools/ch46bench.mjs ported unchanged: the CH-46E against published data (control signs, hover and level-flight
//! trims, the power bucket, tandem interference, LCT, maximum speed, climb, hover ceilings OGE / IGE, single engine,
//! autorotation, SAS-off pitch divergence, ground handling, a moving deck), flown by rotary/pilot.js (ported).
//! `cargo test -p ngc-air --test ch46bench -- --nocapture`

use ngc_air::rotary::ch46::{Ch46, Ctl, Env, HP, KT, ch46 as C};
use ngc_air::rotary::pilot::{CH46_PILOT, Cmd, Pilot, State, Stick, state_of};
use ngc_air::rotary::rb::{Ground, Surf};
use ngc_core::jsmath as m;
use std::cell::Cell;

const DT: f64 = 1.0 / 60.0;
const FT: f64 = 3.28084;
const FPM: f64 = 196.85;
fn deg(r: f64) -> f64 {
    r * 180.0 / std::f64::consts::PI
}
fn rad(d: f64) -> f64 {
    d * std::f64::consts::PI / 180.0
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
fn isa_rho(h: f64) -> f64 {
    1.225 * m::pow(1.0 - 2.25577e-5 * h, 4.2559)
}
fn sea(rho: f64) -> (f64, f64) {
    (-800.0, rho)
}
fn land(rho: f64) -> (f64, f64) {
    (0.0, rho)
}
/// rotarykit `sea(rho)` / `land(rho, y)`: flat ground, never water
fn with<R>(g: (f64, f64), f: impl FnOnce(&Env) -> R) -> R {
    let gy = g.0;
    f(&Env {
        ground: Ground { ground_y: &move |_, _| gy, water: Some(&|_, _| false), surf_vel: None },
        mods: None,
        rho: Some(g.1),
        floats: false,
    })
}
fn stick(s: Stick) -> Ctl {
    Ctl { coll: Some(s.coll), lon: Some(s.lon), lat: Some(s.lat), ped: Some(s.ped), ..Ctl::default() }
}

struct T {
    pass: usize,
    fail: Vec<String>,
}
impl T {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        println!(
            "{}  {name:<56} {got}{}",
            if ok { "PASS" } else { "FAIL" },
            if want.is_empty() { String::new() } else { format!("   (want {want})") }
        );
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
    fn done(self) {
        println!("\n{} passed, {} failed", self.pass, self.fail.len());
        assert!(self.fail.is_empty(), "failed: {:?}", self.fail);
    }
}

struct A {
    s: Ch46,
    p: Pilot,
    st: State,
}
#[derive(Default)]
struct O {
    alt: Option<f64>,
    speed: Option<f64>,
    gw: Option<f64>,
}
fn mk(o: O) -> A {
    let mut s = Ch46::new(9.81);
    s.reset([0.0, o.alt.unwrap_or(300.0), 0.0], 0.0, false, None);
    s.body.vel[2] = -o.speed.unwrap_or(0.0);
    if let Some(gw) = o.gw {
        s.payload = gw - (C::EMPTY + C::CREW + s.fuel_kg);
    }
    let mut p = Pilot::new(CH46_PILOT);
    p.reset(0.5);
    A { s, p, st: State::default() }
}
#[derive(Clone, Copy, Debug, Default)]
struct Avg {
    coll: f64,
    lon: f64,
    pitch: f64,
    roll: f64,
    shp: f64,
    pf: f64,
    pa: f64,
    vy: f64,
    vf: f64,
    rpm: f64,
    tq: f64,
    lct: f64,
}
/// rotarykit `run(S, secs, step, env, avg, last)` with the bench's avgKeys
fn run(
    a: &mut A,
    secs: f64,
    mut step: impl FnMut(&mut A, f64) -> Ctl,
    env: &Env,
    last: f64,
    mut each: impl FnMut(&A, f64, Option<&'static str>),
) -> Avg {
    let mut acc = Avg::default();
    let mut n = 0.0;
    let mut t = 0.0;
    while t < secs {
        let c = step(a, t);
        let e = a.s.step(DT, &c, env);
        each(a, t, e);
        if t > secs - last {
            n += 1.0;
            let st = state_of(&a.s.body);
            acc.coll += a.s.c.coll;
            acc.lon += a.s.c.lon;
            acc.pitch += deg(a.st.pitch);
            acc.roll += deg(a.st.roll);
            acc.shp += (a.s.rf.power + a.s.ra.power) / HP;
            acc.pf += a.s.rf.power / HP;
            acc.pa += a.s.ra.power / HP;
            acc.vy += a.s.body.vel[1];
            acc.vf += a.st.vf;
            acc.rpm += a.s.rpm();
            acc.tq += a.s.torque;
            acc.lct += deg(a.s.lct);
            let _ = st;
        }
        if a.s.dead.is_some() {
            return Avg::default();
        }
        t += DT;
    }
    for x in [
        &mut acc.coll,
        &mut acc.lon,
        &mut acc.pitch,
        &mut acc.roll,
        &mut acc.shp,
        &mut acc.pf,
        &mut acc.pa,
        &mut acc.vy,
        &mut acc.vf,
        &mut acc.rpm,
        &mut acc.tq,
        &mut acc.lct,
    ] {
        *x /= n;
    }
    acc
}
fn none(_: &A, _: f64, _: Option<&'static str>) {}
fn trim(a: &mut A, vf: f64, env: &Env, secs: f64, agl: Option<f64>) -> Avg {
    run(
        a,
        secs,
        |a, _| {
            a.st = state_of(&a.s.body);
            let vy = agl.map_or(0.0, |h| clamp((h - a.s.agl) * 0.8, -1.0, 1.0));
            let st = a.st;
            stick(a.p.step(
                &st,
                DT,
                &Cmd { vx: Some(0.0), vz: Some(-vf), vy: Some(vy), hdg: Some(0.0), ..Cmd::default() },
            ))
        },
        env,
        6.0,
        none,
    )
}
fn climb(a: &mut A, vf: f64, limit: f64, env: &Env, secs: f64) -> Avg {
    let mut c = if a.s.c.coll != 0.0 && !a.s.c.coll.is_nan() { a.s.c.coll } else { 0.5 }; // `A.S.c.coll || 0.5`
    run(
        a,
        secs,
        |a, _| {
            a.st = state_of(&a.s.body);
            let st = a.st;
            let k = a.p.step(
                &st,
                DT,
                &Cmd {
                    vx: Some(0.0),
                    vz: Some(-vf),
                    vy: Some(0.0),
                    hdg: Some(0.0),
                    coll_fix: Some(c),
                    ..Cmd::default()
                },
            );
            c = clamp(c + (limit - a.s.rf.power - a.s.ra.power) / limit * 0.6 * DT, 0.0, 1.0);
            stick(k)
        },
        env,
        8.0,
        none,
    )
}

#[test]
fn signs_and_trims() {
    let mut t = T { pass: 0, fail: vec![] };
    let resp = |md: &dyn Fn(&mut Ctl)| {
        let mut a = mk(O::default());
        with(sea(1.225), |e| trim(&mut a, 0.0, e, 25.0, None));
        let mut c = stick(a.p.ctl);
        c.sas = Some(false);
        md(&mut c);
        let s0 = state_of(&a.s.body);
        with(sea(1.225), |e| run(&mut a, 0.8, |_, _| c, e, 0.0, none));
        (s0, state_of(&a.s.body))
    };
    let add = |x: Option<f64>, d: f64| Some(x.unwrap() + d);
    let (s0, s1) = resp(&|c| c.lon = add(c.lon, 0.3));
    t.check("stick aft (DCP): nose up", s1.q > 0.02 && s1.pitch > s0.pitch, format!("q {:.1} deg/s", deg(s1.q)), "");
    let (s0, s1) = resp(&|c| c.lat = add(c.lat, 0.3));
    t.check(
        "stick right (lateral cyclic): roll right",
        s1.p > 0.03 && s1.roll > s0.roll,
        format!("p {:.1} deg/s", deg(s1.p)),
        "",
    );
    let (_, s1) = resp(&|c| c.ped = add(c.ped, 0.3));
    t.check(
        "right pedal (differential lateral cyclic): nose right",
        s1.r > 0.02,
        format!("r {:.1} deg/s", deg(s1.r)),
        "",
    );
    let (_, s1) = resp(&|c| c.coll = add(c.coll, 0.08));
    t.check("collective up: climbs", s1.vy > 0.5, format!("vy {:.2} m/s", s1.vy), "");

    let h = with(sea(1.225), |e| trim(&mut mk(O::default()), 0.0, e, 40.0, None));
    t.check(
        "hover OGE power within the transmission limit",
        h.shp > 1500.0 && h.shp < 2800.0,
        format!("{:.0} shp (front {:.0} / aft {:.0}), {:.0}% xmsn torque", h.shp, h.pf, h.pa, h.tq * 100.0),
        "< 2,800 shp",
    );
    t.check(
        "hover attitude near level, wings level",
        (h.pitch - 2.5).abs() < 3.0 && h.roll.abs() < 2.0,
        format!("pitch {:.1} deg, roll {:.1} deg", h.pitch, h.roll),
        "~0..5 deg nose up",
    );
    let kts = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0, 120.0, 140.0];
    let sweep: Vec<Avg> = kts
        .iter()
        .map(|&kt| {
            with(sea(1.225), |e| trim(&mut mk(O { speed: Some(kt / KT), ..O::default() }), kt / KT, e, 40.0, None))
        })
        .collect();
    for (i, r) in sweep.iter().enumerate() {
        println!(
            "   {:>4}  {:>4.0}  {:>6.2}  {:>6.1}  {:>4.1}  {:>5.0}   {:.0} / {:.0}",
            kts[i],
            r.coll * 100.0,
            r.lon,
            r.pitch,
            r.lct,
            r.shp,
            r.pf,
            r.pa
        );
    }
    let mi = (0..sweep.len()).fold(0, |b, i| if sweep[i].shp < sweep[b].shp { i } else { b });
    t.check(
        "power bucket (minimum power speed)",
        kts[mi] >= 60.0 && kts[mi] <= 100.0,
        format!("{:.0} shp at {} kt", sweep[mi].shp, kts[mi]),
        "60-100 kt",
    );
    let (s60, s120) = (sweep[3], sweep[6]);
    t.check(
        "tandem: the aft rotor needs more power in forward flight",
        s60.pa > s60.pf * 1.05 && s120.pa > s120.pf,
        format!("60 kt {:.0} / {:.0}, 120 kt {:.0} / {:.0} shp", s60.pf, s60.pa, s120.pf, s120.pa),
        "aft > front",
    );
    t.check(
        "fuselage near level in cruise (LCT at work)",
        s120.pitch.abs() < 5.0,
        format!("{:.1} deg at 120 kt, LCT {:.1} deg", s120.pitch, s120.lct),
        "|pitch| < 5 deg",
    );
    t.done();
}

#[test]
fn performance() {
    let mut t = T { pass: 0, fail: vec![] };
    let mut vmax = 0.0;
    for kt in [130.0, 135.0, 140.0, 144.0, 148.0, 152.0, 156.0, 160.0] {
        let r = with(sea(1.225), |e| {
            trim(&mut mk(O { speed: Some(kt / KT), gw: Some(C::MTOW), ..O::default() }), kt / KT, e, 35.0, None)
        });
        if r.shp <= C::XMSN / HP && (r.vf * KT - kt).abs() < 2.0 {
            vmax = kt;
        }
    }
    t.check(
        "max level speed at the 2,800 shp limit, 24,300 lb",
        (vmax - C::PUB_VMAX).abs() <= 8.0,
        format!("{vmax} kt"),
        "144 kt",
    );
    let c = with(sea(1.225), |e| {
        climb(&mut mk(O { speed: Some(75.0 / KT), gw: Some(C::MTOW), ..O::default() }), 75.0 / KT, C::XMSN, e, 45.0)
    });
    t.check(
        "max rate of climb at 24,300 lb, 75 kt, 2,800 shp",
        (c.vy * FPM - C::PUB_ROC).abs() < 0.25 * C::PUB_ROC,
        format!("{:.0} fpm ({:.1} m/s)", c.vy * FPM, c.vy),
        "1715 fpm",
    );
    let ceiling = |gw: f64, wheels: Option<f64>| {
        let mut best = 0.0;
        let mut ft = 0.0;
        while ft <= 14000.0 {
            let rho = isa_rho(ft / FT);
            let env = if wheels.is_none() { sea(rho) } else { land(rho) };
            let mut a = mk(O {
                gw: Some(gw),
                alt: Some(match wheels {
                    None => 300.0,
                    Some(w) => C::CG_H + w,
                }),
                ..O::default()
            });
            let r = with(env, |e| trim(&mut a, 0.0, e, 25.0, wheels));
            let avail = m::min(C::XMSN, 2.0 * C::P_ENG * m::pow(rho / 1.225, 1.15));
            if r.shp * HP <= avail && r.vy.abs() < 0.3 && wheels.is_none_or(|w| (a.s.agl - w).abs() < 0.5) {
                best = ft;
            } else {
                break;
            }
            ft += 500.0;
        }
        best
    };
    let (oge, ige) = (ceiling(C::MTOW, None), ceiling(C::MTOW, Some(3.05)));
    t.check("hover ceiling OGE, 24,300 lb", (oge - C::PUB_HOGE).abs() <= 1000.0, format!("{oge} ft"), "5750 ft");
    t.check(
        "hover ceiling IGE (10 ft wheel height), 24,300 lb",
        (ige - C::PUB_HIGE).abs() <= 1500.0 && ige > oge + 2000.0,
        format!("{ige} ft"),
        "9500 ft",
    );
    t.done();
}

#[test]
fn engines_out_and_stability() {
    let mut t = T { pass: 0, fail: vec![] };
    let mut a = mk(O { speed: Some(36.0), ..O::default() });
    with(sea(1.225), |e| trim(&mut a, 36.0, e, 20.0, None));
    a.s.eng[1].ok = false;
    let r = with(sea(1.225), |e| climb(&mut a, 36.0, C::P_ENG, e, 40.0));
    t.check(
        "one engine out at 70 kt, mission weight: holds height",
        r.vy > -0.3 && r.rpm > 0.95,
        format!("climb {:.0} fpm at {:.0} shp, NR {:.0}%", r.vy * FPM, r.shp, r.rpm * 100.0),
        ">= 0 fpm",
    );
    let mut b = mk(O { speed: Some(41.0), ..O::default() });
    with(sea(1.225), |e| trim(&mut b, 41.0, e, 20.0, None));
    b.s.eng[0].ok = false;
    b.s.eng[1].ok = false;
    let mut c = 0.25;
    let au = with(sea(1.225), |e| {
        run(
            &mut b,
            40.0,
            |b, _| {
                b.st = state_of(&b.s.body);
                let st = b.st;
                let k = b.p.step(
                    &st,
                    DT,
                    &Cmd { vx: Some(0.0), vz: Some(-41.0), hdg: Some(0.0), coll_fix: Some(c), ..Cmd::default() },
                );
                c = clamp(c + (b.s.rpm() - 1.0) * 1.2 * DT, 0.0, 1.0);
                stick(k)
            },
            e,
            8.0,
            none,
        )
    });
    t.check(
        "autorotation at 80 kt, both engines out: rotor rpm held",
        au.rpm > 0.94 && au.rpm < 1.1,
        format!("NR {:.0}%, descent {:.0} fpm, coll {:.0}%", au.rpm * 100.0, -au.vy * FPM, au.coll * 100.0),
        "94-110% NR",
    );
    t.check(
        "autorotation descent rate",
        -au.vy * FPM > 1500.0 && -au.vy * FPM < 3800.0,
        format!("{:.0} fpm", -au.vy * FPM),
        "~2,000-3,500 fpm",
    );
    // SAS off / on after a pitch kick at 100 kt
    let kick = |sas: bool| {
        let mut a = mk(O { speed: Some(51.0), ..O::default() });
        with(sea(1.225), |e| trim(&mut a, 51.0, e, 25.0, None));
        let mut c = stick(a.p.ctl);
        c.sas = Some(sas);
        a.s.body.w[1] = 0.03;
        let th0 = state_of(&a.s.body).pitch;
        let mx = Cell::new(0.0f64);
        with(sea(1.225), |e| {
            run(
                &mut a,
                6.0,
                |_, _| c,
                e,
                0.0,
                |a, _, _| mx.set(m::max(mx.get(), (state_of(&a.s.body).pitch - th0).abs())),
            )
        });
        mx.get()
    };
    let (maxd, maxs) = (kick(false), kick(true));
    t.check(
        "SAS off at 100 kt: pitch diverges; SAS on: held",
        maxd > 2.0 * maxs && maxs < rad(6.0),
        format!("{:.1} deg off vs {:.1} deg with SAS", deg(maxd), deg(maxs)),
        "tandem needs its SAS",
    );
    t.done();
}

#[test]
fn ground() {
    let mut t = T { pass: 0, fail: vec![] };
    let gy = |_: f64, _: f64| 0.0;
    let gr = Ground { ground_y: &gy, water: Some(&|_, _| false), surf_vel: None };
    let mut a = A { s: Ch46::new(9.81), p: Pilot::new(CH46_PILOT), st: State::default() };
    a.s.reset([3.0, 0.0, 4.0], 0.4, true, Some(&gr));
    let coll0 = Ctl { coll: Some(0.0), ..Ctl::default() };
    with(land(1.225), |e| a.s.step(DT, &coll0, e));
    let p0 = a.s.body.pos;
    with(land(1.225), |e| run(&mut a, 12.0, |_, _| coll0, e, 0.0, none));
    let drift = m::hypot2(a.s.body.pos[0] - p0[0], a.s.body.pos[2] - p0[2]);
    t.check(
        "parked, rotors turning, collective down: holds still",
        a.s.landed && drift < 0.1,
        format!("drift {drift:.3} m, wheels {}", a.s.body.contacts),
        "",
    );
    t.check(
        "stands on its wheels at the CG height",
        (a.s.body.pos[1] - C::CG_H).abs() < 0.15,
        format!("CG {:.2} m over the ground", a.s.body.pos[1]),
        "1.8 m",
    );
    a.p.reset(0.2);
    let (mut off, mut td) = (-1.0, None::<(&str, f64)>);
    with(land(1.225), |e| {
        run(
            &mut a,
            30.0,
            |a, t| {
                a.st = state_of(&a.s.body);
                let vy = if t < 12.0 { clamp(3.0 - a.s.agl, -1.0, 1.5) } else { -0.6 };
                let st = a.st;
                stick(a.p.step(
                    &st,
                    DT,
                    &Cmd { vx: Some(0.0), vz: Some(0.0), vy: Some(vy), hdg: Some(0.4), ..Cmd::default() },
                ))
            },
            e,
            0.0,
            |a, t, ev| {
                if off < 0.0 && a.s.agl > 0.5 {
                    off = t;
                }
                if t > 12.0
                    && td.is_none()
                    && let Some(ev) = ev
                {
                    td = Some((ev, t));
                }
            },
        )
    });
    t.check(
        "lift-off, hover at 3 m, set down",
        off > 0.0 && td.is_some_and(|x| x.0 == "land"),
        format!("airborne at {off:.1} s, {td:?}"),
        "",
    );
    // a moving, turning deck
    let deck = Cell::new((0.0f64, 0.0f64, 0.0f64));
    let (sp, w) = (6.0, 0.01);
    let dgy = |x: f64, z: f64| {
        let (dx, dz, _) = deck.get();
        if m::hypot2(x - dx, z - dz) < 50.0 { 8.0 } else { -500.0 }
    };
    let sv = |_: f64, _: f64| {
        let (dx, dz, yaw) = deck.get();
        Some(Surf { vx: -m::sin(yaw) * sp, vz: -m::cos(yaw) * sp, w, cx: dx, cz: dz })
    };
    let denv = Env {
        ground: Ground { ground_y: &dgy, water: Some(&|_, _| false), surf_vel: Some(&sv) },
        mods: None,
        rho: None,
        floats: false,
    };
    let mut d = Ch46::new(9.81);
    d.reset([4.0, 9.0, 5.0], 0.0, true, Some(&denv.ground));
    let rel0 = [d.body.pos[0], d.body.pos[2]];
    let mut tt = 0.0;
    while tt < 20.0 {
        d.step(DT, &coll0, &denv);
        let (mut x, mut z, mut yaw) = deck.get();
        x += -m::sin(yaw) * sp * DT;
        z += -m::cos(yaw) * sp * DT;
        yaw += w * DT;
        deck.set((x, z, yaw));
        tt += DT;
    }
    let (x, z, yaw) = deck.get();
    let (co, si) = (m::cos(yaw), m::sin(yaw));
    let lx = (d.body.pos[0] - x) * co - (d.body.pos[2] - z) * si;
    let lz = (d.body.pos[0] - x) * si + (d.body.pos[2] - z) * co;
    let slid = m::hypot2(lx - rel0[0], lz - rel0[1]);
    t.check("rides a moving, turning deck", slid < 0.4 && d.landed, format!("slid {slid:.2} m in 20 s"), "");
    t.done();
}
