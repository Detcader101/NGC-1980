//! tools/sr71dmgbench.mjs ported unchanged: the SR-71A component damage model (sr71damage.rs, its zones from
//! sr71geo's numbers) against the flight model (sr71.rs): every component is hit and its effect on the sim and the
//! cockpit lamps is checked. `cargo test -p ngc-air --test sr71dmgbench -- --nocapture`

use ngc_air::sr71::{ApPitch, Chute, Ctl, Env, LB, Rand, ResetOpts, Sr71, k_eq, world_h_of_ft};
use ngc_air::sr71damage::{Sr71Damage, Sr71DmgEvent, Sr71Geo, sr71_parts};
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_models_air::sr71geo::{G, to_y, to_z};

const DT: f64 = 1.0 / 50.0;
struct T {
    pass: usize,
    fail: Vec<String>,
}
impl T {
    fn check(&mut self, name: &str, ok: bool, got: String) {
        println!("{}  {name:<70} {got}", if ok { "PASS" } else { "FAIL" });
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
}
fn geo() -> Sr71Geo {
    Sr71Geo {
        nac_bl: G::NAC_BL,
        nac_y: G::NAC_Y,
        nac_tilt: G::NAC_TILT,
        x_cg: G::X_CG,
        y_cg: G::Y_CG,
        chute_x: G::CHUTE_X,
    }
}
fn sky() -> Env<'static> {
    Env { ground_y: &|_, _| -1e5, water: Some(&|_, _| false) }
}
fn ctl() -> Ctl {
    Ctl { throttle: Some([0.85, 0.85]), ..Ctl::default() }
}
/// Mach 3.1 / 75,000 ft cruise, both J58s in AB, the autopilot on Mach hold; a fresh damage model
struct Rig {
    a: Sr71,
    d: Sr71Damage,
    r: Mulberry32,
}
fn cruise(seed: u32) -> Rig {
    let mut a = Sr71::new(9.80665, seed);
    a.rand = Rand::Mulberry(Mulberry32::new(seed));
    let h = world_h_of_ft(75000.0);
    let a_s = (1.4 * 287.05 * 216.65 + 0.001 * 0.0_f64).sqrt();
    a.reset(
        Vector3::new(0.0, h, 0.0),
        0.0,
        3.1 * a_s / k_eq(),
        &ResetOpts {
            fuel: Some(50000.0 / LB),
            gear: 0.0,
            thr: 0.85,
            pitch: 0.05,
            skin_t: 300.0,
            ..ResetOpts::default()
        },
    );
    a.ap.on = true;
    a.ap.pitch = ApPitch::Mach;
    a.ap.mach = 3.1;
    a.ap.roll_hdg = true;
    a.ap.hdg = 0.0;
    Rig { a, d: Sr71Damage::new(&geo()), r: Mulberry32::new(seed + 1) }
}
fn run(g: &mut Rig, secs: f64, c: &Ctl) -> Vec<Sr71DmgEvent> {
    let env = sky();
    let mut evs = Vec::new();
    let mut t = 0.0;
    while t < secs {
        g.a.step(DT, c, &env);
        evs.extend(g.d.update(DT, &mut g.a, &mut g.r));
        t += DT;
    }
    evs
}
fn lit(d: &Sr71Damage, l: &str) -> bool {
    d.lit.contains(&l)
}

#[test]
fn sr71dmgbench() {
    let mut t = T { pass: 0, fail: vec![] };
    let c0 = ctl();
    // ---- 1. hit locations: model-frame points on the parts map to their components
    {
        let mut g = cruise(7);
        let bl = G::NAC_BL;
        let n_y = to_y(2.0 + 0.022 * (24.0 - 20.0));
        for (n, p, want) in [
            ("left nacelle -> engL", [-bl, n_y, to_z(24.0)], "engL"),
            ("right nacelle -> engR", [bl, n_y, to_z(24.0)], "engR"),
            ("left spike -> inletL", [-bl, to_y(2.0), to_z(18.0)], "inletL"),
            ("spine mid -> fuel", [0.0, to_y(2.3), to_z(18.0)], "fuel"),
            ("canopy -> canopy", [0.0, to_y(2.9), to_z(6.5)], "canopy"),
            ("nose -> recon (OBC)", [0.0, to_y(1.95), to_z(2.0)], "recon"),
            ("main gear well -> gear", [2.5, to_y(1.1), to_z(22.7)], "gear"),
            ("chute bay -> chute", [0.0, to_y(3.0), to_z(G::CHUTE_X)], "chute"),
            ("outer wing -> airframe", [-6.5, to_y(1.58), to_z(21.0)], "airframe"),
        ] {
            let got = g.d.c.table[g.d.c.zone_of(&p, &mut g.r)].id.clone();
            t.check(&format!("hit location: {n}"), got == want, got);
        }
        let parts = sr71_parts(&geo());
        t.check(
            "every component has a hit zone and a source",
            parts.iter().all(|p| !p.0.zones.is_empty() && !p.2.is_empty()),
            format!("{} parts", parts.len()),
        );
    }
    // ---- 2. a clean cruise lights nothing and leaves the sim alone
    {
        let mut g = cruise(7);
        run(&mut g, 30.0, &c0);
        t.check(
            "clean cruise: no damage lamps, no master caution",
            g.d.lit.is_empty() && !g.d.caution && !g.d.warning,
            g.d.lit.join(","),
        );
        let dm = g.a.dm.unwrap();
        t.check(
            "clean cruise: full thrust factor, rate 1",
            dm.thrust[0] == 1.0 && dm.rate == 1.0,
            format!("{} / {}", dm.thrust[0], dm.rate),
        );
    }
    // ---- 3. engine damage: thrust, oil pressure, EGT
    {
        let mut a = cruise(7);
        let mut b = cruise(7);
        b.d.set_hp("engL", 0.3);
        run(&mut a, 5.0, &c0);
        run(&mut b, 5.0, &c0);
        let r = b.a.eng[0].thrust / a.a.eng[0].thrust;
        t.check("engL at 30 %: thrust ~55 % of a sound J58", r > 0.45 && r < 0.65, format!("{:.0} %", r * 100.0));
        t.check(
            "engL at 30 %: L OIL PRESS lit, oil gauge factor < 0.5",
            lit(&b.d, "L OIL PRESS") && b.d.oil[0] < 0.5,
            format!("{:.2}", b.d.oil[0]),
        );
        t.check(
            "engL at 30 %: EGT up >= 80 C",
            b.a.eng[0].egt - a.a.eng[0].egt > 80.0,
            format!("{:.0} C", b.a.eng[0].egt - a.a.eng[0].egt),
        );
        t.check(
            "asymmetric thrust yaws her (rate toward the weak engine)",
            (b.a.w.z - a.a.w.z).abs() > 1e-4 || (b.a.attitude().2 - a.a.attitude().2).abs() > 1e-3,
            format!("{:.4} rad", b.a.attitude().2 - a.a.attitude().2),
        );
    }
    // ---- 4. engine fire: FIRE light + MASTER WARNING; EMER FUEL SHUTOFF puts it out; left burning, the wing goes
    {
        let mut g = cruise(7);
        g.d.set_hp("engL", 0.3);
        g.d.ignite(0);
        run(&mut g, 1.0, &c0);
        t.check(
            "fire: L FIRE lamp + master warning",
            g.d.fire[0] && g.d.warning,
            g.d.cautions().into_iter().take(3).collect::<Vec<_>>().join(","),
        );
        g.d.shutoff_toggle(0);
        let evs = run(&mut g, 15.0, &c0);
        t.check(
            "fire: fuel shutoff -> engine shut down",
            !g.a.eng[0].run && evs.contains(&Sr71DmgEvent::Flameout(0, true)),
            g.a.eng[0].run.to_string(),
        );
        t.check(
            "fire: out within 15 s of the shutoff",
            !g.d.fire[0] && evs.iter().any(|e| matches!(e, Sr71DmgEvent::FireOut(_))),
            g.d.fire[0].to_string(),
        );
        t.check("fire: L FUEL SHUTOFF caution", lit(&g.d, "L FUEL SHUTOFF"), String::new());
        let mut c = cruise(7);
        c.d.set_hp("engL", 0.3);
        c.d.ignite(0);
        run(&mut c, 90.0, &c0);
        t.check(
            "fire left burning 90 s: the structure fails (A.damage >= 1)",
            c.a.damage >= 1.0,
            format!("{:.2}", c.a.damage),
        );
    }
    // ---- 5. inlet damage: the spike sticks, unstarts come often, no restart when it is wrecked
    {
        let mut a = cruise(3);
        let mut b = cruise(3);
        b.d.set_hp("inletR", 0.3);
        run(&mut a, 1.0, &c0);
        run(&mut b, 1.0, &c0);
        let s0 = b.a.eng[1].spike;
        b.a.eng[1].spike = s0 - 0.2;
        run(&mut b, 4.0, &c0);
        t.check(
            "inletR at 30 %: the spike stays where it is (actuator)",
            (b.a.eng[1].spike - (s0 - 0.2)).abs() < 1e-6,
            format!("{:.1} in", b.a.eng[1].spike * 26.0),
        );
        let mut n1 = 0;
        let env = sky();
        for i in 0..10 {
            let mut x = cruise(100 + i);
            let mut y = cruise(100 + i);
            y.d.set_hp("inletL", 0.3);
            run(&mut x, 20.0, &c0);
            let mut tt = 0.0;
            while tt < 20.0 {
                y.a.step(DT, &c0, &env);
                y.d.update(DT, &mut y.a, &mut y.r);
                n1 += y.a.events.iter().filter(|e| e.e == "unstart").count();
                tt += DT;
            }
        }
        t.check("inletL at 30 %: unstarts in 10 x 20 s of cruise", n1 >= 3, format!("{n1} unstarts"));
        let mut c = cruise(7);
        c.d.set_hp("inletL", 0.1);
        c.a.force_unstart = Some(0);
        run(&mut c, 12.0, &c0);
        t.check(
            "inletL at 10 %: the unstart will not restart",
            c.a.eng[0].unstart == 1.0,
            format!("{}", c.a.eng[0].unstart),
        );
    }
    // ---- 6. fuel: holed tanks leak, the LN2 runs down, TANK PRESS / LN2 QTY LOW
    {
        let mut a = cruise(7);
        let mut b = cruise(7);
        b.d.set_hp("fuel", 0.3);
        run(&mut a, 60.0, &c0);
        run(&mut b, 60.0, &c0);
        let extra = (a.a.fuel - b.a.fuel) * LB;
        t.check("fuel at 30 %: extra JP-7 lost in 60 s", extra > 500.0, format!("{extra:.0} lb"));
        t.check("fuel at 30 %: TANK PRESS lit", lit(&b.d, "TANK PRESS"), String::new());
        b.d.ln2 = 0.1;
        run(&mut b, 1.0, &c0);
        t.check("LN2 low: LN2 QTY LOW lit", lit(&b.d, "LN2 QTY LOW"), String::new());
    }
    // ---- 7. hydraulics: A / B (surfaces), L (gear), lamps
    {
        let mut one = cruise(7);
        one.d.set_hp("hydA", 0.0);
        one.d.hyd_q[0] = 0.0;
        run(&mut one, 1.0, &c0);
        let rate = one.a.dm.unwrap().rate;
        t.check(
            "A hydraulics gone: A HYD lamp, surface rate 55 %",
            lit(&one.d, "A HYD") && rate == 0.55,
            format!("{rate}"),
        );
        let mut both = cruise(7);
        for (s, i) in [("hydA", 0), ("hydB", 1)] {
            both.d.set_hp(s, 0.0);
            both.d.hyd_q[i] = 0.0;
        }
        run(&mut both, 1.0, &c0);
        let rate = both.a.dm.unwrap().rate;
        t.check(
            "A and B gone: FLT CONT HYD warning, surfaces trail (rate 4 %)",
            lit(&both.d, "FLT CONT HYD") && both.d.warning && rate < 0.05,
            format!("{rate}"),
        );
        let mut leak = cruise(7);
        leak.d.set_hp("hydB", 0.3);
        run(&mut leak, 40.0, &c0);
        t.check(
            "B hydraulics holed: the fluid bleeds away, pressure lost within 40 s",
            leak.d.hyd_p[1] == 0.0 && leak.d.hyd_q[1] < 0.65,
            format!("{:.2}", leak.d.hyd_q[1]),
        );
        let half = Ctl { throttle: Some([0.5, 0.5]), ..Ctl::default() };
        let mut g = cruise(7);
        g.a.reset(
            Vector3::new(0.0, 3000.0, 0.0),
            0.0,
            120.0,
            &ResetOpts { gear: 0.0, thr: 0.5, ..ResetOpts::default() },
        );
        g.d.set_hp("hydL", 0.0);
        g.d.hyd_q[2] = 0.0;
        g.a.gear_cmd = 1.0;
        let env = sky();
        let mut tt = 0.0;
        while g.a.gear < 0.99 && tt < 60.0 {
            g.a.step(DT, &half, &env);
            g.d.update(DT, &mut g.a, &mut g.r);
            tt += DT;
        }
        t.check(
            "L hydraulics gone: gear down on the alternate extension, slower than 12 s",
            tt > 20.0 && tt < 35.0,
            format!("{tt:.1} s"),
        );
        let mut j = cruise(7);
        j.a.reset(
            Vector3::new(0.0, 3000.0, 0.0),
            0.0,
            120.0,
            &ResetOpts { gear: 0.0, thr: 0.5, ..ResetOpts::default() },
        );
        j.d.set_hp("gear", 0.1);
        j.a.gear_cmd = 1.0;
        run(&mut j, 20.0, &half);
        t.check("gear at 10 %: jammed up, GEAR lamp", j.a.gear < 0.01 && lit(&j.d, "GEAR"), format!("{:.2}", j.a.gear));
    }
    // ---- 8. electrics, SAS, ANS, sensors, canopy, chute
    {
        let mut e1 = cruise(7);
        e1.d.set_hp("elec", 0.4);
        run(&mut e1, 1.0, &c0);
        t.check("electrics 40 %: L GEN OUT only", lit(&e1.d, "L GEN OUT") && !lit(&e1.d, "R GEN OUT"), String::new());
        let mut e2 = cruise(7);
        e2.d.set_hp("elec", 0.1);
        let ev2 = run(&mut e2, 1.0, &c0);
        t.check(
            "electrics 10 %: both gens out, EMER BUS, autopilot off, OBC FAIL",
            lit(&e2.d, "EMER BUS") && !e2.a.ap.on && ev2.contains(&Sr71DmgEvent::ApOff) && lit(&e2.d, "OBC FAIL"),
            e2.d.lit.iter().take(5).copied().collect::<Vec<_>>().join(","),
        );
        let mut s = cruise(7);
        s.d.set_hp("sas", 0.25);
        run(&mut s, 1.0, &c0);
        t.check(
            "SAS 25 %: PITCH SAS + YAW SAS lamps, dampers off, autopilot off",
            lit(&s.d, "PITCH SAS") && lit(&s.d, "YAW SAS") && !s.a.sas[0] && !s.a.sas[2] && !s.a.ap.on,
            String::new(),
        );
        let mut n = cruise(7);
        n.d.set_hp("ans", 0.1);
        let evn = run(&mut n, 1.0, &c0);
        t.check(
            "ANS 10 %: ANS FAIL, heading hold drops to attitude",
            lit(&n.d, "ANS FAIL")
                && !n.a.ap.roll_hdg
                && evn.contains(&Sr71DmgEvent::AnsFail)
                && n.d.mods.unwrap().nav_err.is_none(),
            String::new(),
        );
        let mut r = cruise(7);
        r.d.set_hp("recon", 0.5);
        run(&mut r, 1.0, &c0);
        let rk = r.d.mods.unwrap().recon_k;
        t.check("sensors 50 %: camera strip 70 %", (rk - 0.7).abs() < 1e-6, format!("{rk}"));
        r.d.set_hp("recon", 0.1);
        run(&mut r, 1.0, &c0);
        t.check("sensors 10 %: OBC FAIL", r.d.mods.unwrap().recon_k == 0.0 && lit(&r.d, "OBC FAIL"), String::new());
        let mut c = cruise(7);
        c.d.set_hp("canopy", 0.3);
        run(&mut c, 20.0, &c0);
        t.check(
            "canopy cracked: CANOPY UNSAFE, cabin climbs past 30,000 ft",
            lit(&c.d, "CANOPY UNSAFE") && lit(&c.d, "CABIN ALT"),
            format!("{} ft", ngc_core::jsmath::round(c.d.cabin_alt)),
        );
        let mut ch = cruise(7);
        ch.a.reset(Vector3::new(0.0, 0.0, 0.0), 0.0, 0.0, &ResetOpts::default());
        ch.d.set_hp("chute", 0.2);
        ch.d.update(DT, &mut ch.a, &mut ch.r);
        let dep = ch.a.deploy_chute();
        t.check("chute at 20 %: the chute fails to deploy", !dep && ch.a.chute == Chute::Failed, String::new());
    }
    // ---- 9. fragments from a burst: the side facing it takes the hits; repair restores everything
    {
        let (mut left, mut right) = (0, 0);
        for i in 0..40 {
            let mut g = cruise(200 + i);
            let ids = g.d.burst(&[-1.0, 0.0, 0.0], 1.0, None, &mut g.r);
            for id in ids {
                if id.ends_with('L') || id.ends_with('A') {
                    left += 1;
                }
                if id.ends_with('R') || id.ends_with('B') {
                    right += 1;
                }
            }
        }
        t.check(
            "burst from the left: left-side parts hit more than right",
            left as f64 > right as f64 * 1.5,
            format!("{left} L / {right} R"),
        );
        let mut g = cruise(7);
        for h in g.d.c.hp.iter_mut() {
            *h = 0.1;
        }
        g.d.ignite(1);
        run(&mut g, 0.5, &c0);
        g.d.repair(1.0);
        g.a.damage = 0.0;
        run(&mut g, 0.5, &c0);
        t.check(
            "repair: every part back to 100 %, no fire, lamps out",
            g.d.c.hp.iter().all(|&h| h == 1.0)
                && !g.d.fire[1]
                && !lit(&g.d, "R FIRE")
                && !g.d.lit.iter().any(|l| *l != "L GEN OUT" && *l != "R GEN OUT"),
            g.d.lit.join(","),
        );
    }
    println!("\n{} pass, {} fail", t.pass, t.fail.len());
    assert!(t.fail.is_empty(), "failed: {:?}", t.fail);
}
