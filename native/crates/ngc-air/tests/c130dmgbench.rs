//! tools/c130dmgbench.mjs ported unchanged: the C-130H component damage model (c130damage.rs) on the flight model
//! (c130.rs): each component hit, its effect on the sim, the flight engineer's lamps, the fire handles and bottles,
//! and the AI crew's emergency procedure. `cargo test -p ngc-air --test c130dmgbench -- --nocapture`

use ngc_air::c130::{C130, Cfg, Cond, Ctl, Env, Fire, KT, aero_coeffs, spec as P};
use ngc_air::c130damage::{C130Damage, C130DmgEvent, c130_parts};
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use ngc_core::three::{Quaternion, Vector3};

const G: f64 = 9.80665;
const DT: f64 = 1.0 / 60.0;

struct T {
    pass: usize,
    fail: Vec<String>,
}
impl T {
    fn check(&mut self, name: &str, ok: bool, got: String) {
        println!("{}  {name:<72} {got}", if ok { "PASS" } else { "FAIL" });
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
}
fn sky() -> Env<'static> {
    Env { ground_y: &|_, _| -1000.0, water: Some(&|_, _| false), wind: None }
}
/// the bench's `air(kias, h, m, seed)`: level flight, the model on a seeded generator
fn air(kias: f64, h: f64, mass: f64, seed: u32) -> (C130, C130Damage, Mulberry32) {
    let mut a = C130::new(G);
    let rho = 4.9 * m::exp(-h / 6000.0);
    let tas = kias / KT * (1.225 / rho).sqrt();
    a.reset(Vector3::new(0.0, h, 0.0), 0.0, tas, 0.0, true, 60.0, 0.0, 0.0, 0.0, None);
    a.fuel = 8000.0;
    a.payload = m::max(0.0, mass - P::EMPTY - a.fuel);
    let ks = kias / KT;
    let qs = 0.5 * 1.225 * (ks * ks) * P::S;
    let cl = mass * G / qs;
    let mut al = 0.0;
    for _ in 0..40 {
        let co = aero_coeffs(al, 0.0, &Cfg { flap: 0.0, gear: 0.0, ..Cfg::default() });
        al += (cl - co.cl) / 5.0;
    }
    a.q = Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), al);
    (a, C130Damage::new(), Mulberry32::new(seed))
}
fn ctl() -> Ctl {
    Ctl { lever: Some([60.0; 4]), ..Ctl::default() }
}
#[derive(Debug, PartialEq)]
enum Ev {
    D(C130DmgEvent),
    Crew(usize, &'static str),
}
fn run(a: &mut C130, d: &mut C130Damage, r: &mut Mulberry32, secs: f64, c: &Ctl, crew: bool) -> Vec<Ev> {
    let env = sky();
    let mut evs = Vec::new();
    let mut t = 0.0;
    while t < secs {
        a.step(DT, c, &env);
        evs.extend(d.update(DT, a, r).into_iter().map(Ev::D));
        if crew {
            for (k, what) in d.ai_crew(DT, a, 3.0, r) {
                evs.push(Ev::Crew(k, what));
            }
        }
        t += DT;
    }
    evs
}
fn lit(d: &C130Damage, l: &str) -> bool {
    d.lit.iter().any(|x| x == l)
}

#[test]
fn c130dmgbench() {
    let mut t = T { pass: 0, fail: vec![] };
    let c0 = ctl();
    // ---- 1. hit locations
    {
        let (_, d, mut r) = air(200.0, 1500.0, 60000.0, 5);
        for (n, p, want) in [
            ("no. 1 nacelle", [-9.7, 1.3, -1.0], "eng1"),
            ("no. 4 nacelle", [9.7, 1.3, -1.0], "eng4"),
            ("no. 2 prop disc", [-4.84 + 1.2, 1.3, -4.6], "prop2"),
            ("left wing tank", [-7.0, 2.0, 0.5], "fuelL"),
            ("right flap", [7.0, 1.8, 3.0], "flaps"),
            ("ramp", [0.0, -0.5, 10.0], "ramp"),
            ("left wheel well", [-2.2, -1.9, 0.5], "hydUtil"),
            ("fin", [0.0, 6.0, 13.5], "airframe"),
            ("nose", [0.0, -0.4, -12.5], "avionics"),
        ] {
            let got = &d.c.table[d.c.zone_of(&p, &mut r)].id;
            t.check(&format!("hit location: {n} -> {want}"), got == want, got.clone());
        }
        let parts = c130_parts();
        t.check(
            "every component has zones and a source",
            parts.iter().all(|p| !p.0.zones.is_empty() && !p.2.is_empty()),
            format!("{} parts", parts.len()),
        );
    }
    // ---- 2. clean flight: nothing lit
    {
        let (mut a, mut d, mut r) = air(200.0, 1500.0, 60000.0, 5);
        run(&mut a, &mut d, &mut r, 10.0, &c0, false);
        t.check("clean flight: no FE cautions", d.lit.is_empty() && !d.critical(), d.lit.join(","));
    }
    // ---- 3. engine damage, oil leak -> seize
    {
        let (mut a1, mut d1, mut r1) = air(200.0, 1500.0, 60000.0, 5);
        let (mut b1, mut e1, mut s1) = air(200.0, 1500.0, 60000.0, 5);
        e1.set_hp("eng2", 0.35);
        run(&mut a1, &mut d1, &mut r1, 8.0, &c0, false);
        run(&mut b1, &mut e1, &mut s1, 8.0, &c0, false);
        let ratio = b1.eng[1].shp / a1.eng[1].shp;
        t.check("no. 2 at 35 %: shaft power down", ratio < 0.6 && ratio > 0.2, format!("{:.0} %", ratio * 100.0));
        let (mut c, mut dc, mut rc) = air(200.0, 1500.0, 60000.0, 5);
        dc.oil_leak[2] = 0.05;
        let ev = run(&mut c, &mut dc, &mut rc, 40.0, &c0, false);
        let seized = ev.iter().any(|e| matches!(e, Ev::D(C130DmgEvent::Seized(_))));
        t.check("no. 3 oil leak: OIL PRESS 3 lit", lit(&dc, "OIL PRESS 3") || seized, dc.lit.join(","));
        t.check(
            "no. 3 run dry: the engine seizes (hp 0, not running)",
            seized && !c.eng[2].run,
            format!("{:.2}", dc.hp("eng3")),
        );
    }
    // ---- 4. fire: handle + bottles; the AI crew pulls it
    {
        let (mut a, mut d, mut r) = air(200.0, 1500.0, 60000.0, 11);
        d.ignite(0);
        run(&mut a, &mut d, &mut r, 1.0, &c0, false);
        t.check("fire: e.fire set, FE FIRE", a.eng[0].fire == Fire::Burning, format!("{:?}", a.eng[0].fire));
        let mut res = d.pull_fire(0, &mut a, &mut r);
        run(&mut a, &mut d, &mut r, 3.0, &c0, false);
        t.check(
            "fire handle: feathered, a bottle used",
            a.eng[0].cond == Cond::Feather && d.bottles == 1.0,
            res.to_string(),
        );
        if d.fire[0] {
            res = d.pull_fire(0, &mut a, &mut r);
        }
        t.check(
            "fire: out after one or two bottles (seeded)",
            !d.fire[0] && a.eng[0].fire == Fire::Out,
            res.to_string(),
        );
        let (mut c, mut dc, mut rc) = air(200.0, 1500.0, 60000.0, 12);
        dc.ignite(3);
        let ev = run(&mut c, &mut dc, &mut rc, 12.0, &c0, true);
        let crew: Vec<String> =
            ev.iter().filter_map(|e| if let Ev::Crew(_, w) = e { Some(w.to_string()) } else { None }).collect();
        t.check(
            "AI crew: pulls no. 4 fire handle within ~4 s",
            ev.iter().any(|e| matches!(e, Ev::Crew(3, _))) && c.eng[3].cond == Cond::Feather,
            crew.join(" / "),
        );
        let (mut e, mut de, mut re) = air(200.0, 1500.0, 60000.0, 13);
        de.ignite(1);
        run(&mut e, &mut de, &mut re, 100.0, &c0, false);
        t.check(
            "fire left burning 100 s: the wing structure goes",
            de.hp("airframe") < 0.9,
            format!("{:.2}", de.hp("airframe")),
        );
    }
    // ---- 5. props: governor failure -> overspeed then pitch lock; a shot-up feather pump will not feather
    {
        let (mut a, mut d, mut r) = air(200.0, 1500.0, 60000.0, 5);
        d.set_hp("prop1", 0.3);
        let env = sky();
        let mut n_max: f64 = 0.0;
        let mut tt = 0.0;
        while tt < 8.0 {
            a.step(DT, &c0, &env);
            d.update(DT, &mut a, &mut r);
            n_max = m::max(n_max, a.eng[0].n);
            tt += DT;
        }
        t.check(
            "prop 1 governor failed: overspeed to the pitch lock (~103.5 %)",
            n_max > 1.025 && n_max < 1.12,
            format!("{:.1} %", n_max * 100.0),
        );
        t.check("prop 1: PROP 1 lamp", lit(&d, "PROP 1"), String::new());
        let (mut b, mut db, mut rb) = air(200.0, 1500.0, 60000.0, 5);
        db.set_hp("prop3", 0.1);
        b.set_cond(2, Cond::Feather);
        run(&mut b, &mut db, &mut rb, 8.0, &c0, false);
        t.check(
            "prop 3 at 10 %: will not feather (blade angle stays)",
            b.eng[2].beta < 60.0,
            format!("{:.1} deg", b.eng[2].beta),
        );
    }
    // ---- 6. hydraulics: boost, manual reversion, flaps / gear / ramp
    {
        let (mut a, mut d, mut r) = air(200.0, 1500.0, 60000.0, 5);
        d.set_hp("hydUtil", 0.0);
        d.hyd_q[0] = 0.0;
        run(&mut a, &mut d, &mut r, 1.0, &c0, false);
        t.check(
            "utility lost: UTIL HYD, controls 75 %",
            lit(&d, "UTIL HYD") && a.dm.unwrap().rate == 0.75,
            String::new(),
        );
        a.flap_sel = 0.5;
        run(&mut a, &mut d, &mut r, 6.0, &c0, false);
        t.check(
            "utility lost: the flaps will not move (FLAP JAM)",
            a.flap < 0.01 && lit(&d, "FLAP JAM"),
            format!("{:.2}", a.flap),
        );
        a.gear_cmd = 1.0;
        run(&mut a, &mut d, &mut r, 30.0, &c0, false);
        t.check(
            "utility lost: gear on the emergency extension (slow)",
            a.gear > 0.2 && a.gear < 0.4 && lit(&d, "GEAR EMER"),
            format!("{:.2}", a.gear),
        );
        let (mut b, mut db, mut rb) = air(200.0, 1500.0, 60000.0, 5);
        for (s, i) in [("hydUtil", 0), ("hydBoost", 1)] {
            db.set_hp(s, 0.0);
            db.hyd_q[i] = 0.0;
        }
        run(&mut b, &mut db, &mut rb, 1.0, &c0, false);
        let dm = b.dm.unwrap();
        t.check(
            "utility + booster lost: MAN REVERSION (rate 35 %, authority 55 %)",
            lit(&db, "MAN REVERSION") && dm.rate == 0.35 && dm.auth == 0.55,
            String::new(),
        );
        let (mut r0, mut d0, mut g0) = air(200.0, 1500.0, 60000.0, 5);
        let (mut r1, mut d1, mut g1) = air(200.0, 1500.0, 60000.0, 5);
        for (s, i) in [("hydUtil", 0), ("hydBoost", 1)] {
            d1.set_hp(s, 0.0);
            d1.hyd_q[i] = 0.0;
        }
        let roll = Ctl { roll: 1.0, ..ctl() };
        run(&mut r0, &mut d0, &mut g0, 2.0, &roll, false);
        run(&mut r1, &mut d1, &mut g1, 2.0, &roll, false);
        t.check(
            "manual reversion: full aileron gives a slower roll",
            r1.w.z.abs() < r0.w.z.abs() * 0.8 || r1.attitude().1.abs() < r0.attitude().1.abs() * 0.8,
            format!("{:.2} vs {:.2} rad", r1.attitude().1, r0.attitude().1),
        );
        let (mut c, mut dc, mut rc) = air(200.0, 1500.0, 60000.0, 5);
        dc.set_hp("ramp", 0.1);
        c.ramp_cmd = 1.0;
        run(&mut c, &mut dc, &mut rc, 5.0, &c0, false);
        t.check("ramp at 10 %: RAMP JAM, ramp stays shut", c.ramp < 0.01 && lit(&dc, "RAMP JAM"), String::new());
        let (mut e, mut de, mut re) = air(200.0, 1500.0, 60000.0, 5);
        de.set_hp("hydBoost", 0.3);
        run(&mut e, &mut de, &mut re, 40.0, &c0, false);
        t.check("booster holed: fluid gone within 40 s", de.hyd_p[1] == 0.0, format!("{:.2}", de.hyd_q[1]));
    }
    // ---- 7. fuel, electrics, avionics, airframe
    {
        let (mut a, mut d, mut r) = air(200.0, 1500.0, 60000.0, 5);
        let (mut b, mut db, mut rb) = air(200.0, 1500.0, 60000.0, 5);
        db.set_hp("fuelL", 0.3);
        run(&mut a, &mut d, &mut r, 60.0, &c0, false);
        run(&mut b, &mut db, &mut rb, 60.0, &c0, false);
        t.check(
            "left tanks at 30 %: FUEL LEAK L, extra fuel lost in 60 s",
            lit(&db, "FUEL LEAK L") && a.fuel - b.fuel > 80.0,
            format!("{:.0} lb", (a.fuel - b.fuel) * 2.2),
        );
        let (mut c, mut dc, mut rc) = air(200.0, 1500.0, 60000.0, 5);
        dc.set_hp("fuelR", 0.1);
        run(&mut c, &mut dc, &mut rc, 1.0, &c0, false);
        t.check(
            "right tanks at 10 %: FUEL PRESS 3 and 4",
            lit(&dc, "FUEL PRESS 3") && lit(&dc, "FUEL PRESS 4"),
            String::new(),
        );
        let (mut e, mut de, mut re) = air(200.0, 1500.0, 60000.0, 5);
        de.set_hp("elec", 0.25);
        run(&mut e, &mut de, &mut re, 1.0, &c0, false);
        t.check(
            "electrics 25 %: GEN OUT 2-4, no. 1 holds",
            !lit(&de, "GEN OUT 1") && lit(&de, "GEN OUT 4"),
            de.lit.join(","),
        );
        de.set_hp("elec", 0.0);
        run(&mut e, &mut de, &mut re, 1.0, &c0, false);
        t.check(
            "electrics 0: BATTERY ONLY, autopilot not available",
            lit(&de, "BATTERY ONLY") && !de.ap_ok,
            String::new(),
        );
        let (mut f, mut df, mut rf) = air(200.0, 1500.0, 60000.0, 5);
        df.set_hp("avionics", 0.2);
        run(&mut f, &mut df, &mut rf, 1.0, &c0, false);
        t.check("avionics 20 %: autopilot not available", !df.ap_ok, String::new());
    }
    // ---- 8. repair
    {
        let (mut a, mut d, mut r) = air(200.0, 1500.0, 60000.0, 5);
        for h in d.c.hp.iter_mut() {
            *h = 0.1;
        }
        d.ignite(2);
        d.oil_leak[0] = 0.02;
        run(&mut a, &mut d, &mut r, 1.0, &c0, false);
        d.repair(1.0);
        d.clear_sim(&mut a);
        run(&mut a, &mut d, &mut r, 1.0, &c0, false);
        t.check(
            "repair: all parts 100 %, no fire, bottles 2",
            d.c.hp.iter().all(|&h| h == 1.0) && !d.fire.iter().any(|&f| f) && d.bottles == 2.0 && !d.damaged(),
            String::new(),
        );
    }
    println!("\n{} pass, {} fail", t.pass, t.fail.len());
    assert!(t.fail.is_empty(), "failed: {:?}", t.fail);
}
