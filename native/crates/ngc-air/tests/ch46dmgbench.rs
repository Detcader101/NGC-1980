//! tools/ch46dmgbench.mjs ported unchanged: the CH-46E component damage (rotary::ch46play + rotary::ch46damage) on
//! the flight model: hit points map to parts, each component's effect on the sim and the caution panel, fires and the
//! bottles, the sync shaft, the transmissions running dry, the two boost systems and utility, the AFCS, the ground
//! crew's repair. The damage model's generator is the bench's `seeded(n)` (mulberry32); `Math.random` (P.hurt's share)
//! is a seeded mulberry32 here (unseeded in the bench). `cargo test -p ngc-air --test ch46dmgbench -- --nocapture`

use ngc_air::heli::HotasState;
use ngc_air::playkit::JetKeys;
use ngc_air::rotary::ch46::Env;
use ngc_air::rotary::ch46damage::{CH46_DMG_PARTS, DmgEvent, part};
use ngc_air::rotary::ch46play::{Ch46Play, HitAt, ResetOpts};
use ngc_air::rotary::rb::Ground;
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, to_fixed};
use ngc_core::rng::Mulberry32;

const DT: f64 = 1.0 / 60.0;
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}

struct B {
    pass: usize,
    fail: Vec<String>,
}
impl B {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        let head = format!("{}  {name}", if ok { "PASS" } else { "FAIL" });
        println!("{head:<78} {got}{}", if want.is_empty() { String::new() } else { format!("   (want {want})") });
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
}

fn with_flat<R>(f: impl FnOnce(&Env) -> R) -> R {
    f(&Env {
        ground: Ground { ground_y: &|_, _| 0.0, water: Some(&|_, _| false), surf_vel: None },
        mods: None,
        rho: Some(1.225),
        floats: false,
    })
}
/// the bench's `hw` (stick centred, no pedals moved, the lever) and `Math.random`
struct Bench {
    throttle: f64,
    rnd: Mulberry32,
}
impl Bench {
    fn hw(&self) -> HotasState {
        HotasState {
            throttle: Some(self.throttle),
            stick: Some((Some(0.0), Some(0.0))),
            rudder: Some(0.0),
            has_pedals: true,
            source: Some("BENCH".into()),
            actions: Some(Default::default()),
            pressed: Some(Default::default()),
            ..Default::default()
        }
    }
    /// `hoverer(seed)`: a CH-46 hovering at ~10 m on the bench's collective hand, the damage model seeded
    fn hoverer(&mut self, seed: u32) -> Ch46Play {
        let mut p = Ch46Play::new(9.81);
        with_flat(|env| {
            p.reset(&ResetOpts { pos: Some([0.0; 3]), landed: true, ..Default::default() }, Some(&env.ground))
        });
        p.dmg_rng = Some(Mulberry32::new(seed));
        self.throttle = 0.62;
        self.run(&mut p, 20.0);
        p
    }
    /// `run(P, secs)`: the damage events
    fn run(&mut self, p: &mut Ch46Play, secs: f64) -> Vec<DmgEvent> {
        let mut ev = vec![];
        let mut t = 0.0;
        let kd = JetKeys::default();
        while t < secs {
            let want = clamp((10.0 - p.s.agl) * 0.4, -1.5, 1.5);
            self.throttle = clamp(
                self.throttle
                    + want * 0.0
                    + ((want - p.s.body.vel[1]) * 0.06 * DT * 6.0 + (want - p.s.body.vel[1]) * 0.004),
                0.0,
                1.0,
            );
            let hw = self.hw();
            let rnd = &mut self.rnd;
            with_flat(|env| {
                let c = p.read(DT, &kd, Some(&hw), Some(env));
                p.step(DT, env, Some(&c), &mut || rnd.next_f64());
            });
            ev.extend(p.dmg_events.iter().copied());
            if !p.alive {
                break;
            }
            t += DT;
        }
        ev
    }
}
fn has(p: &Ch46Play, c: &str) -> bool {
    p.sys.cautions.contains(&c)
}

#[test]
fn ch46dmgbench() {
    let mut b = B { pass: 0, fail: vec![] };
    let mut bn = Bench { throttle: 0.6, rnd: Mulberry32::new(0xd46) };
    let hp = |p: &Ch46Play, id: &str| p.hp[part(id)];
    let f = to_fixed;

    // ---- 1. hit locations
    {
        let probe = Ch46Play::new(9.81);
        for (n, pt, want) in [
            ("left nacelle", [-0.8, 1.2, 4.0], "eng1"),
            ("right nacelle", [0.8, 1.2, 4.0], "eng2"),
            ("under the forward hub", [0.0, 1.5, -5.1], "fxmsn"),
            ("cabin roof mid", [0.0, 1.65, 0.0], "sync"),
            ("left sponson", [-1.45, -0.85, 0.6], "fuel"),
            ("cabin", [0.0, 0.1, 1.5], "cabin"),
            ("aft hub", [0.0, 3.1, 5.08], "rotorA"),
        ] {
            let got = CH46_DMG_PARTS[probe.zone_of(pt)].id;
            b.check(&format!("hit location: {n} -> {want}"), got == want, got.into(), "");
        }
        let mut p = Ch46Play::new(9.81);
        with_flat(|env| {
            p.reset(&ResetOpts { pos: Some([0.0; 3]), landed: true, ..Default::default() }, Some(&env.ground))
        });
        let id = CH46_DMG_PARTS[p.hurt(0.2, HitAt::Point([0.8, 1.2, 4.0]), &mut || bn.rnd.next_f64())].id;
        b.check(
            "P.hurt with a hit point damages that part",
            id == "eng2" && hp(&p, "eng2") < 1.0,
            format!("{id} {}", f(hp(&p, "eng2"), 2)),
            "",
        );
        b.check(
            "every component has zones and a source",
            CH46_DMG_PARTS.iter().all(|p| !p.zones.is_empty() && !p.src.is_empty()),
            format!("{} parts", CH46_DMG_PARTS.len()),
            "",
        );
    }
    // ---- 2. a clean hover: no damage captions
    {
        let p = bn.hoverer(3);
        let bad: Vec<&str> = p
            .sys
            .cautions
            .iter()
            .copied()
            .filter(|c| ["CHIP", "HYD", "SAS OFF", "AFCS OFF", "XMSN OIL", "FUEL PRESS"].iter().any(|k| c.contains(k)))
            .collect();
        b.check(
            "clean hover: airborne, no damage captions",
            !p.s.landed && p.s.agl > 5.0 && bad.is_empty(),
            format!("agl {} m  {}", f(p.s.agl, 1), if bad.is_empty() { "none".into() } else { bad.join(",") }),
            "",
        );
    }
    // ---- 3. engines: power, fire, bottles
    {
        let mut a = bn.hoverer(3);
        let mut c = bn.hoverer(3);
        c.hp[part("eng1")] = 0.3;
        bn.run(&mut a, 5.0);
        bn.run(&mut c, 5.0);
        let r = c.s.eng[0].p / m::max(1.0, a.s.eng[0].p);
        b.check(
            "no 1 at 30 %: its power share down, NO 1 ENG CHIP",
            r < 0.75 && has(&c, "NO 1 ENG CHIP"),
            format!("{} %", f(r * 100.0, 0)),
            "",
        );
        let mut fz = bn.hoverer(7);
        fz.hp[part("eng2")] = 0.3;
        fz.dmg.ignite(1);
        bn.run(&mut fz, 3.0);
        b.check(
            "fire: no 2 burning, the engine eaten",
            fz.dmg.fire[1] == 1.0 && hp(&fz, "eng2") < 0.3,
            f(hp(&fz, "eng2"), 2),
            "",
        );
        let msg = fz.extinguish(&mut || bn.rnd.next_f64());
        bn.run(&mut fz, 1.0);
        b.check("O: a bottle, the engine shut down (ECL off)", fz.dmg.bottles == 1.0 && fz.sys.ecl[1] == 0.0, msg, "");
        if fz.dmg.fire[1] != 0.0 {
            fz.extinguish(&mut || bn.rnd.next_f64());
        }
        b.check(
            "fire out with one or two bottles (seeded)",
            fz.dmg.fire[1] == 0.0,
            format!("bottles left {}", js_num_str(fz.dmg.bottles)),
            "",
        );
        let mut g = bn.hoverer(8);
        g.dmg.ignite(0);
        bn.run(&mut g, 75.0);
        b.check(
            "fire left 75 s: the airframe (cabin) burning",
            hp(&g, "cabin") < 1.0 && hp(&g, "eng1") == 0.0,
            format!("cabin {}", f(hp(&g, "cabin"), 2)),
            "",
        );
    }
    // ---- 4. the sync shaft
    {
        let mut p = bn.hoverer(3);
        p.hp[part("sync")] = 0.0;
        bn.run(&mut p, 1.0);
        b.check(
            "sync shaft failed with the rotors turning: the aircraft is lost",
            !p.alive && p.dead.contains("SYNC SHAFT"),
            p.dead.clone(),
            "",
        );
        let mut lost = 0;
        for i in 0..8 {
            let mut q = bn.hoverer(20 + i);
            q.hp[part("sync")] = 0.05;
            bn.run(&mut q, 60.0);
            if !q.alive && q.dead.contains("SYNC") {
                lost += 1;
            }
        }
        b.check(
            "sync shaft at 5 %: lets go under torque within a minute (most runs)",
            lost >= 4,
            format!("{lost}/8"),
            "",
        );
        let mut r = bn.hoverer(3);
        r.hp[part("sync")] = 0.5;
        bn.run(&mut r, 30.0);
        b.check("sync shaft at 50 %: holds (vibration only)", r.alive && hp(&r, "sync") == 0.5, String::new(), "");
    }
    // ---- 5. transmissions running dry
    {
        let mut p = bn.hoverer(3);
        p.hp[part("axmsn")] = 0.3;
        bn.run(&mut p, 5.0);
        b.check(
            "aft xmsn at 30 %: XMSN OIL HOT + AFT XMSN CHIP",
            has(&p, "XMSN OIL HOT") && has(&p, "AFT XMSN CHIP"),
            String::new(),
            "",
        );
        let ev = bn.run(&mut p, 100.0);
        b.check(
            "aft xmsn at 30 %: seizes within ~100 s if she is not landed",
            ev.iter().any(|e| e.e == "seized") || hp(&p, "axmsn") == 0.0,
            f(hp(&p, "axmsn"), 3),
            "",
        );
    }
    // ---- 6. hydraulics and AFCS
    {
        let mut a = bn.hoverer(3);
        a.hp[part("hyd")] = 0.0;
        bn.run(&mut a, 1.0);
        b.check(
            "No 1 boost gone: NO 1 HYD PRESS only, AFCS and SAS still on",
            has(&a, "NO 1 HYD PRESS") && !has(&a, "NO 2 HYD PRESS") && !has(&a, "SAS OFF"),
            String::new(),
            "",
        );
        let mut c = bn.hoverer(3);
        c.hp[part("hyd")] = 0.0;
        c.hp[part("hyd2")] = 0.0;
        bn.run(&mut c, 1.0);
        b.check(
            "both boost systems gone: NO 1 + NO 2 HYD PRESS, SAS OFF",
            has(&c, "NO 2 HYD PRESS") && has(&c, "SAS OFF"),
            String::new(),
            "",
        );
        let mut u = bn.hoverer(3);
        u.hp[part("util")] = 0.1;
        bn.run(&mut u, 1.0);
        b.check("utility at 10 %: UTIL HYD PRESS", has(&u, "UTIL HYD PRESS"), js_num_str(u.sys.util_psi), "");
        let mut d = bn.hoverer(3);
        d.hp[part("afcs")] = 0.3;
        let ev = bn.run(&mut d, 1.0);
        b.check(
            "AFCS at 30 %: AFCS off, AFCS OFF caption, will not re-engage",
            !d.sys.afcs && has(&d, "AFCS OFF") && ev.iter().any(|e| e.e == "afcsFail"),
            String::new(),
            "",
        );
        d.sys.afcs = true;
        bn.run(&mut d, 0.1);
        b.check("AFCS at 30 %: re-engaging drops it again", !d.sys.afcs, String::new(), "");
    }
    // ---- 7. repair
    {
        let mut p = bn.hoverer(3);
        p.hp.fill(0.4);
        p.dmg.ignite(0);
        p.extinguish(&mut || bn.rnd.next_f64());
        let mut t = 0.0;
        while t < 4.0 {
            p.repair(0.1);
            t += 0.1;
        }
        b.check(
            "ground crew: every part back, fires out, bottles refilled",
            !p.damaged() && !p.dmg.damaged(),
            format!("bottles {}", js_num_str(p.dmg.bottles)),
            "",
        );
    }
    println!("\n{} pass, {} fail", b.pass, b.fail.len());
    assert!(b.fail.is_empty(), "ch46dmgbench: {:?}", b.fail);
}
