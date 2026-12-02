//! The player in the war (milestone 3): a Huey hovering off a RUNAWAY island with guns, firing at it. The war's guns
//! track him and hurt him (main.js `hurtPlayer`: [`ngc_sim::Events::hurt`]), the radar warning picture shows them,
//! his rounds are the war's (`WarFx::Shot` of side 1, one per shot, before the war's own in the step's record).
use ngc_sim::{Player, PlayerShot, Sim, SimOptions, bake_ground};
use ngc_war::war::WarFx;

#[test]
fn a_huey_under_fire() {
    let grid = bake_ground();
    let mut sim =
        Sim::new(&SimOptions { grid: Some(grid), telemetry: false, strike_wing: false, ..SimOptions::default() });
    let (name, pad) = sim
        .islands()
        .find(|i| {
            i.owner == 2 && i.structures.iter().any(|s| s.kind == "aa" && s.side == 2 && !s.dead && s.building <= 0.0)
        })
        .map(|i| (i.name.to_string(), i.pad))
        .expect("a RUNAWAY island with guns");
    let pos = [pad.x, pad.h + 90.0, pad.z + 300.0];
    let (mut hurt, mut hurts, mut tracked, mut shots, mut mine) = (0.0, 0, 0, 0, 0);
    let mut rwr_max: f64 = 0.0;
    let dt = 1.0 / 30.0;
    for i in 0..(40 * 30) {
        let mut pl = Player::flying("air", "huey", pos, [0.0; 3]);
        if i % 3 == 0 {
            // the door gun at the pad
            let d = [pad.x - pos[0], pad.h - pos[1], pad.z - pos[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            pl.fired.push(PlayerShot::Bullet { p: pos, v: [d[0] / l * 75.0, d[1] / l * 75.0, d[2] / l * 75.0] });
            shots += 1;
        }
        sim.step(dt, &pl);
        let ev = sim.events();
        hurts += ev.hurt.len();
        hurt += ev.hurt.iter().map(|h| h.amount).sum::<f64>();
        // his rounds lead the step's record
        let n = pl.fired.len();
        assert!(ev.war.iter().take(n).all(|f| matches!(f, WarFx::Shot { side: 1, kind, .. } if kind == "b")));
        mine += ev.war.iter().filter(|f| matches!(f, WarFx::Hit { side: 1, .. })).count();
        let th = sim.threats();
        tracked = tracked.max(th.trackers.len());
        rwr_max = rwr_max.max(th.rwr.mode);
    }
    println!(
        "a Huey 300 m off {name} for 40 s: {shots} rounds fired, {mine} hits of his; {hurts} hurts ({hurt:.2} of his \
         health); at most {tracked} sites tracking him, the RWR at most mode {rwr_max}"
    );
    assert!(tracked > 0, "the island's guns should track him");
    assert!(hurts > 0, "the island's guns should hurt him");
    assert!(rwr_max >= 1.0, "the radar warning picture shows the guns");
}
