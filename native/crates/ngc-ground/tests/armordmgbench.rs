//! tools/armordmgbench.mjs ported whole: armordamage.js on the M60A3 and M113A2 (road wheels, final drives, the
//! stabiliser, fuel leaks, engine oil, the field repair) and real hits through the armour.
#![recursion_limit = "512"]

mod common;

use common::tank::*;
use common::{Bench, fx};
use ngc_core::jsmath;
use ngc_ground::armor::ballistics::{Hit, kill_state, round};
use ngc_ground::armor::trackfm::TEvent;

fn mk(veh: &str) -> (V, E) {
    let mut t = make(veh);
    let mut e = flat("paved");
    t.reset(0.0, 0.0, 0.0, Some(&mut e), &r0());
    run(&mut t, &mut e, 2.0, |_, _| park(), go);
    (t, e)
}
fn runev(t: &mut V, e: &mut E, secs: f64, ctl: impl FnMut(&V, f64) -> In) -> Vec<TEvent> {
    let mut out = Vec::new();
    run(t, e, secs, ctl, |_, _, ev| {
        out.extend_from_slice(ev);
        true
    });
    out
}
fn drive(veh: &str) -> impl FnMut(&V, f64) -> In {
    let r = if veh == "m113" { "1-2" } else { "L" };
    move |t, _| In {
        throttle: Some(jsmath::max(0.0, jsmath::min(1.0, 0.35 + (5.0 - t.fm().out.fwd) * 0.8))),
        range: Some(r),
        park: Some(false),
        ..In::default()
    }
}
fn armor(v: &mut V) -> &mut ngc_ground::armor::ballistics::Armor {
    match v {
        V::M60(t) => &mut t.armor,
        V::M113(t) => &mut t.armor,
    }
}
fn set(v: &mut V, id: &str, hp: f64) {
    armor(v).comp_mut(id).unwrap().hp = hp;
}
fn status(v: &mut V) -> Vec<String> {
    match v {
        V::M60(t) => t.dmg_x.status(&t.armor),
        V::M113(t) => t.dmg_x.status(&t.armor),
    }
}
fn oil(v: &V) -> f64 {
    match v {
        V::M60(t) => t.dmg_x.oil,
        V::M113(t) => t.dmg_x.oil,
    }
}

#[test]
fn armordmgbench() {
    let mut b = Bench::new();
    for veh in ["m60", "m113"] {
        let name = if veh == "m60" { "M60A3" } else { "M113A2" };
        let nw = if veh == "m60" { 6 } else { 5 };
        println!("\n--- {name} ---");
        {
            let (mut t, _) = mk(veh);
            let a = armor(&mut t);
            let ok = a.comps.iter().filter(|c| c.kind == "wheel").count() == 2 * nw
                && a.comp("finalL").is_some()
                && a.comp("finalR").is_some()
                && (veh != "m60" || a.comp("stab").is_some());
            b.check(
                &format!(
                    "{name}: {nw} road wheels a side, two final drives{} in the component table",
                    if veh == "m60" { ", the stabiliser" } else { "" }
                ),
                ok,
                "",
                "",
            );
        }
        {
            let (mut a, mut ea) = mk(veh);
            runev(&mut a, &mut ea, 15.0, drive(veh));
            let st = status(&mut a);
            b.check(
                &format!("{name}: clean - drives (L range on the M60), no damage words"),
                a.fm().out.fwd * KMH > 10.0 && st.is_empty(),
                &format!("{} km/h", fx(a.fm().out.fwd * KMH, 1)),
                "",
            );
            let (mut c1, mut e1) = mk(veh);
            set(&mut c1, "rwL1", 0.0);
            runev(&mut c1, &mut e1, 15.0, drive(veh));
            b.check(
                &format!("{name}: one left road wheel off - still drives, the wheel carries nothing"),
                c1.fm().out.fwd * KMH > 12.0 && c1.fm().wheels[0][1].hp == 0.0 && !c1.fm().dmg.thrown[0],
                &format!("{} km/h", fx(c1.fm().out.fwd * KMH, 1)),
                "",
            );
            let (mut c, mut ec) = mk(veh);
            for i in [1, 2, 3] {
                set(&mut c, &format!("rwR{i}"), 0.0);
            }
            let ev = runev(&mut c, &mut ec, 3.0, drive(veh));
            let thrown = c.fm().dmg.thrown[1];
            let ok = if thrown && ev.iter().any(|e| e.ty == "thrown") && !kill_state(armor(&mut c)).m {
                true
            } else {
                thrown
            };
            b.check(
                &format!("{name}: three right road wheels off - the track is thrown (mobility kill)"),
                ok,
                &format!("{thrown}"),
                "",
            );
            let (mut d, mut ed) = mk(veh);
            set(&mut d, "finalL", 0.0);
            runev(&mut d, &mut ed, 15.0, drive(veh));
            b.check(
                &format!("{name}: left final drive gone - the differential spins it, no drive"),
                d.fm().out.fwd.abs() * KMH < 2.0,
                &format!("{} km/h", fx(d.fm().out.fwd * KMH, 1)),
                "",
            );
            let fid = if veh == "m60" { "fuelL" } else { "fuel" };
            let (mut e, mut ee) = mk(veh);
            let f0 = e.fm().eng.fuel;
            set(&mut e, fid, 0.1);
            runev(&mut e, &mut ee, 60.0, |_, _| park());
            let lost = f0 - e.fm().eng.fuel;
            let (mut base, mut eb) = mk(veh);
            let b0 = base.fm().eng.fuel;
            runev(&mut base, &mut eb, 60.0, |_, _| park());
            let extra = lost - (b0 - base.fm().eng.fuel);
            b.check(
                &format!("{name}: holed fuel tank - leaks (60 s idling)"),
                extra > 10.0 && status(&mut e).iter().any(|s| s == "FUEL LEAK"),
                &format!("{} L extra", fx(extra, 0)),
                "",
            );
            let (mut g, mut eg) = mk(veh);
            set(&mut g, "engine", 0.2);
            runev(&mut g, &mut eg, 240.0, |_, _| park());
            let ehp = armor(&mut g).hp("engine");
            b.check(
                &format!("{name}: engine at 20 % - loses its oil and stops within 4 min"),
                ehp == 0.0 && !g.fm().eng.running,
                &format!("oil {}, engine {}", fx(oil(&g), 2), fx(ehp, 2)),
                "",
            );
            let (mut r, mut er) = mk(veh);
            for c in armor(&mut r).comps.iter_mut() {
                c.hp = 0.2;
            }
            match &mut r {
                V::M60(t) => t.fm.dmg.thrown = [true, true],
                V::M113(t) => t.fm.dmg.thrown = [true, true],
            }
            runev(&mut r, &mut er, 0.2, |_, _| park());
            let mut tt = 0.0;
            while tt < 30.0 {
                match &mut r {
                    V::M60(t) => {
                        let parts = ngc_ground::armor::armordamage::VehParts {
                            drive_k: &mut t.drive_k,
                            gyro: Some(&mut t.gyro),
                            fire_where: &mut t.fire.where_,
                            fire_halon: Some(&mut t.fire.halon),
                            bailed: Some(&mut t.bailed),
                        };
                        t.dmg_x.repair(0.1, &mut t.fm, &mut t.armor, parts);
                    }
                    V::M113(t) => {
                        let parts = ngc_ground::armor::armordamage::VehParts {
                            drive_k: &mut t.drive_k,
                            gyro: None,
                            fire_where: &mut t.fire_where,
                            fire_halon: None,
                            bailed: None,
                        };
                        t.dmg_x.repair(0.1, &mut t.fm, &mut t.armor, parts);
                    }
                }
                tt += 0.1;
            }
            runev(&mut r, &mut er, 0.5, |_, _| park());
            let all = armor(&mut r).comps.iter().all(|c| c.hp == 1.0);
            b.check(
                &format!("{name}: field repair - every part, both tracks back on"),
                all && !r.fm().dmg.thrown[0] && !r.fm().dmg.thrown[1] && oil(&r) == 1.0,
                "",
                "",
            );
        }
    }
    {
        let (mut t, mut e) = mk("m60");
        runev(&mut t, &mut e, 25.0, |_, _| In { park: Some(true), stab: Some(true), ..In::default() });
        let mode = |v: &V| if let V::M60(t) = v { t.stab_mode } else { "" };
        let ok = mode(&t);
        set(&mut t, "stab", 0.2);
        runev(&mut t, &mut e, 25.0, |_, _| In { park: Some(true), stab: Some(true), ..In::default() });
        b.check(
            "M60A3: stabiliser hit - the gyros will not run up: POWER mode",
            ok == "STAB" && mode(&t) != "STAB" && status(&mut t).iter().any(|s| s == "STAB OUT"),
            &format!("{ok} -> {}", mode(&t)),
            "",
        );
    }
    {
        let (mut t, _) = mk("m60");
        let V::M60(tank) = &mut t else { unreachable!() };
        let mut wheel_hits = 0;
        for i in 0..30 {
            let z = -2.0 + (i % 5) as f64;
            let (r, _) =
                tank.hit(&Hit { round: round("M735"), range: 800.0, o: [-6.0, 0.45, z * 0.8], d: [1.0, 0.0, 0.0] });
            if r.events.iter().any(|e| {
                e.ty == "component"
                    && e.x.iter().any(|(k, v)| {
                        *k == "id" && matches!(v, ngc_ground::wheeled::vehiclefm::EvVal::Str(s) if s.starts_with("rw"))
                    })
            }) {
                wheel_hits += 1;
            }
        }
        b.check(
            "M60A3: sabot through the left running gear - road wheels among the parts hit",
            wheel_hits > 0,
            &format!("{wheel_hits}/30 hits took a road wheel"),
            "",
        );
    }
    b.done();
}
