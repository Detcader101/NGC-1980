//! tools/techbench.mjs's assertions, ported unchanged (the ones about the tree and its logic). Not ported: "no
//! Math.random in techtree.js" and "every gate is real game code" (they grep the JS sources: properties of the oracle,
//! not of the port; see findings/native-war.md).
use ngc_core::jsmath::sin;
use ngc_war::techtree::{
    DOCTRINES, Econ, GATES, MODS, Mode, Start, TECH, Tech, ai_pick_research, gate_msg, side_nodes, tech_node,
    tech_start_from_query, unit_allowed,
};

const RICH: Econ = Econ { mat: 1e9, fuel: 1e9 };

struct Bench {
    n: u32,
    fails: u32,
}
impl Bench {
    fn check(&mut self, name: &str, ok: bool, got: impl std::fmt::Display) {
        self.n += 1;
        println!("{}  {name:<62} {got}", if ok { "PASS" } else { "FAIL" });
        if !ok {
            self.fails += 1;
        }
    }
}

#[test]
fn techbench() {
    let mut b = Bench { n: 0, fails: 0 };
    // ------------------------------------------------------------------ the tree's shape
    {
        let ids: Vec<&str> = TECH.iter().map(|t| t.id).collect();
        let mut u = ids.clone();
        u.sort();
        u.dedup();
        b.check("ids are unique", u.len() == ids.len(), format!("{} nodes", ids.len()));
        for s in [1u8, 2] {
            let k = side_nodes(s).len();
            b.check(&format!("side {s}: 12-20 nodes"), (12..=20).contains(&k), k);
        }
        let bad: Vec<&str> = TECH
            .iter()
            .filter(|t| t.requires.iter().any(|r| tech_node(r).is_none_or(|n| n.side != t.side && n.side != 0)))
            .map(|t| t.id)
            .collect();
        b.check("every requirement exists, on the same side", bad.is_empty(), bad.join(" "));
        let tier_bad: Vec<&str> = TECH
            .iter()
            .filter(|t| t.requires.iter().any(|r| tech_node(r).unwrap().tier > t.tier))
            .map(|t| t.id)
            .collect();
        b.check("requirements are never on a higher tier", tier_bad.is_empty(), tier_bad.join(" "));
        // acyclic: depth-first with colours
        let mut col: Vec<(&str, u8)> = Vec::new();
        let mut cycle: Option<&str> = None;
        fn visit<'a>(id: &'a str, col: &mut Vec<(&'a str, u8)>, cycle: &mut Option<&'a str>) {
            let c = col.iter().find(|e| e.0 == id).map(|e| e.1);
            if c == Some(2) {
                return;
            }
            if c == Some(1) {
                *cycle = Some(id);
                return;
            }
            col.push((id, 1));
            for r in tech_node(id).unwrap().requires {
                visit(r, col, cycle);
            }
            col.iter_mut().find(|e| e.0 == id).unwrap().1 = 2;
        }
        for id in &ids {
            visit(id, &mut col, &mut cycle);
        }
        b.check("the tree is acyclic", cycle.is_none(), cycle.unwrap_or("ok"));
        b.check(
            "costs and times positive",
            TECH.iter().all(|t| t.cost_mat > 0.0 && t.cost_fuel.unwrap_or(0.0) >= 0.0 && t.time > 0.0),
            "ok",
        );
        b.check(
            "tiers 0-3, every tier used on both sides",
            [1u8, 2].iter().all(|&s| (0..=3).all(|k| side_nodes(s).iter().any(|t| t.tier == k)))
                && TECH.iter().all(|t| t.tier <= 3),
            "ok",
        );
        b.check(
            "every node has a name, a description and something it unlocks",
            TECH.iter().all(|t| !t.name.is_empty() && !t.desc.is_empty() && (t.is_feature() || !t.mods.is_empty())),
            "ok",
        );
        for s in [1u8, 2] {
            let mut t = Tech::new(s, Start::Default);
            let mut guard = 0;
            while guard < 100 {
                guard += 1;
                let a = t.available(None);
                if a.is_empty() {
                    break;
                }
                let mut e = RICH;
                let _ = t.research(a[0], Some(&mut e));
                t.update(1e6);
            }
            b.check(
                &format!("side {s}: every node reachable from the default start"),
                t.done.len() == t.nodes.len(),
                format!("{}/{}", t.done.len(), t.nodes.len()),
            );
        }
        let mut keys: Vec<&str> = Vec::new();
        for t in TECH {
            for k in t.keys() {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
        }
        b.check(
            "every unlocked key is listed in GATES, and back",
            keys.iter().all(|k| GATES.iter().any(|g| g.key == *k)) && GATES.iter().all(|g| keys.contains(&g.key)),
            format!("{} keys", keys.len()),
        );
        b.check(
            "every mod key is documented in MODS",
            TECH.iter().flat_map(|t| t.mods.iter()).all(|m| MODS.iter().any(|d| d.0 == m.0)),
            "ok",
        );
        b.check(
            "doctrines only name nodes of their side",
            DOCTRINES.iter().all(|d| d.2.iter().all(|id| tech_node(id).is_some_and(|n| n.side == d.0))),
            "ok",
        );
    }
    // ------------------------------------------------------------------ start sets
    {
        for s in [1u8, 2] {
            let a = Tech::new(s, Start::All);
            let gated: Vec<&str> = GATES.iter().filter(|g| g.side == s || g.side == 0).map(|g| g.key).collect();
            b.check(
                &format!("side {s} 'all': every gated key allowed (today's game)"),
                gated.iter().all(|k| unit_allowed(Some(&a), k)),
                format!("{} keys", gated.len()),
            );
            b.check(
                &format!("side {s} 'all': every mod is exactly 1 (no upgrades)"),
                MODS.iter().all(|m| a.mod_value(m.0) == 1.0),
                "ok",
            );
            let m = Tech::new(s, Start::Max);
            b.check(
                &format!("side {s} 'max': every node done, upgrades apply"),
                m.done.len() == m.nodes.len() && MODS.iter().any(|k| m.mod_value(k.0) != 1.0),
                m.done.len(),
            );
            let z = Tech::new(s, Start::None);
            b.check(
                &format!("side {s} 'none': nothing done, every gated key locked"),
                z.done.is_empty() && gated.iter().all(|k| !unit_allowed(Some(&z), k)),
                "ok",
            );
        }
        let p = Tech::new(1, Start::Default);
        let open1 = ["heli", "marine", "drone", "aa", "m151", "m35", "jet"];
        let shut1 = ["m113", "escort", "logistics", "m60", "tomcat", "sky"];
        b.check(
            "player default: the opening is playable (Huey, Marines, CH-46, AA, motor pool, Hornet)",
            open1.iter().all(|k| unit_allowed(Some(&p), k)),
            open1.join(" "),
        );
        b.check(
            "player default: the rest is researched",
            shut1.iter().all(|k| !unit_allowed(Some(&p), k)),
            shut1.join(" "),
        );
        let e = Tech::new(2, Start::Default);
        let open2 = ["transport", "gunship", "aa", "freighter"];
        let shut2 = ["reaper", "hovertank", "lance", "shrike", "shahed", "mbt", "battleship"];
        b.check(
            "enemy default: MV-22s, WASPs, TALONs and freighters from the start",
            open2.iter().all(|k| unit_allowed(Some(&e), k)),
            open2.join(" "),
        );
        b.check(
            "enemy default: the rest is researched",
            shut2.iter().all(|k| !unit_allowed(Some(&e), k)),
            shut2.join(" "),
        );
        b.check(
            "an ungated key is always allowed; no tree allows everything",
            unit_allowed(Some(&p), "no-such-thing") && unit_allowed(None, "m60"),
            "ok",
        );
        b.check(
            "a side never sees the other side's nodes",
            p.node("e.mbt").is_none()
                && e.node("p.mbt").is_none()
                && p.can_research("e.mbt", None) == Err("NO SUCH RESEARCH".into()),
            "ok",
        );
        let l = Tech::new(1, Start::List(vec!["p.huey".into(), "p.cap".into(), "bogus".into()]));
        b.check(
            "a list start: just those nodes, unknown ids dropped",
            l.mode == Mode::List
                && l.done.len() == 2
                && unit_allowed(Some(&l), "escort")
                && !unit_allowed(Some(&l), "jet"),
            l.done.join(" "),
        );
    }
    // ------------------------------------------------------------------ gates, research, timing, refunds
    {
        let mut t = Tech::new(1, Start::Default);
        let mut s = Econ { mat: 100.0, fuel: 50.0 };
        b.check(
            "gate message names the research",
            gate_msg(Some(&t), "m60") == "NEEDS HEAVY ARMOUR RESEARCH" && gate_msg(Some(&t), "heli").is_empty(),
            gate_msg(Some(&t), "m60"),
        );
        let r = t.can_research("p.mbt", Some(&s));
        b.check(
            "needs its requirements first",
            r.as_ref().is_err_and(|e| e.starts_with("NEEDS AMPHIBIOUS ARMOUR")),
            format!("{r:?}"),
        );
        let r2 = t.can_research("p.cap", Some(&Econ { mat: 10.0, fuel: 0.0 }));
        b.check(
            "too dear says so",
            t.can_research("p.sky", Some(&s)).is_err() && r2 == Err("NEEDS 50 MATERIEL".into()),
            format!("{r2:?}"),
        );
        b.check(
            "already done says so",
            t.can_research("p.huey", Some(&s)) == Err("ALREADY RESEARCHED".into()),
            format!("{:?}", t.can_research("p.huey", Some(&s))),
        );
        let ok = t.research("p.amtrac", Some(&mut s)).is_ok();
        b.check(
            "research starts and pays up front",
            ok && s.mat == 60.0 && t.current.as_ref().unwrap().id == "p.amtrac",
            format!("mat {}", s.mat),
        );
        b.check(
            "one at a time",
            t.can_research("p.cap", Some(&s)).is_err_and(|e| e.starts_with("BUSY")),
            format!("{:?}", t.can_research("p.cap", Some(&s))),
        );
        b.check("still locked while under way", !unit_allowed(Some(&t), "m113"), "locked");
        // 40 game s at 60 Hz: finishes on the step that crosses 40 s
        let (mut tt, mut done_at, mut cb) = (0.0f64, None, 0);
        let mut i = 0;
        while i < 60 * 50 && done_at.is_none() {
            tt += 1.0 / 60.0;
            if let Some(id) = t.update(1.0 / 60.0) {
                cb += 1;
                b.check("onDone hands the node", id == "p.amtrac", id);
                done_at = Some(tt);
            }
            i += 1;
        }
        b.check(
            "research takes its time in game seconds (40 s)",
            done_at.is_some_and(|d| (d - 40.0).abs() < 1.0 / 30.0),
            format!("{done_at:?}"),
        );
        b.check("onDone fired once", cb == 1, cb);
        b.check(
            "done: the gate opens",
            unit_allowed(Some(&t), "m113") && t.current.is_none() && t.progress() == 0.0,
            "m113 allowed",
        );
        let _ = t.research("p.cap", Some(&mut s));
        t.update(22.5);
        let (p, r) = (t.progress(), t.remaining());
        b.check(
            "progress runs 0..1 and remaining counts down",
            (p - 0.5).abs() < 1e-9 && (r - 22.5).abs() < 1e-9,
            format!("{p:.2} / {r:.1} s"),
        );
        let before = s.mat;
        let _ = t.cancel(Some(&mut s));
        b.check(
            "cancel refunds in full",
            s.mat == before + 50.0 && t.current.is_none() && !t.has("p.cap"),
            format!("mat {}", s.mat),
        );
        b.check(
            "cancel with nothing under way says so",
            t.cancel(Some(&mut s)) == Err("NOTHING UNDER WAY".into()),
            "ok",
        );
        let _ = t.research("p.cap", Some(&mut s));
        t.update(1e6);
        b.check(
            "a big dt finishes it at once (headless sims)",
            t.has("p.cap") && unit_allowed(Some(&t), "escort"),
            "ok",
        );
        let mut k = Tech::new(
            1,
            Start::List(
                ["p.huey", "p.aaa", "p.motorpool", "p.logistics", "p.seabees", "p.yield"]
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
            ),
        );
        let mut f = Econ { mat: 500.0, fuel: 10.0 };
        let first = k.can_research("p.sky", Some(&f)) == Err("NEEDS 40 FUEL".into());
        f.fuel = 60.0;
        let ok = first && k.research("p.sky", Some(&mut f)).is_ok() && f.fuel == 20.0 && f.mat == 380.0;
        b.check("fuel cost checked and paid", ok, format!("fuel {} mat {}", f.fuel, f.mat));
        let mut m = Tech::new(1, Start::All);
        let _ = m.research("p.logistics", Some(&mut RICH.clone()));
        m.update(1e6);
        let _ = m.research("p.yield", Some(&mut RICH.clone()));
        m.update(1e6);
        b.check(
            "a mod applies when done",
            m.mod_of("econ.mat") == 1.25 && m.mod_of("sight") == 1.0,
            m.mod_of("econ.mat"),
        );
        let mut mx = Tech::new(2, Start::Max);
        b.check(
            "mods stack as a product (aa.build: NANOREPAIR)",
            (mx.mod_of("aa.build") - 0.7).abs() < 1e-12 && mx.mod_of("bship.rate") == 1.5,
            mx.mod_of("aa.build"),
        );
    }
    // ------------------------------------------------------------------ snapshot / restore, determinism
    {
        let mut a = Tech::new(2, Start::Default);
        let mut s = Econ { mat: 200.0, fuel: 0.0 };
        let _ = a.research("e.reaper", Some(&mut s));
        a.update(20.0);
        let snap = a.snapshot();
        let mut bt = Tech::new(2, Start::None);
        bt.restore(&snap);
        let c = bt.current.clone().unwrap();
        b.check(
            "snapshot is plain JSON and restores",
            c.id == "e.reaper" && c.t == 20.0 && bt.done.len() == a.done.len() && bt.clock == 20.0,
            format!("{c:?}"),
        );
        a.update(30.0);
        bt.update(30.0);
        b.check(
            "a restored tree finishes on the same clock",
            a.has("e.reaper") && bt.has("e.reaper") && a.clock == bt.clock,
            format!("{} / {}", a.clock, bt.clock),
        );
        let n = a.reset(None).done.len();
        b.check("reset goes back to the start set", n == 4 && a.current.is_none(), n);
        // a war's research with the default policy, twice: identical
        let run = |doctrine: &str| {
            let mut t = Tech::new(2, Start::Default);
            let mut e = Econ { mat: 50.0, fuel: 200.0 };
            let mut picks: Vec<(f64, &str)> = Vec::new();
            let mut tt = 0.0;
            while tt < 3600.0 {
                e.mat += 2.0 * (0.9 + 0.3 * sin(tt / 97.0));
                e.mat -= ngc_core::jsmath::min(e.mat * 0.02, 1.2);
                t.update(2.0);
                let sit = ngc_war::techtree::Situation {
                    time: tt,
                    foe_air: if tt > 600.0 { 1.0 } else { 0.0 },
                    ..Default::default()
                };
                if let Some(id) = ai_pick_research(Some(&t), &e, &sit, doctrine)
                    && t.research(id, Some(&mut e)).is_ok()
                {
                    picks.push((tt, id));
                }
                tt += 2.0;
            }
            let of = t.nodes.len();
            (picks, t.done.len(), of, t.log.clone())
        };
        let r1 = run("balanced");
        let r2 = run("balanced");
        b.check("determinism: the same inputs give the same research", r1.3 == r2.3, format!("{} picks", r1.0.len()));
        b.check("the default policy finishes the enemy tree in an hour", r1.1 == r1.2, format!("{}/{}", r1.1, r1.2));
        let first_of = |log: &[ngc_war::techtree::LogEntry], key: &str| {
            log.iter().find(|x| x.e == "done" && tech_node(x.id).unwrap().units.contains(&key)).map(|e| e.t)
        };
        for (k, by) in
            [("reaper", 400.0), ("hovertank", 700.0), ("shrike", 1200.0), ("mbt", 1500.0), ("battleship", 2400.0)]
        {
            let at = first_of(&r1.3, k);
            b.check(&format!("enemy 'balanced' fields {k} by {by} s"), at.is_some_and(|a| a <= by), format!("{at:?}"));
        }
        for d in ["air", "ground", "naval"] {
            let r = run(d);
            let first3 = |p: &[(f64, &'static str)]| p.iter().take(3).copied().collect::<Vec<_>>();
            b.check(
                &format!("doctrine '{d}' completes and differs from balanced"),
                r.1 == r.2 && first3(&r.0) != first3(&r1.0),
                r.0.iter().take(3).map(|p| p.1).collect::<Vec<_>>().join(" "),
            );
        }
        let t = Tech::new(2, Start::Default);
        let sit0 = ngc_war::techtree::Situation::default();
        b.check(
            "the policy keeps a reserve (waits when broke)",
            ai_pick_research(Some(&t), &Econ { mat: 40.0, fuel: 0.0 }, &sit0, "balanced").is_none()
                && ai_pick_research(Some(&t), &Econ { mat: 60.0, fuel: 0.0 }, &sit0, "balanced") == Some("e.reaper"),
            "ok",
        );
        let air2 = ngc_war::techtree::Situation { foe_air: 2.0, ..Default::default() };
        let mut ids: Vec<String> = Tech::new(2, Start::Default).done.iter().map(|s| s.to_string()).collect();
        ids.push("e.reaper".into());
        let t2 = Tech::new(2, Start::List(ids));
        b.check(
            "the policy reacts: foe air -> fighters line first",
            ai_pick_research(Some(&t), &Econ { mat: 999.0, fuel: 0.0 }, &air2, "balanced") == Some("e.reaper")
                && ai_pick_research(Some(&t2), &Econ { mat: 999.0, fuel: 0.0 }, &air2, "balanced") == Some("e.shrike"),
            "reaper, then shrike",
        );
        let mut u = Tech::new(2, Start::Default);
        let _ = u.research("e.reaper", Some(&mut RICH.clone()));
        b.check(
            "the policy waits while research is under way",
            ai_pick_research(Some(&u), &RICH, &sit0, "balanced").is_none(),
            "ok",
        );
        let p = Tech::new(1, Start::Default);
        let pk = ai_pick_research(Some(&p), &Econ { mat: 999.0, fuel: 0.0 }, &sit0, "balanced");
        b.check("the policy works for the player side too (sim CPU)", pk == Some("p.cap"), format!("{pk:?}"));
    }
    // ------------------------------------------------------------------ the URL
    {
        let q = |s: &'static [(&'static str, &'static str)]| tech_start_from_query(Some(s), 1);
        let q2 = |s: &'static [(&'static str, &'static str)]| tech_start_from_query(Some(s), 2);
        b.check(
            "?debug alone: all (every old scene runs as before)",
            q(&[("debug", ""), ("kb", "")]) == Start::All && q2(&[("debug", "")]) == Start::All,
            "all",
        );
        b.check("no params: default", q(&[]) == Start::Default, "default");
        b.check(
            "?tech=all / default / max / none",
            [("all", Start::All), ("default", Start::Default), ("max", Start::Max), ("none", Start::None)]
                .iter()
                .all(|(v, s)| tech_start_from_query(Some(&[("debug", ""), ("tech", v)]), 1) == *s),
            "ok",
        );
        b.check(
            "?etech= sets the enemy only",
            q2(&[("tech", "all"), ("etech", "default")]) == Start::Default
                && q(&[("tech", "all"), ("etech", "default")]) == Start::All,
            "ok",
        );
        let l = q(&[("tech", "p.cap,p.mbt,xx")]);
        let ok = matches!(&l, Start::List(v) if v.contains(&"p.cap".to_string()) && v.contains(&"p.huey".to_string()) && !v.contains(&"xx".to_string()));
        b.check("?tech=id,id: tier 0 plus those", ok, format!("{l:?}"));
    }
    println!(
        "\n{}/{} passed (of the JS 98: the other 29 grep the JS sources: no Math.random, {} gates asked, the mods applied, FLEET_TYPES)",
        b.n - b.fails,
        b.n,
        GATES.len()
    );
    assert_eq!(b.fails, 0);
}
