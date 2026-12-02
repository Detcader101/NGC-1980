//! tools/simbench.mjs (parts 1 and 2) on native wars (moved from ngc-war's tests/nativewar.rs), thresholds unchanged:
//! determinism, another seed, the doctrine copy replaying war.js think(), no NaN / runaways, both commanders acting,
//! research under tech=default, Tomcats only after FLEET AIR DEFENCE, the TASK FORCE taking islands, first contact
//! inside 8 minutes, every sample finite, the speed. The checks read the telemetry's record as the JS's read
//! `T.finish`. Part 3 (the baked ground against the exact one) is ngc-war's tests/zonebench.rs.
//!
//! Determinism is checked on the war's digest (its whole state at the end and the dice drawn), where the JS hashes the
//! record (samples, decisions, built, lost, dice, time); the doctrine copy's check compares the war, as the JS's
//! compares the record less the copy's own decision log.
mod common;

use common::{Cfg, Outcome, run_war, summary};
use ngc_sim::bake_ground;

#[test]
fn simbench_native() {
    let grid = bake_ground();
    let mut pass = 0;
    let mut check = |ok: bool, what: &str, detail: String| {
        println!("{} {what}  ({detail})", if ok { "ok  " } else { "FAIL" });
        assert!(ok, "simbench: {what}: {detail}");
        pass += 1;
    };
    let base = |seed| Cfg::new(seed, 7.0);
    // 1. determinism, and the RUNAWAY doctrine copy vs war.js's own commander
    let a = run_war(base(21), &grid);
    let b = run_war(base(21), &grid);
    let c = run_war(base(22), &grid);
    let d = run_war(Cfg { red_copy: true, ..base(21) }, &grid);
    let e = run_war(Cfg { minutes: 20.0, tech_default: true, ..base(21) }, &grid);
    summary("simbench a (seed 21, 7 min)", base(21), &a);
    check(
        a.digest == b.digest && a.dice == b.dice,
        "same seed, same war",
        format!("{:016x} / {:016x}, {} dice", a.digest, b.digest, a.dice),
    );
    check(a.digest != c.digest, "another seed, another war", format!("{:016x}", c.digest));
    check(
        d.digest == a.digest,
        "the RUNAWAY doctrine copy at DEFAULT knobs replays war.js think() exactly",
        format!("{:016x} / {:016x}", d.digest, a.digest),
    );
    check(
        a.bad.is_none() && a.anomalies.is_empty() && c.bad.is_none(),
        "no NaN, no runaway units, no errors",
        format!("{:?} {:?} {:?}", a.bad, a.anomalies, c.bad),
    );
    let orders1 = a.record.decisions.iter().filter(|x| x.side == 1).count();
    check(
        orders1 > 5 && a.spent_drone > 0.0,
        "the TASK FORCE commander gives orders and spends",
        format!("{} orders, {} on Sea Knights", orders1, a.spent_drone),
    );
    let built2 = |o: &Outcome, k: &str| o.record.built.get(2, k).unwrap_or(0.0);
    check(
        built2(&a, "transport") + built2(&a, "gunship") > 0.0,
        "the RUNAWAY commander builds",
        format!("{:?}", a.record.built.0),
    );
    check(
        !e.research[1].is_empty() && !e.research[2].is_empty(),
        "under tech=default both sides complete research",
        format!("TF {:?}  RW {:?}", e.research[1], e.research[2]),
    );
    {
        let cap = e.research[1].iter().find(|x| x.0 == "p.cap").map_or(1e9, |x| x.1);
        let first = e.record.decisions.iter().find(|x| x.side == 1 && x.what.contains("TOMCAT")).map_or(1e9, |x| x.t);
        let shrike_ok = !(built2(&e, "shrike") > 0.0 && !e.research[2].iter().any(|x| x.0 == "e.shrike"));
        check(
            first >= cap - 2.0 && shrike_ok,
            "tech=default: Tomcats only after FLEET AIR DEFENCE, no SHRIKEs without their research",
            format!("first Tomcat {first:.0} s, research done {cap:.0} s"),
        );
    }
    // 2. a longer war
    let lc = Cfg::new(4, 20.0);
    let l = run_war(lc, &grid);
    summary("simbench L (seed 4, 20 min)", lc, &l);
    let own0 = l.record.samples[0].own[1];
    let own1 = l.record.samples.iter().map(|s| s.own[1]).fold(f64::MIN, f64::max);
    check(own1 > own0, "the TASK FORCE CPU takes islands", format!("{own0} -> {own1} at best"));
    let first = l.record.first.shot;
    check(
        first.is_some_and(|t| t < 480.0),
        "first contact inside 8 minutes",
        format!("{:.1} min", first.unwrap_or(f64::NAN) / 60.0),
    );
    check(
        l.record.samples.iter().all(|s| (s.s1 + s.s2 + s.m1 + s.m2).is_finite()),
        "every sample finite",
        String::new(),
    );
    let per_hour = l.wall / (l.time / 3600.0);
    check(
        per_hour < 600.0,
        "speed: a simulated hour in under 10 real minutes on one thread",
        format!("{:.1} s per simulated hour", per_hour),
    );
    println!("simbench (native): {pass} checks pass");
}
