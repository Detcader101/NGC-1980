//! `Sim::marine_rich`: a Marine's whole rich model, read-only, for a program that draws the full soldier
//! (`MarineView::rich` has only his place and stance). Checked on a war with the listener kept beside its busiest
//! fight, where the ground war runs its detailed path: every man the view calls rich answers, with the same man
//! behind it, and no other does.
use ngc_sim::{Player, Sim, SimOptions, TechStart, bake_ground};

/// The busiest fight's middle, 60 m off (the cost bench's own rule: examples/cost.rs).
fn battle_ear(sim: &Sim) -> Option<[f64; 3]> {
    let gs = &sim.ground_war().sim;
    let mut best: Option<(usize, [f64; 3])> = None;
    for b in &gs.battles {
        let (mut n, mut c) = ([0usize; 3], [0.0; 3]);
        for id in &b.units {
            let Some(u) = gs.units.iter().find(|u| u.id == *id && u.alive) else { continue };
            n[u.side.min(2) as usize] += 1;
            c[0] += u.x;
            c[1] += u.y;
            c[2] += u.z;
        }
        if n[1] == 0 || n[2] == 0 {
            continue;
        }
        let k = (n[1] + n[2]) as f64;
        if best.is_none_or(|(bk, _)| n[1] + n[2] > bk) {
            best = Some((n[1] + n[2], [c[0] / k, c[1] / k + 20.0, c[2] / k + 60.0]));
        }
    }
    best.map(|(_, c)| c)
}

#[test]
fn the_rich_men_can_be_read() {
    let grid = bake_ground();
    let mut sim = Sim::new(&SimOptions {
        seed: 4,
        grid: Some(grid),
        tech: TechStart::Default,
        headless: false,
        telemetry: false,
        ..SimOptions::default()
    });
    let pl = Player::none();
    let (mut seen, mut most) = (0usize, 0usize);
    // (up to twenty minutes of war, and thirty seconds on from the first rich man)
    let mut until = 60 * 1200;
    let mut step = 0;
    while step < until {
        step += 1;
        if step % 60 == 0
            && let Some(ear) = battle_ear(&sim)
        {
            sim.set_ear(ear);
        }
        sim.step(1.0 / 60.0, &pl);
        if step % 30 != 0 {
            continue;
        }
        let men: Vec<(u64, bool, Option<[f64; 2]>)> =
            sim.marines().map(|m| (m.id, m.rich.is_some(), m.rich.map(|r| [r.pos[0], r.pos[2]]))).collect();
        let mut now = 0;
        for (id, rich, at) in men {
            let core = sim.marine_rich(id);
            assert_eq!(core.is_some(), rich, "Marine {id} at step {step}: the view and the accessor disagree");
            if let (Some(core), Some(at)) = (core, at) {
                // the same man: his rifleman stands where the view says he does
                let pos = &core.rifleman.soldier.state["pos"];
                let p = [pos["x"].as_f64().unwrap_or(f64::NAN), pos["z"].as_f64().unwrap_or(f64::NAN)];
                assert!(
                    (p[0] - at[0]).abs() < 1e-6 && (p[1] - at[1]).abs() < 1e-6,
                    "Marine {id}: {p:?} against {at:?}"
                );
                now += 1;
            }
        }
        if now > 0 && seen == 0 {
            println!("the first rich Marines at {:.0} s", step as f64 / 60.0);
            until = until.min(step + 60 * 30);
        }
        seen += now;
        most = most.max(now);
    }
    assert!(most > 0, "no Marine was on the detailed path in twenty minutes beside the fights");
    println!("rich Marines read: {seen} readings, at most {most} at once");
}
